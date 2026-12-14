//! Frozen T-1 comparators. Keep the primitive arm evaluator reusable for
//! other horizons, but never infer that an annual value is a Q4 residual.
use super::{
    BaselineArmBundle, ComparatorRecipe, EstimandHorizon, HistoricalObservation,
    RealLaneError, RealLaneQuestion, evaluate_baseline_arms, hash_str,
};
use fpline_core::{Digest, hash::Hasher};
use std::collections::{BTreeMap, BTreeSet};

pub const FY_START: i64 = 1_767_225_600;
pub const Q4_START: i64 = 1_790_812_800;
pub const FY_END: i64 = 1_798_761_600;
pub const VERSION: &str = "fpline.t1-comparators/1";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Support { Annual, JanSep, FourthQuarter }

impl Support {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Annual => "annual",
            Self::JanSep => "jan_sep",
            Self::FourthQuarter => "q4",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Prior {
    pub fact: HistoricalObservation,
    pub respondent: String,
    pub unit: String,
    pub kind: String,
    pub support: Support,
    pub vintage: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub manifest: Digest,
    pub series: Digest,
    pub registry_epoch: u64,
    pub minor_scale: u8,
    pub series_available_at: i64,
    pub ytd_available_at: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ComparatorError {
    SupportMismatch,
    VintageUnspecified,
    Lookahead,
    NowcastRequired,
    Arm(RealLaneError),
}

impl ComparatorError {
    pub fn refusal_code(&self) -> u16 {
        match self {
            Self::SupportMismatch => 103,
            Self::VintageUnspecified => 221,
            Self::Lookahead => 208,
            Self::NowcastRequired => 608,
            Self::Arm(error) => error.refusal_code(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Prepared {
    bundle: BaselineArmBundle,
    digest: Digest,
    card: RealLaneQuestion,
    /// The operands behind each derived residual, in annual then Jan–Sep order.
    by_year: BTreeMap<u16, Vec<HistoricalObservation>>,
}

impl Prepared {
    pub fn bundle(&self) -> &BaselineArmBundle { &self.bundle }
    pub fn digest(&self) -> Digest { self.digest }
    pub fn card(&self) -> &RealLaneQuestion { &self.card }
    pub fn sources(&self) -> &BTreeMap<u16, Vec<HistoricalObservation>> { &self.by_year }
    pub fn target_start(&self) -> i64 {
        if matches!(self.card.horizon, EstimandHorizon::Q4Exact { .. }) { Q4_START } else { FY_START }
    }
}

fn invalid(message: &'static str) -> ComparatorError {
    ComparatorError::Arm(RealLaneError::InvalidInput(message))
}

fn hash_fact(h: &mut Hasher, fact: &HistoricalObservation) {
    h.update(&fact.year.to_le_bytes());
    h.update(&fact.value_minor.to_le_bytes());
    hash_str(h, &fact.fact_id);
    h.update(fact.fact_digest.as_bytes());
    h.update(&fact.published_at_unix_secs.to_le_bytes());
}

fn residual(fy: &HistoricalObservation, ytd: &HistoricalObservation)
    -> Result<HistoricalObservation, ComparatorError> {
    let mut h = Hasher::new();
    h.update(b"fpline.t1.fy-minus-jan-sep.v1\0");
    hash_fact(&mut h, fy);
    hash_fact(&mut h, ytd);
    let digest = h.finalize();
    Ok(HistoricalObservation {
        year: fy.year,
        value_minor: fy.value_minor.checked_sub(ytd.value_minor)
            .ok_or(ComparatorError::Arm(RealLaneError::ArithmeticOverflow))?,
        fact_id: format!("q4_{}", digest.to_hex()),
        fact_digest: digest,
        published_at_unix_secs: fy.published_at_unix_secs.max(ytd.published_at_unix_secs),
    })
}

/// Independently materialize all three arms, including when there is no
/// primary. Input order is immaterial. The seal also covers source dates
/// and operands behind missing or insufficient arms.
pub fn prepare(card: &RealLaneQuestion, recipe: &ComparatorRecipe, cut: Snapshot, history: &[Prior])
    -> Result<Prepared, ComparatorError> {
    use ComparatorError::{Lookahead, NowcastRequired, SupportMismatch, VintageUnspecified};
    if !card.is_t1_nowcast { return Err(NowcastRequired); }
    if card.horizon.target_year() != 2026 || card.cutoff_unix_secs < Q4_START
        || card.cutoff_unix_secs >= crate::m0_register::M0_END_CUTOFF_2027_02_26_UTC {
        return Err(SupportMismatch);
    }
    let annual = matches!(card.horizon, EstimandHorizon::AnnualUnconditioned { .. });
    let required = if annual { "annual" } else { "q4" };
    if recipe.persistence_rule != required || matches!(card.horizon,
        EstimandHorizon::YtdConditioned { ytd_quarter, .. } if ytd_quarter != 3)
        || annual != cut.ytd_available_at.is_none() {
        return Err(SupportMismatch);
    }
    if recipe.climatology_window_years != 5 || recipe.min_clim_history_years != 3
        || cut.manifest.as_bytes() == &[0; 32] || cut.series.as_bytes() == &[0; 32]
        || cut.registry_epoch == 0 || cut.minor_scale > 18 || cut.series_available_at <= 0
        || cut.ytd_available_at.is_some_and(|stamp| stamp <= 0) {
        return Err(invalid("T-1 requires the frozen five-year recipe, manifest, series and registry epoch"));
    }
    if cut.series_available_at > card.cutoff_unix_secs
        || cut.ytd_available_at.is_some_and(|stamp| stamp > card.cutoff_unix_secs) {
        return Err(Lookahead);
    }
    let mut rows = BTreeMap::new();
    let mut ids = BTreeSet::new();
    match &card.horizon {
        EstimandHorizon::Q4Exact { ytd_q3_fact_id: id, .. }
        | EstimandHorizon::YtdConditioned { ytd_fact_id: id, .. } => { ids.insert(id); }
        EstimandHorizon::AnnualUnconditioned { .. } => {}
    }
    for prior in history {
        let obs = &prior.fact;
        if obs.year >= 2026 || obs.published_at_unix_secs > card.cutoff_unix_secs { return Err(Lookahead); }
        if prior.vintage != "as_of_cutoff" { return Err(VintageUnspecified); }
        if obs.year < 2021 || prior.respondent != card.internal_cid || prior.unit != card.unit
            || prior.kind != card.kind.as_str() || (annual && prior.support != Support::Annual) {
            return Err(SupportMismatch);
        }
        if obs.fact_id.trim().is_empty() || obs.fact_digest.as_bytes() == &[0; 32]
            || obs.published_at_unix_secs <= 0 || !ids.insert(&obs.fact_id)
            || rows.insert((obs.year, prior.support), obs).is_some() {
            return Err(invalid("duplicate or incomplete prior fact"));
        }
    }
    let mut h = Hasher::new();
    hash_str(&mut h, VERSION);
    h.update(cut.manifest.as_bytes());
    h.update(cut.series.as_bytes());
    h.update(&cut.registry_epoch.to_le_bytes());
    h.update(&[cut.minor_scale]);
    h.update(&cut.series_available_at.to_le_bytes());
    h.update(&cut.ytd_available_at.unwrap_or(0).to_le_bytes());
    hash_str(&mut h, "as_of_cutoff");
    h.update(&(rows.len() as u64).to_le_bytes());
    for ((_, support), fact) in &rows {
        hash_str(&mut h, support.name());
        hash_fact(&mut h, fact);
    }
    let mut comparable = Vec::new();
    let mut by_year = BTreeMap::new();
    for year in 2021..=2025 {
        let get = |support| rows.get(&(year, support)).copied();
        let (level, sources) = match (annual, get(Support::Annual), get(Support::JanSep), get(Support::FourthQuarter)) {
            (_, None, None, None) => continue,
            (true, Some(v), None, None) | (false, None, None, Some(v)) => (v.clone(), vec![v.clone()]),
            (false, Some(fy), Some(ytd), None) => (residual(fy, ytd)?, vec![fy.clone(), ytd.clone()]),
            _ => return Err(SupportMismatch),
        };
        comparable.push(level);
        by_year.insert(year, sources);
    }
    let bundle = evaluate_baseline_arms(card, recipe, &comparable).map_err(ComparatorError::Arm)?;
    h.update(bundle.bundle_digest.as_bytes());
    Ok(Prepared { bundle, digest: h.finalize(), card: card.clone(), by_year })
}
