use super::*;
use fpline_envelope::{JsonValue, json};

fn object(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    let JsonValue::Object(fields) = value else { panic!("canonical declaration object expected") }; fields
}
fn mutate_declaration(input: &PctInput, change: impl FnOnce(&mut JsonValue)) -> Vec<u8> {
    let mut encoded = json::parse(&encode_pct_input(input).unwrap()).unwrap();
    let fields = object(&mut encoded); let payload = fields.get_mut("payload").unwrap();
    change(payload);
    let checksum = hash(&json::encode(payload).unwrap());
    fields.insert("checksum".into(), JsonValue::string(checksum.to_hex()));
    json::encode(&encoded).unwrap()
}

#[test]
fn actual_tariff_tokens_and_filed_line9_produce_a_signed_durable_pct() {
    let setup = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel);
    let resolved = setup.selected();
    assert_eq!(resolved.cut.sequence(), 3); assert_eq!(resolved.legal_cut.sequence(), 2);
    assert_eq!(resolved.cut.anchor(), resolved.legal_cut.anchor());
    assert_eq!(resolved.cut.at(), resolved.legal_cut.at());
    assert_eq!(resolved.view.status(), "screen-only"); assert!(resolved.view.require_assured().is_err());
    let report = resolved.view.arithmetic();
    assert_eq!(report.rate_change_percent(), Some(Rational::from_integer(5)));
    assert_eq!(report.cos_change_percent(), Some(Rational::from_integer(20)));
    assert_eq!(report.gap_percentage_points(), Some(Rational::from_integer(-15)));
    assert_eq!(report.disposition(), PctDisposition::BelowThreshold);
    assert!(report.reasons().is_empty()); assert_eq!(resolved.filings.len(), 2); assert_eq!(resolved.rates.len(), 2);
    assert_eq!(resolved.rates.iter().map(|rate| rate.token.as_str()).collect::<Vec<_>>(), vec!["100.00", "105.00"]);
    for (index, role) in [PctRole::PriorFiledRate, PctRole::ProposedRate].into_iter().enumerate() {
        let legal = &resolved.legal[&role];
        assert_eq!(legal.selection.cut(), &resolved.legal_cut);
        assert_eq!(legal.selection.segments()[0].view().id(), setup.rates[index]);
        assert_eq!(legal.selection.segments()[0].view().status(), if index == 0 {
            LegalStatus::Final { judicial_review_pending: false }
        } else { LegalStatus::Filed });
        let token = &resolved.rates[index];
        assert_eq!(token.fact, setup.rates[index]); assert_eq!(token.cas_root, setup.source_roots[1 + 2 * index]);
        assert_eq!(token.source_committed.context, ContextId::CellSrc);
        assert_eq!(token.record.company_id, "C001060");
        assert_eq!(token.record_locator.source_sha256, *token.source_sha256.as_bytes());
        assert_eq!(token.field_locator.source_sha256, *token.source_sha256.as_bytes());
        assert_ne!(token.field_locator, token.record_locator);
        assert!(resolved.evidence_refs.contains(&token.source_committed));
    }
    for source in resolved.filings.values() {
        assert_eq!(source.committed.context, ContextId::CellFil);
        assert!(resolved.evidence_refs.contains(&source.committed));
    }
    assert!(resolved.evidence_refs.iter().any(|reference| reference.context == ContextId::CellReg));
    assert!(resolved.evidence_refs.contains(&resolved.mapping_capture.committed));
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let bytes = encode_pct_input(&setup.input).unwrap();
    let decoded = decode_pct_input(&bytes).unwrap();
    assert_eq!(encode_pct_input(&decoded).unwrap(), bytes);
    assert_eq!(decoded.fingerprint().unwrap(), setup.input.fingerprint().unwrap());
    assert!(decoded.spec.earlier_total.selected.is_none() && decoded.spec.later_total.selected.is_none());
    let setup = setup.reopen();
    let replay = visible(setup.compute(&decoded, &setup.anchor).unwrap());
    assert_eq!(replay.view, resolved.view); assert_eq!(replay.evidence_refs, resolved.evidence_refs);
    assert_eq!(replay.input_anchor_digest, resolved.input_anchor_digest);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn exact_cents_and_dollars_reexpression_preserves_the_source_backed_arithmetic() {
    let cents = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel).selected();
    let dollars = setup(100, 105, 100, 120, EtariffRateUnit::DollarsPerBarrel).selected();
    assert_eq!(cents.view.arithmetic(), dollars.view.arithmetic());
    assert_eq!(cents.rates.iter().map(|source| source.token.as_str()).collect::<Vec<_>>(), vec!["100.00", "105.00"]);
    assert_eq!(dollars.rates.iter().map(|source| source.token.as_str()).collect::<Vec<_>>(), vec!["1.00", "1.05"]);
    assert!(cents.rates.iter().all(|source| source.unit == EtariffRateUnit::CentsPerBarrel));
    assert!(dollars.rates.iter().all(|source| source.unit == EtariffRateUnit::DollarsPerBarrel));
}

#[test]
fn an_exact_threshold_tie_and_missing_legal_role_remain_undecidable() {
    let tied = setup(100, 110, 100, 100, EtariffRateUnit::CentsPerBarrel);
    let view = tied.selected().view;
    assert_eq!(view.arithmetic().gap_percentage_points(), Some(Rational::from_integer(10)));
    assert_eq!(view.arithmetic().disposition(), PctDisposition::Undecidable);
    assert_eq!(view.arithmetic().reasons(), &[PctUndecidableReason::ExactThresholdTie]);
    let mut missing = tied.input.clone(); missing.spec.prior_rate = None;
    let view = visible(tied.compute(&missing, &tied.anchor).unwrap()).view;
    assert_eq!(view.arithmetic().disposition(), PctDisposition::Undecidable);
    assert_eq!(view.arithmetic().gap_percentage_points(), None);
    assert_eq!(view.arithmetic().cos_change_percent(), Some(Rational::from_integer(0)));
    assert!(view.arithmetic().reasons().contains(&PctUndecidableReason::MissingInput(PctRole::PriorFiledRate)));
}

#[test]
fn wrong_units_partial_tokens_and_substituted_tariff_records_cannot_supply_rates() {
    let setup = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel);
    for variant in 0..4 {
        let mut input = setup.input.clone();
        let selector = input.spec.proposed_rate.as_mut().unwrap().sources.values_mut().next().unwrap();
        match variant {
            0 => selector.unit = EtariffRateUnit::DollarsPerBarrel,
            1 => selector.token_end -= 3,
            2 => selector.record.record_id += 1,
            _ => selector.source = input.spec.prior_rate.as_ref().unwrap().sources.values().next().unwrap().source,
        }
        assert!(setup.compute(&input, &setup.anchor).is_err());
    }
    let mut wrong_basis = setup.input.clone();
    let basis = &mut wrong_basis.spec.proposed_rate.as_mut().unwrap().denominator;
    *basis = BasisRow::new(basis.id().clone(), Unit::Barrel, BasisDefinition::Liquid(LiqBasis::Gsv60F),
        Source::new("fixture:unadmitted-basis-substitution", hash(b"another source for same basis name")).unwrap()).unwrap();
    assert!(setup.compute(&wrong_basis, &setup.anchor).is_err());
}

#[test]
fn an_actual_different_schedule_line_cannot_be_relabelled_as_filed_line9() {
    let setup = setup_with_line(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel, "8");
    let error = setup.compute(&setup.input, &setup.anchor).unwrap_err();
    assert_eq!(error.refusal_code(), Some(242));
}

#[test]
fn declaration_witness_must_name_the_actual_captured_mapping_content() {
    let setup = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel);
    assert_eq!(setup.input.spec.admission.witness, setup.input.mapping_capture().raw.content_digest);
    let mut forged = setup.input.clone(); forged.spec.admission.witness = hash(b"uncaptured owner mapping witness");
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    assert!(forged.fingerprint().is_err()); assert!(encode_pct_input(&forged).is_err());
    assert!(setup.compute(&forged, &setup.anchor).is_err());
    let bytes = mutate_declaration(&setup.input, |payload| {
        object(object(payload).get_mut("admission").unwrap()).insert("witness".into(),
            JsonValue::string(forged.spec.admission.witness.to_hex()));
    });
    assert!(decode_pct_input(&bytes).is_err());
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn canonical_decode_rejects_unknown_operands_even_with_a_recomputed_checksum() {
    let setup = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel);
    for name in ["unknown_owner_flag", "prior_rate_value", "earlier_cos", "later_cos"] {
        let bytes = mutate_declaration(&setup.input, |payload| {
            object(payload).insert(name.into(), JsonValue::unsigned(1));
        });
        assert!(decode_pct_input(&bytes).is_err());
    }
    let numeric_rate = mutate_declaration(&setup.input, |payload| {
        object(object(payload).get_mut("proposed_rate").unwrap()).insert("value".into(), JsonValue::string("1.05"));
    });
    assert!(decode_pct_input(&numeric_rate).is_err());
    let selected_filing = mutate_declaration(&setup.input, |payload| {
        object(object(payload).get_mut("earlier_total").unwrap()).insert("selected".into(), JsonValue::Null);
    });
    assert!(decode_pct_input(&selected_filing).is_err());
    let mut corrupt = json::parse(&encode_pct_input(&setup.input).unwrap()).unwrap();
    object(&mut corrupt).insert("checksum".into(), JsonValue::string(hash(b"incorrect declaration checksum").to_hex()));
    assert!(decode_pct_input(&json::encode(&corrupt).unwrap()).is_err());
}

#[test]
fn revoked_tariff_text_or_field_permission_hides_corrupt_sources_before_diagnostics() {
    for revoke in 0..3 {
        let mut setup = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel);
        let result = setup.selected();
        let source = result.rates.iter().find(|rate| rate.role == PctRole::ProposedRate).unwrap().source_sha256;
        let mut removed = 0;
        for grant in &mut setup.rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                removed += usize::from(match revoke {
                    0 => grant.fields.remove(&id(PCT_RATE_FIELD)),
                    1 => grant.forms.remove(&DisclosureForm::FreeText),
                    _ => false,
                });
            }
        }
        if revoke == 2 {
            for (right, usage) in &mut setup.rig.fixture.usage.sources {
                if right.source.as_bytes() == source.as_bytes() {
                    removed += usize::from(usage.fields.remove(&id(PCT_RATE_FIELD)));
                }
            }
        }
        assert!(removed > 0); setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
        assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
        // Damage a different authority's raw source as well. Every source's
        // metadata guard must finish before any filing or tariff body is read.
        let withheld = BTreeSet::from([setup.source_roots[3], setup.source_roots[9]]);
        for &root in &withheld {
            let path = setup.rig.node.cas().root_path(root);
            std::fs::rename(&path, path.with_extension("withheld")).unwrap();
            assert!(setup.rig.node.cas().get_verified(root).is_err());
        }
        assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        setup = setup.reopen();
        assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        let expected_roots: BTreeSet<_> = roots.difference(&withheld).copied().collect();
        assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &expected_roots);
    }
}

#[test]
fn a_filing_grant_cannot_be_promoted_to_a_tariff_text_grant_or_cross_world_scope() {
    let mut setup = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel);
    let expected = setup.selected().view;
    // Page700 sources only need their typed contract; they do not acquire a
    // tariff-text requirement because their totals participate in this screen.
    let filing_sources = setup.input.spec.earlier_total.binding.source_sha256s.iter()
        .chain(&setup.input.spec.later_total.binding.source_sha256s).copied().collect::<BTreeSet<_>>();
    for grant in &mut setup.rig.fixture.current_rights {
        if filing_sources.iter().any(|source| source.as_bytes() == grant.source.source.as_bytes()) {
            grant.forms.remove(&DisclosureForm::FreeText); grant.fields.remove(&id(PCT_RATE_FIELD));
        }
    }
    for (source, usage) in &mut setup.rig.fixture.usage.sources {
        if filing_sources.iter().any(|pin| pin.as_bytes() == source.source.as_bytes()) {
            usage.fields.remove(&id(PCT_RATE_FIELD));
        }
    }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
    assert_eq!(setup.selected().view, expected);
    let mut foreign = setup.scope.clone(); foreign.world = WorldId::parse("shp.other").unwrap();
    assert!(setup.rig.node.resolve_pct_input(&setup.rig.credential, 501, &foreign, &setup.input, &setup.anchor,
        &registry(), &setup.rig.fixture.context()).is_err());
}
