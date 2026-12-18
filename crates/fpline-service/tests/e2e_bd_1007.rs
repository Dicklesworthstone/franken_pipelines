//! Service-level synthetic replay. Independently calculated pins arrive apart
//! from the packets. Trench anchor objects and source limits are built here.
#![cfg(feature = "m1")]
#![forbid(unsafe_code)]
use fpline_claim::{Ceiling, Label, Restriction};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_formats::{QtyParts, trench_m1::MeasVintageDelta};
use fpline_formats::{
    json::{Value as V, encode_sorted, parse},
    testlog,
};
use fpline_ledger::{Anchor, ContextHead, ContextId};
use fpline_service::decision_evidence::{Admission, Allocation, Measurement, Origin, Scope, Stage};
use fpline_time::{GasDay, Instant, TimeEvidence, TimeSource};
use std::{collections::BTreeMap, fs, io::Read, path::Path, process::Command};

fn day(s: &str) -> GasDay {
    fpline_time::chicago::resolve_chicago_gas_day(s.parse().unwrap())
        .unwrap()
        .1
}

fn measurement(
    point: &str,
    n: usize,
    units: i128,
    label: Label,
    ceiling: Ceiling,
) -> (Digest, Measurement) {
    let vintage = (n - 1) as u32;
    let v = MeasVintageDelta {
        claim_id: format!("clm_{point}_{n}"),
        point_id: point.into(),
        gas_day: "2026-03-07".into(),
        vintage,
        supersedes_vintage: vintage.checked_sub(1),
        quantity: QtyParts {
            mantissa: units * 100,
            scale: 2,
            source_scale: 2,
            reporting_scale: 2,
            kind: "Dth".into(),
            basis: "dry1".into(),
            currency: None,
        },
        heating_value: None,
        source_cas_digest: hash(format!("root{point}{n}").as_bytes()),
        correction_reason: (vintage > 0).then(|| "revised".into()),
    };
    let frame = v.encode().unwrap();
    (
        hash(&frame),
        Measurement {
            frame,
            recorded: n as u64,
            label,
            ceiling,
        },
    )
}

#[test]
fn elapsed_hours_follow_the_calendar_even_at_month_end() {
    for (s, start, end, hours) in [
        ("2026-03-07", 1772895600, 1772978400, 23),
        ("2026-10-31", 1793455200, 1793545200, 25),
    ] {
        let d = day(s);
        assert_eq!(d.span().start().unix_seconds(), start);
        assert_eq!(d.span().end().unix_seconds(), end);
        assert_eq!(d.hours().unwrap(), hours);
        let next = day(&d.date().checked_add_days(1).unwrap().to_string());
        assert_eq!(d.span().end(), next.span().start());
    }
}

fn anchor(n: u64, tz: Digest) -> Anchor {
    let head = |ctx: ContextId| ContextHead {
        seq: n,
        digest: hash(format!("{}{n}", ctx.as_str()).as_bytes()),
    };
    Anchor {
        anchor_id: format!("anc_{n:016x}"),
        contexts: [ContextId::CellPost, ContextId::CellMeas]
            .into_iter()
            .map(|k| (k, head(k)))
            .collect(),
        commit_record_head: hash(format!("head{n}").as_bytes()),
        state_roots: BTreeMap::new(),
        registry_epoch: 1,
        schema_epoch: 1,
        policy_epoch: 1,
        tz_snapshot: tz,
        stack_lock_digest: hash(b"synthetic-stack"),
        code_rev: "BD-1007".into(),
        record_time: TimeEvidence::new(
            TimeSource::Manual,
            Instant::from_unix_seconds(1773000000 + 86400 * n as i64),
            Some(0),
        )
        .unwrap(),
    }
}

fn object<const N: usize>(entries: [(&str, V); N]) -> V {
    V::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}

fn path(a: &Allocation) -> V {
    let origin = match a.origin {
        Origin::Observed => "observed",
        Origin::Estimated => "estimated",
        Origin::Derived => "derived",
    };
    let stop = a.stop.as_ref().map_or_else(
        || "complete".into(),
        |s| {
            let stage = match s.at {
                Stage::Outbox => "outbox",
                Stage::Entry => "entry",
                Stage::Certificate => "certificate",
            };
            format!("{stage}/{}", s.reason)
        },
    );
    let pin = |p: Option<Digest>| p.map_or_else(|| "absent".to_owned(), Digest::to_hex);
    V::Array(
        [
            a.source.clone(),
            origin.into(),
            a.source_digest.to_hex(),
            a.destination.clone(),
            a.agreement.clone(),
            a.tracker.clone(),
            a.dth.to_string(),
            a.workpaper.to_hex(),
            pin(a.outbox),
            pin(a.entry),
            pin(a.certificate),
            stop,
        ]
        .into_iter()
        .map(V::string)
        .collect(),
    )
}

fn replay(input: &V) -> Result<V, &'static str> {
    let day = day("2026-03-07");
    let world = WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap();
    let scope = Scope {
        world: &world,
        book: "BOOK1",
        fork: "fork1",
        day: &day,
        basis: "dry1",
    };
    let anchors = [
        anchor(1, day.snapshot().digest()),
        anchor(2, day.snapshot().digest()),
    ];
    let V::Array(packets) = input.get("packets").unwrap() else {
        panic!("packets")
    };
    let V::Array(pins) = input.get("pins").unwrap() else {
        panic!("pins")
    };
    let cuts: Vec<_> = pins
        .iter()
        .zip(&anchors)
        .enumerate()
        .map(|(i, (pin, anchor))| {
            let n = i + 1;
            let label = if n == 1 {
                Label::new([Restriction::Internal]).unwrap()
            } else {
                Label::public()
            };
            Admission {
                anchor,
                revision_digest: Digest::parse_hex(pin.as_str().unwrap()).unwrap(),
                sources: BTreeMap::from([
                    measurement("M", n, if n == 1 { 6 } else { 5 }, label, Ceiling::Measured),
                    measurement(
                        "N",
                        n,
                        if n == 1 { 4 } else { 3 },
                        Label::public(),
                        Ceiling::Uncalibrated,
                    ),
                ]),
            }
        })
        .collect();
    let bytes = packets
        .iter()
        .map(|v| encode_sorted(v).unwrap())
        .collect::<Vec<_>>();
    let bytes = bytes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let history = scope.replay(&bytes, &cuts)?;
    let canonical = history
        .iter()
        .map(|rev| rev.canonical.as_slice())
        .collect::<Vec<_>>();
    let again = scope.replay(&canonical, &cuts)?;
    let mut out = Vec::new();
    for (r, decoded) in history.iter().zip(again) {
        assert_eq!(r.canonical, decoded.canonical);
        assert_eq!(hash(&r.canonical), decoded.revision_digest);
        assert_eq!(r.allocations().len(), 4);
        let forward = ["M", "N"]
            .into_iter()
            .flat_map(|id| r.forward(id))
            .map(path)
            .collect();
        let backward = ["A", "B"]
            .into_iter()
            .flat_map(|id| r.backward(id))
            .map(path)
            .collect();
        out.push(object([
            ("digest", V::string(r.revision_digest.to_hex())),
            ("anchor", V::string(r.anchor.to_hex())),
            (
                "previous",
                V::string(r.predecessor.map_or_else(|| "start".into(), Digest::to_hex)),
            ),
            ("restricted", V::Bool(!r.label.is_public())),
            ("ceiling", V::string(format!("{:?}", r.ceiling))),
            ("forward", V::Array(forward)),
            ("backward", V::Array(backward)),
        ]));
    }
    Ok(V::Array(out))
}

#[test]
#[ignore = "invoked on each packet by bd_1007.sh"]
fn explain_decision() {
    let mut buf = vec![];
    std::io::stdin().take(65537).read_to_end(&mut buf).unwrap();
    assert!(buf.len() <= 65536);
    let input = parse(&buf).unwrap();
    let answer = replay(&input).unwrap_or_else(|field| object([("refused", V::string(field))]));
    println!(
        "BD1007_JSON:{}",
        String::from_utf8(encode_sorted(&answer).unwrap()).unwrap()
    );
}

#[test]
fn replay_decision_revisions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let probe = std::env::current_exe().unwrap();
    let run = Command::new("bash")
        .current_dir(&root)
        .arg("tests/e2e/bd_1007.sh")
        .env("BD1007_PROBE", &probe)
        .env(
            "BD1007_PROBE_DIGEST",
            hash(&fs::read(&probe).unwrap()).to_hex(),
        )
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&run.stderr),
        String::from_utf8_lossy(&run.stdout)
    );
    let report = parse(&run.stdout).unwrap();
    let word = |k: &str| report.get(k).and_then(V::as_str).unwrap();
    let bytes = fs::read(root.join(word("log_path"))).unwrap();
    assert_eq!(
        word("log_digest"),
        format!("blake3:{}", hash(&bytes).to_hex())
    );
    let rows = testlog::decode(&bytes).unwrap();
    let mut trace = vec![];
    let mut steps = vec![];
    let mut refused = vec![];
    for row in &rows {
        trace.extend(row.encode_trace_line().unwrap());
        assert_eq!(row.get("verdict").and_then(V::as_str), Some("PASS"));
        if matches!(row.get("exec"), Some(V::Object(_))) {
            let step = row.get("step").and_then(V::as_str).unwrap();
            steps.push(step);
            if matches!(row.get("refusal"), Some(V::Object(_))) {
                refused.push(step);
            }
        }
    }
    assert_eq!(
        word("trace_digest"),
        format!("blake3:{}", hash(&trace).to_hex())
    );
    assert_eq!(word("verdict"), "PASS");
    assert_eq!(&steps[..3], ["original", "corrected", "permutation"]);
    assert_eq!(refused, steps[3..]);
    assert_eq!(steps.len(), 35);
    assert_eq!(rows.len(), steps.len() + 2);
}
