//! Tests for `fpline` daemon transport, §39.11 F1 stopped-daemon exit 4, and Public snapshot fallback (BD-045).

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_verbs::wire::{JsonValue, validate_ndjson};

#[test]
fn stopped_daemon_refuses_reads_and_writes_with_exit_4_and_valid_envelope() {
    for args in [
        vec!["doctor"],
        vec!["log", "show", "--context", "CELL-FIL"],
        vec!["filing", "query"],
        vec!["filing", "get", "ff_001", "--as-of", "anc_0000000000000001", "--vintage", "1"],
        vec!["tariff", "cos", "run", "--cid", "C001060", "--year", "2025", "--rules", "p700-v1", "--vintage", "latest-at-cut"],
        vec!["filing", "ingest", "--fact-id", "f1", "--amount-mantissa", "100"],
        vec!["open", "list", "--owner", "--blocking", "M0", "--as-of-date", "2026-12-03"],
        vec!["open", "show", "OPEN-EBB-HARVEST", "--as-of", "anc_0000000000000001"],
        vec!["forecast", "show", "fc_0123456789abcdef", "--as-of", "anc_0000000000000001"],
        vec![
            "forecast", "resolve", "fc_0123456789abcdef", "--correction", "uncounted",
            "--reason", "Earlier matching disclosure", "--evidence-locator", "cas:source-disclosure",
            "--evidence-hex", "0001ff", "--expect-predecessor",
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "--key", "fpline1:sho.local.1:fc:fc_0123456789abcdef:correction:proof1:g0",
        ],
        vec![
            "open",
            "resolve",
            "OPEN-001",
            "--decision",
            "Permit M0 roster",
            "--gates-rerun",
            "GATE-OPEN-01",
        ],
        vec!["ratebase", "screen", "run", "--recipe", "ror_interval", "--metric", "return_on_rate_base", "--record-screen"],
        vec!["ratebase", "known-answer", "run", "KA-RB-02", "--oracle", "ferc-july-2026", "--index-year", "2026"],
        vec!["repair", "prepare", "--context", "CELL-FIL"],
        vec!["cert", "show", "--cert-id", "cert_001"],
        vec!["explain", "FPLINE-REF-381"],
        vec!["packet", "prepare", "--kind", "ratebase"],
        vec![
            "ratebase",
            "pct",
            "--prior-rate-units",
            "10000",
            "--proposed-rate-units",
            "11500",
        ],
        vec![
            "ratebase",
            "kahn",
            "--ppi-base",
            "200",
            "--ppi-end",
            "220",
            "--rows-json",
            "[]",
        ],
        vec![
            "forecast",
            "register",
            "--question-id",
            "Q1",
            "--law-kind",
            "interval",
            "--lower",
            "90",
            "--upper",
            "110",
            "--alpha",
            "0.2",
        ],
        vec![
            "tariff",
            "ceiling",
            "run",
            "--movement",
            "movement-epping-2025",
            "--index-year",
            "2025",
        ],
        vec![
            "crosswalk",
            "normalize",
            "--name",
            "Alliance Pipeline L.P.",
            "--scheme",
            "ferc_cid",
            "--identifier",
            "C000118",
        ],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_fpline"))
            .args(&args)
            .env_remove("FPLINE_SOCKET")
            .env_remove("FPLINE_PUBLIC_SNAPSHOT")
            .output()
            .expect("spawn fpline");
        assert_eq!(
            out.status.code(),
            Some(4),
            "expected F1 exit 4 for {args:?}, got {:?}",
            out
        );
        assert_eq!(out.stdout.iter().filter(|b| **b == b'\n').count(), 1);
        let env = validate_ndjson(&out.stdout).expect("schema-valid FMT-ENV-1 terminal line");
        let refusal = env.refusal().expect("refusal payload");
        assert_eq!(refusal.code(), 542);
    }
}

#[test]
fn stopped_daemon_serves_pre_exported_f1_public_snapshot_marked_stale() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let snap = std::env::temp_dir().join(format!("fpline-f1-snap-{nanos}.json"));
    fs::write(
        &snap,
        br#"{"anchor":"anc_0000000000000007","lane":"public","stale":true,"projection_backend":"segments-only"}"#,
    )
    .expect("write snapshot");

    let out = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["anchor", "show", "--public-snapshot"])
        .arg(&snap)
        .env_remove("FPLINE_SOCKET")
        .output()
        .expect("spawn fpline");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let env = validate_ndjson(&out.stdout).expect("valid FMT-ENV-1 envelope");
    assert_eq!(env.anchor(), Some("anc_0000000000000007"));
    assert_eq!(env.data()["stale"], JsonValue::Bool(true));
    assert_eq!(env.data()["served_offline_f1"], JsonValue::Bool(true));
}

#[test]
fn stopped_daemon_never_serves_a_forecast_opening_from_a_public_snapshot() {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let snapshot = std::env::temp_dir().join(format!("fpline-f1-forecast-{}-{nanos}.json", std::process::id()));
    fs::write(
        &snapshot,
        br#"{"anchor":"anc_0000000000000007","lane":"public","projection_backend":"segments-only","private_canary":"forecast-opening-must-not-leak"}"#,
    ).expect("write fixture snapshot");

    let output = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["forecast", "show", "fc_0123456789abcdef", "--public-snapshot"])
        .arg(&snapshot)
        .env_remove("FPLINE_SOCKET")
        .env_remove("FPLINE_CREDENTIAL_FILE")
        .output()
        .expect("spawn forecast show with stopped daemon");
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    let envelope = validate_ndjson(&output.stdout).expect("valid F1 refusal");
    assert_eq!(envelope.verb(), "forecast.show");
    assert_eq!(envelope.refusal().expect("refused").code(), 542);
    assert!(!String::from_utf8(output.stdout).unwrap().contains("forecast-opening-must-not-leak"));
}

#[test]
fn f1_public_snapshot_rejects_non_regular_files_and_invalid_fields() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fpline-f1-dir-{nanos}"));
    fs::create_dir_all(&dir).expect("create dir");

    // Directory path (non-regular file) MUST be rejected with exit 4!
    let out_dir = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["anchor", "show", "--public-snapshot"])
        .arg(&dir)
        .env_remove("FPLINE_SOCKET")
        .output()
        .expect("spawn fpline with dir snapshot");
    assert_eq!(out_dir.status.code(), Some(4));

    // Missing projection_backend or operator lane or bad anchor prefix MUST be rejected with exit 4!
    for (label, body) in [
        (
            "op_lane",
            br#"{"anchor":"anc_0000000000000007","lane":"operator","stale":true,"projection_backend":"segments-only"}"#.as_slice(),
        ),
        (
            "bad_anchor",
            br#"{"anchor":"not_an_anchor","lane":"public","stale":true,"projection_backend":"segments-only"}"#.as_slice(),
        ),
        (
            "missing_backend",
            br#"{"anchor":"anc_0000000000000007","lane":"public","stale":true}"#.as_slice(),
        ),
    ] {
        let p = dir.join(format!("{label}.json"));
        fs::write(&p, body).expect("write bad snapshot");
        let out = Command::new(env!("CARGO_BIN_EXE_fpline"))
            .args(["anchor", "show", "--public-snapshot"])
            .arg(&p)
            .env_remove("FPLINE_SOCKET")
            .output()
            .expect("spawn fpline bad snapshot");
        assert_eq!(
            out.status.code(),
            Some(4),
            "bad snapshot `{label}` must refuse exit 4: {out:?}"
        );
    }
}

#[test]
fn truncated_or_invalid_daemon_reply_returns_505_indeterminate_exit_9() {
    use fpline_verbs::wire::{Envelope, Mode, json};
    let terminal = |verb: &str| {
        let env = Envelope::result(verb, None, Mode::Shadow, Default::default()).unwrap();
        let mut bytes = json::encode(&JsonValue::Object([
            ("exit".into(), JsonValue::unsigned(0)),
            ("envelope".into(), env.to_value().unwrap()),
            ("human".into(), JsonValue::string("wrong-reply-canary")),
        ].into_iter().collect())).unwrap();
        bytes.push(b'\n');
        bytes
    };
    let doctor = terminal("doctor.run");
    let packet = terminal("packet.prepare");
    for (label, wire_reply, write) in [
        ("unterminated_eof", br#"{"exit":0,"envelope":{"not_complete":true}"#.to_vec(), false),
        ("invalid_schema_envelope", b"{\"exit\":0,\"envelope\":{\"bad\":\"schema\"}}\n".to_vec(), false),
        ("wrong_verb", terminal("anchor.show"), false),
        ("two_terminals", doctor.repeat(2), false),
        ("trailing_bytes", [doctor.as_slice(), b"trailing"].concat(), false),
        ("empty_second_line", [doctor.as_slice(), b"\n"].concat(), false),
        ("read_instead_of_write", doctor, true),
        ("duplicate_write_reply", packet.repeat(2), true),
        ("lost_write_ack", Vec::new(), true),
    ] {
        let mut random = [0u8; 8];
        fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut random))
            .expect("random suffix");
        let sock_dir = PathBuf::from(format!("/tmp/fpl-cli-{:016x}", u64::from_ne_bytes(random)));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&sock_dir)
            .expect("create socket dir");
        let sock_path = sock_dir.join("mock.sock");
        let listener = UnixListener::bind(&sock_path).expect("bind mock socket");
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept client");
            let mut req_line = String::new();
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let _ = reader.read_line(&mut req_line);
            let _ = stream.write_all(&wire_reply);
            let _ = stream.flush();
            req_line
        });

        let key = "fpline1:sho.local.1:packet:CELL-DEC:report:NT:g0";
        let words: &[&str] = if write {
            &["packet", "prepare", "--kind", "ratebase", "--key", key]
        } else { &["doctor"] };
        let out = Command::new(env!("CARGO_BIN_EXE_fpline"))
            .args(words)
            .arg("--human")
            .env("FPLINE_SOCKET", &sock_path)
            .env_remove("FPLINE_CREDENTIAL_FILE")
            .env_remove("FPLINE_PEER_UID")
            .output()
            .expect("spawn fpline against mock socket");
        // Wake mock listener if fpline exited before connecting so join never hangs.
        let _ = std::os::unix::net::UnixStream::connect(&sock_path);
        let request = server.join().unwrap();
        let request = json::parse(request.trim_end().as_bytes()).expect("client sent its request");
        let expected = if write { "packet.prepare" } else { "doctor.run" };
        assert_eq!(request.get("verb"), Some(&JsonValue::string(expected)));
        if write {
            assert_eq!(request.get("idempotency_key"), Some(&JsonValue::string(key)));
            assert!(String::from_utf8_lossy(&out.stderr).contains("same key and body"));
        }
        for channel in [&out.stdout, &out.stderr] {
            assert!(!String::from_utf8_lossy(channel).contains("wrong-reply-canary"), "{label}");
        }
        let _ = fs::remove_file(&sock_path);
        let _ = fs::remove_dir(&sock_dir);

        assert_eq!(
            out.status.code(),
            Some(9),
            "case `{label}` must return exit 9 (505 Indeterminate), got: {out:?}"
        );
        let env = validate_ndjson(&out.stdout).expect("schema-valid FMT-ENV-1 505 envelope");
        assert_eq!(env.verb(), expected);
        assert_eq!(env.refusal().expect("refusal").code(), 505);
    }
}

#[test]
fn robot_docs_publishes_installed_m0_ratebase_and_open_verbs() {
    let out = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["robot-docs"])
        .output()
        .expect("spawn fpline robot-docs");
    assert_eq!(out.status.code(), Some(0), "robot-docs failed: {out:?}");
    let env = validate_ndjson(&out.stdout).expect("valid FMT-ENV-1");
    let Some(JsonValue::Array(verbs)) = env.data()["catalog"].get("verbs") else {
        panic!("expected verbs array");
    };
    let ids: Vec<&str> = verbs
        .iter()
        .filter_map(|v| v.get("id").and_then(JsonValue::as_str))
        .collect();
    for expected in [
        "stack.show",
        "filing.get",
        "tariff.ceiling.run",
        "tariff.cos.run",
        "ratebase.screen.run",
        "ratebase.screen.register",
        "ratebase.known-answer.run",
        "packet.prepare",
        "open.list",
        "open.show",
        "open.resolve",
        "repair.run",
    ] {
        assert!(ids.contains(&expected), "robot-docs catalog missing {expected}: {ids:?}");
    }
    let row = |id| verbs.iter().find(|verb| verb.get("id").and_then(JsonValue::as_str) == Some(id)).unwrap();
    let compute = row("ratebase.screen.run");
    assert_eq!(compute.get("class"), Some(&JsonValue::string("compute")));
    assert_eq!(compute.get("effect"), Some(&JsonValue::string("none")));
    assert_eq!(compute.get("key_family"), Some(&JsonValue::Null));
    let cos = row("tariff.cos.run");
    assert_eq!(cos.get("class"), Some(&JsonValue::string("compute")));
    assert_eq!(cos.get("effect"), Some(&JsonValue::string("none")));
    assert_eq!(cos.get("mcp_cluster"), Some(&JsonValue::string("tariff")));
    let record = row("ratebase.screen.register");
    assert_eq!(record.get("class"), Some(&JsonValue::string("record")));
    assert_eq!(record.get("effect"), Some(&JsonValue::string("record")));
    assert_eq!(record.get("key_family"), Some(&JsonValue::string("rsc")));
    for verb in [compute, record] {
        let properties = verb.get("input_schema").unwrap().get("properties").unwrap();
        for expected in ["company_id", "year", "as_of", "vintage", "allow_older_cut", "rank"] {
            assert!(properties.get(expected).is_some(), "source return selector absent from generated catalog");
        }
        assert!(properties.get("comparison_median").is_none(), "a caller median cannot appoint the population");
    }
    for (verb, code, exit, title) in [
        (cos, 208, 3, "AvailabilityLookahead"),
        (cos, 221, 3, "VintageUnspecified"),
        (cos, 270, 3, "FilingIncomplete"),
        (compute, 221, 3, "VintageUnspecified"),
        (compute, 270, 3, "FilingIncomplete"),
        (compute, 271, 3, "RankRefused"),
        (record, 221, 3, "VintageUnspecified"),
        (record, 270, 3, "FilingIncomplete"),
        (record, 271, 3, "RankRefused"),
        (record, 561, 6, "StaleAnchor"),
        (row("packet.prepare"), 561, 6, "StaleAnchor"),
    ] {
        let Some(JsonValue::Array(refusals)) = verb.get("refusals") else {
            panic!("expected refusal metadata");
        };
        let refusal = refusals.iter().find(|value| value.get("code") == Some(&JsonValue::unsigned(code)))
            .expect("missing published refusal");
        assert_eq!(refusal.get("exit"), Some(&JsonValue::unsigned(exit)));
        assert_eq!(refusal.get("title"), Some(&JsonValue::string(title)));
    }

    // Ratebase keeps six tools, packet.prepare + packet.check share the packet cluster,
    // repair.prepare + repair.check share the repair cluster, and tariff.cos.run has tariff
    // so every MCP cluster stays within the seven-tool cap (BD-116 IW-10).
    let rb_out = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["robot-docs", "--cluster", "ratebase"])
        .output()
        .expect("spawn fpline robot-docs --cluster ratebase");
    assert_eq!(rb_out.status.code(), Some(0));
    let rb_env = validate_ndjson(&rb_out.stdout).expect("valid FMT-ENV-1");
    let Some(JsonValue::Array(rb_verbs)) = rb_env.data()["catalog"].get("verbs") else {
        panic!("expected ratebase verbs array");
    };
    let ratebase_ids = rb_verbs.iter().map(|verb| verb.get("id").and_then(JsonValue::as_str).unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ratebase_ids, std::collections::BTreeSet::from([
        "filing.get", "filing.query", "tariff.ceiling.run", "ratebase.screen.run",
        "ratebase.screen.register", "ratebase.known-answer.run",
    ]));
    for (cluster, expected) in [
        ("packet", ["packet.prepare", "packet.check"]),
        ("repair", ["repair.prepare", "repair.check"]),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_fpline"))
            .args(["robot-docs", "--cluster", cluster])
            .output()
            .expect("spawn robot-docs cluster");
        assert_eq!(out.status.code(), Some(0));
        let env = validate_ndjson(&out.stdout).expect("valid FMT-ENV-1");
        let Some(JsonValue::Array(vs)) = env.data()["catalog"].get("verbs") else { panic!("verbs array"); };
        let ids: std::collections::BTreeSet<_> = vs.iter().map(|v| v.get("id").and_then(JsonValue::as_str).unwrap()).collect();
        assert_eq!(ids, std::collections::BTreeSet::from(expected));
    }
}

#[test]
fn forecast_discovery_exposes_cut_reads_and_keyed_append_only_corrections() {
    let output = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["robot-docs", "--noun", "forecast"])
        .output()
        .expect("spawn forecast discovery");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let envelope = validate_ndjson(&output.stdout).expect("valid discovery envelope");
    let Some(JsonValue::Array(verbs)) = envelope.data()["catalog"].get("verbs") else {
        panic!("expected forecast verb catalog");
    };
    assert_eq!(verbs.len(), 4);
    let row = |id| verbs.iter().find(|verb| verb.get("id").and_then(JsonValue::as_str) == Some(id))
        .expect("missing forecast verb");
    let receipt_record = row("forecast.receipt.record");
    assert_eq!(receipt_record.get("class"), Some(&JsonValue::string("record")));
    assert_eq!(receipt_record.get("effect"), Some(&JsonValue::string("record")));
    assert_eq!(receipt_record.get("key_family"), Some(&JsonValue::string("fc")));
    let show = row("forecast.show");
    assert_eq!(show.get("class"), Some(&JsonValue::string("read")));
    assert_eq!(show.get("effect"), Some(&JsonValue::string("none")));
    assert_eq!(show.get("key_family"), Some(&JsonValue::Null));
    let show_input = show.get("input_schema").unwrap();
    assert_eq!(show_input.get("required"), Some(&JsonValue::Array(vec![JsonValue::string("registration_id")])));
    let show_properties = show_input.get("properties").unwrap();
    assert!(show_properties.get("as_of").is_some());
    assert!(show_properties.get("key").is_none());
    assert_eq!(
        show_properties.get("registration_id").unwrap().get("x-fpline-cli").unwrap().get("position"),
        Some(&JsonValue::unsigned(0)),
    );
    let show_output = show.get("output_schema").unwrap().get("properties").unwrap();
    for field in ["opening", "original_resolution", "corrections", "disposition", "proof_digest", "cell_fcst_seq"] {
        assert!(show_output.get(field).is_some(), "missing forecast history field");
    }
    assert!(show_properties.get("verify").is_some());
    assert_eq!(show_output.get("receipt_authentication").unwrap().get("enum"), Some(&JsonValue::Array(vec![
        JsonValue::string("not_verified"),
        JsonValue::string("timing_verified"),
        JsonValue::string("independently_verified"),
    ])));
    let output = show.get("output_schema").unwrap();
    let verified = output.get("then").unwrap();
    let Some(JsonValue::Array(proofs)) = verified.get("required") else { panic!("missing verified evidence contract"); };
    for field in ["history_tip", "disclosure_proof_digest", "observation_source_digest", "resolved_vintage"] {
        assert!(proofs.contains(&JsonValue::string(field)));
    }
    for (branch, eligible) in [(output.get("else"), false), (verified.get("else"), false), (verified.get("then"), true)] {
        let rule = branch.unwrap().get("properties").unwrap().get("counted_eligible").unwrap();
        assert_eq!(rule.get("const"), Some(&JsonValue::Bool(eligible)));
    }

    let resolve = row("forecast.resolve");
    assert_eq!(resolve.get("class"), Some(&JsonValue::string("record")));
    assert_eq!(resolve.get("effect"), Some(&JsonValue::string("record")));
    assert_eq!(resolve.get("key_family"), Some(&JsonValue::string("fc")));
    let resolve_input = resolve.get("input_schema").unwrap();
    let Some(JsonValue::Array(required)) = resolve_input.get("required") else {
        panic!("expected required forecast arguments");
    };
    assert!(required.contains(&JsonValue::string("registration_id")));
    assert!(required.contains(&JsonValue::string("key")));
    let properties = resolve_input.get("properties").unwrap();
    assert_eq!(
        properties.get("correction").unwrap().get("enum"),
        Some(&JsonValue::Array(vec![JsonValue::string("uncounted"), JsonValue::string("withheld")])),
    );
    for field in ["reason", "evidence_locator", "evidence_hex", "expect_predecessor", "expect_anchor",
        "receipt_kind", "proof_hex", "receipt_token_digest", "outcome_value", "outcome_occurred", "void_reason"] {
        assert!(properties.get(field).is_some(), "missing initial-resolution or correction argument");
    }
    assert_eq!(properties.get("outcome_occurred").unwrap().get("type"), Some(&JsonValue::string("boolean")));
}
