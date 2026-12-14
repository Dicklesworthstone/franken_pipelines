#![forbid(unsafe_code)]

use fpline_core::hash::hash;
use fpline_formats::json::{self, Value};
use fpline_money::{
    Ccy, FxClaim, FxClaimSpec, FxPair, FxRateType, FxSource, LargestRemainderRule, Money,
    MoneyError, Price, Share, convert_fx, fa::FaAmount, split,
};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, ClaimId, EnergyKind, ExactQty, GasBase, GasVolume,
    PressureAbs, PressureUnit, Rational, Registry, RoundingMode, RoundingRule, RuleId, Source,
    TempAbs, Unit, WaterBasis, constants,
};
use std::{
    ffi::OsString,
    fmt::Display,
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

fn emit(key: &str, value: impl Display) {
    println!("BD015\t{key}\t{value}");
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn source() -> Source {
    Source::new(
        "synthetic BD-015 arithmetic test input",
        hash(b"BD-015 arithmetic fixture"),
    )
    .unwrap()
}

fn rule(mode: RoundingMode) -> RoundingRule {
    let name = if mode == RoundingMode::HalfUp {
        "ROUND-BD015-HALF-UP"
    } else {
        "ROUND-BD015-HALF-EVEN"
    };
    RoundingRule::new(RuleId::parse(name).unwrap(), mode, source()).unwrap()
}

fn registry() -> Registry {
    let gas = GasBase {
        pressure: PressureAbs::new(Rational::new(1473, 100).unwrap(), PressureUnit::Psi).unwrap(),
        temperature: TempAbs::fahrenheit(Rational::from_integer(60)).unwrap(),
        water: WaterBasis::Dry,
        source: source(),
    };
    Registry::new(
        [
            BasisRow::new(
                BasisId::parse("BTU-IT").unwrap(),
                Unit::Dth,
                BasisDefinition::Energy {
                    btu: BtuDef::It,
                    joules_per_btu: constants::btu_it_joules(),
                },
                source(),
            )
            .unwrap(),
            BasisRow::new(
                BasisId::parse("BASE-US-1473-60F-DRY").unwrap(),
                Unit::Mcf,
                BasisDefinition::Gas(gas),
                source(),
            )
            .unwrap(),
        ],
        [],
    )
    .unwrap()
}

fn energy(mantissa: i128) -> ExactQty<EnergyKind> {
    ExactQty::new(
        mantissa,
        3,
        3,
        3,
        BasisId::parse("BTU-IT").unwrap(),
        &registry(),
    )
    .unwrap()
}

fn wire(case: &str) -> Result<(), MoneyError> {
    let original = match case {
        "wire_usd_zero" => Money::with_precision(
            Ccy::Usd,
            0,
            fpline_money::MoneyPrecision {
                scale: 0,
                source_scale: 4,
                reporting_scale: 3,
            },
        )?,
        "wire_usd_negative" => Money::with_precision(
            Ccy::Usd,
            -1_234,
            fpline_money::MoneyPrecision {
                scale: 4,
                source_scale: 4,
                reporting_scale: 2,
            },
        )?,
        "wire_cad" => Money::new(Ccy::Cad, 100_000_001),
        "wire_golden_usd" => Money::decode(include_bytes!(
            "../../../fixtures/golden/formats/fmt-qty-1/v1/usd.bin"
        ))?,
        "wire_golden_cad" => Money::decode(include_bytes!(
            "../../../fixtures/golden/formats/fmt-qty-1/v1/cad.bin"
        ))?,
        _ => unreachable!("fixed wire probe roster"),
    };
    let bytes = original.encode()?;
    let wire = Money::decode(&bytes)?;
    let mut mapping = wire.to_fa_mapping();
    let fa_bytes = mapping.amount.encode();
    mapping.amount = FaAmount::decode(&fa_bytes)?;
    let mapped = Money::from_fa_mapping(mapping.clone())?;
    assert_eq!(original.to_parts(), mapped.to_parts());
    use fpline_money::fa::FaSnapshot;
    for (name, snapshot) in [
        ("historical_revision", FaSnapshot::Historical),
        ("resource_revision", FaSnapshot::ResourceUnits),
    ] {
        let mut other = wire.to_fa_mapping_at(snapshot);
        assert_eq!(other.amount.encode(), fa_bytes);
        other.amount = FaAmount::decode(&fa_bytes)?;
        emit(name, &other.table_revision);
        assert_eq!(Money::from_fa_mapping_at(other, snapshot)?.encode()?, bytes);
    }
    let parts = mapped.to_parts();
    emit("currency", mapped.ccy());
    emit("minor", mapped.minor());
    emit("wire_mantissa", parts.mantissa);
    emit("wire_scale", parts.scale);
    emit("source_scale", parts.source_scale);
    emit("reporting_scale", parts.reporting_scale);
    emit("fmt_qty_hex", hex(&mapped.encode()?));
    emit("fa_amount_hex", hex(&fa_bytes));
    emit("fa_revision", &mapping.table_revision);
    emit("fa_unit_version", mapping.unit_version);
    Ok(())
}

fn quote(
    rate: i128,
    price_scale: u8,
    quantity: i128,
    mode: RoundingMode,
) -> Result<(), MoneyError> {
    let qty = energy(quantity);
    let line =
        Price::new(Ccy::Usd, rate, price_scale, qty.kind_and_basis())?.quote(&qty, &rule(mode))?;
    emit("currency", line.amount.ccy());
    emit("minor", line.amount.minor());
    emit("price_mantissa", line.price.mantissa());
    emit("price_scale", line.price.scale());
    emit("quantity_mantissa", line.quantity.mantissa);
    emit("quantity_scale", line.quantity.scale);
    emit("rounding_rule", line.rounding.rule.id().as_str());
    emit("rounding_law", line.rounding.fa_law.id());
    emit(
        "rounding_remainder",
        format_args!("{:?}", line.rounding.remainder),
    );
    emit(
        "rounding_denominator",
        format_args!("{:?}", line.rounding.denominator),
    );
    Ok(())
}

fn split_cases() -> Result<(), MoneyError> {
    let rule = LargestRemainderRule::new(
        RuleId::parse("ROUND-BD015-LARGEST-REMAINDER").unwrap(),
        source(),
    )?;
    let shares = [
        Share::new("shipper-c", 1)?,
        Share::new("shipper-a", 1)?,
        Share::new("shipper-b", 1)?,
    ];
    for (key, minor) in [("debit", 10_000), ("credit", -10_000)] {
        let receipt = split(Money::new(Ccy::Usd, minor), &shares, &rule)?;
        let mut total = Money::new(Ccy::Usd, 0);
        for allocated in receipt.allocations {
            total = total.checked_add(allocated.amount)?;
            emit(
                &format!("{key}.{}", allocated.recipient),
                allocated.amount.minor(),
            );
        }
        emit(&format!("{key}.total"), total.minor());
        emit(&format!("{key}.currency"), total.ccy());
    }
    Ok(())
}

fn fx(case: &str) -> Result<(), MoneyError> {
    let claim = FxClaim::new(FxClaimSpec {
        id: ClaimId::parse("clm_bd015-fixture-fx").unwrap(),
        pair: FxPair {
            from: Ccy::Cad,
            to: Ccy::Usd,
        },
        rate: Rational::new(73, 100)?,
        rate_type: FxRateType::DailyAverage,
        source: FxSource::BankOfCanada(source()),
        valid_date: "2026-11-30".parse()?,
        vintage: "illustrative-v1".into(),
    })?;
    let (amount, target) = if case == "fx_wrong_orientation" {
        (Money::new(Ccy::Usd, 100_000), Ccy::Cad)
    } else {
        (Money::new(Ccy::Cad, 100_000), Ccy::Usd)
    };
    let date = if case == "fx_wrong_date" {
        "2026-11-29".parse()?
    } else {
        claim.valid_date()
    };
    let supplied = (case != "fx_missing_claim").then_some(&claim);
    let result = convert_fx(
        amount,
        target,
        date,
        supplied,
        &rule(RoundingMode::HalfEven),
    )?;
    emit("currency", result.amount.ccy());
    emit("minor", result.amount.minor());
    emit("claim", result.claim.id().as_str());
    emit("date", result.applicable_date);
    emit(
        "rate",
        format_args!(
            "{}/{}",
            result.claim.rate().numerator(),
            result.claim.rate().denominator()
        ),
    );
    emit("rounding_law", result.rounding.fa_law.id());
    Ok(())
}

fn cargo_profile_dir(exe: &Path) -> &Path {
    let parent = exe.parent().unwrap();
    if parent.file_name().is_some_and(|name| name == "deps") {
        return parent.parent().unwrap();
    }
    // RCH may enable Cargo's separate build directory for test executables.
    let unit = parent.parent().unwrap();
    let package = unit.parent().unwrap();
    let build = package.parent().unwrap();
    assert_eq!(parent.file_name().unwrap(), "out");
    assert_eq!(package.file_name().unwrap(), "fpline-money");
    assert_eq!(build.file_name().unwrap(), "build");
    build.parent().unwrap()
}

fn rustc() -> Command {
    Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
}

fn lane() {
    let exe = std::env::current_exe().unwrap();
    let profile = cargo_profile_dir(&exe)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    let target = if cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )) {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else {
        "unregistered"
    };
    // This is the worker compiler used by the compile-fail probe.
    let compiler = rustc().arg("-vV").output().expect("query active compiler");
    assert!(compiler.status.success());
    let info = String::from_utf8(compiler.stdout).unwrap();
    for (prefix, key) in [
        ("commit-hash: ", "compiler_commit"),
        ("release: ", "compiler_release"),
        ("host: ", "compiler_host"),
    ] {
        emit(
            key,
            info.lines()
                .find_map(|line| line.strip_prefix(prefix))
                .unwrap(),
        );
    }
    emit("target", target);
    emit("profile", profile);
    emit("debug_assertions", cfg!(debug_assertions));
    emit(
        "build_source",
        option_env!("RCH_BUILD_SOURCE")
            .or(option_env!("GITHUB_SHA"))
            .unwrap_or(""),
    );
}

fn compiler_dependency_dirs(exe: &Path) -> Vec<PathBuf> {
    let parent = exe.parent().unwrap();
    if parent.file_name().is_some_and(|name| name == "deps") {
        return vec![parent.to_owned()];
    }

    // In Cargo's per-unit layout, the test and its dependency libraries each
    // have their own build/<package>/<unit>/out directory under this profile.
    let build = cargo_profile_dir(exe).join("build");
    let mut dirs = Vec::new();
    for package in fs::read_dir(&build).expect("read Cargo build directory") {
        let package = package.expect("read Cargo package directory entry").path();
        if !package.is_dir() {
            continue;
        }
        for unit in fs::read_dir(package).expect("read Cargo package directory") {
            let out = unit.expect("read Cargo build unit").path().join("out");
            if out.is_dir() {
                dirs.push(out);
            }
        }
    }
    dirs.sort();
    assert!(!dirs.is_empty(), "no Cargo dependency outputs in {}", build.display());
    dirs
}

fn money_dependency_fingerprint(test_fingerprint: &Path) -> Result<String, String> {
    let bytes = fs::read(test_fingerprint)
        .map_err(|err| format!("read {}: {err}", test_fingerprint.display()))?;
    let metadata = json::parse(&bytes)
        .map_err(|err| format!("parse {}: {err}", test_fingerprint.display()))?;
    let Some(Value::Array(deps)) = metadata.get("deps") else {
        return Err(format!(
            "missing Cargo dependencies in {}",
            test_fingerprint.display()
        ));
    };
    // Cargo serializes each dependency as (package ID, extern name, public, fingerprint).
    let mut money_deps = deps.iter().filter_map(|dep| match dep {
        Value::Array(fields) if fields.get(1).and_then(Value::as_str) == Some("fpline_money") => {
            Some(fields.as_slice())
        }
        _ => None,
    });
    let Some(
        [
            Value::Number(_),
            Value::String(_),
            Value::Bool(_),
            Value::Number(hash),
        ],
    ) = money_deps.next()
    else {
        return Err(format!(
            "missing fpline_money fingerprint in {}",
            test_fingerprint.display()
        ));
    };
    if money_deps.next().is_some() {
        return Err(format!(
            "multiple fpline_money dependencies in {}",
            test_fingerprint.display()
        ));
    }
    let hash: u64 = hash
        .parse()
        .map_err(|err| format!("invalid Cargo fingerprint: {err}"))?;
    // Cargo writes the unit's numeric fingerprint as little-endian hex in its stamp.
    Ok(hex(&hash.to_le_bytes()))
}

fn compiler_money_artifact(exe: &Path) -> Result<PathBuf, String> {
    let parent = exe.parent().unwrap();
    let profile = cargo_profile_dir(exe);
    let test_unit = exe
        .file_stem()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("e2e_bd_015-"))
        .ok_or_else(|| format!("unexpected Cargo test executable: {}", exe.display()))?;
    let flat = parent.file_name().is_some_and(|name| name == "deps");
    let (units, test_unit_fingerprint) = if flat {
        let units = profile.join(".fingerprint");
        let fingerprint = units.join(format!("fpline-money-{test_unit}"));
        (units, fingerprint)
    } else {
        if parent.parent().and_then(Path::file_name) != Some(std::ffi::OsStr::new(test_unit)) {
            return Err(format!(
                "Cargo unit does not match test executable {}",
                exe.display()
            ));
        }
        (
            profile.join("build/fpline-money"),
            parent.with_file_name("fingerprint"),
        )
    };
    let expected = money_dependency_fingerprint(
        &test_unit_fingerprint.join("test-integration-test-e2e_bd_015.json"),
    )?;

    let mut selected = None;
    for entry in fs::read_dir(&units).map_err(|err| format!("read {}: {err}", units.display()))? {
        let entry = entry.map_err(|err| format!("read {} entry: {err}", units.display()))?;
        let name = entry.file_name();
        let Some(unit) = name.to_str().and_then(|name| {
            if flat {
                name.strip_prefix("fpline-money-")
            } else {
                Some(name)
            }
        }) else {
            continue;
        };
        if unit.len() != 16 || !unit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            continue;
        }
        let (stamp_dir, out) = if flat {
            (entry.path(), parent.to_owned())
        } else {
            (entry.path().join("fingerprint"), entry.path().join("out"))
        };
        let stamp = stamp_dir.join("lib-fpline_money");
        match fs::read(&stamp) {
            Ok(bytes) if bytes == expected.as_bytes() => {
                let artifact_stem = out.join(format!("libfpline_money-{unit}"));
                if selected.replace(artifact_stem).is_some() {
                    return Err(format!(
                        "multiple fpline-money units match Cargo fingerprint {expected}"
                    ));
                }
            }
            Ok(_) => {}
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(err) => return Err(format!("read {}: {err}", stamp.display())),
        }
    }
    let stem = selected
        .ok_or_else(|| format!("no fpline-money unit matches Cargo fingerprint {expected}"))?;
    // This probe emits metadata only. Pipelined builds can put full metadata in
    // the .rmeta and just a stub in the same unit's .rlib.
    [stem.with_extension("rmeta"), stem.with_extension("rlib")]
        .into_iter()
        .find(|artifact| artifact.is_file())
        .ok_or_else(|| format!("missing Cargo dependency artifact for {}", stem.display()))
}

#[test]
fn bd015_compiler_artifact_follows_cargo_fingerprint() {
    let nonce = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("fpline-bd015-fingerprint-{nonce}"));
    for (layout, flat) in [("flat", true), ("per-unit", false)] {
        let profile = root.join(layout).join("debug");
        let unit_paths = |unit: &str| {
            if flat {
                (
                    profile.join(format!(".fingerprint/fpline-money-{unit}")),
                    profile.join("deps"),
                )
            } else {
                let dir = profile.join("build/fpline-money").join(unit);
                (dir.join("fingerprint"), dir.join("out"))
            }
        };
        let test_unit = "1111111111111111";
        let money_unit = "2222222222222222";
        let stale_unit = "3333333333333333";
        let (test_fingerprint, test_out) = unit_paths(test_unit);
        let (money_fingerprint, money_out) = unit_paths(money_unit);
        let (stale_fingerprint, stale_out) = unit_paths(stale_unit);
        for dir in [
            &test_fingerprint,
            &money_fingerprint,
            &stale_fingerprint,
            &money_out,
            &stale_out,
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        let exe = test_out.join(format!("e2e_bd_015-{test_unit}"));
        fs::write(
            test_fingerprint.join("test-integration-test-e2e_bd_015.json"),
            br#"{"deps":[[11,"fpline_money",false,258],[22,"fpline_units",false,1024]]}"#,
        )
        .unwrap();
        let stale_stamp = stale_fingerprint.join("lib-fpline_money");
        fs::write(&stale_stamp, "0301000000000000").unwrap();
        fs::write(
            stale_out.join(format!("libfpline_money-{stale_unit}.rmeta")),
            b"",
        )
        .unwrap();
        assert!(
            compiler_money_artifact(&exe)
                .unwrap_err()
                .contains("no fpline-money unit")
        );

        fs::write(
            money_fingerprint.join("lib-fpline_money"),
            "0201000000000000",
        )
        .unwrap();
        assert!(
            compiler_money_artifact(&exe)
                .unwrap_err()
                .contains("missing Cargo dependency artifact")
        );
        let fallback = money_out.join(format!("libfpline_money-{money_unit}.rlib"));
        fs::write(&fallback, b"").unwrap();
        assert_eq!(compiler_money_artifact(&exe).unwrap(), fallback);
        let artifact = money_out.join(format!("libfpline_money-{money_unit}.rmeta"));
        fs::write(&artifact, b"").unwrap();
        assert_eq!(compiler_money_artifact(&exe).unwrap(), artifact);

        fs::write(&stale_stamp, "0201000000000000").unwrap();
        assert!(
            compiler_money_artifact(&exe)
                .unwrap_err()
                .contains("multiple fpline-money units")
        );
    }
}

fn compiler_probe(
    other: &str,
    money_artifact: &Path,
    dependencies: &[PathBuf],
    directory: &Path,
) -> Output {
    let mut compiler = rustc();
    compiler.args([
        "--edition=2024",
        "--crate-name",
        "bd015_currency_probe",
        "--crate-type=lib",
        "--emit=metadata",
        "--error-format=short",
        "--extern",
    ]);
    let mut extern_arg = OsString::from("fpline_money=");
    extern_arg.push(money_artifact);
    compiler.arg(extern_arg);
    for path in dependencies {
        let mut search_path = OsString::from("dependency=");
        search_path.push(path);
        compiler.arg("-L").arg(search_path);
    }
    let mut child = compiler
        .arg("--out-dir")
        .arg(directory)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start the worker Rust compiler");
    let mut input = child.stdin.take().unwrap();
    write!(
        input,
        "pub fn add() {{ let _ = fpline_money::UsdMoney::new(1) + fpline_money::{other}::new(1); }}"
    )
    .unwrap();
    drop(input);
    child.wait_with_output().unwrap()
}

fn check_compile_fail() {
    let exe = std::env::current_exe().unwrap();
    let money_artifact =
        compiler_money_artifact(&exe).expect("resolve the test's Cargo money dependency");
    let dependencies = compiler_dependency_dirs(&exe);
    let directory = std::env::temp_dir().join(format!("fpline-bd015-rustc-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let control = compiler_probe("UsdMoney", &money_artifact, &dependencies, &directory);
    let negative = compiler_probe("CadMoney", &money_artifact, &dependencies, &directory);
    let stderr = String::from_utf8_lossy(&negative.stderr);
    let diagnostics = stderr
        .lines()
        .filter(|line| line.contains("error["))
        .collect::<Vec<_>>();
    assert!(
        control.status.success(),
        "same-currency compiler control: {}",
        String::from_utf8_lossy(&control.stderr)
    );
    assert_eq!(negative.status.code(), Some(1), "{stderr}");
    assert_eq!(diagnostics.len(), 1, "{stderr}");
    assert!(
        diagnostics[0].contains("error[E0308]") && diagnostics[0].contains("mismatched types"),
        "{stderr}"
    );
    emit("same_currency_exit", control.status.code().unwrap());
    emit("cross_currency_exit", negative.status.code().unwrap());
    emit("diagnostic", "E0308");
}

fn probe(case: &str) -> Result<(), MoneyError> {
    match case {
        "lane" => {
            lane();
            Ok(())
        }
        "wire_usd_zero" | "wire_usd_negative" | "wire_cad" | "wire_golden_usd"
        | "wire_golden_cad" => wire(case),
        "invoice_quote_scale" => quote(12_500, 4, 2_000, RoundingMode::HalfEven),
        "invoice_rate_precision" => quote(12_345, 5, 10_000_000, RoundingMode::HalfEven),
        "invoice_half_tie" => quote(125, 3, 1_000, RoundingMode::HalfUp),
        "invoice_even_tie" => quote(125, 3, 1_000, RoundingMode::HalfEven),
        "split" => split_cases(),
        "fx" | "fx_missing_claim" | "fx_wrong_date" | "fx_wrong_orientation" => fx(case),
        "cross_currency" => Money::new(Ccy::Usd, 100)
            .checked_add(Money::new(Ccy::Cad, 100))
            .map(drop),
        "wrong_denominator" => {
            let price = Price::new(Ccy::Usd, 125, 2, energy(1_000).kind_and_basis())?;
            let gas = ExactQty::<GasVolume>::new(
                1_000,
                3,
                3,
                3,
                BasisId::parse("BASE-US-1473-60F-DRY").unwrap(),
                &registry(),
            )?;
            price.quote(&gas, &rule(RoundingMode::HalfEven)).map(drop)
        }
        "overflow" => quote(i128::MAX, 0, 1_000, RoundingMode::HalfEven),
        "wrong_wire_currency" => {
            let mut parts = Money::new(Ccy::Usd, 100).to_parts();
            parts.currency = Some("CAD".into());
            let well_formed = fpline_formats::qty::encode(&parts)?;
            Money::decode(&well_formed).map(drop)
        }
        "wrong_wire_kind" => Money::decode(&energy(1_000).encode()?).map(drop),
        "unmapped_fa_currency" => FaAmount::for_currency_code("MXN", 100).map(drop),
        "compile_fail" => {
            check_compile_fail();
            Ok(())
        }
        _ => panic!("unknown BD-015 probe {case}"),
    }
}

#[test]
#[ignore = "isolated by the end-to-end wrapper"]
fn bd015_library_probe() {
    let case = std::env::var("FPLINE_E2E_MONEY_CASE").unwrap();
    if let Err(error) = probe(&case) {
        match &error {
            MoneyError::Refused(reason) => {
                emit("refusal_code", reason.code());
                emit("refusal_title", "CurrencyMismatch");
                emit("refusal_detail", format_args!("{reason:?}"));
                emit("fix", reason.fix());
            }
            MoneyError::Overflow => emit("typed_error", "Overflow"),
            MoneyError::Invalid(field) => {
                emit("typed_error", "Invalid");
                emit("field", field);
            }
            MoneyError::UnsupportedCurrency(code) => {
                emit("typed_error", "UnsupportedCurrency");
                emit("currency", code);
            }
            other => panic!("unexpected probe error: {other}"),
        }
        std::io::stdout().flush().expect("flush structured refusal");
        std::process::exit(i32::from(error.exit_code()));
    }
}

#[test]
fn e2e_bd_015_money_roundtrip() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = option_env!("CARGO_TARGET_TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let log = std::env::var_os("FPLINE_TESTLOG_OUT").map_or_else(
        || target.join(format!("fpline-e2e-bd-015-{}.ndjson", std::process::id())),
        PathBuf::from,
    );
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd-015-money-roundtrip.sh"))
        .current_dir(&root)
        .env("FPLINE_MONEY_TEST_BIN", std::env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "BD-015 failed\n{stdout}\n{}\nlog: {}",
        String::from_utf8_lossy(&output.stderr),
        log.display()
    );
    let bytes = fs::read(&log).expect("read validated FMT-TESTLOG-1");
    assert_eq!(std::str::from_utf8(&bytes).unwrap().lines().count(), 25);
    assert!(stdout.contains("\"steps_pass\":23"));
    assert!(stdout.contains(&format!("\"log_digest\":\"blake3:{}\"", hash(&bytes))));
    assert!(stdout.contains("\"trace_digest\":\"blake3:"));
    println!("{stdout}");
}
