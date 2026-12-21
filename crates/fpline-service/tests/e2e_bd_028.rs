//! BD-028 exercises the real service, local CELL-POST ledger and CAS.
//! The two interrupted streams use disjoint scratch data and identical
//! schedules. No CLI, acquisition or external postings are involved.
#![forbid(unsafe_code)]

use fpline_automata::{AutomatonTable, ObligationCatalog};
use fpline_core::{
    DeploymentId, Digest, Opid, WorldId,
    hash::{Hasher, hash},
};
use fpline_coupon::mutation::{
    ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary,
    RequiredInputKind,
};
use fpline_coupon::testlog::{ValidationContext, append_validated_log};
use fpline_envelope::{ExitCode, JsonValue as V, json};
use fpline_formats::testlog::decode;
use fpline_ledger::ContextId;
use fpline_object::CasStore;
use fpline_registry::profile::{self, Value as T};
use fpline_service::clock::RecordClock;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};
use fpline_time::chicago::resolve_chicago_gas_day;
use fpline_time::{CycleRegistry, Instant, TimeEvidence, TimeSource};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

type Check<T = ()> = Result<T, Box<dyn std::error::Error>>;
type Fields = BTreeMap<String, V>;
const CASES: &[u8] = include_bytes!("../../../fixtures/obligations/order-720-nonotice/cases.json");
const FIXTURE_PIN: &str = "e1f040aa7ca4f9039628cabf5684ada486497e8f984c7b4abf5ea7e1c1394aba";
const CYCLES: &str = include_str!("../../../fixtures/obligations/order-809-cycles.toml");
const SCRIPT: &str = "tests/e2e/bd-028-obligations.sh";
const STEPS: [(&str, i32, &str); 3] = [
    ("staged", 73, "prefix_unchanged"),
    ("durable", 74, "committed_once"),
    ("published", 75, "published_once"),
];

fn field<'a>(value: &'a V, key: &str) -> Check<&'a V> {
    value
        .get(key)
        .ok_or_else(|| format!("missing {key}").into())
}

fn text<'a>(value: &'a V, key: &str) -> Check<&'a str> {
    field(value, key)?
        .as_str()
        .ok_or_else(|| format!("expected text for {key}").into())
}

fn rows<'a>(value: &'a V, key: &str) -> Check<&'a [V]> {
    match field(value, key)? {
        V::Array(list) => Ok(list),
        _ => Err(format!("expected array for {key}").into()),
    }
}

fn count(value: &V, key: &str) -> Check<u64> {
    match field(value, key)? {
        V::Number(n) => Ok(n.parse()?),
        _ => Err(format!("expected integer for {key}").into()),
    }
}

fn read_packet() -> Check<V> {
    let mut data = Vec::new();
    std::io::stdin().take(65537).read_to_end(&mut data)?;
    if data.len() > 65536 {
        return Err("oversized obligation example".into());
    }
    Ok(json::parse(&data)?)
}

// Arm only after boot. The writer samples time after the proposed transition
// passes conservation. Its next observation is for publishing the new cut.
#[derive(Clone, Default)]
struct CutClock(Arc<AtomicU8>);

impl RecordClock for CutClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        match self.0.load(Ordering::SeqCst) {
            1 => std::process::exit(73),
            2 => self.0.store(3, Ordering::SeqCst),
            3 => std::process::exit(74),
            _ => {}
        }
        TimeEvidence::new(
            TimeSource::Manual,
            Instant::from_unix_seconds(1_831_000_000),
            Some(17),
        )
        .map_err(|e| e.to_string())
    }
}

struct Rig {
    node: ServiceNode,
    session: SessionCredential,
    clock: CutClock,
}

impl Rig {
    fn open(dir: &Path) -> Check<Self> {
        let clock = CutClock::default();
        let world = WorldId::ShadowOperator {
            deployment: DeploymentId::new("deplocal")?,
            opid: Opid::new(1)?,
        };
        let mut node = ServiceNode::open_with_clock(
            ProcessRole::Daemon,
            dir,
            world,
            *hash(b"BD-028 local gym example").as_bytes(),
            None,
            Box::new(clock.clone()),
        )?;
        let session = node.sessions_mut().issue(
            "obligation-owner",
            BTreeSet::from([
                ServiceRoleCap::PublicRead,
                ServiceRoleCap::OperatorRead,
                ServiceRoleCap::FilingWrite,
            ]),
            CallerSurface::InteractiveHuman,
            "fplined",
            1000,
        );
        Ok(Self {
            node,
            session,
            clock,
        })
    }

    fn call(&mut self, verb: &str, args: Fields, key: Option<String>) -> ServiceReply {
        self.node.dispatch(ServiceRequest {
            credential: self.session.clone(),
            peer_uid: 1000,
            audience: "fplined".into(),
            verb: verb.into(),
            args,
            idempotency_key: key,
        })
    }

    fn register(&mut self, name: &str, args: Fields) -> ServiceReply {
        self.call(
            "obligation.register",
            args,
            Some(format!("fpline1:sho.deplocal.1:post:bd028:{name}:1:g0")),
        )
    }

    fn list(&mut self, live: bool, anchor: Option<&str>) -> Check<V> {
        let mut args = Fields::from([("live".into(), V::Bool(live))]);
        if let Some(cut) = anchor {
            args.insert("as_of".into(), V::string(cut));
        }
        let reply = self.call("obligation.list", args, None);
        assert_eq!(reply.exit, ExitCode::Ok, "{:?}", reply.envelope.refusal());
        let result = V::Object(reply.envelope.data().clone());
        for key in ["conservation_verified", "quiescent"] {
            assert_eq!(field(&result, key)?, &V::Bool(true));
        }
        assert_eq!(field(&result, "unpersisted_live_ids")?, &V::Array(vec![]));
        Ok(result)
    }

    fn head(&self) -> u64 {
        self.node.ledger().head(ContextId::CellPost).seq
    }
}

fn state_dir(phase: &str) -> Check<PathBuf> {
    let base = PathBuf::from(std::env::var_os("BD028_STATE").ok_or("missing isolated state")?);
    Ok(base.join(if phase == "published" {
        "published"
    } else {
        "interrupted"
    }))
}

fn event_args(packet: &V) -> Check<Fields> {
    let V::Object(args) = field(packet, "args")? else {
        return Err("missing registration fields".into());
    };
    Ok(args.clone())
}

#[test]
#[ignore = "owned child, stops at one requested service boundary"]
fn interrupt_write() -> Check {
    let input = read_packet()?;
    let phase = text(&input, "phase")?;
    let mut rig = Rig::open(&state_dir(phase)?)?;
    let before = rig.head();
    assert_eq!(before + 1, count(&input, "seq")?);
    let cut = match phase {
        "staged" => 1,
        "durable" => 2,
        "published" => 0,
        _ => return Err("unknown stop point".into()),
    };
    rig.clock.0.store(cut, Ordering::SeqCst);
    let reply = rig.register(text(&input, "name")?, event_args(&input)?);
    assert_eq!(reply.exit, ExitCode::Ok, "{:?}", reply.envelope.refusal());
    assert_eq!(phase, "published", "writer missed its requested boundary");
    assert_eq!(rig.head(), before + 1);
    assert_eq!(
        reply.envelope.data().get("already_prepared"),
        Some(&V::Bool(false))
    );
    assert!(reply.envelope.anchor().is_some());
    std::process::exit(75)
}

fn interruption(input: &V) -> Check<V> {
    let phase = text(input, "phase")?;
    let mut child = Command::new(std::env::current_exe()?)
        .args([
            "--ignored",
            "--exact",
            "interrupt_write",
            "--nocapture",
            "--test-threads=1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("no child input")?
        .write_all(&json::encode(input)?)?;
    let stopped = child.wait()?.code().ok_or("unexpected termination")?;
    let mut rig = Rig::open(&state_dir(phase)?)?;
    let replay = phase != "staged";
    let head = rig.head();
    let attempted = count(input, "seq")?;
    assert_eq!(head, if replay { attempted } else { attempted - 1 });
    let all = rig.list(false, None)?;
    let live = rig.list(true, None)?;
    let mut ids = Vec::new();
    let mut selected = Vec::new();
    for row in rows(&all, "obligations")? {
        if text(row, "id")? == "OB-M0-STOP" {
            assert_eq!(text(row, "state")?, "discharged");
            continue;
        }
        if text(row, "state")? == "open" {
            selected.push(row.clone());
            ids.push(field(row, "id")?.clone());
        }
    }
    assert_eq!(selected, rows(&live, "obligations")?);
    assert_eq!(count(&live, "open_count")?, ids.len() as u64);
    assert_eq!(field(&live, "conservation")?, field(&all, "conservation")?);
    if replay {
        let reply = rig.register(text(input, "name")?, event_args(input)?);
        assert_eq!(reply.exit, ExitCode::Ok, "lost commit on retry");
        let receipt = V::Object(reply.envelope.data().clone());
        assert_eq!(field(&receipt, "already_prepared")?, &V::Bool(true));
        let original = json::parse(text(&receipt, "outcome_json")?.as_bytes())?;
        assert_eq!(count(&original, "cell_post_seq")?, head);
        let row = rows(&all, "obligations")?
            .iter()
            .find(|item| item.get("id") == original.get("obligation_id"))
            .ok_or("lost original disposition")?;
        assert_eq!(field(&original, "state")?, field(row, "automaton_state")?);
        assert_eq!(field(&original, "status")?, field(row, "status")?);
        assert_eq!(rig.head(), head);
        assert_eq!(rig.list(false, None)?, all);
    }
    let batches = rig.node.ledger().batches_for(ContextId::CellPost);
    assert_eq!(batches.len() as u64, head);
    let mut previous = [0_u8; 32];
    let mut keys = BTreeSet::new();
    for (i, batch) in batches.iter().enumerate() {
        assert_eq!(batch.seq, (i + 1) as u64);
        assert_eq!(batch.record_time.offset_bound(), 17);
        assert_eq!(batch.record_time.source(), TimeSource::Manual);
        assert_eq!(batch.prev_hash.as_bytes(), &previous);
        previous = *batch.digest().as_bytes();
        let [delta] = batch.deltas.as_slice() else {
            return Err("expected one authority change per obligation request".into());
        };
        let bytes = rig
            .node
            .cas()
            .get_verified(delta.cas_root.ok_or("no posted evidence")?)?
            .1;
        let mut body = json::parse(&delta.payload)?;
        let V::Object(fields) = &mut body else {
            return Err("bad posting record".into());
        };
        fields.retain(|k, _| !k.starts_with("_idem_"));
        assert_eq!(json::encode(&body)?, bytes);
        assert!(keys.insert(text(&body, "transition_id")?.to_owned()));
    }
    let chain = rig.node.ledger().head(ContextId::CellPost).digest;
    assert_eq!(chain.as_bytes(), &previous);
    Ok(V::Object(Fields::from([
        ("child_exit".into(), V::Number(stopped.to_string())),
        ("seq".into(), V::unsigned(head)),
        ("ledger".into(), V::string(chain.to_hex())),
        ("live".into(), V::Array(ids)),
        ("records".into(), field(&all, "obligations")?.clone()),
        ("counters".into(), field(&all, "conservation")?.clone()),
        ("replayed".into(), V::Bool(replay)),
    ])))
}

fn check_cycles() -> Check {
    let (_, day) = resolve_chicago_gas_day("2027-04-30".parse()?).map_err(|e| format!("{e:?}"))?;
    let registry = CycleRegistry::naesb_reference(day.calendar())?;
    let fixture = profile::parse(CYCLES)?;
    let Some(T::Array(cycles)) = fixture.get("cycle") else {
        return Err("missing cycles".into());
    };
    assert_eq!(cycles.len(), 5);
    assert_eq!(
        fixture.get("tzif_digest"),
        Some(&T::Str(day.calendar().evidence().source_digest().to_hex()))
    );
    assert_eq!(
        fixture.get("source_digest"),
        Some(&T::Str(registry.evidence().source_digest().to_hex()))
    );
    assert_eq!(
        fixture.get("zone"),
        Some(&T::Str(day.calendar().zone().into()))
    );
    assert_eq!(
        fixture.get("calendar"),
        Some(&T::Str(day.calendar().id().as_str().into()))
    );
    for (entry, rule) in cycles.iter().zip(registry.rows()) {
        let T::Table(row) = entry else {
            return Err("invalid cycle".into());
        };
        assert_eq!(row.get("code"), Some(&T::Str(rule.cycle().code().into())));
        assert_eq!(
            row.get("bumping"),
            Some(&T::Str(rule.bumping().code().into()))
        );
        let moments = [
            rule.nominations(),
            rule.confirmations(),
            rule.scheduled(),
            rule.flow_start(),
        ];
        let offsets = moments
            .iter()
            .map(|m| T::Int(i64::from(m.day_offset())))
            .collect();
        let times = moments
            .iter()
            .map(|m| {
                let time = m.local_time();
                T::Int(100 * i64::from(time.hour()) + i64::from(time.minute()))
            })
            .collect();
        assert_eq!(row.get("day_offsets"), Some(&T::Array(offsets)));
        assert_eq!(row.get("hhmm"), Some(&T::Array(times)));
    }
    Ok(())
}

fn root() -> Check<PathBuf> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?)
}

fn check_tables() -> Check<V> {
    check_cycles()?;
    let repo = root()?;
    let mut names = Vec::new();
    for name in [
        "posting",
        "effect",
        "harvest",
        "episode",
        "close",
        "nomination",
    ] {
        let raw = std::fs::read_to_string(repo.join(format!("registries/automata/{name}.toml")))?;
        let table = AutomatonTable::load(&raw)?;
        let report = table.verify()?;
        assert_eq!(report.name, name);
        assert_eq!(report.state_count, table.states().len());
        assert_eq!(report.terminal_count, table.terminals().len());
        names.push(V::string(name));
    }
    let catalog = ObligationCatalog::load(&std::fs::read_to_string(
        repo.join("registries/obligations.toml"),
    )?)?;
    let mut duties = Fields::new();
    for (kind, row) in catalog.rows() {
        if matches!(
            kind.as_str(),
            "OB-PIN" | "OB-NONOTICE" | "OB-OAC" | "OB-SEAL"
        ) {
            duties.insert(kind.as_str().to_owned(), V::string(&row.clock));
        }
    }
    let stack = profile::parse(&std::fs::read_to_string(repo.join("franken-stack.lock"))?)?;
    let Some(T::Array(foundations)) = stack.get("foundation") else {
        return Err("missing foundation inputs".into());
    };
    let cases = json::parse(CASES)?;
    let id = text(field(&cases, "stack_row")?, "id")?;
    let mut rows = foundations.iter().filter_map(|e| match e {
        T::Table(row) if row.get("id") == Some(&T::Str(id.into())) => Some(row),
        _ => None,
    });
    let row = rows.next().ok_or("missing pin")?;
    assert!(rows.next().is_none());
    let mut stack_row = Fields::new();
    for key in ["id", "cadence", "last_verified"] {
        let Some(T::Str(value)) = row.get(key) else {
            return Err(format!("missing {key}").into());
        };
        stack_row.insert(key.into(), V::string(value));
    }
    Ok(V::Object(Fields::from([
        ("tables".into(), V::Array(names)),
        ("clocks".into(), V::Object(duties)),
        ("foundation".into(), V::Object(stack_row)),
        ("cycles".into(), V::unsigned(5)),
    ])))
}

fn read_service(input: &V) -> Check<V> {
    let name = text(input, "name")?;
    let mut rig = Rig::open(&state_dir("durable")?)?;
    let before = rig.head();
    let args = event_args(input)?;
    let reply = if name.starts_with("pin_") {
        rig.call("stack.verify", args, None)
    } else {
        rig.register(name, args)
    };
    assert_eq!(
        before,
        rig.head(),
        "read or negative example wrote an obligation"
    );
    let mut response = Fields::from([("exit".into(), V::unsigned(reply.exit as u64))]);
    if let Some(refusal) = reply.envelope.refusal() {
        response.insert(
            "refusal".into(),
            V::Object(Fields::from([
                (
                    "code".into(),
                    V::string(format!("FPLINE-REF-{:03}", refusal.code())),
                ),
                ("title".into(), V::string(refusal.title())),
            ])),
        );
    } else {
        let pin = reply
            .envelope
            .data()
            .get("pin_evaluation")
            .ok_or("missing cadence observation")?;
        response.insert("pin".into(), pin.clone());
    }
    Ok(V::Object(response))
}

#[test]
#[ignore = "exercised by the BD-028 Cargo driver"]
fn posting_reader() -> Check {
    let input = read_packet()?;
    let result = match text(&input, "mode")? {
        "tables" => check_tables()?,
        "check" => read_service(&input)?,
        "transition" => interruption(&input)?,
        _ => return Err("unknown BD-028 example".into()),
    };
    println!("BD028_JSON:{}", String::from_utf8(json::encode(&result)?)?);
    Ok(())
}

fn scratch() -> Check<PathBuf> {
    let base = std::env::var_os("BIG_SCRATCH").map_or_else(std::env::temp_dir, PathBuf::from);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let dir = base.join(format!("bd028-{}-{ns}", std::process::id()));
    std::fs::create_dir(&dir)?;
    Ok(dir)
}

#[test]
fn pending_revision_at_original_cut_survives_later_binding_and_restart() -> Check {
    let dir = scratch()?;
    let mut rig = Rig::open(&dir)?;
    let id = "flow-03";
    let request = |event: &str| {
        Fields::from([
            ("id".into(), V::string(id)),
            ("kind".into(), V::string("OB-NONOTICE")),
            ("event".into(), V::string(event)),
            (
                "evidence_digest".into(),
                V::string(hash(event.as_bytes()).to_hex()),
            ),
        ])
    };
    let mut start = request("reserve");
    start.insert("gas_day".into(), V::string("2027-03-13"));
    start.insert("subject".into(), V::string("point-03"));
    assert_eq!(rig.register("start", start).exit, ExitCode::Ok);
    let mut posted = request("post_timely");
    posted.insert("published_at_unix".into(), V::unsigned(1_805_214_599));
    posted.insert("available_at_unix".into(), V::unsigned(1_805_214_660));
    let mut changed = posted.clone();
    changed.insert("gas_day".into(), V::string("2027-03-14"));
    assert_eq!(rig.register("changed", changed).exit, ExitCode::Usage);
    let mut no_receipt: Fields = posted
        .iter()
        .filter(|(k, _)| k.as_str() != "evidence_digest")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    assert_eq!(
        rig.register("incomplete", no_receipt.clone()).exit,
        ExitCode::Usage
    );
    no_receipt.insert("evidence_digest".into(), V::string(hash(b"other").to_hex()));
    no_receipt.insert("available_at_unix".into(), V::unsigned(1_805_214_500));
    assert_eq!(rig.register("backdated", no_receipt).exit, ExitCode::Usage);
    assert_eq!(rig.head(), 1);
    let estimate = rig.register("posted", posted);
    assert_eq!(estimate.exit, ExitCode::Ok);
    let cut = estimate.envelope.anchor().ok_or("missing estimate cut")?;
    let snapshot = rig.list(true, Some(cut))?;
    let [flow] = rows(&snapshot, "obligations")? else {
        return Err("lost pending revision".into());
    };
    assert_eq!(text(flow, "subject")?, "point-03");
    assert_eq!(
        text(flow, "monthly_revision_reason")?,
        "missing_business_day_calendar"
    );
    assert_eq!(text(flow, "automaton_state")?, "revision_pending");
    assert!(flow.get("monthly_revision_date").is_none());
    assert!(flow.get("revision").is_none());
    let mut revise = request("post_revision");
    revise.insert("published_at_unix".into(), V::unsigned(1_807_765_199));
    revise.insert("available_at_unix".into(), V::unsigned(1_807_765_213));
    assert_eq!(
        rig.register("premature", revise.clone()).exit,
        ExitCode::Usage
    );
    assert_eq!(rig.head(), 2);
    let mut bind = request("bind_calendar");
    bind.insert(
        "business_calendar".into(),
        field(&json::parse(CASES)?, "calendar")?.clone(),
    );
    assert_eq!(rig.register("binding", bind.clone()).exit, ExitCode::Ok);
    assert_eq!(rig.register("rebind", bind).exit, ExitCode::Usage);
    assert_eq!(rig.register("revision", revise).exit, ExitCode::Ok);
    assert_eq!(rig.head(), 4);
    assert_eq!(rig.list(true, Some(cut))?, snapshot);
    drop(rig);
    let mut restarted = Rig::open(&dir)?;
    assert_eq!(restarted.head(), 4);
    assert!(rows(&restarted.list(true, None)?, "obligations")?.is_empty());
    assert_eq!(restarted.list(true, Some(cut))?, snapshot);
    Ok(())
}

fn file_digest(path: &Path) -> Check<Digest> {
    let mut file = std::fs::File::open(path)?;
    let mut h = Hasher::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(h.finalize());
        }
        h.update(&buffer[..n]);
    }
}

fn register(
    cas: &mut CasStore,
    binary: Digest,
    registry: Digest,
) -> Check<fpline_coupon::mutation::RegisteredLibrary> {
    assert_eq!(hash(CASES).to_hex(), FIXTURE_PIN);
    let cases = json::parse(CASES)?;
    assert_eq!(
        hash(CYCLES.as_bytes()).to_hex(),
        text(&cases, "cycles_blake3")?
    );
    let mut entries = Vec::new();
    for step in rows(&cases, "transitions")? {
        let name = text(step, "name")?;
        for (stage, _, control) in STEPS {
            let class_id = format!("{stage}_{name}");
            entries.push(MutationClassEntry {
                description: format!("Stop at {stage} while registering {name}"),
                kind: MutationKind::Deterministic,
                trials: 1,
                seed_rule: "none: fixed transition and cut".into(),
                applicability: "BD-028 synthetic CELL-POST ledger".into(),
                fixture_digest: hash(CASES),
                capture_record_id: format!("BD-028/transition/{class_id}"),
                inputs: vec![RequiredInputKind::ServiceLedger],
                controls: vec![ControlId::new(control)],
                ka_check: Some(format!("fault.{class_id}")),
                expected_refusal_code: None,
                in_gate_rb04_denominator: false,
                owner_bead: "BD-028".into(),
                class_id,
            });
        }
    }
    let library = MutationLibrary::build("bd028-posting-v1", binary, registry, entries)?;
    let registered = LibraryRegistry::new().register_in_cas(cas, library)?;
    assert_eq!(registered.entry_count, 69);
    assert_eq!(
        cas.get_verified(registered.cas_root)?.1,
        registered.library.canonical_bytes()
    );
    Ok(registered)
}

const CHECKS: [&str; 16] = [
    "tables",
    "pin_warning",
    "pin_required",
    "pin_fresh",
    "measured",
    "oac_limit",
    "illegal",
    "at_deadline",
    "after_deadline",
    "no_calendar",
    "moved_cycle",
    "duplicate_cycle",
    "early_clock",
    "premature_pin",
    "override_pin",
    "duplicate_pin",
];

#[test]
fn obligations_recover_across_service_boundaries() -> Check {
    let repo = root()?;
    let probe = std::env::current_exe()?.canonicalize()?;
    let binary = file_digest(&probe)?;
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let dir = scratch()?;
    let mut cas = CasStore::open(dir.join("evidence.cas"))?;
    let gates = file_digest(&repo.join("registries/gates.toml"))?;
    let registered = register(&mut cas, binary, gates)?;
    let mut pinned = BTreeMap::new();
    for (label, source) in [
        (
            "fixtures",
            "fixtures/obligations/order-720-nonotice/cases.json",
        ),
        ("cycles", "fixtures/obligations/order-809-cycles.toml"),
        ("registry", "registries/gates.toml"),
        ("catalog", "registries/obligations.toml"),
        ("stack_lock", "franken-stack.lock"),
        ("script", SCRIPT),
        ("driver", "tests/e2e/bd_028.py"),
        ("cargo_parent", "tests/e2e/cargo_parent.py"),
        (
            "tzif",
            "crates/fpline-time/fixtures/iana-2026c/America_Chicago.tzif",
        ),
    ] {
        let raw = std::fs::read(repo.join(source))?;
        let (manifest, _) = cas.put_bytes(&raw)?;
        assert_eq!(cas.get_verified(manifest.root)?.1, raw);
        pinned.insert(label.to_owned(), format!("blake3:{}", hash(&raw).to_hex()));
    }
    assert_eq!(pinned["fixtures"], format!("blake3:{FIXTURE_PIN}"));
    for table in [
        "posting",
        "effect",
        "harvest",
        "episode",
        "close",
        "nomination",
    ] {
        let pin = file_digest(&repo.join(format!("registries/automata/{table}.toml")))?;
        pinned.insert(
            format!("automaton_{table}"),
            format!("blake3:{}", pin.to_hex()),
        );
    }
    pinned.insert(
        "daemon".into(),
        format!("blake3:{}", file_digest(daemon)?.to_hex()),
    );
    pinned.insert(
        "mutation_library".into(),
        registered.library.digest_prefixed(),
    );
    pinned.insert(
        "mutation_cas".into(),
        format!("blake3:{}", registered.cas_root.to_hex()),
    );
    let faults: BTreeSet<_> = registered
        .library
        .entries()
        .map(|e| format!("fault.{}", e.class_id))
        .collect();
    let mut steps = faults.clone();
    steps.extend(CHECKS.iter().map(|s| format!("exec.{s}")));
    let ctx = ValidationContext {
        expected_inputs: pinned,
        known_fixture_bins: BTreeSet::from(["service".to_owned()]),
        expected_bin_digests: BTreeMap::from([(
            "service".into(),
            format!("blake3:{}", binary.to_hex()),
        )]),
        require_exec_steps: steps.clone(),
        require_fault_steps: faults,
        fault_library: Some(&registered.library),
        ..ValidationContext::default()
    };
    let output = std::env::var_os("FPLINE_TESTLOG_OUT")
        .map_or_else(|| dir.join("posting.ndjson"), |v| repo.join(v));
    let run = Command::new("bash")
        .current_dir(&repo)
        .arg(SCRIPT)
        .env("BD028_STATE", &dir)
        .env("BD028_PROBE", &probe)
        .env("BD028_LIBRARY", registered.library.to_v10_json())
        .env("BD028_LIBRARY_ROOT", registered.cas_root.to_hex())
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &output)
        .output()?;
    if !run.status.success() {
        return Err(format!(
            "BD-028 ({}) {} {}",
            run.status,
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        )
        .into());
    }
    let bytes = std::fs::read(output)?;
    let report = json::parse(&run.stdout)?;
    let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
    assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
    assert_eq!(receipt.raw_log_digest, text(&report, "log_digest")?);
    assert_eq!(receipt.trace_digest, text(&report, "trace_digest")?);
    let records = decode(&bytes)?;
    assert_eq!(records.len(), steps.len() + 2);
    for record in &records {
        assert_eq!(record.get("bead").and_then(|v| v.as_str()), Some("BD-028"));
        assert_eq!(record.get("verdict").and_then(|v| v.as_str()), Some("PASS"));
        let name = record
            .get("step")
            .and_then(|v| v.as_str())
            .ok_or("missing step")?;
        if matches!(name, "run.start" | "run.end") {
            continue;
        }
        assert!(steps.remove(name), "unexpected or duplicate {name}");
        if let Some(class) = name.strip_prefix("fault.") {
            let fault = record.get("fault").ok_or("missing trial")?;
            assert_eq!(fault.get("class").and_then(|v| v.as_str()), Some(class));
            assert_eq!(
                record.get("decision").and_then(|v| v.as_str()),
                Some("caught")
            );
        }
    }
    assert!(steps.is_empty());
    let mut roots = BTreeSet::new();
    for stream in ["interrupted", "published"] {
        let rig = Rig::open(&dir.join(stream))?;
        assert_eq!(rig.head(), 23);
        assert_eq!(
            rig.node.ledger().head(ContextId::CellPost).digest.to_hex(),
            text(&report, "head")?
        );
        let path = rig.node.ledger().active_segment_path(ContextId::CellPost);
        let segment = std::fs::read(path)?;
        let (stored, _) = cas.put_bytes(&segment)?;
        assert_eq!(cas.get_verified(stored.root)?.1, segment);
        roots.insert(stored.root.to_hex());
    }
    assert_eq!(
        roots.len(),
        1,
        "ledger bytes diverged across restart schedules"
    );
    println!(
        "BD-028 CELL-POST segment=blake3:{} log={} trace={} validation={}",
        roots.first().ok_or("missing staged ledger")?,
        receipt.log_digest,
        receipt.trace_digest,
        receipt.validator_report_digest
    );
    Ok(())
}
