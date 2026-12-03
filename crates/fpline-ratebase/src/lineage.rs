//! Independent selected-filing operands and transformation ledger (BD-077).
//!
//! A frozen source plan is constructed without a workpaper. Actual guarded
//! FilingSelections supply every initial/merged amount; the comparator never
//! fills or changes an operand. An absent or mismatched required fact keeps its
//! CID incomplete and prevents a reduced-cohort Kahn calculation.
//!
//! This K-layer calculation does not resolve crosswalk identities. Every filer
//! retains IdentityResolutionRequired, and lineage assurance is always
//! Incomplete. Complete arithmetic and an ExactTie are inspectable diagnostics,
//! not identity admission, official-source authentication or a gate PASS.
use crate::{
    canonical::Encoder,
    kahn::{KahnError, KahnInput, KahnReceipt, MAX_KAHN_ROWS, QuantileConvention},
    workpaper::{WorkbookCell, Workpaper, WorkpaperError, WorkpaperIdentity},
};
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAdmission, FilingDecisionScope, FilingExtraction,
    FilingFactId, FilingKey, FilingSelection, FilingVintagePolicy, Label, Projected, QueryCut,
    RecordError, Restriction, ScopeId, SourceRestrictions, SourceSha256, ViewContext,
    project_filing_calculation,
};
use fpline_core::{CanonicalF64, Digest, hash::hash};
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_units::{BasisRow, Rational, RoundedInteger};
use std::{collections::BTreeMap, fmt};

mod calculation;
mod comparison;
mod encoding;

pub const MAX_LINEAGE_FACTS: usize = 65_536;
pub const MAX_LINEAGE_SOURCES: usize = 16_384;
pub const MAX_OPERAND_TRANSFORMS: usize = 32;
const MAX_TEXT: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LineageError {
    Invalid(&'static str),
    PlanPinMismatch,
    SourceRightsRequired,
    CutMismatch,
    Record(RecordError),
    Workpaper(WorkpaperError),
}
impl LineageError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SourceRightsRequired => Some(344),
            Self::Record(error) => error.refusal_code(),
            Self::Workpaper(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl fmt::Display for LineageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => f.write_str(reason),
            Self::PlanPinMismatch => {
                f.write_str("independent reconstruction plan differs from its pin")
            }
            Self::SourceRightsRequired => {
                f.write_str("lineage source requires its own rights binding")
            }
            Self::CutMismatch => {
                f.write_str("lineage and comparator require the same original cut")
            }
            Self::Record(error) => error.fmt(f),
            Self::Workpaper(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for LineageError {}
impl From<RecordError> for LineageError {
    fn from(value: RecordError) -> Self {
        Self::Record(value)
    }
}
impl From<WorkpaperError> for LineageError {
    fn from(value: WorkpaperError) -> Self {
        Self::Workpaper(value)
    }
}

/// Raw SHA-256 and admitted artifact identities remain different pin types.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SourcePin {
    Raw(SourceSha256),
    Artifact(Digest),
}
impl SourcePin {
    pub fn rights_source(&self) -> Digest {
        match self {
            Self::Raw(value) => Digest::from_bytes(*value.as_bytes()),
            Self::Artifact(value) => *value,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceAuthority {
    pub pin: SourcePin,
    pub uri: String,
    pub locator: String,
    pub admission: FilingAdmission,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Operand {
    BaseCost,
    EndCost,
    BaseBarrelMiles,
    EndBarrelMiles,
}
impl Operand {
    pub const ALL: [Self; 4] = [
        Self::BaseCost,
        Self::EndCost,
        Self::BaseBarrelMiles,
        Self::EndBarrelMiles,
    ];
    fn tag(self) -> u8 {
        match self {
            Self::BaseCost => 0,
            Self::EndCost => 1,
            Self::BaseBarrelMiles => 2,
            Self::EndBarrelMiles => 3,
        }
    }
    fn is_cost(self) -> bool {
        matches!(self, Self::BaseCost | Self::EndCost)
    }
    fn is_base(self) -> bool {
        matches!(self, Self::BaseCost | Self::BaseBarrelMiles)
    }
}

/// Exact registered source-selection key. The source authority names raw filing
/// bytes and an exact URI/locator; neither year alone nor a matching value can
/// substitute another filing, current/prior column, parser or selection policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FactRequirement {
    pub fact_id: FilingFactId,
    pub selection_digest: Digest,
    pub key: FilingKey,
    pub filing_id: ScopeId,
    pub publication_time: AvailabilityTime,
    pub source: ScopeId,
    pub extraction: FilingExtraction,
    pub policy: FilingVintagePolicy,
    pub reporting_scope: ScopeId,
    pub lexical_scale: u8,
    pub source_scale: u8,
    /// Legacy declarations retain their reporting scale. Reported XBRL values
    /// use None here and retain the actual separate accuracy declaration.
    pub reporting_scale: Option<u8>,
}

/// Bounded, source-declared arithmetic operations. They do not infer a legal
/// adjustment or a merger from names. Consolidation retains an additional real
/// filing and its respondent; its identity authority is still unqualified.
#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(clippy::large_enum_variant, reason = "Preserve the public Consolidate variant's by-value FactRequirement")]
pub enum Transform {
    Scale {
        factor: Rational,
        authority: ScopeId,
    },
    Correction {
        delta: Rational,
        authority: ScopeId,
    },
    FinalRoeAdjustment {
        delta: Rational,
        authority: ScopeId,
    },
    Consolidate {
        fact: FactRequirement,
        authority: ScopeId,
    },
}
impl Transform {
    fn authority(&self) -> &ScopeId {
        match self {
            Self::Scale { authority, .. }
            | Self::Correction { authority, .. }
            | Self::FinalRoeAdjustment { authority, .. }
            | Self::Consolidate { authority, .. } => authority,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperandPlan {
    pub initial: FactRequirement,
    pub transforms: Vec<Transform>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlannedDisposition {
    Eligible {
        authority: ScopeId,
        operands: BTreeMap<Operand, OperandPlan>,
    },
    Excluded {
        authority: ScopeId,
        reason: ScopeId,
    },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilerPlan {
    pub cid: String,
    pub disposition: PlannedDisposition,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LineagePpi {
    pub series: ScopeId,
    pub base: Rational,
    pub end: Rational,
    pub authority: ScopeId,
}
#[derive(Clone)]
pub struct LineagePlanSpec {
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub manifest: ScopeId,
    pub base_period: TimeInterval,
    pub end_period: TimeInterval,
    pub barrel_mile_basis: BasisRow,
    pub basis_source: ScopeId,
    pub ppi: LineagePpi,
    pub quantiles: QuantileConvention,
    pub quantile_source: ScopeId,
    pub rows: Vec<FilerPlan>,
    pub sources: BTreeMap<ScopeId, SourceAuthority>,
}
impl fmt::Debug for LineagePlanSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LineagePlanSpec").finish_non_exhaustive()
    }
}
#[derive(Clone)]
pub struct LineagePlan {
    spec: LineagePlanSpec,
    digest: Digest,
}
impl LineagePlan {
    /// Hash a bounded external handoff. This does not freeze an oracle, verify a
    /// signature or prove that the registering owner was independent.
    pub fn content_digest(spec: &LineagePlanSpec) -> Result<Digest, LineageError> {
        encoding::validate(spec)?;
        encoding::plan_digest(spec)
    }
    pub fn from_pinned(mut spec: LineagePlanSpec, pin: Digest) -> Result<Self, LineageError> {
        let digest = Self::content_digest(&spec)?;
        if pin != digest {
            return Err(LineageError::PlanPinMismatch);
        }
        spec.rows.sort_by(|left, right| left.cid.cmp(&right.cid));
        Ok(Self { spec, digest })
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
impl fmt::Debug for LineagePlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LineagePlan").finish_non_exhaustive()
    }
}

/// Immutable input owner. Even unused supplied selections remain material to
/// disclosure and input identity; they cannot be laundered by omitting a row.
#[derive(Clone)]
pub struct Reconstruction {
    plan: LineagePlan,
    selections: BTreeMap<FilingFactId, FilingSelection>,
}
impl Reconstruction {
    pub fn new(
        plan: LineagePlan,
        selections: BTreeMap<FilingFactId, FilingSelection>,
    ) -> Result<Self, LineageError> {
        if selections.len() > MAX_LINEAGE_FACTS {
            return Err(LineageError::Invalid("lineage selection bound"));
        }
        Ok(Self { plan, selections })
    }
    pub const fn plan_digest(&self) -> Digest {
        self.plan.digest
    }
    fn source_restrictions(&self) -> Vec<&SourceRestrictions> {
        self.plan
            .spec
            .sources
            .values()
            .map(|source| &source.admission.restrictions)
            .collect()
    }
    fn selection_refs(&self) -> Vec<&FilingSelection> {
        self.selections.values().collect()
    }
    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<ReconstructionView, LineageError>>, ClaimError> {
        let sender = sender.join(&Label::new([Restriction::Internal])?)?;
        project_filing_calculation(
            &self.plan.spec.scope.world,
            &self.selection_refs(),
            &self.source_restrictions(),
            &sender,
            context,
            || {
                require_internal(context)?;
                calculation::reconstruct(self)
            },
        )
    }
    /// Open comparator cells only after reconstructing the independently pinned
    /// filing inputs. Both sides and all losing/excluded inputs share one guard.
    pub fn compare_workpaper(
        &self,
        workpaper: &Workpaper,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LineageComparisonView, LineageError>>, ClaimError> {
        if workpaper.world() != &self.plan.spec.scope.world {
            return Ok(Projected::NotFound);
        }
        let sender = sender.join(&Label::new([Restriction::Internal])?)?;
        let mut sources = self.source_restrictions();
        sources.extend(workpaper.source_restrictions());
        project_filing_calculation(
            &self.plan.spec.scope.world,
            &self.selection_refs(),
            &sources,
            &sender,
            context,
            || {
                require_internal(context)?;
                if workpaper.cut() != &self.plan.spec.cut {
                    return Err(LineageError::CutMismatch);
                }
                let reconstructed = calculation::reconstruct(self)?;
                let comparator = workpaper.calculate_inside_guard()?;
                comparison::compare(reconstructed, &self.plan, &comparator)
            },
        )
    }
}
impl fmt::Debug for Reconstruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reconstruction").finish_non_exhaustive()
    }
}
fn require_internal(context: &ViewContext<'_>) -> Result<(), LineageError> {
    if !matches!(context.usage.venue, DisclosureVenue::Internal(_)) {
        return Err(LineageError::Invalid(
            "filing lineage requires internal typed disclosure",
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LineageIssue {
    IdentityResolutionRequired,
    MissingAuthority(ScopeId),
    VintageUnspecified(ScopeId),
    AvailabilityLookahead(ScopeId),
    AuthorityPinMismatch(ScopeId),
    MissingFact(FilingFactId),
    FactIdentityMismatch(FilingFactId),
    SelectionMismatch(FilingFactId),
    ScopeMismatch(FilingFactId),
    CutMismatch(FilingFactId),
    HistoricalSelection(FilingFactId),
    WrongPeriod(FilingFactId),
    WrongRespondent(FilingFactId),
    WrongSourceForm(FilingFactId),
    ValueUnavailable(FilingFactId),
    UnknownAccuracy(FilingFactId),
    UnitMismatch(FilingFactId),
    ScaleMismatch(FilingFactId),
    DuplicateFact(FilingFactId),
    MissingOperand(Operand),
    UnsupportedTransform(Operand),
    ArithmeticRange(Operand),
    Kahn(KahnError),
}
impl LineageIssue {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::IdentityResolutionRequired => None,
            Self::VintageUnspecified(_) => Some(221),
            Self::AvailabilityLookahead(_) | Self::HistoricalSelection(_) => Some(208),
            Self::UnitMismatch(_) => Some(180),
            _ => Some(270),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArithmeticStatus {
    Complete,
    Incomplete,
    Failed,
}
/// This slice deliberately has no complete/passed lineage variant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineageStatus {
    Incomplete,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilerDisposition {
    Eligible,
    Excluded,
    Incomplete,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransformKind {
    Scale,
    Correction,
    FinalRoeAdjustment,
    Consolidate,
}

#[derive(Clone)]
pub struct RawFactWitness {
    selection: FilingSelection,
    requirement: FactRequirement,
    source: SourceAuthority,
}
impl RawFactWitness {
    pub fn selection(&self) -> &FilingSelection {
        &self.selection
    }
    /// The independently frozen binding for this observed selection, including
    /// its expected filing key when a same-value substitution was rejected.
    pub fn requirement(&self) -> &FactRequirement {
        &self.requirement
    }
    /// Registered authority for the required source. A mismatched observed
    /// selection retains its actual source SHA through `selection()`.
    pub fn source(&self) -> &SourceAuthority {
        &self.source
    }
}
impl fmt::Debug for RawFactWitness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawFactWitness").finish_non_exhaustive()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransformWitness {
    kind: TransformKind,
    authority: SourceAuthority,
    before: Rational,
    after: Rational,
    added_fact: Option<FilingFactId>,
    parameter: Rational,
}
impl TransformWitness {
    pub const fn kind(&self) -> TransformKind {
        self.kind
    }
    pub fn authority(&self) -> &SourceAuthority {
        &self.authority
    }
    pub const fn before(&self) -> Rational {
        self.before
    }
    pub const fn after(&self) -> Rational {
        self.after
    }
    pub fn added_fact(&self) -> Option<&FilingFactId> {
        self.added_fact.as_ref()
    }
    pub const fn parameter(&self) -> Rational {
        self.parameter
    }
}
#[derive(Clone, Debug)]
pub struct OperandLedger {
    expected: OperandPlan,
    amount: Option<Rational>,
    facts: Vec<RawFactWitness>,
    steps: Vec<TransformWitness>,
    issues: Vec<LineageIssue>,
}
impl OperandLedger {
    /// Frozen initial fact and transforms, retained even if a required fact is
    /// missing. This binding is available only in the authorized output view.
    pub fn expected(&self) -> &OperandPlan {
        &self.expected
    }
    pub const fn amount(&self) -> Option<Rational> {
        self.amount
    }
    pub fn facts(&self) -> &[RawFactWitness] {
        &self.facts
    }
    pub fn steps(&self) -> &[TransformWitness] {
        &self.steps
    }
    pub fn issues(&self) -> &[LineageIssue] {
        &self.issues
    }
}
#[derive(Clone, Debug)]
pub struct FilerLedger {
    cid: String,
    disposition: FilerDisposition,
    operands: BTreeMap<Operand, OperandLedger>,
    issues: Vec<LineageIssue>,
    disposition_authority: Option<SourceAuthority>,
    exclusion_reason: Option<ScopeId>,
}
impl FilerLedger {
    pub fn cid(&self) -> &str {
        &self.cid
    }
    pub const fn disposition(&self) -> FilerDisposition {
        self.disposition
    }
    pub fn operands(&self) -> &BTreeMap<Operand, OperandLedger> {
        &self.operands
    }
    pub fn issues(&self) -> &[LineageIssue] {
        &self.issues
    }
    pub fn disposition_authority(&self) -> Option<&SourceAuthority> {
        self.disposition_authority.as_ref()
    }
    pub fn exclusion_reason(&self) -> Option<&ScopeId> {
        self.exclusion_reason.as_ref()
    }
}
#[derive(Clone)]
pub struct ReconstructionView {
    plan_digest: Digest,
    rows: Vec<FilerLedger>,
    input: Option<KahnInput>,
    kahn: Option<KahnReceipt>,
    arithmetic_status: ArithmeticStatus,
    issues: Vec<LineageIssue>,
    digest: Digest,
}
impl ReconstructionView {
    pub const fn plan_digest(&self) -> Digest {
        self.plan_digest
    }
    pub fn rows(&self) -> &[FilerLedger] {
        &self.rows
    }
    pub fn input(&self) -> Option<&KahnInput> {
        self.input.as_ref()
    }
    pub fn kahn(&self) -> Option<&KahnReceipt> {
        self.kahn.as_ref()
    }
    pub const fn arithmetic_status(&self) -> ArithmeticStatus {
        self.arithmetic_status
    }
    pub const fn lineage_status(&self) -> LineageStatus {
        LineageStatus::Incomplete
    }
    pub fn issues(&self) -> &[LineageIssue] {
        &self.issues
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
impl fmt::Debug for ReconstructionView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReconstructionView").finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowComparisonVerdict {
    ExactTie,
    Failed,
    Incomplete,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RowMismatch {
    MissingCid(String),
    UnexpectedCid(String),
    Disposition(String),
    Operand {
        cid: String,
        operand: Operand,
        observed: Rational,
        expected: Rational,
        residual: Option<Rational>,
    },
    BaseWeight {
        cid: String,
        observed: Rational,
        expected: Rational,
    },
    MissingRetainedCid(String),
    UnexpectedRetainedCid(String),
    Period,
    Basis,
    PpiSeries,
    PpiBase {
        observed: Rational,
        expected: Rational,
    },
    PpiEnd {
        observed: Rational,
        expected: Rational,
    },
    Quantiles,
    Display,
    NumericRange,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperandComparison {
    cell: WorkbookCell,
    observed: Option<Rational>,
    expected: Rational,
    residual: Option<Rational>,
}
impl OperandComparison {
    pub fn cell(&self) -> &WorkbookCell {
        &self.cell
    }
    pub const fn observed(&self) -> Option<Rational> {
        self.observed
    }
    pub const fn expected(&self) -> Rational {
        self.expected
    }
    pub const fn residual(&self) -> Option<Rational> {
        self.residual
    }
    pub fn exact(&self) -> bool {
        self.observed == Some(self.expected)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilerComparison {
    cid: String,
    workbook_cid_cell: Option<WorkbookCell>,
    operands: BTreeMap<Operand, OperandComparison>,
    verdict: RowComparisonVerdict,
}
impl FilerComparison {
    pub fn cid(&self) -> &str {
        &self.cid
    }
    pub fn workbook_cid_cell(&self) -> Option<&WorkbookCell> {
        self.workbook_cid_cell.as_ref()
    }
    pub fn operands(&self) -> &BTreeMap<Operand, OperandComparison> {
        &self.operands
    }
    pub const fn verdict(&self) -> RowComparisonVerdict {
        self.verdict
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DifferentialComparison {
    observed: CanonicalF64,
    expected: CanonicalF64,
    residual: CanonicalF64,
    observed_display: RoundedInteger,
    expected_display: RoundedInteger,
}
impl DifferentialComparison {
    pub const fn observed(&self) -> CanonicalF64 {
        self.observed
    }
    pub const fn expected(&self) -> CanonicalF64 {
        self.expected
    }
    pub const fn residual(&self) -> CanonicalF64 {
        self.residual
    }
    pub const fn observed_display(&self) -> RoundedInteger {
        self.observed_display
    }
    pub const fn expected_display(&self) -> RoundedInteger {
        self.expected_display
    }
}
#[derive(Clone)]
pub struct LineageComparisonView {
    reconstruction: ReconstructionView,
    workpaper: WorkpaperIdentity,
    rows: Vec<FilerComparison>,
    mismatches: Vec<RowMismatch>,
    arithmetic_verdict: RowComparisonVerdict,
    differential: Option<DifferentialComparison>,
    digest: Digest,
}
impl LineageComparisonView {
    pub fn reconstruction(&self) -> &ReconstructionView {
        &self.reconstruction
    }
    pub fn workpaper(&self) -> &WorkpaperIdentity {
        &self.workpaper
    }
    pub fn rows(&self) -> &[FilerComparison] {
        &self.rows
    }
    pub fn mismatches(&self) -> &[RowMismatch] {
        &self.mismatches
    }
    pub const fn arithmetic_verdict(&self) -> RowComparisonVerdict {
        self.arithmetic_verdict
    }
    pub const fn lineage_status(&self) -> LineageStatus {
        LineageStatus::Incomplete
    }
    pub fn differential(&self) -> Option<&DifferentialComparison> {
        self.differential.as_ref()
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
impl fmt::Debug for LineageComparisonView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LineageComparisonView")
            .finish_non_exhaustive()
    }
}

pub fn function_digest() -> Digest {
    let mut out = Encoder::new(b"fpline.ratebase.lineage-function/1\0");
    for source in [
        include_bytes!("lineage.rs").as_slice(),
        include_bytes!("lineage/calculation.rs").as_slice(),
        include_bytes!("lineage/comparison.rs").as_slice(),
        include_bytes!("lineage/encoding.rs").as_slice(),
    ] {
        out.digest(hash(source));
    }
    out.digest(crate::kahn::function_digest());
    out.digest(hash(include_bytes!("canonical.rs")));
    out.finish()
}
