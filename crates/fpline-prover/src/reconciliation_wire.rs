//! Canonical, length-framed identity for an immutable reconciliation receipt.
//! Floating-point presentation and Debug output are never hashed.
use super::*;

struct Writer(Vec<u8>);
impl Writer {
    fn byte(&mut self, value: u8) { self.0.push(value); }
    fn u64(&mut self, value: u64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn i64(&mut self, value: i64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn text(&mut self, value: &str) {
        self.u64(value.len() as u64);
        self.0.extend_from_slice(value.as_bytes());
    }
    fn digest(&mut self, value: Digest) { self.0.extend_from_slice(value.as_bytes()); }
    fn rational(&mut self, value: Rational) {
        self.0.extend_from_slice(&value.numerator().to_le_bytes());
        self.0.extend_from_slice(&value.denominator().to_le_bytes());
    }
    fn optional_rational(&mut self, value: Option<Rational>) {
        match value { Some(value) => { self.byte(1); self.rational(value); }, None => self.byte(0) }
    }
    fn availability(&mut self, value: AvailabilityTime) {
        match value {
            AvailabilityTime::Unknown => self.byte(0),
            AvailabilityTime::Supported(time) => {
                self.byte(1); self.i64(time.earliest().unix_seconds()); self.i64(time.latest().unix_seconds());
            }
        }
    }
    fn origin(&mut self, value: MeasurementOrigin) {
        self.byte(match value {
            MeasurementOrigin::SyntheticScenario => 0,
            MeasurementOrigin::OperatorMeasurement => 1,
            MeasurementOrigin::SealedTruth => 2,
        });
    }
    fn support(&mut self, value: &ReconciliationSupport) {
        self.text(&value.world.to_string()); self.text(value.system.as_str());
        self.i64(value.period.start().unix_seconds()); self.i64(value.period.end().unix_seconds());
        self.u64(u64::from(value.vintage)); self.text(value.cut.anchor().as_str());
        self.u64(value.cut.sequence()); self.i64(value.cut.at().unix_seconds());
        self.digest(value.anchor_digest);
    }
    fn quantity(&mut self, value: &ExactQty<EnergyKind>) {
        self.0.extend_from_slice(&value.mantissa().to_le_bytes());
        self.byte(value.scale()); self.byte(value.source_scale()); self.byte(value.reporting_scale());
        self.text(value.basis().as_str()); self.text(value.unit().symbol());
        self.text(value.basis_row().source().reference()); self.digest(value.basis_row().source().digest());
        // check_energy admits Dth, whose validated row is necessarily Energy.
        if let BasisDefinition::Energy { btu, joules_per_btu } = value.basis_row().definition() {
            self.byte(match btu { BtuDef::It => 0, BtuDef::F59 => 1, BtuDef::F60 => 2, BtuDef::Thermochemical => 3 });
            self.rational(*joules_per_btu);
        }
    }
    fn observation(&mut self, observation: &MeasurementObservation) {
        let value = &observation.spec;
        self.byte(value.role as u8); self.text(value.claim.as_str()); self.digest(value.source);
        self.support(&value.support); self.quantity(&value.quantity); self.origin(value.origin);
        self.availability(value.available); self.u64(value.admitted_sequence);
        match &value.uncertainty {
            None => self.byte(0),
            Some(error) => {
                self.byte(1); self.quantity(&error.sigma); self.digest(error.source); self.origin(error.origin);
                self.availability(error.available); self.u64(error.admitted_sequence);
            }
        }
    }
}

pub(super) fn encode(value: &Reconciliation) -> Vec<u8> {
    let mut w = Writer(b"fpline.prover.reconciliation/1\0".to_vec());
    w.support(&value.input.support);
    w.u64(value.input.observations.len() as u64);
    for observation in &value.input.observations { w.observation(observation); }
    match &value.input.independent_errors {
        None => w.byte(0),
        Some(model) => {
            w.byte(1); w.digest(model.source); w.origin(model.origin); w.support(&model.support);
            w.availability(model.available); w.u64(model.admitted_sequence);
        }
    }
    w.byte(match value.level { EvidenceLevel::E0 => 0, EvidenceLevel::E1 => 1, EvidenceLevel::E2 => 2, EvidenceLevel::E3 => 3 });
    w.digest(value.tolerance_registry); w.text(&value.tolerance.id); w.digest(value.tolerance.content_digest());
    w.rational(value.parity.residual); w.optional_rational(value.parity.variance);
    w.byte(match value.parity.assessment {
        ResidualAssessment::ExactParity => 0, ResidualAssessment::UncertaintyUnavailable => 1,
        ResidualAssessment::MeasurementDominated => 2, ResidualAssessment::UnexplainedPositive => 3,
        ResidualAssessment::NegativeMeasurementDominated => 4,
    });
    w.byte(u8::from(value.parity.measurement_reconciliation_required()));
    match &value.posterior {
        None => w.byte(0),
        Some(posterior) => {
            w.byte(1); w.u64(posterior.flows.len() as u64);
            for flow in &posterior.flows {
                w.byte(flow.role as u8); w.rational(flow.observed); w.rational(flow.adjustment); w.rational(flow.estimate);
                w.byte(0); // binding=false is an invariant of every FlowEstimate.
            }
            w.u64(posterior.covariance.len() as u64);
            for row in &posterior.covariance {
                w.u64(row.len() as u64); for item in row { w.rational(*item); }
            }
            w.rational(posterior.chi_squared);
        }
    }
    w.byte(1); // screen_only=true; this receipt cannot qualify a deployment.
    for direction in value.unsupported_directions() { w.text(direction); }
    w.0
}
