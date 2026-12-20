//! Approved gas work orders, time records and monthly property tax charges.
//! Rows are evidence for a bounded summary. Balances come only from the fold.
use super::replay::{append_summary, array, cents, digest, fields, id, number, text};
use super::*;
use fpline_books::accruals::{property_tax, wages};
use fpline_claim::ScopeId;
use fpline_envelope::json;
use fpline_fa_bridge::{
    OutboxKey, OutboxLog, PostingLine, Side, WorkflowIntent, compile_workflow_intent,
    parse_civil_date_strict,
};
use fpline_formats::outbox::UsdSummary;
use fpline_ledger::MmrAccumulator;
use fpline_money::UsdMoney;
use fpline_time::{CivilDate, Month};
use std::fmt::Write;

const TAX: &str = "close-advalorem";
const OPERATIONS: [&str; 3] = ["om-transmission", "om-ag", "payroll-accrual"];
const BUDGET: &str = "516 EntryBudgetExceeded";
const MISMATCH: &str = "513 operating detail does not match register";

// Each source is one monthly line, including for an annual assessment.
// A revision can carry unchanged records, but a changed record needs fresh
// evidence. Scope spans the whole replay, including superseded vintages.
#[derive(Default)]
pub(super) struct Sources {
    periods: BTreeMap<ScopeId, Month>,
    evidence: BTreeMap<Digest, Digest>,
}

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
struct Leg {
    account: String,
    center: String,
    party: String,
}
#[derive(Default)]
struct Summary {
    total: i128,
    legs: BTreeMap<Leg, i128>, // signed, debit positive
    leaves: BTreeMap<Leg, BTreeMap<ScopeId, Digest>>,
}
type Register = BTreeMap<(String, bool), BTreeMap<Leg, i128>>;

// One posted credit can cover several invoice deadlines. Keep the split
// only for the current approval, separate from the gross reversal history.
#[derive(Default)]
struct Due {
    cents: i128,
    items: Vec<String>,
}
type Dues = BTreeMap<(CivilDate, Leg, &'static str), Due>;

#[derive(Eq, PartialEq)]
struct Assessment {
    party: ScopeId,
    center: ScopeId,
    annual: UsdMoney,
}

pub(super) struct Costs {
    pub(super) stations: Option<station::Evidence>,
    pub(super) detail: J,
    pub(super) income: UsdMoney,
    pub(super) operating_income: UsdMoney,
    keys: BTreeMap<&'static str, String>,
    assessments: BTreeMap<ScopeId, Assessment>,
    items: BTreeMap<ScopeId, Digest>,
    expected: Register,
    dues: Dues,
}

#[derive(Default)]
struct Schedule {
    slots: BTreeMap<&'static str, Summary>,
    items: BTreeMap<ScopeId, Digest>,
    assessments: BTreeMap<ScopeId, Assessment>,
    minutes: BTreeMap<(ScopeId, CivilDate), u16>,
    dues: Dues,
    detail: Map,
}

fn checked_sum(a: i128, b: i128) -> Checked<i128> {
    a.checked_add(b).ok_or("operating accrual overflow")
}

impl Schedule {
    fn read(
        items: &[J],
        station_items: Option<&[J]>,
        period: Month,
        sources: &mut Sources,
        prior: Option<&Costs>,
    ) -> Checked<Self> {
        if items.len() + station_items.map_or(0, <[J]>::len) > 128 {
            return Err(BUDGET);
        }
        let mut schedule = Self::default();
        for item in items {
            if station_items.is_some()
                && !matches!(
                    item.get("document")
                        .and_then(|d| d.get("kind"))
                        .and_then(J::as_str),
                    Some("professional_services" | "admin_payroll" | "ad_valorem")
                )
            {
                return Err("duplicate station expense source");
            }
            schedule.add(item, false, period, sources, prior)?;
        }
        for item in station_items.unwrap_or_default() {
            schedule.add(item, true, period, sources, prior)?;
        }
        Ok(schedule)
    }

    fn add(
        &mut self,
        value: &J,
        derived: bool,
        period: Month,
        sources: &mut Sources,
        prior: Option<&Costs>,
    ) -> Checked<()> {
        let input = fields(value, &["document", "digest"])?;
        let doc = &input["document"];
        let leaf = digest(&input["digest"])?;
        if hash(&json::encode(doc).map_err(|_| "invalid operating document")?) != leaf {
            return Err("operating document digest mismatch");
        }
        let mut names = vec![
            "id",
            "kind",
            "party",
            "cost_center",
            "source_digest",
            "date",
            "due",
        ];
        let kind = text(doc.get("kind").ok_or("missing operating kind")?)?;
        let (slot, debit, credit) = match kind {
            "station_gas" | "station_power" if derived => {
                names.push("invoice_cents");
                (
                    "om-transmission",
                    if kind == "station_gas" { "854" } else { "855" },
                    "232",
                )
            }
            "compressor_maintenance" | "professional_services" => {
                names.push("invoice_cents");
                if kind == "compressor_maintenance" {
                    ("om-transmission", "864", "232")
                } else {
                    ("om-ag", "923", "232")
                }
            }
            "compressor_payroll" | "admin_payroll" => {
                names.extend(["hourly_cents", "minutes"]);
                (
                    "payroll-accrual",
                    if kind == "admin_payroll" {
                        "920"
                    } else {
                        "853"
                    },
                    "242",
                )
            }
            "ad_valorem" => {
                names.extend(["assessment", "annual_net_levy_cents"]);
                (TAX, "408.1", "236")
            }
            _ => return Err("unsupported operating kind"),
        };
        let r = fields(doc, &names)?;
        let item = id(&r["id"])?;
        let source = digest(&r["source_digest"])?;
        let party = id(&r["party"])?;
        let center = id(&r["cost_center"])?;
        let date =
            parse_civil_date_strict(text(&r["date"])?).map_err(|_| "invalid operating date")?;
        let due =
            parse_civil_date_strict(text(&r["due"])?).map_err(|_| "invalid operating due date")?;
        let end = period.end_inclusive();
        if date.year() != period.year()
            || date.month() != period.month()
            || due <= end
            || due.unix_days() - end.unix_days() > 365
        {
            return Err("operating date outside current unpaid scope");
        }
        if self.items.insert(item.clone(), leaf).is_some()
            || sources
                .periods
                .insert(item.clone(), period)
                .is_some_and(|old| old != period)
        {
            return Err("duplicate operating item");
        }
        if let Some(old) = sources.evidence.insert(source, leaf) {
            if old != leaf || prior.and_then(|p| p.items.get(&item)) != Some(&leaf) {
                return Err("reused operating evidence");
            }
        }

        let amount = match slot {
            "payroll-accrual" => {
                let minutes = number(&r["minutes"])?;
                let daily = self.minutes.entry((party.clone(), date)).or_default();
                *daily = daily
                    .checked_add(minutes)
                    .filter(|n| *n <= 1440)
                    .ok_or("excess daily payroll minutes")?;
                wages(cents(&r["hourly_cents"])?, minutes)
                    .map_err(|_| "invalid payroll measurement")?
            }
            TAX => {
                let annual = cents(&r["annual_net_levy_cents"])?;
                let assessment = Assessment {
                    party: party.clone(),
                    center: center.clone(),
                    annual,
                };
                if date != end
                    || self
                        .assessments
                        .insert(id(&r["assessment"])?, assessment)
                        .is_some()
                {
                    return Err("invalid monthly property assessment");
                }
                property_tax(annual, period).map_err(|_| "invalid property tax measurement")?
            }
            _ => cents(&r["invoice_cents"])?,
        }
        .minor();
        if amount <= 0 {
            return Err("nonpositive operating charge");
        }
        let summary = self.slots.entry(slot).or_default();
        summary.total = checked_sum(summary.total, amount)?;
        for (account, signed) in [(debit, amount), (credit, -amount)] {
            let leg = Leg {
                account: account.into(),
                party: party.to_string(),
                center: center.to_string(),
            };
            let total = summary.legs.entry(leg.clone()).or_default();
            *total = checked_sum(*total, signed)?;
            if signed < 0 {
                let group = self.dues.entry((due, leg.clone(), slot)).or_default();
                group.cents = checked_sum(group.cents, amount)?;
                group.items.push(item.to_string());
            }
            summary
                .leaves
                .entry(leg)
                .or_default()
                .insert(item.clone(), leaf);
        }
        self.detail.insert(
            item.to_string(),
            obj([
                ("document", doc.clone()),
                ("digest", J::string(leaf.to_hex())),
                ("slot", J::string(slot)),
                ("amount_cents", money(amount)),
                ("debit", J::string(debit)),
                ("credit", J::string(credit)),
            ]),
        );
        Ok(())
    }
}

impl Summary {
    fn posting(&self, entity: &str, slot: &str) -> Checked<(fpline_fa_bridge::PostEntry, Map)> {
        if self.legs.len() > 32 {
            return Err(BUDGET);
        }
        let mut lines = Vec::new();
        let mut detail = Vec::new();
        for (leg, signed) in &self.legs {
            let side = if *signed > 0 {
                Side::Debit
            } else {
                Side::Credit
            };
            let amount = signed.checked_abs().ok_or("operating accrual overflow")?;
            let mut mmr = MmrAccumulator::new();
            let items = self.leaves.get(leg).ok_or(MISMATCH)?;
            for leaf in items.values() {
                mmr.push(*leaf);
            }
            let root = mmr.bag_peaks().to_hex();
            let paragraph = match leg.account.as_str() {
                "923" => " A-B",
                "920" | "242" => " A",
                "408.1" => " A-C",
                "236" => " A-D",
                "864" | "853" | "854" | "855" | "232" => "",
                _ => return Err("unsupported operating account"),
            };
            let citation = format!("18 CFR Part 201 Account {}{}", leg.account, paragraph);
            lines.push(PostingLine {
                entity: entity.into(),
                account: leg.account.clone(),
                side,
                amount: UsdMoney::new(amount).as_money(),
                dimensions: BTreeMap::from([
                    ("cost_center".into(), leg.center.clone()),
                    ("party".into(), leg.party.clone()),
                ]),
                ecfr_citation: Some(citation.clone()),
                memo: Some(format!("mmr:blake3:{root}")),
            });
            detail.push(obj([
                ("account", J::string(&leg.account)),
                ("side", J::string(side.as_str())),
                ("amount_cents", money(amount)),
                ("cost_center", J::string(&leg.center)),
                ("party", J::string(&leg.party)),
                ("citation", J::string(citation)),
                ("source_root", J::string(root)),
                (
                    "items",
                    J::Array(items.keys().map(|i| J::string(i.as_str())).collect()),
                ),
            ]));
        }
        let description = format!("Approved synthetic gas {slot}");
        let workflow = if matches!(slot, "om-transmission" | "om-ag") {
            WorkflowIntent::RecordBill { description, lines }
        } else {
            WorkflowIntent::Accrue { description, lines }
        };
        let entry = compile_workflow_intent(workflow).map_err(|_| "invalid operating summary")?;
        Ok((
            entry,
            Map::from([
                ("slot".into(), J::string(slot)),
                ("legs".into(), J::Array(detail)),
            ]),
        ))
    }
}

/// Rebuild each operating entry for the selected station series. A matching
/// account balance alone cannot establish which invoices produced it.
pub(crate) fn verify_station_series(
    verified: &fpline_fa_bridge::month::Verified,
    expected: &fpline_fa_bridge::month::Expected<'_>,
    paper: &J,
    detail: &J,
) -> Checked<InventoryCut> {
    let end = verified.approvals.last().ok_or(MISMATCH)?.effective_date;
    let period = Month::new(end.year(), end.month()).map_err(|_| MISMATCH)?;
    let mut sources = Sources::default();
    let (charges, inventory) = station::replay_report(
        paper.get("station_windows").ok_or(MISMATCH)?,
        detail,
        period,
        &mut sources,
        expected,
    )?;
    verify_entries(verified, expected, paper, &charges, period, &mut sources)
        .map_err(|_| "station invoices do not match signed postings")?;
    Ok(inventory)
}

fn verify_entries(
    verified: &fpline_fa_bridge::month::Verified,
    expected: &fpline_fa_bridge::month::Expected<'_>,
    paper: &J,
    charges: &[J],
    period: Month,
    sources: &mut Sources,
) -> Checked<()> {
    let operating = paper.get("operating_accruals").ok_or(MISMATCH)?;
    let items = array(operating.get("items").ok_or(MISMATCH)?)?;
    let mut schedule = Schedule::read(items, Some(charges), period, sources, None)?;
    let controls = operating.get("controls").ok_or(MISMATCH)?;
    let binding = format!("blake3:{}", expected.workpaper);
    for doc in &verified.documents {
        let key = &doc.body.key;
        let slot = key.slot_kind();
        if (!OPERATIONS.contains(&slot) && slot != TAX)
            || !verified.fold.active_keys.contains(key.as_str())
        {
            continue;
        }
        let summary = schedule.slots.remove(slot).ok_or(MISMATCH)?;
        let (entry, _) = summary.posting(expected.entity, slot)?;
        if doc
            .body
            .workpaper
            .as_ref()
            .is_none_or(|w| w.workpaper_digest != binding)
            || doc.body.entry.as_ref() != Some(&entry)
            || cents(controls.get(slot).ok_or(MISMATCH)?)?.minor() != summary.total
        {
            return Err(MISMATCH);
        }
    }
    if !schedule.slots.is_empty() {
        return Err(MISMATCH);
    }
    Ok(())
}

impl Sources {
    // The digest on a generated posting also commits to the meter vintage
    // and rounded cents. Check the original references before that derivation
    // so changing the posting cannot disguise a reused invoice or quote.
    pub(super) fn bind_station(&mut self, reference: Digest, contents: Digest) -> Checked<()> {
        if self
            .evidence
            .insert(reference, contents)
            .is_some_and(|old| old != contents)
        {
            return Err("conflicting station evidence");
        }
        Ok(())
    }

    pub(super) fn replay(
        &mut self,
        value: &J,
        p: &Workpaper,
        world: &WorldId,
        mut stations: Option<station::Evidence>,
        prior: Option<Costs>,
        log: &mut OutboxLog,
        secret: &str,
        receipts: &mut Vec<J>,
    ) -> Checked<Costs> {
        if p.book.id != "bk_gas" || (p.generation != 0) != prior.is_some() {
            return Err("operating accruals require an original gas schedule");
        }
        let doc = fields(
            value,
            &[
                "policy",
                "income_before_cents",
                "income_tax_cents",
                "controls",
                "other_tax_scope",
                "items",
            ],
        )?;
        if text(&doc["policy"])? != "pol_gas_operations_v1" {
            return Err("unsupported operating policy");
        }
        let tax = match &doc["other_tax_scope"] {
            J::Null => false,
            x if text(x)? == "ad_valorem_only" => true,
            _ => return Err("unsupported other tax scope"),
        };
        let mut slots = OPERATIONS.to_vec();
        if tax {
            slots.push(TAX);
        }
        let controls = fields(&doc["controls"], &slots)?;
        let items = array(&doc["items"])?;
        let mut schedule = Schedule::read(
            items,
            stations.as_ref().map(|s| s.documents.as_slice()),
            p.period,
            self,
            prior.as_ref(),
        )?;
        if let Some(s) = &mut stations {
            s.documents.clear();
        }
        if let Some(old) = &prior {
            if old.stations.is_some() != stations.is_some()
                || old.includes_tax() != tax
                || old
                    .items
                    .keys()
                    // A fully remeasured station window can legitimately
                    // replace a purchase with zero. Its interval must still
                    // be present. Ordinary invoices cannot disappear.
                    .any(|item| {
                        !schedule.items.contains_key(item)
                            && !old.stations.as_ref().is_some_and(|s| s.ids.contains(item))
                    })
            {
                return Err("cannot drop operating items or change tax scope");
            }
        }
        if schedule.slots.len() != slots.len() {
            return Err("incomplete or unexpected operating population");
        }
        let mut total = 0;
        for &slot in &slots {
            let amount = schedule
                .slots
                .get(slot)
                .ok_or("missing operating slot")?
                .total;
            if amount != cents(&controls[slot])?.minor() {
                return Err("513 operating control mismatch");
            }
            total = checked_sum(total, amount)?;
        }
        let before = cents(&doc["income_before_cents"])?.minor();
        let operating_income = UsdMoney::new(
            before
                .checked_sub(total)
                .ok_or("operating income overflow")?,
        );
        let provision = cents(&doc["income_tax_cents"])?;
        let income = UsdMoney::new(
            operating_income
                .minor()
                .checked_sub(provision.minor())
                .ok_or("after-tax income overflow")?,
        );
        let mut detail = obj([
            ("policy", doc["policy"].clone()),
            ("other_tax_scope", doc["other_tax_scope"].clone()),
            ("income_before_cents", money(before)),
            ("expense_cents", money(total)),
            ("operating_income_cents", money(operating_income.minor())),
            ("income_tax_cents", money(provision.minor())),
            ("income_cents", money(income.minor())),
            ("controls", doc["controls"].clone()),
            ("items", J::Object(schedule.detail)),
        ]);
        if let (Some(s), J::Object(detail)) = (&stations, &mut detail) {
            detail.insert("stations".into(), s.detail.clone());
        }
        let (mut keys, mut expected) = prior.map(|c| (c.keys, c.expected)).unwrap_or_default();
        for slot in slots {
            let summary = schedule
                .slots
                .remove(slot)
                .ok_or("missing operating slot")?;
            let (entry, mut info) = summary.posting(p.book.entity, slot)?;
            let supersedes = keys.remove(slot);
            if let Some(old) = &supersedes {
                info.insert("supersedes".into(), J::string(old));
            }
            let transfer = UsdSummary {
                key: format!(
                    "fpline1:{world}:fa.{slot}:{}:{}.{}:PM{}:g{}",
                    p.book.id, p.book.entity, p.book.system, p.period, p.generation
                ),
                effective_date: p.period.end_inclusive().to_string(),
                locator: p.locator.to_string(),
                workpaper: p.source_digest,
                ledger_vintage: p.ledger,
                approval: p.approval.to_string(),
                policy: p.policy.to_string(),
                predecessor: log.head_digest().to_owned(),
                supersedes: supersedes.clone(),
                cents: summary.total,
            };
            let (key, receipt) = append_summary(log, secret, transfer, info, Some(entry))?;
            if let Some(old) = supersedes {
                // The shadow records reversals under the replacing key.
                let back = expected.get(&(old, false)).ok_or(MISMATCH)?.clone();
                expected.insert((key.clone(), true), back);
            }
            expected.insert((key.clone(), false), summary.legs);
            keys.insert(slot, key);
            receipts.push(receipt);
        }
        Ok(Costs {
            stations,
            detail,
            dues: schedule.dues,
            income,
            operating_income,
            keys,
            assessments: schedule.assessments,
            items: schedule.items,
            expected,
        })
    }
}

/// A reversal runs under the replacement key, but its documents and
/// dimensions belong to the prior workpaper. Follow exactly one edge.
pub(super) fn explain(
    line: &fpline_fa_bridge::RegisterRow,
    receipts: &[J],
    row: &mut Map,
) -> Checked<()> {
    let event = receipts.get(line.log_index).ok_or(MISMATCH)?;
    if event.get("key").and_then(J::as_str) != Some(line.key.as_str()) {
        return Err(MISMATCH);
    }
    let source_key = if line.reversed {
        event
            .get("supersedes")
            .and_then(J::as_str)
            .ok_or(MISMATCH)?
    } else {
        &line.key
    };
    let source = receipts.get(line.source_log_index).ok_or(MISMATCH)?;
    let legs = array(source.get("legs").ok_or(MISMATCH)?)?;
    let leg = legs.get(line.source_line_index).ok_or(MISMATCH)?;
    let side = if (line.side == Side::Debit) != line.reversed {
        "debit"
    } else {
        "credit"
    };
    if source.get("key").and_then(J::as_str) != Some(source_key)
        || leg.get("account").and_then(J::as_str) != Some(line.account.as_str())
        || leg.get("side").and_then(J::as_str) != Some(side)
        || leg.get("amount_cents") != Some(&money(line.minor))
        || ["party", "cost_center"].iter().any(|name| {
            leg.get(name).and_then(J::as_str) != line.dimensions.get(*name).map(String::as_str)
        })
    {
        return Err(MISMATCH);
    }
    row.insert("source_key".into(), J::string(source_key));
    row.insert(
        "source_workpaper_digest".into(),
        source.get("workpaper_digest").ok_or(MISMATCH)?.clone(),
    );
    for name in ["items", "source_root"] {
        row.insert(name.into(), leg.get(name).ok_or(MISMATCH)?.clone());
    }
    Ok(())
}

impl Costs {
    pub(super) fn active_keys(&self) -> impl Iterator<Item = String> + '_ {
        self.keys.values().cloned()
    }
    pub(super) fn includes_tax(&self) -> bool {
        self.keys.contains_key(TAX)
    }

    /// Match each original and reversal exactly once. Equal net balances
    /// cannot mask a wrong counterparty, cost center, side or vintage.
    pub(super) fn reconcile(&mut self, entity: &str, fold: &ShadowFold) -> Checked<()> {
        let mut expected = std::mem::take(&mut self.expected);
        let mut credits = BTreeMap::new();
        let mut totals = BTreeMap::new();
        for ((_, leg, slot), due) in &mut self.dues {
            due.items.sort_unstable();
            let key = self.keys.get(slot).ok_or(MISMATCH)?;
            let credit = credits.entry((key.clone(), leg.clone())).or_default();
            *credit = checked_sum(*credit, due.cents)?;
            let total = totals.entry(leg.account.as_str()).or_default();
            *total = checked_sum(*total, due.cents)?;
        }
        for row in &fold.register {
            let key = OutboxKey::parse(&row.key).map_err(|_| MISMATCH)?;
            if key.slot_kind() != TAX && !OPERATIONS.contains(&key.slot_kind()) {
                continue;
            }
            if row.entity != entity
                || row.currency != "USD"
                || row.minor <= 0
                || row.dimensions.len() != 2
            {
                return Err(MISMATCH);
            }
            let leg = Leg {
                account: row.account.clone(),
                party: row.dimensions.get("party").ok_or(MISMATCH)?.clone(),
                center: row.dimensions.get("cost_center").ok_or(MISMATCH)?.clone(),
            };
            let signed = if (row.side == Side::Debit) != row.reversed {
                row.minor
            } else {
                -row.minor
            };
            let entry = expected
                .get_mut(&(row.key.clone(), row.reversed))
                .ok_or(MISMATCH)?;
            if entry.remove(&leg) != Some(signed) {
                return Err(MISMATCH);
            }
            if !row.reversed
                && row.side == Side::Credit
                && fold.active_keys.contains(&row.key)
                && credits.remove(&(row.key.clone(), leg)) != Some(row.minor)
            {
                return Err(MISMATCH);
            }
        }
        if !credits.is_empty() || expected.values().any(|e| !e.is_empty()) {
            return Err(MISMATCH);
        }
        for (account, total) in totals {
            let balance = fold.balance(entity, account, "USD");
            if balance.credit_minor.checked_sub(balance.debit_minor) != Some(total) {
                return Err(MISMATCH);
            }
        }
        Ok(())
    }

    /// A month-end snapshot, never a claim about subsequent settlement.
    pub(super) fn payables(&self, end: CivilDate, account: Option<&str>) -> Checked<Option<J>> {
        let mut dates = BTreeMap::new();
        let mut accounts: BTreeMap<&str, (i128, Vec<J>)> = BTreeMap::new();
        for ((due, leg, slot), group) in &self.dues {
            if account.is_some_and(|a| a != leg.account) {
                continue;
            }
            let amount = dates.entry(*due).or_default();
            *amount = checked_sum(*amount, group.cents)?;
            let (total, obligations) = accounts.entry(&leg.account).or_default();
            *total = checked_sum(*total, group.cents)?;
            obligations.push(obj([
                ("due", J::string(due.to_string())),
                ("party", J::string(&leg.party)),
                ("cost_center", J::string(&leg.center)),
                ("amount_cents", money(group.cents)),
                (
                    "source_key",
                    J::string(self.keys.get(slot).ok_or(MISMATCH)?),
                ),
                (
                    "items",
                    J::Array(group.items.iter().map(J::string).collect()),
                ),
            ]));
        }
        if accounts.is_empty() {
            return Ok(None);
        }
        let mut total = 0;
        let mut by_due = Vec::new();
        for (due, amount) in dates {
            total = checked_sum(total, amount)?;
            by_due.push(obj([
                ("due", J::string(due.to_string())),
                ("amount_cents", money(amount)),
                ("cumulative_cents", money(total)),
            ]));
        }
        let by_account = accounts
            .into_iter()
            .map(|(id, (amount, rows))| {
                (
                    id.to_owned(),
                    obj([
                        ("amount_cents", money(amount)),
                        ("obligations", J::Array(rows)),
                    ]),
                )
            })
            .collect();
        Ok(Some(obj([
            ("as_of", J::string(end.to_string())),
            ("total_cents", money(total)),
            ("by_due", J::Array(by_due)),
            ("by_account", J::Object(by_account)),
        ])))
    }
}

pub(crate) fn describe(row: &J) -> Option<String> {
    let mut out = format!(
        "\nOperating payables at {} · {} USD cents",
        row.get("as_of")?.as_str()?,
        row.get("total_cents")?.as_str()?
    );
    for day in array(row.get("by_due")?).ok()? {
        write!(
            out,
            "\nDue {} · {} cents · {} cumulative",
            day.get("due")?.as_str()?,
            day.get("amount_cents")?.as_str()?,
            day.get("cumulative_cents")?.as_str()?
        )
        .ok()?;
    }
    let J::Object(accounts) = row.get("by_account")? else {
        return None;
    };
    for (account, bucket) in accounts {
        for item in array(bucket.get("obligations")?).ok()? {
            write!(
                out,
                "\n{account} · {} · {} cents due {} · {}",
                item.get("party")?.as_str()?,
                item.get("amount_cents")?.as_str()?,
                item.get("due")?.as_str()?,
                item.get("cost_center")?.as_str()?
            )
            .ok()?;
        }
    }
    Some(out)
}

/// Annual straight-line allocation only applies to a stable assessment.
/// Compare current vintages after all corrections, regardless of input order.
pub(super) fn check_assessments(periods: &BTreeMap<(String, String), Period>) -> Checked<()> {
    let mut annual = BTreeMap::new();
    for period in periods.values() {
        if let Some(c) = &period.costs {
            if c.includes_tax()
                && annual
                    .insert(period.current.period.year(), &c.assessments)
                    .is_some_and(|old| old != &c.assessments)
            {
                return Err("inconsistent annual property assessments");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_fa_bridge::{ChartOfAccounts, ShadowExecutor};

    #[test]
    fn even_a_balanced_reassignment_is_rejected() {
        let row = |name: &str, kind: &str, amount| {
            let mut doc = Map::from([
                ("id".into(), J::string(name)),
                ("kind".into(), J::string(kind)),
                ("party".into(), J::string("crew_a")),
                ("cost_center".into(), J::string("cc_station")),
                ("date".into(), J::string("2027-03-20")),
                ("due".into(), J::string("2027-04-15")),
                (
                    "source_digest".into(),
                    J::string(hash(name.as_bytes()).to_hex()),
                ),
            ]);
            if kind == "compressor_payroll" {
                doc.insert("hourly_cents".into(), money(amount));
                doc.insert("minutes".into(), J::unsigned(30));
            } else {
                doc.insert("invoice_cents".into(), money(amount));
            }
            let doc = J::Object(doc);
            let leaf = hash(&json::encode(&doc).unwrap());
            obj([("document", doc), ("digest", J::string(leaf.to_hex()))])
        };
        let schedule = obj([
            ("policy", J::string("pol_gas_operations_v1")),
            ("income_before_cents", money(3000)),
            ("income_tax_cents", money(100)),
            ("other_tax_scope", J::Null),
            (
                "controls",
                obj([
                    ("om-transmission", money(350)),
                    ("om-ag", money(400)),
                    ("payroll-accrual", money(1502)),
                ]),
            ),
            (
                "items",
                J::Array(vec![
                    row("wo_b", "compressor_maintenance", 250),
                    row("wo_a", "compressor_maintenance", 100),
                    row("bill", "professional_services", 400),
                    row("time", "compressor_payroll", 3003),
                ]),
            ),
        ]);
        let book = books()
            .unwrap()
            .into_iter()
            .find(|b| b.id == "bk_gas")
            .unwrap();
        let p = Workpaper {
            locator: ScopeId::parse("wkp_gas").unwrap(),
            policy: ScopeId::parse("pol_operations").unwrap(),
            approval: ScopeId::parse("approval_march").unwrap(),
            ledger: hash(b"march time and work orders"),
            period: Month::new(2027, 3).unwrap(),
            book,
            source_digest: hash(&json::encode(&schedule).unwrap()),
            generation: 0,
            replaces: None,
        };
        p.check(None).unwrap();
        let secret = hash(b"synthetic gas accrual test").to_hex();
        let mut log = OutboxLog::new(&secret)
            .unwrap()
            .with_compat_version("fpline.books-replay/1");
        let mut receipts = Vec::new();
        let world = WorldId::parse("sho.deplocal.1").unwrap();
        let mut costs = Sources::default()
            .replay(
                &schedule,
                &p,
                &world,
                None,
                None,
                &mut log,
                &secret,
                &mut receipts,
            )
            .unwrap();
        let chart = ChartOfAccounts::part201_accruals().unwrap();
        let mut fold = ShadowExecutor::new(&chart, BTreeMap::new())
            .fold(log.documents(), &secret)
            .unwrap();
        assert_eq!(costs.operating_income.minor(), 748);
        assert_eq!(costs.income.minor(), 648);
        assert_eq!(fold.balance(book.entity, "232", "USD").credit_minor, 750);
        assert_eq!(fold.register.len(), 6);
        let expected = costs.expected.clone();
        costs.reconcile(book.entity, &fold).unwrap();
        let end = p.period.end_inclusive();
        let all = costs.payables(end, None).unwrap().unwrap();
        assert_eq!(all.get("total_cents"), Some(&money(2252)));
        assert_eq!(
            all.get("by_due"),
            Some(&J::Array(vec![obj([
                ("due", J::string("2027-04-15")),
                ("amount_cents", money(2252)),
                ("cumulative_cents", money(2252)),
            ])]))
        );
        let bills = costs.payables(end, Some("232")).unwrap().unwrap();
        assert_eq!(bills.get("total_cents"), Some(&money(750)));
        assert_eq!(costs.payables(end, Some("236")).unwrap(), None);
        assert_eq!(costs.payables(end, Some("864")).unwrap(), None);
        let mut wrong_trial = fold.clone();
        for (key, row) in &mut wrong_trial.trial_balance {
            if key.account == "232" {
                row.credit_minor += 1;
            }
        }
        costs.expected = expected.clone();
        assert_eq!(costs.reconcile(book.entity, &wrong_trial), Err(MISMATCH));
        // The same payee and same account total cannot cover a cent moved
        // between the maintenance and professional services summaries.
        for ((_, leg, slot), group) in &mut costs.dues {
            if leg.account == "232" {
                group.cents += if *slot == "om-ag" { 1 } else { -1 };
            }
        }
        costs.expected = expected.clone();
        assert_eq!(costs.reconcile(book.entity, &fold), Err(MISMATCH));
        for ((_, leg, slot), group) in &mut costs.dues {
            if leg.account == "232" {
                group.cents -= if *slot == "om-ag" { 1 } else { -1 };
            }
        }
        costs.expected = expected.clone();
        costs.reconcile(book.entity, &fold).unwrap();
        for dimension in ["party", "cost_center"] {
            costs.expected = expected.clone();
            let mut changed = fold.clone();
            for r in &mut changed.register {
                r.dimensions.insert(dimension.into(), "wrong".into());
            }
            assert_eq!(costs.reconcile(book.entity, &changed), Err(MISMATCH));
        }
        costs.expected = expected;
        for r in &mut fold.register {
            r.minor += 1;
        }
        assert_eq!(costs.reconcile(book.entity, &fold), Err(MISMATCH));
    }
}
