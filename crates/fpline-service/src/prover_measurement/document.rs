//! Explicit whole-period synthetic source profile, parsed only from captured
//! bytes. The source describes observations, never sealed simulator truth.
use super::*;
use fpline_core::{ClaimId, WorldId, hash::sha256_bytes};
use fpline_envelope::{JsonValue, json};
use fpline_prover::reconciliation::{FlowRole, IndependentErrorModel,
    MeasurementObservation, MeasurementOrigin, ObservationSpec, ReconciliationInput,
    ReconciliationSupport, StandardUncertainty};
use fpline_time::{CivilDate, Month, TimeInterval};
use fpline_units::{BasisDefinition, BasisId, BasisRow, BtuDef, EnergyKind, ExactQty,
    Registry as UnitRegistry, Source, Unit};

const SCHEMA: &str = "fpline.prover.synthetic-period/1";
const UNIT_CONSTANTS: &[u8] = include_bytes!("../../../fpline-units/src/constants.rs");
pub(super) fn parser_fingerprint() -> Digest {
    // Bind the retained admission to the actual interpretation implementation.
    // A future parser change must retain this decoder or explicitly refuse the
    // old pin; a descriptive marker cannot silently reinterpret old quantities.
    let mut implementation = Vec::new();
    for bytes in [include_bytes!("document.rs").as_slice(), UNIT_CONSTANTS,
        include_bytes!("../../../fpline-units/src/quantity.rs").as_slice(),
        include_bytes!("../../../fpline-units/src/registry.rs").as_slice()] {
        implementation.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        implementation.extend_from_slice(bytes);
    }
    hash(&implementation)
}

#[derive(Clone)]
pub(super) struct PeriodDocument {
    world: WorldId,
    pub system: ScopeId,
    pub period: String,
    interval: TimeInterval,
    pub vintage: u32,
    pub predecessor: Option<SourceSha256>,
    pub available: AvailabilityTime,
    independent: bool,
    flows: Vec<(FlowRole, ExactQty<EnergyKind>, Option<ExactQty<EnergyKind>>)>,
}
impl PeriodDocument {
    pub fn matches(&self, event: &Event) -> bool {
        self.world == event.scope.world && self.system == event.system && self.period == event.period
            && self.vintage == event.vintage && self.predecessor == event.predecessor
            && self.available == event.declared_available
    }
    pub fn world(&self) -> &WorldId { &self.world }
    pub fn input(&self, receipt: &ProverMeasurementReceipt, cut: QueryCut, anchor: Digest)
        -> Result<ReconciliationInput, ProverMeasurementError> {
        let support = ReconciliationSupport { world: self.world.clone(), system: self.system.clone(),
            period: self.interval, vintage: self.vintage, cut, anchor_digest: anchor };
        let source = Digest::from_bytes(*receipt.source_sha256.as_bytes());
        let observations = self.flows.iter().map(|(role, quantity, sigma)| {
            let claim = ClaimId::parse(&format!("clm_prover_{}_{}", receipt.source_sha256.to_hex(), *role as u8))
                .map_err(|_| invalid())?;
            MeasurementObservation::from_admitted(ObservationSpec {
                role: *role, claim, source, support: support.clone(), quantity: quantity.clone(),
                origin: MeasurementOrigin::SyntheticScenario, available: receipt.available,
                admitted_sequence: receipt.committed.seq,
                uncertainty: sigma.as_ref().map(|sigma| StandardUncertainty {
                    sigma: sigma.clone(), source, origin: MeasurementOrigin::SyntheticScenario,
                    available: receipt.available, admitted_sequence: receipt.committed.seq,
                }),
            }).map_err(Into::into)
        }).collect::<Result<Vec<_>, ProverMeasurementError>>()?;
        Ok(ReconciliationInput { independent_errors: self.independent.then(|| IndependentErrorModel {
            source, origin: MeasurementOrigin::SyntheticScenario, support: support.clone(),
            available: receipt.available, admitted_sequence: receipt.committed.seq,
        }), support, observations })
    }
}

fn invalid() -> ProverMeasurementError {
    ProverMeasurementError::Invalid("invalid explicit synthetic whole-period measurement source")
}
fn object(value: &JsonValue, count: usize) -> Result<(), ProverMeasurementError> {
    if matches!(value, JsonValue::Object(fields) if fields.len() == count) { Ok(()) } else { Err(invalid()) }
}
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, ProverMeasurementError> {
    value.get(key).ok_or_else(invalid)
}
fn text(value: &JsonValue) -> Result<&str, ProverMeasurementError> {
    value.as_str().filter(|value| value.len() <= 256).ok_or_else(invalid)
}
fn unsigned(value: &JsonValue) -> Result<u32, ProverMeasurementError> {
    let JsonValue::Number(raw) = value else { return Err(invalid()); };
    let value: u32 = raw.parse().map_err(|_| invalid())?;
    if value.to_string() != *raw { return Err(invalid()); } Ok(value)
}
fn signed(value: &JsonValue) -> Result<i64, ProverMeasurementError> {
    let JsonValue::Number(raw) = value else { return Err(invalid()); };
    let value: i64 = raw.parse().map_err(|_| invalid())?;
    if value.to_string() != *raw { return Err(invalid()); } Ok(value)
}
pub(super) fn availability(value: &JsonValue) -> Result<AvailabilityTime, ProverMeasurementError> {
    if value == &JsonValue::Null { return Ok(AvailabilityTime::Unknown); }
    let JsonValue::Array(bounds) = value else { return Err(invalid()); };
    if bounds.len() != 2 { return Err(invalid()); }
    SupportedTime::new(Instant::from_unix_seconds(signed(&bounds[0])?),
        Instant::from_unix_seconds(signed(&bounds[1])?))
        .map(AvailabilityTime::Supported).map_err(|_| invalid())
}

pub(super) fn period_interval(period: &str) -> Result<TimeInterval, ProverMeasurementError> {
    if period.len() != 7 || period.as_bytes()[4] != b'-' { return Err(invalid()); }
    let date: CivilDate = format!("{period}-01").parse().map_err(|_| invalid())?;
    let next = Month::new(date.year(), date.month()).and_then(|month| month.checked_add_months(1))
        .map_err(|_| invalid())?.start();
    TimeInterval::new(Instant::from_utc(date, 0, 0, 0).map_err(|_| invalid())?,
        Instant::from_utc(next, 0, 0, 0).map_err(|_| invalid())?).map_err(|_| invalid())
}

fn unit_registry() -> Result<UnitRegistry, ProverMeasurementError> {
    let basis = BasisId::parse("BTU-IT").map_err(|_| invalid())?;
    let row = BasisRow::new(basis, Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() },
        Source::new("compiled fpline-units/src/constants.rs::btu_it_joules", hash(UNIT_CONSTANTS))
            .map_err(|_| invalid())?).map_err(|_| invalid())?;
    UnitRegistry::new([row], []).map_err(|_| invalid())
}
fn quantity(value: &JsonValue, registry: &UnitRegistry) -> Result<ExactQty<EnergyKind>, ProverMeasurementError> {
    object(value, 2)?;
    let raw = text(field(value, "mantissa")?)?;
    let amount: i128 = raw.parse().map_err(|_| invalid())?;
    if amount.to_string() != raw { return Err(invalid()); }
    let scale = u8::try_from(unsigned(field(value, "scale")?)?).map_err(|_| invalid())?;
    ExactQty::new(amount, scale, scale, scale, BasisId::parse("BTU-IT").map_err(|_| invalid())?, registry)
        .map_err(|_| invalid())
}
fn role(value: &str) -> Result<FlowRole, ProverMeasurementError> {
    Ok(match value {
        "receipts" => FlowRole::Receipts, "deliveries" => FlowRole::Deliveries,
        "fuel" => FlowRole::Fuel, "flare_vent" => FlowRole::FlareVent, "shrink" => FlowRole::Shrink,
        "linepack_change" => FlowRole::LinepackChange, "storage_change" => FlowRole::StorageChange,
        _ => return Err(invalid()),
    })
}

pub(super) fn parse(bytes: &[u8], source: SourceSha256) -> Result<PeriodDocument, ProverMeasurementError> {
    if bytes.is_empty() || bytes.len() > MAX_SOURCE_BYTES || source.as_bytes() != &sha256_bytes(bytes) {
        return Err(invalid());
    }
    let value = json::parse(bytes).map_err(|_| invalid())?;
    object(&value, 13)?;
    if text(field(&value, "schema")?)? != SCHEMA
        || text(field(&value, "origin")?)? != "synthetic_scenario"
        || text(field(&value, "period_basis")?)? != "utc_calendar_month"
        || text(field(&value, "unit")?)? != "Dth" || text(field(&value, "basis")?)? != "BTU-IT" {
        return Err(invalid());
    }
    let world = WorldId::parse(text(field(&value, "world")?)?).map_err(|_| invalid())?;
    if !matches!(&world, WorldId::Sim { .. }) { return Err(invalid()); }
    let system = ScopeId::parse(text(field(&value, "system")?)?)?;
    let period = text(field(&value, "period")?)?.to_owned();
    let interval = period_interval(&period)?;
    let vintage = unsigned(field(&value, "vintage")?)?;
    let predecessor = match field(&value, "predecessor_sha256")? {
        JsonValue::Null => None,
        value => Some(SourceSha256::parse_hex(text(value)?).map_err(|_| invalid())?),
    };
    if vintage == 0 || vintage as usize > MAX_PERIOD_REVISIONS
        || (vintage == 1) != predecessor.is_none() { return Err(invalid()); }
    let available = availability(field(&value, "available")?)?;
    if let AvailabilityTime::Supported(time) = available {
        if time.earliest() < interval.end() {
            return Err(ProverMeasurementError::Invalid("complete period observations cannot be available before the period ends"));
        }
    }
    let independent = match field(&value, "independent_errors")? {
        JsonValue::Null => false,
        JsonValue::String(value) if value == "independent_standard_uncertainty" => true,
        _ => return Err(invalid()),
    };
    let JsonValue::Array(rows) = field(&value, "flows")? else { return Err(invalid()); };
    if rows.len() != FlowRole::ALL.len() { return Err(invalid()); }
    let registry = unit_registry()?;
    let mut seen = BTreeSet::new();
    let mut flows = Vec::new();
    for row in rows {
        object(row, 3)?;
        let role = role(text(field(row, "role")?)?)?;
        if !seen.insert(role) { return Err(invalid()); }
        let value = quantity(field(row, "quantity")?, &registry)?;
        if value.mantissa() < 0 && !matches!(role, FlowRole::LinepackChange | FlowRole::StorageChange) {
            return Err(invalid());
        }
        let sigma = match field(row, "standard_uncertainty")? {
            JsonValue::Null => None,
            value => { let value = quantity(value, &registry)?;
                if value.mantissa() < 0 { return Err(invalid()); } Some(value) },
        };
        flows.push((role, value, sigma));
    }
    flows.sort_by_key(|(role, _, _)| *role);
    Ok(PeriodDocument { world, system, period, interval, vintage, predecessor, available, independent, flows })
}
