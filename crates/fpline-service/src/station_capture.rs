//! Compare independently approved, synthetic compressor gas days. The reader
//! consumes existing operator-only Books outputs and never posts a transfer.
//! See the metered compressor example in fpline-books/CONTRACT.md.
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::json::{Value as J, encode};
use fpline_fa_bridge::{ChartOfAccounts, month};
use fpline_formats::{QtyParts, qty, trench_m1::MAX_ID_LEN};
use fpline_object::merkle::build_merkle_layout;
use fpline_prover::meters::AXES;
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
const METER: &str = "station measurement mismatch";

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

/// Posted non-gas accounts and the unposted remainder of account 855.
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

// Reports preserve the rational reading, while the CELL-MEAS evidence
// includes the original decimal precision. Try only exact representations
// allowed by FMT-QTY-1. Even zero may have significant trailing zeroes.
fn verify_reading(meter: &J, day: &str, basis: &str, reading: Q) -> Checked<()> {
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

// The service signs a fingerprint over the approved dated row and the
// actual CELL-MEAS references together. Check the roles as well as the hash.
fn meter_points(route: &J, row: &J, detail: &J, window: &J, day: CivilDate) -> Checked<Digest> {
    let points = get(route, "points")?;
    let meters = get(window, "meters")?;
    let requested = get(row, "meters")?;
    let mut readings = [Q::ZERO; 4];
    let mut sigma = [Q::ZERO; 4];
    for (i, axis) in AXES.into_iter().enumerate() {
        let observed = get(meters, axis)?;
        let spec = get(requested, axis)?;
        if text(points, axis)? != text(observed, "point")?
            || text(spec, "claim")? != text(observed, "claim")?
        {
            return Err(METER);
        }
        pin(observed, "frame")?;
        readings[i] = quantity(window, axis)?;
        sigma[i] = quantity(spec, "sigma")?;
        verify_reading(
            observed,
            text(window, "day")?,
            text(detail, "basis")?,
            readings[i],
        )?;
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
        return Err(METER);
    }
    crate::books::verify_single_boundary(row, detail, window, day, readings, sigma)?;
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
            || text(detail, "anchor")? != cut.recorded
            || Some(pin(detail, "anchor_digest")?) != cut.anchor_digest
            || Some(fingerprint(detail)?) != cut.station_detail_digest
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
        let power_carry = quantity(window, "power_carry")?;
        check_bill(power_kwh, quantity(quote, "power")?, power, power_carry)?;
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
        let points = meter_points(route, row, detail, window, day)?;
        let (source, record) = crate::books::station_record(row)?;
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
        if self.scope != action.scope || terms.cents_per_dth != self.scope.price {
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
        let tariff = |clause| {
            compare(
                before,
                after,
                Terms {
                    effective: terms.effective,
                    end_exclusive: terms.end_exclusive,
                    clause: Some(clause),
                    approved_cents_per_dth: Some(terms.cents_per_dth),
                    owner_cost_cents: exact_cost_cents,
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
                .and_then(|q| q.checked_sub(exact_cost_cents))
                .map_err(|_| RANGE)?
            || fixed.saved_dth != tracker.saved_dth
        {
            return Err(MONEY);
        }
        Ok(OperatingComparison {
            outcome: Comparison {
                baseline_digest: self.digest,
                action_digest: action.digest,
                incremental_cost_cents: cost,
                booked_saving_cents: booked,
                carry_delta_cents: carry,
                fixed,
                tracker,
            },
            change,
            exact_cost_cents,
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
