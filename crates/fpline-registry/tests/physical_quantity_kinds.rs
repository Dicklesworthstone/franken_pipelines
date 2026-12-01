//! Neutral schema acceptance for exact station duration, mechanical power and
//! line mileage. Synthetic citations are not source or operational approval.
use fpline_registry::{BasisDefinition, ErrorKind, Registry, Rows, UnitKind};

const CITATION: &str = r#"{ reference = "SPEC-SYNTHETIC-PHYSICAL-UNITS", locator = "fixture:physical-unit-definition", digest = { algorithm = "sha256", hex = "691b185de65aa938171f1689a4ae223132a554c7dc79390c54dc756073f12323" }, origin = "synthetic" }"#;

fn unit_row(id: &str, kind: &str, numerator: &str, denominator: &str) -> String {
    format!(r#"[[units]]
id = "{id}"
kind = "{kind}"
exact_si = {{ numerator = "{numerator}", denominator = "{denominator}" }}
representation = "scaled_decimal"
target_scale = 3
rounding = "ROUND-HALF-EVEN"
source = {CITATION}
"#)
}
fn units(rows: &str) -> String { format!("registry = \"units\"\nschema_version = 1\nepoch = 1\n{rows}") }
fn basis(id: &str, kind: &str) -> String {
    format!(r#"registry = "bases"
schema_version = 1
epoch = 1
[[bases]]
id = "{id}"
kind = "{kind}"
source = {CITATION}
"#)
}

#[test]
fn six_explicit_units_keep_distinct_kinds_and_exact_si_rationals() {
    let cases = [
        ("h", UnitKind::Duration, "3600", "1"),
        ("s", UnitKind::Duration, "1", "1"),
        // Mechanical horsepower: 550 international ft·lbf/s. No metric or
        // electrical horsepower spelling is treated as this definition.
        ("hp_mechanical", UnitKind::Power, "37284993579113511", "50000000000000"),
        ("W", UnitKind::Power, "1", "1"),
        ("mi", UnitKind::Length, "201168", "125"),
        ("m", UnitKind::Length, "1", "1"),
    ];
    let rows = cases.iter().map(|(id, kind, n, d)| unit_row(id, kind.as_str(), n, d)).collect::<String>();
    let loaded = Registry::load("physical units", &units(&rows)).unwrap();
    let Rows::Units(actual) = loaded.rows() else { panic!("units required") };
    assert_eq!(actual.len(), cases.len());
    for (id, kind, n, d) in cases {
        let row = actual.iter().find(|row| row.id == id).unwrap();
        assert_eq!(row.kind, kind); assert_eq!(row.target_scale, 3);
        assert_eq!(row.exact_si.numerator().to_string(), n);
        assert_eq!(row.exact_si.denominator().to_string(), d);
        assert_eq!(row.source.reference, "SPEC-SYNTHETIC-PHYSICAL-UNITS");
    }
    assert_eq!(Registry::load("replay", loaded.canonical_toml()).unwrap(), loaded);
}

#[test]
fn physical_basis_definitions_are_typed_and_source_bound() {
    for (id, kind, expected) in [
        ("BASE-DURATION-FIXTURE", "duration", BasisDefinition::Duration),
        ("BASE-POWER-FIXTURE", "power", BasisDefinition::Power),
        ("BASE-LENGTH-FIXTURE", "length", BasisDefinition::Length),
    ] {
        let original = basis(id, kind);
        let loaded = Registry::load("physical basis", &original).unwrap();
        let Rows::Bases(rows) = loaded.rows() else { panic!("bases required") };
        assert_eq!(rows.len(), 1); assert_eq!(rows[0].definition, expected);
        assert_eq!(rows[0].id, id);
        assert_eq!(Registry::load("replay", loaded.canonical_toml()).unwrap(), loaded);
        let revised = original.replace("fixture:physical-unit-definition", "fixture:revised-unit-definition");
        assert_ne!(Registry::load("revised", &revised).unwrap().digest(), loaded.digest());
    }
}

#[test]
fn ambiguous_horsepower_and_unregistered_unit_aliases_are_rejected() {
    for (alias, kind) in [("hp", "power"), ("HP", "power"), ("hp_metric", "power"),
        ("horsepower", "power"), ("hours", "duration"), ("mile", "length")] {
        let error = Registry::load("alias", &units(&unit_row(alias, kind, "1", "1"))).unwrap_err();
        assert_eq!(error.field, "id"); assert_eq!(error.kind, ErrorKind::InvalidValue);
    }
}

#[test]
fn physical_unit_kind_scale_and_exact_rational_contracts_fail_closed() {
    for (id, kind) in [("h", "duration"), ("hp_mechanical", "power"), ("mi", "length")] {
        let source = units(&unit_row(id, kind, "1", "1"));
        let wrong_kind = source.replace(&format!("kind = \"{kind}\""), "kind = \"energy\"");
        assert_eq!(Registry::load("wrong kind", &wrong_kind).unwrap_err().field, "kind");
        let wrong_scale = source.replace("target_scale = 3", "target_scale = 9");
        assert_eq!(Registry::load("wrong scale", &wrong_scale).unwrap_err().field, "target_scale");
        let nonpositive = source.replace("numerator = \"1\"", "numerator = \"0\"");
        assert_eq!(Registry::load("zero factor", &nonpositive).unwrap_err().field, "exact_si");
        let nonreduced = source.replace("numerator = \"1\", denominator = \"1\"", "numerator = \"2\", denominator = \"2\"");
        assert!(Registry::load("nonreduced", &nonreduced).unwrap_err().field.ends_with("denominator"));
    }
}

#[test]
fn duration_bases_do_not_smuggle_calendar_or_operational_assumptions() {
    for (kind, field) in [("duration", "gas_day_calendar"), ("power", "available"), ("length", "geodesic_crs")] {
        let source = basis("BASE-PHYSICAL-FIXTURE", kind);
        let changed = source.replace("[[bases]]", &format!("[[bases]]\n{field} = \"unsupported\""));
        let error = Registry::load("extra basis assumption", &changed).unwrap_err();
        assert_eq!(error.kind, ErrorKind::UnknownField); assert_eq!(error.field, field);
        let bad_id = source.replace("BASE-PHYSICAL-FIXTURE", "BTU-OTHER");
        assert_eq!(Registry::load("wrong identity", &bad_id).unwrap_err().field, "id");
    }
}
