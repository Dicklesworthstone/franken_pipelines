//! Service-level synthetic replay. Independently calculated pins arrive apart
//! from the packets. Trench anchor objects and source limits are built here.
#![cfg(feature = "m1")]
#![forbid(unsafe_code)]
use fpline_claim::{Ceiling, Label, Restriction};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_fa_bridge::{
    ChartOfAccounts, EntryClass, OutboxBody, OutboxDocument, OutboxKey, PostEntry, PostingLine,
    Side, WorkpaperBinding, month, parse_civil_date_strict,
};
use fpline_formats::{QtyParts, trench_m1::MeasVintageDelta};
use fpline_formats::{
    json::{Value as V, encode_sorted, parse},
    testlog,
};
use fpline_ledger::{Anchor, ContextHead, ContextId};
use fpline_money::UsdMoney;
use fpline_object::merkle::build_merkle_layout;
use fpline_service::decision_evidence::{
    Admission, Allocation, EvidenceRef, Explanation, Measurement, Origin, Scope, Stage,
};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
use fpline_time::{GasDay, Instant, TimeEvidence, TimeSource};
use fpline_units::{Rational, rational::format_rational};
use std::{collections::BTreeMap, fs, io::Read, path::Path, process::Command};

fn day(s: &str) -> GasDay {
    fpline_time::chicago::resolve_chicago_gas_day(s.parse().unwrap())
        .unwrap()
        .1
}

// Meter observations are independent of the decision packet under test.
// In the fractional case M reports hundredths and N reports thousandths.
fn observation(input: &V, point: &str, n: usize) -> (i128, u8) {
    let fractional = input.get("fractional") == Some(&V::Bool(true));
    match (point, fractional, n) {
        ("M", false, 1) => (600, 2),
        ("N", false, 1) => (400, 2),
        ("M", false, 2) => (500, 2),
        ("N", false, 2) => (300, 2),
        ("M", true, 1) => (625, 2),
        ("N", true, 1) => (3750, 3),
        ("M", true, 2) => (525, 2),
        ("N", true, 2) => (2750, 3),
        _ => panic!("missing independent meter observation"),
    }
}

fn meter_root(point: &str, claim: &str, vintage: u32, mantissa: i128, scale: u8) -> Digest {
    let raw = format!(
        "fpline.meas.evidence/1|claim={claim}|point={point}|day=2026-03-07|v={vintage}|qty={mantissa}e-{scale}:Dth:dry1"
    );
    build_merkle_layout(raw.as_bytes()).root
}

fn measurement(
    input: &V,
    point: &str,
    n: usize,
    label: Label,
    ceiling: Ceiling,
) -> (Digest, Measurement) {
    let vintage = (n - 1) as u32;
    let (mantissa, scale) = observation(input, point, n);
    let claim_id = if point == "N" && input.get("reuse_claim") == Some(&V::Number(n.to_string())) {
        "clm_M_1".into()
    } else {
        format!("clm_{point}_{n}")
    };
    // Construct an independent admission. Never copy a purported evidence
    // root, frame digest or measurement from the allocation under test.
    let fault = input.get("wrong_evidence").and_then(V::as_str);
    let source_cas_digest = match (point, n, fault) {
        ("N", 2, Some("peer")) => meter_root("M", "clm_M_2", 1, 500, 2),
        ("N", 2, Some("prior")) => meter_root("N", "clm_N_1", 0, 400, 2),
        ("N", 2, Some("claim")) => meter_root(point, "clm_other", vintage, mantissa, scale),
        ("N", 2, Some("precision")) => {
            meter_root(point, &claim_id, vintage, mantissa * 10, scale + 1)
        }
        ("N", 2, Some("quantity")) => meter_root(point, &claim_id, vintage, mantissa + 1, scale),
        _ => meter_root(point, &claim_id, vintage, mantissa, scale),
    };
    let v = MeasVintageDelta {
        claim_id,
        point_id: point.into(),
        gas_day: "2026-03-07".into(),
        vintage,
        supersedes_vintage: vintage.checked_sub(1),
        quantity: QtyParts {
            mantissa,
            scale,
            source_scale: scale,
            reporting_scale: scale,
            kind: "Dth".into(),
            basis: "dry1".into(),
            currency: None,
        },
        heating_value: None,
        source_cas_digest,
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
            format_rational(a.dth),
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

// Compare the complete reverse index to the independent packet oracle
// without repeating many copies of each edge in the test log.
fn trace_digest(revision: &Explanation) -> V {
    let mut refs = BTreeMap::new();
    for row in revision.allocations() {
        for (name, pin, kind) in [
            (
                "content",
                Some(row.source_digest),
                EvidenceRef::Measurement as fn(Digest) -> EvidenceRef,
            ),
            ("cas", Some(row.source_cas), EvidenceRef::Cas),
            ("clause", Some(row.clause), EvidenceRef::Clause),
            ("price", Some(row.price), EvidenceRef::Price),
            ("approval", Some(row.approval), EvidenceRef::Approval),
            ("workpaper", Some(row.workpaper), EvidenceRef::Workpaper),
            ("outbox", row.outbox, EvidenceRef::Outbox),
            ("entry", row.entry, EvidenceRef::Entry),
            ("certificate", row.certificate, EvidenceRef::Certificate),
        ] {
            if let Some(pin) = pin {
                refs.insert(format!("{name}:{}", pin.to_hex()), kind(pin));
            }
        }
        assert!(
            revision
                .trace(EvidenceRef::Entry(row.source_digest))
                .next()
                .is_none()
        );
    }
    let mut index = Vec::new();
    for (key, reference) in refs {
        let edges = revision
            .trace(reference)
            .map(|a| {
                V::Array(vec![
                    V::string(&a.source),
                    V::string(a.source_digest.to_hex()),
                    V::string(a.source_revision.to_string()),
                    V::string(a.source_cas.to_hex()),
                    V::string(&a.uncertainty),
                    V::string(&a.destination),
                    V::string(format_rational(a.dth)),
                ])
            })
            .collect();
        index.push((key, V::Array(edges)));
    }
    V::string(hash(&encode_sorted(&V::Object(index)).unwrap()).to_hex())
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
fn retained(input: &V, templates: &[V], pins: &[V]) -> Result<V, &'static str> {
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
            let (mantissa, scale) = observation(input, point, i + 1);
            let mut args = BTreeMap::from([
                ("point_id".into(), J::string(point)),
                ("gas_day".into(), J::string("2026-03-07")),
                (
                    "claim_id".into(),
                    J::string(format!("clm_{point}_{}", i + 1)),
                ),
                ("vintage".into(), J::unsigned(i as u64)),
                ("qty_basis".into(), J::string("dry1")),
                ("qty_scale".into(), J::unsigned(u64::from(scale))),
                ("qty_mantissa".into(), J::string(mantissa.to_string())),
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
    let mut node = open();
    let gas_day = day("2026-03-07");
    let scope = Scope {
        world: &world,
        book: if input.get("books").is_some() {
            "bk_gas"
        } else {
            "BOOK1"
        },
        fork: "fork1",
        day: &gas_day,
        basis: "dry1",
    };
    let mut cuts: Vec<_> = admissions
        .into_iter()
        .enumerate()
        .map(|(i, sources)| Admission {
            anchor: &anchors[i],
            revision_digest: hash(&packets[i]),
            sources,
        })
        .collect();
    let bytes: Vec<_> = packets.iter().map(Vec::as_slice).collect();
    if input.get("books").is_some() {
        if input.get("mode").and_then(V::as_str) == Some("stale_meter") {
            let old = bind(&templates[0], &anchors[1], None);
            cuts[0].anchor = &anchors[1];
            cuts[0].revision_digest = hash(&old);
            scope.replay(&[&old], &cuts[..1]).unwrap();
            node.retained_decision(&scope, &[&old], &cuts[..1])?;
            panic!("retained decision accepted a superseded meter");
        }
        return replay_months(input, &scope, &bytes, &mut cuts, Some(&mut node));
    }
    let result = round_trip(input, &scope, &bytes, &cuts, Some(&node))?;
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

fn check_signed(input: &V, history: &[Explanation]) -> Result<(), &'static str> {
    let revision = &history[0];
    let case = input.get("signed").and_then(V::as_str).unwrap();
    let pick =
        |fault: &str, bad: &'static str, good: &'static str| if case == fault { bad } else { good };
    let world = match case {
        "document_world" | "retained_document" | "retained_shared" => "sho.deplocal.1",
        _ => "sim.w7kq2ma.3e81c0d9",
    };
    let book = pick("document_book", "BOOK2", "BOOK1");
    let period = pick("document_period", "2026-04", "2026-03");
    let date = match case {
        "document_period" => "2026-04-30",
        "document_date" => "2026-03-30",
        _ => "2026-03-31",
    };
    let paper = hash(pick("document_paper", "paperB1", "paperA1").as_bytes());
    let approval = pick("document_approval", "approvalB", "approvalA");
    let key = if case == "document_zero" {
        Digest::from_bytes([0; 32])
    } else {
        hash(b"decision test signer")
    };
    let shared = matches!(case, "shared_posting" | "retained_shared");
    let line = |account: &str, side| PostingLine {
        entity: "GasCo".into(),
        account: account.into(),
        side,
        amount: UsdMoney::new(match case {
            "document_amount" => 2001,
            _ if shared => 4000,
            _ => 2000,
        })
        .as_money(),
        dimensions: BTreeMap::new(),
        ecfr_citation: Some(format!("18 CFR Part 201 Account {account}")),
        memo: None,
    };
    let mut refs = vec![
        "wkp_A".into(),
        "policy:pol_A".into(),
        format!("ledger:{}", hash(b"ledgerA").to_hex()),
    ];
    if case != "document_unapproved" {
        refs.push(format!("approval:{approval}"));
    }
    if case == "document_ambiguous" {
        refs.push("approval:approvalB".into());
    }
    let body = OutboxBody {
        key: OutboxKey::parse(&format!(
            "fpline1:{world}:fa.rev-usage:{book}:GasCo.gas:PM{period}:g0"
        ))
        .unwrap(),
        effective_date: parse_civil_date_strict(date).unwrap(),
        principal_scope: pick("document_principal", "other", "synthetic-books").into(),
        preparer: pick("document_preparer", "other", "fplined-books").into(),
        entry_class: EntryClass::Original,
        evidence_refs: refs,
        workpaper: (case != "document_unbound").then(|| WorkpaperBinding {
            workpaper_digest: format!("blake3:{}", paper.to_hex()),
            expected_predecessor: "genesis".into(),
            compat_version: pick("document_compat", "other", "fpline.books-replay/1").into(),
        }),
        entry: Some(PostEntry {
            description: "Synthetic transportation collections".into(),
            source_workflow: None,
            lines: vec![line("131", Side::Debit), line("489.2", Side::Credit)],
        }),
    };
    let doc = OutboxDocument::seal(body, &key.to_hex()).unwrap();
    assert_eq!(
        doc.body_digest,
        input.get("body_digest").and_then(V::as_str).unwrap()
    );
    let reader = if case == "document_mac" {
        hash(b"different signer")
    } else {
        key
    };
    let mut raw = doc.encode_json().unwrap();
    if case == "document_encoding" {
        raw.push(b'\n');
    }
    let edges = revision.trace_signed_outbox(&raw, reader.as_bytes())?;
    assert_eq!(edges.len(), if shared { 4 } else { 2 });
    assert_eq!(
        edges
            .iter()
            .try_fold(Rational::ZERO, |sum, r| sum.checked_add(r.dth)),
        Ok(Rational::from_integer(if shared { 10 } else { 5 }))
    );
    for id in if shared { &["A", "B"][..] } else { &["A"][..] } {
        assert_eq!(
            edges
                .iter()
                .copied()
                .filter(|a| a.destination == *id)
                .map(path)
                .collect::<Vec<_>>(),
            revision.backward(id).map(path).collect::<Vec<_>>()
        );
    }
    if shared || case == "retained_document" {
        assert_eq!(
            history[1]
                .trace_signed_outbox(&raw, reader.as_bytes())
                .unwrap_err(),
            "outbox"
        );
    }
    Ok(())
}

struct Export {
    body: Digest,
    paper: Digest,
    recorded: String,
    bytes: Vec<u8>,
    digest: Digest,
}

fn install(node: &mut ServiceNode, input: &V, signer: Digest, local: bool) {
    let (body, digest) = if local && input.get("installed").is_some() {
        ("installed", "installed_pin")
    } else {
        ("books", "package_pin")
    };
    let package = encode_sorted(input.get(body).unwrap()).unwrap();
    let pin = Digest::parse_hex(input.get(digest).unwrap().as_str().unwrap()).unwrap();
    assert_eq!(hash(&package), pin);
    node.install_books_replay(&package, pin, *signer.as_bytes())
        .unwrap();
}

// Ask the service for its ordinary receipts and independently fetch both
// signed prefixes. Never copy the link under test out of the signed bytes.
fn exports(input: &V, world: &WorldId, signer: Digest) -> Vec<Export> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let dir = std::env::temp_dir().join(format!(
        "decision-month-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        world.clone(),
        *hash(b"decision month session").as_bytes(),
        None,
    )
    .unwrap();
    install(&mut node, input, signer, false);
    let credential = node.sessions_mut().issue(
        "reader",
        [ServiceRoleCap::OperatorRead, ServiceRoleCap::PublicRead].into(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let req = ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "books.slot.show".into(),
        args: BTreeMap::from([
            ("period".into(), J::string("2026-03")),
            ("book".into(), J::string("bk_gas")),
        ]),
        idempotency_key: None,
    };
    let reply = node.dispatch(req.clone());
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let J::Array(receipts) = &reply.envelope.data()["receipts"] else {
        panic!()
    };
    let mut cuts = vec![];
    for r in receipts
        .iter()
        .filter(|r| r.get("slot").and_then(J::as_str) == Some("om-transmission"))
    {
        let word = |key: &str| r.get(key).unwrap().as_str().unwrap();
        let mut export = req.clone();
        export
            .args
            .insert("outbox_at".into(), J::string(word("ledger")));
        export.args.insert(
            "approved_digest".into(),
            J::string(word("workpaper_digest")),
        );
        let reply = node.dispatch(export);
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let data = reply.envelope.data();
        let bytes = fpline_envelope::json::encode(&data["outbox"]).unwrap();
        let digest = Digest::parse_hex(data["outbox_digest"].as_str().unwrap()).unwrap();
        assert_eq!(digest, hash(&bytes));
        cuts.push(Export {
            body: Digest::parse_hex(word("body_digest").strip_prefix("blake3:").unwrap()).unwrap(),
            paper: Digest::parse_hex(word("workpaper_digest")).unwrap(),
            recorded: word("ledger").into(),
            bytes,
            digest,
        });
    }
    assert_eq!(cuts.len(), 2);
    assert_ne!(cuts[0].body, cuts[1].body);
    cuts
}

fn field_mut<'a>(v: &'a mut V, key: &str) -> &'a mut V {
    let V::Object(fields) = v else { panic!() };
    &mut fields.iter_mut().find(|(k, _)| k == key).unwrap().1
}

fn replay_months(
    input: &V,
    scope: &Scope<'_>,
    packets: &[&[u8]],
    cuts: &mut [Admission<'_>],
    mut retained: Option<&mut ServiceNode>,
) -> Result<V, &'static str> {
    let mode = input.get("mode").unwrap().as_str().unwrap();
    let signer = hash(b"decision monthly signer");
    let journal = exports(input, scope.world, signer);
    if let Some(node) = retained.as_deref_mut() {
        install(node, input, signer, true);
    }
    let templates = scope.replay(packets, cuts).unwrap();
    let mut previous = None;
    let mut linked = Vec::new();
    for ((template, cut), source) in templates.iter().zip(cuts.iter_mut()).zip(&journal) {
        let mut packet = parse(&template.canonical).unwrap();
        *field_mut(&mut packet, "predecessor") =
            previous.map_or(V::Null, |pin: Digest| V::string(pin.to_hex()));
        let V::Array(destinations) = field_mut(&mut packet, "destinations") else {
            panic!()
        };
        for row in destinations {
            if mode == "partial" && row.get("id").unwrap().as_str() == Some("B") {
                continue;
            }
            *field_mut(row, "outbox") = V::string(source.body.to_hex());
            *field_mut(row, "missing") =
                object([("at", V::string("entry")), ("reason", V::string("pending"))]);
            if mode == "wrong_approval" {
                *field_mut(row, "approval") = V::string(hash(b"wrong mandate").to_hex());
            }
            if mode == "wrong_paper" {
                *field_mut(row, "workpaper") = V::string(hash(source.paper.as_bytes()).to_hex());
            }
        }
        let bytes = encode_sorted(&packet).unwrap();
        cut.revision_digest = hash(&bytes);
        previous = Some(cut.revision_digest);
        linked.push(bytes);
    }
    let bytes = linked.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let history = scope.replay(&bytes, cuts).unwrap();
    let chart = ChartOfAccounts::part201_accruals().unwrap();
    let other = WorldId::parse("sho.deplocal.1").unwrap();
    let mut months = vec![];
    let mut proofs = vec![];
    for (i, revision) in history.iter().enumerate() {
        let selected = match mode {
            "superseded" => &journal[1],
            "later" => &journal[0],
            _ => &journal[i],
        };
        let expected = month::Expected {
            digest: if mode == "wrong_pin" {
                journal[1].digest
            } else {
                selected.digest
            },
            world: if mode == "world" { &other } else { scope.world },
            book: if mode == "book" { "bk_oil" } else { scope.book },
            entity: "GasCo",
            period: if mode == "period" {
                "2026-04"
            } else {
                "2026-03"
            },
            recorded: &selected.recorded,
            workpaper: selected.paper,
        };
        if mode == "superseded" && i == 0 {
            // The exact old request is authentic and still in the archive.
            let full =
                month::verify(&selected.bytes, &expected, &chart, signer.as_bytes()).unwrap();
            let old = full
                .documents
                .iter()
                .find(|d| d.body_digest == format!("blake3:{}", journal[0].body))
                .unwrap();
            assert_eq!(
                revision
                    .trace_signed_outbox(&old.encode_json().unwrap(), signer.as_bytes())
                    .unwrap()
                    .len(),
                4
            );
        }
        let key = if mode == "wrong_key" {
            hash(b"other signer")
        } else {
            signer
        };
        let mut local;
        let result = if let Some(node) = retained.as_deref_mut() {
            // Both packages have valid signatures, the same world, chart,
            // signer and cents. Only the second local approval differs.
            if mode == "foreign" {
                let offline = revision
                    .trace_signed_month(&selected.bytes, &expected, &chart, key.as_bytes())
                    .unwrap();
                assert_eq!(offline.postings.len(), 1);
            }
            let mut roles = std::collections::BTreeSet::from([ServiceRoleCap::PublicRead]);
            if mode != "public" {
                roles.insert(ServiceRoleCap::OperatorRead);
            }
            let credential = node.sessions_mut().issue(
                "reader",
                roles,
                CallerSurface::InteractiveHuman,
                "fplined",
                501,
            );
            let req = ServiceRequest {
                credential,
                peer_uid: 501,
                audience: "fplined".into(),
                verb: if mode == "verb" {
                    "books.book.list"
                } else {
                    "books.slot.show"
                }
                .into(),
                args: BTreeMap::from([
                    ("period".into(), J::string("2026-03")),
                    ("book".into(), J::string("bk_gas")),
                    ("outbox_at".into(), J::string(&selected.recorded)),
                    (
                        "approved_digest".into(),
                        J::string(if mode == "selector" {
                            journal[1].paper.to_hex()
                        } else {
                            selected.paper.to_hex()
                        }),
                    ),
                ]),
                idempotency_key: None,
            };
            local = node.retained_decision(scope, &bytes[..=i], &cuts[..=i])?;
            assert_eq!(local.explanation().canonical, revision.canonical);
            assert_eq!(local.explanation().anchor, cuts[i].anchor.digest());
            assert!(!local.explanation().label.is_public());
            assert_eq!(local.explanation().ceiling, Ceiling::Uncalibrated);
            let read = local.trace_month(req, &expected, &chart, key.as_bytes());
            match (mode, i) {
                ("foreign", 0) => assert!(read.is_ok(), "the original approval still matches"),
                ("foreign", 1) => assert_eq!(read.as_ref().err().copied(), Some("stale")),
                _ => {}
            }
            read?
        } else {
            revision.trace_signed_month(&selected.bytes, &expected, &chart, key.as_bytes())?
        };
        assert_eq!(result.label, &revision.label);
        assert_eq!(result.ceiling, revision.ceiling);
        let [posting] = result.postings.as_slice() else {
            panic!("expected one shared request")
        };
        assert_eq!(posting.body_digest, journal[i].body);
        let sum = |rows: &[&Allocation], stage, reason| {
            rows.iter().fold(Rational::ZERO, |total, row| {
                let stop = row.stop.as_ref().unwrap();
                assert_eq!(stop.at, stage);
                assert_eq!(stop.reason, reason);
                total.checked_add(row.dth).unwrap()
            })
        };
        let billed = sum(&posting.allocations, Stage::Entry, "pending");
        let waiting = sum(&result.awaiting_outbox, Stage::Outbox, "awaiting_dispatch");
        assert_eq!(
            posting.allocations.len() + result.awaiting_outbox.len(),
            revision.allocations().len()
        );
        let [credit, debit] = posting.request.lines.as_slice() else {
            panic!("unexpected journal legs")
        };
        assert_eq!((&*credit.account, credit.side), ("232", Side::Credit));
        assert_eq!((&*debit.account, debit.side), ("864", Side::Debit));
        assert_eq!(debit.amount, credit.amount);
        months.push(object([
            ("count", V::string(result.postings.len().to_string())),
            (
                "generation",
                V::string(posting.approval_generation.to_string()),
            ),
            ("key", V::string(posting.key.as_str())),
            ("cents", V::string(debit.amount.minor().to_string())),
            ("edges", V::string(posting.allocations.len().to_string())),
            ("dth", V::string(format_rational(billed))),
            ("pending", V::string(format_rational(waiting))),
        ]));
        proofs.push(object([
            ("body", V::string(posting.body_digest.to_hex())),
            ("anchor", V::string(revision.anchor.to_hex())),
            ("revision", V::string(revision.revision_digest.to_hex())),
            ("month", V::string(result.digest.to_hex())),
            ("trace", trace_digest(revision)),
        ]));
    }
    Ok(object([
        ("months", V::Array(months)),
        ("proofs", V::Array(proofs)),
    ]))
}

fn replay(input: &V) -> Result<V, &'static str> {
    let V::Array(packets) = input.get("packets").unwrap() else {
        panic!("packets")
    };
    let V::Array(pins) = input.get("pins").unwrap() else {
        panic!("pins")
    };
    if input.get("retained") == Some(&V::Bool(true)) {
        return retained(input, packets, pins);
    }
    let day = day("2026-03-07");
    let world = WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap();
    let scope = Scope {
        world: &world,
        book: if input.get("books").is_some() {
            "bk_gas"
        } else {
            "BOOK1"
        },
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
    let mut cuts: Vec<_> = pins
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
                    measurement(input, "M", n, label, Ceiling::Measured),
                    measurement(input, "N", n, Label::public(), Ceiling::Uncalibrated),
                ]),
            }
        })
        .collect();
    let bytes = packets
        .iter()
        .map(|v| encode_sorted(v).unwrap())
        .collect::<Vec<_>>();
    let bytes = bytes.iter().map(Vec::as_slice).collect::<Vec<_>>();
    if input.get("books").is_some() {
        return replay_months(input, &scope, &bytes, &mut cuts, None);
    }
    round_trip(input, &scope, &bytes, &cuts, None)
}

fn round_trip(
    input: &V,
    scope: &Scope<'_>,
    bytes: &[&[u8]],
    cuts: &[Admission<'_>],
    node: Option<&ServiceNode>,
) -> Result<V, &'static str> {
    let history = match node {
        Some(node) => node.replay_retained_decision(scope, bytes, cuts)?,
        None => scope.replay(bytes, cuts)?,
    };
    if input.get("signed").is_some() {
        check_signed(input, &history)?;
    }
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
        for row in r.allocations() {
            let (_, scale) = observation(input, &row.source, row.source_revision as usize);
            assert_eq!(row.meter_scale, scale);
        }
        let traced = trace_digest(r);
        assert_eq!(traced, trace_digest(&decoded));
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
            ("trace", traced),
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
        &steps[..9],
        [
            "original",
            "corrected",
            "permutation",
            "retained",
            "posted",
            "shared_report",
            "document",
            "retained_document",
            "same_second"
        ]
    );
    assert_eq!(
        &steps[9..38],
        [
            "reverse_cut",
            "renamed",
            "reused",
            "reallocated",
            "old_outbox",
            "peer_outbox",
            "old_entry",
            "peer_entry",
            "retarget_approval",
            "retarget_outbox",
            "retarget_entry",
            "drop_outbox",
            "drop_entry",
            "document_world",
            "document_book",
            "document_period",
            "document_date",
            "document_principal",
            "document_preparer",
            "document_paper",
            "document_compat",
            "document_unbound",
            "document_approval",
            "document_unapproved",
            "document_ambiguous",
            "document_amount",
            "document_mac",
            "document_zero",
            "document_encoding",
        ]
    );
    assert_eq!(
        &steps[70..81],
        [
            "mixed_scales",
            "mixed_order",
            "mixed_retained",
            "quantum",
            "thirds",
            "mixed_split",
            "mixed_join",
            "unreduced",
            "scaled_overflow",
            "mixed_reassigned",
            "mixed_meter",
        ]
    );
    assert_eq!(
        &steps[81..93],
        [
            "shared_posting",
            "shared_approval",
            "shared_outbox",
            "shared_entry",
            "shared_certificate",
            "shared_stop",
            "shared_reallocated",
            "shared_repriced",
            "shared_detached",
            "claim_peer",
            "claim_prior",
            "retained_shared",
        ]
    );
    assert_eq!(
        &steps[93..98],
        [
            "evidence_peer",
            "evidence_prior",
            "evidence_claim",
            "evidence_precision",
            "evidence_quantity",
        ]
    );
    assert_eq!(
        &steps[98..110],
        [
            "month_active",
            "month_permuted",
            "month_superseded",
            "month_later",
            "month_wrong_approval",
            "month_wrong_paper",
            "month_wrong_pin",
            "month_wrong_key",
            "month_world",
            "month_period",
            "month_book",
            "month_partial",
        ]
    );
    assert_eq!(
        &steps[110..],
        [
            "installed_active",
            "installed_foreign",
            "installed_public",
            "installed_selector",
            "installed_verb",
            "installed_wrong_pin",
            "installed_wrong_key",
            "installed_stale_meter",
            "installed_partial",
        ]
    );
    assert_eq!(
        refused,
        [
            &steps[9..70],
            &steps[73..81],
            &steps[82..92],
            &steps[93..98],
            &steps[100..109],
            &steps[111..118],
        ]
        .concat()
    );
    assert_eq!(steps.len(), 119);
    assert_eq!(rows.len(), steps.len() + 2);
}
