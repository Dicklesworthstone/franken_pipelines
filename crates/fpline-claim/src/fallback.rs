//! Declared fallback execution bound to the actual numeric producer.
//!
//! A declaration permits a separately qualified path for one refusal code. It
//! cannot turn a source admission or an unrelated scalar into that path's output.
use crate::{
    ClaimError, NumericClaim, NumericSeriesView, NumericTotal, Operator,
    QualifiedTransform, QueryCut, Refusal, RefusalCode, Rendered, TotalScope,
    TransformId, UseRequest, error::refuse, render_numeric_series, render_numeric_total,
};
use fpline_units::{ClassifiedOutput, Digest, OutputClass};

/// Parameters covered by the declared fallback, in addition to its qualification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FallbackParameters {
    None,
    TimeShift { seconds: i64, map_receipt: Digest },
}

/// A source-owner declaration of an allowed, separately qualified fallback.
/// Creating a declaration does not admit evidence or grant authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FallbackDeclaration {
    for_code: RefusalCode,
    transform: TransformId,
    registry_digest: Digest,
    qualification: Digest,
    cut: QueryCut,
    parameters: FallbackParameters,
}
impl FallbackDeclaration {
    /// Declare a parameter-free path. Time shifts need `time_shift` so that
    /// the mapping parameters cannot be substituted after declaration.
    pub fn new(for_code: RefusalCode, transform: &QualifiedTransform) -> Self {
        Self {
            for_code,
            transform: transform.contract().id().clone(),
            registry_digest: transform.registry_digest(),
            qualification: transform.witness(),
            cut: transform.cut().clone(),
            parameters: FallbackParameters::None,
        }
    }

    pub fn time_shift(
        for_code: RefusalCode, transform: &QualifiedTransform,
        seconds: i64, map_receipt: Digest,
    ) -> Result<Self, ClaimError> {
        if transform.contract().operator() != Operator::Pushforward
            || map_receipt.as_bytes().iter().all(|byte| *byte == 0) {
            return Err(refuse(RefusalCode::Laundering, "NL-6",
                "a time-shift fallback requires its pushforward contract and nonzero map receipt"));
        }
        let mut declaration = Self::new(for_code, transform);
        declaration.parameters = FallbackParameters::TimeShift { seconds, map_receipt };
        Ok(declaration)
    }

    pub const fn for_code(&self) -> RefusalCode { self.for_code }
    pub fn transform(&self) -> &TransformId { &self.transform }
    pub const fn registry_digest(&self) -> Digest { self.registry_digest }
    pub const fn qualification(&self) -> Digest { self.qualification }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub fn parameters(&self) -> &FallbackParameters { &self.parameters }
}

/// The actual computed fallback. Its payload and original refusal remain opaque
/// until G-EXEC and the requested numeric use admit a rendered value.
///
/// ```compile_fail
/// use fpline_claim::AppliedFallback;
/// fn bypass(fallback: &AppliedFallback) {
///     let _ = fallback.value();
/// }
/// ```
#[derive(Clone)]
pub struct AppliedFallback {
    value: NumericClaim,
    declaration: FallbackDeclaration,
    original_refusal: Refusal,
}
impl std::fmt::Debug for AppliedFallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppliedFallback").finish_non_exhaustive()
    }
}

/// A fallback value after rendering. Its own evidence and numeric metadata are
/// retained alongside, rather than replaced by, the original failed path.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FallbackView<T> {
    value: T,
    declaration: FallbackDeclaration,
    original_refusal: Refusal,
}
impl<T> FallbackView<T> {
    pub fn value(&self) -> &T { &self.value }
    pub fn declaration(&self) -> &FallbackDeclaration { &self.declaration }
    pub fn original_refusal(&self) -> &Refusal { &self.original_refusal }
}

/// Bind the actual output of the declared qualified fallback. An ancestral
/// occurrence of the transform is insufficient: the final producer, registry,
/// qualification, query cut and mapping parameters must all agree.
///
/// Arbitrary scalars can no longer be attached to a valid metadata receipt:
///
/// ```compile_fail
/// use fpline_claim::*;
/// fn fabricate(r: Refusal, d: &FallbackDeclaration, t: &QualifiedTransform, s: &DerivedState) {
///     let _ = apply_fallback(r, d, t, 999, s);
/// }
/// ```
pub fn apply_fallback(
    refused: Refusal,
    declaration: &FallbackDeclaration,
    transform: &QualifiedTransform,
    value: NumericClaim,
) -> Result<AppliedFallback, ClaimError> {
    let (producer, cut) = value.fallback_binding().ok_or_else(|| {
        refuse(RefusalCode::Laundering, "NL-6",
            "a fallback must be the executed output of a qualified numeric transform")
    })?;
    let parameters_match = match (&declaration.parameters, producer.shift()) {
        (FallbackParameters::None, None) => true,
        (FallbackParameters::TimeShift { seconds, map_receipt }, Some((actual_seconds, actual_receipt))) => {
            *seconds == actual_seconds && *map_receipt == actual_receipt
        }
        _ => false,
    };
    if refused.code != declaration.for_code
        || declaration.transform != *transform.contract().id()
        || declaration.registry_digest != transform.registry_digest()
        || declaration.qualification != transform.witness()
        || declaration.cut != *transform.cut()
        || producer.id() != transform.contract().id()
        || producer.registry() != transform.registry_digest()
        || producer.qualification() != transform.witness()
        || cut != transform.cut()
        || !parameters_match {
        return Err(refuse(RefusalCode::Laundering, "NL-6",
            "the numeric fallback does not belong to this declared refusal, final producer, qualification, query cut and mapping"));
    }
    Ok(AppliedFallback {
        value,
        declaration: declaration.clone(),
        original_refusal: refused,
    })
}

fn attach<T>(
    rendered: Rendered<T>, fallback: Option<&AppliedFallback>,
) -> Rendered<FallbackView<T>> {
    match rendered {
        Rendered::Value {
            value, anchor, metadata, finality, qualification_restrictions, knowledge, ceiling,
        } => match fallback {
            Some(fallback) => Rendered::Value {
                value: FallbackView {
                    value,
                    declaration: fallback.declaration.clone(),
                    original_refusal: fallback.original_refusal.clone(),
                },
                anchor, metadata, finality, qualification_restrictions, knowledge, ceiling,
            },
            None => Rendered::NotFound,
        },
        Rendered::State { blocking } => Rendered::State { blocking },
        Rendered::NotFound => Rendered::NotFound,
    }
}

/// Render a fallback total through the same G-EXEC and semantic guards as every
/// other numeric claim. Blocking state wins over arithmetic and partial totals.
pub fn render_fallback_total(
    fallback: Option<&AppliedFallback>, request: &UseRequest, scope: TotalScope,
) -> Result<Rendered<FallbackView<NumericTotal>>, ClaimError> {
    let rendered = render_numeric_total(fallback.map(|fallback| &fallback.value), request, scope)?;
    Ok(attach(rendered, fallback))
}

/// Render covered fallback cells with their complete source and transform
/// lineage. A blocked or absent result never includes its original refusal.
pub fn render_fallback_series(
    fallback: Option<&AppliedFallback>, request: &UseRequest,
) -> Result<Rendered<FallbackView<NumericSeriesView>>, ClaimError> {
    let rendered = render_numeric_series(fallback.map(|fallback| &fallback.value), request)?;
    Ok(attach(rendered, fallback))
}

impl ClassifiedOutput for FallbackParameters {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl ClassifiedOutput for FallbackDeclaration {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl ClassifiedOutput for AppliedFallback {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl<T: ClassifiedOutput> ClassifiedOutput for FallbackView<T> {
    const OUTPUT_CLASS: OutputClass = T::OUTPUT_CLASS;
}
