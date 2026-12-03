//! Synthetic map-contract regressions, not qualified FERC taxonomy mappings.
use fpline_claim::FilingForm;
use fpline_filing::mapping::{ConceptMap, DimensionMatch, MappingErrorKind, MemberRole, ValueTransform};
use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;

fn header() -> String {
    format!(r#"schema_version = 1
id = "synthetic-map"
package_id = "synthetic-package"
taxonomy_version = "2025"
entrypoint = "https://example.invalid/taxonomy.xsd"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
"#, "ab".repeat(32), "cd".repeat(32))
}
fn row(id: &str, line: &str) -> String {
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
concept = "{{urn:synthetic}}Receipts"
declared_type = "{{http://www.xbrl.org/2003/instance}}decimalItemType"
transform = "decimal"
unit = {{ measures = ["{{urn:synthetic}}Dth"], output = "Dth", basis = "BTU-IT" }}
dimensions = []
authority = "synthetic:test-spec"
"#)
}
fn load(rows: &str) -> Result<ConceptMap, fpline_filing::mapping::MappingError> {
    let text = header() + rows;
    ConceptMap::load(&text, sha256_bytes(text.as_bytes()))
}
#[test]
fn exact_map_identity_and_shared_coordinate() {
    let text = header() + &row("receipts", "16");
    let map = ConceptMap::load(&text, sha256_bytes(text.as_bytes())).unwrap();
    assert_eq!(map.sha256(), sha256_bytes(text.as_bytes()));
    assert_eq!(map.pin().version, "2025");
    assert_eq!(map.pin().package_sha256, [0xab; 32]);
    assert_eq!(map.rule("receipts").unwrap().address().form, FilingForm::Form2);
    assert_eq!(map.rule("receipts").unwrap().address().line, "16");
    assert_eq!(map.rule("receipts").unwrap().transform(), Some(ValueTransform::Decimal));
    assert!(map.applies_on(CivilDate::new(2025, 12, 31).unwrap()));
    assert!(!map.applies_on(CivilDate::new(2026, 1, 1).unwrap()));
}
#[test]
fn changed_bytes_refuse_even_when_only_comment_changes() {
    let text = header() + &row("receipts", "16");
    let changed = text.clone() + "# changed bytes\n";
    let error = ConceptMap::load(&changed, sha256_bytes(text.as_bytes())).unwrap_err();
    assert_eq!(error.kind, MappingErrorKind::DigestMismatch);
    assert_eq!(error.refusal_code(), 242);
}
#[test]
fn unknown_fields_and_wrong_types_are_not_ignored() {
    let a = row("receipts", "16") + "guess_scale = 1000\n";
    assert_eq!(load(&a).unwrap_err().kind, MappingErrorKind::UnknownField);
    let b = row("receipts", "16").replace("required = true", "required = \"true\"");
    assert_eq!(load(&b).unwrap_err().kind, MappingErrorKind::WrongType);
}
#[test]
fn duplicate_coordinates_and_duplicate_ids_refuse() {
    let a = row("receipts", "16") + &row("another-id", "16");
    assert_eq!(load(&a).unwrap_err().kind, MappingErrorKind::DuplicateIdentity);
    let b = row("receipts", "16") + &row("receipts", "30");
    assert_eq!(load(&b).unwrap_err().kind, MappingErrorKind::DuplicateIdentity);
}
#[test]
fn one_source_cell_cannot_silently_populate_two_lines() {
    let rows = row("receipts", "16") + &row("deliveries", "30");
    assert_eq!(load(&rows).unwrap_err().kind, MappingErrorKind::DuplicateIdentity);
}
#[test]
fn current_and_prior_are_explicit_separate_periods() {
    let prior = row("prior-receipts", "16").replace("column = \"current\"", "column = \"prior\"")
        .replace("period = \"current\"", "period = \"prior\"");
    let map = load(&(row("receipts", "16") + &prior)).unwrap();
    assert_eq!(map.rules().len(), 2);
    assert_eq!(map.rule("prior-receipts").unwrap().period(), "prior");
}
#[test]
fn typed_members_and_totals_require_disjoint_full_text_selectors() {
    let member = row("stations", "stations").replace("dimensions = []", r#"dimensions = [{ axis = "{urn:synthetic}StationAxis", container = "segment", domain = "{urn:synthetic}Station", exclude_texts = ["Total"] }]
role = "member""#);
    let total = row("total", "total").replace("dimensions = []", r#"dimensions = [{ axis = "{urn:synthetic}StationAxis", container = "segment", domain = "{urn:synthetic}Station", text = "Total" }]
role = "total""#);
    let map = load(&(member.clone() + &total)).unwrap();
    assert_eq!(map.rule("stations").unwrap().role(), MemberRole::Member);
    assert_eq!(map.rule("total").unwrap().role(), MemberRole::Total);
    let DimensionMatch::Typed { excluded_texts, .. } = &map.rule("stations").unwrap().dimensions()[0].value else { panic!("typed predicate") };
    assert!(excluded_texts.contains("Total"));
    let overlapping = member.replace("exclude_texts = [\"Total\"]", "exclude_texts = []") + &total;
    assert_eq!(load(&overlapping).unwrap_err().kind, MappingErrorKind::DuplicateIdentity);
}
#[test]
fn undeclared_currency_or_basis_cannot_be_inferred() {
    let no_basis = row("receipts", "16").replace(", basis = \"BTU-IT\"", "");
    assert!(load(&no_basis).is_err());
    let both = row("receipts", "16").replace("basis = \"BTU-IT\"", "basis = \"BTU-IT\", currency = \"USD\"");
    assert!(load(&both).is_err());
    let wrong_currency = row("receipts", "16").replace("basis = \"BTU-IT\"", "currency = \"USD\"");
    assert!(load(&wrong_currency).is_err());
}
#[test]
fn duration_mapping_explicitly_has_no_source_unit_and_outputs_hours() {
    let duration = row("hours", "hours").replace("transform = \"decimal\"", "transform = \"duration_hours\"")
        .replace(r#"unit = { measures = ["{urn:synthetic}Dth"], output = "Dth", basis = "BTU-IT" }"#, r#"unit = { measures = [], output = "h" }"#);
    let map = load(&duration).unwrap();
    assert_eq!(map.rule("hours").unwrap().unit().unwrap().unit, "h");
    assert!(load(&duration.replace("output = \"h\"", "output = \"MW\"")).is_err());
}
#[test]
fn unasked_cells_have_no_fabricated_source_selector() {
    let not_collected = r#"
[[concepts]]
id = "not-collected"
form = "2"
page = "508"
line = "available-horsepower"
column = "current"
period = "current"
required = false
collected = false
authority = "synthetic:test-spec"
"#;
    let map = load(not_collected).unwrap();
    assert!(!map.rules()[0].collected());
    assert!(load(&not_collected.replace("required = false", "required = true")).is_err());
    assert!(load(&(not_collected.to_owned() + "concept = \"{urn:synthetic}Guessed\"\n")).is_err());
}
#[test]
fn qnames_never_resolve_by_display_prefix_or_local_name() {
    for invalid in ["Receipts", "ferc:Receipts", "{}Receipts", "{urn:synthetic}bad:name"] {
        let text = row("receipts", "16").replace("{urn:synthetic}Receipts", invalid);
        assert!(load(&text).is_err(), "{invalid}");
    }
}
#[test]
fn effective_interval_and_mapping_version_fail_closed() {
    let text = (header() + &row("receipts", "16")).replace("schema_version = 1", "schema_version = 2");
    assert!(ConceptMap::load(&text, sha256_bytes(text.as_bytes())).is_err());
    let text = (header() + &row("receipts", "16")).replace("effective_to = \"2026-01-01\"", "effective_to = \"2025-01-01\"");
    assert!(ConceptMap::load(&text, sha256_bytes(text.as_bytes())).is_err());
}
#[test]
fn unexpected_dimension_fields_or_duplicate_axes_refuse() {
    let dim = r#"{ axis = "{urn:synthetic}Axis", container = "segment", member = "{urn:synthetic}Total" }"#;
    let text = row("receipts", "16").replace("dimensions = []", &format!("dimensions = [{dim}, {dim}]"));
    assert!(load(&text).is_err());
    let text = row("receipts", "16").replace("dimensions = []", r#"dimensions = [{ axis = "{urn:synthetic}Axis", container = "segment", member = "{urn:synthetic}Total", guessed = true }]"#);
    assert!(load(&text).is_err());
}
