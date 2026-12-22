//! Explicit, pinned simulation inputs. No caller-supplied prices or reading
//! quantities in a prepare request. Each service day goes through BD-320.
use super::*;
use crate::meters::plan::{amount, fields, token};
use fpline_claim::{LegalStatus, Retroactivity, ScopeId};
use fpline_formats::{allocation as wire, hex};
use fpline_money::{Ccy, Money};
use fpline_tariff::{
    ChargeabilityChronology, ChargeabilityEvent, OperativeRoute, RefundScope,
    billing::{BillingScope, Fuel, Reservation, Terms, Tracker, refund::Order},
    correction::production_month,
};
use fpline_time::CivilDate;

#[derive(Default)]
pub(in crate::meters) struct Book {
    pub(super) agreements: BTreeMap<(String, String), Agreement>,
    pub(super) trackers: BTreeMap<(String, String), Track>,
}
pub(super) struct Agreement {
    pub terms: Terms,
    pub boundary: String,
    pub chronology: ChargeabilityChronology,
    pub determinant: Option<(BillingScope, Q, bool)>,
    pub tracker: Option<String>,
    pub anchor: String,
    pub seq: u64,
    pub refund: Option<Order>,
    pub service_credit: Option<J>,
}
pub(super) struct Track {
    pub system: String,
    pub clause: String,
    pub terms: Tracker,
}

fn id(m: &Map, k: &str) -> Option<String> {
    token(m.get(k)?).map(str::to_owned)
}
fn qty(m: &Map, k: &str) -> Option<Q> {
    amount(m.get(k)?)
}
fn num<T: std::str::FromStr>(m: &Map, k: &str) -> Option<T> {
    let J::Number(s) = m.get(k)? else { return None };
    s.parse().ok()
}
fn day(m: &Map, k: &str) -> Option<CivilDate> {
    m.get(k)?.as_str()?.parse().ok()
}
fn scope(m: &Map) -> Option<BillingScope> {
    let system = id(m, "system")?;
    let agreement = id(m, "agreement")?;
    if system.strip_prefix("SYS-")?.is_empty()
        || agreement.strip_prefix("sa_")?.is_empty()
        || agreement.contains('.')
    {
        return None;
    }
    Some(BillingScope {
        system,
        agreement,
        shipper: id(m, "shipper")?,
        point: id(m, "point")?,
        month: production_month(m["month"].as_str()?).ok()?.month(),
    })
}
fn status(t: &Map) -> Option<(LegalStatus, RefundScope, Retroactivity)> {
    let rule = id(t, "rule")?;
    let refund = Retroactivity::RefundWithInterest {
        rule: ScopeId::parse(&rule).ok()?,
    };
    Some(match t["status"].as_str()? {
        "final" => (
            LegalStatus::Final {
                judicial_review_pending: false,
            },
            RefundScope::None,
            Retroactivity::None,
        ),
        "remand" => (
            LegalStatus::VacatedOrRemanded { vacatur: false },
            RefundScope::OperativeRemandWithExposure {
                remand_order_ref: id(t, "order")?,
                controlling_docket: id(t, "docket")?,
                nl18_exposure: true,
                rule,
            },
            refund,
        ),
        "subject_to_refund" => (
            LegalStatus::EffectiveSubjectToRefund,
            RefundScope::SubjectToRefund {
                rc_id: id(t, "docket")?,
                nl18_exposure: true,
                rule,
            },
            refund,
        ),
        "vacated" => (
            LegalStatus::VacatedOrRemanded { vacatur: true },
            RefundScope::None,
            Retroactivity::None,
        ),
        "suspended" => (
            LegalStatus::Suspended,
            RefundScope::None,
            Retroactivity::None,
        ),
        _ => return None,
    })
}

fn refund(j: &J) -> Option<Order> {
    let m = fields(
        j,
        &[
            "start",
            "days",
            "excess_cents_per_day",
            "final_order",
            "payment",
            "due",
            "report_due",
            "prime",
        ],
    )?;
    let first = day(m, "start")?;
    let n: i64 = num(m, "days")?;
    if !(1..=3660).contains(&n) {
        return None;
    }
    let daily = qty(m, "excess_cents_per_day")?;
    let mut prime = BTreeMap::new();
    let J::Array(rates) = &m["prime"] else {
        return None;
    };
    for rate in rates {
        let row = fields(rate, &["year", "quarter", "rate"])?;
        let qr: u8 = num(row, "quarter")?;
        if !(1..=4).contains(&qr)
            || prime
                .insert((num(row, "year")?, qr), qty(row, "rate")?)
                .is_some()
        {
            return None;
        }
    }
    let collections = (0..n)
        .map(|offset| Some((first.checked_add_days(offset).ok()?, daily)))
        .collect::<Option<_>>()?;
    let optional = |k: &str| {
        if m[k] == J::Null {
            Some(None)
        } else {
            day(m, k).map(Some)
        }
    };
    let payment = day(m, "payment")?;
    if payment.unix_days() - first.unix_days() > 7305 {
        return None;
    }
    Some(Order {
        collections,
        prime,
        final_order: day(m, "final_order")?,
        payment,
        due: optional("due")?,
        report_due: optional("report_due")?,
    })
}

// A public neutral allocation can support only one credit per contract
// and event. All rights citing that event draw on the same daily pool.
#[derive(Default)]
struct Credits {
    totals: BTreeMap<String, ([u8; 32], Q)>,
    rights: BTreeSet<(String, String)>,
    bills: BTreeSet<String>,
}
impl Credits {
    fn bind(&mut self, j: &J, terms: &mut Terms) -> Option<J> {
        let m = fields(
            j,
            &[
                "contract",
                "rate_cents",
                "event",
                "schedules",
                "allocation",
                "credit",
            ],
        )?;
        let bytes = |v: &J| hex::decode(v.as_str()?).ok();
        let contract = id(m, "contract")?;
        let event = wire::decode_curtailment_event(&bytes(&m["event"])?).ok()?;
        let allocation = wire::decode_allocation(&bytes(&m["allocation"])?).ok()?;
        let credit = wire::decode_service_credit_citation(&bytes(&m["credit"])?).ok()?;
        let J::Array(rows) = &m["schedules"] else {
            return None;
        };
        let frames = rows.iter().map(bytes).collect::<Option<Vec<_>>>()?;
        let schedules = frames.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let day: CivilDate = event.gas_day.to_iso().parse().ok()?;
        if day < terms.first || day > terms.last {
            return None;
        }
        let outage = kernel::Outage {
            event: &event,
            schedules: &schedules,
            allocation: &allocation,
            credit: &credit,
        };
        let custody = BTreeSet::from(["scope:public-tariff-curtailment".into()]);
        let value = outage
            .for_agreement(&terms.scope, &contract, &custody, qty(m, "rate_cents")?)
            .ok()?;
        let citation = &credit.curtailment_ref;
        let key = citation.curtailment_id.as_str().to_owned();
        let (digest, used) = self
            .totals
            .get(&key)
            .copied()
            .unwrap_or((citation.event_digest, Q::ZERO));
        let total = used.checked_add(value.dth).ok()?;
        let right = (key.clone(), contract.clone());
        if digest != citation.event_digest
            || cmp_rational(total, value.pool).is_gt()
            || self.rights.contains(&right)
            || self.bills.contains(credit.billing_id.as_str())
        {
            return None;
        }
        self.totals.insert(key.clone(), (digest, total));
        self.rights.insert(right);
        self.bills.insert(credit.billing_id.as_str().to_owned());
        terms.service_credit = value.amount;
        Some(J::Object(Map::from([
            ("event".into(), J::string(key)),
            ("event_digest".into(), J::string(hex::encode(&digest))),
            (
                "receipt".into(),
                J::string(citation.originating_receipt.receipt_id.as_str()),
            ),
            (
                "receipt_digest".into(),
                J::string(hex::encode(&citation.originating_receipt.digest)),
            ),
            (
                "source_scope".into(),
                J::string(&citation.source_access_scope),
            ),
            ("contract".into(), J::string(contract)),
            ("allocation".into(), J::string(allocation.id.as_str())),
            ("credit".into(), J::string(credit.billing_id.as_str())),
            ("credited_dth".into(), quantity(value.dth)),
        ])))
    }
}

fn agreement(j: &J, credits: &mut Credits) -> Option<Agreement> {
    let mut keys = vec![
        "system",
        "shipper",
        "agreement",
        "month",
        "point",
        "meter_system",
        "first",
        "last",
        "mdq",
        "reservation_basis",
        "reservation_cents",
        "fuel_basis",
        "fuel",
        "lauf",
        "surcharge_cents",
        "determinant",
        "tracker",
        "tariff",
        "refund_illustration",
    ];
    if j.get("service_credit").is_some() {
        keys.push("service_credit");
    }
    let m = fields(j, &keys)?;
    let s = scope(m)?;
    let reservation = match m["reservation_basis"].as_str()? {
        "daily" => Reservation::Daily(qty(m, "reservation_cents")?),
        "monthly" => Reservation::Monthly(qty(m, "reservation_cents")?),
        _ => return None,
    };
    let fuel = match m["fuel_basis"].as_str()? {
        "in_kind" => Fuel::InKind(qty(m, "fuel")?),
        "cash" => Fuel::CashCentsPerDth(qty(m, "fuel")?),
        _ => return None,
    };
    let tracker = match &m["tracker"] {
        J::Null => None,
        v => Some(token(v)?.into()),
    };
    let determinant = match &m["determinant"] {
        J::Null => None,
        j => {
            let d = fields(
                j,
                &[
                    "system",
                    "shipper",
                    "agreement",
                    "month",
                    "point",
                    "share",
                    "vintage",
                ],
            )?;
            let share = qty(d, "share")?;
            if !share.is_positive() || cmp_rational(share, Q::ONE).is_gt() {
                return None;
            }
            let selected = match &d["vintage"] {
                J::Null => false,
                J::String(v) if v == "at_receipt" => true,
                _ => return None,
            };
            Some((scope(d)?, share, selected))
        }
    };
    let mut chronology = ChargeabilityChronology::new();
    let t = fields(
        &m["tariff"],
        &[
            "filing",
            "vintage",
            "rule",
            "order",
            "docket",
            "notice",
            "effective",
            "status",
            "usd_mantissa",
            "scale",
            "anchor",
            "sequence",
        ],
    )?;
    let anchor = id(t, "anchor")?;
    let seq = num(t, "sequence")?;
    let (status, refund_scope, retroactivity) = status(t)?;
    let effective = day(t, "effective")?;
    chronology
        .append(ChargeabilityEvent {
            event_id: id(t, "order")?,
            system_id: s.system.clone(),
            agreement_id: s.agreement.clone(),
            rate_schedule: s.agreement.clone(),
            charge_code: "USAGE".into(),
            filing_ref: id(t, "filing")?,
            filing_vintage: num(t, "vintage")?,
            docket: id(t, "docket")?,
            governing_rule_and_edition: id(t, "rule")?,
            evidence_anchor: anchor.clone(),
            anchor_seq: seq,
            date_basis: "gas_day_cct".into(),
            route: OperativeRoute::NgaSection4Notice,
            notice_date: day(t, "notice")?,
            proposed_effective_date: effective,
            authorization_date: Some(effective),
            actual_effective_start: Some(effective),
            actual_effective_end: None,
            status,
            stay: None,
            suspension: None,
            supersedes_event_id: None,
            precedence_rank: 1,
            rate_minor_units: num(t, "usd_mantissa")?,
            rate_scale: num(t, "scale")?,
            rate_unit: "Dth".into(),
            currency: "USD".into(),
            refund_scope,
            retroactivity,
            authority_resolved: true,
        })
        .ok()?;
    let refund = match &m["refund_illustration"] {
        J::Null => None,
        j => Some(refund(j)?),
    };
    let mut terms = Terms {
        scope: s,
        first: day(m, "first")?,
        last: day(m, "last")?,
        mdq: qty(m, "mdq")?,
        reservation,
        fuel,
        lauf: qty(m, "lauf")?,
        surcharge_cents_per_dth: qty(m, "surcharge_cents")?,
        overrun_cents_per_dth: Q::ZERO,
        release_credit: Money::new(Ccy::Usd, 0),
        service_credit: Money::new(Ccy::Usd, 0),
    };
    let service_credit = match m.get("service_credit") {
        Some(c) => Some(credits.bind(c, &mut terms)?),
        None => None,
    };
    Some(Agreement {
        terms,
        service_credit,
        boundary: id(m, "meter_system")?,
        determinant,
        tracker,
        chronology,
        anchor,
        seq,
        refund,
    })
}

pub(in crate::meters) fn read(j: Option<&J>, world: &WorldId) -> Option<Book> {
    let mut book = Book::default();
    let Some(j) = j else { return Some(book) };
    if !matches!(world, WorldId::Sim { .. }) {
        return None;
    }
    let b = fields(j, &["agreements", "trackers"])?;
    let (J::Array(agreements), J::Array(trackers)) = (&b["agreements"], &b["trackers"]) else {
        return None;
    };
    if agreements.len() + trackers.len() > 512 {
        return None;
    }
    let mut shares = BTreeMap::new();
    let mut credits = Credits::default();
    for row in agreements {
        let a = agreement(row, &mut credits)?;
        let s = &a.terms.scope;
        let period = row.get("month")?.as_str()?.to_owned();
        if let Some((d, share, _)) = &a.determinant
            && d == s
        {
            let total = shares
                .entry((period.clone(), s.point.clone()))
                .or_insert(Q::ZERO);
            *total = total.checked_add(*share).ok()?;
            if cmp_rational(*total, Q::ONE).is_gt() {
                return None;
            }
        }
        if book
            .agreements
            .insert((s.agreement.clone(), period), a)
            .is_some()
        {
            return None;
        }
    }
    for row in trackers {
        let m = fields(
            row,
            &[
                "trk",
                "system",
                "clause",
                "period",
                "opening",
                "forecast_cost",
                "forecast_basis",
                "actual_cost",
                "actual_basis",
                "settled",
                "floor",
                "cap",
                "filed",
                "due",
                "evaluated",
            ],
        )?;
        let period = id(m, "period")?;
        let trk = id(m, "trk")?;
        if trk.strip_prefix("trk_")?.is_empty() {
            return None;
        }
        let terms = Tracker {
            period: production_month(&period).ok()?.month(),
            opening: qty(m, "opening")?,
            forecast_cost: qty(m, "forecast_cost")?,
            forecast_basis: qty(m, "forecast_basis")?,
            actual_cost: qty(m, "actual_cost")?,
            actual_basis: qty(m, "actual_basis")?,
            separately_settled: qty(m, "settled")?,
            floor: qty(m, "floor")?,
            cap: qty(m, "cap")?,
            filed: qty(m, "filed")?,
            due: day(m, "due")?,
            evaluated: day(m, "evaluated")?,
        };
        let t = Track {
            system: id(m, "system")?,
            clause: id(m, "clause")?,
            terms,
        };
        if book.trackers.insert((trk, period), t).is_some() {
            return None;
        }
    }
    Some(book)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_contracts_share_one_firm_shortfall() {
        let event =
            include_bytes!("../../../../../fixtures/formats/allocation/v1/curt_event_001.bin");
        let sch = include_bytes!("../../../../../fixtures/formats/allocation/v2/sch_curt_2.bin");
        let mut a = wire::decode_allocation(include_bytes!(
            "../../../../../fixtures/formats/allocation/v1/alc_curt_covered.bin"
        ))
        .unwrap();
        let mut c = wire::decode_service_credit_citation(include_bytes!(
            "../../../../../fixtures/formats/allocation/v1/bil_curt_credit_1.bin"
        ))
        .unwrap();
        let month = fpline_time::Month::new(2025, 2).unwrap();
        let mut t = Terms {
            scope: BillingScope {
                system: "SYS-GAS-1".into(),
                shipper: "SHP-ALPHA".into(),
                agreement: "sa_A".into(),
                point: "PT-100".into(),
                month,
            },
            first: month.start(),
            last: month.end_inclusive(),
            mdq: Q::from_integer(100),
            reservation: Reservation::Daily(Q::from_integer(40)),
            fuel: Fuel::InKind(Q::ZERO),
            lauf: Q::ZERO,
            surcharge_cents_per_dth: Q::ZERO,
            overrun_cents_per_dth: Q::ZERO,
            release_credit: Money::new(Ccy::Usd, 0),
            service_credit: Money::new(Ccy::Usd, 0),
        };
        let row = |a: &wire::Allocation, c: &wire::ServiceCreditCitation| {
            J::Object(Map::from([
                ("contract".into(), J::string(c.contract_id.as_str())),
                ("rate_cents".into(), J::string("40")),
                ("event".into(), J::string(hex::encode(event))),
                (
                    "schedules".into(),
                    J::Array(vec![J::string(hex::encode(sch))]),
                ),
                (
                    "allocation".into(),
                    J::string(hex::encode(&a.encode().unwrap())),
                ),
                (
                    "credit".into(),
                    J::string(hex::encode(&c.encode().unwrap())),
                ),
            ]))
        };
        let mut credits = Credits::default();
        let receipt = credits.bind(&row(&a, &c), &mut t).unwrap();
        assert_eq!(
            receipt.get("receipt").and_then(J::as_str),
            Some("rcpt_curt_orig_1")
        );
        assert_eq!(t.service_credit.minor(), 600);
        t.scope.agreement = "sa_B".into();
        t.scope.shipper = "SHP-BETA".into();
        c.contract_id = "CTR-FT-002".parse().unwrap();
        c.billing_id = "bil_other".parse().unwrap();
        c.allocation_id = "alc_other".parse().unwrap();
        a.id = c.allocation_id.clone();
        a.party = wire::AllocationParty::ShipperContract {
            contract_id: c.contract_id.clone(),
            shipper_id: t.scope.shipper.clone(),
        };
        c.credited_qty.mantissa = 5;
        let second = row(&a, &c);
        c.credited_qty.mantissa = 6;
        assert!(credits.bind(&row(&a, &c), &mut t).is_none());
        assert!(credits.bind(&second, &mut t).is_some());
        assert_eq!(t.service_credit.minor(), 200);
        assert!(credits.bind(&second, &mut t).is_none());
    }
}
