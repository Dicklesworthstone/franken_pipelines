//! BD-142. Require the transport, correction and restart trace.
#![cfg(all(unix, feature = "m1"))]
mod month_replay;

use fpline_core::{Digest, WorldId, hash::hash};
use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{
    Envelope,
    json::{MAX_BYTES, Value as J, encode, parse},
};
use fpline_fa_bridge::{ChartOfAccounts, EntryClass, month};
use fpline_service::station_capture::StationSeries;
use fpline_units::Rational;
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn last_cut(export: &mut BTreeMap<String, J>) -> &mut BTreeMap<String, J> {
    let Some(J::Array(cuts)) = export.get_mut("vintages") else {
        panic!()
    };
    let Some(J::Object(cut)) = cuts.last_mut() else {
        panic!()
    };
    cut
}

fn assert_refunds(step: &str, verified: &month::Verified) {
    use month::RefundState::{Accrued, Unapproved, Withdrawn};
    let paid = &verified.settlements;
    if step == "parties.export" {
        let Accrued(reserve) = &paid[0].refund else {
            panic!()
        };
        assert_eq!(reserve.through, "2027-03-31");
        assert!(verified.fold.active_keys.contains(&reserve.key));
        assert_eq!(reserve.agreements.len(), 2);
        assert_eq!(reserve.by_shipper_cents.len(), 2);
        assert_eq!(
            (
                reserve.principal_cents,
                reserve.interest_cents,
                reserve.total_cents
            ),
            (3000000, 987, 3000987)
        );
        for (id, party, principal, interest) in [
            ("sa_A", "ship_one", 2000000, 658),
            ("sa_split", "ship_two", 1000000, 329),
        ] {
            let item = &reserve.agreements[id];
            assert_eq!(item.shipper, party);
            assert_eq!(item.filing, "TRF-FT-1");
            assert_eq!(item.bill_root, paid[0].agreements[id].bills[0].cas_root);
            assert_eq!(
                (item.principal_cents, item.interest_cents),
                (principal, interest)
            );
            assert_eq!(item.total_cents, principal + interest);
            assert_eq!(reserve.by_shipper_cents[party], item.total_cents);
        }
    } else if step.starts_with("refund.") {
        assert_eq!(paid[0].refund, Unapproved);
        let Accrued(first) = &paid[1].refund else {
            panic!()
        };
        assert_eq!(first.total_cents, 2000658);
        assert_eq!(first.agreements["sa_A"].interest_cents, 658);
        assert_eq!(first.by_shipper_cents["ship_one"], 2000658);
        assert_eq!(first.key, verified.documents[6].body.key.as_str());
        if step.starts_with("refund.retired") {
            assert_eq!(paid.len(), 4);
            let Accrued(second) = &paid[2].refund else {
                panic!()
            };
            assert_eq!(first.agreements, second.agreements);
            assert_eq!(second.key, verified.documents[11].body.key.as_str());
            let Withdrawn { key, withdraws } = &paid[3].refund else {
                panic!()
            };
            assert_eq!(key, verified.documents[16].body.key.as_str());
            assert_eq!(*withdraws, second.key);
            assert!(
                !verified
                    .fold
                    .active_keys
                    .iter()
                    .any(|k| k.contains(":fa.close-refund:"))
            );
        } else {
            assert_eq!(paid.len(), 2);
            assert!(verified.fold.active_keys.contains(&first.key));
        }
    } else {
        assert!(paid.iter().all(|p| p.refund == Unapproved));
    }
}

// BD-1017. The same gas purchase survives both a price reversal and
// withdrawal. Historical exports must use the selected approval's price.
fn read_station_month(
    step: &str,
    packet: &[u8],
    expected: &month::Expected<'_>,
    key: &month::SigningKey,
) {
    use month::FuelState::{Priced, Unapproved, Withdrawn};
    let n = packet.iter().position(|&b| b == b'\n').unwrap() + 1;
    let (line, source) = packet.split_at(n);
    assert!(!source.contains(&b'\n'));
    let paper = parse(source).unwrap();
    let series = StationSeries::read_export(line, expected, key, &paper).unwrap();
    let mut data = Envelope::decode_line(line).unwrap().into_spec().data;
    let detail = data.remove("station_detail").unwrap();
    let boundary = &series.boundaries["sys_clock"];
    assert_eq!(boundary.tracker, "trk_billing");
    assert_eq!(boundary.inventory_change_dth, Rational::from_integer(5000));
    assert_eq!(boundary.purchased_dth, Rational::from_integer(100));
    assert_eq!(boundary.retained_dth, Rational::from_integer(14900));
    assert!(boundary.residuals.is_empty());
    let expenses = series.expenses().unwrap();
    assert_eq!(expenses.gas_cents, 40000);
    assert_eq!(
        expenses.retained_value_cents,
        Rational::from_integer(5960000)
    );
    assert_eq!(expenses.posted_cents(), Ok(41502));
    assert_eq!(
        expenses.exact_cents().unwrap(),
        Rational::new(83003, 2).unwrap()
    );

    let fuel = &series.month.fuel_history;
    let (credit, agreements) = match (step, fuel.as_slice()) {
        ("base.station.credit", [Priced(_)]) => (42347550, 2),
        ("base.station.zero", [Priced(old), Priced(_)]) => {
            assert_eq!(old["sys_clock"].signed_cents, 42347550);
            (0, 2)
        }
        ("base.station.shortfall", [Priced(_)]) => {
            assert_eq!(series.month.settlements.len(), 1);
            (-93164610, 1)
        }
        ("station.preview", [Unapproved])
        | ("station.withdraw", [Unapproved, Priced(_), Withdrawn])
        | ("station.carry", [Unapproved, Priced(_), Withdrawn, Withdrawn]) => (0, 0),
        _ => panic!("unexpected tracker history at {step}"),
    };
    let gas = series.month.fold.balance("GasCo", "854", "USD");
    assert_eq!(gas.net_debit_minor().unwrap(), 40000 + credit);
    if let Some(Priced(rows)) = fuel.last() {
        assert_eq!(rows.len(), 1);
        let tracker = &rows["sys_clock"];
        assert_eq!(tracker.signed_cents, credit);
        assert_eq!(tracker.agreements.len(), agreements);
        assert_eq!(tracker.tracker, boundary.tracker);
    }

    // A producer could sign a report from another plan, or substitute a
    // different index with identical cents. Keep the journal, approval,
    // quantities and actual rates unchanged. The generic fold still verifies.
    let reissue = |mut export: BTreeMap<String, J>, report: &J| {
        export.remove("manifest_mac").unwrap();
        let bytes = encode(&J::Object(export.clone())).unwrap();
        let tag = month::sign_manifest(&bytes, &Digest::from_bytes(*key).to_hex()).unwrap();
        export.insert("manifest_mac".into(), J::string(tag));
        let bytes = encode(&J::Object(export)).unwrap();
        let selected = month::Expected {
            digest: hash(&bytes),
            ..*expected
        };
        let chart = ChartOfAccounts::part201_accruals().unwrap();
        assert!(month::verify(&bytes, &selected, &chart, key).is_ok());
        assert_eq!(
            StationSeries::read(&bytes, &selected, key, &paper, report).err(),
            Some("station and transport evidence differ")
        );
    };
    let J::Object(mut export) = data.remove("outbox").unwrap() else {
        panic!()
    };
    let mut changed = export.clone();
    let mut other = detail.clone();
    let J::Object(fields) = &mut other else {
        panic!()
    };
    fields.insert(
        "meter_plan_digest".into(),
        J::string(hash(b"other plan").to_hex()),
    );
    let Some(J::Object(stations)) = last_cut(&mut changed).get_mut("stations") else {
        panic!()
    };
    stations.insert(
        "detail_digest".into(),
        J::string(hash(&encode(&other).unwrap()).to_hex()),
    );
    reissue(changed, &other);
    if let Some(J::Array(prices)) = last_cut(&mut export).get_mut("tracker_inputs") {
        let [J::Object(row)] = prices.as_mut_slice() else {
            panic!()
        };
        let doc = row.get_mut("document").unwrap();
        let J::Object(fields) = doc else { panic!() };
        assert_eq!(
            fields.insert("source".into(), J::string("idx_other")),
            Some(J::string("idx_march"))
        );
        let pin = hash(&encode(doc).unwrap());
        row.insert("document_digest".into(), J::string(pin.to_hex()));
        reissue(export, &detail);
    }
}

// Use the daemon's nonzero -> zero -> nonzero history. Its middle cut
// already reversed the journal entry, so an explicit withdrawal has the
// same journal and final trial. Only the adoption distinguishes the two
// cases below. Give each observation a distinct, increasing anchor.
fn withdrawal_before_reinstatement(
    mut month: BTreeMap<String, J>,
    recorded: &str,
    corrected_share: Option<usize>,
) -> BTreeMap<String, J> {
    let Some(J::Array(cuts)) = month.get_mut("vintages") else {
        panic!()
    };
    let last = recorded
        .strip_prefix("anc_")
        .unwrap()
        .parse::<u64>()
        .unwrap();
    assert!(last >= 3);
    for (index, number) in [(1, last - 2), (2, last - 1)] {
        let J::Object(cut) = &mut cuts[index] else {
            panic!()
        };
        let anchor = format!("anc_{number:016}");
        cut.insert("recorded".into(), J::string(&anchor));
        let Some(J::Object(pin)) = cut.get_mut("billing") else {
            panic!()
        };
        pin.insert(
            "anchor_digest".into(),
            J::string(hash(anchor.as_bytes()).to_hex()),
        );
        pin.insert("anchor".into(), J::string(anchor));
    }
    let J::Object(cut) = &mut cuts[2] else {
        panic!()
    };
    let Some(J::Object(status)) = cut.get_mut("transport") else {
        panic!()
    };
    status.insert("close-tracker".into(), J::string("withdrawn"));
    assert!(cut.remove("tracker_inputs").is_some());
    let mut source = cut.remove("tracker_billing").unwrap();
    let J::Object(data) = &mut source else {
        panic!()
    };
    data.insert("eligible".into(), J::Bool(false));
    let Some(J::Array(rows)) = data.get_mut("agreements") else {
        panic!()
    };
    assert_eq!(rows.len(), 2);
    for (index, row) in rows.iter_mut().enumerate() {
        let J::Object(share) = row else { panic!() };
        assert!(share.remove("true_up").is_some());
        share.insert("state".into(), J::string("missing_true_up"));
        if corrected_share == Some(index) {
            let Some(J::Array(changes)) = share.get_mut("adoptions") else {
                panic!()
            };
            assert!(changes.is_empty());
            changes.push(J::Object(BTreeMap::from([
                ("ppa_ref".into(), J::string("ppa_a")),
                ("source_vintage".into(), J::string("clm_mar_v2")),
                ("receipt".into(), J::string(hash(b"adopted").to_hex())),
            ])));
        }
    }
    let Some(J::Object(pin)) = cut.get_mut("billing") else {
        panic!()
    };
    pin.insert(
        "input".into(),
        J::string(hash(&encode(&source).unwrap()).to_hex()),
    );
    cut.insert("withdrawal_billing".into(), source);
    month
}

// Rebuild the actual approval twice, first unchanged and then with a
// different journal. The trial and the billed amounts must stay identical.
fn check_transport_journal(
    step: &str,
    export: &BTreeMap<String, J>,
    chart: &ChartOfAccounts,
    key: &month::SigningKey,
    reject: impl Fn(BTreeMap<String, J>),
) {
    #[derive(Clone, Copy, Debug)]
    enum Edit {
        Swap(&'static str, &'static str),
        AdjustUsage,
        Reclassify(&'static str),
        TrackerParty,
    }
    use Edit::*;
    let variants: &[Edit] = match step {
        "parties.export" => &[
            Swap("rev-firm", "rev-usage"),
            Swap("close-refund", "rev-firm"),
            AdjustUsage,
            Reclassify("rev-firm"),
            Reclassify("close-refund"),
        ],
        "tracker.credit" => &[TrackerParty, Reclassify("close-tracker")],
        "refund.export" => &[Swap("close-tracker", "close-refund")],
        _ => return,
    };
    let J::Array(vintages) = &export["vintages"] else {
        panic!()
    };
    let secret = Digest::from_bytes(*key).to_hex();
    let mut control = export.clone();
    month_replay::replay(&mut control, chart, &secret, |_, _, _| {})
        .expect("replay original month");
    assert_eq!(&control, export);
    for &edit in variants {
        let mut candidate = export.clone();
        month_replay::replay(&mut candidate, chart, &secret, |i, cut, entries| {
            if i + 1 != vintages.len() {
                return;
            }
            let index = |kind: &str| {
                entries
                    .iter()
                    .position(|e| e.key.slot_kind() == kind)
                    .unwrap()
            };
            match edit {
                Swap(left, right) => {
                    let (a, b) = (index(left), index(right));
                    assert!(a < b);
                    entries.swap(a, b);
                }
                AdjustUsage => {
                    let usage = index("rev-usage");
                    assert_eq!(entries[usage].entry_class, EntryClass::Original);
                    entries[usage].entry_class = EntryClass::Adjusting {
                        approvals: vec![cut.get("approval").unwrap().as_str().unwrap().into()],
                    };
                }
                Reclassify(kind) => {
                    let slot = index(kind);
                    entries[slot].entry.as_mut().unwrap().source_workflow = Some("Reclass".into());
                }
                TrackerParty => {
                    let slot = index("close-tracker");
                    for line in &mut entries[slot].entry.as_mut().unwrap().lines {
                        assert!(
                            line.dimensions
                                .insert("party".into(), "ship_one".into())
                                .is_none()
                        );
                    }
                }
            }
        })
        .expect("edited transport must pass the generic shadow fold");
        assert_ne!(candidate["fold_digest"], export["fold_digest"], "{edit:?}");
        for field in ["trial_cents", "register_count", "active_count"] {
            assert_eq!(candidate[field], export[field], "{edit:?}");
        }
        let J::Array(cuts) = &candidate["vintages"] else {
            panic!()
        };
        assert_eq!(cuts.len(), vintages.len());
        for (old, new) in vintages.iter().zip(cuts) {
            assert_eq!(old.get("active_keys"), new.get("active_keys"), "{edit:?}");
            assert_eq!(old.get("transport"), new.get("transport"), "{edit:?}");
        }
        reject(candidate);
    }
}

// Read the real synthetic daemon's signed month with the independent
// consumer. Its key stays in the fixture data directory, outside the
// request, the driver, the log and the daemon's exported bytes.
#[test]
#[ignore = "called for each signed export by bd142_transport.py"]
fn read_transport_month() {
    let arg = |name| std::env::var(name).unwrap();
    // One bounded CLI result plus a station paper or the earlier paid result.
    let mut packet = Vec::new();
    std::io::stdin()
        .take((2 * MAX_BYTES + 1) as u64)
        .read_to_end(&mut packet)
        .unwrap();
    assert!(packet.len() <= 2 * MAX_BYTES);
    let world = WorldId::parse(&arg("BD142_WORLD")).unwrap();
    let recorded = arg("BD142_RECORDED");
    let expected = month::Expected {
        digest: Digest::parse_hex(&arg("BD142_DIGEST")).unwrap(),
        world: &world,
        book: "bk_gas",
        entity: "GasCo",
        period: "2027-03",
        recorded: &recorded,
        workpaper: Digest::parse_hex(&arg("BD142_APPROVED")).unwrap(),
    };
    let step = arg("BD142_STEP");
    let chart = if step == "plant.export" {
        ChartOfAccounts::part201_accruals().unwrap()
    } else {
        ChartOfAccounts::from_toml(include_str!(
            "../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap()
    };
    let key: [u8; 32] = fs::read("ops/books/lane_secret.key")
        .unwrap()
        .try_into()
        .ok()
        .unwrap();
    if step.starts_with("base.station.") || step.starts_with("station.") {
        read_station_month(&step, &packet, &expected, &key);
        println!("BD142_MONTH_VERIFIED");
        return;
    }
    let (line, prior) = packet.split_at(packet.iter().position(|&b| b == b'\n').unwrap() + 1);
    let checked = fpline_service::books_export::verify(line, &expected, &chart, &key).unwrap();
    let reply = Envelope::decode_line(line).unwrap();
    let restored = step.starts_with("zero.restored");
    if step.starts_with("zero.current") || restored {
        let earlier = month::Expected {
            digest: Digest::parse_hex(&arg("BD142_PRIOR_DIGEST")).unwrap(),
            recorded: &arg("BD142_PRIOR_RECORDED"),
            workpaper: Digest::parse_hex(&arg("BD142_PRIOR_APPROVED")).unwrap(),
            ..expected
        };
        let extended = fpline_service::books_export::verify_extension(
            prior, &earlier, line, &expected, &chart, &key,
        )
        .unwrap();
        assert_eq!(extended.month.fold, checked.fold);
        let movements = |correction: &J, expected: &[(&str, &str)]| {
            let Some(J::Array(accounts)) = correction.get("accounts") else {
                panic!()
            };
            let changes: Vec<_> = accounts
                .iter()
                .map(|row| {
                    (
                        row.get("account").unwrap().as_str().unwrap(),
                        row.get("change_cents").unwrap().as_str().unwrap(),
                    )
                })
                .collect();
            assert_eq!(changes, expected);
        };
        assert_eq!(extended.corrections.len(), if restored { 3 } else { 1 });
        let change = &extended.corrections[0];
        movements(change, &[("131", "-1"), ("489.2", "1")]);
        let Some(J::Array(postings)) = change.get("postings") else {
            panic!()
        };
        let withdrawal = postings.last().unwrap();
        assert_eq!(
            withdrawal.get("action").and_then(J::as_str),
            Some("withdraw")
        );
        assert_eq!(
            withdrawal.get("prior_key").and_then(J::as_str),
            checked.settlements[0].usage_key.as_deref()
        );
        let paid = &checked.settlements[0];
        let usage = paid.usage_key.as_deref().unwrap();
        let revenue = checked.explain_account("489.2").unwrap().unwrap();
        let undo = revenue
            .lines
            .iter()
            .find(|l| l.row.reversed && l.source_document.body.key.as_str() == usage)
            .unwrap();
        assert_eq!(
            withdrawal.get("key").and_then(J::as_str),
            Some(undo.row.key.as_str())
        );
        assert_eq!(undo.source_approval.approval, paid.approval);
        assert_ne!(undo.approval.approval, undo.source_approval.approval);
        assert_eq!(undo.source_line.side.as_str(), "credit");
        assert_eq!(undo.row.side.as_str(), "debit");
        assert_eq!(undo.row.minor, 1);
        if restored {
            let [_, zero, confirmed, last] = checked.settlements.as_slice() else {
                panic!("expected four paid approvals")
            };
            assert!(zero.usage_key.is_none() && confirmed.usage_key.is_none());
            assert_eq!(undo.approval.approval, zero.approval);
            movements(&extended.corrections[1], &[]);
            movements(&extended.corrections[2], &[("131", "1"), ("489.2", "-1")]);
            let Some(J::Array(postings)) = extended.corrections[2].get("postings") else {
                panic!()
            };
            let restart = postings.last().unwrap();
            let new_key = last.usage_key.as_deref().unwrap();
            assert!(new_key.ends_with(":g2"));
            assert!(last.firm_key.as_deref().unwrap().ends_with(":g3"));
            assert_eq!(restart.get("key").and_then(J::as_str), Some(new_key));
            assert_eq!(restart.get("prior_key"), Some(&J::Null));
            assert_eq!(restart.get("action").and_then(J::as_str), Some("post"));
            let credit = revenue.lines.last().unwrap();
            assert_eq!(credit.row.key, new_key);
            assert_eq!(credit.source_document.body.key.as_str(), new_key);
            assert_eq!(credit.source_approval.approval, last.approval);
            assert!(!credit.row.reversed);
            assert_eq!(credit.row.side.as_str(), "credit");
            assert_eq!(credit.row.minor, 1);
            let agreement = &last.agreements["sa_A"];
            assert_eq!(agreement.collections["cash_restored"], 620000001);
            assert_eq!(
                agreement
                    .bills
                    .iter()
                    .map(|b| b.delta_cents)
                    .collect::<Vec<_>>(),
                [620000001, -1, 0, 1]
            );
            assert_eq!(
                last.meter_closes[&agreement.boundary].residual_dth,
                Rational::from_integer(-5000)
            );
        }
    } else {
        assert!(prior.is_empty(), "unexpected extra CLI frame");
    }
    let raw = encode(&reply.data()["outbox"]).unwrap();
    assert_eq!(checked.fold.basis_state().as_str(), "ShadowUncertified");
    let selected = checked.approvals.last().unwrap();
    assert_eq!(selected.workpaper_digest, expected.workpaper);
    assert_eq!(selected.recorded, recorded);
    assert_eq!(selected.active_keys, checked.fold.active_keys);
    assert_eq!(selected.document_range.end, checked.documents.len());
    for paid in &checked.settlements {
        let cut = checked
            .approvals
            .iter()
            .find(|cut| cut.workpaper_digest == paid.workpaper_digest)
            .unwrap();
        assert_eq!(cut.approval, paid.approval);
        assert_eq!(cut.workpaper, paid.workpaper);
        assert_eq!(cut.recorded, paid.recorded);
        assert!(cut.anchor_digest.is_some());
        for key in [&paid.firm_key, &paid.usage_key].into_iter().flatten() {
            assert_eq!(checked.approval_for_key(key), Some(cut));
            assert!(cut.active_keys.contains(key));
        }
    }
    assert_refunds(&step, &checked);
    if step == "parties.export" {
        let [paid] = checked.settlements.as_slice() else {
            panic!()
        };
        assert_eq!(paid.workpaper_digest, expected.workpaper);
        assert_eq!(paid.recorded, recorded);
        assert_eq!(paid.workpaper, "wkp_transport_1");
        assert_eq!(paid.agreements.len(), 2);
        for key in [&paid.firm_key, &paid.usage_key] {
            assert!(checked.fold.active_keys.contains(key.as_ref().unwrap()));
        }
        let a = &paid.agreements["sa_A"];
        assert_eq!(paid.meter_closes.len(), 1);
        assert!(paid.meter_closes[&a.boundary].balanced_current_close);
        assert_eq!((a.firm_cents, a.usage_cents), (620000000, 7440000));
        assert_eq!(
            a.collections,
            BTreeMap::from([
                ("cash_first".into(), 600000000),
                ("cash_final".into(), 27440000),
            ])
        );
        let b = &paid.agreements["sa_split"];
        assert_eq!(b.boundary, a.boundary);
        assert_eq!(
            b.collections,
            BTreeMap::from([("cash_second".into(), 627440000)])
        );
        assert_eq!(b.bills[0].delta_cents, 627440000);
        assert_ne!(a.bills[0].cas_root, b.bills[0].cas_root);
    } else if step.starts_with("zero.current") {
        let [first, last] = checked.settlements.as_slice() else {
            panic!()
        };
        assert_eq!(last.workpaper_digest, expected.workpaper);
        let before = &first.agreements["sa_A"];
        let after = &last.agreements["sa_A"];
        // The bill is fully paid at both cuts. The adopted meter changes
        // have not yet been incorporated in a new provisional statement.
        let original = &first.meter_closes[&before.boundary];
        let corrected = &last.meter_closes[&after.boundary];
        assert!(original.balanced_current_close);
        assert_eq!(original.residual_dth, Rational::ZERO);
        assert_eq!(original.closed_tickets, original.current_tickets);
        assert_eq!(original.billing_close_root, original.close_root);
        assert_eq!(original.billing_close_root, corrected.billing_close_root);
        assert_eq!(original.close_root, corrected.close_root);
        assert_eq!(original.close_seq, corrected.close_seq);
        assert_eq!(original.closed_tickets, corrected.closed_tickets);
        assert_ne!(corrected.closed_tickets, corrected.current_tickets);
        assert!(!corrected.balanced_current_close);
        // Only March 1 receipts changed, from 480,000 to 430,000 Dth.
        assert_eq!(corrected.residual_dth, Rational::from_integer(-50_000));
        assert!(first.usage_key.is_some() && last.usage_key.is_none());
        assert_eq!(before.usage_cents, 1);
        assert_eq!(after.usage_cents, 0);
        assert_eq!(before.bills, after.bills[..1]);
        assert_eq!(
            after
                .bills
                .iter()
                .map(|b| b.delta_cents)
                .collect::<Vec<_>>(),
            [620000001, -1, 0]
        );
        assert_eq!(
            after.bills[2].adoption.as_ref().unwrap().source_vintage,
            "clm_mar_v2"
        );
        assert_eq!(after.collections["cash_after"], 620000000);
    } else if step.starts_with("tracker.") || step == "plant.export" {
        assert!(checked.settlements.is_empty());
    }

    // A producer can make an accounting error before it signs. Preserve
    // every journal byte and give the changed summary a genuine test MAC.
    let J::Object(mut export) = parse(&raw).unwrap() else {
        panic!()
    };
    let J::Array(vintages) = &export["vintages"] else {
        panic!()
    };
    let fuel = &checked.fuel_history;
    assert_eq!(fuel.len(), vintages.len());
    let priced = |i: usize, dth, cents, agreements: &[&str]| {
        let month::FuelState::Priced(positions) = &fuel[i] else {
            panic!("missing fuel at {step} approval {i}")
        };
        assert_eq!(positions.len(), 1);
        let one = &positions["sys_clock"];
        assert_eq!(one.tracker, "trk_billing");
        assert_eq!(one.clause, "fuel-reset-1");
        assert_eq!(one.closing_dth, Rational::from_integer(dth));
        assert_eq!(one.signed_cents, cents);
        assert_eq!(
            one.agreements
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            agreements
        );
    };
    let shared = &["sa_A", "sa_split"];
    if step.starts_with("tracker.") {
        assert_eq!(fuel[0], month::FuelState::Unapproved);
        if step.starts_with("tracker.zero.") {
            priced(1, 130200, 0, shared);
            assert!(fuel[2..].iter().all(|s| *s == month::FuelState::Withdrawn));
            // The only receipt each time is for tax. Retain the approval
            // that priced the gas at zero and any subsequent withdrawals.
            assert_eq!(checked.approvals.len(), fuel.len());
            for (i, cut) in checked.approvals.iter().enumerate() {
                assert_eq!(cut.generation, i);
                assert_eq!(cut.workpaper, format!("wkp_transport_{i}"));
                let J::Object(row) = &vintages[i] else {
                    panic!()
                };
                let source = match i {
                    1 => Some(&row["tracker_billing"]),
                    2 => Some(&row["withdrawal_billing"]),
                    _ => None,
                };
                assert_eq!(
                    cut.billing_input_digest,
                    source.map(|s| hash(&encode(s).unwrap()))
                );
                assert_eq!(cut.document_range, i..i + 1);
                assert_eq!(checked.documents[i].body.key.slot_kind(), "close-adit");
                assert_eq!(
                    checked.approval_for_key(checked.documents[i].body.key.as_str()),
                    Some(cut)
                );
            }
        } else {
            priced(1, 130200, 42347550, shared);
            if step == "tracker.reinstated" {
                priced(2, 130200, 0, shared);
                priced(3, 130200, 42347550, shared);
            }
        }
    } else if step == "refund.export" {
        priced(2, -286440, -93164610, &["sa_A"]);
    } else if step == "plant.export" {
        assert!(fuel.iter().all(|s| *s == month::FuelState::NoTransport));
    }
    let reissue = |mut changed: BTreeMap<String, J>| {
        assert!(changed.remove("manifest_mac").is_some());
        let mut unsigned = J::Object(changed);
        let tag = month::sign_manifest(
            &encode(&unsigned).unwrap(),
            &Digest::from_bytes(key).to_hex(),
        )
        .unwrap();
        let J::Object(fields) = &mut unsigned else {
            panic!()
        };
        fields.insert("manifest_mac".into(), J::string(tag));
        let bytes = encode(&unsigned).unwrap();
        let pin = month::Expected {
            digest: hash(&bytes),
            ..expected
        };
        month::verify(&bytes, &pin, &chart, &key)
    };
    let reject = |changed| {
        assert_eq!(
            reissue(changed).err(),
            Some("inconsistent transport approval")
        );
    };
    check_transport_journal(&step, &export, &chart, &key, &reject);
    if matches!(
        step.as_str(),
        "tracker.credit" | "refund.export" | "tracker.zero.original"
    ) {
        // Double the gas and halve the price. Even before rounding the
        // product is unchanged, as are the journal and true-up reference.
        let mut candidate = export.clone();
        let Some(J::Array(prices)) = last_cut(&mut candidate).get_mut("tracker_inputs") else {
            panic!()
        };
        let [J::Object(price)] = prices.as_mut_slice() else {
            panic!()
        };
        let doc = price.get_mut("document").unwrap();
        let J::Object(fields) = doc else { panic!() };
        let rate = if step == "tracker.zero.original" {
            "1/2000000"
        } else {
            "1301/8"
        };
        let doubled = if step == "refund.export" {
            "-572880"
        } else {
            "260400"
        };
        fields.insert("cents_per_dth".into(), J::string(rate));
        let pin = hash(&encode(doc).unwrap());
        price.insert("document_digest".into(), J::string(pin.to_hex()));
        price.insert("closing_dth".into(), J::string(doubled));
        reject(candidate);
    }
    if matches!(
        step.as_str(),
        "tracker.zero.retired" | "tracker.zero.replay"
    ) {
        // Keep the tax-only journal intact. Even a correctly re-signed
        // withdrawal must consume a new, superseding cut in the same plan.
        let J::Object(priced) = &vintages[1] else {
            panic!()
        };
        for change in [
            "missing",
            "stale_pin",
            "still_priced",
            "meter_plan",
            "system",
            "share",
            "partial",
        ] {
            let mut candidate = export.clone();
            let Some(J::Array(cuts)) = candidate.get_mut("vintages") else {
                panic!()
            };
            let J::Object(retired) = &mut cuts[2] else {
                panic!()
            };
            let mut source = retired.remove("withdrawal_billing").unwrap();
            if change != "missing" {
                let Some(J::Object(pin)) = retired.get_mut("billing") else {
                    panic!()
                };
                let J::Object(fields) = &mut source else {
                    panic!()
                };
                match change {
                    "stale_pin" => {
                        pin.insert("input".into(), J::string(hash(b"unrelated input").to_hex()));
                    }
                    "still_priced" => source = priced["tracker_billing"].clone(),
                    "meter_plan" | "system" => {
                        let (name, value) = if change == "meter_plan" {
                            ("meter_plan_digest", J::string(hash(b"other plan").to_hex()))
                        } else {
                            ("system", J::string("SYS-B"))
                        };
                        fields.insert(name.into(), value.clone());
                        pin.insert(change.into(), value);
                    }
                    "share" | "partial" => {
                        let Some(J::Array(shares)) = fields.get_mut("agreements") else {
                            panic!()
                        };
                        assert_eq!(shares.len(), 2);
                        if change == "share" {
                            shares.pop().unwrap();
                        } else {
                            let J::Object(current) = &priced["tracker_billing"] else {
                                panic!()
                            };
                            let J::Array(rows) = &current["agreements"] else {
                                panic!()
                            };
                            shares[1] = rows[1].clone();
                        }
                    }
                    _ => unreachable!(),
                }
                if change != "stale_pin" {
                    pin.insert(
                        "input".into(),
                        J::string(hash(&encode(&source).unwrap()).to_hex()),
                    );
                }
                retired.insert("withdrawal_billing".into(), source);
            }
            reject(candidate);
        }
        if step == "tracker.zero.replay" {
            // Swap only the two anchor identities. The selected ledger,
            // both input digests and all tax receipts stay intact. Even
            // with a fresh signature the withdrawal now predates its price.
            let mut reversed = export.clone();
            let Some(J::Array(cuts)) = reversed.get_mut("vintages") else {
                panic!()
            };
            for (index, other) in [(1, 2), (2, 1)] {
                let anchor = &checked.approvals[other];
                let J::Object(row) = &mut cuts[index] else {
                    panic!()
                };
                row.insert("recorded".into(), J::string(&anchor.recorded));
                let Some(J::Object(billing)) = row.get_mut("billing") else {
                    panic!()
                };
                billing.insert("anchor".into(), J::string(&anchor.recorded));
                billing.insert(
                    "anchor_digest".into(),
                    J::string(anchor.anchor_digest.unwrap().to_hex()),
                );
            }
            reject(reversed);

            let mut candidate = export.clone();
            let J::Object(retired) = &vintages[2] else {
                panic!()
            };
            last_cut(&mut candidate).insert(
                "withdrawal_billing".into(),
                retired["withdrawal_billing"].clone(),
            );
            reject(candidate);
        }
    } else if step == "tracker.credit" {
        let mut missing = export.clone();
        assert!(last_cut(&mut missing).remove("tracker_billing").is_some());
        reject(missing);
        for change in [
            "stale_pin",
            "closing_dth",
            "clause",
            "tracker",
            "cas_root",
            "filed",
        ] {
            let mut candidate = export.clone();
            let cut = last_cut(&mut candidate);
            let source = cut.get_mut("tracker_billing").unwrap();
            let J::Object(fields) = source else { panic!() };
            let Some(J::Array(shares)) = fields.get_mut("agreements") else {
                panic!()
            };
            let J::Object(second) = &mut shares[1] else {
                panic!()
            };
            let Some(J::Object(event)) = second.get_mut("true_up") else {
                panic!()
            };
            if change == "stale_pin" {
                fields.insert("eligible".into(), J::Bool(true));
            } else {
                let value = match change {
                    "closing_dth" => J::string("130201"),
                    "cas_root" => J::string(hash(b"different true-up").to_hex()),
                    "filed" => J::Bool(true),
                    _ => J::string("different"),
                };
                assert!(event.insert(change.into(), value).is_some());
                // Even a new input digest must not let a dissenting share pass.
                let pin = hash(&encode(source).unwrap());
                let Some(J::Object(billing)) = cut.get_mut("billing") else {
                    panic!()
                };
                billing.insert("input".into(), J::string(pin.to_hex()));
            }
            reject(candidate);
        }
    } else if step == "tracker.reinstated" {
        let restored = reissue(withdrawal_before_reinstatement(
            export.clone(),
            &recorded,
            None,
        ))
        .unwrap();
        assert_eq!(restored.fuel_history[2], month::FuelState::Withdrawn);
        assert_eq!(restored.fuel_history[3], fuel[3]);
        assert_eq!(restored.fold.fold_digest, checked.fold.fold_digest);
        for index in 0..2 {
            reject(withdrawal_before_reinstatement(
                export.clone(),
                &recorded,
                Some(index),
            ));
        }
        // The first two prices cover both shares. Changing the assignment
        // at reinstatement does not change the boundary, price or posting.
        let mut candidate = export.clone();
        let cut = last_cut(&mut candidate);
        let source = cut.get_mut("tracker_billing").unwrap();
        let J::Object(fields) = source else { panic!() };
        let Some(J::Array(shares)) = fields.get_mut("agreements") else {
            panic!()
        };
        assert_eq!(shares.len(), 2);
        shares.pop().unwrap();
        let pin = hash(&encode(source).unwrap());
        let Some(J::Object(billing)) = cut.get_mut("billing") else {
            panic!()
        };
        billing.insert("input".into(), J::string(pin.to_hex()));
        reject(candidate);
    } else if step == "refund.export" {
        let mut duplicate = export.clone();
        let cut = last_cut(&mut duplicate);
        let J::Object(paid) = &cut["settlement_inputs"] else {
            panic!()
        };
        let source = paid["billing"].clone();
        cut.insert("tracker_billing".into(), source);
        reject(duplicate);
    } else if step.starts_with("refund.retired") {
        let mut duplicate = export.clone();
        let cut = last_cut(&mut duplicate);
        let J::Object(paid) = &cut["settlement_inputs"] else {
            panic!()
        };
        let source = paid["billing"].clone();
        assert!(cut.insert("withdrawal_billing".into(), source).is_none());
        reject(duplicate);
    }
    if step == "parties.export" || step.starts_with("refund.") {
        for change in ["missing", "party", "split", "cutoff", "extra"] {
            let mut candidate = export.clone();
            let Some(J::Array(cuts)) = candidate.get_mut("vintages") else {
                panic!()
            };
            // Select the original provision even after two later corrections.
            let J::Object(cut) = &mut cuts[if step == "parties.export" { 1 } else { 2 }] else {
                panic!()
            };
            let Some(J::Object(bills)) = cut.get_mut("refund_bills") else {
                panic!()
            };
            let Some(J::Object(bill)) = bills.get_mut("sa_A") else {
                panic!()
            };
            let Some(J::Object(amount)) = bill.get_mut("refund_provision") else {
                panic!()
            };
            match change {
                "missing" => {
                    assert!(cut.remove("refund_bills").is_some());
                }
                "party" => {
                    bill.insert("shipper".into(), J::string("ship_two"));
                }
                "split" => {
                    // All reserve postings and even the per-shipper totals still match.
                    amount.insert("principal_cents".into(), J::string("2000001"));
                    amount.insert("interest_cents".into(), J::string("657"));
                }
                "cutoff" => {
                    amount.insert("through".into(), J::string("2027-04-02"));
                }
                "extra" => {
                    bills.insert("sa_other".into(), bills["sa_A"].clone());
                }
                _ => unreachable!(),
            }
            reject(candidate);
        }
    }
    if step == "parties.export" {
        // No tracker was priced. Both shipper provisions, all bill roots,
        // and the 3,000,987-cent posting stay intact. The reserve itself
        // must reject stale measurements even with a fresh input digest.
        for (name, value) in [
            ("ordered_closes", J::Bool(false)),
            ("balanced_current_close", J::Bool(false)),
            (
                "current_tickets",
                J::string(hash(b"revised tickets").to_hex()),
            ),
            ("residual_dth", J::string("1/1000")),
        ] {
            let mut candidate = export.clone();
            let cut = last_cut(&mut candidate);
            assert!(!cut.contains_key("tracker_inputs"));
            let Some(J::Object(inputs)) = cut.get_mut("settlement_inputs") else {
                panic!()
            };
            let source = inputs.get_mut("billing").unwrap();
            let J::Object(data) = source else { panic!() };
            let Some(J::Object(boundaries)) = data.get_mut("boundaries") else {
                panic!()
            };
            let Some(J::Object(close)) = boundaries.get_mut("sys_clock") else {
                panic!()
            };
            let old = close.insert(name.into(), value.clone()).unwrap();
            assert_ne!(old, value);
            let pin = hash(&encode(source).unwrap());
            let Some(J::Object(binding)) = cut.get_mut("billing") else {
                panic!()
            };
            binding.insert("input".into(), J::string(pin.to_hex()));
            reject(candidate);
        }
        for change in [
            "offset",
            "missing",
            "duplicate",
            "wrong_bill",
            "other_tracker",
        ] {
            let mut candidate = export.clone();
            let Some(J::Array(cuts)) = candidate.get_mut("vintages") else {
                panic!()
            };
            let Some(J::Object(cut)) = cuts.last_mut() else {
                panic!()
            };
            match change {
                "offset" => {
                    // Both journal totals, both cash amounts and even each
                    // agreement's combined revenue still reconcile.
                    let Some(J::Object(summary)) = cut.get_mut("transport") else {
                        panic!()
                    };
                    for (slot, a, b) in [
                        ("rev-firm", "620000001", "619999999"),
                        ("rev-usage", "7439999", "7440001"),
                    ] {
                        let Some(J::Object(row)) = summary.get_mut(slot) else {
                            panic!()
                        };
                        let Some(J::Object(parts)) = row.get_mut("agreements") else {
                            panic!()
                        };
                        parts.insert("sa_A".into(), J::string(a));
                        parts.insert("sa_split".into(), J::string(b));
                    }
                }
                "missing" => {
                    assert!(cut.remove("settlement_inputs").is_some());
                }
                "duplicate" => {
                    let Some(J::Object(evidence)) = cut.get_mut("settlement_inputs") else {
                        panic!()
                    };
                    let Some(J::Array(cash)) = evidence.get_mut("collections") else {
                        panic!()
                    };
                    let J::Object(row) = &mut cash[1] else {
                        panic!()
                    };
                    row.insert("receipt".into(), J::string("cash_first"));
                }
                "wrong_bill" => {
                    let Some(J::Object(pin)) = cut.get_mut("billing") else {
                        panic!()
                    };
                    pin.insert("input".into(), J::string(hash(b"another bill").to_hex()));
                }
                "other_tracker" => {
                    // No price was approved here. A correctly rehashed billing
                    // cut must still agree with the original exposed bill.
                    let Some(J::Object(inputs)) = cut.get_mut("settlement_inputs") else {
                        panic!()
                    };
                    let source = inputs.get_mut("billing").unwrap();
                    let J::Object(fields) = source else { panic!() };
                    let Some(J::Array(agreements)) = fields.get_mut("agreements") else {
                        panic!()
                    };
                    let J::Object(second) = &mut agreements[1] else {
                        panic!()
                    };
                    let Some(J::Object(event)) = second.get_mut("true_up") else {
                        panic!()
                    };
                    event.insert(
                        "cas_root".into(),
                        J::string(hash(b"other tracker").to_hex()),
                    );
                    let changed = hash(&encode(source).unwrap());
                    let Some(J::Object(pin)) = cut.get_mut("billing") else {
                        panic!()
                    };
                    pin.insert("input".into(), J::string(changed.to_hex()));
                }
                _ => unreachable!(),
            }
            reject(candidate);
        }
    } else if step.starts_with("zero.current") {
        // No refund provision or fuel price can catch these. Recompute
        // the billing digest and the manifest without touching one cent,
        // any bill, collection, adoption, journal receipt or trial line.
        for (index, fault) in [
            (1, "empty"),
            (1, "unordered"),
            (2, "extra"),
            (2, "original"),
            (2, "statement"),
            (2, "vintage"),
            (2, "tickets"),
            (2, "balance"),
        ] {
            let mut candidate = export.clone();
            let Some(J::Array(cuts)) = candidate.get_mut("vintages") else {
                panic!()
            };
            let J::Object(cut) = &mut cuts[index] else {
                panic!()
            };
            let Some(J::Object(inputs)) = cut.get_mut("settlement_inputs") else {
                panic!()
            };
            let source = inputs.get_mut("billing").unwrap();
            let J::Object(data) = source else { panic!() };
            let Some(J::Object(boundaries)) = data.get_mut("boundaries") else {
                panic!()
            };
            if fault == "extra" {
                boundaries.insert("sys_other".into(), boundaries["sys_clock"].clone());
            } else {
                let Some(J::Object(close)) = boundaries.get_mut("sys_clock") else {
                    panic!()
                };
                if fault == "empty" {
                    close.clear();
                } else {
                    let other = J::string(hash(b"unrelated").to_hex());
                    let (name, value) = match fault {
                        "unordered" => ("ordered_closes", J::Bool(false)),
                        "original" => ("billing_close_root", other),
                        "statement" => ("close_root", other),
                        "vintage" => ("close_vintage", J::unsigned(99)),
                        "tickets" => ("closed_tickets", other),
                        "balance" => ("balanced_current_close", J::Bool(true)),
                        _ => unreachable!(),
                    };
                    assert_ne!(close.insert(name.into(), value.clone()).unwrap(), value);
                }
            }
            let digest = J::string(hash(&encode(source).unwrap()).to_hex());
            let Some(J::Object(binding)) = cut.get_mut("billing") else {
                panic!()
            };
            assert_ne!(
                binding.insert("input".into(), digest.clone()).unwrap(),
                digest
            );
            reject(candidate);
        }
        let mut candidate = export.clone();
        let Some(J::Array(cuts)) = candidate.get_mut("vintages") else {
            panic!()
        };
        let J::Object(old) = &mut cuts[1] else {
            panic!()
        };
        assert!(old.remove("settlement_inputs").is_some());
        reject(candidate);
    }
    let Some(J::Array(cuts)) = export.get_mut("vintages") else {
        panic!()
    };
    // Corrupt the first price even when a subsequent withdrawal and
    // reinstatement have already removed that journal key from the live set.
    let selected = if matches!(
        step.as_str(),
        "tracker.credit" | "tracker.prefix" | "tracker.reinstated"
    ) {
        cuts.get_mut(1)
    } else {
        cuts.last_mut()
    };
    let Some(J::Object(cut)) = selected else {
        panic!()
    };
    let Some(J::Object(summary)) = cut.get_mut("transport") else {
        assert_eq!(step, "plant.export");
        println!("BD142_MONTH_VERIFIED");
        return;
    };
    match step.as_str() {
        "tracker.prefix" => {
            assert!(cut.remove("tracker_inputs").is_some());
        }
        "tracker.credit" | "tracker.reinstated" => {
            let Some(J::Array(prices)) = cut.get_mut("tracker_inputs") else {
                panic!()
            };
            let [J::Object(price)] = prices.as_mut_slice() else {
                panic!()
            };
            assert_eq!(price["amount_cents"], J::string("42347550"));
            assert_eq!(price["closing_dth"], J::string("130200"));
            let doc = price.get_mut("document").unwrap();
            let J::Object(fields) = doc else { panic!() };
            if step == "tracker.credit" {
                // Keep the approved document digest but change the source.
                fields.insert("source".into(), J::string("another_index"));
            } else {
                // Price the same magnitude as an asset. Both the citations
                // and digest agree with the altered price. The signed journal
                // still posted a liability, with precisely the same cents.
                fields.insert(
                    "accounts".into(),
                    J::Array(
                        ["182.3", "854"]
                            .map(|n| J::string(format!("18 CFR Part 201 Account {n}")))
                            .into(),
                    ),
                );
                let pin = hash(&encode(doc).unwrap());
                price.insert("document_digest".into(), J::string(pin.to_hex()));
                price.insert("closing_dth".into(), J::string("-130200"));
            }
        }
        "parties.export" => {
            // Shift a cent between components without changing the total,
            // each agreement's combined amount or either split's arithmetic.
            for (slot, total, share) in [
                ("rev-firm", "1240000001", "620000001"),
                ("rev-usage", "14879999", "7439999"),
            ] {
                let Some(J::Object(row)) = summary.get_mut(slot) else {
                    panic!()
                };
                row.insert("cents".into(), J::string(total));
                let Some(J::Object(parts)) = row.get_mut("agreements") else {
                    panic!()
                };
                parts.insert("sa_A".into(), J::string(share));
            }
        }
        "refund.export" | "refund.original.restart" => {
            summary.insert("close-refund".into(), J::string("2000659"));
        }
        "refund.retired" | "refund.retired.restart" => {
            summary.insert("close-refund".into(), J::string("unapproved"));
        }
        "tracker.zero.original"
        | "tracker.zero.retired"
        | "tracker.zero.replay"
        | "tracker.zero.restart" => {
            summary.insert("close-tracker".into(), J::string("unapproved"));
        }
        _ => {
            summary.remove("rev-usage");
        }
    }
    reject(export);
    println!("BD142_MONTH_VERIFIED");
}

#[test]
fn transport_settlement_replays_the_full_compensating_chain() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate FPLINE_BIN");
    let dir = std::env::temp_dir().join(format!(
        "transport-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("transport.ndjson");
    let probe = std::env::current_exe().unwrap();
    let probe_digest = hash_binary_file(&probe).unwrap();
    let mut driver = Command::new("bash");
    driver
        .arg(root.join("tests/e2e/bd142_transport.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("BD142_MONTH_PROBE", &probe)
        .env("FPLINE_TESTLOG_OUT", &path);
    // A different reader at the same path must fail before any data is sent.
    let stale = driver
        .env(
            "BD142_MONTH_PROBE_DIGEST",
            format!("blake3:{}", hash(b"stale").to_hex()),
        )
        .output()
        .unwrap();
    let diagnostic = String::from_utf8_lossy(&stale.stderr);
    assert!(!stale.status.success() && !path.exists());
    assert!(
        diagnostic
            .trim_end()
            .ends_with("unexpected month reader digest"),
        "{diagnostic}"
    );
    let output = driver
        .env("BD142_MONTH_PROBE_DIGEST", &probe_digest)
        .output()
        .unwrap();
    let raw = fs::read(&path).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("cas")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let mut ctx = ValidationContext::default();
    ctx.expected_inputs
        .insert("month_reader".into(), probe_digest);
    for (name, file) in [("fplined", daemon), ("fpline", cli.as_path())] {
        ctx.expected_bin_digests
            .insert(name.into(), hash_binary_file(file).unwrap());
    }
    for (name, file) in [
        ("fixtures", "fixtures/tariff/fix_billing_126.json"),
        ("tax", "fixtures/fa_bridge/ka_fa_03_08.json"),
        ("flags", "registries/flags.toml"),
        ("basis_reasons", "registries/basis_reasons.toml"),
        ("windows", "fixtures/tariff/fix_core_11_12m.json"),
        ("mutation_library", "tests/e2e/bd142_transport.py"),
        ("books_checks", "tests/e2e/bd142_books.py"),
        ("station_checks", "tests/e2e/bd_1017.py"),
        (
            "station_fixture",
            "fixtures/tariff/compressor_capture_1008.json",
        ),
        ("cargo_parent", "tests/e2e/cargo_parent.py"),
        ("question_registry", "registries/questions.toml"),
    ] {
        ctx.expected_inputs
            .insert(name.into(), hash_binary_file(&root.join(file)).unwrap());
    }
    let checked = validate_log_bytes(&raw, &mut ctx);
    assert!(checked.valid, "{:?}", checked.failures);
    assert!(
        output.status.success(),
        "{path:?} {:?} {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = fpline_formats::testlog::decode(&raw).unwrap();
    let expected = [
        "run.start",
        "candidate",
        "mismatch.tracker",
        "mismatch.gap",
        "future.bill",
        "future.exposure",
        "reject.mismatch",
        "shared.tracker",
        "shared.scope",
        "shared.over",
        "shared.balance",
        "tracker.credit",
        "zero.withdraw",
        "zero.balance",
        "zero.reinstate",
        "zero.history",
        "tracker.prefix",
        "tracker.reinstated",
        "reject.index.early",
        "reject.base.policy",
        "reject.base.unpriced",
        "reject.base.orphan",
        "reject.base.unapproved",
        "reject.base.override",
        "reject.base.dropped",
        "base.over.balance",
        "base.over.explain",
        "base.over.total",
        "base.over.equity",
        "base.zero.balance",
        "base.zero.total",
        "reject.base.station.cut",
        "reject.base.station.tracker",
        "reject.base.station.boundary",
        "base.station.credit.balance",
        "base.station.credit",
        "base.station.zero.balance",
        "base.station.zero",
        "base.april.tracker",
        "base.april.preview",
        "base.april.balance",
        "base.april.total",
        "base.april.equity",
        "unpaid.withdraw",
        "unpaid.stale",
        "base.stale",
        "base.stale.close",
        "base.april.stale",
        "base.april.blocked",
        "reject.base.withdrawn",
        "unpaid.reversal",
        "unpaid.status",
        "tracker.zero.original",
        "tracker.zero.retired",
        "tracker.zero.replay",
        "reject.tracker.stale.direct",
        "reject.tracker.stale.carry",
        "reject.tracker.stale.twice",
        "tracker.zero.restart",
        "station.preview",
        "station.withdraw",
        "station.carry",
        "parties.tracker",
        "parties.first",
        "parties.second",
        "parties.preview",
        "reject.parties.cash",
        "reject.parties.swap",
        "reject.parties.split",
        "parties.export",
        "parties.balance",
        "parties.credit",
        "parties.debit",
        "parties.question",
        "parties.close",
        "parties.restart",
        "role",
        "before.close",
        "close",
        "before.tracker",
        "tracker",
        "before.bill",
        "bill",
        "fresh.close",
        "prepared",
        "refund.preview",
        "no.inferred.cash",
        "wrong.digest",
        "short.cash",
        "slots",
        "cash",
        "waiting",
        "reject.index.digest",
        "reject.index.period",
        "reject.index.clause",
        "reject.index.root",
        "reject.index.accounts",
        "reject.index.price",
        "reject.index.duplicate",
        "reject.index.missing",
        "reject.index.cut",
        "reject.refund.missing",
        "reject.refund.extra",
        "reject.refund.party",
        "reject.refund.filing",
        "reject.refund.root",
        "reject.refund.amount",
        "reject.refund.accounts",
        "fuel.close",
        "fuel.slots",
        "refund.slots",
        "refund.export",
        "refund.party",
        "reject.refund.early",
        "fuel.balance",
        "fuel.explain",
        "fuel.repriced",
        "fuel.restart",
        "base.under.close",
        "base.under.balance",
        "base.under.total",
        "base.under.equity",
        "base.station.shortfall.balance",
        "base.station.shortfall",
        "base.repriced.balance",
        "base.repriced.slots",
        "base.repriced.total",
        "base.repriced.equity",
        "base.restart",
        "costs.example",
        "costs.april",
        "reject.costs.period",
        "reject.costs.annual",
        "costs.untaxed",
        "costs.close",
        "costs.balance",
        "costs.corrected",
        "costs.slots",
        "costs.payable",
        "costs.payroll",
        "costs.levy",
        "costs.question.232",
        "costs.question.242",
        "costs.question.236",
        "costs.total",
        "costs.equity",
        "costs.ebitda",
        "costs.restart",
        "reject.costs.deadline",
        "costs.deadline",
        "reject.costs.digest",
        "reject.costs.duplicate",
        "reject.costs.evidence",
        "reject.costs.date",
        "reject.costs.due",
        "reject.costs.hours",
        "reject.costs.account",
        "reject.costs.tax",
        "reject.costs.control",
        "reject.costs.income",
        "reject.costs.basis",
        "reject.costs.missing",
        "reject.costs.dropped",
        "reject.costs.omitted",
        "reject.costs.stale",
        "reject.costs.budget",
        "plant.first",
        "plant.ebitda",
        "plant.adjusted",
        "plant.dcf",
        "plant.coverage",
        "plant.leverage",
        "plant.slots",
        "plant.export",
        "plant.status",
        "plant.slot.history",
        "plant.register",
        "plant.cash",
        "plant.depreciation",
        "plant.restart",
        "plant.repeat.status",
        "plant.replay",
        "plant.withdraw",
        "plant.withdraw.dcf",
        "plant.withdraw.balance",
        "plant.withdraw.cash",
        "plant.withdraw.status",
        "reject.plant.da",
        "reject.plant.history",
        "reject.plant.swap",
        "reject.plant.missing",
        "reject.plant.extra",
        "plant.untagged",
        "plant.untagged.ebitda",
        "plant.untagged.dcf",
        "plant.untagged.coverage",
        "plant.untagged.status",
        "plant.gap",
        "plant.gap.dcf",
        "plant.gap.coverage",
        "plant.gap.status",
        "plant.no.declaration",
        "plant.no.declaration.status",
        "plant.unchanged",
        "plant.unreported",
        "plant.duplicate",
        "plant.duplicate.coverage",
        "basis.example",
        "basis.corrected",
        "basis.before",
        "basis.close",
        "basis.balance",
        "basis.slots",
        "basis.slot.show",
        "basis.explain",
        "question.linked.account",
        "question.linked.close",
        "basis.return",
        "basis.restart",
        "reject.basis.digest",
        "reject.basis.stale",
        "reject.basis.ledger",
        "reject.basis.duplicate",
        "reject.basis.evidence",
        "basis.unreconciled",
        "question.linked.difference",
        "basis.refused",
        "basis.plug",
        "basis.omitted",
        "basis.unexplained",
        "basis.limit",
        "window.before",
        "proposal",
        "window.pending",
        "window.question",
        "stale.1",
        "question.older.1",
        "question.stale.1",
        "missing.adjustment.1",
        "adjust.1",
        "stale.2",
        "question.older.2",
        "question.stale.2",
        "missing.adjustment.2",
        "adjust.2",
        "corrected",
        "costs.stale",
        "reassigned",
        "reject.index.drop",
        "reject.index.stale",
        "reject.refund.drop",
        "reject.refund.stale",
        "net",
        "replacement",
        "adjustment.close",
        "adjustment.slots",
        "adjustment.question",
        "fuel.withdrawal",
        "refund.withdrawal",
        "refund.retired",
        "refund.withdrawn.question",
        "explain",
        "cash.revised",
        "revenue.question",
        "replay",
        "refund.original.restart",
        "refund.retired.restart",
        "adjustment.restart",
        "withdraw",
        "withdrawn.balance",
        "withdrawn.status",
        "zero.bill",
        "zero.preview",
        "zero.before",
        "zero.signed",
        "zero.change.1",
        "zero.change.2",
        "zero.stale",
        "zero.old",
        "zero.current",
        "zero.slots",
        "zero.adjustment",
        "zero.usage.balance",
        "zero.explain",
        "zero.old.restart",
        "zero.current.restart",
        "zero.restart",
        "zero.reconfirmed",
        "zero.change.3",
        "zero.return",
        "zero.restored.balance",
        "zero.restored.explain",
        "zero.restored",
        "zero.prior",
        "zero.restored.restart",
        "window.cutoff",
        "window.late",
        "window.dispute",
        "run.end",
    ];
    assert_eq!(rows.len(), expected.len());
    // A re-read must actually send the earlier pin. Equality of the two
    // exports alone would also pass if the caller forgot the selector.
    let by_step: BTreeMap<_, _> = rows
        .iter()
        .map(|row| (row.get("step").unwrap().as_str().unwrap(), row))
        .collect();
    let original = by_step["zero.signed"]
        .get("inputs")
        .unwrap()
        .get("signed_month")
        .unwrap();
    for step in [
        "zero.current",
        "zero.current.restart",
        "zero.restored",
        "zero.restored.restart",
    ] {
        assert_eq!(
            by_step[step]
                .get("inputs")
                .unwrap()
                .get("prior_signed_month"),
            Some(original)
        );
    }
    for (first, again) in [
        ("tracker.credit", "tracker.prefix"),
        ("tracker.zero.replay", "tracker.zero.restart"),
        ("refund.export", "refund.original.restart"),
        ("refund.retired", "refund.retired.restart"),
        ("zero.signed", "zero.old"),
        ("zero.signed", "zero.old.restart"),
        ("zero.current", "zero.current.restart"),
        ("zero.current", "zero.prior"),
        ("zero.restored", "zero.restored.restart"),
    ] {
        let pin = by_step[first]
            .get("inputs")
            .unwrap()
            .get("signed_month")
            .unwrap();
        let row = by_step[again];
        assert_eq!(
            row.get("inputs").unwrap().get("signed_month"),
            Some(pin),
            "{again}"
        );
        let digest = pin.as_str().unwrap().strip_prefix("blake3:").unwrap();
        let Some(fpline_formats::testlog::Value::Array(argv)) =
            row.get("exec").unwrap().get("argv")
        else {
            panic!("missing CLI arguments at {again}")
        };
        let pins: Vec<_> = argv
            .windows(2)
            .filter(|pair| pair[0].as_str() == Some("--outbox-digest"))
            .map(|pair| pair[1].as_str().unwrap())
            .collect();
        assert_eq!(pins, [digest], "{again}");
    }
    for (row, step) in rows.iter().zip(expected) {
        assert_eq!(row.get("step").and_then(|v| v.as_str()), Some(step));
        assert_eq!(
            row.get("verdict").and_then(|v| v.as_str()),
            Some("PASS"),
            "{step}"
        );
        assert_eq!(row.get("bead").and_then(|v| v.as_str()), Some("BD-142"));
        if !matches!(step, "run.start" | "run.end") {
            let gate = if step.starts_with("base.")
                || step.starts_with("reject.base.")
                || step.starts_with("plant.")
                || step.starts_with("reject.plant.")
            {
                "KA-FA-08"
            } else {
                "KA-FA-03"
            };
            assert_eq!(
                row.get("gate").and_then(|v| v.as_str()),
                Some(gate),
                "{step}"
            );
        }
    }
}
