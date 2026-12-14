//! Synthetic neutral-boundary tests; no official taxonomy, Prover execution or
//! filing qualification is claimed by this fixture.
use std::collections::BTreeMap;
use fpline_core::{Digest, WorldId};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_registry::wording::WordingLint;
use fpline_stamp::form2::format_operating_duration;
use fpline_stamp::*;
use fpline_units::{Rational, RoundingMode};

const NS: &str = "urn:franken-pipelines:synthetic-form2";
fn qname(name: &str) -> ConceptQName { ConceptQName::parse(&format!("{{{NS}}}{name}")).unwrap() }
fn world() -> WorldId { WorldId::parse("shp.stampfixture").unwrap() }
fn station(name: &str) -> StationIdentity {
    StationIdentity::new(vec![StationDimension { container: "segment".into(), axis: qname("StationAxis"),
        member: StationMember::Typed { domain: qname("StationDomain"), text: name.into() } }]).unwrap()
}
fn r(numerator: i128, denominator: u128) -> Rational { Rational::new(numerator, denominator).unwrap() }

fn map_text() -> String {
    let hex = |bytes: &[u8]| sha256_bytes(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
    let mut text = format!(r#"# SYNTHETIC TEST MAP: not an official FERC taxonomy.
schema_version = 1
id = "synthetic-form2-map"
package_id = "synthetic-form2-package"
taxonomy_version = "synthetic-2025"
entrypoint = "urn:synthetic:form2-entrypoint"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
"#, hex(b"synthetic-form2-package"), hex(b"synthetic-form2-entrypoint"));
    for (id, page, line, column, concept, unit, basis, transform) in [
        ("receipts", "520", "16", "b", "Receipts", "Dth", "synthetic-energy", "decimal"),
        ("deliveries", "520", "30", "b", "Deliveries", "Dth", "synthetic-energy", "decimal"),
        ("lauf", "520", "32", "b", "Lauf", "Dth", "synthetic-energy", "decimal"),
        ("total", "520", "34", "b", "Total", "Dth", "synthetic-energy", "decimal"),
        ("gas_fuel", "520", "26", "b", "Fuel", "Dth", "synthetic-energy", "decimal"),
        ("station_fuel", "508", "1", "fuel", "StationFuel", "Dth", "synthetic-energy", "decimal"),
        ("station_hp", "508", "1", "hp", "StationPower", "hp", "synthetic-power", "decimal"),
        ("station_hours", "509", "1", "hours", "StationHours", "h", "synthetic-duration", "duration_hours"),
    ] {
        let dimensions = if page == "520" { "[]".into() } else {
            format!("[{{ container = \"segment\", axis = \"{{{NS}}}StationAxis\", domain = \"{{{NS}}}StationDomain\" }}]")
        };
        let unit_table = if transform == "duration_hours" {
            "{ measures = [], output = \"h\" }".into()
        } else {
            format!("{{ measures = [\"{{{NS}}}{unit}\"], output = \"{unit}\", basis = \"{basis}\" }}")
        };
        let declared_type = format!("{{http://www.w3.org/2001/XMLSchema}}{}",
            if transform == "duration_hours" { "duration" } else { "decimal" });
        text.push_str(&format!(r#"
[[concepts]]
id = "{id}"
form = "2"
page = "{page}"
line = "{line}"
column = "{column}"
period = "annual_duration"
required = true
collected = true
concept = "{{{NS}}}{concept}"
transform = "{transform}"
declared_type = "{declared_type}"
unit = {unit_table}
dimensions = {dimensions}
role = "reported"
attributes = {{ sign = "+", scale = "0", caption = "{concept}" }}
authority = "Synthetic Form 2 test relationship"
"#));
    }
    text
}

struct Fixture { map: ConceptMap, spec: FilingSpec, input: Form2SnapshotInput, rules: Form2Rules, lint: WordingLint }
impl Fixture {
    fn new() -> Self {
        let map = ConceptMap::load_unpinned(&map_text()).unwrap();
        let spec = FilingSpec { id: "fsp_synthetic_form2".into(), form: "2".into(), form_year: 2025,
            rule_citation: "18 CFR 260.1; synthetic renderer fixture".into(), edition_date: "2025-01-01".into(),
            filer_test: "Synthetic major gas company".into(), due_date_rule: "April 18 following the reporting year".into(),
            renderer_version: "form2-v1".into(), concept_map_version: "synthetic-2025".into(),
            concept_map_sha256: map.sha256() };
        let mut input = Form2SnapshotInput { world: world(), anchor_id: "anc_form2_fixture".into(),
            anchor_digest: hash(b"synthetic Form 2 anchor"), respondent_cid: "C900001".into(),
            form_year: 2025, vintage: "synthetic-close-v1".into(), reporting_offset_seconds: 0,
            observations: Vec::new(), stations: vec![station("North/1"), station("North/10")],
            subtotals: Vec::new(), shadow_books: Some(hash(b"synthetic shadow fold")) };
        for (id, value) in [("receipts", 1000), ("deliveries", 980), ("lauf", 20), ("total", 1000), ("gas_fuel", 100)] {
            input.observations.push(observation(&map, &input, id, None, Form2Value::Quantity(r(value, 1)), id));
        }
        for (index, (fuel, hp, hours)) in [(60, 100, "PT8081H"), (40, 200, "PT679H")].iter().enumerate() {
            let member = input.stations[index].clone();
            for (id, value) in [("station_fuel", Form2Value::Quantity(r(*fuel, 1))),
                ("station_hp", Form2Value::Quantity(r(*hp, 1))), ("station_hours", Form2Value::Duration((*hours).into()))]
            {
                input.observations.push(observation(&map, &input, id, Some(member.clone()), value, &format!("{id}_{index}")));
            }
        }
        let rules = Form2Rules { form_year: 2025, concept_map_sha256: map.sha256(),
            calculation_sha256: sha256_bytes(b"synthetic linkbase: total=deliveries+lauf; receipts=total"),
            rule_source: "Synthetic 2025 calculation-linkbase fixture".into(),
            calculations: vec![
                Form2Calculation { id: "edc_form2_total".into(), target: "total".into(), terms: vec![("deliveries".into(), r(1, 1)), ("lauf".into(), r(1, 1))] },
                Form2Calculation { id: "edc_form2_balance".into(), target: "receipts".into(), terms: vec![("total".into(), r(1, 1))] },
            ], gas_fuel_entry: "gas_fuel".into(), station_fuel_entry: "station_fuel".into(), station_hours_entry: "station_hours".into() };
        let lint = WordingLint::load(include_str!("../../../registries/wording.toml")).unwrap();
        Self { map, spec, input, rules, lint }
    }
    fn request<'a>(&'a self, snapshot: &'a Form2Snapshot) -> Form2RenderRequest<'a> {
        Form2RenderRequest { spec: Some(&self.spec), concept_map: &self.map, snapshot, rules: &self.rules,
            rounding: RoundingMode::Exact, audience: Audience::Internal, wording_lint: &self.lint,
            notes: Vec::new(), plug_overrides: BTreeMap::new(), requested_flag_assertions: Vec::new() }
    }
}

fn observation(map: &ConceptMap, input: &Form2SnapshotInput, id: &str, member: Option<StationIdentity>, value: Form2Value, unique: &str) -> Form2Observation {
    let entry = map.entry_by_id(id).unwrap();
    Form2Observation { concept_id: id.into(), station: member, value,
        source: Form2Source { world: input.world.clone(), record_id: format!("clm_synthetic_{unique}"),
            digest: hash(format!("synthetic source {unique}").as_bytes()), anchor_digest: input.anchor_digest,
            vintage: input.vintage.clone(), form: "2".into(), respondent_cid: input.respondent_cid.clone(),
            form_year: input.form_year, period: fpline_cos::annual_period(input.form_year, input.reporting_offset_seconds).unwrap(),
            concept: entry.concept.clone(), unit: entry.unit_output.clone(), basis: entry.basis.clone(),
            locator: format!("synthetic/{unique}") } }
}
fn edit<'a>(draft: &'a Draft, id: &str) -> &'a EditCheck { draft.edit_checks.iter().find(|e| e.id == id).unwrap() }

#[test]
fn form2_renders_bound_values_durations_and_watermarks() {
    let fixture = Fixture::new();
    let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let request = fixture.request(&snapshot);
    for draft in [render_form2_p520(&request).unwrap(), render_form2_p508(&request).unwrap()] {
        assert_eq!(draft.form, "2");
        assert_eq!(draft.filing_spec_id, fixture.spec.id);
        assert_eq!(draft.gaps.len(), 0);
        assert!(draft.edit_checks.iter().all(|e| e.outcome == EditCheckOutcome::Pass));
        assert!(draft.pages.iter().all(|p| p.watermark.contains(DRAFT_WATERMARK) && p.watermark.contains("uncertified books")));
        assert_eq!(draft.flags.entries().len(), 10);
        assert!(draft.flags.entries().iter().all(|(_, flag)| !flag.value()));
        assert_eq!(draft.draft_digest, hash(&draft.canonical_bytes()));
        let evidence = draft.form2.as_ref().unwrap();
        assert_eq!(evidence.snapshot_digest, snapshot.digest());
        assert_eq!(evidence.station_hours_sum, Some(r(8760, 1)));
        assert_eq!(evidence.station_fuel_sum, Some(r(100, 1)));
        assert!(evidence.lines.iter().all(|line| line.source.as_ref().is_some_and(|s| s.digest != Digest::from_bytes([0; 32]))));
        assert_eq!(present_draft_as_filed(&draft, None).unwrap_err().refusal_code(), Some(795));
    }
    let stations = render_form2_p508(&request).unwrap();
    assert_eq!(stations.pages.iter().map(|p| p.page_number).collect::<Vec<_>>(), vec![508, 509]);
    let hour_lines: Vec<_> = stations.form2.as_ref().unwrap().lines.iter().filter(|l| l.concept_id == "station_hours").collect();
    assert_eq!(hour_lines.len(), 2);
    assert_ne!(hour_lines[0].station, hour_lines[1].station);
}

#[test]
fn operating_durations_are_exact_and_fail_closed() {
    assert_eq!(parse_operating_duration("PT8081H").unwrap().checked_add(parse_operating_duration("PT679H").unwrap()).unwrap(), r(8760, 1));
    assert_eq!(parse_operating_duration("P1DT1H30M").unwrap(), r(51, 2));
    assert_eq!(parse_operating_duration("PT1M").unwrap(), r(1, 60));
    assert_eq!(format_operating_duration(r(1, 60)).unwrap(), "PT60S");
    assert_eq!(format_operating_duration(r(8760, 1)).unwrap(), "PT8760H");
    for value in ["0", "P", "PT", "P1M", "P1Y", "P1W", "PT-1H", "PT1H1H", "PT1S1M", "PT.5H", "PT1.H", "PT1.5H30M", "P1DT", "PT1..5H"] {
        assert!(parse_operating_duration(value).is_err(), "{value}");
    }
    assert!(format_operating_duration(r(-1, 1)).is_err());
    assert!(format_operating_duration(r(1, 7)).is_err());
    for seconds in 0..3600i128 {
        let value = r(seconds, 3600);
        assert_eq!(parse_operating_duration(&format_operating_duration(value).unwrap()).unwrap(), value);
    }
}

#[test]
fn missing_values_are_gaps_and_totals_never_use_partial_rosters() {
    let mut fixture = Fixture::new();
    let first = fixture.input.stations[0].clone();
    fixture.input.observations.retain(|o| o.concept_id != "lauf"
        && !(o.station.as_ref() == Some(&first) && matches!(o.concept_id.as_str(), "station_hp" | "station_hours" | "station_fuel")));
    let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let p520 = render_form2_p520(&fixture.request(&snapshot)).unwrap();
    assert_eq!(p520.gaps.len(), 1);
    assert_eq!(edit(&p520, "edc_form2_total").outcome, EditCheckOutcome::SkippedMissingInput);
    let p508 = render_form2_p508(&fixture.request(&snapshot)).unwrap();
    assert_eq!(p508.gaps.len(), 3);
    let evidence = p508.form2.unwrap();
    assert_eq!(evidence.station_hours_sum, None);
    assert_eq!(evidence.station_fuel_sum, None);
    assert!(evidence.lines.iter().filter(|l| l.source.is_none()).all(|l| l.exact_value.is_none() && l.rendered_value == "NotObservable"));
}

#[test]
fn calculation_failures_preserve_the_original_lauf() {
    let mut fixture = Fixture::new();
    fixture.input.observations.iter_mut().find(|o| o.concept_id == "lauf").unwrap().value = Form2Value::Quantity(r(-5, 1));
    let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let draft = render_form2_p520(&fixture.request(&snapshot)).unwrap();
    assert_eq!(edit(&draft, "edc_form2_total").outcome, EditCheckOutcome::Fail);
    assert!(edit(&draft, "edc_form2_total").detail.contains("filing_consistency_only"));
    let line = draft.form2.unwrap().lines.into_iter().find(|l| l.concept_id == "lauf").unwrap();
    assert_eq!(line.exact_value, Some(r(-5, 1)));
    assert_eq!(line.rendered_value, "-5");
}

fn add_subtotal(fixture: &mut Fixture, proven: bool) {
    let total = station("Total");
    let observation = observation(&fixture.map, &fixture.input, "station_fuel", Some(total.clone()), Form2Value::Quantity(r(100, 1)), "subtotal_fuel");
    if proven {
        let mut source = observation.source.clone(); source.record_id = "clm_synthetic_subtotal_proof".into();
        source.digest = hash(b"synthetic source table explicitly identifies the two subtotal members");
        fixture.input.subtotals.push(SubtotalEvidence { subtotal: total.clone(), members: fixture.input.stations.clone(), source });
    }
    fixture.input.observations.push(observation);
    fixture.input.stations.push(total);
}

#[test]
fn exact_doubling_requires_independent_subtotal_provenance() {
    for proven in [false, true] {
        let mut fixture = Fixture::new(); add_subtotal(&mut fixture, proven);
        let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
        let draft = render_form2_p508(&fixture.request(&snapshot)).unwrap();
        let check = edit(&draft, "edc_form2_cross_schedule_fuel");
        assert_eq!(check.outcome, EditCheckOutcome::Fail);
        assert!(check.detail.starts_with(if proven { "cleaning_hazard:" } else { "issuer_discrepancy:" }));
        let evidence = draft.form2.unwrap();
        assert_eq!(evidence.station_fuel_sum, Some(r(200, 1)));
        assert_eq!(evidence.lines.iter().filter(|l| l.concept_id == "station_fuel").count(), 3);
    }
    let mut fixture = Fixture::new(); add_subtotal(&mut fixture, true);
    fixture.input.subtotals[0].members.pop();
    let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let draft = render_form2_p508(&fixture.request(&snapshot)).unwrap();
    assert!(edit(&draft, "edc_form2_cross_schedule_fuel").detail.starts_with("issuer_discrepancy:"));
}

#[test]
fn permutation_and_unrelated_form_leave_drafts_identical() {
    let mut fixture = Fixture::new();
    let first = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let baseline = render_form2_p508(&fixture.request(&first)).unwrap();
    fixture.input.observations.reverse(); fixture.input.stations.reverse();
    fixture.rules.calculations.reverse(); fixture.rules.calculations[1].terms.reverse();
    let mut unrelated = fixture.input.observations[0].clone();
    unrelated.source.form = "6".into(); unrelated.source.record_id = "clm_other_form".into();
    fixture.input.observations.push(unrelated);
    let second = Form2Snapshot::new(fixture.input.clone()).unwrap();
    assert_eq!(first.digest(), second.digest());
    assert_eq!(baseline.canonical_bytes(), render_form2_p508(&fixture.request(&second)).unwrap().canonical_bytes());
}

#[test]
fn foreign_source_coordinates_and_ambiguous_values_refuse() {
    let fixture = Fixture::new();
    for fault in 0..8 {
        let mut input = fixture.input.clone();
        let source = &mut input.observations[0].source;
        match fault {
            0 => source.anchor_digest = hash(b"other anchor"),
            1 => source.form_year = 2024,
            2 => source.respondent_cid = "C900002".into(),
            3 => source.vintage = "revised".into(),
            4 => source.digest = Digest::from_bytes([0; 32]),
            5 => source.world = WorldId::parse("shp.other").unwrap(),
            6 => source.period = fpline_cos::annual_period(2025, 3600).unwrap(),
            _ => input.observations.push(input.observations[0].clone()),
        }
        assert!(Form2Snapshot::new(input).is_err(), "fault {fault}");
    }
    let mut input = fixture.input.clone();
    input.observations[0].source.concept = qname("WrongConcept");
    let snapshot = Form2Snapshot::new(input).unwrap();
    assert_eq!(render_form2_p520(&fixture.request(&snapshot)).unwrap_err().refusal_code(), Some(797));
}

#[test]
fn required_spec_mapping_flags_and_plug_guards_hold() {
    let fixture = Fixture::new();
    let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let mut request = fixture.request(&snapshot);
    request.spec = None;
    assert!(matches!(render_form2_p520(&request), Err(StampError::MissingRuleCitation(_))));
    request.spec = Some(&fixture.spec);
    request.plug_overrides.insert("lauf".into(), r(20, 1));
    assert_eq!(render_form2_p520(&request).unwrap_err().refusal_code(), Some(107));
    request.plug_overrides.clear();
    request.requested_flag_assertions.push(hard_false_flag_names()[0].clone());
    assert_eq!(render_form2_p520(&request).unwrap_err().refusal_code(), Some(307));
    request.requested_flag_assertions.clear();
    request.audience = Audience::Public;
    assert_eq!(render_form2_p520(&request).unwrap_err().refusal_code(), Some(301));
    let mut missing_date = fixture.spec.clone(); missing_date.edition_date.clear();
    request.audience = Audience::Internal; request.spec = Some(&missing_date);
    assert!(matches!(render_form2_p520(&request), Err(StampError::MissingRuleCitation(_))));
    let mut unknown_map = fixture.spec.clone(); unknown_map.concept_map_version = "unknown".into();
    request.spec = Some(&unknown_map);
    assert_eq!(render_form2_p520(&request).unwrap_err().refusal_code(), Some(797));
}

#[test]
fn rounding_changes_only_display_and_is_bound_to_the_draft() {
    let mut fixture = Fixture::new();
    fixture.input.observations.iter_mut().find(|o| o.concept_id == "station_hp").unwrap().value = Form2Value::Quantity(r(21, 2));
    let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let mut request = fixture.request(&snapshot);
    assert!(render_form2_p508(&request).is_err());
    request.rounding = RoundingMode::HalfEven;
    let even = render_form2_p508(&request).unwrap();
    let line = even.form2.as_ref().unwrap().lines.iter().find(|l| l.exact_value == Some(r(21, 2))).unwrap();
    assert_eq!(line.rendered_value, "10");
    request.rounding = RoundingMode::HalfUp;
    let up = render_form2_p508(&request).unwrap();
    assert_ne!(even.draft_digest, up.draft_digest);
    assert_eq!(up.form2.as_ref().unwrap().snapshot_digest, even.form2.as_ref().unwrap().snapshot_digest);
}

#[test]
fn typed_contexts_and_wording_are_not_normalized_away() {
    assert_ne!(station("North"), station("North "));
    let fixture = Fixture::new();
    let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let mut request = fixture.request(&snapshot);
    request.notes.push("This draft was submitted to FERC.".into());
    assert_eq!(render_form2_p520(&request).unwrap_err().refusal_code(), Some(307));
}

/// Runs both actual pure renderers and records their measured output/check results.
/// The integration runner may persist the resulting bytes to CAS; this Layer K
/// test does not introduce a runtime/object-store dependency or issue a gate receipt.
#[test]
fn form2_synthetic_end_to_end_testlog() {
    use fpline_units::formats::testlog::{self, Record, Value};
    use std::time::{Instant, SystemTime, UNIX_EPOCH};
    let fixture = Fixture::new();
    let snapshot = Form2Snapshot::new(fixture.input.clone()).unwrap();
    let started = Instant::now();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let utc = fpline_time::Instant::from_unix_seconds(i64::try_from(now.as_secs()).unwrap()).to_utc().unwrap();
    let timestamp = format!("{}T{}Z", utc.date(), utc.time());
    let run = format!("BD-327.{}.{}", std::process::id(), now.as_nanos());
    let inputs = Value::Object(vec![
        ("concept_map".into(), Value::string(format!("sha256:{}", fixture.map.sha256_hex()))),
        ("snapshot".into(), Value::string(format!("blake3:{}", snapshot.digest()))),
    ]);
    let inputs_digest = format!("blake3:{}", hash(&testlog::encode_sorted_json(&inputs).unwrap()));
    let mut records = Vec::new();
    let mut record = |step: &str, expected: &str, observed: &str| {
        let mut fields: BTreeMap<_, _> = testlog::KEYS.into_iter().map(|key| (key.to_owned(), Value::Null)).collect();
        for (key, value) in [("schema", testlog::SCHEMA), ("ts", timestamp.as_str()),
            ("run_id", run.as_str()), ("bead", "BD-327"), ("step", step), ("cmp", "eq"),
            ("verdict", if expected == observed { "PASS" } else { "FAIL" }), ("decision", "unqualified_fixture")]
        { fields.insert(key.into(), Value::string(value)); }
        fields.insert("seq".into(), Value::unsigned(u64::try_from(records.len()).unwrap()));
        fields.insert("seed".into(), Value::Object(vec![("kind".into(), Value::string("fixture")), ("value".into(), Value::string("BD-327-synthetic"))]));
        fields.insert("inputs".into(), inputs.clone());
        fields.insert("inputs_digest".into(), Value::string(&inputs_digest));
        let typed = |value: &str, expected: bool| {
            let mut fields = vec![("t".into(), Value::string("str")), ("v".into(), Value::string(value))];
            if expected { fields.push(("src".into(), Value::string("spec:BD-327;synthetic-fixture"))); }
            Value::Object(fields)
        };
        fields.insert("expected".into(), typed(expected, true));
        fields.insert("observed".into(), typed(observed, false));
        fields.insert("elapsed_ms".into(), Value::Number(format!("{}.0", started.elapsed().as_millis())));
        records.push(Record::from_fields(fields).unwrap());
        assert_eq!(expected, observed, "{step}");
    };
    record("run.start", "synthetic_neutral_boundary", "synthetic_neutral_boundary");
    for (name, draft) in [("page520", render_form2_p520(&fixture.request(&snapshot)).unwrap()),
        ("pages508_509", render_form2_p508(&fixture.request(&snapshot)).unwrap())]
    {
        record(&format!("render.{name}.gaps"), "0", &draft.gaps.len().to_string());
        record(&format!("render.{name}.hours"), "8760", &draft.form2.as_ref().unwrap().station_hours_sum.unwrap().numerator().to_string());
        for check in &draft.edit_checks {
            record(&format!("{name}.{}", check.id), "pass", check.outcome.as_str());
        }
    }
    record("run.end", "complete_unqualified_fixture", "complete_unqualified_fixture");
    drop(record);
    let bytes = testlog::encode(&records).unwrap();
    assert_eq!(testlog::decode(&bytes).unwrap(), records);
    if let Some(path) = std::env::var_os("FPLINE_TESTLOG_OUT") { std::fs::write(path, bytes).unwrap(); }
}
