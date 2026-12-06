//! Comprehensive BD-024 contract tests for `fpline-object` (FMT-CAS-1).
#![forbid(unsafe_code)]

use fpline_core::hash;
use fpline_object::cas::{
    AnchorRetention, CasError, CasManifest, CasStore, ObSealStatus, RawProvenance,
};
use fpline_object::merkle::{
    CHUNK_SIZE, build_merkle_layout, build_merkle_layout_with_chunk_size,
};
use fpline_runtime::storage::{DurableFs, FlushMode, PersistFault};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_cas_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fpline-cas-{tag}-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).expect("create temp cas dir");
    dir
}

#[test]
fn chunk_boundaries_empty_4mib_4mib_plus_1_and_17_chunks() {
    // 1. Empty input -> one 0-byte leaf chunk, 1 level.
    let empty = build_merkle_layout(&[]);
    assert_eq!(empty.chunks.len(), 1);
    assert_eq!(empty.chunks[0].byte_len, 0);
    assert_eq!(empty.levels, 1);
    assert_eq!(empty.total_bytes, 0);
    // SHA-256 of empty bytes equals NIST vector e3b0c442...
    assert_eq!(
        empty.raw_sha256_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    // 2. Exactly 4 MiB -> 1 chunk, 1 level.
    let exact_4m = vec![0x5a_u8; CHUNK_SIZE];
    let lay_4m = build_merkle_layout(&exact_4m);
    assert_eq!(lay_4m.chunks.len(), 1);
    assert_eq!(lay_4m.chunks[0].byte_len as usize, CHUNK_SIZE);
    assert_eq!(lay_4m.levels, 1);

    // 3. 4 MiB + 1 byte -> 2 chunks (second of 1 byte), 2 levels.
    let mut plus_1 = exact_4m;
    plus_1.push(0x99);
    let lay_plus_1 = build_merkle_layout(&plus_1);
    assert_eq!(lay_plus_1.chunks.len(), 2);
    assert_eq!(lay_plus_1.chunks[0].byte_len as usize, CHUNK_SIZE);
    assert_eq!(lay_plus_1.chunks[1].byte_len, 1);
    assert_eq!(lay_plus_1.levels, 2);

    // 4. 17 chunks -> fanout-16 transition creates a 3rd level (leaves -> 2 internal -> root).
    let data_17 = vec![0x33_u8; 17 * 64];
    let lay_17 = build_merkle_layout_with_chunk_size(&data_17, 64);
    assert_eq!(lay_17.chunks.len(), 17);
    assert_eq!(lay_17.levels, 3);

    // Equivalent canonical bytes always produce identical root and chunk digests.
    let lay_17_again = build_merkle_layout_with_chunk_size(&data_17, 64);
    assert_eq!(lay_17.root, lay_17_again.root);
    assert_eq!(lay_17.chunks, lay_17_again.chunks);
}

#[test]
fn raw_object_round_trip_dual_digests_and_same_digest_preserved() {
    let dir = temp_cas_dir("raw-roundtrip");
    let mut store = CasStore::open_with_chunk_size(&dir, 128).expect("open store");
    let payload: Vec<u8> = (0..500_u32).map(|i| (i % 251) as u8).collect();
    let prov = RawProvenance {
        source_key: "ferc.ecollection".to_owned(),
        parser_id: "fpline-xbrl".to_owned(),
        parser_version: "0.0.1".to_owned(),
        locator: "form6/page700/2025".to_owned(),
        retrieved_at_utc: "2026-12-02T22:00:00Z".to_owned(),
    };

    let receipt = store
        .put_raw_object(&payload, prov.clone())
        .expect("put raw object");
    assert_eq!(receipt.raw_sha256, hash::sha256_bytes(&payload));
    assert_eq!(receipt.chunk_count, 4);
    assert!(store.ob_seal_conservation().holds());
    assert_eq!(store.ob_seal_conservation().committed, 1);

    // Verify retrieval checks both BLAKE3 chunks/root and independent SHA-256.
    let (manifest, recovered) = store.get_verified(receipt.root).expect("get verified");
    assert_eq!(recovered, payload);
    assert_eq!(manifest.provenance, Some(prov.clone()));
    assert_eq!(manifest.raw_sha256, hash::sha256_bytes(&payload));

    // Re-storing identical bytes preserves existing chunk/root file without overwrite (same len/mtime).
    let chunk0_path = store.chunk_path(manifest.chunks[0].digest);
    let meta_before = fs::metadata(&chunk0_path).expect("meta before");
    let receipt2 = store.put_raw_object(&payload, prov).expect("re-store");
    let meta_after = fs::metadata(&chunk0_path).expect("meta after");
    assert_eq!(receipt2.root, receipt.root);
    assert_eq!(meta_before.modified().ok(), meta_after.modified().ok());
    assert_eq!(meta_before.len(), meta_after.len());
}

#[derive(Default)]
struct FaultCasFs {
    files: BTreeMap<PathBuf, Vec<u8>>,
    fail_on_call: Option<usize>,
    corrupt_chunk_write: bool,
    call_count: usize,
}

impl FaultCasFs {
    fn tick(&mut self, fault: PersistFault) -> Result<(), PersistFault> {
        self.call_count += 1;
        if self.fail_on_call == Some(self.call_count) {
            return Err(fault);
        }
        Ok(())
    }
}

impl DurableFs for FaultCasFs {
    fn flush_mode(&self) -> FlushMode {
        FlushMode::PosixFsyncDir
    }
    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
        let mut b = self
            .files
            .get(path)
            .cloned()
            .ok_or_else(|| PersistFault::VerificationFailed {
                detail: "missing file".to_owned(),
            })?;
        if self.corrupt_chunk_write && path.to_string_lossy().contains(".chunk") && !b.is_empty() {
            b[0] ^= 0x01;
        }
        Ok(b)
    }
    fn write_temp(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        self.tick(PersistFault::ShortWrite {
            expected: bytes.len(),
            written: bytes.len() / 2,
        })?;
        self.files.insert(temp_path.to_path_buf(), bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush_file(&mut self, _temp_path: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        self.tick(PersistFault::FileFlushFailed {
            detail: "injected file flush fault".to_owned(),
        })
    }
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        self.tick(PersistFault::RenameFailed {
            detail: "injected rename fault".to_owned(),
        })?;
        let data = self
            .files
            .remove(from)
            .ok_or_else(|| PersistFault::RenameFailed {
                detail: "missing src".to_owned(),
            })?;
        self.files.insert(to.to_path_buf(), data);
        Ok(())
    }
    fn flush_dir(&mut self, _dir: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        self.tick(PersistFault::DirFlushFailed {
            detail: "injected dir flush fault".to_owned(),
        })
    }
    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        self.files.remove(path);
        Ok(())
    }
}

#[test]
fn corrupted_chunk_prevents_root_publication_and_leaves_ob_seal_live() {
    let dir = temp_cas_dir("corrupt-chunk");
    let mut store = CasStore::open_with_chunk_size(&dir, 64).expect("open");
    let mut fs = FaultCasFs {
        corrupt_chunk_write: true,
        ..Default::default()
    };
    let err = store
        .put_bytes_with_fs(&mut fs, b"hello pipeline world", None)
        .expect_err("corrupted staged chunk must fail verification");
    assert!(matches!(err, CasError::Persist(PersistFault::VerificationFailed { .. })));
    assert!(store.published_roots().is_empty());
    assert_eq!(store.ob_seal_conservation().live, 1);
    assert!(store.ob_seal_conservation().holds());
}

#[test]
fn missing_chunk_refuses_root_publication() {
    let dir = temp_cas_dir("missing-chunk");
    let mut store = CasStore::open_with_chunk_size(&dir, 32).expect("open");
    let mut fs = FaultCasFs::default();
    let (manifest, ob_id) = store
        .stage_bytes_with_fs(&mut fs, &[0xAB; 80], None)
        .expect("stage");
    // Delete chunk 1 before committing root -> root publication MUST be refused.
    let missing = manifest.chunks[1].digest;
    fs.files.remove(&store.chunk_path(missing));
    let err = store
        .commit_root_with_fs(&mut fs, &manifest, &ob_id)
        .expect_err("root over missing chunk must be refused");
    assert_eq!(
        err,
        CasError::MissingChunk {
            root: manifest.root,
            chunk: missing
        }
    );
    assert!(!store.has_root(manifest.root));
}

#[test]
fn crash_at_every_stage_flush_rename_and_root_point_preserves_root_last_invariant() {
    let payload: Vec<u8> = (0..180_u8).collect();
    // Derive the complete mutating-operation/flush trace from a successful run.
    // A fixed bound would miss root publication after adding commit-time reflushes.
    let control_dir = temp_cas_dir("crash-boundary-control");
    let mut control = CasStore::open_with_chunk_size(&control_dir, 64).expect("open control");
    let mut control_fs = FaultCasFs::default();
    control.put_bytes_with_fs(&mut control_fs, &payload, None).expect("control publication");
    for fail_step in 1..=control_fs.call_count {
        let dir = temp_cas_dir(&format!("crash-{fail_step}"));
        let mut store = CasStore::open_with_chunk_size(&dir, 64).expect("open");
        let mut fs = FaultCasFs {
            fail_on_call: Some(fail_step),
            ..Default::default()
        };
        let res = store.put_bytes_with_fs(&mut fs, &payload, None);
        if let Ok((manifest, _)) = res {
            // If acknowledged, EVERY chunk and root MUST verify cleanly.
            let (_, recovered) = store
                .get_verified_with_fs(&fs, manifest.root)
                .expect("acknowledged object must verify completely");
            assert_eq!(recovered, payload);
        } else {
            // If any root file exists in `fs`, every chunk it references MUST already be present and valid.
            for (path, bytes) in &fs.files {
                if path.to_string_lossy().ends_with(".root") {
                    let manifest = CasManifest::decode_frame(bytes).expect("valid root frame");
                    for chunk in &manifest.chunks {
                        assert!(
                            fs.exists(&store.chunk_path(chunk.digest)),
                            "step {fail_step}: visible root points to missing chunk"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn corruption_truncation_and_missing_chunks_after_staging_refuse_root_publication() {
    use fpline_runtime::storage::OsDurableFs;

    for damage in ["corrupt", "truncate", "missing"] {
        let dir = temp_cas_dir(&format!("post-stage-{damage}"));
        let mut store = CasStore::open_with_chunk_size(&dir, 32).expect("open");
        let mut os_fs = OsDurableFs::new();
        let payload: Vec<u8> = (0..96_u8).collect();
        let (manifest, obligation) = store.stage_bytes_with_fs(&mut os_fs, &payload, None).expect("stage");
        let chunk = manifest.chunks[1];
        let path = store.chunk_path(chunk.digest);
        let original = fs::read(&path).expect("read staged chunk");
        match damage {
            "corrupt" => {
                let mut corrupted = original.clone();
                corrupted[0] ^= 0x80;
                fs::write(&path, corrupted).expect("inject same-length corruption");
            }
            "truncate" => fs::write(&path, &original[..original.len() - 1]).expect("truncate staged chunk"),
            "missing" => fs::rename(&path, path.with_extension("retained")).expect("retain missing chunk elsewhere"),
            _ => unreachable!(),
        }
        let error = store.commit_root_with_fs(&mut os_fs, &manifest, &obligation).expect_err("damaged staged bytes must refuse");
        match damage {
            "corrupt" => assert!(matches!(error, CasError::ChunkDigestMismatch { expected, .. } if expected == chunk.digest)),
            "truncate" => assert!(matches!(error, CasError::Codec(fpline_formats::CodecError::InvalidField("chunk.byte_len")))),
            "missing" => assert!(matches!(error, CasError::MissingChunk { chunk: missing, .. } if missing == chunk.digest)),
            _ => unreachable!(),
        }
        assert!(!store.has_root(manifest.root));
        assert!(!store.root_path(manifest.root).exists());
        assert_eq!(store.obligations()[&obligation].status, ObSealStatus::Live);
        assert!(store.ob_seal_conservation().holds());
        drop(store);
        let reopened = CasStore::open_with_chunk_size(&dir, 32).expect("reopen incomplete staged set");
        assert!(!reopened.has_root(manifest.root));
        assert_eq!(reopened.obligations()[&obligation].status, ObSealStatus::Live);
    }
}

#[test]
fn raw_sha256_must_match_actual_ordered_chunks_before_the_root_is_published() {
    use fpline_runtime::storage::OsDurableFs;

    let dir = temp_cas_dir("commit-source-sha");
    let mut store = CasStore::open_with_chunk_size(&dir, 2).expect("open");
    let mut os_fs = OsDurableFs::new();
    let (original, obligation) = store.stage_bytes_with_fs(&mut os_fs, b"abc", None).expect("stage");
    let mut false_source = original.clone();
    false_source.raw_sha256 = hash::sha256_bytes(b"different source");
    let error = store.commit_root_with_fs(&mut os_fs, &false_source, &obligation).expect_err("false raw SHA must refuse");
    match error {
        CasError::RawSha256Mismatch { observed_hex, .. } => assert_eq!(
            observed_hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "published SHA-256 known answer for abc, spanning two CAS chunks",
        ),
        other => panic!("expected raw-source mismatch, got {other:?}"),
    }
    assert!(!store.root_path(original.root).exists());
    assert_eq!(store.obligations()[&obligation].status, ObSealStatus::Live);
    store.commit_root_with_fs(&mut os_fs, &original, &obligation).expect("original manifest still commits");
    assert_eq!(store.get_verified(original.root).expect("verified read").1, b"abc".to_vec());
    assert_eq!(store.obligations()[&obligation].status, ObSealStatus::Committed);
}

#[test]
fn commit_time_chunk_and_directory_flush_failures_leave_the_root_unpublished() {
    // Three distinct chunks, followed by their directory, the CAS root, and its parent.
    for failed_flush in 1..=6 {
        let dir = temp_cas_dir(&format!("commit-reflush-{failed_flush}"));
        let mut store = CasStore::open_with_chunk_size(&dir, 32).expect("open");
        let mut fault_fs = FaultCasFs::default();
        let payload: Vec<u8> = (0..96_u8).collect();
        let (manifest, obligation) = store.stage_bytes_with_fs(&mut fault_fs, &payload, None).expect("stage");
        fault_fs.fail_on_call = Some(fault_fs.call_count + failed_flush);
        let error = store.commit_root_with_fs(&mut fault_fs, &manifest, &obligation).expect_err("reflush fault must refuse root");
        assert!(matches!(error, CasError::Persist(PersistFault::FileFlushFailed { .. } | PersistFault::DirFlushFailed { .. })));
        assert!(!fault_fs.exists(&store.root_path(manifest.root)));
        assert!(!store.has_root(manifest.root));
        assert_eq!(store.obligations()[&obligation].status, ObSealStatus::Live);
    }
}

#[test]
fn seal_abort_gc_old_anchor_and_mixed_reference_restart_replay() {
    let dir = temp_cas_dir("gc-mixed");
    let mut store = CasStore::open_with_chunk_size(&dir, 64).expect("open");

    // Object A: referenced ONLY by an old anchor.
    let (m_old, _) = store.put_bytes(b"old-anchor-filing-bytes-aaaa").expect("put A");
    // Object B: referenced by current anchor.
    let (m_cur, _) = store.put_bytes(b"current-anchor-filing-bytes-bbbb").expect("put B");
    // Object C: unreferenced published object (collectable).
    let (m_orphan, _) = store.put_bytes(b"orphan-object-bytes-cccc").expect("put C");
    // Object D: staged under a LIVE OB-SEAL obligation (chunks durable, root not yet published).
    let mut os_fs = fpline_runtime::storage::OsDurableFs::new();
    let (m_staged, ob_staged) = store
        .stage_bytes_with_fs(&mut os_fs, b"staged-live-obligation-dddd", None)
        .expect("stage D");
    // Object E: staged and ABORTED -> OB-SEAL resolves once, invisible on replay.
    let (m_aborted, ob_aborted) = store
        .stage_bytes_with_fs(&mut os_fs, b"aborted-staged-bytes-eeee", None)
        .expect("stage E");
    store.abort_seal(&ob_aborted).expect("abort E once");
    assert!(matches!(
        store.abort_seal(&ob_aborted),
        Err(CasError::ObligationAlreadyResolved {
            status: ObSealStatus::Aborted,
            ..
        })
    ));

    let anchors = vec![
        AnchorRetention {
            anchor_id: "anc_old_0001".to_owned(),
            roots: BTreeSet::from([m_old.root]),
        },
        AnchorRetention {
            anchor_id: "anc_cur_0002".to_owned(),
            roots: BTreeSet::from([m_cur.root]),
        },
    ];

    // Direct collection of old-anchor object refused naming the anchor.
    assert_eq!(
        store.verify_collectable(m_old.root, &anchors),
        Err(CasError::AnchorProtected {
            root: m_old.root,
            anchor_id: "anc_old_0001".to_owned()
        })
    );

    // Reload from disk (simulating restart) before GC:
    // - m_aborted is invisible;
    // - m_old (old anchor) and m_staged's chunks (live OB-SEAL) are retained;
    // - m_orphan is collected.
    let mut restarted = CasStore::open_with_chunk_size(&dir, 64).expect("restart");
    assert!(!restarted.has_root(m_aborted.root));
    assert!(restarted.ob_seal_conservation().holds());

    let report1 = restarted.gc_by_reachability(&anchors).expect("gc 1");
    assert!(report1.retained_roots.contains(&m_old.root));
    assert!(report1.retained_roots.contains(&m_cur.root));
    assert!(report1.collected_roots.contains(&m_orphan.root));
    for chunk in &m_staged.chunks {
        assert!(
            report1.retained_chunks.contains(&chunk.digest),
            "live OB-SEAL chunk must survive GC across restart"
        );
    }

    // Resolve live OB-SEAL by aborting, then re-run GC -> deterministic replay reaches identical digest.
    restarted.abort_seal(&ob_staged).expect("abort staged");
    let report2 = restarted.gc_by_reachability(&anchors).expect("gc 2");
    let mut restarted2 = CasStore::open_with_chunk_size(&dir, 64).expect("restart 2");
    let report3 = restarted2.gc_by_reachability(&anchors).expect("gc 3");
    assert_eq!(report2.reachability_digest, report3.reachability_digest);
    // Old anchor bytes still verify completely.
    let (_, old_bytes) = restarted2.get_verified(m_old.root).expect("old anchor intact");
    assert_eq!(old_bytes, b"old-anchor-filing-bytes-aaaa");
}
