//! Strict canonical JSON decoder and replay store for admitted `fpline-claim` witness records.
//!
//! Every `LegalFact`, `FilingFact`, `FilingRevision`, `FilingOrderInputs`, `DisclosurePolicy`,
//! and domain specification wrapper is validated through the real public `from_admitted*` and
//! `new` constructors without exposing or bypassing sealed witness fields (`FilingSelection`,
//! `LegalIntervalSelection`). Authority sequence numbers and witness digests always come from
//! the owning committed ledger entry passed via [`WitnessEntry`], never from untrusted JSON.
use fpline_claim::{
    AdmittedFilingFact, AdmittedLegalVersion, ClaimError, DisclosureForm, DisclosurePolicy,
    DisclosureUse, DisclosureVenue, EntitlementAccess, EntitlementGrant, Existence, FilingAccuracy, FilingAdmission,
    FilingCell, FilingDateSupport, FilingDecisionScope, FilingDimensionValue, FilingExtraction,
    FilingFact, FilingFactId, FilingFactSpec, FilingForm, FilingHistory, FilingKey, FilingLocator,
    FilingOrderInputs, FilingPeriod, FilingPublicationProof, FilingQName, FilingQuery,
    FilingQueryError, FilingReadMode, FilingRespondent, FilingRevision, FilingSelection,
    FilingValue, FilingVintage, FilingVintagePolicy, Issuer, IssuerAct, IssuerActOrigin,
    Jurisdiction, Label, LegalChange, LegalFact, LegalFactId, LegalFactSpec, LegalHistory,
    LegalInstrument, LegalIntervalSelection, LegalKind, LegalPayload, LegalRecordSupport,
    LegalStatus, LegalWitness, Projected, QueryCut, Recipient, RecordError, RecordInputId,
    RecordProvenance, RecordRecipe, RecordTruth, RecordedIssuerAct, RefundResolution, Restriction,
    Retroactivity, RightsGrant, RightsManifest, ScopeId, SourceRestrictions, SourceRights,
    SourceSha256, SourceUse, TransformId, ViewContext, ViewerContext, check_ingest_label,
};
use fpline_core::ids::ReceiptId;
use fpline_core::rate_basis::{
    RateBasisAuthority, RateBasisAuthorityStatus, RateBasisCustomerScope, RateBasisDisposition,
    RateBasisError, RateBasisEvidence, RateBasisHandoff, RateBasisInterval, RateBasisKind,
    RateBasisKnowledgeCut, RateBasisMovement, RateBasisService, RateBasisSourceDigest,
    RateBasisUnresolvedReason,
};
use fpline_core::{BasisId, ClaimId, Digest, RuntimeId, WorldId};
use fpline_formats::json::{self, Value};
use fpline_money::{Ccy, Money, MoneyPrecision, Price};
use fpline_time::{
    AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval,
    TimeSource,
};
use fpline_units::{
    BasisDefinition, BasisRow, BtuDef, DurationKind, EnergyKind, ExactQty, FractionDeltaKind,
    FractionKind, GasBase, GasVolume, KindAndBasis, LengthKind, LiqBasis, LiquidVolume, PowerKind,
    PressureAbs, PressureKind, PressureUnit, Rational, Registry, Source, TempAbs, TempAbsKind,
    TempDeltaKind, Unit, VolumeDistance, WaterBasis,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

mod w24;
mod w25;
mod w26;
pub use w24::*;
pub use w25::*;
pub use w26::*;

/// All twenty-five `filing.ingest` `record_kind` identifiers stored under `witness.<kind>` in `CELL-FIL`.
pub const WITNESS_RECORD_KINDS: &[&str] = &[
    "admitted_legal_act",
    "admitted_legal_fact",
    "admitted_filing_fact",
    "admitted_filing_revision",
    "admitted_filing_order",
    "admitted_disclosure_policy",
    "admitted_p700_rules",
    "admitted_cos_cohort",
    "admitted_pct_source_mapping",
    "admitted_ror_population",
    "admitted_rev_cos_mapping",
    "admitted_movement_spec",
    "admitted_rollover_spec",
    "admitted_cross_schedule_fuel",
    "admitted_multiplier_notice",
    "admitted_crosswalk_history",
    "admitted_ratebase_workpaper",
    "admitted_lineage_plan",
    "admitted_kahn_oracle",
    "admitted_keystone_panel",
    "admitted_tariff_pct",
    "admitted_page520_census",
    "admitted_frozen_census",
    "admitted_workpaper_manifest",
    "admitted_xbrl_extraction",
];

#[must_use]
pub fn is_witness_record_kind(kind: &str) -> bool {
    WITNESS_RECORD_KINDS.contains(&kind)
}

#[derive(Debug)]
pub enum WitnessError {
    WorldMismatch(String),
    NotFound(String),
    Duplicate(String),
    Invalid(String),
    Claim(ClaimError),
    Record(RecordError),
    Filing(FilingQueryError),
    RateBasis(RateBasisError),
}

impl WitnessError {
    #[must_use]
    pub fn refusal_code(&self) -> u16 {
        match self {
            Self::WorldMismatch(_) => 305,
            Self::NotFound(_) | Self::Duplicate(_) | Self::Invalid(_) => 201,
            Self::Claim(ClaimError::Refused(r)) => r.code.number(),
            Self::Claim(_) => 201,
            Self::Record(e) => e.refusal_code().unwrap_or(201),
            Self::Filing(FilingQueryError::VintageUnspecified) => 221,
            Self::Filing(FilingQueryError::AvailabilityLookahead) => 208,
            Self::Filing(FilingQueryError::Conflicted) => 207,
            Self::Filing(FilingQueryError::NoFactInDomain) => 201,
            Self::Filing(FilingQueryError::Record(e)) => e.refusal_code().unwrap_or(201),
            Self::RateBasis(e) => e.refusal_code().unwrap_or(201),
        }
    }
}

impl fmt::Display for WitnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorldMismatch(m) | Self::NotFound(m) | Self::Duplicate(m) | Self::Invalid(m) => {
                f.write_str(m)
            }
            Self::Claim(e) => write!(f, "{e}"),
            Self::Record(e) => write!(f, "{e}"),
            Self::Filing(e) => write!(f, "{e}"),
            Self::RateBasis(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for WitnessError {}
impl From<ClaimError> for WitnessError { fn from(e: ClaimError) -> Self { Self::Claim(e) } }
impl From<RecordError> for WitnessError { fn from(e: RecordError) -> Self { Self::Record(e) } }
impl From<FilingQueryError> for WitnessError { fn from(e: FilingQueryError) -> Self { Self::Filing(e) } }
impl From<RateBasisError> for WitnessError { fn from(e: RateBasisError) -> Self { Self::RateBasis(e) } }

/// One committed ledger/CAS witness entry fed into [`AdmittedWitnessStore::apply`].
pub struct WitnessEntry<'a> {
    pub seq: u64,
    pub record_kind: &'a str,
    pub subject: &'a str,
    pub cas_digest: Digest,
    pub payload_bytes: &'a [u8],
}

/// Receipt emitted by [`AdmittedWitnessStore::apply`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppliedWitness {
    pub record_kind: String,
    pub subject: String,
    pub canonical_id: String,
    pub seq: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateBasisTemplate {
    pub world: WorldId,
    pub movement: RateBasisMovement,
    pub disposition: RateBasisDisposition,
    pub evidence: Vec<RateBasisEvidence>,
}

impl RateBasisTemplate {
    pub fn bind_cut(&self, cut: &QueryCut) -> Result<RateBasisHandoff, WitnessError> {
        let rb_cut = RateBasisKnowledgeCut {
            anchor: cut.anchor().clone(),
            sequence: cut.sequence(),
            at_unix_seconds: cut.at().unix_seconds(),
        };
        Ok(RateBasisHandoff::new(
            self.world.clone(),
            self.movement.clone(),
            rb_cut,
            self.disposition.clone(),
            self.evidence.clone(),
        )?)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalIntervalRef {
    pub history_ref: String,
    pub interval: TimeInterval,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BasisRefTemplate {
    pub handoff: RateBasisTemplate,
    pub sources: Vec<LegalIntervalRef>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TariffPriceRefTemplate {
    pub movement: RateBasisMovement,
    pub source: LegalIntervalRef,
    pub schedule: ScopeId,
    pub component: ScopeId,
    pub denominator: BasisRow,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexNoticeRefTemplate {
    pub source: LegalIntervalRef,
    pub accession: ScopeId,
    pub version: ScopeId,
    pub index_year: i32,
    pub multiplier_mantissa: i128,
    pub multiplier_source_ref: String,
    pub multiplier_source_digest: Option<Digest>,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MovementSeedTemplate {
    Indexed {
        previous_basis: BasisRefTemplate,
        prior_ceiling: Box<TariffPriceRefTemplate>,
        prior_rate: TariffPriceRefTemplate,
    },
    ResetFromNonIndex {
        previous_basis: BasisRefTemplate,
        prior_rate: TariffPriceRefTemplate,
    },
    InitialRate {
        rate: TariffPriceRefTemplate,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedMovementSpec {
    pub basis: BasisRefTemplate,
    pub seed: MovementSeedTemplate,
    pub proposed_rate: Option<TariffPriceRefTemplate>,
    pub grandfathered_floor: Option<TariffPriceRefTemplate>,
    pub notice: Option<IndexNoticeRefTemplate>,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub rules_version: Option<String>,
    pub rounding_id: Option<String>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRolloverAnchor {
    pub basis: BasisRefTemplate,
    pub prior_ceiling: TariffPriceRefTemplate,
    pub filed_rate: TariffPriceRefTemplate,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRolloverSpec {
    pub population: ScopeId,
    pub world: WorldId,
    pub carrier: ScopeId,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub anchors: Vec<ParsedRolloverAnchor>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedFilingSpec {
    pub id: String,
    pub form: String,
    pub form_year: i32,
    pub rule_citation: String,
    pub edition_date: String,
    pub filer_test: String,
    pub due_date_rule: String,
    pub renderer_version: String,
    pub concept_map_version: String,
    pub concept_map_sha256: [u8; 32],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedP700Binding {
    pub line_code: String,
    pub cell: FilingCell,
    pub extraction: FilingExtraction,
    pub read_mode: FilingReadMode,
    pub require_fact: Option<FilingFactId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedBlankZeroRule {
    pub line_code: String,
    pub rule: ScopeId,
    pub nil_reason: ScopeId,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedP700RuleRecord {
    pub filing_spec: ParsedFilingSpec,
    pub rules_version: ScopeId,
    pub construction: ScopeId,
    pub mapping_digest: Digest,
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: FilingVintagePolicy,
    pub respondent: FilingRespondent,
    pub calendar_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub admission: FilingAdmission,
    pub bindings: Vec<ParsedP700Binding>,
    pub blank_zero_rules: Vec<ParsedBlankZeroRule>,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedFilingBinding {
    pub cell: FilingCell,
    pub extraction: FilingExtraction,
    pub source_sha256s: BTreeSet<SourceSha256>,
    pub read_mode: FilingReadMode,
    pub require_fact: Option<FilingFactId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedClauseBinding {
    pub clause: fpline_core::ClauseId,
    pub fact: LegalFactId,
    pub locator: String,
    pub text_sha256: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRevBasisBinding {
    pub id: ScopeId,
    pub handoff: RateBasisTemplate,
    pub legal_sources: Vec<LegalIntervalRef>,
    pub clauses: Vec<ParsedClauseBinding>,
    pub revenue: Option<ParsedFilingBinding>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRevCosMapping {
    pub id: ScopeId,
    pub mapping_digest: Digest,
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: FilingVintagePolicy,
    pub respondent: FilingRespondent,
    pub calendar_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub revenue: ParsedFilingBinding,
    pub filed_cos: ParsedFilingBinding,
    pub basis: Vec<ParsedRevBasisBinding>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedCosCohortRow {
    pub id: ScopeId,
    pub rules_ref: String,
    pub source_snapshots: BTreeSet<SourceSha256>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedCosCohortSpec {
    pub candidate_revision: ScopeId,
    pub cohort_registry_sha256: SourceSha256,
    pub rows: Vec<ParsedCosCohortRow>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedPctRateBinding {
    pub movement: RateBasisMovement,
    pub source: LegalIntervalRef,
    pub selection_fingerprint: Option<Digest>,
    pub schedule: ScopeId,
    pub component: ScopeId,
    pub denominator: BasisRow,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedPctSourceMappingSpec {
    pub id: ScopeId,
    pub mapping_digest: Digest,
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: FilingVintagePolicy,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub movement: RateBasisMovement,
    pub prior_rate: Option<ParsedPctRateBinding>,
    pub proposed_rate: Option<ParsedPctRateBinding>,
    pub earlier_total: ParsedFilingBinding,
    pub later_total: ParsedFilingBinding,
    pub admission: FilingAdmission,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedConceptReceipt {
    pub concept_contract: Digest,
    pub binding_digest: Digest,
    pub independent_check_sha256: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRorCard {
    pub construction: String,
    pub method: ScopeId,
    pub metric: String,
    pub base_timing: String,
    pub tax_regime: String,
    pub noi_definition: ScopeId,
    pub capital_structure_basis: ScopeId,
    pub debt_cost_basis: ScopeId,
    pub effective: TimeInterval,
    pub rate_base: Vec<(String, Rational)>,
    pub operating_income: Vec<(String, Rational)>,
    pub worksheet_501g: Option<ScopeId>,
    pub source_sha256: SourceSha256,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRorCellBinding {
    pub id: ScopeId,
    pub term: String,
    pub position: String,
    pub part_201_account: ScopeId,
    pub cell: FilingCell,
    pub extraction: FilingExtraction,
    pub source_sha256s: BTreeSet<SourceSha256>,
    pub concept_receipt: Option<ParsedConceptReceipt>,
    pub read_mode: FilingReadMode,
    pub require_fact: Option<FilingFactId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRorMember {
    pub respondent: FilingRespondent,
    pub cells: Vec<ParsedRorCellBinding>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRorPopulationSpec {
    pub id: ScopeId,
    pub recipe_digest: Digest,
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: FilingVintagePolicy,
    pub calendar_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub cards: Vec<ParsedRorCard>,
    pub members: Vec<ParsedRorMember>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

/// Deterministic in-memory witness store reconstructed strictly by replaying committed ledger entries.
#[derive(Clone)]
pub struct AdmittedWitnessStore {
    world: WorldId,
    legal_acts: BTreeMap<String, RecordedIssuerAct>,
    legal_subjects: BTreeMap<String, (LegalFactId, String)>,
    legal_facts: BTreeMap<LegalFactId, (LegalFact, String)>,
    legal_versions: BTreeMap<String, Vec<AdmittedLegalVersion>>,
    filing_subjects: BTreeMap<String, FilingFactId>,
    filing_facts: BTreeMap<FilingFactId, FilingFact>,
    filing_versions: Vec<(String, AdmittedFilingFact)>,
    filing_revisions: Vec<(String, FilingRevision)>,
    filing_orders: Vec<(String, FilingOrderInputs)>,
    filing_revision_subjects: BTreeSet<String>,
    filing_order_subjects: BTreeSet<String>,
    policies: BTreeMap<String, DisclosurePolicy>,
    p700_rules: BTreeMap<String, ParsedP700RuleRecord>,
    cos_cohorts: BTreeMap<String, ParsedCosCohortSpec>,
    pct_source_mappings: BTreeMap<String, ParsedPctSourceMappingSpec>,
    ror_populations: BTreeMap<String, ParsedRorPopulationSpec>,
    rev_cos_mappings: BTreeMap<String, ParsedRevCosMapping>,
    movement_specs: BTreeMap<String, ParsedMovementSpec>,
    rollover_specs: BTreeMap<String, ParsedRolloverSpec>,
    cross_schedule_fuels: BTreeMap<String, ParsedCrossScheduleFuelSpec>,
    multiplier_notices: BTreeMap<String, ParsedMultiplierNoticeSpec>,
    crosswalk_histories: BTreeMap<String, ParsedCrosswalkHistorySpec>,
    ratebase_workpapers: BTreeMap<String, ParsedRatebaseWorkpaperSpec>,
    lineage_plans: BTreeMap<String, ParsedLineagePlanSpec>,
    kahn_oracles: BTreeMap<String, ParsedKahnOracleSpec>,
    keystone_panels: BTreeMap<String, ParsedKeystonePanelSpec>,
    tariff_pcts: BTreeMap<String, ParsedTariffPctSpec>,
    page520_censuses: BTreeMap<String, ParsedPage520CensusSpec>,
    frozen_census_panels: BTreeMap<String, ParsedFrozenCensusPanelSpec>,
    workpaper_manifests: BTreeMap<String, ParsedWorkpaperManifestSpec>,
}

impl fmt::Debug for AdmittedWitnessStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdmittedWitnessStore")
            .field("world", &self.world.to_string())
            .field("legal_facts", &self.legal_facts.len())
            .field("filing_facts", &self.filing_facts.len())
            .field("policies", &self.policies.len())
            .finish_non_exhaustive()
    }
}

impl AdmittedWitnessStore {
    #[must_use]
    pub fn new(world: WorldId) -> Self {
        Self {
            world,
            legal_acts: BTreeMap::new(),
            legal_subjects: BTreeMap::new(),
            legal_facts: BTreeMap::new(),
            legal_versions: BTreeMap::new(),
            filing_subjects: BTreeMap::new(),
            filing_facts: BTreeMap::new(),
            filing_versions: Vec::new(),
            filing_revisions: Vec::new(),
            filing_orders: Vec::new(),
            filing_revision_subjects: BTreeSet::new(),
            filing_order_subjects: BTreeSet::new(),
            policies: BTreeMap::new(),
            p700_rules: BTreeMap::new(),
            cos_cohorts: BTreeMap::new(),
            pct_source_mappings: BTreeMap::new(),
            ror_populations: BTreeMap::new(),
            rev_cos_mappings: BTreeMap::new(),
            movement_specs: BTreeMap::new(),
            rollover_specs: BTreeMap::new(),
            cross_schedule_fuels: BTreeMap::new(),
            multiplier_notices: BTreeMap::new(),
            crosswalk_histories: BTreeMap::new(),
            ratebase_workpapers: BTreeMap::new(),
            lineage_plans: BTreeMap::new(),
            kahn_oracles: BTreeMap::new(),
            keystone_panels: BTreeMap::new(),
            tariff_pcts: BTreeMap::new(),
            page520_censuses: BTreeMap::new(),
            frozen_census_panels: BTreeMap::new(),
            workpaper_manifests: BTreeMap::new(),
        }
    }

    pub fn world(&self) -> &WorldId { &self.world }
    pub fn policy(&self, id: &str) -> Result<&DisclosurePolicy, WitnessError> {
        self.policies.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown disclosure policy `{id}`")))
    }
    pub fn p700_rules(&self, id: &str) -> Result<&ParsedP700RuleRecord, WitnessError> {
        self.p700_rules.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown p700 rules `{id}`")))
    }
    pub fn cos_cohort(&self, id: &str) -> Result<&ParsedCosCohortSpec, WitnessError> {
        self.cos_cohorts.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown cos cohort `{id}`")))
    }
    pub fn pct_source_mapping(&self, id: &str) -> Result<&ParsedPctSourceMappingSpec, WitnessError> {
        self.pct_source_mappings.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown pct source mapping `{id}`")))
    }
    pub fn ror_population(&self, id: &str) -> Result<&ParsedRorPopulationSpec, WitnessError> {
        self.ror_populations.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown ror population `{id}`")))
    }
    pub fn rev_cos_mapping(&self, id: &str) -> Option<&ParsedRevCosMapping> {
        self.rev_cos_mappings.get(id)
    }
    pub fn movement_spec(&self, id: &str) -> Result<&ParsedMovementSpec, WitnessError> {
        self.movement_specs.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown movement spec `{id}`")))
    }
    pub fn rollover_spec(&self, id: &str) -> Result<&ParsedRolloverSpec, WitnessError> {
        self.rollover_specs.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown rollover spec `{id}`")))
    }
    pub fn cross_schedule_fuel(&self, id: &str) -> Result<&ParsedCrossScheduleFuelSpec, WitnessError> {
        self.cross_schedule_fuels.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown cross_schedule_fuel `{id}`")))
    }
    pub fn multiplier_notice(&self, id: &str) -> Result<&ParsedMultiplierNoticeSpec, WitnessError> {
        self.multiplier_notices.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown multiplier_notice `{id}`")))
    }
    pub fn crosswalk_history(&self, id: &str) -> Result<&ParsedCrosswalkHistorySpec, WitnessError> {
        self.crosswalk_histories.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown crosswalk_history `{id}`")))
    }
    pub fn ratebase_workpaper(&self, id: &str) -> Result<&ParsedRatebaseWorkpaperSpec, WitnessError> {
        self.ratebase_workpapers.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown ratebase_workpaper `{id}`")))
    }
    pub fn lineage_plan(&self, id: &str) -> Result<&ParsedLineagePlanSpec, WitnessError> {
        self.lineage_plans.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown lineage_plan `{id}`")))
    }
    pub fn kahn_oracle(&self, id: &str) -> Result<&ParsedKahnOracleSpec, WitnessError> {
        self.kahn_oracles.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown kahn_oracle `{id}`")))
    }
    pub fn keystone_panel(&self, id: &str) -> Result<&ParsedKeystonePanelSpec, WitnessError> {
        self.keystone_panels.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown keystone_panel `{id}`")))
    }
    pub fn tariff_pct(&self, id: &str) -> Result<&ParsedTariffPctSpec, WitnessError> {
        self.tariff_pcts.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown tariff_pct `{id}`")))
    }
    pub fn page520_census(&self, id: &str) -> Result<&ParsedPage520CensusSpec, WitnessError> {
        self.page520_censuses.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown page520_census `{id}`")))
    }
    pub fn frozen_census_panel(&self, id: &str) -> Result<&ParsedFrozenCensusPanelSpec, WitnessError> {
        self.frozen_census_panels.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown frozen_census_panel `{id}`")))
    }
    pub fn workpaper_manifest(&self, id: &str) -> Result<&ParsedWorkpaperManifestSpec, WitnessError> {
        self.workpaper_manifests.get(id).ok_or_else(|| WitnessError::NotFound(format!("unknown workpaper_manifest `{id}`")))
    }
    pub fn legal_fact_id(&self, reference: &str) -> Result<LegalFactId, WitnessError> {
        if let Some((id, _)) = self.legal_subjects.get(reference) {
            return Ok(*id);
        }
        let parsed = LegalFactId::parse(reference)?;
        if self.legal_facts.contains_key(&parsed) {
            Ok(parsed)
        } else {
            Err(WitnessError::NotFound(format!("unknown admitted legal fact `{reference}`")))
        }
    }
    pub fn filing_fact_id(&self, reference: &str) -> Result<FilingFactId, WitnessError> {
        if let Some(id) = self.filing_subjects.get(reference) {
            return Ok(id.clone());
        }
        let parsed = FilingFactId::parse(reference)?;
        if self.filing_facts.contains_key(&parsed) {
            Ok(parsed)
        } else {
            Err(WitnessError::NotFound(format!("unknown admitted filing fact `{reference}`")))
        }
    }

    pub fn build_viewer(
        &self, principal: &str, purpose: &str, at: Instant,
    ) -> Result<ViewerContext, WitnessError> {
        let recip = Recipient::Principal(ScopeId::parse(principal)?);
        Ok(ViewerContext::from_resolved(self.world.clone(), recip, ScopeId::parse(purpose)?, at))
    }

    /// Replay and validate one committed ledger witness entry into the store.
    pub fn apply(&mut self, entry: WitnessEntry<'_>) -> Result<AppliedWitness, WitnessError> {
        if entry.seq == 0 {
            return Err(WitnessError::Invalid("witness entry sequence must be >= 1".into()));
        }
        if entry.cas_digest.as_bytes() == &[0; 32] {
            return Err(WitnessError::Invalid("witness entry cas_digest must be nonzero".into()));
        }
        if entry.subject.trim().is_empty() || entry.subject.len() > 256 {
            return Err(WitnessError::Invalid("witness subject must be 1..=256 non-blank bytes".into()));
        }
        let root = json::parse(entry.payload_bytes)
            .map_err(|e| WitnessError::Invalid(format!("invalid witness JSON: {e}")))?;
        let obj = as_obj(&root, "witness payload")?;
        let canonical_id = match entry.record_kind {
            "admitted_legal_act" => {
                ensure_absent(&self.legal_acts, entry.subject, "legal_act")?;
                let act = parse_recorded_act(obj, &self.world)?;
                self.legal_acts.insert(entry.subject.to_owned(), act);
                entry.subject.to_owned()
            }
            "admitted_legal_fact" => {
                ensure_absent(&self.legal_subjects, entry.subject, "legal_fact")?;
                check_keys(obj, &[
                    "kind", "issuer", "instrument", "legal_act_id", "act", "payload", "time",
                    "status", "retroactivity", "jurisdiction", "record_support", "conditions",
                    "refund_conditions", "provenance", "input_restrictions", "confidentiality",
                    "rights", "existence", "sender_label", "supersedes", "change", "resolutions",
                    "ordinal", "available_to_decider",
                ])?;
                let kind = parse_legal_kind(req_str(obj, "kind")?)?;
                let issuer = parse_issuer(req_val(obj, "issuer")?)?;
                let instrument = parse_instrument(req_obj(obj, "instrument")?)?;
                let series_key = format!("{kind:?}|{issuer:?}|{}", instrument.identity.as_str());
                let act = if let Some(aid) = opt_str(obj, "legal_act_id")? {
                    self.legal_acts
                        .get(aid)
                        .cloned()
                        .ok_or_else(|| WitnessError::NotFound(format!("unknown legal_act `{aid}`")))?
                } else {
                    parse_recorded_act(req_obj(obj, "act")?, &self.world)?
                };
                if act.world() != &self.world {
                    return Err(WitnessError::WorldMismatch("legal fact act world mismatch".into()));
                }
                let spec = LegalFactSpec {
                    kind,
                    issuer,
                    instrument,
                    act,
                    payload: parse_legal_payload(req_obj(obj, "payload")?)?,
                    time: parse_legal_time(req_obj(obj, "time")?)?,
                    status: parse_legal_status(req_val(obj, "status")?)?,
                    retroactivity: opt_val(obj, "retroactivity").map(parse_retroactivity).transpose()?.unwrap_or(Retroactivity::None),
                    jurisdiction: parse_jurisdiction(req_val(obj, "jurisdiction")?)?,
                    record_support: opt_obj(obj, "record_support")?.map(parse_record_support).transpose()?,
                    conditions: opt_scope_set(obj, "conditions")?,
                    refund_conditions: opt_scope_set(obj, "refund_conditions")?,
                    provenance: opt_obj(obj, "provenance")?.map(|m| parse_provenance(m, self)).transpose()?.unwrap_or_default(),
                    input_restrictions: opt_val(obj, "input_restrictions").map(parse_input_restrictions).transpose()?.unwrap_or_default(),
                    confidentiality: opt_label(obj, "confidentiality")?,
                    rights: opt_rights_manifest(obj, "rights")?,
                    existence: opt_existence(obj, "existence")?,
                };
                let sender = opt_label(obj, "sender_label")?;
                check_ingest_label(&spec.confidentiality)?;
                check_ingest_label(&sender)?;
                if let Existence::Under(l) = &spec.existence { check_ingest_label(l)?; }
                for sr in spec.input_restrictions.values() { check_ingest_label(&sr.label)?; }
                let fact = if let Some(prev_ref) = opt_str(obj, "supersedes")? {
                    let prev_id = self.legal_fact_id(prev_ref)?;
                    let (prev, _) = &self.legal_facts[&prev_id];
                    let change = match req_str(obj, "change")? {
                        "correction" => LegalChange::Correction,
                        "status_transition" => LegalChange::StatusTransition,
                        other => return Err(WitnessError::Invalid(format!("unknown legal change `{other}`"))),
                    };
                    let mut resolutions = BTreeSet::new();
                    if let Some(arr) = opt_arr(obj, "resolutions")? {
                        for item in arr {
                            let rm = as_obj(item, "resolution")?;
                            check_keys(rm, &["condition", "order"])?;
                            resolutions.insert(RefundResolution {
                                condition: ScopeId::parse(req_str(rm, "condition")?)?,
                                order: self.legal_fact_id(req_str(rm, "order")?)?,
                            });
                        }
                    }
                    LegalFact::supersede(prev, spec, change, resolutions, &sender)?
                } else {
                    LegalFact::from_admitted_act(spec, &sender)?
                };
                let id = fact.id();
                if self.legal_facts.contains_key(&id) {
                    return Err(WitnessError::Duplicate(format!("legal fact `{id}` already admitted")));
                }
                let ordinal = opt_u32(obj, "ordinal")?.unwrap_or(0);
                let avail = parse_availability(req_obj(obj, "available_to_decider")?)?;
                let ver = AdmittedLegalVersion {
                    fact: fact.clone(),
                    admitted_sequence: entry.seq,
                    ordinal,
                    available_to_decider: avail,
                    witness: LegalWitness { digest: entry.cas_digest, invalidated_at_sequence: None },
                };
                let mut candidate = self.legal_versions.get(&series_key).cloned().unwrap_or_default();
                candidate.push(ver);
                // Validate full series invariants on every append.
                let _ = LegalHistory::from_admitted(candidate.clone())?;
                self.legal_versions.insert(series_key.clone(), candidate);
                self.legal_facts.insert(id, (fact, series_key.clone()));
                self.legal_subjects.insert(entry.subject.to_owned(), (id, series_key));
                id.to_string()
            }
            "admitted_filing_fact" => {
                ensure_absent(&self.filing_subjects, entry.subject, "filing_fact")?;
                check_keys(obj, &[
                    "scope_tag", "world", "key", "filing_id", "filing_act_ref", "value",
                    "publication_time", "raw_token", "source_sha256", "extraction",
                    "confidentiality", "rights", "existence", "source_restrictions",
                    "sender_label", "supersedes_extraction", "ordinal", "available_to_decider",
                    "admission_restrictions", "public_proof",
                ])?;
                let scope_tag = opt_str(obj, "scope_tag")?.unwrap_or("default").to_owned();
                let world = parse_world_matching(req_str(obj, "world")?, &self.world)?;
                let act_id = self.legal_fact_id(req_str(obj, "filing_act_ref")?)?;
                let (act, _) = &self.legal_facts[&act_id];
                let spec = FilingFactSpec {
                    key: parse_filing_key(req_obj(obj, "key")?)?,
                    world,
                    filing_id: ScopeId::parse(req_str(obj, "filing_id")?)?,
                    value: parse_filing_value(req_obj(obj, "value")?)?,
                    publication_time: parse_availability(req_obj(obj, "publication_time")?)?,
                    raw_token: req_str(obj, "raw_token")?.to_owned(),
                    source_sha256: SourceSha256::parse_hex(req_str(obj, "source_sha256")?)?,
                    extraction: parse_filing_extraction(req_obj(obj, "extraction")?)?,
                    confidentiality: opt_label(obj, "confidentiality")?,
                    rights: opt_rights_manifest(obj, "rights")?,
                    existence: opt_existence(obj, "existence")?,
                };
                let src_res = opt_source_restrictions(obj, "source_restrictions")?;
                let sender = opt_label(obj, "sender_label")?;
                check_ingest_label(&spec.confidentiality)?;
                check_ingest_label(&src_res.label)?;
                check_ingest_label(&sender)?;
                if let Existence::Under(l) = &spec.existence { check_ingest_label(l)?; }
                let fact = if let Some(prev_ref) = opt_str(obj, "supersedes_extraction")? {
                    let prev_id = self.filing_fact_id(prev_ref)?;
                    let prev = &self.filing_facts[&prev_id];
                    FilingFact::reextract(prev, spec, act, &src_res, &sender)?
                } else {
                    FilingFact::from_admitted_act(spec, act, &src_res, &sender)?
                };
                let id = fact.id().clone();
                if self.filing_facts.contains_key(&id) {
                    return Err(WitnessError::Duplicate(format!("filing fact `{id}` already admitted")));
                }
                let admission = build_bound_admission(obj, entry.seq, entry.cas_digest)?;
                let public_proof = opt_obj(obj, "public_proof")?.map(|m| parse_public_proof(m, entry.cas_digest)).transpose()?;
                let admitted = AdmittedFilingFact { fact: fact.clone(), admission, public_proof };
                self.probe_filing_history(&scope_tag, Some(admitted.clone()), None, None)?;
                self.filing_versions.push((scope_tag, admitted));
                self.filing_facts.insert(id.clone(), fact);
                self.filing_subjects.insert(entry.subject.to_owned(), id.clone());
                id.to_string()
            }
            "admitted_filing_revision" => {
                if self.filing_revision_subjects.contains(entry.subject) {
                    return Err(WitnessError::Duplicate(format!("filing_revision `{}` already admitted (immutable)", entry.subject)));
                }
                check_keys(obj, &["scope_tag", "predecessor", "successor", "source_sha256", "ordinal", "available_to_decider", "admission_restrictions", "public_proof"])?;
                let scope_tag = opt_str(obj, "scope_tag")?.unwrap_or("default").to_owned();
                let rev = FilingRevision {
                    predecessor: self.filing_fact_id(req_str(obj, "predecessor")?)?,
                    successor: self.filing_fact_id(req_str(obj, "successor")?)?,
                    source_sha256: SourceSha256::parse_hex(req_str(obj, "source_sha256")?)?,
                    admission: build_bound_admission(obj, entry.seq, entry.cas_digest)?,
                    public_proof: opt_obj(obj, "public_proof")?.map(|m| parse_public_proof(m, entry.cas_digest)).transpose()?,
                };
                self.probe_filing_history(&scope_tag, None, Some(rev.clone()), None)?;
                self.filing_revisions.push((scope_tag, rev));
                self.filing_revision_subjects.insert(entry.subject.to_owned());
                entry.subject.to_owned()
            }
            "admitted_filing_order" => {
                if self.filing_order_subjects.contains(entry.subject) {
                    return Err(WitnessError::Duplicate(format!("filing_order `{}` already admitted (immutable)", entry.subject)));
                }
                check_keys(obj, &["scope_tag", "order_ref", "inputs", "ordinal", "available_to_decider", "admission_restrictions", "public_proof"])?;
                let scope_tag = opt_str(obj, "scope_tag")?.unwrap_or("default").to_owned();
                let order_id = self.legal_fact_id(req_str(obj, "order_ref")?)?;
                let (order, _) = &self.legal_facts[&order_id];
                let mut inputs = BTreeSet::new();
                for v in req_arr(obj, "inputs")? {
                    let fid = self.filing_fact_id(as_str(v, "order input")?)?;
                    if !inputs.insert(fid) {
                        return Err(WitnessError::Invalid("duplicate filing_fact in filing_order inputs".into()));
                    }
                }
                let ord = FilingOrderInputs {
                    order: order.clone(),
                    inputs,
                    admission: build_bound_admission(obj, entry.seq, entry.cas_digest)?,
                    public_proof: opt_obj(obj, "public_proof")?.map(|m| parse_public_proof(m, entry.cas_digest)).transpose()?,
                };
                self.probe_filing_history(&scope_tag, None, None, Some(ord.clone()))?;
                self.filing_orders.push((scope_tag, ord));
                self.filing_order_subjects.insert(entry.subject.to_owned());
                entry.subject.to_owned()
            }
            "admitted_disclosure_policy" => {
                ensure_absent(&self.policies, entry.subject, "disclosure_policy")?;
                let pol = parse_disclosure_policy(obj, &self.world)?;
                self.policies.insert(entry.subject.to_owned(), pol);
                entry.subject.to_owned()
            }
            "admitted_p700_rules" => {
                ensure_absent(&self.p700_rules, entry.subject, "p700_rules")?;
                let rec = parse_p700_rule_record(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                let id = rec.filing_spec.id.clone();
                self.p700_rules.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_cos_cohort" => {
                ensure_absent(&self.cos_cohorts, entry.subject, "cos_cohort")?;
                let rec = parse_cos_cohort_spec(obj, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                let id = rec.candidate_revision.to_string();
                self.cos_cohorts.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_pct_source_mapping" => {
                ensure_absent(&self.pct_source_mappings, entry.subject, "pct_source_mapping")?;
                let rec = parse_pct_source_mapping(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                let id = rec.id.to_string();
                self.pct_source_mappings.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_ror_population" => {
                ensure_absent(&self.ror_populations, entry.subject, "ror_population")?;
                let rec = parse_ror_population_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                let id = rec.id.to_string();
                self.ror_populations.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_rev_cos_mapping" => {
                ensure_absent(&self.rev_cos_mappings, entry.subject, "rev_cos_mapping")?;
                let rec = parse_rev_cos_mapping(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                let id = rec.id.to_string();
                self.rev_cos_mappings.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_movement_spec" => {
                ensure_absent(&self.movement_specs, entry.subject, "movement_spec")?;
                let rec = parse_movement_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                self.movement_specs.insert(entry.subject.to_owned(), rec);
                entry.subject.to_owned()
            }
            "admitted_rollover_spec" => {
                ensure_absent(&self.rollover_specs, entry.subject, "rollover_spec")?;
                let rec = parse_rollover_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                self.rollover_specs.insert(entry.subject.to_owned(), rec);
                entry.subject.to_owned()
            }
            "admitted_cross_schedule_fuel" => {
                ensure_absent(&self.cross_schedule_fuels, entry.subject, "cross_schedule_fuel")?;
                let rec = parse_cross_schedule_fuel_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                let id = rec.id.to_string();
                self.cross_schedule_fuels.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_multiplier_notice" => {
                ensure_absent(&self.multiplier_notices, entry.subject, "multiplier_notice")?;
                let rec = parse_multiplier_notice_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                let id = format!("{}/{}", rec.accession, rec.notice_version);
                self.multiplier_notices.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_crosswalk_history" => {
                ensure_absent(&self.crosswalk_histories, entry.subject, "crosswalk_history")?;
                let rec = parse_crosswalk_history_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                self.crosswalk_histories.insert(entry.subject.to_owned(), rec);
                entry.subject.to_owned()
            }
            "admitted_ratebase_workpaper" => {
                ensure_absent(&self.ratebase_workpapers, entry.subject, "ratebase_workpaper")?;
                let rec = parse_ratebase_workpaper_spec(obj, &self.world, entry.seq, entry.cas_digest)?;
                check_ingest_label(&rec.sender)?;
                let id = format!("{}/{}", rec.accession, rec.vintage);
                self.ratebase_workpapers.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_lineage_plan" => {
                ensure_absent(&self.lineage_plans, entry.subject, "lineage_plan")?;
                let rec = parse_lineage_plan_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                let id = rec.manifest.to_string();
                self.lineage_plans.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_kahn_oracle" => {
                ensure_absent(&self.kahn_oracles, entry.subject, "kahn_oracle")?;
                let rec = parse_kahn_oracle_spec(obj, &self.world, entry.seq, entry.cas_digest)?;
                check_ingest_label(&rec.sender)?;
                let id = rec.id.to_string();
                self.kahn_oracles.insert(entry.subject.to_owned(), rec);
                id
            }
            "admitted_keystone_panel" => {
                ensure_absent(&self.keystone_panels, entry.subject, "keystone_panel")?;
                let rec = parse_keystone_panel_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                self.keystone_panels.insert(entry.subject.to_owned(), rec);
                entry.subject.to_owned()
            }
            "admitted_tariff_pct" => {
                ensure_absent(&self.tariff_pcts, entry.subject, "tariff_pct")?;
                let rec = parse_tariff_pct_spec(obj, &self.world, entry.seq, entry.cas_digest, self)?;
                check_ingest_label(&rec.sender)?;
                self.tariff_pcts.insert(entry.subject.to_owned(), rec);
                entry.subject.to_owned()
            }
            "admitted_page520_census" => {
                ensure_absent(&self.page520_censuses, entry.subject, "page520_census")?;
                let rec = parse_page520_census_spec(obj, &self.world, self)?;
                check_ingest_label(&rec.sender)?;
                self.page520_censuses.insert(entry.subject.to_owned(), rec);
                entry.subject.to_owned()
            }
            "admitted_frozen_census" => {
                ensure_absent(&self.frozen_census_panels, entry.subject, "frozen_census_panel")?;
                let rec = parse_frozen_census_panel_spec(obj)?;
                check_ingest_label(&rec.sender)?;
                self.frozen_census_panels.insert(entry.subject.to_owned(), rec);
                entry.subject.to_owned()
            }
            "admitted_workpaper_manifest" => {
                ensure_absent(&self.workpaper_manifests, entry.subject, "workpaper_manifest")?;
                let rec = parse_workpaper_manifest_spec(obj, &self.world, entry.seq, entry.cas_digest)?;
                check_ingest_label(&rec.sender)?;
                self.workpaper_manifests.insert(entry.subject.to_owned(), rec);
                entry.subject.to_owned()
            }
            "admitted_xbrl_extraction" => {
                check_keys(obj, &[
                    "raw_xbrl", "concept_map_toml", "expected_sha256", "expected_concept_map_sha256",
                    "taxonomy_package", "request", "admission_context", "legal_fact_ref",
                    "bases", "confidentiality", "rights", "sender_label",
                    "ordinal", "available_to_decider", "admission_restrictions", "public_proof",
                ])?;
                let raw_xbrl = req_str(obj, "raw_xbrl")?;
                let cmap_toml = req_str(obj, "concept_map_toml")?;
                let exp_sha = *SourceSha256::parse_hex(req_str(obj, "expected_sha256")?)?.as_bytes();
                let exp_cmap = *SourceSha256::parse_hex(req_str(obj, "expected_concept_map_sha256")?)?.as_bytes();
                let tax_b = json::encode_sorted(req_val(obj, "taxonomy_package")?)
                    .map_err(|e| WitnessError::Invalid(format!("encode taxonomy_package: {e}")))?;
                let req_b = json::encode_sorted(req_val(obj, "request")?)
                    .map_err(|e| WitnessError::Invalid(format!("encode request: {e}")))?;
                let adm_obj = req_obj(obj, "admission_context")?;
                let act_id = self.legal_fact_id(req_str(obj, "legal_fact_ref")?)?;
                let (act, _) = &self.legal_facts[&act_id];
                let mut bases = Vec::new();
                for b in opt_arr(obj, "bases")?.unwrap_or(&[]) {
                    bases.push(parse_basis_row(as_obj(b, "basis row")?)?);
                }
                let has_key = |m: &[(String, Value)], k: &str| m.iter().any(|(n, _)| n == k);
                let meta_obj = |k: &str| if has_key(obj, k) { obj } else { adm_obj };
                let src_res = SourceRestrictions {
                    label: opt_label(meta_obj("confidentiality"), "confidentiality")?,
                    rights: opt_rights_manifest(meta_obj("rights"), "rights")?,
                };
                let sender = opt_label(meta_obj("sender_label"), "sender_label")?;
                check_ingest_label(&sender)?;
                let bundle = crate::w26_bridge::admit_xbrl_from_bundle(
                    raw_xbrl, cmap_toml, exp_sha, exp_cmap, &tax_b, &req_b, adm_obj, act, &self.world,
                    bases, &src_res, &sender,
                ).map_err(|(_, m)| WitnessError::Invalid(m))?;
                let adm_src = if has_key(obj, "available_to_decider") { obj } else { adm_obj };
                let base_admission = build_bound_admission(adm_src, entry.seq, entry.cas_digest)?;
                let public_proof = opt_obj(meta_obj("public_proof"), "public_proof")?
                    .map(|m| parse_public_proof(m, entry.cas_digest))
                    .transpose()?;
                let mut staged = Vec::with_capacity(bundle.facts.len());
                let mut seen_ids = BTreeSet::new();
                let mut seen_subjs = BTreeSet::new();
                for (idx, (subj, extr)) in bundle.facts.into_iter().enumerate() {
                    let fact = extr.fact().clone();
                    let id = fact.id().clone();
                    if self.filing_facts.contains_key(&id) || !seen_ids.insert(id.clone()) {
                        return Err(WitnessError::Duplicate(format!("admitted xbrl filing fact `{id}` already exists")));
                    }
                    if self.filing_subjects.contains_key(&subj) || !seen_subjs.insert(subj.clone()) {
                        return Err(WitnessError::Duplicate(format!("admitted xbrl filing subject `{subj}` already exists")));
                    }
                    let offset = u32::try_from(idx).map_err(|_| WitnessError::Invalid("xbrl batch ordinal overflow".into()))?;
                    let mut fact_adm = base_admission.clone();
                    fact_adm.ordinal = base_admission.ordinal.checked_add(offset)
                        .ok_or_else(|| WitnessError::Invalid("xbrl batch ordinal overflow".into()))?;
                    staged.push((subj, id, fact.clone(), AdmittedFilingFact { fact, admission: fact_adm, public_proof: public_proof.clone() }));
                }
                // Validate the entire staged batch atomically against FilingHistory before mutating self.
                {
                    let mut versions: Vec<_> = self.filing_versions.iter().filter(|(t, _)| t == &bundle.scope_tag).map(|(_, v)| v.clone()).collect();
                    let revisions: Vec<_> = self.filing_revisions.iter().filter(|(t, _)| t == &bundle.scope_tag).map(|(_, r)| r.clone()).collect();
                    let orders: Vec<_> = self.filing_orders.iter().filter(|(t, _)| t == &bundle.scope_tag).map(|(_, o)| o.clone()).collect();
                    versions.extend(staged.iter().map(|(_, _, _, adm)| adm.clone()));
                    let scope = FilingDecisionScope {
                        world: self.world.clone(),
                        context: ScopeId::parse("CELL-FIL")?,
                        principal: ScopeId::parse("ingest-probe")?,
                        observation_policy: Digest::from_bytes([1u8; 32]),
                    };
                    let _ = FilingHistory::from_admitted(scope, versions, revisions, orders)?;
                }
                let first_id = staged.first().map_or_else(|| entry.subject.to_owned(), |(_, id, _, _)| id.to_string());
                for (subj, id, fact, admitted) in staged {
                    self.filing_versions.push((bundle.scope_tag.clone(), admitted));
                    self.filing_facts.insert(id.clone(), fact);
                    self.filing_subjects.insert(subj, id);
                }
                first_id
            }
            other => return Err(WitnessError::Invalid(format!("unsupported witness record_kind `{other}`"))),
        };
        Ok(AppliedWitness {
            record_kind: entry.record_kind.to_owned(),
            subject: entry.subject.to_owned(),
            canonical_id,
            seq: entry.seq,
        })
    }

    fn probe_filing_history(
        &self, scope_tag: &str, extra_ver: Option<AdmittedFilingFact>,
        extra_rev: Option<FilingRevision>, extra_ord: Option<FilingOrderInputs>,
    ) -> Result<(), WitnessError> {
        let mut versions: Vec<_> = self.filing_versions.iter().filter(|(t, _)| t == scope_tag).map(|(_, v)| v.clone()).collect();
        let mut revisions: Vec<_> = self.filing_revisions.iter().filter(|(t, _)| t == scope_tag).map(|(_, v)| v.clone()).collect();
        let mut orders: Vec<_> = self.filing_orders.iter().filter(|(t, _)| t == scope_tag).map(|(_, v)| v.clone()).collect();
        if let Some(v) = extra_ver { versions.push(v); }
        if let Some(r) = extra_rev { revisions.push(r); }
        if let Some(o) = extra_ord { orders.push(o); }
        let scope = FilingDecisionScope {
            world: self.world.clone(),
            context: ScopeId::parse("CELL-FIL")?,
            principal: ScopeId::parse("ingest-probe")?,
            observation_policy: Digest::from_bytes([1u8; 32]),
        };
        let _ = FilingHistory::from_admitted(scope, versions, revisions, orders)?;
        Ok(())
    }

    pub fn build_filing_history(
        &self, scope: FilingDecisionScope, scope_tag: &str,
    ) -> Result<FilingHistory, WitnessError> {
        let versions = self.filing_versions.iter().filter(|(t, _)| t == scope_tag).map(|(_, v)| v.clone()).collect();
        let revisions = self.filing_revisions.iter().filter(|(t, _)| t == scope_tag).map(|(_, v)| v.clone()).collect();
        let orders = self.filing_orders.iter().filter(|(t, _)| t == scope_tag).map(|(_, v)| v.clone()).collect();
        Ok(FilingHistory::from_admitted(scope, versions, revisions, orders)?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn project_filing_binding(
        history: &FilingHistory, cell: FilingCell, extraction: FilingExtraction,
        policy: FilingVintagePolicy, cut: QueryCut, mode: FilingReadMode,
        require_fact: Option<FilingFactId>, ctx: &ViewContext<'_>,
    ) -> Result<Projected<Result<FilingSelection, FilingQueryError>>, ClaimError> {
        history.project(&FilingQuery { cell, policy: Some(policy), cut, parser: extraction, mode, require_fact }, ctx)
    }

    pub fn project_legal_ref(
        &self, r: &LegalIntervalRef, cut: &QueryCut, ctx: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalIntervalSelection, RecordError>>, WitnessError> {
        let series_key = if let Some((_, sk)) = self.legal_subjects.get(&r.history_ref) {
            sk
        } else if let Ok(id) = LegalFactId::parse(&r.history_ref) && let Some((_, sk)) = self.legal_facts.get(&id) {
            sk
        } else {
            return Ok(Projected::NotFound);
        };
        let versions = self.legal_versions.get(series_key).cloned().unwrap_or_default();
        let hist = LegalHistory::from_admitted(versions)?;
        Ok(hist.project_interval(&self.world, r.interval, cut, ctx)?)
    }
}

/// Parse an explicit `DisclosureUse` descriptor (or default to internal `TypedValue` with no extra source uses).
pub fn parse_disclosure_use(val: Option<&Value>, default_venue: DisclosureVenue) -> Result<DisclosureUse, WitnessError> {
    let Some(v) = val else {
        return Ok(DisclosureUse { venue: default_venue, form: DisclosureForm::TypedValue, sources: BTreeMap::new() });
    };
    let obj = as_obj(v, "disclosure_use")?;
    check_keys(obj, &["venue", "form", "sources"])?;
    let venue = opt_obj(obj, "venue")?.map(parse_venue).transpose()?.unwrap_or(default_venue);
    let form = opt_str(obj, "form")?.map(parse_form).transpose()?.unwrap_or(DisclosureForm::TypedValue);
    let mut sources = BTreeMap::new();
    if let Some(arr) = opt_arr(obj, "sources")? {
        for item in arr {
            let sm = as_obj(item, "source_use")?;
            check_keys(sm, &["source", "terms", "fields", "byte_objects", "reconstruction_inputs", "conditions"])?;
            let sr = SourceRights { source: parse_digest_str(req_str(sm, "source")?)?, terms: parse_digest_str(req_str(sm, "terms")?)? };
            let mut conditions = BTreeMap::new();
            if let Some(co) = opt_obj(sm, "conditions")? {
                for (k, cv) in co {
                    conditions.insert(ScopeId::parse(k)?, parse_digest_str(as_str(cv, "condition digest")?)?);
                }
            }
            if sources.insert(sr, SourceUse {
                fields: opt_scope_set(sm, "fields")?,
                byte_objects: opt_digest_set(sm, "byte_objects")?,
                reconstruction_inputs: opt_digest_set(sm, "reconstruction_inputs")?,
                conditions,
            }).is_some() {
                return Err(WitnessError::Invalid("duplicate source_rights entry in disclosure_use.sources".into()));
            }
        }
    }
    Ok(DisclosureUse { venue, form, sources })
}

pub fn parse_label_opt(val: Option<&Value>) -> Result<Label, WitnessError> {
    match val { None | Some(Value::Null) => Ok(Label::public()), Some(v) => parse_label_val(v) }
}

// ---------- Record & domain template parsers ----------

fn ensure_absent<V>(map: &BTreeMap<String, V>, key: &str, label: &str) -> Result<(), WitnessError> {
    if map.contains_key(key) {
        Err(WitnessError::Duplicate(format!("{label} `{key}` already admitted (immutable)")))
    } else {
        Ok(())
    }
}

fn parse_world_matching(raw: &str, expected: &WorldId) -> Result<WorldId, WitnessError> {
    let w = WorldId::parse(raw).map_err(|e| WitnessError::Invalid(format!("invalid world `{raw}`: {e}")))?;
    if &w != expected {
        return Err(WitnessError::WorldMismatch(format!("witness world `{w}` does not match active world `{expected}`")));
    }
    Ok(w)
}

fn parse_recorded_act(obj: &[(String, Value)], expected_world: &WorldId) -> Result<RecordedIssuerAct, WitnessError> {
    check_keys(obj, &["actor", "role", "world", "at", "receipt", "origin", "supported"])?;
    let world = parse_world_matching(req_str(obj, "world")?, expected_world)?;
    let at = Instant::from_unix_seconds(req_i64(obj, "at")?);
    let origin = match req_str(obj, "origin")? {
        "ingested" => IssuerActOrigin::Ingested,
        "simulated" => IssuerActOrigin::Simulated,
        other => return Err(WitnessError::Invalid(format!("unknown issuer act origin `{other}`"))),
    };
    let supported = match opt_obj(obj, "supported")? {
        Some(sm) => parse_supported_time(sm)?,
        None => SupportedTime::at(at),
    };
    let act = IssuerAct {
        actor: ScopeId::parse(req_str(obj, "actor")?)?,
        role: ScopeId::parse(req_str(obj, "role")?)?,
        world,
        at,
        receipt: parse_digest_str(req_str(obj, "receipt")?)?,
        origin,
    };
    Ok(RecordedIssuerAct::from_admitted(act, supported)?)
}

fn parse_legal_kind(s: &str) -> Result<LegalKind, WitnessError> {
    match s {
        "tariff_record" => Ok(LegalKind::TariffRecord),
        "rate_component" => Ok(LegalKind::RateComponent),
        "rate_case" => Ok(LegalKind::RateCase),
        "order" => Ok(LegalKind::Order),
        "certificate" => Ok(LegalKind::Certificate),
        "settlement" => Ok(LegalKind::Settlement),
        "contract_term" => Ok(LegalKind::ContractTerm),
        "capacity_right" => Ok(LegalKind::CapacityRight),
        "scheduled_quantity" => Ok(LegalKind::ScheduledQuantity),
        "confirmed_quantity" => Ok(LegalKind::ConfirmedQuantity),
        "allocated_quantity" => Ok(LegalKind::AllocatedQuantity),
        "notice" => Ok(LegalKind::Notice),
        "maop_of_record" => Ok(LegalKind::MaopOfRecord),
        "designation" => Ok(LegalKind::Designation),
        "index_ceiling" => Ok(LegalKind::IndexCeiling),
        "filing_act" => Ok(LegalKind::FilingAct),
        other => Err(WitnessError::Invalid(format!("unknown legal kind `{other}`"))),
    }
}

fn parse_issuer(v: &Value) -> Result<Issuer, WitnessError> {
    if let Value::String(s) = v {
        return match s.as_str() {
            "ferc" => Ok(Issuer::Ferc),
            "phmsa" => Ok(Issuer::Phmsa),
            "cer" => Ok(Issuer::Cer),
            other => Err(WitnessError::Invalid(format!("unknown issuer `{other}`"))),
        };
    }
    let m = as_obj(v, "issuer")?;
    check_keys(m, &["type", "id", "parties"])?;
    match req_str(m, "type")? {
        "state_commission" => Ok(Issuer::StateCommission(ScopeId::parse(req_str(m, "id")?)?)),
        "court" => Ok(Issuer::Court(ScopeId::parse(req_str(m, "id")?)?)),
        "operator" => Ok(Issuer::Operator(ScopeId::parse(req_str(m, "id")?)?)),
        "transporter" => Ok(Issuer::Transporter(ScopeId::parse(req_str(m, "id")?)?)),
        "shipper" => Ok(Issuer::Shipper(ScopeId::parse(req_str(m, "id")?)?)),
        "contract_parties" => Ok(Issuer::ContractParties(opt_scope_set(m, "parties")?)),
        other => Err(WitnessError::Invalid(format!("unknown issuer type `{other}`"))),
    }
}

fn parse_instrument(m: &[(String, Value)]) -> Result<LegalInstrument, WitnessError> {
    check_keys(m, &["identity", "version", "locator"])?;
    Ok(LegalInstrument {
        identity: ScopeId::parse(req_str(m, "identity")?)?,
        version: ScopeId::parse(req_str(m, "version")?)?,
        locator: req_str(m, "locator")?.to_owned(),
    })
}

fn parse_legal_payload(m: &[(String, Value)]) -> Result<LegalPayload, WitnessError> {
    match req_str(m, "type")? {
        "money" => {
            check_keys(m, &["type", "ccy", "minor", "source_scale", "reporting_scale"])?;
            Ok(LegalPayload::money(parse_money(m)?))
        }
        "rate" => {
            check_keys(m, &["type", "schedule", "component", "value", "minimum", "maximum"])?;
            Ok(LegalPayload::rate(
                ScopeId::parse(req_str(m, "schedule")?)?,
                ScopeId::parse(req_str(m, "component")?)?,
                parse_price(req_obj(m, "value")?)?,
                opt_obj(m, "minimum")?.map(parse_price).transpose()?,
                opt_obj(m, "maximum")?.map(parse_price).transpose()?,
            )?)
        }
        "clause" => {
            check_keys(m, &["type", "locator", "text_sha256"])?;
            Ok(LegalPayload::clause(req_str(m, "locator")?.to_owned(), SourceSha256::parse_hex(req_str(m, "text_sha256")?)?)?)
        }
        "right" => {
            check_keys(m, &["type", "subject", "terms"])?;
            Ok(LegalPayload::right(ScopeId::parse(req_str(m, "subject")?)?, parse_digest_str(req_str(m, "terms")?)?)?)
        }
        "designation" => {
            check_keys(m, &["type", "subject", "category"])?;
            Ok(LegalPayload::designation(ScopeId::parse(req_str(m, "subject")?)?, ScopeId::parse(req_str(m, "category")?)?))
        }
        "quantity" => parse_quantity_dispatch(m, false).map(|q| match q { QtyResult::Legal(lp) => lp, QtyResult::Filing(_) => unreachable!() }),
        other => Err(WitnessError::Invalid(format!("unknown legal payload type `{other}`"))),
    }
}

enum QtyResult { Legal(LegalPayload), Filing(FilingValue) }

fn parse_quantity_dispatch(m: &[(String, Value)], for_filing: bool) -> Result<QtyResult, WitnessError> {
    if for_filing {
        check_keys(m, &["type", "kind", "mantissa", "scale", "source_scale", "reporting_scale", "basis", "decimals", "precision"])?;
    } else {
        check_keys(m, &["type", "kind", "mantissa", "scale", "source_scale", "reporting_scale", "basis"])?;
    }
    let kind = req_str(m, "kind")?;
    let mantissa = req_i128(m, "mantissa")?;
    let scale = req_u8(m, "scale")?;
    let src_s = opt_u8(m, "source_scale")?.unwrap_or(scale);
    let rep_s = opt_u8(m, "reporting_scale")?.unwrap_or(scale);
    let row = parse_basis_row(req_obj(m, "basis")?)?;
    let bid = row.id().clone();
    let reg = Registry::new([row], []).map_err(|e| WitnessError::Invalid(format!("basis registry: {e}")))?;
    macro_rules! build {
        ($k:ty) => {{
            let q = ExactQty::<$k>::new(mantissa, scale, src_s, rep_s, bid, &reg)
                .map_err(|e| WitnessError::Invalid(format!("exact qty: {e}")))?;
            if for_filing { QtyResult::Filing(FilingValue::quantity(&q)?) } else { QtyResult::Legal(LegalPayload::quantity(&q)?) }
        }};
    }
    Ok(match kind {
        "gas_volume" => build!(GasVolume),
        "energy" => build!(EnergyKind),
        "liq_volume" => build!(LiquidVolume),
        "volume_distance" => build!(VolumeDistance),
        "fraction" => build!(FractionKind),
        "fraction_delta" => build!(FractionDeltaKind),
        "pressure" => build!(PressureKind),
        "temp_abs" => build!(TempAbsKind),
        "temp_delta" => build!(TempDeltaKind),
        "duration" => build!(DurationKind),
        "power" => build!(PowerKind),
        "length" => build!(LengthKind),
        other => return Err(WitnessError::Invalid(format!("unsupported quantity kind `{other}`"))),
    })
}

fn parse_money(m: &[(String, Value)]) -> Result<Money, WitnessError> {
    let ccy = match req_str(m, "ccy")? {
        "USD" => Ccy::Usd,
        "CAD" => Ccy::Cad,
        other => return Err(WitnessError::Invalid(format!("unsupported currency `{other}`"))),
    };
    let minor = req_i128(m, "minor")?;
    match (opt_u8(m, "source_scale")?, opt_u8(m, "reporting_scale")?) {
        (None, None) => Ok(Money::new(ccy, minor)),
        (ss, rs) => Money::with_precision(
            ccy,
            minor,
            MoneyPrecision { scale: 2, source_scale: ss.unwrap_or(2), reporting_scale: rs.unwrap_or(2) },
        )
        .map_err(|e| WitnessError::Invalid(format!("money precision: {e}"))),
    }
}

fn parse_price(m: &[(String, Value)]) -> Result<Price, WitnessError> {
    check_keys(m, &["ccy", "mantissa", "scale", "kind", "basis_id"])?;
    let ccy = match req_str(m, "ccy")? {
        "USD" => Ccy::Usd,
        "CAD" => Ccy::Cad,
        other => return Err(WitnessError::Invalid(format!("unsupported price currency `{other}`"))),
    };
    let kind: &'static str = match req_str(m, "kind")? {
        "gas_volume" => "gas_volume",
        "energy" => "energy",
        "liq_volume" => "liq_volume",
        "volume_distance" => "volume_distance",
        "fraction" => "fraction",
        "fraction_delta" => "fraction_delta",
        "pressure" => "pressure",
        "temp_abs" => "temp_abs",
        "temp_delta" => "temp_delta",
        "duration" => "duration",
        "power" => "power",
        "length" => "length",
        other => return Err(WitnessError::Invalid(format!("unknown price unit kind `{other}`"))),
    };
    let basis = BasisId::parse(req_str(m, "basis_id")?).map_err(|e| WitnessError::Invalid(e.to_string()))?;
    Price::new(ccy, req_i128(m, "mantissa")?, req_u8(m, "scale")?, KindAndBasis { kind, basis })
        .map_err(|e| WitnessError::Invalid(format!("invalid price: {e}")))
}

fn parse_liq_basis(s: &str) -> Result<LiqBasis, WitnessError> {
    match s {
        "gsv_60f" => Ok(LiqBasis::Gsv60F),
        "nsv_60f" => Ok(LiqBasis::Nsv60F),
        "gsv_15c" => Ok(LiqBasis::Gsv15C),
        "nsv_15c" => Ok(LiqBasis::Nsv15C),
        "observed" => Ok(LiqBasis::Observed),
        other => Err(WitnessError::Invalid(format!("unknown liquid basis `{other}`"))),
    }
}

fn parse_basis_row(m: &[(String, Value)]) -> Result<BasisRow, WitnessError> {
    check_keys(m, &[
        "id", "unit", "definition", "liq_basis", "btu", "joules_num", "joules_den",
        "pressure_num", "pressure_den", "pressure_unit", "temp_num", "temp_den", "temp_unit",
        "water_basis", "source_ref", "source_digest",
    ])?;
    let id = BasisId::parse(req_str(m, "id")?).map_err(|e| WitnessError::Invalid(e.to_string()))?;
    let unit = Unit::parse(req_str(m, "unit")?).map_err(|e| WitnessError::Invalid(format!("{e}")))?;
    let source = Source::new(req_str(m, "source_ref")?, parse_digest_str(req_str(m, "source_digest")?)?)
        .map_err(|e| WitnessError::Invalid(format!("{e}")))?;
    let def = match req_str(m, "definition")? {
        "gas" => {
            let p_rat = Rational::new(req_i128(m, "pressure_num")?, parse_int_token::<u128>(req_val(m, "pressure_den")?, "pressure_den")?)
                .map_err(|e| WitnessError::Invalid(format!("{e}")))?;
            let pu = match req_str(m, "pressure_unit")? {
                "pa" => PressureUnit::Pascal,
                "kpa" => PressureUnit::Kilopascal,
                "psi" | "psia" => PressureUnit::Psi,
                other => return Err(WitnessError::Invalid(format!("unknown pressure_unit `{other}`"))),
            };
            let pressure = PressureAbs::new(p_rat, pu).map_err(|e| WitnessError::Invalid(format!("{e}")))?;
            let t_rat = Rational::new(req_i128(m, "temp_num")?, parse_int_token::<u128>(req_val(m, "temp_den")?, "temp_den")?)
                .map_err(|e| WitnessError::Invalid(format!("{e}")))?;
            let temperature = match req_str(m, "temp_unit")? {
                "k" => TempAbs::kelvin(t_rat),
                "c" => TempAbs::celsius(t_rat),
                "f" => TempAbs::fahrenheit(t_rat),
                other => return Err(WitnessError::Invalid(format!("unknown temp_unit `{other}`"))),
            }.map_err(|e| WitnessError::Invalid(format!("{e}")))?;
            let water = match req_str(m, "water_basis")? {
                "dry" => WaterBasis::Dry,
                "saturated" => WaterBasis::Saturated,
                "as_delivered" => WaterBasis::AsDelivered,
                other => return Err(WitnessError::Invalid(format!("unknown water_basis `{other}`"))),
            };
            BasisDefinition::Gas(GasBase { pressure, temperature, water, source: source.clone() })
        }
        "liquid" => BasisDefinition::Liquid(parse_liq_basis(req_str(m, "liq_basis")?)?),
        "volume_distance" => BasisDefinition::VolumeDistance(parse_liq_basis(req_str(m, "liq_basis")?)?),
        "energy" => {
            let btu = match req_str(m, "btu")? {
                "it" => BtuDef::It,
                "f59" => BtuDef::F59,
                "f60" => BtuDef::F60,
                "thermochemical" => BtuDef::Thermochemical,
                other => return Err(WitnessError::Invalid(format!("unknown btu def `{other}`"))),
            };
            let jpb = Rational::new(req_i128(m, "joules_num")?, parse_int_token::<u128>(req_val(m, "joules_den")?, "joules_den")?)
                .map_err(|e| WitnessError::Invalid(format!("{e}")))?;
            BasisDefinition::Energy { btu, joules_per_btu: jpb }
        }
        "si_energy" => BasisDefinition::SiEnergy,
        "dimensionless" => BasisDefinition::Dimensionless,
        "absolute_pressure" => BasisDefinition::AbsolutePressure,
        "absolute_temperature" => BasisDefinition::AbsoluteTemperature,
        "temperature_delta" => BasisDefinition::TemperatureDelta,
        "duration" => BasisDefinition::Duration,
        "power" => BasisDefinition::Power,
        "length" => BasisDefinition::Length,
        other => return Err(WitnessError::Invalid(format!("unsupported basis definition `{other}`"))),
    };
    BasisRow::new(id, unit, def, source).map_err(|e| WitnessError::Invalid(format!("{e}")))
}

fn parse_legal_time(m: &[(String, Value)]) -> Result<LegalTime, WitnessError> {
    check_keys(m, &["act_time", "effective", "publication_time", "record_time"])?;
    Ok(LegalTime::new(
        parse_supported_time(req_obj(m, "act_time")?)?,
        parse_time_interval(req_obj(m, "effective")?)?,
        parse_availability(req_obj(m, "publication_time")?)?,
        parse_time_evidence(req_obj(m, "record_time")?)?,
    ))
}

fn parse_legal_status(v: &Value) -> Result<LegalStatus, WitnessError> {
    if let Value::String(s) = v {
        return match s.as_str() {
            "filed" => Ok(LegalStatus::Filed),
            "suspended" => Ok(LegalStatus::Suspended),
            "effective_subject_to_refund" => Ok(LegalStatus::EffectiveSubjectToRefund),
            "final" => Ok(LegalStatus::Final { judicial_review_pending: false }),
            "final_review_pending" => Ok(LegalStatus::Final { judicial_review_pending: true }),
            "vacated" => Ok(LegalStatus::VacatedOrRemanded { vacatur: true }),
            "remanded" => Ok(LegalStatus::VacatedOrRemanded { vacatur: false }),
            "rejected" => Ok(LegalStatus::Rejected),
            "withdrawn" => Ok(LegalStatus::Withdrawn),
            "superseded" => Ok(LegalStatus::Superseded),
            "expired" => Ok(LegalStatus::Expired),
            other => Err(WitnessError::Invalid(format!("unknown legal status `{other}`"))),
        };
    }
    let m = as_obj(v, "legal_status")?;
    check_keys(m, &["type", "judicial_review_pending", "vacatur"])?;
    match req_str(m, "type")? {
        "final" => Ok(LegalStatus::Final { judicial_review_pending: req_bool(m, "judicial_review_pending")? }),
        "vacated_or_remanded" => Ok(LegalStatus::VacatedOrRemanded { vacatur: req_bool(m, "vacatur")? }),
        other => parse_legal_status(&Value::String(other.to_owned())),
    }
}

fn parse_retroactivity(v: &Value) -> Result<Retroactivity, WitnessError> {
    if let Value::String(s) = v {
        return match s.as_str() {
            "none" => Ok(Retroactivity::None),
            "prospective_only" => Ok(Retroactivity::ProspectiveOnly),
            other => Err(WitnessError::Invalid(format!("unknown retroactivity `{other}`"))),
        };
    }
    let m = as_obj(v, "retroactivity")?;
    check_keys(m, &["type", "rule", "clause", "period"])?;
    match req_str(m, "type")? {
        "none" => Ok(Retroactivity::None),
        "prospective_only" => Ok(Retroactivity::ProspectiveOnly),
        "refund_with_interest" => Ok(Retroactivity::RefundWithInterest { rule: ScopeId::parse(req_str(m, "rule")?)? }),
        "ppa_to_production_month" => Ok(Retroactivity::PpaToProductionMonth { clause: ScopeId::parse(req_str(m, "clause")?)? }),
        "true_up" => Ok(Retroactivity::TrueUp { period: ScopeId::parse(req_str(m, "period")?)? }),
        other => Err(WitnessError::Invalid(format!("unknown retroactivity type `{other}`"))),
    }
}

fn parse_jurisdiction(v: &Value) -> Result<Jurisdiction, WitnessError> {
    if let Value::String(s) = v {
        return match s.as_str() {
            "nga4" => Ok(Jurisdiction::Nga4),
            "nga5" => Ok(Jurisdiction::Nga5),
            "nga7" => Ok(Jurisdiction::Nga7),
            "ngpa311" => Ok(Jurisdiction::Ngpa311),
            "hinshaw" => Ok(Jurisdiction::Hinshaw),
            "ica" => Ok(Jurisdiction::Ica),
            "undetermined" => Ok(Jurisdiction::Undetermined),
            other => Err(WitnessError::Invalid(format!("unknown jurisdiction `{other}`"))),
        };
    }
    let m = as_obj(v, "jurisdiction")?;
    check_keys(m, &["state"])?;
    Ok(Jurisdiction::State(ScopeId::parse(req_str(m, "state")?)?))
}

fn parse_record_truth(s: &str) -> Result<RecordTruth, WitnessError> {
    match s {
        "yes" => Ok(RecordTruth::Yes),
        "no" => Ok(RecordTruth::No),
        "unknown" => Ok(RecordTruth::Unknown),
        other => Err(WitnessError::Invalid(format!("unknown record truth `{other}`"))),
    }
}

fn parse_record_support(m: &[(String, Value)]) -> Result<LegalRecordSupport, WitnessError> {
    check_keys(m, &["traceable", "verifiable", "complete"])?;
    Ok(LegalRecordSupport {
        traceable: parse_record_truth(req_str(m, "traceable")?)?,
        verifiable: parse_record_truth(req_str(m, "verifiable")?)?,
        complete: parse_record_truth(req_str(m, "complete")?)?,
    })
}

fn parse_provenance(m: &[(String, Value)], store: &AdmittedWitnessStore) -> Result<RecordProvenance, WitnessError> {
    check_keys(m, &["claims", "legal_facts", "sources", "recipes", "acts"])?;
    let mut claims = BTreeSet::new();
    for v in opt_arr(m, "claims")?.unwrap_or(&[]) {
        claims.insert(ClaimId::parse(as_str(v, "claim id")?).map_err(|e| WitnessError::Invalid(e.to_string()))?);
    }
    let mut legal_facts = BTreeSet::new();
    for v in opt_arr(m, "legal_facts")?.unwrap_or(&[]) {
        legal_facts.insert(store.legal_fact_id(as_str(v, "legal_fact ref")?)?);
    }
    let mut sources = BTreeSet::new();
    for v in opt_arr(m, "sources")?.unwrap_or(&[]) {
        sources.insert(SourceSha256::parse_hex(as_str(v, "source sha256")?)?);
    }
    let mut recipes = BTreeSet::new();
    for v in opt_arr(m, "recipes")?.unwrap_or(&[]) {
        let rm = as_obj(v, "recipe")?;
        check_keys(rm, &["transform", "code_revision", "parameters", "seed_commitment"])?;
        recipes.insert(RecordRecipe {
            transform: TransformId::parse(req_str(rm, "transform")?)?,
            code_revision: ScopeId::parse(req_str(rm, "code_revision")?)?,
            parameters: parse_digest_str(req_str(rm, "parameters")?)?,
            seed_commitment: opt_str(rm, "seed_commitment")?.map(parse_digest_str).transpose()?,
        });
    }
    Ok(RecordProvenance { claims, legal_facts, sources, recipes, acts: opt_digest_set(m, "acts")? })
}

fn parse_input_restrictions(v: &Value) -> Result<BTreeMap<RecordInputId, SourceRestrictions>, WitnessError> {
    let mut out = BTreeMap::new();
    for item in as_arr(v, "input_restrictions")? {
        let m = as_obj(item, "input_restriction")?;
        check_keys(m, &["kind", "id", "label", "rights"])?;
        let raw = req_str(m, "id")?;
        let key = match req_str(m, "kind")? {
            "claim" => RecordInputId::Claim(ClaimId::parse(raw).map_err(|e| WitnessError::Invalid(e.to_string()))?),
            "legal" => RecordInputId::Legal(LegalFactId::parse(raw)?),
            "source" => RecordInputId::Source(SourceSha256::parse_hex(raw)?),
            "act" => RecordInputId::Act(parse_digest_str(raw)?),
            "parameters" => RecordInputId::Parameters(parse_digest_str(raw)?),
            "filing" => RecordInputId::Filing(FilingFactId::parse(raw)?),
            other => return Err(WitnessError::Invalid(format!("unknown record input kind `{other}`"))),
        };
        if out.insert(key, SourceRestrictions { label: opt_label(m, "label")?, rights: opt_rights_manifest(m, "rights")? }).is_some() {
            return Err(WitnessError::Invalid("duplicate entry in input_restrictions".into()));
        }
    }
    Ok(out)
}

fn parse_filing_key(m: &[(String, Value)]) -> Result<FilingKey, WitnessError> {
    check_keys(m, &["cell", "vintage"])?;
    Ok(FilingKey { cell: parse_filing_cell(req_obj(m, "cell")?)?, vintage: parse_filing_vintage(req_val(m, "vintage")?)? })
}

fn parse_filing_cell(m: &[(String, Value)]) -> Result<FilingCell, WitnessError> {
    check_keys(m, &["respondent", "form", "period", "locator"])?;
    Ok(FilingCell {
        respondent: parse_respondent(req_val(m, "respondent")?)?,
        form: parse_filing_form(req_val(m, "form")?)?,
        period: parse_filing_period(req_obj(m, "period")?)?,
        locator: parse_filing_locator(req_obj(m, "locator")?)?,
    })
}

fn parse_respondent(v: &Value) -> Result<FilingRespondent, WitnessError> {
    if let Value::String(s) = v {
        return Ok(FilingRespondent::Cid(ScopeId::parse(s)?));
    }
    let m = as_obj(v, "respondent")?;
    check_keys(m, &["cid", "opid"])?;
    if let Some(c) = opt_str(m, "cid")? {
        Ok(FilingRespondent::Cid(ScopeId::parse(c)?))
    } else {
        Ok(FilingRespondent::Opid(req_u32(m, "opid")?))
    }
}

fn parse_filing_form(v: &Value) -> Result<FilingForm, WitnessError> {
    if let Value::String(s) = v {
        return match s.as_str() {
            "2" | "form2" => Ok(FilingForm::Form2),
            "2A" | "form2a" => Ok(FilingForm::Form2A),
            "3Q" | "form3q" => Ok(FilingForm::Form3Q),
            "6" | "form6" => Ok(FilingForm::Form6),
            "6Q" | "form6q" => Ok(FilingForm::Form6Q),
            other => Err(WitnessError::Invalid(format!("unknown filing form `{other}`"))),
        };
    }
    let m = as_obj(v, "form")?;
    check_keys(m, &["cer", "other"])?;
    if let Some(c) = opt_str(m, "cer")? {
        Ok(FilingForm::Cer(ScopeId::parse(c)?))
    } else {
        Ok(FilingForm::Other(ScopeId::parse(req_str(m, "other")?)?))
    }
}

fn parse_filing_period(m: &[(String, Value)]) -> Result<FilingPeriod, WitnessError> {
    check_keys(m, &["instant", "start", "end"])?;
    if let Some(at) = opt_i64(m, "instant")? {
        Ok(FilingPeriod::Instant(Instant::from_unix_seconds(at)))
    } else {
        Ok(FilingPeriod::Duration(TimeInterval::new(
            Instant::from_unix_seconds(req_i64(m, "start")?),
            Instant::from_unix_seconds(req_i64(m, "end")?),
        ).map_err(|e| WitnessError::Invalid(format!("{e}")))?))
    }
}

fn parse_qname(m: &[(String, Value)]) -> Result<FilingQName, WitnessError> {
    check_keys(m, &["namespace", "local_name"])?;
    Ok(FilingQName { namespace: req_str(m, "namespace")?.to_owned(), local_name: req_str(m, "local_name")?.to_owned() })
}

fn parse_xbrl_dims(m: &[(String, Value)]) -> Result<BTreeMap<FilingQName, FilingDimensionValue>, WitnessError> {
    let mut dims = BTreeMap::new();
    for item in opt_arr(m, "dimensions")?.unwrap_or(&[]) {
        let dm = as_obj(item, "dimension")?;
        check_keys(dm, &["axis", "explicit", "typed"])?;
        let axis = parse_qname(req_obj(dm, "axis")?)?;
        let val = if let Some(eo) = opt_obj(dm, "explicit")? {
            FilingDimensionValue::Explicit(parse_qname(eo)?)
        } else {
            FilingDimensionValue::Typed(req_str(dm, "typed")?.to_owned())
        };
        if dims.insert(axis, val).is_some() {
            return Err(WitnessError::Invalid("duplicate XBRL dimension axis".into()));
        }
    }
    Ok(dims)
}

fn parse_filing_locator(m: &[(String, Value)]) -> Result<FilingLocator, WitnessError> {
    match req_str(m, "type")? {
        "page_line" => {
            check_keys(m, &["type", "page", "line", "column"])?;
            Ok(FilingLocator::PageLine {
                page: req_str(m, "page")?.to_owned(),
                line: req_str(m, "line")?.to_owned(),
                column: opt_str(m, "column")?.map(ToOwned::to_owned),
            })
        }
        "xbrl" => {
            check_keys(m, &["type", "element", "context", "dimensions"])?;
            Ok(FilingLocator::Xbrl {
                element: parse_qname(req_obj(m, "element")?)?,
                context: req_str(m, "context")?.to_owned(),
                dimensions: parse_xbrl_dims(m)?,
            })
        }
        "xbrl_text" => {
            check_keys(m, &["type", "element", "context", "dimensions", "language"])?;
            Ok(FilingLocator::XbrlText {
                element: parse_qname(req_obj(m, "element")?)?,
                context: req_str(m, "context")?.to_owned(),
                dimensions: parse_xbrl_dims(m)?,
                language: req_str(m, "language")?.to_owned(),
            })
        }
        other => Err(WitnessError::Invalid(format!("unknown filing locator type `{other}`"))),
    }
}

fn parse_filing_vintage(v: &Value) -> Result<FilingVintage, WitnessError> {
    if let Value::String(s) = v && s == "originally_filed" {
        return Ok(FilingVintage::OriginallyFiled);
    }
    let m = as_obj(v, "vintage")?;
    check_keys(m, &["type", "number"])?;
    match req_str(m, "type")? {
        "originally_filed" => Ok(FilingVintage::OriginallyFiled),
        "amended" => Ok(FilingVintage::Amended(req_u32(m, "number")?)),
        "resubmitted" => Ok(FilingVintage::Resubmitted(req_u32(m, "number")?)),
        other => Err(WitnessError::Invalid(format!("unknown filing vintage `{other}`"))),
    }
}

fn parse_filing_extraction(m: &[(String, Value)]) -> Result<FilingExtraction, WitnessError> {
    check_keys(m, &["parser", "parser_version"])?;
    Ok(FilingExtraction { parser: ScopeId::parse(req_str(m, "parser")?)?, parser_version: ScopeId::parse(req_str(m, "parser_version")?)? })
}

fn parse_civil_date(s: &str) -> Result<CivilDate, WitnessError> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !b[..4].iter().chain(&b[5..7]).chain(&b[8..10]).all(u8::is_ascii_digit) {
        return Err(WitnessError::Invalid(format!("invalid civil date `{s}`")));
    }
    let y: i32 = s[..4].parse().map_err(|_| WitnessError::Invalid("civil year".into()))?;
    let mo: u8 = s[5..7].parse().map_err(|_| WitnessError::Invalid("civil month".into()))?;
    let d: u8 = s[8..10].parse().map_err(|_| WitnessError::Invalid("civil day".into()))?;
    CivilDate::new(y, mo, d).map_err(|e| WitnessError::Invalid(format!("{e}")))
}

fn parse_filing_value(m: &[(String, Value)]) -> Result<FilingValue, WitnessError> {
    let mut val = match req_str(m, "type")? {
        "money" => {
            check_keys(m, &["type", "ccy", "minor", "source_scale", "reporting_scale", "decimals", "precision"])?;
            FilingValue::money(parse_money(m)?)
        }
        "quantity" => match parse_quantity_dispatch(m, true)? {
            QtyResult::Filing(fv) => fv,
            QtyResult::Legal(_) => unreachable!(),
        },
        "nil" => {
            check_keys(m, &["type", "reason"])?;
            FilingValue::nil(ScopeId::parse(req_str(m, "reason")?)?)
        }
        "withdrawn" => {
            check_keys(m, &["type", "reason"])?;
            FilingValue::withdrawn(ScopeId::parse(req_str(m, "reason")?)?)
        }
        "text" => {
            check_keys(m, &["type", "value"])?;
            FilingValue::text(req_str(m, "value")?)?
        }
        "date_support" => {
            check_keys(m, &["type", "single", "list", "start", "end"])?;
            let ds = if let Some(s) = opt_str(m, "single")? {
                FilingDateSupport::Single(parse_civil_date(s)?)
            } else if let Some(arr) = opt_arr(m, "list")? {
                FilingDateSupport::List(arr.iter().map(|v| parse_civil_date(as_str(v, "date")?)).collect::<Result<_, _>>()?)
            } else {
                FilingDateSupport::InclusiveRange {
                    start: parse_civil_date(req_str(m, "start")?)?,
                    end: parse_civil_date(req_str(m, "end")?)?,
                }
            };
            FilingValue::date_support(ds)?
        }
        other => return Err(WitnessError::Invalid(format!("unknown filing value type `{other}`"))),
    };
    let dec = opt_str(m, "decimals")?;
    let prec = opt_str(m, "precision")?;
    if dec.is_some() || prec.is_some() {
        val = val.with_xbrl_accuracy(FilingAccuracy::from_xbrl(dec, prec)?)?;
    }
    Ok(val)
}

fn parse_vintage_policy(v: &Value, store: &AdmittedWitnessStore) -> Result<FilingVintagePolicy, WitnessError> {
    if let Value::String(s) = v && s == "as_originally_filed" {
        return Ok(FilingVintagePolicy::AsOriginallyFiled);
    }
    let m = as_obj(v, "vintage_policy")?;
    check_keys(m, &["type", "at", "order_ref"])?;
    match req_str(m, "type")? {
        "as_originally_filed" => Ok(FilingVintagePolicy::AsOriginallyFiled),
        "latest_as_known_at" => Ok(FilingVintagePolicy::LatestAsKnownAt(Instant::from_unix_seconds(req_i64(m, "at")?))),
        "as_used_by" => Ok(FilingVintagePolicy::AsUsedBy(store.legal_fact_id(req_str(m, "order_ref")?)?)),
        other => Err(WitnessError::Invalid(format!("unknown vintage policy `{other}`"))),
    }
}

fn parse_read_mode(s: Option<&str>) -> Result<FilingReadMode, WitnessError> {
    match s.unwrap_or("operational") {
        "operational" => Ok(FilingReadMode::Operational),
        "historical_public" => Ok(FilingReadMode::HistoricalPublic),
        other => Err(WitnessError::Invalid(format!("unknown filing read mode `{other}`"))),
    }
}

fn parse_decision_scope(m: &[(String, Value)], expected_world: &WorldId) -> Result<FilingDecisionScope, WitnessError> {
    check_keys(m, &["world", "context", "principal", "observation_policy"])?;
    Ok(FilingDecisionScope {
        world: parse_world_matching(req_str(m, "world")?, expected_world)?,
        context: ScopeId::parse(req_str(m, "context")?)?,
        principal: ScopeId::parse(req_str(m, "principal")?)?,
        observation_policy: parse_digest_str(req_str(m, "observation_policy")?)?,
    })
}

fn build_bound_admission(m: &[(String, Value)], seq: u64, cas_digest: Digest) -> Result<FilingAdmission, WitnessError> {
    let adm = FilingAdmission {
        sequence: seq,
        ordinal: opt_u32(m, "ordinal")?.unwrap_or(0),
        available_to_decider: parse_availability(req_obj(m, "available_to_decider")?)?,
        witness: cas_digest,
        restrictions: opt_source_restrictions(m, "admission_restrictions")?,
    };
    check_ingest_label(&adm.restrictions.label)?;
    let _ = adm.fingerprint()?;
    Ok(adm)
}

fn parse_public_proof(m: &[(String, Value)], cas_digest: Digest) -> Result<FilingPublicationProof, WitnessError> {
    check_keys(m, &["public_at", "source_sha256", "restrictions"])?;
    let restrictions = opt_source_restrictions(m, "restrictions")?;
    check_ingest_label(&restrictions.label)?;
    Ok(FilingPublicationProof {
        public_at: parse_supported_time(req_obj(m, "public_at")?)?,
        source_sha256: SourceSha256::parse_hex(req_str(m, "source_sha256")?)?,
        witness: cas_digest,
        restrictions,
    })
}

fn parse_disclosure_policy(m: &[(String, Value)], expected_world: &WorldId) -> Result<DisclosurePolicy, WitnessError> {
    check_keys(m, &["epoch", "worlds", "entitlements", "rights"])?;
    let epoch = req_u64(m, "epoch")?;
    let mut worlds = Vec::new();
    for item in req_arr(m, "worlds")? {
        let wm = as_obj(item, "policy.world")?;
        check_keys(wm, &["world", "label"])?;
        let w = parse_world_matching(req_str(wm, "world")?, expected_world)?;
        worlds.push((w, opt_label(wm, "label")?));
    }
    let mut entitlements = Vec::new();
    for item in opt_arr(m, "entitlements")?.unwrap_or(&[]) {
        let em = as_obj(item, "entitlement")?;
        check_keys(em, &["id", "principal", "world", "compartments", "purposes", "access", "validity"])?;
        let access = match req_str(em, "access")? {
            "content" => EntitlementAccess::Content,
            "existence" => EntitlementAccess::Existence,
            other => return Err(WitnessError::Invalid(format!("unknown entitlement access `{other}`"))),
        };
        entitlements.push(EntitlementGrant {
            id: ScopeId::parse(req_str(em, "id")?)?,
            principal: ScopeId::parse(req_str(em, "principal")?)?,
            world: parse_world_matching(req_str(em, "world")?, expected_world)?,
            compartments: opt_label(em, "compartments")?,
            purposes: opt_scope_set(em, "purposes")?,
            access,
            validity: parse_time_interval(req_obj(em, "validity")?)?,
        });
    }
    let mut rights = Vec::new();
    for item in opt_arr(m, "rights")?.unwrap_or(&[]) {
        let rm = as_obj(item, "rights_grant")?;
        check_keys(rm, &["id", "source", "terms", "world", "recipients", "purposes", "venues", "forms", "fields", "byte_objects", "reconstruction_inputs", "required_conditions", "validity"])?;
        let mut recipients = BTreeSet::new();
        for rv in req_arr(rm, "recipients")? {
            let s = as_str(rv, "recipient")?;
            recipients.insert(if s == "public" { Recipient::Public } else { Recipient::Principal(ScopeId::parse(s)?) });
        }
        let mut venues = BTreeSet::new();
        for vv in req_arr(rm, "venues")? {
            venues.insert(parse_venue(as_obj(vv, "venue")?)?);
        }
        let mut forms = BTreeSet::new();
        for fv in req_arr(rm, "forms")? {
            forms.insert(parse_form(as_str(fv, "form")?)?);
        }
        rights.push(RightsGrant {
            id: ScopeId::parse(req_str(rm, "id")?)?,
            source: SourceRights { source: parse_digest_str(req_str(rm, "source")?)?, terms: parse_digest_str(req_str(rm, "terms")?)? },
            world: parse_world_matching(req_str(rm, "world")?, expected_world)?,
            recipients,
            purposes: opt_scope_set(rm, "purposes")?,
            venues,
            forms,
            fields: opt_scope_set(rm, "fields")?,
            byte_objects: opt_digest_set(rm, "byte_objects")?,
            reconstruction_inputs: opt_digest_set(rm, "reconstruction_inputs")?,
            required_conditions: opt_scope_set(rm, "required_conditions")?,
            validity: parse_time_interval(req_obj(rm, "validity")?)?,
        });
    }
    Ok(DisclosurePolicy::new(epoch, worlds, entitlements, rights)?)
}

fn parse_rate_basis_movement(m: &[(String, Value)]) -> Result<RateBasisMovement, WitnessError> {
    check_keys(m, &["carrier", "origin", "destination", "service", "tariff_item", "customer_scope", "effective"])?;
    let service_or_tariff_item = match (opt_str(m, "service")?, opt_str(m, "tariff_item")?) {
        (Some(s), None) => RateBasisService::Service(s.to_owned()),
        (None, Some(t)) => RateBasisService::TariffItem(t.to_owned()),
        _ => return Err(WitnessError::Invalid("movement requires exactly one of `service` or `tariff_item`".into())),
    };
    let customer_scope = match opt_val(m, "customer_scope") {
        None | Some(Value::Null) => RateBasisCustomerScope::Unspecified,
        Some(Value::String(s)) if s == "unspecified" => RateBasisCustomerScope::Unspecified,
        Some(v) => {
            let cm = as_obj(v, "customer_scope")?;
            check_keys(cm, &["all_customers", "specific"])?;
            match (opt_str(cm, "all_customers")?, opt_str(cm, "specific")?) {
                (Some(a), None) => RateBasisCustomerScope::AllCustomers(a.to_owned()),
                (None, Some(s)) => RateBasisCustomerScope::Specific(s.to_owned()),
                _ => return Err(WitnessError::Invalid("customer_scope requires `all_customers` or `specific`".into())),
            }
        }
    };
    let em = req_obj(m, "effective")?;
    check_keys(em, &["start", "end"])?;
    let effective = RateBasisInterval::new(req_i64(em, "start")?, req_i64(em, "end")?)?;
    Ok(RateBasisMovement {
        carrier: req_str(m, "carrier")?.to_owned(),
        origin: req_str(m, "origin")?.to_owned(),
        destination: req_str(m, "destination")?.to_owned(),
        service_or_tariff_item,
        customer_scope,
        effective,
    })
}

fn parse_rate_basis_template(
    m: &[(String, Value)], expected_world: &WorldId, check_seq: u64, store: &AdmittedWitnessStore,
) -> Result<RateBasisTemplate, WitnessError> {
    check_keys(m, &["world", "movement", "disposition", "evidence"])?;
    let world = parse_world_matching(req_str(m, "world")?, expected_world)?;
    let movement = parse_rate_basis_movement(req_obj(m, "movement")?)?;
    let dm = req_obj(m, "disposition")?;
    check_keys(dm, &["type", "kind", "reason", "detail"])?;
    let disposition = match req_str(dm, "type")? {
        "supported" => RateBasisDisposition::Supported(RateBasisKind::parse(req_str(dm, "kind")?)?),
        "unresolved" => RateBasisDisposition::Unresolved {
            reason: match req_str(dm, "reason")? {
                "missing" => RateBasisUnresolvedReason::Missing,
                "unavailable" => RateBasisUnresolvedReason::Unavailable,
                "unrecognized" => RateBasisUnresolvedReason::Unrecognized,
                other => return Err(WitnessError::Invalid(format!("unknown unresolved reason `{other}`"))),
            },
            detail: req_str(dm, "detail")?.to_owned(),
        },
        "conflicted" => RateBasisDisposition::Conflicted { reason: req_str(dm, "reason")?.to_owned() },
        other => return Err(WitnessError::Invalid(format!("unknown disposition type `{other}`"))),
    };
    let mut evidence = Vec::new();
    for item in opt_arr(m, "evidence")?.unwrap_or(&[]) {
        let em = as_obj(item, "rate_basis_evidence")?;
        check_keys(em, &["original_tag", "source_vintage", "receipt", "receipt_digest", "source_sha256", "source_blake3", "locator", "authority"])?;
        let source_digest = match (opt_str(em, "source_sha256")?, opt_str(em, "source_blake3")?) {
            (Some(h), None) => RateBasisSourceDigest::Sha256(*parse_digest_str(h)?.as_bytes()),
            (None, Some(h)) => RateBasisSourceDigest::Blake3(parse_digest_str(h)?),
            _ => return Err(WitnessError::Invalid("evidence requires exactly one of `source_sha256` or `source_blake3`".into())),
        };
        let authority = opt_obj(em, "authority")?.map(|am| -> Result<RateBasisAuthority, WitnessError> {
            check_keys(am, &["fact", "clause", "status"])?;
            let status = match req_str(am, "status")? {
                "proposed" => RateBasisAuthorityStatus::Proposed,
                "filed" => RateBasisAuthorityStatus::Filed,
                "operative" => RateBasisAuthorityStatus::Operative,
                other => return Err(WitnessError::Invalid(format!("unknown authority status `{other}`"))),
            };
            let raw_fact = req_str(am, "fact")?;
            let resolved_fact = if let Ok(id) = store.legal_fact_id(raw_fact) {
                id.to_string()
            } else {
                raw_fact.to_owned()
            };
            Ok(RateBasisAuthority {
                fact: RuntimeId::parse(&resolved_fact).map_err(|e| WitnessError::Invalid(e.to_string()))?,
                clause: fpline_core::ClauseId::parse(req_str(am, "clause")?).map_err(|e| WitnessError::Invalid(e.to_string()))?,
                status,
            })
        }).transpose()?;
        evidence.push(RateBasisEvidence {
            original_tag: opt_str(em, "original_tag")?.map(ToOwned::to_owned),
            source_vintage: req_str(em, "source_vintage")?.to_owned(),
            receipt: ReceiptId::parse(req_str(em, "receipt")?).map_err(|e| WitnessError::Invalid(e.to_string()))?,
            receipt_digest: parse_digest_str(req_str(em, "receipt_digest")?)?,
            source_digest,
            locator: opt_str(em, "locator")?.map(ToOwned::to_owned),
            authority,
        });
    }
    let tpl = RateBasisTemplate { world, movement, disposition, evidence };
    let probe_cut = QueryCut::new(
        RuntimeId::parse("anc_0000000000000001").map_err(|e| WitnessError::Invalid(e.to_string()))?,
        check_seq,
        Instant::from_unix_seconds(0),
    )?;
    let _ = tpl.bind_cut(&probe_cut)?;
    Ok(tpl)
}

fn parse_legal_ref(m: &[(String, Value)]) -> Result<LegalIntervalRef, WitnessError> {
    check_keys(m, &["history_ref", "interval"])?;
    Ok(LegalIntervalRef { history_ref: req_str(m, "history_ref")?.to_owned(), interval: parse_time_interval(req_obj(m, "interval")?)? })
}

fn parse_basis_ref(
    m: &[(String, Value)], world: &WorldId, seq: u64, store: &AdmittedWitnessStore,
) -> Result<BasisRefTemplate, WitnessError> {
    check_keys(m, &["handoff", "sources"])?;
    let sources = req_arr(m, "sources")?.iter().map(|v| parse_legal_ref(as_obj(v, "legal_ref")?)).collect::<Result<_, _>>()?;
    Ok(BasisRefTemplate { handoff: parse_rate_basis_template(req_obj(m, "handoff")?, world, seq, store)?, sources })
}

fn parse_price_ref(m: &[(String, Value)]) -> Result<TariffPriceRefTemplate, WitnessError> {
    check_keys(m, &["movement", "source", "schedule", "component", "denominator"])?;
    Ok(TariffPriceRefTemplate {
        movement: parse_rate_basis_movement(req_obj(m, "movement")?)?,
        source: parse_legal_ref(req_obj(m, "source")?)?,
        schedule: ScopeId::parse(req_str(m, "schedule")?)?,
        component: ScopeId::parse(req_str(m, "component")?)?,
        denominator: parse_basis_row(req_obj(m, "denominator")?)?,
    })
}

fn parse_movement_spec(
    m: &[(String, Value)], world: &WorldId, seq: u64, cas: Digest, store: &AdmittedWitnessStore,
) -> Result<ParsedMovementSpec, WitnessError> {
    check_keys(m, &["basis", "seed", "proposed_rate", "grandfathered_floor", "notice", "index_year", "reporting_utc_offset_seconds", "rules_version", "rounding_id", "ordinal", "available_to_decider", "admission_restrictions", "sender_label"])?;
    let sm = req_obj(m, "seed")?;
    let seed = match req_str(sm, "type")? {
        "indexed" => {
            check_keys(sm, &["type", "previous_basis", "prior_ceiling", "prior_rate"])?;
            MovementSeedTemplate::Indexed {
                previous_basis: parse_basis_ref(req_obj(sm, "previous_basis")?, world, seq, store)?,
                prior_ceiling: Box::new(parse_price_ref(req_obj(sm, "prior_ceiling")?)?),
                prior_rate: parse_price_ref(req_obj(sm, "prior_rate")?)?,
            }
        }
        "reset_from_non_index" => {
            check_keys(sm, &["type", "previous_basis", "prior_rate"])?;
            MovementSeedTemplate::ResetFromNonIndex {
                previous_basis: parse_basis_ref(req_obj(sm, "previous_basis")?, world, seq, store)?,
                prior_rate: parse_price_ref(req_obj(sm, "prior_rate")?)?,
            }
        }
        "initial_rate" => {
            check_keys(sm, &["type", "rate"])?;
            MovementSeedTemplate::InitialRate { rate: parse_price_ref(req_obj(sm, "rate")?)? }
        }
        other => return Err(WitnessError::Invalid(format!("unknown movement seed type `{other}`"))),
    };
    let notice = opt_obj(m, "notice")?.map(|nm| -> Result<IndexNoticeRefTemplate, WitnessError> {
        check_keys(nm, &["source", "accession", "version", "index_year", "multiplier_mantissa", "multiplier_source_ref", "multiplier_source_digest", "ordinal", "available_to_decider", "admission_restrictions"])?;
        Ok(IndexNoticeRefTemplate {
            source: parse_legal_ref(req_obj(nm, "source")?)?,
            accession: ScopeId::parse(req_str(nm, "accession")?)?,
            version: ScopeId::parse(req_str(nm, "version")?)?,
            index_year: req_i32(nm, "index_year")?,
            multiplier_mantissa: req_i128(nm, "multiplier_mantissa")?,
            multiplier_source_ref: req_str(nm, "multiplier_source_ref")?.to_owned(),
            multiplier_source_digest: opt_str(nm, "multiplier_source_digest")?.map(parse_digest_str).transpose()?,
            admission: build_bound_admission(nm, seq, cas)?,
        })
    }).transpose()?;
    Ok(ParsedMovementSpec {
        basis: parse_basis_ref(req_obj(m, "basis")?, world, seq, store)?,
        seed,
        proposed_rate: opt_obj(m, "proposed_rate")?.map(parse_price_ref).transpose()?,
        grandfathered_floor: opt_obj(m, "grandfathered_floor")?.map(parse_price_ref).transpose()?,
        notice,
        index_year: req_i32(m, "index_year")?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        rules_version: opt_str(m, "rules_version")?.map(ToOwned::to_owned),
        rounding_id: opt_str(m, "rounding_id")?.map(ToOwned::to_owned),
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

fn parse_rollover_spec(
    m: &[(String, Value)], expected_world: &WorldId, seq: u64, cas: Digest, store: &AdmittedWitnessStore,
) -> Result<ParsedRolloverSpec, WitnessError> {
    check_keys(m, &["population", "world", "carrier", "index_year", "reporting_utc_offset_seconds", "anchors", "ordinal", "available_to_decider", "admission_restrictions", "sender_label"])?;
    let world = parse_world_matching(req_str(m, "world")?, expected_world)?;
    let mut anchors = Vec::new();
    for v in req_arr(m, "anchors")? {
        let am = as_obj(v, "rollover_anchor")?;
        check_keys(am, &["basis", "prior_ceiling", "filed_rate"])?;
        anchors.push(ParsedRolloverAnchor {
            basis: parse_basis_ref(req_obj(am, "basis")?, &world, seq, store)?,
            prior_ceiling: parse_price_ref(req_obj(am, "prior_ceiling")?)?,
            filed_rate: parse_price_ref(req_obj(am, "filed_rate")?)?,
        });
    }
    Ok(ParsedRolloverSpec {
        population: ScopeId::parse(req_str(m, "population")?)?,
        world,
        carrier: ScopeId::parse(req_str(m, "carrier")?)?,
        index_year: req_i32(m, "index_year")?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        anchors,
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

fn parse_p700_rule_record(
    m: &[(String, Value)], world: &WorldId, seq: u64, cas: Digest, store: &AdmittedWitnessStore,
) -> Result<ParsedP700RuleRecord, WitnessError> {
    check_keys(m, &["filing_spec", "rules_version", "construction", "mapping_digest", "scope", "scope_tag", "vintage_policy", "respondent", "calendar_year", "reporting_utc_offset_seconds", "bindings", "blank_zero_rules", "ordinal", "available_to_decider", "admission_restrictions", "sender_label"])?;
    let fs = req_obj(m, "filing_spec")?;
    check_keys(fs, &["id", "form", "form_year", "rule_citation", "edition_date", "filer_test", "due_date_rule", "renderer_version", "concept_map_version", "concept_map_sha256"])?;
    let filing_spec = ParsedFilingSpec {
        id: req_str(fs, "id")?.to_owned(),
        form: req_str(fs, "form")?.to_owned(),
        form_year: req_i32(fs, "form_year")?,
        rule_citation: req_str(fs, "rule_citation")?.to_owned(),
        edition_date: req_str(fs, "edition_date")?.to_owned(),
        filer_test: req_str(fs, "filer_test")?.to_owned(),
        due_date_rule: req_str(fs, "due_date_rule")?.to_owned(),
        renderer_version: req_str(fs, "renderer_version")?.to_owned(),
        concept_map_version: req_str(fs, "concept_map_version")?.to_owned(),
        concept_map_sha256: *parse_digest_str(req_str(fs, "concept_map_sha256")?)?.as_bytes(),
    };
    let mut bindings = Vec::new();
    for v in req_arr(m, "bindings")? {
        let bm = as_obj(v, "p700_binding")?;
        check_keys(bm, &["line", "cell", "extraction", "read_mode", "require_fact"])?;
        bindings.push(ParsedP700Binding {
            line_code: req_str(bm, "line")?.to_owned(),
            cell: parse_filing_cell(req_obj(bm, "cell")?)?,
            extraction: parse_filing_extraction(req_obj(bm, "extraction")?)?,
            read_mode: parse_read_mode(opt_str(bm, "read_mode")?)?,
            require_fact: opt_str(bm, "require_fact")?.map(|r| store.filing_fact_id(r)).transpose()?,
        });
    }
    let mut blank_zero_rules = Vec::new();
    for v in opt_arr(m, "blank_zero_rules")?.unwrap_or(&[]) {
        let bzm = as_obj(v, "blank_zero_rule")?;
        check_keys(bzm, &["line", "rule", "nil_reason", "ordinal", "available_to_decider", "admission_restrictions"])?;
        blank_zero_rules.push(ParsedBlankZeroRule {
            line_code: req_str(bzm, "line")?.to_owned(),
            rule: ScopeId::parse(req_str(bzm, "rule")?)?,
            nil_reason: ScopeId::parse(req_str(bzm, "nil_reason")?)?,
            admission: build_bound_admission(bzm, seq, cas)?,
        });
    }
    Ok(ParsedP700RuleRecord {
        filing_spec,
        rules_version: ScopeId::parse(req_str(m, "rules_version")?)?,
        construction: ScopeId::parse(req_str(m, "construction")?)?,
        mapping_digest: parse_digest_str(req_str(m, "mapping_digest")?)?,
        scope: parse_decision_scope(req_obj(m, "scope")?, world)?,
        scope_tag: opt_str(m, "scope_tag")?.unwrap_or("default").to_owned(),
        vintage_policy: parse_vintage_policy(req_val(m, "vintage_policy")?, store)?,
        respondent: parse_respondent(req_val(m, "respondent")?)?,
        calendar_year: req_i32(m, "calendar_year")?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        admission: build_bound_admission(m, seq, cas)?,
        bindings,
        blank_zero_rules,
        sender: opt_label(m, "sender_label")?,
    })
}

fn parse_rev_filing_binding(m: &[(String, Value)], store: &AdmittedWitnessStore) -> Result<ParsedFilingBinding, WitnessError> {
    check_keys(m, &["cell", "extraction", "source_sha256s", "read_mode", "require_fact"])?;
    let mut source_sha256s = BTreeSet::new();
    for v in req_arr(m, "source_sha256s")? {
        source_sha256s.insert(SourceSha256::parse_hex(as_str(v, "source_sha256")?)?);
    }
    Ok(ParsedFilingBinding {
        cell: parse_filing_cell(req_obj(m, "cell")?)?,
        extraction: parse_filing_extraction(req_obj(m, "extraction")?)?,
        source_sha256s,
        read_mode: parse_read_mode(opt_str(m, "read_mode")?)?,
        require_fact: opt_str(m, "require_fact")?.map(|r| store.filing_fact_id(r)).transpose()?,
    })
}

fn parse_rev_cos_mapping(
    m: &[(String, Value)], world: &WorldId, seq: u64, cas: Digest, store: &AdmittedWitnessStore,
) -> Result<ParsedRevCosMapping, WitnessError> {
    check_keys(m, &["id", "mapping_digest", "scope", "scope_tag", "vintage_policy", "respondent", "calendar_year", "reporting_utc_offset_seconds", "revenue", "filed_cos", "basis", "ordinal", "available_to_decider", "admission_restrictions", "sender_label"])?;
    let mut basis = Vec::new();
    for v in opt_arr(m, "basis")?.unwrap_or(&[]) {
        let bm = as_obj(v, "rev_cos_basis")?;
        check_keys(bm, &["id", "handoff", "legal_sources", "clauses", "revenue"])?;
        let mut clauses = Vec::new();
        for cv in opt_arr(bm, "clauses")?.unwrap_or(&[]) {
            let cm = as_obj(cv, "clause_binding")?;
            check_keys(cm, &["clause", "fact_ref", "locator", "text_sha256"])?;
            clauses.push(ParsedClauseBinding {
                clause: fpline_core::ClauseId::parse(req_str(cm, "clause")?).map_err(|e| WitnessError::Invalid(e.to_string()))?,
                fact: store.legal_fact_id(req_str(cm, "fact_ref")?)?,
                locator: req_str(cm, "locator")?.to_owned(),
                text_sha256: SourceSha256::parse_hex(req_str(cm, "text_sha256")?)?,
            });
        }
        let legal_sources = opt_arr(bm, "legal_sources")?.unwrap_or(&[])
            .iter().map(|lv| parse_legal_ref(as_obj(lv, "legal_source")?)).collect::<Result<_, _>>()?;
        basis.push(ParsedRevBasisBinding {
            id: ScopeId::parse(req_str(bm, "id")?)?,
            handoff: parse_rate_basis_template(req_obj(bm, "handoff")?, world, seq, store)?,
            legal_sources,
            clauses,
            revenue: opt_obj(bm, "revenue")?.map(|rm| parse_rev_filing_binding(rm, store)).transpose()?,
        });
    }
    Ok(ParsedRevCosMapping {
        id: ScopeId::parse(req_str(m, "id")?)?,
        mapping_digest: parse_digest_str(req_str(m, "mapping_digest")?)?,
        scope: parse_decision_scope(req_obj(m, "scope")?, world)?,
        scope_tag: opt_str(m, "scope_tag")?.unwrap_or("default").to_owned(),
        vintage_policy: parse_vintage_policy(req_val(m, "vintage_policy")?, store)?,
        respondent: parse_respondent(req_val(m, "respondent")?)?,
        calendar_year: req_i32(m, "calendar_year")?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        revenue: parse_rev_filing_binding(req_obj(m, "revenue")?, store)?,
        filed_cos: parse_rev_filing_binding(req_obj(m, "filed_cos")?, store)?,
        basis,
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

fn parse_cos_cohort_spec(
    m: &[(String, Value)], seq: u64, cas: Digest, store: &AdmittedWitnessStore,
) -> Result<ParsedCosCohortSpec, WitnessError> {
    check_keys(m, &["candidate_revision", "cohort_registry_sha256", "rows", "ordinal", "available_to_decider", "admission_restrictions", "sender_label"])?;
    let raw_rows = req_arr(m, "rows")?;
    if raw_rows.is_empty() || raw_rows.len() > 4_096 {
        return Err(WitnessError::Invalid("cos cohort rows must contain 1..=4096 entries".into()));
    }
    let mut rows = Vec::with_capacity(raw_rows.len());
    let mut seen_ids = BTreeSet::new();
    for item in raw_rows {
        let rm = as_obj(item, "cos_cohort_row")?;
        check_keys(rm, &["id", "rules_ref", "source_snapshots"])?;
        let id = ScopeId::parse(req_str(rm, "id")?)?;
        if !seen_ids.insert(id.clone()) {
            return Err(WitnessError::Invalid(format!("duplicate cos cohort row id `{id}`")));
        }
        let rules_ref = req_str(rm, "rules_ref")?.to_owned();
        let _ = store.p700_rules(&rules_ref)?;
        let mut source_snapshots = BTreeSet::new();
        for sv in req_arr(rm, "source_snapshots")? {
            source_snapshots.insert(SourceSha256::parse_hex(as_str(sv, "source_snapshot")?)?);
        }
        if source_snapshots.is_empty() {
            return Err(WitnessError::Invalid("cos cohort row requires non-empty source_snapshots".into()));
        }
        rows.push(ParsedCosCohortRow { id, rules_ref, source_snapshots });
    }
    Ok(ParsedCosCohortSpec {
        candidate_revision: ScopeId::parse(req_str(m, "candidate_revision")?)?,
        cohort_registry_sha256: SourceSha256::parse_hex(req_str(m, "cohort_registry_sha256")?)?,
        rows,
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

fn parse_pct_rate_binding(m: &[(String, Value)]) -> Result<ParsedPctRateBinding, WitnessError> {
    check_keys(m, &["movement", "source", "selection_fingerprint", "schedule", "component", "denominator"])?;
    Ok(ParsedPctRateBinding {
        movement: parse_rate_basis_movement(req_obj(m, "movement")?)?,
        source: parse_legal_ref(req_obj(m, "source")?)?,
        selection_fingerprint: opt_str(m, "selection_fingerprint")?.map(parse_digest_str).transpose()?,
        schedule: ScopeId::parse(req_str(m, "schedule")?)?,
        component: ScopeId::parse(req_str(m, "component")?)?,
        denominator: parse_basis_row(req_obj(m, "denominator")?)?,
    })
}

fn parse_pct_source_mapping(
    m: &[(String, Value)], world: &WorldId, seq: u64, cas: Digest, store: &AdmittedWitnessStore,
) -> Result<ParsedPctSourceMappingSpec, WitnessError> {
    check_keys(m, &["id", "mapping_digest", "scope", "scope_tag", "vintage_policy", "index_year", "reporting_utc_offset_seconds", "movement", "prior_rate", "proposed_rate", "earlier_total", "later_total", "ordinal", "available_to_decider", "admission_restrictions", "sender_label"])?;
    let index_year = req_i32(m, "index_year")?;
    if !(3..=9998).contains(&index_year) {
        return Err(WitnessError::Invalid("pct source mapping index_year out of range 3..=9998".into()));
    }
    Ok(ParsedPctSourceMappingSpec {
        id: ScopeId::parse(req_str(m, "id")?)?,
        mapping_digest: parse_digest_str(req_str(m, "mapping_digest")?)?,
        scope: parse_decision_scope(req_obj(m, "scope")?, world)?,
        scope_tag: opt_str(m, "scope_tag")?.unwrap_or("default").to_owned(),
        vintage_policy: parse_vintage_policy(req_val(m, "vintage_policy")?, store)?,
        index_year,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        movement: parse_rate_basis_movement(req_obj(m, "movement")?)?,
        prior_rate: opt_obj(m, "prior_rate")?.map(parse_pct_rate_binding).transpose()?,
        proposed_rate: opt_obj(m, "proposed_rate")?.map(parse_pct_rate_binding).transpose()?,
        earlier_total: parse_rev_filing_binding(req_obj(m, "earlier_total")?, store)?,
        later_total: parse_rev_filing_binding(req_obj(m, "later_total")?, store)?,
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

fn parse_rational_val(v: &Value, k: &str) -> Result<Rational, WitnessError> {
    match v {
        Value::Number(_) => Ok(Rational::from_integer(parse_int_token::<i128>(v, k)?)),
        Value::String(s) => {
            if let Some((ns, ds)) = s.split_once('/') {
                let n: i128 = ns.trim().parse().map_err(|_| WitnessError::Invalid(format!("{k} invalid rational numerator")))?;
                let d: u128 = ds.trim().parse().map_err(|_| WitnessError::Invalid(format!("{k} invalid rational denominator")))?;
                Rational::new(n, d).map_err(|e| WitnessError::Invalid(format!("{k}: {e}")))
            } else {
                let n: i128 = s.trim().parse().map_err(|_| WitnessError::Invalid(format!("{k} invalid integer")))?;
                Ok(Rational::from_integer(n))
            }
        }
        Value::Object(om) => {
            check_keys(om, &["num", "den"])?;
            let n = req_i128(om, "num")?;
            let d = parse_int_token::<u128>(req_val(om, "den")?, "den")?;
            Rational::new(n, d).map_err(|e| WitnessError::Invalid(format!("{k}: {e}")))
        }
        _ => Err(WitnessError::Invalid(format!("{k} must be integer, 'n/d' string, or {{num, den}}"))),
    }
}

fn validate_ror_term_name(name: &str) -> Result<(), WitnessError> {
    if matches!(
        name,
        "operating_income"
            | "income_tax_allowance"
            | "net_utility_plant"
            | "adit"
            | "working_capital"
            | "regulatory_assets"
            | "regulatory_liabilities"
            | "cwip"
    ) {
        return Ok(());
    }
    if let Some(rest) = name.strip_prefix("worksheet:") {
        let _ = ScopeId::parse(rest)?;
        return Ok(());
    }
    Err(WitnessError::Invalid(format!("unknown ror return term `{name}`")))
}

fn parse_ror_term_weights(m: &[(String, Value)], k: &str) -> Result<Vec<(String, Rational)>, WitnessError> {
    let om = req_obj(m, k)?;
    if om.is_empty() || om.len() > 32 {
        return Err(WitnessError::Invalid(format!("{k} must contain 1..=32 terms")));
    }
    let mut out = Vec::with_capacity(om.len());
    for (term, val) in om {
        validate_ror_term_name(term)?;
        out.push((term.clone(), parse_rational_val(val, term)?));
    }
    Ok(out)
}

fn parse_ror_population_spec(
    m: &[(String, Value)], world: &WorldId, seq: u64, cas: Digest, store: &AdmittedWitnessStore,
) -> Result<ParsedRorPopulationSpec, WitnessError> {
    check_keys(m, &["id", "recipe_digest", "scope", "scope_tag", "vintage_policy", "calendar_year", "reporting_utc_offset_seconds", "cards", "members", "ordinal", "available_to_decider", "admission_restrictions", "sender_label"])?;
    let raw_cards = req_arr(m, "cards")?;
    if !(3..=5).contains(&raw_cards.len()) {
        return Err(WitnessError::Invalid("ror population requires 3..=5 construction cards".into()));
    }
    let mut cards = Vec::with_capacity(raw_cards.len());
    for cv in raw_cards {
        let cm = as_obj(cv, "ror_card")?;
        check_keys(cm, &["construction", "method", "metric", "base_timing", "tax_regime", "noi_definition", "capital_structure_basis", "debt_cost_basis", "effective", "rate_base", "operating_income", "worksheet_501g", "source_sha256", "ordinal", "available_to_decider", "admission_restrictions"])?;
        let construction = req_str(cm, "construction")?.to_owned();
        if !matches!(construction.as_str(), "C1" | "C2" | "C3" | "C4" | "C5") {
            return Err(WitnessError::Invalid(format!("unknown ror construction `{construction}`")));
        }
        let metric = opt_str(cm, "metric")?.unwrap_or("return_on_rate_base").to_owned();
        if !matches!(metric.as_str(), "return_on_rate_base" | "earned_equity_return") {
            return Err(WitnessError::Invalid(format!("unknown ror metric `{metric}`")));
        }
        let base_timing = req_str(cm, "base_timing")?.to_owned();
        if !matches!(base_timing.as_str(), "ending" | "mean_opening_closing") {
            return Err(WitnessError::Invalid(format!("unknown ror base_timing `{base_timing}`")));
        }
        let tax_regime = req_str(cm, "tax_regime")?.to_owned();
        if !matches!(tax_regime.as_str(), "corporate" | "pass_through_no_allowance" | "pass_through_with_addendum") {
            return Err(WitnessError::Invalid(format!("unknown ror tax_regime `{tax_regime}`")));
        }
        cards.push(ParsedRorCard {
            construction,
            method: ScopeId::parse(req_str(cm, "method")?)?,
            metric,
            base_timing,
            tax_regime,
            noi_definition: ScopeId::parse(req_str(cm, "noi_definition")?)?,
            capital_structure_basis: ScopeId::parse(req_str(cm, "capital_structure_basis")?)?,
            debt_cost_basis: ScopeId::parse(req_str(cm, "debt_cost_basis")?)?,
            effective: parse_time_interval(req_obj(cm, "effective")?)?,
            rate_base: parse_ror_term_weights(cm, "rate_base")?,
            operating_income: parse_ror_term_weights(cm, "operating_income")?,
            worksheet_501g: opt_str(cm, "worksheet_501g")?.map(ScopeId::parse).transpose()?,
            source_sha256: SourceSha256::parse_hex(req_str(cm, "source_sha256")?)?,
            admission: build_bound_admission(cm, seq, cas)?,
        });
    }
    let raw_members = req_arr(m, "members")?;
    if raw_members.is_empty() || raw_members.len() > 4_096 {
        return Err(WitnessError::Invalid("ror population requires 1..=4096 members".into()));
    }
    let mut members = Vec::with_capacity(raw_members.len());
    for mv in raw_members {
        let mm = as_obj(mv, "ror_member")?;
        check_keys(mm, &["respondent", "cells"])?;
        let raw_cells = req_arr(mm, "cells")?;
        if raw_cells.is_empty() || raw_cells.len() > 128 {
            return Err(WitnessError::Invalid("ror member requires 1..=128 cells".into()));
        }
        let mut cells = Vec::with_capacity(raw_cells.len());
        for bv in raw_cells {
            let bm = as_obj(bv, "ror_cell_binding")?;
            check_keys(bm, &["id", "term", "position", "part_201_account", "cell", "extraction", "source_sha256s", "concept_receipt", "read_mode", "require_fact"])?;
            let term = req_str(bm, "term")?.to_owned();
            validate_ror_term_name(&term)?;
            let position = req_str(bm, "position")?.to_owned();
            if !matches!(position.as_str(), "annual" | "opening" | "closing") {
                return Err(WitnessError::Invalid(format!("unknown ror cell position `{position}`")));
            }
            let mut source_sha256s = BTreeSet::new();
            for sv in req_arr(bm, "source_sha256s")? {
                source_sha256s.insert(SourceSha256::parse_hex(as_str(sv, "source_sha256")?)?);
            }
            let concept_receipt = opt_obj(bm, "concept_receipt")?.map(|rm| -> Result<ParsedConceptReceipt, WitnessError> {
                check_keys(rm, &["concept_contract", "binding_digest", "independent_check_sha256"])?;
                Ok(ParsedConceptReceipt {
                    concept_contract: parse_digest_str(req_str(rm, "concept_contract")?)?,
                    binding_digest: parse_digest_str(req_str(rm, "binding_digest")?)?,
                    independent_check_sha256: SourceSha256::parse_hex(req_str(rm, "independent_check_sha256")?)?,
                })
            }).transpose()?;
            cells.push(ParsedRorCellBinding {
                id: ScopeId::parse(req_str(bm, "id")?)?,
                term,
                position,
                part_201_account: ScopeId::parse(req_str(bm, "part_201_account")?)?,
                cell: parse_filing_cell(req_obj(bm, "cell")?)?,
                extraction: parse_filing_extraction(req_obj(bm, "extraction")?)?,
                source_sha256s,
                concept_receipt,
                read_mode: parse_read_mode(opt_str(bm, "read_mode")?)?,
                require_fact: opt_str(bm, "require_fact")?.map(|r| store.filing_fact_id(r)).transpose()?,
            });
        }
        members.push(ParsedRorMember {
            respondent: parse_respondent(req_val(mm, "respondent")?)?,
            cells,
        });
    }
    Ok(ParsedRorPopulationSpec {
        id: ScopeId::parse(req_str(m, "id")?)?,
        recipe_digest: parse_digest_str(req_str(m, "recipe_digest")?)?,
        scope: parse_decision_scope(req_obj(m, "scope")?, world)?,
        scope_tag: opt_str(m, "scope_tag")?.unwrap_or("default").to_owned(),
        vintage_policy: parse_vintage_policy(req_val(m, "vintage_policy")?, store)?,
        calendar_year: req_i32(m, "calendar_year")?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        cards,
        members,
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

// ---------- Low-level temporal, label, and JSON field helpers ----------

fn parse_supported_time_unchecked(m: &[(String, Value)]) -> Result<SupportedTime, WitnessError> {
    if let Some(at) = opt_i64(m, "at")? {
        Ok(SupportedTime::at(Instant::from_unix_seconds(at)))
    } else {
        SupportedTime::new(Instant::from_unix_seconds(req_i64(m, "earliest")?), Instant::from_unix_seconds(req_i64(m, "latest")?))
            .map_err(|e| WitnessError::Invalid(format!("{e}")))
    }
}

fn parse_supported_time(m: &[(String, Value)]) -> Result<SupportedTime, WitnessError> {
    check_keys(m, &["at", "earliest", "latest"])?;
    parse_supported_time_unchecked(m)
}

fn parse_availability(m: &[(String, Value)]) -> Result<AvailabilityTime, WitnessError> {
    check_keys(m, &["unknown", "at", "earliest", "latest"])?;
    if opt_bool(m, "unknown")?.unwrap_or(false) {
        if opt_i64(m, "at")?.is_some() || opt_i64(m, "earliest")?.is_some() || opt_i64(m, "latest")?.is_some() {
            return Err(WitnessError::Invalid("unknown availability must not include timestamps".into()));
        }
        Ok(AvailabilityTime::Unknown)
    } else {
        Ok(AvailabilityTime::Supported(parse_supported_time_unchecked(m)?))
    }
}

fn parse_time_interval(m: &[(String, Value)]) -> Result<TimeInterval, WitnessError> {
    check_keys(m, &["start", "end"])?;
    TimeInterval::new(Instant::from_unix_seconds(req_i64(m, "start")?), Instant::from_unix_seconds(req_i64(m, "end")?))
        .map_err(|e| WitnessError::Invalid(format!("{e}")))
}

fn parse_time_evidence(m: &[(String, Value)]) -> Result<TimeEvidence, WitnessError> {
    check_keys(m, &["source", "observed_at", "offset_bound"])?;
    let source = match req_str(m, "source")? {
        "gnss" => TimeSource::Gnss,
        "ntp" => TimeSource::Ntp,
        "device_rtc" => TimeSource::DeviceRtc,
        "filing" => TimeSource::Filing,
        "manual" => TimeSource::Manual,
        other => return Err(WitnessError::Invalid(format!("unknown time source `{other}`"))),
    };
    TimeEvidence::new(source, Instant::from_unix_seconds(req_i64(m, "observed_at")?), opt_u64(m, "offset_bound")?)
        .map_err(|e| WitnessError::Invalid(format!("{e}")))
}

fn parse_label_val(v: &Value) -> Result<Label, WitnessError> {
    let mut items = Vec::new();
    for entry in as_arr(v, "label")? {
        let r = if let Value::String(s) = entry {
            match s.as_str() {
                "internal" => Restriction::Internal,
                "non_public_tf" => Restriction::NonPublicTf,
                "ssi" => Restriction::Ssi,
                other => return Err(WitnessError::Invalid(format!("unknown restriction `{other}`"))),
            }
        } else {
            let rm = as_obj(entry, "restriction")?;
            check_keys(rm, &["type", "id"])?;
            let id = ScopeId::parse(req_str(rm, "id")?)?;
            match req_str(rm, "type")? {
                "shipper_confidential" => Restriction::ShipperConfidential(id),
                "operator_confidential" => Restriction::OperatorConfidential(id),
                "ceii" => Restriction::Ceii(id),
                "restricted" => Restriction::Restricted(id),
                other => return Err(WitnessError::Invalid(format!("unknown scoped restriction `{other}`"))),
            }
        };
        items.push(r);
    }
    Ok(Label::new(items)?)
}

fn opt_label(m: &[(String, Value)], key: &str) -> Result<Label, WitnessError> {
    parse_label_opt(opt_val(m, key))
}

fn opt_rights_manifest(m: &[(String, Value)], key: &str) -> Result<RightsManifest, WitnessError> {
    let mut out = Vec::new();
    for v in opt_arr(m, key)?.unwrap_or(&[]) {
        let rm = as_obj(v, "source_rights")?;
        check_keys(rm, &["source", "terms"])?;
        out.push(SourceRights { source: parse_digest_str(req_str(rm, "source")?)?, terms: parse_digest_str(req_str(rm, "terms")?)? });
    }
    Ok(RightsManifest::new(out)?)
}

fn opt_existence(m: &[(String, Value)], key: &str) -> Result<Existence, WitnessError> {
    match opt_val(m, key) {
        None | Some(Value::Null) => Ok(Existence::ContentOnly),
        Some(Value::String(s)) if s == "content_only" => Ok(Existence::ContentOnly),
        Some(v) => {
            let em = as_obj(v, "existence")?;
            check_keys(em, &["under"])?;
            Ok(Existence::Under(parse_label_val(req_val(em, "under")?)?))
        }
    }
}

fn opt_source_restrictions(m: &[(String, Value)], key: &str) -> Result<SourceRestrictions, WitnessError> {
    match opt_obj(m, key)? {
        None => Ok(SourceRestrictions { label: Label::public(), rights: RightsManifest::default() }),
        Some(sm) => {
            check_keys(sm, &["label", "rights"])?;
            Ok(SourceRestrictions { label: opt_label(sm, "label")?, rights: opt_rights_manifest(sm, "rights")? })
        }
    }
}

fn parse_venue(m: &[(String, Value)]) -> Result<DisclosureVenue, WitnessError> {
    check_keys(m, &["type", "name"])?;
    let name = ScopeId::parse(req_str(m, "name")?)?;
    match req_str(m, "type")? {
        "internal" => Ok(DisclosureVenue::Internal(name)),
        "external" => Ok(DisclosureVenue::External(name)),
        "public" => Ok(DisclosureVenue::Public(name)),
        other => Err(WitnessError::Invalid(format!("unknown disclosure venue `{other}`"))),
    }
}

fn parse_form(s: &str) -> Result<DisclosureForm, WitnessError> {
    match s {
        "typed_value" => Ok(DisclosureForm::TypedValue),
        "free_text" => Ok(DisclosureForm::FreeText),
        "artifact" => Ok(DisclosureForm::Artifact),
        "identifier" => Ok(DisclosureForm::Identifier),
        "job_metadata" => Ok(DisclosureForm::JobMetadata),
        "receipt" => Ok(DisclosureForm::Receipt),
        "log" => Ok(DisclosureForm::Log),
        "world_challenge" => Ok(DisclosureForm::WorldChallenge),
        "public_leaderboard" => Ok(DisclosureForm::PublicLeaderboard),
        "public_replay" => Ok(DisclosureForm::PublicReplay),
        "robot_docs" => Ok(DisclosureForm::RobotDocs),
        "unnamed_publication" => Ok(DisclosureForm::UnnamedPublication),
        other => Err(WitnessError::Invalid(format!("unknown disclosure form `{other}`"))),
    }
}

fn parse_digest_str(s: &str) -> Result<Digest, WitnessError> {
    let d = Digest::parse_hex(s).map_err(|_| WitnessError::Invalid(format!("invalid 64-hex digest `{s}`")))?;
    if d.as_bytes() == &[0; 32] {
        return Err(WitnessError::Invalid("digest must be nonzero".into()));
    }
    Ok(d)
}

fn check_keys(m: &[(String, Value)], allowed: &[&str]) -> Result<(), WitnessError> {
    for (k, _) in m {
        if !allowed.contains(&k.as_str()) {
            return Err(WitnessError::Invalid(format!("unexpected witness field `{k}`")));
        }
    }
    Ok(())
}
fn opt_val<'a>(m: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    m.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}
fn req_val<'a>(m: &'a [(String, Value)], key: &str) -> Result<&'a Value, WitnessError> {
    opt_val(m, key).ok_or_else(|| WitnessError::Invalid(format!("missing required field `{key}`")))
}
fn as_obj<'a>(v: &'a Value, ctx: &str) -> Result<&'a [(String, Value)], WitnessError> {
    match v { Value::Object(m) => Ok(m), _ => Err(WitnessError::Invalid(format!("{ctx} must be a JSON object"))) }
}
fn as_arr<'a>(v: &'a Value, ctx: &str) -> Result<&'a [Value], WitnessError> {
    match v { Value::Array(a) => Ok(a), _ => Err(WitnessError::Invalid(format!("{ctx} must be a JSON array"))) }
}
fn as_str<'a>(v: &'a Value, ctx: &str) -> Result<&'a str, WitnessError> {
    match v { Value::String(s) => Ok(s), _ => Err(WitnessError::Invalid(format!("{ctx} must be a JSON string"))) }
}
fn req_obj<'a>(m: &'a [(String, Value)], k: &str) -> Result<&'a [(String, Value)], WitnessError> { as_obj(req_val(m, k)?, k) }
fn opt_obj<'a>(m: &'a [(String, Value)], k: &str) -> Result<Option<&'a [(String, Value)]>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(v) => as_obj(v, k).map(Some) }
}
fn req_arr<'a>(m: &'a [(String, Value)], k: &str) -> Result<&'a [Value], WitnessError> { as_arr(req_val(m, k)?, k) }
fn opt_arr<'a>(m: &'a [(String, Value)], k: &str) -> Result<Option<&'a [Value]>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(v) => as_arr(v, k).map(Some) }
}
fn req_str<'a>(m: &'a [(String, Value)], k: &str) -> Result<&'a str, WitnessError> { as_str(req_val(m, k)?, k) }
fn opt_str<'a>(m: &'a [(String, Value)], k: &str) -> Result<Option<&'a str>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(v) => as_str(v, k).map(Some) }
}
fn req_bool(m: &[(String, Value)], k: &str) -> Result<bool, WitnessError> {
    match req_val(m, k)? { Value::Bool(b) => Ok(*b), _ => Err(WitnessError::Invalid(format!("{k} must be boolean"))) }
}
fn opt_bool(m: &[(String, Value)], k: &str) -> Result<Option<bool>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(Value::Bool(b)) => Ok(Some(*b)), _ => Err(WitnessError::Invalid(format!("{k} must be boolean"))) }
}
fn parse_int_token<T: std::str::FromStr>(v: &Value, k: &str) -> Result<T, WitnessError> {
    let s = match v { Value::Number(s) | Value::String(s) => s.as_str(), _ => return Err(WitnessError::Invalid(format!("{k} must be an integer"))) };
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || s == "-0" || (digits.len() > 1 && digits.starts_with('0')) {
        return Err(WitnessError::Invalid(format!("{k} must be canonical ASCII integer")));
    }
    s.parse::<T>().map_err(|_| WitnessError::Invalid(format!("{k} integer out of range")))
}
fn req_i64(m: &[(String, Value)], k: &str) -> Result<i64, WitnessError> { parse_int_token(req_val(m, k)?, k) }
fn opt_i64(m: &[(String, Value)], k: &str) -> Result<Option<i64>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(v) => parse_int_token(v, k).map(Some) }
}
fn req_i128(m: &[(String, Value)], k: &str) -> Result<i128, WitnessError> { parse_int_token(req_val(m, k)?, k) }
fn req_i32(m: &[(String, Value)], k: &str) -> Result<i32, WitnessError> { parse_int_token(req_val(m, k)?, k) }
fn opt_i32(m: &[(String, Value)], k: &str) -> Result<Option<i32>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(v) => parse_int_token(v, k).map(Some) }
}
fn req_u32(m: &[(String, Value)], k: &str) -> Result<u32, WitnessError> { parse_int_token(req_val(m, k)?, k) }
fn opt_u32(m: &[(String, Value)], k: &str) -> Result<Option<u32>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(v) => parse_int_token(v, k).map(Some) }
}
fn req_u64(m: &[(String, Value)], k: &str) -> Result<u64, WitnessError> { parse_int_token(req_val(m, k)?, k) }
fn opt_u64(m: &[(String, Value)], k: &str) -> Result<Option<u64>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(v) => parse_int_token(v, k).map(Some) }
}
fn req_u8(m: &[(String, Value)], k: &str) -> Result<u8, WitnessError> { parse_int_token(req_val(m, k)?, k) }
fn opt_u8(m: &[(String, Value)], k: &str) -> Result<Option<u8>, WitnessError> {
    match opt_val(m, k) { None | Some(Value::Null) => Ok(None), Some(v) => parse_int_token(v, k).map(Some) }
}
fn opt_scope_set(m: &[(String, Value)], k: &str) -> Result<BTreeSet<ScopeId>, WitnessError> {
    opt_arr(m, k)?.unwrap_or(&[]).iter().map(|v| Ok(ScopeId::parse(as_str(v, k)?)?)).collect()
}
fn opt_digest_set(m: &[(String, Value)], k: &str) -> Result<BTreeSet<Digest>, WitnessError> {
    opt_arr(m, k)?.unwrap_or(&[]).iter().map(|v| parse_digest_str(as_str(v, k)?)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_core::hash::hash;

    #[test]
    fn witness_codec_decodes_cos_cohort_pct_source_and_ror_population_and_rejects_bad_refs() {
        let world = WorldId::parse("sho.unitwit.1").expect("world");
        let mut store = AdmittedWitnessStore::new(world);
        let d1 = "11".repeat(32);
        let d2 = "22".repeat(32);
        let d3 = "33".repeat(32);

        // Cohort rejecting unknown rules_ref.
        let bad_cohort = format!(r#"{{"candidate_revision":"rev-1","cohort_registry_sha256":"{d1}","rows":[{{"id":"r1","rules_ref":"missing_rules","source_snapshots":["{d2}"]}}],"available_to_decider":{{"at":1700000000}}}}"#);
        let err = store.apply(WitnessEntry { seq: 1, record_kind: "admitted_cos_cohort", subject: "coh1", cas_digest: hash(bad_cohort.as_bytes()), payload_bytes: bad_cohort.as_bytes() }).expect_err("unknown rules_ref must fail");
        assert!(matches!(err, WitnessError::NotFound(_)), "got {err}");

        // Valid admitted_pct_source_mapping decode.
        let pct_json = format!(r#"{{"id":"pct-map-1","mapping_digest":"{d1}","scope":{{"world":"sho.unitwit.1","context":"CELL-SCR","principal":"op","observation_policy":"{d2}"}},"vintage_policy":"as_originally_filed","index_year":2026,"movement":{{"carrier":"C000001","origin":"A","destination":"B","service":"trunk","effective":{{"start":1782864000,"end":1814400000}}}},"earlier_total":{{"cell":{{"respondent":{{"cid":"C000001"}},"form":"form6","period":{{"start":1704067200,"end":1735689600}},"locator":{{"type":"page_line","page":"700","line":"9"}}}},"extraction":{{"parser":"p","parser_version":"1"}},"source_sha256s":["{d2}"]}},"later_total":{{"cell":{{"respondent":{{"cid":"C000001"}},"form":"form6","period":{{"start":1735689600,"end":1767225600}},"locator":{{"type":"page_line","page":"700","line":"9"}}}},"extraction":{{"parser":"p","parser_version":"1"}},"source_sha256s":["{d3}"]}},"available_to_decider":{{"at":1782864000}}}}"#);
        let ap = store.apply(WitnessEntry { seq: 2, record_kind: "admitted_pct_source_mapping", subject: "pct1", cas_digest: hash(pct_json.as_bytes()), payload_bytes: pct_json.as_bytes() }).expect("pct mapping");
        assert_eq!(ap.canonical_id, "pct-map-1");
        assert_eq!(store.pct_source_mapping("pct1").expect("lookup").index_year, 2026);

        // Valid admitted_ror_population decode (3 cards + 1 member).
        let mk_card = |c: &str, extra: &str| format!(r#"{{"construction":"{c}","method":"m-{c}","metric":"return_on_rate_base","base_timing":"ending","tax_regime":"corporate","noi_definition":"noi-v1","capital_structure_basis":"total-cap","debt_cost_basis":"embedded","effective":{{"start":1735689600,"end":1767225600}},"rate_base":{{"net_utility_plant":1,"adit":-1{extra}}},"operating_income":{{"operating_income":1}},"worksheet_501g":"ws-1","source_sha256":"{d1}","available_to_decider":{{"at":1767225600}}}}"#);
        let ror_json = format!(
            r#"{{"id":"ror-pop-1","recipe_digest":"{d1}","scope":{{"world":"sho.unitwit.1","context":"CELL-SCR","principal":"op","observation_policy":"{d2}"}},"vintage_policy":"as_originally_filed","calendar_year":2025,"cards":[{},{},{}],"members":[{{"respondent":{{"cid":"C000001"}},"cells":[{{"id":"noi","term":"operating_income","position":"annual","part_201_account":"400","cell":{{"respondent":{{"cid":"C000001"}},"form":"form2","period":{{"start":1735689600,"end":1767225600}},"locator":{{"type":"page_line","page":"114","line":"26"}}}},"extraction":{{"parser":"p","parser_version":"1"}},"source_sha256s":["{d2}"]}}]}}],"available_to_decider":{{"at":1767225600}}}}"#,
            mk_card("C1", ""),
            mk_card("C2", r#","working_capital":1,"regulatory_assets":1,"regulatory_liabilities":-1"#),
            mk_card("C3", r#","worksheet:adj1":"1/2""#),
        );
        let ar = store.apply(WitnessEntry { seq: 3, record_kind: "admitted_ror_population", subject: "ror1", cas_digest: hash(ror_json.as_bytes()), payload_bytes: ror_json.as_bytes() }).expect("ror population");
        assert_eq!(ar.canonical_id, "ror-pop-1");
        let pop = store.ror_population("ror1").expect("lookup ror");
        assert_eq!(pop.cards.len(), 3);
        assert_eq!(pop.cards[2].rate_base[2].1, Rational::new(1, 2).unwrap());
    }
}
