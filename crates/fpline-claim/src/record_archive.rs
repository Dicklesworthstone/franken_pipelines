//! Guarded canonical bodies for persistence owners.
//!
//! A body is released only as an Artifact under current disclosure. Every
//! transitive source grant must authorize the exact record digest as a byte
//! object, even if the caller supplied an empty or field-only source use.
//! Storage confidentiality, access auditing and trusted expected identities
//! remain responsibilities of the persistence and session owners.
use crate::{
    ClaimError, DisclosureForm, DisclosureVenue, Existence, GuardedOutput, Label,
    Projected, RecordError, RightsManifest, ViewContext, guard,
};
use crate::record::{MAX_RECORD_BYTES, guard_named_record};
use fpline_units::{ClassifiedOutput, Digest, OutputClass, WorldId, hash};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordArchiveKind { LegalFact, FilingFact, Claim }
impl RecordArchiveKind {
    fn prefix(self) -> &'static str {
        match self { Self::LegalFact => "lf_", Self::FilingFact => "ff_", Self::Claim => "clm_" }
    }
    fn accepts_body(self, body: &[u8]) -> bool {
        match self {
            Self::LegalFact => body.starts_with(b"fpline.legal-record/1\0"),
            Self::FilingFact => body.starts_with(b"fpline.filing-fact/1\0")
                || body.starts_with(b"fpline.filing-fact/2\0")
                || body.starts_with(b"fpline.filing-fact/3\0"),
            Self::Claim => body.starts_with(b"fpline.claim-record/1\0")
                || body.starts_with(b"fpline.claim-record/2\0"),
        }
    }
}

/// Effective disclosure metadata accompanying a guarded canonical archive.
/// A persistence owner may retain this in its authenticated record index and
/// apply the current policy before opening or checking sensitive source bytes.
///
/// Public fields permit bounded storage decoding, not self-authorization. A
/// decoded header must be authenticated by its retained authority envelope and
/// checked against the restored record before releasing content. This header
/// carries no policy snapshot, recipient grant or issuer approval.
#[derive(Clone, Eq, PartialEq)]
pub struct RecordDisclosure {
    pub world: WorldId,
    pub label: Label,
    pub rights: RightsManifest,
    pub existence: Existence,
    pub digest: Digest,
}
impl std::fmt::Debug for RecordDisclosure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordDisclosure").finish_non_exhaustive()
    }
}

/// Complete canonical bytes already admitted by the current disclosure guard.
/// Debug intentionally reveals no body, record identity, world or locator.
/// This is a value for the storage owner, not proof of a durable write, source
/// authenticity, issuer authority, or continued entitlement after export.
#[derive(Clone)]
pub struct RecordArchive {
    kind: RecordArchiveKind,
    id: String,
    world: WorldId,
    digest: Digest,
    body: Vec<u8>,
    disclosure: RecordDisclosure,
}
impl std::fmt::Debug for RecordArchive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordArchive").finish_non_exhaustive()
    }
}
impl RecordArchive {
    pub const fn kind(&self) -> RecordArchiveKind { self.kind }
    pub fn id(&self) -> &str { &self.id }
    pub fn world(&self) -> &WorldId { &self.world }
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn body(&self) -> &[u8] { &self.body }
    pub fn into_body(self) -> Vec<u8> { self.body }
    /// Storage metadata admitted under the same full-artifact guard as `body`.
    /// Current access must still be checked on every later read.
    pub fn disclosure_for_storage(&self) -> &RecordDisclosure { &self.disclosure }

    /// Materialize only inside the archive guard, after any record-specific
    /// semantic gate. Identity verification does not itself authorize export.
    pub(crate) fn from_canonical(
        output: GuardedOutput<'_>, kind: RecordArchiveKind, id: &str, body: &[u8],
    ) -> Result<Self, RecordError> {
        if body.len() > MAX_RECORD_BYTES || !kind.accepts_body(body)
            || hash(body) != output.digest
            || id != format!("{}{}", kind.prefix(), output.digest) {
            return Err(RecordError::Invalid("canonical archive identity"));
        }
        Ok(Self {
            kind, id: id.to_owned(), world: output.world.clone(),
            digest: output.digest, body: body.to_vec(),
            disclosure: RecordDisclosure {
                world: output.world.clone(), label: output.label.clone(),
                rights: output.rights.clone(), existence: output.existence.clone(),
                digest: output.digest,
            },
        })
    }
}
impl ClassifiedOutput for RecordArchive { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
impl ClassifiedOutput for RecordArchiveKind { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
impl ClassifiedOutput for RecordDisclosure { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }

pub(crate) fn project_record_archive(
    output: GuardedOutput<'_>, kind: RecordArchiveKind, id: &str,
    body: &[u8], context: &ViewContext<'_>,
) -> Result<Projected<Result<RecordArchive, RecordError>>, ClaimError> {
    guard_record_archive(output, context, || RecordArchive::from_canonical(output, kind, id, body))
}

/// The common whole-body authorization gate. The lazy callback lets numerical
/// Claims apply G-EXEC and their intended-use guard before any bytes are copied.
pub(crate) fn guard_record_archive<T>(
    output: GuardedOutput<'_>, context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, RecordError>,
) -> Result<Projected<Result<T, RecordError>>, ClaimError> {
    let mut usage = context.usage.clone();
    // Do not turn an originally public operation into a private one when
    // replacing its delivery form with the actual Artifact form.
    if matches!(usage.form, DisclosureForm::PublicLeaderboard
        | DisclosureForm::PublicReplay | DisclosureForm::RobotDocs
        | DisclosureForm::UnnamedPublication) && !usage.venue.is_public() {
        let name = match &usage.venue {
            DisclosureVenue::Internal(name) | DisclosureVenue::External(name)
                | DisclosureVenue::Public(name) => name.clone(),
        };
        usage.venue = DisclosureVenue::Public(name);
    }
    usage.form = DisclosureForm::Artifact;
    for source in output.rights.sources() {
        usage.sources.entry(*source).or_default().byte_objects.insert(output.digest);
    }
    let archive_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
    guard(Some(output), &archive_context, || {
        guard_named_record(&archive_context)?;
        materialize()
    })
}
