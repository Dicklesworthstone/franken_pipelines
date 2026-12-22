//! The process test verifies its own ordered case table independently of
//! the driver's counts. Only a validated, re-read public log enters CAS.
use super::{
    lab::{at, string},
    *,
};
use fpline_core::hash::Hasher;
use fpline_coupon::{
    mutation::{ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary},
    testlog::{ValidationContext, append_validated_log, validate_log_bytes},
};
use fpline_object::CasStore;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    process::Command,
};
type Check<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const PROBE: &str = "e2e_bd_148";
const SCRIPT: &str = "tests/e2e/bd148_scored_custody.sh";
const FILES: &[(&str, &str, &[u8])] = &[
    (
        "fixtures",
        "fixtures/gym/score_record/v0/pre_retirement_actor.json",
        include_bytes!("../../../../fixtures/gym/score_record/v0/pre_retirement_actor.json"),
    ),
    (
        "seal",
        "fixtures/gym/seal_receipt/v0/pre_retirement_sealed.bin",
        include_bytes!("../../../../fixtures/gym/seal_receipt/v0/pre_retirement_sealed.bin"),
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
        "profiles",
        "registries/m1/build_profiles.toml",
        include_bytes!("../../../../registries/m1/build_profiles.toml"),
    ),
    (
        "authenticator",
        "crates/fpline-core/src/hash.rs",
        include_bytes!("../../../../crates/fpline-core/src/hash.rs"),
    ),
    (
        "stack_lock",
        "franken-stack.lock",
        include_bytes!("../../../../franken-stack.lock"),
    ),
    (
        "script",
        "tests/e2e/bd148_scored_custody.sh",
        include_bytes!("../../../../tests/e2e/bd148_scored_custody.sh"),
    ),
    (
        "driver",
        "tests/e2e/bd148_scored_custody.py",
        include_bytes!("../../../../tests/e2e/bd148_scored_custody.py"),
    ),
    (
        "cargo_parent",
        "tests/e2e/cargo_parent.py",
        include_bytes!("../../../../tests/e2e/cargo_parent.py"),
    ),
    (
        "testlog",
        "tests/e2e/testlog_v1.py",
        include_bytes!("../../../../tests/e2e/testlog_v1.py"),
    ),
    (
        "host",
        "crates/fpline-service/tests/e2e_bd_148.rs",
        include_bytes!("../../../../crates/fpline-service/tests/e2e_bd_148.rs"),
    ),
    (
        "lab",
        "crates/fpline-service/tests/custody/lab.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/lab.rs"),
    ),
    (
        "probe",
        "crates/fpline-service/tests/custody/probe.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/probe.rs"),
    ),
    (
        "lifecycle",
        "crates/fpline-service/tests/custody/lifecycle.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/lifecycle.rs"),
    ),
    (
        "evidence",
        "crates/fpline-service/tests/custody/evidence.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/evidence.rs"),
    ),
    (
        "scorer",
        "crates/fpline-service/src/bin/fpline-scored.rs",
        include_bytes!("../../../../crates/fpline-service/src/bin/fpline-scored.rs"),
    ),
    (
        "socket",
        "crates/fpline-service/src/scored/mod.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/mod.rs"),
    ),
    (
        "journal",
        "crates/fpline-service/src/scored/journal.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/journal.rs"),
    ),
    (
        "storage",
        "crates/fpline-service/src/gym_storage.rs",
        include_bytes!("../../../../crates/fpline-service/src/gym_storage.rs"),
    ),
    (
        "service_main",
        "crates/fpline-service/src/main.rs",
        include_bytes!("../../../../crates/fpline-service/src/main.rs"),
    ),
    (
        "daemon",
        "crates/fpline-service/src/daemon.rs",
        include_bytes!("../../../../crates/fpline-service/src/daemon.rs"),
    ),
    (
        "framing",
        "crates/fpline-service/src/socket.rs",
        include_bytes!("../../../../crates/fpline-service/src/socket.rs"),
    ),
    (
        "gateway",
        "crates/fpline-service/src/gym_gateway.rs",
        include_bytes!("../../../../crates/fpline-service/src/gym_gateway.rs"),
    ),
    (
        "enrollment",
        "crates/fpline-service/src/gym_gateway/enrollment.rs",
        include_bytes!("../../../../crates/fpline-service/src/gym_gateway/enrollment.rs"),
    ),
    (
        "timestamp_verify",
        "crates/fpline-forecast/src/receipt_verify.rs",
        include_bytes!("../../../../crates/fpline-forecast/src/receipt_verify.rs"),
    ),
    (
        "catalog_check",
        "crates/fpline-cli/catalog/check.schema.json",
        include_bytes!("../../../../crates/fpline-cli/catalog/check.schema.json"),
    ),
    (
        "cli",
        "crates/fpline-cli/src/client.rs",
        include_bytes!("../../../../crates/fpline-cli/src/client.rs"),
    ),
    (
        "catalog",
        "crates/fpline-cli/src/catalog.rs",
        include_bytes!("../../../../crates/fpline-cli/src/catalog.rs"),
    ),
    (
        "verbs",
        "crates/fpline-cli/catalog/verbs.toml",
        include_bytes!("../../../../crates/fpline-cli/catalog/verbs.toml"),
    ),
    (
        "outputs",
        "crates/fpline-cli/catalog/outputs.json",
        include_bytes!("../../../../crates/fpline-cli/catalog/outputs.json"),
    ),
    (
        "scored_mod",
        "crates/fpline-gym-scored/src/custody/mod.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/mod.rs"),
    ),
    (
        "scored_authority",
        "crates/fpline-gym-scored/src/custody/authority.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/authority.rs"),
    ),
    (
        "scored_protocol",
        "crates/fpline-gym-scored/src/custody/protocol.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/protocol.rs"),
    ),
    (
        "scored_engine",
        "crates/fpline-gym-scored/src/custody/engine.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/engine.rs"),
    ),
    (
        "scored_manifest",
        "crates/fpline-gym-scored/src/custody/manifest.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/manifest.rs"),
    ),
];
const TRIALS: &[(&str, &str, Option<u16>)] = &[
    ("changed_attempt", "receipt_binding", Some(613)),
    ("below_minimum", "allowance_floor", Some(613)),
    ("restart", "durable_draw", None),
];
// None denotes a positive Boolean assertion, not a missing expectation.
const CASES: &[(&str, Option<i32>)] = &[
    ("exec.provision", Some(0)),
    ("admission.missing", Some(609)),
    ("admission.freeze", Some(612)),
    ("exec.check_unpinned", Some(0)),
    ("preflight.unpinned", None),
    ("exec.estimate", Some(0)),
    ("budget.checked", None),
    ("exec.check_valid", Some(0)),
    ("preflight.ready", None),
    ("exec.check_invalid", Some(0)),
    ("preflight.independent", None),
    ("admission.before_commit", Some(612)),
    ("exec.world", Some(305)),
    ("exec.register", Some(0)),
    ("exec.register_again", Some(0)),
    ("arm.same", None),
    ("exec.check_slot", Some(0)),
    ("preflight.slot", None),
    ("exec.changed_body", Some(560)),
    ("exec.check_enrolled", Some(0)),
    ("preflight.enrolled", None),
    ("admission.no_slot", Some(613)),
    ("fault.changed_attempt", Some(613)),
    ("fault.below_minimum", Some(613)),
    ("admission.still_unfunded", Some(613)),
    ("admission.no_draw", None),
    ("exec.cut", Some(-9)),
    ("exec.check_offline", Some(0)),
    ("preflight.offline", None),
    ("exec.enrollment_gateway", Some(0)),
    ("fault.restart", None),
    ("admission.before_stamp", Some(612)),
    ("commit.published", None),
    ("commit.same", None),
    ("admission.bound", None),
    ("exec.early_receipt", Some(604)),
    ("actor.critic", Some(602)),
    ("actor.evaluation", Some(602)),
    ("actor.key", Some(601)),
    ("isolation.read", None),
    ("isolation.write", None),
    ("isolation.enumerate", None),
    ("isolation.environment", None),
    ("isolation.attach_permission", None),
    ("isolation.executables", None),
    ("isolation.clock_privilege", None),
    ("exec.receipt", Some(0)),
    ("seal.signature", None),
    ("actor.unretired", Some(601)),
    ("reviewer.unretired", Some(601)),
    ("release.retired", None),
    ("opening.verified", None),
    ("actor.retired", Some(601)),
    ("exec.final_receipt", Some(0)),
    ("seal.stable", None),
    ("exec.receipt_gateway", Some(0)),
    ("exec.shadow_budget", Some(305)),
    ("exec.shadow_check", Some(305)),
    ("exec.shadow_register", Some(305)),
    ("exec.shadow_receipt", Some(0)),
    ("seal.shadow", None),
    ("exec.shadow_gateway", Some(0)),
    ("exec.advisory_budget", Some(305)),
    ("exec.advisory_check", Some(305)),
    ("exec.advisory_register", Some(305)),
    ("exec.advisory_receipt", Some(0)),
    ("seal.advisory", None),
    ("exec.advisory_gateway", Some(0)),
    ("scorer.stopped", None),
    ("exec.scorer", Some(0)),
];

fn executable_digest(path: &Path) -> Check<Digest> {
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
fn verify_steps(bytes: &[u8], published: &str) -> Check {
    let rows = fpline_formats::testlog::decode(bytes)?;
    assert_eq!(rows.len(), CASES.len() + 2);
    assert_eq!(fpline_formats::testlog::encode(&rows)?, bytes);
    let mut lines = std::str::from_utf8(bytes)?.lines();
    let head = parse(lines.next().ok_or("no run header")?.as_bytes())?;
    assert_eq!(string(&head, "step"), "run.start");
    for &(step, code) in CASES {
        let line = parse(lines.next().ok_or("missing custody row")?.as_bytes())?;
        assert_eq!(string(&line, "step"), step);
        assert_eq!(string(&line, "bead"), "BD-148");
        assert_eq!(string(&line, "gate"), "GATE-GYM-SEAL-01");
        assert_eq!(string(&line, "cmp"), "eq");
        assert_eq!(string(&line, "verdict"), "PASS");
        let seed = at(&line, "seed");
        assert_eq!(string(seed, "kind"), "commitment");
        assert_eq!(string(seed, "value"), published);
        let expected = at(&line, "expected");
        let observed = at(&line, "observed");
        assert_eq!(string(expected, "src"), "spec:BD-148");
        let want = code.map_or(V::Bool(true), |x| V::string(x.to_string()));
        for side in [expected, observed] {
            assert_eq!(
                string(side, "t"),
                if code.is_some() { "int" } else { "bool" }
            );
            assert_eq!(at(side, "v"), &want);
        }
        if let Some(n) = code.filter(|x| *x > 0) {
            assert_eq!(
                string(at(&line, "refusal"), "code"),
                format!("FPLINE-REF-{n}")
            );
        } else {
            assert_eq!(at(&line, "refusal"), &V::Null);
        }
        if let Some(kind) = step.strip_prefix("fault.") {
            let trial = TRIALS
                .iter()
                .find(|(k, _, _)| *k == kind)
                .ok_or("unregistered fault")?;
            assert_eq!(string(&line, "decision"), "caught");
            assert_eq!(string(at(&line, "fault"), "control"), trial.1);
            assert_eq!(string(at(&line, "fault"), "class"), kind);
        } else {
            assert_eq!(at(&line, "fault"), &V::Null);
            assert_eq!(
                string(&line, "decision"),
                if code.is_some_and(|n| n > 0) {
                    "refused"
                } else {
                    "accepted"
                }
            );
        }
        if step.starts_with("exec.") {
            let exec = at(&line, "exec");
            let bin = match step {
                "exec.provision" => PROBE,
                "exec.scorer" | "exec.cut" => "fpline-scored",
                "exec.enrollment_gateway"
                | "exec.receipt_gateway"
                | "exec.shadow_gateway"
                | "exec.advisory_gateway" => "fplined",
                _ => "fpline",
            };
            assert_eq!(string(exec, "bin"), bin);
            if step == "exec.cut" {
                assert_eq!(at(exec, "signal"), &V::unsigned(9));
                assert_eq!(string(exec, "outcome"), "signal");
            } else {
                let refused = code.is_some_and(|n| n > 0);
                let expected_exit = match code {
                    Some(560) => 6,
                    _ if refused => 7,
                    _ => 0,
                };
                assert_eq!(at(exec, "exit"), &V::unsigned(expected_exit));
                if bin == "fpline" {
                    assert_eq!(
                        string(exec, "envelope_event"),
                        if refused { "refusal" } else { "result" }
                    );
                }
            }
        }
    }
    let end = parse(lines.next().ok_or("missing run footer")?.as_bytes())?;
    assert_eq!(string(&end, "step"), "run.end");
    assert_eq!(string(&end, "verdict"), "PASS");
    assert!(lines.next().is_none());
    Ok(())
}

#[test]
fn isolated_scorer_and_gateway() -> Check {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let probe = env::current_exe()?.canonicalize()?;
    let scorer = Path::new(env!("CARGO_BIN_EXE_fpline-scored")).canonicalize()?;
    let gateway = PathBuf::from(
        env::var_os("FPLINED_BIN").ok_or("BD-148 needs a separate m1-gateway FPLINED_BIN")?,
    )
    .canonicalize()?;
    let cli =
        PathBuf::from(env::var_os("FPLINE_BIN").ok_or("BD-148 needs the m1-gateway FPLINE_BIN")?)
            .canonicalize()?;
    if gateway.parent() == scorer.parent() {
        return Err("scorer and gateway require separate build outputs".into());
    }
    for name in [
        "FPLINE_BD148_ACTOR_UID",
        "FPLINE_BD148_SCORER_UID",
        "FPLINE_BD148_GROUP",
    ] {
        if env::var(name)
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .is_none_or(|n| n == 0)
        {
            return Err(format!("BD-148 needs an isolated Linux lab with {name}").into());
        }
    }
    let mut binaries = BTreeMap::new();
    for (bin, path) in [
        (PROBE, &probe),
        ("fpline-scored", &scorer),
        ("fplined", &gateway),
        ("fpline", &cli),
    ] {
        binaries.insert(
            bin.to_owned(),
            format!("blake3:{}", executable_digest(path)?),
        );
    }
    let work = scratch();
    let output = env::var_os("FPLINE_TESTLOG_OUT")
        .map_or_else(|| work.join("custody.ndjson"), |p| repo.join(p));
    let store = work.join("logs.cas");
    let mut cas = CasStore::open(&store)?;
    let mut roots = BTreeMap::new();
    let mut pins = BTreeMap::new();
    for &(key, path, source) in FILES {
        assert_eq!(fs::read(repo.join(path))?, source, "changed input {key}");
        pins.insert(key.into(), format!("blake3:{}", hash(source)));
        let (saved, _) = cas.put_bytes(source)?;
        assert!(roots.insert(key, saved.root).is_none());
    }
    pins.insert(
        "world".into(),
        format!("blake3:{}", hash(b"sim.wabcdef.1234abcd")),
    );
    let classes = TRIALS
        .iter()
        .map(|&(name, control, expected)| MutationClassEntry {
            class_id: name.into(),
            description: format!("Custody boundary {name}"),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "commitment after signed publication".into(),
            applicability: "BD-148 signed lab custody only".into(),
            fixture_digest: hash(lab::LAB_SCORE),
            capture_record_id: format!("BD-148/lab/v1/{name}"),
            inputs: vec![],
            controls: vec![ControlId::new(control)],
            ka_check: Some(format!("fault.{name}")),
            expected_refusal_code: expected,
            in_gate_rb04_denominator: false,
            owner_bead: "BD-148".into(),
        })
        .collect();
    let library = MutationLibrary::build(
        "bd148-custody-v1",
        executable_digest(&probe)?,
        hash(include_bytes!("../../../../registries/gates.toml")),
        classes,
    )?;
    let registered = LibraryRegistry::new().register_in_cas(&mut cas, library)?;
    assert_eq!(
        cas.get_verified(registered.cas_root)?.1,
        registered.library.canonical_bytes()
    );
    pins.insert(
        "mutation_library".into(),
        registered.library.digest_prefixed(),
    );
    pins.insert(
        "mutation_cas".into(),
        format!("blake3:{}", registered.cas_root),
    );
    let mut ctx = ValidationContext {
        fault_library: Some(&registered.library),
        known_fixture_bins: binaries.keys().cloned().collect(),
        expected_bin_digests: binaries,
        expected_inputs: pins,
        require_exec_steps: CASES
            .iter()
            .filter(|(s, _)| s.starts_with("exec."))
            .map(|(s, _)| s.to_string())
            .collect(),
        require_fault_steps: TRIALS
            .iter()
            .map(|(s, _, _)| format!("fault.{s}"))
            .collect(),
        canaries: BTreeSet::from([
            "lab_private_member_48".into(),
            "lab_private_E5".into(),
            "70123456".into(),
        ]),
        ..ValidationContext::default()
    };
    let run = Command::new("bash")
        .current_dir(&repo)
        .arg(SCRIPT)
        .env("FPLINE_SCORED_BIN", &scorer)
        .env("FPLINE_BD148_PROBE", &probe)
        .env("FPLINED_BIN", &gateway)
        .env("FPLINE_BIN", &cli)
        .env("FPLINE_BD148_TRIALS", registered.library.to_v10_json())
        .env("FPLINE_BD148_CAS", registered.cas_root.to_hex())
        .env("FPLINE_TESTLOG_OUT", &output)
        .output()?;
    if !run.status.success() {
        return Err(format!(
            "BD-148 isolated process check {} in {}. No gate receipt.",
            run.status,
            work.display()
        )
        .into());
    }
    let summary = parse(&run.stdout)?;
    assert_eq!(string(&summary, "verdict"), "PASS");
    assert_eq!(at(&summary, "eligible"), &V::Bool(false));
    let commitment = string(&summary, "commitment");
    assert!(
        Digest::parse_hex(
            commitment
                .strip_prefix("blake3:")
                .ok_or("missing commitment")?
        )
        .is_ok()
    );
    let bytes = fs::read(&output)?;
    verify_steps(&bytes, commitment)?;
    let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
    assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
    assert_eq!(string(&summary, "log_digest"), receipt.raw_log_digest);
    assert_eq!(string(&summary, "trace_digest"), receipt.trace_digest);
    // Testlog 1 is the initial schema. There is no supported v0 reader.
    for invalid in ["fpline.testlog/0", "fpline.testlog/2"] {
        let bad = std::str::from_utf8(&bytes)?.replacen("fpline.testlog/1", invalid, 1);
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
        ctx.expected_inputs["registry"].as_str(),
        &format!("blake3:{}", hash(b"other refusal registry")),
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
        verify_steps(&restored, commitment)
    })??;
    println!(
        "BD-148 private lab only. cases={} log={} trace={} validation={} store={}",
        CASES.len(),
        receipt.log_digest,
        receipt.trace_digest,
        receipt.validator_report_digest,
        store.display()
    );
    Ok(())
}
