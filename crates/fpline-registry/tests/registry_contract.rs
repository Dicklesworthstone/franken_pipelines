use fpline_registry::*;
use std::{ffi::OsString, path::PathBuf};

struct Fixture {
    name: &'static str,
    input: &'static str,
    canonical: &'static str,
    invalid: &'static str,
    rows: usize,
}
const fn fixture_row(
    name: &'static str,
    rows: usize,
    input: &'static str,
    canonical: &'static str,
    invalid: &'static str,
) -> Fixture {
    Fixture { name, input, canonical, invalid, rows }
}
const FIXTURES: &[Fixture] = &[
    fixture_row(
        "units", 13,
        include_str!("../../../fixtures/golden/registry/units/input.toml"),
        include_str!("../../../fixtures/golden/registry/units/canonical.toml"),
        include_str!("../../../fixtures/golden/registry/units/invalid.toml"),
    ),
    fixture_row(
        "bases", 4,
        include_str!("../../../fixtures/golden/registry/bases/input.toml"),
        include_str!("../../../fixtures/golden/registry/bases/canonical.toml"),
        include_str!("../../../fixtures/golden/registry/bases/invalid.toml"),
    ),
    fixture_row(
        "gas_day_calendars", 3,
        include_str!("../../../fixtures/golden/registry/gas_day_calendars/input.toml"),
        include_str!("../../../fixtures/golden/registry/gas_day_calendars/canonical.toml"),
        include_str!("../../../fixtures/golden/registry/gas_day_calendars/invalid.toml"),
    ),
    fixture_row(
        "tolerances", 6,
        include_str!("../../../fixtures/golden/registry/tolerances/input.toml"),
        include_str!("../../../fixtures/golden/registry/tolerances/canonical.toml"),
        include_str!("../../../fixtures/golden/registry/tolerances/invalid.toml"),
    ),
    fixture_row(
        "source_schema", 2,
        include_str!("../../../fixtures/golden/registry/source_schema/input.toml"),
        include_str!("../../../fixtures/golden/registry/source_schema/canonical.toml"),
        include_str!("../../../fixtures/golden/registry/source_schema/invalid.toml"),
    ),
    fixture_row(
        "refusals", 0,
        include_str!("../../../fixtures/golden/registry/refusals/input.toml"),
        include_str!("../../../fixtures/golden/registry/refusals/canonical.toml"),
        include_str!("../../../fixtures/golden/registry/refusals/invalid.toml"),
    ),
    fixture_row(
        "verbs", 0,
        include_str!("../../../fixtures/golden/registry/verbs/input.toml"),
        include_str!("../../../fixtures/golden/registry/verbs/canonical.toml"),
        include_str!("../../../fixtures/golden/registry/verbs/invalid.toml"),
    ),
];
const DIGESTS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/golden/registry/digests.tsv"
));
const REFUSALS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/golden/registry/refusals/nonempty.toml"
));
const VERBS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/golden/registry/verbs/nonempty.toml"
));
const CLASS_EFFECTS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/golden/registry/verbs/class_effects.toml"
));

// Isolate a complete, named plan row so negative mutations cannot accidentally
// change a different verb that happens to use the same effect or surface.
fn verb_case(id: &str) -> String {
    let mut pieces = CLASS_EFFECTS.split("\n[[verbs]]");
    let header = pieces.next().unwrap();
    let identity = format!("id = \"{id}\"\n");
    let row = pieces.find(|row| row.contains(&identity)).unwrap();
    format!("{header}\n[[verbs]]{row}")
}

fn fixture(name: &str) -> &'static Fixture {
    FIXTURES.iter().find(|f| f.name == name).unwrap()
}
fn digest(name: &str) -> &str {
    DIGESTS
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once('\t')?;
            (key == name).then_some(value)
        })
        .unwrap()
}
fn changed(input: &str, from: &str, to: &str) -> String {
    assert!(input.contains(from), "mutation did not match: {from}");
    input.replacen(from, to, 1)
}
fn invalid(name: &str, source: &str, field: &str) -> RegistryError {
    let error = Registry::load(name, source).unwrap_err();
    assert_eq!(error.registry, name);
    assert!(!error.row.is_empty());
    assert!(error.field.contains(field), "{error}");
    assert!(error.to_string().contains(name));
    error
}
fn reverse_rows(source: &str) -> String {
    let mut pieces = source.split("\n[[");
    let mut out = pieces.next().unwrap().to_owned();
    let rows: Vec<_> = pieces.collect();
    for row in rows.into_iter().rev() {
        out.push_str("\n[[");
        out.push_str(row);
    }
    out
}

#[test]
fn seven_pinned_goldens_roundtrip_with_exact_digests() {
    for f in FIXTURES {
        let registry = Registry::load(f.name, f.input).unwrap();
        assert_eq!(registry.kind().as_str(), f.name);
        assert_eq!(registry.schema_version(), 1);
        assert_eq!(registry.epoch(), 1);
        assert_eq!(registry.rows().len(), f.rows);
        assert_eq!(registry.canonical_toml(), f.canonical, "{}", f.name);
        assert_eq!(registry.digest().to_hex(), digest(f.name), "{}", f.name);
        let replay = Registry::load("a different path", registry.canonical_toml()).unwrap();
        assert_eq!(
            replay, registry,
            "file path must not affect registry identity"
        );
    }
}
#[test]
fn row_and_declared_set_order_are_irrelevant_but_epoch_is_not() {
    for f in FIXTURES {
        let registry = Registry::load(f.name, f.input).unwrap();
        let reordered = Registry::load(f.name, &reverse_rows(f.input)).unwrap();
        assert_eq!(reordered, registry, "{}", f.name);
        let next = Registry::load(f.name, &changed(f.input, "epoch = 1", "epoch = 2")).unwrap();
        assert_ne!(next.digest(), registry.digest());
        assert_eq!(next.rows(), registry.rows());
    }
    let reversed_modes = changed(VERBS, r#"["G", "S", "L"]"#, r#"["L", "S", "G"]"#);
    assert_eq!(
        Registry::load("verbs", VERBS).unwrap(),
        Registry::load("verbs", &reversed_modes).unwrap()
    );
}
#[test]
fn each_pinned_invalid_family_has_contextual_error() {
    for (name, field) in [
        ("units", "target_scale"),
        ("bases", "source"),
        ("gas_day_calendars", "cycles"),
        ("tolerances", "kind"),
        ("source_schema", "automated_access"),
        ("refusals", "exit"),
        ("verbs", "class"),
    ] {
        invalid(name, fixture(name).invalid, field);
    }
}
#[test]
fn no_unknown_fields_at_any_level() {
    let f = fixture("units");
    let top = format!("surprise = true\n{}", f.input);
    assert_eq!(
        invalid("units", &top, "surprise").kind,
        ErrorKind::UnknownField
    );
    let row = changed(f.input, "[[units]]", "[[units]]\nsurprise = 1");
    assert_eq!(
        invalid("units", &row, "surprise").kind,
        ErrorKind::UnknownField
    );
    let nested = changed(
        f.input,
        r#"origin = "synthetic""#,
        r#"origin = "synthetic", surprise = true"#,
    );
    assert_eq!(
        invalid("units", &nested, "source.surprise").kind,
        ErrorKind::UnknownField
    );
}
#[test]
fn duplicate_identity_never_overrides_either_row() {
    let f = fixture("units");
    let first = f.input.split("\n[[units]]\n").nth(1).unwrap();
    let source = format!("{}\n[[units]]\n{first}", f.input);
    for input in [&source, &reverse_rows(&source)] {
        let error = invalid("units", input, "id");
        assert_eq!((error.kind, error.row.as_str(), error.field.as_str()),
            (ErrorKind::DuplicateIdentity, "Dth", "id"));
    }
    let same_mode = changed(VERBS, r#"["G", "S", "L"]"#, r#"["G", "S", "G"]"#);
    assert_eq!(
        invalid("verbs", &same_mode, "modes").kind,
        ErrorKind::DuplicateIdentity
    );
}
#[test]
fn typed_units_bases_and_lossless_rationals() {
    let registry = Registry::load("units", fixture("units").input).unwrap();
    let Rows::Units(units) = registry.rows() else {
        panic!("wrong registry kind");
    };
    let dth = units.iter().find(|r| r.id == "Dth").unwrap();
    assert_eq!(dth.kind, UnitKind::Energy);
    assert_eq!(dth.target_scale, 3);
    assert_eq!(dth.rounding, "ROUND-HALF-EVEN");
    assert_eq!(dth.exact_si.numerator(), 52_752_792_631);
    assert_eq!(dth.exact_si.denominator(), 50);
    let registry = Registry::load("bases", fixture("bases").input).unwrap();
    let Rows::Bases(bases) = registry.rows() else {
        panic!("wrong registry kind");
    };
    let ca = bases.iter().find(|r| r.id == "BASE-CA-101325-15C").unwrap();
    let BasisDefinition::Gas {
        pressure_pa,
        temperature_k,
        water,
    } = &ca.definition
    else {
        panic!("not gas");
    };
    assert_eq!(pressure_pa.numerator(), 101_325);
    assert_eq!(temperature_k.numerator(), 5_763);
    assert_eq!(temperature_k.denominator(), 20);
    assert_eq!(*water, WaterBasis::Dry);
    assert_eq!(ca.source.origin, EvidenceOrigin::Synthetic);

    let old_dth = r#"numerator = "52752792631", denominator = "50""#;
    let wrong_dth = changed(fixture("units").input, old_dth, r#"numerator = "1", denominator = "1""#);
    let error = invalid("units", &wrong_dth, "exact_si");
    assert_eq!(error.row, "Dth");
    assert!(error.message.contains("canonical IT conversion"));

    let old = r#"numerator = "55306341", denominator = "1953125""#;
    let large = format!(
        r#"numerator = "{}", denominator = "{}""#,
        i128::MAX,
        u128::MAX
    );
    let input = changed(fixture("units").input, old, &large);
    let loaded = Registry::load("units", &input).unwrap();
    let Rows::Units(rows) = loaded.rows() else {
        panic!("wrong kind");
    };
    let ratio = rows.iter().find(|r| r.id == "Mcf").unwrap().exact_si;
    assert_eq!(ratio.numerator(), i128::MAX);
    assert_eq!(ratio.denominator(), u128::MAX);
    for value in [
        r#"numerator = "2", denominator = "4""#,
        r#"numerator = "01", denominator = "1""#,
        r#"numerator = "-0", denominator = "1""#,
        r#"numerator = "1", denominator = "0""#,
        r#"numerator = "170141183460469231731687303715884105728", denominator = "1""#,
    ] {
        invalid(
            "units",
            &changed(fixture("units").input, old, value),
            "exact_si",
        );
    }
}
#[test]
fn calendar_requires_all_five_cycles_and_naesb_start() {
    let source = fixture("gas_day_calendars").input;
    let cycles = source.lines().find(|line| line.starts_with("cycles = ")).unwrap();
    let (first_four, _) = cycles.rsplit_once(r#", { id = "ID3""#).unwrap();
    let missing = changed(source, cycles, &format!("{first_four}]"));
    let early = changed(source, r#"start = "09:00""#, r#"start = "08:00""#);
    for (input, field, message) in [
        (missing, "cycles", "exactly the five distinct TIM/EVE/ID1/ID2/ID3 cycles are required"),
        (early, "start", "NAESB calendar requires 09:00 America/Chicago"),
    ] {
        let error = invalid("gas_day_calendars", &input, field);
        assert_eq!(error.kind, ErrorKind::InvalidValue);
        assert_eq!(error.row, "CAL-SYNTHETIC-NAESB");
        assert_eq!(error.field, field);
        assert_eq!(error.message, message);
    }
}

#[test]
fn calendar_coordinates_and_applicability_survive_loading() {
    let loaded = Registry::load("calendars", fixture("gas_day_calendars").input).unwrap();
    let Rows::GasDayCalendars { calendars, .. } = loaded.rows() else {
        panic!("wrong kind");
    };
    let calendar = &calendars[0];
    assert_eq!(calendar.zone, "America/Chicago");
    assert_eq!(calendar.start, LocalTime { hour: 9, minute: 0 });
    assert_eq!(calendar.tz_release, "2026c");
    assert_eq!(calendar.qualification, CalendarQualification::Synthetic);
    let tim = calendar
        .cycles
        .iter()
        .find(|c| c.id == CycleId::Tim)
        .unwrap();
    assert_eq!(tim.nominations.day_offset, -1);
    assert_eq!(
        tim.nominations.time,
        LocalTime {
            hour: 13,
            minute: 0
        }
    );
    assert_eq!(
        calendar
            .cycles
            .iter()
            .find(|c| c.id == CycleId::Id3)
            .unwrap()
            .scheduled,
        calendar
            .cycles
            .iter()
            .find(|c| c.id == CycleId::Id3)
            .unwrap()
            .flow
    );
    let ferc = loaded
        .business_day_calendar("FERC-FILING", "US", "2027-05-30")
        .unwrap();
    let notice = loaded
        .business_day_calendar("OB-NONOTICE", "US", "2027-05-30")
        .unwrap();
    assert_ne!(ferc.governing_rule, notice.governing_rule);
    assert_ne!(ferc.source.reference, notice.source.reference);
    assert_eq!(
        ferc.holidays
            .iter()
            .find(|h| h.date.as_str() == "2027-12-25")
            .unwrap()
            .observed
            .as_str(),
        "2027-12-24"
    );
    for (scope, jurisdiction, date) in [
        ("FERC-FILING", "CA", "2027-05-30"),
        ("NO-SUCH-SCOPE", "US", "2027-05-30"),
        ("FERC-FILING", "US", "2025-12-31"),
        ("FERC-FILING", "US", "2031-01-01"),
        ("FERC-FILING", "US", "2027-02-29"),
    ] {
        let e = loaded
            .business_day_calendar(scope, jurisdiction, date)
            .unwrap_err();
        assert!(
            e.to_string()
                .starts_with("unavailable{missing_business_day_calendar}")
        );
    }
    assert!(
        loaded
            .business_day_calendar("FERC-FILING", "US", "2026-01-01")
            .is_ok()
    );
}
#[test]
fn gas_day_selection_requires_exact_scope_jurisdiction_and_edition() {
    let input = fixture("gas_day_calendars").canonical;
    let (_, original) = input.split_once("\n[[calendars]]\n").unwrap();
    let next = original
        .replace("CAL-SYNTHETIC-NAESB", "CAL-ADJACENT-NAESB")
        .replace("to = \"2031-01-01\"", "to = \"2032-01-01\"")
        .replace("2026-01-01", "2031-01-01");
    let source = format!("{input}\n[[calendars]]\n{next}");
    let registry = Registry::load("calendars", &source).unwrap();
    let scope = "PIPE-SYNTHETIC-1";
    for (day, id) in [
        ("2026-01-01", "CAL-SYNTHETIC-NAESB"),
        ("2030-12-31", "CAL-SYNTHETIC-NAESB"),
        ("2031-01-01", "CAL-ADJACENT-NAESB"),
    ] {
        let row = registry.gas_day_calendar(scope, "US", day).unwrap();
        assert_eq!(row.id, id);
        assert_eq!(row.qualification, CalendarQualification::Synthetic);
        assert_eq!(row.source.reference, "TRF-SYNTHETIC-NAESB");
    }
    for (authority, jurisdiction, day) in [
        (scope, "US", "2027-02-29"),
        (scope, "US", "2032-01-01"),
        (scope, "CA", "2027-10-01"),
        ("FERC-FILING", "US", "2027-10-01"),
    ] {
        assert!(
            registry
                .gas_day_calendar(authority, jurisdiction, day)
                .is_none()
        );
    }
    let overlap = source.replace("from = \"2031-01-01\"", "from = \"2030-12-31\"");
    invalid("calendars", &overlap, "effective");
}

#[test]
fn calendar_editions_are_half_open_and_may_not_overlap() {
    let f = fixture("gas_day_calendars");
    let block = f.canonical.split("\n[[business_days]]\n").nth(1).unwrap();
    let next = block
        .replace(
            "CAL-FERC-FILING-SYNTHETIC",
            "CAL-FERC-FILING-SYNTHETIC-NEXT",
        )
        .replace("2026-01-01", "2031-01-01")
        .replace("to = \"2031-01-01\"", "to = \"2032-01-01\"")
        .replace("2027-05-31", "2031-05-26")
        .replace("2027-12-25", "2031-12-25")
        .replace("2027-12-24", "2031-12-25");
    let source = format!("{}\n[[business_days]]\n{next}", f.canonical);
    let loaded = Registry::load("calendars", &source).unwrap();
    assert_eq!(
        loaded
            .business_day_calendar("FERC-FILING", "US", "2031-01-01")
            .unwrap()
            .id,
        "CAL-FERC-FILING-SYNTHETIC-NEXT"
    );
    let overlap = source.replace("from = \"2031-01-01\"", "from = \"2030-12-31\"");
    invalid("calendars", &overlap, "effective");
}
#[test]
fn registered_tolerances_are_typed_and_missing_is_refusal_187() {
    let registry = Registry::load("tolerances", fixture("tolerances").input).unwrap();
    let exact = registry.tolerance("TOL-ALLOCATION-IDENTITY").unwrap();
    assert_eq!(exact.class, DeterminismClass::Exact);
    assert_eq!(exact.value.numerator(), 0);
    let missing = registry.tolerance("TOL-NOPE").unwrap_err();
    assert_eq!(missing.refusal_code(), 187);
    assert_eq!(missing.exit_code(), 3);
    assert_eq!(
        registry
            .tolerance("TOL-KA-SUB-01")
            .unwrap()
            .value
            .denominator(),
        10_000_000_000
    );
}
#[test]
fn source_permissions_are_typed_scoped_and_cross_referenced() {
    let f = fixture("source_schema");
    let registry = Registry::load("sources", f.input).unwrap();
    let Rows::SourceSchema {
        sources,
        access_terms,
    } = registry.rows()
    else {
        panic!("wrong kind");
    };
    assert_eq!(sources[0].source_key, "cer.throughput.foothills");
    let without_host = changed(f.input, &sources[0].url_template, "https://:443/report");
    let error = invalid("source_schema", &without_host, "url_template");
    assert_eq!(error.kind, ErrorKind::InvalidValue);
    assert_eq!(error.row, sources[0].source_key);
    assert_eq!(error.field, "url_template");
    assert_eq!(sources[0].access_terms, access_terms[0].id);
    assert_eq!(access_terms[0].automated_access, AutomatedAccess::Unknown);
    assert_eq!(access_terms[0].access_method, AccessMethod::ManualImport);
    assert_eq!(access_terms[0].grants[0].operation, AccessOperation::Parse);
    assert_eq!(
        access_terms[0].grants[0].expires_at.as_str(),
        "2030-12-31T23:59:59Z"
    );
    for (from, to, field) in [
        (
            r#"access_terms = "TERMS-SYNTHETIC-1""#,
            r#"access_terms = "TERMS-NOPE""#,
            "access_terms",
        ),
        (
            r#"permission_ref = "PERM-SYNTHETIC-1""#,
            r#"permission_ref = "PERM-NOPE""#,
            "permission_ref",
        ),
        (
            r#"operation = "parse""#,
            r#"operation = "fetch""#,
            "operation",
        ),
        (
            r#"operation = "parse", scope = "fixture/sample""#,
            r#"operation = "parse", scope = "fixture/sample/../private""#,
            "scope",
        ),
        (
            r#"operation = "parse", scope = "fixture/sample""#,
            r#"operation = "parse", scope = "fixture/sample//private""#,
            "scope",
        ),
        (
            r#"operation = "parse", scope = "fixture/sample""#,
            r#"operation = "parse", scope = "fixture/sample/%2e%2e/private""#,
            "scope",
        ),
        (
            r#"access_method = "manual_import""#,
            r#"access_method = "authenticated_api""#,
            "key_requirement",
        ),
        (
            r#"key_requirement = "none""#,
            r#"key_requirement = "required""#,
            "access",
        ),
        ("2030-12-31T23:59:59Z", "2030-02-30T23:59:59Z", "expires_at"),
    ] {
        invalid("sources", &changed(f.input, from, to), field);
    }
}
#[test]
fn nonempty_skeletons_validate_the_complete_schema() {
    let loaded = Registry::load("refusals.toml", REFUSALS).unwrap();
    let Rows::Refusals(rows) = loaded.rows() else {
        panic!("wrong kind");
    };
    assert_eq!(rows[0].code, 187);
    assert!(matches!(
        &rows[0].fix[0].arguments[0].value,
        ActionValue::Binding { .. }
    ));
    invalid(
        "refusals.toml",
        &changed(REFUSALS, "exit = 3\n", ""),
        "exit",
    );
    invalid(
        "refusals.toml",
        &changed(REFUSALS, r#"kind = "binding""#, r#"kind = "shell""#),
        "kind",
    );
    let loaded = Registry::load("verbs.toml", VERBS).unwrap();
    let Rows::Verbs(rows) = loaded.rows() else {
        panic!("wrong kind");
    };
    assert_eq!(rows[0].class, VerbClass::Read);
    assert_eq!(rows[0].examples.len(), 2);
    invalid(
        "verbs.toml",
        &changed(VERBS, r#"class = "read""#, r#"class = "write""#),
        "class",
    );
    invalid(
        "verbs.toml",
        &changed(VERBS, r#"effect = "none""#, r#"effect = "record""#),
        "effect",
    );
    invalid(
        "verbs.toml",
        &changed(
            VERBS,
            r#"idempotency = "none""#,
            r#"idempotency = "required""#,
        ),
        "key_family",
    );
}

#[test]
fn canonical_verb_effects_preserve_independent_classes_and_roundtrip() {
    let loaded = Registry::load("class_effects.toml", CLASS_EFFECTS).unwrap();
    let Rows::Verbs(rows) = loaded.rows() else { panic!("wrong kind"); };
    let expected = [
        ("time.gasday.show", VerbClass::Read, VerbEffect::None, None),
        ("units.conversion.run", VerbClass::Compute, VerbEffect::None, None),
        ("packet.prepare", VerbClass::Prepare, VerbEffect::Record, Some("pkt")),
        ("tariff.bill.prepare", VerbClass::Prepare, VerbEffect::Effect, Some("bill")),
        ("gate.register", VerbClass::Record, VerbEffect::Record, Some("gate")),
        ("repair.run", VerbClass::Admin, VerbEffect::Admin, Some("repair")),
    ];
    assert_eq!(rows.len(), expected.len());
    for (id, class, effect, family) in expected {
        let row = rows.iter().find(|row| row.id == id).unwrap();
        assert_eq!((row.class, row.effect), (class, effect), "{id}");
        assert_eq!(row.key_family.as_deref(), family, "{id}");
    }
    assert_eq!(
        loaded,
        Registry::load("roundtrip", loaded.canonical_toml()).unwrap()
    );
    assert_eq!(
        loaded,
        Registry::load("reordered", &reverse_rows(CLASS_EFFECTS)).unwrap()
    );
}

#[test]
fn inconsistent_class_effect_pairs_and_legacy_aliases_refuse() {
    for (id, permitted) in [
        ("time.gasday.show", &["none"][..]),
        ("units.conversion.run", &["none"][..]),
        ("packet.prepare", &["record", "effect"][..]),
        ("tariff.bill.prepare", &["record", "effect"][..]),
        ("gate.register", &["record"][..]),
        ("repair.run", &["admin"][..]),
    ] {
        let source = verb_case(id);
        let line = source.lines().find(|line| line.starts_with("effect = ")).unwrap();
        for effect in ["none", "record", "effect", "admin"] {
            if !permitted.contains(&effect) {
                let error = invalid(
                    "verbs.toml",
                    &changed(&source, line, &format!("effect = \"{effect}\"")),
                    "effect",
                );
                assert_eq!(error.row, id);
                assert_eq!(error.kind, ErrorKind::InvalidValue);
            }
        }
    }
    for (id, current, legacy) in [
        ("units.conversion.run", "none", "derived"),
        ("packet.prepare", "record", "draft"),
        ("gate.register", "record", "authority"),
        ("repair.run", "admin", "administrative"),
    ] {
        let source = changed(
            &verb_case(id),
            &format!("effect = \"{current}\""),
            &format!("effect = \"{legacy}\""),
        );
        assert_eq!(invalid("verbs.toml", &source, "effect").row, id);
    }
}

#[test]
fn access_audits_do_not_turn_read_or_compute_into_keyed_domain_writes() {
    for id in ["time.gasday.show", "units.conversion.run"] {
        let source = changed(
            &verb_case(id),
            r#"idempotency = "none""#,
            "idempotency = \"required\"\nkey_family = \"fixture\"",
        );
        assert_eq!(invalid("verbs.toml", &source, "idempotency").row, id);
    }
    for (id, family) in [
        ("packet.prepare", "pkt"),
        ("tariff.bill.prepare", "bill"),
        ("gate.register", "gate"),
        ("repair.run", "repair"),
    ] {
        let no_family = changed(
            &verb_case(id),
            &format!("key_family = \"{family}\"\n"),
            "",
        );
        assert_eq!(invalid("verbs.toml", &no_family, "key_family").row, id);
        let unkeyed = changed(
            &no_family,
            r#"idempotency = "required""#,
            r#"idempotency = "none""#,
        );
        assert_eq!(invalid("verbs.toml", &unkeyed, "idempotency").row, id);
    }
}

#[test]
fn reserved_record_and_admin_metadata_cannot_expose_forbidden_surfaces() {
    for id in ["gate.register", "repair.run"] {
        let source = changed(
            &verb_case(id),
            r#"mcp_cluster = "none""#,
            r#"mcp_cluster = "fixture""#,
        );
        assert_eq!(invalid("verbs.toml", &source, "mcp_cluster").row, id);
    }
    let source = changed(
        &verb_case("repair.run"),
        r#"tui_view = "none""#,
        r#"tui_view = "repairs""#,
    );
    assert_eq!(invalid("verbs.toml", &source, "tui_view").row, "repair.run");
    let source = changed(
        &verb_case("repair.run"),
        "required_principal = \"fixture-maintainer\"\n",
        "",
    );
    assert_eq!(
        invalid("verbs.toml", &source, "required_principal").row,
        "repair.run"
    );

    // An internal-record preparation is still an agent-facing prepare verb.
    let packet = Registry::load("verbs.toml", &verb_case("packet.prepare")).unwrap();
    let Rows::Verbs(rows) = packet.rows() else { panic!("wrong kind"); };
    assert_eq!(rows[0].effect, VerbEffect::Record);
    assert_eq!(rows[0].mcp_cluster, "packets");
    assert_eq!(rows[0].required_principal, None);
}

#[test]
fn unsupported_syntax_and_resource_bounds_fail_closed() {
    let valid = fixture("refusals").input;
    for source in [
        changed(valid, "schema_version = 1", "schema_version = 01"),
        changed(valid, "epoch = 1", "epoch = 1.0"),
        changed(valid, "refusals = []", "refusals = [nan]"),
        format!("{valid}\n[another]\nkey = 1\n"),
        format!("{valid}\nepoch = 2\n"),
        changed(valid, "epoch = 1\n", "epoch = 1\r"),
        format!("{valid}\nextra = {{ key = 1, }}\n"),
        format!("{valid}\nextra = {}\n", "[".repeat(30) + &"]".repeat(30)),
    ] {
        assert_eq!(
            invalid("syntax", &source, "<syntax>").kind,
            ErrorKind::Syntax
        );
    }
    assert_eq!(
        invalid(
            "version",
            &changed(valid, "schema_version = 1", "schema_version = 2"),
            "schema_version"
        )
        .kind,
        ErrorKind::UnsupportedSchema
    );
    invalid("bounds", &"#".repeat(MAX_REGISTRY_BYTES + 1), "<syntax>");
}

#[test]
fn registry_check_cli_runs_on_all_seven_families() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden/registry");
    let invoke = |args: &[OsString]| -> (i32, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_cli(args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    };
    for f in FIXTURES {
        let input_path = root.join(f.name).join("input.toml").into_os_string();
        let (code, stdout, stderr) = invoke(&[
            input_path.clone(),
            OsString::from("--digest"),
            OsString::from("--expect-digest"),
            OsString::from(digest(f.name)),
        ]);
        assert_eq!(code, 0, "{}: {stderr}", f.name);
        assert!(stderr.is_empty(), "{}: unexpected stderr {stderr}", f.name);
        assert_eq!(stdout, format!("{}\n", digest(f.name)));

        let (canon_code, canon_out, canon_err) = invoke(&[input_path]);
        assert_eq!(canon_code, 0, "{}: {canon_err}", f.name);
        assert!(canon_err.is_empty());
        assert_eq!(
            canon_out,
            format!("# canonical_blake3 = \"{}\"\n{}", digest(f.name), f.canonical)
        );

        let invalid_path = root.join(f.name).join("invalid.toml").into_os_string();
        let (inv_code, inv_out, inv_err) = invoke(&[invalid_path]);
        assert_eq!(inv_code, 2, "{}: expected exit 2 on invalid.toml", f.name);
        assert!(inv_out.is_empty());
        assert!(inv_err.contains("field"), "{}: {inv_err}", f.name);
    }
    let (miss_code, miss_out, miss_err) = invoke(&[
        root.join("tolerances/input.toml").into_os_string(),
        OsString::from("--expect-digest"),
        OsString::from(digest("tolerances")),
        OsString::from("--expect-epoch"),
        OsString::from("1"),
        OsString::from("--tolerance"),
        OsString::from("TOL-NOPE"),
    ]);
    assert_eq!(miss_code, 3);
    assert!(miss_err.contains("FPLINE-REF-187"));
    assert!(miss_out.is_empty());

    let (mis_code, mis_out, mis_err) = invoke(&[
        root.join("units/input.toml").into_os_string(),
        OsString::from("--expect-digest"),
        OsString::from("0".repeat(64)),
    ]);
    assert_eq!(mis_code, 2);
    assert!(mis_out.is_empty());
    assert!(mis_err.contains("canonical digest mismatch"));

    let (help_code, help_out, help_err) = invoke(&[OsString::from("--help")]);
    assert_eq!(help_code, 0);
    assert!(help_out.contains("registry-check"));
    assert!(help_err.is_empty());

    let (empty_code, empty_out, empty_err) = invoke(&[]);
    assert_eq!(empty_code, 2);
    assert!(empty_out.is_empty());
    assert!(empty_err.contains("registry-check"));
}

#[cfg(unix)]
#[test]
fn registry_check_cli_accepts_non_utf8_path_on_unix() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden/registry");
    let src_bytes = std::fs::read(root.join("units/input.toml")).unwrap();

    // macOS can't store a name that isn't UTF-8, so no such file exists there to load.
    let stores_any_name = cfg!(not(target_os = "macos"));
    let mut fname = format!("fpline-registry-nonutf8-{}-", std::process::id()).into_bytes();
    fname.extend_from_slice(b"\xff-units.toml");
    let non_utf8_path = std::env::temp_dir().join(OsStr::from_bytes(&fname));
    let written = std::fs::write(&non_utf8_path, &src_bytes);
    assert_eq!(written.is_ok(), stores_any_name, "{written:?}");

    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run_cli(
        &[
            non_utf8_path.clone().into_os_string(),
            OsString::from("--digest"),
            OsString::from("--expect-digest"),
            OsString::from(digest("units")),
        ],
        &mut out,
        &mut err,
    );
    let _ = std::fs::remove_file(&non_utf8_path);

    let stdout = String::from_utf8(out).unwrap();
    let stderr = String::from_utf8(err).unwrap();
    if stores_any_name {
        assert_eq!(code, 0, "non-UTF-8 path must load cleanly: {stderr}");
        assert!(stderr.is_empty(), "unexpected stderr: {stderr}");
        assert_eq!(stdout, format!("{}\n", digest("units")));
    } else {
        assert_eq!(code, 2, "a file that can't be opened is refused: {stderr}");
        assert!(stderr.contains("-units.toml: "), "stderr names the file: {stderr}");
        assert!(stdout.is_empty(), "unexpected stdout: {stdout}");
    }

    // Non-UTF-8 option value must still fail closed with exit 2 and UTF-8 diagnostic.
    let mut bad_out = Vec::new();
    let mut bad_err = Vec::new();
    let bad_code = run_cli(
        &[
            root.join("tolerances/input.toml").into_os_string(),
            OsString::from("--tolerance"),
            OsStr::from_bytes(b"TOL-\xff").to_os_string(),
        ],
        &mut bad_out,
        &mut bad_err,
    );
    assert_eq!(bad_code, 2);
    assert!(bad_out.is_empty());
    assert!(
        String::from_utf8(bad_err)
            .unwrap()
            .contains("--tolerance needs a UTF-8 value")
    );
}

#[test]
fn canonical_cli_header_counts_towards_the_replay_bound() {
    use std::io::Write;
    let canonical = fixture("tolerances").canonical;
    let (header, body) = canonical.split_once("\n[[tolerances]]\n").unwrap();
    let first = body.split_once("\n[[tolerances]]\n").unwrap().0;
    let row =
        format!("\n[[tolerances]]\n{first}").replace("TOL-ALLOCATION-IDENTITY", "TOL-BOUND-000");
    let digest_header = format!("# canonical_blake3 = \"{}\"\n", digest("tolerances"));
    // Spread padding over 256 distinct records to stay below the 16 KiB string limit.
    let padding = MAX_REGISTRY_BYTES - digest_header.len() - header.len() - 256 * row.len();
    let mut input = header.to_owned();
    for n in 0..256 {
        let count = padding / 256 + usize::from(n < padding % 256);
        input.push_str(&row.replace("BOUND-000", &format!("BOUND-{n:03}")).replace(
            "fixture:source.txt",
            &format!("{}fixture:source.txt", "x".repeat(count)),
        ));
    }
    for extra in [0, 1] {
        let path = std::env::temp_dir().join(format!(
            "registry-bound-{}-{extra}-{}.toml",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::File::create_new(&path)
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run_cli(&[path.into_os_string()], &mut out, &mut err);
        if extra == 0 {
            assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));
            assert_eq!(out.len(), MAX_REGISTRY_BYTES);
            let replay = Registry::load("replay", std::str::from_utf8(&out).unwrap()).unwrap();
            assert_eq!(replay.canonical_toml(), input);
            input.insert(input.find("fixture:source.txt").unwrap(), 'x');
        } else {
            assert_eq!(code, 2);
            assert!(out.is_empty());
            assert!(String::from_utf8_lossy(&err).contains("digest header"));
        }
    }
}

#[cfg(unix)]
#[test]
fn buffered_output_failure_is_a_registry_check_failure() {
    let read_only = std::fs::File::open("/dev/null").unwrap();
    let mut buffered = std::io::BufWriter::new(read_only);
    let mut err = Vec::new();
    assert_eq!(run_cli(&["--help".into()], &mut buffered, &mut err), 2);
    assert!(String::from_utf8_lossy(&err).contains("output:"));
}

#[test]
fn canonical_expansion_is_bounded_before_admission() {
    let (header, row) = REFUSALS.split_once("[[refusals]]").unwrap();
    let why = "\t".repeat(16_000) + "x";
    let row = changed(row, "Comparison cites no registered tolerance", &why);
    let mut input = header.to_owned();
    for code in 1..=160 {
        input.push_str("[[refusals]]");
        input.push_str(&changed(&row, "code = 187", &format!("code = {code}")));
    }
    assert!(input.len() < MAX_REGISTRY_BYTES);
    let err = invalid("expansion", &input, "<canonical>");
    assert_eq!(err.kind, ErrorKind::InvalidValue);
}
