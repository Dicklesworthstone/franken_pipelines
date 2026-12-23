//! BD-058 monthly parser regressions. The BD-232 files and every source-owner,
//! schema and publication input here are explicitly synthetic. Pinned hashes
//! come from the pre-existing BD-232 manifest, never from candidate output.
mod cer_common;
use cer_common::{capture, id, sha};
use fpline_claim::SourceSha256;
use fpline_harvest::cer::*;
use fpline_time::{AvailabilityTime, CivilDate, Month};
use fpline_units::Rational;

const OIL_HEADER: &str = "Date,Month,Year,Company,Pipeline,Key Point,Latitude,Longitude,Direction Of Flow,Trade Type,Product,Available Capacity (1000 m3/d),Throughput (1000 m3/d),Nameplate Capacity (1000 m3/d),FIXTURE_MARKER\n";
const APPORTIONMENT_HEADER: &str = "Date,Month,Year,Company,Pipeline,Key Point,Original Nominations (1000 m3/d),Accepted Nominations (1000 m3/d),Apportionment Percent,FIXTURE_MARKER\n";
const KEYSTONE: &[u8] = include_bytes!("../../../data/fixtures/bd-232/cer-keystone.csv");
const APPORTIONMENT: &[u8] = include_bytes!("../../../data/fixtures/bd-232/cer-apportionment.csv");

fn headers(header: &str) -> Vec<String> {
    header
        .trim_end_matches(['\r', '\n'])
        .split(',')
        .map(str::to_owned)
        .collect()
}
fn oil_schema(header: &str, convention: CerMonthlyDateConvention) -> CerOilSchema {
    CerOilSchema::new(
        id("synthetic.cer.oil.schema"),
        sha(b"synthetic CER schema evidence"),
        headers(header),
        convention,
    )
    .unwrap()
}
fn apportionment_schema(
    header: &str,
    convention: CerMonthlyDateConvention,
) -> CerApportionmentSchema {
    CerApportionmentSchema::new(
        id("synthetic.cer.apportionment.schema"),
        sha(b"synthetic CER schema evidence"),
        headers(header),
        convention,
    )
    .unwrap()
}
fn oil(bytes: &[u8]) -> Result<CerOilSnapshot, CerError> {
    CerOilSnapshot::parse(
        bytes,
        oil_schema(OIL_HEADER, CerMonthlyDateConvention::MonthStart),
        capture(bytes, 1, 0),
    )
}
fn apportionment(bytes: &[u8]) -> Result<CerApportionmentSnapshot, CerError> {
    let mut source = capture(bytes, 1, 0);
    source.source_key = "cer.apportionment".into();
    CerApportionmentSnapshot::parse(
        bytes,
        apportionment_schema(APPORTIONMENT_HEADER, CerMonthlyDateConvention::MonthStart),
        source,
    )
}
fn oil_row(month: u8, product: &str, volume: &str) -> String {
    format!(
        "2026-{month:02}-01,{month},2026,Synthetic company,Synthetic pipeline,Fixture Border,49,-100,South,Export,{product},95.0,{volume},98.0,SYNTHETIC_TEST\n"
    )
}
fn nomination_row(month: u8, original: &str, accepted: &str, percent: &str) -> String {
    format!(
        "2026-{month:02}-01,{month},2026,Synthetic company,Synthetic pipeline,Fixture Border,{original},{accepted},{percent},SYNTHETIC_TEST\n"
    )
}

#[test]
fn preexisting_keystone_fixture_pins_exact_monthly_source_values_and_locators() {
    assert_eq!(KEYSTONE.len(), 365);
    assert_eq!(
        sha(KEYSTONE),
        SourceSha256::parse_hex("a74f2559baad8a07d1362a0e220636ebdc5471570de4685fdd56286d9b9c1442")
            .unwrap()
    );
    let parsed = oil(KEYSTONE).unwrap();
    assert_eq!(parsed, oil(KEYSTONE).unwrap());
    assert_eq!(parsed.rows().len(), 1);
    let row = &parsed.rows()[0];
    assert_eq!(row.date, CivilDate::new(2026, 9, 1).unwrap());
    assert_eq!(row.month, Month::new(2026, 9).unwrap());
    assert_eq!(row.key.company, "FIXTURE_CO");
    assert_eq!(row.key.pipeline, "Keystone");
    assert_eq!(
        row.key.point,
        "International boundary at or near Haskett Manitoba"
    );
    assert_eq!(row.key.direction.as_deref(), Some("South"));
    assert_eq!(row.key.trade_type.as_deref(), Some("Export"));
    assert_eq!(row.key.product.as_deref(), Some("Crude Oil"));
    assert_eq!(
        row.throughput.as_ref().unwrap().value(),
        Rational::from_integer(91)
    );
    assert_eq!(
        row.throughput.as_ref().unwrap().unit(),
        CerQuantityUnit::ThousandCubicMetresPerDay
    );
    assert_eq!(row.throughput.as_ref().unwrap().source_text(), "91.0");
    assert_eq!(
        row.available_capacity.as_ref().unwrap().value(),
        Rational::from_integer(95)
    );
    assert_eq!(
        row.nameplate_capacity.as_ref().unwrap().value(),
        Rational::from_integer(98)
    );
    assert!(row.committed_capacity.is_none());
    assert!(row.uncommitted_capacity.is_none());
    assert_eq!(row.fields["FIXTURE_MARKER"].value, "OFFLINE_FIXTURE_BD232");
    assert_eq!(row.record, 1);
    assert_eq!(
        row.locator,
        format!("csv@1:record=1;bytes={}..365", OIL_HEADER.len())
    );
    for field in row.fields.values() {
        assert_eq!(&KEYSTONE[field.span.clone()], field.raw_token.as_bytes());
    }
    assert_eq!(parsed.material_sources().len(), 4);
    assert!(parsed.material_sources().contains(&sha(KEYSTONE)));
    assert!(!format!("{parsed:?}").contains("FIXTURE_CO"));
}

#[test]
fn preexisting_apportionment_fixture_keeps_missing_accepted_nominations() {
    assert_eq!(APPORTIONMENT.len(), 268);
    assert_eq!(
        sha(APPORTIONMENT),
        SourceSha256::parse_hex("4b0de2eb9458450cf456da90be9aa5d119999c5933bfa28c86ff02531fc23ae6")
            .unwrap()
    );
    let parsed = apportionment(APPORTIONMENT).unwrap();
    assert_eq!(parsed, apportionment(APPORTIONMENT).unwrap());
    let row = &parsed.rows()[0];
    assert_eq!(row.month, Month::new(2026, 9).unwrap());
    assert_eq!(
        row.original_nominations.as_ref().unwrap().value(),
        Rational::from_integer(105)
    );
    assert!(row.accepted_nominations.is_none());
    assert!(
        row.fields["Accepted Nominations (1000 m3/d)"]
            .raw_token
            .is_empty()
    );
    assert_eq!(
        row.apportionment_percent.as_ref().unwrap().value(),
        Rational::new(17, 2).unwrap()
    );
    assert_eq!(
        row.apportionment_percent.as_ref().unwrap().unit(),
        CerQuantityUnit::Percent
    );
    assert!(row.key.direction.is_none());
    assert!(row.key.trade_type.is_none());
    assert!(row.key.product.is_none());
    assert_eq!(
        row.locator,
        format!("csv@1:record=1;bytes={}..268", APPORTIONMENT_HEADER.len())
    );
    for field in row.fields.values() {
        assert_eq!(
            &APPORTIONMENT[field.span.clone()],
            field.raw_token.as_bytes()
        );
    }
    assert!(!format!("{parsed:?}").contains("FIXTURE_CO"));
}

#[test]
fn capacities_dimensions_and_original_quoted_bytes_survive() {
    let header = OIL_HEADER.trim_end().to_owned()
        + ",Committed Capacity (1000 m3/d),Uncommitted Capacity (1000 m3/d),Commodity,Service\r\n";
    let row = oil_row(2, "Heavy", "\"1.2300e1\"")
        .trim_end()
        .replace("Synthetic company", "\"Company, quoted\"")
        .replace("Synthetic pipeline", "\"Line\r\nlabel\"")
        + ",80.00,15.00,Crude,Uncommitted\r\n";
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend_from_slice(format!("{header}{row}").as_bytes());
    let parsed = CerOilSnapshot::parse(
        &bytes,
        oil_schema(&header, CerMonthlyDateConvention::MonthStart),
        capture(&bytes, 1, 0),
    )
    .unwrap();
    let row = &parsed.rows()[0];
    assert_eq!(row.key.company, "Company, quoted");
    assert_eq!(row.key.pipeline, "Line\r\nlabel");
    assert_eq!(row.key.commodity.as_deref(), Some("Crude"));
    assert_eq!(row.key.service.as_deref(), Some("Uncommitted"));
    assert_eq!(
        row.throughput.as_ref().unwrap().value(),
        Rational::new(123, 10).unwrap()
    );
    assert_eq!(row.throughput.as_ref().unwrap().raw_token(), "\"1.2300e1\"");
    assert_eq!(row.throughput.as_ref().unwrap().source_text(), "1.2300e1");
    assert_eq!(
        row.committed_capacity.as_ref().unwrap().value(),
        Rational::from_integer(80)
    );
    assert_eq!(
        row.uncommitted_capacity.as_ref().unwrap().value(),
        Rational::from_integer(15)
    );
    for field in row.fields.values() {
        assert_eq!(&bytes[field.span.clone()], field.raw_token.as_bytes());
    }
}

#[test]
fn reported_values_keep_zero_missing_and_unusual_signed_values_distinct() {
    let input = format!(
        "{OIL_HEADER}{}{}{}",
        oil_row(1, "Heavy", "0"),
        oil_row(2, "Heavy", ""),
        oil_row(3, "Heavy", "-1.25e1")
    );
    let parsed = oil(input.as_bytes()).unwrap();
    assert_eq!(
        parsed.rows()[0].throughput.as_ref().unwrap().value(),
        Rational::ZERO
    );
    assert!(parsed.rows()[1].throughput.is_none());
    assert_eq!(
        parsed.rows()[2].throughput.as_ref().unwrap().value(),
        Rational::new(-25, 2).unwrap()
    );
    let input = format!(
        "{APPORTIONMENT_HEADER}{}{}{}",
        nomination_row(1, "100", "0", "0"),
        nomination_row(2, "100", "", ""),
        nomination_row(3, "-1", "101", "125.25")
    );
    let parsed = apportionment(input.as_bytes()).unwrap();
    assert_eq!(
        parsed.rows()[0]
            .accepted_nominations
            .as_ref()
            .unwrap()
            .value(),
        Rational::ZERO
    );
    assert!(parsed.rows()[1].accepted_nominations.is_none());
    assert!(parsed.rows()[1].apportionment_percent.is_none());
    assert_eq!(
        parsed.rows()[2]
            .apportionment_percent
            .as_ref()
            .unwrap()
            .value(),
        Rational::new(501, 4).unwrap()
    );
    // Source observation parsing does not certify an allocation or silently
    // clip a reported out-of-range value to a plausible percentage.
    assert_eq!(
        parsed.rows()[2]
            .original_nominations
            .as_ref()
            .unwrap()
            .value(),
        Rational::from_integer(-1)
    );
}

#[test]
fn full_monthly_keys_reject_duplicates_but_separate_products_and_directions() {
    let heavy = oil_row(1, "Heavy", "10");
    for duplicate in [heavy.clone(), oil_row(1, "Heavy", "11")] {
        assert_eq!(
            oil(format!("{OIL_HEADER}{heavy}{duplicate}").as_bytes()).unwrap_err(),
            CerError::Conflicted
        );
    }
    let light = oil_row(1, "Light", "20");
    let north = heavy.replace("South,Export", "North,Import");
    let parsed = oil(format!("{OIL_HEADER}{heavy}{light}{north}").as_bytes()).unwrap();
    assert_eq!(parsed.rows().len(), 3);
    let row = nomination_row(1, "100", "90", "10");
    assert_eq!(
        apportionment(format!("{APPORTIONMENT_HEADER}{row}{row}").as_bytes()).unwrap_err(),
        CerError::Conflicted
    );
}

#[test]
fn apportionment_dimensions_remain_distinct_without_implied_throughput() {
    let header = APPORTIONMENT_HEADER.trim_end().to_owned()
        + ",Direction Of Flow,Trade Type,Product,Commodity,Service,Available Capacity (1000 m3/d)\n";
    let base = nomination_row(1, "100", "", "10");
    let row = base.trim_end().to_owned();
    let bytes = format!("{header}{row},South,Export,Heavy,Crude,Uncommitted,90\n{row},South,Export,Light,Crude,Uncommitted,80\n").into_bytes();
    let mut source = capture(&bytes, 1, 0);
    source.source_key = "cer.apportionment.synthetic".into();
    let parsed = CerApportionmentSnapshot::parse(
        &bytes,
        apportionment_schema(&header, CerMonthlyDateConvention::MonthStart),
        source,
    )
    .unwrap();
    assert_eq!(parsed.rows().len(), 2);
    assert!(
        parsed
            .rows()
            .iter()
            .all(|r| r.accepted_nominations.is_none())
    );
    assert_eq!(parsed.rows()[0].key.product.as_deref(), Some("Heavy"));
    assert_eq!(
        parsed.rows()[1]
            .available_capacity
            .as_ref()
            .unwrap()
            .value(),
        Rational::from_integer(80)
    );
}

#[test]
fn month_convention_and_redundant_calendar_fields_are_enforced() {
    let good = oil_row(2, "Heavy", "1");
    for row in [
        good.replace("2026-02-01", "2026-02-02"),
        good.replace("2026-02-01", "2026-02-28"),
        good.replace("2026-02-01,2,2026", "2026-02-01,3,2026"),
        good.replace("2026-02-01,2,2026", "2026-02-01,2,2025"),
        good.replace("2026-02-01", "2026-02-30"),
    ] {
        assert_eq!(
            oil(format!("{OIL_HEADER}{row}").as_bytes()).unwrap_err(),
            CerError::InvalidDate
        );
    }
    let leap = good.replace("2026-02-01,2,2026", "2024-02-29,2,2024");
    let bytes = format!("{OIL_HEADER}{leap}").into_bytes();
    let month_end = oil_schema(OIL_HEADER, CerMonthlyDateConvention::MonthEnd);
    let parsed = CerOilSnapshot::parse(&bytes, month_end, capture(&bytes, 1, 0)).unwrap();
    assert_eq!(parsed.rows()[0].month, Month::new(2024, 2).unwrap());
    assert_eq!(parsed.rows()[0].date, CivilDate::new(2024, 2, 29).unwrap());
    assert_ne!(
        oil_schema(OIL_HEADER, CerMonthlyDateConvention::MonthStart).fingerprint(),
        parsed.schema().fingerprint()
    );
    let daily = nomination_row(1, "100", "90", "10").replace("2026-01-01", "2026-01-02");
    assert_eq!(
        apportionment(format!("{APPORTIONMENT_HEADER}{daily}").as_bytes()).unwrap_err(),
        CerError::InvalidDate
    );
}

#[test]
fn header_evidence_is_exact_and_incomplete_or_ambiguous_schemas_refuse() {
    for header in [
        OIL_HEADER.replace("Throughput (1000 m3/d)", "Throughput (bbl/d)"),
        OIL_HEADER.replace("FIXTURE_MARKER", "Product"),
        OIL_HEADER.replace("FIXTURE_MARKER", ""),
    ] {
        assert_eq!(
            CerOilSchema::new(
                id("synthetic.schema"),
                sha(b"schema"),
                headers(&header),
                CerMonthlyDateConvention::MonthStart
            )
            .unwrap_err(),
            CerError::SchemaDrift
        );
    }
    let changed = String::from_utf8(KEYSTONE.to_vec())
        .unwrap()
        .replace("Nameplate Capacity", "Other Capacity");
    assert_eq!(oil(changed.as_bytes()).unwrap_err(), CerError::SchemaDrift);
    assert_eq!(
        oil(OIL_HEADER.as_bytes()).unwrap_err(),
        CerError::NoObservation
    );
    assert_eq!(
        apportionment(APPORTIONMENT_HEADER.as_bytes()).unwrap_err(),
        CerError::NoObservation
    );
    let missing =
        APPORTIONMENT_HEADER.replace("Accepted Nominations (1000 m3/d)", "Unsupported Quantity");
    assert_eq!(
        CerApportionmentSchema::new(
            id("synthetic.schema"),
            sha(b"schema"),
            headers(&missing),
            CerMonthlyDateConvention::MonthStart
        )
        .unwrap_err(),
        CerError::SchemaDrift
    );
}

#[test]
fn malformed_late_rows_refuse_the_entire_snapshot() {
    for bad in [
        "NaN",
        "inf",
        "1e999",
        "1,000",
        "\"unterminated",
        "\"1\"junk",
        "1/2",
    ] {
        let input = format!(
            "{OIL_HEADER}{}{}",
            oil_row(1, "Heavy", "1"),
            oil_row(2, "Heavy", bad)
        );
        assert!(
            oil(input.as_bytes()).is_err(),
            "unexpectedly accepted {bad:?}"
        );
        let input = format!(
            "{APPORTIONMENT_HEADER}{}{}",
            nomination_row(1, "100", "90", "10"),
            nomination_row(2, "100", "90", bad)
        );
        assert!(
            apportionment(input.as_bytes()).is_err(),
            "unexpectedly accepted {bad:?}"
        );
    }
    let blank_product = oil_row(1, "", "1");
    assert_eq!(
        oil(format!("{OIL_HEADER}{blank_product}").as_bytes()).unwrap_err(),
        CerError::SchemaDrift
    );
    let too_long = "1".repeat(MAX_CER_FIELD_BYTES + 1);
    let input = format!("{OIL_HEADER}{}", oil_row(1, "Heavy", &too_long));
    assert_eq!(oil(input.as_bytes()).unwrap_err(), CerError::Limit);
}

#[test]
fn capture_source_digest_and_provenance_are_bound_without_inventing_publication() {
    let schema = oil_schema(OIL_HEADER, CerMonthlyDateConvention::MonthStart);
    let original = capture(KEYSTONE, 1, 0);
    let good = CerOilSnapshot::parse(KEYSTONE, schema.clone(), original.clone()).unwrap();
    let mut wrong = original.clone();
    wrong.source_sha256 = sha(b"another object");
    assert_eq!(
        CerOilSnapshot::parse(KEYSTONE, schema.clone(), wrong).unwrap_err(),
        CerError::DigestMismatch
    );
    for key in [
        "cer.apportionment",
        "cer.throughput.",
        "cer.throughput..oil",
        "eia.bulk",
    ] {
        let mut wrong = original.clone();
        wrong.source_key = key.into();
        assert_eq!(
            CerOilSnapshot::parse(KEYSTONE, schema.clone(), wrong).unwrap_err(),
            CerError::InvalidCapture
        );
    }
    let mut wrong = capture(APPORTIONMENT, 1, 0);
    assert_eq!(
        CerApportionmentSnapshot::parse(
            APPORTIONMENT,
            apportionment_schema(APPORTIONMENT_HEADER, CerMonthlyDateConvention::MonthStart),
            wrong.clone()
        )
        .unwrap_err(),
        CerError::InvalidCapture
    );
    wrong.source_key = "cer.apportionment".into();
    wrong.revision = 0;
    assert_eq!(
        CerApportionmentSnapshot::parse(
            APPORTIONMENT,
            apportionment_schema(APPORTIONMENT_HEADER, CerMonthlyDateConvention::MonthStart),
            wrong
        )
        .unwrap_err(),
        CerError::InvalidCapture
    );
    let changed = capture(KEYSTONE, 2, 10);
    assert_ne!(
        good.fingerprint(),
        CerOilSnapshot::parse(KEYSTONE, schema.clone(), changed)
            .unwrap()
            .fingerprint()
    );
    let mut unknown = original;
    unknown.publication = AvailabilityTime::Unknown;
    let unknown = CerOilSnapshot::parse(KEYSTONE, schema, unknown).unwrap();
    assert_eq!(unknown.capture().publication, AvailabilityTime::Unknown);
    assert_ne!(good.fingerprint(), unknown.fingerprint());
}

#[test]
fn row_permutation_preserves_observations_and_changes_raw_provenance() {
    let first = oil_row(1, "Heavy", "1.25");
    let second = oil_row(1, "Light", "2.5");
    let a = oil(format!("{OIL_HEADER}{first}{second}").as_bytes()).unwrap();
    let b = oil(format!("{OIL_HEADER}{second}{first}").as_bytes()).unwrap();
    let keyed = |snapshot: &CerOilSnapshot| {
        snapshot
            .rows()
            .iter()
            .map(|row| {
                (
                    (row.month, row.key.clone()),
                    row.throughput.as_ref().map(CerDecimal::value),
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    assert_eq!(keyed(&a), keyed(&b));
    assert_ne!(a.fingerprint(), b.fingerprint());
    assert_ne!(a.capture().source_sha256, b.capture().source_sha256);
    assert_eq!(a.rows()[0].key, b.rows()[1].key);
    assert_ne!(a.rows()[0].locator, b.rows()[1].locator);
}

/// Header and the three 2026-09 rows of CER's published `keystone-throughput-and-capacity.csv`,
/// copied byte for byte (CRLF, quoting) on 2026-12-23. The `total` row leaves Direction Of Flow
/// and Trade Type blank and carries contract volumes and available capacity, never throughput.
const PUBLISHED_KEYSTONE_HEADER: &str = "Date,Month,Year,Company,Pipeline,Key Point,Latitude,Longitude,Direction Of Flow,Trade Type,Product,Throughput (1000 m3/d),Committed Volumes (1000 m3/d),Uncommitted Volumes (1000 m3/d),Nameplate Capacity (1000 m3/d),Available Capacity (1000 m3/d),Reason For Variance\r\n";
const PUBLISHED_KEYSTONE_ROWS: [&str; 3] = [
    "2026-09-01,9,2026,South Bow GP (Canada) Ltd.,Keystone pipeline,\"International boundary at or near Haskett, Manitoba\",48.9989,-97.9577,,,total,,91.59,4.98,,97.62,\"Capacity may vary month to month based on CER Regulatory Directive, Downstream Restrictions, Curtailment/Interruptions, Force Majeure and System Operating Factor\"\r\n",
    "2026-09-01,9,2026,South Bow GP (Canada) Ltd.,Keystone pipeline,\"International boundary at or near Haskett, Manitoba\",48.9989,-97.9577,south,export,domestic heavy,96.57,,,,97.62,\"Capacity may vary month to month based on CER Regulatory Directive, Downstream Restrictions, Curtailment/Interruptions, Force Majeure and System Operating Factor\"\r\n",
    "2026-09-01,9,2026,South Bow GP (Canada) Ltd.,Keystone pipeline,\"International boundary at or near Haskett, Manitoba\",48.9989,-97.9577,south,export,domestic light,0.0,,,,97.62,\"Capacity may vary month to month based on CER Regulatory Directive, Downstream Restrictions, Curtailment/Interruptions, Force Majeure and System Operating Factor\"\r\n",
];
fn published_keystone(rows: &[&str]) -> Result<CerOilSnapshot, CerError> {
    let bytes = format!("{PUBLISHED_KEYSTONE_HEADER}{}", rows.concat());
    CerOilSnapshot::parse(
        bytes.as_bytes(),
        oil_schema(
            PUBLISHED_KEYSTONE_HEADER,
            CerMonthlyDateConvention::MonthStart,
        ),
        capture(bytes.as_bytes(), 1, 0),
    )
}

#[test]
fn published_keystone_total_row_is_its_own_series_with_blank_direction_and_trade() {
    let parsed = published_keystone(&PUBLISHED_KEYSTONE_ROWS).unwrap();
    assert_eq!(parsed.rows().len(), 3);
    let [total, heavy, light] = [&parsed.rows()[0], &parsed.rows()[1], &parsed.rows()[2]];
    assert_eq!(total.key.direction.as_deref(), Some(""));
    assert_eq!(total.key.trade_type.as_deref(), Some(""));
    assert_eq!(total.key.product.as_deref(), Some("total"));
    assert!(total.throughput.is_none());
    assert_eq!(
        total.available_capacity.as_ref().unwrap().value(),
        Rational::new(9762, 100).unwrap()
    );
    // The published columns are contract volumes, not capacity: they stay source fields only.
    assert!(total.committed_capacity.is_none() && total.uncommitted_capacity.is_none());
    assert_eq!(total.fields["Committed Volumes (1000 m3/d)"].value, "91.59");
    assert_eq!(total.fields["Uncommitted Volumes (1000 m3/d)"].value, "4.98");
    for (row, product, volume) in [
        (heavy, "domestic heavy", Rational::new(9657, 100).unwrap()),
        (light, "domestic light", Rational::ZERO),
    ] {
        assert_eq!(row.key.direction.as_deref(), Some("south"));
        assert_eq!(row.key.trade_type.as_deref(), Some("export"));
        assert_eq!(row.key.product.as_deref(), Some(product));
        assert_eq!(row.throughput.as_ref().unwrap().value(), volume);
        assert_ne!(row.key, total.key);
    }
    assert_eq!(
        total.key.point,
        "International boundary at or near Haskett, Manitoba"
    );
}

#[test]
fn published_keystone_shape_still_refuses_blank_product_key_and_duplicate_totals() {
    let [total, heavy, _] = PUBLISHED_KEYSTONE_ROWS;
    let blank_product = total.replacen(",total,", ",,", 1);
    let blank_point = heavy.replacen(
        "\"International boundary at or near Haskett, Manitoba\"",
        "",
        1,
    );
    let blank_company = heavy.replacen("South Bow GP (Canada) Ltd.", " ", 1);
    for bad in [blank_product, blank_point, blank_company] {
        assert_eq!(
            published_keystone(&[heavy, bad.as_str()]).unwrap_err(),
            CerError::SchemaDrift
        );
    }
    let restated = total.replacen(",91.59,", ",91.60,", 1);
    for duplicate in [total, restated.as_str()] {
        assert_eq!(
            published_keystone(&[total, heavy, duplicate]).unwrap_err(),
            CerError::Conflicted
        );
    }
    // A blank direction is a distinct key value, not a wildcard for the directional series.
    let blank_heavy = heavy.replacen(",south,export,", ",,,", 1);
    let parsed = published_keystone(&[heavy, blank_heavy.as_str()]).unwrap();
    assert_eq!(parsed.rows().len(), 2);
    assert_ne!(parsed.rows()[0].key, parsed.rows()[1].key);
}
