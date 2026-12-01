#![forbid(unsafe_code)]

//! Regression guard for R1: no `tests/e2e/` shell script may embed a heredoc
//! larger than 4 KB (`MAX_E2E_HEREDOC_BYTES = 4096`).
//!
//! GNU Bash 5.1–5.3 writes heredocs up to 64 KB synchronously into an anonymous
//! pipe before `exec`ing the child, which deadlocks intermittently on macOS
//! pipes (16 KB default / 8 KB under load). All e2e Python drivers must live
//! in sibling `tests/e2e/<name>.py` files invoked by path instead of heredocs.

mod common;

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn e2e_scripts_have_no_heredoc_over_4kb() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate must reside directly under repository root");

    let checked = common::assert_all_e2e_scripts_heredoc_limit(repo_root);
    assert!(
        checked >= 14,
        "expected >= 14 tests/e2e shell scripts checked (13 bd-*.sh + bootstrap_capture), got {checked}"
    );
}

#[test]
fn heredoc_guard_enforces_4kb_boundary_and_variants() {
    // Boundary pass: exact 4096-byte heredoc body (64 lines x 64 bytes each).
    let exact_line = format!("{}\n", "a".repeat(63));
    let exact_body = exact_line.repeat(64);
    assert_eq!(exact_body.len(), common::MAX_E2E_HEREDOC_BYTES);
    let at_limit = format!("#!/usr/bin/env bash\npython3 - <<'PY'\n{exact_body}PY\n");
    let seen = common::check_e2e_script_heredoc_limit(
        "synthetic-at-limit.sh",
        &at_limit,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect("exact 4096-byte heredoc must pass");
    assert_eq!(seen, common::MAX_E2E_HEREDOC_BYTES);

    // Boundary fail: 4097-byte heredoc body must fail.
    let over_limit = format!("#!/usr/bin/env bash\npython3 - <<'PY'\n{exact_body}x\nPY\n");
    let err = common::check_e2e_script_heredoc_limit(
        "synthetic-over-limit.sh",
        &over_limit,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect_err("4098-byte heredoc must be rejected");
    assert!(
        err.contains("synthetic-over-limit.sh")
            && err.contains("<<PY")
            && err.contains("exceeding the 4096-byte limit"),
        "unexpected diagnostic: {err}"
    );

    // Exact +1 byte boundary (4097 bytes).
    let body_4097 = format!("{}\n", "b".repeat(4096));
    assert_eq!(body_4097.len(), common::MAX_E2E_HEREDOC_BYTES + 1);
    let over_one = format!("#!/usr/bin/env bash\npython3 - <<'PY'\n{body_4097}PY\n");
    let err_one = common::check_e2e_script_heredoc_limit(
        "synthetic-4097.sh",
        &over_one,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect_err("4097-byte heredoc must be rejected");
    assert!(
        err_one.contains("4097 bytes"),
        "expected exact 4097-byte count in diagnostic: {err_one}"
    );

    // Indented `<<-'EOF'` heredoc with tab-prefixed terminator > 4 KB must fail.
    let indented = format!("#!/usr/bin/env bash\ncat <<-'EOF'\n{body_4097}\tEOF\n");
    let err_ind = common::check_e2e_script_heredoc_limit(
        "synthetic-indented.sh",
        &indented,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect_err("oversized <<- indented heredoc must be rejected");
    assert!(
        err_ind.contains("<<EOF"),
        "expected delimiter in diagnostic: {err_ind}"
    );

    // Unquoted `<<EOF` heredoc > 4 KB must fail.
    let unquoted = format!("#!/usr/bin/env bash\ncat <<EOF\n{body_4097}EOF\n");
    assert!(
        common::check_e2e_script_heredoc_limit(
            "synthetic-unquoted.sh",
            &unquoted,
            common::MAX_E2E_HEREDOC_BYTES,
        )
        .is_err(),
        "oversized unquoted heredoc must be rejected"
    );

    // Unclosed heredoc must fail closed.
    let unclosed = "#!/usr/bin/env bash\npython3 - <<'PY'\nprint('never closed')\n";
    let err_unc = common::check_e2e_script_heredoc_limit(
        "synthetic-unclosed.sh",
        unclosed,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect_err("unclosed heredoc must fail closed");
    assert!(
        err_unc.contains("unclosed heredoc"),
        "expected unclosed heredoc diagnostic: {err_unc}"
    );

    // Non-heredoc bash constructs (here-string, quoted `<<`, comment, arithmetic shift) pass.
    let safe_bash = format!(
        "#!/usr/bin/env bash\n\
         # comment mentioning <<'PY'\n\
         echo \"literal <<PY string\"\n\
         x=$(( 1 << 16 ))\n\
         cat <<< \"{}\"\n",
        "z".repeat(5000)
    );
    let safe_seen = common::check_e2e_script_heredoc_limit(
        "synthetic-non-heredoc.sh",
        &safe_bash,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect("non-heredoc constructs must not trigger false positives");
    assert_eq!(safe_seen, 0);
}

#[test]
fn heredoc_guard_counts_command_substitutions_inside_quotes() {
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    for (open, terminator, close, line) in [
        ("OUT=\"$(python3 - <<PY", "PY", ")\"", 1),
        (
            "OUT=\"$(printf '%s' \"$(cat <<-P'Y'\"END\"",
            "\tPYEND",
            ")\" )\"",
            1,
        ),
        ("OUT=\"`cat <<PY", "PY", "`\"", 1),
        ("OUT=\"prefix\n    $(cat <<PY", "PY", ")\"", 2),
        (
            "OUT=\"$(case value in value) cat <<PY",
            "PY",
            ";; esac)\"",
            1,
        ),
    ] {
        let script = format!("{open}\n{body}\n{terminator}\n{close}\n");
        let err = common::check_e2e_script_heredoc_limit(
            "substitution.sh",
            &script,
            common::MAX_E2E_HEREDOC_BYTES,
        )
        .expect_err("oversized command substitution heredoc must be rejected");
        let tag = terminator.trim_start_matches('\t');
        assert!(
            err.contains(&format!(
                "substitution.sh:{line}: heredoc `<<{tag}` body is 4097 bytes"
            )),
            "{open}: {err}"
        );
    }
}

#[test]
fn heredoc_guard_resumes_after_nested_arithmetic_and_scans_nested_subshells() {
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    for (open, close) in [
        ("x=$(( ((1+2) + 3) )); cat <<PY", ""),
        ("x=$(( ((1+2) << 5) + 3 )); cat <<PY", ""),
        ("((true); cat <<PY", ")"),
    ] {
        let script = format!("{open}\n{body}\nPY\n{close}\n");
        let err = common::check_e2e_script_heredoc_limit(
            "nested.sh",
            &script,
            common::MAX_E2E_HEREDOC_BYTES,
        )
        .expect_err("oversized heredoc must be rejected");
        assert!(
            err.contains("nested.sh:1: heredoc `<<PY` body is 4097 bytes"),
            "{open}: {err}"
        );
    }
}

#[test]
fn heredoc_guard_joins_continued_redirections_and_words() {
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    for (open, terminator) in [
        ("cat <\\\n<EOF", "EOF"),
        ("cat <\\\n<\\\n- \\\n\"E\\\nO\"F", "\tEOF"),
    ] {
        let script = format!("{open}\n{body}\n{terminator}\n");
        let err = common::check_e2e_script_heredoc_limit(
            "continued-redirection.sh",
            &script,
            common::MAX_E2E_HEREDOC_BYTES,
        )
        .expect_err("oversized heredoc after a continued redirection must be rejected");
        assert!(
            err.contains("continued-redirection.sh:1: heredoc `<<EOF` body is 4097 bytes"),
            "{open}: {err}"
        );
    }
    let here_string = "cat <\\\n<\\\n<EOF\n";
    assert_eq!(
        common::check_e2e_script_heredoc_limit(
            "continued-here-string.sh",
            here_string,
            common::MAX_E2E_HEREDOC_BYTES,
        ),
        Ok(0)
    );
}

#[test]
fn heredoc_guard_counts_case_arms_after_reserved_words() {
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    for (open, close) in [
        (
            "out=\"$(if true; then case x in x) cat <<EOF",
            ";; esac; fi)\"",
        ),
        (
            "out=\"$(while case x in x) cat <<EOF",
            ";; esac; do :; done)\"",
        ),
        (
            "out=\"$(if ! case x in x) cat <<EOF",
            ";; esac; then :; fi)\"",
        ),
        (
            "out=\"$(coproc case x in x) cat <<EOF",
            ";; esac; wait)\"",
        ),
        ("out=\"$(printf '%s' then case)\"; cat <<EOF", ""),
    ] {
        let script = format!("{open}\n{body}\nEOF\n{close}\n");
        let err = common::check_e2e_script_heredoc_limit(
            "case-after-keyword.sh",
            &script,
            common::MAX_E2E_HEREDOC_BYTES,
        )
        .expect_err("case-arm parentheses must not hide an oversized heredoc");
        assert!(
            err.contains("case-after-keyword.sh:1: heredoc `<<EOF` body is 4097 bytes"),
            "{open}: {err}"
        );
    }
}

#[test]
fn heredoc_guard_decodes_ansi_c_delimiter_fragments() {
    let decoy = "$EOF\n";
    let body = format!(
        "{decoy}{}\n",
        "x".repeat(common::MAX_E2E_HEREDOC_BYTES - decoy.len())
    );
    for (opener, terminator) in [
        ("<<$'EOF'", "EOF"),
        (r"<<$'\105\x4f\u0046'", "EOF"),
        (r#"<<-E$'\117'"F""#, "\tEOF"),
        (r"<<$'E\0ignored'OF", "EOF"),
    ] {
        let script = format!("cat {opener}\n{body}{terminator}\n");
        let err = common::check_e2e_script_heredoc_limit(
            "ansi-delimiter.sh",
            &script,
            common::MAX_E2E_HEREDOC_BYTES,
        )
        .expect_err("the literal $EOF line must stay inside the heredoc body");
        assert!(
            err.contains("ansi-delimiter.sh:1: heredoc `<<EOF` body is 4097 bytes"),
            "{opener}: {err}"
        );
    }

    let uncertain = format!("cat <<$'\\u00e9'\né\n{body}é\n");
    let err = common::check_e2e_script_heredoc_limit(
        "locale-delimiter.sh",
        &uncertain,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect_err("a locale-dependent escape cannot establish an early body boundary");
    assert!(
        err.contains("locale-delimiter.sh:1: unclosed heredoc `<<(unresolved delimiter)`"),
        "{err}"
    );
}

#[test]
fn heredoc_guard_counts_empty_quoted_delimiters() {
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    for (redirection, terminator) in [("<<''", ""), ("<<\"\"", ""), ("<<-''", "\t")] {
        let script = format!("cat {redirection}\n{body}\n{terminator}\n");
        let err = common::check_e2e_script_heredoc_limit(
            "empty-delimiter.sh",
            &script,
            common::MAX_E2E_HEREDOC_BYTES,
        )
        .expect_err("oversized heredoc with an empty delimiter must be rejected");
        assert!(
            err.contains("empty-delimiter.sh:1: heredoc `<<''` body is 4097 bytes"),
            "{redirection}: {err}"
        );
    }
}

#[test]
fn heredoc_guard_excludes_literal_quotes_here_strings_and_arithmetic() {
    for script in [
        "echo 'literal <<PY' \"literal <<PY\" \"literal \\$(cat <<PY)\"\n",
        "echo 'a literal\n<<PY' \"another literal\n<<PY\"\n",
        "cat <<<unquoted\n",
        "x=$(( ((1+2) + 3) << 16 )); echo \"$(( 1 << 5 ))\"\n",
        "x=$((\n    1 << 5\n))\n",
    ] {
        assert_eq!(
            common::check_e2e_script_heredoc_limit(
                "excluded.sh",
                script,
                common::MAX_E2E_HEREDOC_BYTES,
            ),
            Ok(0),
            "{script}"
        );
    }
}

#[test]
fn heredoc_guard_waits_for_the_command_newline() {
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    let script = format!("cat <<PY \\\nPY\n{body}\nPY\n");
    let err = common::check_e2e_script_heredoc_limit(
        "continued-command.sh",
        &script,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect_err("a delimiter-looking command argument must not end the heredoc");
    assert!(
        err.contains("continued-command.sh:1: heredoc `<<PY` body is 4097 bytes"),
        "{err}"
    );
}

#[test]
fn heredoc_guard_counts_after_an_escaped_comment_boundary() {
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    let script = format!("printf '%s' word\\ #suffix; cat <<PY\n{body}\nPY\n");
    let err = common::check_e2e_script_heredoc_limit(
        "escaped-space.sh",
        &script,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect_err("an escaped space before '#' does not start a comment");
    assert!(
        err.contains("escaped-space.sh:1: heredoc `<<PY` body is 4097 bytes"),
        "{err}"
    );
}

#[test]
fn heredoc_guard_counts_lines_after_a_folded_delimiter_lookalike() {
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    let script = format!("cat <<PY\nprefix\\\nPY\n{body}\nPY\n");
    let err = common::check_e2e_script_heredoc_limit(
        "continued-body.sh",
        &script,
        common::MAX_E2E_HEREDOC_BYTES,
    )
    .expect_err("a physical line joined to preceding content cannot end an unquoted heredoc");
    assert!(
        err.contains("continued-body.sh:1: heredoc `<<PY` body is 4108 bytes"),
        "{err}"
    );

    let quoted = "cat <<'PY'\nprefix\\\nPY\n";
    assert_eq!(
        common::check_e2e_script_heredoc_limit("quoted-body.sh", quoted, 8),
        Ok(8),
        "quoted delimiters preserve the backslash and newline"
    );
}

#[test]
fn heredoc_directory_guard_reports_all_invalid_shell_scripts() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("fpline-r1b-{}-{unique}", std::process::id()));
    fs::create_dir(&root).expect("create unique heredoc fixture root");
    let e2e_dir = root.join("tests/e2e");
    fs::create_dir_all(&e2e_dir).expect("create e2e fixture directory");
    let body = "x".repeat(common::MAX_E2E_HEREDOC_BYTES);
    fs::write(
        e2e_dir.join("oversized.sh"),
        format!("cat <<PY\n{body}\nPY\n"),
    )
    .unwrap();
    fs::write(e2e_dir.join("invalid-utf8.sh"), b"\xff\n").unwrap();
    fs::write(e2e_dir.join("unterminated.sh"), "cat <<PY\nabc").unwrap();
    fs::write(e2e_dir.join("data.bin"), b"\xff\n").unwrap();

    let validation = common::validate_all_e2e_scripts_heredoc_limit(&root);
    fs::remove_dir_all(&root).expect("remove unique heredoc fixture root");

    let err = validation.expect_err("invalid scripts must fail the directory-wide guard");
    for expected in [
        "tests/e2e/oversized.sh:1: heredoc `<<PY` body is 4097 bytes",
        "tests/e2e/invalid-utf8.sh: shell script is not valid UTF-8",
        "tests/e2e/unterminated.sh:1: unclosed heredoc `<<PY` (3 bytes before EOF)",
    ] {
        assert!(err.contains(expected), "missing {expected:?} in {err}");
    }
    assert!(!err.contains("data.bin"), "{err}");
}
