//! Real-binary CLI checks for `stamp.draft.prepare` and Wave-20 structured witness flags.

use fpline_verbs::wire::validate_ndjson;
use std::process::Command;

fn run_cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(args)
        .env("FPLINE_SOCKET", "/nonexistent/fpline-stamp-route.sock")
        .env("FPLINE_PEER_UID", "1000")
        .env_remove("FPLINE_CREDENTIAL_FILE")
        .env_remove("FPLINE_CREDENTIAL_ID")
        .env_remove("FPLINE_TOKEN")
        .output()
        .expect("spawn fpline binary")
}

#[test]
fn stamp_draft_prepare_refuses_missing_key_before_socket_connect() {
    let out = run_cli(&[
        "stamp", "draft", "prepare",
        "--rules-id", "p700-2025",
        "--policy-id", "pol-1",
        "--cut-unix-secs", "1790000000",
    ]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let env = validate_ndjson(&out.stdout).expect("valid refusal envelope");
    assert_eq!(env.verb(), "stamp.draft.prepare");
}

#[test]
fn witness_structured_json_flags_reject_wrong_shape_and_notes_collision() {
    let bad = run_cli(&[
        "tariff", "ceiling", "run",
        "--rollover-id", "rol-2025",
        "--reconcile-movement-ids-json", r#"{"not":"an-array"}"#,
    ]);
    assert_eq!(bad.status.code(), Some(2), "{bad:?}");

    let conflict = run_cli(&[
        "stamp", "draft", "prepare",
        "--notes-json", r#"["a"]"#,
        "--notes", "b",
        "--key", "fpline1:sho.local.1:stamp:C001060:p700-2025:FY2025:g0",
    ]);
    assert_eq!(conflict.status.code(), Some(2), "{conflict:?}");
}
