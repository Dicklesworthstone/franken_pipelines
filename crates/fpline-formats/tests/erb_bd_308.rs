//! `BD-308` Evidence Recovery Bundle (`FMT-ERB-1`, `erb_`) wire codec & replay-class tests (`§39.13`).
//!
//! Proves:
//! - N (`v2`) and N-1 (`v1`) `FPLN` framed encode/decode and archived-decoder boundary;
//! - CRC32C tamper, bad magic, wrong kind, truncation, trailing bytes, duplicate keys;
//! - Order-independent canonical digests (`erb_order_independent`);
//! - Monotone set-union confidentiality lane join & downgrade refusal (`erb_lane_join`);
//! - Mandatory explicit absence list (`erb_absence_listed`);
//! - Honest per-class status (`met`, `partial` with named missing items, `not_met`) for
//!   separate failure domain, corrupted chunk, removed reachable object, ignored copied projections
//!   vs genesis rebuild (`restore_never_copies_projection`), missing segment format decoder
//!   (`restore_missing_decoder_partial`), missing blinding vault (`restore_missing_key_partial`),
//!   missing registry epoch, and M0-declared M1-qualified `reproduce`/`reexecute`.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::hash::hash;
use fpline_formats::CodecError;
use fpline_formats::erb::{
    BundleAbsenceEntry, BundleCasEntry, BundleExternalReceipt, BundleSegmentEntry,
    DestinationInventory, ERB_CURRENT_VERSION, EvidenceRecoveryBundle, FMT_ERB_KIND, ReplayClass,
    PROJECTION_DIGEST_RECEIPT, ReplayClassStatus, STACK_LOCK_RECEIPT, evaluate_replay_classes,
};
use fpline_formats::frame::{self, VersionPolicy};

fn dig(label: &[u8]) -> [u8; 32] {
    *hash(label).as_bytes()
}

fn lanes(tags: &[&str]) -> BTreeSet<String> {
    tags.iter().map(|s| (*s).to_owned()).collect()
}

fn sample_bundle() -> EvidenceRecoveryBundle {
    let mut registry_epochs = BTreeMap::new();
    registry_epochs.insert("gates.toml".into(), 14);
    registry_epochs.insert("refusals.toml".into(), 9);
    registry_epochs.insert("verbs.toml".into(), 12);

    EvidenceRecoveryBundle {
        anchor_id: "anc_2026_12_05_000042".into(),
        anchor_digest: dig(b"anchor:42"),
        world_id: "world:m0:live".into(),
        requested_class: ReplayClass::Decode,
        stack_lock_digest: dig(b"Cargo.lock:m0"),
        registry_epochs,
        segments: vec![
            BundleSegmentEntry {
                context: "CELL-SRC".into(),
                seq: 1,
                format_version: 2,
                digest: dig(b"seg:CELL-SRC:1"),
                byte_len: 4096,
                lanes: BTreeSet::new(),
            },
            BundleSegmentEntry {
                context: "CELL-FCST".into(),
                seq: 1,
                format_version: 1,
                digest: dig(b"seg:CELL-FCST:1"),
                byte_len: 1024,
                lanes: lanes(&["internal"]),
            },
        ],
        cas_objects: vec![
            BundleCasEntry {
                root_digest: dig(b"cas:filing_pdf_01"),
                byte_len: 8192,
                lanes: BTreeSet::new(),
            },
            BundleCasEntry {
                root_digest: dig(b"cas:private_model_02"),
                byte_len: 2048,
                lanes: lanes(&["restricted:shipper-alpha"]),
            },
        ],
        external_receipts: vec![BundleExternalReceipt {
            receipt_id: "tsa_rfc3161_0001".into(),
            digest: dig(b"receipt:tsa:1"),
        }],
        absence_list: Vec::new(),
        lane_tags: BTreeSet::new(),
        blinding_vault_included: true,
        failure_domain_id: "backup-host-b".into(),
    }
    .with_computed_lane_join()
}

fn matching_destination(bundle: &EvidenceRecoveryBundle) -> DestinationInventory {
    let mut dest = DestinationInventory {
        destination_domain_id: "backup-host-b".into(),
        source_domain_id: "primary-host-a".into(),
        blinding_vault_present: true,
        projections_rebuilt_from_genesis: true,
        copied_projections_ignored: 0,
        ..DestinationInventory::default()
    };
    for s in &bundle.segments {
        dest.segment_digests
            .insert((s.context.clone(), s.seq), s.digest);
        dest.live_segment_versions.insert(s.format_version);
    }
    for c in &bundle.cas_objects {
        dest.cas_digests.insert(c.root_digest, c.root_digest);
    }
    for r in &bundle.external_receipts {
        dest.receipt_digests.insert(r.receipt_id.clone(), r.digest);
    }
    dest.available_registry_epochs = bundle.registry_epochs.clone();
    dest
}

#[test]
fn erb_v2_and_v1_roundtrip_and_version_policy() {
    let b = sample_bundle();
    let erb_id = b.erb_id().expect("erb_id");
    assert!(erb_id.starts_with("erb_"));
    assert_eq!(erb_id.len(), 4 + 16);

    // Current version N (= 2) round-trips bit-for-bit.
    let frame_v2 = b.encode_frame(ERB_CURRENT_VERSION).expect("encode v2");
    let (dec_v2, ver_v2) = EvidenceRecoveryBundle::decode_frame(&frame_v2).expect("decode v2");
    assert_eq!(ver_v2, 2);
    assert_eq!(dec_v2, b.clone().canonicalized().unwrap());
    assert_eq!(dec_v2.erb_id().unwrap(), erb_id);

    // N-1 version (= 1) also decodes live (legacy v1 omits failure_domain_id),
    // and preserves the EXACT SAME anchor-cut bundle_digest and erb_id as v2!
    let frame_v1 = b.encode_frame(1).expect("encode v1");
    let (dec_v1, ver_v1) = EvidenceRecoveryBundle::decode_frame(&frame_v1).expect("decode v1");
    assert_eq!(ver_v1, 1);
    assert_eq!(dec_v1.anchor_id, b.anchor_id);
    assert_eq!(dec_v1.segments.len(), b.segments.len());
    assert_eq!(dec_v1.lane_tags, b.lane_tags);
    assert_eq!(dec_v1.failure_domain_id, "legacy-v1-domain");
    assert_eq!(dec_v1.bundle_digest().unwrap(), b.bundle_digest().unwrap());
    assert_eq!(dec_v1.erb_id().unwrap(), erb_id);

    // Version 0 and version 3 are unsupported by the live N/N-1 policy.
    assert!(matches!(
        b.encode_frame(0),
        Err(CodecError::UnsupportedVersion { observed: 0, current: 2 })
    ));
    assert!(matches!(
        b.encode_frame(3),
        Err(CodecError::UnsupportedVersion { observed: 3, current: 2 })
    ));

    // Under a hypothetical future v3 policy (oldest live = 2), a v1 frame requires an archived decoder.
    let future_policy = VersionPolicy::new(1, 3).unwrap();
    assert!(matches!(
        EvidenceRecoveryBundle::decode_frame_with_policy(&frame_v1, future_policy),
        Err(CodecError::ArchivedDecoderRequired {
            observed: 1,
            oldest_live: 2
        })
    ));
}

#[test]
fn erb_wire_tamper_and_malformed_rejected() {
    let b = sample_bundle();
    let frame_v2 = b.encode_frame(2).unwrap();

    // Flipping a payload byte triggers CRC32C Checksum error.
    let mut tampered = frame_v2.clone();
    let mid = tampered.len() / 2;
    tampered[mid] ^= 0x01;
    assert!(matches!(
        EvidenceRecoveryBundle::decode_frame(&tampered),
        Err(CodecError::Checksum { .. })
    ));

    // Corrupting magic bytes fails with BadMagic.
    let mut bad_magic = frame_v2.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        EvidenceRecoveryBundle::decode_frame(&bad_magic),
        Err(CodecError::BadMagic)
    );

    // Wrong frame kind fails with WrongKind.
    let wrong_kind = frame::encode(0x9999, 2, b"ignored", 1024).unwrap();
    assert_eq!(
        EvidenceRecoveryBundle::decode_frame(&wrong_kind),
        Err(CodecError::WrongKind {
            expected: FMT_ERB_KIND,
            observed: 0x9999
        })
    );

    // Trailing byte fails with TrailingBytes.
    let mut trailing = frame_v2.clone();
    trailing.push(0xAA);
    assert_eq!(
        EvidenceRecoveryBundle::decode_frame(&trailing),
        Err(CodecError::TrailingBytes)
    );

    // Truncated frame fails with Truncated.
    assert!(matches!(
        EvidenceRecoveryBundle::decode_frame(&frame_v2[..frame_v2.len() - 5]),
        Err(CodecError::Truncated { .. })
    ));
}

#[test]
fn erb_order_independent() {
    let b1 = sample_bundle();
    let mut b2 = sample_bundle();
    b2.segments.reverse();
    b2.cas_objects.reverse();

    assert_eq!(b1.bundle_digest().unwrap(), b2.bundle_digest().unwrap());
    assert_eq!(b1.erb_id().unwrap(), b2.erb_id().unwrap());
    assert_eq!(b1.encode_frame(2).unwrap(), b2.encode_frame(2).unwrap());

    // Duplicate segment key is rejected, never silently dropped.
    let mut dup = sample_bundle();
    dup.segments.push(dup.segments[0].clone());
    assert_eq!(dup.canonicalized(), Err(CodecError::DuplicateKey));
}

#[test]
fn erb_lane_join() {
    let b = sample_bundle();
    // Monotone set-union join of contents' lanes (`INV-OT-04`).
    assert_eq!(
        b.lane_tags,
        lanes(&["internal", "restricted:shipper-alpha"])
    );

    // Attempting to downgrade/strip a content restriction tag MUST refuse.
    let mut downgraded = b.clone();
    downgraded.lane_tags.remove("restricted:shipper-alpha");
    assert_eq!(
        downgraded.canonicalized(),
        Err(CodecError::InvalidField("lane_join"))
    );
}

#[test]
fn service_timezone_receipt_is_unambiguous_and_legacy_loss_is_visible() {
    let mut bundle = sample_bundle();
    let tzif = BundleExternalReceipt {
        receipt_id: "tzif:America/Chicago:2026c".into(), digest: dig(b"zone-file"),
    };
    bundle.external_receipts.push(tzif.clone());
    assert!(bundle.encode_frame(2).is_err(), "unbound timezone");
    bundle.external_receipts.pop();
    bundle.external_receipts.push(BundleExternalReceipt {
        receipt_id: "ops:sealed_anchor".into(), digest: dig(b"sealed-anchor"),
    });
    for version in [1, 2] {
        let bytes = bundle.encode_frame(version).unwrap();
        let (legacy, _) = EvidenceRecoveryBundle::decode_frame(&bytes).unwrap();
        let report = evaluate_replay_classes(&legacy, &matching_destination(&legacy)).unwrap();
        for class in [ReplayClass::Integrity, ReplayClass::Decode] {
            assert_eq!(report.class_statuses[&class], ReplayClassStatus::Partial {
                missing: vec!["missing_receipt:ops:tz_snapshot".into()],
            });
        }
        assert_eq!(legacy.encode_frame(version).unwrap(), bytes);
        let mut current = legacy;
        current.external_receipts.push(tzif.clone());
        let encoded = current.encode_frame(version).unwrap();
        let (decoded, _) = EvidenceRecoveryBundle::decode_frame(&encoded).unwrap();
        assert_ne!(bundle.bundle_digest().unwrap(), decoded.bundle_digest().unwrap());
        assert_eq!(evaluate_replay_classes(&decoded, &matching_destination(&decoded)).unwrap()
            .class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
        current.external_receipts.push(BundleExternalReceipt {
            receipt_id: "tzif:America/Chicago:2026b".into(), digest: tzif.digest,
        });
        assert!(current.encode_frame(version).is_err(), "ambiguous release");
        current.external_receipts.pop();
        current.absence_list.push(BundleAbsenceEntry {
            object_ref: "ops:tz_snapshot".into(), reason: "not retained".into(),
        });
        assert!(current.encode_frame(version).is_err(), "contradictory absence");
    }
}

#[test]
fn erb_absence_listed() {
    let mut b = sample_bundle();
    b.absence_list.push(BundleAbsenceEntry {
        object_ref: "licensed:frankensim_kernel_v1".into(),
        reason: "OPEN-FSIM-LICENSE restricts copying covered artifact".into(),
    });
    let frame = b.encode_frame(2).unwrap();
    let (dec, _) = EvidenceRecoveryBundle::decode_frame(&frame).unwrap();
    assert_eq!(dec.absence_list.len(), 1);
    assert_eq!(dec.absence_list[0].object_ref, "licensed:frankensim_kernel_v1");

    // An absence entry prevents Integrity & Decode from claiming `Met`; must report `Partial` naming it.
    let dest = matching_destination(&dec);
    let report = evaluate_replay_classes(&dec, &dest).unwrap();
    match &report.class_statuses[&ReplayClass::Integrity] {
        ReplayClassStatus::Partial { missing } => {
            assert!(
                missing
                    .iter()
                    .any(|m| m.contains("licensed:frankensim_kernel_v1")),
                "absence item must be named in Partial missing list: {missing:?}"
            );
        }
        other => panic!("expected Integrity Partial, got {other:?}"),
    }
}

#[test]
fn archived_stack_lock_must_match_the_cut_on_both_readers() {
    let legacy = sample_bundle().canonicalized().unwrap();
    let mut sealed = legacy.clone();
    sealed.external_receipts.push(BundleExternalReceipt {
        receipt_id: STACK_LOCK_RECEIPT.into(), digest: legacy.stack_lock_digest,
    });
    let sealed = sealed.canonicalized().unwrap();
    assert_ne!(legacy.erb_id().unwrap(), sealed.erb_id().unwrap());
    for version in [1, ERB_CURRENT_VERSION] {
        for bundle in [&legacy, &sealed] {
            let wire = bundle.encode_frame(version).unwrap();
            let (decoded, reader) = EvidenceRecoveryBundle::decode_frame(&wire).unwrap();
            assert_eq!(reader, version);
            assert_eq!(decoded.bundle_digest().unwrap(), bundle.bundle_digest().unwrap());
            assert_eq!(decoded.external_receipts, bundle.external_receipts);
        }
        // Keep the wire checksum valid and change only the receipt digest.
        let wire = sealed.encode_frame(version).unwrap();
        let mut body = wire[frame::HEADER_LEN..wire.len() - frame::CHECKSUM_LEN].to_vec();
        let receipt = body.windows(32).rposition(|d| d == sealed.stack_lock_digest).unwrap();
        body[receipt] ^= 1;
        let changed = frame::encode(FMT_ERB_KIND, version, &body, body.len()).unwrap();
        assert!(matches!(EvidenceRecoveryBundle::decode_frame(&changed),
            Err(CodecError::InvalidField("stack_lock_receipt"))));
    }
}

#[test]
fn projection_receipt_requires_an_independent_rebuild_at_the_sealed_cut() {
    let mut bundle = sample_bundle();
    let legacy = bundle.bundle_digest().unwrap();
    let expected = dig(b"projection at sealed cut");
    bundle.external_receipts.push(BundleExternalReceipt {
        receipt_id: PROJECTION_DIGEST_RECEIPT.into(),
        digest: expected,
    });
    let pinned = bundle.bundle_digest().unwrap();
    assert_ne!(pinned, legacy);
    for version in [1, ERB_CURRENT_VERSION] {
        let (decoded, _) = EvidenceRecoveryBundle::decode_frame(&bundle.encode_frame(version).unwrap()).unwrap();
        assert_eq!(decoded.expected_projection_digest(), Some(expected));
        assert_eq!(decoded.bundle_digest().unwrap(), pinned);
    }

    // Even an inventory containing every receipt cannot stand in for replay.
    let mut dest = matching_destination(&bundle);
    for observed in [None, Some(dig(b"different projection"))] {
        dest.rebuilt_projection_digest = observed;
        let report = evaluate_replay_classes(&bundle, &dest).unwrap();
        assert_eq!(report.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
        assert!(matches!(&report.class_statuses[&ReplayClass::Decode],
            ReplayClassStatus::NotMet { reason } if reason.contains("projection digest")));
    }
    let mismatch = evaluate_replay_classes(&bundle, &dest).unwrap();
    dest.receipt_digests.remove(PROJECTION_DIGEST_RECEIPT);
    dest.rebuilt_projection_digest = Some(expected);
    let matched = evaluate_replay_classes(&bundle, &dest).unwrap();
    assert_eq!(matched.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_ne!(mismatch.report_digest, matched.report_digest);
    dest.projections_rebuilt_from_genesis = false;
    assert_eq!(evaluate_replay_classes(&bundle, &dest).unwrap()
        .class_statuses[&ReplayClass::Decode].tag(), "not_met");
}

#[test]
fn restore_full_separate_domain_met_and_m1_classes_not_met() {
    let b = sample_bundle();
    let dest = matching_destination(&b);
    let report = evaluate_replay_classes(&b, &dest).unwrap();

    assert!(report.separate_failure_domain);
    assert!(report.projections_rebuilt_from_genesis);
    assert_eq!(report.effective_lane_tags, b.lane_tags);
    assert_eq!(
        report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Met
    );
    assert_eq!(
        report.class_statuses[&ReplayClass::Decode],
        ReplayClassStatus::Met
    );
    // M0 honestly reports M1-qualified classes as NotMet (never "restored" / "replayable").
    assert_eq!(
        report.class_statuses[&ReplayClass::Reproduce].tag(),
        "not_met"
    );
    assert_eq!(
        report.class_statuses[&ReplayClass::Reexecute].tag(),
        "not_met"
    );
    // Report digest is deterministic.
    let report2 = evaluate_replay_classes(&b, &dest).unwrap();
    assert_eq!(report.report_digest, report2.report_digest);
}

#[test]
fn restore_same_domain_and_corrupted_chunk_not_met() {
    let b = sample_bundle();

    // Same failure domain -> NotMet.
    let mut same = matching_destination(&b);
    same.destination_domain_id = same.source_domain_id.clone();
    let rep_same = evaluate_replay_classes(&b, &same).unwrap();
    assert!(!rep_same.separate_failure_domain);
    assert_eq!(
        rep_same.class_statuses[&ReplayClass::Integrity].tag(),
        "not_met"
    );
    assert_eq!(rep_same.class_statuses[&ReplayClass::Decode].tag(), "not_met");

    // Corrupting any single segment chunk fails verify at that chunk.
    let mut bad_seg = matching_destination(&b);
    bad_seg
        .segment_digests
        .insert(("CELL-SRC".into(), 1), dig(b"corrupted-seg"));
    let rep_seg = evaluate_replay_classes(&b, &bad_seg).unwrap();
    match &rep_seg.class_statuses[&ReplayClass::Integrity] {
        ReplayClassStatus::NotMet { reason } => assert!(reason.contains("CELL-SRC#1")),
        other => panic!("expected NotMet naming CELL-SRC#1, got {other:?}"),
    }

    // Corrupting any single CAS object fails verify.
    let mut bad_cas = matching_destination(&b);
    bad_cas
        .cas_digests
        .insert(b.cas_objects[0].root_digest, dig(b"corrupted-cas"));
    let rep_cas = evaluate_replay_classes(&b, &bad_cas).unwrap();
    assert_eq!(
        rep_cas.class_statuses[&ReplayClass::Integrity].tag(),
        "not_met"
    );
}

#[test]
fn restore_removing_one_object_moves_integrity_to_partial() {
    let b = sample_bundle();
    let mut dest = matching_destination(&b);
    dest.segment_digests.remove(&("CELL-FCST".into(), 1));

    let rep = evaluate_replay_classes(&b, &dest).unwrap();
    match &rep.class_statuses[&ReplayClass::Integrity] {
        ReplayClassStatus::Partial { missing } => {
            assert!(
                missing.iter().any(|m| m.contains("CELL-FCST#1")),
                "expected missing CELL-FCST#1, got {missing:?}"
            );
        }
        other => panic!("expected Integrity Partial, got {other:?}"),
    }

    // Empty destination (0 objects recovered) must be NotMet, not Partial.
    let mut empty = matching_destination(&b);
    empty.segment_digests.clear();
    empty.cas_digests.clear();
    empty.receipt_digests.clear();
    let rep_empty = evaluate_replay_classes(&b, &empty).unwrap();
    assert_eq!(
        rep_empty.class_statuses[&ReplayClass::Integrity].tag(),
        "not_met"
    );
}

#[test]
fn restore_never_copies_projection() {
    let b = sample_bundle();

    // Ignoring copied projection files and rebuilding from genesis succeeds.
    let mut rebuilt = matching_destination(&b);
    rebuilt.copied_projections_ignored = 2;
    rebuilt.projections_rebuilt_from_genesis = true;
    let rep_ok = evaluate_replay_classes(&b, &rebuilt).unwrap();
    assert_eq!(rep_ok.copied_projections_ignored, 2);
    assert_eq!(
        rep_ok.class_statuses[&ReplayClass::Decode],
        ReplayClassStatus::Met
    );

    // Attempting to skip genesis rebuild (trusting copied projections) fails Decode with NotMet.
    let mut copied = matching_destination(&b);
    copied.projections_rebuilt_from_genesis = false;
    let rep_bad = evaluate_replay_classes(&b, &copied).unwrap();
    assert_eq!(
        rep_bad.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Met
    );
    match &rep_bad.class_statuses[&ReplayClass::Decode] {
        ReplayClassStatus::NotMet { reason } => assert!(reason.contains("genesis")),
        other => panic!("expected Decode NotMet when projections not rebuilt, got {other:?}"),
    }
}

#[test]
fn restore_missing_decoder_partial() {
    let b = sample_bundle();
    let mut dest = matching_destination(&b);
    // Drop format version 1 from live decoders (needed by CELL-FCST#1).
    dest.live_segment_versions.remove(&1);

    let rep = evaluate_replay_classes(&b, &dest).unwrap();
    assert_eq!(
        rep.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Met
    );
    match &rep.class_statuses[&ReplayClass::Decode] {
        ReplayClassStatus::Partial { missing } => {
            assert!(
                missing.iter().any(|m| m.contains("CELL-FCST#1@v1")),
                "expected missing format version v1, got {missing:?}"
            );
        }
        other => panic!("expected Decode Partial naming format version, got {other:?}"),
    }
}

#[test]
fn decoder_gaps_are_bound_to_the_matching_segment_and_report_digest() {
    let b = sample_bundle();
    let mut dest = matching_destination(&b);
    dest.live_segment_versions.remove(&1);
    let single = evaluate_replay_classes(&b, &dest).unwrap();
    dest.additional_segment_versions.insert(dig(b"unrelated"), BTreeSet::from([3]));
    assert_eq!(evaluate_replay_classes(&b, &dest).unwrap(), single);

    // Both files need v1. A repeated version must be named only once per segment.
    for s in &b.segments {
        dest.additional_segment_versions.insert(s.digest, BTreeSet::from([1, 2]));
    }
    let mixed = evaluate_replay_classes(&b, &dest).unwrap();
    assert_eq!(mixed.erb_id, single.erb_id);
    assert_eq!(mixed.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert_eq!(mixed.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Partial {
        missing: vec!["format_version:CELL-FCST#1@v1".into(), "format_version:CELL-SRC#1@v1".into()],
    });
    assert_ne!(mixed.report_digest, single.report_digest);
    dest.live_segment_versions.insert(1);
    assert_eq!(evaluate_replay_classes(&b, &dest).unwrap(),
        evaluate_replay_classes(&b, &matching_destination(&b)).unwrap());
}

#[test]
fn restore_missing_key_partial() {
    let b = sample_bundle();
    let mut dest = matching_destination(&b);
    dest.blinding_vault_present = false;

    let rep = evaluate_replay_classes(&b, &dest).unwrap();
    for cls in [ReplayClass::Integrity, ReplayClass::Decode] {
        match &rep.class_statuses[&cls] {
            ReplayClassStatus::Partial { missing } => {
                assert!(
                    missing
                        .iter()
                        .any(|m| m.contains("forecast_blinding_vault(OPEN-SUB-14)")),
                    "missing OPEN-SUB-14 blinding vault must be named for {cls:?}: {missing:?}"
                );
            }
            other => panic!("expected {cls:?} Partial, got {other:?}"),
        }
    }
}

#[test]
fn restore_missing_registry_epoch_partial() {
    let b = sample_bundle();
    let mut dest = matching_destination(&b);
    dest.available_registry_epochs.insert("verbs.toml".into(), 11); // pinned is 12

    let rep = evaluate_replay_classes(&b, &dest).unwrap();
    assert_eq!(
        rep.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Met
    );
    match &rep.class_statuses[&ReplayClass::Decode] {
        ReplayClassStatus::Partial { missing } => {
            assert!(
                missing.iter().any(|m| m.contains("registry:verbs.toml@epoch12")),
                "expected missing registry epoch, got {missing:?}"
            );
        }
        other => panic!("expected Decode Partial naming registry epoch, got {other:?}"),
    }
}

#[test]
fn metamorphic_prepare_restore_reprepare_same_digest() {
    let original = sample_bundle();
    let original_digest = original.bundle_digest().unwrap();
    let original_id = original.erb_id().unwrap();

    // Transfer over wire to destination host B, verify, then restore onto empty host C and re-prepare.
    let wire = original.encode_frame(2).unwrap();
    let (decoded, _) = EvidenceRecoveryBundle::decode_frame(&wire).unwrap();

    let mut host_c = matching_destination(&decoded);
    host_c.destination_domain_id = "empty-recovery-host-c".into();
    let report = evaluate_replay_classes(&decoded, &host_c).unwrap();
    assert_eq!(report.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert_eq!(report.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);

    // Re-prepare at the same anchor for a DIFFERENT backup failure domain with reversed order
    // must still yield the exact same bundle_digest and erb_id!
    let mut reprepared = decoded;
    reprepared.failure_domain_id = "backup-host-d".into();
    reprepared.segments.reverse();
    reprepared.cas_objects.reverse();
    assert_eq!(reprepared.bundle_digest().unwrap(), original_digest);
    assert_eq!(reprepared.erb_id().unwrap(), original_id);
}

#[test]
fn pass10a_noncanonical_wire_whitespace_domain_and_zero_epoch_rejected() {
    // 1. Whitespace-padded domain name matching source domain is NOT a separate failure domain.
    let b = sample_bundle();
    let mut spoof = matching_destination(&b);
    spoof.destination_domain_id = format!("  {}  ", spoof.source_domain_id);
    let rep = evaluate_replay_classes(&b, &spoof).unwrap();
    assert!(!rep.separate_failure_domain);
    assert_eq!(rep.class_statuses[&ReplayClass::Integrity].tag(), "not_met");

    // 2. Zero registry epoch, zero segment format_version, and whitespace anchor_id fail canonicalized().
    let mut z_epoch = sample_bundle();
    z_epoch.registry_epochs.insert("verbs.toml".into(), 0);
    assert_eq!(z_epoch.canonicalized(), Err(CodecError::InvalidField("registry_epoch")));

    let mut z_ver = sample_bundle();
    z_ver.segments[0].format_version = 0;
    assert_eq!(z_ver.canonicalized(), Err(CodecError::InvalidField("segment_entry")));

    let mut bad_anc = sample_bundle();
    bad_anc.anchor_id = "anc_   ".into();
    assert_eq!(bad_anc.canonicalized(), Err(CodecError::InvalidField("anchor_id")));

    // 3. Hand-crafted non-canonical wire order (reversed registry_epochs with valid CRC32C) is rejected!
    let mut body = Vec::new();
    let put_s = |out: &mut Vec<u8>, s: &str| {
        out.extend_from_slice(&(s.len() as u16).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    };
    put_s(&mut body, &b.anchor_id);
    body.extend_from_slice(&b.anchor_digest);
    put_s(&mut body, &b.world_id);
    body.push(b.requested_class.wire_tag());
    body.extend_from_slice(&b.stack_lock_digest);
    // Deliberately write 2 registry_epochs in descending (non-canonical) order: "verbs.toml" before "gates.toml".
    body.extend_from_slice(&2u32.to_le_bytes());
    put_s(&mut body, "verbs.toml");
    body.extend_from_slice(&12u64.to_le_bytes());
    put_s(&mut body, "gates.toml");
    body.extend_from_slice(&14u64.to_le_bytes());
    // Trailing zeros for remaining collections (decode fails before reaching them).
    body.extend_from_slice(&[0u8; 32]);
    let noncanon_frame = frame::encode(FMT_ERB_KIND, 2, &body, 8 * 1024 * 1024).unwrap();
    assert_eq!(
        EvidenceRecoveryBundle::decode_frame(&noncanon_frame),
        Err(CodecError::NonCanonical("registry_epochs"))
    );
}
