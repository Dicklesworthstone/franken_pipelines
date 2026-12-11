use fpline_verbs::StackSnapshot;
use fpline_verbs::wire::{Envelope, JsonValue, Mode, validate_ndjson};
use std::process::{Command, Output};

fn call(args: &[&str], status: i32) -> (Envelope, Output) {
    let output = Command::new(env!("CARGO_BIN_EXE_fpline")).args(args).output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert_eq!(output.stdout.iter().filter(|b| **b == b'\n').count(), 1);
    (validate_ndjson(&output.stdout).unwrap(), output)
}

#[test]
fn installed_read_lists_or_selects_exact_public_rows() {
    let (all, output) = call(&["stack", "show"], 0);
    assert!(output.stderr.is_empty());
    assert_eq!(all.verb(), "stack.show");
    let JsonValue::Array(rows) = &all.data()["rows"] else { panic!("missing rows") };
    assert!(rows.len() >= 4);
    let ids: Vec<_> = rows.iter().map(|row| row.get("id").unwrap().as_str().unwrap()).collect();
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
    let (one, human) = call(&["stack", "show", "--row", "FD-FSQL-00", "--human"], 0);
    assert!(String::from_utf8(human.stderr).unwrap().contains("FD-FSQL-00"));
    let JsonValue::Array(selected) = &one.data()["rows"] else { panic!("missing row") };
    assert_eq!(selected.as_slice(), &[rows[ids.iter().position(|id| *id == "FD-FSQL-00").unwrap()].clone()]);
    assert_eq!(selected[0].get("name").unwrap().as_str(), Some("fsqlite"));
    assert_eq!(one.data()["snapshot_blake3"], all.data()["snapshot_blake3"]);
    assert_eq!(all.data()["stale"], JsonValue::Bool(true));
    assert_eq!(all.data()["access_record_written"], JsonValue::Bool(false));
    assert_eq!(all.anchor(), None);
    assert_eq!(output.stdout, call(&["--json", "stack", "show"], 0).1.stdout);
}

#[test]
fn stack_show_cli_and_in_process_transport_agree() {
    let snapshot = StackSnapshot::embedded().unwrap();
    for (args, row) in [
        (&["--json", "stack", "show"][..], None),
        (&["--json", "stack", "show", "--row", "FD-FSQL-00"][..], Some("FD-FSQL-00")),
    ] {
        let (cli, output) = call(args, 0);
        let reply = Envelope::result("stack.show", None, Mode::Shadow, snapshot.show(row).unwrap()).unwrap();
        let wire = reply.encode_line().unwrap();
        assert_eq!(validate_ndjson(&wire).unwrap(), cli);
        assert_eq!(wire, output.stdout);
    }
}

#[test]
fn discovery_and_schema_describe_only_installed_handlers() {
    let (docs, _) = call(&["robot-docs", "--verb", "stack.show"], 0);
    let catalog = &docs.data()["catalog"];
    let JsonValue::Array(verbs) = catalog.get("verbs").unwrap() else { panic!("missing verbs") };
    assert_eq!(verbs.len(), 1);
    let (schema, _) = call(&["stack", "show", "--schema"], 0);
    assert_eq!(verbs[0].get("output_schema"), Some(&schema.data()["schema"]));
    let (_, help) = call(&["stack", "show", "--help", "--human"], 0);
    assert!(String::from_utf8(help.stderr).unwrap().contains("--row"));
}

#[test]
fn malformed_or_uninstalled_invocations_never_echo_user_arguments() {
    for args in [
        vec!["stack", "show", "--row", "private-canary"],
        vec!["stack", "show", "--", "--human"],
        vec!["stack", "show", "--json", "--human"],
        vec!["effect", "release", "private-canary"],
        vec!["robot-docs", "--verb", "stack.show", "private-canary"],
    ] {
        let (diagnostic, output) = call(&args, 2);
        assert_eq!(diagnostic.verb(), "faceplate.diagnostic");
        assert!(!String::from_utf8(output.stdout).unwrap().contains("private-canary"));
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn daemon_command_discovery_uses_the_installed_catalog_without_credentials() {
    for (path, verb, option) in [
        (&["forecast", "show"][..], "forecast.show", "--as-of"),
        (&["explain"][..], "explain.id", "--as-of"),
        (&["filing", "query"][..], "filing.query", "--cursor"),
        (&["ratebase", "known-answer", "run"][..], "ratebase.known-answer.run", "--oracle"),
        (&["ratebase", "screen", "register"][..], "ratebase.screen.register", "--company-id"),
    ] {
        let (docs, _) = call(&["robot-docs", "--verb", verb], 0);
        let JsonValue::Array(rows) = docs.data()["catalog"].get("verbs").unwrap() else {
            panic!("missing catalog rows")
        };
        for flag in ["--schema", "--help"] {
            let output = Command::new(env!("CARGO_BIN_EXE_fpline"))
                .args(path).arg(flag)
                .env("FPLINE_CREDENTIAL_FILE", "/nonexistent/discovery-credential")
                .env("FPLINE_SOCKET", "/nonexistent/discovery-socket")
                .output().unwrap();
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            let reply = validate_ndjson(&output.stdout).unwrap();
            if flag == "--schema" {
                assert_eq!(rows[0].get("output_schema"), Some(&reply.data()["schema"]));
            } else {
                assert!(reply.data()["help"].as_str().unwrap().contains(option));
            }
        }
    }
    call(&["forecast.show", "--schema"], 2);
    call(&["forecast", "show", "unexpected", "--schema"], 2);
}
