//! BD-024: complete source verification with bounded reads and no unverified output.
#![forbid(unsafe_code)]

use std::cell::Cell;
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_object::cas::{CasError, CasManifest, CasStore, MAX_MANIFEST_BYTES};
use fpline_object::merkle::{CHUNK_SIZE, bytes_to_hex};
use fpline_runtime::storage::{DurableFs, FlushMode, OsDurableFs, PersistFault};

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

fn temp_cas_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "fpline-cas-stream-{tag}-{}-{}",
        std::process::id(), NEXT_DIR.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&path).expect("create unique test directory");
    path
}

fn source_bytes() -> Vec<u8> {
    (0..1024).map(|index| (index % 251) as u8).collect()
}

#[test]
fn streamed_reads_match_independent_source_digest_across_chunk_and_block_boundaries() {
    let dir = temp_cas_dir("roundtrip");
    // 65-byte CAS chunks intentionally straddle SHA-256's 64-byte blocks.
    let mut store = CasStore::open_with_chunk_size(&dir, 65).expect("open");
    let payload = source_bytes();
    let (manifest, _) = store.put_bytes(&payload).expect("put");
    assert_eq!(manifest.chunks.len(), 16);
    assert_eq!(
        bytes_to_hex(&manifest.raw_sha256),
        "2bce1ba628720664be4b9fdd77aae0678e5f0f3f02fc6ff641ec879094f6a404"
    ); // Independent Python hashlib vector, also pinned in fpline-core.
    assert_eq!(store.verify_object(manifest.root).expect("verify without collecting"), manifest);

    for buffer_size in [1, 7, 64, 70, 1025] {
        let mut reader = store.open_verified(manifest.root).expect("open verified");
        assert_eq!(reader.manifest(), &manifest);
        assert_eq!(reader.remaining_bytes(), 1024);
        assert_eq!(reader.read(&mut []).expect("empty read"), 0);
        assert_eq!(reader.remaining_bytes(), 1024);
        let mut buffer = vec![0; buffer_size];
        let mut recovered = Vec::new();
        loop {
            let count = reader.read(&mut buffer).expect("read verified chunk");
            if count == 0 {
                break;
            }
            assert!(count <= 65);
            recovered.extend_from_slice(&buffer[..count]);
            assert_eq!(reader.remaining_bytes(), 1024 - recovered.len() as u64);
        }
        assert_eq!(recovered, payload);
        assert_eq!(reader.remaining_bytes(), 0);
        assert_eq!(reader.read(&mut buffer).expect("stable EOF"), 0);
    }
    assert_eq!(store.get_verified(manifest.root).expect("legacy API").1, payload);
}

#[test]
fn empty_object_is_verified_before_its_eof() {
    let dir = temp_cas_dir("empty");
    let mut store = CasStore::open(&dir).expect("open");
    let (manifest, _) = store.put_bytes(&[]).expect("put empty");
    let mut reader = store.open_verified(manifest.root).expect("open verified empty");
    assert_eq!(reader.remaining_bytes(), 0);
    assert_eq!(reader.manifest().chunks.len(), 1);
    let mut output = [0xA5; 8];
    assert_eq!(reader.read(&mut output).expect("empty EOF"), 0);
    assert_eq!(output, [0xA5; 8]);
    assert_eq!(reader.read(&mut output).expect("stable EOF"), 0);
}

#[test]
fn wrong_raw_sha_and_late_chunk_corruption_refuse_before_a_reader_is_exposed() {
    for damage in ["raw_sha", "last_chunk"] {
        let dir = temp_cas_dir(damage);
        let mut store = CasStore::open_with_chunk_size(&dir, 65).expect("open");
        let (mut manifest, _) = store.put_bytes(&source_bytes()).expect("put");
        if damage == "raw_sha" {
            manifest.raw_sha256[0] ^= 1;
            // A valid frame checksum and BLAKE3 Merkle root do not authenticate
            // the separate source hash: the full payload must still be hashed.
            fs::write(store.root_path(manifest.root), manifest.encode_frame().unwrap())
                .expect("inject false source digest");
            assert!(matches!(store.open_verified(manifest.root), Err(CasError::RawSha256Mismatch { .. })));
        } else {
            let chunk = manifest.chunks.last().unwrap();
            let path = store.chunk_path(chunk.digest);
            let mut bytes = fs::read(&path).expect("read last chunk");
            bytes[0] ^= 1;
            fs::write(path, bytes).expect("inject last-chunk corruption");
            assert!(matches!(store.open_verified(manifest.root), Err(CasError::ChunkDigestMismatch { .. })));
        }
    }
}

#[test]
fn corruption_after_open_cannot_emit_bad_bytes_or_become_a_clean_eof() {
    let dir = temp_cas_dir("post-open-corruption");
    let mut store = CasStore::open_with_chunk_size(&dir, 65).expect("open");
    let payload = source_bytes();
    let (manifest, _) = store.put_bytes(&payload).expect("put");
    let mut reader = store.open_verified(manifest.root).expect("initial verification");
    let mut first = [0; 65];
    reader.read_exact(&mut first).expect("first chunk");
    assert_eq!(first.as_slice(), &payload[..65]);

    let path = store.chunk_path(manifest.chunks[1].digest);
    let original = fs::read(&path).expect("original chunk");
    let mut changed = original.clone();
    changed[0] ^= 1;
    fs::write(&path, changed).expect("corrupt unread chunk after verification");
    let mut output = [0xE7; 128];
    let error = reader.read(&mut output).expect_err("reverification refuses corruption");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(output, [0xE7; 128]);
    assert_eq!(reader.remaining_bytes(), 1024 - 65);

    fs::write(&path, original).expect("restore for independent reopen");
    assert!(reader.read(&mut output).is_err(), "a failed stream stays failed");
    assert_eq!(output, [0xE7; 128]);
    let mut reopened = store.open_verified(manifest.root).expect("fresh complete verification");
    let mut recovered = Vec::new();
    reopened.read_to_end(&mut recovered).expect("fresh verified stream");
    assert_eq!(recovered, payload);
}

#[test]
fn oversized_on_disk_chunks_roots_and_journals_refuse_bounded_reads() {
    let dir = temp_cas_dir("oversized-chunk");
    let mut store = CasStore::open_with_chunk_size(&dir, 65).expect("open");
    let (manifest, _) = store.put_bytes(&source_bytes()).expect("put");
    let path = store.chunk_path(manifest.chunks[0].digest);
    OpenOptions::new().write(true).open(&path).unwrap()
        .set_len((64 * CHUNK_SIZE) as u64).expect("sparse oversized chunk");
    assert!(matches!(store.verify_object(manifest.root), Err(CasError::Persist(PersistFault::VerificationFailed { .. }))));

    for file_kind in ["root", "journal"] {
        let dir = temp_cas_dir(file_kind);
        let mut store = CasStore::open(&dir).expect("open");
        let (manifest, obligation) = store.put_bytes(b"abc").expect("put");
        let path = if file_kind == "root" {
            store.root_path(manifest.root)
        } else {
            dir.join("journal").join(format!("{obligation}.obseal"))
        };
        OpenOptions::new().write(true).open(path).unwrap()
            .set_len((2 * MAX_MANIFEST_BYTES) as u64).expect("sparse oversized manifest");
        assert!(matches!(CasStore::open(&dir), Err(CasError::Persist(PersistFault::VerificationFailed { .. }))));
        if file_kind == "root" {
            assert!(matches!(store.open_verified(manifest.root), Err(CasError::Persist(PersistFault::VerificationFailed { .. }))));
        }
    }
}

#[test]
fn manifest_cannot_raise_the_chunk_memory_bound() {
    let dir = temp_cas_dir("chunk-limit");
    let mut store = CasStore::open(&dir).expect("open");
    let (mut manifest, _) = store.put_bytes(b"abc").expect("put");
    manifest.chunks[0].byte_len = CHUNK_SIZE as u32 + 1;
    assert!(matches!(
        CasManifest::decode_frame(&manifest.encode_frame().unwrap()).map_err(CasError::from),
        Err(CasError::Codec(fpline_formats::CodecError::InvalidField("chunk.byte_len")))
    ));
    assert!(CasStore::open_with_chunk_size(&dir, CHUNK_SIZE + 1).is_err());
}

/// Instrument real OS reads without replacing the production storage behavior.
#[derive(Default)]
struct ObservedFs {
    os: OsDurableFs,
    chunk_reads: Cell<usize>,
    largest_chunk_bound: Cell<usize>,
}

impl DurableFs for ObservedFs {
    fn flush_mode(&self) -> FlushMode { self.os.flush_mode() }
    fn exists(&self, path: &Path) -> bool { self.os.exists(path) }
    fn read_bytes(&self, _: &Path) -> Result<Vec<u8>, PersistFault> {
        panic!("CAS verification must use the bounded read API");
    }
    fn read_bytes_bounded(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, PersistFault> {
        if path.extension().is_some_and(|extension| extension == "chunk") {
            self.chunk_reads.set(self.chunk_reads.get() + 1);
            self.largest_chunk_bound.set(self.largest_chunk_bound.get().max(max_bytes));
        }
        self.os.read_bytes_bounded(path, max_bytes)
    }
    fn write_temp(&mut self, path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        self.os.write_temp(path, bytes)
    }
    fn flush_file(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        self.os.flush_file(path, mode)
    }
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        self.os.rename(from, to)
    }
    fn flush_dir(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        self.os.flush_dir(path, mode)
    }
    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        self.os.remove_file(path)
    }
}

#[test]
fn both_reader_passes_use_bounded_real_file_reads() {
    let dir = temp_cas_dir("bounded-io");
    let mut store = CasStore::open_with_chunk_size(&dir, 65).expect("open");
    let payload = source_bytes();
    let (manifest, _) = store.put_bytes(&payload).expect("put");
    let observed = ObservedFs::default();
    let mut reader = store.open_verified_with_fs(&observed, manifest.root).expect("open");
    assert_eq!(observed.chunk_reads.get(), manifest.chunks.len());
    let mut recovered = Vec::new();
    reader.read_to_end(&mut recovered).expect("read entire verified object");
    assert_eq!(recovered, payload);
    assert_eq!(observed.chunk_reads.get(), 2 * manifest.chunks.len());
    assert_eq!(observed.largest_chunk_bound.get(), 65);
}
