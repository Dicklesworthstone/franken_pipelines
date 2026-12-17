use super::*;
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_service::{ServiceReply, ServiceRequest};
type Map = BTreeMap<String, J>;
const UNIT: EtariffRateUnit = EtariffRateUnit::CentsPerBarrel;

fn question(limit: u64, cursor: Option<&J>) -> Map {
    let mut args = Map::from([
        ("question_id".into(), J::string("Q-REGR-01")),
        ("index_year".into(), J::unsigned(2026)),
        ("page_size".into(), J::unsigned(limit)),
    ]);
    if let Some(c) = cursor {
        args.insert("cursor".into(), c.clone());
    }
    args
}
fn call(s: &mut Setup, args: Map) -> ServiceReply {
    s.rig.node.dispatch(ServiceRequest {
        credential: s.rig.credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "question.run".into(),
        args,
        idempotency_key: None,
    })
}
fn ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert!(reply.envelope.refusal().is_none());
}
fn refused(reply: ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok);
    assert_eq!(
        reply.envelope.refusal().unwrap().code(),
        code,
        "{}",
        reply.human
    );
    for k in [
        "discovery",
        "counts",
        "eligible_count",
        "rows",
        "steps",
        "next_cursor",
    ] {
        assert!(!reply.envelope.data().contains_key(k));
    }
    assert!(!reply.human.contains("test-"));
}
fn array(value: &J) -> &[J] {
    let J::Array(a) = value else {
        panic!("array required")
    };
    a
}
fn page(s: &mut Setup, args: Map) -> Map {
    let reply = call(s, args);
    ok(&reply);
    let data = reply.envelope.data();
    let steps = array(&data["steps"]);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].get("verb"), Some(&J::string("ratebase.screen")));
    let J::Object(screen) = steps[0].get("envelope").unwrap().get("data").unwrap() else {
        panic!("screen data")
    };
    assert_eq!(screen["status"], J::string("screen-only"));
    assert_eq!(screen["assured"], J::Bool(false));
    assert_eq!(data["pinned_anchor"], screen["input_anchor"]);
    for field in ["eligible_count", "counts", "next_cursor", "input_anchor"] {
        assert_eq!(data["discovery"].get(field), Some(&screen[field]));
    }
    screen.clone()
}
fn inspect(s: &mut Setup, row: &J, anchor: &J, selected: &J) -> ServiceReply {
    let mut args = question(1, None);
    args.remove("page_size");
    for field in ["movement", "company_id"] {
        args.insert(field.into(), row.get(field).unwrap().clone());
    }
    args.insert("as_of".into(), anchor.clone());
    args.insert("fact_id".into(), selected.clone());
    call(s, args)
}
fn check_evidence(s: &mut Setup, row: &J, anchor: &J) {
    let facts = array(row.get("filing_inputs").unwrap());
    assert_eq!(facts.len(), 2);
    for fact in facts {
        let selected = fact.get("fact_id").unwrap();
        assert!(fact.get("raw_token").is_none());
        let reply = inspect(s, row, anchor, selected);
        ok(&reply);
        let steps = array(&reply.envelope.data()["steps"]);
        assert_eq!(steps.len(), 3);
        let evidence = |i: usize| steps[i].get("envelope").unwrap().get("data").unwrap();
        for (step, verb) in
            steps
                .iter()
                .zip(["ratebase.screen", "filing.get", "survey.provenance.show"])
        {
            assert_eq!(step.get("verb"), Some(&J::string(verb)));
            assert_eq!(step.get("envelope").unwrap().get("anchor"), Some(anchor));
        }
        for k in ["gap_pp_exact", "calculation_digest", "declaration_digest"] {
            assert_eq!(evidence(0).get(k), row.get(k));
        }
        for k in [
            "fact_id",
            "fact_digest",
            "source_sha256",
            "filing_id",
            "issuer_vintage",
        ] {
            assert_eq!(evidence(1).get(k), fact.get(k));
        }
        assert!(evidence(1).get("locator").is_some());
        assert_eq!(
            evidence(1).get("value").unwrap().get("currency"),
            Some(&J::string("USD"))
        );
        assert_eq!(evidence(2).get("provenance_verified"), Some(&J::Bool(true)));
        assert_eq!(evidence(2).get("raw_sha256"), fact.get("source_sha256"));
    }
}

#[test]
fn ordered_partition_matches_the_owner_cohort_at_every_page_boundary() {
    let mut s = setup(100, 110, 100, 100, UNIT);
    let mut inputs = roster(&s.input);
    let heads = s.rig.node.ledger().all_heads();
    let roots = s.rig.node.cas().published_roots().clone();
    let expected: Vec<_> = inputs
        .iter()
        .rev()
        .map(|i| {
            (
                i.spec.id.as_str().to_string(),
                i.fingerprint().unwrap().to_hex(),
            )
        })
        .collect();
    let mut baseline = None;
    for (first, remaining) in [(16, 1), (1, 1), (1, 2), (2, 16)] {
        inputs.reverse();
        install_roster(&mut s, inputs.clone());
        let mut p = page(&mut s, question(first, None));
        let mut rows = Vec::new();
        loop {
            assert_eq!(p["eligible_count"], J::unsigned(3));
            let J::Object(counts) = &p["counts"] else {
                panic!("counts")
            };
            assert_eq!(counts.len(), 6);
            for (k, v) in counts {
                assert_eq!(
                    *v,
                    J::unsigned(match k.as_str() {
                        "exact_threshold_tie" => 2,
                        "missing_input" => 1,
                        _ => 0,
                    })
                );
            }
            let batch = array(&p["rows"]);
            assert!(!batch.is_empty());
            rows.extend_from_slice(batch);
            assert!(rows.len() <= 3);
            if p["next_cursor"] == J::Null {
                break;
            }
            p = page(&mut s, question(remaining, Some(&p["next_cursor"])));
        }
        assert_eq!(rows.len(), 3);
        for (i, (row, (name, digest))) in rows.iter().zip(&expected).enumerate() {
            assert_eq!(row.get("movement"), Some(&J::string(name)));
            assert_eq!(row.get("declaration_digest"), Some(&J::string(digest)));
            assert_eq!(
                row.get("gap_pp_exact").unwrap(),
                &if i == 2 { J::Null } else { J::string("10/1") }
            );
        }
        if let Some(prior) = &baseline {
            assert_eq!(prior, &rows)
        } else {
            check_evidence(&mut s, &rows[0], &p["input_anchor"]);
            baseline = Some(rows);
        }
    }
    assert_eq!(s.rig.node.ledger().all_heads(), heads);
    assert_eq!(s.rig.node.cas().published_roots(), &roots);
}

#[test]
fn signed_cut_survives_real_issuer_amendment_and_reopen() {
    let amended = Filing::version(2025, "115", "9", FilingVintage::Amended(1), 90);
    let (mut s, extra) = scenario(100, 112, 100, 100, UNIT, "9", Some(&amended));
    let inputs = roster(&s.input);
    install_roster(&mut s, inputs.clone());
    let old = page(&mut s, question(16, None));
    let first = page(&mut s, question(1, None));
    assert_eq!(array(&first["rows"]), &array(&old["rows"])[..1]);
    let original = s
        .input
        .spec
        .later_total
        .binding
        .expected_fact
        .clone()
        .unwrap();
    let amended_cut = amended.commit(
        &mut s.rig,
        &s.scope,
        &extra[0],
        &extra[1],
        220,
        Some(original.clone()),
    );
    let mut revised = s.input.clone();
    let seq = amended_cut.receipt.committed.seq;
    revised.spec.cut =
        QueryCut::new(RuntimeId::parse(&amended_cut.anchor).unwrap(), seq, at(220)).unwrap();
    revised.spec.policy = FilingVintagePolicy::LatestAsKnownAt(at(220));
    revised.spec.admission.sequence = seq;
    revised.spec.admission.available_to_decider = AvailabilityTime::at(at(220));
    revised.spec.later_total = amended.slot_at(&s.rig, &s.scope, &amended_cut.anchor, 220);
    let latest = revised
        .spec
        .later_total
        .binding
        .expected_fact
        .clone()
        .unwrap();
    assert_ne!(original, latest);
    let mut both = roster(&revised);
    let readers = BTreeMap::from([(
        id("reader"),
        fpline_service::FilingReader {
            scope: s.scope.clone(),
            purpose: id("analysis"),
            usage: s.rig.fixture.usage.clone(),
        },
    )]);
    let pair = |later: PctInput| validate_pct_inputs(&[s.input.clone(), later], &readers);
    assert!(pair(revised.clone()).is_ok());
    assert!(pair(s.input.clone()).is_err());
    let mut ambiguous = revised.clone();
    ambiguous.spec.admission.sequence = s.input.spec.admission.sequence;
    assert!(pair(ambiguous).is_err());
    let mut different_movement = revised.clone();
    different_movement.spec.movement.destination = "other-destination".into();
    assert!(pair(different_movement).is_err());
    let cohort: Vec<_> = (0..257)
        .map(|i| {
            let mut input = s.input.clone();
            input.spec.id = id(&format!("bounded-{i}"));
            input
        })
        .collect();
    assert!(validate_pct_inputs(&cohort[..256], &readers).is_ok());
    assert!(validate_pct_inputs(&cohort, &readers).is_err());
    both.extend(inputs);
    let mut s = s.reopen();
    install_roster(&mut s, both.clone());
    let resumed = page(&mut s, question(2, Some(&first["next_cursor"])));
    assert_eq!(resumed["input_anchor"], old["input_anchor"]);
    assert_eq!(resumed["counts"], old["counts"]);
    assert_eq!(array(&resumed["rows"]), &array(&old["rows"])[1..]);
    assert_eq!(resumed["next_cursor"], J::Null);
    check_evidence(&mut s, &array(&resumed["rows"])[0], &old["input_anchor"]);
    both.reverse();
    install_roster(&mut s, both);
    let fresh = page(&mut s, question(16, None));
    assert_eq!(fresh["input_anchor"], J::string(&amended_cut.anchor));
    assert_eq!(fresh["eligible_count"], J::unsigned(3));
    let current = &array(&fresh["rows"])[0];
    let prior = &array(&old["rows"])[0];
    assert_eq!(prior.get("gap_pp_exact"), Some(&J::string("12/1")));
    assert_eq!(current.get("gap_pp_exact"), Some(&J::string("-3/1")));
    check_evidence(&mut s, current, &fresh["input_anchor"]);
    refused(
        inspect(
            &mut s,
            current,
            &fresh["input_anchor"],
            &J::string(original.as_str()),
        ),
        201,
    );
    refused(
        inspect(
            &mut s,
            prior,
            &old["input_anchor"],
            &J::string(latest.as_str()),
        ),
        201,
    );
}

#[test]
fn changed_scope_invalidates_continuation_without_exporting_the_population() {
    let mut s = setup(100, 112, 100, 100, UNIT);
    let inputs = roster(&s.input);
    install_roster(&mut s, inputs.clone());
    let p = page(&mut s, question(1, None));
    let c = &p["next_cursor"];
    for (name, value) in [
        ("index_year", J::unsigned(2025)),
        ("as_of", J::string("anc_0000000000000001")),
        ("cursor", J::string(format!("{}0", c.as_str().unwrap()))),
    ] {
        let mut args = question(2, Some(c));
        args.insert(name.into(), value);
        refused(call(&mut s, args), 305);
    }
    for size in [0, 17] {
        refused(call(&mut s, question(size, None)), 201);
    }
    for key in ["company_id", "movement", "fact_id"] {
        let mut args = question(1, None);
        args.insert(
            key.into(),
            match key {
                "company_id" => J::string("C001060"),
                "fact_id" => J::string(format!("ff_{}", "1".repeat(64))),
                _ => J::string("test-b"),
            },
        );
        refused(call(&mut s, args), 201);
    }
    let reader = s.rig.credential.clone();
    s.rig.credential = s.rig.node.sessions_mut().issue(
        "another-reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]
            .into_iter()
            .collect(),
        CallerSurface::Service,
        "fplined",
        501,
    );
    refused(call(&mut s, question(1, Some(c))), 305);
    s.rig.credential = s.rig.node.sessions_mut().issue(
        "reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]
            .into_iter()
            .collect(),
        CallerSurface::Service,
        "fplined",
        501,
    );
    refused(call(&mut s, question(1, Some(c))), 305);
    s.rig.credential = s.rig.node.sessions_mut().issue(
        "reader",
        [ServiceRoleCap::PublicRead].into_iter().collect(),
        CallerSurface::Service,
        "fplined",
        501,
    );
    refused(call(&mut s, question(1, Some(c))), 306);
    s.rig.credential = reader;
    let old_usage = s.rig.fixture.usage.clone();
    // Changing the installed scope of use invalidates even a page where
    // exactly the same three rows still pass the source projection.
    let mut expanded = old_usage.clone();
    assert!(
        expanded
            .sources
            .values_mut()
            .next()
            .unwrap()
            .byte_objects
            .insert(hash(MAPPING))
    );
    s.rig.fixture.usage = expanded;
    install_roster(&mut s, inputs.clone());
    assert_eq!(
        page(&mut s, question(1, None))["eligible_count"],
        J::unsigned(3)
    );
    refused(call(&mut s, question(1, Some(c))), 305);
    s.rig.fixture.usage = old_usage;
    install_roster(&mut s, inputs[1..].to_vec());
    refused(call(&mut s, question(1, Some(c))), 305);
    let source = s
        .input
        .spec
        .proposed_rate
        .as_ref()
        .unwrap()
        .sources
        .values()
        .next()
        .unwrap()
        .source;
    let fixture = &mut s.rig.fixture;
    for grant in &mut fixture.current_rights {
        if grant.source.source.as_bytes() == source.as_bytes() {
            grant.forms.remove(&DisclosureForm::FreeText);
        }
    }
    fixture.refresh_disclosure(fixture.disclosure.epoch() + 1);
    install_roster(&mut s, inputs);
    refused(call(&mut s, question(1, Some(c))), 305);
    let hidden = page(&mut s, question(1, None));
    install_roster(&mut s, vec![]);
    assert_eq!(hidden, page(&mut s, question(1, None)));
    assert_eq!(hidden["eligible_count"], J::unsigned(0));
}

#[test]
fn rational_straddle_zero_and_refused_declarations_keep_distinct_outcomes() {
    for (earlier, later, kind, gap) in [
        (
            1_000_000_000,
            999_999_999,
            "above_threshold",
            J::string("100000001/10000000"),
        ),
        (
            1_000_000_000,
            1_000_000_001,
            "below_threshold",
            J::string("99999999/10000000"),
        ),
        (0, 100, "zero_denominator", J::Null),
    ] {
        let mut s = setup(100, 110, earlier, later, UNIT);
        let valid = s.input.clone();
        let mut stale = valid.clone();
        stale.spec.id = id("mismatched-selector");
        stale.spec.later_total.binding.expected_fact =
            valid.spec.earlier_total.binding.expected_fact.clone();
        install_roster(&mut s, vec![valid, stale]);
        let p = page(&mut s, question(2, None));
        assert_eq!(p["eligible_count"], J::unsigned(2));
        assert_eq!(p["counts"].get(kind), Some(&J::unsigned(1)));
        assert_eq!(p["counts"].get("refused"), Some(&J::unsigned(1)));
        let rows = array(&p["rows"]);
        assert_eq!(rows[0].get("refusal_code"), Some(&J::unsigned(247)));
        assert_eq!(rows[1].get("gap_pp_exact"), Some(&gap));
    }
}
