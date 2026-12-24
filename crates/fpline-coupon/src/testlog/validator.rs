//! Full `V-01..V-22` validator for `fpline.testlog/1` (`BD-042`, `§57.2`).
//!
//! Enforces strict isolated single-rule attribution & secondary-check suppression:
//! missing required key -> `V-01`, unsupported `schema` version -> `V-03`, forbidden
//! numeric representation / `NaN` / `-0.0` -> `V-17`, missing `expected.src` -> `V-19`.

use super::{
    BUILTIN_EXEC_BINS, CrashPack, ExecOutcome, canonical_f64_parts, inputs_digest,
    is_allowed_env_key, is_secret_env_key, push_json_str, trace_digest_bytes, write_value_json,
};
use crate::mutation::FaultLibrary;
use crate::runner::ToleranceTable;
use fpline_claim::Label;
use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_formats::CodecError;
use fpline_formats::testlog::{
    KEYS, MAX_LOG_BYTES, MAX_RECORD_BYTES, Record, SCHEMA, Value, parse_source_json,
    is_valid_run_id, is_valid_ts, is_valid_u64_str,
};
use fpline_formats::unicode::is_nfc;
use fpline_object::CasStore;
use fpline_registry::canonical::{CanonicalGates, CanonicalRefusals};
use std::collections::{BTreeMap, BTreeSet};

const LITERAL_TOL_KEYS: [&str; 6] = [
    "tolerance",
    "tol",
    "abs_tol",
    "rel_tol",
    "epsilon",
    "tolerance_value",
];

/// Every validator rule `V-01`..`V-22` of `BD-042`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RuleId {
    V01, V02, V03, V04, V05, V06, V07, V08, V09, V10, V11,
    V12, V13, V14, V15, V16, V17, V18, V19, V20, V21, V22,
}

impl RuleId {
    pub const ALL: [Self; 22] = [
        Self::V01, Self::V02, Self::V03, Self::V04, Self::V05, Self::V06, Self::V07, Self::V08,
        Self::V09, Self::V10, Self::V11, Self::V12, Self::V13, Self::V14, Self::V15, Self::V16,
        Self::V17, Self::V18, Self::V19, Self::V20, Self::V21, Self::V22,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V01 => "V-01", Self::V02 => "V-02", Self::V03 => "V-03", Self::V04 => "V-04",
            Self::V05 => "V-05", Self::V06 => "V-06", Self::V07 => "V-07", Self::V08 => "V-08",
            Self::V09 => "V-09", Self::V10 => "V-10", Self::V11 => "V-11", Self::V12 => "V-12",
            Self::V13 => "V-13", Self::V14 => "V-14", Self::V15 => "V-15", Self::V16 => "V-16",
            Self::V17 => "V-17", Self::V18 => "V-18", Self::V19 => "V-19", Self::V20 => "V-20",
            Self::V21 => "V-21", Self::V22 => "V-22",
        }
    }

    /// Gate-citation refusal token (`log_invalid:<V-id>`, `BD-097`/`BD-042`).
    #[must_use]
    pub fn log_invalid_reason(self) -> String {
        format!("log_invalid:{}", self.as_str())
    }
}

/// Single validator finding attributing a defect to `(seq, rule, key)`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationFailure {
    pub seq: u64,
    pub rule: RuleId,
    pub key: String,
    pub detail: String,
    pub refusal_code: Option<u16>,
}

/// Structured validator report (`{log_digest, cas_root, trace_digest, valid, counts, failures}`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationReport {
    /// Flat BLAKE3 digest (`blake3:<64hex>`) over exact raw NDJSON disk bytes.
    pub log_digest: String,
    /// `FMT-CAS-1` Merkle root digest (`blake3:<64hex>`) matching `CasStore::put_bytes`.
    pub cas_root: String,
    pub trace_digest: Option<String>,
    pub valid: bool,
    pub counts: (u64, u64, u64, u64),
    pub failures: Vec<ValidationFailure>,
}

impl ValidationReport {
    /// Exit code per `BD-042`: `0` when valid, `8` (`ExitCode::Verification`) when invalid.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        if self.valid { 0 } else { 8 }
    }

    /// Render canonical single-line NDJSON report.
    #[must_use]
    pub fn to_ndjson_line(&self) -> String {
        let td = match &self.trace_digest {
            Some(s) => format!("\"{s}\""),
            None => "null".to_owned(),
        };
        let (n, pass, fail, nr) = self.counts;
        let mut out = format!(
            "{{\"log_digest\":\"{}\",\"cas_root\":\"{}\",\"trace_digest\":{td},\"valid\":{},\"counts\":{{\"n\":\"{n}\",\"pass\":\"{pass}\",\"fail\":\"{fail}\",\"not_run\":\"{nr}\"}},\"failures\":[",
            self.log_digest, self.cas_root, self.valid
        );
        for (i, f) in self.failures.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let (mut ks, mut ds) = (String::new(), String::new());
            push_json_str(&mut ks, &f.key);
            push_json_str(&mut ds, &f.detail);
            out.push_str(&format!(
                "{{\"seq\":{},\"rule\":\"{}\",\"key\":{ks},\"detail\":{ds}",
                f.seq,
                f.rule.as_str()
            ));
            if let Some(code) = f.refusal_code {
                out.push_str(&format!(",\"refusal_code\":\"FPLINE-REF-{code:03}\""));
            }
            out.push('}');
        }
        out.push_str("]}\n");
        out
    }
}

/// Pinned read-only evidence inputs supplied to [`validate_log_bytes`].
#[derive(Default)]
pub struct ValidationContext<'a> {
    pub tolerances: Option<&'a ToleranceTable>,
    pub extra_tolerance_ids: BTreeSet<String>,
    pub fault_library: Option<&'a dyn FaultLibrary>,
    pub canaries: BTreeSet<String>,
    pub sealed_seed_markers: BTreeSet<String>,
    pub ungated_not_run_reasons: BTreeSet<String>,
    pub known_fixture_bins: BTreeSet<String>,
    /// Verifier pins for run.start, including daemons without their own exec row.
    pub expected_bin_digests: BTreeMap<String, String>,
    pub cas: Option<&'a CasStore>,
    /// Trusted run.start pins supplied by the verifier, independent of the log.
    pub expected_inputs: BTreeMap<String, String>,
    /// Existing BD-041 store for read-only verification of oracle sources.
    pub oracle_store: Option<&'a std::path::Path>,
    /// Required interior step names. Each occurrence must carry its evidence.
    pub require_exec_steps: BTreeSet<String>,
    pub require_fault_steps: BTreeSet<String>,
}

impl<'a> ValidationContext<'a> {
    pub(crate) fn clone_with_cas<'b>(&'b self, cas: Option<&'b CasStore>) -> ValidationContext<'b>
    where
        'a: 'b,
    {
        ValidationContext {
            tolerances: self.tolerances,
            extra_tolerance_ids: self.extra_tolerance_ids.clone(),
            fault_library: self.fault_library,
            canaries: self.canaries.clone(),
            sealed_seed_markers: self.sealed_seed_markers.clone(),
            ungated_not_run_reasons: self.ungated_not_run_reasons.clone(),
            known_fixture_bins: self.known_fixture_bins.clone(),
            expected_bin_digests: self.expected_bin_digests.clone(),
            cas: cas.or(self.cas),
            expected_inputs: self.expected_inputs.clone(),
            oracle_store: self.oracle_store,
            require_exec_steps: self.require_exec_steps.clone(),
            require_fault_steps: self.require_fault_steps.clone(),
        }
    }

    fn has_tolerance(&self, id: &str) -> bool {
        self.extra_tolerance_ids.contains(id)
            || self.tolerances.is_some_and(|t| t.lookup(id).is_ok())
    }
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_digest_str(s: &str, blake3_only: bool) -> bool {
    s.strip_prefix("blake3:")
        .or_else(|| if blake3_only { None } else { s.strip_prefix("sha256:") })
        .is_some_and(is_hex64)
}

fn is_valid_bead(s: &str) -> bool {
    s.strip_prefix("BD-")
        .is_some_and(|t| (3..=4).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()))
}

fn is_valid_step(s: &str) -> bool {
    !s.is_empty()
        && s.split('.').all(|seg| {
            !seg.is_empty()
                && seg.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

fn is_valid_decision(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

fn is_neg_zero_str(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('-') else {
        return false;
    };
    let (sig, exp) = match rest.find(['e', 'E']) {
        Some(pos) => (&rest[..pos], Some(&rest[pos + 1..])),
        None => (rest, None),
    };
    if let Some(e) = exp {
        let ed = e.strip_prefix(['+', '-']).unwrap_or(e);
        if ed.is_empty() || !ed.bytes().all(|c| c.is_ascii_digit()) {
            return false;
        }
    }
    if sig == "0" {
        return true;
    }
    sig.strip_prefix("0.")
        .is_some_and(|frac| !frac.is_empty() && frac.bytes().all(|c| c == b'0'))
}

fn has_unquoted_nonfinite_token(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut in_str = false;
    let mut esc = false;
    while i < b.len() {
        let c = b[i];
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            i += 1;
            continue;
        }
        let tail = &b[i..];
        let matched = [b"NaN".as_slice(), b"Infinity".as_slice(), b"-Infinity".as_slice(), b"+Infinity".as_slice()]
            .into_iter()
            .find(|tok| tail.starts_with(tok));
        if let Some(tok) = matched {
            let prev_ok = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
            let after = i + tok.len();
            let next_ok = after == b.len() || !(b[after].is_ascii_alphanumeric() || b[after] == b'_');
            if prev_ok && next_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn matches_stage_pattern(pattern: &str, candidate: &str) -> bool {
    if candidate.is_empty()
        || candidate.contains('<')
        || candidate.contains('>')
        || candidate.bytes().any(|b| b <= 0x20 || b == 0x7f)
    {
        return false;
    }
    if pattern == candidate {
        return true;
    }
    if !pattern.contains('<') {
        return false;
    }
    let p_segs: Vec<&str> = pattern.split('/').collect();
    let c_segs: Vec<&str> = candidate.split('/').collect();
    if p_segs.len() != c_segs.len() {
        return false;
    }
    p_segs.iter().copied().zip(c_segs.iter().copied()).all(|(ps, cs)| {
        if ps.starts_with('<') && ps.ends_with('>') && ps.len() > 2 {
            !cs.is_empty()
                && cs != "."
                && cs != ".."
                && !cs.contains("..")
                && !cs.contains('<')
                && !cs.contains('>')
                && cs.bytes().all(|b| b > 0x20 && b != 0x7f)
        } else {
            ps == cs
        }
    })
}

fn is_nonneg_json_number_syntax(s: &str) -> bool {
    if s.is_empty() || s.starts_with('-') {
        return false;
    }
    s.parse::<f64>().is_ok_and(|x| x.is_finite() && x >= 0.0)
}

fn is_valid_elapsed_num(s: &str) -> bool {
    if s.starts_with('-') || s.is_empty() {
        return false;
    }
    let mut parts = s.split('.');
    let Some(w) = parts.next() else { return false };
    if w.is_empty() || !w.bytes().all(|b| b.is_ascii_digit()) || (w.len() > 1 && w.starts_with('0')) {
        return false;
    }
    match (parts.next(), parts.next()) {
        (None, None) => true,
        (Some(f), None) => {
            !f.is_empty()
                && f.len() <= 3
                && f.bytes().all(|b| b.is_ascii_digit())
                && !(f.len() > 1 && f.ends_with('0'))
        }
        _ => false,
    }
}

/// Detect `BD-011` secret token shapes in a UTF-8 string (`V-14`).
/// Operates strictly on raw bytes so multi-byte UTF-8 text never panics on char boundaries.
#[must_use]
pub fn is_secret_hit(s: &str) -> bool {
    if s.contains("BEGIN PRIVATE KEY")
        || s.contains("BEGIN RSA PRIVATE KEY")
        || s.contains("BEGIN EC PRIVATE KEY")
        || s.contains("BEGIN DSA PRIVATE KEY")
        || s.contains("BEGIN OPENSSH PRIVATE KEY")
        || s.contains("BEGIN ENCRYPTED PRIVATE KEY")
        || s.contains("BEGIN PGP PRIVATE KEY BLOCK")
    {
        return true;
    }
    let b = s.as_bytes();
    for i in 0..b.len() {
        let left_bound = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        if !left_bound {
            continue;
        }
        let tail = &b[i..];
        if (tail.starts_with(b"AKIA") || tail.starts_with(b"ASIA"))
            && tail.len() >= 20
            && tail[4..20].iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return true;
        }
        if [b"ghp_", b"gho_", b"ghu_", b"ghs_", b"ghr_"]
            .iter()
            .any(|pfx| tail.starts_with(*pfx))
            && tail.len() >= 40
            && tail[4..40].iter().all(u8::is_ascii_alphanumeric)
        {
            return true;
        }
        if let Some(after_pat) = tail.strip_prefix(b"github_pat_") {
            let run = after_pat
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
                .count();
            if run >= 22 {
                return true;
            }
        }
        if let Some(after_sk) = tail.strip_prefix(b"sk-") {
            let rest = after_sk
                .strip_prefix(b"proj-")
                .or_else(|| after_sk.strip_prefix(b"ant-"))
                .unwrap_or(after_sk);
            let run = rest
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_' || **c == b'-')
                .count();
            if run >= 16 {
                return true;
            }
        }
        if tail.len() > 7
            && tail[..6].eq_ignore_ascii_case(b"bearer")
            && matches!(tail[6], b' ' | b'\t')
        {
            let rest_start = 6 + tail[6..].iter().take_while(|&&c| matches!(c, b' ' | b'\t')).count();
            let run = tail[rest_start..]
                .iter()
                .take_while(|c| {
                    c.is_ascii_alphanumeric() || matches!(**c, b'.' | b'_' | b'-' | b'+' | b'/' | b'=')
                })
                .count();
            if run >= 20 {
                return true;
            }
        }
    }
    false
}

fn push_fail(out: &mut Vec<ValidationFailure>, seq: u64, rule: RuleId, key: &str, detail: impl Into<String>, refusal_code: Option<u16>) {
    out.push(ValidationFailure { seq, rule, key: key.to_owned(), detail: detail.into(), refusal_code });
}

fn check_refusal_pair(code_str: &str, title: &str, refusals: &CanonicalRefusals, seq: u64, key: &str, out: &mut Vec<ValidationFailure>) {
    let Some(tail) = code_str.strip_prefix("FPLINE-REF-") else {
        push_fail(out, seq, RuleId::V09, key, format!("malformed refusal code `{code_str}`"), None);
        return;
    };
    if tail.len() != 3 || !tail.bytes().all(|c| c.is_ascii_digit()) {
        push_fail(out, seq, RuleId::V09, key, format!("refusal code must have 3 ASCII digits: `{code_str}`"), None);
        return;
    }
    let Ok(num) = tail.parse::<u16>() else {
        push_fail(out, seq, RuleId::V09, key, format!("non-numeric refusal code `{code_str}`"), None);
        return;
    };
    if let Some(tomb) = refusals.tombstone(num) {
        push_fail(out, seq, RuleId::V09, key, format!("tombstoned refusal `{code_str}` (use {})", tomb.use_instead), None);
        return;
    }
    match refusals.by_code(num) {
        None => push_fail(out, seq, RuleId::V09, key, format!("unknown refusal code `{code_str}`"), None),
        Some(row) if row.name != title => push_fail(out, seq, RuleId::V09, key, format!("refusal title mismatch for `{code_str}`: expected `{}`, got `{title}`", row.name), None),
        Some(_) => {}
    }
}

fn is_candidate_src(src: &str) -> bool {
    let lc = src.to_ascii_lowercase();
    lc.starts_with("candidate:")
        || lc.starts_with("self:")
        || lc.starts_with("observed:")
        || lc == "candidate"
        || lc == "self"
        || lc.contains("fpline-candidate")
        || lc.starts_with("fpline:")
        || lc.starts_with("fplined:")
}

fn is_valid_expected_src(src: &str) -> bool {
    if src.is_empty() || is_candidate_src(src) {
        return false;
    }
    ["oracle:", "fixture:", "gate_row:", "spec:"]
        .iter()
        .any(|pfx| src.strip_prefix(pfx).is_some_and(|rest| !rest.trim().is_empty()))
}

/// A BD-041 capture is identified by its record digest. The index digest
/// pins which versions were active, while the output root binds a scalar
/// to the exact bytes used by the independent producer.
#[derive(Default)]
pub(super) struct OracleChecks {
    outputs: BTreeMap<String, (Digest, Digest)>,
}

impl OracleChecks {
    pub(super) fn verify(
        &mut self,
        ctx: &ValidationContext<'_>,
        manifest: &BTreeMap<String, String>,
        inputs: &BTreeMap<String, String>,
        expected: &Value,
        require_evidence: bool,
    ) -> Result<(), &'static str> {
        let source = expected.get("src").and_then(Value::as_str).and_then(|s| s.strip_prefix("oracle:"));
        let Some(source) = source else {
            return if inputs.contains_key("oracle_record") {
                Err("pinned capture requires an oracle source")
            } else {
                Ok(())
            };
        };
        // Legacy analytic and file references are shape-only. Never silently
        // downgrade a versioned or digest-pinned capture to a string check.
        if !require_evidence && ctx.oracle_store.is_none()
            && !inputs.contains_key("oracle_record") && !source.contains('@')
        {
            return Ok(());
        }
        let root = ctx.oracle_store.ok_or("capture verification requires an oracle store")?;
        let (id, version) = match source.split_once('@') {
            Some((id, raw)) => {
                let version = raw.parse::<u32>().ok().filter(|v| *v != 0 && v.to_string() == raw)
                    .ok_or("invalid capture version")?;
                (id, Some(version))
            }
            None => (source, None),
        };
        if id.is_empty() || id.trim() != id {
            return Err("invalid capture id");
        }
        let record_pin = inputs.get("oracle_record").ok_or("missing capture record pin")?;
        let digest = record_pin.strip_prefix("blake3:").and_then(|s| Digest::parse_hex(s).ok())
            .ok_or("invalid capture record pin")?;
        let index = manifest.get("oracles").ok_or("missing oracle index pin")?;
        if inputs.get("oracles").is_some_and(|pin| pin != index) {
            return Err("step and run cite different oracle indexes");
        }
        let output = if let Some(&(prior, output)) = self.outputs.get(source) {
            if prior != digest {
                return Err("conflicting pins for the same capture");
            }
            output
        } else {
            let capture = fpline_object::capture::inspect_capture(root, id, version, Some(digest))
                .map_err(|_| "capture unavailable or failed record or payload verification")?;
            if *index != format!("blake3:{}", capture.index_digest.to_hex()) {
                return Err("oracle index does not match run.start");
            }
            let output = Digest::from_bytes(capture.record.outputs_digest);
            self.outputs.insert(source.to_owned(), (digest, output));
            output
        };
        let value = expected.get("v").and_then(Value::as_str).ok_or("missing capture expectation")?;
        match expected.get("t").and_then(Value::as_str) {
            Some("digest") if value == record_pin => Ok(()),
            Some("exact") => {
                let basis = expected.get("basis").and_then(Value::as_str).ok_or("missing KA basis")?;
                let row = ctx.tolerances.and_then(|t| t.lookup(basis).ok()).ok_or("unregistered KA basis")?;
                if expected.get("scale") != Some(&Value::unsigned(u64::from(row.scale)))
                    || expected.get("kind").and_then(Value::as_str) != Some(row.qoi.as_str())
                {
                    return Err("quantity does not match the registered KA scale and kind");
                }
                if fpline_object::build_merkle_layout(value.as_bytes()).root != output {
                    return Err("expected mantissa does not match the captured output");
                }
                Ok(())
            }
            _ => Err("expected value does not identify the pinned capture or exact KA output"),
        }
    }
}

fn is_exact_redacted_obj(entries: &[(String, Value)], path: &str) -> bool {
    let allow_src = path == "expected" || path.ends_with(".expected");
    let valid_len = entries.len() == 3
        || (allow_src
            && entries.len() == 4
            && entries
                .iter()
                .any(|(k, v)| k == "src" && v.as_str().is_some_and(is_valid_expected_src)));
    if !valid_len {
        return false;
    }
    let has_t = entries.iter().any(|(k, v)| k == "t" && v.as_str() == Some("redacted"));
    let has_d = entries.iter().any(|(k, v)| {
        k == "digest"
            && v.as_str().is_some_and(|s| {
                s.strip_prefix("blake3:")
                    .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
            })
    });
    let has_l = entries.iter().any(|(k, v)| k == "lane" && v.as_str().is_some_and(|s| !s.is_empty()));
    has_t && has_d && has_l
}

#[allow(clippy::too_many_arguments)]
fn check_pack_embedded(
    val: &Value,
    path: &str,
    seq: u64,
    ctx: &ValidationContext<'_>,
    pub_lane_digest: &str,
    out: &mut Vec<ValidationFailure>,
    v14_hit: &mut bool,
    v15_hit: &mut bool,
    v16_hit: &mut bool,
    v08_lit_hit: &mut bool,
    depth: u8,
) {
    if depth > 32 {
        if !*v14_hit {
            *v14_hit = true;
            push_fail(out, seq, RuleId::V14, path, "crash pack nesting exceeds maximum inspection depth (32)", None);
        }
        return;
    }
    match val {
        Value::Object(entries) => {
            for (k, v) in entries {
                let child = format!("{path}.{k}");
                if k == "env"
                    && let Value::Object(env_entries) = v
                {
                    for (ek, _) in env_entries {
                        if !*v14_hit && is_secret_env_key(ek) {
                            *v14_hit = true;
                            push_fail(out, seq, RuleId::V14, &format!("{child}.{ek}"), format!("secret-named env key `{ek}` in crash pack (INV-SUB-33)"), None);
                        }
                    }
                }
                if matches!(k.as_str(), "log_prefix" | "seeds" | "fault_recipe") {
                    match v {
                        Value::String(raw) => {
                            for (li, line) in raw.lines().enumerate() {
                                let t = line.trim();
                                if t.starts_with('{') || t.starts_with('[') {
                                    let sub = format!("{child}[{li}]");
                                    match parse_source_json(t.as_bytes()) {
                                        Ok(parsed) => {
                                            check_strings_security(&parsed, &sub, seq, ctx, pub_lane_digest, out, v14_hit, v15_hit, v16_hit, v08_lit_hit);
                                            check_pack_embedded(&parsed, &sub, seq, ctx, pub_lane_digest, out, v14_hit, v15_hit, v16_hit, v08_lit_hit, depth + 1);
                                        }
                                        Err(CodecError::DepthLimit) if !*v14_hit => {
                                            *v14_hit = true;
                                            push_fail(out, seq, RuleId::V14, &sub, "embedded crash pack JSON exceeds maximum depth (32)", None);
                                        }
                                        Err(_) => {}
                                    }
                                }
                            }
                        }
                        Value::Array(items) => {
                            for (li, item) in items.iter().enumerate() {
                                if let Value::String(raw) = item {
                                    for (lj, line) in raw.lines().enumerate() {
                                        let t = line.trim();
                                        if t.starts_with('{') || t.starts_with('[') {
                                            let sub = format!("{child}[{li}:{lj}]");
                                            match parse_source_json(t.as_bytes()) {
                                                Ok(parsed) => {
                                                    check_strings_security(&parsed, &sub, seq, ctx, pub_lane_digest, out, v14_hit, v15_hit, v16_hit, v08_lit_hit);
                                                    check_pack_embedded(&parsed, &sub, seq, ctx, pub_lane_digest, out, v14_hit, v15_hit, v16_hit, v08_lit_hit, depth + 1);
                                                }
                                                Err(CodecError::DepthLimit) if !*v14_hit => {
                                                    *v14_hit = true;
                                                    push_fail(out, seq, RuleId::V14, &sub, "embedded crash pack JSON exceeds maximum depth (32)", None);
                                                }
                                                Err(_) => {}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                check_pack_embedded(v, &child, seq, ctx, pub_lane_digest, out, v14_hit, v15_hit, v16_hit, v08_lit_hit, depth + 1);
            }
        }
        Value::Array(items) => {
            for (i, it) in items.iter().enumerate() {
                check_pack_embedded(it, &format!("{path}[{i}]"), seq, ctx, pub_lane_digest, out, v14_hit, v15_hit, v16_hit, v08_lit_hit, depth + 1);
            }
        }
        _ => {}
    }
}

pub(crate) fn check_pack_security(
    val: &Value,
    seq: u64,
    ctx: &ValidationContext<'_>,
    out: &mut Vec<ValidationFailure>,
) {
    let (mut v14, mut v15, mut v16, mut v08) = (false, false, false, false);
    let pub_lane = format!("blake3:{}", Label::public().digest().to_hex());
    check_strings_security(val, "crash_pack", seq, ctx, &pub_lane, out, &mut v14, &mut v15, &mut v16, &mut v08);
    check_pack_embedded(val, "crash_pack", seq, ctx, &pub_lane, out, &mut v14, &mut v15, &mut v16, &mut v08, 0);
}

fn unwrap_lane_str(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => Some(s.as_str()),
        Value::Object(_) => match v.get("t").and_then(Value::as_str) {
            Some("str" | "enum" | "digest") => v.get("v").and_then(Value::as_str),
            _ => None,
        },
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn check_str_tokens(
    s: &str,
    path: &str,
    seq: u64,
    ctx: &ValidationContext<'_>,
    out: &mut Vec<ValidationFailure>,
    v14_hit: &mut bool,
    v15_hit: &mut bool,
    v16_hit: &mut bool,
) {
    if !*v14_hit && is_secret_hit(s) {
        *v14_hit = true;
        push_fail(out, seq, RuleId::V14, path, "secret pattern detected (INV-SUB-33)", None);
    }
    if !*v15_hit && ctx.canaries.iter().any(|c| !c.is_empty() && s.contains(c.as_str())) {
        *v15_hit = true;
        push_fail(out, seq, RuleId::V15, path, "non-public canary token detected (PO-CORE-02)", None);
    }
    if !*v16_hit && ctx.sealed_seed_markers.iter().any(|m| !m.is_empty() && s.contains(m.as_str())) {
        *v16_hit = true;
        push_fail(out, seq, RuleId::V16, path, "clear sealed seed detected (INV-SUB-33)", None);
    }
}

#[allow(clippy::too_many_arguments)]
fn check_strings_security(
    val: &Value,
    path: &str,
    seq: u64,
    ctx: &ValidationContext<'_>,
    pub_lane_digest: &str,
    out: &mut Vec<ValidationFailure>,
    v14_hit: &mut bool,
    v15_hit: &mut bool,
    v16_hit: &mut bool,
    v08_lit_hit: &mut bool,
) {
    match val {
        Value::String(s) => {
            check_str_tokens(s, path, seq, ctx, out, v14_hit, v15_hit, v16_hit);
        }
        Value::Array(arr) => {
            for (i, it) in arr.iter().enumerate() {
                check_strings_security(it, &format!("{path}[{i}]"), seq, ctx, pub_lane_digest, out, v14_hit, v15_hit, v16_hit, v08_lit_hit);
            }
        }
        Value::Object(entries) => {
            let is_redacted = is_exact_redacted_obj(entries, path);
            for (k, v) in entries {
                let child = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                check_str_tokens(k, &child, seq, ctx, out, v14_hit, v15_hit, v16_hit);
                if !*v08_lit_hit && LITERAL_TOL_KEYS.contains(&k.as_str()) {
                    *v08_lit_hit = true;
                    push_fail(out, seq, RuleId::V08, &child, "literal tolerance key forbidden (INV-COUP-05)", Some(187));
                }
                if !*v16_hit && matches!(k.as_str(), "sealed_seed" | "raw_sealed_seed" | "clear_seed") {
                    *v16_hit = true;
                    push_fail(out, seq, RuleId::V16, &child, "clear sealed seed field forbidden", None);
                }
                if !*v15_hit && !is_redacted && k == "lane" && let Some(ls) = unwrap_lane_str(v)
                    && !matches!(ls, "public" | "")
                    && ls != pub_lane_digest
                {
                    *v15_hit = true;
                    push_fail(out, seq, RuleId::V15, &child, format!("unredacted restricted lane `{ls}`"), None);
                }
                if !*v15_hit && !is_redacted && k == "unredacted_restricted" {
                    *v15_hit = true;
                    push_fail(out, seq, RuleId::V15, &child, "unredacted restricted value marker detected", None);
                }
                check_strings_security(v, &child, seq, ctx, pub_lane_digest, out, v14_hit, v15_hit, v16_hit, v08_lit_hit);
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn check_typed_value(
    val: &Value,
    expectation: bool,
    path: &str,
    seq: u64,
    refusals: &CanonicalRefusals,
    out: &mut Vec<ValidationFailure>,
    saw_v17: &mut bool,
    saw_v19: &mut bool,
) {
    match val {
        Value::Number(n) => {
            *saw_v17 = true;
            push_fail(out, seq, RuleId::V17, path, format!("bare JSON number `{n}` forbidden for typed value"), None);
            return;
        }
        Value::Object(entries) => {
            let Some(tag) = val.get("t").and_then(Value::as_str) else {
                push_fail(out, seq, RuleId::V02, path, "typed value missing string tag `t`", None);
                return;
            };
            if expectation {
                match val.get("src") {
                    None | Some(Value::Null) => {
                        *saw_v19 = true;
                        push_fail(out, seq, RuleId::V19, &format!("{path}.src"), "expected value missing required `src`", None);
                    }
                    Some(Value::String(s)) if !is_valid_expected_src(s) => {
                        *saw_v19 = true;
                        push_fail(out, seq, RuleId::V19, &format!("{path}.src"), format!("invalid or candidate-sourced expected.src `{s}`"), None);
                    }
                    Some(Value::String(_)) => {}
                    Some(_) => {
                        *saw_v19 = true;
                        push_fail(out, seq, RuleId::V19, &format!("{path}.src"), "expected.src must be string", None);
                    }
                }
            }
            for (k, v) in entries {
                if matches!(v, Value::Number(_)) && !(tag == "exact" && k == "scale") {
                    *saw_v17 = true;
                    push_fail(out, seq, RuleId::V17, &format!("{path}.{k}"), "JSON number forbidden inside typed value", None);
                }
            }
            match tag {
                "f64" => {
                    let vs = val.get("v");
                    let bs = val.get("bits");
                    if matches!(vs, Some(Value::Number(_))) || matches!(bs, Some(Value::Number(_))) {
                        return;
                    }
                    if let (Some(Value::String(v)), Some(Value::String(bits))) = (vs, bs) {
                        let lc = v.to_ascii_lowercase();
                        if matches!(
                            lc.as_str(),
                            "nan" | "-nan" | "+nan" | "inf" | "+inf" | "-inf" | "infinity" | "+infinity" | "-infinity"
                        ) || is_neg_zero_str(v)
                            || bits == "8000000000000000"
                        {
                            *saw_v17 = true;
                            push_fail(out, seq, RuleId::V17, &format!("{path}.v"), format!("non-finite or -0.0 forbidden in f64 (`{v}`, bits `{bits}`)"), None);
                            return;
                        }
                        let lower_hex16 = bits.len() == 16 && bits.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
                        if lower_hex16 && let Ok(u) = u64::from_str_radix(bits, 16) {
                            let f = f64::from_bits(u);
                            if !f.is_finite() || u == (-0.0f64).to_bits() {
                                *saw_v17 = true;
                                push_fail(out, seq, RuleId::V17, &format!("{path}.bits"), format!("non-finite or -0.0 bit pattern `{bits}` forbidden"), None);
                                return;
                            }
                            if let Ok((cv, _)) = canonical_f64_parts(f)
                                && cv != *v
                            {
                                push_fail(out, seq, RuleId::V20, &format!("{path}.v"), format!("non-canonical f64 spelling `{v}` (expected `{cv}`)"), None);
                            }
                        } else {
                            push_fail(out, seq, RuleId::V02, &format!("{path}.bits"), "invalid lowercase 16-hex f64.bits", None);
                        }
                    } else {
                        push_fail(out, seq, RuleId::V02, path, "typed f64 requires string v and bits", None);
                    }
                }
                "exact" => {
                    match val.get("v") {
                        Some(Value::Number(_)) => {}
                        Some(Value::String(s)) if s == "-0" => {
                            *saw_v17 = true;
                            push_fail(out, seq, RuleId::V17, &format!("{path}.v"), "negative zero forbidden in exact.v", None);
                        }
                        Some(Value::String(s)) if s.parse::<i128>().is_ok() => {}
                        _ => push_fail(out, seq, RuleId::V02, &format!("{path}.v"), "exact.v must be i128 decimal string", None),
                    }
                    match val.get("scale") {
                        Some(Value::Number(ns)) if ns.parse::<u64>().is_ok_and(|u| u <= u64::from(fpline_formats::qty::MAX_SCALE)) && !ns.starts_with('-') && (ns.len() == 1 || !ns.starts_with('0')) => {}
                        _ => push_fail(out, seq, RuleId::V02, &format!("{path}.scale"), "exact.scale must be bounded unsigned integer", None),
                    }
                    if !matches!(val.get("kind"), Some(Value::Number(_)))
                        && !val.get("kind").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                    {
                        push_fail(out, seq, RuleId::V02, &format!("{path}.kind"), "exact.kind must be non-empty string", None);
                    }
                    if !matches!(val.get("basis"), Some(Value::Number(_)))
                        && !val.get("basis").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                    {
                        push_fail(out, seq, RuleId::V02, &format!("{path}.basis"), "exact.basis must be non-empty string", None);
                    }
                }
                "int" => {
                    match val.get("v") {
                        Some(Value::Number(_)) => {}
                        Some(Value::String(s)) if s == "-0" => {
                            *saw_v17 = true;
                            push_fail(out, seq, RuleId::V17, &format!("{path}.v"), "negative zero forbidden in int.v", None);
                        }
                        Some(Value::String(s)) if s.parse::<i128>().is_ok() => {}
                        _ => push_fail(out, seq, RuleId::V02, &format!("{path}.v"), "invalid i128 decimal string", None),
                    }
                }
                "refusal" => {
                    if let (Some(c), Some(t)) = (val.get("code").and_then(Value::as_str), val.get("title").and_then(Value::as_str)) {
                        check_refusal_pair(c, t, refusals, seq, path, out);
                    } else if !matches!(val.get("code"), Some(Value::Number(_))) && !matches!(val.get("title"), Some(Value::Number(_))) {
                        push_fail(out, seq, RuleId::V02, path, "typed refusal requires code and title strings", None);
                    }
                }
                "enum" => {
                    if !matches!(val.get("of"), Some(Value::Number(_)))
                        && !val.get("of").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                    {
                        push_fail(out, seq, RuleId::V02, &format!("{path}.of"), "enum.of must be non-empty string", None);
                    }
                    if !matches!(val.get("v"), Some(Value::Number(_)))
                        && !val.get("v").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                    {
                        push_fail(out, seq, RuleId::V02, &format!("{path}.v"), "enum.v must be non-empty string", None);
                    }
                }
                "not_run" => {
                    if !matches!(val.get("reason"), Some(Value::Number(_)))
                        && !val.get("reason").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                    {
                        push_fail(out, seq, RuleId::V02, &format!("{path}.reason"), "not_run.reason must be non-empty string", None);
                    }
                }
                "counts" => {
                    let u_field = |k: &str| {
                        val.get(k)
                            .and_then(Value::as_str)
                            .filter(|s| is_valid_u64_str(s))
                            .and_then(|s| s.parse::<u64>().ok())
                    };
                    match (u_field("n"), u_field("pass"), u_field("fail"), u_field("not_run")) {
                        (Some(n), Some(p), Some(f), Some(nr)) => {
                            if p.checked_add(f).and_then(|s| s.checked_add(nr)) != Some(n) {
                                push_fail(out, seq, RuleId::V22, path, format!("counts n={n} != pass({p}) + fail({f}) + not_run({nr})"), None);
                            }
                        }
                        _ if !*saw_v17 => {
                            push_fail(out, seq, RuleId::V02, path, "counts fields n/pass/fail/not_run must be u64 decimal strings", None);
                        }
                        _ => {}
                    }
                }
                "list" => {
                    if let Some(Value::Array(items)) = val.get("v") {
                        for (i, it) in items.iter().enumerate() {
                            check_typed_value(it, false, &format!("{path}.v[{i}]"), seq, refusals, out, saw_v17, saw_v19);
                        }
                    } else if !matches!(val.get("v"), Some(Value::Number(_))) {
                        push_fail(out, seq, RuleId::V02, &format!("{path}.v"), "typed list v must be array", None);
                    }
                }
                "map" => {
                    if let Some(Value::Object(m)) = val.get("v") {
                        for (mk, mv) in m {
                            check_typed_value(mv, false, &format!("{path}.v.{mk}"), seq, refusals, out, saw_v17, saw_v19);
                        }
                    } else if !matches!(val.get("v"), Some(Value::Number(_))) {
                        push_fail(out, seq, RuleId::V02, &format!("{path}.v"), "typed map v must be object", None);
                    }
                }
                "interval" => {
                    if let (Some(lo), Some(hi)) = (val.get("lo"), val.get("hi")) {
                        if !matches!(lo, Value::Number(_)) {
                            check_typed_value(lo, false, &format!("{path}.lo"), seq, refusals, out, saw_v17, saw_v19);
                        }
                        if !matches!(hi, Value::Number(_)) {
                            check_typed_value(hi, false, &format!("{path}.hi"), seq, refusals, out, saw_v17, saw_v19);
                        }
                    } else {
                        push_fail(out, seq, RuleId::V02, path, "typed interval requires lo and hi", None);
                    }
                }
                "inf" | "bool" | "str" | "digest" | "redacted" => {}
                other => push_fail(out, seq, RuleId::V02, &format!("{path}.t"), format!("unknown typed value tag `{other}`"), None),
            }
        }
        _ => push_fail(out, seq, RuleId::V02, path, "typed value must be object or null", None),
    }
}

fn scan_forbidden_numbers(val: &Value, path: &str, seq: u64, out: &mut Vec<ValidationFailure>, hit: &mut bool) {
    match val {
        Value::Number(n) => {
            if is_neg_zero_str(n) {
                *hit = true;
                push_fail(out, seq, RuleId::V17, path, format!("negative zero `{n}` forbidden"), None);
                return;
            }
            let allowed = matches!(path, "seq" | "elapsed_ms" | "fault.trial" | "exec.exit" | "exec.signal")
                || path.ends_with(".scale");
            if !allowed {
                *hit = true;
                push_fail(out, seq, RuleId::V17, path, format!("JSON number `{n}` forbidden at `{path}`"), None);
            }
        }
        Value::Array(arr) => {
            for (i, it) in arr.iter().enumerate() {
                scan_forbidden_numbers(it, &format!("{path}[{i}]"), seq, out, hit);
            }
        }
        Value::Object(entries) => {
            let is_exact = entries.iter().any(|(k, v)| k == "t" && v.as_str() == Some("exact"));
            for (k, v) in entries {
                let child = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                if k == "scale" && !is_exact && matches!(v, Value::Number(_)) {
                    *hit = true;
                    push_fail(out, seq, RuleId::V17, &child, "numeric `scale` permitted only on typed `exact`", None);
                } else {
                    scan_forbidden_numbers(v, &child, seq, out, hit);
                }
            }
        }
        _ => {}
    }
}

fn check_nfc_recursive(val: &Value) -> bool {
    match val {
        Value::String(s) => is_nfc(s),
        Value::Array(arr) => arr.iter().all(check_nfc_recursive),
        Value::Object(entries) => entries.iter().all(|(k, v)| is_nfc(k) && check_nfc_recursive(v)),
        _ => true,
    }
}

/// Validate raw NDJSON and any supplied evidence. Shape fixtures can omit the
/// CAS or use legacy unversioned oracle labels. For citation, use
/// [super::append_validated_log] to require the referenced evidence.
pub fn validate_log_bytes(disk_bytes: &[u8], ctx: &mut ValidationContext<'_>) -> ValidationReport {
    validate_stream(disk_bytes, ctx, ValidationMode::Shape)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ValidationMode {
    Shape,
    // The writer checks fault membership before persisting even a crash pack.
    // Legacy oracle labels are still allowed until citation.
    Writer,
    Citation,
}

pub(super) fn validate_stream(disk_bytes: &[u8], ctx: &ValidationContext<'_>, mode: ValidationMode) -> ValidationReport {
    let require_evidence = mode == ValidationMode::Citation;
    let mut oracle_checks = OracleChecks::default();
    let log_digest = format!("blake3:{}", hash(disk_bytes).to_hex());
    let cas_root = format!(
        "blake3:{}",
        fpline_object::build_merkle_layout(disk_bytes).root.to_hex()
    );
    let pub_lane_digest = format!("blake3:{}", Label::public().digest().to_hex());
    let mut failures = Vec::new();
    let refusals = CanonicalRefusals::embedded();
    let gates = CanonicalGates::embedded();
    let stage_cat = gates.build_stage_catalogue(None).ok();

    if disk_bytes.is_empty() {
        push_fail(&mut failures, 0, RuleId::V05, "step", "empty testlog (missing run.start and run.end)", None);
        return ValidationReport { log_digest, cas_root, trace_digest: None, valid: false, counts: (0, 0, 0, 0), failures };
    }
    if disk_bytes.len() > MAX_LOG_BYTES {
        push_fail(&mut failures, 0, RuleId::V02, "schema", "log exceeds MAX_LOG_BYTES", None);
        return ValidationReport { log_digest, cas_root, trace_digest: None, valid: false, counts: (0, 0, 0, 0), failures };
    }
    let body_bytes = if let Some(rest) = disk_bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        push_fail(&mut failures, 0, RuleId::V20, "schema", "UTF-8 BOM forbidden in FMT-TESTLOG-1", None);
        rest
    } else {
        disk_bytes
    };
    let lines_slice = if let Some(rest) = body_bytes.strip_suffix(b"\n") {
        rest
    } else {
        push_fail(&mut failures, 0, RuleId::V20, "schema", "missing trailing LF terminator", None);
        body_bytes
    };
    let raw_lines: Vec<&[u8]> = lines_slice.split(|&b| b == b'\n').collect();
    if raw_lines.len() < 3 {
        // Still inspect individual line defects if brackets are present; record V-05 for missing brackets / zero steps.
        push_fail(&mut failures, 0, RuleId::V05, "step", format!("log requires run.start, >=1 step, and run.end (got {} line(s))", raw_lines.len()), None);
    }

    let mut run_id_pinned: Option<String> = None;
    let mut bead_pinned: Option<String> = None;
    let mut start_inputs: BTreeMap<String, String> = BTreeMap::new();
    let mut start_inputs_ok = false;
    let mut saw_start = false;
    let mut saw_end = false;
    let mut skipped_interior_step = false;
    let mut names_complete = true;
    let mut missing_exec: BTreeSet<_> = ctx.require_exec_steps.iter().map(String::as_str).collect();
    let mut missing_fault: BTreeSet<_> = ctx.require_fault_steps.iter().map(String::as_str).collect();
    let mut is_sealed_world = false;
    let (mut step_pass, mut step_fail, mut step_nr) = (0u64, 0u64, 0u64);
    let mut last_idx_end_rec: Option<(u64, Value)> = None;

    for (idx, &raw_line) in raw_lines.iter().enumerate() {
        let seq_idx = idx as u64;
        let is_interior = idx > 0 && idx + 1 < raw_lines.len();
        let line_fail_start = failures.len();
        if raw_line.len() + 1 > MAX_RECORD_BYTES {
            push_fail(&mut failures, seq_idx, RuleId::V02, "schema", "record exceeds MAX_RECORD_BYTES", None);
            if is_interior { skipped_interior_step = true; }
            continue;
        }
        let clean_line = if let Some(stripped) = raw_line.strip_suffix(b"\r") {
            push_fail(&mut failures, seq_idx, RuleId::V20, "schema", "CRLF forbidden; use LF", None);
            stripped
        } else {
            raw_line
        };
        let Ok(line_str) = std::str::from_utf8(clean_line) else {
            push_fail(&mut failures, seq_idx, RuleId::V20, "schema", "record is not valid UTF-8", None);
            if is_interior { skipped_interior_step = true; }
            continue;
        };
        let parsed = match parse_source_json(clean_line) {
            Ok(v) => v,
            Err(CodecError::NonCanonical("negative zero")) => {
                push_fail(&mut failures, seq_idx, RuleId::V17, "observed", "negative zero JSON number forbidden (V-17)", None);
                if is_interior { skipped_interior_step = true; }
                continue;
            }
            Err(_) => {
                if has_unquoted_nonfinite_token(line_str) {
                    push_fail(&mut failures, seq_idx, RuleId::V17, "observed", "non-finite JSON literal (NaN/Infinity) forbidden", None);
                } else {
                    push_fail(&mut failures, seq_idx, RuleId::V02, "schema", "malformed JSON record", None);
                }
                if is_interior { skipped_interior_step = true; }
                continue;
            }
        };
        let Value::Object(ref entries) = parsed else {
            push_fail(&mut failures, seq_idx, RuleId::V02, "schema", "record must be a JSON object", None);
            if is_interior { skipped_interior_step = true; }
            continue;
        };

        // Track missing keys first (V-01) and suppress secondary checks requiring missing fields.
        let mut missing_keys = BTreeSet::new();
        for &req in &KEYS {
            if parsed.get(req).is_none() {
                missing_keys.insert(req);
                push_fail(&mut failures, seq_idx, RuleId::V01, req, format!("missing required key `{req}`"), None);
            }
        }
        let mut top_v08_lit = false;
        for (k, _) in entries {
            if !KEYS.contains(&k.as_str()) {
                if LITERAL_TOL_KEYS.contains(&k.as_str()) {
                    top_v08_lit = true;
                    push_fail(&mut failures, seq_idx, RuleId::V08, k, "literal tolerance key forbidden (INV-COUP-05)", Some(187));
                } else {
                    push_fail(&mut failures, seq_idx, RuleId::V02, k, format!("unknown top-level key `{k}`"), None);
                }
            }
        }

        // V-03: schema version dispatch — if unsupported, suppress downstream field checks on this line.
        if !missing_keys.contains("schema") {
            match parsed.get("schema").and_then(Value::as_str) {
                Some(SCHEMA) => {}
                Some(other) => {
                    push_fail(&mut failures, seq_idx, RuleId::V03, "schema", format!("unsupported schema `{other}`"), None);
                    if is_interior { skipped_interior_step = true; }
                    continue;
                }
                None => {
                    push_fail(&mut failures, seq_idx, RuleId::V03, "schema", "schema must be string", None);
                    if is_interior { skipped_interior_step = true; }
                    continue;
                }
            }
        } else {
            if is_interior { skipped_interior_step = true; }
            continue;
        }

        // V-04: seq contiguity (suppress if seq missing; non-u64 numeric seq is V-02).
        let rec_seq = if !missing_keys.contains("seq") {
            match parsed.get("seq") {
                Some(Value::Number(ns)) => match ns.parse::<u64>() {
                    Ok(got) if got == seq_idx => seq_idx,
                    Ok(got) => {
                        push_fail(&mut failures, got, RuleId::V04, "seq", format!("expected seq {seq_idx}, got `{ns}`"), None);
                        got
                    }
                    Err(_) => {
                        push_fail(&mut failures, seq_idx, RuleId::V02, "seq", format!("seq must be unsigned integer, got `{ns}`"), None);
                        seq_idx
                    }
                },
                _ => {
                    push_fail(&mut failures, seq_idx, RuleId::V02, "seq", "seq must be unsigned integer", None);
                    seq_idx
                }
            }
        } else {
            seq_idx
        };

        // V-06: run_id & bead consistency.
        if !missing_keys.contains("run_id") {
            match parsed.get("run_id").and_then(Value::as_str) {
                Some(rid) if is_valid_run_id(rid) => match &run_id_pinned {
                    None => run_id_pinned = Some(rid.to_owned()),
                    Some(pin) if pin != rid => push_fail(&mut failures, rec_seq, RuleId::V06, "run_id", format!("run_id changed from `{pin}` to `{rid}`"), None),
                    Some(_) => {}
                },
                _ => push_fail(&mut failures, rec_seq, RuleId::V02, "run_id", "invalid run_id pattern", None),
            }
        }
        if !missing_keys.contains("bead") {
            match parsed.get("bead").and_then(Value::as_str) {
                Some(bd) if is_valid_bead(bd) => match &bead_pinned {
                    None => bead_pinned = Some(bd.to_owned()),
                    Some(pin) if pin != bd => push_fail(&mut failures, rec_seq, RuleId::V06, "bead", format!("bead changed from `{pin}` to `{bd}`"), None),
                    Some(_) => {}
                },
                _ => push_fail(&mut failures, rec_seq, RuleId::V02, "bead", "invalid bead id (expected BD-nnn)", None),
            }
        }

        // V-05: bracketing.
        let step_name = parsed.get("step").and_then(Value::as_str).unwrap_or("");
        if is_interior {
            // Track only names from the trusted manifest. A missing or malformed
            // step key already has a diagnostic and cannot prove an omission.
            names_complete &= is_valid_step(step_name);
            missing_exec.remove(step_name);
            missing_fault.remove(step_name);
        }
        if !missing_keys.contains("step") {
            if !is_valid_step(step_name) {
                push_fail(&mut failures, rec_seq, RuleId::V02, "step", format!("invalid step name `{step_name}`"), None);
            } else if idx == 0 {
                if step_name == "run.start" {
                    saw_start = true;
                } else if raw_lines.len() >= 3 {
                    push_fail(&mut failures, rec_seq, RuleId::V05, "step", format!("first record must be run.start, got `{step_name}`"), None);
                }
            } else if idx + 1 == raw_lines.len() {
                if step_name == "run.end" {
                    saw_end = true;
                } else if raw_lines.len() >= 3 {
                    push_fail(&mut failures, rec_seq, RuleId::V05, "step", format!("last record must be run.end, got `{step_name}`"), None);
                }
            } else if matches!(step_name, "run.start" | "run.end") {
                push_fail(&mut failures, rec_seq, RuleId::V05, "step", format!("reserved bracket `{step_name}` inside log body"), None);
            }
        }

        // Basic scalar V-02 checks (only when key present).
        if !missing_keys.contains("ts") && !parsed.get("ts").and_then(Value::as_str).is_some_and(is_valid_ts) {
            push_fail(&mut failures, rec_seq, RuleId::V02, "ts", "ts must be RFC 3339 UTC with ms precision and Z suffix", None);
        }
        let verdict = parsed.get("verdict").and_then(Value::as_str).unwrap_or("");
        let verdict_valid = matches!(verdict, "PASS" | "FAIL" | "NOT-RUN");
        if !missing_keys.contains("verdict") {
            if !verdict_valid {
                push_fail(&mut failures, rec_seq, RuleId::V02, "verdict", format!("invalid verdict `{verdict}`"), None);
            } else if idx == 0 && step_name == "run.start" && verdict != "PASS" {
                push_fail(&mut failures, rec_seq, RuleId::V05, "verdict", format!("run.start verdict must be PASS, got `{verdict}`"), None);
            }
        }
        let cmp = parsed.get("cmp").and_then(Value::as_str).unwrap_or("");
        if !missing_keys.contains("cmp")
            && !matches!(cmp, "eq" | "tol" | "le" | "lt" | "ge" | "gt" | "in" | "set_eq" | "none")
        {
            push_fail(&mut failures, rec_seq, RuleId::V02, "cmp", format!("invalid cmp `{cmp}`"), None);
        }
        let decision = parsed.get("decision").and_then(Value::as_str).unwrap_or("");
        if !missing_keys.contains("decision") && !is_valid_decision(decision) {
            push_fail(&mut failures, rec_seq, RuleId::V02, "decision", format!("invalid decision `{decision}`"), None);
        }
        let mut saw_v17 = false;
        if !missing_keys.contains("elapsed_ms") {
            match parsed.get("elapsed_ms") {
                Some(Value::Number(ns)) if is_neg_zero_str(ns) => {
                    saw_v17 = true;
                    push_fail(&mut failures, rec_seq, RuleId::V17, "elapsed_ms", "negative zero elapsed_ms forbidden", None);
                }
                Some(Value::Number(ns)) if is_valid_elapsed_num(ns) => {}
                Some(Value::Number(ns)) if is_nonneg_json_number_syntax(ns) => {
                    push_fail(&mut failures, rec_seq, RuleId::V20, "elapsed_ms", format!("non-canonical elapsed_ms spelling `{ns}` (expected <=3 decimals, no trailing frac zero or exponent)"), None);
                }
                _ => push_fail(&mut failures, rec_seq, RuleId::V02, "elapsed_ms", "elapsed_ms must be non-negative canonical JSON number with <=3 decimals", None),
            }
        }
        // vt_ns: null or u64 decimal string; JSON number is V-17!
        if !missing_keys.contains("vt_ns") {
            match parsed.get("vt_ns") {
                Some(Value::Null) => {}
                Some(Value::String(s)) if is_valid_u64_str(s) => {}
                Some(Value::Number(_)) => {
                    saw_v17 = true;
                    push_fail(&mut failures, rec_seq, RuleId::V17, "vt_ns", "vt_ns must be u64 decimal string, not JSON number", None);
                }
                _ => push_fail(&mut failures, rec_seq, RuleId::V02, "vt_ns", "invalid vt_ns (expected null or u64 decimal string)", None),
            }
        }

        // V-14 / V-15 / V-16 / V-08 literal tolerance scan across all strings & keys.
        let (mut v14_hit, mut v15_hit, mut v16_hit, mut v08_lit) = (false, false, false, top_v08_lit);
        check_strings_security(&parsed, "", rec_seq, ctx, &pub_lane_digest, &mut failures, &mut v14_hit, &mut v15_hit, &mut v16_hit, &mut v08_lit);

        // V-17 scan on remaining fields (typed_value checks below handle expected/observed specifics).
        let mut saw_v19 = false;
        for (k, v) in entries {
            if matches!(k.as_str(), "expected" | "observed" | "vt_ns" | "elapsed_ms" | "seq") {
                continue;
            }
            scan_forbidden_numbers(v, k, rec_seq, &mut failures, &mut saw_v17);
        }

        // Seed check (including V-16 clear sealed seed).
        if !missing_keys.contains("seed") && let Some(sd) = parsed.get("seed") {
            match sd.get("kind").and_then(Value::as_str) {
                Some("none") if sd.get("value") == Some(&Value::Null) => {}
                Some("lab") => {
                    if is_sealed_world && !v16_hit {
                        push_fail(&mut failures, rec_seq, RuleId::V16, "seed", "sealed gym confirmation run must use seed.kind = commitment", None);
                    } else if !sd.get("value").and_then(Value::as_str).is_some_and(is_valid_u64_str) && !saw_v17 {
                        push_fail(&mut failures, rec_seq, RuleId::V02, "seed.value", "lab seed.value must be u64 decimal string", None);
                    }
                }
                Some("generator") => {
                    if is_sealed_world && !v16_hit {
                        push_fail(&mut failures, rec_seq, RuleId::V16, "seed", "sealed gym confirmation run must use seed.kind = commitment", None);
                    } else if !sd.get("value").and_then(Value::as_str).is_some_and(is_valid_u64_str) && !saw_v17 {
                        push_fail(&mut failures, rec_seq, RuleId::V02, "seed.value", "generator seed.value must be u64 decimal string", None);
                    }
                    if let Some(rng) = sd.get("range") {
                        let lo = rng.get("lo").and_then(Value::as_str).filter(|s| is_valid_u64_str(s)).and_then(|s| s.parse::<u64>().ok());
                        let hi = rng.get("hi").and_then(Value::as_str).filter(|s| is_valid_u64_str(s)).and_then(|s| s.parse::<u64>().ok());
                        match (lo, hi) {
                            (Some(l), Some(h)) if l <= h => {}
                            (Some(l), Some(h)) => {
                                push_fail(&mut failures, rec_seq, RuleId::V02, "seed.range", format!("generator seed.range lo ({l}) > hi ({h})"), None);
                            }
                            _ if !saw_v17 => {
                                push_fail(&mut failures, rec_seq, RuleId::V02, "seed.range", "generator seed.range endpoints must be u64 decimal strings", None);
                            }
                            _ => {}
                        }
                    }
                }
                Some("fixture") => {
                    if is_sealed_world && !v16_hit {
                        push_fail(&mut failures, rec_seq, RuleId::V16, "seed", "sealed gym confirmation run must use seed.kind = commitment", None);
                    } else if !sd.get("value").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                        push_fail(&mut failures, rec_seq, RuleId::V02, "seed.value", "fixture seed.value must be non-empty string", None);
                    }
                }
                Some("commitment") => match sd.get("value").and_then(Value::as_str) {
                    Some(cv) if is_digest_str(cv, false) || is_hex64(cv) => {}
                    _ => push_fail(&mut failures, rec_seq, RuleId::V16, "seed.value", "commitment seed must be published hash digest (not clear seed)", None),
                },
                Some("sealed" | "raw" | "secret") => {
                    push_fail(&mut failures, rec_seq, RuleId::V16, "seed.kind", "clear sealed seed kind forbidden; use commitment", None);
                }
                _ => push_fail(&mut failures, rec_seq, RuleId::V02, "seed", "invalid seed tagged union", None),
            }
        }

        // Inputs & V-18 inputs_digest.
        let mut rec_inputs = BTreeMap::new();
        let mut inputs_ok = true;
        if !missing_keys.contains("inputs") {
            match parsed.get("inputs") {
                Some(Value::Object(im)) => {
                    for (ik, iv) in im {
                        match iv.as_str() {
                            Some(ds) if is_digest_str(ds, false) => {
                                rec_inputs.insert(ik.clone(), ds.to_owned());
                            }
                            _ => {
                                inputs_ok = false;
                                push_fail(&mut failures, rec_seq, RuleId::V02, &format!("inputs.{ik}"), "input digest must be blake3: or sha256: 64-hex", None);
                            }
                        }
                    }
                    if idx == 0 && step_name == "run.start" {
                        start_inputs = rec_inputs.clone();
                        start_inputs_ok = inputs_ok;
                        if inputs_ok {
                            for (name, pin) in &ctx.expected_bin_digests {
                                let role = format!("bin:{name}");
                                if start_inputs.get(&role) != Some(pin) {
                                    push_fail(&mut failures, rec_seq, RuleId::V12, &format!("inputs.{role}"),
                                        "run.start binary missing or differs from the verifier pin", None);
                                }
                            }
                            for (role, pin) in &ctx.expected_inputs {
                                if start_inputs.get(role) != Some(pin) {
                                    push_fail(&mut failures, rec_seq, RuleId::V18, &format!("inputs.{role}"),
                                        "run.start input missing or differs from the verifier pin", None);
                                }
                            }
                        }
                        is_sealed_world = start_inputs.contains_key("world");
                        for req_in in ["commit", "stack_lock", "registry", "fixtures"] {
                            if !start_inputs.contains_key(req_in) {
                                push_fail(&mut failures, rec_seq, RuleId::V02, &format!("inputs.{req_in}"), format!("run.start.inputs missing `{req_in}`"), None);
                            }
                        }
                    }
                }
                _ => {
                    inputs_ok = false;
                    push_fail(&mut failures, rec_seq, RuleId::V02, "inputs", "inputs must be object", None);
                }
            }
        } else {
            inputs_ok = false;
        }
        if !missing_keys.contains("inputs_digest") && inputs_ok {
            match (parsed.get("inputs_digest").and_then(Value::as_str), inputs_digest(&rec_inputs)) {
                (Some(got), Ok(exp)) if got == exp => {}
                (Some(got), Ok(exp)) => push_fail(&mut failures, rec_seq, RuleId::V18, "inputs_digest", format!("inputs_digest mismatch: expected {exp}, got {got}"), None),
                (Some(_), Err(_)) => push_fail(&mut failures, rec_seq, RuleId::V20, "inputs", "non-NFC text inside inputs", None),
                _ => push_fail(&mut failures, rec_seq, RuleId::V02, "inputs_digest", "inputs_digest must be blake3: string", None),
            }
        }

        // V-07: gate & stage resolution against CanonicalGates.
        let gate_str = parsed.get("gate").and_then(Value::as_str);
        let stage_str = match parsed.get("stage") {
            Some(Value::Null) | None => None,
            Some(Value::String(s)) => Some(s.as_str()),
            Some(_) => {
                if !missing_keys.contains("stage") {
                    push_fail(&mut failures, rec_seq, RuleId::V02, "stage", "stage must be string or null", None);
                }
                None
            }
        };
        if !missing_keys.contains("gate") {
            match parsed.get("gate") {
                Some(Value::Null) => {
                    if stage_str.is_some() {
                        push_fail(&mut failures, rec_seq, RuleId::V07, "stage", "stage must be null when gate is null", None);
                    }
                }
                Some(Value::String(g)) => {
                    if let Some(canon_g) = gates.canonical_gate_id(g) {
                        let declared = gates.stages_for_gate(canon_g);
                        let pfx = format!("{canon_g}/");
                        let stage_matches = |st: &str| {
                            declared.iter().any(|row| {
                                let suffix = row.stage.strip_prefix(&pfx).unwrap_or(&row.stage);
                                matches_stage_pattern(&row.stage, st) || matches_stage_pattern(suffix, st)
                            })
                        };
                        match stage_str {
                            None if declared.len() > 1 => push_fail(&mut failures, rec_seq, RuleId::V07, "stage", format!("gate `{g}` declares {} stages; stage is required", declared.len()), None),
                            Some(st) if declared.is_empty() => push_fail(&mut failures, rec_seq, RuleId::V07, "stage", format!("gate `{g}` declares no stages; stage must be null (got `{st}`)"), None),
                            Some(st) if !stage_matches(st) => push_fail(&mut failures, rec_seq, RuleId::V07, "stage", format!("unknown stage `{st}` for gate `{g}`"), None),
                            _ => {}
                        }
                    } else {
                        push_fail(&mut failures, rec_seq, RuleId::V07, "gate", format!("unknown gate id `{g}`"), None);
                    }
                }
                _ => push_fail(&mut failures, rec_seq, RuleId::V02, "gate", "gate must be string or null", None),
            }
        }

        // V-08: tolerance discipline (INV-COUP-05, FPLINE-REF-187).
        if !missing_keys.contains("tolerance_id") && !v08_lit {
            match (cmp, parsed.get("tolerance_id")) {
                ("tol", Some(Value::String(tid))) => {
                    let is_num_lit = tid.parse::<f64>().is_ok() || tid.ends_with('%') || tid.starts_with("literal:");
                    if is_num_lit || !ctx.has_tolerance(tid) {
                        push_fail(&mut failures, rec_seq, RuleId::V08, "tolerance_id", format!("FPLINE-REF-187 ToleranceUnregistered: `{tid}`"), Some(187));
                    }
                }
                ("tol", _) => push_fail(&mut failures, rec_seq, RuleId::V08, "tolerance_id", "FPLINE-REF-187 ToleranceUnregistered: cmp=tol requires registered tolerance_id", Some(187)),
                (_, Some(Value::Null)) => {}
                (_, Some(_)) => push_fail(&mut failures, rec_seq, RuleId::V08, "tolerance_id", "tolerance_id must be null when cmp != tol", Some(187)),
                _ => {}
            }
        }

        // expected / observed + null rules + V-17 + V-19.
        if !missing_keys.contains("expected") {
            match parsed.get("expected") {
                Some(Value::Null) => {
                    if !missing_keys.contains("cmp") && cmp != "none" {
                        push_fail(&mut failures, rec_seq, RuleId::V02, "cmp", "cmp must be `none` when expected is null", None);
                    }
                }
                Some(ev) => {
                    if !missing_keys.contains("cmp") && cmp == "none" {
                        push_fail(&mut failures, rec_seq, RuleId::V02, "cmp", "cmp cannot be `none` when expected is non-null", None);
                    }
                    check_typed_value(ev, true, "expected", rec_seq, refusals, &mut failures, &mut saw_v17, &mut saw_v19);
                }
                None => {}
            }
        }
        if is_interior && inputs_ok && start_inputs_ok && failures.len() == line_fail_start
            && let Some(ev) = parsed.get("expected")
            && let Err(detail) = oracle_checks.verify(ctx, &start_inputs, &rec_inputs, ev, require_evidence)
        {
            push_fail(&mut failures, rec_seq, RuleId::V19, "expected.src", detail, None);
        }
        if !missing_keys.contains("observed") {
            match parsed.get("observed") {
                Some(Value::Null) if verdict == "NOT-RUN" => {}
                Some(Value::Null) if verdict_valid => push_fail(&mut failures, rec_seq, RuleId::V02, "observed", format!("observed may be null only when verdict is NOT-RUN (got {verdict})"), None),
                Some(ov) if *ov != Value::Null => {
                    check_typed_value(ov, false, "observed", rec_seq, refusals, &mut failures, &mut saw_v17, &mut saw_v19);
                }
                _ => {}
            }
        }

        // reason nullability + length + V-22 NOT-RUN allow-list.
        if !missing_keys.contains("reason") && verdict_valid {
            match (verdict, parsed.get("reason")) {
                ("PASS", Some(Value::Null)) => {}
                ("PASS", Some(_)) => push_fail(&mut failures, rec_seq, RuleId::V02, "reason", "reason must be null when verdict is PASS", None),
                ("FAIL", Some(Value::String(rs))) if !rs.is_empty() && rs.len() <= 512 => {}
                ("FAIL", _) => push_fail(&mut failures, rec_seq, RuleId::V02, "reason", "FAIL requires non-empty reason <= 512 bytes", None),
                ("NOT-RUN", Some(Value::String(rs))) if !rs.is_empty() && rs.len() <= 512 => {
                    let is_bracket_end = idx + 1 == raw_lines.len() && step_name == "run.end";
                    if !is_bracket_end {
                        let skip_unknown_gate = gate_str.is_some_and(|g| gates.canonical_gate_id(g).is_none());
                        let permitted = if skip_unknown_gate {
                            true
                        } else if let (Some(g), Some(cat)) = (gate_str, &stage_cat) {
                            let cg = cat.canonical_gate_id(g);
                            let pfx = format!("{cg}/");
                            let spec = if let Some(st) = stage_str {
                                let stripped = st.strip_prefix(&pfx).unwrap_or(st);
                                cat.show_stage(g, stripped)
                                    .or_else(|| cat.show_stage(g, st))
                                    .or_else(|| {
                                        cat.list_stages(None).into_iter().find(|s| {
                                            let suf = s.stage.strip_prefix(&pfx).unwrap_or(&s.stage);
                                            cat.canonical_gate_id(&s.gate_id) == cg
                                                && (matches_stage_pattern(&s.stage, st)
                                                    || matches_stage_pattern(&s.stage, stripped)
                                                    || matches_stage_pattern(suf, st)
                                                    || matches_stage_pattern(suf, stripped))
                                        })
                                    })
                            } else {
                                cat.list_stages(None).into_iter().find(|s| cat.canonical_gate_id(&s.gate_id) == cg)
                            };
                            spec.is_some_and(|s| s.permitted_not_run_reasons.contains(rs.as_str()))
                        } else {
                            ctx.ungated_not_run_reasons.contains(rs.as_str())
                        };
                        if !permitted {
                            push_fail(&mut failures, rec_seq, RuleId::V22, "reason", format!("NOT-RUN reason `{rs}` is not in permitted allow-list"), None);
                        }
                    }
                }
                ("NOT-RUN", _) => push_fail(&mut failures, rec_seq, RuleId::V02, "reason", "NOT-RUN requires non-empty reason <= 512 bytes", None),
                _ => {}
            }
        }

        // V-09: top-level refusal check.
        let mut top_refusal_code: Option<u16> = None;
        if !missing_keys.contains("refusal") && let Some(rv) = parsed.get("refusal") && *rv != Value::Null {
            if let (Some(c), Some(t)) = (rv.get("code").and_then(Value::as_str), rv.get("title").and_then(Value::as_str)) {
                check_refusal_pair(c, t, refusals, rec_seq, "refusal", &mut failures);
                top_refusal_code = c.strip_prefix("FPLINE-REF-").and_then(|x| x.parse::<u16>().ok());
            } else {
                push_fail(&mut failures, rec_seq, RuleId::V02, "refusal", "refusal must be {code, title} or null", None);
            }
        }

        // V-10: fault injection check (reusing `FaultLibrary::validate_v10_fault_record`).
        if !missing_keys.contains("fault") {
            let needs_fault = ctx.require_fault_steps.contains(step_name)
                || step_name.starts_with("fault.")
                || step_name.starts_with("mutate.")
                || step_name.starts_with("mutation.")
                || step_name.starts_with("inject.")
                || matches!(decision, "caught" | "missed");
            match parsed.get("fault") {
                Some(Value::Null) if needs_fault => {
                    push_fail(&mut failures, rec_seq, RuleId::V10, "fault", format!("injection step `{step_name}` missing fault record"), None);
                }
                Some(Value::Null) => {}
                Some(fv) => {
                    let (cl, lib, tr_u64, ctrl) = (
                        fv.get("class").and_then(Value::as_str),
                        fv.get("library").and_then(Value::as_str),
                        fv.get("trial").and_then(|v| match v { Value::Number(n) => n.parse::<u64>().ok(), _ => None }),
                        fv.get("control").and_then(Value::as_str),
                    );
                    if let (Some(cl), Some(lib), Some(tr_u64), Some(ctrl)) = (cl, lib, tr_u64, ctrl) {
                        if saw_start && start_inputs_ok {
                            let start_lib = start_inputs.get("mutation_library").map(String::as_str);
                            if start_lib != Some(lib) {
                                push_fail(&mut failures, rec_seq, RuleId::V10, "fault.library", format!("fault.library `{lib}` disagrees with run.start.inputs.mutation_library `{start_lib:?}`"), None);
                            } else if let Some(flib) = ctx.fault_library {
                                let parse_b3 = |s: &str| s.strip_prefix("blake3:").and_then(|h| Digest::parse_hex(h).ok());
                                match (parse_b3(lib), start_lib.and_then(parse_b3), u32::try_from(tr_u64)) {
                                    (Some(ld), Some(sld), Ok(tr)) => {
                                        if let Err(e) = flib.validate_v10_fault_record(sld, cl, ld, tr, ctrl) {
                                            push_fail(&mut failures, rec_seq, RuleId::V10, "fault", e.to_string(), None);
                                        }
                                    }
                                    (Some(_), Some(_), Err(_)) => {
                                        push_fail(&mut failures, rec_seq, RuleId::V10, "fault.trial", format!("fault.trial `{tr_u64}` exceeds registered trial limit"), None);
                                    }
                                    _ => push_fail(&mut failures, rec_seq, RuleId::V10, "fault.library", "fault.library must be blake3:<64hex>", None),
                                }
                            } else if mode != ValidationMode::Shape {
                                push_fail(&mut failures, rec_seq, RuleId::V10, "fault.library",
                                    "fault evidence requires the registered library", None);
                            } else if cl.is_empty() || ctrl.is_empty() || !is_digest_str(lib, true) {
                                push_fail(&mut failures, rec_seq, RuleId::V10, "fault", "invalid fault record fields", None);
                            }
                        } else if cl.is_empty() || ctrl.is_empty() || !is_digest_str(lib, true) {
                            push_fail(&mut failures, rec_seq, RuleId::V10, "fault", "invalid fault record fields", None);
                        }
                    } else {
                        push_fail(&mut failures, rec_seq, RuleId::V02, "fault", "fault must be {class, library, trial, control}", None);
                    }
                }
                None => {}
            }
        }

        // V-11, V-12, V-13: real-binary exec checks.
        if !missing_keys.contains("exec") {
            let needs_exec = ctx.require_exec_steps.contains(step_name) || step_name.starts_with("exec.");
            match parsed.get("exec") {
                Some(Value::Null) if needs_exec => {
                    push_fail(&mut failures, rec_seq, RuleId::V11, "exec", format!("binary step `{step_name}` missing exec record"), None);
                }
                Some(Value::Null) => {}
                Some(ex) => {
                    let bin = ex.get("bin").and_then(Value::as_str).unwrap_or("");
                    let bdig = ex.get("bin_digest").and_then(Value::as_str).unwrap_or("");
                    let allowed_bin = BUILTIN_EXEC_BINS.contains(&bin) || ctx.known_fixture_bins.contains(bin);
                    let role = format!("bin:{bin}");
                    let pinned = start_inputs.get(&role).map(String::as_str);
                    let pin_ok = !(saw_start && start_inputs_ok) || pinned == Some(bdig);
                    if !allowed_bin || !pin_ok || !is_digest_str(bdig, false) {
                        push_fail(&mut failures, rec_seq, RuleId::V12, "exec.bin_digest", format!("exec.bin `{bin}` digest `{bdig}` failed binding against run.start.inputs[\"{role}\"]={pinned:?}"), None);
                    }
                    if let Some(Value::Object(em)) = ex.get("env") {
                        for (ek, _) in em {
                            if !is_allowed_env_key(ek) {
                                if is_secret_env_key(ek) {
                                    if !v14_hit {
                                        v14_hit = true;
                                        push_fail(&mut failures, rec_seq, RuleId::V14, &format!("exec.env.{ek}"), format!("secret-bearing env key `{ek}` forbidden"), None);
                                    }
                                } else {
                                    push_fail(&mut failures, rec_seq, RuleId::V13, &format!("exec.env.{ek}"), format!("non-allow-listed env key `{ek}`"), None);
                                }
                            }
                        }
                    }
                    let exit = ex.get("exit").and_then(|v| match v { Value::Number(n) => n.parse::<u64>().ok(), _ => None });
                    let sig = ex.get("signal").and_then(|v| match v { Value::Number(n) => n.parse::<u64>().ok(), _ => None });
                    let has_env_dig = ex.get("envelope_digest").is_some_and(|v| !matches!(v, Value::Null));
                    let has_env_ev = ex.get("envelope_event").is_some_and(|v| !matches!(v, Value::Null));
                    let env_dig = ex.get("envelope_digest").and_then(Value::as_str);
                    let env_ev = ex.get("envelope_event").and_then(Value::as_str);
                    let exit_sig_invalid = (exit.is_some() && sig.is_some()) || sig == Some(0);
                    match ex.get("outcome").and_then(Value::as_str).and_then(ExecOutcome::parse) {
                        Some(ExecOutcome::Envelope) => {
                            let ok_ev = match (env_ev, exit) {
                                (Some("result"), Some(0)) => top_refusal_code.is_none(),
                                // §44.2 gives usage errors exit 2 and a parser family of refusals, but none is registered.
                                // Until one is, the command line reports them as a result, `faceplate.diagnostic`.
                                (Some("result"), Some(2)) => {
                                    ex.get("bin").and_then(Value::as_str) == Some("fpline") && top_refusal_code.is_none()
                                }
                                (Some("refusal"), Some(c)) if (2..=9).contains(&c) => {
                                    top_refusal_code.is_some_and(|rc| {
                                        refusals.tombstone(rc).is_none()
                                            && refusals.by_code(rc).is_some_and(|r| {
                                                u64::from(r.exit) == c
                                                    || (r.exit_display == "0/8" && (c == 0 || c == 8))
                                            })
                                    })
                                }
                                _ => false,
                            };
                            if exit_sig_invalid || sig.is_some() || !env_dig.is_some_and(|d| is_digest_str(d, true)) || !ok_ev {
                                push_fail(&mut failures, rec_seq, RuleId::V13, "exec.outcome", format!("inconsistent envelope outcome (exit={exit:?}, signal={sig:?}, event={env_ev:?})"), None);
                            }
                        }
                        Some(ExecOutcome::ExitNoEnvelope) => {
                            if exit_sig_invalid || sig.is_some() || exit.is_none() || has_env_dig || has_env_ev {
                                push_fail(&mut failures, rec_seq, RuleId::V13, "exec.outcome", "exit_no_envelope requires exit != null, signal == null, and no envelope", None);
                            }
                        }
                        Some(ExecOutcome::Signal) => {
                            if exit_sig_invalid || exit.is_some() || !sig.is_some_and(|s| s >= 1) || has_env_dig || has_env_ev {
                                push_fail(&mut failures, rec_seq, RuleId::V13, "exec.outcome", "signal outcome requires signal >= 1, exit == null, and no envelope", None);
                            }
                        }
                        Some(ExecOutcome::TransportLoss) => {
                            if exit_sig_invalid || has_env_dig || has_env_ev {
                                push_fail(&mut failures, rec_seq, RuleId::V13, "exec.outcome", "transport_loss must not claim terminal envelope or conflicting exit/signal", None);
                            }
                        }
                        Some(ExecOutcome::IndeterminateWrite) => {
                            if exit_sig_invalid || has_env_dig || has_env_ev || decision == "none" {
                                push_fail(&mut failures, rec_seq, RuleId::V13, "exec.outcome", "indeterminate_write requires no terminal envelope, valid exit/signal, and decision != none", None);
                            }
                        }
                        None => push_fail(&mut failures, rec_seq, RuleId::V02, "exec.outcome", "unknown exec.outcome", None),
                    }
                }
                None => {}
            }
        }

        // V-21: crash_pack placement & member verification.
        let is_last_end = idx + 1 == raw_lines.len() && step_name == "run.end";
        if !missing_keys.contains("crash_pack") {
            match (is_last_end, verdict, parsed.get("crash_pack")) {
                (true, "FAIL", Some(Value::String(cp))) if is_digest_str(cp, true) => {
                    if let Some(cas) = ctx.cas {
                        match CrashPack::load_from_cas_bytes(cas, cp) {
                            Ok((pack, raw_pack)) => {
                                if let Err(e) = pack.verified_failure(Some(&raw_lines), None) {
                                    push_fail(&mut failures, rec_seq, RuleId::V21, "crash_pack", e.to_string(), None);
                                }
                                if let Ok(pack_val) = fpline_formats::testlog::parse_crash_pack_json(&raw_pack) {
                                    check_pack_security(&pack_val, rec_seq, ctx, &mut failures);
                                }
                            }
                            Err(e) => {
                                push_fail(&mut failures, rec_seq, RuleId::V21, "crash_pack", e.to_string(), None);
                            }
                        }
                    } else if require_evidence {
                        push_fail(&mut failures, rec_seq, RuleId::V21, "crash_pack", "CAS required to verify the cited crash pack", None);
                    }
                }
                (true, "FAIL", _) => {
                    push_fail(&mut failures, rec_seq, RuleId::V21, "crash_pack", "FAIL run.end requires blake3: crash_pack digest in CAS", None);
                }
                (_, _, Some(Value::Null)) => {}
                (_, _, Some(_)) => {
                    push_fail(&mut failures, rec_seq, RuleId::V21, "crash_pack", "crash_pack must be null except on FAIL run.end", None);
                }
                _ => {}
            }
        }

        // Tally interior step verdicts (between run.start and run.end).
        if is_interior {
            match verdict {
                "PASS" => step_pass += 1,
                "FAIL" => step_fail += 1,
                "NOT-RUN" => step_nr += 1,
                _ => {
                    skipped_interior_step = true;
                }
            }
        } else if is_last_end {
            last_idx_end_rec = Some((rec_seq, parsed.clone()));
        }

        // V-20: canonical encoding + strict FMT-TESTLOG-1 codec rejection fallback
        // (never allow a line that `Record::from_value` rejects to pass as `valid: true`).
        if missing_keys.is_empty() && !saw_v17 && !saw_v19 {
            if !check_nfc_recursive(&parsed) {
                push_fail(&mut failures, rec_seq, RuleId::V20, "schema", "record contains non-NFC Unicode string", None);
            } else {
                let mut re = String::new();
                write_value_json(&mut re, &parsed);
                let top_order_ok = entries.len() == KEYS.len()
                    && entries.iter().zip(KEYS.iter()).all(|((k, _), req)| k == req);
                let mut with_lf = clean_line.to_vec();
                with_lf.push(b'\n');
                match Record::from_value(parsed.clone()) {
                    Ok(rec_obj) => {
                        if rec_obj.encode_line().ok().is_some_and(|canon| canon != with_lf) {
                            push_fail(&mut failures, rec_seq, RuleId::V20, "schema", "non-canonical JSON key order, map sorting, or whitespace", None);
                        }
                    }
                    Err(e) => {
                        if !top_order_ok || re.as_bytes() != clean_line {
                            push_fail(&mut failures, rec_seq, RuleId::V20, "schema", "non-canonical JSON key order, map sorting, or whitespace", None);
                        } else if failures.len() == line_fail_start {
                            let msg = e.to_string();
                            let rule = if msg.to_ascii_lowercase().contains("canonical") {
                                RuleId::V20
                            } else {
                                RuleId::V02
                            };
                            push_fail(&mut failures, rec_seq, rule, "schema", format!("codec rejected record: {msg}"), None);
                        }
                    }
                }
            }
        }
    }

    // V-22: run.end counts and overall verdict conservation (suppress when an interior line
    // was skipped for a structural/schema error such as V-03 or malformed verdict).
    let step_total = step_pass + step_fail + step_nr;
    if saw_start && saw_end && !skipped_interior_step && let Some((end_seq, end_val)) = last_idx_end_rec {
        // Counts can be recomputed after dropping a whole step. Only the
        // verifier's frozen set can establish that an execution was omitted.
        if names_complete && step_total > 0 {
            for name in missing_fault {
                push_fail(&mut failures, end_seq, RuleId::V10, "fault",
                    format!("missing required fault step `{name}`"), None);
            }
            for name in missing_exec {
                push_fail(&mut failures, end_seq, RuleId::V11, "exec",
                    format!("missing required binary step `{name}`"), None);
            }
        }
        let exp_verdict = if step_fail > 0 { "FAIL" } else if step_nr > 0 { "NOT-RUN" } else { "PASS" };
        let got_verdict = end_val.get("verdict").and_then(Value::as_str).unwrap_or("");
        if got_verdict != exp_verdict {
            push_fail(&mut failures, end_seq, RuleId::V22, "verdict", format!("run.end verdict `{got_verdict}` != expected `{exp_verdict}`"), None);
        }
        let counts_ok = end_val.get("observed").is_some_and(|o| {
            o.get("t").and_then(Value::as_str) == Some("counts")
                && o.get("n").and_then(Value::as_str) == Some(step_total.to_string().as_str())
                && o.get("pass").and_then(Value::as_str) == Some(step_pass.to_string().as_str())
                && o.get("fail").and_then(Value::as_str) == Some(step_fail.to_string().as_str())
                && o.get("not_run").and_then(Value::as_str) == Some(step_nr.to_string().as_str())
        });
        if !counts_ok {
            push_fail(&mut failures, end_seq, RuleId::V22, "observed", format!("run.end counts mismatch (expected n={step_total}, pass={step_pass}, fail={step_fail}, not_run={step_nr})"), None);
        }
    }

    let valid = failures.is_empty();
    let trace_digest = if valid {
        trace_digest_bytes(disk_bytes)
            .ok()
            .map(|d| format!("blake3:{}", d.to_hex()))
    } else {
        None
    };
    ValidationReport {
        log_digest,
        cas_root,
        trace_digest,
        valid,
        counts: (step_total, step_pass, step_fail, step_nr),
        failures,
    }
}
