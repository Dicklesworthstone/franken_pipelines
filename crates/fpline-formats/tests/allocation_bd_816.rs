#![forbid(unsafe_code)]

//! BD-816 unit, property/metamorphic, golden, negative, and fuzz-smoke tests for the
//! neutral S0 M1 allocation contract (`sch_`, `ms_`, `alc_`, `FMT-CURTAIL-1` `curt_`,
//! and neutral `bil_` curtailment service-credit citation).

#[path = "../fuzz/fuzz_targets/fpln_codec_driver.rs"]
mod fpln_codec_driver;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fpline_core::hash::hash;
use fpline_core::{
    AllocationId, AnchorId, ContractId, CurtailmentEventId, MeasurementVintageId, NominationId,
    PointId, ReceiptId, RuntimeId, ScheduledQuantityId,
};
use fpline_formats::allocation::{
    ALC_CURRENT_VERSION, Allocation, AllocationError, AllocationMethod, AllocationParty,
    AllocationState, AnyAllocationRecord, CURT_CURRENT_VERSION, CurtailmentCitation,
    CurtailmentEvent, GasDayKey, KIND_ALLOCATION, KIND_CURTAILMENT_EVENT,
    KIND_MEASUREMENT_VINTAGE, KIND_SCHEDULED_QUANTITY, KIND_SERVICE_CREDIT_CITATION,
    MS_CURRENT_VERSION, MeasurementVintage, NaesbCycle, PriorityClass, ReceiptRef,
    SCH_CURRENT_VERSION, SCH_LEGACY_VERSION, ScheduledQuantity, ServiceCreditCitation,
    decode_allocation, decode_any, decode_curtailment_event, decode_measurement_vintage,
    decode_scheduled_quantity, decode_service_credit_citation,
};
use fpline_formats::frame;
use fpline_formats::json::{Value as JsonValue, encode_sorted, parse as parse_json};
use fpline_formats::{CodecError, QtyParts};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-formats sits two levels below repo root")
        .to_path_buf()
}

fn allocation_fixtures_dir() -> PathBuf {
    repo_root().join("fixtures/formats/allocation")
}

fn dth(mantissa: i128, unit: &str) -> QtyParts {
    QtyParts {
        mantissa,
        scale: 0,
        kind: unit.to_string(),
        basis: "BTU-IT".to_string(),
        currency: None,
        source_scale: 0,
        reporting_scale: 0,
    }
}

fn rcpt(id: &str, seed: &str) -> ReceiptRef {
    ReceiptRef {
        receipt_id: ReceiptId::parse(id).expect("valid receipt id"),
        digest: *hash(seed.as_bytes()).as_bytes(),
    }
}

fn sample_curtailment_event() -> CurtailmentEvent {
    let mut credit_inputs = BTreeMap::new();
    credit_inputs.insert("firm_reservation_shortfall".to_string(), dth(20, "Dth"));
    CurtailmentEvent {
        id: CurtailmentEventId::parse("curt_20250201_001").unwrap(),
        event_vintage: 1,
        supersedes: None,
        system_id: "SYS-GAS-1".to_string(),
        gas_day: GasDayKey::new(2025, 2, 1).unwrap(),
        cycle: NaesbCycle::Intraday1,
        event_instant_unix_secs: 1_738_425_600,
        affected_scope: vec!["PT-100".to_string(), "SEG-MAIN-01".to_string()],
        schedule_vintage: 2,
        shortfall: dth(20, "Dth_per_d"),
        remaining_flow_limit: dth(80, "Dth_per_d"),
        elapsed_qty: dth(25, "Dth"),
        applied_rule: "TRF-GTC-12.3-v2".to_string(),
        cause: "compressor_outage".to_string(),
        predecessor_schedules: vec![
            ScheduledQuantityId::parse("sch_pre_001").unwrap(),
            ScheduledQuantityId::parse("sch_pre_002").unwrap(),
        ],
        affected_rights: vec![
            ContractId::parse("CTR-FT-001").unwrap(),
            ContractId::parse("CTR-FT-002").unwrap(),
        ],
        notice_receipts: vec![rcpt("rcpt_notice_curt_1", "notice-1")],
        credit_inputs,
        initiating_schedule_receipt: rcpt("rcpt_sch_init_1", "init-sch-1"),
        anchor_id: AnchorId::parse("anc_0000000000000010").unwrap(),
        originating_receipt: rcpt("rcpt_curt_orig_1", "curt-orig-1"),
        source_access_scope: "scope:public-tariff-curtailment".to_string(),
    }
}

// ============================================================================
// Unit tests named by BD-816
// ============================================================================

#[test]
fn sch_roundtrip() {
    let curt = sample_curtailment_event();
    let cite = curt.citation().expect("derive citation");
    let sch = ScheduledQuantity {
        id: ScheduledQuantityId::parse("sch_20250201_id1_001").unwrap(),
        nom: NominationId::parse("nom_20250201_001").unwrap(),
        point: PointId::parse("PT-100").unwrap(),
        gas_day: GasDayKey::new(2025, 2, 1).unwrap(),
        cycle: NaesbCycle::Intraday1,
        qty: dth(80, "Dth_per_d"),
        priority_class: PriorityClass::FirmPrimary,
        binding_constraint: Some("SEG-MAIN-01:cap".to_string()),
        bumped_qty: dth(20, "Dth_per_d"),
        epsq: dth(25, "Dth_per_d"),
        posted_receipt: Some(rcpt("rcpt_sch_posted_1", "sch-posted-1")),
        receipt_scope: "scope:public-tariff-curtailment".to_string(),
        curtailment_ref: Some(cite),
    };
    let bytes = sch.encode_v2().expect("encode sch v2");
    let decoded = decode_scheduled_quantity(&bytes).expect("decode sch v2");
    assert_eq!(decoded.wire_version, SCH_CURRENT_VERSION);
    assert_eq!(decoded.original_bytes_digest, hash(&bytes));
    assert_eq!(decoded.record, sch);
    assert_eq!(decoded.record.encode_v2().unwrap(), bytes);
}

#[test]
fn ms_roundtrip() {
    let ms = MeasurementVintage {
        id: MeasurementVintageId::parse("ms_pt100_20250201_v1").unwrap(),
        point: PointId::parse("PT-100").unwrap(),
        gas_day: GasDayKey::new(2025, 2, 1).unwrap(),
        vintage: 1,
        measured_qty: dth(100, "Dth"),
        basis_ref: "BTU-IT/14.73psia/60F".to_string(),
        source_receipt: rcpt("rcpt_meter_pt100_v1", "meter-100"),
    };
    let bytes = ms.encode().expect("encode ms");
    let decoded = decode_measurement_vintage(&bytes).expect("decode ms");
    assert_eq!(decoded, ms);
    assert_eq!(decoded.encode().unwrap(), bytes);
}

#[test]
fn alc_roundtrip() {
    let states = [
        (AllocationState::Provisional, None),
        (AllocationState::Binding, None),
        (AllocationState::PriorPeriodAdjusted, Some("alc_prev_001")),
    ];
    for (idx, (state, supersedes)) in states.into_iter().enumerate() {
        let alc = Allocation::try_new(
            &format!("alc_state_{idx}"),
            "PT-100",
            GasDayKey::new(2025, 2, 1).unwrap(),
            AllocationParty::ShipperContract {
                shipper_id: "SHP-ALPHA".to_string(),
                contract_id: ContractId::parse("CTR-FT-001").unwrap(),
            },
            dth(60, "Dth"),
            AllocationMethod::Pda,
            Some("ms_pt100_20250201_v1"),
            state,
            supersedes,
            None,
        )
        .expect("construct valid alc");
        let bytes = alc.encode().expect("encode alc");
        let decoded = decode_allocation(&bytes).expect("decode alc");
        assert_eq!(decoded, alc);
        assert_eq!(decoded.state, state);
        assert_eq!(decoded.encode().unwrap(), bytes);
    }
}

#[test]
fn curt_roundtrip() {
    let curt = sample_curtailment_event();
    let bytes = curt.encode().expect("encode curt");
    let decoded = decode_curtailment_event(&bytes).expect("decode curt");
    assert_eq!(decoded, curt.canonicalized().unwrap());
    assert_eq!(decoded.encode().unwrap(), bytes);

    // Superseding vintage preserves replayability of v1 while appending v2.
    let mut v2 = curt.clone();
    v2.id = CurtailmentEventId::parse("curt_20250201_001_v2").unwrap();
    v2.event_vintage = 2;
    v2.supersedes = Some(curt.id.clone());
    v2.shortfall = dth(18, "Dth_per_d");
    let bytes_v2 = v2.encode().expect("encode superseding curt");
    let decoded_v2 = decode_curtailment_event(&bytes_v2).expect("decode superseding curt");
    assert_eq!(decoded_v2.supersedes.as_ref(), Some(&curt.id));
    assert_eq!(decode_curtailment_event(&bytes).unwrap(), decoded);

    // Direct ServiceCreditCitation typed round-trip citing the curtailment event.
    let credit = ServiceCreditCitation {
        billing_id: RuntimeId::parse("bil_curt_roundtrip_1").unwrap(),
        contract_id: ContractId::parse("CTR-FT-001").unwrap(),
        allocation_id: AllocationId::parse("alc_curt_roundtrip_1").unwrap(),
        gas_day: GasDayKey::new(2025, 2, 1).unwrap(),
        credited_qty: dth(20, "Dth"),
        curtailment_ref: curt.citation().unwrap(),
    };
    let credit_bytes = credit.encode().expect("encode bil credit");
    let credit_decoded = decode_service_credit_citation(&credit_bytes).expect("decode bil credit");
    assert_eq!(credit_decoded, credit);
    assert_eq!(credit_decoded.encode().unwrap(), credit_bytes);
}

#[test]
fn alc_cites_ms() {
    let missing = Allocation::try_new(
        "alc_missing_ms",
        "PT-100",
        GasDayKey::new(2025, 2, 1).unwrap(),
        AllocationParty::ShipperContract {
            shipper_id: "SHP-ALPHA".to_string(),
            contract_id: ContractId::parse("CTR-FT-001").unwrap(),
        },
        dth(60, "Dth"),
        AllocationMethod::Pda,
        None,
        AllocationState::Binding,
        None,
        None,
    );
    assert_eq!(
        missing,
        Err(AllocationError::Codec(CodecError::MissingField("ms")))
    );

    let blank = Allocation::try_new(
        "alc_blank_ms",
        "PT-100",
        GasDayKey::new(2025, 2, 1).unwrap(),
        AllocationParty::ShipperContract {
            shipper_id: "SHP-ALPHA".to_string(),
            contract_id: ContractId::parse("CTR-FT-001").unwrap(),
        },
        dth(60, "Dth"),
        AllocationMethod::Pda,
        Some("   "),
        AllocationState::Binding,
        None,
        None,
    );
    assert_eq!(
        blank,
        Err(AllocationError::Codec(CodecError::MissingField("ms")))
    );

    let wrong_prefix = Allocation::try_new(
        "alc_bad_ms",
        "PT-100",
        GasDayKey::new(2025, 2, 1).unwrap(),
        AllocationParty::ShipperContract {
            shipper_id: "SHP-ALPHA".to_string(),
            contract_id: ContractId::parse("CTR-FT-001").unwrap(),
        },
        dth(60, "Dth"),
        AllocationMethod::Pda,
        Some("sch_not_an_ms"),
        AllocationState::Binding,
        None,
        None,
    );
    assert!(matches!(
        wrong_prefix,
        Err(AllocationError::InvalidId { field: "ms", .. })
    ));
}

#[test]
fn oba_operator_party() {
    let alc = Allocation::try_new(
        "alc_oba_op_001",
        "PT-100",
        GasDayKey::new(2025, 2, 1).unwrap(),
        AllocationParty::ObaOperatorAccount {
            operator_account_id: "OBA-INTERCONNECT-EAST-01".to_string(),
        },
        dth(-12, "Dth"),
        AllocationMethod::Oba,
        Some("ms_pt100_20250201_v1"),
        AllocationState::Binding,
        None,
        None,
    )
    .expect("construct OBA allocation without shipper contract");
    let bytes = alc.encode().expect("encode OBA alc");
    let decoded = decode_allocation(&bytes).expect("decode OBA alc");
    assert_eq!(decoded, alc);
    assert!(matches!(
        decoded.party,
        AllocationParty::ObaOperatorAccount { .. }
    ));
    let json_text = String::from_utf8(
        encode_sorted(&decoded.to_json()).expect("encode OBA json"),
    )
    .unwrap();
    assert!(json_text.contains("\"kind\":\"oba_operator_account\""));
    assert!(!json_text.contains("\"contract_id\""));
    assert!(!json_text.contains("\"shipper_id\""));
}

// ============================================================================
// Property & metamorphic invariants
// ============================================================================

#[test]
fn property_decode_encode_identity_and_order_invariance() {
    let cycles = [
        NaesbCycle::Timely,
        NaesbCycle::Evening,
        NaesbCycle::Intraday1,
        NaesbCycle::Intraday2,
        NaesbCycle::Intraday3,
    ];
    let priorities = [
        PriorityClass::FirmPrimary,
        PriorityClass::FirmSecondary,
        PriorityClass::Interruptible,
        PriorityClass::MakeUp,
    ];
    let methods = [
        AllocationMethod::Pda,
        AllocationMethod::ProRata,
        AllocationMethod::RankOrder,
        AllocationMethod::Oba,
        AllocationMethod::Swing,
    ];
    let states = [
        AllocationState::Provisional,
        AllocationState::Binding,
        AllocationState::PriorPeriodAdjusted,
    ];

    for i in 0u32..64 {
        let day = 1 + (i % 28) as u8;
        let gd = GasDayKey::new(2025, 1 + ((i / 28) % 12) as u8, day).unwrap();

        // CurtailmentEvent with reversed/permuted insertion order on all set/map fields.
        let mut ci_a = BTreeMap::new();
        ci_a.insert("alpha_shortfall".to_string(), dth(i128::from(i + 1), "Dth"));
        ci_a.insert("zeta_demand".to_string(), dth(i128::from(i + 50), "Dth"));

        let mut ci_b = BTreeMap::new();
        ci_b.insert("zeta_demand".to_string(), dth(i128::from(i + 50), "Dth"));
        ci_b.insert("alpha_shortfall".to_string(), dth(i128::from(i + 1), "Dth"));

        let mut curt_a = CurtailmentEvent {
            id: CurtailmentEventId::parse(&format!("curt_prop_{i:04}")).unwrap(),
            event_vintage: 1,
            supersedes: None,
            system_id: format!("SYS-P{}", i % 7),
            gas_day: gd,
            cycle: cycles[(i as usize) % cycles.len()],
            event_instant_unix_secs: 1_738_000_000 + i64::from(i) * 3600,
            affected_scope: vec![
                format!("PT-{:03}", 100 + i),
                format!("SEG-B-{}", i % 5),
                format!("SEG-A-{}", i % 5),
            ],
            schedule_vintage: 1 + (i % 4),
            shortfall: dth(i128::from(10 + i), "Dth_per_d"),
            remaining_flow_limit: dth(i128::from(200 + i), "Dth_per_d"),
            elapsed_qty: dth(i128::from(i * 3), "Dth"),
            applied_rule: format!("TRF-RULE-{i}"),
            cause: "pressure_drop".to_string(),
            predecessor_schedules: vec![
                ScheduledQuantityId::parse(&format!("sch_p{i}_2")).unwrap(),
                ScheduledQuantityId::parse(&format!("sch_p{i}_1")).unwrap(),
            ],
            affected_rights: vec![
                ContractId::parse(&format!("CTR-Z-{i:03}")).unwrap(),
                ContractId::parse(&format!("CTR-A-{i:03}")).unwrap(),
            ],
            notice_receipts: vec![
                rcpt(&format!("rcpt_n{i}_b"), &format!("nb-{i}")),
                rcpt(&format!("rcpt_n{i}_a"), &format!("na-{i}")),
            ],
            credit_inputs: ci_a,
            initiating_schedule_receipt: rcpt(&format!("rcpt_init_{i}"), &format!("init-{i}")),
            anchor_id: AnchorId::parse(&format!("anc_{i:016x}")).unwrap(),
            originating_receipt: rcpt(&format!("rcpt_orig_{i}"), &format!("orig-{i}")),
            source_access_scope: "scope:prop-curtail".to_string(),
        };

        let mut curt_b = curt_a.clone();
        curt_b.affected_scope.reverse();
        curt_b.predecessor_schedules.reverse();
        curt_b.affected_rights.reverse();
        curt_b.notice_receipts.reverse();
        curt_b.credit_inputs = ci_b;

        let bytes_a = curt_a.encode().unwrap();
        let bytes_b = curt_b.encode().unwrap();
        assert_eq!(bytes_a, bytes_b, "curt encoding must be order-invariant");
        assert_eq!(hash(&bytes_a), hash(&bytes_b));
        assert_eq!(
            encode_sorted(&curt_a.to_json()).unwrap(),
            encode_sorted(&curt_b.to_json()).unwrap(),
            "curt JSON must be order-invariant"
        );
        let decoded_curt = decode_curtailment_event(&bytes_a).unwrap();
        assert_eq!(decoded_curt.encode().unwrap(), bytes_a);
        let cite = decoded_curt.citation().unwrap();

        // ScheduledQuantity v2 round-trip via decode_any
        let sch = ScheduledQuantity {
            id: ScheduledQuantityId::parse(&format!("sch_prop_{i:04}")).unwrap(),
            nom: NominationId::parse(&format!("nom_prop_{i:04}")).unwrap(),
            point: PointId::parse(&format!("PT-{:03}", 100 + i)).unwrap(),
            gas_day: gd,
            cycle: cycles[(i as usize) % cycles.len()],
            qty: dth(i128::from(100 + i), "Dth_per_d"),
            priority_class: priorities[(i as usize) % priorities.len()],
            binding_constraint: (i % 2 == 0).then(|| format!("SEG-{}", i % 9)),
            bumped_qty: dth(i128::from(i % 17), "Dth_per_d"),
            epsq: dth(i128::from(i % 13), "Dth_per_d"),
            posted_receipt: Some(rcpt(&format!("rcpt_sch_{i}"), &format!("sch-{i}"))),
            receipt_scope: "scope:prop-curtail".to_string(),
            curtailment_ref: (i % 2 == 0).then(|| cite.clone()),
        };
        let sch_bytes = sch.encode_v2().unwrap();
        let AnyAllocationRecord::ScheduledQuantity(sch_dec) = decode_any(&sch_bytes).unwrap()
        else {
            panic!("expected ScheduledQuantity");
        };
        assert_eq!(sch_dec.wire_version, SCH_CURRENT_VERSION);
        assert_eq!(sch_dec.record, sch);
        assert_eq!(sch_dec.record.encode_v2().unwrap(), sch_bytes);

        // MeasurementVintage round-trip via decode_any
        let ms = MeasurementVintage {
            id: MeasurementVintageId::parse(&format!("ms_prop_{i:04}")).unwrap(),
            point: PointId::parse(&format!("PT-{:03}", 100 + i)).unwrap(),
            gas_day: gd,
            vintage: 1 + (i % 3),
            measured_qty: dth(i128::from(1000 + i * 7), "Dth"),
            basis_ref: "BTU-IT".to_string(),
            source_receipt: rcpt(&format!("rcpt_ms_{i}"), &format!("ms-{i}")),
        };
        let ms_bytes = ms.encode().unwrap();
        let AnyAllocationRecord::MeasurementVintage(ms_dec) = decode_any(&ms_bytes).unwrap() else {
            panic!("expected MeasurementVintage");
        };
        assert_eq!(ms_dec, ms);
        assert_eq!(ms_dec.encode().unwrap(), ms_bytes);

        // Allocation round-trip via decode_any
        let state = states[(i as usize) % states.len()];
        let sup = (state == AllocationState::PriorPeriodAdjusted)
            .then(|| format!("alc_old_{i:04}"));
        let party = if i % 3 == 0 {
            AllocationParty::ObaOperatorAccount {
                operator_account_id: format!("OBA-OP-{i}"),
            }
        } else {
            AllocationParty::ShipperContract {
                shipper_id: format!("SHP-{i}"),
                contract_id: ContractId::parse(&format!("CTR-FT-{i:03}")).unwrap(),
            }
        };
        let alc = Allocation::try_new(
            &format!("alc_prop_{i:04}"),
            &format!("PT-{:03}", 100 + i),
            gd,
            party,
            dth(i128::from(50 + i), "Dth"),
            methods[(i as usize) % methods.len()],
            Some(ms.id.as_str()),
            state,
            sup.as_deref(),
            Some(cite.clone()),
        )
        .unwrap();
        let alc_bytes = alc.encode().unwrap();
        let AnyAllocationRecord::Allocation(alc_dec) = decode_any(&alc_bytes).unwrap() else {
            panic!("expected Allocation");
        };
        assert_eq!(alc_dec, alc);
        assert_eq!(alc_dec.encode().unwrap(), alc_bytes);

        // ServiceCreditCitation round-trip via decode_any
        let bil = ServiceCreditCitation {
            billing_id: RuntimeId::parse(&format!("bil_prop_{i:04}")).unwrap(),
            contract_id: ContractId::parse(&format!("CTR-FT-{i:03}")).unwrap(),
            allocation_id: alc.id.clone(),
            gas_day: gd,
            credited_qty: dth(i128::from(5 + i % 10), "Dth"),
            curtailment_ref: cite,
        };
        let bil_bytes = bil.encode().unwrap();
        let AnyAllocationRecord::ServiceCreditCitation(bil_dec) = decode_any(&bil_bytes).unwrap()
        else {
            panic!("expected ServiceCreditCitation");
        };
        assert_eq!(bil_dec, bil);
        assert_eq!(bil_dec.encode().unwrap(), bil_bytes);

        // Keep clippy/compiler honest about mutability check on curt_a.
        curt_a.affected_scope.sort();
    }
}

#[test]
fn property_legacy_v1_maps_to_v2_without_fabricating_curt_or_widening_scope() {
    let dir = allocation_fixtures_dir();
    let v1_bytes = fs::read(dir.join("v1/sch_legacy_unreconstructible.bin")).unwrap();
    let v2_pinned = fs::read(dir.join("v2/sch_legacy_mapped.bin")).unwrap();

    let decoded = decode_scheduled_quantity(&v1_bytes).expect("decode legacy v1 sch");
    assert_eq!(decoded.wire_version, SCH_LEGACY_VERSION);
    assert_eq!(decoded.original_bytes_digest, hash(&v1_bytes));
    assert_eq!(decoded.record.curtailment_ref, None);
    assert_eq!(
        decoded.record.receipt_scope,
        "scope:historical-pre-curtail-v1"
    );
    // Original v1 bytes re-encode identically.
    assert_eq!(decoded.record.encode_legacy_v1().unwrap(), v1_bytes);
    // Mapping v1 -> v2 matches the independently pinned v2 golden byte-for-byte.
    let mapped_v2 = decoded.record.encode_v2().unwrap();
    assert_eq!(mapped_v2, v2_pinned);
    assert_eq!(hash(&mapped_v2), hash(&v2_pinned));

    // Property sweep across 32 generated legacy schedules: never fabricates curt_ or alters scope.
    for i in 0u32..32 {
        let scope = format!("scope:legacy-archive-{i:02}");
        let sch = ScheduledQuantity {
            id: ScheduledQuantityId::parse(&format!("sch_leg_{i:03}")).unwrap(),
            nom: NominationId::parse(&format!("nom_leg_{i:03}")).unwrap(),
            point: PointId::parse("PT-100").unwrap(),
            gas_day: GasDayKey::new(2024, 1, 1 + (i % 28) as u8).unwrap(),
            cycle: NaesbCycle::Timely,
            qty: dth(i128::from(40 + i), "Dth_per_d"),
            priority_class: PriorityClass::FirmPrimary,
            binding_constraint: None,
            bumped_qty: dth(0, "Dth_per_d"),
            epsq: dth(0, "Dth_per_d"),
            posted_receipt: Some(rcpt(&format!("rcpt_leg_{i}"), &format!("leg-{i}"))),
            receipt_scope: scope.clone(),
            curtailment_ref: None,
        };
        let raw_v1 = sch.encode_legacy_v1().unwrap();
        let d1 = decode_scheduled_quantity(&raw_v1).unwrap();
        assert_eq!(d1.wire_version, SCH_LEGACY_VERSION);
        assert_eq!(d1.original_bytes_digest, hash(&raw_v1));
        assert_eq!(d1.record.curtailment_ref, None);
        assert_eq!(d1.record.receipt_scope, scope);
        assert_eq!(d1.record.posted_receipt, sch.posted_receipt);

        let mapped = d1.record.encode_v2().unwrap();
        let d2 = decode_scheduled_quantity(&mapped).unwrap();
        assert_eq!(d2.wire_version, SCH_CURRENT_VERSION);
        assert_eq!(d2.record.curtailment_ref, None);
        assert_eq!(d2.record.receipt_scope, scope);
        assert_eq!(d2.record.posted_receipt, sch.posted_receipt);
    }
}

// ============================================================================
// Golden fixture & cross-record curt_ stability verification
// ============================================================================

#[test]
fn golden_allocation_fixtures_match_pinned_bytes_and_blake3() {
    let dir = allocation_fixtures_dir();
    let manifest_bytes = fs::read(dir.join("manifest.json")).expect("read manifest.json");
    let manifest_val = parse_json(&manifest_bytes).expect("parse manifest.json");
    let JsonValue::Object(top) = manifest_val else {
        panic!("manifest must be JSON object");
    };
    let files_val = top
        .iter()
        .find(|(k, _)| k == "files")
        .map(|(_, v)| v)
        .expect("manifest.files");
    let JsonValue::Object(entries) = files_val else {
        panic!("manifest.files must be object");
    };
    assert_eq!(entries.len(), 13, "expected 13 pinned BD-816 golden fixtures");

    let mut decoded_map: BTreeMap<String, AnyAllocationRecord> = BTreeMap::new();

    for (rel_bin, meta_val) in entries {
        let JsonValue::Object(meta) = meta_val else {
            panic!("entry {rel_bin} must be object");
        };
        let expected_b3 = meta
            .iter()
            .find(|(k, _)| k == "blake3")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .expect("entry blake3");
        let expected_len: usize = meta
            .iter()
            .find(|(k, _)| k == "bytes")
            .and_then(|(_, v)| match v {
                JsonValue::Number(n) => n.parse().ok(),
                _ => None,
            })
            .expect("entry bytes");
        let rel_json = meta
            .iter()
            .find(|(k, _)| k == "json")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .expect("entry json");

        let bin_bytes = fs::read(dir.join(rel_bin))
            .unwrap_or_else(|e| panic!("read golden {rel_bin}: {e}"));
        assert_eq!(bin_bytes.len(), expected_len, "byte length mismatch for {rel_bin}");
        assert_eq!(
            format!("blake3:{}", hash(&bin_bytes)),
            expected_b3,
            "BLAKE3 mismatch for {rel_bin}"
        );

        let decoded = decode_any(&bin_bytes)
            .unwrap_or_else(|e| panic!("decode_any failed on golden {rel_bin}: {e}"));
        let reencoded = match &decoded {
            AnyAllocationRecord::ScheduledQuantity(d) => {
                if d.wire_version == SCH_LEGACY_VERSION {
                    d.record.encode_legacy_v1().unwrap()
                } else {
                    d.record.encode_v2().unwrap()
                }
            }
            AnyAllocationRecord::MeasurementVintage(m) => m.encode().unwrap(),
            AnyAllocationRecord::Allocation(a) => a.encode().unwrap(),
            AnyAllocationRecord::CurtailmentEvent(c) => c.encode().unwrap(),
            AnyAllocationRecord::ServiceCreditCitation(s) => s.encode().unwrap(),
        };
        assert_eq!(
            reencoded, bin_bytes,
            "byte-for-byte canonical round-trip failed for golden {rel_bin}"
        );

        // Compare rendered JSON against golden .json file via canonical sorted JSON encoding.
        let golden_json_raw = fs::read(dir.join(rel_json))
            .unwrap_or_else(|e| panic!("read golden json {rel_json}: {e}"));
        let golden_json_val = parse_json(&golden_json_raw)
            .unwrap_or_else(|e| panic!("parse golden json {rel_json}: {e}"));
        let golden_canon = encode_sorted(&golden_json_val).expect("canonicalize golden json");
        let rendered_canon = decoded.to_canonical_json_bytes().expect("render decoded json");
        assert_eq!(
            String::from_utf8(rendered_canon).unwrap(),
            String::from_utf8(golden_canon).unwrap(),
            "canonical JSON mismatch for {rel_bin}"
        );

        decoded_map.insert(rel_bin.clone(), decoded);
    }

    // Two-shipper 60 + 40 Dth binding rows sum to 100 Dth measured vintage (`ms_`).
    let AnyAllocationRecord::MeasurementVintage(ms) = &decoded_map["v1/ms_pt100_100dth.bin"] else {
        panic!("expected ms_");
    };
    let AnyAllocationRecord::Allocation(alc_a) = &decoded_map["v1/alc_shipper_a_60dth.bin"] else {
        panic!("expected alc_a");
    };
    let AnyAllocationRecord::Allocation(alc_b) = &decoded_map["v1/alc_shipper_b_40dth.bin"] else {
        panic!("expected alc_b");
    };
    assert_eq!(ms.measured_qty.mantissa, 100);
    assert_eq!(alc_a.ms, ms.id);
    assert_eq!(alc_b.ms, ms.id);
    assert_eq!(alc_a.state, AllocationState::Binding);
    assert_eq!(alc_b.state, AllocationState::Binding);
    assert_eq!(alc_a.qty.mantissa + alc_b.qty.mantissa, ms.measured_qty.mantissa);

    // AC #3: curt_ id, event_digest, originating_receipt, and source_access_scope are identical
    // across the event, both schedules, the covered allocation, and the billing credit.
    let AnyAllocationRecord::CurtailmentEvent(curt) = &decoded_map["v1/curt_event_001.bin"] else {
        panic!("expected curt_event_001");
    };
    let expected_cite: CurtailmentCitation = curt.citation().unwrap();

    let AnyAllocationRecord::ScheduledQuantity(sch1) = &decoded_map["v2/sch_bumped_epsq_curt_1.bin"]
    else {
        panic!("expected sch_bumped_epsq_curt_1");
    };
    let AnyAllocationRecord::ScheduledQuantity(sch2) = &decoded_map["v2/sch_curt_2.bin"] else {
        panic!("expected sch_curt_2");
    };
    let AnyAllocationRecord::Allocation(alc_c) = &decoded_map["v1/alc_curt_covered.bin"] else {
        panic!("expected alc_curt_covered");
    };
    let AnyAllocationRecord::ServiceCreditCitation(bil) = &decoded_map["v1/bil_curt_credit_1.bin"]
    else {
        panic!("expected bil_curt_credit_1");
    };
    assert_eq!(sch1.record.curtailment_ref.as_ref(), Some(&expected_cite));
    assert_eq!(sch2.record.curtailment_ref.as_ref(), Some(&expected_cite));
    assert_eq!(alc_c.curtailment_ref.as_ref(), Some(&expected_cite));
    assert_eq!(&bil.curtailment_ref, &expected_cite);
    assert_eq!(bil.allocation_id, alc_c.id);

    // Superseding curtailment vintage cites the original event id.
    let AnyAllocationRecord::CurtailmentEvent(curt_sup) =
        &decoded_map["v1/curt_event_001_superseding.bin"]
    else {
        panic!("expected curt_event_001_superseding");
    };
    assert_eq!(curt_sup.event_vintage, 2);
    assert_eq!(curt_sup.supersedes.as_ref(), Some(&curt.id));
}

// ============================================================================
// Negative tests (unknown schema, unsupported version, truncation, CRC32C, 184)
// ============================================================================

#[test]
fn negative_schema_version_truncation_crc_and_undeclared_unit() {
    let dir = allocation_fixtures_dir();
    let valid_sch = fs::read(dir.join("v2/sch_bumped_epsq_curt_1.bin")).unwrap();
    let valid_alc = fs::read(dir.join("v1/alc_shipper_a_60dth.bin")).unwrap();

    // 1. Unknown schema kind refuses at decode.
    let unknown_kind = frame::encode(0xBEEF, 1, b"payload", 1024).unwrap();
    assert_eq!(
        decode_any(&unknown_kind),
        Err(AllocationError::Codec(CodecError::WrongKind {
            expected: KIND_SCHEDULED_QUANTITY,
            observed: 0xBEEF,
        }))
    );

    // 2. Unsupported versions (older than N-1, i.e., 0; or newer than N) refuse at decode.
    let raw_frame = |kind: u16, ver: u16, body: &[u8]| -> Vec<u8> {
        let mut buf = Vec::with_capacity(frame::HEADER_LEN + body.len() + frame::CHECKSUM_LEN);
        buf.extend_from_slice(&frame::MAGIC);
        buf.extend_from_slice(&kind.to_le_bytes());
        buf.extend_from_slice(&ver.to_le_bytes());
        buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
        buf.extend_from_slice(body);
        let crc = frame::crc32c(&buf);
        buf.extend_from_slice(&crc.to_le_bytes());
        buf
    };
    let sch_v0 = raw_frame(KIND_SCHEDULED_QUANTITY, 0, b"x");
    assert!(matches!(
        decode_any(&sch_v0),
        Err(AllocationError::Codec(
            CodecError::UnsupportedVersion { observed: 0, .. }
                | CodecError::ArchivedDecoderRequired { observed: 0, .. }
        ))
    ));
    let sch_v3 = frame::encode(KIND_SCHEDULED_QUANTITY, SCH_CURRENT_VERSION + 1, b"x", 1024).unwrap();
    assert_eq!(
        decode_any(&sch_v3),
        Err(AllocationError::Codec(CodecError::UnsupportedVersion {
            observed: 3,
            current: SCH_CURRENT_VERSION,
        }))
    );
    for (kind, cur_ver) in [
        (KIND_MEASUREMENT_VINTAGE, MS_CURRENT_VERSION),
        (KIND_ALLOCATION, ALC_CURRENT_VERSION),
        (KIND_CURTAILMENT_EVENT, CURT_CURRENT_VERSION),
        (KIND_SERVICE_CREDIT_CITATION, 1),
    ] {
        let too_old = raw_frame(kind, 0, b"x");
        assert!(decode_any(&too_old).is_err(), "v0 for kind {kind:#x} must refuse");
        let too_new = frame::encode(kind, cur_ver + 1, b"x", 1024).unwrap();
        assert_eq!(
            decode_any(&too_new),
            Err(AllocationError::Codec(CodecError::UnsupportedVersion {
                observed: cur_ver + 1,
                current: cur_ver,
            }))
        );
    }

    // 3. Truncated record fails frame validation.
    let truncated = &valid_sch[..valid_sch.len() - 5];
    assert!(matches!(
        decode_any(truncated),
        Err(AllocationError::Codec(CodecError::Truncated { .. }))
    ));

    // 4. Flipping one payload byte at unchanged length forces CRC32C mismatch independently.
    let mut flipped = valid_alc.clone();
    let mid = frame::HEADER_LEN + 3;
    flipped[mid] ^= 0x01;
    assert_eq!(flipped.len(), valid_alc.len());
    assert!(matches!(
        decode_any(&flipped),
        Err(AllocationError::Codec(CodecError::Checksum { .. }))
    ));

    // 5. Undeclared unit refuses FPLINE-REF-184 UndeclaredUnit.
    let bad_alc = Allocation::try_new(
        "alc_bad_unit",
        "PT-100",
        GasDayKey::new(2025, 2, 1).unwrap(),
        AllocationParty::ObaOperatorAccount {
            operator_account_id: "OBA-01".to_string(),
        },
        dth(10, "widgets"),
        AllocationMethod::Oba,
        Some("ms_pt100_20250201_v1"),
        AllocationState::Binding,
        None,
        None,
    );
    match bad_alc {
        Err(ref e @ AllocationError::UndeclaredUnit { ref unit }) => {
            assert_eq!(unit, "widgets");
            assert_eq!(e.refusal_code(), Some(184));
        }
        other => panic!("expected UndeclaredUnit (184), got {other:?}"),
    }
}

// ============================================================================
// Fuzz driver smoke (GATE-SEC-01 fpln_codec target)
// ============================================================================

#[test]
fn fuzz_driver_smoke_1000_inputs() {
    let dir = allocation_fixtures_dir();
    let mut seeds: Vec<Vec<u8>> = Vec::new();
    for sub in ["v1", "v2"] {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir.join(sub))
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("bin"))
            .collect();
        entries.sort();
        for p in entries {
            let bytes = fs::read(p).unwrap();
            fpln_codec_driver::fuzz_one_input(&bytes);
            seeds.push(bytes);
        }
    }
    assert_eq!(seeds.len(), 13);

    // 1,000 deterministic bit-flip / truncation / prefix mutations over the 13 golden seeds.
    let mut state: u64 = 0xBD00_0816_F022_0001;
    let mut next_u64 = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        state
    };
    for i in 0..1000usize {
        let mut buf = seeds[i % seeds.len()].clone();
        match i % 4 {
            0 => {
                let idx = (next_u64() as usize) % buf.len();
                buf[idx] ^= (next_u64() as u8) | 1;
            }
            1 => {
                let new_len = (next_u64() as usize) % buf.len();
                buf.truncate(new_len);
            }
            2 => {
                buf.push(next_u64() as u8);
            }
            _ => {
                let n = ((next_u64() as usize) % 64) + 1;
                buf = (0..n).map(|_| next_u64() as u8).collect();
            }
        }
        fpln_codec_driver::fuzz_one_input(&buf);
    }
}
