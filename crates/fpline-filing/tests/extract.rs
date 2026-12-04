//! Synthetic source-to-schedule regressions. These are not BD-285 official oracles.
use fpline_claim::FilingForm;
use fpline_filing::extract::{CellStatus, ExtractionBatch, ExtractionError, ExtractionIssueKind, ExtractionLimits, ExtractionRequest, MappedValue, UnmappedReason, extract_xbrl, extract_xbrl_with_limits};
use fpline_filing::lexical::{DateSupport, Decimal};
use fpline_filing::mapping::{ConceptMap, MemberRole};
use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256};
use fpline_xbrl::xbrl::{ContextMember, DuplicateStatus, PeriodDate, PeriodDateKind, XbrlPeriod};
use std::collections::BTreeMap;

const ENTRY: &str = "https://example.invalid/synthetic.xsd";
const SCHEMA: &[u8] = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:t="urn:synthetic" targetNamespace="urn:synthetic">
<xs:element name="Receipts" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Deliveries" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Loss" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Total" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Revenue" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Cos" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Barrels" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="BarrelMiles" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Hours" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="PeakDate" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Note" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Custom" type="t:CustomDecimal" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="StationAxis" type="xs:string"/>
<xs:element name="Station" type="xs:string"/>
<xs:element name="ScopeAxis" type="xs:string"/>
<xs:element name="TotalMember" type="xs:string"/>
</xs:schema>"#;
fn with_taxonomy<T>(f: impl FnOnce(&TaxonomySet<'_>) -> T) -> T {
    let resources = [PinnedResource { uri: ENTRY, bytes: SCHEMA, sha256: sha256_bytes(SCHEMA) }];
    let mut package = PinnedTaxonomyPackage { package_id: "synthetic-package", version: "2025", entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32] };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
    f(&taxonomy)
}
fn hex(d: [u8; 32]) -> String { d.iter().map(|b| format!("{b:02x}")).collect() }
fn map_text(taxonomy: &TaxonomySet<'_>, rows: &str) -> String {
    let pin = taxonomy.resolve(ENTRY).unwrap();
    format!(r#"schema_version = 1
id = "synthetic-map"
package_id = "synthetic-package"
taxonomy_version = "2025"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
{rows}"#, hex(pin.package_sha256), hex(pin.entrypoint_sha256))
}
fn map(taxonomy: &TaxonomySet<'_>, rows: &str) -> ConceptMap {
    let text = map_text(taxonomy, rows);
    ConceptMap::load(&text, sha256_bytes(text.as_bytes())).unwrap()
}
fn row(id: &str, concept: &str, line: &str) -> String {
    format!(r#"
[[concepts]]
id = "{id}"
form = "2"
page = "520"
line = "{line}"
column = "current"
period = "current"
required = true
collected = true
concept = "{{urn:synthetic}}{concept}"
declared_type = "{{http://www.xbrl.org/2003/instance}}decimalItemType"
transform = "decimal"
unit = {{ measures = ["{{urn:synthetic}}Dth"], output = "Dth", basis = "BTU-IT" }}
dimensions = []
authority = "synthetic:test-spec"
"#)
}
fn text_row(id: &str, concept: &str, line: &str, transform: &str) -> String {
    row(id, concept, line).replace("decimalItemType", "stringItemType")
        .replace("transform = \"decimal\"", &format!("transform = \"{transform}\""))
        .replace("unit = { measures = [\"{urn:synthetic}Dth\"], output = \"Dth\", basis = \"BTU-IT\" }\n", "")
}
fn period(year: i32) -> XbrlPeriod {
    XbrlPeriod::Duration {
        start: PeriodDate { lexical: format!("{year}-01-01"), kind: PeriodDateKind::Date },
        end: PeriodDate { lexical: format!("{year}-12-31"), kind: PeriodDateKind::Date },
    }
}
fn request() -> ExtractionRequest {
    ExtractionRequest { form: FilingForm::Form2, entity_scheme: "urn:synthetic:entity".into(), entity_identifier: "C001060".into(), effective_on: CivilDate::new(2025, 7, 1).unwrap(), periods: BTreeMap::from([("current".into(), period(2025)), ("prior".into(), period(2024))]) }
}
fn context(id: &str, year: i32, segment: &str, scenario: &str) -> String {
    format!(r#"<xbrli:context id="{id}"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:entity">C001060</xbrli:identifier>{segment}</xbrli:entity><xbrli:period><xbrli:startDate>{year}-01-01</xbrli:startDate><xbrli:endDate>{year}-12-31</xbrli:endDate></xbrli:period>{scenario}</xbrli:context>"#)
}
fn wrap(body: &str) -> String {
    format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xbrldi="http://xbrl.org/2006/xbrldi" xmlns:iso="http://www.xbrl.org/2003/iso4217" xmlns:t="urn:synthetic"><link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>{body}</xbrli:xbrl>"#)
}
fn units() -> &'static str {
    r#"<xbrli:unit id="dth"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit><xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit><xbrli:unit id="barrels"><xbrli:measure>t:Barrel</xbrli:measure></xbrli:unit><xbrli:unit id="barrel-miles"><xbrli:measure>t:BarrelMile</xbrli:measure></xbrli:unit>"#
}
fn source(facts: &str) -> String { wrap(&format!("{}{}{facts}", context("c", 2025, "", ""), units())) }
fn amount(concept: &str, context: &str, unit: &str, text: &str) -> String {
    format!(r#"<t:{concept} contextRef="{context}" unitRef="{unit}" decimals="INF">{text}</t:{concept}>"#)
}
fn extract<'a>(source: &'a str, rows: &str) -> ExtractionBatch<'a> {
    with_taxonomy(|taxonomy| extract_xbrl(source.as_bytes(), sha256_bytes(source.as_bytes()), taxonomy, &map(taxonomy, rows), &request()).unwrap())
}
fn decimal(batch: &ExtractionBatch<'_>, id: &str, occurrence: usize) -> Decimal {
    let MappedValue::Decimal(value) = batch.cell(id).unwrap().facts()[occurrence].require_usable().unwrap() else { panic!("expected decimal") };
    *value
}
#[test]
fn values_sign_scale_accuracy_and_exact_source_provenance_survive() {
    let xml = source(&amount("Loss", "c", "dth", "-0012.5000"));
    let batch = extract(&xml, &row("loss", "Loss", "32"));
    assert_eq!(decimal(&batch, "loss", 0), Decimal { mantissa: -125000, scale: 4, source_scale: 4 });
    let source = &batch.document().facts[batch.cell("loss").unwrap().facts()[0].fact_index()];
    assert_eq!(source.raw_lexical_token, "-0012.5000");
    assert_eq!(source.decimals.as_deref(), Some("INF"));
    assert!(batch.document().resolve_locator(&source.locator).unwrap().contains("-0012.5000"));
    assert_eq!(batch.source_sha256(), sha256_bytes(xml.as_bytes()));
    batch.require_complete().unwrap();
}
#[test]
fn missing_blank_nil_zero_and_unasked_are_five_distinct_outcomes() {
    let rows = row("zero", "Receipts", "16") + &row("nil", "Deliveries", "30")
        + &row("absent", "Loss", "32") + &text_row("blank", "Note", "notes", "text")
        + r#"
[[concepts]]
id = "unasked"
form = "2"
page = "508"
line = "available-horsepower"
column = "current"
period = "current"
required = false
collected = false
authority = "synthetic:test-spec"
"#;
    let xml = source(&(amount("Receipts", "c", "dth", "0") + r#"<t:Deliveries contextRef="c" unitRef="dth" xsi:nil="true"/><t:Note contextRef="c">  </t:Note>"#));
    let batch = extract(&xml, &rows);
    assert_eq!(decimal(&batch, "zero", 0).mantissa, 0);
    assert_eq!(batch.cell("nil").unwrap().facts()[0].value(), Some(&MappedValue::Nil));
    assert_eq!(batch.cell("blank").unwrap().facts()[0].value(), Some(&MappedValue::Blank));
    assert_eq!(batch.cell("absent").unwrap().status(), CellStatus::Absent);
    assert_eq!(batch.cell("unasked").unwrap().status(), CellStatus::NotCollected);
    assert_eq!(batch.cell("unasked").unwrap().require_present().unwrap_err().refusal_code, 250);
    assert_eq!(batch.require_complete().unwrap_err().refusal_code, 270);
}
#[test]
fn required_numeric_nil_is_observed_and_admissible_but_never_complete() {
    // Only the nil cell is present, so completeness cannot be failing on a
    // blank or absent neighbour as in the mixed fixture above.
    let rows = row("deliveries", "Deliveries", "16");
    let nil_xml = source(r#"<t:Deliveries contextRef="c" unitRef="dth" xsi:nil="true"/>"#);
    let nil = extract(&nil_xml, &rows);
    let fact = &nil.cell("deliveries").unwrap().facts()[0];
    assert_eq!(fact.value(), Some(&MappedValue::Nil));
    // The observation stays typed Nil for admission; it is not a value for completeness.
    assert_eq!(fact.require_usable().unwrap(), &MappedValue::Nil);
    assert_eq!(nil.require_complete().unwrap_err().refusal_code, 270);
    // The same required cell reported as an explicit zero is complete.
    let zero_xml = source(&amount("Deliveries", "c", "dth", "0"));
    let zero = extract(&zero_xml, &rows);
    zero.require_complete().unwrap();
    assert_eq!(decimal(&zero, "deliveries", 0).mantissa, 0);
}
#[test]
fn duplicates_keep_both_locators_and_refuse_a_winner() {
    let xml = source(&(amount("Receipts", "c", "dth", "10") + &amount("Receipts", "c", "dth", "11")));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    let rows = batch.cell("receipts").unwrap().facts();
    assert_eq!(rows.len(), 2);
    assert_ne!(batch.document().facts[rows[0].fact_index()].locator, batch.document().facts[rows[1].fact_index()].locator);
    assert_eq!(rows[0].issues()[0].kind, ExtractionIssueKind::Duplicate(DuplicateStatus::Conflicting));
    assert_eq!(rows[0].require_usable().unwrap_err().refusal_code, 207);
    assert_eq!(rows[1].require_usable().unwrap_err().refusal_code, 207);
}
#[test]
fn even_identical_duplicates_are_not_silently_deduplicated() {
    let xml = source(&(amount("Receipts", "c", "dth", "10") + &amount("Receipts", "c", "dth", "10")));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    assert_eq!(batch.cell("receipts").unwrap().facts().len(), 2);
    assert_eq!(batch.cell("receipts").unwrap().facts()[0].issues()[0].kind, ExtractionIssueKind::Duplicate(DuplicateStatus::Identical));
    assert_eq!(batch.require_complete().unwrap_err().refusal_code, 207);
}
#[test]
fn prior_year_is_a_separate_pinned_context_not_a_fallback() {
    let rows = row("current", "Receipts", "16") + &row("prior", "Receipts", "16")
        .replace("column = \"current\"", "column = \"prior\"").replace("period = \"current\"", "period = \"prior\"");
    let xml = wrap(&(context("now", 2025, "", "") + &context("old", 2024, "", "") + units()
        + &amount("Receipts", "old", "dth", "41") + &amount("Receipts", "now", "dth", "50")));
    let batch = extract(&xml, &rows);
    assert_eq!(decimal(&batch, "current", 0).mantissa, 50);
    assert_eq!(decimal(&batch, "prior", 0).mantissa, 41);
    let old_only = wrap(&(context("old", 2024, "", "") + units() + &amount("Receipts", "old", "dth", "41")));
    assert_eq!(extract(&old_only, &rows).cell("current").unwrap().status(), CellStatus::Absent);
}
#[test]
fn requested_identity_is_checked_against_the_source() {
    let xml = source(&amount("Receipts", "c", "dth", "1")).replace("C001060", "C999999");
    with_taxonomy(|taxonomy| {
        assert_eq!(extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, &map(taxonomy, &row("receipts", "Receipts", "16")), &request()).unwrap_err(), ExtractionError::IdentityMismatch);
    });
}
#[test]
fn wrong_source_hash_and_taxonomy_package_pin_fail_closed() {
    let xml = source(&amount("Receipts", "c", "dth", "1"));
    with_taxonomy(|taxonomy| {
        let mapping = map(taxonomy, &row("receipts", "Receipts", "16"));
        assert_eq!(extract_xbrl(xml.as_bytes(), [0; 32], taxonomy, &mapping, &request()).unwrap_err().refusal_code(), Some(247));
        let text = map_text(taxonomy, &row("receipts", "Receipts", "16")).replace(&hex(mapping.pin().package_sha256), &"00".repeat(32));
        let bad = ConceptMap::load(&text, sha256_bytes(text.as_bytes())).unwrap();
        assert_eq!(extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, &bad, &request()).unwrap_err().refusal_code(), Some(242));
    });
}
#[test]
fn mapping_expiry_and_type_rename_do_not_fall_back() {
    let xml = source(&amount("Receipts", "c", "dth", "1"));
    with_taxonomy(|taxonomy| {
        let mapping = map(taxonomy, &row("receipts", "Receipts", "16"));
        let mut req = request(); req.effective_on = CivilDate::new(2026, 1, 1).unwrap();
        assert_eq!(extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, &mapping, &req).unwrap_err().refusal_code(), Some(242));
        let changed = map(taxonomy, &row("receipts", "Receipts", "16").replace("decimalItemType", "integerItemType"));
        assert_eq!(extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, &changed, &request()).unwrap_err().refusal_code(), Some(242));
    });
}
#[test]
fn source_unit_mismatch_remains_located_and_unusable() {
    let xml = source(&amount("Receipts", "c", "barrels", "100"));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    let fact = &batch.cell("receipts").unwrap().facts()[0];
    assert_eq!(fact.value(), Some(&MappedValue::Decimal(Decimal { mantissa: 100, scale: 0, source_scale: 0 })));
    assert_eq!(fact.require_usable().unwrap_err().refusal_code, 184);
    assert_eq!(batch.document().facts[fact.fact_index()].unit_ref.as_deref(), Some("barrels"));
}
#[test]
fn full_typed_station_text_and_xml_are_preserved() {
    let segment = r#"<xbrli:segment><xbrldi:typedMember dimension="t:StationAxis"><t:Station>North <t:Site>A &amp; B</t:Site><![CDATA[ / West]]></t:Station></xbrldi:typedMember></xbrli:segment>"#;
    let xml = wrap(&(context("station", 2025, segment, "") + r#"<t:Hours contextRef="station">PT8081H</t:Hours>"#));
    let mapping = text_row("hours", "Hours", "run-hours", "duration_hours")
        .replace("dimensions = []", r#"unit = { measures = [], output = "h" }
dimensions = [{ axis = "{urn:synthetic}StationAxis", container = "segment", domain = "{urn:synthetic}Station", text = "North A & B / West" }]
role = "member""#);
    let batch = extract(&xml, &mapping);
    assert_eq!(batch.cell("hours").unwrap().facts()[0].require_usable().unwrap(), &MappedValue::DurationHours(Decimal { mantissa: 8081, scale: 0, source_scale: 0 }));
    let context = &batch.document().contexts[batch.cell("hours").unwrap().facts()[0].context_index()];
    let ContextMember::Typed { fragment, .. } = &context.segment.as_ref().unwrap().members[0] else { panic!("typed member") };
    assert_eq!(fragment.text, "North A & B / West");
    assert!(fragment.raw_xml.contains("<t:Site>A &amp; B</t:Site>"));
    assert_eq!(batch.document().resolve_locator(&fragment.locator), Some(fragment.raw_xml));
}
#[test]
fn station_totals_are_kept_separately_from_member_rows() {
    let seg = |text: &str| format!(r#"<xbrli:segment><xbrldi:typedMember dimension="t:StationAxis"><t:Station>{text}</t:Station></xbrldi:typedMember></xbrli:segment>"#);
    let xml = wrap(&(context("one", 2025, &seg("Station A"), "") + &context("sum", 2025, &seg("Total"), "") + units()
        + &amount("Receipts", "one", "dth", "7") + &amount("Receipts", "sum", "dth", "7")));
    let member = row("member", "Receipts", "station-fuel").replace("dimensions = []", r#"dimensions = [{ axis = "{urn:synthetic}StationAxis", container = "segment", domain = "{urn:synthetic}Station", exclude_texts = ["Total"] }]
role = "member""#);
    let total = row("total", "Receipts", "total-fuel").replace("dimensions = []", r#"dimensions = [{ axis = "{urn:synthetic}StationAxis", container = "segment", domain = "{urn:synthetic}Station", text = "Total" }]
role = "total""#);
    let batch = extract(&xml, &(member + &total));
    assert_eq!(batch.mapping().rule("member").unwrap().role(), MemberRole::Member);
    assert_eq!(batch.mapping().rule("total").unwrap().role(), MemberRole::Total);
    assert_eq!(batch.cell("member").unwrap().facts().len(), 1);
    assert_eq!(batch.cell("total").unwrap().facts().len(), 1);
}
#[test]
fn peak_date_support_retains_raw_source_and_range() {
    let xml = source(r#"<t:PeakDate contextRef="c">April 30 - May 2, 2021</t:PeakDate>"#);
    let batch = extract(&xml, &text_row("peak-date", "PeakDate", "peak-date", "date_support"));
    assert_eq!(batch.cell("peak-date").unwrap().facts()[0].require_usable().unwrap(), &MappedValue::DateSupport(DateSupport::InclusiveRange { start: CivilDate::new(2021, 4, 30).unwrap(), end: CivilDate::new(2021, 5, 2).unwrap() }));
    assert_eq!(batch.document().facts[0].raw_lexical_token, "April 30 - May 2, 2021");
}
#[test]
fn p520_convention_is_recorded_and_missing_total_is_never_imputed() {
    let rows = row("deliveries", "Deliveries", "30") + &row("loss", "Loss", "32")
        + &(row("total", "Total", "34") + "attributes = { deliveries_include_fuel = \"reported\", convention = \"line34=line30+line32\" }\n");
    let xml = source(&(amount("Deliveries", "c", "dth", "100") + &amount("Loss", "c", "dth", "-3")));
    let batch = extract(&xml, &rows);
    assert_eq!(decimal(&batch, "loss", 0).mantissa, -3);
    assert_eq!(batch.cell("total").unwrap().status(), CellStatus::Absent);
    assert_eq!(batch.mapping().rule("total").unwrap().attributes()["convention"], "line34=line30+line32");
    assert_eq!(batch.require_complete().unwrap_err().refusal_code, 270);
}
#[test]
fn page700_money_barrels_and_barrel_miles_are_distinct_cells() {
    let money = |id: &str, concept: &str, line: &str| row(id, concept, line).replace("decimalItemType", "monetaryItemType")
        .replace("{urn:synthetic}Dth", "{http://www.xbrl.org/2003/iso4217}USD").replace("output = \"Dth\", basis = \"BTU-IT\"", "output = \"USD\", currency = \"USD\"");
    let barrels = row("barrels", "Barrels", "11").replace("{urn:synthetic}Dth", "{urn:synthetic}Barrel").replace("output = \"Dth\", basis = \"BTU-IT\"", "output = \"bbl\", basis = \"BASE-filed-liquid\"");
    let miles = row("barrel-miles", "BarrelMiles", "12").replace("{urn:synthetic}Dth", "{urn:synthetic}BarrelMile").replace("output = \"Dth\", basis = \"BTU-IT\"", "output = \"bbl-mi\", basis = \"BASE-filed-liquid\"");
    let rows = (money("revenue", "Revenue", "10") + &money("cos", "Cos", "9") + &barrels + &miles)
        .replace("page = \"520\"", "page = \"700\"").replace("form = \"2\"", "form = \"6\"");
    let xml = source(&(amount("Revenue", "c", "usd", "110.25") + &amount("Cos", "c", "usd", "100.00")
        + &amount("Barrels", "c", "barrels", "10") + &amount("BarrelMiles", "c", "barrel-miles", "200")));
    let batch = with_taxonomy(|taxonomy| { let mut req = request(); req.form = FilingForm::Form6;
        extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, &map(taxonomy, &rows), &req).unwrap() });
    assert_eq!(decimal(&batch, "revenue", 0).mantissa, 11025);
    assert_eq!(decimal(&batch, "cos", 0).mantissa, 10000);
    assert_eq!(decimal(&batch, "barrels", 0).mantissa, 10);
    assert_eq!(decimal(&batch, "barrel-miles", 0).mantissa, 200);
    batch.require_complete().unwrap();
}
#[test]
fn unmapped_and_out_of_scope_observations_are_explicit_not_dropped() {
    let xml = source(&(amount("Loss", "c", "dth", "1") + &amount("Receipts", "c", "dth", "2")));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    assert_eq!(batch.document().facts.len(), 2);
    assert_eq!(batch.unmapped().len(), 1);
    assert_eq!(batch.unmapped()[0].reason, UnmappedReason::UnmappedConcept);
    assert_eq!(batch.unmapped()[0].refusal_code(), 242);
    let old = wrap(&(context("old", 2024, "", "") + units() + &amount("Receipts", "old", "dth", "2")));
    let batch = extract(&old, &row("receipts", "Receipts", "16"));
    assert_eq!(batch.unmapped()[0].reason, UnmappedReason::OutsideRequestedPeriod);
}
#[test]
fn extra_dimensions_are_not_collapsed_into_an_aggregate() {
    let segment = r#"<xbrli:segment><xbrldi:explicitMember dimension="t:ScopeAxis">t:TotalMember</xbrldi:explicitMember></xbrli:segment>"#;
    let xml = wrap(&(context("dim", 2025, segment, "") + units() + &amount("Receipts", "dim", "dth", "1")));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    assert_eq!(batch.cell("receipts").unwrap().status(), CellStatus::Absent);
    assert_eq!(batch.unmapped()[0].reason, UnmappedReason::OutsideRequestedDimensions);
}
#[test]
fn malformed_duration_is_unavailable_not_zero() {
    let rows = text_row("hours", "Hours", "hours", "duration_hours").replace("dimensions = []", "unit = { measures = [], output = \"h\" }\ndimensions = []");
    let xml = source(r#"<t:Hours contextRef="c">P1M</t:Hours>"#);
    let batch = extract(&xml, &rows);
    assert!(batch.cell("hours").unwrap().facts()[0].value().is_none());
    assert_eq!(batch.cell("hours").unwrap().facts()[0].issues()[0].kind, ExtractionIssueKind::InvalidValue);
}
#[test]
fn equivalent_context_ids_still_form_a_duplicate_group() {
    let xml = wrap(&(context("c1", 2025, "", "") + &context("c2", 2025, "", "") + units()
        + &amount("Receipts", "c1", "dth", "10") + &amount("Receipts", "c2", "dth", "11")));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    assert_eq!(batch.cell("receipts").unwrap().facts().len(), 2);
    assert_eq!(batch.cell("receipts").unwrap().facts()[1].require_usable().unwrap_err().refusal_code, 207);
}
#[test]
fn source_decode_is_repeated_and_compared_without_candidate_goldens() {
    let xml = source(&amount("Receipts", "c", "dth", "10"));
    let rows = row("receipts", "Receipts", "16");
    let first = extract(&xml, &rows); let second = extract(&xml, &rows);
    first.verify_reparse(&second).unwrap();
    let changed = source(&amount("Receipts", "c", "dth", "11"));
    assert_eq!(first.verify_reparse(&extract(&changed, &rows)).unwrap_err().refusal_code, 247);
}
#[test]
fn limits_stop_value_work_before_an_unbounded_mapping_product() {
    let xml = source(&amount("Receipts", "c", "dth", "123"));
    with_taxonomy(|taxonomy| {
        let mapping = map(taxonomy, &row("receipts", "Receipts", "16"));
        for limits in [ExtractionLimits { max_rows: 0, ..ExtractionLimits::default() }, ExtractionLimits { max_comparisons: 0, ..ExtractionLimits::default() }, ExtractionLimits { max_value_bytes: 2, ..ExtractionLimits::default() }, ExtractionLimits { max_retained_value_bytes: 2, ..ExtractionLimits::default() }] {
            assert!(matches!(extract_xbrl_with_limits(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, &mapping, &request(), limits), Err(ExtractionError::ResourceLimit(_))));
        }
    });
}
#[test]
fn custom_datatype_needs_its_exact_pinned_transform_and_blank_stays_blank() {
    let rows = row("custom", "Custom", "custom").replace("{http://www.xbrl.org/2003/instance}decimalItemType", "{urn:synthetic}CustomDecimal");
    let xml = source(&amount("Custom", "c", "dth", "1.200e2"));
    assert_eq!(decimal(&extract(&xml, &rows), "custom", 0), Decimal { mantissa: 1200, scale: 1, source_scale: 1 });
    let blank = source(&amount("Custom", "c", "dth", "  "));
    let batch = extract(&blank, &rows);
    assert_eq!(batch.cell("custom").unwrap().facts()[0].value(), Some(&MappedValue::Blank));
    assert_eq!(batch.cell("custom").unwrap().facts()[0].require_usable().unwrap_err().refusal_code, 270);
}
#[test]
fn numeric_accuracy_is_not_an_amount_multiplier() {
    let xml = source(&amount("Receipts", "c", "dth", "12000")).replace("decimals=\"INF\"", "decimals=\"-3\"");
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    assert_eq!(decimal(&batch, "receipts", 0), Decimal { mantissa: 12000, scale: 0, source_scale: 0 });
    assert_eq!(batch.document().facts[0].decimals.as_deref(), Some("-3"));
}
#[test]
fn different_period_labels_cannot_hide_a_runtime_mapping_collision() {
    let rows = row("current", "Receipts", "16") + &row("prior", "Receipts", "16")
        .replace("column = \"current\"", "column = \"prior\"").replace("period = \"current\"", "period = \"prior\"");
    let xml = source(&amount("Receipts", "c", "dth", "10"));
    with_taxonomy(|taxonomy| {
        let mut req = request(); req.periods.insert("prior".into(), period(2025));
        let batch = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, &map(taxonomy, &rows), &req).unwrap();
        for id in ["current", "prior"] {
            assert_eq!(batch.cell(id).unwrap().facts()[0].issues()[0].kind, ExtractionIssueKind::AmbiguousMapping);
            assert_eq!(batch.cell(id).unwrap().facts()[0].require_usable().unwrap_err().refusal_code, 242);
        }
    });
}
#[test]
fn unsupported_non_dimensional_context_content_remains_an_explicit_gap() {
    let xml = wrap(&(context("c", 2025, "", "<xbrli:scenario><t:Other>reported qualifier</t:Other></xbrli:scenario>") + units() + &amount("Receipts", "c", "dth", "10")));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    assert_eq!(batch.cell("receipts").unwrap().status(), CellStatus::Absent);
    assert_eq!(batch.unmapped()[0].reason, UnmappedReason::UnsupportedContext);
    assert_eq!(batch.document().facts.len(), 1);
}

#[test]
fn numeric_language_variants_cannot_create_two_usable_values_for_one_cell() {
    for second in ["10", "11"] {
        let first = amount("Receipts", "c", "dth", "10").replace("contextRef", "xml:lang=\"en\" contextRef");
        let second = amount("Receipts", "c", "dth", second).replace("contextRef", "xml:lang=\"fr\" contextRef");
        let xml = source(&(first + &second));
        let batch = extract(&xml, &row("receipts", "Receipts", "16"));
        // Language is not a duplicate aspect of numeric facts (BD-053): the decoder
        // groups both observations, and the cell still refuses both with 207.
        let groups = &batch.document().duplicate_groups;
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].fact_indices, vec![0, 1]);
        assert_eq!(groups[0].status, if second == "10" { DuplicateStatus::Identical } else { DuplicateStatus::Conflicting });
        let facts = batch.cell("receipts").unwrap().facts();
        assert_eq!(facts.len(), 2);
        for fact in facts { assert_eq!(fact.require_usable().unwrap_err().refusal_code, 207); }
        assert_ne!(batch.document().facts[facts[0].fact_index()].locator, batch.document().facts[facts[1].fact_index()].locator);
        assert_eq!(batch.document().facts[0].language.as_deref(), Some("en"));
        assert_eq!(batch.document().facts[1].language.as_deref(), Some("fr"));
    }
}

#[test]
fn numeric_scope_collision_ignores_context_id_and_equivalent_unit_id() {
    let xml = wrap(&(context("c1", 2025, "", "") + &context("c2", 2025, "", "") + units()
        + r#"<xbrli:unit id="alias"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit>"#
        + &amount("Receipts", "c1", "dth", "10").replace("contextRef", "xml:lang=\"en\" contextRef")
        + &amount("Receipts", "c2", "alias", "11").replace("contextRef", "xml:lang=\"fr\" contextRef")));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    // Equivalent contexts and units with different fact languages are one decoder
    // duplicate group (BD-053); the mapped cell refuses both observations.
    assert_eq!(batch.document().duplicate_groups.len(), 1);
    assert_eq!(batch.document().duplicate_groups[0].status, DuplicateStatus::Conflicting);
    for fact in batch.cell("receipts").unwrap().facts() {
        assert_eq!(fact.require_usable().unwrap_err().refusal_code, 207);
    }
}

fn station_row() -> String {
    row("stations", "Receipts", "station-fuel").replace("dimensions = []", r#"dimensions = [{ axis = "{urn:synthetic}StationAxis", container = "segment", domain = "{urn:synthetic}Station" }]
role = "member""#)
}
fn station_context(id: &str, domain: &str) -> String {
    context(id, 2025, &format!(r#"<xbrli:segment><xbrldi:typedMember dimension="t:StationAxis">{domain}</xbrldi:typedMember></xbrli:segment>"#), "")
}
fn station_pair(first: &str, second: &str) -> String {
    wrap(&(station_context("one", first) + &station_context("two", second) + units()
        + &amount("Receipts", "one", "dth", "10").replace("contextRef", "xml:lang=\"en\" contextRef")
        + &amount("Receipts", "two", "dth", "11").replace("contextRef", "xml:lang=\"fr\" contextRef")))
}

#[test]
fn equivalent_nested_station_xml_still_conflicts_across_languages() {
    let xml = station_pair(
        r#"<t:Station key="A">North <t:Site>One</t:Site></t:Station>"#,
        r#"<q:Station xmlns:q="urn:synthetic" key="A">Nor<![CDATA[th ]]><!-- split --><q:Site>One</q:Site></q:Station>"#,
    );
    let batch = extract(&xml, &station_row());
    assert_eq!(batch.cell("stations").unwrap().facts().len(), 2);
    for fact in batch.cell("stations").unwrap().facts() {
        assert_eq!(fact.require_usable().unwrap_err().refusal_code, 207);
    }
    let a = batch.document().contexts[0].segment.as_ref().unwrap();
    let b = batch.document().contexts[1].segment.as_ref().unwrap();
    assert_ne!(a.raw_xml, b.raw_xml, "original source XML remains intact");
}

#[test]
fn same_text_with_distinct_station_attributes_or_qname_bindings_does_not_collapse() {
    for (a, b) in [
        (r#"<t:Station key="A">North</t:Station>"#, r#"<t:Station key="B">North</t:Station>"#),
        (r#"<t:Station xmlns:m="urn:station-one">m:North</t:Station>"#, r#"<t:Station xmlns:m="urn:station-two">m:North</t:Station>"#),
        (r#"<t:Station>North</t:Station>"#, r#"<t:Station>South</t:Station>"#),
    ] {
        let xml = station_pair(a, b);
        let batch = extract(&xml, &station_row());
        let facts = batch.cell("stations").unwrap().facts();
        assert_eq!(facts.len(), 2);
        for fact in facts { assert!(fact.require_usable().is_ok(), "distinct full dimensional scope must remain separate"); }
    }
}

#[test]
fn source_unit_mismatch_does_not_alias_the_selected_numeric_scope() {
    let xml = source(&(amount("Receipts", "c", "dth", "10").replace("contextRef", "xml:lang=\"en\" contextRef")
        + &amount("Receipts", "c", "barrels", "11").replace("contextRef", "xml:lang=\"fr\" contextRef")));
    let batch = extract(&xml, &row("receipts", "Receipts", "16"));
    let facts = batch.cell("receipts").unwrap().facts();
    assert!(facts[0].require_usable().is_ok());
    assert_eq!(facts[1].require_usable().unwrap_err().refusal_code, 184);
}

#[test]
fn canonical_scope_work_has_its_own_preallocation_budget() {
    let xml = source(&amount("Receipts", "c", "dth", "10"));
    with_taxonomy(|taxonomy| {
        let mapping = map(taxonomy, &row("receipts", "Receipts", "16"));
        let limits = ExtractionLimits { max_scope_identity_bytes: 0, ..ExtractionLimits::default() };
        assert!(matches!(extract_xbrl_with_limits(xml.as_bytes(), sha256_bytes(xml.as_bytes()), taxonomy, &mapping, &request(), limits), Err(ExtractionError::ResourceLimit(_))));
    });
}
