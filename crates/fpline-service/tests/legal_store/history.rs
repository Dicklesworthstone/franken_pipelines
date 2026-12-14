use super::*;

#[test]
fn rate_question_uses_only_the_pinned_history_and_current_disclosure() {
    use fpline_service::{FilingReadConfig, FilingReader, ServiceRequest};
    use fpline_envelope::{ExitCode, JsonValue};
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let a = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 1300), LegalStatus::EffectiveSubjectToRefund);
    let sources = [&inputs[0], &inputs[1], &inputs[2]];
    let b = LegalFact::supersede(&a, rate_spec(&sources, &inputs[3], 2, 4300, span(1100, 1300),
        LegalStatus::Final { judicial_review_pending: true }),
        LegalChange::StatusTransition, BTreeSet::new(), &Label::public()).unwrap();
    let first = rig.admit(&a, vec![&inputs[0]], &inputs[1], "subject-to-refund", 100);
    let second = rig.admit(&b, sources.to_vec(), &inputs[3], "review-pending", 200);
    let configure = |rig: &mut Rig| {
        let reader = FilingReader {
            scope: FilingDecisionScope { context: id("CELL-FIL"), ..rig.scope.clone() },
            purpose: id("analysis"), usage: rig.fixture.usage.clone(),
        };
        rig.node.configure_filing_reads(FilingReadConfig::new(registry(),
            rig.fixture.disclosure.clone(), BTreeMap::from([(id("reader"), reader)])).unwrap()).unwrap();
    };
    configure(&mut rig);
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let ask = |rig: &mut Rig, anchor: &str, fact: LegalFactId| {
        let reply = rig.node.dispatch(ServiceRequest {
            credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: "question.run".into(), idempotency_key: None, args: BTreeMap::from([
                ("question_id".into(), JsonValue::string("Q-RATES-04")),
                ("legal_fact_id".into(), JsonValue::string(fact.to_string())),
                ("as_of".into(), JsonValue::string(anchor)),
            ]),
        });
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let data = reply.envelope.data();
        assert_eq!(data["authority_unchanged"], JsonValue::Bool(true));
        assert_eq!(data["pinned_anchor"], JsonValue::string(anchor));
        let JsonValue::Array(steps) = &data["steps"] else { panic!("steps required") };
        assert_eq!(steps.len(), 1);
        steps[0].get("envelope").unwrap().clone()
    };
    let initial = ask(&mut rig, &first.anchor, a.id());
    let data = initial.get("data").unwrap();
    for field in ["claim_id", "exposure_low_cents", "exposure_high_cents"] {
        assert_eq!(data.get(field), Some(&JsonValue::Null));
    }
    let JsonValue::Array(segments) = data.get("segments").unwrap() else { panic!("missing history") };
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].get("rate").unwrap().get("mantissa"), Some(&JsonValue::string("4300")));
    let direct = rig.node.dispatch(ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "legal.exposure.show".into(), idempotency_key: None, args: BTreeMap::from([
            ("legal_fact_id".into(), JsonValue::string(a.id().to_string())),
            ("as_of".into(), JsonValue::string(&first.anchor)),
        ]),
    });
    assert_eq!(direct.exit, ExitCode::Ok, "{}", direct.human);
    assert_eq!(direct.envelope.data().get("segments"), data.get("segments"));
    assert_eq!(segments[0].get("effective_subject_to_refund"), Some(&JsonValue::Bool(true)));
    assert_eq!(segments[0].get("legal_status_sufficient_without_exposure"), Some(&JsonValue::Bool(false)));
    assert_eq!(segments[0].get("refund_conditions"), Some(&JsonValue::Array(vec![JsonValue::string("refund-condition")])));
    let updated = ask(&mut rig, &second.anchor, a.id());
    let JsonValue::Array(segments) = updated.get("data").unwrap().get("segments").unwrap() else { panic!("missing history") };
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[1].get("legal_fact_id"), Some(&JsonValue::string(b.id().to_string())));
    let future = ask(&mut rig, &first.anchor, b.id());
    assert!(future.get("data").unwrap().get("segments").is_none());

    let show = |rig: &mut Rig, anchor: Option<&str>, fact: LegalFactId, extra: &[(&str, JsonValue)]| {
        let mut args = BTreeMap::from([("legal_fact_id".into(), JsonValue::string(fact.to_string()))]);
        if let Some(anchor) = anchor { args.insert("as_of".into(), JsonValue::string(anchor)); }
        args.extend(extra.iter().map(|(key, value)| (key.to_string(), value.clone())));
        rig.node.dispatch(ServiceRequest {
            credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: "legal.show".into(), idempotency_key: None, args,
        })
    };
    let first_cut = Some(first.anchor.as_str());
    let second_cut = Some(second.anchor.as_str());
    let plain = show(&mut rig, second_cut, a.id(), &[]);
    assert_eq!(plain.exit, ExitCode::Ok, "{}", plain.human);
    let fact = &plain.envelope.data()["fact"];
    assert_eq!(fact.get("legal_fact_id"), Some(&JsonValue::string(a.id().to_string())));
    let payload = fact.get("payload").unwrap();
    assert_eq!(payload.get("kind"), Some(&JsonValue::string("rate")));
    assert_eq!(payload.get("rate").unwrap().get("mantissa"), Some(&JsonValue::string("4300")));
    for field in ["versions", "segments", "version_count", "next_offset"] {
        assert!(!plain.envelope.data().contains_key(field));
    }
    let page = |offset| [("history", JsonValue::Bool(true)), ("limit", JsonValue::unsigned(1)),
        ("row_offset", JsonValue::unsigned(offset))];
    let early = show(&mut rig, first_cut, a.id(), &page(0));
    assert_eq!(early.envelope.data()["version_count"], JsonValue::unsigned(1));
    let start = show(&mut rig, second_cut, a.id(), &page(0));
    let end = show(&mut rig, second_cut, a.id(), &page(1));
    let (start, end) = (start.envelope.data(), end.envelope.data());
    assert_eq!(start["version_count"], JsonValue::unsigned(2));
    assert_eq!(start["versions"], JsonValue::Array(vec![fact.clone()]));
    assert_eq!(start["next_offset"], JsonValue::unsigned(1));
    assert_eq!(end["next_offset"], JsonValue::Null);
    assert_eq!(start["selection_digest"], end["selection_digest"]);
    assert_eq!(start["segments"], end["segments"]);
    let JsonValue::Array(parts) = &start["segments"] else { panic!("missing intervals") };
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].get("legal_fact_id"), fact.get("legal_fact_id"));
    assert_eq!(parts[1].get("legal_fact_id"), Some(&JsonValue::string(b.id().to_string())));
    let JsonValue::Array(last) = &end["versions"] else { panic!("missing versions") };
    assert_eq!(last.len(), 1);
    assert_eq!(last[0].get("legal_fact_id"), parts[1].get("legal_fact_id"));

    let timestamp = |seconds| JsonValue::Number(at(seconds).unix_seconds().to_string());
    let effective = ("as_effective", timestamp(1150));
    let then = show(&mut rig, second_cut, a.id(), &[effective.clone(), ("as_known", timestamp(100))]);
    let now = show(&mut rig, second_cut, a.id(), std::slice::from_ref(&effective));
    assert_eq!(then.envelope.data()["selected"].get("legal_fact_id"), parts[0].get("legal_fact_id"));
    assert_eq!(now.envelope.data()["selected"].get("legal_fact_id"), parts[1].get("legal_fact_id"));
    let refused = |reply: fpline_service::ServiceReply, code| {
        assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
        for field in ["fact", "selected", "segments", "versions"] {
            assert!(!reply.envelope.data().contains_key(field));
        }
    };
    refused(show(&mut rig, second_cut, a.id(), &[effective, ("as_known", timestamp(201))]), 208);
    refused(show(&mut rig, None, a.id(), &page(1)), 201);
    refused(show(&mut rig, second_cut, a.id(), &[("limit", JsonValue::unsigned(1))]), 201);
    refused(show(&mut rig, first_cut, b.id(), &page(0)), 222);
    let unknown = LegalFactId::parse(&format!("lf_{}", hash(b"unknown legal record"))).unwrap();
    refused(show(&mut rig, second_cut, unknown, &page(0)), 222);
    rig.fixture.current_rights.clear();
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    configure(&mut rig);
    assert_eq!(ask(&mut rig, &first.anchor, a.id()), future);
    refused(show(&mut rig, second_cut, a.id(), &page(1)), 222);
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn native_legal_commit_replays_exact_rate_and_causal_sources_after_restart() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A]);
    let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A]);
    let fact = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    let source_refs = rig.source_refs();
    let filing_head = rig.node.ledger().head(ContextId::CellFil);
    let first = rig.admit(&fact, vec![&inputs[0]], &inputs[1], "rate-a", 100);
    assert!(!first.already_prepared);
    assert_eq!(first.receipt.fact, fact.id());
    assert_eq!(first.receipt.committed.context, ContextId::CellReg);
    assert_eq!(first.receipt.committed.seq, 1);
    assert_eq!(first.receipt.record_time, evidence(100));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil), filing_head);
    let original = selected(&rig, &first.anchor, 100, span(1100, 1200));
    assert_eq!(timeline(&original), vec![(span(1100, 1200), fact.id(), final_status())]);
    assert_eq!(original.selection.cut().sequence(), first.receipt.committed.seq);
    assert_eq!(original.selection.cut().anchor().as_str(), first.anchor);
    let view = original.selection.segments()[0].view();
    let LegalPayloadView::Rate { schedule, component, value, minimum, maximum } = view.payload()
        else { panic!("retained rate payload expected") };
    assert_eq!(schedule, &id("FT")); assert_eq!(component, &id("usage"));
    assert_eq!(value, &Price::new(Ccy::Usd, 4300, 4, common::energy(1).kind_and_basis()).unwrap());
    assert!(minimum.is_none() && maximum.is_none());
    assert_eq!(view.provenance().sources, BTreeSet::from([sha(SOURCE_A), sha(EVIDENCE_A)]));
    assert_eq!(view.status_witness().unwrap().receipt, first.receipt.committed.digest);
    assert_eq!(original.selection.sources().len(), 1);
    let admitted = &original.selection.sources()[0];
    assert_eq!(admitted.fact(), fact.id());
    assert_eq!(admitted.admitted_sequence(), first.receipt.committed.seq);
    assert_eq!(admitted.status_witness(), first.receipt.committed.digest);
    assert_eq!(admitted.available_to_decider(), AvailabilityTime::at(at(100)));
    let actual_sources: BTreeSet<_> = original.evidence_refs.iter().copied()
        .filter(|reference| reference.context == ContextId::CellSrc).collect();
    assert_eq!(actual_sources, source_refs);
    assert!(original.evidence_refs.contains(&first.receipt.committed));
    assert_eq!(original.sources.len(), 2);
    for (index, input) in inputs.iter().enumerate() {
        let source = original.sources.iter().find(|source|
            source.source_sha256 == input.metadata().source_sha256).unwrap();
        let raw = input.receipt().raw.as_ref().unwrap();
        assert_eq!(source.fact, fact.id()); assert_eq!(source.cas_root, raw.cas_root);
        assert_eq!(source.content_digest, raw.content_digest); assert_eq!(source.committed, input.receipt().committed);
        assert_eq!(source.authority_witness, index == 1);
        assert_eq!(source.endpoint, input.metadata().endpoint); assert_eq!(source.retrieved_at, input.receipt().retrieved_at);
    }
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    rig.time(200);
    let retry = visible(rig.write(&fact, vec![&inputs[0]], &inputs[1], "rate-a",
        AvailabilityTime::at(at(100))).unwrap());
    assert!(retry.already_prepared); assert_eq!(retry.receipt, first.receipt);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    rig = rig.reopen();
    let replay = selected(&rig, &first.anchor, 100, span(1100, 1200));
    assert_eq!(replay.selection, original.selection); assert_eq!(replay.evidence_refs, original.evidence_refs);
    let retry = visible(rig.write(&fact, vec![&inputs[0]], &inputs[1], "rate-a",
        AvailabilityTime::at(at(100))).unwrap());
    assert!(retry.already_prepared); assert_eq!(retry.receipt, first.receipt);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn corrections_preserve_the_original_anchor_and_native_knowledge_cut() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let a = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 2000), final_status());
    let b_sources = [&inputs[0], &inputs[1], &inputs[2]];
    let b = LegalFact::supersede(&a,
        rate_spec(&b_sources, &inputs[3], 2, 4000, span(1000, 2000), final_status()),
        LegalChange::Correction, BTreeSet::new(), &Label::public()).unwrap();
    let first = rig.admit(&a, vec![&inputs[0]], &inputs[1], "original", 100);
    let original = selected(&rig, &first.anchor, 100, span(1100, 1200));
    let second = rig.admit(&b, b_sources.to_vec(), &inputs[3], "correction", 200);
    assert_eq!(second.receipt.committed.seq, first.receipt.committed.seq + 1);
    assert_eq!(selected(&rig, &first.anchor, 200, span(1100, 1200)).selection.segments()[0].view().id(), a.id());
    assert_eq!(selected(&rig, &second.anchor, 150, span(1100, 1200)).selection.segments()[0].view().id(), a.id());
    let corrected = selected(&rig, &second.anchor, 200, span(1100, 1200));
    assert_eq!(timeline(&corrected), vec![(span(1100, 1200), b.id(), final_status())]);
    assert_eq!(corrected.selection.segments()[0].view().history(), &[a.id()]);
    assert_eq!(corrected.selection.segments()[0].view().status_witness().unwrap().receipt, second.receipt.committed.digest);
    assert!(corrected.evidence_refs.contains(&first.receipt.committed));
    assert!(corrected.evidence_refs.contains(&second.receipt.committed));
    rig = rig.reopen();
    assert_eq!(selected(&rig, &first.anchor, 100, span(1100, 1200)).selection, original.selection);
    assert_eq!(selected(&rig, &second.anchor, 200, span(1100, 1200)).selection, corrected.selection);
}

#[test]
fn complete_interval_selection_preserves_status_boundaries_and_refuses_gaps() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let a = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 1300), LegalStatus::EffectiveSubjectToRefund);
    let b_sources = [&inputs[0], &inputs[1], &inputs[2]];
    let status = LegalStatus::Final { judicial_review_pending: true };
    let b = LegalFact::supersede(&a, rate_spec(&b_sources, &inputs[3], 2, 4300, span(1100, 1300), status),
        LegalChange::StatusTransition, BTreeSet::new(), &Label::public()).unwrap();
    rig.admit(&a, vec![&inputs[0]], &inputs[1], "subject-to-refund", 100);
    let commit = rig.admit(&b, b_sources.to_vec(), &inputs[3], "review-pending", 200);
    let selection = selected(&rig, &commit.anchor, 200, span(1050, 1250));
    assert_eq!(timeline(&selection), vec![
        (span(1050, 1100), a.id(), LegalStatus::EffectiveSubjectToRefund),
        (span(1100, 1250), b.id(), status),
    ]);
    for segment in selection.selection.segments() {
        assert_eq!(segment.view().query_cut(), Some(selection.selection.cut()));
        assert_eq!(segment.view().refund_conditions(), &BTreeSet::from([id("refund-condition")]));
    }
    assert_eq!(timeline(&selected(&rig, &commit.anchor, 200, span(1100, 1250))), vec![(span(1100, 1250), b.id(), status)]);
    for requested in [span(900, 1050), span(1250, 1400), span(900, 1400)] {
        let error = visible(rig.read(&commit.anchor, 200, requested).unwrap()).unwrap_err();
        assert_eq!(error.refusal_code(), Some(222));
    }
}

#[test]
fn overlapping_unsuperseded_instruments_refuse_the_entire_request() {
    let mut rig = Rig::new(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let inputs = rig.inputs(&[SOURCE_A, EVIDENCE_A, SOURCE_B, EVIDENCE_B]);
    let a = rate(&[&inputs[0]], &inputs[1], 1, 4300, span(1000, 1300), final_status());
    let b = rate(&[&inputs[2]], &inputs[3], 2, 4000, span(1200, 1400), final_status());
    let first = rig.admit(&a, vec![&inputs[0]], &inputs[1], "first-root", 100);
    let second = rig.admit(&b, vec![&inputs[2]], &inputs[3], "competing-root", 200);
    assert_eq!(selected(&rig, &first.anchor, 100, span(1050, 1250)).selection.segments()[0].view().id(), a.id());
    assert_eq!(selected(&rig, &second.anchor, 200, span(1050, 1200)).selection.segments()[0].view().id(), a.id());
    let error = visible(rig.read(&second.anchor, 200, span(1050, 1250)).unwrap()).unwrap_err();
    assert_eq!(error.refusal_code(), Some(222));
    rig = rig.reopen();
    assert_eq!(visible(rig.read(&second.anchor, 200, span(1050, 1250)).unwrap()).unwrap_err().refusal_code(), Some(222));
}
