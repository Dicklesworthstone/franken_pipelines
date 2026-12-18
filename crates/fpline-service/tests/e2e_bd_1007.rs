//! Service-level synthetic replay. Independently calculated pins arrive apart
//! from the packets. Trench anchor objects and source limits are built here.
#![cfg(feature = "m1")]
#![forbid(unsafe_code)]
use fpline_claim::{Ceiling, Label, Restriction};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_formats::{QtyParts, trench_m1::MeasVintageDelta};
use fpline_formats::{
    json::{Value as V, encode_sorted, parse},
    testlog,
};
use fpline_ledger::{Anchor, ContextHead, ContextId};
use fpline_service::decision_evidence::{Admission, Allocation, Measurement, Origin, Scope, Stage};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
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

fn anchor(n: u64, serial: u64, tz: Digest) -> Anchor {
    let head = |ctx: ContextId| ContextHead {
        seq: n,
        digest: hash(format!("{}{n}", ctx.as_str()).as_bytes()),
    };
    Anchor {
        anchor_id: format!("anc_{serial:016}"),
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

// Install the two dynamic fields only after the node publishes the cut.
fn bind(template: &V, anchor: &Anchor, previous: Option<Digest>) -> Vec<u8> {
    let V::Object(mut row) = template.clone() else {
        panic!("template")
    };
    for (key, value) in &mut row {
        match key.as_str() {
            "anchor" => *value = V::string(anchor.digest().to_hex()),
            "predecessor" => *value = previous.map_or(V::Null, |d| V::string(d.to_hex())),
            _ => {}
        }
    }
    encode_sorted(&V::Object(row)).unwrap()
}

// Use the shadow writer for physical measurements and real OB-CLOSE
// transitions for the posting cut. Commercial pins are synthetic inputs.
fn retained(templates: &[V], pins: &[V]) -> Result<V, &'static str> {
    use std::{
        collections::BTreeSet,
        time::{SystemTime, UNIX_EPOCH},
    };
    let world = WorldId::parse("sho.deplocal.1").unwrap();
    let dir = std::env::temp_dir().join(format!(
        "decision-replay-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let open = || {
        ServiceNode::open(
            ProcessRole::Daemon,
            &dir,
            world.clone(),
            *hash(b"synthetic decision session").as_bytes(),
            None,
        )
        .unwrap()
    };
    let mut node = open();
    let credential = node.sessions_mut().issue(
        "operator-local",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let request = |verb: &str, args| ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: None,
    };
    assert_eq!((templates.len(), pins.len()), (2, 2));
    let mut anchors = Vec::new();
    let mut admissions = Vec::new();
    let mut packets = Vec::new();
    let mut previous = None;
    for (i, template) in templates.iter().enumerate() {
        assert_eq!(
            hash(&encode_sorted(template).unwrap()).to_hex(),
            pins[i].as_str().unwrap()
        );
        let V::Array(rows) = template.get("sources").unwrap() else {
            panic!("sources")
        };
        let mut sources = BTreeMap::new();
        for row in rows {
            let point = row.get("id").unwrap().as_str().unwrap();
            let dth = row.get("dth").unwrap().as_str().unwrap();
            let mut args = BTreeMap::from([
                ("point_id".into(), J::string(point)),
                ("gas_day".into(), J::string("2026-03-07")),
                (
                    "claim_id".into(),
                    J::string(format!("clm_{point}_{}", i + 1)),
                ),
                ("vintage".into(), J::unsigned(i as u64)),
                ("qty_basis".into(), J::string("dry1")),
                ("qty_scale".into(), J::unsigned(2)),
                ("qty_mantissa".into(), J::string(format!("{dth}00"))),
            ]);
            if i > 0 {
                args.insert("correction_reason".into(), J::string("revised"));
            }
            let reply = node.dispatch(request("meas.vintage.commit", args));
            assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
            let batch = node
                .ledger()
                .batches_for(ContextId::CellMeas)
                .last()
                .unwrap();
            let frame = batch.deltas[0].payload.clone();
            let label = if i == 0 && point == "M" {
                Label::new([Restriction::Internal]).unwrap()
            } else {
                Label::public()
            };
            let ceiling = if point == "M" {
                Ceiling::Measured
            } else {
                Ceiling::Uncalibrated
            };
            sources.insert(
                hash(&frame),
                Measurement {
                    frame,
                    recorded: batch.seq,
                    label,
                    ceiling,
                },
            );
        }
        let close = node.dispatch(request(
            "meas.close.commit",
            BTreeMap::from([
                ("period".into(), J::string("2026-03")),
                ("vintage".into(), J::unsigned(i as u64)),
                (
                    "physical_status".into(),
                    J::string(if i == 0 { "provisional" } else { "finalized" }),
                ),
            ]),
        ));
        assert_eq!(close.exit, ExitCode::Ok, "{}", close.human);
        assert_eq!(close.envelope.data()["ob_close_recorded"], J::Bool(true));
        let id = close.envelope.anchor().unwrap();
        let archive = fs::read(dir.join("ops").join(format!("{id}.json"))).unwrap();
        let (_, anchor) =
            fpline_ledger::anchor::decode_stored_anchor_json(&archive, id, &world.to_string())
                .unwrap();
        assert_eq!(anchor.contexts[&ContextId::CellPost].seq, (i + 1) as u64);
        let packet = bind(template, &anchor, previous);
        previous = Some(hash(&packet));
        packets.push(packet);
        anchors.push(anchor);
        admissions.push(sources);
    }
    drop(node);
    let node = open();
    let gas_day = day("2026-03-07");
    let scope = Scope {
        world: &world,
        book: "BOOK1",
        fork: "fork1",
        day: &gas_day,
        basis: "dry1",
    };
    let cuts: Vec<_> = admissions
        .into_iter()
        .enumerate()
        .map(|(i, sources)| Admission {
            anchor: &anchors[i],
            revision_digest: hash(&packets[i]),
            sources,
        })
        .collect();
    let bytes: Vec<_> = packets.iter().map(Vec::as_slice).collect();
    let result = round_trip(&scope, &bytes, &cuts, Some(&node))?;
    // Re-pinning an older ticket at the newer anchor is valid offline,
    // but the retained ledger knows that it has been superseded.
    let stale = bind(&templates[0], &anchors[1], None);
    let mut cut = cuts.into_iter().next().unwrap();
    cut.anchor = &anchors[1];
    cut.revision_digest = hash(&stale);
    let old = [cut];
    scope.replay(&[&stale], &old).unwrap();
    assert_eq!(
        node.replay_retained_decision(&scope, &[&stale], &old)
            .unwrap_err(),
        "stale"
    );
    Ok(result)
}

fn replay(input: &V) -> Result<V, &'static str> {
    let V::Array(packets) = input.get("packets").unwrap() else {
        panic!("packets")
    };
    let V::Array(pins) = input.get("pins").unwrap() else {
        panic!("pins")
    };
    if input.get("retained") == Some(&V::Bool(true)) {
        return retained(packets, pins);
    }
    let day = day("2026-03-07");
    let world = WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap();
    let scope = Scope {
        world: &world,
        book: "BOOK1",
        fork: "fork1",
        day: &day,
        basis: "dry1",
    };
    let V::Array(schedule) = input.get("cuts").unwrap() else {
        panic!("cuts")
    };
    let anchors: Vec<_> = schedule
        .iter()
        .map(|row| {
            let V::Array(fields) = row else {
                panic!("cut parameters")
            };
            let [V::Number(head), V::Number(serial), V::Number(source)] = fields.as_slice() else {
                panic!("cut parameters")
            };
            (
                anchor(
                    head.parse().unwrap(),
                    serial.parse().unwrap(),
                    day.snapshot().digest(),
                ),
                source.parse::<usize>().unwrap(),
            )
        })
        .collect();
    assert_eq!(pins.len(), anchors.len());
    let cuts: Vec<_> = pins
        .iter()
        .zip(&anchors)
        .map(|(pin, (anchor, source))| {
            let n = *source;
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
    round_trip(&scope, &bytes, &cuts, None)
}

fn round_trip(
    scope: &Scope<'_>,
    bytes: &[&[u8]],
    cuts: &[Admission<'_>],
    node: Option<&ServiceNode>,
) -> Result<V, &'static str> {
    let history = match node {
        Some(node) => node.replay_retained_decision(scope, bytes, cuts)?,
        None => scope.replay(bytes, cuts)?,
    };
    let canonical = history
        .iter()
        .map(|rev| rev.canonical.as_slice())
        .collect::<Vec<_>>();
    let again = scope.replay(&canonical, cuts)?;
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
    assert_eq!(
        &steps[..6],
        [
            "original",
            "corrected",
            "permutation",
            "retained",
            "posted",
            "same_second"
        ]
    );
    assert_eq!(
        &steps[6..10],
        ["reverse_cut", "renamed", "reused", "reallocated"]
    );
    assert_eq!(refused, steps[6..]);
    assert_eq!(steps.len(), 42);
    assert_eq!(rows.len(), steps.len() + 2);
}
