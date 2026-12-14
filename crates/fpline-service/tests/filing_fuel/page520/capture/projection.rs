//! Original forecast facts and legal policy flow through both read endpoints.
//! All filings and tariff text are synthetic regressions, never live authority.
use super::*;

const NEXT: &[u8] = b"Synthetic regression tariff for calendar 2026. Project the next full-year tracker rate as eligible forecast Dth cost less the complete previous closing balance, divided by eligible forecast Dth throughput. Liquidate the entire opening balance with no lag, smoothing, interest or separately forecast settlement credits. No rate floor or cap applies. This is not a live tariff.";
const CAPPED: &[u8] = b"Synthetic regression tariff for calendar 2026. Project the next full-year tracker rate as eligible forecast Dth cost less the complete previous closing balance, divided by eligible forecast Dth throughput. Liquidate the entire opening balance with no lag, smoothing, interest or separately forecast settlement credits. The rate cap is 10 percent; no floor applies. Carry any unrecovered balance forward. This is not a live tariff.";
const FLOORED: &[u8] = b"Synthetic regression tariff for calendar 2026. Project the next full-year tracker rate as eligible forecast Dth cost less the complete previous closing balance, divided by eligible forecast Dth throughput. Liquidate the entire opening balance with no lag, smoothing, interest or separately forecast settlement credits. The rate floor is 0 percent; no cap applies. Carry the unapplied shipper credit forward. This is not a live tariff.";
const POLICY_WITNESS: &[u8] = b"Synthetic issuer witness for the original next-period tracker policy, published December 2025. This fixture does not establish live tariff authority or original operational decision eligibility.";

#[derive(Clone, Copy)]
enum ProjectionCase {
    Complete, NegativeRate, Cap, Floor, MissingOpening, MissingForecast, NilForecast,
    ZeroDeterminantWithoutOpening, NegativeCostWithoutOpening, QuarterForecast,
    OtherRespondent, Station, WrongSource, LatePublication, Unavailable,
    NonAdjacent, Suspended, SplitBound,
}

struct ProjectionPanel {
    panel: Panel,
    handle: JsonValue,
    policy_source: SourceSha256,
    policy_root: Digest,
}

fn date(year: i32, month: u8, day: u8) -> Instant {
    Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap()
}

fn selected(filing: &Filing, slot: &str) -> JsonValue {
    object([
        ("fact_id", text(filing.facts[slot].fact().id().as_str())),
        ("source_sha256", text(sha(filing.xml.as_bytes()).to_hex())),
        ("system_axis", q("SystemAxis")),
    ])
}

fn grant_filing(rig: &mut Rig, filing: &Filing) {
    let mut objects = vec![hash(filing.xml.as_bytes()), hash(filing.witness.as_bytes()), filing.act.id().digest()];
    objects.extend(filing.facts.values().map(|value| value.fact().digest()));
    grant(rig, &objects);
}

fn admit_policy(rig: &mut Rig, source: &CapturedBytes, witness: &CapturedBytes, suspended: bool) -> LegalFactId {
    let published = date(2025, 12, 15);
    let status = if suspended { LegalStatus::Suspended } else { LegalStatus::Final { judicial_review_pending: false } };
    let mut spec = records_common::legal_spec(&world(), published.unix_seconds(), status);
    spec.kind = LegalKind::TariffRecord;
    spec.issuer = Issuer::Transporter(id("C001060"));
    spec.instrument = LegalInstrument { identity: id("synthetic-next-tracker"), version: id("v1"),
        locator: "synthetic 2026 full-liquidation tracker policy".into() };
    spec.act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: id("synthetic-regulator"), role: id("synthetic-tariff-officer"), world: world(),
        at: published, receipt: hash(witness.bytes()), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(published)).unwrap();
    spec.payload = LegalPayload::clause("synthetic original next-period tracker rule".into(), sha(source.bytes())).unwrap();
    spec.time = LegalTime::new(SupportedTime::at(published),
        TimeInterval::new(date(2026, 1, 1), date(2027, 1, 1)).unwrap(),
        AvailabilityTime::at(published), evidence(320));
    spec.conditions.clear();
    spec.refund_conditions.clear();
    spec.retroactivity = Retroactivity::None;
    spec.provenance = RecordProvenance::default();
    spec.provenance.sources.insert(source.metadata().source_sha256);
    spec.input_restrictions = BTreeMap::from([(
        RecordInputId::Source(source.metadata().source_sha256), source.admission().restrictions.clone(),
    )]);
    spec.confidentiality = source.admission().restrictions.label.join(&witness.admission().restrictions.label).unwrap();
    spec.rights = source.admission().restrictions.rights.join(&witness.admission().restrictions.rights).unwrap();
    let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    grant(rig, &[fact.id().digest()]);
    rig.time(330);
    let legal_scope = FilingDecisionScope { context: id("CELL-REG"), ..rig.scope.clone() };
    visible(rig.node.admit_legal_fact(&rig.credential, 501, &legal_scope, &LegalWrite {
        key: "synthetic-next-tracker", fact: &fact, sources: vec![source], evidence: witness,
        available_to_decider: AvailabilityTime::at(at(330)),
    }, &registry(), &rig.fixture.context()).unwrap());
    fact.id()
}

fn setup(case: ProjectionCase) -> ProjectionPanel {
    let mut fixture = clause_panel(true, LegalStatus::Final { judicial_review_pending: false }, true);
    let args = selection(&fixture.panel);
    let original = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    ok(&original);
    let row = &array(&original.envelope.data()["rows"])[0];
    let term = row.get("term").unwrap().clone();
    let filing_source = row.get("source_sha256").unwrap().clone();
    fixture.panel.rig = fixture.panel.rig.reopen();
    let rig = &mut fixture.panel.rig;
    let account = Filing::from_release(FilingRelease { ns: NS, entry: ENTRY, year: 2025,
        filing_id: id("synthetic-projection-account"), published: 160 }, None, false,
        &["OpeningBalance", "SettledCredits"], &[
            ("opening", "OpeningBalance", "opening", None, "tracker", "10"),
            ("credits", "SettledCredits", "annual", None, "tracker", "3"),
        ]);
    grant_filing(rig, &account);
    rig.admit(&account, 180, None, None);
    // The original issuer publication precedes 2026. This test system admits
    // and evaluates it later, so the resulting view must say replay, not an
    // original operational decision made before the forecast period began.
    let publication = if matches!(case, ProjectionCase::LatePublication) { date(2026, 1, 2) } else { date(2025, 12, 15) };
    let forecast = Filing::from_release_for_cid(
        if matches!(case, ProjectionCase::OtherRespondent) { "C001061" } else { "C001060" },
        FilingRelease { ns: NS, entry: ENTRY, year: 2026, filing_id: id("synthetic-eligible-forecast"),
            published: publication.unix_seconds() - at(0).unix_seconds() }, None, false,
        &["ForecastEligibleCost", "ForecastEligibleDeterminant"], &[
            ("cost", "ForecastEligibleCost", "annual",
                matches!(case, ProjectionCase::Station).then_some("North"), "forecast",
                match case {
                    ProjectionCase::NegativeRate | ProjectionCase::Floor => "5",
                    ProjectionCase::Cap | ProjectionCase::SplitBound => "50",
                    ProjectionCase::NilForecast => "nil",
                    ProjectionCase::NegativeCostWithoutOpening => "-1",
                    _ => "20",
                }),
            ("determinant", "ForecastEligibleDeterminant",
                if matches!(case, ProjectionCase::QuarterForecast) { "q4" } else { "annual" },
                None, "forecast", if matches!(case, ProjectionCase::ZeroDeterminantWithoutOpening) { "0" } else { "100" }),
        ]);
    grant_filing(rig, &forecast);
    rig.admit(&forecast, 240, None, matches!(case, ProjectionCase::Unavailable).then_some("cost"));
    let bytes = match case {
        ProjectionCase::Cap | ProjectionCase::SplitBound => CAPPED,
        ProjectionCase::Floor => FLOORED,
        _ => NEXT,
    };
    grant(rig, &[hash(bytes), hash(POLICY_WITNESS)]);
    let policy_receipt = rig.capture(bytes, 300);
    let witness_receipt = rig.capture(POLICY_WITNESS, 310);
    let material = rig.material(&[&policy_receipt, &witness_receipt], 320);
    let policy_fact = admit_policy(rig, &material[0], &material[1], matches!(case, ProjectionCase::Suspended));
    let policy_source = material[0].metadata().source_sha256;
    let policy_root = policy_receipt.raw.as_ref().unwrap().cas_root;
    let source_bound = |token: &str| {
        let start = std::str::from_utf8(bytes).unwrap().find(&format!("{token} percent")).unwrap();
        object([
            ("start", number(start as i64)),
            ("end", number((start + token.len() - usize::from(matches!(case, ProjectionCase::SplitBound))) as i64)),
            ("unit", text("percent")),
        ])
    };
    let mut cost = if matches!(case, ProjectionCase::MissingForecast) { JsonValue::Null } else { selected(&forecast, "cost") };
    if matches!(case, ProjectionCase::WrongSource) {
        owner::map(&mut cost).insert("source_sha256".into(), text(sha(b"another forecast source").to_hex()));
    }
    let projection = object([
        ("start_unix_secs", number(date(2026, 1, if matches!(case, ProjectionCase::NonAdjacent) { 2 } else { 1 }).unix_seconds())),
        ("end_unix_secs", number(date(2027, 1, 1).unix_seconds())),
        ("forecast_cost", cost), ("forecast_determinant", selected(&forecast, "determinant")),
        ("policy", text("full_liquidation_without_interest")),
        ("clause", object([
            ("instrument", text("synthetic-next-tracker")), ("legal_fact", text(policy_fact)),
            ("source_sha256", text(policy_source.to_hex())),
            ("clause_start", number(0)), ("clause_end", number(bytes.len() as i64)),
        ])),
        ("floor", if matches!(case, ProjectionCase::Floor) { source_bound("0") } else { JsonValue::Null }),
        ("cap", if matches!(case, ProjectionCase::Cap | ProjectionCase::SplitBound) { source_bound("10") } else { JsonValue::Null }),
    ]);
    let rate_start = std::str::from_utf8(TRACKER).unwrap().find("25 percent").unwrap();
    let no_opening = matches!(case, ProjectionCase::MissingOpening | ProjectionCase::ZeroDeterminantWithoutOpening
        | ProjectionCase::NegativeCostWithoutOpening);
    let declaration = json::encode(&object([
        ("schema", text("fpline.fuel-capture/5")),
        ("terms", JsonValue::Array(vec![object([
            ("term", term), ("filing_source_sha256", filing_source),
            ("instrument", text("synthetic-fuel-clause")), ("mechanism", text("tracker_with_true_up")),
            ("settlement_unix_secs", number(at(400).unix_seconds())),
            ("tracker", object([
                ("opening", if no_opening { JsonValue::Null } else { selected(&account, "opening") }),
                ("settled_credits", selected(&account, "credits")),
            ])),
            ("comparison_form", text("combined")),
            ("basis", object([
                ("kind", text("annual")), ("legal_fact", text(fixture.fact)),
                ("rate", object([
                    ("source_sha256", text(fixture.source.to_hex())),
                    ("clause_start", number(0)), ("clause_end", number(TRACKER.len() as i64)),
                    ("start", number(rate_start as i64)), ("end", number((rate_start + 2) as i64)),
                    ("unit", text("percent")), ("determinant", text("deliveries_30")),
                ])),
            ])),
            ("tracker_projection", projection), ("true_up_coverage", JsonValue::Null),
        ])])),
    ])).unwrap();
    grant(rig, &[hash(&declaration)]);
    let receipt = rig.capture(&declaration, 340);
    let material = rig.material(&[&receipt], 350);
    let handle = FuelCaptureInput::from_captured(rig.scope.clone(), &material[0]).unwrap().capture_handle().unwrap();
    let ready = call(rig, "doctor.run", Args::new(), None);
    ok(&ready);
    fixture.panel.anchor = ready.envelope.anchor().unwrap().to_owned();
    ProjectionPanel { panel: deploy_capture(fixture.panel, &handle), handle, policy_source, policy_root }
}

fn projection(reply: &ServiceReply) -> &JsonValue {
    ok(reply);
    let rows = array(&reply.envelope.data()["rows"]);
    assert_eq!(rows.len(), 1);
    rows[0].get("tracker_projection").unwrap()
}

fn exact(numerator: &str, denominator: &str) -> JsonValue {
    object([("numerator", text(numerator)), ("denominator", text(denominator))])
}

#[test]
fn next_rate_uses_the_actual_derived_close_and_keeps_bound_carry() {
    for (case, cost, raw_n, raw_d, applied_n, applied_d, recovery, carry, bound) in [
        (ProjectionCase::Complete, "20", "1", "20", "1", "20", "5", "0", None),
        (ProjectionCase::NegativeRate, "5", "-1", "10", "-1", "10", "-10", "0", None),
        (ProjectionCase::Cap, "50", "7", "20", "1", "10", "10", "-25", Some("cap")),
        (ProjectionCase::Floor, "5", "-1", "10", "0", "1", "0", "10", Some("floor")),
    ] {
        let mut fixture = setup(case);
        let args = selection(&fixture.panel);
        let fuel = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
        let result = projection(&fuel);
        assert_eq!(result.get("complete"), Some(&JsonValue::Bool(true)));
        assert_eq!(result.get("opening_basis"), Some(&text("derived_previous_tracker_balance")));
        assert_eq!(result.get("prospective_at_decision"), Some(&JsonValue::Bool(false)));
        let calculated = result.get("projection").unwrap();
        for (field, expected) in [
            ("opening", rational("15")), ("forecast_cost", rational(cost)), ("forecast_determinant", rational("100")),
            ("raw_rate", exact(raw_n, raw_d)), ("applied_rate", exact(applied_n, applied_d)),
            ("projected_recovery", rational(recovery)), ("carry_balance", rational(carry)),
        ] {
            assert_eq!(calculated.get(field), Some(&expected), "{field}");
        }
        assert_eq!(calculated.get("bound_applied"), Some(&bound.map_or(JsonValue::Null, text)));
        assert_eq!(calculated.get("projected_rate_filed"), Some(&JsonValue::Bool(false)));
        assert_eq!(calculated.get("true_up_issued"), Some(&JsonValue::Bool(false)));
        let source = result.get("sources").unwrap().get("forecast_cost").unwrap();
        assert_eq!(source.get("filing_id"), Some(&text("synthetic-eligible-forecast")));
        assert!(source.get("fact_id").unwrap().as_str().unwrap().starts_with("ff_"));
        assert!(source.get("coordinate").unwrap().get("byte_range").is_some());
        assert!(source.get("operational_selection_digest").is_some());
        let captured = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
        assert_eq!(projection(&captured), result);
        assert_eq!(capture(&captured).get("owner"), Some(&rational("0")));
        assert_eq!(capture(&captured).get("holder"), Some(&rational("8")));
        assert_eq!(array(&fuel.envelope.data()["rows"])[0].get("derived").unwrap().get("tracker_balance_dth"),
            Some(&rational("15")));
    }
}

#[test]
fn missing_actual_balance_or_original_forecast_remains_typed_incomplete() {
    for (case, missing) in [
        (ProjectionCase::MissingOpening, "opening"),
        (ProjectionCase::MissingForecast, "forecast_cost"),
        (ProjectionCase::NilForecast, "forecast_cost"),
    ] {
        let mut fixture = setup(case);
        let args = selection(&fixture.panel);
        for verb in ["prover.fuel.show", "tariff.capture.show"] {
            let reply = call(&mut fixture.panel.rig, verb, args.clone(), None);
            let result = projection(&reply);
            assert_eq!(result.get("complete"), Some(&JsonValue::Bool(false)));
            let calculated = result.get("projection").unwrap();
            assert_eq!(calculated.get("state"), Some(&text("incomplete")));
            assert_eq!(calculated.get("missing"), Some(&JsonValue::Array(vec![text(missing)])));
            for field in ["raw_rate", "applied_rate", "projected_recovery", "carry_balance"] {
                assert_eq!(calculated.get(field), Some(&JsonValue::Null));
            }
            let original = result.get("sources").unwrap().get("forecast_cost").unwrap();
            if matches!(case, ProjectionCase::MissingForecast) { assert_eq!(original, &JsonValue::Null); }
            if matches!(case, ProjectionCase::NilForecast) {
                assert!(original.get("fact_id").is_some());
                assert_eq!(original.get("reported").unwrap().get("dth"), Some(&JsonValue::Null));
            }
        }
    }
}

#[test]
fn invalid_original_forecast_or_policy_never_becomes_a_projected_rate() {
    for (case, code) in [
        (ProjectionCase::ZeroDeterminantWithoutOpening, 201),
        (ProjectionCase::NegativeCostWithoutOpening, 201),
        (ProjectionCase::QuarterForecast, 270), (ProjectionCase::OtherRespondent, 270),
        (ProjectionCase::Station, 270), (ProjectionCase::WrongSource, 270),
        (ProjectionCase::LatePublication, 270), (ProjectionCase::Unavailable, 270),
        (ProjectionCase::NonAdjacent, 270), (ProjectionCase::Suspended, 222),
        (ProjectionCase::SplitBound, 270),
    ] {
        let mut fixture = setup(case);
        let args = selection(&fixture.panel);
        for verb in ["prover.fuel.show", "tariff.capture.show"] {
            let reply = call(&mut fixture.panel.rig, verb, args.clone(), None);
            refused(&reply, code);
            assert!(!reply.envelope.data().contains_key("rows"));
        }
    }
}

#[test]
fn projection_is_repeatable_read_only_and_survives_restart() {
    let mut fixture = setup(ProjectionCase::Complete);
    let args = selection(&fixture.panel);
    let heads = fixture.panel.rig.node.ledger().all_heads();
    let roots = fixture.panel.rig.node.cas().published_roots().clone();
    let first = call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None);
    ok(&first);
    fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
    let replay = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    assert_eq!(projection(&replay), projection(&first));
    assert_eq!(replay.envelope.data(), first.envelope.data());
    assert_eq!(fixture.panel.rig.node.ledger().all_heads(), heads);
    assert_eq!(fixture.panel.rig.node.cas().published_roots(), &roots);
}

#[test]
fn revoking_projection_policy_withholds_both_endpoints_before_damaged_cas() {
    let mut fixture = setup(ProjectionCase::Complete);
    let args = selection(&fixture.panel);
    ok(&call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None));
    let field = id(FUEL_CAPTURE_CLAUSE_FIELD);
    let mut revoked = false;
    for right in &mut fixture.panel.rig.fixture.current_rights {
        if right.source.source.to_hex() == fixture.policy_source.to_hex() { revoked |= right.fields.remove(&field); }
    }
    assert!(revoked);
    let epoch = fixture.panel.rig.fixture.disclosure.epoch() + 1;
    fixture.panel.rig.fixture.refresh_disclosure(epoch);
    fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
    let mut denied = Vec::new();
    for verb in ["prover.fuel.show", "tariff.capture.show"] {
        let reply = call(&mut fixture.panel.rig, verb, args.clone(), None);
        withheld(&reply);
        denied.push(reply.envelope.data().clone());
    }
    let (manifest, _) = fixture.panel.rig.node.cas().get_verified(fixture.policy_root).unwrap();
    let path = fixture.panel.rig.node.cas().chunk_path(manifest.chunks[0].digest);
    let original = fs::read(&path).unwrap();
    let mut damaged = original.clone();
    damaged[0] ^= 1;
    fs::write(&path, damaged).unwrap();
    for (index, verb) in ["prover.fuel.show", "tariff.capture.show"].into_iter().enumerate() {
        let reply = call(&mut fixture.panel.rig, verb, args.clone(), None);
        withheld(&reply);
        assert_eq!(reply.envelope.data(), &denied[index]);
    }
    fs::write(path, original).unwrap();
}
