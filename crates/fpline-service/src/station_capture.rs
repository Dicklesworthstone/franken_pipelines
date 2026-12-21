//! Compare independently approved, synthetic compressor gas days. The reader
//! consumes existing operator-only Books outputs and never posts a transfer.
//! See the metered compressor example in fpline-books/CONTRACT.md.
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::json::{Value as J, encode};
use fpline_fa_bridge::{ChartOfAccounts, month};
use fpline_formats::{QtyParts, qty, trench_m1::MAX_ID_LEN};
use fpline_object::merkle::build_merkle_layout;
use fpline_tariff::capture::compressor::{Clause, Effects, GasDay, Terms, compare};
use fpline_time::CivilDate;
use fpline_units::{
    Rational as Q, RoundingMode,
    rational::{format_rational, parse_rational_str},
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

type Checked<T> = Result<T, &'static str>;
const INPUT: &str = "invalid station comparison input";
const SCOPE: &str = "unmatched station comparison";
const MONEY: &str = "station invoices do not match signed postings";
const RANGE: &str = "station comparison overflow";
const METER: &str = "station measurement mismatch";
const TRANSPORT: &str = "station and transport evidence differ";

/// Contract alternatives supplied by the authorized caller. The approved
/// price must match both dated station quotes. Cost comes from the register.
#[derive(Clone, Copy, Debug)]
pub struct Alternatives {
    pub effective: CivilDate,
    pub end_exclusive: CivilDate,
    pub cents_per_dth: Q,
    pub fixed_owner_share: Q,
    pub provisional_dth: Q,
}

/// Alternative distributions of one saving. Do not add the two outcomes.
#[derive(Debug, Eq, PartialEq)]
pub struct Comparison {
    pub baseline_digest: Digest,
    pub action_digest: Digest,
    /// Change in posted operating costs other than gas, action less baseline.
    pub incremental_cost_cents: i128,
    /// Net reduction in posted costs across all four accounts.
    pub booked_saving_cents: i128,
    /// Add to booked savings to restore both energy invoice remainders.
    pub carry_delta_cents: Q,
    pub fixed: Effects,
    pub tracker: Effects,
}

/// Posted non-gas accounts and the change in the remainder of account 855
/// over the selected day or series.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OperatingCosts {
    pub labor_cents: i128,
    pub power_cents: i128,
    pub maintenance_cents: i128,
    pub power_carry_cents: Q,
}

impl OperatingCosts {
    fn change_from(self, base: Self) -> Checked<Self> {
        let delta = |after: i128, before| after.checked_sub(before).ok_or(RANGE);
        Ok(Self {
            labor_cents: delta(self.labor_cents, base.labor_cents)?,
            power_cents: delta(self.power_cents, base.power_cents)?,
            maintenance_cents: delta(self.maintenance_cents, base.maintenance_cents)?,
            power_carry_cents: self
                .power_carry_cents
                .checked_sub(base.power_carry_cents)
                .map_err(|_| RANGE)?,
        })
    }

    fn totals(self) -> Checked<(i128, Q)> {
        let posted = self
            .maintenance_cents
            .checked_add(self.labor_cents)
            .and_then(|n| n.checked_add(self.power_cents))
            .ok_or(RANGE)?;
        let exact = Q::from_integer(posted)
            .checked_add(self.power_carry_cents)
            .map_err(|_| RANGE)?;
        Ok((posted, exact))
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct OperatingComparison {
    pub outcome: Comparison,
    /// Action less baseline, including offsetting changes in different accounts.
    pub change: OperatingCosts,
    /// Posted incremental cost plus the change in power carry. Payroll
    /// is final at the approved time-record rounding boundary.
    pub exact_cost_cents: Q,
}

/// A single contract applied to two independently approved station days.
/// The book saving covers both principals, before the clause splits it.
#[derive(Debug, Eq, PartialEq)]
pub struct ClauseComparison {
    pub baseline_digest: Digest,
    pub action_digest: Digest,
    pub change: OperatingCosts,
    pub incremental_cost_cents: i128,
    pub booked_saving_cents: i128,
    pub carry_delta_cents: Q,
    pub effects: Effects,
}

/// A matched pair from signed closes, before applying any recovery rule.
pub(crate) struct CloseChange<'a> {
    pub before: GasDay<'a>,
    pub after: GasDay<'a>,
    pub months: [Digest; 2],
    pub change: OperatingCosts,
    pub cost: i128,
    pub exact_cost_cents: Q,
    pub booked: i128,
    pub carry: Q,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Scope {
    world: WorldId,
    entity: String,
    plan: Digest,
    station: String,
    boundary: String,
    tracker: String,
    points: Digest,
    basis: String,
    composition: Digest,
    rates: Digest,
    price: Q,
}

/// One selected approval. Construction checks the signed month and both
/// separately retained inputs before making the arm available for comparison.
#[derive(Clone, Debug)]
pub struct StationDay {
    digest: Digest,
    window_digest: Digest,
    // Receipt, delivery, fuel and inventory-change frames, in that order.
    meter_frames: [Digest; 4],
    fuel_cas: Digest,
    quote: Digest,
    scope: Scope,
    day: CivilDate,
    service: String,
    quality: String,
    receipts: Q,
    delivered: Q,
    fuel: Q,
    loss: Q,
    opening: Q,
    closing: Q,
    gas: i128,
    carry: Q,
    source: Digest,
    record: Digest,
    power_kwh: Q,
    labor_minutes: u16,
    costs: OperatingCosts,
}

fn get<'a>(row: &'a J, name: &str) -> Checked<&'a J> {
    row.get(name).ok_or(INPUT)
}
fn text<'a>(row: &'a J, name: &str) -> Checked<&'a str> {
    get(row, name)?
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(INPUT)
}
fn rows<'a>(row: &'a J, name: &str) -> Checked<&'a [J]> {
    let J::Array(values) = get(row, name)? else {
        return Err(INPUT);
    };
    Ok(values)
}
fn pin(row: &J, name: &str) -> Checked<Digest> {
    Digest::parse_hex(text(row, name)?).map_err(|_| INPUT)
}
fn fingerprint(value: &J) -> Checked<Digest> {
    Ok(hash(&encode(value).map_err(|_| INPUT)?))
}
fn quantity(row: &J, name: &str) -> Checked<Q> {
    let raw = text(row, name)?;
    parse_rational_str(raw)
        .ok()
        .filter(|q| format_rational(*q) == raw)
        .ok_or(INPUT)
}
fn cents(row: &J, name: &str) -> Checked<i128> {
    let raw = text(row, name)?;
    raw.parse::<i128>()
        .ok()
        .filter(|n| *n >= 0 && n.to_string() == raw)
        .ok_or(MONEY)
}

// Round at the station's cumulative invoice boundary. At a half-cent the
// parity of earlier posted cents matters even with no opening remainder.
#[derive(Clone, Copy)]
struct Invoice {
    exact: Q,
    posted: i128,
    remainder: Q,
}

impl Invoice {
    const EMPTY: Self = Self {
        exact: Q::ZERO,
        posted: 0,
        remainder: Q::ZERO,
    };

    // Return only today's movement in the outstanding remainder.
    fn charge(&mut self, quantity: Q, rate: Q, booked: i128, carry: Q) -> Checked<Q> {
        if !rate.is_positive() || quantity.numerator() < 0 {
            return Err(MONEY);
        }
        let exact = quantity
            .checked_mul(rate)
            .and_then(|q| self.exact.checked_add(q))
            .map_err(|_| RANGE)?;
        let posted = self.posted.checked_add(booked).ok_or(RANGE)?;
        if exact
            .round(RoundingMode::HalfEven)
            .map_err(|_| RANGE)?
            .value
            != posted
            || Q::from_integer(posted)
                .checked_add(carry)
                .map_err(|_| RANGE)?
                != exact
        {
            return Err(MONEY);
        }
        let movement = carry.checked_sub(self.remainder).map_err(|_| RANGE)?;
        *self = Self {
            exact,
            posted,
            remainder: carry,
        };
        Ok(movement)
    }
}

// The supplier saving less the action cost must agree independently with
// the books and the two principals. Rounding either side can hide a gap.
pub(crate) fn check_split(net: Q, booked: i128, carry: Q, owner: Q, shipper: Q) -> Checked<()> {
    if Q::from_integer(booked)
        .checked_add(carry)
        .map_err(|_| RANGE)?
        != net
        || owner.checked_add(shipper).map_err(|_| RANGE)? != net
    {
        return Err(MONEY);
    }
    Ok(())
}

// Reports preserve the rational reading, while the CELL-MEAS evidence
// includes the original decimal precision. Try only exact representations
// allowed by FMT-QTY-1. Even zero may have significant trailing zeroes.
pub(crate) fn verify_reading(meter: &J, day: &str, basis: &str, reading: Q) -> Checked<()> {
    let claim = text(meter, "claim")?;
    let point = text(meter, "point")?;
    let J::Number(raw) = get(meter, "vintage")? else {
        return Err(INPUT);
    };
    let vintage = raw.parse::<u32>().map_err(|_| INPUT)?;
    if vintage.to_string() != *raw
        || claim.len() > MAX_ID_LEN
        || point.len() > MAX_ID_LEN
        || basis.len() > qty::MAX_BASIS_LEN
    {
        return Err(INPUT);
    }
    let cas = pin(meter, "cas")?;
    for scale in 0..=qty::MAX_SCALE {
        let Ok(scaled) = reading.round_scaled(scale, RoundingMode::Exact) else {
            continue;
        };
        let value = QtyParts {
            mantissa: scaled.value,
            scale,
            kind: "Dth".into(),
            basis: basis.into(),
            source_scale: scale,
            reporting_scale: scale,
            currency: None,
        };
        value.validate().map_err(|_| INPUT)?;
        let evidence = crate::meas_ep::meter_evidence(claim, point, day, vintage, &value);
        if build_merkle_layout(&evidence).root == cas {
            return Ok(());
        }
    }
    Err(METER)
}

/// One approved station series, including retained gas and unresolved
/// balances. A fleet balance is not a tariff comparison or a cash saving.
pub struct StationSeries {
    pub digest: Digest,
    pub meter_plan_digest: Digest,
    pub month: month::Verified,
    pub boundaries: BTreeMap<String, BoundaryBalance>,
    inventory: crate::books::InventoryCut,
    // Preserve in-kind days in coverage without treating them as purchases.
    days: BTreeMap<(String, CivilDate), Option<StationDay>>,
}

/// The closing stock is an absolute quantity in the approved workpaper.
/// The cited meter measures the change during that day, not the stock.
#[derive(Debug, Eq, PartialEq)]
pub struct InventoryClose {
    pub station: String,
    pub day: CivilDate,
    pub closing_dth: Q,
    pub point: String,
    pub claim: String,
    pub cas: Digest,
    pub recorded: String,
    pub anchor_digest: Digest,
}

/// One station-day imbalance after accounting for measured inventory change
/// and declared loss. A positive amount means receipts exceed known uses.
#[derive(Debug, Eq, PartialEq)]
pub struct StationResidual {
    pub station: String,
    pub day: CivilDate,
    pub unallocated_dth: Q,
    pub variance_dth_squared: Q,
    /// The verified window's source, binding its workpaper and meter tickets.
    pub source_digest: Digest,
}

/// Nonnegative quantities on each side of the balance. Neither is revenue,
/// fuel available for allocation or a cash charge.
#[derive(Debug, Eq, PartialEq)]
pub struct ResidualTotals {
    pub excess_dth: Q,
    pub shortfall_dth: Q,
}

/// Quantities and charges across all stations on one tracker. Carry values
/// sum the final outstanding remainder of each station, never daily balances.
#[derive(Debug, Eq, PartialEq)]
pub struct BoundaryBalance {
    pub tracker: String,
    pub receipts_dth: Q,
    pub deliveries_dth: Q,
    pub fuel_dth: Q,
    pub inventory_change_dth: Q,
    pub loss_dth: Q,
    /// Signed net. Check `residuals.is_empty()` for window-by-window balance.
    pub unallocated_dth: Q,
    /// Nonzero differences in the verified report's station and day order.
    pub residuals: Vec<StationResidual>,
    pub variance_dth_squared: Q,
    pub purchased_dth: Q,
    pub retained_dth: Q,
    pub retained_value_cents: Q,
    pub gas_cents: i128,
    pub gas_carry_cents: Q,
    pub costs: OperatingCosts,
}

/// Operator expenses for a boundary or a complete station series. The
/// value of shipper gas is shown separately and excluded from both totals.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StationExpenses {
    /// Purchased fuel posted to 854 before any tracker adjustment.
    pub gas_cents: i128,
    pub gas_carry_cents: Q,
    pub operating: OperatingCosts,
    pub retained_value_cents: Q,
}

impl StationExpenses {
    /// Sum the posted amounts without rounding the combined invoice again.
    pub fn posted_cents(&self) -> Checked<i128> {
        self.gas_cents
            .checked_add(self.operating.power_cents)
            .and_then(|v| v.checked_add(self.operating.labor_cents))
            .and_then(|v| v.checked_add(self.operating.maintenance_cents))
            .ok_or(RANGE)
    }

    /// Restore only the final gas and power remainders. Payroll is final
    /// at the approved time-record boundary.
    pub fn exact_cents(&self) -> Checked<Q> {
        let carry = self
            .gas_carry_cents
            .checked_add(self.operating.power_carry_cents)
            .map_err(|_| RANGE)?;
        Q::from_integer(self.posted_cents()?)
            .checked_add(carry)
            .map_err(|_| RANGE)
    }

    fn combine(self, other: Self) -> Checked<Self> {
        let add = |a: i128, b| a.checked_add(b).ok_or(RANGE);
        let exact = |a: Q, b| a.checked_add(b).map_err(|_| RANGE);
        let (a, b) = (self.operating, other.operating);
        Ok(Self {
            gas_cents: add(self.gas_cents, other.gas_cents)?,
            gas_carry_cents: exact(self.gas_carry_cents, other.gas_carry_cents)?,
            operating: OperatingCosts {
                power_cents: add(a.power_cents, b.power_cents)?,
                power_carry_cents: exact(a.power_carry_cents, b.power_carry_cents)?,
                labor_cents: add(a.labor_cents, b.labor_cents)?,
                maintenance_cents: add(a.maintenance_cents, b.maintenance_cents)?,
            },
            retained_value_cents: exact(self.retained_value_cents, other.retained_value_cents)?,
        })
    }

    fn reconcile(&self, [gas, power, labor, maintenance]: [i128; 4], tracker: i128) -> Checked<()> {
        if self.gas_cents.checked_add(tracker).ok_or(RANGE)? != gas
            || self.operating.power_cents != power
            || self.operating.labor_cents != labor
            || self.operating.maintenance_cents != maintenance
        {
            return Err(MONEY);
        }
        Ok(())
    }
}

impl BoundaryBalance {
    pub fn expenses(&self) -> StationExpenses {
        StationExpenses {
            gas_cents: self.gas_cents,
            gas_carry_cents: self.gas_carry_cents,
            operating: self.costs,
            retained_value_cents: self.retained_value_cents,
        }
    }

    /// Keep offsetting differences visible. Compute on demand so an overflow
    /// in a gross total cannot hide otherwise readable individual windows.
    pub fn residual_totals(&self) -> Checked<ResidualTotals> {
        let mut totals = ResidualTotals {
            excess_dth: Q::ZERO,
            shortfall_dth: Q::ZERO,
        };
        for residual in &self.residuals {
            let q = residual.unallocated_dth;
            if q.is_positive() {
                totals.excess_dth = totals.excess_dth.checked_add(q).map_err(|_| RANGE)?;
            } else {
                totals.shortfall_dth = totals.shortfall_dth.checked_sub(q).map_err(|_| RANGE)?;
            }
        }
        Ok(totals)
    }
}

fn boundary_balances(detail: &J, last: &str) -> Checked<BTreeMap<String, BoundaryBalance>> {
    let J::Object(totals) = get(detail, "boundaries")? else {
        return Err(INPUT);
    };
    let mut out = BTreeMap::new();
    for (name, row) in totals {
        out.insert(
            name.clone(),
            BoundaryBalance {
                tracker: text(row, "tracker")?.into(),
                receipts_dth: quantity(row, "receipts")?,
                deliveries_dth: quantity(row, "deliveries")?,
                fuel_dth: quantity(row, "fuel")?,
                inventory_change_dth: quantity(row, "inventory_change")?,
                loss_dth: quantity(row, "loss")?,
                unallocated_dth: quantity(row, "unallocated")?,
                residuals: Vec::new(),
                variance_dth_squared: quantity(row, "balance_variance")?,
                purchased_dth: quantity(row, "purchased")?,
                retained_dth: quantity(row, "retained")?,
                retained_value_cents: Q::ZERO,
                gas_cents: 0,
                gas_carry_cents: Q::ZERO,
                costs: OperatingCosts {
                    labor_cents: 0,
                    power_cents: 0,
                    maintenance_cents: 0,
                    power_carry_cents: Q::ZERO,
                },
            },
        );
    }
    let J::Array(windows) = get(detail, "windows")? else {
        return Err(INPUT);
    };
    for row in windows {
        let b = out.get_mut(text(row, "boundary")?).ok_or(INPUT)?;
        let unallocated_dth = quantity(row, "unallocated")?;
        if unallocated_dth != Q::ZERO {
            b.residuals.push(StationResidual {
                station: text(row, "station")?.into(),
                day: text(row, "day")?.parse().map_err(|_| INPUT)?,
                unallocated_dth,
                variance_dth_squared: quantity(row, "balance_variance")?,
                source_digest: pin(row, "source")?,
            });
        }
        let post = |old: i128, key| old.checked_add(cents(row, key)?).ok_or(RANGE);
        let add = |old: Q, key| old.checked_add(quantity(row, key)?).map_err(|_| RANGE);
        b.gas_cents = post(b.gas_cents, "gas_cents")?;
        b.costs.power_cents = post(b.costs.power_cents, "power_cents")?;
        b.costs.labor_cents = post(b.costs.labor_cents, "labor_cents")?;
        b.costs.maintenance_cents = post(b.costs.maintenance_cents, "maintenance_cents")?;
        b.retained_value_cents = add(b.retained_value_cents, "retained_value_cents")?;
        if text(row, "day")? == last {
            b.gas_carry_cents = add(b.gas_carry_cents, "gas_carry")?;
            b.costs.power_carry_cents = add(b.costs.power_carry_cents, "power_carry")?;
        }
    }
    Ok(out)
}

fn export(line: &[u8], expected: &month::Expected<'_>) -> Checked<(Vec<u8>, J)> {
    let reply = fpline_envelope::Envelope::decode_line(line).map_err(|_| INPUT)?;
    let (signed, detail) = crate::books_export::unpack(reply, expected)?;
    Ok((signed, detail.ok_or(INPUT)?))
}

// The signed month checks the price arithmetic and each journal leg.
// Only the separately retained workpaper tells us which index documents
// were approved. Compare the full set, including prices rounded to zero.
fn check_prices(valuation: &J, mut expected: BTreeSet<Digest>) -> Checked<()> {
    let J::Array(prices) = get(valuation, "prices")? else {
        return Err(TRANSPORT);
    };
    for row in prices {
        let digest = pin(row, "digest")?;
        if !expected.remove(&digest) || fingerprint(get(row, "document")?)? != digest {
            return Err(TRANSPORT);
        }
    }
    if !expected.is_empty() {
        return Err(TRANSPORT);
    }
    Ok(())
}

// Station windows can cover a subset of the month and independent
// boundaries. Where either identifier is shared, both must agree.
pub(crate) fn check_tracker_route(detail: &J, boundary: &str, tracker: &str) -> Checked<()> {
    let J::Object(routes) = get(detail, "boundaries")? else {
        return Err(TRANSPORT);
    };
    for (name, route) in routes {
        if (name == boundary) != (text(route, "tracker")? == tracker) {
            return Err("conflicting station and transport tracker assignment");
        }
    }
    Ok(())
}

fn check_transport(paper: &J, verified: &month::Verified, detail: &J, plan: Digest) -> Checked<()> {
    use month::FuelState::{NoTransport, Priced, Unapproved, Withdrawn};

    let mut history = verified.fuel_history.iter().rev();
    let state = history.next().ok_or(INPUT)?;
    let Some(link) = paper.get("transport") else {
        return if *state == NoTransport {
            Ok(())
        } else {
            Err(TRANSPORT)
        };
    };
    let system = text(link, "system")?;
    if pin(link, "meter_plan_digest")? != plan
        || verified
            .billing_scope
            .as_ref()
            .is_some_and(|scope| scope.system != system || scope.meter_plan != plan)
    {
        return Err(TRANSPORT);
    }
    let cut = verified.approvals.last().ok_or(INPUT)?;
    let payment = match get(link, "settlement")? {
        J::Null => None,
        value => Some(value),
    };
    let valuation = link.get("tracker_valuation");
    let paid = verified
        .settlements
        .last()
        .is_some_and(|s| s.workpaper_digest == cut.workpaper_digest);
    if paid != payment.is_some()
        || cut.billing_input_digest.is_some() != (payment.is_some() || valuation.is_some())
    {
        return Err(TRANSPORT);
    }
    for evidence in payment.into_iter().chain(valuation) {
        if text(evidence, "anchor")? != cut.recorded
            || Some(pin(evidence, "input_digest")?) != cut.billing_input_digest
        {
            return Err(TRANSPORT);
        }
    }
    match (state, valuation) {
        (Priced(positions), Some(v)) if v.get("withdraw").is_none() => {
            for (boundary, position) in positions {
                check_tracker_route(detail, boundary, &position.tracker)?;
            }
            check_prices(v, positions.values().map(|p| p.document_digest).collect())
        }
        (Unapproved, None) => Ok(()),
        // Only the first withdrawal consumes a replacement billing cut.
        (Withdrawn, v) => match (history.next(), v) {
            (Some(Priced(_)), Some(v))
                if v.get("withdraw") == Some(&J::Bool(true)) && v.get("prices").is_none() =>
            {
                Ok(())
            }
            (Some(Withdrawn), None) => Ok(()),
            _ => Err(TRANSPORT),
        },
        _ => Err(TRANSPORT),
    }
}

impl StationSeries {
    /// Select one fully purchased gas day from the verified month. Other
    /// stations and dates cannot substitute for a missing measurement.
    pub fn station_day(&self, station: &str, day: CivilDate) -> Checked<&StationDay> {
        self.days
            .get(&(station.into(), day))
            .ok_or("missing station gas day")?
            .as_ref()
            .ok_or("comparison requires purchased fuel")
    }

    /// Reconcile the fleet against the selected approval's net trial balances.
    /// Only the active true-ups contribute to 854. Neither a superseded price
    /// nor an agreement sharing a tracker adds another charge.
    pub fn expenses(&self) -> Checked<StationExpenses> {
        let mut rows = self.boundaries.values().map(BoundaryBalance::expenses);
        let first = rows.next().ok_or(INPUT)?;
        let total = rows.try_fold(first, StationExpenses::combine)?;
        let tracker = match self.month.fuel_history.last().ok_or(INPUT)? {
            month::FuelState::Priced(positions) => positions
                .values()
                .try_fold(0i128, |sum, p| sum.checked_add(p.signed_cents).ok_or(RANGE))?,
            month::FuelState::NoTransport
            | month::FuelState::Unapproved
            | month::FuelState::Withdrawn => 0,
        };
        let net = |account| {
            self.month
                .fold
                .balance(self.inventory.entity(), account, "USD")
                .net_debit_minor()
                .map_err(|_| RANGE)
        };
        total.reconcile(
            [net("854")?, net("855")?, net("853")?, net("864")?],
            tracker,
        )?;
        Ok(total)
    }

    /// Verify this opening against the independently selected prior export.
    /// Returns the exact prior closes keyed by the current station name.
    /// A station with neither a name nor an inventory meter in common starts
    /// independently. A missing, ambiguous or extra link fails the whole join.
    pub fn opening_from<'a>(&self, prior: &'a Self) -> Checked<BTreeMap<&str, &'a InventoryClose>> {
        self.inventory.opening_from(&prior.inventory)
    }

    /// Read a complete station report at the requested historical cut.
    pub fn read_export(
        line: &[u8],
        expected: &month::Expected<'_>,
        key: &month::SigningKey,
        paper: &J,
    ) -> Checked<Self> {
        let (signed, detail) = export(line, expected)?;
        Self::read(&signed, expected, key, paper, &detail)
    }

    /// Read one signed outbox, the workpaper object hashed at approval and
    /// the unmodified operating_accruals.stations from that same cut.
    /// Obtain the expected scope and signing key independently of these bytes.
    pub fn read(
        signed: &[u8],
        expected: &month::Expected<'_>,
        key: &month::SigningKey,
        paper: &J,
        detail: &J,
    ) -> Checked<Self> {
        let chart = ChartOfAccounts::part201_accruals().map_err(|_| INPUT)?;
        let verified = month::verify(signed, expected, &chart, key)?;
        let cut = verified.approvals.last().ok_or(INPUT)?;
        let source = get(paper, "station_windows")?;
        if !matches!(expected.world, WorldId::Sim { .. })
            || expected.book != "bk_gas"
            || fingerprint(paper)? != cut.workpaper_digest
            || text(paper, "world")? != expected.world.to_string()
            || text(paper, "book")? != expected.book
            || text(paper, "period")? != expected.period
            || text(paper, "locator")? != cut.workpaper
            || text(paper, "policy")? != cut.policy
            || pin(paper, "ledger")? != cut.ledger
            || get(paper, "generation")? != &J::unsigned(cut.generation as u64)
            || get(paper, "replaces")? != &cut.replaces.map_or(J::Null, |d| J::string(d.to_hex()))
            || text(source, "anchor")? != cut.recorded
        {
            return Err("station approval mismatch");
        }
        crate::books_export::check_report(cut, detail)?;
        let meter_plan_digest = pin(detail, "meter_plan_digest")?;
        if meter_plan_digest.as_bytes() == &[0; 32] {
            return Err(INPUT);
        }
        check_transport(paper, &verified, detail, meter_plan_digest)?;
        let inventory =
            crate::books::accruals::verify_station_series(&verified, expected, paper, detail)?;
        let days = StationDay::index(expected, source, detail, meter_plan_digest)?;
        Ok(Self {
            digest: expected.digest,
            meter_plan_digest,
            month: verified,
            boundaries: boundary_balances(detail, text(source, "last")?)?,
            inventory,
            days,
        })
    }
}

/// One gas day's contribution to account 854, before tracker adjustments.
/// Add the change in the invoice remainder to restore the exact energy cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FuelInvoice<'a> {
    pub dth: Q,
    pub cents_per_dth: Q,
    pub booked_cents: i128,
    pub carry_delta_cents: Q,
    pub frame: Digest,
    pub cas: Digest,
    pub quote: Digest,
    pub tracker: &'a str,
}

impl StationDay {
    pub fn fuel_invoice(&self) -> FuelInvoice<'_> {
        FuelInvoice {
            dth: self.fuel,
            cents_per_dth: self.scope.price,
            booked_cents: self.gas,
            carry_delta_cents: self.carry,
            frame: self.meter_frames[2],
            cas: self.fuel_cas,
            quote: self.quote,
            tracker: &self.scope.tracker,
        }
    }

    pub(crate) fn check_fuel_scope(&self, boundary: &str, basis: &str) -> Checked<()> {
        if self.scope.boundary != boundary || self.scope.basis != basis {
            return Err("station scope");
        }
        if self.gas_day().residual().map_err(|_| INPUT)? != Q::ZERO {
            return Err("unbalanced capture");
        }
        Ok(())
    }

    /// The signed report's source digest for this window, including its
    /// meter tickets. The comparison retains both full month digests.
    pub fn window_digest(&self) -> Digest {
        self.window_digest
    }

    /// An ordered pair of physical reports, excluding prices, bills, costs,
    /// legal terms and decision revisions. Each frame binds its own calendar
    /// date, point, vintage, measured quantity and source evidence.
    pub(crate) fn physical_pair(&self, action: &Self) -> Digest {
        let mut digest = fpline_core::hash::Hasher::new();
        digest.update(b"fpline.compressor-operating-pair/1\0");
        for arm in [self, action] {
            let world = arm.scope.world.to_string();
            for field in [
                &world,
                &arm.scope.station,
                &arm.scope.boundary,
                &arm.scope.basis,
                &arm.service,
                &arm.quality,
            ] {
                digest
                    .update(&(field.len() as u64).to_le_bytes())
                    .update(field.as_bytes());
            }
            digest.update(arm.scope.composition.as_bytes());
            for frame in arm.meter_frames {
                digest.update(frame.as_bytes());
            }
            for q in [
                arm.receipts,
                arm.delivered,
                arm.fuel,
                arm.loss,
                arm.opening,
                arm.closing,
            ] {
                digest.update(format_rational(q).as_bytes()).update(b"\0");
            }
        }
        digest.finalize()
    }

    /// Read one complete FMT-ENV-1 line from `books slot show` with
    /// `--station-detail`. Keep the approved paper, expected pins and
    /// local signing key independent of the service reply.
    pub fn read_export(
        line: &[u8],
        expected: &month::Expected<'_>,
        key: &month::SigningKey,
        paper: &J,
    ) -> Checked<Self> {
        let (signed, detail) = export(line, expected)?;
        Self::read(&signed, expected, key, paper, &detail)
    }

    /// Read one signed outbox, the workpaper object hashed at approval and
    /// the unmodified operating_accruals.stations from that same cut.
    /// Obtain the expected scope and signing key independently of these bytes.
    pub fn read(
        signed: &[u8],
        expected: &month::Expected<'_>,
        key: &month::SigningKey,
        paper: &J,
        detail: &J,
    ) -> Checked<Self> {
        let series = StationSeries::read(signed, expected, key, paper, detail)?;
        if series.days.len() != 1 {
            return Err("expected one station gas day");
        }
        series
            .days
            .into_values()
            .next()
            .flatten()
            .ok_or("comparison requires purchased fuel")
    }

    fn index(
        expected: &month::Expected<'_>,
        source: &J,
        detail: &J,
        plan: Digest,
    ) -> Checked<BTreeMap<(String, CivilDate), Option<Self>>> {
        // replay_report has already checked unique, complete coverage and
        // report order. The approved inputs themselves can be permuted.
        let mut routes = BTreeMap::new();
        for route in rows(source, "fleet")? {
            routes.insert(text(route, "station")?, route);
        }
        let mut inputs = BTreeMap::new();
        for row in rows(source, "windows")? {
            inputs.insert((text(row, "station")?, text(row, "day")?), row);
        }
        let mut invoices = BTreeMap::new();
        let mut days = BTreeMap::new();
        for window in rows(detail, "windows")? {
            let station = text(window, "station")?;
            let day = text(window, "day")?;
            let route = *routes.get(station).ok_or(SCOPE)?;
            let row = inputs.remove(&(station, day)).ok_or(SCOPE)?;
            let accounts = invoices.entry(station).or_insert([Invoice::EMPTY; 2]);
            let arm = Self::from_window(expected, detail, plan, route, row, window, accounts)?;
            days.insert((station.into(), day.parse().map_err(|_| INPUT)?), arm);
        }
        Ok(days)
    }

    fn from_window(
        expected: &month::Expected<'_>,
        detail: &J,
        plan: Digest,
        route: &J,
        row: &J,
        window: &J,
        accounts: &mut [Invoice; 2],
    ) -> Checked<Option<Self>> {
        let quote = get(row, "prices")?;
        let day = text(window, "day")?;
        let station = text(window, "station")?;
        if text(row, "day")? != day
            || text(quote, "day")? != day
            || text(row, "station")? != station
            || ["station", "boundary", "tracker"]
                .iter()
                .any(|k| route.get(k) != window.get(k))
            || ["quality", "composition"]
                .iter()
                .any(|k| row.get(k) != detail.get(k))
            || !day
                .strip_prefix(expected.period)
                .is_some_and(|s| s.starts_with('-'))
            || pin(quote, "quote")? != pin(window, "quote")?
        {
            return Err(SCOPE);
        }
        let fuel = quantity(window, "fuel")?;
        let purchased = quantity(window, "purchased")?;
        if quantity(row, "purchased_gas")? != purchased {
            return Err(SCOPE);
        }
        let gas = cents(window, "gas_cents")?;
        let power = cents(window, "power_cents")?;
        let labor = cents(window, "labor_cents")?;
        let maintenance = cents(window, "maintenance_cents")?;
        let price = quantity(quote, "gas")?;
        let [gas_invoice, power_invoice] = accounts;
        let carry = gas_invoice.charge(purchased, price, gas, quantity(window, "gas_carry")?)?;
        let power_kwh = quantity(row, "power_kwh")?;
        let power_carry = power_invoice.charge(
            power_kwh,
            quantity(quote, "power")?,
            power,
            quantity(window, "power_carry")?,
        )?;
        // A partial purchase contributes to the next invoice even though it
        // cannot itself support a full operator-funded comparison.
        if purchased != fuel || quantity(window, "retained")? != Q::ZERO {
            return Ok(None);
        }
        let J::Number(minutes) = get(row, "labor_minutes")? else {
            return Err(INPUT);
        };
        let labor_minutes = minutes.parse().map_err(|_| INPUT)?;
        let wages = fpline_books::accruals::wages(
            fpline_money::UsdMoney::new(cents(quote, "hourly_cents")?),
            labor_minutes,
        )
        .map_err(|_| MONEY)?;
        if wages.minor() != labor || maintenance != cents(row, "maintenance_cents")? {
            return Err(MONEY);
        }
        let day: CivilDate = day.parse().map_err(|_| INPUT)?;
        let points = fingerprint(get(route, "points")?)?;
        let (source, record) = crate::books::station_record(row)?;
        let meters = get(window, "meters")?;
        let frame = |axis| pin(get(meters, axis)?, "frame");
        let arm = Self {
            digest: expected.digest,
            window_digest: pin(window, "source")?,
            meter_frames: [
                frame("receipts")?,
                frame("deliveries")?,
                frame("fuel")?,
                frame("inventory_change")?,
            ],
            fuel_cas: pin(get(meters, "fuel")?, "cas")?,
            quote: pin(window, "quote")?,
            scope: Scope {
                world: expected.world.clone(),
                entity: expected.entity.into(),
                plan,
                station: station.into(),
                points,
                boundary: text(window, "boundary")?.into(),
                tracker: text(window, "tracker")?.into(),
                basis: text(detail, "basis")?.into(),
                composition: pin(detail, "composition")?,
                rates: fingerprint(quote)?,
                price,
            },
            day,
            service: text(detail, "service")?.into(),
            quality: text(detail, "quality")?.into(),
            receipts: quantity(window, "receipts")?,
            delivered: quantity(window, "deliveries")?,
            fuel,
            loss: quantity(window, "loss")?,
            opening: quantity(row, "opening")?,
            closing: quantity(row, "closing")?,
            gas,
            carry,
            source,
            record,
            power_kwh,
            labor_minutes,
            costs: OperatingCosts {
                labor_cents: labor,
                power_cents: power,
                maintenance_cents: maintenance,
                power_carry_cents: power_carry,
            },
        };
        if arm.gas_day().residual().map_err(|_| INPUT)? != quantity(window, "unallocated")? {
            return Err(INPUT);
        }
        Ok(Some(arm))
    }

    fn gas_day(&self) -> GasDay<'_> {
        GasDay {
            day: self.day,
            service: &self.service,
            quality: &self.quality,
            receipts: self.receipts,
            delivered: self.delivered,
            fuel: self.fuel,
            other_loss: self.loss,
            opening: self.opening,
            closing: self.closing,
        }
    }

    /// Hold power use and paid minutes constant to isolate fuel and maintenance.
    pub fn compare(&self, action: &Self, terms: Alternatives) -> Checked<Comparison> {
        if self.power_kwh != action.power_kwh || self.labor_minutes != action.labor_minutes {
            return Err(SCOPE);
        }
        Ok(self.compare_operating_costs(action, terms)?.outcome)
    }

    /// Value changes in power usage, paid time and maintenance at the same
    /// approved rates. The tariff requires a nonnegative total incremental
    /// cost. An unexplained gas imbalance cannot become a fuel saving.
    pub fn compare_operating_costs(
        &self,
        action: &Self,
        terms: Alternatives,
    ) -> Checked<OperatingComparison> {
        let apply = |clause| {
            self.compare_clause(
                action,
                terms.effective..terms.end_exclusive,
                clause,
                terms.cents_per_dth,
            )
        };
        let fixed = apply(Clause::Fixed {
            owner_share: terms.fixed_owner_share,
        })?;
        let tracker = apply(Clause::Tracker {
            provisional: terms.provisional_dth,
        })?;
        if fixed.effects.saved_dth != tracker.effects.saved_dth {
            return Err(MONEY);
        }
        Ok(OperatingComparison {
            outcome: Comparison {
                baseline_digest: fixed.baseline_digest,
                action_digest: fixed.action_digest,
                incremental_cost_cents: fixed.incremental_cost_cents,
                booked_saving_cents: fixed.booked_saving_cents,
                carry_delta_cents: fixed.carry_delta_cents,
                fixed: fixed.effects,
                tracker: tracker.effects,
            },
            change: fixed.change,
            exact_cost_cents: fixed.effects.owner_cost_cents,
        })
    }

    pub(crate) fn close_change<'a>(
        &'a self,
        action: &'a Self,
        approved_cents_per_dth: Q,
    ) -> Checked<CloseChange<'a>> {
        if self.scope != action.scope || approved_cents_per_dth != self.scope.price {
            return Err(SCOPE);
        }
        if self.source == action.source && self.record != action.record {
            return Err("conflicting station evidence");
        }
        let before = self.gas_day();
        let after = action.gas_day();
        if before.residual().map_err(|_| INPUT)? != Q::ZERO
            || after.residual().map_err(|_| INPUT)? != Q::ZERO
        {
            return Err("unbalanced capture");
        }
        if before.day != after.day
            || before.service != after.service
            || before.quality != after.quality
            || before.delivered != after.delivered
            || before.other_loss != after.other_loss
            || before.opening != after.opening
            || before.closing != after.closing
        {
            return Err(SCOPE);
        }
        let change = action.costs.change_from(self.costs)?;
        let (cost, exact_cost_cents) = change.totals()?;
        let booked = self
            .gas
            .checked_sub(action.gas)
            .and_then(|n| n.checked_sub(cost))
            .ok_or(RANGE)?;
        let carry = self
            .carry
            .checked_sub(action.carry)
            .and_then(|q| q.checked_sub(change.power_carry_cents))
            .map_err(|_| RANGE)?;
        Ok(CloseChange {
            before,
            after,
            months: [self.digest, action.digest],
            change,
            cost,
            exact_cost_cents,
            booked,
            carry,
        })
    }

    /// Apply only the supplied clause over its half-open holding interval.
    /// The caller supplies the approved price and terms, never an assumed
    /// action cost. A retention fraction changes the bill with receipts.
    /// It does not change the purchased quantities in either signed book.
    pub fn compare_clause(
        &self,
        action: &Self,
        interval: Range<CivilDate>,
        clause: Clause,
        approved_cents_per_dth: Q,
    ) -> Checked<ClauseComparison> {
        let CloseChange {
            before,
            after,
            change,
            cost,
            exact_cost_cents,
            booked,
            carry,
            ..
        } = self.close_change(action, approved_cents_per_dth)?;
        let effects = compare(
            before,
            after,
            Terms {
                effective: interval.start,
                end_exclusive: interval.end,
                clause: Some(clause),
                approved_cents_per_dth: Some(approved_cents_per_dth),
                owner_cost_cents: exact_cost_cents,
            },
        )
        .map_err(|_| SCOPE)?;
        let net = effects
            .saved_dth
            .checked_mul(self.scope.price)
            .and_then(|q| q.checked_sub(exact_cost_cents))
            .map_err(|_| RANGE)?;
        check_split(
            net,
            booked,
            carry,
            effects.exact_owner_net_cents,
            effects.exact_shipper_value_cents,
        )?;
        Ok(ClauseComparison {
            baseline_digest: self.digest,
            action_digest: action.digest,
            incremental_cost_cents: cost,
            booked_saving_cents: booked,
            carry_delta_cents: carry,
            change,
            effects,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: &str = "2026-02-01";
    const BASIS: &str = "dry_60F_14.73psia";
    const CLAIM: &str = "clm_east202602010";
    const POINT: &str = "pt_syn_PT-100";

    #[test]
    fn retention_cannot_double_count_the_bill_or_discard_the_power_remainder() {
        let owner = Q::new(23500, 11).unwrap();
        let shipper = Q::new(4000, 11).unwrap();
        let total = Q::from_integer(2500);
        assert_eq!(check_split(total, 2500, Q::ZERO, owner, shipper), Ok(()));
        assert_eq!(
            check_split(total, 2500, Q::ZERO, total, shipper),
            Err(MONEY)
        );

        // At 165 cents per Dth, the owner breaks even before power.
        // Both power invoices post 2 cents but exact usage costs 3/4 cent more.
        let remainder = Q::new(-3, 4).unwrap();
        let bill = Q::from_integer(150);
        let net = Q::new(597, 4).unwrap();
        assert_eq!(check_split(net, 150, remainder, remainder, bill), Ok(()));
        assert_eq!(check_split(net, 150, Q::ZERO, remainder, bill), Err(MONEY));
        assert_eq!(check_split(net, 150, remainder, Q::ZERO, bill), Err(MONEY));
        let max = Q::from_integer(i128::MAX);
        assert_eq!(check_split(max, i128::MAX, Q::ZERO, max, bill), Err(RANGE));
    }

    #[test]
    fn station_and_billing_share_whole_routes_or_neither_identifier() {
        let report = joint_report();
        for boundary in ["joint", "other"] {
            for tracker in ["tracker_joint", "tracker_other"] {
                assert_eq!(
                    check_tracker_route(&report, boundary, tracker).is_ok(),
                    (boundary == "joint") == (tracker == "tracker_joint")
                );
            }
        }
    }

    #[test]
    fn approved_indexes_match_once_each_regardless_of_boundary_order() {
        let price = |source: &str| {
            let doc = J::Object(BTreeMap::from([
                ("source".into(), J::string(source)),
                ("cents_per_dth".into(), J::string("1/1000000")),
            ]));
            let digest = fingerprint(&doc).unwrap();
            (
                digest,
                J::Object(BTreeMap::from([
                    ("document".into(), doc),
                    ("digest".into(), J::string(digest.to_hex())),
                ])),
            )
        };
        let (a, east) = price("idx_east");
        let (b, west) = price("idx_west");
        let check = |prices| {
            check_prices(
                &J::Object(BTreeMap::from([("prices".into(), J::Array(prices))])),
                BTreeSet::from([a, b]),
            )
        };
        assert_eq!(check(vec![west.clone(), east.clone()]), Ok(()));
        assert_eq!(check(vec![east.clone()]), Err(TRANSPORT));
        assert_eq!(check(vec![east.clone(), east.clone()]), Err(TRANSPORT));
        let (_, mut other) = price("idx_other");
        assert_eq!(check(vec![east.clone(), other.clone()]), Err(TRANSPORT));
        let J::Object(row) = &mut other else {
            unreachable!()
        };
        row.insert("digest".into(), J::string(b.to_hex()));
        assert_eq!(check(vec![east, other]), Err(TRANSPORT));
    }

    fn joint_report() -> J {
        let field = |key: &str, value: &str| (key.to_owned(), J::string(value));
        let joint = J::Object(BTreeMap::from([
            field("tracker", "tracker_joint"),
            field("receipts", "4402"),
            field("deliveries", "4000"),
            field("fuel", "400"),
            field("inventory_change", "-8"),
            field("loss", "4"),
            field("unallocated", "6"),
            field("balance_variance", "4"),
            field("purchased", "5/2"),
            field("retained", "795/2"),
        ]));
        let last = "2026-03-08";
        let row = |station, day, gas, carry, retained| {
            let (power, remainder) = if day == last {
                ("1", "0")
            } else {
                ("2", "-1/2")
            };
            J::Object(BTreeMap::from([
                field("station", station),
                field("day", day),
                field("boundary", "joint"),
                field("unallocated", if station == "west" { "3" } else { "0" }),
                field("balance_variance", "1"),
                field(
                    "source",
                    &hash(format!("{station}/{day}").as_bytes()).to_hex(),
                ),
                field("gas_cents", gas),
                field("gas_carry", carry),
                field("retained_value_cents", retained),
                field("power_cents", power),
                field("power_carry", remainder),
                field("labor_cents", "1000"),
                field("maintenance_cents", "500"),
            ]))
        };
        let windows = vec![
            row("east", "2026-03-07", "400", "1/2", "79299/2"),
            row("east", last, "401", "0", "79299/2"),
            row("west", "2026-03-07", "200", "1/4", "159399/4"),
            row("west", last, "0", "1/4", "40050"),
        ];
        J::Object(BTreeMap::from([
            (
                "boundaries".into(),
                J::Object(BTreeMap::from([("joint".into(), joint)])),
            ),
            ("windows".into(), J::Array(windows)),
        ]))
    }

    #[test]
    fn outstanding_remainders_count_once_per_station() {
        fn windows(report: &mut J) -> &mut [J] {
            let J::Object(data) = report else { panic!() };
            let Some(J::Array(rows)) = data.get_mut("windows") else {
                panic!()
            };
            rows
        }
        let last = "2026-03-08";
        let mut report = joint_report();
        for _ in 0..4 {
            let totals = boundary_balances(&report, last).unwrap();
            let b = &totals["joint"];
            assert_eq!(b.gas_cents, 1001);
            assert_eq!(b.gas_carry_cents, Q::new(1, 4).unwrap());
            assert_eq!(b.retained_value_cents, Q::new(795 * 801, 4).unwrap());
            assert_eq!(b.costs.power_cents, 6);
            assert_eq!(b.costs.power_carry_cents, Q::ZERO);
            let expenses = b.expenses();
            assert_eq!(expenses.posted_cents(), Ok(7007));
            assert_eq!(expenses.exact_cents(), Ok(Q::new(28029, 4).unwrap()));
            assert_eq!(b.residuals.len(), 2);
            assert!(b.residuals.iter().all(|r| r.station == "west"));
            assert_eq!(b.residual_totals().unwrap().excess_dth, b.unallocated_dth);
            windows(&mut report).rotate_left(1);
        }
        let J::Object(first) = &mut windows(&mut report)[0] else {
            panic!()
        };
        first.insert("gas_cents".into(), J::string(i128::MAX.to_string()));
        assert_eq!(boundary_balances(&report, last), Err(RANGE));
    }

    #[test]
    fn fleet_checks_each_account_and_separates_signed_tracker_postings() {
        let expenses =
            boundary_balances(&joint_report(), "2026-03-08").unwrap()["joint"].expenses();
        for adjustment in [-2000, -1, 0, 1, 2000] {
            let account = 1001 + adjustment;
            assert_eq!(
                expenses.reconcile([account, 6, 4000, 2000], adjustment),
                Ok(())
            );
            // Neither shifting a cent nor charging retained gas can be
            // justified by a correct overall balance.
            assert_eq!(
                expenses.reconcile([account + 1, 5, 4000, 2000], adjustment),
                Err(MONEY)
            );
            assert_eq!(
                expenses.reconcile([account, 6, 4001, 1999], adjustment),
                Err(MONEY)
            );
            assert_eq!(
                expenses.reconcile([account + 159199, 6, 4000, 2000], adjustment),
                Err(MONEY)
            );
        }
        assert_eq!(
            expenses.reconcile([1001, 6, 4000, 2000], i128::MAX),
            Err(RANGE)
        );
    }

    #[test]
    fn fleet_expenses_keep_independent_invoice_rounding_and_checked_totals() {
        let mut left =
            boundary_balances(&joint_report(), "2026-03-08").unwrap()["joint"].expenses();
        let mut right = left;
        for gas in -8..=8 {
            for power in -8..=8 {
                left.gas_carry_cents = Q::new(gas, 16).unwrap();
                right.operating.power_carry_cents = Q::new(power, 16).unwrap();
                let sum = left.combine(right).unwrap();
                assert_eq!(sum, right.combine(left).unwrap());
                assert_eq!(sum.posted_cents(), Ok(14014));
                assert_eq!(
                    sum.exact_cents(),
                    Ok(Q::new(14014 * 16 + 4 + gas + power, 16).unwrap())
                );
                assert_eq!(sum.retained_value_cents, Q::new(795 * 801, 2).unwrap());
            }
        }
        left.gas_cents = i128::MAX;
        assert_eq!(left.posted_cents(), Err(RANGE));
        assert_eq!(left.combine(right), Err(RANGE));
        right.retained_value_cents = Q::from_integer(i128::MAX);
        assert_eq!(right.combine(right), Err(RANGE));
        assert_eq!(right.posted_cents(), Ok(7007));
    }

    #[test]
    fn offsetting_windows_retain_both_sides_and_report_gross_overflow() {
        let mut b = boundary_balances(&joint_report(), "2026-03-08")
            .unwrap()
            .remove("joint")
            .unwrap();
        assert_eq!(b.residuals.len(), 2);
        assert_eq!(b.residuals[0].day.to_string(), "2026-03-07");
        assert_eq!(b.residuals[0].source_digest, hash(b"west/2026-03-07"));
        assert_eq!(b.residuals[1].variance_dth_squared, Q::ONE);
        b.unallocated_dth = Q::ZERO;
        for numerator in -16..=16 {
            b.residuals[0].unallocated_dth = Q::new(numerator, 7).unwrap();
            b.residuals[1].unallocated_dth = Q::new(-numerator, 7).unwrap();
            let totals = b.residual_totals().unwrap();
            assert_eq!(totals.excess_dth, Q::new(numerator.abs(), 7).unwrap());
            assert_eq!(totals.shortfall_dth, totals.excess_dth);
        }
        for amount in [i128::MAX, -i128::MAX] {
            for r in &mut b.residuals {
                r.unallocated_dth = Q::from_integer(amount);
            }
            assert_eq!(b.residual_totals(), Err(RANGE));
        }
        b.residuals.clear();
        assert_eq!(
            b.residual_totals().unwrap(),
            ResidualTotals {
                excess_dth: Q::ZERO,
                shortfall_dth: Q::ZERO,
            }
        );
    }

    #[test]
    fn account_changes_conserve_exact_power_across_both_tie_directions() {
        // A quarter-cent per kWh includes both half-even tie directions.
        let bill = |kwh: i128, labor, maintenance| {
            let floor = kwh / 4;
            let posted = match kwh % 4 {
                0 | 1 => floor,
                2 => floor + floor % 2,
                _ => floor + 1,
            };
            OperatingCosts {
                labor_cents: labor,
                maintenance_cents: maintenance,
                power_cents: posted,
                power_carry_cents: Q::new(kwh - 4 * posted, 4).unwrap(),
            }
        };
        for before in 0..=32 {
            for after in 0..=32 {
                let base = bill(before, 1000, 500);
                let action = bill(after, 900, 600);
                let change = action.change_from(base).unwrap();
                assert_eq!((change.labor_cents, change.maintenance_cents), (-100, 100));
                let (posted, exact) = change.totals().unwrap();
                assert_eq!(posted, action.power_cents - base.power_cents);
                assert_eq!(exact, Q::new(after - before, 4).unwrap());
            }
        }
        assert_eq!(bill(0, i128::MAX, 1).totals(), Err(RANGE));
        assert_eq!(bill(1, i128::MAX, 0).totals(), Err(RANGE));
    }

    fn reference(root: &str, vintage: u32) -> J {
        J::Object(
            [
                ("claim".into(), J::string(CLAIM)),
                ("point".into(), J::string(POINT)),
                ("vintage".into(), J::unsigned(u64::from(vintage))),
                ("cas".into(), J::string(root)),
            ]
            .into(),
        )
    }

    #[test]
    fn exact_meter_bytes_bind_reading_and_context() {
        // Independent single-leaf FMT-CAS-1 calculation for 1090.00 Dth.
        let root = "f5a74bda63c1c964a8c5b05ba7248532d13ce079d7b5a16baa1a188b3080c5c1";
        let meter = reference(root, 0);
        let q = Q::from_integer(1090);
        assert_eq!(verify_reading(&meter, DAY, BASIS, q), Ok(()));
        assert_eq!(verify_reading(&meter, DAY, "wet", q), Err(METER));
        assert_eq!(verify_reading(&meter, "2026-02-02", BASIS, q), Err(METER));
        assert_eq!(
            verify_reading(&reference(root, 1), DAY, BASIS, q),
            Err(METER)
        );
        for wrong in [
            Q::from_integer(1089),
            Q::new(1090001, 1000).unwrap(),
            Q::new(1, 3).unwrap(),
        ] {
            assert_eq!(verify_reading(&meter, DAY, BASIS, wrong), Err(METER));
        }
    }

    #[test]
    fn writer_precision_survives_rational_reduction() {
        for scale in 0..=qty::MAX_SCALE {
            for mantissa in [0, -250, 1, i128::MIN, i128::MAX] {
                let parts = QtyParts {
                    mantissa,
                    scale,
                    kind: "Dth".into(),
                    basis: BASIS.into(),
                    source_scale: scale,
                    reporting_scale: scale,
                    currency: None,
                };
                let bytes = crate::meas_ep::meter_evidence(CLAIM, POINT, DAY, 2, &parts);
                let meter = reference(&build_merkle_layout(&bytes).root.to_hex(), 2);
                let reading = Q::from_decimal(mantissa, scale).unwrap();
                assert_eq!(
                    verify_reading(&meter, DAY, BASIS, reading),
                    Ok(()),
                    "mantissa {mantissa}, scale {scale}"
                );
            }
        }
    }

    #[test]
    fn daily_charges_keep_invoice_parity_and_only_the_change_in_carry() {
        let half = Q::new(1, 2).unwrap();
        let minus_half = Q::new(-1, 2).unwrap();
        for prior in 0..=100 {
            let mut bill = Invoice::EMPTY;
            assert_eq!(
                bill.charge(Q::from_integer(prior), Q::ONE, prior, Q::ZERO),
                Ok(Q::ZERO)
            );
            // The same half-cent of new energy can post zero or one.
            let first = prior % 2;
            let delta = if first == 0 { half } else { minus_half };
            let opposite = delta.checked_neg().unwrap();
            assert_eq!(bill.charge(Q::ONE, half, 1 - first, opposite), Err(MONEY));
            assert_eq!(bill.charge(Q::ONE, half, first, delta), Ok(delta));
            assert_eq!(bill.charge(Q::ONE, half, 1 - first, Q::ZERO), Ok(opposite));
            assert_eq!(bill.posted, prior + 1);
        }
        let mut bill = Invoice::EMPTY;
        assert_eq!(bill.charge(Q::ONE, half, 0, half), Ok(half));
        assert_eq!(
            bill.charge(Q::ONE, Q::ONE, 2, minus_half),
            Ok(Q::from_integer(-1))
        );
        assert_eq!(bill.charge(Q::ONE, Q::ONE, 0, half), Ok(Q::ONE));
        assert_eq!(bill.charge(Q::ONE, Q::ONE, i128::MAX, Q::ZERO), Err(RANGE));
    }

    #[test]
    fn matching_invoice_plus_carry_cannot_reverse_half_even() {
        let check_bill = |quantity, rate, booked, carry| {
            let mut invoice = Invoice::EMPTY;
            invoice.charge(quantity, rate, booked, carry).map(|_| ())
        };
        let half = Q::new(1, 2).unwrap();
        for n in 0..=100 {
            let measured = Q::from_integer(2 * n + 1);
            let even = n + n % 2;
            let rest = Q::new(2 * n + 1 - 2 * even, 2).unwrap();
            assert_eq!(check_bill(measured, half, even, rest), Ok(()));
            assert_eq!(
                check_bill(
                    measured,
                    half,
                    2 * n + 1 - even,
                    rest.checked_neg().unwrap()
                ),
                Err(MONEY)
            );
            assert_eq!(check_bill(measured, half, even, Q::ZERO), Err(MONEY));
        }
        assert_eq!(check_bill(Q::ZERO, half, 0, Q::ZERO), Ok(()));
        assert_eq!(check_bill(half, Q::ZERO, 0, Q::ZERO), Err(MONEY));
        assert_eq!(
            check_bill(Q::from_integer(i128::MAX), Q::from_integer(2), 0, Q::ZERO),
            Err(RANGE)
        );
    }
}
