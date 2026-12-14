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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConversionDisposition {
    Quantity,
    ReportingOnly,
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
    pub disposition: ConversionDisposition,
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

/// An unrounded calculation for inspection. Authority quantities still need
/// the registered scale and rounding rule used by `convert_basis` or `rebase_gas`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExactBasisCalculation {
    pub value: Rational,
    pub multiplier: Rational,
    pub factors: Vec<Factor>,
    pub cap: EvidenceCap,
}
impl ClassifiedOutput for ExactBasisCalculation {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BasisOperation {
    Convert,
    IdealGasRebase,
}

/// Provenance for an unrounded conversion, before any wire encoding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InspectionSource {
    Definition(&'static str),
    Constant { id: &'static str, reference: &'static str },
    Registered(Source),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InspectionFactor {
    pub name: &'static str,
    pub value: Rational,
    pub source: InspectionSource,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConversionInspection {
    pub kind: KindId,
    pub result: Rational,
    pub multiplier: Rational,
    pub factors: Vec<InspectionFactor>,
    pub cap: EvidenceCap,
    pub assumed: bool,
}

impl ClassifiedOutput for ConversionInspection {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

// The unqualified command retains its historical IT energy convention and
// same-base volume acknowledgement. Use the very rows exposed by basis list.
fn scale(symbol: &str, rows: &[constants::Constant]) -> Result<(KindId, Rational, InspectionSource), UnitError> {
    let definition = |kind, value, reference| {
        Ok((kind, value, InspectionSource::Definition(reference)))
    };
    let (kind, id) = match symbol {
        "psig" | "kPag" => return Err(Refusal::GaugeAbsoluteAmbiguity.into()),
        "psia" => (KindId::Pressure, "CONST-PSI-PA"),
        "kPa" => {
            return definition(
                KindId::Pressure,
                PressureUnit::Kilopascal.pascals_per_unit(),
                "SI kilo prefix, Pa",
            );
        }
        _ => {
            let unit = Unit::parse(symbol)?;
            let id = match unit {
                Unit::Dth | Unit::Mmbtu => "CONST-DTH-IT-GJ",
                Unit::Hour => "CONST-HOUR-S",
                Unit::MechanicalHorsepower => "CONST-HP-MECHANICAL-W",
                Unit::Mile => "CONST-MILE-M",
                Unit::Mcf => "CONST-MCF-M3",
                Unit::Barrel => "CONST-BARREL-M3",
                Unit::ThousandCubicMetres => {
                    return definition(
                        unit.kind(),
                        Rational::from_integer(1000),
                        "10^3 cubic metres",
                    );
                }
                _ => return definition(unit.kind(), Rational::ONE, unit.symbol()),
            };
            (unit.kind(), id)
        }
    };
    let row = rows
        .iter()
        .find(|r| r.id == id)
        .ok_or(Refusal::UndeclaredUnit)?;
    Ok((kind, row.value, InspectionSource::Constant { id: row.id, reference: row.source }))
}

/// Inspect the standard, unrounded conversion using cited definitions.
pub fn inspect_conversion(value: Rational, from: &str, to: &str, same: bool) -> Result<ConversionInspection, UnitError> {
    let rows = constants::all();
    let (kind, source, a) = scale(from, &rows)?;
    let (target_kind, target, b) = scale(to, &rows)?;
    if matches!(
        (kind, target_kind),
        (KindId::GasVolume, KindId::Energy) | (KindId::Energy, KindId::GasVolume)
    ) {
        return Err(Refusal::HeatingValueOrEosMismatch.into());
    }
    let assumed = matches!(kind, KindId::GasVolume | KindId::LiquidVolume) && from != to;
    if kind != target_kind || (assumed && !same) {
        return Err(Refusal::BasisMismatch.into());
    }
    value.validate(kind)?;
    let multiplier = source.checked_div(target)?;
    Ok(ConversionInspection {
        kind,
        result: value.checked_mul(multiplier)?,
        multiplier,
        assumed,
        factors: vec![
            InspectionFactor { name: "source to common unit", value: source, source: a },
            InspectionFactor {
                name: "common unit to target",
                value: Rational::ONE.checked_div(target)?,
                source: b,
            },
        ],
        cap: EvidenceCap::ExactDefinition,
    })
}

/// Resolve both operator-selected bases and preserve every registered citation.
pub fn inspect_registered_conversion(
    registry: &Registry,
    value: Rational,
    from: &str,
    to: &str,
    a: &str,
    b: &str,
    ideal: bool,
) -> Result<ConversionInspection, UnitError> {
    let basis = |s| BasisId::parse(s).map_err(|_| Refusal::UndeclaredUnit);
    if matches!(from, "psig" | "kPag") || matches!(to, "psig" | "kPag") {
        return Err(Refusal::GaugeAbsoluteAmbiguity.into());
    }
    let unit = Unit::parse(from)?;
    let operation = if ideal {
        BasisOperation::IdealGasRebase
    } else {
        BasisOperation::Convert
    };
    let calc = calculate_basis_change(
        value,
        (unit, &basis(a)?),
        (Unit::parse(to)?, &basis(b)?),
        operation,
        registry,
    )?;
    Ok(ConversionInspection {
        kind: unit.kind(),
        result: calc.value,
        multiplier: calc.multiplier,
        assumed: false,
        factors: calc.factors.into_iter().map(|f| InspectionFactor {
            name: f.name, value: f.value, source: InspectionSource::Registered(f.source),
        }).collect(),
        cap: calc.cap,
    })
}

/// Resolve both symbols against the owner's registry before doing arithmetic.
/// An explicit ideal-gas operation can never supply a measured EOS claim.
pub fn calculate_basis_change(
    value: Rational,
    from: (Unit, &BasisId),
    to: (Unit, &BasisId),
    operation: BasisOperation,
    registry: &Registry,
) -> Result<ExactBasisCalculation, UnitError> {
    let source = registry.basis_for(from.0.kind(), from.1)?;
    let target = registry.basis_for(to.0.kind(), to.1)?;
    if source.unit() != from.0 || target.unit() != to.0 {
        return Err(Refusal::BasisMismatch.into());
    }
    if matches!((from.0.kind(), to.0.kind()),
        (KindId::GasVolume, KindId::Energy) | (KindId::Energy, KindId::GasVolume)) {
        return Err(Refusal::HeatingValueOrEosMismatch.into());
    }
    if from.0.kind() != to.0.kind() {
        return Err(Refusal::BasisMismatch.into());
    }
    value.validate(from.0.kind())?;
    let inputs = match operation {
        BasisOperation::Convert => basis_inputs(source, target, false)?,
        BasisOperation::IdealGasRebase => gas_inputs(source, target, None)?,
    };
    let multiplier = rational::exact_factor_product(inputs.factors.iter().map(|f| f.value))?;
    let result = value.checked_mul(multiplier)?;
    result.validate(to.0.kind())?;
    Ok(ExactBasisCalculation { value: result, multiplier, factors: inputs.factors, cap: inputs.cap })
}

/// An energy amount quantized for a terminal report. Its presentation values
/// carry no exact-quantity capability.
///
/// ```compile_fail,E0308
/// use fpline_units::{convert_basis, BasisId, EnergyReport, Registry, RuleId};
/// fn convert_report(report: &EnergyReport, basis: &BasisId, rule: &RuleId, registry: &Registry) {
///     let _ = convert_basis(report, basis, 3, rule, registry);
/// }
/// ```
///
/// ```compile_fail,E0308
/// use fpline_units::{EnergyKind, EnergyReport, ExactQty};
/// fn add_report(quantity: &ExactQty<EnergyKind>, report: &EnergyReport) {
///     let _ = quantity.checked_add(report);
/// }
/// ```
///
/// ```compile_fail,E0599
/// use fpline_units::EnergyReport;
/// fn encode_report(report: &EnergyReport) {
///     let _ = report.encode();
/// }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnergyReport {
    basis: BasisId,
    unit: Unit,
    receipt: ConversionReceipt,
}
impl EnergyReport {
    pub const fn mantissa(&self) -> i128 {
        self.receipt.rounding.value
    }
    pub const fn scale(&self) -> u8 {
        self.receipt.target_scale
    }
    pub fn basis(&self) -> &BasisId {
        &self.basis
    }
    pub const fn unit(&self) -> Unit {
        self.unit
    }
    pub const fn receipt(&self) -> &ConversionReceipt {
        &self.receipt
    }
}

struct ConversionInputs {
    factors: Vec<Factor>,
    claims: Vec<ClaimId>,
    heating_value: Option<HeatingValueProvenance>,
    cap: EvidenceCap,
    aggregation: &'static str,
    check_round_trip: bool,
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
    let receipt = conversion_receipt(
        quantity, target_scale, rule, inputs, ConversionDisposition::Quantity,
    )?;
    Ok(Conversion {
        quantity: ExactQty::from_row(
            receipt.rounding.value, target_scale, receipt.source_scale, target_scale, target,
        )?,
        receipt,
    })
}

fn reverse_precision_error(error: UnitError) -> UnitError {
    match error {
        UnitError::Overflow => UnitError::LossyReportingScale,
        other => other,
    }
}

fn conversion_receipt<S: Kind>(
    quantity: &ExactQty<S>,
    target_scale: u8,
    rule: &RoundingRule,
    inputs: ConversionInputs,
    disposition: ConversionDisposition,
) -> Result<ConversionReceipt, UnitError> {
    let factors: Vec<_> = inputs.factors.iter().map(|factor| factor.value).collect();
    let rounding = crate::rational::round_factor_product(
        quantity.mantissa(),
        quantity.scale(),
        &factors,
        target_scale,
        rule.mode(),
    )?;
    let source_scale = quantity.source_scale();
    if inputs.check_round_trip {
        // The reverse API forms reciprocal factors before combining them.
        factors.iter().try_for_each(|factor| Rational::ONE.checked_div(*factor).map(|_| ()))
            .map_err(reverse_precision_error)?;
    }
    if inputs.check_round_trip && !rounding.is_exact() {
        let restored = rational::round_inverse_factor_product(
            rounding.value, target_scale, &factors, quantity.scale(), rule.mode(),
        ).map_err(reverse_precision_error)?;
        let source_quantum = rational::decimal_factor(
            quantity.scale() - quantity.scale().min(source_scale),
        )?;
        if restored.value.abs_diff(quantity.mantissa()) > source_quantum {
            return Err(UnitError::LossyReportingScale);
        }
        // The public reverse also checks its return leg. Reproduce the same
        // target integer so the two rounded values form a stable pair.
        if restored.value != quantity.mantissa()
            && rational::round_factor_product(
                restored.value, quantity.scale(), &factors, target_scale, rule.mode(),
            ).map_err(reverse_precision_error)?.value != rounding.value
        {
            return Err(UnitError::LossyReportingScale);
        }
    }
    Ok(ConversionReceipt {
        factors: inputs.factors,
        claims: inputs.claims,
        heating_value: inputs.heating_value,
        rounding_rule: rule.id().clone(),
        rounding_source: rule.source().clone(),
        rounding,
        source_scale,
        target_scale,
        cap: inputs.cap,
        disposition,
        aggregation: inputs.aggregation,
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
    let check_round_trip = matches!(
        K::ID,
        KindId::Energy | KindId::GasVolume | KindId::LiquidVolume | KindId::VolumeDistance
    );
    let (target, inputs) = basis_conversion(quantity, to, registry, check_round_trip)?;
    finish(quantity, target.clone(), target_scale, registry.rounding(rounding)?, inputs)
}

/// Convert energy directly into an explicitly quantized report. The receipt
/// records the single rounding and original source scale.
pub fn convert_basis_for_reporting(
    quantity: &ExactQty<EnergyKind>,
    to: &BasisId,
    target_scale: u8,
    rounding: &RuleId,
    registry: &Registry,
) -> Result<EnergyReport, UnitError> {
    let (target, mut inputs) = basis_conversion(quantity, to, registry, false)?;
    inputs.aggregation = "terminal energy report";
    let receipt = conversion_receipt(
        quantity, target_scale, registry.rounding(rounding)?, inputs, ConversionDisposition::ReportingOnly,
    )?;
    Ok(EnergyReport { basis: target.id().clone(), unit: target.unit(), receipt })
}

fn basis_conversion<'a, K: Kind>(
    quantity: &ExactQty<K>,
    to: &BasisId,
    registry: &'a Registry,
    check_round_trip: bool,
) -> Result<(&'a BasisRow, ConversionInputs), UnitError> {
    let from = registered_source(quantity, registry)?;
    let target = registry.basis::<K>(to)?;
    Ok((target, basis_inputs(from, target, check_round_trip)?))
}

fn basis_inputs(
    from: &BasisRow,
    target: &BasisRow,
    check_round_trip: bool,
) -> Result<ConversionInputs, UnitError> {
    let compatible = match (from.definition(), target.definition()) {
        (
            BasisDefinition::Energy { .. } | BasisDefinition::SiEnergy,
            BasisDefinition::Energy { .. } | BasisDefinition::SiEnergy,
        ) => true,
        (BasisDefinition::Gas(a), BasisDefinition::Gas(b)) => {
            a == b && (from.id() == target.id() || from.unit() != target.unit())
        }
        (BasisDefinition::Liquid(a), BasisDefinition::Liquid(b))
        | (BasisDefinition::VolumeDistance(a), BasisDefinition::VolumeDistance(b))
        | (BasisDefinition::Density(a), BasisDefinition::Density(b)) => a == b,
        (BasisDefinition::Duration, BasisDefinition::Duration)
        | (BasisDefinition::Power, BasisDefinition::Power)
        | (BasisDefinition::Length, BasisDefinition::Length)
        | (BasisDefinition::Mass, BasisDefinition::Mass) => true,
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
    Ok(ConversionInputs {
        factors,
        claims: vec![],
        heating_value: None,
        cap: EvidenceCap::ExactDefinition,
        aggregation: "single quantity",
        check_round_trip,
    })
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
    let evidence = match compressibility {
        Compressibility::Ideal => None,
        Compressibility::Claim(claim) => Some((claim.as_ref(), context)),
    };
    let inputs = gas_inputs(from_row, to_row, evidence)?;
    finish(quantity, to_row.clone(), target_scale, registry.rounding(rounding)?, inputs)
}

fn gas_inputs(
    from_row: &BasisRow,
    to_row: &BasisRow,
    evidence: Option<(&EosClaim, MeasurementContext<'_>)>,
) -> Result<ConversionInputs, UnitError> {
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
    let (claims, cap) = match evidence {
        None => (vec![], EvidenceCap::ModelledUncalibrated),
        Some((claim, context)) => {
            if &claim.from != from_row.id()
                || &claim.to != to_row.id()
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
    Ok(ConversionInputs {
        factors,
        claims,
        heating_value: None,
        cap,
        aggregation: "fixed gas amount",
        check_round_trip: true,
    })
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

fn validate_heating_value(
    volume: &ExactQty<GasVolume>,
    heating: &HeatingValueClaim,
    meter: &MeterId,
    period: Period,
    registry: &Registry,
) -> Result<(), UnitError> {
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
    Ok(())
}

impl From<&HeatingValueClaim> for HeatingValueProvenance {
    fn from(heating: &HeatingValueClaim) -> Self {
        Self {
            claim: heating.id.clone(),
            hv_basis: heating.hv_basis,
            origin: heating.origin,
            source: heating.source.clone(),
        }
    }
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
    validate_heating_value(volume, heating, meter, period, registry)?;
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
            heating_value: Some(heating.into()),
            cap: EvidenceCap::RequiresClaimAdmission,
            aggregation: "matching meter and period",
            check_round_trip: false,
        },
    )
}

#[derive(Clone, Copy, Debug)]
pub struct HourlyHeating<'a> {
    pub volume: &'a ExactQty<GasVolume>,
    pub period: Period,
    pub heating: &'a HeatingValueClaim,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HourlyEnergyTerm {
    pub period: Period,
    pub volume: ExactQty<GasVolume>,
    pub heating_value: HeatingValueProvenance,
    pub energy_per_volume: Rational,
    pub exact_energy: Rational,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HourlyEnergyConversion {
    pub quantity: ExactQty<EnergyKind>,
    pub meter: MeterId,
    pub period: Period,
    pub terms: Vec<HourlyEnergyTerm>,
    pub rule: RoundingRule,
    pub rounding: ProductRounding,
    pub cap: EvidenceCap,
}

/// Apply each matched hourly Claim to its corresponding measured volume.
/// Require contiguous physical hours over the supplied support and round the
/// total once. The result carries all hourly Claim evidence for admission.
pub fn energy_from_hourly_volumes(
    hours: &[HourlyHeating<'_>],
    context: MeasurementContext<'_>,
    target_scale: u8,
    rounding: &RuleId,
    registry: &Registry,
) -> Result<HourlyEnergyConversion, UnitError> {
    let first = hours.first().ok_or(Refusal::SupportMismatch)?;
    let target = registry.basis::<EnergyKind>(&first.heating.energy_basis)?;
    let rule = registry.rounding(rounding)?;
    let mut next_start = context.period.start();
    let mut total = Rational::ZERO;
    let mut source_scale = 0;
    let mut terms = Vec::new();
    for hour in hours {
        if hour.period.start() != next_start
            || hour.period.end().checked_sub(hour.period.start()) != Some(3600)
            || hour.period.end() > context.period.end()
        {
            return Err(Refusal::SupportMismatch.into());
        }
        let heating = hour.heating;
        validate_heating_value(hour.volume, heating, context.meter, hour.period, registry)?;
        if heating.energy_basis != *target.id() || heating.hv_basis != first.heating.hv_basis {
            return Err(Refusal::HeatingValueOrEosMismatch.into());
        }
        let exact_energy = hour.volume.as_rational()?.checked_mul(heating.energy_per_volume)?;
        total = total.checked_add(exact_energy)?;
        source_scale = source_scale.max(hour.volume.source_scale());
        terms.push(HourlyEnergyTerm {
            period: hour.period,
            volume: hour.volume.clone(),
            heating_value: heating.into(),
            energy_per_volume: heating.energy_per_volume,
            exact_energy,
        });
        next_start = hour.period.end();
    }
    if next_start != context.period.end() {
        return Err(Refusal::SupportMismatch.into());
    }
    let rounding = rational::round_factor_product(1, 0, &[total], target_scale, rule.mode())?;
    Ok(HourlyEnergyConversion {
        quantity: ExactQty::from_row(rounding.value, target_scale, source_scale, target_scale, target.clone())?,
        meter: context.meter.clone(),
        period: context.period,
        terms,
        rule: rule.clone(),
        rounding,
        cap: EvidenceCap::RequiresClaimAdmission,
    })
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
            check_round_trip: false,
        },
    )
}
