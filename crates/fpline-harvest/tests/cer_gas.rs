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

fn fixed(snapshot: &CerGasSnapshot, factor: Rational) -> Vec<CerHeatDisposition> {
    let basis = CerHeatBasis::Fixed {
        gj_per_thousand_m3: factor,
        source: sha(b"KA-DATA-02"),
    };
    let check = snapshot.check_heat(&snapshot.rows()[0].key, basis, &[]);
    check.unwrap().rows.into_iter().map(|row| row.2).collect()
}

#[test]
fn multiply_cer_basis() {
    let emerson = Rational::from_decimal(37_500, 3).unwrap();
    let foothills = Rational::from_decimal(3_780, 2).unwrap();
    for (factor, energy, gj) in [
        (emerson, "75.000", Rational::from_integer(75)),
        (foothills, "75.60", Rational::new(378, 5).unwrap()),
    ] {
        let day = snapshot(&csv(&[row(1, "2", energy), row(2, "0", "0")]), 1, 0);
        // A day without flow still carries the fixed factor, and its expected energy is zero.
        for (found, expected) in fixed(&day, factor).into_iter().zip([gj, Rational::ZERO]) {
            assert_eq!(
                found,
                CerHeatDisposition::FixedComparison {
                    expected_gj: expected,
                    reported_gj: expected,
                    signed_delta_gj: Rational::ZERO,
                    within_point_zero_one: true,
                }
            );
        }
    }
    // Energy on a day without flow, and the repeated Monchy figure of 2020, are both outside the allowance.
    let odd = [row(1, "0", "37.8"), row(2, "12000", "462660.66")];
    for found in fixed(&snapshot(&csv(&odd), 1, 0), foothills) {
        assert!(matches!(
            found,
            CerHeatDisposition::FixedComparison {
                within_point_zero_one: false,
                ..
            }
        ));
    }
}

#[test]
fn the_energy_allowance_includes_its_edge() {
    let factor = Rational::from_decimal(37_500, 3).unwrap();
    for (energy, inside) in [
        ("75.01", true),
        ("74.99", true),
        ("75.010000001", false),
        ("74.989999999", false),
    ] {
        let found = fixed(&snapshot(&csv(&[row(1, "2", energy)]), 1, 0), factor);
        let [CerHeatDisposition::FixedComparison { within_point_zero_one, .. }] = found[..] else {
            panic!("expected one fixed comparison, got {found:?}");
        };
        assert_eq!(within_point_zero_one, inside, "{energy}");
    }
}

#[test]
fn parsed_reported_energy_not_recalculated() {
    let factor = Rational::from_decimal(37_500, 3).unwrap();
    let parsed = snapshot(&csv(&[row(1, "2", "75.005")]), 1, 0);
    let energy = parsed.rows()[0].energy.as_ref().unwrap();
    assert_eq!(energy.raw_token(), "75.005");
    assert_eq!(energy.value(), Rational::from_decimal(75_005, 3).unwrap());
    // The comparison passes either way, so only the reported figure shows a parser that recalculated it.
    assert_eq!(
        fixed(&parsed, factor),
        [CerHeatDisposition::FixedComparison {
            expected_gj: Rational::from_integer(75),
            reported_gj: Rational::from_decimal(75_005, 3).unwrap(),
            signed_delta_gj: Rational::new(1, 200).unwrap(),
            within_point_zero_one: true,
        }]
    );
}
