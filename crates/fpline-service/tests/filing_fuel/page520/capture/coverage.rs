//! True-up classification through original governed captures and CELL-REG.
//! Every document and issuer interpretation here is a synthetic regression,
//! never a live tariff, an issued bill or an independent retained-used census.
use super::*;

const COMBINED: &[u8] = b"Synthetic regression combined fuel and LAUF tariff for C001060, calendar year 2025, service synthetic-fuel-clause. Tracker retention is 25 percent of deliveries. The retained-for-fuel element covers fuel_used plus signed LAUF. A separate original true-up filing is required to establish annual account coverage. Not a live tariff.";
const TRUE_UP: &[u8] = b"Synthetic original true-up filing for C001060, main system, service synthetic-fuel-clause. The combined fuel and LAUF tracker account covers January 1, 2025 through December 31, 2025, period calendar-2025. Filed February 1, 2026; this legal filing applies February 1, 2026 through January 31, 2027. This filing does not certify settlement, payment or a new effective retention rate. Not a live issuer document.";
const TRUE_UP_WITNESS: &[u8] = b"Synthetic source-owner issuer-act witness for the original C001060 true-up filing. Filing status, availability, account period and separate legal-effective period are independently declared regression evidence. No live authority or independent oracle qualification.";

#[derive(Clone, Copy)]
enum Change {
    None, Omitted, OtherCompany, OtherService, OtherPeriod, PartialYear, OtherSource,
    WrongHash, WrongSpan, WrongEffective, Unavailable, NoTrueUp,
}

struct Fixture {
    clause: ClausePanel,
    true_up: LegalFactId,
    true_up_source: SourceSha256,
    true_up_source_root: Digest,
}

fn date(year: i32, month: u8, day: u8) -> Instant {
    Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap()
}

fn setup(status: LegalStatus, change: Change) -> Fixture {
    let mut clause = clause_panel_with_text(
        super::Case::Retention, true,
        LegalStatus::Final { judicial_review_pending: false }, true, COMBINED, "25",
    );
    let args = selection(&clause.panel);
    let original = call(&mut clause.panel.rig, "tariff.capture.show", args, None);
    ok(&original);
    let row = &array(&original.envelope.data()["rows"])[0];
    let term = row.get("term").unwrap().clone();
    let filing_source = row.get("source_sha256").unwrap().clone();
    clause.panel.rig = clause.panel.rig.reopen();
    let rig = &mut clause.panel.rig;
    grant(rig, &[hash(TRUE_UP), hash(TRUE_UP_WITNESS)]);
    let source_receipt = rig.capture(TRUE_UP, 160);
    let witness_receipt = rig.capture(TRUE_UP_WITNESS, 170);
    let materials = rig.material(&[&source_receipt, &witness_receipt], 180);
    let source = &materials[0];
    let witness = &materials[1];
    let act_at = date(2026, 2, 1);
    let effective = TimeInterval::new(act_at, date(2027, 2, 1)).unwrap();
    let mut spec = records_common::legal_spec(&world(), act_at.unix_seconds(), status);
    spec.kind = if status == LegalStatus::Filed { LegalKind::FilingAct } else { LegalKind::TariffRecord };
    spec.issuer = Issuer::Transporter(id(if matches!(change, Change::OtherCompany) { "C001061" } else { "C001060" }));
    spec.instrument = LegalInstrument {
        identity: id("synthetic-original-true-up"), version: id("v1"),
        locator: "synthetic original annual true-up filing".into(),
    };
    spec.act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: id("synthetic-tracker-filer"), role: id("synthetic-source-owner"),
        world: world(), at: act_at, receipt: hash(witness.bytes()),
        origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(act_at)).unwrap();
    spec.payload = LegalPayload::clause("synthetic original true-up account clause".into(),
        if matches!(change, Change::WrongHash) { sha(b"different unretained clause") } else { sha(TRUE_UP) }).unwrap();
    spec.time = LegalTime::new(SupportedTime::at(act_at), effective,
        AvailabilityTime::at(act_at), evidence(170));
    spec.conditions.clear();
    spec.refund_conditions.clear();
    if status == LegalStatus::EffectiveSubjectToRefund {
        spec.refund_conditions.insert(id("synthetic-unresolved-refund-condition"));
    }
    spec.retroactivity = if matches!(change, Change::NoTrueUp) { Retroactivity::None }
        else { Retroactivity::TrueUp { period: id("calendar-2025") } };
    spec.provenance = RecordProvenance::default();
    spec.provenance.sources.insert(source.metadata().source_sha256);
    spec.input_restrictions = BTreeMap::from([(
        RecordInputId::Source(source.metadata().source_sha256),
        source.admission().restrictions.clone(),
    )]);
    spec.confidentiality = source.admission().restrictions.label
        .join(&witness.admission().restrictions.label).unwrap();
    spec.rights = source.admission().restrictions.rights
        .join(&witness.admission().restrictions.rights).unwrap();
    let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    grant(rig, &[fact.id().digest()]);
    rig.time(190);
    let legal_scope = FilingDecisionScope { context: id("CELL-REG"), ..rig.scope.clone() };
    visible(rig.node.admit_legal_fact(&rig.credential, 501, &legal_scope, &LegalWrite {
        key: "synthetic-original-true-up", fact: &fact, sources: vec![source], evidence: witness,
        available_to_decider: if matches!(change, Change::Unavailable) {
            AvailabilityTime::Unknown
        } else { AvailabilityTime::at(at(190)) },
    }, &registry(), &rig.fixture.context()).unwrap());
    let coverage = if matches!(change, Change::Omitted) { JsonValue::Null } else {
        object([
            ("legal_fact", text(fact.id())),
            ("instrument", text("synthetic-original-true-up")),
            ("service", text(if matches!(change, Change::OtherService) { "another-service" } else { "synthetic-fuel-clause" })),
            ("period", text(if matches!(change, Change::OtherPeriod) { "calendar-2024" } else { "calendar-2025" })),
            ("covered_start_unix_secs", number(date(2025, 1, 1).unix_seconds())),
            ("covered_end_unix_secs", number((if matches!(change, Change::PartialYear) {
                date(2025, 7, 1)
            } else { date(2026, 1, 1) }).unix_seconds())),
            ("effective_start_unix_secs", number((if matches!(change, Change::WrongEffective) {
                date(2025, 1, 1)
            } else { effective.start() }).unix_seconds())),
            ("effective_end_unix_secs", number((if matches!(change, Change::WrongEffective) {
                date(2026, 1, 1)
            } else { effective.end() }).unix_seconds())),
            ("source_sha256", text((if matches!(change, Change::OtherSource) {
                sha(b"unrelated captured document")
            } else { sha(TRUE_UP) }).to_hex())),
            ("clause_start", number(0)),
            ("clause_end", number((TRUE_UP.len() - usize::from(matches!(change, Change::WrongSpan))) as i64)),
        ])
    };
    let start = std::str::from_utf8(COMBINED).unwrap().find("25 percent").unwrap();
    let declaration = json::encode(&object([
        ("schema", text("fpline.fuel-capture/5")),
        ("terms", JsonValue::Array(vec![object([
            ("term", term), ("filing_source_sha256", filing_source),
            ("instrument", text("synthetic-fuel-clause")),
            ("mechanism", text("tracker_with_true_up")),
            ("settlement_unix_secs", number(at(300).unix_seconds())),
            ("tracker", JsonValue::Null),
            ("comparison_form", text("combined")),
            ("basis", object([
                ("kind", text("annual")), ("legal_fact", text(clause.fact)),
                ("rate", object([
                    ("source_sha256", text(clause.source.to_hex())),
                    ("clause_start", number(0)), ("clause_end", number(COMBINED.len() as i64)),
                    ("start", number(start as i64)), ("end", number((start + 2) as i64)),
                    ("unit", text("percent")), ("determinant", text("deliveries_30")),
                ])),
            ])),
            ("true_up_coverage", coverage),
            ("tracker_projection", JsonValue::Null),
        ])])),
    ])).unwrap();
    grant(rig, &[hash(&declaration)]);
    let receipt = rig.capture(&declaration, 230);
    let material = rig.material(&[&receipt], 240);
    clause.handle = FuelCaptureInput::from_captured(rig.scope.clone(), &material[0])
        .unwrap().capture_handle().unwrap();
    clause.declaration = sha(&declaration);
    let ready = call(rig, "doctor.run", Args::new(), None);
    ok(&ready);
    clause.panel.anchor = ready.envelope.anchor().unwrap().to_owned();
    clause.panel = deploy_capture(clause.panel, &clause.handle);
    Fixture { clause, true_up: fact.id(), true_up_source: sha(TRUE_UP),
        true_up_source_root: source_receipt.raw.as_ref().unwrap().cas_root }
}

fn candidate(reply: &ServiceReply) -> &JsonValue {
    ok(reply);
    let report = &reply.envelope.data()["retained_used"];
    assert_eq!(report.get("known_answer_qualified"), Some(&JsonValue::Bool(false)));
    assert_eq!(report.get("independent_census"), Some(&JsonValue::Null));
    assert_eq!(report.get("stage_witness"), Some(&text("withheld")));
    let cases = array(report.get("cases_in_page").unwrap());
    assert_eq!(cases.len(), 1);
    &cases[0]
}

#[test]
fn original_filed_true_up_covers_the_year_without_asserting_an_effective_rate_or_settlement() {
    let mut fixture = setup(LegalStatus::Filed, Change::None);
    let args = selection(&fixture.clause.panel);
    let heads = fixture.clause.panel.rig.node.ledger().all_heads();
    let roots = fixture.clause.panel.rig.node.cas().published_roots().clone();
    let reply = call(&mut fixture.clause.panel.rig, "prover.fuel.show", args.clone(), None);
    let case = candidate(&reply);
    assert_eq!(case.get("disposition"), Some(&object([
        ("class", text("accounted")), ("cause", text("tracker_item")),
    ])));
    assert_eq!(case.get("difference_dth"), Some(&rational("4")));
    let proof = case.get("tariff_evidence").unwrap().get("true_up_coverage").unwrap();
    assert_eq!(proof.get("legal_fact"), Some(&text(fixture.true_up)));
    assert_eq!(proof.get("source_sha256"), Some(&text(fixture.true_up_source.to_hex())));
    assert_eq!(proof.get("kind"), Some(&text("filing_act")));
    assert_eq!(proof.get("status").unwrap().get("kind"), Some(&text("filed")));
    assert_eq!(proof.get("covered_period").unwrap().get("start_unix_seconds"),
        Some(&number(date(2025, 1, 1).unix_seconds())));
    assert_eq!(proof.get("selection_effective").unwrap().get("start_unix_seconds"),
        Some(&number(date(2026, 2, 1).unix_seconds())));
    assert_ne!(proof.get("covered_period"), proof.get("selection_effective"));
    for field in ["rate_effectiveness_claimed", "settlement_posted", "billing_authorized"] {
        assert_eq!(proof.get(field), Some(&JsonValue::Bool(false)), "{field}");
    }
    assert!(proof.get("status_witness_cut").is_some());
    assert!(proof.get("clause_byte_range").is_some());
    let row = &array(&reply.envelope.data()["rows"])[0];
    assert_eq!(case.get("tariff_evidence"), row.get("tariff_evidence"));
    let derived = row.get("derived").unwrap();
    assert_eq!(derived.get("filed_difference_dth"), Some(&rational("6")));
    assert_eq!(derived.get("tariff_difference_dth"), Some(&rational("8")));
    assert_eq!(derived.get("tracker_balance_dth"), Some(&JsonValue::Null));
    let counts = reply.envelope.data()["retained_used"].get("population").unwrap();
    for (name, expected) in [("complete", 1), ("covered", 1), ("accounted", 1),
        ("pending_classification", 0), ("unclassified", 0)] {
        assert_eq!(counts.get(name), Some(&number(expected)), "{name}");
    }
    let captured = call(&mut fixture.clause.panel.rig, "tariff.capture.show", args.clone(), None);
    assert_eq!(candidate(&captured).get("disposition"), case.get("disposition"));
    assert_eq!(capture(&captured).get("owner"), Some(&rational("0")));
    assert_eq!(capture(&captured).get("holder"), Some(&rational("8")));
    fixture.clause.panel = deploy_capture(fixture.clause.panel, &fixture.clause.handle);
    let replay = call(&mut fixture.clause.panel.rig, "prover.fuel.show", args, None);
    assert_eq!(replay.envelope.data(), reply.envelope.data());
    assert_eq!(fixture.clause.panel.rig.node.ledger().all_heads(), heads);
    assert_eq!(fixture.clause.panel.rig.node.cas().published_roots(), &roots);
}

#[test]
fn operative_true_up_keeps_refund_review_and_nonvacating_remand_metadata() {
    for (status, kind) in [
        (LegalStatus::Final { judicial_review_pending: true }, "final"),
        (LegalStatus::EffectiveSubjectToRefund, "effective_subject_to_refund"),
        (LegalStatus::VacatedOrRemanded { vacatur: false }, "vacated_or_remanded"),
    ] {
        let mut fixture = setup(status, Change::None);
        let args = selection(&fixture.clause.panel);
        let reply = call(&mut fixture.clause.panel.rig, "prover.fuel.show", args, None);
        let case = candidate(&reply);
        assert_eq!(case.get("disposition").unwrap().get("cause"), Some(&text("tracker_item")));
        let proof = case.get("tariff_evidence").unwrap().get("true_up_coverage").unwrap();
        assert_eq!(proof.get("status").unwrap().get("kind"), Some(&text(kind)));
        if status == LegalStatus::EffectiveSubjectToRefund {
            assert_eq!(proof.get("refund_conditions"), Some(&JsonValue::Array(vec![
                text("synthetic-unresolved-refund-condition"),
            ])));
        }
        if matches!(status, LegalStatus::Final { .. }) {
            assert_eq!(proof.get("status").unwrap().get("judicial_review_pending"), Some(&JsonValue::Bool(true)));
        }
        if matches!(status, LegalStatus::VacatedOrRemanded { .. }) {
            assert_eq!(proof.get("status").unwrap().get("vacatur"), Some(&JsonValue::Bool(false)));
        }
    }
}

#[test]
fn omitted_coverage_remains_unclassified_even_with_a_true_up_in_the_legal_store() {
    let mut fixture = setup(LegalStatus::Filed, Change::Omitted);
    let args = selection(&fixture.clause.panel);
    let reply = call(&mut fixture.clause.panel.rig, "prover.fuel.show", args, None);
    let case = candidate(&reply);
    assert_eq!(case.get("disposition"), Some(&object([
        ("class", text("unclassified")), ("cause", text("true_up_coverage_required")),
    ])));
    assert_eq!(case.get("tariff_evidence").unwrap().get("true_up_coverage"), None);
    assert_eq!(case.get("difference_dth"), Some(&rational("4")));
}

#[test]
fn original_scope_period_source_hash_and_knowledge_must_all_match() {
    for change in [Change::OtherCompany, Change::OtherService, Change::OtherPeriod,
        Change::PartialYear, Change::OtherSource, Change::WrongHash, Change::WrongSpan,
        Change::Unavailable, Change::NoTrueUp] {
        let mut fixture = setup(LegalStatus::Filed, change);
        let args = selection(&fixture.clause.panel);
        for verb in ["prover.fuel.show", "tariff.capture.show"] {
            let reply = call(&mut fixture.clause.panel.rig, verb, args.clone(), None);
            refused(&reply, 270);
            assert!(!reply.envelope.data().contains_key("rows"));
            assert!(!reply.envelope.data().contains_key("retained_used"));
        }
    }
}

#[test]
fn true_up_account_dates_cannot_substitute_for_legal_effective_selection() {
    let mut fixture = setup(LegalStatus::Filed, Change::WrongEffective);
    let args = selection(&fixture.clause.panel);
    let reply = call(&mut fixture.clause.panel.rig, "prover.fuel.show", args, None);
    assert!(reply.envelope.refusal().is_some());
    assert!(!reply.envelope.data().contains_key("rows"));
}

#[test]
fn vacated_suspended_and_terminal_true_ups_cannot_account_for_the_case() {
    for status in [LegalStatus::VacatedOrRemanded { vacatur: true }, LegalStatus::Suspended,
        LegalStatus::Rejected, LegalStatus::Withdrawn, LegalStatus::Superseded, LegalStatus::Expired] {
        let mut fixture = setup(status, Change::None);
        let args = selection(&fixture.clause.panel);
        let reply = call(&mut fixture.clause.panel.rig, "prover.fuel.show", args, None);
        assert!(reply.envelope.refusal().is_some(), "{}", reply.human);
        assert!(!reply.envelope.data().contains_key("retained_used"));
    }
}

#[test]
fn revoked_true_up_source_rights_withhold_before_opening_its_damaged_cas_body() {
    let mut fixture = setup(LegalStatus::Filed, Change::None);
    let args = selection(&fixture.clause.panel);
    ok(&call(&mut fixture.clause.panel.rig, "prover.fuel.show", args.clone(), None));
    let field = id(FUEL_CAPTURE_CLAUSE_FIELD);
    let mut revoked = false;
    for right in &mut fixture.clause.panel.rig.fixture.current_rights {
        if right.source.source.to_hex() == fixture.true_up_source.to_hex() {
            revoked |= right.fields.remove(&field);
        }
    }
    assert!(revoked);
    let next_epoch = fixture.clause.panel.rig.fixture.disclosure.epoch() + 1;
    fixture.clause.panel.rig.fixture.refresh_disclosure(next_epoch);
    fixture.clause.panel = deploy_capture(fixture.clause.panel, &fixture.clause.handle);
    let denied = call(&mut fixture.clause.panel.rig, "prover.fuel.show", args.clone(), None);
    withheld(&denied);
    let capture_denied = call(&mut fixture.clause.panel.rig, "tariff.capture.show", args.clone(), None);
    withheld(&capture_denied);
    let (manifest, _) = fixture.clause.panel.rig.node.cas()
        .get_verified(fixture.true_up_source_root).unwrap();
    let path = fixture.clause.panel.rig.node.cas().chunk_path(manifest.chunks[0].digest);
    let original = fs::read(&path).unwrap();
    let mut damaged = original.clone();
    damaged[0] ^= 1;
    fs::write(&path, &damaged).unwrap();
    let denied_damaged = call(&mut fixture.clause.panel.rig, "prover.fuel.show", args.clone(), None);
    withheld(&denied_damaged);
    assert_eq!(denied_damaged.envelope.data(), denied.envelope.data());
    let capture_damaged = call(&mut fixture.clause.panel.rig, "tariff.capture.show", args, None);
    withheld(&capture_damaged);
    assert_eq!(capture_damaged.envelope.data(), capture_denied.envelope.data());
    fs::write(path, original).unwrap();
}
