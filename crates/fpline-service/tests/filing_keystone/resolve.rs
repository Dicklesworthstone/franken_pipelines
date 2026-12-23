//! The service must recover bytes and facts; a declaration supplies no values.
use super::*;

#[test]
fn six_years_recover_actual_dbf_xbrl_and_calendar_rows_after_restart() {
    let Setup { rig, input, anchor, csv_roots } = setup(vec![csv(None, None, false)]);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    assert_eq!(result.years.keys().copied().collect::<Vec<_>>(), vec![2020, 2021, 2022, 2023, 2024, 2025]);
    assert_eq!(result.sources.len(), 6);
    assert_eq!(result.series.rows().len(), 144);
    assert_eq!(result.series.keys().len(), 2);
    assert_eq!(result.captures.len(), 1);
    assert_eq!(result.captures[0].cas_root, csv_roots[0]);
    assert_eq!(result.captures[0].committed.context, ContextId::CellSrc);
    assert!(result.evidence_refs.contains(&result.captures[0].committed));
    assert!(result.evidence_refs.contains(&input.mapping_capture().committed));
    for (year, expected_days) in [(2020, 366), (2021, 365), (2022, 365), (2023, 365), (2024, 366), (2025, 365)] {
        let annual = &result.years[&year];
        assert_eq!(annual.observed_rows, 24);
        assert!(annual.missing_months.is_empty());
        assert_eq!(annual.period.seconds(), expected_days * 86_400);
        let matched = annual.result.as_ref().unwrap();
        assert_eq!(matched.comparison.rows.len(), 24);
        assert_eq!(matched.comparison.cer_barrels, Rational::from_integer(i128::from(expected_days)));
        assert_eq!(matched.comparison.filed_barrels, Rational::from_integer(i128::from(expected_days)));
        assert_eq!(matched.comparison.signed_relative_residual, Rational::ZERO);
        assert!(matched.comparison.within_one_percent);
        assert_eq!(matched.comparison.cubic_metres_per_barrel, fpline_units::constants::barrel_cubic_metres());
        let february: Vec<_> = matched.comparison.rows.iter().filter(|row| row.source.period.month() == 2).collect();
        assert_eq!(february.len(), 2);
        assert!(february.iter().all(|row| row.calendar_days == if expected_days == 366 { 29 } else { 28 }));
        assert_eq!(matched.binding.filed_basis, basis());
        assert_eq!(matched.filing.fact().key().cell.respondent, FilingRespondent::Cid(id("C001060")));
        let source = &result.sources[matched.filing.fact().id()];
        assert_eq!(source.committed.context, ContextId::CellFil);
        assert!(result.evidence_refs.contains(&source.committed));
        let coordinate = source.provenance.get("coordinate").unwrap();
        if year == 2020 {
            assert_eq!(coordinate.get("kind"), Some(&JsonValue::string("dbf")));
            assert_eq!(coordinate.get("table"), Some(&JsonValue::string("f6_annual_cost_serv")));
            assert_eq!(coordinate.get("field"), Some(&JsonValue::string("CURRENT")));
            assert_eq!(matched.filing.fact().raw_token().trim(), "366");
            assert!(matches!(&matched.binding.coordinate,
                InterstateLine::LegacyDbf { respondent: 286, row: 110, column, .. } if column == "current"));
        } else {
            assert_eq!(coordinate.get("kind"), Some(&JsonValue::string("xbrl")));
            assert!(matches!(&matched.filing.fact().key().cell.locator,
                FilingLocator::Xbrl { element, dimensions, .. }
                    if element.local_name == "NumberOfBarrelsReceivedAndDeliveredOutInterstate" && dimensions.is_empty()));
        }
    }
    let rig = rig.reopen();
    let recovered = visible(rig.compute(&input, &anchor).unwrap());
    assert_eq!(recovered.years, result.years);
    assert_eq!(recovered.series, result.series);
    assert_eq!(recovered.captures, result.captures);
    assert_eq!(recovered.evidence_refs, result.evidence_refs);
}

#[test]
fn missing_product_month_preserves_all_six_annual_denominators() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(Some((2024, 2, Product::Light)), None, false)]);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    assert_eq!(result.years.len(), 6);
    assert_eq!(result.sources.len(), 6);
    let missing = &result.years[&2024];
    assert_eq!(missing.observed_rows, 23);
    assert_eq!(missing.missing_months, BTreeSet::from([(Month::new(2024, 2).unwrap(), Product::Light)]));
    assert_eq!(missing.result, Err(KeystoneError::Incomplete));
    assert_eq!(missing.result.as_ref().unwrap_err().refusal_code(), Some(270));
    assert!(result.years.iter().filter(|(year, _)| **year != 2024)
        .all(|(_, annual)| annual.result.as_ref().unwrap().comparison.within_one_percent));
}

#[test]
fn duplicated_product_month_refuses_instead_of_padding_the_monthly_roster() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(None, Some((2024, 2, Product::Light)), false)]);
    let error = rig.compute(&input, &anchor).unwrap_err();
    assert_eq!(error.refusal_code(), Some(207));
}

#[test]
fn a_newer_capture_cannot_borrow_its_missing_product_from_the_old_capture() {
    let original = csv(None, None, false);
    let updated = csv(Some((2020, 2, Product::Heavy)), None, false);
    let updated_sha = sha(&updated);
    let Setup { rig, input, anchor, .. } = setup(vec![original, updated]);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    assert_eq!(result.captures.len(), 2);
    assert_eq!(result.series.capture().revision, 2);
    assert_eq!(result.series.capture().source_sha256, updated_sha);
    assert_eq!(result.series.rows().len(), 143);
    assert_eq!(result.years.len(), 6);
    assert_eq!(result.years[&2020].observed_rows, 23);
    assert_eq!(result.years[&2020].result, Err(KeystoneError::Incomplete));
    assert!(result.years[&2020].missing_months.contains(&(Month::new(2020, 2).unwrap(), Product::Heavy)));
    assert!(result.years[&2025].result.as_ref().unwrap().comparison.within_one_percent);
}

#[test]
fn delayed_release_does_not_open_or_parse_its_bad_csv_at_an_earlier_cut() {
    let original = csv(None, None, false); let original_sha = sha(&original);
    let Setup { rig, input, anchor, csv_roots } = setup_with_publications(
        vec![original, b"unpublished malformed CSV: \xff".to_vec()],
        vec![AvailabilityTime::at(at(1)), AvailabilityTime::at(at(2000))],
    );
    let (manifest, _) = rig.node.cas().get_verified(csv_roots[1]).unwrap();
    let path = rig.node.cas().chunk_path(manifest.chunks[0].digest);
    let original_bytes = std::fs::read(&path).unwrap();
    let mut damaged = original_bytes.clone(); damaged[0] ^= 1; std::fs::write(&path, damaged).unwrap();
    assert!(rig.node.cas().get_verified(csv_roots[1]).is_err());
    let result = visible(rig.compute(&input, &anchor).unwrap());
    assert_eq!(result.captures.len(), 1);
    assert_eq!(result.series.capture().revision, 1);
    assert_eq!(result.series.capture().source_sha256, original_sha);
    assert!(result.years.values().all(|year| year.result.as_ref().unwrap().comparison.within_one_percent));
    std::fs::write(&path, original_bytes).unwrap();
}

#[test]
fn quoted_scientific_source_tokens_preserve_exact_totals_and_original_csv_evidence() {
    let text = String::from_utf8(csv(None, None, false)).unwrap()
        .replace("0.000079493647464", "\"7.9493647464e-5\"");
    let Setup { rig, input, anchor, .. } = setup(vec![text.into_bytes()]);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    assert_eq!(result.series.rows().len(), 144);
    assert!(result.series.rows().iter().all(|row|
        row.fields["Throughput (1000 m3/d)"].raw_token == "\"7.9493647464e-5\""));
    assert!(result.years.values().all(|year|
        year.result.as_ref().unwrap().comparison.signed_relative_residual == Rational::ZERO));
}

#[test]
fn matched_northbound_keys_cannot_be_reinterpreted_as_southbound_exports() {
    let text = String::from_utf8(csv(None, None, false)).unwrap().replace(",south,export,", ",north,export,");
    let Setup { rig, mut input, anchor, .. } = setup(vec![text.into_bytes()]);
    for year in input.spec.years.values_mut() {
        year.heavy_key.direction = Some("north".into()); year.light_key.direction = Some("north".into());
    }
    assert!(encode_keystone_input(&input).is_err());
    assert!(rig.compute(&input, &anchor).is_err());
}

#[test]
fn a_spelling_cer_never_published_is_refused_even_when_its_rows_are_present() {
    // CER's 2024-05, 2025-12 and 2026-12 vintages all spell the Haskett export series
    // south/export/domestic heavy/domestic light. Declaring the capitalized spelling, with
    // matching rows in the capture, must still refuse rather than be folded or aliased.
    let text = String::from_utf8(csv(None, None, false)).unwrap()
        .replace(",south,export,domestic heavy,", ",South,Export,Heavy,")
        .replace(",south,export,domestic light,", ",South,Export,Light,");
    assert!(!text.contains(",south,export,"));
    let Setup { rig, mut input, anchor, .. } = setup(vec![text.into_bytes()]);
    for year in input.spec.years.values_mut() {
        for (key, product) in [(&mut year.heavy_key, "Heavy"), (&mut year.light_key, "Light")] {
            key.direction = Some("South".into());
            key.trade_type = Some("Export".into());
            key.product = Some(product.into());
        }
    }
    assert!(encode_keystone_input(&input).is_err());
    assert!(rig.compute(&input, &anchor).is_err());
}

#[test]
fn a_failed_annual_residual_keeps_the_other_five_results_and_all_source_rows() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(None, None, true)]);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    assert_eq!(result.years.len(), 6);
    let failed = result.years[&2025].result.as_ref().unwrap();
    assert_eq!(failed.comparison.cer_barrels, Rational::from_integer(730));
    assert_eq!(failed.comparison.filed_barrels, Rational::from_integer(365));
    assert_eq!(failed.comparison.signed_relative_residual, Rational::from_integer(1));
    assert!(!failed.comparison.within_one_percent);
    assert!(result.years.iter().filter(|(year, _)| **year != 2025)
        .all(|(_, year)| year.result.as_ref().unwrap().comparison.within_one_percent));
}

#[test]
fn missing_filing_wrong_namespace_and_unmatched_alias_remain_explicit_year_results() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(None, None, false)]);
    let mut missing = input.clone();
    missing.spec.years.get_mut(&2023).unwrap().filing = None;
    let result = visible(rig.compute(&missing, &anchor).unwrap());
    assert_eq!(result.years.len(), 6);
    assert_eq!(result.years[&2023].observed_rows, 24);
    assert_eq!(result.years[&2023].result, Err(KeystoneError::Incomplete));

    let mut wrong_namespace = input.clone();
    wrong_namespace.spec.years.get_mut(&2022).unwrap().coordinate = InterstateLine::Xbrl {
        taxonomy_namespace: "urn:synthetic:wrong-affiliate".into(),
    };
    let result = visible(rig.compute(&wrong_namespace, &anchor).unwrap());
    assert_eq!(result.years.len(), 6);
    assert_eq!(result.years[&2022].result, Err(KeystoneError::SourceMismatch));

    let mut alias = input.clone();
    let declaration = alias.spec.years.get_mut(&2021).unwrap();
    declaration.heavy_key.company = "Unverified same-display-name affiliate".into();
    declaration.light_key.company = "Unverified same-display-name affiliate".into();
    let result = visible(rig.compute(&alias, &anchor).unwrap());
    assert_eq!(result.years.len(), 6);
    assert_eq!(result.years[&2021].observed_rows, 0);
    assert_eq!(result.years[&2021].missing_months.len(), 24);
    assert_eq!(result.years[&2021].result, Err(KeystoneError::Incomplete));
    assert!(result.years[&2025].result.as_ref().unwrap().comparison.within_one_percent);
}

#[test]
fn owner_coordinate_cannot_relabel_an_actual_dbf_from_another_table() {
    let filings = std::iter::once(Filing::legacy_table("unrelated_annual_table"))
        .chain((2021..=2025).map(Filing::new)).collect();
    let Setup { rig, input, anchor, .. } = setup_with_filings(
        vec![csv(None, None, false)], vec![AvailabilityTime::at(at(1))], filings,
    );
    // The amount, CID, annual period and printed Page700 line11 all match.
    // The verified extraction's actual DBF table must match as well.
    let error = rig.compute(&input, &anchor).unwrap_err();
    assert_eq!(error.refusal_code(), Some(247));
}

#[test]
fn source_permissions_precede_cas_damage_and_parser_diagnostics() {
    for revoke_text in [true, false] {
        let Setup { mut rig, input, anchor, csv_roots } = setup(vec![b"invalid UTF-8 CSV: \xff".to_vec()]);
        let root = csv_roots[0];
        let source = sha(b"invalid UTF-8 CSV: \xff");
        assert!(rig.compute(&input, &anchor).is_err());
        let mut removed = 0;
        for grant in &mut rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                removed += usize::from(if revoke_text { grant.forms.remove(&DisclosureForm::FreeText) }
                    else { grant.fields.remove(&id("cer.oil.series")) });
            }
        }
        assert!(removed > 0);
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        assert!(matches!(rig.compute(&input, &anchor).unwrap(), Projected::NotFound));
        let (manifest, _) = rig.node.cas().get_verified(root).unwrap();
        let path = rig.node.cas().chunk_path(manifest.chunks[0].digest);
        let original = std::fs::read(&path).unwrap();
        let mut damaged = original.clone(); damaged[0] ^= 1; std::fs::write(&path, damaged).unwrap();
        assert!(rig.node.cas().get_verified(root).is_err());
        assert!(matches!(rig.compute(&input, &anchor).unwrap(), Projected::NotFound));
        std::fs::write(&path, original).unwrap();
        let rig = rig.reopen();
        assert!(matches!(rig.compute(&input, &anchor).unwrap(), Projected::NotFound));
    }
}

#[test]
fn declaration_roundtrip_preserves_source_handles_basis_citations_and_every_year() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(None, None, false)]);
    let encoded = encode_keystone_input(&input).unwrap();
    let decoded = decode_keystone_input(&encoded).unwrap();
    assert_eq!(decoded, input);
    assert_eq!(encode_keystone_input(&decoded).unwrap(), encoded);
    assert_eq!(decoded.fingerprint().unwrap(), input.fingerprint().unwrap());
    assert_eq!(decoded.spec.filed_basis, basis());
    let original = visible(rig.compute(&input, &anchor).unwrap());
    let recovered = visible(rig.compute(&decoded, &anchor).unwrap());
    assert_eq!(original.years, recovered.years);
    assert_eq!(original.evidence_refs, recovered.evidence_refs);
    assert_eq!(original.captures, recovered.captures);
    assert!(decode_keystone_input(b"{}").is_err());
    let mut tampered = encoded.clone();
    let index = tampered.iter().position(|byte| *byte == b'K').unwrap();
    tampered[index] = b'J';
    assert!(decode_keystone_input(&tampered).is_err());
}


#[test]
fn decision_declaration_round_trips_and_qualifies_all_144_product_months_at_the_served_cut() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(None, None, false)]);
    let source = oil_catalog();
    let decision = input.clone().with_decision_catalog(source.clone()).unwrap();
    assert_ne!(input.fingerprint().unwrap(), decision.fingerprint().unwrap());
    let restored = decode_keystone_input(&encode_keystone_input(&decision).unwrap()).unwrap();
    assert_eq!(restored, decision);
    let rig = rig.reopen();
    let result = visible(rig.compute(&restored, &anchor).unwrap());
    let checked = result.series.decision().unwrap();
    assert_eq!(checked.catalog, rig.fixture.catalog.pin());
    assert_eq!(checked.required_product_months, 144);
    assert_eq!(checked.complete_since.as_ref().unwrap().revision, 1);
    assert_eq!(checked.expected_seconds + checked.tolerance_seconds, 90_000);
    let changed = input.with_decision_catalog(source.replace("expected_seconds = 86400", "expected_seconds = 86401")).unwrap();
    assert_eq!(rig.compute(&changed, &anchor).unwrap_err().refusal_code(), Some(247));
}

#[test]
fn republished_unchanged_product_values_do_not_refresh_the_keystone_decision() {
    let original = csv(None, None, false);
    let reformatted = String::from_utf8(original.clone()).unwrap().replace("0.000079493647464", "0.0000794936474640").into_bytes();
    assert_ne!(original, reformatted);
    let Setup { rig, input, anchor, .. } = setup_with_publications(vec![original, reformatted],
        vec![AvailabilityTime::at(at(-90_001)), AvailabilityTime::at(at(2))]);
    assert_eq!(visible(rig.compute(&input, &anchor).unwrap()).series.capture().revision, 2);
    let checked = input.with_decision_catalog(oil_catalog()).unwrap();
    assert_eq!(rig.compute(&checked, &anchor).unwrap_err().refusal_code(), Some(241));
}
