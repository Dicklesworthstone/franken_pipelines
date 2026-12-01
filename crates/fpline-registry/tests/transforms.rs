use fpline_registry::{ErrorKind, Registry, RegistryKind, Rows};
use std::ffi::OsString;

const MANIFEST: &str = include_str!("../../../registries/transforms.toml");
// Independently rendered from the explicit BD-032 records and hashed with the
// existing std-only Python BLAKE3 implementation, not this candidate loader.
const DIGEST: &str = "cf1a340c94927143b3239a738b0b56a841830627b706943d26cab8eaed0d4528";
const FIELDS: &[&str] = &[
    "support_mapping", "required_input_roles", "coverage_rule", "validity_rule",
    "dimensional_contract", "uncertainty_dependence",
];

fn mutation(row_index: usize, field: &str, replacement: Option<&str>) -> String {
    let mut output = String::new();
    let mut row = 0;
    let mut matched = false;
    for line in MANIFEST.lines() {
        if line == "[[transforms]]" { row += 1; }
        if row == row_index + 1 && line.starts_with(&format!("{field} = ")) {
            matched = true;
            if let Some(value) = replacement { output.push_str(&format!("{field} = {value}\n")); }
        } else {
            output.push_str(line);
            output.push('\n');
        }
    }
    assert!(matched);
    output
}

#[test]
fn transform_family_loads_canonical_golden_and_checker_uses_same_reader() {
    let registry = Registry::load("transforms", MANIFEST).unwrap();
    assert_eq!(registry.kind(), RegistryKind::Transforms);
    assert_eq!(registry.canonical_toml(), MANIFEST);
    assert_eq!(registry.digest().to_hex(), DIGEST);
    let Rows::Transforms(rows) = registry.rows() else { panic!("wrong family") };
    assert_eq!(rows.len(), 6);
    for row in rows {
        assert_eq!(row.id, format!("transform.{}", row.operator.as_str()));
        assert_eq!(row.spec_ref, "spec:BD-032");
        assert!(!row.required_input_roles.is_empty());
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../registries/transforms.toml");
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(fpline_registry::run_cli(&[path.into_os_string(), OsString::from("--digest")], &mut out, &mut err), 0);
    assert_eq!(String::from_utf8(out).unwrap(), format!("{DIGEST}\n"));
    assert!(err.is_empty());
}

#[test]
fn all_six_contract_fields_required_in_all_six_operators() {
    for row in 0..6 {
        for field in FIELDS {
            let err = Registry::load("transforms", &mutation(row, field, None)).unwrap_err();
            assert_eq!(err.field, *field, "row {row}: {err}");
            assert_eq!(err.kind, ErrorKind::MissingField);
            assert!(err.row.starts_with("transform."));
            let wrong = if *field == "required_input_roles" { "[\"wrong\"]" } else { "\"wrong\"" };
            let err = Registry::load("transforms", &mutation(row, field, Some(wrong))).unwrap_err();
            assert_eq!(err.field, *field);
            assert_eq!(err.kind, ErrorKind::InvalidValue);
        }
    }
}

#[test]
fn transform_canonicalization_is_order_invariant_without_relaxing_rules() {
    let baseline = Registry::load("transforms", MANIFEST).unwrap();
    let reversed_roles = MANIFEST.replace("[\"flow\", \"heating_value\"]", "[\"heating_value\", \"flow\"]");
    assert_eq!(Registry::load("transforms", &reversed_roles).unwrap(), baseline);
    for bad in [
        MANIFEST.replace("[\"series\"]", "[\"series\", \"series\"]"),
        MANIFEST.replacen("spec_ref = \"spec:BD-032\"", "spec_ref = \"spec:BD-032\"\nqualified = true", 1),
        MANIFEST.replacen("support_mapping = \"union\"", "support_mapping = \"intersection\"", 1),
        MANIFEST.replace("transform.pointwise", "transform.arbitrary"),
        MANIFEST.rsplit_once("\n[[transforms]]\n").unwrap().0.into(),
        "registry = \"transforms\"\nschema_version = 1\nepoch = 1\ntransforms = []\n".into(),
    ] {
        assert!(Registry::load("transforms", &bad).is_err());
    }
}
