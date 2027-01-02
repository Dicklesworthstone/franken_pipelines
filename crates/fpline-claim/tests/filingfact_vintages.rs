//! Synthetic library scenario for BD-035; no real filing or gate qualification.
mod common;
mod filing_common;
mod records_common;

use common::{digest, energy, interval, scope, time};
use filing_common as fc;
use fpline_claim::*;
use fpline_time::{AvailabilityTime, SupportedTime};
use fpline_units::{formats::testlog::{self, Record, Value}, hash};
use records_common::{disclosure, known, legal_spec};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    time::{Instant as Stopwatch, SystemTime, UNIX_EPOCH},
};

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
    assert!(out.status.success(), "testlog needs the actual source checkout commit");
    let head = String::from_utf8(out.stdout).unwrap().trim().to_owned();
    assert_eq!(head.len(), 40);
    assert!(head.bytes().all(|b| b.is_ascii_hexdigit()));
    head
}

fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: fc::world(), context: scope("synthetic-filing-context"),
        principal: scope("synthetic-original-decider"),
        observation_policy: digest("BD-035 synthetic frozen observation policy"),
    }
}
fn admission(sequence: u64, ordinal: u32, at: i64) -> FilingAdmission {
    FilingAdmission {
        sequence, ordinal, available_to_decider: AvailabilityTime::at(time(at)),
        witness: digest(&format!("BD-035 synthetic receipt {sequence}/{ordinal}")),
        restrictions: fc::restrictions(),
    }
}
fn admitted(fact: &FilingFact, sequence: u64, ordinal: u32, at: i64) -> AdmittedFilingFact {
    AdmittedFilingFact {
        fact: fact.clone(), admission: admission(sequence, ordinal, at), public_proof: None,
    }
}
fn revision(a: &FilingFact, b: &FilingFact, sequence: u64, ordinal: u32) -> FilingRevision {
    FilingRevision {
        predecessor: a.id().clone(), successor: b.id().clone(), source_sha256: fc::source(),
        admission: admission(sequence, ordinal, 21), public_proof: None,
    }
}
fn query(cell: FilingCell, sequence: u64, at: i64) -> FilingQuery {
    FilingQuery {
        cell, policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(at))),
        cut: known(sequence, at), parser: fc::parser("v1"),
        mode: FilingReadMode::Operational, require_fact: None,
    }
}
fn selected(history: &FilingHistory, query: &FilingQuery) -> Result<FilingSelection, FilingQueryError> {
    let reader = disclosure(&fc::world(), false);
    match history.project(query, &reader.context()).unwrap() {
        Projected::Visible(result) => result,
        hidden => panic!("synthetic public fixture was hidden: {hidden:?}"),
    }
}
fn amount(history: &FilingHistory, query: &FilingQuery) -> i128 {
    fc::amount(selected(history, query).unwrap().fact())
}
fn page_fact(page: &str, value: i128, vintage: FilingVintage, published: i64) -> FilingFact {
    let (mut spec, act) = fc::fixture(value, vintage, published);
    spec.key.cell = fc::cell(page, "synthetic-receipts");
    fc::build(spec, &act)
}

fn typed(text: &str, expected: bool) -> Value {
    let mut fields = vec![("t".into(), Value::string("str")), ("v".into(), Value::string(text))];
    if expected { fields.push(("src".into(), Value::string("spec:BD-035;synthetic-library-scenario"))); }
    Value::Object(fields)
}
fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn input_digest(bytes: &[u8]) -> String { format!("blake3:{}", hash(bytes)) }

struct Log {
    records: Vec<Record>,
    timestamp: String,
    run_id: String,
    source_commit: String,
    start: Stopwatch,
    inputs: BTreeMap<String, String>,
    failures: usize,
}
impl Log {
    fn new() -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source_commit = source_commit_or_snapshot(&root);
        // FMT-TESTLOG-1 ts carries milliseconds (testlog::is_valid_ts, since BD-959). macOS's date has no %3N.
        let date = Command::new("python3").args(["-I", "-c",
            "import datetime as d; print(d.datetime.now(d.timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.%f')[:-3] + 'Z')"])
            .output().unwrap();
        assert!(date.status.success(), "testlog timestamp capture failed");
        let timestamp = String::from_utf8(date.stdout).unwrap().trim().to_owned();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let inputs = BTreeMap::from([
            ("commit".into(), input_digest(source_commit.as_bytes())),
            ("fixtures".into(), input_digest(fc::SOURCE_BYTES)),
            ("scenario".into(), input_digest(include_bytes!("filingfact_vintages.rs"))),
            ("stack_lock".into(), input_digest(include_bytes!("../../../franken-stack.lock"))),
            // Snapshot metadata only: this filing query consumes no transform registry row.
            ("transform_registry_snapshot".into(), input_digest(include_bytes!("../../../registries/transforms.toml"))),
        ]);
        Self {
            records: Vec::new(), timestamp,
            run_id: format!("BD-035.{}.{}", std::process::id(), now.as_nanos()),
            source_commit, start: Stopwatch::now(), inputs, failures: 0,
        }
    }
    fn record(&mut self, step: &str, expected: Option<&str>, observed: &str, refusal: Option<u16>) {
        let passed = expected.is_none_or(|value| value == observed);
        if !passed { self.failures += 1; }
        // Fixed ASCII keys and algorithm:hex digests, sorted by the input BTreeMap.
        let inputs_json = format!("{{{}}}", self.inputs.iter()
            .map(|(key, value)| format!("\"{key}\":\"{value}\"")).collect::<Vec<_>>().join(","));
        let mut fields: BTreeMap<_, _> = testlog::KEYS.into_iter()
            .map(|key| (key.to_owned(), Value::Null)).collect();
        for (key, value) in [
            ("schema", testlog::SCHEMA), ("ts", &self.timestamp), ("run_id", &self.run_id),
            ("bead", "BD-035"), ("step", step),
            ("verdict", if passed { "PASS" } else { "FAIL" }),
            ("decision", if refusal.is_some() { "refused" } else { "accepted" }),
            ("cmp", if expected.is_some() { "eq" } else { "none" }),
        ] { fields.insert(key.into(), Value::string(value)); }
        fields.insert("seq".into(), Value::unsigned(self.records.len() as u64));
        fields.insert("seed".into(), object(vec![
            ("kind", Value::string("fixture")), ("value", Value::string("BD-035-synthetic")),
        ]));
        fields.insert("inputs".into(), Value::Object(self.inputs.iter()
            .map(|(key, value)| (key.clone(), Value::string(value))).collect()));
        fields.insert("inputs_digest".into(), Value::string(input_digest(inputs_json.as_bytes())));
        fields.insert("expected".into(), expected.map_or(Value::Null, |value| typed(value, true)));
        fields.insert("observed".into(), typed(observed, false));
        fields.insert("elapsed_ms".into(), Value::Number(format!("{}.0", self.start.elapsed().as_millis())));
        if let Some(code) = refusal {
            let title = match code {
                201 => "NoClaimInDomain", 207 => "Conflicted",
                208 => "AvailabilityLookahead", 221 => "VintageUnspecified",
                _ => "UnexpectedRefusal",
            };
            fields.insert("refusal".into(), object(vec![
                ("code", Value::string(format!("FPLINE-REF-{code:03}"))),
                ("title", Value::string(title)),
            ]));
        }
        // gate and exec remain null: no gate qualification or CLI receipt is claimed.
        self.records.push(Record::from_fields(fields).unwrap());
    }
    fn negative(&mut self, step: &str, expected: u16, result: Result<FilingSelection, FilingQueryError>) {
        let actual = result.err().and_then(|error| error.refusal_code());
        let observed = actual.map_or_else(|| "accepted-or-untyped-error".to_owned(), |code| code.to_string());
        self.record(step, Some(&expected.to_string()), &observed, actual);
    }
    fn finish(mut self) {
        let failures = self.failures;
        self.record("run.end", Some("0"), &failures.to_string(), None);
        let bytes = testlog::encode(&self.records).unwrap();
        assert_eq!(testlog::decode(&bytes).unwrap(), self.records);
        if let Some(path) = std::env::var_os("FPLINE_TESTLOG_OUT") {
            std::fs::write(path, bytes).unwrap();
        }
        assert_eq!(failures, 0, "filing vintage scenario failed; inspect its structured log");
    }
}

#[test]
fn filingfact_vintages_scenario() {
    let mut log = Log::new();
    let operator = std::env::var("FPLINE_RUNNER_OPERATOR").unwrap_or_else(|_| "unrecorded".into());
    let model = std::env::var("FPLINE_RUNNER_MODEL_FAMILY").unwrap_or_else(|_| "unrecorded".into());
    log.record("run.start", None, &format!(
        "library-test;source_commit={};operator={operator};model_family={model};synthetic;qualification=unclaimed",
        log.source_commit,
    ), None);

    // Northwest-shaped partial amendment: synthetic pages 521 and 331 change;
    // page 520 remains untouched. These values are not real Northwest evidence.
    let originals: Vec<_> = [("520", 10), ("521", 20), ("331", 30)].into_iter()
        .map(|(page, value)| page_fact(page, value, FilingVintage::OriginallyFiled, 11)).collect();
    let old = FilingHistory::from_admitted(decision_scope(), originals.iter().enumerate()
        .map(|(n, fact)| admitted(fact, 1, n as u32, 11)).collect(), vec![], vec![]).unwrap();
    log.record("ingest.original", Some("3"), &originals.len().to_string(), None);
    let old_request = query(fc::cell("521", "synthetic-receipts"), 1, 40);
    let before = selected(&old, &old_request).unwrap();

    let replacements: Vec<_> = [("521", 21), ("331", 31)].into_iter()
        .map(|(page, value)| page_fact(page, value, FilingVintage::Resubmitted(1), 21)).collect();
    let history = old.append_admitted(
        replacements.iter().enumerate().map(|(n, fact)| admitted(fact, 2, n as u32, 21)).collect(),
        replacements.iter().enumerate().map(|(n, fact)| revision(&originals[n + 1], fact, 3, n as u32)).collect(),
        vec![],
    ).unwrap();
    log.record("ingest.resubmission", Some("2"), &replacements.len().to_string(), None);
    let mut original_query = query(fc::cell("521", "synthetic-receipts"), 3, 40);
    original_query.policy = Some(FilingVintagePolicy::AsOriginallyFiled);
    let original_521 = amount(&history, &original_query);
    original_query.cell = fc::cell("331", "synthetic-receipts");
    log.record("query.as_originally_filed", Some("20,30"), &format!(
        "{original_521},{}", amount(&history, &original_query)), None);
    log.record("query.latest_as_known", Some("before=20;after=21;unchanged520=10;changed331=31"), &format!(
        "before={};after={};unchanged520={};changed331={}",
        amount(&history, &query(fc::cell("521", "synthetic-receipts"), 3, 20)),
        amount(&history, &query(fc::cell("521", "synthetic-receipts"), 3, 21)),
        amount(&history, &query(fc::cell("520", "synthetic-receipts"), 3, 40)),
        amount(&history, &query(fc::cell("331", "synthetic-receipts"), 3, 40)),
    ), None);
    let after = selected(&history, &old_request).unwrap();
    // Compare the complete selected record and fingerprint, not a claimed wire codec.
    log.record("query.old_anchor_bytes", Some("selection=true;raw=true;fact=true;fingerprint=true"), &format!(
        "selection={};raw={};fact={};fingerprint={}", before == after,
        before.fact().raw_token().as_bytes() == after.fact().raw_token().as_bytes(),
        before.fact().digest() == after.fact().digest(),
        before.selection_digest() == after.selection_digest(),
    ), None);

    // RM26-shaped workpaper choice: two synthetic reporting windows stand in
    // for 2019 and 2024. The order records the original older input even though
    // a newer issuer amendment exists. No real order or cost total is asserted.
    let (mut old_spec, old_act) = fc::fixture(19, FilingVintage::OriginallyFiled, 14);
    old_spec.key.cell.form = FilingForm::Form6;
    let oil_old = fc::build(old_spec.clone(), &old_act);
    let (mut amended_spec, amended_act) = fc::fixture(29, FilingVintage::Amended(1), 25);
    amended_spec.key.cell = old_spec.key.cell.clone();
    let oil_amended = fc::build(amended_spec, &amended_act);
    let (mut current_spec, current_act) = fc::fixture(24, FilingVintage::OriginallyFiled, 24);
    current_spec.key.cell = old_spec.key.cell.clone();
    current_spec.key.cell.period = FilingPeriod::Duration(interval(200, 300));
    let oil_current_cell = current_spec.key.cell.clone();
    let oil_current = fc::build(current_spec, &current_act);
    let mut order_spec = legal_spec(&fc::world(), 26, LegalStatus::Final { judicial_review_pending: false });
    order_spec.kind = LegalKind::Order;
    order_spec.instrument.identity = scope("synthetic-rm26-shaped-order");
    order_spec.provenance.sources.insert(fc::source());
    order_spec.input_restrictions.insert(RecordInputId::Source(fc::source()), fc::restrictions());
    let order = LegalFact::from_admitted_act(order_spec, &Label::public()).unwrap();
    let order_id = order.id();
    let mut oil_edge = revision(&oil_old, &oil_amended, 5, 0);
    oil_edge.admission.available_to_decider = AvailabilityTime::at(time(25));
    let history = history.append_admitted(vec![
        admitted(&oil_old, 4, 0, 14), admitted(&oil_amended, 4, 1, 25), admitted(&oil_current, 4, 2, 24),
    ], vec![oil_edge], vec![FilingOrderInputs {
        order, inputs: [oil_old.id().clone(), oil_current.id().clone()].into_iter().collect(),
        admission: admission(6, 0, 27), public_proof: None,
    }]).unwrap();
    let mut order_query = query(old_spec.key.cell.clone(), 6, 40);
    order_query.policy = Some(FilingVintagePolicy::AsUsedBy(order_id));
    let older_input = selected(&history, &order_query).unwrap();
    order_query.cell = oil_current_cell;
    let current_input = selected(&history, &order_query).unwrap();
    log.record("query.as_used_by_order", Some("2019=19;2024=24;exact_ids=true;latest2019=29"), &format!(
        "2019={};2024={};exact_ids={};latest2019={}",
        fc::amount(older_input.fact()), fc::amount(current_input.fact()),
        older_input.fact().id() == oil_old.id() && current_input.fact().id() == oil_current.id(),
        amount(&history, &query(old_spec.key.cell.clone(), 6, 40)),
    ), None);

    old_spec.value = FilingValue::quantity(&energy(190)).unwrap();
    old_spec.extraction = fc::parser("v2");
    let corrected = FilingFact::reextract(
        &oil_old, old_spec.clone(), &old_act, &fc::restrictions(), &Label::public(),
    ).unwrap();
    let history = history.append_admitted(vec![admitted(&corrected, 7, 0, 35)], vec![], vec![]).unwrap();
    let mut corrected_query = query(old_spec.key.cell.clone(), 7, 40);
    corrected_query.policy = Some(FilingVintagePolicy::AsOriginallyFiled);
    corrected_query.parser = fc::parser("v2");
    let correction = selected(&history, &corrected_query).unwrap();
    log.record("negative.parser_as_vintage",
        Some("vintage_unchanged=true;raw_unchanged=true;source_unchanged=true;supersedes=true;value=190"), &format!(
        "vintage_unchanged={};raw_unchanged={};source_unchanged={};supersedes={};value={}",
        correction.fact().key().vintage == FilingVintage::OriginallyFiled,
        correction.fact().raw_token() == older_input.fact().raw_token(),
        correction.fact().source_sha256() == older_input.fact().source_sha256(),
        correction.fact().supersedes_extraction() == Some(oil_old.id()), fc::amount(correction.fact()),
    ), None);
    order_query.cell = old_spec.key.cell.clone();
    order_query.cut = known(7, 40);
    let still_original = selected(&history, &order_query).unwrap();
    log.record("query.order_parser_pin", Some("true"),
        &(still_original.fact().id() == oil_old.id()).to_string(), None);
    order_query.parser = fc::parser("v2");
    log.negative("negative.order_parser_substitution", 201, selected(&history, &order_query));

    let mut missing_policy = query(fc::cell("520", "synthetic-receipts"), 7, 40);
    missing_policy.policy = None;
    log.negative("negative.no_policy", 221, selected(&history, &missing_policy));
    let a = fc::make_fact(10, FilingVintage::OriginallyFiled, 11);
    let b = fc::make_fact(11, FilingVintage::Resubmitted(1), 21);
    let mut straddling = admitted(&b, 2, 0, 21);
    straddling.admission.available_to_decider =
        AvailabilityTime::Supported(SupportedTime::new(time(19), time(21)).unwrap());
    let uncertain = FilingHistory::from_admitted(decision_scope(),
        vec![admitted(&a, 1, 0, 11), straddling], vec![revision(&a, &b, 3, 0)], vec![]).unwrap();
    let mut forced = query(fc::cell("520", "synthetic-receipts"), 3, 20);
    forced.require_fact = Some(b.id().clone());
    log.negative("negative.straddle", 208, selected(&uncertain, &forced));
    let unordered = FilingHistory::from_admitted(decision_scope(),
        vec![admitted(&a, 1, 0, 11), admitted(&b, 2, 0, 21)], vec![], vec![]).unwrap();
    log.negative("negative.unordered", 207,
        selected(&unordered, &query(fc::cell("520", "synthetic-receipts"), 2, 40)));
    log.finish();
}

#[cfg(unix)]
fn log_path(kind: &str) -> PathBuf {
    std::env::temp_dir().join(format!("fpline-filing-{kind}-{}-{}.ndjson", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))
}
#[cfg(unix)]
fn script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/filingfact_vintages")
}
#[test]
#[cfg(unix)]
fn e2e_script_uses_the_precompiled_test_executable() {
    let output = log_path("scenario");
    let result = Command::new("bash").arg(script())
        .env("FPLINE_FILINGFACT_TEST_BIN", std::env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &output).output().unwrap();
    assert!(result.status.success(), "{}\n{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    let records = testlog::decode(&std::fs::read(output).unwrap()).unwrap();
    assert_eq!(records.first().unwrap().get("step").unwrap().as_str(), Some("run.start"));
    assert_eq!(records.last().unwrap().get("step").unwrap().as_str(), Some("run.end"));
    assert!(records.iter().all(|r| r.get("gate") == Some(&Value::Null)));
    assert!(records.iter().all(|r| r.get("exec") == Some(&Value::Null)));
    assert!(records.iter().all(|r| r.get("verdict").unwrap().as_str() == Some("PASS")));
    for code in [201, 207, 208, 221] {
        let expected = format!("FPLINE-REF-{code}");
        assert!(records.iter().any(|r| r.get("refusal").and_then(|v| v.get("code"))
            .and_then(Value::as_str) == Some(expected.as_str())));
    }
}
#[test]
#[cfg(unix)]
fn e2e_script_rejects_a_failed_binary_without_creating_a_log() {
    let output = log_path("failed");
    let result = Command::new("bash").arg(script())
        .env("FPLINE_FILINGFACT_TEST_BIN", "/bin/false")
        .env("FPLINE_TESTLOG_OUT", &output).output().unwrap();
    assert!(!result.status.success());
    assert!(!output.exists(), "the adapter must never manufacture a log");
}
