//! BD-023. Real ledger files, injected persistence boundaries, service verbs and daemon restart.
#![cfg(unix)]
#![forbid(unsafe_code)]

use fpline_core::{DeploymentId, Opid, WorldId, hash};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_ledger::{ContextId, DeltaRecord, LedgerError, LedgerStore};
use fpline_object::CasStore;
use fpline_runtime::storage::{DurabilityClass, DurableFs, FlushMode, OsDurableFs, PersistFault};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::Command;
use std::time::Instant as Clock;

const REG: ContextId = ContextId::CellReg;

fn time() -> TimeEvidence {
    TimeEvidence::new(
        TimeSource::Ntp,
        Instant::from_unix_seconds(1_700_000_000),
        Some(1),
    )
    .unwrap()
}

fn delta(id: &str) -> DeltaRecord {
    DeltaRecord {
        subject: id.into(),
        kind: "bd023".into(),
        lane: "public".into(),
        cas_root: None,
        refs: vec![],
        payload: id.as_bytes().to_vec(),
    }
}

fn append(store: &mut LedgerStore, ctx: ContextId, id: &str) {
    let receipt = store
        .append_batch(
            ctx,
            id,
            "writer",
            "test",
            hash::hash(b"stack"),
            DurabilityClass::Durable,
            vec![delta(id)],
            vec![],
            Some(time()),
        )
        .unwrap();
    assert_eq!(receipt.digest, store.head(ctx).digest);
    assert_eq!(
        receipt.backend_manifest_digest,
        store.backend_manifest_digest()
    );
}

// Inject at exactly one operation while retaining the real filesystem and
// production ordering, including a directory error *after* atomic rename.
struct FaultFs {
    os: OsDurableFs,
    fault: &'static str,
    renamed: bool,
}

impl DurableFs for FaultFs {
    fn flush_mode(&self) -> FlushMode {
        self.os.flush_mode()
    }
    fn check_dir(&self, dir: &Path) -> Result<(), PersistFault> {
        self.os.check_dir(dir)
    }
    fn exists(&self, path: &Path) -> bool {
        self.os.exists(path)
    }
    fn path_present(&self, path: &Path) -> bool {
        self.os.path_present(path)
    }
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
        self.os.read_bytes(path)
    }
    fn read_bytes_bounded(&self, path: &Path, n: usize) -> Result<Vec<u8>, PersistFault> {
        self.os.read_bytes_bounded(path, n)
    }
    fn write_temp(&mut self, path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        self.os.write_temp(path, bytes)
    }
    fn write_temp_exclusive(
        &mut self,
        path: &Path,
        bytes: &[u8],
    ) -> Result<Option<usize>, PersistFault> {
        let mut staged = bytes.to_vec();
        match self.fault {
            "lost" => staged.fill(0),
            "reordered" => staged.rotate_left(bytes.len() / 2),
            _ => return self.os.write_temp_exclusive(path, bytes),
        }
        assert_ne!(staged, bytes);
        self.os.write_temp_exclusive(path, &staged)
    }
    fn flush_file(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        if self.fault == "file_sync" {
            return Err(PersistFault::FileFlushFailed {
                detail: "injected file flush error".into(),
            });
        }
        self.os.flush_file(path, mode)
    }
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        self.os.rename(from, to)?;
        self.renamed = true;
        Ok(())
    }
    fn link_exclusive(&mut self, from: &Path, to: &Path) -> Result<bool, PersistFault> {
        self.os.link_exclusive(from, to)
    }
    fn flush_dir(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        if self.fault == "dir_sync" && self.renamed {
            return Err(PersistFault::DirFlushFailed {
                detail: "injected directory flush error".into(),
            });
        }
        self.os.flush_dir(path, mode)
    }
    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        self.os.remove_file(path)
    }
}

fn measure(step: &str, value: &str, bytes: &[u8], start: Clock) {
    println!(
        "BD023 {step} {value} {} {}",
        hash::hash(bytes).to_hex(),
        start.elapsed().as_micros()
    );
}

fn persistence_boundaries(root: &Path) {
    for fault in ["lost", "reordered", "file_sync", "dir_sync"] {
        let start = Clock::now();
        let dir = root.join(fault);
        let mut store = LedgerStore::open(&dir, "local-posix-fs").unwrap();
        append(&mut store, REG, "committed");
        let before = store.head(REG);
        let mut fs = FaultFs {
            os: OsDurableFs::new(),
            fault,
            renamed: false,
        };
        let err = store
            .append_batch_with_fs(
                &mut fs,
                REG,
                "attempt",
                "writer",
                "test",
                hash::hash(b"stack"),
                DurabilityClass::Durable,
                vec![delta("attempt")],
                vec![],
                Some(time()),
                None,
            )
            .unwrap_err();
        assert_eq!(err.exit_code(), 9);
        let LedgerError::PersistenceFault {
            cause,
            indeterminate_refusal,
            degraded_refusal,
            ..
        } = err
        else {
            panic!("expected persistence error")
        };
        assert_eq!(indeterminate_refusal.code.code(), 505);
        assert_eq!(degraded_refusal.code.code(), 542);
        assert!(matches!(
            (fault, cause),
            (
                "lost" | "reordered",
                PersistFault::VerificationFailed { .. }
            ) | ("file_sync", PersistFault::FileFlushFailed { .. })
                | ("dir_sync", PersistFault::DirFlushFailed { .. })
        ));
        assert_eq!(store.head(REG), before);
        assert!(store.is_degraded(REG).is_some());
        assert!(store.verified_batch_matches(REG, "attempt").is_err());
        drop(store);
        let mut reopened = LedgerStore::open(&dir, "local-posix-fs").unwrap();
        let batches = reopened.batches_for(REG);
        assert_eq!(batches[0].digest(), before.digest);
        assert_eq!(batches.len(), if fs.renamed { 2 } else { 1 });
        assert_eq!(fs.renamed, fault == "dir_sync");
        let count = batches.iter().filter(|b| b.batch_id == "attempt").count();
        // An indeterminate result requires a lookup by original ID before
        // retry. A failed directory sync may already have published it.
        assert_eq!(count, usize::from(fs.renamed));
        let matches: Vec<_> = reopened.verified_batch_matches(REG, "attempt").unwrap().collect();
        assert_eq!(matches.len(), count);
        if matches.is_empty() {
            append(&mut reopened, REG, "attempt");
        } else {
            assert_eq!(matches[0].digest(), reopened.head(REG).digest);
        }
        drop(reopened);
        let reconciled = LedgerStore::open(&dir, "local-posix-fs").unwrap();
        let [first, second] = reconciled.batches_for(REG) else {
            panic!("expected exactly two batches")
        };
        assert_eq!(first.digest(), before.digest);
        assert_eq!(second.prev_hash, before.digest);
        assert_eq!(second.batch_id, "attempt");
        assert_eq!(second.deltas, [delta("attempt")]);
        measure(
            fault,
            &count.to_string(),
            &fs::read(reconciled.active_segment_path(REG)).unwrap(),
            start,
        );
    }
}

fn service_scenarios(root: &Path) {
    let start = Clock::now();
    let dir = root.join("node");
    let mut ledger = LedgerStore::open(dir.join("ledger"), "local-posix-fs").unwrap();
    for ctx in [REG, ContextId::CellSrc, ContextId::CellDec] {
        append(&mut ledger, ctx, ctx.as_str());
    }
    let heads = ledger.all_heads();
    let path = ledger.active_segment_path(REG);
    let original = fs::read(&path).unwrap();
    let backend = ledger.backend_manifest();
    println!(
        "BACKEND {} {} {} {}",
        backend.filesystem_label,
        backend.flush_mode.as_str(),
        backend.support_status.as_str(),
        backend.digest().to_hex()
    );
    drop(ledger);

    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [0x23; 32], None).unwrap();
    assert_eq!(node.ledger().all_heads(), heads);
    let user = node.sessions_mut().issue(
        "op",
        BTreeSet::from([
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::RepairAdmin,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let call = |node: &mut ServiceNode, verb: &str, args, key: Option<&str>| {
        node.dispatch(ServiceRequest {
            credential: user.clone(),
            peer_uid: 1000,
            audience: "fplined".into(),
            verb: verb.into(),
            args,
            idempotency_key: key
                .map(|key| format!("fpline1:sho.deplocal.1:rep:CELL-REG:bd023:{key}:g0")),
        })
    };
    let context = BTreeMap::from([("context".into(), JsonValue::string(REG.as_str()))]);
    let lookup = |node: &mut ServiceNode, id: &str| {
        let mut args = context.clone();
        args.insert("batch".into(), JsonValue::string(id));
        call(node, "log.show", args, None)
    };
    let found = lookup(&mut node, REG.as_str());
    assert_eq!(found.exit, ExitCode::Ok, "{}", found.human);
    assert_eq!(found.envelope.data()["batch_status"], JsonValue::string("committed"));
    let JsonValue::Array(rows) = &found.envelope.data()["batches"] else { panic!("missing batches") };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("batch_digest"), Some(&JsonValue::string(heads[&REG].digest.to_hex())));
    let missing = lookup(&mut node, "CELL-SRC");
    assert_eq!(missing.envelope.data()["batch_status"], JsonValue::string("no_visible_match"));
    assert_eq!(missing.envelope.data()["batches"], JsonValue::Array(vec![]));
    assert_eq!(missing.envelope.data()["next_cursor"], JsonValue::Null);
    for (field, value) in [("cursor", JsonValue::string("stale")), ("limit", JsonValue::unsigned(1))] {
        let mut args = context.clone();
        args.insert("batch".into(), JsonValue::string(REG.as_str()));
        args.insert(field.into(), value);
        assert_eq!(call(&mut node, "log.show", args, None).exit, ExitCode::Usage);
    }
    let verify = |node: &mut ServiceNode| {
        let mut args = context.clone();
        args.insert("quarantine_torn_tail".into(), JsonValue::Bool(true));
        let reply = call(node, "log.verify", args, None);
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        reply
    };
    let healthy = verify(&mut node);
    let anchor = healthy.envelope.anchor().unwrap();
    println!("ANCHOR {anchor}");
    measure(
        "prefix",
        healthy.envelope.data()["damage_class"].as_str().unwrap(),
        &original,
        start,
    );

    let start = Clock::now();
    let mut corrupted = original.clone();
    corrupted[16] ^= 1;
    fs::rename(&path, root.join("healthy.seg")).unwrap();
    fs::write(&path, &corrupted).unwrap();
    assert_eq!(lookup(&mut node, REG.as_str()).exit, ExitCode::Degraded);
    assert!(node.ledger().is_degraded(REG).is_none(), "lookup must remain read-only");
    let loss = verify(&mut node);
    assert_eq!(loss.envelope.data()["damaged_seq"], JsonValue::unsigned(1));
    assert_eq!(fs::read(&path).unwrap(), corrupted);
    assert!(!dir.join("quarantine").exists());
    measure(
        "committed",
        loss.envelope.data()["damage_class"].as_str().unwrap(),
        &corrupted,
        start,
    );

    // Retain two different damaged tails at exactly the same offset, each
    // beyond a valid batch for which the writer has issued no receipt.
    let mut batches = node.ledger().batches_for(REG).to_vec();
    let mut extra = batches[0].clone();
    extra.prev_hash = extra.digest();
    extra.batch_id = "unacknowledged".into();
    extra.seq = 2;
    batches.push(extra);
    let (prefix, _) = fpline_ledger::encode_segment(REG, &batches, 2).unwrap();
    let mut retained = Vec::new();
    for (step, byte) in [("tail.first", 1_u8), ("tail.second", 2)] {
        let start = Clock::now();
        let mut torn = prefix.clone();
        let tail = [0xfa, 0xce, byte];
        torn.extend_from_slice(&tail);
        fs::rename(&path, root.join(format!("before-{step}.seg"))).unwrap();
        fs::write(&path, &torn).unwrap();
        let report = verify(&mut node);
        let data = report.envelope.data();
        assert_eq!(data["verified_prefix_seq"], JsonValue::unsigned(2));
        let name = data["quarantined_file"].as_str().unwrap();
        let saved = dir.join("quarantine").join(name);
        assert_eq!(fs::read(&saved).unwrap(), tail);
        assert_eq!(
            verify(&mut node).envelope.data()["quarantined_file"],
            data["quarantined_file"]
        );
        assert_eq!(fs::read(&path).unwrap(), torn);
        retained.push((saved, tail));
        measure(step, data["damage_class"].as_str().unwrap(), &torn, start);
    }
    assert_ne!(retained[0].0, retained[1].0);
    for (saved, bytes) in retained {
        assert_eq!(fs::read(saved).unwrap(), bytes);
    }

    let start = Clock::now();
    let mut staged = original.clone();
    staged.extend_from_slice(&[0xfa, 0xce]);
    fs::rename(&path, root.join("last-unacknowledged.seg")).unwrap();
    fs::write(&path, &staged).unwrap();
    let members = [REG, ContextId::CellSrc]
        .into_iter()
        .map(|ctx| {
            (
                ctx,
                format!("pending-{ctx}"),
                "writer".into(),
                vec![delta("pending")],
                vec![],
            )
        })
        .collect();
    node.ledger_mut()
        .stage_cross_context("pending", members, "test", hash::hash(b"stack"), time())
        .unwrap();
    let report = verify(&mut node);
    assert!(!report.envelope.data().contains_key("quarantined_file"));
    assert_eq!(node.ledger().all_heads(), heads);
    measure(
        "staged",
        report.envelope.data()["damage_class"].as_str().unwrap(),
        &staged,
        start,
    );

    let prepare = |node: &mut ServiceNode, key| {
        let reply = call(node, "repair.prepare", context.clone(), Some(key));
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        BTreeMap::from([(
            "digest".into(),
            reply.envelope.data()["plan_digest"].clone(),
        )])
    };
    let start = Clock::now();
    let first = prepare(&mut node, "prepare1");
    append(node.ledger_mut(), ContextId::CellDec, "advance");
    let stale = call(&mut node, "repair.run", first, Some("run1"));
    assert_eq!(stale.exit, ExitCode::Conflict, "{}", stale.human);
    assert_eq!(node.ledger().active_segment_path(REG), path);
    assert_eq!(fs::read(&path).unwrap(), staged);
    measure(
        "stale",
        &stale.envelope.refusal().unwrap().code().to_string(),
        &staged,
        start,
    );

    let start = Clock::now();
    let fresh = prepare(&mut node, "prepare2");
    let repaired = call(&mut node, "repair.run", fresh, Some("run2"));
    assert_eq!(repaired.exit, ExitCode::Ok, "{}", repaired.human);
    let new_path = node.ledger().active_segment_path(REG);
    assert_ne!(new_path, path);
    assert_eq!(fs::read(&path).unwrap(), staged);
    assert_eq!(fs::read(&new_path).unwrap(), original);
    assert_eq!(node.ledger().head(REG), heads[&REG]);
    assert_ne!(repaired.envelope.anchor().unwrap(), anchor);
    measure(
        "repair",
        new_path.file_name().unwrap().to_str().unwrap(),
        &fs::read(&new_path).unwrap(),
        start,
    );
}

#[test]
fn exact_batch_lookup_filters_before_counting_and_refuses_ambiguous_retries() {
    let mut nonce = [0u8; 8];
    fs::File::open("/dev/urandom").unwrap().read_exact(&mut nonce).unwrap();
    let dir = std::env::temp_dir().join(format!("bd023-lookup-{:016x}", u64::from_ne_bytes(nonce)));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(), opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [0x23; 32], None).unwrap();
    let ledger = node.ledger_mut();
    for i in 0..12 {
        append(ledger, REG, &format!("id-{i}"));
    }
    for (id, kind) in [("private", "legal.admitted"), ("id-11", "legal.admitted.fact-archive")] {
        let mut record = delta(id);
        record.kind = kind.into();
        ledger.append_batch(REG, id, "writer", "test", hash::hash(b"stack"),
            DurabilityClass::Durable, vec![record], vec![], Some(time())).unwrap();
    }
    ledger.stage_cross_context("transaction", vec![
        (REG, "member".into(), "writer".into(), vec![delta("member")], vec![]),
    ], "test", hash::hash(b"stack"), time()).unwrap();
    let query = |node: &mut ServiceNode, role, id: &str| {
        let credential = node.sessions_mut().issue("reader", BTreeSet::from([role]),
            CallerSurface::InteractiveHuman, "fplined", 1000);
        node.dispatch(ServiceRequest {
            credential, peer_uid: 1000, audience: "fplined".into(), verb: "log.show".into(),
            args: BTreeMap::from([
                ("context".into(), JsonValue::string(REG.as_str())),
                ("batch".into(), JsonValue::string(id)),
            ]),
            idempotency_key: None,
        })
    };
    let operator = ServiceRoleCap::OperatorRead;
    assert_eq!(query(&mut node, ServiceRoleCap::PublicRead, "id-11").exit, ExitCode::Authorization);
    let absent = query(&mut node, operator, "missing");
    assert_eq!(absent.exit, ExitCode::Ok, "{}", absent.human);
    for id in ["private", "transaction", "member"] {
        let hidden = query(&mut node, operator, id);
        assert_eq!(hidden.exit, ExitCode::Ok);
        assert_eq!(hidden.envelope.data(), absent.envelope.data());
    }
    let latest = query(&mut node, operator, "id-11");
    assert_eq!(latest.envelope.data()["batch_status"], JsonValue::string("committed"));
    assert_eq!(latest.envelope.data()["next_cursor"], JsonValue::Null);
    node.ledger_mut().commit_staged_transaction("transaction").unwrap();
    let transaction = query(&mut node, operator, "transaction");
    let member = query(&mut node, operator, "member");
    assert_eq!(transaction.envelope.data()["batch_status"], JsonValue::string("committed"));
    assert_eq!(transaction.envelope.data(), member.envelope.data());
    append(node.ledger_mut(), REG, "id-11");
    let ambiguous = query(&mut node, operator, "id-11");
    assert_eq!(ambiguous.exit, ExitCode::Indeterminate);
    assert_eq!(ambiguous.envelope.refusal().unwrap().code(), 505);
}

#[test]
fn ledger_persistence() {
    if let Some(path) = std::env::var_os("FPLINE_BD023_PROBE_DIR") {
        let root = Path::new(&path);
        fs::create_dir(root).expect("private new probe directory");
        persistence_boundaries(root);
        service_scenarios(root);
        return;
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let mut nonce = [0u8; 8];
    fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut nonce))
        .unwrap();
    let dir = std::env::temp_dir().join(format!("bd023-{:016x}", u64::from_ne_bytes(nonce)));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let log = dir.join("ledger.ndjson");
    let run = Command::new("bash")
        .arg(repo.join("tests/e2e/bd-023-ledger-persistence.sh"))
        .env("FPLINED_BIN", env!("CARGO_BIN_EXE_fplined"))
        .env("FPLINE_BD023_PROBE_BIN", std::env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .expect("run BD-023");
    assert!(
        run.status.success(),
        "BD-023 {log:?}: {} {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let bytes = fs::read(&log).unwrap();
    let rows = fpline_formats::testlog::decode(&bytes).expect("FMT-TESTLOG-1");
    assert_eq!(rows.len(), 15, "13 checks plus run boundaries");
    assert!(
        rows.iter()
            .all(|r| r.get("verdict").and_then(|v| v.as_str()) == Some("PASS"))
    );
    let mut trace = hash::Hasher::new();
    for row in &rows {
        trace.update(&row.encode_trace_line().unwrap());
    }
    let digests = format!(
        "blake3:{} blake3:{}",
        hash::hash(&bytes).to_hex(),
        trace.finalize().to_hex()
    );
    assert_eq!(String::from_utf8(run.stdout).unwrap().trim(), digests);
    let mut cas = CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&bytes).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, bytes);
    println!(
        "BD-023 candidate log and trace {digests} CAS {}",
        manifest.root
    );
}
