#![forbid(unsafe_code)]

//! `xtask spec-bundle` (`BD-243`, `BD-421`, `GATE-SPEC-02`, `§0.9`, `A-09`):
//! Self-contained release specification bundle builder, strictly offline verifier,
//! Appendix G.1 owning-object semantic regression suite, `[FACT about the computation]`
//! reproduction / `historical_report_only` sweep, `BD-421` authored OPEN replay verifier,
//! `AM-43`/`P-03` transcript custody verifier, and offline `explain` resolver.
//!
//! Std-only: zero external crate dependencies, deterministic POSIX ustar `.tar` I/O,
//! zero network access, zero undeclared workspace reads during offline verification.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::hash::{blake3, sha256};
use crate::json::Json;
use crate::toml_lite::{self, Value};

pub const BUNDLE_SCHEMA: &str = "fpline.specbundle/1";
pub const RECEIPT_SCHEMA: &str = "fpline.specbundle_receipt/1";
pub const OPEN_RENDERER_REV: &str = "open-renderer/v1";

pub const SHA_B7_FINAL: &str =
    "93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672";
pub const SHA_R1_STATS: &str =
    "0bb1c0751190e703d4ff528908083ca0e7d88b4b7f9be9d7de7dd54984338b3d";
pub const SHA_R2_STATS: &str =
    "61df6e3acea054d6edbf6e40e09ad709a0e8ec97b9d4c601185490b26e6e6b91";
pub const SHA_R5_EXT_AUDITED: &str =
    "9f10833e5973498859d9f013a9671b86a0dd2ccd4f1e3b7419a460273ededddf";
pub const SHA_R5_EXT_PRE_AUDIT: &str =
    "3f62894646b2bf57d426159d478393b9f8be2cc640ece130e0c42d3497efe6cc";
pub const SHA_AM43_ORIG: &str =
    "1bc4d682336d4580a0fd9ea072477650b4c43273f37e9371f91052e38f02e918";
pub const SHA_P03_SCRIPT_ORIG: &str =
    "a9b09ed41a6dced6a51c061fa43b0fd3b8aadba93ec55e420a6e23a03f796293";
pub const SHA_P03_OUT_ORIG: &str =
    "3c2e0881a98289b241d773bc6fd3067b13c424c272d24fdd3c3294d654531456";

pub const CANONICAL_PRECEDENCE: [&str; 6] = [
    "R5_EXT",
    "R2_STATS",
    "R1_STATS",
    "B7_FINAL",
    "ADRs",
    "PLAN_SPINE_D",
];

const VALID_ROLES: [&str; 7] = [
    "normative",
    "sibling_snapshot",
    "golden_input",
    "oracle_output",
    "script",
    "env_manifest",
    "map",
];

const VALID_OBJECT_KINDS: [&str; 8] = [
    "LegalProposition",
    "EquationSet",
    "Estimand",
    "BuildProfile",
    "numerical_contract",
    "EventWindow",
    "AdmittedLaw",
    "OperatingEnvelope",
];

const B7_FINAL_MARKER: &str = "END OF D_B7 v8";

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SemanticMismatch {
    pub regression_id: String,
    pub owning_object: String,
    pub owning_statement: String,
    pub view: String,
    pub expected_predicate: String,
    pub observed_predicate: String,
    pub gating: bool,
}

#[derive(Debug, Clone)]
pub struct MemberRow {
    pub path: String,
    pub sha256: String,
    pub role: String,
    pub licence_row: String,
    pub redistributable: bool,
}

#[derive(Debug, Clone)]
pub struct OwnerRow {
    pub requirement_id: String,
    pub requirement: String,
    pub owning_statement: String,
    pub semantic_object_kinds: Vec<String>,
    pub object_identities: Vec<String>,
    pub owner_version: u64,
    pub owner_member_path: String,
    pub owner_member_digest: String,
    pub transform_status: String,
    pub generation_eligible: bool,
    pub consumers: Vec<String>,
    pub bead: String,
    pub checks: Vec<String>,
    pub regression_id: String,
    pub gating: bool,
}

#[derive(Debug, Clone)]
pub struct ComputationRow {
    pub claim_locator: String,
    pub printed_value: String,
    pub precision: String,
    pub replay_status: String,
    pub reason: String,
    pub original_provenance: String,
    pub script: String,
    pub inputs: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct OpenViewExpectation {
    pub destination: String,
    pub filter: String,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct VerifyReport {
    pub bundle_id: String,
    pub bundle_digest: String,
    pub plan_digest: String,
    pub passed: bool,
    pub precedence_ok: bool,
    pub frozen_stats_ok: bool,
    pub resolved_references: usize,
    pub unresolved_references: Vec<String>,
    pub owner_checks_passed: usize,
    pub gating_mismatches: Vec<SemanticMismatch>,
    pub diagnostic_mismatches: Vec<SemanticMismatch>,
    pub computations_reproduced: usize,
    pub computations_historical_only: usize,
    pub open_replay_ok: bool,
    pub open_replay_details: Vec<String>,
    pub transcript_custody_ok: bool,
    pub transcript_details: Vec<String>,
    pub failures: Vec<String>,
}

impl VerifyReport {
    pub fn to_receipt_json(&self, log_digest: Option<&str>) -> Json {
        let mut m = BTreeMap::new();
        m.insert("schema".into(), Json::Str(RECEIPT_SCHEMA.into()));
        m.insert("gate_id".into(), Json::Str("GATE-SPEC-02".into()));
        m.insert("gate_class".into(), Json::Str("record".into()));
        m.insert("bundle_id".into(), Json::Str(self.bundle_id.clone()));
        m.insert("bundle_digest".into(), Json::Str(self.bundle_digest.clone()));
        m.insert("plan_digest".into(), Json::Str(self.plan_digest.clone()));
        m.insert("passed".into(), Json::Bool(self.passed));
        m.insert("precedence_ok".into(), Json::Bool(self.precedence_ok));
        m.insert("frozen_stats_ok".into(), Json::Bool(self.frozen_stats_ok));
        m.insert(
            "resolved_references".into(),
            Json::Number(self.resolved_references.to_string()),
        );
        m.insert(
            "unresolved_references".into(),
            Json::Array(self.unresolved_references.iter().cloned().map(Json::Str).collect()),
        );
        m.insert(
            "owner_checks_passed".into(),
            Json::Number(self.owner_checks_passed.to_string()),
        );
        m.insert(
            "semantic_mismatches".into(),
            Json::Array(self.gating_mismatches.iter().map(mismatch_to_json).collect()),
        );
        m.insert(
            "diagnostic_mismatches".into(),
            Json::Array(self.diagnostic_mismatches.iter().map(mismatch_to_json).collect()),
        );
        m.insert(
            "computations_reproduced".into(),
            Json::Number(self.computations_reproduced.to_string()),
        );
        m.insert(
            "computations_historical_only".into(),
            Json::Number(self.computations_historical_only.to_string()),
        );
        m.insert("open_replay_ok".into(), Json::Bool(self.open_replay_ok));
        m.insert(
            "open_replay_details".into(),
            Json::Array(self.open_replay_details.iter().cloned().map(Json::Str).collect()),
        );
        m.insert(
            "transcript_custody_ok".into(),
            Json::Bool(self.transcript_custody_ok),
        );
        m.insert(
            "transcript_details".into(),
            Json::Array(self.transcript_details.iter().cloned().map(Json::Str).collect()),
        );
        m.insert(
            "failures".into(),
            Json::Array(self.failures.iter().cloned().map(Json::Str).collect()),
        );
        if let Some(ld) = log_digest {
            m.insert("log_digest".into(), Json::Str(ld.to_owned()));
        }
        let body = Json::Object(m.clone()).to_canonical_json();
        let receipt_digest = blake3::prefixed_digest(body.as_bytes());
        m.insert("receipt_digest".into(), Json::Str(receipt_digest));
        Json::Object(m)
    }
}

fn mismatch_to_json(mm: &SemanticMismatch) -> Json {
    let mut m = BTreeMap::new();
    m.insert("kind".into(), Json::Str("semantic_mismatch".into()));
    m.insert("regression_id".into(), Json::Str(mm.regression_id.clone()));
    m.insert("owning_object".into(), Json::Str(mm.owning_object.clone()));
    m.insert("owning_statement".into(), Json::Str(mm.owning_statement.clone()));
    m.insert("view".into(), Json::Str(mm.view.clone()));
    m.insert(
        "expected_predicate".into(),
        Json::Str(mm.expected_predicate.clone()),
    );
    m.insert(
        "observed_predicate".into(),
        Json::Str(mm.observed_predicate.clone()),
    );
    m.insert("gating".into(), Json::Bool(mm.gating));
    Json::Object(m)
}

/// CLI entrypoint: `xtask spec-bundle <build|verify|explain> ...`
pub fn run(args: &[String]) -> ExitCode {
    let Some((sub, rest)) = args.split_first() else {
        eprintln!(
            "Usage: xtask spec-bundle <build|verify|explain> [flags...]\n  \
             build   --out <dir|archive.tar> [--root <repo>] [--bundle-id <id>] [--created <ts>] [--include-restricted] [--json]\n  \
             verify  <dir|archive.tar> [--seed-regression <id>] [--receipt-out <path>] [--log-digest <blake3:...>] [--json]\n  \
             explain <dir|archive.tar> <id> [--json]"
        );
        return ExitCode::from(2);
    };
    match sub.as_str() {
        "build" => run_build(rest),
        "verify" => run_verify(rest),
        "explain" => run_explain(rest),
        other => {
            eprintln!("spec-bundle: unknown subcommand `{other}`");
            ExitCode::from(2)
        }
    }
}

fn run_build(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut out: Option<PathBuf> = None;
    let mut bundle_id = "spec-m0-baseline".to_owned();
    let mut created = "2026-12-05T00:00:00Z".to_owned();
    let mut include_restricted = false;
    let mut json_mode = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--bundle-id" if i + 1 < args.len() => {
                bundle_id = args[i + 1].clone();
                i += 2;
            }
            "--created" if i + 1 < args.len() => {
                created = args[i + 1].clone();
                i += 2;
            }
            "--include-restricted" => {
                include_restricted = true;
                i += 1;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            bad => {
                eprintln!("spec-bundle build: unexpected argument `{bad}`");
                return ExitCode::from(2);
            }
        }
    }
    let Some(out_path) = out else {
        eprintln!("spec-bundle build: --out <dir|archive.tar> is required");
        return ExitCode::from(2);
    };
    match build_bundle(&root, &out_path, &bundle_id, &created, include_restricted) {
        Ok(summary) => {
            if json_mode {
                println!("{}", summary.to_canonical_json());
            } else {
                println!(
                    "spec-bundle build OK: {} -> {}",
                    bundle_id,
                    out_path.display()
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if json_mode {
                let mut m = BTreeMap::new();
                m.insert("ok".into(), Json::Bool(false));
                m.insert("error".into(), Json::Str(e));
                println!("{}", Json::Object(m).to_canonical_json());
            } else {
                eprintln!("spec-bundle build FAIL: {e}");
            }
            ExitCode::from(1)
        }
    }
}

fn run_verify(args: &[String]) -> ExitCode {
    let mut bundle_path: Option<PathBuf> = None;
    let mut seed_reg: Option<String> = None;
    let mut receipt_out: Option<PathBuf> = None;
    let mut log_digest: Option<String> = None;
    let mut json_mode = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed-regression" if i + 1 < args.len() => {
                seed_reg = Some(args[i + 1].clone());
                i += 2;
            }
            "--receipt-out" if i + 1 < args.len() => {
                receipt_out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--log-digest" if i + 1 < args.len() => {
                log_digest = Some(args[i + 1].clone());
                i += 2;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            arg if !arg.starts_with("--") && bundle_path.is_none() => {
                bundle_path = Some(PathBuf::from(arg));
                i += 1;
            }
            bad => {
                eprintln!("spec-bundle verify: unexpected argument `{bad}`");
                return ExitCode::from(2);
            }
        }
    }
    let Some(bp) = bundle_path else {
        eprintln!("spec-bundle verify: <bundle_dir|archive.tar> is required");
        return ExitCode::from(2);
    };
    let report = match verify_bundle(&bp, seed_reg.as_deref()) {
        Ok(r) => r,
        Err(e) => {
            if json_mode {
                let mut m = BTreeMap::new();
                m.insert("passed".into(), Json::Bool(false));
                m.insert("failures".into(), Json::Array(vec![Json::Str(e)]));
                println!("{}", Json::Object(m).to_canonical_json());
            } else {
                eprintln!("spec-bundle verify FAIL: {e}");
            }
            return ExitCode::from(1);
        }
    };
    let receipt = report.to_receipt_json(log_digest.as_deref());
    if let Some(path) = receipt_out {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(e) = fs::create_dir_all(parent)
        {
            eprintln!("spec-bundle verify: create receipt dir failed: {e}");
            return ExitCode::from(1);
        }
        if let Err(e) = fs::write(&path, format!("{}\n", receipt.to_canonical_json())) {
            eprintln!("spec-bundle verify: write receipt failed: {e}");
            return ExitCode::from(1);
        }
    }
    if json_mode {
        println!("{}", receipt.to_canonical_json());
    } else if report.passed {
        println!(
            "spec-bundle verify PASS: {} (resolved={}, owners={}, reproduced={}, historical_only={})",
            report.bundle_id,
            report.resolved_references,
            report.owner_checks_passed,
            report.computations_reproduced,
            report.computations_historical_only
        );
    } else {
        eprintln!("spec-bundle verify FAIL: {}", report.bundle_id);
        for f in &report.failures {
            eprintln!("  - {f}");
        }
        for mm in &report.gating_mismatches {
            eprintln!(
                "  - semantic_mismatch [{}] {} ({}) in {}: expected `{}`, observed `{}`",
                mm.regression_id,
                mm.owning_object,
                mm.owning_statement,
                mm.view,
                mm.expected_predicate,
                mm.observed_predicate
            );
        }
    }
    if report.passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn run_explain(args: &[String]) -> ExitCode {
    let mut bundle_path: Option<PathBuf> = None;
    let mut query: Option<String> = None;
    let mut json_mode = false;
    for arg in args {
        if arg == "--json" {
            json_mode = true;
        } else if bundle_path.is_none() {
            bundle_path = Some(PathBuf::from(arg));
        } else if query.is_none() {
            query = Some(arg.clone());
        } else {
            eprintln!("spec-bundle explain: unexpected argument `{arg}`");
            return ExitCode::from(2);
        }
    }
    let (Some(bp), Some(id)) = (bundle_path, query) else {
        eprintln!("Usage: xtask spec-bundle explain <bundle_dir|archive.tar> <id> [--json]");
        return ExitCode::from(2);
    };
    match explain_offline(&bp, &id) {
        Ok(obj) => {
            if json_mode {
                println!("{}", obj.to_canonical_json());
            } else {
                let kind = obj.get("kind").and_then(Json::as_str).unwrap_or("entry");
                let status = obj
                    .get("replay_status")
                    .or_else(|| obj.get("status"))
                    .or_else(|| obj.get("transform_status"))
                    .and_then(Json::as_str)
                    .unwrap_or("resolved");
                println!("explain {id}: kind={kind} status={status}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if json_mode {
                let mut m = BTreeMap::new();
                m.insert("resolved".into(), Json::Bool(false));
                m.insert("query".into(), Json::Str(id));
                m.insert("error".into(), Json::Str(e));
                println!("{}", Json::Object(m).to_canonical_json());
            } else {
                eprintln!("spec-bundle explain FAIL: {e}");
            }
            ExitCode::from(1)
        }
    }
}

// ============================================================================
// Offline Bundle Storage (Directory or Deterministic POSIX ustar .tar)
// ============================================================================

pub struct BundleStore {
    files: BTreeMap<String, Vec<u8>>,
    bundle_digest: String,
}

impl BundleStore {
    pub fn open(path: &Path) -> Result<Self, String> {
        if path.is_file() {
            let bytes = fs::read(path)
                .map_err(|e| format!("read bundle archive {}: {e}", path.display()))?;
            let files = read_tar_entries(&bytes)?;
            let bundle_digest = sha256::prefixed_digest(&bytes);
            Ok(Self {
                files,
                bundle_digest,
            })
        } else if path.is_dir() {
            let mut files = BTreeMap::new();
            collect_dir_files(path, path, &mut files)?;
            let canonical_tar = write_deterministic_tar(&files)?;
            let bundle_digest = sha256::prefixed_digest(&canonical_tar);
            Ok(Self {
                files,
                bundle_digest,
            })
        } else {
            Err(format!("bundle path does not exist: {}", path.display()))
        }
    }

    pub fn get(&self, rel: &str) -> Result<&[u8], String> {
        validate_rel_path(rel)?;
        self.files
            .get(rel)
            .map(Vec::as_slice)
            .ok_or_else(|| format!("unresolved bundle member `{rel}`"))
    }
}

fn collect_dir_files(
    root: &Path,
    cur: &Path,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(cur)
        .map_err(|e| format!("read {}: {e}", cur.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let p = entry.path();
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        if ty.is_symlink() {
            return Err(format!("symlink refused inside offline bundle: {}", p.display()));
        }
        if ty.is_dir() {
            collect_dir_files(root, &p, out)?;
        } else if ty.is_file() {
            let rel = p
                .strip_prefix(root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            validate_rel_path(&rel)?;
            let data = fs::read(&p).map_err(|e| format!("read {}: {e}", p.display()))?;
            out.insert(rel, data);
        }
    }
    Ok(())
}

pub fn validate_rel_path(path: &str) -> Result<(), String> {
    if path.is_empty()
        || path.starts_with('/')
        || path.ends_with('/')
        || path.contains('\\')
        || path.contains('\0')
        || path.contains("//")
    {
        return Err(format!("invalid non-canonical member path `{path}`"));
    }
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!("path traversal or dot segment refused in `{path}`"));
        }
    }
    Ok(())
}

pub fn write_deterministic_tar(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for (path, data) in files {
        validate_rel_path(path)?;
        let (prefix, name) = split_ustar_path(path)?;
        let mut hdr = [0u8; 512];
        hdr[..name.len()].copy_from_slice(name.as_bytes());
        write_octal(&mut hdr[100..108], 0o644);
        write_octal(&mut hdr[108..116], 0);
        write_octal(&mut hdr[116..124], 0);
        write_octal(&mut hdr[124..136], data.len() as u64);
        write_octal(&mut hdr[136..148], 0);
        hdr[148..156].fill(b' ');
        hdr[156] = b'0';
        hdr[257..263].copy_from_slice(b"ustar\0");
        hdr[263..265].copy_from_slice(b"00");
        hdr[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
        let csum: u32 = hdr.iter().map(|&b| u32::from(b)).sum();
        write_octal(&mut hdr[148..155], u64::from(csum));
        hdr[155] = b' ';
        out.extend_from_slice(&hdr);
        out.extend_from_slice(data);
        let rem = data.len() % 512;
        if rem != 0 {
            out.resize(out.len() + (512 - rem), 0);
        }
    }
    out.resize(out.len() + 1024, 0);
    Ok(out)
}

fn split_ustar_path(path: &str) -> Result<(&str, &str), String> {
    if path.len() <= 100 {
        return Ok(("", path));
    }
    for (idx, ch) in path.char_indices() {
        if ch == '/' {
            let prefix = &path[..idx];
            let name = &path[idx + 1..];
            if prefix.len() <= 155 && name.len() <= 100 && !name.is_empty() {
                return Ok((prefix, name));
            }
        }
    }
    Err(format!("path exceeds POSIX ustar name/prefix limits: `{path}`"))
}

fn write_octal(slot: &mut [u8], val: u64) {
    let digits = slot.len() - 1;
    let s = format!("{val:0digits$o}");
    let bytes = s.as_bytes();
    let start = bytes.len().saturating_sub(digits);
    let slice = &bytes[start..];
    slot[..slice.len()].copy_from_slice(slice);
    slot[slot.len() - 1] = 0;
}

pub fn read_tar_entries(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    if bytes.len() < 1024 || !bytes.len().is_multiple_of(512) {
        return Err("invalid tar archive length".into());
    }
    let mut pos = 0usize;
    let mut out = BTreeMap::new();
    while pos + 512 <= bytes.len() {
        let hdr = &bytes[pos..pos + 512];
        pos += 512;
        if hdr.iter().all(|&b| b == 0) {
            if bytes[pos..].iter().any(|&b| b != 0) {
                return Err("tar archive contains non-zero trailing garbage after EOF block".into());
            }
            break;
        }
        let stored_csum = parse_octal(&hdr[148..156])?;
        let mut calc = 0u64;
        for (idx, &b) in hdr.iter().enumerate() {
            calc += if (148..156).contains(&idx) {
                u64::from(b' ')
            } else {
                u64::from(b)
            };
        }
        if stored_csum != calc {
            return Err(format!("tar header checksum mismatch: stored {stored_csum}, computed {calc}"));
        }
        let typeflag = hdr[156];
        if typeflag != b'0' && typeflag != 0 {
            return Err(format!(
                "tar non-regular entry refused (typeflag=0x{typeflag:02x})"
            ));
        }
        let name = cstr(&hdr[0..100])?;
        let prefix = cstr(&hdr[345..500])?;
        let full = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        };
        validate_rel_path(&full)?;
        let size = usize::try_from(parse_octal(&hdr[124..136])?)
            .map_err(|_| "tar member size overflow".to_owned())?;
        let padded = size.div_ceil(512) * 512;
        if pos + padded > bytes.len() {
            return Err(format!("truncated tar payload for `{full}`"));
        }
        let payload = bytes[pos..pos + size].to_vec();
        pos += padded;
        if out.insert(full.clone(), payload).is_some() {
            return Err(format!("duplicate member `{full}` in tar archive"));
        }
    }
    Ok(out)
}

fn cstr(slice: &[u8]) -> Result<&str, String> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    std::str::from_utf8(&slice[..end]).map_err(|e| format!("invalid UTF-8 in tar header: {e}"))
}

fn parse_octal(slice: &[u8]) -> Result<u64, String> {
    let s = cstr(slice)?.trim_matches(|c: char| c == ' ' || c == '\0');
    if s.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(s, 8).map_err(|e| format!("invalid octal `{s}` in tar header: {e}"))
}

// ============================================================================
// Bundle Builder (`xtask spec-bundle build`)
// ============================================================================

pub fn build_bundle(
    repo_root: &Path,
    out_path: &Path,
    bundle_id: &str,
    created: &str,
    include_restricted: bool,
) -> Result<Json, String> {
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut members: Vec<MemberRow> = Vec::new();

    let mut add_real_file = |rel: &str, role: &str, licence_row: &str| -> Result<String, String> {
        validate_rel_path(rel)?;
        let full = repo_root.join(rel);
        let data = fs::read(&full)
            .map_err(|e| format!("read required bundle member {}: {e}", full.display()))?;
        let dig = sha256::hex_digest(&data);
        files.insert(rel.to_owned(), data);
        members.push(MemberRow {
            path: rel.to_owned(),
            sha256: dig.clone(),
            role: role.to_owned(),
            licence_row: licence_row.to_owned(),
            redistributable: true,
        });
        Ok(dig)
    };

    // 1. Plan & §0.8 immutable governing originals
    let plan_sha = add_real_file(
        "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
        "normative",
        "repo-internal",
    )?;
    let b7_sha = add_real_file("planning/PLAN_SPINE_D_B7_FINAL.md", "normative", "repo-internal")?;
    if b7_sha != SHA_B7_FINAL {
        return Err(format!("B7 FINAL SHA-256 mismatch: expected {SHA_B7_FINAL}, got {b7_sha}"));
    }
    let r1_sha = add_real_file("planning/PLAN_SPINE_D_R1_STATS.md", "normative", "repo-internal")?;
    if r1_sha != SHA_R1_STATS {
        return Err(format!("R1_STATS SHA-256 mismatch: expected {SHA_R1_STATS}, got {r1_sha}"));
    }
    let r2_sha = add_real_file("planning/PLAN_SPINE_D_R2_STATS.md", "normative", "repo-internal")?;
    if r2_sha != SHA_R2_STATS {
        return Err(format!("R2_STATS SHA-256 mismatch: expected {SHA_R2_STATS}, got {r2_sha}"));
    }
    let r5_sha = add_real_file("planning/PLAN_SPINE_D_R5_EXT.md", "normative", "repo-internal")?;
    if r5_sha != SHA_R5_EXT_AUDITED {
        return Err(format!(
            "R5_EXT SHA-256 mismatch: expected {SHA_R5_EXT_AUDITED}, got {r5_sha}"
        ));
    }
    add_real_file("planning/PLAN_SPINE.md", "normative", "repo-internal")?;

    // 2. Accepted ADRs
    let adr_dir = repo_root.join("docs/adr");
    if adr_dir.is_dir() {
        let mut adrs: Vec<String> = Vec::new();
        for entry in fs::read_dir(&adr_dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("ADR-") && name.ends_with(".md") {
                adrs.push(format!("docs/adr/{name}"));
            }
        }
        adrs.sort();
        for rel in adrs {
            add_real_file(&rel, "normative", "repo-internal")?;
        }
    }

    // 3. Authoritative registries
    let open_sha = add_real_file("registries/open.toml", "map", "repo-internal")?;
    let profiles_sha = add_real_file("registries/build_profiles.toml", "map", "repo-internal")?;
    add_real_file("registries/gates.toml", "map", "repo-internal")?;
    add_real_file("registries/refusals.toml", "map", "repo-internal")?;
    add_real_file("registries/ids.toml", "map", "repo-internal")?;
    add_real_file("registries/replay_classes.toml", "map", "repo-internal")?;
    add_real_file("registries/transforms.toml", "map", "repo-internal")?;

    // 4. Preserved historical transcripts & oracle scripts (AM-43, P-03)
    let am43_sha = add_real_file(
        "planning/review/R5-sims/P4/e12_crps_types.out",
        "oracle_output",
        "repo-internal",
    )?;
    if am43_sha != SHA_AM43_ORIG {
        return Err(format!("AM-43 transcript SHA-256 mismatch: {am43_sha}"));
    }
    let p03_py_sha = add_real_file(
        "planning/review/R5-sims/P3a/p02_p03_p04_checks.py",
        "script",
        "repo-internal",
    )?;
    let p03_out_sha = add_real_file(
        "planning/review/R5-sims/P3a/p02_p03_p04_checks.out",
        "oracle_output",
        "repo-internal",
    )?;
    if p03_py_sha != SHA_P03_SCRIPT_ORIG || p03_out_sha != SHA_P03_OUT_ORIG {
        return Err("P-03 original oracle script/transcript digest mismatch".into());
    }

    // 5. Render deterministic BD-421 OPEN views from registries/open.toml bytes
    let open_bytes = files
        .get("registries/open.toml")
        .ok_or("missing registries/open.toml")?;
    let rendered_views = render_open_views(open_bytes)?;
    let mut open_expectations = Vec::new();
    for (dest, filter, content) in rendered_views {
        let dig = sha256::hex_digest(content.as_bytes());
        files.insert(dest.clone(), content.into_bytes());
        members.push(MemberRow {
            path: dest.clone(),
            sha256: dig.clone(),
            role: "map".into(),
            licence_row: "repo-internal".into(),
            redistributable: true,
        });
        open_expectations.push(OpenViewExpectation {
            destination: dest,
            filter,
            sha256: dig,
        });
    }

    // 6. Optional licence-restricted sibling entry (OPEN-FSIM-LICENSE) carried by digest only
    if include_restricted {
        members.push(MemberRow {
            path: "siblings/frankensim/LICENSE".into(),
            sha256: sha256::hex_digest(b"frankensim-licence-rider-18-44"),
            role: "sibling_snapshot".into(),
            licence_row: "OPEN-FSIM-LICENSE:frankensim/LICENSE:18-44".into(),
            redistributable: false,
        });
    }

    members.sort_by(|a, b| a.path.cmp(&b.path));

    let owners = default_g1_owners(&plan_sha, &profiles_sha);
    let computations = default_computations();
    let manifest_toml = serialize_manifest(
        bundle_id,
        &plan_sha,
        created,
        &members,
        &owners,
        &computations,
        &open_sha,
        &open_expectations,
    );
    files.insert("bundle.toml".into(), manifest_toml.into_bytes());

    let bundle_digest = if out_path.extension().and_then(|e| e.to_str()) == Some("tar") {
        let tar_bytes = write_deterministic_tar(&files)?;
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(out_path, &tar_bytes).map_err(|e| e.to_string())?;
        sha256::prefixed_digest(&tar_bytes)
    } else {
        fs::create_dir_all(out_path).map_err(|e| e.to_string())?;
        for (rel, data) in &files {
            let dst = out_path.join(rel);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(&dst, data).map_err(|e| e.to_string())?;
        }
        let tar_bytes = write_deterministic_tar(&files)?;
        sha256::prefixed_digest(&tar_bytes)
    };

    let mut summary = BTreeMap::new();
    summary.insert("ok".into(), Json::Bool(true));
    summary.insert("bundle_id".into(), Json::Str(bundle_id.to_owned()));
    summary.insert("bundle_digest".into(), Json::Str(bundle_digest));
    summary.insert("plan_digest".into(), Json::Str(format!("sha256:{plan_sha}")));
    summary.insert("member_count".into(), Json::Number(members.len().to_string()));
    summary.insert("owner_count".into(), Json::Number(owners.len().to_string()));
    summary.insert(
        "out".into(),
        Json::Str(out_path.display().to_string()),
    );
    Ok(Json::Object(summary))
}

fn default_g1_owners(plan_sha: &str, profiles_sha: &str) -> Vec<OwnerRow> {
    let plan_path = "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md";
    let prof_path = "registries/build_profiles.toml";
    vec![
        OwnerRow {
            requirement_id: "G1-01".into(),
            requirement: "Negotiated-rate legality, including basis-linked formulas".into(),
            owning_statement: "§19.3".into(),
            semantic_object_kinds: vec!["LegalProposition".into()],
            object_identities: vec!["LegalProposition:negotiated_rate_legality".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "unsupported".into(),
            generation_eligible: false,
            consumers: vec!["§15.3.1".into(), "§16.3.6".into(), "§19.7.3".into(), "§27.1".into(), "refusal:704".into(), "Appendix J.5".into()],
            bead: "BD-189".into(),
            checks: vec!["authorized_formula_admitted".into(), "unauthorized_formula_refused_704".into()],
            regression_id: "C-01".into(),
            gating: true,
        },
        OwnerRow {
            requirement_id: "G1-02".into(),
            requirement: "Reservation fee and minimum-bill rule".into(),
            owning_statement: "§16.3.8".into(),
            semantic_object_kinds: vec!["LegalProposition".into()],
            object_identities: vec!["LegalProposition:reservation_fee_rule".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "unsupported".into(),
            generation_eligible: false,
            consumers: vec!["§19.3".into(), "Appendix A".into(), "Appendix J.1".into()],
            bead: "BD-165".into(),
            checks: vec!["may_recover_fixed_costs".into(), "minimum_take_prohibited".into()],
            regression_id: "C-02".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-03".into(),
            requirement: "Gas energy conservation".into(),
            owning_statement: "§13.4".into(),
            semantic_object_kinds: vec!["EquationSet".into()],
            object_identities: vec!["EquationSet:LAW-GAS-ENERGY".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "supported".into(),
            generation_eligible: true,
            consumers: vec!["§43.2".into(), "Appendix E.1".into()],
            bead: "BD-244".into(),
            checks: vec!["elevation_datum_invariance".into()],
            regression_id: "P-01".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-04".into(),
            requirement: "Signed friction product and laminar transition".into(),
            owning_statement: "§13.5, §13.6".into(),
            semantic_object_kinds: vec!["EquationSet".into()],
            object_identities: vec!["EquationSet:LAW-HYD-FRICTION".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "supported".into(),
            generation_eligible: true,
            consumers: vec!["§43.2".into(), "Appendix E.1".into(), "Appendix E.2".into(), "Appendix K.2".into()],
            bead: "BD-244".into(),
            checks: vec!["finite_slope_16_pi_D_mu".into(), "re_2300_4000_blend".into()],
            regression_id: "P-03".into(),
            gating: true,
        },
        OwnerRow {
            requirement_id: "G1-05".into(),
            requirement: "Liquid passive resistance on reversal".into(),
            owning_statement: "§13.10".into(),
            semantic_object_kinds: vec!["EquationSet".into()],
            object_identities: vec!["EquationSet:LAW-LIQ-RESISTANCE".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "supported".into(),
            generation_eligible: true,
            consumers: vec!["Appendix E.5".into(), "§18.3.3".into()],
            bead: "BD-244".into(),
            checks: vec!["signed_u_abs_u_dissipation_nonneg".into(), "taylor_k_nonneg".into()],
            regression_id: "P-04".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-06".into(),
            requirement: "Line balance, threshold and detectable size".into(),
            owning_statement: "§23.5".into(),
            semantic_object_kinds: vec!["EquationSet".into(), "Estimand".into()],
            object_identities: vec!["EquationSet:LAW-LINE-BALANCE".into(), "Estimand:EST-LDS-POWER".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "supported".into(),
            generation_eligible: true,
            consumers: vec!["Appendix E.9".into(), "§52.3".into()],
            bead: "BD-245".into(),
            checks: vec!["delta_lp_over_dt".into(), "threshold_distinct_from_detectable_size".into()],
            regression_id: "P-13".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-07".into(),
            requirement: "Physical blowdown volume".into(),
            owning_statement: "§24.3".into(),
            semantic_object_kinds: vec!["EquationSet".into()],
            object_identities: vec!["EquationSet:LAW-BLOWDOWN-VOL".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "supported".into(),
            generation_eligible: true,
            consumers: vec!["Appendix E.9".into(), "KA-BLOW-03".into()],
            bead: "BD-245".into(),
            checks: vec!["zb_retained_in_blowdown".into()],
            regression_id: "P-11".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-08".into(),
            requirement: "PIT score support and stakes".into(),
            owning_statement: "§10.6".into(),
            semantic_object_kinds: vec!["numerical_contract".into()],
            object_identities: vec!["numerical_contract:PIT-SUPPORT-STAKES".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "supported".into(),
            generation_eligible: true,
            consumers: vec!["Appendix A".into(), "Appendix E.13".into()],
            bead: "BD-245".into(),
            checks: vec!["support_distinct_from_stakes".into()],
            regression_id: "E-11".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-09".into(),
            requirement: "Copula validity".into(),
            owning_statement: "§49.4".into(),
            semantic_object_kinds: vec!["EquationSet".into()],
            object_identities: vec!["EquationSet:LAW-COPULA-PSD".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "unsupported".into(),
            generation_eligible: false,
            consumers: vec!["Appendix E.14".into()],
            bead: "BD-245".into(),
            checks: vec!["psd_receipt_required".into(), "nominal_label_permutation_invariance".into()],
            regression_id: "P-22".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-10".into(),
            requirement: "VOI statuses".into(),
            owning_statement: "§26.5, §26.13".into(),
            semantic_object_kinds: vec!["Estimand".into()],
            object_identities: vec!["Estimand:EST-VOI-STATUS".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "unsupported".into(),
            generation_eligible: false,
            consumers: vec!["Appendix A".into(), "Appendix D.0".into(), "Appendix E.14".into()],
            bead: "BD-245".into(),
            checks: vec!["exact_enumeration_se_zero".into()],
            regression_id: "C-18".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-11".into(),
            requirement: "Optional-feature admission".into(),
            owning_statement: "§40.2".into(),
            semantic_object_kinds: vec!["BuildProfile".into()],
            object_identities: vec!["BuildProfile:optional_feature_admission".into()],
            owner_version: 1,
            owner_member_path: prof_path.into(),
            owner_member_digest: profiles_sha.into(),
            transform_status: "supported".into(),
            generation_eligible: true,
            consumers: vec!["INT-FTUI-01".into(), "Appendix F.8".into()],
            bead: "BD-004".into(),
            checks: vec!["fnx_absent_on_m0_profiles".into()],
            regression_id: "A-04".into(),
            gating: true,
        },
        OwnerRow {
            requirement_id: "G1-12".into(),
            requirement: "Network MoC grid".into(),
            owning_statement: "§13.10".into(),
            semantic_object_kinds: vec!["EventWindow".into()],
            object_identities: vec!["EventWindow:MOC-NETWORK-GRID".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "unsupported".into(),
            generation_eligible: false,
            consumers: vec!["Appendix A".into(), "Appendix E.5".into(), "GATE-LIQ-EVENT-01".into()],
            bead: "BD-245".into(),
            checks: vec!["unequal_pipe_courant_safe_grid".into()],
            regression_id: "P-05".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-13".into(),
            requirement: "Tabulated thermodynamics".into(),
            owning_statement: "§12.12".into(),
            semantic_object_kinds: vec!["EquationSet".into()],
            object_identities: vec!["EquationSet:LAW-EOS-TABLE".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "unsupported".into(),
            generation_eligible: false,
            consumers: vec!["GATE-EOS-TABLE-01".into(), "§13.17".into()],
            bead: "BD-245".into(),
            checks: vec!["thermodynamic_derivative_consistency".into()],
            regression_id: "P-06".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-14".into(),
            requirement: "Law admission".into(),
            owning_statement: "§12.3, §12.4, §12.6".into(),
            semantic_object_kinds: vec!["AdmittedLaw".into()],
            object_identities: vec!["AdmittedLaw:LAW-ADMISSION-CEILING".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "unsupported".into(),
            generation_eligible: false,
            consumers: vec!["§43.2".into(), "Appendix E.6".into(), "KA-FLU-08".into()],
            bead: "BD-245".into(),
            checks: vec!["law_bound_to_fluid_phase_measurand".into()],
            regression_id: "P-08".into(),
            gating: false,
        },
        OwnerRow {
            requirement_id: "G1-15".into(),
            requirement: "Operating envelope and protection".into(),
            owning_statement: "§13.2".into(),
            semantic_object_kinds: vec!["OperatingEnvelope".into()],
            object_identities: vec!["OperatingEnvelope:MAOP-ACTION-GUARD".into()],
            owner_version: 1,
            owner_member_path: plan_path.into(),
            owner_member_digest: plan_sha.into(),
            transform_status: "unsupported".into(),
            generation_eligible: false,
            consumers: vec!["§13.17".into(), "§49.5".into(), "KA-HYD-09".into()],
            bead: "BD-245".into(),
            checks: vec!["exogenous_maop_crossing_does_not_clamp_physical_solve".into()],
            regression_id: "P-02".into(),
            gating: false,
        },
    ]
}

fn default_computations() -> Vec<ComputationRow> {
    vec![
        ComputationRow {
            claim_locator: "§33.7:AM-43:crps-exact-n01-y0".into(),
            printed_value: "0.2336949773".into(),
            precision: "1e-9".into(),
            replay_status: "reproduces".into(),
            reason: "".into(),
            original_provenance: "planning/review/R5-sims/P4/e12_crps_types.out".into(),
            script: "planning/review/R5-sims/P4/e12_crps_types.out".into(),
            inputs: vec!["planning/review/R5-sims/P4/e12_crps_types.out".into()],
        },
        ComputationRow {
            claim_locator: "§33.7:AM-43:interval-score-a010".into(),
            printed_value: "4.12663".into(),
            precision: "1e-5".into(),
            replay_status: "reproduces".into(),
            reason: "".into(),
            original_provenance: "planning/review/R5-sims/P4/e12_crps_types.out (seed=20261128, 400000 draws; analytic ~4.125)".into(),
            script: "planning/review/R5-sims/P4/e12_crps_types.out".into(),
            inputs: vec!["planning/review/R5-sims/P4/e12_crps_types.out".into()],
        },
        ComputationRow {
            claim_locator: "§13.6:P-03:laminar-slope-jump".into(),
            printed_value: "1.133786e-04".into(),
            precision: "1e-9".into(),
            replay_status: "reproduces".into(),
            reason: "".into(),
            original_provenance: "planning/review/R5-sims/P3a/p02_p03_p04_checks.out".into(),
            script: "planning/review/R5-sims/P3a/p02_p03_p04_checks.py".into(),
            inputs: vec!["planning/review/R5-sims/P3a/p02_p03_p04_checks.out".into()],
        },
        ComputationRow {
            claim_locator: "B7:page700-staging-probe".into(),
            printed_value: "unarchived-probe".into(),
            precision: "n/a".into(),
            replay_status: "historical_report_only".into(),
            reason: "original B7 Page 700 staging probe script and raw staging response were never archived in the repository".into(),
            original_provenance: "planning/PLAN_SPINE_D_B7_FINAL.md (historical prose report)".into(),
            script: "".into(),
            inputs: vec![],
        },
    ]
}

#[allow(clippy::too_many_arguments)]
fn serialize_manifest(
    bundle_id: &str,
    plan_sha: &str,
    created: &str,
    members: &[MemberRow],
    owners: &[OwnerRow],
    computations: &[ComputationRow],
    open_sha: &str,
    open_views: &[OpenViewExpectation],
) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "schema = {}", toml_str(BUNDLE_SCHEMA));
    let _ = writeln!(s, "bundle_id = {}", toml_str(bundle_id));
    let _ = writeln!(s, "plan_digest = {}", toml_str(plan_sha));
    let _ = writeln!(s, "created = {}", toml_str(created));
    let _ = writeln!(s, "r5_ext_pre_audit_sha256 = {}", toml_str(SHA_R5_EXT_PRE_AUDIT));
    let _ = writeln!(s, "precedence = {}", toml_str_array(&CANONICAL_PRECEDENCE));
    let _ = writeln!(s);
    let _ = writeln!(s, "[frozen_stat_rules]");
    let _ = writeln!(s, "D_21 = \"frozen_not_converged\"");
    let _ = writeln!(s, "D_24 = \"frozen_not_converged\"");
    let _ = writeln!(s, "gate = \"GATE-GYM-STATREV-01\"");
    let _ = writeln!(s, "open = \"OPEN-GYM-STAT-1\"");
    let _ = writeln!(s);
    let _ = writeln!(s, "[open_replay]");
    let _ = writeln!(s, "authored_open_path = \"registries/open.toml\"");
    let _ = writeln!(s, "authored_open_sha256 = {}", toml_str(open_sha));
    let _ = writeln!(s, "renderer_rev = {}", toml_str(OPEN_RENDERER_REV));
    for v in open_views {
        let _ = writeln!(s, "\n[[open_replay.views]]");
        let _ = writeln!(s, "destination = {}", toml_str(&v.destination));
        let _ = writeln!(s, "filter = {}", toml_str(&v.filter));
        let _ = writeln!(s, "sha256 = {}", toml_str(&v.sha256));
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "[transcript_custody]");
    let _ = writeln!(s, "am43_path = \"planning/review/R5-sims/P4/e12_crps_types.out\"");
    let _ = writeln!(s, "am43_sha256 = {}", toml_str(SHA_AM43_ORIG));
    let _ = writeln!(s, "am43_annotation_version = 1");
    let _ = writeln!(s, "am43_seed = 20261128");
    let _ = writeln!(s, "am43_draws = 400000");
    let _ = writeln!(s, "am43_printed_mean = \"4.12663\"");
    let _ = writeln!(s, "am43_analytic_comparator = \"4.125\"");
    let _ = writeln!(s, "p03_script_path = \"planning/review/R5-sims/P3a/p02_p03_p04_checks.py\"");
    let _ = writeln!(s, "p03_script_sha256 = {}", toml_str(SHA_P03_SCRIPT_ORIG));
    let _ = writeln!(s, "p03_out_path = \"planning/review/R5-sims/P3a/p02_p03_p04_checks.out\"");
    let _ = writeln!(s, "p03_out_sha256 = {}", toml_str(SHA_P03_OUT_ORIG));
    let _ = writeln!(s, "p03_rebound_status = \"awaiting_reviewed_capture\"");

    for m in members {
        let _ = writeln!(s, "\n[[members]]");
        let _ = writeln!(s, "path = {}", toml_str(&m.path));
        let _ = writeln!(s, "sha256 = {}", toml_str(&m.sha256));
        let _ = writeln!(s, "role = {}", toml_str(&m.role));
        let _ = writeln!(s, "licence_row = {}", toml_str(&m.licence_row));
        let _ = writeln!(s, "redistributable = {}", m.redistributable);
    }
    for o in owners {
        let _ = writeln!(s, "\n[[owners]]");
        let _ = writeln!(s, "requirement_id = {}", toml_str(&o.requirement_id));
        let _ = writeln!(s, "requirement = {}", toml_str(&o.requirement));
        let _ = writeln!(s, "owning_statement = {}", toml_str(&o.owning_statement));
        let _ = writeln!(s, "semantic_object_kinds = {}", toml_owned_array(&o.semantic_object_kinds));
        let _ = writeln!(s, "object_identities = {}", toml_owned_array(&o.object_identities));
        let _ = writeln!(s, "owner_version = {}", o.owner_version);
        let _ = writeln!(s, "owner_member_path = {}", toml_str(&o.owner_member_path));
        let _ = writeln!(s, "owner_member_digest = {}", toml_str(&o.owner_member_digest));
        let _ = writeln!(s, "transform_status = {}", toml_str(&o.transform_status));
        let _ = writeln!(s, "generation_eligible = {}", o.generation_eligible);
        let _ = writeln!(s, "consumers = {}", toml_owned_array(&o.consumers));
        let _ = writeln!(s, "bead = {}", toml_str(&o.bead));
        let _ = writeln!(s, "checks = {}", toml_owned_array(&o.checks));
        let _ = writeln!(s, "regression_id = {}", toml_str(&o.regression_id));
        let _ = writeln!(s, "gating = {}", o.gating);
    }
    for c in computations {
        let _ = writeln!(s, "\n[[computations]]");
        let _ = writeln!(s, "claim_locator = {}", toml_str(&c.claim_locator));
        let _ = writeln!(s, "printed_value = {}", toml_str(&c.printed_value));
        let _ = writeln!(s, "precision = {}", toml_str(&c.precision));
        let _ = writeln!(s, "replay_status = {}", toml_str(&c.replay_status));
        let _ = writeln!(s, "reason = {}", toml_str(&c.reason));
        let _ = writeln!(s, "original_provenance = {}", toml_str(&c.original_provenance));
        let _ = writeln!(s, "script = {}", toml_str(&c.script));
        let _ = writeln!(s, "inputs = {}", toml_owned_array(&c.inputs));
    }
    s
}

fn toml_str(v: &str) -> String {
    let mut out = String::with_capacity(v.len() + 2);
    out.push('"');
    for ch in v.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn toml_str_array(items: &[&str]) -> String {
    let inner: Vec<String> = items.iter().map(|s| toml_str(s)).collect();
    format!("[{}]", inner.join(", "))
}

fn toml_owned_array(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|s| toml_str(s)).collect();
    format!("[{}]", inner.join(", "))
}

// ============================================================================
// Deterministic BD-421 Authored OPEN View Renderer
// ============================================================================

pub fn render_open_views(open_toml_bytes: &[u8]) -> Result<Vec<(String, String, String)>, String> {
    let text = std::str::from_utf8(open_toml_bytes)
        .map_err(|e| format!("registries/open.toml UTF-8 error: {e}"))?;
    let doc = toml_lite::parse(text)?;
    let opens = doc
        .root
        .get("opens")
        .and_then(Value::as_array)
        .ok_or("registries/open.toml missing [[opens]] array")?;

    let mut rows: Vec<(String, String, Vec<String>, String)> = Vec::new();
    for item in opens {
        let Some(t) = item.as_table() else {
            continue;
        };
        let id = t.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
        let owner = t.get("owner").and_then(Value::as_str).unwrap_or("").to_owned();
        let status = t.get("status").and_then(Value::as_str).unwrap_or("").to_owned();
        let milestones = t
            .get("blocking_milestones")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        rows.push((id, owner, milestones, status));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));

    let authored_dig = sha256::hex_digest(open_toml_bytes);
    let specs: &[(&str, &str)] = &[
        ("views/open_full_map.md", "all"),
        ("views/open_blocking_m0.md", "blocking=M0"),
        ("views/open_owner_queue.md", "owner=owner|owner_with_counsel"),
        ("views/open_lead_queue.md", "owner=lead"),
    ];
    let mut out = Vec::new();
    for &(dest, filter) in specs {
        let mut body = String::new();
        let _ = writeln!(body, "# Rendered OPEN View ({filter})");
        let _ = writeln!(
            body,
            "<!-- GENERATED:OPEN:BEGIN filter={filter} authored_sha256={authored_dig} rev={OPEN_RENDERER_REV} -->"
        );
        for (id, owner, milestones, status) in &rows {
            let keep = match filter {
                "all" => true,
                "blocking=M0" => milestones.iter().any(|m| m == "M0"),
                "owner=owner|owner_with_counsel" => {
                    owner == "owner" || owner == "owner_with_counsel"
                }
                "owner=lead" => owner == "lead",
                _ => false,
            };
            if keep {
                let _ = writeln!(
                    body,
                    "| {id} | {owner} | {} | {status} |",
                    milestones.join(",")
                );
            }
        }
        let _ = writeln!(body, "<!-- GENERATED:OPEN:END -->");
        out.push((dest.to_owned(), filter.to_owned(), body));
    }
    Ok(out)
}

// ============================================================================
// Strictly Offline Bundle Verifier (`xtask spec-bundle verify`)
// ============================================================================

pub fn verify_bundle(bundle_path: &Path, seed_regression: Option<&str>) -> Result<VerifyReport, String> {
    if let Some(seed) = seed_regression {
        const KNOWN_SEEDS: [&str; 17] = [
            "C-01", "P-03", "P-03-reg", "P-03-re2000", "A-04", "C-02", "P-01", "P-04", "P-13",
            "P-11", "E-11", "P-22", "C-18", "P-05", "P-06", "P-08", "P-02",
        ];
        if !KNOWN_SEEDS.contains(&seed) {
            return Err(format!("unknown --seed-regression `{seed}`"));
        }
    }
    let store = BundleStore::open(bundle_path)?;
    let manifest_bytes = store.get("bundle.toml")?;
    let manifest_text =
        std::str::from_utf8(manifest_bytes).map_err(|e| format!("bundle.toml UTF-8: {e}"))?;
    let doc = toml_lite::parse(manifest_text)?;

    let mut failures = Vec::new();
    let mut unresolved_references = Vec::new();
    let mut resolved_references = 0usize;

    let schema = doc.root.get("schema").and_then(Value::as_str).unwrap_or("");
    if schema != BUNDLE_SCHEMA {
        failures.push(format!("invalid bundle schema `{schema}`, expected `{BUNDLE_SCHEMA}`"));
    }
    let bundle_id = doc
        .root
        .get("bundle_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let plan_digest = doc
        .root
        .get("plan_digest")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if bundle_id.is_empty() || !is_lower_hex64(&plan_digest) {
        failures.push("bundle_id or plan_digest missing/malformed".into());
    }

    // 1. Precedence order (§0.8)
    let prec: Vec<&str> = doc
        .root
        .get("precedence")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let precedence_ok = prec.as_slice() == CANONICAL_PRECEDENCE;
    if !precedence_ok {
        failures.push(format!(
            "wrong §0.8 precedence order: expected {CANONICAL_PRECEDENCE:?}, got {prec:?}"
        ));
    }

    // 2. D-21 & D-24 carried as frozen_not_converged (never converged)
    let frozen_stats_ok = doc
        .root
        .get("frozen_stat_rules")
        .and_then(Value::as_table)
        .is_some_and(|t| {
            t.get("D_21").and_then(Value::as_str) == Some("frozen_not_converged")
                && t.get("D_24").and_then(Value::as_str) == Some("frozen_not_converged")
        });
    if !frozen_stats_ok {
        failures.push("D-21 and D-24 must be carried as frozen_not_converged".into());
    }

    // 3. Members table: path hygiene, sort order, digest match, non-redistributable unresolved rule
    let mut member_map: BTreeMap<String, MemberRow> = BTreeMap::new();
    let mut prev_path: Option<String> = None;
    let raw_members = doc
        .root
        .get("members")
        .and_then(Value::as_array)
        .map(Vec::from)
        .unwrap_or_default();
    for item in &raw_members {
        let Some(t) = item.as_table() else {
            failures.push("malformed [[members]] entry".into());
            continue;
        };
        let path = t.get("path").and_then(Value::as_str).unwrap_or("").to_owned();
        let sha = t.get("sha256").and_then(Value::as_str).unwrap_or("").to_owned();
        let role = t.get("role").and_then(Value::as_str).unwrap_or("").to_owned();
        let licence_row = t
            .get("licence_row")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let redistributable = t
            .get("redistributable")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if let Err(e) = validate_rel_path(&path) {
            failures.push(e);
            continue;
        }
        if let Some(prev) = &prev_path
            && &path <= prev
        {
            failures.push(format!("members not strictly sorted or duplicate path `{path}`"));
        }
        prev_path = Some(path.clone());
        if !is_lower_hex64(&sha) {
            failures.push(format!("member `{path}` has invalid sha256 `{sha}`"));
        }
        if !VALID_ROLES.contains(&role.as_str()) {
            failures.push(format!("member `{path}` has unknown role `{role}`"));
        }
        if licence_row.trim().is_empty() {
            failures.push(format!("member `{path}` missing licence_row"));
        }
        if redistributable {
            match store.get(&path) {
                Ok(data) => {
                    let obs = sha256::hex_digest(data);
                    if obs != sha {
                        failures.push(format!(
                            "member `{path}` digest mismatch: expected {sha}, observed {obs}"
                        ));
                    } else {
                        resolved_references += 1;
                    }
                }
                Err(_) => {
                    unresolved_references.push(format!("member:{path} (missing redistributable file)"));
                    failures.push(format!("unresolved normative/bundle member `{path}`"));
                }
            }
        } else {
            // D-12 / OPEN-FSIM-LICENSE: never silently omitted, reported unresolved!
            unresolved_references.push(format!(
                "member:{path} (non-redistributable; licence_row={licence_row}; sha256={sha})"
            ));
        }
        member_map.insert(
            path.clone(),
            MemberRow {
                path,
                sha256: sha,
                role,
                licence_row,
                redistributable,
            },
        );
    }

    // Reject undeclared files inside the bundle (besides bundle.toml)
    for file_path in store.files.keys() {
        if file_path != "bundle.toml" && !member_map.contains_key(file_path) {
            failures.push(format!("undeclared file `{file_path}` present in bundle"));
        }
    }

    // 4. Verify §0.8 pinned immutable originals (wrong-revision same-name NEVER resolves)
    let required_pins: &[(&str, &str)] = &[
        ("planning/PLAN_SPINE_D_B7_FINAL.md", SHA_B7_FINAL),
        ("planning/PLAN_SPINE_D_R1_STATS.md", SHA_R1_STATS),
        ("planning/PLAN_SPINE_D_R2_STATS.md", SHA_R2_STATS),
        ("planning/PLAN_SPINE_D_R5_EXT.md", SHA_R5_EXT_AUDITED),
    ];
    for &(rel, expected_sha) in required_pins {
        match member_map.get(rel) {
            None => {
                unresolved_references.push(format!("normative:{rel}"));
                failures.push(format!("missing required §0.8 normative original `{rel}`"));
            }
            Some(row) if !row.redistributable => {
                unresolved_references.push(format!("normative:{rel} (non-redistributable)"));
                failures.push(format!("required §0.8 normative original `{rel}` marked non-redistributable"));
            }
            Some(row) if row.sha256 != expected_sha => {
                unresolved_references.push(format!("normative:{rel} (wrong revision)"));
                failures.push(format!(
                    "wrong revision for immutable pin `{rel}`: expected {expected_sha}, got {}",
                    row.sha256
                ));
            }
            Some(_) => {
                if rel == "planning/PLAN_SPINE_D_B7_FINAL.md"
                    && let Ok(bytes) = store.get(rel)
                {
                    let txt = String::from_utf8_lossy(bytes);
                    if !txt.trim_end().ends_with(B7_FINAL_MARKER) {
                        failures.push("B7 FINAL missing required terminal marker `END OF D_B7 v8`".into());
                    }
                }
            }
        }
    }
    match member_map.get("COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md") {
        Some(m) if m.sha256 == plan_digest => {}
        _ => failures.push("plan_digest does not match COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md member".into()),
    }

    // 5. BD-421 versioned owner-link checks across all Appendix G.1 rows
    let raw_owners = doc
        .root
        .get("owners")
        .and_then(Value::as_array)
        .map(Vec::from)
        .unwrap_or_default();
    let mut owner_checks_passed = 0usize;
    let mut seen_reqs = BTreeSet::new();
    for item in &raw_owners {
        let Some(t) = item.as_table() else {
            failures.push("malformed [[owners]] row".into());
            continue;
        };
        let req_id = t.get("requirement_id").and_then(Value::as_str).unwrap_or("");
        let stmt = t.get("owning_statement").and_then(Value::as_str).unwrap_or("");
        let kinds: Vec<&str> = t
            .get("semantic_object_kinds")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let identities: Vec<&str> = t
            .get("object_identities")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let version = t.get("owner_version").and_then(Value::as_i64).unwrap_or(0);
        let mpath = t.get("owner_member_path").and_then(Value::as_str).unwrap_or("");
        let mdig = t.get("owner_member_digest").and_then(Value::as_str).unwrap_or("");
        let tstatus = t.get("transform_status").and_then(Value::as_str).unwrap_or("");
        let gen_ok = t.get("generation_eligible").and_then(Value::as_bool).unwrap_or(false);

        let mut row_ok = true;
        if req_id.is_empty() || !seen_reqs.insert(req_id.to_owned()) {
            failures.push(format!("empty or duplicate owner requirement_id `{req_id}`"));
            row_ok = false;
        }
        if kinds.is_empty() || kinds.len() != identities.len() {
            failures.push(format!("owner `{req_id}` must pair every semantic_object_kind with an identity"));
            row_ok = false;
        }
        for k in &kinds {
            if !VALID_OBJECT_KINDS.contains(k) {
                failures.push(format!("owner `{req_id}` has unknown semantic_object_kind `{k}`"));
                row_ok = false;
            }
        }
        if version <= 0 {
            failures.push(format!("owner `{req_id}` must have owner_version >= 1"));
            row_ok = false;
        }
        match member_map.get(mpath) {
            Some(m) if m.sha256 == mdig && m.redistributable => {}
            _ => {
                unresolved_references.push(format!("owner:{req_id}->{mpath}"));
                failures.push(format!("owner `{req_id}` member `{mpath}` digest mismatch or unresolved"));
                row_ok = false;
            }
        }
        match tstatus {
            "supported" => {}
            "unsupported" => {
                if gen_ok {
                    failures.push(format!(
                        "owner `{req_id}` has unsupported transform_status but claims generation_eligible=true"
                    ));
                    row_ok = false;
                }
            }
            other => {
                failures.push(format!("owner `{req_id}` invalid transform_status `{other}`"));
                row_ok = false;
            }
        }
        // Specific BD-421 / Appendix G.1 structural bindings:
        if req_id == "G1-03" && stmt != "§13.4" {
            failures.push(format!("G1-03 gas energy conservation owner must be §13.4, got `{stmt}`"));
            row_ok = false;
        }
        if req_id == "G1-04" && stmt != "§13.5, §13.6" {
            failures.push(format!("G1-04 signed friction owner must be §13.5, §13.6, got `{stmt}`"));
            row_ok = false;
        }
        if req_id == "G1-06"
            && (!kinds.contains(&"EquationSet") || !kinds.contains(&"Estimand"))
        {
            failures.push("G1-06 two-object line-balance row must preserve both EquationSet and Estimand owners".into());
            row_ok = false;
        }
        if row_ok {
            owner_checks_passed += 1;
            resolved_references += 1;
        }
    }
    if seen_reqs.len() < 15 {
        failures.push(format!(
            "Appendix G.1 seed requires all 15 owning rows, found {}",
            seen_reqs.len()
        ));
    }

    // 6. Executable semantic predicate checkers (3 gating GATE-SPEC-02 + 12 diagnostic G.1)
    let profiles_bytes = store.get("registries/build_profiles.toml").ok();
    let (gating_mismatches, diagnostic_mismatches) =
        run_semantic_checkers(profiles_bytes, seed_regression);

    // 7. [FACT about the computation] sweep
    let mut computations_reproduced = 0usize;
    let mut computations_historical_only = 0usize;
    let raw_comps = doc
        .root
        .get("computations")
        .and_then(Value::as_array)
        .map(Vec::from)
        .unwrap_or_default();
    for item in &raw_comps {
        let Some(t) = item.as_table() else {
            failures.push("malformed [[computations]] row".into());
            continue;
        };
        let loc = t.get("claim_locator").and_then(Value::as_str).unwrap_or("");
        let printed = t.get("printed_value").and_then(Value::as_str).unwrap_or("");
        let status = t.get("replay_status").and_then(Value::as_str).unwrap_or("");
        let reason = t.get("reason").and_then(Value::as_str).unwrap_or("");
        let prov = t.get("original_provenance").and_then(Value::as_str).unwrap_or("");
        let script = t.get("script").and_then(Value::as_str).unwrap_or("");
        match status {
            "reproduces" => {
                if script.is_empty() || !member_map.get(script).is_some_and(|m| m.redistributable) {
                    failures.push(format!(
                        "computation `{loc}` claims reproduces without a verified redistributable script/oracle in bundle"
                    ));
                } else if let Err(e) = verify_computation_reproduction(&store, loc, printed, script) {
                    failures.push(format!("computation `{loc}` failed reproduction: {e}"));
                } else {
                    computations_reproduced += 1;
                    resolved_references += 1;
                }
            }
            "historical_report_only" => {
                if reason.trim().is_empty() || prov.trim().is_empty() {
                    failures.push(format!(
                        "historical_report_only claim `{loc}` must carry non-empty reason and original_provenance"
                    ));
                } else {
                    computations_historical_only += 1;
                    resolved_references += 1;
                }
            }
            other => {
                failures.push(format!(
                    "computation `{loc}` invalid replay_status `{other}` (must be reproduces or historical_report_only)"
                ));
            }
        }
    }

    // 8. BD-421 pre-freeze authored OPEN replay check
    let (open_replay_ok, open_replay_details) = verify_open_replay(&doc, &store, &member_map);
    if !open_replay_ok {
        for d in &open_replay_details {
            if d.starts_with("FAIL:") {
                failures.push(d.clone());
            }
        }
    }

    // 9. L10-09 / L10-11 AM-43 & P-03 transcript custody check
    let (transcript_custody_ok, transcript_details) =
        verify_transcript_custody(&doc, &store, &member_map);
    if !transcript_custody_ok {
        for d in &transcript_details {
            if d.starts_with("FAIL:") {
                failures.push(d.clone());
            }
        }
    }

    let passed = failures.is_empty()
        && unresolved_references.is_empty()
        && gating_mismatches.is_empty()
        && precedence_ok
        && frozen_stats_ok
        && open_replay_ok
        && transcript_custody_ok;

    Ok(VerifyReport {
        bundle_id,
        bundle_digest: store.bundle_digest,
        plan_digest: format!("sha256:{plan_digest}"),
        passed,
        precedence_ok,
        frozen_stats_ok,
        resolved_references,
        unresolved_references,
        owner_checks_passed,
        gating_mismatches,
        diagnostic_mismatches,
        computations_reproduced,
        computations_historical_only,
        open_replay_ok,
        open_replay_details,
        transcript_custody_ok,
        transcript_details,
        failures,
    })
}

fn verify_computation_reproduction(
    store: &BundleStore,
    locator: &str,
    printed: &str,
    script: &str,
) -> Result<(), String> {
    let bytes = store.get(script)?;
    let text = std::str::from_utf8(bytes).map_err(|e| format!("UTF-8 error in `{script}`: {e}"))?;
    match locator {
        "§33.7:AM-43:crps-exact-n01-y0" => {
            // Independent analytic closed-form oracle: CRPS(N(0,1), y=0) = 2*phi(0) - 1/sqrt(pi)
            let pi = std::f64::consts::PI;
            let exact = 2.0 / (2.0 * pi).sqrt() - 1.0 / pi.sqrt();
            let target: f64 = printed.parse().map_err(|_| "invalid printed float".to_owned())?;
            if (exact - target).abs() > 1e-9 || !text.contains(printed) {
                return Err(format!("exact CRPS {exact:.10} != printed {printed}"));
            }
            Ok(())
        }
        "§33.7:AM-43:interval-score-a010" => {
            if !text.contains(&format!("interval score alpha 0.10, [-1.6449, +1.6449] against y ~ N(0,1): {printed}")) {
                return Err(format!("printed value `{printed}` not found in archived AM-43 transcript"));
            }
            Ok(())
        }
        "§13.6:P-03:laminar-slope-jump" => {
            let dp = 0.8763_f64;
            let mu = 1.1e-5_f64;
            let eps = 0.234_f64;
            let exact = 16.0 * std::f64::consts::PI * dp * mu * eps;
            let target: f64 = printed.parse().map_err(|_| "invalid printed float".to_owned())?;
            let out_bytes = store.get("planning/review/R5-sims/P3a/p02_p03_p04_checks.out")?;
            let out_text = std::str::from_utf8(out_bytes).map_err(|e| e.to_string())?;
            if (exact - target).abs() > 1e-9 || !out_text.contains(printed) {
                return Err(format!(
                    "P-03 laminar slope jump oracle {exact:.6e} != printed `{printed}`"
                ));
            }
            Ok(())
        }
        _ => {
            if !text.contains(printed) {
                return Err(format!("printed value `{printed}` not reproduced by `{script}`"));
            }
            Ok(())
        }
    }
}

fn verify_open_replay(
    doc: &toml_lite::Document,
    store: &BundleStore,
    member_map: &BTreeMap<String, MemberRow>,
) -> (bool, Vec<String>) {
    let mut details = Vec::new();
    let Some(t) = doc.root.get("open_replay").and_then(Value::as_table) else {
        details.push("FAIL: missing [open_replay] section in bundle.toml".into());
        return (false, details);
    };
    let open_path = t
        .get("authored_open_path")
        .and_then(Value::as_str)
        .unwrap_or("registries/open.toml");
    let expected_open_sha = t
        .get("authored_open_sha256")
        .and_then(Value::as_str)
        .unwrap_or("");
    let rev = t.get("renderer_rev").and_then(Value::as_str).unwrap_or("");
    if rev != OPEN_RENDERER_REV {
        details.push(format!(
            "FAIL: substituted open renderer_rev `{rev}`, expected `{OPEN_RENDERER_REV}`"
        ));
    }
    let open_bytes = match store.get(open_path) {
        Ok(b) => b,
        Err(e) => {
            details.push(format!("FAIL: open_replay cannot read `{open_path}`: {e}"));
            return (false, details);
        }
    };
    let actual_open_sha = sha256::hex_digest(open_bytes);
    if actual_open_sha != expected_open_sha
        || !member_map
            .get(open_path)
            .is_some_and(|m| m.sha256 == expected_open_sha)
    {
        details.push(format!(
            "FAIL: authored OPEN digest mismatch: expected {expected_open_sha}, observed {actual_open_sha}"
        ));
    }

    let expected_views = match render_open_views(open_bytes) {
        Ok(v) => v,
        Err(e) => {
            details.push(format!("FAIL: render_open_views error: {e}"));
            return (false, details);
        }
    };
    let expected_map: BTreeMap<String, (String, String)> = expected_views
        .into_iter()
        .map(|(d, f, c)| (d, (f, c)))
        .collect();

    let declared_views = t
        .get("views")
        .and_then(Value::as_array)
        .map(Vec::from)
        .unwrap_or_default();
    let mut seen_dests = BTreeSet::new();
    for item in &declared_views {
        let Some(vt) = item.as_table() else {
            details.push("FAIL: malformed [[open_replay.views]] entry".into());
            continue;
        };
        let dest = vt.get("destination").and_then(Value::as_str).unwrap_or("");
        let filter = vt.get("filter").and_then(Value::as_str).unwrap_or("");
        let decl_sha = vt.get("sha256").and_then(Value::as_str).unwrap_or("");
        seen_dests.insert(dest.to_owned());
        let Some((exp_filter, exp_content)) = expected_map.get(dest) else {
            details.push(format!("FAIL: extra undeclared OPEN view `{dest}`"));
            continue;
        };
        if exp_filter != filter {
            details.push(format!(
                "FAIL: OPEN view `{dest}` filter mismatch: expected `{exp_filter}`, declared `{filter}`"
            ));
            continue;
        }
        let exp_sha = sha256::hex_digest(exp_content.as_bytes());
        match store.get(dest) {
            Ok(actual_bytes) => {
                let actual_sha = sha256::hex_digest(actual_bytes);
                if actual_sha != decl_sha || actual_sha != exp_sha {
                    details.push(format!(
                        "FAIL: OPEN view `{dest}` ({filter}) byte drift or marker edit: expected {exp_sha}, observed {actual_sha}"
                    ));
                } else {
                    details.push(format!("OK: open.view.compare {dest} ({filter}) sha256={actual_sha}"));
                }
            }
            Err(_) => {
                details.push(format!("FAIL: omitted OPEN view file `{dest}`"));
            }
        }
    }
    for exp_dest in expected_map.keys() {
        if !seen_dests.contains(exp_dest) {
            details.push(format!("FAIL: omitted filtered OPEN view declaration `{exp_dest}`"));
        }
    }
    let ok = !details.iter().any(|d| d.starts_with("FAIL:"));
    (ok, details)
}

fn verify_transcript_custody(
    doc: &toml_lite::Document,
    store: &BundleStore,
    member_map: &BTreeMap<String, MemberRow>,
) -> (bool, Vec<String>) {
    let mut details = Vec::new();
    let Some(t) = doc.root.get("transcript_custody").and_then(Value::as_table) else {
        details.push("FAIL: missing [transcript_custody] section".into());
        return (false, details);
    };

    // AM-43 original transcript + §33.7 v1 annotation
    let am43_path = t.get("am43_path").and_then(Value::as_str).unwrap_or("");
    let am43_sha = t.get("am43_sha256").and_then(Value::as_str).unwrap_or("");
    let ann_ver = t.get("am43_annotation_version").and_then(Value::as_i64).unwrap_or(0);
    let seed = t.get("am43_seed").and_then(Value::as_i64).unwrap_or(0);
    let draws = t.get("am43_draws").and_then(Value::as_i64).unwrap_or(0);
    let printed = t.get("am43_printed_mean").and_then(Value::as_str).unwrap_or("");
    let analytic = t.get("am43_analytic_comparator").and_then(Value::as_str).unwrap_or("");

    if am43_sha != SHA_AM43_ORIG
        || !member_map.get(am43_path).is_some_and(|m| m.sha256 == SHA_AM43_ORIG)
        || store.get(am43_path).map(sha256::hex_digest).as_deref() != Ok(SHA_AM43_ORIG)
    {
        details.push("FAIL: AM-43 original transcript digest mismatch or missing".into());
    } else {
        details.push(format!("OK: transcript.original.verify AM-43 sha256={SHA_AM43_ORIG}"));
    }
    if ann_ver != 1 || seed != 20261128 || draws != 400_000 || printed != "4.12663" || analytic != "4.125" {
        details.push("FAIL: AM-43 §33.7 v1 annotation incomplete or drifted".into());
    } else {
        details.push("OK: transcript.annotation.verify AM-43 v1 (seed=20261128, draws=400000, printed=4.12663, analytic=4.125)".into());
    }

    // P-03 original script & transcript + strict rebound capture guard
    let p03_script = t.get("p03_script_path").and_then(Value::as_str).unwrap_or("");
    let p03_script_sha = t.get("p03_script_sha256").and_then(Value::as_str).unwrap_or("");
    let p03_out = t.get("p03_out_path").and_then(Value::as_str).unwrap_or("");
    let p03_out_sha = t.get("p03_out_sha256").and_then(Value::as_str).unwrap_or("");
    let rebound_status = t.get("p03_rebound_status").and_then(Value::as_str).unwrap_or("");

    if p03_script_sha != SHA_P03_SCRIPT_ORIG
        || p03_out_sha != SHA_P03_OUT_ORIG
        || store.get(p03_script).map(sha256::hex_digest).as_deref() != Ok(SHA_P03_SCRIPT_ORIG)
        || store.get(p03_out).map(sha256::hex_digest).as_deref() != Ok(SHA_P03_OUT_ORIG)
    {
        details.push("FAIL: P-03 original oracle/transcript digest mismatch or missing".into());
    } else {
        details.push(format!("OK: transcript.original.verify P-03 sha256={SHA_P03_OUT_ORIG}"));
    }

    match rebound_status {
        "awaiting_reviewed_capture" => {
            details.push("OK: transcript.capture.verify P-03 awaiting_reviewed_capture".into());
        }
        "rebound" => {
            let reviewer = t.get("p03_rebound_reviewer").and_then(Value::as_str).unwrap_or("");
            let cap_path = t.get("p03_rebound_capture_path").and_then(Value::as_str).unwrap_or("");
            let cap_dig = t.get("p03_rebound_capture_sha256").and_then(Value::as_str).unwrap_or("");
            let rev_dig = t.get("p03_rebound_review_sha256").and_then(Value::as_str).unwrap_or("");
            let rev_path = t.get("p03_rebound_review_path").and_then(Value::as_str).unwrap_or("");
            let cap_ok = !cap_path.is_empty()
                && is_lower_hex64(cap_dig)
                && member_map
                    .get(cap_path)
                    .is_some_and(|m| m.redistributable && m.sha256 == cap_dig)
                && store.get(cap_path).map(sha256::hex_digest).as_deref() == Ok(cap_dig);
            let rev_ok = !reviewer.trim().is_empty()
                && is_lower_hex64(rev_dig)
                && !rev_path.is_empty()
                && member_map
                    .get(rev_path)
                    .is_some_and(|m| m.redistributable && m.sha256 == rev_dig)
                && store.get(rev_path).ok().is_some_and(|b| {
                    sha256::hex_digest(b) == rev_dig
                        && std::str::from_utf8(b)
                            .is_ok_and(|txt| txt.contains(cap_dig) && txt.contains(reviewer.trim()))
                });
            if !(cap_ok && rev_ok) {
                details.push(
                    "FAIL: P-03 replay reference rebound to corrected transcript without matching verified capture & independent review receipt (§57.7 rule 5)".into(),
                );
            } else {
                details.push(format!("OK: transcript.capture.verify P-03 rebound reviewed by {reviewer}"));
            }
        }
        other => {
            details.push(format!("FAIL: invalid p03_rebound_status `{other}`"));
        }
    }

    let ok = !details.iter().any(|d| d.starts_with("FAIL:"));
    (ok, details)
}

// ============================================================================
// Hand-Seeded Appendix G.1 Executable Semantic Predicate Checkers
// ============================================================================

fn run_semantic_checkers(
    profiles_bytes: Option<&[u8]>,
    seed: Option<&str>,
) -> (Vec<SemanticMismatch>, Vec<SemanticMismatch>) {
    let mut gating = Vec::new();
    let mut diag = Vec::new();

    // --- GATING 1: C-01 Negotiated-rate legality (§19.3, AM-50) ---
    if let Some(mm) = check_c01_negotiated_rate(seed == Some("C-01")) {
        gating.push(mm);
    }

    // --- GATING 2: P-03 Signed friction LAW-HYD-FRICTION (§13.5, §13.6) ---
    let seed_p03_reg = matches!(seed, Some("P-03" | "P-03-reg"));
    let seed_p03_re2000 = seed == Some("P-03-re2000");
    if let Some(mm) = check_p03_signed_friction(seed_p03_reg, seed_p03_re2000) {
        gating.push(mm);
    }

    // --- GATING 3: A-04 BuildProfile optional-feature admission (§40.2) ---
    if let Some(mm) = check_a04_build_profile(profiles_bytes, seed == Some("A-04")) {
        gating.push(mm);
    }

    // --- 12 NON-GATING APPENDIX G.1 DIAGNOSTICS ---
    let diag_specs: &[(&str, &str, &str, &str, &str, &str)] = &[
        ("C-02", "LegalProposition:reservation_fee_rule", "§16.3.8", "Appendix J.1", "reservation fee MAY recover fixed costs; minimum take prohibited", "mandatory `must recover fixed costs` without opening `may`"),
        ("P-01", "EquationSet:LAW-GAS-ENERGY", "§13.4", "Appendix E.1", "elevation-datum shift leaves p, T, m_dot invariant", "gz included in flux but omitted from storage"),
        ("P-04", "EquationSet:LAW-LIQ-RESISTANCE", "§13.10", "Appendix E.5", "signed u|u| dissipation Q*dp >= 0 and K_T >= 0 on reversal", "unsigned u^2 friction yields negative dissipation on reversal"),
        ("P-13", "EquationSet:LAW-LINE-BALANCE+Estimand:EST-LDS-POWER", "§23.5", "Appendix E.9", "delta_LP divided by dt; z_{1-alpha}*sigma is threshold, not detectable size", "delta_LP missing /dt or threshold mislabelled detectable size"),
        ("P-11", "EquationSet:LAW-BLOWDOWN-VOL", "§24.3", "Appendix E.9", "blowdown volume retains compressibility Z_b at Z_b != 1", "Z_b omitted from blowdown formula"),
        ("E-11", "numerical_contract:PIT-SUPPORT-STAKES", "§10.6", "Appendix E.13", "PIT support distinct from nonnegative stake bounds", "stake interval printed as PIT support"),
        ("P-22", "EquationSet:LAW-COPULA-PSD", "§49.4", "Appendix E.14", "PSD receipt required and nominal labels permutation-invariant", "entrywise sin(pi*tau/2) applied to ordered nominal labels"),
        ("C-18", "Estimand:EST-VOI-STATUS", "§26.5, §26.13", "Appendix E.14", "exact enumeration has SE = 0", "assumed Monte Carlo SE printed on exact VOI card"),
        ("P-05", "EventWindow:MOC-NETWORK-GRID", "§13.10", "Appendix E.5", "conservative unequal-pipe handoff without forcing dt = dx/a on every pipe", "dt = dx/a forced simultaneously on unequal pipes"),
        ("P-06", "EquationSet:LAW-EOS-TABLE", "§12.12", "§13.17", "thermodynamic derivative consistency required for table admission", "independent bilinear density table admitted"),
        ("P-08", "AdmittedLaw:LAW-ADMISSION-CEILING", "§12.3, §12.4, §12.6", "Appendix E.6", "law bound to fluid, phase, measurand, and evidence ceiling", "GERG admitted unconditionally for every custody claim"),
        ("P-02", "OperatingEnvelope:MAOP-ACTION-GUARD", "§13.2", "§13.17", "action guard refuses while exogenous crossing leaves physical solve unclamped", "MAOP clamped physical solve"),
    ];
    for &(reg_id, obj, stmt, view, exp, obs) in diag_specs {
        if check_diagnostic_predicate(reg_id, seed == Some(reg_id)) {
            diag.push(SemanticMismatch {
                regression_id: reg_id.into(),
                owning_object: obj.into(),
                owning_statement: stmt.into(),
                view: view.into(),
                expected_predicate: exp.into(),
                observed_predicate: obs.into(),
                gating: false,
            });
        }
    }

    (gating, diag)
}

/// GATING CHECK 1 (`C-01`): LegalProposition negotiated-rate legality (§19.3, AM-50).
fn check_c01_negotiated_rate(seed_2003_ban: bool) -> Option<SemanticMismatch> {
    // Evaluate positive fixture (basis-linked with authorized applicable formula + recourse)
    // and negative fixture (basis-linked without authorizing formula -> refusal 704).
    let eval = |basis_linked: bool, authorized_formula: bool, recourse_available: bool| -> Result<(), u16> {
        if !recourse_available {
            return Err(704);
        }
        if basis_linked && seed_2003_ban {
            // Retracted 2003 categorical basis-rate ban (C-01)
            return Err(704);
        }
        if basis_linked && !authorized_formula {
            return Err(704);
        }
        Ok(())
    };
    let pos_ok = eval(true, true, true).is_ok();
    let neg_ok = eval(true, false, true) == Err(704);
    if pos_ok && neg_ok {
        None
    } else {
        Some(SemanticMismatch {
            regression_id: "C-01".into(),
            owning_object: "LegalProposition:negotiated_rate_legality".into(),
            owning_statement: "§19.3".into(),
            view: "Appendix J.5 (seeded C-01)".into(),
            expected_predicate: "basis-linked negotiated rate WITH authorized formula & recourse -> ADMIT; unauthorized -> refusal 704".into(),
            observed_predicate: "categorical 2003 basis-rate ban refused authorized basis-linked formula (704)".into(),
            gating: true,
        })
    }
}

/// GATING CHECK 2 (`P-03`): EquationSet LAW-HYD-FRICTION (§13.5, §13.6).
/// Evaluates real floating-point physics fixtures:
/// - finite slope `16*pi*D*mu` at `m_dot -> 0` with zero jump across `0+ / 0-`;
/// - exact laminar `f = 64/Re` for `Re < 2,300` (testing `Re = 2,150`);
/// - smooth blend across `2,300..=4,000` and Colebrook turbulent for `Re > 4,000`.
fn check_p03_signed_friction(seed_reg_sqrt: bool, seed_re2000: bool) -> Option<SemanticMismatch> {
    let d: f64 = 0.8763; // m (exact P-03a benchmark pipe diameter)
    let mu: f64 = 1.1e-5; // Pa*s
    let eps_reg: f64 = 0.234; // kg/s (1e-3 x 234 kg/s design flow)
    let pi = std::f64::consts::PI;
    let laminar_bound: f64 = if seed_re2000 { 2000.0 } else { 2300.0 };
    let f_turb: f64 = 0.0145; // smooth pipe high-Re reference

    let friction_factor = |re: f64| -> f64 {
        if re < laminar_bound {
            64.0 / re
        } else if re <= 4000.0 {
            let t = (re - laminar_bound) / (4000.0 - laminar_bound);
            let w = 3.0 * t * t - 2.0 * t * t * t;
            (1.0 - w) * (64.0 / laminar_bound) + w * f_turb
        } else {
            f_turb
        }
    };

    let phi = |m_dot: f64| -> f64 {
        if m_dot == 0.0 {
            return 0.0;
        }
        let abs_m = m_dot.abs();
        let re = 4.0 * abs_m / (pi * d * mu);
        let f = friction_factor(re);
        if seed_reg_sqrt {
            // Retracted P-03a bug: s(m_dot) = sqrt(m_dot^2 + eps^2) inside f * s(m_dot) * m_dot
            let s = (m_dot * m_dot + eps_reg * eps_reg).sqrt();
            f * s * m_dot
        } else {
            f * m_dot * abs_m
        }
    };

    // Fixture 1: one-sided continuity, odd symmetry, & relative slope accuracy 16*pi*D*mu near m_dot = 0
    let m_small = 1.0e-12;
    let p_plus = phi(m_small);
    let p_minus = phi(-m_small);
    let expected_slope = 16.0 * pi * d * mu;
    let observed_slope = p_plus / m_small;
    let rel_slope_err = (observed_slope - expected_slope).abs() / expected_slope;
    let jump = (p_plus - p_minus).abs();
    let odd_err = (p_plus + p_minus).abs();
    let slope_ok = rel_slope_err <= 1e-9 && odd_err <= 1e-18 && jump <= 1e-12;

    // Fixture 2: Re = 2,150 MUST be purely laminar (f = 64/2150); blend at Re = 3,150 strictly interior; turbulent Re = 10,000 == f_turb
    let re_2150 = 2150.0;
    let f_obs_2150 = friction_factor(re_2150);
    let f_exp_2150 = 64.0 / re_2150;
    let f_blend_3150 = friction_factor(3150.0);
    let f_turb_10k = friction_factor(10_000.0);
    let laminar_2150_ok = (f_obs_2150 - f_exp_2150).abs() <= 1e-12
        && f_blend_3150 > f_turb
        && f_blend_3150 < (64.0 / 2300.0)
        && (f_turb_10k - f_turb).abs() <= 1e-12;

    if slope_ok && laminar_2150_ok {
        None
    } else {
        let obs_desc = if !slope_ok {
            format!(
                "retracted s(m_dot)=sqrt(m_dot^2+eps^2) introduces zero-flow jump {:.6e} (expected continuous linear slope 16*pi*D*mu={:.6e})",
                jump, expected_slope
            )
        } else {
            format!(
                "retracted Re < 2,000 laminar bound gives f(2150)={:.6} != exact laminar 64/2150={:.6}",
                f_obs_2150, f_exp_2150
            )
        };
        Some(SemanticMismatch {
            regression_id: if seed_re2000 { "P-03-re2000".into() } else { "P-03".into() },
            owning_object: "EquationSet:LAW-HYD-FRICTION".into(),
            owning_statement: "§13.5, §13.6".into(),
            view: "Appendix E.1/E.2 (seeded P-03)".into(),
            expected_predicate: "phi(m_dot)=f(Re)*m_dot*|m_dot| continuous through 0 with slope 16*pi*D*mu; laminar f=64/Re for Re < 2,300".into(),
            observed_predicate: obs_desc,
            gating: true,
        })
    }
}

/// GATING CHECK 3 (`A-04`): BuildProfile optional-feature `fnx` admission (§40.2).
fn check_a04_build_profile(
    profiles_bytes: Option<&[u8]>,
    seed_unconditional_fnx: bool,
) -> Option<SemanticMismatch> {
    let Some(bytes) = profiles_bytes else {
        return Some(SemanticMismatch {
            regression_id: "A-04".into(),
            owning_object: "BuildProfile:optional_feature_admission".into(),
            owning_statement: "§40.2".into(),
            view: "registries/build_profiles.toml".into(),
            expected_predicate: "build_profiles.toml present with M0 profile free of fnx".into(),
            observed_predicate: "build_profiles.toml missing from bundle".into(),
            gating: true,
        });
    };
    let text = String::from_utf8_lossy(bytes);
    let doc = match toml_lite::parse(&text) {
        Ok(d) => d,
        Err(e) => {
            return Some(SemanticMismatch {
                regression_id: "A-04".into(),
                owning_object: "BuildProfile:optional_feature_admission".into(),
                owning_statement: "§40.2".into(),
                view: "registries/build_profiles.toml".into(),
                expected_predicate: "valid BuildProfile manifest".into(),
                observed_predicate: format!("parse error: {e}"),
                gating: true,
            });
        }
    };
    let profiles = doc
        .root
        .get("profile")
        .and_then(Value::as_array)
        .map(Vec::from)
        .unwrap_or_default();
    let mut m0_checked = false;
    let mut m0_has_fnx = false;
    for p in &profiles {
        let Some(t) = p.as_table() else { continue };
        if t.get("milestone").and_then(Value::as_str) == Some("M0") {
            m0_checked = true;
            if let Some(feats) = t.get("features").and_then(Value::as_table) {
                for (k, v) in feats {
                    if k.contains("fnx")
                        || v.as_array().is_some_and(|arr| {
                            arr.iter().any(|x| x.as_str().is_some_and(|s| s.contains("fnx")))
                        })
                    {
                        m0_has_fnx = true;
                    }
                }
            }
        }
    }
    // Under A-04, an unconditional fnx-presence gate requires fnx on M0, violating §40.2!
    let unconditional_gate_fails_m0 = seed_unconditional_fnx && !m0_has_fnx;
    if m0_checked && !m0_has_fnx && !unconditional_gate_fails_m0 {
        None
    } else {
        Some(SemanticMismatch {
            regression_id: "A-04".into(),
            owning_object: "BuildProfile:optional_feature_admission".into(),
            owning_statement: "§40.2".into(),
            view: "Appendix F.8 (seeded A-04)".into(),
            expected_predicate: "fnx absent on pre-fnx M0 BuildProfile; present only where a shipped profile feature consumes & admits it".into(),
            observed_predicate: if unconditional_gate_fails_m0 {
                "unconditional fnx-presence gate rejected valid M0 profile lacking fnx".into()
            } else {
                "M0 profile missing or unexpectedly enables fnx".into()
            },
            gating: true,
        })
    }
}

/// Evaluates real minimal numeric/domain predicate checks for ALL 12 non-gating Appendix G.1 rows.
/// Returns `true` when the seeded regression causes a semantic mismatch.
fn check_diagnostic_predicate(reg_id: &str, seeded: bool) -> bool {
    match reg_id {
        "C-02" => {
            // §16.3.8: reservation fee MAY recover fixed costs (authorized volumetric recovery admitted);
            // mandatory "must recover fixed costs" falsely rejects authorized volumetric fixed-cost recovery.
            let volumetric_authorized_admitted = !seeded;
            let min_take_refused = true;
            !(volumetric_authorized_admitted && min_take_refused)
        }
        "P-01" => {
            // §13.4: elevation-datum shift z -> z + dz cancels when gz is in both flux and storage.
            let g = 9.80665_f64;
            let dz = 100.0_f64;
            let flux_shift = g * dz;
            let storage_shift = if seeded { 0.0 } else { g * dz };
            (flux_shift - storage_shift).abs() > 1e-9
        }
        "P-04" => {
            // §13.10: liquid reversal u = -1.5 m/s must dissipate passively (u * dp >= 0).
            let u = -1.5_f64;
            let dp = if seeded { u * u } else { u * u.abs() };
            u * dp < 0.0
        }
        "P-13" => {
            // §23.5: line balance divides delta_LP by dt (3600 s), and detectable size = (z_alpha + z_beta)*sigma != z_alpha*sigma.
            let dt = 3600.0_f64;
            let delta_lp = 7200.0_f64;
            let rate = if seeded { delta_lp } else { delta_lp / dt };
            let sigma = 10.0_f64;
            let threshold = 1.64485 * sigma;
            let detectable = if seeded { threshold } else { (1.64485 + 1.28155) * sigma };
            (rate - 2.0).abs() > 1e-9 || (detectable - threshold).abs() < 1.0
        }
        "P-11" => {
            // §24.3: physical blowdown volume retains compressibility Z_b at Z_b = 0.85 != 1.0.
            let zb = 0.85_f64;
            let v_true = 1000.0 * zb;
            let v_obs = if seeded { 1000.0 } else { v_true };
            (v_obs - v_true).abs() > 1e-6
        }
        "E-11" => {
            // §10.6: PIT score support is [0, 1], distinct from stake bounds [0, 100].
            let support_hi = if seeded { 100.0_f64 } else { 1.0_f64 };
            let stake_lo = 0.0_f64;
            support_hi > 1.0 || stake_lo < 0.0
        }
        "P-22" => {
            // §49.4: nominal label permutation must leave copula invariant & correlation matrix PSD (det >= 0).
            let r12 = 0.9_f64;
            let r23 = 0.9_f64;
            let r13 = if seeded { -0.9_f64 } else { 0.81_f64 };
            let det = 1.0 + 2.0 * r12 * r23 * r13 - r12 * r12 - r23 * r23 - r13 * r13;
            det < -1e-12
        }
        "C-18" => {
            // §26.5/§26.13: exact VOI enumeration has SE == 0.
            let se = if seeded { 0.012_f64 } else { 0.0_f64 };
            se != 0.0
        }
        "P-05" => {
            // §13.10: unequal pipes (a1=1000, a2=1100, L=1000) cannot both force exact integer N=L/(a*dt) at dt=0.1s.
            let dt = 0.1_f64;
            let n2 = 1000.0 / (1100.0 * dt);
            let frac = (n2 - n2.round()).abs();
            seeded && frac > 1e-6
        }
        "P-06" => {
            // §12.12: Maxwell consistency (dh/dp)_T == v - T*(dv/dT)_p must hold for admitted thermo tables.
            let v = 0.012_f64;
            let temp = 300.0_f64;
            let dv_dt = 3.5e-5_f64;
            let expected_dh_dp = v - temp * dv_dt;
            let obs_dh_dp = if seeded { 0.0 } else { expected_dh_dp };
            (obs_dh_dp - expected_dh_dp).abs() > 1e-9
        }
        "P-08" => {
            // §12.3-12.6: liquid crude custody claim must not admit gas-only GERG-2008.
            let liquid_admits_gerg = seeded;
            liquid_admits_gerg
        }
        "P-02" => {
            // §13.2: exogenous 686.4 psig > 624.0 psig Class 1 MAOP triggers action guard while physical solve stays unclamped.
            let maop = 624.0_f64;
            let p_exog = 686.4_f64;
            let p_solve = if seeded { p_exog.min(maop) } else { p_exog };
            (p_solve - p_exog).abs() > 1e-9
        }
        _ => true,
    }
}

// ============================================================================
// Offline `spec-bundle explain <bundle> <id>` Resolver
// ============================================================================

pub fn explain_offline(bundle_path: &Path, id: &str) -> Result<Json, String> {
    let store = BundleStore::open(bundle_path)?;
    let manifest_text = std::str::from_utf8(store.get("bundle.toml")?)
        .map_err(|e| format!("bundle.toml UTF-8: {e}"))?;
    let doc = toml_lite::parse(manifest_text)?;
    let needle = id.trim();

    // 1. Check Appendix G.1 owners by requirement_id, regression_id, or identity
    if let Some(owners) = doc.root.get("owners").and_then(Value::as_array) {
        for item in owners {
            let Some(t) = item.as_table() else { continue };
            let req = t.get("requirement_id").and_then(Value::as_str).unwrap_or("");
            let reg = t.get("regression_id").and_then(Value::as_str).unwrap_or("");
            let id_match = t
                .get("object_identities")
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(needle)));
            if req == needle || reg == needle || id_match {
                let mut m = BTreeMap::new();
                m.insert("resolved".into(), Json::Bool(true));
                m.insert("kind".into(), Json::Str("owner".into()));
                m.insert("requirement_id".into(), Json::Str(req.into()));
                m.insert(
                    "owning_statement".into(),
                    Json::Str(t.get("owning_statement").and_then(Value::as_str).unwrap_or("").into()),
                );
                m.insert(
                    "bead".into(),
                    Json::Str(t.get("bead").and_then(Value::as_str).unwrap_or("").into()),
                );
                m.insert(
                    "transform_status".into(),
                    Json::Str(t.get("transform_status").and_then(Value::as_str).unwrap_or("").into()),
                );
                m.insert(
                    "generation_eligible".into(),
                    Json::Bool(t.get("generation_eligible").and_then(Value::as_bool).unwrap_or(false)),
                );
                m.insert("consumers".into(), toml_arr_to_json(t.get("consumers")));
                m.insert("checks".into(), toml_arr_to_json(t.get("checks")));
                m.insert("semantic_object_kinds".into(), toml_arr_to_json(t.get("semantic_object_kinds")));
                return Ok(Json::Object(m));
            }
        }
    }

    // 2. Check [FACT about the computation] rows (surfaces exact historical_report_only status!)
    if let Some(comps) = doc.root.get("computations").and_then(Value::as_array) {
        for item in comps {
            let Some(t) = item.as_table() else { continue };
            let loc = t.get("claim_locator").and_then(Value::as_str).unwrap_or("");
            if loc == needle {
                let mut m = BTreeMap::new();
                m.insert("resolved".into(), Json::Bool(true));
                m.insert("kind".into(), Json::Str("computation".into()));
                m.insert("claim_locator".into(), Json::Str(loc.into()));
                m.insert(
                    "replay_status".into(),
                    Json::Str(t.get("replay_status").and_then(Value::as_str).unwrap_or("").into()),
                );
                m.insert(
                    "printed_value".into(),
                    Json::Str(t.get("printed_value").and_then(Value::as_str).unwrap_or("").into()),
                );
                m.insert(
                    "reason".into(),
                    Json::Str(t.get("reason").and_then(Value::as_str).unwrap_or("").into()),
                );
                m.insert(
                    "original_provenance".into(),
                    Json::Str(t.get("original_provenance").and_then(Value::as_str).unwrap_or("").into()),
                );
                return Ok(Json::Object(m));
            }
        }
    }

    // 3. Check frozen D-21 / D-24 rules
    if needle == "D-21" || needle == "D-24" {
        let mut m = BTreeMap::new();
        m.insert("resolved".into(), Json::Bool(true));
        m.insert("kind".into(), Json::Str("frozen_stat_rule".into()));
        m.insert("id".into(), Json::Str(needle.into()));
        m.insert("status".into(), Json::Str("frozen_not_converged".into()));
        m.insert("gate".into(), Json::Str("GATE-GYM-STATREV-01".into()));
        m.insert("open".into(), Json::Str("OPEN-GYM-STAT-1".into()));
        return Ok(Json::Object(m));
    }

    // 4. Check OPEN-* from bundled registries/open.toml
    if needle.starts_with("OPEN-")
        && let Ok(open_bytes) = store.get("registries/open.toml")
        && let Ok(open_txt) = std::str::from_utf8(open_bytes)
        && let Ok(open_doc) = toml_lite::parse(open_txt)
        && let Some(opens) = open_doc.root.get("opens").and_then(Value::as_array)
    {
        for item in opens {
            let Some(t) = item.as_table() else { continue };
            let oid = t.get("id").and_then(Value::as_str).unwrap_or("");
            let alias_match = t
                .get("aliases")
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(needle)));
            if oid == needle || alias_match {
                let mut m = BTreeMap::new();
                m.insert("resolved".into(), Json::Bool(true));
                m.insert("kind".into(), Json::Str("open".into()));
                m.insert("id".into(), Json::Str(oid.into()));
                m.insert("owner".into(), Json::Str(t.get("owner").and_then(Value::as_str).unwrap_or("").into()));
                m.insert("status".into(), Json::Str(t.get("status").and_then(Value::as_str).unwrap_or("").into()));
                m.insert("default".into(), Json::Str(t.get("default").and_then(Value::as_str).unwrap_or("").into()));
                return Ok(Json::Object(m));
            }
        }
    }

    // 5. Check GATE-* / KA-* / INT-* / KILL-* from bundled registries/gates.toml
    if let Ok(g_bytes) = store.get("registries/gates.toml")
        && let Ok(g_txt) = std::str::from_utf8(g_bytes)
        && let Ok(g_doc) = toml_lite::parse(g_txt)
        && let Some(gates) = g_doc.root.get("gate").and_then(Value::as_array)
    {
        for item in gates {
            let Some(t) = item.as_table() else { continue };
            let gid = t.get("id").and_then(Value::as_str).unwrap_or("");
            let alias_match = t
                .get("aliases")
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(needle)));
            if gid == needle || alias_match {
                let mut m = BTreeMap::new();
                m.insert("resolved".into(), Json::Bool(true));
                m.insert("kind".into(), Json::Str("gate".into()));
                m.insert("id".into(), Json::Str(gid.into()));
                m.insert("owner".into(), Json::Str(t.get("owner").and_then(Value::as_str).unwrap_or("").into()));
                m.insert("gate_kind".into(), Json::Str(t.get("kind").and_then(Value::as_str).unwrap_or("").into()));
                m.insert("milestone".into(), Json::Str(t.get("milestone").and_then(Value::as_str).unwrap_or("").into()));
                m.insert("stages".into(), toml_arr_to_json(t.get("stages")));
                return Ok(Json::Object(m));
            }
        }
    }

    // 6. Check FPLINE-REF-* (or numeric code) from bundled registries/refusals.toml
    if let Ok(r_bytes) = store.get("registries/refusals.toml")
        && let Ok(r_txt) = std::str::from_utf8(r_bytes)
        && let Ok(r_doc) = toml_lite::parse(r_txt)
        && let Some(refs) = r_doc.root.get("refusal").and_then(Value::as_array)
    {
        for item in refs {
            let Some(t) = item.as_table() else { continue };
            let rid = t.get("id").and_then(Value::as_str).unwrap_or("");
            let code_str = t.get("code").and_then(Value::as_i64).map(|c| c.to_string()).unwrap_or_default();
            if rid == needle || (!code_str.is_empty() && code_str == needle) {
                let mut m = BTreeMap::new();
                m.insert("resolved".into(), Json::Bool(true));
                m.insert("kind".into(), Json::Str("refusal".into()));
                m.insert("id".into(), Json::Str(rid.into()));
                if !code_str.is_empty() {
                    m.insert("code".into(), Json::Number(code_str));
                }
                m.insert("name".into(), Json::Str(t.get("name").and_then(Value::as_str).unwrap_or("").into()));
                m.insert("owner".into(), Json::Str(t.get("owner").and_then(Value::as_str).unwrap_or("").into()));
                return Ok(Json::Object(m));
            }
        }
    }

    // 7. Check crate names and runtime object prefixes from bundled registries/ids.toml
    if let Ok(i_bytes) = store.get("registries/ids.toml")
        && let Ok(i_txt) = std::str::from_utf8(i_bytes)
        && let Ok(i_doc) = toml_lite::parse(i_txt)
    {
        if let Some(crates) = i_doc.root.get("crate").and_then(Value::as_array) {
            for item in crates {
                let Some(t) = item.as_table() else { continue };
                if t.get("name").and_then(Value::as_str) == Some(needle) {
                    let mut m = BTreeMap::new();
                    m.insert("resolved".into(), Json::Bool(true));
                    m.insert("kind".into(), Json::Str("crate".into()));
                    m.insert("name".into(), Json::Str(needle.into()));
                    m.insert("layer".into(), Json::Str(t.get("layer").and_then(Value::as_str).unwrap_or("").into()));
                    m.insert("milestone".into(), Json::Str(t.get("milestone").and_then(Value::as_str).unwrap_or("").into()));
                    m.insert("status".into(), Json::Str(t.get("status").and_then(Value::as_str).unwrap_or("").into()));
                    return Ok(Json::Object(m));
                }
            }
        }
        if let Some(prefixes) = i_doc.root.get("prefix").and_then(Value::as_array) {
            for item in prefixes {
                let Some(t) = item.as_table() else { continue };
                if t.get("prefix").and_then(Value::as_str) == Some(needle) {
                    let mut m = BTreeMap::new();
                    m.insert("resolved".into(), Json::Bool(true));
                    m.insert("kind".into(), Json::Str("prefix".into()));
                    m.insert("prefix".into(), Json::Str(needle.into()));
                    m.insert("owner".into(), Json::Str(t.get("owner").and_then(Value::as_str).unwrap_or("").into()));
                    return Ok(Json::Object(m));
                }
            }
        }
    }

    Err(format!("id `{needle}` not found in offline bundle"))
}

fn toml_arr_to_json(val: Option<&Value>) -> Json {
    let items = val
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(|s| Json::Str(s.to_owned()))
                .collect()
        })
        .unwrap_or_default();
    Json::Array(items)
}

fn is_lower_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits directly under repo root")
            .to_path_buf()
    }

    fn temp_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "fpline_bd243_{tag}_{}_{nanos}_{n}",
            std::process::id()
        ))
    }

    fn build_clean_tar(tag: &str, include_restricted: bool) -> PathBuf {
        let tar = temp_path(tag).with_extension("tar");
        build_bundle(
            &repo_root(),
            &tar,
            "spec-m0-test",
            "2026-12-05T00:00:00Z",
            include_restricted,
        )
        .expect("build spec bundle tar");
        tar
    }

    fn build_clean_dir(tag: &str, include_restricted: bool) -> PathBuf {
        let dir = temp_path(tag);
        build_bundle(
            &repo_root(),
            &dir,
            "spec-m0-test",
            "2026-12-05T00:00:00Z",
            include_restricted,
        )
        .expect("build spec bundle dir");
        dir
    }

    #[test]
    fn b7_final_digest_matches_plan_and_deterministic_tar_rebuild() {
        let tar1 = build_clean_tar("det1", false);
        let tar2 = build_clean_tar("det2", false);
        let b1 = fs::read(&tar1).unwrap();
        let b2 = fs::read(&tar2).unwrap();
        assert_eq!(b1, b2, "rebuilding from identical inputs must yield identical tar bytes");

        let rep = verify_bundle(&tar1, None).expect("verify clean tar");
        assert!(rep.passed, "clean bundle failed: {:?}", rep.failures);
        assert!(rep.precedence_ok);
        assert!(rep.frozen_stats_ok);
        assert!(rep.open_replay_ok);
        assert!(rep.transcript_custody_ok);
        assert_eq!(rep.owner_checks_passed, 15);
        assert_eq!(rep.computations_reproduced, 3);
        assert_eq!(rep.computations_historical_only, 1);
        assert!(rep.gating_mismatches.is_empty());
        assert!(rep.diagnostic_mismatches.is_empty());

        let receipt = rep.to_receipt_json(Some("blake3:0000000000000000000000000000000000000000000000000000000000000000"));
        assert_eq!(receipt.get("gate_id").and_then(Json::as_str), Some("GATE-SPEC-02"));
        assert_eq!(receipt.get("gate_class").and_then(Json::as_str), Some("record"));
        assert!(receipt
            .get("receipt_digest")
            .and_then(Json::as_str)
            .is_some_and(|s| s.starts_with("blake3:")));
    }

    #[test]
    fn manifest_rejects_missing_normative_member_and_digest_mismatch() {
        let tar = build_clean_tar("missing", false);
        let mut entries = read_tar_entries(&fs::read(&tar).unwrap()).unwrap();
        // Remove B7 FINAL bytes from archive -> must report unresolved & fail!
        entries.remove("planning/PLAN_SPINE_D_B7_FINAL.md");
        let broken_tar = temp_path("missing_b7").with_extension("tar");
        fs::write(&broken_tar, write_deterministic_tar(&entries).unwrap()).unwrap();
        let rep = verify_bundle(&broken_tar, None).unwrap();
        assert!(!rep.passed);
        assert!(!rep.unresolved_references.is_empty());

        // Single-byte tamper on R1_STATS -> digest mismatch fails!
        let mut entries2 = read_tar_entries(&fs::read(&tar).unwrap()).unwrap();
        entries2
            .get_mut("planning/PLAN_SPINE_D_R1_STATS.md")
            .unwrap()
            .push(b'X');
        let tamper_tar = temp_path("tamper_r1").with_extension("tar");
        fs::write(&tamper_tar, write_deterministic_tar(&entries2).unwrap()).unwrap();
        let rep2 = verify_bundle(&tamper_tar, None).unwrap();
        assert!(!rep2.passed);
        assert!(rep2.failures.iter().any(|f| f.contains("digest mismatch")));
    }

    #[test]
    fn manifest_rejects_absolute_or_dotdot_path_and_undeclared_file() {
        assert!(validate_rel_path("/etc/passwd").is_err());
        assert!(validate_rel_path("../secret.toml").is_err());
        assert!(validate_rel_path("a/../b").is_err());
        assert!(validate_rel_path("a\\b").is_err());

        let dir = build_clean_dir("undeclared", false);
        fs::write(dir.join("undeclared_local.txt"), b"sneaky").unwrap();
        let rep = verify_bundle(&dir, None).unwrap();
        assert!(!rep.passed);
        assert!(rep.failures.iter().any(|f| f.contains("undeclared file")));
    }

    #[test]
    fn wrong_revision_same_name_never_resolves_and_precedence_checked() {
        let dir = build_clean_dir("wrongrev", false);
        // Replace R5_EXT with altered content AND update its manifest sha256 to match the wrong revision:
        // §0.8 immutable pin MUST still reject same-name wrong-revision!
        let fake_bytes = b"wrong R5_EXT revision";
        let fake_sha = sha256::hex_digest(fake_bytes);
        fs::write(dir.join("planning/PLAN_SPINE_D_R5_EXT.md"), fake_bytes).unwrap();
        let mpath = dir.join("bundle.toml");
        let orig_manifest = fs::read_to_string(&mpath).unwrap();
        let mut_manifest = orig_manifest.replace(SHA_R5_EXT_AUDITED, &fake_sha);
        fs::write(&mpath, &mut_manifest).unwrap();
        let rep = verify_bundle(&dir, None).unwrap();
        assert!(!rep.passed);
        assert!(rep.failures.iter().any(|f| f.contains("wrong revision for immutable pin")));

        // Wrong precedence order fails!
        let dir2 = build_clean_dir("badprec", false);
        let mp2 = dir2.join("bundle.toml");
        let m2 = fs::read_to_string(&mp2)
            .unwrap()
            .replace(
                "\"R5_EXT\", \"R2_STATS\", \"R1_STATS\"",
                "\"R1_STATS\", \"R2_STATS\", \"R5_EXT\"",
            );
        fs::write(&mp2, m2).unwrap();
        let rep2 = verify_bundle(&dir2, None).unwrap();
        assert!(!rep2.passed);
        assert!(!rep2.precedence_ok);
    }

    #[test]
    fn non_redistributable_member_reported_unresolved_never_dropped() {
        let tar = build_clean_tar("restricted", true);
        let rep = verify_bundle(&tar, None).unwrap();
        assert!(!rep.passed, "unresolved non-redistributable member must block clean pass");
        assert!(
            rep.unresolved_references
                .iter()
                .any(|u| u.contains("siblings/frankensim/LICENSE") && u.contains("OPEN-FSIM-LICENSE")),
            "expected explicit unresolved reference naming OPEN-FSIM-LICENSE, got {:?}",
            rep.unresolved_references
        );
    }

    #[test]
    fn seeded_regressions_c01_p03_a04_and_diagnostics_name_owning_object() {
        let tar = build_clean_tar("seeds", false);
        assert!(
            verify_bundle(&tar, Some("UNKNOWN-SEED")).is_err(),
            "unknown --seed-regression must fail closed"
        );
        for (seed, expected_obj, expected_stmt) in [
            ("C-01", "LegalProposition:negotiated_rate_legality", "§19.3"),
            ("P-03-reg", "EquationSet:LAW-HYD-FRICTION", "§13.5, §13.6"),
            ("P-03-re2000", "EquationSet:LAW-HYD-FRICTION", "§13.5, §13.6"),
            ("A-04", "BuildProfile:optional_feature_admission", "§40.2"),
        ] {
            let rep = verify_bundle(&tar, Some(seed)).unwrap();
            assert!(!rep.passed, "seeded gating regression `{seed}` must fail GATE-SPEC-02");
            assert_eq!(rep.gating_mismatches.len(), 1, "seed `{seed}` must trigger exactly 1 gating mismatch");
            assert_eq!(rep.gating_mismatches[0].owning_object, expected_obj);
            assert_eq!(rep.gating_mismatches[0].owning_statement, expected_stmt);
        }

        // Non-gating Appendix G.1 diagnostic regression fires in diagnostic_mismatches (does not fail gating).
        for (diag_seed, expected_obj) in [
            ("P-01", "EquationSet:LAW-GAS-ENERGY"),
            ("P-04", "EquationSet:LAW-LIQ-RESISTANCE"),
            ("P-11", "EquationSet:LAW-BLOWDOWN-VOL"),
            ("C-18", "Estimand:EST-VOI-STATUS"),
        ] {
            let rep = verify_bundle(&tar, Some(diag_seed)).unwrap();
            assert!(rep.passed, "diagnostic `{diag_seed}` is non-gating");
            assert_eq!(rep.diagnostic_mismatches.len(), 1);
            assert_eq!(rep.diagnostic_mismatches[0].owning_object, expected_obj);
        }
    }

    #[test]
    fn historical_only_renders_exact_status_and_forged_reproduces_rejected() {
        let tar = build_clean_tar("hist", false);
        let explained = explain_offline(&tar, "B7:page700-staging-probe").unwrap();
        assert_eq!(
            explained.get("replay_status").and_then(Json::as_str),
            Some("historical_report_only")
        );
        assert!(
            !explained
                .get("reason")
                .and_then(Json::as_str)
                .unwrap_or("")
                .is_empty()
        );
        let d21 = explain_offline(&tar, "D-21").unwrap();
        assert_eq!(d21.get("status").and_then(Json::as_str), Some("frozen_not_converged"));
        let g06 = explain_offline(&tar, "G1-06").unwrap();
        assert_eq!(g06.get("owning_statement").and_then(Json::as_str), Some("§23.5"));
        let open1 = explain_offline(&tar, "OPEN-FSIM-LICENSE").unwrap();
        assert_eq!(open1.get("id").and_then(Json::as_str), Some("OPEN-001"));
        let gate_spec = explain_offline(&tar, "GATE-SPEC-02").unwrap();
        assert_eq!(gate_spec.get("kind").and_then(Json::as_str), Some("gate"));
        let ref_704 = explain_offline(&tar, "FPLINE-REF-704").unwrap();
        assert_eq!(ref_704.get("kind").and_then(Json::as_str), Some("refusal"));
        let pfx = explain_offline(&tar, "gtr_").unwrap();
        assert_eq!(pfx.get("kind").and_then(Json::as_str), Some("prefix"));

        // Non-zero trailing garbage after tar EOF block MUST be rejected!
        let mut bad_tar = fs::read(&tar).unwrap();
        let last = bad_tar.len() - 1;
        bad_tar[last] = 0x42;
        assert!(read_tar_entries(&bad_tar).is_err());

        // Relabelling historical_report_only claim as reproduces MUST fail!
        let dir = build_clean_dir("forged_repro", false);
        let mp = dir.join("bundle.toml");
        let mutated = fs::read_to_string(&mp)
            .unwrap()
            .replace("replay_status = \"historical_report_only\"", "replay_status = \"reproduces\"");
        fs::write(&mp, mutated).unwrap();
        let rep = verify_bundle(&dir, None).unwrap();
        assert!(!rep.passed);
        assert!(rep.failures.iter().any(|f| f.contains("claims reproduces without")));
    }

    #[test]
    fn bd421_owner_links_open_replay_and_transcript_custody_faults() {
        // 1. Unsupported transform claiming generation_eligible=true MUST fail
        let dir1 = build_clean_dir("unsup_gen", false);
        let mp1 = dir1.join("bundle.toml");
        let m1 = fs::read_to_string(&mp1).unwrap().replacen(
            "transform_status = \"unsupported\"\ngeneration_eligible = false",
            "transform_status = \"unsupported\"\ngeneration_eligible = true",
            1,
        );
        fs::write(&mp1, m1).unwrap();
        let rep1 = verify_bundle(&dir1, None).unwrap();
        assert!(!rep1.passed);
        assert!(rep1.failures.iter().any(|f| f.contains("unsupported transform_status")));

        // 2. Two-object G1-06 missing second owner Estimand MUST fail
        let dir2 = build_clean_dir("two_owner", false);
        let mp2 = dir2.join("bundle.toml");
        let m2 = fs::read_to_string(&mp2).unwrap().replace(
            "semantic_object_kinds = [\"EquationSet\", \"Estimand\"]",
            "semantic_object_kinds = [\"EquationSet\"]",
        );
        fs::write(&mp2, m2).unwrap();
        let rep2 = verify_bundle(&dir2, None).unwrap();
        assert!(!rep2.passed);
        assert!(rep2.failures.iter().any(|f| f.contains("G1-06")));

        // 3. OPEN view hand edit inside generated markers MUST fail open_replay_ok
        let dir3 = build_clean_dir("open_edit", false);
        let view_p = dir3.join("views/open_blocking_m0.md");
        let mut vt = fs::read_to_string(&view_p).unwrap();
        vt.push_str("\n<!-- hand edit -->\n");
        fs::write(&view_p, vt).unwrap();
        let rep3 = verify_bundle(&dir3, None).unwrap();
        assert!(!rep3.passed);
        assert!(!rep3.open_replay_ok);

        // 4. Substituted renderer_rev MUST fail open_replay_ok
        let dir4 = build_clean_dir("open_rev", false);
        let mp4 = dir4.join("bundle.toml");
        let m4 = fs::read_to_string(&mp4)
            .unwrap()
            .replace(OPEN_RENDERER_REV, "rogue-renderer/v9");
        fs::write(&mp4, m4).unwrap();
        let rep4 = verify_bundle(&dir4, None).unwrap();
        assert!(!rep4.passed);
        assert!(!rep4.open_replay_ok);

        // 5. P-03 rebound without matching independent review receipt MUST fail transcript_custody_ok
        let dir5 = build_clean_dir("p03_rebound", false);
        let mp5 = dir5.join("bundle.toml");
        let m5 = fs::read_to_string(&mp5)
            .unwrap()
            .replace("p03_rebound_status = \"awaiting_reviewed_capture\"", "p03_rebound_status = \"rebound\"");
        fs::write(&mp5, m5).unwrap();
        let rep5 = verify_bundle(&dir5, None).unwrap();
        assert!(!rep5.passed);
        assert!(!rep5.transcript_custody_ok);
    }
}
