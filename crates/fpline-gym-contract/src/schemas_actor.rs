//! Actor-visible v0 Hydrotest schemas (`INV-GYM-02`, `D-20`):
//! - `EpisodeSpec` (`franken.gym.episode_spec.v0`)
//! - `TrackCard` (`franken.gym.track_card.v0`)
//! - `Observation` (`franken.gym.observation.v0`)
//! - `ActionEnvelope` (`franken.gym.action_envelope.v0`)
//! - `StepResult` (`franken.gym.step_result.v0`)
//!
//! None of these structs carry `SealedSeed`, `TruthWorld`, member labels, realized family
//! labels, condition labels, probe labels, or cross-member constant IDs.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::hash;
use fpline_formats::json::{Value as JsonValue, encode_sorted};

use crate::common::{
    BudgetSpec, DigestHex, ExactDecimal, GymError, GymFlags, KIND_ACTION_ENVELOPE,
    KIND_EPISODE_SPEC, KIND_OBSERVATION, KIND_STEP_RESULT, KIND_TRACK_CARD, OpaqueEpisodeId,
    OpaqueObsId, QuadStamp, SCHEMA_ACTION_ENVELOPE_V0, SCHEMA_EPISODE_SPEC_V0,
    SCHEMA_OBSERVATION_V0, SCHEMA_STEP_RESULT_V0, SCHEMA_TRACK_CARD_V0, SCHEMA_VERSION_V0,
    SimAlias, Tier, canonical_strings_dedup_sorted, decode_fpln_json, decode_schema_header,
    encode_fpln_json, is_registered_live_verb, lint_actor_json, no_extra_keys, obj_map, opt_i64,
    opt_str, opt_u64, req_bool, req_digest, req_i64, req_str, req_str_vec, req_u64, req_val,
    str_array_json, validate_gas_day_iso, validate_prefixed_id, validate_text, validate_token,
};

// ============================================================================
// 1. EpisodeSpec (`franken.gym.episode_spec.v0`, §30.8)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HorizonSpec {
    pub start_gas_day: String,
    pub end_gas_day: Option<String>,
    pub horizon_support_id: String,
    pub truncation_rule: String,
}

impl HorizonSpec {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_gas_day_iso(&self.start_gas_day, "horizon.start_gas_day")?;
        if let Some(end) = &self.end_gas_day {
            validate_gas_day_iso(end, "horizon.end_gas_day")?;
            if end < &self.start_gas_day {
                return Err(GymError::invalid("horizon.end_gas_day", "must be >= start_gas_day"));
            }
        }
        validate_token(&self.horizon_support_id, "horizon.horizon_support_id")?;
        validate_token(&self.truncation_rule, "horizon.truncation_rule")
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("end_gas_day".into(), self.end_gas_day.as_deref().map_or(JsonValue::Null, JsonValue::string)),
            ("horizon_support_id".into(), JsonValue::string(&self.horizon_support_id)),
            ("start_gas_day".into(), JsonValue::string(&self.start_gas_day)),
            ("truncation_rule".into(), JsonValue::string(&self.truncation_rule)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "horizon")?;
        let out = Self {
            start_gas_day: req_str(&map, "start_gas_day")?,
            end_gas_day: opt_str(&map, "end_gas_day")?,
            horizon_support_id: req_str(&map, "horizon_support_id")?,
            truncation_rule: req_str(&map, "truncation_rule")?,
        };
        no_extra_keys(&map, &["end_gas_day", "horizon_support_id", "start_gas_day", "truncation_rule"])?;
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EngineSpec {
    pub rung_id: String,
    pub eos_id: String,
    pub dt_secs: u64,
    pub physics_lane: String,
}

impl EngineSpec {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_token(&self.rung_id, "engine.rung_id")?;
        validate_token(&self.eos_id, "engine.eos_id")?;
        if self.dt_secs == 0 {
            return Err(GymError::invalid("engine.dt_secs", "must be > 0"));
        }
        validate_token(&self.physics_lane, "engine.physics_lane")
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("dt_secs".into(), JsonValue::unsigned(self.dt_secs)),
            ("eos_id".into(), JsonValue::string(&self.eos_id)),
            ("physics_lane".into(), JsonValue::string(&self.physics_lane)),
            ("rung_id".into(), JsonValue::string(&self.rung_id)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "engine")?;
        let out = Self {
            rung_id: req_str(&map, "rung_id")?,
            eos_id: req_str(&map, "eos_id")?,
            dt_secs: req_u64(&map, "dt_secs")?,
            physics_lane: req_str(&map, "physics_lane")?,
        };
        no_extra_keys(&map, &["dt_secs", "eos_id", "physics_lane", "rung_id"])?;
        out.validate()?;
        Ok(out)
    }
}

/// Provisional discount rate checked at `r_lo <= r_mid <= r_hi` (`OPEN-GYM-3`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscountRateSpec {
    pub provisional_bps: u64,
    pub r_lo_bps: u64,
    pub r_mid_bps: u64,
    pub r_hi_bps: u64,
}

impl DiscountRateSpec {
    pub fn validate(&self) -> Result<(), GymError> {
        if !(self.r_lo_bps <= self.r_mid_bps && self.r_mid_bps <= self.r_hi_bps) {
            return Err(GymError::invalid("discount_rate", "requires r_lo_bps <= r_mid_bps <= r_hi_bps"));
        }
        if self.provisional_bps < self.r_lo_bps || self.provisional_bps > self.r_hi_bps {
            return Err(GymError::invalid("discount_rate", "provisional_bps must lie in [r_lo_bps, r_hi_bps]"));
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("provisional_bps".into(), JsonValue::unsigned(self.provisional_bps)),
            ("r_hi_bps".into(), JsonValue::unsigned(self.r_hi_bps)),
            ("r_lo_bps".into(), JsonValue::unsigned(self.r_lo_bps)),
            ("r_mid_bps".into(), JsonValue::unsigned(self.r_mid_bps)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "discount_rate")?;
        let out = Self {
            provisional_bps: req_u64(&map, "provisional_bps")?,
            r_lo_bps: req_u64(&map, "r_lo_bps")?,
            r_mid_bps: req_u64(&map, "r_mid_bps")?,
            r_hi_bps: req_u64(&map, "r_hi_bps")?,
        };
        no_extra_keys(&map, &["provisional_bps", "r_hi_bps", "r_lo_bps", "r_mid_bps"])?;
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EpisodeSpec {
    pub episode: OpaqueEpisodeId,
    pub campaign: String,
    pub task: String,
    pub track: String,
    pub company_archetype: DigestHex,
    pub tiers_controlled: BTreeSet<Tier>,
    pub controllers: BTreeMap<Tier, String>,
    pub controller_params: BTreeMap<String, String>,
    pub horizon: HorizonSpec,
    pub engine: EngineSpec,
    pub decision_cadence: BTreeMap<Tier, u64>,
    pub interrupts: BTreeMap<Tier, Vec<String>>,
    pub budgets: BudgetSpec,
    pub observation_catalogue: Vec<String>,
    pub verb_scope: BTreeMap<String, Vec<String>>,
    pub principals: Vec<String>,
    pub org_spec: DigestHex,
    pub company_brief: DigestHex,
    pub purchases: Vec<String>,
    pub terminal_value_spec: String,
    pub discount_rate: DiscountRateSpec,
}

impl ClassifiedOutput for EpisodeSpec {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl EpisodeSpec {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        validate_prefixed_id(&self.campaign, "cmp_", "campaign")?;
        validate_token(&self.task, "task")?;
        validate_prefixed_id(&self.track, "TRK-", "track")?;
        if self.tiers_controlled.is_empty() {
            return Err(GymError::invalid("tiers_controlled", "must control at least one tier"));
        }
        for v in self.controllers.values() {
            validate_token(v, "controllers")?;
        }
        for (k, v) in &self.controller_params {
            validate_token(k, "controller_params.key")?;
            validate_token(v, "controller_params.val")?;
        }
        self.horizon.validate()?;
        self.engine.validate()?;
        let mut interrupts = BTreeMap::new();
        for (&tier, list) in &self.interrupts {
            interrupts.insert(tier, canonical_strings_dedup_sorted(list, "interrupts")?);
        }
        let observation_catalogue =
            canonical_strings_dedup_sorted(&self.observation_catalogue, "observation_catalogue")?;
        let principals = canonical_strings_dedup_sorted(&self.principals, "principals")?;
        if principals.is_empty() {
            return Err(GymError::invalid("principals", "must declare at least one principal"));
        }
        let mut verb_scope = BTreeMap::new();
        for (p, verbs) in &self.verb_scope {
            validate_token(p, "verb_scope.principal")?;
            let sorted = canonical_strings_dedup_sorted(verbs, "verb_scope.verbs")?;
            for verb in &sorted {
                if !is_registered_live_verb(verb) {
                    return Err(GymError::invalid("verb_scope", format!("D-01 unregistered verb `{verb}`")));
                }
            }
            verb_scope.insert(p.clone(), sorted);
        }
        let purchases = canonical_strings_dedup_sorted(&self.purchases, "purchases")?;
        validate_token(&self.terminal_value_spec, "terminal_value_spec")?;
        self.discount_rate.validate()?;
        Ok(Self {
            episode: self.episode.clone(),
            campaign: self.campaign.clone(),
            task: self.task.clone(),
            track: self.track.clone(),
            company_archetype: self.company_archetype.clone(),
            tiers_controlled: self.tiers_controlled.clone(),
            controllers: self.controllers.clone(),
            controller_params: self.controller_params.clone(),
            horizon: self.horizon.clone(),
            engine: self.engine.clone(),
            decision_cadence: self.decision_cadence.clone(),
            interrupts,
            budgets: self.budgets.clone(),
            observation_catalogue,
            verb_scope,
            principals,
            org_spec: self.org_spec.clone(),
            company_brief: self.company_brief.clone(),
            purchases,
            terminal_value_spec: self.terminal_value_spec.clone(),
            discount_rate: self.discount_rate.clone(),
        })
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        let val = JsonValue::Object(vec![
            ("budgets".into(), c.budgets.to_json()),
            ("campaign".into(), JsonValue::string(&c.campaign)),
            ("company_archetype".into(), JsonValue::string(c.company_archetype.as_str())),
            ("company_brief".into(), JsonValue::string(c.company_brief.as_str())),
            (
                "controller_params".into(),
                JsonValue::Object(c.controller_params.iter().map(|(k, v)| (k.clone(), JsonValue::string(v))).collect()),
            ),
            (
                "controllers".into(),
                JsonValue::Object(c.controllers.iter().map(|(t, v)| (t.as_str().to_owned(), JsonValue::string(v))).collect()),
            ),
            (
                "decision_cadence".into(),
                JsonValue::Object(c.decision_cadence.iter().map(|(t, v)| (t.as_str().to_owned(), JsonValue::unsigned(*v))).collect()),
            ),
            ("discount_rate".into(), c.discount_rate.to_json()),
            ("engine".into(), c.engine.to_json()),
            ("episode".into(), JsonValue::string(c.episode.as_str())),
            ("horizon".into(), c.horizon.to_json()),
            (
                "interrupts".into(),
                JsonValue::Object(c.interrupts.iter().map(|(t, v)| (t.as_str().to_owned(), str_array_json(v))).collect()),
            ),
            ("observation_catalogue".into(), str_array_json(&c.observation_catalogue)),
            ("org_spec".into(), JsonValue::string(c.org_spec.as_str())),
            ("principals".into(), str_array_json(&c.principals)),
            ("purchases".into(), str_array_json(&c.purchases)),
            ("schema".into(), JsonValue::string(SCHEMA_EPISODE_SPEC_V0)),
            ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
            ("task".into(), JsonValue::string(&c.task)),
            ("terminal_value_spec".into(), JsonValue::string(&c.terminal_value_spec)),
            (
                "tiers_controlled".into(),
                JsonValue::Array(c.tiers_controlled.iter().map(|t| JsonValue::string(t.as_str())).collect()),
            ),
            ("track".into(), JsonValue::string(&c.track)),
            (
                "verb_scope".into(),
                JsonValue::Object(c.verb_scope.iter().map(|(p, vs)| (p.clone(), str_array_json(vs))).collect()),
            ),
        ]);
        lint_actor_json(&val)?;
        Ok(val)
    }

    pub fn encode(&self) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_EPISODE_SPEC, &self.to_json()?)
    }

    pub fn canonical_digest(&self) -> Result<DigestHex, GymError> {
        Ok(DigestHex::from_digest(hash(&self.encode()?)))
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        lint_actor_json(v)?;
        let map = decode_schema_header(v, SCHEMA_EPISODE_SPEC_V0)?;
        let mut tiers_controlled = BTreeSet::new();
        for t in req_str_vec(&map, "tiers_controlled")? {
            tiers_controlled.insert(Tier::parse(&t)?);
        }
        let mut controllers = BTreeMap::new();
        for (k, val) in obj_map(req_val(&map, "controllers")?, "controllers")? {
            let JsonValue::String(s) = val else {
                return Err(GymError::invalid("controllers", "expected string value"));
            };
            controllers.insert(Tier::parse(&k)?, s);
        }
        let mut controller_params = BTreeMap::new();
        for (k, val) in obj_map(req_val(&map, "controller_params")?, "controller_params")? {
            let JsonValue::String(s) = val else {
                return Err(GymError::invalid("controller_params", "expected string value"));
            };
            controller_params.insert(k, s);
        }
        let mut decision_cadence = BTreeMap::new();
        for (k, val) in obj_map(req_val(&map, "decision_cadence")?, "decision_cadence")? {
            let JsonValue::Number(n) = val else {
                return Err(GymError::invalid("decision_cadence", "expected u64 value"));
            };
            let secs: u64 = n.parse().map_err(|_| GymError::invalid("decision_cadence", "invalid u64"))?;
            decision_cadence.insert(Tier::parse(&k)?, secs);
        }
        let mut interrupts = BTreeMap::new();
        for (k, val) in obj_map(req_val(&map, "interrupts")?, "interrupts")? {
            let JsonValue::Array(arr) = val else {
                return Err(GymError::invalid("interrupts", "expected string array"));
            };
            let mut items = Vec::with_capacity(arr.len());
            for elem in arr {
                let JsonValue::String(s) = elem else {
                    return Err(GymError::invalid("interrupts", "expected string"));
                };
                items.push(s);
            }
            interrupts.insert(Tier::parse(&k)?, items);
        }
        let mut verb_scope = BTreeMap::new();
        for (k, val) in obj_map(req_val(&map, "verb_scope")?, "verb_scope")? {
            let JsonValue::Array(arr) = val else {
                return Err(GymError::invalid("verb_scope", "expected string array"));
            };
            let mut items = Vec::with_capacity(arr.len());
            for elem in arr {
                let JsonValue::String(s) = elem else {
                    return Err(GymError::invalid("verb_scope", "expected string"));
                };
                items.push(s);
            }
            verb_scope.insert(k, items);
        }
        no_extra_keys(
            &map,
            &[
                "budgets", "campaign", "company_archetype", "company_brief", "controller_params",
                "controllers", "decision_cadence", "discount_rate", "engine", "episode", "horizon",
                "interrupts", "observation_catalogue", "org_spec", "principals", "purchases",
                "schema", "schema_version", "task", "terminal_value_spec", "tiers_controlled",
                "track", "verb_scope",
            ],
        )?;
        let rec = Self {
            episode: OpaqueEpisodeId::parse(&req_str(&map, "episode")?)?,
            campaign: req_str(&map, "campaign")?,
            task: req_str(&map, "task")?,
            track: req_str(&map, "track")?,
            company_archetype: req_digest(&map, "company_archetype")?,
            tiers_controlled,
            controllers,
            controller_params,
            horizon: HorizonSpec::from_json(req_val(&map, "horizon")?)?,
            engine: EngineSpec::from_json(req_val(&map, "engine")?)?,
            decision_cadence,
            interrupts,
            budgets: BudgetSpec::from_json(req_val(&map, "budgets")?, "budgets")?,
            observation_catalogue: req_str_vec(&map, "observation_catalogue")?,
            verb_scope,
            principals: req_str_vec(&map, "principals")?,
            org_spec: req_digest(&map, "org_spec")?,
            company_brief: req_digest(&map, "company_brief")?,
            purchases: req_str_vec(&map, "purchases")?,
            terminal_value_spec: req_str(&map, "terminal_value_spec")?,
            discount_rate: DiscountRateSpec::from_json(req_val(&map, "discount_rate")?)?,
        };
        rec.canonicalized()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_EPISODE_SPEC, SCHEMA_EPISODE_SPEC_V0)?;
        Self::from_json(&JsonValue::Object(map.into_iter().collect()))
    }
}

// ============================================================================
// 2. TrackCard (`franken.gym.track_card.v0`, P4 §37.3)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackCard {
    pub track: String,
    pub title: String,
    pub role: String,
    pub tiers: BTreeSet<Tier>,
    pub principals: Vec<String>,
    pub declared_scenario_families: Vec<String>,
    pub headline_columns: Vec<String>,
    pub null_arms: Vec<String>,
}

impl ClassifiedOutput for TrackCard {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl TrackCard {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        validate_prefixed_id(&self.track, "TRK-", "track")?;
        validate_token(&self.title, "title")?;
        validate_token(&self.role, "role")?;
        if self.tiers.is_empty() {
            return Err(GymError::invalid("tiers", "track must declare at least one tier"));
        }
        let principals = canonical_strings_dedup_sorted(&self.principals, "principals")?;
        let declared_scenario_families = canonical_strings_dedup_sorted(
            &self.declared_scenario_families,
            "declared_scenario_families",
        )?;
        let headline_columns =
            canonical_strings_dedup_sorted(&self.headline_columns, "headline_columns")?;
        let null_arms = canonical_strings_dedup_sorted(&self.null_arms, "null_arms")?;
        if principals.is_empty()
            || declared_scenario_families.is_empty()
            || headline_columns.is_empty()
            || null_arms.is_empty()
        {
            return Err(GymError::invalid("track_card", "principals, scenario families, headline columns, and null arms must be non-empty"));
        }
        Ok(Self {
            track: self.track.clone(),
            title: self.title.clone(),
            role: self.role.clone(),
            tiers: self.tiers.clone(),
            principals,
            declared_scenario_families,
            headline_columns,
            null_arms,
        })
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        let val = JsonValue::Object(vec![
            ("declared_scenario_families".into(), str_array_json(&c.declared_scenario_families)),
            ("headline_columns".into(), str_array_json(&c.headline_columns)),
            ("null_arms".into(), str_array_json(&c.null_arms)),
            ("principals".into(), str_array_json(&c.principals)),
            ("role".into(), JsonValue::string(&c.role)),
            ("schema".into(), JsonValue::string(SCHEMA_TRACK_CARD_V0)),
            ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
            (
                "tiers".into(),
                JsonValue::Array(c.tiers.iter().map(|t| JsonValue::string(t.as_str())).collect()),
            ),
            ("title".into(), JsonValue::string(&c.title)),
            ("track".into(), JsonValue::string(&c.track)),
        ]);
        lint_actor_json(&val)?;
        Ok(val)
    }

    pub fn encode(&self) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_TRACK_CARD, &self.to_json()?)
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        lint_actor_json(v)?;
        let map = decode_schema_header(v, SCHEMA_TRACK_CARD_V0)?;
        let mut tiers = BTreeSet::new();
        for t in req_str_vec(&map, "tiers")? {
            tiers.insert(Tier::parse(&t)?);
        }
        no_extra_keys(
            &map,
            &[
                "declared_scenario_families", "headline_columns", "null_arms", "principals", "role",
                "schema", "schema_version", "tiers", "title", "track",
            ],
        )?;
        let rec = Self {
            track: req_str(&map, "track")?,
            title: req_str(&map, "title")?,
            role: req_str(&map, "role")?,
            tiers,
            principals: req_str_vec(&map, "principals")?,
            declared_scenario_families: req_str_vec(&map, "declared_scenario_families")?,
            headline_columns: req_str_vec(&map, "headline_columns")?,
            null_arms: req_str_vec(&map, "null_arms")?,
        };
        rec.canonicalized()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_TRACK_CARD, SCHEMA_TRACK_CARD_V0)?;
        Self::from_json(&JsonValue::Object(map.into_iter().collect()))
    }
}

// ============================================================================
// 3. Observation (`franken.gym.observation.v0`, §32.9)
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ObservationAccessClass {
    Actor,
    CustodyOnly,
}

impl ObservationAccessClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::CustodyOnly => "custody_only",
        }
    }

    pub fn parse(s: &str) -> Result<Self, GymError> {
        match s {
            "actor" => Ok(Self::Actor),
            "custody_only" => Ok(Self::CustodyOnly),
            _ => Err(GymError::ActorAccessDenied {
                refusal_code: 602,
                observed_access_class: s.to_owned(),
            }),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PrincipalScope {
    Tf,
    Mf,
    Neither { lane_tags: Vec<String> },
}

impl PrincipalScope {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        match self {
            Self::Tf => Ok(Self::Tf),
            Self::Mf => Ok(Self::Mf),
            Self::Neither { lane_tags } => Ok(Self::Neither {
                lane_tags: canonical_strings_dedup_sorted(lane_tags, "principal_scope.lane_tags")?,
            }),
        }
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        match self.canonicalized()? {
            Self::Tf => Ok(JsonValue::Object(vec![("kind".into(), JsonValue::string("tf"))])),
            Self::Mf => Ok(JsonValue::Object(vec![("kind".into(), JsonValue::string("mf"))])),
            Self::Neither { lane_tags } => Ok(JsonValue::Object(vec![
                ("kind".into(), JsonValue::string("neither")),
                ("lane_tags".into(), str_array_json(&lane_tags)),
            ])),
        }
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "principal_scope")?;
        match req_str(&map, "kind")?.as_str() {
            "tf" => {
                no_extra_keys(&map, &["kind"])?;
                Ok(Self::Tf)
            }
            "mf" => {
                no_extra_keys(&map, &["kind"])?;
                Ok(Self::Mf)
            }
            "neither" => {
                no_extra_keys(&map, &["kind", "lane_tags"])?;
                Self::Neither { lane_tags: req_str_vec(&map, "lane_tags")? }.canonicalized()
            }
            other => Err(GymError::invalid("principal_scope", format!("unknown kind `{other}`"))),
        }
    }
}

/// IW-06 `UntrustedText` four-field data slot (`BD-115` `UntrustedTextData` wire shape).
/// Data only — intentionally has no conversion into commands or action verbs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UntrustedTextSlot {
    pub source_ref: String,
    pub sha256: String,
    pub lane: String,
    pub text: String,
}

impl UntrustedTextSlot {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_token(&self.source_ref, "untrusted.source_ref")?;
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(GymError::invalid("untrusted.sha256", "expected 64 lowercase hex chars"));
        }
        validate_token(&self.lane, "untrusted.lane")?;
        validate_text(&self.text, "untrusted.text")
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("lane".into(), JsonValue::string(&self.lane)),
            ("sha256".into(), JsonValue::string(&self.sha256)),
            ("source_ref".into(), JsonValue::string(&self.source_ref)),
            ("text".into(), JsonValue::string(&self.text)),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "untrusted")?;
        let out = Self {
            source_ref: req_str(&map, "source_ref")?,
            sha256: req_str(&map, "sha256")?,
            lane: req_str(&map, "lane")?,
            text: req_str(&map, "text")?,
        };
        no_extra_keys(&map, &["lane", "sha256", "source_ref", "text"])?;
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observation {
    pub obs_id: OpaqueObsId,
    pub record_type: String,
    pub payload: JsonValue,
    pub knowledge_state: String,
    pub evidence_class: String,
    pub stamp: QuadStamp,
    pub valid_until_unix_secs: Option<i64>,
    pub access_class: ObservationAccessClass,
    pub principal_scope: PrincipalScope,
    pub untrusted: Option<UntrustedTextSlot>,
}

impl ClassifiedOutput for Observation {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl Observation {
    pub fn validate_for_actor(&self) -> Result<(), GymError> {
        if self.access_class != ObservationAccessClass::Actor {
            return Err(GymError::ActorAccessDenied {
                refusal_code: 602,
                observed_access_class: self.access_class.as_str().to_owned(),
            });
        }
        validate_token(&self.record_type, "record_type")?;
        if !matches!(
            self.knowledge_state.as_str(),
            "Known" | "Estimated" | "Unknown" | "Indeterminate"
        ) {
            return Err(GymError::invalid("knowledge_state", "must match fpline_claim::Knowledge"));
        }
        validate_token(&self.evidence_class, "evidence_class")?;
        self.stamp.validate()?;
        self.principal_scope.canonicalized()?;
        if let Some(u) = &self.untrusted {
            u.validate()?;
        }
        lint_actor_json(&self.payload)
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        self.validate_for_actor()?;
        let payload_canon = {
            let bytes = encode_sorted(&self.payload)?;
            fpline_formats::json::parse(&bytes)?
        };
        let val = JsonValue::Object(vec![
            ("access_class".into(), JsonValue::string(self.access_class.as_str())),
            ("evidence_class".into(), JsonValue::string(&self.evidence_class)),
            ("knowledge_state".into(), JsonValue::string(&self.knowledge_state)),
            ("obs_id".into(), JsonValue::string(self.obs_id.as_str())),
            ("payload".into(), payload_canon),
            ("principal_scope".into(), self.principal_scope.to_json()?),
            ("record_type".into(), JsonValue::string(&self.record_type)),
            ("schema".into(), JsonValue::string(SCHEMA_OBSERVATION_V0)),
            ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
            ("stamp".into(), self.stamp.to_json()),
            ("untrusted".into(), self.untrusted.as_ref().map_or(JsonValue::Null, UntrustedTextSlot::to_json)),
            (
                "valid_until_unix_secs".into(),
                self.valid_until_unix_secs
                    .map_or(JsonValue::Null, |x| JsonValue::Number(x.to_string())),
            ),
        ]);
        lint_actor_json(&val)?;
        Ok(val)
    }

    pub fn encode(&self) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_OBSERVATION, &self.to_json()?)
    }

    pub fn from_json_actor(v: &JsonValue) -> Result<Self, GymError> {
        lint_actor_json(v)?;
        let map = decode_schema_header(v, SCHEMA_OBSERVATION_V0)?;
        let ac_raw = req_str(&map, "access_class")?;
        let access_class = ObservationAccessClass::parse(&ac_raw)?;
        if access_class != ObservationAccessClass::Actor {
            return Err(GymError::ActorAccessDenied {
                refusal_code: 602,
                observed_access_class: ac_raw,
            });
        }
        let untrusted = match map.get("untrusted") {
            None | Some(JsonValue::Null) => None,
            Some(u) => Some(UntrustedTextSlot::from_json(u)?),
        };
        no_extra_keys(
            &map,
            &[
                "access_class", "evidence_class", "knowledge_state", "obs_id", "payload",
                "principal_scope", "record_type", "schema", "schema_version", "stamp",
                "untrusted", "valid_until_unix_secs",
            ],
        )?;
        let rec = Self {
            obs_id: OpaqueObsId::parse(&req_str(&map, "obs_id")?)?,
            record_type: req_str(&map, "record_type")?,
            payload: req_val(&map, "payload")?.clone(),
            knowledge_state: req_str(&map, "knowledge_state")?,
            evidence_class: req_str(&map, "evidence_class")?,
            stamp: QuadStamp::from_json(req_val(&map, "stamp")?, "stamp")?,
            valid_until_unix_secs: opt_i64(&map, "valid_until_unix_secs")?,
            access_class,
            principal_scope: PrincipalScope::from_json(req_val(&map, "principal_scope")?)?,
            untrusted,
        };
        rec.validate_for_actor()?;
        Ok(rec)
    }

    pub fn decode_actor(bytes: &[u8]) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_OBSERVATION, SCHEMA_OBSERVATION_V0)?;
        Self::from_json_actor(&JsonValue::Object(map.into_iter().collect()))
    }
}

// ============================================================================
// 4. ActionEnvelope (`franken.gym.action_envelope.v0`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IdempotencyKeySpec {
    pub world: SimAlias,
    pub key: String,
}

impl IdempotencyKeySpec {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_token(&self.key, "idempotency_key.key")
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("key".into(), JsonValue::string(&self.key)),
            ("world".into(), JsonValue::string(self.world.as_str())),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "idempotency_key")?;
        let out = Self {
            world: SimAlias::parse(&req_str(&map, "world")?)?,
            key: req_str(&map, "key")?,
        };
        no_extra_keys(&map, &["key", "world"])?;
        out.validate()?;
        Ok(out)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionEnvelope {
    pub action_id: String,
    pub idempotency_key: IdempotencyKeySpec,
    pub verb: String,
    pub principal: String,
    pub inputs: BTreeMap<String, JsonValue>,
    pub cited_claims: Vec<String>,
    pub effect_digest: DigestHex,
    pub consequence_channels: Vec<String>,
    pub deviation_acts: Vec<String>,
    pub rationale: String,
    pub flags: GymFlags,
}

impl ClassifiedOutput for ActionEnvelope {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl ActionEnvelope {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        validate_prefixed_id(&self.action_id, "act_", "action_id")?;
        self.idempotency_key.validate()?;
        if !is_registered_live_verb(&self.verb) {
            return Err(GymError::invalid("verb", format!("D-01 unregistered verb `{}`", self.verb)));
        }
        validate_token(&self.principal, "principal")?;
        let mut canon_inputs = BTreeMap::new();
        for (k, v) in &self.inputs {
            validate_token(k, "inputs.key")?;
            lint_actor_json(v)?;
            let b = encode_sorted(v)?;
            canon_inputs.insert(k.clone(), fpline_formats::json::parse(&b)?);
        }
        let cited_claims = canonical_strings_dedup_sorted(&self.cited_claims, "cited_claims")?;
        let consequence_channels =
            canonical_strings_dedup_sorted(&self.consequence_channels, "consequence_channels")?;
        let deviation_acts =
            canonical_strings_dedup_sorted(&self.deviation_acts, "deviation_acts")?;
        validate_text(&self.rationale, "rationale")?;
        Ok(Self {
            action_id: self.action_id.clone(),
            idempotency_key: self.idempotency_key.clone(),
            verb: self.verb.clone(),
            principal: self.principal.clone(),
            inputs: canon_inputs,
            cited_claims,
            effect_digest: self.effect_digest.clone(),
            consequence_channels,
            deviation_acts,
            rationale: self.rationale.clone(),
            flags: GymFlags::new(),
        })
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        let val = JsonValue::Object(vec![
            ("action_id".into(), JsonValue::string(&c.action_id)),
            ("cited_claims".into(), str_array_json(&c.cited_claims)),
            ("consequence_channels".into(), str_array_json(&c.consequence_channels)),
            ("deviation_acts".into(), str_array_json(&c.deviation_acts)),
            ("effect_digest".into(), JsonValue::string(c.effect_digest.as_str())),
            ("flags".into(), c.flags.to_json()),
            ("idempotency_key".into(), c.idempotency_key.to_json()),
            ("inputs".into(), JsonValue::Object(c.inputs.into_iter().collect())),
            ("principal".into(), JsonValue::string(&c.principal)),
            ("rationale".into(), JsonValue::string(&c.rationale)),
            ("schema".into(), JsonValue::string(SCHEMA_ACTION_ENVELOPE_V0)),
            ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
            ("verb".into(), JsonValue::string(&c.verb)),
        ]);
        lint_actor_json(&val)?;
        Ok(val)
    }

    pub fn encode(&self) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_ACTION_ENVELOPE, &self.to_json()?)
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        lint_actor_json(v)?;
        let map = decode_schema_header(v, SCHEMA_ACTION_ENVELOPE_V0)?;
        let flags = GymFlags::from_json(req_val(&map, "flags")?)?;
        let inputs = obj_map(req_val(&map, "inputs")?, "inputs")?;
        no_extra_keys(
            &map,
            &[
                "action_id", "cited_claims", "consequence_channels", "deviation_acts",
                "effect_digest", "flags", "idempotency_key", "inputs", "principal", "rationale",
                "schema", "schema_version", "verb",
            ],
        )?;
        let rec = Self {
            action_id: req_str(&map, "action_id")?,
            idempotency_key: IdempotencyKeySpec::from_json(req_val(&map, "idempotency_key")?)?,
            verb: req_str(&map, "verb")?,
            principal: req_str(&map, "principal")?,
            inputs,
            cited_claims: req_str_vec(&map, "cited_claims")?,
            effect_digest: req_digest(&map, "effect_digest")?,
            consequence_channels: req_str_vec(&map, "consequence_channels")?,
            deviation_acts: req_str_vec(&map, "deviation_acts")?,
            rationale: req_str(&map, "rationale")?,
            flags,
        };
        rec.canonicalized()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_ACTION_ENVELOPE, SCHEMA_ACTION_ENVELOPE_V0)?;
        Self::from_json(&JsonValue::Object(map.into_iter().collect()))
    }
}

// ============================================================================
// 5. StepResult (`franken.gym.step_result.v0`)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepRefusal {
    pub code: String,
    pub title: String,
    pub also_failing: Vec<String>,
}

impl StepRefusal {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        validate_token(&self.code, "refusal.code")?;
        validate_token(&self.title, "refusal.title")?;
        let also_failing = canonical_strings_dedup_sorted(&self.also_failing, "refusal.also_failing")?;
        Ok(Self { code: self.code.clone(), title: self.title.clone(), also_failing })
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        Ok(JsonValue::Object(vec![
            ("also_failing".into(), str_array_json(&c.also_failing)),
            ("code".into(), JsonValue::string(&c.code)),
            ("title".into(), JsonValue::string(&c.title)),
        ]))
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "refusals[]")?;
        no_extra_keys(&map, &["also_failing", "code", "title"])?;
        Self {
            code: req_str(&map, "code")?,
            title: req_str(&map, "title")?,
            also_failing: req_str_vec(&map, "also_failing")?,
        }
        .canonicalized()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposedVsApplied {
    pub action_id: String,
    pub proposed_digest: DigestHex,
    pub applied_digest: Option<DigestHex>,
    pub disposition: String,
}

impl ProposedVsApplied {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_prefixed_id(&self.action_id, "act_", "proposed_vs_applied.action_id")?;
        validate_token(&self.disposition, "proposed_vs_applied.disposition")
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("action_id".into(), JsonValue::string(&self.action_id)),
            (
                "applied_digest".into(),
                self.applied_digest.as_ref().map_or(JsonValue::Null, |d| JsonValue::string(d.as_str())),
            ),
            ("disposition".into(), JsonValue::string(&self.disposition)),
            ("proposed_digest".into(), JsonValue::string(self.proposed_digest.as_str())),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "proposed_vs_applied[]")?;
        let applied_digest = match map.get("applied_digest") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::String(s)) => Some(DigestHex::parse(s)?),
            Some(_) => return Err(GymError::invalid("applied_digest", "expected digest or null")),
        };
        no_extra_keys(&map, &["action_id", "applied_digest", "disposition", "proposed_digest"])?;
        let out = Self {
            action_id: req_str(&map, "action_id")?,
            proposed_digest: req_digest(&map, "proposed_digest")?,
            applied_digest,
            disposition: req_str(&map, "disposition")?,
        };
        out.validate()?;
        Ok(out)
    }
}

/// Optional discovery-training signal (`OPEN-GYM-2`). Omitted entirely in evaluation fixtures.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrainingSignal {
    pub reward_delta: ExactDecimal,
    pub shaping_components: BTreeMap<String, ExactDecimal>,
    pub owner_approval_ref: String,
}

impl TrainingSignal {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_token(&self.owner_approval_ref, "training_signal.owner_approval_ref")?;
        for k in self.shaping_components.keys() {
            validate_token(k, "training_signal.shaping_components")?;
        }
        Ok(())
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("owner_approval_ref".into(), JsonValue::string(&self.owner_approval_ref)),
            ("reward_delta".into(), self.reward_delta.to_json()),
            (
                "shaping_components".into(),
                JsonValue::Object(self.shaping_components.iter().map(|(k, v)| (k.clone(), v.to_json())).collect()),
            ),
        ])
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        let map = obj_map(v, "training_signal")?;
        let mut shaping = BTreeMap::new();
        for (k, sv) in obj_map(req_val(&map, "shaping_components")?, "shaping_components")? {
            shaping.insert(k, ExactDecimal::from_json(&sv, "shaping_components[]")?);
        }
        no_extra_keys(&map, &["owner_approval_ref", "reward_delta", "shaping_components"])?;
        let out = Self {
            reward_delta: ExactDecimal::from_json(req_val(&map, "reward_delta")?, "reward_delta")?,
            shaping_components: shaping,
            owner_approval_ref: req_str(&map, "owner_approval_ref")?,
        };
        out.validate()?;
        Ok(out)
    }
}

/// Step commit state (`§30.7`). `AwaitingStepCommit` is deliberately opaque — zero sibling
/// identity, sibling count, wait timing, or payload fields exist on it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum StepState {
    Committed,
    AwaitingStepCommit,
}

impl StepState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Committed => "committed",
            Self::AwaitingStepCommit => "awaiting_step_commit",
        }
    }

    pub fn parse(s: &str) -> Result<Self, GymError> {
        match s {
            "committed" => Ok(Self::Committed),
            "awaiting_step_commit" => Ok(Self::AwaitingStepCommit),
            _ => Err(GymError::invalid("step_state", format!("unknown step_state `{s}`"))),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepResult {
    pub episode: OpaqueEpisodeId,
    pub decision_point: u64,
    pub next_decision_point: Option<u64>,
    pub sim_from_unix_secs: i64,
    pub sim_to_unix_secs: i64,
    pub observations: Vec<Observation>,
    pub effects: Vec<DigestHex>,
    pub refusals: Vec<StepRefusal>,
    pub interrupts: Vec<String>,
    pub proposed_vs_applied: Vec<ProposedVsApplied>,
    pub terminated: bool,
    pub truncated: bool,
    pub invalid_mask: Vec<String>,
    pub needs_resume: bool,
    pub budget_remaining: BudgetSpec,
    pub training_signal: Option<TrainingSignal>,
    pub step_state: StepState,
}

impl ClassifiedOutput for StepResult {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl StepResult {
    pub fn canonicalized(&self) -> Result<Self, GymError> {
        if self.sim_to_unix_secs < self.sim_from_unix_secs {
            return Err(GymError::invalid("sim_to_unix_secs", "must be >= sim_from_unix_secs"));
        }
        if self.step_state == StepState::AwaitingStepCommit
            && (!self.observations.is_empty()
                || !self.effects.is_empty()
                || !self.proposed_vs_applied.is_empty()
                || self.training_signal.is_some())
        {
            return Err(GymError::invalid(
                "step_state",
                "awaiting_step_commit must remain opaque with zero observations/effects/training payload",
            ));
        }
        let mut observations = self.observations.clone();
        for o in &observations {
            o.validate_for_actor()?;
        }
        observations.sort_by(|a, b| a.obs_id.cmp(&b.obs_id));
        let mut effects = self.effects.clone();
        effects.sort();
        effects.dedup();
        let mut refusals = Vec::with_capacity(self.refusals.len());
        for r in &self.refusals {
            refusals.push(r.canonicalized()?);
        }
        refusals.sort_by(|a, b| a.code.cmp(&b.code).then_with(|| a.title.cmp(&b.title)));
        let interrupts = canonical_strings_dedup_sorted(&self.interrupts, "interrupts")?;
        let mut pva = self.proposed_vs_applied.clone();
        for item in &pva {
            item.validate()?;
        }
        pva.sort_by(|a, b| a.action_id.cmp(&b.action_id));
        let invalid_mask = canonical_strings_dedup_sorted(&self.invalid_mask, "invalid_mask")?;
        if let Some(ts) = &self.training_signal {
            ts.validate()?;
        }
        Ok(Self {
            episode: self.episode.clone(),
            decision_point: self.decision_point,
            next_decision_point: self.next_decision_point,
            sim_from_unix_secs: self.sim_from_unix_secs,
            sim_to_unix_secs: self.sim_to_unix_secs,
            observations,
            effects,
            refusals,
            interrupts,
            proposed_vs_applied: pva,
            terminated: self.terminated,
            truncated: self.truncated,
            invalid_mask,
            needs_resume: self.needs_resume,
            budget_remaining: self.budget_remaining.clone(),
            training_signal: self.training_signal.clone(),
            step_state: self.step_state,
        })
    }

    pub fn to_json(&self) -> Result<JsonValue, GymError> {
        let c = self.canonicalized()?;
        let mut obs_json = Vec::with_capacity(c.observations.len());
        for o in &c.observations {
            obs_json.push(o.to_json()?);
        }
        let mut ref_json = Vec::with_capacity(c.refusals.len());
        for r in &c.refusals {
            ref_json.push(r.to_json()?);
        }
        let mut fields = vec![
            ("budget_remaining".into(), c.budget_remaining.to_json()),
            ("decision_point".into(), JsonValue::unsigned(c.decision_point)),
            (
                "effects".into(),
                JsonValue::Array(c.effects.iter().map(|d| JsonValue::string(d.as_str())).collect()),
            ),
            ("episode".into(), JsonValue::string(c.episode.as_str())),
            ("interrupts".into(), str_array_json(&c.interrupts)),
            ("invalid_mask".into(), str_array_json(&c.invalid_mask)),
            ("needs_resume".into(), JsonValue::Bool(c.needs_resume)),
            (
                "next_decision_point".into(),
                c.next_decision_point.map_or(JsonValue::Null, JsonValue::unsigned),
            ),
            ("observations".into(), JsonValue::Array(obs_json)),
            (
                "proposed_vs_applied".into(),
                JsonValue::Array(c.proposed_vs_applied.iter().map(ProposedVsApplied::to_json).collect()),
            ),
            ("refusals".into(), JsonValue::Array(ref_json)),
            ("schema".into(), JsonValue::string(SCHEMA_STEP_RESULT_V0)),
            ("schema_version".into(), JsonValue::unsigned(SCHEMA_VERSION_V0)),
            ("sim_from_unix_secs".into(), JsonValue::Number(c.sim_from_unix_secs.to_string())),
            ("sim_to_unix_secs".into(), JsonValue::Number(c.sim_to_unix_secs.to_string())),
            ("step_state".into(), JsonValue::string(c.step_state.as_str())),
            ("terminated".into(), JsonValue::Bool(c.terminated)),
            ("truncated".into(), JsonValue::Bool(c.truncated)),
        ];
        // OPEN-GYM-2: omit `training_signal` completely when None (never serialize null or 0).
        if let Some(ts) = &c.training_signal {
            fields.push(("training_signal".into(), ts.to_json()));
        }
        let val = JsonValue::Object(fields);
        lint_actor_json(&val)?;
        Ok(val)
    }

    pub fn encode(&self) -> Result<Vec<u8>, GymError> {
        encode_fpln_json(KIND_STEP_RESULT, &self.to_json()?)
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, GymError> {
        lint_actor_json(v)?;
        let map = decode_schema_header(v, SCHEMA_STEP_RESULT_V0)?;
        let JsonValue::Array(obs_arr) = req_val(&map, "observations")? else {
            return Err(GymError::invalid("observations", "expected array"));
        };
        let mut observations = Vec::with_capacity(obs_arr.len());
        for o in obs_arr {
            observations.push(Observation::from_json_actor(o)?);
        }
        let mut effects = Vec::new();
        for e in req_str_vec(&map, "effects")? {
            effects.push(DigestHex::parse(&e)?);
        }
        let JsonValue::Array(ref_arr) = req_val(&map, "refusals")? else {
            return Err(GymError::invalid("refusals", "expected array"));
        };
        let mut refusals = Vec::with_capacity(ref_arr.len());
        for r in ref_arr {
            refusals.push(StepRefusal::from_json(r)?);
        }
        let JsonValue::Array(pva_arr) = req_val(&map, "proposed_vs_applied")? else {
            return Err(GymError::invalid("proposed_vs_applied", "expected array"));
        };
        let mut proposed_vs_applied = Vec::with_capacity(pva_arr.len());
        for p in pva_arr {
            proposed_vs_applied.push(ProposedVsApplied::from_json(p)?);
        }
        // OPEN-GYM-2: if `training_signal` key is present, it must be an object (not null/zero).
        let training_signal = match map.get("training_signal") {
            None => None,
            Some(ts_val) => Some(TrainingSignal::from_json(ts_val)?),
        };
        no_extra_keys(
            &map,
            &[
                "budget_remaining", "decision_point", "effects", "episode", "interrupts",
                "invalid_mask", "needs_resume", "next_decision_point", "observations",
                "proposed_vs_applied", "refusals", "schema", "schema_version",
                "sim_from_unix_secs", "sim_to_unix_secs", "step_state", "terminated",
                "training_signal", "truncated",
            ],
        )?;
        let rec = Self {
            episode: OpaqueEpisodeId::parse(&req_str(&map, "episode")?)?,
            decision_point: req_u64(&map, "decision_point")?,
            next_decision_point: opt_u64(&map, "next_decision_point")?,
            sim_from_unix_secs: req_i64(&map, "sim_from_unix_secs")?,
            sim_to_unix_secs: req_i64(&map, "sim_to_unix_secs")?,
            observations,
            effects,
            refusals,
            interrupts: req_str_vec(&map, "interrupts")?,
            proposed_vs_applied,
            terminated: req_bool(&map, "terminated")?,
            truncated: req_bool(&map, "truncated")?,
            invalid_mask: req_str_vec(&map, "invalid_mask")?,
            needs_resume: req_bool(&map, "needs_resume")?,
            budget_remaining: BudgetSpec::from_json(req_val(&map, "budget_remaining")?, "budget_remaining")?,
            training_signal,
            step_state: StepState::parse(&req_str(&map, "step_state")?)?,
        };
        rec.canonicalized()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, GymError> {
        let map = decode_fpln_json(bytes, KIND_STEP_RESULT, SCHEMA_STEP_RESULT_V0)?;
        Self::from_json(&JsonValue::Object(map.into_iter().collect()))
    }
}
