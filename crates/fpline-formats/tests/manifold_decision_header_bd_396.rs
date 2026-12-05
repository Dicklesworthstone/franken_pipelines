//! `BD-396` M0 Manifold common decision header schema tests (`§§26.2–26.3`, `D-40`, `BDF-094`).
//!
//! Covers all 18 named `BD-396` PR4 cases: eight-family round-trips (`rcd`..`stp`),
//! `282 Hindsight`, `283 MissingDoNothing`, `285 ScenarioSetMismatch`, `286 ValueWithoutCapture`,
//! D-40 owner/system value serialization separation, legality removal guards, `uu`/`amb_`/`dsc_`
//! bindings, metamorphic key/map-order invariance, and fail-closed wire decoding.

use std::collections::BTreeMap;

use fpline_formats::decision_header::{
    AlternativeKind, AlternativeStatsSlot, CaptureAttribution, DecisionAlternative, DecisionFamily,
    DecisionHeaderError, FlipEntry, HeaderRefusalItem, KnowledgeState, LegalitySummary,
    ManifoldDecisionHeader, RegisteredForecastRef, RemovedAlternative, UnmodelledFlipMargin,
    ValueClass, ValueTerm, VoiEntry,
};

fn base_header(family: DecisionFamily) -> ManifoldDecisionHeader {
    let sc = "scen_2026_q4_base".to_owned();
    let mut do_nothing_stats = AlternativeStatsSlot::empty_for_scenario(&sc);
    do_nothing_stats.owner_pv_mean = Some("100.00".into());
    do_nothing_stats.owner_pv_p10 = Some("80.00".into());
    do_nothing_stats.owner_pv_p50 = Some("99.50".into());
    do_nothing_stats.owner_pv_p90 = Some("121.25".into());
    do_nothing_stats.cvar_owner_pv = Some("72.40".into());
    do_nothing_stats.regret_mean = Some("8.10".into());
    do_nothing_stats.regret_max = Some("24.00".into());
    do_nothing_stats.selection_frequency = Some("0.22".into());
    do_nothing_stats.tail_loss_summary = Some("-27.60".into());
    do_nothing_stats.system_value_pv = Some("145.00".into());

    let mut action_stats = AlternativeStatsSlot::empty_for_scenario(&sc);
    action_stats.owner_pv_mean = Some("118.40".into());
    action_stats.owner_pv_p10 = Some("91.00".into());
    action_stats.owner_pv_p50 = Some("117.00".into());
    action_stats.owner_pv_p90 = Some("146.75".into());
    action_stats.cvar_owner_pv = Some("84.10".into());
    action_stats.regret_mean = Some("3.25".into());
    action_stats.regret_max = Some("11.00".into());
    action_stats.selection_frequency = Some("0.78".into());
    action_stats.tail_loss_summary = Some("-15.90".into());
    action_stats.system_value_pv = Some("162.50".into());

    let mut metadata = BTreeMap::new();
    metadata.insert("asset".into(), "corridor-alpha".into());
    metadata.insert("tariff_filing".into(), "RP26-104".into());

    let mut hdr = ManifoldDecisionHeader {
        schema_version: 1,
        record_id: None,
        family,
        question: format!(
            "Should operator execute {:?} on corridor-alpha ahead of 2027 rate reset?",
            family
        ),
        owner_role: "vp_commercial_rates".into(),
        position_event: "pev_2026_corridor_alpha_001".into(),
        as_known_at: "anc_2026_12_01_000001".into(),
        anchor_unix_secs: 1_796_083_200,
        as_of_cut_unix_secs: 1_796_169_600,
        scenario_set_id: sc.clone(),
        has_discrete_info_option: false,
        alternatives: vec![
            DecisionAlternative {
                id: "alt_do_nothing".into(),
                kind: AlternativeKind::DoNothing,
                label: "Maintain existing recourse tariff without amendment".into(),
                stats: do_nothing_stats,
            },
            DecisionAlternative {
                id: "alt_execute".into(),
                kind: AlternativeKind::Action,
                label: "Execute negotiated rate step and expansion filing".into(),
                stats: action_stats,
            },
        ],
        value_terms: vec![
            ValueTerm::owner_captured(
                "vt_owner_01",
                "alt_execute",
                &sc,
                "18.40",
                "USD_MM",
                CaptureAttribution {
                    cat_id: "cat_tariff_sec_4_2".into(),
                    authority_citation: "FERC Gas Tariff Vol 1 §4.2 negotiated rate retention".into(),
                },
            ),
            ValueTerm::system_unattributed("vt_sys_01", "alt_execute", &sc, "44.10", "USD_MM"),
        ],
        legality: LegalitySummary {
            lgl_id: "lgl_2026_001".into(),
            removed_alternatives: vec![RemovedAlternative {
                alternative_id: "alt_undue_discrim".into(),
                refusal_code: 241,
                reason: "NGA §4 undue discrimination screen refused selective rebate".into(),
            }],
        },
        flips: vec![FlipEntry {
            flip_id: "flip_01".into(),
            scenario_set_id: sc,
            driver: "roe_reset_bps".into(),
            threshold_decimal: "-145.0".into(),
            dsc_ref: Some("dsc_roe_panel_01".into()),
        }],
        wcm: vec![
            "Early rate case settlement resets recourse ceiling below negotiated margin".into(),
        ],
        registered_forecasts: vec![RegisteredForecastRef {
            fc_id: "fc_basis_2026q4".into(),
            registered_unix_secs: 1_796_000_000,
        }],
        voi: VoiEntry::NotApplicable {
            reason: "No discrete paid information acquisition option before filing deadline".into(),
        },
        uu: Some(UnmodelledFlipMargin {
            margin_decimal: "9.75".into(),
            unit: "USD_MM_PV".into(),
            ambiguity_contract: Some("amb_unmodelled_policy_01".into()),
            epsilon_decimal: Some("0.05".into()),
            dsc_ref: Some("dsc_unmodelled_01".into()),
        }),
        knowledge_state: KnowledgeState::Provisional,
        monitors: vec!["mon_ferc_docket_rp26".into()],
        kill_gates: vec!["kg_roe_below_950bps".into()],
        signoffs_required: vec!["general_counsel".into(), "cfo".into()],
        null_policy: "null_policy_recourse_status_quo_v1".into(),
        refusals: vec![HeaderRefusalItem {
            code: 241,
            title: "UndueDiscrimination".into(),
            detail: "Removed alt_undue_discrim prior to ranking".into(),
        }],
        metadata,
    };
    let cid = hdr.content_id().expect("base header must be valid");
    hdr.record_id = Some(cid);
    hdr
}

fn assert_family_roundtrip(family: DecisionFamily) {
    let hdr = base_header(family);
    let cid = hdr.content_id().expect("content_id");
    assert!(
        cid.starts_with(family.prefix()),
        "content_id `{cid}` must start with `{}`",
        family.prefix()
    );
    assert_eq!(cid.len(), family.prefix().len() + 16);

    let bytes = hdr.to_canonical_json_bytes().expect("canonical encode");
    let decoded = ManifoldDecisionHeader::from_json_bytes(&bytes).expect("canonical decode");
    assert_eq!(decoded, hdr);
    assert_eq!(decoded.content_id().unwrap(), cid);
    assert_eq!(decoded.to_canonical_json_bytes().unwrap(), bytes);

    // D-40 stats slot invariants preserved without running an estimator in M0.
    for alt in &decoded.alternatives {
        assert_eq!(alt.stats.cvar_alpha_bps, 9500);
        assert_eq!(alt.stats.bootstrap_resamples_target, 200);
        assert!(alt.stats.system_value_pv.is_some());
    }
}

#[test]
fn roundtrip_rcd() {
    assert_family_roundtrip(DecisionFamily::RecontractDecision);
}

#[test]
fn roundtrip_red() {
    assert_family_roundtrip(DecisionFamily::RateEventDecision);
}

#[test]
fn roundtrip_oss() {
    assert_family_roundtrip(DecisionFamily::OpenSeasonStage);
}

#[test]
fn roundtrip_fid() {
    assert_family_roundtrip(DecisionFamily::ExpansionFid);
}

#[test]
fn roundtrip_acq() {
    assert_family_roundtrip(DecisionFamily::AcquisitionBid);
}

#[test]
fn roundtrip_abn() {
    assert_family_roundtrip(DecisionFamily::AbandonmentFiling);
}

#[test]
fn roundtrip_igp() {
    assert_family_roundtrip(DecisionFamily::IntegrityProgram);
}

#[test]
fn roundtrip_stp() {
    assert_family_roundtrip(DecisionFamily::ShortTermProduct);
}

#[test]
fn missing_do_nothing_283() {
    let mut hdr = base_header(DecisionFamily::RecontractDecision);
    hdr.record_id = None;
    hdr.alternatives.retain(|a| a.kind != AlternativeKind::DoNothing);
    let err = hdr.validate().expect_err("must refuse missing DoNothing");
    assert_eq!(err, DecisionHeaderError::MissingDoNothing);
    assert_eq!(err.refusal_code(), 283);
    assert_eq!(err.refusal_title(), "MissingDoNothing");
    assert_eq!(err.exit_code(), 3);
}

#[test]
fn missing_pev() {
    let mut hdr = base_header(DecisionFamily::RateEventDecision);
    hdr.record_id = None;
    hdr.position_event = "not_a_pev".into();
    let err = hdr.validate().expect_err("must reject invalid pev_");
    assert_eq!(err.refusal_code(), 201);
    assert!(matches!(
        err,
        DecisionHeaderError::InvalidStructure {
            field: "position_event",
            ..
        }
    ));
}

#[test]
fn missing_as_known_at() {
    let mut hdr = base_header(DecisionFamily::OpenSeasonStage);
    hdr.record_id = None;
    hdr.as_known_at = String::new();
    let err = hdr.validate().expect_err("must reject missing anc_");
    assert!(matches!(
        err,
        DecisionHeaderError::InvalidStructure {
            field: "as_known_at",
            ..
        }
    ));
}

#[test]
fn family_prefix_mismatch() {
    let mut hdr = base_header(DecisionFamily::RateEventDecision);
    // An `rcd_` id placed on a `RateEventDecision` must fail validation.
    hdr.record_id = Some("rcd_0123456789abcdef".into());
    let err = hdr.validate().expect_err("must reject wrong family prefix");
    assert!(matches!(
        err,
        DecisionHeaderError::InvalidStructure {
            field: "record_id",
            ..
        }
    ));

    // Even a matching prefix with a forged digest must fail canonical encode.
    hdr.record_id = Some("red_0000000000000000".into());
    let err2 = hdr
        .to_canonical_json_bytes()
        .expect_err("must reject forged digest on record_id");
    assert!(matches!(
        err2,
        DecisionHeaderError::InvalidStructure {
            field: "record_id",
            ..
        }
    ));
}

#[test]
fn forecast_after_anchor() {
    let mut hdr = base_header(DecisionFamily::ExpansionFid);
    hdr.record_id = None;
    hdr.registered_forecasts.push(RegisteredForecastRef {
        fc_id: "fc_lookahead".into(),
        registered_unix_secs: hdr.anchor_unix_secs, // not strictly before anchor
    });
    let err = hdr.validate().expect_err("must refuse forecast at/after anchor");
    assert!(matches!(err, DecisionHeaderError::Hindsight { .. }));
    assert_eq!(err.refusal_code(), 282);
    assert_eq!(err.refusal_title(), "Hindsight");
    assert_eq!(err.exit_code(), 3);
}

#[test]
fn future_anchor_282() {
    let mut hdr = base_header(DecisionFamily::AcquisitionBid);
    hdr.record_id = None;
    hdr.anchor_unix_secs = hdr.as_of_cut_unix_secs + 1;
    let err = hdr.validate().expect_err("must refuse anchor > cut");
    assert!(matches!(err, DecisionHeaderError::Hindsight { .. }));
    assert_eq!(err.refusal_code(), 282);
}

#[test]
fn missing_uu_and_ambiguity_contract_binding() {
    let mut hdr = base_header(DecisionFamily::AbandonmentFiling);
    hdr.record_id = None;
    hdr.uu = None;
    let err = hdr.validate().expect_err("must require uu");
    assert!(matches!(
        err,
        DecisionHeaderError::InvalidStructure { field: "uu", .. }
    ));

    // Epsilon without `amb_` must fail.
    hdr.uu = Some(UnmodelledFlipMargin {
        margin_decimal: "4.00".into(),
        unit: "USD_MM_PV".into(),
        ambiguity_contract: None,
        epsilon_decimal: Some("0.02".into()),
        dsc_ref: None,
    });
    let err2 = hdr
        .validate()
        .expect_err("epsilon term without amb_ must fail");
    assert!(matches!(
        err2,
        DecisionHeaderError::InvalidStructure {
            field: "uu.ambiguity_contract",
            ..
        }
    ));
}

#[test]
fn notapplicable_with_option() {
    let mut hdr = base_header(DecisionFamily::IntegrityProgram);
    hdr.record_id = None;
    hdr.has_discrete_info_option = true;
    hdr.alternatives.push(DecisionAlternative {
        id: "alt_buy_inline_pig".into(),
        kind: AlternativeKind::BuyInformation,
        label: "Run inline inspection survey before trenching".into(),
        stats: AlternativeStatsSlot::empty_for_scenario(&hdr.scenario_set_id),
    });
    // `voi` is still `NotApplicable` despite discrete info option existing -> must fail.
    let err = hdr
        .validate()
        .expect_err("NotApplicable VOI must fail when discrete info option exists");
    assert!(matches!(
        err,
        DecisionHeaderError::InvalidStructure { field: "voi", .. }
    ));

    // Replacing VOI with `Measured` makes the header valid.
    hdr.voi = VoiEntry::Measured {
        amount_decimal: "6.25".into(),
        currency: "USD_MM".into(),
        dsc_ref: Some("dsc_ili_survey".into()),
    };
    assert!(hdr.validate().is_ok());
}

#[test]
fn buy_information_required() {
    let mut hdr = base_header(DecisionFamily::ShortTermProduct);
    hdr.record_id = None;
    hdr.has_discrete_info_option = true;
    hdr.voi = VoiEntry::Measured {
        amount_decimal: "1.50".into(),
        currency: "USD_MM".into(),
        dsc_ref: None,
    };
    let err = hdr
        .validate()
        .expect_err("BuyInformation alternative must be required when discrete option exists");
    assert!(matches!(
        err,
        DecisionHeaderError::InvalidStructure {
            field: "alternatives",
            ..
        }
    ));
}

#[test]
fn scenario_index_mismatch_285() {
    // 1. Alternative stats scenario mismatch.
    let mut hdr = base_header(DecisionFamily::RecontractDecision);
    hdr.record_id = None;
    hdr.alternatives[1].stats.scenario_set_id = "scen_other_set".into();
    let err = hdr.validate().expect_err("alt scenario mismatch must refuse 285");
    assert_eq!(err.refusal_code(), 285);
    assert_eq!(err.refusal_title(), "ScenarioSetMismatch");

    // 2. Value term scenario mismatch.
    let mut hdr2 = base_header(DecisionFamily::RecontractDecision);
    hdr2.record_id = None;
    hdr2.value_terms[0].scenario_set_id = "scen_other_set".into();
    let err2 = hdr2.validate().expect_err("value_term scenario mismatch must refuse 285");
    assert_eq!(err2.refusal_code(), 285);

    // 3. Flip entry scenario mismatch.
    let mut hdr3 = base_header(DecisionFamily::RecontractDecision);
    hdr3.record_id = None;
    hdr3.flips[0].scenario_set_id = "scen_other_set".into();
    let err3 = hdr3.validate().expect_err("flip scenario mismatch must refuse 285");
    assert_eq!(err3.refusal_code(), 285);
}

#[test]
fn owner_value_without_cat() {
    // Case A: An unattributed term MUST serialize strictly as `"value_class":"system"`, never owner value.
    let hdr = base_header(DecisionFamily::RateEventDecision);
    let json = String::from_utf8(hdr.to_canonical_json_bytes().unwrap()).unwrap();
    assert!(json.contains("\"term_id\":\"vt_sys_01\""));
    assert!(json.contains("\"value_class\":\"system\",\"capture_attribution\":null"));
    assert_eq!(hdr.value_terms[1].effective_class(), ValueClass::System);

    // Case B: Claiming `OwnerCaptured` without `cat_` MUST refuse `FPLINE-REF-286 ValueWithoutCapture`.
    let mut bad = base_header(DecisionFamily::RateEventDecision);
    bad.record_id = None;
    bad.value_terms.push(ValueTerm {
        term_id: "vt_unattributed_owner_claim".into(),
        alternative_id: "alt_execute".into(),
        scenario_set_id: bad.scenario_set_id.clone(),
        amount_decimal: "50.00".into(),
        currency: "USD_MM".into(),
        capture_attribution: None,
        declared_class: ValueClass::OwnerCaptured,
    });
    // Even before validate(), effective_class() refuses to treat it as OwnerCaptured.
    assert_eq!(bad.value_terms.last().unwrap().effective_class(), ValueClass::System);
    let err = bad.validate().expect_err("must refuse 286 ValueWithoutCapture");
    assert_eq!(err.refusal_code(), 286);
    assert_eq!(err.refusal_title(), "ValueWithoutCapture");
    assert_eq!(err.exit_code(), 3);
}

#[test]
fn illegal_alternative_cannot_carry_owner_value() {
    let mut hdr = base_header(DecisionFamily::RecontractDecision);
    hdr.record_id = None;
    hdr.value_terms.push(ValueTerm::owner_captured(
        "vt_illegal",
        "alt_undue_discrim",
        &hdr.scenario_set_id,
        "99.00",
        "USD_MM",
        CaptureAttribution {
            cat_id: "cat_fake_clause".into(),
            authority_citation: "Attempted credit on illegal branch".into(),
        },
    ));
    let err = hdr
        .validate()
        .expect_err("removed illegal alternative must not carry owner-captured value");
    assert!(matches!(
        err,
        DecisionHeaderError::InvalidStructure {
            field: "value_terms",
            ..
        }
    ));
}

#[test]
fn metamorphic_map_order_invariance_and_identity_sensitivity() {
    let mut h1 = base_header(DecisionFamily::ExpansionFid);
    h1.record_id = None;
    h1.metadata.clear();
    h1.metadata.insert("z_key".into(), "last".into());
    h1.metadata.insert("a_key".into(), "first".into());
    h1.metadata.insert("m_key".into(), "mid".into());

    let mut h2 = base_header(DecisionFamily::ExpansionFid);
    h2.record_id = None;
    h2.metadata.clear();
    h2.metadata.insert("m_key".into(), "mid".into());
    h2.metadata.insert("a_key".into(), "first".into());
    h2.metadata.insert("z_key".into(), "last".into());

    let id1 = h1.content_id().unwrap();
    let id2 = h2.content_id().unwrap();
    assert_eq!(id1, id2);
    assert_eq!(h1.content_digest().unwrap(), h2.content_digest().unwrap());
    assert_eq!(
        h1.to_canonical_json_bytes().unwrap(),
        h2.to_canonical_json_bytes().unwrap()
    );

    // Permuted metadata key order on the JSON wire must also decode to identical canonical bytes & content_id.
    let canon_json = String::from_utf8(h1.to_canonical_json_bytes().unwrap()).unwrap();
    let permuted_json = canon_json.replace(
        "\"metadata\":{\"a_key\":\"first\",\"m_key\":\"mid\",\"z_key\":\"last\"}",
        "\"metadata\":{\"z_key\":\"last\",\"a_key\":\"first\",\"m_key\":\"mid\"}",
    );
    assert_ne!(canon_json, permuted_json);
    let parsed = ManifoldDecisionHeader::from_json_bytes(permuted_json.as_bytes()).unwrap();
    assert_eq!(parsed.content_id().unwrap(), id1);
    assert_eq!(
        parsed.to_canonical_json_bytes().unwrap(),
        h1.to_canonical_json_bytes().unwrap()
    );

    // Changing cut, scenario index, or attribution MUST change content_id.
    let mut h_cut = h1.clone();
    h_cut.as_known_at = "anc_2026_12_02_000002".into();
    assert_ne!(h_cut.content_id().unwrap(), id1);

    let mut h_cat = h1.clone();
    h_cat.value_terms[0].capture_attribution = Some(CaptureAttribution {
        cat_id: "cat_tariff_sec_9_9".into(),
        authority_citation: "FERC Gas Tariff Vol 1 §9.9".into(),
    });
    assert_ne!(h_cat.content_id().unwrap(), id1);
}

#[test]
fn malformed_wire_fields_fail_closed() {
    let hdr = base_header(DecisionFamily::RecontractDecision);
    let canon = String::from_utf8(hdr.to_canonical_json_bytes().unwrap()).unwrap();

    // Non-bool has_discrete_info_option must fail closed (never silently false).
    let bad_bool = canon.replace(
        "\"has_discrete_info_option\":false",
        "\"has_discrete_info_option\":\"false\"",
    );
    assert!(ManifoldDecisionHeader::from_json_bytes(bad_bool.as_bytes()).is_err());

    // Non-integer bootstrap_resamples_target must fail closed (never silently 200).
    let bad_boot = canon.replace(
        "\"bootstrap_resamples_target\":200",
        "\"bootstrap_resamples_target\":\"two_hundred\"",
    );
    assert!(ManifoldDecisionHeader::from_json_bytes(bad_boot.as_bytes()).is_err());

    // Non-object capture_attribution must fail closed.
    let bad_cat = canon.replace(
        "\"capture_attribution\":null",
        "\"capture_attribution\":42",
    );
    assert!(ManifoldDecisionHeader::from_json_bytes(bad_cat.as_bytes()).is_err());
}

#[test]
fn pass10a_whitespace_prefixes_bootstrap_floor_and_duplicate_removed_rejected() {
    // 1. Whitespace-only suffix after a valid prefix must fail.
    let mut blank_pev = base_header(DecisionFamily::RecontractDecision);
    blank_pev.record_id = None;
    blank_pev.position_event = "pev_   ".into();
    assert!(blank_pev.validate().is_err());

    // 2. bootstrap_resamples_target below §26.2 floor (200) must fail.
    let mut low_boot = base_header(DecisionFamily::RecontractDecision);
    low_boot.record_id = None;
    low_boot.alternatives[0].stats.bootstrap_resamples_target = 100;
    assert!(low_boot.validate().is_err());

    // 3. Duplicate removed_alternatives id must fail.
    let mut dup_rem = base_header(DecisionFamily::RecontractDecision);
    dup_rem.record_id = None;
    let first_rem = dup_rem.legality.removed_alternatives[0].clone();
    dup_rem.legality.removed_alternatives.push(first_rem);
    assert!(dup_rem.validate().is_err());

    // 4. Blank monitor/kill_gate/signoff or blank epsilon_decimal must fail.
    let mut blank_mon = base_header(DecisionFamily::RecontractDecision);
    blank_mon.record_id = None;
    blank_mon.monitors.push("   ".into());
    assert!(blank_mon.validate().is_err());

    let mut blank_eps = base_header(DecisionFamily::RecontractDecision);
    blank_eps.record_id = None;
    blank_eps.uu.as_mut().unwrap().epsilon_decimal = Some("   ".into());
    assert!(blank_eps.validate().is_err());
}
