//! A declared Page 700 population is evaluated without dropping refused rows.
//! Declaration identity binds the candidate, snapshots, rules and admissions.
//! Its owner must persist it before a production run; this constructor is not
//! proof of preregistration, official source acquisition or qualification.
use crate::{CosError, CostOfServiceView, Page700Rules, ScreenOnly, calculate};
use fpline_claim::{
    ClaimError, FilingAdmission, FilingRespondent, FilingSelection,
    FilingVintagePolicy, Label, Projected, RecordError, Restriction, ScopeId,
    SourceRestrictions, SourceSha256, ViewContext, project_filing_calculation,
};
use fpline_claim::filing_calculation::{Digest, hash};
use std::{collections::{BTreeMap, BTreeSet}, fmt};

pub const MAX_COHORT_ROWS: usize = 4_096;
pub const MAX_COHORT_INPUT_FACTS: usize = 100_000;
const MAX_COHORT_SNAPSHOTS: usize = 65_536;

/// One declared respondent/year and its exact allowed source bytes.
#[derive(Clone)]
pub struct CohortRowDeclaration {
    pub id: ScopeId,
    pub rules: Page700Rules,
    pub source_snapshots: BTreeSet<SourceSha256>,
}
#[derive(Clone)]
pub struct CohortSpec {
    pub candidate_revision: ScopeId,
    pub cohort_registry_sha256: SourceSha256,
    pub rows: Vec<CohortRowDeclaration>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

/// No mutation can add or exclude a filer after results are opened. A changed
/// population must be separately declared and receives a different identity.
#[derive(Clone)]
pub struct CohortDeclaration {
    spec: CohortSpec,
    fingerprint: Digest,
    sender: Label,
}
impl fmt::Debug for CohortDeclaration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CohortDeclaration").finish_non_exhaustive()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CohortError {
    Invalid(&'static str),
    Record(RecordError),
    Calculation(CosError),
    AvailabilityLookahead,
    DuplicateInput(ScopeId),
    UndeclaredInput(ScopeId),
    SnapshotMismatch(ScopeId),
}
impl From<RecordError> for CohortError {
    fn from(error: RecordError) -> Self { Self::Record(error) }
}
impl CohortError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Record(error) => error.refusal_code(),
            Self::Calculation(error) => error.refusal_code(),
            Self::AvailabilityLookahead => Some(208),
            Self::DuplicateInput(_) => Some(207),
            Self::SnapshotMismatch(_) => Some(247),
            Self::Invalid(_) | Self::UndeclaredInput(_) => None,
        }
    }
}
impl fmt::Display for CohortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid COS cohort: {reason}"),
            Self::Record(error) => error.fmt(f),
            Self::Calculation(error) => error.fmt(f),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead"),
            Self::DuplicateInput(row) => write!(f, "207 Conflicted: duplicate cohort row {row}"),
            Self::UndeclaredInput(row) => write!(f, "undeclared COS cohort row {row}"),
            Self::SnapshotMismatch(row) => write!(f, "247 ReparseMismatch: unpinned source in {row}"),
        }
    }
}
impl std::error::Error for CohortError {}

impl CohortDeclaration {
    pub fn from_admitted(mut spec: CohortSpec) -> Result<Self, CohortError> {
        if spec.rows.is_empty() || spec.rows.len() > MAX_COHORT_ROWS {
            return Err(CohortError::Invalid("population must contain 1..=4096 rows"));
        }
        let admission_digest = spec.admission.fingerprint()?;
        spec.rows.sort_by(|a, b| a.id.cmp(&b.id));
        let first = spec.rows[0].rules.spec();
        let at = match &first.vintage_policy {
            FilingVintagePolicy::LatestAsKnownAt(at) => *at,
            _ => first.cut.at(),
        };
        if at > first.cut.at() || spec.admission.sequence > first.cut.sequence()
            || !spec.admission.available_to_decider.available_by(at) {
            return Err(CohortError::AvailabilityLookahead);
        }
        let mut respondents = BTreeSet::new();
        let mut snapshots = 0_usize;
        let mut previous = None;
        for row in &spec.rows {
            let rules = row.rules.spec();
            if previous == Some(&row.id) {
                return Err(CohortError::Invalid("duplicate declared row identity"));
            }
            previous = Some(&row.id);
            if !respondents.insert((rules.respondent.clone(), rules.calendar_year)) {
                return Err(CohortError::Invalid("respondent/year occurs twice in the denominator"));
            }
            if rules.scope != first.scope || rules.cut != first.cut
                || rules.vintage_policy != first.vintage_policy {
                return Err(CohortError::Invalid("cohort rows must share a decision scope, cut and vintage policy"));
            }
            snapshots = snapshots.checked_add(row.source_snapshots.len())
                .ok_or(CohortError::Invalid("snapshot count overflow"))?;
            if row.source_snapshots.is_empty() || snapshots > MAX_COHORT_SNAPSHOTS {
                return Err(CohortError::Invalid("each row needs bounded pinned source snapshots"));
            }
        }
        // INV-RB-09: named analysis is private even when its filings are public.
        let internal = Label::new([Restriction::Internal]).map_err(RecordError::from)?;
        let sender = spec.sender.join(&internal).map_err(RecordError::from)?;
        let mut canonical = b"fpline.cos-cohort-declaration/1\0".to_vec();
        put_text(&mut canonical, spec.candidate_revision.as_str());
        canonical.extend_from_slice(spec.cohort_registry_sha256.as_bytes());
        canonical.extend_from_slice(admission_digest.as_bytes());
        put_bytes(&mut canonical, &sender.canonical_bytes());
        put_count(&mut canonical, spec.rows.len());
        for row in &spec.rows {
            put_text(&mut canonical, row.id.as_str());
            canonical.extend_from_slice(row.rules.fingerprint().as_bytes());
            put_count(&mut canonical, row.source_snapshots.len());
            for source in &row.source_snapshots { canonical.extend_from_slice(source.as_bytes()); }
        }
        Ok(Self { spec, fingerprint: hash(&canonical), sender })
    }

    /// Identity of the supplied declaration, not an authority-log commitment.
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }

    /// Uses every declared row. An omitted input is evaluated with no facts and
    /// remains in the total denominator with its missing-field error.
    pub fn evaluate(
        &self, inputs: &[(ScopeId, Vec<FilingSelection>)], context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CohortReport, CohortError>>, ClaimError> {
        self.project_with(inputs, context, || self.evaluate_authorized(inputs))
    }

    fn project_with<T>(
        &self, inputs: &[(ScopeId, Vec<FilingSelection>)], context: &ViewContext<'_>,
        materialize: impl FnOnce() -> Result<T, CohortError>,
    ) -> Result<Projected<Result<T, CohortError>>, ClaimError> {
        let count = inputs.iter().try_fold(0_usize, |n, (_, rows)| n.checked_add(rows.len()));
        if inputs.len() > MAX_COHORT_ROWS
            || count.is_none_or(|count| count > MAX_COHORT_INPUT_FACTS) {
            return Err(ClaimError::Invalid {
                field: "cos.cohort.inputs".into(), reason: "cohort input limit exceeded".into(),
            });
        }
        let selections: Vec<_> = inputs.iter().flat_map(|(_, rows)| rows.iter()).collect();
        let mut sources: Vec<&SourceRestrictions> = vec![&self.spec.admission.restrictions];
        for row in &self.spec.rows { sources.extend(row.rules.source_restrictions()); }
        project_filing_calculation(&self.spec.rows[0].rules.spec().scope.world,
            &selections, &sources, &self.sender, context, || {
                crate::require_internal(context).map_err(CohortError::Calculation)?;
                materialize()
            })
    }

    fn evaluate_authorized(
        &self, inputs: &[(ScopeId, Vec<FilingSelection>)],
    ) -> Result<CohortReport, CohortError> {
        let declared: BTreeSet<_> = self.spec.rows.iter().map(|row| &row.id).collect();
        let mut supplied = BTreeMap::new();
        for (id, values) in inputs {
            if !declared.contains(id) { return Err(CohortError::UndeclaredInput(id.clone())); }
            if supplied.insert(id, values).is_some() {
                return Err(CohortError::DuplicateInput(id.clone()));
            }
        }
        let mut rows = Vec::with_capacity(self.spec.rows.len());
        let mut retained_inputs = Vec::with_capacity(self.spec.rows.len());
        let mut complete = 0_usize;
        let mut within_one_dollar = 0_usize;
        let mut canonical = b"fpline.cos-cohort-report/1\0".to_vec();
        canonical.extend_from_slice(self.fingerprint.as_bytes());
        put_count(&mut canonical, self.spec.rows.len());
        for declared in &self.spec.rows {
            let mut selections = supplied.get(&declared.id).map_or_else(Vec::new, |values| values.to_vec());
            selections.sort_by_key(FilingSelection::selection_digest);
            if selections.iter().any(|selection|
                !selection.material_source_sha256s().is_subset(&declared.source_snapshots)) {
                return Err(CohortError::SnapshotMismatch(declared.id.clone()));
            }
            put_text(&mut canonical, declared.id.as_str());
            put_count(&mut canonical, selections.len());
            for source in &selections { canonical.extend_from_slice(source.selection_digest().as_bytes()); }
            let outcome = match calculate(&declared.rules, &selections, &self.sender) {
                Ok(result) => {
                    complete += 1;
                    if result.view().residual().minor().unsigned_abs() <= 100 { within_one_dollar += 1; }
                    CohortRowOutcome::Complete(Box::new(result.view().clone()))
                }
                Err(error) => CohortRowOutcome::Incomplete(error),
            };
            rows.push(CohortRowResult {
                id: declared.id.clone(), respondent: declared.rules.spec().respondent.clone(),
                calendar_year: declared.rules.spec().calendar_year,
                selections: selections.clone(), outcome,
            });
            retained_inputs.push((declared.id.clone(), selections));
        }
        let total = rows.len();
        let threshold = if complete == 0 { CohortThreshold::NoCompleteRows }
            else if within_one_dollar * 100 >= complete * 95 { CohortThreshold::MeetsTarget }
            else { CohortThreshold::BelowTarget };
        Ok(CohortReport {
            declaration: self.clone(), inputs: retained_inputs,
            view: CohortReportView {
                declaration_fingerprint: self.fingerprint, fingerprint: hash(&canonical),
                candidate_revision: self.spec.candidate_revision.clone(),
                cohort_registry_sha256: self.spec.cohort_registry_sha256,
                rows, total, complete, incomplete: total - complete,
                within_one_dollar, exceptions: complete - within_one_dollar, threshold,
            },
        })
    }
}

/// Arithmetic diagnostic only. This never passes GATE-TRF-COS or a row oracle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CohortThreshold { NoCompleteRows, BelowTarget, MeetsTarget }
#[derive(Clone, Debug)]
pub enum CohortRowOutcome {
    Complete(Box<CostOfServiceView>),
    /// Includes missing, unusable and ambiguous rows; none are silently dropped.
    Incomplete(CosError),
}
#[derive(Clone, Debug)]
pub struct CohortRowResult {
    pub id: ScopeId,
    pub respondent: FilingRespondent,
    pub calendar_year: i32,
    pub selections: Vec<FilingSelection>,
    pub outcome: CohortRowOutcome,
}
#[derive(Clone, Debug)]
pub struct CohortReportView {
    pub declaration_fingerprint: Digest,
    pub fingerprint: Digest,
    pub candidate_revision: ScopeId,
    pub cohort_registry_sha256: SourceSha256,
    pub rows: Vec<CohortRowResult>,
    pub total: usize,
    pub complete: usize,
    pub incomplete: usize,
    pub within_one_dollar: usize,
    pub exceptions: usize,
    pub threshold: CohortThreshold,
}
impl CohortReportView {
    /// Qualification is deliberately not inferred from the match rate.
    pub const fn status(&self) -> ScreenOnly { ScreenOnly }

    /// Conservative `>= 95%` arithmetic diagnostic over the FULL declared population (`total`),
    /// counting omitted/incomplete rows against the denominator so withholding a complete `>$1`
    /// miss cannot turn `BelowTarget` into `MeetsTarget` (`BD-074`).
    #[must_use]
    pub const fn declared_population_threshold(&self) -> CohortThreshold {
        if self.total == 0 {
            CohortThreshold::NoCompleteRows
        } else if (self.within_one_dollar as u128) * 100 >= (self.total as u128) * 95 {
            CohortThreshold::MeetsTarget
        } else {
            CohortThreshold::BelowTarget
        }
    }

    /// Returns `true` when incomplete/omitted rows are the sole reason `self.threshold` meets
    /// the 95% complete-row diagnostic while the full declared population falls below 95%.
    #[must_use]
    pub fn omission_flips_threshold(&self) -> bool {
        self.incomplete > 0
            && self.threshold == CohortThreshold::MeetsTarget
            && self.declared_population_threshold() == CohortThreshold::BelowTarget
    }

    /// Declared row ids that received zero selections or evaluated `Incomplete`.
    #[must_use]
    pub fn incomplete_row_ids(&self) -> Vec<&ScopeId> {
        self.rows
            .iter()
            .filter(|r| matches!(r.outcome, CohortRowOutcome::Incomplete(_)))
            .map(|r| &r.id)
            .collect()
    }
}

/// Counts and exceptions remain behind every source's current disclosure guard.
#[derive(Clone)]
pub struct CohortReport {
    declaration: CohortDeclaration,
    inputs: Vec<(ScopeId, Vec<FilingSelection>)>,
    view: CohortReportView,
}
impl fmt::Debug for CohortReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CohortReport").finish_non_exhaustive()
    }
}
impl CohortReport {
    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<CohortReportView, CohortError>>, ClaimError> {
        self.declaration.project_with(&self.inputs, context, || Ok(self.view.clone()))
    }
}

fn put_count(out: &mut Vec<u8>, count: usize) {
    out.extend_from_slice(&u64::try_from(count).expect("bounded cohort count").to_le_bytes());
}
fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) { put_count(out, bytes.len()); out.extend_from_slice(bytes); }
fn put_text(out: &mut Vec<u8>, text: &str) { put_bytes(out, text.as_bytes()); }
