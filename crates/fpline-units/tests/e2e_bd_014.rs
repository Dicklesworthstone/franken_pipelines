#![forbid(unsafe_code)]

use fpline_registry::{Registry as Catalog, ToleranceKind};
use fpline_time::{CalendarEvidence, CivilDate, GasDayCalendar, Instant, LocalTime, ZoneDatabase};
use fpline_units::*;
use std::{fmt::Display, fs, io::Write, path::Path, process::Command};
mod support;
use support::*;

const ZONE_BYTES: &[u8] =
    include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif");
const KA_TOLERANCES: &str = include_str!("../../../fixtures/golden/registry/tolerances/input.toml");
const ROUND_TRIP_TOLERANCES: &str = include_str!("../../../fixtures/golden/units/tolerances.toml");

fn emit(key: &str, value: impl Display) {
    println!("BD014\t{key}\t{value}");
}

fn ratio(key: &str, value: Rational) {
    emit(
        key,
        format_args!("{}/{}", value.numerator(), value.denominator()),
    );
}

fn factor_fields(index: usize, f: &Factor) {
    let prefix = format!("factor.{index}");
    emit(&format!("{prefix}.name"), f.name);
    ratio(&format!("{prefix}.ratio"), f.value);
    emit(&format!("{prefix}.source"), f.source.reference());
    emit(&format!("{prefix}.digest"), f.source.digest());
}

fn conversion<K: Kind>(result: &Conversion<K>) {
    let qty = &result.quantity;
    let receipt = &result.receipt;
    emit("amount", qty.mantissa());
    emit("scale", qty.scale());
    emit("kind", K::ID.name());
    emit("basis", qty.basis().as_str());
    emit("rounding_rule", receipt.rounding_rule.as_str());
    emit("rounding_source", receipt.rounding_source.reference());
    emit("rounding_digest", receipt.rounding_source.digest());
    emit(
        "rounding_remainder",
        format_args!("{:?}", receipt.rounding.remainder),
    );
    emit(
        "rounding_denominator",
        format_args!("{:?}", receipt.rounding.denominator),
    );
    emit("cap", format_args!("{:?}", receipt.cap));
    emit("factor_count", receipt.factors.len());
    for (index, factor) in receipt.factors.iter().enumerate() {
        factor_fields(index, factor);
    }
}

fn registered_comparison(
    input: &str,
    key: &str,
    qoi: &str,
    actual: Rational,
    expected: Rational,
) -> Result<(), UnitError> {
    let catalog = Catalog::load("tolerances", input).expect("valid pinned tolerance registry");
    let row = match catalog.tolerance(key) {
        Ok(row) => row,
        Err(error) => {
            assert_eq!((error.refusal_code(), error.exit_code()), (187, 3));
            return Err(Refusal::ToleranceUnregistered.into());
        }
    };
    assert_eq!((row.qoi.as_str(), row.kind), (qoi, ToleranceKind::Absolute));
    let delta = actual.checked_sub(expected)?;
    let magnitude = if delta.numerator() < 0 {
        Rational::ZERO.checked_sub(delta)?
    } else {
        delta
    };
    let bound = Rational::new(row.value.numerator(), row.value.denominator())?;
    assert!(
        bound.checked_sub(magnitude)?.numerator() >= 0,
        "{key} failed: {actual:?} vs {expected:?}"
    );
    emit("tolerance_id", &row.id);
    ratio("tolerance", bound);
    Ok(())
}

fn ka_sub_01() -> Result<(), UnitError> {
    let registry = registry();
    let q = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let result = rebase_gas(
        &q,
        &id("BASE-REF-14696-60F-DRY"),
        MeasurementContext {
            meter: &meter(),
            period: period(),
        },
        &Compressibility::Ideal,
        3,
        &rule(),
        &registry,
    )?;
    let applied = result
        .receipt
        .factors
        .iter()
        .try_fold(Rational::ONE, |value, f| value.checked_mul(f.value))?;
    registered_comparison(
        KA_TOLERANCES,
        "TOL-KA-SUB-01",
        "ideal-gas-rebase",
        applied,
        Rational::new(10_023_135_547, 10_000_000_000)?,
    )?;
    ratio("applied_factor", applied);
    conversion(&result);
    Ok(())
}

fn ka_sub_02() -> Result<(), UnitError> {
    let registry = registry();
    let rounding = registry.rounding(&rule())?;
    let pressure = PressureAbs::new(Rational::from_integer(101_325), PressureUnit::Pascal)?;
    let psi = pressure.in_unit(PressureUnit::Psi)?;
    registered_comparison(
        KA_TOLERANCES,
        "TOL-KA-SUB-02",
        "atmosphere-psia",
        psi,
        Rational::new(14_695_948_776, 1_000_000_000)?,
    )?;
    let result = psi.round_scaled(9, rounding.mode())?;
    emit("amount", result.value);
    emit("scale", 9);
    emit("kind", "pressure_absolute");
    emit("basis", "psia");
    emit("rounding_rule", rounding.id().as_str());
    emit("rounding_source", rounding.source().reference());
    emit("rounding_digest", rounding.source().digest());
    emit("rounding_remainder", result.remainder);
    emit("rounding_denominator", result.denominator);
    emit("factor_count", 1);
    factor_fields(
        0,
        &Factor {
            name: "pascal to psi",
            value: Rational::ONE.checked_div(PressureUnit::Psi.pascals_per_unit())?,
            source: Source::new(
                "§38.2 pound, gravity and inch definitions",
                hash(include_bytes!(
                    "../../../fixtures/golden/units/constants.toml"
                )),
            )?,
        },
    );
    ratio("exact_psia", psi);
    Ok(())
}

fn round_trip(tolerance: &str) -> Result<(), UnitError> {
    let sample = round_trip_sample(&reversible_registry())?;
    let maximum = i128::try_from(sample.max_error).map_err(|_| UnitError::Overflow)?;
    emit("pairs", sample.pairs);
    emit("cases", sample.cases);
    emit("seed", ROUND_TRIP_SEED);
    emit("max_error", maximum);
    registered_comparison(
        ROUND_TRIP_TOLERANCES,
        tolerance,
        "roundtrip-mantissa-error",
        Rational::from_integer(maximum),
        Rational::ZERO,
    )
}

fn daily_guards(boundary: bool) -> Result<(), UnitError> {
    let zone = "America/Chicago";
    let zones = ZoneDatabase::from_tzif(
        "2026c",
        zone,
        ZONE_BYTES,
        Digest::parse_hex("c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05")
            .unwrap(),
    )
    .unwrap();
    let calendar = GasDayCalendar::new(
        CalendarId::parse("CAL-BD014-CCT").unwrap(),
        zone,
        LocalTime::new(9, 0, 0).unwrap(),
        zones.snapshot(),
        CalendarEvidence::synthetic("BD-014 winter boundary fixture", hash(b"BD-014 CCT")).unwrap(),
    )
    .unwrap();
    let date: CivilDate = "2027-02-01".parse().unwrap();
    let start = Instant::from_utc(date, 0, 0, 0).unwrap().unix_seconds();
    let midnight = Period::new(start, start + 86_400)?;
    let span = calendar.day(date, &zones).unwrap().span();
    let gas_cut = Period::new(span.start().unix_seconds(), span.end().unix_seconds())?;
    assert_eq!(gas_cut.start() - midnight.start(), 54_000);
    assert_eq!(gas_cut.end() - midnight.end(), 54_000);
    let time_basis = TimeBasis::GasDay(calendar.id().clone());
    let quantity =
        ExactQty::<GasVolume>::new(-1001, 3, 6, 4, id("BASE-US-1473-60F-DRY"), &registry())?;
    let original = DailyQty::new(quantity, time_basis.clone());
    let bytes = original.encode()?;
    let rebuilt = DailyQty::<GasVolume>::decode(&bytes, &registry())?;
    assert_eq!(rebuilt, original);
    assert_eq!(rebuilt.encode()?, bytes);
    rebuilt.require_boundary(&time_basis, gas_cut, gas_cut)?;
    rebuilt.compare_support(&original, gas_cut, gas_cut)?;
    emit("cut_offset_seconds", gas_cut.start() - midnight.start());
    emit("calendar", calendar.id().as_str());
    emit("daily_wire_digest", hash(&bytes));
    if boundary {
        rebuilt.require_boundary(&time_basis, midnight, gas_cut)
    } else {
        rebuilt.compare_support(&original, gas_cut, midnight)
    }
}

fn heating_guard(wrong_meter: bool) -> Result<(), UnitError> {
    let volume = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let registry = registry();
    let heating = hv();
    let run = |claim: Option<&HeatingValueClaim>| {
        energy_from_volume(&volume, claim, &meter(), period(), 3, &rule(), &registry)
    };
    run(Some(&heating))?;
    if wrong_meter {
        let changed = HeatingValueClaim {
            meter: MeterId::parse("MTR-other").unwrap(),
            ..heating
        };
        run(Some(&changed)).map(|_| ())
    } else {
        run(None).map(|_| ())
    }
}

fn pr_eos_guard() -> Result<(), UnitError> {
    let volume = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let to = id("BASE-REF-14696-60F-DRY");
    let matching = EosClaim {
        id: ClaimId::parse("clm_bd014-eos").unwrap(),
        from: volume.basis().clone(),
        to: to.clone(),
        meter: meter(),
        period: period(),
        model: EosModel::Gerg2008,
        z_from: Rational::new(999, 1000)?,
        z_to: Rational::new(998, 1000)?,
        source: source(),
    };
    let registry = registry();
    let m = meter();
    let run = |claim| {
        rebase_gas(
            &volume,
            &to,
            MeasurementContext {
                meter: &m,
                period: period(),
            },
            &Compressibility::Claim(Box::new(claim)),
            3,
            &rule(),
            &registry,
        )
    };
    let control = run(matching.clone())?;
    assert_eq!(control.quantity.mantissa(), 1_001_310);
    run(EosClaim {
        model: EosModel::PengRobinson,
        ..matching
    })
    .map(|_| ())
}

fn gb_sub_1() -> Result<(), UnitError> {
    let receipts = qty::<GasVolume>(2_000_000_000, 3, "BASE-US-1473-60F-DRY");
    let deliveries = qty::<GasVolume>(2_000_000_000, 3, "BASE-REF-14696-60F-DRY");
    let claim = hv();
    let energy = energy_from_volume(
        &receipts,
        Some(&claim),
        &meter(),
        period(),
        3,
        &rule(),
        &registry(),
    )?;
    conversion(&energy);
    emit("hv_claim", claim.id.as_str());
    emit("support_seconds", claim.period.end() - claim.period.start());
    emit("receipt_mcf_mantissa", receipts.mantissa());
    emit("receipt_gas_basis", receipts.basis().as_str());
    emit("delivery_gas_basis", deliveries.basis().as_str());
    let btu_per_scf = energy.receipt.factors[0]
        .value
        .checked_mul(Rational::from_integer(1000))?;
    ratio("hv_btu_per_scf", btu_per_scf);
    receipts.checked_sub(&deliveries).map(|_| ())
}

fn probe(case: &str) -> Result<(), UnitError> {
    let registry = registry();
    match case {
        "constants" => {
            for row in constants::all() {
                emit(
                    row.id,
                    format_args!(
                        "{}/{}\t{}",
                        row.value.numerator(),
                        row.value.denominator(),
                        row.source
                    ),
                );
            }
            Ok(())
        }
        "ka_sub_01" => ka_sub_01(),
        "ka_sub_02" => ka_sub_02(),
        "ka_sub_03" => {
            let q = qty::<EnergyKind>(1000, 3, "BTU-IT");
            conversion(&convert_basis(&q, &id("SI"), 11, &exact_rule(), &registry)?);
            Ok(())
        }
        "ka_sub_05" => {
            let q = qty::<LiquidVolume>(100, 2, "BASE-BBL-60F-GSV");
            conversion(&convert_basis(
                &q,
                &id("BASE-M3-60F-GSV"),
                12,
                &exact_rule(),
                &registry,
            )?);
            Ok(())
        }
        "btu_mix" => qty::<EnergyKind>(1000, 3, "BTU-59F")
            .checked_add(&qty::<EnergyKind>(1000, 3, "BTU-IT"))
            .map(|_| ()),
        "missing_hv" => heating_guard(false),
        "wrong_meter" => heating_guard(true),
        "peng_robinson" => pr_eos_guard(),
        "gauge" => gauge_to_absolute(
            Rational::from_integer(500),
            PressureUnit::Psi,
            &meter(),
            period(),
            None,
        )
        .map(|_| ()),
        "undeclared" => {
            ExactQty::<EnergyKind>::import(1000, 3, 3, 3, "Dth", "BASE-UNKNOWN", &registry)
                .map(|_| ())
        }
        "gas_day_boundary" => daily_guards(true),
        "support_mismatch" => daily_guards(false),
        "missing_tolerance" => round_trip("TOL-BD014-MISSING"),
        "round_trip" => round_trip("TOL-BD014-ROUNDTRIP"),
        "gb_sub_1" => gb_sub_1(),
        _ => panic!("unknown BD-014 probe {case}"),
    }
}

#[test]
#[ignore = "isolated by the end-to-end wrapper"]
fn bd014_library_probe() {
    let case = std::env::var("FPLINE_E2E_UNITS_CASE").unwrap();
    if let Err(error) = probe(&case) {
        let UnitError::Refused(reason) = &error else {
            panic!("unexpected probe error: {error}")
        };
        emit("refusal_code", reason.code());
        emit("refusal_title", format_args!("{reason:?}"));
        emit("fix", error.fix());
        std::io::stdout().flush().expect("flush the typed refusal");
        std::process::exit(i32::from(error.exit_code()));
    }
}

#[test]
fn e2e_bd_014_units_conversions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let log = std::env::temp_dir().join(format!("fpline-e2e-bd-014-{}.ndjson", std::process::id()));
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd-014-units-conversions.sh"))
        .current_dir(&root)
        .env("FPLINE_UNITS_TEST_BIN", std::env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .expect("run the BD-014 library end-to-end script");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-014 failed\n{stdout}\n{stderr}\nlog: {}",
        log.display()
    );
    let bytes = fs::read(&log).expect("read the validated FMT-TESTLOG-1 log");
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(stdout.contains(&format!("\"log_digest\":\"blake3:{}\"", hash(&bytes))));
    assert!(stdout.contains("\"trace_digest\":\"blake3:"));
    assert!(stdout.contains("\"steps_pass\":17"));
    assert_eq!(text.lines().count(), 19);
    println!("{stdout}");
}
