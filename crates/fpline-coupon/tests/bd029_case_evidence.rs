#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! Downstream BD-042 validation and BD-024 storage of BD-029 evidence.
//! Keep the coupon dependency out of the lab. A saved run can be imported
//! by passing its parent log as FPLINE_BD029_SOURCE.

use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{ValidationContext, append_validated_log, trace_digest_bytes};
use fpline_formats::testlog::{self, Record, Value};
use fpline_object::CasStore;
use fpline_registry::profile::{self, Value as Toml};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const CATALOG: &str = include_str!("../../../fixtures/lab/protocol-faults.toml");
const BASIC: &[u8] = include_bytes!("../../../fixtures/lab/basic-schedules/manifest.toml");
const ORACLES: &[u8] = include_bytes!("../../../fixtures/lab/oracles-asupersync-0.7.0.toml");
const STEPS: [&str; 8] = [
    "run.start",
    "ci.seed_matrix_0_999",
    "basic_schedule.writer_restart",
    "basic_schedule.projection_restart",
    "basic_schedule.harvest_cancellation",
    "replay.planted_failing_seed_777",
    "dpor.sample_boundary_coverage",
    "run.end",
];

struct Catalog {
    controls: BTreeMap<String, Vec<ControlId>>,
    recipes: Vec<(String, String, String)>,
}

impl Catalog {
    fn read() -> Self {
        let doc = profile::parse(CATALOG).expect("registered protocol fixtures");
        let Toml::Array(rows) = &doc["recipe"] else {
            panic!("recipe array required")
        };
        let mut controls: BTreeMap<String, Vec<ControlId>> = BTreeMap::new();
        let mut recipes = Vec::new();
        for row in rows {
            let Toml::Table(fields) = row else {
                panic!("recipe table required")
            };
            let text = |name: &str| {
                let Toml::Str(s) = &fields[name] else {
                    panic!("missing {name}")
                };
                s.clone()
            };
            assert_eq!(fields["ci_matrix"], Toml::Bool(true));
            let (id, class, control) = (text("id"), text("class"), text("control"));
            if class != "none" {
                let group = controls.entry(class.clone()).or_default();
                let key = ControlId::new(control.clone());
                if !group.contains(&key) {
                    group.push(key);
                }
            }
            recipes.push((id.replace('-', "_"), class, control));
        }
        assert_eq!(recipes.len(), 20);
        Self { controls, recipes }
    }
}

impl FaultLibrary for Catalog {
    fn library_digest(&self) -> Digest {
        hash(CATALOG.as_bytes())
    }
    fn has_class(&self, class: &str) -> bool {
        self.controls.contains_key(class)
    }
    fn controls(&self, class: &str) -> &[ControlId] {
        self.controls.get(class).map_or(&[], Vec::as_slice)
    }
    fn trials(&self, class: &str) -> u32 {
        u32::from(self.has_class(class))
    }
    fn kind(&self, class: &str) -> Option<MutationKind> {
        self.has_class(class).then_some(MutationKind::Deterministic)
    }
}

fn pin(d: Digest) -> String {
    format!("blake3:{}", d.to_hex())
}

fn context(catalog: &Catalog) -> ValidationContext<'_> {
    let mut fixture = Hasher::new();
    for bytes in [CATALOG.as_bytes(), BASIC, ORACLES] {
        fixture.update(hash(bytes).as_bytes());
    }
    ValidationContext {
        expected_inputs: BTreeMap::from([
            (
                "stack_lock".into(),
                pin(hash(include_bytes!("../../../franken-stack.lock"))),
            ),
            (
                "registry".into(),
                pin(hash(include_bytes!("../../../registries/budgets.toml"))),
            ),
            ("fixtures".into(), pin(fixture.finalize())),
            ("mutation_library".into(), pin(catalog.library_digest())),
        ]),
        fault_library: Some(catalog),
        ..ValidationContext::default()
    }
}

fn read(path: &Path) -> Vec<u8> {
    assert!(fs::metadata(path).expect("existing lab log").len() <= testlog::MAX_LOG_BYTES as u64);
    fs::read(path).expect("read lab log")
}

fn text<'a>(row: &'a Record, key: &str) -> &'a str {
    row.get(key).and_then(Value::as_str).expect("text field")
}

fn store(raw: &[u8], trace: &str, cas: &mut CasStore, ctx: &ValidationContext<'_>) {
    assert_eq!(
        pin(trace_digest_bytes(raw).expect("rebuild canonical trace")),
        trace
    );
    let receipt = append_validated_log(raw, cas, ctx).expect("BD-042 citation validation");
    assert_eq!(receipt.raw_log_digest, pin(hash(raw)));
    assert_eq!(receipt.trace_digest, trace);
    assert_eq!(
        receipt.restore_verified(cas, ctx).expect("CAS readback"),
        raw
    );
    println!(
        "BD-029 CAS {} raw {} trace {} report {}",
        receipt.log_digest,
        receipt.raw_log_digest,
        receipt.trace_digest,
        receipt.validator_report_digest
    );
}

#[test]
fn all_ci_cases_survive_citation_validation_and_cas_readback() {
    let scratch = std::env::var_os("BIG_SCRATCH").map_or_else(std::env::temp_dir, PathBuf::from);
    let started_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = scratch.join(format!("bd029-cas-{}-{started_ns}", std::process::id()));
    fs::create_dir(&dir).expect("private lab artifacts");
    let catalog = Catalog::read();
    let mut cas = CasStore::open(dir.join("cas")).expect("BD-024 CAS");
    let (fixture, _) = cas
        .put_bytes(CATALOG.as_bytes())
        .expect("store registered library");
    println!(
        "BD-029 fault library {} CAS {} in {}",
        pin(catalog.library_digest()),
        pin(fixture.root),
        dir.display()
    );
    let parent = if let Some(path) = std::env::var_os("FPLINE_BD029_SOURCE") {
        PathBuf::from(path)
    } else {
        let path = dir.join("parent.ndjson");
        fpline_lab::e2e::emit_e2e_log(
            &path,
            100,
            &format!("BD-029.coupon.{started_ns}"),
            "2026-12-21T00:00:00.000Z",
        )
        .expect("emit a real lab run");
        path
    };
    let bytes = read(&parent);
    let rows = testlog::decode(&bytes).expect("canonical parent log");
    assert_eq!(rows.len(), STEPS.len());
    for (row, expected) in rows.iter().zip(STEPS) {
        assert_eq!(text(row, "bead"), "BD-029");
        assert_eq!(text(row, "step"), expected);
        assert_eq!(text(row, "verdict"), "PASS");
    }
    let base = rows[0].get("inputs").unwrap();
    let code = base.get("commit").unwrap();
    let pins = rows[1].get("inputs").unwrap();
    let parent_id = hash(text(&rows[0], "run_id").as_bytes()).to_hex();
    let mut count = 0;
    for first in (0..1000).step_by(100) {
        let role = format!("ci_{first:03}_{:03}", first + 99);
        let mut name = parent.as_os_str().to_owned();
        name.push(format!(".{role}.ndjson"));
        let range = read(Path::new(&name));
        let mut ctx = context(&catalog);
        let run_id = format!("BD-029.ci.{first:03}.{parent_id}");
        let mut lines = range.split_inclusive(|b| *b == b'\n');
        let start = Record::decode_line(lines.next().unwrap()).unwrap();
        let end = Record::decode_line(lines.next_back().unwrap()).unwrap();
        for (row, step) in [(&start, "run.start"), (&end, "run.end")] {
            assert_eq!(text(row, "run_id"), run_id);
            assert_eq!(text(row, "step"), step);
            assert_eq!(text(row, "verdict"), "PASS");
            assert_eq!(row.get("inputs"), Some(base));
        }
        for seed in first..first + 100 {
            for (id, class, control) in &catalog.recipes {
                let row =
                    Record::decode_line(lines.next().expect("every recipe at each seed")).unwrap();
                let step = format!("ci.{seed:03}.{id}");
                assert_eq!(text(&row, "step"), step);
                assert_eq!(text(&row, "bead"), "BD-029");
                assert_eq!(text(&row, "verdict"), "PASS");
                assert_eq!(
                    row.get("seed"),
                    Some(&fpline_lab::SeedTag::Lab(seed).to_value())
                );
                assert_eq!(row.get("inputs").unwrap().get("code"), Some(code));
                let fault = row.get("fault").unwrap();
                if class == "none" {
                    assert_eq!(fault, &Value::Null);
                    assert_eq!(text(&row, "decision"), "admitted");
                } else {
                    assert_eq!(text(&row, "decision"), "caught");
                    assert_eq!(
                        fault.get("class").and_then(Value::as_str),
                        Some(class.as_str())
                    );
                    assert_eq!(
                        fault.get("control").and_then(Value::as_str),
                        Some(control.as_str())
                    );
                    assert!(ctx.require_fault_steps.insert(step));
                }
                count += 1;
            }
        }
        assert!(lines.next().is_none());
        assert_eq!(ctx.require_fault_steps.len(), 1900);
        store(
            &range,
            pins.get(&role)
                .and_then(Value::as_str)
                .expect("parent trace"),
            &mut cas,
            &ctx,
        );
    }
    assert_eq!(count, 20_000);
    let mut ctx = context(&catalog);
    ctx.require_fault_steps = STEPS[2..6]
        .iter()
        .map(|s| (*s).to_owned())
        .collect::<BTreeSet<_>>();
    let parent_trace = pin(trace_digest_bytes(&bytes).unwrap());
    store(&bytes, &parent_trace, &mut cas, &ctx);
    ctx.expected_inputs
        .insert("fixtures".into(), pin(hash(b"changed fixture")));
    assert!(append_validated_log(&bytes, &mut cas, &ctx).is_err());
}
