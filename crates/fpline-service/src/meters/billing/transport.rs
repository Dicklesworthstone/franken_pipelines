//! Replay a complete system/month from the two retained context heads.
//! Prices, rounded lines and compensations come from the bill writer alone.
use super::*;
use crate::books::{FuelPosition, RefundQuote, TransportInputs, windows};
use fpline_books::transport::Charge;
use fpline_claim::ScopeId;
use fpline_money::UsdMoney;
use fpline_prover::meters::ZoneShare;

fn nested<'a>(m: &'a Map, key: &str) -> Result<&'a Map> {
    match m.get(key) {
        Some(J::Object(v)) => Ok(v),
        _ => Err(Refusal(542)),
    }
}

fn cents(m: &Map, k: &str) -> Result<i128> {
    let value = field(m, k)?;
    value
        .parse::<i128>()
        .ok()
        .filter(|n| n.to_string() == value)
        .ok_or(Refusal(542))
}

const COMPONENTS: [&str; 8] = [
    "reservation_cents",
    "usage_cents",
    "overrun_cents",
    "surcharge_cents",
    "cash_fuel_cents",
    "release_cents",
    "service_cents",
    "revenue_cents",
];

// Check every signed component against the retained cumulative snapshot. A
// cumulative snapshot is a witness, never an additional charge.
fn apply(total: &mut [i128; 8], bill: &Map) -> Result<i128> {
    let lines = nested(bill, "lines")?;
    let cumulative = nested(bill, "cumulative")?;
    let summary = nested(bill, "money_summary")?;
    let mut next = *total;
    for (sum, k) in next.iter_mut().zip(COMPONENTS) {
        *sum = sum.checked_add(cents(lines, k)?).ok_or(Refusal(542))?;
        if *sum != cents(cumulative, k)? {
            return Err(Refusal(542));
        }
    }
    let delta = cents(lines, "revenue_cents")?;
    if field(summary, "currency")? != "USD"
        || cents(summary, "minor")? != delta
        || next[..7]
            .iter()
            .copied()
            .try_fold(0_i128, i128::checked_add)
            != Some(next[7])
    {
        return Err(Refusal(542));
    }
    *total = next;
    Ok(delta)
}

fn check_record(m: &Map, plan: &Plan, system: &str) -> Result<()> {
    if field(m, "system")? != system
        || field(m, "world")? != plan.world.to_string()
        || field(m, "plan_digest")? != plan.digest.to_hex()
        || m.get("issued") != Some(&J::Bool(false))
        || m.get("posted") != Some(&J::Bool(false))
    {
        return Err(Refusal(542));
    }
    Ok(())
}

// A boundary's fuel observation can back exactly one tracker. Its agreements
// must allocate the entire same-side determinant, even when billing is partial.
fn fuel_positions(
    p: &Plan,
    system: &str,
    month: &str,
    physical: &BTreeMap<String, Parity>,
    receipts: &BTreeMap<&str, &Map>,
) -> std::result::Result<BTreeMap<String, FuelPosition>, &'static str> {
    let period = month.strip_prefix("PM").ok_or("invalid fuel period")?;
    let mut groups = BTreeMap::new();
    for ((agreement, pm), a) in &p.billing.agreements {
        if pm != month || !physical.contains_key(&a.boundary) {
            continue;
        }
        let (scope, share, _) = a.determinant.as_ref().ok_or("missing fuel determinant")?;
        let name = a.tracker.as_ref().ok_or("agreement has no fuel tracker")?;
        let Fuel::InKind(rate) = a.terms.fuel else {
            return Err("fuel needs in-kind retention");
        };
        if scope != &a.terms.scope
            || scope.system != system
            || !share.is_positive()
            || a.terms.lauf != Q::ZERO
        {
            return Err("fuel needs a dedicated system boundary without LAUF");
        }
        let (tracker, point, shares) = groups
            .entry(&a.boundary)
            .or_insert_with(|| (name, &scope.point, Vec::new()));
        if *tracker != name || *point != &scope.point {
            return Err("mixed fuel trackers or determinants at one boundary");
        }
        shares.push(ZoneShare {
            id: agreement.clone(),
            share: *share,
            rate,
        });
    }
    let mut positions = BTreeMap::new();
    for (boundary, (name, point, shares)) in groups {
        let b = p
            .periods
            .get(&(boundary.clone(), period.into()))
            .ok_or("unknown fuel boundary")?;
        let point = format!("pt_syn_{point}");
        if !b.points[..2].contains(&point) {
            return Err("invalid fuel point");
        }
        let track = p
            .billing
            .trackers
            .get(&(name.clone(), month.into()))
            .filter(|t| t.system == system)
            .ok_or("missing system fuel terms")?;
        let terms = &track.terms;
        let expected = terms.reconcile().map_err(|_| "invalid fuel terms")?;
        let parity = physical.get(boundary).ok_or("missing fuel measurements")?;
        let measured = parity
            .assess(b.points[0] == point, &shares, None)
            .map_err(|_| "fuel shares must cover the whole boundary")?;
        let closing = fpline_prover::Tracker {
            opening_credit: terms.opening,
            separately_settled: terms.separately_settled,
            true_up_posted: None,
        }
        .close(measured.retained, parity.actual)
        .map_err(|_| "invalid measured fuel balance")?;
        if measured.determinant != terms.actual_basis
            || parity.actual != terms.actual_cost
            || measured.retained != expected.recovery
            || closing != expected.balance
            || shares.iter().any(|s| s.rate != expected.fraction)
        {
            return Err("true-up does not reconcile to metered fuel and retention");
        }
        let t = receipts
            .get(name.as_str())
            .ok_or("missing prepared fuel true-up")?;
        let closes = nested(t, "agreement_closes").map_err(|_| "missing fuel closes")?;
        // Each agreement's original close root was checked during replay.
        if closes.len() != shares.len()
            || t.get("clause") != Some(&J::string(&track.clause))
            || t.get("actual_basis_dth") != Some(&quantity(measured.determinant))
            || t.get("recovery_dth") != Some(&quantity(measured.retained))
            || t.get("eligible_cost_dth") != Some(&quantity(parity.actual))
            || t.get("opening_dth") != Some(&quantity(terms.opening))
            || t.get("settled_dth") != Some(&quantity(terms.separately_settled))
            || t.get("filed_fraction") != Some(&quantity(expected.fraction))
            || t.get("closing_dth") != Some(&quantity(closing))
        {
            return Err("inconsistent fuel true-up evidence");
        }
        let position = FuelPosition {
            boundary: boundary.clone(),
            opening: terms.opening,
            clause: track.clause.clone(),
            root: field(t, "cas_root")
                .map_err(|_| "missing fuel evidence")?
                .into(),
            closing,
        };
        if positions.insert(name.clone(), position).is_some() {
            return Err("fuel tracker spans multiple boundaries");
        }
    }
    let expected = p
        .billing
        .trackers
        .iter()
        .filter(|((_, pm), t)| pm == month && t.system == system)
        .count();
    if positions.len() != expected || positions.is_empty() {
        return Err("fuel trackers must cover this system and period exactly");
    }
    Ok(positions)
}

impl ServiceNode {
    fn transport_boundary(
        &self,
        p: &Plan,
        a: &Agreement,
        period: &str,
        close: &Close,
        cap: u64,
    ) -> Result<(bool, J, Parity, J)> {
        let b = p
            .periods
            .get(&(a.boundary.clone(), period.into()))
            .ok_or(Refusal(542))?;
        let tickets = |cut| -> Result<(Parity, String, Map)> {
            let (parity, raw) = self.read_tickets(b, cut).map_err(|_| Refusal(542))?;
            let (data, digest) = measurement_identity(p, &a.boundary, period, &b.basis, raw)
                .map_err(|_| Refusal(542))?;
            Ok((parity, digest.to_hex(), data))
        };
        let (_, original, _) = tickets(close.cut)?;
        if original != close.tickets {
            return Err(Refusal(542));
        }
        let latest = &close.latest;
        if latest.seq != close.seq
            && tickets(latest.seq.checked_sub(1).ok_or(Refusal(542))?)?.1 != latest.tickets
        {
            return Err(Refusal(542));
        }
        let (current, digest, data) = tickets(cap)?;
        let balanced = latest.balanced
            && close.ordered
            && digest == latest.tickets
            && current.residual == Q::ZERO;
        let mut review = windows::Review::read(
            latest.windows.as_ref().ok_or(Refusal(542))?,
            data.get("tickets").ok_or(Refusal(542))?,
            &b.days,
        )
        .ok_or(Refusal(542))?;
        let month = format!("PM{period}");
        for point in &b.points {
            let id = point.strip_prefix("pt_syn_").ok_or(Refusal(542))?;
            let rule = p
                .corrections
                .get(&(id.to_owned(), month.clone()))
                .ok_or(Refusal(542))?;
            review.bind(id, &rule.window, rule.at).ok_or(Refusal(542))?;
        }
        let windows = review
            .finish(&latest.deadline, latest.vintage, latest.root, balanced)
            .ok_or(Refusal(542))?;
        Ok((
            balanced,
            J::Object(Map::from([
                ("close_seq".into(), J::unsigned(latest.seq)),
                ("close_vintage".into(), J::unsigned(latest.vintage.into())),
                ("correction_deadline".into(), J::string(&latest.deadline)),
                ("close_policy".into(), J::string(&latest.policy)),
                ("settlement_status".into(), J::string("provisional")),
                ("meter_axes".into(), names(&AXES)),
                ("assumed_sigma_dth".into(), b.sigma.map_or(J::Null, vector)),
                ("ordered_closes".into(), J::Bool(close.ordered)),
                ("billing_close_root".into(), J::string(close.root.to_hex())),
                ("close_root".into(), J::string(latest.root.to_hex())),
                ("closed_tickets".into(), J::string(&latest.tickets)),
                ("current_tickets".into(), J::string(digest)),
                ("residual_dth".into(), quantity(current.residual)),
                ("balanced_current_close".into(), J::Bool(balanced)),
            ])),
            current,
            windows,
        ))
    }

    pub(crate) fn billing_inputs(
        &self,
        system: &str,
        period: &str,
        pin: Digest,
        anchor: Option<&str>,
        principal: &str,
    ) -> Result<TransportInputs> {
        let p = self
            .meter_plan
            .as_ref()
            .filter(|p| {
                matches!(&p.world, WorldId::Sim { .. })
                    && p.digest == pin
                    && &p.world == self.sessions.active_world()
            })
            .ok_or(Refusal(201))?;
        let month = format!("PM{period}");
        let retained = anchor
            .map(|id| self.anchor_at(id).ok_or(Refusal(561)))
            .transpose()?;
        let cap = |ctx| {
            retained.map_or_else(
                || self.ledger.head(ctx).seq,
                |a| a.contexts.get(&ctx).map_or(0, |head| head.seq),
            )
        };
        let journal = self.effect_journal_at(cap(POST))?;
        journal.check_owner(system, &month, principal)?;
        let mut receipts = BTreeMap::new();
        for record in journal.pending(TRACK) {
            if field(record, "production_month")? == month && field(record, "system")? == system {
                check_record(record, p, system)?;
                if receipts.insert(field(record, "tracker")?, record).is_some() {
                    return Err(Refusal(542));
                }
            }
        }
        let mut true_ups = Map::new();
        let mut rows = Vec::new();
        let mut charges = Vec::new();
        let mut originals = Vec::new();
        let mut first_gap = None;
        let mut measured = true;
        let mut boundaries = Map::new();
        let mut correction_windows = Map::new();
        let mut admissions = Map::new();
        let mut physical = BTreeMap::new();
        let mut revised = false;
        for ((id, pm), a) in &p.billing.agreements {
            if pm != &month || a.terms.scope.system != system {
                continue;
            }
            let mut row = Map::from([
                ("agreement".into(), J::string(id)),
                ("boundary".into(), J::string(&a.boundary)),
            ]);
            let (close, changes) = match self.closed_input_at(a, &month, cap(MEAS)) {
                Ok(v) => v,
                Err(Refusal(201)) => {
                    measured = false;
                    first_gap.get_or_insert_with(|| format!("{id} needs a meter close"));
                    row.insert("state".into(), J::string("missing_close"));
                    rows.push(J::Object(row));
                    continue;
                }
                Err(e) => return Err(e),
            };
            // A different point on the same boundary can also have been
            // corrected. A fresh balance alone cannot rebase the true-up.
            revised |= !changes.is_empty() || close.tickets != close.latest.tickets;
            if !boundaries.contains_key(&a.boundary) {
                let (balanced, boundary, parity, windows) =
                    self.transport_boundary(p, a, period, &close, cap(MEAS))?;
                measured &= balanced;
                correction_windows.insert(a.boundary.clone(), windows);
                physical.insert(a.boundary.clone(), parity);
                boundaries.insert(a.boundary.clone(), boundary);
            }
            let track = a
                .tracker
                .as_deref()
                .and_then(|name| receipts.get(name).copied());
            if let Some(t) = track {
                if nested(t, "agreement_closes")?.get(id) != Some(&J::string(close.root.to_hex()))
                    || t.get("filed") != Some(&J::Bool(false))
                {
                    return Err(Refusal(542));
                }
                true_ups
                    .entry(field(t, "tracker")?.to_owned())
                    .or_insert_with(|| {
                        J::Object(
                            [
                                "cas_root",
                                "opening_dth",
                                "actual_basis_dth",
                                "filed_fraction",
                                "recovery_dth",
                                "eligible_cost_dth",
                                "settled_dth",
                                "closing_dth",
                            ]
                            .into_iter()
                            .filter_map(|k| t.get(k).map(|v| (k.to_owned(), v.clone())))
                            .collect(),
                        )
                    });
                row.insert(
                    "true_up".into(),
                    J::Object(Map::from([
                        ("reference".into(), J::string(field(t, "reference")?)),
                        ("clause".into(), J::string(field(t, "clause")?)),
                        ("tracker".into(), J::string(field(t, "tracker")?)),
                        ("basis".into(), J::string("original_close")),
                        ("cas_root".into(), J::string(field(t, "cas_root")?)),
                        (
                            "closing_dth".into(),
                            t.get("closing_dth").ok_or(Refusal(542))?.clone(),
                        ),
                        ("filed".into(), J::Bool(false)),
                    ])),
                );
            }
            let mut chain = Vec::new();
            let mut original = None;
            let mut previous = None;
            let mut total = [0_i128; 8];
            for m in journal.pending(BILL).filter(|m| {
                m.get("production_month") == Some(&J::string(pm))
                    && m.get("agreement") == Some(&J::string(id))
            }) {
                check_record(m, p, system)?;
                if field(m, "close_root")? != close.root.to_hex()
                    || integer(m, "close_seq")? != close.seq
                    || field(m, "point")? != a.terms.scope.point
                    || field(m, "shipper")? != a.terms.scope.shipper
                    || m.get("true_up_ref") != track.and_then(|t| t.get("reference"))
                    || m.get("true_up_root") != track.and_then(|t| t.get("cas_root"))
                {
                    return Err(Refusal(542));
                }
                let reference = field(m, "reference")?;
                let root = field(m, "cas_root")?;
                let mut entry = Map::from([
                    ("reference".into(), J::string(reference)),
                    ("cas_root".into(), J::string(root)),
                    (
                        "delta_cents".into(),
                        J::string(apply(&mut total, m)?.to_string()),
                    ),
                ]);
                if let Some((prior, prior_root)) = previous {
                    let step = changes.get(chain.len() - 1).ok_or(Refusal(542))?;
                    if Some(field(m, "adjustment_of")?) != original
                        || field(m, "prior_bill")? != prior
                        || field(m, "prior_root")? != prior_root
                        || integer(m, "meter_cut")? != step.seq
                        || field(m, "source_vintage")? != step.source
                        || field(m, "ppa_ref")? != step.reference
                        || field(m, "ppa_receipt")? != step.preparation.to_hex()
                        || field(m, "adoption_receipt")? != step.receipt.to_hex()
                    {
                        return Err(Refusal(542));
                    }
                    // The adopted event and its matching preparation bind the
                    // very same policy as the retained, point-specific close.
                    let point = &a.terms.scope.point;
                    let window = correction_windows
                        .get(&a.boundary)
                        .and_then(|w| w.get("points"))
                        .and_then(|points| points.get(point))
                        .ok_or(Refusal(542))?;
                    if window.get("window_pin").and_then(J::as_str)
                        != Some(step.window_pin.as_str())
                        || window.get("submission").and_then(J::as_str) != Some("open")
                    {
                        return Err(Refusal(542));
                    }
                    // Separate from the signed transport input so the original
                    // billing digest stays reproducible on retained packages.
                    let admission = J::Object(Map::from([
                        ("point".into(), J::string(point)),
                        ("gas_day".into(), J::string(step.day.to_string())),
                        ("window_pin".into(), J::string(&step.window_pin)),
                        ("source_vintage".into(), J::string(&step.source)),
                        ("receipt".into(), J::string(step.receipt.to_hex())),
                    ]));
                    if let Some(prior) = admissions.get(&step.reference) {
                        if prior != &admission {
                            return Err(Refusal(542));
                        }
                    } else {
                        admissions.insert(step.reference.clone(), admission);
                    }
                    entry.insert("ppa_ref".into(), J::string(&step.reference));
                } else {
                    if m.contains_key("adjustment_of") || integer(m, "meter_cut")? != close.cut {
                        return Err(Refusal(542));
                    }
                    original = Some(reference);
                    originals.push((m, a.terms.scope.month.end_inclusive().to_string()));
                }
                previous = Some((reference, root));
                row.insert(
                    "refund_exposures".into(),
                    m.get("refund_exposures").ok_or(Refusal(542))?.clone(),
                );
                row.insert(
                    "cumulative".into(),
                    J::Object(nested(m, "cumulative")?.clone()),
                );
                chain.push(J::Object(entry));
            }
            let state = if !close.ordered || !close.latest.balanced {
                "unqualified_close"
            } else if a.tracker.is_some() && track.is_none() {
                "missing_true_up"
            } else if chain.is_empty() {
                "missing_bill"
            } else if chain.len() != changes.len() + 1 {
                "missing_adjustment"
            } else if total[2..7].iter().any(|v| *v != 0)
                || total[0] < 0
                || total[1] < 0
                || total[7] <= 0
            {
                "unsupported_lines"
            } else {
                charges.push(Charge {
                    agreement: ScopeId::parse(id).map_err(|_| Refusal(201))?,
                    firm: UsdMoney::new(total[0]),
                    usage: UsdMoney::new(total[1]),
                    revenue: UsdMoney::new(total[7]),
                });
                "prepared"
            };
            if state != "prepared" {
                first_gap.get_or_insert_with(|| format!("{id} {}", state.replace('_', " ")));
            }
            row.insert("state".into(), J::string(state));
            row.insert("bills".into(), J::Array(chain));
            row.insert(
                "adoptions".into(),
                J::Array(
                    changes
                        .iter()
                        .map(|a| {
                            J::Object(Map::from([
                                ("ppa_ref".into(), J::string(&a.reference)),
                                ("source_vintage".into(), J::string(&a.source)),
                                ("receipt".into(), J::string(a.receipt.to_hex())),
                            ]))
                        })
                        .collect(),
                ),
            );
            rows.push(J::Object(row));
        }
        if rows.is_empty() {
            return Err(Refusal(201));
        }
        let eligible = charges.len() == rows.len();
        let refunds = if !eligible {
            Err("refund needs all prepared bills")
        } else if revised {
            Err("corrected measurements need a revised refund basis")
        } else if !measured {
            Err("refund needs a balanced current meter close")
        } else {
            RefundQuote::from_bills(&charges, &originals)
        };
        let mut progress = format!(
            "{} of {} agreements reconciled to prepared bills",
            charges.len(),
            rows.len()
        );
        if let Some(gap) = first_gap {
            progress.push_str(" · ");
            progress.push_str(&gap);
        }
        let prover = measured
            .then(|| encode(&boundaries).map(|raw| hash(&raw)))
            .transpose()?;
        // Keep the original transport digest stable. These are derived
        // witnesses from the same pinned plan, ticket cuts and true-up roots.
        let fuel = if revised {
            Err("corrected measurements need a revised fuel true-up")
        } else if !measured {
            Err("fuel needs a balanced current meter close")
        } else {
            fuel_positions(p, system, &month, &physical, &receipts)
        };
        let mut data = Map::from([
            ("world".into(), J::string(p.world.to_string())),
            ("system".into(), J::string(system)),
            ("production_month".into(), J::string(month)),
            ("meter_plan_digest".into(), J::string(pin.to_hex())),
            ("agreements".into(), J::Array(rows)),
            ("boundaries".into(), J::Object(boundaries)),
            ("eligible".into(), J::Bool(eligible)),
        ]);
        let digest = hash(&encode(&data)?);
        // Exposure survives a missing quote, a PPA and a reserve withdrawal.
        // Derive it separately from the immutable approval digest.
        let refund_exposure =
            crate::books::refund::open_exposures(&p.world, system, period, digest, &originals)
                .map_err(|_| Refusal(542))?;
        // Explain discrepancies without changing the digest older approvals
        // signed over the ticket and true-up roots. Never add residual to fuel.
        data.insert(
            "metered_fuel_dth".into(),
            J::Object(
                physical
                    .into_iter()
                    .map(|(id, parity)| (id, quantity(parity.observed()[2])))
                    .collect(),
            ),
        );
        data.insert("fuel_true_ups".into(), J::Object(true_ups));
        Ok(TransportInputs {
            admissions,
            progress,
            correction_windows,
            digest,
            data,
            prover,
            fuel,
            refunds,
            refund_exposure,
            charges: eligible.then_some(charges),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(firm: i128, usage: i128) -> Lines {
        let usd = |n| UsdMoney::new(n).as_money();
        Lines {
            reservation: usd(firm),
            usage: usd(usage),
            overrun: usd(0),
            surcharge: usd(0),
            fuel_cash: usd(0),
            release: usd(0),
            service: usd(0),
            measured: Q::ZERO,
            fuel_dth: 0,
            lauf_dth: 0,
        }
    }

    fn receipt(change: Lines, current: Lines) -> Map {
        Map::from([
            ("lines".into(), summary(change).unwrap()),
            ("cumulative".into(), summary(current).unwrap()),
            (
                "money_summary".into(),
                J::Object(Map::from([
                    ("currency".into(), J::string("USD")),
                    ("minor".into(), money(change.revenue().unwrap())),
                ])),
            ),
        ])
    }

    #[test]
    fn adjustments_must_reconcile_each_slot_and_the_signed_usd_summary() {
        let base = lines(620000000, 14880000);
        let next = lines(620000000, 14828102);
        let delta = next.difference(base).unwrap();
        let mut totals = [0; 8];
        assert_eq!(apply(&mut totals, &receipt(base, base)).unwrap(), 634880000);
        let saved = totals;
        // Equal net revenue with one cent moved across slots is still wrong.
        let swapped = lines(619999999, 14828103);
        assert!(apply(&mut totals, &receipt(delta, swapped)).is_err());
        let mut reversed = receipt(delta, next);
        reversed.insert(
            "money_summary".into(),
            J::Object(Map::from([
                ("currency".into(), J::string("USD")),
                ("minor".into(), J::string("51898")),
            ])),
        );
        assert!(apply(&mut totals, &reversed).is_err());
        assert_eq!(totals, saved);
        assert_eq!(apply(&mut totals, &receipt(delta, next)).unwrap(), -51898);
        assert_eq!(totals, [620000000, 14828102, 0, 0, 0, 0, 0, 634828102]);
        assert!(apply(&mut totals, &receipt(delta, next)).is_err());
        let last = lines(620000000, 14830000);
        assert_eq!(
            apply(&mut totals, &receipt(last.difference(next).unwrap(), last)).unwrap(),
            1898
        );
        assert_eq!(totals[7], 634830000);
    }
}
