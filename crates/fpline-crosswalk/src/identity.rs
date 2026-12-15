//! Source-owned identity evidence for the M0 crosswalk (BD-072).
//!
//! Constructors bind already admitted inputs; they do not authenticate captures,
//! certify a parser, or manufacture an independent review. Filing evidence keeps
//! its actual guarded selection. Snapshot rows retain exact source grain and
//! locators, with the three BD-288 source pins distinguished explicitly.
use fpline_claim::{
    FilingAdmission, FilingExtraction, FilingForm, FilingPeriod, FilingRespondent, FilingSelection,
    QueryCut, RecordError, ScopeId, SourceRestrictions, SourceSha256,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_time::{AvailabilityTime, Instant, TimeInterval};
use std::{collections::BTreeSet, fmt};

pub const MAX_IDENTITY_TEXT: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CrosswalkError {
    Invalid(&'static str),
    Record(RecordError),
    VintageUnspecified,
    AvailabilityLookahead,
    NoProvenance,
    SourceRightsRequired,
    ConflictedLinkJoin,
    CrosswalkBelowFloor,
    NoIdentity,
}
impl CrosswalkError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Invalid(_) => None,
            Self::Record(error) => error.refusal_code(),
            Self::VintageUnspecified => Some(221),
            Self::AvailabilityLookahead => Some(208),
            Self::NoProvenance => Some(246),
            Self::SourceRightsRequired => Some(344),
            Self::ConflictedLinkJoin => Some(248),
            Self::CrosswalkBelowFloor => Some(210),
            Self::NoIdentity => Some(201),
        }
    }
}
impl From<RecordError> for CrosswalkError {
    fn from(value: RecordError) -> Self {
        Self::Record(value)
    }
}
impl fmt::Display for CrosswalkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Invalid(reason) => reason,
            Self::Record(_) => "crosswalk record contract refused",
            Self::VintageUnspecified => "crosswalk original availability is unknown",
            Self::AvailabilityLookahead => "crosswalk evidence is unavailable at the original cut",
            Self::NoProvenance => "crosswalk evidence chain is incomplete",
            Self::SourceRightsRequired => "crosswalk material source lacks its own rights pin",
            Self::ConflictedLinkJoin => "crosswalk identity is conflicted",
            Self::CrosswalkBelowFloor => {
                "crosswalk link has no qualifying support at the requested floor"
            }
            Self::NoIdentity => "no supported identity in the requested domain",
        })
    }
}
impl std::error::Error for CrosswalkError {}

macro_rules! entity_id {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
        pub struct $name(String);
        impl $name {
            pub fn parse(value: &str) -> Result<Self, CrosswalkError> {
                if value.len() != 36
                    || value.bytes().enumerate().any(|(i, b)| {
                        if matches!(i, 8 | 13 | 18 | 23) {
                            b != b'-'
                        } else {
                            !b.is_ascii_digit() && !(b'a'..=b'f').contains(&b)
                        }
                    })
                    || !value.bytes().any(|b| b != b'-' && b != b'0')
                {
                    return Err(CrosswalkError::Invalid(
                        "canonical nonnil entity UUID required",
                    ));
                }
                Ok(Self(value.to_owned()))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}
entity_id!(CompanyId);
entity_id!(KeyPointId);

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum EntityRef {
    Company(CompanyId),
    KeyPoint(KeyPointId),
}
impl EntityRef {
    pub fn parse_kind_id(kind: &str, id: &str) -> Result<Self, CrosswalkError> {
        match kind {
            "company" => Ok(Self::Company(CompanyId::parse(id)?)),
            "key_point" => Ok(Self::KeyPoint(KeyPointId::parse(id)?)),
            _ => Err(CrosswalkError::Invalid(
                "entity_kind must be company|key_point",
            )),
        }
    }
    pub fn kind_and_id(&self) -> (&'static str, &str) {
        match self {
            Self::Company(c) => ("company", c.as_str()),
            Self::KeyPoint(k) => ("key_point", k.as_str()),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum IdentifierScheme {
    FercCid,
    FercDbfRespondent,
    PhmsaOpid,
    Eia176Company,
    CerCompanyName,
    CerKeyPoint,
}
impl IdentifierScheme {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FercCid => "ferc_cid",
            Self::FercDbfRespondent => "ferc_dbf_respondent",
            Self::PhmsaOpid => "phmsa_opid",
            Self::Eia176Company => "eia176_company",
            Self::CerCompanyName => "cer_company_name",
            Self::CerKeyPoint => "cer_key_point",
        }
    }
    pub fn from_wire_str(s: &str) -> Option<Self> {
        match s {
            "ferc_cid" => Some(Self::FercCid),
            "ferc_dbf_respondent" => Some(Self::FercDbfRespondent),
            "phmsa_opid" => Some(Self::PhmsaOpid),
            "eia176_company" => Some(Self::Eia176Company),
            "cer_company_name" => Some(Self::CerCompanyName),
            "cer_key_point" => Some(Self::CerKeyPoint),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Identifier {
    scheme: IdentifierScheme,
    value: String,
}
impl Identifier {
    /// Identifier spelling is preserved. Name normalization is a comparison,
    /// never an implicit change to an issuer identifier or to a point's identity.
    pub fn new(scheme: IdentifierScheme, value: impl Into<String>) -> Result<Self, CrosswalkError> {
        let value = value.into();
        let valid = match scheme {
            IdentifierScheme::FercCid => {
                value.len() == 7
                    && value.starts_with('C')
                    && value.as_bytes()[1..].iter().all(u8::is_ascii_digit)
            }
            IdentifierScheme::FercDbfRespondent | IdentifierScheme::Eia176Company => {
                numeric_id(&value, u32::MAX)
            }
            IdentifierScheme::PhmsaOpid => numeric_id(&value, 99_999),
            IdentifierScheme::CerCompanyName | IdentifierScheme::CerKeyPoint => {
                bounded_text(&value).is_ok()
            }
        };
        if !valid {
            return Err(CrosswalkError::Invalid(
                "invalid identifier for its issuer scheme",
            ));
        }
        Ok(Self { scheme, value })
    }
    pub const fn scheme(&self) -> IdentifierScheme {
        self.scheme
    }
    pub fn value(&self) -> &str {
        &self.value
    }
}
fn numeric_id(value: &str, max: u32) -> bool {
    !value.is_empty()
        && !value.starts_with('0')
        && value.bytes().all(|b| b.is_ascii_digit())
        && value.parse::<u32>().is_ok_and(|n| n <= max)
}
pub(crate) fn compatible_entity(identifier: &Identifier, entity: &EntityRef) -> bool {
    matches!(
        (identifier.scheme, entity),
        (IdentifierScheme::CerKeyPoint, EntityRef::KeyPoint(_))
    ) || (identifier.scheme != IdentifierScheme::CerKeyPoint
        && matches!(entity, EntityRef::Company(_)))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompanyKind {
    PipelineCompany,
    Partnership,
    Parent,
    OperatorServices,
    Shipper,
    Producer,
    Ldc,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceGrain {
    FercDbfRespondent,
    PhmsaOpid,
    NpmsCountyMileage,
    Eia176Company,
    CerCompany,
    CerKeyPoint,
    MatchModel,
    MethodRegistry,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowLocator {
    pub table: String,
    pub row: String,
    pub column: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IssuerAssertion {
    pub identifier: Identifier,
    pub entity: EntityRef,
}

#[derive(Clone)]
pub struct SnapshotManifestSpec {
    pub source: Digest,
    pub opid_sha256: SourceSha256,
    pub county_mileage_sha256: SourceSha256,
    pub eia176_company_sha256: SourceSha256,
    pub vintage: ScopeId,
    pub admission: FilingAdmission,
    pub review_source: Digest,
    pub review_admission: FilingAdmission,
}
#[derive(Clone)]
pub struct SnapshotManifest {
    spec: SnapshotManifestSpec,
    digest: Digest,
}
impl SnapshotManifest {
    /// Explicit BD-288 owner handoff, not proof of independent capture or review.
    pub fn from_admitted(spec: SnapshotManifestSpec) -> Result<Self, CrosswalkError> {
        nonzero(spec.source)?;
        nonzero(spec.review_source)?;
        let mut out = Encoder::new(b"fpline.crosswalk.snapshot-manifest/1\0");
        out.digest(spec.source);
        out.raw(spec.opid_sha256.as_bytes());
        out.raw(spec.county_mileage_sha256.as_bytes());
        out.raw(spec.eia176_company_sha256.as_bytes());
        out.text(spec.vintage.as_str());
        out.digest(spec.admission.fingerprint()?);
        out.digest(spec.review_source);
        out.digest(spec.review_admission.fingerprint()?);
        Ok(Self {
            spec,
            digest: out.finish(),
        })
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
    fn check(&self, cut: &QueryCut) -> Result<(), CrosswalkError> {
        own_rights(&self.spec.admission, [self.spec.source])?;
        own_rights(&self.spec.review_admission, [self.spec.review_source])?;
        available(&self.spec.admission, cut)?;
        available(&self.spec.review_admission, cut)
    }
}
impl fmt::Debug for SnapshotManifest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SnapshotManifest").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct SnapshotRowSpec {
    pub world: WorldId,
    pub grain: SourceGrain,
    pub source_key: ScopeId,
    pub url: String,
    pub retrieved_at: Instant,
    pub raw_sha256: SourceSha256,
    /// Exact content/CAS pin supplied by the raw-object owner. This is distinct
    /// from the source SHA-256 and from the derived evidence row's identity.
    pub content_digest: Digest,
    pub schema_sha256: SourceSha256,
    pub parser: FilingExtraction,
    pub locator: RowLocator,
    pub valid: TimeInterval,
    pub admission: FilingAdmission,
    pub manifest: Option<SnapshotManifest>,
    /// A typed assertion by the source issuer for that issuer's own scheme.
    /// A name resemblance or statistical score is not such an assertion.
    pub issuer_assertion: Option<IssuerAssertion>,
}
#[derive(Clone)]
pub struct SnapshotRow {
    spec: SnapshotRowSpec,
    digest: Digest,
}
impl SnapshotRow {
    pub fn from_admitted(spec: SnapshotRowSpec) -> Result<Self, CrosswalkError> {
        url(&spec.url)?;
        nonzero(spec.content_digest)?;
        for text in [&spec.locator.table, &spec.locator.row, &spec.locator.column] {
            bounded_text(text)?;
        }
        let required: Option<fn(&SnapshotManifestSpec) -> SourceSha256> = match spec.grain {
            SourceGrain::PhmsaOpid => Some(|s: &SnapshotManifestSpec| s.opid_sha256),
            SourceGrain::NpmsCountyMileage => Some(
                (|s: &SnapshotManifestSpec| s.county_mileage_sha256)
                    as fn(&SnapshotManifestSpec) -> SourceSha256,
            ),
            SourceGrain::Eia176Company => Some(
                (|s: &SnapshotManifestSpec| s.eia176_company_sha256)
                    as fn(&SnapshotManifestSpec) -> SourceSha256,
            ),
            _ => None,
        };
        if let Some(pin) = required {
            let manifest = spec.manifest.as_ref().ok_or(CrosswalkError::NoProvenance)?;
            if pin(&manifest.spec) != spec.raw_sha256 {
                return Err(CrosswalkError::Invalid(
                    "snapshot row differs from its manifest's exact source grain",
                ));
            }
        }
        if let Some(assertion) = &spec.issuer_assertion {
            let expected = match spec.grain {
                SourceGrain::FercDbfRespondent => Some(IdentifierScheme::FercDbfRespondent),
                SourceGrain::PhmsaOpid => Some(IdentifierScheme::PhmsaOpid),
                SourceGrain::Eia176Company => Some(IdentifierScheme::Eia176Company),
                SourceGrain::CerCompany => Some(IdentifierScheme::CerCompanyName),
                SourceGrain::CerKeyPoint => Some(IdentifierScheme::CerKeyPoint),
                _ => None,
            };
            if expected != Some(assertion.identifier.scheme())
                || !compatible_entity(&assertion.identifier, &assertion.entity)
            {
                return Err(CrosswalkError::Invalid(
                    "issuer assertion does not match source grain and entity kind",
                ));
            }
        }
        let mut out = Encoder::new(b"fpline.crosswalk.snapshot-row/1\0");
        out.world(&spec.world);
        out.byte(spec.grain as u8);
        out.text(spec.source_key.as_str());
        out.text(&spec.url);
        out.time(spec.retrieved_at);
        out.raw(spec.raw_sha256.as_bytes());
        out.digest(spec.content_digest);
        out.raw(spec.schema_sha256.as_bytes());
        out.text(spec.parser.parser.as_str());
        out.text(spec.parser.parser_version.as_str());
        out.text(&spec.locator.table);
        out.text(&spec.locator.row);
        out.text(&spec.locator.column);
        out.interval(spec.valid);
        out.digest(spec.admission.fingerprint()?);
        if let Some(manifest) = &spec.manifest {
            out.byte(1);
            out.digest(manifest.digest);
        } else {
            out.byte(0);
        }
        if let Some(assertion) = &spec.issuer_assertion {
            out.byte(1);
            out.identifier(&assertion.identifier);
            out.entity(&assertion.entity);
        } else {
            out.byte(0);
        }
        Ok(Self {
            spec,
            digest: out.finish(),
        })
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
impl fmt::Debug for SnapshotRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SnapshotRow").finish_non_exhaustive()
    }
}

#[derive(Clone)]
enum EvidenceValue {
    Snapshot(Box<SnapshotRow>),
    Filing(Box<FilingEvidence>),
}

#[derive(Clone)]
struct FilingEvidence {
    selection: FilingSelection,
    entity: EntityRef,
    url: String,
    retrieved_at: Instant,
    identifier: Identifier,
}
#[derive(Clone)]
pub struct Evidence {
    value: EvidenceValue,
    id: Digest,
}
impl Evidence {
    pub fn from_snapshot(row: SnapshotRow) -> Self {
        Self {
            id: row.digest,
            value: EvidenceValue::Snapshot(Box::new(row)),
        }
    }
    pub fn from_filing(
        selection: FilingSelection,
        entity: EntityRef,
        source_url: String,
        retrieved_at: Instant,
    ) -> Result<Self, CrosswalkError> {
        url(&source_url)?;
        let fact = selection.fact();
        if !matches!(
            fact.key().cell.form,
            FilingForm::Form2
                | FilingForm::Form2A
                | FilingForm::Form3Q
                | FilingForm::Form6
                | FilingForm::Form6Q
        ) {
            return Err(CrosswalkError::Invalid(
                "FERC identity evidence requires a supported FERC form",
            ));
        }
        let FilingRespondent::Cid(cid) = &fact.key().cell.respondent else {
            return Err(CrosswalkError::Invalid(
                "FERC filing identity needs its actual CID",
            ));
        };
        let identifier = Identifier::new(IdentifierScheme::FercCid, cid.as_str())?;
        if !compatible_entity(&identifier, &entity) {
            return Err(CrosswalkError::Invalid(
                "a FERC filer is a company, not a key point",
            ));
        }
        let mut out = Encoder::new(b"fpline.crosswalk.filing-evidence/1\0");
        out.digest(selection.selection_digest());
        out.entity(&entity);
        out.text(&source_url);
        out.time(retrieved_at);
        Ok(Self {
            id: out.finish(),
            value: EvidenceValue::Filing(Box::new(FilingEvidence {
                selection,
                entity,
                url: source_url,
                retrieved_at,
                identifier,
            })),
        })
    }
    pub const fn id(&self) -> Digest {
        self.id
    }
    pub(crate) fn world(&self) -> &WorldId {
        match &self.value {
            EvidenceValue::Snapshot(row) => &row.spec.world,
            EvidenceValue::Filing(filing) => &filing.selection.scope().world,
        }
    }
    pub(crate) fn sequence(&self) -> u64 {
        match &self.value {
            EvidenceValue::Snapshot(row) => row.spec.admission.sequence,
            EvidenceValue::Filing(filing) => filing.selection.cut().sequence(),
        }
    }
    pub(crate) fn selection(&self) -> Option<&FilingSelection> {
        match &self.value {
            EvidenceValue::Filing(filing) => Some(&filing.selection),
            _ => None,
        }
    }
    pub(crate) fn restrictions(&self) -> Vec<&SourceRestrictions> {
        match &self.value {
            EvidenceValue::Filing(_) => Vec::new(),
            EvidenceValue::Snapshot(row) => {
                let mut result = vec![&row.spec.admission.restrictions];
                if let Some(manifest) = &row.spec.manifest {
                    result.push(&manifest.spec.admission.restrictions);
                    result.push(&manifest.spec.review_admission.restrictions);
                }
                result
            }
        }
    }
    pub(crate) fn check(&self, cut: &QueryCut, valid_at: Instant) -> Result<(), CrosswalkError> {
        match &self.value {
            EvidenceValue::Snapshot(row) => {
                own_rights(
                    &row.spec.admission,
                    [
                        Digest::from_bytes(*row.spec.raw_sha256.as_bytes()),
                        row.spec.content_digest,
                        Digest::from_bytes(*row.spec.schema_sha256.as_bytes()),
                    ],
                )?;
                available(&row.spec.admission, cut)?;
                if row.spec.retrieved_at > cut.at() {
                    return Err(CrosswalkError::AvailabilityLookahead);
                }
                if !row.spec.valid.contains(valid_at) {
                    return Err(CrosswalkError::NoIdentity);
                }
                if let Some(manifest) = &row.spec.manifest {
                    manifest.check(cut)?;
                }
            }
            EvidenceValue::Filing(filing) => {
                let FilingEvidence { selection, retrieved_at, .. } = filing.as_ref();
                if selection.require_operational().is_err()
                    || selection.cut().sequence() > cut.sequence()
                    || selection.cut().at() > cut.at()
                    || *retrieved_at > cut.at()
                {
                    return Err(CrosswalkError::AvailabilityLookahead);
                }
                let includes = match selection.fact().key().cell.period {
                    FilingPeriod::Instant(at) => at == valid_at,
                    FilingPeriod::Duration(valid) => valid.contains(valid_at),
                };
                if !includes {
                    return Err(CrosswalkError::NoIdentity);
                }
            }
        }
        Ok(())
    }
    pub(crate) fn supports(&self, identifier: &Identifier, entity: &EntityRef) -> bool {
        match &self.value {
            EvidenceValue::Snapshot(row) => row
                .spec
                .issuer_assertion
                .as_ref()
                .is_some_and(|a| &a.identifier == identifier && &a.entity == entity),
            EvidenceValue::Filing(filing) => &filing.identifier == identifier && &filing.entity == entity,
        }
    }
    pub(crate) fn supports_form(
        &self,
        identifier: &Identifier,
        entity: &EntityRef,
        form: &FilingForm,
    ) -> bool {
        matches!(&self.value, EvidenceValue::Filing(filing)
            if self.supports(identifier, entity) && &filing.selection.fact().key().cell.form == form)
    }
    /// The exact retained receipt must already exist when a derived record is
    /// admitted. A later query cannot repair an originally future dependency.
    pub(crate) fn check_derived_at(&self, origin: &FilingAdmission) -> Result<(), CrosswalkError> {
        let AvailabilityTime::Supported(origin_time) = origin.available_to_decider else {
            return Err(CrosswalkError::VintageUnspecified);
        };
        // Precedence must hold for every supported original time, not merely
        // for one possible ordering within overlapping uncertainty intervals.
        let at = origin_time.earliest();
        match &self.value {
            EvidenceValue::Snapshot(row) => {
                within_origin(&row.spec.admission, origin.sequence, at)?;
                if row.spec.retrieved_at > at {
                    return Err(CrosswalkError::AvailabilityLookahead);
                }
                if let Some(manifest) = &row.spec.manifest {
                    within_origin(&manifest.spec.admission, origin.sequence, at)?;
                    within_origin(&manifest.spec.review_admission, origin.sequence, at)?;
                }
            }
            EvidenceValue::Filing(filing) => {
                let FilingEvidence { selection, retrieved_at, .. } = filing.as_ref();
                if selection.cut().sequence() > origin.sequence
                    || selection.cut().at() > at
                    || *retrieved_at > at
                {
                    return Err(CrosswalkError::AvailabilityLookahead);
                }
            }
        }
        Ok(())
    }
    pub(crate) fn matches_pin(&self, grain: SourceGrain, pin: Digest) -> bool {
        matches!(&self.value, EvidenceValue::Snapshot(row) if row.spec.grain == grain && row.spec.content_digest == pin)
    }
    pub(crate) fn details(&self) -> EvidenceView {
        match &self.value {
            EvidenceValue::Snapshot(row) => EvidenceView {
                id: self.id,
                raw_sha256: row.spec.raw_sha256,
                source_url: row.spec.url.clone(),
                retrieved_at: row.spec.retrieved_at,
                parser: row.spec.parser.clone(),
                locator: EvidenceLocator::Table(row.spec.locator.clone()),
                snapshot: Some(Box::new(SnapshotView {
                    grain: row.spec.grain,
                    source_key: row.spec.source_key.clone(),
                    content_digest: row.spec.content_digest,
                    schema_sha256: row.spec.schema_sha256,
                    valid: row.spec.valid,
                    manifest: row.spec.manifest.as_ref().map(|manifest| ManifestView {
                        digest: manifest.digest(),
                        source: manifest.spec.source,
                        review_source: manifest.spec.review_source,
                        vintage: manifest.spec.vintage.clone(),
                        opid_sha256: manifest.spec.opid_sha256,
                        county_mileage_sha256: manifest.spec.county_mileage_sha256,
                        eia176_company_sha256: manifest.spec.eia176_company_sha256,
                    }),
                })),
            },
            EvidenceValue::Filing(filing) => EvidenceView {
                id: self.id,
                raw_sha256: filing.selection.fact().source_sha256(),
                source_url: filing.url.clone(),
                retrieved_at: filing.retrieved_at,
                parser: filing.selection.fact().extraction().clone(),
                locator: EvidenceLocator::Filing(filing.selection.fact().id().clone()),
                snapshot: None,
            },
        }
    }
}
impl fmt::Debug for Evidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Evidence").finish_non_exhaustive()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EvidenceLocator {
    Table(RowLocator),
    Filing(fpline_claim::FilingFactId),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceView {
    pub id: Digest,
    pub raw_sha256: SourceSha256,
    pub source_url: String,
    pub retrieved_at: Instant,
    pub parser: FilingExtraction,
    pub locator: EvidenceLocator,
    pub snapshot: Option<Box<SnapshotView>>,
}

/// Pins from the exact row in the guarded selection. A raw file can have
/// multiple locators, parser versions and independently reviewed vintages.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SnapshotView {
    pub grain: SourceGrain,
    pub source_key: ScopeId,
    pub content_digest: Digest,
    pub schema_sha256: SourceSha256,
    pub valid: TimeInterval,
    pub manifest: Option<ManifestView>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManifestView {
    pub digest: Digest,
    pub source: Digest,
    pub review_source: Digest,
    pub vintage: ScopeId,
    pub opid_sha256: SourceSha256,
    pub county_mileage_sha256: SourceSha256,
    pub eia176_company_sha256: SourceSha256,
}

pub(crate) fn bounded_text(text: &str) -> Result<(), CrosswalkError> {
    if text.trim().is_empty()
        || text.len() > MAX_IDENTITY_TEXT
        || text.chars().any(char::is_control)
    {
        Err(CrosswalkError::Invalid(
            "bounded nonempty identity text required",
        ))
    } else {
        Ok(())
    }
}
fn url(text: &str) -> Result<(), CrosswalkError> {
    bounded_text(text)?;
    if !(text.starts_with("https://") || text.starts_with("http://"))
        || text.chars().any(char::is_whitespace)
    {
        return Err(CrosswalkError::Invalid("explicit HTTP source URL required"));
    }
    Ok(())
}
pub(crate) fn nonzero(digest: Digest) -> Result<(), CrosswalkError> {
    if digest.as_bytes() == &[0; 32] {
        Err(CrosswalkError::NoProvenance)
    } else {
        Ok(())
    }
}
pub(crate) fn available(admission: &FilingAdmission, cut: &QueryCut) -> Result<(), CrosswalkError> {
    if admission.available_to_decider == AvailabilityTime::Unknown {
        return Err(CrosswalkError::VintageUnspecified);
    }
    if admission.sequence > cut.sequence() || !admission.available_to_decider.available_by(cut.at())
    {
        return Err(CrosswalkError::AvailabilityLookahead);
    }
    Ok(())
}
pub(crate) fn eligible(admission: &FilingAdmission, cut: &QueryCut) -> bool {
    admission.sequence <= cut.sequence() && admission.available_to_decider.available_by(cut.at())
}
pub(crate) fn precedes(dependency: &FilingAdmission, origin: &FilingAdmission) -> bool {
    match (dependency.available_to_decider, origin.available_to_decider) {
        (AvailabilityTime::Supported(source), AvailabilityTime::Supported(derived)) => {
            dependency.sequence <= origin.sequence && source.latest() <= derived.earliest()
        }
        _ => false,
    }
}
fn within_origin(
    admission: &FilingAdmission,
    sequence: u64,
    at: Instant,
) -> Result<(), CrosswalkError> {
    if admission.available_to_decider == AvailabilityTime::Unknown {
        return Err(CrosswalkError::VintageUnspecified);
    }
    if admission.sequence > sequence || !admission.available_to_decider.available_by(at) {
        return Err(CrosswalkError::AvailabilityLookahead);
    }
    Ok(())
}
fn own_rights(
    admission: &FilingAdmission,
    pins: impl IntoIterator<Item = Digest>,
) -> Result<(), CrosswalkError> {
    for pin in pins {
        if !admission
            .restrictions
            .rights
            .sources()
            .iter()
            .any(|right| right.source == pin)
        {
            return Err(CrosswalkError::SourceRightsRequired);
        }
    }
    Ok(())
}
pub(crate) fn evidence_set(refs: &BTreeSet<Digest>) -> Result<(), CrosswalkError> {
    if refs.is_empty() || refs.len() > 256 {
        return Err(CrosswalkError::Invalid("identity evidence count bound"));
    }
    for reference in refs {
        nonzero(*reference)?;
    }
    Ok(())
}
pub(crate) struct Encoder(Vec<u8>);
impl Encoder {
    pub(crate) fn new(domain: &[u8]) -> Self {
        Self(domain.to_vec())
    }
    pub(crate) fn byte(&mut self, value: u8) {
        self.0.push(value);
    }
    pub(crate) fn raw(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
    pub(crate) fn u64(&mut self, value: u64) {
        self.raw(&value.to_le_bytes());
    }
    pub(crate) fn text(&mut self, value: &str) {
        self.u64(value.len() as u64);
        self.raw(value.as_bytes());
    }
    pub(crate) fn digest(&mut self, value: Digest) {
        self.raw(value.as_bytes());
    }
    pub(crate) fn time(&mut self, value: Instant) {
        self.raw(&value.unix_seconds().to_le_bytes());
    }
    pub(crate) fn interval(&mut self, value: TimeInterval) {
        self.time(value.start());
        self.time(value.end());
    }
    pub(crate) fn world(&mut self, value: &WorldId) {
        self.text(&value.to_string());
    }
    pub(crate) fn identifier(&mut self, value: &Identifier) {
        self.text(value.scheme.as_str());
        self.text(&value.value);
    }
    pub(crate) fn entity(&mut self, value: &EntityRef) {
        match value {
            EntityRef::Company(id) => {
                self.byte(0);
                self.text(id.as_str());
            }
            EntityRef::KeyPoint(id) => {
                self.byte(1);
                self.text(id.as_str());
            }
        }
    }
    pub(crate) fn references(&mut self, values: &BTreeSet<Digest>) {
        self.u64(values.len() as u64);
        for value in values {
            self.digest(*value);
        }
    }
    pub(crate) fn finish(self) -> Digest {
        hash(&self.0)
    }
}
