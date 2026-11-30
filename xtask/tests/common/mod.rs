#![forbid(unsafe_code)]

//! Shared FMT-TESTLOG-1 (`fpline.testlog/1`) assertion helper for Cargo e2e test wrappers.
//!
//! Reuses `xtask/src/json.rs` (zero duplicate JSON parsing). Verifies that an e2e script
//! emitted a valid `fpline.testlog/1` NDJSON log where:
//! - every line is valid JSON with `schema == "fpline.testlog/1"` and monotonic `seq`;
//! - record 0 is `run.start`;
//! - every step record carries an explicit non-empty `verdict` and none is `FAIL` or `NOT-RUN`;
//! - the final record is `run.end` with `verdict == "PASS"`, `not_run == 0`, `fail == 0`,
//!   `pass > 0`, and counts matching the observed step records.

use std::fs;
use std::path::Path;

#[allow(dead_code)]
#[path = "../../src/json.rs"]
mod json;

use json::Json;

fn parse_count_field(obs: &Json, key: &str, line_ctx: &str) -> Result<u64, String> {
    let val = obs
        .get(key)
        .ok_or_else(|| format!("run.end observed missing `{key}` field: {line_ctx}"))?;
    if let Some(s) = val.as_str() {
        return s
            .parse::<u64>()
            .map_err(|e| format!("run.end observed.{key} invalid int `{s}` ({e}): {line_ctx}"));
    }
    if let Some(n) = val.as_i64()
        && n >= 0
    {
        return Ok(n as u64);
    }
    if let Some(inner) = val.get("v").and_then(Json::as_str) {
        return inner
            .parse::<u64>()
            .map_err(|e| format!("run.end observed.{key}.v invalid int `{inner}` ({e}): {line_ctx}"));
    }
    Err(format!(
        "run.end observed.{key} has unsupported count encoding: {val:?}"
    ))
}

/// Formats every non-`PASS` record from an FMT-TESTLOG-1 NDJSON file as human-readable
/// diagnostic lines (`seq`, `step`, `verdict`, `decision`, `reason`) so central e2e
/// failures identify the exact failing step(s) immediately.
#[allow(dead_code)]
pub fn format_non_pass_steps(log_path: &Path) -> String {
    let Ok(text) = fs::read_to_string(log_path) else {
        return format!("(no readable FMT-TESTLOG-1 log at {})", log_path.display());
    };
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        match json::parse(line) {
            Ok(obj) => {
                let verdict = obj.get("verdict").and_then(Json::as_str).unwrap_or("<missing>");
                if verdict != "PASS" {
                    let seq = obj.get("seq").and_then(Json::as_i64).unwrap_or(idx as i64);
                    let step = obj.get("step").and_then(Json::as_str).unwrap_or("<missing>");
                    let decision = obj.get("decision").and_then(Json::as_str).unwrap_or("<none>");
                    let reason = obj.get("reason").and_then(Json::as_str).unwrap_or("<null>");
                    out.push(format!(
                        "  seq={seq} step={step} verdict={verdict} decision={decision} reason={reason}"
                    ));
                }
            }
            Err(e) => {
                out.push(format!("  line={idx} invalid JSON ({e}): {line}"));
            }
        }
    }
    if out.is_empty() {
        "(log contained 0 non-PASS records)".to_string()
    } else {
        out.join("\n")
    }
}

/// Validates an FMT-TESTLOG-1 NDJSON log at `log_path`, returning `Ok((pass_count, total_lines))`
/// or `Err(diagnostic)` on any false-pass or structural violation.
pub fn validate_testlog_pass(log_path: &Path) -> Result<(u64, usize), String> {
    let bytes = fs::read(log_path)
        .map_err(|e| format!("failed to read testlog {}: {e}", log_path.display()))?;
    if bytes.is_empty() {
        return Err(format!("testlog {} must be non-empty", log_path.display()));
    }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Err(format!(
            "testlog {} must not start with UTF-8 BOM",
            log_path.display()
        ));
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|e| format!("testlog {} is not valid UTF-8: {e}", log_path.display()))?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 3 {
        return Err(format!(
            "testlog {} must have run.start, >=1 step, and run.end; got {} line(s)",
            log_path.display(),
            lines.len()
        ));
    }

    let mut records = Vec::with_capacity(lines.len());
    for (idx, line) in lines.iter().enumerate() {
        let obj = json::parse(line)
            .map_err(|e| format!("testlog seq {idx} invalid JSON ({e}): {line}"))?;
        if obj.get("schema").and_then(Json::as_str) != Some("fpline.testlog/1") {
            return Err(format!(
                "testlog seq {idx} must have schema == fpline.testlog/1: {line}"
            ));
        }
        if obj.get("seq").and_then(Json::as_i64) != Some(idx as i64) {
            return Err(format!("testlog seq {idx} has out-of-order seq: {line}"));
        }
        let verdict = obj
            .get("verdict")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("testlog seq {idx} missing string `verdict`: {line}"))?;
        if !matches!(verdict, "PASS" | "FAIL" | "NOT-RUN") {
            return Err(format!(
                "testlog seq {idx} has invalid verdict `{verdict}`: {line}"
            ));
        }
        records.push(obj);
    }

    if records[0].get("step").and_then(Json::as_str) != Some("run.start") {
        return Err("first NDJSON record must be run.start".to_string());
    }

    let last_idx = records.len() - 1;
    let mut counted_pass: u64 = 0;
    let mut non_pass_diags: Vec<String> = Vec::new();

    for (idx, rec) in records[1..last_idx].iter().enumerate() {
        let seq = idx + 1;
        let step = rec
            .get("step")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("testlog seq {seq} missing `step`"))?;
        if step == "run.start" || step == "run.end" {
            return Err(format!(
                "unexpected bracket step `{step}` at interior seq {seq}"
            ));
        }
        let verdict = rec
            .get("verdict")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("testlog seq {seq} (`{step}`) missing `verdict`"))?;
        match verdict {
            "PASS" => counted_pass += 1,
            "FAIL" | "NOT-RUN" => {
                let decision = rec.get("decision").and_then(Json::as_str).unwrap_or("<none>");
                let reason = rec.get("reason").and_then(Json::as_str).unwrap_or("<null>");
                non_pass_diags.push(format!(
                    "  seq={seq} step={step} verdict={verdict} decision={decision} reason={reason}"
                ));
            }
            other => {
                return Err(format!(
                    "testlog seq {seq} (`{step}`) has unknown verdict `{other}`"
                ));
            }
        }
    }
    if !non_pass_diags.is_empty() {
        return Err(format!(
            "testlog {} recorded {} non-PASS interior step(s):\n{}",
            log_path.display(),
            non_pass_diags.len(),
            non_pass_diags.join("\n")
        ));
    }

    let last = &records[last_idx];
    let last_line = lines[last_idx];
    if last.get("step").and_then(Json::as_str) != Some("run.end") {
        return Err(format!(
            "last NDJSON record must be run.end; got: {last_line}"
        ));
    }
    if last.get("verdict").and_then(Json::as_str) != Some("PASS") {
        return Err(format!(
            "run.end must have verdict == PASS; got: {last_line}"
        ));
    }

    let obs = last
        .get("observed")
        .ok_or_else(|| format!("run.end missing `observed`: {last_line}"))?;
    let n = parse_count_field(obs, "n", last_line)?;
    let pass = parse_count_field(obs, "pass", last_line)?;
    let fail = parse_count_field(obs, "fail", last_line)?;
    let not_run = parse_count_field(obs, "not_run", last_line)?;

    if not_run != 0 {
        return Err(format!(
            "run.end must have not_run == 0 (got {not_run}): {last_line}"
        ));
    }
    if fail != 0 {
        return Err(format!(
            "run.end must have fail == 0 (got {fail}): {last_line}"
        ));
    }
    if pass == 0 {
        return Err(format!(
            "run.end must have pass > 0 (got {pass}): {last_line}"
        ));
    }
    if n != pass + fail + not_run {
        return Err(format!(
            "run.end n ({n}) != pass ({pass}) + fail ({fail}) + not_run ({not_run}): {last_line}"
        ));
    }
    if pass != counted_pass || n as usize != lines.len() - 2 {
        return Err(format!(
            "run.end counts (n={n}, pass={pass}) disagree with interior step PASS records ({counted_pass} / {}): {last_line}",
            lines.len() - 2
        ));
    }

    Ok((pass, lines.len()))
}

/// Asserts that `log_path` is a passing FMT-TESTLOG-1 NDJSON log (`run.end` PASS,
/// `not_run == 0`, `pass > 0`, every step record carries an explicit PASS verdict).
pub fn assert_testlog_pass(log_path: &Path) -> (u64, usize) {
    match validate_testlog_pass(log_path) {
        Ok(counts) => counts,
        Err(msg) => {
            assert_eq!(msg, "", "FMT-TESTLOG-1 verification failed: {msg}");
            (0, 0)
        }
    }
}
