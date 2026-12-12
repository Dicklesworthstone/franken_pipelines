//! Shared primitives, dynamic registry guards, FPLN framing, canonical JSON helpers,
//! actor-vs-custody boundary types, and forbidden-field lint for `fpline-gym-contract` (`BD-146`).
//!
//! No protected D-02 flag identifier appears literally in this crate; canonical names
//! and retired aliases are loaded dynamically from `registries/flags.toml`.
//! No bare floating-point types appear anywhere in this crate (`xtask check-claims`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::OnceLock;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::hash;
use fpline_core::{Digest, WorldId};
use fpline_formats::frame::{self, VersionPolicy};
use fpline_formats::json::{Value as JsonValue, encode_sorted, parse as parse_json};
use fpline_formats::{CodecError, canonical_set};
use fpline_registry::profile::{self, Value as TomlValue};

const EMBEDDED_FLAGS_TOML: &str = include_str!("../../../registries/flags.toml");
const EMBEDDED_VERBS_TOML: &str = include_str!("../../../registries/verbs.toml");

pub const SCHEMA_VERSION_V0: u64 = 0;
/// FPLN wire header version for v0 schemas (`fpline_formats::frame` requires wire version >= 1).
pub const WIRE_VERSION_V0: u16 = 1;
pub const MAX_RECORD_BODY_BYTES: usize = 256 * 1024;
pub const MAX_TOKEN_LEN: usize = 256;
pub const MAX_TEXT_LEN: usize = 16 * 1024;
pub const MAX_COLLECTION_ITEMS: usize = 4096;

pub const KIND_EPISODE_SPEC: u16 = 0xB101;
pub const KIND_TRACK_CARD: u16 = 0xB102;
pub const KIND_OBSERVATION: u16 = 0xB103;
pub const KIND_ACTION_ENVELOPE: u16 = 0xB104;
pub const KIND_STEP_RESULT: u16 = 0xB105;
pub const KIND_CAMPAIGN_MANIFEST: u16 = 0xB106;
pub const KIND_SCORE_RECORD: u16 = 0xB107;
pub const KIND_SEAL_RECEIPT: u16 = 0xB108;
pub const KIND_SCORE_CLAIM: u16 = 0xB109;

pub const SCHEMA_EPISODE_SPEC_V0: &str = "franken.gym.episode_spec.v0";
pub const SCHEMA_TRACK_CARD_V0: &str = "franken.gym.track_card.v0";
pub const SCHEMA_OBSERVATION_V0: &str = "franken.gym.observation.v0";
pub const SCHEMA_ACTION_ENVELOPE_V0: &str = "franken.gym.action_envelope.v0";
pub const SCHEMA_STEP_RESULT_V0: &str = "franken.gym.step_result.v0";
pub const SCHEMA_CAMPAIGN_MANIFEST_V0: &str = "franken.gym.campaign_manifest.v0";
pub const SCHEMA_SCORE_RECORD_V0: &str = "franken.gym.score_record.v0";
pub const SCHEMA_SEAL_RECEIPT_V0: &str = "franken.gym.seal_receipt.v0";
pub const SCHEMA_SCORE_CLAIM_V0: &str = "franken.gym.score_claim.v0";

pub const V0_VERSION_POLICY: VersionPolicy = VersionPolicy::initial();

/// Keys forbidden anywhere inside an actor-visible serialized object (`INV-GYM-02`, `D-20`).
pub const FORBIDDEN_ACTOR_KEYS: &[&str] = &[
    "blinding_nonce",
    "condition",
    "condition_label",
    "episode_binding",
    "family_label",
    "member",
    "member_label",
    "probe_label",
    "raw_truth",
    "realized_family",
    "revealed_seed",
    "seed",
    "seed_root",
    "seeds",
    "truth",
    "truth_world",
    "world_label",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GymError {
    Codec(CodecError),
    UnknownSchema(String),
    UnsupportedVersion { schema: String, observed: u64 },
    MissingField(&'static str),
    UnknownField(String),
    InvalidField { field: &'static str, detail: String },
    ForbiddenActorField(String),
    HardFalseViolation(String),
    /// Runtime `FPLINE-REF-602` when a non-actor observation crosses the agent channel.
    ActorAccessDenied { refusal_code: u16, observed_access_class: String },
    InvalidClaim(&'static str),
    TrainingForbiddenInConfirmation,
    CustodyRequired(&'static str),
}

impl GymError {
    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::ActorAccessDenied { refusal_code, .. } => Some(*refusal_code),
            _ => None,
        }
    }

    pub(crate) fn invalid(field: &'static str, detail: impl Into<String>) -> Self {
        Self::InvalidField { field, detail: detail.into() }
    }
}

impl fmt::Display for GymError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Codec(e) => write!(f, "gym contract codec error: {e}"),
            Self::UnknownSchema(s) => write!(f, "unknown gym schema id: `{s}`"),
            Self::UnsupportedVersion { schema, observed } => {
                write!(f, "unsupported schema_version {observed} for `{schema}` (only v0 supported)")
            }
            Self::MissingField(field) => write!(f, "missing required gym field `{field}`"),
            Self::UnknownField(field) => write!(f, "unknown gym field `{field}`"),
            Self::InvalidField { field, detail } => write!(f, "invalid gym field `{field}`: {detail}"),
            Self::ForbiddenActorField(k) => {
                write!(f, "INV-GYM-02 violation: forbidden key `{k}` in actor-visible payload")
            }
            Self::HardFalseViolation(msg) => write!(f, "D-02 HardFalse violation: {msg}"),
            Self::ActorAccessDenied { refusal_code, observed_access_class } => write!(
                f,
                "FPLINE-REF-{refusal_code} ActorAccessDenied: observation access_class `{observed_access_class}` is not `actor`"
            ),
            Self::InvalidClaim(msg) => write!(f, "invalid ScoreClaim: {msg}"),
            Self::TrainingForbiddenInConfirmation => {
                f.write_str("OPEN-GYM-2: purpose=training is forbidden in lane=confirmation")
            }
            Self::CustodyRequired(msg) => write!(f, "custody boundary refused reveal: {msg}"),
        }
    }
}

impl std::error::Error for GymError {}

impl From<CodecError> for GymError {
    fn from(v: CodecError) -> Self { Self::Codec(v) }
}

// ============================================================================
// Custody-only opaque types (intentionally NEVER constructible in actor schemas)
// ============================================================================

/// Sealed per-episode PRNG seed bytes held exclusively inside scorer custody (`BD-148`).
/// No actor-visible schema accepts or embeds this type (`INV-GYM-02`, `D-20`).
#[derive(Clone, Eq, PartialEq)]
pub struct SealedSeed {
    bytes: [u8; 32],
}

impl SealedSeed {
    #[must_use]
    pub const fn from_custody_bytes(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    #[must_use]
    pub fn commitment(&self) -> DigestHex {
        DigestHex::from_digest(hash(&self.bytes))
    }
}

impl fmt::Debug for SealedSeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SealedSeed(<redacted>)")
    }
}

/// Sealed hidden truth-world state held exclusively inside world/scorer custody (`D-20`).
/// Separate from actor belief types; no actor-visible schema accepts or embeds this type.
#[derive(Clone, Eq, PartialEq)]
pub struct TruthWorld {
    truth_digest: DigestHex,
    member_id: String,
}

impl TruthWorld {
    pub fn from_custody(truth_digest: DigestHex, member_id: impl Into<String>) -> Result<Self, GymError> {
        let m = member_id.into();
        validate_token(&m, "member_id")?;
        Ok(Self { truth_digest, member_id: m })
    }

    #[must_use]
    pub fn truth_commitment(&self) -> &DigestHex {
        &self.truth_digest
    }

    #[must_use]
    pub fn custody_member_id(&self) -> &str {
        &self.member_id
    }
}

impl fmt::Debug for TruthWorld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TruthWorld(<redacted>)")
    }
}

/// Explicit serialization boundary view controlling sealed-until-retirement fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum AccessView {
    /// Actor-facing boundary: strips `member`, revealed `seeds`, and `revealed_seed`.
    Actor,
    /// Authorized scorer custody prior to whole-release retirement: retains commitments only.
    CustodySealed,
    /// Authorized offline replay after whole-release retirement with verified receipt & rights.
    AuthorizedRetired,
}

// ============================================================================
// Dynamic D-02 HardFalse flags (`registries/flags.toml`) & D-01 live verbs (`registries/verbs.toml`)
// ============================================================================

struct FlagCatalog {
    canonical: Vec<String>,
    canonical_set: BTreeSet<String>,
    normalized_all: BTreeSet<String>,
}

fn normalize_flag_key(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            !matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{00AD}' | '\u{2060}')
                && c.is_ascii_alphanumeric()
        })
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn flag_catalog() -> &'static FlagCatalog {
    static CATALOG: OnceLock<FlagCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let root = profile::parse(EMBEDDED_FLAGS_TOML)
            .expect("embedded registries/flags.toml must parse cleanly");
        let mut names = BTreeSet::new();
        let mut normalized_all = BTreeSet::new();
        if let Some(TomlValue::Array(rows)) = root.get("flag") {
            for item in rows {
                if let TomlValue::Table(t) = item {
                    if let Some(TomlValue::Str(name)) = t.get("name")
                        && !name.trim().is_empty()
                    {
                        normalized_all.insert(normalize_flag_key(name));
                        names.insert(name.clone());
                    }
                    if let Some(TomlValue::Array(aliases)) = t.get("retired_aliases") {
                        for a in aliases {
                            if let TomlValue::Str(alias) = a
                                && !alias.trim().is_empty()
                            {
                                normalized_all.insert(normalize_flag_key(alias));
                            }
                        }
                    }
                }
            }
        }
        if let Some(TomlValue::Array(rows)) = root.get("retired_flag") {
            for item in rows {
                if let TomlValue::Table(t) = item
                    && let Some(TomlValue::Str(alias)) = t.get("alias")
                    && !alias.trim().is_empty()
                {
                    normalized_all.insert(normalize_flag_key(alias));
                }
            }
        }
        assert_eq!(names.len(), 10, "registries/flags.toml must declare exactly 10 D-02 flags");
        let canonical: Vec<String> = names.iter().cloned().collect();
        FlagCatalog { canonical, canonical_set: names, normalized_all }
    })
}

fn live_verb_catalog() -> &'static BTreeSet<String> {
    static VERBS: OnceLock<BTreeSet<String>> = OnceLock::new();
    VERBS.get_or_init(|| {
        let root = profile::parse(EMBEDDED_VERBS_TOML)
            .expect("embedded registries/verbs.toml must parse cleanly");
        let mut set = BTreeSet::new();
        if let Some(TomlValue::Array(rows)) = root.get("verb") {
            for item in rows {
                if let TomlValue::Table(t) = item
                    && let Some(TomlValue::Str(c)) = t.get("canonical")
                    && !c.trim().is_empty()
                {
                    set.insert(c.clone());
                }
            }
        }
        assert!(!set.is_empty(), "registries/verbs.toml must declare canonical verbs");
        set
    })
}

/// Canonical ten D-02 hard-false flag names loaded dynamically from `registries/flags.toml`.
#[must_use]
pub fn canonical_hard_false_flag_names() -> &'static [String] {
    &flag_catalog().canonical
}

/// Returns true iff `verb` is a live canonical verb registered in `registries/verbs.toml` (`D-01`).
#[must_use]
pub fn is_registered_live_verb(verb: &str) -> bool {
    live_verb_catalog().contains(verb)
}

/// Zero-sized un-settable hard-false witness (`D-02`, `INV-GYM-12`).
/// Has NO constructor accepting `bool` and NO mutator.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct HardFalse;

impl HardFalse {
    #[must_use]
    pub const fn value(self) -> bool {
        false
    }
}

/// All ten D-02 hard-false flags carried by every `ActionEnvelope`.
/// Privately witnesses zero-sized `HardFalse`; impossible to construct with any `true` entry.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GymFlags {
    _witness: HardFalse,
}

impl GymFlags {
    #[must_use]
    pub const fn new() -> Self {
        Self { _witness: HardFalse }
    }

    #[must_use]
    pub fn entries(&self) -> Vec<(&'static str, HardFalse)> {
        canonical_hard_false_flag_names()
            .iter()
            .map(|n| (n.as_str(), HardFalse))
            .collect()
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        let pairs = canonical_hard_false_flag_names()
            .iter()
            .map(|name| (name.clone(), JsonValue::Bool(HardFalse.value())))
            .collect();
        JsonValue::Object(pairs)
    }

    /// Strict decoder: requires ALL ten canonical D-02 flags present and `false`.
    /// Rejects any `true` value, missing flag, unknown key, or retired alias.
    pub fn from_json(value: &JsonValue) -> Result<Self, GymError> {
        let JsonValue::Object(entries) = value else {
            return Err(GymError::HardFalseViolation("flags must be a JSON object".into()));
        };
        let cat = flag_catalog();
        let mut seen = BTreeSet::new();
        for (k, v) in entries {
            if !cat.canonical_set.contains(k) {
                let norm = normalize_flag_key(k);
                if cat.normalized_all.contains(&norm) {
                    return Err(GymError::HardFalseViolation(format!(
                        "retired or non-canonical flag alias `{k}` is forbidden"
                    )));
                }
                return Err(GymError::HardFalseViolation(format!("unknown flag key `{k}`")));
            }
            if !seen.insert(k.clone()) {
                return Err(GymError::HardFalseViolation(format!("duplicate flag key `{k}`")));
            }
            match v {
                JsonValue::Bool(false) => {}
                JsonValue::Bool(true) => {
                    return Err(GymError::HardFalseViolation(format!(
                        "protected D-02 flag `{k}` cannot be true"
                    )));
                }
                _ => {
                    return Err(GymError::HardFalseViolation(format!(
                        "protected D-02 flag `{k}` must be boolean false"
                    )));
                }
            }
        }
        for req in &cat.canonical {
            if !seen.contains(req) {
                return Err(GymError::HardFalseViolation(format!(
                    "missing required protected D-02 flag `{req}`"
                )));
            }
        }
        Ok(Self::new())
    }
}

// ============================================================================
// Core exact scalar & identity types
// ============================================================================

/// Exact signed base-10 decimal (`mantissa * 10^-scale`), zero floating-point drift across lanes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct ExactDecimal {
    pub mantissa: i128,
    pub scale: u8,
}

impl ExactDecimal {
    pub const MAX_SCALE: u8 = 18;

    pub fn new(mantissa: i128, scale: u8) -> Result<Self, GymError> {
        if scale > Self::MAX_SCALE {
            return Err(GymError::invalid("exact_decimal", "scale exceeds 18"));
        }
        Ok(Self { mantissa, scale })
    }

    /// Compare two exact decimals without float conversion.
    #[must_use]
    pub fn cmp_value(&self, other: &Self) -> std::cmp::Ordering {
        let max_s = self.scale.max(other.scale);
        let a = scale_up(self.mantissa, max_s - self.scale);
        let b = scale_up(other.mantissa, max_s - other.scale);
        a.cmp(&b)
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("mantissa".into(), JsonValue::Number(self.mantissa.to_string())),
            ("scale".into(), JsonValue::unsigned(u64::from(self.scale))),
        ])
    }

    pub fn from_json(v: &JsonValue, field: &'static str) -> Result<Self, GymError> {
        let map = obj_map(v, field)?;
        let mantissa = req_i128(&map, "mantissa")?;
        let scale_u64 = req_u64(&map, "scale")?;
        let scale = u8::try_from(scale_u64).map_err(|_| GymError::invalid(field, "scale overflow"))?;
        no_extra_keys(&map, &["mantissa", "scale"])?;
        Self::new(mantissa, scale)
    }
}

fn scale_up(mantissa: i128, delta: u8) -> i128 {
    let mut m = mantissa;
    for _ in 0..delta {
        m = m.saturating_mul(10);
    }
    m
}

impl ClassifiedOutput for ExactDecimal {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Canonical `blake3:<64 lowercase hex>` digest token.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct DigestHex(String);

impl DigestHex {
    pub fn parse(raw: &str) -> Result<Self, GymError> {
        let Some(hex) = raw.strip_prefix("blake3:") else {
            return Err(GymError::invalid("digest", "must start with `blake3:`"));
        };
        if hex.len() != 64 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(GymError::invalid("digest", "expected 64 lowercase hex chars after `blake3:`"));
        }
        Ok(Self(raw.to_owned()))
    }

    #[must_use]
    pub fn from_digest(d: Digest) -> Self {
        Self(format!("blake3:{d}"))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DigestHex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Opaque per-episode handle: `ep_` + exactly 32 lowercase hex chars (128 random bits, `D-20`).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct OpaqueEpisodeId(String);

impl OpaqueEpisodeId {
    pub fn parse(raw: &str) -> Result<Self, GymError> {
        let Some(hex) = raw.strip_prefix("ep_") else {
            return Err(GymError::invalid("episode", "must carry `ep_` prefix"));
        };
        if hex.len() != 32 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(GymError::invalid(
                "episode",
                "opaque episode handle must be `ep_` followed by exactly 32 lowercase hex chars (128 bits)",
            ));
        }
        if hex.bytes().all(|b| b == b'0') {
            return Err(GymError::invalid("episode", "all-zero opaque episode handle is forbidden"));
        }
        Ok(Self(raw.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Opaque per-episode observation id (`obs_` + 32 lowercase hex chars, zero cross-member structure).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct OpaqueObsId(String);

impl OpaqueObsId {
    pub fn parse(raw: &str) -> Result<Self, GymError> {
        let Some(hex) = raw.strip_prefix("obs_") else {
            return Err(GymError::invalid("obs_id", "must carry `obs_` prefix"));
        };
        if hex.len() != 32 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(GymError::invalid(
                "obs_id",
                "obs_id must be `obs_` followed by 32 lowercase hex chars",
            ));
        }
        if hex.bytes().all(|b| b == b'0') {
            return Err(GymError::invalid("obs_id", "all-zero obs_id is forbidden"));
        }
        Ok(Self(raw.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Per-episode opaque simulation alias `sim.<scenario>.<seal8>` validated via `fpline_core::WorldId`.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SimAlias(String);

impl SimAlias {
    pub fn parse(raw: &str) -> Result<Self, GymError> {
        let wid = WorldId::parse(raw).map_err(|e| GymError::invalid("world", e.to_string()))?;
        if !matches!(wid, WorldId::Sim { .. }) {
            return Err(GymError::invalid("world", "expected opaque `sim.<scenario>.<seal8>` world alias"));
        }
        Ok(Self(raw.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Management tier controlled by an agent (`⊆ {C, L, O, R}` in canonical byte order).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Tier {
    C,
    L,
    O,
    R,
}

impl Tier {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::O => "O",
            Self::C => "C",
            Self::R => "R",
            Self::L => "L",
        }
    }

    pub fn parse(s: &str) -> Result<Self, GymError> {
        match s {
            "O" => Ok(Self::O),
            "C" => Ok(Self::C),
            "R" => Ok(Self::R),
            "L" => Ok(Self::L),
            _ => Err(GymError::invalid("tier", format!("unknown tier `{s}`"))),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Lane {
    Discovery,
    Confirmation,
}

impl Lane {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Discovery => "discovery",
            Self::Confirmation => "confirmation",
        }
    }

    pub fn parse(s: &str) -> Result<Self, GymError> {
        match s {
            "discovery" => Ok(Self::Discovery),
            "confirmation" => Ok(Self::Confirmation),
            _ => Err(GymError::invalid("lane", format!("unknown lane `{s}`"))),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Purpose {
    Evaluation,
    Training,
}

impl Purpose {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Evaluation => "evaluation",
            Self::Training => "training",
        }
    }

    pub fn parse(s: &str) -> Result<Self, GymError> {
        match s {
            "evaluation" => Ok(Self::Evaluation),
            "training" => Ok(Self::Training),
            _ => Err(GymError::invalid("purpose", format!("unknown purpose `{s}`"))),
        }
    }
}

/// Shared execution budget envelope (`§30.5`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BudgetSpec {
    pub max_steps: u64,
    pub max_wall_secs: u64,
    pub max_tokens: u64,
    pub max_tool_calls: u64,
}

impl BudgetSpec {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("max_steps".into(), JsonValue::unsigned(self.max_steps)),
            ("max_tokens".into(), JsonValue::unsigned(self.max_tokens)),
            ("max_tool_calls".into(), JsonValue::unsigned(self.max_tool_calls)),
            ("max_wall_secs".into(), JsonValue::unsigned(self.max_wall_secs)),
        ])
    }

    pub fn from_json(v: &JsonValue, field: &'static str) -> Result<Self, GymError> {
        let map = obj_map(v, field)?;
        let out = Self {
            max_steps: req_u64(&map, "max_steps")?,
            max_wall_secs: req_u64(&map, "max_wall_secs")?,
            max_tokens: req_u64(&map, "max_tokens")?,
            max_tool_calls: req_u64(&map, "max_tool_calls")?,
        };
        no_extra_keys(&map, &["max_steps", "max_tokens", "max_tool_calls", "max_wall_secs"])?;
        Ok(out)
    }
}

/// Quad-temporal stamp carrier aligned with `§9` and `fpline-time`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuadStamp {
    pub effective_unix_secs: i64,
    pub availability_unix_secs: i64,
    pub recorded_unix_secs: i64,
    pub decision_cut_anchor: String,
}

impl QuadStamp {
    pub fn validate(&self) -> Result<(), GymError> {
        validate_prefixed_id(&self.decision_cut_anchor, "anc_", "decision_cut_anchor")
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("availability_unix_secs".into(), JsonValue::Number(self.availability_unix_secs.to_string())),
            ("decision_cut_anchor".into(), JsonValue::string(&self.decision_cut_anchor)),
            ("effective_unix_secs".into(), JsonValue::Number(self.effective_unix_secs.to_string())),
            ("recorded_unix_secs".into(), JsonValue::Number(self.recorded_unix_secs.to_string())),
        ])
    }

    pub fn from_json(v: &JsonValue, field: &'static str) -> Result<Self, GymError> {
        let map = obj_map(v, field)?;
        let out = Self {
            effective_unix_secs: req_i64(&map, "effective_unix_secs")?,
            availability_unix_secs: req_i64(&map, "availability_unix_secs")?,
            recorded_unix_secs: req_i64(&map, "recorded_unix_secs")?,
            decision_cut_anchor: req_str(&map, "decision_cut_anchor")?,
        };
        no_extra_keys(
            &map,
            &[
                "availability_unix_secs",
                "decision_cut_anchor",
                "effective_unix_secs",
                "recorded_unix_secs",
            ],
        )?;
        out.validate()?;
        Ok(out)
    }
}

// ============================================================================
// Forbidden-field actor lint (`INV-GYM-02`, `D-20`)
// ============================================================================

/// Recursively audits an actor-visible JSON tree and refuses if any object key matches
/// `FORBIDDEN_ACTOR_KEYS` (`seed`, `truth`, `member_label`, `world_label`, etc.).
pub fn lint_actor_json(value: &JsonValue) -> Result<(), GymError> {
    match value {
        JsonValue::Object(entries) => {
            for (k, v) in entries {
                let lower = k.to_ascii_lowercase();
                if FORBIDDEN_ACTOR_KEYS.contains(&lower.as_str()) {
                    return Err(GymError::ForbiddenActorField(k.clone()));
                }
                lint_actor_json(v)?;
            }
            Ok(())
        }
        JsonValue::Array(items) => {
            for item in items {
                lint_actor_json(item)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

// ============================================================================
// FPLN framing & canonical JSON helpers
// ============================================================================

pub(crate) fn encode_fpln_json(kind: u16, value: &JsonValue) -> Result<Vec<u8>, GymError> {
    let body = encode_sorted(value)?;
    Ok(frame::encode(kind, WIRE_VERSION_V0, &body, MAX_RECORD_BODY_BYTES)?)
}

pub(crate) fn decode_fpln_json(
    bytes: &[u8],
    expected_kind: u16,
    expected_schema: &str,
) -> Result<BTreeMap<String, JsonValue>, GymError> {
    let fr = frame::decode(bytes, expected_kind, V0_VERSION_POLICY, MAX_RECORD_BODY_BYTES)?;
    let val = parse_json(fr.body)?;
    decode_schema_header(&val, expected_schema)
}

pub(crate) fn decode_schema_header(
    val: &JsonValue,
    expected_schema: &str,
) -> Result<BTreeMap<String, JsonValue>, GymError> {
    let map = obj_map(val, "root")?;
    let schema = req_str(&map, "schema")?;
    if schema != expected_schema {
        return Err(GymError::UnknownSchema(schema));
    }
    let sv = req_u64(&map, "schema_version")?;
    if sv != SCHEMA_VERSION_V0 {
        return Err(GymError::UnsupportedVersion { schema, observed: sv });
    }
    Ok(map)
}

pub(crate) fn validate_token(s: &str, field: &'static str) -> Result<(), GymError> {
    if s.is_empty() || s.len() > MAX_TOKEN_LEN || s.chars().any(char::is_control) || s.trim() != s {
        return Err(GymError::invalid(field, "must be non-empty trimmed ASCII/UTF-8 without controls"));
    }
    Ok(())
}

pub(crate) fn validate_text(s: &str, field: &'static str) -> Result<(), GymError> {
    if s.len() > MAX_TEXT_LEN
        || s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(GymError::invalid(field, "text exceeds limit or contains disallowed controls"));
    }
    Ok(())
}

pub(crate) fn validate_prefixed_id(s: &str, prefix: &str, field: &'static str) -> Result<(), GymError> {
    validate_token(s, field)?;
    let Some(rest) = s.strip_prefix(prefix) else {
        return Err(GymError::invalid(field, format!("must start with `{prefix}`")));
    };
    if rest.is_empty()
        || !rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return Err(GymError::invalid(field, format!("invalid suffix after `{prefix}`")));
    }
    Ok(())
}

pub(crate) fn validate_gas_day_iso(s: &str, field: &'static str) -> Result<(), GymError> {
    fpline_formats::allocation::GasDayKey::parse(s)
        .map_err(|_| GymError::invalid(field, format!("invalid YYYY-MM-DD gas day `{s}`")))?;
    Ok(())
}

pub(crate) fn canonical_strings(items: Vec<String>, field: &'static str) -> Result<Vec<String>, GymError> {
    if items.len() > MAX_COLLECTION_ITEMS {
        return Err(GymError::invalid(field, "collection length limit exceeded"));
    }
    for s in &items {
        validate_token(s, field)?;
    }
    Ok(canonical_set(items, |s| s.as_bytes().to_vec())?)
}

pub(crate) fn canonical_strings_dedup_sorted(items: &[String], field: &'static str) -> Result<Vec<String>, GymError> {
    canonical_strings(items.to_vec(), field)
}

pub(crate) fn obj_map(
    v: &JsonValue,
    field: &'static str,
) -> Result<BTreeMap<String, JsonValue>, GymError> {
    let JsonValue::Object(entries) = v else {
        return Err(GymError::invalid(field, "expected JSON object"));
    };
    let mut map = BTreeMap::new();
    for (k, val) in entries {
        if map.insert(k.clone(), val.clone()).is_some() {
            return Err(GymError::Codec(CodecError::DuplicateKey));
        }
    }
    Ok(map)
}

pub(crate) fn no_extra_keys(
    map: &BTreeMap<String, JsonValue>,
    allowed: &[&str],
) -> Result<(), GymError> {
    for k in map.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(GymError::UnknownField(k.clone()));
        }
    }
    Ok(())
}

pub(crate) fn req_val<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<&'a JsonValue, GymError> {
    map.get(field).ok_or(GymError::MissingField(field))
}

pub(crate) fn req_str(map: &BTreeMap<String, JsonValue>, field: &'static str) -> Result<String, GymError> {
    match req_val(map, field)? {
        JsonValue::String(s) => Ok(s.clone()),
        _ => Err(GymError::invalid(field, "expected string")),
    }
}

pub(crate) fn opt_str(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Option<String>, GymError> {
    match map.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(GymError::invalid(field, "expected string or null")),
    }
}

pub(crate) fn req_bool(map: &BTreeMap<String, JsonValue>, field: &'static str) -> Result<bool, GymError> {
    match req_val(map, field)? {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(GymError::invalid(field, "expected boolean")),
    }
}

pub(crate) fn req_u64(map: &BTreeMap<String, JsonValue>, field: &'static str) -> Result<u64, GymError> {
    match req_val(map, field)? {
        JsonValue::Number(n) => n.parse::<u64>().map_err(|_| GymError::invalid(field, "expected u64")),
        _ => Err(GymError::invalid(field, "expected u64 number")),
    }
}

pub(crate) fn opt_u64(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Option<u64>, GymError> {
    match map.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Number(n)) => {
            n.parse::<u64>().map(Some).map_err(|_| GymError::invalid(field, "expected u64"))
        }
        Some(_) => Err(GymError::invalid(field, "expected u64 or null")),
    }
}

pub(crate) fn req_i64(map: &BTreeMap<String, JsonValue>, field: &'static str) -> Result<i64, GymError> {
    match req_val(map, field)? {
        JsonValue::Number(n) => n.parse::<i64>().map_err(|_| GymError::invalid(field, "expected i64")),
        _ => Err(GymError::invalid(field, "expected i64 number")),
    }
}

pub(crate) fn opt_i64(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Option<i64>, GymError> {
    match map.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Number(n)) => {
            n.parse::<i64>().map(Some).map_err(|_| GymError::invalid(field, "expected i64"))
        }
        Some(_) => Err(GymError::invalid(field, "expected i64 or null")),
    }
}

pub(crate) fn req_i128(map: &BTreeMap<String, JsonValue>, field: &'static str) -> Result<i128, GymError> {
    match req_val(map, field)? {
        JsonValue::Number(n) => n.parse::<i128>().map_err(|_| GymError::invalid(field, "expected i128")),
        _ => Err(GymError::invalid(field, "expected i128 number")),
    }
}

pub(crate) fn req_str_vec(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Vec<String>, GymError> {
    let JsonValue::Array(items) = req_val(map, field)? else {
        return Err(GymError::invalid(field, "expected string array"));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let JsonValue::String(s) = item else {
            return Err(GymError::invalid(field, "expected string element"));
        };
        out.push(s.clone());
    }
    Ok(out)
}

pub(crate) fn req_digest(map: &BTreeMap<String, JsonValue>, field: &'static str) -> Result<DigestHex, GymError> {
    DigestHex::parse(&req_str(map, field)?)
}

pub(crate) fn str_array_json(items: &[String]) -> JsonValue {
    JsonValue::Array(items.iter().map(JsonValue::string).collect())
}
