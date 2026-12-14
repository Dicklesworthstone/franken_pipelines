//! Projection data model, whole-cut anchor pinning, freshness refusals, and canonical digests.

use std::collections::BTreeMap;
use std::fmt;

use fpline_core::OutputClass;
use fpline_core::hash::Hasher;
use fpline_runtime::budget::RuntimeRefusal;

use crate::keys::{KeyError, OrderedDecimalKey, RegisteredScale};

/// Active projection storage engine kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ProjectionBackendKind {
    /// Pinned `fsqlite` SQL + B-tree projection backend (`m0` BuildProfile).
    Fsqlite,
    /// `KILL-FSQL` fallback: deterministic segment snapshots + in-memory B-tree indexes (`m0-kill-fsql`).
    SegmentsOnly,
}

impl ProjectionBackendKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fsqlite => "fsqlite",
            Self::SegmentsOnly => "segments-only",
        }
    }
}

/// Whole-cut anchor pinned by a projection (from BD-026).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectionCut {
    pub anchor_id: String,
    pub anchor_digest: [u8; 32],
    pub context_heads: BTreeMap<String, u64>,
}

impl ProjectionCut {
    #[must_use]
    pub fn genesis() -> Self {
        let mut h = Hasher::new();
        h.update(b"fpline.projection.cut.v1:genesis");
        Self {
            anchor_id: "anc_0000000000000000".to_owned(),
            anchor_digest: *h.finalize().as_bytes(),
            context_heads: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn from_heads(anchor_id: impl Into<String>, context_heads: BTreeMap<String, u64>) -> Self {
        let anchor_id = anchor_id.into();
        let mut h = Hasher::new();
        h.update(b"fpline.projection.cut.v1:");
        h.update(anchor_id.as_bytes());
        for (ctx, seq) in &context_heads {
            h.update(b"|");
            h.update(ctx.as_bytes());
            h.update(b"=");
            h.update(&seq.to_le_bytes());
        }
        Self {
            anchor_id,
            anchor_digest: *h.finalize().as_bytes(),
            context_heads,
        }
    }

    /// Return contexts where `required` is strictly ahead of `self`.
    #[must_use]
    pub fn lagging_contexts_against(&self, required: &Self) -> Vec<(String, u64, u64)> {
        let mut lagging = Vec::new();
        for (ctx, &req_seq) in &required.context_heads {
            let have_seq = self.context_heads.get(ctx).copied().unwrap_or(0);
            if have_seq < req_seq {
                lagging.push((ctx.clone(), have_seq, req_seq));
            }
        }
        lagging
    }
}

/// Form 2 / 2-A / 3-Q / 6 / 6-Q filing fact projected into the indexed read model.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingFactRow {
    pub fact_id: String,
    pub context: String,
    pub seq: u64,
    pub company_id: String,
    pub form_kind: String,
    pub report_year: u32,
    pub schedule: String,
    pub line_code: String,
    pub account: String,
    pub amount_mantissa: i128,
    pub amount_scale: u8,
    pub amount_unit: String,
    pub source_cas_digest: [u8; 32],
    pub effective_utc_ns: i64,
    pub decision_utc_ns: i64,
}

impl FilingFactRow {
    /// Validate exact admission into `registered` scale and return the scaled mantissa and 16-byte key.
    pub fn ordered_amount_key(
        &self,
        registered: &RegisteredScale,
    ) -> Result<(i128, OrderedDecimalKey), KeyError> {
        registered.encode_exact(self.amount_mantissa, self.amount_scale)
    }

    /// Canonical deterministic hash contribution (identical across backends).
    pub(crate) fn hash_into(&self, hasher: &mut Hasher, key: &OrderedDecimalKey) {
        hasher.update(b"fact:");
        hash_str(hasher, &self.fact_id);
        hash_str(hasher, &self.context);
        hasher.update(&self.seq.to_le_bytes());
        hash_str(hasher, &self.company_id);
        hash_str(hasher, &self.form_kind);
        hasher.update(&self.report_year.to_le_bytes());
        hash_str(hasher, &self.schedule);
        hash_str(hasher, &self.line_code);
        hash_str(hasher, &self.account);
        hasher.update(key.as_bytes());
        hasher.update(&self.amount_mantissa.to_le_bytes());
        hasher.update(&[self.amount_scale]);
        hash_str(hasher, &self.amount_unit);
        hasher.update(&self.source_cas_digest);
        hasher.update(&self.effective_utc_ns.to_le_bytes());
        hasher.update(&self.decision_utc_ns.to_le_bytes());
    }
}

/// Tariff or order text row projected for deterministic full-text queries.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TariffTextRow {
    pub tariff_id: String,
    pub context: String,
    pub seq: u64,
    pub pipeline_id: String,
    pub section_id: String,
    pub title: String,
    pub body: String,
    pub effective_utc_ns: i64,
    pub source_cas_digest: [u8; 32],
}

impl TariffTextRow {
    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        hasher.update(b"tariff:");
        hash_str(hasher, &self.tariff_id);
        hash_str(hasher, &self.context);
        hasher.update(&self.seq.to_le_bytes());
        hash_str(hasher, &self.pipeline_id);
        hash_str(hasher, &self.section_id);
        hash_str(hasher, &self.title);
        hash_str(hasher, &self.body);
        hasher.update(&self.effective_utc_ns.to_le_bytes());
        hasher.update(&self.source_cas_digest);
    }
}

/// `CELL-MEAS` vintaged meter-quantity / HV row projected into indexed read model (`BD-110`).
///
/// Ordered by exact 16-byte `OrderedDecimalKey` (`i128`) over `qty_mantissa` at the
/// projection's registered scale; sums run in Rust `i128`, never SQL `SUM`/`AVG`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeasVintageRow {
    pub claim_id: String,
    pub context: String,
    pub seq: u64,
    pub point_id: String,
    pub gas_day: String,
    pub vintage: u32,
    pub superseded_by: Option<u32>,
    pub qty_mantissa: i128,
    pub qty_scale: u8,
    pub qty_unit: String,
    pub qty_basis: String,
    pub source_cas_digest: [u8; 32],
    pub record_digest: [u8; 32],
}

impl MeasVintageRow {
    pub fn ordered_qty_key(
        &self,
        registered: &RegisteredScale,
    ) -> Result<(i128, OrderedDecimalKey), KeyError> {
        registered.encode_exact(self.qty_mantissa, self.qty_scale)
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher, key: &OrderedDecimalKey) {
        hasher.update(b"meas:");
        hash_str(hasher, &self.claim_id);
        hash_str(hasher, &self.context);
        hasher.update(&self.seq.to_le_bytes());
        hash_str(hasher, &self.point_id);
        hash_str(hasher, &self.gas_day);
        hasher.update(&self.vintage.to_le_bytes());
        match self.superseded_by {
            None => {
                hasher.update(&[0]);
            }
            Some(v) => {
                hasher.update(&[1]);
                hasher.update(&v.to_le_bytes());
            }
        }
        hasher.update(key.as_bytes());
        hasher.update(&self.qty_mantissa.to_le_bytes());
        hasher.update(&[self.qty_scale]);
        hash_str(hasher, &self.qty_unit);
        hash_str(hasher, &self.qty_basis);
        hasher.update(&self.source_cas_digest);
        hasher.update(&self.record_digest);
    }
}

/// `CELL-MEAS` period-close claim row (`§39.6`, `BD-110`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeriodCloseRow {
    pub close_id: String,
    pub context: String,
    pub seq: u64,
    pub period: String,
    pub close_policy_id: String,
    pub vintage: u32,
    pub physical_status: String,
    pub evidence_status: String,
    pub title_status: String,
    pub tracker_status: String,
    pub settlement_status: String,
    pub imbalance_mantissa: i128,
    pub imbalance_scale: u8,
    pub imbalance_unit: String,
    pub source_cas_digest: [u8; 32],
}

impl PeriodCloseRow {
    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        hasher.update(b"close:");
        hash_str(hasher, &self.close_id);
        hash_str(hasher, &self.context);
        hasher.update(&self.seq.to_le_bytes());
        hash_str(hasher, &self.period);
        hash_str(hasher, &self.close_policy_id);
        hasher.update(&self.vintage.to_le_bytes());
        hash_str(hasher, &self.physical_status);
        hash_str(hasher, &self.evidence_status);
        hash_str(hasher, &self.title_status);
        hash_str(hasher, &self.tracker_status);
        hash_str(hasher, &self.settlement_status);
        hasher.update(&self.imbalance_mantissa.to_le_bytes());
        hasher.update(&[self.imbalance_scale]);
        hash_str(hasher, &self.imbalance_unit);
        hasher.update(&self.source_cas_digest);
    }
}

/// `CELL-EP` leaderboard / sealed episode bundle-root row (`BD-110`, `D-20`, `INV-SUB-13`).
/// Stores ONLY commitments and sealed root digests — never plant state or sealed seed bytes!
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EpisodeLeaderboardRow {
    pub episode_id: String,
    pub context: String,
    pub seq: u64,
    pub campaign_id: String,
    pub episode_bundle_root: [u8; 32],
    pub campaign_manifest_digest: [u8; 32],
    pub scorer_receipt_id: String,
    pub scorer_receipt_digest: [u8; 32],
    pub seed_commitment: [u8; 32],
    pub score_mantissa: i128,
    pub score_scale: u8,
    pub score_unit: String,
    pub aborted_reason: Option<String>,
}

impl EpisodeLeaderboardRow {
    pub fn ordered_score_key(
        &self,
        registered: &RegisteredScale,
    ) -> Result<(i128, OrderedDecimalKey), KeyError> {
        registered.encode_exact(self.score_mantissa, self.score_scale)
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher, key: &OrderedDecimalKey) {
        hasher.update(b"ep:");
        hash_str(hasher, &self.episode_id);
        hash_str(hasher, &self.context);
        hasher.update(&self.seq.to_le_bytes());
        hash_str(hasher, &self.campaign_id);
        hasher.update(&self.episode_bundle_root);
        hasher.update(&self.campaign_manifest_digest);
        hash_str(hasher, &self.scorer_receipt_id);
        hasher.update(&self.scorer_receipt_digest);
        hasher.update(&self.seed_commitment);
        hasher.update(key.as_bytes());
        hasher.update(&self.score_mantissa.to_le_bytes());
        hasher.update(&[self.score_scale]);
        hash_str(hasher, &self.score_unit);
        match &self.aborted_reason {
            None => {
                hasher.update(&[0]);
            }
            Some(r) => {
                hasher.update(&[1]);
                hash_str(hasher, r);
            }
        }
    }
}

/// One typed domain event inside an authoritative committed batch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProjectionEvent {
    UpsertFilingFact(FilingFactRow),
    UpsertTariffText(TariffTextRow),
    UpsertMeasVintage(MeasVintageRow),
    UpsertPeriodClose(PeriodCloseRow),
    UpsertEpisodeRoot(EpisodeLeaderboardRow),
}

/// Range query over `CELL-MEAS` measurement vintages using exact 16-byte `OrderedDecimalKey`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MeasVintageQuery {
    pub point_id: Option<String>,
    pub gas_day: Option<String>,
    pub vintage: Option<u32>,
    pub include_superseded: bool,
    pub min_qty: Option<(i128, u8)>,
    pub max_qty: Option<(i128, u8)>,
    pub required_cut: Option<ProjectionCut>,
    pub allow_older_cut: bool,
}

/// Range query over `CELL-EP` leaderboard rows ordered strictly by 16-byte `OrderedDecimalKey`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EpisodeLeaderboardQuery {
    pub campaign_id: Option<String>,
    pub min_score: Option<(i128, u8)>,
    pub max_score: Option<(i128, u8)>,
    pub required_cut: Option<ProjectionCut>,
    pub allow_older_cut: bool,
}

/// Authoritative committed log batch fed into a projector (from `fpline-ledger` via Layer H).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectionBatch {
    pub context: String,
    pub seq: u64,
    pub batch_digest: [u8; 32],
    pub events: Vec<ProjectionEvent>,
}

impl ProjectionBatch {
    /// Check the enclosing ledger position before either backend changes its indexes.
    pub(crate) fn validate_positions(&self, previous: u64) -> Result<(), ProjectionError> {
        if previous.checked_add(1) != Some(self.seq) {
            return Err(ProjectionError::CutIntegrityViolation {
                detail: format!("context '{}' expected a successor of seq {previous}, got {}", self.context, self.seq),
            });
        }
        for event in &self.events {
            let (context, seq) = match event {
                ProjectionEvent::UpsertFilingFact(r) => (&r.context, r.seq),
                ProjectionEvent::UpsertTariffText(r) => (&r.context, r.seq),
                ProjectionEvent::UpsertMeasVintage(r) => (&r.context, r.seq),
                ProjectionEvent::UpsertPeriodClose(r) => (&r.context, r.seq),
                ProjectionEvent::UpsertEpisodeRoot(r) => (&r.context, r.seq),
            };
            if context != &self.context || seq != self.seq {
                return Err(ProjectionError::CutIntegrityViolation {
                    detail: format!("row at {context} seq {seq} disagrees with batch {} seq {}", self.context, self.seq),
                });
            }
        }
        Ok(())
    }
}

/// Range query over indexed filing facts using exact 16-byte ordered decimal keys.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FilingQuery {
    pub form_kind: Option<String>,
    pub company_id: Option<String>,
    pub report_year_min: Option<u32>,
    pub report_year_max: Option<u32>,
    /// Inclusive lower bound `(mantissa, scale)`.
    pub min_amount: Option<(i128, u8)>,
    /// Inclusive upper bound `(mantissa, scale)`.
    pub max_amount: Option<(i128, u8)>,
    /// Required whole cut; if ahead of projection and `!allow_older_cut`, refuses 540.
    pub required_cut: Option<ProjectionCut>,
    /// Explicitly allow serving an older ready whole cut instead of refusing 540.
    pub allow_older_cut: bool,
}

/// Projected answer wrapper: every answer explicitly names the whole-cut anchor it was served at (§39.8).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedAnswer<T> {
    pub value: T,
    pub anchor: ProjectionCut,
    pub projection_digest: [u8; 32],
    pub backend: ProjectionBackendKind,
    pub evidence_class: OutputClass,
}

/// Errors and typed operational refusals emitted by `fpline-projection`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProjectionError {
    /// `FPLINE-REF-540` (exit 4): required anchor is ahead of projection high-water marks.
    ProjectionBehind {
        required_anchor: String,
        served_anchor: String,
        lagging_contexts: Vec<(String, u64, u64)>,
        refusal: Box<RuntimeRefusal>,
    },
    /// `FPLINE-REF-541` (exit 4): projection is currently rebuilding after drift or reset.
    ProjectionRebuilding {
        reason: String,
        refusal: Box<RuntimeRefusal>,
    },
    /// Attempted to serve a partial/mixed cut or non-contiguous batch sequence.
    CutIntegrityViolation { detail: String },
    /// Exact scale or checked `i128` arithmetic error.
    Key(KeyError),
    /// Attempted to aggregate filing facts with incompatible physical/monetary units.
    MixedUnits {
        first_unit: String,
        conflicting_unit: String,
    },
    /// Doctor digest mismatch between expected and actual projection state.
    DriftDetected {
        expected: [u8; 32],
        actual: [u8; 32],
    },
    /// Underlying SQL or persistence backend error.
    Backend { detail: String },
}

impl ProjectionError {
    #[must_use]
    pub fn behind(
        required_anchor: &str,
        served_anchor: &str,
        lagging_contexts: Vec<(String, u64, u64)>,
    ) -> Self {
        let (ctx, obs, req) = lagging_contexts
            .first()
            .cloned()
            .unwrap_or_else(|| (served_anchor.to_owned(), 0, 1));
        Self::ProjectionBehind {
            required_anchor: required_anchor.to_owned(),
            served_anchor: served_anchor.to_owned(),
            lagging_contexts,
            refusal: Box::new(RuntimeRefusal::projection_behind(ctx, obs, req)),
        }
    }

    #[must_use]
    pub fn rebuilding(reason: impl Into<String>) -> Self {
        let reason = reason.into();
        Self::ProjectionRebuilding {
            refusal: Box::new(RuntimeRefusal::projection_rebuilding(reason.clone(), 0)),
            reason,
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::ProjectionBehind { .. } | Self::ProjectionRebuilding { .. } => 4,
            Self::Key(_) | Self::MixedUnits { .. } => 3,
            Self::CutIntegrityViolation { .. } | Self::DriftDetected { .. } | Self::Backend { .. } => 5,
        }
    }

    #[must_use]
    pub const fn refusal_code(&self) -> Option<&'static str> {
        match self {
            Self::ProjectionBehind { .. } => Some("FPLINE-REF-540"),
            Self::ProjectionRebuilding { .. } => Some("FPLINE-REF-541"),
            Self::Key(_) | Self::MixedUnits { .. } => Some("FPLINE-REF-101"),
            _ => None,
        }
    }
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProjectionBehind { refusal, .. } | Self::ProjectionRebuilding { refusal, .. } => {
                write!(f, "{refusal}")
            }
            Self::CutIntegrityViolation { detail } => write!(f, "cut integrity violation: {detail}"),
            Self::Key(e) => write!(f, "{e}"),
            Self::MixedUnits {
                first_unit,
                conflicting_unit,
            } => write!(
                f,
                "cannot aggregate filing amounts with mixed units ('{first_unit}' vs '{conflicting_unit}')"
            ),
            Self::DriftDetected { .. } => write!(f, "projection digest drift detected"),
            Self::Backend { detail } => write!(f, "projection backend error: {detail}"),
        }
    }
}

impl std::error::Error for ProjectionError {}

impl From<KeyError> for ProjectionError {
    fn from(value: KeyError) -> Self {
        Self::Key(value)
    }
}

pub(crate) fn hash_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

/// Deterministic canonical BLAKE3 digest over the full projected state (M0 + M1 `CELL-MEAS`/`CELL-EP`).
///
/// When `meas_ordered`, `closes_ordered`, and `episodes_ordered` are all empty, produces the
/// original M0 digest byte for byte. Both `fsqlite` and `segments-only`
/// invoke this exact function so two rebuilds across either backend produce identical digests.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_canonical_digest_full(
    amount_scale: &RegisteredScale,
    cut: &ProjectionCut,
    hwm_digests: &BTreeMap<String, (u64, [u8; 32])>,
    facts_ordered: &[(OrderedDecimalKey, &FilingFactRow)],
    tariffs_ordered: &[&TariffTextRow],
    meas_ordered: &[(OrderedDecimalKey, &MeasVintageRow)],
    closes_ordered: &[&PeriodCloseRow],
    episodes_ordered: &[(OrderedDecimalKey, &EpisodeLeaderboardRow)],
) -> [u8; 32] {
    let mut h = Hasher::new();
    h.update(b"fpline.projection.state.v1");
    hash_str(&mut h, &amount_scale.column);
    h.update(&[amount_scale.scale]);
    hash_str(&mut h, &cut.anchor_id);
    h.update(&cut.anchor_digest);
    h.update(&(hwm_digests.len() as u64).to_le_bytes());
    for (ctx, (seq, digest)) in hwm_digests {
        hash_str(&mut h, ctx);
        h.update(&seq.to_le_bytes());
        h.update(digest);
    }
    h.update(&(facts_ordered.len() as u64).to_le_bytes());
    for (key, row) in facts_ordered {
        row.hash_into(&mut h, key);
    }
    h.update(&(tariffs_ordered.len() as u64).to_le_bytes());
    for row in tariffs_ordered {
        row.hash_into(&mut h);
    }
    if !meas_ordered.is_empty() || !closes_ordered.is_empty() || !episodes_ordered.is_empty() {
        h.update(b"fpline.projection.m1_meas_ep.v1");
        h.update(&(meas_ordered.len() as u64).to_le_bytes());
        for (key, row) in meas_ordered {
            row.hash_into(&mut h, key);
        }
        h.update(&(closes_ordered.len() as u64).to_le_bytes());
        for row in closes_ordered {
            row.hash_into(&mut h);
        }
        h.update(&(episodes_ordered.len() as u64).to_le_bytes());
        for (key, row) in episodes_ordered {
            row.hash_into(&mut h, key);
        }
    }
    *h.finalize().as_bytes()
}

/// Deterministic ASCII case-folded word tokenizer shared by both backends for
/// tariff full-text search parity.
#[must_use]
pub(crate) fn tokenize_text(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            current.push(ch.to_ascii_lowercase());
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens.sort();
    tokens.dedup();
    tokens
}
