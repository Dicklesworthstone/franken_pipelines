use crate::{CalibrationId, ClaimError, FilingFactId, RefusalCode, ScopeId, TransformId, error::refuse};
use fpline_units::Digest;
use std::collections::BTreeSet;

/// Order of permitted-use provenance ceilings, never an accuracy ranking.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Ceiling {
    Assertion,
    Assumed,
    Uncalibrated,
    ModelledCalibrated,
    Reported,
    Measured,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EvidenceClass {
    Measured,
    Reported { filing: FilingFactId },
    ModelledCalibrated { calibration: CalibrationId },
    ModelledUncalibrated,
    Transferred { area: ScopeId },
    Elicited,
    Assumed,
    Assertion,
    Derived { transform: TransformId },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Purpose {
    AsFiled,
    Physical,
    Prediction,
    InterventionOutcome,
    PolicyValue,
    IndividualCounterfactual,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Color {
    Validated { regime: ScopeId, datasets: BTreeSet<Digest> },
    Estimated { unbounded: bool },
    /// An unreviewed assertion has no admissible colour leaf.
    Unadmitted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum GateDisposition { Pending, Failed }

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct QualificationRestriction {
    pub gate: String,
    pub disposition: GateDisposition,
    pub purpose: Purpose,
}

/// Explicit source metadata handed in by evidence admission. No constructor
/// below verifies the external measurement, filing or calibration record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SourceEvidence {
    Measured { verification: Digest, domain: ScopeId },
    Reported { filing: FilingFactId, source: Digest, reporting_basis: ScopeId },
    ModelledCalibrated { calibration: CalibrationId, record: Digest, domain: ScopeId },
    ModelledUncalibrated,
    Transferred { area: ScopeId },
    Elicited,
    Assumed,
    Assertion,
}

/// Computed evidence result scoped to one proposition/use. Derived is an
/// operation marker; it cannot be chosen as an independent source rung.
///
/// ```compile_fail
/// use fpline_claim::{Evidence, Ceiling};
/// fn upgrade(evidence: &mut Evidence) { evidence.ceiling = Ceiling::Measured; }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evidence {
    class: EvidenceClass,
    ceiling: Ceiling,
    purpose: Purpose,
    scope: ScopeId,
    color: Color,
    restrictions: BTreeSet<QualificationRestriction>,
    // A predictive calibration cannot become a causal qualification merely
    // because a caller asks for another purpose or an operation marks Derived.
    predictive_lineage: bool,
}
impl Evidence {
    pub fn source(source: SourceEvidence, purpose: Purpose, scope: ScopeId) -> Self {
        let predictive_lineage = purpose == Purpose::Prediction
            || matches!(&source, SourceEvidence::ModelledCalibrated { .. });
        let (class, ceiling, color) = match source {
            SourceEvidence::Measured { verification, domain } => {
                let color = if domain == scope {
                    Color::Validated { regime: domain, datasets: BTreeSet::from([verification]) }
                } else { Color::Estimated { unbounded: false } };
                let ceiling = if matches!(color, Color::Validated { .. }) { Ceiling::Measured } else { Ceiling::Uncalibrated };
                (EvidenceClass::Measured, ceiling, color)
            }
            SourceEvidence::Reported { filing, source, reporting_basis } => {
                let inside = purpose == Purpose::AsFiled && reporting_basis == scope;
                let color = if inside { Color::Validated { regime: reporting_basis, datasets: BTreeSet::from([source]) } }
                    else { Color::Estimated { unbounded: false } };
                (EvidenceClass::Reported { filing }, if inside { Ceiling::Reported } else { Ceiling::Uncalibrated }, color)
            }
            SourceEvidence::ModelledCalibrated { calibration, record, domain } => {
                let inside = domain == scope && purpose == Purpose::Prediction;
                let color = if inside { Color::Validated { regime: domain, datasets: BTreeSet::from([record]) } }
                    else { Color::Estimated { unbounded: false } };
                (EvidenceClass::ModelledCalibrated { calibration }, if inside { Ceiling::ModelledCalibrated } else { Ceiling::Uncalibrated }, color)
            }
            SourceEvidence::ModelledUncalibrated => (EvidenceClass::ModelledUncalibrated, Ceiling::Uncalibrated, Color::Estimated { unbounded: false }),
            SourceEvidence::Transferred { area } => (EvidenceClass::Transferred { area }, Ceiling::Uncalibrated, Color::Estimated { unbounded: false }),
            SourceEvidence::Elicited => (EvidenceClass::Elicited, Ceiling::Uncalibrated, Color::Estimated { unbounded: false }),
            SourceEvidence::Assumed => (EvidenceClass::Assumed, Ceiling::Assumed, Color::Estimated { unbounded: true }),
            SourceEvidence::Assertion => (EvidenceClass::Assertion, Ceiling::Assertion, Color::Unadmitted),
        };
        Self { class, ceiling, purpose, scope, color, restrictions: BTreeSet::new(), predictive_lineage }
    }
    pub fn class(&self) -> &EvidenceClass { &self.class }
    pub const fn ceiling(&self) -> Ceiling { self.ceiling }
    pub const fn purpose(&self) -> Purpose { self.purpose }
    pub fn scope(&self) -> &ScopeId { &self.scope }
    pub fn color(&self) -> &Color { &self.color }
    pub fn restrictions(&self) -> &BTreeSet<QualificationRestriction> { &self.restrictions }
    pub fn screen_only(&self) -> bool { self.restrictions.iter().any(|r| r.purpose == self.purpose) }
    pub(crate) const fn has_predictive_lineage(&self) -> bool { self.predictive_lineage }

    /// Restrictions can only be added. Requalification must rebuild the result
    /// against a new admitted input snapshot; no mutable gate-status setter exists.
    pub fn restricted(mut self, restriction: QualificationRestriction) -> Result<Self, ClaimError> {
        if !restriction.gate.starts_with("GATE-") && !restriction.gate.starts_with("KA-") {
            return Err(ClaimError::invalid("gate", "expected registered gate identity"));
        }
        self.restrictions.insert(restriction);
        Ok(self)
    }
    pub fn require_ceiling(&self, minimum: Ceiling) -> Result<(), ClaimError> {
        if self.ceiling == Ceiling::Assertion || self.ceiling < minimum || self.screen_only() {
            return Err(refuse(RefusalCode::Laundering, "NL-1/NL-22", "the requested use exceeds the composed evidence ceiling or has an unresolved qualification"));
        }
        Ok(())
    }
    /// NL-3: a signature is not an input to the evidence calculation.
    pub fn attest(&self, authority_receipt: Digest) -> AttestedEvidence {
        AttestedEvidence { evidence: self.clone(), authority_receipt }
    }
    pub(crate) fn compose(inputs: &[&Self], transform: TransformId, cap: Ceiling) -> Result<Self, ClaimError> {
        let first = inputs.first().ok_or_else(|| ClaimError::invalid("inputs", "empty evidence conjunction"))?;
        if inputs.iter().any(|e| e.purpose != first.purpose || e.scope != first.scope) {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "evidence ceilings from different purposes or scopes cannot be interchanged"));
        }
        let ceiling = inputs.iter().fold(cap, |c, e| c.min(e.ceiling));
        let restrictions = inputs.iter().flat_map(|e| e.restrictions.iter().cloned()).collect();
        let color = if ceiling == Ceiling::Assertion {
            Color::Unadmitted
        } else if ceiling <= Ceiling::Uncalibrated {
            Color::Estimated { unbounded: inputs.iter().any(|e| matches!(e.color, Color::Estimated { unbounded: true })) }
        } else {
            let datasets = inputs.iter().flat_map(|e| match &e.color {
                Color::Validated { datasets, .. } => datasets.iter().copied().collect::<Vec<_>>(),
                _ => Vec::new(),
            }).collect();
            Color::Validated { regime: first.scope.clone(), datasets }
        };
        Ok(Self {
            class: EvidenceClass::Derived { transform }, ceiling, purpose: first.purpose,
            scope: first.scope.clone(), color, restrictions,
            predictive_lineage: inputs.iter().any(|input| input.has_predictive_lineage()),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AttestedEvidence {
    evidence: Evidence,
    authority_receipt: Digest,
}
impl AttestedEvidence {
    pub fn evidence(&self) -> &Evidence { &self.evidence }
    pub const fn authority_receipt(&self) -> Digest { self.authority_receipt }
}

