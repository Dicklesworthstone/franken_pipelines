//! Commit genuine synthetic measurements and use their published cuts in
//! the same approved workpaper reader and shadow fold as the daemon.
#![cfg(all(unix, feature = "m1"))]
#![forbid(unsafe_code)]
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{
    ExitCode, JsonValue as J,
    json::{encode, parse},
};
use fpline_formats::{json::Value as V, testlog};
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
fn obj<const N: usize>(values: [(&str, J); N]) -> J {
    J::Object(values.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
fn field<'a>(v: &'a J, k: &str) -> &'a J {
    v.get(k).unwrap()
}
fn word<'a>(v: &'a J, k: &str) -> &'a str {
    field(v, k).as_str().unwrap()
}
fn rows(v: &J) -> &[J] {
    let J::Array(rows) = v else { panic!() };
    rows
}
fn map(v: &mut J) -> &mut Map {
    let J::Object(m) = v else { panic!() };
    m
}
fn current_books(node: &mut ServiceNode, req: &ServiceRequest) -> [J; 3] {
    let reply = node.dispatch(req.clone());
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    ["fold_digest", "outbox_cuts", "operating_accruals"].map(|k| reply.envelope.data()[k].clone())
}

fn write(node: &mut ServiceNode, req: &ServiceRequest, batch: &J, installed: bool) -> String {
    let mut anchor = None;
    for v in rows(batch) {
        let J::Object(args) = v else { panic!() };
        let before = installed.then(|| current_books(node, req));
        let reply = node.dispatch(ServiceRequest {
            verb: "meas.vintage.commit".into(),
            args: args.clone(),
            ..req.clone()
        });
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        assert_eq!(
            reply.envelope.data()["claim_id"],
            field(v, "claim_id").clone()
        );
        let staged = reply.envelope.data();
        if v.get("correction_reason").is_none() {
            assert_eq!(staged["status"], J::string("committed"));
            anchor = reply.envelope.anchor().map(str::to_owned);
            continue;
        }
        // A reserved ticket and a prepared proposal must both leave the
        // effective meter stream and already approved books unchanged.
        assert_eq!(staged["status"], J::string("reserved"));
        if let Some(old) = &before {
            assert_eq!(&current_books(node, req), old);
        }
        let point = word(v, "point_id").strip_prefix("pt_syn_").unwrap();
        let month = format!("PM{}", &word(v, "gas_day")[..7]);
        let source = word(v, "claim_id");
        let world = node.sessions().active_world();
        let key = format!("fpline1:{world}:ppa:CTR-42:{point}.{source}:{month}:g0");
        let proposal = node.dispatch(ServiceRequest {
            verb: "prover.ppa.prepare".into(),
            args: Map::from([
                ("point_or_meter".into(), J::string(point)),
                ("production_month".into(), J::string(month)),
                ("source_vintage".into(), J::string(source)),
                (
                    "expect_predecessor".into(),
                    staged["expect_predecessor"].clone(),
                ),
            ]),
            idempotency_key: Some(key),
            ..req.clone()
        });
        assert_eq!(proposal.exit, ExitCode::Ok, "{}", proposal.human);
        let prepared = proposal.envelope.data();
        assert_eq!(prepared["status"], J::string("prepared"));
        assert_eq!(prepared["ticket_digest"], staged["ticket_digest"]);
        assert_eq!(prepared["delta_dth"], J::string("1"));
        if let Some(old) = &before {
            assert_eq!(&current_books(node, req), old);
        }
        let reply = node.dispatch(ServiceRequest {
            verb: "meas.vintage.commit".into(),
            args: Map::from([("ppa_ref".into(), prepared["ppa_ref"].clone())]),
            ..req.clone()
        });
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let adopted = reply.envelope.data();
        assert_eq!(adopted["status"], J::string("adopted"));
        for key in ["claim_id", "ticket_digest", "ppa_ref", "delta_dth"] {
            assert_eq!(adopted[key], prepared[key]);
        }
        anchor = reply.envelope.anchor().map(str::to_owned);
    }
    anchor.unwrap()
}

fn approve(node: &mut ServiceNode, req: &ServiceRequest, rev: &J, prior: J) -> J {
    let anchor = write(node, req, field(rev, "batch"), false);
    let mut source = field(rev, "paper").clone();
    assert_eq!(
        hash(&encode(&source).unwrap()).to_hex(),
        word(rev, "digest")
    );
    map(map(&mut source).get_mut("station_windows").unwrap())
        .insert("anchor".into(), J::string(anchor));
    map(&mut source).insert("replaces".into(), prior);
    let digest = hash(&encode(&source).unwrap()).to_hex();
    obj([
        (
            "approval",
            J::string(format!("approval_{}", word(&source, "locator"))),
        ),
        ("workpaper", source),
        ("approved_digest", J::string(digest)),
    ])
}

fn run_case(input: &J) -> Result<J, &'static str> {
    let world = WorldId::parse(word(input, "world")).unwrap();
    let dir = std::env::temp_dir().join(format!(
        "station-{}-{}",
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
        *hash(b"station session").as_bytes(),
        None,
    )
    .unwrap();
    let plan = encode(field(input, "plan")).unwrap();
    let pin = Digest::parse_hex(word(input, "plan_digest")).unwrap();
    assert!(
        node.install_meter_plan(&plan, hash(b"wrong meter plan"))
            .is_err()
    );
    node.install_meter_plan(&plan, pin).unwrap();
    let credential = node.sessions_mut().issue(
        "operator-local",
        BTreeSet::from([
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::MeasurementAuthority,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let mut req = ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "books.slot.show".into(),
        args: Map::from([
            ("period".into(), field(input, "period").clone()),
            ("book".into(), J::string("bk_gas")),
        ]),
        idempotency_key: None,
    };
    let previous = input.get("previous").map(|rev| {
        let period = field(field(rev, "paper"), "period").clone();
        let old = approve(&mut node, &req, rev, J::Null);
        obj([
            ("book", J::string("bk_gas")),
            ("period", period),
            ("vintages", J::Array(vec![old])),
        ])
    });
    let mut vintages = vec![];
    let mut prior = J::Null;
    for rev in rows(field(input, "revisions")) {
        let approved = approve(&mut node, &req, rev, prior);
        prior = field(&approved, "approved_digest").clone();
        vintages.push(approved);
    }
    let month = obj([
        ("book", J::string("bk_gas")),
        ("period", field(input, "period").clone()),
        ("vintages", J::Array(vintages.clone())),
    ]);
    // Deliberately send the later period first. Replay must link by date.
    let mut months = vec![month];
    months.extend(previous);
    let data = encode(&obj([
        ("schema", J::string("fpline.books-replay/1")),
        ("world", J::string(world.to_string())),
        ("months", J::Array(months)),
    ]))
    .unwrap();
    let signer = hash(b"station synthetic signer");
    if let Err(reason) = node.install_books_replay(&data, hash(&data), *signer.as_bytes()) {
        let reply = node.dispatch(req.clone());
        assert_ne!(reply.exit, ExitCode::Ok);
        assert!(!reply.envelope.data().contains_key("operating_accruals"));
        assert!(!reply.envelope.data().contains_key("outbox_cuts"));
        return Err(reason);
    }
    if let Some(changes) = input.get("later") {
        write(&mut node, &req, changes, true);
    }
    if word(input, "name") == "authority" {
        req.credential = node.sessions_mut().issue(
            "reader",
            BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
            CallerSurface::InteractiveHuman,
            "fplined",
            501,
        );
    }
    let reply = node.dispatch(req.clone());
    let view = reply.envelope.data();
    if !matches!(reply.exit, ExitCode::Ok) {
        for k in [
            "operating_accruals",
            "fold_digest",
            "receipts",
            "outbox_cuts",
        ] {
            assert!(!view.contains_key(k));
        }
        let reason = match reply.exit {
            ExitCode::Conflict => "stale",
            ExitCode::Authorization => "authority",
            _ => panic!("{}", reply.human),
        };
        let refusal = reply.envelope.refusal().expect("missing service refusal");
        return Ok(obj([
            ("observed", obj([("refused", J::string(reason))])),
            (
                "refusal",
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
    assert_eq!(view["basis_state"], J::string("ShadowUncertified"));
    let costs = &view["operating_accruals"];
    let mut station = field(costs, "stations").clone();
    let mut pins = vec![];
    // Check the committed vouchers account by account, including reversals.
    let cuts = rows(&view["outbox_cuts"]);
    assert_eq!(cuts.len(), vintages.len());
    let chart = fpline_fa_bridge::ChartOfAccounts::part201_accruals().unwrap();
    let mut prefix = vec![];
    let mut amounts = Map::new();
    for (index, cut) in cuts.iter().enumerate() {
        let mut get = req.clone();
        let J::Object(selection) = cut else { panic!() };
        get.args.extend(selection.clone());
        let reply = node.dispatch(get);
        assert_eq!(reply.exit, ExitCode::Ok);
        let result = reply.envelope.data();
        let out = &result["outbox"];
        let documents = rows(field(out, "documents"));
        assert!(documents.starts_with(&prefix) && documents.len() > prefix.len());
        prefix = documents.to_vec();
        let approved = &vintages[index];
        let recorded = word(
            field(field(approved, "workpaper"), "station_windows"),
            "anchor",
        );
        assert_eq!(reply.envelope.anchor(), Some(recorded));
        if index + 1 == cuts.len() {
            let pins = field(&rows(field(out, "vintages"))[index], "stations");
            assert_eq!(
                word(pins, "detail_digest"),
                hash(&encode(&station).unwrap()).to_hex()
            );
        }
        let verified = fpline_fa_bridge::month::verify(
            &encode(out).unwrap(),
            &fpline_fa_bridge::month::Expected {
                digest: Digest::parse_hex(result["outbox_digest"].as_str().unwrap()).unwrap(),
                world: &world,
                book: "bk_gas",
                entity: "GasCo",
                period: word(input, "period"),
                recorded,
                workpaper: Digest::parse_hex(word(approved, "approved_digest")).unwrap(),
            },
            &chart,
            signer.as_bytes(),
        )
        .unwrap();
        assert_eq!(verified.fold.active_keys.len(), 4);
        for account in ["853", "854", "855", "864", "232", "242"] {
            let balance = verified.fold.balance("GasCo", account, "USD");
            amounts.insert(
                account.into(),
                J::string((balance.debit_minor - balance.credit_minor).to_string()),
            );
        }
    }
    let info = map(&mut station);
    assert_eq!(
        info.remove("meter_plan_digest").unwrap(),
        J::string(pin.to_hex())
    );
    let anchor = info.remove("anchor_digest").unwrap();
    Digest::parse_hex(anchor.as_str().unwrap()).unwrap();
    info.remove("anchor");
    let J::Array(windows) = info.get_mut("windows").unwrap() else {
        panic!()
    };
    for window in windows {
        let r = map(window);
        let meters = r.remove("meters").unwrap();
        let source = r.remove("source").unwrap();
        Digest::parse_hex(source.as_str().unwrap()).unwrap();
        let mut claims = Map::new();
        for axis in ["receipts", "deliveries", "fuel", "inventory_change"] {
            let m = field(&meters, axis);
            for pin in ["frame", "cas"] {
                Digest::parse_hex(word(m, pin)).unwrap();
            }
            claims.insert(axis.into(), field(m, "claim").clone());
        }
        r.insert("claims".into(), J::Object(claims));
        pins.push(obj([("meters", meters), ("source", source)]));
    }
    Ok(obj([
        (
            "observed",
            obj([
                ("station", station),
                ("trial", J::Object(amounts)),
                ("expense", field(costs, "expense_cents").clone()),
                ("cuts", J::unsigned(cuts.len() as u64)),
            ]),
        ),
        ("pins", J::Array(pins)),
    ]))
}
#[test]
#[ignore = "invoked on each independent gas-day packet"]
fn station_reader() {
    let mut raw = vec![];
    std::io::stdin()
        .take(1048577)
        .read_to_end(&mut raw)
        .unwrap();
    let response = run_case(&parse(&raw).unwrap())
        .unwrap_or_else(|e| obj([("observed", obj([("refused", J::string(e))]))]));
    println!(
        "BD1017_JSON:{}",
        String::from_utf8(encode(&response).unwrap()).unwrap()
    );
}
#[test]
fn replay_station_windows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let probe = std::env::current_exe().unwrap();
    let run = Command::new("bash")
        .current_dir(&root)
        .arg("tests/e2e/bd_1017.sh")
        .env("BD1017_PROBE", &probe)
        .env(
            "BD1017_PROBE_DIGEST",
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
    let bytes = fs::read(root.join(word(&report, "log_path"))).unwrap();
    assert_eq!(
        word(&report, "log_digest"),
        format!("blake3:{}", hash(&bytes).to_hex())
    );
    let entries = testlog::decode(&bytes).unwrap();
    let mut trace = vec![];
    let mut steps = vec![];
    let mut denied = vec![];
    let mut service_refusals = vec![];
    for row in &entries {
        trace.extend(row.encode_trace_line().unwrap());
        assert_eq!(row.get("verdict").and_then(V::as_str), Some("PASS"));
        if matches!(row.get("exec"), Some(V::Object(_))) {
            let name = row.get("step").and_then(V::as_str).unwrap();
            steps.push(name);
            if row.get("decision").and_then(V::as_str) == Some("refused") {
                denied.push(name);
            }
            if matches!(row.get("refusal"), Some(V::Object(_))) {
                service_refusals.push(name);
            }
        }
    }
    assert_eq!(
        word(&report, "trace_digest"),
        format!("blake3:{}", hash(&trace).to_hex())
    );
    assert_eq!(
        &steps[..12],
        [
            "baseline",
            "save",
            "reprice",
            "maintenance",
            "spring",
            "autumn",
            "permutation",
            "revision",
            "zero_delivery",
            "fresh_quote",
            "month_join",
            "month_unrelated"
        ]
    );
    assert_eq!(denied, steps[12..]);
    assert_eq!(service_refusals, ["authority", "stale", "month_stale"]);
    assert_eq!(
        denied,
        [
            "missing",
            "price",
            "basis",
            "repeated",
            "quality",
            "runtime",
            "inventory",
            "purchase",
            "control",
            "authority",
            "stale",
            "negative",
            "quote_conflict",
            "changed_quote",
            "changed_invoice",
            "month_gap",
            "month_source",
            "month_stale",
            "cross_station",
            "cross_axis",
        ]
    );
    assert_eq!(steps.len(), 32);
    assert_eq!(entries.len(), steps.len() + 2);
}
