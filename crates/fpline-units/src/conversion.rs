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
    pub heating_value: Option<HeatingValueProvenance>,
    pub rounding_rule: RuleId,
    pub rounding_source: Source,
    pub rounding: ProductRounding,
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
    heating_value: Option<HeatingValueProvenance>,
    cap: EvidenceCap,
    aggregation: &'static str,
}

fn registered_source<'a, K: Kind>(
    quantity: &ExactQty<K>,
    registry: &'a Registry,
) -> Result<&'a BasisRow, UnitError> {
    let registered = registry.basis::<K>(quantity.basis())?;
    if registered != quantity.basis_row() {
        return Err(Refusal::BasisMismatch.into());
    }
    Ok(registered)
}

fn finish<K: Kind, S: Kind>(
    quantity: &ExactQty<S>,
    target: BasisRow,
    target_scale: u8,
    rule: &RoundingRule,
    inputs: ConversionInputs,
) -> Result<Conversion<K>, UnitError> {
    let factors: Vec<_> = inputs.factors.iter().map(|factor| factor.value).collect();
    let rounding = crate::rational::round_factor_product(
        quantity.mantissa(),
        quantity.scale(),
        &factors,
        target_scale,
        rule.mode(),
    )?;
    let source_scale = quantity.source_scale();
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
            heating_value: inputs.heating_value,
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

/// Change only a registered unit/Btu definition. Gas rebasing and GSV/NSV
/// transformations require their dedicated evidence-bearing operations.
pub fn convert_basis<K: Kind>(
    quantity: &ExactQty<K>,
    to: &BasisId,
    target_scale: u8,
    rounding: &RuleId,
    registry: &Registry,
) -> Result<Conversion<K>, UnitError> {
    let from = registered_source(quantity, registry)?;
    let target = registry.basis::<K>(to)?;
    let compatible = match (from.definition(), target.definition()) {
        (
            BasisDefinition::Energy { .. } | BasisDefinition::SiEnergy,
            BasisDefinition::Energy { .. } | BasisDefinition::SiEnergy,
        ) => true,
        (BasisDefinition::Gas(a), BasisDefinition::Gas(b)) => {
            a == b && (from.id() == target.id() || from.unit() != target.unit())
        }
        (BasisDefinition::Liquid(a), BasisDefinition::Liquid(b))
        | (BasisDefinition::VolumeDistance(a), BasisDefinition::VolumeDistance(b)) => a == b,
        (BasisDefinition::Duration, BasisDefinition::Duration)
        | (BasisDefinition::Power, BasisDefinition::Power)
        | (BasisDefinition::Length, BasisDefinition::Length) => true,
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
        quantity,
        target.clone(),
        target_scale,
        registry.rounding(rounding)?,
        ConversionInputs {
            factors,
            claims: vec![],
            heating_value: None,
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
    let from_row = registered_source(quantity, registry)?;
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
        quantity,
        to_row.clone(),
        target_scale,
        registry.rounding(rounding)?,
        ConversionInputs {
            factors,
            claims,
            heating_value: None,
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

/// The basis and origin asserted by the Claim that supplied the applied factor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeatingValueProvenance {
    pub claim: ClaimId,
    pub hv_basis: HvBasis,
    pub origin: HeatingValueOrigin,
    pub source: Source,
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
    let BasisDefinition::Gas(gas) = registered_source(volume, registry)?.definition() else {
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
        volume,
        target.clone(),
        target_scale,
        registry.rounding(rounding)?,
        ConversionInputs {
            factors,
            claims: vec![heating.id.clone()],
            heating_value: Some(HeatingValueProvenance {
                claim: heating.id.clone(),
                hv_basis: heating.hv_basis,
                origin: heating.origin,
                source: heating.source.clone(),
            }),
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
    let from = registered_source(gross, registry)?;
    let target = registry.basis::<LiquidVolume>(to)?;
    let permitted = matches!(
        (from.definition(), target.definition()),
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
        factor("source volume unit to m3", from.si_factor()?, from.source()),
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
        gross,
        target.clone(),
        target_scale,
        registry.rounding(rounding)?,
        ConversionInputs {
            factors,
            claims: vec![sediment_water.id.clone()],
            heating_value: None,
            cap: EvidenceCap::RequiresClaimAdmission,
            aggregation: "gross to net standard volume",
        },
    )
}
