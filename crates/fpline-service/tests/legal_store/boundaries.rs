use super::*;

#[test]
fn source_bytes_issuer_receipt_and_provenance_must_all_match() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A, SOURCE_OTHER]);
    let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A, SOURCE_OTHER]);
    let spec = rate_spec(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    let fact = LegalFact::from_admitted_act(spec.clone(), &Label::public()).unwrap();
    rig.grant_archive(&fact); rig.time(100);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    assert!(rig.write(&fact, vec![&inputs[2]], &inputs[1], "substituted-source", AvailabilityTime::at(at(100))).is_err());
    assert!(rig.write(&fact, Vec::new(), &inputs[1], "no-source", AvailabilityTime::at(at(100))).is_err());
    assert!(rig.write(&fact, vec![&inputs[0], &inputs[0]], &inputs[1], "duplicate-source", AvailabilityTime::at(at(100))).is_err());
    assert!(rig.write(&fact, vec![&inputs[0]], &inputs[0], "source-as-owner-evidence", AvailabilityTime::at(at(100))).is_err());
    let mut wrong_receipt = spec.clone();
    let mut act = wrong_receipt.act.admitted().clone(); act.receipt = hash(SOURCE_OTHER);
    wrong_receipt.act = RecordedIssuerAct::from_admitted(act, wrong_receipt.time.act_time()).unwrap();
    let wrong_receipt = LegalFact::from_admitted_act(wrong_receipt, &Label::public()).unwrap();
    rig.grant_archive(&wrong_receipt);
    assert!(rig.write(&wrong_receipt, vec![&inputs[0]], &inputs[1], "unbound-issuer-act", AvailabilityTime::at(at(100))).is_err());
    let mut absent_source = spec.clone();
    let absent = sha(b"uncaptured synthetic interpretation");
    absent_source.provenance.sources.insert(absent);
    absent_source.input_restrictions.insert(RecordInputId::Source(absent), SourceRestrictions {
        label: Label::public(), rights: RightsManifest::new([]).unwrap(),
    });
    let absent_source = LegalFact::from_admitted_act(absent_source, &Label::public()).unwrap();
    rig.grant_archive(&absent_source);
    assert!(rig.write(&absent_source, vec![&inputs[0]], &inputs[1], "unretained-provenance", AvailabilityTime::at(at(100))).is_err());
    let mut weakened = spec;
    weakened.rights = RightsManifest::new([]).unwrap();
    for restrictions in weakened.input_restrictions.values_mut() { restrictions.rights = RightsManifest::new([]).unwrap(); }
    let weakened = LegalFact::from_admitted_act(weakened, &Label::public()).unwrap();
    assert!(rig.write(&weakened, vec![&inputs[0]], &inputs[1], "stripped-rights", AvailabilityTime::at(at(100))).is_err());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn unknown_availability_is_retained_without_becoming_an_operational_rate() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]); let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
    let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    rig.grant_archive(&fact); rig.time(100);
    let commit = visible(rig.write(&fact, vec![&inputs[0]], &inputs[1], "unknown-receipt", AvailabilityTime::Unknown).unwrap());
    assert_eq!(commit.receipt.committed.context, ContextId::CellReg);
    assert_unavailable(rig.read(&commit.anchor, 100, span(1100, 1200)).unwrap());
    rig.time(1000); rig = rig.reopen();
    assert_unavailable(rig.read(&commit.anchor, 1000, span(1100, 1200)).unwrap());
}

#[test]
fn future_availability_and_publication_cannot_be_backdated_into_an_admission() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]); let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
    let spec = rate_spec(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    let fact = LegalFact::from_admitted_act(spec.clone(), &Label::public()).unwrap();
    rig.grant_archive(&fact); rig.time(100);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let future = rig.write(&fact, vec![&inputs[0]], &inputs[1], "future-receipt", AvailabilityTime::at(at(101)));
    assert!(matches!(future, Err(LegalStoreError::Capture(fpline_service::harvest_store::CaptureError::AvailabilityLookahead))));
    let mut unpublished = spec;
    unpublished.time = LegalTime::new(unpublished.time.act_time(), unpublished.time.effective(),
        AvailabilityTime::at(at(101)), unpublished.time.record_time());
    let unpublished = LegalFact::from_admitted_act(unpublished, &Label::public()).unwrap(); rig.grant_archive(&unpublished);
    assert!(rig.write(&unpublished, vec![&inputs[0]], &inputs[1], "future-publication", AvailabilityTime::at(at(100))).is_err());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn capture_dispatch_completion_and_material_permission_are_causal_dependencies() {
    for bounds in [[150, 0, 0, 0], [0, 150, 0, 0], [0, 0, 150, 0], [0, 0, 0, 150]] {
        let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]);
        let raw = rig.capture_with_bounds(SOURCE_A, 0, bounds[0], bounds[1]);
        let witness = rig.capture_with_bounds(EVIDENCE_A, 10, bounds[2], bounds[3]);
        let inputs = rig.material(&[&raw, &witness], 20);
        let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
        rig.grant_archive(&fact); rig.time(100);
        let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
        assert!(rig.write(&fact, vec![&inputs[0]], &inputs[1], "causal", AvailabilityTime::at(at(100))).is_err());
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
        rig.time(200);
        let commit = visible(rig.write(&fact, vec![&inputs[0]], &inputs[1], "causal", AvailabilityTime::at(at(200))).unwrap());
        assert_unavailable(rig.read(&commit.anchor, 199, span(1100, 1200)).unwrap());
        assert_eq!(selected(&rig, &commit.anchor, 200, span(1100, 1200)).selection.segments()[0].view().id(), fact.id());
    }
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]);
    let raw = rig.capture(SOURCE_A, 0); let witness = rig.capture(EVIDENCE_A, 10);
    let inputs = rig.material(&[&raw, &witness], 200);
    let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    rig.grant_archive(&fact); rig.time(100);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    assert!(rig.write(&fact, vec![&inputs[0]], &inputs[1], "before-material-check", AvailabilityTime::at(at(100))).is_err());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    rig.time(300);
    assert!(!visible(rig.write(&fact, vec![&inputs[0]], &inputs[1], "after-material-check", AvailabilityTime::at(at(300))).unwrap()).already_prepared);
}

#[test]
fn record_clock_uncertainty_is_not_replaced_by_observed_time() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]); let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
    let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    rig.record_bound(60);
    let commit = rig.admit(&fact, vec![&inputs[0]], &inputs[1], "uncertain-record-time", 100);
    rig.time(200);
    assert_unavailable(rig.read(&commit.anchor, 159, span(1100, 1200)).unwrap());
    let eligible = selected(&rig, &commit.anchor, 160, span(1100, 1200));
    assert_eq!(eligible.selection.segments()[0].view().id(), fact.id());
    rig = rig.reopen();
    assert_unavailable(rig.read(&commit.anchor, 159, span(1100, 1200)).unwrap());
    assert_eq!(selected(&rig, &commit.anchor, 160, span(1100, 1200)).selection, eligible.selection);
}

#[test]
fn scope_roles_uid_and_process_role_cannot_author_regulatory_history() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]); let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
    let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    rig.grant_archive(&fact); rig.time(100);
    let write = LegalWrite { key: "unauthorized", fact: &fact, sources: vec![&inputs[0]], evidence: &inputs[1],
        available_to_decider: AvailabilityTime::at(at(100)) };
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    for roles in [vec![ServiceRoleCap::FilingWrite], vec![ServiceRoleCap::Harvester], vec![ServiceRoleCap::OperatorRead]] {
        let credential = rig.node.sessions_mut().issue("reader", roles.into_iter().collect(), CallerSurface::Service, "fplined", 501);
        assert!(rig.node.admit_legal_fact(&credential, 501, &rig.scope, &write, &registry(), &rig.fixture.context()).is_err());
    }
    assert!(rig.node.admit_legal_fact(&rig.credential, 502, &rig.scope, &write, &registry(), &rig.fixture.context()).is_err());
    for variant in 0..3 {
        let mut scope = rig.scope.clone();
        match variant {
            0 => scope.context = id("CELL-FIL"),
            1 => scope.principal = id("another-reader"),
            _ => scope.world = WorldId::parse("shp.other").unwrap(),
        }
        assert!(rig.node.admit_legal_fact(&rig.credential, 501, &scope, &write, &registry(), &rig.fixture.context()).is_err());
    }
    let mut foreign_fact = rate_spec(&[&inputs[0]], &inputs[1], 2, 4300, span(1000, 2000), final_status());
    let mut act = foreign_fact.act.admitted().clone(); act.world = WorldId::parse("shp.other").unwrap();
    foreign_fact.act = RecordedIssuerAct::from_admitted(act, foreign_fact.time.act_time()).unwrap();
    let foreign_fact = LegalFact::from_admitted_act(foreign_fact, &Label::public()).unwrap();
    rig.grant_archive(&foreign_fact);
    assert!(matches!(rig.write(&foreign_fact, vec![&inputs[0]], &inputs[1], "foreign-fact", AvailabilityTime::at(at(100))),
        Err(_) | Ok(Projected::NotFound)));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    rig = rig.reopen_as(ProcessRole::Daemon);
    assert!(rig.node.admit_legal_fact(&rig.credential, 501, &rig.scope, &write, &registry(), &rig.fixture.context()).is_err());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn changed_idempotency_payload_and_unstored_predecessor_cannot_publish() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let a = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    let b_sources = [&inputs[0], &inputs[1], &inputs[2]];
    let b = LegalFact::supersede(&a, rate_spec(&b_sources, &inputs[3], 2, 4000, span(1000, 2000), final_status()),
        LegalChange::Correction, BTreeSet::new(), &Label::public()).unwrap();
    rig.grant_archive(&a); rig.grant_archive(&b); rig.time(100);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    assert!(rig.write(&b, b_sources.to_vec(), &inputs[3], "orphan-correction", AvailabilityTime::at(at(100))).is_err());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    let first = visible(rig.write(&a, vec![&inputs[0]], &inputs[1], "stable-key", AvailabilityTime::at(at(100))).unwrap());
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    rig.time(200);
    assert!(rig.write(&b, b_sources.to_vec(), &inputs[3], "stable-key", AvailabilityTime::at(at(200))).is_err());
    assert!(rig.write(&a, vec![&inputs[0]], &inputs[1], "stable-key", AvailabilityTime::at(at(99))).is_err());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(selected(&rig, &first.anchor, 100, span(1100, 1200)).selection.segments()[0].view().id(), a.id());
}
