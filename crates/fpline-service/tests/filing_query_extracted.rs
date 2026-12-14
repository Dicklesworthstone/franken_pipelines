//! Real governed capture, extraction, durable authority and query composition.
//! Source bytes and source-owner publication handoffs are explicitly synthetic.
#![cfg(feature = "m0")]
#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;
mod filing_rpc_common;

use std::{collections::{BTreeMap, BTreeSet}, fs};
use fpline_claim::{DisclosureForm, FilingVintage, Label, Restriction};
use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue};
use fpline_service::{ServiceReply, ServiceRequest, filing_access::{FilingReadConfig, FilingReader}};
use fpline_time::{AvailabilityTime, SupportedTime, TimeInterval};
use filing_rpc_common::{Filing, Rig, filing, filing_with_company_label, registry, sha};
use source_common::{at, id};

type Args = BTreeMap<String, JsonValue>;
fn reader(rig: &Rig) -> FilingReader {
    let mut usage = rig.fixture.usage.clone(); usage.form = DisclosureForm::TypedValue;
    FilingReader { scope: rig.scope.clone(), purpose: id("analysis"), usage }
}
fn configure_reader(rig: &mut Rig, reader: FilingReader) {
    rig.node.configure_filing_reads(FilingReadConfig::new(registry(), rig.fixture.disclosure.clone(),
        BTreeMap::from([(id("reader"), reader)])).unwrap()).unwrap();
}
fn configure(rig: &mut Rig) { let reader = reader(rig); configure_reader(rig, reader); }
fn query(rig: &mut Rig, args: Args) -> ServiceReply {
    rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: "filing.query".into(), args, idempotency_key: None })
}
fn args(filing: &Filing, anchor: &str, seconds: i64, policy: &str) -> Args {
    let parser = &filing.extracted.provenance_for_storage().parser;
    BTreeMap::from([
        ("source".into(), JsonValue::string("extracted")), ("as_of".into(), JsonValue::string(anchor)),
        ("vintage_policy".into(), JsonValue::string(policy)),
        ("decided_at_unix_secs".into(), JsonValue::Number(at(seconds).unix_seconds().to_string())),
        ("parser".into(), JsonValue::string(parser.parser.as_str())),
        ("parser_version".into(), JsonValue::string(parser.parser_version.as_str())),
    ])
}
fn rows(reply: &ServiceReply) -> &[JsonValue] {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let JsonValue::Array(rows) = &reply.envelope.data()["rows"] else { panic!("query must return rows") };
    rows
}
fn ids(reply: &ServiceReply) -> BTreeSet<String> {
    rows(reply).iter().map(|row| row.get("fact_id").unwrap().as_str().unwrap().to_owned()).collect()
}
fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
    for field in ["rows", "next_cursor", "count", "raw_token", "source_sha256", "selection"] {
        assert!(!reply.envelope.data().contains_key(field), "refusal exposed {field}");
    }
}
fn two_companies() -> (Filing, Filing, Rig, String) {
    let first = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let second = filing_with_company_label("7", FilingVintage::OriginallyFiled, -10, "v1", None, Label::public(), "C000581");
    let mut rig = Rig::new(&[&first, &second]);
    let (raw, witness) = rig.input(&first, 0);
    rig.admit(&first, &raw, &witness, "discovery-first", 100, AvailabilityTime::at(at(20)), None);
    let (raw, witness) = rig.input(&second, 110);
    let cut = rig.admit(&second, &raw, &witness, "discovery-second", 140, AvailabilityTime::at(at(120)), None);
    configure(&mut rig);
    (first, second, rig, cut.anchor)
}

#[test]
fn source_discovery_returns_exact_values_and_stable_pages_after_restart_and_later_amendment() {
    let first = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let second = filing_with_company_label("7", FilingVintage::OriginallyFiled, -10, "v1", None, Label::public(), "C000581");
    let amended = filing("88", FilingVintage::Amended(1), 190, "v1", None);
    let mut rig = Rig::new(&[&first, &second, &amended]);
    let (raw, witness) = rig.input(&first, 0);
    let original_cut = rig.admit(&first, &raw, &witness, "page-original", 100, AvailabilityTime::at(at(20)), None);
    let (raw, witness) = rig.input(&second, 110);
    let cut = rig.admit(&second, &raw, &witness, "page-second", 140, AvailabilityTime::at(at(120)), None);
    configure(&mut rig);
    let mut request = args(&first, &cut.anchor, 140, "latest-as-known-at");
    request.insert("limit".into(), JsonValue::unsigned(1));
    let first_page = query(&mut rig, request.clone());
    assert_eq!(rows(&first_page).len(), 1);
    let cursor = first_page.envelope.data()["next_cursor"].clone();
    assert!(cursor.as_str().is_some());
    let (raw, witness) = rig.input(&amended, 200);
    let amended_cut = rig.admit(&amended, &raw, &witness, "page-amendment", 300,
        AvailabilityTime::at(at(220)), Some(first.extracted.fact().id().clone()));
    let mut rig = rig.reopen();
    refused(&query(&mut rig, request.clone()), 270);
    configure(&mut rig);
    request.remove("as_of"); request.insert("cursor".into(), cursor);
    let second_page = query(&mut rig, request);
    assert_eq!(rows(&second_page).len(), 1);
    assert_eq!(second_page.envelope.anchor(), Some(cut.anchor.as_str()));
    assert_eq!(second_page.envelope.data()["next_cursor"], JsonValue::Null);
    let got = ids(&first_page).union(&ids(&second_page)).cloned().collect::<BTreeSet<_>>();
    assert_eq!(got, [first.extracted.fact().id().as_str().to_owned(), second.extracted.fact().id().as_str().to_owned()].into_iter().collect());

    let mut filtered = args(&first, &amended_cut.anchor, 300, "as-originally-filed");
    filtered.extend([
        ("company_id".into(), JsonValue::string("C001060")), ("form_kind".into(), JsonValue::string("FORM-2")),
        ("schedule".into(), JsonValue::string("520")), ("concept".into(), JsonValue::string("{urn:synthetic:durable-filing}Energy")),
        ("report_year_min".into(), JsonValue::unsigned(2025)), ("report_year_max".into(), JsonValue::unsigned(2025)),
    ]);
    let original = query(&mut rig, filtered.clone());
    let row = &rows(&original)[0];
    assert_eq!(rows(&original).len(), 1);
    assert_eq!(row.get("raw_token").and_then(JsonValue::as_str), Some("0012.500"));
    assert_eq!(row.get("source_sha256").and_then(JsonValue::as_str), Some(sha(first.xml.as_bytes()).to_hex().as_str()));
    assert_eq!(row.get("value").unwrap().get("mantissa").and_then(JsonValue::as_str), Some("12500"));
    assert_eq!(row.get("value").unwrap().get("source_scale"), Some(&JsonValue::unsigned(3)));
    assert_eq!(row.get("selection").unwrap().get("mode").and_then(JsonValue::as_str), Some("operational"));
    assert_eq!(row.get("selection").unwrap().get("anchor").and_then(JsonValue::as_str), Some(amended_cut.anchor.as_str()));
    assert!(row.get("decision_sources").is_some());
    filtered.insert("vintage_policy".into(), JsonValue::string("latest-as-known-at"));
    let latest = query(&mut rig, filtered);
    assert_eq!(rows(&latest)[0].get("raw_token").and_then(JsonValue::as_str), Some("88"));
    let original_again = query(&mut rig, args(&first, &original_cut.anchor, 100, "latest-as-known-at"));
    assert_eq!(ids(&original_again), [first.extracted.fact().id().as_str().to_owned()].into_iter().collect());
}

#[test]
fn public_reconstruction_selects_the_proven_issuer_vintage_even_after_late_capture() {
    let original = filing("12", FilingVintage::OriginallyFiled, -30, "v1", None);
    let amendment = filing("88", FilingVintage::Amended(1), -5, "v1", None);
    let mut rig = Rig::new(&[&original, &amendment]);
    let (raw, witness) = rig.input(&original, 0);
    let first_witness = JsonValue::string(witness.raw.content_digest.to_hex());
    let earlier = rig.admit(&original, &raw, &witness, "public-original", 100, AvailabilityTime::Unknown, None);
    let (raw, witness) = rig.input(&amendment, 110);
    let latest = rig.admit(&amendment, &raw, &witness, "public-amendment", 140,
        AvailabilityTime::Unknown, Some(original.extracted.fact().id().clone()));
    let mut rig = rig.reopen();
    configure(&mut rig);
    let public = |anchor: &str, cutoff| {
        let mut request = args(&original, anchor, cutoff, "latest-as-known-at");
        request.insert("read_mode".into(), JsonValue::string("historical-public"));
        request
    };

    assert!(rows(&query(&mut rig, args(&original, &latest.anchor, 0, "latest-as-known-at"))).is_empty());
    assert!(rows(&query(&mut rig, public(&latest.anchor, -31))).is_empty());
    for (anchor, cutoff) in [(&earlier.anchor, 0), (&latest.anchor, -6)] {
        let reply = query(&mut rig, public(anchor, cutoff));
        assert_eq!(ids(&reply), BTreeSet::from([original.extracted.fact().id().as_str().to_owned()]));
    }
    let reply = query(&mut rig, public(&latest.anchor, -5));
    assert_eq!(reply.envelope.data()["read_mode"].as_str(), Some("historical-public"));
    assert_eq!(ids(&reply), BTreeSet::from([amendment.extracted.fact().id().as_str().to_owned()]));
    let row = &rows(&reply)[0];
    let selection = row.get("selection").unwrap();
    assert_eq!(selection.get("mode").and_then(JsonValue::as_str), Some("historical-public"));
    let proof = selection.get("publication_proof").unwrap();
    assert_eq!(proof.get("source_sha256"), row.get("source_sha256"));
    assert_eq!(proof.get("witness_digest"), Some(&JsonValue::string(witness.raw.content_digest.to_hex())));
    assert_eq!(proof.get("latest_unix_seconds"), Some(&JsonValue::Number(at(-5).unix_seconds().to_string())));
    assert!(row.get("decision_sources").is_none());
    let Some(JsonValue::Array(evidence)) = row.get("reconstruction_sources") else { panic!("missing reconstruction sources") };
    assert!(evidence.contains(&first_witness));
    assert!(evidence.contains(&JsonValue::string(witness.raw.content_digest.to_hex())));
    refused(&query(&mut rig, public(&earlier.anchor, 101)), 208);
}

#[test]
fn public_cutoff_requires_the_complete_publication_interval() {
    let first = filing("12", FilingVintage::OriginallyFiled, -20, "v1", None);
    for public_at in [None, Some(SupportedTime::new(at(-20), at(5)).unwrap())] {
        let mut rig = Rig::new(&[&first]);
        let (raw, witness) = rig.input(&first, 0);
        let cut = rig.admit_with_publication(&first, &raw, &witness, "public-unknown-or-straddling",
            100, AvailabilityTime::at(at(20)), public_at, None);
        configure(&mut rig);
        let mut request = args(&first, &cut.anchor, 100, "latest-as-known-at");
        let operational = query(&mut rig, request.clone());
        assert_eq!(rows(&operational).len(), 1);
        assert!(rows(&operational)[0].get("reconstruction_sources").is_none());
        request.insert("read_mode".into(), JsonValue::string("historical-public"));
        request.insert("decided_at_unix_secs".into(), JsonValue::Number(at(4).unix_seconds().to_string()));
        assert!(rows(&query(&mut rig, request.clone())).is_empty());
        request.insert("decided_at_unix_secs".into(), JsonValue::Number(at(5).unix_seconds().to_string()));
        assert_eq!(rows(&query(&mut rig, request)).len(), usize::from(public_at.is_some()));
    }
}

#[test]
fn original_availability_and_parser_selection_cannot_resurrect_an_obsolete_vintage() {
    for availability in [AvailabilityTime::Unknown, AvailabilityTime::Supported(SupportedTime::new(at(90), at(120)).unwrap())] {
        let first = filing("12", FilingVintage::OriginallyFiled, -20, "v1", None);
        let mut rig = Rig::new(&[&first]);
        let (raw, witness) = rig.input(&first, 0);
        let cut = rig.admit(&first, &raw, &witness, "unavailable", 100, availability, None);
        configure(&mut rig); rig.set_time(200);
        assert!(rows(&query(&mut rig, args(&first, &cut.anchor, 100, "latest-as-known-at"))).is_empty());
        refused(&query(&mut rig, args(&first, &cut.anchor, 120, "latest-as-known-at")), 208);
    }
    let first = filing("12", FilingVintage::OriginallyFiled, -20, "v1", None);
    let amended = filing("88", FilingVintage::Amended(1), 190, "v2", None);
    let mut rig = Rig::new(&[&first, &amended]);
    let (raw, witness) = rig.input(&first, 0);
    rig.admit(&first, &raw, &witness, "parser-first", 100, AvailabilityTime::at(at(20)), None);
    let (raw, witness) = rig.input(&amended, 200);
    let cut = rig.admit(&amended, &raw, &witness, "parser-amendment", 300,
        AvailabilityTime::at(at(220)), Some(first.extracted.fact().id().clone()));
    configure(&mut rig);
    assert!(rows(&query(&mut rig, args(&first, &cut.anchor, 300, "latest-as-known-at"))).is_empty());
    assert_eq!(rows(&query(&mut rig, args(&first, &cut.anchor, 300, "as-originally-filed"))).len(), 1);
    assert_eq!(rows(&query(&mut rig, args(&amended, &cut.anchor, 300, "latest-as-known-at")))[0]
        .get("raw_token").and_then(JsonValue::as_str), Some("88"));
}

#[test]
fn unordered_visible_versions_refuse_before_any_partial_page() {
    let first = filing("12", FilingVintage::OriginallyFiled, -20, "v1", None);
    let unordered = filing("88", FilingVintage::Amended(1), 190, "v1", None);
    let mut rig = Rig::new(&[&first, &unordered]);
    let (raw, witness) = rig.input(&first, 0);
    rig.admit(&first, &raw, &witness, "unordered-first", 100, AvailabilityTime::at(at(20)), None);
    let (raw, witness) = rig.input(&unordered, 200);
    let cut = rig.admit(&unordered, &raw, &witness, "unordered-second", 300, AvailabilityTime::at(at(220)), None);
    configure(&mut rig);
    refused(&query(&mut rig, args(&first, &cut.anchor, 300, "latest-as-known-at")), 207);
}

#[test]
fn cursor_binds_current_owner_policy_scope_use_and_query_but_allows_page_size_change() {
    let (first, _, mut rig, anchor) = two_companies();
    let mut request = args(&first, &anchor, 140, "latest-as-known-at");
    request.insert("limit".into(), JsonValue::unsigned(1));
    let first_page = query(&mut rig, request.clone());
    request.insert("cursor".into(), first_page.envelope.data()["next_cursor"].clone());
    for (key, value) in [
        ("read_mode", JsonValue::string("historical-public")),
        ("company_id", JsonValue::string("C001060")), ("vintage_policy", JsonValue::string("as-originally-filed")),
        ("parser_version", JsonValue::string("different-parser")),
        ("decided_at_unix_secs", JsonValue::Number(at(130).unix_seconds().to_string())),
    ] {
        let mut changed = request.clone(); changed.insert(key.into(), value);
        refused(&query(&mut rig, changed), 305);
    }
    for change in 0..3 {
        let mut binding = reader(&rig);
        match change {
            0 => binding.scope.observation_policy = hash(b"another frozen observation policy"),
            1 => binding.purpose = id("another-purpose"),
            _ => { binding.usage.sources.values_mut().next().unwrap().fields.insert(id("another-field")); },
        }
        configure_reader(&mut rig, binding);
        refused(&query(&mut rig, request.clone()), 305);
        configure(&mut rig);
    }
    request.insert("limit".into(), JsonValue::unsigned(100));
    assert_eq!(rows(&query(&mut rig, request.clone())).len(), 1);
    rig.fixture.refresh_disclosure(2); configure(&mut rig);
    refused(&query(&mut rig, request), 305);
}

#[test]
fn same_epoch_rights_expiry_is_rechecked_for_continuation_before_rows_or_cursor() {
    let (first, _, mut rig, anchor) = two_companies();
    for grant in &mut rig.fixture.current_rights { grant.validity = TimeInterval::new(at(-86_400), at(160)).unwrap(); }
    rig.fixture.refresh_disclosure(2); configure(&mut rig);
    let mut request = args(&first, &anchor, 140, "latest-as-known-at");
    request.insert("limit".into(), JsonValue::unsigned(1));
    let first_page = query(&mut rig, request.clone());
    assert_eq!(rows(&first_page).len(), 1);
    request.insert("cursor".into(), first_page.envelope.data()["next_cursor"].clone());
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    rig.set_time(160);
    refused(&query(&mut rig, request), 270);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn hidden_nonmatching_filing_blocks_the_whole_scope_before_damaged_cas() {
    let first = filing("12", FilingVintage::OriginallyFiled, -20, "v1", None);
    let hidden = filing_with_company_label("731", FilingVintage::OriginallyFiled, -10, "v1", None,
        Label::new([Restriction::Internal]).unwrap(), "C000581");
    let mut rig = Rig::new(&[&first, &hidden]);
    let (raw, witness) = rig.input(&first, 0);
    rig.admit(&first, &raw, &witness, "scope-visible", 100, AvailabilityTime::at(at(20)), None);
    let (raw, witness) = rig.input(&hidden, 110);
    let cut = rig.admit(&hidden, &raw, &witness, "scope-hidden", 140, AvailabilityTime::at(at(120)), None);
    configure(&mut rig);
    let mut request = args(&first, &cut.anchor, 140, "latest-as-known-at");
    request.insert("company_id".into(), JsonValue::string("C001060"));
    assert_eq!(rows(&query(&mut rig, request.clone())).len(), 1);
    let mut public = request.clone();
    public.insert("read_mode".into(), JsonValue::string("historical-public"));
    public.insert("decided_at_unix_secs".into(), JsonValue::Number(at(0).unix_seconds().to_string()));
    assert_eq!(rows(&query(&mut rig, public.clone())).len(), 1);
    let entitlements = rig.fixture.entitlements.clone();
    rig.fixture.entitlements.clear(); rig.fixture.refresh_disclosure(2); configure(&mut rig);
    let denied = query(&mut rig, request.clone()); refused(&denied, 270);
    let public_denied = query(&mut rig, public.clone()); refused(&public_denied, 270);
    let (manifest, _) = rig.node.cas().get_verified(raw.raw.cas_root).unwrap();
    let path = rig.node.cas().chunk_path(manifest.chunks[0].digest);
    let mut damaged = fs::read(&path).unwrap(); damaged[0] ^= 1; fs::write(path, damaged).unwrap();
    let after_damage = query(&mut rig, request.clone()); refused(&after_damage, 270);
    assert_eq!(denied.envelope.data(), after_damage.envelope.data());
    let public_damaged = query(&mut rig, public); refused(&public_damaged, 270);
    assert_eq!(public_denied.envelope.data(), public_damaged.envelope.data());
    rig.fixture.entitlements = entitlements; rig.fixture.refresh_disclosure(3); configure(&mut rig);
    refused(&query(&mut rig, request), 542);
}

#[test]
fn discovery_requires_typed_selection_and_preserves_explicit_legacy_query_mode() {
    let (first, _, mut rig, anchor) = two_companies();
    let complete = args(&first, &anchor, 140, "latest-as-known-at");
    for key in ["vintage_policy", "parser", "parser_version", "decided_at_unix_secs"] {
        let mut missing = complete.clone(); missing.remove(key);
        refused(&query(&mut rig, missing), if key == "vintage_policy" { 221 } else { 201 });
    }
    let mut mixed = complete.clone(); mixed.insert("aggregate".into(), JsonValue::Bool(false));
    refused(&query(&mut rig, mixed), 201);
    let scalar = BTreeMap::from([("read_mode".into(), JsonValue::string("historical-public"))]);
    refused(&query(&mut rig, scalar), 201);
    let mut implicit = complete; implicit.remove("source");
    refused(&query(&mut rig, implicit), 201);
    let legacy = query(&mut rig, BTreeMap::from([("source".into(), JsonValue::string("projection"))]));
    assert!(rows(&legacy).is_empty(), "typed source records are never synthetic scalar rows");
    assert!(legacy.envelope.data().contains_key("projection_digest"));
}

#[test]
fn year_filters_read_the_source_instant_when_two_facts_normalize_to_the_same_utc_midnight() {
    use fpline_filing::admission::PeriodConvention;
    use fpline_xbrl::xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod};
    let make = |token, company, published, lexical: &str, kind| filing_rpc_common::filing_with_period(
        token, FilingVintage::OriginallyFiled, published, "v1", None, Label::public(), company,
        XbrlPeriod::Instant(PeriodDate { lexical: lexical.into(), kind }), PeriodConvention::RequireTimezone);
    let day = make("12", "C001060", -20, "2025-12-31Z", PeriodDateKind::Date);
    let point = make("7", "C000581", -10, "2026-01-01T01:00:00+01:00", PeriodDateKind::DateTime);
    let mut rig = Rig::new(&[&day, &point]);
    let (raw, witness) = rig.input(&day, 0);
    rig.admit(&day, &raw, &witness, "year-printed-date", 100, AvailabilityTime::at(at(20)), None);
    let (raw, witness) = rig.input(&point, 110);
    let cut = rig.admit(&point, &raw, &witness, "year-exact-instant", 140, AvailabilityTime::at(at(120)), None);
    let mut rig = rig.reopen();
    configure(&mut rig);
    let base = args(&day, &cut.anchor, 140, "latest-as-known-at");
    let unfiltered = query(&mut rig, base.clone());
    let both = rows(&unfiltered);
    assert_eq!(both.len(), 2);
    assert_eq!(both[0].get("period"), both[1].get("period"));
    for (year, expected) in [(2025, day.extracted.fact().id()), (2026, point.extracted.fact().id())] {
        let mut request = base.clone();
        request.insert("report_year_min".into(), JsonValue::unsigned(year));
        request.insert("report_year_max".into(), JsonValue::unsigned(year));
        assert_eq!(ids(&query(&mut rig, request)), BTreeSet::from([expected.as_str().to_owned()]));
    }
}

#[test]
fn one_day_duration_stays_readable_but_cannot_supply_a_reporting_year() {
    use fpline_filing::admission::PeriodConvention;
    use fpline_xbrl::xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod};
    let date = PeriodDate { lexical: "2025-12-31+14:00".into(), kind: PeriodDateKind::Date };
    let filing = filing_rpc_common::filing_with_period("19", FilingVintage::OriginallyFiled, -20,
        "v1", None, Label::public(), "C001060", XbrlPeriod::Duration {
            start: date.clone(), end: date,
        }, PeriodConvention::RequireTimezone);
    let mut rig = Rig::new(&[&filing]);
    let (raw, witness) = rig.input(&filing, 0);
    let cut = rig.admit(&filing, &raw, &witness, "one-day", 100, AvailabilityTime::at(at(20)), None);
    configure(&mut rig);
    let mut request = args(&filing, &cut.anchor, 100, "latest-as-known-at");
    assert_eq!(ids(&query(&mut rig, request.clone())), BTreeSet::from([filing.extracted.fact().id().as_str().to_owned()]));
    request.insert("report_year_min".into(), JsonValue::unsigned(2025));
    refused(&query(&mut rig, request), 201);
}
