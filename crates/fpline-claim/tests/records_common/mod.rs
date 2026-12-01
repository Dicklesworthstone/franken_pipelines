#![allow(dead_code)]
use crate::common::*;
use fpline_claim::*;
use fpline_time::{AvailabilityTime, LegalTime, QuadTemporalStamp, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{ClaimId, Rational, WorldId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Disclosure {
    pub viewer: ViewerContext,
    pub policy: DisclosurePolicy,
    pub usage: DisclosureUse,
}
impl Disclosure {
    pub fn context(&self) -> ViewContext<'_> {
        ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage }
    }
}
pub fn disclosure(world: &WorldId, internal: bool) -> Disclosure {
    let principal = scope("reviewer");
    let purpose = scope("fixture");
    let grants = if internal { vec![EntitlementGrant {
        id: scope("internal-grant"), principal: principal.clone(), world: world.clone(),
        compartments: Label::new([Restriction::Internal]).unwrap(),
        purposes: BTreeSet::from([purpose.clone()]), access: EntitlementAccess::Content,
        validity: interval(-100_000, 40_000_000),
    }] } else { vec![] };
    Disclosure {
        viewer: ViewerContext::from_resolved(world.clone(), Recipient::Principal(principal), purpose, time(1000)),
        policy: DisclosurePolicy::new(1, vec![(world.clone(), Label::public())], grants, vec![]).unwrap(),
        usage: DisclosureUse { venue: DisclosureVenue::Internal(scope("review")),
            form: DisclosureForm::TypedValue, sources: BTreeMap::new() },
    }
}
pub fn rights() -> RightsManifest { RightsManifest::new([]).unwrap() }
pub fn source_restrictions(label: Label) -> BTreeMap<RecordInputId, SourceRestrictions> {
    BTreeMap::from([(RecordInputId::Claim(ClaimId::parse("clm_source").unwrap()), SourceRestrictions { label, rights: rights() })])
}
pub fn numeric(value: i128, meaning: Meaning, metadata: &str, viewer: ViewDecision) -> NumericClaim {
    let evidence = reported();
    let state = ClaimState::evaluate(&evidence, &facts(), &cut(10), viewer);
    let input = ClaimInput::new(ClaimInputParts {
        evidence, state, coverage: Coverage::complete(domain("meter", 0, 10)).unwrap(),
        validity: facts().validity, dimension: energy_dimension(), role: InputRole::Series,
        world: WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: TemporalResolution::DailyOrCoarser,
    }).unwrap();
    NumericClaim::from_admitted_proposition(input, ScalarSemantics::IntervalTotal,
        vec![(SupportCell::new(scope("meter"), interval(0,10)), Rational::from_integer(value))],
        ClaimId::parse("clm_source").unwrap(),
        RenderMetadata::new(metadata, "synthetic uncertainty retained").unwrap(),
        NumericProposition::new(meaning, PropositionBasis::NotApplicable)).unwrap()
}
pub fn descriptor() -> ClaimDescriptor {
    ClaimDescriptor {
        subject: RecordSubject { kind: RecordSubjectKind::Meter, identity: scope("meter") },
        time: QuadTemporalStamp::new(interval(0,10), SupportedTime::at(time(0)),
            AvailabilityTime::at(time(0)), TimeEvidence::new(TimeSource::Filing, time(1), Some(0)).unwrap()),
        provenance: RecordProvenance::default(), authority: ClaimAuthority::Computed, forecast: None,
        additional_label: Label::public(), rights: rights(), existence: Existence::ContentOnly,
    }
}
pub fn legal_spec(world: &WorldId, at: i64, status: LegalStatus) -> LegalFactSpec {
    let act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: scope("synthetic-regulator"), role: scope("tariff-officer"), world: world.clone(),
        at: time(at), receipt: digest(&format!("issuer act {at}")),
        origin: if matches!(world, WorldId::Sim { .. }) { IssuerActOrigin::Simulated } else { IssuerActOrigin::Ingested },
    }, SupportedTime::at(time(at))).unwrap();
    LegalFactSpec {
        kind: LegalKind::TariffRecord, issuer: Issuer::Ferc,
        instrument: LegalInstrument { identity: scope("tariff-record"), version: scope(&format!("v{at}")),
            locator: format!("synthetic docket, version {at}") },
        act, payload: LegalPayload::quantity(&energy(500_000)).unwrap(),
        time: LegalTime::new(SupportedTime::at(time(at)), interval(100,200),
            AvailabilityTime::at(time(at+1)), TimeEvidence::new(TimeSource::Filing, time(at+1), Some(0)).unwrap()),
        status, retroactivity: Retroactivity::RefundWithInterest { rule: scope("synthetic-refund-rule") },
        jurisdiction: Jurisdiction::Nga4, record_support: None,
        conditions: BTreeSet::from([scope("ordinary-condition")]),
        refund_conditions: BTreeSet::from([scope("refund-condition")]),
        provenance: RecordProvenance::default(), input_restrictions:BTreeMap::new(), confidentiality: Label::public(),
        rights: rights(), existence: Existence::ContentOnly,
    }
}
pub fn version(fact: LegalFact, sequence: u64, available: i64) -> AdmittedLegalVersion {
    AdmittedLegalVersion { fact, admitted_sequence: sequence, ordinal:0,
        available_to_decider: AvailabilityTime::at(time(available)),
        witness: LegalWitness { digest: digest(&format!("status witness {sequence}")), invalidated_at_sequence: None } }
}
pub fn known(sequence: u64, at: i64) -> QueryCut {
    QueryCut::new(fpline_units::RuntimeId::parse("anc_legal").unwrap(), sequence, time(at)).unwrap()
}
pub fn visible<T: std::fmt::Debug>(value: Projected<Result<T,RecordError>>) -> Result<T,RecordError> {
    match value { Projected::Visible(result) => result, other => panic!("expected visible: {other:?}") }
}
