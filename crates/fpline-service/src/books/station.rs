//! BD-1017. Read only the approved CELL-MEAS prefix. The four metered
//! quantities do not depend on a rate, a cash invoice, or a fitted residual.
use super::replay::{array, cents, digest, fields, id, number, text};
use super::*;
use crate::station_capture::InventoryClose;
use fpline_books::accruals::wages;
use fpline_envelope::json;
use fpline_formats::trench_m1::MeasVintageDelta;
use fpline_ledger::ContextId;
use fpline_prover::meters::{AXES, Parity};
use fpline_time::{CivilDate, chicago::resolve_chicago_gas_day};
use fpline_units::{
    Rational as Q,
    rational::{RoundingMode, format_rational, parse_rational_str},
};
use std::{collections::BTreeSet, sync::Arc};

const METER: &str = "invalid station meter";
const SOURCE: &str = "invalid station source";
const RANGE: &str = "station arithmetic overflow";
const COVERAGE: &str = "incomplete or duplicate station interval";
const AMBIGUOUS_CARRY: &str = "ambiguous station opening inventory";
const WRONG_CARRY: &str = "station opening evidence mismatch";
const PRICE: &str = "missing or invalid station price";
const BASIS_MISMATCH: &str = "incompatible station basis or quality";
const ROUNDING: &str = "HalfEven: station/month/account cumulative, wages per time record";
type PointDay = (String, String);
type Ticket = (MeasVintageDelta, Digest);
type Routing = BTreeMap<String, (String, String, [String; 4])>;

// Either a station name or the physical inventory point can survive a
// month boundary. Resolve each pair once, before selecting ledger tickets.
// A replacement meter and a renamed station cannot both claim one close.
fn link_inventory<'a>(
    routing: &'a Routing,
    closing: &'a BTreeMap<String, (Q, String)>,
) -> Checked<BTreeMap<&'a str, &'a (Q, String)>> {
    link_by_point(routing, closing, |close| close.1.as_str())
}

fn link_by_point<'a, 'b, T>(
    routing: &'a Routing,
    closing: &'b BTreeMap<String, T>,
    point_of: impl Fn(&T) -> &str,
) -> Checked<BTreeMap<&'a str, &'b T>> {
    let mut links = BTreeMap::new();
    let mut used = BTreeSet::new();
    for (name, (_, _, [_, _, _, point])) in routing {
        for (prior, close) in closing {
            if name != prior && point.as_str() != point_of(close) {
                continue;
            }
            if !used.insert(prior) || links.insert(name.as_str(), close).is_some() {
                return Err(AMBIGUOUS_CARRY);
            }
        }
    }
    Ok(links)
}

fn opening_note(
    anchor: &str,
    anchor_digest: Digest,
    day: &str,
    point: &str,
    claim: &str,
    cas: Digest,
    closing: Q,
) -> J {
    obj([
        ("anchor", J::string(anchor)),
        ("anchor_digest", J::string(anchor_digest.to_hex())),
        ("day", J::string(day)),
        ("point", J::string(point)),
        ("claim", J::string(claim)),
        ("cas", J::string(cas.to_hex())),
        ("closing", rational(closing)),
    ])
}

// Keep the verified endpoints separate from the caller's editable summaries.
pub(crate) struct InventoryCut {
    world: WorldId,
    entity: String,
    plan: Digest,
    basis: String,
    first: CivilDate,
    last: CivilDate,
    routing: Routing,
    opening: Map,
    closing: BTreeMap<String, InventoryClose>,
}

impl InventoryCut {
    pub(crate) fn entity(&self) -> &str {
        &self.entity
    }

    pub(crate) fn opening_from<'a>(
        &self,
        prior: &'a Self,
    ) -> Checked<BTreeMap<&str, &'a InventoryClose>> {
        if self.world != prior.world
            || self.entity != prior.entity
            || self.plan != prior.plan
            || self.first.unix_days() - prior.last.unix_days() != 1
            || self.first.month() == prior.last.month()
        {
            return Err("incompatible station months");
        }
        let links = link_by_point(&self.routing, &prior.closing, |close| close.point.as_str())?;
        if !links.is_empty() && self.basis != prior.basis {
            return Err(BASIS_MISMATCH);
        }
        if self.opening.len() != links.len() {
            return Err(WRONG_CARRY);
        }
        for (&name, close) in &links {
            let note = opening_note(
                &close.recorded,
                close.anchor_digest,
                &close.day.to_string(),
                &close.point,
                &close.claim,
                close.cas,
                close.closing_dth,
            );
            if self.opening.get(name) != Some(&note) {
                return Err(WRONG_CARRY);
            }
        }
        Ok(links)
    }
}

pub(super) struct Evidence {
    pub detail: J,
    pub documents: Vec<J>,
    /// Sum of this approval's station purchase invoices after rounding.
    pub purchased_gas_cents: i128,
    pub ids: BTreeSet<fpline_claim::ScopeId>,
    pub snapshot: Arc<Snapshot>,
    opening_current: bool,
    points: BTreeMap<PointDay, u64>,
    routing: Routing,
    first: CivilDate,
}

// Keep only the admitted tickets, never a signing key or an entire ledger.
// An archive prefix can then verify its own evidence after a later correction.
pub(super) struct Snapshot {
    pub anchor: String,
    pub anchor_digest: Digest,
    pub number: u64,
    meter_plan: Option<Digest>,
    cap: u64,
    last: CivilDate,
    basis: String,
    closing: BTreeMap<String, (Q, String)>,
    readings: BTreeMap<PointDay, MeasVintageDelta>,
    carry_anchor: Option<(String, Digest)>,
}

impl Snapshot {
    pub(super) fn valid(&self, node: &ServiceNode, checked: &mut BTreeSet<Digest>) -> bool {
        let intact = |id: &str, pin| node.anchor_at(id).is_some_and(|a| a.digest() == pin);
        self.meter_plan == node.meter_plan.as_ref().map(|plan| plan.digest())
            && intact(&self.anchor, self.anchor_digest)
            && self
                .carry_anchor
                .as_ref()
                .is_none_or(|(id, pin)| intact(id, *pin))
            && self
                .readings
                .values()
                .all(|v| !checked.insert(v.source_cas_digest) || node.has_verified_meter_source(v))
    }
}

impl Evidence {
    // Ignore corrections outside the stations and gas days admitted here.
    pub(super) fn current(&self, node: &ServiceNode) -> bool {
        if !self.opening_current {
            return false;
        }
        let earliest = self
            .points
            .values()
            .copied()
            .min()
            .unwrap_or(self.snapshot.cap);
        node.ledger()
            .batches_for(ContextId::CellMeas)
            .iter()
            .rev()
            .take_while(|b| b.seq > earliest)
            .flat_map(|b| b.deltas.iter().map(move |d| (b.seq, d)))
            .filter(|(_, d)| d.kind.starts_with("meas.vintage"))
            .all(|(seq, d)| {
                MeasVintageDelta::decode_frame(&d.payload).is_ok_and(|(t, _)| {
                    self.points
                        .get(&(t.point_id, t.gas_day))
                        .is_none_or(|cap| seq <= *cap)
                })
            })
    }
}

fn tickets(
    node: &ServiceNode,
    cap: u64,
    points: &BTreeMap<PointDay, u64>,
) -> Checked<BTreeMap<PointDay, Ticket>> {
    let mut live = BTreeMap::<PointDay, Ticket>::new();
    for d in node
        .ledger()
        .batches_for(ContextId::CellMeas)
        .iter()
        .take_while(|b| b.seq <= cap)
        .flat_map(|b| &b.deltas)
        .filter(|d| d.kind.starts_with("meas.vintage"))
    {
        let (t, _) = MeasVintageDelta::decode_frame(&d.payload).map_err(|_| METER)?;
        let key = (t.point_id.clone(), t.gas_day.clone());
        if !points.contains_key(&key) {
            continue;
        }
        if t.supersedes_vintage != live.get(&key).map(|(t, _)| t.vintage)
            || d.subject != t.vintage_subject()
            || d.cas_root != Some(t.source_cas_digest)
        {
            return Err(METER);
        }
        live.insert(key, (t, hash(&d.payload)));
    }
    if live.len() != points.len() {
        return Err("missing station observation");
    }
    Ok(live)
}

fn qty(v: &J) -> Checked<Q> {
    let s = text(v)?;
    let q = parse_rational_str(s).map_err(|_| SOURCE)?;
    if q.numerator() < 0 || format_rational(q) != s {
        return Err(SOURCE);
    }
    Ok(q)
}
fn rate(v: &J) -> Checked<Q> {
    qty(v).ok().filter(|r| r.is_positive()).ok_or(PRICE)
}
fn add(x: Q, y: Q) -> Checked<Q> {
    x.checked_add(y).map_err(|_| RANGE)
}
fn sub(x: Q, y: Q) -> Checked<Q> {
    x.checked_sub(y).map_err(|_| RANGE)
}
fn mul(x: Q, y: Q) -> Checked<Q> {
    x.checked_mul(y).map_err(|_| RANGE)
}
fn round(x: Q) -> Checked<i128> {
    Ok(x.round(RoundingMode::HalfEven).map_err(|_| RANGE)?.value)
}
fn rational(x: Q) -> J {
    J::string(format_rational(x))
}
fn pin(v: &J) -> Checked<Digest> {
    Ok(hash(&json::encode(v).map_err(|_| SOURCE)?))
}

// A meter correction or repricing can cite the same station record.
// Its own dated inputs must agree even across independent approvals.
pub(crate) fn station_record(input: &J) -> Checked<(Digest, Digest)> {
    let J::Object(row) = input else {
        return Err(SOURCE);
    };
    let reference = digest(row.get("source").ok_or(SOURCE)?)?;
    let mut record = row.clone();
    record.remove("meters");
    record.remove("prices");
    Ok((reference, pin(&J::Object(record))?))
}

// Round the cumulative bill per station, month and account, carrying
// subcent fractions across days. A wage is rounded per approved time record.
fn accrue(carry: &mut Q, increment: Q) -> Checked<i128> {
    let old = round(*carry)?;
    *carry = add(*carry, increment)?;
    round(*carry)?.checked_sub(old).ok_or(RANGE)
}

// Validate each observation before subtracting known losses. Adding loss
// to deliveries first could hide a negative delivery behind a positive loss.
fn balance(observed: [Q; 4], loss: Q, sigma: [Q; 4]) -> Checked<(Q, Q)> {
    let measured = Parity::measure(observed).map_err(|_| METER)?;
    let variance = measured
        .reconcile(sigma)
        .map_err(|_| RANGE)?
        .balance_variance;
    Ok((sub(measured.residual, loss)?, variance))
}

#[derive(Clone)]
struct Boundary {
    tracker: String,
    totals: [Q; 9],
}
const COLUMNS: [&str; 9] = [
    "receipts",
    "deliveries",
    "fuel",
    "inventory_change",
    "loss",
    "unallocated",
    "retained",
    "purchased",
    "balance_variance",
];
impl Boundary {
    fn finish(self) -> Checked<J> {
        let [r, d, f, l, loss, unknown, in_kind, bought, _] = self.totals;
        if add(in_kind, bought)? != f
            || sub(
                Parity::measure([r, d, f, l]).map_err(|_| METER)?.residual,
                loss,
            )? != unknown
        {
            return Err("unbalanced station totals");
        }
        let mut result = Map::from([("tracker".into(), J::string(self.tracker))]);
        for (name, v) in COLUMNS.into_iter().zip(self.totals) {
            result.insert(name.into(), rational(v));
        }
        Ok(J::Object(result))
    }
}

fn physical_totals(
    [receipts, delivered, fuel, change]: [Q; 4],
    loss: Q,
    (unallocated, variance): (Q, Q),
    purchased: Q,
) -> Checked<[Q; 9]> {
    let retained = sub(fuel, purchased)?;
    if retained.numerator() < 0 {
        return Err("purchased fuel exceeds metered fuel");
    }
    Ok([
        receipts,
        delivered,
        fuel,
        change,
        loss,
        unallocated,
        retained,
        purchased,
        variance,
    ])
}

fn gas_day_seconds(day: CivilDate, runtime: u16, fuel: Q, kwh: Q) -> Checked<i64> {
    let (_, gas_day) = resolve_chicago_gas_day(day).map_err(|_| COVERAGE)?;
    let seconds = gas_day.duration_seconds();
    if i64::from(runtime) * 60 > seconds
        || (runtime == 0 && (fuel.is_positive() || kwh.is_positive()))
    {
        return Err("invalid gas-day runtime");
    }
    Ok(seconds)
}

struct Charges {
    due: String,
    purchased_gas_cents: i128,
    documents: Vec<J>,
    ids: BTreeSet<fpline_claim::ScopeId>,
}
impl Charges {
    fn window(
        &mut self,
        source: Digest,
        station: &str,
        date: &str,
        [gas, power, maintenance, labor]: [i128; 4],
        pay: (i128, u16),
    ) -> Checked<()> {
        self.post(source, station, date, "station_gas", "854", gas, None)?;
        self.purchased_gas_cents = self.purchased_gas_cents.checked_add(gas).ok_or(RANGE)?;
        self.post(source, station, date, "station_power", "855", power, None)?;
        self.post(
            source,
            station,
            date,
            "compressor_maintenance",
            "864",
            maintenance,
            None,
        )?;
        self.post(
            source,
            station,
            date,
            "compressor_payroll",
            "853",
            labor,
            Some(pay),
        )
    }

    fn post(
        &mut self,
        source: Digest,
        station: &str,
        date: &str,
        kind: &str,
        account: &str,
        n: i128,
        pay: Option<(i128, u16)>,
    ) -> Checked<()> {
        if n == 0 {
            return Ok(());
        }
        let item = format!("st_{station}_{date}_{account}");
        let mut doc = Map::from([
            ("id".into(), J::string(item)),
            ("date".into(), J::string(date)),
            ("due".into(), J::string(&self.due)),
            (
                "party".into(),
                J::string(format!("party_{station}_{account}")),
            ),
            ("cost_center".into(), J::string(station)),
            ("kind".into(), J::string(kind)),
            (
                "source_digest".into(),
                J::string(
                    pin(&obj([
                        ("source", J::string(source.to_hex())),
                        ("account", J::string(account)),
                        ("posted_cents", money(n)),
                    ]))?
                    .to_hex(),
                ),
            ),
        ]);
        if !self.ids.insert(id(&doc["id"])?) {
            return Err(COVERAGE);
        }
        if let Some((hourly, minutes)) = pay {
            doc.insert("hourly_cents".into(), money(hourly));
            doc.insert("minutes".into(), J::unsigned(u64::from(minutes)));
        } else {
            doc.insert("invoice_cents".into(), money(n));
        }
        let doc = J::Object(doc);
        self.documents.push(obj([
            ("digest", J::string(pin(&doc)?.to_hex())),
            ("document", doc),
        ]));
        Ok(())
    }
}

// Reconstruct the complete population, never a subset chosen by the report.
// The ledger reader has already checked the plan. Offline we can check the
// approved point roles, dated writer commitments, and pinned report, but
// cannot certify current ledger freshness or recover an omitted prior month.
pub(super) fn replay_report(
    series: &J,
    detail: &J,
    period: fpline_time::Month,
    sources: &mut accruals::Sources,
    expected: &fpline_fa_bridge::month::Expected<'_>,
) -> Checked<(Vec<J>, InventoryCut)> {
    let layout = layout(series, period)?;
    let root = layout.root;
    let mismatch = "station boundary mismatch";
    if ["basis", "quality", "composition", "service", "anchor"]
        .iter()
        .any(|k| root.get(*k) != detail.get(k))
        || detail.get("rounding").and_then(J::as_str) != Some(ROUNDING)
    {
        return Err(mismatch);
    }
    let windows = array(detail.get("windows").ok_or(COVERAGE)?)?;
    if windows.len() != layout.ordered.len() {
        return Err(COVERAGE);
    }
    let basis = text(&root["basis"])?;
    // The approved input can be permuted. The report must be in canonical
    // station/day order. Consume each of its four measurements exactly once.
    let mut tickets = windows.iter().flat_map(|w| AXES.map(|axis| (w, axis)));
    let calculated = calculate(&layout, None, sources, |point, day, axis, claim| {
        let (row, role) = tickets.next().ok_or(COVERAGE)?;
        let ticket = row.get("meters").and_then(|m| m.get(role)).ok_or(METER)?;
        let refs = fields(ticket, &["point", "claim", "vintage", "frame", "cas"])?;
        if text(row.get("day").ok_or(COVERAGE)?)? != day || text(&refs["point"])? != point {
            return Err(COVERAGE);
        }
        if role != axis || text(&refs["claim"])? != claim {
            return Err(METER);
        }
        digest(&refs["frame"])?;
        let raw = text(row.get(axis).ok_or(METER)?)?;
        let reading = parse_rational_str(raw).map_err(|_| METER)?;
        crate::station_capture::verify_reading(ticket, day, basis, reading)?;
        Ok((reading, ticket.clone()))
    })?;
    if tickets.next().is_some()
        || calculated.results != windows
        || detail.get("boundaries") != Some(&J::Object(calculated.totals))
    {
        return Err(mismatch);
    }
    let selected_digest = digest(detail.get("anchor_digest").ok_or(COVERAGE)?)?;
    let opening = if let Some(carry) = detail.get("opening_inventory") {
        let J::Object(links) = carry else {
            return Err(COVERAGE);
        };
        let yesterday = layout.first.checked_add_days(-1).map_err(|_| COVERAGE)?;
        let mut used = BTreeSet::new();
        let mut claims = BTreeSet::new();
        let mut cut = None;
        let counter = |v: &J| text(v).ok().and_then(fpline_ledger::anchor::anchor_number);
        let selected = counter(&root["anchor"]).ok_or(COVERAGE)?;
        if links.is_empty() || yesterday.month() == layout.first.month() {
            return Err(COVERAGE);
        }
        for (station, prior) in links {
            let (opening, _) = calculated.linepack.get(station).ok_or(COVERAGE)?;
            let p = fields(
                prior,
                &[
                    "closing",
                    "day",
                    "point",
                    "claim",
                    "cas",
                    "anchor",
                    "anchor_digest",
                ],
            )?;
            let anchor = (
                counter(&p["anchor"]).ok_or(COVERAGE)?,
                digest(&p["anchor_digest"])?,
            );
            digest(&p["cas"])?;
            if p["closing"] != rational(*opening)
                || p["day"] != J::string(yesterday.to_string())
                || !used.insert(id(&p["point"])?)
                || !claims.insert(id(&p["claim"])?)
                || anchor.0 > selected
                || (anchor.0 == selected) != (anchor.1 == selected_digest)
                || cut.replace(anchor).is_some_and(|other| other != anchor)
            {
                return Err("station linepack discontinuity");
            }
        }
        links.clone()
    } else {
        Map::new()
    };
    // Each closing stock comes from the approved workpaper. The final
    // day's verified ticket alone would prove only the change in stock.
    let mut closing = BTreeMap::new();
    for ((name, day), row) in layout.ordered.keys().zip(windows) {
        if *day != layout.last {
            continue;
        }
        let ticket = row
            .get("meters")
            .and_then(|m| m.get("inventory_change"))
            .ok_or(METER)?;
        closing.insert(
            name.clone(),
            InventoryClose {
                station: name.clone(),
                day: *day,
                closing_dth: calculated.linepack.get(name).ok_or(COVERAGE)?.1,
                point: text(ticket.get("point").ok_or(METER)?)?.into(),
                claim: text(ticket.get("claim").ok_or(METER)?)?.into(),
                cas: digest(ticket.get("cas").ok_or(METER)?)?,
                recorded: expected.recorded.into(),
                anchor_digest: selected_digest,
            },
        );
    }
    let inventory = InventoryCut {
        world: expected.world.clone(),
        entity: expected.entity.into(),
        plan: digest(detail.get("meter_plan_digest").ok_or(METER)?)?,
        basis: basis.into(),
        first: layout.first,
        last: layout.last,
        routing: layout.routing,
        opening,
        closing,
    };
    Ok((calculated.charges.documents, inventory))
}

// Live approvals and exported months must use exactly the same set of
// station-day inputs, irrespective of the order in the submitted paper.
struct Layout<'a> {
    root: &'a Map,
    first: CivilDate,
    last: CivilDate,
    routing: Routing,
    points: BTreeSet<PointDay>,
    ordered: BTreeMap<(String, CivilDate), &'a J>,
    boundaries: BTreeMap<String, Boundary>,
}

fn layout(value: &J, period: fpline_time::Month) -> Checked<Layout<'_>> {
    let root = fields(
        value,
        &[
            "anchor",
            "first",
            "last",
            "basis",
            "quality",
            "service",
            "composition",
            "due",
            "fleet",
            "windows",
        ],
    )?;
    id(&root["basis"])?;
    id(&root["quality"])?;
    id(&root["service"])?;
    digest(&root["composition"])?;
    let date = |x: &J| -> Checked<CivilDate> { text(x)?.parse().map_err(|_| COVERAGE) };
    let first = date(&root["first"])?;
    let last = date(&root["last"])?;
    let days = last.unix_days() - first.unix_days() + 1;
    let fleet = array(&root["fleet"])?;
    let rows = array(&root["windows"])?;
    if first.year() != period.year()
        || first.month() != period.month()
        || last > period.end_inclusive()
        || days <= 0
        || fleet.is_empty()
        || fleet.len() > 8
        || rows.len() > 128
        || rows.len() != days as usize * fleet.len()
    {
        return Err(COVERAGE);
    }
    let mut routing = Routing::new();
    let mut points = BTreeSet::new();
    let mut boundaries = BTreeMap::new();
    let mut trackers = BTreeMap::new();
    for r in fleet {
        let f = fields(r, &["station", "boundary", "tracker", "points"])?;
        let name = id(&f["station"])?.to_string();
        let boundary = id(&f["boundary"])?.to_string();
        let tracker = id(&f["tracker"])?.to_string();
        let loc = fields(&f["points"], &AXES)?;
        let mut ids = [const { String::new() }; 4];
        for (i, axis) in AXES.iter().enumerate() {
            ids[i] = id(&loc[*axis])?.to_string();
            for offset in 0..days {
                let day = first.checked_add_days(offset).map_err(|_| COVERAGE)?;
                if !points.insert((ids[i].clone(), day.to_string())) {
                    return Err(COVERAGE);
                }
            }
        }
        if routing
            .insert(name, (boundary.clone(), tracker.clone(), ids))
            .is_some()
            || trackers
                .insert(tracker.clone(), boundary.clone())
                .is_some_and(|old| old != boundary)
        {
            return Err(COVERAGE);
        }
        let b = boundaries.entry(boundary).or_insert_with(|| Boundary {
            tracker: tracker.clone(),
            totals: [Q::ZERO; 9],
        });
        if b.tracker != tracker {
            return Err(COVERAGE);
        }
    }
    let mut ordered = BTreeMap::new();
    for input in rows {
        let station = id(input.get("station").ok_or(COVERAGE)?)?.to_string();
        let day = date(input.get("day").ok_or(COVERAGE)?)?;
        if !routing.contains_key(&station)
            || day < first
            || day > last
            || ordered.insert((station, day), input).is_some()
        {
            return Err(COVERAGE);
        }
    }
    Ok(Layout {
        root,
        first,
        last,
        routing,
        points,
        ordered,
        boundaries,
    })
}

struct Calculation {
    charges: Charges,
    linepack: BTreeMap<String, (Q, Q)>,
    results: Vec<J>,
    totals: Map,
}

// Only the source of a reading differs. Live reads use the ledger at the
// pinned anchor. Offline reads check the cited writer bytes against CAS.
fn calculate(
    layout: &Layout<'_>,
    plan: Option<&crate::meters::Plan>,
    sources: &mut accruals::Sources,
    mut read: impl FnMut(&str, &str, &str, &str) -> Checked<(Q, J)>,
) -> Checked<Calculation> {
    let root = layout.root;
    let routing = &layout.routing;
    let basis = text(&root["basis"])?;
    let mut boundaries = layout.boundaries.clone();
    let mut charges = Charges {
        due: text(&root["due"])?.into(),
        purchased_gas_cents: 0,
        ids: BTreeSet::new(),
        documents: vec![],
    };
    let mut claims = BTreeSet::new();
    let mut linepack = BTreeMap::new();
    let mut carries = BTreeMap::new();
    let mut results = vec![];
    for ((name, day), &input) in &layout.ordered {
        let day = *day;
        let row = fields(
            input,
            &[
                "station",
                "day",
                "quality",
                "composition",
                "meters",
                "opening",
                "closing",
                "loss",
                "purchased_gas",
                "power_kwh",
                "runtime_minutes",
                "labor_minutes",
                "maintenance_cents",
                "prices",
                "source",
            ],
        )?;
        let stamp = day.to_string();
        let (boundary, tracker, ids) = &routing[name];
        let meter = fields(&row["meters"], &AXES)?;
        if row["quality"] != root["quality"] || row["composition"] != root["composition"] {
            return Err(BASIS_MISMATCH);
        }
        let mut observed = [Q::ZERO; 4];
        let mut sigma = [Q::ZERO; 4];
        let mut evidence = Map::new();
        for (i, (axis, point)) in AXES.iter().zip(ids).enumerate() {
            let spec = fields(&meter[*axis], &["claim", "sigma"])?;
            let claim = text(&spec["claim"])?;
            if !claims.insert(claim) {
                return Err(METER);
            }
            let (value, ticket) = read(point, &stamp, axis, claim)?;
            observed[i] = value;
            sigma[i] = rate(&spec["sigma"]).map_err(|_| METER)?;
            evidence.insert((*axis).into(), ticket);
        }
        let [_, _, fuel, change] = observed;
        let opening = qty(&row["opening"])?;
        let closing = qty(&row["closing"])?;
        let (_, previous) = linepack.entry(name.clone()).or_insert((opening, opening));
        if sub(closing, opening)? != change || *previous != opening {
            return Err("station linepack discontinuity");
        }
        *previous = closing;
        let loss = qty(&row["loss"])?;
        let measured = balance(observed, loss, sigma)?;
        if plan.is_some_and(|p| !p.covers_station(&stamp, basis, ids)) {
            return Err("station meter boundary mismatch");
        }
        let purchased = qty(&row["purchased_gas"])?;
        let totals = physical_totals(observed, loss, measured, purchased)?;
        let [.., retained, _, _] = totals;
        let b = boundaries.get_mut(boundary).ok_or(COVERAGE)?;
        for (total, x) in b.totals.iter_mut().zip(totals) {
            *total = add(*total, x)?;
        }
        let runtime = number(&row["runtime_minutes"])?;
        let kwh = qty(&row["power_kwh"])?;
        let seconds = gas_day_seconds(day, runtime, fuel, kwh)?;
        let price = fields(
            &row["prices"],
            &["day", "quote", "gas", "power", "hourly_cents"],
        )
        .map_err(|_| PRICE)?;
        if price["day"] != row["day"] {
            return Err(PRICE);
        }
        sources.bind_station(digest(&price["quote"])?, pin(&row["prices"])?)?;
        let (reference, contents) = station_record(input)?;
        sources.bind_station(reference, contents)?;
        let hourly = cents(&price["hourly_cents"])?;
        let minutes = number(&row["labor_minutes"])?;
        let labor = wages(hourly, minutes)
            .map_err(|_| "invalid station wages")?
            .minor();
        let maintenance = cents(&row["maintenance_cents"])?.minor();
        if maintenance < 0 {
            return Err(SOURCE);
        }
        let gas_rate = rate(&price["gas"])?;
        let power_rate = rate(&price["power"])?;
        let carry = carries.entry(name.clone()).or_insert([Q::ZERO; 2]);
        let gas_bill = accrue(&mut carry[0], mul(purchased, gas_rate)?)?;
        let power_bill = accrue(&mut carry[1], mul(kwh, power_rate)?)?;
        let source = pin(&obj([
            ("row", input.clone()),
            ("meters", J::Object(evidence.clone())),
            ("service", root["service"].clone()),
            ("basis", root["basis"].clone()),
            ("boundary", J::string(boundary)),
            ("tracker", J::string(tracker)),
        ]))?;
        charges.window(
            source,
            name,
            &stamp,
            [gas_bill, power_bill, maintenance, labor],
            (hourly.minor(), minutes),
        )?;
        let mut report = Map::from([
            ("station".into(), J::string(name)),
            ("day".into(), J::string(&stamp)),
            ("boundary".into(), J::string(boundary)),
            ("tracker".into(), J::string(tracker)),
            ("runtime_minutes".into(), J::unsigned(u64::from(runtime))),
            ("seconds".into(), J::unsigned(seconds as u64)),
            ("meters".into(), J::Object(evidence)),
            ("source".into(), J::string(source.to_hex())),
            ("quote".into(), price["quote"].clone()),
            ("gas_cents".into(), money(gas_bill)),
            ("power_cents".into(), money(power_bill)),
            ("maintenance_cents".into(), money(maintenance)),
            ("labor_cents".into(), money(labor)),
            (
                "retained_value_cents".into(),
                rational(mul(retained, gas_rate)?),
            ),
            (
                "gas_carry".into(),
                rational(sub(carry[0], Q::from_integer(round(carry[0])?))?),
            ),
            (
                "power_carry".into(),
                rational(sub(carry[1], Q::from_integer(round(carry[1])?))?),
            ),
        ]);
        for (key, v) in COLUMNS.into_iter().zip(totals) {
            report.insert(key.into(), rational(v));
        }
        results.push(J::Object(report));
    }
    let totals = boundaries
        .into_iter()
        .map(|(k, v)| Ok((k, v.finish()?)))
        .collect::<Checked<Map>>()?;
    Ok(Calculation {
        charges,
        linepack,
        results,
        totals,
    })
}

pub(super) fn derive(
    node: &ServiceNode,
    sources: &mut accruals::Sources,
    p: &Workpaper,
    value: &J,
    prior: Option<&Evidence>,
    previous_month: Option<&export::Archive>,
) -> Checked<Evidence> {
    let layout = layout(value, p.period)?;
    let root = layout.root;
    let first = layout.first;
    let last = layout.last;
    let routing = &layout.routing;
    let anchor = node
        .anchor_at(text(&root["anchor"])?)
        .ok_or("unknown station cut")?;
    let cap = anchor.contexts.get(&ContextId::CellMeas).ok_or(METER)?.seq;
    let anchor_number = fpline_ledger::anchor::anchor_number(&anchor.anchor_id).ok_or(METER)?;
    let plan = node.meter_plan.as_ref();
    if plan.is_none() && matches!(node.sessions().active_world(), WorldId::Sim { .. }) {
        return Err("missing station meter plan");
    }
    let meter_plan = plan.map(|p| p.digest());
    let basis = id(&root["basis"])?;
    let mut points: BTreeMap<_, _> = layout.points.iter().cloned().map(|p| (p, cap)).collect();
    if prior.is_some_and(|old| {
        old.snapshot.cap > cap
            || old.snapshot.number > anchor_number
            || &old.routing != routing
            || old.first != first
            || old.snapshot.last != last
            || ["basis", "service", "quality", "composition"]
                .iter()
                .any(|k| old.detail.get(k) != root.get(*k))
    }) {
        return Err("station correction changed scope or regressed");
    }
    // Read adjoining closing meters at this approval's ledger cut too.
    // A prior paper could already be obsolete when the new month opens.
    let previous = previous_month
        .and_then(|archive| archive.station_at(anchor_number))
        .filter(|old| first.unix_days() - old.last.unix_days() == 1);
    let openings = if let Some(old) = previous {
        let links = link_inventory(routing, &old.closing)?;
        if !links.is_empty() && (old.number > anchor_number || old.cap > cap) {
            return Err("station opening depends on future evidence");
        }
        for (_, inventory) in links.values().copied() {
            points.insert((inventory.clone(), old.last.to_string()), old.cap);
        }
        links
    } else {
        BTreeMap::new()
    };
    // The meter reports a change, not the absolute stock. A later approved
    // workpaper can move both endpoints without changing that ticket. The
    // preceding archive is complete and immutable for this replay. Compare
    // only linked balances, keeping the cut above for historical exports.
    let opening_current = if openings.is_empty() {
        true
    } else {
        let latest = previous_month
            .and_then(|archive| archive.station_at(u64::MAX))
            .ok_or(COVERAGE)?;
        latest.number <= anchor_number || link_inventory(routing, &latest.closing)? == openings
    };
    let mut live = tickets(node, cap, &points)?;
    let mut readings = BTreeMap::new();
    let Calculation {
        charges,
        linepack,
        results,
        totals,
    } = calculate(&layout, plan, sources, |point, stamp, _axis, claim| {
        let (key, (v, payload)) = live
            .remove_entry(&(point.to_owned(), stamp.to_owned()))
            .ok_or(METER)?;
        if v.quantity.basis != basis.as_str()
            || v.quantity.kind != "Dth"
            || v.quantity.currency.is_some()
        {
            return Err(BASIS_MISMATCH);
        }
        if claim != v.claim_id || !node.has_verified_meter_source(&v) {
            return Err(METER);
        }
        let value = Q::from_decimal(v.quantity.mantissa, v.quantity.scale).map_err(|_| RANGE)?;
        let evidence = obj([
            ("point", J::string(point)),
            ("claim", J::string(&v.claim_id)),
            ("vintage", J::unsigned(u64::from(v.vintage))),
            ("frame", J::string(payload.to_hex())),
            ("cas", J::string(v.source_cas_digest.to_hex())),
        ]);
        readings.insert(key, v);
        Ok((value, evidence))
    })?;
    // Link before the approval is signed. Only the previous closing
    // inventory, not unrelated receipts or later approvals, feeds this cut.
    let mut closing = BTreeMap::new();
    let mut carry = Map::new();
    for (name, (opening, end)) in linepack {
        let (_, _, [_, _, _, meter]) = routing.get(&name).ok_or(COVERAGE)?;
        closing.insert(name.clone(), (end, meter.clone()));
        let Some(old) = previous else {
            continue;
        };
        let Some((prior_end, inventory)) = openings.get(name.as_str()).copied() else {
            continue;
        };
        if *prior_end != opening {
            return Err("station linepack discontinuity");
        }
        if old.basis != basis.as_str() {
            return Err(BASIS_MISMATCH);
        }
        let key = (inventory.clone(), old.last.to_string());
        let (ticket, _) = live.remove(&key).ok_or(METER)?;
        if old.readings.get(&key) != Some(&ticket) {
            return Err("superseded station opening inventory");
        }
        carry.insert(
            name,
            opening_note(
                &old.anchor,
                old.anchor_digest,
                &ticket.gas_day,
                &ticket.point_id,
                &ticket.claim_id,
                ticket.source_cas_digest,
                *prior_end,
            ),
        );
        readings.insert(key, ticket);
    }
    if !live.is_empty() {
        return Err(COVERAGE);
    }
    let carry_anchor = previous
        .filter(|_| !carry.is_empty())
        .map(|old| (old.anchor.clone(), old.anchor_digest));
    let mut detail = obj([
        ("anchor", root["anchor"].clone()),
        ("anchor_digest", J::string(anchor.digest().to_hex())),
        (
            "meter_plan_digest",
            meter_plan.map_or(J::Null, |d| J::string(d.to_hex())),
        ),
        ("basis", root["basis"].clone()),
        ("quality", root["quality"].clone()),
        ("composition", root["composition"].clone()),
        ("service", root["service"].clone()),
        ("rounding", J::string(ROUNDING)),
        ("windows", J::Array(results)),
        ("boundaries", J::Object(totals)),
    ]);
    // Preserve the existing signed bytes for standalone station periods.
    if let J::Object(report) = &mut detail
        && !carry.is_empty()
    {
        report.insert("opening_inventory".into(), J::Object(carry));
    }
    Ok(Evidence {
        detail,
        purchased_gas_cents: charges.purchased_gas_cents,
        documents: charges.documents,
        ids: charges.ids,
        opening_current,
        points,
        routing: layout.routing,
        first,
        snapshot: Arc::new(Snapshot {
            anchor: anchor.anchor_id.clone(),
            anchor_digest: anchor.digest(),
            number: anchor_number,
            meter_plan,
            cap,
            last,
            basis: basis.to_string(),
            closing,
            readings,
            carry_anchor,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_requires_adjacent_months_in_the_same_books() {
        let cut = |stamp: &str| {
            let day: CivilDate = stamp.parse().unwrap();
            let point = "pt_syn_PT-103";
            let claim = "clm_inventory";
            let anchor = "anc_0000000000000001";
            let close = InventoryClose {
                station: "east".into(),
                day,
                closing_dth: Q::from_integer(50),
                point: point.into(),
                claim: claim.into(),
                cas: hash(claim.as_bytes()),
                recorded: anchor.into(),
                anchor_digest: hash(anchor.as_bytes()),
            };
            let mut points = [const { String::new() }; 4];
            points[3] = point.into();
            InventoryCut {
                world: WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap(),
                entity: "GasCo".into(),
                plan: hash(b"plan"),
                basis: "dry".into(),
                first: day,
                last: day,
                routing: Routing::from([(
                    "east".into(),
                    ("boundary".into(), "tracker".into(), points),
                )]),
                opening: Map::new(),
                closing: BTreeMap::from([("east".into(), close)]),
            }
        };
        for (end, start) in [("2026-12-31", "2027-01-01"), ("2028-02-29", "2028-03-01")] {
            let prior = cut(end);
            let mut next = cut(start);
            let close = &prior.closing["east"];
            assert_eq!(next.opening_from(&prior), Err(WRONG_CARRY));
            next.opening.insert(
                "east".into(),
                opening_note(
                    &close.recorded,
                    close.anchor_digest,
                    end,
                    &close.point,
                    &close.claim,
                    close.cas,
                    close.closing_dth,
                ),
            );
            assert_eq!(next.opening_from(&prior).unwrap()["east"], close);
            let incompatible = Err("incompatible station months");
            assert_eq!(next.opening_from(&next), incompatible);
            let mut other = cut(end);
            other.entity = "Other".into();
            assert_eq!(next.opening_from(&other), incompatible);
            other = cut(end);
            other.world = WorldId::parse("sim.w7kq2ma.3e81c0da").unwrap();
            assert_eq!(next.opening_from(&other), incompatible);
            other = cut(end);
            other.plan = hash(b"another plan");
            assert_eq!(next.opening_from(&other), incompatible);
            other = cut(end);
            other.basis = "wet".into();
            assert_eq!(next.opening_from(&other), Err(BASIS_MISMATCH));
            next.routing.get_mut("east").unwrap().2[3] = "new_meter".into();
            let route = next.routing.remove("east").unwrap();
            next.routing.insert("new_station".into(), route);
            assert_eq!(next.opening_from(&prior), Err(WRONG_CARRY));
            next.opening.clear();
            assert!(next.opening_from(&prior).unwrap().is_empty());
            next.first = next.first.checked_add_days(1).unwrap();
            assert_eq!(next.opening_from(&prior), incompatible);
        }
    }

    #[test]
    fn inventory_follows_a_rename_or_replacement_exactly_once() {
        let route = |name: &str, point: &str| {
            let mut points = [const { String::new() }; 4];
            points[3] = point.into();
            (
                name.to_owned(),
                (String::from("boundary"), String::from("tracker"), points),
            )
        };
        let closing = BTreeMap::from([
            ("east".to_owned(), (Q::from_integer(50), "m1".to_owned())),
            ("west".to_owned(), (Q::from_integer(70), "m2".to_owned())),
        ]);
        for renamed in ["east", "north"] {
            let routes = Routing::from([
                route(renamed, "m1"),
                route("west", "replacement"),
                route("new", "independent"),
            ]);
            let links = link_inventory(&routes, &closing).unwrap();
            assert_eq!(links.len(), 2);
            assert_eq!(links[renamed], &closing["east"]);
            assert_eq!(links["west"], &closing["west"]);
            assert!(!links.contains_key("new"));
        }
        // A single opening points to two closes, or two openings point
        // to the same close. Neither has a unique inventory assignment.
        for routes in [
            Routing::from([route("east", "m2")]),
            Routing::from([route("east", "replacement"), route("north", "m1")]),
        ] {
            assert_eq!(link_inventory(&routes, &closing), Err(AMBIGUOUS_CARRY));
        }
    }

    #[test]
    fn loss_cannot_mask_negative_meter_readings() {
        let sigma = [Q::new(1, 2).unwrap(); 4];
        for loss in 1..=32 {
            let mut observed = [98, 0, 100, -2].map(Q::from_integer);
            let loss = Q::from_integer(loss);
            observed[1] = Q::ZERO.checked_sub(loss).unwrap();
            assert_eq!(balance(observed, loss, sigma), Err(METER));
            observed[1] = Q::ZERO;
            observed[0] = observed[0].checked_add(loss).unwrap();
            assert_eq!(
                balance(observed, loss, sigma),
                Ok((Q::ZERO, Q::from_integer(1)))
            );
        }
    }

    #[test]
    fn cumulative_half_even_conserves_signed_remainders() {
        for d in 1..32 {
            let mut carry = Q::ZERO;
            let mut posted = 0;
            for n in 0..32 {
                posted += accrue(&mut carry, Q::new(n, d).unwrap()).unwrap();
                assert_eq!(posted, round(Q::new(n * (n + 1) / 2, d).unwrap()).unwrap());
            }
        }
    }
}
