//! Exercise the live dispatch and then import only the exported bytes.
#![cfg(all(unix, feature = "m1"))]
#![forbid(unsafe_code)]
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{
    ExitCode, JsonValue as J,
    json::{self, encode},
};
use fpline_fa_bridge::{
    ChartOfAccounts, EntryClass, OutboxDocument, OutboxKey,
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

fn fetch(input: &J, world: &WorldId, key: [u8; 32]) -> Result<Map, J> {
    let dir = std::env::temp_dir().join(format!(
        "books1010-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        world.clone(),
        *hash(b"test session").as_bytes(),
        None,
    )
    .unwrap();
    let raw = encode(input.get("package").unwrap()).unwrap();
    node.install_books_replay(&raw, Digest::parse_hex(word(input, "pin")).unwrap(), key)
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
    let mut request = ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "books.slot.show".into(),
        idempotency_key: None,
        args: Map::from([
            ("book".into(), J::string("bk_gas")),
            ("period".into(), J::string(word(input, "period"))),
        ]),
    };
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
        assert!(
            list(&reply.envelope.data()["outbox_cuts"]).contains(&J::Object(selection.clone()))
        );
    }
    if fault == "stale" {
        selection.insert("approved_digest".into(), J::string(hash(b"wrong").to_hex()));
    }
    if fault == "partial" {
        selection.remove("approved_digest");
    }
    request.args.extend(selection);
    if fault == "clean" {
        // Tax-only and capital cuts have no approved station observations.
        let mut detail = request.clone();
        detail.args.insert("station_detail".into(), J::Bool(true));
        let absent = node.dispatch(detail);
        assert_eq!(absent.exit, ExitCode::DomainLaw);
        assert_eq!(absent.envelope.refusal().unwrap().code(), 201);
        for key in ["outbox", "outbox_digest", "station_detail"] {
            assert!(!absent.envelope.data().contains_key(key));
        }
    }
    let response = node.dispatch(request);
    let data = response.envelope.data();
    if !matches!(response.exit, ExitCode::Ok) {
        for field in ["outbox", "outbox_digest", "receipts", "fold_digest"] {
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
    Ok(data.clone())
}

fn exercise(input: &J) -> Result<J, &'static str> {
    let key = hash(b"BD-1010 synthetic signer");
    let world = WorldId::parse(word(input.get("package").unwrap(), "world")).unwrap();
    let mut data = match fetch(input, &world, *key.as_bytes()) {
        Ok(data) => data,
        Err(diagnostic) => return Ok(diagnostic),
    };
    let mut out = data.remove("outbox").unwrap();
    assert_eq!(word(&out, "schema"), "fpline.signed-month/2");
    assert!(word(&out, "manifest_mac").starts_with(fpline_fa_bridge::PREPARER_SIG_PREFIX));
    if let Some(earlier) = input.get("before_correction") {
        let installed = fetch(earlier, &world, *key.as_bytes()).unwrap();
        assert_eq!(installed["outbox"], out);
        assert_eq!(installed["outbox_digest"], data["outbox_digest"]);
        assert_ne!(installed["package_digest"], data["package_digest"]);
    }
    let fault = word(input, "fault");
    let chart = if word(input, "period") == "2027-03" {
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
        "clean" | "pin" => {}
        _ => panic!("unexpectedly admitted request"),
    }
    let raw = encode(&out).unwrap();
    let expected = Expected {
        digest: if fault == "pin" {
            hash(b"other")
        } else {
            hash(&raw)
        },
        world: &world,
        entity: "GasCo",
        book: "bk_gas",
        period: word(input, "period"),
        workpaper: Digest::parse_hex(word(input, "approved")).unwrap(),
        recorded: word(input, "recorded"),
    };
    let verified = month::verify(&raw, &expected, &chart, key.as_bytes())?;
    let mut slots = vec![];
    let mut docs = verified.documents.iter();
    for v in list(out.get("vintages").unwrap()) {
        while slots.len() < word(v, "end").parse().unwrap() {
            let d = docs.next().unwrap();
            slots.push(obj([
                ("key", J::string(d.body.key.as_str())),
                ("generation", J::string(d.body.key.generation().to_string())),
                ("anchor", J::string(word(v, "recorded"))),
                ("digest", J::string(&d.body_digest)),
            ]));
        }
    }
    assert!(docs.next().is_none());
    let fold = verified.fold;
    Ok(obj([
        ("slots", J::Array(slots)),
        (
            "active",
            J::Array(fold.active_keys.iter().map(J::string).collect()),
        ),
        ("register", J::string(fold.register.len().to_string())),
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
        &steps[..4],
        ["original", "correction", "capital", "permutation"]
    );
    assert_eq!(refused, steps[4..]);
    assert_eq!(registered, ["public", "stale"]);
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
        ]
    );
    assert_eq!(steps.len(), 26);
    assert_eq!(rows.len(), steps.len() + 2);
}
