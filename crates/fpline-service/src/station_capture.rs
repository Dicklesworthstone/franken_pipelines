//! Compare independently approved, synthetic compressor gas days. The reader
//! consumes existing operator-only Books outputs and never posts a transfer.
//! See the metered compressor example in fpline-books/CONTRACT.md.
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::json::{Value as J, encode, parse};
use fpline_fa_bridge::{ChartOfAccounts, month};
use fpline_tariff::capture::compressor::{Clause, Effects, GasDay, Terms, compare};
use fpline_time::CivilDate;
use fpline_units::{
    Rational as Q, RoundingMode,
    rational::{format_rational, parse_rational_str},
};

type Checked<T> = Result<T, &'static str>;
const INPUT: &str = "invalid station comparison input";
const SCOPE: &str = "unmatched station comparison";
const MONEY: &str = "station invoices do not match signed postings";
const RANGE: &str = "station comparison overflow";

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
    pub incremental_cost_cents: i128,
    pub booked_saving_cents: i128,
    pub carry_delta_cents: Q,
    pub fixed: Effects,
    pub tracker: Effects,
}

#[derive(Debug, Eq, PartialEq)]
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
    power_kwh: Q,
    labor_minutes: u16,
}

/// One selected approval. Construction checks the signed month and both
/// separately retained inputs before making the arm available for comparison.
#[derive(Debug)]
pub struct StationDay {
    digest: Digest,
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
    maintenance: i128,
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
fn one<'a>(row: &'a J, name: &str) -> Checked<&'a J> {
    let J::Array(values) = get(row, name)? else {
        return Err(INPUT);
    };
    let [only] = values.as_slice() else {
        return Err("expected one station gas day");
    };
    Ok(only)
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
// Independent of the journal. A matching sum is insufficient at an exact
// half-cent, where moving a cent and negating the carry changes the tie.
fn check_bill(quantity: Q, rate: Q, booked: i128, carry: Q) -> Checked<()> {
    if !rate.is_positive() || quantity.numerator() < 0 {
        return Err(MONEY);
    }
    let exact = quantity.checked_mul(rate).map_err(|_| RANGE)?;
    if exact
        .round(RoundingMode::HalfEven)
        .map_err(|_| RANGE)?
        .value
        != booked
        || Q::from_integer(booked)
            .checked_add(carry)
            .map_err(|_| RANGE)?
            != exact
    {
        return Err(MONEY);
    }
    Ok(())
}

// The service signs a fingerprint over the approved dated row and the
// actual CELL-MEAS references together. Check the roles as well as the hash.
fn meter_points(route: &J, row: &J, detail: &J, window: &J) -> Checked<Digest> {
    let points = get(route, "points")?;
    let meters = get(window, "meters")?;
    let requested = get(row, "meters")?;
    for axis in fpline_prover::meters::AXES {
        let observed = get(meters, axis)?;
        if text(points, axis)? != text(observed, "point")?
            || text(get(requested, axis)?, "claim")? != text(observed, "claim")?
        {
            return Err("station measurement mismatch");
        }
        pin(observed, "frame")?;
        pin(observed, "cas")?;
    }
    let source = J::Object(
        [
            ("row", row),
            ("meters", meters),
            ("service", get(detail, "service")?),
            ("basis", get(detail, "basis")?),
            ("boundary", get(window, "boundary")?),
            ("tracker", get(window, "tracker")?),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.clone()))
        .collect(),
    );
    if fingerprint(&source)? != pin(window, "source")? {
        return Err("station measurement mismatch");
    }
    fingerprint(points)
}

impl StationDay {
    /// Read one complete FMT-ENV-1 line from `books slot show` with
    /// `--station-detail`. Keep the approved paper, expected pins and
    /// local signing key independent of the service reply.
    pub fn read_export(
        line: &[u8],
        expected: &month::Expected<'_>,
        key: &month::SigningKey,
        paper: &J,
    ) -> Checked<Self> {
        let reply = fpline_envelope::Envelope::decode_line(line).map_err(|_| INPUT)?;
        reply
            .check_rpc_terminal(
                "books.slot.show",
                Some(expected.recorded),
                fpline_envelope::ExitCode::Ok,
            )
            .map_err(|_| INPUT)?;
        let data = reply.data();
        if data.get("synthetic") != Some(&J::Bool(true))
            || data.get("basis_state").and_then(J::as_str) != Some("ShadowUncertified")
            || data.get("world") != Some(&J::string(expected.world.to_string()))
            || data.get("outbox_digest") != Some(&J::string(expected.digest.to_hex()))
        {
            return Err("station approval mismatch");
        }
        let signed = encode(data.get("outbox").ok_or(INPUT)?).map_err(|_| INPUT)?;
        let detail = data.get("station_detail").ok_or(INPUT)?;
        Self::read(&signed, expected, key, paper, detail)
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
        let export = parse(signed).map_err(|_| INPUT)?;
        let J::Array(cuts) = get(&export, "vintages")? else {
            return Err(INPUT);
        };
        let cut = cuts.last().ok_or(INPUT)?;
        let stations = get(cut, "stations")?;
        let source = get(paper, "station_windows")?;
        if !matches!(expected.world, WorldId::Sim { .. })
            || expected.book != "bk_gas"
            || fingerprint(paper)? != expected.workpaper
            || text(paper, "world")? != expected.world.to_string()
            || text(paper, "book")? != expected.book
            || text(paper, "period")? != expected.period
            || text(paper, "locator")? != text(cut, "workpaper")?
            || text(source, "anchor")? != expected.recorded
            || text(detail, "anchor")? != expected.recorded
            || pin(detail, "anchor_digest")? != pin(stations, "anchor_digest")?
            || fingerprint(detail)? != pin(stations, "detail_digest")?
        {
            return Err("station approval mismatch");
        }
        let route = one(source, "fleet")?;
        let row = one(source, "windows")?;
        let window = one(detail, "windows")?;
        let quote = get(row, "prices")?;
        let day = text(window, "day")?;
        let station = text(window, "station")?;
        if text(row, "day")? != day
            || text(quote, "day")? != day
            || text(source, "first")? != day
            || text(source, "last")? != day
            || text(row, "station")? != station
            || ["station", "boundary", "tracker"]
                .iter()
                .any(|k| route.get(k) != window.get(k))
            || ["basis", "composition", "quality", "service"]
                .iter()
                .any(|k| source.get(k) != detail.get(k))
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
        if quantity(window, "purchased")? != fuel
            || quantity(row, "purchased_gas")? != fuel
            || quantity(window, "retained")? != Q::ZERO
        {
            return Err("comparison requires purchased fuel");
        }
        let gas = cents(window, "gas_cents")?;
        let power = cents(window, "power_cents")?;
        let labor = cents(window, "labor_cents")?;
        let maintenance = cents(window, "maintenance_cents")?;
        let price = quantity(quote, "gas")?;
        let carry = quantity(window, "gas_carry")?;
        check_bill(fuel, price, gas, carry)?;
        let power_kwh = quantity(row, "power_kwh")?;
        check_bill(
            power_kwh,
            quantity(quote, "power")?,
            power,
            quantity(window, "power_carry")?,
        )?;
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
        let points = meter_points(route, row, detail, window)?;
        let day: CivilDate = day.parse().map_err(|_| INPUT)?;
        crate::books::accruals::verify_station_day(&verified, expected, paper, window, day)
            .map_err(|_| MONEY)?;
        let arm = Self {
            digest: expected.digest,
            scope: Scope {
                world: expected.world.clone(),
                entity: expected.entity.into(),
                plan: pin(detail, "meter_plan_digest")?,
                station: station.into(),
                points,
                boundary: text(window, "boundary")?.into(),
                tracker: text(window, "tracker")?.into(),
                basis: text(detail, "basis")?.into(),
                composition: pin(detail, "composition")?,
                rates: fingerprint(quote)?,
                price,
                power_kwh,
                labor_minutes,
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
            maintenance,
        };
        if arm.closing.checked_sub(arm.opening).map_err(|_| RANGE)?
            != quantity(window, "inventory_change")?
            || arm.loss != quantity(row, "loss")?
            || arm.gas_day().residual().map_err(|_| INPUT)? != quantity(window, "unallocated")?
        {
            return Err(INPUT);
        }
        Ok(arm)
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

    /// Value the action relative to this baseline. An unexplained imbalance
    /// remains visible in the source, but cannot become a fuel saving.
    pub fn compare(&self, action: &Self, terms: Alternatives) -> Checked<Comparison> {
        if self.scope != action.scope || terms.cents_per_dth != self.scope.price {
            return Err(SCOPE);
        }
        let before = self.gas_day();
        let after = action.gas_day();
        if before.residual().map_err(|_| INPUT)? != Q::ZERO
            || after.residual().map_err(|_| INPUT)? != Q::ZERO
        {
            return Err("unbalanced capture");
        }
        let cost = action
            .maintenance
            .checked_sub(self.maintenance)
            .ok_or(RANGE)?;
        let booked = self
            .gas
            .checked_sub(action.gas)
            .and_then(|n| n.checked_sub(cost))
            .ok_or(RANGE)?;
        let carry = self.carry.checked_sub(action.carry).map_err(|_| RANGE)?;
        let tariff = |clause| {
            compare(
                before,
                after,
                Terms {
                    effective: terms.effective,
                    end_exclusive: terms.end_exclusive,
                    clause: Some(clause),
                    approved_cents_per_dth: Some(terms.cents_per_dth),
                    owner_cost_cents: Q::from_integer(cost),
                },
            )
            .map_err(|_| SCOPE)
        };
        let fixed = tariff(Clause::Fixed {
            owner_share: terms.fixed_owner_share,
        })?;
        let tracker = tariff(Clause::Tracker {
            provisional: terms.provisional_dth,
        })?;
        let exact = Q::from_integer(booked)
            .checked_add(carry)
            .map_err(|_| RANGE)?;
        if exact
            != fixed
                .saved_dth
                .checked_mul(self.scope.price)
                .and_then(|q| q.checked_sub(Q::from_integer(cost)))
                .map_err(|_| RANGE)?
            || fixed.saved_dth != tracker.saved_dth
        {
            return Err(MONEY);
        }
        Ok(Comparison {
            baseline_digest: self.digest,
            action_digest: action.digest,
            incremental_cost_cents: cost,
            booked_saving_cents: booked,
            carry_delta_cents: carry,
            fixed,
            tracker,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_invoice_plus_carry_cannot_reverse_half_even() {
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
