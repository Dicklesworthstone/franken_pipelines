//! Brute-force reconstruction from the committed event prefix. Each directed
//! leg has its own column. The model never reads a production holding, uses a
//! Steps operation, or calls the production verifier.
use super::{corridor::*, scenario::*};
use fpline_firm::algebra::{Origin, Priority, Q};
use fpline_time::{GasDay, Instant, TimeInterval};
use std::collections::BTreeMap;

pub(super) fn add(a: Q, b: Q) -> Q { a.checked_add(b).unwrap() }
pub(super) fn sub(a: Q, b: Q) -> Q { a.checked_sub(b).unwrap() }
fn scale(value: Q, n: i64, d: i64) -> Q {
    value.checked_mul(q(n)).unwrap().checked_div(q(d)).unwrap()
}

pub(super) type Rates = Vec<[Q; 2]>;

pub(super) struct Grid {
    pub starts: Vec<Instant>,
}

impl Grid {
    /// All changes in this generator occur at a term boundary or the ID1
    /// flow instant. Always split at the gas-day boundaries for integration.
    pub(super) fn new(c: &Corridor, events: &[Action]) -> Self {
        let mut cuts = vec![c.years.start(), c.years.end()];
        for day in &c.days {
            cuts.extend([day.span().start(), day.span().end()]);
        }
        cuts.push(c.cycle.flow_start());
        for &event in events {
            let span = match event {
                Action::Issue(..) => c.contract.over(),
                Action::Rofr { .. } => c.renewal.over(),
                Action::Segment { .. } | Action::Release(..) | Action::Rerelease(..)
                    | Action::Recall { .. } => c.short.over(),
                _ => continue,
            };
            cuts.extend([span.start(), span.end()]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        Self { starts: cuts }
    }

    pub(super) fn zeros(&self) -> Rates { vec![[Q::ZERO; 2]; self.starts.len()] }

    fn flat(&self, span: TimeInterval, daily: i64) -> Rates {
        self.starts.iter().map(|&t| [if span.contains(t) { q(daily) } else { Q::ZERO }; 2]).collect()
    }

    pub(super) fn on(&self, rates: &Rates, leg: usize, day: &GasDay) -> Q {
        let mut integral = Q::ZERO;
        for (i, pair) in self.starts.windows(2).enumerate() {
            if day.span().contains(pair[0]) {
                let seconds = pair[1].unix_seconds() - pair[0].unix_seconds();
                integral = add(integral, scale(rates[i][leg], seconds, day.duration_seconds()));
            }
        }
        integral
    }
}

#[derive(Clone)]
pub(super) struct Row {
    pub parent: Option<Slot>,
    pub origin: Origin,
    pub holder: Slot,
    pub primary: Route,
    pub uses: BTreeMap<Route, Priority>,
    pub span: TimeInterval,
    pub ended: bool,
    pub e: Rates,
}

impl Row {
    pub(super) fn legs(&self) -> &'static [usize] {
        match self.primary {
            Route::Ac => &[0,1],
            Route::Ab => &[0],
            Route::Bc => &[1],
            Route::Cb | Route::Ba => unreachable!("reverse routes are secondary"),
        }
    }
}

pub(super) struct Model {
    pub rows: BTreeMap<Slot, Row>,
    pub grid: Grid,
}

impl Model {
    pub(super) fn rebuild(c: &Corridor, keys: &Keys, events: &[Action]) -> Self {
        let mut book = Self { rows: BTreeMap::new(), grid: Grid::new(c, events) };
        for &event in events {
            book.apply(c, keys, event);
        }
        book
    }

    pub(super) fn root(&self, id: Slot) -> Slot {
        let mut current = id;
        while let Some(above) = self.rows[&current].parent { current = above; }
        current
    }

    fn beneath(&self, mut id: Slot, parent: Slot) -> bool {
        loop {
            if id == parent { return true; }
            match self.rows[&id].parent {
                Some(p) => id = p,
                None => return false,
            }
        }
    }

    pub(super) fn available(&self, id: Slot) -> Rates {
        let mut rates = self.rows[&id].e.clone();
        for child in self.rows.values().filter(|r| r.parent == Some(id)) {
            for (step, e) in rates.iter_mut().zip(&child.e) {
                for &leg in child.legs() { step[leg] = sub(step[leg], e[leg]); }
            }
        }
        rates
    }

    fn insert(&mut self, id: Slot, row: Row) {
        assert!(self.rows.insert(id, row).is_none(), "duplicate logical slot {id}");
    }

    fn apply(&mut self, c: &Corridor, keys: &Keys, event: Action) {
        use Action::*;
        match event {
            Issue(id, daily, _) => self.insert(id, Row {
                parent: None, origin: Origin::Issued { agreement: fact("signed") }, holder: id,
                primary: Route::Ac, uses: [(Route::Ac, Priority::PrimaryFirm)].into(),
                span: c.contract.over(), ended: false, e: self.grid.flat(c.contract.over(), daily),
            }),
            Flex(id, route, _) => {
                let row = self.rows.get_mut(&id).unwrap();
                let priority = match (row.primary, route) {
                    (Route::Ac, Route::Ab | Route::Bc) => Priority::SecondaryInPath,
                    _ => Priority::SecondaryOutOfPath,
                };
                row.uses.entry(route).or_insert(priority);
            }
            Segment { parent, ab, bc } => {
                let left = self.available(parent);
                for (child, route, leg) in [(ab, Route::Ab, 0), (bc, Route::Bc, 1)] {
                    let mut e = self.grid.zeros();
                    for (i, &t) in self.grid.starts.iter().enumerate() {
                        if c.short.over().contains(t) { e[i][leg] = left[i][leg]; }
                    }
                    self.insert(child, Row {
                        parent: Some(parent), origin: Origin::Segmented { at: point("B") },
                        holder: self.rows[&parent].holder, primary: route,
                        uses: [(route, Priority::SecondaryInPath)].into(),
                        span: c.short.over(), ended: false, e,
                    });
                }
            }
            Release(parent, child, daily) | Rerelease(parent, child, daily) => {
                let mut row = self.rows[&parent].clone();
                row.parent = Some(parent);
                row.origin = if matches!(event, Release(..)) { Origin::Released } else { Origin::Rereleased };
                row.span = c.short.over();
                row.holder = child;
                row.e = self.grid.flat(row.span, daily);
                self.insert(child, row);
            }
            Recall { id, amount, total, .. } => {
                let row = self.rows.get_mut(&id).unwrap();
                let day = &c.days[1];
                let flow = c.cycle.flow_start();
                let left = day.span().end().unix_seconds() - flow.unix_seconds();
                for (i, &t) in self.grid.starts.iter().enumerate() {
                    if t >= flow && row.span.contains(t) {
                        let removed = if total && day.span().contains(t) {
                            scale(q(amount), day.duration_seconds(), left)
                        } else { q(amount) };
                        for &leg in row.legs() {
                            row.e[i][leg] = sub(row.e[i][leg], removed);
                        }
                    }
                }
            }
            Permanent(id, _) => {
                let moved = self.rows[&id].clone();
                let mut above = moved.parent;
                while let Some(a) = above {
                    let former = self.rows.get_mut(&a).unwrap();
                    for (out, delta) in former.e.iter_mut().zip(&moved.e) {
                        for &leg in moved.legs() { out[leg] = sub(out[leg], delta[leg]); }
                    }
                    above = former.parent;
                }
                let row = self.rows.get_mut(&id).unwrap();
                row.origin = Origin::Permanent {
                    former: keys[&moved.parent.unwrap()].clone(), consent: fact("consented"),
                };
                row.parent = None;
            }
            Expire(id, _) => {
                let retired: Vec<_> = self.rows.keys().copied().filter(|&s| self.beneath(s, id)).collect();
                for s in retired { self.rows.get_mut(&s).unwrap().ended = true; }
            }
            Rofr { id, next, .. } => {
                let mut row = self.rows[&id].clone();
                let last = self.grid.starts.iter().rposition(|&t| t < row.span.end()).unwrap();
                let amount = row.e[last];
                row.origin = Origin::Matched { former: keys[&id].clone(), agreement: fact("renewed") };
                row.span = c.renewal.over();
                row.ended = false;
                for (rates, &t) in row.e.iter_mut().zip(&self.grid.starts) {
                    *rates = if row.span.contains(t) { amount } else { [Q::ZERO; 2] };
                }
                self.insert(next, row);
            }
        }
    }
}
