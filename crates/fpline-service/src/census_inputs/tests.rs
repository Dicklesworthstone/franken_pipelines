use super::*;
use fpline_core::Digest;

const SNAPSHOT: &str = r#"{
    "schema":"fpline.page520.snapshot/1","cut_unix_secs":1800000000,"minutes_east_of_utc":-300,
    "basis":{"id":"BTU-IT","unit":"Dth","btu":"it","joules_per_btu":{"numerator":"52752792631","denominator":"50000000"},
             "source":{"reference":"fixture energy basis","digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},
    "extraction":{"parser":"ferc-form2","parser_version":"v1"},
    "system_axis":["urn:ferc","SystemAxis"],"members":[{"raw":{"typed":"North-RAW"},"canonical":{"typed":"north"}}],"totals":[],
    "concepts":{"16":["urn:ferc","Received"],"30":["urn:ferc","Delivered"],"32":["urn:ferc","Lauf"],"34":["urn:ferc","Total"]},
    "calculation_role":"urn:page520","locators":{"16":"f.xsd#ferc_Received","30":"f.xsd#ferc_Delivered","32":"f.xsd#ferc_Lauf","34":"f.xsd#ferc_Total"},
    "roster":[{"cid":"C001","year":2023,"system":{"typed":"north"},"filing_id":"filing-1","published_unix_secs":1740000000,
               "source_sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
               "lines":["ff_receipts",null,"ff_lauf","ff_total"]}]
}"#;

const LINKBASE: &str = r#"<l:linkbase xmlns:l="http://www.xbrl.org/2003/linkbase" xmlns:x="http://www.w3.org/1999/xlink">
 <l:calculationLink x:type="extended" x:role="urn:page520">
 <l:loc x:type="locator" x:label="r" x:href="f.xsd#ferc_Received"/>
 <l:loc x:type="locator" x:label="d" x:href="f.xsd#ferc_Delivered"/>
 <l:loc x:type="locator" x:label="l" x:href="f.xsd#ferc_Lauf"/>
 <l:loc x:type="locator" x:label="t" x:href="f.xsd#ferc_Total"/>
 <l:calculationArc x:type="arc" x:arcrole="http://www.xbrl.org/2003/arcrole/summation-item" x:from="t" x:to="d" weight="1.000"/>
 <l:calculationArc x:type="arc" x:arcrole="http://www.xbrl.org/2003/arcrole/summation-item" x:from="t" x:to="l" weight="1"/>
 </l:calculationLink></l:linkbase>"#;

const TOLERANCE: &str = r#"{"schema":"fpline.page520.tolerance/1","unit":"Dth","absolute":1,"relative_ppm":1,"relative_to":"receipts_16"}"#;
const ROW: &str = r#"{"cid":"C001","year":2023,"system":{"typed":"north"},"filing_id":"filing-1",
    "published_unix_secs":1740000000,"source_sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    "receipts_state":"positive","presence":[false,true,true],"filed_arithmetic":null,
    "complete_receipts":null,"zero_fill_receipts":false}"#;

fn pin(bytes: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes.as_bytes())).to_hex()).unwrap()
}

fn captures(snapshot: &str, xml: &str, tolerance: &str, rows: &str) -> (CensusPins, String) {
    let pins = CensusPins { snapshot: pin(snapshot), linkbase: pin(xml), tolerance_row: pin(tolerance) };
    let oracle = format!(r#"{{"schema":"fpline.page520.oracle/1","snapshot_sha256":"{}","linkbase_sha256":"{}",
        "tolerance_sha256":"{}","cut_unix_secs":1800000000,"rows":[{}]}}"#,
        pins.snapshot.to_hex(), pins.linkbase.to_hex(), pins.tolerance_row.to_hex(), rows);
    (pins, oracle)
}

fn parse(snapshot: &str, xml: &str, tolerance: &str, rows: &str) -> Result<CensusDocuments, &'static str> {
    let (pins, oracle) = captures(snapshot, xml, tolerance, rows);
    decode(snapshot.as_bytes(), xml.as_bytes(), tolerance.as_bytes(), oracle.as_bytes(), pins, pin(&oracle))
}

#[test]
fn raw_capture_and_independent_manifest_retain_filing_vintage_absence_and_expected_membership() {
    let docs = parse(SNAPSHOT, LINKBASE, TOLERANCE, ROW).unwrap();
    let filing = &docs.roster[0];
    assert_eq!(filing.lines[1], None);
    assert_eq!(filing.lines[2], Some(FilingFactId::parse("ff_lauf").unwrap()));
    let expected = &docs.panel.rows[&filing.key];
    assert_eq!(expected.filing_id, filing.filing_id);
    assert_eq!(expected.source, filing.source);
    assert_eq!(expected.present_30_32_34, (false, true, true));
    assert_eq!(expected.zero_fill_receipts, Some(false));
    // An independently changed answer is kept for the numerical comparison.
    let other = parse(SNAPSHOT, LINKBASE, TOLERANCE, &ROW.replace("receipts\":false", "receipts\":true")).unwrap();
    assert_eq!(other.panel.rows[&filing.key].zero_fill_receipts, Some(true));
    assert_ne!(docs.panel.manifest, other.panel.manifest);
}

#[test]
fn signed_but_inconsistent_inputs_and_ambiguous_rosters_refuse() {
    for xml in [
        LINKBASE.replace("weight=\"1.000\"", "weight=\"-1\""),
        LINKBASE.replace("x:to=\"d\"", "x:to=\"r\""),
        LINKBASE.replace("x:from=\"t\"", "x:from=\"r\""),
        LINKBASE.replace("weight=\"1\"", "use=\"prohibited\" weight=\"1\""),
        LINKBASE.replace("urn:page520", "urn:unrelated"),
        LINKBASE.replace("f.xsd#ferc_Lauf", "other.xsd#ferc_Lauf"),
    ] {
        assert!(parse(SNAPSHOT, &xml, TOLERANCE, ROW).is_err());
    }
    for snapshot in [
        SNAPSHOT.replace("\"year\":2023", "\"year\":2026"),
        SNAPSHOT.replace("ff_lauf", "ff_receipts"),
        SNAPSHOT.replace("\"minutes_east_of_utc\":-300", "\"minutes_east_of_utc\":999"),
        SNAPSHOT.replace("\"Total\"]", "\"Delivered\"]"),
        SNAPSHOT.replace("\"system\":{\"typed\":\"north\"}", "\"system\":{\"typed\":\"orphan\"}"),
    ] {
        assert!(parse(&snapshot, LINKBASE, TOLERANCE, ROW).is_err());
    }
    assert!(parse(SNAPSHOT, LINKBASE, &TOLERANCE.replace("ppm\":1", "ppm\":2"), ROW).is_err());
    assert!(parse(SNAPSHOT, LINKBASE, TOLERANCE, &format!("{ROW},{ROW}")).is_err());
    assert!(parse(SNAPSHOT, LINKBASE, TOLERANCE, "").is_err());
}

#[test]
fn e104_oracle_pins_are_versioned_and_cannot_relabel_the_excluded_retention_element() {
    let (pins, legacy) = captures(SNAPSHOT, LINKBASE, TOLERANCE, ROW);
    let case = format!(r#"{{"cid":"C000118","year":2021,"system":{{"typed":"north"}},
        "filing_id":"filing-1","published_unix_secs":1740000000,"source_sha256":"{}",
        "fuel_used":"ff_{}","lauf_32":"ff_{}","retained_lauf":"ff_{}","expected_dth":"-730000"}}"#,
        "01".repeat(32), "02".repeat(32), "03".repeat(32), "04".repeat(32));
    let oracle = legacy.replace("oracle/1", "oracle/2")
        .replace(r#""rows":"#, &format!(r#""e104":{{"unit":"Dth","cases":[{case}]}},"rows":"#));
    let read = |bytes: &str| decode(SNAPSHOT.as_bytes(), LINKBASE.as_bytes(), TOLERANCE.as_bytes(),
        bytes.as_bytes(), pins, pin(bytes));
    assert!(read(&legacy).unwrap().e104.is_empty());
    let decoded = read(&oracle).unwrap();
    assert_eq!(decoded.e104.len(), 1);
    assert_eq!(decoded.e104[0].expected_dth, -730_000);
    for bad in [
        oracle.replace("oracle/2", "oracle/1"),
        oracle.replace("retained_lauf", "retained_fuel"),
        oracle.replace("-730000", "-730000.0"),
        oracle.replace("Dth", "Mcf"),
        oracle.replace(&"04".repeat(32), &"03".repeat(32)),
        oracle.replace(&case, &format!("{case},{case}")),
    ] { assert!(read(&bad).is_err()); }
}

#[test]
fn each_digest_and_the_independent_oracle_cut_must_match() {
    let (pins, oracle) = captures(SNAPSHOT, LINKBASE, TOLERANCE, ROW);
    let manifest = pin(&oracle);
    let read = |s: &str, x: &str, t: &str, o: &str, m| {
        decode(s.as_bytes(), x.as_bytes(), t.as_bytes(), o.as_bytes(), pins, m)
    };
    assert!(read(&format!("{SNAPSHOT} "), LINKBASE, TOLERANCE, &oracle, manifest).is_err());
    assert!(read(SNAPSHOT, &format!("{LINKBASE} "), TOLERANCE, &oracle, manifest).is_err());
    assert!(read(SNAPSHOT, LINKBASE, &format!("{TOLERANCE} "), &oracle, manifest).is_err());
    assert!(read(SNAPSHOT, LINKBASE, TOLERANCE, &format!("{oracle} "), manifest).is_err());
    for mismatch in [
        oracle.replace(&pins.snapshot.to_hex(), &"cc".repeat(32)),
        oracle.replace("1800000000", "1799999999"),
    ] {
        assert!(read(SNAPSHOT, LINKBASE, TOLERANCE, &mismatch, pin(&mismatch)).is_err());
    }
}

#[test]
fn one_filing_can_pin_its_extractor_version_across_multiple_reporting_members() {
    let override_pin = r#""extraction":{"parser":"ferc-form2","parser_version":"historical-mapping"},"lines""#;
    let snapshot = SNAPSHOT.replace(r#""lines""#, override_pin);
    let decoded = parse(&snapshot, LINKBASE, TOLERANCE, ROW).unwrap();
    assert_eq!(decoded.extraction.parser_version.as_str(), "v1");
    assert_eq!(decoded.roster[0].extraction.as_ref().unwrap().parser_version.as_str(), "historical-mapping");
    let mut snapshot = json::parse(snapshot.as_bytes()).unwrap();
    let JsonValue::Object(fields) = &mut snapshot else { panic!("snapshot fields"); };
    let JsonValue::Array(members) = fields.get_mut("members").unwrap() else { panic!("member rows"); };
    members.push(json::parse(br#"{"raw":{"typed":"south"},"canonical":{"typed":"south"}}"#).unwrap());
    let JsonValue::Array(roster) = fields.get_mut("roster").unwrap() else { panic!("filing rows"); };
    let mut second = roster[0].clone();
    let JsonValue::Object(fields) = &mut second else { panic!("filing fields"); };
    fields.insert("system".into(), json::parse(br#"{"typed":"south"}"#).unwrap());
    fields.insert("lines".into(), JsonValue::Array(vec![JsonValue::Null; 4]));
    fields.remove("extraction");
    roster.push(second);
    // Two declarations for the same original filing cannot disagree on its extractor.
    let snapshot = String::from_utf8(json::encode(&snapshot).unwrap()).unwrap();
    assert!(parse(&snapshot, LINKBASE, TOLERANCE, ROW).is_err());
}

const RELEASE: &str = r#"{"id":"release-a","schema_ref":"https://example.invalid/a/form2.xsd",
    "system_axis":["urn:ferc:a","OperatingSystem"],
    "members":[{"raw":{"typed":"Legacy North"},"canonical":{"typed":"north"}}],
    "concepts":{"16":["urn:ferc:a","Receipts"],"30":["urn:ferc:a","Deliveries"],
                "32":["urn:ferc:a","UnaccountedFor"],"34":["urn:ferc:a","FiledTotal"]}}"#;

fn versioned(releases: &str) -> String {
    SNAPSHOT.replace("snapshot/1", "snapshot/2")
        .replace(r#""roster":["#, &format!(r#""releases":[{releases}],"roster":["#))
        .replace(r#""lines":["#, r#""release":"release-a","lines":["#)
}

#[test]
fn versioned_roster_maps_original_names_to_the_canonical_2025_network() {
    let second_release = RELEASE.replace("release-a", "release-b").replace("/a/", "/b/")
        .replace("urn:ferc:a", "urn:ferc:b");
    let snapshot = versioned(&format!("{RELEASE},{second_release}"));
    let docs = parse(&snapshot, LINKBASE, TOLERANCE, ROW).unwrap();
    assert_eq!(docs.roster[0].release.as_deref(), Some("release-a"));
    assert_eq!(docs.releases.len(), 2);
    assert_eq!(docs.concepts.lauf_32.namespace, "urn:ferc");
    let release = &docs.releases["release-a"];
    assert_eq!(release.schema_ref, "https://example.invalid/a/form2.xsd");
    assert_eq!(release.taxonomy.concepts.lauf_32.local_name, "UnaccountedFor");
    assert_eq!(release.taxonomy.system_axis.namespace, "urn:ferc:a");
    let old_member = FilingDimensionValue::Typed("Legacy North".into());
    assert_eq!(release.taxonomy.members.get(&old_member), Some(&docs.roster[0].key.system));

    for invalid in [
        versioned(""),
        snapshot.replace("snapshot/2", "snapshot/1"),
        snapshot.replace(r#""release":"release-a","#, ""),
        snapshot.replace(r#""release":"release-a""#, r#""release":"unknown""#),
        snapshot.replace("release-b", "release-a"),
        snapshot.replace("/b/form2.xsd", "/a/form2.xsd"),
        snapshot.replace(r#""Legacy North"},"canonical":{"typed":"north""#,
            r#""Legacy North"},"canonical":{"typed":"unknown""#),
        snapshot.replace(r#""urn:ferc:a","Deliveries""#, r#""urn:ferc:a","Receipts""#),
    ] {
        assert!(parse(&invalid, LINKBASE, TOLERANCE, ROW).is_err());
    }
}

#[test]
fn a_retained_original_cannot_be_assigned_two_taxonomy_releases() {
    let second_release = RELEASE.replace("release-a", "release-b").replace("/a/", "/b/");
    let snapshot = versioned(&format!("{RELEASE},{second_release}"));
    let mut document = json::parse(snapshot.as_bytes()).unwrap();
    let JsonValue::Object(fields) = &mut document else { panic!("expected snapshot"); };
    let JsonValue::Array(roster) = fields.get_mut("roster").unwrap() else { panic!("expected roster"); };
    let mut second = roster[0].clone();
    let JsonValue::Object(fields) = &mut second else { panic!("expected filing"); };
    fields.insert("year".into(), JsonValue::Number("2022".into()));
    fields.insert("release".into(), JsonValue::string("release-b"));
    fields.insert("lines".into(), JsonValue::Array(vec![JsonValue::Null; 4]));
    roster.push(second);
    let snapshot = String::from_utf8(json::encode(&document).unwrap()).unwrap();
    assert!(parse(&snapshot, LINKBASE, TOLERANCE, ROW).is_err());
}
