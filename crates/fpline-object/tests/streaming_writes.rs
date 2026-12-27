//! Bounded input fixtures over the real CAS, OS filesystem and OB-SEAL journal.
//! Fault adapters delegate all successful storage operations to OsDurableFs.
#![forbid(unsafe_code)]
use std::{cell::Cell, collections::BTreeSet, fs::{self, File}, io::{self, Cursor, Read},
    path::{Path, PathBuf}, rc::Rc, sync::atomic::{AtomicU64, Ordering}};
use fpline_core::{Digest, hash};
use fpline_object::{CasError, CasManifest, CasStore, ObSealRecord, ObSealStatus, RawProvenance,
    StreamWriteOptions, CHUNK_SIZE, build_merkle_layout_with_chunk_size};
use fpline_runtime::storage::{DurableFs, FlushMode, OsDurableFs, PersistFault};

fn directory(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("fpline-stream-write-{label}-{}-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir(&dir).unwrap(); dir
}
fn payload(size: usize) -> Vec<u8> { (0..size).map(|n| (n % 251) as u8).collect() }
fn pinned(bytes: &[u8]) -> StreamWriteOptions {
    StreamWriteOptions { max_bytes: bytes.len() as u64, expected_bytes: Some(bytes.len() as u64),
        expected_sha256: Some(hash::sha256_bytes(bytes)) }
}
struct Fragmented<R> {
    source: R, piece: usize, calls: usize, largest_buffer: usize, eof: Rc<Cell<bool>>,
}
impl<R: Read> Read for Fragmented<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.calls += 1; self.largest_buffer = self.largest_buffer.max(out.len());
        if self.calls.is_multiple_of(3) { return Err(io::ErrorKind::Interrupted.into()); }
        let limit = out.len().min(self.piece);
        let read = self.source.read(&mut out[..limit])?;
        if read == 0 { self.eof.set(true); }
        Ok(read)
    }
}
struct BrokenInput<R> { source: R, remaining: usize }
impl<R: Read> Read for BrokenInput<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 { return Err(io::Error::other("injected source read failure")); }
        let limit = out.len().min(self.remaining);
        let read = self.source.read(&mut out[..limit])?;
        self.remaining -= read; Ok(read)
    }
}

#[test]
fn short_and_interrupted_reads_keep_byte_slice_identities_at_merkle_boundaries() {
    for size in [0, 65, 66, 17 * 65] {
        let bytes = payload(size);
        let mut byte_store = CasStore::open_with_chunk_size(directory("bytes"), 65).unwrap();
        let expected = byte_store.put_bytes(&bytes).unwrap().0;
        let mut stream_store = CasStore::open_with_chunk_size(directory("stream"), 65).unwrap();
        let mut input = Fragmented { source: Cursor::new(&bytes), piece: 7, calls: 0, largest_buffer: 0,
            eof: Rc::new(Cell::new(false)) };
        let (actual, id) = stream_store.put_reader(&mut input, pinned(&bytes)).unwrap();
        assert_eq!(actual, expected);
        assert!(input.eof.get()); assert!(input.largest_buffer <= 65);
        assert_eq!(stream_store.get_verified(actual.root).unwrap().1, bytes);
        assert_eq!(stream_store.obligations()[&id].status, ObSealStatus::Committed);
        let seals = stream_store.ob_seal_conservation();
        assert!(seals.holds()); assert_eq!(seals.live, 0); assert_eq!(seals.committed, 1);
        assert_eq!(seals.aborted, actual.chunks.len());
        if size == 17 * 65 { assert_eq!(actual.levels, 3); }
    }
}

#[test]
fn independent_sha_pin_and_unknown_length_are_verified_before_publication() {
    let bytes = payload(1024);
    let independent = *Digest::parse_hex(
        "2bce1ba628720664be4b9fdd77aae0678e5f0f3f02fc6ff641ec879094f6a404",
    ).unwrap().as_bytes(); // Independent hashlib vector also used by core/CAS read tests.
    let mut store = CasStore::open_with_chunk_size(directory("sha"), 65).unwrap();
    let (manifest, _) = store.put_reader(&mut Cursor::new(&bytes), StreamWriteOptions {
        max_bytes: 2000, expected_bytes: None, expected_sha256: Some(independent),
    }).unwrap();
    assert_eq!(manifest.raw_sha256, independent); assert_eq!(manifest.total_bytes, 1024);
    assert_eq!(store.verify_object(manifest.root).unwrap(), manifest);
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Fail { Never, ChunkFlush, AbortWrite, RootRename, CommitWrite }
struct ObservedFs {
    os: OsDurableFs, fault: Fail, fired: bool, chunk_bound: usize,
    largest_chunk_read: Cell<usize>, eof: Option<Rc<Cell<bool>>>,
}
impl ObservedFs {
    fn new(fault: Fail, chunk_bound: usize) -> Self {
        Self { os: OsDurableFs::new(), fault, fired: false, chunk_bound,
            largest_chunk_read: Cell::new(0), eof: None }
    }
    fn should_fail(&mut self, fault: Fail) -> bool {
        if !self.fired && self.fault == fault { self.fired = true; true } else { false }
    }
}
impl DurableFs for ObservedFs {
    fn flush_mode(&self) -> FlushMode { self.os.flush_mode() }
    fn exists(&self, path: &Path) -> bool { self.os.exists(path) }
    fn read_bytes(&self, _path: &Path) -> Result<Vec<u8>, PersistFault> {
        panic!("streaming publication must use bounded reads")
    }
    fn read_bytes_bounded(&self, path: &Path, max: usize) -> Result<Vec<u8>, PersistFault> {
        if path.file_name().unwrap().to_string_lossy().contains(".chunk") {
            assert!(max <= self.chunk_bound);
            self.largest_chunk_read.set(self.largest_chunk_read.get().max(max));
        }
        self.os.read_bytes_bounded(path, max)
    }
    fn write_temp(&mut self, path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        if let Ok(record) = ObSealRecord::decode_frame(bytes) {
            let failure = match record.status { ObSealStatus::Aborted => Fail::AbortWrite,
                ObSealStatus::Committed => Fail::CommitWrite, ObSealStatus::Live => Fail::Never };
            if failure != Fail::Never && self.should_fail(failure) {
                return Err(PersistFault::OutOfSpace { detail: "injected journal publication fault".into() });
            }
        }
        self.os.write_temp(path, bytes)
    }
    fn flush_file(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        if path.file_name().unwrap().to_string_lossy().contains(".chunk.staging.")
            && self.should_fail(Fail::ChunkFlush) {
            return Err(PersistFault::FileFlushFailed { detail: "injected chunk flush fault".into() });
        }
        self.os.flush_file(path, mode)
    }
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        if to.extension().is_some_and(|ext| ext == "root") {
            if self.should_fail(Fail::RootRename) {
                return Err(PersistFault::RenameFailed { detail: "injected root publication fault".into() });
            }
            if let Some(eof) = &self.eof { assert!(eof.get(), "root publication preceded input EOF"); }
            let manifest = CasManifest::decode_frame(&self.os.read_bytes(from)?).unwrap();
            let chunk_dir = to.parent().unwrap().parent().unwrap().join("chunks");
            let mut sha = hash::Sha256Hasher::new();
            for chunk in &manifest.chunks {
                let path = chunk_dir.join(format!("{}.chunk", chunk.digest));
                let bytes = self.os.read_bytes_bounded(&path, chunk.byte_len as usize)?;
                assert_eq!(bytes.len(), chunk.byte_len as usize);
                assert_eq!(hash::hash(&bytes), chunk.digest);
                sha.update(&bytes).unwrap();
            }
            assert_eq!(sha.finalize(), manifest.raw_sha256, "root names an incomplete payload");
        }
        self.os.rename(from, to)
    }
    fn flush_dir(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> { self.os.flush_dir(path, mode) }
    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> { self.os.remove_file(path) }
}

#[test]
fn real_file_larger_than_four_mib_uses_bounded_io_and_publishes_root_after_eof() {
    let dir = directory("file");
    let input_path = dir.join("input.bin");
    let bytes = payload(CHUNK_SIZE + 1); fs::write(&input_path, &bytes).unwrap();
    let eof = Rc::new(Cell::new(false));
    let mut input = Fragmented { source: File::open(input_path).unwrap(), piece: 65_537,
        calls: 0, largest_buffer: 0, eof: eof.clone() };
    let mut observed = ObservedFs::new(Fail::Never, CHUNK_SIZE); observed.eof = Some(eof);
    let mut store = CasStore::open(dir.join("cas")).unwrap();
    let (manifest, _) = store.put_reader_with_fs(&mut observed, &mut input, pinned(&bytes), None).unwrap();
    assert_eq!(manifest.chunks.len(), 2);
    assert_eq!(manifest.chunks[0].byte_len as usize, CHUNK_SIZE);
    assert_eq!(manifest.chunks[1].byte_len, 1);
    assert_eq!(input.largest_buffer, CHUNK_SIZE);
    assert_eq!(observed.largest_chunk_read.get(), CHUNK_SIZE);
    assert_eq!(store.get_verified(manifest.root).unwrap().1, bytes);
}

#[test]
fn healthy_read_rejection_aborts_only_new_obligations_and_preserves_existing_objects() {
    let dir = directory("reader-error"); let bytes = payload(150);
    let mut store = CasStore::open_with_chunk_size(&dir, 64).unwrap();
    let mut os = OsDurableFs::new();
    let (older, protected) = store.stage_bytes_with_fs(&mut os, &bytes[..64], None).unwrap();
    let published = store.put_bytes(b"an existing immutable archive").unwrap().0;
    let existing_ids: BTreeSet<_> = store.obligations().keys().cloned().collect();
    let mut reader = BrokenInput { source: Cursor::new(&bytes), remaining: 80 };
    assert!(matches!(store.put_reader(&mut reader, pinned(&bytes)), Err(CasError::Io { .. })));
    assert_eq!(store.obligations()[&protected].status, ObSealStatus::Live);
    let created: Vec<_> = store.obligations().iter().filter(|(id, _)| !existing_ids.contains(*id)).collect();
    assert_eq!(created.len(), 1);
    assert!(created.iter().all(|(_, record)| record.status == ObSealStatus::Aborted));
    assert!(store.has_chunk(older.chunks[0].digest));
    assert_eq!(store.published_roots(), &BTreeSet::from([published.root]));
    assert_eq!(store.get_verified(published.root).unwrap().1, b"an existing immutable archive");
    drop(store);
    let recovered = CasStore::open_with_chunk_size(&dir, 64).unwrap();
    assert_eq!(recovered.obligations()[&protected].status, ObSealStatus::Live);
    assert_eq!(recovered.published_roots(), &BTreeSet::from([published.root]));
    assert!(recovered.ob_seal_conservation().holds());
}

#[test]
fn length_limit_and_digest_rejections_never_publish_a_prefix_root() {
    let bytes = payload(150);
    for fault in ["short", "long", "limit", "sha"] {
        let dir = directory(fault); let mut store = CasStore::open_with_chunk_size(&dir, 64).unwrap();
        let mut options = pinned(&bytes);
        match fault {
            "short" => { options.expected_bytes = Some(151); options.max_bytes = 151; }
            "long" => options.expected_bytes = Some(149),
            "limit" => { options.expected_bytes = None; options.max_bytes = 64; }
            "sha" => options.expected_sha256 = Some([0; 32]),
            _ => unreachable!(),
        }
        let error = store.put_reader(&mut Cursor::new(&bytes), options).unwrap_err();
        assert!(match fault { "short" | "long" => matches!(error, CasError::StreamLengthMismatch { .. }),
            "limit" => matches!(error, CasError::StreamLimitExceeded { .. }),
            "sha" => matches!(error, CasError::RawSha256Mismatch { .. }), _ => false });
        assert!(store.published_roots().is_empty());
        assert_eq!(store.ob_seal_conservation().live, 0);
        assert!(store.obligations().values().all(|record| record.status == ObSealStatus::Aborted));
        drop(store);
        let recovered = CasStore::open_with_chunk_size(&dir, 64).unwrap();
        assert!(recovered.published_roots().is_empty()); assert_eq!(recovered.ob_seal_conservation().live, 0);
    }
}

#[test]
fn impossible_options_refuse_before_reading_or_creating_obligations() {
    struct Unread;
    impl Read for Unread { fn read(&mut self, _: &mut [u8]) -> io::Result<usize> { panic!("invalid options must not read") } }
    let mut store = CasStore::open(directory("options")).unwrap();
    for options in [StreamWriteOptions { max_bytes: u64::MAX, expected_bytes: None, expected_sha256: None },
        StreamWriteOptions { max_bytes: 1, expected_bytes: Some(2), expected_sha256: None }] {
        assert!(store.put_reader(&mut Unread, options).is_err());
        assert!(store.obligations().is_empty()); assert!(store.published_roots().is_empty());
    }
}

#[test]
fn staged_stream_survives_reopen_and_gc_then_uses_the_existing_commit_path() {
    let dir = directory("stage"); let bytes = payload(150);
    let mut store = CasStore::open_with_chunk_size(&dir, 64).unwrap();
    let (manifest, id) = store.stage_reader_with_fs(&mut OsDurableFs::new(), &mut Cursor::new(&bytes), pinned(&bytes), None).unwrap();
    assert!(!store.has_root(manifest.root));
    assert_eq!(store.ob_seal_conservation().live, 1);
    assert_eq!(store.ob_seal_conservation().aborted, manifest.chunks.len());
    drop(store);
    let mut recovered = CasStore::open_with_chunk_size(&dir, 64).unwrap();
    let gc = recovered.gc_by_reachability(&[]).unwrap();
    assert!(gc.collected_chunks.is_empty());
    for chunk in &manifest.chunks { assert!(gc.retained_chunks.contains(&chunk.digest)); }
    recovered.commit_root_with_fs(&mut OsDurableFs::new(), &manifest, &id).unwrap();
    assert_eq!(recovered.verify_object(manifest.root).unwrap(), manifest);
    assert_eq!(recovered.ob_seal_conservation().live, 0);
}

#[test]
fn chunk_or_cleanup_storage_fault_keeps_recoverable_live_obligations() {
    let bytes = payload(150);
    for failure in [Fail::ChunkFlush, Fail::AbortWrite] {
        let dir = directory("fault"); let mut store = CasStore::open_with_chunk_size(&dir, 64).unwrap();
        let mut os = ObservedFs::new(failure, 64);
        let error = if failure == Fail::AbortWrite {
            store.put_reader_with_fs(&mut os, &mut BrokenInput { source: Cursor::new(&bytes), remaining: 80 }, pinned(&bytes), None)
        } else { store.put_reader_with_fs(&mut os, &mut Cursor::new(&bytes), pinned(&bytes), None) }.unwrap_err();
        assert!(matches!(error, CasError::Persist(_))); assert!(os.fired);
        assert!(store.published_roots().is_empty());
        drop(store); drop(os);
        let mut recovered = CasStore::open_with_chunk_size(&dir, 64).unwrap();
        assert_eq!(recovered.ob_seal_conservation().live, 1);
        let live: Vec<_> = recovered.obligations().values().filter(|record| record.status == ObSealStatus::Live)
            .map(|record| record.obligation_id.clone()).collect();
        for id in live { recovered.abort_seal(&id).unwrap(); }
        assert_eq!(recovered.ob_seal_conservation().live, 0);
        assert!(recovered.published_roots().is_empty());
    }
}

#[test]
fn whole_object_obligation_protects_chunks_when_child_handoff_is_interrupted() {
    let dir = directory("handoff"); let bytes = payload(150);
    let mut store = CasStore::open_with_chunk_size(&dir, 64).unwrap();
    let mut os = ObservedFs::new(Fail::AbortWrite, 64);
    assert!(matches!(store.put_reader_with_fs(&mut os, &mut Cursor::new(&bytes), pinned(&bytes), None),
        Err(CasError::Persist(_))));
    assert!(os.fired); assert!(store.published_roots().is_empty());
    drop(store); drop(os);
    let mut recovered = CasStore::open_with_chunk_size(&dir, 64).unwrap();
    let layout = build_merkle_layout_with_chunk_size(&bytes, 64);
    let manifest = CasManifest { root: layout.root, total_bytes: layout.total_bytes, levels: layout.levels,
        raw_sha256: layout.raw_sha256, chunks: layout.chunks, provenance: None };
    assert_eq!(recovered.ob_seal_conservation().live, manifest.chunks.len() + 1);
    let whole = recovered.obligations().values().find(|record| record.root == manifest.root)
        .unwrap().obligation_id.clone();
    let child_ids: Vec<_> = recovered.obligations().keys().filter(|id| **id != whole).cloned().collect();
    for id in child_ids { recovered.abort_seal(&id).unwrap(); }
    let gc = recovered.gc_by_reachability(&[]).unwrap();
    assert!(gc.collected_chunks.is_empty());
    for chunk in &manifest.chunks { assert!(gc.retained_chunks.contains(&chunk.digest)); }
    recovered.commit_root_with_fs(&mut OsDurableFs::new(), &manifest, &whole).unwrap();
    assert_eq!(recovered.get_verified(manifest.root).unwrap().1, bytes);
    assert_eq!(recovered.ob_seal_conservation().live, 0);
}

#[test]
fn final_publication_faults_keep_complete_evidence_for_existing_recovery() {
    let bytes = payload(150);
    for failure in [Fail::RootRename, Fail::CommitWrite] {
        let dir = directory("final-fault"); let mut store = CasStore::open_with_chunk_size(&dir, 64).unwrap();
        let mut os = ObservedFs::new(failure, 64);
        assert!(matches!(store.put_reader_with_fs(&mut os, &mut Cursor::new(&bytes), pinned(&bytes), None), Err(CasError::Persist(_))));
        assert!(os.fired); drop(store); drop(os);
        let mut recovered = CasStore::open_with_chunk_size(&dir, 64).unwrap();
        assert_eq!(recovered.ob_seal_conservation().live, 1);
        let layout = build_merkle_layout_with_chunk_size(&bytes, 64);
        let manifest = CasManifest { root: layout.root, total_bytes: layout.total_bytes, levels: layout.levels,
            raw_sha256: layout.raw_sha256, chunks: layout.chunks, provenance: None };
        if failure == Fail::RootRename { assert!(!recovered.has_root(manifest.root)); }
        else { assert_eq!(recovered.verify_object(manifest.root).unwrap(), manifest); }
        let id = recovered.obligations().values().find(|record| record.status == ObSealStatus::Live).unwrap().obligation_id.clone();
        recovered.commit_root_with_fs(&mut OsDurableFs::new(), &manifest, &id).unwrap();
        assert_eq!(recovered.get_verified(manifest.root).unwrap().1, bytes);
        assert_eq!(recovered.ob_seal_conservation().live, 0);
    }
}

#[test]
fn raw_reader_keeps_provenance_and_preserves_identical_existing_files() {
    let dir = directory("raw"); let bytes = payload(150);
    let provenance = RawProvenance { source_key: "eia.bulk".into(), parser_id: "raw-archive".into(),
        parser_version: "1".into(), locator: "synthetic archive fixture".into(), retrieved_at_utc: "2026-12-06T00:00:00Z".into() };
    let mut store = CasStore::open_with_chunk_size(&dir, 64).unwrap();
    let original = store.put_raw_object(&bytes, provenance.clone()).unwrap();
    let root_path = store.root_path(original.root);
    let manifest = store.verify_object(original.root).unwrap();
    let chunk_path = store.chunk_path(manifest.chunks[0].digest);
    let before = [fs::metadata(&root_path).unwrap(), fs::metadata(&chunk_path).unwrap()];
    let streamed = store.put_raw_reader(&mut Cursor::new(&bytes), pinned(&bytes), provenance.clone()).unwrap();
    assert_eq!(streamed.root, original.root); assert_eq!(streamed.raw_sha256, original.raw_sha256);
    assert_eq!(streamed.provenance, provenance);
    assert_eq!(store.verify_object(streamed.root).unwrap(), manifest);
    let after = [fs::metadata(root_path).unwrap(), fs::metadata(chunk_path).unwrap()];
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before.modified().unwrap(), after.modified().unwrap());
        #[cfg(unix)] { use std::os::unix::fs::MetadataExt; assert_eq!(before.ino(), after.ino()); }
    }
}
