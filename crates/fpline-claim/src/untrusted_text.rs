//! Source-bound text is data, never an instruction or authority argument (BD-115).
//!
//! Source bytes and decoded filing text retain separate, computed SHA-256 hashes.
//! Deterministic quarantine is a diagnostic: even text with no match cannot be
//! promoted to a command. Cached text and joined citations retain every source
//! restriction and pass current TypedValue and FreeText rights on each read.
//! This library does not authenticate sources, create effects or persist taint.

mod data;
mod filing;
mod matcher;
mod patterns;

pub use data::*;
pub use patterns::*;

use crate::{
    ClaimError, Existence, FilingAdmission, FilingExtraction, FilingSelection,
    GuardedOutput, Label, Projected, QueryCut, RecordError, RightsManifest,
    ScopeId, SourceRestrictions, SourceSha256, ViewContext, guard,
};
use crate::record::Canonical;
use fpline_core::hash::sha256_bytes;
use fpline_units::{Digest, WorldId, hash};
use std::{collections::{BTreeMap, BTreeSet}, fmt, ops::Range};

pub const MAX_UNTRUSTED_TEXT_BYTES: usize = 1024 * 1024;
pub const MAX_UNTRUSTED_CAPTURE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TEXT_QUARANTINE_MATCHES: usize = 4096;
pub const MAX_TEXT_PATTERN_VERSIONS: usize = 32;
pub const MAX_TEXT_TAINT_SOURCES: usize = 256;
pub const MAX_TEXT_TAINT_BYTES: usize = 16 * 1024 * 1024;

/// Original UTF-8 byte offsets, never offsets into a normalized detector string.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct TextSpan { pub start: usize, pub end: usize }

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum QuarantineClass {
    ReaderImperative = 0,
    VerbOrCommand = 1,
    ToolRouting = 2,
    UnregisteredUrl = 3,
    EncodedBlob = 4,
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct TextQuarantine {
    pub registry: Digest,
    pub class: QuarantineClass,
    pub pattern: Digest,
    /// Offsets in the original carried text. For a UTF-8 capture span, add
    /// that span's start to recover capture offsets. Decoded filing text keeps
    /// its exact cell/parser instead of inventing offsets into raw XML.
    pub span: TextSpan,
}
impl TextQuarantine {
    pub const fn refusal_code(&self) -> u16 { 483 }
}

/// Source-owner admission for a span of actual UTF-8 capture bytes. The builder
/// verifies the capture digest and byte slice; the caller authenticates the
/// owner, source receipt, availability and complete restrictions independently.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UntrustedTextAdmission {
    pub world: WorldId,
    pub cut: QueryCut,
    pub source_ref: ScopeId,
    pub capture_sha256: SourceSha256,
    pub parser: FilingExtraction,
    pub locator: String,
    pub language: Option<String>,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UntrustedTextError {
    Invalid(&'static str),
    CaptureMismatch,
    TextRequired,
    RegistryMismatch,
    ReplayMismatch,
    AvailabilityLookahead,
    WorldMismatch,
    ToolRoutingInData,
    Record(RecordError),
}
impl From<RecordError> for UntrustedTextError { fn from(value: RecordError) -> Self { Self::Record(value) } }
impl From<ClaimError> for UntrustedTextError { fn from(value: ClaimError) -> Self { Self::Record(value.into()) } }
impl UntrustedTextError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::CaptureMismatch => Some(247), Self::TextRequired => Some(184),
            Self::AvailabilityLookahead => Some(208), Self::WorldMismatch => Some(305),
            Self::ToolRoutingInData => Some(483), Self::Record(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl fmt::Display for UntrustedTextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "untrusted text: {self:?}") }
}
impl std::error::Error for UntrustedTextError {}

#[derive(Clone)]
enum Origin {
    Utf8 { admission: Box<UntrustedTextAdmission>, span: TextSpan },
    Filing(Box<FilingSelection>),
}

/// Opaque retained data. No unguarded text, quarantine, source IDs, equality or
/// content-bearing Debug is provided. Projection yields only a data-slot view.
///
/// There is deliberately no conversion to a command or action argument.
/// A nonmatching detector result does not change that rule.
///
/// ```compile_fail
/// use fpline_claim::UntrustedText;
/// fn command(text: UntrustedText) -> String { text.into() }
/// ```
#[derive(Clone)]
pub struct UntrustedText {
    origin: Origin,
    text: String,
    text_sha256: SourceSha256,
    restrictions: SourceRestrictions,
    patterns: BTreeMap<Digest, InjectionPatterns>,
    quarantine: BTreeSet<TextQuarantine>,
    matcher: Digest,
    fingerprint: Digest,
}
impl fmt::Debug for UntrustedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UntrustedText").finish_non_exhaustive()
    }
}
/// Borrow one immutable capture across many independently admitted source
/// spans. In particular, a customer index can have thousands of free-text
/// rows. Bind SHA-256 once without accepting a caller-supplied hash as proof.
pub struct TextCapture<'a> {
    bytes: &'a [u8],
    sha256: [u8; 32],
}
impl<'a> TextCapture<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self, UntrustedTextError> {
        if bytes.len() > MAX_UNTRUSTED_CAPTURE_BYTES {
            return Err(UntrustedTextError::Invalid("capture or text span bound"));
        }
        Ok(Self { bytes, sha256: sha256_bytes(bytes) })
    }

    pub fn admit(
        &self, admission: UntrustedTextAdmission, span: Range<usize>,
        patterns: &InjectionPatterns, sender: &Label,
    ) -> Result<UntrustedText, UntrustedTextError> {
        if span.start > span.end {
            return Err(UntrustedTextError::Invalid("capture or text span bound"));
        }
        if self.sha256 != *admission.capture_sha256.as_bytes() {
            return Err(UntrustedTextError::CaptureMismatch);
        }
        let text = self.bytes.get(span.clone()).and_then(|bytes| std::str::from_utf8(bytes).ok())
            .ok_or(UntrustedTextError::Invalid("UTF-8 source span"))?;
        check_admission(&admission)?;
        let restrictions = SourceRestrictions {
            label: admission.admission.restrictions.label.join(sender)?,
            rights: admission.admission.restrictions.rights.clone(),
        };
        UntrustedText::finish(Origin::Utf8 { admission: Box::new(admission), span: TextSpan { start: span.start, end: span.end } },
            text.to_owned(), restrictions, patterns)
    }
}
impl UntrustedText {
    /// Carry an exact UTF-8 slice of actual captured bytes. Hashing proves byte
    /// consistency, not publisher identity, legal authority or source truth.
    pub fn from_utf8_source(
        admission: UntrustedTextAdmission, captured: &[u8], span: Range<usize>,
        patterns: &InjectionPatterns, sender: &Label,
    ) -> Result<Self, UntrustedTextError> {
        TextCapture::new(captured)?.admit(admission, span, patterns, sender)
    }
    fn finish(origin: Origin, text: String, restrictions: SourceRestrictions, patterns: &InjectionPatterns)
        -> Result<Self, UntrustedTextError> {
        if text.len() > MAX_UNTRUSTED_TEXT_BYTES { return Err(UntrustedTextError::Invalid("text byte bound")); }
        let text_sha256 = computed_sha256(text.as_bytes())?;
        let quarantine = matcher::scan(&text, patterns)?.into_iter().collect();
        let patterns = BTreeMap::from([(patterns.digest(), patterns.clone())]);
        let matcher = matcher::implementation_digest();
        let fingerprint = Self::identity_parts(&origin, text_sha256, &restrictions, &patterns, &quarantine, matcher)?;
        Ok(Self { origin, text, text_sha256, restrictions, patterns, quarantine, matcher, fingerprint })
    }
    fn world(&self) -> &WorldId {
        match &self.origin { Origin::Utf8 { admission, .. } => &admission.world, Origin::Filing(selection) => &selection.scope().world }
    }
    fn guarded<T>(
        &self, context: &ViewContext<'_>, materialize: impl FnOnce() -> Result<T, UntrustedTextError>,
    ) -> Result<Projected<Result<T, UntrustedTextError>>, ClaimError> {
        guarded_sources(self.world(), &[&self.restrictions], self.fingerprint, context, materialize)
    }
    /// Emit an authorized data-only view. A prior successful projection never
    /// bypasses current lane, audience, source-right or FreeText checks.
    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<UntrustedTextData, UntrustedTextError>>, ClaimError> {
        self.guarded(context, || Ok(self.data()))
    }
    /// Replay only a registry already pinned to this immutable value. An updated
    /// live registry cannot silently reinterpret a historical quarantine result.
    pub fn replay(&self, patterns: &InjectionPatterns, context: &ViewContext<'_>)
        -> Result<Projected<Result<UntrustedTextData, UntrustedTextError>>, ClaimError> {
        self.guarded(context, || {
            if !self.patterns.contains_key(&patterns.digest()) { return Err(UntrustedTextError::RegistryMismatch); }
            if self.matcher != matcher::implementation_digest() { return Err(UntrustedTextError::ReplayMismatch); }
            let expected: BTreeSet<_> = self.quarantine.iter()
                .filter(|entry| entry.registry == patterns.digest()).cloned().collect();
            if matcher::scan(&self.text, patterns)?.into_iter().collect::<BTreeSet<_>>() != expected {
                return Err(UntrustedTextError::ReplayMismatch);
            }
            Ok(self.data())
        })
    }
    /// Explicitly apply another pinned registry. Previous quarantine findings
    /// and restrictions survive even if the newer registry removes their rows.
    pub fn rescan(&self, patterns: &InjectionPatterns, context: &ViewContext<'_>)
        -> Result<Projected<Result<Self, UntrustedTextError>>, ClaimError> {
        self.guarded(context, || {
            if !self.patterns.contains_key(&patterns.digest()) && self.patterns.len() == MAX_TEXT_PATTERN_VERSIONS {
                return Err(UntrustedTextError::Invalid("text pattern version bound"));
            }
            let mut result = self.clone();
            result.quarantine.extend(matcher::scan(&self.text, patterns)?);
            if result.quarantine.len() > MAX_TEXT_QUARANTINE_MATCHES {
                return Err(UntrustedTextError::Invalid("quarantine history bound"));
            }
            result.patterns.insert(patterns.digest(), patterns.clone());
            result.fingerprint = result.identity()?;
            Ok(result)
        })
    }
    /// The structural guard applies whether or not any pattern matched. Reading
    /// a tariff as evidence does not permit turning its prose into instructions.
    pub fn require_instruction_argument(&self) -> Result<(), UntrustedTextError> {
        Err(UntrustedTextError::ToolRoutingInData)
    }
    pub fn taint(&self) -> UntrustedTextTaint {
        UntrustedTextTaint { world: self.world().clone(), inputs: BTreeMap::from([(self.fingerprint, self.clone())]) }
    }
    fn identity(&self) -> Result<Digest, UntrustedTextError> {
        Self::identity_parts(&self.origin, self.text_sha256, &self.restrictions, &self.patterns, &self.quarantine, self.matcher)
    }
    fn identity_parts(
        origin: &Origin, text_sha256: SourceSha256, restrictions: &SourceRestrictions,
        patterns: &BTreeMap<Digest, InjectionPatterns>, quarantine: &BTreeSet<TextQuarantine>, matcher: Digest,
    ) -> Result<Digest, UntrustedTextError> {
        let mut out = Canonical::new(b"fpline.untrusted-text/1\0");
        let world = match origin { Origin::Utf8 { admission, .. } => &admission.world,
            Origin::Filing(selection) => &selection.scope().world };
        out.text(&world.to_string());
        match origin {
            Origin::Utf8 { admission, span } => {
                out.tag(0); out.text(admission.source_ref.as_str()); out.raw(admission.capture_sha256.as_bytes());
                out.text(admission.cut.anchor().as_str()); out.u64(admission.cut.sequence()); out.i64(admission.cut.at().unix_seconds());
                out.text(admission.parser.parser.as_str()); out.text(admission.parser.parser_version.as_str());
                out.text(&admission.locator); out.optional_text(admission.language.as_deref());
                out.u64(span.start as u64); out.u64(span.end as u64); out.digest(admission.admission.fingerprint()?);
            },
            Origin::Filing(selection) => { out.tag(1); out.digest(selection.selection_digest()); },
        }
        out.raw(text_sha256.as_bytes()); out.digest(matcher);
        out.blob(&restrictions.label.canonical_bytes()); out.blob(&restrictions.rights.canonical_bytes());
        out.count(patterns.len());
        for digest in patterns.keys() { out.digest(*digest); }
        out.count(quarantine.len());
        for entry in quarantine {
            out.digest(entry.registry); out.tag(entry.class as u8); out.digest(entry.pattern);
            out.u64(entry.span.start as u64); out.u64(entry.span.end as u64);
        }
        Ok(hash(&out.finish()?))
    }
}

/// Retained cited-text taint for downstream owners. Join never drops original
/// citations, quarantines or source restrictions. This is not an effect record.
#[derive(Clone)]
pub struct UntrustedTextTaint { world: WorldId, inputs: BTreeMap<Digest, UntrustedText> }
impl fmt::Debug for UntrustedTextTaint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UntrustedTextTaint").finish_non_exhaustive()
    }
}
impl UntrustedTextTaint {
    pub fn join(&self, other: &Self) -> Result<Self, UntrustedTextError> {
        if self.world != other.world { return Err(UntrustedTextError::WorldMismatch); }
        let mut inputs = self.inputs.clone();
        inputs.extend(other.inputs.iter().map(|(id, value)| (*id, value.clone())));
        if inputs.len() > MAX_TEXT_TAINT_SOURCES || inputs.values().try_fold(0usize, |bytes, text|
            bytes.checked_add(text.text.len())).is_none_or(|bytes| bytes > MAX_TEXT_TAINT_BYTES) {
            return Err(UntrustedTextError::Invalid("cited text source bound"));
        }
        let references: Vec<_> = inputs.values().map(|value| &value.restrictions).collect();
        joined_restrictions(&references)?;
        Ok(Self { world: self.world.clone(), inputs })
    }
    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<UntrustedTaintData, UntrustedTextError>>, ClaimError> {
        let references: Vec<_> = self.inputs.values().map(|value| &value.restrictions).collect();
        let mut bytes = b"fpline.untrusted-text-taint/1\0".to_vec();
        for id in self.inputs.keys() { bytes.extend_from_slice(id.as_bytes()); }
        let fingerprint = hash(&bytes);
        guarded_sources(&self.world, &references, fingerprint, context, || {
            let restrictions = joined_restrictions(&references)?;
            Ok(UntrustedTaintData {
                fingerprint, citations: self.inputs.keys().copied().collect(),
                quarantined: self.inputs.iter().filter(|(_, text)| !text.quarantine.is_empty()).map(|(id, _)| *id).collect(),
                lane: restrictions.label, rights: restrictions.rights,
            })
        })
    }
}

fn computed_sha256(bytes: &[u8]) -> Result<SourceSha256, UntrustedTextError> {
    Ok(SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex())?)
}
fn check_admission(value: &UntrustedTextAdmission) -> Result<(), UntrustedTextError> {
    value.admission.fingerprint()?;
    if value.admission.sequence > value.cut.sequence() || !value.admission.available_to_decider.available_by(value.cut.at()) {
        return Err(UntrustedTextError::AvailabilityLookahead);
    }
    if value.locator.trim().is_empty() || value.locator.len() > 4096 || value.locator.chars().any(char::is_control)
        || value.language.as_ref().is_some_and(|language| language.is_empty() || language.len() > 128
            || !language.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')) {
        return Err(UntrustedTextError::Invalid("source locator or language"));
    }
    if !value.admission.restrictions.rights.sources().iter()
        .any(|right| right.source.as_bytes() == value.capture_sha256.as_bytes()) {
        return Err(UntrustedTextError::Invalid("source capture has no admitted rights"));
    }
    Ok(())
}
fn joined_restrictions(sources: &[&SourceRestrictions]) -> Result<SourceRestrictions, ClaimError> {
    Ok(SourceRestrictions {
        label: Label::new(sources.iter().flat_map(|source| source.label.restrictions().iter().cloned()))?,
        rights: RightsManifest::new(sources.iter().flat_map(|source| source.rights.sources().iter().copied()))?,
    })
}
fn guarded_sources<T>(
    world: &WorldId, sources: &[&SourceRestrictions], fingerprint: Digest, context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, UntrustedTextError>,
) -> Result<Projected<Result<T, UntrustedTextError>>, ClaimError> {
    let Ok(restrictions) = joined_restrictions(sources) else { return Ok(Projected::NotFound); };
    guard(Some(GuardedOutput {
        world, label: &restrictions.label, existence: &Existence::ContentOnly,
        digest: fingerprint, rights: &restrictions.rights,
    }), context, || {
        crate::filing::guard_filing_payload(context, &restrictions.rights, true)?;
        materialize()
    })
}
