use fpline_verbs::StackSnapshot;
use fpline_verbs::wire::{Envelope, JsonValue, Mode, validate_ndjson};
use std::process::{Command, Output};

fn call(args: &[&str], status: i32) -> (Envelope, Output) {
    let output = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(args)
        .env_remove("FPLINE_SOCKET")
        .env_remove("FPLINE_CREDENTIAL_FILE")
        .env_remove("FPLINE_PUBLIC_SNAPSHOT")
        .env_remove("FPLINE_PEER_UID")
        .env_remove("FPLINE_CREDENTIAL_ID")
        .env_remove("FPLINE_TOKEN")
        .output()
        .unwrap();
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
fn bare_fpline_orientation_and_unified_272_refusal_robot_docs() {
    let (orient, _) = call(&[], 0);
    assert_eq!(orient.verb(), "world.show");
    assert_eq!(orient.data()["canonical_refusal_count"], JsonValue::unsigned(272));
    let JsonValue::Array(next_actions) = &orient.data()["next_actions"] else {
        panic!("missing next_actions in bare fpline orientation");
    };
    assert_eq!(next_actions.len(), 3);
    assert_eq!(next_actions.iter().map(|a| a.get("question_id").unwrap().as_str().unwrap())
        .collect::<Vec<_>>(), ["Q-AGENT-01", "Q-AGENT-06", "Q-CTRL-02"]);

    let (gate_schema, _) = call(&["gate", "list", "--schema"], 0);
    assert_eq!(gate_schema.verb(), "faceplate.schema");
    let (q_help, _) = call(&["question", "run", "--help"], 0);
    assert_eq!(q_help.verb(), "faceplate.help");
    for option in ["--year", "--company-id", "--report-year", "--as-of", "--milestone", "--feeds", "Q-DATA-01",
        "--opid", "--history-id", "--policy-id", "--cut-unix-secs", "--valid-at-unix-secs", "--disclosure-use-file", "Q-DATA-06",
        "--fact-id", "Q-DATA-02", "--subject", "--from", "--to", "Q-DATA-03", "C001060",
        "--system", "Q-DATA-04", "D-14"] {
        assert!(q_help.data()["help"].as_str().unwrap().contains(option), "{option}");
    }
    let (ob_schema, _) = call(&["obligation", "register", "--schema"], 0);
    assert_eq!(ob_schema.verb(), "faceplate.schema");
    let (exp_schema, _) = call(&["explain", "--schema"], 0);
    assert_eq!(exp_schema.verb(), "faceplate.schema");
    let (ori_schema, _) = call(&["orient", "show", "--schema"], 0);
    assert_eq!(ori_schema.verb(), "faceplate.schema");
    let (harv_help, _) = call(&["survey", "source", "harvest", "--help"], 0);
    assert_eq!(harv_help.verb(), "faceplate.help");
    let harv_help_text = harv_help.data()["help"].as_str().expect("help text");
    assert!(
        harv_help_text.contains("--stage-plan"),
        "survey source harvest --help must expose --stage-plan: {harv_help_text}"
    );
    let (grun_schema, _) = call(&["gate", "run", "--schema"], 0);
    assert_eq!(grun_schema.verb(), "faceplate.schema");
    let (grun_help, _) = call(&["gate", "run", "--help"], 0);
    assert_eq!(grun_help.verb(), "faceplate.help");
    let grun_help_text = grun_help.data()["help"].as_str().expect("gate run help text");
    assert!(
        grun_help_text.contains("--from-record"),
        "BD-097 AC #5: gate run --help must expose --from-record: {grun_help_text}"
    );
    // BD-102: hyphenated, shorthand, and aliased verbs must ALL resolve `--schema` and `--help` cleanly!
    for prefix in [
        &["tariff", "ceiling"][..],
        &["tariff", "ceiling", "run"][..],
        &["ratebase", "screen"][..],
        &["ratebase", "screen", "run"][..],
        &["ratebase", "screen", "record"][..],
        &["ratebase", "known-answer"][..],
        &["ratebase", "known-answer", "run"][..],
        &["anchor", "show"][..],
        &["world", "explain"][..],
    ] {
        let mut s_args = prefix.to_vec();
        s_args.push("--schema");
        let (sch, _) = call(&s_args, 0);
        assert_eq!(sch.verb(), "faceplate.schema", "failed --schema for {prefix:?}");
        let mut h_args = prefix.to_vec();
        h_args.push("--help");
        let (hlp, _) = call(&h_args, 0);
        assert_eq!(hlp.verb(), "faceplate.help", "failed --help for {prefix:?}");
    }

    let (docs, _) = call(&["robot-docs", "--verb", "gate.decision.register"], 0);
    let catalog = &docs.data()["catalog"];
    let JsonValue::Array(verbs) = catalog.get("verbs").unwrap() else { panic!("missing verbs") };
    assert_eq!(verbs.len(), 1);
    assert_eq!(verbs[0].get("mcp_cluster"), Some(&JsonValue::Null));
    let JsonValue::Array(refusals) = verbs[0].get("refusals").unwrap() else { panic!("missing refusals") };
    assert!(refusals.len() >= 7, "gate.decision.register must expose its canonical refusals");
    assert!(refusals.iter().any(|r| r.get("code") == Some(&JsonValue::unsigned(560))));

    // Wave-6/7 A-#4 & A-#15: FPLINE_PUBLIC_SNAPSHOT must NOT suppress invalid FPLINE_PEER_UID on live verbs,
    // empty FPLINE_PUBLIC_SNAPSHOT, or when FPLINE_SOCKET is also set on anchor show!
    let bad_uid_out = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["stack", "verify"])
        .env_remove("FPLINE_SOCKET")
        .env_remove("FPLINE_CREDENTIAL_FILE")
        .env("FPLINE_PUBLIC_SNAPSHOT", "/nonexistent/snapshot.json")
        .env("FPLINE_PEER_UID", "4294967295")
        .output()
        .unwrap();
    assert_eq!(bad_uid_out.status.code(), Some(2), "invalid FPLINE_PEER_UID must fail on stack verify even when FPLINE_PUBLIC_SNAPSHOT is set");
    let _ = validate_ndjson(&bad_uid_out.stdout).unwrap();
    assert!(!String::from_utf8_lossy(&bad_uid_out.stdout).contains("4294967295"));
    let empty_snap = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["anchor", "show"])
        .env_remove("FPLINE_SOCKET")
        .env_remove("FPLINE_CREDENTIAL_FILE")
        .env("FPLINE_PUBLIC_SNAPSHOT", "")
        .env("FPLINE_PEER_UID", "4294967295")
        .output()
        .unwrap();
    assert_eq!(empty_snap.status.code(), Some(2), "empty FPLINE_PUBLIC_SNAPSHOT must not bypass FPLINE_PEER_UID");
    let _ = validate_ndjson(&empty_snap.stdout).unwrap();
    let sock_and_snap = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["anchor", "show"])
        .env_remove("FPLINE_CREDENTIAL_FILE")
        .env("FPLINE_PUBLIC_SNAPSHOT", "/tmp/nonexistent_pub_snap.json")
        .env("FPLINE_SOCKET", "/tmp/nonexistent_fpline.sock")
        .env("FPLINE_PEER_UID", "4294967295")
        .output()
        .unwrap();
    assert_eq!(sock_and_snap.status.code(), Some(2), "FPLINE_SOCKET + FPLINE_PUBLIC_SNAPSHOT must validate FPLINE_PEER_UID");
    let _ = validate_ndjson(&sock_and_snap.stdout).unwrap();

    // Wave-7: lane show catalog schema + help work offline.
    let (ls_sch, _) = call(&["lane", "show", "--schema"], 0);
    assert_eq!(ls_sch.verb(), "faceplate.schema");
    let (ls_hlp, _) = call(&["lane", "show", "--help"], 0);
    assert_eq!(ls_hlp.verb(), "faceplate.help");

    // Wave-12: gate run schema includes GATE-CORE-12 and --help exposes policies/items; invalid --policies-json refuses exit 2.
    let (gr_sch, gr_out) = call(&["gate", "run", "--schema"], 0);
    assert_eq!(gr_sch.verb(), "faceplate.schema");
    assert!(String::from_utf8_lossy(&gr_out.stdout).contains("GATE-CORE-12"), "missing GATE-CORE-12 in schema");
    let (gr_hlp, gr_hout) = call(&["gate", "run", "--help"], 0);
    assert_eq!(gr_hlp.verb(), "faceplate.help");
    let gr_hraw = String::from_utf8_lossy(&gr_hout.stdout);
    assert!(gr_hraw.contains("GATE-CORE-12") && gr_hraw.contains("policies") && gr_hraw.contains("items"), "missing GATE-CORE-12 help args: {gr_hraw}");
    let bad_pol = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["gate", "run", "GATE-CORE-12", "--policies-json", "{}"])
        .env_remove("FPLINE_SOCKET")
        .env_remove("FPLINE_CREDENTIAL_FILE")
        .env_remove("FPLINE_PEER_UID")
        .env_remove("FPLINE_PUBLIC_SNAPSHOT")
        .output()
        .unwrap();
    assert_eq!(bad_pol.status.code(), Some(2), "non-array --policies-json must refuse exit 2");
    let _ = validate_ndjson(&bad_pol.stdout).unwrap();
    // Wave-13 W12-SD-1/W12-SD-3: valid --policies-json / --items-json MUST parse and reach F1 exit 4 (not exit 2 unknown flag!),
    // and robot-docs input_schema must type policies/items as "array".
    let (ok_c12_f1, _) = call(&["gate", "run", "GATE-CORE-12", "--policies-json", "[]", "--items-json", "[]"], 4);
    assert_eq!(ok_c12_f1.verb(), "gate.run");
    let (_, gr_docs) = call(&["robot-docs", "--verb", "gate.run"], 0);
    let gr_ds = String::from_utf8_lossy(&gr_docs.stdout);
    assert!(gr_ds.contains("\"policies\":{\"description\":") && gr_ds.contains("\"items\":{\"description\":") || (gr_ds.contains("\"policies\"") && gr_ds.contains("\"type\":\"array\"")), "missing array input_schema for gate.run: {gr_ds}");
    let gr_doc_val = fpline_verbs::wire::json::parse(&gr_docs.stdout).unwrap();
    let cat_str = gr_doc_val.get("data").and_then(|d| d.get("catalog")).unwrap();
    let verbs = cat_str.get("verbs").and_then(|v| match v { JsonValue::Array(a) => Some(a), _ => None }).unwrap();
    let props = verbs[0].get("input_schema").and_then(|s| s.get("properties")).unwrap();
    assert_eq!(props.get("policies").and_then(|p| p.get("type")).and_then(|t| t.as_str()), Some("array"));
    assert_eq!(props.get("items").and_then(|p| p.get("type")).and_then(|t| t.as_str()), Some("array"));
    // Wave-13: canonical M0 verb `replay verify` works offline for --schema / --help and exits 4 without daemon.
    let (rv_sch, _) = call(&["replay", "verify", "--schema"], 0);
    assert_eq!(rv_sch.verb(), "faceplate.schema");
    let (rv_f1, _) = call(&["replay", "verify", "--anchor", "anc_0000000000000001"], 4);
    assert_eq!(rv_f1.verb(), "replay.verify");
}

#[test]
fn daemon_command_discovery_uses_the_installed_catalog_without_credentials() {
    for (path, verb, option) in [
        (&["forecast", "show"][..], "forecast.show", "--as-of"),
        (&["explain"][..], "explain.id", "--as-of"),
        (&["filing", "query"][..], "filing.query", "--cursor"),
        (&["survey", "coverage", "show"][..], "survey.coverage.show", "--company-id"),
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

#[test]
fn coverage_accepts_exact_selectors_and_rejects_caller_supplied_results() {
    let root = ["survey", "coverage", "show"];
    for args in [
        &["main"][..],
        &["main", "--company-id", "C001060", "--year", "2025", "--as-of", "anc_0000000000000001"],
    ] {
        let (reply, _) = call(&[&root[..], args].concat(), 4);
        assert_eq!(reply.refusal().unwrap().code(), 542);
    }
    for args in [
        &[][..], &["main", "second"], &["main", "--as-of", "latest"],
        &["main", "--company-id", "1060"], &["main", "--year", "2025", "--year", "2026"],
        &["main", "--year", "1899"], &["main", "--heat-basis", "daily"],
        &["main", "--qualified"], &["main", "--idempotency-key", "write"],
    ] {
        call(&[&root[..], args].concat(), 2);
    }
}
