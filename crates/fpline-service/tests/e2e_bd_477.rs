//! Conditional synthetic D-24 comparison. The Rust candidate has no access
//! to the independent answers. Keep the candidate and witness in distinct
//! CAS objects and verify both again on replay.
#![forbid(unsafe_code)]
#[path = "continuation/controls.rs"]
mod controls;
#[path = "continuation/probe.rs"]
mod probe;

use fpline_core::hash::{Digest, Hasher, hash};
use fpline_coupon::{
    mutation::{
        ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary,
        RegisteredLibrary,
    },
    testlog::{ValidationContext, append_validated_log},
};
use fpline_formats::json::{Value as V, encode_sorted, parse};
use fpline_gym_scored::continuation::REGISTRATION;
use fpline_object::CasStore;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

type Check<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const BIN: &str = "e2e_bd_477";
const SCRIPT: &str = "tests/e2e/bd477_replay.sh";
const LAW: &[u8] = include_bytes!("../../../fixtures/gym/dated_event/v1/registration.json");
const EXPECTED: &str = "e527ca2cc96528507922c5bc2ba7132dca2e5431fb2ec93d28b70785edaf6c4b";
const ORACLE: &str = "d302b4937e89335747f822f704003f793f58561868487480be5a2657aa7d6634";
const FILES: &[(&str, &str, &[u8])] = &[
    (
        "fixtures",
        "fixtures/gym/dated_event/v1/registration.json",
        include_bytes!("../../../fixtures/gym/dated_event/v1/registration.json"),
    ),
    (
        "answers",
        "fixtures/gym/dated_event/v1/answers.json",
        include_bytes!("../../../fixtures/gym/dated_event/v1/answers.json"),
    ),
    (
        "registry",
        "registries/refusals.toml",
        include_bytes!("../../../registries/refusals.toml"),
    ),
    (
        "gates",
        "registries/gates.toml",
        include_bytes!("../../../registries/gates.toml"),
    ),
    (
        "stack_lock",
        "franken-stack.lock",
        include_bytes!("../../../franken-stack.lock"),
    ),
    (
        "script",
        "tests/e2e/bd477_replay.sh",
        include_bytes!("../../../tests/e2e/bd477_replay.sh"),
    ),
    (
        "driver",
        "tests/e2e/bd477_replay.py",
        include_bytes!("../../../tests/e2e/bd477_replay.py"),
    ),
    (
        "oracle",
        "tests/e2e/bd351_full_cash.py",
        include_bytes!("../../../tests/e2e/bd351_full_cash.py"),
    ),
    (
        "cargo_parent",
        "tests/e2e/cargo_parent.py",
        include_bytes!("../../../tests/e2e/cargo_parent.py"),
    ),
    (
        "testlog",
        "tests/e2e/testlog_v1.py",
        include_bytes!("../../../tests/e2e/testlog_v1.py"),
    ),
    (
        "host",
        "crates/fpline-service/tests/e2e_bd_477.rs",
        include_bytes!("../../../crates/fpline-service/tests/e2e_bd_477.rs"),
    ),
    (
        "probe",
        "crates/fpline-service/tests/continuation/probe.rs",
        include_bytes!("../../../crates/fpline-service/tests/continuation/probe.rs"),
    ),
    (
        "controls",
        "crates/fpline-service/tests/continuation/controls.rs",
        include_bytes!("../../../crates/fpline-service/tests/continuation/controls.rs"),
    ),
    (
        "kernel",
        "crates/fpline-gym-scored/src/lib.rs",
        include_bytes!("../../../crates/fpline-gym-scored/src/lib.rs"),
    ),
    (
        "valuation_mod",
        "crates/fpline-gym-scored/src/continuation/mod.rs",
        include_bytes!("../../../crates/fpline-gym-scored/src/continuation/mod.rs"),
    ),
    (
        "valuation_cash",
        "crates/fpline-gym-scored/src/continuation/cash.rs",
        include_bytes!("../../../crates/fpline-gym-scored/src/continuation/cash.rs"),
    ),
    (
        "valuation_clocks",
        "crates/fpline-gym-scored/src/continuation/clocks.rs",
        include_bytes!("../../../crates/fpline-gym-scored/src/continuation/clocks.rs"),
    ),
    (
        "valuation_decision",
        "crates/fpline-gym-scored/src/continuation/decision.rs",
        include_bytes!("../../../crates/fpline-gym-scored/src/continuation/decision.rs"),
    ),
    (
        "valuation_fixtures",
        "crates/fpline-gym-scored/src/continuation/fixtures.rs",
        include_bytes!("../../../crates/fpline-gym-scored/src/continuation/fixtures.rs"),
    ),
    (
        "valuation_market",
        "crates/fpline-gym-scored/src/continuation/market.rs",
        include_bytes!("../../../crates/fpline-gym-scored/src/continuation/market.rs"),
    ),
    (
        "valuation_receipt",
        "crates/fpline-gym-scored/src/continuation/receipt.rs",
        include_bytes!("../../../crates/fpline-gym-scored/src/continuation/receipt.rs"),
    ),
];

#[test]
#[ignore = "the script starts this probe in an independent process"]
fn bd477_candidate() -> Check {
    let bytes = encode_sorted(&probe::candidate(LAW)?)?;
    println!("FPLINE_BD477_CANDIDATE:{}", String::from_utf8(bytes)?);
    Ok(())
}

fn executable_digest(probe: &Path) -> Check<Digest> {
    let mut f = fs::File::open(probe)?;
    let mut h = Hasher::new();
    let mut block = [0; 65536];
    loop {
        let count = f.read(&mut block)?;
        if count == 0 {
            return Ok(h.finalize());
        }
        h.update(&block[..count]);
    }
}

fn register(cas: &mut CasStore, bin: Digest, gates: Digest) -> Check<RegisteredLibrary> {
    let entries = controls::TRIALS
        .iter()
        .map(|&(name, hold)| MutationClassEntry {
            class_id: name.to_owned(),
            description: format!("Continuation counterexample {name}"),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "none: registered finite case".into(),
            applicability: "GATE-GYM-TV-01 D-24 candidate controls only".into(),
            fixture_digest: hash(LAW),
            capture_record_id: format!("BD-477/registered/v1/{name}"),
            inputs: vec![],
            controls: vec![ControlId::new(hold.control())],
            ka_check: Some(format!("fault.{name}")),
            expected_refusal_code: None,
            in_gate_rb04_denominator: false,
            owner_bead: "BD-477".into(),
        })
        .collect();
    let library = MutationLibrary::build("bd477-continuation-v1", bin, gates, entries)?;
    let reg = LibraryRegistry::new().register_in_cas(cas, library)?;
    assert_eq!(
        cas.get_verified(reg.cas_root)?.1,
        reg.library.canonical_bytes()
    );
    Ok(reg)
}

fn required_steps() -> BTreeSet<String> {
    let mut out = BTreeSet::from(
        [
            "run.start",
            "run.end",
            "exec.continuation",
            "cash.conditional",
            "cash.rate_stress",
            "refusal.replay",
            "decision.stability",
            "evidence.scope",
            "evidence.decision",
        ]
        .map(String::from),
    );
    for rule in ["fixed_delivery", "full_true_up"] {
        out.insert(format!("states.{rule}"));
        for policy in ["scheduled", "least_cost"] {
            for n in 1..=3 {
                out.insert(format!("paired.{rule}.{policy}.r{n}"));
            }
            for shock in ["ordinary", "strained"] {
                for arm in ["upgrade", "retain"] {
                    out.insert(format!("cash.{rule}.{policy}.{shock}.{arm}"));
                }
            }
        }
    }
    for n in 1..=3 {
        out.insert(format!("renewal.r{n}"));
    }
    for case in [
        "adequate",
        "on_time",
        "absent",
        "late",
        "exception",
        "resolved_exception",
        "notice_alone",
    ] {
        out.insert(format!("clocks.{case}"));
    }
    for case in [
        "build.prudent",
        "build.imprudent",
        "latent.prevent",
        "latent.wait",
        "anomalies.early",
        "anomalies.scheduled",
        "anomalies.least_cost",
    ] {
        out.insert(format!("cash.{case}"));
    }
    for name in ["inside", "boundary", "after", "trigger"] {
        for arm in ["offer", "stay"] {
            out.insert(format!("cash.reset.{name}.{arm}"));
        }
    }
    for case in [
        "automatic_discovery",
        "short_horizon",
        "missing_law",
        "material_tail",
        "changed_bound",
        "infeasible",
    ] {
        out.insert(format!("withheld.{case}"));
    }
    for (key, _) in controls::TRIALS {
        out.insert(format!("fault.{key}"));
    }
    out
}

fn text<'a>(v: &'a V, k: &str) -> Check<&'a str> {
    v.get(k)
        .and_then(V::as_str)
        .ok_or_else(|| format!("missing {k}").into())
}
fn verify_steps(bytes: &[u8], candidate: Digest, decision: &str) -> Check {
    let mut need = required_steps();
    for raw in std::str::from_utf8(bytes)?.lines() {
        let line = parse(raw.as_bytes())?;
        let step = text(&line, "step")?;
        assert!(need.remove(step), "unexpected or repeated step {step}");
        assert_eq!(text(&line, "verdict")?, "PASS");
        if matches!(step, "run.start" | "run.end") {
            continue;
        }
        assert_eq!(text(&line, "gate")?, "GATE-GYM-TV-01");
        assert_eq!(line.get("stage"), Some(&V::Null));
        let inputs = line.get("inputs").ok_or("missing input digests")?;
        assert_eq!(text(inputs, "candidate")?, format!("blake3:{candidate}"));
        assert_eq!(text(inputs, "answers")?, format!("blake3:{EXPECTED}"));
        assert_eq!(text(inputs, "oracle")?, format!("blake3:{ORACLE}"));
        assert_eq!(text(inputs, "fixtures")?, format!("blake3:{REGISTRATION}"));
        let expected = line.get("expected").ok_or("expected")?;
        let observed = line.get("observed").ok_or("observed")?;
        assert_eq!(text(&line, "cmp")?, "eq");
        assert_eq!(text(expected, "src")?, "spec:BD-477");
        assert_eq!(expected.get("t"), observed.get("t"));
        assert_eq!(expected.get("v"), observed.get("v"));
        if step == "evidence.decision" {
            assert_eq!(text(observed, "v")?, decision);
        }
        if let Some(key) = step.strip_prefix("fault.") {
            let (_, hold) = controls::TRIALS
                .iter()
                .find(|(k, _)| *k == key)
                .ok_or("unknown trial")?;
            assert_eq!(text(observed, "v")?, hold.control());
            let fault = line.get("fault").ok_or("missing fault")?;
            assert_eq!(text(fault, "class")?, key);
            assert_eq!(text(fault, "control")?, hold.control());
            assert_eq!(text(&line, "decision")?, "caught");
        }
        if step == "refusal.replay" {
            assert_eq!(
                text(line.get("refusal").ok_or("missing refusal")?, "code")?,
                "FPLINE-REF-614"
            );
        }
    }
    assert!(need.is_empty(), "unverified controls {need:?}");
    Ok(())
}

#[test]
fn dated_event_continuation_replay() -> Check {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let binary = env::current_exe()?.canonicalize()?;
    let bin = executable_digest(&binary)?;
    let dir = env::var_os("BIG_SCRATCH")
        .map_or_else(env::temp_dir, PathBuf::from)
        .join(format!(
            "bd477-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)?
                .as_nanos()
        ));
    fs::create_dir(&dir)?;
    let first = env::var_os("FPLINE_TESTLOG_OUT")
        .map_or_else(|| dir.join("first.ndjson"), |s| repo.join(s));
    let store = dir.join("evidence.cas");
    let mut cas = CasStore::open(&store)?;
    let mut pins = BTreeMap::new();
    let mut roots = BTreeMap::new();
    assert_eq!(hash(LAW).to_hex(), REGISTRATION);
    for &(role, path, bytes) in FILES {
        assert_eq!(
            fs::read(repo.join(path))?,
            bytes,
            "compiled source mismatch {role}"
        );
        pins.insert(role.to_owned(), format!("blake3:{}", hash(bytes)));
        let (saved, _) = cas.put_bytes(bytes)?;
        assert!(roots.insert(role, saved.root).is_none());
        assert_eq!(cas.get_verified(saved.root)?.1, bytes);
    }
    assert_eq!(pins["answers"], format!("blake3:{EXPECTED}"));
    assert_eq!(pins["oracle"], format!("blake3:{ORACLE}"));
    let registered = register(
        &mut cas,
        bin,
        hash(include_bytes!("../../../registries/gates.toml")),
    )?;
    pins.insert(
        "mutation_library".into(),
        registered.library.digest_prefixed(),
    );
    pins.insert(
        "mutation_cas".into(),
        format!("blake3:{}", registered.cas_root),
    );
    let ctx = ValidationContext {
        fault_library: Some(&registered.library),
        known_fixture_bins: BTreeSet::from([BIN.to_owned()]),
        expected_bin_digests: BTreeMap::from([(BIN.into(), format!("blake3:{bin}"))]),
        expected_inputs: pins,
        require_exec_steps: BTreeSet::from(["exec.continuation".into()]),
        require_fault_steps: controls::TRIALS
            .iter()
            .map(|(s, _)| format!("fault.{s}"))
            .collect(),
        ..ValidationContext::default()
    };
    let mut runs = BTreeSet::new();
    let mut traces = BTreeSet::new();
    let calculated = probe::candidate(LAW)?;
    let decision = text(&calculated, "decision_digest")?;
    let candidate = encode_sorted(&calculated)?;
    let (stored, _) = cas.put_bytes(&candidate)?;
    assert!(!roots.values().any(|root| *root == stored.root));
    let mut receipts = vec![];
    for output in [first, dir.join("second.ndjson")] {
        let run = Command::new("bash")
            .current_dir(&repo)
            .arg(SCRIPT)
            .env("FPLINE_BD477_PROBE", &binary)
            .env("FPLINE_BD477_TRIALS", registered.library.to_v10_json())
            .env("FPLINE_BD477_CAS", registered.cas_root.to_hex())
            .env("FPLINE_TESTLOG_OUT", &output)
            .output()?;
        if !run.status.success() {
            return Err(format!(
                "BD-477 in {} ({}) {} {}",
                dir.display(),
                run.status,
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            )
            .into());
        }
        let summary = parse(&run.stdout)?;
        let bytes = fs::read(output)?;
        verify_steps(&bytes, hash(&candidate), decision)?;
        let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
        assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
        assert_eq!(text(&summary, "verdict")?, "PASS");
        assert_eq!(summary.get("eligible"), Some(&V::Bool(false)));
        assert_eq!(
            text(&summary, "candidate")?,
            format!("blake3:{}", hash(&candidate))
        );
        assert_eq!(text(&summary, "reference")?, format!("blake3:{EXPECTED}"));
        assert_eq!(text(&summary, "log_digest")?, receipt.raw_log_digest);
        assert_eq!(text(&summary, "trace_digest")?, receipt.trace_digest);
        assert!(runs.insert(text(&summary, "run_id")?.to_owned()));
        traces.insert(receipt.trace_digest.clone());
        receipts.push(receipt);
    }
    assert_eq!(runs.len(), 2);
    assert_eq!(traces.len(), 1);
    drop(cas);
    CasStore::inspect_existing(&store, |cas| -> Check {
        for &(role, _, bytes) in FILES {
            assert_eq!(cas.get_verified(roots[role])?.1, bytes, "restored {role}");
        }
        assert_eq!(cas.get_verified(stored.root)?.1, candidate);
        for receipt in &receipts {
            let log = receipt.restore_verified(cas, &ctx)?;
            verify_steps(&log, hash(&candidate), decision)?;
        }
        Ok(())
    })??;
    for receipt in receipts {
        println!(
            "BD-477 prescribed only, admissibility withheld. decision={decision} candidate_cas=blake3:{} reference_cas=blake3:{} oracle_cas=blake3:{} log={} trace={} validation={} store={}",
            stored.root,
            roots["answers"],
            roots["oracle"],
            receipt.log_digest,
            receipt.trace_digest,
            receipt.validator_report_digest,
            store.display()
        );
    }
    Ok(())
}
