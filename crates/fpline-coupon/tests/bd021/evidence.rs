//! Read the actual BD-007 findings, including every registered cast.
//! The controls live in K because BD-007 deliberately skips S0 (fpline-units).
use fpline_core::hash::hash;
use fpline_formats::json::{self, Value};
use std::path::{Path, PathBuf};

pub const SEEDS: [(&str, &str, &str); 2] = [
    (
        "pressure",
        "pub fn pressure(psia: f64) { let _ = psia; }\n",
        "bare_float_signature",
    ),
    (
        "bad_cast",
        "pub fn bad_cast(x: u64) -> f64 { x as f64 }\n",
        "bare_float_cast",
    ),
];
pub const BUDGETS: &[u8] = include_bytes!("../../../../registries/budgets.toml");
pub const EXEMPTIONS: &str = include_str!("../../../../registries/claim_cast_exemptions.toml");

pub fn fresh_scratch(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&base).unwrap();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = base.join(format!(
        "fpline-bd021-{label}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).expect("fresh BD-021 scratch");
    dir
}

pub fn discover_xtask() -> Option<PathBuf> {
    for key in ["FPLINE_BD021_XTASK_BIN", "FPLINE_XTASK_BIN", "XTASK_BIN"] {
        if let Some(name) = std::env::var_os(key).filter(|path| !path.is_empty()) {
            return Some(std::fs::canonicalize(name).expect("configured xtask not found"));
        }
    }
    let exe = std::env::current_exe().ok()?;
    let cand = exe
        .parent()?
        .parent()?
        .join(format!("xtask{}", std::env::consts::EXE_SUFFIX));
    cand.is_file().then_some(cand)
}

pub fn seed(work: &Path, name: &str, source: &str) -> PathBuf {
    let dir = work.join(name);
    std::fs::create_dir(&dir).unwrap();
    std::fs::create_dir(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/lib.rs"), source).unwrap();
    dir
}

pub fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str()
}

fn number(v: &Value, key: &str) -> Option<usize> {
    let Value::Number(n) = v.get(key)? else {
        return None;
    };
    n.parse().ok()
}

fn array<'a>(v: &'a Value, key: &str) -> Option<&'a [Value]> {
    let Value::Array(items) = v.get(key)? else {
        return None;
    };
    Some(items)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Coverage {
    pub files: usize,
    pub scanned: usize,
    pub registered: usize,
    pub exemptions: usize,
    pub casts: usize,
    pub exemption_digest: String,
}

pub fn coverage(stdout: &[u8]) -> Option<Coverage> {
    let report = json::parse(stdout).ok()?;
    let budgets = format!("blake3:{}", hash(BUDGETS).to_hex());
    let scanned = array(&report, "scanned_ke_crates")?;
    let registered = number(&report, "registered_ke_crate_count")?;
    let files = number(&report, "scanned_files")?;
    let exemptions = array(&report, "exemptions")?;
    let casts = exemptions
        .iter()
        .filter(|v| v.get("cast_index").is_some())
        .count();
    let valid = text(&report, "check")? == "check-claims"
        && text(&report, "verdict")? == "PASS"
        && text(&report, "budgets_digest")? == budgets
        && array(&report, "violations")?.is_empty()
        && scanned.contains(&Value::string("fpline-ratebase"))
        && registered >= scanned.len()
        && files > 0
        && casts
            == EXEMPTIONS
                .lines()
                .filter(|s| s.trim() == "[[cast]]")
                .count()
        && exemptions.iter().all(|v| {
            ["crate", "file", "item", "reason"]
                .into_iter()
                .all(|key| text(v, key).is_some_and(|s| !s.is_empty()))
                && matches!(text(v, "layer"), Some("K" | "E"))
                && number(v, "line").is_some_and(|line| line > 0)
        });
    valid.then(|| Coverage {
        files,
        scanned: scanned.len(),
        registered,
        exemptions: exemptions.len(),
        casts,
        exemption_digest: format!(
            "blake3:{}",
            hash(&json::encode_sorted(report.get("exemptions").unwrap()).unwrap()).to_hex()
        ),
    })
}

pub fn caught(stdout: &[u8], dir: &Path, symbol: &str, control: &str) -> bool {
    let Ok(report) = json::parse(stdout) else {
        return false;
    };
    let Some(findings) = array(&report, "violations") else {
        return false;
    };
    let path = dir.join("src/lib.rs");
    let expected = if symbol == "bad_cast" { 2 } else { 1 };
    text(&report, "check") == Some("check-claims")
        && text(&report, "verdict") == Some("FAIL")
        && findings.len() == expected
        && findings.iter().all(|v| {
            text(v, "crate") == Some("fpline-ratebase")
                && text(v, "layer") == Some("K")
                && text(v, "symbol") == Some(symbol)
                && text(v, "file") == path.to_str()
                && text(v, "float_ref") == Some("f64")
                && number(v, "line") == Some(1)
        })
        && findings.iter().any(|v| text(v, "code") == Some(control))
        && findings
            .iter()
            .any(|v| text(v, "code") == Some("bare_float_signature"))
}
