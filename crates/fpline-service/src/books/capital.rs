//! Synthetic gas plant workpapers. The bridge owns AFUDC, composite rates,
//! retirement entries and the shadow register. Inputs here never set outputs.
use super::replay::{append_summary, array, cents, fields, id, number, text};
use super::*;
use fpline_core::RuleId;
use fpline_fa_bridge::{
    AfudcInput, AfudcResult, BridgeError, ExpansionState, GroupMonthActivity, OutboxKey, OutboxLog,
    PostEntry, PostingLine, ProspectiveRate, Side, WorkflowIntent, build_afudc_post_entry,
    build_depreciation_entry, build_removal_cost_entry, build_retirement_entry,
    build_salvage_entry, compile_workflow_intent, compute_afudc, parse_civil_date_strict,
    run_group_schedule,
};
use fpline_formats::outbox::UsdSummary;
use fpline_money::{LargestRemainderRule, Share, UsdMoney, split};
use fpline_time::Month;
use fpline_units::{
    Rational, Source,
    rational::{format_rational, parse_rational_str},
};

const BUDGET: &str = "516 EntryBudgetExceeded";
const MISMATCH: &str = "513 capital activity does not reconcile";
const OVERFLOW: &str = "capital amount overflow";

fn add(a: i128, b: i128) -> Checked<i128> {
    a.checked_add(b).ok_or(OVERFLOW)
}
fn amount(v: &J) -> Checked<i128> {
    let n = cents(v)?.minor();
    if n < 0 {
        return Err("negative capital movement");
    }
    Ok(n)
}
fn month(v: &J) -> Checked<Month> {
    let date = parse_civil_date_strict(&format!("{}-01", text(v)?))
        .map_err(|_| "invalid capital month")?;
    Month::new(date.year(), date.month()).map_err(|_| "invalid capital month")
}
fn rate(v: &J) -> Checked<Rational> {
    let raw = text(v)?;
    parse_rational_str(raw)
        .ok()
        .filter(|r| r.numerator() >= 0 && format_rational(*r) == raw)
        .ok_or("expected reduced nonnegative annual rate")
}
fn plant_account(v: &J) -> Checked<&str> {
    match text(v)? {
        s @ ("366" | "367" | "368" | "369") => Ok(s),
        _ => Err("unsupported gas plant group"),
    }
}

struct Project {
    account: String,
    opening: i128,
    additions: i128,
    placed: i128,
    eligible: i128,
    closing: i128,
    milestone: Month,
}
struct Group {
    opening: (i128, i128),
    closing: (i128, i128),
    depreciation: i128,
    studies: BTreeMap<Month, (String, Rational)>,
}

struct Slot {
    key: String,
    active: bool,
}

pub(super) struct Capital {
    pub(super) detail: J,
    funding: J,
    projects: BTreeMap<String, Project>,
    groups: BTreeMap<String, Group>,
    slots: BTreeMap<&'static str, Slot>,
}

impl Capital {
    fn depreciation(&self) -> Checked<i128> {
        self.groups
            .values()
            .try_fold(0, |n, g| add(n, g.depreciation))
    }

    /// A linked gas workpaper covers the whole plant schedule. Match each
    /// project's cash addition before aggregating by qualification. Two
    /// projects can trade dollars without changing the aggregate spend.
    pub(super) fn financial_link(
        &self,
        drivers: &metrics::Drivers,
        names: &[String],
    ) -> Checked<FinancialLink> {
        let dep = self.depreciation()?;
        if drivers.depreciation_amortization.minor() != dep {
            return Err("513 financial depreciation differs from plant schedule");
        }
        let mismatch = "513 financial capex differs from project cash additions";
        if names.len() != drivers.capex.len() {
            return Err(mismatch);
        }
        let mut projects = Map::new();
        let (mut maintenance, mut growth) = (0, 0);
        for (name, (qualification, amount)) in names.iter().zip(&drivers.capex) {
            let n = self.projects.get(name).ok_or(mismatch)?.additions;
            if amount.minor() != n || projects.contains_key(name) {
                return Err(mismatch);
            }
            let class = match qualification.as_ref().map(metrics::Project::class) {
                Some(metrics::Capex::Maintenance) => {
                    maintenance = add(maintenance, n)?;
                    J::string("maintenance")
                }
                Some(metrics::Capex::Growth) => {
                    growth = add(growth, n)?;
                    J::string("growth")
                }
                // Only DCF and coverage need a qualification. The metric
                // engine refuses those with 521 before returning any value.
                None => J::Null,
            };
            projects.insert(
                name.clone(),
                obj([("cash_additions_cents", money(n)), ("class", class)]),
            );
        }
        if self
            .projects
            .iter()
            .any(|(id, p)| p.additions > 0 && !projects.contains_key(id))
        {
            return Err(mismatch);
        }
        let key = |slot: &str| {
            self.slots
                .get(slot)
                .filter(|s| s.active)
                .map_or(J::Null, |s| J::string(&s.key))
        };
        Ok(FinancialLink {
            depreciation: dep,
            depreciation_key: if dep == 0 { J::Null } else { key("close-depr") },
            capex_key: key("capex"),
            projects,
            maintenance,
            growth,
        })
    }

    pub(super) fn closing_plant(&self) -> Checked<(UsdMoney, UsdMoney)> {
        let mut gross = 0;
        let mut reserve = 0;
        for group in self.groups.values() {
            gross = add(gross, group.closing.0)?;
            reserve = add(reserve, group.closing.1)?;
        }
        Ok((UsdMoney::new(gross), UsdMoney::new(reserve)))
    }

    pub(super) fn active_keys(&self) -> impl Iterator<Item = String> + '_ {
        self.slots
            .values()
            .filter(|s| s.active)
            .map(|s| s.key.clone())
    }

    /// Rebuild the movements from the actual shadow register, including
    /// reversals. Register sides already reflect a reversal. Comparing just
    /// total debits and credits would miss transfers to the wrong project.
    pub(super) fn reconcile(&self, fold: &ShadowFold) -> Checked<()> {
        let mut cwip = BTreeMap::<&str, i128>::new();
        let mut placed = BTreeMap::<&str, i128>::new();
        let mut plant = 0;
        let mut reserve = 0;
        let mut depreciation = 0;
        let mut cash = BTreeMap::<&str, (i128, i128)>::new();
        for line in &fold.register {
            let delta = match line.side {
                Side::Debit => line.minor,
                Side::Credit => line.minor.checked_neg().ok_or(OVERFLOW)?,
            };
            // 107 also carries financing and transfers. 131 also carries
            // collections, salvage and removal. Isolate the capex slot on
            // both sides, preserving the sign of superseded entries.
            if matches!(line.account.as_str(), "107" | "131" | "403") {
                let key = OutboxKey::parse(&line.key).map_err(|_| MISMATCH)?;
                if key.slot_kind() == "capex" {
                    let name = line.dimensions.get("project").ok_or(MISMATCH)?;
                    let pair = cash.entry(name).or_default();
                    match line.account.as_str() {
                        "107" => pair.0 = add(pair.0, delta)?,
                        "131" => pair.1 = add(pair.1, delta)?,
                        _ => return Err(MISMATCH),
                    }
                }
                if line.account == "403" {
                    if key.slot_kind() != "close-depr" {
                        return Err(MISMATCH);
                    }
                    depreciation = add(depreciation, delta)?;
                }
            }
            match line.account.as_str() {
                "101" | "107" => {
                    let project = line.dimensions.get("project").ok_or(MISMATCH)?;
                    let amounts = if line.account == "107" {
                        &mut cwip
                    } else {
                        plant = add(plant, delta)?;
                        &mut placed
                    };
                    let value = amounts.entry(project.as_str()).or_default();
                    *value = add(*value, delta)?;
                }
                "366" | "367" | "368" | "369" => plant = add(plant, delta)?,
                "108" => reserve = add(reserve, delta)?,
                _ => (),
            }
        }
        for (name, project) in &self.projects {
            if cash.remove(name.as_str()).unwrap_or_default()
                != (project.additions, -project.additions)
                || add(project.opening, cwip.remove(name.as_str()).unwrap_or(0))? != project.closing
                || placed.remove(name.as_str()).unwrap_or(0) != project.placed
            {
                return Err(MISMATCH);
            }
        }
        if cwip.values().chain(placed.values()).any(|n| *n != 0)
            || cash.values().any(|pair| *pair != (0, 0))
            || depreciation != self.depreciation()?
        {
            return Err(MISMATCH);
        }
        for g in self.groups.values() {
            let gross_change = g.closing.0.checked_sub(g.opening.0).ok_or(OVERFLOW)?;
            plant = plant.checked_sub(gross_change).ok_or(OVERFLOW)?;
            reserve = add(
                reserve,
                g.closing.1.checked_sub(g.opening.1).ok_or(OVERFLOW)?,
            )?;
        }
        if plant != 0 || reserve != 0 {
            return Err(MISMATCH);
        }
        Ok(())
    }
}

fn plant_slot(slot: &str) -> bool {
    matches!(slot, "capex" | "inservice" | "close-afudc" | "close-depr")
}

fn receipt<'a>(receipts: &'a [J], key: &str) -> Checked<&'a J> {
    receipts
        .iter()
        .find(|r| r.get("key").and_then(J::as_str) == Some(key))
        .ok_or(MISMATCH)
}

fn prior_key(r: &J) -> Option<&str> {
    r.get("supersedes")
        .or_else(|| r.get("withdraws"))
        .and_then(J::as_str)
}

/// A reversal is posted under the correcting key but undoes the prior
/// workpaper. Never attribute the old dollars to the new approval.
pub(super) fn explain(
    line: &fpline_fa_bridge::RegisterRow,
    receipts: &[J],
    row: &mut Map,
) -> Checked<()> {
    if !plant_slot(
        OutboxKey::parse(&line.key)
            .map_err(|_| MISMATCH)?
            .slot_kind(),
    ) {
        return Ok(());
    }
    let mut source = receipt(receipts, &line.key)?;
    if line.reversed {
        source = receipt(receipts, prior_key(source).ok_or(MISMATCH)?)?;
    }
    row.insert(
        "source_key".into(),
        source.get("key").ok_or(MISMATCH)?.clone(),
    );
    row.insert(
        "source_workpaper_digest".into(),
        source.get("workpaper_digest").ok_or(MISMATCH)?.clone(),
    );
    Ok(())
}

/// Check gross activity separately from closing balances. A wrong original
/// and its exact reversal net to zero. The shadow fold preserves document
/// order, with the reversed legs before any replacement legs.
pub(super) fn reconcile_history(entity: &str, fold: &ShadowFold, receipts: &[J]) -> Checked<()> {
    let mut actual = fold.register.iter().filter(|line| {
        // Keep malformed keys in the stream so they fail the comparison.
        OutboxKey::parse(&line.key)
            .ok()
            .is_none_or(|k| plant_slot(k.slot_kind()))
    });
    for r in receipts
        .iter()
        .filter(|r| r.get("slot").and_then(J::as_str).is_some_and(plant_slot))
    {
        let key = r.get("key").and_then(J::as_str).ok_or(MISMATCH)?;
        let prior = prior_key(r).map(|k| receipt(receipts, k)).transpose()?;
        for (reversed, source) in [(true, prior), (false, Some(r))] {
            let Some(source) = source else { continue };
            if !reversed && source.get("withdraws").is_some() {
                continue;
            }
            for leg in array(source.get("legs").ok_or(MISMATCH)?)? {
                let line = actual.next().ok_or(MISMATCH)?;
                let side = if (line.side == Side::Debit) != reversed {
                    "debit"
                } else {
                    "credit"
                };
                let project = leg.get("project").and_then(J::as_str);
                if line.key != key
                    || line.reversed != reversed
                    || line.entity != entity
                    || line.currency != "USD"
                    || leg.get("account").and_then(J::as_str) != Some(line.account.as_str())
                    || leg.get("side").and_then(J::as_str) != Some(side)
                    || leg.get("amount_cents") != Some(&money(line.minor))
                    || line.dimensions.len() != usize::from(project.is_some())
                    || line.dimensions.get("project").map(String::as_str) != project
                {
                    return Err(MISMATCH);
                }
            }
        }
    }
    if actual.next().is_some() {
        return Err(MISMATCH);
    }
    Ok(())
}

pub(super) struct FinancialLink {
    depreciation: i128,
    depreciation_key: J,
    capex_key: J,
    projects: Map,
    maintenance: i128,
    growth: i128,
}

impl FinancialLink {
    /// Project only drivers used by this metric. Financial qualifications
    /// are evidence from the approved workpaper, not from a cash posting.
    pub(super) fn project(&self, metric: Metric, data: &mut Map, summary: &mut String) {
        if !matches!(
            metric,
            Metric::Ebitda | Metric::Adjusted | Metric::Dcf | Metric::Coverage
        ) {
            return;
        }
        let mut link = Map::from([
            ("depreciation_cents".into(), money(self.depreciation)),
            ("depreciation_key".into(), self.depreciation_key.clone()),
        ]);
        summary.push_str(&format!(
            " · depreciation added back {} USD cents",
            self.depreciation
        ));
        if matches!(metric, Metric::Dcf | Metric::Coverage) {
            link.extend([
                ("capex_key".into(), self.capex_key.clone()),
                ("projects".into(), J::Object(self.projects.clone())),
                ("maintenance_cents".into(), money(self.maintenance)),
                ("growth_cents".into(), money(self.growth)),
            ]);
            summary.push_str(&format!(
                " · maintenance deducted {} USD cents · growth excluded {} USD cents",
                self.maintenance, self.growth
            ));
        }
        data.insert("capital_reconciliation".into(), J::Object(link));
    }
}

// A first-of-month convention makes the eligible average explicit. Never
// apply the entire short-term debt balance separately to each project.
fn financing(p: &Workpaper, doc: &Map) -> Checked<(BTreeMap<String, Project>, AfudcResult)> {
    let f = fields(
        &doc["funding"],
        &[
            "year",
            "source",
            "equity_source",
            "short_term_debt_cents",
            "short_term_rate",
            "long_term_debt_cents",
            "long_term_rate",
            "preferred_stock_cents",
            "preferred_rate",
            "common_equity_cents",
            "common_equity_rate",
            "cessation_window_months",
        ],
    )?;
    if i32::from(number(&f["year"])?) != p.period.year() {
        return Err("wrong annual AFUDC basis");
    }
    id(&f["source"])?;
    id(&f["equity_source"])?;
    let mut input = AfudcInput {
        average_cwip_cents: 0,
        ready_for_service_cents: 0,
        short_term_debt_cents: amount(&f["short_term_debt_cents"])?,
        short_term_rate: rate(&f["short_term_rate"])?,
        long_term_debt_cents: amount(&f["long_term_debt_cents"])?,
        long_term_rate: rate(&f["long_term_rate"])?,
        preferred_stock_cents: amount(&f["preferred_stock_cents"])?,
        preferred_rate: rate(&f["preferred_rate"])?,
        common_equity_cents: amount(&f["common_equity_cents"])?,
        common_equity_rate: rate(&f["common_equity_rate"])?,
        expansion_state: ExpansionState::Active,
        months_since_milestone: 0,
        cessation_window_months: number(&f["cessation_window_months"])?.into(),
    };
    let mut projects = BTreeMap::new();
    for v in array(&doc["projects"])? {
        let r = fields(
            v,
            &[
                "project",
                "account",
                "opening_cwip_cents",
                "cash_additions_cents",
                "in_service_cents",
                "state",
                "last_milestone",
            ],
        )?;
        let name = id(&r["project"])?.to_string();
        let account = plant_account(&r["account"])?.to_owned();
        let opening = amount(&r["opening_cwip_cents"])?;
        let additions = amount(&r["cash_additions_cents"])?;
        let placed = amount(&r["in_service_cents"])?;
        let base = add(opening, additions)?;
        if placed > base {
            return Err("in-service amount exceeds CWIP");
        }
        let milestone = month(&r["last_milestone"])?;
        let elapsed = (p.period.year() - milestone.year()) * 12 + i32::from(p.period.month())
            - i32::from(milestone.month());
        let elapsed = u32::try_from(elapsed).map_err(|_| "future construction milestone")?;
        match text(&r["state"])? {
            "active" => (),
            "cancelled" => input.expansion_state = ExpansionState::Cancelled,
            _ => return Err("unknown construction state"),
        }
        input.months_since_milestone = input.months_since_milestone.max(elapsed);
        input.average_cwip_cents = add(input.average_cwip_cents, base)?;
        input.ready_for_service_cents = add(input.ready_for_service_cents, placed)?;
        let project = Project {
            account,
            opening,
            additions,
            placed,
            eligible: base - placed,
            closing: 0,
            milestone,
        };
        if projects.insert(name, project).is_some() {
            return Err("duplicate capital project");
        }
    }
    // An existing plant can keep depreciating after the last project
    // enters service. check_periods still requires all open CWIP to carry.
    if projects.is_empty() && array(&doc["groups"])?.is_empty() {
        return Err("missing capital project");
    }
    let result = compute_afudc(&input).map_err(|e| match e {
        BridgeError::AfudcOnCancelledCwip(_) => "517 AfudcOnCancelledCwip",
        _ => "invalid annual funding or CWIP",
    })?;
    Ok((projects, result))
}

#[derive(Default)]
struct Entries {
    capex: Vec<PostingLine>,
    placed: Vec<PostingLine>,
    afudc: Vec<PostingLine>,
    depreciation: Vec<PostingLine>,
}

fn movement(
    lines: &mut Vec<PostingLine>,
    p: &Workpaper,
    project: &str,
    n: i128,
    debit: &str,
    credit: &str,
) {
    if n == 0 {
        return;
    }
    for (side, account) in [(Side::Debit, debit), (Side::Credit, credit)] {
        lines.push(PostingLine {
            entity: p.book.entity.to_owned(),
            account: account.to_owned(),
            side,
            amount: UsdMoney::new(n).as_money(),
            dimensions: BTreeMap::from([("project".into(), project.to_owned())]),
            ecfr_citation: Some(format!("18 CFR Part 201 Account {account}")),
            memo: None,
        });
    }
}

fn project_entries(
    p: &Workpaper,
    projects: &mut BTreeMap<String, Project>,
    total: AfudcResult,
    entries: &mut Entries,
) -> Checked<(Map, BTreeMap<String, i128>)> {
    let rule = LargestRemainderRule::new(
        RuleId::parse("ROUND-AFUDC-LARGEST-REMAINDER").map_err(|_| "invalid AFUDC split rule")?,
        Source::new(p.locator.to_string(), p.source_digest).map_err(|_| "invalid AFUDC source")?,
    )
    .map_err(|_| "invalid AFUDC split rule")?;
    let weights: Vec<_> = projects
        .iter()
        .map(|(name, r)| {
            Share::new(name, r.eligible as u128).map_err(|_| "invalid project recipient")
        })
        .collect::<Checked<_>>()?;
    let allocate = |amount| -> Checked<BTreeMap<String, i128>> {
        if total.eligible_cwip_cents == 0 {
            return Ok(BTreeMap::new());
        }
        let receipt = split(amount, &weights, &rule).map_err(|_| "AFUDC allocation failed")?;
        Ok(receipt
            .allocations
            .into_iter()
            .map(|a| (a.recipient, a.amount.minor()))
            .collect())
    };
    let borrowed = allocate(total.borrowed_accrual)?;
    let equity = allocate(total.equity_accrual)?;
    let mut by_group = BTreeMap::new();
    let mut detail = Map::new();
    let mut allocated = 0;
    for (name, r) in projects {
        movement(&mut entries.capex, p, name, r.additions, "107", "131");
        movement(&mut entries.placed, p, name, r.placed, "101", "107");
        let group = by_group.entry(r.account.clone()).or_insert(0);
        *group = add(*group, r.placed)?;
        let b = borrowed.get(name).copied().unwrap_or(0);
        let e = equity.get(name).copied().unwrap_or(0);
        let n = add(b, e)?;
        allocated = add(allocated, n)?;
        r.closing = add(r.eligible, n)?;
        let project = AfudcResult {
            eligible_cwip_cents: r.eligible,
            rates: total.rates,
            borrowed_accrual: UsdMoney::new(b).as_money(),
            equity_accrual: UsdMoney::new(e).as_money(),
            total_accrual: UsdMoney::new(n).as_money(),
        };
        if let Some(entry) =
            build_afudc_post_entry(p.book.entity, name, "Gas construction allowance", &project)
                .map_err(|_| "invalid AFUDC posting")?
        {
            entries.afudc.extend(entry.lines);
        }
        detail.insert(
            name.clone(),
            obj([
                ("account", J::string(&r.account)),
                ("opening_cwip_cents", money(r.opening)),
                ("cash_additions_cents", money(r.additions)),
                ("in_service_cents", money(r.placed)),
                ("eligible_cwip_cents", money(r.eligible)),
                ("borrowed_cents", money(b)),
                ("equity_cents", money(e)),
                ("closing_cwip_cents", money(r.closing)),
                ("last_milestone", J::string(r.milestone.to_string())),
            ]),
        );
    }
    if allocated != total.total_accrual.minor() {
        return Err(MISMATCH);
    }
    Ok((detail, by_group))
}

fn group_entries(
    p: &Workpaper,
    rows: &[J],
    mut additions: BTreeMap<String, i128>,
    entries: &mut Entries,
) -> Checked<(Map, BTreeMap<String, Group>)> {
    let mut groups = BTreeMap::new();
    let mut detail = Map::new();
    let mut accounts = BTreeMap::new();
    for row in rows {
        let r = fields(
            row,
            &[
                "account",
                "opening_plant_cents",
                "opening_reserve_cents",
                "retirements_cents",
                "removal_cost_cents",
                "salvage_cents",
                "studies",
            ],
        )?;
        if accounts.insert(plant_account(&r["account"])?, r).is_some() {
            return Err("duplicate plant group");
        }
    }
    // Sort by plant account, then by component within that group. Preserve
    // gross sides of 108 even if removal and salvage exactly offset.
    for (account, r) in accounts {
        let mut studies = BTreeMap::new();
        let mut rates = Vec::new();
        for v in array(&r["studies"])? {
            let study = fields(v, &["effective", "source", "annual_rate"])?;
            let effective = month(&study["effective"])?;
            let annual_rate = rate(&study["annual_rate"])?;
            let source = id(&study["source"])?.to_string();
            if studies.insert(effective, (source, annual_rate)).is_some() {
                return Err("duplicate depreciation rate vintage");
            }
            rates.push(ProspectiveRate {
                effective_year: u16::try_from(effective.year())
                    .map_err(|_| "invalid study year")?,
                effective_month: effective.month(),
                annual_rate,
            });
        }
        let (effective, (study, _)) = studies
            .range(..=p.period)
            .next_back()
            .ok_or("missing effective depreciation study")?;
        let opening = (
            amount(&r["opening_plant_cents"])?,
            cents(&r["opening_reserve_cents"])?.minor(),
        );
        let activity = GroupMonthActivity {
            year: u16::try_from(p.period.year()).map_err(|_| "invalid activity year")?,
            month: p.period.month(),
            additions_cents: additions.remove(account).unwrap_or(0),
            retirements_cents: amount(&r["retirements_cents"])?,
            removal_cost_cents: amount(&r["removal_cost_cents"])?,
            salvage_cents: amount(&r["salvage_cents"])?,
        };
        let schedule = run_group_schedule(opening.0, opening.1, &rates, &[activity])
            .map_err(|_| "invalid plant or reserve roll-forward")?;
        let result = schedule.first().ok_or(MISMATCH)?;
        let dep = result.depreciation.minor();
        let e = p.book.entity;
        let mut include = |entry: Result<PostEntry, BridgeError>| -> Checked<()> {
            let mut post = entry.map_err(|_| "invalid plant posting")?;
            for line in &mut post.lines {
                line.ecfr_citation = Some(format!("18 CFR Part 201 Account {}", line.account));
            }
            entries.depreciation.extend(post.lines);
            Ok(())
        };
        if dep != 0 {
            include(build_depreciation_entry(
                e,
                "403",
                dep,
                "Composite depreciation",
            ))?;
        }
        if activity.retirements_cents != 0 {
            include(build_retirement_entry(
                e,
                account,
                activity.retirements_cents,
                "Retirement at original cost",
            ))?;
        }
        if activity.removal_cost_cents != 0 {
            include(build_removal_cost_entry(
                e,
                "131",
                activity.removal_cost_cents,
                "Removal cost",
            ))?;
        }
        if activity.salvage_cents != 0 {
            include(build_salvage_entry(
                e,
                "131",
                activity.salvage_cents,
                "Gross salvage",
            ))?;
        }
        let closing = (result.closing_plant_cents, result.closing_reserve_108_cents);
        detail.insert(
            account.to_owned(),
            obj([
                ("study", J::string(study)),
                ("effective", J::string(effective.to_string())),
                (
                    "annual_rate",
                    J::string(format_rational(result.applied_annual_rate)),
                ),
                ("opening_plant_cents", money(opening.0)),
                ("opening_reserve_cents", money(opening.1)),
                ("additions_cents", money(activity.additions_cents)),
                ("retirements_cents", money(activity.retirements_cents)),
                ("removal_cost_cents", money(activity.removal_cost_cents)),
                ("salvage_cents", money(activity.salvage_cents)),
                ("depreciation_cents", money(dep)),
                ("closing_plant_cents", money(closing.0)),
                ("closing_reserve_cents", money(closing.1)),
            ]),
        );
        groups.insert(
            account.to_owned(),
            Group {
                opening,
                closing,
                depreciation: dep,
                studies,
            },
        );
    }
    if !additions.is_empty() {
        return Err("missing project plant group");
    }
    Ok((detail, groups))
}

pub(super) fn replay(
    value: &J,
    p: &Workpaper,
    world: &WorldId,
    prior: Option<Capital>,
    log: &mut OutboxLog,
    secret: &str,
    receipts: &mut Vec<J>,
) -> Checked<Capital> {
    if p.book.id != "bk_gas" {
        return Err("capital schedule requires the gas book");
    }
    let doc = fields(value, &["funding", "projects", "groups", "timing"])?;
    if text(&doc["timing"])? != "first_of_month" {
        return Err("unsupported capital timing");
    }
    let (mut projects, total) = financing(p, doc)?;
    let mut entries = Entries::default();
    let (project_rows, additions) = project_entries(p, &mut projects, total, &mut entries)?;
    let (group_rows, groups) = group_entries(p, array(&doc["groups"])?, additions, &mut entries)?;
    let rates = total.rates.map_or(J::Null, |r| {
        obj([
            ("sigma", J::string(format_rational(r.sigma))),
            ("borrowed", J::string(format_rational(r.borrowed_rate))),
            ("equity", J::string(format_rational(r.equity_rate))),
        ])
    });
    let detail = obj([
        ("funding", doc["funding"].clone()),
        ("timing", doc["timing"].clone()),
        ("allocation", J::string("ROUND-AFUDC-LARGEST-REMAINDER")),
        ("rates", rates),
        ("eligible_cwip_cents", money(total.eligible_cwip_cents)),
        ("borrowed_cents", money(total.borrowed_accrual.minor())),
        ("equity_cents", money(total.equity_accrual.minor())),
        ("projects", J::Object(project_rows)),
        ("groups", J::Object(group_rows)),
    ]);
    let mut slots = prior.map(|c| c.slots).unwrap_or_default();
    for (slot, description, lines) in [
        ("capex", "Synthetic cash additions to CWIP", entries.capex),
        (
            "inservice",
            "Synthetic plant placed in service",
            entries.placed,
        ),
        (
            "close-afudc",
            "Synthetic construction allowance",
            entries.afudc,
        ),
        (
            "close-depr",
            "Synthetic group depreciation and retirements",
            entries.depreciation,
        ),
    ] {
        let previous = slots.get(slot);
        let supersedes = previous.filter(|s| s.active).map(|s| s.key.clone());
        if lines.is_empty() && supersedes.is_none() {
            continue;
        }
        let generation = match previous {
            None => 0,
            Some(old) => OutboxKey::parse(&old.key)
                .map_err(|_| "invalid capital slot")?
                .generation()
                .checked_add(1)
                .ok_or(OVERFLOW)?,
        };
        let cents = lines
            .iter()
            .filter(|l| l.side == Side::Debit)
            .try_fold(0, |n, l| add(n, l.amount.minor()))?;
        let entry = if lines.is_empty() {
            None
        } else {
            if lines.len() > 32 {
                return Err(BUDGET);
            }
            let post = PostEntry {
                description: description.into(),
                source_workflow: None,
                lines,
            };
            Some(
                compile_workflow_intent(WorkflowIntent::PostEntry(post))
                    .map_err(|_| "invalid capital summary")?,
            )
        };
        let transfer = UsdSummary {
            key: format!(
                "fpline1:{world}:fa.{slot}:{}:{}.{}:PM{}:g{generation}",
                p.book.id, p.book.entity, p.book.system, p.period
            ),
            effective_date: p.period.end_inclusive().to_string(),
            locator: p.locator.to_string(),
            workpaper: p.source_digest,
            ledger_vintage: p.ledger,
            approval: p.approval.to_string(),
            policy: p.policy.to_string(),
            predecessor: log.head_digest().to_owned(),
            supersedes,
            cents,
        };
        let mut info = Map::from([("slot".into(), J::string(slot))]);
        if let Some(e) = &entry {
            if let Some(old) = &transfer.supersedes {
                info.insert("supersedes".into(), J::string(old));
            }
            let legs = e
                .lines
                .iter()
                .map(|l| {
                    let mut leg = Map::from([
                        ("account".into(), J::string(&l.account)),
                        ("side".into(), J::string(l.side.as_str())),
                        ("amount_cents".into(), money(l.amount.minor())),
                    ]);
                    if let Some(project) = l.dimensions.get("project") {
                        leg.insert("project".into(), J::string(project));
                    }
                    J::Object(leg)
                })
                .collect();
            info.insert("legs".into(), J::Array(legs));
        }
        let (key, receipt) = append_summary(log, secret, transfer, info, entry)?;
        slots.insert(
            slot,
            Slot {
                key,
                active: cents > 0,
            },
        );
        receipts.push(receipt);
    }
    Ok(Capital {
        detail,
        projects,
        groups,
        slots,
        funding: doc["funding"].clone(),
    })
}

/// Compare current vintages only, independent of input array order. A
/// correction of a prior close must flow through subsequent opening balances.
pub(super) fn check_periods(periods: &BTreeMap<(String, String), Period>) -> Checked<()> {
    let mut annual = BTreeMap::new();
    for ((book, _), period) in periods {
        let Some(next) = &period.capital else {
            continue;
        };
        let m = period.current.period;
        if annual
            .insert(m.year(), &next.funding)
            .is_some_and(|v| v != &next.funding)
        {
            return Err("inconsistent annual AFUDC basis");
        }
        let Ok(prev) = m.checked_add_months(-1) else {
            continue;
        };
        let Some(old) = periods
            .get(&(book.clone(), prev.to_string()))
            .and_then(|p| p.capital.as_ref())
        else {
            continue;
        };
        if old
            .projects
            .iter()
            .any(|(k, r)| r.closing != 0 && !next.projects.contains_key(k))
            || old.groups.keys().any(|k| !next.groups.contains_key(k))
        {
            return Err("missing prior capital balance");
        }
        for (name, r) in &next.projects {
            if r.opening != old.projects.get(name).map_or(0, |prior| prior.closing)
                || old.projects.get(name).is_some_and(|prior| {
                    prior.account != r.account || prior.milestone > r.milestone
                })
            {
                return Err("CWIP opening or project continuity mismatch");
            }
        }
        for (name, r) in &next.groups {
            let prior = old.groups.get(name);
            if r.opening != prior.map_or((0, 0), |group| group.closing) {
                return Err("plant or reserve opening mismatch");
            }
            if let Some(group) = prior
                && !group.studies.range(..=prev).eq(r.studies.range(..=prev))
            {
                return Err("retrospective depreciation rate change");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_claim::ScopeId;
    use fpline_envelope::json;
    use fpline_fa_bridge::{ChartOfAccounts, ShadowExecutor};

    fn two_projects() -> J {
        let raw = br#"{
            "timing":"first_of_month",
            "funding":{"year":2024,"source":"fund_test","equity_source":"roe_test",
                "short_term_debt_cents":"12000000000","short_term_rate":"1/20",
                "long_term_debt_cents":"0","long_term_rate":"0",
                "preferred_stock_cents":"0","preferred_rate":"0","common_equity_cents":"0",
                "common_equity_rate":"0","cessation_window_months":2},
            "projects":[
                {"project":"proj_b","account":"367","opening_cwip_cents":"5000000000",
                 "cash_additions_cents":"0","in_service_cents":"0","state":"active","last_milestone":"2023-11"},
                {"project":"proj_a","account":"367","opening_cwip_cents":"5000000000",
                 "cash_additions_cents":"0","in_service_cents":"0","state":"active","last_milestone":"2023-11"}],
            "groups":[{"account":"367","opening_plant_cents":"0","opening_reserve_cents":"0",
                "retirements_cents":"0","removal_cost_cents":"0","salvage_cents":"0",
                "studies":[{"effective":"2024-01","source":"study_test","annual_rate":"1/40"}]}]
        }"#;
        json::parse(raw).unwrap()
    }

    fn post(value: &J, correction: Option<&J>) -> (Capital, ShadowFold, Vec<J>) {
        let book = books()
            .unwrap()
            .into_iter()
            .find(|b| b.id == "bk_gas")
            .unwrap();
        let p = Workpaper {
            locator: ScopeId::parse("wkp_test").unwrap(),
            policy: ScopeId::parse("pol_test").unwrap(),
            approval: ScopeId::parse("approval_test").unwrap(),
            ledger: hash(b"capital study inputs"),
            period: Month::new(2024, 1).unwrap(),
            book,
            source_digest: hash(&json::encode(value).unwrap()),
            generation: 0,
            replaces: None,
        };
        p.check(None).unwrap();
        let secret = hash(b"synthetic capital test").to_hex();
        let mut log = OutboxLog::new(&secret)
            .unwrap()
            .with_compat_version("fpline.books-replay/1");
        let mut receipts = Vec::new();
        let world = WorldId::parse("sho.deplocal.1").unwrap();
        let mut result = replay(value, &p, &world, None, &mut log, &secret, &mut receipts).unwrap();
        if let Some(next) = correction {
            let revised = Workpaper {
                locator: ScopeId::parse("wkp_revised").unwrap(),
                approval: ScopeId::parse("approval_revised").unwrap(),
                ledger: hash(b"updated study inputs"),
                source_digest: hash(&json::encode(next).unwrap()),
                generation: 1,
                replaces: Some(p.source_digest),
                ..p.clone()
            };
            revised.check(Some(&p)).unwrap();
            result = replay(
                next,
                &revised,
                &world,
                Some(result),
                &mut log,
                &secret,
                &mut receipts,
            )
            .unwrap();
        }
        let chart = ChartOfAccounts::from_toml(include_str!(
            "../../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap();
        let fold = ShadowExecutor::new(&chart, BTreeMap::new())
            .fold(log.documents(), &secret)
            .unwrap();
        reconcile_history(book.entity, &fold, &receipts).unwrap();
        (result, fold, receipts)
    }

    #[test]
    fn short_debt_only_splits_once_and_register_checks_the_project() {
        // Public KA-FA-01 S>W vector, split into equal projects. No D+P+C
        // denominator exists, and the odd cent belongs to the lower ID.
        let (result, mut fold, receipts) = post(&two_projects(), None);
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0].get("amount_cents"), Some(&money(41666667)));
        assert_eq!(result.projects["proj_a"].closing, 5020833334);
        assert_eq!(result.projects["proj_b"].closing, 5020833333);
        assert_eq!(fold.register.len(), 4);
        assert!(
            fold.register
                .iter()
                .all(|r| r.account == "107" || r.account == "432")
        );
        result.reconcile(&fold).unwrap();
        for line in &mut fold.register {
            let project = line.dimensions.get_mut("project").unwrap();
            *project = if project == "proj_a" {
                "proj_b"
            } else {
                "proj_a"
            }
            .into();
        }
        assert_eq!(result.reconcile(&fold), Err(MISMATCH));
    }

    fn placed_projects() -> J {
        let mut value = two_projects();
        let J::Object(doc) = &mut value else {
            panic!("capital object")
        };
        let Some(J::Array(projects)) = doc.get_mut("projects") else {
            panic!("project list")
        };
        for (project, cash) in projects.iter_mut().zip([80_000_000, 120_000_000]) {
            let J::Object(row) = project else {
                panic!("project object")
            };
            row.insert("cash_additions_cents".into(), money(cash));
            row.insert("in_service_cents".into(), money(5_000_000_000 + cash));
        }
        value
    }

    #[test]
    fn cash_credit_and_depreciation_must_match_even_when_plant_and_reserve_do() {
        let value = placed_projects();
        let (result, mut fold, _) = post(&value, None);
        result.reconcile(&fold).unwrap();
        // Only the cash credits change projects. Aggregate totals, CWIP,
        // in-service transfers and accumulated depreciation still match.
        for line in fold.register.iter_mut().filter(|l| l.account == "131") {
            let project = line.dimensions.get_mut("project").unwrap();
            *project = if project == "proj_a" {
                "proj_b"
            } else {
                "proj_a"
            }
            .into();
        }
        assert_eq!(result.reconcile(&fold), Err(MISMATCH));

        let (result, mut fold, _) = post(&value, None);
        result.reconcile(&fold).unwrap();
        fold.register
            .iter_mut()
            .find(|l| l.account == "403")
            .unwrap()
            .minor += 1;
        assert_eq!(result.reconcile(&fold), Err(MISMATCH));
    }

    #[test]
    fn withdrawn_cash_preserves_the_original_workpaper_and_gross_legs() {
        let (capital, mut fold, receipts) = post(&placed_projects(), Some(&two_projects()));
        capital.reconcile(&fold).unwrap();
        let mut credits = fold.register.iter_mut().filter(|r| r.account == "131");
        let original = credits.next().unwrap();
        let entity = original.entity.clone();
        let mut source = Map::new();
        explain(original, &receipts, &mut source).unwrap();
        assert_eq!(source["source_key"], J::string(&original.key));
        let reversed = credits
            .find(|r| r.reversed && r.dimensions == original.dimensions)
            .unwrap();
        assert_ne!(original.key, reversed.key);
        let mut undo = Map::new();
        explain(reversed, &receipts, &mut undo).unwrap();
        assert_eq!(source, undo);
        // The same extra cent on both sides disappears from the closing balance.
        original.minor += 1;
        reversed.minor += 1;
        capital.reconcile(&fold).unwrap();
        assert_eq!(reconcile_history(&entity, &fold, &receipts), Err(MISMATCH));
    }
}
