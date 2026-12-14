//! The shell driver interrupts this test executable at OS publication boundaries
//! and starts a fresh process for each read-only recovery observation.
#![forbid(unsafe_code)]
use fpline_core::{Digest, hash};
use fpline_object::{
    AnchorRetention, CHUNK_SIZE, CasError, CasStore, ObSealRecord, ObSealStatus, RawProvenance,
    build_merkle_layout,
};
use fpline_runtime::storage::{DurableFs, FlushMode, OsDurableFs, PersistFault};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, Write},
    path::Path,
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

const FILING: &[u8] = include_bytes!("../../../fixtures/cas/raw-filing.bin");
const OLD: &[u8] = include_bytes!("../../../fixtures/cas/retained-old-anchor");
const STAGED: &[u8] = include_bytes!("../../../fixtures/cas/staged-incomplete-root");

fn emit(key: &str, value: impl std::fmt::Display) {
    println!("\nBD024\t{key}\t{value}");
}

fn provenance() -> RawProvenance {
    RawProvenance {
        source_key: "fixture.synthetic".into(),
        parser_id: "fixture-csv".into(),
        parser_version: "1".into(),
        locator: "fixtures/cas/raw-filing.bin".into(),
        retrieved_at_utc: "2026-12-01T00:00:00Z".into(),
    }
}

// Every storage call goes to the production backend. Exit without running
// destructors after the named successful operation, before any caller can ack.
struct Interrupt {
    os: OsDurableFs,
    at: String,
    pending: Option<&'static str>,
}
impl Interrupt {
    fn boundary(&self, point: &str) {
        if let Some(part) = self.pending
            && self.at == format!("{part}.{point}")
        {
            emit("interrupted", &self.at);
            io::stdout().flush().unwrap();
            process::exit(86);
        }
    }
}
impl DurableFs for Interrupt {
    fn flush_mode(&self) -> FlushMode {
        self.os.flush_mode()
    }
    fn exists(&self, p: &Path) -> bool {
        self.os.exists(p)
    }
    fn path_present(&self, p: &Path) -> bool {
        self.os.path_present(p)
    }
    fn check_dir(&self, p: &Path) -> Result<(), PersistFault> {
        self.os.check_dir(p)
    }
    fn read_bytes(&self, p: &Path) -> Result<Vec<u8>, PersistFault> {
        self.os.read_bytes(p)
    }
    fn read_bytes_bounded(&self, p: &Path, n: usize) -> Result<Vec<u8>, PersistFault> {
        self.os.read_bytes_bounded(p, n)
    }
    fn write_temp(&mut self, p: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        self.os.write_temp(p, bytes)
    }
    fn write_temp_exclusive(
        &mut self,
        p: &Path,
        bytes: &[u8],
    ) -> Result<Option<usize>, PersistFault> {
        let result = self.os.write_temp_exclusive(p, bytes)?;
        if result == Some(bytes.len()) {
            self.pending = Some(
                match p.parent().unwrap().file_name().unwrap().to_str().unwrap() {
                    "chunks" => "chunk",
                    "roots" => "root",
                    "journal" => match ObSealRecord::decode_frame(bytes).unwrap().status {
                        ObSealStatus::Live => "reserve",
                        ObSealStatus::Committed => "commit",
                        ObSealStatus::Aborted => panic!("unexpected abort during publication"),
                    },
                    other => panic!("unexpected CAS directory {other}"),
                },
            );
            self.boundary("written");
        }
        Ok(result)
    }
    fn flush_file(&mut self, p: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        // The durable publisher has checked the complete staged bytes before this call.
        self.boundary("verified");
        self.os.flush_file(p, mode)?;
        self.boundary("flushed");
        Ok(())
    }
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        self.os.rename(from, to)?;
        self.boundary("published");
        Ok(())
    }
    fn link_exclusive(&mut self, from: &Path, to: &Path) -> Result<bool, PersistFault> {
        let linked = self.os.link_exclusive(from, to)?;
        if linked {
            self.boundary("published");
        }
        Ok(linked)
    }
    fn flush_dir(&mut self, p: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        self.os.flush_dir(p, mode)?;
        self.boundary("directory_flushed");
        self.pending = None;
        Ok(())
    }
    fn remove_file(&mut self, p: &Path) -> Result<(), PersistFault> {
        self.os.remove_file(p)
    }
}

fn listing(digests: &BTreeSet<Digest>) -> String {
    digests
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn report_layout(name: &str, bytes: &[u8]) {
    let m = build_merkle_layout(bytes);
    let chunks = m
        .chunks
        .iter()
        .map(|c| c.digest.to_string())
        .collect::<Vec<_>>()
        .join(",");
    emit(
        name,
        format!(
            "{}:{}:{}:{}:{chunks}",
            m.total_bytes,
            m.levels,
            m.root,
            m.raw_sha256_hex()
        ),
    );
}

fn inspect(store: &CasStore) {
    let m = build_merkle_layout(FILING);
    let chunk = m.chunks[0].digest;
    let accounting = store.ob_seal_conservation();
    assert!(accounting.holds());
    assert_eq!(accounting.aborted, 0);
    emit("live", accounting.live);
    emit("committed", accounting.committed);
    if store.has_chunk(chunk) {
        let data = fs::read(store.chunk_path(chunk)).unwrap();
        assert_eq!(data, FILING);
        emit("chunk", hash::hash(&data));
        emit(
            "sha256",
            fpline_object::merkle::bytes_to_hex(&hash::sha256_bytes(&data)),
        );
    }
    if store.has_root(m.root) {
        let (record, bytes) = store.get_verified(m.root).unwrap();
        assert_eq!(bytes, FILING);
        assert_eq!(record.raw_sha256, hash::sha256_bytes(FILING));
        assert_eq!(record.provenance, Some(provenance()));
        emit("root", record.root);
    } else {
        assert!(matches!(
            store.get_verified(m.root),
            Err(CasError::MissingRoot { .. })
        ));
        assert_eq!(accounting.committed, 0);
    }
}

fn collect(path: &Path) {
    fs::create_dir(path).unwrap();
    let mut store = CasStore::open(path).unwrap();
    let old = store.put_bytes(OLD).unwrap().0;
    let current = store.put_raw_object(FILING, provenance()).unwrap();
    let orphan = store.put_bytes(b"BD-024 unreachable").unwrap().0;
    let (staged, id) = store
        .stage_bytes_with_fs(&mut OsDurableFs::new(), STAGED, None)
        .unwrap();
    let anchors = [
        AnchorRetention {
            anchor_id: "old".into(),
            roots: BTreeSet::from([old.root]),
        },
        AnchorRetention {
            anchor_id: "current".into(),
            roots: BTreeSet::from([current.root]),
        },
    ];
    drop(store);
    let mut store = CasStore::open(path).unwrap();
    assert_eq!(
        store.verify_collectable(old.root, &anchors),
        Err(CasError::AnchorProtected {
            root: old.root,
            anchor_id: "old".into()
        })
    );
    assert_eq!(
        store.verify_collectable(staged.root, &anchors),
        Err(CasError::SealProtected {
            root: staged.root,
            obligation_id: id.clone()
        })
    );
    assert!(!store.has_root(staged.root));
    let first = store.gc_by_reachability(&anchors).unwrap();
    assert_eq!(first.collected_roots, BTreeSet::from([orphan.root]));
    assert_eq!(
        first.collected_chunks,
        BTreeSet::from([orphan.chunks[0].digest])
    );
    assert_eq!(
        fs::read(store.chunk_path(staged.chunks[0].digest)).unwrap(),
        STAGED
    );
    store.abort_seal(&id).unwrap();
    assert!(matches!(
        store.abort_seal(&id),
        Err(CasError::ObligationAlreadyResolved {
            status: ObSealStatus::Aborted,
            ..
        })
    ));
    let second = store.gc_by_reachability(&anchors).unwrap();
    assert_eq!(
        second.collected_chunks,
        BTreeSet::from([staged.chunks[0].digest])
    );
    assert!(second.collected_roots.is_empty());
    drop(store);
    let mut restarted = CasStore::open(path).unwrap();
    let replay = restarted.gc_by_reachability(&anchors).unwrap();
    assert_eq!(replay.reachability_digest, second.reachability_digest);
    assert!(replay.collected_chunks.is_empty() && replay.collected_roots.is_empty());
    assert_eq!(restarted.get_verified(old.root).unwrap().1, OLD);
    assert_eq!(restarted.get_verified(current.root).unwrap().1, FILING);
    assert_eq!(restarted.obligations()[&id].status, ObSealStatus::Aborted);
    for (label, report) in [("live", first), ("aborted", second), ("replay", replay)] {
        emit(&format!("{label}.roots"), listing(&report.retained_roots));
        emit(&format!("{label}.chunks"), listing(&report.retained_chunks));
        emit(
            &format!("{label}.collected_roots"),
            listing(&report.collected_roots),
        );
        emit(
            &format!("{label}.collected_chunks"),
            listing(&report.collected_chunks),
        );
        emit(&format!("{label}.digest"), report.reachability_digest);
    }
}

#[test]
#[ignore = "invoked at each boundary by the Cargo BD-024 driver"]
fn cas_probe() {
    let op = env::var("FPLINE_CAS_OPERATION").unwrap();
    let dir = env::var_os("FPLINE_CAS_CASE_DIR").unwrap();
    let path = Path::new(&dir);
    match op.as_str() {
        "vectors" => {
            report_layout("empty", &[]);
            let mut data = vec![0x5a; CHUNK_SIZE];
            report_layout("exact", &data);
            data.push(0x99);
            report_layout("plus_one", &data);
            let full: Vec<u8> = (0_u8..17)
                .flat_map(|v| std::iter::repeat_n(v, CHUNK_SIZE))
                .collect();
            report_layout("seventeen", &full);
            report_layout("raw-filing.bin", FILING);
            report_layout("retained-old-anchor", OLD);
            report_layout("staged-incomplete-root", STAGED);
        }
        "inspect" => CasStore::inspect_existing(path, inspect).unwrap(),
        "gc" => collect(path),
        "ack" => {
            fs::create_dir(path).unwrap();
            let receipt = CasStore::open(path)
                .unwrap()
                .put_raw_object(FILING, provenance())
                .unwrap();
            emit("root", receipt.root);
            emit("sha256", receipt.raw_sha256_hex());
        }
        _ => {
            fs::create_dir(path).unwrap();
            let mut fs = Interrupt {
                os: OsDurableFs::new(),
                at: op,
                pending: None,
            };
            CasStore::open(path)
                .unwrap()
                .put_bytes_with_fs(&mut fs, FILING, Some(provenance()))
                .unwrap();
            panic!("requested interruption boundary never reached")
        }
    }
}

#[test]
fn cas_root_last_replay_and_collection() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let log = env::temp_dir().join(format!("bd-024-{}-{stamp}.ndjson", process::id()));
    let result = Command::new("bash")
        .arg(root.join("tests/e2e/bd-024-cas-root-last.sh"))
        .env("FPLINE_CAS_TEST_BIN", env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}: {}\n{}",
        log.display(),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    io::stdout().write_all(&result.stdout).unwrap();
}
