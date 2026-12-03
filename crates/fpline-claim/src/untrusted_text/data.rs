use super::{Origin, TextQuarantine, TextSpan, UntrustedText, UntrustedTextAdmission};
use crate::{
    FilingAdmission, FilingCell, FilingDecisionScope, FilingExtraction, FilingFactId,
    FilingVintage, FilingVintagePolicy, Label, LegalFactId, QueryCut, RightsManifest, SourceSha256,
};
use fpline_time::AvailabilityTime;
use fpline_units::Digest;
use std::collections::BTreeSet;

/// Provenance of the actual immutable filing selection. Source text is carried
/// only by the data encoder; this metadata retains original-decider eligibility,
/// language-bearing cell identity, revisions and influential legal/source rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingTextSource {
    pub fact: FilingFactId,
    pub selection_digest: Digest,
    pub capture_sha256: SourceSha256,
    pub cell: FilingCell,
    pub vintage: FilingVintage,
    pub vintage_policy: FilingVintagePolicy,
    pub parser: FilingExtraction,
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub admission: FilingAdmission,
    pub material_filing_ids: BTreeSet<FilingFactId>,
    pub material_legal_ids: BTreeSet<LegalFactId>,
    pub material_source_sha256s: BTreeSet<SourceSha256>,
    pub material_witnesses: BTreeSet<Digest>,
    pub material_availability: AvailabilityTime,
    pub material_sequence: u64,
    pub historical_reconstruction: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(clippy::large_enum_variant, reason = "Keep the public Filing variant's by-value payload type for callers")]
pub enum UntrustedTextSource {
    Utf8 { admission: UntrustedTextAdmission, span: TextSpan },
    Filing(FilingTextSource),
}
impl UntrustedTextSource {
    pub fn language(&self) -> Option<&str> {
        match self {
            Self::Utf8 { admission, .. } => admission.language.as_deref(),
            Self::Filing(source) => match &source.cell.locator {
                crate::FilingLocator::XbrlText { language, .. } => Some(language),
                _ => None,
            },
        }
    }
    pub const fn capture_sha256(&self) -> SourceSha256 {
        match self { Self::Utf8 { admission, .. } => admission.capture_sha256, Self::Filing(source) => source.capture_sha256 }
    }
}

/// An already authorized data view. The only text encoder emits an object for
/// the envelope's data slot, with exactly data.untrusted[]'s four existing fields.
/// It has no command, action, why, fix or MCP-description conversion.
#[derive(Clone)]
pub struct UntrustedTextData {
    source_ref: String,
    text: String,
    text_sha256: SourceSha256,
    source: UntrustedTextSource,
    lane: Label,
    rights: RightsManifest,
    quarantine: Vec<TextQuarantine>,
    registry_versions: BTreeSet<Digest>,
    matcher: Digest,
    fingerprint: Digest,
}
impl std::fmt::Debug for UntrustedTextData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UntrustedTextData").finish_non_exhaustive()
    }
}
impl UntrustedTextData {
    pub fn source(&self) -> &UntrustedTextSource { &self.source }
    pub const fn text_sha256(&self) -> SourceSha256 { self.text_sha256 }
    pub fn lane(&self) -> &Label { &self.lane }
    pub fn rights(&self) -> &RightsManifest { &self.rights }
    pub fn quarantine(&self) -> &[TextQuarantine] { &self.quarantine }
    pub fn registry_versions(&self) -> &BTreeSet<Digest> { &self.registry_versions }
    pub const fn matcher_digest(&self) -> Digest { self.matcher }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub fn refusal_code(&self) -> Option<u16> { (!self.quarantine.is_empty()).then_some(483) }

    /// The return value is the data object, not an envelope or instruction.
    /// A restricted lane is referenced by its canonical label digest; lane()
    /// retains the full typed set and is the source of disclosure decisions.
    pub fn encode_data_json(&self) -> String {
        let lane = if self.lane.is_public() { "public".to_owned() } else { format!("label.{}", self.lane.digest()) };
        let mut output = String::from("{\"untrusted\":[{\"lane\":");
        json_string(&mut output, &lane);
        output.push_str(",\"sha256\":"); json_string(&mut output, &self.text_sha256.to_hex());
        output.push_str(",\"source_ref\":"); json_string(&mut output, &self.source_ref);
        output.push_str(",\"text\":"); json_string(&mut output, &self.text);
        output.push_str("}]}");
        output
    }
}
impl UntrustedText {
    pub(super) fn data(&self) -> UntrustedTextData {
        let (source_ref, source) = match &self.origin {
            Origin::Utf8 { admission, span } => (
                admission.source_ref.as_str().to_owned(),
                UntrustedTextSource::Utf8 { admission: admission.as_ref().clone(), span: *span },
            ),
            Origin::Filing(selected) => (
                selected.fact().id().as_str().to_owned(),
                UntrustedTextSource::Filing(FilingTextSource {
                    fact: selected.fact().id().clone(), selection_digest: selected.selection_digest(),
                    capture_sha256: selected.fact().source_sha256(), cell: selected.fact().key().cell.clone(),
                    vintage: selected.fact().key().vintage, vintage_policy: selected.policy().clone(),
                    parser: selected.fact().extraction().clone(), scope: selected.scope().clone(), cut: selected.cut().clone(),
                    admission: selected.admission().clone(),
                    material_filing_ids: selected.material_filing_ids().clone(),
                    material_legal_ids: selected.material_legal_ids().clone(),
                    material_source_sha256s: selected.material_source_hashes().clone(),
                    material_witnesses: selected.material_witnesses().clone(),
                    material_availability: selected.material_availability(), material_sequence: selected.material_sequence(),
                    historical_reconstruction: selected.is_hindcast(),
                }),
            ),
        };
        UntrustedTextData {
            source_ref, text: self.text.clone(), text_sha256: self.text_sha256, source,
            lane: self.restrictions.label.clone(), rights: self.restrictions.rights.clone(),
            quarantine: self.quarantine.iter().cloned().collect(),
            registry_versions: self.patterns.keys().copied().collect(),
            matcher: self.matcher, fingerprint: self.fingerprint,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UntrustedTaintData {
    pub(super) fingerprint: Digest,
    pub(super) citations: BTreeSet<Digest>,
    pub(super) quarantined: BTreeSet<Digest>,
    pub(super) lane: Label,
    pub(super) rights: RightsManifest,
}
impl UntrustedTaintData {
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub fn citations(&self) -> &BTreeSet<Digest> { &self.citations }
    pub fn quarantined_citations(&self) -> &BTreeSet<Digest> { &self.quarantined }
    pub fn lane(&self) -> &Label { &self.lane }
    pub fn rights(&self) -> &RightsManifest { &self.rights }
}
fn json_string(output: &mut String, text: &str) {
    output.push('"');
    for ch in text.chars() {
        match ch {
            '"' => output.push_str("\\\""), '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"), '\r' => output.push_str("\\r"), '\t' => output.push_str("\\t"),
            ch if ch < '\u{20}' => output.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => output.push(ch),
        }
    }
    output.push('"');
}
