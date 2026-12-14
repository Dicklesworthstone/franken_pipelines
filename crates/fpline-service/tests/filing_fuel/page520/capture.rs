//! Capture attribution through governed filing, source and legal stores.
//! All issuer text and classifications are labelled synthetic regressions;
//! admission here does not establish a live tariff or qualify a known answer.
use super::*;
#[path = "capture/tracker.rs"]
mod tracker;
#[path = "capture/slices.rs"]
mod slices;
#[path = "capture/comparison.rs"]
mod comparison;
#[path = "capture/projection.rs"]
mod projection;
#[path = "capture/coverage.rs"]
mod coverage;
use fpline_service::{FUEL_CAPTURE_CLAUSE_FIELD, FuelCaptureInput, legal_store::LegalWrite};
use fpline_time::Instant;

fn selection(panel: &Panel) -> Args {
    Args::from([
        ("as_of".into(), text(&panel.anchor)),
        ("company_id".into(), text("C001060")),
        ("year".into(), number(2025)),
    ])
}

fn rational(numerator: &str) -> JsonValue {
    object([("numerator", text(numerator)), ("denominator", text("1"))])
}

fn capture(reply: &ServiceReply) -> &JsonValue {
    ok(reply);
    let rows = array(&reply.envelope.data()["rows"]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("capture_complete"), Some(&JsonValue::Bool(true)));
    rows[0].get("capture").unwrap()
}

#[test]
fn captured_filing_gap_stays_unattributed_without_a_source_selected_clause() {
    let mut panel = setup_panel(Case::Retention).deploy(true);
    let heads = panel.rig.node.ledger().all_heads();
    let roots = panel.rig.node.cas().published_roots().clone();
    let args = selection(&panel);
    let reply = call(&mut panel.rig, "tariff.capture.show", args.clone(), None);
    let attribution = capture(&reply);
    for (field, amount) in [("total", "6"), ("owner", "0"), ("holder", "0"), ("system", "6")] {
        assert_eq!(attribution.get(field), Some(&rational(amount)), "{field}");
    }
    assert_eq!(attribution.get("class"), Some(&JsonValue::Null));
    assert_eq!(attribution.get("clause"), Some(&JsonValue::Null));
    assert_eq!(attribution.get("unattributed_reason"), Some(&text("missing-clause")));
    assert_eq!(attribution.get("physical_savings_attribution"), Some(&JsonValue::Bool(false)));
    assert_eq!(attribution.get("claim_level"), Some(&text("screen-only")));
    assert!(attribution.get("id").unwrap().as_str().unwrap().starts_with("cat_"));
    let data = reply.envelope.data();
    assert_eq!(data["capture_source_sha256"], JsonValue::Null);
    assert_eq!(data["mechanism_qualified"], JsonValue::Bool(false));
    assert_eq!(data["tariff_recovery_verified"], JsonValue::Bool(false));
    let row = &array(&data["rows"])[0];
    assert_eq!(row.get("negative_lauf"), Some(&JsonValue::Bool(true)));
    let derived = row.get("derived").unwrap();
    for (field, amount) in [("actual_dth", "17"), ("filed_retained_dth", "23"), ("filed_difference_dth", "6")] {
        assert_eq!(derived.get(field), Some(&rational(amount)));
    }
    let mut alias = args.clone();
    alias.insert("term".into(), text("fuel-lauf"));
    assert_eq!(call(&mut panel.rig, "tariff.capture.show", alias, None).envelope.data(), data);
    let mut single = args.clone();
    single.insert("term".into(), row.get("term").unwrap().clone());
    assert_eq!(call(&mut panel.rig, "tariff.capture.show", single, None).envelope.data(), data);
    assert_eq!(call(&mut panel.rig, "tariff.capture.show", args.clone(), None).envelope.data(), data);
    assert_eq!(panel.rig.node.ledger().all_heads(), heads);
    assert_eq!(panel.rig.node.cas().published_roots(), &roots);
    let mut panel = panel.deploy(true);
    assert_eq!(call(&mut panel.rig, "tariff.capture.show", args, None).envelope.data(), data);
    assert_eq!(panel.rig.node.ledger().all_heads(), heads);
    assert_eq!(panel.rig.node.cas().published_roots(), &roots);
}

#[test]
fn reader_cannot_inject_capture_value_mechanism_status_or_provenance() {
    let mut panel = setup_panel(Case::Retention).deploy(true);
    let args = selection(&panel);
    let heads = panel.rig.node.ledger().all_heads();
    for (field, value) in [
        ("owner", rational("6")), ("total", rational("6")),
        ("class", text("fixed_retention")), ("mechanism", text("fixed_retention")),
        ("retained_dth", rational("23")), ("rate", rational("1")),
        ("status", text("final")), ("legal_fact", text(format!("lf_{}", "ab".repeat(32)))),
        ("source_sha256", text(sha(b"unretained caller evidence").to_hex())),
        ("term", number(1)), ("term", text("other-mechanism")),
        ("term", text("fuel-lauf-ab")), ("term", text(format!("fuel-lauf-{}", "AB".repeat(32)))),
        ("year", text("2025")), ("limit", number(257)),
    ] {
        let mut injected = args.clone();
        injected.insert(field.into(), value);
        let reply = call(&mut panel.rig, "tariff.capture.show", injected, None);
        refused(&reply, 201);
        for key in ["rows", "capture", "owner", "total", "capture_source_sha256"] {
            assert!(!reply.envelope.data().contains_key(key), "{field} exposed {key}");
        }
    }
    let mut swapped = args;
    swapped.insert("snapshot_sha256".into(), text(sha(b"another source panel").to_hex()));
    withheld(&call(&mut panel.rig, "tariff.capture.show", swapped, None));
    assert_eq!(panel.rig.node.ledger().all_heads(), heads);
}

#[test]
fn missing_retained_quantity_is_not_a_zero_capture_and_hidden_inputs_refuse() {
    for case in [Case::Complete, Case::RetentionAbsent, Case::RetentionConcealed, Case::RetentionSwapped] {
        let mut panel = setup_panel(case).deploy(true);
        let args = selection(&panel);
        let reply = call(&mut panel.rig, "tariff.capture.show", args, None);
        if matches!(case, Case::RetentionConcealed | Case::RetentionSwapped) {
            withheld(&reply);
        } else {
            ok(&reply);
            let row = &array(&reply.envelope.data()["rows"])[0];
            assert_eq!(row.get("capture_complete"), Some(&JsonValue::Bool(false)));
            assert_eq!(row.get("capture"), Some(&JsonValue::Null));
            assert_eq!(row.get("derived").unwrap().get("filed_difference_dth"), Some(&JsonValue::Null));
        }
    }
}

const FIXED: &[u8] = b"Synthetic regression tariff, full calendar year 2025. Fixed retention is 25 percent of deliveries. The carrier retains the difference until the next rate case. This is not a live tariff or independently qualified authority.";
const TRACKER: &[u8] = b"Synthetic regression tariff, full calendar year 2025. Tracker retention is 25 percent of deliveries, with principal returned to shippers at the stated true-up settlement. This is not a live tariff or independently qualified authority.";
const WITNESS: &[u8] = b"Synthetic source-owner witness: the independently admitted issuer act applies for the declared 2025 interval. Original tariff bytes, legal status and publication are bound by this regression fixture, not inferred from a viewer or retrieval time.";

struct ClausePanel {
    panel: Panel,
    handle: JsonValue,
    fact: LegalFactId,
    source: SourceSha256,
    declaration: SourceSha256,
    source_root: Digest,
}

fn grant(rig: &mut Rig, objects: &[Digest]) {
    let field = id(FUEL_CAPTURE_CLAUSE_FIELD);
    for right in &mut rig.fixture.current_rights {
        right.byte_objects.extend(objects.iter().copied());
        right.fields.insert(field.clone());
    }
    for permission in &mut rig.fixture.spec.permissions {
        permission.rights.byte_objects.extend(objects.iter().copied());
        permission.rights.fields.insert(field.clone());
    }
    for usage in rig.fixture.usage.sources.values_mut() { usage.fields.insert(field.clone()); }
    rig.fixture.spec.epoch += 1;
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
}

fn deploy_capture(mut panel: Panel, handle: &JsonValue) -> Panel {
    let rig = &panel.rig;
    let mut config = owner::bundle(&world(), rig.fixture.disclosure.epoch(), &Label::public(),
        &rig.fixture.entitlements, &rig.fixture.current_rights, &rig.scope, &rig.fixture.usage);
    let fields = owner::map(&mut config);
    fields.insert("schema".into(), text("fpline.filing-deployment/15"));
    for name in ["return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs",
        "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs", "index_known_answers",
        "notice_history_known_answers", "forecast_filing_sources"] {
        fields.insert(name.into(), JsonValue::Array(vec![]));
    }
    fields.insert("page520_panels".into(), JsonValue::Array(vec![object([
        ("reader", text("reader")), ("captures", panel.handles.clone()),
    ])]));
    fields.insert("fuel_capture_inputs".into(), JsonValue::Array(vec![object([
        ("reader", text("reader")), ("capture", handle.clone()),
    ])]));
    let path = rig.dir.join("fuel-capture-owner.json");
    {
        let mut file = fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(&path).unwrap();
        file.write_all(&json::encode(&config).unwrap()).unwrap();
        file.sync_all().unwrap();
    }
    let Rig { dir, node, fixture, plan, scope, clock, .. } = panel.rig;
    drop(node);
    let mut node = ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [72;32], None, Box::new(clock.clone())).unwrap();
    node.install_filing_deployment(load_filing_deployment(&path).unwrap()).unwrap();
    let credential = node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::Service, "fplined", 501);
    panel.rig = Rig { dir, node, fixture, plan, scope, clock, credential };
    panel
}

fn clause_panel(tracker: bool, status: LegalStatus, whole_year: bool) -> ClausePanel {
    clause_panel_for(Case::Retention, tracker, status, whole_year)
}

fn clause_panel_for(case: Case, tracker: bool, status: LegalStatus, whole_year: bool) -> ClausePanel {
    clause_panel_with_text(case, tracker, status, whole_year, if tracker { TRACKER } else { FIXED }, "25")
}

fn clause_panel_with_text(case: Case, tracker: bool, status: LegalStatus, whole_year: bool,
    bytes: &[u8], rate_token: &str) -> ClausePanel {
    let mut panel = setup_panel(case).deploy(true);
    let args = selection(&panel);
    let original = call(&mut panel.rig, "tariff.capture.show", args, None);
    ok(&original);
    let row = &array(&original.envelope.data()["rows"])[0];
    let term = row.get("term").unwrap().clone();
    let filing_source = row.get("source_sha256").unwrap().clone();
    panel.rig = panel.rig.reopen();
    let rig = &mut panel.rig;
    grant(rig, &[hash(bytes), hash(WITNESS)]);
    let source_receipt = rig.capture(bytes, 100);
    let witness_receipt = rig.capture(WITNESS, 110);
    let materials = rig.material(&[&source_receipt, &witness_receipt], 120);
    let source = &materials[0];
    let witness = &materials[1];
    let date = |year, month, day| Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap();
    let act_at = date(2024, 12, 15);
    let effective = TimeInterval::new(date(2025, 1, 1),
        if whole_year { date(2026, 1, 1) } else { date(2025, 7, 1) }).unwrap();
    let mut spec = records_common::legal_spec(&world(), act_at.unix_seconds(), status);
    spec.kind = LegalKind::TariffRecord;
    spec.issuer = Issuer::Transporter(id("C001060"));
    spec.instrument = LegalInstrument { identity: id("synthetic-fuel-clause"), version: id("v1"),
        locator: "synthetic full-year fuel-retention clause".into() };
    spec.act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor: id("synthetic-regulator"), role: id("synthetic-tariff-officer"), world: world(),
        at: act_at, receipt: hash(witness.bytes()), origin: IssuerActOrigin::Ingested,
    }, SupportedTime::at(act_at)).unwrap();
    spec.payload = LegalPayload::clause("synthetic captured original tariff bytes".into(), sha(bytes)).unwrap();
    spec.time = LegalTime::new(SupportedTime::at(act_at), effective,
        AvailabilityTime::at(act_at), evidence(110));
    spec.conditions.clear();
    spec.refund_conditions.clear();
    spec.retroactivity = Retroactivity::None;
    // Only the tariff is the clause's numerical source. The separate issuer
    // witness remains bound by act.receipt, retained evidence and full rights.
    spec.provenance = RecordProvenance::default();
    spec.provenance.sources.insert(source.metadata().source_sha256);
    spec.input_restrictions = BTreeMap::from([(
        RecordInputId::Source(source.metadata().source_sha256), source.admission().restrictions.clone(),
    )]);
    spec.confidentiality = source.admission().restrictions.label.join(&witness.admission().restrictions.label).unwrap();
    spec.rights = source.admission().restrictions.rights.join(&witness.admission().restrictions.rights).unwrap();
    let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    grant(rig, &[fact.id().digest()]);
    rig.time(130);
    let legal_scope = FilingDecisionScope { context: id("CELL-REG"), ..rig.scope.clone() };
    visible(rig.node.admit_legal_fact(&rig.credential, 501, &legal_scope, &LegalWrite {
        key: "synthetic-fuel-clause", fact: &fact, sources: vec![source], evidence: witness,
        available_to_decider: AvailabilityTime::at(at(130)),
    }, &registry(), &rig.fixture.context()).unwrap());
    let rate_start = std::str::from_utf8(bytes).unwrap().find(&format!("{rate_token} percent")).unwrap();
    let declaration = json::encode(&object([
        ("schema", text("fpline.fuel-capture/1")),
        ("terms", JsonValue::Array(vec![object([
            ("term", term), ("filing_source_sha256", filing_source),
            ("instrument", text("synthetic-fuel-clause")), ("legal_fact", text(fact.id())),
            ("mechanism", text(if tracker { "tracker_with_true_up" } else { "fixed_retention" })),
            ("settlement_unix_secs", if tracker { number(at(300).unix_seconds()) } else { JsonValue::Null }),
            ("rate", object([
                ("source_sha256", text(sha(bytes).to_hex())),
                ("clause_start", number(0)), ("clause_end", number(bytes.len() as i64)),
                ("start", number(rate_start as i64)), ("end", number((rate_start + rate_token.len()) as i64)),
                ("unit", text("percent")), ("determinant", text("deliveries_30")),
            ])),
        ])])),
    ])).unwrap();
    grant(rig, &[hash(&declaration)]);
    let receipt = rig.capture(&declaration, 140);
    let material = rig.material(&[&receipt], 150);
    let handle = FuelCaptureInput::from_captured(rig.scope.clone(), &material[0]).unwrap().capture_handle().unwrap();
    let served = call(rig, "doctor.run", Args::new(), None);
    ok(&served);
    panel.anchor = served.envelope.anchor().unwrap().to_owned();
    let source_root = source_receipt.raw.as_ref().unwrap().cas_root;
    ClausePanel { panel: deploy_capture(panel, &handle), handle, fact: fact.id(),
        source: sha(bytes), declaration: sha(&declaration), source_root }
}

#[test]
fn original_tariff_percentage_and_selected_legal_clause_determine_capture() {
    for tracker in [false, true] {
        let mut fixture = clause_panel(tracker, LegalStatus::Final { judicial_review_pending: false }, true);
        let args = selection(&fixture.panel);
        let reply = call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None);
        let attribution = capture(&reply);
        // Tariff 25% * 100 deliveries = 25, independently of filed retained 23.
        // Signed LAUF is -3, so the clause-based difference is 25 - 20 - (-3) = 8.
        for (field, amount) in [("total", "8"), ("owner", if tracker { "0" } else { "8" }),
            ("holder", if tracker { "8" } else { "0" }), ("system", "0")] {
            assert_eq!(attribution.get(field), Some(&rational(amount)), "{field}");
        }
        assert_eq!(attribution.get("class"), Some(&text(if tracker { "tracker_with_true_up" } else { "fixed_retention" })));
        assert_eq!(attribution.get("clause").unwrap().get("legal_fact_id"), Some(&text(fixture.fact)));
        assert_eq!(attribution.get("clause").unwrap().get("source_sha256"), Some(&text(fixture.source.to_hex())));
        assert_eq!(attribution.get("physical_savings_attribution"), Some(&JsonValue::Bool(false)));
        assert_eq!(attribution.get("timing_interest").unwrap().get("owner"), Some(&rational("0")));
        assert_eq!(reply.envelope.data()["capture_source_sha256"], text(fixture.declaration.to_hex()));
        let row = &array(&reply.envelope.data()["rows"])[0];
        assert_eq!(row.get("negative_lauf"), Some(&JsonValue::Bool(true)));
        assert_eq!(row.get("measurement_dominated"), Some(&JsonValue::Bool(true)));
        assert_eq!(row.get("physical_savings_claimed"), Some(&JsonValue::Bool(false)));
        assert_eq!(row.get("derived").unwrap().get("filed_retained_dth"), Some(&rational("23")));
        assert_eq!(row.get("derived").unwrap().get("filed_difference_dth"), Some(&rational("6")));
        assert_eq!(row.get("derived").unwrap().get("tariff_retained_dth"), Some(&rational("25")));
        assert_eq!(row.get("derived").unwrap().get("tariff_difference_dth"), Some(&rational("8")));
        assert_eq!(row.get("capture_basis").unwrap().get("kind"), Some(&text("source_selected_tariff")));
        assert_eq!(row.get("capture_basis").unwrap().get("reported_surplus_dth"), Some(&rational("6")));
        assert_eq!(row.get("capture_basis").unwrap().get("tariff_surplus_dth"), Some(&rational("8")));
        assert_eq!(row.get("derived").unwrap().get("tracker_balance_dth"), Some(&JsonValue::Null));
        assert_eq!(row.get("capture_basis").unwrap().get("annual_tracker_delta_dth"),
            Some(&if tracker { rational("8") } else { JsonValue::Null }));
        assert_eq!(row.get("tariff_basis"), Some(&text(if tracker { "tracker" } else { "fixed_retention" })));
        assert_eq!(row.get("basis_status"), Some(&text("matched")));
        assert_eq!(row.get("unknown_cause"), Some(&JsonValue::Null));
        let fuel = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
        ok(&fuel);
        let fuel_row = &array(&fuel.envelope.data()["rows"])[0];
        for field in ["reported", "derived", "tariff_basis", "tariff_evidence", "basis_status",
            "unknown_cause", "negative_lauf", "exception"] {
            assert_eq!(fuel_row.get(field), row.get(field), "divergent fuel/capture {field}");
        }
        assert_eq!(fuel.envelope.data()["annual_population"], reply.envelope.data()["annual_population"]);
        assert_eq!(fuel.envelope.data()["capture_source_sha256"], text(fixture.declaration.to_hex()));
        assert_eq!(fuel.envelope.data()["filing_cut_unix_secs"], number(at(48).unix_seconds()));
        let tariff = fuel_row.get("tariff_evidence").unwrap();
        assert_eq!(tariff.get("legal_fact"), Some(&text(fixture.fact)));
        assert_eq!(tariff.get("decision_unix_secs"), Some(&fuel.envelope.data()["cut_unix_secs"]));
        assert_eq!(array(tariff.get("zones").unwrap())[0].get("determinant").unwrap().get("dth"), Some(&rational("100")));
        if tracker {
            assert_eq!(tariff.get("tracker").unwrap().get("opening"), Some(&JsonValue::Null));
            assert_eq!(tariff.get("tracker").unwrap().get("true_up_posted"), Some(&JsonValue::Null));
        }
        let year = &array(&fuel.envelope.data()["annual_population"])[0];
        for share in ["captured", "classified"] {
            assert_eq!(year.get(share).unwrap().get("numerator"), Some(&number(1)));
            assert_eq!(year.get(share).unwrap().get("denominator"), Some(&number(1)));
        }
        assert_eq!(year.get("unknown_by_cause"), Some(&JsonValue::Object(BTreeMap::new())));
        if !tracker {
            assert_eq!(attribution.get("terms").unwrap().get("lauf_dth"), Some(&rational("-3")));
            assert_eq!(attribution.get("measurement_dominated"), Some(&JsonValue::Bool(true)));
        }
        let heads = fixture.panel.rig.node.ledger().all_heads();
        fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
        assert_eq!(call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None).envelope.data(), reply.envelope.data());
        assert_eq!(call(&mut fixture.panel.rig, "prover.fuel.show", args, None).envelope.data(), fuel.envelope.data());
        assert_eq!(fixture.panel.rig.node.ledger().all_heads(), heads);
    }
}

#[test]
fn a_nonoperative_or_partial_year_clause_cannot_authorize_the_annual_gap() {
    for (status, whole_year) in [(LegalStatus::Suspended, true),
        (LegalStatus::Final { judicial_review_pending: false }, false)] {
        let mut fixture = clause_panel(false, status, whole_year);
        let args = selection(&fixture.panel);
        let reply = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
        refused(&reply, 222);
        assert!(!reply.envelope.data().contains_key("rows"));
        let args = selection(&fixture.panel);
        let reply = call(&mut fixture.panel.rig, "prover.fuel.show", args, None);
        refused(&reply, 222);
        assert!(!reply.envelope.data().contains_key("rows"));
    }
}

#[test]
fn revoked_clause_fields_withhold_capture_before_opening_damaged_source_bytes() {
    for interpretation in [false, true] {
        let mut fixture = clause_panel(false, LegalStatus::Final { judicial_review_pending: false }, true);
        let args = selection(&fixture.panel);
        ok(&call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None));
        let field = id(FUEL_CAPTURE_CLAUSE_FIELD);
        let target = if interpretation { fixture.declaration } else { fixture.source };
        let mut revoked = false;
        for right in &mut fixture.panel.rig.fixture.current_rights {
            if right.source.source.to_hex() == target.to_hex() { revoked |= right.fields.remove(&field); }
        }
        assert!(revoked);
        let next_epoch = fixture.panel.rig.fixture.disclosure.epoch() + 1;
        fixture.panel.rig.fixture.refresh_disclosure(next_epoch);
        fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
        let denied = call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None);
        withheld(&denied);
        let fuel_denied = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
        withheld(&fuel_denied);
        let (manifest, _) = fixture.panel.rig.node.cas().get_verified(fixture.source_root).unwrap();
        let path = fixture.panel.rig.node.cas().chunk_path(manifest.chunks[0].digest);
        let original = fs::read(&path).unwrap();
        let mut damaged = original.clone();
        damaged[0] ^= 1;
        fs::write(&path, &damaged).unwrap();
        let denied_damaged = call(&mut fixture.panel.rig, "tariff.capture.show", args.clone(), None);
        withheld(&denied_damaged);
        assert_eq!(denied_damaged.envelope.data(), denied.envelope.data());
        let fuel_damaged = call(&mut fixture.panel.rig, "prover.fuel.show", args, None);
        withheld(&fuel_damaged);
        assert_eq!(fuel_damaged.envelope.data(), fuel_denied.envelope.data());
        fs::write(path, original).unwrap();
    }
}

#[test]
fn missing_fuel_lauf_or_determinant_preserves_classified_rows_without_inventing_value() {
    for (case, expected_retained, expected_actual, basis_status) in [
        (Case::Complete, Some("25"), None, "matched"),
        (Case::RetentionMissingFuel, Some("25"), None, "matched"),
        (Case::RetentionMissingLauf, Some("25"), None, "matched"),
        (Case::RetentionMissingDeliveries, None, Some("17"), "missing_basis"),
    ] {
        let mut fixture = clause_panel_for(case, false, LegalStatus::Final { judicial_review_pending: false }, true);
        let args = selection(&fixture.panel);
        let fuel = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
        let capture = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
        ok(&fuel);
        ok(&capture);
        let row = &array(&fuel.envelope.data()["rows"])[0];
        let captured = &array(&capture.envelope.data()["rows"])[0];
        assert_eq!(row.get("derived"), captured.get("derived"));
        assert_eq!(row.get("tariff_basis"), Some(&text("fixed_retention")));
        assert_eq!(row.get("basis_status"), Some(&text(basis_status)));
        let derived = row.get("derived").unwrap();
        assert_eq!(derived.get("tariff_retained_dth"), Some(&expected_retained.map_or(JsonValue::Null, rational)));
        assert_eq!(derived.get("actual_dth"), Some(&expected_actual.map_or(JsonValue::Null, rational)));
        assert_eq!(derived.get("tariff_difference_dth"), Some(&JsonValue::Null));
        assert_eq!(derived.get("tracker_balance_dth"), Some(&JsonValue::Null));
        assert_eq!(captured.get("capture"), Some(&JsonValue::Null));
        assert_eq!(captured.get("capture_complete"), Some(&JsonValue::Bool(false)));
        assert_eq!(captured.get("capture_basis").unwrap().get("kind"), Some(&text("source_selected_tariff")));
        let year = &array(&fuel.envelope.data()["annual_population"])[0];
        assert_eq!(year.get("members"), Some(&number(1)));
        assert_eq!(year.get("classified").unwrap().get("numerator"), Some(&number(1)));
        assert_eq!(year.get("captured").unwrap().get("numerator"), Some(&number(1)));
    }
}

#[test]
fn unrelated_typed_source_does_not_acquire_a_clause_text_requirement() {
    let mut fixture = clause_panel(false, LegalStatus::Final { judicial_review_pending: false }, true);
    fixture.panel.rig = fixture.panel.rig.reopen();
    let unrelated = b"Synthetic unrelated source, retained but not selected by any legal or fuel calculation.";
    grant(&mut fixture.panel.rig, &[hash(unrelated)]);
    let receipt = fixture.panel.rig.capture(unrelated, 160);
    let materials = fixture.panel.rig.material(&[&receipt], 170);
    assert_eq!(materials[0].metadata().source_sha256, sha(unrelated));
    let served = call(&mut fixture.panel.rig, "doctor.run", Args::new(), None);
    ok(&served);
    fixture.panel.anchor = served.envelope.anchor().unwrap().to_owned();
    let mut changed = false;
    for right in &mut fixture.panel.rig.fixture.current_rights {
        if right.source.source.to_hex() == sha(unrelated).to_hex() {
            changed |= right.forms.remove(&DisclosureForm::FreeText);
            assert!(right.forms.contains(&DisclosureForm::TypedValue));
        }
    }
    assert!(changed);
    let epoch = fixture.panel.rig.fixture.disclosure.epoch() + 1;
    fixture.panel.rig.fixture.refresh_disclosure(epoch);
    fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
    let args = selection(&fixture.panel);
    let reply = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    assert_eq!(capture(&reply).get("owner"), Some(&rational("8")));
}

#[test]
fn capture_requires_operator_read_before_revealing_anchor_or_source_state() {
    let mut panel = setup_panel(Case::Retention).deploy(true);
    panel.rig.credential = panel.rig.node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead].into_iter().collect(), CallerSurface::Service, "fplined", 501);
    let mut args = selection(&panel);
    for anchor in [panel.anchor.clone(), "anc_not-retained".into()] {
        args.insert("as_of".into(), text(anchor));
        let reply = call(&mut panel.rig, "tariff.capture.show", args.clone(), None);
        refused(&reply, 306);
        assert!(!reply.envelope.data().contains_key("rows"));
    }
}
