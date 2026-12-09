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

fn tol_ratio(reg: &TolRegistry, id: &str, expected_kind: ToleranceKind) -> Option<Rational> {
    let row = reg.tolerance(id).ok()?;
    if row.kind != expected_kind {
        return None;
    }
    let num: i128 = row.value.numerator().to_string().parse().ok()?;
    let den: u128 = row.value.denominator().to_string().parse().ok()?;
    Rational::new(num, den).ok()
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
    let log_path = PathBuf::from(std::env::var("FPLINE_BD021_LOG_PATH").expect("FPLINE_BD021_LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD021_RUN_ID").expect("FPLINE_BD021_RUN_ID");
    let ts = std::env::var("FPLINE_BD021_TS").expect("FPLINE_BD021_TS");
    let root = repo_root();
    let work = fresh_scratch("e2e");
    let mut cas = CasStore::open(work.join("cas")).expect("open CAS");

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
    let mut base_inputs = BTreeMap::from([
        ("blake3_vectors".into(), b3(b3_vec.as_bytes())),
        ("civil_1900_2200".into(), b3(civil_csv.as_bytes())),
        ("commit".into(), b3(b"bd021.gate_units_det.commit")),
        ("fixtures".into(), b3(tols_bytes)),
        ("fmt_qty_1_cad".into(), b3(&cad_bin)),
        ("fmt_qty_1_usd".into(), b3(&usd_bin)),
        ("ka_sub_12_inputs".into(), b3(&ka12_inputs)),
        ("ka_sub_12_manifest".into(), b3(ka12_manifest.as_bytes())),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
        ("tzif_chicago".into(), b3(tz_bytes)),
        ("unit_tolerances".into(), b3(unit_tols_bytes)),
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

    // KA-SUB-01: fold conversion receipt factors against registered TOL-KA-SUB-01 + mantissa check.
    let q01 = ExactQty::<GasVolume>::new(1_000_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
    let c01 = rebase_gas(&q01, &bid("BASE-REF-14696-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &r_he, &reg).unwrap();
    let factor01 = c01.receipt.factors.iter().try_fold(Rational::ONE, |acc, f| acc.checked_mul(f.value));
    let exp_f01 = Rational::new(10_023_135_547, 10_000_000_000).unwrap();
    let factor01_ok = matches!((factor01.as_ref().ok().copied(), tol_ratio(&tols, "TOL-KA-SUB-01", ToleranceKind::Absolute)), (Some(f), Some(t)) if abs_diff_le(f, exp_f01, t));
    let ok01 = c01.quantity.mantissa() == 1_002_314 && factor01_ok;
    let obs01 = if ok01 || c01.quantity.mantissa() != 1_002_314 {
        TypedValue::exact(c01.quantity.mantissa(), 3, "gas_volume", "BASE-REF-14696-60F-DRY")
    } else {
        TypedValue::Str(format!("factor_outside_tol:{factor01:?}"))
    };
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "ka.ka_sub_01".into(),
        seed: Seed::Fixture("ka-sub-01".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::exact(1_002_314, 3, "gas_volume", "BASE-REF-14696-60F-DRY"), "spec:BD-021".into())),
        observed: Some(obs01),
        cmp: "tol".into(), tolerance_id: Some("TOL-KA-SUB-01".into()),
        verdict: if ok01 { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!ok01).then(|| "ka_sub_01_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: Some(1), elapsed_ms: "0.1".into(),
    }).unwrap();

    // KA-SUB-02: load registered TOL-KA-SUB-02 (no hardcoded numeric tolerance literal).
    let atm_psia = constants::atmosphere_pascals().checked_div(constants::psi_pascals()).unwrap();
    let exp_02 = Rational::new(14_695_948_776, 1_000_000_000).unwrap();
    let ok02 = tol_ratio(&tols, "TOL-KA-SUB-02", ToleranceKind::Absolute)
        .is_some_and(|tol| abs_diff_le(atm_psia, exp_02, tol));
    let obs_02_f = atm_psia.numerator() as f64 / atm_psia.denominator() as f64;
    let exp_02_f = 14.695_948_776_f64;
    log.push_step(StepInput {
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
    log.push_step(StepInput {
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
        vt_ns: Some(5), elapsed_ms: "2".into(),
    }).unwrap();

    // KA-SUB-08: Money USD/CAD + both FA mappings + golden FMT-QTY-1 neutral-byte roundtrips.
    let cad = Money::new(Ccy::Cad, 100_000_001);
    let usd = Money::new(Ccy::Usd, -1_234);
    let usd_dec = Money::decode(&usd_bin);
    let cad_dec = Money::decode(&cad_bin);
    let ok08 = Money::decode(&cad.encode().unwrap()).unwrap() == cad
        && Money::decode(&usd.encode().unwrap()).unwrap() == usd
        && cad.to_fa_amount().unit == FA_CAD_UNIT
        && usd.to_fa_amount().unit == FA_USD_UNIT
        && Money::from_fa_amount(FaAmount::decode(&cad.to_fa_amount().encode()).unwrap()).unwrap() == cad
        && Money::from_fa_amount(FaAmount::decode(&usd.to_fa_amount().encode()).unwrap()).unwrap() == usd
        && usd_dec.is_ok_and(|m| m.ccy() == Ccy::Usd && m.encode().ok().as_deref() == Some(usd_bin.as_slice()))
        && cad_dec.is_ok_and(|m| m.ccy() == Ccy::Cad && m.encode().ok().as_deref() == Some(cad_bin.as_slice()));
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
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "det.blake3_vectors".into(),
        seed: Seed::Fixture("blake3-1.8.2-vectors".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_u64(35), "oracle:blake3/test_vectors.json".into())),
        observed: Some(if vec_ok || vec_n != 35 {
            TypedValue::from_u64(vec_n)
        } else {
            TypedValue::Str("blake3_vector_digest_mismatch".into())
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if vec_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!vec_ok).then(|| "blake3_vector_mismatch".into()), refusal: None, fault: None, exec: None,
        vt_ns: Some(7), elapsed_ms: "0.5".into(),
    }).unwrap();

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
        && u32::from_le_bytes(ka12_inputs[12..16].try_into().unwrap()) == 10_000
        && b3(&ka12_inputs) == man_val("inputs_blake3")
        && in12_sha == man_val("inputs_sha256");
    let mut out12 = Vec::with_capacity(90_000);
    let mut canon12_ok = in12_ok;
    if in12_ok {
        for idx in 0..10_000usize {
            let off = 16 + idx * 24;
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
    log.push_step(StepInput {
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
        vt_ns: Some(8), elapsed_ms: "3".into(),
    }).unwrap();

    // Property: round-trip A -> B -> A within 1 unit of declared scale (TOL-BD014-ROUNDTRIP).
    let mut rt_state = 0x3814_0000_0000_2026_u64;
    let mut rt_samples = vec![0_i128, -1, 1, -1_000_000, 1_000_000];
    for i in 0..64 {
        rt_state = rt_state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mag = i128::from(rt_state % 10_000_000) + 1;
        rt_samples.push(if i % 3 == 0 { -mag } else { mag });
    }
    let mut max_err_q = 0_i128;
    for mant in rt_samples {
        let g = ExactQty::<GasVolume>::new(mant, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
        let gf = rebase_gas(&g, &bid("BASE-REF-14696-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &r_he, &reg).unwrap();
        let gb = rebase_gas(&gf.quantity, &bid("BASE-US-1473-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &r_he, &reg).unwrap();
        max_err_q = max_err_q.max((gb.quantity.mantissa() - g.mantissa()).abs());
        let e = ExactQty::<EnergyKind>::new(mant, 3, 3, 3, bid("BTU-IT"), &reg).unwrap();
        for tgt in ["SI", "BTU-59F"] {
            let ef = convert_basis(&e, &bid(tgt), 3, &r_he, &reg).unwrap();
            let eb = convert_basis(&ef.quantity, &bid("BTU-IT"), 3, &r_he, &reg).unwrap();
            max_err_q = max_err_q.max((eb.quantity.mantissa() - e.mantissa()).abs());
        }
        let l = ExactQty::<LiquidVolume>::new(mant, 3, 3, 3, bid("BASE-BBL-60F-GSV"), &reg).unwrap();
        let lf = convert_basis(&l, &bid("BASE-M3-60F-GSV"), 4, &r_he, &reg).unwrap();
        let lb = convert_basis(&lf.quantity, &bid("BASE-BBL-60F-GSV"), 3, &r_he, &reg).unwrap();
        max_err_q = max_err_q.max((lb.quantity.mantissa() - l.mantissa()).abs());
    }
    let rt_tol = tol_ratio(&unit_tols, "TOL-BD014-ROUNDTRIP", ToleranceKind::Absolute);
    let rt_ok = rt_tol.is_some_and(|tol| abs_diff_le(Rational::from_integer(max_err_q), Rational::ZERO, tol));
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "prop.roundtrip".into(),
        seed: Seed::Generator { value: 0x3814_0000_0000_2026, range: Some((0, 64)) },
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_i128(1), "spec:BD-021".into())),
        observed: Some(if rt_ok || max_err_q > 1 {
            TypedValue::from_i128(max_err_q)
        } else {
            TypedValue::Str("missing_tol_bd014_roundtrip".into())
        }),
        cmp: "tol".into(), tolerance_id: Some("TOL-BD014-ROUNDTRIP".into()),
        verdict: if rt_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!rt_ok).then(|| "roundtrip_exceeded_tolerance".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(9), elapsed_ms: "0.4".into(),
    }).unwrap();

    // Negative refusal matrix: 103, 180, 181, 182, 183, 184, 186, 187.
    let gv = ExactQty::<GasVolume>::new(1_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
    let gv_ref = ExactQty::<GasVolume>::new(1_000, 3, 3, 3, bid("BASE-REF-14696-60F-DRY"), &reg).unwrap();
    let en = ExactQty::<EnergyKind>::new(1_000, 3, 3, 3, bid("BTU-IT"), &reg).unwrap();
    let price_en = Price::new(Ccy::Usd, 125, 2, en.kind_and_basis()).unwrap();
    let r_he_rule = RoundingRule::new(r_he.clone(), RoundingMode::HalfEven, Source::new("fixture:BD-021", hash(b"fixture:BD-021")).unwrap()).unwrap();
    let liq = ExactQty::<LiquidVolume>::new(50_000, 2, 2, 2, bid("BASE-BBL-60F-GSV"), &reg).unwrap();
    let cal_id = CalendarId::parse("CAL-NAESB-BD021").unwrap();
    let ok103 = g23.require_hour_divisor(24) == Err(TimeError::SupportMismatch) && TimeError::SupportMismatch.refusal_code() == Some(103);
    let ok180 = gv.checked_sub(&gv_ref).err().and_then(|e| e.code()) == Some("FPLINE-REF-180");
    let ok181 = energy_from_volume(&gv, None, &meter, period, 3, &r_he, &reg).err().and_then(|e| e.code()) == Some("FPLINE-REF-181");
    let ok182 = price_en.quote(&gv, &r_he_rule).err().and_then(|e| e.code()) == Some("FPLINE-REF-182")
        && Money::new(Ccy::Usd, 100).checked_add(Money::new(Ccy::Cad, 100)).err().and_then(|e| e.code()) == Some("FPLINE-REF-182");
    let ok183 = gauge_to_absolute(Rational::from_integer(500), PressureUnit::Psi, &meter, period, None).err().and_then(|e| e.code()) == Some("FPLINE-REF-183");
    let ok184 = ExactQty::<EnergyKind>::import(1, 3, 3, 3, "invented", "BTU-IT", &reg).err().and_then(|e| e.code()) == Some("FPLINE-REF-184");
    let ok186 = DailyQty::new(liq.clone(), TimeBasis::GasDay(cal_id.clone()))
        .require_support(DailyQty::new(liq, TimeBasis::CalendarDay(cal_id)).time_basis())
        .err().and_then(|e| e.code()) == Some("FPLINE-REF-186");
    let ok187 = tols.tolerance("TOL-MISSING-BD021").is_err_and(|e| e.to_string().contains("FPLINE-REF-187"));
    let mut vt = 10u64;
    for (step_name, code, title, ok) in [
        ("refuse.support_mismatch", "FPLINE-REF-103", "SupportMismatch", ok103),
        ("refuse.basis_mismatch", "FPLINE-REF-180", "BasisMismatch", ok180),
        ("refuse.missing_hv", "FPLINE-REF-181", "HeatingValueOrEosMismatch", ok181),
        ("refuse.currency_mismatch", "FPLINE-REF-182", "CurrencyMismatch", ok182),
        ("refuse.gauge_pressure", "FPLINE-REF-183", "GaugeAbsoluteAmbiguity", ok183),
        ("refuse.undeclared_unit", "FPLINE-REF-184", "UndeclaredUnit", ok184),
        ("refuse.gas_day_boundary", "FPLINE-REF-186", "GasDayBoundaryMismatch", ok186),
        ("refuse.missing_tolerance", "FPLINE-REF-187", "ToleranceUnregistered", ok187),
    ] {
        log.push_step(StepInput {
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
            fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
        }).unwrap();
        vt += 1;
    }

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
        && FaAmount::OUTPUT_CLASS == OutputClass::Exact;
    log.push_step(StepInput {
        ts: ts.clone(), gate: Some("GATE-DET-01".into()), stage: None, step: "det.classification_complete".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-021".into())),
        observed: Some(TypedValue::Bool(cls_ok)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if cls_ok { "PASS" } else { "FAIL" }.into(), decision: "measured".into(),
        reason: (!cls_ok).then(|| "unclassified_output".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
    }).unwrap();
    vt += 1;

    if let Some(ref xp) = xtask_opt {
        let cap = run_binary("xtask", Path::new(xp), &["check-claims"], &BTreeMap::from([("TZ".into(), "UTC".into())]), false, None, Some(&root)).expect("run xtask check-claims");
        let seeded = work.join("seeded_claims_crate");
        let seeded_src = seeded.join("src");
        std::fs::create_dir_all(&seeded_src).expect("create seeded claims crate");
        std::fs::write(seeded_src.join("lib.rs"), "pub fn bad_cast(x: u64) -> f64 { x as f64 }\n").expect("write seeded claims file");
        let neg = Command::new(xp)
            .args(["check-claims", "--crate-dir", &format!("fpline-ratebase={}", seeded.display())])
            .current_dir(&root)
            .output()
            .expect("run seeded check-claims negative");
        let neg_err = String::from_utf8_lossy(&neg.stderr);
        let neg_ok = neg.status.code() == Some(1)
            && neg_err.contains("fpline-ratebase")
            && neg_err.contains("violations=")
            && !neg_err.contains("violations=0");
        let ok = cap.record.exit == Some(0) && neg_ok;
        log.push_step(StepInput {
            ts: ts.clone(), gate: Some("GATE-UNITS-01".into()), stage: None, step: "exec.xtask_check_claims".into(),
            seed: Seed::None, inputs: BTreeMap::new(),
            expected: Some((TypedValue::Bool(true), "spec:BD-021".into())),
            observed: Some(TypedValue::Bool(ok)),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(), decision: if ok { "accepted" } else { "refused" }.into(),
            reason: (!ok).then(|| "check_claims_failed".into()),
            refusal: cap.refusal, fault: None, exec: Some(cap.record), vt_ns: Some(vt), elapsed_ms: cap.elapsed_ms,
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
