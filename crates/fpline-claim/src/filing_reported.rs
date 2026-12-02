//! A selected filing becomes a Reported numerical leaf without recopying its
//! value, vintage, evidence, or confidentiality from caller-supplied metadata.
//!
//! This is a deterministic in-memory conversion, not source authentication or a
//! new authority admission. Collection and record clocks, knowledge validity,
//! and any review deadline remain explicit source-owner handoffs. The selected
//! physical period and original decision cut cannot be overridden.
use crate::{
    Calibration, Claim, ClaimAuthority, ClaimDescriptor, ClaimError, ClaimInput,
    ClaimInputParts, ClaimState, Coverage, DataOrigin, Dimension, EvidenceAssessment,
    Existence, FilingAdmission, FilingFactId, FilingPeriod, FilingQueryError,
    FilingRespondent, FilingSelection, FilingVintagePolicy,
    FilingValueView, FilingVintage, GuardedOutput, Label, Meaning, NumericClaim,
    NumericProposition, Observation, Projected, PropositionBasis, Purpose,
    RecordError, RecordProvenance, RecordSubject, RecordSubjectKind, RefusalCode,
    RenderMetadata, RightsManifest, ScalarSemantics, ScopeId, SettlementEvidence,
    StateFacts, Support, SupportCell, TemporalResolution, ViewContext, ViewDecision,
    guard,
};
use crate::error::refuse;
use crate::record::nonzero;
use crate::filing_history::later_availability;
use fpline_time::{Instant, QuadTemporalStamp, SupportedTime, TimeEvidence, TimeInterval};
use fpline_units::{BasisDefinition, BasisRow, KindId, Rational, Registry, WorldId};
use std::collections::BTreeMap;

/// Explicitly admitted clocks and knowledge-time validity for the derived
/// representation. These are not guessed from publication or retrieval time.
/// Physical support comes only from the selected FilingFact's duration period;
/// using that past period as knowledge validity would incorrectly expire the
/// later as-filed observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilingClaimTiming {
    pub collection_time: SupportedTime,
    pub record_time: TimeEvidence,
    pub validity: TimeInterval,
    pub review_by: Option<Instant>,
}

/// Source-owner admission that the exact selected filing is an interval total,
/// rather than an average, stock, rate, or intensive value over a duration.
/// The witness is the admitted concept interpretation; this constructor-free
/// handoff neither authenticates it nor changes the filing's reporting scope.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingIntervalTotalAdmission {
    pub fact: FilingFactId,
    pub admission: FilingAdmission,
}

impl FilingSelection {
    /// Convert an operational selection into an immutable, content-addressed
    /// Reported Claim. Every influential selection source remains material, so
    /// both this conversion and a later Claim projection apply current rights.
    ///
    /// Only duration totals in supported quantity kinds or currency Money are
    /// represented here. A nil, withdrawal, instant, or intensive value is not
    /// silently replaced by zero or assigned an invented temporal profile.
    pub fn project_reported_claim(
        &self, timing: &FilingClaimTiming, total: &FilingIntervalTotalAdmission,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Claim, FilingQueryError>>, ClaimError> {
        self.project_reported_with(timing, total, registry, context, |numeric, subject, physical| {
            let descriptor = ClaimDescriptor {
                subject,
                time: QuadTemporalStamp::new(physical, timing.collection_time,
                    later_availability(self.material_availability(), total.admission.available_to_decider)?,
                    timing.record_time),
                provenance: RecordProvenance::default(),
                authority: ClaimAuthority::Computed,
                forecast: None,
                additional_label: Label::public(),
                rights: RightsManifest::new([])?,
                existence: Existence::ContentOnly,
            };
            // The numerical filing source supplies its immutable input bindings
            // and restrictions inside Claim::from_numeric. An empty caller map
            // cannot erase them or invent a Claim identity for the FilingFact.
            Claim::from_numeric(numeric, descriptor, BTreeMap::new(), &Label::public())
        })
    }

    /// The same guarded conversion for qualified numerical execution. The
    /// returned opaque NumericClaim retains its true filing source and complete
    /// selection restrictions through execution and later Claim wrapping.
    ///
    /// Its AsFiled purpose and exact reporting scope are immutable. Combining
    /// different cells does not invent a shared reporting basis or a measured
    /// interpretation; existing qualification and scope checks still apply.
    pub fn project_reported_numeric(
        &self, timing: &FilingClaimTiming, total: &FilingIntervalTotalAdmission,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<NumericClaim, FilingQueryError>>, ClaimError> {
        self.project_reported_with(timing, total, registry, context, |numeric, _, _| Ok(numeric))
    }

    fn project_reported_with<T>(
        &self, timing: &FilingClaimTiming, total: &FilingIntervalTotalAdmission,
        registry: &Registry, context: &ViewContext<'_>,
        build: impl FnOnce(NumericClaim, RecordSubject, TimeInterval) -> Result<T, RecordError>,
    ) -> Result<Projected<Result<T, FilingQueryError>>, ClaimError> {
        let restrictions = self.source_restrictions();
        let (Ok(label), Ok(rights)) = (
            restrictions.label.join(&total.admission.restrictions.label),
            restrictions.rights.join(&total.admission.restrictions.rights),
        ) else { return Ok(Projected::NotFound); };
        guard(Some(GuardedOutput {
            world: &self.scope().world,
            label: &label,
            existence: self.source_existence(),
            digest: self.selection_digest(),
            rights: &rights,
        }), context, || {
            crate::filing::guard_filing_payload(context, &rights, self.fact().contains_free_text())?;
            // A later public reconstruction is not an operational information
            // set. Its availability cannot be relabelled by a new Claim clock.
            self.require_operational()?;
            if total.fact != *self.fact().id() {
                return Err(RecordError::Invalid("period-total interpretation names another filing").into());
            }
            nonzero(total.admission.witness)?;
            if total.admission.sequence == 0 {
                return Err(RecordError::Invalid("zero period-total admission sequence").into());
            }
            let at = match self.policy() {
                FilingVintagePolicy::LatestAsKnownAt(at) => *at,
                _ => self.cut().at(),
            };
            if total.admission.sequence > self.cut().sequence()
                || !total.admission.available_to_decider.available_by(at) {
                return Err(FilingQueryError::AvailabilityLookahead);
            }
            let (numeric, subject, physical) = self.reported_numeric(timing, total, registry)?;
            build(numeric, subject, physical).map_err(FilingQueryError::from)
        })
    }

    fn reported_numeric(
        &self, timing: &FilingClaimTiming, total: &FilingIntervalTotalAdmission, registry: &Registry,
    ) -> Result<(NumericClaim, RecordSubject, TimeInterval), FilingQueryError> {
        let fact = self.fact();
        let physical = match fact.key().cell.period {
            FilingPeriod::Duration(period) => period,
            FilingPeriod::Instant(_) => return Err(refusal(RefusalCode::SupportMismatch,
                "an instant filing has no interval-total support")),
        };
        let subject = match &fact.key().cell.respondent {
            FilingRespondent::Cid(cid) => RecordSubject {
                kind: RecordSubjectKind::Cid, identity: cid.clone(),
            },
            FilingRespondent::Opid(opid) => RecordSubject {
                kind: RecordSubjectKind::Opid,
                identity: ScopeId::parse(&opid.to_string()).map_err(RecordError::from)?,
            },
        };
        let (value, dimension, meaning) = match fact.value() {
            FilingValueView::Money(amount) => (
                Rational::from_decimal(amount.minor(), amount.ccy().minor_scale())
                    .map_err(ClaimError::from).map_err(RecordError::from)?,
                Dimension::money(amount.ccy()), Meaning::Other,
            ),
            FilingValueView::ReportedMoney { amount, accuracy } => {
                require_known_accuracy(accuracy)?;
                (
                    Rational::from_decimal(amount.minor, amount.currency.minor_scale())
                        .map_err(ClaimError::from).map_err(RecordError::from)?,
                    Dimension::money(amount.currency), Meaning::Other,
                )
            }
            FilingValueView::ReportedQuantity { quantity, basis, accuracy, .. } => {
                require_known_accuracy(accuracy)?;
                reported_quantity(quantity.mantissa, quantity.scale, basis, registry)?
            }
            FilingValueView::Quantity { quantity, basis, .. } => {
                let kind = basis.unit().kind();
                if quantity.kind != kind.name()
                    || quantity.basis != basis.id().as_str() || quantity.currency.is_some() {
                    return Err(refusal(RefusalCode::BasisMismatch,
                        "filing quantity disagrees with its pinned basis row"));
                }
                reported_quantity(quantity.mantissa, quantity.scale, basis, registry)?
            }
            FilingValueView::Text(_) => return Err(refusal(RefusalCode::NonAdditiveAggregate,
                "reported text is not a numerical interval total")),
            FilingValueView::DateSupport(_) => return Err(refusal(RefusalCode::NonAdditiveAggregate,
                "reported civil dates are not a numerical interval total")),
            FilingValueView::Nil { .. } => return Err(refusal(RefusalCode::NotObservable,
                "a nil filing value supplies no reported numeric observation")),
            FilingValueView::Withdrawn { .. } => return Err(refusal(RefusalCode::NoClaimInDomain,
                "an issuer withdrawal supplies no current reported numeric value")),
        };
        let cell = SupportCell::new(subject.identity.clone(), physical);
        let domain = Support::new(vec![cell.clone()]).map_err(RecordError::from)?;
        let evidence = fact.evidence(Purpose::AsFiled, fact.reporting_scope().clone());
        let state = ClaimState::evaluate(&evidence, &StateFacts {
            observation: Observation::Observed,
            assessment: EvidenceAssessment::Admitted,
            validity: timing.validity,
            review_by: timing.review_by,
            admitted_sequence: self.material_sequence().max(total.admission.sequence),
            availability: later_availability(self.material_availability(), total.admission.available_to_decider)?,
            supersession: None,
            comparisons: Vec::new(),
            settlement: SettlementEvidence::NotApplicable,
        }, self.cut(), ViewDecision::Visible);
        let input = ClaimInput::new(ClaimInputParts {
            evidence, state,
            // Complete directly reported coverage is not imputation. Coverage's
            // legacy "measured" partition does not change Reported evidence.
            coverage: Coverage::complete(domain).map_err(RecordError::from)?,
            validity: timing.validity,
            dimension,
            role: crate::InputRole::Series,
            world: fact.world().clone(),
            calibration: Calibration::Uncalibrated,
            // A private label does not prove nonpublic source resolution. In
            // the absence of admitted origin evidence, retain the conservative
            // public-data intraday cap for all real filing values.
            origin: if matches!(fact.world(), WorldId::Sim { .. }) {
                DataOrigin::Simulation
            } else { DataOrigin::Public },
            resolution: TemporalResolution::DailyOrCoarser,
        }).map_err(RecordError::from)?;
        let vintage = match fact.key().vintage {
            FilingVintage::OriginallyFiled => "originally filed".to_owned(),
            FilingVintage::Amended(n) => format!("amended {n}"),
            FilingVintage::Resubmitted(n) => format!("resubmitted {n}"),
        };
        let mut uncertainty = "Reported as filed; no measurement validation or physical-error model is supplied".to_owned();
        if let Some(accuracy) = fact.value().xbrl_accuracy() {
            uncertainty.push_str(&format!("; source XBRL {}={}", accuracy.attribute(), accuracy.raw()));
        }
        let metadata = RenderMetadata::new(
            format!("{}; {vintage}; parser {}/{}", fact.id().as_str(),
                fact.extraction().parser.as_str(), fact.extraction().parser_version.as_str()),
            uncertainty,
        ).map_err(RecordError::from)?;
        let numeric = NumericClaim::from_selected_filing_proposition(
            input, ScalarSemantics::IntervalTotal, vec![(cell, value)], self, metadata,
            NumericProposition::new(meaning, PropositionBasis::NotApplicable), total,
        ).map_err(RecordError::from)?;
        Ok((numeric, subject, physical))
    }
}

fn require_known_accuracy(accuracy: &crate::FilingAccuracy) -> Result<(), FilingQueryError> {
    if accuracy.declaration() == crate::FilingAccuracyDeclaration::Precision(0) {
        return Err(refusal(RefusalCode::NotObservable,
            "XBRL precision zero retains the filed token but supplies no numerical accuracy"));
    }
    Ok(())
}

fn reported_quantity(
    mantissa: i128, scale: u8, basis: &BasisRow, registry: &Registry,
) -> Result<(Rational, Dimension, Meaning), FilingQueryError> {
    let kind = basis.unit().kind();
    if !matches!(kind, KindId::Energy | KindId::GasVolume | KindId::LiquidVolume | KindId::VolumeDistance) {
        return Err(refusal(RefusalCode::NonAdditiveAggregate,
            "this filing quantity has no admitted interval-total interpretation"));
    }
    // Equal basis names alone cannot make different definitions/citations equal.
    let row = registry.basis_for(kind, basis.id()).map_err(|_|
        refusal(RefusalCode::BasisMismatch, "filing basis is absent from the pinned registry"))?;
    if row != basis {
        return Err(refusal(RefusalCode::BasisMismatch, "filing quantity disagrees with its pinned basis row"));
    }
    let dimension = match basis.definition() {
        BasisDefinition::Gas(base) => Dimension::gas_volume(basis.id().clone(), base.water),
        _ => Dimension::quantity(kind, basis.id().clone()),
    };
    let meaning = match kind {
        KindId::Energy => Meaning::Energy, KindId::GasVolume => Meaning::GasVolume,
        _ => Meaning::Other,
    };
    // Preserve the exact as-filed value in its declared basis. Neither source
    // accuracy nor the basis's SI factor is a multiplier on this number.
    let value = Rational::from_decimal(mantissa, scale)
        .map_err(ClaimError::from).map_err(RecordError::from)?;
    Ok((value, dimension, meaning))
}

fn refusal(code: RefusalCode, reason: &str) -> FilingQueryError {
    RecordError::from(refuse(code, "BD-035/INV-RB-01", reason)).into()
}

impl fpline_units::ClassifiedOutput for FilingIntervalTotalAdmission {
    const OUTPUT_CLASS: fpline_units::OutputClass = fpline_units::OutputClass::Exact;
}

impl fpline_units::ClassifiedOutput for FilingClaimTiming {
    const OUTPUT_CLASS: fpline_units::OutputClass = fpline_units::OutputClass::Exact;
}
