//! Actual CLI parsing and discovery boundaries; no substitute service is used.
//! Service suffix/cursor semantics are exercised by fpline-service's dispatch tests.

use std::process::Command;
use fpline_verbs::wire::{Envelope, JsonValue, validate_ndjson};

fn call(args: &[&str], exit: i32) -> Envelope {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fpline"));
    command.args(args);
    for name in [
        "FPLINE_SOCKET", "FPLINE_PUBLIC_SNAPSHOT", "FPLINE_CREDENTIAL_FILE",
        "FPLINE_CREDENTIAL_ID", "FPLINE_TOKEN", "FPLINE_PEER_UID",
    ] {
        command.env_remove(name);
    }
    let output = command.output().expect("run the actual fpline binary");
    assert_eq!(output.status.code(), Some(exit), "{args:?}: {output:?}");
    assert_eq!(output.stdout.iter().filter(|byte| **byte == b'\n').count(), 1);
    validate_ndjson(&output.stdout).expect("one valid FMT-ENV-1 terminal envelope")
}

#[test]
fn diff_schema_and_help_describe_the_executable_paging_surface() {
    let reply = call(&["anchor", "diff", "--schema"], 0);
    let schema = &reply.data()["schema"];
    assert_eq!(schema.get("$id").and_then(JsonValue::as_str), Some("urn:fpline:anchor.diff:output:1"));
    let properties = schema.get("properties").unwrap();
    for field in ["from_anchor", "to_anchor", "from_cut", "to_cut", "delta_count",
        "seen_delta_count", "counts", "entries", "complete", "next_cursor"] {
        assert!(properties.get(field).is_some(), "missing output field {field}");
    }
    assert_eq!(properties.get("entries").unwrap().get("maxItems"), Some(&JsonValue::unsigned(100)));
    let delta = schema.get("$defs").unwrap().get("delta").unwrap();
    let fields = delta.get("properties").unwrap();
    for name in ["issuer_vintage", "source_key", "company_id", "raw_sha256"] {
        assert!(fields.get(name).is_some(), "missing filing field {name}");
    }
    assert!(fields.get("raw_token").is_none());
    assert_eq!(delta.get("additionalProperties"), Some(&JsonValue::Bool(false)));
    let Some(JsonValue::Array(contexts)) = fields.get("context").unwrap().get("enum") else {
        panic!("missing contexts");
    };
    for name in ["CELL-SRC", "CELL-FIL", "CELL-MEAS", "CELL-EP"] {
        assert!(contexts.iter().any(|v| v.as_str() == Some(name)));
    }
    let help = call(&["anchor", "diff", "--help"], 0);
    let prose = help.data()["help"].as_str().unwrap();
    for option in ["--from", "--to", "--subject", "--kind", "--limit", "--cursor"] {
        assert!(prose.contains(option), "missing CLI option {option}");
    }
}

#[test]
fn valid_diff_paging_options_reach_the_actual_stopped_daemon_boundary() {
    for words in [
        vec!["anchor", "diff", "--from", "anc_0000000000000001"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001",
            "--kind", "CELL-SRC,CELL-FIL", "--subject", "C001060"],
        vec!["question", "run", "Q-DATA-03", "--subject", "ferc.ecollection",
            "--from", "anc_0000000000000001", "--to", "latest"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--to", "latest",
            "--subject", "fact-a", "--kind", "filing_fact", "--limit", "7", "--cursor", "opaque-continuation"],
        vec!["anchor", "diff", "--from=anc_0000000000000001", "--to=anc_0000000000000002",
            "--subject=fact-a", "--kind=filing_fact", "--limit=100", "--cursor=opaque-continuation"],
    ] {
        let reply = call(&words, 4);
        assert_eq!(reply.refusal().unwrap().code(), 542);
    }
}

#[test]
fn malformed_diff_options_fail_before_daemon_contact() {
    for words in [
        vec!["anchor", "diff"],
        vec!["anchor", "diff", "--from", "anc_bad"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--to", "anc_bad"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--limit", "0"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--limit", "101"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--limit", "1.5"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--limit", "2", "--limit=3"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--from=anc_0000000000000002"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--cursor"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--cursor="],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--context", "CELL-FIL"],
        vec!["anchor", "diff", "--from", "anc_0000000000000001", "--idempotency-key", "unused"],
    ] {
        call(&words, 2);
    }
    let too_long = "x".repeat(16 * 1024 + 1);
    call(&["anchor", "diff", "--from", "anc_0000000000000001", "--cursor", &too_long], 2);
}
