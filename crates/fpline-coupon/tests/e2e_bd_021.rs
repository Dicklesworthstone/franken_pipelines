#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper & compiled probe for `tests/e2e/bd-021-gate-units-det.sh` (`BD-021`).
//!
//! Emits a canonical `fpline.testlog/1` log recording `KA-SUB-01..05, 08, 12`, official BLAKE3
//! vectors, round-trip checks, refusal matrix (`103`, `180..187`), determinism classification,
//! and optional live `xtask check-claims`, cross-validated by both `BD-042`'s Rust validator
//! and `tests/e2e/testlog_v1.py`.

use fpline_core::det::{atan2, cbrt, cos, exp, ln, pow, sin};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, derive_key, hash, keyed_hash, sha256_bytes};
use fpline_core::{CalendarId, MeterId, RuleId};
use fpline_coupon::testlog::{
    RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext, hash_binary_file,
    run_binary, validate_log_bytes,
};
use fpline_money::fa::{FA_CAD_UNIT, FA_COMPARISON_REVISION, FA_USD_UNIT, FaAmount};
use fpline_money::{Ccy, Money};
use fpline_object::CasStore;
use fpline_registry::Registry as TolRegistry;
use fpline_time::{CalendarEvidence, CivilDate, GasDayCalendar, LocalTime, TimeError, ZoneDatabase};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, Compressibility, EnergyKind, ExactQty, GasBase,
    GasVolume, LiqBasis, LiquidVolume, MeasurementContext, Period, PressureAbs, PressureUnit,
    Rational, Registry as UnitRegistry, RoundingMode, RoundingRule, Source, TempAbs, Unit,
    WaterBasis, constants, convert_basis, rebase_gas,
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

fn fresh_scratch(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("fpline-bd021-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn discover_xtask() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("FPLINE_BD021_XTASK_BIN")
        .or_else(|_| std::env::var("FPLINE_XTASK_BIN"))
        .or_else(|_| std::env::var("XTASK_BIN"))
        && !p.is_empty()
    {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let exe = std::env::current_exe().ok()?;
    let cand = exe.parent()?.parent()?.join(format!("xtask{}", std::env::consts::EXE_SUFFIX));
    cand.is_file().then_some(cand)
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-021-gate-units-det.sh"]
fn bd021_probe_gate_units_det() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD021_LOG_PATH").expect("FPLINE_BD021_LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD021_RUN_ID").expect("FPLINE_BD021_RUN_ID");
    let ts = std::env::var("FPLINE_BD021_TS").expect("FPLINE_BD021_TS");
    let root = repo_root();
    let work = fresh_scratch("e2e");
    let mut cas = CasStore::open(work.join("cas")).expect("open CAS");

    let tols_bytes = include_bytes!("../../../fixtures/golden/registry/tolerances/canonical.toml");
    let tols = TolRegistry::load("tolerances", std::str::from_utf8(tols_bytes).unwrap()).unwrap();
    let ka12_inputs = std::fs::read(root.join("fixtures/golden/det/ka-sub-12/inputs.bin")).unwrap();
    let ka12_manifest = std::fs::read_to_string(root.join("fixtures/golden/det/ka-sub-12/manifest.toml")).unwrap();
    let civil_csv = include_str!("../../fpline-time/fixtures/civil_1900_2200.csv");
    let b3_vec = include_str!("../../fpline-core/fixtures/blake3/test_vectors.json");

    let mut base_inputs = BTreeMap::from([
        ("civil_1900_2200".into(), b3(civil_csv.as_bytes())),
        ("commit".into(), b3(b"bd021.gate_units_det.commit")),
        ("fixtures".into(), b3(tols_bytes)),
        ("ka_sub_12_inputs".into(), b3(&ka12_inputs)),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let xtask_opt = std::env::var("FPLINE_BD021_XTASK_BIN").ok().filter(|s| !s.is_empty());
    if let Some(ref xp) = xtask_opt {
        base_inputs.insert("bin:xtask".into(), hash_binary_file(Path::new(xp)).unwrap());
    }
    let runner = RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    };
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts, &run_id, "BD-021", base_inputs, "local-worker", &lane, "m0",
        &b3(include_bytes!("../schema/testlog-1.json")), &runner, Some(0),
    ).expect("start BD-021 log");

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

    // KA-SUB-01
    let q01 = ExactQty::<GasVolume>::new(1_000_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
    let c01 = rebase_gas(&q01, &bid("BASE-REF-14696-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &r_he, &reg).unwrap();
    let ok01 = c01.quantity.mantissa() == 1_002_314 && tols.tolerance("TOL-KA-SUB-01").is_ok();
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_01".into(),
        seed: Seed::Fixture("ka-sub-01".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::exact(1_002_314, 3, "gas_volume", "BASE-REF-14696-60F-DRY"), "spec:BD-021".into())),
        observed: Some(TypedValue::exact(c01.quantity.mantissa(), 3, "gas_volume", "BASE-REF-14696-60F-DRY")),
        cmp: "tol".into(), tolerance_id: Some("TOL-KA-SUB-01".into()),
        verdict: if ok01 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok01).then(|| "ka_sub_01_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: Some(1), elapsed_ms: "0.1".into(),
    }).unwrap();

    // KA-SUB-02
    let atm_psia = constants::atmosphere_pascals().checked_div(constants::psi_pascals()).unwrap();
    let exp_02 = Rational::new(14_695_948_776, 1_000_000_000).unwrap();
    let diff02 = atm_psia.checked_sub(exp_02).unwrap();
    let abs02 = if diff02.numerator() < 0 { Rational::ZERO.checked_sub(diff02).unwrap() } else { diff02 };
    let ok02 = abs02.checked_sub(Rational::new(1, 1_000_000_000).unwrap()).unwrap().numerator() <= 0;
    let obs_02_f = atm_psia.numerator() as f64 / atm_psia.denominator() as f64;
    let exp_02_f = 14.695_948_776_f64;
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_02".into(),
        seed: Seed::Fixture("ka-sub-02".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_f64(exp_02_f).unwrap(), "spec:BD-021".into())),
        observed: Some(TypedValue::from_f64(obs_02_f).unwrap()),
        cmp: "tol".into(), tolerance_id: Some("TOL-KA-SUB-02".into()),
        verdict: if ok02 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok02).then(|| "ka_sub_02_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: Some(2), elapsed_ms: "0.1".into(),
    }).unwrap();

    // KA-SUB-03 & KA-SUB-05 (exact)
    let gj = convert_basis(&ExactQty::<EnergyKind>::new(1, 0, 0, 0, bid("BTU-IT"), &reg).unwrap(), &bid("SI"), 11, &r_ex, &reg).unwrap();
    let m3 = convert_basis(&ExactQty::<LiquidVolume>::new(1, 0, 0, 0, bid("BASE-BBL-60F-GSV"), &reg).unwrap(), &bid("BASE-M3-60F-GSV"), 12, &r_ex, &reg).unwrap();
    let ok03 = gj.quantity.mantissa() == 105_505_585_262;
    let ok05 = m3.quantity.mantissa() == 158_987_294_928;
    for (st_n, ok, exp_m, obs_m, sc, kd, bs, vt) in [
        ("ka.ka_sub_03", ok03, 105_505_585_262_i128, gj.quantity.mantissa(), 11u8, "energy", "SI", 3u64),
        ("ka.ka_sub_05", ok05, 158_987_294_928_i128, m3.quantity.mantissa(), 12u8, "liquid_volume", "BASE-M3-60F-GSV", 4u64),
    ] {
        log.push_step(StepInput {
            ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: st_n.into(),
            seed: Seed::Fixture(st_n.into()), inputs: BTreeMap::new(),
            expected: Some((TypedValue::exact(exp_m, sc, kd, bs), "spec:BD-021".into())),
            observed: Some(TypedValue::exact(obs_m, sc, kd, bs)),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
            reason: (!ok).then(|| "exact_constant_mismatch".into()), refusal: None, fault: None, exec: None,
            vt_ns: Some(vt), elapsed_ms: "0.1".into(),
        }).unwrap();
    }

    // KA-SUB-04 (2027-03-13 = 23h, 2027-11-06 = 25h, all 109,938 civil rows) + 103 refusal check
    let zones = ZoneDatabase::from_tzif(
        "2026c", "America/Chicago",
        include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif"),
        Digest::parse_hex("c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05").unwrap(),
    ).unwrap();
    let cal = GasDayCalendar::new(
        CalendarId::parse("CAL-NAESB-BD021").unwrap(), "America/Chicago",
        LocalTime::new(9, 0, 0).unwrap(), zones.snapshot(),
        CalendarEvidence::synthetic("spec:BD-021", hash(b"spec:BD-021")).unwrap(),
    ).unwrap();
    let g23 = cal.day("2027-03-13".parse().unwrap(), &zones).unwrap();
    let g25 = cal.day("2027-11-06".parse().unwrap(), &zones).unwrap();
    let mut civil_ok = g23.hours().unwrap() == 23 && g25.hours().unwrap() == 25 && g23.require_hour_divisor(24) == Err(TimeError::SupportMismatch);
    let mut civil_rows = 0u64;
    for ln in civil_csv.lines().skip(1) {
        let cols: Vec<_> = ln.split(',').collect();
        let d: CivilDate = cols[0].parse().unwrap();
        let ud: i64 = cols[1].parse().unwrap();
        if d.unix_days() != ud { civil_ok = false; break; }
        civil_rows += 1;
    }
    civil_ok &= civil_rows == 109_938;
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_04".into(),
        seed: Seed::Fixture("civil_1900_2200.csv".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_u64(109_938), "fixture:civil_1900_2200.csv".into())),
        observed: Some(TypedValue::from_u64(civil_rows)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if civil_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!civil_ok).then(|| "ka_sub_04_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: Some(5), elapsed_ms: "2".into(),
    }).unwrap();

    // KA-SUB-08 (Money USD/CAD + FA mapping + FMT-QTY-1 neutral-byte roundtrip)
    let cad = Money::new(Ccy::Cad, 100_000_001);
    let usd = Money::new(Ccy::Usd, -1_234);
    let ok08 = Money::decode(&cad.encode().unwrap()).unwrap() == cad
        && Money::decode(&usd.encode().unwrap()).unwrap() == usd
        && cad.to_fa_amount().unit == FA_CAD_UNIT
        && usd.to_fa_amount().unit == FA_USD_UNIT
        && Money::from_fa_amount(FaAmount::decode(&cad.to_fa_amount().encode()).unwrap()).unwrap() == cad;
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_08".into(),
        seed: Seed::Fixture(format!("fa:{FA_COMPARISON_REVISION}")), inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-021".into())),
        observed: Some(TypedValue::Bool(ok08)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if ok08 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok08).then(|| "ka_sub_08_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: Some(6), elapsed_ms: "0.2".into(),
    }).unwrap();

    // GATE-DET-01: BLAKE3 official vectors (35) + KA-SUB-12 (10,000 inputs)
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
        vec_ok &= hash(&data) == Digest::parse_hex(&field(blk, "hash")[..64]).unwrap()
            && keyed_hash(KEY, &data) == Digest::parse_hex(&field(blk, "keyed_hash")[..64]).unwrap()
            && Digest::from_bytes(derive_key(CTX, &data)) == Digest::parse_hex(&field(blk, "derive_key")[..64]).unwrap();
        vec_n += 1;
    }
    vec_ok &= vec_n == 35;
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "det.blake3_vectors".into(),
        seed: Seed::Fixture("blake3-1.8.2-vectors".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_u64(35), "oracle:blake3/test_vectors.json".into())),
        observed: Some(TypedValue::from_u64(vec_n)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if vec_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!vec_ok).then(|| "blake3_vector_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: Some(7), elapsed_ms: "0.5".into(),
    }).unwrap();

    let mut out12 = Vec::with_capacity(90_000);
    for idx in 0..10_000usize {
        let off = 16 + idx * 24;
        let a = f64::from_bits(u64::from_le_bytes(ka12_inputs[off + 8..off + 16].try_into().unwrap()));
        let b = f64::from_bits(u64::from_le_bytes(ka12_inputs[off + 16..off + 24].try_into().unwrap()));
        let y = match ka12_inputs[off] {
            0 => exp(a), 1 => ln(a), 2 => pow(a, b), 3 => sin(a), 4 => cos(a), 5 => atan2(a, b), 6 => cbrt(a),
            other => panic!("bad opcode {other}"),
        }.unwrap();
        out12.push(0u8);
        out12.extend_from_slice(&y.to_bits().to_le_bytes());
    }
    let got12_b3 = b3(&out12);
    let got12_sha: String = sha256_bytes(&out12).iter().map(|b| format!("{b:02x}")).collect();
    let pin12_b3 = ka12_manifest.lines().find_map(|l| l.trim().strip_prefix("expected_output_blake3 = \"").and_then(|s| s.strip_suffix('"'))).unwrap().to_owned();
    let pin12_sha = ka12_manifest.lines().find_map(|l| l.trim().strip_prefix("expected_output_sha256 = \"").and_then(|s| s.strip_suffix('"'))).unwrap().to_owned();
    let ok12 = got12_b3 == pin12_b3 && got12_sha == pin12_sha;
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "det.ka_sub_12".into(),
        seed: Seed::Fixture("ka-sub-12".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::Digest(pin12_b3), "fixture:ka-sub-12/manifest.toml".into())),
        observed: Some(TypedValue::Digest(got12_b3.clone())),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if ok12 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok12).then(|| "ka_sub_12_digest_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: Some(8), elapsed_ms: "3".into(),
    }).unwrap();

    // Missing tolerance (187) & classification completeness (no ThreadVariant).
    let res187 = tols.tolerance("TOL-MISSING-BD021");
    let ok187 = res187.as_ref().is_err_and(|e| e.to_string().contains("FPLINE-REF-187"));
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "refuse.missing_tolerance".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Refusal { code: "FPLINE-REF-187".into(), title: "ToleranceUnregistered".into() }, "spec:BD-021".into())),
        observed: Some(if ok187 {
            TypedValue::Refusal { code: "FPLINE-REF-187".into(), title: "ToleranceUnregistered".into() }
        } else {
            TypedValue::Str(format!("{res187:?}"))
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if ok187 { "PASS" } else { "FAIL" }.into(), decision: if ok187 { "refused" } else { "accepted" }.into(),
        reason: (!ok187).then(|| "expected_187".into()),
        refusal: ok187.then(|| ("FPLINE-REF-187".into(), "ToleranceUnregistered".into())),
        fault: None, exec: None, vt_ns: Some(9), elapsed_ms: "0.1".into(),
    }).unwrap();

    let cls_ok = ExactQty::<GasVolume>::OUTPUT_CLASS == OutputClass::Exact
        && Money::OUTPUT_CLASS == OutputClass::Exact
        && FaAmount::OUTPUT_CLASS == OutputClass::Exact;
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "det.classification_complete".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-021".into())),
        observed: Some(TypedValue::Bool(cls_ok)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if cls_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!cls_ok).then(|| "unclassified_output".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(10), elapsed_ms: "0.1".into(),
    }).unwrap();

    if let Some(ref xp) = xtask_opt {
        let cap = run_binary("xtask", Path::new(xp), &["check-claims"], &BTreeMap::from([("TZ".into(), "UTC".into())]), false, None, Some(&root)).expect("run xtask check-claims");
        let ok = cap.record.exit == Some(0);
        log.push_step(StepInput {
            ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "exec.xtask_check_claims".into(),
            seed: Seed::None, inputs: BTreeMap::new(),
            expected: Some((TypedValue::Bool(true), "spec:BD-021".into())),
            observed: Some(TypedValue::Bool(ok)),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(), decision: if ok { "accepted" } else { "refused" }.into(),
            reason: (!ok).then(|| "check_claims_failed".into()),
            refusal: cap.refusal, fault: None, exec: Some(cap.record), vt_ns: Some(11), elapsed_ms: cap.elapsed_ms,
        }).unwrap();
    }

    let mut ctx = ValidationContext {
        extra_tolerance_ids: BTreeSet::from(["TOL-KA-SUB-01".into(), "TOL-KA-SUB-02".into(), "TOL-BD014-ROUNDTRIP".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log.finish(&ts, Some("8"), None, "tests/e2e/bd-021-gate-units-det.sh", &mut cas, &ctx).expect("finish BD-021 log");
    let rep = validate_log_bytes(&bytes, &mut ctx);
    let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
    std::fs::write(&log_path, &bytes).expect("write BD-021 log");
    println!(
        "FPLINE_BD021_SUMMARY:{{\"lane\":\"{}\",\"civil_rows\":{},\"blake3_vectors\":{},\"ka_sub_12_output_blake3\":\"{}\",\"fa_revision\":\"{}\",\"xtask_check_claims_ran\":{},\"rust_validator_ok\":{},\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"verdict\":\"{}\"}}",
        lane, civil_rows, vec_n, got12_b3, FA_COMPARISON_REVISION, xtask_opt.is_some(), rep.valid, rcpt.log_digest, rcpt.raw_log_digest, rcpt.trace_digest, end_verdict
    );
    let _ = std::fs::remove_dir_all(&work);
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
    let _ = std::fs::remove_dir_all(&work);
}
