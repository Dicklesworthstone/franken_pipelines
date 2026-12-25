//! Drive the installed client against an actual authenticated service socket.
//! The retained eTariff, notice and filing captures are synthetic controls.
#![cfg(all(unix, feature = "m0"))]
#![forbid(unsafe_code)]

#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
#[path = "filing_capture_plan/mod.rs"]
mod filing_capture_plan;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;
include!("filing_ceiling/setup.rs");

use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{JsonValue as J, json};
use fpline_service::{FilingReadConfig, FilingReader};
use std::{
    fs,
    io::Write,
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt},
        net::UnixListener,
    },
    process::{Child, Command, Stdio},
    time::Duration,
};

fn reader(s: &mut Setup, path: &Path) {
    let config = FilingReadConfig::new(
        registry(),
        s.rig.fixture.disclosure.clone(),
        BTreeMap::from([(
            id("reader"),
            FilingReader {
                scope: s.scope.clone(),
                purpose: id("analysis"),
                usage: s.rig.fixture.usage.clone(),
            },
        )]),
    )
    .unwrap()
    .with_ceiling_inputs(vec![s.input.clone()])
    .unwrap();
    s.rig.node.configure_filing_reads(config).unwrap();
    let uid = fpline_runtime::current_euid().unwrap();
    let cred = s.rig.node.sessions_mut().issue(
        "reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]
            .into_iter()
            .collect(),
        CallerSurface::Service,
        "fplined",
        uid,
    );
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    writeln!(
        file,
        r#"{{"credential_id":"{}","token":"{}","peer_uid":{}}}"#,
        cred.credential_id, cred.token, uid
    )
    .unwrap();
}

#[test]
fn agent_reconciles_only_against_the_authorized_movement() {
    run_freight("BD-997");
}

#[test]
fn agent_reconciles_ticket_volume_across_invoices() {
    run_freight("BD-998");
}

#[test]
fn agent_reconciles_the_matched_rate_below_the_ceiling() {
    run_freight("BD-1000");
}

#[test]
fn agent_identifies_delivered_freight_missing_from_closed_invoices() {
    run_freight("BD-1002");
}

#[test]
fn agent_separates_open_and_paid_freight_after_credits_and_cash_refunds() {
    run_freight("BD-1003");
}

#[test]
fn agent_checks_raw_shipment_and_payable_exports_against_pinned_registers() {
    run_freight("BD-1004");
}

/// Stops the driver and says why, with what it had reached and when.
fn stopped(mut child: Child, why: &str) -> ! {
    let _ = child.kill();
    let output = child.wait_with_output().unwrap();
    panic!("freight driver stopped: {why}\n{}", String::from_utf8_lossy(&output.stderr));
}

fn run_freight(bead: &str) {
    let csv = bead == "BD-1004";
    let settlement = bead == "BD-1003" || csv;
    let revenue = bead == "BD-1002" || settlement;
    let component = bead == "BD-1000" || revenue;
    let tickets = bead == "BD-998";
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
    let dir = PathBuf::from("/tmp").join(format!(
        "fpl-{bead}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let log = dir.join("freight.ndjson");
    let mut case = Case::default();
    if component {
        case.proposed = Some(12_500);
    }
    let (initial, pct) = fixture::with_pct(case);
    let mut s = initial.reopen();
    // Recheck the original declaration and both independent source objects
    // after restart, before the agent can request a monetary comparison.
    let resolved = s.selected();
    assert_eq!(resolved.view.movement, pct.spec.movement);
    assert!(
        resolved
            .notice
            .as_ref()
            .unwrap()
            .terms
            .iter()
            .any(|term| term.span.source == s.notice_source
                && s.source_roots.contains(&term.cas_root))
    );
    let prior = resolved
        .rates
        .iter()
        .find(|r| r.role == CeilingPriceRole::PriorRate)
        .unwrap();
    assert_eq!(prior.source_sha256, s.rate_source);
    assert!(s.source_roots.contains(&prior.cas_root));
    s.rig.node.cas().get_verified(prior.cas_root).unwrap();
    if component {
        let current = resolved
            .rates
            .iter()
            .find(|r| r.role == CeilingPriceRole::ProposedRate)
            .unwrap();
        assert_eq!(current.token, "125.00");
        assert_ne!(current.cas_root, prior.cas_root);
        assert!(s.source_roots.contains(&current.cas_root));
        s.rig.node.cas().get_verified(current.cas_root).unwrap();
    }
    reader(&mut s, &dir.join("reader"));
    let heads = s.rig.node.ledger().all_heads();
    let roots = s.rig.node.cas().published_roots().clone();
    let socket = UnixListener::bind(dir.join("data")).unwrap();
    socket.set_nonblocking(true).unwrap();

    let mut ctx = ValidationContext::default();
    let bins = [("fpline", cli.as_path()), ("fplined", daemon)];
    for (name, path) in bins {
        ctx.expected_bin_digests
            .insert(name.into(), hash_binary_file(path).unwrap());
    }
    for (key, path) in [
        (
            "fixtures",
            "crates/fpline-service/tests/filing_ceiling/fixture.rs",
        ),
        (
            "tariff",
            "crates/fpline-service/tests/filing_ceiling/tariff.rs",
        ),
        (
            "setup",
            "crates/fpline-service/tests/filing_ceiling/setup.rs",
        ),
        (
            "notice",
            "crates/fpline-service/tests/filing_ceiling/notice.rs",
        ),
        ("client", "tests/e2e/keys_m0_matrix.py"),
        ("registry", "crates/fpline-cli/catalog/verbs.toml"),
        (
            "schema",
            "crates/fpline-cli/catalog/tariff-ceiling.schema.json",
        ),
        ("stack_lock", "franken-stack.lock"),
        ("driver", "tests/e2e/bd_997.py"),
        ("carrier", "crates/fpline-service/tests/e2e_bd_997.rs"),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
    }
    if tickets {
        ctx.expected_inputs.insert(
            "ticket_cases".into(),
            hash_binary_file(&root.join("tests/e2e/bd_998.py")).unwrap(),
        );
    }
    if component {
        for (key, path) in [
            ("rate_cases", "tests/e2e/bd_1000.py"),
            ("rate_script", "tests/e2e/bd-1000.sh"),
            (
                "xml",
                "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml",
            ),
        ] {
            ctx.expected_inputs
                .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
        }
    }
    if revenue {
        for (key, path) in [
            ("revenue_cases", "tests/e2e/bd_1002.py"),
            ("revenue_script", "tests/e2e/bd-1002.sh"),
        ] {
            ctx.expected_inputs
                .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
        }
    }
    if settlement {
        for (key, path) in [
            ("settlement_cases", "tests/e2e/bd_1003.py"),
            ("settlement_script", "tests/e2e/bd-1003.sh"),
        ] {
            ctx.expected_inputs
                .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
        }
    }
    if csv {
        for (key, path) in [
            ("csv_cases", "tests/e2e/bd_1004.py"),
            ("csv_script", "tests/e2e/bd-1004.sh"),
        ] {
            ctx.expected_inputs
                .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
        }
    }
    // Capture the exact machine contract that the agent will consume.
    let discovery = Command::new(&cli)
        .args(["robot-docs", "--verb", "tariff.ceiling.run", "--json"])
        .env_clear()
        .output()
        .unwrap();
    assert!(discovery.status.success(), "agent discovery refused");
    let docs = dir.join("discovery.json");
    fs::write(&docs, discovery.stdout).unwrap();
    ctx.expected_inputs
        .insert("discovery".into(), hash_binary_file(&docs).unwrap());
    let mut child = Command::new("bash")
        .arg(root.join(format!("tests/e2e/{}.sh", bead.to_ascii_lowercase())))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_DIGEST", &ctx.expected_bin_digests["fpline"])
        .env("FPLINED_DIGEST", &ctx.expected_bin_digests["fplined"])
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("FREIGHT_FIXTURE_DIR", &dir)
        .env(
            "FREIGHT_DISCOVERY_DIGEST",
            &ctx.expected_inputs["discovery"],
        )
        .env("FREIGHT_ANCHOR", &s.anchor)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(300) {
            stopped(child, "deadline");
        }
        match socket.accept() {
            Ok((stream, _)) => {
                if let Err(error) = fpline_service::handle_connection_with_timeout(
                    &mut s.rig.node,
                    stream,
                    Duration::from_secs(12),
                ) {
                    stopped(child, &error);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5))
            }
            Err(e) => panic!("socket failed: {e}"),
        };
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(s.rig.node.ledger().all_heads(), heads);
    assert_eq!(s.rig.node.cas().published_roots(), &roots);
    for (name, path) in bins {
        assert_eq!(
            ctx.expected_bin_digests[name],
            hash_binary_file(path).unwrap()
        );
    }
    let raw = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    let restored = cas.get_verified(manifest.root).unwrap().1;
    assert_eq!(restored, raw);
    let report = validate_log_bytes(&restored, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    assert!(
        output.status.success(),
        "{log:?} {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let result = json::parse(&output.stdout).unwrap();
    assert_eq!(
        result.get("log_digest").and_then(J::as_str),
        Some(report.log_digest.as_str())
    );
    assert!(report.trace_digest.is_some());
    assert_eq!(
        result.get("trace_digest").and_then(J::as_str),
        report.trace_digest.as_deref()
    );
    let expected: &[&str] = if csv {
        assert_eq!(report.counts, (33, 33, 0, 0));
        &[
            "run.start",
            "discover",
            "source",
            "json_reference",
            "payable_csv",
            "decimal_csv",
            "leading_zero",
            "duplicate_csv",
            "empty_csv",
            "maximum_csv",
            "ticket_tamper",
            "line_tamper",
            "ap_tamper",
            "mixed_mode",
            "duplicate_option",
            "missing_payables",
            "missing_tickets",
            "missing_lines",
            "missing_controls",
            "unexpected_payables",
            "bad_mapping",
            "ambiguous_heading",
            "malformed_row",
            "bad_usd",
            "fractional_cent",
            "missing_column",
            "invalid_utf8",
            "too_many",
            "oversized_file",
            "stale",
            "wrong_totals",
            "ap_imbalance",
            "zero_mismatch",
            "unchanged",
            "run.end",
        ]
    } else if settlement {
        assert_eq!(report.counts, (48, 48, 0, 0));
        &[
            "run.start",
            "discover",
            "source",
            "unpaid",
            "paid",
            "mixed",
            "full_credit",
            "full_refund",
            "offsets",
            "duplicate",
            "repeated_cash",
            "split",
            "rounding",
            "rank",
            "tie",
            "permuted",
            "inline",
            "maximum",
            "missing_snapshot",
            "no_lines",
            "missing_line",
            "duplicate_id",
            "duplicate_key",
            "wrong_invoice",
            "wrong_line",
            "wrong_document",
            "bad_id",
            "bad_hash",
            "reuse_register",
            "reuse_ticket",
            "reuse_invoice",
            "stale_statement",
            "bad_count",
            "paid_total",
            "refunded_total",
            "credited_total",
            "open_total",
            "excess_refund",
            "imbalance",
            "wrong_split",
            "negative",
            "noncanonical",
            "overflow",
            "extra",
            "stale",
            "wrong_rate",
            "missing_ticket",
            "old_version",
            "unchanged",
            "run.end",
        ]
    } else if revenue {
        assert_eq!(report.counts, (38, 38, 0, 0));
        &[
            "run.start",
            "discover",
            "source",
            "no_invoices",
            "partial",
            "rate_short",
            "combined",
            "higher_partial",
            "covered",
            "split_rounding",
            "offsets",
            "excess",
            "rank",
            "permutation",
            "inline",
            "maximum",
            "missing_registers",
            "empty_tickets",
            "unmatched",
            "line_count",
            "ticket_count",
            "ticket_volume",
            "billed_volume",
            "freight_cents",
            "duplicate_ticket",
            "duplicate_line",
            "hash_reuse",
            "bad_hash",
            "wrong_window",
            "late_ticket",
            "stale",
            "override",
            "bad_component",
            "bad_quantity",
            "missing_rate",
            "old_version",
            "v3_empty",
            "overflow",
            "unchanged",
            "run.end",
        ]
    } else if component {
        assert_eq!(report.counts, (24, 24, 0, 0));
        &[
            "run.start",
            "discover",
            "source",
            "ceiling_only",
            "component",
            "inline",
            "permutation",
            "split_rounding",
            "overlap",
            "duplicates",
            "rank",
            "ticket_permutation",
            "missing",
            "no_evidence",
            "maximum",
            "prior_selection",
            "schedule",
            "component_mismatch",
            "override",
            "unbound",
            "wrong_version",
            "stale",
            "missing_ticket_id",
            "unexpected_ticket_id",
            "unchanged",
            "run.end",
        ]
    } else if tickets {
        assert_eq!(report.counts, (34, 34, 0, 0));
        &[
            "run.start",
            "discover",
            "source",
            "price_only",
            "repeated",
            "inline",
            "split",
            "rounding",
            "overlap",
            "discount",
            "rank",
            "permutation",
            "missing",
            "no_evidence",
            "maximum",
            "duplicate_ticket",
            "reused_hash",
            "invoice_hash",
            "zero_hash",
            "carrier",
            "movement",
            "basis",
            "interval",
            "conflicting_splits",
            "unbilled_interval",
            "unsupported",
            "line_key",
            "wrong_version",
            "precision",
            "zero",
            "overflow",
            "sum_overflow",
            "oversize",
            "absent_manifest",
            "unchanged",
            "run.end",
        ]
    } else {
        assert_eq!(report.counts, (22, 22, 0, 0));
        &[
            "run.start",
            "discover",
            "source",
            "rank",
            "inline",
            "permutation",
            "boundary",
            "single_cent",
            "maximum",
            "duplicate",
            "conflicting_document",
            "alias",
            "stale",
            "currency",
            "basis",
            "extra",
            "interval",
            "precision",
            "zero",
            "negative",
            "overflow",
            "oversize",
            "unchanged",
            "run.end",
        ]
    };
    let rows = fpline_formats::testlog::decode(&restored).unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, &step) in rows.iter().zip(expected) {
        for (key, value) in [("step", step), ("bead", bead), ("verdict", "PASS")] {
            assert_eq!(row.get(key).and_then(|v| v.as_str()), Some(value));
        }
    }
}
