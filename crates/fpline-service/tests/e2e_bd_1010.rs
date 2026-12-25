//! Exercise the live dispatch and then import only the exported bytes.
#![cfg(all(unix, feature = "m1"))]
#![forbid(unsafe_code)]
mod month_replay;

use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{
    Envelope, ExitCode, JsonValue as J,
    json::{self, encode},
};
use fpline_fa_bridge::{
    ChartOfAccounts, EntryClass, OutboxBody, OutboxDocument, OutboxKey, Side,
    month::{self, Expected},
};
use fpline_formats::{
    json::{Value as V, parse},
    testlog,
};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    os::unix::fs::DirBuilderExt,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

type Map = BTreeMap<String, J>;
fn word<'a>(v: &'a J, k: &str) -> &'a str {
    v.get(k).and_then(J::as_str).unwrap()
}
fn map(v: &mut J) -> &mut Map {
    let J::Object(m) = v else { panic!() };
    m
}
fn list(v: &J) -> &[J] {
    let J::Array(l) = v else { panic!() };
    l
}
fn rows<'a>(v: &'a mut J, k: &str) -> &'a mut Vec<J> {
    let J::Array(l) = map(v).get_mut(k).unwrap() else {
        panic!()
    };
    l
}
fn obj<const N: usize>(entries: [(&str, J); N]) -> J {
    J::Object(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn open_reader(
    dir: &Path,
    input: &J,
    installation: &J,
    world: &WorldId,
    key: [u8; 32],
) -> (ServiceNode, ServiceRequest) {
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        dir,
        world.clone(),
        *hash(b"test session").as_bytes(),
        None,
    )
    .unwrap();
    let raw = encode(installation.get("package").unwrap()).unwrap();
    node.install_books_replay(
        &raw,
        Digest::parse_hex(word(installation, "pin")).unwrap(),
        key,
    )
    .unwrap();
    let fault = word(input, "fault");
    let mut roles = BTreeSet::from([ServiceRoleCap::PublicRead]);
    if fault != "public" {
        roles.insert(ServiceRoleCap::OperatorRead);
    }
    let credential = node.sessions_mut().issue(
        "reader",
        roles,
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let request = ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "books.slot.show".into(),
        idempotency_key: None,
        args: Map::from([
            ("book".into(), J::string(word(input, "book"))),
            ("period".into(), J::string(word(input, "period"))),
        ]),
    };
    (node, request)
}

fn fetch(input: &J, world: &WorldId, key: [u8; 32]) -> Result<(Envelope, Digest), J> {
    let dir = std::env::temp_dir().join(format!(
        "books1010-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let fault = word(input, "fault");
    let (mut node, mut request) = open_reader(&dir, input, input, world, key);
    let reply = node.dispatch(request.clone());
    let mut selection = Map::from([
        ("outbox_at".into(), input.get("recorded").unwrap().clone()),
        (
            "approved_digest".into(),
            input.get("approved").unwrap().clone(),
        ),
    ]);
    if fault == "public" {
        assert_eq!(reply.exit, ExitCode::Authorization);
        assert!(!reply.envelope.data().contains_key("outbox_cuts"));
    } else {
        assert_eq!(reply.exit, ExitCode::Ok);
        let cuts = list(&reply.envelope.data()["outbox_cuts"]);
        let mut pins = BTreeSet::new();
        for row in cuts {
            let pin = Digest::parse_hex(word(row, "outbox_digest")).unwrap();
            assert_ne!(pin.as_bytes(), &[0; 32]);
            assert!(pins.insert(pin));
        }
        let row = cuts
            .iter()
            .find(|c| word(c, "approved_digest") == word(input, "approved"))
            .unwrap();
        selection.insert(
            "outbox_digest".into(),
            row.get("outbox_digest").unwrap().clone(),
        );
        assert_eq!(row, &J::Object(selection.clone()));
    }
    if let Some(replacement) = input.get("replacement") {
        // Only the earlier approval ID changes. Neither workpaper digest
        // changes, even when the whole month has no journal entries.
        let mut original = request.clone();
        original.args.extend(selection.clone());
        let old = node.dispatch(original);
        assert_eq!(old.exit, ExitCode::Ok);
        assert_eq!(
            old.envelope.data()["outbox_digest"],
            selection["outbox_digest"]
        );
        drop(node);
        (node, request) = open_reader(&dir, input, replacement, world, key);
        let refreshed = node.dispatch(request.clone());
        assert_eq!(refreshed.exit, ExitCode::Ok);
        let before = list(&reply.envelope.data()["outbox_cuts"]);
        let after = list(&refreshed.envelope.data()["outbox_cuts"]);
        assert_eq!((before.len(), after.len()), (2, 2));
        for (prior, current) in before.iter().zip(after) {
            for field in ["outbox_at", "approved_digest"] {
                assert_eq!(word(prior, field), word(current, field));
            }
            assert_ne!(word(prior, "outbox_digest"), word(current, "outbox_digest"));
            // Both the historical and the current signed prefix include
            // the first approval, even when it produced no documents.
            let mut stale = request.clone();
            let J::Object(row) = prior else { panic!() };
            stale.args.extend(row.clone());
            let denied = node.dispatch(stale);
            assert_eq!(denied.exit, ExitCode::Conflict);
            assert_eq!(denied.envelope.refusal().unwrap().code(), 561);
            assert_eq!(
                denied.envelope.data(),
                &Map::from([("untrusted".into(), J::Array(Vec::new()))])
            );
        }
        let mut legacy = request.clone();
        legacy.args.extend(selection.clone());
        legacy.args.remove("outbox_digest");
        let new = node.dispatch(legacy);
        assert_eq!(new.exit, ExitCode::Ok);
        assert_ne!(
            new.envelope.data()["outbox_digest"],
            selection["outbox_digest"]
        );
        let history = |r: &Map| list(r["outbox"].get("vintages").unwrap()).to_vec();
        let a = history(old.envelope.data());
        let b = history(new.envelope.data());
        assert_eq!(a.len(), 2);
        assert_eq!(b.len(), 2);
        assert_ne!(word(&a[0], "approval"), word(&b[0], "approval"));
        for (left, right) in a.iter().zip(b.iter()) {
            for field in ["digest", "ledger", "recorded", "workpaper"] {
                assert_eq!(word(left, field), word(right, field));
            }
        }
    }
    if fault == "stale" {
        selection.insert("approved_digest".into(), J::string(hash(b"wrong").to_hex()));
    }
    if fault == "partial" {
        selection.remove("approved_digest");
    }
    match fault {
        "pin_zero" => {
            selection.insert("outbox_digest".into(), J::string("0".repeat(64)));
        }
        "pin_type" => {
            selection.insert("outbox_digest".into(), J::Bool(true));
        }
        "pin_upper" => {
            selection.insert("outbox_digest".into(), J::string("A".repeat(64)));
        }
        "pin_lone" => {
            selection.retain(|k, _| k == "outbox_digest");
        }
        _ => {}
    }
    let retained = selection.get("outbox_digest").cloned();
    request.args.extend(selection);
    if fault == "other_book" {
        // Reuse the real oil cut against the gas book installed alongside it.
        assert_eq!(word(input, "book"), "bk_oil");
        request.args.insert("book".into(), J::string("bk_gas"));
    }
    if fault == "clean" {
        // None of these packages supplies station observations.
        let mut detail = request.clone();
        detail.args.insert("station_detail".into(), J::Bool(true));
        let absent = node.dispatch(detail);
        assert_eq!(absent.exit, ExitCode::DomainLaw);
        assert_eq!(absent.envelope.refusal().unwrap().code(), 201);
        for key in ["outbox", "outbox_digest", "station_detail"] {
            assert!(!absent.envelope.data().contains_key(key));
        }
    }
    let response = node.dispatch(request.clone());
    let data = response.envelope.data();
    if matches!(fault, "clean" | "partial" | "other_book" | "stale") {
        // Preserve the original two-selector cases, including the
        // incomplete request that has only the recorded cut.
        request.args.remove("outbox_digest");
        let legacy = node.dispatch(request);
        assert_eq!(legacy.exit, response.exit);
        assert_eq!(legacy.envelope.data(), data);
        assert_eq!(
            legacy.envelope.refusal().map(|r| (r.code(), r.title())),
            response.envelope.refusal().map(|r| (r.code(), r.title()))
        );
    }
    if !matches!(response.exit, ExitCode::Ok) {
        for field in [
            "outbox",
            "outbox_digest",
            "receipts",
            "fold_digest",
            "outbox_cuts",
            "station_detail",
            "active_keys",
        ] {
            assert!(!data.contains_key(field));
        }
        let reason = match response.exit {
            ExitCode::Authorization => "unauthorized",
            ExitCode::Conflict => "stale",
            ExitCode::Usage => "incomplete selector",
            _ => panic!("unexpected refusal"),
        };
        let refusal = response
            .envelope
            .refusal()
            .expect("missing service diagnostic");
        return Err(obj([
            ("refused", J::string(reason)),
            (
                "diagnostic",
                obj([
                    (
                        "code",
                        J::string(format!("FPLINE-REF-{:03}", refusal.code())),
                    ),
                    ("title", J::string(refusal.title())),
                ]),
            ),
        ]));
    }
    assert_eq!(Some(&data["outbox_digest"]), retained.as_ref());
    assert_eq!(data["basis_state"], J::string("ShadowUncertified"));
    let out = &data["outbox"];
    assert_eq!(
        hash(&encode(out).unwrap()).to_hex(),
        data["outbox_digest"].as_str().unwrap()
    );
    let receipts = list(&reply.envelope.data()["receipts"]);
    let docs = list(out.get("documents").unwrap());
    assert!(receipts.len() >= docs.len());
    for (doc, receipt) in docs.iter().zip(receipts) {
        for k in ["key", "body_digest", "predecessor"] {
            assert_eq!(word(doc, k), word(receipt, k));
        }
    }
    let pin = Digest::parse_hex(retained.as_ref().unwrap().as_str().unwrap()).unwrap();
    Ok((response.envelope, pin))
}

fn bind_station(row: &mut J, anchor: &str, pin: &[u8]) {
    map(row).insert("recorded".into(), J::string(anchor));
    map(row).insert(
        "stations".into(),
        obj([
            ("anchor", J::string(anchor)),
            ("anchor_digest", J::string(hash(pin).to_hex())),
            ("detail_digest", J::string(hash(b"station detail").to_hex())),
        ]),
    );
}

// Exercise signed, receipt-free approvals. Keep the approved final paper
// fixed and issue a real test MAC over each contradictory history.
fn change_empty_cut(out: &mut J, fault: &str) {
    assert!(list(out.get("documents").unwrap()).is_empty());
    let [first, last] = rows(out, "vintages").as_mut_slice() else {
        panic!("expected two approvals");
    };
    match fault {
        "empty_date" => {
            map(first).insert("effective_date".into(), J::string("2025-05-30"));
        }
        "empty_cycle" => {
            let repeated = last.get("digest").unwrap().clone();
            map(first).insert("digest".into(), repeated.clone());
            map(last).insert("replaces".into(), repeated);
        }
        "empty_ledger" => {
            for name in ["ledger", "recorded"] {
                map(first).insert(name.into(), J::string("0".repeat(64)));
            }
        }
        "empty_identity" => {
            map(first).insert("workpaper".into(), J::string("pol_not_a_workpaper"));
        }
        "empty_anchor" | "empty_conflict" | "empty_regression" => {
            let earlier = match fault {
                "empty_anchor" => "anc_1",
                "empty_conflict" => "anc_0000000000000001",
                _ => "anc_0000000000000002",
            };
            bind_station(first, earlier, b"first");
            bind_station(last, "anc_0000000000000001", b"last");
        }
        _ => panic!("unknown approval case"),
    }
}

// A posting immediately withdrawn within an approval adds four register
// legs without changing any balance or leaving a live key. Build both
// entries from the approved period and evidence of the first tax posting.
fn canceled_pair(tax: &OutboxBody, kind: &str) -> [OutboxBody; 2] {
    assert_eq!(tax.key.slot_kind(), "close-adit");
    assert_eq!(tax.entry_class, EntryClass::Original);
    let (debit, credit, scope) = match kind {
        "rev-firm" | "rev-usage" => ("131", "489.2", "gas"),
        "close-tracker" => ("854", "254", "sys_clock"),
        _ => unreachable!(),
    };
    let mut post = tax.clone();
    let target = tax
        .key
        .as_str()
        .replace("fa.close-adit:", &format!("fa.{kind}:"))
        .replace("GasCo.gas:", &format!("GasCo.{scope}:"));
    post.key = OutboxKey::parse(&target).unwrap();
    let entry = post.entry.as_mut().unwrap();
    entry.source_workflow = (kind == "close-tracker").then(|| "Accrue".into());
    entry.description = "Synthetic transport posting".into();
    for line in &mut entry.lines {
        let code = if line.side == Side::Debit {
            debit
        } else {
            credit
        };
        line.account = code.into();
        line.ecfr_citation = Some(format!("18 CFR Part 201 Account {code}"));
    }
    let mut cancel = post.clone();
    cancel.key = OutboxKey::parse(&target.replace(":g0", ":g1")).unwrap();
    cancel.entry_class = EntryClass::Withdrawal {
        target_key: target,
        reason: "Transport posting removed".into(),
    };
    cancel.entry = None;
    [post, cancel]
}

fn change_journal(out: &mut J, fault: &str, chart: &ChartOfAccounts, secret: &str) {
    let before = out.clone();
    let tax_only = matches!(
        fault,
        "gas_system" | "oil_system" | "unknown_slot" | "oil_capex" | "oil_omitted" | "oil_witness"
    ) || fault.starts_with("tax_");
    month_replay::replay(map(out), chart, secret, |i, cut, added| {
        if tax_only {
            assert_eq!(added.len(), 1);
        }
        if let Some(component) = fault.strip_prefix("canceled_") {
            assert_eq!(cut.get("transport"), Some(&J::Null));
            if i == 0 {
                let [tax] = added.as_slice() else { panic!() };
                let kind = match component {
                    "firm" => "rev-firm",
                    "usage" => "rev-usage",
                    "tracker" => "close-tracker",
                    _ => unreachable!(),
                };
                let pair = canceled_pair(tax, kind);
                added.extend(pair);
            }
            return;
        }
        if fault == "plant_order" && i == 1 {
            assert_eq!(added[1].key.slot_kind(), "capex");
            assert_eq!(added[2].key.slot_kind(), "inservice");
            added.swap(1, 2);
        }
        added.retain_mut(|body| {
            let slot = body.key.slot_kind();
            if tax_only {
                assert_eq!(slot, "close-adit");
            }
            if matches!(
                (fault, i, slot),
                ("depreciation_carried", 1, "close-depr")
                    | ("release_carried", 1, "close-regamort")
                    | ("payroll_carried", 1, "payroll-accrual")
                    | ("payroll_omitted", _, "payroll-accrual")
                    | ("levy_omitted", 1, "close-advalorem")
                    | ("tax_carried", 1, "close-adit")
                    | ("tax_late" | "oil_omitted", 0, "close-adit")
            ) {
                return false;
            }
            match fault {
                "plant_order"
                | "depreciation_carried"
                | "release_carried"
                | "payroll_carried"
                | "payroll_omitted"
                | "levy_omitted" => {}
                "project_mismatch"
                | "allowance_mismatch"
                | "release_reversed"
                | "payee_mismatch"
                | "cost_center_mismatch"
                | "source_mismatch" => {
                    // Corrupt only the original. A valid supersession (or
                    // withdrawal) must not hide the bad historical summary.
                    let edit = match (fault, i, slot) {
                        ("project_mismatch", 0, "capex") => Some(("project", "proj_b")),
                        ("allowance_mismatch", 0, "close-afudc") => Some(("project", "proj_a")),
                        ("payee_mismatch", 0, "payroll-accrual") => Some(("party", "other_staff")),
                        ("cost_center_mismatch", 0, "om-ag") => Some(("cost_center", "cc_station")),
                        _ => None,
                    };
                    if let Some((dimension, wrong)) = edit {
                        let lines = &mut body.entry.as_mut().unwrap().lines;
                        let line = lines.iter_mut().find(|l| l.side == Side::Credit).unwrap();
                        let old = line
                            .dimensions
                            .insert(dimension.into(), wrong.into())
                            .unwrap();
                        assert_ne!(old, wrong);
                    } else if (fault, i, slot) == ("source_mismatch", 0, "om-transmission") {
                        body.entry.as_mut().unwrap().lines[0].memo =
                            Some(format!("mmr:blake3:{}", hash(b"other invoice")));
                    } else if (fault, i, slot) == ("release_reversed", 0, "close-regamort") {
                        for line in &mut body.entry.as_mut().unwrap().lines {
                            line.side = match line.side {
                                Side::Debit => Side::Credit,
                                Side::Credit => Side::Debit,
                            };
                        }
                    }
                }
                "tax_carried" | "tax_withdrawn" if i == 0 => {}
                "tax_withdrawn" => {
                    let EntryClass::Supersession { supersedes_key, .. } = &body.entry_class else {
                        panic!("tax correction must replace its previous generation")
                    };
                    body.entry_class = EntryClass::Withdrawal {
                        target_key: supersedes_key.clone(),
                        reason: "Tax removed".into(),
                    };
                    body.entry = None;
                }
                "tax_late" => {
                    body.entry_class = EntryClass::Original;
                    body.key = OutboxKey::parse(&body.key.as_str().replace(":g1", ":g0")).unwrap();
                }
                "tax_adjusting" => {
                    body.entry_class = EntryClass::Adjusting {
                        approvals: vec![word(cut, "approval").into()],
                    };
                }
                "tax_accounts" => {
                    for line in &mut body.entry.as_mut().unwrap().lines {
                        let code = if line.account == "282" {
                            "131"
                        } else {
                            "489.2"
                        };
                        line.account = code.into();
                        line.ecfr_citation = Some(format!("18 CFR Part 201 Account {code}"));
                    }
                }
                "oil_witness" => {
                    body.entry.as_mut().unwrap().lines[0].ecfr_citation =
                        Some("18 CFR Part 201, account 282, paragraph A".into());
                }
                _ => {
                    let (from, to) = match fault {
                        "gas_system" => ("GasCo.gas:", "GasCo.oil:"),
                        "oil_system" => ("OilCo.oil:", "OilCo.gas:"),
                        "unknown_slot" => ("fa.close-adit:", "fa.unsupported:"),
                        "oil_capex" => ("fa.close-adit:", "fa.capex:"),
                        _ => unreachable!(),
                    };
                    let moved = body.key.as_str().replace(from, to);
                    assert_ne!(body.key.as_str(), moved);
                    body.key = OutboxKey::parse(&moved).unwrap();
                }
            }
            true
        });
    })
    .expect("edited month must pass the generic shadow fold");
    if fault.starts_with("canceled_") {
        let register = |v: &J| word(v, "register_count").parse::<usize>().unwrap();
        assert_eq!(register(out), register(&before) + 4);
        for (old, new) in list(before.get("vintages").unwrap())
            .iter()
            .zip(list(out.get("vintages").unwrap()))
        {
            assert_eq!(old.get("active_keys"), new.get("active_keys"));
        }
        let frame = &list(out.get("documents").unwrap())[1];
        let doc =
            OutboxDocument::decode_and_verify(word(frame, "document").as_bytes(), secret).unwrap();
        for line in doc.body.entry.unwrap().lines {
            for side in ["debit", "credit"] {
                let gross = |v: &J| {
                    v.get("trial_cents")
                        .unwrap()
                        .get(&line.account)
                        .map_or(0, |r| word(r, side).parse::<i128>().unwrap())
                };
                assert_eq!(gross(out) - gross(&before), line.amount.minor());
            }
        }
    }
    assert_ne!(&before, &*out, "fault did not change the journal: {fault}");
}

// Reassemble the journal using only per-account queries. The Python oracle
// builds the expected sequence independently from workpaper amounts.
fn account_lines(verified: &month::Verified) -> J {
    assert!(verified.explain_account("absent").unwrap().is_none());
    let mut ordered = BTreeMap::new();
    for (key, total) in &verified.fold.trial_balance {
        let account = verified.explain_account(&key.account).unwrap().unwrap();
        assert_eq!(&account.balance, total);
        let mut last = None;
        for line in account.lines {
            assert!(last.is_none_or(|i| i < line.register_index));
            last = Some(line.register_index);
            let row = line.row;
            let source = line.source_line;
            let dimensions = row
                .dimensions
                .iter()
                .map(|(k, v)| (k.clone(), J::string(v)))
                .collect();
            let projected = obj([
                ("key", J::string(&row.key)),
                ("outbox", J::string(&row.outbox_id)),
                ("approval", J::string(&line.approval.approval)),
                (
                    "source_key",
                    J::string(line.source_document.body.key.as_str()),
                ),
                ("source_approval", J::string(&line.source_approval.approval)),
                (
                    "source_workpaper_digest",
                    J::string(line.source_approval.workpaper_digest.to_hex()),
                ),
                ("source_line", J::string(row.source_line_index.to_string())),
                ("account", J::string(&row.account)),
                ("side", J::string(row.side.as_str())),
                ("source_side", J::string(source.side.as_str())),
                ("reversed", J::Bool(row.reversed)),
                ("amount_cents", J::string(row.minor.to_string())),
                ("dimensions", J::Object(dimensions)),
                (
                    "citation",
                    source.ecfr_citation.as_deref().map_or(J::Null, J::string),
                ),
                ("memo", source.memo.as_deref().map_or(J::Null, J::string)),
            ]);
            assert!(ordered.insert(line.register_index, projected).is_none());
        }
    }
    assert!(ordered.keys().copied().eq(0..verified.fold.register.len()));
    J::Array(ordered.into_values().collect())
}

// Change the outer response while keeping the selected signed bytes intact.
fn check_frame(
    reply: &Envelope,
    expected: &Expected<'_>,
    chart: &ChartOfAccounts,
    key: &month::SigningKey,
    verified: &month::Verified,
) {
    let read = |line: &[u8]| fpline_service::books_export::verify(line, expected, chart, key);
    let line = reply.encode_line().unwrap();
    let mut saved = read(&line).unwrap();
    assert_eq!(saved.approvals, verified.approvals);
    assert_eq!(saved.documents, verified.documents);
    assert_eq!(saved.fold, verified.fold);
    assert_eq!(saved.fuel_history, verified.fuel_history);
    assert_eq!(saved.billing_scope, verified.billing_scope);
    assert_eq!(saved.settlements, verified.settlements);
    assert!(read(line.strip_suffix(b"\n").unwrap()).is_err());
    assert!(read(&[line.as_slice(), line.as_slice()].concat()).is_err());
    assert!(
        fpline_service::books_export::verify(
            &line,
            expected,
            chart,
            hash(b"other signer").as_bytes()
        )
        .is_err()
    );
    let other_mode = match reply.mode() {
        fpline_envelope::Mode::Gym => "shadow",
        fpline_envelope::Mode::Shadow => "gym",
        _ => panic!("unexpected books world"),
    };
    let flag = fpline_registry::canonical::CanonicalFlags::embedded().flags()[0].name.as_str();
    for (section, field, change) in [
        ("", "mode", J::string(other_mode)),
        ("", "verb", J::string("books.slot.check")),
        ("", "anchor", J::string("anc_0000000000000008")),
        ("", "certificate", J::string("cert_unrelated")),
        ("flags", flag, J::Bool(true)),
        ("data", "world", J::string("shp.deplocal")),
        ("data", "outbox_cuts", J::Array(vec![])),
        ("data", "synthetic", J::Bool(false)),
        ("data", "basis_state", J::string("Certified")),
        ("data", "package_digest", J::string("0".repeat(64))),
        ("data", "package_digest", J::string("A".repeat(64))),
        ("data", "outbox_digest", J::string(hash(b"other").to_hex())),
        ("data", "station_detail", J::Object(Map::new())),
    ] {
        let mut frame = reply.to_value().unwrap();
        let fields = map(&mut frame);
        let target = if section.is_empty() {
            fields
        } else {
            map(fields.get_mut(section).unwrap())
        };
        target.insert(field.into(), change);
        let mut bytes = encode(&frame).unwrap();
        bytes.push(b'\n');
        if section != "flags" {
            Envelope::decode_line(&bytes).unwrap();
        }
        assert!(read(&bytes).is_err(), "{section}.{field}");
    }
    // Distinct from wire authentication above, check failures on inconsistent
    // in-memory references even if the displayed net is unchanged.
    if let Some(i) = saved.fold.register.iter().position(|r| r.reversed) {
        let row = saved.fold.register[i].clone();
        saved.fold.register[i].source_log_index = row.log_index;
        assert!(saved.explain_account(&row.account).is_err());
        saved.fold.register[i].source_log_index = row.source_log_index;
        saved.fold.register[i].source_line_index = usize::MAX;
        assert!(saved.explain_account(&row.account).is_err());
        saved.fold.register[i] = row.clone();
        let (_, total) = saved
            .fold
            .trial_balance
            .iter_mut()
            .find(|(k, _)| k.account == row.account)
            .unwrap();
        total.debit_minor += 1;
        total.credit_minor += 1;
        assert!(saved.explain_account(&row.account).is_err());
    }
}

fn compare_exports(
    earlier: &J,
    reply: &Envelope,
    expected: &Expected<'_>,
    chart: &ChartOfAccounts,
    key: &month::SigningKey,
) -> Result<J, &'static str> {
    use fpline_service::books_export::{verify, verify_extension};
    let world = WorldId::parse(word(earlier.get("package").unwrap(), "world")).unwrap();
    let (previous, digest) = fetch(earlier, &world, *key).unwrap();
    let book = word(earlier, "book");
    let prior = Expected {
        digest,
        world: &world,
        entity: if book == "bk_gas" { "GasCo" } else { "OilCo" },
        book,
        period: word(earlier, "period"),
        recorded: word(earlier, "recorded"),
        workpaper: Digest::parse_hex(word(earlier, "approved")).unwrap(),
    };
    let before = previous.encode_line().unwrap();
    let after = reply.encode_line().unwrap();
    // Each selection is real and individually valid, including the two
    // installations that disagree on an approval with no journal lines.
    let oil;
    let prior_chart = if book == "bk_oil" {
        oil = ChartOfAccounts::from_toml(include_str!(
            "../../../registries/charts/ferc_part_352.toml"
        ))
        .unwrap();
        &oil
    } else {
        chart
    };
    let first = verify(&before, &prior, prior_chart, key).unwrap();
    let last = verify(&after, expected, chart, key).unwrap();
    let extension = verify_extension(&before, &prior, &after, expected, chart, key)?;
    assert_eq!(extension.month.fold, last.fold);
    assert_eq!(extension.month.approvals, last.approvals);
    assert!(
        extension
            .month
            .fold
            .register
            .starts_with(&first.fold.register)
    );
    assert_eq!(
        extension.month.approvals.len(),
        first.approvals.len() + extension.corrections.len()
    );
    let wrong = Expected {
        digest: hash(b"wrong earlier pin"),
        ..prior
    };
    assert_eq!(
        verify_extension(&before, &wrong, &after, expected, chart, key).err(),
        Some("month pin")
    );
    let wrong = Expected {
        digest: hash(b"wrong later pin"),
        ..*expected
    };
    assert_eq!(
        verify_extension(&before, &prior, &after, &wrong, chart, key).err(),
        Some("month pin")
    );
    Ok(obj([
        ("corrections", J::Array(extension.corrections)),
        ("lines", account_lines(&extension.month)),
        ("fold", J::string(extension.month.fold.fold_digest)),
    ]))
}

fn exercise(input: &J) -> Result<J, &'static str> {
    let key = hash(b"BD-1010 synthetic signer");
    let world = WorldId::parse(word(input.get("package").unwrap(), "world")).unwrap();
    let (reply, retained) = match fetch(input, &world, *key.as_bytes()) {
        Ok(selected) => selected,
        Err(diagnostic) => return Ok(diagnostic),
    };
    let mut out = reply.data()["outbox"].clone();
    assert_eq!(word(&out, "schema"), "fpline.signed-month/2");
    assert!(word(&out, "manifest_mac").starts_with(fpline_fa_bridge::PREPARER_SIG_PREFIX));
    if let Some(earlier) = input.get("before_correction") {
        let (installed, prior) = fetch(earlier, &world, *key.as_bytes()).unwrap();
        assert_eq!(installed.data()["outbox"], out);
        assert_eq!(prior, retained);
        assert_eq!(
            installed.data()["outbox_digest"],
            reply.data()["outbox_digest"]
        );
        assert_ne!(
            installed.data()["package_digest"],
            reply.data()["package_digest"]
        );
    }
    let fault = word(input, "fault");
    let mut recorded = word(input, "recorded");
    let book = word(input, "book");
    let mut entity = match book {
        "bk_gas" => "GasCo",
        "bk_oil" => "OilCo",
        _ => panic!("unexpected test book"),
    };
    let months = list(input.get("package").unwrap().get("months").unwrap());
    let selected = months
        .iter()
        .find(|m| word(m, "book") == book && word(m, "period") == word(input, "period"))
        .unwrap();
    let first = &list(selected.get("vintages").unwrap())[0];
    let chart = if book == "bk_oil" || fault == "empty_chart" {
        ChartOfAccounts::from_toml(include_str!(
            "../../../registries/charts/ferc_part_352.toml"
        ))
        .unwrap()
    } else if first
        .get("workpaper")
        .unwrap()
        .get("operating_accruals")
        .is_some()
    {
        ChartOfAccounts::part201_accruals().unwrap()
    } else {
        ChartOfAccounts::from_toml(include_str!(
            "../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap()
    };
    // Re-pin hostile inputs so these cases exercise the semantic checks,
    // even if an attacker supplies a matching outer checksum.
    match fault {
        "gas_system"
        | "oil_system"
        | "unknown_slot"
        | "oil_capex"
        | "empty_owner"
        | "tax_carried"
        | "tax_late"
        | "tax_withdrawn"
        | "tax_adjusting"
        | "tax_accounts"
        | "oil_omitted"
        | "oil_witness"
        | "depreciation_carried"
        | "project_mismatch"
        | "allowance_mismatch"
        | "plant_order"
        | "release_carried"
        | "release_reversed"
        | "payroll_carried"
        | "payroll_omitted"
        | "levy_omitted"
        | "station_dropped"
        | "payee_mismatch"
        | "cost_center_mismatch"
        | "source_mismatch"
        | "canceled_firm"
        | "canceled_usage"
        | "canceled_tracker" => {
            if fault == "empty_owner" {
                assert!(list(out.get("documents").unwrap()).is_empty());
                entity = "OilCo";
                map(&mut out).insert("entity".into(), J::string(entity));
            } else if fault == "station_dropped" {
                let cuts = rows(&mut out, "vintages");
                assert_eq!(cuts.len(), 2);
                assert!(cuts.iter().all(|c| c.get("stations").is_none()));
                bind_station(&mut cuts[0], "anc_0000000000000001", b"first");
            } else {
                change_journal(&mut out, fault, &chart, &key.to_hex());
            }
            map(&mut out).remove("manifest_mac");
            let tag = month::sign_manifest(&encode(&out).unwrap(), &key.to_hex()).unwrap();
            map(&mut out).insert("manifest_mac".into(), J::string(tag));
        }
        "empty_chart" => assert!(list(out.get("documents").unwrap()).is_empty()),
        name if name.starts_with("empty_") => {
            change_empty_cut(&mut out, name);
            if matches!(name, "empty_anchor" | "empty_conflict" | "empty_regression") {
                recorded = "anc_0000000000000001";
            }
            map(&mut out).remove("manifest_mac");
            let tag = month::sign_manifest(&encode(&out).unwrap(), &key.to_hex()).unwrap();
            map(&mut out).insert("manifest_mac".into(), J::string(tag));
        }
        "missing" => {
            rows(&mut out, "documents").pop();
        }
        "duplicate" => {
            let d = rows(&mut out, "documents");
            d[1] = d[0].clone();
        }
        "predecessor" => {
            map(&mut rows(&mut out, "documents")[1]).remove("predecessor");
        }
        "inventory" => {
            rows(
                rows(&mut out, "vintages").last_mut().unwrap(),
                "active_keys",
            )
            .pop();
        }
        "approval" => {
            map(&mut rows(&mut out, "vintages")[0]).remove("approval");
        }
        "unlabelled" => {
            map(&mut rows(&mut out, "vintages")[0]).remove("transport");
        }
        "signed_omission" | "signed_phantom" | "signed_withdrawal" | "signed_orphan" => {
            // Check the historical approval, even when the latest one
            // and every monetary document are intact and authenticated.
            let first = map(&mut rows(&mut out, "vintages")[0]);
            if fault == "signed_omission" {
                first.remove("transport");
            } else if fault == "signed_orphan" {
                first.insert("tracker_inputs".into(), J::Array(vec![]));
            } else {
                let tracker = if fault == "signed_phantom" {
                    obj([("sys_clock", J::string("0"))])
                } else {
                    J::string("withdrawn")
                };
                first.insert(
                    "transport".into(),
                    obj([
                        ("rev-firm", J::string("unapproved")),
                        ("rev-usage", J::string("unapproved")),
                        ("close-refund", J::string("unapproved")),
                        ("close-tracker", tracker),
                    ]),
                );
            }
            map(&mut out).remove("manifest_mac");
            let tag = month::sign_manifest(&encode(&out).unwrap(), &key.to_hex()).unwrap();
            map(&mut out).insert("manifest_mac".into(), J::string(tag));
        }
        "false_zero" => {
            map(&mut rows(&mut out, "vintages")[0]).insert(
                "transport".into(),
                obj([(
                    "rev-usage",
                    obj([("cents", J::string("0")), ("agreements", obj([]))]),
                )]),
            );
        }
        "unsigned" => {
            map(&mut out).remove("manifest_mac");
        }
        "wrong_signer" => {
            map(&mut out).remove("manifest_mac");
            let tag = month::sign_manifest(&encode(&out).unwrap(), &hash(b"other signer").to_hex())
                .unwrap();
            map(&mut out).insert("manifest_mac".into(), J::string(tag));
        }
        "world" | "period" | "principal" | "mac" => {
            let frame = &mut rows(&mut out, "documents")[1];
            let mut d = OutboxDocument::decode_and_verify(
                word(frame, "document").as_bytes(),
                &key.to_hex(),
            )
            .unwrap();
            if fault == "mac" {
                let ch = if d.preparer_signature.ends_with('0') {
                    '1'
                } else {
                    '0'
                };
                d.preparer_signature.pop();
                d.preparer_signature.push(ch);
            } else {
                if fault == "principal" {
                    d.body.principal_scope = "another-principal".into();
                } else {
                    // A validly sealed correction must name a predecessor
                    // in its own slot. Only the month scope should disagree.
                    let remap = |k: &str| {
                        if fault == "world" {
                            k.replace(&world.to_string(), "sho.deplocal.2")
                        } else {
                            k.replace("PM2024-02", "PM2024-03")
                        }
                    };
                    let EntryClass::Supersession { supersedes_key, .. } = &mut d.body.entry_class
                    else {
                        panic!("expected corrected tax entry");
                    };
                    *supersedes_key = remap(supersedes_key);
                    d.body.key = OutboxKey::parse(&remap(d.body.key.as_str())).unwrap();
                    if fault == "period" {
                        d.body.effective_date =
                            fpline_time::Month::new(2024, 3).unwrap().end_inclusive();
                    }
                }
                d = OutboxDocument::seal(d.body, &key.to_hex()).unwrap();
                d.verify(&key.to_hex()).unwrap();
            }
            let raw = d.encode_json().unwrap();
            map(frame).extend(Map::from([
                ("key".into(), J::string(d.body.key.as_str())),
                ("body_digest".into(), J::string(d.body_digest)),
                ("digest".into(), J::string(hash(&raw).to_hex())),
                (
                    "document".into(),
                    J::string(String::from_utf8(raw).unwrap()),
                ),
            ]));
        }
        "total" => {
            map(&mut out).insert("register_count".into(), J::string("0"));
        }
        "clean" => {
            // The same replay used for the negative cases must reproduce
            // the complete export before we trust any changed history.
            let mut replayed = out.clone();
            month_replay::replay(map(&mut replayed), &chart, &key.to_hex(), |_, _, _| {})
                .expect("replay approved month");
            assert_eq!(replayed, out);
        }
        "pin" => {}
        _ => panic!("unexpectedly admitted request"),
    }
    let raw = encode(&out).unwrap();
    let expected = Expected {
        digest: match fault {
            "clean" => retained,
            "pin" => hash(b"other"),
            _ => hash(&raw),
        },
        world: &world,
        entity,
        book,
        period: word(input, "period"),
        workpaper: Digest::parse_hex(word(input, "approved")).unwrap(),
        recorded,
    };
    if let Some(earlier) = input.get("earlier") {
        return compare_exports(earlier, &reply, &expected, &chart, key.as_bytes());
    }
    let result = month::verify(&raw, &expected, &chart, key.as_bytes());
    if fault != "clean" {
        // Even a self-consistent outer checksum cannot repair a bad month.
        let mut spec = reply.into_spec();
        if recorded.starts_with("anc_") {
            spec.anchor = Some(recorded.into());
        }
        spec.data.insert("outbox".into(), out.clone());
        spec.data
            .insert("outbox_digest".into(), J::string(hash(&raw).to_hex()));
        let line = Envelope::new(spec).unwrap().encode_line().unwrap();
        let framed = fpline_service::books_export::verify(&line, &expected, &chart, key.as_bytes());
        assert!(framed.is_err(), "{fault}");
        assert_eq!(framed.err(), result.as_ref().err().copied(), "{fault}");
    } else {
        check_frame(
            &reply,
            &expected,
            &chart,
            key.as_bytes(),
            result.as_ref().unwrap(),
        );
    }
    let verified = result?;
    let mut slots = vec![];
    let mut approvals = vec![];
    assert!(verified.approval_for_key("absent").is_none());
    assert_eq!(verified.approvals.len(), verified.fuel_history.len());
    for cut in &verified.approvals {
        assert_eq!(cut.document_range.start, slots.len());
        assert_eq!(cut.generation, approvals.len());
        assert!(cut.anchor_digest.is_none() && cut.station_detail_digest.is_none());
        approvals.push(obj([
            ("generation", J::string(cut.generation.to_string())),
            ("approval", J::string(&cut.approval)),
            ("workpaper", J::string(&cut.workpaper)),
            ("digest", J::string(cut.workpaper_digest.to_hex())),
            (
                "replaces",
                cut.replaces.map_or(J::Null, |d| J::string(d.to_hex())),
            ),
            ("ledger", J::string(cut.ledger.to_hex())),
            ("recorded", J::string(&cut.recorded)),
            ("policy", J::string(&cut.policy)),
            ("effective_date", J::string(cut.effective_date.to_string())),
            ("start", J::string(cut.document_range.start.to_string())),
            ("end", J::string(cut.document_range.end.to_string())),
            (
                "active_keys",
                J::Array(cut.active_keys.iter().map(J::string).collect()),
            ),
        ]));
        for d in &verified.documents[cut.document_range.clone()] {
            assert_eq!(verified.approval_for_key(d.body.key.as_str()), Some(cut));
            slots.push(obj([
                ("key", J::string(d.body.key.as_str())),
                ("generation", J::string(d.body.key.generation().to_string())),
                ("anchor", J::string(&cut.recorded)),
                ("digest", J::string(&d.body_digest)),
            ]));
        }
    }
    assert_eq!(slots.len(), verified.documents.len());
    let lines = account_lines(&verified);
    let fold = verified.fold;
    Ok(obj([
        ("slots", J::Array(slots)),
        ("approvals", J::Array(approvals)),
        (
            "active",
            J::Array(fold.active_keys.iter().map(J::string).collect()),
        ),
        ("register", J::string(fold.register.len().to_string())),
        ("lines", lines),
        ("fold", J::string(fold.fold_digest)),
        ("trial", out.get("trial_cents").unwrap().clone()),
    ]))
}

#[test]
#[ignore = "invoked with a pinned package by bd_1010.sh"]
fn read_month() {
    let mut raw = vec![];
    std::io::stdin()
        .take(json::MAX_BYTES as u64 + 1)
        .read_to_end(&mut raw)
        .unwrap();
    let input = json::parse(&raw).unwrap();
    let res = exercise(&input).unwrap_or_else(|e| obj([("refused", J::string(e))]));
    println!(
        "BD1010_JSON:{}",
        String::from_utf8(encode(&res).unwrap()).unwrap()
    );
}

#[test]
fn signed_month() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let probe = std::env::current_exe().unwrap();
    let run = Command::new("bash")
        .current_dir(&root)
        .arg("tests/e2e/bd_1010.sh")
        .env("BD1010_PROBE", &probe)
        .env(
            "BD1010_PROBE_DIGEST",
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
    let mut registered = vec![];
    for row in &rows {
        trace.extend(row.encode_trace_line().unwrap());
        assert_eq!(row.get("verdict").and_then(V::as_str), Some("PASS"));
        if matches!(row.get("exec"), Some(V::Object(_))) {
            let step = row.get("step").and_then(V::as_str).unwrap();
            steps.push(step);
            if row.get("decision").and_then(V::as_str) == Some("refused") {
                refused.push(step);
            }
            if matches!(row.get("refusal"), Some(V::Object(_))) {
                registered.push(step);
            }
        }
    }
    assert_eq!(
        word("trace_digest"),
        format!("blake3:{}", hash(&trace).to_hex())
    );
    assert_eq!(word("verdict"), "PASS");
    assert_eq!(
        &steps[..20],
        [
            "original",
            "correction",
            "capital",
            "permutation",
            "withdrawal",
            "empty_original",
            "empty_reapproved",
            "gas_pair",
            "oil_pair",
            "oil_decrease",
            "operating",
            "no_levy",
            "extend.correction",
            "extend.capital",
            "extend.withdrawal",
            "extend.empty_reapproved",
            "extend.operating",
            "extend.no_levy",
            "extend.from_0",
            "extend.from_1",
        ]
    );
    assert_eq!(refused, steps[20..]);
    assert_eq!(
        registered,
        [
            "public",
            "stale",
            "other_book",
            "pin_reissued",
            "empty_reissued"
        ]
    );
    assert_eq!(
        refused,
        [
            "public",
            "stale",
            "partial",
            "missing",
            "duplicate",
            "predecessor",
            "inventory",
            "approval",
            "world",
            "period",
            "principal",
            "mac",
            "total",
            "pin",
            "unlabelled",
            "false_zero",
            "unsigned",
            "wrong_signer",
            "signed_omission",
            "signed_phantom",
            "signed_withdrawal",
            "signed_orphan",
            "empty_date",
            "empty_cycle",
            "empty_ledger",
            "empty_identity",
            "empty_anchor",
            "empty_conflict",
            "empty_regression",
            "other_book",
            "gas_system",
            "oil_system",
            "unknown_slot",
            "oil_capex",
            "empty_owner",
            "empty_chart",
            "tax_carried",
            "tax_late",
            "tax_withdrawn",
            "tax_adjusting",
            "tax_accounts",
            "oil_omitted",
            "oil_witness",
            "depreciation_carried",
            "project_mismatch",
            "allowance_mismatch",
            "plant_order",
            "release_carried",
            "release_reversed",
            "payroll_carried",
            "payroll_omitted",
            "levy_omitted",
            "station_dropped",
            "payee_mismatch",
            "cost_center_mismatch",
            "source_mismatch",
            "pin_reissued",
            "extend.pin_reissued",
            "empty_reissued",
            "extend.empty_reissued",
            "extend.repeat",
            "extend.rollback",
            "extend.period",
            "extend.book",
            "pin_zero",
            "pin_type",
            "pin_upper",
            "pin_lone",
            "canceled_firm",
            "canceled_usage",
            "canceled_tracker",
        ]
    );
    assert_eq!(steps.len(), 91);
    assert_eq!(rows.len(), steps.len() + 2);
}
