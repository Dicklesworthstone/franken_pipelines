//! One synthetic provision per gas month. The tariff writer owns every cent.
use super::replay::{array, cents, digest, fields, id, text};
use super::*;
use fpline_books::refund::{ExposureClaim, SubjectToRefund};
use fpline_books::transport::{Charge, RefundExposure, RefundProvision, reconcile_refunds};
use fpline_fa_bridge::{OutboxKey, Side};
use std::fmt::Write;

const MISMATCH: &str = "513 refund detail does not match shadow reserve";

#[derive(Default)]
struct Amounts {
    principal: i128,
    interest: i128,
    total: i128,
}

impl Amounts {
    fn add(&mut self, row: &J) -> Checked<()> {
        let amount = |field| cents(row.get(field).ok_or(MISMATCH)?).map(|n| n.minor());
        let principal = amount("principal_cents")?;
        let interest = amount("interest_cents")?;
        let total = amount("total_cents")?;
        if principal <= 0 || interest < 0 || principal.checked_add(interest) != Some(total) {
            return Err(MISMATCH);
        }
        self.principal = self.principal.checked_add(principal).ok_or(MISMATCH)?;
        self.interest = self.interest.checked_add(interest).ok_or(MISMATCH)?;
        self.total = self.total.checked_add(total).ok_or(MISMATCH)?;
        Ok(())
    }

    fn fields(&self) -> Map {
        Map::from([
            ("principal_cents".into(), money(self.principal)),
            ("interest_cents".into(), money(self.interest)),
            ("total_cents".into(), money(self.total)),
        ])
    }
}

pub(super) struct Reserve {
    pub(super) detail: J,
    // The source of a reversal is the superseded posting, not its replacement.
    by_source: BTreeMap<String, Map>,
}

impl Reserve {
    pub(super) fn explain(&self, row: &mut Map) -> Checked<()> {
        let key = text(row.get("source_key").ok_or(MISMATCH)?)?;
        let party = text(row.get("party").ok_or(MISMATCH)?)?;
        let amounts = self
            .by_source
            .get(key)
            .and_then(|m| m.get(party))
            .ok_or(MISMATCH)?;
        row.insert("refund_components".into(), amounts.clone());
        Ok(())
    }
}

/// Called after basis::trial has proved gross turnover, reversal pairs and
/// the active slot set. Check every original, even those later reversed.
pub(super) fn reconcile(
    paper: &Workpaper,
    receipts: &[J],
    fold: &ShadowFold,
    trial: &basis::Trial,
    approved: Option<&RefundQuote>,
) -> Checked<Option<Reserve>> {
    if paper.book.id != "bk_gas" {
        return Ok(None);
    }
    let mut legs = BTreeMap::new();
    for line in &fold.register {
        if line.reversed || !matches!(line.account.as_str(), "496" | "229") {
            continue;
        }
        let party = line.dimensions.get("party").ok_or(MISMATCH)?;
        let account = line.account.as_str();
        if !matches!(
            (account, line.side),
            ("496", Side::Debit) | ("229", Side::Credit)
        ) || legs
            .insert((line.log_index, party.as_str(), account), line.minor)
            .is_some()
        {
            return Err(MISMATCH);
        }
    }
    let through = paper.period.end_inclusive().to_string();
    let mut by_source = BTreeMap::new();
    let mut latest = None;
    let mut previous = None;
    for (i, receipt) in receipts.iter().enumerate() {
        let key = text(receipt.get("key").ok_or(MISMATCH)?)?;
        let slot = OutboxKey::parse(key).map_err(|_| MISMATCH)?;
        if slot.slot_kind() != "close-refund" {
            continue;
        }
        if text(receipt.get("effective_date").ok_or(MISMATCH)?)? != through {
            return Err(MISMATCH);
        }
        let mut total = Amounts::default();
        let mut parties = BTreeMap::<&str, (Amounts, Map)>::new();
        let document = receipt.get("refund_provision");
        if let Some(doc) = document {
            let Some(J::Object(items)) = doc.get("items") else {
                return Err(MISMATCH);
            };
            if items.is_empty() || receipt.get("withdraws").is_some() {
                return Err(MISMATCH);
            }
            for (agreement, item) in items {
                let shipper = text(item.get("shipper").ok_or(MISMATCH)?)?;
                if text(item.get("through").ok_or(MISMATCH)?)? != through {
                    return Err(MISMATCH);
                }
                let (amounts, bills) = parties.entry(shipper).or_default();
                amounts.add(item)?;
                bills.insert(agreement.clone(), item.clone());
                total.add(item)?;
            }
            previous = Some(key);
        } else {
            let prior = previous.take().ok_or(MISMATCH)?;
            if receipt.get("withdraws").and_then(J::as_str) != Some(prior) {
                return Err(MISMATCH);
            }
        }
        let mut split = Map::new();
        for (party, (amounts, bills)) in parties {
            for account in ["496", "229"] {
                if legs.remove(&(i, party, account)) != Some(amounts.total) {
                    return Err(MISMATCH);
                }
            }
            let mut row = amounts.fields();
            row.insert("agreements".into(), J::Object(bills));
            split.insert(party.into(), J::Object(row));
        }
        if cents(receipt.get("amount_cents").ok_or(MISMATCH)?)?.minor() != total.total {
            return Err(MISMATCH);
        }
        by_source.insert(key.to_owned(), split);
        latest = Some((key, receipt, document, total));
    }
    if !legs.is_empty() {
        return Err(MISMATCH);
    }
    let Some((key, receipt, document, total)) = latest else {
        return if approved.is_none() {
            Ok(None)
        } else {
            Err(MISMATCH)
        };
    };
    if document != approved.map(|q| &q.document)
        || fold.active_keys.contains(key) != document.is_some()
        || trial.movements.get("229").map(|v| v.minor()) != Some(-total.total)
        || trial.movements.get("496").map(|v| v.minor()) != Some(total.total)
    {
        return Err(MISMATCH);
    }
    let mut detail = total.fields();
    detail.extend([
        (
            "state".into(),
            J::string(if document.is_some() {
                "accrued"
            } else {
                "withdrawn"
            }),
        ),
        ("through".into(), J::string(through)),
        ("key".into(), J::string(key)),
        (
            "workpaper_digest".into(),
            receipt.get("workpaper_digest").ok_or(MISMATCH)?.clone(),
        ),
        (
            "by_shipper".into(),
            J::Object(by_source.get(key).ok_or(MISMATCH)?.clone()),
        ),
    ]);
    Ok(Some(Reserve {
        detail: J::Object(detail),
        by_source,
    }))
}

pub(crate) fn describe(value: &J) -> Option<String> {
    fn split(row: &J) -> Option<String> {
        let principal = row.get("principal_cents")?.as_str()?;
        let interest = row.get("interest_cents")?.as_str()?;
        let total = row.get("total_cents")?.as_str()?;
        Some(format!(
            "{principal} principal + {interest} interest = {total} USD cents"
        ))
    }
    let state = value.get("state")?.as_str()?;
    let through = value.get("through")?.as_str()?;
    let mut summary = format!(
        "\nRefund reserve {state} through {through} · {}",
        split(value)?
    );
    let J::Object(parties) = value.get("by_shipper")? else {
        return None;
    };
    for (party, row) in parties {
        let J::Object(items) = row.get("agreements")? else {
            return None;
        };
        let names = items
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        write!(summary, "\n  {party} ({names}) · {}", split(row)?).ok()?;
    }
    Some(summary)
}

fn claim_row(claim: &ExposureClaim) -> J {
    let subject = claim.subject();
    obj([
        ("agreement", J::string(&subject.agreement)),
        ("shipper", J::string(&subject.shipper)),
        ("filing", J::string(&subject.filing)),
        ("bill", J::string(subject.bill.as_str())),
        ("bill_root", J::string(claim.metadata().vintage())),
        (
            "uncertainty",
            J::Array(
                claim
                    .uncertainty()
                    .iter()
                    .map(|u| J::string(u.code()))
                    .collect(),
            ),
        ),
    ])
}

/// Use the original, owner-checked preparations even for an incomplete
/// settlement. Neither the illustrative date nor its cents are inputs here.
pub(crate) fn open_exposures(
    world: &WorldId,
    system: &str,
    period: &str,
    input: Digest,
    originals: &[(&Map, String)],
) -> Checked<Option<J>> {
    let day =
        fpline_fa_bridge::parse_civil_date_strict(&format!("{period}-01")).map_err(|_| MISMATCH)?;
    let month = fpline_time::Month::new(day.year(), day.month()).map_err(|_| MISMATCH)?;
    let mut claims = BTreeMap::new();
    for (bill, through) in originals {
        let get = |key: &str| bill.get(key).ok_or(MISMATCH);
        if *through != month.end_inclusive().to_string()
            || text(get("production_month")?)? != format!("PM{month}")
            || text(get("world")?)? != world.to_string()
            || text(get("system")?)? != system
            || bill.contains_key("adjustment_of")
        {
            return Err(MISMATCH);
        }
        for filing in array(get("refund_exposures")?)? {
            let agreement = text(get("agreement")?)?;
            let filing = text(filing)?;
            let claim = SubjectToRefund {
                world: world.clone(),
                system: system.to_owned(),
                period: month,
                agreement: agreement.to_owned(),
                shipper: text(get("shipper")?)?.to_owned(),
                filing: filing.to_owned(),
                bill: id(get("reference")?)?,
                bill_root: digest(get("cas_root")?)?,
            }
            .unresolved()
            .map_err(|_| MISMATCH)?;
            if claims
                .insert((agreement, filing), claim_row(&claim))
                .is_some()
            {
                return Err(MISMATCH);
            }
        }
    }
    Ok((!claims.is_empty()).then(|| {
        obj([
            ("world", J::string(world.to_string())),
            ("system", J::string(system)),
            ("production_month", J::string(format!("PM{month}"))),
            ("input_digest", J::string(input.to_hex())),
            ("production_amount", J::string("withheld")),
            ("payment_due", J::string("withheld")),
            ("claims", J::Array(claims.into_values().collect())),
        ])
    }))
}

pub(crate) fn describe_exposure(value: &J) -> Option<String> {
    let rows = array(value.get("claims")?).ok()?;
    if rows.is_empty()
        || value.get("production_amount")?.as_str()? != "withheld"
        || value.get("payment_due")?.as_str()? != "withheld"
    {
        return None;
    }
    let mut summary =
        String::from("\nRefund exposure · production amount and payment due date withheld");
    for row in rows {
        let reasons = array(row.get("uncertainty")?)
            .ok()?
            .iter()
            .map(J::as_str)
            .collect::<Option<Vec<_>>>()?;
        write!(
            &mut summary,
            "\n  {} · {} / {} · {}",
            row.get("filing")?.as_str()?,
            row.get("agreement")?.as_str()?,
            row.get("shipper")?.as_str()?,
            reasons.join(", ").replace('_', " ")
        )
        .ok()?;
    }
    Some(summary)
}

/// Cross-check the paired question steps against the selected billing cut.
/// A zero or withdrawn reserve never discharges the original bill.
pub(crate) fn check_exposure(value: Option<&J>, transport: &J, reserve: Option<&J>) -> Option<()> {
    let mut expected = BTreeMap::new();
    for agreement in array(transport.get("agreements")?).ok()? {
        let Some(filings) = agreement.get("refund_exposures") else {
            continue;
        };
        let name = agreement.get("agreement")?.as_str()?;
        let original = array(agreement.get("bills")?).ok()?.first()?;
        for filing in array(filings).ok()? {
            if expected
                .insert((name, filing.as_str()?), original)
                .is_some()
            {
                return None;
            }
        }
    }
    if expected.is_empty() {
        return (value.is_none() && reserve.is_none()).then_some(());
    }
    let value = value?;
    fields(
        value,
        &[
            "world",
            "system",
            "production_month",
            "input_digest",
            "production_amount",
            "payment_due",
            "claims",
        ],
    )
    .ok()?;
    for key in ["world", "system", "production_month", "input_digest"] {
        if value.get(key)? != transport.get(key)? {
            return None;
        }
    }
    digest(value.get("input_digest")?).ok()?;
    let world = WorldId::parse(value.get("world")?.as_str()?).ok()?;
    let system = value.get("system")?.as_str()?;
    let period = value
        .get("production_month")?
        .as_str()?
        .strip_prefix("PM")?;
    let day = fpline_fa_bridge::parse_civil_date_strict(&format!("{period}-01")).ok()?;
    let month = fpline_time::Month::new(day.year(), day.month()).ok()?;
    let rows = array(value.get("claims")?).ok()?;
    if rows.len() != expected.len()
        || value.get("production_amount")?.as_str()? != "withheld"
        || value.get("payment_due")?.as_str()? != "withheld"
    {
        return None;
    }
    for (row, ((agreement, filing), original)) in rows.iter().zip(expected) {
        let shipper = row.get("shipper")?.as_str()?;
        let claim = SubjectToRefund {
            world: world.clone(),
            system: system.to_owned(),
            period: month,
            agreement: agreement.to_owned(),
            shipper: shipper.to_owned(),
            filing: filing.to_owned(),
            bill: id(original.get("reference")?).ok()?,
            bill_root: digest(original.get("cas_root")?).ok()?,
        }
        .unresolved()
        .ok()?;
        if row != &claim_row(&claim) {
            return None;
        }
        if let Some(quote) = transport.get("refund_candidate") {
            let item = quote.get("items")?.get(agreement)?;
            for key in ["filing", "shipper", "bill_root"] {
                if item.get(key)? != row.get(key)? {
                    return None;
                }
            }
            if let Some(reserve) = reserve
                && reserve.get("state")?.as_str()? == "accrued"
                && reserve
                    .get("by_shipper")?
                    .get(shipper)?
                    .get("agreements")?
                    .get(agreement)?
                    != item
            {
                return None;
            }
        } else if let Some(reserve) = reserve
            && reserve.get("state")?.as_str()? != "withdrawn"
        {
            return None;
        }
    }
    Some(())
}

pub(crate) struct RefundQuote {
    pub(super) document: J,
    pub(super) provision: RefundProvision,
    // Original prepared records for the exposed agreements only. The
    // docket checked these against CAS before returning the billing cut.
    pub(super) bills: J,
}

impl RefundQuote {
    /// Read only original, scoped bill records from the retained journal.
    /// An illustration without a cutoff amount is not a zero provision.
    pub(crate) fn from_bills(charges: &[Charge], originals: &[(&Map, String)]) -> Checked<Self> {
        let mut items = Map::new();
        let mut bills = Map::new();
        let mut exposures = Vec::new();
        for (bill, through) in originals {
            let get = |name: &str| bill.get(name).ok_or("incomplete refund bill");
            let filings = array(get("refund_exposures")?)?;
            if filings.is_empty() && !bill.contains_key("refund_provision") {
                continue;
            }
            if filings.len() != 1 {
                return Err("refund needs a single identified filing per exposed bill");
            }
            let amount = bill
                .get("refund_provision")
                .ok_or("missing service-month refund amount")?;
            let m = fields(
                amount,
                &[
                    "through",
                    "method",
                    "principal_cents",
                    "interest_cents",
                    "total_cents",
                ],
            )?;
            if text(&m["through"])? != through
                || text(&m["method"])? != "synthetic_act_365_inclusive"
            {
                return Err("wrong refund cutoff or method");
            }
            let exposure = RefundExposure {
                agreement: id(get("agreement")?)?,
                shipper: id(get("shipper")?)?,
                principal: cents(&m["principal_cents"])?,
                interest: cents(&m["interest_cents"])?,
                total: cents(&m["total_cents"])?,
            };
            let mut item = m.clone();
            item.extend([
                ("shipper".into(), J::string(exposure.shipper.to_string())),
                (
                    "bill_root".into(),
                    J::string(digest(get("cas_root")?)?.to_hex()),
                ),
                ("filing".into(), J::string(text(&filings[0])?)),
            ]);
            if items
                .insert(exposure.agreement.to_string(), J::Object(item))
                .is_some()
            {
                return Err("duplicate refund agreement");
            }
            // cas_root was added after the write. Keep the exact object
            // committed by the root already present in settlement_inputs.
            let mut original = (**bill).clone();
            original.remove("cas_root");
            bills.insert(exposure.agreement.to_string(), J::Object(original));
            exposures.push(exposure);
        }
        if exposures.is_empty() {
            return Err("no subject-to-refund bill");
        }
        let provision = reconcile_refunds(charges, &exposures).map_err(|err| match err {
            fpline_books::Error::EntryBudgetExceeded => "516 EntryBudgetExceeded",
            _ => "refund amounts do not reconcile to bills",
        })?;
        let document = obj([
            ("items", J::Object(items)),
            ("debit_citation", J::string("18 CFR Part 201 Account 496")),
            ("credit_citation", J::string("18 CFR Part 201 Account 229")),
        ]);
        Ok(Self {
            document,
            provision,
            bills: J::Object(bills),
        })
    }

    pub(super) fn approve(
        quote: Checked<Self>,
        requested: Option<&J>,
        previously_approved: bool,
    ) -> Checked<Option<Self>> {
        let Some(value) = requested else {
            return if previously_approved {
                Err("cannot discard approved refund provision")
            } else {
                Ok(None)
            };
        };
        if value.get("withdraw") == Some(&J::Bool(true)) {
            fields(value, &["withdraw"])?;
            if !previously_approved || quote.is_ok() {
                return Err("refund withdrawal requires a superseded basis");
            }
            return Ok(None);
        }
        // Exact equality also rejects extra items and unknown fields. The
        // workpaper binds the entire document to the same cut as collections.
        let quote = quote?;
        if value != &quote.document {
            return Err("refund approval differs from retained bills");
        }
        Ok(Some(quote))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_claim::ScopeId;
    use fpline_fa_bridge::{ChartOfAccounts, OutboxLog, ShadowExecutor};
    use fpline_formats::outbox::UsdTransfer;
    use fpline_money::UsdMoney;
    use fpline_time::Month;

    #[test]
    fn bdf_106_each_independent_case_is_required_at_the_same_cut() {
        use fpline_books::refund::{
            OrderReview, TriggerCase,
            Uncertainty::{self, *},
        };
        use fpline_claim::{
            LegalFactRef, QueryCut, RefundProductionPrerequisites, RefundQualificationEvidence,
            RefundQualificationRole::{
                Calendar as CalendarRole, GoverningOrder as OrderRole, IndependentOracle,
            },
        };
        use fpline_core::RuntimeId;
        use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
        use fpline_units::Source;
        use std::collections::BTreeSet;

        let name = |s: &str| ScopeId::parse(s).unwrap();
        let date = |m, d| CivilDate::new(2027, m, d).unwrap();
        let at = |m, d| Instant::from_utc(date(m, d), 0, 0, 0).unwrap();
        let bill = SubjectToRefund {
            world: WorldId::parse("shp.books").unwrap(),
            system: "SYS-A".into(),
            period: Month::new(2027, 3).unwrap(),
            agreement: "sa_A".into(),
            shipper: "ship_one".into(),
            filing: "TRF-FT-1".into(),
            bill: name(&format!("bil_{}", hash(b"original bill").to_hex())),
            bill_root: hash(b"retained bill"),
        };
        let anchor = RuntimeId::parse("anc_refund").unwrap();
        let cut = QueryCut::new(anchor.clone(), 9, at(4, 2)).unwrap();
        let later = QueryCut::new(anchor, 10, at(4, 3)).unwrap();
        let order = LegalFactRef::new(RuntimeId::parse("lf_refund").unwrap()).unwrap();
        let evidence = |role, label: &str| RefundQualificationEvidence {
            source: Source::new("BD-142 synthetic case", hash(label.as_bytes())).unwrap(),
            role,
            reviewed_by: name(label),
            qualification_receipt: hash(format!("review {label}").as_bytes()),
            world: bill.world.clone(),
            order: order.clone(),
            convention: name("order-count"),
            calendar: name("case-calendar"),
            domain: TimeInterval::new(at(3, 1), at(4, 2)).unwrap(),
            cut: cut.clone(),
            available: AvailabilityTime::at(at(4, 1)),
            admitted_sequence: 9,
        };
        let full = OrderReview {
            applies_to: bill.clone(),
            prerequisites: RefundProductionPrerequisites {
                order: order.clone(),
                convention: name("order-count"),
                calendar: name("case-calendar"),
                dated_governing_order: Some(evidence(OrderRole, "order")),
                independent_oracle: Some(evidence(IndependentOracle, "day-count")),
                qualified_calendar: Some(evidence(CalendarRole, "calendar")),
            },
            payment_trigger: name("notice"),
            trigger_case: Some(TriggerCase {
                trigger: name("notice"),
                evidence: evidence(IndependentOracle, "payment"),
            }),
        };
        let assess = |r: &OrderReview, expected: &[Uncertainty]| {
            let claim = bill.review(&cut, date(4, 1), r).unwrap();
            assert_eq!(claim.subject(), &bill);
            assert_eq!(claim.review_cut(), Some(&(cut.clone(), date(4, 1))));
            let mut gaps = BTreeSet::from([SyntheticConvention]);
            gaps.extend(expected.iter().copied());
            assert_eq!(claim.uncertainty(), &gaps);
            claim
        };
        let all = [GoverningOrder, DayCount, PaymentTrigger, Calendar];
        let mut missing = full.clone();
        missing.prerequisites.dated_governing_order = None;
        let earlier = assess(&missing, &all);
        for mutation in 0..11 {
            let mut other = full.clone();
            let proof = other.prerequisites.dated_governing_order.as_mut().unwrap();
            match mutation {
                0 => other.applies_to.shipper = "ship_two".into(),
                1 => other.applies_to.filing = "TRF-FT-2".into(),
                2 => other.applies_to.bill_root = hash(b"replacement"),
                3 => other.applies_to.period = Month::new(2027, 4).unwrap(),
                4 => proof.world = WorldId::parse("shp.other").unwrap(),
                5 => proof.domain = TimeInterval::new(at(3, 1), at(4, 1)).unwrap(),
                6 => proof.available = AvailabilityTime::at(at(4, 3)),
                7 => proof.admitted_sequence = 10,
                8 => proof.cut = later.clone(),
                9 => proof.role = IndependentOracle,
                _ => {
                    proof.order = LegalFactRef::new(RuntimeId::parse("lf_other").unwrap()).unwrap()
                }
            }
            assess(&other, &all);
        }
        let mut day = full.clone();
        day.prerequisites.independent_oracle = None;
        assess(&day, &[DayCount]);
        day.prerequisites.independent_oracle = Some(evidence(IndependentOracle, "order"));
        assess(&day, &[DayCount]);

        let mut payment = full.clone();
        payment.trigger_case = None;
        assess(&payment, &[PaymentTrigger]);
        payment.trigger_case = Some(TriggerCase {
            trigger: name("notice"),
            evidence: evidence(IndependentOracle, "day-count"),
        });
        assess(&payment, &[PaymentTrigger]);
        payment = full.clone();
        payment.payment_trigger = name("different-event");
        assess(&payment, &[PaymentTrigger]);
        payment = full.clone();
        payment
            .trigger_case
            .as_mut()
            .unwrap()
            .evidence
            .admitted_sequence = 0;
        assess(&payment, &[PaymentTrigger]);

        let mut calendar = full.clone();
        calendar.prerequisites.qualified_calendar = None;
        assess(&calendar, &[Calendar]);
        calendar.prerequisites.qualified_calendar = Some(evidence(CalendarRole, "order"));
        assess(&calendar, &[Calendar]);
        calendar
            .prerequisites
            .qualified_calendar
            .as_mut()
            .unwrap()
            .calendar = name("other");
        assess(&calendar, &[Calendar]);

        // Even complete evidence cannot elevate the illustrative method.
        let complete = assess(&full, &[]);
        assert_eq!(complete.metadata().uncertainty(), "synthetic_convention");
        assert_eq!(earlier, assess(&missing, &all));
        assert_eq!(
            bill.review(&later, date(4, 1), &full)
                .unwrap()
                .uncertainty(),
            earlier.uncertainty()
        );
        assert_eq!(
            bill.review(&cut, date(3, 30), &full).unwrap().uncertainty(),
            earlier.uncertainty()
        );
    }

    #[test]
    fn balanced_party_substitution_fails_even_in_a_superseded_vintage() {
        let secret = hash(b"refund reserve test").to_hex();
        let mut log = OutboxLog::new(&secret)
            .unwrap()
            .with_compat_version("fpline.books-replay/1");
        let mut paper = Workpaper {
            locator: ScopeId::parse("wkp_refund").unwrap(),
            policy: ScopeId::parse("pol_refund").unwrap(),
            approval: ScopeId::parse("approval_refund").unwrap(),
            ledger: hash(b"march ledger"),
            period: Month::new(2027, 3).unwrap(),
            book: books()
                .unwrap()
                .into_iter()
                .find(|b| b.id == "bk_gas")
                .unwrap(),
            source_digest: hash(b"approved first"),
            generation: 0,
            replaces: None,
        };
        let through = paper.period.end_inclusive().to_string();
        let mut receipts = Vec::new();
        let mut prior = None;
        let mut quotes = Vec::new();
        // Two agreements for one party. A third agreement transfers to
        // the other shipper on correction without changing the grand total.
        for generation in 0..2 {
            if generation == 1 {
                paper.replaces = Some(paper.source_digest);
                paper.source_digest = hash(b"approved second");
                paper.locator = ScopeId::parse("wkp_reassigned").unwrap();
                paper.approval = ScopeId::parse("approval_reassigned").unwrap();
                paper.generation = 1;
            }
            let mut charges = Vec::new();
            let mut bills = Vec::new();
            let changed = if generation == 0 {
                "ship_one"
            } else {
                "ship_two"
            };
            for (agreement, shipper, principal, interest) in [
                ("sa_A", "ship_one", 400, 5),
                ("sa_B", changed, 200, 3),
                ("sa_C", "ship_two", 100, 0),
            ] {
                charges.push(Charge {
                    agreement: ScopeId::parse(agreement).unwrap(),
                    firm: UsdMoney::new(1000),
                    usage: UsdMoney::new(0),
                    revenue: UsdMoney::new(1000),
                });
                let amount = obj([
                    ("through", J::string(&through)),
                    ("method", J::string("synthetic_act_365_inclusive")),
                    ("principal_cents", money(principal)),
                    ("interest_cents", money(interest)),
                    ("total_cents", money(principal + interest)),
                ]);
                bills.push(Map::from([
                    ("agreement".into(), J::string(agreement)),
                    ("shipper".into(), J::string(shipper)),
                    ("refund_provision".into(), amount),
                    (
                        "refund_exposures".into(),
                        J::Array(vec![J::string("TRF-FT-1")]),
                    ),
                    (
                        "cas_root".into(),
                        J::string(hash(format!("{agreement}/{shipper}").as_bytes()).to_hex()),
                    ),
                ]));
            }
            let originals = bills
                .iter()
                .map(|m| (m, through.clone()))
                .collect::<Vec<_>>();
            let quote = RefundQuote::from_bills(&charges, &originals).unwrap();
            let transfer = UsdTransfer {
                key: format!(
                    "fpline1:sho.deplocal.1:fa.close-refund:{}:{}.{}:PM{}:g{generation}",
                    paper.book.id, paper.book.entity, paper.book.system, paper.period
                ),
                effective_date: through.clone(),
                locator: paper.locator.to_string(),
                workpaper: paper.source_digest,
                ledger_vintage: paper.ledger,
                approval: paper.approval.to_string(),
                policy: paper.policy.to_string(),
                predecessor: log.head_digest().to_owned(),
                supersedes: prior,
                debit: "496".into(),
                credit: "229".into(),
                debit_citation: "18 CFR Part 201 Account 496".into(),
                credit_citation: "18 CFR Part 201 Account 229".into(),
                cents: 708,
            };
            let detail = Map::from([("refund_provision".into(), quote.document.clone())]);
            let (key, receipt) = replay::append(
                &mut log,
                &secret,
                transfer,
                detail,
                Some(&quote.provision.by_shipper),
            )
            .unwrap();
            prior = Some(key);
            receipts.push(receipt);
            quotes.push(quote);
        }
        let chart = ChartOfAccounts::from_toml(include_str!(
            "../../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap();
        let mut fold = ShadowExecutor::new(&chart, BTreeMap::new())
            .fold(log.documents(), &secret)
            .unwrap();
        let trial = basis::trial(&paper, &fold, &receipts).unwrap();
        let reserve = reconcile(&paper, &receipts, &fold, &trial, quotes.last())
            .unwrap()
            .unwrap();
        let current = reserve
            .detail
            .get("by_shipper")
            .unwrap()
            .get("ship_two")
            .unwrap();
        assert_eq!(current.get("principal_cents"), Some(&money(300)));
        assert_eq!(current.get("interest_cents"), Some(&money(3)));
        assert_eq!(reserve.detail.get("total_cents"), Some(&money(708)));
        assert!(reconcile(&paper, &receipts, &fold, &trial, quotes.first()).is_err());
        let history = &reserve.by_source[&fold.applied_keys[0]];
        assert_eq!(history["ship_one"].get("total_cents"), Some(&money(608)));
        // Swap both sides of the old posting AND its matching reversal.
        // Even the gross trial balance and current per-party nets survive.
        for line in &mut fold.register {
            if line.log_index == 0 || line.reversed {
                let party = line.dimensions.get_mut("party").unwrap();
                *party = if party == "ship_one" {
                    "ship_two"
                } else {
                    "ship_one"
                }
                .into();
            }
        }
        let altered = basis::trial(&paper, &fold, &receipts).unwrap();
        assert_eq!(altered, trial);
        assert_eq!(
            reconcile(&paper, &receipts, &fold, &altered, quotes.last()).err(),
            Some(MISMATCH)
        );
    }

    #[test]
    fn components_must_be_nonnegative_and_exact_to_the_cent() {
        for (p, i, t) in [(3, 1, 3), (3, -1, 2), (0, 2, 2), (i128::MAX, 1, 0)] {
            let row = obj([
                ("principal_cents", money(p)),
                ("interest_cents", money(i)),
                ("total_cents", money(t)),
            ]);
            assert_eq!(Amounts::default().add(&row), Err(MISMATCH));
        }
    }
}
