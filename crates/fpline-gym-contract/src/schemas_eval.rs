//! Campaign, scoring, sealing, and claim v0 Hydrotest schemas (`BD-146`):
//! - `CampaignManifest` (`franken.gym.campaign_manifest.v0`)
//! - `ScoreRecord` (`franken.gym.score_record.v0`; AM-43, D-21)
//! - `SealReceipt` (`franken.gym.seal_receipt.v0`; AM-44)
//! - `ScoreClaim` (`franken.gym.score_claim.v0`; INV-GYM-04, INV-GYM-23, AM-38)
//!
//! Includes explicit `AccessView` (`Actor` / `CustodySealed` / `AuthorizedRetired`)
//! serialization and whole-release retirement authorization boundary checks.

use std::collections::BTreeMap;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_forecast::{ElicitedObject, Representation};
use fpline_formats::json::Value as JsonValue;

use crate::common::{
    AccessView, BudgetSpec, DigestHex, ExactDecimal, GymError, KIND_CAMPAIGN_MANIFEST,
    KIND_SCORE_CLAIM, KIND_SCORE_RECORD, KIND_SEAL_RECEIPT, Lane, OpaqueEpisodeId, Purpose,
    SCHEMA_CAMPAIGN_MANIFEST_V0, SCHEMA_SCORE_CLAIM_V0, SCHEMA_SCORE_RECORD_V0,
    SCHEMA_SEAL_RECEIPT_V0, SCHEMA_VERSION_V0, canonical_strings_dedup_sorted, decode_fpln_json,
    decode_schema_header, encode_fpln_json, lint_actor_json, no_extra_keys, obj_map, opt_str,
    req_bool, req_digest, req_str, req_str_vec, req_u64, req_val, str_array_json,
    validate_prefixed_id, validate_token,
};

// ============================================================================
// 6. CampaignManifest (`franken.gym.campaign_manifest.v0`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnsembleRef {
    pub card_digest: DigestHex,
    pub registered_cells: u64,
    pub cell_ids: Vec<String>,
}

impl EnsembleRef {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        let cell_ids = canonical_strings_dedup_sorted(&self.cell_ids, "ensemble.cell_ids")?;
        if cell_ids.is_empty() || cell_ids.len() as u64 != self.registered_cells {
            return Err(GymError::invalid(
                "ensemble.registered_cells",
                "registered_cells must equal unique non-empty cell_ids count",
            ));
        }
        Ok(Self {
            card_digest: self.card_digest.clone(),
            registered_cells: self.registered_cells,
            cell_ids,
        })
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        Ok(JsonValue::Object(vec![
            ("card_digest".into(), JsonValue::string(c.card_digest.as_str())),
            ("cell_ids".into(), str_array_json(&c.cell_ids)),
            ("registered_cells".into(), JsonValue::unsigned(c.registered_cells)),
        ]))
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "ensemble")?;
        no_extra_keys(&map, &["card_digest", "cell_ids", "registered_cells"])?;
        Self {
            card_digest: req_digest(&map, "card_digest")?,
            registered_cells: req_u64(&map, "registered_cells")?,
            cell_ids: req_str_vec(&map, "cell_ids")?,
        }
        .canonicalized()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeedsPerCell {
    pub confirmation_paired_windows: u64,
    pub auxiliary_windows: u64,
}

impl SeedsPerCell {
    pub fn validate(&self, lane: Lane) -> Result<(), GymError> {
        if self.confirmation_paired_windows == 0 {
            return Err(GymError::invalid("seeds_per_cell", "paired windows must be > 0"));
        }
        if lane == Lane::Confirmation {
            if self.confirmation_paired_windows < 24 || !self.confirmation_paired_windows.is_multiple_of(2) {
                return Err(GymError::invalid(
                    "seeds_per_cell.confirmation_paired_windows",
                    "confirmation lane requires >= 24 even paired windows",
                ));
            }
            if self.auxiliary_windows < 100_000 {
                return Err(GymError::invalid(
                    "seeds_per_cell.auxiliary_windows",
                    "confirmation lane requires >= 100_000 auxiliary windows",
                ));
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("auxiliary_windows".into(), JsonValue::unsigned(self.auxiliary_windows)),
            (
                "confirmation_paired_windows".into(),
                JsonValue::unsigned(self.confirmation_paired_windows),
            ),
        ])
    }

    pub fn from_json(v: &JsonValue, lane: Lane) -> Result<Self, GymError> {
        let map = obj_map(v, "seeds_per_cell")?;
        no_extra_keys(&map, &["auxiliary_windows", "confirmation_paired_windows"])?;
        let out = Self {
            confirmation_paired_windows: req_u64(&map, "confirmation_paired_windows")?,
            auxiliary_windows: req_u64(&map, "auxiliary_windows")?,
        };
        out.validate(lane)?;
        Ok(out)
    }
}

/// AM-38 harm roster and registered harm margins on `CampaignManifest`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicationRules {
    pub harm_roster: Vec<String>,
    pub harm_margins: BTreeMap<String, ExactDecimal>,
}

impl PublicationRules {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        let harm_roster = canonical_strings_dedup_sorted(&self.harm_roster, "publication_rules.harm_roster")?;
        if harm_roster.is_empty() {
            return Err(GymError::invalid("publication_rules.harm_roster", "AM-38 harm roster must be non-empty"));
        }
        for h in &harm_roster {
            if !self.harm_margins.contains_key(h) {
                return Err(GymError::invalid(
                    "publication_rules.harm_margins",
                    format!("missing AM-38 margin for harm `{h}`"),
                ));
            }
        }
        for k in self.harm_margins.keys() {
            validate_token(k, "publication_rules.harm_margins")?;
        }
        Ok(Self { harm_roster, harm_margins: self.harm_margins.clone() })
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        Ok(JsonValue::Object(vec![
            (
                "harm_margins".into(),
                JsonValue::Object(c.harm_margins.iter().map(|(k, v)| (k.clone(), v.to_json())).collect()),
            ),
            ("harm_roster".into(), str_array_json(&c.harm_roster)),
        ]))
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "publication_rules")?;
        let mut harm_margins = BTreeMap::new();
        for (k, mv) in obj_map(req_val(&map, "harm_margins")?, "harm_margins")? {
            harm_margins.insert(k, ExactDecimal::from_json(&mv, "harm_margins[]")?);
        }
        no_extra_keys(&map, &["harm_margins", "harm_roster"])?;
        Self { harm_roster: req_str_vec(&map, "harm_roster")?, harm_margins }.canonicalized()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AlphaAllocation {
    pub board_id: String,
    pub schedule_digest: DigestHex,
    pub slot: String,
    pub allowance: ExactDecimal,
    pub reservation_receipt: String,
}

impl AlphaAllocation {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_token(&self.board_id, "alpha.board_id")?;
        validate_token(&self.slot, "alpha.slot")?;
        if self.allowance.mantissa <= 0 {
            return Err(GymError::invalid("alpha.allowance", "alpha allowance must be strictly positive"));
        }
        validate_prefixed_id(&self.reservation_receipt, "rcpt_", "alpha.reservation_receipt")
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("allowance".into(), self.allowance.to_json()),
            ("board_id".into(), JsonValue::string(&self.board_id)),
            ("reservation_receipt".into(), JsonValue::string(&self.reservation_receipt)),
            ("schedule_digest".into(), JsonValue::string(self.schedule_digest.as_str())),
            ("slot".into(), JsonValue::string(&self.slot)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "alpha")?;
        no_extra_keys(&map, &["allowance", "board_id", "reservation_receipt", "schedule_digest", "slot"])?;
        let out = Self {
            board_id: req_str(&map, "board_id")?,
            schedule_digest: req_digest(&map, "schedule_digest")?,
            slot: req_str(&map, "slot")?,
            allowance: ExactDecimal::from_json(req_val(&map, "allowance")?, "alpha.allowance")?,
            reservation_receipt: req_str(&map, "reservation_receipt")?,
        };
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CampaignManifest {
    pub campaign: String,
    pub study: String,
    pub task: String,
    pub track: String,
    pub lane: Lane,
    pub purpose: Purpose,
    pub ensemble: EnsembleRef,
    pub seeds_per_cell: SeedsPerCell,
    pub arms: Vec<String>,
    pub budgets: BudgetSpec,
    pub caps: BTreeMap<String, u64>,
    pub scoring_rules: DigestHex,
    pub publication_rules: PublicationRules,
    pub alpha: AlphaAllocation,
    pub battery_identity: String,
    pub scorer_build: String,
    pub anchor: String,
}

impl ClassifiedOutput for CampaignManifest {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl CampaignManifest {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        validate_prefixed_id(&self.campaign, "cmp_", "campaign")?;
        validate_token(&self.study, "study")?;
        validate_token(&self.task, "task")?;
        validate_prefixed_id(&self.track, "TRK-", "track")?;
        if self.lane == Lane::Confirmation && self.purpose == Purpose::Training {
            return Err(GymError::TrainingForbiddenInConfirmation);
        }
        let ensemble = self.ensemble.canonicalized()?;
        self.seeds_per_cell.validate(self.lane)?;
        let arms = canonical_strings_dedup_sorted(&self.arms, "arms")?;
        if arms.is_empty() {
            return Err(GymError::invalid("arms", "arms must be non-empty"));
        }
        for k in self.caps.keys() {
            validate_token(k, "caps")?;
        }
        let publication_rules = self.publication_rules.canonicalized()?;
        self.alpha.validate()?;
        validate_token(&self.battery_identity, "battery_identity")?;
        validate_token(&self.scorer_build, "scorer_build")?;
        validate_prefixed_id(&self.anchor, "anc_", "anchor")?;
        Ok(Self {
            campaign: self.campaign.clone(),
            study: self.study.clone(),
            task: self.task.clone(),
            track: self.track.clone(),
            lane: self.lane,
            purpose: self.purpose,
            ensemble,
            seeds_per_cell: self.seeds_per_cell.clone(),
            arms,
            budgets: self.budgets.clone(),
            caps: self.caps.clone(),
            scoring_rules: self.scoring_rules.clone(),
            publication_rules,
            alpha: self.alpha.clone(),
            battery_identity: self.battery_identity.clone(),
            scorer_build: self.scorer_build.clone(),
            anchor: self.anchor.clone(),
        })
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        Ok(JsonValue::Object(vec![
            ("alpha".into(), c.alpha.to_json()),
            ("anchor".into(), JsonValue::string(&c.anchor)),
            ("arms".into(), str_array_json(&c.arms)),
            ("battery_identity".into(), JsonValue::string(&c.battery_identity)),
            ("budgets".into(), c.budgets.to_json()),
            ("campaign".into(), JsonValue::string(&c.campaign)),
            (
                "caps".into(),
                JsonValue::Object(c.caps.iter().map(|(k, v)| (k.clone(), JsonValue::unsigned(*v))).collect()),
            ),
            ("ensemble".into(), c.ensemble.to_json()?),
            ("lane".into(), JsonValue::string(c.lane.as_str())),
            ("publication_rules".into(), c.publication_rules.to_json()?),
            ("purpose".into(), JsonValue::string(c.purpose.as_str())),
            ("schema".into(), JsonValue::string(SCHEMA_CAMPAIGN_MANIFEST_V0)),
            ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
            ("scorer_build".into(), JsonValue::string(&c.scorer_build)),
            ("scoring_rules".into(), JsonValue::string(c.scoring_rules.as_str())),
            ("seeds_per_cell".into(), c.seeds_per_cell.to_json()),
            ("study".into(), JsonValue::string(&c.study)),
            ("task".into(), JsonValue::string(&c.task)),
            ("track".into(), JsonValue::string(&c.track)),
        ]))
    }

    pub fn encode(&self) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_CAMPAIGN_MANIFEST, &self.to_json()?)
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = decode_schema_header(v, SCHEMA_CAMPAIGN_MANIFEST_V0)?;
        let lane = Lane::parse(&req_str(&map, "lane")?)?;
        let purpose = Purpose::parse(&req_str(&map, "purpose")?)?;
        let mut caps = BTreeMap::new();
        for (k, cv) in obj_map(req_val(&map, "caps")?, "caps")? {
            let JsonValue::Number(n) = cv else {
                return Err(GymError::invalid("caps", "expected u64 value"));
            };
            let v_u64: u64 = n.parse().map_err(|_| GymError::invalid("caps", "invalid u64"))?;
            caps.insert(k, v_u64);
        }
        no_extra_keys(
            &map,
            &[
                "alpha", "anchor", "arms", "battery_identity", "budgets", "campaign", "caps",
                "ensemble", "lane", "publication_rules", "purpose", "schema", "schema_version",
                "scorer_build", "scoring_rules", "seeds_per_cell", "study", "task", "track",
            ],
        )?;
        let rec = Self {
            campaign: req_str(&map, "campaign")?,
            study: req_str(&map, "study")?,
            task: req_str(&map, "task")?,
            track: req_str(&map, "track")?,
            lane,
            purpose,
            ensemble: EnsembleRef::from_json(req_val(&map, "ensemble")?)?,
            seeds_per_cell: SeedsPerCell::from_json(req_val(&map, "seeds_per_cell")?, lane)?,
            arms: req_str_vec(&map, "arms")?,
            budgets: BudgetSpec::from_json(req_val(&map, "budgets")?, "budgets")?,
            caps,
            scoring_rules: req_digest(&map, "scoring_rules")?,
            publication_rules: PublicationRules::from_json(req_val(&map, "publication_rules")?)?,
            alpha: AlphaAllocation::from_json(req_val(&map, "alpha")?)?,
            battery_identity: req_str(&map, "battery_identity")?,
            scorer_build: req_str(&map, "scorer_build")?,
            anchor: req_str(&map, "anchor")?,
        };
        rec.canonicalized()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_CAMPAIGN_MANIFEST, SCHEMA_CAMPAIGN_MANIFEST_V0)?;
        Self::from_json(&JsonValue::Object(map.into_iter().collect()))
    }
}

// ============================================================================
// 7. GInterval (D-21 / INV-GYM-21) & 9. ScoreClaim (`franken.gym.score_claim.v0`, AM-38)
// ============================================================================

/// Headroom gain ratio `G` (`D-21`, `INV-GYM-21`): STRICTLY an interval or typed status,
/// NEVER a single point scalar or best-known denominator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GInterval {
    Interval { g_lo: ExactDecimal, g_hi: ExactDecimal },
    ConditionalOnPositiveHeadroom,
    UndefinedNullCertifiedOptimal,
}

impl GInterval {
    pub fn interval(g_lo: ExactDecimal, g_hi: ExactDecimal) -> Result<Self, GymError> {
        if g_lo.cmp_value(&g_hi) == std::cmp::Ordering::Greater {
            return Err(GymError::invalid("g_interval", "requires g_lo <= g_hi"));
        }
        Ok(Self::Interval { g_lo, g_hi })
    }

    pub fn validate(&self) -> Result<(), GymError> {
        if let Self::Interval { g_lo, g_hi } = self
            && g_lo.cmp_value(g_hi) == std::cmp::Ordering::Greater
        {
            return Err(GymError::invalid("g_interval", "requires g_lo <= g_hi"));
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        match self {
            Self::Interval { g_lo, g_hi } => JsonValue::Object(vec![
                ("g_hi".into(), g_hi.to_json()),
                ("g_lo".into(), g_lo.to_json()),
                ("kind".into(), JsonValue::string("interval")),
            ]),
            Self::ConditionalOnPositiveHeadroom => JsonValue::Object(vec![
                ("kind".into(), JsonValue::string("conditional_on_positive_headroom")),
            ]),
            Self::UndefinedNullCertifiedOptimal => JsonValue::Object(vec![
                ("kind".into(), JsonValue::string("undefined_null_certified_optimal")),
            ]),
        }
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "g_interval")?;
        match req_str(&map, "kind")?.as_str() {
            "interval" => {
                no_extra_keys(&map, &["g_hi", "g_lo", "kind"])?;
                Self::interval(
                    ExactDecimal::from_json(req_val(&map, "g_lo")?, "g_interval.g_lo")?,
                    ExactDecimal::from_json(req_val(&map, "g_hi")?, "g_interval.g_hi")?,
                )
            }
            "conditional_on_positive_headroom" => {
                no_extra_keys(&map, &["kind"])?;
                Ok(Self::ConditionalOnPositiveHeadroom)
            }
            "undefined_null_certified_optimal" => {
                no_extra_keys(&map, &["kind"])?;
                Ok(Self::UndefinedNullCertifiedOptimal)
            }
            other => Err(GymError::invalid(
                "g_interval",
                format!("unsupported g_interval kind `{other}` (point G is forbidden by D-21)"),
            )),
        }
    }
}

/// R5 AM-38 / `INV-GYM-23` publication form required on every `ModelConditional` claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum PublicationForm {
    EconomicSuperiority,
    ConstrainedEconomicImprovement,
    ParetoDominance,
}

impl PublicationForm {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EconomicSuperiority => "economic_superiority",
            Self::ConstrainedEconomicImprovement => "constrained_economic_improvement",
            Self::ParetoDominance => "pareto_dominance",
        }
    }

    pub fn parse(s: &str) -> Result<Self, GymError> {
        match s {
            "economic_superiority" => Ok(Self::EconomicSuperiority),
            "constrained_economic_improvement" => Ok(Self::ConstrainedEconomicImprovement),
            "pareto_dominance" => Ok(Self::ParetoDominance),
            _ => Err(GymError::InvalidClaim("AM-38 form must be economic_superiority, constrained_economic_improvement, or pareto_dominance")),
        }
    }
}

/// R5 AM-38 harm disposition required on every `ModelConditional` claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum HarmStatus {
    NoHarmDetected,
    WithinMargin,
    HarmExceeded,
}

impl HarmStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoHarmDetected => "no_harm_detected",
            Self::WithinMargin => "within_margin",
            Self::HarmExceeded => "harm_exceeded",
        }
    }

    pub fn parse(s: &str) -> Result<Self, GymError> {
        match s {
            "no_harm_detected" => Ok(Self::NoHarmDetected),
            "within_margin" => Ok(Self::WithinMargin),
            "harm_exceeded" => Ok(Self::HarmExceeded),
            _ => Err(GymError::InvalidClaim("AM-38 harm_status invalid")),
        }
    }
}

/// `ScoreClaim` (`franken.gym.score_claim.v0`, `INV-GYM-04`, `INV-GYM-23`, `AM-38`).
/// Admits EXACTLY ONE of four disjoint claim variants; never summed or blended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScoreClaim {
    ModelConditional {
        ensemble_id: String,
        lane: Lane,
        task: String,
        form: PublicationForm,
        cells_registered: u64,
        cells_qualified: u64,
        votes: u64,
        reversed_on: Vec<String>,
        harm_status: HarmStatus,
        g_interval: GInterval,
    },
    RealLane {
        question_family: String,
        n_resolved: u64,
        baseline: String,
        rule: String,
    },
    Parity {
        reference: String,
        observed_grain: String,
    },
    Performance {
        slo: String,
    },
}

impl ClassifiedOutput for ScoreClaim {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl ScoreClaim {
    #[must_use]
    pub const fn variant_name(&self) -> &'static str {
        match self {
            Self::ModelConditional { .. } => "model_conditional",
            Self::RealLane { .. } => "real_lane",
            Self::Parity { .. } => "parity",
            Self::Performance { .. } => "performance",
        }
    }

    pub fn canonicalized(&self) -> Result<Self, GymError> {
        match self {
            Self::ModelConditional {
                ensemble_id, lane, task, form, cells_registered, cells_qualified, votes,
                reversed_on, harm_status, g_interval,
            } => {
                validate_token(ensemble_id, "claim.ensemble_id")?;
                validate_token(task, "claim.task")?;
                if *cells_registered == 0 || *cells_qualified > *cells_registered {
                    return Err(GymError::InvalidClaim("cells_qualified must be <= cells_registered and registered > 0"));
                }
                g_interval.validate()?;
                let rev = canonical_strings_dedup_sorted(reversed_on, "claim.reversed_on")?;
                Ok(Self::ModelConditional {
                    ensemble_id: ensemble_id.clone(),
                    lane: *lane,
                    task: task.clone(),
                    form: *form,
                    cells_registered: *cells_registered,
                    cells_qualified: *cells_qualified,
                    votes: *votes,
                    reversed_on: rev,
                    harm_status: *harm_status,
                    g_interval: g_interval.clone(),
                })
            }
            Self::RealLane { question_family, n_resolved, baseline, rule } => {
                validate_token(question_family, "claim.question_family")?;
                validate_token(baseline, "claim.baseline")?;
                validate_token(rule, "claim.rule")?;
                Ok(Self::RealLane {
                    question_family: question_family.clone(),
                    n_resolved: *n_resolved,
                    baseline: baseline.clone(),
                    rule: rule.clone(),
                })
            }
            Self::Parity { reference, observed_grain } => {
                validate_token(reference, "claim.reference")?;
                validate_token(observed_grain, "claim.observed_grain")?;
                Ok(Self::Parity { reference: reference.clone(), observed_grain: observed_grain.clone() })
            }
            Self::Performance { slo } => {
                validate_token(slo, "claim.slo")?;
                Ok(Self::Performance { slo: slo.clone() })
            }
        }
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        let body = match c {
            Self::ModelConditional {
                ensemble_id, lane, task, form, cells_registered, cells_qualified, votes,
                reversed_on, harm_status, g_interval,
            } => vec![
                ("cells_qualified".into(), JsonValue::unsigned(cells_qualified)),
                ("cells_registered".into(), JsonValue::unsigned(cells_registered)),
                ("ensemble_id".into(), JsonValue::string(ensemble_id)),
                ("form".into(), JsonValue::string(form.as_str())),
                ("g_interval".into(), g_interval.to_json()),
                ("harm_status".into(), JsonValue::string(harm_status.as_str())),
                ("lane".into(), JsonValue::string(lane.as_str())),
                ("reversed_on".into(), str_array_json(&reversed_on)),
                ("schema".into(), JsonValue::string(SCHEMA_SCORE_CLAIM_V0)),
                ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
                ("task".into(), JsonValue::string(task)),
                ("variant".into(), JsonValue::string("model_conditional")),
                ("votes".into(), JsonValue::unsigned(votes)),
            ],
            Self::RealLane { question_family, n_resolved, baseline, rule } => vec![
                ("baseline".into(), JsonValue::string(baseline)),
                ("n_resolved".into(), JsonValue::unsigned(n_resolved)),
                ("question_family".into(), JsonValue::string(question_family)),
                ("rule".into(), JsonValue::string(rule)),
                ("schema".into(), JsonValue::string(SCHEMA_SCORE_CLAIM_V0)),
                ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
                ("variant".into(), JsonValue::string("real_lane")),
            ],
            Self::Parity { reference, observed_grain } => vec![
                ("observed_grain".into(), JsonValue::string(observed_grain)),
                ("reference".into(), JsonValue::string(reference)),
                ("schema".into(), JsonValue::string(SCHEMA_SCORE_CLAIM_V0)),
                ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
                ("variant".into(), JsonValue::string("parity")),
            ],
            Self::Performance { slo } => vec![
                ("schema".into(), JsonValue::string(SCHEMA_SCORE_CLAIM_V0)),
                ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
                ("slo".into(), JsonValue::string(slo)),
                ("variant".into(), JsonValue::string("performance")),
            ],
        };
        Ok(JsonValue::Object(body))
    }

    pub fn encode(&self) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_SCORE_CLAIM, &self.to_json()?)
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = decode_schema_header(v, SCHEMA_SCORE_CLAIM_V0)?;
        match req_str(&map, "variant")?.as_str() {
            "model_conditional" => {
                no_extra_keys(
                    &map,
                    &[
                        "cells_qualified", "cells_registered", "ensemble_id", "form", "g_interval",
                        "harm_status", "lane", "reversed_on", "schema", "schema_version", "task",
                        "variant", "votes",
                    ],
                )?;
                Self::ModelConditional {
                    ensemble_id: req_str(&map, "ensemble_id")?,
                    lane: Lane::parse(&req_str(&map, "lane")?)?,
                    task: req_str(&map, "task")?,
                    form: PublicationForm::parse(&req_str(&map, "form")?)?,
                    cells_registered: req_u64(&map, "cells_registered")?,
                    cells_qualified: req_u64(&map, "cells_qualified")?,
                    votes: req_u64(&map, "votes")?,
                    reversed_on: req_str_vec(&map, "reversed_on")?,
                    harm_status: HarmStatus::parse(&req_str(&map, "harm_status")?)?,
                    g_interval: GInterval::from_json(req_val(&map, "g_interval")?)?,
                }
                .canonicalized()
            }
            "real_lane" => {
                no_extra_keys(
                    &map,
                    &["baseline", "n_resolved", "question_family", "rule", "schema", "schema_version", "variant"],
                )?;
                Self::RealLane {
                    question_family: req_str(&map, "question_family")?,
                    n_resolved: req_u64(&map, "n_resolved")?,
                    baseline: req_str(&map, "baseline")?,
                    rule: req_str(&map, "rule")?,
                }
                .canonicalized()
            }
            "parity" => {
                no_extra_keys(&map, &["observed_grain", "reference", "schema", "schema_version", "variant"])?;
                Self::Parity {
                    reference: req_str(&map, "reference")?,
                    observed_grain: req_str(&map, "observed_grain")?,
                }
                .canonicalized()
            }
            "performance" => {
                no_extra_keys(&map, &["schema", "schema_version", "slo", "variant"])?;
                Self::Performance { slo: req_str(&map, "slo")? }.canonicalized()
            }
            _ => Err(GymError::InvalidClaim("unknown ScoreClaim variant (INV-GYM-04)")),
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_SCORE_CLAIM, SCHEMA_SCORE_CLAIM_V0)?;
        Self::from_json(&JsonValue::Object(map.into_iter().collect()))
    }
}

// ============================================================================
// 8. ScoreRecord (`franken.gym.score_record.v0`, §33.10, AM-43, D-21)
// ============================================================================

/// R5 AM-43 forecast-column representation, elicited object, and numerical-error metadata,
/// validated against `fpline_forecast::{Representation, ElicitedObject}`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForecastColumnMeta {
    pub representation: String,
    pub elicited_object: String,
    pub quadrature_rule_id: String,
    pub tail_treatment: String,
    pub tolerance_id: String,
    pub error_bound: ExactDecimal,
}

impl ForecastColumnMeta {
    #[must_use]
    pub fn from_forecast_types(
        rep: Representation,
        elicited: ElicitedObject,
        quadrature_rule_id: impl Into<String>,
        tail_treatment: impl Into<String>,
        tolerance_id: impl Into<String>,
        error_bound: ExactDecimal,
    ) -> Self {
        let eo = match elicited {
            ElicitedObject::FullDistribution => "full_distribution",
            ElicitedObject::CentralInterval => "central_interval",
            ElicitedObject::FiniteQuantiles => "finite_quantiles",
            ElicitedObject::BinaryProbability => "binary_probability",
            ElicitedObject::DensityOnDeclaredMeasure => "density_on_declared_measure",
        };
        Self {
            representation: rep.schema_name().to_owned(),
            elicited_object: eo.to_owned(),
            quadrature_rule_id: quadrature_rule_id.into(),
            tail_treatment: tail_treatment.into(),
            tolerance_id: tolerance_id.into(),
            error_bound,
        }
    }

    pub fn validate(&self) -> Result<(), GymError> {
        let valid_reps = [
            Representation::Gaussian.schema_name(),
            Representation::CdfGrid.schema_name(),
            Representation::Interval.schema_name(),
            Representation::Quantiles.schema_name(),
            Representation::Probability.schema_name(),
            Representation::Density.schema_name(),
        ];
        if !valid_reps.contains(&self.representation.as_str()) {
            return Err(GymError::invalid(
                "forecast_meta.representation",
                format!("AM-43 unregistered representation `{}`", self.representation),
            ));
        }
        let valid_elicited = [
            "full_distribution",
            "central_interval",
            "finite_quantiles",
            "binary_probability",
            "density_on_declared_measure",
        ];
        if !valid_elicited.contains(&self.elicited_object.as_str()) {
            return Err(GymError::invalid(
                "forecast_meta.elicited_object",
                format!("AM-43 unregistered elicited_object `{}`", self.elicited_object),
            ));
        }
        validate_token(&self.quadrature_rule_id, "forecast_meta.quadrature_rule_id")?;
        validate_token(&self.tail_treatment, "forecast_meta.tail_treatment")?;
        validate_token(&self.tolerance_id, "forecast_meta.tolerance_id")?;
        if self.error_bound.mantissa < 0 {
            return Err(GymError::invalid("forecast_meta.error_bound", "error_bound must be non-negative"));
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("elicited_object".into(), JsonValue::string(&self.elicited_object)),
            ("error_bound".into(), self.error_bound.to_json()),
            ("quadrature_rule_id".into(), JsonValue::string(&self.quadrature_rule_id)),
            ("representation".into(), JsonValue::string(&self.representation)),
            ("tail_treatment".into(), JsonValue::string(&self.tail_treatment)),
            ("tolerance_id".into(), JsonValue::string(&self.tolerance_id)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "forecast_meta")?;
        no_extra_keys(
            &map,
            &["elicited_object", "error_bound", "quadrature_rule_id", "representation", "tail_treatment", "tolerance_id"],
        )?;
        let out = Self {
            representation: req_str(&map, "representation")?,
            elicited_object: req_str(&map, "elicited_object")?,
            quadrature_rule_id: req_str(&map, "quadrature_rule_id")?,
            tail_treatment: req_str(&map, "tail_treatment")?,
            tolerance_id: req_str(&map, "tolerance_id")?,
            error_bound: ExactDecimal::from_json(req_val(&map, "error_bound")?, "forecast_meta.error_bound")?,
        };
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScoreColumn {
    pub column_id: String,
    pub estimator_id: String,
    pub estimate: ExactDecimal,
    pub ci_lo: ExactDecimal,
    pub ci_hi: ExactDecimal,
    pub is_forecast_column: bool,
    pub forecast_meta: Option<ForecastColumnMeta>,
}

impl ScoreColumn {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_token(&self.column_id, "columns[].column_id")?;
        validate_token(&self.estimator_id, "columns[].estimator_id")?;
        if self.ci_lo.cmp_value(&self.ci_hi) == std::cmp::Ordering::Greater {
            return Err(GymError::invalid("columns[].ci", "requires ci_lo <= ci_hi"));
        }
        if self.is_forecast_column && self.forecast_meta.is_none() {
            return Err(GymError::invalid(
                "columns[].forecast_meta",
                "AM-43 requires representation, elicited_object, and error_bound on every forecast column",
            ));
        }
        if let Some(m) = &self.forecast_meta {
            m.validate()?;
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("ci_hi".into(), self.ci_hi.to_json()),
            ("ci_lo".into(), self.ci_lo.to_json()),
            ("column_id".into(), JsonValue::string(&self.column_id)),
            ("estimate".into(), self.estimate.to_json()),
            ("estimator_id".into(), JsonValue::string(&self.estimator_id)),
            (
                "forecast_meta".into(),
                self.forecast_meta.as_ref().map_or(JsonValue::Null, ForecastColumnMeta::to_json),
            ),
            ("is_forecast_column".into(), JsonValue::Bool(self.is_forecast_column)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "columns[]")?;
        let forecast_meta = match map.get("forecast_meta") {
            None | Some(JsonValue::Null) => None,
            Some(mv) => Some(ForecastColumnMeta::from_json(mv)?),
        };
        no_extra_keys(
            &map,
            &["ci_hi", "ci_lo", "column_id", "estimate", "estimator_id", "forecast_meta", "is_forecast_column"],
        )?;
        let out = Self {
            column_id: req_str(&map, "column_id")?,
            estimator_id: req_str(&map, "estimator_id")?,
            estimate: ExactDecimal::from_json(req_val(&map, "estimate")?, "columns[].estimate")?,
            ci_lo: ExactDecimal::from_json(req_val(&map, "ci_lo")?, "columns[].ci_lo")?,
            ci_hi: ExactDecimal::from_json(req_val(&map, "ci_hi")?, "columns[].ci_hi")?,
            is_forecast_column: req_bool(&map, "is_forecast_column")?,
            forecast_meta,
        };
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum DeterminismClass {
    C0,
    C1,
}

impl DeterminismClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::C0 => "C0",
            Self::C1 => "C1",
        }
    }

    pub fn parse(s: &str) -> Result<Self, GymError> {
        match s {
            "C0" => Ok(Self::C0),
            "C1" => Ok(Self::C1),
            _ => Err(GymError::invalid("determinism_class", format!("expected C0 or C1, got `{s}`"))),
        }
    }
}

/// Post-retirement seed + nonce opening (ONLY eligible under `AccessView::AuthorizedRetired`).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SeedOpening {
    pub episode: OpaqueEpisodeId,
    pub seed_hex: String,
    pub nonce_hex: String,
}

impl SeedOpening {
    pub fn validate(&self) -> Result<(), GymError> {
        if self.seed_hex.len() != 64 || !self.seed_hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(GymError::invalid("seed_openings[].seed_hex", "expected 64 lowercase hex chars"));
        }
        if self.nonce_hex.len() < 32 || !self.nonce_hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(GymError::invalid("seed_openings[].nonce_hex", "expected >= 32 lowercase hex chars"));
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("episode".into(), JsonValue::string(self.episode.as_str())),
            ("nonce_hex".into(), JsonValue::string(&self.nonce_hex)),
            ("seed_hex".into(), JsonValue::string(&self.seed_hex)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "seed_openings[]")?;
        no_extra_keys(&map, &["episode", "nonce_hex", "seed_hex"])?;
        let out = Self {
            episode: OpaqueEpisodeId::parse(&req_str(&map, "episode")?)?,
            seed_hex: req_str(&map, "seed_hex")?,
            nonce_hex: req_str(&map, "nonce_hex")?,
        };
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScoreRecord {
    pub score_id: String,
    pub campaign: String,
    pub episode_set: Vec<OpaqueEpisodeId>,
    pub agent_commitment: DigestHex,
    pub task: String,
    pub track: String,
    pub lane: Lane,
    /// Sealed-until-retirement option; stripped automatically on `Actor` and `CustodySealed` views.
    pub member: Option<String>,
    pub columns: Vec<ScoreColumn>,
    pub delta_v: ExactDecimal,
    pub headroom: ExactDecimal,
    pub g_interval: GInterval,
    pub cell_state: String,
    pub claim: ScoreClaim,
    pub determinism_class: DeterminismClass,
    pub versions: BTreeMap<String, String>,
    pub seed_commitments: Vec<DigestHex>,
    /// Sealed-until-retirement openings; stripped on `Actor` and `CustodySealed` views.
    pub seed_openings: Vec<SeedOpening>,
    pub hazard_model: String,
    pub generator_family: String,
    pub cost: BTreeMap<String, ExactDecimal>,
}

impl ClassifiedOutput for ScoreRecord {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl ScoreRecord {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        validate_prefixed_id(&self.score_id, "sc_", "score_id")?;
        validate_prefixed_id(&self.campaign, "cmp_", "campaign")?;
        if self.episode_set.is_empty() {
            return Err(GymError::invalid("episode_set", "must list at least one episode"));
        }
        let mut episode_set = self.episode_set.clone();
        episode_set.sort();
        episode_set.dedup();
        validate_token(&self.task, "task")?;
        validate_prefixed_id(&self.track, "TRK-", "track")?;
        if let Some(m) = &self.member {
            validate_token(m, "member")?;
        }
        if self.columns.is_empty() {
            return Err(GymError::invalid("columns", "must contain at least one score column"));
        }
        let mut columns = self.columns.clone();
        for col in &columns {
            col.validate()?;
        }
        columns.sort_by(|a, b| a.column_id.cmp(&b.column_id));
        self.g_interval.validate()?;
        validate_token(&self.cell_state, "cell_state")?;
        let claim = self.claim.canonicalized()?;
        for (k, v) in &self.versions {
            validate_token(k, "versions.key")?;
            validate_token(v, "versions.val")?;
        }
        let mut seed_commitments = self.seed_commitments.clone();
        seed_commitments.sort();
        seed_commitments.dedup();
        if seed_commitments.is_empty() {
            return Err(GymError::invalid("seed_commitments", "must record seed commitments"));
        }
        let mut seed_openings = self.seed_openings.clone();
        for o in &seed_openings {
            o.validate()?;
        }
        seed_openings.sort();
        validate_token(&self.hazard_model, "hazard_model")?;
        validate_token(&self.generator_family, "generator_family")?;
        for k in self.cost.keys() {
            validate_token(k, "cost")?;
        }
        Ok(Self {
            score_id: self.score_id.clone(),
            campaign: self.campaign.clone(),
            episode_set,
            agent_commitment: self.agent_commitment.clone(),
            task: self.task.clone(),
            track: self.track.clone(),
            lane: self.lane,
            member: self.member.clone(),
            columns,
            delta_v: self.delta_v,
            headroom: self.headroom,
            g_interval: self.g_interval.clone(),
            cell_state: self.cell_state.clone(),
            claim,
            determinism_class: self.determinism_class,
            versions: self.versions.clone(),
            seed_commitments,
            seed_openings,
            hazard_model: self.hazard_model.clone(),
            generator_family: self.generator_family.clone(),
            cost: self.cost.clone(),
        })
    }

    /// Project a `ScoreRecord` cleanly across the requested access boundary:
    /// - `Actor` & `CustodySealed` strip `member` and `seed_openings`.
    /// - `AuthorizedRetired` retains them for authorized post-retirement replay.
    pub fn to_json_for_view(&self, view: AccessView) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        let mut fields = vec![
            ("agent_commitment".into(), JsonValue::string(c.agent_commitment.as_str())),
            ("campaign".into(), JsonValue::string(&c.campaign)),
            ("cell_state".into(), JsonValue::string(&c.cell_state)),
            ("claim".into(), c.claim.to_json()?),
            ("columns".into(), JsonValue::Array(c.columns.iter().map(ScoreColumn::to_json).collect())),
            (
                "cost".into(),
                JsonValue::Object(c.cost.iter().map(|(k, v)| (k.clone(), v.to_json())).collect()),
            ),
            ("delta_v".into(), c.delta_v.to_json()),
            ("determinism_class".into(), JsonValue::string(c.determinism_class.as_str())),
            (
                "episode_set".into(),
                JsonValue::Array(c.episode_set.iter().map(|e| JsonValue::string(e.as_str())).collect()),
            ),
            ("g_interval".into(), c.g_interval.to_json()),
            ("generator_family".into(), JsonValue::string(&c.generator_family)),
            ("hazard_model".into(), JsonValue::string(&c.hazard_model)),
            ("headroom".into(), c.headroom.to_json()),
            ("lane".into(), JsonValue::string(c.lane.as_str())),
            ("schema".into(), JsonValue::string(SCHEMA_SCORE_RECORD_V0)),
            ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
            ("score_id".into(), JsonValue::string(&c.score_id)),
            (
                "seed_commitments".into(),
                JsonValue::Array(c.seed_commitments.iter().map(|d| JsonValue::string(d.as_str())).collect()),
            ),
            ("task".into(), JsonValue::string(&c.task)),
            ("track".into(), JsonValue::string(&c.track)),
            (
                "versions".into(),
                JsonValue::Object(c.versions.iter().map(|(k, v)| (k.clone(), JsonValue::string(v))).collect()),
            ),
        ];
        if view == AccessView::AuthorizedRetired {
            if let Some(m) = &c.member {
                fields.push(("member".into(), JsonValue::string(m)));
            }
            if !c.seed_openings.is_empty() {
                fields.push((
                    "seed_openings".into(),
                    JsonValue::Array(c.seed_openings.iter().map(SeedOpening::to_json).collect()),
                ));
            }
        }
        let val = JsonValue::Object(fields);
        if view == AccessView::Actor {
            lint_actor_json(&val)?;
        }
        Ok(val)
    }

    pub fn encode_for_view(&self, view: AccessView) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_SCORE_RECORD, &self.to_json_for_view(view)?)
    }

    pub fn from_json(v: &JsonValue, view: AccessView) -> Result<Self, GymError> {
        if view == AccessView::Actor {
            lint_actor_json(v)?;
        }
        let map = decode_schema_header(v, SCHEMA_SCORE_RECORD_V0)?;
        let member = opt_str(&map, "member")?;
        let mut seed_openings = Vec::new();
        if let Some(open_val) = map.get("seed_openings") {
            let JsonValue::Array(arr) = open_val else {
                return Err(GymError::invalid("seed_openings", "expected array"));
            };
            for item in arr {
                seed_openings.push(SeedOpening::from_json(item)?);
            }
        }
        if view != AccessView::AuthorizedRetired && (member.is_some() || !seed_openings.is_empty()) {
            return Err(GymError::CustodyRequired(
                "sealed member/seed_openings cannot appear outside AuthorizedRetired view",
            ));
        }
        let mut episode_set = Vec::new();
        for e in req_str_vec(&map, "episode_set")? {
            episode_set.push(OpaqueEpisodeId::parse(&e)?);
        }
        let JsonValue::Array(col_arr) = req_val(&map, "columns")? else {
            return Err(GymError::invalid("columns", "expected array"));
        };
        let mut columns = Vec::with_capacity(col_arr.len());
        for col in col_arr {
            columns.push(ScoreColumn::from_json(col)?);
        }
        let mut versions = BTreeMap::new();
        for (k, vv) in obj_map(req_val(&map, "versions")?, "versions")? {
            let JsonValue::String(s) = vv else {
                return Err(GymError::invalid("versions", "expected string value"));
            };
            versions.insert(k, s);
        }
        let mut seed_commitments = Vec::new();
        for sc in req_str_vec(&map, "seed_commitments")? {
            seed_commitments.push(DigestHex::parse(&sc)?);
        }
        let mut cost = BTreeMap::new();
        for (k, cv) in obj_map(req_val(&map, "cost")?, "cost")? {
            cost.insert(k, ExactDecimal::from_json(&cv, "cost[]")?);
        }
        no_extra_keys(
            &map,
            &[
                "agent_commitment", "campaign", "cell_state", "claim", "columns", "cost",
                "delta_v", "determinism_class", "episode_set", "g_interval", "generator_family",
                "hazard_model", "headroom", "lane", "member", "schema", "schema_version",
                "score_id", "seed_commitments", "seed_openings", "task", "track", "versions",
            ],
        )?;
        let rec = Self {
            score_id: req_str(&map, "score_id")?,
            campaign: req_str(&map, "campaign")?,
            episode_set,
            agent_commitment: req_digest(&map, "agent_commitment")?,
            task: req_str(&map, "task")?,
            track: req_str(&map, "track")?,
            lane: Lane::parse(&req_str(&map, "lane")?)?,
            member,
            columns,
            delta_v: ExactDecimal::from_json(req_val(&map, "delta_v")?, "delta_v")?,
            headroom: ExactDecimal::from_json(req_val(&map, "headroom")?, "headroom")?,
            g_interval: GInterval::from_json(req_val(&map, "g_interval")?)?,
            cell_state: req_str(&map, "cell_state")?,
            claim: ScoreClaim::from_json(req_val(&map, "claim")?)?,
            determinism_class: DeterminismClass::parse(&req_str(&map, "determinism_class")?)?,
            versions,
            seed_commitments,
            seed_openings,
            hazard_model: req_str(&map, "hazard_model")?,
            generator_family: req_str(&map, "generator_family")?,
            cost,
        };
        rec.canonicalized()
    }

    pub fn decode_for_view(bytes: &[u8], view: AccessView) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_SCORE_RECORD, SCHEMA_SCORE_RECORD_V0)?;
        Self::from_json(&JsonValue::Object(map.into_iter().collect()), view)
    }
}

// ============================================================================
// 9. SealReceipt (`rcpt_`, `franken.gym.seal_receipt.v0`, §35.4, AM-44)
// ============================================================================

/// R5 AM-44 registered `N-ADV` adversary budgets (`OPEN-GYM-18`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdvBudgets {
    pub max_time_secs: u64,
    pub max_queries: u64,
    pub max_transcript_bytes: u64,
    pub max_storage_bytes: u64,
}

impl AdvBudgets {
    pub fn validate(&self) -> Result<(), GymError> {
        if self.max_time_secs == 0 || self.max_queries == 0 || self.max_transcript_bytes == 0 || self.max_storage_bytes == 0 {
            return Err(GymError::invalid("adv_budgets", "all AM-44 N-ADV budgets must be > 0"));
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("max_queries".into(), JsonValue::unsigned(self.max_queries)),
            ("max_storage_bytes".into(), JsonValue::unsigned(self.max_storage_bytes)),
            ("max_time_secs".into(), JsonValue::unsigned(self.max_time_secs)),
            ("max_transcript_bytes".into(), JsonValue::unsigned(self.max_transcript_bytes)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "adv_budgets")?;
        no_extra_keys(&map, &["max_queries", "max_storage_bytes", "max_time_secs", "max_transcript_bytes"])?;
        let out = Self {
            max_time_secs: req_u64(&map, "max_time_secs")?,
            max_queries: req_u64(&map, "max_queries")?,
            max_transcript_bytes: req_u64(&map, "max_transcript_bytes")?,
            max_storage_bytes: req_u64(&map, "max_storage_bytes")?,
        };
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealReceipt {
    pub receipt: String,
    pub episode: OpaqueEpisodeId,
    pub campaign: String,
    pub agent_commitment: DigestHex,
    pub committed_at_anchor: String,
    pub seed_commitment: DigestHex,
    pub drawn_at_anchor: String,
    pub truth_commitment: DigestHex,
    pub ensemble_commitment: DigestHex,
    pub member_commitment: DigestHex,
    pub scorer_build: String,
    pub battery_identity: String,
    pub assurance_contracts: Vec<String>,
    pub adv_budgets: Option<AdvBudgets>,
    pub log_root: DigestHex,
    pub score_digest: DigestHex,
    /// Empty/omitted until authorized whole-release retirement.
    pub revealed_seed: Option<String>,
    pub signature: String,
}

impl ClassifiedOutput for SealReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl SealReceipt {
    #[must_use]
    pub fn allows_computational_secrecy_claim(&self) -> bool {
        self.adv_budgets.is_some()
    }

    pub fn canonicalized(&self) -> Result<Self, GymError> {
        validate_prefixed_id(&self.receipt, "rcpt_", "receipt")?;
        validate_prefixed_id(&self.campaign, "cmp_", "campaign")?;
        validate_prefixed_id(&self.committed_at_anchor, "anc_", "committed_at_anchor")?;
        validate_prefixed_id(&self.drawn_at_anchor, "anc_", "drawn_at_anchor")?;
        validate_token(&self.scorer_build, "scorer_build")?;
        validate_token(&self.battery_identity, "battery_identity")?;
        let assurance_contracts =
            canonical_strings_dedup_sorted(&self.assurance_contracts, "assurance_contracts")?;
        if assurance_contracts.is_empty() {
            return Err(GymError::invalid("assurance_contracts", "AM-44 requires declared assurance contracts"));
        }
        if let Some(b) = &self.adv_budgets {
            b.validate()?;
        } else if assurance_contracts.iter().any(|c| c == "computational_secrecy") {
            return Err(GymError::invalid(
                "assurance_contracts",
                "AM-44 forbids computational_secrecy claim when adv_budgets is None",
            ));
        }
        if let Some(rs) = &self.revealed_seed
            && (rs.len() != 64 || !rs.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        {
            return Err(GymError::invalid("revealed_seed", "expected 64 lowercase hex chars"));
        }
        validate_token(&self.signature, "signature")?;
        Ok(Self {
            receipt: self.receipt.clone(),
            episode: self.episode.clone(),
            campaign: self.campaign.clone(),
            agent_commitment: self.agent_commitment.clone(),
            committed_at_anchor: self.committed_at_anchor.clone(),
            seed_commitment: self.seed_commitment.clone(),
            drawn_at_anchor: self.drawn_at_anchor.clone(),
            truth_commitment: self.truth_commitment.clone(),
            ensemble_commitment: self.ensemble_commitment.clone(),
            member_commitment: self.member_commitment.clone(),
            scorer_build: self.scorer_build.clone(),
            battery_identity: self.battery_identity.clone(),
            assurance_contracts,
            adv_budgets: self.adv_budgets.clone(),
            log_root: self.log_root.clone(),
            score_digest: self.score_digest.clone(),
            revealed_seed: self.revealed_seed.clone(),
            signature: self.signature.clone(),
        })
    }

    pub fn to_json_for_view(&self, view: AccessView) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        let mut fields = vec![
            (
                "adv_budgets".into(),
                c.adv_budgets.as_ref().map_or(JsonValue::Null, AdvBudgets::to_json),
            ),
            ("agent_commitment".into(), JsonValue::string(c.agent_commitment.as_str())),
            ("assurance_contracts".into(), str_array_json(&c.assurance_contracts)),
            ("battery_identity".into(), JsonValue::string(&c.battery_identity)),
            ("campaign".into(), JsonValue::string(&c.campaign)),
            ("committed_at_anchor".into(), JsonValue::string(&c.committed_at_anchor)),
            ("drawn_at_anchor".into(), JsonValue::string(&c.drawn_at_anchor)),
            ("ensemble_commitment".into(), JsonValue::string(c.ensemble_commitment.as_str())),
            ("episode".into(), JsonValue::string(c.episode.as_str())),
            ("log_root".into(), JsonValue::string(c.log_root.as_str())),
            ("member_commitment".into(), JsonValue::string(c.member_commitment.as_str())),
            ("receipt".into(), JsonValue::string(&c.receipt)),
            ("schema".into(), JsonValue::string(SCHEMA_SEAL_RECEIPT_V0)),
            ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
            ("score_digest".into(), JsonValue::string(c.score_digest.as_str())),
            ("scorer_build".into(), JsonValue::string(&c.scorer_build)),
            ("seed_commitment".into(), JsonValue::string(c.seed_commitment.as_str())),
            ("signature".into(), JsonValue::string(&c.signature)),
            ("truth_commitment".into(), JsonValue::string(c.truth_commitment.as_str())),
        ];
        if view == AccessView::AuthorizedRetired
            && let Some(rs) = &c.revealed_seed
        {
            fields.push(("revealed_seed".into(), JsonValue::string(rs)));
        }
        let val = JsonValue::Object(fields);
        if view == AccessView::Actor {
            lint_actor_json(&val)?;
        }
        Ok(val)
    }

    pub fn encode_for_view(&self, view: AccessView) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_SEAL_RECEIPT, &self.to_json_for_view(view)?)
    }

    pub fn from_json(v: &JsonValue, view: AccessView) -> Result<Self, GymError> {
        if view == AccessView::Actor {
            lint_actor_json(v)?;
        }
        let map = decode_schema_header(v, SCHEMA_SEAL_RECEIPT_V0)?;
        let revealed_seed = opt_str(&map, "revealed_seed")?;
        if view != AccessView::AuthorizedRetired && revealed_seed.is_some() {
            return Err(GymError::CustodyRequired(
                "revealed_seed cannot appear outside AuthorizedRetired view",
            ));
        }
        let adv_budgets = match map.get("adv_budgets") {
            None | Some(JsonValue::Null) => None,
            Some(bv) => Some(AdvBudgets::from_json(bv)?),
        };
        no_extra_keys(
            &map,
            &[
                "adv_budgets", "agent_commitment", "assurance_contracts", "battery_identity",
                "campaign", "committed_at_anchor", "drawn_at_anchor", "ensemble_commitment",
                "episode", "log_root", "member_commitment", "receipt", "revealed_seed", "schema",
                "schema_version", "score_digest", "scorer_build", "seed_commitment", "signature",
                "truth_commitment",
            ],
        )?;
        let rec = Self {
            receipt: req_str(&map, "receipt")?,
            episode: OpaqueEpisodeId::parse(&req_str(&map, "episode")?)?,
            campaign: req_str(&map, "campaign")?,
            agent_commitment: req_digest(&map, "agent_commitment")?,
            committed_at_anchor: req_str(&map, "committed_at_anchor")?,
            seed_commitment: req_digest(&map, "seed_commitment")?,
            drawn_at_anchor: req_str(&map, "drawn_at_anchor")?,
            truth_commitment: req_digest(&map, "truth_commitment")?,
            ensemble_commitment: req_digest(&map, "ensemble_commitment")?,
            member_commitment: req_digest(&map, "member_commitment")?,
            scorer_build: req_str(&map, "scorer_build")?,
            battery_identity: req_str(&map, "battery_identity")?,
            assurance_contracts: req_str_vec(&map, "assurance_contracts")?,
            adv_budgets,
            log_root: req_digest(&map, "log_root")?,
            score_digest: req_digest(&map, "score_digest")?,
            revealed_seed,
            signature: req_str(&map, "signature")?,
        };
        rec.canonicalized()
    }

    pub fn decode_for_view(bytes: &[u8], view: AccessView) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_SEAL_RECEIPT, SCHEMA_SEAL_RECEIPT_V0)?;
        Self::from_json(&JsonValue::Object(map.into_iter().collect()), view)
    }
}

/// Authorized post-retirement bundle emitted only after whole-release retirement and
/// rights verification (`BD-146` boundary validation).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorizedRetiredBundle {
    pub score_bytes: Vec<u8>,
    pub receipt_bytes: Vec<u8>,
}

/// Enforces `BD-146` boundary validation:
/// - A closed episode with an open sharing-set sibling still has NO opening.
/// - Release of sealed `member`, `seed_openings`, and `revealed_seed` requires whole-release
///   retirement, verified rights, and exact `(campaign, episode)` receipt binding.
pub fn authorize_retired_release(
    receipt: &SealReceipt,
    score: &ScoreRecord,
    all_sharing_siblings_closed: bool,
    rights_verified: bool,
) -> Result<AuthorizedRetiredBundle, GymError> {
    if !all_sharing_siblings_closed {
        return Err(GymError::CustodyRequired(
            "open sharing-set sibling forbids releasing retired openings",
        ));
    }
    if !rights_verified {
        return Err(GymError::CustodyRequired(
            "applicable offline replay rights must be verified before retired release",
        ));
    }
    if receipt.campaign != score.campaign || !score.episode_set.contains(&receipt.episode) {
        return Err(GymError::CustodyRequired(
            "seal receipt does not bind the target score record campaign and episode",
        ));
    }
    Ok(AuthorizedRetiredBundle {
        score_bytes: score.encode_for_view(AccessView::AuthorizedRetired)?,
        receipt_bytes: receipt.encode_for_view(AccessView::AuthorizedRetired)?,
    })
}
