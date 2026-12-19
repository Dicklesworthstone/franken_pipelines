//! Schedule-backed releases of an earlier gas excess-ADIT liability.
//! The release month names the source vintage. It never supplies an amount.
use super::replay::{append, array, digest, fields, id, text};
use super::*;
use fpline_books::tax::{Excess, Judgment, Recovery, RegItem, Release, ReleaseMethod};
use fpline_claim::{LegalFactId, ScopeId};
use fpline_fa_bridge::{OutboxKey, OutboxLog, Side, parse_civil_date_strict};
use fpline_formats::outbox::UsdTransfer;
use fpline_time::Month;
use std::fmt::Write;

const MISMATCH: &str = "513 regulatory release does not reconcile";
const OVERFLOW: &str = "regulatory amount overflow";

#[derive(Default)]
pub(super) struct Schedules(BTreeMap<ScopeId, Vec<RegItem>>);

pub(super) struct Liability {
    pub(super) balance: J,
    pub(super) schedule: J,
}

fn installment(row: &Release) -> J {
    obj([
        ("period", J::string(row.period.to_string())),
        ("release_cents", money(row.amount.minor())),
        ("closing_cents", money(row.closing.minor())),
    ])
}

// Read only the recognition workpaper's approved schedule. The next
// calendar installment can be zero, even with a large liability outstanding.
fn upcoming(item: &RegItem, start: usize, balance: i128) -> Checked<J> {
    let future = item.releases.get(start..).ok_or(MISMATCH)?;
    let next = future.first();
    let positive = future.iter().find(|r| r.amount.minor() > 0);
    if next.map_or(0, |r| r.opening.minor()) != balance
        || positive.map_or(0, |r| r.opening.minor()) != balance
    {
        return Err(MISMATCH);
    }
    Ok(obj([
        (
            "method",
            J::string(match &item.method {
                ReleaseMethod::Aram => "ARAM",
                ReleaseMethod::Ordered(_) => "ordered",
            }),
        ),
        ("policy", J::string(item.origin.policy.to_string())),
        ("workpaper", J::string(item.origin.locator.to_string())),
        (
            "workpaper_digest",
            J::string(item.origin.source_digest.to_hex()),
        ),
        ("approval", J::string(item.origin.approval.to_string())),
        ("remaining_cents", money(balance)),
        ("remaining_periods", J::unsigned(future.len() as u64)),
        (
            "last_period",
            J::string(item.releases.last().ok_or(MISMATCH)?.period.to_string()),
        ),
        ("next", next.map_or(J::Null, installment)),
        ("next_positive", positive.map_or(J::Null, installment)),
    ]))
}

pub(crate) fn describe(schedule: &J) -> Option<String> {
    let J::Object(items) = schedule else {
        return None;
    };
    let mut out = String::new();
    for (id, item) in items {
        write!(
            out,
            "\nExcess ADIT {id} · {} · {} USD cents remaining",
            item.get("method")?.as_str()?,
            item.get("remaining_cents")?.as_str()?
        )
        .ok()?;
        let next = item.get("next")?;
        if next == &J::Null {
            out.push_str(" · schedule complete");
            continue;
        }
        let amount = next.get("release_cents")?.as_str()?;
        write!(
            out,
            " · scheduled {} {amount} cents",
            next.get("period")?.as_str()?
        )
        .ok()?;
        let positive = item.get("next_positive")?;
        if amount == "0" && positive != &J::Null {
            write!(
                out,
                " · next positive release {} {} cents",
                positive.get("period")?.as_str()?,
                positive.get("release_cents")?.as_str()?
            )
            .ok()?;
        }
    }
    Some(out)
}

impl Schedules {
    pub(super) fn register(
        &mut self,
        p: &Workpaper,
        value: &J,
        excess: &Excess,
    ) -> Checked<ScopeId> {
        let r = fields(
            value,
            &[
                "item",
                "origin_lf",
                "principal",
                "evidence",
                "recovery_state",
                "start",
            ],
        )?;
        let raw = text(&r["origin_lf"])?;
        let fact = LegalFactId::parse(raw)
            .ok()
            .filter(|f| f.to_string() == raw)
            .ok_or("invalid regulatory legal fact")?;
        let date = parse_civil_date_strict(&format!("{}-01", text(&r["start"])?))
            .map_err(|_| "invalid release start")?;
        let start = Month::new(date.year(), date.month()).map_err(|_| "invalid release start")?;
        let item = id(&r["item"])?;
        let judgment = Judgment {
            item: item.clone(),
            origin_lf: fact,
            principal: id(&r["principal"])?,
            evidence: digest(&r["evidence"])?,
            recovery: match text(&r["recovery_state"])? {
                "Probable" => Recovery::Probable,
                "Uncertain" => Recovery::Uncertain,
                "Disallowed" => Recovery::Disallowed,
                _ => return Err("unknown regulatory recovery state"),
            },
        };
        let source = RegItem::excess_adit(p, judgment, start, excess)
            .map_err(|_| "unqualified regulatory liability")?;
        let versions = self.0.entry(item.clone()).or_default();
        if p.generation != versions.len() as u64
            || versions.last().is_some_and(|old| {
                old.origin.period != p.period
                    || old.releases.len() != source.releases.len()
                    || old.releases.first().map(|v| v.period) != Some(start)
            })
        {
            return Err("regulatory item or schedule horizon changed");
        }
        versions.push(source);
        Ok(item)
    }

    // Earlier approved releases may refer to the prior recognition vintage.
    // Before publication, require every due month to use the current one,
    // including explicit zero installments. Later months can be outside the cut.
    pub(super) fn check_coverage(
        &self,
        periods: &BTreeMap<(String, String), Period>,
    ) -> Checked<()> {
        let horizon = periods
            .values()
            .filter(|p| p.current.book.id == "bk_gas")
            .map(|p| p.current.period)
            .max();
        for (id, versions) in &self.0 {
            let origin = versions.last().ok_or(MISMATCH)?;
            for row in &origin.releases {
                if Some(row.period) > horizon {
                    break;
                }
                let version = periods
                    .get(&(origin.origin.book.id.into(), row.period.to_string()))
                    .and_then(|p| p.releases.as_ref())
                    .and_then(|r| r.generations.get(id))
                    .ok_or("missing scheduled regulatory release")?;
                if *version != origin.origin.generation {
                    return Err("stale regulatory release");
                }
            }
        }
        Ok(())
    }

    /// Only opted-in excess liabilities travel across months. Fuel and
    /// unrelated remeasurements can share 254 but must stay outside this sum.
    pub(super) fn reconcile_balances(
        &self,
        periods: &mut BTreeMap<(String, String), Period>,
    ) -> Checked<()> {
        let mut opening = 0i128;
        for p in periods
            .values_mut()
            .filter(|p| p.current.book.id == "bk_gas")
        {
            let month = p.current.period;
            let mut remaining = Map::new();
            let mut schedule = Map::new();
            let mut scheduled = 0i128;
            let mut recognized = 0i128;
            for (name, versions) in &self.0 {
                let current = versions.last().ok_or(MISMATCH)?;
                if current.origin.period > month
                    || current.releases.last().ok_or(MISMATCH)?.period < month
                {
                    continue;
                }
                let first = current.releases.first().ok_or(MISMATCH)?;
                if current.origin.period == month {
                    if current.origin.source_digest != p.current.source_digest {
                        return Err(MISMATCH);
                    }
                    for line in &p.fold.register {
                        if line.account == "254"
                            && OutboxKey::parse(&line.key)
                                .map_err(|_| MISMATCH)?
                                .slot_kind()
                                == "close-adit"
                        {
                            recognized = match line.side {
                                Side::Credit => recognized.checked_add(line.minor),
                                Side::Debit => recognized.checked_sub(line.minor),
                            }
                            .ok_or(OVERFLOW)?;
                        }
                    }
                    if recognized != first.opening.minor() {
                        return Err(MISMATCH);
                    }
                }
                let (balance, next) = if month < first.period {
                    (first.opening, 0)
                } else {
                    let index = current
                        .releases
                        .binary_search_by_key(&month, |r| r.period)
                        .map_err(|_| MISMATCH)?;
                    (
                        current.releases.get(index).ok_or(MISMATCH)?.closing,
                        index + 1,
                    )
                };
                scheduled = scheduled.checked_add(balance.minor()).ok_or(OVERFLOW)?;
                remaining.insert(name.to_string(), money(balance.minor()));
                schedule.insert(name.to_string(), upcoming(current, next, balance.minor())?);
            }
            let released = p.releases.as_ref().map_or(0, |r| r.total);
            let closing = opening
                .checked_add(recognized)
                .and_then(|n| n.checked_sub(released))
                .ok_or(OVERFLOW)?;
            if closing != scheduled {
                return Err(MISMATCH);
            }
            if let Some(base) = p.endings.last() {
                let purchases = p
                    .costs
                    .as_ref()
                    .and_then(|costs| costs.stations.as_ref())
                    .map_or(0, |stations| stations.purchased_gas_cents);
                base.reconcile(&p.fold, p.current.book.entity, closing, purchases)?;
            }
            if !remaining.is_empty() {
                p.excess_adit = Some(Liability {
                    balance: obj([
                        ("opening_cents", money(opening)),
                        ("recognized_cents", money(recognized)),
                        ("released_cents", money(released)),
                        ("closing_cents", money(closing)),
                        ("closing_by_item_cents", J::Object(remaining)),
                    ]),
                    schedule: J::Object(schedule),
                });
            }
            opening = closing;
        }
        Ok(())
    }
}

pub(super) struct Releases {
    pub(super) detail: J,
    generations: BTreeMap<ScopeId, u64>,
    last_key: Option<String>,
    total: i128,
}

impl Releases {
    pub(super) fn released(&self) -> i128 {
        self.total
    }

    pub(super) fn active_key(&self) -> Option<&String> {
        self.last_key.as_ref().filter(|_| self.total > 0)
    }

    pub(super) fn reconcile(&self, fold: &ShadowFold) -> Checked<()> {
        let mut released = 0i128;
        let mut credit = 0i128;
        for row in &fold.register {
            // Other slots can credit 254 (ADIT and fuel) in this same month.
            if OutboxKey::parse(&row.key)
                .map_err(|_| MISMATCH)?
                .slot_kind()
                != "close-regamort"
            {
                continue;
            }
            let (balance, side) = match row.account.as_str() {
                "254" => (&mut released, Side::Debit),
                "407.4" => (&mut credit, Side::Credit),
                _ => return Err(MISMATCH),
            };
            *balance = if row.side == side {
                balance.checked_add(row.minor)
            } else {
                balance.checked_sub(row.minor)
            }
            .ok_or(OVERFLOW)?;
        }
        if released != self.total || credit != self.total {
            return Err(MISMATCH);
        }
        Ok(())
    }
}

pub(super) fn replay(
    value: &J,
    p: &Workpaper,
    world: &WorldId,
    sources: &Schedules,
    prior: Option<Releases>,
    log: &mut OutboxLog,
    secret: &str,
    receipts: &mut Vec<J>,
) -> Checked<Releases> {
    if p.book.id != "bk_gas" {
        return Err("regulatory releases require gas");
    }
    let mut items = Map::new();
    let mut generations = BTreeMap::new();
    let mut opening = 0i128;
    let mut total = 0i128;
    let mut closing = 0i128;
    for v in array(value)? {
        let r = fields(v, &["item", "workpaper", "workpaper_digest"])?;
        let item = id(&r["item"])?;
        let locator = id(&r["workpaper"])?;
        let pin = digest(&r["workpaper_digest"])?;
        let source = sources
            .0
            .get(&item)
            .and_then(|vs| {
                vs.iter()
                    .find(|s| s.origin.locator == locator && s.origin.source_digest == pin)
            })
            .ok_or("unknown regulatory source vintage")?;
        let origin = &source.origin;
        let (index, row) = source
            .releases
            .iter()
            .enumerate()
            .find(|(_, r)| r.period == p.period)
            .ok_or("release outside schedule")?;
        if generations
            .insert(item.clone(), origin.generation)
            .is_some()
        {
            return Err("duplicate regulatory release");
        }
        opening = opening.checked_add(row.opening.minor()).ok_or(OVERFLOW)?;
        total = total.checked_add(row.amount.minor()).ok_or(OVERFLOW)?;
        closing = closing.checked_add(row.closing.minor()).ok_or(OVERFLOW)?;
        items.insert(
            item.to_string(),
            obj([
                (
                    "origin_lf",
                    J::string(source.judgment.origin_lf.to_string()),
                ),
                (
                    "principal",
                    J::string(source.judgment.principal.to_string()),
                ),
                ("evidence", J::string(source.judgment.evidence.to_hex())),
                (
                    "recovery_state",
                    J::string(match source.judgment.recovery {
                        Recovery::Probable => "Probable",
                        Recovery::Uncertain | Recovery::Disallowed => return Err(MISMATCH),
                    }),
                ),
                (
                    "method",
                    J::string(match &source.method {
                        ReleaseMethod::Aram => "ARAM",
                        ReleaseMethod::Ordered(_) => "ordered",
                    }),
                ),
                (
                    "start",
                    J::string(source.releases.first().ok_or(MISMATCH)?.period.to_string()),
                ),
                ("policy", J::string(origin.policy.to_string())),
                ("workpaper", J::string(locator.to_string())),
                ("workpaper_digest", J::string(pin.to_hex())),
                ("approval", J::string(origin.approval.to_string())),
                ("ledger", J::string(origin.ledger.to_hex())),
                ("origin_period", J::string(origin.period.to_string())),
                ("installment", J::Number((index + 1).to_string())),
                ("periods", J::Number(source.releases.len().to_string())),
                ("opening_cents", money(row.opening.minor())),
                ("release_cents", money(row.amount.minor())),
                ("closing_cents", money(row.closing.minor())),
            ]),
        );
    }
    if generations.is_empty() {
        return Err("empty regulatory release list");
    }
    if let Some(old) = &prior
        && (generations.len() != old.generations.len()
            || old
                .generations
                .iter()
                .any(|(k, g)| generations.get(k).is_none_or(|n| n < g)))
    {
        return Err("regulatory correction drops or regresses a source");
    }
    if opening.checked_sub(total) != Some(closing) {
        return Err(MISMATCH);
    }
    let detail = obj([
        ("items", J::Object(items)),
        ("opening_cents", money(opening)),
        ("release_cents", money(total)),
        ("closing_cents", money(closing)),
    ]);
    let supersedes = prior.as_ref().and_then(Releases::active_key).cloned();
    let mut last_key = prior.and_then(|old| old.last_key);
    if total > 0 || supersedes.is_some() {
        let generation = match &last_key {
            Some(key) => OutboxKey::parse(key)
                .map_err(|_| MISMATCH)?
                .generation()
                .checked_add(1)
                .ok_or(OVERFLOW)?,
            None => 0,
        };
        let transfer = UsdTransfer {
            key: format!(
                "fpline1:{world}:fa.close-regamort:{}:{}.{}:PM{}:g{generation}",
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
            debit: "254".into(),
            credit: "407.4".into(),
            debit_citation: "18 CFR Part 201 Account 254".into(),
            credit_citation: "18 CFR Part 201 Account 407.4".into(),
            cents: total,
        };
        let info = Map::from([
            ("slot".into(), J::string("close-regamort")),
            ("regulatory".into(), detail.clone()),
        ]);
        let (key, receipt) = append(log, secret, transfer, info, None)?;
        last_key = Some(key);
        receipts.push(receipt);
    }
    Ok(Releases {
        detail,
        generations,
        last_key,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_books::tax::{Amortization, remeasure};
    use fpline_fa_bridge::{ChartOfAccounts, ShadowExecutor};
    use fpline_money::UsdMoney;

    #[test]
    fn a_balanced_reclassification_must_release_exactly_the_due_installment() {
        let origin = Workpaper {
            locator: ScopeId::parse("wkp_origin").unwrap(),
            policy: ScopeId::parse("pol_aram").unwrap(),
            approval: ScopeId::parse("approval_origin").unwrap(),
            ledger: hash(b"origin ledger"),
            period: Month::new(2024, 12).unwrap(),
            book: books()
                .unwrap()
                .into_iter()
                .find(|b| b.id == "bk_gas")
                .unwrap(),
            source_digest: hash(b"approved origin"),
            generation: 0,
            replaces: None,
        };
        let usd = UsdMoney::new;
        let excess = remeasure(
            usd(100),
            usd(0),
            3500,
            2100,
            Amortization::Protected(vec![usd(50), usd(50)]),
        )
        .unwrap();
        let mut schedules = Schedules::default();
        let judgment = obj([
            ("item", J::string("rga_test")),
            (
                "origin_lf",
                J::string(format!("lf_{}", hash(b"order").to_hex())),
            ),
            ("principal", J::string("synthetic_controller")),
            ("evidence", J::string(hash(b"decision").to_hex())),
            ("recovery_state", J::string("Probable")),
            ("start", J::string("2025-01")),
        ]);
        let id = schedules.register(&origin, &judgment, &excess).unwrap();
        let cohort = schedules.0[&id].last().unwrap();
        let next = upcoming(cohort, 1, 7).unwrap();
        let installment = next.get("next").unwrap();
        assert_eq!(installment.get("period"), Some(&J::string("2025-02")));
        assert_eq!(installment.get("release_cents"), Some(&money(7)));
        assert_eq!(installment.get("closing_cents"), Some(&money(0)));
        assert_eq!(next.get("next_positive"), Some(installment));
        assert_eq!(upcoming(cohort, 1, 14), Err(MISMATCH));
        assert_eq!(upcoming(cohort, 2, 7), Err(MISMATCH));
        assert_eq!(upcoming(cohort, 2, 0).unwrap().get("next"), Some(&J::Null));
        let refs = J::Array(vec![obj([
            ("item", J::string("rga_test")),
            ("workpaper", J::string(origin.locator.to_string())),
            ("workpaper_digest", J::string(origin.source_digest.to_hex())),
        ])]);
        let release = Workpaper {
            locator: ScopeId::parse("wkp_release").unwrap(),
            approval: ScopeId::parse("approval_release").unwrap(),
            period: Month::new(2025, 1).unwrap(),
            source_digest: hash(&fpline_envelope::json::encode(&refs).unwrap()),
            ledger: hash(b"release ledger"),
            ..origin
        };
        release.check(None).unwrap();
        let secret = hash(b"synthetic release").to_hex();
        let mut log = OutboxLog::new(&secret)
            .unwrap()
            .with_compat_version("fpline.books-replay/1");
        let mut receipts = Vec::new();
        let rows = replay(
            &refs,
            &release,
            &WorldId::parse("sho.deplocal.1").unwrap(),
            &schedules,
            None,
            &mut log,
            &secret,
            &mut receipts,
        )
        .unwrap();
        assert_eq!(receipts.len(), 1);
        let chart = ChartOfAccounts::from_toml(include_str!(
            "../../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap();
        let mut fold = ShadowExecutor::new(&chart, BTreeMap::new())
            .fold(log.documents(), &secret)
            .unwrap();
        assert_eq!(fold.balance("GasCo", "254", "USD").debit_minor, 7);
        assert_eq!(fold.balance("GasCo", "407.4", "USD").credit_minor, 7);
        rows.reconcile(&fold).unwrap();
        // Both sides still match each other, but neither matches the schedule.
        for line in &mut fold.register {
            line.minor += 1;
        }
        assert_eq!(rows.reconcile(&fold), Err(MISMATCH));
    }
}
