//! Real-lane forecast question cards (`BD-093`), frozen baseline comparator arms (`BD-094`),
//! and dual-clock early Q1 / calendar-2027 pre-period filing schedule (`BD-444`, D-26, AM-43).
//!
//! Pure Rust (`#![forbid(unsafe_code)]`, zero external deps per rule L-1) using exact `i128`
//! integer arithmetic with IEEE-style round-half-to-even so bundles rebuild byte-identically
//! across architectures.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_core::hash::{Hasher, keyed_hash};

pub mod comparators;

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
    pub const fn quantity(self) -> &'static str {
        match self {
            Self::OilPage700Cos => "page700_cos",
            Self::OilPage700Revenue => "page700_revenue",
            Self::OilPage700BarrelMiles => "page700_barrel_miles",
            Self::GasPage520Fuel => "page520_fuel",
            Self::GasPage520FiledLauf => "page520_filed_lauf",
        }
    }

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
    /// `ytd_value_minor` carries the frozen YTD sum `Y` so `BD-094` computes `Y + R` and `Y + round(I * R)`
    /// without ever applying the index multiplier to already-filed `Y`.
    YtdConditioned {
        year: u16,
        ytd_quarter: u8,
        ytd_value_minor: i128,
        ytd_fact_id: String,
        ytd_digest: Digest,
    },
}

impl EstimandHorizon {
    #[must_use]
    pub const fn target_year(&self) -> u16 {
        match *self {
            Self::AnnualUnconditioned { year }
            | Self::Q4Exact { year, .. }
            | Self::YtdConditioned { year, .. } => year,
        }
    }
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
/// Uses only the opaque `rlq_` `card_id` and omits `card_key`, name, CID, and raw unblinded card
/// digest (to prevent offline dictionary reversal against the small public FERC CID roster).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicCardSummary {
    pub card_id: String,
    pub kind: CardKind,
    pub is_t1_nowcast: bool,
    pub unit: String,
    pub anchor_id: String,
    pub cutoff_unix_secs: i64,
    pub public_digest: Digest,
}

impl RealLaneQuestion {
    /// Render an unnamed public summary using a 256-bit caller-supplied blinding key so the
    /// emitted `rlq_` `card_id` exposes zero unblinded digest bits (`OPEN-NAMING-PUBLIC`).
    pub fn public_render(&self, blinding_key: &[u8; 32]) -> Result<PublicCardSummary, RealLaneError> {
        if blinding_key.iter().all(|&b| b == blinding_key[0]) {
            return Err(RealLaneError::InvalidInput(
                "public_render blinding_key must have non-constant 256-bit entropy",
            ));
        }
        let revalidated = validate_and_freeze_card(self.clone())?;
        if self.digest.as_bytes() == &[0u8; 32]
            || self.digest != revalidated.digest
            || self.card_id != revalidated.card_id
        {
            return Err(RealLaneError::InvalidInput(
                "card must be frozen with an unmodified canonical digest before public_render",
            ));
        }
        let mut msg = Vec::with_capacity(24 + 32);
        msg.extend_from_slice(b"fpline.rlq.public_id.v1\0");
        msg.extend_from_slice(self.digest.as_bytes());
        let blinded_id = format!("rlq_{}", &keyed_hash(blinding_key, &msg).to_hex()[..16]);
        let mut h = Hasher::new();
        h.update(b"fpline.rlq.public.v2\0");
        hash_str(&mut h, &blinded_id);
        hash_str(&mut h, self.kind.as_str());
        h.update(&[u8::from(self.is_t1_nowcast)]);
        hash_str(&mut h, &self.unit);
        hash_str(&mut h, &self.anchor_id);
        h.update(&self.cutoff_unix_secs.to_le_bytes());
        Ok(PublicCardSummary {
            card_id: blinded_id,
            kind: self.kind,
            is_t1_nowcast: self.is_t1_nowcast,
            unit: self.unit.clone(),
            anchor_id: self.anchor_id.clone(),
            cutoff_unix_secs: self.cutoff_unix_secs,
            public_digest: h.finalize(),
        })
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
    /// `FPLINE-REF-505` (`Indeterminate`): exact `i128` arithmetic overflow.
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
            Self::ArithmeticOverflow => 505,
            Self::ImproperScoringClaim(_) => 617,
        }
    }
}

fn compute_card_digest(c: &RealLaneQuestion) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.rlq.v2\0");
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
        EstimandHorizon::YtdConditioned {
            year,
            ytd_quarter,
            ytd_value_minor,
            ytd_fact_id,
            ytd_digest,
        } => {
            h.update(&[3]);
            h.update(&year.to_le_bytes());
            h.update(&[*ytd_quarter]);
            h.update(&ytd_value_minor.to_le_bytes());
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

/// Validate one `RealLaneQuestion` card under `BD-093` (incl. `RLQ-V-01` & `RLQ-V-07`) and freeze its `rlq_` digest.
pub fn validate_and_freeze_card(mut card: RealLaneQuestion) -> Result<RealLaneQuestion, RealLaneError> {
    if card.card_key.trim().is_empty()
        || card.internal_respondent_name.trim().is_empty()
        || card.internal_cid.trim().is_empty()
        || card.internal_cid != card.internal_cid.trim()
        || card.unit.trim().is_empty()
        || card.anchor_id != card.anchor_id.trim()
        || !card.anchor_id.strip_prefix("anc_").is_some_and(|s| !s.trim().is_empty())
        || card.resolution_policy.trim().is_empty()
        || card.cutoff_unix_secs <= 0
    {
        return Err(RealLaneError::InvalidInput(
            "card requires non-empty key, respondent name, trimmed internal_cid, unit, anc_ anchor_id, resolution_policy, and positive cutoff",
        ));
    }
    if card.kind.requires_annual_label() && !card.is_annual_labelled {
        return Err(RealLaneError::InvalidInput(
            "Page 700 COS and barrel-miles cards must be explicitly annual-labelled",
        ));
    }
    if card.kind.requires_annual_label()
        && !matches!(card.horizon, EstimandHorizon::AnnualUnconditioned { .. })
    {
        return Err(RealLaneError::InvalidInput(
            "RLQ-V-07: Page 700 COS and barrel-miles are annual-only and forbid quarterly/YTD horizons",
        ));
    }
    match &card.horizon {
        EstimandHorizon::AnnualUnconditioned { year } => {
            if !(1990..=9999).contains(year) {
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
            if !card.ytd_vintage_present
                || !(1990..=9999).contains(year)
                || ytd_q3_fact_id.trim().is_empty()
                || ytd_q3_digest.as_bytes() == &[0u8; 32]
            {
                return Err(RealLaneError::InvalidInput(
                    "Q4Exact card requires ytd_vintage_present=true, valid year, and pinned non-zero Q3 YTD operand digest",
                ));
            }
        }
        EstimandHorizon::YtdConditioned {
            year,
            ytd_quarter,
            ytd_fact_id,
            ytd_digest,
            ..
        } => {
            if !card.ytd_vintage_present
                || !(1990..=9999).contains(year)
                || !(1..=3).contains(ytd_quarter)
                || ytd_fact_id.trim().is_empty()
                || ytd_digest.as_bytes() == &[0u8; 32]
            {
                return Err(RealLaneError::InvalidInput(
                    "YtdConditioned card requires ytd_vintage_present=true, ytd_quarter in 1..=3, and pinned non-zero operand digest",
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
    unique_slots: BTreeSet<(String, CardKind, u16)>,
    exclusions: BTreeMap<(String, RealLaneSector), CohortExclusion>,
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
        let sector = frozen.kind.sector();
        if self.exclusions.contains_key(&(frozen.internal_cid.clone(), sector)) {
            return Err(RealLaneError::InvalidInput(
                "cannot admit card for a filer excluded in the same sector",
            ));
        }
        let slot = (frozen.internal_cid.clone(), frozen.kind, frozen.horizon.target_year());
        if self.unique_slots.contains(&slot) {
            return Err(RealLaneError::DuplicateCard { card_key: frozen.card_key });
        }
        self.unique_slots.insert(slot);
        self.cards.insert(frozen.card_key.clone(), frozen.clone());
        Ok(frozen)
    }

    pub fn record_exclusion(&mut self, ex: CohortExclusion) -> Result<(), RealLaneError> {
        if ex.internal_cid.trim().is_empty()
            || ex.internal_cid != ex.internal_cid.trim()
            || ex.reason.trim().is_empty()
            || ex.evidence_digest.as_bytes() == &[0u8; 32]
        {
            return Err(RealLaneError::InvalidInput(
                "exclusion requires trimmed internal_cid, typed reason, and non-zero evidence_digest",
            ));
        }
        if self
            .cards
            .values()
            .any(|c| c.internal_cid == ex.internal_cid && c.kind.sector() == ex.sector)
        {
            return Err(RealLaneError::InvalidInput(
                "cannot exclude a filer that already has admitted cards in the same sector",
            ));
        }
        let key = (ex.internal_cid.clone(), ex.sector);
        if let Some(prev) = self.exclusions.get(&key) {
            if prev == &ex {
                return Ok(());
            }
            return Err(RealLaneError::DuplicateCard { card_key: ex.internal_cid });
        }
        self.exclusions.insert(key, ex);
        Ok(())
    }

    #[must_use]
    pub fn denominators(&self) -> CohortDenominators {
        let mut oil_kinds: BTreeMap<(&str, u16), BTreeSet<CardKind>> = BTreeMap::new();
        let mut gas_kinds: BTreeMap<(&str, u16), BTreeSet<CardKind>> = BTreeMap::new();
        let mut oil_cards = 0usize;
        let mut gas_cards = 0usize;
        for c in self.cards.values() {
            let key = (c.internal_cid.as_str(), c.horizon.target_year());
            match c.kind.sector() {
                RealLaneSector::Oil => {
                    oil_kinds.entry(key).or_default().insert(c.kind);
                    oil_cards += 1;
                }
                RealLaneSector::Gas => {
                    gas_kinds.entry(key).or_default().insert(c.kind);
                    gas_cards += 1;
                }
            }
        }
        // BD-093 AC #1: count distinct filers with all required sector lines in the SAME target year.
        let oil_distinct_filers = oil_kinds
            .iter()
            .filter(|(_, ks)| ks.len() == 3)
            .map(|((cid, _), _)| *cid)
            .collect::<BTreeSet<_>>()
            .len();
        let gas_distinct_filers = gas_kinds
            .iter()
            .filter(|(_, ks)| ks.len() == 2)
            .map(|((cid, _), _)| *cid)
            .collect::<BTreeSet<_>>()
            .len();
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

    /// Return unnamed nonce-blinded public summaries sorted by blinded `card_id`
    /// (never internal `card_key` order or unblinded digest prefixes).
    pub fn public_summaries(
        &self,
        blinding_key: &[u8; 32],
    ) -> Result<Vec<PublicCardSummary>, RealLaneError> {
        if blinding_key.iter().all(|&b| b == blinding_key[0]) {
            return Err(RealLaneError::InvalidInput(
                "public_summaries blinding_key must have non-constant 256-bit entropy",
            ));
        }
        let mut rows = Vec::with_capacity(self.cards.len());
        for c in self.cards.values() {
            rows.push(c.public_render(blinding_key)?);
        }
        rows.sort_by(|a, b| a.card_id.cmp(&b.card_id));
        Ok(rows)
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
    /// Six-decimal oil/cost index multiplier (`Some(1_014_290)` = `1.014290`, from `BD-078`).
    /// `None` yields typed `InsufficientHistory` on `PersistenceTimesIndex` alone while still
    /// emitting `N-PERSIST` and `N-CLIM`.
    pub index_multiplier_millionths: Option<u64>,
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
        h.update(b"fpline.baseline_recipe.v2\0");
        hash_str(&mut h, &self.recipe_id);
        hash_str(&mut h, &self.index_ref);
        match self.index_multiplier_millionths {
            Some(m) => {
                h.update(&[1]);
                h.update(&m.to_le_bytes());
            }
            None => { h.update(&[0]); }
        }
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
        /// Equal-weight empirical values (`{Y + R_t}` for `YtdConditioned`, `{v_t}` otherwise).
        empirical_values_minor: Vec<i128>,
        source_years: Vec<u16>,
        source_fact_ids: Vec<String>,
        source_digests: Vec<Digest>,
    },
    InsufficientHistory {
        observed_periods: usize,
        required_periods: usize,
    },
    /// Comparable history exists, but `ComparatorRecipe.index_multiplier_millionths` was absent.
    MissingIndex {
        observed_periods: usize,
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
/// `N-CLIM`) with card-digest tamper check, lookahead enforcement (`FPLINE-REF-208`), calendar-year
/// climatology window `[target_year - W, target_year - 1]`, YTD conditioning (`Y + R` / `Y + I*R`),
/// and typed `InsufficientHistory`.
pub fn evaluate_baseline_arms(
    card: &RealLaneQuestion,
    recipe: &ComparatorRecipe,
    history: &[HistoricalObservation],
) -> Result<BaselineArmBundle, RealLaneError> {
    let revalidated = validate_and_freeze_card(card.clone())?;
    if card.digest != revalidated.digest || card.card_id != revalidated.card_id {
        return Err(RealLaneError::InvalidInput(
            "card must be validated and unmodified before evaluating baseline arms",
        ));
    }
    if recipe.recipe_id.trim().is_empty()
        || recipe.index_ref.trim().is_empty()
        || recipe.persistence_rule.trim().is_empty()
        || recipe.index_multiplier_millionths == Some(0)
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
    let target_year = card.horizon.target_year();
    let (ytd_offset, ytd_lineage) = match &card.horizon {
        EstimandHorizon::YtdConditioned { ytd_value_minor, ytd_fact_id, ytd_digest, .. } => {
            (*ytd_value_minor, Some((ytd_fact_id.as_str(), *ytd_digest)))
        }
        EstimandHorizon::AnnualUnconditioned { .. } | EstimandHorizon::Q4Exact { .. } => (0, None),
    };
    let mut ordered: BTreeMap<u16, &HistoricalObservation> = BTreeMap::new();
    for obs in history {
        if !(1990..=9999).contains(&obs.year)
            || obs.published_at_unix_secs <= 0
            || obs.fact_id.trim().is_empty()
            || obs.fact_digest.as_bytes() == &[0u8; 32]
        {
            return Err(RealLaneError::InvalidInput(
                "history observation requires valid year, positive published_at, fact_id, and non-zero fact_digest",
            ));
        }
        if obs.year >= target_year || obs.published_at_unix_secs > recipe.cutoff_unix_secs {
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
    let w_u16 = u16::try_from(recipe.climatology_window_years).unwrap_or(u16::MAX);
    let win_lo = target_year.saturating_sub(w_u16);
    let window: Vec<&HistoricalObservation> = ordered
        .range(win_lo..target_year)
        .map(|(_, obs)| *obs)
        .collect();
    let mut arms = BTreeMap::new();
    // BD-094: latest comparable observation available as-of the issue anchor within the calendar window
    // (supports CY2027 prospective cards whose latest filed annual is FY2025, plus 1-year gaps).
    if let Some(last) = window.last().copied() {
        let persist_val = ytd_offset
            .checked_add(last.value_minor)
            .ok_or(RealLaneError::ArithmeticOverflow)?;
        let mut p_fids = vec![last.fact_id.clone()];
        let mut p_digs = vec![last.fact_digest];
        if let Some((yfid, ydig)) = ytd_lineage {
            p_fids.push(yfid.to_owned());
            p_digs.push(ydig);
        }
        arms.insert(
            BaselineArmKind::NPersist,
            ArmOutcome::Forecast {
                value_minor: persist_val,
                empirical_values_minor: vec![persist_val],
                source_years: vec![last.year],
                source_fact_ids: p_fids.clone(),
                source_digests: p_digs.clone(),
            },
        );
        if let Some(mult) = recipe.index_multiplier_millionths {
            let scaled = last
                .value_minor
                .checked_mul(i128::from(mult))
                .ok_or(RealLaneError::ArithmeticOverflow)?;
            let indexed_residual = div_round_half_to_even(scaled, MULTIPLIER_SCALE)
                .ok_or(RealLaneError::ArithmeticOverflow)?;
            let indexed = ytd_offset
                .checked_add(indexed_residual)
                .ok_or(RealLaneError::ArithmeticOverflow)?;
            arms.insert(
                BaselineArmKind::PersistenceTimesIndex,
                ArmOutcome::Forecast {
                    value_minor: indexed,
                    empirical_values_minor: vec![indexed],
                    source_years: vec![last.year],
                    source_fact_ids: p_fids,
                    source_digests: p_digs,
                },
            );
        } else {
            arms.insert(
                BaselineArmKind::PersistenceTimesIndex,
                ArmOutcome::MissingIndex { observed_periods: window.len() },
            );
        }
    } else {
        let insuff = ArmOutcome::InsufficientHistory { observed_periods: 0, required_periods: 1 };
        arms.insert(BaselineArmKind::NPersist, insuff.clone());
        arms.insert(BaselineArmKind::PersistenceTimesIndex, insuff);
    }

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
        let mut emp = Vec::with_capacity(window.len());
        let mut years = Vec::with_capacity(window.len());
        let mut fact_ids = Vec::with_capacity(window.len() + usize::from(ytd_lineage.is_some()));
        let mut digests = Vec::with_capacity(window.len() + usize::from(ytd_lineage.is_some()));
        for obs in &window {
            let v = ytd_offset
                .checked_add(obs.value_minor)
                .ok_or(RealLaneError::ArithmeticOverflow)?;
            sum = sum.checked_add(v).ok_or(RealLaneError::ArithmeticOverflow)?;
            emp.push(v);
            years.push(obs.year);
            fact_ids.push(obs.fact_id.clone());
            digests.push(obs.fact_digest);
        }
        if let Some((yfid, ydig)) = ytd_lineage {
            fact_ids.push(yfid.to_owned());
            digests.push(ydig);
        }
        let mean = div_round_half_to_even(sum, window.len() as i128)
            .ok_or(RealLaneError::ArithmeticOverflow)?;
        arms.insert(
            BaselineArmKind::NClim,
            ArmOutcome::Forecast {
                value_minor: mean,
                empirical_values_minor: emp,
                source_years: years,
                source_fact_ids: fact_ids,
                source_digests: digests,
            },
        );
    }

    let recipe_digest = recipe.digest();
    let mut h = Hasher::new();
    h.update(b"fpline.baseline_bundle.v2\0");
    hash_str(&mut h, &card.card_id);
    h.update(card.digest.as_bytes());
    h.update(recipe_digest.as_bytes());
    hash_str(&mut h, &recipe.anchor_id);
    h.update(&recipe.cutoff_unix_secs.to_le_bytes());
    for (kind, out) in &arms {
        hash_str(&mut h, kind.as_str());
        match out {
            ArmOutcome::Forecast {
                value_minor,
                empirical_values_minor,
                source_years,
                source_fact_ids,
                source_digests,
            } => {
                h.update(&[1]);
                h.update(&value_minor.to_le_bytes());
                h.update(&(empirical_values_minor.len() as u64).to_le_bytes());
                for v in empirical_values_minor {
                    h.update(&v.to_le_bytes());
                }
                h.update(&(source_years.len() as u64).to_le_bytes());
                for y in source_years {
                    h.update(&y.to_le_bytes());
                }
                h.update(&(source_fact_ids.len() as u64).to_le_bytes());
                for fid in source_fact_ids {
                    hash_str(&mut h, fid);
                }
                h.update(&(source_digests.len() as u64).to_le_bytes());
                for d in source_digests {
                    h.update(d.as_bytes());
                }
            }
            ArmOutcome::InsufficientHistory { observed_periods, required_periods } => {
                h.update(&[0]);
                h.update(&(*observed_periods as u64).to_le_bytes());
                h.update(&(*required_periods as u64).to_le_bytes());
            }
            ArmOutcome::MissingIndex { observed_periods } => {
                h.update(&[2]);
                h.update(&(*observed_periods as u64).to_le_bytes());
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
    /// Optional frozen information cutoff (`BD-444`): when present on prospective families,
    /// must strictly precede `target_start_unix_secs` (and `earliest_public_disclosure_unix_secs`).
    pub information_cutoff_unix_secs: Option<i64>,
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
    pub digest: Digest,
}

impl ScheduleVerdict {
    /// Schedule inputs contain a claimed time, never an authenticated receipt.
    pub fn timing_candidate(&self) -> bool {
        self.disposition == PrePeriodDisposition::CountedCandidate
    }
}

/// Evaluate one `BD-444` dual-clock pre-period forecast registration under `D-26` and `AM-43`.
pub fn classify_pre_period_forecast(
    entry: &ScheduledFilingForecast,
) -> Result<ScheduleVerdict, RealLaneError> {
    if entry.schedule_key.trim().is_empty()
        || entry.card_id.trim().is_empty()
        || entry.target_start_unix_secs <= 0
        || entry.earliest_public_disclosure_unix_secs <= 0
        || entry.commitment_digest.as_bytes() == &[0u8; 32]
    {
        return Err(RealLaneError::InvalidInput(
            "schedule requires key, card_id, positive target_start, positive first_disclosure, and non-zero commitment",
        ));
    }
    if matches!(entry.family, ForecastFamily::EarlyQ1 | ForecastFamily::Calendar2027)
        && entry.target_start_unix_secs != CALENDAR_2027_START_UNIX
    {
        return Err(RealLaneError::InvalidInput(
            "BD-444 EarlyQ1 and Calendar2027 entries must anchor target_start_unix_secs at 2027-01-01T00:00:00Z",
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
    if let Some(info_cut) = entry.information_cutoff_unix_secs
        && info_cut <= 0
    {
        return Err(RealLaneError::InvalidInput("information_cutoff_unix_secs must be positive"));
    }
    let cutoff_after_disclosure = entry
        .information_cutoff_unix_secs
        .is_some_and(|c| c >= entry.earliest_public_disclosure_unix_secs);
    let cutoff_overlaps_receipt = match (entry.information_cutoff_unix_secs, entry.receipt_unix_secs) {
        (Some(c), Some(r)) => c >= r,
        _ => false,
    };
    let cutoff_in_period = entry
        .information_cutoff_unix_secs
        .is_some_and(|c| c >= entry.target_start_unix_secs);
    let is_prospective_family =
        matches!(entry.family, ForecastFamily::EarlyQ1 | ForecastFamily::Calendar2027);
    let (base_disp, refusal_code) = if cutoff_after_disclosure || cutoff_overlaps_receipt {
        (PrePeriodDisposition::MissedDeadline, Some(208))
    } else if let Some(rcpt_ts) = entry.receipt_unix_secs {
        if rcpt_ts >= entry.earliest_public_disclosure_unix_secs {
            (PrePeriodDisposition::MissedDeadline, Some(608))
        } else if entry.family == ForecastFamily::T1Nowcast
            || rcpt_ts >= entry.target_start_unix_secs
            || cutoff_in_period
        {
            (PrePeriodDisposition::NowcastUnscored, None)
        } else if is_prospective_family && entry.information_cutoff_unix_secs.is_none() {
            (PrePeriodDisposition::MissedDeadline, Some(208))
        } else {
            (PrePeriodDisposition::CountedCandidate, None)
        }
    } else {
        (PrePeriodDisposition::MissedDeadline, Some(608))
    };
    let disposition = if entry.is_synthetic_receipt {
        PrePeriodDisposition::ExcludedSynthetic
    } else {
        base_disp
    };

    let mut h = Hasher::new();
    h.update(b"fpline.bd444_schedule.v3\0");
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
    match entry.information_cutoff_unix_secs {
        Some(c) => {
            h.update(&[1]);
            h.update(&c.to_le_bytes());
        }
        None => { h.update(&[0]); }
    }
    match entry.receipt_unix_secs {
        Some(r) => {
            h.update(&[1]);
            h.update(&r.to_le_bytes());
        }
        None => { h.update(&[0]); }
    }
    h.update(&[u8::from(entry.is_synthetic_receipt)]);
    h.update(entry.commitment_digest.as_bytes());
    let digest = h.finalize();
    Ok(ScheduleVerdict {
        entry_id: format!("fsc_{}", &digest.to_hex()[..16]),
        schedule_key: entry.schedule_key.clone(),
        family: entry.family,
        disposition,
        refusal_code,
        digest,
    })
}
