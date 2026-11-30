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
        b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'<' | b'>' | b'(' | b')'
    )
}

#[allow(dead_code)]
fn format_heredoc_tag(delim: &str) -> String {
    if delim.is_empty() {
        "<<''".to_string()
    } else {
        format!("<<{delim}")
    }
}

/// Starting immediately after `((` (or `$((`), scans forward for the matching `))` at
/// `paren_depth == 0`.
///
/// Leave ambiguous spans for the regular scan, including command substitutions and
/// nested subshells such as `((true); cmd <<PY)`.
#[allow(dead_code)]
fn find_matching_arith_close(bytes: &[u8], start: usize) -> Option<usize> {
    let len = bytes.len();
    let mut j = start;
    let mut paren_depth = 0usize;
    while j < len {
        match bytes[j] {
            b'(' => {
                paren_depth += 1;
                j += 1;
            }
            b')' => {
                if paren_depth > 0 {
                    paren_depth -= 1;
                    j += 1;
                } else if j + 1 < len && bytes[j + 1] == b')' {
                    return Some(j + 2);
                } else {
                    // Single `)` at depth 0 means a nested subshell, not arithmetic.
                    return None;
                }
            }
            b'\'' | b'"' | b'`' => return None,
            b'$' if j + 1 < len && bytes[j + 1] == b'(' => {
                if j + 2 < len && bytes[j + 2] == b'(' {
                    // Nested `$(( ... ))` balances via the two `(` and matching `))`.
                    j += 1;
                } else {
                    // Command substitution `$( ... )` inside arithmetic: fail closed.
                    return None;
                }
            }
            _ => {
                j += 1;
            }
        }
    }
    None
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum HeredocScanMode {
    Normal,
    DoubleQuote,
    CmdSub { paren_depth: usize },
    Backtick,
    Case,
}

#[allow(dead_code)]
struct Heredoc {
    delim: String,
    strip_tabs: bool,
    quoted: bool,
    line: usize,
}

/// Conservatively scans through the next command newline, carrying the quote and
/// substitution stack across heredoc bodies.
///
/// Design rule: fail closed (over-count rather than under-count). Skips only unambiguous
/// non-heredoc contexts:
/// - `#` comments at word start;
/// - `<<<` here-strings;
/// - pure arithmetic `(( ... ))` / `$(( ... ))` with a matching close;
/// - literal `'...'` and `"..."` strings, while actively descending into `$(...)` and `` `...` ``
///   command substitutions inside double quotes so `"$(python3 - <<'PY' ...)"` is caught.
///
/// Recognizes unquoted (`<<EOF`), single/double/backslash-quoted
/// (`<<'EOF'`, `<<"EOF"`, `<<\EOF`), tab-stripping (`<<-EOF`, `<<-'EOF'`), partially quoted,
/// and empty-quoted (`<<''`, `<<""`, `<<-''`).
#[allow(dead_code)]
fn scan_heredoc_openers(
    src: &str,
    line_no: usize,
    modes: &mut Vec<HeredocScanMode>,
    pending: &mut std::collections::VecDeque<Heredoc>,
) -> usize {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];
        let mode = *modes.last().unwrap_or(&HeredocScanMode::Normal);

        if b == b'$' && bytes[i + 1..].starts_with(b"(") {
            if bytes[i + 2..].starts_with(b"(")
                && let Some(end) = find_matching_arith_close(bytes, i + 3)
            {
                i = end;
            } else {
                modes.push(HeredocScanMode::CmdSub { paren_depth: 0 });
                i += 2;
            }
            continue;
        }

        if mode == HeredocScanMode::DoubleQuote {
            match b {
                b'\\' if i + 1 < len => {
                    i += 2;
                }
                b'"' => {
                    modes.pop();
                    i += 1;
                }
                b'`' => {
                    modes.push(HeredocScanMode::Backtick);
                    i += 1;
                }
                _ => {
                    i += 1;
                }
            }
            continue;
        }

        match b {
            b'\n' => return i + 1,
            b'\\' if i + 1 < len => {
                i += 2;
            }
            b'`' => {
                if mode == HeredocScanMode::Backtick {
                    modes.pop();
                } else {
                    modes.push(HeredocScanMode::Backtick);
                }
                i += 1;
            }
            b'\'' => {
                if let Some(rel_end) = bytes[i + 1..].iter().position(|&c| c == b'\'') {
                    i = i + 1 + rel_end + 1;
                } else {
                    // An unmatched quote is ambiguous. Keep scanning.
                    i += 1;
                }
            }
            b'"' => {
                modes.push(HeredocScanMode::DoubleQuote);
                i += 1;
            }
            b'#' => {
                let at_word_start = i == 0
                    || (matches!(bytes[i - 1], b' ' | b'\t' | b';' | b'&' | b'|' | b'(')
                        && bytes[..i - 1]
                            .iter()
                            .rev()
                            .take_while(|&&c| c == b'\\')
                            .count()
                            .is_multiple_of(2));
                if at_word_start {
                    return i + bytes[i..]
                        .iter()
                        .position(|&c| c == b'\n')
                        .map_or(len - i, |end| end + 1);
                }
                i += 1;
            }
            b'c' | b'e'
                if matches!(mode, HeredocScanMode::CmdSub { .. } | HeredocScanMode::Case) =>
            {
                // A case pattern's ')' does not close the surrounding substitution.
                let command_start = bytes[..i]
                    .iter()
                    .rev()
                    .find(|&&c| !matches!(c, b' ' | b'\t'));
                if matches!(
                    command_start,
                    None | Some(b'\n' | b';' | b'(' | b'&' | b'|')
                ) {
                    let token = bytes[i..].get(..4);
                    let token_end = bytes.get(i + 4).is_none_or(|&c| is_heredoc_delim_stop(c));
                    if token_end && token == Some(b"case") {
                        modes.push(HeredocScanMode::Case);
                        i += 4;
                        continue;
                    }
                    if token_end && token == Some(b"esac") && mode == HeredocScanMode::Case {
                        modes.pop();
                        i += 4;
                        continue;
                    }
                }
                i += 1;
            }
            b'(' => {
                if bytes[i + 1..].starts_with(b"(")
                    && let Some(end) = find_matching_arith_close(bytes, i + 2)
                {
                    i = end;
                    continue;
                }
                if let Some(HeredocScanMode::CmdSub { paren_depth }) = modes.last_mut() {
                    *paren_depth += 1;
                }
                i += 1;
            }
            b')' => {
                if let Some(HeredocScanMode::CmdSub { paren_depth }) = modes.last_mut() {
                    if *paren_depth > 0 {
                        *paren_depth -= 1;
                    } else {
                        modes.pop();
                    }
                }
                i += 1;
            }
            b'<' if i + 1 < len && bytes[i + 1] == b'<' => {
                let start_line = line_no + bytes[..i].iter().filter(|&&c| c == b'\n').count();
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
                if bytes.get(i) == Some(&b'#') {
                    continue;
                }
                let delim_start = i;
                let mut delim = Vec::new();
                let mut quoted = false;
                while i < len && !is_heredoc_delim_stop(bytes[i]) {
                    match bytes[i] {
                        b'\'' => {
                            quoted = true;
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
                            quoted = true;
                            i += 1;
                            while i < len && bytes[i] != b'"' {
                                if bytes[i] == b'\\'
                                    && matches!(bytes.get(i + 1), Some(b'$' | b'`' | b'"' | b'\\'))
                                {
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
                            if bytes[i + 1] != b'\n' {
                                quoted = true;
                                delim.push(bytes[i + 1]);
                            }
                            i += 2;
                        }
                        c => {
                            delim.push(c);
                            i += 1;
                        }
                    }
                }
                // Include empty-quoted delimiters (`<<''`, `<<""`, `<<-''`) whenever a delimiter
                // token was consumed (`i > delim_start`).
                if i > delim_start
                    && let Ok(delim_s) = String::from_utf8(delim)
                {
                    pending.push_back(Heredoc {
                        delim: delim_s,
                        strip_tabs,
                        quoted,
                        line: start_line,
                    });
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    i
}

/// Checks every bash heredoc in `src` against `max_bytes`, returning the largest heredoc body
/// byte size on success or an actionable diagnostic on any oversized or unclosed heredoc.
#[allow(dead_code)]
pub fn check_e2e_script_heredoc_limit(
    script_label: &str,
    src: &str,
    max_bytes: usize,
) -> Result<usize, String> {
    let mut pending = std::collections::VecDeque::<Heredoc>::new();
    let mut current_body_bytes: usize = 0;
    let mut continued_body_line = false;
    let mut max_seen: usize = 0;
    let mut modes = Vec::new();
    let mut rest = src;
    let mut line_no = 1;

    while !rest.is_empty() {
        if let Some(heredoc) = pending.front() {
            let line = rest.split_inclusive('\n').next().unwrap_or(rest);
            let trimmed_nl = line.strip_suffix('\n').unwrap_or(line);
            let candidate = if heredoc.strip_tabs {
                trimmed_nl.trim_start_matches('\t')
            } else {
                trimmed_nl
            };
            // Bash joins backslash-newline in unquoted bodies. A physical line that
            // joins the previous one cannot on its own establish a body boundary.
            let continues = !heredoc.quoted
                && line.ends_with('\n')
                && !candidate
                    .bytes()
                    .rev()
                    .take_while(|&c| c == b'\\')
                    .count()
                    .is_multiple_of(2);
            if !continued_body_line && !continues && candidate == heredoc.delim {
                if current_body_bytes > max_bytes {
                    let start_line = heredoc.line;
                    let tag = format_heredoc_tag(&heredoc.delim);
                    return Err(format!(
                        "{script_label}:{start_line}: heredoc `{tag}` body is {current_body_bytes} bytes, exceeding the {max_bytes}-byte limit (R1: move driver into a sibling .py file)"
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
            continued_body_line = continues;
            rest = &rest[line.len()..];
            line_no += 1;
        } else {
            let consumed = scan_heredoc_openers(rest, line_no, &mut modes, &mut pending);
            line_no += rest.as_bytes()[..consumed]
                .iter()
                .filter(|&&c| c == b'\n')
                .count();
            rest = &rest[consumed..];
        }
    }

    if let Some(heredoc) = pending.front() {
        let start_line = heredoc.line;
        let tag = format_heredoc_tag(&heredoc.delim);
        return Err(format!(
            "{script_label}:{start_line}: unclosed heredoc `{tag}` ({current_body_bytes} bytes before EOF)"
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
/// `bootstrap_capture`) is valid UTF-8 and contains no heredoc larger than `MAX_E2E_HEREDOC_BYTES`
/// (4096 bytes).
#[allow(dead_code)]
pub fn validate_all_e2e_scripts_heredoc_limit(repo_root: &Path) -> Result<usize, String> {
    let e2e_dir = repo_root.join("tests/e2e");
    let entries =
        fs::read_dir(&e2e_dir).map_err(|e| format!("failed to read {}: {e}", e2e_dir.display()))?;

    let mut paths = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|e| format!("read_dir entry error in {}: {e}", e2e_dir.display()))?;
        let path = entry.path();
        if path.is_file() {
            paths.push(path);
        }
    }
    paths.sort();

    let mut checked = 0usize;
    let mut violations = Vec::new();

    for path in paths {
        let label = path
            .strip_prefix(repo_root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                if path.extension().and_then(|ext| ext.to_str()) == Some("sh") {
                    checked += 1;
                    violations.push(format!("{label}: failed to read shell script ({e})"));
                }
                continue;
            }
        };
        let first_line_bytes = bytes.split(|&b| b == b'\n').next().unwrap_or(&[]);
        let first_line = String::from_utf8_lossy(first_line_bytes);
        if !is_e2e_shell_script(&path, &first_line) {
            continue;
        }
        checked += 1;
        let src = match std::str::from_utf8(&bytes) {
            Ok(s) => s,
            Err(e) => {
                violations.push(format!("{label}: shell script is not valid UTF-8 ({e})"));
                continue;
            }
        };
        if let Err(err) = check_e2e_script_heredoc_limit(&label, src, MAX_E2E_HEREDOC_BYTES) {
            violations.push(err);
        }
    }

    if !violations.is_empty() {
        return Err(format!(
            "tests/e2e heredoc size guard (<= {MAX_E2E_HEREDOC_BYTES} bytes) failed:\n{}",
            violations.join("\n")
        ));
    }
    if checked < 14 {
        return Err(format!(
            "expected >= 14 shell scripts under {}, found only {checked}",
            e2e_dir.display()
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
