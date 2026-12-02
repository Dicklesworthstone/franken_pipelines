//! Immutable reported values and their source-byte identities (BD-035).
//!
//! Admission verifies the local binding to an actual FilingAct record, not the
//! issuer's signature, source bytes, parser correctness or ledger membership.
//! Those evidence checks remain with the ingest and authority owners. Issuer
//! vintages and parser re-extractions have separate identities. All external
//! value and locator disclosure passes through the current lane/rights policy.
use crate::{
    ClaimError, Evidence, Existence, FilingFactId, GuardedOutput, Label, LegalFact,
    LegalFactId, LegalKind, LegalStatus, Projected, Purpose, RecordError,
    RightsManifest, ScopeId, SourceEvidence, SourceRestrictions, SourceSha256,
    ViewContext, guard,
};
use crate::legal::put_basis_row;
use crate::record::{Canonical, guard_typed_record, put_availability, put_existence, put_interval};
use fpline_money::{Money, MoneyPrecision};
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use fpline_units::{BasisRow, Digest, ExactQty, Kind, WorldId, formats, hash};
use std::collections::BTreeMap;
use std::fmt;

mod accuracy;
mod codec;
pub use accuracy::*;

const FILING_V1: &[u8] = b"fpline.filing-fact/1\0";
const FILING_V2: &[u8] = b"fpline.filing-fact/2\0";
const FILING_V3: &[u8] = b"fpline.filing-fact/3\0";
const MAX_FILING_TEXT: usize = 4096;
const MAX_XBRL_DIMENSIONS: usize = 256;
/// Maximum explicitly listed observed dates in one filed value. A range keeps
/// its endpoints and is never expanded into an inferred list of observations.
pub const MAX_FILING_DATE_MEMBERS: usize = 256;

/// Issuer-assigned respondent identity. A CID retains its significant zeros;
/// an OPID is a positive integer. Company names never substitute for either.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FilingRespondent { Cid(ScopeId), Opid(u32) }
impl FilingRespondent {
    fn validate(&self) -> Result<(), RecordError> {
        match self {
            Self::Cid(cid) => {
                let digits = cid.as_str().strip_prefix('C')
                    .ok_or(RecordError::Invalid("filing CID prefix"))?;
                if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(RecordError::Invalid("filing CID decimal identity"));
                }
            }
            Self::Opid(0) => return Err(RecordError::Invalid("filing OPID must be positive")),
            Self::Opid(_) => {},
        }
        Ok(())
    }
    fn encode(&self, out: &mut Canonical) {
        match self {
            Self::Cid(cid) => { out.tag(0); out.text(cid.as_str()); }
            Self::Opid(opid) => { out.tag(1); out.raw(&opid.to_le_bytes()); }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FilingForm { Form2, Form2A, Form3Q, Form6, Form6Q, Cer(ScopeId), Other(ScopeId) }
impl FilingForm {
    fn encode(&self, out: &mut Canonical) {
        match self {
            Self::Form2 => out.tag(0), Self::Form2A => out.tag(1),
            Self::Form3Q => out.tag(2), Self::Form6 => out.tag(3), Self::Form6Q => out.tag(4),
            Self::Cer(form) => { out.tag(5); out.text(form.as_str()); }
            Self::Other(form) => { out.tag(6); out.text(form.as_str()); }
        }
    }
}

/// XBRL instant facts and duration facts cannot alias one another. Duration
/// endpoints use the same half-open interval contract as the time library.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FilingPeriod { Instant(Instant), Duration(TimeInterval) }
impl FilingPeriod {
    fn encode(self, out: &mut Canonical) {
        match self {
            Self::Instant(at) => { out.tag(0); out.i64(at.unix_seconds()); }
            Self::Duration(interval) => { out.tag(1); put_interval(out, interval); }
        }
    }
}

/// Expanded XML names bind the namespace URI, not a document-local prefix.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FilingQName { pub namespace: String, pub local_name: String }
impl FilingQName {
    fn validate(&self) -> Result<(), RecordError> {
        checked_text(&self.namespace, false)?; checked_text(&self.local_name, false)?;
        if self.namespace.chars().any(|c| c.is_control() || c.is_whitespace())
            || self.local_name.chars().any(|c| c.is_control() || c.is_whitespace() || c == ':') {
            return Err(RecordError::Invalid("XBRL expanded name"));
        }
        Ok(())
    }
    fn encode(&self, out: &mut Canonical) {
        out.text(&self.namespace); out.text(&self.local_name);
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FilingDimensionValue {
    Explicit(FilingQName),
    /// Exact admitted typed-member serialization. This boundary does not parse
    /// or normalize XML; distinct serializations remain distinct identities.
    Typed(String),
}
impl FilingDimensionValue {
    fn validate(&self) -> Result<(), RecordError> {
        match self {
            Self::Explicit(name) => name.validate(),
            Self::Typed(value) => checked_text(value, false),
        }
    }
    fn encode(&self, out: &mut Canonical) {
        match self {
            Self::Explicit(name) => { out.tag(0); name.encode(out); }
            Self::Typed(value) => { out.tag(1); out.text(value); }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FilingLocator {
    PageLine { page: String, line: String, column: Option<String> },
    Xbrl {
        element: FilingQName, context: String,
        dimensions: BTreeMap<FilingQName, FilingDimensionValue>,
    },
    /// A nonempty language aspect distinguishes translations of one XBRL concept.
    XbrlText {
        element: FilingQName, context: String,
        dimensions: BTreeMap<FilingQName, FilingDimensionValue>,
        language: String,
    },
}
impl FilingLocator {
    fn validate(&self) -> Result<(), RecordError> {
        match self {
            Self::PageLine { page, line, column } => {
                checked_text(page, false)?; checked_text(line, false)?;
                if let Some(column) = column { checked_text(column, false)?; }
            }
            Self::Xbrl { element, context, dimensions }
            | Self::XbrlText { element, context, dimensions, .. } => {
                if let Self::XbrlText { language, .. } = self {
                    let mut subtags = language.split('-');
                    let primary = subtags.next().unwrap_or("");
                    if language.len() > MAX_FILING_TEXT || primary.is_empty() || primary.len() > 8
                        || !primary.bytes().all(|b| b.is_ascii_lowercase())
                        || !subtags.all(|s| !s.is_empty() && s.len() <= 8
                            && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())) {
                        return Err(RecordError::Invalid("canonical XBRL text language"));
                    }
                }
                element.validate()?; checked_text(context, false)?;
                if dimensions.len() > MAX_XBRL_DIMENSIONS {
                    return Err(RecordError::Invalid("XBRL dimension bound"));
                }
                for (axis, value) in dimensions { axis.validate()?; value.validate()?; }
            }
        }
        Ok(())
    }
    fn encode(&self, out: &mut Canonical) {
        match self {
            Self::PageLine { page, line, column } => {
                out.tag(0); out.text(page); out.text(line); out.optional_text(column.as_deref());
            }
            Self::Xbrl { element, context, dimensions }
            | Self::XbrlText { element, context, dimensions, .. } => {
                if let Self::XbrlText { language, .. } = self {
                    out.tag(2); out.text(language);
                } else { out.tag(1); }
                element.encode(out); out.text(context); out.count(dimensions.len());
                for (axis, value) in dimensions { axis.encode(out); value.encode(out); }
            }
        }
    }
}

/// A logical cell is stable across issuer vintages. A named page, line or XBRL
/// context/dimension is never replaced by a display label or aggregate total.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FilingCell {
    pub respondent: FilingRespondent,
    pub form: FilingForm,
    pub period: FilingPeriod,
    pub locator: FilingLocator,
}
impl FilingCell {
    pub(crate) fn validate(&self) -> Result<(), RecordError> {
        self.respondent.validate()?; self.locator.validate()
    }
    fn encode(&self, out: &mut Canonical) {
        self.respondent.encode(out); self.form.encode(out); self.period.encode(out);
        self.locator.encode(out);
    }
    fn digest(&self) -> Result<Digest, RecordError> {
        self.validate()?;
        let mut out = Canonical::new(b"fpline.filing-cell/1\0");
        self.encode(&mut out); Ok(hash(&out.finish()?))
    }
}

/// These tags identify issuer revisions, not an ordering policy. In particular,
/// Amended(2) and Resubmitted(1) are not ordered without source evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FilingVintage { OriginallyFiled, Amended(u32), Resubmitted(u32) }
impl FilingVintage {
    fn validate(self) -> Result<(), RecordError> {
        if matches!(self, Self::Amended(0) | Self::Resubmitted(0)) {
            return Err(RecordError::Invalid("filing revision number must be positive"));
        }
        Ok(())
    }
    fn encode(self, out: &mut Canonical) {
        match self {
            Self::OriginallyFiled => out.tag(0),
            Self::Amended(n) => { out.tag(1); out.raw(&n.to_le_bytes()); }
            Self::Resubmitted(n) => { out.tag(2); out.raw(&n.to_le_bytes()); }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FilingKey { pub cell: FilingCell, pub vintage: FilingVintage }
impl FilingKey {
    pub(crate) fn validate(&self) -> Result<(), RecordError> {
        self.cell.validate()?; self.vintage.validate()
    }
    fn encode(&self, out: &mut Canonical) {
        self.cell.encode(out); self.vintage.encode(out);
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FilingExtraction { pub parser: ScopeId, pub parser_version: ScopeId }
impl FilingExtraction {
    fn encode(&self, out: &mut Canonical) {
        out.text(self.parser.as_str()); out.text(self.parser_version.as_str());
    }
}

/// Exact reported civil-date support (for example Form 2 p.518 peak dates).
/// This value supplies no timezone, midnight instant, publication time or
/// continuous physical reporting interval. The source spelling remains in the
/// owning FilingFact's raw token; list order and repeated entries are evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FilingDateSupport {
    Single(CivilDate),
    List(Vec<CivilDate>),
    InclusiveRange { start: CivilDate, end: CivilDate },
}
impl FilingDateSupport {
    fn validate(&self) -> Result<(), RecordError> {
        match self {
            Self::List(dates) if dates.is_empty() || dates.len() > MAX_FILING_DATE_MEMBERS =>
                Err(RecordError::Invalid("filing date list bound")),
            Self::InclusiveRange { start, end } if start > end =>
                Err(RecordError::Invalid("reversed filing date range")),
            _ => Ok(()),
        }
    }
    /// Membership uses only the reported support. Gaps between listed dates
    /// stay gaps; an inclusive range includes both of its stated endpoints.
    pub fn contains(&self, date: CivilDate) -> bool {
        match self {
            Self::Single(value) => *value == date,
            Self::List(values) => values.contains(&date),
            Self::InclusiveRange { start, end } => *start <= date && date <= *end,
        }
    }
    fn encode(&self, out: &mut Canonical) {
        match self {
            Self::Single(date) => { out.tag(0); out.text(&date.to_string()); }
            Self::List(dates) => {
                out.tag(1); out.count(dates.len());
                for date in dates { out.text(&date.to_string()); }
            }
            Self::InclusiveRange { start, end } => {
                out.tag(2); out.text(&start.to_string()); out.text(&end.to_string());
            }
        }
    }
}

#[derive(Clone)]
enum Value {
    Quantity { encoded: Vec<u8>, basis: BasisRow },
    Money(Money), Nil(ScopeId), Withdrawn(ScopeId),
    DateSupport(FilingDateSupport),
    Text(String),
    ReportedQuantity { encoded: Vec<u8>, basis: BasisRow, accuracy: FilingAccuracy },
    ReportedMoney { money: Money, accuracy: FilingAccuracy },
}

/// A value is made from checked units, money or bounded civil-date support,
/// never unchecked wire parts or a floating-point quantity. Nil and withdrawal
/// are explicit source states, neither of which is a numerical zero.
#[derive(Clone)]
pub struct FilingValue(Value);
impl fmt::Debug for FilingValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilingValue").finish_non_exhaustive()
    }
}
impl FilingValue {
    pub fn quantity<K: Kind>(quantity: &ExactQty<K>) -> Result<Self, RecordError> {
        Ok(Self(Value::Quantity {
            encoded: quantity.encode().map_err(|_| RecordError::Invalid("exact filing quantity"))?,
            basis: quantity.basis_row().clone(),
        }))
    }
    pub const fn money(amount: Money) -> Self { Self(Value::Money(amount)) }
    pub const fn nil(reason: ScopeId) -> Self { Self(Value::Nil(reason)) }
    pub const fn withdrawn(reason: ScopeId) -> Self { Self(Value::Withdrawn(reason)) }
    /// Preserve decoded source text. XML whitespace alone denotes a blank cell.
    pub fn text(value: &str) -> Result<Self, RecordError> {
        checked_text(value, false)?;
        if value.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n')) {
            return Err(RecordError::Invalid("blank filing text"));
        }
        Ok(Self(Value::Text(value.to_owned())))
    }
    pub fn date_support(support: FilingDateSupport) -> Result<Self, RecordError> {
        support.validate()?;
        Ok(Self(Value::DateSupport(support)))
    }
    /// Bind the original XBRL accuracy declaration to an exact numerical value.
    /// The internal quantity/money encoding uses lexical precision only; its
    /// unsigned reporting-scale slot is not exposed as the source's accuracy.
    /// Date, nil, withdrawal and already-bound values refuse this operation.
    pub fn with_xbrl_accuracy(self, accuracy: FilingAccuracy) -> Result<Self, RecordError> {
        Ok(Self(match self.0 {
            Value::Quantity { encoded, basis } => {
                let mut parts = formats::qty::decode(&encoded)
                    .map_err(|_| RecordError::Invalid("filing quantity accuracy binding"))?;
                parts.reporting_scale = parts.source_scale;
                let encoded = formats::qty::encode(&parts)
                    .map_err(|_| RecordError::Invalid("filing quantity accuracy encoding"))?;
                Value::ReportedQuantity { encoded, basis, accuracy }
            }
            Value::Money(money) => {
                let money = Money::with_precision(money.ccy(), money.minor(), MoneyPrecision {
                    scale: money.wire_scale(), source_scale: money.source_scale(),
                    reporting_scale: money.source_scale(),
                }).map_err(|_| RecordError::Invalid("filing money accuracy binding"))?;
                Value::ReportedMoney { money, accuracy }
            }
            _ => return Err(RecordError::Invalid("accuracy requires an unbound numerical filing value")),
        }))
    }
    fn body_domain(&self, locator: &FilingLocator) -> Result<&'static [u8], RecordError> {
        if matches!(locator, FilingLocator::XbrlText { .. }) {
            return match self.0 {
                Value::Text(_) | Value::Nil(_) | Value::Withdrawn(_) => Ok(FILING_V3),
                _ => Err(RecordError::Invalid("localized XBRL locator requires a textual filing cell")),
            };
        }
        Ok(match self.0 {
            Value::Text(_) => FILING_V3,
            Value::ReportedQuantity { .. } | Value::ReportedMoney { .. } => FILING_V2,
            _ => FILING_V1,
        })
    }
    fn is_withdrawn(&self) -> bool { matches!(&self.0, Value::Withdrawn(_)) }
    fn permits_empty_token(&self) -> bool { matches!(&self.0, Value::Nil(_)) }
    fn encode(&self, out: &mut Canonical) -> Result<(), RecordError> {
        match &self.0 {
            Value::Quantity { encoded, basis } => {
                out.tag(0); out.blob(encoded); put_basis_row(out, basis);
            }
            Value::Money(money) => {
                out.tag(1); out.blob(&money.encode().map_err(|_| RecordError::Invalid("filing money encoding"))?);
            }
            Value::Nil(reason) => { out.tag(2); out.text(reason.as_str()); }
            Value::Withdrawn(reason) => { out.tag(3); out.text(reason.as_str()); }
            // Append-only v1 value tag: every existing value keeps its bytes.
            Value::Text(value) => { out.tag(7); out.text(value); }
            Value::DateSupport(support) => { out.tag(4); support.encode(out); }
            Value::ReportedQuantity { encoded, basis, accuracy } => {
                out.tag(5); out.blob(encoded); put_basis_row(out, basis); accuracy.encode(out);
            }
            Value::ReportedMoney { money, accuracy } => {
                out.tag(6); out.blob(&money.encode().map_err(|_| RecordError::Invalid("filing money encoding"))?);
                accuracy.encode(out);
            }
        }
        Ok(())
    }
    fn view(&self) -> Result<FilingValueView, RecordError> {
        Ok(match &self.0 {
            Value::Quantity { encoded, basis } => FilingValueView::Quantity {
                quantity: formats::qty::decode(encoded).map_err(|_| RecordError::Invalid("stored filing quantity"))?,
                unit: basis.unit().symbol().to_owned(), basis: basis.clone(),
            },
            Value::Money(money) => FilingValueView::Money(*money),
            Value::Nil(reason) => FilingValueView::Nil { reason: reason.clone() },
            Value::Withdrawn(reason) => FilingValueView::Withdrawn { reason: reason.clone() },
            Value::Text(value) => FilingValueView::Text(value.clone()),
            Value::DateSupport(support) => FilingValueView::DateSupport(support.clone()),
            Value::ReportedQuantity { encoded, basis, accuracy } => {
                let parts = formats::qty::decode(encoded)
                    .map_err(|_| RecordError::Invalid("stored reported filing quantity"))?;
                FilingValueView::ReportedQuantity {
                    quantity: FilingDecimal { mantissa: parts.mantissa, scale: parts.scale, source_scale: parts.source_scale },
                    unit: basis.unit().symbol().to_owned(), basis: basis.clone(), accuracy: accuracy.clone(),
                }
            }
            Value::ReportedMoney { money, accuracy } => FilingValueView::ReportedMoney {
                amount: (*money).into(), accuracy: accuracy.clone(),
            },
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FilingValueView {
    Quantity { quantity: formats::QtyParts, unit: String, basis: BasisRow },
    Money(Money), Nil { reason: ScopeId }, Withdrawn { reason: ScopeId },
    DateSupport(FilingDateSupport),
    Text(String),
    ReportedQuantity { quantity: FilingDecimal, unit: String, basis: BasisRow, accuracy: FilingAccuracy },
    ReportedMoney { amount: FilingMoney, accuracy: FilingAccuracy },
}
impl FilingValueView {
    /// Extract exact currency arithmetic while retaining any explicit source
    /// accuracy alongside it. Callers must retain that declaration or the
    /// original filing selection; lexical scales do not replace XBRL accuracy.
    /// Unknown precision supplies no numeric observation and therefore refuses.
    /// Public reported-value fields are checked before rebuilding the amount.
    pub fn exact_money(&self) -> Result<(Money, Option<&FilingAccuracy>), RecordError> {
        match self {
            Self::Money(amount) => Ok((*amount, None)),
            Self::ReportedMoney { amount, accuracy } => {
                if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0) {
                    return Err(RecordError::from(crate::error::refuse(
                        crate::RefusalCode::NotObservable, "BD-035/INV-RB-01",
                        "XBRL precision zero retains the filed token but supplies no numerical accuracy",
                    )));
                }
                let money = Money::with_precision(amount.currency, amount.minor, MoneyPrecision {
                    scale: amount.scale, source_scale: amount.source_scale,
                    reporting_scale: amount.source_scale,
                }).map_err(|_| RecordError::Invalid("reported filing money encoding"))?;
                Ok((money, Some(accuracy)))
            }
            _ => Err(RecordError::Invalid("filing value is not monetary")),
        }
    }
    /// The original source declaration, when the source supplied one. Absence
    /// on a legacy/DBF value is not an assertion of infinite accuracy.
    pub fn xbrl_accuracy(&self) -> Option<&FilingAccuracy> {
        match self {
            Self::ReportedQuantity { accuracy, .. } | Self::ReportedMoney { accuracy, .. } => Some(accuracy),
            _ => None,
        }
    }
    /// Infer the declaration's decimal places in the filed unit. Money uses
    /// major currency units, independently of its lexical encoding scale.
    pub fn xbrl_decimal_places(&self) -> Result<Option<FilingDecimalPlaces>, RecordError> {
        match self {
            Self::ReportedQuantity { quantity, accuracy, .. } =>
                accuracy.decimal_places(quantity.mantissa, quantity.scale).map(Some),
            Self::ReportedMoney { amount, accuracy } =>
                accuracy.decimal_places(amount.minor, amount.currency.minor_scale()).map(Some),
            _ => Ok(None),
        }
    }
}

/// Source-owner handoff. The constructor binds this to an actual FilingAct and
/// its raw-source provenance, and retains every input's confidentiality/rights.
#[derive(Clone)]
pub struct FilingFactSpec {
    pub key: FilingKey,
    pub world: WorldId,
    pub filing_id: ScopeId,
    pub value: FilingValue,
    pub publication_time: AvailabilityTime,
    pub raw_token: String,
    pub source_sha256: SourceSha256,
    pub extraction: FilingExtraction,
    pub confidentiality: Label,
    pub rights: RightsManifest,
    pub existence: Existence,
}
impl fmt::Debug for FilingFactSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilingFactSpec").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct FilingFact {
    id: FilingFactId,
    digest: Digest,
    spec: FilingFactSpec,
    filing_act: LegalFactId,
    filing_status: LegalStatus,
    supersedes_extraction: Option<FilingFactId>,
    reporting_scope: ScopeId,
    body: Vec<u8>,
    // Derived from the current payload and the content-addressed predecessor.
    // A parser correction still discloses the original source token.
    contains_free_text: bool,
}
impl fmt::Debug for FilingFact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilingFact").finish_non_exhaustive()
    }
}
impl FilingFact {
    /// Consumes a source-owner admission. This does not establish ledger
    /// membership, independently check the SHA-256, or authenticate the issuer.
    pub fn from_admitted_act(
        spec: FilingFactSpec, act: &LegalFact, source: &SourceRestrictions, sender_taint: &Label,
    ) -> Result<Self, RecordError> {
        Self::build(spec, act, source, sender_taint, None)
    }

    /// A new parser can correct interpretation of the same exact token and
    /// source bytes. It cannot change the issuer vintage or manufacture a
    /// withdrawal. The prior body and inherited restrictions remain immutable.
    pub fn reextract(
        previous: &Self, spec: FilingFactSpec, act: &LegalFact,
        source: &SourceRestrictions, sender_taint: &Label,
    ) -> Result<Self, RecordError> {
        if previous.world() != &spec.world { return Err(RecordError::WorldMismatch); }
        if previous.spec.key != spec.key || previous.filing_act != act.id()
            || previous.spec.filing_id != spec.filing_id
            || previous.spec.source_sha256 != spec.source_sha256
            || previous.spec.raw_token != spec.raw_token
            || previous.spec.publication_time != spec.publication_time
            || previous.spec.extraction == spec.extraction
            || previous.spec.value.is_withdrawn() != spec.value.is_withdrawn() {
            return Err(RecordError::EditNotSupersede);
        }
        Self::build(spec, act, source, sender_taint, Some(previous))
    }

    fn build(
        mut spec: FilingFactSpec, act: &LegalFact, source: &SourceRestrictions,
        sender_taint: &Label, previous: Option<&Self>,
    ) -> Result<Self, RecordError> {
        spec.key.validate()?;
        checked_text(&spec.raw_token, spec.value.permits_empty_token())?;
        if act.world() != &spec.world { return Err(RecordError::WorldMismatch); }
        let admission = act.record_spec();
        if admission.kind != LegalKind::FilingAct
            || !matches!(admission.status, LegalStatus::Filed | LegalStatus::Superseded) {
            return Err(RecordError::LegalStatusInsufficient);
        }
        if spec.filing_id != admission.instrument.identity
            || spec.publication_time != admission.time.publication_time()
            || !admission.provenance.sources.contains(&spec.source_sha256) {
            return Err(RecordError::Invalid("FilingFact must bind its FilingAct instrument, publication and source"));
        }

        let requested_label = spec.confidentiality.clone();
        let requested_rights = spec.rights.clone();
        let requested_existence = spec.existence.clone();
        spec.confidentiality = spec.confidentiality.join(&admission.confidentiality)?
            .join(&source.label)?.join(sender_taint)?;
        spec.rights = spec.rights.join(&admission.rights)?.join(&source.rights)?;
        spec.existence = join_existence(&spec.existence, &admission.existence)?;
        if let Some(previous) = previous {
            spec.confidentiality = spec.confidentiality.join(&previous.spec.confidentiality)?;
            spec.rights = spec.rights.join(&previous.spec.rights)?;
            spec.existence = join_existence(&spec.existence, &previous.spec.existence)?;
        }

        let reporting_scope = ScopeId::parse(&format!("filing-cell.{}", spec.key.cell.digest()?))?;
        let mut out = Canonical::new(spec.value.body_domain(&spec.key.cell.locator)?);
        spec.key.encode(&mut out); out.text(&spec.world.to_string());
        out.text(spec.filing_id.as_str()); spec.value.encode(&mut out)?;
        put_availability(&mut out, spec.publication_time);
        // Nil facts may have an empty source token. No trimming, numeric
        // formatting or Unicode normalization is applied to these bytes.
        out.blob(spec.raw_token.as_bytes()); out.raw(spec.source_sha256.as_bytes());
        spec.extraction.encode(&mut out); out.digest(act.id().digest());
        out.tag(if admission.status == LegalStatus::Filed { 0 } else { 1 });
        out.optional_text(previous.map(|record| record.id.as_str()));
        out.text(reporting_scope.as_str());
        out.blob(&requested_label.canonical_bytes()); out.blob(&requested_rights.canonical_bytes());
        put_existence(&mut out, &requested_existence);
        out.blob(&source.label.canonical_bytes()); out.blob(&source.rights.canonical_bytes());
        out.blob(&admission.confidentiality.canonical_bytes()); out.blob(&admission.rights.canonical_bytes());
        out.blob(&sender_taint.canonical_bytes());
        out.blob(&spec.confidentiality.canonical_bytes()); out.blob(&spec.rights.canonical_bytes());
        put_existence(&mut out, &spec.existence);
        let body = out.finish()?;
        let digest = hash(&body);
        let id = FilingFactId::parse(&format!("ff_{}", digest))?;
        let contains_free_text = matches!(spec.value.0, Value::Text(_))
            || previous.is_some_and(Self::contains_free_text);
        Ok(Self {
            id, digest, contains_free_text, spec, filing_act: act.id(), filing_status: admission.status,
            supersedes_extraction: previous.map(|record| record.id.clone()), reporting_scope, body,
        })
    }

    /// Content handles are for trusted storage owners; never use them as an
    /// unguarded public naming projection or existence oracle.
    pub fn id(&self) -> &FilingFactId { &self.id }
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn world(&self) -> &WorldId { &self.spec.world }
    pub fn verify_identity(&self) -> bool {
        hash(&self.body) == self.digest && self.id.as_str() == format!("ff_{}", self.digest)
    }

    pub(crate) fn key(&self) -> &FilingKey { &self.spec.key }
    pub(crate) const fn publication_time(&self) -> AvailabilityTime { self.spec.publication_time }
    pub(crate) const fn filing_act(&self) -> LegalFactId { self.filing_act }
    pub(crate) fn extraction(&self) -> &FilingExtraction { &self.spec.extraction }
    pub(crate) fn supersedes_extraction(&self) -> Option<&FilingFactId> { self.supersedes_extraction.as_ref() }
    pub(crate) const fn source_sha256(&self) -> SourceSha256 { self.spec.source_sha256 }
    pub(crate) fn value_is_withdrawn(&self) -> bool { self.spec.value.is_withdrawn() }
    pub(crate) fn label(&self) -> &Label { &self.spec.confidentiality }
    pub(crate) fn rights(&self) -> &RightsManifest { &self.spec.rights }
    pub(crate) fn existence(&self) -> &Existence { &self.spec.existence }

    pub(crate) fn view(&self) -> Result<FilingFactView, RecordError> {
        Ok(FilingFactView {
            id: self.id.clone(), digest: self.digest, world: self.spec.world.clone(),
            key: self.spec.key.clone(), filing_id: self.spec.filing_id.clone(),
            value: self.spec.value.view()?, publication_time: self.spec.publication_time,
            raw_token: self.spec.raw_token.clone(), source_sha256: self.spec.source_sha256,
            extraction: self.spec.extraction.clone(), filing_act: self.filing_act,
            filing_status: self.filing_status, supersedes_extraction: self.supersedes_extraction.clone(),
            reporting_scope: self.reporting_scope.clone(), contains_free_text: self.contains_free_text,
        })
    }
    pub(crate) fn contains_free_text(&self) -> bool {
        self.contains_free_text
    }
    pub fn project(
        &self, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<FilingFactView, RecordError>>, ClaimError> {
        guard(Some(GuardedOutput {
            world: self.world(), label: self.label(), existence: self.existence(),
            digest: self.digest, rights: self.rights(),
        }), context, || {
            guard_filing_payload(context, self.rights(), self.contains_free_text())?;
            self.view()
        })
    }
}

/// A text record contains both typed coordinates and a copy of source text.
/// Check both uses against the same current source rights and recipient.
pub(crate) fn guard_filing_payload(
    context: &ViewContext<'_>, rights: &RightsManifest, contains_text: bool,
) -> Result<(), RecordError> {
    guard_typed_record(context)?;
    if contains_text {
        let mut usage = context.usage.clone();
        usage.form = crate::DisclosureForm::FreeText;
        if !context.policy.rights_allow(rights, context.viewer, &usage) {
            return Err(crate::error::refuse(crate::RefusalCode::GrantConditionsExceeded,
                "G-RIGHTS", "filed text requires FreeText permission").into());
        }
    }
    Ok(())
}

fn checked_text(text: &str, allow_empty: bool) -> Result<(), RecordError> {
    if (!allow_empty && text.is_empty()) || text.len() > MAX_FILING_TEXT {
        Err(RecordError::Invalid("bounded filing text"))
    } else { Ok(()) }
}
fn join_existence(left: &Existence, right: &Existence) -> Result<Existence, RecordError> {
    match (left, right) {
        (Existence::Under(left), Existence::Under(right)) => Ok(Existence::Under(left.join(right)?)),
        _ => Ok(Existence::ContentOnly),
    }
}

/// A disclosed source value with its exact evidence, not a measurement or a
/// caller-selected "latest" fact. Historical policy selection remains explicit
/// in the catalog. The FilingAct status here belongs to the linked version; no
/// current legal status is inferred from retrieval time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingFactView {
    id: FilingFactId,
    digest: Digest,
    world: WorldId,
    key: FilingKey,
    filing_id: ScopeId,
    value: FilingValueView,
    publication_time: AvailabilityTime,
    raw_token: String,
    source_sha256: SourceSha256,
    extraction: FilingExtraction,
    filing_act: LegalFactId,
    filing_status: LegalStatus,
    supersedes_extraction: Option<FilingFactId>,
    reporting_scope: ScopeId,
    contains_free_text: bool,
}
impl FilingFactView {
    pub(crate) fn contains_free_text(&self) -> bool { self.contains_free_text }
    pub fn id(&self) -> &FilingFactId { &self.id }
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn world(&self) -> &WorldId { &self.world }
    pub fn key(&self) -> &FilingKey { &self.key }
    pub fn filing_id(&self) -> &ScopeId { &self.filing_id }
    pub fn value(&self) -> &FilingValueView { &self.value }
    pub const fn publication_time(&self) -> AvailabilityTime { self.publication_time }
    pub fn raw_token(&self) -> &str { &self.raw_token }
    pub const fn source_sha256(&self) -> SourceSha256 { self.source_sha256 }
    pub fn extraction(&self) -> &FilingExtraction { &self.extraction }
    pub const fn filing_act(&self) -> LegalFactId { self.filing_act }
    pub const fn filing_status(&self) -> LegalStatus { self.filing_status }
    pub fn supersedes_extraction(&self) -> Option<&FilingFactId> { self.supersedes_extraction.as_ref() }
    pub fn reporting_scope(&self) -> &ScopeId { &self.reporting_scope }
    pub fn source_evidence(&self) -> SourceEvidence {
        SourceEvidence::Reported {
            filing: self.id.clone(), source: self.digest, reporting_basis: self.reporting_scope.clone(),
        }
    }
    /// This boundary can only supply Reported evidence. Asking about physical
    /// truth does not promote the filed value into a measurement.
    pub fn evidence(&self, purpose: Purpose, scope: ScopeId) -> Evidence {
        Evidence::source(self.source_evidence(), purpose, scope)
    }
}

macro_rules! exact_filing_outputs {
    ($($name:ty),+ $(,)?) => {$(
        impl fpline_units::ClassifiedOutput for $name {
            const OUTPUT_CLASS: fpline_units::OutputClass = fpline_units::OutputClass::Exact;
        }
    )+};
}
exact_filing_outputs!(
    FilingRespondent, FilingForm, FilingPeriod, FilingQName, FilingDimensionValue,
    FilingLocator, FilingCell, FilingVintage, FilingKey, FilingExtraction,
    FilingDateSupport, FilingValue, FilingValueView, FilingFactSpec, FilingFact, FilingFactView,
    FilingAccuracy, FilingAccuracyDeclaration, FilingDecimalPlaces, FilingDecimal, FilingMoney,
);
