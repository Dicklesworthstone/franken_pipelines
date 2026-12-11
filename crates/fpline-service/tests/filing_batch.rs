//! Real governor/extractor/history/CAS/ledger on synthetic .invalid bytes.
//! Issuer and availability handoffs are explicit fixtures, never live evidence.
#![cfg(feature = "m0")]
mod filing_batch_common;

use std::collections::{BTreeMap, BTreeSet};
use filing_batch_common::*;
use fpline_claim::*;
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_envelope::JsonValue;
use fpline_filing::{admission::{FilingAdmissionContext, admit_xbrl_observation}, extract::{CellStatus, extract_xbrl}};
use fpline_harvest::SourceOperation;
use fpline_ledger::ContextId;
use fpline_service::{CallerSurface, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
    filing_store::{FilingAvailabilityEvidence, FilingBatchCommit, FilingRead, FilingStoreError, RetainedFilingSource, XbrlBatchWrite},
    harvest_store::CapturedBytes};
use fpline_time::AvailabilityTime;

fn visible<T: std::fmt::Debug>(value: Projected<T>) -> T {
    match value { Projected::Visible(value) => value, other => panic!("visible synthetic owner result required: {other:?}") }
}
fn scope() -> FilingDecisionScope {
    FilingDecisionScope { world: world(), context: id("CELL-FIL"), principal: id("reader"),
        observation_policy: digest("synthetic original-decider policy") }
}
fn credential(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester,
        ServiceRoleCap::OperatorRead, ServiceRoleCap::PublicRead]), CallerSurface::Service, "fplined", 501)
}
fn current_anchor(node: &mut ServiceNode, credential: &SessionCredential) -> String {
    node.dispatch(ServiceRequest { credential: credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "anchor.show".into(), args: BTreeMap::<String, JsonValue>::new(), idempotency_key: None })
        .envelope.anchor().unwrap().to_owned()
}
fn prepare(xml: &str, exact: bool) -> (Fixture, FilingAdmissionContext, LegalFact) {
    let mut fixture = fixture_with_material(xml.as_bytes(), exact);
    let (admission, act) = handoff(xml.as_bytes(), SourceRestrictions { label: Label::public(), rights: fixture.request_spec.material_rights.clone() });
    grant_archives(&mut fixture, xml.as_bytes(), &request(), &admission, &act);
    (fixture, admission, act)
}
fn capture_on(node: &mut ServiceNode, fixture: &Fixture, xml: &str) -> CapturedBytes {
    node.with_governed_capture(id("reader"), config(), at(0), |store| Ok(capture(store, fixture, xml.as_bytes()))).unwrap()
}
fn owner_evidence(raw: &CapturedBytes) -> FilingAvailabilityEvidence {
    // This synthetic owner explicitly interprets retained material as its
    // delivery witness. No acquisition/record clock supplies this time.
    FilingAvailabilityEvidence { witness: RetainedFilingSource { raw: raw.receipt().raw.clone().unwrap(),
        committed: raw.receipt().committed }, available_to_decider: AvailabilityTime::at(at(5)), public_at: None }
}
fn admit(node: &mut ServiceNode, credential: &SessionCredential, fixture: &Fixture, raw: &CapturedBytes,
    admission: &FilingAdmissionContext, act: &LegalFact, key: &str,
) -> Result<Projected<FilingBatchCommit>, FilingStoreError> {
    with_parser(|taxonomy, mapping| node.admit_captured_xbrl(credential, 501, &scope(), &XbrlBatchWrite {
        key, capture: raw, taxonomy, mapping, request: &request(), respondent: &respondent(), admission,
        convention: convention(), filing_act: act, sender_taint: &Label::public(), evidence: owner_evidence(raw),
    }, &registry(), &fixture.context()))
}
fn expected_views(fixture: &Fixture, xml: &str, admission: &FilingAdmissionContext, act: &LegalFact) -> Vec<FilingFactView> {
    let restrictions = SourceRestrictions { label: Label::public(), rights: fixture.request_spec.material_rights.clone() };
    with_parser(|taxonomy, mapping| {
        let extracted = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, mapping, &request()).unwrap();
        let mut values = Vec::new();
        for cell in extracted.cells() {
            for occurrence in 0..cell.facts().len() {
                let value = admit_xbrl_observation(&extracted, cell.rule_id(), occurrence, &respondent(), admission,
                    convention(), &registry(), act, &restrictions, &Label::public()).unwrap();
                values.push(visible(value.fact().project(&fixture.context()).unwrap()).unwrap());
            }
        }
        values.sort_by(|a, b| a.id().cmp(b.id())); values
    })
}
fn select(node: &ServiceNode, credential: &SessionCredential, fixture: &Fixture, view: &FilingFactView,
    anchor: &str, decided_at: i64,
) -> Result<Projected<Result<FilingSelection, FilingQueryError>>, FilingStoreError> {
    node.read_admitted_filing(credential, 501, &scope(), &FilingRead {
        anchor: anchor.into(), decided_at: at(decided_at), cell: view.key().cell.clone(), parser: view.extraction().clone(),
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(at(decided_at))), mode: FilingReadMode::Operational,
        require_fact: Some(view.id().clone()),
    }, &registry(), &fixture.context())
}

#[test]
fn one_atomic_sequence_retains_every_observation_and_replays_after_restart() {
    let path = scratch("canonical-batch"); let clock = Clock::new(0); let xml = source("-0012.3400", "");
    let (mut fixture, admission, act) = prepare(&xml, true);
    let mut node = node(&path, &clock); let session = credential(&mut node);
    let raw = capture_on(&mut node, &fixture, &xml); let prior = current_anchor(&mut node, &session);
    fixture.set_time(10); clock.set(10); fixture.usage.form = DisclosureForm::TypedValue;
    let first = visible(admit(&mut node, &session, &fixture, &raw, &admission, &act, "all-observations").unwrap());
    assert!(!first.already_prepared); assert_eq!(first.receipts.len(), 3);
    assert!(first.receipts.iter().all(|receipt| receipt.committed == first.receipts[0].committed));
    assert_eq!(first.cells.iter().find(|cell| cell.rule_id == "Absent").unwrap().status, CellStatus::Absent);
    let batch = &node.ledger().batches_for(ContextId::CellFil)[0];
    let ordinals: Vec<_> = batch.deltas.iter().enumerate().filter(|(_, delta)| delta.kind == "filing.admitted").map(|(ordinal, _)| ordinal).collect();
    assert_eq!(ordinals, [1, 4, 7]); assert_eq!(node.ledger().head(ContextId::CellFil).seq, 1);
    fixture.set_time(20); clock.set(20);
    let expected = expected_views(&fixture, &xml, &admission, &act);
    for view in &expected {
        let selection = visible(select(&node, &session, &fixture, view, &first.anchor, 20).unwrap()).unwrap();
        assert_eq!(selection.fact(), view); assert_eq!(selection.admission_witness(), raw.receipt().raw.as_ref().unwrap().content_digest);
        assert!(selection.public_proof().is_none()); selection.require_operational().unwrap();
        assert!(matches!(select(&node, &session, &fixture, view, &prior, 20).unwrap(), Projected::NotFound | Projected::Visible(Err(_))));
    }
    let amount = expected.iter().find(|view| view.raw_token() == "-0012.3400").unwrap();
    assert!(matches!(amount.value(), FilingValueView::ReportedMoney { amount, .. } if amount.minor == -1234 && amount.scale == 4));
    assert!(expected.iter().any(|view| view.raw_token() == "  " && matches!(view.value(), FilingValueView::Nil { reason } if reason.as_str() == "xbrl-blank")));
    assert!(expected.iter().any(|view| matches!(view.value(), FilingValueView::Nil { reason } if reason.as_str() == "xsi-nil")));
    drop(node);
    let mut reopened = filing_batch_common::node(&path, &clock); let session = credential(&mut reopened);
    let roots = reopened.cas().published_roots().clone(); let heads = reopened.ledger().all_heads();
    let replay = visible(admit(&mut reopened, &session, &fixture, &raw, &admission, &act, "all-observations").unwrap());
    assert!(replay.already_prepared); assert_eq!(replay.receipts, first.receipts); assert_eq!(replay.input_digest, first.input_digest);
    assert_eq!(reopened.cas().published_roots(), &roots); assert_eq!(reopened.ledger().all_heads(), heads);
    for view in &expected { assert_eq!(visible(select(&reopened, &session, &fixture, view, &first.anchor, 20).unwrap()).unwrap().fact(), view); }
    let mut changed_evidence = owner_evidence(&raw);
    changed_evidence.available_to_decider = AvailabilityTime::at(at(6));
    let changed = with_parser(|taxonomy, mapping| reopened.admit_captured_xbrl(&session, 501, &scope(), &XbrlBatchWrite {
        key: "all-observations", capture: &raw, taxonomy, mapping, request: &request(), respondent: &respondent(),
        admission: &admission, convention: convention(), filing_act: &act, sender_taint: &Label::public(), evidence: changed_evidence,
    }, &registry(), &fixture.context()));
    assert!(matches!(changed, Err(FilingStoreError::Conflict(_))));
    assert!(admit(&mut reopened, &session, &fixture, &raw, &admission, &act, "same-facts-new-key").is_err());
    assert_eq!(reopened.cas().published_roots(), &roots); assert_eq!(reopened.ledger().all_heads(), heads);
}

#[test]
fn a_late_conflicting_observation_rejects_the_whole_batch_before_writes() {
    let path = scratch("canonical-batch-conflict"); let clock = Clock::new(0);
    let xml = source("1.00", r#"<t:Nil contextRef="c" unitRef="usd" decimals="INF">8</t:Nil>"#);
    let (mut fixture, admission, act) = prepare(&xml, true);
    let mut node = node(&path, &clock); let session = credential(&mut node); let raw = capture_on(&mut node, &fixture, &xml);
    fixture.set_time(10); clock.set(10); fixture.usage.form = DisclosureForm::TypedValue;
    let roots = node.cas().published_roots().clone(); let heads = node.ledger().all_heads();
    assert!(matches!(admit(&mut node, &session, &fixture, &raw, &admission, &act, "conflict"), Err(FilingStoreError::Admission(_))));
    assert_eq!(node.ledger().all_heads(), heads); assert_eq!(node.cas().published_roots(), &roots);
}

#[test]
fn material_permissions_survive_restart_and_fresh_audits_preserve_semantic_replay() {
    for exact in [false, true] {
        let path = scratch(if exact { "material-overlap" } else { "prospective-material" });
        let clock = Clock::new(0); let xml = source("12.34", "");
        let (mut fixture, admission, act) = prepare(&xml, exact);
        let original_rights = fixture.request_spec.material_rights.clone();
        let mut node = node(&path, &clock); let session = credential(&mut node); let original = capture_on(&mut node, &fixture, &xml);
        let handle = original.receipt().raw.clone().unwrap(); let replay = fixture.request().replay_open().unwrap();
        let material = fixture.catalog.bind_source("fixture.one", fixture.sources[0].artifact_scope(), Digest::from_bytes(sha256_bytes(xml.as_bytes()))).unwrap();
        let material_request = replay.replay_material(material.clone()).unwrap();
        if !exact {
            fixture.set_time(2); clock.set(2); fixture.usage.form = DisclosureForm::TypedValue;
            let roots = node.cas().published_roots().clone();
            assert!(admit(&mut node, &session, &fixture, &original, &admission, &act, "unbound").is_err());
            assert_eq!(node.ledger().head(ContextId::CellFil).seq, 0); assert_eq!(node.cas().published_roots(), &roots);
            let mut usage = fixture.usage.sources[&fixture.sources[0].rights()].clone(); usage.byte_objects.insert(material.rights().source);
            fixture.usage.sources.insert(material.rights(), usage);
            let mut permission = fixture.spec.permissions.iter().find(|p| p.operation == SourceOperation::ReplayOpen).unwrap().clone();
            permission.source = material.clone(); permission.rights.source = material.rights(); permission.rights.id = id("explicit.batch-material.replay");
            permission.rights.byte_objects.insert(material.rights().source);
            fixture.current_rights.push(permission.rights.clone()); fixture.spec.permissions.push(permission);
            fixture.request_spec.material_rights = original_rights.join(&RightsManifest::new([material.rights()]).unwrap()).unwrap();
            grant_archives(&mut fixture, xml.as_bytes(), &request(), &admission, &act);
            fixture.spec.epoch += 1; fixture.refresh_disclosure(2); fixture.set_time(3); clock.set(3); fixture.usage.form = DisclosureForm::Artifact;
            node.with_governed_capture(id("reader"), config(), at(0), |store|
                store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(3))).unwrap();
        }
        fixture.set_time(5); clock.set(5); fixture.usage.form = DisclosureForm::Artifact;
        let bound = visible(node.with_governed_capture(id("reader"), config(), at(0), |store|
            store.read_material(&handle, &replay, &material_request, &fixture.catalog, &fixture.policy(), &fixture.context())).unwrap());
        assert_eq!(bound.admission().sequence, original.admission().sequence);
        assert_eq!(bound.admission().available_to_decider, original.admission().available_to_decider);
        let original_policy_cut = bound.evidence().material_policy_cut().unwrap();
        if exact { assert_eq!(original_policy_cut, original.receipt().committed); }
        fixture.set_time(10); clock.set(10); fixture.usage.form = DisclosureForm::TypedValue;
        let first = visible(admit(&mut node, &session, &fixture, &bound, &admission, &act, "material-batch").unwrap());
        let events: Vec<_> = node.ledger().batches_for(ContextId::CellFil)[0].deltas.iter().filter(|d| d.kind == "filing.admitted").collect();
        assert!(events.iter().all(|delta| delta.refs.contains(&original_policy_cut) && delta.refs.contains(&original.receipt().committed)));
        drop(node); fixture.set_time(20); clock.set(20); fixture.usage.form = DisclosureForm::Artifact;
        let mut reopened = filing_batch_common::node(&path, &clock); let session = credential(&mut reopened);
        // Same grants, new durable policy epoch. Its audit-only fence must not
        // remove a genuine source dependency from the original request identity.
        fixture.spec.epoch += 1; fixture.refresh_disclosure(if exact { 2 } else { 3 });
        reopened.with_governed_capture(id("reader"), config(), at(0), |store|
            store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(20))).unwrap();
        fixture.set_time(22); clock.set(22);
        let fresh = visible(reopened.with_governed_capture(id("reader"), config(), at(0), |store|
            store.read_material(&handle, &replay, &material_request, &fixture.catalog, &fixture.policy(), &fixture.context())).unwrap());
        assert_ne!(fresh.evidence().material_binding().unwrap().fingerprint, bound.evidence().material_binding().unwrap().fingerprint);
        assert_ne!(fresh.evidence().material_policy_cut(), bound.evidence().material_policy_cut());
        fixture.usage.form = DisclosureForm::TypedValue;
        let roots = reopened.cas().published_roots().clone(); let heads = reopened.ledger().all_heads();
        let replayed = visible(admit(&mut reopened, &session, &fixture, &fresh, &admission, &act, "material-batch").unwrap());
        assert!(replayed.already_prepared); assert_eq!(replayed.receipts, first.receipts); assert_eq!(replayed.input_digest, first.input_digest);
        assert_eq!(reopened.cas().published_roots(), &roots); assert_eq!(reopened.ledger().all_heads(), heads);
        for view in expected_views(&fixture, &xml, &admission, &act) {
            assert_eq!(visible(select(&reopened, &session, &fixture, &view, &first.anchor, 22).unwrap()).unwrap().fact(), &view);
        }
    }
}

#[test]
fn authentication_and_global_clock_preflight_refuse_without_new_cas_or_authority() {
    let path = scratch("batch-owner-clock"); let clock = Clock::new(0); let xml = source("7.00", "");
    let (mut fixture, admission, act) = prepare(&xml, true);
    let mut node = node(&path, &clock); let raw = capture_on(&mut node, &fixture, &xml);
    let denied = node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::FilingWrite, ServiceRoleCap::OperatorRead]),
        CallerSurface::Service, "fplined", 501);
    fixture.set_time(10); clock.set(10); fixture.usage.form = DisclosureForm::TypedValue;
    let roots = node.cas().published_roots().clone(); let heads = node.ledger().all_heads();
    assert!(matches!(admit(&mut node, &denied, &fixture, &raw, &admission, &act, "missing-harvester"), Err(FilingStoreError::Authorization(_))));
    assert_eq!(node.cas().published_roots(), &roots); assert_eq!(node.ledger().all_heads(), heads);
    let session = credential(&mut node);
    fixture.spec.epoch += 1; fixture.refresh_disclosure(2); fixture.set_time(20); clock.set(20);
    node.with_governed_capture(id("reader"), config(), at(0), |store|
        store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(20))).unwrap();
    let roots = node.cas().published_roots().clone(); let heads = node.ledger().all_heads();
    fixture.set_time(10); clock.set(10);
    assert!(matches!(admit(&mut node, &session, &fixture, &raw, &admission, &act, "before-other-head"),
        Err(FilingStoreError::Clock(_))));
    assert_eq!(node.cas().published_roots(), &roots); assert_eq!(node.ledger().all_heads(), heads);
    fixture.set_time(30); clock.set(30);
    let first = visible(admit(&mut node, &session, &fixture, &raw, &admission, &act, "after-other-head").unwrap());
    fixture.spec.epoch += 1; fixture.refresh_disclosure(3); fixture.set_time(40); clock.set(40);
    node.with_governed_capture(id("reader"), config(), at(0), |store|
        store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(40))).unwrap();
    drop(node); fixture.set_time(50); clock.set(50);
    let mut reopened = filing_batch_common::node(&path, &clock); let session = credential(&mut reopened);
    for view in expected_views(&fixture, &xml, &admission, &act) {
        assert_eq!(visible(select(&reopened, &session, &fixture, &view, &first.anchor, 50).unwrap()).unwrap().fact(), &view);
    }
}
