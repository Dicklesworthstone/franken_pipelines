//! `BD-087` tests: D-14 `SYS` slot designations (`sys_`), rule-1 coverage promotion guards,
//! append-only supersession (`FPLINE-REF-108`), unnamed public summaries (`OPEN-NAMING-PUBLIC`),
//! and `GATE-SYS-01/M0/coverage` witness verification.

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_ratebase::sys_slot::{
    CoverageWindowReceipt, D14_MIN_COVERAGE_BPS, GateSys01CoverageInput, SlotCode, SlotEvidence,
    SlotState, SysSlotError, SysSlotRecord, SysSlotTable, WindowKind,
    evaluate_gate_sys01_m0_coverage,
};

fn zero_digest() -> Digest {
    Digest::from_bytes([0u8; 32])
}

fn gas_window(label: &str, kind: WindowKind, coverage_bps: u32) -> CoverageWindowReceipt {
    CoverageWindowReceipt {
        label: label.to_owned(),
        kind,
        coverage_bps,
        receipt_digest: hash(format!("{label}:{coverage_bps}").as_bytes()),
    }
}

fn make_sys_gas_1(version: u32, supersedes: Option<String>, cut: &str) -> SysSlotRecord {
    SysSlotRecord {
        record_id: String::new(),
        key: "SYS-GAS-1".to_owned(),
        slot: Some(SlotCode::SysGas1),
        version,
        supersedes,
        state: SlotState::Active,
        internal_name: "Alliance Pipeline L.P.".to_owned(),
        internal_cids: vec!["C000118".to_owned()],
        decision_class: "D-14-RULE-1".to_owned(),
        attached_opens: vec![],
        cut_anchor_id: cut.to_owned(),
        evidence: SlotEvidence::GasBoundaryRule1 {
            bcv_id: "bcv_alliance_2025".to_owned(),
            windows: vec![
                gas_window("2024-annual", WindowKind::Annual, 9_120),
                gas_window("2024-Q1", WindowKind::Quarterly, 8_910),
                gas_window("2024-Q2", WindowKind::Quarterly, 8_757),
                gas_window("2024-Q3", WindowKind::Quarterly, 9_040),
                gas_window("2024-Q4", WindowKind::Quarterly, 9_215),
            ],
            min_quarter_bps: 8_757,
            b7_reference_min_bps: 8_757,
            fuel_excluded_reason: Some("compressor fuel tracked separately".to_owned()),
        },
        notes: "Primary active gas boundary slot".to_owned(),
        digest: zero_digest(),
    }
}

#[test]
fn register_all_five_slots_demotions_and_candidate_with_unnamed_public_render() {
    let mut table = SysSlotTable::new();
    let cut = "anc_m0_cut_001";

    let g1 = table.register(make_sys_gas_1(1, None, cut)).expect("SYS-GAS-1");
    assert!(g1.record_id.starts_with("sys_"));

    let g2 = table
        .register(SysSlotRecord {
            record_id: String::new(),
            key: "SYS-GAS-2".to_owned(),
            slot: Some(SlotCode::SysGas2),
            version: 1,
            supersedes: None,
            state: SlotState::Provisional,
            internal_name: "Viking Gas Transmission Company".to_owned(),
            internal_cids: vec!["C000581".to_owned()],
            decision_class: "D-14-RULE-1-PROVISIONAL".to_owned(),
            attached_opens: vec![
                "OPEN-VIKING-HEAT".to_owned(),
                "OPEN-SYS-GAS-2-FALLBACK".to_owned(),
            ],
            cut_anchor_id: cut.to_owned(),
            evidence: SlotEvidence::GasBoundaryRule1 {
                bcv_id: "bcv_viking_2025".to_owned(),
                windows: vec![
                    gas_window("2024-annual", WindowKind::Annual, 8_420),
                    gas_window("2024-Q1", WindowKind::Quarterly, 8_110),
                ],
                min_quarter_bps: 8_110,
                b7_reference_min_bps: 8_115,
                fuel_excluded_reason: None,
            },
            notes: "Provisional pending heating-value and fallback opens".to_owned(),
            digest: zero_digest(),
        })
        .expect("SYS-GAS-2");
    assert_eq!(g2.state, SlotState::Provisional);

    let hyd = table
        .register(SysSlotRecord {
            record_id: String::new(),
            key: "SYS-HYD-1".to_owned(),
            slot: Some(SlotCode::SysHyd1),
            version: 1,
            supersedes: None,
            state: SlotState::Designated,
            internal_name: "Manufactured Hydraulic Benchmark".to_owned(),
            internal_cids: vec![],
            decision_class: "D-14-RULE-2".to_owned(),
            attached_opens: vec!["OPEN-017".to_owned()],
            cut_anchor_id: cut.to_owned(),
            evidence: SlotEvidence::ManufacturedHydraulic {
                benchmark_nodes: 48,
                scale_fixture_min_nodes: 200,
                gaslib_excluded: true,
                gaslib_open_id: "OPEN-017".to_owned(),
                validation_milestone: "M3".to_owned(),
            },
            notes: "GasLib excluded pending OPEN-017".to_owned(),
            digest: zero_digest(),
        })
        .expect("SYS-HYD-1");
    assert_eq!(hyd.slot, Some(SlotCode::SysHyd1));

    for (code, key, name, cid, gate) in [
        (SlotCode::SysLiq1, "SYS-LIQ-1", "Keystone Pipeline", "C001060", "KA-LIQ-1"),
        (SlotCode::SysLiq2, "SYS-LIQ-2", "Epping Crude System", "C000702", "KA-LIQ-2"),
    ] {
        table
            .register(SysSlotRecord {
                record_id: String::new(),
                key: key.to_owned(),
                slot: Some(code),
                version: 1,
                supersedes: None,
                state: SlotState::Active,
                internal_name: name.to_owned(),
                internal_cids: vec![cid.to_owned()],
                decision_class: "D-14-RULE-3".to_owned(),
                attached_opens: vec![],
                cut_anchor_id: cut.to_owned(),
                evidence: SlotEvidence::LiquidsMonthlyRule3 {
                    ka_gate: gate.to_owned(),
                    cadence_rule: "monthly-throughput".to_owned(),
                    evidence_digest: hash(key.as_bytes()),
                },
                notes: String::new(),
                digest: zero_digest(),
            })
            .expect(key);
        assert_eq!(table.filing_slot(cid).unwrap(), Some(code));
    }

    // Demoted systems (GTN, NBPL) allowed in Demoted state even with sub-80% windows.
    for (key, name, cid, low_bps) in [
        ("DEMOTED-GTN", "Gas Transmission Northwest LLC", "C000516", 7_420),
        ("DEMOTED-NBPL", "Northern Border Pipeline Company", "C000626", 7_850),
    ] {
        table
            .register(SysSlotRecord {
                record_id: String::new(),
                key: key.to_owned(),
                slot: None,
                version: 1,
                supersedes: None,
                state: SlotState::Demoted,
                internal_name: name.to_owned(),
                internal_cids: vec![cid.to_owned()],
                decision_class: "D-14-DEMOTION".to_owned(),
                attached_opens: vec![],
                cut_anchor_id: cut.to_owned(),
                evidence: SlotEvidence::GasBoundaryRule1 {
                    bcv_id: format!("bcv_{key}"),
                    windows: vec![gas_window("2024-Q3", WindowKind::Quarterly, low_bps)],
                    min_quarter_bps: low_bps,
                    b7_reference_min_bps: low_bps,
                    fuel_excluded_reason: None,
                },
                notes: "Demoted under D-14 rule 1".to_owned(),
                digest: zero_digest(),
            })
            .expect(key);
        assert_eq!(table.filing_slot(cid).unwrap(), None);
    }
    assert_eq!(table.filing_slot("C999999").unwrap(), None);

    // Non-slot candidate (Marketlink).
    table
        .register(SysSlotRecord {
            record_id: String::new(),
            key: "CAND-LIQ-1".to_owned(),
            slot: None,
            version: 1,
            supersedes: None,
            state: SlotState::CandidateOnly,
            internal_name: "Marketlink LLC".to_owned(),
            internal_cids: vec!["C000909".to_owned()],
            decision_class: "D-14-CANDIDATE".to_owned(),
            attached_opens: vec![],
            cut_anchor_id: cut.to_owned(),
            evidence: SlotEvidence::LiquidsMonthlyRule3 {
                ka_gate: "KA-CAND-1".to_owned(),
                cadence_rule: "monthly-throughput".to_owned(),
                evidence_digest: hash(b"marketlink"),
            },
            notes: "Candidate only".to_owned(),
            digest: zero_digest(),
        })
        .expect("Marketlink candidate");

    assert_eq!(table.latest_public_rows(&[0x11u8; 32]).unwrap_err().refusal_code(), 201);
    let blind_key = *hash(b"sys-slot-public-key-v1").as_bytes();
    let public_rows = table.latest_public_rows(&blind_key).expect("blinded public rows");
    assert_eq!(public_rows.len(), 8);
    // Strip canonical plan OPEN-ID token before case-insensitive company-name leak check.
    let rendered = format!("{public_rows:?}").replace("OPEN-VIKING-HEAT", "<open-id>").to_ascii_lowercase();
    assert!(!rendered.contains(&g1.digest.to_hex()[..16]), "unblinded slot digest leaked");
    assert!(!rendered.contains(&g1.record_id), "unblinded slot record_id leaked");
    for forbidden in [
        "alliance",
        "viking",
        "keystone",
        "epping",
        "northwest",
        "northern border",
        "marketlink",
        "demoted-gtn",
        "demoted-nbpl",
        "c000118",
        "c000581",
        "c001060",
        "c000702",
        "c000516",
        "c000626",
        "c000909",
    ] {
        assert!(
            !rendered.contains(forbidden),
            "public slot render leaked internal identifier {forbidden}: {rendered}"
        );
    }
}

#[test]
fn rejects_promotion_failing_d14_coverage_with_ref_254_naming_windows() {
    let mut table = SysSlotTable::new();
    let err = table
        .register(SysSlotRecord {
            record_id: String::new(),
            key: "PROMOTE-NBPL".to_owned(),
            slot: Some(SlotCode::SysGas1),
            version: 1,
            supersedes: None,
            state: SlotState::Active,
            internal_name: "Northern Border Pipeline".to_owned(),
            internal_cids: vec!["C000802".to_owned()],
            decision_class: "D-14-RULE-1".to_owned(),
            attached_opens: vec![],
            cut_anchor_id: "anc_001".to_owned(),
            evidence: SlotEvidence::GasBoundaryRule1 {
                bcv_id: "bcv_nbpl".to_owned(),
                windows: vec![
                    // Annual == 80.00% passes (>= 8000), Quarterly == 80.00% FAILS (strict > 8000)!
                    gas_window("2024-annual", WindowKind::Annual, D14_MIN_COVERAGE_BPS),
                    gas_window("2024-Q2", WindowKind::Quarterly, D14_MIN_COVERAGE_BPS),
                    gas_window("2024-Q3", WindowKind::Quarterly, 7_855),
                ],
                min_quarter_bps: 7_855,
                b7_reference_min_bps: 7_855,
                fuel_excluded_reason: None,
            },
            notes: String::new(),
            digest: zero_digest(),
        })
        .expect_err("must refuse sub-threshold promotion");
    assert_eq!(err.refusal_code(), 254);
    match err {
        SysSlotError::CoverageInsufficient { failing_windows, .. } => {
            assert_eq!(failing_windows, vec!["2024-Q2(80.00%)", "2024-Q3(78.55%)"]);
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn enforces_sys_gas_2_opens_sys_hyd_1_gaslib_exclusion_and_append_only_supersession() {
    let mut table = SysSlotTable::new();

    // SYS-GAS-2 missing OPEN-VIKING-HEAT is rejected.
    let err_g2 = table
        .register(SysSlotRecord {
            record_id: String::new(),
            key: "SYS-GAS-2".to_owned(),
            slot: Some(SlotCode::SysGas2),
            version: 1,
            supersedes: None,
            state: SlotState::Provisional,
            internal_name: "Viking".to_owned(),
            internal_cids: vec![],
            decision_class: "D-14".to_owned(),
            attached_opens: vec!["OPEN-SYS-GAS-2-FALLBACK".to_owned()],
            cut_anchor_id: "anc_1".to_owned(),
            evidence: SlotEvidence::GasBoundaryRule1 {
                bcv_id: "bcv_v".to_owned(),
                windows: vec![
                    gas_window("2024-annual", WindowKind::Annual, 8_400),
                    gas_window("2024-Q1", WindowKind::Quarterly, 8_200),
                ],
                min_quarter_bps: 8_200,
                b7_reference_min_bps: 8_200,
                fuel_excluded_reason: None,
            },
            notes: String::new(),
            digest: zero_digest(),
        })
        .expect_err("SYS-GAS-2 requires both OPEN tags");
    assert_eq!(err_g2.refusal_code(), 201);

    // SYS-HYD-1 with gaslib_excluded = false is rejected.
    let err_hyd = table
        .register(SysSlotRecord {
            record_id: String::new(),
            key: "SYS-HYD-1".to_owned(),
            slot: Some(SlotCode::SysHyd1),
            version: 1,
            supersedes: None,
            state: SlotState::Designated,
            internal_name: "Hydraulic".to_owned(),
            internal_cids: vec![],
            decision_class: "D-14".to_owned(),
            attached_opens: vec![],
            cut_anchor_id: "anc_1".to_owned(),
            evidence: SlotEvidence::ManufacturedHydraulic {
                benchmark_nodes: 48,
                scale_fixture_min_nodes: 200,
                gaslib_excluded: false,
                gaslib_open_id: "OPEN-017".to_owned(),
                validation_milestone: "M3".to_owned(),
            },
            notes: String::new(),
            digest: zero_digest(),
        })
        .expect_err("GasLib must remain excluded pending OPEN-017");
    assert_eq!(err_hyd.refusal_code(), 340);

    // Provisional on non-SYS-GAS-2 rejected with 254; duplicate active slot key rejected with 201!
    let mut bad_prov = make_sys_gas_1(1, None, "anc_1");
    bad_prov.state = SlotState::Provisional;
    assert_eq!(table.register(bad_prov).unwrap_err().refusal_code(), 254);

    // Annual-only windows (zero Quarterly windows) rejected with 254!
    let mut annual_only = make_sys_gas_1(1, None, "anc_1");
    if let SlotEvidence::GasBoundaryRule1 { ref mut windows, .. } = annual_only.evidence {
        windows.retain(|w| w.kind == WindowKind::Annual);
    }
    assert_eq!(table.register(annual_only).unwrap_err().refusal_code(), 254);

    // Append-only supersession: in-place edit (same version) -> FPLINE-REF-108.
    let v1 = table.register(make_sys_gas_1(1, None, "anc_1")).expect("v1");
    let mut dup_slot = make_sys_gas_1(1, None, "anc_1");
    dup_slot.key = "ALT-GAS-1".into();
    assert_eq!(table.register(dup_slot).unwrap_err().refusal_code(), 201);
    let edit_err = table
        .register(make_sys_gas_1(1, None, "anc_1"))
        .expect_err("in-place edit forbidden");
    assert_eq!(edit_err.refusal_code(), 108);

    // Proper v2 citing exact predecessor sys_ id succeeds and retains v1 history.
    let v2 = table
        .register(make_sys_gas_1(2, Some(v1.record_id.clone()), "anc_2"))
        .expect("v2");
    assert_ne!(v1.record_id, v2.record_id);
    assert_eq!(table.history_of("SYS-GAS-1").len(), 2);
    assert_eq!(table.latest("SYS-GAS-1").unwrap().version, 2);

    // Annual-only Demoted record allowed with min_quarter_bps=0; wrong SYS-HYD-1 evidence -> 201 (not 340);
    // Active without slot -> 201; duplicate attached_opens -> 201; SYS-GAS-2 v2 promotion after opens clear succeeds!
    let mut dem_ann = make_sys_gas_1(1, None, "anc_1");
    dem_ann.key = "DEMOTED-ANN".into();
    dem_ann.slot = None;
    dem_ann.state = SlotState::Demoted;
    if let SlotEvidence::GasBoundaryRule1 { ref mut windows, ref mut min_quarter_bps, .. } = dem_ann.evidence {
        windows.retain(|w| w.kind == WindowKind::Annual);
        *min_quarter_bps = 0;
    }
    table.register(dem_ann).expect("annual-only demoted record");
    let mut no_slot = make_sys_gas_1(1, None, "anc_1");
    no_slot.key = "ORPHAN-ACTIVE".into();
    no_slot.slot = None;
    assert_eq!(table.register(no_slot).unwrap_err().refusal_code(), 201);
    let mut wrong_hyd = make_sys_gas_1(1, None, "anc_1");
    wrong_hyd.key = "HYD-BAD-EV".into();
    wrong_hyd.slot = Some(SlotCode::SysHyd1);
    wrong_hyd.state = SlotState::Designated;
    assert_eq!(table.register(wrong_hyd).unwrap_err().refusal_code(), 201);
    let mut dup_open = make_sys_gas_1(1, None, "anc_1");
    dup_open.key = "DUP-OPEN".into();
    dup_open.attached_opens = vec!["OPEN-1".into(), "OPEN-1".into()];
    assert_eq!(table.register(dup_open).unwrap_err().refusal_code(), 201);

    // Empty table rejects constant blinding key; non-gas slot with empty GasBoundaryRule1 -> 201 (not 254)!
    assert_eq!(SysSlotTable::new().latest_public_rows(&[0u8; 32]).unwrap_err().refusal_code(), 201);
    let mut bad_liq = make_sys_gas_1(1, None, "anc_1");
    bad_liq.key = "BAD-LIQ".into();
    bad_liq.slot = Some(SlotCode::SysLiq1);
    if let SlotEvidence::GasBoundaryRule1 { ref mut windows, ref mut min_quarter_bps, .. } = bad_liq.evidence {
        windows.clear();
        *min_quarter_bps = 0;
    }
    assert_eq!(table.register(bad_liq).unwrap_err().refusal_code(), 201);

    // SYS-GAS-2 cannot jump Demoted (v1) -> Active (v2), bypassing Provisional + OPEN tags!
    let mut t_g2_bad = SysSlotTable::new();
    let mut g2_dem = make_sys_gas_1(1, None, "anc_1");
    g2_dem.key = "SYS-GAS-2".into();
    g2_dem.slot = Some(SlotCode::SysGas2);
    g2_dem.state = SlotState::Demoted;
    let d1 = t_g2_bad.register(g2_dem).expect("demoted v1");
    let mut g2_jump = make_sys_gas_1(2, Some(d1.record_id), "anc_2");
    g2_jump.key = "SYS-GAS-2".into();
    g2_jump.slot = Some(SlotCode::SysGas2);
    g2_jump.state = SlotState::Active;
    assert_eq!(t_g2_bad.register(g2_jump).unwrap_err().refusal_code(), 201);

    // SYS-GAS-2 Provisional (v1 w/ both OPENs) -> Active (v2 w/ both OPENs cleared) succeeds!
    let mut t_g2_ok = SysSlotTable::new();
    let mut g2_p1 = make_sys_gas_1(1, None, "anc_1");
    g2_p1.key = "SYS-GAS-2".into();
    g2_p1.slot = Some(SlotCode::SysGas2);
    g2_p1.state = SlotState::Provisional;
    g2_p1.attached_opens = vec!["OPEN-VIKING-HEAT".into(), "OPEN-SYS-GAS-2-FALLBACK".into()];
    let p1 = t_g2_ok.register(g2_p1).expect("provisional v1");
    let mut g2_a2 = make_sys_gas_1(2, Some(p1.record_id), "anc_2");
    g2_a2.key = "SYS-GAS-2".into();
    g2_a2.slot = Some(SlotCode::SysGas2);
    g2_a2.state = SlotState::Active;
    t_g2_ok.register(g2_a2).expect("provisional -> active v2 promotion");

    // Wave-6 B-#13: in-place v2 edit on SYS-GAS-2 (Provisional v1 -> Demoted v2 -> Active v2) returns 108 (not 201)!
    let mut t_g2_edit = SysSlotTable::new();
    let mut g2e_p1 = make_sys_gas_1(1, None, "anc_1");
    g2e_p1.key = "SYS-GAS-2".into();
    g2e_p1.slot = Some(SlotCode::SysGas2);
    g2e_p1.state = SlotState::Provisional;
    g2e_p1.attached_opens = vec!["OPEN-VIKING-HEAT".into(), "OPEN-SYS-GAS-2-FALLBACK".into()];
    let ep1 = t_g2_edit.register(g2e_p1).expect("prov v1");
    let mut g2e_d2 = make_sys_gas_1(2, Some(ep1.record_id.clone()), "anc_2");
    g2e_d2.key = "SYS-GAS-2".into();
    g2e_d2.slot = Some(SlotCode::SysGas2);
    g2e_d2.state = SlotState::Demoted;
    t_g2_edit.register(g2e_d2).expect("demoted v2");
    let mut g2e_a2_edit = make_sys_gas_1(2, Some(ep1.record_id), "anc_3");
    g2e_a2_edit.key = "SYS-GAS-2".into();
    g2e_a2_edit.slot = Some(SlotCode::SysGas2);
    g2e_a2_edit.state = SlotState::Active;
    assert_eq!(t_g2_edit.register(g2e_a2_edit).unwrap_err().refusal_code(), 108);

    // Wave-7/8 M-9 & D-LOW #9: in-place v1 edit (lowered 7900 bps, Provisional on SYS-GAS-1, or empty internal_name) returns 108!
    let mut t_g1_edit = SysSlotTable::new();
    t_g1_edit.register(make_sys_gas_1(1, None, "anc_g1")).expect("sys-gas-1 v1");
    let mut lowered_v1 = make_sys_gas_1(1, None, "anc_g1b");
    if let SlotEvidence::GasBoundaryRule1 { ref mut min_quarter_bps, ref mut windows, .. } = lowered_v1.evidence {
        *min_quarter_bps = 7_900;
        windows[2].coverage_bps = 7_900;
    }
    assert_eq!(t_g1_edit.register(lowered_v1).unwrap_err().refusal_code(), 108);
    let mut prov_v1 = make_sys_gas_1(1, None, "anc_g1c");
    prov_v1.state = SlotState::Provisional;
    assert_eq!(t_g1_edit.register(prov_v1).unwrap_err().refusal_code(), 108);
    let mut empty_name_v1 = make_sys_gas_1(1, None, "anc_g1d");
    empty_name_v1.internal_name = String::new();
    assert_eq!(t_g1_edit.register(empty_name_v1).unwrap_err().refusal_code(), 108);

    // Wave-6/7/8 M-2, L-4 & D-MED #5: non-constant key proves forged record_id fails canonical digest check,
    // and stateless validation (incl. SYS-GAS-2 opens and v1/v2 supersedes) runs inside public_render.
    let mut key = [0x42u8; 32];
    key[0] = 0x43;
    assert!(v1.public_render(&key).is_ok(), "unforged v1 must render with non-constant key");
    let mut forged = v1.clone();
    forged.record_id = "sys_0000000000000000".into();
    let forged_err = forged.public_render(&key).unwrap_err();
    assert_eq!(forged_err.refusal_code(), 201);
    assert!(format!("{forged_err:?}").contains("canonical digest"), "unexpected error: {forged_err:?}");
    let mut bad_dc = v1.clone();
    bad_dc.decision_class = String::new();
    let dc_err = bad_dc.public_render(&key).unwrap_err();
    assert_eq!(dc_err.refusal_code(), 201);
    assert!(!format!("{dc_err:?}").contains("canonical digest"), "stateless validation must run first: {dc_err:?}");
    let mut bad_g2_opens = v1.clone();
    bad_g2_opens.key = "SYS-GAS-2".into();
    bad_g2_opens.slot = Some(SlotCode::SysGas2);
    bad_g2_opens.state = SlotState::Provisional;
    bad_g2_opens.attached_opens.clear();
    let g2_err = bad_g2_opens.public_render(&key).unwrap_err();
    assert!(!format!("{g2_err:?}").contains("canonical digest"), "SYS-GAS-2 opens must run in stateless check: {g2_err:?}");
    let mut bad_sup = v1.clone();
    bad_sup.supersedes = Some("sys_0123456789abcdef".into());
    let sup_err = bad_sup.public_render(&key).unwrap_err();
    assert!(!format!("{sup_err:?}").contains("canonical digest"), "v1 supersedes must run in stateless check: {sup_err:?}");
}

#[test]
fn gate_sys01_m0_coverage_verifies_witness_cut_version_and_discrepancy() {
    let mut table = SysSlotTable::new();
    let v1 = table.register(make_sys_gas_1(1, None, "anc_cut_1")).expect("v1");
    let v2 = table
        .register(make_sys_gas_1(2, Some(v1.record_id.clone()), "anc_cut_2"))
        .expect("v2");

    let base_input = GateSys01CoverageInput {
        cut_anchor_id: "anc_cut_2".to_owned(),
        candidate_commit: "e7d053f".to_owned(),
        slot_key: "SYS-GAS-1".to_owned(),
        bound_slot_record_id: v2.record_id.clone(),
        bound_slot_version: 2,
        bd059_bcv_id: "bcv_alliance_2025".to_owned(),
        observed_min_quarter_bps: 8_762,
        b7_reference_min_bps: 8_757,
        includes_bd059_witness: true,
        witness_digest: hash(b"bd059-witness"),
    };

    // Pass within <= 10 bps (0.10 pp).
    let ok = evaluate_gate_sys01_m0_coverage(&table, &base_input).expect("valid coverage witness");
    assert!(ok.passed);
    assert!(!ok.requires_supersession);
    assert_eq!(ok.discrepancy_bps, 5);

    // > 10 bps discrepancy flags requires_supersession and fails gate verdict.
    let mut drifted = base_input.clone();
    drifted.observed_min_quarter_bps = 8_770;
    let drift_verdict = evaluate_gate_sys01_m0_coverage(&table, &drifted).expect("eval drift");
    assert!(!drift_verdict.passed);
    assert!(drift_verdict.requires_supersession);
    assert_eq!(drift_verdict.discrepancy_bps, 13);

    // Bare GATE-DATA-08 without BD-059 witness -> FPLINE-REF-561 (StaleAnchor).
    let mut bare = base_input.clone();
    bare.includes_bd059_witness = false;
    assert_eq!(evaluate_gate_sys01_m0_coverage(&table, &bare).unwrap_err().refusal_code(), 561);

    // Stale slot version (v1 instead of v2) -> FPLINE-REF-561.
    let mut stale = base_input.clone();
    stale.bound_slot_version = 1;
    stale.bound_slot_record_id = v1.record_id;
    assert_eq!(evaluate_gate_sys01_m0_coverage(&table, &stale).unwrap_err().refusal_code(), 561);

    // Wrong cut_anchor_id -> FPLINE-REF-561.
    let mut wrong_cut = base_input.clone();
    wrong_cut.cut_anchor_id = "anc_other".to_owned();
    assert_eq!(evaluate_gate_sys01_m0_coverage(&table, &wrong_cut).unwrap_err().refusal_code(), 561);

    // Mismatched bcv_id, spoofed b7_reference_min_bps, or empty commit -> FPLINE-REF-561.
    let mut bad_bcv = base_input.clone();
    bad_bcv.bd059_bcv_id = "bcv_other".to_owned();
    assert_eq!(evaluate_gate_sys01_m0_coverage(&table, &bad_bcv).unwrap_err().refusal_code(), 561);
    let mut spoof_ref = base_input.clone();
    spoof_ref.b7_reference_min_bps = 8_762;
    assert_eq!(evaluate_gate_sys01_m0_coverage(&table, &spoof_ref).unwrap_err().refusal_code(), 561);
    let mut empty_commit = base_input;
    empty_commit.candidate_commit = "   ".to_owned();
    assert_eq!(evaluate_gate_sys01_m0_coverage(&table, &empty_commit).unwrap_err().refusal_code(), 561);

    // Pass vs fail with identical discrepancy_bps=5 around 8_005 MUST have distinct receipt_digest!
    let mut t_edge = SysSlotTable::new();
    let mut edge_slot = make_sys_gas_1(1, None, "anc_e");
    if let SlotEvidence::GasBoundaryRule1 { ref mut windows, ref mut min_quarter_bps, ref mut b7_reference_min_bps, .. } = edge_slot.evidence {
        windows.retain(|w| w.kind == WindowKind::Annual);
        windows.push(gas_window("2024-Q1", WindowKind::Quarterly, 8_005));
        *min_quarter_bps = 8_005;
        *b7_reference_min_bps = 8_005;
    }
    let es = t_edge.register(edge_slot).unwrap();
    let mk_in = |obs: u32| GateSys01CoverageInput {
        cut_anchor_id: "anc_e".into(),
        candidate_commit: "abc".into(),
        slot_key: "SYS-GAS-1".into(),
        bound_slot_record_id: es.record_id.clone(),
        bound_slot_version: 1,
        bd059_bcv_id: "bcv_alliance_2025".into(),
        observed_min_quarter_bps: obs,
        b7_reference_min_bps: 8_005,
        includes_bd059_witness: true,
        witness_digest: hash(b"w"),
    };
    let vp = evaluate_gate_sys01_m0_coverage(&t_edge, &mk_in(8_010)).unwrap();
    let vf = evaluate_gate_sys01_m0_coverage(&t_edge, &mk_in(8_000)).unwrap();
    assert!(vp.passed && !vf.passed);
    assert_ne!(vp.receipt_digest, vf.receipt_digest);

    // None vs Some("") fuel_excluded_reason MUST produce distinct slot digests!
    let mut t_none = SysSlotTable::new();
    let mut t_empty = SysSlotTable::new();
    let mut rn = make_sys_gas_1(1, None, "anc_f");
    let mut re = make_sys_gas_1(1, None, "anc_f");
    if let SlotEvidence::GasBoundaryRule1 { ref mut fuel_excluded_reason, .. } = rn.evidence {
        *fuel_excluded_reason = None;
    }
    if let SlotEvidence::GasBoundaryRule1 { ref mut fuel_excluded_reason, .. } = re.evidence {
        *fuel_excluded_reason = Some(String::new());
    }
    assert_ne!(t_none.register(rn).unwrap().digest, t_empty.register(re).unwrap().digest);

    // Mismatched min_quarter_bps vs actual Quarterly window -> 201; changing evidence changes digest!
    let mut t_a = SysSlotTable::new();
    let mut t_b = SysSlotTable::new();
    let rec_a = make_sys_gas_1(1, None, "anc_x");
    let mut rec_b = make_sys_gas_1(1, None, "anc_x");
    if let SlotEvidence::GasBoundaryRule1 { ref mut windows, .. } = rec_b.evidence {
        windows[2].coverage_bps = 8_800;
    }
    // Without updating min_quarter_bps, register refuses 201!
    assert_eq!(t_b.register(rec_b.clone()).unwrap_err().refusal_code(), 201);
    if let SlotEvidence::GasBoundaryRule1 { ref mut min_quarter_bps, .. } = rec_b.evidence {
        *min_quarter_bps = 8_800;
    }
    let ra = t_a.register(rec_a).expect("ra");
    let rb = t_b.register(rec_b).expect("rb");
    assert_ne!(ra.digest, rb.digest, "changing evidence windows must change slot digest");
    assert_ne!(ra.record_id, rb.record_id);
}
