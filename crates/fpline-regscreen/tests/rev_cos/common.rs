#![allow(dead_code)]
//! Synthetic admitted sources exercising the actual FilingHistory/LegalHistory
//! and disclosure machinery. These are not official or independent BD-081 oracles.
#[path = "../../../fpline-cos/tests/common/mod.rs"]
mod filing_fixture;

pub use filing_fixture::{admission, cut, decision_scope, interval, parser, scope, source, time, world};
use fpline_claim::*;
use fpline_claim::rate_basis::*;
use fpline_cos::annual_period;
use fpline_money::{Ccy, Money};
use fpline_regscreen::rev_cos::*;
use fpline_time::{AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{ClauseId, Digest, RuntimeId, hash};
use std::collections::{BTreeMap, BTreeSet};

pub fn span() -> TimeInterval { annual_period(2025, 0).unwrap() }
pub fn july() -> Instant { Instant::from_utc(CivilDate::new(2025, 7, 1).unwrap(), 0, 0, 0).unwrap() }
pub fn money(minor: i128) -> FilingValue { FilingValue::money(Money::new(Ccy::Usd, minor)) }
pub fn right() -> SourceRights {
    SourceRights { source: Digest::from_bytes(*source().as_bytes()), terms: hash(b"synthetic rev-cos terms") }
}
pub fn secret() -> Restriction { Restriction::Restricted(scope("REV-COS-SECRET")) }
pub fn restrictions(confidential: bool) -> SourceRestrictions {
    SourceRestrictions { label: if confidential { Label::new([secret()]).unwrap() } else { Label::public() },
        rights: RightsManifest::new([right()]).unwrap() }
}
pub struct Reader {
    pub viewer: ViewerContext,
    pub policy: DisclosurePolicy,
    pub usage: DisclosureUse,
}
impl Reader {
    pub fn context(&self) -> ViewContext<'_> { ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage } }
}
pub fn reader(confidential: bool, allow_right: bool) -> Reader {
    let principal = scope("rev-cos-reviewer");
    let purpose = scope("rev-cos-review");
    let viewer = ViewerContext::from_resolved(world(), Recipient::Principal(principal.clone()), purpose.clone(), cut().at());
    let mut usage = DisclosureUse { venue: DisclosureVenue::Internal(scope("internal-review")),
        form: DisclosureForm::TypedValue, sources: BTreeMap::new() };
    let validity = interval(0, 4_000_000_000);
    let grants = if allow_right {
        usage.sources.insert(right(), SourceUse::default());
        vec![RightsGrant { id: scope("source-right"), source: right(), world: world(),
            recipients: BTreeSet::from([viewer.recipient().clone()]), purposes: BTreeSet::from([purpose.clone()]),
            venues: BTreeSet::from([usage.venue.clone()]), forms: BTreeSet::from([DisclosureForm::TypedValue]),
            fields: BTreeSet::new(), byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(), validity }]
    } else { vec![] };
    let mut labels = vec![Restriction::Internal];
    if confidential { labels.push(secret()); }
    let policy = DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![EntitlementGrant {
        id: scope("reviewer-entitlement"), principal, world: world(), compartments: Label::new(labels).unwrap(),
        purposes: BTreeSet::from([purpose]), access: EntitlementAccess::Content, validity,
    }], grants).unwrap();
    Reader { viewer, policy, usage }
}
pub fn visible<T, E>(result: Projected<Result<T, E>>) -> Result<T, E> {
    match result { Projected::Visible(value) => value, _ => panic!("expected currently authorized projection") }
}
pub fn hidden<T>(result: Projected<T>) -> bool { !matches!(result, Projected::Visible(_)) }

#[derive(Clone)]
pub struct BasisPlan {
    pub name: &'static str,
    pub item: &'static str,
    pub period: TimeInterval,
    pub disposition: RateBasisDisposition,
    pub value: Option<FilingValue>,
    pub confidential: bool,
}
pub fn planned(name: &'static str, kind: RateBasisKind, minor: Option<i128>) -> BasisPlan {
    BasisPlan { name, item: name, period: span(), disposition: RateBasisDisposition::Supported(kind),
        value: minor.map(money), confidential: false }
}

pub struct Scenario {
    pub mapping: RevenueCosMapping,
    pub inputs: RevenueCosInputs,
    pub reader: Reader,
}
impl Scenario {
    pub fn calculate(&self) -> Result<RevenueCosCalculation, RevenueCosError> {
        visible(screen(&self.mapping, &self.inputs, &Label::public(), &self.reader.context()).unwrap())
    }
    pub fn view(&self) -> RevenueCosView {
        let calculated = self.calculate().unwrap();
        visible(calculated.project(&self.reader.context()).unwrap()).unwrap()
    }
    pub fn remap(&mut self, change: impl FnOnce(&mut RevenueCosMappingSpec)) {
        let mut spec = self.mapping.spec().clone(); change(&mut spec);
        self.mapping = RevenueCosMapping::from_admitted(spec).unwrap();
    }
}
pub fn scenario(revenue: i128, cos: i128, plans: Vec<BasisPlan>) -> Scenario {
    scenario_with(money(revenue), money(cos), plans, |_, _, _| {})
}
pub fn scenario_with(
    revenue: FilingValue, cos: FilingValue, plans: Vec<BasisPlan>,
    change: impl FnMut(&str, &mut FilingFactSpec, &mut FilingAdmission),
) -> Scenario {
    scenario_for("synthetic-rev-cos-filing", revenue, cos, plans, change)
}
pub fn scenario_for(
    filing_name: &str, revenue: FilingValue, cos: FilingValue, plans: Vec<BasisPlan>,
    change: impl FnMut(&str, &mut FilingFactSpec, &mut FilingAdmission),
) -> Scenario {
    scenario_for_cuts(filing_name, revenue, cos, plans, cut(), cut(), 1, change)
}
#[allow(clippy::too_many_arguments)]
pub fn scenario_for_cuts(
    filing_name: &str, revenue: FilingValue, cos: FilingValue, plans: Vec<BasisPlan>,
    filing_cut: QueryCut, legal_cut: QueryCut, legal_admitted_sequence: u64,
    mut change: impl FnMut(&str, &mut FilingFactSpec, &mut FilingAdmission),
) -> Scenario {
    let reader = reader(true, true);
    let published = time(filing_fixture::PUBLICATION);
    let issuer = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: scope("synthetic-filer"), role: scope("filing-officer"), world: world(), at: published,
        receipt: hash(b"synthetic rev-cos filing act"), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(published)).unwrap();
    let source_restrictions = restrictions(false);
    let instrument = scope(filing_name);
    let act = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::FilingAct, issuer: Issuer::Transporter(scope("C000001")),
        instrument: LegalInstrument { identity: instrument.clone(), version: scope("original"), locator: "synthetic filing".into() },
        act: issuer, payload: LegalPayload::clause("synthetic source".into(), source()).unwrap(),
        time: LegalTime::new(SupportedTime::at(published), span(), AvailabilityTime::at(published),
            TimeEvidence::new(TimeSource::Filing, published, Some(0)).unwrap()),
        status: LegalStatus::Filed, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Ica,
        record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([source()]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(source()), source_restrictions.clone())]),
        confidentiality: Label::public(), rights: source_restrictions.rights.clone(), existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    let mut rows = vec![("revenue", "700", "10", span(), revenue), ("cos", "700", "9", span(), cos)];
    for plan in &plans {
        if let Some(value) = &plan.value { rows.push((plan.name, "synthetic-detail", plan.name, plan.period, value.clone())); }
    }
    let mut versions = Vec::new();
    let mut queries = BTreeMap::new();
    for (index, (name, page, line, period, value)) in rows.into_iter().enumerate() {
        let mut spec = FilingFactSpec {
            key: FilingKey { cell: FilingCell { respondent: FilingRespondent::Cid(scope("C000001")), form: FilingForm::Form6,
                period: FilingPeriod::Duration(period), locator: FilingLocator::PageLine {
                    page: page.into(), line: line.into(), column: Some("current-year".into()) } },
                vintage: FilingVintage::OriginallyFiled },
            world: world(), filing_id: instrument.clone(), value, publication_time: AvailabilityTime::at(published),
            raw_token: format!("synthetic source token {name}"), source_sha256: source(), extraction: parser(),
            confidentiality: Label::public(), rights: source_restrictions.rights.clone(), existence: Existence::ContentOnly,
        };
        let mut admitted = admission(1, index as u32);
        change(name, &mut spec, &mut admitted);
        queries.insert(name, FilingQuery { cell: spec.key.cell.clone(), parser: spec.extraction.clone(),
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(filing_cut.at())), cut: filing_cut.clone(), mode: FilingReadMode::Operational, require_fact: None });
        let fact = FilingFact::from_admitted_act(spec, &act, &source_restrictions, &Label::public()).unwrap();
        versions.push(AdmittedFilingFact { fact, admission: admitted, public_proof: None });
    }
    let history = FilingHistory::from_admitted(decision_scope(), versions, vec![], vec![]).unwrap();
    let values: BTreeMap<_, _> = queries.into_iter().map(|(name, query)|
        (name, visible(history.project(&query, &reader.context()).unwrap()).unwrap())).collect();
    let mut basis_bindings = Vec::new();
    let mut basis_inputs = Vec::new();
    for plan in plans {
        let (mut binding, mut selected) = basis_at(plan.clone(), &reader, &legal_cut, legal_admitted_sequence);
        binding.revenue = values.get(plan.name).map(filing_binding);
        selected.revenue = values.get(plan.name).cloned();
        basis_bindings.push(binding); basis_inputs.push(selected);
    }
    let mut admission = admission(2, 0);
    admission.restrictions = source_restrictions;
    let mapping = RevenueCosMapping::from_admitted(RevenueCosMappingSpec {
        id: scope("synthetic-rev-cos-map"), mapping_digest: hash(b"synthetic admitted Page700 and movement revenue interpretation"),
        scope: decision_scope(), cut: filing_cut.clone(), legal_cut, vintage_policy: FilingVintagePolicy::LatestAsKnownAt(filing_cut.at()),
        respondent: FilingRespondent::Cid(scope("C000001")), calendar_year: 2025, reporting_utc_offset_seconds: 0,
        revenue: filing_binding(&values["revenue"]), filed_cos: filing_binding(&values["cos"]), basis: basis_bindings, admission,
    }).unwrap();
    Scenario { mapping, inputs: RevenueCosInputs { revenue: Some(values["revenue"].clone()),
        filed_cos: Some(values["cos"].clone()), basis: basis_inputs }, reader }
}
pub fn filing_binding(value: &FilingSelection) -> RevenueFilingBinding {
    RevenueFilingBinding { cell: value.fact().key().cell.clone(), extraction: value.fact().extraction().clone(),
        source_sha256s: value.material_source_sha256s().clone() }
}

pub fn basis_at(plan: BasisPlan, reader: &Reader, legal_cut: &QueryCut, admitted_sequence: u64)
    -> (RevenueBasisBinding, RevenueBasisSelection)
{
    let issued = plan.period.start().checked_add_seconds(-86_400).unwrap();
    let source_restrictions = restrictions(plan.confidential);
    let issuer = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: scope("synthetic-transporter"), role: scope("filing-officer"), world: world(), at: issued,
        receipt: hash(format!("act:{}", plan.name).as_bytes()), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(issued)).unwrap();
    let locator = format!("synthetic/{}/clause", plan.name);
    let fact = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::TariffRecord, issuer: Issuer::Transporter(scope("C000001")),
        instrument: LegalInstrument { identity: scope(plan.name), version: scope("v1"), locator: locator.clone() },
        act: issuer, payload: LegalPayload::clause(locator.clone(), source()).unwrap(),
        time: LegalTime::new(SupportedTime::at(issued), plan.period, AvailabilityTime::at(issued),
            TimeEvidence::new(TimeSource::Filing, issued, Some(0)).unwrap()),
        status: LegalStatus::Final { judicial_review_pending: false }, retroactivity: Retroactivity::None,
        jurisdiction: Jurisdiction::Ica, record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([source()]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(source()), source_restrictions.clone())]),
        confidentiality: source_restrictions.label.clone(), rights: source_restrictions.rights.clone(), existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    let id = fact.id();
    let witness = hash(format!("witness:{}", plan.name).as_bytes());
    let history = LegalHistory::from_admitted(vec![AdmittedLegalVersion { fact, admitted_sequence, ordinal: 0,
        available_to_decider: AvailabilityTime::at(issued), witness: LegalWitness { digest: witness, invalidated_at_sequence: None } }]).unwrap();
    let selected = visible(history.project_interval(&world(), plan.period, legal_cut, &reader.context()).unwrap()).unwrap();
    let clause = ClauseId::parse(&format!("CLAUSE-{}", plan.name)).unwrap();
    let handoff = RateBasisHandoff::new(world(), RateBasisMovement {
        carrier: "C000001".into(), origin: "synthetic-origin".into(), destination: "synthetic-destination".into(),
        service_or_tariff_item: RateBasisService::TariffItem(plan.item.into()),
        customer_scope: RateBasisCustomerScope::AllCustomers("declared customers".into()),
        effective: RateBasisInterval::new(plan.period.start().unix_seconds(), plan.period.end().unix_seconds()).unwrap(),
    }, RateBasisKnowledgeCut { anchor: legal_cut.anchor().clone(), sequence: legal_cut.sequence(), at_unix_seconds: legal_cut.at().unix_seconds() },
        plan.disposition, vec![RateBasisEvidence {
            original_tag: Some("synthetic classification".into()), source_vintage: "v1".into(),
            receipt: "rcpt_revcos".parse().unwrap(), receipt_digest: witness,
            source_digest: RateBasisSourceDigest::Sha256(*source().as_bytes()), locator: Some(locator.clone()),
            authority: Some(RateBasisAuthority { fact: RuntimeId::parse(&id.to_string()).unwrap(), clause: clause.clone(),
                status: RateBasisAuthorityStatus::Operative }),
        }]).unwrap();
    (RevenueBasisBinding { id: scope(plan.name), handoff, clauses: vec![RevenueClauseBinding { clause, fact: id,
        locator, text_sha256: source() }], revenue: None },
        RevenueBasisSelection { id: scope(plan.name), legal_sources: vec![selected], revenue: None })
}
