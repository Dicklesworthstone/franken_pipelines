#![forbid(unsafe_code)]

//! Unified `BD-021` (`GATE-UNITS-01` + M0 `GATE-DET-01`) unit, property, canonical
//! `FMT-QTY-1` (PR2), negative refusal (`103`, `180..187`), and determinism-class test suite.
//!
//! Honest disclosures:
//! - Single lane (`x86_64-linux`) verified remotely here; `aarch64-darwin` cross-lane receipt
//!   comparison awaits the multi-lane CI job (see `BD-021` step 7).
//! - FA mapping checks against the retained `e60659d632b92307f7bec163d1999747f9ada9c2` snapshot
//!   (`FA_COMPARISON_REVISION`) because historical FA rev `b91345bc5` returned HTTP 404.
//! - `KA-CAP-03` (`TimeBasis` full law) remains M1 (`BD-139`).

#[path = "bd021/evidence.rs"]
mod evidence;
#[path = "bd021/quantity.rs"]
mod quantity;

use fpline_core::det::{atan2, cbrt, cos, exp, ln, pow, sin};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher, derive_key, hash, keyed_hash, sha256_bytes};
use fpline_core::{CalendarId, CanonicalF64, ClaimId, MeterId, NumericError, RuleId};
use fpline_money::fa::{FA_CAD_UNIT, FA_COMPARISON_REVISION, FA_USD_UNIT, FaAmount};
use fpline_money::{Ccy, Money, Price};
use fpline_registry::{Registry as TolRegistry, ToleranceKind};
use fpline_time::{
    CalendarEvidence, CivilDate, GasDayCalendar, Instant, LocalTime, TimeError, ZoneDatabase,
};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, Compressibility, DailyQty, EnergyKind, ExactQty,
    FractionKind, GasBase, GasVolume, LiqBasis, LiquidVolume, MeasurementContext, Period,
    PressureAbs, PressureUnit, Rational, Registry as UnitRegistry, RoundingMode, RoundingRule,
    Source, TempAbs, TimeBasis, Unit, WaterBasis, constants, convert_basis, energy_from_volume,
    gauge_to_absolute, rebase_gas,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn sha256_hex(bytes: &[u8]) -> String {
    sha256_bytes(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn seed_tolerances() -> TolRegistry {
    TolRegistry::load(
        "tolerances",
        include_str!("../../../fixtures/golden/registry/tolerances/canonical.toml"),
    )
    .expect("load canonical seed tolerances")
}

fn tol_ratio(reg: &TolRegistry, id: &str, expected_kind: ToleranceKind) -> Rational {
    let row = reg.tolerance(id).unwrap_or_else(|e| panic!("missing tolerance {id}: {e}"));
    assert_eq!(row.kind, expected_kind);
    Rational::new(row.value.numerator(), row.value.denominator()).expect("rational tolerance")
}

fn src() -> Source {
    Source::new("fixture:BD-021", hash(b"fixture:BD-021")).unwrap()
}

fn bid(s: &str) -> BasisId {
    BasisId::parse(s).unwrap()
}

fn rid_half_even() -> RuleId {
    RuleId::parse("ROUND-BD021-HALF-EVEN").unwrap()
}

fn rid_exact() -> RuleId {
    RuleId::parse("ROUND-BD021-EXACT").unwrap()
}

fn unit_registry() -> UnitRegistry {
    let row = |name, unit, def| BasisRow::new(bid(name), unit, def, src()).unwrap();
    let t60 = TempAbs::fahrenheit(Rational::from_integer(60)).unwrap();
    let gas_base = |p: Rational, pu: PressureUnit, t: TempAbs| {
        BasisDefinition::Gas(GasBase {
            pressure: PressureAbs::new(p, pu).unwrap(),
            temperature: t,
            water: WaterBasis::Dry,
            source: src(),
        })
    };
    UnitRegistry::new(
        vec![
            row("BASE-US-1473-60F-DRY", Unit::Mcf, gas_base(Rational::new(1473, 100).unwrap(), PressureUnit::Psi, t60)),
            row("BASE-REF-14696-60F-DRY", Unit::Mcf, gas_base(Rational::new(1837, 125).unwrap(), PressureUnit::Psi, t60)),
            row("BASE-US-1473-60F-DRY-METRIC", Unit::ThousandCubicMetres, gas_base(Rational::new(1473, 100).unwrap(), PressureUnit::Psi, t60)),
            row("BTU-IT", Unit::Dth, BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: constants::btu_it_joules() }),
            row("BTU-59F", Unit::Mmbtu, BasisDefinition::Energy { btu: BtuDef::F59, joules_per_btu: Rational::new(105_480, 100).unwrap() }),
            row("SI", Unit::Gigajoule, BasisDefinition::SiEnergy),
            row("BASE-BBL-60F-GSV", Unit::Barrel, BasisDefinition::Liquid(LiqBasis::Gsv60F)),
            row("BASE-M3-60F-GSV", Unit::CubicMetre, BasisDefinition::Liquid(LiqBasis::Gsv60F)),
            row("BASE-DIMENSIONLESS", Unit::Fraction, BasisDefinition::Dimensionless),
            row("SI", Unit::Pascal, BasisDefinition::AbsolutePressure),
            row("SI", Unit::Kelvin, BasisDefinition::AbsoluteTemperature),
        ],
        vec![
            RoundingRule::new(rid_half_even(), RoundingMode::HalfEven, src()).unwrap(),
            RoundingRule::new(rid_exact(), RoundingMode::Exact, src()).unwrap(),
        ],
    )
    .expect("build unit registry")
}

fn eval_det_op(op: u8, a: f64, b: f64) -> Result<f64, NumericError> {
    match op {
        0 => exp(a),
        1 => ln(a),
        2 => pow(a, b),
        3 => sin(a),
        4 => cos(a),
        5 => atan2(a, b),
        6 => cbrt(a),
        other => panic!("unexpected KA-SUB-12 opcode {other}"),
    }
}

fn abs_diff_rat(a: Rational, b: Rational) -> Rational {
    let d = a.checked_sub(b).unwrap();
    if d.numerator() < 0 {
        Rational::ZERO.checked_sub(d).unwrap()
    } else {
        d
    }
}

fn rat_le(a: Rational, b: Rational) -> bool {
    a.checked_sub(b).unwrap().numerator() <= 0
}

// ---------------------------------------------------------------------------
// 1. All 11 unit tests explicitly named in BD-021
// ---------------------------------------------------------------------------

#[test]
fn ka_sub_01_case() {
    let reg = unit_registry();
    let tols = seed_tolerances();
    let tol = tol_ratio(&tols, "TOL-KA-SUB-01", ToleranceKind::Absolute); // 1e-10
    let meter = MeterId::parse("MTR-bd021").unwrap();
    let period = Period::new(0, 86_400).unwrap();
    let q = ExactQty::<GasVolume>::new(1_000_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
    let conv = rebase_gas(
        &q,
        &bid("BASE-REF-14696-60F-DRY"),
        MeasurementContext { meter: &meter, period },
        &Compressibility::Ideal,
        3,
        &rid_half_even(),
        &reg,
    )
    .expect("rebase 14.73 -> 14.696");
    let factor = conv
        .receipt
        .factors
        .iter()
        .try_fold(Rational::ONE, |acc, f| acc.checked_mul(f.value))
        .unwrap();
    let expected_factor = Rational::new(10_023_135_547, 10_000_000_000).unwrap();
    assert!(rat_le(abs_diff_rat(factor, expected_factor), tol), "factor {factor:?} outside TOL-KA-SUB-01");
    // 1,000.000 Mcf -> 1,002.314 Mcf at 10^-3 scale.
    assert_eq!(conv.quantity.mantissa(), 1_002_314);
    assert_eq!(conv.quantity.scale(), 3);
}

#[test]
fn ka_sub_02_case() {
    let tols = seed_tolerances();
    let tol = tol_ratio(&tols, "TOL-KA-SUB-02", ToleranceKind::Absolute); // 1e-9
    let psia = constants::atmosphere_pascals()
        .checked_div(constants::psi_pascals())
        .unwrap();
    let expected = Rational::new(14_695_948_776, 1_000_000_000).unwrap();
    let converted = PressureAbs::new(Rational::new(101_325, 1_000).unwrap(), PressureUnit::Kilopascal)
        .unwrap().in_unit(PressureUnit::Psi).unwrap();
    assert_eq!(converted, psia);
    let compare = |reading| quantity::compare_pressure(
        (PressureUnit::Psi, reading), (PressureUnit::Psi, expected), &tols, "TOL-KA-SUB-02").unwrap();
    assert!(compare(converted));
    assert!(compare(expected.checked_add(tol).unwrap()));
    assert!(!compare(expected.checked_sub(tol).unwrap().checked_sub(tol).unwrap()));
    assert!(rat_le(abs_diff_rat(psia, expected), tol), "101.325 kPa in psia {psia:?} outside TOL-KA-SUB-02");
}

#[test]
fn ka_sub_05_case() {
    let reg = unit_registry();
    let exact_bbl = Rational::new(9_936_705_933, 62_500_000_000).unwrap();
    assert_eq!(constants::barrel_cubic_metres(), exact_bbl);
    let one_bbl = ExactQty::<LiquidVolume>::new(1, 0, 0, 0, bid("BASE-BBL-60F-GSV"), &reg).unwrap();
    let conv = convert_basis(&one_bbl, &bid("BASE-M3-60F-GSV"), 12, &rid_exact(), &reg).unwrap();
    assert_eq!(conv.quantity.mantissa(), 158_987_294_928);
    assert_eq!(conv.quantity.scale(), 12);
    assert!(conv.receipt.rounding.is_exact());
}

#[test]
fn ka_sub_03_case() {
    let reg = unit_registry();
    let one_dth = ExactQty::<EnergyKind>::new(1, 0, 0, 0, bid("BTU-IT"), &reg).unwrap();
    let gj = convert_basis(&one_dth, &bid("SI"), 11, &rid_exact(), &reg).unwrap();
    assert_eq!(gj.quantity.mantissa(), 105_505_585_262);
    assert_eq!(gj.quantity.scale(), 11);
    assert!(gj.receipt.rounding.is_exact());
    let btu59 = ExactQty::<EnergyKind>::new(1, 0, 0, 0, bid("BTU-59F"), &reg).unwrap();
    let err = btu59.checked_add(&one_dth).unwrap_err();
    assert_eq!(err.code(), Some("FPLINE-REF-180"));
    assert_eq!(err.exit_code(), 3);
}

#[test]
fn ka_sub_04_case() {
    const ZONE: &str = "America/Chicago";
    const TZ: &[u8] = include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif");
    const CIVIL: &str = include_str!("../../fpline-time/fixtures/civil_1900_2200.csv");
    assert_eq!(
        hash(CIVIL.as_bytes()),
        Digest::parse_hex("a7fa3ce83d75b59002a876e3bdc7b9df68b3e0103b69ce3321ab9f032d984590").unwrap()
    );
    let zones = ZoneDatabase::from_tzif(
        "2026c",
        ZONE,
        TZ,
        Digest::parse_hex("c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05").unwrap(),
    )
    .unwrap();
    let ev = CalendarEvidence::synthetic("spec:BD-021", hash(b"spec:BD-021")).unwrap();
    let cal = GasDayCalendar::new(
        CalendarId::parse("CAL-NAESB-BD021").unwrap(),
        ZONE,
        LocalTime::new(9, 0, 0).unwrap(),
        zones.snapshot(),
        ev,
    )
    .unwrap();

    // 2027-03-13 spring-forward = 23h (15:00Z -> 14:00Z); 2027-11-06 fall-back = 25h (14:00Z -> 15:00Z).
    let d_spring: CivilDate = "2027-03-13".parse().unwrap();
    let g_spring = cal.day(d_spring, &zones).unwrap();
    assert_eq!(g_spring.hours().unwrap(), 23);
    assert_eq!(g_spring.span().start(), Instant::from_utc(d_spring, 15, 0, 0).unwrap());
    assert_eq!(g_spring.span().end(), Instant::from_utc("2027-03-14".parse().unwrap(), 14, 0, 0).unwrap());

    let d_fall: CivilDate = "2027-11-06".parse().unwrap();
    let g_fall = cal.day(d_fall, &zones).unwrap();
    assert_eq!(g_fall.hours().unwrap(), 25);
    assert_eq!(g_fall.span().start(), Instant::from_utc(d_fall, 14, 0, 0).unwrap());
    assert_eq!(g_fall.span().end(), Instant::from_utc("2027-11-07".parse().unwrap(), 15, 0, 0).unwrap());

    // All 109,938 rows of pinned civil_1900_2200.csv match exactly.
    let mut rows = 0usize;
    for line in CIVIL.lines().skip(1) {
        let cols: Vec<_> = line.split(',').collect();
        assert_eq!(cols.len(), 6);
        let d: CivilDate = cols[0].parse().unwrap();
        let unix_d: i64 = cols[1].parse().unwrap();
        let iso_y: i32 = cols[2].parse().unwrap();
        let iso_w: u8 = cols[3].parse().unwrap();
        let wd: u8 = cols[4].parse().unwrap();
        let off: i32 = cols[5].parse().unwrap();
        assert_eq!(d.unix_days(), unix_d);
        assert_eq!(d.iso_week().year(), iso_y);
        assert_eq!(d.iso_week().week(), iso_w);
        assert_eq!(d.weekday().iso_number(), wd);
        let exp_start = Instant::from_unix_seconds(unix_d * 86_400 + 9 * 3_600 - i64::from(off));
        assert_eq!(cal.day(d, &zones).unwrap().span().start(), exp_start);
        rows += 1;
    }
    assert_eq!(rows, 109_938);
}

#[test]
fn ka_sub_08_case() {
    // Money FMT-QTY-1 & FA mapping roundtrip (CAD 1,000,000.01 & USD -12.34).
    assert_eq!(FA_COMPARISON_REVISION, "e60659d632b92307f7bec163d1999747f9ada9c2");
    for (ccy, minor, fa_unit) in [(Ccy::Cad, 100_000_001_i128, FA_CAD_UNIT), (Ccy::Usd, -1_234_i128, FA_USD_UNIT)] {
        let m = Money::new(ccy, minor);
        let wire = m.encode().expect("FMT-QTY-1 encode");
        assert_eq!(Money::decode(&wire).expect("FMT-QTY-1 decode"), m);
        let fa = m.to_fa_amount();
        assert_eq!(fa.unit, fa_unit);
        assert_eq!(fa.mantissa, minor);
        let fa_bytes = fa.encode();
        assert_eq!(Money::from_fa_amount(FaAmount::decode(&fa_bytes).unwrap()).unwrap(), m);
    }

    let (cases, invariant) = quantity::matrix(&repo_root(), &unit_registry());
    assert!(quantity::currency_types());
    assert!(invariant, "KA-SUB-08 depends on case order");
    assert_eq!(cases.len(), 22);
    for (outcome, _) in cases {
        assert_eq!(outcome.observed, outcome.expected, "{}", outcome.name);
    }

    // PR2 canonical FMT-QTY-1 neutral-byte -> ExactQty -> neutral-byte goldens (sign, kind, basis, differing scales).
    let reg = unit_registry();
    let v1 = repo_root().join("fixtures/golden/formats/fmt-qty-1/v1");
    let dth = std::fs::read(v1.join("dth.bin")).unwrap();
    assert_eq!(ExactQty::<EnergyKind>::decode(&dth, &reg).unwrap().encode().unwrap(), dth);
    let mcf = std::fs::read(v1.join("mcf.bin")).unwrap();
    let mcf_q = ExactQty::<GasVolume>::decode(&mcf, &reg).unwrap();
    assert_eq!((mcf_q.scale(), mcf_q.source_scale(), mcf_q.reporting_scale()), (3, 6, 3));
    assert_eq!(mcf_q.encode().unwrap(), mcf);
    let bbl = std::fs::read(v1.join("bbl.bin")).unwrap();
    let bbl_q = ExactQty::<LiquidVolume>::decode(&bbl, &reg).unwrap();
    assert_eq!((bbl_q.scale(), bbl_q.source_scale(), bbl_q.reporting_scale()), (2, 4, 2));
    assert_eq!(bbl_q.encode().unwrap(), bbl);
    for name in ["min.bin", "max.bin", "negative.bin", "precision2.bin", "precision3.bin"] {
        let raw = std::fs::read(v1.join(name)).unwrap();
        assert_eq!(ExactQty::<EnergyKind>::decode(&raw, &reg).unwrap().encode().unwrap(), raw);
    }
    for (name, exp_ccy) in [("usd.bin", Ccy::Usd), ("cad.bin", Ccy::Cad)] {
        let raw = std::fs::read(v1.join(name)).unwrap();
        let decoded = Money::decode(&raw).unwrap();
        assert_eq!(decoded.ccy(), exp_ccy);
        assert_eq!(decoded.encode().unwrap(), raw);
    }

    // PR2 planted structurally valid wire records with kind, basis, currency, or scale errors -> typed rejection.
    assert_eq!(ExactQty::<GasVolume>::decode(&dth, &reg).unwrap_err().code(), Some("FPLINE-REF-180"));
    let mut parts = fpline_formats::qty::decode(&dth).unwrap();
    parts.basis = "BASE-UNKNOWN".into();
    assert_eq!(ExactQty::<EnergyKind>::from_parts(parts.clone(), &reg).unwrap_err().code(), Some("FPLINE-REF-184"));
    parts.basis = "BASE-US-1473-60F-DRY".into();
    assert_eq!(ExactQty::<EnergyKind>::from_parts(parts.clone(), &reg).unwrap_err().code(), Some("FPLINE-REF-180"));
    parts.basis = "BTU-IT".into();
    parts.currency = Some("USD".into());
    assert_eq!(ExactQty::<EnergyKind>::from_parts(parts.clone(), &reg).unwrap_err().code(), Some("FPLINE-REF-180"));
    parts.currency = None;
    parts.scale = 39;
    assert!(ExactQty::<EnergyKind>::from_parts(parts, &reg).is_err());
    let frac = std::fs::read(v1.join("fraction.bin")).unwrap();
    assert_eq!(ExactQty::<FractionKind>::decode(&frac, &reg).unwrap_err().code(), Some("FPLINE-REF-184"));
    assert!(Money::decode(&dth).is_err());
}

#[test]
fn ka_sub_12_case() {
    let dir = repo_root().join("fixtures/golden/det/ka-sub-12");
    let manifest = std::fs::read_to_string(dir.join("manifest.toml")).unwrap();
    let get_val = |k: &str| {
        manifest
            .lines()
            .find_map(|ln| ln.trim().strip_prefix(&format!("{k} = \"")).and_then(|s| s.strip_suffix('"')))
            .unwrap_or_else(|| panic!("missing `{k}` in ka-sub-12 manifest"))
            .to_owned()
    };
    let inputs = std::fs::read(dir.join("inputs.bin")).unwrap();
    assert_eq!(format!("blake3:{}", hash(&inputs).to_hex()), get_val("inputs_blake3"));
    assert_eq!(sha256_hex(&inputs), get_val("inputs_sha256"));
    assert_eq!(&inputs[0..8], b"FPLNKA12");
    let count = u32::from_le_bytes(inputs[12..16].try_into().unwrap()) as usize;
    assert_eq!(count, 10_000);
    let mut out = Vec::with_capacity(count * 9);
    for idx in 0..count {
        let off = 16 + idx * 24;
        let op = inputs[off];
        let a = f64::from_bits(u64::from_le_bytes(inputs[off + 8..off + 16].try_into().unwrap()));
        let b = f64::from_bits(u64::from_le_bytes(inputs[off + 16..off + 24].try_into().unwrap()));
        let y = eval_det_op(op, a, b).unwrap();
        assert!(CanonicalF64::new(y).is_ok());
        out.push(0u8);
        out.extend_from_slice(&y.to_bits().to_le_bytes());
    }
    assert_eq!(format!("blake3:{}", hash(&out).to_hex()), get_val("expected_output_blake3"));
    assert_eq!(sha256_hex(&out), get_val("expected_output_sha256"));
}

#[test]
fn blake3_vectors_case() {
    const VEC: &str = include_str!("../../fpline-core/fixtures/blake3/test_vectors.json");
    const KEY: &[u8; 32] = b"whats the Elvish word for friend";
    const CTX: &str = "BLAKE3 2019-12-27 16:29:52 test vectors context";
    fn field<'a>(blk: &'a str, name: &str) -> &'a str {
        blk.split_once(&format!("\"{name}\": \"")).unwrap().1.split('"').next().unwrap()
    }
    let mut count = 0usize;
    for blk in VEC.split("\"input_len\": ").skip(1) {
        let len: usize = blk.split(',').next().unwrap().parse().unwrap();
        let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        let exp_h = Digest::parse_hex(&field(blk, "hash")[..64]).unwrap();
        let exp_k = Digest::parse_hex(&field(blk, "keyed_hash")[..64]).unwrap();
        let exp_d = Digest::parse_hex(&field(blk, "derive_key")[..64]).unwrap();
        assert_eq!(hash(&data), exp_h);
        assert_eq!(keyed_hash(KEY, &data), exp_k);
        assert_eq!(Digest::from_bytes(derive_key(CTX, &data)), exp_d);
        let mut s = Hasher::new();
        for ch in data.chunks(63) {
            s.update(ch);
        }
        assert_eq!(s.finalize(), exp_h);
        count += 1;
    }
    assert_eq!(count, 35);
}

#[test]
fn check_claims_clean() {
    let root = repo_root();
    let exemptions = std::fs::read_to_string(root.join("registries/claim_cast_exemptions.toml"))
        .expect("claim_cast_exemptions.toml present");
    assert!(!exemptions.is_empty());
    let Some(bin) = evidence::discover_xtask() else {
        eprintln!("BD-021 measurement only. Gate evidence requires the BD-007 checker.");
        return;
    };
    let clean = std::process::Command::new(&bin)
        .args(["check-claims", "--json"]).current_dir(&root).output().unwrap();
    assert!(clean.status.success(), "check-claims failed: {}", String::from_utf8_lossy(&clean.stdout));
    let report = evidence::coverage(&clean.stdout).expect("checked K/E coverage and reviewed exemptions");
    assert!(report.files > 0 && report.scanned > 0 && report.registered >= report.scanned);
    assert!(report.exemptions >= report.casts && report.casts > 0);
    assert_eq!(report.exemption_digest.len(), 71);
    let work = evidence::fresh_scratch("claims");
    for (name, source, control) in evidence::SEEDS {
        let dir = evidence::seed(&work, name, source);
        let negative = std::process::Command::new(&bin)
            .args(["check-claims", "--json", "--crate-dir", &format!("fpline-ratebase={}", dir.display())])
            .current_dir(&root).output().unwrap();
        assert_eq!(negative.status.code(), Some(1));
        assert!(evidence::caught(&negative.stdout, &dir, name, control),
            "wrong finding for {name}: {}", String::from_utf8_lossy(&negative.stdout));
    }
}

#[test]
fn missing_tolerance() {
    let tols = seed_tolerances();
    let reading = (PressureUnit::Psi, Rational::from_integer(15));
    for name in ["", "1e-9", "TOL-KA-SUB-01", "TOL-NONEXISTENT-BD021"] {
        let err = quantity::compare_pressure(reading, reading, &tols, name).unwrap_err();
        assert_eq!((err.code(), err.exit_code()), (Some("FPLINE-REF-187"), 3));
    }
    let err = tols.tolerance("TOL-NONEXISTENT-BD021").unwrap_err();
    assert!(err.to_string().contains("FPLINE-REF-187"), "got: {err}");
}

#[test]
fn unit_mismatch_in_compare() {
    let reading = (PressureUnit::Psi, Rational::new(14_695_948_776, 1_000_000_000).unwrap());
    let oracle = (PressureUnit::Kilopascal, Rational::new(101_325, 1_000).unwrap());
    let err = quantity::compare_pressure(reading, oracle, &seed_tolerances(), "TOL-KA-SUB-02").unwrap_err();
    assert_eq!((err.code(), err.exit_code()), (Some("FPLINE-REF-180"), 3));
    let t60 = TempAbs::fahrenheit(Rational::from_integer(60)).unwrap();
    let reg = UnitRegistry::new(
        vec![
            BasisRow::new(bid("BASE-US-1473-60F-DRY"), Unit::Mcf, BasisDefinition::Gas(GasBase { pressure: PressureAbs::new(Rational::new(1473, 100).unwrap(), PressureUnit::Psi).unwrap(), temperature: t60, water: WaterBasis::Dry, source: src() }), src()).unwrap(),
            BasisRow::new(bid("BASE-REF-14696-60F-DRY"), Unit::Mcf, BasisDefinition::Gas(GasBase { pressure: PressureAbs::new(Rational::new(1837, 125).unwrap(), PressureUnit::Psi).unwrap(), temperature: t60, water: WaterBasis::Dry, source: src() }), src()).unwrap(),
            BasisRow::new(bid("BASE-CA-101325-15C-DRY"), Unit::Mcf, BasisDefinition::Gas(GasBase { pressure: PressureAbs::new(Rational::new(101_325, 1_000).unwrap(), PressureUnit::Kilopascal).unwrap(), temperature: TempAbs::celsius(Rational::from_integer(15)).unwrap(), water: WaterBasis::Dry, source: src() }), src()).unwrap(),
        ],
        vec![RoundingRule::new(rid_half_even(), RoundingMode::HalfEven, src()).unwrap()],
    ).unwrap();
    let a = ExactQty::<GasVolume>::new(1_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
    let b = ExactQty::<GasVolume>::new(1_000, 3, 3, 3, bid("BASE-REF-14696-60F-DRY"), &reg).unwrap();
    let c = ExactQty::<GasVolume>::new(1_000, 3, 3, 3, bid("BASE-CA-101325-15C-DRY"), &reg).unwrap();
    for rhs in [&b, &c] {
        let err = a.checked_sub(rhs).unwrap_err();
        assert_eq!(err.code(), Some("FPLINE-REF-180"));
        assert_eq!(err.exit_code(), 3);
    }
}

// ---------------------------------------------------------------------------
// 2. Negative refusal matrix (103, 180..187), round-trip, order-independence, classes
// ---------------------------------------------------------------------------

#[test]
fn refusal_matrix_103_and_180_to_187_and_properties() {
    let reg = unit_registry();
    let meter = MeterId::parse("MTR-bd021").unwrap();
    let period = Period::new(0, 86_400).unwrap();

    // 103 SupportMismatch: divide 23-hour gas day 2027-03-13 by 24.
    let zones = ZoneDatabase::from_tzif(
        "2026c",
        "America/Chicago",
        include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif"),
        Digest::parse_hex("c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05").unwrap(),
    ).unwrap();
    let cal = GasDayCalendar::new(
        CalendarId::parse("CAL-NAESB-BD021").unwrap(),
        "America/Chicago",
        LocalTime::new(9, 0, 0).unwrap(),
        zones.snapshot(),
        CalendarEvidence::synthetic("spec:BD-021", hash(b"spec:BD-021")).unwrap(),
    ).unwrap();
    let g23 = cal.day("2027-03-13".parse().unwrap(), &zones).unwrap();
    assert_eq!(g23.require_hour_divisor(24), Err(TimeError::SupportMismatch));
    assert_eq!(TimeError::SupportMismatch.refusal_code(), Some(103));

    // 181 HeatingValueOrEosMismatch: missing heating value claim on gas -> energy.
    let gv = ExactQty::<GasVolume>::new(1_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
    assert_eq!(energy_from_volume(&gv, None, &meter, period, 3, &rid_half_even(), &reg).unwrap_err().code(), Some("FPLINE-REF-181"));

    // 182 CurrencyMismatch: price denominator mismatch & dynamic USD + CAD.
    let en = ExactQty::<EnergyKind>::new(1_000, 3, 3, 3, bid("BTU-IT"), &reg).unwrap();
    let price = Price::new(Ccy::Usd, 125, 2, en.kind_and_basis()).unwrap();
    let r182 = price.quote(&gv, &RoundingRule::new(rid_half_even(), RoundingMode::HalfEven, src()).unwrap()).unwrap_err();
    assert_eq!(r182.code(), Some("FPLINE-REF-182"));
    assert_eq!(r182.exit_code(), 3);
    assert_eq!(Money::new(Ccy::Usd, 100).checked_add(Money::new(Ccy::Cad, 100)).unwrap_err().code(), Some("FPLINE-REF-182"));

    // 183 GaugeAbsoluteAmbiguity: gauge pressure without atmospheric claim.
    assert_eq!(gauge_to_absolute(Rational::from_integer(500), PressureUnit::Psi, &meter, period, None).unwrap_err().code(), Some("FPLINE-REF-183"));

    // 184 UndeclaredUnit: unknown basis import.
    assert_eq!(ExactQty::<EnergyKind>::import(1, 3, 3, 3, "invented", "BTU-IT", &reg).unwrap_err().code(), Some("FPLINE-REF-184"));

    // 185: verify canonical refusal registry entry (spatial CRS runtime checks live in fpline-geo, M1+).
    let refusals_raw = include_str!("../../../registries/refusals.toml");
    assert!(refusals_raw.contains("code = 185"), "registries/refusals.toml must pin refusal 185");

    // 186 GasDayBoundaryMismatch: gas day vs calendar day support.
    let liq = ExactQty::<LiquidVolume>::new(50_000, 2, 2, 2, bid("BASE-BBL-60F-GSV"), &reg).unwrap();
    let cid = CalendarId::parse("CAL-NAESB-BD021").unwrap();
    let dg = DailyQty::new(liq.clone(), TimeBasis::GasDay(cid.clone()));
    let dc = DailyQty::new(liq, TimeBasis::CalendarDay(cid));
    assert_eq!(dg.require_support(dc.time_basis()).unwrap_err().code(), Some("FPLINE-REF-186"));

    // Property: round-trip A -> B -> A within 1 unit of declared scale (TOL-BD014-ROUNDTRIP)
    // across GasVolume, Dth<->GJ, Dth<->MMBtu, bbl<->m^3, 0, and negative mantissas.
    let mut state = 0x3814_0000_0000_2026_u64;
    let mut samples = vec![0_i128, -1, 1, -1_000_000, 1_000_000];
    for i in 0..64 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mag = i128::from(state % 10_000_000) + 1;
        samples.push(if i % 3 == 0 { -mag } else { mag });
    }
    for mant in samples {
        let orig = ExactQty::<GasVolume>::new(mant, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
        let fwd = rebase_gas(&orig, &bid("BASE-REF-14696-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &rid_half_even(), &reg).unwrap();
        let back = rebase_gas(&fwd.quantity, &bid("BASE-US-1473-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &rid_half_even(), &reg).unwrap();
        assert!((back.quantity.mantissa() - orig.mantissa()).abs() <= 1, "gas roundtrip exceeded 1 quantum for {mant}");

        let e_orig = ExactQty::<EnergyKind>::new(mant, 3, 3, 3, bid("BTU-IT"), &reg).unwrap();
        for tgt in ["SI", "BTU-59F"] {
            let ef = convert_basis(&e_orig, &bid(tgt), 3, &rid_half_even(), &reg).unwrap();
            let eb = convert_basis(&ef.quantity, &bid("BTU-IT"), 3, &rid_half_even(), &reg).unwrap();
            assert!((eb.quantity.mantissa() - e_orig.mantissa()).abs() <= 1, "energy {tgt} roundtrip exceeded 1 quantum for {mant}");
        }
        let l_orig = ExactQty::<LiquidVolume>::new(mant, 3, 3, 3, bid("BASE-BBL-60F-GSV"), &reg).unwrap();
        let lf = convert_basis(&l_orig, &bid("BASE-M3-60F-GSV"), 4, &rid_half_even(), &reg).unwrap();
        let lb = convert_basis(&lf.quantity, &bid("BASE-BBL-60F-GSV"), 3, &rid_half_even(), &reg).unwrap();
        assert!((lb.quantity.mantissa() - l_orig.mantissa()).abs() <= 1, "liquid roundtrip exceeded 1 quantum for {mant}");
    }

    // Property: order independence across shuffled case evaluation (hash both numerator and denominator!).
    let hash_rat = |r: Rational| -> Digest {
        let mut h = Hasher::new();
        h.update(&r.numerator().to_le_bytes());
        h.update(&r.denominator().to_le_bytes());
        h.finalize()
    };
    let eval_case = |k: &str| -> Digest {
        match k {
            "ka01" => {
                let q = ExactQty::<GasVolume>::new(1_000_000, 3, 3, 3, bid("BASE-US-1473-60F-DRY"), &reg).unwrap();
                let c = rebase_gas(&q, &bid("BASE-REF-14696-60F-DRY"), MeasurementContext { meter: &meter, period }, &Compressibility::Ideal, 3, &rid_half_even(), &reg).unwrap();
                hash(&c.quantity.mantissa().to_le_bytes())
            }
            "ka02" => hash_rat(constants::atmosphere_pascals().checked_div(constants::psi_pascals()).unwrap()),
            "ka03" => hash_rat(constants::dth_it_gigajoules()),
            "ka05" => hash_rat(constants::barrel_cubic_metres()),
            "ka08" => hash(&Money::new(Ccy::Cad, 100_000_001).encode().unwrap()),
            _ => unreachable!(),
        }
    };
    let forward: BTreeMap<_, _> = ["ka01", "ka02", "ka03", "ka05", "ka08"].iter().map(|&k| (k, eval_case(k))).collect();
    let shuffled: BTreeMap<_, _> = ["ka08", "ka03", "ka01", "ka05", "ka02"].iter().map(|&k| (k, eval_case(k))).collect();
    assert_eq!(forward, shuffled);

    // Determinism classification completeness: every output type used here is Exact (never ThreadVariant!).
    assert_eq!(ExactQty::<GasVolume>::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(ExactQty::<EnergyKind>::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(ExactQty::<LiquidVolume>::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(Money::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(FaAmount::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(ClaimId::OUTPUT_CLASS, OutputClass::Exact);
    assert_ne!(ExactQty::<GasVolume>::OUTPUT_CLASS, OutputClass::ThreadVariant);
}
