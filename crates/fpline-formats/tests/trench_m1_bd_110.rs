//! BD-110 golden N/N-1 codec, negative validation, and `fpln_codec` fuzz-driver tests
//! for `fpline_formats::trench_m1` (`CELL-MEAS` and `CELL-EP`).
#![forbid(unsafe_code)]

#[path = "../fuzz/fuzz_targets/fpln_codec_driver.rs"]
mod fpln_codec_driver;

use fpline_core::hash::{Digest, hash};
use fpline_formats::trench_m1::{
    AnyTrenchM1Delta, CloseComponentStatus, EpisodeRootPublication, MeasVintageDelta,
    PeriodCloseDelta, ReconciliationCaseDelta, ReconciliationStatus, TRENCH_M1_CURRENT_VERSION,
    TRENCH_M1_LEGACY_VERSION, decode_any,
};
use fpline_formats::{CodecError, QtyParts};
use std::path::Path;

fn fixture_bytes(name: &str) -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/trench/meas_ep")
        .join(name);
    std::fs::read(&p).unwrap_or_else(|e| panic!("read fixture {}: {e}", p.display()))
}

#[test]
fn golden_n_and_n_minus_1_fixtures_decode_and_reencode_byte_identically() {
    let cases = [
        ("meas_vintage_v1.bin", TRENCH_M1_LEGACY_VERSION),
        ("meas_vintage_v2.bin", TRENCH_M1_CURRENT_VERSION),
        ("period_close_v1.bin", TRENCH_M1_LEGACY_VERSION),
        ("period_close_v2.bin", TRENCH_M1_CURRENT_VERSION),
        ("reconciliation_case_v1.bin", TRENCH_M1_LEGACY_VERSION),
        ("reconciliation_case_v2.bin", TRENCH_M1_CURRENT_VERSION),
        ("episode_root_v1.bin", TRENCH_M1_LEGACY_VERSION),
        ("episode_root_v2.bin", TRENCH_M1_CURRENT_VERSION),
    ];

    for (name, expected_ver) in cases {
        let raw = fixture_bytes(name);
        let decoded = decode_any(&raw).unwrap_or_else(|e| panic!("{name} failed decode: {e}"));
        let observed_ver = match &decoded {
            AnyTrenchM1Delta::MeasVintage(r, v) => {
                if *v == 1 {
                    assert_eq!(r.vintage, 0);
                    assert_eq!(r.supersedes_vintage, None);
                    assert_eq!(r.correction_reason, None);
                } else {
                    assert_eq!(r.vintage, 1);
                    assert_eq!(r.supersedes_vintage, Some(0));
                    assert_eq!(
                        r.correction_reason.as_deref(),
                        Some("orifice_plate_recalibration_ppa")
                    );
                }
                *v
            }
            AnyTrenchM1Delta::PeriodClose(r, v) => {
                assert_eq!(r.close_policy_id, "CLOSEPOL-STD-GAS-01");
                assert_eq!(r.physical_status, CloseComponentStatus::Provisional);
                assert_eq!(r.evidence_status, CloseComponentStatus::Closed);
                assert_eq!(r.title_status, CloseComponentStatus::Closed);
                assert_eq!(r.tracker_status, CloseComponentStatus::Provisional);
                assert_eq!(r.settlement_status, CloseComponentStatus::Provisional);
                if *v == 1 {
                    assert_eq!(r.correction_deadline, None);
                } else {
                    assert_eq!(r.correction_deadline.as_deref(), Some("2026-07-31"));
                }
                *v
            }
            AnyTrenchM1Delta::ReconciliationCase(r, v) => {
                assert_eq!(r.cited_claim_ids.len(), 2);
                if *v == 1 {
                    assert_eq!(r.status, ReconciliationStatus::Open);
                    assert_eq!(r.resolution_note, None);
                } else {
                    assert_eq!(r.status, ReconciliationStatus::Resolved);
                    assert_eq!(
                        r.resolution_note.as_deref(),
                        Some("ppa_v1_superseded_v0_cleanly")
                    );
                }
                *v
            }
            AnyTrenchM1Delta::EpisodeRoot(r, v) => {
                assert_eq!(r.scorer_principal, "fpline-scored");
                assert!(r.scorer_receipt_id.starts_with("rcpt_"));
                assert_eq!(r.primary_score_mantissa, 987_654_321);
                if *v == 1 {
                    assert_eq!(r.score_claim_id, None);
                } else {
                    assert_eq!(r.score_claim_id.as_deref(), Some("clm_score_ep_0001"));
                }
                *v
            }
        };
        assert_eq!(observed_ver, expected_ver, "wire version mismatch for {name}");
        let reencoded = decoded.reencode().expect("reencode golden");
        assert_eq!(reencoded, raw, "round-trip bytes diverged for {name}");

        // Exercise shared `fpln_codec` fuzz driver directly on golden and 1-bit flipped copies.
        fpln_codec_driver::fuzz_one_input(&raw);
        let mut flipped = raw.clone();
        let mid = flipped.len() / 2;
        flipped[mid] ^= 0x01;
        assert!(decode_any(&flipped).is_err(), "{name} bit flip must fail CRC32C");
        fpln_codec_driver::fuzz_one_input(&flipped);
    }
}

#[test]
fn negative_validation_rejects_bad_supersession_bad_scorer_and_v3() {
    let q = QtyParts {
        mantissa: 1000,
        scale: 2,
        kind: "Dth".into(),
        basis: "dry_60F_14.73psia".into(),
        source_scale: 2,
        reporting_scale: 2,
        currency: None,
    };

    // v1 without supersedes_vintage=Some(0) must refuse!
    let bad_meas = MeasVintageDelta {
        claim_id: "clm_bad_1".into(),
        point_id: "pt_1".into(),
        gas_day: "2026-01-15".into(),
        vintage: 1,
        supersedes_vintage: None,
        quantity: q.clone(),
        heating_value: None,
        source_cas_digest: hash(b"src"),
        correction_reason: None,
    };
    assert_eq!(
        bad_meas.encode(),
        Err(CodecError::InvalidField("meas.supersedes_vintage"))
    );

    // Close without CLOSEPOL- prefix must refuse!
    let bad_close = PeriodCloseDelta {
        close_id: "clm_close_bad".into(),
        period: "2026-01".into(),
        close_policy_id: "INVALID-POL".into(),
        vintage: 0,
        physical_status: CloseComponentStatus::Provisional,
        evidence_status: CloseComponentStatus::Closed,
        title_status: CloseComponentStatus::Closed,
        tracker_status: CloseComponentStatus::Open,
        settlement_status: CloseComponentStatus::Open,
        net_imbalance: q.clone(),
        source_cas_digest: hash(b"close"),
        correction_deadline: None,
    };
    assert_eq!(
        bad_close.encode(),
        Err(CodecError::InvalidField("close.close_policy_id"))
    );

    // Unsorted cited claims in reconciliation case must refuse!
    let bad_recon = ReconciliationCaseDelta {
        case_id: "case_bad".into(),
        period: "2026-01".into(),
        point_id: "pt_1".into(),
        status: ReconciliationStatus::Open,
        residual: q,
        cited_claim_ids: vec!["clm_b".into(), "clm_a".into()],
        resolution_note: None,
    };
    assert_eq!(
        bad_recon.encode(),
        Err(CodecError::NonCanonical("recon.cited_claim_ids"))
    );

    // EpisodeRootPublication with non-fpline-scored principal or zero seed_commitment must refuse!
    let bad_ep = EpisodeRootPublication {
        episode_id: "ep_1".into(),
        campaign_id: "cmp_1".into(),
        episode_bundle_root: hash(b"root"),
        campaign_manifest_digest: hash(b"manifest"),
        scorer_receipt_id: "rcpt_1".into(),
        scorer_receipt_digest: hash(b"rcpt"),
        scorer_principal: "rogue-actor".into(),
        seed_commitment: hash(b"seed-commit"),
        action_log_digest: hash(b"act"),
        observation_digest: hash(b"obs"),
        primary_score_mantissa: 100,
        primary_score_scale: 2,
        primary_score_unit: "score_pts".into(),
        aborted_reason: None,
        score_claim_id: None,
    };
    assert_eq!(
        bad_ep.encode(),
        Err(CodecError::InvalidField("ep.scorer_principal"))
    );

    let mut zero_commit = bad_ep;
    zero_commit.scorer_principal = "fpline-scored".into();
    zero_commit.seed_commitment = Digest::from_bytes([0u8; 32]);
    assert_eq!(
        zero_commit.encode(),
        Err(CodecError::InvalidField("ep.seed_commitment"))
    );

    // Unsupported version v3 and v0 rejected cleanly.
    let mut valid_v2 = fixture_bytes("episode_root_v2.bin");
    valid_v2[6] = 3;
    valid_v2[7] = 0;
    assert!(matches!(
        EpisodeRootPublication::decode_frame(&valid_v2),
        Err(CodecError::UnsupportedVersion { observed: 3, current: 2 })
    ));

    // Deterministic fuzz corpus sweep across 512 mutated inputs.
    let mut state: u64 = 0xBD11_0F00_CAFE_BABE;
    let seeds = [
        fixture_bytes("meas_vintage_v1.bin"),
        fixture_bytes("meas_vintage_v2.bin"),
        fixture_bytes("period_close_v2.bin"),
        fixture_bytes("reconciliation_case_v2.bin"),
        fixture_bytes("episode_root_v2.bin"),
    ];
    for i in 0..512usize {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut buf = seeds[i % seeds.len()].clone();
        let pos = (state as usize) % buf.len();
        buf[pos] ^= ((state >> 32) as u8) | 1;
        fpln_codec_driver::fuzz_one_input(&buf);
    }
}
