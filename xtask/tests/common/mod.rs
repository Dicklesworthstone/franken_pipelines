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

#[allow(dead_code)]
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
#[allow(dead_code)]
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
#[allow(dead_code)]
pub fn assert_testlog_pass(log_path: &Path) -> (u64, usize) {
    match validate_testlog_pass(log_path) {
        Ok(counts) => counts,
        Err(msg) => {
            assert_eq!(msg, "", "FMT-TESTLOG-1 verification failed: {msg}");
            (0, 0)
        }
    }
}

/// Maximum permitted byte size of any bash heredoc body in `tests/e2e/` shell scripts (R1 guard).
///
/// GNU Bash 5.1–5.3 writes heredocs up to `HEREDOC_PIPESIZE` (65,536 bytes) synchronously into an
/// anonymous `pipe()` before `exec`ing the child. On macOS, kernel pipe buffers start at 16 KB
/// (8 KB under load), causing intermittent permanent deadlocks at 0% CPU when scripts embed large
/// Python drivers in `<<'PY'` heredocs. Keeping heredocs <= 4 KB guarantees every driver lives in
/// a sibling `.py` file and never blocks bash's pipe write.
#[allow(dead_code)]
pub const MAX_E2E_HEREDOC_BYTES: usize = 4096;

#[allow(dead_code)]
fn is_heredoc_delim_stop(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t' | b'\r' | b'\n' | b';' | b'&' | b'|' | b'<' | b'>' | b'(' | b')' | b'#'
    )
}

/// Parses unquoted bash heredoc operators (`<<`, `<<-`) on a single command line, ignoring
/// comments, quoted strings, `<<<` here-strings, and `(( ... ))` arithmetic left-shifts.
#[allow(dead_code)]
fn parse_line_heredocs(line: &str, line_no: usize) -> Vec<(String, bool, usize)> {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut arith_depth = 0usize;

    while i < len {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if b == b'\\' && i + 1 < len {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }

        match b {
            b'\\' if i + 1 < len => {
                i += 2;
                continue;
            }
            b'\'' => {
                in_single = true;
                i += 1;
                continue;
            }
            b'"' => {
                in_double = true;
                i += 1;
                continue;
            }
            b'#' => {
                let at_word_start =
                    i == 0 || matches!(bytes[i - 1], b' ' | b'\t' | b';' | b'&' | b'|' | b'(');
                if at_word_start {
                    break;
                }
                i += 1;
                continue;
            }
            b'(' if i + 1 < len && bytes[i + 1] == b'(' => {
                arith_depth += 1;
                i += 2;
                continue;
            }
            b')' if arith_depth > 0 && i + 1 < len && bytes[i + 1] == b')' => {
                arith_depth -= 1;
                i += 2;
                continue;
            }
            b'<' if arith_depth == 0 && i + 1 < len && bytes[i + 1] == b'<' => {
                // Skip `<<<` here-strings.
                if i + 2 < len && bytes[i + 2] == b'<' {
                    i += 3;
                    continue;
                }
                i += 2;
                let mut strip_tabs = false;
                if i < len && bytes[i] == b'-' {
                    strip_tabs = true;
                    i += 1;
                }
                while i < len && matches!(bytes[i], b' ' | b'\t') {
                    i += 1;
                }
                let mut delim = Vec::new();
                while i < len && !is_heredoc_delim_stop(bytes[i]) {
                    match bytes[i] {
                        b'\'' => {
                            i += 1;
                            while i < len && bytes[i] != b'\'' {
                                delim.push(bytes[i]);
                                i += 1;
                            }
                            if i < len {
                                i += 1;
                            }
                        }
                        b'"' => {
                            i += 1;
                            while i < len && bytes[i] != b'"' {
                                if bytes[i] == b'\\' && i + 1 < len {
                                    i += 1;
                                }
                                delim.push(bytes[i]);
                                i += 1;
                            }
                            if i < len {
                                i += 1;
                            }
                        }
                        b'\\' if i + 1 < len => {
                            delim.push(bytes[i + 1]);
                            i += 2;
                        }
                        c => {
                            delim.push(c);
                            i += 1;
                        }
                    }
                }
                if let Ok(delim_s) = String::from_utf8(delim)
                    && !delim_s.is_empty()
                {
                    out.push((delim_s, strip_tabs, line_no));
                }
                continue;
            }
            _ => {
                i += 1;
            }
        }
    }
    out
}

/// Checks every bash heredoc in `src` against `max_bytes`, returning the largest heredoc body
/// byte size on success or an actionable diagnostic on any oversized or unclosed heredoc.
#[allow(dead_code)]
pub fn check_e2e_script_heredoc_limit(
    script_label: &str,
    src: &str,
    max_bytes: usize,
) -> Result<usize, String> {
    let mut pending: std::collections::VecDeque<(String, bool, usize)> =
        std::collections::VecDeque::new();
    let mut current_body_bytes: usize = 0;
    let mut max_seen: usize = 0;

    for (idx, line) in src.split_inclusive('\n').enumerate() {
        let line_no = idx + 1;
        if let Some((delim, strip_tabs, start_line)) = pending.front() {
            let trimmed_nl = line.trim_end_matches(['\r', '\n']);
            let candidate = if *strip_tabs {
                trimmed_nl.trim_start_matches('\t')
            } else {
                trimmed_nl
            };
            if candidate == delim.as_str() {
                if current_body_bytes > max_bytes {
                    return Err(format!(
                        "{script_label}:{start_line}: heredoc `<<{delim}` body is {current_body_bytes} bytes, exceeding the {max_bytes}-byte limit (R1: move driver into a sibling .py file)"
                    ));
                }
                if current_body_bytes > max_seen {
                    max_seen = current_body_bytes;
                }
                pending.pop_front();
                current_body_bytes = 0;
            } else {
                current_body_bytes += line.len();
            }
            continue;
        }

        for hd in parse_line_heredocs(line, line_no) {
            pending.push_back(hd);
        }
    }

    if let Some((delim, _, start_line)) = pending.front() {
        return Err(format!(
            "{script_label}:{start_line}: unclosed heredoc `<<{delim}` ({current_body_bytes} bytes before EOF)"
        ));
    }

    Ok(max_seen)
}

#[allow(dead_code)]
fn is_e2e_shell_script(path: &Path, first_line: &str) -> bool {
    if path.extension().and_then(|e| e.to_str()) == Some("sh") {
        return true;
    }
    if let Some(rest) = first_line.strip_prefix("#!") {
        return rest.split_whitespace().any(|tok| {
            let base = tok.rsplit('/').next().unwrap_or(tok);
            matches!(base, "sh" | "bash" | "dash" | "zsh" | "ksh" | "ash")
        });
    }
    false
}

/// Validates every shell script under `tests/e2e/` (`*.sh` and any shell-shebang script such as
/// `bootstrap_capture`) contains no heredoc larger than `MAX_E2E_HEREDOC_BYTES` (4096 bytes).
#[allow(dead_code)]
pub fn validate_all_e2e_scripts_heredoc_limit(repo_root: &Path) -> Result<usize, String> {
    let e2e_dir = repo_root.join("tests/e2e");
    let entries = fs::read_dir(&e2e_dir)
        .map_err(|e| format!("failed to read {}: {e}", e2e_dir.display()))?;

    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("read_dir entry error in {}: {e}", e2e_dir.display()))?;
        let path = entry.path();
        if path.is_file() {
            paths.push(path);
        }
    }
    paths.sort();

    let mut checked = 0usize;
    let mut violations = Vec::new();

    for path in paths {
        let Ok(src) = fs::read_to_string(&path) else {
            continue;
        };
        let first_line = src.lines().next().unwrap_or("");
        if !is_e2e_shell_script(&path, first_line) {
            continue;
        }
        checked += 1;
        let label = path
            .strip_prefix(repo_root)
            .unwrap_or(&path)
            .display()
            .to_string();
        if let Err(err) = check_e2e_script_heredoc_limit(&label, &src, MAX_E2E_HEREDOC_BYTES) {
            violations.push(err);
        }
    }

    if checked < 14 {
        return Err(format!(
            "expected >= 14 shell scripts under {}, found only {checked}",
            e2e_dir.display()
        ));
    }
    if !violations.is_empty() {
        return Err(format!(
            "tests/e2e heredoc size guard (<= {MAX_E2E_HEREDOC_BYTES} bytes) failed:\n{}",
            violations.join("\n")
        ));
    }
    Ok(checked)
}

/// Asserts every shell script under `tests/e2e/` contains no heredoc larger than 4 KB.
#[allow(dead_code)]
pub fn assert_all_e2e_scripts_heredoc_limit(repo_root: &Path) -> usize {
    match validate_all_e2e_scripts_heredoc_limit(repo_root) {
        Ok(checked) => checked,
        Err(msg) => {
            assert_eq!(msg, "", "{msg}");
            0
        }
    }
}
