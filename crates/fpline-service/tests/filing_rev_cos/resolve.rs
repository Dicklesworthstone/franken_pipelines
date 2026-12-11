use super::*;
use fpline_envelope::{JsonValue, json};

fn object(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    let JsonValue::Object(fields) = value else { panic!("canonical declaration object expected") }; fields
}
fn array(value: &mut JsonValue) -> &mut Vec<JsonValue> {
    let JsonValue::Array(rows) = value else { panic!("canonical declaration array expected") }; rows
}
fn mutate_declaration(input: &RevCosInput, change: impl FnOnce(&mut JsonValue)) -> Vec<u8> {
    let mut encoded = json::parse(&encode_rev_cos_input(input).unwrap()).unwrap();
    let fields = object(&mut encoded); let payload = fields.get_mut("payload").unwrap();
    change(payload); let checksum = hash(&json::encode(payload).unwrap());
    fields.insert("checksum".into(), JsonValue::string(checksum.to_hex())); json::encode(&encoded).unwrap()
}
fn first_selector(input: &mut RevCosInput) -> &mut EtariffClauseSelector {
    input.spec.basis[0].instruments.values_mut().next().unwrap().values_mut().next().unwrap()
}

#[test]
fn actual_filed_dollars_and_decoded_clause_evidence_produce_durable_explained_ratios() {
    for (year, revenue, ratio) in [(2024, "84.00", Rational::new(21, 25).unwrap()),
        (2025, "83.50", Rational::new(167, 200).unwrap())]
    {
        let setup = setup(year, revenue, Some("100.00"), negotiated(revenue, year));
        let resolved = setup.selected();
        assert_eq!(resolved.cut.sequence(), 3); assert_eq!(resolved.legal_cut.sequence(), 1);
        assert_eq!(resolved.cut.anchor(), resolved.legal_cut.anchor()); assert_eq!(resolved.cut.at(), resolved.legal_cut.at());
        assert_eq!(resolved.view.ratio(), &RevenueRatio::Exact(ratio));
        assert_eq!(resolved.view.state(), RevenueCosState::ExplainedNonIndexed);
        assert_eq!(resolved.view.status(), "screen-only"); assert!(resolved.view.require_assured().is_err());
        let coverage = resolved.view.coverage().as_ref().unwrap();
        assert_eq!(coverage.confirmed_shares[&RateBasisKind::Negotiated], Rational::ONE);
        assert_eq!(coverage.unknown.minor(), 0); assert_eq!(coverage.conflicted.minor(), 0);
        assert_eq!(resolved.view.basis()[0].application, RevenueBasisApplication::ExcludedFromIndexRecipe);
        assert_eq!(resolved.filings.len(), 3); assert_eq!(resolved.clauses.len(), 1);
        let clause = &resolved.clauses[0];
        assert_eq!(clause.fact, setup.facts[0]); assert_eq!(clause.text, setup.clause_text[0]);
        assert_eq!(clause.text_sha256, sha(clause.text.as_bytes())); assert_ne!(clause.text_sha256, clause.source_sha256);
        assert_eq!(clause.cas_root, setup.source_roots[3]); assert_eq!(clause.record.company_id, "C001060");
        assert_eq!(clause.record_locator.source_sha256, *clause.source_sha256.as_bytes());
        assert_eq!(clause.field_locator.source_sha256, *clause.source_sha256.as_bytes());
        assert_ne!(clause.field_locator, clause.record_locator);
        assert!(clause.text_start > 0); assert_eq!(clause.text_end - clause.text_start, clause.text.len());
        assert!(clause.text.contains('&')); assert!(!clause.text.contains("&amp;"));
        assert!(resolved.evidence_refs.contains(&clause.source_committed));
        for selected in resolved.legal.values().flat_map(BTreeMap::values) {
            assert_eq!(selected.selection.cut(), &resolved.legal_cut);
            assert_eq!(selected.selection.segments()[0].view().status(), LegalStatus::Final { judicial_review_pending: false });
        }
        for source in resolved.filings.values() {
            assert_eq!(source.committed.context, ContextId::CellFil);
            assert!(resolved.evidence_refs.contains(&source.committed));
        }
        assert!(resolved.evidence_refs.iter().any(|reference| reference.context == ContextId::CellReg));
        assert!(resolved.evidence_refs.contains(&resolved.mapping_capture.committed));
        let bytes = encode_rev_cos_input(&setup.input).unwrap(); let decoded = decode_rev_cos_input(&bytes).unwrap();
        assert_eq!(encode_rev_cos_input(&decoded).unwrap(), bytes);
        let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
        let setup = setup.reopen(); let replay = visible(setup.compute(&decoded, &setup.anchor).unwrap());
        assert_eq!(replay.view, resolved.view); assert_eq!(replay.input_anchor_digest, resolved.input_anchor_digest);
        assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    }
}

#[test]
fn same_endpoint_items_and_midyear_basis_changes_keep_evidenced_revenue_coverage() {
    let mut first = planned("item-a-first", RateBasisKind::Negotiated, Some("30"), 2025);
    first.item = "item-a"; first.period = TimeInterval::new(date(2025, 1, 1), date(2025, 7, 1)).unwrap();
    let mut second = planned("item-a-second", RateBasisKind::Index, Some("20"), 2025);
    second.item = "item-a"; second.period = TimeInterval::new(date(2025, 7, 1), date(2026, 1, 1)).unwrap();
    let setup = setup(2025, "100", Some("80"), vec![first, second, planned("item-b", RateBasisKind::Index, Some("40"), 2025)]);
    let resolved = setup.selected();
    assert_eq!(resolved.cut.sequence(), 5); assert_eq!(resolved.legal_cut.sequence(), 3);
    assert_eq!(resolved.view.ratio(), &RevenueRatio::Exact(Rational::new(5, 4).unwrap()));
    assert_eq!(resolved.view.state(), RevenueCosState::ReportOnly);
    let coverage = resolved.view.coverage().as_ref().unwrap();
    assert_eq!(coverage.confirmed_shares[&RateBasisKind::Negotiated], Rational::new(3, 10).unwrap());
    assert_eq!(coverage.confirmed_shares[&RateBasisKind::Index], Rational::new(3, 5).unwrap());
    assert_eq!(coverage.unknown_share, Rational::new(1, 10).unwrap());
    assert_eq!(resolved.filings.len(), 5); assert_eq!(resolved.clauses.len(), 3);
    assert_eq!(resolved.view.basis().iter().filter(|row| row.application == RevenueBasisApplication::IndexedMovementNeedsOwnScreen).count(), 2);
    let mut permuted = setup.input.clone(); permuted.spec.basis.reverse();
    assert_eq!(permuted.fingerprint().unwrap(), setup.input.fingerprint().unwrap());
    assert_eq!(visible(setup.compute(&permuted, &setup.anchor).unwrap()).view, resolved.view);
}

#[test]
fn unknown_conflicted_missing_and_unallocated_basis_never_become_confirmed_revenue() {
    let mut unknown = planned("unknown", RateBasisKind::Index, Some("20"), 2025);
    unknown.disposition = RateBasisDisposition::Unresolved { reason: RateBasisUnresolvedReason::Unrecognized,
        detail: "synthetic source tag does not establish a basis".into() };
    let mut conflict = planned("conflicted", RateBasisKind::Index, Some("10"), 2025);
    conflict.disposition = RateBasisDisposition::Conflicted { reason: "synthetic owner interpretations conflict".into() };
    let setup = setup(2025, "100", Some("100"), vec![planned("known", RateBasisKind::Negotiated, Some("50"), 2025), unknown, conflict]);
    let resolved = setup.selected(); let coverage = resolved.view.coverage().as_ref().unwrap();
    assert_eq!(coverage.confirmed_shares[&RateBasisKind::Negotiated], Rational::new(1, 2).unwrap());
    assert_eq!(coverage.conflicted_share, Rational::new(1, 10).unwrap());
    assert_eq!(coverage.unknown_share, Rational::new(2, 5).unwrap());
    assert_eq!(resolved.view.state(), RevenueCosState::ReportOnly);
    let mut missing = setup.input.clone(); missing.spec.basis.clear();
    assert_eq!(setup.compute(&missing, &setup.anchor).unwrap_err().refusal_code(), Some(272));
    let mut citation_only = setup.input.clone();
    for row in &mut citation_only.spec.basis { row.revenue = None; }
    let unresolved = visible(setup.compute(&citation_only, &setup.anchor).unwrap());
    assert_eq!(unresolved.view.coverage(), &Err(RevenueCoverageUnavailable::NoUsableRevenueDeterminants));
    assert_eq!(unresolved.view.state(), RevenueCosState::ReportOnly);
}

#[test]
fn an_actual_nil_or_zero_denominator_stays_undecidable_and_exact_reexpression_is_invariant() {
    let absent = setup(2025, "84", None, negotiated("84", 2025)).selected();
    assert!(matches!(absent.view.ratio(), RevenueRatio::Undecidable {
        filed_cos: Some(RevenueUnavailable::ReportedNil(reason)), zero_denominator: false, ..
    } if reason.as_str() == "xsi-nil"));
    assert_eq!(absent.view.state(), RevenueCosState::Undecidable);
    let zero = setup(2025, "84", Some("0.00"), negotiated("84", 2025)).selected();
    assert!(matches!(zero.view.ratio(), RevenueRatio::Undecidable { zero_denominator: true, .. }));
    let integer = setup(2025, "84", Some("100"), negotiated("84", 2025)).selected();
    let decimal = setup(2025, "84.00", Some("100.00"), negotiated("84.00", 2025)).selected();
    assert_eq!(integer.view.ratio(), decimal.view.ratio()); assert_eq!(integer.view.coverage(), decimal.view.coverage());
}

#[test]
fn actual_wrong_schedule_currency_unit_and_period_cannot_be_relabelled_as_annual_usd() {
    for (variant, code) in [(Variation::RevenueLine11, 242), (Variation::CosLine8, 242),
        (Variation::CosCad, 182), (Variation::CosEnergy, 184), (Variation::CosHalfYear, 103)]
    {
        let setup = setup_with_variant(2025, "84", Some("100"), negotiated("84", 2025), variant);
        assert_eq!(setup.compute(&setup.input, &setup.anchor).unwrap_err().refusal_code(), Some(code));
    }
}

#[test]
fn independent_dbf_maps_cannot_count_the_same_physical_field_as_distinct_operands() {
    let control = setup_filing(2025, negotiated("84", 2025), Filing::dbf(None)).selected();
    assert_eq!(control.view.ratio(), &RevenueRatio::Exact(Rational::new(21, 25).unwrap()));
    assert_eq!(control.view.state(), RevenueCosState::ExplainedNonIndexed);
    for aliased in ["cos", "negotiated"] {
        let filing = Filing::dbf(Some(aliased));
        let provenance = |name| filing.extracted.iter().find(|(key, _)| key == name).unwrap().1.provenance_for_storage();
        let revenue = provenance("revenue"); let alias = provenance(aliased);
        assert_ne!(revenue.address, alias.address); assert_ne!(revenue.mapping_sha256, alias.mapping_sha256);
        let (ExtractionCoordinate::Dbf { byte_range: left, .. }, ExtractionCoordinate::Dbf { byte_range: right, .. })
            = (&revenue.coordinate, &alias.coordinate) else { panic!("actual DBF source coordinates required") };
        assert_eq!(left, right); assert_eq!(revenue.source_sha256, alias.source_sha256);
        let setup = setup_filing(2025, negotiated("84", 2025), filing);
        let error = setup.compute(&setup.input, &setup.anchor).unwrap_err();
        assert_eq!(error.refusal_code(), Some(103));
        assert!(matches!(error, RevCosInputError::Screen(RevenueCosError::SupportMismatch(
            "revenue/COS operands reuse a physical source cell"))));
    }
}

#[test]
fn exact_clause_text_record_source_and_utf8_boundaries_are_required() {
    let setup = setup(2025, "84", Some("100"), negotiated("84", 2025));
    for variant in 0..5 {
        let mut input = setup.input.clone(); let selector = first_selector(&mut input);
        match variant {
            0 => selector.text_end -= 1,
            1 => selector.record.record_id += 1,
            2 => selector.source = sha(MAPPING),
            3 => selector.text_start = 10, // second byte of the decoded preamble's α
            _ => selector.text_start = 0,
        }
        assert!(setup.compute(&input, &setup.anchor).is_err());
    }
    let mut no_version = setup.input.clone();
    let versions = no_version.spec.basis[0].instruments.values_mut().next().unwrap();
    let selector = versions.remove(&setup.facts[0]).unwrap();
    versions.insert(LegalFactId::parse(&format!("lf_{}", hash(b"unadmitted legal version"))).unwrap(), selector);
    assert!(setup.compute(&no_version, &setup.anchor).is_err());
}

#[test]
fn canonical_declarations_reject_forged_witnesses_operands_profiles_and_nested_duplicates() {
    let setup = setup(2025, "84", Some("100"), negotiated("84", 2025));
    let mut forged = setup.input.clone(); forged.spec.admission.witness = hash(b"uncaptured mapping witness");
    assert!(forged.fingerprint().is_err()); assert!(encode_rev_cos_input(&forged).is_err());
    assert!(setup.compute(&forged, &setup.anchor).is_err());
    let bytes = mutate_declaration(&setup.input, |payload| {
        object(object(payload).get_mut("admission").unwrap()).insert("witness".into(), JsonValue::string(forged.spec.admission.witness.to_hex()));
    });
    assert!(decode_rev_cos_input(&bytes).is_err());
    for key in ["unknown_owner_flag", "revenue_value", "cos_value", "legal_status", "qualified"] {
        let bytes = mutate_declaration(&setup.input, |payload| { object(payload).insert(key.into(), JsonValue::unsigned(1)); });
        assert!(decode_rev_cos_input(&bytes).is_err());
    }
    for key in ["selected", "value", "source_verified"] {
        let bytes = mutate_declaration(&setup.input, |payload| {
            object(object(payload).get_mut("revenue").unwrap()).insert(key.into(), JsonValue::Null);
        });
        assert!(decode_rev_cos_input(&bytes).is_err());
    }
    let bytes = mutate_declaration(&setup.input, |payload| {
        object(payload).insert("basis_profile".into(), JsonValue::string("production-classifier"));
    });
    assert!(decode_rev_cos_input(&bytes).is_err());
    let duplicate = mutate_declaration(&setup.input, |payload| {
        let rows = array(object(payload).get_mut("basis").unwrap()); rows.push(rows[0].clone());
    });
    assert!(decode_rev_cos_input(&duplicate).is_err());
    let duplicate_source = mutate_declaration(&setup.input, |payload| {
        let row = &mut array(object(payload).get_mut("basis").unwrap())[0];
        let instrument = &mut array(object(row).get_mut("instruments").unwrap())[0];
        let sources = array(object(instrument).get_mut("sources").unwrap()); sources.push(sources[0].clone());
    });
    assert!(decode_rev_cos_input(&duplicate_source).is_err());
    let mut corrupt = json::parse(&encode_rev_cos_input(&setup.input).unwrap()).unwrap();
    object(&mut corrupt).insert("checksum".into(), JsonValue::string(hash(b"incorrect checksum").to_hex()));
    assert!(decode_rev_cos_input(&json::encode(&corrupt).unwrap()).is_err());
    let mut fingerprints = BTreeSet::new();
    for tag in [None, Some(String::new()), Some(" \t ".into())] {
        let mut input = setup.input.clone(); first_selector(&mut input).original_tag = tag.clone();
        assert!(fingerprints.insert(input.fingerprint().unwrap()));
        let mut restored = decode_rev_cos_input(&encode_rev_cos_input(&input).unwrap()).unwrap();
        assert_eq!(first_selector(&mut restored).original_tag, tag);
    }
}

#[test]
fn current_clause_permissions_hide_damaged_legal_and_filing_sources_before_diagnostics() {
    for revoke in 0..3 {
        let mut setup = setup(2025, "84", Some("100"), negotiated("84", 2025));
        let source = setup.selected().clauses[0].source_sha256; let mut removed = 0;
        for grant in &mut setup.rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                removed += usize::from(match revoke {
                    0 => grant.fields.remove(&id(REV_COS_CLAUSE_FIELD)),
                    1 => grant.forms.remove(&DisclosureForm::FreeText),
                    _ => false,
                });
            }
        }
        if revoke == 2 {
            for (right, usage) in &mut setup.rig.fixture.usage.sources {
                if right.source.as_bytes() == source.as_bytes() { removed += usize::from(usage.fields.remove(&id(REV_COS_CLAUSE_FIELD))); }
            }
        }
        assert!(removed > 0); setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
        assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
        let withheld = BTreeSet::from([setup.source_roots[1], setup.source_roots[3]]);
        for &root in &withheld {
            let path = setup.rig.node.cas().root_path(root); std::fs::rename(&path, path.with_extension("withheld")).unwrap();
            assert!(setup.rig.node.cas().get_verified(root).is_err());
        }
        assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        setup = setup.reopen(); assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        let expected_roots: BTreeSet<_> = roots.difference(&withheld).copied().collect();
        assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &expected_roots);
    }
}

#[test]
fn filing_grants_remain_typed_and_authenticated_world_scope_cannot_be_substituted() {
    let mut setup = setup(2025, "84", Some("100"), negotiated("84", 2025)); let expected = setup.selected().view;
    let sources = setup.input.spec.revenue.binding.source_sha256s.clone();
    for grant in &mut setup.rig.fixture.current_rights {
        if sources.iter().any(|source| source.as_bytes() == grant.source.source.as_bytes()) {
            grant.forms.remove(&DisclosureForm::FreeText); grant.fields.remove(&id(REV_COS_CLAUSE_FIELD));
        }
    }
    for (source, usage) in &mut setup.rig.fixture.usage.sources {
        if sources.iter().any(|pin| pin.as_bytes() == source.source.as_bytes()) { usage.fields.remove(&id(REV_COS_CLAUSE_FIELD)); }
    }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
    assert_eq!(setup.selected().view, expected);
    let mut foreign = setup.scope.clone(); foreign.world = WorldId::parse("shp.other").unwrap();
    assert!(setup.rig.node.resolve_rev_cos_input(&setup.rig.credential, 501, &foreign, &setup.input, &setup.anchor,
        &registry(), &setup.rig.fixture.context()).is_err());
}
