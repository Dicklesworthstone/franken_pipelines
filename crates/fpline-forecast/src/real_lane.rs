//! Real-lane forecast question cards (`BD-093`), frozen baseline comparator arms (`BD-094`),
//! and dual-clock early Q1 / calendar-2027 pre-period filing schedule (`BD-444`, D-26, AM-43).
//!
//! Pure Rust (`#![forbid(unsafe_code)]`, zero external deps per rule L-1) using exact `i128`
//! integer arithmetic with IEEE-style round-half-to-even so bundles rebuild byte-identically
//! across architectures.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_core::hash::Hasher;

/// Minimum distinct oil filers (`BD-093` AC #1).
pub const BD093_MIN_OIL_FILERS: usize = 50;
/// Minimum distinct gas filers (`BD-093` AC #1).
pub const BD093_MIN_GAS_FILERS: usize = 40;
/// UTC Unix seconds for `2027-01-01T00:00:00Z` (`BD-444` calendar-2027 target start cutoff).
pub const CALENDAR_2027_START_UNIX: i64 = 1_798_761_600;
/// Scale denominator for six-decimal FERC oil-index multipliers (`BD-078`).
pub const MULTIPLIER_SCALE: i128 = 1_000_000;

fn hash_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

/// Exact checked `num / den` (`den > 0`) rounding half-to-even, returning `None` on overflow.
#[must_use]
pub fn div_round_half_to_even(num: i128, den: i128) -> Option<i128> {
    if den <= 0 {
        return None;
    }
    let q = num.checked_div(den)?;
    let r = num.checked_rem(den)?;
    if r == 0 {
        return Some(q);
    }
    let abs_r = r.unsigned_abs();
    let u_den = den.unsigned_abs();
    let cmp_half = (abs_r.checked_mul(2)?).cmp(&u_den);
    let round_away = match cmp_half {
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Equal => (q & 1) != 0,
    };
    if round_away {
        if num > 0 { q.checked_add(1) } else { q.checked_sub(1) }
    } else {
        Some(q)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RealLaneSector {
    Oil,
    Gas,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CardKind {
    OilPage700Cos,
    OilPage700Revenue,
    OilPage700BarrelMiles,
    GasPage520Fuel,
    GasPage520FiledLauf,
}

impl CardKind {
    #[must_use]
    pub const fn sector(self) -> RealLaneSector {
        match self {
            Self::OilPage700Cos | Self::OilPage700Revenue | Self::OilPage700BarrelMiles => {
                RealLaneSector::Oil
            }
            Self::GasPage520Fuel | Self::GasPage520FiledLauf => RealLaneSector::Gas,
        }
    }

    #[must_use]
    pub const fn requires_annual_label(self) -> bool {
        matches!(self, Self::OilPage700Cos | Self::OilPage700BarrelMiles)
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OilPage700Cos => "oil.page700.cos",
            Self::OilPage700Revenue => "oil.page700.revenue",
            Self::OilPage700BarrelMiles => "oil.page700.barrel_miles",
            Self::GasPage520Fuel => "gas.page520.fuel",
            Self::GasPage520FiledLauf => "gas.page520.filed_lauf",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EstimandHorizon {
    /// Unconditioned full calendar-year estimand — REFUSED by `RLQ-V-01` if a matching 3-Q/6-Q YTD vintage exists!
    AnnualUnconditioned { year: u16 },
    /// Exact additive Q4 residual bound to a pinned Q3 YTD operand.
    Q4Exact {
        year: u16,
        ytd_q3_fact_id: String,
        ytd_q3_digest: Digest,
    },
    /// YTD-conditioned full-year estimand bound to a pinned 3-Q/6-Q operand (`ytd_quarter` in `1..=3`).
    YtdConditioned {
        year: u16,
        ytd_quarter: u8,
        ytd_fact_id: String,
        ytd_digest: Digest,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RealLaneQuestion {
    pub card_id: String,
    pub card_key: String,
    pub kind: CardKind,
    /// Internal-only legal name; omitted from [`Self::public_render`] (`OPEN-NAMING-PUBLIC`).
    pub internal_respondent_name: String,
    /// Internal-only FERC CID; omitted from [`Self::public_render`] (`OPEN-NAMING-PUBLIC`).
    pub internal_cid: String,
    pub horizon: EstimandHorizon,
    /// `true` when a matching 3-Q or 6-Q YTD vintage exists before cutoff (`RLQ-V-01`).
    pub ytd_vintage_present: bool,
    pub is_annual_labelled: bool,
    /// All T-1 cards are nowcasts (`B7 F67`) and are never counted as pre-period prospective forecasts.
    pub is_t1_nowcast: bool,
    pub unit: String,
    pub anchor_id: String,
    pub cutoff_unix_secs: i64,
    pub resolution_policy: String,
    pub digest: Digest,
}

/// Unnamed public view of a `RealLaneQuestion` (`OPEN-NAMING-PUBLIC` / `INV-RB-09`).
/// Uses only the opaque `rlq_` `card_id` (omitting `card_key`, name, and CID by construction).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicCardSummary {
    pub card_id: String,
    pub kind: CardKind,
    pub is_t1_nowcast: bool,
    pub unit: String,
    pub anchor_id: String,
    pub cutoff_unix_secs: i64,
    pub digest: Digest,
}

impl RealLaneQuestion {
    #[must_use]
    pub fn public_render(&self) -> PublicCardSummary {
        PublicCardSummary {
            card_id: self.card_id.clone(),
            kind: self.kind,
            is_t1_nowcast: self.is_t1_nowcast,
            unit: self.unit.clone(),
            anchor_id: self.anchor_id.clone(),
            cutoff_unix_secs: self.cutoff_unix_secs,
            digest: self.digest,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CohortExclusion {
    pub internal_cid: String,
    pub sector: RealLaneSector,
    pub reason: String,
    pub evidence_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CohortDenominators {
    pub oil_distinct_filers: usize,
    pub gas_distinct_filers: usize,
    pub oil_cards: usize,
    pub gas_cards: usize,
    pub oil_shortfall: usize,
    pub gas_shortfall: usize,
    pub excluded_count: usize,
    pub meets_bd093_minimums: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RealLaneError {
    /// `RLQ-V-01` (`FPLINE-REF-201`): unconditioned annual estimand offered despite existing 3-Q/6-Q YTD vintage.
    UnconditionedWithYtdVintage { card_key: String, year: u16 },
    /// `FPLINE-REF-201`: malformed card, recipe, or schedule input.
    InvalidInput(&'static str),
    /// `FPLINE-REF-108`: duplicate card_key or conflicting rewrite forbidden.
    DuplicateCard { card_key: String },
    /// `FPLINE-REF-208`: historical observation published strictly after frozen cutoff.
    HistoryLookahead { year: u16, published_at: i64, cutoff: i64 },
    /// `FPLINE-REF-180`: exact `i128` arithmetic overflow.
    ArithmeticOverflow,
    /// `FPLINE-REF-617` (`AM-43`): endpoint-only CRPS claim forbidden (use Winkler for intervals).
    ImproperScoringClaim(&'static str),
}

impl RealLaneError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::UnconditionedWithYtdVintage { .. } | Self::InvalidInput(_) => 201,
            Self::DuplicateCard { .. } => 108,
            Self::HistoryLookahead { .. } => 208,
            Self::ArithmeticOverflow => 180,
            Self::ImproperScoringClaim(_) => 617,
        }
    }
}

fn compute_card_digest(c: &RealLaneQuestion) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.rlq.v1\0");
    hash_str(&mut h, &c.card_key);
    hash_str(&mut h, c.kind.as_str());
    hash_str(&mut h, &c.internal_respondent_name);
    hash_str(&mut h, &c.internal_cid);
    match &c.horizon {
        EstimandHorizon::AnnualUnconditioned { year } => {
            h.update(&[1]);
            h.update(&year.to_le_bytes());
        }
        EstimandHorizon::Q4Exact { year, ytd_q3_fact_id, ytd_q3_digest } => {
            h.update(&[2]);
            h.update(&year.to_le_bytes());
            hash_str(&mut h, ytd_q3_fact_id);
            h.update(ytd_q3_digest.as_bytes());
        }
        EstimandHorizon::YtdConditioned { year, ytd_quarter, ytd_fact_id, ytd_digest } => {
            h.update(&[3]);
            h.update(&year.to_le_bytes());
            h.update(&[*ytd_quarter]);
            hash_str(&mut h, ytd_fact_id);
            h.update(ytd_digest.as_bytes());
        }
    }
    h.update(&[
        u8::from(c.ytd_vintage_present),
        u8::from(c.is_annual_labelled),
        u8::from(c.is_t1_nowcast),
    ]);
    hash_str(&mut h, &c.unit);
    hash_str(&mut h, &c.anchor_id);
    h.update(&c.cutoff_unix_secs.to_le_bytes());
    hash_str(&mut h, &c.resolution_policy);
    h.finalize()
}

/// Validate one `RealLaneQuestion` card under `BD-093` (incl. `RLQ-V-01`) and freeze its `rlq_` digest.
pub fn validate_and_freeze_card(mut card: RealLaneQuestion) -> Result<RealLaneQuestion, RealLaneError> {
    if card.card_key.trim().is_empty()
        || card.internal_cid.trim().is_empty()
        || card.unit.trim().is_empty()
        || card.anchor_id.trim().is_empty()
        || card.resolution_policy.trim().is_empty()
        || card.cutoff_unix_secs <= 0
    {
        return Err(RealLaneError::InvalidInput(
            "card_key, internal_cid, unit, anchor_id, resolution_policy, and positive cutoff required",
        ));
    }
    if card.kind.requires_annual_label() && !card.is_annual_labelled {
        return Err(RealLaneError::InvalidInput(
            "Page 700 COS and barrel-miles cards must be explicitly annual-labelled",
        ));
    }
    match &card.horizon {
        EstimandHorizon::AnnualUnconditioned { year } => {
            if *year < 1990 {
                return Err(RealLaneError::InvalidInput("invalid calendar year"));
            }
            if card.ytd_vintage_present {
                return Err(RealLaneError::UnconditionedWithYtdVintage {
                    card_key: card.card_key,
                    year: *year,
                });
            }
        }
        EstimandHorizon::Q4Exact { year, ytd_q3_fact_id, ytd_q3_digest } => {
            if *year < 1990
                || ytd_q3_fact_id.trim().is_empty()
                || ytd_q3_digest.as_bytes() == &[0u8; 32]
            {
                return Err(RealLaneError::InvalidInput(
                    "Q4Exact card requires valid year and pinned non-zero Q3 YTD operand digest",
                ));
            }
        }
        EstimandHorizon::YtdConditioned { year, ytd_quarter, ytd_fact_id, ytd_digest } => {
            if *year < 1990
                || !(1..=3).contains(ytd_quarter)
                || ytd_fact_id.trim().is_empty()
                || ytd_digest.as_bytes() == &[0u8; 32]
            {
                return Err(RealLaneError::InvalidInput(
                    "YtdConditioned card requires ytd_quarter in 1..=3 and pinned non-zero operand digest",
                ));
            }
        }
    }
    card.digest = compute_card_digest(&card);
    card.card_id = format!("rlq_{}", &card.digest.to_hex()[..16]);
    Ok(card)
}

#[derive(Clone, Debug, Default)]
pub struct CohortRegistry {
    cards: BTreeMap<String, RealLaneQuestion>,
    exclusions: Vec<CohortExclusion>,
}

impl CohortRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn admit(&mut self, card: RealLaneQuestion) -> Result<RealLaneQuestion, RealLaneError> {
        let frozen = validate_and_freeze_card(card)?;
        if self.cards.contains_key(&frozen.card_key) {
            return Err(RealLaneError::DuplicateCard { card_key: frozen.card_key });
        }
        self.cards.insert(frozen.card_key.clone(), frozen.clone());
        Ok(frozen)
    }

    pub fn record_exclusion(&mut self, ex: CohortExclusion) -> Result<(), RealLaneError> {
        if ex.internal_cid.trim().is_empty()
            || ex.reason.trim().is_empty()
            || ex.evidence_digest.as_bytes() == &[0u8; 32]
        {
            return Err(RealLaneError::InvalidInput(
                "exclusion requires internal_cid, typed reason, and non-zero evidence_digest",
            ));
        }
        self.exclusions.push(ex);
        Ok(())
    }

    #[must_use]
    pub fn denominators(&self) -> CohortDenominators {
        let mut oil_cids = BTreeSet::new();
        let mut gas_cids = BTreeSet::new();
        let mut oil_cards = 0usize;
        let mut gas_cards = 0usize;
        for c in self.cards.values() {
            match c.kind.sector() {
                RealLaneSector::Oil => {
                    oil_cids.insert(c.internal_cid.as_str());
                    oil_cards += 1;
                }
                RealLaneSector::Gas => {
                    gas_cids.insert(c.internal_cid.as_str());
                    gas_cards += 1;
                }
            }
        }
        let oil_distinct_filers = oil_cids.len();
        let gas_distinct_filers = gas_cids.len();
        CohortDenominators {
            oil_distinct_filers,
            gas_distinct_filers,
            oil_cards,
            gas_cards,
            oil_shortfall: BD093_MIN_OIL_FILERS.saturating_sub(oil_distinct_filers),
            gas_shortfall: BD093_MIN_GAS_FILERS.saturating_sub(gas_distinct_filers),
            excluded_count: self.exclusions.len(),
            meets_bd093_minimums: oil_distinct_filers >= BD093_MIN_OIL_FILERS
                && gas_distinct_filers >= BD093_MIN_GAS_FILERS,
        }
    }

    #[must_use]
    pub fn public_summaries(&self) -> Vec<PublicCardSummary> {
        self.cards.values().map(RealLaneQuestion::public_render).collect()
    }
}

/// `BD-094` baseline arm family.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BaselineArmKind {
    PersistenceTimesIndex,
    NPersist,
    NClim,
}

impl BaselineArmKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PersistenceTimesIndex => "persistence_x_index",
            Self::NPersist => "N-PERSIST",
            Self::NClim => "N-CLIM",
        }
    }
}

/// Frozen per-card comparator recipe (`BD-094` AC #2), digested before outcome access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComparatorRecipe {
    pub recipe_id: String,
    pub index_ref: String,
    /// Six-decimal oil/cost index multiplier (`1_014_290` = `1.014290`, from `BD-078`).
    pub index_multiplier_millionths: u64,
    pub persistence_rule: String,
    pub climatology_window_years: usize,
    pub min_clim_history_years: usize,
    pub anchor_id: String,
    pub cutoff_unix_secs: i64,
}

impl ComparatorRecipe {
    #[must_use]
    pub fn digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.baseline_recipe.v1\0");
        hash_str(&mut h, &self.recipe_id);
        hash_str(&mut h, &self.index_ref);
        h.update(&self.index_multiplier_millionths.to_le_bytes());
        hash_str(&mut h, &self.persistence_rule);
        h.update(&(self.climatology_window_years as u64).to_le_bytes());
        h.update(&(self.min_clim_history_years as u64).to_le_bytes());
        hash_str(&mut h, &self.anchor_id);
        h.update(&self.cutoff_unix_secs.to_le_bytes());
        h.finalize()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoricalObservation {
    pub year: u16,
    pub value_minor: i128,
    pub fact_id: String,
    pub fact_digest: Digest,
    pub published_at_unix_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArmOutcome {
    Forecast {
        value_minor: i128,
        source_years: Vec<u16>,
        source_digests: Vec<Digest>,
    },
    InsufficientHistory {
        observed_periods: usize,
        required_periods: usize,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BaselineArmBundle {
    pub bundle_id: String,
    pub card_id: String,
    pub card_digest: Digest,
    pub recipe_digest: Digest,
    pub anchor_id: String,
    pub cutoff_unix_secs: i64,
    pub arms: BTreeMap<BaselineArmKind, ArmOutcome>,
    pub bundle_digest: Digest,
}

/// Deterministically evaluate all three `BD-094` baseline arms (`persistence × index`, `N-PERSIST`,
/// `N-CLIM`) with lookahead enforcement (`FPLINE-REF-208`) and typed `InsufficientHistory`.
pub fn evaluate_baseline_arms(
    card: &RealLaneQuestion,
    recipe: &ComparatorRecipe,
    history: &[HistoricalObservation],
) -> Result<BaselineArmBundle, RealLaneError> {
    if card.card_id.trim().is_empty() || card.digest.as_bytes() == &[0u8; 32] {
        return Err(RealLaneError::InvalidInput(
            "card must be validated and frozen before evaluating baseline arms",
        ));
    }
    if recipe.recipe_id.trim().is_empty()
        || recipe.index_ref.trim().is_empty()
        || recipe.persistence_rule.trim().is_empty()
        || recipe.index_multiplier_millionths == 0
        || recipe.climatology_window_years == 0
        || recipe.min_clim_history_years == 0
        || recipe.min_clim_history_years > recipe.climatology_window_years
        || recipe.anchor_id != card.anchor_id
        || recipe.cutoff_unix_secs != card.cutoff_unix_secs
    {
        return Err(RealLaneError::InvalidInput(
            "invalid comparator recipe or anchor/cutoff mismatch with card",
        ));
    }
    let mut ordered: BTreeMap<u16, &HistoricalObservation> = BTreeMap::new();
    for obs in history {
        if obs.fact_id.trim().is_empty() || obs.fact_digest.as_bytes() == &[0u8; 32] {
            return Err(RealLaneError::InvalidInput(
                "history observation requires fact_id and non-zero fact_digest",
            ));
        }
        if obs.published_at_unix_secs > recipe.cutoff_unix_secs {
            return Err(RealLaneError::HistoryLookahead {
                year: obs.year,
                published_at: obs.published_at_unix_secs,
                cutoff: recipe.cutoff_unix_secs,
            });
        }
        if ordered.insert(obs.year, obs).is_some() {
            return Err(RealLaneError::InvalidInput("duplicate historical year observation"));
        }
    }
    let sorted: Vec<&HistoricalObservation> = ordered.into_values().collect();
    let mut arms = BTreeMap::new();

    if let Some(last) = sorted.last() {
        arms.insert(
            BaselineArmKind::NPersist,
            ArmOutcome::Forecast {
                value_minor: last.value_minor,
                source_years: vec![last.year],
                source_digests: vec![last.fact_digest],
            },
        );
        let scaled = last
            .value_minor
            .checked_mul(i128::from(recipe.index_multiplier_millionths))
            .ok_or(RealLaneError::ArithmeticOverflow)?;
        let indexed = div_round_half_to_even(scaled, MULTIPLIER_SCALE)
            .ok_or(RealLaneError::ArithmeticOverflow)?;
        arms.insert(
            BaselineArmKind::PersistenceTimesIndex,
            ArmOutcome::Forecast {
                value_minor: indexed,
                source_years: vec![last.year],
                source_digests: vec![last.fact_digest],
            },
        );
    } else {
        let insuff = ArmOutcome::InsufficientHistory { observed_periods: 0, required_periods: 1 };
        arms.insert(BaselineArmKind::NPersist, insuff.clone());
        arms.insert(BaselineArmKind::PersistenceTimesIndex, insuff);
    }

    let window_start = sorted.len().saturating_sub(recipe.climatology_window_years);
    let window = &sorted[window_start..];
    if window.len() < recipe.min_clim_history_years {
        arms.insert(
            BaselineArmKind::NClim,
            ArmOutcome::InsufficientHistory {
                observed_periods: window.len(),
                required_periods: recipe.min_clim_history_years,
            },
        );
    } else {
        let mut sum: i128 = 0;
        let mut years = Vec::with_capacity(window.len());
        let mut digests = Vec::with_capacity(window.len());
        for obs in window {
            sum = sum.checked_add(obs.value_minor).ok_or(RealLaneError::ArithmeticOverflow)?;
            years.push(obs.year);
            digests.push(obs.fact_digest);
        }
        let mean = div_round_half_to_even(sum, window.len() as i128)
            .ok_or(RealLaneError::ArithmeticOverflow)?;
        arms.insert(
            BaselineArmKind::NClim,
            ArmOutcome::Forecast { value_minor: mean, source_years: years, source_digests: digests },
        );
    }

    let recipe_digest = recipe.digest();
    let mut h = Hasher::new();
    h.update(b"fpline.baseline_bundle.v1\0");
    hash_str(&mut h, &card.card_id);
    h.update(card.digest.as_bytes());
    h.update(recipe_digest.as_bytes());
    hash_str(&mut h, &recipe.anchor_id);
    h.update(&recipe.cutoff_unix_secs.to_le_bytes());
    for (kind, out) in &arms {
        hash_str(&mut h, kind.as_str());
        match out {
            ArmOutcome::Forecast { value_minor, source_years, source_digests } => {
                h.update(&[1]);
                h.update(&value_minor.to_le_bytes());
                h.update(&(source_years.len() as u64).to_le_bytes());
                for y in source_years {
                    h.update(&y.to_le_bytes());
                }
                for d in source_digests {
                    h.update(d.as_bytes());
                }
            }
            ArmOutcome::InsufficientHistory { observed_periods, required_periods } => {
                h.update(&[0]);
                h.update(&(*observed_periods as u64).to_le_bytes());
                h.update(&(*required_periods as u64).to_le_bytes());
            }
        }
    }
    let bundle_digest = h.finalize();
    Ok(BaselineArmBundle {
        bundle_id: format!("arm_{}", &bundle_digest.to_hex()[..16]),
        card_id: card.card_id.clone(),
        card_digest: card.digest,
        recipe_digest,
        anchor_id: recipe.anchor_id.clone(),
        cutoff_unix_secs: recipe.cutoff_unix_secs,
        arms,
        bundle_digest,
    })
}

/// `BD-444` early Q1 / calendar-2027 schedule family.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ForecastFamily {
    EarlyQ1,
    Calendar2027,
    T1Nowcast,
}

/// Representation-specific scoring claim (`AM-43`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScoringClaimKind {
    CentralIntervalWinkler,
    FullLawCrps,
    BinaryBrierLog,
    /// Forbidden under `AM-43`: finite interval endpoints cannot claim full-law CRPS (`FPLINE-REF-617`).
    EndpointOnlyCrps,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrePeriodDisposition {
    CountedCandidate,
    NowcastUnscored,
    MissedDeadline,
    ExcludedSynthetic,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledFilingForecast {
    pub schedule_key: String,
    pub family: ForecastFamily,
    pub card_id: String,
    pub target_start_unix_secs: i64,
    pub earliest_public_disclosure_unix_secs: i64,
    pub scoring_claim: ScoringClaimKind,
    pub receipt_unix_secs: Option<i64>,
    pub is_synthetic_receipt: bool,
    pub commitment_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduleVerdict {
    pub entry_id: String,
    pub schedule_key: String,
    pub family: ForecastFamily,
    pub disposition: PrePeriodDisposition,
    pub refusal_code: Option<u16>,
    pub counted_eligible: bool,
    pub digest: Digest,
}

/// Evaluate one `BD-444` dual-clock pre-period forecast registration under `D-26` and `AM-43`.
pub fn classify_pre_period_forecast(
    entry: &ScheduledFilingForecast,
) -> Result<ScheduleVerdict, RealLaneError> {
    if entry.schedule_key.trim().is_empty()
        || entry.card_id.trim().is_empty()
        || entry.target_start_unix_secs <= 0
        || entry.earliest_public_disclosure_unix_secs <= entry.target_start_unix_secs
        || entry.commitment_digest.as_bytes() == &[0u8; 32]
    {
        return Err(RealLaneError::InvalidInput(
            "schedule requires key, card_id, positive target_start < first_disclosure, and non-zero commitment",
        ));
    }
    if entry.scoring_claim == ScoringClaimKind::EndpointOnlyCrps {
        return Err(RealLaneError::ImproperScoringClaim(
            "AM-43 forbids claiming CRPS on endpoint-only intervals; use CentralIntervalWinkler",
        ));
    }
    if let Some(ts) = entry.receipt_unix_secs
        && ts <= 0
    {
        return Err(RealLaneError::InvalidInput("receipt_unix_secs must be positive"));
    }
    let (disposition, refusal_code) = if entry.is_synthetic_receipt {
        (PrePeriodDisposition::ExcludedSynthetic, None)
    } else if let Some(rcpt_ts) = entry.receipt_unix_secs {
        if rcpt_ts >= entry.earliest_public_disclosure_unix_secs {
            (PrePeriodDisposition::MissedDeadline, Some(608))
        } else if entry.family == ForecastFamily::T1Nowcast || rcpt_ts >= entry.target_start_unix_secs {
            (PrePeriodDisposition::NowcastUnscored, None)
        } else {
            (PrePeriodDisposition::CountedCandidate, None)
        }
    } else {
        (PrePeriodDisposition::MissedDeadline, Some(608))
    };

    let mut h = Hasher::new();
    h.update(b"fpline.bd444_schedule.v2\0");
    hash_str(&mut h, &entry.schedule_key);
    h.update(&[match entry.family {
        ForecastFamily::EarlyQ1 => 1,
        ForecastFamily::Calendar2027 => 2,
        ForecastFamily::T1Nowcast => 3,
    }]);
    h.update(&[match entry.scoring_claim {
        ScoringClaimKind::CentralIntervalWinkler => 1,
        ScoringClaimKind::FullLawCrps => 2,
        ScoringClaimKind::BinaryBrierLog => 3,
        ScoringClaimKind::EndpointOnlyCrps => 4,
    }]);
    hash_str(&mut h, &entry.card_id);
    h.update(&entry.target_start_unix_secs.to_le_bytes());
    h.update(&entry.earliest_public_disclosure_unix_secs.to_le_bytes());
    h.update(&entry.receipt_unix_secs.unwrap_or(-1).to_le_bytes());
    h.update(&[u8::from(entry.is_synthetic_receipt)]);
    h.update(entry.commitment_digest.as_bytes());
    let digest = h.finalize();
    Ok(ScheduleVerdict {
        entry_id: format!("fsc_{}", &digest.to_hex()[..16]),
        schedule_key: entry.schedule_key.clone(),
        family: entry.family,
        disposition,
        refusal_code,
        counted_eligible: disposition == PrePeriodDisposition::CountedCandidate,
        digest,
    })
}
