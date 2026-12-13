//! `BD-161` Cargo integration test wrapper + compiled Rust probes for
//! `tests/e2e/bd161_liquids_month.sh` (`KA-LIQ-02`..`KA-LIQ-05`, `FMT-TESTLOG-1` CAS logs,
//! invalid-log exit-8 verification).
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_batch::{
    ApportionmentRule, Batch, BillingBasis, Cycle, JurisdictionalBasis, LinefillLot,
    LinefillRecord, LiquidsNomination, QualitySchedule, QualityTender, SegmentFlowSpec,
    SegmentMonthBalance, ShipperHistory, ShipperStatus, TitleOwner, ZeroSumDeclaration,
    format_rat_scaled, handle_apportionment_prepare, handle_batch_position_show,
    handle_cycle_prepare, handle_linefill_show, handle_qbank_show, pipe_linefill_whole_bbl,
    quote_mass_against_price,
};
use fpline_core::hash::hash;
use fpline_formats::json::{Value as JsonValue, encode_sorted};
use fpline_formats::testlog;
use fpline_money::{Ccy, Price};
use fpline_time::{CivilDate, Month};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, KindAndBasis, LiqBasis, Mass, Rational, Registry,
    RoundingMode, RoundingRule, RuleId, Source, Unit,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-batch sits two levels below repo root")
        .to_path_buf()
}

fn emit_probe_json(value: &JsonValue) {
    let bytes = encode_sorted(value).expect("encode probe JSON");
    println!("BD161_JSON:{}", String::from_utf8(bytes).expect("UTF-8"));
}

fn r(n: i128) -> Rational {
    Rational::from_integer(n)
}

fn frac(n: i128, d: u128) -> Rational {
    Rational::new(n, d).expect("valid rational")
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd161_liquids_month.sh"]
fn bd161_probe_synthetic_liquids_month() {
    let m = Month::new(2027, 3).unwrap();
    let rule = ApportionmentRule::enbridge_nd(25, 1_000, "ENBRIDGE-ND-ITEM-14").unwrap();
    let noms = vec![
        LiquidsNomination {
            nomination_id: "lnm_r1".into(),
            shipper_id: "REG-1".into(),
            month: m,
            nomination_month: None,
            forbidden_gas_cycle: None,
            origin: "HARDISTY".into(),
            destination: "CUSHING".into(),
            route_segments: vec!["SEG-2".into()],
            receiving_terminal: None,
            grade: "WCS".into(),
            submitted_volume: r(70_000),
            verified_volume: Some(r(70_000)),
            committed: false,
            jurisdictional_basis: JurisdictionalBasis::IcaOil,
            agreement_ref: None,
            tariff_ref: "ENBRIDGE-ND-FERC-SYNTH".into(),
            clause_citation: "ENBRIDGE-ND-ITEM-14".into(),
            timestamp_unix_secs: 1_800_000_000,
            creditworthy: true,
            in_spec: true,
            rate_on_file: true,
        },
        LiquidsNomination {
            nomination_id: "lnm_r2".into(),
            shipper_id: "REG-2".into(),
            month: m,
            nomination_month: None,
            forbidden_gas_cycle: None,
            origin: "HARDISTY".into(),
            destination: "CUSHING".into(),
            route_segments: vec!["SEG-2".into()],
            receiving_terminal: None,
            grade: "WCS".into(),
            submitted_volume: r(50_000),
            verified_volume: Some(r(50_000)),
            committed: false,
            jurisdictional_basis: JurisdictionalBasis::IcaOil,
            agreement_ref: None,
            tariff_ref: "ENBRIDGE-ND-FERC-SYNTH".into(),
            clause_citation: "ENBRIDGE-ND-ITEM-14".into(),
            timestamp_unix_secs: 1_800_000_000,
            creditworthy: true,
            in_spec: true,
            rate_on_file: true,
        },
        LiquidsNomination {
            nomination_id: "lnm_n1".into(),
            shipper_id: "NEW-1".into(),
            month: m,
            nomination_month: None,
            forbidden_gas_cycle: None,
            origin: "HARDISTY".into(),
            destination: "CUSHING".into(),
            route_segments: vec!["SEG-2".into()],
            receiving_terminal: None,
            grade: "WCS".into(),
            submitted_volume: r(5_000),
            verified_volume: Some(r(5_000)),
            committed: false,
            jurisdictional_basis: JurisdictionalBasis::IcaOil,
            agreement_ref: None,
            tariff_ref: "ENBRIDGE-ND-FERC-SYNTH".into(),
            clause_citation: "ENBRIDGE-ND-ITEM-14".into(),
            timestamp_unix_secs: 1_800_000_000,
            creditworthy: true,
            in_spec: true,
            rate_on_file: true,
        },
    ];
    let hists = BTreeMap::from([
        (
            "REG-1".into(),
            ShipperHistory {
                history_id: "hst_r1".into(),
                shipper_id: "REG-1".into(),
                base_period: "2026-03..2027-02".into(),
                shipments: r(60_000),
                status: ShipperStatus::Regular,
                status_change_date: None,
                transfer_restricted: true,
                transferred_from: None,
                transfer_approved: false,
            },
        ),
        (
            "REG-2".into(),
            ShipperHistory {
                history_id: "hst_r2".into(),
                shipper_id: "REG-2".into(),
                base_period: "2026-03..2027-02".into(),
                shipments: r(30_000),
                status: ShipperStatus::Regular,
                status_change_date: None,
                transfer_restricted: true,
                transferred_from: None,
                transfer_approved: false,
            },
        ),
    ]);

    // Step 1: KA-LIQ-04 Apportionment prepare + identity-swap self-check
    let apr = handle_apportionment_prepare(
        "C900001",
        "m1_synth",
        "1a2b3c4d",
        "SYS-LIQ-1",
        "SEG-2",
        m,
        r(100_000),
        &rule,
        &noms,
        &hists,
    )
    .expect("apportionment prepare");
    // Also check equal-share (10, cap 8, tenders 2 & 8 -> awards 2 & 8)
    let eq_rule = ApportionmentRule::synthetic_equal_share_reserve(10, 8, "SYNTH-EQ-5").unwrap();
    let mut eq_n1 = noms[2].clone();
    eq_n1.shipper_id = "EQ-1".into();
    eq_n1.submitted_volume = r(2);
    eq_n1.verified_volume = Some(r(2));
    let mut eq_n2 = noms[2].clone();
    eq_n2.shipper_id = "EQ-2".into();
    eq_n2.submitted_volume = r(8);
    eq_n2.verified_volume = Some(r(8));
    let eq_apr = fpline_batch::apportion_segment("SEG-EQ", m, r(10), &eq_rule, &[eq_n1, eq_n2], &BTreeMap::new()).unwrap();

    // Step 2: KA-LIQ-03 Cycle sequence + exact constant-flow arrival L*A/Q
    let spec = SegmentFlowSpec {
        segment_id: "SEG-2".into(),
        basis: LiqBasis::Gsv60F,
        length: r(100),
        area_vol_per_len: r(2_772),
        flow_rate_vol_per_time: r(11_550),
        time_unit: "hours".into(),
        seconds_per_time_unit: 3_600,
    };
    let cyc = Cycle {
        cycle_id: "cyc_2027_03_01".into(),
        segment_id: "SEG-2".into(),
        period: "NM2027-03".into(),
        grade_sequence: vec!["WCS".into()],
        minimum_batch_sizes_bbl: BTreeMap::from([("WCS".into(), r(10_000))]),
    };
    let batch = Batch {
        batch_id: "btch_m1_001".into(),
        shipper_id: "REG-1".into(),
        grade: "WCS".into(),
        volume_bbl: r(27_720),
        basis: LiqBasis::Gsv60F,
        origin: "HARDISTY".into(),
        destination: "CUSHING".into(),
        tender_time_unix_secs: 1_800_000_000,
        sequence_position: 1,
        head_mile: Rational::ZERO,
        tail_mile: Rational::ZERO,
        delivery_time_unix_secs: None,
        delivery_ticket_legal_fact_id: Some("lf_dtkt_m1_001".into()),
        tracking_evidence_class: "ModelledSynthetic".into(),
    };
    let seq = handle_cycle_prepare(cyc, std::slice::from_ref(&batch), &spec).expect("cycle prepare");
    let pos = handle_batch_position_show(&seq.batches[0], &spec, 1_800_043_200).expect("batch position");

    // Step 3: KA-LIQ-02 Quality bank (sulfur counterexample + 182 Prices law refusal)
    let b_bbl: BasisId = "BASE-GSV60F-BBL".parse().unwrap();
    let b_kg: BasisId = "SI".parse().unwrap();
    let b_dens: BasisId = "BASE-DENS-GSV60F".parse().unwrap();
    let src = Source::new("fixture:bd161", hash(b"bd161")).unwrap();
    let rounding = RoundingRule::new(RuleId::parse("ROUND-HALF-UP").unwrap(), RoundingMode::HalfUp, src.clone()).unwrap();
    let reg = Registry::new(
        vec![
            BasisRow::new(b_bbl.clone(), Unit::Barrel, BasisDefinition::Liquid(LiqBasis::Gsv60F), src.clone()).unwrap(),
            BasisRow::new(b_kg.clone(), Unit::Kilogram, BasisDefinition::Mass, src.clone()).unwrap(),
            BasisRow::new(b_dens.clone(), Unit::KgPerCubicMetre, BasisDefinition::Density(LiqBasis::Gsv60F), src).unwrap(),
        ],
        vec![rounding.clone()],
    ).unwrap();
    let ta = QualityTender::from_bbl_density_sulfur(
        "SHIP-A", "asy_a", None, r(1_000), r(800), Rational::ZERO, LiqBasis::Gsv60F,
        b_bbl.clone(), b_kg.clone(), b_dens.clone(), &reg,
    ).unwrap();
    let tb = QualityTender::from_bbl_density_sulfur(
        "SHIP-B", "asy_b", None, r(1_000), r(1_000), frac(2, 100), LiqBasis::Gsv60F,
        b_bbl.clone(), b_kg.clone(), b_dens, &reg,
    ).unwrap();
    let qb_sched = QualitySchedule::LinearSulfur {
        tariff_clause: "QB-SULFUR-ITEM-20".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: b_bbl.clone() },
        dollars_per_1pct_sulfur: frac(-1, 2),
    };
    let qb = handle_qbank_show(
        "NM2027-03",
        &[ta, tb],
        &qb_sched,
        ZeroSumDeclaration::CitedResidualKey {
            residual_key: "RES-QB-01".into(),
            tariff_clause: "QB-SULFUR-ITEM-20(d)".into(),
        },
        &rounding,
    ).expect("qbank show");
    let p_bbl = Price::new(Ccy::Usd, -50, 2, KindAndBasis { kind: "liq_volume", basis: b_bbl }).unwrap();
    let m_kg = Mass::new(1_000, 0, 0, 3, b_kg, &reg).unwrap();
    let ref_182 = quote_mass_against_price(&p_bbl, &m_kg, &rounding).unwrap_err().refusal_code();

    // Step 4: KA-LIQ-05 Linefill title lots + idempotent shipper exit (110,905 bbl) + 154 balance
    let total_lf = pipe_linefill_whole_bbl(frac(2_325, 100), r(100)).unwrap();
    let mut lf = LinefillRecord::build_validated(
        "SEG-2",
        LiqBasis::Gsv60F,
        r(total_lf),
        Rational::ZERO,
        "working_capital_60_usd_bbl",
        vec![
            LinefillLot {
                lot_id: "lot_ship_40".into(),
                owner: TitleOwner::Shipper("REG-1".into()),
                custodian: "CARRIER-1".into(),
                quantity_bbl: r(110_905),
                basis: LiqBasis::Gsv60F,
                grade: "WCS".into(),
                funded_by: "REG-1".into(),
                accounting_policy: "shipper_inventory".into(),
                tariff_clause: "TRF-LF-18".into(),
                tariff_cap_bbl: Some(r(120_000)),
                return_obligation: None,
                rate_base_treatment_asserted: false,
                booked_as_carrier_revenue: false,
            },
            LinefillLot {
                lot_id: "lot_carr_45".into(),
                owner: TitleOwner::Carrier("CARRIER-1".into()),
                custodian: "CARRIER-1".into(),
                quantity_bbl: r(124_768),
                basis: LiqBasis::Gsv60F,
                grade: "WCS".into(),
                funded_by: "CARRIER-1".into(),
                accounting_policy: "carrier_linefill".into(),
                tariff_clause: "TRF-LF-18".into(),
                tariff_cap_bbl: None,
                return_obligation: None,
                rate_base_treatment_asserted: false,
                booked_as_carrier_revenue: false,
            },
            LinefillLot {
                lot_id: "lot_jv_15".into(),
                owner: TitleOwner::JointVenture("JV-1".into()),
                custodian: "CARRIER-1".into(),
                quantity_bbl: r(41_589),
                basis: LiqBasis::Gsv60F,
                grade: "WCS".into(),
                funded_by: "JV-1".into(),
                accounting_policy: "jv_inventory".into(),
                tariff_clause: "TRF-LF-18".into(),
                tariff_cap_bbl: None,
                return_obligation: None,
                rate_base_treatment_asserted: false,
                booked_as_carrier_revenue: false,
            },
        ],
    ).expect("linefill build");
    let exit_dt = CivilDate::new(2027, 9, 30).unwrap();
    let obs1 = lf.process_shipper_exit("REG-1", exit_dt, "TRF-LF-18(e)").unwrap();
    let obs2 = lf.process_shipper_exit("REG-1", exit_dt, "TRF-LF-18(e)").unwrap();
    let lf_view = handle_linefill_show(&lf, Some("REG-1")).unwrap();
    let ref_154 = SegmentMonthBalance::close(
        "SEG-2", "NM2027-03", r(100_000), r(98_000), r(500), r(500), r(250),
    ).unwrap_err().refusal_code();

    let payload = JsonValue::Object(vec![
        ("apr_effect_key".into(), JsonValue::String(apr.effect_key)),
        ("apr_event_id".into(), JsonValue::String(apr.event.event_id)),
        ("apr_swap_self_check".into(), JsonValue::Bool(apr.event.identity_swap_self_check_passed)),
        ("apr_new1_award".into(), JsonValue::String(format_rat_scaled(apr.event.allocations["NEW-1"].awarded_volume, 0).unwrap())),
        ("eq_award_1".into(), JsonValue::String(format_rat_scaled(eq_apr.allocations["EQ-1"].awarded_volume, 0).unwrap())),
        ("eq_award_2".into(), JsonValue::String(format_rat_scaled(eq_apr.allocations["EQ-2"].awarded_volume, 0).unwrap())),
        ("arrival_hours".into(), JsonValue::String(format_rat_scaled(pos.arrival_duration_units, 0).unwrap())),
        ("head_mile_mid".into(), JsonValue::String(format_rat_scaled(pos.head_position, 0).unwrap())),
        ("tail_mile_mid".into(), JsonValue::String(format_rat_scaled(pos.tail_position, 0).unwrap())),
        ("qb_blend_density".into(), JsonValue::String(format_rat_scaled(qb.physical_blend.blend_density_kg_m3, 1).unwrap())),
        ("qb_blend_api".into(), JsonValue::String(format_rat_scaled(qb.physical_blend.blend_api_60f, 2).unwrap())),
        ("qb_blend_sulfur_pct".into(), JsonValue::String(format_rat_scaled(qb.physical_blend.blend_sulfur_mass_fraction.checked_mul(r(100)).unwrap(), 4).unwrap())),
        ("qb_residual_cents".into(), JsonValue::Number(qb.sum_qb_money.minor().to_string())),
        ("ref_182".into(), JsonValue::Number(ref_182.to_string())),
        ("lf_total_bbl".into(), JsonValue::Number(total_lf.to_string())),
        ("lf_shipper_col_bbl".into(), JsonValue::String(format_rat_scaled(lf_view.owner_columns["shipper:REG-1"], 0).unwrap())),
        ("lf_exit_ob_bbl".into(), JsonValue::String(format_rat_scaled(obs1[0].quantity_bbl, 0).unwrap())),
        ("lf_exit_idempotent".into(), JsonValue::Bool(obs1 == obs2)),
        ("lf_rate_base_asserted".into(), JsonValue::Bool(lf_view.rate_base_treatment_asserted)),
        ("ref_154".into(), JsonValue::Number(ref_154.to_string())),
    ]);
    emit_probe_json(&payload);
}

#[test]
fn e2e_bd_161_liquids_month_and_fmt_testlog_cas_validation() {
    let root = repo_root();
    let script = root.join("tests/e2e/bd161_liquids_month.sh");
    let exe = std::env::current_exe().expect("current test binary path");

    let scratch = std::env::temp_dir().join(format!("fpline_bd161_e2e_{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).expect("create scratch dir");
    let cas_dir = scratch.join("cas");
    let log_out = scratch.join("bd161_liquids_month.ndjson");

    let output = Command::new("bash")
        .arg(&script)
        .current_dir(&root)
        .env("BATCH_PROBE_BIN", &exe)
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .env("BD161_CAS_DIR", &cas_dir)
        .output()
        .expect("spawn bd161_liquids_month.sh");

    assert!(
        output.status.success(),
        "bd161_liquids_month.sh failed ({}):\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    // Verify primary FMT-TESTLOG-1 log AND all 4 CAS-stored KA-LIQ-02..05 logs decode cleanly!
    let main_bytes = fs::read(&log_out).expect("read main FMT-TESTLOG-1 log");
    let decoded = testlog::decode(&main_bytes).expect("main log must decode as valid FMT-TESTLOG-1");
    assert!(decoded.len() >= 8, "expected >= 8 logged FMT-TESTLOG-1 records (run.start + steps + run.end)");

    for gate in ["KA-LIQ-02", "KA-LIQ-03", "KA-LIQ-04", "KA-LIQ-05"] {
        let manifest_path = cas_dir.join(format!("{gate}.digest"));
        let dig_hex = fs::read_to_string(&manifest_path)
            .unwrap_or_else(|e| panic!("missing CAS digest manifest for {gate}: {e}"));
        let dig_hex = dig_hex.trim();
        assert_eq!(dig_hex.len(), 64, "CAS digest must be 64 hex chars");
        let cas_blob = fs::read(cas_dir.join(dig_hex))
            .unwrap_or_else(|e| panic!("missing CAS blob {dig_hex} for {gate}: {e}"));
        assert_eq!(
            hash(&cas_blob).to_hex(),
            dig_hex,
            "CAS blob BLAKE3 digest mismatch for {gate}"
        );
        let gate_log = testlog::decode(&cas_blob)
            .unwrap_or_else(|e| panic!("CAS log for {gate} failed FMT-TESTLOG-1 decode: {e}"));
        assert!(!gate_log.is_empty());
    }

    let _ = fs::remove_dir_all(&scratch);
}
