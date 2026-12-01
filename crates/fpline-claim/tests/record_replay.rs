//! Cold restoration into the actual historical selector. Admission receipts and
//! anchors remain independently supplied handoffs; this is not a durable log test.
mod common;
mod filing_common;
mod records_common;
use common::{digest, energy, scope, time};
use filing_common as fc;
use fpline_claim::*;
use fpline_time::AvailabilityTime;
use fpline_units::Registry;
use records_common::{disclosure, known, legal_spec, visible};

fn units() -> Registry {
    Registry::new(vec![energy(0).basis_row().clone()], vec![]).unwrap()
}
fn admission(sequence: u64, at: i64) -> FilingAdmission {
    FilingAdmission {
        sequence, ordinal: 0, available_to_decider: AvailabilityTime::at(time(at)),
        witness: digest(&format!("cold replay receipt {sequence}")), restrictions: fc::restrictions(),
    }
}
fn admitted(fact: FilingFact, sequence: u64, at: i64) -> AdmittedFilingFact {
    AdmittedFilingFact { fact, admission: admission(sequence, at), public_proof: None }
}
fn projection(a: FilingFact, corrected: FilingFact, b: FilingFact, order: LegalFact) -> FilingHistory {
    let edge = FilingRevision {
        predecessor: a.id().clone(), successor: b.id().clone(), source_sha256: fc::source(),
        admission: admission(4, 21), public_proof: None,
    };
    let order = FilingOrderInputs {
        order, inputs: [a.id().clone()].into_iter().collect(),
        admission: admission(5, 25), public_proof: None,
    };
    FilingHistory::from_admitted(FilingDecisionScope {
        world: fc::world(), context: scope("cold-replay"), principal: scope("original-decider"),
        observation_policy: digest("cold replay frozen observation policy"),
    }, vec![admitted(b, 3, 21), admitted(a, 1, 11), admitted(corrected, 2, 15)],
        vec![edge], vec![order]).unwrap()
}
fn query(sequence: u64, parser: &str, policy: Option<FilingVintagePolicy>) -> FilingQuery {
    FilingQuery {
        cell: fc::cell("520", "synthetic-receipts"), cut: known(sequence, 40),
        parser: fc::parser(parser), policy, mode: FilingReadMode::Operational, require_fact: None,
    }
}
fn selections(history: &FilingHistory, queries: &[FilingQuery])
    -> Vec<Result<FilingSelection, FilingQueryError>> {
    let reader = disclosure(&fc::world(), false);
    queries.iter().map(|query| match history.project(query, &reader.context()).unwrap() {
        Projected::Visible(result) => result,
        other => panic!("expected visible cold-replay result: {other:?}"),
    }).collect()
}

#[test]
fn archived_issuer_and_filing_records_restore_the_same_pinned_query_results() {
    let world = fc::world();
    let reader = disclosure(&world, false);
    let (acts, filings, queries, expected) = {
        let (a_spec, a_act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
        let a = fc::build(a_spec.clone(), &a_act);
        let mut correction_spec = a_spec;
        correction_spec.value = FilingValue::quantity(&energy(12)).unwrap();
        correction_spec.extraction = fc::parser("v2");
        let corrected = FilingFact::reextract(&a, correction_spec, &a_act,
            &fc::restrictions(), &Label::public()).unwrap();
        let (b_spec, b_act) = fc::fixture(20, FilingVintage::Resubmitted(1), 21);
        let b = fc::build(b_spec, &b_act);
        let mut spec = legal_spec(&world, 24, LegalStatus::Final { judicial_review_pending: false });
        spec.kind = LegalKind::Order;
        spec.instrument.identity = scope("cold-replay-order");
        let order = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let queries = vec![
            query(1, "v1", Some(FilingVintagePolicy::LatestAsKnownAt(time(40)))),
            query(5, "v1", Some(FilingVintagePolicy::LatestAsKnownAt(time(40)))),
            query(5, "v1", Some(FilingVintagePolicy::AsOriginallyFiled)),
            query(5, "v2", Some(FilingVintagePolicy::AsOriginallyFiled)),
            query(5, "v1", Some(FilingVintagePolicy::AsUsedBy(order.id()))),
            query(5, "v2", Some(FilingVintagePolicy::AsUsedBy(order.id()))),
            query(5, "v1", None),
        ];
        let act_archives = [&a_act, &b_act, &order].into_iter()
            .map(|record| (record.id(), visible(record.project_archive(&reader.context()).unwrap())
                .unwrap().into_body())).collect::<Vec<_>>();
        let filing_archives = [&a, &corrected, &b].into_iter()
            .map(|record| (record.id().clone(), visible(record.project_archive(&reader.context()).unwrap())
                .unwrap().into_body())).collect::<Vec<_>>();
        let expected = selections(&projection(a, corrected, b, order), &queries);
        assert_eq!(expected[..5].iter().map(|result| fc::amount(result.as_ref().unwrap().fact()))
            .collect::<Vec<_>>(), vec![10, 20, 10, 12, 10]);
        assert_eq!(expected[5].as_ref().unwrap_err().refusal_code(), Some(201));
        assert_eq!(expected[6].as_ref().unwrap_err().refusal_code(), Some(221));
        (act_archives, filing_archives, queries, expected)
    };
    // The original records and history are gone. Only canonical bodies and
    // independently retained expected identities remain for restoration.
    let registry = units();
    let a_act = LegalFact::restore(acts[0].0, &world, &acts[0].1, &registry, None).unwrap();
    let b_act = LegalFact::restore(acts[1].0, &world, &acts[1].1, &registry, None).unwrap();
    let order = LegalFact::restore(acts[2].0, &world, &acts[2].1, &registry, None).unwrap();
    let a = FilingFact::restore(&filings[0].0, &world, &filings[0].1, &registry, &a_act, None).unwrap();
    let corrected = FilingFact::restore(&filings[1].0, &world, &filings[1].1,
        &registry, &a_act, Some(&a)).unwrap();
    let b = FilingFact::restore(&filings[2].0, &world, &filings[2].1, &registry, &b_act, None).unwrap();
    for (restored, (_, bytes)) in [&a_act, &b_act, &order].into_iter().zip(&acts) {
        assert_eq!(visible(restored.project_archive(&reader.context()).unwrap()).unwrap().body(), bytes);
    }
    for (restored, (_, bytes)) in [&a, &corrected, &b].into_iter().zip(&filings) {
        assert_eq!(visible(restored.project_archive(&reader.context()).unwrap()).unwrap().body(), bytes);
    }
    assert_eq!(selections(&projection(a, corrected, b, order), &queries), expected);
}
