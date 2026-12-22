//! Independent checks on the written NDJSON, actual source identities, gate
//! and controls. Only a validated log can be cited by CAS root.
use super::*;
use fpline_core::hash::Hasher;
use fpline_coupon::{
    mutation::{ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary},
    testlog::{ValidationContext, append_validated_log, validate_log_bytes},
};
use std::process::{Command, Stdio};

const SCRIPT: &str = "tests/e2e/bd138_cr_pilot.sh";
const BEAD: &str = "BD-138";
const GATE: &str = "GATE-CAP-01";
const STAGE: &str = "GATE-CAP-01/M4/posted-index";
const FILES: &[(&str, &str, &[u8])] = &[
    (
        "stack_lock",
        "franken-stack.lock",
        include_bytes!("../../../../franken-stack.lock"),
    ),
    (
        "driver",
        "tests/e2e/bd138_cr_pilot.py",
        include_bytes!("../../../../tests/e2e/bd138_cr_pilot.py"),
    ),
    (
        "script",
        "tests/e2e/bd138_cr_pilot.sh",
        include_bytes!("../../../../tests/e2e/bd138_cr_pilot.sh"),
    ),
    (
        "format",
        "tests/e2e/testlog_v1.py",
        include_bytes!("../../../../tests/e2e/testlog_v1.py"),
    ),
    (
        "parent",
        "tests/e2e/cargo_parent.py",
        include_bytes!("../../../../tests/e2e/cargo_parent.py"),
    ),
    (
        "registry",
        "registries/refusals.toml",
        include_bytes!("../../../../registries/refusals.toml"),
    ),
    (
        "gates",
        "registries/gates.toml",
        include_bytes!("../../../../registries/gates.toml"),
    ),
    (
        "patterns",
        "registries/injection_patterns.toml",
        include_bytes!("../../../../registries/injection_patterns.toml"),
    ),
    (
        "s01",
        "fixtures/wp15/gtn_ioc_design.raw",
        include_bytes!("../../../../fixtures/wp15/gtn_ioc_design.raw"),
    ),
    (
        "s02",
        "fixtures/wp15/nng_c000060_20261001.raw",
        include_bytes!("../../../../fixtures/wp15/nng_c000060_20261001.raw"),
    ),
    (
        "s03",
        "fixtures/wp15/keystone_committed_design.csv",
        include_bytes!("../../../../fixtures/wp15/keystone_committed_design.csv"),
    ),
    (
        "p313",
        "fixtures/wp15/firm_313_design.csv",
        include_bytes!("../../../../fixtures/wp15/firm_313_design.csv"),
    ),
    (
        "tariff",
        "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml",
        include_bytes!(
            "../../../../crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml"
        ),
    ),
    (
        "authority",
        "crates/fpline-service/tests/ebb_ioc/proof.rs",
        include_bytes!("../../../../crates/fpline-service/tests/ebb_ioc/proof.rs"),
    ),
    (
        "source",
        "crates/fpline-harvest/tests/ebb_ioc/common.rs",
        include_bytes!("../../../../crates/fpline-harvest/tests/ebb_ioc/common.rs"),
    ),
    (
        "policy",
        "crates/fpline-harvest/tests/source_common/mod.rs",
        include_bytes!("../../../../crates/fpline-harvest/tests/source_common/mod.rs"),
    ),
    (
        "series",
        "crates/fpline-harvest/tests/cer_common/mod.rs",
        include_bytes!("../../../../crates/fpline-harvest/tests/cer_common/mod.rs"),
    ),
    (
        "test",
        "crates/fpline-service/tests/e2e_bd_138.rs",
        include_bytes!("../../../../crates/fpline-service/tests/e2e_bd_138.rs"),
    ),
    (
        "captures",
        "crates/fpline-service/tests/firm/captures.rs",
        include_bytes!("../../../../crates/fpline-service/tests/firm/captures.rs"),
    ),
    (
        "filings",
        "crates/fpline-service/tests/firm/filings.rs",
        include_bytes!("../../../../crates/fpline-service/tests/firm/filings.rs"),
    ),
    (
        "liquids",
        "crates/fpline-service/tests/firm/liquids.rs",
        include_bytes!("../../../../crates/fpline-service/tests/firm/liquids.rs"),
    ),
    (
        "evidence",
        "crates/fpline-service/tests/firm/evidence.rs",
        include_bytes!("../../../../crates/fpline-service/tests/firm/evidence.rs"),
    ),
    (
        "book",
        "crates/fpline-firm/src/book.rs",
        include_bytes!("../../../../crates/fpline-firm/src/book.rs"),
    ),
    (
        "terms",
        "crates/fpline-firm/src/terms.rs",
        include_bytes!("../../../../crates/fpline-firm/src/terms.rs"),
    ),
    (
        "kernel",
        "crates/fpline-firm/src/lib.rs",
        include_bytes!("../../../../crates/fpline-firm/src/lib.rs"),
    ),
    (
        "admission",
        "crates/fpline-firm/src/evidence.rs",
        include_bytes!("../../../../crates/fpline-firm/src/evidence.rs"),
    ),
    (
        "joins",
        "crates/fpline-firm/src/joins.rs",
        include_bytes!("../../../../crates/fpline-firm/src/joins.rs"),
    ),
    (
        "tranche",
        "crates/fpline-firm/src/tranche.rs",
        include_bytes!("../../../../crates/fpline-firm/src/tranche.rs"),
    ),
    (
        "calendar",
        "crates/fpline-firm/src/calendar.rs",
        include_bytes!("../../../../crates/fpline-firm/src/calendar.rs"),
    ),
    (
        "events",
        "crates/fpline-ratebase/src/position_event.rs",
        include_bytes!("../../../../crates/fpline-ratebase/src/position_event.rs"),
    ),
    (
        "bound_dates",
        "crates/fpline-ratebase/src/position_event/firm.rs",
        include_bytes!("../../../../crates/fpline-ratebase/src/position_event/firm.rs"),
    ),
    (
        "service",
        "crates/fpline-service/src/firm.rs",
        include_bytes!("../../../../crates/fpline-service/src/firm.rs"),
    ),
    (
        "store",
        "crates/fpline-service/src/firm/store.rs",
        include_bytes!("../../../../crates/fpline-service/src/firm/store.rs"),
    ),
    (
        "startup",
        "crates/fpline-service/src/main.rs",
        include_bytes!("../../../../crates/fpline-service/src/main.rs"),
    ),
    (
        "read",
        "crates/fpline-service/src/firm/read.rs",
        include_bytes!("../../../../crates/fpline-service/src/firm/read.rs"),
    ),
    (
        "index",
        "crates/fpline-service/src/firm/index.rs",
        include_bytes!("../../../../crates/fpline-service/src/firm/index.rs"),
    ),
    (
        "oil",
        "crates/fpline-service/src/firm/cer.rs",
        include_bytes!("../../../../crates/fpline-service/src/firm/cer.rs"),
    ),
    (
        "cli",
        "crates/fpline-cli/src/client.rs",
        include_bytes!("../../../../crates/fpline-cli/src/client.rs"),
    ),
    (
        "verbs",
        "crates/fpline-cli/catalog/verbs.toml",
        include_bytes!("../../../../crates/fpline-cli/catalog/verbs.toml"),
    ),
    (
        "right_schema",
        "crates/fpline-cli/catalog/firm-right-show.schema.json",
        include_bytes!("../../../../crates/fpline-cli/catalog/firm-right-show.schema.json"),
    ),
    (
        "events_schema",
        "crates/fpline-cli/catalog/firm-event-list.schema.json",
        include_bytes!("../../../../crates/fpline-cli/catalog/firm-event-list.schema.json"),
    ),
];

// All failure classes have distinct applicability. A refusal on one host
// cannot satisfy a missing disclosure control or a different host.
const FAULTS: &[(&str, &str, u16)] = &[
    ("key", "keyless", 342),
    ("archive", "route", 340),
    ("filer", "filer_scope", 242),
    ("expiry", "expiry", 151),
    ("substitution", "receipt", 614),
    ("field", "series", 344),
    ("unknown", "terms", 340),
    ("missing", "coverage", 201),
    ("future", "anchor", 208),
    ("narrow", "value_only", 344),
    ("revoked", "disclosure", 344),
    ("revoked_future", "cut_disclosure", 344),
    ("revoked_right", "right_disclosure", 344),
];
fn cases(slot: &str) -> impl Iterator<Item = (&'static str, &'static str, u16)> {
    FAULTS
        .iter()
        .copied()
        .filter(move |(name, _, _)| match *name {
            "field" => slot == "s03",
            "expiry" => slot == "s01",
            _ => slot != "s03",
        })
}
fn fingerprint(path: &Path) -> Check<Digest> {
    let mut file = fs::File::open(path)?;
    let mut h = Hasher::new();
    let mut buffer = [0_u8; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(h.finalize());
        }
        h.update(&buffer[..n]);
    }
}
fn value<'a>(v: &'a V, k: &str) -> &'a V {
    v.get(k).expect(k)
}
fn text<'a>(v: &'a V, k: &str) -> &'a str {
    value(v, k).as_str().unwrap()
}
fn cli_steps(slot: &str, n: usize) -> Vec<String> {
    let mut names = vec![format!("exec.{slot}.list")];
    for i in 0..n {
        names.push(format!("exec.{slot}.page{i}"));
        names.push(format!("exec.{slot}.right{i}"));
    }
    names.push(format!("exec.{slot}.repeat"));
    for name in [
        "unknown",
        "missing",
        "future",
        "narrow",
        "revoked",
        "revoked_future",
        "revoked_right",
    ] {
        names.push(format!("fault.{slot}_{name}"));
    }
    names
}
fn check(bytes: &[u8], traces: &[(&str, &Trace)], ctx: &ValidationContext<'_>) -> Check {
    let records = fpline_formats::testlog::decode(bytes)?;
    assert_eq!(fpline_formats::testlog::encode(&records)?, bytes);
    let mut lines = std::str::from_utf8(bytes)?.lines();
    let mut read = |name: &str| -> Check<V> {
        let r = json(lines.next().ok_or("truncated BD-138 log")?.as_bytes())?;
        assert_eq!(text(&r, "bead"), BEAD);
        assert_eq!(text(&r, "step"), name);
        assert_eq!(text(&r, "verdict"), "PASS");
        Ok(r)
    };
    read("run.start")?;
    let help = read("exec.help")?;
    assert_eq!(text(value(&help, "exec"), "bin"), "fplined");
    assert_eq!(value(value(&help, "exec"), "exit"), &V::unsigned(0));
    for &(slot, trace) in traces {
        let fault = |name: &str| cases(slot).find(|(k, _, _)| *k == name);
        let mut steps = trace
            .steps
            .iter()
            .map(|(name, n, _)| {
                let step = if fault(name).is_some() {
                    format!("fault.{slot}_{name}")
                } else {
                    format!("ingest.{slot}.{name}")
                };
                (step, *n)
            })
            .collect::<Vec<_>>();
        if slot != "s03" {
            for name in cli_steps(slot, 3) {
                let code = cases(slot)
                    .find(|(k, _, _)| name == format!("fault.{slot}_{k}"))
                    .map_or(0, |t| t.2);
                steps.push((name, u64::from(code)));
            }
        }
        for (step, expected) in steps {
            let r = read(&step)?;
            assert_eq!(text(&r, "gate"), GATE);
            assert_eq!(text(&r, "stage"), STAGE);
            assert_eq!(text(&r, "cmp"), "eq");
            assert_eq!(value(&r, "tolerance_id"), &V::Null);
            assert_eq!(text(value(&r, "seed"), "kind"), "lab");
            assert_eq!(text(value(&r, "seed"), "value"), "138");
            assert_eq!(text(value(&r, "expected"), "src"), "spec:BD-138");
            for label in ["expected", "observed"] {
                assert_eq!(text(value(&r, label), "t"), "int");
                assert_eq!(text(value(&r, label), "v"), expected.to_string());
            }
            let inputs = value(&r, "inputs");
            assert_eq!(text(inputs, slot), ctx.expected_inputs[slot]);
            assert_eq!(
                text(inputs, "snapshot"),
                format!("blake3:{}", trace.snapshot.unwrap())
            );
            for (idx, id) in trace.facts.iter().enumerate() {
                assert_eq!(
                    text(inputs, &format!("ff_{idx:03}")),
                    format!("blake3:{id}")
                );
            }
            let code = if let Some(class) = step.strip_prefix("fault.") {
                let (_, control, code) = cases(slot)
                    .find(|(k, _, _)| class == format!("{slot}_{k}"))
                    .unwrap();
                assert_eq!(text(&r, "decision"), "caught");
                assert_eq!(text(value(&r, "fault"), "class"), class);
                assert_eq!(text(value(&r, "fault"), "control"), control);
                assert_eq!(
                    text(value(&r, "refusal"), "code"),
                    format!("FPLINE-REF-{code}")
                );
                assert_eq!(u64::from(code), expected);
                code
            } else {
                assert_eq!(text(&r, "decision"), "accepted");
                assert_eq!(value(&r, "refusal"), &V::Null);
                assert_eq!(value(&r, "fault"), &V::Null);
                0
            };
            if ctx.require_exec_steps.contains(&step) {
                let exec = value(&r, "exec");
                assert_eq!(text(exec, "bin"), "fpline");
                assert_eq!(
                    text(exec, "envelope_event"),
                    if code > 0 { "refusal" } else { "result" }
                );
                assert_eq!(
                    value(exec, "exit"),
                    &V::unsigned(match code {
                        0 => 0,
                        1..=299 => 3,
                        _ => 7,
                    })
                );
            } else {
                assert_eq!(value(&r, "exec"), &V::Null);
            }
        }
    }
    read("run.end")?;
    assert!(lines.next().is_none());
    Ok(())
}

#[test]
fn frozen_capacity_rights_across_the_cli() -> Check {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined")).canonicalize()?;
    let cli = env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"))
        .canonicalize()?;
    assert_eq!(
        cli,
        daemon.with_file_name("fpline"),
        "use the same cargo target's fpline CLI"
    );
    let probe = env::current_exe()?.canonicalize()?;
    let binaries = BTreeMap::from([
        (
            "fplined".to_string(),
            format!("blake3:{}", fingerprint(&daemon)?),
        ),
        (
            "fpline".to_string(),
            format!("blake3:{}", fingerprint(&cli)?),
        ),
        (
            "e2e_bd_138".to_string(),
            format!("blake3:{}", fingerprint(&probe)?),
        ),
    ]);
    let work = fresh();
    let path = env::var_os("FPLINE_TESTLOG_OUT")
        .map_or_else(|| work.join("pilot.ndjson"), |p| repo.join(p));
    let root = work.join("evidence.cas");
    let mut cas = CasStore::open(&root)?;
    // Roots are keyed by content. The first publication owns the
    // provenance, so admit the raw object before pinning the same CSV
    // among the test inputs. A bare put_bytes cannot create provenance.
    let liquid = liquids::run(&mut cas)?;
    let mut pins = BTreeMap::<String, String>::new();
    let mut roots = BTreeMap::new();
    for &(k, path, bytes) in FILES {
        assert_eq!(fs::read(repo.join(path))?, bytes, "source drift {k}");
        let (m, _) = cas.put_bytes(bytes)?;
        roots.insert(k, m.root);
        pins.insert(k.into(), format!("blake3:{}", hash(bytes)));
    }
    let fixtures = ["s01", "s02", "s03", "tariff", "p313"]
        .map(|k| pins[k].as_str())
        .join("\n");
    pins.insert(
        "fixtures".into(),
        format!("blake3:{}", hash(fixtures.as_bytes())),
    );
    let mut classes = Vec::new();
    let mut required = BTreeSet::new();
    for (slot, bytes) in [
        ("s01", West.bytes()),
        ("s02", North.bytes()),
        ("s03", liquids::CSV),
    ] {
        for (name, control, code) in cases(slot) {
            let class = format!("{slot}_{name}");
            let step = format!("fault.{class}");
            required.insert(step.clone());
            classes.push(MutationClassEntry {
                class_id: class,
                description: format!("Design {slot} {name}"),
                kind: MutationKind::Deterministic,
                trials: 1,
                seed_rule: "lab 138".into(),
                applicability: "BD-138 design records".into(),
                fixture_digest: hash(bytes),
                capture_record_id: format!("BD-138/design/v1/{slot}/{name}"),
                inputs: vec![],
                controls: vec![ControlId::new(control)],
                ka_check: Some(step),
                expected_refusal_code: Some(code),
                in_gate_rb04_denominator: false,
                owner_bead: BEAD.into(),
            });
        }
    }
    let library = MutationLibrary::build(
        "bd138-firm-v1",
        fingerprint(&probe)?,
        hash(include_bytes!("../../../../registries/gates.toml")),
        classes,
    )?;
    let reg = LibraryRegistry::new().register_in_cas(&mut cas, library)?;
    pins.insert("mutation_library".into(), reg.library.digest_prefixed());
    pins.insert("mutation_cas".into(), format!("blake3:{}", reg.cas_root));
    let mut ctx = ValidationContext {
        expected_inputs: pins,
        expected_bin_digests: binaries,
        fault_library: Some(&reg.library),
        require_fault_steps: required,
        require_exec_steps: std::iter::once("exec.help".into())
            .chain(cli_steps("s01", 3))
            .chain(cli_steps("s02", 3))
            .collect(),
        canaries: [
            "C000516",
            "C000060",
            "C900001",
            "C900002",
            "west.invalid",
            "north.invalid",
            "Basin, One",
            "Example One",
            "Synthetic tariff",
            "Fixture Operator",
            "Keystone",
        ]
        .map(str::to_owned)
        .into(),
        ..ValidationContext::default()
    };
    let mut hosts = [
        Host::new(West, &private(&work, "s01")),
        Host::new(North, &private(&work, "s02")),
    ];
    let mut traces = Vec::new();
    for (slot, host) in ["s01", "s02"].into_iter().zip(&hosts) {
        traces.push((
            slot.to_owned(),
            V::Object(vec![
                ("anchor".into(), V::string(&host.anchor)),
                ("before".into(), V::string(&host.early)),
                ("trace".into(), host.trace.value()),
            ]),
        ));
    }
    traces.push((
        "s03".into(),
        V::Object(vec![("trace".into(), liquid.value())]),
    ));
    let encode = |obj: V| String::from_utf8(encode_sorted(&obj).unwrap()).unwrap();
    let names = V::Object(
        FILES
            .iter()
            .map(|(k, path, _)| (k.to_string(), V::string(*path)))
            .collect(),
    );
    let bins = V::Object(
        ctx.expected_bin_digests
            .iter()
            .map(|(k, d)| (k.to_string(), V::string(d)))
            .collect(),
    );
    let mut child = Command::new("bash")
        .arg(SCRIPT)
        .current_dir(&repo)
        .env("FPLINED_BIN", &daemon)
        .env("FPLINE_BIN", &cli)
        .env("FPLINE_BD138_PROBE", &probe)
        .env("FPLINE_BD138_FILES", encode(names))
        .env("FPLINE_BD138_BINS", encode(bins))
        .env("FPLINE_BD138_READS", encode(V::Object(traces)))
        .env("FPLINE_BD138_DIR", &work)
        .env("FPLINE_BD138_TRIALS", reg.library.to_v10_json())
        .env("FPLINE_BD138_CAS", reg.cas_root.to_hex())
        .env("FPLINE_TESTLOG_OUT", &path)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let started = Timer::now();
    while child.try_wait()?.is_none() {
        let serve = hosts.iter_mut().try_for_each(Host::serve);
        if serve.is_err() || started.elapsed() > Duration::from_secs(420) {
            let _ = child.kill();
            let _ = child.wait();
            serve?;
            return Err("bounded BD-138 driver timed out".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let output = child.wait_with_output()?;
    assert!(
        output.status.success(),
        "BD-138 driver failed in {}",
        work.display()
    );
    assert!(
        hosts
            .iter()
            .all(|h| h.policy.is_none() && h.value_only.is_none())
    );
    assert_eq!(
        ctx.expected_bin_digests["fpline"],
        format!("blake3:{}", fingerprint(&cli)?)
    );
    let summary = json(&output.stdout)?;
    assert_eq!(text(&summary, "verdict"), "PASS");
    assert_eq!(value(&summary, "eligible"), &V::Bool(false));
    let traces = [
        ("s01", &hosts[0].trace),
        ("s02", &hosts[1].trace),
        ("s03", &liquid),
    ];
    let bytes = fs::read(&path)?;
    check(&bytes, &traces, &ctx)?;
    let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
    assert_eq!(text(&summary, "log_digest"), receipt.raw_log_digest);
    assert_eq!(text(&summary, "trace_digest"), receipt.trace_digest);
    assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
    // The initial release supports v1 only. Version 0 is an invalid
    // N-1 witness. Neither direction of drift can qualify a receipt.
    for version in ["fpline.testlog/0", "fpline.testlog/2"] {
        let bad = std::str::from_utf8(&bytes)?.replacen("fpline.testlog/1", version, 1);
        assert!(fpline_formats::testlog::decode(bad.as_bytes()).is_err());
        let report = validate_log_bytes(bad.as_bytes(), &mut ctx);
        assert_eq!(report.exit_code(), 8);
        assert!(
            report.failures[0]
                .rule
                .log_invalid_reason()
                .starts_with("log_invalid:V-")
        );
        assert!(append_validated_log(bad.as_bytes(), &mut cas, &ctx).is_err());
    }
    let altered = std::str::from_utf8(&bytes)?.replacen(
        &ctx.expected_inputs["s01"],
        &format!("blake3:{}", hash(b"other")),
        1,
    );
    assert_ne!(altered.as_bytes(), bytes);
    assert!(append_validated_log(altered.as_bytes(), &mut cas, &ctx).is_err());
    drop(cas);
    CasStore::inspect_existing(&root, |store| -> Check {
        for &(k, _, source) in FILES {
            assert_eq!(store.get_verified(roots[k])?.1, source);
        }
        let raw = store.verify_object(roots["s03"])?;
        let provenance = raw
            .provenance
            .ok_or("lost CER raw provenance during deduplication")?;
        assert_eq!(
            provenance.source_key,
            cer_common::capture(liquids::CSV, 1, 0).source_key
        );
        assert_eq!(provenance.parser_id, fpline_harvest::cer::CER_OIL_PARSER_ID);
        assert_eq!(raw.raw_sha256, sha256_bytes(liquids::CSV));
        check(&receipt.restore_verified(store, &ctx)?, &traces, &ctx)
    })??;
    println!(
        "{BEAD} design only, exec_steps={} faults={} log={} trace={} validation={} store={}",
        ctx.require_exec_steps.len(),
        ctx.require_fault_steps.len(),
        receipt.log_digest,
        receipt.trace_digest,
        receipt.validator_report_digest,
        root.display()
    );
    Ok(())
}
