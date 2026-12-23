//! Compare the production state against an independent replay. All quantities
//! are rational. A refusal is checked against the original bytes by the driver.
use super::{corridor::*, model::*, scenario::*};
use fpline_firm::algebra::{Origin, Q, Rights, Steps};
use fpline_time::Cycle;
use std::collections::BTreeMap;

type Check = Result<(), &'static str>;
fn require(ok: bool, guard: &'static str) -> Check { if ok { Ok(()) } else { Err(guard) } }

/// The mutation controls corrupt one *observation* of a real execution and
/// run it through the same comparators. They never alter the expected answer.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Probe {
    Clean, Elapsed, Daily, Lineage, Former,
}

fn endpoints(grid: &Grid, values: &Steps) -> Check {
    // A hidden interval, even one strictly inside one of our cells, must
    // not pass comparisons made only at the expected change points.
    require(values.pieces().iter().all(|(p,_)| {
        grid.starts.binary_search(&p.start()).is_ok() && grid.starts.binary_search(&p.end()).is_ok()
    }), "unexpected-change-point")
}

fn lineage(book: &Model, keys: &Keys, tree: &Rights, probe: Probe) -> Check {
    require(tree.iter().count() == book.rows.len() && keys.len() == book.rows.len(), "right-count")?;
    for (&slot, row) in &book.rows {
        let actual = tree.get(&keys[&slot]).map_err(|_| "missing-right")?;
        let parent = if probe == Probe::Lineage && matches!(row.origin, Origin::Rereleased) {
            None
        } else { actual.parent() };
        require(parent == row.parent.map(|p| &keys[&p]), "single-parent")?;
        require(actual.origin() == &row.origin, "creation-event")?;
        require(actual.holder() == &holder(row.holder), "current-holder")?;
        require(actual.term().over() == row.span, "term")?;
        require(actual.ended() == row.ended.then_some(row.span.end()), "expiry")?;
        require(actual.envelope() == Some(&envelope()), "envelope-citation")?;
        require(actual.path() == &row.primary.path(), "primary")?;
        require(actual.uses().len() == row.uses.len() && row.uses.iter().all(|(route, priority)|
            actual.uses().get(&route.path()) == Some(priority)), "authorized-points")?;
    }
    // Check the entire parent relation before following any production link.
    for &slot in book.rows.keys() {
        require(tree.liable(&keys[&slot]).map_err(|_| "liability")? == &keys[&book.root(slot)], "liability")?;
    }
    Ok(())
}

pub(super) fn compare(
    c: &Corridor, keys: &Keys, events: &[Action], commit: &Commit, probe: Probe,
) -> Check {
    let book = Model::rebuild(c, keys, events);
    let tree = &commit.tree;
    let grid = &book.grid;
    let last = *events.last().ok_or("missing-event")?;
    let legs = Route::Ac.path().path;
    let mut totals: BTreeMap<Slot, Rates> = BTreeMap::new();
    let mut sold = grid.zeros();
    lineage(&book, keys, tree, probe)?;

    for (&id, row) in &book.rows {
        let key = &keys[&id];
        let actual = tree.get(key).map_err(|_| "missing-right")?;
        let expected = book.available(id);
        let x = tree.exercisable(key).map_err(|_| "exercisable")?;
        require(actual.entitlement().len() == row.legs().len() && x.len() == row.legs().len(), "leg-count")?;
        let root = book.root(id);
        let sum = totals.entry(root).or_insert_with(|| grid.zeros());
        for &leg in row.legs() {
            let entitlement = actual.entitlement().get(&legs[leg]).ok_or("missing-leg")?;
            let left = x.get(&legs[leg]).ok_or("missing-exercisable")?;
            endpoints(grid, entitlement)?;
            endpoints(grid, left)?;
            for (i, &t) in grid.starts.iter().enumerate() {
                let mut e = entitlement.at(t);
                if let Action::Recall { id: recalled, amount, .. } = last
                    && probe == Probe::Elapsed && id == recalled && c.days[1].span().contains(t)
                    && t < c.cycle.flow_start() {
                    e = sub(e, q(amount));
                }
                if let Action::Permanent(child, true) = last
                    && probe == Probe::Former
                    && let Origin::Permanent { former, .. } = &book.rows[&child].origin
                    && key == former && book.rows[&child].legs().contains(&leg) {
                    e = add(e, book.rows[&child].e[i][leg]);
                }
                require(e == row.e[i][leg], match last {
                    Action::Permanent(..) => "permanent-debit",
                    Action::Recall { .. } if t < c.cycle.flow_start() => "elapsed-immutable",
                    _ => "entitlement",
                })?;
                let measured = left.at(t);
                require(measured.numerator() >= 0 && expected[i][leg].numerator() >= 0, "nonnegative")?;
                require(measured == expected[i][leg], "exercisable")?;
                sum[i][leg] = add(sum[i][leg], measured);
                if row.parent.is_none() { sold[i][leg] = add(sold[i][leg], e); }
            }
        }

        // The generator changes within a gas day only in this three-day
        // window. Elsewhere both E and X are constant between whole-day
        // endpoints, so the checked cell value is the daily integral.
        for day in &c.days {
            let reported = tree.on(key, day).map_err(|_| "daily-query")?;
            require(reported.len() == row.legs().len(), "daily-leg-count")?;
            for &leg in row.legs() {
                let mut got = reported.get(&legs[leg]).copied().flatten().ok_or("daily-missing")?;
                if let Action::Recall { id: recalled, .. } = last
                    && probe == Probe::Daily && id == recalled && day == &c.days[1] {
                    // An implementation ignoring the total uses the opening rate.
                    got = x[&legs[leg]].at(day.span().start());
                }
                let cap = grid.on(&row.e, leg, day);
                require(got == grid.on(&expected, leg, day) && got.numerator() >= 0
                        && sub(cap, got).numerator() >= 0, "daily-total")?;
            }
        }
    }
    for (root, total) in totals {
        for &leg in book.rows[&root].legs() {
            for (cell, e) in total.iter().zip(&book.rows[&root].e) {
                require(cell[leg] == e[leg], "telescoping")?;
            }
        }
    }
    for (leg, segment) in legs.iter().enumerate() {
        let actual = tree.sold(segment).map_err(|_| "screen")?;
        endpoints(grid, &actual)?;
        for (i, &t) in grid.starts.iter().enumerate() {
            let claimed = sold[i][leg];
            require(actual.at(t) == claimed && sub(q(LIMIT), claimed).numerator() >= 0, "screen")?;
        }
    }

    match last {
        Action::Flex(id, route, _) => {
            require(commit.priority.as_ref() == book.rows[&id].uses.get(&route), "flex-class")?;
        }
        Action::Recall { id, amount, total, scheduled, .. } => {
            let notice = commit.notice.as_ref().ok_or("missing-recall-notice")?;
            let day = &c.days[1];
            let elapsed = c.cycle.flow_start().unix_seconds() - day.span().start().unix_seconds();
            let fraction = q(elapsed).checked_div(q(day.duration_seconds())).unwrap();
            let returned = if total { q(amount) } else {
                q(amount).checked_mul(sub(q(1), fraction)).unwrap()
            };
            let retained = grid.on(&book.available(id), book.rows[&id].legs()[0], day);
            require(notice.right == keys[&id] && notice.holder == holder(book.rows[&id].holder)
                && notice.cycle == Cycle::Intraday1 && notice.effective == c.cycle.flow_start()
                && notice.retained == retained && notice.returned == returned && !notice.penalties
                && notice.renominate == (sub(retained, q(scheduled)).numerator() < 0), "recall-notice")?;
            let flowed = q(scheduled).checked_mul(fraction).unwrap();
            require(sub(retained, flowed).numerator() >= 0, "epsq")?;
        }
        _ => {}
    }
    Ok(())
}
