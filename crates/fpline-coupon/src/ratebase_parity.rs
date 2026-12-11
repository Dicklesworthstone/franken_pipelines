//! BD-420: Reusable independent Ratebase runner and shipped CLI evidence join
//! (`BDF-059`, `§44.3`, `§51.3`, `§51.5`, `§51.10`, `§57.7 rule 3`).
//!
//! Dev-only (`Layer::T` in `fpline-coupon`, zero production dependency). Joins
//! independently captured runner receipts (`BD-083..086`) to shipped `BD-092` CLI
//! receipts and `BD-097` gate reads on one pinned candidate cut without regenerating
//! expected records from candidate output or losing original receipt digests.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path};

use fpline_core::hash::{Hasher, hash, sha256_bytes};
use fpline_envelope::{JsonValue, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParityError {
    Io(String),
    Parse(String),
    EmptyApplicableRoster,
    AbsentFixture { case_id: String, path: String },
    FixtureDigestMismatch { case_id: String, expected: String, observed: String },
    OracleMismatch { case_id: String, expected: String, observed: String },
    SubjectMismatch { case_id: String, expected: String, observed: String },
    CutMismatch { case_id: String, field: &'static str, expected: String, observed: String },
    ForgedRunnerPass { case_id: String, detail: String },
    UnsupportedCoveredCaseSwap { case_id: String, detail: String },
    MissingCliProducer { case_id: String, verb: String },
    GateReadMismatch { case_id: String, detail: String },
}

impl fmt::Display for ParityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(m) => write!(f, "parity I/O error: {m}"),
            Self::Parse(m) => write!(f, "parity parse error: {m}"),
            Self::EmptyApplicableRoster => write!(f, "empty applicable Ratebase parity roster cannot claim CLI parity"),
            Self::AbsentFixture { case_id, path } => write!(f, "case `{case_id}` absent fixture `{path}`"),
            Self::FixtureDigestMismatch { case_id, expected, observed } => {
                write!(f, "case `{case_id}` fixture digest mismatch: expected {expected}, observed {observed}")
            }
            Self::OracleMismatch { case_id, expected, observed } => {
                write!(f, "case `{case_id}` oracle mismatch: expected {expected}, observed {observed}")
            }
            Self::SubjectMismatch { case_id, expected, observed } => {
                write!(f, "case `{case_id}` subject mismatch: expected `{expected}`, observed `{observed}`")
            }
            Self::CutMismatch { case_id, field, expected, observed } => {
                write!(f, "case `{case_id}` {field} mismatch: expected `{expected}`, observed `{observed}`")
            }
            Self::ForgedRunnerPass { case_id, detail } => {
                write!(f, "case `{case_id}` forged runner pass refused: {detail}")
            }
            Self::UnsupportedCoveredCaseSwap { case_id, detail } => {
                write!(f, "case `{case_id}` unsupported covered-case swap refused: {detail}")
            }
            Self::MissingCliProducer { case_id, verb } => {
                write!(f, "case `{case_id}` missing shipped CLI producer for `{verb}`")
            }
            Self::GateReadMismatch { case_id, detail } => {
                write!(f, "case `{case_id}` gate.read mismatch: {detail}")
            }
        }
    }
}

impl std::error::Error for ParityError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
pub enum ParityDecision {
    Joined,
    Withheld,
    NonShipped,
    Refused,
}

impl ParityDecision {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Joined => "joined",
            Self::Withheld => "withheld",
            Self::NonShipped => "non_shipped",
            Self::Refused => "refused",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateCutPin {
    pub commit: String,
    pub build_profile: String,
    pub filing_vintage_manifest_digest: String,
    pub evidence_anchor_digest: String,
}

impl CandidateCutPin {
    fn check_matches(&self, case_id: &str, other: &Self) -> Result<(), ParityError> {
        if self.commit != other.commit {
            return Err(ParityError::CutMismatch {
                case_id: case_id.to_owned(),
                field: "commit",
                expected: self.commit.clone(),
                observed: other.commit.clone(),
            });
        }
        if self.build_profile != other.build_profile {
            return Err(ParityError::CutMismatch {
                case_id: case_id.to_owned(),
                field: "build_profile",
                expected: self.build_profile.clone(),
                observed: other.build_profile.clone(),
            });
        }
        if self.filing_vintage_manifest_digest != other.filing_vintage_manifest_digest {
            return Err(ParityError::CutMismatch {
                case_id: case_id.to_owned(),
                field: "filing_vintage_manifest_digest",
                expected: self.filing_vintage_manifest_digest.clone(),
                observed: other.filing_vintage_manifest_digest.clone(),
            });
        }
        if self.evidence_anchor_digest != other.evidence_anchor_digest {
            return Err(ParityError::CutMismatch {
                case_id: case_id.to_owned(),
                field: "evidence_anchor_digest",
                expected: self.evidence_anchor_digest.clone(),
                observed: other.evidence_anchor_digest.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParityCaseSpec {
    pub case_id: String,
    pub fixture_id: String,
    pub fixture_file: String,
    pub fixture_blake3: String,
    pub fixture_sha256: String,
    pub bead: String,
    pub oracle_id: String,
    pub oracle_digest: String,
    pub subject: String,
    pub unit: String,
    pub gate: Option<String>,
    pub stage: Option<String>,
    pub shipped_verb: String,
    pub shipped_recipe: String,
    pub handler_version: String,
    pub expected_cli_decision: ParityDecision,
    pub expected: JsonValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseManifest {
    pub manifest_id: String,
    pub manifest_digest: String,
    pub volatile_fields: Vec<String>,
    pub cases: Vec<ParityCaseSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunnerReceipt {
    pub case_id: String,
    pub subject: String,
    pub oracle_id: String,
    pub oracle_digest: String,
    pub fixture_digest: String,
    pub cut: CandidateCutPin,
    pub passed: bool,
    pub record_only: bool,
    pub measured_denominators: u64,
    pub unit: String,
    pub expected_refusal_code: Option<u16>,
    pub observed_payload: JsonValue,
    pub log_digest: String,
    pub receipt_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliReceipt {
    pub case_id: String,
    pub subject: String,
    pub verb: String,
    pub handler_version: String,
    pub cut: CandidateCutPin,
    pub shipped: bool,
    pub exit_code: u8,
    pub refusal_code: Option<u16>,
    pub refusal_title: Option<String>,
    pub raw_envelope: JsonValue,
    pub receipt_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateReadReceipt {
    pub gate_id: String,
    pub stage: String,
    pub acceptance_class: String,
    pub record_id: String,
    pub cut: CandidateCutPin,
    pub receipt_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedCaseWitness {
    pub case_id: String,
    pub fixture_id: String,
    pub subject: String,
    pub gate: Option<String>,
    pub stage: Option<String>,
    pub decision: ParityDecision,
    pub record_class_preserved: bool,
    pub runner_receipt_digest: String,
    pub cli_receipt_digest: Option<String>,
    pub gate_read_digest: Option<String>,
    pub canonical_cli_envelope_digest: Option<String>,
    pub refusal_code: Option<u16>,
    pub refusal_title: Option<String>,
    pub slice_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedParityWitness {
    pub manifest_id: String,
    pub manifest_digest: String,
    pub cut: CandidateCutPin,
    pub covered_count: usize,
    pub joined_count: usize,
    pub withheld_count: usize,
    pub non_shipped_count: usize,
    pub refused_count: usize,
    pub cases: BTreeMap<String, JoinedCaseWitness>,
    pub witness_digest: String,
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn blake3_prefixed(bytes: &[u8]) -> String {
    format!("blake3:{}", hash(bytes).to_hex())
}

pub fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{}", hex_lower(&sha256_bytes(bytes)))
}

fn j_obj<'a>(v: &'a JsonValue, ctx: &str) -> Result<&'a BTreeMap<String, JsonValue>, ParityError> {
    match v {
        JsonValue::Object(m) => Ok(m),
        _ => Err(ParityError::Parse(format!("expected JSON object at {ctx}"))),
    }
}

fn j_str<'a>(m: &'a BTreeMap<String, JsonValue>, k: &str) -> Result<&'a str, ParityError> {
    m.get(k)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| ParityError::Parse(format!("missing string field `{k}`")))
}

fn j_opt_str(m: &BTreeMap<String, JsonValue>, k: &str) -> Option<String> {
    m.get(k).and_then(JsonValue::as_str).map(str::to_owned)
}

fn parse_decision(s: &str) -> Result<ParityDecision, ParityError> {
    match s {
        "joined" => Ok(ParityDecision::Joined),
        "withheld" => Ok(ParityDecision::Withheld),
        "non_shipped" => Ok(ParityDecision::NonShipped),
        "refused" => Ok(ParityDecision::Refused),
        other => Err(ParityError::Parse(format!("unknown parity decision `{other}`"))),
    }
}

/// Strip ONLY registry-declared volatile fields recursively from a JSON value.
/// Domain results, units, refusal codes, and content digests are never altered.
#[must_use]
pub fn canonicalize_volatile(val: &JsonValue, volatile_fields: &[String]) -> JsonValue {
    let vols: BTreeSet<&str> = volatile_fields.iter().map(String::as_str).collect();
    fn strip(v: &JsonValue, vols: &BTreeSet<&str>) -> JsonValue {
        match v {
            JsonValue::Object(map) => {
                let mut out = BTreeMap::new();
                for (k, child) in map {
                    if !vols.contains(k.as_str()) {
                        out.insert(k.clone(), strip(child, vols));
                    }
                }
                JsonValue::Object(out)
            }
            JsonValue::Array(arr) => JsonValue::Array(arr.iter().map(|c| strip(c, vols)).collect()),
            other => other.clone(),
        }
    }
    strip(val, &vols)
}

/// Load and verify `data/fixtures/ratebase_parity/manifest.json` and every pinned fixture file.
pub fn load_and_verify_manifest(pack_dir: &Path) -> Result<CaseManifest, ParityError> {
    let manifest_bytes = fs::read(pack_dir.join("manifest.json"))
        .map_err(|e| ParityError::Io(format!("read manifest.json: {e}")))?;
    let manifest_digest = blake3_prefixed(&manifest_bytes);
    let root_val = json::parse(&manifest_bytes)
        .map_err(|e| ParityError::Parse(format!("parse manifest.json: {e}")))?;
    let root = j_obj(&root_val, "manifest")?;
    if j_str(root, "schema")? != "fpline.ratebase_parity_manifest/1" {
        return Err(ParityError::Parse("unexpected parity manifest schema".into()));
    }
    let manifest_id = j_str(root, "manifest_id")?.to_owned();
    let volatile_fields: Vec<String> = match root.get("volatile_fields") {
        Some(JsonValue::Array(arr)) => arr.iter().filter_map(JsonValue::as_str).map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    let Some(JsonValue::Array(raw_cases)) = root.get("cases") else {
        return Err(ParityError::Parse("manifest missing `cases` array".into()));
    };
    if raw_cases.is_empty() {
        return Err(ParityError::EmptyApplicableRoster);
    }

    let mut cases = Vec::with_capacity(raw_cases.len());
    let mut seen_case_ids = BTreeSet::new();
    for rc in raw_cases {
        let cm = j_obj(rc, "case")?;
        let case_id = j_str(cm, "case_id")?.to_owned();
        if !seen_case_ids.insert(case_id.clone()) {
            return Err(ParityError::Parse(format!("duplicate case_id `{case_id}` in manifest")));
        }
        let fixture_file = j_str(cm, "fixture_file")?.to_owned();
        let rel = Path::new(&fixture_file);
        if fixture_file.is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(ParityError::Parse(format!(
                "case `{case_id}` fixture_file `{fixture_file}` must be a safe relative path"
            )));
        }
        let fpath = pack_dir.join(rel);
        if !fpath.is_file() {
            return Err(ParityError::AbsentFixture {
                case_id,
                path: fpath.display().to_string(),
            });
        }
        let fbytes = fs::read(&fpath).map_err(|e| ParityError::Io(format!("read {fixture_file}: {e}")))?;
        let obs_b3 = blake3_prefixed(&fbytes);
        let obs_s256 = sha256_prefixed(&fbytes);
        let exp_b3 = j_str(cm, "fixture_blake3")?.to_owned();
        let exp_s256 = j_str(cm, "fixture_sha256")?.to_owned();
        if obs_b3 != exp_b3 {
            return Err(ParityError::FixtureDigestMismatch {
                case_id,
                expected: exp_b3,
                observed: obs_b3,
            });
        }
        if obs_s256 != exp_s256 {
            return Err(ParityError::FixtureDigestMismatch {
                case_id,
                expected: exp_s256,
                observed: obs_s256,
            });
        }
        let expected = cm
            .get("expected")
            .cloned()
            .ok_or_else(|| ParityError::Parse(format!("case `{case_id}` missing `expected`")))?;

        cases.push(ParityCaseSpec {
            case_id,
            fixture_id: j_str(cm, "fixture_id")?.to_owned(),
            fixture_file,
            fixture_blake3: exp_b3,
            fixture_sha256: exp_s256,
            bead: j_str(cm, "bead")?.to_owned(),
            oracle_id: j_str(cm, "oracle_id")?.to_owned(),
            oracle_digest: j_str(cm, "oracle_digest")?.to_owned(),
            subject: j_str(cm, "subject")?.to_owned(),
            unit: j_str(cm, "unit")?.to_owned(),
            gate: j_opt_str(cm, "gate"),
            stage: j_opt_str(cm, "stage"),
            shipped_verb: j_str(cm, "shipped_verb")?.to_owned(),
            shipped_recipe: j_str(cm, "shipped_recipe")?.to_owned(),
            handler_version: j_str(cm, "handler_version")?.to_owned(),
            expected_cli_decision: parse_decision(j_str(cm, "expected_cli_decision")?)?,
            expected,
        });
    }

    Ok(CaseManifest {
        manifest_id,
        manifest_digest,
        volatile_fields,
        cases,
    })
}

fn hash_slice(w: &JoinedCaseWitness, fixture_b3: &str) -> String {
    let mut h = Hasher::new();
    h.update(b"fpline.bd420.slice.v1\0");
    for s in [
        w.case_id.as_str(),
        w.fixture_id.as_str(),
        fixture_b3,
        w.subject.as_str(),
        w.gate.as_deref().unwrap_or(""),
        w.stage.as_deref().unwrap_or(""),
        w.decision.as_str(),
        if w.record_class_preserved { "record" } else { "non-record" },
        w.runner_receipt_digest.as_str(),
        w.cli_receipt_digest.as_deref().unwrap_or(""),
        w.gate_read_digest.as_deref().unwrap_or(""),
        w.canonical_cli_envelope_digest.as_deref().unwrap_or(""),
        w.refusal_title.as_deref().unwrap_or(""),
    ] {
        h.update(&(s.len() as u32).to_le_bytes());
        h.update(s.as_bytes());
    }
    h.update(&u32::from(w.refusal_code.unwrap_or(0)).to_le_bytes());
    format!("blake3:{}", h.finalize().to_hex())
}

/// Join independently captured runner receipts, shipped CLI receipts, and `BD-097` gate reads
/// onto one candidate cut. Strictly order-invariant; retains runner and CLI receipt digests separately.
pub fn join_parity_witness(
    manifest: &CaseManifest,
    cut: &CandidateCutPin,
    runner_receipts: &[RunnerReceipt],
    cli_receipts: &[CliReceipt],
    gate_reads: &[GateReadReceipt],
) -> Result<JoinedParityWitness, ParityError> {
    if manifest.cases.is_empty() {
        return Err(ParityError::EmptyApplicableRoster);
    }
    let mut runners_by_id: BTreeMap<&str, &RunnerReceipt> = BTreeMap::new();
    for r in runner_receipts {
        if runners_by_id.insert(r.case_id.as_str(), r).is_some() {
            return Err(ParityError::Parse(format!("duplicate runner receipt for case `{}`", r.case_id)));
        }
    }
    let mut clis_by_id: BTreeMap<&str, &CliReceipt> = BTreeMap::new();
    for c in cli_receipts {
        if clis_by_id.insert(c.case_id.as_str(), c).is_some() {
            return Err(ParityError::Parse(format!("duplicate CLI receipt for case `{}`", c.case_id)));
        }
    }
    let mut gates_by_id: BTreeMap<&str, &GateReadReceipt> = BTreeMap::new();
    for g in gate_reads {
        if gates_by_id.insert(g.gate_id.as_str(), g).is_some() {
            return Err(ParityError::Parse(format!("duplicate gate.read receipt for gate `{}`", g.gate_id)));
        }
    }

    let mut cases_out: BTreeMap<String, JoinedCaseWitness> = BTreeMap::new();
    let mut joined_count = 0usize;
    let mut withheld_count = 0usize;
    let mut non_shipped_count = 0usize;
    let mut refused_count = 0usize;

    for spec in &manifest.cases {
        let Some(&rr) = runners_by_id.get(spec.case_id.as_str()) else {
            return Err(ParityError::AbsentFixture {
                case_id: spec.case_id.clone(),
                path: format!("runner_receipt:{}", spec.case_id),
            });
        };
        cut.check_matches(&spec.case_id, &rr.cut)?;
        if rr.subject != spec.subject {
            return Err(ParityError::SubjectMismatch {
                case_id: spec.case_id.clone(),
                expected: spec.subject.clone(),
                observed: rr.subject.clone(),
            });
        }
        if rr.oracle_id != spec.oracle_id || rr.oracle_digest != spec.oracle_digest {
            return Err(ParityError::OracleMismatch {
                case_id: spec.case_id.clone(),
                expected: format!("{}:{}", spec.oracle_id, spec.oracle_digest),
                observed: format!("{}:{}", rr.oracle_id, rr.oracle_digest),
            });
        }
        if rr.fixture_digest != spec.fixture_blake3 {
            return Err(ParityError::FixtureDigestMismatch {
                case_id: spec.case_id.clone(),
                expected: spec.fixture_blake3.clone(),
                observed: rr.fixture_digest.clone(),
            });
        }
        if rr.unit != spec.unit {
            return Err(ParityError::UnsupportedCoveredCaseSwap {
                case_id: spec.case_id.clone(),
                detail: format!("unit `{}` != expected `{}`", rr.unit, spec.unit),
            });
        }
        if rr.measured_denominators == 0 || rr.log_digest.trim().is_empty() || rr.receipt_digest.trim().is_empty() {
            return Err(ParityError::ForgedRunnerPass {
                case_id: spec.case_id.clone(),
                detail: "runner receipt requires measured_denominators > 0 and non-empty log/receipt digests".into(),
            });
        }
        // Forged runner pass check: a non-record runner claiming PASS while its observed payload disagrees with pinned expected fails!
        if rr.passed && !rr.record_only && rr.expected_refusal_code.is_none() && rr.observed_payload != spec.expected {
            return Err(ParityError::ForgedRunnerPass {
                case_id: spec.case_id.clone(),
                detail: "runner claimed PASS while observed_payload disagreed with pinned fixture expected".into(),
            });
        }

        // Gate read check for registered gates (specifically KA-RB-GAS record class!)
        let mut gate_read_digest = None;
        let mut record_class_preserved = rr.record_only;
        if let Some(ref gid) = spec.gate
            && let Some(&gr) = gates_by_id.get(gid.as_str())
        {
            cut.check_matches(&spec.case_id, &gr.cut)?;
            if let Some(ref st) = spec.stage
                && &gr.stage != st
            {
                return Err(ParityError::GateReadMismatch {
                    case_id: spec.case_id.clone(),
                    detail: format!("gate `{gid}` stage `{}` != expected `{st}`", gr.stage),
                });
            }
            if gid == "KA-RB-GAS" {
                if gr.acceptance_class != "record" {
                    return Err(ParityError::GateReadMismatch {
                        case_id: spec.case_id.clone(),
                        detail: format!("KA-RB-GAS must stay record class, got `{}`", gr.acceptance_class),
                    });
                }
                record_class_preserved = true;
            }
            gate_read_digest = Some(gr.receipt_digest.clone());
        } else if spec.gate.as_deref() == Some("KA-RB-GAS") {
            return Err(ParityError::GateReadMismatch {
                case_id: spec.case_id.clone(),
                detail: "KA-RB-GAS requires a BD-097 gate.read receipt (`fpline gate show KA-RB-GAS`)".into(),
            });
        }

        // CLI receipt join
        let (decision, cli_dig, canon_env_dig, ref_code, ref_title) = match clis_by_id.get(spec.case_id.as_str()) {
            None => {
                if spec.expected_cli_decision == ParityDecision::NonShipped {
                    (ParityDecision::NonShipped, None, None, None, None)
                } else {
                    return Err(ParityError::MissingCliProducer {
                        case_id: spec.case_id.clone(),
                        verb: spec.shipped_verb.clone(),
                    });
                }
            }
            Some(&cli) => {
                cut.check_matches(&spec.case_id, &cli.cut)?;
                if cli.subject != spec.subject {
                    return Err(ParityError::SubjectMismatch {
                        case_id: spec.case_id.clone(),
                        expected: spec.subject.clone(),
                        observed: cli.subject.clone(),
                    });
                }
                if cli.verb != spec.shipped_verb {
                    return Err(ParityError::UnsupportedCoveredCaseSwap {
                        case_id: spec.case_id.clone(),
                        detail: format!("CLI verb `{}` != expected `{}`", cli.verb, spec.shipped_verb),
                    });
                }
                if !cli.shipped {
                    if spec.expected_cli_decision != ParityDecision::NonShipped {
                        return Err(ParityError::MissingCliProducer {
                            case_id: spec.case_id.clone(),
                            verb: spec.shipped_verb.clone(),
                        });
                    }
                    (ParityDecision::NonShipped, Some(cli.receipt_digest.clone()), None, cli.refusal_code, cli.refusal_title.clone())
                } else {
                    if cli.receipt_digest == rr.receipt_digest {
                        return Err(ParityError::ForgedRunnerPass {
                            case_id: spec.case_id.clone(),
                            detail: "CLI receipt digest must stay distinct from independent runner receipt digest".into(),
                        });
                    }
                    let stripped = canonicalize_volatile(&cli.raw_envelope, &manifest.volatile_fields);
                    let enc = json::encode(&stripped)
                        .map_err(|e| ParityError::Parse(format!("encode canonical envelope: {e}")))?;
                    let cdig = blake3_prefixed(&enc);
                    let dec = if cli.refusal_code.is_some() {
                        if let Some(exp_rc) = rr.expected_refusal_code {
                            if cli.refusal_code != Some(exp_rc) {
                                return Err(ParityError::UnsupportedCoveredCaseSwap {
                                    case_id: spec.case_id.clone(),
                                    detail: format!(
                                        "refusal code {:?} != expected {exp_rc}",
                                        cli.refusal_code
                                    ),
                                });
                            }
                            ParityDecision::Refused
                        } else if spec.expected_cli_decision == ParityDecision::Withheld {
                            ParityDecision::Withheld
                        } else {
                            ParityDecision::Refused
                        }
                    } else if cli.exit_code == 0 {
                        if spec.expected_cli_decision == ParityDecision::NonShipped {
                            return Err(ParityError::UnsupportedCoveredCaseSwap {
                                case_id: spec.case_id.clone(),
                                detail: "non_shipped case unexpectedly returned shipped exit 0".into(),
                            });
                        }
                        if let Some(exp_rc) = rr.expected_refusal_code {
                            return Err(ParityError::UnsupportedCoveredCaseSwap {
                                case_id: spec.case_id.clone(),
                                detail: format!("expected refusal code {exp_rc} but CLI returned exit 0"),
                            });
                        }
                        ParityDecision::Joined
                    } else {
                        ParityDecision::Withheld
                    };
                    (dec, Some(cli.receipt_digest.clone()), Some(cdig), cli.refusal_code, cli.refusal_title.clone())
                }
            }
        };

        match decision {
            ParityDecision::Joined => joined_count += 1,
            ParityDecision::Withheld => withheld_count += 1,
            ParityDecision::NonShipped => non_shipped_count += 1,
            ParityDecision::Refused => refused_count += 1,
        }

        let mut cw = JoinedCaseWitness {
            case_id: spec.case_id.clone(),
            fixture_id: spec.fixture_id.clone(),
            subject: spec.subject.clone(),
            gate: spec.gate.clone(),
            stage: spec.stage.clone(),
            decision,
            record_class_preserved,
            runner_receipt_digest: rr.receipt_digest.clone(),
            cli_receipt_digest: cli_dig,
            gate_read_digest,
            canonical_cli_envelope_digest: canon_env_dig,
            refusal_code: ref_code,
            refusal_title: ref_title,
            slice_digest: String::new(),
        };
        cw.slice_digest = hash_slice(&cw, &spec.fixture_blake3);
        cases_out.insert(spec.case_id.clone(), cw);
    }

    let mut wh = Hasher::new();
    wh.update(b"fpline.bd420.witness.v1\0");
    wh.update(manifest.manifest_id.as_bytes());
    wh.update(b"\0");
    wh.update(cut.commit.as_bytes());
    wh.update(b"\0");
    wh.update(cut.build_profile.as_bytes());
    wh.update(b"\0");
    wh.update(cut.filing_vintage_manifest_digest.as_bytes());
    wh.update(b"\0");
    wh.update(cut.evidence_anchor_digest.as_bytes());
    wh.update(b"\0");
    for (cid, cw) in &cases_out {
        wh.update(cid.as_bytes());
        wh.update(b"=");
        wh.update(cw.slice_digest.as_bytes());
        wh.update(b"\n");
    }
    let witness_digest = format!("blake3:{}", wh.finalize().to_hex());

    Ok(JoinedParityWitness {
        manifest_id: manifest.manifest_id.clone(),
        manifest_digest: manifest.manifest_digest.clone(),
        cut: cut.clone(),
        covered_count: cases_out.len(),
        joined_count,
        withheld_count,
        non_shipped_count,
        refused_count,
        cases: cases_out,
        witness_digest,
    })
}
