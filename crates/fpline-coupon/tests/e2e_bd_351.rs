//! Independent GATE-GYM-TV-01 known answers. No evaluator or RegCo dependency.
#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

use fpline_core::hash::{Digest, Hasher, hash};
use fpline_coupon::mutation::{
    ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary,
    RegisteredLibrary,
};
use fpline_coupon::testlog::{ValidationContext, append_validated_log};
use fpline_formats::json::{Value as V, encode_sorted, parse};
use fpline_formats::testlog::decode;
use fpline_object::CasStore;
use fpline_units::Rational as Q;
use fpline_units::rational::{format_rational, parse_rational_str};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

type Check<T = ()> = Result<T, Box<dyn std::error::Error>>;
const BIN: &str = "fpline-coupon-test";
const SCRIPT: &str = "tests/e2e/bd351_dated_event_oracle.sh";

const REGISTRATION: &[u8] =
    include_bytes!("../../../fixtures/gym/dated_event/v1/registration.json");
const REGISTRATION_PIN: &str = "2b2db12ce7ea15d6303e30c4a3d02351ec2a64ba78bb7d565d86ac498b3c32be";
const ANSWERS: &[u8] = include_bytes!("../../../fixtures/gym/dated_event/v1/answers.json");
const ANSWERS_PIN: &str = "e527ca2cc96528507922c5bc2ba7132dca2e5431fb2ec93d28b70785edaf6c4b";

#[test]
fn preregistered_decision_cut() -> Result<(), String> {
    assert_eq!(hash(REGISTRATION).to_hex(), REGISTRATION_PIN);
    let spec = parse(REGISTRATION).map_err(|error| format!("registration: {error:?}"))?;
    assert_eq!(
        spec.get("gate").and_then(|v| v.as_str()),
        Some("GATE-GYM-TV-01")
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let on_disk = std::fs::read(root.join("fixtures/gym/dated_event/v1/registration.json"))
        .map_err(|error| error.to_string())?;
    assert_eq!(on_disk, REGISTRATION);
    assert_eq!(hash(ANSWERS).to_hex(), ANSWERS_PIN);
    let reference = parse(ANSWERS).map_err(|error| format!("answer set: {error:?}"))?;
    let expected = format!("blake3:{REGISTRATION_PIN}");
    assert_eq!(
        reference.get("registration").and_then(|v| v.as_str()),
        Some(expected.as_str())
    );
    let answers = std::fs::read(root.join("fixtures/gym/dated_event/v1/answers.json"))
        .map_err(|error| error.to_string())?;
    assert_eq!(answers, ANSWERS);
    Ok(())
}

fn field<'a>(object: &'a V, name: &str) -> Check<&'a V> {
    object
        .get(name)
        .ok_or_else(|| format!("missing {name}").into())
}

fn words(value: &V) -> Check<&str> {
    value.as_str().ok_or_else(|| "expected text".into())
}

fn array<'a>(value: &'a V, name: &str) -> Check<&'a [V]> {
    match field(value, name)? {
        V::Array(items) if !items.is_empty() => Ok(items),
        _ => Err(format!("expected nonempty {name} array").into()),
    }
}

fn amount(value: &V) -> Check<Q> {
    match value {
        V::Number(s) => Ok(Q::from_integer(s.parse()?)),
        _ => Err("expected integral annual payment".into()),
    }
}

// Independent of both Python implementations. Accumulate the expected
// annual difference across the two paired positions, then discount it.
fn contrast(law: &[V], left: &V, right: &V, rate: Q) -> Check<Q> {
    let mut means = Vec::new();
    let mut total_mass = Q::ZERO;
    let mut seen = BTreeSet::new();
    for path in law {
        let shock = words(field(path, "shock")?)?;
        let weight = parse_rational_str(words(field(path, "mass")?)?)?;
        let a = array(left, shock)?;
        let b = array(right, shock)?;
        if means.is_empty() {
            means.resize(a.len(), Q::ZERO);
        }
        if a.len() != b.len()
            || a.len() != means.len()
            || !weight.is_positive()
            || !seen.insert(shock)
        {
            return Err("unpaired dated-event payment vectors".into());
        }
        total_mass = total_mass.checked_add(weight)?;
        for ((x, y), mean) in a.iter().zip(b).zip(&mut means) {
            let delta = amount(x)?.checked_sub(amount(y)?)?;
            *mean = mean.checked_add(weight.checked_mul(delta)?)?;
        }
    }
    let growth = Q::ONE.checked_add(rate)?;
    if total_mass != Q::ONE || !growth.is_positive() {
        return Err("invalid path law or discount".into());
    }
    let mut factor = Q::ONE;
    let mut value = Q::ZERO;
    for delta in means {
        factor = factor.checked_mul(growth)?;
        value = value.checked_add(delta.checked_div(factor)?)?;
    }
    Ok(value)
}

#[test]
#[ignore = "real Cargo reader invoked by dated_event_oracle"]
fn discount_vectors() -> Check {
    preregistered_decision_cut()?;
    let card = parse(REGISTRATION)?;
    let answers = parse(ANSWERS)?;
    let event = field(&card, "event")?;
    let calendar = field(&card, "calendar")?;
    let law = array(event, "paired_law")?;
    let common = field(&answers, "common")?;
    let mut result = Vec::new();
    for cut in array(event, "cuts")? {
        let rule = words(field(cut, "rule")?)?;
        for successor in array(event, "successors")? {
            let id = words(field(successor, "id")?)?;
            let changed = field(field(field(&answers, "upgrade")?, rule)?, id)?;
            for (idx, r) in array(calendar, "rates")?.iter().enumerate() {
                let rate = parse_rational_str(words(r)?)?;
                let value = contrast(law, changed, common, rate)?;
                assert_eq!(value.checked_neg()?, contrast(law, common, changed, rate)?);
                let rendered = format_rational(value);
                if r == field(calendar, "provisional")? {
                    let golden = field(field(&answers, "paired_at_seven_percent")?, rule)?;
                    assert_eq!(rendered, words(field(golden, id)?)?);
                }
                result.push((
                    format!("paired.{rule}.{id}.rate{}", idx + 1),
                    V::string(rendered),
                ));
            }
        }
    }
    assert_eq!(result.len(), 12);
    println!(
        "BD351_JSON:{}",
        String::from_utf8(encode_sorted(&V::Object(result))?)?
    );
    Ok(())
}

fn file_digest(path: &Path) -> Check<Digest> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Hasher::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(hash.finalize());
        }
        hash.update(&buffer[..count]);
    }
}

fn register(cas: &mut CasStore, binary: Digest, gates: Digest) -> Check<RegisteredLibrary> {
    let answers = parse(ANSWERS)?;
    let V::Object(trials) = field(&answers, "trials")? else {
        return Err("missing independent controls".into());
    };
    let mut entries = Vec::new();
    for (name, control) in trials {
        entries.push(MutationClassEntry {
            class_id: name.clone(),
            description: format!("Dated-event synthetic reference perturbation {name}"),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "none: fixed synthetic case".into(),
            applicability: "GATE-GYM-TV-01 independent reference only".into(),
            fixture_digest: hash(ANSWERS),
            capture_record_id: format!("BD-351/answers/v1/{name}"),
            inputs: vec![],
            controls: vec![ControlId::new(words(control)?)],
            ka_check: Some(format!("fault.{name}")),
            expected_refusal_code: None,
            in_gate_rb04_denominator: false,
            owner_bead: "BD-351".into(),
        });
    }
    let library = MutationLibrary::build("bd351-dated-event-v1", binary, gates, entries)?;
    let registered = LibraryRegistry::new().register_in_cas(cas, library)?;
    assert_eq!(registered.entry_count, 12);
    assert_eq!(
        cas.get_verified(registered.cas_root)?.1,
        registered.library.canonical_bytes()
    );
    Ok(registered)
}

fn expected_steps(library: &MutationLibrary) -> BTreeSet<String> {
    let mut steps: BTreeSet<_> = [
        "run.start",
        "run.end",
        "policy.stability",
        "exec.cash_vectors",
        "renewal.k5",
        "conditional.am29",
        "build.cash",
        "latent.cash",
        "anomalies.cash",
        "clocks.dates",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    for prefix in [
        "paired.fixed_delivery.scheduled",
        "paired.full_true_up.scheduled",
        "paired.fixed_delivery.least_cost",
        "paired.full_true_up.least_cost",
        "renewal",
        "build.imprudent",
        "latent.wait",
        "anomalies.scheduled",
        "anomalies.least_cost",
        "reset.inside",
        "reset.after",
        "reset.trigger",
        "reset.boundary",
    ] {
        if prefix.starts_with("reset.") {
            steps.insert(prefix.into());
        }
        for idx in 1..=3 {
            steps.insert(format!("{prefix}.rate{idx}"));
        }
    }
    for name in [
        "adequate",
        "on_time",
        "absent",
        "late",
        "exception",
        "resolved_exception",
        "notice_alone",
    ] {
        steps.insert(format!("clocks.{name}"));
        steps.insert(format!("clocks.coverage.{name}"));
    }
    steps.extend(
        library
            .entries()
            .map(|entry| format!("fault.{}", entry.class_id)),
    );
    steps
}

fn check_observations(bytes: &[u8], library: &MutationLibrary) -> Check {
    let mut remaining = expected_steps(library);
    let records = decode(bytes)?;
    assert_eq!(records.len(), 79);
    for record in records {
        let row = record.as_value();
        let step = words(field(row, "step")?)?;
        assert!(remaining.remove(step), "duplicate or unexpected {step}");
        assert_eq!(words(field(row, "bead")?)?, "BD-351");
        assert_eq!(words(field(row, "verdict")?)?, "PASS", "{step}");
        if matches!(step, "run.start" | "run.end") {
            continue;
        }
        assert_eq!(words(field(row, "gate")?)?, "GATE-GYM-TV-01");
        assert_eq!(field(row, "stage")?, &V::Null);
        let expected = field(row, "expected")?;
        let observed = field(row, "observed")?;
        assert_eq!(words(field(expected, "src")?)?, "spec:BD-351");
        for key in ["t", "v"] {
            assert_eq!(field(expected, key)?, field(observed, key)?, "{step}");
        }
        let comparison = words(field(field(row, "inputs")?, "comparison")?)?;
        assert!(comparison.starts_with("blake3:"));
        if let Some(name) = step.strip_prefix("fault.") {
            let entry = library
                .entries()
                .find(|entry| entry.class_id == name)
                .ok_or("unknown trial")?;
            let fault = field(row, "fault")?;
            assert_eq!(words(field(fault, "class")?)?, name);
            assert_eq!(words(field(fault, "control")?)?, entry.controls[0].as_str());
            assert_eq!(words(field(observed, "v")?)?, entry.controls[0].as_str());
            assert_eq!(words(field(row, "decision")?)?, "caught");
        }
    }
    assert!(remaining.is_empty(), "missing {remaining:?}");
    Ok(())
}

#[test]
fn dated_event_oracle() -> Check {
    preregistered_decision_cut()?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let probe = std::env::current_exe()?.canonicalize()?;
    let binary = file_digest(&probe)?;
    let gates = file_digest(&repo.join("registries/gates.toml"))?;
    let scratch = std::env::var_os("BIG_SCRATCH").map_or_else(std::env::temp_dir, PathBuf::from);
    let created_ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let dir = scratch.join(format!("bd351-{}-{created_ns}", std::process::id()));
    std::fs::create_dir(&dir)?;
    let first = std::env::var_os("FPLINE_TESTLOG_OUT")
        .map_or_else(|| dir.join("first.ndjson"), |p| repo.join(p));
    let mut cas = CasStore::open(dir.join("evidence.cas"))?;
    let mut pins = BTreeMap::new();
    for (role, path) in [
        ("fixtures", "fixtures/gym/dated_event/v1/registration.json"),
        ("answers", "fixtures/gym/dated_event/v1/answers.json"),
        ("registry", "registries/gates.toml"),
        ("stack_lock", "franken-stack.lock"),
        ("script", SCRIPT),
        ("cash_oracle", "tests/e2e/bd351_full_cash.py"),
        ("driver", "tests/e2e/bd351_dated_event_oracle.py"),
        ("cargo_parent", "tests/e2e/cargo_parent.py"),
    ] {
        let bytes = std::fs::read(repo.join(path))?;
        pins.insert(role.to_owned(), format!("blake3:{}", hash(&bytes).to_hex()));
        let (stored, _) = cas.put_bytes(&bytes)?;
        assert_eq!(cas.get_verified(stored.root)?.1, bytes);
        println!(
            "BD-351 input {role}={} cas=blake3:{}",
            pins[role],
            stored.root.to_hex()
        );
    }
    let registered = register(&mut cas, binary, gates)?;
    pins.insert(
        "mutation_library".into(),
        registered.library.digest_prefixed(),
    );
    pins.insert(
        "mutation_cas".into(),
        format!("blake3:{}", registered.cas_root.to_hex()),
    );
    let ctx = ValidationContext {
        fault_library: Some(&registered.library),
        known_fixture_bins: BTreeSet::from([BIN.to_owned()]),
        expected_bin_digests: BTreeMap::from([(BIN.into(), format!("blake3:{}", binary.to_hex()))]),
        expected_inputs: pins,
        require_exec_steps: BTreeSet::from(["exec.cash_vectors".into()]),
        require_fault_steps: registered
            .library
            .entries()
            .map(|entry| format!("fault.{}", entry.class_id))
            .collect(),
        ..ValidationContext::default()
    };
    let mut traces = BTreeSet::new();
    let mut runs = BTreeSet::new();
    for output in [first, dir.join("replay.ndjson")] {
        let run = Command::new("bash")
            .current_dir(&repo)
            .arg(SCRIPT)
            .env("FPLINE_TESTLOG_OUT", &output)
            .env("FPLINE_BD351_PROBE", &probe)
            .env("FPLINE_BD351_TRIALS", registered.library.to_v10_json())
            .env("FPLINE_BD351_CAS", registered.cas_root.to_hex())
            .output()?;
        if !run.status.success() {
            return Err(format!(
                "BD-351 failed ({}) {} {}",
                run.status,
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            )
            .into());
        }
        let report = parse(&run.stdout)?;
        let bytes = std::fs::read(output)?;
        check_observations(&bytes, &registered.library)?;
        let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
        assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
        assert_eq!(words(field(&report, "verdict")?)?, "PASS");
        assert_eq!(
            words(field(&report, "log_digest")?)?,
            receipt.raw_log_digest
        );
        assert_eq!(
            words(field(&report, "trace_digest")?)?,
            receipt.trace_digest
        );
        assert!(runs.insert(words(field(&report, "run_id")?)?.to_owned()));
        println!(
            "GATE-GYM-TV-01 BD-351 independent reference answers=blake3:{ANSWERS_PIN} log={} trace={} validation={}",
            receipt.log_digest, receipt.trace_digest, receipt.validator_report_digest
        );
        traces.insert(receipt.trace_digest);
    }
    assert_eq!(runs.len(), 2);
    assert_eq!(traces.len(), 1, "non-repeatable evidence");
    Ok(())
}
