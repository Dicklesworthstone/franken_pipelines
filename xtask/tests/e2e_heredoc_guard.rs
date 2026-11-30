#![forbid(unsafe_code)]

//! Regression guard for R1: no `tests/e2e/` shell script may embed a heredoc
//! larger than 4 KB (`MAX_E2E_HEREDOC_BYTES = 4096`).
//!
//! GNU Bash 5.1–5.3 writes heredocs up to 64 KB synchronously into an anonymous
//! pipe before `exec`ing the child, which deadlocks intermittently on macOS
//! pipes (16 KB default / 8 KB under load). All e2e Python drivers must live
//! in sibling `tests/e2e/<name>.py` files invoked by path instead of heredocs.

mod common;

use std::path::Path;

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
