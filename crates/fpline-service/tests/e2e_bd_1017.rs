//! Commit genuine synthetic measurements and use their published cuts in
//! the same approved workpaper reader and shadow fold as the daemon.
#![cfg(all(unix, feature = "m1"))]
#![forbid(unsafe_code)]
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{
    ExitCode, JsonValue as J,
    json::{encode, parse},
};
use fpline_formats::{json::Value as V, testlog, trench_m1::MeasVintageDelta};
use fpline_ledger::ContextId;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
};
use fpline_tariff::capture::compressor::{Clause, GasDay, Terms, compare};
use fpline_units::{
    Rational as Q, RoundingMode,
    rational::{format_rational, parse_rational_str},
};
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

fn retained_ticket(node: &ServiceNode, wanted: &str) -> MeasVintageDelta {
    let mut matches = node
        .ledger()
        .batches_for(ContextId::CellMeas)
        .iter()
        .flat_map(|b| &b.deltas)
        .filter(|d| d.kind == "meas.vintage.v2")
        .map(|d| MeasVintageDelta::decode_frame(&d.payload).unwrap().0)
        .filter(|v| v.claim_id == wanted);
    let ticket = matches.next().unwrap();
    assert!(matches.next().is_none(), "ambiguous fixture claim {wanted}");
    ticket
}

fn check_withheld(
    node: &mut ServiceNode,
    req: &ServiceRequest,
    fault: &J,
) -> (ServiceReply, Digest) {
    let root = retained_ticket(node, word(fault, "claim")).source_cas_digest;
    let manifest = node.cas().root_path(root);
    let withheld = manifest.with_extension("withheld");
    assert!(!withheld.exists());
    let before = node.dispatch(req.clone());
    assert_eq!(before.exit, ExitCode::Ok);
    let cuts = rows(&before.envelope.data()["outbox_cuts"]);
    let affected = rows(field(fault, "affected"));
    assert_eq!(cuts.len(), affected.len());
    let export = |node: &mut ServiceNode| {
        cuts.iter()
            .map(|c| {
                let J::Object(selection) = c else { panic!() };
                let mut request = req.clone();
                request.args.extend(selection.clone());
                node.dispatch(request)
            })
            .collect::<Vec<_>>()
    };
    let approved = export(node);
    // Move only this fixture's own manifest. Restore before any assertions.
    fs::rename(&manifest, &withheld).unwrap();
    let live = node.dispatch(req.clone());
    let during = export(node);
    fs::rename(&withheld, &manifest).unwrap();
    let recovered = export(node);
    for (i, old) in approved.iter().enumerate() {
        assert_eq!(old.exit, ExitCode::Ok);
        assert_eq!(recovered[i].exit, ExitCode::Ok);
        assert_eq!(recovered[i].envelope.data(), old.envelope.data());
        let read = &during[i];
        if affected[i] == J::Bool(true) {
            assert_eq!(read.exit, ExitCode::Conflict);
            assert_eq!(read.envelope.refusal().unwrap().code(), 561);
            for k in [
                "outbox",
                "outbox_digest",
                "receipts",
                "fold_digest",
                "operating_accruals",
            ] {
                assert!(!read.envelope.data().contains_key(k));
            }
        } else {
            assert_eq!(read.exit, ExitCode::Ok);
            assert_eq!(read.envelope.data(), old.envelope.data());
        }
    }
    assert_eq!(
        node.dispatch(req.clone()).envelope.data(),
        before.envelope.data()
    );
    (live, root)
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
    let approve_previous = |node: &mut ServiceNode, rev: &J| {
        let period = field(field(rev, "paper"), "period").clone();
        let old = approve(node, &req, rev, J::Null);
        obj([
            ("book", J::string("bk_gas")),
            ("period", period),
            ("vintages", J::Array(vec![old])),
        ])
    };
    let deferred = matches!(input.get("previous_recorded_later"), Some(J::Bool(true)));
    let mut previous = input
        .get("previous")
        .filter(|_| !deferred)
        .map(|rev| approve_previous(&mut node, rev));
    if let Some(changes) = input.get("before_opening") {
        write(&mut node, &req, changes, false);
    }
    let mut vintages = vec![];
    let mut prior = J::Null;
    let mut prior_anchor = None;
    for (index, rev) in rows(field(input, "revisions")).iter().enumerate() {
        prior_anchor = previous.as_ref().map(|p| {
            let paper = field(rows(field(p, "vintages")).last().unwrap(), "workpaper");
            field(field(paper, "station_windows"), "anchor").clone()
        });
        let approved = approve(&mut node, &req, rev, prior);
        prior = field(&approved, "approved_digest").clone();
        vintages.push(approved);
        // The January correction may be the last recorded approval, even
        // when no replacement February workpaper has yet been submitted.
        if index == 0
            && let Some(change) = input.get("prior_correction")
        {
            let J::Array(history) = map(previous.as_mut().unwrap()).get_mut("vintages").unwrap()
            else {
                panic!("expected preceding month approvals");
            };
            let predecessor = field(history.last().unwrap(), "approved_digest").clone();
            history.push(approve(&mut node, &req, change, predecessor));
        }
    }
    if deferred {
        previous = Some(approve_previous(&mut node, field(input, "previous")));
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
    let (reply, withheld) = if let Some(fault) = input.get("withhold") {
        let (reply, root) = check_withheld(&mut node, &req, fault);
        (reply, J::string(root.to_hex()))
    } else {
        (node.dispatch(req.clone()), J::Null)
    };
    let view = reply.envelope.data();
    if input.get("prior_correction").is_some() && vintages.len() == 1 {
        // A direct export of the newest approval must honor the same
        // continuity check even if the ordinary read exposed no cuts.
        let approved = &vintages[0];
        let mut export = req.clone();
        let windows = field(field(approved, "workpaper"), "station_windows");
        export
            .args
            .insert("outbox_at".into(), field(windows, "anchor").clone());
        export.args.insert(
            "approved_digest".into(),
            field(approved, "approved_digest").clone(),
        );
        let export_reply = node.dispatch(export);
        assert_eq!(export_reply.exit, reply.exit);
        match export_reply.exit {
            ExitCode::Ok => assert!(export_reply.envelope.data().contains_key("outbox")),
            ExitCode::Conflict => {
                assert_eq!(export_reply.envelope.refusal().unwrap().code(), 561);
                for key in ["outbox", "outbox_digest", "operating_accruals", "receipts"] {
                    assert!(!export_reply.envelope.data().contains_key(key));
                }
            }
            _ => panic!("{}", export_reply.human),
        }
    }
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
            ("withheld_cas", withheld),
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
    let mut signed_month = None;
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
        signed_month = Some(result["outbox_digest"].clone());
        for account in ["853", "854", "855", "864", "232", "242"] {
            let balance = verified.fold.balance("GasCo", account, "USD");
            amounts.insert(
                account.into(),
                J::string((balance.debit_minor - balance.credit_minor).to_string()),
            );
        }
    }
    let info = map(&mut station);
    let mut carry_pins = Map::new();
    if word(input, "name") == "month_independent" {
        assert!(prior_anchor.is_some());
        assert!(!info.contains_key("opening_inventory"));
    } else if let Some(expected) = prior_anchor {
        let inventory = map(info.get_mut("opening_inventory").unwrap());
        assert_eq!(inventory.len(), 1);
        let name = if word(input, "name").starts_with("month_alias_") {
            "east_new"
        } else {
            "east"
        };
        let opening = inventory.get_mut(name).unwrap();
        let ticket = retained_ticket(&node, word(opening, "claim"));
        assert_eq!(word(opening, "point"), ticket.point_id);
        assert_eq!(word(opening, "day"), ticket.gas_day);
        assert_eq!(word(opening, "cas"), ticket.source_cas_digest.to_hex());
        let id = expected.as_str().unwrap();
        let stored = fs::read(dir.join("ops").join(format!("{id}.json"))).unwrap();
        let (_, anchor) =
            fpline_ledger::anchor::decode_stored_anchor_json(&stored, id, &world.to_string())
                .unwrap();
        assert_eq!(word(opening, "anchor_digest"), anchor.digest().to_hex());
        let row = map(opening);
        assert_eq!(row.remove("anchor").unwrap(), expected);
        for name in ["anchor_digest", "cas"] {
            let value = row.remove(name).unwrap();
            Digest::parse_hex(value.as_str().unwrap()).unwrap();
            carry_pins.insert(format!("carry_{name}"), value);
        }
    }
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
    let month_pin = signed_month.unwrap();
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
        pins.push(obj([
            ("meters", meters),
            ("source", source),
            ("signed_month", month_pin.clone()),
        ]));
    }
    let mut result = obj([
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
        ("withheld_cas", withheld),
    ]);
    map(&mut result).extend(carry_pins);
    Ok(result)
}

fn quantity(row: &J, key: &str) -> Q {
    parse_rational_str(word(row, key)).unwrap()
}

// Meter quantities come from the service's authenticated station detail.
// The approved input supplies the absolute inventory and the dated quote.
fn capture_arm<'a>(packet: &J, result: &'a J, price: Q) -> (GasDay<'a>, Q) {
    let station = field(field(result, "observed"), "station");
    let [window] = rows(field(station, "windows")) else {
        panic!("one gas day")
    };
    let [revision] = rows(field(packet, "revisions")) else {
        panic!("one approval")
    };
    let series = field(field(revision, "paper"), "station_windows");
    let [row] = rows(field(series, "windows")) else {
        panic!("one window")
    };
    let prices = field(row, "prices");
    assert_eq!(word(prices, "quote"), word(window, "quote"));
    assert_eq!(quantity(prices, "gas"), price);
    assert_eq!(quantity(window, "purchased"), quantity(window, "fuel"));
    let arm = GasDay {
        day: word(window, "day").parse().unwrap(),
        service: word(station, "service"),
        quality: word(station, "quality"),
        receipts: quantity(window, "receipts"),
        delivered: quantity(window, "deliveries"),
        fuel: quantity(window, "fuel"),
        other_loss: quantity(window, "loss"),
        opening: quantity(row, "opening"),
        closing: quantity(row, "closing"),
    };
    assert_eq!(arm.residual().unwrap(), quantity(window, "unallocated"));
    let billed = quantity(field(field(result, "observed"), "trial"), "854");
    let carry = quantity(window, "gas_carry");
    let exact = arm.fuel.checked_mul(price).unwrap();
    assert_eq!(billed, quantity(window, "gas_cents"));
    assert_eq!(billed.checked_add(carry).unwrap(), exact);
    assert_eq!(
        billed,
        Q::from_integer(exact.round(RoundingMode::HalfEven).unwrap().value)
    );
    (arm, carry)
}

// The fixed bill exposes the full change in expense. The tracker allocates
// that same benefit between the owner and the shipper, without posting it again.
fn capture(input: &J, terms: &J) -> Result<J, &'static str> {
    let baseline = field(terms, "baseline");
    let base = run_case(baseline)?;
    let action = run_case(input)?;
    let price = quantity(terms, "price");
    let (before, before_carry) = capture_arm(baseline, &base, price);
    let (after, after_carry) = capture_arm(input, &action, price);
    let delta = |account: &str| {
        let amount = |r: &J| {
            word(field(field(r, "observed"), "trial"), account)
                .parse::<i128>()
                .unwrap()
        };
        amount(&action).checked_sub(amount(&base)).unwrap()
    };
    let cost = delta("864");
    assert_eq!((delta("853"), delta("855")), (0, 0));
    let fixed = Terms {
        effective: word(terms, "effective").parse().unwrap(),
        end_exclusive: word(terms, "end_exclusive").parse().unwrap(),
        clause: Some(Clause::Fixed {
            owner_share: quantity(terms, "owner_share"),
        }),
        approved_cents_per_dth: Some(price),
        owner_cost_cents: Q::from_integer(cost),
    };
    let tracker = Terms {
        clause: Some(Clause::Tracker {
            provisional: quantity(terms, "provisional"),
        }),
        ..fixed
    };
    let owner = compare(before, after, fixed);
    let shared = compare(before, after, tracker);
    let pins = [rows(field(&base, "pins")), rows(field(&action, "pins"))].concat();
    let residual = after.residual().unwrap();
    assert_eq!(before.residual().unwrap(), Q::ZERO);
    if residual != Q::ZERO {
        let invalid = Err(fpline_tariff::capture::Error::Incompatible);
        assert_eq!(owner, invalid);
        assert_eq!(shared, invalid);
        let observed = obj([
            ("refused", J::string("unbalanced capture")),
            ("unallocated_dth", J::string(format_rational(residual))),
        ]);
        return Ok(obj([("observed", observed), ("pins", J::Array(pins))]));
    }
    let (owner, shared) = (owner.unwrap(), shared.unwrap());
    assert_eq!(owner.saved_dth, shared.saved_dth);
    assert_eq!(shared.tracker_due_dth, shared.saved_dth);
    assert_eq!(
        shared
            .credit_dth
            .checked_sub(shared.recovery_delta_dth)
            .unwrap(),
        shared.tracker_due_dth
    );
    // The signed trial contains individually rounded invoices. Restore
    // each remainder before rounding the change in owner's benefit once.
    let booked = -delta("854") - cost;
    assert_eq!((delta("232"), delta("242")), (booked, 0));
    let carry = before_carry.checked_sub(after_carry).unwrap();
    let exact = Q::from_integer(booked).checked_add(carry).unwrap();
    assert_eq!(
        exact,
        owner
            .saved_dth
            .checked_mul(price)
            .unwrap()
            .checked_sub(fixed.owner_cost_cents)
            .unwrap()
    );
    assert_eq!(
        owner.owner_net_cents,
        exact.round(RoundingMode::HalfEven).unwrap().value
    );
    if carry == Q::ZERO {
        assert_eq!(owner.owner_net_cents, booked);
    }
    assert_eq!(
        owner.owner_net_cents,
        shared.owner_net_cents + shared.shipper_value_cents
    );
    let observed = obj([
        ("saved_dth", J::string(format_rational(owner.saved_dth))),
        ("fixed_owner", J::string(owner.owner_net_cents.to_string())),
        ("booked_owner", J::string(booked.to_string())),
        ("carry_delta", J::string(format_rational(carry))),
        ("owner_cost", J::string(cost.to_string())),
        (
            "tracker_owner",
            J::string(shared.owner_net_cents.to_string()),
        ),
        (
            "billed_dth",
            J::string(format_rational(shared.recovery_delta_dth)),
        ),
        (
            "returned_dth",
            J::string(format_rational(shared.credit_dth)),
        ),
        (
            "shipper_value",
            J::string(shared.shipper_value_cents.to_string()),
        ),
    ]);
    Ok(obj([("observed", observed), ("pins", J::Array(pins))]))
}

#[test]
#[ignore = "invoked on each independent gas-day packet"]
fn station_reader() {
    let mut raw = vec![];
    std::io::stdin()
        .take(1048577)
        .read_to_end(&mut raw)
        .unwrap();
    let input = parse(&raw).unwrap();
    let response = match input.get("comparison") {
        Some(terms) => capture(&input, terms),
        None => run_case(&input),
    }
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
        &steps[..20],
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
            "month_unrelated",
            "month_outside",
            "month_revision",
            "month_alias_join",
            "month_alias_revision",
            "month_replacement",
            "month_independent",
            "month_reaffirmed",
            "month_rebased"
        ]
    );
    assert_eq!(
        &steps[57..],
        [
            "capture_fixed",
            "capture_price_low",
            "capture_price_tie",
            "capture_price_high",
            "capture_no_saving",
            "capture_negative",
            "capture_carry_low",
            "capture_carry_high",
            "capture_residual"
        ]
    );
    assert_eq!(&denied[..37], &steps[20..57]);
    assert_eq!(
        service_refusals,
        [
            "authority",
            "stale",
            "month_stale",
            "cas_original",
            "cas_revision",
            "month_cas",
            "month_revision_missing",
            "month_alias_stale",
            "month_alias_cas",
            "month_alias_revision_missing",
            "month_shifted",
            "month_alias_shifted",
            "month_replacement_shifted"
        ]
    );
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
            "cas_original",
            "cas_revision",
            "month_cas",
            "month_future",
            "month_revision_missing",
            "month_unapproved",
            "month_conflict",
            "month_duplicate",
            "month_alias_gap",
            "month_alias_stale",
            "month_alias_cas",
            "month_alias_future",
            "month_alias_unapproved",
            "month_alias_revision_missing",
            "month_shifted",
            "month_alias_shifted",
            "month_replacement_shifted",
            "capture_residual",
        ]
    );
    assert_eq!(steps.len(), 66);
    assert_eq!(entries.len(), steps.len() + 2);
}
