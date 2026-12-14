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
    let receipt2 = store.put_raw_object(&payload, prov.clone()).expect("re-store");
    let meta_after = fs::metadata(&chunk0_path).expect("meta after");
    assert_eq!(receipt2.root, receipt.root);
    assert_eq!(meta_before.modified().ok(), meta_after.modified().ok());
    assert_eq!(meta_before.len(), meta_after.len());

    // Re-harvesting identical bytes at a newer timestamp deduplicates cleanly, preserving first-seen immutable root.
    let mut later_prov = prov.clone();
    later_prov.retrieved_at_utc = "2026-12-08T00:00:00Z".into();
    let root_path = store.root_path(receipt.root);
    let root_bytes_before = fs::read(&root_path).expect("root before");
    let receipt3 = store.put_raw_object(&payload, later_prov).expect("re-store unchanged bytes with new timestamp");
    assert_eq!(receipt3.root, receipt.root);
    assert_eq!(receipt3.raw_sha256, receipt.raw_sha256);
    assert_eq!(fs::read(&root_path).expect("root after"), root_bytes_before);
    let (m3, _) = store.get_verified(receipt.root).expect("get verified after dedup");
    assert_eq!(m3.provenance, Some(prov));

    // A corrupted existing `.root` file at that content hash MUST still fail closed on re-store!
    let mut corrupted = root_bytes_before;
    if let Some(last) = corrupted.last_mut() {
        *last ^= 0xff;
    }
    fs::write(&root_path, &corrupted).expect("corrupt root");
    assert!(store.put_bytes(&payload).is_err(), "corrupt existing .root must fail closed");

    // Wave-6 B-#6a: put_bytes followed by put_raw_object deduplicates while preserving first-seen `.root` (provenance=None).
    let dir2 = temp_cas_dir("raw-after-bytes");
    let mut s2 = CasStore::open_with_chunk_size(&dir2, 128).expect("open s2");
    let b_payload = b"shared-bytes-then-raw-intake";
    let (m_first, _) = s2.put_bytes(b_payload).expect("put_bytes");
    let r_prov = RawProvenance {
        source_key: "cer.throughput".into(),
        parser_id: "raw".into(),
        parser_version: "1".into(),
        locator: "https://example.invalid/a".into(),
        retrieved_at_utc: "2026-12-07T00:00:00Z".into(),
    };
    let r_after = s2.put_raw_object(b_payload, r_prov).expect("put_raw_object after put_bytes");
    assert_eq!(r_after.root, m_first.root);
    let (m_loaded, bytes_loaded) = s2.get_verified(m_first.root).expect("get_verified");
    assert_eq!(bytes_loaded, b_payload);
    assert_eq!(m_loaded.provenance, None);
}

#[cfg(unix)]
#[test]
fn planted_symlink_at_root_path_fails_closed_without_overwrite() {
    use std::os::unix::fs::symlink;
    let dir = temp_cas_dir("symlink-root");
    let mut store = CasStore::open_with_chunk_size(&dir, 64).expect("open");
    let payload = b"cannot-clobber-planted-symlink";
    let layout = build_merkle_layout_with_chunk_size(payload, 64);
    let target = dir.join("decoy.txt");
    fs::write(&target, b"decoy").expect("write decoy");
    let rp = store.root_path(layout.root);
    fs::create_dir_all(rp.parent().unwrap()).expect("mkdir roots");
    symlink(&target, &rp).expect("plant symlink");
    assert!(store.put_bytes(payload).is_err(), "put_bytes must fail closed on planted symlink at root_path");
    assert!(fs::symlink_metadata(&rp).expect("lstat").file_type().is_symlink());
    assert_eq!(fs::read(&target).expect("decoy intact"), b"decoy");
    assert!(store.get_verified(layout.root).is_err(), "get_verified must reject symlink at root_path");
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

#[cfg(unix)]
#[test]
fn wave7_cas_rejects_chunk_symlinks_and_spoofed_obseal_filenames() {
    use std::os::unix::fs::symlink;

    // H-3: planted symlink at chunks/<64-hex>.chunk fails CasStore::open.
    let d_chunk = temp_cas_dir("w7-chunk-sym");
    let mut s = CasStore::open_with_chunk_size(&d_chunk, 64).expect("open");
    let (m, _) = s.put_bytes(b"real-chunk-data").expect("put");
    let victim = d_chunk.join("external_victim");
    std::fs::write(&victim, b"real-chunk-data").expect("write victim");
    let fake_chunk = d_chunk.join("chunks").join(format!("{}.chunk", "a".repeat(64)));
    symlink(&victim, &fake_chunk).expect("symlink chunk");
    assert!(CasStore::open_with_chunk_size(&d_chunk, 64).is_err(), "chunk symlink must fail open");
    let _ = m;

    // L-7: spoofed filename z_spoof.obseal (filename stem != obligation_id) fails CasStore::open.
    let d_ob = temp_cas_dir("w7-obseal-spoof");
    let mut s_ob = CasStore::open_with_chunk_size(&d_ob, 64).expect("open ob");
    let mut ob_fs = fpline_runtime::storage::OsDurableFs::new();
    let (_, ob_id) = s_ob.stage_bytes_with_fs(&mut ob_fs, b"staged-for-obseal", None).expect("stage");
    let real_ob = d_ob.join("journal").join(format!("{ob_id}.obseal"));
    let spoof_ob = d_ob.join("journal").join("z_spoof.obseal");
    std::fs::copy(&real_ob, &spoof_ob).expect("copy obseal to spoofed name");
    assert!(CasStore::open_with_chunk_size(&d_ob, 64).is_err(), "spoofed obseal filename must fail open");

    // L-2: replacing a staged chunk with a symlink before commit_root_with_fs fails VerificationFailed (not MissingChunk).
    let d_com = temp_cas_dir("w7-commit-sym");
    let mut s_com = CasStore::open_with_chunk_size(&d_com, 64).expect("open com");
    let mut os_fs = fpline_runtime::storage::OsDurableFs::new();
    let (m_com, ob_com) = s_com.stage_bytes_with_fs(&mut os_fs, b"commit-symlink-check", None).expect("stage");
    let cpath = s_com.chunk_path(m_com.chunks[0].digest);
    let moved = d_com.join("moved_chunk.bin");
    std::fs::rename(&cpath, &moved).expect("move chunk aside");
    symlink(&moved, &cpath).expect("plant symlink at chunk path");
    let err = s_com.commit_root_with_fs(&mut os_fs, &m_com, &ob_com).expect_err("symlink chunk must fail commit");
    assert!(
        matches!(err, CasError::Persist(PersistFault::VerificationFailed { .. })),
        "expected Persist(VerificationFailed), got {err:?}"
    );

    // Wave-8 D-LOW #11a: non-canonical uppercase .chunk and .root filenames fail CasStore::open.
    let d_uc = temp_cas_dir("w8-upper-chunk");
    let _ = CasStore::open_with_chunk_size(&d_uc, 64).expect("open uc");
    std::fs::write(d_uc.join("chunks").join(format!("{}.chunk", "A".repeat(64))), b"x").unwrap();
    assert!(CasStore::open_with_chunk_size(&d_uc, 64).is_err(), "uppercase .chunk must fail open");
    let d_ur = temp_cas_dir("w8-upper-root");
    let _ = CasStore::open_with_chunk_size(&d_ur, 64).expect("open ur");
    std::fs::write(d_ur.join("roots").join(format!("{}.root", "B".repeat(64))), b"x").unwrap();
    assert!(CasStore::open_with_chunk_size(&d_ur, 64).is_err(), "uppercase .root must fail open");

    // Wave-8 D-LOW #11b: reloading obseal_{u64::MAX - 1} succeeds, then next stage fails cleanly (no wrap/panic).
    let d_max = temp_cas_dir("w8-obseal-max");
    let s_max = CasStore::open_with_chunk_size(&d_max, 64).expect("open max");
    let max_m1 = format!("obseal_{}", u64::MAX - 1);
    let rec_max = fpline_object::cas::ObSealRecord {
        obligation_id: max_m1.clone(),
        root: m_com.root,
        chunks: vec![m_com.chunks[0].digest],
        status: fpline_object::cas::ObSealStatus::Aborted,
    };
    std::fs::write(d_max.join("journal").join(format!("{max_m1}.obseal")), rec_max.encode_frame().unwrap()).unwrap();
    drop(s_max);
    let mut s_max2 = CasStore::open_with_chunk_size(&d_max, 64).expect("reload u64::MAX - 1");
    assert!(s_max2.put_bytes(b"overflow-check").is_err(), "next stage at u64::MAX must fail cleanly via checked_add");

    // A peer installs the same root between the CAS and durable publisher probes.
    // The publisher must sync the preserved name exactly once across both layers.
    struct RacingRootFs {
        files: std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
        root_path: std::path::PathBuf,
        root_frame: Vec<u8>,
        root_probes: std::cell::Cell<usize>,
        root_dir: std::path::PathBuf,
        root_dir_flushes: usize,
    }
    impl DurableFs for RacingRootFs {
        fn flush_mode(&self) -> FlushMode { FlushMode::for_current_target() }
        fn exists(&self, p: &Path) -> bool { self.files.contains_key(p) }
        fn path_present(&self, p: &Path) -> bool {
            if !self.root_path.as_os_str().is_empty() && p == self.root_path {
                let n = self.root_probes.get() + 1;
                self.root_probes.set(n);
                return n >= 2;
            }
            self.files.contains_key(p)
        }
        fn read_bytes(&self, p: &Path) -> Result<Vec<u8>, PersistFault> {
            if !self.root_path.as_os_str().is_empty() && p == self.root_path && self.root_probes.get() >= 2 {
                return Ok(self.root_frame.clone());
            }
            self.files.get(p).cloned().ok_or_else(|| PersistFault::VerificationFailed { detail: "missing".into() })
        }
        fn write_temp(&mut self, p: &Path, b: &[u8]) -> Result<usize, PersistFault> {
            self.files.insert(p.to_path_buf(), b.to_vec());
            Ok(b.len())
        }
        fn flush_file(&mut self, _: &Path, _: FlushMode) -> Result<(), PersistFault> { Ok(()) }
        fn rename(&mut self, f: &Path, t: &Path) -> Result<(), PersistFault> {
            let b = self.files.remove(f).unwrap();
            self.files.insert(t.to_path_buf(), b);
            Ok(())
        }
        fn flush_dir(&mut self, d: &Path, _: FlushMode) -> Result<(), PersistFault> {
            if d == self.root_dir { self.root_dir_flushes += 1; }
            Ok(())
        }
        fn remove_file(&mut self, p: &Path) -> Result<(), PersistFault> {
            self.files.remove(p);
            Ok(())
        }
    }
    let d_race = temp_cas_dir("w8-root-race");
    let mut s_race = CasStore::open_with_chunk_size(&d_race, 64).expect("open race");
    let mut rfs = RacingRootFs {
        files: Default::default(),
        root_path: std::path::PathBuf::new(),
        root_frame: Vec::new(),
        root_probes: std::cell::Cell::new(0),
        root_dir: d_race.join("roots"),
        root_dir_flushes: 0,
    };
    let (mr, obr) = s_race.stage_bytes_with_fs(&mut rfs, b"identical-race-payload", None).expect("stage");
    rfs.root_path = d_race.join("roots").join(format!("{}.root", mr.root.to_hex()));
    rfs.root_frame = mr.encode_frame().unwrap();
    s_race.commit_root_with_fs(&mut rfs, &mr, &obr).expect("commit identical peer race");
    assert_eq!(rfs.root_probes.get(), 2, "must hit pre-staging preserved_existing race");
    assert_eq!(rfs.root_dir_flushes, 1, "cas.rs must flush roots_dir exactly once on fast-path preserved_existing");

    // Wave-9 SD-LOW #10: symlinked chunks/ directory fails closed on open, and obseal_+<MAX> does not parse as u64::MAX.
    #[cfg(unix)]
    {
        let d_sym = temp_cas_dir("w9-cas-symdir");
        let ext_dir = temp_cas_dir("w9-cas-extdir");
        std::fs::create_dir_all(&d_sym).unwrap();
        std::fs::create_dir_all(&ext_dir).unwrap();
        std::os::unix::fs::symlink(&ext_dir, d_sym.join("chunks")).unwrap();
        assert!(CasStore::open_with_chunk_size(&d_sym, 64).is_err(), "symlinked chunks/ must fail closed");
    }
    let d_plus = temp_cas_dir("w9-obseal-plus");
    let _ = CasStore::open_with_chunk_size(&d_plus, 64).expect("open plus");
    let plus_id = format!("obseal_+{}", u64::MAX);
    let plus_rec = fpline_object::ObSealRecord {
        obligation_id: plus_id.clone(),
        root: mr.root,
        chunks: Vec::new(),
        status: fpline_object::ObSealStatus::Committed,
    };
    std::fs::write(d_plus.join("journal").join(format!("{plus_id}.obseal")), plus_rec.encode_frame().unwrap()).unwrap();
    assert!(CasStore::open_with_chunk_size(&d_plus, 64).is_ok(), "non-digit +u64::MAX obseal suffix must not overflow seq");

    // Wave-10 SD-MED #5 & SD-LOW #11: trailing-slash symlink root fails closed, and u64::MAX+1 obseal fails closed.
    #[cfg(unix)]
    {
        let d_real = temp_cas_dir("w10-cas-real");
        let d_link = temp_cas_dir("w10-cas-link-p").join("sym");
        std::fs::create_dir_all(&d_real).unwrap();
        std::os::unix::fs::symlink(&d_real, &d_link).unwrap();
        let trailing = std::path::PathBuf::from(format!("{}/", d_link.display()));
        let e_tr = CasStore::open_with_chunk_size(&trailing, 64).err().expect("trailing-slash symlink root must fail closed");
        assert!(format!("{e_tr:?}").contains("symlink"), "got {e_tr:?}");
        let dot_sym = std::path::PathBuf::from(format!("{}/.", d_link.display()));
        let e_dot = CasStore::open_with_chunk_size(&dot_sym, 64).err().expect("symlink/. root must fail closed");
        assert!(format!("{e_dot:?}").contains("symlink"), "got {e_dot:?}");
        // Wave-11 SD-3: trailing `..` via symlink/sub/.. must fail closed.
        let dotdot = d_link.join("sub").join("..");
        let e_dd = CasStore::open_with_chunk_size(&dotdot, 64).err().expect("parent-traversal CAS root must fail closed");
        assert!(format!("{e_dd:?}").contains("parent-traversal"), "got {e_dd:?}");
    }
    let d_ovf = temp_cas_dir("w10-obseal-ovf");
    let _ = CasStore::open_with_chunk_size(&d_ovf, 64).expect("open ovf");
    let ovf_id = "obseal_18446744073709551616".to_owned();
    let ovf_rec = fpline_object::ObSealRecord {
        obligation_id: ovf_id.clone(),
        root: mr.root,
        chunks: Vec::new(),
        status: fpline_object::ObSealStatus::Committed,
    };
    std::fs::write(d_ovf.join("journal").join(format!("{ovf_id}.obseal")), ovf_rec.encode_frame().unwrap()).unwrap();
    let e_ovf = CasStore::open_with_chunk_size(&d_ovf, 64).err().expect("u64::MAX+1 obseal suffix must fail closed");
    assert!(format!("{e_ovf:?}").contains("overflow"), "got {e_ovf:?}");
    let e_empty = CasStore::open_with_chunk_size(std::path::Path::new(""), 64)
        .err()
        .expect("empty CAS root must fail closed");
    assert!(format!("{e_empty:?}").contains("empty"), "got {e_empty:?}");
    #[cfg(unix)]
    {
        let d_swap = temp_cas_dir("w12-cas-swap");
        let mut cas_swap = CasStore::open_with_chunk_size(&d_swap, 64).expect("open swap");
        let (m, _) = cas_swap.put_bytes(b"pinned-dir-payload").expect("put before swap");
        std::fs::rename(d_swap.join("chunks"), d_swap.join("chunks_moved")).unwrap();
        std::fs::create_dir(d_swap.join("chunks")).unwrap();
        let e_get = cas_swap.get_verified(m.root).err().expect("swapped chunks dir must fail get_verified");
        assert!(format!("{e_get:?}").contains("identity changed"), "got {e_get:?}");
        let e_put = cas_swap.put_bytes(b"after-swap").err().expect("swapped chunks dir must fail put_bytes");
        assert!(format!("{e_put:?}").contains("identity changed"), "got {e_put:?}");
    }
}

#[test]
fn stale_handles_never_reuse_or_reverse_a_journal_decision() {
    use fpline_runtime::storage::OsDurableFs;
    let dir = temp_cas_dir("multi-handle");
    let mut a = CasStore::open(&dir).unwrap();
    let mut b = CasStore::open(&dir).unwrap();
    let mut os = OsDurableFs::new();
    let (first, id) = a.stage_bytes_with_fs(&mut os, b"first", None).unwrap();
    let (second, other_id) = b.stage_bytes_with_fs(&mut os, b"second", None).unwrap();
    assert_ne!(id, other_id);
    let mut stale = CasStore::open(&dir).unwrap();
    a.commit_root_with_fs(&mut os, &first, &id).unwrap();
    b.abort_seal(&other_id).unwrap();
    assert!(matches!(
        stale.abort_seal(&id),
        Err(CasError::ObligationAlreadyResolved {
            status: ObSealStatus::Committed,
            ..
        })
    ));
    assert!(matches!(
        stale.commit_root_with_fs(&mut os, &second, &other_id),
        Err(CasError::ObligationAlreadyResolved {
            status: ObSealStatus::Aborted,
            ..
        })
    ));
    assert!(stale.gc_by_reachability(&[]).is_err());
    stale.reload_from_disk().unwrap();
    assert_eq!(stale.get_verified(first.root).unwrap().1, b"first");
    assert!(!stale.has_root(second.root));
    assert_eq!(stale.obligations()[&id].status, ObSealStatus::Committed);
    assert_eq!(stale.obligations()[&other_id].status, ObSealStatus::Aborted);
    assert_eq!(stale.ob_seal_conservation().reserved, 2);
}

#[test]
fn stale_collection_refuses_new_peer_seals_before_touching_a_shared_chunk() {
    use fpline_runtime::storage::OsDurableFs;
    let dir = temp_cas_dir("gc-peer");
    let mut earlier = CasStore::open_with_chunk_size(&dir, 4).unwrap();
    let (old, _) = earlier.put_bytes(b"sameAAAA").unwrap();
    let mut later = CasStore::open_with_chunk_size(&dir, 4).unwrap();
    let mut os = OsDurableFs::new();
    let (new, seal) = later
        .stage_bytes_with_fs(&mut os, b"sameBBBB", None)
        .unwrap();
    assert_eq!(old.chunks[0].digest, new.chunks[0].digest);
    assert!(earlier.gc_by_reachability_with_fs(&mut os, &[]).is_err());
    assert_eq!(earlier.get_verified(old.root).unwrap().1, b"sameAAAA");
    earlier.reload_from_disk().unwrap();
    assert_eq!(
        earlier.verify_collectable(new.root, &[]),
        Err(CasError::SealProtected {
            root: new.root,
            obligation_id: seal.clone()
        })
    );
    let report = earlier.gc_by_reachability(&[]).unwrap();
    assert!(report.collected_roots.contains(&old.root));
    assert!(report.retained_chunks.contains(&old.chunks[0].digest));
    later.commit_root_with_fs(&mut os, &new, &seal).unwrap();
    let after = CasStore::open_with_chunk_size(&dir, 4).unwrap();
    assert_eq!(after.get_verified(new.root).unwrap().1, b"sameBBBB");
}

#[test]
fn failed_reload_never_exposes_a_partial_inventory_or_permits_a_sweep() {
    use fpline_runtime::storage::OsDurableFs;
    let dir = temp_cas_dir("atomic-reload");
    let mut store = CasStore::open(&dir).unwrap();
    let (published, _) = store.put_bytes(b"published").unwrap();
    let (staged, live) = store
        .stage_bytes_with_fs(&mut OsDurableFs::new(), b"staged", None)
        .unwrap();
    let before = store.obligations().clone();
    let bad = dir.join("journal").join("000_invalid.obseal");
    fs::write(&bad, b"truncated journal").unwrap();
    assert!(store.reload_from_disk().is_err());
    assert_eq!(store.obligations(), &before);
    assert!(store.has_root(published.root));
    assert!(store.has_chunk(staged.chunks[0].digest));
    assert!(store.gc_by_reachability(&[]).is_err());
    assert_eq!(
        fs::read(store.chunk_path(staged.chunks[0].digest)).unwrap(),
        b"staged"
    );
    assert_eq!(store.get_verified(published.root).unwrap().1, b"published");
    fs::rename(bad, dir.join("damaged-journal-evidence")).unwrap();
    store.reload_from_disk().unwrap();
    store.abort_seal(&live).unwrap();
    assert_eq!(store.ob_seal_conservation().aborted, 1);
}

#[test]
fn gc_validates_all_anchors_and_payloads_before_any_unlink() {
    let dir = temp_cas_dir("gc-integrity");
    let mut store = CasStore::open(&dir).unwrap();
    let (orphan, _) = store
        .put_bytes(b"must remain until a complete mark")
        .unwrap();
    let missing = hash::hash(b"absent root");
    let mut anchors = [AnchorRetention {
        anchor_id: "old-cut".into(),
        roots: BTreeSet::from([missing]),
    }];
    assert_eq!(
        store.gc_by_reachability(&anchors),
        Err(CasError::MissingRoot { root: missing })
    );
    let (retained, _) = store.put_bytes(b"retained").unwrap();
    anchors[0].roots = BTreeSet::from([retained.root]);
    let chunk = store.chunk_path(retained.chunks[0].digest);
    fs::write(&chunk, b"corrupt!").unwrap();
    assert!(matches!(
        store.gc_by_reachability(&anchors),
        Err(CasError::ChunkDigestMismatch { .. })
    ));
    assert_eq!(
        store.get_verified(orphan.root).unwrap().1,
        b"must remain until a complete mark"
    );
    fs::write(&chunk, b"retained").unwrap();
    assert!(
        store
            .gc_by_reachability(&anchors)
            .unwrap()
            .collected_roots
            .contains(&orphan.root)
    );
    assert_eq!(store.get_verified(retained.root).unwrap().1, b"retained");
}

#[cfg(unix)]
#[test]
fn mutation_requires_the_original_uncontended_journal() {
    use fpline_runtime::storage::OsDurableFs;
    let dir = temp_cas_dir("mutation-identity");
    let mut store = CasStore::open(&dir).unwrap();
    let mut os = OsDurableFs::new();
    let (manifest, seal) = store.stage_bytes_with_fs(&mut os, b"live", None).unwrap();
    let journal = dir.join("journal");
    let lock = fs::File::open(&journal).unwrap();
    lock.try_lock().unwrap();
    assert!(store.abort_seal(&seal).is_err());
    assert!(store.put_bytes(b"blocked").is_err());
    assert!(store.gc_by_reachability(&[]).is_err());
    drop(lock);
    let saved = dir.join("original-journal");
    fs::rename(&journal, &saved).unwrap();
    fs::create_dir(&journal).unwrap();
    assert!(
        store
            .commit_root_with_fs(&mut os, &manifest, &seal)
            .is_err()
    );
    assert!(store.abort_seal_with_fs(&mut os, &seal).is_err());
    assert!(
        store
            .stage_bytes_with_fs(&mut os, b"replaced", None)
            .is_err()
    );
    assert!(store.gc_by_reachability_with_fs(&mut os, &[]).is_err());
    assert_eq!(fs::read_dir(&journal).unwrap().count(), 0);
    assert!(!store.root_path(manifest.root).exists());
    fs::rename(&journal, dir.join("replacement-journal")).unwrap();
    fs::rename(saved, journal).unwrap();
    store
        .commit_root_with_fs(&mut os, &manifest, &seal)
        .unwrap();
    assert_eq!(store.get_verified(manifest.root).unwrap().1, b"live");
}

#[test]
fn stream_handoff_cannot_overwrite_a_peer_reservation_made_during_input() {
    use fpline_object::StreamWriteOptions;
    use std::io::{self, Read};

    struct PeerAtEof<'a>(&'a mut CasStore);
    impl Read for PeerAtEof<'_> {
        fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
            self.0.put_bytes(b"peer").map_err(io::Error::other)?;
            Ok(0)
        }
    }

    let dir = temp_cas_dir("stream-interleaving");
    let mut writer = CasStore::open_with_chunk_size(&dir, 4).unwrap();
    let mut peer = CasStore::open_with_chunk_size(&dir, 4).unwrap();
    let bytes = b"data";
    let mut input = bytes.as_slice().chain(PeerAtEof(&mut peer));
    let options = StreamWriteOptions {
        max_bytes: 4,
        expected_bytes: Some(4),
        expected_sha256: Some(hash::sha256_bytes(bytes)),
    };
    let (manifest, seal) = writer.put_reader(&mut input, options).unwrap();
    let restarted = CasStore::open_with_chunk_size(&dir, 4).unwrap();
    let other = build_merkle_layout(b"peer").root;
    assert_eq!(restarted.obligations()[&seal].root, manifest.root);
    assert_eq!(restarted.get_verified(manifest.root).unwrap().1, bytes);
    assert_eq!(restarted.get_verified(other).unwrap().1, b"peer");
    let counts = restarted.ob_seal_conservation();
    assert_eq!(
        (
            counts.reserved,
            counts.committed,
            counts.aborted,
            counts.live
        ),
        (3, 2, 1, 0)
    );
}
