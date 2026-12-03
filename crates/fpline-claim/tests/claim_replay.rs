//! Cold Claim restoration requires independently replayed numerical execution.
//! These are synthetic owner admissions, not source authentication or gate runs.
mod common;
mod records_common;
mod filing_common;

use common::{digest, energy, interval, request, scope, time};
use filing_common as fc;
use records_common::{Disclosure, disclosure, known, legal_spec, visible};
use fpline_claim::*;
use fpline_money::{Ccy, Money};
use fpline_time::{AvailabilityTime, QuadTemporalStamp, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{ClaimId, Digest, Rational, Registry, RuntimeId, WorldId, hash};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
struct Leaf {
    value: Rational,
    cut: QueryCut,
    meaning: Meaning,
    source: ClaimId,
    review_by: Option<fpline_time::Instant>,
    metadata: RenderMetadata,
}
impl Leaf {
    fn original(value: i128) -> Self {
        Self {
            value: Rational::from_integer(value), cut: known(3, 150),
            meaning: Meaning::Energy, source: ClaimId::parse("clm_synthetic_replay_source").unwrap(),
            review_by: None,
            metadata: RenderMetadata::new("synthetic original source", "source uncertainty retained").unwrap(),
        }
    }
    fn replay(&self) -> NumericClaim {
        let evidence = Evidence::source(SourceEvidence::Measured {
            verification: digest("synthetic source-owner measurement receipt"),
            domain: scope("synthetic-replay-domain"),
        }, Purpose::Physical, scope("synthetic-replay-domain"));
        let state = ClaimState::evaluate(&evidence, &StateFacts {
            observation: Observation::Observed, assessment: EvidenceAssessment::Admitted,
            validity: interval(0, 2000), review_by: self.review_by,
            admitted_sequence: 1, availability: AvailabilityTime::at(time(0)),
            supersession: None, comparisons: vec![], settlement: SettlementEvidence::NotApplicable,
        }, &self.cut, ViewDecision::Visible);
        let cell = SupportCell::new(scope("synthetic-meter"), interval(0, 100));
        let input = ClaimInput::new(ClaimInputParts {
            evidence, state, coverage: Coverage::complete(Support::new(vec![cell.clone()]).unwrap()).unwrap(),
            validity: interval(0, 2000), dimension: common::energy_dimension(), role: InputRole::Series,
            world: fc::world(), calibration: Calibration::Uncalibrated, origin: DataOrigin::Public,
            resolution: TemporalResolution::DailyOrCoarser,
        }).unwrap();
        NumericClaim::from_admitted_proposition(input, ScalarSemantics::IntervalTotal,
            vec![(cell, self.value)], self.source.clone(), self.metadata.clone(),
            NumericProposition::new(self.meaning, PropositionBasis::NotApplicable)).unwrap()
    }
    fn restrictions(&self) -> BTreeMap<RecordInputId, SourceRestrictions> {
        BTreeMap::from([(RecordInputId::Claim(self.source.clone()), fc::restrictions())])
    }
}
fn descriptor(recorded: i64) -> ClaimDescriptor {
    ClaimDescriptor {
        subject: RecordSubject { kind: RecordSubjectKind::Meter, identity: scope("synthetic-meter") },
        time: QuadTemporalStamp::new(interval(0, 100), SupportedTime::new(time(10), time(12)).unwrap(),
            AvailabilityTime::at(time(0)), TimeEvidence::new(TimeSource::Filing, time(recorded), Some(1)).unwrap()),
        provenance: RecordProvenance::default(), authority: ClaimAuthority::Computed, forecast: None,
        additional_label: Label::public(), rights: RightsManifest::new([]).unwrap(), existence: Existence::ContentOnly,
    }
}
fn legacy_record(leaf: &Leaf, recorded: i64) -> Claim {
    Claim::from_numeric(leaf.replay(), descriptor(recorded), leaf.restrictions(), &Label::public()).unwrap()
}
fn shown<T: std::fmt::Debug>(rendered: Rendered<T>) -> T {
    match rendered { Rendered::Value { value, .. } => value, other => panic!("expected value: {other:?}") }
}
fn archive(claim: &Claim, reader: &Disclosure, meaning: Meaning) -> RecordArchive {
    shown(visible(claim.project_archive(&reader.context(), &request(meaning, meaning)).unwrap()).unwrap())
}
fn projection(claim: &Claim, reader: &Disclosure, meaning: Meaning) -> Rendered<NumericSeriesView> {
    visible(claim.project(&reader.context(), &request(meaning, meaning)).unwrap()).unwrap()
}
fn expected_id(body: &[u8]) -> ClaimId {
    ClaimId::parse(&format!("clm_{}", hash(body))).unwrap()
}
fn qualification(leaf: &Leaf, receipt: &str) -> QualifiedTransform {
    let registry = common::registry();
    let id = TransformId::parse("transform.additive_union").unwrap();
    registry.qualify(&id, &TransformWitness {
        registry_digest: registry.digest(), contract_digest: registry.contract(&id).unwrap().digest(),
        receipt: digest(receipt), status: QualificationStatus::Passed, validity: interval(0, 2000),
        scope: scope("synthetic-replay-domain"), purpose: Purpose::Physical,
        admitted_sequence: 1, availability: AvailabilityTime::at(time(0)),
    }, &leaf.cut).unwrap()
}

#[test]
fn claim_only_archive_restores_exact_identity_after_the_original_is_discarded() {
    let leaf = Leaf::original(6978);
    let reader = disclosure(&fc::world(), false);
    let (id, body, expected) = {
        let mut descriptor = descriptor(20);
        descriptor.authority = ClaimAuthority::Attested {
            role: scope("synthetic-reviewer"), person: scope("fixture-person"),
            scope: scope("synthetic-replay-domain"), receipt: digest("synthetic attestation receipt"),
        };
        descriptor.forecast = Some(RuntimeId::parse("fc_synthetic_replay").unwrap());
        let original = Claim::from_numeric(leaf.replay(), descriptor, leaf.restrictions(), &Label::public()).unwrap();
        let saved = archive(&original, &reader, Meaning::Energy);
        assert_eq!(saved.kind(), RecordArchiveKind::Claim);
        assert_eq!(saved.id(), original.id().as_str());
        assert_eq!(saved.world(), &fc::world());
        assert_eq!(saved.digest(), original.digest());
        assert!(saved.body().starts_with(b"fpline.claim-record/1\0"));
        (original.id().clone(), saved.into_body(), projection(&original, &reader, Meaning::Energy))
    };
    let restored = Claim::restore_replayed(&id, &fc::world(), &body, leaf.replay(), None).unwrap();
    assert!(restored.verify_identity());
    assert_eq!(restored.id(), &id);
    assert_eq!(restored.digest(), hash(&body));
    assert_eq!(projection(&restored, &reader, Meaning::Energy), expected);
    assert_eq!(archive(&restored, &reader, Meaning::Energy).body(), body);
}

#[test]
fn replay_must_match_value_cut_state_proposition_source_and_actual_transform_receipts() {
    let leaf = Leaf::original(7);
    let reader = disclosure(&fc::world(), false);
    let (id, body) = {
        let original = legacy_record(&leaf, 20);
        (original.id().clone(), archive(&original, &reader, Meaning::Energy).into_body())
    };
    let mut value = leaf.clone(); value.value = Rational::from_integer(8);
    let mut cut = leaf.clone(); cut.cut = known(4, 150);
    let mut state = leaf.clone(); state.review_by = Some(time(150));
    let mut proposition = leaf.clone(); proposition.meaning = Meaning::Other;
    let mut source = leaf.clone(); source.source = ClaimId::parse("clm_another_replay_source").unwrap();
    let mut metadata = leaf.clone();
    metadata.metadata = RenderMetadata::new("different source vintage", "different admitted uncertainty").unwrap();
    for different in [value, cut, state, proposition, source, metadata] {
        assert!(matches!(Claim::restore_replayed(&id, &fc::world(), &body, different.replay(), None),
            Err(RecordError::Invalid(_))));
    }

    let execute = |receipt: &str| {
        let input = leaf.replay();
        NumericClaim::additive_union(&[&input], &qualification(&leaf, receipt),
            TemporalResolution::DailyOrCoarser).unwrap()
    };
    let (derived_id, derived_body) = {
        let derived = Claim::from_numeric(execute("synthetic transform receipt A"), descriptor(20),
            leaf.restrictions(), &Label::public()).unwrap();
        (derived.id().clone(), archive(&derived, &reader, Meaning::Energy).into_body())
    };
    let replayed = Claim::restore_replayed(&derived_id, &fc::world(), &derived_body,
        execute("synthetic transform receipt A"), None).unwrap();
    assert_eq!(archive(&replayed, &reader, Meaning::Energy).body(), derived_body);
    // All three have the same scalar. Neither omitting the executed transform
    // nor replacing its qualification receipt reproduces the archived result.
    assert!(Claim::restore_replayed(&derived_id, &fc::world(), &derived_body, leaf.replay(), None).is_err());
    assert!(Claim::restore_replayed(&derived_id, &fc::world(), &derived_body,
        execute("synthetic transform receipt B"), None).is_err());
}

#[test]
fn corrections_require_the_exact_immediate_predecessor_and_restore_sender_taint() {
    let leaves = [Leaf::original(7), Leaf::original(9), Leaf::original(11)];
    let authorized = disclosure(&fc::world(), true);
    let archives = {
        let first = legacy_record(&leaves[0], 20);
        let second = Claim::supersede(&first, leaves[1].replay(), descriptor(25), leaves[1].restrictions(),
            &Label::new([Restriction::Internal]).unwrap()).unwrap();
        let third = Claim::supersede(&second, leaves[2].replay(), descriptor(30), leaves[2].restrictions(),
            &Label::public()).unwrap();
        [&first, &second, &third].into_iter().map(|claim| (
            claim.id().clone(), archive(claim, &authorized, Meaning::Energy).into_body(),
        )).collect::<Vec<_>>()
    };
    let first = Claim::restore_replayed(&archives[0].0, &fc::world(), &archives[0].1,
        leaves[0].replay(), None).unwrap();
    assert_eq!(Claim::restore_replayed(&archives[1].0, &fc::world(), &archives[1].1,
        leaves[1].replay(), None).unwrap_err().refusal_code(), Some(108));
    let unrelated = legacy_record(&Leaf::original(8), 20);
    assert_eq!(Claim::restore_replayed(&archives[1].0, &fc::world(), &archives[1].1,
        leaves[1].replay(), Some(&unrelated)).unwrap_err().refusal_code(), Some(108));
    let second = Claim::restore_replayed(&archives[1].0, &fc::world(), &archives[1].1,
        leaves[1].replay(), Some(&first)).unwrap();
    assert_eq!(Claim::restore_replayed(&archives[2].0, &fc::world(), &archives[2].1,
        leaves[2].replay(), Some(&first)).unwrap_err().refusal_code(), Some(108));
    let third = Claim::restore_replayed(&archives[2].0, &fc::world(), &archives[2].1,
        leaves[2].replay(), Some(&second)).unwrap();
    assert_eq!(second.supersedes(), Some(first.id()));
    assert_eq!(third.supersedes(), Some(second.id()));
    assert_eq!(archive(&third, &authorized, Meaning::Energy).body(), archives[2].1);
    assert_eq!(Claim::restore_replayed(&archives[0].0, &fc::world(), &archives[0].1,
        leaves[0].replay(), Some(&first)).unwrap_err().refusal_code(), Some(108));
    let revoked = disclosure(&fc::world(), false);
    assert!(matches!(third.project(&revoked.context(), &request(Meaning::Energy, Meaning::Energy)).unwrap(),
        Projected::NotFound));
    assert!(matches!(third.project_archive(&revoked.context(), &request(Meaning::Energy, Meaning::Energy)).unwrap(),
        Projected::NotFound));
}

#[test]
fn identity_world_and_strict_body_failures_are_distinct_from_numerical_replay() {
    let leaf = Leaf::original(7);
    let reader = disclosure(&fc::world(), false);
    let (id, body) = {
        let original = legacy_record(&leaf, 20);
        (original.id().clone(), archive(&original, &reader, Meaning::Energy).into_body())
    };
    let wrong_id = ClaimId::parse(&format!("clm_{}", digest("wrong expected Claim identity"))).unwrap();
    assert!(matches!(Claim::restore_replayed(&wrong_id, &fc::world(), &body, leaf.replay(), None),
        Err(RecordError::Invalid(_))));
    assert_eq!(Claim::restore_replayed(&id, &WorldId::parse("shp.other").unwrap(), &body,
        leaf.replay(), None).unwrap_err().refusal_code(), Some(305));

    let mut trailing = body.clone(); trailing.push(0);
    let truncated = body[..body.len() - 1].to_vec();
    let mut future_version = body.clone();
    future_version[b"fpline.claim-record/".len()] = b'9';
    let mut malformed_subject = body.clone();
    malformed_subject[b"fpline.claim-record/1\0".len()] = 255;
    // Recompute the expected hash for each malformed body so these cases reach
    // version, decoder and canonical reconstruction checks instead of only the
    // initial identity comparison.
    for malformed in [trailing, truncated, future_version, malformed_subject] {
        assert!(matches!(Claim::restore_replayed(&expected_id(&malformed), &fc::world(),
            &malformed, leaf.replay(), None), Err(RecordError::Invalid(_))));
    }
}

fn units() -> Registry { Registry::new(vec![energy(0).basis_row().clone()], vec![]).unwrap() }
fn filing_admission(sequence: u64, at: i64) -> FilingAdmission {
    FilingAdmission {
        sequence, ordinal: 0, available_to_decider: AvailabilityTime::at(time(at)),
        witness: digest(&format!("synthetic cold filing admission {sequence}")),
        restrictions: fc::restrictions(),
    }
}
fn filing_history(fact: FilingFact, order: LegalFact) -> FilingHistory {
    let input = fact.id().clone();
    FilingHistory::from_admitted(FilingDecisionScope {
        world: fc::world(), context: scope("claim-cold-replay"), principal: scope("original-decider"),
        observation_policy: digest("synthetic frozen claim replay policy"),
    }, vec![AdmittedFilingFact {
        fact, admission: filing_admission(1, 11), public_proof: None,
    }], vec![], vec![FilingOrderInputs {
        order, inputs: BTreeSet::from([input]), admission: filing_admission(2, 25), public_proof: None,
    }]).unwrap()
}
fn filing_query(order: LegalFactId) -> FilingQuery {
    FilingQuery {
        cell: fc::cell("114", "synthetic-period-expense"),
        policy: Some(FilingVintagePolicy::AsUsedBy(order)), cut: known(3, 40),
        parser: fc::parser("v1"), mode: FilingReadMode::Operational, require_fact: None,
    }
}
fn selection(history: &FilingHistory, query: &FilingQuery, reader: &Disclosure) -> FilingSelection {
    filing_visible(history.project(query, &reader.context()).unwrap()).unwrap()
}
fn filing_visible<T: std::fmt::Debug>(result: Projected<Result<T, FilingQueryError>>) -> Result<T, FilingQueryError> {
    match result { Projected::Visible(result) => result, other => panic!("expected visible filing result: {other:?}") }
}
fn filing_timing() -> FilingClaimTiming {
    FilingClaimTiming {
        collection_time: SupportedTime::new(time(20), time(21)).unwrap(),
        record_time: TimeEvidence::new(TimeSource::Filing, time(35), Some(0)).unwrap(),
        validity: interval(0, 2000), review_by: None,
    }
}
fn concept(selection: &FilingSelection, rights: SourceRights) -> FilingIntervalTotalAdmission {
    let mut admission = filing_admission(3, 30);
    admission.ordinal = 1;
    admission.witness = digest("synthetic period-expense total interpretation");
    admission.restrictions.rights = RightsManifest::new([rights]).unwrap();
    FilingIntervalTotalAdmission { fact: selection.fact().id().clone(), admission }
}
fn licensed_reader(source: SourceRights, objects: &[Digest]) -> Disclosure {
    let mut reader = disclosure(&fc::world(), false);
    reader.usage.sources.insert(source, SourceUse::default());
    let grant = RightsGrant {
        id: scope("replay-archive-grant"), source, world: fc::world(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
        venues: BTreeSet::from([reader.usage.venue.clone()]),
        forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::Artifact]),
        fields: BTreeSet::new(), byte_objects: objects.iter().copied().collect(),
        reconstruction_inputs: BTreeSet::new(), required_conditions: BTreeSet::new(),
        validity: interval(0, 2000),
    };
    reader.policy = DisclosurePolicy::new(2, vec![(fc::world(), Label::public())], vec![], vec![grant]).unwrap();
    reader
}
fn filing_numeric(selected: &FilingSelection, total: &FilingIntervalTotalAdmission, reader: &Disclosure) -> NumericClaim {
    filing_visible(selected.project_reported_numeric(&filing_timing(), total, &units(), &reader.context()).unwrap()).unwrap()
}

#[test]
fn filing_claim_cold_replay_restores_source_records_and_rechecks_current_rights() {
    let source_rights = SourceRights {
        source: digest("synthetic licensed interpretation"), terms: digest("synthetic interpretation terms"),
    };
    let public_reader = disclosure(&fc::world(), false);
    let (act_id, act_body, fact_id, fact_body, order_id, order_body, id, body, expected) = {
        let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
        spec.key.cell = fc::cell("114", "synthetic-period-expense");
        spec.value = FilingValue::money(Money::new(Ccy::Usd, 150));
        spec.raw_token = "1.50".into();
        let fact = fc::build(spec, &act);
        let mut order_spec = legal_spec(&fc::world(), 24, LegalStatus::Final { judicial_review_pending: false });
        order_spec.kind = LegalKind::Order;
        order_spec.instrument.identity = scope("synthetic-claim-replay-order");
        let order = LegalFact::from_admitted_act(order_spec, &Label::public()).unwrap();
        let act_id = act.id();
        let fact_id = fact.id().clone();
        let order_id = order.id();
        let act_body = visible(act.project_archive(&public_reader.context()).unwrap()).unwrap().into_body();
        let fact_body = visible(fact.project_archive(&public_reader.context()).unwrap()).unwrap().into_body();
        let order_body = visible(order.project_archive(&public_reader.context()).unwrap()).unwrap().into_body();
        let history = filing_history(fact, order);
        let selected = selection(&history, &filing_query(order_id), &public_reader);
        let total = concept(&selected, source_rights);
        let input_reader = licensed_reader(source_rights, &[]);
        let original = filing_visible(selected.project_reported_claim(
            &filing_timing(), &total, &units(), &input_reader.context()).unwrap()).unwrap();
        let archive_reader = licensed_reader(source_rights, &[original.digest()]);
        let saved = archive(&original, &archive_reader, Meaning::Other);
        assert_eq!(saved.kind(), RecordArchiveKind::Claim);
        assert!(saved.body().starts_with(b"fpline.claim-record/2\0"));
        let expected = projection(&original, &archive_reader, Meaning::Other);
        (act_id, act_body, fact_id, fact_body, order_id, order_body,
            original.id().clone(), saved.into_body(), expected)
    };
    // All original authority records, FilingFact, history, selection, NumericClaim
    // and Claim were dropped. Rebuild them through the actual archive/source
    // interfaces; query/admission/concept fixtures remain explicit owner inputs.
    let registry = units();
    let act = LegalFact::restore(act_id, &fc::world(), &act_body, &registry, None).unwrap();
    let fact = FilingFact::restore(&fact_id, &fc::world(), &fact_body, &registry, &act, None).unwrap();
    let order = LegalFact::restore(order_id, &fc::world(), &order_body, &registry, None).unwrap();
    let history = filing_history(fact, order);
    let selected = selection(&history, &filing_query(order_id), &public_reader);
    assert_eq!(selected.fact().id(), &fact_id);
    assert_eq!(selected.fact().raw_token(), "1.50");
    let total = concept(&selected, source_rights);
    let reader = licensed_reader(source_rights, &[hash(&body)]);
    let restored = Claim::restore_replayed(&id, &fc::world(), &body,
        filing_numeric(&selected, &total, &reader), None).unwrap();
    assert!(restored.verify_identity());
    assert_eq!(restored.id(), &id);
    assert_eq!(projection(&restored, &reader, Meaning::Other), expected);
    assert_eq!(archive(&restored, &reader, Meaning::Other).body(), body);
    let view = shown(projection(&restored, &reader, Meaning::Other));
    assert_eq!(view.values().values().next(), Some(&Rational::new(3, 2).unwrap()));
    let source = view.metadata().sources().values().next().unwrap().filing().unwrap();
    assert_eq!(source.id(), &fact_id);
    assert_eq!(source.total_admission(), &total);
    assert_eq!(source.material_availability(), AvailabilityTime::at(time(30)));
    assert!(source.material_legal_ids().contains(&act_id));
    assert!(source.material_legal_ids().contains(&order_id));

    let mut changed_map = total.clone();
    changed_map.admission.witness = digest("different valid concept interpretation receipt");
    assert!(Claim::restore_replayed(&id, &fc::world(), &body,
        filing_numeric(&selected, &changed_map, &reader), None).is_err());
    let mut different_policy = filing_query(order_id);
    different_policy.policy = Some(FilingVintagePolicy::AsOriginallyFiled);
    let other_selection = selection(&history, &different_policy, &public_reader);
    assert_eq!(other_selection.fact(), selected.fact());
    assert!(Claim::restore_replayed(&id, &fc::world(), &body,
        filing_numeric(&other_selection, &concept(&other_selection, source_rights), &reader), None).is_err());
    let mut later_cut = filing_query(order_id); later_cut.cut = known(3, 41);
    let later_selection = selection(&history, &later_cut, &public_reader);
    assert!(Claim::restore_replayed(&id, &fc::world(), &body,
        filing_numeric(&later_selection, &concept(&later_selection, source_rights), &reader), None).is_err());

    let revoked = disclosure(&fc::world(), false);
    assert!(matches!(restored.project(&revoked.context(), &request(Meaning::Other, Meaning::Other)),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    assert!(matches!(restored.project_archive(&revoked.context(), &request(Meaning::Other, Meaning::Other)),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    let wrong_world = disclosure(&WorldId::parse("shp.other").unwrap(), false);
    assert!(matches!(restored.project(&wrong_world.context(), &request(Meaning::Other, Meaning::Other)).unwrap(),
        Projected::NotFound));
}
