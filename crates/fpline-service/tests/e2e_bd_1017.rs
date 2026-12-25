//! Commit genuine synthetic measurements and use their published cuts in
//! the same approved workpaper reader and shadow fold as the daemon.
#![cfg(all(unix, feature = "m1"))]
#![forbid(unsafe_code)]
#[path = "support/bd_1018.rs"]
mod bd_1018;

use fpline_claim::{Ceiling, Label, Restriction};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{
    ExitCode, JsonValue as J,
    json::{encode, parse},
};
use fpline_formats::{json::Value as V, testlog, trench_m1::MeasVintageDelta};
use fpline_ledger::{Anchor, ContextId};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    decision_evidence::{Admission, EvidenceRef, FuelArm, Measurement, Scope, Stage},
    station_capture::{Alternatives, StationDay, StationExpenses, StationSeries},
};
use fpline_tariff::capture::compressor::{
    BreakEven, Clause, GasDay, OwnerPreference, Terms, compare,
};
use fpline_tariff::capture::{CaptureAttribution, Interpretation, Rule};
use fpline_time::TimeInterval;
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
#[track_caller]
fn field<'a>(v: &'a J, k: &str) -> &'a J {
    v.get(k).unwrap_or_else(|| panic!("no {k}"))
}
#[track_caller]
fn word<'a>(v: &'a J, k: &str) -> &'a str {
    field(v, k)
        .as_str()
        .unwrap_or_else(|| panic!("{k} is no string"))
}
fn rows(v: &J) -> &[J] {
    let J::Array(rows) = v else { panic!() };
    rows
}
fn map(v: &mut J) -> &mut Map {
    let J::Object(m) = v else { panic!() };
    m
}

// A valid month signature and unchanged account totals cannot establish
// that an otherwise plausible station report supplied the posting leaves.
fn reject_rebound_meter(
    export: J,
    mut detail: J,
    paper: &J,
    expected: &fpline_fa_bridge::month::Expected<'_>,
    signer: Digest,
) {
    let pin = |value: &J| J::string(hash(&encode(value).unwrap()).to_hex());
    let input = &rows(field(field(paper, "station_windows"), "windows"))[0];
    let mut window = rows(field(&detail, "windows"))[0].clone();
    let meters = map(&mut window).get_mut("meters").unwrap();
    let fuel = map(meters).get_mut("fuel").unwrap();
    let old = map(fuel).insert(
        "frame".into(),
        J::string(hash(b"other fuel frame").to_hex()),
    );
    assert_ne!(old.as_ref(), fuel.get("frame"));
    let source = obj([
        ("row", input.clone()),
        ("meters", field(&window, "meters").clone()),
        ("service", field(&detail, "service").clone()),
        ("basis", field(&detail, "basis").clone()),
        ("boundary", field(&window, "boundary").clone()),
        ("tracker", field(&window, "tracker").clone()),
    ]);
    map(&mut window).insert("source".into(), pin(&source));
    map(&mut detail).insert("windows".into(), J::Array(vec![window]));
    reject_reissued_report(
        export,
        detail,
        paper,
        expected,
        signer,
        "station invoices do not match signed postings",
    );
}

fn reissue_report(mut export: J, detail: &J, signer: Digest) -> Vec<u8> {
    let Some(J::Array(cuts)) = map(&mut export).get_mut("vintages") else {
        panic!()
    };
    let selected = map(cuts.last_mut().unwrap()).get_mut("stations").unwrap();
    map(selected).insert(
        "detail_digest".into(),
        J::string(hash(&encode(detail).unwrap()).to_hex()),
    );
    assert!(map(&mut export).remove("manifest_mac").is_some());
    let tag = fpline_fa_bridge::month::sign_manifest(&encode(&export).unwrap(), &signer.to_hex())
        .unwrap();
    map(&mut export).insert("manifest_mac".into(), J::string(tag));
    encode(&export).unwrap()
}

fn reject_reissued_report(
    export: J,
    detail: J,
    paper: &J,
    expected: &fpline_fa_bridge::month::Expected<'_>,
    signer: Digest,
    reason: &str,
) {
    let raw = reissue_report(export, &detail, signer);
    let expected = fpline_fa_bridge::month::Expected {
        digest: hash(&raw),
        ..*expected
    };
    let chart = fpline_fa_bridge::ChartOfAccounts::part201_accruals().unwrap();
    assert!(fpline_fa_bridge::month::verify(&raw, &expected, &chart, signer.as_bytes()).is_ok());
    assert_eq!(
        StationSeries::read(&raw, &expected, signer.as_bytes(), paper, &detail).err(),
        Some(reason)
    );
    assert_eq!(
        StationDay::read(&raw, &expected, signer.as_bytes(), paper, &detail).unwrap_err(),
        reason
    );
}

// Each altered report still has a valid signature, closing amount and
// journal. The missing evidence is only apparent with both exports.
fn check_opening_evidence(
    prior: &StationSeries,
    export: &J,
    detail: &J,
    paper: &J,
    expected: &fpline_fa_bridge::month::Expected<'_>,
    signer: Digest,
) {
    let reject = |changed: J| {
        let raw = reissue_report(export.clone(), &changed, signer);
        let scope = fpline_fa_bridge::month::Expected {
            digest: hash(&raw),
            ..*expected
        };
        let current =
            StationSeries::read(&raw, &scope, signer.as_bytes(), paper, &changed).unwrap();
        assert_eq!(
            current.opening_from(prior),
            Err("station opening evidence mismatch")
        );
    };
    let mut omitted = detail.clone();
    assert!(map(&mut omitted).remove("opening_inventory").is_some());
    reject(omitted);
    for (key, value) in [
        ("claim", J::string("clm_other")),
        ("point", J::string("pt_other")),
        ("cas", J::string(hash(b"another ticket").to_hex())),
    ] {
        let mut changed = detail.clone();
        let links = map(&mut changed).get_mut("opening_inventory").unwrap();
        map(map(links).get_mut("east").unwrap()).insert(key.into(), value);
        reject(changed);
    }
    // The two stations must still cite a single cut within February's
    // report. Change that shared reference for both of them.
    for (key, value) in [
        ("anchor", J::string("anc_0000000000000001")),
        ("anchor_digest", J::string(hash(b"another cut").to_hex())),
    ] {
        let mut changed = detail.clone();
        let links = map(map(&mut changed).get_mut("opening_inventory").unwrap());
        for note in links.values_mut() {
            assert_ne!(field(note, key), &value);
            map(note).insert(key.into(), value.clone());
        }
        reject(changed);
    }
    // Two real 50 Dth closes, exchanged intact. Totals still agree.
    let mut swapped = detail.clone();
    let links = map(map(&mut swapped).get_mut("opening_inventory").unwrap());
    assert_eq!(
        word(&links["east"], "closing"),
        word(&links["west"], "closing")
    );
    let east = links.remove("east").unwrap();
    let west = links.insert("west".into(), east).unwrap();
    links.insert("east".into(), west);
    reject(swapped);
    let mut partial = detail.clone();
    map(map(&mut partial).get_mut("opening_inventory").unwrap())
        .remove("west")
        .unwrap();
    reject(partial);
}

fn expense_summary(series: &StationSeries) -> J {
    let amounts = |row: StationExpenses| {
        obj([
            ("gas", J::string(row.gas_cents.to_string())),
            ("gas_carry", J::string(format_rational(row.gas_carry_cents))),
            ("power", J::string(row.operating.power_cents.to_string())),
            (
                "power_carry",
                J::string(format_rational(row.operating.power_carry_cents)),
            ),
            ("labor", J::string(row.operating.labor_cents.to_string())),
            (
                "maintenance",
                J::string(row.operating.maintenance_cents.to_string()),
            ),
            (
                "retained_value",
                J::string(format_rational(row.retained_value_cents)),
            ),
            ("posted", J::string(row.posted_cents().unwrap().to_string())),
            (
                "exact",
                J::string(format_rational(row.exact_cents().unwrap())),
            ),
        ])
    };
    let boundaries = series
        .boundaries
        .iter()
        .map(|(key, b)| (key.clone(), amounts(b.expenses())))
        .collect();
    obj([
        ("fleet", amounts(series.expenses().unwrap())),
        ("boundaries", J::Object(boundaries)),
    ])
}

fn residual_summary(series: &StationSeries, report: &J) -> J {
    let mut summaries = Map::new();
    for (boundary, balance) in &series.boundaries {
        let totals = balance.residual_totals().unwrap();
        assert_eq!(
            totals.excess_dth.checked_sub(totals.shortfall_dth).unwrap(),
            balance.unallocated_dth
        );
        let mut differences = Vec::new();
        for r in &balance.residuals {
            // Follow the checked window pin back to the original meter evidence.
            let source = r.source_digest.to_hex();
            let window = rows(field(report, "windows"))
                .iter()
                .find(|w| word(w, "source") == source)
                .unwrap();
            assert_eq!(word(window, "boundary"), boundary);
            assert_eq!(word(window, "station"), r.station);
            assert_eq!(word(window, "day"), r.day.to_string());
            assert_eq!(quantity(window, "unallocated"), r.unallocated_dth);
            assert_ne!(r.unallocated_dth, Q::ZERO);
            assert_eq!(quantity(window, "balance_variance"), r.variance_dth_squared);
            differences.push(obj([
                ("station", J::string(&r.station)),
                ("day", J::string(r.day.to_string())),
                ("dth", J::string(format_rational(r.unallocated_dth))),
                (
                    "variance",
                    J::string(format_rational(r.variance_dth_squared)),
                ),
            ]));
        }
        summaries.insert(
            boundary.clone(),
            obj([
                ("excess_dth", J::string(format_rational(totals.excess_dth))),
                (
                    "shortfall_dth",
                    J::string(format_rational(totals.shortfall_dth)),
                ),
                ("windows", J::Array(differences)),
            ]),
        );
    }
    J::Object(summaries)
}

fn check_shared_boundary(
    series: &StationSeries,
    export: &J,
    report: &J,
    paper: &J,
    expected: &fpline_fa_bridge::month::Expected<'_>,
    signer: Digest,
) {
    // Four windows share one tracker but each station rounds separately.
    assert_eq!(series.boundaries.len(), 1);
    let b = &series.boundaries["boundary_joint"];
    assert_eq!(b.tracker, "tracker_joint");
    assert_eq!(b.receipts_dth, Q::from_integer(4402));
    assert_eq!(b.deliveries_dth, Q::from_integer(4000));
    assert_eq!(b.fuel_dth, Q::from_integer(400));
    assert_eq!(b.inventory_change_dth, Q::from_integer(-8));
    assert_eq!(b.loss_dth, Q::from_integer(4));
    assert_eq!(b.unallocated_dth, Q::from_integer(6));
    assert_eq!(b.variance_dth_squared, Q::from_integer(4));
    assert_eq!(b.purchased_dth, Q::new(5, 2).unwrap());
    assert_eq!(b.retained_dth, Q::new(795, 2).unwrap());
    assert_eq!(b.retained_value_cents, Q::new(795 * 801, 4).unwrap());
    assert_eq!(b.gas_cents, 1001);
    assert_eq!(b.gas_carry_cents, Q::new(1, 4).unwrap());
    assert_eq!(b.costs.power_carry_cents, Q::ZERO);
    assert_eq!(b.costs.power_cents, 6);
    assert_eq!(b.costs.labor_cents, 4000);
    assert_eq!(b.costs.maintenance_cents, 2000);
    for (account, posted) in [
        ("854", b.gas_cents),
        ("855", b.costs.power_cents),
        ("853", b.costs.labor_cents),
        ("864", b.costs.maintenance_cents),
    ] {
        let leg = series.month.fold.balance("GasCo", account, "USD");
        assert_eq!((leg.debit_minor, leg.credit_minor), (posted, 0));
    }
    for fault in [
        "move_cent",
        "in_kind",
        "duplicate",
        "omission",
        "meter",
        "residual",
    ] {
        let mut altered = report.clone();
        let Some(J::Array(w)) = map(&mut altered).get_mut("windows") else {
            panic!()
        };
        let reason = match fault {
            "move_cent" => {
                // Preserve the monthly invoice and each exact daily cost.
                // Moving the half-even cent still invalidates both postings.
                map(&mut w[0]).insert("gas_cents".into(), J::string("401"));
                map(&mut w[0]).insert("gas_carry".into(), J::string("-1/2"));
                map(&mut w[1]).insert("gas_cents".into(), J::string("400"));
                "station boundary mismatch"
            }
            "in_kind" => {
                map(&mut w[3]).insert("retained_value_cents".into(), J::string("0"));
                "station boundary mismatch"
            }
            "duplicate" => {
                w[3] = w[2].clone();
                "incomplete or duplicate station interval"
            }
            "omission" => {
                w.pop();
                "incomplete or duplicate station interval"
            }
            "meter" => {
                // Preserve both residuals and the joint receipts total.
                for (i, r, d) in [(0, "1100", "1001"), (2, "1101", "999")] {
                    map(&mut w[i]).insert("receipts".into(), J::string(r));
                    map(&mut w[i]).insert("deliveries".into(), J::string(d));
                }
                "station measurement mismatch"
            }
            "residual" => {
                map(&mut w[0]).insert("unallocated".into(), J::string("3"));
                map(&mut w[2]).insert("unallocated".into(), J::string("0"));
                "station boundary mismatch"
            }
            _ => unreachable!(),
        };
        reject_reissued_report(export.clone(), altered, paper, expected, signer, reason);
    }
}

fn reject_changed_readings(
    export: &J,
    detail: &J,
    paper: &J,
    expected: &fpline_fa_bridge::month::Expected<'_>,
    signer: Digest,
) {
    let original = &rows(field(detail, "windows"))[0];
    assert_eq!(word(original, "receipts"), "1089");
    assert_eq!(word(original, "deliveries"), "999");
    assert_eq!(word(original, "unallocated"), "0");
    let reject = |window: &[(&str, J)], totals: &[(&str, J)], reason| {
        let mut altered = detail.clone();
        let Some(J::Array(windows)) = map(&mut altered).get_mut("windows") else {
            panic!()
        };
        for (key, value) in window {
            assert_ne!(
                map(&mut windows[0])
                    .insert((*key).into(), value.clone())
                    .as_ref(),
                Some(value)
            );
        }
        let boundaries = map(&mut altered).get_mut("boundaries").unwrap();
        let boundary = map(boundaries).get_mut(word(original, "boundary")).unwrap();
        for (key, value) in totals {
            assert_ne!(
                map(boundary).insert((*key).into(), value.clone()).as_ref(),
                Some(value)
            );
        }
        reject_reissued_report(export.clone(), altered, paper, expected, signer, reason);
    };
    // Raising both readings by 1 Dth preserves the trial, the physical
    // balance and every posting reference. It would hide reduced service.
    let higher = [
        ("receipts", J::string("1090")),
        ("deliveries", J::string("1000")),
    ];
    reject(&higher, &higher, "station measurement mismatch");
    let mismatch = "station boundary mismatch";
    reject(&[], &higher, mismatch);
    let variance = [("balance_variance", J::string("2"))];
    reject(&variance, &variance, mismatch);
    reject(&[], &[("tracker", J::string("tracker_west"))], mismatch);
    reject(&[("runtime_minutes", J::unsigned(1199))], &[], mismatch);
    reject(&[("seconds", J::unsigned(82800))], &[], mismatch);
    reject(&[("retained_value_cents", J::string("1"))], &[], mismatch);
    let mut altered = detail.clone();
    map(&mut altered).insert("rounding".into(), J::string("HalfUp"));
    reject_reissued_report(export.clone(), altered, paper, expected, signer, mismatch);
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

// Compare each returned cut with the approved source and actual ledger
// frames, including receipts superseded before the package was installed.
fn check_report(node: &ServiceNode, detail: &J, paper: &J) {
    let source = field(paper, "station_windows");
    assert_eq!(word(detail, "anchor"), word(source, "anchor"));
    let inputs = rows(field(source, "windows"));
    let actual = rows(field(detail, "windows"));
    assert_eq!(actual.len(), inputs.len());
    for window in actual {
        let input = inputs
            .iter()
            .find(|r| {
                word(r, "station") == word(window, "station")
                    && word(r, "day") == word(window, "day")
            })
            .unwrap();
        assert_eq!(word(window, "quote"), word(field(input, "prices"), "quote"));
        for axis in ["receipts", "deliveries", "fuel", "inventory_change"] {
            let observed = field(field(window, "meters"), axis);
            let claim = word(field(field(input, "meters"), axis), "claim");
            let ticket = retained_ticket(node, claim);
            assert_eq!(word(observed, "claim"), claim);
            assert_eq!(word(observed, "point"), ticket.point_id);
            assert_eq!(word(observed, "cas"), ticket.source_cas_digest.to_hex());
            assert_eq!(
                word(observed, "frame"),
                ticket.canonical_digest().unwrap().to_hex()
            );
            assert_eq!(word(window, "day"), ticket.gas_day);
            assert_eq!(
                quantity(window, axis),
                Q::from_decimal(ticket.quantity.mantissa, ticket.quantity.scale).unwrap()
            );
        }
    }
}

fn check_selectors(node: &mut ServiceNode, get: &ServiceRequest, latest: &J) {
    let denied = |reply: ServiceReply, exit| {
        assert_eq!(reply.exit, exit);
        for key in [
            "station_detail",
            "outbox",
            "outbox_digest",
            "operating_accruals",
        ] {
            assert!(!reply.envelope.data().contains_key(key));
        }
    };
    for key in ["outbox_at", "approved_digest"] {
        let mut missing = get.clone();
        missing.args.remove(key);
        denied(node.dispatch(missing), ExitCode::Usage);
        let mut mixed = get.clone();
        mixed.args.insert(key.into(), field(latest, key).clone());
        denied(node.dispatch(mixed), ExitCode::Conflict);
    }
    let mut malformed = get.clone();
    malformed
        .args
        .insert("station_detail".into(), J::string("true"));
    denied(node.dispatch(malformed), ExitCode::Usage);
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
    let export = |node: &mut ServiceNode, detail: bool| {
        cuts.iter()
            .map(|c| {
                let J::Object(selection) = c else { panic!() };
                let mut request = req.clone();
                request.args.extend(selection.clone());
                if detail {
                    request.args.insert("station_detail".into(), J::Bool(true));
                }
                node.dispatch(request)
            })
            .collect::<Vec<_>>()
    };
    let approved = [export(node, false), export(node, true)];
    // Move only this fixture's own manifest. Restore before any assertions.
    fs::rename(&manifest, &withheld).unwrap();
    let live = node.dispatch(req.clone());
    let during = [export(node, false), export(node, true)];
    fs::rename(&withheld, &manifest).unwrap();
    for (detail, (approved, during)) in approved.iter().zip(&during).enumerate() {
        let recovered = export(node, detail == 1);
        for (i, old) in approved.iter().enumerate() {
            assert_eq!(old.exit, ExitCode::Ok);
            assert_eq!(
                old.envelope.data().contains_key("station_detail"),
                detail == 1
            );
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
                    "station_detail",
                ] {
                    assert!(!read.envelope.data().contains_key(k));
                }
            } else {
                assert_eq!(read.exit, ExitCode::Ok);
                assert_eq!(read.envelope.data(), old.envelope.data());
            }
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

fn prior_export(
    node: &mut ServiceNode,
    req: &ServiceRequest,
    approved: &J,
    world: &WorldId,
    signer: Digest,
) -> (StationSeries, J) {
    let paper = field(approved, "workpaper");
    let windows = field(paper, "station_windows");
    let mut get = req.clone();
    get.args.extend(Map::from([
        ("period".into(), field(paper, "period").clone()),
        ("outbox_at".into(), field(windows, "anchor").clone()),
        (
            "approved_digest".into(),
            field(approved, "approved_digest").clone(),
        ),
        ("station_detail".into(), J::Bool(true)),
    ]));
    let reply = node.dispatch(get);
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let result = reply.envelope.data();
    let expected = fpline_fa_bridge::month::Expected {
        digest: hash(&encode(&result["outbox"]).unwrap()),
        world,
        book: "bk_gas",
        entity: "GasCo",
        period: word(paper, "period"),
        recorded: word(windows, "anchor"),
        workpaper: Digest::parse_hex(word(approved, "approved_digest")).unwrap(),
    };
    let line = reply.envelope.encode_line().unwrap();
    let series = StationSeries::read_export(&line, &expected, signer.as_bytes(), paper).unwrap();
    let report = hash(&encode(&result["station_detail"]).unwrap());
    (
        series,
        obj([
            ("signed_month", J::string(expected.digest.to_hex())),
            ("station_detail", J::string(report.to_hex())),
        ]),
    )
}

// The decision follows the two-day approval. Complete the rest of the
// metering period so CELL-POST has a real provisional close at this cut.
fn decision_cut(node: &mut ServiceNode, req: &ServiceRequest, remaining: &J, dir: &Path) -> Anchor {
    write(node, req, remaining, false);
    let reply = node.dispatch(ServiceRequest {
        verb: "meas.close.commit".into(),
        args: Map::from([
            ("system".into(), J::string("sys_east")),
            ("period".into(), J::string("2026-02")),
            ("title_status".into(), J::string("closed")),
            ("imbalance_mantissa".into(), J::string("0")),
        ]),
        ..req.clone()
    });
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.data()["ob_close_recorded"], J::Bool(true));
    let id = reply.envelope.anchor().unwrap();
    let archive = fs::read(dir.join("ops").join(format!("{id}.json"))).unwrap();
    let world = node.sessions().active_world().to_string();
    let (_, cut) = fpline_ledger::anchor::decode_stored_anchor_json(&archive, id, &world).unwrap();
    assert_eq!(cut.contexts[&ContextId::CellPost].seq, 1);
    cut
}

struct DecisionCut<'a> {
    anchor: &'a Anchor,
    receipts: &'a J,
    expected: &'a fpline_fa_bridge::month::Expected<'a>,
    signer: Digest,
    paper: &'a J,
}

// Independent synthetic contracts, each selected from its own admitted
// history. Keep the words, mapping and status witness distinct.
fn fuel_authority(
    world: &WorldId,
    period: TimeInterval,
    rule: Rule,
    anchor: &str,
) -> CaptureAttribution {
    let clause = match rule {
        Rule::ContractFixed => "Fixed delivered bill. Operator purchases all fuel without sharing.",
        Rule::Tracker => {
            "Recover 100 Dth provisionally. Return the entire excess once at settlement."
        }
        Rule::FixedRetention => "Retain one eleventh of receipts.",
        _ => panic!("no synthetic contract"),
    };
    selected_fuel_authority(
        world,
        period,
        rule,
        anchor,
        clause,
        None,
        Default::default(),
    )
    .unwrap()
}

fn selected_fuel_authority(
    world: &WorldId,
    period: TimeInterval,
    rule: Rule,
    anchor: &str,
    clause: &str,
    mapping: Option<fpline_claim::SourceSha256>,
    rights: fpline_claim::RightsManifest,
) -> Result<CaptureAttribution, fpline_claim::ClaimError> {
    use fpline_claim::*;
    use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeSource};
    use fpline_units::RuntimeId;

    let id = |s: &str| ScopeId::parse(s).unwrap();
    let sha = |s: &str| {
        let bytes = fpline_core::hash::sha256_bytes(s.as_bytes());
        SourceSha256::parse_hex(&Digest::from_bytes(bytes).to_hex()).unwrap()
    };
    let source = sha(clause);
    let instrument = id("synthetic-fuel");
    let at = period.start().checked_add_seconds(-86400).unwrap();
    let published = at.checked_add_seconds(1).unwrap();
    let available = AvailabilityTime::at(published);
    let act = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: id("supplier"),
            role: id("transporter"),
            world: world.clone(),
            at,
            receipt: hash(clause.as_bytes()),
            origin: IssuerActOrigin::Simulated,
        },
        SupportedTime::at(at),
    )
    .unwrap();
    let restrictions = SourceRestrictions {
        label: Label::public(),
        rights: rights.clone(),
    };
    let fact = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::TariffRecord,
            issuer: Issuer::Transporter(id("GasCo")),
            instrument: LegalInstrument {
                identity: instrument.clone(),
                version: id("v1"),
                locator: "item/1".into(),
            },
            act,
            payload: LegalPayload::clause("item/1".into(), source).unwrap(),
            time: LegalTime::new(
                SupportedTime::at(at),
                period,
                available,
                TimeEvidence::new(TimeSource::Filing, published, Some(0)).unwrap(),
            ),
            status: LegalStatus::Final {
                judicial_review_pending: false,
            },
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Ica,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([source]),
                ..RecordProvenance::default()
            },
            input_restrictions: BTreeMap::from([(RecordInputId::Source(source), restrictions)]),
            confidentiality: Label::public(),
            rights,
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .unwrap();
    let history = LegalHistory::from_admitted(vec![AdmittedLegalVersion {
        fact,
        admitted_sequence: 1,
        ordinal: 0,
        available_to_decider: available,
        witness: LegalWitness {
            digest: hash(format!("final status for {clause}").as_bytes()),
            invalidated_at_sequence: None,
        },
    }])
    .unwrap();
    let cut = QueryCut::new(RuntimeId::parse(anchor).unwrap(), 1, period.start()).unwrap();
    let viewer = ViewerContext::from_resolved(
        world.clone(),
        Recipient::Principal(id("operator")),
        id("fuel-review"),
        cut.at(),
    );
    let policy =
        DisclosurePolicy::new(1, vec![(world.clone(), Label::public())], vec![], vec![]).unwrap();
    let usage = DisclosureUse {
        venue: DisclosureVenue::Internal(id("valuation")),
        form: DisclosureForm::TypedValue,
        sources: BTreeMap::new(),
    };
    let context = ViewContext {
        viewer: &viewer,
        policy: &policy,
        usage: &usage,
    };
    let Projected::Visible(Ok(selected)) =
        history.project_interval(world, period, &cut, &context)?
    else {
        panic!("expected an admitted synthetic clause")
    };
    Ok(CaptureAttribution::from_selection(
        Interpretation {
            term: id("fuel"),
            rule,
            fact: selected.segments()[0].view().id(),
            instrument,
            source,
            span: source,
            mapping: mapping.unwrap_or_else(|| sha(&format!("{clause} => {}", rule.class()))),
        },
        &selected,
        None,
    )
    .unwrap())
}

struct FuelScenario<'a> {
    clauses: &'a BTreeMap<&'static str, CaptureAttribution>,
    arms: BTreeMap<String, FuelArm>,
}

fn trace_fuel(
    node: &mut ServiceNode,
    get: &ServiceRequest,
    templates: &J,
    cut: DecisionCut<'_>,
    mut scenario: Option<&mut FuelScenario<'_>>,
) -> (J, J) {
    let day = fpline_time::chicago::resolve_chicago_gas_day("2026-02-02".parse().unwrap())
        .unwrap()
        .1;
    let scope = Scope {
        world: cut.expected.world,
        book: cut.expected.book,
        fork: "fork1",
        day: &day,
        basis: word(field(cut.paper, "station_windows"), "basis"),
    };
    let chart = fpline_fa_bridge::ChartOfAccounts::part201_accruals().unwrap();
    let key = cut.signer.as_bytes();
    let mut observed = Map::new();
    let mut pins = Map::from([
        ("anchor".into(), J::string(cut.anchor.digest().to_hex())),
        ("recorded".into(), J::string(cut.expected.recorded)),
        ("tz".into(), J::string(day.snapshot().digest().to_hex())),
        ("paper".into(), J::string(cut.expected.workpaper.to_hex())),
    ]);
    let J::Object(templates) = templates else {
        panic!()
    };
    for (case, template) in templates {
        let mut packet = template.clone();
        map(&mut packet).insert("anchor".into(), pins["anchor"].clone());
        map(map(&mut packet).get_mut("scope").unwrap()).insert("tz".into(), pins["tz"].clone());
        let J::Array(sources) = map(&mut packet).get_mut("sources").unwrap() else {
            panic!()
        };
        let [source] = sources.as_mut_slice() else {
            panic!()
        };
        let recorded = word(source, "recorded").parse().unwrap();
        let batch = node
            .ledger()
            .batches_for(ContextId::CellMeas)
            .iter()
            .find(|b| b.seq == recorded)
            .unwrap();
        let frame = batch
            .deltas
            .iter()
            .find(|d| d.kind == "meas.vintage.v2")
            .unwrap()
            .payload
            .clone();
        let content = hash(&frame);
        map(source).insert("content".into(), J::string(content.to_hex()));
        let slot = if case == "payroll" {
            "payroll-accrual"
        } else {
            "om-transmission"
        };
        // The month's tax receipt comes first and names no slot.
        let receipt = rows(cut.receipts)
            .iter()
            .find(|r| r.get("slot").and_then(J::as_str) == Some(slot))
            .unwrap();
        let body = word(receipt, "body_digest")
            .strip_prefix("blake3:")
            .unwrap();
        pins.insert(slot.into(), J::string(body));
        let J::Array(destinations) = map(&mut packet).get_mut("destinations").unwrap() else {
            panic!()
        };
        for dest in destinations {
            if let Some(scenario) = &scenario {
                let name = word(dest, "clause");
                let pin = J::string(hash(scenario.clauses[name].body()).to_hex());
                pins.insert(format!("clause_{name}"), pin.clone());
                map(dest).insert("clause".into(), pin);
            }
            if field(dest, "workpaper") == &J::Null {
                map(dest).insert("workpaper".into(), pins["paper"].clone());
                map(dest).insert("outbox".into(), J::string(body));
            }
        }
        let bytes = encode(&packet).unwrap();
        let revision_digest = hash(&bytes);
        pins.insert(case.clone(), J::string(revision_digest.to_hex()));
        let intervention = word(field(&packet, "scope"), "arm") == "intervention";
        let source = Measurement {
            frame,
            recorded,
            label: Label::new([if intervention {
                Restriction::NonPublicTf
            } else {
                Restriction::Internal
            }])
            .unwrap(),
            ceiling: if intervention {
                Ceiling::Reported
            } else {
                Ceiling::Measured
            },
        };
        let admission = Admission {
            anchor: cut.anchor,
            revision_digest,
            sources: BTreeMap::from([(content, source)]),
        };
        let mut decision = node
            .retained_decision(&scope, &[&bytes], &[admission])
            .unwrap();
        assert_eq!(
            decision
                .explanation()
                .trace(EvidenceRef::Measurement(content))
                .count(),
            2
        );
        // Even the wrong meter and payroll document are authentic. The
        // generic read must succeed before the stricter purchase check.
        let mut generic = get.clone();
        generic.args.remove("station_detail");
        let linked = decision
            .trace_month(generic.clone(), cut.expected, &chart, key)
            .unwrap();
        assert_eq!(linked.postings.len(), 1);
        assert_eq!(linked.awaiting_outbox.len(), usize::from(case == "partial"));
        assert_eq!(
            decision
                .trace_station_fuel(generic, cut.expected, key, cut.paper)
                .err(),
            Some("selection")
        );
        if let Some(scenario) = scenario.as_deref_mut() {
            let arm = decision
                .into_fuel_arm(get.clone(), cut.expected, key, cut.paper)
                .unwrap();
            let window = J::string(arm.window_digest().to_hex());
            if let Some(previous) = pins.insert("window".into(), window.clone()) {
                assert_eq!(previous, window);
            }
            assert!(scenario.arms.insert(case.clone(), arm).is_none());
            continue;
        }
        let result = match decision.trace_station_fuel(get.clone(), cut.expected, key, cut.paper) {
            Err(reason) => J::string(reason),
            Ok(trace) => {
                let [posting] = trace.month.postings.as_slice() else {
                    panic!()
                };
                assert_eq!(posting.body_digest.to_hex(), body);
                assert_eq!(trace.month.digest, cut.expected.digest);
                assert!(!trace.month.label.is_public());
                assert_eq!(trace.month.ceiling, Ceiling::Measured);
                assert!(trace.month.awaiting_outbox.is_empty());
                let shares = posting
                    .allocations
                    .iter()
                    .map(|edge| {
                        assert_eq!(edge.stop.as_ref().unwrap().at, Stage::Entry);
                        J::string(format_rational(edge.dth))
                    })
                    .collect();
                let total = posting
                    .request
                    .lines
                    .iter()
                    .filter(|leg| leg.account == "854")
                    .map(|leg| leg.amount.minor())
                    .sum::<i128>();
                let invoice = trace.day.fuel_invoice();
                assert_eq!(invoice.frame, content);
                assert_eq!(
                    invoice.dth.checked_mul(invoice.cents_per_dth).unwrap(),
                    Q::from_integer(invoice.booked_cents)
                        .checked_add(invoice.carry_delta_cents)
                        .unwrap()
                );
                pins.insert(
                    "window".into(),
                    J::string(trace.day.window_digest().to_hex()),
                );
                obj([
                    ("dth", J::string(format_rational(invoice.dth))),
                    ("shares", J::Array(shares)),
                    ("posted", J::string(invoice.booked_cents.to_string())),
                    (
                        "carry",
                        J::string(format_rational(invoice.carry_delta_cents)),
                    ),
                    ("fleet", J::string(total.to_string())),
                ])
            }
        };
        observed.insert(case.clone(), result);
    }
    (J::Object(observed), J::Object(pins))
}

fn run_case(
    input: &J,
    compare_day: bool,
    scenario: Option<&mut FuelScenario<'_>>,
) -> Result<(J, Option<StationDay>), &'static str> {
    run_case_with_clock(
        input,
        compare_day,
        scenario,
        Box::new(fpline_service::clock::SystemRecordClock),
    )
}

fn run_case_with_clock(
    input: &J,
    compare_day: bool,
    mut scenario: Option<&mut FuelScenario<'_>>,
    clock: Box<dyn fpline_service::clock::RecordClock>,
) -> Result<(J, Option<StationDay>), &'static str> {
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
    let mut node = ServiceNode::open_with_clock(
        ProcessRole::Daemon,
        &dir,
        world.clone(),
        *hash(b"station session").as_bytes(),
        None,
        clock,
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
    months.extend(previous.clone());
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
    // Retain each January export before withholding evidence or writing a
    // subsequent correction. The join itself has no access to the node.
    let (prior_series, prior_pins): (Vec<_>, Vec<_>) = previous
        .iter()
        .flat_map(|p| rows(field(p, "vintages")))
        .map(|approval| prior_export(&mut node, &req, approval, &world, signer))
        .unzip();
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
    if (input.get("prior_correction").is_some()
        || matches!(word(input, "name"), "authority" | "stale"))
        && vintages.len() == 1
    {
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
        for detail in [false, true] {
            if detail {
                export.args.insert("station_detail".into(), J::Bool(true));
            }
            let export_reply = node.dispatch(export.clone());
            assert_eq!(export_reply.exit, reply.exit);
            match export_reply.exit {
                ExitCode::Ok => {
                    assert!(export_reply.envelope.data().contains_key("outbox"));
                    assert_eq!(
                        export_reply.envelope.data().contains_key("station_detail"),
                        detail
                    );
                }
                ExitCode::Conflict | ExitCode::Authorization => {
                    let code = export_reply.envelope.refusal().unwrap().code();
                    assert!(matches!(
                        (reply.exit, code),
                        (ExitCode::Conflict, 561) | (ExitCode::Authorization, 306)
                    ));
                    for key in [
                        "outbox",
                        "outbox_digest",
                        "operating_accruals",
                        "receipts",
                        "station_detail",
                    ] {
                        assert!(!export_reply.envelope.data().contains_key(key));
                    }
                }
                _ => panic!("{}", export_reply.human),
            }
        }
    }
    if !matches!(reply.exit, ExitCode::Ok) {
        for k in [
            "operating_accruals",
            "fold_digest",
            "receipts",
            "outbox_cuts",
            "station_detail",
        ] {
            assert!(!view.contains_key(k));
        }
        let reason = match reply.exit {
            ExitCode::Conflict => "stale",
            ExitCode::Authorization => "authority",
            _ => panic!("{}", reply.human),
        };
        let refusal = reply.envelope.refusal().expect("missing service refusal");
        return Ok((
            obj([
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
            ]),
            None,
        ));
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
    let mut report_pins = Vec::new();
    let mut openings = Vec::new();
    let mut residuals = None;
    let mut station_expenses = None;
    let mut day = None;
    let mut decision = None;
    for (index, cut) in cuts.iter().enumerate() {
        let mut get = req.clone();
        let J::Object(selection) = cut else { panic!() };
        get.args.extend(selection.clone());
        let reply = node.dispatch(get.clone());
        assert_eq!(reply.exit, ExitCode::Ok);
        let result = reply.envelope.data();
        assert!(!result.contains_key("station_detail"));
        get.args.insert("station_detail".into(), J::Bool(true));
        let selected = node.dispatch(get.clone());
        assert_eq!(selected.exit, ExitCode::Ok, "{}", selected.human);
        let line = selected.envelope.encode_line().unwrap();
        let mut unchanged = selected.envelope.data().clone();
        let report = unchanged.remove("station_detail").unwrap();
        assert_eq!(&unchanged, result);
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
        assert_eq!(selected.envelope.anchor(), Some(recorded));
        let selected_cut = field(&rows(field(out, "vintages"))[index], "stations");
        let report_digest = hash(&encode(&report).unwrap()).to_hex();
        assert_eq!(word(selected_cut, "detail_digest"), report_digest);
        report_pins.push(obj([
            ("station_detail", J::string(report_digest)),
            ("signed_month", result["outbox_digest"].clone()),
        ]));
        if index + 1 == cuts.len() {
            assert_eq!(report, station);
            let pins = field(&rows(field(out, "vintages"))[index], "stations");
            assert_eq!(
                word(pins, "detail_digest"),
                hash(&encode(&station).unwrap()).to_hex()
            );
        }
        let raw = encode(out).unwrap();
        let expected = fpline_fa_bridge::month::Expected {
            digest: Digest::parse_hex(result["outbox_digest"].as_str().unwrap()).unwrap(),
            world: &world,
            book: "bk_gas",
            entity: "GasCo",
            period: word(input, "period"),
            recorded,
            workpaper: Digest::parse_hex(word(approved, "approved_digest")).unwrap(),
        };
        let verified =
            fpline_fa_bridge::month::verify(&raw, &expected, &chart, signer.as_bytes()).unwrap();
        let read_frame = |bytes: &[u8]| {
            fpline_service::books_export::verify(bytes, &expected, &chart, signer.as_bytes())
        };
        let saved = read_frame(&line).unwrap();
        assert_eq!(saved.approvals, verified.approvals);
        assert_eq!(saved.fold, verified.fold);
        let last = index + 1 == cuts.len();
        let paper = field(approved, "workpaper");
        check_report(&node, &report, paper);
        for missing_anchor in [false, true] {
            let mut wrong = selected.envelope.clone().into_spec();
            if missing_anchor {
                wrong.anchor = None;
            } else {
                assert_eq!(wrong.mode, fpline_envelope::Mode::Gym);
                wrong.mode = fpline_envelope::Mode::Shadow;
            }
            let bytes = fpline_envelope::Envelope::new(wrong)
                .unwrap()
                .encode_line()
                .unwrap();
            assert!(read_frame(&bytes).is_err());
            assert!(
                StationSeries::read_export(&bytes, &expected, signer.as_bytes(), paper).is_err()
            );
            assert!(StationDay::read_export(&bytes, &expected, signer.as_bytes(), paper).is_err());
        }
        let mut series =
            StationSeries::read_export(&line, &expected, signer.as_bytes(), paper).unwrap();
        assert_eq!(series.digest, expected.digest);
        assert_eq!(series.meter_plan_digest, pin);
        assert_eq!(series.month.approvals, verified.approvals);
        assert_eq!(series.month.fold, verified.fold);
        let summary = residual_summary(&series, &report);
        let expenses = expense_summary(&series);
        if let Some(templates) = input.get("decisions") {
            let anchor = decision_cut(&mut node, &req, field(input, "remaining"), &dir);
            decision = Some(trace_fuel(
                &mut node,
                &get,
                templates,
                DecisionCut {
                    anchor: &anchor,
                    signer,
                    paper,
                    expected: &expected,
                    receipts: &view["receipts"],
                },
                scenario.as_deref_mut(),
            ));
        }
        if last {
            residuals = Some(summary);
            station_expenses = Some(expenses);
        }
        if previous.is_some() {
            // In this sequence the second January approval falls strictly
            // between the two February approvals (or after the only one).
            let prior = &prior_series[index];
            assert_eq!(
                prior.opening_from(&series),
                Err("incompatible station months")
            );
            if prior_series.len() == 2 {
                assert_eq!(
                    series.opening_from(&prior_series[1 - index]),
                    Err("station opening evidence mismatch")
                );
            }
            let mut sources = Map::new();
            for (name, close) in series.opening_from(prior).unwrap() {
                let note = field(field(&report, "opening_inventory"), name);
                assert_eq!(word(note, "anchor"), close.recorded);
                assert_eq!(word(note, "anchor_digest"), close.anchor_digest.to_hex());
                sources.insert(
                    name.to_owned(),
                    obj([
                        ("station", J::string(&close.station)),
                        ("point", J::string(&close.point)),
                        ("claim", J::string(&close.claim)),
                        ("day", J::string(close.day.to_string())),
                        ("closing", J::string(format_rational(close.closing_dth))),
                        ("cas", J::string(close.cas.to_hex())),
                    ]),
                );
            }
            openings.push(J::Object(sources));
            if word(input, "name") == "month_pair" {
                check_opening_evidence(prior, out, &report, paper, &expected, signer);
            }
        }
        if word(input, "name") == "shared_boundary" {
            check_shared_boundary(&series, out, &report, paper, &expected, signer);
        }
        if word(input, "name") == "offsetting_windows" {
            // A reissued report erases four differences. The boundary net,
            // even by station or by day, and all journal totals still match.
            let mut altered = report.clone();
            let Some(J::Array(windows)) = map(&mut altered).get_mut("windows") else {
                panic!()
            };
            for w in windows {
                assert_ne!(word(w, "unallocated"), "0");
                map(w).insert("unallocated".into(), J::string("0"));
            }
            reject_reissued_report(
                out.clone(),
                altered,
                paper,
                &expected,
                signer,
                "station boundary mismatch",
            );
        }
        let read = |source: &J, detail: &J| {
            StationDay::read(&raw, &expected, signer.as_bytes(), source, detail)
        };
        if last && let Some(select) = input.get("select") {
            assert_eq!(
                read(paper, &station).unwrap_err(),
                "expected one station gas day"
            );
            let name = word(select, "station");
            let date = word(select, "day");
            let selected = series.station_day(name, date.parse().unwrap())?;
            let source = rows(field(&report, "windows"))
                .iter()
                .find(|w| word(w, "station") == name && word(w, "day") == date)
                .unwrap();
            assert_eq!(selected.window_digest().to_hex(), word(source, "source"));
            day = Some(selected.clone());
        } else if last && (compare_day || matches!(word(input, "name"), "revision" | "fresh_quote"))
        {
            day = Some(StationDay::read_export(
                &line,
                &expected,
                signer.as_bytes(),
                paper,
            )?);
            assert!(
                StationDay::read(
                    &raw,
                    &expected,
                    hash(b"wrong signer").as_bytes(),
                    paper,
                    &station
                )
                .is_err()
            );
            let mut altered = station.clone();
            map(&mut altered).insert("service".into(), J::string("different_service"));
            assert_eq!(
                read(paper, &altered).unwrap_err(),
                "station approval mismatch"
            );
            let mut altered = paper.clone();
            map(&mut altered).insert("policy".into(), J::string("different_policy"));
            assert_eq!(
                read(&altered, &station).unwrap_err(),
                "station approval mismatch"
            );
            if word(input, "name") == "revision" {
                reject_rebound_meter(out.clone(), station.clone(), paper, &expected, signer);
            }
            if word(input, "name") == "reduced_service" {
                reject_changed_readings(out, &station, paper, &expected, signer);
            }
        } else if !last {
            StationDay::read_export(&line, &expected, signer.as_bytes(), paper).unwrap();
            assert_ne!(report, station);
            let original = &rows(field(&report, "windows"))[0];
            assert_eq!(word(original, "receipts"), "1100");
            assert_eq!(word(original, "unallocated"), "0");
            assert_eq!(word(original, "gas_cents"), "40000");
            if let Some(inventory) = report.get("opening_inventory") {
                let opening = field(inventory, word(original, "station"));
                assert_eq!(word(opening, "closing"), "50");
                assert_eq!(word(opening, "claim"), "clm_east202601313");
                for (key, wrong) in [
                    ("closing", "51"),
                    ("day", "2026-01-30"),
                    ("anchor", "anc_9999999999999999"),
                    ("anchor_digest", word(&report, "anchor_digest")),
                ] {
                    let mut altered = report.clone();
                    let prior = map(&mut altered).get_mut("opening_inventory").unwrap();
                    let stock = map(prior).get_mut(word(original, "station")).unwrap();
                    map(stock).insert(key.into(), J::string(wrong));
                    reject_reissued_report(
                        out.clone(),
                        altered,
                        paper,
                        &expected,
                        signer,
                        "station linepack discontinuity",
                    );
                }
            }
            check_selectors(&mut node, &get, cuts.last().unwrap());
            // Transplant the current report into the historical reply.
            // The original signed month and approval stay intact.
            let mut mixed = selected.envelope.into_spec();
            mixed.data.insert("station_detail".into(), station.clone());
            let mixed = fpline_envelope::Envelope::new(mixed)
                .unwrap()
                .encode_line()
                .unwrap();
            assert_eq!(read_frame(&mixed).err(), Some("station approval mismatch"));
            assert_eq!(
                StationDay::read_export(&mixed, &expected, signer.as_bytes(), paper).unwrap_err(),
                "station approval mismatch"
            );
            get.args.insert("station_detail".into(), J::Bool(false));
            let disabled = node.dispatch(get);
            assert_eq!(disabled.exit, ExitCode::Ok);
            assert_eq!(disabled.envelope.data(), result);
            assert_eq!(
                read_frame(&disabled.envelope.encode_line().unwrap())
                    .unwrap()
                    .fold,
                verified.fold
            );
            assert!(
                StationDay::read_export(
                    &disabled.envelope.encode_line().unwrap(),
                    &expected,
                    signer.as_bytes(),
                    paper
                )
                .is_err()
            );
            assert_eq!(
                read(paper, &station).unwrap_err(),
                "station approval mismatch"
            );
        } else if word(input, "name") == "spring" {
            assert_eq!(
                read(paper, &station).unwrap_err(),
                "expected one station gas day"
            );
        }
        if matches!(word(input, "name"), "ending_purchased" | "ending_retained") {
            // One additional active entry for monthly plant depreciation.
            assert_eq!(verified.fold.active_keys.len(), 5);
            assert_eq!(
                verified
                    .fold
                    .balance("GasCo", "108", "USD")
                    .net_debit_minor()
                    .unwrap(),
                -150_000_000
            );
        } else {
            assert_eq!(verified.fold.active_keys.len(), 4);
        }
        signed_month = Some(result["outbox_digest"].clone());
        for account in ["853", "854", "855", "864", "232", "242"] {
            let balance = verified.fold.balance("GasCo", account, "USD");
            amounts.insert(
                account.into(),
                J::string((balance.debit_minor - balance.credit_minor).to_string()),
            );
        }
        if word(input, "name") == "opposing_carries" {
            let actual = series.expenses().unwrap();
            assert_eq!(actual.gas_cents, 800);
            assert_eq!(actual.gas_carry_cents, Q::ONE);
            assert_eq!(actual.operating.power_cents, 4);
            assert_eq!(actual.operating.power_carry_cents, Q::from_integer(-1));
            assert_eq!(actual.exact_cents().unwrap(), Q::from_integer(3804));
            // A caller re-rounding fleet quantities gets the same total
            // but moves a cent from 855 to 854. The signed legs disagree.
            let east = series.boundaries.get_mut("boundary_east").unwrap();
            east.gas_cents += 1;
            east.costs.power_cents -= 1;
            assert_eq!(
                series.expenses(),
                Err("station invoices do not match signed postings")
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
        let names: &[&str] = if word(input, "name").starts_with("month_alias_") {
            &["east_new"]
        } else if word(input, "name") == "month_pair" {
            &["east", "west"]
        } else {
            &["east"]
        };
        assert_eq!(inventory.len(), names.len());
        let id = expected.as_str().unwrap();
        let stored = fs::read(dir.join("ops").join(format!("{id}.json"))).unwrap();
        let (_, anchor) =
            fpline_ledger::anchor::decode_stored_anchor_json(&stored, id, &world.to_string())
                .unwrap();
        for &name in names {
            let opening = inventory.get_mut(name).unwrap();
            let ticket = retained_ticket(&node, word(opening, "claim"));
            assert_eq!(word(opening, "point"), ticket.point_id);
            assert_eq!(word(opening, "day"), ticket.gas_day);
            assert_eq!(word(opening, "cas"), ticket.source_cas_digest.to_hex());
            assert_eq!(word(opening, "anchor_digest"), anchor.digest().to_hex());
            let row = map(opening);
            assert_eq!(row.remove("anchor").unwrap(), expected);
            for key in ["anchor_digest", "cas"] {
                let value = row.remove(key).unwrap();
                Digest::parse_hex(value.as_str().unwrap()).unwrap();
                let prefix = if name == "west" {
                    "west_carry"
                } else {
                    "carry"
                };
                carry_pins.insert(format!("{prefix}_{key}"), value);
            }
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
            (
                "station_detail",
                field(report_pins.last().unwrap(), "station_detail").clone(),
            ),
        ]));
    }
    let mut result = obj([
        (
            "observed",
            obj([
                ("station", station),
                ("residuals", residuals.unwrap()),
                ("station_expenses", station_expenses.unwrap()),
                ("trial", J::Object(amounts)),
                ("expense", field(costs, "expense_cents").clone()),
                ("cuts", J::unsigned(cuts.len() as u64)),
            ]),
        ),
        ("pins", J::Array(pins)),
        ("cut_pins", J::Array(report_pins)),
        ("withheld_cas", withheld),
    ]);
    map(&mut result).extend(carry_pins);
    if let Some((outcome, proof)) = decision {
        map(map(&mut result).get_mut("observed").unwrap()).insert("decision".into(), outcome);
        map(&mut result).insert("decision_pins".into(), proof);
    }
    if let Some(ending) = view.get("ending_rate_base") {
        assert_eq!(word(ending, "net_plant_cents"), "49850000000");
        assert_eq!(word(ending, "closing_adit_cents"), "8400000000");
        assert_eq!(word(ending, "excess_adit_cents"), "5600000000");
        map(map(&mut result).get_mut("observed").unwrap()).insert(
            "ending_rate_base_cents".into(),
            field(ending, "rate_base_cents").clone(),
        );
    }
    if previous.is_some() {
        map(map(&mut result).get_mut("observed").unwrap())
            .insert("openings".into(), J::Array(openings));
        map(&mut result).insert("prior_pins".into(), J::Array(prior_pins));
    }
    Ok((result, day))
}

fn quantity(row: &J, key: &str) -> Q {
    parse_rational_str(word(row, key)).unwrap()
}

fn approved_row(packet: &J) -> &J {
    let [revision] = rows(field(packet, "revisions")) else {
        panic!("one approval")
    };
    let series = field(field(revision, "paper"), "station_windows");
    let [row] = rows(field(series, "windows")) else {
        panic!("one window")
    };
    row
}

// Meter quantities come from the service's authenticated station detail.
// The approved input supplies the absolute inventory and the dated quote.
fn capture_arm<'a>(packet: &J, result: &'a J, price: Q) -> (GasDay<'a>, Q, Q) {
    let station = field(field(result, "observed"), "station");
    let [window] = rows(field(station, "windows")) else {
        panic!("one gas day")
    };
    let row = approved_row(packet);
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
    let power = quantity(row, "power_kwh")
        .checked_mul(quantity(prices, "power"))
        .unwrap();
    let posted = quantity(field(field(result, "observed"), "trial"), "855");
    let remainder = quantity(window, "power_carry");
    assert_eq!(posted, quantity(window, "power_cents"));
    assert_eq!(posted.checked_add(remainder).unwrap(), power);
    assert_eq!(
        posted,
        Q::from_integer(power.round(RoundingMode::HalfEven).unwrap().value)
    );
    (arm, carry, remainder)
}

fn preference(p: OwnerPreference) -> J {
    J::string(match p {
        OwnerPreference::Baseline => "baseline",
        OwnerPreference::Tie => "tie",
        OwnerPreference::Intervention => "intervention",
    })
}

fn threshold(point: BreakEven) -> J {
    match point {
        BreakEven::At(q) => J::string(format_rational(q)),
        BreakEven::EveryValue => J::string("all"),
        BreakEven::Unreachable => J::string("unreachable"),
    }
}

fn retention(first: &StationDay, second: &StationDay, terms: &J, pins: &[J]) -> J {
    assert!(terms.get("provisional").is_none() && terms.get("owner_share").is_none());
    let interval =
        word(terms, "effective").parse().unwrap()..word(terms, "end_exclusive").parse().unwrap();
    let price = quantity(terms, "price");
    let apply = |fraction| {
        first.compare_clause(
            second,
            interval.clone(),
            Clause::Retention { fraction },
            price,
        )
    };
    let result = match apply(quantity(terms, "retention")) {
        Ok(value) => value,
        Err(reason) => return obj([("refused", J::string(reason))]),
    };
    assert_eq!(
        result.baseline_digest.to_hex(),
        word(&pins[0], "signed_month")
    );
    assert_eq!(
        result.action_digest.to_hex(),
        word(&pins[1], "signed_month")
    );
    let e = result.effects;
    // Moving the fraction from zero to one changes the distribution
    // but never the signed cost, total benefit, or inventory.
    for n in 0..=11 {
        let fraction = Q::new(n, 11).unwrap();
        let allocation = apply(fraction).unwrap();
        let split = allocation.effects;
        assert_eq!(allocation.change, result.change);
        assert_eq!(allocation.booked_saving_cents, result.booked_saving_cents);
        assert_eq!(allocation.carry_delta_cents, result.carry_delta_cents);
        assert_eq!(split.owner_cost_cents, e.owner_cost_cents);
        assert_eq!(split.saved_dth, e.saved_dth);
        assert_eq!(
            split.shipper_dth,
            e.saved_dth.checked_mul(fraction).unwrap()
        );
        assert_eq!(
            split.owner_dth.checked_add(split.shipper_dth).unwrap(),
            e.saved_dth
        );
        assert_eq!(
            split.recovery_delta_dth,
            split.shipper_dth.checked_neg().unwrap()
        );
        assert_eq!(
            (split.credit_dth, split.tracker_due_dth),
            (Q::ZERO, Q::ZERO)
        );
    }
    let q = |value| J::string(format_rational(value));
    obj([
        ("saved_dth", q(e.saved_dth)),
        ("recovery_delta_dth", q(e.recovery_delta_dth)),
        ("tracker_due_dth", q(e.tracker_due_dth)),
        ("credit_dth", q(e.credit_dth)),
        ("owner_dth", q(e.owner_dth)),
        ("shipper_dth", q(e.shipper_dth)),
        ("owner_net_cents", J::string(e.owner_net_cents.to_string())),
        (
            "shipper_value_cents",
            J::string(e.shipper_value_cents.to_string()),
        ),
        ("preferred", preference(e.owner_preference())),
        ("exact_owner", q(e.exact_owner_net_cents)),
        ("exact_shipper", q(e.exact_shipper_value_cents)),
        ("cost", q(e.owner_cost_cents)),
        ("booked", J::string(result.booked_saving_cents.to_string())),
        ("carry_delta", q(result.carry_delta_cents)),
        ("break_even", threshold(e.break_even_price().unwrap())),
    ])
}

fn fleet_capture(
    first: &StationDay,
    second: &StationDay,
    contract: Alternatives,
    pins: &[J],
) -> Result<J, &'static str> {
    let detail = first.compare_operating_costs(second, contract)?;
    let result = detail.outcome;
    assert_eq!(pins.len(), 8);
    for (arm, signed, group) in [
        (first, result.baseline_digest, &pins[..4]),
        (second, result.action_digest, &pins[4..]),
    ] {
        assert!(
            group
                .iter()
                .all(|p| word(p, "signed_month") == signed.to_hex())
        );
        assert_eq!(
            group
                .iter()
                .filter(|p| word(p, "source") == arm.window_digest().to_hex())
                .count(),
            1
        );
    }
    assert_eq!(detail.change.maintenance_cents, 1500);
    assert_eq!(detail.change.labor_cents, 0);
    if detail.exact_cost_cents == Q::from_integer(1500) {
        assert_eq!(first.compare(second, contract).unwrap(), result);
    } else {
        assert_eq!(
            first.compare(second, contract),
            Err("unmatched station comparison")
        );
    }
    let retention = first.compare_clause(
        second,
        contract.effective..contract.end_exclusive,
        Clause::Retention {
            fraction: Q::new(1, 11).unwrap(),
        },
        contract.cents_per_dth,
    )?;
    assert_eq!(retention.booked_saving_cents, result.booked_saving_cents);
    assert_eq!(retention.carry_delta_cents, result.carry_delta_cents);
    assert_eq!(retention.effects.credit_dth, Q::ZERO);
    let q = |n| J::string(format_rational(n));
    Ok(obj([
        ("saved_dth", q(result.fixed.saved_dth)),
        ("booked", J::string(result.booked_saving_cents.to_string())),
        ("carry_delta", q(result.carry_delta_cents)),
        (
            "power_delta",
            J::string(detail.change.power_cents.to_string()),
        ),
        ("power_carry_delta", q(detail.change.power_carry_cents)),
        ("fixed", q(result.fixed.exact_owner_net_cents)),
        ("preferred", preference(result.fixed.owner_preference())),
        ("tracker", q(result.tracker.exact_owner_net_cents)),
        ("credit_dth", q(result.tracker.credit_dth)),
        ("shipper", q(result.tracker.exact_shipper_value_cents)),
        (
            "retention_owner",
            q(retention.effects.exact_owner_net_cents),
        ),
        (
            "recovery_delta_dth",
            q(retention.effects.recovery_delta_dth),
        ),
    ]))
}

fn decision_capture(base: &J, action: &J, terms: &J) -> Result<J, &'static str> {
    let price = quantity(terms, "price");
    let provisional = quantity(terms, "provisional");
    let world = WorldId::parse(word(base, "world")).unwrap();
    let day = fpline_time::chicago::resolve_chicago_gas_day("2026-02-02".parse().unwrap())
        .unwrap()
        .1;
    let period = day.span();
    let early = TimeInterval::new(
        period.start(),
        period.end().checked_add_seconds(-1).unwrap(),
    )
    .unwrap();
    let cut = "anc_0000000000000001";
    let clauses = BTreeMap::from([
        (
            "fixed",
            fuel_authority(&world, period, Rule::ContractFixed, cut),
        ),
        (
            "tracker",
            fuel_authority(&world, period, Rule::Tracker, cut),
        ),
        (
            "retention",
            fuel_authority(&world, period, Rule::FixedRetention, cut),
        ),
        ("short", fuel_authority(&world, early, Rule::Tracker, cut)),
        (
            "future",
            fuel_authority(&world, period, Rule::Tracker, "anc_9999999999999999"),
        ),
    ]);
    let mut before = FuelScenario {
        clauses: &clauses,
        arms: BTreeMap::new(),
    };
    let mut after = FuelScenario {
        clauses: &clauses,
        arms: BTreeMap::new(),
    };
    let (left, _) = run_case(base, false, Some(&mut before))?;
    let (right, _) = run_case(action, false, Some(&mut after))?;
    let mut observed = Map::new();
    let other_world = WorldId::parse("sim.wabcdef.01234567").unwrap();
    assert!(
        clauses["fixed"]
            .single_cut_for(&other_world, period)
            .is_none()
    );
    for name in ["fixed", "tracker"] {
        let recovery = (name == "tracker").then_some(provisional);
        let result =
            before.arms[name].compare(&after.arms[name], &clauses[name], price, recovery)?;
        assert_eq!(result.authority, clauses[name].decision_reference());
        assert_eq!(
            result.label,
            Label::new([Restriction::Internal, Restriction::NonPublicTf]).unwrap()
        );
        assert_eq!(result.ceiling, Ceiling::Reported);
        let comparison = result.comparison;
        for (arm, revision, month) in [
            (&left, result.baseline_revision, comparison.baseline_digest),
            (
                &right,
                result.intervention_revision,
                comparison.action_digest,
            ),
        ] {
            assert_eq!(revision.to_hex(), word(field(arm, "decision_pins"), name));
            let pins = rows(field(arm, "pins"));
            assert_eq!(pins.len(), 4);
            assert!(
                pins.iter()
                    .all(|pin| word(pin, "signed_month") == month.to_hex())
            );
        }
        let e = comparison.effects;
        let q = |amount| J::string(format_rational(amount));
        observed.insert(
            name.into(),
            obj([
                ("rule", J::string(clauses[name].rule().class())),
                ("saved_dth", q(e.saved_dth)),
                ("bill_delta_dth", q(e.recovery_delta_dth)),
                ("due_dth", q(e.tracker_due_dth)),
                ("credit_dth", q(e.credit_dth)),
                ("cost", q(e.owner_cost_cents)),
                ("owner", q(e.exact_owner_net_cents)),
                ("shipper", q(e.exact_shipper_value_cents)),
                ("preferred", preference(e.owner_preference())),
            ]),
        );
    }
    let first = &before.arms;
    let second = &after.arms;
    let mut reject = |name: &str, a: &FuelArm, b: &FuelArm, contract: &str, rate, recovery| {
        let refusal = a
            .compare(b, &clauses[contract], rate, recovery)
            .unwrap_err();
        observed.insert(name.into(), J::string(refusal));
    };
    let (fixed, changed) = (&first["fixed"], &second["fixed"]);
    for name in ["mixed", "changed", "dates", "action"] {
        reject(name, fixed, &second[name], "fixed", price, None);
    }
    reject("reverse", changed, fixed, "fixed", price, None);
    reject(
        "price",
        fixed,
        changed,
        "fixed",
        price.checked_add(Q::ONE).unwrap(),
        None,
    );
    let (tracker, settled) = (&first["tracker"], &second["tracker"]);
    reject("substitution", tracker, settled, "fixed", price, None);
    reject("missing", tracker, settled, "tracker", price, None);
    reject(
        "unbalanced",
        tracker,
        settled,
        "tracker",
        price,
        Some(provisional.checked_add(Q::ONE).unwrap()),
    );
    for name in ["retention", "short", "future"] {
        let recovery = (name != "retention").then_some(provisional);
        reject(name, &first[name], &second[name], name, price, recovery);
    }
    let authorities = clauses
        .iter()
        .map(|(name, cat)| ((*name).to_owned(), parse(cat.body()).unwrap()))
        .collect();
    let pins = [rows(field(&left, "pins")), rows(field(&right, "pins"))].concat();
    Ok(obj([
        ("observed", J::Object(observed)),
        ("pins", J::Array(pins)),
        ("baseline_pins", field(&left, "decision_pins").clone()),
        ("decision_pins", field(&right, "decision_pins").clone()),
        ("authorities", J::Object(authorities)),
    ]))
}

// The fixed bill exposes the full change in expense. The tracker allocates
// that same benefit between the owner and the shipper, without posting it again.
fn capture(input: &J, terms: &J) -> Result<J, &'static str> {
    let baseline = field(terms, "baseline");
    if input.get("decisions").is_some() {
        return decision_capture(baseline, input, terms);
    }
    let (base, first) = run_case(baseline, true, None)?;
    let (action, second) = run_case(input, true, None)?;
    let price = quantity(terms, "price");
    let (first, second) = (first.unwrap(), second.unwrap());
    let pins = [rows(field(&base, "pins")), rows(field(&action, "pins"))].concat();
    if terms.get("retention").is_some() {
        let observed = retention(&first, &second, terms, &pins);
        return Ok(obj([("observed", observed), ("pins", J::Array(pins))]));
    }
    let contract = Alternatives {
        effective: word(terms, "effective").parse().unwrap(),
        end_exclusive: word(terms, "end_exclusive").parse().unwrap(),
        cents_per_dth: price,
        fixed_owner_share: quantity(terms, "owner_share"),
        provisional_dth: quantity(terms, "provisional"),
    };
    if input.get("select").is_some() {
        let observed = fleet_capture(&first, &second, contract, &pins)
            .unwrap_or_else(|reason| obj([("refused", J::string(reason))]));
        return Ok(obj([("observed", observed), ("pins", J::Array(pins))]));
    }
    let operating = terms.get("operating") == Some(&J::Bool(true));
    let strict = first.compare(&second, contract);
    let detailed = first.compare_operating_costs(&second, contract);
    let changed_usage = ["power_kwh", "labor_minutes"]
        .into_iter()
        .any(|key| field(approved_row(baseline), key) != field(approved_row(input), key));
    if changed_usage {
        assert_eq!(strict, Err("unmatched station comparison"));
    } else {
        assert_eq!(
            strict.as_ref(),
            detailed.as_ref().map(|value| &value.outcome)
        );
    }
    let comparison = if operating {
        detailed.as_ref().map(|value| &value.outcome)
    } else {
        strict.as_ref()
    }
    .map_err(|reason| *reason);
    if let Err(reason) = comparison.as_ref()
        && *reason != "unbalanced capture"
    {
        if !operating && changed_usage {
            // capture_wrong_power still fails the strict comparison.
            let value = detailed.as_ref().unwrap();
            assert_eq!(value.change.power_cents, 0);
            assert_eq!(value.change.power_carry_cents, Q::new(1, 2).unwrap());
        }
        return Ok(obj([
            ("observed", obj([("refused", J::string(*reason))])),
            ("pins", J::Array(pins)),
        ]));
    }
    // Keep the independent recomputation from the service trial and
    // readings. No expected amounts come from the production comparison.
    let (before, before_carry, before_power) = capture_arm(baseline, &base, price);
    let (after, after_carry, after_power) = capture_arm(input, &action, price);
    let delta = |account: &str| {
        let amount = |r: &J| {
            word(field(field(r, "observed"), "trial"), account)
                .parse::<i128>()
                .unwrap()
        };
        amount(&action).checked_sub(amount(&base)).unwrap()
    };
    let cost = delta("864") + delta("853") + delta("855");
    let power_carry = after_power.checked_sub(before_power).unwrap();
    let exact_cost = Q::from_integer(cost).checked_add(power_carry).unwrap();
    if !operating {
        assert_eq!((delta("853"), delta("855")), (0, 0));
        assert_eq!(power_carry, Q::ZERO);
    }
    let fixed = Terms {
        effective: word(terms, "effective").parse().unwrap(),
        end_exclusive: word(terms, "end_exclusive").parse().unwrap(),
        clause: Some(Clause::Fixed {
            owner_share: quantity(terms, "owner_share"),
        }),
        approved_cents_per_dth: Some(price),
        owner_cost_cents: exact_cost,
    };
    let tracker = Terms {
        clause: Some(Clause::Tracker {
            provisional: quantity(terms, "provisional"),
        }),
        ..fixed
    };
    let owner = compare(before, after, fixed);
    let shared = compare(before, after, tracker);
    let residual = after.residual().unwrap();
    assert_eq!(before.residual().unwrap(), Q::ZERO);
    if residual != Q::ZERO {
        assert_eq!(comparison.unwrap_err(), "unbalanced capture");
        assert_eq!(detailed.as_ref().unwrap_err(), &"unbalanced capture");
        let invalid = Err(fpline_tariff::capture::Error::Incompatible);
        assert_eq!(owner, invalid);
        assert_eq!(shared, invalid);
        let observed = obj([
            ("refused", J::string("unbalanced capture")),
            ("unallocated_dth", J::string(format_rational(residual))),
        ]);
        return Ok(obj([("observed", observed), ("pins", J::Array(pins))]));
    }
    let comparison = comparison?;
    let detail = detailed.as_ref().unwrap();
    assert_eq!(comparison, &detail.outcome);
    assert_eq!(detail.change.labor_cents, delta("853"));
    assert_eq!(detail.change.power_cents, delta("855"));
    assert_eq!(detail.change.maintenance_cents, delta("864"));
    assert_eq!(detail.change.power_carry_cents, power_carry);
    assert_eq!(detail.exact_cost_cents, exact_cost);
    assert_eq!(
        comparison.baseline_digest.to_hex(),
        word(&pins[0], "signed_month")
    );
    assert_eq!(
        comparison.action_digest.to_hex(),
        word(&pins[1], "signed_month")
    );
    assert_eq!(comparison.fixed, owner.unwrap());
    assert_eq!(comparison.tracker, shared.unwrap());
    let (owner, shared) = (comparison.fixed, comparison.tracker);
    assert_eq!(owner.saved_dth, shared.saved_dth);
    let required_share = owner.break_even_fixed_share().unwrap();
    assert_eq!(shared.break_even_fixed_share().unwrap(), required_share);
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
    assert_eq!(delta("232"), -delta("854") - delta("855") - delta("864"));
    assert_eq!(delta("242"), -delta("853"));
    assert_eq!(delta("232") + delta("242"), booked);
    let carry = before_carry
        .checked_sub(after_carry)
        .unwrap()
        .checked_sub(power_carry)
        .unwrap();
    assert_eq!(comparison.booked_saving_cents, booked);
    assert_eq!(comparison.carry_delta_cents, carry);
    assert_eq!(comparison.incremental_cost_cents, cost);
    if !operating && price == Q::from_integer(400) && owner.saved_dth == Q::from_integer(10) {
        let BreakEven::At(share) = required_share else {
            panic!("the reference saving must cover the cost at a feasible share");
        };
        assert_eq!(share, Q::new(3, 8).unwrap());
        let split = first
            .compare(
                &second,
                Alternatives {
                    fixed_owner_share: share,
                    ..contract
                },
            )
            .unwrap();
        assert_eq!(split.fixed.owner_net_cents, 0);
        assert_eq!(split.fixed.shipper_value_cents, 2500);
        assert_eq!(split.fixed.owner_preference(), OwnerPreference::Tie);
        assert_eq!(split.fixed.break_even_price(), Ok(BreakEven::At(price)));
        assert_eq!(split.tracker, shared);
    }
    let exact = Q::from_integer(booked).checked_add(carry).unwrap();
    // Reconcile each BD-1008 allocation to the signed invoices before
    // rounding. In the carry cases the exact owner net is +/- 1/19 cent.
    for result in [owner, shared] {
        assert_eq!(result.owner_cost_cents, exact_cost);
        assert_eq!(result.approved_cents_per_dth, price);
        assert_eq!(
            result
                .exact_owner_net_cents
                .checked_add(result.exact_shipper_value_cents)
                .unwrap(),
            exact
        );
    }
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
    // Each principal rounds separately. With a fractional power cost and
    // a fractional gas benefit these rounded amounts can differ by a cent.
    let shipper = shared.shipper_dth.checked_mul(price).unwrap();
    assert_eq!(shipper.checked_sub(exact_cost).unwrap(), exact);
    assert_eq!(
        shared.shipper_value_cents,
        shipper.round(RoundingMode::HalfEven).unwrap().value
    );
    assert_eq!(
        shared.owner_net_cents,
        -exact_cost.round(RoundingMode::HalfEven).unwrap().value
    );
    if !operating {
        assert_eq!(
            owner.owner_net_cents,
            shared.owner_net_cents + shared.shipper_value_cents
        );
    }
    let mut observed = obj([
        ("saved_dth", J::string(format_rational(owner.saved_dth))),
        (
            "fixed_break_even_price",
            threshold(owner.break_even_price().unwrap()),
        ),
        (
            "tracker_break_even_price",
            threshold(shared.break_even_price().unwrap()),
        ),
        ("break_even_fixed_share", threshold(required_share)),
        (
            "exact_fixed_owner",
            J::string(format_rational(owner.exact_owner_net_cents)),
        ),
        ("fixed_preferred", preference(owner.owner_preference())),
        (
            "exact_tracker_owner",
            J::string(format_rational(shared.exact_owner_net_cents)),
        ),
        ("tracker_preferred", preference(shared.owner_preference())),
        (
            "exact_shipper_value",
            J::string(format_rational(shared.exact_shipper_value_cents)),
        ),
        ("fixed_owner", J::string(owner.owner_net_cents.to_string())),
        ("booked_owner", J::string(booked.to_string())),
        ("carry_delta", J::string(format_rational(carry))),
        (
            "owner_cost",
            J::string(format_rational(detail.exact_cost_cents)),
        ),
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
    if operating {
        for (key, value) in [
            ("labor_delta", detail.change.labor_cents.to_string()),
            (
                "maintenance_delta",
                detail.change.maintenance_cents.to_string(),
            ),
            ("power_delta", detail.change.power_cents.to_string()),
            (
                "power_carry_delta",
                format_rational(detail.change.power_carry_cents),
            ),
        ] {
            map(&mut observed).insert(key.into(), J::string(value));
        }
    }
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
        None => run_case(&input, false, None).map(|(result, _)| result),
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
        &steps[57..66],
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
    let unmatched = [
        "capture_wrong_boundary",
        "capture_wrong_tracker",
        "capture_wrong_quote",
        "capture_wrong_composition",
        "capture_wrong_price",
        "capture_wrong_retained",
        "capture_wrong_power",
        "capture_wrong_period",
        "capture_wrong_delivery",
    ];
    assert_eq!(&steps[66..75], unmatched);
    assert_eq!(steps[75], "capture_precise");
    assert_eq!(&denied[38..47], unmatched);
    assert_eq!(
        &steps[76..88],
        [
            "capture_source",
            "operating_power",
            "operating_labor",
            "operating_same_bill",
            "operating_mixed",
            "operating_offset",
            "operating_no_gas_change",
            "operating_two_carries",
            "operating_unchanged",
            "operating_reuse",
            "operating_rate",
            "operating_negative_cost",
        ]
    );
    assert_eq!(
        &denied[47..51],
        [
            "capture_source",
            "operating_reuse",
            "operating_rate",
            "operating_negative_cost"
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
        &denied[..38],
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
    assert_eq!(steps[88], "shared_boundary");
    assert_eq!(steps[89], "month_pair");
    assert_eq!(
        &steps[90..95],
        [
            "balanced_windows",
            "offsetting_windows",
            "opposing_carries",
            "ending_purchased",
            "ending_retained"
        ]
    );
    assert_eq!(
        &steps[95..107],
        [
            "retention_save",
            "retention_negative",
            "retention_excess",
            "retention_expired",
            "retention_price",
            "retention_worse",
            "retention_unchanged",
            "retention_flip",
            "retention_low",
            "retention_tie",
            "retention_high",
            "retention_power",
        ]
    );
    assert_eq!(&denied[51..55], &steps[96..100]);
    assert_eq!(
        &steps[107..116],
        [
            "fleet_fixed",
            "fleet_wrong_station",
            "fleet_wrong_day",
            "fleet_wrong_retained",
            "fleet_wrong_pair",
            "fleet_low",
            "fleet_tie",
            "fleet_high",
            "fleet_power"
        ]
    );
    assert_eq!(&denied[55..], &steps[108..112]);
    assert_eq!(&steps[116..], ["decision_fuel", "decision_capture"]);
    assert_eq!(steps.len(), 118);
    assert_eq!(entries.len(), steps.len() + 2);
}
