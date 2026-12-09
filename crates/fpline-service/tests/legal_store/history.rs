use super::*;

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
