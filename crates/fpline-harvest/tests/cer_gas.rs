mod cer_common;
use cer_common::*;
use fpline_harvest::cer::*;
use fpline_units::Rational;

#[test]
fn actual_source_excerpts_keep_quotes_crlf_units_and_exact_decimals() {
    let bytes = include_bytes!("fixtures/cer/tcpl-mainline-excerpt.csv");
    let parsed = snapshot(bytes, 1, 0);
    assert_eq!(parsed, snapshot(bytes, 1, 0));
    let row = &parsed.rows()[0];
    assert_eq!(row.key.point, "Emerson I");
    assert!(row.key.pipeline.ends_with("\r\n"));
    let field = &row.fields["Pipeline"];
    assert_eq!(&bytes[field.span.clone()], field.raw_token.as_bytes());
    assert!(field.raw_token.starts_with('"'));
    assert_eq!(
        row.volume.as_ref().unwrap().value(),
        Rational::from_decimal(1322844, 2).unwrap()
    );
    assert_eq!(
        row.energy.as_ref().unwrap().value(),
        Rational::from_decimal(4960665, 1).unwrap()
    );
    assert_eq!(
        row.energy.as_ref().unwrap().unit(),
        CerQuantityUnit::GigajoulesPerDay
    );
    assert_eq!(
        row.capacity_volume.as_ref().unwrap().source_text(),
        "20100.0"
    );
    let heat = parsed
        .check_heat(
            &row.key,
            CerHeatBasis::Fixed {
                gj_per_thousand_m3: Rational::new(75, 2).unwrap(),
                source: sha(b"synthetic fixed convention"),
            },
            &[],
        )
        .unwrap();
    assert!(heat.rows.iter().all(|(_, _, value)| matches!(
        value,
        CerHeatDisposition::FixedComparison {
            within_point_zero_one: true,
            ..
        }
    )));
    let foothills = snapshot(include_bytes!("fixtures/cer/foothills-excerpt.csv"), 1, 0);
    assert!(
        foothills
            .rows()
            .iter()
            .any(|row| row.energy.as_ref().unwrap().source_text() == "1408314.5999999999")
    );
    let alliance = snapshot(include_bytes!("fixtures/cer/alliance-excerpt.csv"), 1, 0);
    let heat = alliance
        .check_heat(
            &alliance.rows()[0].key,
            CerHeatBasis::Daily {
                source: sha(b"synthetic daily convention"),
            },
            &[],
        )
        .unwrap();
    assert!(heat.rows.iter().all(|(_, _, value)| matches!(
        value,
        CerHeatDisposition::Daily {
            implied_gj_per_thousand_m3: Some(_),
            ..
        }
    )));
}

#[test]
fn zero_missing_signed_and_scientific_quantities_remain_distinct() {
    let bytes = csv(&[
        row(1, "0", "0"),
        row(2, "", ""),
        row(3, "-1.25e1", "+3.7500E2"),
    ]);
    let parsed = snapshot(&bytes, 1, 0);
    assert_eq!(
        parsed.rows()[0].energy.as_ref().unwrap().value(),
        Rational::ZERO
    );
    assert!(parsed.rows()[1].energy.is_none());
    assert_eq!(
        parsed.rows()[2].volume.as_ref().unwrap().value(),
        Rational::new(-25, 2).unwrap()
    );
    let basis = CerHeatBasis::Fixed {
        gj_per_thousand_m3: Rational::new(75, 2).unwrap(),
        source: sha(b"fixture fixed"),
    };
    let heat = parsed
        .check_heat(&parsed.rows()[0].key, basis.clone(), &[])
        .unwrap();
    assert_eq!(heat.basis, basis);
    assert!(matches!(
        heat.rows[0].2,
        CerHeatDisposition::FixedComparison {
            expected_gj: Rational::ZERO,
            within_point_zero_one: true,
            ..
        }
    ));
    assert_eq!(heat.rows[1].2, CerHeatDisposition::MissingObservation);
    assert!(matches!(
        heat.rows[2].2,
        CerHeatDisposition::FixedComparison {
            within_point_zero_one: false,
            ..
        }
    ));
}

#[test]
fn malformed_inputs_refuse_without_partial_snapshot() {
    for input in [
        format!("{HEADER}{}\"unterminated", row(1, "1", "37.5")),
        format!("{HEADER}{}", row(1, "NaN", "37.5")),
        format!("{HEADER}{}", row(1, "1e999", "37.5")),
        format!(
            "{HEADER}{}",
            row(1, "1", "37.5").replace("2026-01-01,1,", "2026-01-01,2,")
        ),
        format!(
            "{HEADER}{}",
            row(1, "1", "37.5").replace("Synthetic pipeline", "\"quoted\"junk")
        ),
        HEADER.to_owned(),
    ] {
        assert!(
            CerGasSnapshot::parse(input.as_bytes(), schema(), capture(input.as_bytes(), 1, 0))
                .is_err()
        );
    }
    let bytes = csv(&[row(1, "1", "37.5")]);
    let mut wrong = capture(&bytes, 1, 0);
    wrong.source_sha256 = sha(b"wrong");
    assert_eq!(
        CerGasSnapshot::parse(&bytes, schema(), wrong).unwrap_err(),
        CerError::DigestMismatch
    );
    let changed = String::from_utf8(bytes)
        .unwrap()
        .replace("Throughput (GJ/d)", "Unknown energy");
    assert_eq!(
        CerGasSnapshot::parse(
            changed.as_bytes(),
            schema(),
            capture(changed.as_bytes(), 1, 0)
        )
        .unwrap_err(),
        CerError::SchemaDrift
    );
}

#[test]
fn duplicates_and_row_order_keep_source_provenance() {
    let first = row(1, "1", "37.5");
    let second = row(2, "2", "75");
    let a = snapshot(&csv(&[first.clone(), second.clone(), first.clone()]), 1, 0);
    let b = snapshot(&csv(&[second, first.clone(), first]), 1, 0);
    assert_eq!(a.rows().len(), 3);
    assert_ne!(a.fingerprint(), b.fingerprint());
    let semantic = |snapshot: &CerGasSnapshot| {
        let mut values: Vec<_> = snapshot
            .rows()
            .iter()
            .map(|row| {
                (
                    row.date,
                    row.energy.as_ref().unwrap().source_text().to_owned(),
                )
            })
            .collect();
        values.sort();
        values
    };
    assert_eq!(semantic(&a), semantic(&b));
    assert_ne!(a.capture().source_sha256, b.capture().source_sha256);
}

#[test]
fn exceptions_require_exact_snapshot_series_day_and_record() {
    let parsed = snapshot(&csv(&[row(1, "1", "99")]), 1, 0);
    let row = &parsed.rows()[0];
    let fixed = CerHeatBasis::Fixed {
        gj_per_thousand_m3: Rational::from_integer(37),
        source: sha(b"fixed"),
    };
    let exact = CerHeatException {
        source_sha256: parsed.capture().source_sha256,
        key: row.key.clone(),
        date: row.date,
        record: row.record,
        evidence: sha(b"synthetic exception"),
    };
    assert!(matches!(
        parsed
            .check_heat(&row.key, fixed.clone(), std::slice::from_ref(&exact))
            .unwrap()
            .rows[0]
            .2,
        CerHeatDisposition::ListedException { .. }
    ));
    let mut wrong = exact.clone();
    wrong.source_sha256 = sha(b"another vintage");
    assert_eq!(
        parsed
            .check_heat(&row.key, fixed.clone(), &[wrong])
            .unwrap_err(),
        CerError::InvalidHeatBasis
    );
    assert_eq!(
        parsed
            .check_heat(&row.key, fixed, &[exact.clone(), exact])
            .unwrap_err(),
        CerError::InvalidHeatBasis
    );
}
