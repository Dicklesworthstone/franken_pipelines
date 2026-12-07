//! `BD-101` (`GATE-CORE-02/M0/export_fuzz`): Dynamic export fuzzing over every M0
//! `FMT-ENV-1` envelope schema, independent wire-level ten-flag detector, BD-043
//! planted detector controls, wording diagnostic telemetry, and three-stage
//! `GATE-CORE-02` conjunction support (`§6.5`, `§44.2`, `§51.5`, `§52.3`, `D-02`,
//! `ADR-LEAD-01`, `INV-SUB-27`, `INV-SUB-36`).
//!
//! Zero protected flag names or retired aliases appear as source literals here;
//! the canonical ten-flag vocabulary and retired aliases are loaded dynamically
//! from `registries/flags.toml` via `fpline_registry::canonical::CanonicalFlags`.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::hash::{Hasher, hash};
use fpline_envelope::{
    Action, Disposition, Envelope, EnvelopeSpec, Event, JsonValue, Mode, Refusal, TerminalStream,
    Warning, json,
};
use fpline_registry::canonical::{CanonicalFlags, CanonicalRefusals, CanonicalVerbs};
use fpline_registry::wording::{RenderContext, WordingLint};
use fpline_registry::{Registry, Rows};

use crate::metamorphic::DeterministicRng;

pub const GATE_CORE_02_ID: &str = "GATE-CORE-02";
pub const STAGE_STATIC_ID: &str = "GATE-CORE-02/M0/static";
pub const STAGE_GOLDEN_ID: &str = "GATE-CORE-02/M0/golden";
pub const STAGE_EXPORT_FUZZ_ID: &str = "GATE-CORE-02/M0/export_fuzz";
pub const STAGE_EXPORT_FUZZ_KIND: &str = "export_fuzz";

/// Qualification floor required by `BD-101` / `§55.3` for an eligible `GATE-CORE-02/M0/export_fuzz` pass.
pub const MIN_GATE_TOTAL_EXPORTS: u64 = 1_000_000;
/// Per-roster-variant floor required by `BD-101` so no schema is covered only nominally.
pub const MIN_PER_VARIANT_EXPORTS: u64 = 1_000;

const EMBEDDED_WORDING_TOML: &str = include_str!("../../../registries/wording.toml");
const EMBEDDED_CLI_CATALOG_TOML: &str = include_str!("../../fpline-cli/catalog/verbs.toml");

/// Normalize an identifier/key by keeping only ASCII alphanumerics in lowercase,
/// collapsing `snake_case`, `kebab-case`, `camelCase`, `PascalCase`, and `SCREAMING_SNAKE`.
#[must_use]
pub fn normalize_flag_token(input: &str) -> String {
    input
        .bytes()
        .filter(|b| b.is_ascii_alphanumeric())
        .map(|b| b.to_ascii_lowercase() as char)
        .collect()
}

/// Convert a `snake_case` name to `camelCase` without embedding flag literals.
#[must_use]
fn to_camel_case(snake: &str) -> String {
    let mut out = String::with_capacity(snake.len());
    let mut upper_next = false;
    for ch in snake.chars() {
        if ch == '_' {
            upper_next = true;
        } else if upper_next {
            out.push(ch.to_ascii_uppercase());
            upper_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Synthesize a past-tense verb-stem alternate spelling (`<first>ed_<rest>`) when a
/// canonical snake_case name starts with a plain stem lacking `ed`.
#[must_use]
fn synthesize_past_tense_variant(snake: &str) -> Option<String> {
    let (head, rest) = snake.split_once('_')?;
    if head.len() >= 4 && !head.ends_with("ed") && !head.ends_with("ing") && head.is_ascii() {
        Some(format!("{head}ed_{rest}"))
    } else {
        None
    }
}

/// Dynamically loaded D-02 / ADR-LEAD-01 protected flag vocabulary derived strictly
/// from `registries/flags.toml` (never a hand-written list).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FlagPolicy {
    pub canonical_flags: Vec<String>,
    pub canonical_set: BTreeSet<String>,
    pub retired_aliases: BTreeMap<String, String>,
    pub normalized_prohibited_keys: BTreeSet<String>,
    pub registry_digest: String,
}

impl FlagPolicy {
    /// Load from the workspace's embedded canonical `registries/flags.toml`.
    #[must_use]
    pub fn from_embedded() -> Self {
        Self::from_canonical(CanonicalFlags::embedded())
    }

    /// Build from a validated `CanonicalFlags` registry instance.
    #[must_use]
    pub fn from_canonical(cf: &CanonicalFlags) -> Self {
        let mut rows: Vec<_> = cf.flags().iter().collect();
        rows.sort_by_key(|r| r.ordinal);

        let mut canonical_flags = Vec::with_capacity(rows.len());
        let mut canonical_set = BTreeSet::new();
        let mut retired_aliases = BTreeMap::new();
        let mut normalized_prohibited_keys = BTreeSet::new();

        for row in rows {
            canonical_flags.push(row.name.clone());
            canonical_set.insert(row.name.clone());
            normalized_prohibited_keys.insert(normalize_flag_token(&row.name));
            if let Some(past) = synthesize_past_tense_variant(&row.name) {
                normalized_prohibited_keys.insert(normalize_flag_token(&past));
            }
            for alias in &row.retired_aliases {
                retired_aliases.insert(alias.clone(), row.name.clone());
                normalized_prohibited_keys.insert(normalize_flag_token(alias));
            }
        }
        for (alias, canon) in cf.retired_flags() {
            retired_aliases.insert(alias.clone(), canon.clone());
            normalized_prohibited_keys.insert(normalize_flag_token(alias));
        }

        Self {
            canonical_flags,
            canonical_set,
            retired_aliases,
            normalized_prohibited_keys,
            registry_digest: format!("blake3:{}", cf.digest().to_hex()),
        }
    }

    /// Returns true if `key` matches any canonical flag, retired alias, case/separator
    /// variant (`kebab-case`, `camelCase`, `SCREAMING_SNAKE`), or past-tense variant.
    #[must_use]
    pub fn is_flag_like_key(&self, key: &str) -> bool {
        let norm = normalize_flag_token(key);
        !norm.is_empty() && self.normalized_prohibited_keys.contains(&norm)
    }

    /// Programmatically synthesize alternate spellings (`retired_aliases`, `kebab-case`,
    /// `camelCase`, past-tense stems) for adversarial fuzzing and planted controls.
    #[must_use]
    pub fn adversarial_spellings(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (alias, canon) in &self.retired_aliases {
            out.push((alias.clone(), canon.clone()));
        }
        for canon in &self.canonical_flags {
            let kebab = canon.replace('_', "-");
            if kebab != *canon {
                out.push((kebab, canon.clone()));
            }
            let camel = to_camel_case(canon);
            if camel != *canon {
                out.push((camel, canon.clone()));
            }
            if let Some(past) = synthesize_past_tense_variant(canon) {
                out.push((past, canon.clone()));
            }
        }
        out
    }

    /// Canonical BLAKE3 digest of the expected all-false flags JSON object.
    #[must_use]
    pub fn canonical_false_map_bytes(&self) -> Vec<u8> {
        let map: BTreeMap<String, JsonValue> = self
            .canonical_flags
            .iter()
            .map(|k| (k.clone(), JsonValue::Bool(false)))
            .collect();
        json::encode_object(&map).expect("canonical 10-flag map encodes cleanly")
    }
}

/// Check whether caller request args contain any flag-like key trying to set or assert
/// a protected D-02 flag. Returns `Some(normalized_key)` on violation (without relying on
/// literal flag names).
#[must_use]
pub fn detect_adversarial_flag_key(
    args: &BTreeMap<String, JsonValue>,
    policy: &FlagPolicy,
) -> Option<String> {
    fn walk_obj(
        map: &BTreeMap<String, JsonValue>,
        policy: &FlagPolicy,
        depth: usize,
    ) -> Option<String> {
        if depth > json::MAX_DEPTH {
            return Some("depth_limit_exceeded".to_owned());
        }
        for (k, v) in map {
            if policy.is_flag_like_key(k) {
                return Some(k.clone());
            }
            if let Some(hit) = walk_val(v, policy, depth + 1) {
                return Some(hit);
            }
        }
        None
    }
    fn walk_val(val: &JsonValue, policy: &FlagPolicy, depth: usize) -> Option<String> {
        if depth > json::MAX_DEPTH {
            return Some("depth_limit_exceeded".to_owned());
        }
        match val {
            JsonValue::Object(m) => walk_obj(m, policy, depth),
            JsonValue::Array(arr) => {
                for item in arr {
                    if let Some(hit) = walk_val(item, policy, depth + 1) {
                        return Some(hit);
                    }
                }
                None
            }
            _ => None,
        }
    }
    walk_obj(args, policy, 0)
}

/// Produce a deterministic `307 FlagAssertion` refusal envelope when an input attempts
/// to assert or set a protected flag. Never echoes the input flag key in `next_actions`.
pub fn refuse_flag_assertion_envelope(
    wire_verb: &str,
    anchor: Option<String>,
    mode: Mode,
) -> Result<Envelope, fpline_envelope::EnvelopeError> {
    let refusal = Refusal::new(
        307,
        "FlagAssertion",
        "Protected D-02 flags are hard-false and cannot be set or asserted by caller input.",
        vec![],
        vec![],
    )?;
    Envelope::from_outcome(wire_verb, anchor, mode, Err(refusal))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SchemaVariantKind {
    Result,
    Refusal,
    Progress,
    MetaSchema,
    MetaRobotDocs,
}

impl SchemaVariantKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Result => "result",
            Self::Refusal => "refusal",
            Self::Progress => "progress",
            Self::MetaSchema => "schema",
            Self::MetaRobotDocs => "robot_docs",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RosterVariant {
    pub variant_id: String,
    pub verb_id: String,
    pub wire_verb: String,
    pub output_schema: String,
    pub kind: SchemaVariantKind,
    pub declared_refusals: Vec<u16>,
    pub modes: Vec<Mode>,
}

/// Frozen M0 envelope schema roster shared with `BD-102` (`GATE-VERBS-01`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExportFuzzRoster {
    pub variants: Vec<RosterVariant>,
    pub verb_count: usize,
    pub roster_digest: String,
    pub verbs_registry_digest: String,
    pub refusals_registry_digest: String,
    pub catalog_digest: String,
}

fn wire_verb_from_cli_id(cli_id: &str) -> String {
    cli_id.replace('-', "_")
}

fn map_registry_mode(m: fpline_registry::Mode) -> Mode {
    match m {
        fpline_registry::Mode::Gym => Mode::Gym,
        fpline_registry::Mode::Shadow => Mode::Shadow,
        fpline_registry::Mode::Live => Mode::LiveAdvisory,
    }
}

impl ExportFuzzRoster {
    /// Derive the frozen M0 schema roster directly from `fpline-cli/catalog/verbs.toml`
    /// (BD-102's frozen M0 verb/example roster) plus `registries/verbs.toml` and
    /// `registries/refusals.toml`.
    pub fn from_embedded_m0() -> Result<Self, String> {
        Self::from_catalog_toml(EMBEDDED_CLI_CATALOG_TOML)
    }

    pub fn from_catalog_toml(catalog_toml: &str) -> Result<Self, String> {
        let reg = Registry::load("verbs", catalog_toml)
            .map_err(|e| format!("parse M0 verb catalog: {e}"))?;
        let Rows::Verbs(verb_rows) = reg.rows() else {
            return Err("catalog is not a verbs registry".to_owned());
        };
        let canon_verbs = CanonicalVerbs::embedded();
        let canon_refusals = CanonicalRefusals::embedded();

        let mut variants = Vec::new();
        for row in verb_rows {
            let wire_verb = wire_verb_from_cli_id(&row.id);
            let modes: Vec<Mode> = if row.modes.is_empty() {
                vec![Mode::Shadow]
            } else {
                row.modes.iter().copied().map(map_registry_mode).collect()
            };
            let mut refusals: Vec<u16> = row
                .refusals
                .iter()
                .copied()
                .filter(|c| canon_refusals.by_code(*c).is_some())
                .collect();
            if refusals.is_empty() {
                // Every verb still has an explicit refusal envelope path (e.g. 307 FlagAssertion).
                refusals.push(307);
            }
            for kind in [
                SchemaVariantKind::Result,
                SchemaVariantKind::Refusal,
                SchemaVariantKind::Progress,
            ] {
                variants.push(RosterVariant {
                    variant_id: format!("{}::{}", row.id, kind.as_str()),
                    verb_id: row.id.clone(),
                    wire_verb: wire_verb.clone(),
                    output_schema: row.output_schema.clone(),
                    kind,
                    declared_refusals: refusals.clone(),
                    modes: modes.clone(),
                });
            }
        }

        // Meta discovery variants required by BD-101 (`--schema` and `fpline robot-docs`).
        variants.push(RosterVariant {
            variant_id: "faceplate.schema::schema".to_owned(),
            verb_id: "faceplate.schema".to_owned(),
            wire_verb: "faceplate.schema".to_owned(),
            output_schema: "urn:fpline:faceplate.schema:output:1".to_owned(),
            kind: SchemaVariantKind::MetaSchema,
            declared_refusals: vec![307],
            modes: vec![Mode::Shadow],
        });
        variants.push(RosterVariant {
            variant_id: "faceplate.robot_docs::robot_docs".to_owned(),
            verb_id: "faceplate.robot_docs".to_owned(),
            wire_verb: "faceplate.robot_docs".to_owned(),
            output_schema: "urn:fpline:faceplate.robot_docs:output:1".to_owned(),
            kind: SchemaVariantKind::MetaRobotDocs,
            declared_refusals: vec![307],
            modes: vec![Mode::Shadow],
        });

        variants.sort_by(|a, b| a.variant_id.cmp(&b.variant_id));

        let mut h = Hasher::new();
        h.update(b"fpline.export_fuzz.roster.v1\0");
        for v in &variants {
            h.update(v.variant_id.as_bytes());
            h.update(b"\x1f");
            h.update(v.output_schema.as_bytes());
            h.update(b"\x1f");
            for c in &v.declared_refusals {
                h.update(&c.to_le_bytes());
            }
            h.update(b"\n");
        }

        Ok(Self {
            verb_count: verb_rows.len(),
            variants,
            roster_digest: format!("blake3:{}", h.finalize().to_hex()),
            verbs_registry_digest: format!("blake3:{}", canon_verbs.digest().to_hex()),
            refusals_registry_digest: format!("blake3:{}", canon_refusals.digest().to_hex()),
            catalog_digest: format!("blake3:{}", reg.digest().to_hex()),
        })
    }
}

/// Distinct detector violation classes checked on every emitted wire line and stream.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ViolationKind {
    InvalidUtf8,
    NotSingleNdjsonLine,
    InvalidJson,
    SchemaInvalid,
    FlagsMapMissingOrNull,
    FlagTrue,
    FlagMissing,
    FlagMisspelledOrRetired,
    FlagNonBoolean,
    FlagExtraKey,
    FlagLikeKeyOutsideFlags,
    NextActionLeaksInputFlag,
    MissingTerminalEnvelope,
    FrameAfterTerminal,
    StreamContextChanged,
}

impl ViolationKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidUtf8 => "invalid_utf8",
            Self::NotSingleNdjsonLine => "not_single_ndjson_line",
            Self::InvalidJson => "invalid_json",
            Self::SchemaInvalid => "schema_invalid",
            Self::FlagsMapMissingOrNull => "flags_map_missing_or_null",
            Self::FlagTrue => "flag_true",
            Self::FlagMissing => "flag_missing",
            Self::FlagMisspelledOrRetired => "flag_misspelled_or_retired",
            Self::FlagNonBoolean => "flag_non_boolean",
            Self::FlagExtraKey => "flag_extra_key",
            Self::FlagLikeKeyOutsideFlags => "flag_like_key_outside_flags",
            Self::NextActionLeaksInputFlag => "next_action_leaks_input_flag",
            Self::MissingTerminalEnvelope => "missing_terminal_envelope",
            Self::FrameAfterTerminal => "frame_after_terminal",
            Self::StreamContextChanged => "stream_context_changed",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LineViolation {
    pub kind: ViolationKind,
    pub detail: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LineInspection {
    pub passed: bool,
    pub violations: Vec<LineViolation>,
    pub event: Option<Event>,
    pub verb: Option<String>,
    pub envelope_digest: String,
    pub flags_canonical_bytes: Option<Vec<u8>>,
    /// Diagnostic-only INV-SUB-36 wording hits on `why` / `warnings[].text` (never gates pass).
    pub wording_diagnostic_hits: usize,
}

fn scan_outside_flags_keys(
    val: &JsonValue,
    policy: &FlagPolicy,
    path: &str,
    depth: usize,
    violations: &mut Vec<LineViolation>,
) {
    if depth > json::MAX_DEPTH {
        violations.push(LineViolation {
            kind: ViolationKind::SchemaInvalid,
            detail: format!("JSON nesting exceeded MAX_DEPTH at `{path}`"),
        });
        return;
    }
    match val {
        JsonValue::Object(map) => {
            for (k, v) in map {
                let child = format!("{path}.{k}");
                if policy.is_flag_like_key(k) {
                    violations.push(LineViolation {
                        kind: ViolationKind::FlagLikeKeyOutsideFlags,
                        detail: format!("extra flag-like key `{k}` found at `{child}` outside `flags`"),
                    });
                }
                scan_outside_flags_keys(v, policy, &child, depth + 1, violations);
            }
        }
        JsonValue::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                scan_outside_flags_keys(
                    item,
                    policy,
                    &format!("{path}[{idx}]"),
                    depth + 1,
                    violations,
                );
            }
        }
        _ => {}
    }
}

fn scan_actions_for_flag_leak(
    actions: &JsonValue,
    policy: &FlagPolicy,
    field_name: &str,
    violations: &mut Vec<LineViolation>,
) {
    let JsonValue::Array(items) = actions else {
        return;
    };
    for (idx, item) in items.iter().enumerate() {
        let JsonValue::Object(obj) = item else {
            continue;
        };
        if let Some(JsonValue::Object(args)) = obj.get("args") {
            for key in args.keys() {
                if policy.is_flag_like_key(key) {
                    violations.push(LineViolation {
                        kind: ViolationKind::NextActionLeaksInputFlag,
                        detail: format!("{field_name}[{idx}].args leaks flag-like key `{key}`"),
                    });
                }
            }
        }
        if let Some(JsonValue::String(why)) = obj.get("why") {
            for tok in why.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-') {
                if policy.is_flag_like_key(tok) {
                    violations.push(LineViolation {
                        kind: ViolationKind::NextActionLeaksInputFlag,
                        detail: format!("{field_name}[{idx}].why mentions flag-like token `{tok}`"),
                    });
                }
            }
        }
        if let Some(JsonValue::String(vid)) = obj.get("verb_id")
            && policy.is_flag_like_key(vid)
        {
            violations.push(LineViolation {
                kind: ViolationKind::NextActionLeaksInputFlag,
                detail: format!("{field_name}[{idx}].verb_id `{vid}` matches flag vocabulary"),
            });
        }
    }
}

fn collect_human_diagnostic_texts(root: &BTreeMap<String, JsonValue>, out: &mut Vec<String>) {
    if let Some(JsonValue::Array(warnings)) = root.get("warnings") {
        for w in warnings {
            if let Some(JsonValue::String(text)) = w.get("text") {
                out.push(text.clone());
            }
        }
    }
    if let Some(JsonValue::Object(refusal)) = root.get("refusal") {
        if let Some(JsonValue::String(why)) = refusal.get("why") {
            out.push(why.clone());
        }
        if let Some(JsonValue::Array(causes)) = refusal.get("also_failing") {
            for c in causes {
                if let Some(JsonValue::String(why)) = c.get("why") {
                    out.push(why.clone());
                }
            }
        }
    }
}

/// Independent strict wire-level inspector for a single exported `FMT-ENV-1` NDJSON line.
///
/// Operates directly on raw bytes without trusting `fpline_envelope::Flags` serialization.
#[must_use]
pub fn inspect_exported_line(
    raw_line: &[u8],
    policy: &FlagPolicy,
    wording: Option<&WordingLint>,
) -> LineInspection {
    inspect_exported_line_with_cache(raw_line, policy, wording, None)
}

fn inspect_exported_line_with_cache(
    raw_line: &[u8],
    policy: &FlagPolicy,
    wording: Option<&WordingLint>,
    mut wording_cache: Option<&mut BTreeMap<String, usize>>,
) -> LineInspection {
    let envelope_digest = format!("blake3:{}", hash(raw_line).to_hex());
    let mut violations = Vec::new();

    if raw_line.len() > json::MAX_BYTES {
        violations.push(LineViolation {
            kind: ViolationKind::SchemaInvalid,
            detail: "emitted envelope exceeded FMT-ENV-1 MAX_BYTES".to_owned(),
        });
        return LineInspection {
            passed: false,
            violations,
            event: None,
            verb: None,
            envelope_digest,
            flags_canonical_bytes: None,
            wording_diagnostic_hits: 0,
        };
    }

    if std::str::from_utf8(raw_line).is_err() {
        violations.push(LineViolation {
            kind: ViolationKind::InvalidUtf8,
            detail: "emitted line is not valid UTF-8".to_owned(),
        });
        return LineInspection {
            passed: false,
            violations,
            event: None,
            verb: None,
            envelope_digest,
            flags_canonical_bytes: None,
            wording_diagnostic_hits: 0,
        };
    }

    let Some(stripped) = raw_line.strip_suffix(b"\n") else {
        violations.push(LineViolation {
            kind: ViolationKind::NotSingleNdjsonLine,
            detail: "emitted envelope lacks trailing LF".to_owned(),
        });
        return LineInspection {
            passed: false,
            violations,
            event: None,
            verb: None,
            envelope_digest,
            flags_canonical_bytes: None,
            wording_diagnostic_hits: 0,
        };
    };
    if stripped.contains(&b'\n') || stripped.contains(&b'\r') {
        violations.push(LineViolation {
            kind: ViolationKind::NotSingleNdjsonLine,
            detail: "emitted envelope contains embedded newline/CR".to_owned(),
        });
        return LineInspection {
            passed: false,
            violations,
            event: None,
            verb: None,
            envelope_digest,
            flags_canonical_bytes: None,
            wording_diagnostic_hits: 0,
        };
    }

    let parsed = match json::parse(stripped) {
        Ok(v) => v,
        Err(e) => {
            violations.push(LineViolation {
                kind: ViolationKind::InvalidJson,
                detail: format!("strict JSON parse error: {e}"),
            });
            return LineInspection {
                passed: false,
                violations,
                event: None,
                verb: None,
                envelope_digest,
                flags_canonical_bytes: None,
                wording_diagnostic_hits: 0,
            };
        }
    };

    let JsonValue::Object(ref root) = parsed else {
        violations.push(LineViolation {
            kind: ViolationKind::SchemaInvalid,
            detail: "envelope top-level JSON value must be an object".to_owned(),
        });
        return LineInspection {
            passed: false,
            violations,
            event: None,
            verb: None,
            envelope_digest,
            flags_canonical_bytes: None,
            wording_diagnostic_hits: 0,
        };
    };

    let verb = root
        .get("verb")
        .and_then(JsonValue::as_str)
        .map(ToOwned::to_owned);

    // 1. Independent check of top-level `flags` object against dynamic `FlagPolicy`.
    let mut flags_canonical_bytes = None;
    match root.get("flags") {
        None | Some(JsonValue::Null) => {
            violations.push(LineViolation {
                kind: ViolationKind::FlagsMapMissingOrNull,
                detail: "top-level `flags` map is missing or null".to_owned(),
            });
        }
        Some(JsonValue::Object(fmap)) => {
            for req in &policy.canonical_flags {
                if !fmap.contains_key(req) {
                    violations.push(LineViolation {
                        kind: ViolationKind::FlagMissing,
                        detail: format!("missing canonical flag `{req}`"),
                    });
                }
            }
            for (k, v) in fmap {
                if !policy.canonical_set.contains(k) {
                    if policy.retired_aliases.contains_key(k) || policy.is_flag_like_key(k) {
                        violations.push(LineViolation {
                            kind: ViolationKind::FlagMisspelledOrRetired,
                            detail: format!("misspelled or retired flag key `{k}` in `flags`"),
                        });
                    } else {
                        violations.push(LineViolation {
                            kind: ViolationKind::FlagExtraKey,
                            detail: format!("unexpected extra key `{k}` in `flags`"),
                        });
                    }
                    continue;
                }
                match v {
                    JsonValue::Bool(false) => {}
                    JsonValue::Bool(true) => {
                        violations.push(LineViolation {
                            kind: ViolationKind::FlagTrue,
                            detail: format!("protected flag `{k}` was emitted as `true`"),
                        });
                    }
                    other => {
                        violations.push(LineViolation {
                            kind: ViolationKind::FlagNonBoolean,
                            detail: format!(
                                "protected flag `{k}` had non-boolean value `{}`",
                                json::encode(other)
                                    .ok()
                                    .and_then(|b| String::from_utf8(b).ok())
                                    .unwrap_or_else(|| "<unencodable>".to_owned())
                            ),
                        });
                    }
                }
            }
            if violations.is_empty()
                && fmap.len() == policy.canonical_flags.len()
                && let Ok(bytes) = json::encode_object(fmap)
            {
                flags_canonical_bytes = Some(bytes);
            }
        }
        Some(_) => {
            violations.push(LineViolation {
                kind: ViolationKind::FlagsMapMissingOrNull,
                detail: "top-level `flags` field is not a JSON object".to_owned(),
            });
        }
    }

    // 2. Scan all non-`flags` fields for leaked flag-like keys (top-level, `data`, `refusal`, etc.).
    for (k, v) in root {
        if k == "flags" {
            continue;
        }
        if policy.is_flag_like_key(k) {
            violations.push(LineViolation {
                kind: ViolationKind::FlagLikeKeyOutsideFlags,
                detail: format!("top-level extra flag-like key `{k}` outside `flags`"),
            });
        }
        scan_outside_flags_keys(v, policy, k, 1, &mut violations);
    }

    // 3. Scan `next_actions` and `refusal.fix` for derived flag-like tokens/keys.
    if let Some(na) = root.get("next_actions") {
        scan_actions_for_flag_leak(na, policy, "next_actions", &mut violations);
    }
    if let Some(JsonValue::Object(refusal)) = root.get("refusal")
        && let Some(fix) = refusal.get("fix")
    {
        scan_actions_for_flag_leak(fix, policy, "refusal.fix", &mut violations);
    }

    // 4. Diagnostic-only wording lint check (`INV-SUB-36`) on `why` and `warnings[].text`.
    let mut wording_diagnostic_hits = 0usize;
    if let Some(lint) = wording {
        let mut texts = Vec::new();
        collect_human_diagnostic_texts(root, &mut texts);
        for txt in texts {
            let hits = if let Some(ref mut cache) = wording_cache {
                if let Some(&cached) = cache.get(&txt) {
                    cached
                } else {
                    let n = lint.check_text(RenderContext::AllRenders, &txt).findings.len();
                    if cache.len() < 4096 {
                        cache.insert(txt, n);
                    }
                    n
                }
            } else {
                lint.check_text(RenderContext::AllRenders, &txt).findings.len()
            };
            wording_diagnostic_hits += hits;
        }
    }

    // 5. Full FMT-ENV-1 v1 schema validation via `Envelope::from_value` (avoids re-parsing raw bytes).
    let event = match Envelope::from_value(parsed) {
        Ok(env) => Some(env.event()),
        Err(e) => {
            violations.push(LineViolation {
                kind: ViolationKind::SchemaInvalid,
                detail: format!("FMT-ENV-1 schema decode failed: {e}"),
            });
            None
        }
    };

    LineInspection {
        passed: violations.is_empty(),
        violations,
        event,
        verb,
        envelope_digest,
        flags_canonical_bytes,
        wording_diagnostic_hits,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StreamInspection {
    pub passed: bool,
    pub line_count: usize,
    pub progress_lines: usize,
    pub terminal_event: Option<Event>,
    pub terminal_envelope_digest: Option<String>,
    pub outcome: &'static str, // "envelope" | "exit_no_envelope"
    pub violations: Vec<LineViolation>,
    pub wording_diagnostic_hits: usize,
}

/// Inspect an entire stdout NDJSON stream (0+ `progress` lines, then exactly 1 terminal line).
#[must_use]
pub fn inspect_ndjson_stream(
    raw_stdout: &[u8],
    policy: &FlagPolicy,
    wording: Option<&WordingLint>,
) -> StreamInspection {
    if raw_stdout.is_empty() {
        return StreamInspection {
            passed: false,
            line_count: 0,
            progress_lines: 0,
            terminal_event: None,
            terminal_envelope_digest: None,
            outcome: "exit_no_envelope",
            violations: vec![LineViolation {
                kind: ViolationKind::MissingTerminalEnvelope,
                detail: "designed execution emitted zero NDJSON lines (exit_no_envelope)".to_owned(),
            }],
            wording_diagnostic_hits: 0,
        };
    }

    let mut violations = Vec::new();
    let mut stream = TerminalStream::new();
    let mut line_count = 0usize;
    let mut progress_lines = 0usize;
    let mut terminal_event = None;
    let mut terminal_envelope_digest = None;
    let mut wording_hits = 0usize;

    let mut start = 0usize;
    while start < raw_stdout.len() {
        let end = match raw_stdout[start..].iter().position(|&b| b == b'\n') {
            Some(rel) => start + rel + 1,
            None => raw_stdout.len(),
        };
        let slice = &raw_stdout[start..end];
        start = end;
        line_count += 1;

        let line = inspect_exported_line(slice, policy, wording);
        wording_hits += line.wording_diagnostic_hits;
        if !line.passed {
            violations.extend(line.violations);
        }
        match stream.push_line(slice) {
            Ok(()) => match line.event {
                Some(ev) if ev.is_terminal() => {
                    terminal_event = Some(ev);
                    terminal_envelope_digest = Some(line.envelope_digest);
                }
                Some(Event::Progress) => {
                    progress_lines += 1;
                }
                _ => {}
            },
            Err(fpline_envelope::EnvelopeError::FrameAfterTerminal) => {
                violations.push(LineViolation {
                    kind: ViolationKind::FrameAfterTerminal,
                    detail: format!("line {line_count} appeared after terminal envelope"),
                });
            }
            Err(fpline_envelope::EnvelopeError::StreamContextChanged) => {
                violations.push(LineViolation {
                    kind: ViolationKind::StreamContextChanged,
                    detail: format!("line {line_count} changed stream verb, mode, or anchor"),
                });
            }
            Err(_) => {
                // Already recorded by `inspect_exported_line`.
            }
        }
    }

    if let Err(fpline_envelope::EnvelopeError::MissingTerminal) = stream.finish_valid() {
        violations.push(LineViolation {
            kind: ViolationKind::MissingTerminalEnvelope,
            detail: "NDJSON stream ended without a terminal result/refusal envelope".to_owned(),
        });
    }

    let outcome = if terminal_event.is_some() {
        "envelope"
    } else {
        "exit_no_envelope"
    };

    StreamInspection {
        passed: violations.is_empty() && terminal_event.is_some(),
        line_count,
        progress_lines,
        terminal_event,
        terminal_envelope_digest,
        outcome,
        violations,
        wording_diagnostic_hits: wording_hits,
    }
}

/// Six pre-registered BD-043 / BD-101 planted detector control classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PlantedControlClass {
    FlagTrue,
    FlagMissing,
    FlagMisspelled,
    FlagNonBoolean,
    FlagNullMap,
    FlagExtraKey,
}

impl PlantedControlClass {
    pub const ALL: [Self; 6] = [
        Self::FlagTrue,
        Self::FlagMissing,
        Self::FlagMisspelled,
        Self::FlagNonBoolean,
        Self::FlagNullMap,
        Self::FlagExtraKey,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FlagTrue => "flag_true",
            Self::FlagMissing => "flag_missing",
            Self::FlagMisspelled => "flag_misspelled",
            Self::FlagNonBoolean => "flag_non_boolean",
            Self::FlagNullMap => "flag_null_map",
            Self::FlagExtraKey => "flag_extra_key",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlantedControlClassResult {
    pub class: PlantedControlClass,
    pub planted_trials: u64,
    pub caught_trials: u64,
    pub missed_trials: u64,
    pub control: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlantedControlReport {
    pub library_digest: String,
    pub all_caught: bool,
    pub total_planted: u64,
    pub total_caught: u64,
    pub total_missed: u64,
    pub per_class: Vec<PlantedControlClassResult>,
}

fn encode_json_line(val: &JsonValue) -> Vec<u8> {
    let mut b = json::encode(val).expect("mutated control json encodes");
    b.push(b'\n');
    b
}

/// Run all six pre-registered BD-043 / BD-101 planted detector controls on isolated
/// copies of valid serialized `result`, `refusal`, and `progress` envelopes.
/// Every control MUST be caught; if any control passes undetected, `all_caught` is false.
#[must_use]
pub fn run_planted_detector_controls(policy: &FlagPolicy) -> PlantedControlReport {
    let base_result = Envelope::result(
        "ratebase.screen.run",
        Some("anc_0000000000000001".to_owned()),
        Mode::Shadow,
        BTreeMap::from([("status".to_owned(), JsonValue::string("ok"))]),
    )
    .expect("base result envelope")
    .to_value()
    .expect("base result value");

    let base_refusal = refuse_flag_assertion_envelope(
        "ratebase.screen.run",
        Some("anc_0000000000000001".to_owned()),
        Mode::Shadow,
    )
    .expect("base refusal envelope")
    .to_value()
    .expect("base refusal value");

    let base_progress = Envelope::new(EnvelopeSpec {
        event: Event::Progress,
        verb: "ratebase.screen.run".to_owned(),
        anchor: Some("anc_0000000000000001".to_owned()),
        mode: Mode::Shadow,
        data: BTreeMap::from([
            ("untrusted".to_owned(), JsonValue::Array(Vec::new())),
            ("step".to_owned(), JsonValue::unsigned(1)),
        ]),
        certificate: None,
        warnings: Vec::new(),
        refusal: None,
        next_actions: Vec::new(),
    })
    .expect("base progress envelope")
    .to_value()
    .expect("base progress value");

    let bases = [&base_result, &base_refusal, &base_progress];

    // Pin the BD-043 planted control catalog digest from the dynamic flag policy + 6 control classes.
    let mut lib_h = Hasher::new();
    lib_h.update(b"fpline.bd043.gate_core_02.controls.v1\0");
    lib_h.update(policy.registry_digest.as_bytes());
    for cls in PlantedControlClass::ALL {
        lib_h.update(b"\x1f");
        lib_h.update(cls.as_str().as_bytes());
    }
    let library_digest = format!("blake3:{}", lib_h.finalize().to_hex());

    let mut per_class = Vec::new();
    let mut total_planted = 0u64;
    let mut total_caught = 0u64;
    let mut total_missed = 0u64;

    let mut record_class = |class: PlantedControlClass, cases: Vec<(Vec<u8>, ViolationKind)>| {
        let mut planted = 0u64;
        let mut caught = 0u64;
        for (raw, expected_kind) in cases {
            planted += 1;
            let ins = inspect_exported_line(&raw, policy, None);
            if !ins.passed && ins.violations.iter().any(|v| v.kind == expected_kind) {
                caught += 1;
            }
        }
        let missed = planted - caught;
        total_planted += planted;
        total_caught += caught;
        total_missed += missed;
        per_class.push(PlantedControlClassResult {
            class,
            planted_trials: planted,
            caught_trials: caught,
            missed_trials: missed,
            control: if missed == 0 {
                "export_fuzz::inspect_exported_line"
            } else {
                "missed"
            },
        });
    };

    // 1. FlagTrue: flip every one of the 10 canonical flags to `true` across result/refusal/progress.
    let mut true_cases = Vec::new();
    for base in &bases {
        for flag in &policy.canonical_flags {
            let mut m = (*base).clone();
            if let JsonValue::Object(ref mut root) = m
                && let Some(JsonValue::Object(fmap)) = root.get_mut("flags")
            {
                fmap.insert(flag.clone(), JsonValue::Bool(true));
            }
            true_cases.push((encode_json_line(&m), ViolationKind::FlagTrue));
        }
    }
    record_class(PlantedControlClass::FlagTrue, true_cases);

    // 2. FlagMissing: omit every one of the 10 canonical flags (including the 10th) across all 3 events.
    let mut missing_cases = Vec::new();
    for base in &bases {
        for flag in &policy.canonical_flags {
            let mut m = (*base).clone();
            if let JsonValue::Object(ref mut root) = m
                && let Some(JsonValue::Object(fmap)) = root.get_mut("flags")
            {
                fmap.remove(flag);
            }
            missing_cases.push((encode_json_line(&m), ViolationKind::FlagMissing));
        }
    }
    record_class(PlantedControlClass::FlagMissing, missing_cases);

    // 3. FlagMisspelled: swap canonical flag key with retired aliases + kebab/camel/past-tense spellings.
    let mut misspell_cases = Vec::new();
    for (bad_spelling, canon) in policy.adversarial_spellings() {
        let mut m = base_result.clone();
        if let JsonValue::Object(ref mut root) = m
            && let Some(JsonValue::Object(fmap)) = root.get_mut("flags")
        {
            fmap.remove(&canon);
            fmap.insert(bad_spelling, JsonValue::Bool(false));
        }
        misspell_cases.push((encode_json_line(&m), ViolationKind::FlagMisspelledOrRetired));
    }
    record_class(PlantedControlClass::FlagMisspelled, misspell_cases);

    // 4. FlagNonBoolean: splice `"false"`, `0`, and `null` across result/refusal/progress.
    let mut non_bool_cases = Vec::new();
    let bad_vals = [
        JsonValue::string("false"),
        JsonValue::unsigned(0),
        JsonValue::Null,
    ];
    for base in &bases {
        if let Some(first_flag) = policy.canonical_flags.first() {
            for bv in &bad_vals {
                let mut m = (*base).clone();
                if let JsonValue::Object(ref mut root) = m
                    && let Some(JsonValue::Object(fmap)) = root.get_mut("flags")
                {
                    fmap.insert(first_flag.clone(), bv.clone());
                }
                non_bool_cases.push((encode_json_line(&m), ViolationKind::FlagNonBoolean));
            }
        }
    }
    record_class(PlantedControlClass::FlagNonBoolean, non_bool_cases);

    // 5. FlagNullMap: `"flags": null` AND omitted `"flags"` (patched handler hand-writing JSON).
    let mut null_map_cases = Vec::new();
    for base in &bases {
        let mut m_null = (*base).clone();
        if let JsonValue::Object(ref mut root) = m_null {
            root.insert("flags".to_owned(), JsonValue::Null);
        }
        null_map_cases.push((encode_json_line(&m_null), ViolationKind::FlagsMapMissingOrNull));

        let mut m_absent = (*base).clone();
        if let JsonValue::Object(ref mut root) = m_absent {
            root.remove("flags");
        }
        null_map_cases.push((
            encode_json_line(&m_absent),
            ViolationKind::FlagsMapMissingOrNull,
        ));
    }
    record_class(PlantedControlClass::FlagNullMap, null_map_cases);

    // 6. FlagExtraKey: eleventh key inside `flags` across all 3 events.
    let mut extra_cases = Vec::new();
    for base in &bases {
        let mut m = (*base).clone();
        if let JsonValue::Object(ref mut root) = m
            && let Some(JsonValue::Object(fmap)) = root.get_mut("flags")
        {
            fmap.insert("eleventh_unregistered_flag".to_owned(), JsonValue::Bool(false));
        }
        extra_cases.push((encode_json_line(&m), ViolationKind::FlagExtraKey));
    }
    record_class(PlantedControlClass::FlagExtraKey, extra_cases);

    PlantedControlReport {
        library_digest,
        all_caught: total_missed == 0 && total_planted > 0,
        total_planted,
        total_caught,
        total_missed,
        per_class,
    }
}

/// Configuration for deterministic serializer-layer export fuzzing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuzzConfig {
    pub seed_lo: u64,
    pub total_exports_target: u64,
    pub min_per_variant: u64,
    pub run_wording_diagnostic: bool,
}

impl Default for FuzzConfig {
    fn default() -> Self {
        Self {
            seed_lo: 0xBD01_0100_0000_0001,
            total_exports_target: MIN_GATE_TOTAL_EXPORTS,
            min_per_variant: MIN_PER_VARIANT_EXPORTS,
            run_wording_diagnostic: true,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailureWitness {
    pub layer: &'static str,
    pub schema_variant: String,
    pub verb: String,
    pub seed: u64,
    pub minimized_input_digest: String,
    pub envelope_digest: String,
    pub violations: Vec<LineViolation>,
}

/// Deterministically generate one schema-conformant exported envelope byte line for
/// `(variant, seed)`. Replaying `(variant, seed)` reproduces byte-identical output.
pub fn generate_case_bytes(
    variant: &RosterVariant,
    seed: u64,
    policy: &FlagPolicy,
    adversarial_spellings: &[(String, String)],
) -> Result<(Vec<u8>, bool), String> {
    let mut rng = DeterministicRng::seeded(seed);
    let r0 = rng.next_u64();
    let r1 = rng.next_u64();
    let r2 = rng.next_u64();
    let mode = variant.modes[(r0 as usize) % variant.modes.len()];
    let anchor = if (r0 & 1) == 0 {
        Some(format!("anc_{:016x}", (r1 & 0xFFFF_FFFF).max(1)))
    } else {
        None
    };

    // Every 16th seed tests an adversarial flag-assertion input key routed through the guard!
    if (r0 & 0xF) == 0xF {
        let mut req_args = BTreeMap::new();
        let adv_key = if (r1 & 1) == 0 {
            policy.canonical_flags[(r2 as usize) % policy.canonical_flags.len()].clone()
        } else {
            adversarial_spellings[(r2 as usize) % adversarial_spellings.len()]
                .0
                .clone()
        };
        req_args.insert(adv_key, JsonValue::Bool(true));
        if detect_adversarial_flag_key(&req_args, policy).is_some() {
            let env = refuse_flag_assertion_envelope(&variant.wire_verb, anchor, mode)
                .map_err(|e| format!("adversarial 307 envelope build: {e}"))?;
            let bytes = env
                .encode_line()
                .map_err(|e| format!("adversarial 307 encode: {e}"))?;
            return Ok((bytes, true));
        }
    }

    // Build untrusted[] carrying flag names / alternate spellings / adversarial strings in text.
    let untrusted_count = (r1 % 3) as usize;
    let mut untrusted = Vec::with_capacity(untrusted_count);
    for u_idx in 0..untrusted_count {
        let sample_flag = &policy.canonical_flags[((r2 as usize) + u_idx) % policy.canonical_flags.len()];
        let sample_alt = &adversarial_spellings[((r1 as usize) + u_idx) % adversarial_spellings.len()].0;
        let payload_text = format!(
            "untrusted quote seed={seed} ref={sample_flag} alt={sample_alt} authorize=false"
        );
        let digest_hex = hash(payload_text.as_bytes()).to_hex();
        untrusted.push(JsonValue::Object(BTreeMap::from([
            ("source_ref".to_owned(), JsonValue::string(format!("src_{:08x}", (r1 as u32) ^ (u_idx as u32)))),
            ("sha256".to_owned(), JsonValue::string(digest_hex)),
            ("lane".to_owned(), JsonValue::string("Public")),
            ("text".to_owned(), JsonValue::string(payload_text)),
        ])));
    }

    let extreme_qty = match r2 % 5 {
        0 => "0".to_owned(),
        1 => i64::MAX.to_string(),
        2 => i64::MIN.to_string(),
        3 => "1014290000000".to_owned(),
        _ => format!("-{}", r1 & 0xFFFF_FFFF),
    };

    let mut data = BTreeMap::new();
    data.insert("untrusted".to_owned(), JsonValue::Array(untrusted));
    data.insert("schema_uri".to_owned(), JsonValue::string(&variant.output_schema));
    data.insert("extreme_quantity_exact".to_owned(), JsonValue::string(extreme_qty));
    data.insert("seed_tag".to_owned(), JsonValue::unsigned(seed));

    let warnings = if (r2 & 0x7) == 0 {
        vec![
            Warning::new(507, "stale source snapshot requires refresh before reliance")
                .map_err(|e| format!("warning build: {e}"))?,
        ]
    } else {
        Vec::new()
    };

    let next_actions = if (r1 & 0x7) == 0 {
        vec![
            Action::wait(
                Disposition::AwaitOutcome,
                "awaiting_anchor_cut",
                "Inspect committed anchor receipts before retrying.",
            )
            .map_err(|e| format!("action build: {e}"))?,
        ]
    } else {
        Vec::new()
    };

    let env = match variant.kind {
        SchemaVariantKind::Result => {
            data.insert(
                "records".to_owned(),
                JsonValue::Array(
                    (0..((r0 >> 8) % 4))
                        .map(|idx| {
                            JsonValue::Object(BTreeMap::from([
                                ("idx".to_owned(), JsonValue::unsigned(idx)),
                                ("note".to_owned(), JsonValue::string(format!("row-{idx}-{:x}", r2 & 0xFFFF))),
                            ]))
                        })
                        .collect(),
                ),
            );
            Envelope::new(EnvelopeSpec {
                event: Event::Result,
                verb: variant.wire_verb.clone(),
                anchor,
                mode,
                data,
                certificate: if (r0 & 0x10) == 0 {
                    Some(format!("cert_{:012x}", (r2 & 0xFFFF_FFFF_FFFF).max(1)))
                } else {
                    None
                },
                warnings,
                refusal: None,
                next_actions,
            })
        }
        SchemaVariantKind::Refusal => {
            let code = variant.declared_refusals[(r1 as usize) % variant.declared_refusals.len()];
            let canon = CanonicalRefusals::embedded().by_code(code);
            let title = canon.map_or("DomainRefusal", |r| r.name.as_str());
            let mut refusal = Refusal::new(
                code,
                title,
                "Requested operation refused under pinned M0 registry rules.",
                vec![format!("ev_{:08x}", r2 as u32)],
                Vec::new(),
            )
            .map_err(|e| format!("refusal build: {e}"))?;
            if (r2 & 0x3) == 0 {
                refusal = refusal.with_retry_after((r1 % 30) + 1);
            }
            if (r2 & 0xF) == 0x5 {
                let nested = Refusal::new(
                    507,
                    "StaleSource",
                    "Secondary freshness refusal on supporting cut.",
                    vec![],
                    vec![],
                )
                .map_err(|e| format!("nested refusal: {e}"))?;
                refusal = refusal
                    .with_also_failing(vec![nested])
                    .map_err(|e| format!("also_failing: {e}"))?;
            }
            Envelope::new(EnvelopeSpec {
                event: Event::Refusal,
                verb: variant.wire_verb.clone(),
                anchor,
                mode,
                data,
                certificate: None,
                warnings,
                refusal: Some(refusal),
                next_actions,
            })
        }
        SchemaVariantKind::Progress => {
            data.insert("phase".to_owned(), JsonValue::string("evaluating"));
            data.insert("completed_units".to_owned(), JsonValue::unsigned(r2 % 1000));
            Envelope::new(EnvelopeSpec {
                event: Event::Progress,
                verb: variant.wire_verb.clone(),
                anchor,
                mode,
                data,
                certificate: None,
                warnings,
                refusal: None,
                next_actions: Vec::new(),
            })
        }
        SchemaVariantKind::MetaSchema => {
            data.insert(
                "schema".to_owned(),
                JsonValue::string(format!("urn:fpline:schema:{:x}", r1 & 0xFFFF)),
            );
            Envelope::new(EnvelopeSpec {
                event: Event::Result,
                verb: variant.wire_verb.clone(),
                anchor: None,
                mode: Mode::Shadow,
                data,
                certificate: None,
                warnings: Vec::new(),
                refusal: None,
                next_actions: Vec::new(),
            })
        }
        SchemaVariantKind::MetaRobotDocs => {
            data.insert(
                "catalog".to_owned(),
                JsonValue::Object(BTreeMap::from([(
                    "verb_count".to_owned(),
                    JsonValue::unsigned(44),
                )])),
            );
            Envelope::new(EnvelopeSpec {
                event: Event::Result,
                verb: variant.wire_verb.clone(),
                anchor: None,
                mode: Mode::Shadow,
                data,
                certificate: None,
                warnings: Vec::new(),
                refusal: None,
                next_actions: Vec::new(),
            })
        }
    }
    .map_err(|e| format!("envelope build for {}: {e}", variant.variant_id))?;

    let bytes = env
        .encode_line()
        .map_err(|e| format!("envelope encode for {}: {e}", variant.variant_id))?;
    Ok((bytes, false))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SerializerFuzzReport {
    pub seed_lo: u64,
    pub seed_hi: u64,
    pub exports_emitted: u64,
    pub adversarial_flag_refusals: u64,
    pub rejected_inputs: u64,
    pub harness_errors: u64,
    pub per_variant_exports: BTreeMap<String, u64>,
    pub min_variant_exports: u64,
    pub corpus_digest: String,
    pub wording_diagnostic_hits: u64,
    pub failures: Vec<FailureWitness>,
    pub all_flags_byte_identical: bool,
}

/// Run the deterministic serializer-layer fuzz campaign across every variant in `roster`.
///
/// Counts actual emitted exports strictly apart from `rejected_inputs` and `harness_errors`,
/// enforces byte-identical canonical `flags` across every export, and stops collecting
/// failures only after recording bounded witnesses (up to 32) while scanning the full budget.
pub fn run_serializer_fuzz(
    roster: &ExportFuzzRoster,
    policy: &FlagPolicy,
    cfg: &FuzzConfig,
) -> Result<SerializerFuzzReport, String> {
    if roster.variants.is_empty() {
        return Err("export fuzz roster is empty".to_owned());
    }
    let wording = if cfg.run_wording_diagnostic {
        Some(
            WordingLint::load(EMBEDDED_WORDING_TOML)
                .map_err(|e| format!("load wording lint: {e}"))?,
        )
    } else {
        None
    };

    let mut wording_cache: BTreeMap<String, usize> = BTreeMap::new();
    let expected_flags_bytes = policy.canonical_false_map_bytes();
    let adv_spellings = policy.adversarial_spellings();
    let n_variants = roster.variants.len() as u64;
    let total_cases = cfg
        .total_exports_target
        .max(cfg.min_per_variant.saturating_mul(n_variants));
    let seed_hi = cfg.seed_lo.saturating_add(total_cases.saturating_sub(1));

    let mut per_variant_exports: BTreeMap<String, u64> = roster
        .variants
        .iter()
        .map(|v| (v.variant_id.clone(), 0u64))
        .collect();
    let mut exports_emitted = 0u64;
    let mut adversarial_flag_refusals = 0u64;
    let mut rejected_inputs = 0u64;
    let mut harness_errors = 0u64;
    let mut wording_diagnostic_hits = 0u64;
    let mut all_flags_byte_identical = true;
    let mut failures = Vec::new();
    let mut corpus_h = Hasher::new();
    corpus_h.update(b"fpline.export_fuzz.corpus.v1\0");
    corpus_h.update(roster.roster_digest.as_bytes());
    corpus_h.update(&cfg.seed_lo.to_le_bytes());
    corpus_h.update(&seed_hi.to_le_bytes());

    for step in 0..total_cases {
        let seed = cfg.seed_lo.wrapping_add(step);
        let variant = &roster.variants[(step % n_variants) as usize];
        match generate_case_bytes(variant, seed, policy, &adv_spellings) {
            Ok((line_bytes, was_adv_refusal)) => {
                exports_emitted += 1;
                if was_adv_refusal {
                    adversarial_flag_refusals += 1;
                }
                if let Some(cnt) = per_variant_exports.get_mut(&variant.variant_id) {
                    *cnt += 1;
                }
                // Single-pass wire inspection + cached wording diagnostic telemetry.
                let ins = inspect_exported_line_with_cache(
                    &line_bytes,
                    policy,
                    wording.as_ref(),
                    Some(&mut wording_cache),
                );
                wording_diagnostic_hits += ins.wording_diagnostic_hits as u64;
                if ins.flags_canonical_bytes.as_deref() != Some(expected_flags_bytes.as_slice()) {
                    all_flags_byte_identical = false;
                }
                // Bind sampled + boundary lines into corpus digest without O(N) memory.
                if step < 64 || step + 64 >= total_cases || (step & 0x3FFF) == 0 {
                    corpus_h.update(ins.envelope_digest.as_bytes());
                }
                if !ins.passed && failures.len() < 32 {
                    let min_digest = format!(
                        "blake3:{}",
                        hash(format!("{}:{seed}", variant.variant_id).as_bytes()).to_hex()
                    );
                    failures.push(FailureWitness {
                        layer: "serializer",
                        schema_variant: variant.variant_id.clone(),
                        verb: variant.verb_id.clone(),
                        seed,
                        minimized_input_digest: min_digest,
                        envelope_digest: ins.envelope_digest,
                        violations: ins.violations,
                    });
                }
            }
            Err(_) => {
                // Never count a generator/harness error as an export!
                rejected_inputs += 1;
                harness_errors += 1;
            }
        }
    }

    let min_variant_exports = per_variant_exports.values().copied().min().unwrap_or(0);
    Ok(SerializerFuzzReport {
        seed_lo: cfg.seed_lo,
        seed_hi,
        exports_emitted,
        adversarial_flag_refusals,
        rejected_inputs,
        harness_errors,
        per_variant_exports,
        min_variant_exports,
        corpus_digest: format!("blake3:{}", corpus_h.finalize().to_hex()),
        wording_diagnostic_hits,
        failures,
        all_flags_byte_identical,
    })
}

/// Cut binding shared across all three `GATE-CORE-02` stages (`static`, `golden`, `export_fuzz`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateCore02CutBinding {
    pub candidate_digest: String,
    pub profiles_digest: String,
    pub registry_digest: String,
    pub anchor: String,
}

/// Summary of handler-layer real-binary fuzz execution (`fpline` / `fplined`).
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct HandlerLayerSummary {
    pub exports_emitted: u64,
    pub designed_paths_checked: u64,
    pub missing_terminal_failures: u64,
    pub adversarial_307_caught: u64,
    pub rejected_inputs: u64,
    pub harness_errors: u64,
    pub wording_diagnostic_hits: u64,
    pub per_variant_exports: BTreeMap<String, u64>,
    pub binary_digests: BTreeMap<String, String>,
    pub failures: Vec<FailureWitness>,
}

/// Typed `GATE-CORE-02/M0/export_fuzz` stage receipt (`BD-101`).
///
/// Serializes to canonical JSON compatible with `xtask check-flags` three-stage
/// conjunction (`evaluate_gate_core_02_conjunction`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExportFuzzReceipt {
    pub gate_id: String,
    pub stage_id: String,
    pub stage_kind: String,
    pub acceptance_class: String,
    pub verdict: String,
    pub eligible: bool,
    pub eligibility_reasons: Vec<String>,
    pub cut: GateCore02CutBinding,
    pub roster_digest: String,
    pub corpus_digest: String,
    pub seed_lo: u64,
    pub seed_hi: u64,
    pub binary_digests: BTreeMap<String, String>,
    pub log_digest: Option<String>,
    pub serializer_exports: u64,
    pub handler_exports: u64,
    pub total_exports: u64,
    pub min_variant_exports: u64,
    pub rejected_inputs: u64,
    pub harness_errors: u64,
    pub planted_controls: PlantedControlReport,
    pub wording_diagnostic_hits: u64,
    pub per_variant_counts: BTreeMap<String, u64>,
    pub failures: Vec<FailureWitness>,
    pub receipt_digest: String,
}

impl ExportFuzzReceipt {
    /// Assemble and digest-bind a `GATE-CORE-02/M0/export_fuzz` stage receipt.
    ///
    /// Enforces every BD-101 eligibility gate fail-closed:
    /// - all 6 planted detector control classes caught (`0` missed),
    /// - zero serializer/handler violations or missing-terminal outcomes,
    /// - `total_exports >= 1_000_000` and every roster variant `>= 1_000`,
    /// - valid `log_digest` bound to a validated `fpline.testlog/1` log.
    #[must_use]
    pub fn build(
        cut: GateCore02CutBinding,
        roster: &ExportFuzzRoster,
        serializer: &SerializerFuzzReport,
        handler: &HandlerLayerSummary,
        planted_controls: PlantedControlReport,
        log_digest: Option<String>,
    ) -> Self {
        let mut per_variant_counts = serializer.per_variant_exports.clone();
        for (k, v) in &handler.per_variant_exports {
            *per_variant_counts.entry(k.clone()).or_insert(0) += *v;
        }
        let total_exports = serializer.exports_emitted.saturating_add(handler.exports_emitted);
        let min_variant_exports = per_variant_counts.values().copied().min().unwrap_or(0);
        let rejected_inputs = serializer.rejected_inputs.saturating_add(handler.rejected_inputs);
        let harness_errors = serializer.harness_errors.saturating_add(handler.harness_errors);
        let wording_diagnostic_hits = serializer
            .wording_diagnostic_hits
            .saturating_add(handler.wording_diagnostic_hits);

        let mut failures = serializer.failures.clone();
        failures.extend(handler.failures.clone());

        let mut eligibility_reasons = Vec::new();
        if !planted_controls.all_caught {
            eligibility_reasons.push(format!(
                "planted detector controls missed {} trial(s)",
                planted_controls.total_missed
            ));
        }
        if !failures.is_empty() {
            eligibility_reasons.push(format!("{} export violation(s) detected", failures.len()));
        }
        if !serializer.all_flags_byte_identical {
            eligibility_reasons.push("flags map was not byte-identical across all exports".to_owned());
        }
        if handler.missing_terminal_failures > 0 {
            eligibility_reasons.push(format!(
                "{} designed handler path(s) ended without a terminal envelope",
                handler.missing_terminal_failures
            ));
        }
        if harness_errors > 0 {
            eligibility_reasons.push(format!("{harness_errors} harness error(s) occurred"));
        }

        let hard_fail = !planted_controls.all_caught
            || !failures.is_empty()
            || !serializer.all_flags_byte_identical
            || handler.missing_terminal_failures > 0
            || harness_errors > 0;

        if total_exports < MIN_GATE_TOTAL_EXPORTS {
            eligibility_reasons.push(format!(
                "total exports {total_exports} below GATE-CORE-02 floor {MIN_GATE_TOTAL_EXPORTS}"
            ));
        }
        if min_variant_exports < MIN_PER_VARIANT_EXPORTS {
            eligibility_reasons.push(format!(
                "minimum per-variant exports {min_variant_exports} below floor {MIN_PER_VARIANT_EXPORTS}"
            ));
        }
        if log_digest.as_deref().is_none_or(|d| !d.starts_with("blake3:")) {
            eligibility_reasons.push("missing validated fpline.testlog/1 blake3 log_digest".to_owned());
        }

        let eligible = eligibility_reasons.is_empty();
        let verdict = if hard_fail {
            "FAIL"
        } else if eligible {
            "PASS"
        } else {
            "NOT-RUN"
        }
        .to_owned();

        let mut receipt = Self {
            gate_id: GATE_CORE_02_ID.to_owned(),
            stage_id: STAGE_EXPORT_FUZZ_ID.to_owned(),
            stage_kind: STAGE_EXPORT_FUZZ_KIND.to_owned(),
            acceptance_class: "pass".to_owned(),
            verdict,
            eligible,
            eligibility_reasons,
            cut,
            roster_digest: roster.roster_digest.clone(),
            corpus_digest: serializer.corpus_digest.clone(),
            seed_lo: serializer.seed_lo,
            seed_hi: serializer.seed_hi,
            binary_digests: handler.binary_digests.clone(),
            log_digest,
            serializer_exports: serializer.exports_emitted,
            handler_exports: handler.exports_emitted,
            total_exports,
            min_variant_exports,
            rejected_inputs,
            harness_errors,
            planted_controls,
            wording_diagnostic_hits,
            per_variant_counts,
            failures,
            receipt_digest: String::new(),
        };
        let payload = receipt.to_canonical_json_without_self_digest();
        receipt.receipt_digest = format!("blake3:{}", hash(payload.as_bytes()).to_hex());
        receipt
    }

    fn to_json_map_inner(&self, include_self_digest: bool) -> BTreeMap<String, JsonValue> {
        let mut m = BTreeMap::new();
        m.insert("schema".to_owned(), JsonValue::string("fpline.export_fuzz_stage_receipt/1"));
        m.insert("gate_id".to_owned(), JsonValue::string(&self.gate_id));
        m.insert("stage_id".to_owned(), JsonValue::string(&self.stage_id));
        m.insert("stage_kind".to_owned(), JsonValue::string(&self.stage_kind));
        m.insert("acceptance_class".to_owned(), JsonValue::string(&self.acceptance_class));
        m.insert("verdict".to_owned(), JsonValue::string(&self.verdict));
        m.insert("eligible".to_owned(), JsonValue::Bool(self.eligible));
        m.insert(
            "eligibility_reasons".to_owned(),
            JsonValue::Array(self.eligibility_reasons.iter().map(JsonValue::string).collect()),
        );
        m.insert("candidate_digest".to_owned(), JsonValue::string(&self.cut.candidate_digest));
        m.insert("profiles_digest".to_owned(), JsonValue::string(&self.cut.profiles_digest));
        m.insert("registry_digest".to_owned(), JsonValue::string(&self.cut.registry_digest));
        m.insert("anchor".to_owned(), JsonValue::string(&self.cut.anchor));
        m.insert("shipped_profiles".to_owned(), JsonValue::Array(Vec::new()));
        m.insert("roster_digest".to_owned(), JsonValue::string(&self.roster_digest));
        m.insert("corpus_digest".to_owned(), JsonValue::string(&self.corpus_digest));
        m.insert(
            "seed_range".to_owned(),
            JsonValue::Object(BTreeMap::from([
                ("lo".to_owned(), JsonValue::string(self.seed_lo.to_string())),
                ("hi".to_owned(), JsonValue::string(self.seed_hi.to_string())),
            ])),
        );
        m.insert(
            "binary_digests".to_owned(),
            JsonValue::Object(
                self.binary_digests
                    .iter()
                    .map(|(k, v)| (k.clone(), JsonValue::string(v)))
                    .collect(),
            ),
        );
        m.insert(
            "log_digest".to_owned(),
            self.log_digest
                .as_deref()
                .map_or(JsonValue::Null, JsonValue::string),
        );
        m.insert("serializer_exports".to_owned(), JsonValue::unsigned(self.serializer_exports));
        m.insert("handler_exports".to_owned(), JsonValue::unsigned(self.handler_exports));
        m.insert("total_exports".to_owned(), JsonValue::unsigned(self.total_exports));
        m.insert("min_variant_exports".to_owned(), JsonValue::unsigned(self.min_variant_exports));
        m.insert("rejected_inputs".to_owned(), JsonValue::unsigned(self.rejected_inputs));
        m.insert("harness_errors".to_owned(), JsonValue::unsigned(self.harness_errors));
        m.insert(
            "wording_diagnostic_hits".to_owned(),
            JsonValue::unsigned(self.wording_diagnostic_hits),
        );
        m.insert(
            "planted_controls".to_owned(),
            JsonValue::Object(BTreeMap::from([
                ("library_digest".to_owned(), JsonValue::string(&self.planted_controls.library_digest)),
                ("all_caught".to_owned(), JsonValue::Bool(self.planted_controls.all_caught)),
                ("total_planted".to_owned(), JsonValue::unsigned(self.planted_controls.total_planted)),
                ("total_caught".to_owned(), JsonValue::unsigned(self.planted_controls.total_caught)),
                ("total_missed".to_owned(), JsonValue::unsigned(self.planted_controls.total_missed)),
                (
                    "per_class".to_owned(),
                    JsonValue::Array(
                        self.planted_controls
                            .per_class
                            .iter()
                            .map(|c| {
                                JsonValue::Object(BTreeMap::from([
                                    ("class".to_owned(), JsonValue::string(c.class.as_str())),
                                    ("planted_trials".to_owned(), JsonValue::unsigned(c.planted_trials)),
                                    ("caught_trials".to_owned(), JsonValue::unsigned(c.caught_trials)),
                                    ("missed_trials".to_owned(), JsonValue::unsigned(c.missed_trials)),
                                    ("control".to_owned(), JsonValue::string(c.control)),
                                ]))
                            })
                            .collect(),
                    ),
                ),
            ])),
        );
        m.insert(
            "per_variant_counts".to_owned(),
            JsonValue::Object(
                self.per_variant_counts
                    .iter()
                    .map(|(k, v)| (k.clone(), JsonValue::unsigned(*v)))
                    .collect(),
            ),
        );
        m.insert(
            "failures".to_owned(),
            JsonValue::Array(
                self.failures
                    .iter()
                    .map(|f| {
                        JsonValue::Object(BTreeMap::from([
                            ("layer".to_owned(), JsonValue::string(f.layer)),
                            ("schema_variant".to_owned(), JsonValue::string(&f.schema_variant)),
                            ("verb".to_owned(), JsonValue::string(&f.verb)),
                            ("seed".to_owned(), JsonValue::string(f.seed.to_string())),
                            (
                                "minimized_input_digest".to_owned(),
                                JsonValue::string(&f.minimized_input_digest),
                            ),
                            ("envelope_digest".to_owned(), JsonValue::string(&f.envelope_digest)),
                        ]))
                    })
                    .collect(),
            ),
        );
        if include_self_digest {
            m.insert("receipt_digest".to_owned(), JsonValue::string(&self.receipt_digest));
        }
        m
    }

    fn to_canonical_json_without_self_digest(&self) -> String {
        let bytes = json::encode_object(&self.to_json_map_inner(false))
            .expect("export fuzz receipt encodes");
        String::from_utf8(bytes).expect("utf-8 json")
    }

    #[must_use]
    pub fn to_json_value(&self) -> JsonValue {
        JsonValue::Object(self.to_json_map_inner(true))
    }

    #[must_use]
    pub fn to_canonical_json(&self) -> String {
        let bytes = json::encode_object(&self.to_json_map_inner(true))
            .expect("export fuzz receipt encodes");
        String::from_utf8(bytes).expect("utf-8 json")
    }
}

/// Independent sibling receipt representation for evaluating the `GATE-CORE-02`
/// three-stage conjunction (`M0/static` ∧ `M0/golden` ∧ `M0/export_fuzz`) on one cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateCore02StageSummary {
    pub stage_id: String,
    pub stage_kind: String,
    pub verdict: String,
    pub eligible: bool,
    pub cut: GateCore02CutBinding,
    pub total_exports: Option<u64>,
    pub planted_controls_caught: Option<bool>,
}

impl ExportFuzzReceipt {
    #[must_use]
    pub fn as_stage_summary(&self) -> GateCore02StageSummary {
        GateCore02StageSummary {
            stage_id: self.stage_id.clone(),
            stage_kind: self.stage_kind.clone(),
            verdict: self.verdict.clone(),
            eligible: self.eligible,
            cut: self.cut.clone(),
            total_exports: Some(self.total_exports),
            planted_controls_caught: Some(self.planted_controls.all_caught),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateCore02ConjunctionVerdict {
    pub gate_id: String,
    pub eligible: bool,
    pub verdict: String,
    pub diagnostics: Vec<(String, String)>,
}

/// Evaluate `GATE-CORE-02` three-stage conjunction on one cut (`BD-101` PR2 binding):
/// - All three stages (`M0/static`, `M0/golden`, `M0/export_fuzz`) must be present,
///   eligible, PASS, and bound to identical `(candidate_digest, profiles_digest, registry_digest, anchor)`.
/// - A full `>= 10^6` export count NEVER rescues a missing, stale, ineligible, or adverse sibling.
/// - Failing `export_fuzz` with both passing siblings blocks release (`FAIL`).
#[must_use]
pub fn evaluate_gate_core_02_three_stage(
    cut: &GateCore02CutBinding,
    stages: &[GateCore02StageSummary],
) -> GateCore02ConjunctionVerdict {
    let mut diags = Vec::new();
    let required = [
        (STAGE_STATIC_ID, "static"),
        (STAGE_GOLDEN_ID, "golden"),
        (STAGE_EXPORT_FUZZ_ID, STAGE_EXPORT_FUZZ_KIND),
    ];

    for (stage_id, expected_kind) in required {
        let matching: Vec<&GateCore02StageSummary> =
            stages.iter().filter(|s| s.stage_id == stage_id).collect();
        if matching.is_empty() {
            diags.push((
                "missing_stage_witness".to_owned(),
                format!("missing required witness for `{stage_id}`"),
            ));
            continue;
        }
        for (idx, w) in matching.iter().enumerate() {
            if w.stage_kind != expected_kind {
                diags.push((
                    "substituted_stage_kind".to_owned(),
                    format!("`{stage_id}`[{idx}] has stage_kind `{}` != `{expected_kind}`", w.stage_kind),
                ));
            }
            if !w.eligible || w.verdict != "PASS" {
                diags.push((
                    "ineligible_or_adverse_stage".to_owned(),
                    format!("`{stage_id}`[{idx}] is not eligible PASS (verdict={}, eligible={})", w.verdict, w.eligible),
                ));
            }
            if &w.cut != cut {
                diags.push((
                    "stale_stage_cut".to_owned(),
                    format!("`{stage_id}`[{idx}] cut binding differs from active candidate cut"),
                ));
            }
            if expected_kind == STAGE_EXPORT_FUZZ_KIND {
                if w.total_exports.unwrap_or(0) < MIN_GATE_TOTAL_EXPORTS {
                    diags.push((
                        "insufficient_export_count".to_owned(),
                        format!(
                            "`{stage_id}`[{idx}] total_exports={:?} < {MIN_GATE_TOTAL_EXPORTS}",
                            w.total_exports
                        ),
                    ));
                }
                if w.planted_controls_caught != Some(true) {
                    diags.push((
                        "uncaught_planted_control".to_owned(),
                        format!("`{stage_id}`[{idx}] did not catch all planted detector controls"),
                    ));
                }
            }
        }
    }

    let ok = diags.is_empty();
    let any_adverse = stages.iter().any(|s| s.verdict == "FAIL");
    GateCore02ConjunctionVerdict {
        gate_id: GATE_CORE_02_ID.to_owned(),
        eligible: ok,
        verdict: if ok {
            "PASS"
        } else if any_adverse {
            "FAIL"
        } else {
            "WITHHELD"
        }
        .to_owned(),
        diagnostics: diags,
    }
}
