use super::*;

fn archive_roots(rig: &Rig, committed: ContextRef) -> BTreeSet<Digest> {
    let roots = rig.node.ledger().batches_for(ContextId::CellReg).iter()
        .find(|batch| batch.seq == committed.seq).unwrap().deltas.iter()
        .filter_map(|delta| delta.cas_root).collect::<BTreeSet<_>>();
    assert!(!roots.is_empty()); roots
}
fn withhold(rig: &Rig, roots: &BTreeSet<Digest>) {
    for root in roots {
        let path = rig.node.cas().root_path(*root);
        std::fs::rename(&path, path.with_extension("withheld")).unwrap();
        assert!(rig.node.cas().get_verified(*root).is_err());
    }
}
fn archive_denied(fact: &LegalFact, context: &ViewContext<'_>) {
    match fact.project_archive(context) {
        Err(ClaimError::Refused(refusal)) => assert_eq!(refusal.code.number(), 344),
        Ok(Projected::NotFound) => {},
        other => panic!("canonical legal archive was not denied: {other:?}"),
    }
}

#[test]
fn typed_permission_and_raw_byte_grants_do_not_authorize_a_canonical_legal_archive() {
    for revoke_artifact_form in [false, true] {
        let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]); let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
        let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
        rig.time(100);
        // The current recipient can see the typed rate and both captured byte
        // objects, but the canonical record is a separate whole-body object.
        assert_eq!(visible(fact.project(&rig.fixture.context()).unwrap()).unwrap().id(), fact.id());
        if revoke_artifact_form {
            rig.grant_archive(&fact);
            for grant in &mut rig.fixture.current_rights { grant.forms.remove(&DisclosureForm::Artifact); }
            rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        }
        archive_denied(&fact, &rig.fixture.context());
        let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
        assert!(matches!(rig.write(&fact, vec![&inputs[0]], &inputs[1], "archive-grant",
            AvailabilityTime::at(at(100))).unwrap(), Projected::NotFound));
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
        for grant in &mut rig.fixture.current_rights { grant.forms.insert(DisclosureForm::Artifact); }
        rig.grant_archive(&fact);
        let archive = visible(fact.project_archive(&rig.fixture.context()).unwrap()).unwrap();
        assert_eq!(archive.digest(), fact.id().digest()); assert_eq!(hash(archive.body()), fact.id().digest());
        fact.verify_storage_disclosure(archive.disclosure_for_storage()).unwrap();
        let committed = visible(rig.write(&fact, vec![&inputs[0]], &inputs[1], "archive-grant",
            AvailabilityTime::at(at(100))).unwrap());
        assert_eq!(selected(&rig, &committed.anchor, 100, span(1100, 1200)).selection.segments()[0].view().id(), fact.id());
        // A TypedValue read is its own delivery form. It must not expose an
        // Artifact merely because an archive was admitted earlier.
        for grant in &mut rig.fixture.current_rights { grant.forms.remove(&DisclosureForm::Artifact); }
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        assert_eq!(selected(&rig, &committed.anchor, 100, span(1100, 1200)).selection.segments()[0].view().id(), fact.id());
        archive_denied(&fact, &rig.fixture.context());
    }
}

#[test]
fn revoked_source_permissions_hide_both_raw_and_legal_archive_failures() {
    for revoke_witness in [false, true] {
        let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]); let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
        let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
        let commit = rig.admit(&fact, vec![&inputs[0]], &inputs[1], "guarded", 100);
        assert_eq!(selected(&rig, &commit.anchor, 100, span(1100, 1200)).selection.segments()[0].view().id(), fact.id());
        let source = if revoke_witness { sha(EVIDENCE_A) } else { sha(SOURCE_A) };
        let mut removed = 0;
        for grant in &mut rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                removed += usize::from(grant.forms.remove(&DisclosureForm::TypedValue));
            }
        }
        assert!(removed > 0); rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        let heads = rig.node.ledger().all_heads(); let published = rig.node.cas().published_roots().clone();
        assert!(matches!(rig.read(&commit.anchor, 100, span(1100, 1200)).unwrap(), Projected::NotFound));
        let mut damaged = archive_roots(&rig, commit.receipt.committed);
        damaged.extend(inputs.iter().map(|capture| capture.receipt().raw.as_ref().unwrap().cas_root));
        withhold(&rig, &damaged);
        assert!(matches!(rig.read(&commit.anchor, 100, span(1100, 1200)).unwrap(), Projected::NotFound));
        // Exact retry is also a read of sensitive retained authority. A revoked
        // material grant cannot turn corruption into an identifying diagnostic.
        assert!(matches!(rig.write(&fact, vec![&inputs[0]], &inputs[1], "guarded",
            AvailabilityTime::at(at(100))).unwrap(), Projected::NotFound));
        rig = rig.reopen();
        assert!(matches!(rig.read(&commit.anchor, 100, span(1100, 1200)).unwrap(), Projected::NotFound));
        let expected_published: BTreeSet<_> = published.difference(&damaged).copied().collect();
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &expected_published);
    }
}

#[test]
fn intrinsic_legal_confidentiality_is_checked_from_metadata_before_archive_reads() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]); let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
    let mut spec = rate_spec(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let commit = rig.admit(&fact, vec![&inputs[0]], &inputs[1], "private-authority", 100);
    let archive = visible(fact.project_archive(&rig.fixture.context()).unwrap()).unwrap();
    assert_eq!(archive.disclosure_for_storage().label, Label::new([Restriction::Internal]).unwrap());
    rig.fixture.entitlements.clear(); rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    assert!(matches!(rig.read(&commit.anchor, 100, span(1100, 1200)).unwrap(), Projected::NotFound));
    let roots = archive_roots(&rig, commit.receipt.committed); withhold(&rig, &roots);
    // Source objects are still readable and the complete record is withheld.
    for capture in &inputs { assert!(rig.node.cas().get_verified(capture.receipt().raw.as_ref().unwrap().cas_root).is_ok()); }
    assert!(matches!(rig.read(&commit.anchor, 100, span(1100, 1200)).unwrap(), Projected::NotFound));
    let missing = LegalRead { anchor: commit.anchor, decided_at: at(100),
        instrument: id("absent-instrument"), effective: span(1100, 1200) };
    assert!(matches!(rig.node.read_admitted_legal(&rig.credential, 501, &rig.scope, &missing,
        &registry(), &rig.fixture.context()).unwrap(), Projected::NotFound));
}

#[test]
fn read_scope_and_delivery_form_cannot_be_relabelled_by_the_caller() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]); let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
    let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    let commit = rig.admit(&fact, vec![&inputs[0]], &inputs[1], "read-boundary", 100);
    let read = LegalRead { anchor: commit.anchor, decided_at: at(100), instrument: id("synthetic-rate"), effective: span(1100, 1200) };
    let public_only = rig.node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Service, "fplined", 501);
    assert!(rig.node.read_admitted_legal(&public_only, 501, &rig.scope, &read, &registry(), &rig.fixture.context()).is_err());
    let mut foreign = rig.scope.clone(); foreign.world = WorldId::parse("shp.other").unwrap();
    assert!(rig.node.read_admitted_legal(&rig.credential, 501, &foreign, &read, &registry(), &rig.fixture.context()).is_err());
    for form in [DisclosureForm::Artifact, DisclosureForm::Receipt, DisclosureForm::FreeText] {
        rig.fixture.usage.form = form;
        assert!(rig.node.read_admitted_legal(&rig.credential, 501, &rig.scope, &read, &registry(), &rig.fixture.context()).is_err());
    }
}

#[test]
fn generic_diff_and_log_cannot_disclose_source_bound_legal_identities() {
    use fpline_envelope::{ExitCode, JsonValue};
    use fpline_service::{ServiceReply, ServiceRequest};

    fn call(rig: &mut Rig, verb: &str, args: BTreeMap<String, JsonValue>) -> ServiceReply {
        rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501,
            audience: "fplined".into(), verb: verb.into(), args, idempotency_key: None })
    }

    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]);
    let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
    let before = call(&mut rig, "anchor.show", BTreeMap::new());
    assert_eq!(before.exit, ExitCode::Ok, "{}", before.human);
    let from = before.envelope.anchor().unwrap().to_owned();
    let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    let committed = rig.admit(&fact, vec![&inputs[0]], &inputs[1], "private-generic-metadata", 100);
    assert_eq!(selected(&rig, &committed.anchor, 100, span(1100, 1200)).selection.segments()[0].view().id(), fact.id());
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();

    let mut withheld_roots = BTreeSet::new();
    for phase in 0..3 {
        if phase == 1 {
            let source = inputs[0].metadata().source_sha256;
            for grant in &mut rig.fixture.current_rights {
                if grant.source.source.as_bytes() == source.as_bytes() {
                    grant.forms.remove(&DisclosureForm::TypedValue);
                }
            }
            rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
            assert!(matches!(rig.read(&committed.anchor, 100, span(1100, 1200)).unwrap(), Projected::NotFound));
        }
        if phase == 2 {
            let mut damaged = archive_roots(&rig, committed.receipt.committed);
            damaged.insert(inputs[0].receipt().raw.as_ref().unwrap().cas_root);
            withhold(&rig, &damaged);
            withheld_roots.extend(damaged);
            rig = rig.reopen();
        }
        for (key, value) in [("subject", fact.id().to_string()),
            ("kind", "legal.admitted".into()), ("kind", "legal.admitted.fact-archive".into())] {
            let reply = call(&mut rig, "anchor.diff", BTreeMap::from([
                ("from".into(), JsonValue::string(&from)),
                ("to".into(), JsonValue::string(&committed.anchor)),
                (key.into(), JsonValue::string(value)), ("limit".into(), JsonValue::unsigned(1)),
            ]));
            assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
            assert_eq!(reply.envelope.data()["entries"], JsonValue::Array(vec![]));
            assert_eq!(reply.envelope.data()["counts"], JsonValue::Object(BTreeMap::new()));
            assert_eq!(reply.envelope.data()["delta_count"], JsonValue::unsigned(0));
            assert_eq!(reply.envelope.data()["seen_delta_count"], JsonValue::unsigned(0));
            assert_eq!(reply.envelope.data()["complete"], JsonValue::Bool(true));
            assert_eq!(reply.envelope.data()["next_cursor"], JsonValue::Null);
        }
        let reply = call(&mut rig, "log.show", BTreeMap::from([
            ("context".into(), JsonValue::string("CELL-REG")), ("limit".into(), JsonValue::unsigned(1)),
        ]));
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        assert_eq!(reply.envelope.data()["batches"], JsonValue::Array(vec![]));
        assert_eq!(reply.envelope.data()["next_cursor"], JsonValue::Null);
    }
    let expected_roots: BTreeSet<_> = roots.difference(&withheld_roots).copied().collect();
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &expected_roots);
}
