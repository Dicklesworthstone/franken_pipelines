//! KA-SUB-08. Both entry points run the same checked adapters on neutral bytes.
use fpline_core::hash::hash;
use fpline_formats::qty::{self, QtyParts};
use fpline_money::fa::{FaAmount, FaSnapshot};
use fpline_money::{CadMoney, Money, MoneyError, UsdMoney};
use fpline_units::{
    EnergyKind, ExactQty, FractionKind, GasVolume, LiquidVolume, Registry, UnitError,
};
use std::path::Path;

pub const SHUFFLE_SEED: u64 = 0x3814_0000_0000_2026;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub name: &'static str,
    pub digest: String,
    pub expected: String,
    pub observed: String,
    pub refusal: Option<(&'static str, &'static str)>,
}

#[derive(Clone, Copy)]
enum Adapter {
    Dth,
    Mcf,
    Barrel,
    Fraction,
    Currency,
}

struct Case {
    name: &'static str,
    bytes: Vec<u8>,
    adapter: Adapter,
    expected: String,
    refusal: Option<(&'static str, &'static str)>,
}

fn values(parts: &QtyParts, bytes: &[u8]) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}",
        parts.mantissa,
        parts.scale,
        parts.source_scale,
        parts.reporting_scale,
        parts.kind,
        parts.basis,
        parts.currency.as_deref().unwrap_or("-"),
        hash(bytes).to_hex()
    )
}

fn unit_error(error: UnitError) -> String {
    format!(
        "{}|exit={}",
        error.code().unwrap_or("unexpected_unit_error"),
        error.exit_code()
    )
}

fn currency(bytes: &[u8]) -> String {
    let money = match Money::decode(bytes) {
        Ok(m) => m,
        Err(e) => return format!("{e:?}|exit={}", e.exit_code()),
    };
    let mut result = values(&money.to_parts(), &money.encode().unwrap());
    for snapshot in [
        FaSnapshot::Historical,
        FaSnapshot::Comparison,
        FaSnapshot::ResourceUnits,
    ] {
        let mapping = money.to_fa_mapping_at(snapshot);
        let encoded = mapping.amount.encode();
        let restored = FaAmount::decode(&encoded).unwrap();
        let other = if snapshot == FaSnapshot::Historical {
            FaSnapshot::Comparison
        } else {
            FaSnapshot::Historical
        };
        if restored != mapping.amount
            || Money::from_fa_mapping_at(mapping.clone(), other) != Err(MoneyError::WrongFaSnapshot)
            || Money::from_fa_mapping_at(mapping.clone(), snapshot)
                .and_then(Money::encode)
                .as_deref()
                != Ok(bytes)
        {
            return format!("FA precision or revision mismatch for {snapshot:?}");
        }
        result.push_str(&format!(
            "|{}:{}:{}",
            mapping.table_revision,
            mapping.unit_version,
            hash(&encoded).to_hex()
        ));
    }
    result
}

impl Case {
    fn measure(&self, reg: &Registry) -> Outcome {
        macro_rules! physical {
            ($kind:ty) => {
                ExactQty::<$kind>::decode(&self.bytes, reg)
                    .map(|q| values(&q.to_parts(), &q.encode().unwrap()))
                    .unwrap_or_else(unit_error)
            };
        }
        let observed = match self.adapter {
            Adapter::Dth => physical!(EnergyKind),
            Adapter::Mcf => physical!(GasVolume),
            Adapter::Barrel => physical!(LiquidVolume),
            Adapter::Fraction => physical!(FractionKind),
            Adapter::Currency => currency(&self.bytes),
        };
        Outcome {
            name: self.name,
            digest: hash(&self.bytes).to_hex(),
            expected: self.expected.clone(),
            observed,
            refusal: self.refusal,
        }
    }
}

fn cases(root: &Path) -> Vec<Case> {
    use Adapter::{Barrel, Currency, Dth, Fraction, Mcf};
    let fixture = |name: &str| {
        std::fs::read(
            root.join("fixtures/golden/formats/fmt-qty-1/v1")
                .join(format!("{name}.bin")),
        )
        .unwrap()
    };
    let mut out = Vec::new();
    for (name, adapter, mantissa, scale, source, report, kind, basis) in [
        ("dth", Dth, 1_234_567, 3, 3, 3, "energy", "BTU-IT"),
        (
            "mcf",
            Mcf,
            1_234_567,
            3,
            6,
            3,
            "std_gas_volume",
            "BASE-US-1473-60F-DRY",
        ),
        (
            "bbl",
            Barrel,
            12_345,
            2,
            4,
            2,
            "liq_volume",
            "BASE-BBL-60F-GSV",
        ),
        ("min", Dth, i128::MIN, 3, 3, 3, "energy", "BTU-IT"),
        ("max", Dth, i128::MAX, 3, 3, 3, "energy", "BTU-IT"),
        ("negative", Dth, -1, 3, 3, 3, "energy", "BTU-IT"),
        ("precision2", Dth, 150, 2, 2, 3, "energy", "BTU-IT"),
        ("precision3", Dth, 1_500, 3, 3, 3, "energy", "BTU-IT"),
        ("usd", Currency, -500, 2, 2, 2, "money", "USD"),
        ("cad", Currency, 12_345, 2, 2, 2, "money", "CAD"),
        ("usd_precision", Currency, -123_400, 4, 6, 2, "money", "USD"),
        ("cad_large", Currency, 100_000_001, 2, 2, 2, "money", "CAD"),
    ] {
        let parts = QtyParts {
            mantissa,
            scale,
            source_scale: source,
            reporting_scale: report,
            kind: kind.into(),
            basis: basis.into(),
            currency: (kind == "money").then(|| basis.into()),
        };
        let bytes = match name {
            "usd_precision" | "cad_large" => qty::encode(&parts).unwrap(),
            _ => fixture(name),
        };
        assert_eq!(qty::decode(&bytes).unwrap(), parts, "neutral {name}");
        let mut expected = values(&parts, &bytes);
        if kind == "money" {
            // FA amount is the registered u32 unit followed by signed i128 minor units.
            let unit = if basis == "USD" { 0u32 } else { 5u32 };
            let minor = if name == "usd_precision" {
                -1_234
            } else {
                mantissa
            };
            let mut amount = unit.to_le_bytes().to_vec();
            amount.extend_from_slice(&minor.to_le_bytes());
            for rev in [
                "b91345bc593669140b3b748cac98781b3ece8c92",
                "e60659d632b92307f7bec163d1999747f9ada9c2",
                "ce3876a604f67097462d2507543e6fcb358d7468",
            ] {
                expected.push_str(&format!("|{rev}:0:{}", hash(&amount).to_hex()));
            }
        }
        out.push(Case {
            name,
            bytes,
            adapter,
            expected,
            refusal: None,
        });
    }

    // Every planted record first passes the neutral codec. A scale of 39 is a
    // separate *structural* check, so use an in-range sub-cent value here.
    let energy = qty::decode(&fixture("dth")).unwrap();
    let usd = qty::decode(&fixture("usd")).unwrap();
    let mut negative = |name, adapter, parts: QtyParts, reason: &str, refusal| {
        let bytes = qty::encode(&parts).unwrap();
        assert_eq!(qty::decode(&bytes).unwrap(), parts);
        out.push(Case {
            name,
            adapter,
            bytes,
            expected: format!("{reason}|exit=3"),
            refusal,
        });
    };
    let mismatch = Some(("FPLINE-REF-180", "BasisMismatch"));
    let unknown = Some(("FPLINE-REF-184", "UndeclaredUnit"));
    negative(
        "wrong_kind",
        Mcf,
        energy.clone(),
        "FPLINE-REF-180",
        mismatch,
    );
    negative(
        "wrong_basis",
        Dth,
        QtyParts {
            basis: "BASE-US-1473-60F-DRY".into(),
            ..energy.clone()
        },
        "FPLINE-REF-180",
        mismatch,
    );
    negative(
        "unknown_basis",
        Dth,
        QtyParts {
            basis: "BASE-UNKNOWN".into(),
            ..energy.clone()
        },
        "FPLINE-REF-184",
        unknown,
    );
    negative(
        "physical_currency",
        Dth,
        QtyParts {
            currency: Some("USD".into()),
            ..energy.clone()
        },
        "FPLINE-REF-180",
        mismatch,
    );
    negative(
        "fraction",
        Fraction,
        qty::decode(&fixture("fraction")).unwrap(),
        "FPLINE-REF-184",
        unknown,
    );
    negative(
        "money_kind",
        Currency,
        energy,
        r#"Invalid("money kind")"#,
        None,
    );
    negative(
        "money_basis",
        Currency,
        QtyParts {
            basis: "CAD".into(),
            ..usd.clone()
        },
        r#"Invalid("money currency basis")"#,
        None,
    );
    negative(
        "missing_currency",
        Currency,
        QtyParts {
            currency: None,
            ..usd.clone()
        },
        r#"Invalid("missing currency")"#,
        None,
    );
    negative(
        "unsupported_currency",
        Currency,
        QtyParts {
            currency: Some("EUR".into()),
            basis: "EUR".into(),
            ..usd.clone()
        },
        r#"UnsupportedCurrency("EUR")"#,
        None,
    );
    negative(
        "fractional_cent",
        Currency,
        QtyParts {
            mantissa: -501,
            scale: 3,
            ..usd
        },
        "PrecisionLoss",
        None,
    );
    out
}

pub fn matrix(root: &Path, reg: &Registry) -> (Vec<(Outcome, std::time::Duration)>, bool) {
    let inputs = cases(root);
    let rows: Vec<_> = inputs
        .iter()
        .map(|case| {
            let started = std::time::Instant::now();
            (case.measure(reg), started.elapsed())
        })
        .collect();
    let mut order: Vec<_> = (0..inputs.len()).collect();
    let mut state = SHUFFLE_SEED;
    for i in (1..order.len()).rev() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        order.swap(i, (state % (i as u64 + 1)) as usize);
    }
    assert!(!order.is_sorted());
    let invariant = order
        .into_iter()
        .all(|i| inputs[i].measure(reg) == rows[i].0);
    (rows, invariant)
}

// The only applicable implementation must be the universal one. If a mixed
// Add operator appears, the inferred argument becomes ambiguous at compile time.
// The gate collector also checks BD-015's real positive and E0308 compiler runs.
pub fn currency_types() -> bool {
    trait AdditionBoundary<T> {
        fn check() {}
    }
    impl<T> AdditionBoundary<()> for T {}
    struct Mixed;
    impl<T: std::ops::Add<CadMoney>> AdditionBoundary<Mixed> for T {}
    <UsdMoney as AdditionBoundary<_>>::check();
    (UsdMoney::new(100) + UsdMoney::new(50)) == Ok(UsdMoney::new(150))
        && (CadMoney::new(100) + CadMoney::new(50)) == Ok(CadMoney::new(150))
}

/// KA-SUB-02 refuses to compare raw numeric readings in dissimilar units.
/// Only the caller can authorize a conversion. The tolerance is in psia.
pub fn compare_pressure(
    measured: (fpline_units::PressureUnit, fpline_units::Rational),
    oracle: (fpline_units::PressureUnit, fpline_units::Rational),
    registry: &fpline_registry::Registry,
    tolerance_id: &str,
) -> Result<bool, UnitError> {
    use fpline_units::{PressureUnit, Rational, Refusal};
    if measured.0 != oracle.0 || measured.0 != PressureUnit::Psi {
        return Err(Refusal::BasisMismatch.into());
    }
    let row = registry
        .tolerance(tolerance_id)
        .map_err(|_| Refusal::ToleranceUnregistered)?;
    if row.kind != fpline_registry::ToleranceKind::Absolute || tolerance_id != "TOL-KA-SUB-02" {
        return Err(Refusal::ToleranceUnregistered.into());
    }
    let bound = Rational::new(row.value.numerator(), row.value.denominator())?;
    let delta = measured.1.checked_sub(oracle.1)?;
    let magnitude = if delta.numerator() < 0 {
        delta.checked_neg()?
    } else {
        delta
    };
    Ok(!magnitude.checked_sub(bound)?.is_positive())
}
