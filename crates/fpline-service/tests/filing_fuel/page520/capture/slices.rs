//! A midyear tariff change resolved against independently captured original
//! duration facts. Sources are labelled synthetic regression evidence.
use super::*;

const FIRST: &[u8] = b"Synthetic tariff, January through September 2025. Retention is 25 percent of direct reported throughput for each declared zone. The retained-for-fuel element covers combined fuel used and signed LAUF. No annual proration. This is not live tariff authority.";
const LAST: &[u8] = b"Synthetic tariff, October through December 2025. Retention is 50 percent of direct reported throughput for each declared zone. The retained-for-fuel element covers combined fuel used and signed LAUF. No annual proration. This is not live tariff authority.";

#[derive(Clone, Copy)]
enum SliceCase {
    Complete, Tracker, MissingLast, NilLast, AnnualForLast, WrongSource,
    Unavailable, Gap, Overlap, Suspended, Zones, WrongZone,
}

struct SchedulePanel {
    panel: Panel,
    handle: JsonValue,
    facts: [LegalFactId; 2],
    sources: [SourceSha256; 2],
    roots: [Digest; 2],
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

fn zone(member: Option<&str>) -> JsonValue {
    member.map_or(JsonValue::Null, |member| object([
        ("axis", q("StationAxis")), ("member", q(member)),
    ]))
}

fn admit_clause(rig: &mut Rig, source: &CapturedBytes, witness: &CapturedBytes,
    start: Instant, end: Instant, second: bool, suspended: bool) -> LegalFactId {
    let act_at = date(2024, 12, 15);
    let status = if suspended { LegalStatus::Suspended } else { LegalStatus::Final { judicial_review_pending: false } };
    let mut spec = records_common::legal_spec(&world(), act_at.unix_seconds(), status);
    spec.kind = LegalKind::TariffRecord;
    spec.issuer = Issuer::Transporter(id("C001060"));
    spec.instrument = LegalInstrument { identity: id("synthetic-slice-clause"),
        version: id(if second { "v2" } else { "v1" }), locator: "synthetic interval fuel clause".into() };
    spec.act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: id("synthetic-regulator"), role: id("synthetic-tariff-officer"), world: world(),
        at: act_at, receipt: hash(witness.bytes()), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(act_at)).unwrap();
    spec.payload = LegalPayload::clause("synthetic original interval tariff".into(), sha(source.bytes())).unwrap();
    spec.time = LegalTime::new(SupportedTime::at(act_at), TimeInterval::new(start, end).unwrap(),
        AvailabilityTime::at(act_at), evidence(120));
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
    let now = if second { 141 } else { 140 };
    rig.time(now);
    let legal_scope = FilingDecisionScope { context: id("CELL-REG"), ..rig.scope.clone() };
    visible(rig.node.admit_legal_fact(&rig.credential, 501, &legal_scope, &LegalWrite {
        key: if second { "synthetic-slices-last" } else { "synthetic-slices-first" },
        fact: &fact, sources: vec![source], evidence: witness,
        available_to_decider: AvailabilityTime::at(at(now)),
    }, &registry(), &rig.fixture.context()).unwrap());
    fact.id()
}

fn setup(case: SliceCase) -> SchedulePanel {
    let mut panel = setup_panel(super::Case::Retention).deploy(true);
    let args = selection(&panel);
    let original = call(&mut panel.rig, "tariff.capture.show", args, None);
    ok(&original);
    let row = &array(&original.envelope.data()["rows"])[0];
    let term = row.get("term").unwrap().clone();
    let filing_source = row.get("source_sha256").unwrap().clone();
    panel.rig = panel.rig.reopen();
    let rig = &mut panel.rig;
    grant(rig, &[hash(FIRST), hash(LAST), hash(WITNESS)]);
    let first_receipt = rig.capture(FIRST, 100);
    let last_receipt = rig.capture(LAST, 110);
    let witness_receipt = rig.capture(WITNESS, 120);
    let materials = rig.material(&[&first_receipt, &last_receipt, &witness_receipt], 130);
    let beginning = date(2025, 1, 1);
    let change = date(2025, 10, 1);
    let ending = date(2026, 1, 1);
    let facts = [
        admit_clause(rig, &materials[0], &materials[2], beginning, change, false, false),
        admit_clause(rig, &materials[1], &materials[2], change, ending, true, matches!(case, SliceCase::Suspended)),
    ];
    let zonal = matches!(case, SliceCase::Zones);
    let early_rows = if zonal {
        vec![("north", "SliceThroughput", "current", Some("North"), "slice", "20"),
            ("south", "SliceThroughput", "current", Some("South"), "slice", "10")]
    } else { vec![("system", "SliceThroughput", "current", None, "slice", "40")] };
    let early = Filing::from_release(FilingRelease { ns: NS, entry: ENTRY, year: 2025,
        filing_id: id("synthetic-direct-first-slice"), published: 150 }, Some(3), false,
        &["SliceThroughput"], &early_rows);
    let late_amount = if matches!(case, SliceCase::NilLast) { "nil" } else { "60" };
    let mut late_rows = if zonal {
        vec![("north", "SliceThroughput", "q4", Some("North"), "slice", "30"),
            ("south", "SliceThroughput", "q4", Some("South"), "slice", "40")]
    } else { vec![("system", "SliceThroughput", "q4", None, "slice", late_amount)] };
    late_rows.extend([
        ("annual", "AnnualThroughput", "annual", None, "slice", "100"),
        ("opening", "OpeningBalance", "opening", None, "tracker", "10"),
        ("credits", "SettledCredits", "annual", None, "tracker", "3"),
    ]);
    let late = Filing::from_release(FilingRelease { ns: NS, entry: ENTRY, year: 2025,
        filing_id: id("synthetic-direct-last-slice"), published: 200 }, None, false,
        &["SliceThroughput", "AnnualThroughput", "OpeningBalance", "SettledCredits"], &late_rows);
    for (filing, start) in [(&early, 160), (&late, 210)] {
        let mut objects = vec![hash(filing.xml.as_bytes()), hash(filing.witness.as_bytes()), filing.act.id().digest()];
        objects.extend(filing.facts.values().map(|value| value.fact().digest()));
        grant(rig, &objects);
        rig.admit(filing, start, None,
            (matches!(case, SliceCase::Unavailable) && start == 160).then_some("system"));
    }
    let members = if zonal { vec![("north", Some("North")), ("south", Some("South"))] }
        else { vec![("system", matches!(case, SliceCase::WrongZone).then_some("North"))] };
    let mut slices = Vec::new();
    for (slot, member) in members {
        for index in 0..2 {
            let bytes = if index == 0 { FIRST } else { LAST };
            let token = if index == 0 { "25" } else { "50" };
            let start = std::str::from_utf8(bytes).unwrap().find(&format!("{token} percent")).unwrap();
            let mut determinant = if index == 1 && matches!(case, SliceCase::MissingLast) { JsonValue::Null }
                else if index == 1 { selected(&late, if matches!(case, SliceCase::AnnualForLast) { "annual" } else { slot }) }
                else { selected(&early, slot) };
            if index == 1 && matches!(case, SliceCase::WrongSource) {
                owner::map(&mut determinant).insert("source_sha256".into(), text(sha(b"different original source").to_hex()));
            }
            let first_end = if matches!(case, SliceCase::Gap) { date(2025, 9, 30) }
                else if matches!(case, SliceCase::Overlap) { date(2025, 10, 2) } else { change };
            slices.push(object([
                ("id", text(format!("{slot}-{}", if index == 0 { "first" } else { "last" }))),
                ("zone", zone(member)),
                ("start_unix_secs", number(if index == 0 { beginning } else { change }.unix_seconds())),
                ("end_unix_secs", number(if index == 0 { first_end } else { ending }.unix_seconds())),
                ("legal_fact", text(facts[index])), ("determinant", determinant),
                ("rate", object([
                    ("source_sha256", text(sha(bytes).to_hex())),
                    ("clause_start", number(0)), ("clause_end", number(bytes.len() as i64)),
                    ("start", number(start as i64)), ("end", number((start + token.len()) as i64)),
                    ("unit", text("percent")),
                ])),
            ]));
        }
    }
    // Source-order differences cannot change the declared partition's order.
    slices.reverse();
    let tracker = matches!(case, SliceCase::Tracker);
    let declaration = json::encode(&object([
        ("schema", text("fpline.fuel-capture/4")),
        ("terms", JsonValue::Array(vec![object([
            ("term", term), ("filing_source_sha256", filing_source),
            ("instrument", text("synthetic-slice-clause")),
            ("mechanism", text(if tracker { "tracker_with_true_up" } else { "fixed_retention" })),
            ("settlement_unix_secs", if tracker { number(at(300).unix_seconds()) } else { JsonValue::Null }),
            ("tracker", if tracker { object([
                ("opening", selected(&late, "opening")), ("settled_credits", selected(&late, "credits")),
            ]) } else { JsonValue::Null }),
            ("comparison_form", text("combined")),
            ("basis", object([("kind", text("slices")), ("slices", JsonValue::Array(slices))])),
        ])])),
    ])).unwrap();
    grant(rig, &[hash(&declaration)]);
    let receipt = rig.capture(&declaration, 260);
    let material = rig.material(&[&receipt], 270);
    let handle = FuelCaptureInput::from_captured(rig.scope.clone(), &material[0]).unwrap().capture_handle().unwrap();
    let ready = call(rig, "doctor.run", Args::new(), None);
    ok(&ready);
    panel.anchor = ready.envelope.anchor().unwrap().to_owned();
    let sources = [sha(FIRST), sha(LAST)];
    let roots = [first_receipt.raw.as_ref().unwrap().cas_root, last_receipt.raw.as_ref().unwrap().cas_root];
    SchedulePanel { panel: deploy_capture(panel, &handle), handle, facts, sources, roots }
}

#[test]
fn direct_midyear_sources_feed_both_annual_ledger_and_composite_capture() {
    for case in [SliceCase::Complete, SliceCase::Tracker] {
        let tracker = matches!(case, SliceCase::Tracker);
        let mut fixture = setup(case);
        let args = selection(&fixture.panel);
        let fuel = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
        let captured = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
        ok(&fuel);
        let attribution = capture(&captured);
        let row = &array(&fuel.envelope.data()["rows"])[0];
        let captured_row = &array(&captured.envelope.data()["rows"])[0];
        assert_eq!(row.get("derived"), captured_row.get("derived"));
        let compared = &array(fuel.envelope.data()["retained_used"].get("cases_in_page").unwrap())[0];
        assert_eq!(compared.get("tariff_evidence"), row.get("tariff_evidence"));
        assert_eq!(compared.get("comparison_form"), Some(&text("combined")));
        // The explicit clause form compares filed retained-for-fuel 21 with
        // fuel used 20 plus signed LAUF -3, independently of tariff recovery.
        for (field, value) in [("retained_dth", "21"), ("used_dth", "17"), ("difference_dth", "4")] {
            assert_eq!(compared.get(field), Some(&rational(value)), "filed comparison {field}");
        }
        let consistency = compared.get("tariff_consistency").unwrap();
        if tracker {
            assert_eq!(consistency, &object([("status", text("not_evaluated"))]));
        } else {
            assert_eq!(consistency.get("tariff_retained_dth"), Some(&rational("40")));
            assert_eq!(consistency.get("absolute_difference_dth"), Some(&rational("19")));
        }
        let derived = row.get("derived").unwrap();
        // Direct 40 * 25% + 60 * 50% = 40, rather than any annual time allocation.
        for (field, value) in [("tariff_retained_dth", "40"), ("actual_dth", "17"),
            ("tariff_difference_dth", "23"), ("filed_retained_dth", "23"), ("filed_difference_dth", "6")] {
            assert_eq!(derived.get(field), Some(&rational(value)), "{field}");
        }
        assert_eq!(derived.get("tracker_balance_dth"), Some(&if tracker { rational("30") } else { JsonValue::Null }));
        assert_eq!(attribution.get("total"), Some(&rational("23")));
        assert_eq!(attribution.get("owner"), Some(&rational(if tracker { "0" } else { "23" })));
        assert_eq!(attribution.get("holder"), Some(&rational(if tracker { "23" } else { "0" })));
        assert_eq!(attribution.get("clause"), Some(&JsonValue::Null));
        let coverage = attribution.get("clause_coverage").unwrap();
        let clauses = array(coverage.get("slices").unwrap());
        assert_eq!(clauses.len(), 2);
        let encoded = String::from_utf8(json::encode(coverage).unwrap()).unwrap();
        for fact in fixture.facts { assert!(encoded.contains(&fact.to_string())); }
        let tariff = row.get("tariff_evidence").unwrap();
        assert_eq!(tariff.get("legal_fact"), Some(&JsonValue::Null));
        let sources = tariff.get("slices").unwrap();
        let slices = array(sources.get("slices").unwrap());
        assert_eq!(slices.len(), 2);
        for slice in slices {
            let original = slice.get("determinant").unwrap();
            assert!(original.get("fact_id").unwrap().as_str().unwrap().starts_with("ff_"));
            assert!(original.get("coordinate").unwrap().get("byte_range").is_some());
            assert!(original.get("public_selection_digest").is_some());
            assert!(original.get("operational_selection_digest").is_some());
        }
    }
}

#[test]
fn missing_or_nil_slice_does_not_borrow_the_reported_annual_determinant() {
    for case in [SliceCase::MissingLast, SliceCase::NilLast] {
        let mut fixture = setup(case);
        let args = selection(&fixture.panel);
        let fuel = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
        let captured = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
        ok(&fuel);
        ok(&captured);
        let row = &array(&fuel.envelope.data()["rows"])[0];
        let derived = row.get("derived").unwrap();
        assert_eq!(derived.get("actual_dth"), Some(&rational("17")));
        assert_eq!(derived.get("filed_retained_dth"), Some(&rational("23")));
        assert_eq!(derived.get("tariff_retained_dth"), Some(&JsonValue::Null));
        assert_eq!(derived.get("tariff_difference_dth"), Some(&JsonValue::Null));
        assert_eq!(row.get("basis_status"), Some(&text("missing_basis")));
        let slices = array(row.get("tariff_evidence").unwrap().get("slices").unwrap().get("slices").unwrap());
        let missing = slices.iter().find(|slice| slice.get("id") == Some(&text("system-last"))).unwrap()
            .get("determinant").unwrap();
        if matches!(case, SliceCase::MissingLast) { assert_eq!(missing, &JsonValue::Null); }
        else {
            assert!(missing.get("coordinate").unwrap().get("byte_range").is_some());
            assert_eq!(missing.get("reported").unwrap().get("dth"), Some(&JsonValue::Null));
        }
        let captured = &array(&captured.envelope.data()["rows"])[0];
        assert_eq!(captured.get("derived"), row.get("derived"));
        assert_eq!(captured.get("capture_complete"), Some(&JsonValue::Bool(false)));
        assert_eq!(captured.get("capture"), Some(&JsonValue::Null));
        let year = &array(&fuel.envelope.data()["annual_population"])[0];
        assert_eq!(year.get("members"), Some(&number(1)));
        assert_eq!(year.get("classified").unwrap().get("numerator"), Some(&number(1)));
    }
}

#[test]
fn mismatched_source_time_zone_or_availability_never_becomes_a_slice_amount() {
    for (case, code) in [(SliceCase::AnnualForLast, 270), (SliceCase::WrongSource, 270),
        (SliceCase::Unavailable, 270), (SliceCase::WrongZone, 270), (SliceCase::Gap, 222),
        (SliceCase::Overlap, 222), (SliceCase::Suspended, 222)] {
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
fn explicit_zones_sum_original_direct_durations_without_collapsing_their_coverage() {
    let mut fixture = setup(SliceCase::Zones);
    let args = selection(&fixture.panel);
    let fuel = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
    let captured = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    ok(&fuel);
    let attribution = capture(&captured);
    let row = &array(&fuel.envelope.data()["rows"])[0];
    let exact = |numerator| object([("numerator", text(numerator)), ("denominator", text("2"))]);
    // North: 20/4 + 30/2. South: 10/4 + 40/2. Their sum is 85/2 Dth.
    assert_eq!(row.get("derived").unwrap().get("tariff_retained_dth"), Some(&exact("85")));
    assert_eq!(attribution.get("owner"), Some(&exact("51")));
    let sources = row.get("tariff_evidence").unwrap().get("slices").unwrap();
    assert_eq!(array(sources.get("zones").unwrap()).len(), 2);
    assert_eq!(array(sources.get("slices").unwrap()).len(), 4);
    let coverage = attribution.get("clause_coverage").unwrap();
    assert_eq!(array(coverage.get("slices").unwrap()).len(), 4);
    assert_eq!(attribution.get("clause"), Some(&JsonValue::Null));
}

#[test]
fn original_slice_result_is_read_only_and_identical_after_restart() {
    let mut fixture = setup(SliceCase::Complete);
    let args = selection(&fixture.panel);
    let heads = fixture.panel.rig.node.ledger().all_heads();
    let roots = fixture.panel.rig.node.cas().published_roots().clone();
    let first = call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None);
    ok(&first);
    fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
    let replay = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    ok(&replay);
    assert_eq!(replay.envelope.data(), first.envelope.data());
    assert_eq!(fixture.panel.rig.node.ledger().all_heads(), heads);
    assert_eq!(fixture.panel.rig.node.cas().published_roots(), &roots);
}

#[test]
fn revoking_one_composite_clause_withholds_both_endpoints_before_damaged_cas() {
    let mut fixture = setup(SliceCase::Complete);
    let args = selection(&fixture.panel);
    ok(&call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None));
    let field = id(FUEL_CAPTURE_CLAUSE_FIELD);
    let mut revoked = false;
    for right in &mut fixture.panel.rig.fixture.current_rights {
        if right.source.source.to_hex() == fixture.sources[1].to_hex() { revoked |= right.fields.remove(&field); }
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
    let (manifest, _) = fixture.panel.rig.node.cas().get_verified(fixture.roots[1]).unwrap();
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
