#![allow(dead_code)]
//! Synthetic admitted issuer histories and extraction receipts. No source here
//! is an official captured notice, tariff record or independent row oracle.
use fpline_claim::*;
use fpline_claim::rate_basis::*;
use fpline_money::{Ccy, Price};
use fpline_tariff::*;
use fpline_time::{AvailabilityTime, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{BasisDefinition, BasisId, BasisRow, Digest, KindAndBasis, LiqBasis, RuntimeId, Source, Unit, WorldId, hash};
use std::collections::{BTreeMap, BTreeSet};

pub const YEAR: i32 = 2025;
pub const DAY: i64 = 86_400;
pub fn scope(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
pub fn digest(value: &str) -> Digest { hash(value.as_bytes()) }
pub fn world() -> WorldId { WorldId::parse("shp.tariffmovement").unwrap() }
pub fn source() -> SourceSha256 {
    SourceSha256::parse_hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").unwrap()
}
pub fn period() -> TimeInterval { index_period(YEAR, 0).unwrap() }
pub fn due() -> Instant { period().start() }
pub fn cut() -> QueryCut {
    QueryCut::new(RuntimeId::parse("anc_movement").unwrap(), 50,
        due().checked_add_seconds(90 * DAY).unwrap()).unwrap()
}
pub fn interval(start: Instant, end: Instant) -> TimeInterval { TimeInterval::new(start, end).unwrap() }
pub fn movement(span: TimeInterval) -> RateBasisMovement {
    RateBasisMovement {
        carrier: "C001060".into(), origin: "PT-SyntheticOrigin".into(),
        destination: "PT-SyntheticDestination".into(),
        service_or_tariff_item: RateBasisService::TariffItem("Item 12".into()),
        customer_scope: RateBasisCustomerScope::Specific("synthetic committed shippers".into()),
        effective: RateBasisInterval::new(span.start().unix_seconds(), span.end().unix_seconds()).unwrap(),
    }
}
pub fn movement_span(value: &RateBasisMovement) -> TimeInterval {
    interval(Instant::from_unix_seconds(value.effective.start_unix_seconds()),
        Instant::from_unix_seconds(value.effective.end_unix_seconds()))
}
pub fn barrel() -> BasisRow {
    BasisRow::new(BasisId::new("BASE-BBL-60F-GSV").unwrap(), Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Gsv60F),
        Source::new("synthetic:movement-barrel", digest("synthetic:movement-barrel")).unwrap()).unwrap()
}
pub fn price(units: i128) -> Price {
    Price::new(Ccy::Usd, units, 4,
        KindAndBasis { kind: "liq_volume", basis: barrel().id().clone() }).unwrap()
}
pub fn rights_source(name: &str) -> SourceRights {
    SourceRights { source: digest(name), terms: digest(&format!("synthetic terms {name}")) }
}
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
pub fn reader(internal_access: bool, sources: &[SourceRights]) -> Disclosure {
    let principal = scope("movement-reviewer");
    let purpose = scope("tariff-movement-review");
    let viewer = ViewerContext::from_resolved(world(), Recipient::Principal(principal.clone()),
        purpose.clone(), cut().at());
    let mut usage = DisclosureUse { venue: DisclosureVenue::Internal(scope("movement-review")),
        form: DisclosureForm::TypedValue, sources: BTreeMap::new() };
    let validity = interval(Instant::from_unix_seconds(0), Instant::from_unix_seconds(4_000_000_000));
    let entitlements = if internal_access { vec![EntitlementGrant {
        id: scope("movement-internal"), principal, world: world(),
        compartments: Label::new([Restriction::Internal]).unwrap(),
        purposes: BTreeSet::from([purpose]), access: EntitlementAccess::Content, validity,
    }] } else { vec![] };
    let grants = sources.iter().enumerate().map(|(index, source)| {
        usage.sources.insert(*source, SourceUse::default());
        RightsGrant {
            id: scope(&format!("movement-source-{index}")), source: *source, world: world(),
            recipients: BTreeSet::from([viewer.recipient().clone()]),
            purposes: BTreeSet::from([viewer.purpose().clone()]),
            venues: BTreeSet::from([usage.venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue]), fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(), validity,
        }
    }).collect();
    let policy = DisclosurePolicy::new(1, vec![(world(), Label::public())], entitlements, grants).unwrap();
    Disclosure { viewer, policy, usage }
}
pub fn visible<T, E>(value: Projected<Result<T, E>>) -> Result<T, E> {
    match value {
        Projected::Visible(result) => result,
        _ => panic!("expected an authorized materialized result"),
    }
}
pub fn admitted(sequence: u64) -> FilingAdmission {
    FilingAdmission {
        sequence, ordinal: 0,
        available_to_decider: AvailabilityTime::at(due().checked_add_seconds(-DAY).unwrap()),
        witness: digest(&format!("synthetic movement admission {sequence}")),
        restrictions: SourceRestrictions { label: Label::public(), rights: RightsManifest::default() },
    }
}
pub fn legal_selection(
    name: &str, authority: (LegalKind, Issuer), payload: LegalPayload,
    intervals: (TimeInterval, TimeInterval), status: LegalStatus,
    rights: RightsManifest, reader: &Disclosure,
) -> LegalIntervalSelection {
    let (effective, selected) = intervals;
    let version = legal_version(name, authority, payload, effective, status, rights, 1);
    let history = LegalHistory::from_admitted(vec![version]).unwrap();
    visible(history.project_interval(&world(), selected, &cut(), &reader.context()).unwrap()).unwrap()
}
pub fn legal_version(
    name: &str, authority: (LegalKind, Issuer), payload: LegalPayload,
    effective: TimeInterval, status: LegalStatus, rights: RightsManifest, sequence: u64,
) -> AdmittedLegalVersion {
    let (kind, issuer) = authority;
    let at = effective.start().checked_add_seconds(-10 * DAY).unwrap();
    let published = at.checked_add_seconds(1).unwrap();
    let act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: scope("synthetic-issuer"), role: scope("synthetic-source-owner"), world: world(),
        at, receipt: digest(&format!("synthetic issuer act {name}")), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(at)).unwrap();
    let restrictions = SourceRestrictions { label: Label::public(), rights: rights.clone() };
    let fact = LegalFact::from_admitted_act(LegalFactSpec {
        kind, issuer, instrument: LegalInstrument {
            identity: scope(name), version: scope(&format!("v{sequence}")), locator: format!("synthetic/{name}/clause"),
        },
        act, payload,
        time: LegalTime::new(SupportedTime::at(at), effective, AvailabilityTime::at(published),
            TimeEvidence::new(TimeSource::Filing, published, Some(0)).unwrap()),
        status, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Ica,
        record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([source()]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(source()), restrictions)]),
        confidentiality: Label::public(), rights, existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    let mut witness = format!("synthetic status witness {name}");
    if sequence != 1 { witness.push_str(&format!(" v{sequence}")); }
    AdmittedLegalVersion {
        fact, admitted_sequence: sequence, ordinal: 0, available_to_decider: AvailabilityTime::at(published),
        witness: LegalWitness { digest: digest(&witness),
            invalidated_at_sequence: None },
    }
}
pub fn basis(
    name: &str, kind: RateBasisKind, movement: &RateBasisMovement, status: LegalStatus,
    rights: RightsManifest, reader: &Disclosure,
) -> SelectedMovementBasis {
    let selected = legal_selection(name, (LegalKind::Order, Issuer::Ferc),
        LegalPayload::clause(format!("synthetic basis for {kind}"), source()).unwrap(),
        (movement_span(movement), movement_span(movement)), status, rights, reader);
    let citations = selected.segments().iter().enumerate().map(|(index, segment)| {
        let view = segment.view();
        RateBasisEvidence {
            original_tag: Some(format!("synthetic owner-selected {kind}")),
            source_vintage: view.instrument().version.as_str().to_owned(),
            receipt: format!("rcpt_{name}_{index}").parse().unwrap(),
            receipt_digest: view.status_witness().unwrap().receipt,
            source_digest: RateBasisSourceDigest::Blake3(view.id().digest()),
            locator: Some(view.instrument().locator.clone()),
            authority: Some(RateBasisAuthority {
                fact: RuntimeId::parse(&view.id().to_string()).unwrap(),
                clause: "CLAUSE-synthetic-basis".parse().unwrap(),
                // This owner assertion cannot substitute for the actual status.
                status: RateBasisAuthorityStatus::Operative,
            }),
        }
    }).collect();
    let handoff = RateBasisHandoff::new(world(), movement.clone(), RateBasisKnowledgeCut {
        anchor: cut().anchor().clone(), sequence: cut().sequence(), at_unix_seconds: cut().at().unix_seconds(),
    }, RateBasisDisposition::Supported(kind), citations).unwrap();
    SelectedMovementBasis { handoff, sources: vec![selected] }
}
pub fn change_basis_kind(selected: &mut SelectedMovementBasis, kind: RateBasisKind) {
    selected.handoff = RateBasisHandoff::new(selected.handoff.world().clone(),
        selected.handoff.movement().clone(), selected.handoff.cut().clone(),
        RateBasisDisposition::Supported(kind), selected.handoff.evidence().to_vec()).unwrap();
}
pub fn mutate_basis_evidence(
    selected: &mut SelectedMovementBasis, change: impl FnOnce(&mut Vec<RateBasisEvidence>),
) {
    let mut citations = selected.handoff.evidence().to_vec();
    change(&mut citations);
    selected.handoff = RateBasisHandoff::new(selected.handoff.world().clone(),
        selected.handoff.movement().clone(), selected.handoff.cut().clone(),
        selected.handoff.disposition().clone(), citations).unwrap();
}
pub fn tariff_price(
    name: &str, kind: LegalKind, movement: &RateBasisMovement, units: i128,
    effective: TimeInterval, status: LegalStatus, reader: &Disclosure,
) -> SelectedTariffPrice {
    let schedule = scope("synthetic-schedule");
    let component = scope("synthetic-oil-rate");
    let issuer = if kind == LegalKind::Order { Issuer::Ferc }
        else { Issuer::Transporter(scope(&movement.carrier)) };
    let payload = LegalPayload::rate(schedule.clone(), component.clone(), price(units), None, None).unwrap();
    let selection = legal_selection(name, (kind, issuer), payload, (effective, movement_span(movement)),
        status, RightsManifest::default(), reader);
    SelectedTariffPrice { movement: movement.clone(), selection, schedule, component, denominator: barrel() }
}
pub fn notice(movement: &RateBasisMovement, mantissa: i128, reader: &Disclosure) -> SelectedIndexNotice {
    let accession = scope("synthetic-index-notice");
    let version = scope("v1");
    let selection = legal_selection(accession.as_str(), (LegalKind::Notice, Issuer::Ferc),
        LegalPayload::clause("synthetic published six-decimal notice".into(), source()).unwrap(),
        (period(), movement_span(movement)), LegalStatus::Final { judicial_review_pending: false },
        RightsManifest::default(), reader);
    let multiplier = NoticeMultiplier::from_decimal(mantissa, 6,
        SourceIdentity::new(format!("{accession}/{version}"), selection.fingerprint()).unwrap()).unwrap();
    SelectedIndexNotice { selection, accession, version, index_year: YEAR, multiplier, admission: admitted(3) }
}
pub struct Fixture {
    pub spec: MovementCeilingSpec,
    pub reader: Disclosure,
}
pub fn fixture() -> Fixture { fixture_starting_at(due()) }
pub fn fixture_starting_at(start: Instant) -> Fixture {
    let reader = reader(true, &[]);
    let current = movement(interval(start, period().end()));
    let prior = movement(interval(index_period(YEAR - 1, 0).unwrap().start(), start));
    let status = LegalStatus::Final { judicial_review_pending: false };
    let current_basis = basis("current-basis", RateBasisKind::Index, &current, status,
        RightsManifest::default(), &reader);
    let previous_basis = basis("previous-basis", RateBasisKind::Index, &prior, status,
        RightsManifest::default(), &reader);
    let prior_ceiling = tariff_price("prior-ceiling", LegalKind::IndexCeiling, &prior, 13_906,
        movement_span(&prior), status, &reader);
    let prior_rate = tariff_price("prior-rate", LegalKind::RateComponent, &prior, 3_200,
        movement_span(&prior), status, &reader);
    let proposed_rate = tariff_price("proposed-rate", LegalKind::RateComponent, &current, 3_200,
        period(), status, &reader);
    let spec = MovementCeilingSpec {
        basis: current_basis, seed: MovementCeilingSeed::Indexed {
            previous_basis, prior_ceiling: Box::new(prior_ceiling), prior_rate,
        },
        proposed_rate: Some(proposed_rate), grandfathered_floor: None,
        notice: Some(notice(&current, 1_019_976, &reader)), index_year: YEAR,
        reporting_utc_offset_seconds: 0, evaluated_at: due().checked_add_seconds(30 * DAY).unwrap(),
        admission: admitted(2), rules: CeilingRules::v1(), sender: Label::public(),
    };
    Fixture { spec, reader }
}
pub fn assess(fixture: &Fixture) -> MovementCeiling {
    visible(assess_movement(&fixture.spec, &fixture.reader.context()).unwrap()).unwrap()
}
pub fn view(fixture: &Fixture) -> MovementCeilingView {
    visible(assess(fixture).project(&fixture.reader.context()).unwrap()).unwrap()
}
pub fn error(fixture: &Fixture) -> MovementError {
    match visible(assess_movement(&fixture.spec, &fixture.reader.context()).unwrap()) {
        Ok(_) => panic!("expected a typed movement refusal"),
        Err(error) => error,
    }
}
pub fn set_index_amounts(fixture: &mut Fixture, prior_ceiling_units: i128, prior_rate_units: i128, factor: i128) {
    let MovementCeilingSeed::Indexed { previous_basis, prior_ceiling, prior_rate } = &mut fixture.spec.seed else {
        panic!("indexed fixture required");
    };
    let previous = previous_basis.handoff.movement().clone();
    let status = LegalStatus::Final { judicial_review_pending: false };
    **prior_ceiling = tariff_price("prior-ceiling", LegalKind::IndexCeiling, &previous, prior_ceiling_units,
        movement_span(&previous), status, &fixture.reader);
    *prior_rate = tariff_price("prior-rate", LegalKind::RateComponent, &previous, prior_rate_units,
        movement_span(&previous), status, &fixture.reader);
    fixture.spec.notice = Some(notice(fixture.spec.basis.handoff.movement(), factor, &fixture.reader));
}
pub fn set_proposed(fixture: &mut Fixture, units: i128, effective_start: Instant) {
    let movement = fixture.spec.basis.handoff.movement().clone();
    fixture.spec.proposed_rate = Some(tariff_price("proposed-rate", LegalKind::RateComponent, &movement,
        units, interval(effective_start, period().end()),
        LegalStatus::Final { judicial_review_pending: false }, &fixture.reader));
}
pub fn set_floor(fixture: &mut Fixture, units: i128) {
    let movement = fixture.spec.basis.handoff.movement().clone();
    fixture.spec.grandfathered_floor = Some(tariff_price("grandfathered-floor", LegalKind::Order, &movement,
        units, period(), LegalStatus::Final { judicial_review_pending: false }, &fixture.reader));
}
