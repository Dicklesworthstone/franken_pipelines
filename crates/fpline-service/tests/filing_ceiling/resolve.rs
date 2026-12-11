use super::*;
use fpline_envelope::{JsonValue, json};

fn prior_ceiling(input: &mut CeilingInput) -> &mut CeilingPriceSpec {
    let CeilingSeedSpec::Indexed { prior_ceiling, .. } = &mut input.spec.seed else { panic!("indexed fixture") };
    prior_ceiling.as_mut()
}

#[test]
fn actual_notice_bls_and_tariff_sources_preserve_distinct_prices_and_native_cuts_after_restart() {
    let setup = setup(Case::default());
    let result = setup.selected();
    assert_eq!(result.cut.sequence(), 1);
    assert_eq!(result.legal_cut.sequence(), 6);
    assert!(result.source_cut.sequence() > result.legal_cut.sequence());
    assert_eq!(result.cut.anchor(), result.legal_cut.anchor());
    assert_eq!(result.cut.anchor(), result.source_cut.anchor());
    assert_eq!(result.cut.at(), result.legal_cut.at());
    assert_eq!(result.cut.at(), result.source_cut.at());
    assert_eq!(result.view.interpretation_cut, result.cut);
    assert_eq!(result.view.cut, result.legal_cut);
    assert_eq!(result.view.prior_ceiling.as_ref().unwrap().units(), 13_906);
    assert_eq!(result.view.prior_filed_rate.as_ref().unwrap().units(), 3_200);
    assert_eq!(result.view.proposed_rate.as_ref().unwrap().units(), 14_184);
    let calculation = result.view.calculation.as_ref().unwrap();
    assert_eq!(calculation.multiplier().mantissa(), 1_019_976);
    assert_eq!(calculation.single_value().unwrap().units(), 14_184);
    assert_eq!(result.view.comparison, CeilingComparison::WithinCeiling);
    assert_eq!(result.view.change, MovementChange::Increase);
    assert_eq!(result.view.status(), "screen-only");
    assert!(result.view.require_assured().is_err());
    result.view.require_ceiling_rules().unwrap();
    let notice = result.notice.as_ref().unwrap();
    assert_eq!(notice.view.published_millionths, 1_019_976);
    assert_eq!(notice.reconstruction.matched_published_millionths().unwrap(), 1_019_976);
    assert_eq!(notice.cut, result.cut); assert_eq!(notice.legal_cut, result.legal_cut);
    assert_eq!(notice.source_cut, result.source_cut);
    assert_eq!(notice.selection.cut(), &result.legal_cut);
    assert_eq!(result.rates.len(), 3); assert_eq!(result.clauses.len(), 2);
    for (role, expected) in [(CeilingPriceRole::PriorCeiling, "139.06"),
        (CeilingPriceRole::PriorRate, "32.00"), (CeilingPriceRole::ProposedRate, "141.84")]
    {
        let rate = result.rates.iter().find(|rate| rate.role == role).unwrap();
        assert_eq!(rate.token, expected);
        assert_eq!(rate.source_committed.context, ContextId::CellSrc);
        assert!(result.evidence_refs.contains(&rate.source_committed));
        assert_eq!(result.legal[&role].selection.cut(), &result.legal_cut);
    }
    assert!(result.clauses.iter().all(|clause| clause.text.contains('&') && !clause.text.contains("&amp;")));
    let encoded = encode_ceiling_input(&setup.input).unwrap();
    let decoded = decode_ceiling_input(&encoded).unwrap();
    assert_eq!(encode_ceiling_input(&decoded).unwrap(), encoded);
    assert_eq!(decoded.fingerprint().unwrap(), setup.input.fingerprint().unwrap());
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let setup = setup.reopen();
    let replay = visible(setup.compute(&decoded, &setup.anchor).unwrap());
    assert_eq!(replay.view.fingerprint, result.view.fingerprint);
    assert_eq!(replay.input_anchor_digest, result.input_anchor_digest);
    assert_eq!(replay.evidence_refs, result.evidence_refs);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads);
    assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn one_millionth_notice_mismatch_refuses_even_when_the_rounded_ceiling_would_be_unchanged() {
    let matched = setup(Case::default()).selected();
    assert_eq!(matched.view.calculation.as_ref().unwrap().single_value().unwrap().units(), 14_184);
    // Both 1.019975 and 1.019976 round 139.06 cents to 141.84 cents. The
    // independent monthly reconstruction still requires the exact notice factor.
    let unmatched = setup(Case { published: "1.019975", ..Case::default() });
    assert!(unmatched.compute(&unmatched.input, &unmatched.anchor).is_err());
}

#[test]
fn source_derived_breach_and_missing_decrease_have_distinct_rule_failures() {
    let breach = setup(Case { prior_ceiling: 10_000, prior_rate: 10_000, proposed: Some(12_000),
        recent: "110.000000", published: "1.100000" }).selected();
    assert_eq!(breach.view.calculation.as_ref().unwrap().single_value().unwrap().units(), 11_000);
    assert_eq!(breach.view.comparison, CeilingComparison::AboveCeiling);
    assert_eq!(breach.view.require_ceiling_rules().unwrap_err().refusal_code(), Some(706));
    let decrease = setup(Case { prior_ceiling: 10_000, prior_rate: 10_000, proposed: None,
        recent: "90.000000", published: "0.900000" }).selected();
    assert_eq!(decrease.view.calculation.as_ref().unwrap().single_value().unwrap().units(), 9_000);
    assert_eq!(decrease.view.change, MovementChange::DecreaseRequired);
    assert_eq!(decrease.view.decrease, DecreaseDisposition::Missing { due: date(2025, 7, 1) });
    assert_eq!(decrease.view.require_ceiling_rules().unwrap_err().refusal_code(), Some(707));
    assert_eq!(decrease.view.prior_filed_rate.as_ref().unwrap().units(), 10_000);
}

#[test]
fn missing_notice_and_missing_basis_remain_explicit_refusals() {
    let setup = setup(Case::default());
    let mut missing = setup.input.clone(); missing.spec.notice = None;
    assert_eq!(setup.compute(&missing, &setup.anchor).unwrap_err().refusal_code(), Some(221));
    let mut missing = setup.input.clone(); missing.spec.basis.instruments.clear();
    assert_eq!(setup.compute(&missing, &setup.anchor).unwrap_err().refusal_code(), Some(272));
}

#[test]
fn selected_price_roles_complete_tokens_record_identity_and_notice_clause_hash_are_bound() {
    let setup = setup(Case::default());
    for fault in 0..5 {
        let mut changed = setup.input.clone();
        match fault {
            0 => {
                let CeilingSeedSpec::Indexed { prior_ceiling, prior_rate, .. } = &mut changed.spec.seed else { unreachable!() };
                *prior_ceiling = Box::new(prior_rate.clone());
            }
            1 => prior_ceiling(&mut changed).sources.values_mut().next().unwrap().unit = EtariffRateUnit::DollarsPerBarrel,
            2 => prior_ceiling(&mut changed).sources.values_mut().next().unwrap().token_start += 1,
            3 => prior_ceiling(&mut changed).sources.values_mut().next().unwrap().record.record_id += 1,
            _ => changed.spec.notice.as_mut().unwrap().spec.versions.values_mut().next().unwrap().clause.end -= 1,
        }
        assert!(setup.compute(&changed, &setup.anchor).is_err(), "unbound source fault {fault} was accepted");
    }
}

#[test]
fn original_interpretation_caps_cannot_be_replaced_with_source_or_legal_sequences() {
    let setup = setup(Case::default()); let selected = setup.selected();
    for cap in [selected.legal_cut.sequence(), selected.source_cut.sequence()] {
        let mut changed = setup.input.clone();
        changed.spec.cut = QueryCut::new(changed.spec.cut.anchor().clone(), cap, changed.spec.cut.at()).unwrap();
        assert_eq!(setup.compute(&changed, &setup.anchor).unwrap_err().refusal_code(), Some(208));
        let mut changed = setup.input.clone(); changed.spec.admission.sequence = cap;
        assert_eq!(setup.compute(&changed, &setup.anchor).unwrap_err().refusal_code(), Some(208));
    }
    // Initial rates consume no notice, so the movement's own original
    // interpretation boundary must enforce these limits independently.
    let mut initial = setup.input.clone();
    initial.spec.seed = CeilingSeedSpec::InitialRate { rate: initial.spec.proposed_rate.take().unwrap() };
    initial.spec.notice = None;
    let baseline = visible(setup.compute(&initial, &setup.anchor).unwrap());
    assert_eq!(baseline.view.change, MovementChange::InitialBase);
    assert_eq!(baseline.view.reset_base.as_ref().unwrap().units(), 14_184);
    for (sequence, instant, availability) in [
        (0, initial.spec.cut.at(), initial.spec.admission.available_to_decider),
        (1, Instant::from_unix_seconds(initial.spec.cut.at().unix_seconds() - 1), initial.spec.admission.available_to_decider),
        (1, at(100), AvailabilityTime::at(at(100))),
    ] {
        let mut changed = initial.clone();
        changed.spec.cut = QueryCut::new(changed.spec.cut.anchor().clone(), sequence, instant).unwrap();
        changed.spec.policy = FilingVintagePolicy::LatestAsKnownAt(instant);
        changed.spec.admission.available_to_decider = availability;
        assert_eq!(setup.compute(&changed, &setup.anchor).unwrap_err().refusal_code(), Some(208));
    }
}

#[test]
fn canonical_source_declarations_reject_added_numeric_operands_and_changed_capture_witness() {
    let setup = setup(Case::default());
    let extra_fields: Vec<&str> = ["prior_units", "multiplier_millionths", "assured"]
        .into_iter()
        .chain(fpline_registry::canonical::CanonicalFlags::embedded().flags().iter().map(|flag| flag.name.as_str()))
        .collect();
    for field in extra_fields {
        let mut document = json::parse(&encode_ceiling_input(&setup.input).unwrap()).unwrap();
        let JsonValue::Object(envelope) = &mut document else { panic!("declaration envelope") };
        let payload = envelope.get_mut("payload").unwrap();
        let JsonValue::Object(fields) = payload else { panic!("source-only declaration payload") };
        fields.insert(field.into(), JsonValue::string("1"));
        let checksum = hash(&json::encode(payload).unwrap());
        envelope.insert("checksum".into(), JsonValue::string(checksum.to_hex()));
        assert!(decode_ceiling_input(&json::encode(&document).unwrap()).is_err());
    }
    let mut changed = setup.input.clone(); changed.spec.admission.witness = hash(b"uncaptured mapping");
    assert!(encode_ceiling_input(&changed).is_err());
    assert!(setup.compute(&changed, &setup.anchor).is_err());
}

#[test]
fn revoked_current_notice_or_tariff_permission_hides_all_corrupt_inputs_before_diagnostics() {
    for revoke in 0..3 {
        let mut setup = setup(Case::default()); setup.selected();
        let source = if revoke == 0 { setup.notice_source } else { setup.rate_source };
        let field = if revoke == 0 { NOTICE_TEXT_FIELD } else { CEILING_SOURCE_FIELD };
        let mut removed = 0;
        for grant in &mut setup.rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                removed += usize::from(match revoke {
                    0 => grant.forms.remove(&DisclosureForm::FreeText),
                    1 => grant.fields.remove(&id(field)),
                    _ => false,
                });
            }
        }
        if revoke == 2 {
            for (right, usage) in &mut setup.rig.fixture.usage.sources {
                if right.source.as_bytes() == source.as_bytes() {
                    removed += usize::from(usage.fields.remove(&id(field)));
                }
            }
        }
        assert!(removed > 0);
        setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
        assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
        // Notice, BLS and the other authority's tariff all become unreadable.
        // A denied input must win before any of those bodies is opened.
        let withheld = BTreeSet::from([setup.source_roots[2], setup.source_roots[3], setup.source_roots[11]]);
        for &root in &withheld {
            let path = setup.rig.node.cas().root_path(root);
            std::fs::rename(&path, path.with_extension("withheld")).unwrap();
            assert!(setup.rig.node.cas().get_verified(root).is_err());
        }
        assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        setup = setup.reopen();
        assert!(matches!(setup.compute(&setup.input, &setup.anchor).unwrap(), Projected::NotFound));
        let expected_roots: BTreeSet<_> = roots.difference(&withheld).copied().collect();
        assert_eq!(setup.rig.node.ledger().all_heads(), heads);
        assert_eq!(setup.rig.node.cas().published_roots(), &expected_roots);
    }
}
