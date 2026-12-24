//! Uses a same-candidate CLI and service. Never runs FA or supplies external data.
#![cfg(all(unix, feature = "m1"))]
use fpline_core::{WorldId, hash::hash};
use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn directory() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "books-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
    p
}
#[test]
fn books_read_requires_operator_and_does_not_accept_workpaper_overrides() {
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &directory(),
        WorldId::parse("sho.deplocal.1").unwrap(),
        *hash(b"book test host").as_bytes(),
        None,
    )
    .unwrap();
    for op in [false, true] {
        let mut roles = BTreeSet::from([ServiceRoleCap::PublicRead]);
        if op {
            roles.insert(ServiceRoleCap::OperatorRead);
        }
        let credential = node.sessions_mut().issue(
            if op { "operator" } else { "public" },
            roles,
            CallerSurface::InteractiveHuman,
            "fplined",
            501,
        );
        let mut request = ServiceRequest {
            credential,
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "books.book.list".into(),
            args: BTreeMap::new(),
            idempotency_key: None,
        };
        let reply = node.dispatch(request.clone());
        if op {
            assert_eq!(reply.exit, ExitCode::Ok);
            assert_eq!(
                reply.envelope.data()["basis_state"],
                J::string("ShadowUncertified")
            );
            request.verb = "books.trial_balance.show".into();
            assert!(fpline_envelope::wire_args::is_valid_wire_verb(
                &request.verb
            ));
            request.args = BTreeMap::from([
                ("book".into(), J::string("bk_gas")),
                ("period".into(), J::string("2024-02")),
            ]);
            assert_eq!(node.dispatch(request.clone()).exit, ExitCode::DomainLaw);
            request.args.insert("workpapers".into(), J::Array(vec![]));
            assert_eq!(node.dispatch(request).exit, ExitCode::Usage);
        } else {
            assert_eq!(reply.exit, ExitCode::Authorization);
            assert!(!reply.envelope.data().contains_key("books"));
        }
    }
}

#[test]
fn two_books_twenty_four_tax_periods() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate FPLINE_BIN");
    let dir = directory();
    let path = dir.join("books.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd142_books.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &path)
        .output()
        .unwrap();
    let raw = fs::read(&path).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let mut ctx = ValidationContext::default();
    for (name, file) in [("fplined", daemon), ("fpline", cli.as_path())] {
        ctx.expected_bin_digests
            .insert(name.into(), hash_binary_file(file).unwrap());
    }
    for (key, file) in [
        ("fixtures", "fixtures/fa_bridge/ka_fa_03_08.json"),
        (
            "public_vectors",
            "fixtures/fa_bridge/ka_fa_smoke_vectors.toml",
        ),
        ("mutation_library", "tests/e2e/bd142_books.py"),
        ("slot_contract", "crates/fpline-cli/catalog/outputs.json"),
        ("schema_checks", "tests/e2e/bd_980.py"),
        ("books_questions", "fixtures/fa_bridge/books_questions.json"),
        ("question_registry", "registries/questions.toml"),
        ("metric_definitions", "registries/metrics/metrics_v1.toml"),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&root.join(file)).unwrap());
    }
    let checked = validate_log_bytes(&raw, &mut ctx);
    assert!(checked.valid, "{:?}", checked.failures);
    assert!(
        output.status.success(),
        "{path:?} {:?} {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = fpline_formats::testlog::decode(&raw).unwrap();
    let steps: Vec<_> = rows
        .iter()
        .filter(|r| r.get("verdict").and_then(|v| v.as_str()) == Some("PASS"))
        .filter_map(|r| r.get("step").and_then(|v| v.as_str()))
        .collect();
    let mut expected = vec!["run.start".to_owned(), "books".into()];
    for y in 2024..=2025 {
        for m in 1..=12 {
            for b in ["gas", "oil"] {
                expected.push(format!("trial.bk_{b}.{y}_{m:02}"));
            }
        }
    }
    expected.extend(
        [
            "adit",
            "export.0",
            "export.1",
            "check",
            "export.cross_cut",
            "ordered",
            "oil.decrease",
            "correction",
            "incomplete",
            "metric.return_on_rate_base",
            "metric.earned_equity_return",
            "swap",
            "metric.ebitda",
            "metric.adjusted_ebitda",
            "metric.dcf",
            "metric.coverage",
            "metric.leverage",
            "metric.roic",
            "untagged.dcf",
            "gap.dcf",
            "untagged.coverage",
            "gap.coverage",
            "missing.financials",
            "bridge.example",
            "bridge.mix",
            "bridge.permutation",
            "bridge.fallback",
            "bridge.equal",
            "bridge.scaled",
            "question.untagged",
            "question.gap",
            "question.missing_bridge",
            "repeat",
            "restart",
            "rediscover",
            "reexport.0",
            "reexport.1",
            "identical",
            "question.list",
            "question.show",
            "question.public_only",
            "question.account",
            "question.close",
            "question.finance",
            "question.default",
            "question.same_definition",
            "question.unknown_account",
            "question.wrong_book",
            "question.wrong_definition",
            "question.mixed_selectors",
            "question.invalid_month",
            "question.stale",
            "reject.pin",
            "reject.scope",
            "reject.amount",
            "reject.stale",
            "reject.ledger",
            "reject.citation",
            "reject.shortfall",
            "reject.ambiguous",
            "capital.jan.slots",
            "capital.jan.balance",
            "capital.jan.projects",
            "capital.jan.close",
            "capital.feb.slots",
            "capital.feb.balance",
            "capital.feb.reserve",
            "capital.feb.withdraw",
            "capital.restart",
            "capital.identical",
            "reject.cancelled",
            "reject.cessation",
            "reject.milestone",
            "reject.future",
            "reject.retroactive",
            "reject.funding",
            "reject.transfer",
            "reject.duplicate",
            "reject.opening",
            "reject.reserve",
            "reject.retirement",
            "reject.group",
            "reject.omission",
            "reject.budget",
            "reg.origin",
            "reg.cross_year",
            "reg.jan.balance",
            "reg.feb.close",
            "reg.mar.items",
            "reg.mar.balance",
            "reg.apr.withdraw",
            "reg.apr.lines",
            "reg.may.zero",
            "reg.may.balance",
            "reg.jun.final",
            "reg.jun.credit",
            "reg.restart",
            "reg.identical",
            "reject.uncertain",
            "reject.disallowed",
            "reject.principal",
            "reject.fact",
            "reject.start",
            "reject.evidence",
            "reject.source_pin",
            "reject.source_locator",
            "reject.stale_release",
            "reject.missing_due",
            "reject.zero_gap",
            "reject.outside_schedule",
            "reject.double_release",
            "reject.injected_amount",
            "reject.drop_origin",
            "reject.missing_tax",
            "reject.horizon",
            "reject.regression",
            "ending.jan.balance",
            "ending.jan.return_on_rate_base",
            "ending.jan.earned_equity_return",
            "ending.feb.balance",
            "ending.feb.return_on_rate_base",
            "ending.feb.earned_equity_return",
            "ending.mar.balance",
            "ending.mar.return_on_rate_base",
            "ending.mar.earned_equity_return",
            "ending.apr.balance",
            "ending.apr.return_on_rate_base",
            "ending.apr.earned_equity_return",
            "ending.corrections",
            "ending.close",
            "ending.restart",
            "ending.identical",
            "ending.restated",
            "ending.reapproved",
            "reject.base_untracked",
            "reject.base_missing",
            "reject.base_transport",
            "reject.base_no_plant",
            "reject.base_empty",
            "reject.base_manual",
            "reject.base_zero",
            "reject.base_overflow",
            "reject.base_drop",
            "reject.base_gap",
            "reject.base_stale",
            "reject.base_history",
            "reject.base_future",
            "reject.base_retro",
            "reject.base_duplicate",
            "reject.base_addendum",
            "reject.base_opening",
            "reject.base_regression",
            "run.end",
        ]
        .into_iter()
        .map(str::to_owned),
    );
    assert_eq!(steps, expected);
    assert_eq!(rows.len(), expected.len());
    // Compare the three actual CLI selectors across restarts, excluding
    // connection paths and credentials. A common period alone is insufficient.
    let mut selections = BTreeMap::new();
    for row in &rows {
        let name = row.get("step").and_then(|v| v.as_str()).unwrap();
        if matches!(
            name,
            "adit" | "rediscover" | "export.0" | "export.1" | "reexport.0" | "reexport.1"
        ) {
            let Some(fpline_formats::testlog::Value::Array(argv)) =
                row.get("exec").unwrap().get("argv")
            else {
                panic!("missing CLI arguments at {name}")
            };
            let words: Vec<_> = argv.iter().map(|v| v.as_str().unwrap()).collect();
            assert!(words.contains(&"--human"), "{name}");
            if name.contains("export.") {
                let pins = ["--outbox-at", "--approved-digest", "--outbox-digest"].map(|flag| {
                    let mut values = words.windows(2).filter(|pair| pair[0] == flag);
                    let value = values.next().unwrap()[1];
                    assert!(values.next().is_none(), "duplicate {flag} at {name}");
                    value
                });
                let digest = row.get("inputs").unwrap().get("signed_month").unwrap();
                assert_eq!(
                    digest.as_str().unwrap(),
                    format!("blake3:{}", pins[2]),
                    "{name}"
                );
                selections.insert(name, pins);
            }
        }
        if name.starts_with("ending.") || name.starts_with("reject.base_") {
            assert_eq!(
                row.get("gate").and_then(|v| v.as_str()),
                Some("KA-FA-08"),
                "{name}"
            );
        }
        if name.starts_with("reg.") {
            assert_eq!(
                row.get("gate").and_then(|v| v.as_str()),
                Some("KA-FA-03"),
                "{name}"
            );
        }
        if name.starts_with("capital.") {
            let gate = if name.ends_with(".reserve") || name.ends_with(".balance") {
                "KA-FA-02"
            } else {
                "KA-FA-01"
            };
            assert_eq!(
                row.get("gate").and_then(|v| v.as_str()),
                Some(gate),
                "{name}"
            );
        }
    }
    assert_ne!(selections["export.0"], selections["export.1"]);
    assert_eq!(selections["export.0"], selections["reexport.0"]);
    assert_eq!(selections["export.1"], selections["reexport.1"]);
}
