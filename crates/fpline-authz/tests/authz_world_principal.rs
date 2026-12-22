mod common;
use common::*;
use fpline_authz::*;
use fpline_core::hash::hash;
use fpline_envelope::IdempotencyKey;
use fpline_formats::testlog::{self, Record, Value};
use std::{collections::BTreeMap, path::{Path, PathBuf}, process::Command, time::{Instant, SystemTime, UNIX_EPOCH}};

fn typed(text: &str, expected: bool) -> Value {
    let mut pairs = vec![("t".into(), Value::string("str")), ("v".into(), Value::string(text))];
    if expected { pairs.push(("src".into(), Value::string("spec:BD-034;synthetic-principals"))); }
    Value::Object(pairs)
}
fn object(pairs: Vec<(&str, Value)>) -> Value {
    Value::Object(pairs.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn digest(bytes: &[u8]) -> String { format!("blake3:{}", hash(bytes)) }
/// The checked-out commit id, or the literal label `snapshot` when the source tree has no `.git`
/// (remote clean-overlay workers), matching `commit_digest` in `tests/e2e/testlog_v1.py`. The
/// label never imitates a commit id. Only a `.git` entry that is genuinely absent selects the label;
/// any present entry (including a dangling symlink) must resolve HEAD, and other errors fail.
fn source_commit_or_snapshot(root: &Path) -> String {
    match std::fs::symlink_metadata(root.join(".git")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return "snapshot".to_owned(),
        Err(error) => panic!("cannot inspect the source tree's .git entry: {error}"),
        Ok(_) => {}
    }
    let out = Command::new("git").args(["rev-parse", "HEAD"]).current_dir(root).output().unwrap();
    assert!(out.status.success(), "testlog needs the actual source commit");
    let head = String::from_utf8(out.stdout).unwrap().trim().to_owned();
    assert!(head.len() == 40 && head.bytes().all(|b| b.is_ascii_hexdigit()), "HEAD is not a commit id: {head}");
    head
}
/// The library sources this executable was compiled from. A checkout that moved
/// after the build must not label the run with its own revision.
const COMPILED: [(&str, &[u8]); 11] = [
    ("effect.rs", include_bytes!("../src/effect.rs")),
    ("error.rs", include_bytes!("../src/error.rs")),
    ("gym/book.rs", include_bytes!("../src/gym/book.rs")),
    ("gym/delivery.rs", include_bytes!("../src/gym/delivery.rs")),
    ("gym/docket.rs", include_bytes!("../src/gym/docket.rs")),
    ("gym/memory.rs", include_bytes!("../src/gym/memory.rs")),
    ("gym/mod.rs", include_bytes!("../src/gym/mod.rs")),
    ("gym/token.rs", include_bytes!("../src/gym/token.rs")),
    ("lib.rs", include_bytes!("../src/lib.rs")),
    ("model.rs", include_bytes!("../src/model.rs")),
    ("registry.rs", include_bytes!("../src/registry.rs")),
];
/// `session.rs` is listed apart so the drift control below can vary it alone.
const SESSION: (&str, &[u8]) = ("session.rs", include_bytes!("../src/session.rs"));
type Sources = BTreeMap<String, Vec<u8>>;
fn compiled() -> Sources {
    COMPILED.iter().chain([&SESSION]).map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec())).collect()
}
fn checkout() -> Sources {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let (mut found, mut pending) = (Sources::new(), vec![src.clone()]);
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { pending.push(path); continue; }
            if path.extension().is_none_or(|kind| kind != "rs") { continue; }
            let name = path.strip_prefix(&src).unwrap().to_str().unwrap().to_owned();
            found.insert(name, std::fs::read(path).unwrap());
        }
    }
    found
}
/// Names of files that were changed, added or removed since the build.
fn moved(compiled: &Sources, checkout: &Sources) -> String {
    let names: std::collections::BTreeSet<_> = compiled.keys().chain(checkout.keys()).collect();
    let changed: Vec<_> = names.into_iter().filter(|name| compiled.get(*name) != checkout.get(*name))
        .map(String::as_str).collect();
    if changed.is_empty() { "unchanged".into() } else { changed.join(",") }
}
struct Log {
    records: Vec<Record>, timestamp: String, run_id: String, start: Instant,
    inputs: BTreeMap<String, String>, passed: usize, failures: usize, skipped: usize,
}
impl Log {
    fn new(registry: &RoleRegistry) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let commit = source_commit_or_snapshot(&root);
        let date = Command::new("python3").args(["-I", "-c",
            "import datetime as d; print(d.datetime.now(d.timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.%f')[:-3] + 'Z')"])
            .output().unwrap();
        assert!(date.status.success(), "testlog timestamp capture failed");
        let timestamp = String::from_utf8(date.stdout).unwrap().trim().to_owned();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let run_id = format!("BD-034.{}.{}", std::process::id(), now.as_nanos());
        let sources: Vec<u8> = compiled().iter().flat_map(|(name, bytes)|
            format!("{name}\0{}\0", bytes.len()).into_bytes().into_iter().chain(bytes.iter().copied())).collect();
        let inputs = BTreeMap::from([
            ("commit".into(), digest(commit.as_bytes())),
            ("compiled_sources".into(), digest(&sources)),
            ("registry".into(), format!("blake3:{}", registry.pin().digest())),
            ("fixtures".into(), digest(fixture_text().as_bytes())),
            ("stack_lock".into(), digest(include_bytes!("../../../franken-stack.lock"))),
        ]);
        Self { records: Vec::new(), timestamp, run_id, start: Instant::now(), inputs,
            passed: 0, failures: 0, skipped: 0 }
    }
    fn record(&mut self, step: &str, expected: Option<&str>, observed: &str, refusal: Option<u16>, skipped: bool) {
        let passed = expected.is_none_or(|value| value == observed);
        let reason = if skipped { Some("physical dependency owners are not all implemented") }
            else if passed { None } else { Some("observed value differs from the expected value") };
        if step != "run.start" {
            *if skipped { &mut self.skipped } else if passed { &mut self.passed } else { &mut self.failures } += 1;
        }
        self.push(step, expected.map_or(Value::Null, |value| typed(value, true)), typed(observed, false),
            [if skipped { "NOT-RUN" } else if passed { "PASS" } else { "FAIL" },
                if skipped { "unavailable" } else if refusal.is_some() { "refused" } else { "accepted" }],
            refusal, reason);
    }
    fn push(&mut self, step: &str, expected: Value, observed: Value, [verdict, decision]: [&str; 2],
        refusal: Option<u16>, reason: Option<&str>) {
        // Inputs contain only fixed ASCII keys and validated algorithm:hex digests.
        let inputs_json = format!("{{{}}}", self.inputs.iter()
            .map(|(key, value)| format!("\"{key}\":\"{value}\"")).collect::<Vec<_>>().join(","));
        let mut fields: BTreeMap<_, _> = testlog::KEYS.into_iter().map(|key| (key.to_owned(), Value::Null)).collect();
        for (key, value) in [
            ("schema", testlog::SCHEMA), ("ts", &self.timestamp), ("run_id", &self.run_id),
            ("bead", "BD-034"), ("step", step),
            ("verdict", verdict), ("decision", decision),
            ("cmp", if expected == Value::Null { "none" } else { "eq" }),
        ] { fields.insert(key.into(), Value::string(value)); }
        fields.insert("seq".into(), Value::unsigned(self.records.len() as u64));
        fields.insert("seed".into(), object(vec![("kind", Value::string("fixture")), ("value", Value::string("BD-034-synthetic"))]));
        fields.insert("inputs".into(), Value::Object(self.inputs.iter().map(|(key, value)| (key.clone(), Value::string(value))).collect()));
        fields.insert("inputs_digest".into(), Value::string(digest(inputs_json.as_bytes())));
        fields.insert("expected".into(), expected);
        fields.insert("observed".into(), observed);
        fields.insert("elapsed_ms".into(), Value::Number(format!("{}.0", self.start.elapsed().as_millis())));
        if let Some(code) = refusal {
            let title = match code { 305 => "WorldMismatch", 306 => "RoleNotHeld", 309 => "MintSurface", _ => panic!("unexpected refusal") };
            fields.insert("refusal".into(), object(vec![("code", Value::string(format!("FPLINE-REF-{code}"))), ("title", Value::string(title))]));
        }
        if let Some(reason) = reason { fields.insert("reason".into(), Value::string(reason)); }
        self.records.push(Record::from_fields(fields).unwrap());
    }
    fn negative(&mut self, step: &str, expected: u16, result: Result<(), AuthzError>) {
        let actual = result.err().and_then(|error| error.refusal_code());
        let observed = actual.map_or_else(|| "accepted-or-untyped-error".to_owned(), |code| code.to_string());
        self.record(step, Some(&expected.to_string()), &observed, actual, false);
    }
    /// A step that did not run keeps the whole run from passing.
    fn finish(mut self) {
        let (passed, failures, skipped) = (self.passed, self.failures, self.skipped);
        let (verdict, reason) = if failures > 0 {
            ("FAIL", Some(format!("{failures} step(s) failed, {skipped} step(s) not run; crash pack could not be persisted")))
        } else if skipped > 0 {
            ("NOT-RUN", Some(format!("{skipped} step(s) not run")))
        } else { ("PASS", None) };
        let counts = [("t", "counts".to_owned()), ("n", (passed + failures + skipped).to_string()),
            ("pass", passed.to_string()), ("fail", failures.to_string()), ("not_run", skipped.to_string())];
        self.push("run.end", Value::Null, object(counts.map(|(key, value)| (key, Value::string(value))).into()),
            [verdict, "none"], None, reason.as_deref());
        let bytes = testlog::encode(&self.records).unwrap();
        assert_eq!(testlog::decode(&bytes).unwrap(), self.records);
        if let Some(path) = std::env::var_os("FPLINE_TESTLOG_OUT") { std::fs::write(path, &bytes).unwrap(); }
        assert_eq!(failures, 0, "authz scenario failed; inspect the structured log");
    }
}

#[test]
fn authz_world_principal_scenario() {
    let registry = registry();
    let mut log = Log::new(&registry);
    let operator = std::env::var("FPLINE_RUNNER_OPERATOR").unwrap_or_else(|_| "unrecorded".into());
    let model = std::env::var("FPLINE_RUNNER_MODEL_FAMILY").unwrap_or_else(|_| "unrecorded".into());
    log.record("run.start", None, &format!("library-test;operator={operator};model_family={model};qualification=unclaimed"), None, false);
    let session = registry.bind_session(context(&registry, "ingester", SHADOW,
        ActorKind::Service, Function::Neither, Surface::Service)).unwrap();
    log.record("source.compiled_matches_checkout", Some("unchanged"), &moved(&compiled(), &checkout()), None, false);
    log.record("principal.authenticate_shadowpublic", Some("ingester"), session.principal_id().as_str(), None, false);
    log.record("world.show", Some(SHADOW), &session.world_show().world.to_string(), None, false);
    log.record("principal.show", Some("Neither;roles=0"),
        &format!("{};roles={}", session.function().as_str(), session.principal_show().roles.len()), None, false);
    for token in [SIM, SHADOW, "sho.fixture.12345", LIVE] {
        log.record("world.roundtrip", Some(token), &world(token).to_string(), None, false);
    }
    // The same wire key with only its world segment changed.
    let key = |token: &str| IdempotencyKey::parse(&format!("fpline1:{token}:pkt:C001060:page700:FY2025:g0")).unwrap();
    let own = key(SHADOW);
    log.record("key.own_world", Some("Ok(())"),
        &format!("{:?}", session.require_world(registry.pin(), own.world())), None, false);
    for (step, token) in [("negative.foreign_world_key", SIM), ("negative.same_mode_other_dep_key", "shp.other"),
        ("negative.live_world_key", LIVE)] {
        let foreign = key(token);
        assert_eq!((foreign.family(), foreign.scope(), foreign.subject(), foreign.time_coordinate(), foreign.generation()),
            (own.family(), own.scope(), own.subject(), own.time_coordinate(), own.generation()));
        log.negative(step, 305, session.require_world(registry.pin(), foreign.world()));
    }
    log.negative("negative.gym_only_verb_in_shadow", 305, session.require_mode(registry.pin(), &[Mode::Gym]));
    let scheduler = scheduler(&registry);
    log.negative("negative.role_not_held", 306, scheduler.require_role(registry.pin(), &world(SIM),
        &role(RoleKind::Scheduler, "SYS-B", None)).map(|_| ()));
    let human_mcp = registry.bind_session(context(&registry, "scheduler", LIVE,
        ActorKind::Human, Function::Transmission, Surface::Mcp)).unwrap();
    log.negative("negative.mcp_mint_surface", 309, human_mcp.require_interactive_human(registry.pin(), &[Mode::Live]));
    let check = Command::new("python3").arg(PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/check_independence.py")).output().unwrap();
    let observed = String::from_utf8(check.stdout).unwrap();
    if check.status.code() == Some(2) {
        log.record("static.authz_independence", None, observed.trim(), None, true);
    } else {
        log.record("static.authz_independence", Some("true"), &check.status.success().to_string(), None, false);
    }
    log.finish();
}

#[test]
fn a_checkout_that_moved_after_the_build_is_named() {
    let built = compiled();
    assert_eq!(moved(&built, &built), "unchanged");
    let mut later = built.clone();
    later.get_mut(SESSION.0).unwrap().push(b'\n');
    assert_eq!(moved(&built, &later), "session.rs");
    later.insert("mint.rs".into(), Vec::new());
    later.remove("error.rs");
    assert_eq!(moved(&built, &later), "error.rs,mint.rs,session.rs");
}

#[test]
fn e2e_script_uses_the_cargo_test_executable() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = std::env::temp_dir().join(format!("fpline-authz-{}-{}.ndjson", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    let result = Command::new("bash").arg(root.join("tests/e2e/authz_world_principal"))
        .env("FPLINE_AUTHZ_TEST_BIN", std::env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &output).output().unwrap();
    assert!(result.status.success(), "{}\n{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    // The script's own validator read these bytes, not a copy this test made.
    let bytes = std::fs::read(output).unwrap();
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert!(stdout.contains(&format!("log_digest={}", digest(&bytes))), "{stdout}");
    let records = testlog::decode(&bytes).unwrap();
    assert_eq!(records.first().unwrap().get("step").unwrap().as_str(), Some("run.start"));
    assert_eq!(records.last().unwrap().get("step").unwrap().as_str(), Some("run.end"));
    assert!(records.iter().all(|r| r.get("gate") == Some(&Value::Null)));
    let verdicts: Vec<_> = records.iter().map(|r| r.get("verdict").unwrap().as_str().unwrap()).collect();
    assert!(!verdicts.contains(&"FAIL"));
    let (end, steps) = verdicts.split_last().unwrap();
    assert_eq!(*end, if steps.contains(&"NOT-RUN") { "NOT-RUN" } else { "PASS" });
}
