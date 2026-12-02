mod common;
mod records_common;
mod filing_common;
use common::{digest, energy, interval, scope, time};
use records_common::{disclosure, known, legal_spec};
use filing_common as fc;
use fpline_claim::*;
use fpline_time::{AvailabilityTime, SupportedTime};
use fpline_units::WorldId;
use std::collections::{BTreeMap, BTreeSet};

fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: fc::world(), context: scope("filing-context"), principal: scope("original-decider"),
        observation_policy: digest("synthetic frozen observation policy"),
    }
}
fn admission(sequence: u64, ordinal: u32, at: i64) -> FilingAdmission {
    FilingAdmission {
        sequence, ordinal, available_to_decider: AvailabilityTime::at(time(at)),
        witness: digest(&format!("synthetic receipt {sequence}/{ordinal}")),
        restrictions: fc::restrictions(),
    }
}
fn admitted(fact: FilingFact, seq: u64, at: i64) -> AdmittedFilingFact {
    AdmittedFilingFact { fact, admission: admission(seq, 0, at), public_proof: None }
}
fn proof(at: i64) -> FilingPublicationProof {
    FilingPublicationProof {
        public_at: SupportedTime::at(time(at)), source_sha256: fc::source(),
        witness: digest("independent synthetic publication proof"), restrictions: fc::restrictions(),
    }
}
fn revision(a: &FilingFact, b: &FilingFact, seq: u64, at: i64) -> FilingRevision {
    FilingRevision {
        predecessor: a.id().clone(), successor: b.id().clone(), source_sha256: fc::source(),
        admission: admission(seq, 0, at), public_proof: None,
    }
}
fn history(versions: Vec<AdmittedFilingFact>, revisions: Vec<FilingRevision>) -> FilingHistory {
    FilingHistory::from_admitted(decision_scope(), versions, revisions, vec![]).unwrap()
}
fn query(seq: u64, at: i64) -> FilingQuery {
    FilingQuery {
        cell: fc::cell("520", "synthetic-receipts"),
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(at))), cut: known(seq, at),
        parser: fc::parser("v1"), mode: FilingReadMode::Operational, require_fact: None,
    }
}
fn selected(history: &FilingHistory, query: &FilingQuery) -> Result<FilingSelection, FilingQueryError> {
    let reader = disclosure(&fc::world(), false);
    match history.project(query, &reader.context()).unwrap() {
        Projected::Visible(result) => result,
        hidden => panic!("expected a visible query result: {hidden:?}"),
    }
}
fn amount(history: &FilingHistory, query: &FilingQuery) -> i128 {
    fc::amount(selected(history, query).unwrap().fact())
}
fn pair() -> (FilingFact, FilingFact) {
    (fc::make_fact(10, FilingVintage::OriginallyFiled, 11),
     fc::make_fact(11, FilingVintage::Resubmitted(1), 21))
}
fn pair_history() -> FilingHistory {
    let (a, b) = pair();
    history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 21)], vec![revision(&a, &b, 3, 21)])
}

#[test]
fn explicit_policies_select_original_and_latest_at_supported_cuts() {
    let history = pair_history();
    assert_eq!(amount(&history, &query(3, 20)), 10);
    assert_eq!(amount(&history, &query(3, 21)), 11);
    let mut original = query(3, 30); original.policy = Some(FilingVintagePolicy::AsOriginallyFiled);
    assert_eq!(amount(&history, &original), 10);
    let old = selected(&history, &original).unwrap();
    assert_eq!(old.fact().raw_token(), "10"); assert_eq!(old.fact().source_sha256(), fc::source());
    assert!(!old.is_hindcast()); old.require_operational().unwrap();
}

#[test]
fn missing_policy_is_221_even_when_the_cell_is_absent() {
    let history = pair_history(); let mut request = query(3, 30);
    request.policy = None;
    assert_eq!(selected(&history, &request).unwrap_err().refusal_code(), Some(221));
    request.cell = fc::cell("missing", "synthetic-line");
    assert_eq!(selected(&history, &request).unwrap_err().refusal_code(), Some(221));
}

#[test]
fn an_availability_interval_straddling_the_cut_is_excluded_and_cannot_be_forced() {
    let (a, b) = pair(); let mut later = admitted(b.clone(), 2, 21);
    later.admission.available_to_decider =
        AvailabilityTime::Supported(SupportedTime::new(time(19), time(21)).unwrap());
    let history = history(vec![admitted(a.clone(), 1, 11), later], vec![revision(&a, &b, 3, 19)]);
    assert_eq!(amount(&history, &query(3, 20)), 10);
    let mut forced = query(3, 20); forced.require_fact = Some(b.id().clone());
    assert_eq!(selected(&history, &forced).unwrap_err().refusal_code(), Some(208));
    assert_eq!(amount(&history, &query(3, 21)), 11);
}

#[test]
fn query_time_cannot_exceed_the_anchor_decision_time() {
    let history = pair_history(); let mut future = query(3, 20);
    future.policy = Some(FilingVintagePolicy::LatestAsKnownAt(time(21)));
    assert_eq!(selected(&history, &future).unwrap_err().refusal_code(), Some(208));
}

#[test]
fn late_admission_stays_outside_the_old_anchor_even_when_publication_was_early() {
    let (a, b) = pair();
    let history = history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 20, 21)], vec![revision(&a, &b, 21, 21)]);
    assert_eq!(amount(&history, &query(10, 30)), 10);
    assert_eq!(amount(&history, &query(21, 30)), 11);
    let mut forced = query(10, 30); forced.require_fact = Some(b.id().clone());
    assert_eq!(selected(&history, &forced).unwrap_err().refusal_code(), Some(208));
}

#[test]
fn historical_public_reconstruction_requires_exact_byte_proof_and_cannot_be_operational() {
    let (a, b) = pair();
    let mut av = admitted(a.clone(), 1, 11); av.public_proof = Some(proof(11));
    let mut bv = admitted(b.clone(), 20, 40); bv.public_proof = Some(proof(21));
    let mut edge = revision(&a, &b, 21, 40); edge.public_proof = Some(proof(21));
    let history = history(vec![av, bv], vec![edge]);
    assert_eq!(amount(&history, &query(21, 30)), 10);
    let mut historical = query(21, 30); historical.mode = FilingReadMode::HistoricalPublic;
    let selected = selected(&history, &historical).unwrap();
    assert_eq!(fc::amount(selected.fact()), 11); assert!(selected.is_hindcast());
    assert_eq!(selected.public_proof().unwrap().public_at, SupportedTime::at(time(21)));
    assert_eq!(selected.require_operational().unwrap_err().refusal_code(), Some(208));
}

#[test]
fn unsupported_issuer_order_is_a_conflict_not_a_numeric_vintage_sort() {
    let (a, b) = pair();
    let history = history(vec![admitted(a, 1, 11), admitted(b, 2, 21)], vec![]);
    assert_eq!(selected(&history, &query(2, 30)).unwrap_err().refusal_code(), Some(207));
    let mut original = query(2, 30); original.policy = Some(FilingVintagePolicy::AsOriginallyFiled);
    assert_eq!(amount(&history, &original), 10);
}

#[test]
fn unavailable_revision_order_evidence_cannot_resolve_a_conflict() {
    let (a, b) = pair();
    let history = history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 21)], vec![revision(&a, &b, 3, 40)]);
    assert_eq!(selected(&history, &query(3, 30)).unwrap_err().refusal_code(), Some(207));
    assert_eq!(amount(&history, &query(3, 40)), 11);
}

#[test]
fn conflicting_revision_cycle_is_not_broken_by_ingest_order() {
    let (a, b) = pair();
    let history = history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 21)],
        vec![revision(&a, &b, 3, 21), revision(&b, &a, 4, 21)]);
    assert_eq!(selected(&history, &query(4, 30)).unwrap_err().refusal_code(), Some(207));
}

#[test]
fn later_appends_preserve_old_anchor_values_and_fingerprints() {
    let (a, b) = pair();
    let old = history(vec![admitted(a.clone(), 1, 11)], vec![]);
    let earlier_query = query(1, 30);
    let before = selected(&old, &earlier_query).unwrap();
    let new = old.append_admitted(vec![admitted(b.clone(), 2, 21)], vec![revision(&a, &b, 3, 21)], vec![]).unwrap();
    assert_eq!(selected(&new, &earlier_query).unwrap(), before);
    assert_eq!(amount(&old, &earlier_query), 10); assert_eq!(amount(&new, &query(3, 30)), 11);
}

#[test]
fn appending_a_higher_ordinal_to_an_existing_sequence_is_an_edit() {
    let (a, b) = pair();
    let old = history(vec![admitted(a.clone(), 10, 11)], vec![]);
    let mut amendment = admitted(b.clone(), 10, 21); amendment.admission.ordinal = 1;
    let mut edge = revision(&a, &b, 10, 21); edge.admission.ordinal = 2;
    assert_eq!(old.append_admitted(vec![amendment], vec![edge], vec![]).unwrap_err().refusal_code(), Some(108));
    assert_eq!(amount(&old, &query(10, 30)), 10);
    // All ordinals of one new transaction may be admitted together.
    let mut amendment = admitted(b.clone(), 11, 21);
    amendment.admission.ordinal = 0;
    let mut edge = revision(&a, &b, 11, 21); edge.admission.ordinal = 1;
    let new = old.append_admitted(vec![amendment], vec![edge], vec![]).unwrap();
    assert_eq!(amount(&new, &query(11, 30)), 11);
    assert_eq!(amount(&new, &query(10, 30)), 10);
}

#[test]
fn parser_reextraction_keeps_the_vintage_and_old_anchored_value() {
    let (mut spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    let a = fc::build(spec.clone(), &act);
    spec.value = FilingValue::quantity(&energy(12)).unwrap(); spec.extraction = fc::parser("v2");
    let b = FilingFact::reextract(&a, spec, &act, &fc::restrictions(), &Label::public()).unwrap();
    let history = history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 11)], vec![]);
    assert_eq!(amount(&history, &query(2, 30)), 10);
    let mut v2 = query(2, 30); v2.parser = fc::parser("v2");
    let corrected = selected(&history, &v2).unwrap();
    assert_eq!(fc::amount(corrected.fact()), 12);
    assert_eq!(corrected.fact().key().vintage, FilingVintage::OriginallyFiled);
    assert_eq!(corrected.fact().supersedes_extraction(), Some(a.id()));
    assert_eq!(corrected.fact().raw_token(), "10");
    assert_eq!(amount(&history, &query(1, 30)), 10);
}

#[test]
fn newer_issuer_vintage_is_selected_before_the_requested_parser() {
    for withdrawn in [false, true] {
        let a = fc::make_fact(10, FilingVintage::OriginallyFiled, 11);
        let (mut spec, act) = fc::fixture(11, FilingVintage::Amended(1), 21);
        spec.extraction = fc::parser("v2");
        if withdrawn { spec.value = FilingValue::withdrawn(scope("issuer-withdrawal")); spec.raw_token = "withdrawn".into(); }
        let b = fc::build(spec, &act);
        let history = history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 21)], vec![revision(&a, &b, 3, 21)]);
        // Parser v1 has no extraction of the latest issuer vintage. Returning 10
        // would resurrect a replaced/withdrawn source value.
        assert_eq!(selected(&history, &query(3, 30)).unwrap_err().refusal_code(), Some(201));
        let mut v2 = query(3, 30); v2.parser = fc::parser("v2");
        let result = selected(&history, &v2).unwrap();
        if withdrawn { assert!(matches!(result.fact().value(), FilingValueView::Withdrawn { .. })); }
        else { assert_eq!(fc::amount(result.fact()), 11); }
    }
}

#[test]
fn transitive_issuer_order_survives_mixed_parser_versions() {
    let mut versions = Vec::new(); let mut facts = Vec::new();
    for (n, parser) in [(0, "v2"), (1, "v1"), (2, "v2")] {
        let vintage = if n == 0 { FilingVintage::OriginallyFiled } else { FilingVintage::Amended(n) };
        let (mut spec, act) = fc::fixture(10 + i128::from(n), vintage, 11 + i64::from(n) * 10);
        spec.extraction = fc::parser(parser);
        let fact = fc::build(spec, &act);
        versions.push(admitted(fact.clone(), u64::from(n) + 1, 11 + i64::from(n) * 10)); facts.push(fact);
    }
    let history = history(versions, vec![revision(&facts[0], &facts[1], 4, 31), revision(&facts[1], &facts[2], 5, 31)]);
    let mut v2 = query(5, 40); v2.parser = fc::parser("v2");
    assert_eq!(amount(&history, &v2), 12);
}

#[test]
fn partial_amendment_changes_only_explicitly_replaced_cells() {
    let mut originals = Vec::new(); let mut amendments = Vec::new(); let mut versions = Vec::new();
    // Retain the fixture's declared cells independently of the guarded record.
    // FilingFact metadata is intentionally not a public, unguarded read API.
    let mut source_cells = BTreeMap::new();
    for (n, page) in ["520", "521", "331"].iter().enumerate() {
        let (mut spec, act) = fc::fixture(10 + n as i128, FilingVintage::OriginallyFiled, 11);
        spec.key.cell = fc::cell(page, "synthetic-receipts");
        let cell = spec.key.cell.clone();
        let fact = fc::build(spec, &act);
        source_cells.insert(fact.id().clone(), cell);
        let mut v = admitted(fact.clone(), 1, 11); v.admission.ordinal = n as u32;
        versions.push(v); originals.push(fact);
    }
    let mut revisions = Vec::new();
    for (n, page) in ["521", "331"].iter().enumerate() {
        let (mut spec, act) = fc::fixture(21 + n as i128, FilingVintage::Resubmitted(1), 21);
        spec.key.cell = fc::cell(page, "synthetic-receipts");
        let cell = spec.key.cell.clone();
        let fact = fc::build(spec, &act);
        source_cells.insert(fact.id().clone(), cell);
        let mut v = admitted(fact.clone(), 2, 21); v.admission.ordinal = n as u32;
        versions.push(v);
        let mut edge = revision(&originals[n + 1], &fact, 3, 21); edge.admission.ordinal = n as u32;
        revisions.push(edge); amendments.push(fact);
    }
    let panel = history(versions.clone(), revisions.clone());
    for (page, expected) in [("520", 10), ("521", 21), ("331", 22)] {
        let mut request = query(3, 30); request.cell = fc::cell(page, "synthetic-receipts");
        assert_eq!(amount(&panel, &request), expected);
        // Independent one-cell rebuild: unrelated cells and revision evidence
        // must not affect the selected fact, its fingerprint or a conflict.
        let cell_versions: Vec<_> = versions.iter().filter(|row| source_cells.get(row.fact.id()) == Some(&request.cell))
            .cloned().collect();
        let cell_revisions = revisions.iter().filter(|edge|
            cell_versions.iter().any(|row| row.fact.id() == &edge.predecessor)
        ).cloned().collect();
        let isolated = history(cell_versions, cell_revisions);
        for sequence in 1..=3 {
            let mut cut = query(sequence, 30); cut.cell = request.cell.clone();
            assert_eq!(selected(&panel, &cut), selected(&isolated, &cut));
        }
    }
    assert_eq!(amendments.len(), 2);
}

#[test]
fn an_explicit_withdrawal_and_a_nil_replace_without_resurrecting_a_number() {
    for nil in [false, true] {
        let (a, _) = pair();
        let (mut spec, act) = fc::fixture(11, FilingVintage::Amended(1), 21);
        spec.value = if nil { FilingValue::nil(scope("source-nil")) } else { FilingValue::withdrawn(scope("withdrawn")) };
        spec.raw_token = if nil { "".into() } else { "withdrawn".into() };
        let b = fc::build(spec, &act);
        let history = history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 21)], vec![revision(&a, &b, 3, 21)]);
        let result = selected(&history, &query(3, 30)).unwrap();
        assert_eq!(result.fact().id(), b.id());
        if nil { assert!(matches!(result.fact().value(), FilingValueView::Nil { .. })); }
        else { assert!(matches!(result.fact().value(), FilingValueView::Withdrawn { .. })); }
        assert_eq!(amount(&history, &query(1, 30)), 10);
    }
}

fn order_inputs(ids: impl IntoIterator<Item = FilingFactId>, seq: u64) -> FilingOrderInputs {
    let mut spec = legal_spec(&fc::world(), 25, LegalStatus::Final { judicial_review_pending: false });
    spec.kind = LegalKind::Order; spec.instrument.identity = scope("synthetic-index-order");
    spec.provenance.sources.insert(fc::source());
    spec.input_restrictions.insert(RecordInputId::Source(fc::source()), fc::restrictions());
    FilingOrderInputs {
        order: LegalFact::from_admitted_act(spec, &Label::public()).unwrap(),
        inputs: ids.into_iter().collect(), admission: admission(seq, 0, 26), public_proof: None,
    }
}

#[test]
fn order_policy_keeps_original_2019_and_the_exact_recorded_2024_input() {
    // Synthetic same-shape workpaper selection; no claim about real FERC bytes.
    let (old, revised) = pair();
    let (mut spec, act) = fc::fixture(24, FilingVintage::OriginallyFiled, 24);
    spec.key.cell.period = FilingPeriod::Duration(interval(200, 300));
    let year2024 = fc::build(spec, &act);
    let order = order_inputs([old.id().clone(), year2024.id().clone()], 5); let order_id = order.order.id();
    let history = FilingHistory::from_admitted(decision_scope(), vec![
        admitted(old.clone(), 1, 11), admitted(revised.clone(), 2, 21), admitted(year2024.clone(), 3, 24),
    ], vec![revision(&old, &revised, 4, 21)], vec![order]).unwrap();
    let mut request = query(5, 30); request.policy = Some(FilingVintagePolicy::AsUsedBy(order_id));
    assert_eq!(amount(&history, &request), 10);
    assert_eq!(selected(&history, &request).unwrap().fact().id(), old.id());
    request.cell.period = FilingPeriod::Duration(interval(200, 300));
    assert_eq!(amount(&history, &request), 24);
    request.parser = fc::parser("v2");
    assert_eq!(selected(&history, &request).unwrap_err().refusal_code(), Some(201));
}

#[test]
fn order_manifest_rejects_duplicate_cells_and_cannot_replace_an_earlier_manifest() {
    let (a, b) = pair();
    let bad = order_inputs([a.id().clone(), b.id().clone()], 3);
    assert!(FilingHistory::from_admitted(decision_scope(), vec![
        admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 21),
    ], vec![], vec![bad]).is_err());
    let order = order_inputs([a.id().clone()], 2);
    let history = FilingHistory::from_admitted(decision_scope(), vec![admitted(a.clone(), 1, 11)], vec![], vec![order.clone()]).unwrap();
    let mut replacement = order; replacement.admission.sequence = 3;
    assert_eq!(history.append_admitted(vec![], vec![], vec![replacement]).unwrap_err().refusal_code(), Some(108));
}

#[test]
fn operational_fingerprint_ignores_unused_private_publication_proofs() {
    let a = fc::make_fact(10, FilingVintage::OriginallyFiled, 11);
    let public = history(vec![admitted(a.clone(), 1, 11)], vec![]);
    let mut version = admitted(a, 1, 11);
    let mut evidence = proof(11); evidence.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    version.public_proof = Some(evidence);
    let with_private_proof = history(vec![version], vec![]);
    assert_eq!(selected(&public, &query(1, 30)).unwrap(), selected(&with_private_proof, &query(1, 30)).unwrap());
    let mut historical = query(1, 30); historical.mode = FilingReadMode::HistoricalPublic;
    let reader = disclosure(&fc::world(), false);
    assert_eq!(with_private_proof.project(&historical, &reader.context()).unwrap(), Projected::NotFound);
    let reviewer = disclosure(&fc::world(), true);
    assert!(matches!(with_private_proof.project(&historical, &reviewer.context()).unwrap(), Projected::Visible(Ok(_))));
}

#[test]
fn current_disclosure_and_revision_evidence_restrictions_wrap_diagnostics() {
    let (a, b) = pair(); let mut edge = revision(&a, &b, 3, 21);
    edge.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    let history = history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 21)], vec![edge]);
    let outsider = disclosure(&fc::world(), false);
    assert_eq!(history.project(&query(3, 30), &outsider.context()).unwrap(), Projected::NotFound);
    let reviewer = disclosure(&fc::world(), true);
    assert!(matches!(history.project(&query(3, 30), &reviewer.context()).unwrap(), Projected::Visible(Ok(_))));
    let foreign = disclosure(&WorldId::parse("shp.foreign").unwrap(), true);
    assert_eq!(history.project(&query(3, 30), &foreign.context()).unwrap(), Projected::NotFound);
}

#[test]
fn invalid_source_proof_and_cross_cell_revision_are_not_admitted() {
    let (a, b) = pair(); let mut version = admitted(a.clone(), 1, 11);
    let mut wrong_proof = proof(11); wrong_proof.source_sha256 = SourceSha256::parse_hex(&"ab".repeat(32)).unwrap();
    version.public_proof = Some(wrong_proof);
    assert!(FilingHistory::from_admitted(decision_scope(), vec![version], vec![], vec![]).is_err());
    let (mut spec, act) = fc::fixture(11, FilingVintage::Amended(1), 21);
    spec.key.cell = fc::cell("521", "synthetic-receipts");
    let other = fc::build(spec, &act);
    assert!(FilingHistory::from_admitted(decision_scope(), vec![admitted(a.clone(), 1, 11), admitted(other.clone(), 2, 21)],
        vec![revision(&a, &other, 3, 21)], vec![]).is_err());
    let mut wrong_world = decision_scope(); wrong_world.world = WorldId::parse("shp.foreign").unwrap();
    assert_eq!(FilingHistory::from_admitted(wrong_world, vec![admitted(b, 1, 21)], vec![], vec![]).unwrap_err().refusal_code(), Some(305));
}

#[test]
fn one_filing_act_cannot_masquerade_as_multiple_issuer_vintages() {
    let (mut spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    let a = fc::build(spec.clone(), &act);
    spec.key.vintage = FilingVintage::Amended(1);
    let b = fc::build(spec, &act);
    assert!(FilingHistory::from_admitted(decision_scope(), vec![admitted(a, 1, 11), admitted(b, 2, 11)], vec![], vec![]).is_err());
}

#[test]
fn replay_is_independent_of_input_order_and_later_unavailable_vintages() {
    let (a, b) = pair();
    let av = admitted(a.clone(), 1, 11); let bv = admitted(b.clone(), 2, 21); let edge = revision(&a, &b, 3, 21);
    let first = history(vec![av.clone(), bv.clone()], vec![edge.clone()]);
    let second = history(vec![bv, av], vec![edge]);
    assert_eq!(selected(&first, &query(3, 30)).unwrap(), selected(&second, &query(3, 30)).unwrap());
    let later = fc::make_fact(99, FilingVintage::Amended(99), 99);
    let extended = first.append_admitted(vec![admitted(later, 4, 99)], vec![], vec![]).unwrap();
    assert_eq!(selected(&first, &query(3, 30)).unwrap(), selected(&extended, &query(3, 30)).unwrap());
    let mut original = query(4, 120); original.policy = Some(FilingVintagePolicy::AsOriginallyFiled);
    assert_eq!(amount(&extended, &original), 10);
}

fn unavailable_chain_facts() -> [FilingFact; 3] {
    let (mut spec, act) = fc::fixture(99, FilingVintage::Amended(1), 21);
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    [
        fc::make_fact(10, FilingVintage::OriginallyFiled, 11),
        fc::build(spec, &act),
        fc::make_fact(12, FilingVintage::Amended(2), 31),
    ]
}

#[test]
fn available_revision_order_crosses_an_unavailable_private_intermediate_payload() {
    let [a, b, c] = unavailable_chain_facts();
    let history = history(vec![
        admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 90), admitted(c.clone(), 3, 31),
    ], vec![revision(&a, &b, 4, 31), revision(&b, &c, 5, 31)]);
    let request = query(5, 40);
    let result = selected(&history, &request).unwrap();
    assert_eq!(result.fact().id(), c.id());
    assert_eq!(fc::amount(result.fact()), 12);
    assert_eq!(result.fact().raw_token(), "12");
    assert_eq!(result.revision_witnesses(), &BTreeSet::from([
        admission(4, 0, 31).witness, admission(5, 0, 31).witness,
    ]));
    let mut missing_parser = request; missing_parser.parser = fc::parser("v2");
    assert_eq!(selected(&history, &missing_parser).unwrap_err().refusal_code(), Some(201));
}

#[test]
fn unavailable_successors_and_unrelated_components_do_not_change_a_sole_eligible_answer() {
    let [a, b, c] = unavailable_chain_facts();
    let original = history(vec![admitted(a.clone(), 1, 11)], vec![]);
    let request = query(5, 40);
    let expected = selected(&original, &request).unwrap();
    let mut ab = revision(&a, &b, 4, 31);
    let mut bc = revision(&b, &c, 5, 31);
    ab.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    bc.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    for rows in [vec![ab, bc.clone()], vec![bc]] {
        let expanded = history(vec![
            admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 90), admitted(c.clone(), 3, 90),
        ], rows);
        assert_eq!(selected(&expanded, &request).unwrap(), expected);
    }
}

#[test]
fn intermediate_revision_evidence_still_obeys_anchor_and_availability_cuts() {
    let [a, b, c] = unavailable_chain_facts();
    let versions = vec![
        admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 90), admitted(c.clone(), 3, 31),
    ];
    let ab = revision(&a, &b, 4, 31);
    let bc = revision(&b, &c, 5, 31);
    let complete = history(versions.clone(), vec![ab.clone(), bc.clone()]);
    // C is eligible, but the edge completing A -> B -> C is outside this anchor.
    assert_eq!(selected(&complete, &query(4, 40)).unwrap_err().refusal_code(), Some(207));
    assert_eq!(amount(&complete, &query(5, 40)), 12);
    let mut later_evidence = bc;
    later_evidence.admission.available_to_decider = AvailabilityTime::at(time(50));
    let late = history(versions, vec![ab, later_evidence]);
    assert_eq!(selected(&late, &query(5, 40)).unwrap_err().refusal_code(), Some(207));
    assert_eq!(amount(&late, &query(5, 50)), 12);
}

#[test]
fn consumed_intermediate_revision_evidence_and_public_proofs_are_guarded() {
    let [a, b, c] = unavailable_chain_facts();
    for historical in [false, true] {
        let mut av = admitted(a.clone(), 1, 11);
        let bv = admitted(b.clone(), 2, 90);
        let mut cv = admitted(c.clone(), 3, 31);
        let mut ab = revision(&a, &b, 4, 31);
        let mut bc = revision(&b, &c, 5, 31);
        let restricted = Label::new([Restriction::Internal]).unwrap();
        let mut request = query(5, 40);
        if historical {
            av.public_proof = Some(proof(11)); cv.public_proof = Some(proof(31));
            ab.public_proof = Some(proof(31));
            let mut evidence = proof(31); evidence.restrictions.label = restricted;
            bc.public_proof = Some(evidence);
            request.mode = FilingReadMode::HistoricalPublic;
        } else {
            bc.admission.restrictions.label = restricted;
        }
        let history = history(vec![av, bv, cv], vec![ab, bc]);
        let outsider = disclosure(&fc::world(), false);
        assert_eq!(history.project(&request, &outsider.context()).unwrap(), Projected::NotFound);
        let reviewer = disclosure(&fc::world(), true);
        match history.project(&request, &reviewer.context()).unwrap() {
            Projected::Visible(Ok(result)) => {
                assert_eq!(result.fact().id(), c.id());
                assert_eq!(result.is_hindcast(), historical);
            }
            other => panic!("expected guarded chain selection: {other:?}"),
        }
    }
}

#[test]
fn a_revision_cycle_through_an_unavailable_intermediate_remains_conflicted() {
    let [a, b, c] = unavailable_chain_facts();
    let history = history(vec![
        admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 90), admitted(c.clone(), 3, 31),
    ], vec![revision(&a, &b, 4, 31), revision(&b, &c, 5, 31), revision(&c, &a, 6, 31)]);
    assert_eq!(selected(&history, &query(6, 40)).unwrap_err().refusal_code(), Some(207));
}

#[test]
fn unrelated_private_order_inputs_do_not_change_the_requested_cells_fingerprint() {
    let a = fc::make_fact(10, FilingVintage::OriginallyFiled, 11);
    let mut private = Vec::new();
    for (value, page) in [(20, "521"), (21, "521"), (22, "331")] {
        let (mut spec, act) = fc::fixture(value, FilingVintage::OriginallyFiled, 21);
        spec.key.cell = fc::cell(page, "synthetic-receipts");
        spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
        private.push(fc::build(spec, &act));
    }
    let first_order = order_inputs([a.id().clone(), private[0].id().clone()], 4);
    let changed_order = order_inputs([
        a.id().clone(), private[1].id().clone(), private[2].id().clone(),
    ], 4);
    let order_id = first_order.order.id();
    assert_eq!(changed_order.order.id(), order_id);
    let first = FilingHistory::from_admitted(decision_scope(), vec![
        admitted(a.clone(), 1, 11), admitted(private[0].clone(), 2, 21),
    ], vec![], vec![first_order]).unwrap();
    let changed = FilingHistory::from_admitted(decision_scope(), vec![
        admitted(a, 1, 11), admitted(private[1].clone(), 2, 21), admitted(private[2].clone(), 3, 21),
    ], vec![], vec![changed_order]).unwrap();
    let mut request = query(4, 40); request.policy = Some(FilingVintagePolicy::AsUsedBy(order_id));
    assert_eq!(selected(&first, &request).unwrap(), selected(&changed, &request).unwrap());
}

#[test]
fn parser_corrections_cross_unavailable_intermediates_and_refuse_sibling_branches() {
    let (spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    let root = fc::build(spec.clone(), &act);
    let corrected = |parent: &FilingFact, version: &str, value| {
        let mut correction = spec.clone();
        correction.extraction = fc::parser(version);
        correction.value = FilingValue::quantity(&energy(value)).unwrap();
        FilingFact::reextract(parent, correction, &act, &fc::restrictions(), &Label::public()).unwrap()
    };
    let left = corrected(&root, "v2", 20);
    let right = corrected(&root, "v2", 30);
    let left_leaf = corrected(&left, "v1", 21);
    let right_leaf = corrected(&right, "v1", 31);
    let history = history(vec![
        admitted(root, 1, 11), admitted(left, 2, 100), admitted(right, 3, 100),
        admitted(left_leaf, 4, 20), admitted(right_leaf, 5, 40),
    ], vec![]);
    assert_eq!(amount(&history, &query(3, 30)), 10);
    assert_eq!(amount(&history, &query(4, 30)), 21);
    assert_eq!(amount(&history, &query(5, 30)), 21);
    assert_eq!(selected(&history, &query(5, 40)).unwrap_err(), FilingQueryError::Conflicted);
}
