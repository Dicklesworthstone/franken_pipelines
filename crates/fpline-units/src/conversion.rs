//! Explicit, source-bearing conversions. These are arithmetic receipts, not
//! admitted authority Claims; downstream claim admission remains mandatory.
use crate::*;
use fpline_core::{BasisId, ClaimId, MeterId, RuleId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceCap {
    ExactDefinition,
    ModelledUncalibrated,
    RequiresClaimAdmission,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Factor {
    pub name: &'static str,
    pub value: Rational,
    pub source: Source,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConversionReceipt {
    pub factors: Vec<Factor>,
    pub claims: Vec<ClaimId>,
    pub rounding_rule: RuleId,
    pub rounding_source: Source,
    pub rounding: RoundedInteger,
    pub source_scale: u8,
    pub target_scale: u8,
    pub cap: EvidenceCap,
    pub aggregation: &'static str,
}
impl ClassifiedOutput for ConversionReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Conversion<K: Kind> {
    pub quantity: ExactQty<K>,
    pub receipt: ConversionReceipt,
}

struct ConversionInputs {
    factors: Vec<Factor>,
    claims: Vec<ClaimId>,
    cap: EvidenceCap,
    aggregation: &'static str,
}
fn finish<K: Kind>(
    amount: Rational,
    source_scale: u8,
    target: BasisRow,
    target_scale: u8,
    rule: &RoundingRule,
    inputs: ConversionInputs,
) -> Result<Conversion<K>, UnitError> {
    let rounding = amount.round_scaled(target_scale, rule.mode())?;
    Ok(Conversion {
        quantity: ExactQty::from_row(
            rounding.value,
            target_scale,
            source_scale,
            target_scale,
            target,
        )?,
        receipt: ConversionReceipt {
            factors: inputs.factors,
            claims: inputs.claims,
            rounding_rule: rule.id().clone(),
            rounding_source: rule.source().clone(),
            rounding,
            source_scale,
            target_scale,
            cap: inputs.cap,
            aggregation: inputs.aggregation,
        },
    })
}
fn factor(name: &'static str, value: Rational, source: &Source) -> Factor {
    Factor {
        name,
        value,
        source: source.clone(),
    }
}
fn product(initial: Rational, factors: &[Factor]) -> Result<Rational, UnitError> {
    factors
        .iter()
        .try_fold(initial, |value, factor| value.checked_mul(factor.value))
}

/// Change only a registered unit/Btu definition. Gas rebasing and GSV/NSV
/// transformations require their dedicated evidence-bearing operations.
pub fn convert_basis<K: Kind>(
    quantity: &ExactQty<K>,
    to: &BasisId,
    target_scale: u8,
    rounding: &RuleId,
    registry: &Registry,
) -> Result<Conversion<K>, UnitError> {
    let from = quantity.basis_row();
    let target = registry.basis::<K>(to)?;
    let compatible = match (from.definition(), target.definition()) {
        (
            BasisDefinition::Energy { .. } | BasisDefinition::SiEnergy,
            BasisDefinition::Energy { .. } | BasisDefinition::SiEnergy,
        ) => true,
        (BasisDefinition::Liquid(a), BasisDefinition::Liquid(b))
        | (BasisDefinition::VolumeDistance(a), BasisDefinition::VolumeDistance(b)) => a == b,
        (a, b) => a == b && from.id() == target.id(),
    };
    if !compatible {
        return Err(Refusal::BasisMismatch.into());
    }
    let factors = vec![
        factor("source unit to SI", from.si_factor()?, from.source()),
        factor(
            "SI to target unit",
            Rational::ONE.checked_div(target.si_factor()?)?,
            target.source(),
        ),
    ];
    finish(
        product(quantity.as_rational()?, &factors)?,
        quantity.source_scale(),
        target.clone(),
        target_scale,
        registry.rounding(rounding)?,
        ConversionInputs {
            factors,
            claims: vec![],
            cap: EvidenceCap::ExactDefinition,
            aggregation: "single quantity",
        },
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EosModel {
    Gerg2008,
    Aga8Detail,
    PengRobinson,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EosClaim {
    pub id: ClaimId,
    pub from: BasisId,
    pub to: BasisId,
    pub meter: MeterId,
    pub period: Period,
    pub model: EosModel,
    pub z_from: Rational,
    pub z_to: Rational,
    pub source: Source,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Compressibility {
    Ideal,
    Claim(Box<EosClaim>),
}

#[derive(Clone, Copy, Debug)]
pub struct MeasurementContext<'a> {
    pub meter: &'a MeterId,
    pub period: Period,
}

pub fn rebase_gas(
    quantity: &ExactQty<GasVolume>,
    to: &BasisId,
    context: MeasurementContext<'_>,
    compressibility: &Compressibility,
    target_scale: u8,
    rounding: &RuleId,
    registry: &Registry,
) -> Result<Conversion<GasVolume>, UnitError> {
    let from_row = quantity.basis_row();
    let to_row = registry.basis::<GasVolume>(to)?;
    let (BasisDefinition::Gas(from), BasisDefinition::Gas(target)) =
        (from_row.definition(), to_row.definition())
    else {
        return Err(Refusal::BasisMismatch.into());
    };
    if from.water != target.water {
        return Err(Refusal::HeatingValueOrEosMismatch.into());
    }
    let mut factors = vec![
        factor(
            "source volume unit to m3",
            from_row.si_factor()?,
            from_row.source(),
        ),
        factor(
            "source absolute pressure",
            from.pressure.pascals(),
            &from.source,
        ),
        factor(
            "inverse target absolute pressure",
            Rational::ONE.checked_div(target.pressure.pascals())?,
            &target.source,
        ),
        factor(
            "target absolute temperature",
            target.temperature.as_kelvin(),
            &target.source,
        ),
        factor(
            "inverse source absolute temperature",
            Rational::ONE.checked_div(from.temperature.as_kelvin())?,
            &from.source,
        ),
    ];
    let (claims, cap) = match compressibility {
        Compressibility::Ideal => (vec![], EvidenceCap::ModelledUncalibrated),
        Compressibility::Claim(claim) => {
            if &claim.from != quantity.basis()
                || &claim.to != to
                || &claim.meter != context.meter
                || claim.period != context.period
                || claim.model == EosModel::PengRobinson
                || !claim.z_from.is_positive()
                || !claim.z_to.is_positive()
            {
                return Err(Refusal::HeatingValueOrEosMismatch.into());
            }
            factors.push(factor("target compressibility", claim.z_to, &claim.source));
            factors.push(factor(
                "inverse source compressibility",
                Rational::ONE.checked_div(claim.z_from)?,
                &claim.source,
            ));
            (vec![claim.id.clone()], EvidenceCap::RequiresClaimAdmission)
        }
    };
    factors.push(factor(
        "m3 to target volume unit",
        Rational::ONE.checked_div(to_row.si_factor()?)?,
        to_row.source(),
    ));
    finish(
        product(quantity.as_rational()?, &factors)?,
        quantity.source_scale(),
        to_row.clone(),
        target_scale,
        registry.rounding(rounding)?,
        ConversionInputs {
            factors,
            claims,
            cap,
            aggregation: "fixed gas amount",
        },
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeatingValueOrigin {
    Reported,
    Gpa2172,
    Iso6976,
    ReportingConvention,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeatingValueClaim {
    pub id: ClaimId,
    pub gas_basis: BasisId,
    pub energy_basis: BasisId,
    pub meter: MeterId,
    pub period: Period,
    pub water: WaterBasis,
    pub hv_basis: HvBasis,
    /// Energy in the energy row's unit per volume in the gas row's unit.
    pub energy_per_volume: Rational,
    pub origin: HeatingValueOrigin,
    pub source: Source,
}

/// There is no constant-only gas-volume-to-energy API.
///
/// ```compile_fail
/// use fpline_units::{ExactQty, GasVolume};
/// fn convert(v: ExactQty<GasVolume>) { fpline_units::mcf_to_dth(v); }
/// ```
pub fn energy_from_volume(
    volume: &ExactQty<GasVolume>,
    heating: Option<&HeatingValueClaim>,
    meter: &MeterId,
    period: Period,
    target_scale: u8,
    rounding: &RuleId,
    registry: &Registry,
) -> Result<Conversion<EnergyKind>, UnitError> {
    let heating = heating.ok_or(Refusal::HeatingValueOrEosMismatch)?;
    let BasisDefinition::Gas(gas) = volume.basis_row().definition() else {
        return Err(Refusal::HeatingValueOrEosMismatch.into());
    };
    if &heating.gas_basis != volume.basis()
        || &heating.meter != meter
        || heating.period != period
        || heating.water != gas.water
        || !heating.energy_per_volume.is_positive()
    {
        return Err(Refusal::HeatingValueOrEosMismatch.into());
    }
    let target = registry.basis::<EnergyKind>(&heating.energy_basis)?;
    let factors = vec![factor(
        "heating value Claim",
        heating.energy_per_volume,
        &heating.source,
    )];
    finish(
        product(volume.as_rational()?, &factors)?,
        volume.source_scale(),
        target.clone(),
        target_scale,
        registry.rounding(rounding)?,
        ConversionInputs {
            factors,
            claims: vec![heating.id.clone()],
            cap: EvidenceCap::RequiresClaimAdmission,
            aggregation: "matching meter and period",
        },
    )
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SedimentWaterClaim {
    pub id: ClaimId,
    pub gross_basis: BasisId,
    pub fraction: Rational,
    pub source: Source,
}
pub fn net_liquid_volume(
    gross: &ExactQty<LiquidVolume>,
    to: &BasisId,
    sediment_water: &SedimentWaterClaim,
    target_scale: u8,
    rounding: &RuleId,
    registry: &Registry,
) -> Result<Conversion<LiquidVolume>, UnitError> {
    let target = registry.basis::<LiquidVolume>(to)?;
    let permitted = matches!(
        (gross.basis_row().definition(), target.definition()),
        (
            BasisDefinition::Liquid(LiqBasis::Gsv60F),
            BasisDefinition::Liquid(LiqBasis::Nsv60F)
        ) | (
            BasisDefinition::Liquid(LiqBasis::Gsv15C),
            BasisDefinition::Liquid(LiqBasis::Nsv15C)
        )
    );
    if !permitted || &sediment_water.gross_basis != gross.basis() {
        return Err(Refusal::BasisMismatch.into());
    }
    if sediment_water.fraction.numerator() < 0
        || sediment_water.fraction.numerator().unsigned_abs()
            > sediment_water.fraction.denominator()
    {
        return Err(UnitError::Invalid("sediment and water fraction"));
    }
    let factors = vec![
        factor(
            "source volume unit to m3",
            gross.basis_row().si_factor()?,
            gross.basis_row().source(),
        ),
        factor(
            "one minus sediment and water",
            Rational::ONE.checked_sub(sediment_water.fraction)?,
            &sediment_water.source,
        ),
        factor(
            "m3 to target volume unit",
            Rational::ONE.checked_div(target.si_factor()?)?,
            target.source(),
        ),
    ];
    finish(
        product(gross.as_rational()?, &factors)?,
        gross.source_scale(),
        target.clone(),
        target_scale,
        registry.rounding(rounding)?,
        ConversionInputs {
            factors,
            claims: vec![sediment_water.id.clone()],
            cap: EvidenceCap::RequiresClaimAdmission,
            aggregation: "gross to net standard volume",
        },
    )
}
