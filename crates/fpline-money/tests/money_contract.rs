use fpline_core::{
    Digest,
    hash::{hash, sha256_bytes},
};
use fpline_formats::QtyParts;
use fpline_money::{
    CadMoney, Ccy, ExactMajor, FaRoundingLaw, FxClaim, FxClaimSpec, FxDate, FxPair, FxRateType,
    FxSource, LargestRemainderRule, Money, MoneyError, MoneyPrecision, Price, Refusal, Share,
    UsdMoney, convert_fx,
    fa::{
        FA_CAD_UNIT, FA_COMPARISON_REVISION, FA_UNIT_VERSION, FA_USD_UNIT, FaAmount, FaMappedAmount,
    },
    round_decimal, split,
};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, ClaimId, EnergyKind, ExactQty, GasBase, GasVolume,
    PressureAbs, PressureUnit, Rational, Registry, RoundingMode, RoundingRule, RuleId, Source,
    TempAbs, Unit, WaterBasis, constants,
};
use std::{collections::HashSet, fs, path::Path};

#[allow(dead_code)]
#[path = "../../../xtask/src/toml_lite.rs"]
mod toml_lite;

fn source() -> Source {
    Source::new("fixture:BD-015-arithmetic", Digest::from_bytes([42; 32])).unwrap()
}
fn rule(mode: RoundingMode) -> RoundingRule {
    RoundingRule::new(RuleId::parse("ROUND-MONEY-TEST").unwrap(), mode, source()).unwrap()
}
fn registry() -> Registry {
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
                BasisId::parse("SI").unwrap(),
                Unit::Gigajoule,
                BasisDefinition::SiEnergy,
                source(),
            )
            .unwrap(),
            BasisRow::new(
                BasisId::parse("BASE-US-1473-60F-DRY").unwrap(),
                Unit::Mcf,
                BasisDefinition::Gas(GasBase {
                    pressure: PressureAbs::new(
                        Rational::new(1473, 100).unwrap(),
                        PressureUnit::Psi,
                    )
                    .unwrap(),
                    temperature: TempAbs::fahrenheit(Rational::from_integer(60)).unwrap(),
                    water: WaterBasis::Dry,
                    source: source(),
                }),
                source(),
            )
            .unwrap(),
        ],
        [],
    )
    .unwrap()
}
fn energy(mantissa: i128, scale: u8) -> ExactQty<EnergyKind> {
    ExactQty::new(
        mantissa,
        scale,
        scale,
        3,
        BasisId::parse("BTU-IT").unwrap(),
        &registry(),
    )
    .unwrap()
}
fn fx_claim(rate: Rational) -> FxClaim {
    FxClaim::new(FxClaimSpec {
        id: ClaimId::parse("clm_fx_fixture").unwrap(),
        pair: FxPair {
            from: Ccy::Cad,
            to: Ccy::Usd,
        },
        rate,
        rate_type: FxRateType::DailyAverage,
        source: FxSource::BankOfCanada(source()),
        valid_date: "2026-11-30".parse().unwrap(),
        vintage: "fixture-v1".into(),
    })
    .unwrap()
}
fn split_rule() -> LargestRemainderRule {
    LargestRemainderRule::new(
        RuleId::parse("ROUND-LARGEST-REMAINDER-TEST").unwrap(),
        source(),
    )
    .unwrap()
}

#[test]
fn quote_scale_and_rate_precision_are_retained() {
    let quantity = energy(2_000, 3);
    let price = Price::new(Ccy::Usd, 12_500, 4, quantity.kind_and_basis()).unwrap();
    let line = price
        .quote(&quantity, &rule(RoundingMode::HalfEven))
        .unwrap();
    assert_eq!(line.amount.minor(), 250);
    assert_eq!(line.price.mantissa(), 12_500);
    assert_eq!(line.price.scale(), 4);
    assert_eq!(line.quantity.source_scale, 3);
    assert!(line.rounding.is_exact());
    assert_eq!(
        line.exact_major,
        ExactMajor::DecimalProduct {
            a: 12_500,
            a_scale: 4,
            b: 2_000,
            b_scale: 3
        }
    );
    let quantity = energy(10_000_000, 3);
    let price = Price::new(Ccy::Usd, 12_345, 5, quantity.kind_and_basis()).unwrap();
    let line = price
        .quote(&quantity, &rule(RoundingMode::HalfEven))
        .unwrap();
    assert_eq!(line.amount.minor(), 123_450);
    assert_eq!(line.price.scale(), 5);
    assert!(line.rounding.is_exact());
}

#[test]
fn price_checks_both_kind_and_basis_and_never_guesses_conversion() {
    let quantity = energy(1_000, 3);
    let price = Price::new(Ccy::Usd, 125, 2, quantity.kind_and_basis()).unwrap();
    let gas = ExactQty::<GasVolume>::new(
        1_000,
        3,
        3,
        3,
        BasisId::parse("BASE-US-1473-60F-DRY").unwrap(),
        &registry(),
    )
    .unwrap();
    let wrong_kind = price
        .quote(&gas, &rule(RoundingMode::HalfEven))
        .unwrap_err();
    assert_eq!(
        wrong_kind,
        MoneyError::Refused(Refusal::PriceDenominatorMismatch)
    );
    assert_eq!(wrong_kind.code(), Some("FPLINE-REF-182"));
    assert_eq!(wrong_kind.exit_code(), 3);
    let wrong_basis =
        ExactQty::<EnergyKind>::new(1_000, 3, 3, 3, BasisId::parse("SI").unwrap(), &registry())
            .unwrap();
    assert_eq!(
        price
            .quote(&wrong_basis, &rule(RoundingMode::HalfEven))
            .unwrap_err(),
        wrong_kind
    );
}

#[test]
fn each_invoice_line_has_one_named_rounding() {
    let one = energy(1, 0);
    let price = Price::new(Ccy::Usd, 125, 3, one.kind_and_basis()).unwrap();
    let round = rule(RoundingMode::HalfEven);
    let first = price.quote(&one, &round).unwrap();
    let second = price.quote(&one, &round).unwrap();
    let combined = price.quote(&energy(2, 0), &round).unwrap();
    assert_eq!(first.amount.minor(), 12);
    assert_eq!(first.amount.checked_add(second.amount).unwrap().minor(), 24);
    assert_eq!(combined.amount.minor(), 25);
    assert_eq!(first.rounding.rule.id(), round.id());
    assert!(!first.rounding.is_exact());
    assert!(combined.rounding.is_exact());
}

#[test]
fn quantity_scaling_multiplies_the_exact_pre_rounding_product_by_ten() {
    let round = rule(RoundingMode::HalfEven);
    let product = |exact| {
        let ExactMajor::DecimalProduct {
            a,
            a_scale,
            b,
            b_scale,
        } = exact
        else {
            panic!("expected exact invoice product, got {exact:?}");
        };
        Rational::new(a * b, 10_u128.pow(u32::from(a_scale) + u32::from(b_scale))).unwrap()
    };
    for ccy in [Ccy::Usd, Ccy::Cad] {
        for (rate, rate_scale) in [(125, 3), (-125, 3), (12_345, 5)] {
            for (amount, scale) in [(0, 0), (1, 0), (237, 3), (50_001, 6)] {
                let quantity = energy(amount, scale);
                let price = Price::new(ccy, rate, rate_scale, quantity.kind_and_basis()).unwrap();
                let original = price.quote(&quantity, &round).unwrap();
                let scaled = price.quote(&energy(amount * 10, scale), &round).unwrap();
                let original_product = product(original.exact_major);
                let expected = Rational::new(
                    rate * amount,
                    10_u128.pow(u32::from(rate_scale) + u32::from(scale)),
                )
                .unwrap();
                assert_eq!(original_product, expected);
                assert_eq!(
                    product(scaled.exact_major),
                    original_product
                        .checked_mul(Rational::from_integer(10))
                        .unwrap(),
                    "{ccy} rate {rate} at scale {rate_scale}, quantity {amount} at scale {scale}"
                );
                if (rate, rate_scale, amount, scale) == (125, 3, 1, 0) {
                    assert_eq!((original.amount.minor(), scaled.amount.minor()), (12, 125));
                }
            }
        }
    }
}

#[test]
fn wide_invoice_products_round_without_false_intermediate_overflow() {
    let round = rule(RoundingMode::HalfEven);
    let quantity = energy(i128::MAX, 21);
    let price = Price::new(Ccy::Usd, i128::MAX, 21, quantity.kind_and_basis()).unwrap();
    // Independently evaluated with integer divmod over MAX^2 / 10^40.
    assert_eq!(
        price.quote(&quantity, &round).unwrap().amount.minor(),
        2_894_802_230_932_904_885_589_274_625_217_197_696
    );
    let tiny = energy(1, 38);
    let price = Price::new(Ccy::Usd, 1, 38, tiny.kind_and_basis()).unwrap();
    assert_eq!(price.quote(&tiny, &round).unwrap().amount.minor(), 0);
    for amount in [i128::MIN, i128::MAX] {
        let one = energy(1, 0);
        let price = Price::new(Ccy::Usd, amount, 2, one.kind_and_basis()).unwrap();
        assert_eq!(price.quote(&one, &round).unwrap().amount.minor(), amount);
    }
    let one = energy(1, 0);
    let price = Price::new(Ccy::Usd, i128::MAX, 0, one.kind_and_basis()).unwrap();
    assert_eq!(price.quote(&one, &round), Err(MoneyError::Overflow));
}

#[test]
fn all_fa_laws_distinguish_positive_negative_and_odd_ties() {
    for (mode, id, positive, negative, negative_odd) in [
        (RoundingMode::HalfUp, 1, 13, -12, -13),
        (RoundingMode::HalfDown, 2, 12, -13, -14),
        (RoundingMode::HalfEven, 3, 12, -12, -14),
        (RoundingMode::HalfAwayFromZero, 4, 13, -13, -14),
        (RoundingMode::HalfTowardZero, 5, 12, -12, -13),
        (RoundingMode::Ceiling, 6, 13, -12, -13),
        (RoundingMode::Floor, 7, 12, -13, -14),
        (RoundingMode::TowardZero, 8, 12, -12, -13),
        (RoundingMode::AwayFromZero, 9, 13, -13, -14),
    ] {
        let round = rule(mode);
        assert_eq!(FaRoundingLaw::from_mode(mode).unwrap().id(), id);
        for (mantissa, expected) in [(125, positive), (-125, negative), (-135, negative_odd)] {
            let result = round_decimal(Ccy::Usd, mantissa, 3, &round).unwrap();
            assert_eq!(result.amount.minor(), expected, "{mode:?} / {mantissa}");
            assert_eq!(result.amount.source_scale(), 3);
            assert_eq!(result.rounding.negative, mantissa < 0);
            assert_eq!(result.rounding.fa_law.id(), id);
        }
    }
    assert_eq!(
        round_decimal(Ccy::Usd, 135, 3, &rule(RoundingMode::HalfEven))
            .unwrap()
            .amount
            .minor(),
        14
    );
    assert_eq!(
        FaRoundingLaw::from_mode(RoundingMode::Exact),
        Err(MoneyError::UnsupportedFaRounding)
    );
    for mantissa in 0..1_000 {
        let positive = round_decimal(Ccy::Usd, mantissa, 3, &rule(RoundingMode::HalfEven))
            .unwrap()
            .amount
            .minor();
        let negative = round_decimal(Ccy::Usd, -mantissa, 3, &rule(RoundingMode::HalfEven))
            .unwrap()
            .amount
            .minor();
        assert_eq!(negative, -positive);
    }
}

#[test]
fn checked_currency_algebra_and_typed_boundary() {
    let usd = Money::new(Ccy::Usd, 100);
    let cad = Money::new(Ccy::Cad, 100);
    let error = (usd + cad).unwrap_err();
    assert_eq!(error.code(), Some("FPLINE-REF-182"));
    assert_eq!(error.exit_code(), 3);
    assert_eq!((UsdMoney::new(10) + UsdMoney::new(5)).unwrap().minor(), 15);
    assert_eq!(
        CadMoney::from_money(usd).unwrap_err().code(),
        Some("FPLINE-REF-182")
    );
    assert_eq!(
        (Money::new(Ccy::Usd, i128::MAX) + Money::new(Ccy::Usd, 1)),
        Err(MoneyError::Overflow)
    );
    assert_eq!(
        Money::new(Ccy::Usd, i128::MIN).checked_neg(),
        Err(MoneyError::Overflow)
    );
    assert_eq!(
        Money::new(Ccy::Usd, i128::MIN)
            .checked_sub(Money::new(Ccy::Usd, i128::MIN))
            .unwrap()
            .minor(),
        0
    );
    assert_eq!(
        Money::new(Ccy::Usd, i128::MIN).to_string(),
        "USD -1701411834604692317316873037158841057.28"
    );
}

#[test]
fn amounts_roundtrip_wire_fa_and_signed_extremes() {
    for ccy in [Ccy::Usd, Ccy::Cad] {
        for minor in [
            i128::MIN,
            -1_234,
            -1,
            0,
            1,
            100_000_001,
            (1_i128 << 60) + 1,
            i128::MAX,
        ] {
            let amount = Money::with_precision(
                ccy,
                minor,
                MoneyPrecision {
                    scale: 2,
                    source_scale: 38,
                    reporting_scale: 0,
                },
            )
            .unwrap();
            let parts = amount.to_parts();
            assert_eq!(
                (
                    parts.mantissa,
                    parts.scale,
                    parts.source_scale,
                    parts.reporting_scale
                ),
                (minor, 2, 38, 0),
            );
            for restored in [
                Money::decode(&amount.encode().unwrap()).unwrap(),
                Money::from_parts(parts.clone()).unwrap(),
                Money::from_fa_mapping(amount.to_fa_mapping()).unwrap(),
            ] {
                assert_eq!(restored, amount);
                assert_eq!(restored.to_parts(), parts);
            }
            let fa = amount.to_fa_amount();
            assert_eq!(FaAmount::decode(&fa.encode()).unwrap(), fa);
            assert!(Money::from_fa_amount(fa).unwrap().same_amount(amount));
        }
    }
}

#[test]
fn canonical_usd_and_cad_goldens_roundtrip_through_money_and_fa() {
    // These are the BD-013 wire goldens and the retained FA comparison table.
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden/formats/fmt-qty-1/v1");
    for (file, ccy, unit, minor) in [
        ("usd.bin", Ccy::Usd, FA_USD_UNIT, -500_i128),
        ("cad.bin", Ccy::Cad, FA_CAD_UNIT, 12_345),
    ] {
        let golden = fs::read(directory.join(file)).unwrap();
        let money = Money::decode(&golden).unwrap();
        assert_eq!((money.ccy(), money.minor()), (ccy, minor), "{file}");
        assert_eq!(money.precision(), MoneyPrecision::MINOR, "{file}");
        assert_eq!(money.encode().unwrap(), golden, "{file}");

        let mapped = money.to_fa_mapping();
        assert_eq!(mapped.table_revision, FA_COMPARISON_REVISION, "{file}");
        assert_eq!(mapped.unit_version, FA_UNIT_VERSION, "{file}");
        assert_eq!(mapped.precision, money.precision(), "{file}");
        let fa_bytes = mapped.amount.encode();
        assert_eq!(fa_bytes[..4], unit.to_le_bytes(), "{file}");
        assert_eq!(fa_bytes[4..], minor.to_le_bytes(), "{file}");

        let admitted_fa = FaAmount::decode(&fa_bytes).unwrap();
        let restored = Money::from_fa_mapping(FaMappedAmount {
            amount: admitted_fa,
            ..mapped
        })
        .unwrap();
        assert_eq!(restored.to_parts(), money.to_parts(), "{file}");
        assert_eq!(restored.encode().unwrap(), golden, "{file}");
    }
}

#[test]
fn adding_or_subtracting_zero_preserves_value_equality_and_hash() {
    let filed = Money::with_precision(
        Ccy::Usd,
        150,
        MoneyPrecision {
            scale: 3,
            source_scale: 3,
            reporting_scale: 2,
        },
    )
    .unwrap();
    let zero = Money::new(Ccy::Usd, 0);
    let sum = filed.checked_add(zero).unwrap();
    let difference = filed.checked_sub(zero).unwrap();
    for computed in [sum, difference] {
        assert!(computed.same_amount(filed));
        assert_eq!(computed.precision(), MoneyPrecision::MINOR);
        assert_eq!(computed, filed);
    }
    assert_eq!(HashSet::from([filed, sum, difference]).len(), 1);
    assert_ne!(filed, Money::new(Ccy::Cad, 150));
    assert_ne!(filed, Money::new(Ccy::Usd, 151));
}

#[test]
fn value_equal_money_retains_distinct_wire_parts_and_bytes() {
    let filed = Money::with_precision(
        Ccy::Usd,
        150,
        MoneyPrecision {
            scale: 3,
            source_scale: 3,
            reporting_scale: 2,
        },
    )
    .unwrap();
    let zero = Money::new(Ccy::Usd, 0);
    let parts = filed.to_parts();
    assert_eq!(
        (parts.mantissa, parts.scale, parts.source_scale),
        (1_500, 3, 3)
    );
    for computed in [
        filed.checked_add(zero).unwrap(),
        filed.checked_sub(zero).unwrap(),
    ] {
        assert_eq!(computed, filed);
        let computed_parts = computed.to_parts();
        assert_eq!(
            (
                computed_parts.mantissa,
                computed_parts.scale,
                computed_parts.source_scale
            ),
            (150, 2, 2)
        );
        assert_ne!(computed_parts, parts);
        assert_ne!(computed.encode().unwrap(), filed.encode().unwrap());
    }
}

#[test]
fn imported_precision_is_preserved_without_implicit_rounding() {
    for (mantissa, scale, minor) in [
        (12, 0, 1_200),
        (123, 1, 1_230),
        (1500, 3, 150),
        (10_i128.pow(36), 38, 1),
    ] {
        let parts = QtyParts {
            mantissa,
            scale,
            source_scale: 38,
            reporting_scale: 7,
            kind: "money".into(),
            basis: "CAD".into(),
            currency: Some("CAD".into()),
        };
        let amount = Money::from_parts(parts.clone()).unwrap();
        assert_eq!(amount.minor(), minor);
        assert_eq!(amount.to_parts(), parts);
        assert_eq!(
            Money::from_fa_mapping(amount.to_fa_mapping())
                .unwrap()
                .to_parts(),
            parts
        );
    }
    let mut parts = Money::new(Ccy::Usd, 1_234).to_parts();
    parts.scale = 3;
    assert_eq!(Money::from_parts(parts), Err(MoneyError::PrecisionLoss));
    let mut parts = Money::new(Ccy::Usd, i128::MAX).to_parts();
    parts.scale = 0;
    assert_eq!(Money::from_parts(parts), Err(MoneyError::Overflow));
    assert_eq!(
        Money::with_precision(
            Ccy::Usd,
            i128::MAX,
            MoneyPrecision {
                scale: 38,
                source_scale: 38,
                reporting_scale: 2
            }
        ),
        Err(MoneyError::Overflow)
    );
}

#[test]
fn typed_money_adapter_refuses_wrong_kind_currency_scales_and_fa_units() {
    let good = Money::new(Ccy::Usd, 100).to_parts();
    let mut wrong = good.clone();
    wrong.kind = "energy".into();
    assert_eq!(
        Money::from_parts(wrong),
        Err(MoneyError::Invalid("money kind"))
    );
    let mut wrong = good.clone();
    wrong.currency = None;
    assert!(Money::from_parts(wrong).is_err());
    let mut wrong = good.clone();
    wrong.currency = Some("CAD".into());
    assert_eq!(
        Money::from_parts(wrong),
        Err(MoneyError::Invalid("money currency basis"))
    );
    for field in 0..3 {
        let mut wrong = good.clone();
        match field {
            0 => wrong.scale = 39,
            1 => wrong.source_scale = 39,
            _ => wrong.reporting_scale = 39,
        }
        assert!(Money::from_parts(wrong).is_err());
    }
    assert_eq!(
        FaAmount::for_currency_code("MXN", 100),
        Err(MoneyError::UnsupportedCurrency("MXN".into()))
    );
    assert_eq!(
        Money::from_fa_amount(FaAmount {
            unit: 1,
            mantissa: 100
        }),
        Err(MoneyError::UnmappedFaUnit(1))
    );
    let mut mapping = Money::new(Ccy::Usd, 1).to_fa_mapping();
    mapping.table_revision = "b91345bc5".into();
    assert_eq!(
        Money::from_fa_mapping(mapping),
        Err(MoneyError::WrongFaSnapshot)
    );
    let bytes = FaAmount {
        unit: FA_CAD_UNIT,
        mantissa: -1,
    }
    .encode();
    assert_eq!(&bytes[..4], &[5, 0, 0, 0]);
    assert_eq!(&bytes[4..], &[255; 16]);
    for length in 0..20 {
        assert!(FaAmount::decode(&bytes[..length]).is_err());
    }
    let mut trailing = bytes.to_vec();
    trailing.push(0);
    assert!(FaAmount::decode(&trailing).is_err());
}

#[test]
fn fa_mapping_refuses_wrong_unit_version_with_correct_revision() {
    let amount = Money::new(Ccy::Usd, 1);
    let mut mapping = amount.to_fa_mapping();
    assert_eq!(mapping.table_revision, FA_COMPARISON_REVISION);
    assert_eq!(mapping.unit_version, FA_UNIT_VERSION);
    assert_eq!(Money::from_fa_mapping(mapping.clone()).unwrap(), amount);
    mapping.unit_version ^= 1;
    assert_eq!(
        Money::from_fa_mapping(mapping),
        Err(MoneyError::WrongFaSnapshot)
    );
}

#[test]
fn fa_fixture_pins_and_mapping_ids_are_verified() {
    use fpline_money::fa::FaSnapshot;
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let units = fs::read_to_string(directory.join("fa-units.toml")).unwrap();
    let laws = fs::read_to_string(directory.join("fa-rounding-laws.toml")).unwrap();
    let license = fs::read(directory.join("FA-LICENSE.txt")).unwrap();
    let manifest = fs::read_to_string(directory.join("provenance.toml")).unwrap();
    let provenance = toml_lite::parse(&manifest).unwrap().root;
    assert_eq!(provenance["schema"].as_int(), Some(1));
    assert_eq!(
        provenance["observed_revision"].as_str(),
        Some(FA_COMPARISON_REVISION)
    );
    assert_eq!(provenance["license"].as_str(), Some("FA-LICENSE.txt"));
    assert_eq!(provenance["historical_revision"].as_str(), Some(FaSnapshot::Historical.revision()));
    let resources = provenance["resource_units"].as_table().unwrap();
    assert_eq!(resources["revision"].as_str(), Some(FaSnapshot::ResourceUnits.revision()));
    let current = include_bytes!("../fixtures/fa-current-units.toml");
    assert!(current.starts_with(units.as_bytes()));
    assert_eq!(hash(current).to_hex(), "ae5a84a723b06e6eeb2d2d08ba0befe4f9ede2308e4cb8567458575ce46a5320");
    assert_eq!(resources["sha256"].as_str(), Some(Digest::from_bytes(sha256_bytes(current)).to_hex().as_str()));
    let pinned = provenance["file"].as_array().unwrap();
    let fixtures = [
        ("fa-units.toml", units.as_bytes()),
        ("fa-rounding-laws.toml", laws.as_bytes()),
        ("FA-LICENSE.txt", license.as_slice()),
    ];
    assert_eq!(
        pinned.len(),
        fixtures.len(),
        "all captured FA files need a pin"
    );
    for (name, bytes) in fixtures {
        let mut pins = pinned
            .iter()
            .filter_map(toml_lite::Value::as_table)
            .filter(|row| row.get("path").and_then(toml_lite::Value::as_str) == Some(name));
        let pin = pins
            .next()
            .unwrap_or_else(|| panic!("missing FA pin for {name}"));
        assert!(pins.next().is_none(), "duplicate FA pin for {name}");
        let actual = Digest::from_bytes(sha256_bytes(bytes)).to_hex();
        assert_eq!(pin["sha256"].as_str(), Some(actual.as_str()), "{name}");
    }
    assert_eq!(
        hash(units.as_bytes()).to_hex(),
        "07bd4b3490f28427832c56ea255f6038ad983ab788f1959b572e2440a9d97e64"
    );
    assert_eq!(
        hash(laws.as_bytes()).to_hex(),
        "94c74d5f5cd387a680d9946559bfb1c536f7f89f748975587f15179e5333fd47"
    );
    assert_eq!(
        FA_COMPARISON_REVISION,
        "e60659d632b92307f7bec163d1999747f9ada9c2"
    );
    for (code, id) in [("USD", FA_USD_UNIT), ("CAD", FA_CAD_UNIT)] {
        let row = units
            .split("[[unit]]")
            .find(|row| row.lines().any(|l| l == format!("code = \"{code}\"")))
            .unwrap();
        assert!(row.lines().any(|l| l == format!("id = {id}")));
        assert!(row.lines().any(|l| l == "scale = 2"));
        assert!(
            row.lines()
                .any(|l| l == format!("version = {FA_UNIT_VERSION}"))
        );
    }
    assert!(!units.contains("code = \"MXN\""));
    for (id, name) in [
        (1, "HalfUp"),
        (2, "HalfDown"),
        (3, "HalfEven"),
        (4, "HalfAwayFromZero"),
        (5, "HalfTowardZero"),
        (6, "Ceiling"),
        (7, "Floor"),
        (8, "TowardZero"),
        (9, "AwayFromZero"),
    ] {
        let row = laws
            .split("[[law]]")
            .find(|row| row.lines().any(|l| l == format!("name = \"{name}\"")))
            .unwrap();
        assert!(row.lines().any(|l| l == format!("id = {id}")));
    }
}

#[test]
fn fa_amount_preserves_source_and_cannot_cross_snapshot_boundaries() {
    use fpline_money::fa::FaSnapshot::{Comparison, Historical, ResourceUnits};
    let pins = [Historical, Comparison, ResourceUnits];
    for currency in [Ccy::Usd, Ccy::Cad] {
        for minor in [i128::MIN, -1, 0, 1, i128::MAX] {
            let money = Money::new(currency, minor);
            for source in pins {
                let mapping = money.to_fa_mapping_at(source);
                assert_eq!(mapping.amount.encode(), money.to_fa_amount().encode());
                for destination in pins {
                    let restored = Money::from_fa_mapping_at(mapping.clone(), destination);
                    if destination == source {
                        assert_eq!(restored.unwrap().to_parts(), money.to_parts());
                    } else {
                        assert_eq!(restored, Err(MoneyError::WrongFaSnapshot));
                    }
                }
            }
        }
    }
    for unit in 13..=20 {
        assert_eq!(Money::from_fa_amount(FaAmount { unit, mantissa: 1 }),
                   Err(MoneyError::UnmappedFaUnit(unit)));
    }
}

#[test]
fn fx_is_explicit_oriented_date_specific_and_cited() {
    let claim = fx_claim(Rational::new(73, 100).unwrap());
    let date = claim.valid_date();
    let conversion = convert_fx(
        Money::new(Ccy::Cad, 100_000),
        Ccy::Usd,
        date,
        Some(&claim),
        &rule(RoundingMode::HalfEven),
    )
    .unwrap();
    assert_eq!(conversion.amount, Money::new(Ccy::Usd, 73_000));
    assert_eq!(conversion.claim.id(), claim.id());
    assert_eq!(conversion.applicable_date, date);
    assert!(conversion.rounding.is_exact());
    for (amount, target, day, supplied, refusal) in [
        (
            Money::new(Ccy::Cad, 1),
            Ccy::Usd,
            date,
            None,
            Refusal::MissingFxClaim,
        ),
        (
            Money::new(Ccy::Cad, 1),
            Ccy::Usd,
            "2026-11-29".parse().unwrap(),
            Some(&claim),
            Refusal::FxDateMismatch,
        ),
        (
            Money::new(Ccy::Usd, 1),
            Ccy::Cad,
            date,
            Some(&claim),
            Refusal::FxPairMismatch,
        ),
    ] {
        let error =
            convert_fx(amount, target, day, supplied, &rule(RoundingMode::HalfEven)).unwrap_err();
        assert_eq!(error, MoneyError::Refused(refusal));
        assert_eq!(error.code(), Some("FPLINE-REF-182"));
        assert_eq!(error.exit_code(), 3);
    }
}

#[test]
fn fx_full_range_and_rate_admission() {
    let round = rule(RoundingMode::HalfEven);
    let claim = fx_claim(Rational::new(73, 100).unwrap());
    for (minor, expected) in [
        (
            i128::MAX,
            124_203_063_926_142_539_164_131_731_712_595_397_181,
        ),
        (
            i128::MIN,
            -124_203_063_926_142_539_164_131_731_712_595_397_181,
        ),
    ] {
        assert_eq!(
            convert_fx(
                Money::new(Ccy::Cad, minor),
                Ccy::Usd,
                claim.valid_date(),
                Some(&claim),
                &round
            )
            .unwrap()
            .amount
            .minor(),
            expected
        );
    }
    let identity = fx_claim(Rational::ONE);
    assert_eq!(
        convert_fx(
            Money::new(Ccy::Cad, i128::MIN),
            Ccy::Usd,
            identity.valid_date(),
            Some(&identity),
            &round
        )
        .unwrap()
        .amount
        .minor(),
        i128::MIN
    );
    let double = fx_claim(Rational::from_integer(2));
    assert_eq!(
        convert_fx(
            Money::new(Ccy::Cad, i128::MAX),
            Ccy::Usd,
            double.valid_date(),
            Some(&double),
            &round
        ),
        Err(MoneyError::Overflow)
    );
    for rate in [Rational::ZERO, Rational::from_integer(-1)] {
        let invalid = FxClaim::new(FxClaimSpec {
            id: ClaimId::parse("clm_fx_invalid").unwrap(),
            pair: FxPair {
                from: Ccy::Cad,
                to: Ccy::Usd,
            },
            rate,
            rate_type: FxRateType::Spot,
            source: FxSource::FedH10(source()),
            valid_date: "2026-11-30".parse().unwrap(),
            vintage: "fixture".into(),
        })
        .unwrap_err();
        assert_eq!(invalid.code(), Some("FPLINE-REF-182"));
    }
}

#[test]
fn fx_dates_have_calendar_validity() {
    for valid in ["2000-02-29", "2024-02-29", "2026-11-30", "9999-12-31"] {
        assert_eq!(valid.parse::<FxDate>().unwrap().to_string(), valid);
    }
    for invalid in [
        "0000-01-01",
        "1900-02-29",
        "2025-02-29",
        "2026-04-31",
        "2026-00-01",
        "2026-12-00",
        "2026-1-01",
        "2026-01-01Z",
        "２０２６-01-01",
        "+026-01-01",
    ] {
        assert!(invalid.parse::<FxDate>().is_err(), "{invalid}");
    }
}

#[test]
fn split_preserves_total_sign_and_canonical_tie_order() {
    let shares = vec![
        Share::new("shipper-c", 1).unwrap(),
        Share::new("shipper-a", 1).unwrap(),
        Share::new("shipper-b", 1).unwrap(),
    ];
    for (total, expected) in [
        (10_000, [3_334, 3_333, 3_333]),
        (-10_000, [-3_334, -3_333, -3_333]),
        (0, [0, 0, 0]),
    ] {
        let receipt = split(Money::new(Ccy::Usd, total), &shares, &split_rule()).unwrap();
        let actual: Vec<_> = receipt
            .allocations
            .iter()
            .map(|a| a.amount.minor())
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(receipt.allocations[0].recipient, "shipper-a");
        assert_eq!(actual.iter().copied().sum::<i128>(), total);
        let mut permuted = shares.clone();
        permuted.reverse();
        assert_eq!(
            split(Money::new(Ccy::Usd, total), &permuted, &split_rule()).unwrap(),
            receipt
        );
    }
}

#[test]
fn split_signed_extremes_zero_weights_and_overflow_refuse_or_conserve() {
    let rule = split_rule();
    let shares = [
        Share::new("a", 1).unwrap(),
        Share::new("b", 0).unwrap(),
        Share::new("c", u128::MAX - 1).unwrap(),
    ];
    let result = split(Money::new(Ccy::Cad, i128::MIN), &shares, &rule).unwrap();
    assert_eq!(result.allocations[0].amount.minor(), -1);
    assert_eq!(result.allocations[1].amount.minor(), 0);
    assert_eq!(result.allocations[2].amount.minor(), i128::MIN + 1);
    for total in [i128::MIN, i128::MAX] {
        let result = split(
            Money::new(Ccy::Usd, total),
            &[Share::new("single", u128::MAX).unwrap()],
            &rule,
        )
        .unwrap();
        assert_eq!(result.allocations[0].amount.minor(), total);
    }
    let amount = Money::new(Ccy::Usd, 1);
    assert_eq!(split(amount, &[], &rule), Err(MoneyError::EmptyAllocation));
    assert_eq!(
        split(amount, &[Share::new("a", 0).unwrap()], &rule),
        Err(MoneyError::ZeroTotalWeight)
    );
    assert_eq!(
        split(
            amount,
            &[Share::new("a", 1).unwrap(), Share::new("a", 2).unwrap()],
            &rule
        ),
        Err(MoneyError::DuplicateRecipient)
    );
    assert_eq!(
        split(
            amount,
            &[
                Share::new("a", u128::MAX).unwrap(),
                Share::new("b", 1).unwrap()
            ],
            &rule
        ),
        Err(MoneyError::Overflow)
    );
    assert!(Share::new(" bad recipient", 1).is_err());
}

#[test]
fn seeded_splits_conserve_and_ignore_arrival_order() {
    let mut seed = 0x6d6f_6e65_795f_7370_u64;
    fn next(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }
    let rule = split_rule();
    for _ in 0..2_000 {
        let magnitude = (u128::from(next(&mut seed)) << 64) | u128::from(next(&mut seed));
        let total = magnitude as i128;
        let mut shares: Vec<_> = (0..5)
            .map(|i| {
                Share::new(format!("shipper-{i}"), u128::from(next(&mut seed) % 10_000)).unwrap()
            })
            .collect();
        shares[0].weight += 1;
        let amount = Money::new(Ccy::Usd, total);
        let first = split(amount, &shares, &rule).unwrap();
        let sum = first
            .allocations
            .iter()
            .try_fold(0_i128, |sum, a| sum.checked_add(a.amount.minor()))
            .unwrap();
        assert_eq!(sum, total);
        shares.rotate_left(2);
        assert_eq!(split(amount, &shares, &rule).unwrap(), first);
    }
}
