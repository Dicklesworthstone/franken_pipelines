#![cfg(feature = "m0")]
//! Independent synthetic taxonomy and expected fact census. These fixtures do
//! not represent an official FERC package or qualify GATE-FILE-01.

use std::collections::BTreeMap;
use fpline_core::{Digest, WorldId};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_registry::wording::WordingLint;
use fpline_service::stamp_xbrl::{StampXbrlError, export_form2_gym_xbrl};
use fpline_stamp::*;
use fpline_units::{Rational, RoundingMode};
use fpline_xbrl::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, decode_xbrl, package_manifest_sha256};
use fpline_xbrl::xbrl::{ContextMember, FootnoteEndpoint, NumericToken, UnitMeasures, XbrlPeriod, XbrlValue};

const NS: &str = "urn:franken-pipelines:synthetic-form2-export";
const ENTRY: &str = "https://example.invalid/form2-export/2025/entry.xsd";
const SCHEMA: &[u8] = br##"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
 xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:xbrldt="http://xbrl.org/2005/xbrldt"
 xmlns:t="urn:franken-pipelines:synthetic-form2-export" targetNamespace="urn:franken-pipelines:synthetic-form2-export">
 <xs:element name="Receipts" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
 <xs:element name="Deliveries" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
 <xs:element name="Lauf" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
 <xs:element name="Total" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
 <xs:element name="Fuel" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
 <xs:element name="StationFuel" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
 <xs:element name="StationPower" type="xbrli:unsignedByteItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
 <xs:element name="StationHours" type="xbrli:durationItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
 <xs:element name="StationAxis" abstract="true" substitutionGroup="xbrldt:dimensionItem" xbrli:periodType="duration" xbrldt:typedDomainRef="#station_domain"/>
 <xs:element name="StationDomain" id="station_domain" type="xs:string"/>
 <xs:element name="OtherDomain" id="other_domain" type="xs:string"/>
 <xs:element name="DistrictAxis" abstract="true" substitutionGroup="xbrldt:dimensionItem" xbrli:periodType="duration"/>
 <xs:element name="NorthernDistrict" abstract="true" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
</xs:schema>"##;

fn q(name: &str) -> ConceptQName { ConceptQName::parse(&format!("{{{NS}}}{name}")).unwrap() }
fn r(n: i128, d: u128) -> Rational { Rational::new(n, d).unwrap() }
fn station(name: &str) -> StationIdentity {
    StationIdentity::new(vec![
        StationDimension { container: "segment".into(), axis: q("StationAxis"), member: StationMember::Typed { domain: q("StationDomain"), text: name.into() } },
        StationDimension { container: "scenario".into(), axis: q("DistrictAxis"), member: StationMember::Explicit(q("NorthernDistrict")) },
    ]).unwrap()
}
fn hex(bytes: [u8; 32]) -> String { bytes.iter().map(|byte| format!("{byte:02x}")).collect() }

fn map_text(package: [u8; 32], entrypoint: [u8; 32]) -> String {
    let mut text = format!(r#"schema_version = 1
id = "synthetic-form2-export"
package_id = "synthetic-form2-export-package"
taxonomy_version = "synthetic-2025"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
"#, hex(package), hex(entrypoint));
    for (id, page, line, column, concept, unit, transform, datatype) in [
        ("receipts", "520", "16", "b", "Receipts", "Dth", "decimal", "decimalItemType"),
        ("deliveries", "520", "30", "b", "Deliveries", "Dth", "decimal", "decimalItemType"),
        ("lauf", "520", "32", "b", "Lauf", "Dth", "decimal", "decimalItemType"),
        ("total", "520", "34", "b", "Total", "Dth", "decimal", "decimalItemType"),
        ("gas_fuel", "520", "26", "b", "Fuel", "Dth", "decimal", "decimalItemType"),
        ("station_fuel", "508", "1", "fuel", "StationFuel", "Dth", "decimal", "decimalItemType"),
        ("station_hp", "508", "1", "hp", "StationPower", "hp", "decimal", "unsignedByteItemType"),
        ("station_hours", "509", "1", "hours", "StationHours", "h", "duration_hours", "durationItemType"),
    ] {
        let dimensions = if page == "520" { "[]".into() } else { format!(r#"[
{{ container = "segment", axis = "{{{NS}}}StationAxis", domain = "{{{NS}}}StationDomain" }},
{{ container = "scenario", axis = "{{{NS}}}DistrictAxis", member = "{{{NS}}}NorthernDistrict" }}]"#) };
        let unit_table = if transform == "duration_hours" { "{ measures = [], output = \"h\" }".into() }
            else { format!("{{ measures = [\"{{{NS}}}{unit}\"], output = \"{unit}\", basis = \"synthetic-{unit}\" }}") };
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
declared_type = "{{http://www.xbrl.org/2003/instance}}{datatype}"
transform = "{transform}"
unit = {unit_table}
dimensions = {dimensions}
role = "reported"
attributes = {{ sign = "+", scale = "0", caption = "{concept}" }}
authority = "Synthetic export fixture"
"#));
    }
    text
}

struct Fixture {
    map_text: String, map: ConceptMap, spec: FilingSpec, input: Form2SnapshotInput,
    rules: Form2Rules, lint: WordingLint,
}
impl Fixture {
    fn new(package: [u8; 32], entrypoint: [u8; 32]) -> Self {
        let map_text = map_text(package, entrypoint);
        let map = ConceptMap::load_unpinned(&map_text).unwrap();
        let spec = FilingSpec { id: "fsp_export_fixture".into(), form: "2".into(), form_year: 2025,
            rule_citation: "18 CFR 260.1; synthetic export fixture".into(), edition_date: "2025-01-01".into(),
            filer_test: "Synthetic gym company".into(), due_date_rule: "April 18 following reporting year".into(),
            renderer_version: "form2-export-fixture".into(), concept_map_version: "synthetic-2025".into(), concept_map_sha256: map.sha256() };
        let mut input = Form2SnapshotInput { world: WorldId::parse("sim.wabcdef.0123abcd").unwrap(), anchor_id: "anc_export_fixture".into(),
            anchor_digest: hash(b"synthetic export anchor"), respondent_cid: "C900001".into(), form_year: 2025,
            vintage: "synthetic-close-v1".into(), reporting_offset_seconds: -18_000, observations: Vec::new(),
            stations: vec![station("North & <1>\r\n"), station("North & <10>\t\"")], subtotals: Vec::new(), shadow_books: Some(hash(b"synthetic shadow fold")) };
        for (id, value) in [("receipts", 1000), ("deliveries", 980), ("lauf", 20), ("total", 1000), ("gas_fuel", 100)] {
            input.observations.push(observation(&map, &input, id, None, Form2Value::Quantity(r(value, 1)), id));
        }
        for (index, (fuel, power, hours)) in [(60, 100, "PT8081H"), (40, 200, "PT679H")].iter().enumerate() {
            for (id, value) in [("station_fuel", Form2Value::Quantity(r(*fuel, 1))), ("station_hp", Form2Value::Quantity(r(*power, 1))),
                ("station_hours", Form2Value::Duration((*hours).into()))] {
                input.observations.push(observation(&map, &input, id, Some(input.stations[index].clone()), value, &format!("{id}_{index}")));
            }
        }
        let rules = Form2Rules { form_year: 2025, concept_map_sha256: map.sha256(), calculation_sha256: sha256_bytes(b"synthetic relationships"),
            rule_source: "Synthetic calculation source".into(), calculations: vec![
                Form2Calculation { id: "edc_total".into(), target: "total".into(), terms: vec![("deliveries".into(), r(1, 1)), ("lauf".into(), r(1, 1))] },
                Form2Calculation { id: "edc_balance".into(), target: "receipts".into(), terms: vec![("total".into(), r(1, 1))] },
            ], gas_fuel_entry: "gas_fuel".into(), station_fuel_entry: "station_fuel".into(), station_hours_entry: "station_hours".into() };
        Self { map_text, map, spec, input, rules, lint: WordingLint::load(include_str!("../../../registries/wording.toml")).unwrap() }
    }
    fn draft(&self, stations: bool, rounding: RoundingMode) -> Draft {
        let snapshot = Form2Snapshot::new(self.input.clone()).unwrap();
        let request = Form2RenderRequest { spec: Some(&self.spec), concept_map: &self.map, snapshot: &snapshot, rules: &self.rules,
            rounding, audience: Audience::Internal, wording_lint: &self.lint, notes: Vec::new(), plug_overrides: BTreeMap::new(), requested_flag_assertions: Vec::new() };
        if stations { render_form2_p508(&request).unwrap() } else { render_form2_p520(&request).unwrap() }
    }
    fn remap(&mut self, text: String) {
        self.map = ConceptMap::load_unpinned(&text).unwrap();
        self.map_text = text;
        self.spec.concept_map_sha256 = self.map.sha256(); self.rules.concept_map_sha256 = self.map.sha256();
    }
}
fn observation(map: &ConceptMap, input: &Form2SnapshotInput, id: &str, station: Option<StationIdentity>, value: Form2Value, unique: &str) -> Form2Observation {
    let entry = map.entry_by_id(id).unwrap();
    Form2Observation { concept_id: id.into(), station, value, source: Form2Source { world: input.world.clone(), record_id: format!("clm_export_{unique}"),
        digest: hash(unique.as_bytes()), anchor_digest: input.anchor_digest, vintage: input.vintage.clone(), form: "2".into(), respondent_cid: input.respondent_cid.clone(),
        form_year: input.form_year, period: fpline_cos::annual_period(input.form_year, input.reporting_offset_seconds).unwrap(), concept: entry.concept.clone(),
        unit: entry.unit_output.clone(), basis: entry.basis.clone(), locator: format!("synthetic/<{unique}>&source") } }
}
fn with_fixture(schema: &[u8], callback: impl FnOnce(&mut Fixture, &TaxonomySet<'_>)) {
    let resources = [PinnedResource { uri: ENTRY, bytes: schema, sha256: sha256_bytes(schema) }];
    let mut package = PinnedTaxonomyPackage { package_id: "synthetic-form2-export-package", version: "synthetic-2025", entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32] };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let mut fixture = Fixture::new(package.package_sha256, sha256_bytes(schema));
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
    callback(&mut fixture, &taxonomy);
}
fn redigest(draft: &mut Draft) { draft.draft_digest = hash(&draft.canonical_bytes()); draft.id = format!("drf_{}", &draft.draft_digest.to_hex()[..16]); }

#[test]
fn emitted_xml_has_independent_fact_census_full_contexts_and_duration_semantics() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        let draft = fixture.draft(true, RoundingMode::Exact);
        let checked = export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal).unwrap();
        let output = checked.instance();
        let decoded = decode_xbrl(output.as_bytes(), taxonomy).unwrap();
        assert_eq!((decoded.facts.len(), decoded.contexts.len(), decoded.units.len()), (6, 2, 2));
        let mut census: Vec<_> = decoded.facts.iter().map(|fact| (fact.concept.local.as_str(), fact.text.as_str(), fact.decimals.as_deref())).collect();
        census.sort();
        assert_eq!(census, vec![("StationFuel", "40", Some("0")), ("StationFuel", "60", Some("0")),
            ("StationHours", "PT679H", None), ("StationHours", "PT8081H", None), ("StationPower", "100", Some("0")), ("StationPower", "200", Some("0"))]);
        for fact in &decoded.facts {
            if fact.concept.local == "StationHours" { assert_eq!(fact.unit_ref, None); assert_eq!(fact.value, XbrlValue::Text); }
            else { assert!(fact.unit_ref.is_some()); assert!(matches!(fact.value, XbrlValue::Numeric(NumericToken::Finite { .. }))); }
        }
        let mut members = Vec::new();
        for context in &decoded.contexts {
            let segment = context.segment.as_ref().unwrap();
            assert_eq!(segment.members.len(), 1);
            let ContextMember::Typed { dimension, domain, fragment, .. } = &segment.members[0] else { panic!("full typed member missing") };
            assert_eq!((&*dimension.local, &*domain.local), ("StationAxis", "StationDomain"));
            members.push(fragment.text.clone());
            let scenario = context.scenario.as_ref().unwrap();
            assert!(matches!(&scenario.members[0], ContextMember::Explicit { dimension, member, .. }
                if dimension.local == "DistrictAxis" && member.local == "NorthernDistrict"));
            let XbrlPeriod::Duration { start, end } = &context.period else { panic!("duration period missing") };
            assert_eq!(start.lexical, "2025-01-01T00:00:00-05:00");
            assert_eq!(end.lexical, "2026-01-01T00:00:00-05:00");
        }
        members.sort();
        assert_eq!(members, vec!["North & <10>\t\"", "North & <1>\r\n"]);
        assert!(decoded.duplicate_groups.is_empty());
        assert_eq!(output.sha256(), sha256_bytes(output.as_bytes()));
        assert_eq!(output.draft_digest(), draft.draft_digest);
    });
}

#[test]
fn every_fact_retains_draft_flags_source_digests_and_disclosure_markers() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        let draft = fixture.draft(false, RoundingMode::Exact);
        let checked = export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal).unwrap();
        let decoded = decode_xbrl(checked.instance().as_bytes(), taxonomy).unwrap();
        let link = &decoded.footnote_links[0];
        let notice = link.footnotes.iter().position(|note| note.label == "draft_notice").unwrap();
        assert!(link.footnotes[notice].text.contains(DRAFT_WATERMARK));
        assert!(link.footnotes[notice].text.contains(GYM_XBRL_MARKER));
        assert!(link.footnotes[notice].text.contains("uncertified books"));
        assert!(link.footnotes[notice].text.contains(&draft.draft_digest.to_hex()));
        for (name, flag) in draft.flags.entries() { assert!(!flag.value()); assert!(link.footnotes[notice].text.contains(&format!("{name}=false"))); }
        for index in 0..decoded.facts.len() {
            assert!(link.relationships.iter().any(|edge| edge.from == FootnoteEndpoint::Fact(index) && edge.to == FootnoteEndpoint::Footnote(notice)));
        }
        for line in &draft.form2.as_ref().unwrap().lines {
            let source = line.source.as_ref().unwrap();
            assert!(link.footnotes.iter().any(|note| note.text.contains(&source.digest.to_hex()) && note.text.contains(&source.locator)));
        }
    });
}

#[test]
fn missing_observations_are_omitted_and_all_gaps_travel_in_the_instance() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        fixture.input.observations.retain(|value| value.concept_id != "lauf");
        let draft = fixture.draft(false, RoundingMode::Exact);
        let checked = export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal).unwrap();
        let decoded = decode_xbrl(checked.instance().as_bytes(), taxonomy).unwrap();
        assert_eq!(decoded.facts.len(), 4);
        assert!(decoded.facts.iter().all(|fact| fact.concept.local != "Lauf" && !fact.nil));
        assert_eq!(checked.instance().gaps(), draft.gaps);
        assert!(decoded.footnote_links[0].footnotes[0].text.contains("NotObservable"));
        fixture.input.observations.retain(|value| value.station.is_none());
        let empty = fixture.draft(true, RoundingMode::Exact);
        let checked = export_form2_gym_xbrl(&empty, &fixture.map, taxonomy, Audience::Internal).unwrap();
        let decoded = decode_xbrl(checked.instance().as_bytes(), taxonomy).unwrap();
        assert!(decoded.facts.is_empty() && decoded.contexts.is_empty() && decoded.units.is_empty());
        assert_eq!(checked.instance().gaps().len(), 6);
        assert!(decoded.footnote_links[0].footnotes[0].text.contains(GYM_XBRL_MARKER));
    });
}

#[test]
fn signed_lauf_and_rounding_are_preserved_without_rewriting_edit_failures() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        fixture.input.observations.iter_mut().find(|value| value.concept_id == "lauf").unwrap().value = Form2Value::Quantity(r(-11, 2));
        let draft = fixture.draft(false, RoundingMode::HalfEven);
        let checked = export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal).unwrap();
        let decoded = decode_xbrl(checked.instance().as_bytes(), taxonomy).unwrap();
        assert_eq!(decoded.facts.iter().find(|fact| fact.concept.local == "Lauf").unwrap().text, "-6");
        assert!(decoded.footnote_links[0].footnotes.iter().any(|note| note.text.contains("exact_operand=-11/2")));
        assert!(decoded.footnote_links[0].footnotes[0].text.contains("outcome=fail"));
        assert!(decoded.footnote_links[0].footnotes[0].text.contains("rounding=HalfEven"));
    });
}

#[test]
fn fractional_quantities_keep_display_accuracy_and_exact_source_operands() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        fixture.remap(fixture.map_text.replace("scale = \"0\", caption = \"StationFuel\"", "scale = \"2\", caption = \"StationFuel\""));
        fixture.input.observations.iter_mut().find(|value| value.concept_id == "station_fuel").unwrap().value = Form2Value::Quantity(r(481, 8));
        let draft = fixture.draft(true, RoundingMode::HalfEven);
        let checked = export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal).unwrap();
        let decoded = decode_xbrl(checked.instance().as_bytes(), taxonomy).unwrap();
        assert!(decoded.facts.iter().any(|fact| fact.concept.local == "StationFuel" && fact.text == "60.12" && fact.decimals.as_deref() == Some("2")));
        assert!(decoded.footnote_links[0].footnotes.iter().any(|note| note.text.contains("exact_operand=481/8")));
    });
}

#[test]
fn unit_divides_use_the_actual_shared_map_measures() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        fixture.remap(fixture.map_text.replace(&format!("measures = [\"{{{NS}}}hp\"]"), &format!("measures = [\"{{{NS}}}hp\"], denominator = [\"{{{NS}}}minute\"]")));
        let draft = fixture.draft(true, RoundingMode::Exact);
        let checked = export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal).unwrap();
        let decoded = decode_xbrl(checked.instance().as_bytes(), taxonomy).unwrap();
        assert!(decoded.units.iter().any(|unit| matches!(&unit.measures, UnitMeasures::Divide { numerator, denominator }
            if numerator[0].local == "hp" && denominator[0].local == "minute")));
    });
}

#[test]
fn actual_pinned_package_datatype_and_typed_domain_mismatches_refuse() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        let draft = fixture.draft(true, RoundingMode::Exact);
        assert!(matches!(export_form2_gym_xbrl(&draft, &fixture.map, &TaxonomySet::empty(), Audience::Internal), Err(StampXbrlError::Taxonomy(_))));
        fixture.remap(fixture.map_text.replace("unsignedByteItemType", "decimalItemType"));
        let draft = fixture.draft(true, RoundingMode::Exact);
        assert!(matches!(export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal), Err(StampXbrlError::Binding(_))));
    });
    let wrong_domain = String::from_utf8(SCHEMA.to_vec()).unwrap().replace("typedDomainRef=\"#station_domain\"", "typedDomainRef=\"#other_domain\"");
    with_fixture(wrong_domain.as_bytes(), |fixture, taxonomy| {
        let draft = fixture.draft(true, RoundingMode::Exact);
        assert!(matches!(export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal), Err(StampXbrlError::Binding(_))));
    });
    with_fixture(SCHEMA, |fixture, taxonomy| {
        let original = hex(fixture.map.package_sha256().unwrap());
        fixture.remap(fixture.map_text.replace(&original, &hex([9; 32])));
        let draft = fixture.draft(true, RoundingMode::Exact);
        assert!(matches!(export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal), Err(StampXbrlError::Binding(_))));
    });
}

#[test]
fn real_decoder_rejects_a_number_outside_the_declared_integer_value_space() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        fixture.input.observations.iter_mut().find(|value| value.concept_id == "station_hp").unwrap().value = Form2Value::Quantity(r(256, 1));
        let draft = fixture.draft(true, RoundingMode::Exact);
        assert!(serialize_form2_gym_xbrl(&draft, &fixture.map, Audience::Internal).is_ok());
        assert!(matches!(export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal), Err(StampXbrlError::Decode(_))));
    });
}

#[test]
fn public_or_non_gym_exports_and_stripped_or_modified_drafts_refuse() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        let draft = fixture.draft(false, RoundingMode::Exact);
        assert_eq!(serialize_form2_gym_xbrl(&draft, &fixture.map, Audience::Public).unwrap_err().refusal_code(), Some(301));
        let mut changed = draft.clone();
        changed.form2.as_mut().unwrap().lines[0].rendered_value = "999".into();
        assert!(export_form2_gym_xbrl(&changed, &fixture.map, taxonomy, Audience::Internal).is_err());
        let mut stripped = draft.clone();
        stripped.watermark.clear();
        for page in &mut stripped.pages { page.watermark.clear(); }
        redigest(&mut stripped);
        assert!(serialize_form2_gym_xbrl(&stripped, &fixture.map, Audience::Internal).is_err());
        fixture.input.world = WorldId::parse("shp.exportfixture").unwrap();
        for observation in &mut fixture.input.observations { observation.source.world = fixture.input.world.clone(); }
        let shadow = fixture.draft(false, RoundingMode::Exact);
        assert_eq!(serialize_form2_gym_xbrl(&shadow, &fixture.map, Audience::Internal).unwrap_err().refusal_code(), Some(301));
    });
}

#[test]
fn exported_bytes_are_deterministic_under_source_and_station_permutations() {
    with_fixture(SCHEMA, |fixture, taxonomy| {
        let draft = fixture.draft(true, RoundingMode::Exact);
        let original = export_form2_gym_xbrl(&draft, &fixture.map, taxonomy, Audience::Internal).unwrap();
        fixture.input.observations.reverse(); fixture.input.stations.reverse();
        let reordered = fixture.draft(true, RoundingMode::Exact);
        let next = export_form2_gym_xbrl(&reordered, &fixture.map, taxonomy, Audience::Internal).unwrap();
        assert_eq!(original, next);
        assert_ne!(original.instance().draft_digest(), Digest::from_bytes([0; 32]));
    });
}
