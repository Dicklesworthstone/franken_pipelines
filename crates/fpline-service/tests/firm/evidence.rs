//! BD-138. Check every projected right, refusal and acquisition in the CAS witness.
use super::witness::{self, Suite, ValidationContext, text, value};
use super::*;
const SCRIPT: &str = "tests/e2e/bd138_cr_pilot.sh";
const BEAD: &str = "BD-138";
const GATE: &str = "GATE-CAP-01";
const STAGE: &str = "GATE-CAP-01/M4/posted-index";
const FILES: &[witness::Source] = witness::inputs! {
    "harness" => "tests/e2e/firm_pilot.py", include_bytes!("../../../../tests/e2e/firm_pilot.py");
    "driver" => "tests/e2e/bd138_cr_pilot.py", include_bytes!("../../../../tests/e2e/bd138_cr_pilot.py");
    "script" => "tests/e2e/bd138_cr_pilot.sh", include_bytes!("../../../../tests/e2e/bd138_cr_pilot.sh");
    "s03" => "fixtures/wp15/keystone_committed_design.csv", include_bytes!("../../../../fixtures/wp15/keystone_committed_design.csv");
    "series" => "crates/fpline-harvest/tests/cer_common/mod.rs", include_bytes!("../../../../crates/fpline-harvest/tests/cer_common/mod.rs");
    "test" => "crates/fpline-service/tests/e2e_bd_138.rs", include_bytes!("../../../../crates/fpline-service/tests/e2e_bd_138.rs");
    "liquids" => "crates/fpline-service/tests/firm/liquids.rs", include_bytes!("../../../../crates/fpline-service/tests/firm/liquids.rs");
    "evidence" => "crates/fpline-service/tests/firm/evidence.rs", include_bytes!("../../../../crates/fpline-service/tests/firm/evidence.rs");
    "tranche" => "crates/fpline-firm/src/tranche.rs", include_bytes!("../../../../crates/fpline-firm/src/tranche.rs");
    "oil" => "crates/fpline-service/src/firm/cer.rs", include_bytes!("../../../../crates/fpline-service/src/firm/cer.rs");
    "right_schema" => "crates/fpline-cli/catalog/firm-right-show.schema.json", include_bytes!("../../../../crates/fpline-cli/catalog/firm-right-show.schema.json");
    "events_schema" => "crates/fpline-cli/catalog/firm-event-list.schema.json", include_bytes!("../../../../crates/fpline-cli/catalog/firm-event-list.schema.json");
};

// All failure classes have distinct applicability. A refusal on one host
// cannot satisfy a missing disclosure control or a different host.
const FAULTS: &[(&str, &str, u16)] = &[
    ("key", "keyless", 342),
    ("archive", "route", 340),
    ("filer", "filer_scope", 242),
    ("expiry", "expiry", 151),
    ("substitution", "receipt", 614),
    ("field", "series", 344),
    ("unknown", "terms", 340),
    ("missing", "coverage", 201),
    ("future", "anchor", 208),
    ("narrow", "value_only", 344),
    ("revoked", "disclosure", 344),
    ("revoked_future", "cut_disclosure", 344),
    ("revoked_right", "right_disclosure", 344),
];
fn cases(slot: &str) -> impl Iterator<Item = (&'static str, &'static str, u16)> {
    FAULTS
        .iter()
        .copied()
        .filter(move |(name, _, _)| match *name {
            "field" => slot == "s03",
            "expiry" => slot == "s01",
            _ => slot != "s03",
        })
}
fn cli_steps(slot: &str, n: usize) -> Vec<String> {
    let mut names = vec![format!("exec.{slot}.list")];
    for i in 0..n {
        names.push(format!("exec.{slot}.page{i}"));
        names.push(format!("exec.{slot}.right{i}"));
    }
    names.push(format!("exec.{slot}.repeat"));
    for name in [
        "unknown",
        "missing",
        "future",
        "narrow",
        "revoked",
        "revoked_future",
        "revoked_right",
    ] {
        names.push(format!("fault.{slot}_{name}"));
    }
    names
}
fn check(bytes: &[u8], traces: &[(&str, &Trace)], ctx: &ValidationContext<'_>) -> Check {
    let records = fpline_formats::testlog::decode(bytes)?;
    assert_eq!(fpline_formats::testlog::encode(&records)?, bytes);
    let mut lines = std::str::from_utf8(bytes)?.lines();
    let mut read = |name: &str| -> Check<V> {
        let r = json(lines.next().ok_or("truncated BD-138 log")?.as_bytes())?;
        assert_eq!(text(&r, "bead"), BEAD);
        assert_eq!(text(&r, "step"), name);
        assert_eq!(text(&r, "verdict"), "PASS");
        Ok(r)
    };
    read("run.start")?;
    let help = read("exec.help")?;
    assert_eq!(text(value(&help, "exec"), "bin"), "fplined");
    assert_eq!(value(value(&help, "exec"), "exit"), &V::unsigned(0));
    for &(slot, trace) in traces {
        let fault = |name: &str| cases(slot).find(|(k, _, _)| *k == name);
        let mut steps = trace
            .steps
            .iter()
            .map(|(name, n, _)| {
                let step = if fault(name).is_some() {
                    format!("fault.{slot}_{name}")
                } else {
                    format!("ingest.{slot}.{name}")
                };
                (step, *n)
            })
            .collect::<Vec<_>>();
        if slot != "s03" {
            for name in cli_steps(slot, 3) {
                let code = cases(slot)
                    .find(|(k, _, _)| name == format!("fault.{slot}_{k}"))
                    .map_or(0, |t| t.2);
                steps.push((name, u64::from(code)));
            }
        }
        for (step, expected) in steps {
            let r = read(&step)?;
            assert_eq!(text(&r, "gate"), GATE);
            assert_eq!(text(&r, "stage"), STAGE);
            assert_eq!(text(&r, "cmp"), "eq");
            assert_eq!(value(&r, "tolerance_id"), &V::Null);
            assert_eq!(text(value(&r, "seed"), "kind"), "lab");
            assert_eq!(text(value(&r, "seed"), "value"), "138");
            assert_eq!(text(value(&r, "expected"), "src"), "spec:BD-138");
            for label in ["expected", "observed"] {
                assert_eq!(text(value(&r, label), "t"), "int");
                assert_eq!(text(value(&r, label), "v"), expected.to_string());
            }
            let inputs = value(&r, "inputs");
            assert_eq!(text(inputs, slot), ctx.expected_inputs[slot]);
            assert_eq!(
                text(inputs, "snapshot"),
                format!("blake3:{}", trace.snapshot.unwrap())
            );
            for (idx, id) in trace.facts.iter().enumerate() {
                assert_eq!(
                    text(inputs, &format!("ff_{idx:03}")),
                    format!("blake3:{id}")
                );
            }
            let code = if let Some(class) = step.strip_prefix("fault.") {
                let (_, control, code) = cases(slot)
                    .find(|(k, _, _)| class == format!("{slot}_{k}"))
                    .unwrap();
                assert_eq!(text(&r, "decision"), "caught");
                assert_eq!(text(value(&r, "fault"), "class"), class);
                assert_eq!(text(value(&r, "fault"), "control"), control);
                assert_eq!(
                    text(value(&r, "refusal"), "code"),
                    format!("FPLINE-REF-{code}")
                );
                assert_eq!(u64::from(code), expected);
                code
            } else {
                assert_eq!(text(&r, "decision"), "accepted");
                assert_eq!(value(&r, "refusal"), &V::Null);
                assert_eq!(value(&r, "fault"), &V::Null);
                0
            };
            if ctx.require_exec_steps.contains(&step) {
                let exec = value(&r, "exec");
                assert_eq!(text(exec, "bin"), "fpline");
                assert_eq!(
                    text(exec, "envelope_event"),
                    if code > 0 { "refusal" } else { "result" }
                );
                assert_eq!(
                    value(exec, "exit"),
                    &V::unsigned(match code {
                        0 => 0,
                        1..=299 => 3,
                        _ => 7,
                    })
                );
            } else {
                assert_eq!(value(&r, "exec"), &V::Null);
            }
        }
    }
    read("run.end")?;
    assert!(lines.next().is_none());
    Ok(())
}

#[test]
fn frozen_capacity_rights_across_the_cli() -> Check {
    let suite = Suite {
        number: "138",
        script: SCRIPT,
        files: FILES,
        fixtures: &["s01", "s02", "s03", "tariff", "p313"],
        slots: &["s01", "s02", "s03"],
        faults: |slot| cases(slot).collect(),
        cli_steps: |slot| cli_steps(slot, 3),
        canaries: &[
            "C000516",
            "C000060",
            "C900001",
            "C900002",
            "west.invalid",
            "north.invalid",
            "Basin, One",
            "Example One",
            "Synthetic tariff",
            "Fixture Operator",
            "Keystone",
        ],
    };
    suite.run(
        |cas, work| {
            let liquid = liquids::run(cas)?;
            let hosts = [
                Host::new(West, &private(work, "s01"), None),
                Host::new(North, &private(work, "s02"), None),
            ];
            Ok((hosts, vec![("s03", liquid)]))
        },
        check,
        |store, roots| {
            let raw = store.verify_object(roots["s03"])?;
            let provenance = raw
                .provenance
                .ok_or("lost CER raw provenance during deduplication")?;
            assert_eq!(
                provenance.source_key,
                cer_common::capture(liquids::CSV, 1, 0).source_key
            );
            assert_eq!(provenance.parser_id, fpline_harvest::cer::CER_OIL_PARSER_ID);
            assert_eq!(raw.raw_sha256, sha256_bytes(liquids::CSV));
            Ok(())
        },
    )
}
