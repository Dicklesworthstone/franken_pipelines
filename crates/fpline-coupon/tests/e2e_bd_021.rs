#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper & compiled probe for `tests/e2e/bd-021-gate-units-det.sh` (`BD-021`).
//!
//! Emits a canonical `fpline.testlog/1` log recording `KA-SUB-01..05, 08, 12`, official BLAKE3
//! vectors, round-trip checks, refusal matrix (`103`, `180..187`), determinism classification,
//! and optional live `xtask check-claims`, cross-validated by both `BD-042`'s Rust validator
//! and `tests/e2e/testlog_v1.py`.

#[path = "bd021/evidence.rs"]
mod evidence;
#[path = "bd021/quantity.rs"]
mod quantity;

use evidence::{discover_xtask, fresh_scratch};
use fpline_coupon::testlog::format_elapsed_ms;
use fpline_formats::{json, testlog::decode};
use std::io::Write;
use std::time::Instant as Stopwatch;
use fpline_core::det::{atan2, cbrt, cos, exp, ln, pow, sin};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher, derive_key, hash, keyed_hash, sha256_bytes};
use fpline_core::{CalendarId, CanonicalF64, ClaimId, MeterId, RuleId};
use fpline_coupon::testlog::{
    RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext, hash_binary_file,
    run_binary, validate_log_bytes,
};
use fpline_money::fa::{FA_CAD_UNIT, FA_COMPARISON_REVISION, FA_USD_UNIT, FaAmount};
use fpline_money::{Ccy, Money, Price};
use fpline_object::CasStore;
use fpline_registry::{Registry as TolRegistry, ToleranceKind};
use fpline_time::{
    CalendarEvidence, CivilDate, GasDayCalendar, Instant, LocalTime, TimeError, ZoneDatabase,
};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, Compressibility, DailyQty, EnergyKind, ExactQty,
    GasBase, GasVolume, LiqBasis, LiquidVolume, MeasurementContext, Period, PressureAbs,
    PressureUnit, Rational, Registry as UnitRegistry, RoundingMode, RoundingRule, Source, TempAbs,
    TimeBasis, Unit, WaterBasis, constants, convert_basis, energy_from_volume, gauge_to_absolute,
    rebase_gas,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn required(name: &str) -> String {
    std::env::var(format!("FPLINE_BD021_{name}")).unwrap_or_else(|_| panic!("missing {name}"))
}

/// The name of the Cargo profile folder that holds this test binary. Cargo writes
/// <profile>/deps/<test>-<hash>, or with a build folder per unit, as the build
/// workers do, <profile>/build/<package>/<hash>/out/<test>-<hash>.
fn cargo_profile(exe: &Path) -> &str {
    fn name(path: Option<&Path>) -> Option<&str> {
        path?.file_name()?.to_str()
    }
    let dir = exe.parent();
    let profile = match name(dir) {
        Some("deps") => dir.and_then(Path::parent),
        Some("out") => {
            let unit = dir.and_then(Path::parent);
            let package = unit.and_then(Path::parent);
            let build = package.and_then(Path::parent);
            let hash = name(unit).unwrap_or("");
            let stem = exe.file_stem().and_then(|n| n.to_str()).unwrap_or("");
            let laid_out = hash.len() == 16
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
                && stem.ends_with(&format!("-{hash}"))
                && name(package) == Some(env!("CARGO_PKG_NAME"))
                && name(build) == Some("build");
            build.and_then(Path::parent).filter(|_| laid_out)
        }
        _ => None,
    };
    name(profile).unwrap_or_else(|| panic!("{} is not where Cargo puts a test", exe.display()))
}

fn target() -> (&'static str, &'static str) {
    if cfg!(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu")) {
        ("x86_64-unknown-linux-gnu", "x86_64-linux")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        ("aarch64-apple-darwin", "aarch64-darwin")
    } else {
        ("unregistered", "unregistered")
    }
}

fn identity(profile: &str, source: &str) -> TypedValue {
    let info = Command::new("rustc").arg("-vV").output().expect("worker compiler identity");
    assert!(info.status.success());
    let output = String::from_utf8(info.stdout).unwrap();
    let field = |name: &str| output.lines().find_map(|line| line.strip_prefix(name)).unwrap().to_owned();
    TypedValue::Map(BTreeMap::from([
        ("target".into(), TypedValue::Str(target().0.into())),
        ("mode".into(), TypedValue::Str(profile.into())),
        ("source".into(), TypedValue::Str(source.into())),
        ("debug_assertions".into(), TypedValue::Bool(cfg!(debug_assertions))),
        ("compiler_host".into(), TypedValue::Str(field("host: "))),
        ("compiler_commit".into(), TypedValue::Str(field("commit-hash: "))),
        ("compiler_release".into(), TypedValue::Str(field("release: "))),
        ("active_toolchain".into(), TypedValue::Str(required("TOOLCHAIN"))),
        ("xtask_available".into(), TypedValue::Bool(!required("XTASK_BIN").is_empty())),
        ("scope".into(), TypedValue::Str("measurement_only".into())),
    ]))
}

// Record each scientific output once. The lane identity, timings and exec paths
// are provenance, so none of them contribute to output byte comparisons.
fn classes(key: &str, value: &TypedValue, result: &mut BTreeMap<String, TypedValue>) {
    let class = match value {
        TypedValue::Map(entries) => {
            assert!(!entries.is_empty());
            for (field, child) in entries {
                classes(&format!("{key}.{field}"), child, result);
            }
            return;
        }
        TypedValue::F64 { .. } | TypedValue::Digest(_) => OutputClass::BitwisePortable,
        TypedValue::Int(_) | TypedValue::Exact { .. } | TypedValue::Bool(_)
            | TypedValue::Refusal { .. } | TypedValue::Str(_) => OutputClass::Exact,
        _ => panic!("unclassified BD-021 output {key}"),
    };
    assert!(result.insert(key.into(), TypedValue::Str(format!("{class:?}"))).is_none());
}

fn tol_ratio(reg: &TolRegistry, id: &str, expected_kind: ToleranceKind) -> Option<Rational> {
    let row = reg.tolerance(id).ok()?;
    if row.kind != expected_kind {
        return None;
    }
    Rational::new(row.value.numerator(), row.value.denominator()).ok()
}

fn abs_diff_le(a: Rational, b: Rational, tol: Rational) -> bool {
    let Ok(d) = a.checked_sub(b) else { return false };
    let abs = if d.numerator() < 0 {
        match Rational::ZERO.checked_sub(d) {
            Ok(v) => v,
            Err(_) => return false,
        }
    } else {
        d
    };
    abs.checked_sub(tol).is_ok_and(|r| r.numerator() <= 0)
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-021-gate-units-det.sh"]
fn bd021_probe_gate_units_det() {
    let started = Stopwatch::now();
    let log_path = PathBuf::from(required("LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD021_RUN_ID").expect("FPLINE_BD021_RUN_ID");
    let ts = std::env::var("FPLINE_BD021_TS").expect("FPLINE_BD021_TS");
    let root = repo_root();
    let work = fresh_scratch("e2e");
    let storage = PathBuf::from(required("STORE"));
    let mut cas = CasStore::open(&storage).expect("open CAS");

    let tols_bytes = include_bytes!("../../../fixtures/golden/registry/tolerances/canonical.toml");
    let tols = TolRegistry::load("tolerances", std::str::from_utf8(tols_bytes).unwrap()).unwrap();
    let unit_tols_bytes = include_bytes!("../../../fixtures/golden/units/tolerances.toml");
    let unit_tols = TolRegistry::load("tolerances", std::str::from_utf8(unit_tols_bytes).unwrap()).unwrap();
    let ka12_inputs = std::fs::read(root.join("fixtures/golden/det/ka-sub-12/inputs.bin")).unwrap();
    let ka12_manifest = std::fs::read_to_string(root.join("fixtures/golden/det/ka-sub-12/manifest.toml")).unwrap();
    let civil_csv = include_str!("../../fpline-time/fixtures/civil_1900_2200.csv");
    let b3_vec = include_str!("../../fpline-core/fixtures/blake3/test_vectors.json");

    let tz_bytes = include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif");
    let usd_bin = std::fs::read(root.join("fixtures/golden/formats/fmt-qty-1/v1/usd.bin")).unwrap();
    let cad_bin = std::fs::read(root.join("fixtures/golden/formats/fmt-qty-1/v1/cad.bin")).unwrap();
    let exe = std::env::current_exe().unwrap();
    let profile = cargo_profile(&exe);
    let source = option_env!("RCH_BUILD_SOURCE").or(option_env!("GITHUB_SHA")).unwrap_or("");
    let mut base_inputs: BTreeMap<String, String> = BTreeMap::from([
        ("commit".into(), if source.is_empty() { required("COMMIT") } else { b3(source.as_bytes()) }),
        ("bin:units".into(), hash_binary_file(&exe).unwrap()),
        ("fixtures".into(), b3(include_bytes!("../../../fixtures/golden/registry/tolerances/canonical.toml"))),
        ("unit_tolerances".into(), b3(include_bytes!("../../../fixtures/golden/units/tolerances.toml"))),
        ("unit_constants".into(), b3(include_bytes!("../../../fixtures/golden/units/constants.toml"))),
        ("unit_pins".into(), b3(include_bytes!("../../../fixtures/golden/units/constants.sha256"))),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("gates".into(), b3(include_bytes!("../../../registries/gates.toml"))),
        ("tolerances".into(), b3(include_bytes!("../../../registries/tolerances.toml"))),
        ("budgets".into(), b3(include_bytes!("../../../registries/budgets.toml"))),
        ("cast_exemptions".into(), b3(include_bytes!("../../../registries/claim_cast_exemptions.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
        ("cargo_lock".into(), b3(include_bytes!("../../../Cargo.lock"))),
        ("toolchain".into(), b3(include_bytes!("../../../rust-toolchain.toml"))),
        ("lanes".into(), b3(include_bytes!("../../../docs/delivery/lanes.toml"))),
        ("roster".into(), b3(include_bytes!("../../../docs/delivery/roster.toml"))),
        ("civil_1900_2200".into(), b3(include_bytes!("../../../crates/fpline-time/fixtures/civil_1900_2200.csv"))),
        ("civil_manifest".into(), b3(include_bytes!("../../../crates/fpline-time/fixtures/regression_manifest.json"))),
        ("chicago_days".into(), b3(include_bytes!("../../../crates/fpline-time/fixtures/chicago_gasdays_2026_2030.csv"))),
        ("tzif_chicago".into(), b3(include_bytes!("../../../crates/fpline-time/fixtures/iana-2026c/America_Chicago.tzif"))),
        ("blake3_vectors".into(), b3(include_bytes!("../../../crates/fpline-core/fixtures/blake3/test_vectors.json"))),
        ("ka_sub_12_inputs".into(), b3(include_bytes!("../../../fixtures/golden/det/ka-sub-12/inputs.bin"))),
        ("ka_sub_12_manifest".into(), b3(include_bytes!("../../../fixtures/golden/det/ka-sub-12/manifest.toml"))),
        ("fa_provenance".into(), b3(include_bytes!("../../../crates/fpline-money/fixtures/provenance.toml"))),
        ("fa_tables".into(), b3(include_bytes!("../../../crates/fpline-money/fixtures/fa-units.toml"))),
        ("fa_resources".into(), b3(include_bytes!("../../../crates/fpline-money/fixtures/fa-current-units.toml"))),
        ("schema".into(), b3(include_bytes!("../../../crates/fpline-coupon/schema/testlog-1.json"))),
        ("probe".into(), b3(include_bytes!("../../../crates/fpline-coupon/tests/e2e_bd_021.rs"))),
        ("quantity".into(), b3(include_bytes!("../../../crates/fpline-coupon/tests/bd021/quantity.rs"))),
        ("checker".into(), b3(include_bytes!("../../../crates/fpline-coupon/tests/bd021/evidence.rs"))),
        ("driver".into(), b3(include_bytes!("../../../tests/e2e/bd_021.py"))),
        ("script".into(), b3(include_bytes!("../../../tests/e2e/bd-021-gate-units-det.sh"))),
        ("validator".into(), b3(include_bytes!("../../../tests/e2e/testlog_v1.py"))),
        ("money_check".into(), b3(include_bytes!("../../../tests/e2e/bd-015-money-roundtrip.py"))),
    ]);
    for name in ["dth", "bbl", "mcf", "usd", "cad", "min", "max", "precision2", "precision3", "negative", "fraction"] {
        let bytes = std::fs::read(root.join(format!("fixtures/golden/formats/fmt-qty-1/v1/{name}.bin"))).unwrap();
        base_inputs.insert(format!("fmt_qty_1_{name}"), b3(&bytes));
    }
    let xtask_opt = std::env::var("FPLINE_BD021_XTASK_BIN").ok().filter(|s| !s.is_empty());
    if let Some(ref xp) = xtask_opt {
        base_inputs.insert("bin:xtask".into(), hash_binary_file(Path::new(xp)).unwrap());
    }
    let runner = RunnerManifest {
        operator: required("OPERATOR"), model_family: required("MODEL_FAMILY"), odr: required("ODR"),
    };
    let (_, lane) = target();
    assert_eq!(required("LANE"), lane);
    let mut log = TestLog::start(
        &ts, &run_id, "BD-021", base_inputs.clone(), lane, lane, profile,
        &base_inputs["schema"], &runner, None,
    ).expect("start BD-021 log");
    let clock = Stopwatch::now();
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "lane.identity".into(),
        seed: Seed::None, inputs: base_inputs.clone(), expected: None,
        observed: Some(identity(profile, source)), cmp: "none".into(), tolerance_id: None,
        verdict: "PASS".into(), decision: "measured".into(), reason: None,
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();
    let mut field_classes = BTreeMap::new();
    let mut outputs = BTreeMap::new();
    let mut push = |mut input: StepInput| {
        let observed = input.observed.as_ref().unwrap();
        classes(&input.step, observed, &mut field_classes);
        let bytes = json::encode_sorted(&observed.to_value()).unwrap();
        assert!(outputs.insert(input.step.clone(), TypedValue::Digest(b3(&bytes))).is_none());
        input.inputs.extend(base_inputs.clone());
        log.push_step(input)
    };

    let src = Source::new("fixture:BD-021", hash(b"fixture:BD-021")).unwrap();
    let bid = |s: &str| BasisId::parse(s).unwrap();
    let r_he = RuleId::parse("ROUND-BD021-HALF-EVEN").unwrap();
    let r_ex = RuleId::parse("ROUND-BD021-EXACT").unwrap();
    let t60 = TempAbs::fahrenheit(Rational::from_integer(60)).unwrap();
    let reg = UnitRegistry::new(
        vec![
            BasisRow::new(bid("BASE-US-1473-60F-DRY"), Unit::Mcf, BasisDefinition::Gas(GasBase { pressure: PressureAbs::new(Rational::new(1473, 100).unwrap(), PressureUnit::Psi).unwrap(), temperature: t60, water: WaterBasis::Dry, source: src.clone() }), src.clone()).unwrap(),
            BasisRow::new(bid("BASE-REF-14696-60F-DRY"), Unit::Mcf, BasisDefinition::Gas(GasBase { pressure: PressureAbs::new(Rational::new(1837, 125).unwrap(), PressureUnit::Psi).unwrap(), temperature: t60, water: WaterBasis::Dry, source: src.clone() }), src.clone()).unwrap(),
            BasisRow::new(bid("BTU-IT"), Unit::Dth, BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: constants::btu_it_joules() }, src.clone()).unwrap(),
            BasisRow::new(bid("BTU-59F"), Unit::Mmbtu, BasisDefinition::Energy { btu: BtuDef::F59, joules_per_btu: Rational::new(105_480, 100).unwrap() }, src.clone()).unwrap(),
            BasisRow::new(bid("SI"), Unit::Gigajoule, BasisDefinition::SiEnergy, src.clone()).unwrap(),
            BasisRow::new(bid("BASE-BBL-60F-GSV"), Unit::Barrel, BasisDefinition::Liquid(LiqBasis::Gsv60F), src.clone()).unwrap(),
            BasisRow::new(bid("BASE-M3-60F-GSV"), Unit::CubicMetre, BasisDefinition::Liquid(LiqBasis::Gsv60F), src.clone()).unwrap(),
        ],
        vec![
            RoundingRule::new(r_he.clone(), RoundingMode::HalfEven, src.clone()).unwrap(),
            RoundingRule::new(r_ex.clone(), RoundingMode::Exact, src).unwrap(),
        ],
    ).unwrap();
    let meter = MeterId::parse("MTR-bd021").unwrap();
    let period = Period::new(0, 86_400).unwrap();

    let clock = Stopwatch::now();
    // KA-SUB-01: fold conversion receipt factors against registered TOL-KA-SUB-01 + mantissa check.
    let q01 = ExactQty::<GasVolume>::new(1_000_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
    let c01 = rebase_gas(&q01, &bid("BASE-REF-14696-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &r_he, &reg).unwrap();
    let factor01 = c01.receipt.factors.iter().try_fold(Rational::ONE, |acc, f| acc.checked_mul(f.value));
    let exp_f01 = Rational::new(10_023_135_547, 10_000_000_000).unwrap();
    let factor01_ok = matches!((factor01.as_ref().ok().copied(), tol_ratio(&tols, "TOL-KA-SUB-01", ToleranceKind::Absolute)), (Some(f), Some(t)) if abs_diff_le(f, exp_f01, t));
    let factor = factor01.unwrap();
    let as_number = |r: Rational| TypedValue::from_f64(r.numerator() as f64 / r.denominator() as f64).unwrap();
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.factor_01".into(),
        seed: Seed::Fixture("ka-sub-01".into()), inputs: BTreeMap::new(),
        expected: Some((as_number(exp_f01), "spec:BD-021".into())), observed: Some(as_number(factor)),
        cmp: "tol".into(), tolerance_id: Some("TOL-KA-SUB-01".into()),
        verdict: if factor01_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!factor01_ok).then(|| "rebase_factor_outside_tolerance".into()),
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();
    let ok01 = c01.quantity.mantissa() == 1_002_314 && c01.quantity.scale() == 3;
    let obs01 = TypedValue::exact(c01.quantity.mantissa(), c01.quantity.scale(), "gas_volume", "BASE-REF-14696-60F-DRY");
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_01".into(),
        seed: Seed::Fixture("ka-sub-01".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::exact(1_002_314, 3, "gas_volume", "BASE-REF-14696-60F-DRY"), "spec:BD-021".into())),
        observed: Some(obs01),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if ok01 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok01).then(|| "ka_sub_01_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let clock = Stopwatch::now();
    // KA-SUB-02: load registered TOL-KA-SUB-02 (no hardcoded numeric tolerance literal).
    let atm_kpa = Rational::new(101_325, 1_000).unwrap();
    let atm_psia = PressureAbs::new(atm_kpa, PressureUnit::Kilopascal).unwrap().in_unit(PressureUnit::Psi).unwrap();
    let exp_02 = Rational::new(14_695_948_776, 1_000_000_000).unwrap();
    let pressure = (PressureUnit::Psi, atm_psia);
    let pressure_oracle = (PressureUnit::Psi, exp_02);
    let ok02 = quantity::compare_pressure(pressure, pressure_oracle, &tols, "TOL-KA-SUB-02") == Ok(true)
        && atm_psia == constants::atmosphere_pascals().checked_div(constants::psi_pascals()).unwrap()
        && tol_ratio(&tols, "TOL-KA-SUB-02", ToleranceKind::Absolute)
        .is_some_and(|tol| abs_diff_le(atm_psia, exp_02, tol));
    let obs_02_f = atm_psia.numerator() as f64 / atm_psia.denominator() as f64;
    let exp_02_f = 14.695_948_776_f64;
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_02".into(),
        seed: Seed::Fixture("ka-sub-02".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_f64(exp_02_f).unwrap(), "spec:BD-021".into())),
        observed: Some(if ok02 || obs_02_f.to_bits() != exp_02_f.to_bits() {
            TypedValue::from_f64(obs_02_f).unwrap()
        } else {
            TypedValue::Str("missing_or_exceeded_tol_ka_sub_02".into())
        }),
        cmp: "tol".into(), tolerance_id: Some("TOL-KA-SUB-02".into()),
        verdict: if ok02 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok02).then(|| "ka_sub_02_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let clock = Stopwatch::now();
    // KA-SUB-03 & KA-SUB-05 (exact)
    let gj = convert_basis(&ExactQty::<EnergyKind>::new(1, 0, 0, 0, bid("BTU-IT"), &reg).unwrap(), &bid("SI"), 11, &r_ex, &reg).unwrap();
    let m3 = convert_basis(&ExactQty::<LiquidVolume>::new(1, 0, 0, 0, bid("BASE-BBL-60F-GSV"), &reg).unwrap(), &bid("BASE-M3-60F-GSV"), 12, &r_ex, &reg).unwrap();
    let ok03 = gj.quantity.mantissa() == 105_505_585_262 && gj.quantity.scale() == 11;
    let ok05 = m3.quantity.mantissa() == 158_987_294_928 && m3.quantity.scale() == 12;
    for (st_n, ok, exp_m, obs_m, sc, kd, bs) in [
        ("ka.ka_sub_03", ok03, 105_505_585_262_i128, gj.quantity.mantissa(), 11u8, "energy", "SI"),
        ("ka.ka_sub_05", ok05, 158_987_294_928_i128, m3.quantity.mantissa(), 12u8, "liquid_volume", "BASE-M3-60F-GSV"),
    ] {
        push(StepInput {
            ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: st_n.into(),
            seed: Seed::Fixture(st_n.into()), inputs: BTreeMap::new(),
            expected: Some((TypedValue::exact(exp_m, sc, kd, bs), "spec:BD-021".into())),
            observed: Some(TypedValue::exact(obs_m, sc, kd, bs)),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
            reason: (!ok).then(|| "exact_constant_mismatch".into()), refusal: None, fault: None, exec: None,
            vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
        }).unwrap();
    }

    let clock = Stopwatch::now();
    // KA-SUB-04: pinned BLAKE3, exact UTC DST endpoints, and all 6 columns of all 109,938 civil rows.
    let civil_pin_ok = hash(civil_csv.as_bytes())
        == Digest::parse_hex("a7fa3ce83d75b59002a876e3bdc7b9df68b3e0103b69ce3321ab9f032d984590").unwrap();
    let zones = ZoneDatabase::from_tzif(
        "2026c", "America/Chicago", tz_bytes,
        Digest::parse_hex("c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05").unwrap(),
    ).unwrap();
    let cal = GasDayCalendar::new(
        CalendarId::parse("CAL-NAESB-BD021").unwrap(), "America/Chicago",
        LocalTime::new(9, 0, 0).unwrap(), zones.snapshot(),
        CalendarEvidence::synthetic("spec:BD-021", hash(b"spec:BD-021")).unwrap(),
    ).unwrap();
    let d_spring: CivilDate = "2027-03-13".parse().unwrap();
    let d_fall: CivilDate = "2027-11-06".parse().unwrap();
    let g23 = cal.day(d_spring, &zones).unwrap();
    let g25 = cal.day(d_fall, &zones).unwrap();
    let mut civil_ok = civil_pin_ok
        && g23.hours().unwrap() == 23
        && g23.span().start() == Instant::from_utc(d_spring, 15, 0, 0).unwrap()
        && g23.span().end() == Instant::from_utc("2027-03-14".parse().unwrap(), 14, 0, 0).unwrap()
        && g25.hours().unwrap() == 25
        && g25.span().start() == Instant::from_utc(d_fall, 14, 0, 0).unwrap()
        && g25.span().end() == Instant::from_utc("2027-11-07".parse().unwrap(), 15, 0, 0).unwrap()
        && g23.require_hour_divisor(24) == Err(TimeError::SupportMismatch);
    let mut civil_rows = 0u64;
    for ln in civil_csv.lines().skip(1) {
        let cols: Vec<_> = ln.split(',').collect();
        if cols.len() != 6 { civil_ok = false; break; }
        let d: CivilDate = cols[0].parse().unwrap();
        let ud: i64 = cols[1].parse().unwrap();
        let iso_y: i32 = cols[2].parse().unwrap();
        let iso_w: u8 = cols[3].parse().unwrap();
        let wd: u8 = cols[4].parse().unwrap();
        let off: i32 = cols[5].parse().unwrap();
        let exp_start = Instant::from_unix_seconds(ud * 86_400 + 9 * 3_600 - i64::from(off));
        if d.unix_days() != ud
            || d.iso_week().year() != iso_y
            || d.iso_week().week() != iso_w
            || d.weekday().iso_number() != wd
            || cal.day(d, &zones).is_err_and(|_| true)
            || cal.day(d, &zones).unwrap().span().start() != exp_start
        {
            civil_ok = false;
            break;
        }
        civil_rows += 1;
    }
    civil_ok &= civil_rows == 109_938;
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_04".into(),
        seed: Seed::Fixture("civil_1900_2200.csv".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_u64(109_938), "fixture:civil_1900_2200.csv".into())),
        observed: Some(if civil_ok || civil_rows != 109_938 {
            TypedValue::from_u64(civil_rows)
        } else {
            TypedValue::Str("civil_pin_or_dst_endpoint_mismatch".into())
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if civil_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!civil_ok).then(|| "ka_sub_04_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let clock = Stopwatch::now();
    let endpoints = |numbers: [i64; 4]| TypedValue::Map(
        ["spring_start", "spring_end", "fall_start", "fall_end"].into_iter().zip(numbers)
            .map(|(key, n)| (key.into(), TypedValue::from_i128(n.into()))).collect());
    let instants = [g23.span().start().unix_seconds(), g23.span().end().unix_seconds(),
                    g25.span().start().unix_seconds(), g25.span().end().unix_seconds()];
    let pinned = [1804950000, 1805032800, 1825509600, 1825599600];
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.gas_day_utc".into(),
        seed: Seed::Fixture("chicago_gasdays_2026_2030.csv".into()), inputs: BTreeMap::new(),
        expected: Some((endpoints(pinned), "fixture:chicago_gasdays_2026_2030.csv".into())),
        observed: Some(endpoints(instants)), cmp: "eq".into(), tolerance_id: None,
        verdict: if pinned == instants { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (pinned != instants).then(|| "utc_endpoint_mismatch".into()),
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let clock = Stopwatch::now();
    // KA-SUB-08: Money USD/CAD + both FA mappings + golden FMT-QTY-1 neutral-byte roundtrips.
    let cad = Money::new(Ccy::Cad, 100_000_001);
    let usd = Money::new(Ccy::Usd, -1_234);
    let usd_dec = Money::decode(&usd_bin);
    let cad_dec = Money::decode(&cad_bin);
    let ok08 = quantity::currency_types() && Money::decode(&cad.encode().unwrap()).unwrap() == cad
        && Money::decode(&usd.encode().unwrap()).unwrap() == usd
        && cad.to_fa_amount().unit == FA_CAD_UNIT
        && usd.to_fa_amount().unit == FA_USD_UNIT
        && Money::from_fa_amount(FaAmount::decode(&cad.to_fa_amount().encode()).unwrap()).unwrap() == cad
        && Money::from_fa_amount(FaAmount::decode(&usd.to_fa_amount().encode()).unwrap()).unwrap() == usd
        && usd_dec.is_ok_and(|m| m.ccy() == Ccy::Usd && m.encode().ok().as_deref() == Some(usd_bin.as_slice()))
        && cad_dec.is_ok_and(|m| m.ccy() == Ccy::Cad && m.encode().ok().as_deref() == Some(cad_bin.as_slice()));
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_08".into(),
        seed: Seed::Fixture(format!("fa:{FA_COMPARISON_REVISION}")), inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-021".into())),
        observed: Some(TypedValue::Bool(ok08)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if ok08 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok08).then(|| "ka_sub_08_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let clock = Stopwatch::now();
    let (outcomes, invariant) = quantity::matrix(&root, &reg);
    let elapsed = format_elapsed_ms(clock.elapsed());
    for (case, duration) in outcomes {
        let good = case.observed == case.expected;
        let refusal = case.refusal.filter(|_| good).map(|(code, title)| (code.into(), title.into()));
        let decision = if refusal.is_some() { "refused" }
            else if case.observed.ends_with("|exit=3") { "rejected" } else { "measured" };
        push(StepInput {
            ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None,
            step: format!("quantity.{}", case.name), seed: Seed::Fixture(case.name.into()),
            inputs: BTreeMap::from([("neutral_wire".into(), format!("blake3:{}", case.digest))]),
            expected: Some((TypedValue::Str(case.expected), "spec:BD-021".into())),
            observed: Some(TypedValue::Str(case.observed)), cmp: "eq".into(), tolerance_id: None,
            verdict: if good { "PASS" } else { "FAIL" }.into(), decision: decision.into(),
            reason: (!good).then(|| "quantity_adapter_mismatch".into()),
            refusal, fault: None, exec: None, vt_ns: None, elapsed_ms: format_elapsed_ms(duration),
        }).unwrap();
    }
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "prop.shuffled".into(),
        seed: Seed::Generator { value: quantity::SHUFFLE_SEED, range: Some((0, 22)) },
        inputs: BTreeMap::new(), expected: Some((TypedValue::Bool(true), "spec:BD-021".into())),
        observed: Some(TypedValue::Bool(invariant)), cmp: "eq".into(), tolerance_id: None,
        verdict: if invariant { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!invariant).then(|| "shuffled_adapter_outputs_changed".into()),
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: elapsed,
    }).unwrap();

    let clock = Stopwatch::now();
    // GATE-DET-01: BLAKE3 official vectors (35, incl. streaming chunked Hasher::update) + KA-SUB-12.
    const KEY: &[u8; 32] = b"whats the Elvish word for friend";
    const CTX: &str = "BLAKE3 2019-12-27 16:29:52 test vectors context";
    fn field<'a>(blk: &'a str, name: &str) -> &'a str {
        blk.split_once(&format!("\"{name}\": \"")).unwrap().1.split('"').next().unwrap()
    }
    let mut vec_ok = true;
    let mut vec_n = 0u64;
    for blk in b3_vec.split("\"input_len\": ").skip(1) {
        let len: usize = blk.split(',').next().unwrap().parse().unwrap();
        let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        let exp_h = Digest::parse_hex(&field(blk, "hash")[..64]).unwrap();
        let mut s = Hasher::new();
        for ch in data.chunks(63) {
            s.update(ch);
        }
        vec_ok &= hash(&data) == exp_h
            && s.finalize() == exp_h
            && keyed_hash(KEY, &data) == Digest::parse_hex(&field(blk, "keyed_hash")[..64]).unwrap()
            && Digest::from_bytes(derive_key(CTX, &data)) == Digest::parse_hex(&field(blk, "derive_key")[..64]).unwrap();
        vec_n += 1;
    }
    vec_ok &= vec_n == 35;
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "det.blake3_vectors".into(),
        seed: Seed::Fixture("blake3-1.8.2-vectors".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_u64(35), "fixture:blake3/test_vectors.json".into())),
        observed: Some(if vec_ok || vec_n != 35 {
            TypedValue::from_u64(vec_n)
        } else {
            TypedValue::Str("blake3_vector_digest_mismatch".into())
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if vec_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!vec_ok).then(|| "blake3_vector_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let clock = Stopwatch::now();
    let man_val = |k: &str| {
        ka12_manifest
            .lines()
            .find_map(|l| l.trim().strip_prefix(&format!("{k} = \"")).and_then(|s| s.strip_suffix('"')))
            .unwrap()
            .to_owned()
    };
    let in12_sha: String = sha256_bytes(&ka12_inputs).iter().map(|b| format!("{b:02x}")).collect();
    let in12_ok = ka12_inputs.len() == 240_016
        && &ka12_inputs[0..8] == b"FPLNKA12"
        && u32::from_le_bytes(ka12_inputs[8..12].try_into().unwrap()) == 1
        && u32::from_le_bytes(ka12_inputs[12..16].try_into().unwrap()) == 10_000
        && b3(&ka12_inputs) == man_val("inputs_blake3")
        && in12_sha == man_val("inputs_sha256");
    let mut out12 = Vec::with_capacity(90_000);
    let mut canon12_ok = in12_ok;
    if in12_ok {
        for idx in 0..10_000usize {
            let off = 16 + idx * 24;
            canon12_ok &= ka12_inputs[off + 1..off + 8] == [0; 7];
            let a = f64::from_bits(u64::from_le_bytes(ka12_inputs[off + 8..off + 16].try_into().unwrap()));
            let b = f64::from_bits(u64::from_le_bytes(ka12_inputs[off + 16..off + 24].try_into().unwrap()));
            let y = match ka12_inputs[off] {
                0 => exp(a), 1 => ln(a), 2 => pow(a, b), 3 => sin(a), 4 => cos(a), 5 => atan2(a, b), 6 => cbrt(a),
                other => panic!("bad opcode {other}"),
            }.unwrap();
            canon12_ok &= CanonicalF64::new(y).is_ok();
            out12.push(0u8);
            out12.extend_from_slice(&y.to_bits().to_le_bytes());
        }
    }
    let got12_b3 = b3(&out12);
    let got12_sha: String = sha256_bytes(&out12).iter().map(|b| format!("{b:02x}")).collect();
    let pin12_b3 = man_val("expected_output_blake3");
    let pin12_sha = man_val("expected_output_sha256");
    let ok12 = canon12_ok && got12_b3 == pin12_b3 && got12_sha == pin12_sha;
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "det.ka_sub_12".into(),
        seed: Seed::Fixture("ka-sub-12".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::Digest(pin12_b3.clone()), "fixture:ka-sub-12/manifest.toml".into())),
        observed: Some(if ok12 || got12_b3 != pin12_b3 {
            TypedValue::Digest(got12_b3.clone())
        } else {
            TypedValue::Str("ka_sub_12_input_or_sha256_mismatch".into())
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if ok12 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok12).then(|| "ka_sub_12_digest_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let clock = Stopwatch::now();
    // Property: round-trip A -> B -> A within 1 unit of declared scale (TOL-BD014-ROUNDTRIP).
    let mut rt_state = 0x3814_0000_0000_2026_u64;
    let mut rt_samples = vec![0_i128, -1, 1, -1_000_000, 1_000_000];
    for i in 0..64 {
        rt_state = rt_state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mag = i128::from(rt_state % 10_000_000) + 1;
        rt_samples.push(if i % 3 == 0 { -mag } else { mag });
    }
    let mut max_err_q = 0_i128;
    let mut roundtrip = Vec::new();
    for mant in rt_samples {
        let g = ExactQty::<GasVolume>::new(mant, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
        let gf = rebase_gas(&g, &bid("BASE-REF-14696-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &r_he, &reg).unwrap();
        let gb = rebase_gas(&gf.quantity, &bid("BASE-US-1473-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &r_he, &reg).unwrap();
        for value in [g.mantissa(), gf.quantity.mantissa(), gb.quantity.mantissa()] {
            roundtrip.extend_from_slice(&value.to_le_bytes());
        }
        max_err_q = max_err_q.max((gb.quantity.mantissa() - g.mantissa()).abs());
        let e = ExactQty::<EnergyKind>::new(mant, 3, 3, 3, bid("BTU-IT"), &reg).unwrap();
        for tgt in ["SI", "BTU-59F"] {
            let ef = convert_basis(&e, &bid(tgt), 3, &r_he, &reg).unwrap();
            let eb = convert_basis(&ef.quantity, &bid("BTU-IT"), 3, &r_he, &reg).unwrap();
            for value in [e.mantissa(), ef.quantity.mantissa(), eb.quantity.mantissa()] {
                roundtrip.extend_from_slice(&value.to_le_bytes());
            }
            max_err_q = max_err_q.max((eb.quantity.mantissa() - e.mantissa()).abs());
        }
        let l = ExactQty::<LiquidVolume>::new(mant, 3, 3, 3, bid("BASE-BBL-60F-GSV"), &reg).unwrap();
        let lf = convert_basis(&l, &bid("BASE-M3-60F-GSV"), 4, &r_he, &reg).unwrap();
        let lb = convert_basis(&lf.quantity, &bid("BASE-BBL-60F-GSV"), 3, &r_he, &reg).unwrap();
        for value in [l.mantissa(), lf.quantity.mantissa(), lb.quantity.mantissa()] {
            roundtrip.extend_from_slice(&value.to_le_bytes());
        }
        max_err_q = max_err_q.max((lb.quantity.mantissa() - l.mantissa()).abs());
    }
    let rt_tol = tol_ratio(&unit_tols, "TOL-BD014-ROUNDTRIP", ToleranceKind::Absolute);
    let rt_ok = roundtrip.len() == 69 * 4 * 3 * 16 && max_err_q <= 1 && rt_tol.is_some_and(|tol| abs_diff_le(Rational::from_integer(max_err_q), Rational::ZERO, tol));
    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "prop.roundtrip".into(),
        seed: Seed::Generator { value: 0x3814_0000_0000_2026, range: Some((0, 64)) },
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_i128(0), "spec:BD-021".into())),
        observed: Some(if rt_ok || max_err_q > 1 {
            TypedValue::from_i128(max_err_q)
        } else {
            TypedValue::Str("missing_tol_bd014_roundtrip".into())
        }),
        cmp: "tol".into(), tolerance_id: Some("TOL-BD014-ROUNDTRIP".into()),
        verdict: if rt_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!rt_ok).then(|| "roundtrip_exceeded_tolerance".into()),
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    push(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "prop.bytes".into(),
        seed: Seed::Generator { value: quantity::SHUFFLE_SEED, range: Some((0, 64)) },
        inputs: BTreeMap::new(), expected: None, observed: Some(TypedValue::Digest(b3(&roundtrip))),
        cmp: "none".into(), tolerance_id: None, verdict: if rt_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(), reason: (!rt_ok).then(|| "roundtrip_bytes_incomplete".into()),
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let clock = Stopwatch::now();
    // Negative refusal matrix: 103, 180, 181, 182, 183, 184, 186, 187.
    let gv = ExactQty::<GasVolume>::new(1_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
    let gv_ref = ExactQty::<GasVolume>::new(1_000, 3, 3, 3, bid("BASE-REF-14696-60F-DRY"), &reg).unwrap();
    let en = ExactQty::<EnergyKind>::new(1_000, 3, 3, 3, bid("BTU-IT"), &reg).unwrap();
    let price_en = Price::new(Ccy::Usd, 125, 2, en.kind_and_basis()).unwrap();
    let r_he_rule = RoundingRule::new(r_he.clone(), RoundingMode::HalfEven, Source::new("fixture:BD-021", hash(b"fixture:BD-021")).unwrap()).unwrap();
    let liq = ExactQty::<LiquidVolume>::new(50_000, 2, 2, 2, bid("BASE-BBL-60F-GSV"), &reg).unwrap();
    let cal_id = CalendarId::parse("CAL-NAESB-BD021").unwrap();
    let ok103 = g23.require_hour_divisor(24) == Err(TimeError::SupportMismatch) && TimeError::SupportMismatch.refusal_code() == Some(103) && TimeError::SupportMismatch.exit_code() == Some(3);
    let heat_59 = ExactQty::<EnergyKind>::new(1_000, 3, 3, 3, bid("BTU-59F"), &reg).unwrap();
    let ok180 = en.checked_add(&heat_59).is_err_and(|e| e.code() == Some("FPLINE-REF-180") && e.exit_code() == 3)
        && gv.checked_sub(&gv_ref).err().filter(|e| e.exit_code() == 3).and_then(|e| e.code()) == Some("FPLINE-REF-180");
    let ok181 = energy_from_volume(&gv, None, &meter, period, 3, &r_he, &reg).err().filter(|e| e.exit_code() == 3).and_then(|e| e.code()) == Some("FPLINE-REF-181");
    let ok182 = price_en.quote(&gv, &r_he_rule).err().filter(|e| e.exit_code() == 3).and_then(|e| e.code()) == Some("FPLINE-REF-182")
        && Money::new(Ccy::Usd, 100).checked_add(Money::new(Ccy::Cad, 100)).err().filter(|e| e.exit_code() == 3).and_then(|e| e.code()) == Some("FPLINE-REF-182");
    let ok183 = gauge_to_absolute(Rational::from_integer(500), PressureUnit::Psi, &meter, period, None).err().filter(|e| e.exit_code() == 3).and_then(|e| e.code()) == Some("FPLINE-REF-183");
    let ok184 = ExactQty::<EnergyKind>::import(1, 3, 3, 3, "invented", "BTU-IT", &reg).err().filter(|e| e.exit_code() == 3).and_then(|e| e.code()) == Some("FPLINE-REF-184");
    let ok186 = DailyQty::new(liq.clone(), TimeBasis::GasDay(cal_id.clone()))
        .require_support(DailyQty::new(liq, TimeBasis::CalendarDay(cal_id)).time_basis())
        .err().filter(|e| e.exit_code() == 3).and_then(|e| e.code()) == Some("FPLINE-REF-186");
    let pressure_refused = quantity::compare_pressure(pressure, (PressureUnit::Kilopascal, atm_kpa), &tols, "TOL-KA-SUB-02")
        .is_err_and(|e| e.code() == Some("FPLINE-REF-180") && e.exit_code() == 3);
    let ok187 = tols.tolerance("TOL-MISSING-BD021").is_err_and(|e| e.refusal_code() == 187 && e.exit_code() == 3)
        && quantity::compare_pressure(pressure, pressure_oracle, &tols, "")
            .is_err_and(|e| e.code() == Some("FPLINE-REF-187") && e.exit_code() == 3);
    for (step_name, code, title, ok) in [
        ("refuse.support_mismatch", "FPLINE-REF-103", "SupportMismatch", ok103),
        ("refuse.basis_mismatch", "FPLINE-REF-180", "BasisMismatch", ok180),
        ("refuse.pressure_unit", "FPLINE-REF-180", "BasisMismatch", pressure_refused),
        ("refuse.missing_hv", "FPLINE-REF-181", "HeatingValueOrEosMismatch", ok181),
        ("refuse.currency_mismatch", "FPLINE-REF-182", "CurrencyMismatch", ok182),
        ("refuse.gauge_pressure", "FPLINE-REF-183", "GaugeAbsoluteAmbiguity", ok183),
        ("refuse.undeclared_unit", "FPLINE-REF-184", "UndeclaredUnit", ok184),
        ("refuse.gas_day_boundary", "FPLINE-REF-186", "GasDayBoundaryMismatch", ok186),
        ("refuse.missing_tolerance", "FPLINE-REF-187", "ToleranceUnregistered", ok187),
    ] {
        push(StepInput {
            ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: step_name.into(),
            seed: Seed::None, inputs: BTreeMap::new(),
            expected: Some((TypedValue::Refusal { code: code.into(), title: title.into() }, "spec:BD-021".into())),
            observed: Some(if ok {
                TypedValue::Refusal { code: code.into(), title: title.into() }
            } else {
                TypedValue::Str(format!("unexpected_non_{code}"))
            }),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: if ok { "refused" } else { "accepted" }.into(),
            reason: (!ok).then(|| format!("expected_{code}")),
            refusal: ok.then(|| (code.into(), title.into())),
            fault: None, exec: None, vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
        }).unwrap();
    }

    if let Some(ref xp) = xtask_opt {
        let capture = |args: &[&str]| run_binary("xtask", Path::new(xp), args,
            &BTreeMap::from([("TZ".into(), "UTC".into())]), false, None, Some(&root)).expect("run check-claims");
        let clean = capture(&["check-claims", "--json"]);
        let coverage = evidence::coverage(&clean.stdout);
        let good = clean.record.exit == Some(0) && coverage.is_some();
        let report = match coverage {
            Some(row) => TypedValue::Map(BTreeMap::from([
                ("registered".into(), TypedValue::from_u64(row.registered as u64)),
                ("scanned".into(), TypedValue::from_u64(row.scanned as u64)),
                ("files".into(), TypedValue::from_u64(row.files as u64)),
                ("exemptions".into(), TypedValue::from_u64(row.exemptions as u64)),
                ("casts".into(), TypedValue::from_u64(row.casts as u64)),
                ("exemption_digest".into(), TypedValue::Digest(row.exemption_digest)),
                ("violations".into(), TypedValue::from_u64(0)),
            ])),
            None => TypedValue::Digest(b3(&clean.stdout)),
        };
        push(StepInput {
            ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "exec.xtask_check_claims".into(),
            seed: Seed::None, inputs: BTreeMap::new(), expected: None, observed: Some(report),
            cmp: "none".into(), tolerance_id: None, verdict: if good { "PASS" } else { "FAIL" }.into(),
            decision: if good { "accepted" } else { "rejected" }.into(),
            reason: (!good).then(|| "check_claims_failed".into()),
            refusal: clean.refusal, fault: None, exec: Some(clean.record), vt_ns: None, elapsed_ms: clean.elapsed_ms,
        }).unwrap();
        for (name, source, control) in evidence::SEEDS {
            let dir = evidence::seed(&work, name, source);
            let seeded = capture(&["check-claims", "--json", "--crate-dir", &format!("fpline-ratebase={}", dir.display())]);
            let hit = seeded.record.exit == Some(1) && evidence::caught(&seeded.stdout, &dir, name, control);
            push(StepInput {
                ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: format!("exec.seed_{name}"),
                seed: Seed::Fixture(name.into()), inputs: BTreeMap::from([("public_signature".into(), b3(source.as_bytes()))]),
                expected: Some((TypedValue::Str(control.into()), "spec:BD-007".into())),
                observed: Some(TypedValue::Str(if hit { control } else { "missed" }.into())),
                cmp: "eq".into(), tolerance_id: None, verdict: if hit { "PASS" } else { "FAIL" }.into(),
                decision: if seeded.record.exit == Some(1) { "rejected" } else { "measured" }.into(),
                reason: (!hit).then(|| "wrong_or_missing_diagnostic".into()), refusal: seeded.refusal,
                fault: None, exec: Some(seeded.record), vt_ns: None, elapsed_ms: seeded.elapsed_ms,
            }).unwrap();
        }
    }

    let clock = Stopwatch::now();
    let cls_ok = ExactQty::<GasVolume>::OUTPUT_CLASS == OutputClass::Exact
        && ExactQty::<EnergyKind>::OUTPUT_CLASS == OutputClass::Exact
        && ExactQty::<LiquidVolume>::OUTPUT_CLASS == OutputClass::Exact
        && Rational::OUTPUT_CLASS == OutputClass::Exact
        && CanonicalF64::OUTPUT_CLASS == OutputClass::BitwisePortable
        && Digest::OUTPUT_CLASS == OutputClass::BitwisePortable
        && CivilDate::OUTPUT_CLASS == OutputClass::Exact
        && Instant::OUTPUT_CLASS == OutputClass::Exact
        && ClaimId::OUTPUT_CLASS == OutputClass::Exact
        && Money::OUTPUT_CLASS == OutputClass::Exact
        && FaAmount::OUTPUT_CLASS == OutputClass::Exact
        && fpline_money::fa::FaMappedAmount::OUTPUT_CLASS == OutputClass::Exact
        && fpline_formats::QtyParts::OUTPUT_CLASS == OutputClass::Exact;
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "det.classification_complete".into(),
        seed: Seed::None, inputs: base_inputs.clone(), expected: None,
        observed: Some(TypedValue::Map(BTreeMap::from([
            ("fields".into(), TypedValue::Map(field_classes)),
            ("output_digests".into(), TypedValue::Map(outputs)),
            ("declared_types".into(), TypedValue::Bool(cls_ok)),
        ]))),
        cmp: "none".into(), tolerance_id: None,
        verdict: if cls_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!cls_ok).then(|| "unclassified_output".into()),
        refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: format_elapsed_ms(clock.elapsed()),
    }).unwrap();

    let mut ctx = ValidationContext {
        expected_inputs: base_inputs,
        extra_tolerance_ids: BTreeSet::from(["TOL-KA-SUB-01".into(), "TOL-KA-SUB-02".into(), "TOL-BD014-ROUNDTRIP".into()]),
        ..ValidationContext::default()
    };
    if xtask_opt.is_some() {
        ctx.require_exec_steps.extend(["exec.xtask_check_claims", "exec.seed_pressure", "exec.seed_bad_cast"].map(String::from));
    }
    let elapsed = format_elapsed_ms(started.elapsed());
    let (bytes, rcpt) = log.finish(&ts, Some(&elapsed), None, "tests/e2e/bd-021-gate-units-det.sh", &mut cas, &ctx).expect("finish BD-021 log");
    drop(cas);
    let restored = CasStore::inspect_existing(&storage, |store| rcpt.restore_verified(store, &ctx)).unwrap().unwrap();
    assert_eq!(bytes, restored);
    let rep = validate_log_bytes(&bytes, &mut ctx);
    assert!(rep.valid, "{:?}", rep.failures);
    assert_eq!(rcpt.raw_log_digest, b3(&bytes));
    assert_eq!(rcpt.log_digest, rep.cas_root);
    let records = decode(&bytes).unwrap();
    let end_verdict = records.last().unwrap().get("verdict").unwrap().as_str().unwrap();
    let mut file = std::fs::File::create_new(&log_path).unwrap();
    file.write_all(&bytes).unwrap();
    file.sync_all().unwrap();
    println!(
        "FPLINE_BD021_SUMMARY:{{\"lane\":\"{}\",\"civil_rows\":{},\"blake3_vectors\":{},\"ka_sub_12_output_blake3\":\"{}\",\"fa_revision\":\"{}\",\"xtask_check_claims_ran\":{},\"rust_validator_ok\":{},\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"verdict\":\"{}\"}}",
        lane, civil_rows, vec_n, got12_b3, FA_COMPARISON_REVISION, xtask_opt.is_some(), rep.valid, rcpt.log_digest, rcpt.raw_log_digest, rcpt.trace_digest, end_verdict
    );
}

#[test]
fn e2e_bd_021_gate_units_det() {
    let root = repo_root();
    let self_exe = std::env::current_exe().expect("current_exe");
    let work = fresh_scratch("wrapper");
    let out_path = work.join("bd-021-gate-units-det.ndjson");
    let mut cmd = Command::new("bash");
    cmd.arg(root.join("tests/e2e/bd-021-gate-units-det.sh"))
        .arg(&out_path)
        .env("FPLINE_BD021_PROBE_BIN", &self_exe);
    if let Some(xb) = discover_xtask() {
        cmd.env("FPLINE_XTASK_BIN", xb);
    }
    let output = cmd.output().expect("spawn bd-021-gate-units-det.sh");
    assert!(
        output.status.success(),
        "bd-021-gate-units-det.sh failed (rc={:?})\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(out_path.is_file());
    let summary = json::parse(&output.stdout).expect("independent BD-021 measurement summary");
    assert_eq!(evidence::text(&summary,"scope"), Some("measurement_only"));
    assert_eq!(evidence::text(&summary,"verdict"), Some("PASS"));
    assert_eq!(evidence::text(&summary,"raw_log_digest"), Some(b3(&std::fs::read(out_path).unwrap()).as_str()));
}

/// Central collector. FPLINE_BD021_MATRIX is the JSON string array of
/// --compare arguments after OUTPUT (candidate, four --lane groups and the
/// BD-015 --money custody pair). Its trusted pins come from the verifier.
#[test]
#[ignore = "requires the four CI builds and independently verified BD-015 logs"]
fn bd021_compare_four_builds() {
    use fpline_coupon::testlog::append_validated_log;

    let json::Value::Array(args) = json::parse(required("MATRIX").as_bytes()).unwrap() else {
        panic!("expected matrix arguments");
    };
    let args: Vec<_> = args.iter().map(|v| v.as_str().expect("matrix argument")).collect();
    let candidate = args.first().expect("candidate commit");
    let work = fresh_scratch("matrix");
    let path = work.join("matrix.ndjson");
    let root = repo_root();
    let run = Command::new("bash")
        .arg(root.join("tests/e2e/bd-021-gate-units-det.sh"))
        .arg("--compare")
        .arg(&path)
        .args(&args)
        .env("FPLINE_BD021_PROBE_BIN", std::env::current_exe().unwrap())
        .env("FPLINE_BD021_BUILD_SOURCE",
            option_env!("RCH_BUILD_SOURCE").or(option_env!("GITHUB_SHA")).unwrap_or(""))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(run.status.success(), "matrix at {}: {}", path.display(), String::from_utf8_lossy(&run.stderr));
    let summary = json::parse(&run.stdout).unwrap();
    assert_eq!(evidence::text(&summary, "scope"), Some("matrix_comparison"));
    assert_eq!(evidence::text(&summary, "candidate"), Some(*candidate));
    assert_eq!(evidence::text(&summary, "verdict"), Some("PASS"));
    let bytes = std::fs::read(&path).unwrap();
    let records = decode(&bytes).unwrap();
    assert_eq!(records.len(), 4);
    for (record, step) in records.iter().zip([
        "run.start", "matrix.gate_units_01", "matrix.gate_det_01", "run.end",
    ]) {
        assert_eq!(record.get("step").and_then(json::Value::as_str), Some(step));
        assert_eq!(record.get("verdict").and_then(json::Value::as_str), Some("PASS"));
    }
    let ctx = ValidationContext {
        expected_inputs: BTreeMap::from([
            ("commit".into(), b3(candidate.as_bytes())),
            ("driver".into(), b3(include_bytes!("../../../tests/e2e/bd_021.py"))),
            ("probe".into(), b3(include_bytes!("e2e_bd_021.rs"))),
            ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
        ]),
        ..ValidationContext::default()
    };
    let storage = work.join("matrix.ndjson.cas");
    let mut cas = CasStore::open(&storage).unwrap();
    let receipt = append_validated_log(&bytes, &mut cas, &ctx).unwrap();
    assert_eq!(evidence::text(&summary, "log_digest"), Some(receipt.raw_log_digest.as_str()));
    assert_eq!(evidence::text(&summary, "trace_digest"), Some(receipt.trace_digest.as_str()));
    drop(cas);
    let restored = CasStore::inspect_existing(&storage, |store| receipt.restore_verified(store, &ctx)).unwrap().unwrap();
    assert_eq!(restored, bytes);
    println!("BD-021 matrix log={} raw={} trace={} store={} qualification=pending_bd041_bd265_bd276",
        receipt.log_digest, receipt.raw_log_digest, receipt.trace_digest, storage.display());
}
