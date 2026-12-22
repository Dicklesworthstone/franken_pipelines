use super::*;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{FilingReadConfig, FilingReader, ServiceReply, ServiceRequest,
    filing_config::FilingDeploymentConfig};
#[path = "../filing_config_common/mod.rs"] mod owner_config;

type Args = BTreeMap<String, JsonValue>;

fn configure(setup: &mut Setup, declaration: bool) {
    let config = FilingReadConfig::new(registry(), setup.rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: setup.scope.clone(), purpose: id("analysis"), usage: setup.rig.fixture.usage.clone() },
    )])).unwrap().with_ceiling_inputs(if declaration { vec![setup.input.clone()] } else { vec![] }).unwrap();
    setup.rig.node.configure_filing_reads(config).unwrap();
}
include!("packet_fixture.rs");

// BD-980 AC3. Exercise the published schema against actual service envelopes
// from both outcomes of the retained movement fixture.
fn check_question_contract(reply: &ServiceReply) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3")
        .args(["-B", "tests/e2e/bd_980.py", "--rates"])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .stdin(Stdio::piped())
        .spawn().unwrap();
    let payload = json::encode_object(reply.envelope.data()).unwrap();
    child.stdin.take().unwrap().write_all(&payload).unwrap();
    assert!(child.wait().unwrap().success(), "Q-RATES-02 output contract");
}

// An M0-only deployment cannot return the M1 books payload. This dispatch
// error has a different title and exit than the registry's domain refusal
// 201, so it is tested as a wire contract separately from the BD-042 log.
#[cfg(not(feature = "m1"))]
#[test]
fn unavailable_books_have_no_success_payload() {
    let mut s = setup(Case::default());
    let reply = call(&mut s, "books.book.list", Args::new(), None);
    assert_eq!(reply.exit, ExitCode::Usage);
    assert_eq!(reply.envelope.verb(), "service.dispatch");
    let reason = reply.envelope.refusal().unwrap();
    assert_eq!(reason.code(), 201);
    assert_eq!(reason.title(), "UnknownVerb");
    assert_eq!(reply.envelope.data(), &Args::from([
        ("untrusted".into(), JsonValue::Array(vec![])),
    ]));
}

fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
}
fn hidden(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for key in ["legal_inputs", "notice", "clauses", "rate_tokens", "basis_rows", "ceiling", "prior_ceiling",
        "calculation_digest", "outcome_json", "cas_blake3", "screen_cas_blake3", "found_live"] {
        assert!(!reply.envelope.data().contains_key(key), "hidden ceiling source archive exposed {key}");
    }
    if let Some(untrusted) = reply.envelope.data().get("untrusted") { assert_eq!(untrusted, &JsonValue::Array(vec![])); }
}
fn assert_quarantine(setup: &Setup, reply: &ServiceReply) {
    let resolved = setup.selected();
    let lane = if resolved.restrictions.label.is_public() { "public".to_owned() }
        else { format!("label.{}", resolved.restrictions.label.digest()) };
    let mut expected = resolved.clauses.iter().map(|clause| (
        clause.fact.to_string(), clause.text.clone(), clause.text_sha256.to_hex(),
    )).collect::<Vec<_>>();
    expected.extend(resolved.notice.as_ref().unwrap().terms.iter().map(|term| (
        format!("{}:{}..{}", term.span.source.to_hex(), term.span.start, term.span.end),
        term.text.clone(), term.text_sha256.to_hex(),
    )));
    let JsonValue::Array(untrusted) = &reply.envelope.data()["untrusted"] else { panic!("standard source-text quarantine required") };
    assert_eq!(untrusted.len(), expected.len());
    for (source_ref, text, digest) in expected {
        let source = untrusted.iter().find(|source| source.get("source_ref") == Some(&JsonValue::string(&source_ref))).unwrap();
        let JsonValue::Object(fields) = source else { panic!("quarantined source text object required") };
        assert_eq!(fields.len(), 4); assert_eq!(fields["text"], JsonValue::string(&text));
        assert_eq!(fields["sha256"], JsonValue::string(digest)); assert_eq!(fields["lane"], JsonValue::string(&lane));
    }
    let JsonValue::Array(clauses) = &reply.envelope.data()["clauses"] else { panic!("typed clause provenance required") };
    let JsonValue::Array(terms) = reply.envelope.data()["notice"].get("terms").unwrap() else { panic!("typed notice provenance required") };
    for source in clauses.iter().chain(terms) {
        assert!(source.get("text").is_none()); assert!(source.get("untrusted_source_text").is_none());
    }
}
fn assert_diff_visibility(setup: &mut Setup, from: &str, screen: &str, visible: bool) {
    let reply = call(setup, "anchor.diff", BTreeMap::from([
        ("from".into(), JsonValue::string(from)), ("kind".into(), JsonValue::string("screen.ratebase")),
        ("subject".into(), JsonValue::string(screen)), ("limit".into(), JsonValue::unsigned(1)),
    ]), None);
    ok(&reply);
    let JsonValue::Array(entries) = &reply.envelope.data()["entries"] else { panic!("bounded source screen diff required") };
    assert_eq!(entries.len(), usize::from(visible));
    assert_eq!(reply.envelope.data()["complete"], JsonValue::Bool(true));
    assert_eq!(reply.envelope.data()["next_cursor"], JsonValue::Null);
    assert_eq!(reply.envelope.data()["seen_delta_count"], JsonValue::unsigned(usize::from(visible) as u64));
    if visible { assert_eq!(entries[0].get("subject"), Some(&JsonValue::string(screen))); }
    else { assert!(reply.envelope.data()["counts"].get("screen.ratebase").is_none()); }
}
pub(super) fn deployment(setup: &Setup, inputs: Vec<CeilingInput>) -> JsonValue {
    let fixture = &setup.rig.fixture;
    let mut value = owner_config::bundle(&world(), fixture.disclosure.epoch(), &Label::public(),
        &fixture.entitlements, &fixture.current_rights, &setup.scope, &fixture.usage);
    let bases = format!("{}\n[[bases]]\nid = \"BASE-CEILING-BBL-GSV60\"\nkind = \"liquid\"\nliquid_basis = \"gsv_60f\"\nsource = {{ reference = \"BASE-SYNTHETIC-CEILING\", locator = \"fixture:ceiling-barrel\", digest = {{ algorithm = \"blake3\", hex = \"{}\" }}, origin = \"synthetic\" }}\n",
        include_str!("../../../../fixtures/golden/registry/bases/input.toml"), hash(b"fixture:ceiling-barrel"));
    *owner_config::path(&mut value, &["registry", "bases_toml"]) = JsonValue::string(bases);
    let JsonValue::Array(bindings) = owner_config::path(&mut value, &["registry", "bindings"]) else { unreachable!() };
    bindings.push(owner_config::object([("basis", JsonValue::string("BASE-CEILING-BBL-GSV60")), ("unit", JsonValue::string("bbl"))]));
    let fields = owner_config::map(&mut value);
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/8"));
    for key in ["return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs"] {
        fields.insert(key.into(), JsonValue::Array(vec![]));
    }
    fields.insert("ceiling_inputs".into(), JsonValue::Array(inputs.iter().map(|input|
        json::parse(&encode_ceiling_input(input).unwrap()).unwrap()).collect())); value
}

#[test]
fn dated_movement_review_uses_the_ceiling_evidence_and_never_replaces_the_basis() {
    let mut setup = setup(Case::default()); configure(&mut setup, true);
    let mut request = args(&setup);
    let base = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&base);
    request.insert("recipe".into(), JsonValue::string("basis_review"));
    let reply = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&reply);
    assert_quarantine(&setup, &reply);
    let data = reply.envelope.data();
    assert_eq!(data["source_recipe"], JsonValue::string("ceiling"));
    assert_eq!(data["classifier_qualified"], JsonValue::Bool(false));
    for key in ["basis", "basis_rows", "ceiling", "source_calculation_digest", "input_anchor_digest"] {
        assert_eq!(data[key], base.envelope.data()[key]);
    }
    let JsonValue::Array(bases) = &data["basis_rows"] else { panic!() };
    let JsonValue::Array(rows) = &data["basis_reviews"] else { panic!() };
    assert!(!rows.is_empty());
    assert_eq!(rows.len(), bases.len());
    for (row, basis) in rows.iter().zip(bases) {
        assert_eq!(row.get("id"), basis.get("id"));
        assert_eq!(row.get("owner_fingerprint"), basis.get("handoff").unwrap().get("fingerprint"));
    }
    request.insert("movement".into(), JsonValue::string("another-movement"));
    let unavailable = call(&mut setup, "ratebase.screen", request, None);
    hidden(&unavailable);
    assert!(!unavailable.envelope.data().contains_key("basis_reviews"));
}

#[test]
fn installed_movement_sources_drive_both_routes_and_keep_text_and_authority_claims_bounded() {
    let mut setup = setup(Case::default()); configure(&mut setup, true);
    let request = args(&setup);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed); assert_quarantine(&setup, &computed);
    let tariff_request = tariff_args(&setup);
    let tariff = call(&mut setup, "tariff.ceiling", tariff_request.clone(), None); ok(&tariff);
    let data = computed.envelope.data(); assert_eq!(tariff.envelope.data(), data);
    assert_eq!(data["source_evidence_schema"], JsonValue::string("fpline.ceiling-source/1"));
    assert_eq!(data["cell_fil_seq"], JsonValue::unsigned(1)); assert_eq!(data["cell_reg_seq"], JsonValue::unsigned(6));
    assert_eq!(data["prior_ceiling"].get("units"), Some(&JsonValue::string("13906")));
    assert_eq!(data["prior_filed_rate"].get("units"), Some(&JsonValue::string("3200")));
    assert_eq!(data["ceiling"].get("single").unwrap().get("units"), Some(&JsonValue::string("14184")));
    assert_eq!(data["notice"].get("published_millionths"), Some(&JsonValue::string("1019976")));
    assert_eq!(data["notice"].get("computed_millionths"), Some(&JsonValue::string("1019976")));
    assert_eq!(data["status"], JsonValue::string("screen-only")); assert_eq!(data["visibility"], JsonValue::string("internal"));
    for flag in ["assured", "slot_promoted", "known_answer_qualified", "classifier_qualified"] {
        assert_eq!(data[flag], JsonValue::Bool(false));
    }
    for flag in ["docket_outcome", "charge_authority", "pct_status"] { assert_eq!(data[flag], JsonValue::string("not_assessed")); }
    for (verb, base) in [("ratebase.screen", request.clone()), ("tariff.ceiling", tariff_request)] {
        for name in ["prior_units", "prior_rate", "proposed_rate", "multiplier_millionths", "basis",
            "legal_status", "source_ref", "source_verified", "qualified", "assured", "untrusted"] {
            let mut forged = base.clone(); forged.insert(name.into(), JsonValue::string("1"));
            refused(&call(&mut setup, verb, forged, None), 201);
        }
        for field in ["movement", "index_year"] {
            let mut missing = base.clone(); missing.remove(field);
            if field == "index_year" { missing.remove("year"); }
            refused(&call(&mut setup, verb, missing, None), 201);
        }
        let mut invalid_bool = base; invalid_bool.insert("require_rules".into(), JsonValue::string("false"));
        refused(&call(&mut setup, verb, invalid_bool, None), 201);
    }
    let mut wrong_year = request.clone(); wrong_year.insert("year".into(), JsonValue::unsigned(2024));
    refused(&call(&mut setup, "ratebase.screen", wrong_year, None), 201);
    let mut wrong_cid = request.clone(); wrong_cid.insert("company_id".into(), JsonValue::string("C001061"));
    refused(&call(&mut setup, "ratebase.screen", wrong_cid, None), 272);
    let mut year_alias = request.clone(); year_alias.remove("index_year");
    ok(&call(&mut setup, "ratebase.screen", year_alias, None));
    let mut index_only = request; index_only.remove("year");
    ok(&call(&mut setup, "ratebase.screen", index_only, None));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn equal_pct_values_do_not_make_movement_archives_interchangeable() {
    let (mut s, question, screens) = movement_pair();
    let heads = s.rig.node.ledger().all_heads();
    let roots = s.rig.node.cas().published_roots().clone();
    for (screen, title, code, guard) in [
        (None, "ScreenRequired", 201, "G-UU"),
        (Some("rsc_0000000000000000"), "UnknownScreenRef", 201, "G-FILE"),
        (Some(screens[1].as_str()), "ScreenScopeMismatch", 201, "G-FILE"),
        (Some(screens[0].as_str()), "RateBasisJoinMissing", 272, "G-BASIS"),
    ] {
        let mut request = question.clone();
        if let Some(screen) = screen { request.insert("screen_ref".into(), JsonValue::string(screen)); }
        let answer = call(&mut s, "question.run", request, None);
        ok(&answer);
        check_question_contract(&answer);
        let data = answer.envelope.data();
        assert_eq!(data["authority_unchanged"], JsonValue::Bool(true));
        assert_eq!(data["steps_executed"], JsonValue::unsigned(2));
        let stop = &data["next_action"];
        assert_eq!(stop.get("verb").and_then(JsonValue::as_str), Some("packet.prepare"));
        assert_eq!(stop.get("code"), Some(&JsonValue::string(format!("FPLINE-REF-{code}"))));
        assert_eq!(stop.get("title").and_then(JsonValue::as_str), Some(title));
        assert_eq!(stop.get("guard").and_then(JsonValue::as_str), Some(guard));
        assert_eq!(stop.get("callable"), Some(&JsonValue::Bool(false)));
        assert!(stop.get("args").is_none() && stop.get("idempotency_key").is_none());
        assert!(answer.envelope.next_actions().is_empty());
        if code == 272 {
            assert!(stop.get("why").and_then(JsonValue::as_str).unwrap().contains("undecidable"));
        }
    }
    for screen in &screens {
        let key = format!("fpline1:{}:pkt:C001060:{screen}:FY2025:g0", world());
        let packet = BTreeMap::from([("company_id".into(), JsonValue::string("C001060")),
            ("screen_ref".into(), JsonValue::string(screen))]);
        let check = call(&mut s, "packet.check", packet.clone(), Some(&key));
        ok(&check);
        assert_eq!(check.envelope.data()["ready"], JsonValue::Bool(false));
        assert!(check.envelope.next_actions().is_empty());
        refused(&call(&mut s, "packet.prepare", packet, Some(&key)), 272);
    }
    assert!(!s.rig.node.ledger().batches_for(ContextId::CellScr).iter()
        .flat_map(|batch| &batch.deltas).any(|delta| delta.kind == "packet.ratebase"));
    assert_eq!(s.rig.node.ledger().all_heads(), heads);
    assert_eq!(s.rig.node.cas().published_roots(), &roots);
}

fn closed_unbilled(component: &Args) -> Args {
    let mut batch = component.clone();
    let controls = Args::from([
        ("from_unix_seconds".into(), JsonValue::Number(current_span().start().unix_seconds().to_string())),
        ("until_unix_seconds".into(), JsonValue::Number(current_span().end().unix_seconds().to_string())),
        ("ticket_register_sha256".into(), JsonValue::string("b".repeat(64))),
        ("invoice_register_sha256".into(), JsonValue::string("d".repeat(64))),
        ("ticket_count".into(), JsonValue::unsigned(1)),
        ("ticket_quantity_bbl".into(), JsonValue::string("1000000")),
        ("line_count".into(), JsonValue::unsigned(0)),
        ("billed_quantity_bbl".into(), JsonValue::string("0")),
        ("base_transport_cents".into(), JsonValue::string("0")),
    ]);
    let mut ticket = Args::from([
        ("ticket_id".into(), JsonValue::string("T")),
        ("document_sha256".into(), JsonValue::string("c".repeat(64))),
        ("quantity_bbl".into(), JsonValue::string("1000000")),
    ]);
    for k in ["company_id", "movement_id", "basis_id"] { ticket.insert(k.into(), batch[k].clone()); }
    for k in ["from_unix_seconds", "until_unix_seconds"] { ticket.insert(k.into(), controls[k].clone()); }
    batch.insert("schema".into(), JsonValue::string("fpline.freight-invoices/4"));
    batch.insert("registers".into(), JsonValue::Object(controls));
    batch.insert("lines".into(), JsonValue::Array(vec![]));
    batch.insert("tickets".into(), JsonValue::Array(vec![JsonValue::Object(ticket)]));
    batch
}

fn payable_snapshot(component: &Args) -> Option<Args> {
    let mut batch = closed_unbilled(component);
    let JsonValue::Array(rows) = component.get("lines")? else { return None };
    let [JsonValue::Object(line)] = rows.as_slice() else { return None };
    let mut line = line.clone();
    line.insert("ticket_id".into(), JsonValue::string("T"));
    let charge = line["base_transport_cents"].as_str()?.parse::<u64>().ok()?;
    let JsonValue::Object(row) = batch.get_mut("registers")? else { return None };
    row.insert("line_count".into(), JsonValue::unsigned(1));
    row.insert("billed_quantity_bbl".into(), line["quantity_bbl"].clone());
    row.insert("base_transport_cents".into(), line["base_transport_cents"].clone());
    row.insert("invoice_register_sha256".into(), JsonValue::string("f".repeat(64)));
    let mut snapshot = Args::from([
        ("paid_cents".into(), JsonValue::string("135000000")),
        ("refunded_cents".into(), JsonValue::string("1000000")),
        ("credited_cents".into(), JsonValue::string("2000000")),
        ("open_cents".into(), JsonValue::string(charge.checked_sub(137_000_000)?.to_string())),
    ]);
    let mut allocation = snapshot.clone();
    for k in ["invoice_id", "line_id", "document_sha256"] {
        allocation.insert(k.into(), line[k].clone());
    }
    allocation.insert("allocation_id".into(), JsonValue::string("AP1"));
    snapshot.insert("as_of_unix_seconds".into(), line["until_unix_seconds"].clone());
    snapshot.insert("statement_sha256".into(), JsonValue::string("e".repeat(64)));
    snapshot.insert("allocation_count".into(), JsonValue::unsigned(1));
    snapshot.insert("allocations".into(), JsonValue::Array(vec![JsonValue::Object(allocation)]));
    batch.insert("lines".into(), JsonValue::Array(vec![JsonValue::Object(line)]));
    batch.insert("schema".into(), JsonValue::string("fpline.freight-invoices/5"));
    batch.insert("settlement".into(), JsonValue::Object(snapshot));
    Some(batch)
}

#[test]
fn freight_screen_rechecks_the_source_cut_and_current_notice_rights_on_every_request() {
    let mut s = setup(Case::default());
    configure(&mut s, true);
    let mut req = tariff_args(&s);
    for name in ["company_id", "vintage"] { req.remove(name); }
    let heads = s.rig.node.ledger().all_heads();
    let roots = s.rig.node.cas().published_roots().clone();
    let base = call(&mut s, "tariff.ceiling", req.clone(), None);
    ok(&base);
    let source = base.envelope.data();
    let row = JsonValue::Object(Args::from([
        ("invoice_id".into(), JsonValue::string("invoice1")),
        ("line_id".into(), JsonValue::string("1")),
        ("document_sha256".into(), JsonValue::string("a".repeat(64))),
        ("from_unix_seconds".into(), JsonValue::Number(current_span().start().unix_seconds().to_string())),
        ("until_unix_seconds".into(), JsonValue::Number(current_span().end().unix_seconds().to_string())),
        ("quantity_bbl".into(), JsonValue::string("1000000")),
        ("base_transport_cents".into(), JsonValue::string("150000000")),
    ]));
    let mut batch = Args::from([
        ("schema".into(), JsonValue::string("fpline.freight-invoices/1")),
        ("currency".into(), JsonValue::string("USD")),
        ("basis_id".into(), JsonValue::string(barrel().id().as_str())),
        ("lines".into(), JsonValue::Array(vec![row.clone()])),
    ]);
    for key in ["company_id", "index_year", "movement_id", "calculation_digest"] {
        batch.insert(key.into(), source[key].clone());
    }
    let submit = |s: &mut Setup, batch: Args| {
        let mut request = req.clone();
        request.insert("invoice_batch".into(), JsonValue::Object(batch));
        call(s, "tariff.ceiling", request, None)
    };
    let result = submit(&mut s, batch.clone());
    ok(&result);
    let mut data = result.envelope.data().clone();
    let audit = data.remove("invoice_screen").unwrap();
    assert_eq!(&data, source);
    assert_eq!(audit.get("totals").unwrap().get("above_cents"), Some(&JsonValue::string("8160000")));
    let mut ticket_batch = batch.clone();
    let JsonValue::Object(mut billed) = row.clone() else { panic!("expected invoice line") };
    billed.insert("ticket_id".into(), JsonValue::string("T"));
    let mut ticket = Args::from([
        ("document_sha256".into(), JsonValue::string("c".repeat(64))),
        ("quantity_bbl".into(), JsonValue::string("500000")),
    ]);
    for k in ["company_id", "movement_id", "basis_id"] { ticket.insert(k.into(), batch[k].clone()); }
    for k in ["ticket_id", "from_unix_seconds", "until_unix_seconds"] { ticket.insert(k.into(), billed[k].clone()); }
    ticket_batch.insert("schema".into(), JsonValue::string("fpline.freight-invoices/2"));
    ticket_batch.insert("tickets".into(), JsonValue::Array(vec![JsonValue::Object(ticket)]));
    ticket_batch.insert("lines".into(), JsonValue::Array(vec![JsonValue::Object(billed)]));
    let with_tickets = submit(&mut s, ticket_batch.clone());
    ok(&with_tickets);
    let mut data = with_tickets.envelope.data().clone();
    let screen = data.remove("invoice_screen").unwrap();
    assert_eq!(&data, source);
    assert_eq!(screen.get("ticket_screen").unwrap().get("review_cents"), Some(&JsonValue::string("79080000")));
    let selected = s.selected();
    let rate = &selected.legal[&CeilingPriceRole::ProposedRate].selection;
    let mut component = ticket_batch.clone();
    component.insert("schema".into(), JsonValue::string("fpline.freight-invoices/3"));
    component.insert("rate_reference".into(), JsonValue::Object(Args::from([
        ("selection_digest".into(), JsonValue::string(rate.fingerprint().to_hex())),
        ("schedule".into(), JsonValue::string("schedule")),
        ("component".into(), JsonValue::string("proposed-rate")),
    ])));
    let equal = submit(&mut s, component.clone());
    ok(&equal);
    let mut data = equal.envelope.data().clone();
    let audit = data.remove("invoice_screen").unwrap();
    assert_eq!(&data, source);
    let at_rate = audit.get("rate_screen").unwrap();
    assert_eq!(at_rate.get("additional_review_cents"), Some(&JsonValue::string("0")));
    assert_eq!(at_rate.get("review_cents"), Some(&JsonValue::string("79080000")));
    let closed = closed_unbilled(&component);
    let unbilled = submit(&mut s, closed.clone());
    ok(&unbilled);
    let mut data = unbilled.envelope.data().clone();
    let audit = data.remove("invoice_screen").unwrap();
    assert_eq!(&data, source);
    assert_eq!(audit.get("revenue_screen").unwrap().get("gap_cents"), Some(&JsonValue::string("141840000")));
    let mut wrong = closed.clone();
    wrong.insert("calculation_digest".into(), JsonValue::string("0".repeat(64)));
    let stale_register = submit(&mut s, wrong);
    refused(&stale_register, 201);
    assert!(!stale_register.envelope.data().contains_key("invoice_screen"));
    let payable = payable_snapshot(&component).unwrap();
    let checked = submit(&mut s, payable.clone());
    ok(&checked);
    let mut data = checked.envelope.data().clone();
    let audit = data.remove("invoice_screen").unwrap();
    assert_eq!(&data, source);
    let totals = audit.get("settlement_screen").unwrap().get("totals").unwrap();
    assert_eq!(totals.get("gross_review_cents"), Some(&JsonValue::string("8160000")));
    assert_eq!(totals.get("relieved_review_cents"), Some(&JsonValue::string("3000000")));
    assert_eq!(totals.get("paid_review_cents"), Some(&JsonValue::string("0")));
    assert_eq!(totals.get("open_review_cents"), Some(&JsonValue::string("5160000")));
    let mut stale_payable = payable.clone();
    stale_payable.insert("calculation_digest".into(), JsonValue::string("0".repeat(64)));
    let stale = submit(&mut s, stale_payable);
    refused(&stale, 201);
    assert!(!stale.envelope.data().contains_key("invoice_screen"));
    let mut forged_ticket = ticket_batch.clone();
    forged_ticket.insert("calculation_digest".into(), JsonValue::string("0".repeat(64)));
    let stale = submit(&mut s, forged_ticket);
    refused(&stale, 201);
    assert_eq!(stale.exit, ExitCode::DomainLaw);
    assert_eq!(stale.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(!stale.envelope.data().contains_key("invoice_screen"));
    for (name, bad) in [
        ("basis_id", JsonValue::string("other")),
        ("company_id", JsonValue::string("C000001")),
        ("index_year", JsonValue::unsigned(2024)),
        ("movement_id", JsonValue::string("wrong-movement")),
        ("currency", JsonValue::string("CAD")),
        ("calculation_digest", JsonValue::string("b".repeat(64))),
        ("price", JsonValue::string("1")),
        ("lines", JsonValue::Array(vec![row.clone(), row.clone()])),
        ("lines", JsonValue::Array(vec![row; 257])),
    ] {
        let mut forged = batch.clone();
        forged.insert(name.into(), bad);
        let refusal = submit(&mut s, forged);
        refused(&refusal, 201);
        assert_eq!(refusal.exit, ExitCode::DomainLaw);
        assert_eq!(refusal.envelope.refusal().unwrap().title(), "NoClaimInDomain");
        assert!(!refusal.envelope.data().contains_key("invoice_screen"));
    }
    for grant in &mut s.rig.fixture.current_rights {
        if grant.source.source.as_bytes() == s.notice_source.as_bytes() {
            grant.forms.remove(&DisclosureForm::FreeText);
        }
    }
    s.rig.fixture.refresh_disclosure(s.rig.fixture.disclosure.epoch() + 1);
    configure(&mut s, true);
    let restricted = submit(&mut s, batch);
    hidden(&restricted);
    assert!(!restricted.envelope.data().contains_key("invoice_screen"));
    let restricted_tickets = submit(&mut s, ticket_batch);
    hidden(&restricted_tickets);
    assert!(!restricted_tickets.envelope.data().contains_key("invoice_screen"));
    let restricted_rate = submit(&mut s, component);
    hidden(&restricted_rate);
    assert!(!restricted_rate.envelope.data().contains_key("invoice_screen"));
    let restricted_register = submit(&mut s, closed);
    hidden(&restricted_register);
    assert!(!restricted_register.envelope.data().contains_key("invoice_screen"));
    let restricted_payable = submit(&mut s, payable);
    hidden(&restricted_payable);
    assert!(!restricted_payable.envelope.data().contains_key("invoice_screen"));
    assert_eq!(s.rig.node.ledger().all_heads(), heads);
    assert_eq!(s.rig.node.cas().published_roots(), &roots);
}

#[test]
fn freight_requires_current_final_evidence_even_when_the_mathematical_ceiling_passes() {
    for (proposed, filed_only) in [(Some(12_500), true), (None, false), (Some(12_500), false)] {
        let case = Case { proposed, ..Case::default() };
        let mut s = fixture::with_proposal(case, None, filed_only).0.reopen();
        configure(&mut s, true);
        let mut req = tariff_args(&s);
        for name in ["company_id", "vintage"] { req.remove(name); }
        let source = call(&mut s, "tariff.ceiling", req.clone(), None);
        ok(&source);
        let selected = s.selected();
        let role = if proposed.is_some() { CeilingPriceRole::ProposedRate } else { CeilingPriceRole::PriorRate };
        let rate = &selected.legal[&role].selection;
        if filed_only {
            assert_eq!(rate.segments()[0].view().status(), LegalStatus::Filed);
        }
        let mut batch = Args::from([
            ("schema".into(), JsonValue::string("fpline.freight-invoices/3")),
            ("currency".into(), JsonValue::string("USD")),
            ("basis_id".into(), JsonValue::string(barrel().id().as_str())),
            ("rate_reference".into(), JsonValue::Object(Args::from([
                ("selection_digest".into(), JsonValue::string(rate.fingerprint().to_hex())),
                ("schedule".into(), JsonValue::string("schedule")),
                ("component".into(), JsonValue::string(if proposed.is_some() { "proposed-rate" } else { "prior-rate" })),
            ]))),
            ("lines".into(), JsonValue::Array(vec![JsonValue::Object(Args::from([
                ("invoice_id".into(), JsonValue::string("one")),
                ("line_id".into(), JsonValue::string("single")),
                ("document_sha256".into(), JsonValue::string("d".repeat(64))),
                ("from_unix_seconds".into(), JsonValue::Number(current_span().start().unix_seconds().to_string())),
                ("until_unix_seconds".into(), JsonValue::Number(current_span().end().unix_seconds().to_string())),
                ("quantity_bbl".into(), JsonValue::string("1000000")),
                ("base_transport_cents".into(), JsonValue::string("140000000")),
            ]))])),
        ]);
        for key in ["company_id", "index_year", "movement_id", "calculation_digest"] {
            batch.insert(key.into(), source.envelope.data()[key].clone());
        }
        let mut register = req.clone();
        register.insert("invoice_batch".into(), JsonValue::Object(closed_unbilled(&batch)));
        let missing = call(&mut s, "tariff.ceiling", register, None);
        let mut ap = req.clone();
        ap.insert("invoice_batch".into(), JsonValue::Object(payable_snapshot(&batch).unwrap()));
        let payable = call(&mut s, "tariff.ceiling", ap, None);
        req.insert("invoice_batch".into(), JsonValue::Object(batch));
        let result = call(&mut s, "tariff.ceiling", req, None);
        if filed_only || proposed.is_none() {
            refused(&payable, 201);
            assert!(!payable.envelope.data().contains_key("invoice_screen"));
            refused(&missing, 201);
            assert!(!missing.envelope.data().contains_key("invoice_screen"));
            refused(&result, 201);
            assert!(!result.envelope.data().contains_key("invoice_screen"));
        } else {
            ok(&result);
            let screen = &result.envelope.data()["invoice_screen"];
            assert_eq!(screen.get("above_count"), Some(&JsonValue::unsigned(0)));
            assert_eq!(screen.get("rate_screen").unwrap().get("additional_review_cents"), Some(&JsonValue::string("15000000")));
            ok(&missing);
            let revenue = missing.envelope.data()["invoice_screen"].get("revenue_screen").unwrap();
            assert_eq!(revenue.get("gap_cents"), Some(&JsonValue::string("125000000")));
            ok(&payable);
            let totals = payable.envelope.data()["invoice_screen"].get("settlement_screen").unwrap().get("totals").unwrap();
            assert_eq!(totals.get("paid_review_cents"), Some(&JsonValue::string("9000000")));
            assert_eq!(totals.get("open_review_cents"), Some(&JsonValue::string("3000000")));
        }
    }
}

#[test]
fn strict_tariff_defaults_and_optional_screen_rules_preserve_breach_and_missed_decrease_evidence() {
    for (case, code, state) in [
        (Case { prior_ceiling: 10_000, prior_rate: 10_000, proposed: Some(12_000),
            recent: "110.000000", published: "1.100000" }, 706, "above_ceiling"),
        (Case { prior_ceiling: 10_000, prior_rate: 10_000, proposed: None,
            recent: "90.000000", published: "0.900000" }, 707, "above_ceiling"),
    ] {
        let mut setup = setup(case); configure(&mut setup, true);
        let request = args(&setup); let tariff_request = tariff_args(&setup);
        let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
        let screen = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&screen);
        assert_eq!(screen.envelope.data()["comparison"], JsonValue::string(state));
        let tariff = call(&mut setup, "tariff.ceiling", tariff_request.clone(), None); refused(&tariff, code);
        let mut with_batch = tariff_request.clone();
        for key in ["company_id", "vintage"] { with_batch.remove(key); }
        with_batch.insert("invoice_batch".into(), JsonValue::Object(Args::new()));
        let strict = call(&mut setup, "tariff.ceiling", with_batch, None);
        refused(&strict, code);
        assert!(!strict.envelope.data().contains_key("invoice_screen"));
        let mut question = tariff_request.clone();
        question.remove("vintage");
        question.insert("question_id".into(), JsonValue::string("Q-RATES-02"));
        let answer = call(&mut setup, "question.run", question.clone(), None); ok(&answer);
        check_question_contract(&answer);
        assert_eq!(answer.envelope.anchor(), Some(setup.anchor.as_str()));
        let data = answer.envelope.data();
        assert_eq!(data["answered_by_expected_refusal"], JsonValue::Bool(true));
        assert_eq!(data["authority_unchanged"], JsonValue::Bool(true));
        assert_eq!(data["next_action"], JsonValue::Null);
        let JsonValue::Array(steps) = &data["steps"] else { panic!("missing tariff trace") };
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].get("verb"), Some(&JsonValue::string("tariff.ceiling")));
        assert_eq!(steps[0].get("envelope").unwrap().get("anchor"), Some(&JsonValue::string(&setup.anchor)));
        assert_eq!(steps[0].get("envelope").unwrap().get("refusal"), tariff.envelope.to_value().unwrap().get("refusal"));
        let evidence = steps[0].get("envelope").unwrap().get("data").unwrap();
        for field in ["ceiling", "rule_check", "rate_tokens", "calculation_digest", "untrusted"] {
            assert_eq!(evidence.get(field), Some(&tariff.envelope.data()[field]));
        }
        let repeat = call(&mut setup, "question.run", question.clone(), None);
        assert_eq!(answer.envelope.encode_line().unwrap(), repeat.envelope.encode_line().unwrap());
        question.insert("prior_units".into(), JsonValue::unsigned(1));
        refused(&call(&mut setup, "question.run", question, None), 201);
        let mut strict = request; strict.insert("require_rules".into(), JsonValue::Bool(true));
        let screen_refusal = call(&mut setup, "ratebase.screen", strict, None); refused(&screen_refusal, code);
        let mut diagnostic = tariff_request; diagnostic.insert("require_rules".into(), JsonValue::Bool(false));
        let tariff_screen = call(&mut setup, "tariff.ceiling", diagnostic, None); ok(&tariff_screen);
        for reply in [&tariff, &screen_refusal, &tariff_screen] {
            for field in ["ceiling", "comparison", "change", "decrease", "rule_check", "notice", "legal_inputs",
                "rate_tokens", "basis_rows", "calculation_digest", "untrusted"] {
                assert_eq!(reply.envelope.data()[field], screen.envelope.data()[field], "rule disposition lost {field}");
            }
        }
        assert_eq!(screen.envelope.data()["rule_check"].get("refusal_code"), Some(&JsonValue::unsigned(u64::from(code))));
        assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    }
}

#[test]
fn owner_schema_eight_restores_sources_and_persists_the_complete_declaration_authority_fence() {
    let mut setup = setup(Case::default());
    let original = deployment(&setup, vec![setup.input.clone()]);
    let parse = |value: &JsonValue| FilingDeploymentConfig::parse(&json::encode(value).unwrap()).unwrap();
    let parsed = parse(&original); assert_eq!(parsed.world(), &world());
    assert_eq!(parsed.policy_digest(), setup.rig.fixture.disclosure.digest());
    setup.rig.node.configure_filing_reads(parsed.into_read_config()).unwrap();
    let request = args(&setup); let computed = call(&mut setup, "ratebase.screen", request, None); ok(&computed);
    assert_eq!(computed.envelope.data()["ceiling"].get("single").unwrap().get("units"), Some(&JsonValue::string("14184")));
    let duplicate = deployment(&setup, vec![setup.input.clone(), setup.input.clone()]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let mut downgraded = original.clone();
    owner_config::map(&mut downgraded).insert("schema".into(), JsonValue::string("fpline.filing-deployment/7"));
    assert!(FilingDeploymentConfig::parse(&json::encode(&downgraded).unwrap()).is_err());
    let mut changed_input = setup.input.clone();
    changed_input.spec.basis.instruments.values_mut().next().unwrap().values_mut().next().unwrap()
        .original_tag = Some("synthetic revised index interpretation".into());
    let mut changed = deployment(&setup, vec![changed_input]);
    assert_eq!(parse(&original).policy_digest(), parse(&changed).policy_digest());
    assert_ne!(parse(&original).authorization_digest(), parse(&changed).authorization_digest());
    let next_epoch = setup.rig.fixture.disclosure.epoch() + 1;
    let Rig { dir, node, clock, .. } = setup.rig; drop(node);
    let open = || ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [73; 32], None,
        Box::new(clock.clone())).unwrap();
    let mut node = open(); node.install_filing_deployment(parse(&original)).unwrap(); drop(node);
    let fence = dir.join("ops/filing-config/current.json"); let original_fence = std::fs::read(&fence).unwrap();
    let mut node = open(); assert!(node.install_filing_deployment(parse(&changed)).is_err()); drop(node);
    assert_eq!(std::fs::read(&fence).unwrap(), original_fence);
    *owner_config::path(&mut changed, &["policy", "epoch"]) = JsonValue::unsigned(next_epoch);
    let mut node = open(); node.install_filing_deployment(parse(&changed)).unwrap(); drop(node);
    let advanced = std::fs::read(&fence).unwrap(); assert_ne!(advanced, original_fence);
    let mut node = open(); assert!(node.install_filing_deployment(parse(&original)).is_err());
    assert_eq!(std::fs::read(&fence).unwrap(), advanced);
}

#[test]
fn original_three_clock_sources_replay_after_restart_but_cannot_promote_or_bypass_current_rights() {
    let mut setup = setup(Case::default()); configure(&mut setup, true);
    let from = setup.anchor.clone(); let request = args(&setup);
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    let key = format!("fpline1:{}:rsc:C001060:ceiling:FY2025:g0", world());
    let body_bytes = json::encode_object(&archive_body(&computed, &key)).unwrap(); let digest = hash(&body_bytes);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    hidden(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    for grant in &mut setup.rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, true);
    let registered = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&registered);
    assert_quarantine(&setup, &registered);
    let screen = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(setup.rig.node.cas().get_verified(root).unwrap().1, body_bytes);
    assert_eq!(registered.envelope.data()["already_prepared"], JsonValue::Bool(false));
    assert_diff_visibility(&mut setup, &from, &screen, true);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let replay = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    let packet_key = format!("fpline1:{}:pkt:C001060:{screen}:FY2025:g0", world());
    let packet = BTreeMap::from([
        ("kind".into(), JsonValue::string("ratebase")), ("company_id".into(), JsonValue::string("C001060")),
        ("screen_ref".into(), JsonValue::string(&screen)), ("as_of".into(), JsonValue::string(&from)),
    ]);
    refused(&call(&mut setup, "packet.prepare", packet, Some(&packet_key)), 272);
    setup = setup.reopen(); configure(&mut setup, false);
    let replay = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&replay);
    assert_quarantine(&setup, &replay);
    for field in ["screen_id", "calculation_digest", "source_calculation_digest", "declaration_digest",
        "cell_fil_seq", "cell_reg_seq", "cell_src_seq", "notice", "legal_inputs", "rate_tokens", "basis_rows"] {
        assert_eq!(replay.envelope.data()[field], registered.envelope.data()[field], "restart changed retained {field}");
    }
    let explanation = BTreeMap::from([("id".into(), JsonValue::string(&screen))]);
    ok(&call(&mut setup, "explain.id", explanation.clone(), None));
    assert_diff_visibility(&mut setup, &from, &screen, true);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    for grant in &mut setup.rig.fixture.current_rights {
        if grant.source.source.as_bytes() == setup.notice_source.as_bytes() { grant.forms.remove(&DisclosureForm::FreeText); }
    }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, false);
    assert_diff_visibility(&mut setup, &from, &screen, false);
    hidden(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)));
    let path = setup.rig.node.cas().root_path(root); std::fs::rename(&path, path.with_extension("withheld")).unwrap();
    assert!(setup.rig.node.cas().get_verified(root).is_err());
    assert_diff_visibility(&mut setup, &from, &screen, false);
    hidden(&call(&mut setup, "ratebase.screen.register", request, Some(&key)));
    hidden(&call(&mut setup, "explain.id", explanation, None));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn older_ready_projection_registration_preserves_the_evaluated_anchor_and_current_write_witness() {
    // Reopening genuinely replays the existing filing projection at a complete
    // three-context source anchor, before the following authority checkpoint.
    let mut setup = setup(Case::default()).reopen();
    setup.anchor = setup.rig.node.projection().cut().anchor_id.clone();
    let served = setup.anchor.clone(); configure(&mut setup, true);
    let request = args(&setup);
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    let first_key = format!("fpline1:{}:rsc:C001060:ceiling:FY2025:g0", world());
    let fallback_key = format!("fpline1:{}:rsc:C001060:ceiling:FY2025:g1", world());
    let expected_bytes = json::encode_object(&archive_body(&computed, &fallback_key)).unwrap();
    for key in [&first_key, &fallback_key] {
        let digest = hash(&json::encode_object(&archive_body(&computed, key)).unwrap());
        for grant in &mut setup.rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, true);
    // An actual empty owner checkpoint advances CELL-FIL without admitting a
    // new amount, source status or qualification. Its projection is still behind.
    let writer = setup.rig.node.ledger().writer_owner(ContextId::CellFil).unwrap().to_owned();
    let time = setup.rig.clock.observe().unwrap();
    setup.rig.node.ledger_mut().append_batch(ContextId::CellFil, "ceiling-projection-lag-checkpoint", writer,
        "synthetic-source-fixture", hash(b"synthetic filing authority checkpoint"),
        fpline_runtime::storage::DurabilityClass::Durable, vec![], vec![], Some(time)).unwrap();
    assert_eq!(setup.rig.node.ledger().head(ContextId::CellFil).seq, 2);
    assert_eq!(setup.rig.node.projection().cut().context_heads["CELL-FIL"], 1);
    // Normal registration publishes the real newer whole-ledger anchor while
    // preserving the existing source projection. No projection state is mocked.
    ok(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&first_key)));
    let latest = call(&mut setup, "anchor.show", BTreeMap::new(), None); ok(&latest);
    let requested = latest.envelope.data()["anchor_id"].as_str().unwrap().to_owned();
    assert_ne!(requested, served);
    let mut future = request; future.insert("as_of".into(), JsonValue::string(&requested));
    refused(&call(&mut setup, "ratebase.screen", future.clone(), None), 540);
    future.insert("allow_older_cut".into(), JsonValue::Bool(true));
    let ready = call(&mut setup, "ratebase.screen", future.clone(), None); ok(&ready);
    assert_eq!(ready.envelope.anchor(), Some(served.as_str()));
    assert_eq!(ready.envelope.data()["calculation_digest"], computed.envelope.data()["calculation_digest"]);
    let recorded = call(&mut setup, "ratebase.screen.register", future, Some(&fallback_key)); ok(&recorded);
    assert_eq!(recorded.envelope.anchor(), Some(served.as_str()));
    assert_eq!(recorded.envelope.data()["input_anchor"], JsonValue::string(&served));
    assert_eq!(recorded.envelope.data()["cut_anchor_id"], JsonValue::string(&served));
    assert_eq!(recorded.envelope.data()["cut_anchor_digest"], computed.envelope.data()["input_anchor_digest"]);
    assert_eq!(recorded.envelope.data()["cell_fil_seq"], JsonValue::unsigned(1));
    assert_eq!(recorded.envelope.data()["cell_scr_seq"], JsonValue::unsigned(2));
    let root = Digest::parse_hex(recorded.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(setup.rig.node.cas().get_verified(root).unwrap().1, expected_bytes);
}
