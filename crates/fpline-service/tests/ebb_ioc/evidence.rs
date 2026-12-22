//! Verify the ordered, unnamed public transcript independently of the
//! loopback driver, including the physical object and both source cards.
use super::*;
use fpline_core::hash::Hasher;
use fpline_coupon::{
    mutation::{ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary},
    testlog::{ValidationContext, append_validated_log, validate_log_bytes},
};
use fpline_harvest::ebb_ioc::source_card;
use std::{io::Read, process::Command};

type Check<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const BEAD: &str = "BD-326";
const GATE: &str = "GATE-CAP-01";
const STAGE: &str = "GATE-CAP-01/M4/posted-index";
const SCRIPT: &str = "tests/e2e/bd326_ebb_ioc_harvest.sh";
const PROBE: &str = "e2e_bd_326";
const RUN: [&str; 2] = ["exec.help", "exec.probe"];
const FILES: &[(&str, &str, &[u8])] = &[
    (
        "stack_lock",
        "franken-stack.lock",
        include_bytes!("../../../../franken-stack.lock"),
    ),
    (
        "parent",
        "tests/e2e/cargo_parent.py",
        include_bytes!("../../../../tests/e2e/cargo_parent.py"),
    ),
    (
        "script",
        "tests/e2e/bd326_ebb_ioc_harvest.sh",
        include_bytes!("../../../../tests/e2e/bd326_ebb_ioc_harvest.sh"),
    ),
    (
        "driver",
        "tests/e2e/bd326_ebb_ioc_harvest.py",
        include_bytes!("../../../../tests/e2e/bd326_ebb_ioc_harvest.py"),
    ),
    (
        "format",
        "tests/e2e/testlog_v1.py",
        include_bytes!("../../../../tests/e2e/testlog_v1.py"),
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
        "tariff",
        "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml",
        include_bytes!(
            "../../../../crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml"
        ),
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
        "expected01",
        "fixtures/wp15/gtn_ioc_design.expected.ndjson",
        include_bytes!("../../../../fixtures/wp15/gtn_ioc_design.expected.ndjson"),
    ),
    (
        "expected02",
        "fixtures/wp15/nng_c000060_20261001.expected.ndjson",
        include_bytes!("../../../../fixtures/wp15/nng_c000060_20261001.expected.ndjson"),
    ),
    (
        "common",
        "crates/fpline-harvest/tests/ebb_ioc/common.rs",
        include_bytes!("../../../../crates/fpline-harvest/tests/ebb_ioc/common.rs"),
    ),
    (
        "catalog",
        "crates/fpline-harvest/tests/source_common/mod.rs",
        include_bytes!("../../../../crates/fpline-harvest/tests/source_common/mod.rs"),
    ),
    (
        "test",
        "crates/fpline-service/tests/e2e_bd_326.rs",
        include_bytes!("../../../../crates/fpline-service/tests/e2e_bd_326.rs"),
    ),
    (
        "authority",
        "crates/fpline-service/tests/ebb_ioc/proof.rs",
        include_bytes!("../../../../crates/fpline-service/tests/ebb_ioc/proof.rs"),
    ),
    (
        "wire",
        "crates/fpline-service/tests/ebb_ioc/wire.rs",
        include_bytes!("../../../../crates/fpline-service/tests/ebb_ioc/wire.rs"),
    ),
    (
        "evidence",
        "crates/fpline-service/tests/ebb_ioc/evidence.rs",
        include_bytes!("../../../../crates/fpline-service/tests/ebb_ioc/evidence.rs"),
    ),
    (
        "text",
        "crates/fpline-claim/src/untrusted_text.rs",
        include_bytes!("../../../../crates/fpline-claim/src/untrusted_text.rs"),
    ),
    (
        "matcher",
        "crates/fpline-claim/src/untrusted_text/matcher.rs",
        include_bytes!("../../../../crates/fpline-claim/src/untrusted_text/matcher.rs"),
    ),
    (
        "matches",
        "crates/fpline-claim/src/untrusted_text/patterns.rs",
        include_bytes!("../../../../crates/fpline-claim/src/untrusted_text/patterns.rs"),
    ),
    (
        "harvest",
        "crates/fpline-harvest/src/ebb_ioc.rs",
        include_bytes!("../../../../crates/fpline-harvest/src/ebb_ioc.rs"),
    ),
    (
        "service",
        "crates/fpline-service/src/ebb_ioc.rs",
        include_bytes!("../../../../crates/fpline-service/src/ebb_ioc.rs"),
    ),
    (
        "identity",
        "crates/fpline-service/src/ebb_ioc/identity.rs",
        include_bytes!("../../../../crates/fpline-service/src/ebb_ioc/identity.rs"),
    ),
    (
        "rows",
        "crates/fpline-harvest/src/ebb_ioc/rows.rs",
        include_bytes!("../../../../crates/fpline-harvest/src/ebb_ioc/rows.rs"),
    ),
    (
        "layout",
        "crates/fpline-harvest/src/ebb_ioc/layout.rs",
        include_bytes!("../../../../crates/fpline-harvest/src/ebb_ioc/layout.rs"),
    ),
    (
        "reported",
        "crates/fpline-harvest/src/ebb_ioc/reported.rs",
        include_bytes!("../../../../crates/fpline-harvest/src/ebb_ioc/reported.rs"),
    ),
    (
        "route",
        "crates/fpline-harvest/src/ebb_ioc/route.rs",
        include_bytes!("../../../../crates/fpline-harvest/src/ebb_ioc/route.rs"),
    ),
    (
        "plan",
        "crates/fpline-harvest/src/plan.rs",
        include_bytes!("../../../../crates/fpline-harvest/src/plan.rs"),
    ),
    (
        "response",
        "crates/fpline-harvest/src/response.rs",
        include_bytes!("../../../../crates/fpline-harvest/src/response.rs"),
    ),
    (
        "harvest_ioc",
        "crates/fpline-service/src/harvest_ioc.rs",
        include_bytes!("../../../../crates/fpline-service/src/harvest_ioc.rs"),
    ),
    (
        "harvest_store",
        "crates/fpline-service/src/harvest_store.rs",
        include_bytes!("../../../../crates/fpline-service/src/harvest_store.rs"),
    ),
    (
        "harvest_transport",
        "crates/fpline-service/src/harvest_transport.rs",
        include_bytes!("../../../../crates/fpline-service/src/harvest_transport.rs"),
    ),
];

// Step, refusal, catching control, physical host, dispatched GETs, rows.
// Only manual registration is allowed an object without decoded rows.
const TABLE: &[(&str, u16, &str, Pilot, u8, u8)] = &[
    ("fault.unknown", 340, "terms", West, 0, 0),
    ("fault.prohibited", 340, "terms", West, 0, 0),
    ("fault.robots", 341, "robots", West, 0, 0),
    ("fault.archive", 340, "route", West, 0, 0),
    ("fault.key", 342, "keyless", West, 0, 0),
    ("fault.grant", 344, "grant", West, 0, 0),
    ("fault.cease", 347, "cease", West, 0, 0),
    ("plan.wall", 0, "", West, 0, 0),
    ("fault.wall", 342, "access", West, 1, 0),
    ("plan.login", 0, "", West, 0, 0),
    ("fault.login", 342, "access", West, 1, 0),
    ("plan.script", 0, "", West, 0, 0),
    ("fault.script", 340, "posted", West, 1, 0),
    ("plan.drift", 0, "", West, 0, 0),
    ("fault.drift", 242, "schema", West, 1, 0),
    ("plan.a1", 0, "", West, 0, 0),
    ("parse.a1", 0, "", West, 1, 4),
    ("offline.a1", 0, "", West, 0, 4),
    ("fault.lookahead", 208, "vintage", West, 0, 0),
    ("fault.substitution", 344, "tariff_bytes", West, 0, 0),
    ("fault.filer", 242, "filer", West, 0, 0),
    ("fault.scope", 242, "association", West, 0, 0),
    ("fault.link_future", 208, "association_cut", West, 0, 0),
    ("fault.stale", 241, "coverage", West, 0, 0),
    ("offline.stale", 0, "", West, 0, 4),
    ("fault.replay_rights", 344, "replay", West, 0, 0),
    ("plan.a2", 0, "", North, 0, 0),
    ("parse.a2", 0, "", North, 1, 11),
    ("offline.a2", 0, "", North, 0, 11),
    ("plan.b2", 0, "", North, 0, 0),
    ("parse.b2", 0, "", North, 1, 11),
    ("offline.b2", 0, "", North, 0, 11),
    ("plan.b1", 0, "", West, 0, 0),
    ("parse.b1", 0, "", West, 1, 4),
    ("offline.b1", 0, "", West, 0, 4),
    ("plan.redirect", 0, "", West, 0, 0),
    ("observe.redirect", 0, "", West, 1, 0),
    ("fault.redirect", 344, "redirect", West, 0, 0),
    ("fault.retry", 344, "retry", West, 0, 0),
    ("fault.preflight", 344, "preflight", West, 0, 0),
    ("fault.manual", 344, "manual", West, 0, 0),
    ("fault.rollback", 344, "durable_epoch", West, 0, 0),
    ("plan.inflight", 0, "", West, 0, 0),
    ("fault.inflight", 344, "response", West, 1, 0),
    ("plan.retry", 0, "", West, 0, 0),
    ("observe.limit", 0, "", West, 1, 0),
    ("fault.cooldown", 345, "governor", West, 0, 0),
    ("plan.resumed", 0, "", West, 0, 0),
    ("parse.resumed", 0, "", West, 1, 4),
    ("fault.wrong_manual", 344, "content", West, 0, 0),
    ("manual.register", 0, "", West, 0, 0),
    ("offline.manual", 0, "", West, 0, 4),
];

fn digest_file(path: &Path) -> Check<Digest> {
    let mut file = fs::File::open(path)?;
    let mut h = Hasher::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(h.finalize());
        }
        h.update(&buf[..n]);
    }
}
fn get<'a>(v: &'a V, k: &str) -> &'a V {
    v.get(k).expect("missing BD-326 witness field")
}
fn string<'a>(v: &'a V, k: &str) -> &'a str {
    get(v, k).as_str().expect("BD-326 witness string")
}
fn verify(bytes: &[u8]) -> Check {
    let rows = fpline_formats::testlog::decode(bytes)?;
    assert_eq!(rows.len(), TABLE.len() + RUN.len() + 2);
    assert_eq!(fpline_formats::testlog::encode(&rows)?, bytes);
    let mut lines = std::str::from_utf8(bytes)?.lines();
    let mut next = |name: &str| -> Check<V> {
        let row = json(lines.next().ok_or("missing BD-326 step")?.as_bytes())?;
        assert_eq!(string(&row, "step"), name);
        assert_eq!(string(&row, "bead"), BEAD);
        assert_eq!(string(&row, "verdict"), "PASS");
        Ok(row)
    };
    next("run.start")?;
    for (step, bin) in RUN.into_iter().zip(["fplined", PROBE]) {
        let r = next(step)?;
        assert_eq!(string(get(&r, "exec"), "bin"), bin);
        assert_eq!(get(get(&r, "exec"), "exit"), &V::unsigned(0));
        for k in ["expected", "observed"] {
            assert_eq!(get(get(&r, k), "v"), &V::Bool(true));
        }
    }
    for &(step, code, control, pilot, calls, count) in TABLE {
        let row = next(step)?;
        assert_eq!(string(&row, "gate"), GATE);
        assert_eq!(string(&row, "stage"), STAGE);
        assert_eq!(string(&row, "cmp"), "eq");
        assert_eq!(get(&row, "tolerance_id"), &V::Null);
        assert_eq!(string(get(&row, "seed"), "kind"), "lab");
        assert_eq!(string(get(&row, "seed"), "value"), "326");
        let f = match step {
            "fault.unknown" => West.variant("unknown", "posted", GTN),
            "fault.prohibited" => West.variant("prohibited", "posted", GTN),
            "fault.robots" => West.variant("permitted", "blocked", GTN),
            _ => pilot.fixture(),
        };
        let host = match pilot {
            West => "s01",
            North => "s02",
        };
        let inputs = get(&row, "inputs");
        assert_eq!(
            string(inputs, "source_card_digest"),
            format!("blake3:{}", source_card(&f.catalog).unwrap())
        );
        assert_eq!(
            string(inputs, host),
            format!("blake3:{}", hash(pilot.bytes()))
        );
        let raw = if count > 0 || step == "manual.register" {
            proof::sha(pilot.bytes()).to_hex()
        } else {
            "none".into()
        };
        assert_eq!(string(get(&row, "expected"), "src"), "spec:BD-326");
        for k in ["expected", "observed"] {
            let val = get(&row, k);
            assert_eq!(string(val, "t"), "map");
            let map = get(val, "v");
            assert!(matches!(map,V::Object(fields) if fields.len()==5));
            for (key, t, want) in [
                ("host_id", "str", host.into()),
                ("raw_object_sha256", "str", raw.clone()),
                ("calls", "int", calls.to_string()),
                ("row_count", "int", count.to_string()),
                ("code", "int", code.to_string()),
            ] {
                let field = get(map, key);
                assert_eq!(string(field, "t"), t);
                assert_eq!(string(field, "v"), want, "{step} {k} {key}");
            }
        }
        if code == 0 {
            assert_eq!(string(&row, "decision"), "accepted");
            assert_eq!(get(&row, "refusal"), &V::Null);
            assert_eq!(get(&row, "fault"), &V::Null);
        } else {
            assert_eq!(string(&row, "decision"), "caught");
            assert_eq!(
                string(get(&row, "refusal"), "code"),
                format!("FPLINE-REF-{code}")
            );
            let fault = get(&row, "fault");
            assert_eq!(string(fault, "class"), step.strip_prefix("fault.").unwrap());
            assert_eq!(string(fault, "control"), control);
        }
    }
    next("run.end")?;
    assert!(lines.next().is_none());
    Ok(())
}

#[test]
fn posted_indexes_and_denials_survive_offline_replay() -> Check {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let probe = env::current_exe()?.canonicalize()?;
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined")).canonicalize()?;
    let tool = digest_file(&probe)?;
    let binaries = BTreeMap::from([
        (PROBE.to_owned(), format!("blake3:{tool}")),
        (
            "fplined".to_owned(),
            format!("blake3:{}", digest_file(&daemon)?),
        ),
    ]);
    let work = fresh();
    let output = env::var_os("FPLINE_TESTLOG_OUT")
        .map_or_else(|| work.join("index.ndjson"), |p| repo.join(p));
    let store = work.join("evidence.cas");
    let mut cas = CasStore::open(&store)?;
    let mut roots = BTreeMap::new();
    let mut pins: BTreeMap<String, String> = BTreeMap::new();
    for &(key, path, source) in FILES {
        assert_eq!(fs::read(repo.join(path))?, source, "changed input {key}");
        pins.insert(key.into(), format!("blake3:{}", hash(source)));
        let (saved, _) = cas.put_bytes(source)?;
        assert!(roots.insert(key, saved.root).is_none());
    }
    let fixtures = ["s01", "s02", "expected01", "expected02", "tariff"]
        .map(|k| pins[k].as_str())
        .join("\n");
    pins.insert(
        "fixtures".into(),
        format!("blake3:{}", hash(fixtures.as_bytes())),
    );
    let classes = TABLE
        .iter()
        .filter_map(|&(step, code, control, _, _, _)| {
            let name = step.strip_prefix("fault.")?;
            Some(MutationClassEntry {
                class_id: name.into(),
                description: format!("Posted index {name}"),
                kind: MutationKind::Deterministic,
                trials: 1,
                seed_rule: "lab 326".into(),
                applicability: "BD-326 synthetic index only".into(),
                fixture_digest: hash(GTN),
                capture_record_id: format!("BD-326/design/v1/{name}"),
                inputs: vec![],
                controls: vec![ControlId::new(control)],
                ka_check: Some(step.into()),
                expected_refusal_code: Some(code),
                in_gate_rb04_denominator: false,
                owner_bead: BEAD.into(),
            })
        })
        .collect();
    let library = MutationLibrary::build(
        "bd326-ioc-v1",
        tool,
        hash(include_bytes!("../../../../registries/gates.toml")),
        classes,
    )?;
    let reg = LibraryRegistry::new().register_in_cas(&mut cas, library)?;
    assert_eq!(
        cas.get_verified(reg.cas_root)?.1,
        reg.library.canonical_bytes()
    );
    pins.insert("mutation_library".into(), reg.library.digest_prefixed());
    pins.insert("mutation_cas".into(), format!("blake3:{}", reg.cas_root));
    let mut ctx = ValidationContext {
        fault_library: Some(&reg.library),
        known_fixture_bins: binaries.keys().cloned().collect(),
        expected_bin_digests: binaries,
        expected_inputs: pins,
        require_exec_steps: RUN.into_iter().map(str::to_owned).collect(),
        require_fault_steps: TABLE
            .iter()
            .filter(|t| t.1 != 0)
            .map(|t| t.0.to_owned())
            .collect(),
        canaries: BTreeSet::from(
            [
                "west.invalid",
                "north.invalid",
                "Basin, One",
                "Example One",
                "C000516",
                "C000060",
            ]
            .map(str::to_owned),
        ),
        ..ValidationContext::default()
    };
    let run = Command::new("bash")
        .current_dir(&repo)
        .arg(SCRIPT)
        .env("FPLINED_BIN", &daemon)
        .env("FPLINE_BD326_PROBE", &probe)
        .env("FPLINE_BD326_TRIALS", reg.library.to_v10_json())
        .env("FPLINE_BD326_CAS", reg.cas_root.to_hex())
        .env("FPLINE_TESTLOG_OUT", &output)
        .output()?;
    if !run.status.success() {
        return Err(format!(
            "{BEAD} loopback failed {} in {}. No gate receipt. {}",
            run.status,
            work.display(),
            String::from_utf8_lossy(&run.stderr)
        )
        .into());
    }
    let summary = json(&run.stdout)?;
    assert_eq!(string(&summary, "verdict"), "PASS");
    assert_eq!(get(&summary, "eligible"), &V::Bool(false));
    let bytes = fs::read(&output)?;
    verify(&bytes)?;
    let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
    assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
    assert_eq!(string(&summary, "log_digest"), receipt.raw_log_digest);
    assert_eq!(string(&summary, "trace_digest"), receipt.trace_digest);
    // Version 1 is the initial schema. Neither a fictitious v0 reader nor
    // forward acceptance can issue a receipt for an incompatible witness.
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
    let changed = std::str::from_utf8(&bytes)?.replacen(
        ctx.expected_inputs["s01"].as_str(),
        &format!("blake3:{}", hash(b"other index")),
        1,
    );
    assert_ne!(changed.as_bytes(), bytes);
    assert!(append_validated_log(changed.as_bytes(), &mut cas, &ctx).is_err());
    drop(cas);
    CasStore::inspect_existing(&store, |cas| -> Check {
        for &(key, _, source) in FILES {
            assert_eq!(cas.get_verified(roots[key])?.1, source);
        }
        let restored = receipt.restore_verified(cas, &ctx)?;
        verify(&restored)
    })??;
    println!(
        "{BEAD} synthetic only. cases={} log={} trace={} validation={} store={}",
        TABLE.len(),
        receipt.log_digest,
        receipt.trace_digest,
        receipt.validator_report_digest,
        store.display()
    );
    Ok(())
}
