//! Generated source-discovery contract and real CLI argument routing.
use std::process::Command;
use fpline_verbs::wire::{Envelope, JsonValue, validate_ndjson};

fn call(words: &[&str], exit: i32) -> Envelope {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fpline"));
    command.args(words);
    for name in ["FPLINE_SOCKET", "FPLINE_PUBLIC_SNAPSHOT", "FPLINE_CREDENTIAL_FILE",
        "FPLINE_CREDENTIAL_ID", "FPLINE_TOKEN", "FPLINE_PEER_UID"] {
        command.env_remove(name);
    }
    let output = command.output().expect("run actual fpline");
    assert_eq!(output.status.code(), Some(exit), "{words:?}: {output:?}");
    validate_ndjson(&output.stdout).expect("one terminal envelope")
}

#[test]
fn source_discovery_schema_and_help_preserve_typed_facts_and_selection_proofs() {
    let reply = call(&["filing", "query", "--schema"], 0);
    let schema = &reply.data()["schema"];
    assert_eq!(schema.get("$id").and_then(JsonValue::as_str), Some("urn:fpline:filing.query:output:1"));
    let row = schema.get("$defs").unwrap().get("extractedFact").unwrap().get("properties").unwrap();
    for field in ["fact_id", "value", "raw_token", "issuer_vintage", "extraction", "selection", "decision_sources", "reconstruction_sources"] {
        assert!(row.get(field).is_some(), "missing {field}");
    }
    let help = call(&["filing", "query", "--help"], 0);
    let prose = help.data()["help"].as_str().unwrap();
    for flag in ["--source", "--read-mode", "--parser", "--parser-version", "--vintage-policy",
        "--decided-at-unix-secs", "--schedule", "--concept", "--cursor"] {
        assert!(prose.contains(flag), "missing {flag}");
    }
}

#[test]
fn source_discovery_arguments_reach_the_stopped_daemon_boundary() {
    let reply = call(&["filing", "query", "--source", "extracted", "--read-mode", "historical-public", "--parser", "ferc-xbrl",
        "--parser-version", "v1", "--vintage-policy", "as-originally-filed",
        "--decided-at-unix-secs", "1767225600", "--company-id", "C000118", "--limit", "20"], 4);
    assert_eq!(reply.refusal().unwrap().code(), 542);
}
