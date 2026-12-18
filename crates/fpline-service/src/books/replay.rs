//! Replay only a trusted, independently pinned synthetic package. No RPC
//! supplies amounts, entries, approvals, credentials or current-vintage claims.
use super::*;
use fpline_books::{
    check_budget,
    tax::{Amortization, Excess, deferred, remeasure},
};
use fpline_claim::ScopeId;
use fpline_core::hash::hash;
use fpline_envelope::json;
use fpline_fa_bridge::{
    ChartOfAccounts, EntryClass, OutboxBody, OutboxDocument, OutboxKey, OutboxLog, PostingLine,
    ShadowExecutor, Side, WorkflowIntent, WorkpaperBinding, compile_workflow_intent,
    parse_civil_date_strict,
};
use fpline_formats::outbox::{UsdSummary, UsdTransfer};
use fpline_money::UsdMoney;
use fpline_time::Month;
use std::collections::BTreeSet;

const SCHEMA: &str = "fpline.books-replay/1";
const GAS: &str = include_str!("../../../../registries/charts/ferc_part_201.toml");
const OIL: &str = include_str!("../../../../registries/charts/ferc_part_352.toml");

pub(super) fn fields<'a>(v: &'a J, names: &[&str]) -> Checked<&'a Map> {
    let J::Object(m) = v else {
        return Err("expected object");
    };
    if m.len() != names.len() || names.iter().any(|k| !m.contains_key(*k)) {
        return Err("unexpected or missing field");
    }
    Ok(m)
}
pub(super) fn array(v: &J) -> Checked<&[J]> {
    if let J::Array(v) = v {
        Ok(v)
    } else {
        Err("expected list")
    }
}
pub(super) fn text(v: &J) -> Checked<&str> {
    v.as_str()
        .filter(|s| !s.is_empty() && s.len() <= 256)
        .ok_or("expected bounded text")
}
pub(super) fn id(v: &J) -> Checked<ScopeId> {
    ScopeId::parse(text(v)?).map_err(|_| "invalid identifier")
}
pub(super) fn digest(v: &J) -> Checked<Digest> {
    let s = text(v)?;
    Digest::parse_hex(s)
        .ok()
        .filter(|d| d.as_bytes() != &[0; 32] && d.to_hex() == s)
        .ok_or("invalid digest")
}
pub(super) fn number(v: &J) -> Checked<u16> {
    let J::Number(n) = v else {
        return Err("expected unsigned integer");
    };
    n.parse::<u16>()
        .ok()
        .filter(|x| x.to_string() == *n)
        .ok_or("invalid integer")
}
pub(super) fn cents(v: &J) -> Checked<UsdMoney> {
    let s = text(v)?;
    s.parse::<i128>()
        .ok()
        .filter(|n| n.to_string() == s)
        .map(UsdMoney::new)
        .ok_or("expected integer USD cents string")
}

fn parse_returns(row: &J, ending: Option<&ending::Basis>) -> Checked<ReturnInputs> {
    let r = fields(
        row,
        &[
            "income_cents",
            if ending.is_some() {
                "ending_rate_base"
            } else {
                "rate_base_cents"
            },
            "equity_bps",
            "debt_return_cents",
        ],
    )?;
    Ok(ReturnInputs {
        income: cents(&r["income_cents"])?,
        rate_base: match ending {
            Some(base) => base.rate_base(),
            None => cents(&r["rate_base_cents"])?,
        },
        equity_bps: number(&r["equity_bps"])?,
        debt_return: cents(&r["debt_return_cents"])?,
    })
}

fn parse_financials(
    v: &J,
    returns: ReturnInputs,
    capital: Option<&capital::Capital>,
) -> Checked<Financials> {
    use metrics::{Drivers, Project};
    let row = fields(
        v,
        &[
            "operating_income_cents",
            "da_cents",
            "adjustments",
            "capex",
            "cash_interest_cents",
            "cash_taxes_cents",
            "preferred_cents",
            "nci_cents",
            "dcf_items",
            "declared_cents",
            "debt_cents",
            "ltm_adjusted_cents",
            "ebit_cents",
            "tax_bps",
            "average_invested_cents",
            "reported_dcf_cents",
        ],
    )?;
    let items = |name: &str| {
        array(&row[name])?
            .iter()
            .map(|line| {
                let m = fields(line, &["reason", "amount_cents"])?;
                Ok((id(&m["reason"])?, cents(&m["amount_cents"])?))
            })
            .collect::<Checked<Vec<_>>>()
    };
    let mut capex = Vec::new();
    let mut projects = BTreeSet::new();
    let mut names = Vec::new();
    for line in array(&row["capex"])? {
        let m = fields(line, &["project", "amount_cents", "qualification"])?;
        let name = id(&m["project"])?;
        names.push(name.to_string());
        if !projects.insert(name) {
            return Err("duplicate capital project");
        }
        let amount = cents(&m["amount_cents"])?;
        if amount.minor() < 0 {
            return Err("negative capital spending");
        }
        let project = match &m["qualification"] {
            J::Null => None,
            q => {
                let tag = fields(q, &["rules", "kind", "evidence"])?;
                if text(&tag["rules"])? != metrics::CAPEX_VERSION {
                    return Err("unknown capex rule");
                }
                let evidence = id(&tag["evidence"])?;
                Some(match text(&tag["kind"])? {
                    "incremental_capacity" => Project::IncrementalCapacity {
                        certificate: evidence,
                    },
                    "new_service" => Project::NewService {
                        binding_agreement: evidence,
                    },
                    "acquisition" => Project::Acquisition {
                        transaction: evidence,
                    },
                    "existing_service" => Project::ExistingService {
                        work_order: evidence,
                    },
                    _ => return Err("unknown project qualification"),
                })
            }
        };
        capex.push((project, amount));
    }
    let reported_dcf = match &row["reported_dcf_cents"] {
        J::Null => None,
        reported => Some(fpline_money::Rational::from_integer(
            cents(reported)?.minor(),
        )),
    };
    let drivers = Drivers {
        returns,
        operating_income: cents(&row["operating_income_cents"])?,
        depreciation_amortization: cents(&row["da_cents"])?,
        adjustments: items("adjustments")?,
        capex,
        cash_interest: cents(&row["cash_interest_cents"])?,
        cash_taxes: cents(&row["cash_taxes_cents"])?,
        preferred_distributions: cents(&row["preferred_cents"])?,
        distributions_to_nci: cents(&row["nci_cents"])?,
        dcf_items: items("dcf_items")?,
        declared: cents(&row["declared_cents"])?,
        debt: cents(&row["debt_cents"])?,
        ltm_adjusted: cents(&row["ltm_adjusted_cents"])?,
        ebit: cents(&row["ebit_cents"])?,
        tax_bps: number(&row["tax_bps"])?,
        average_invested: cents(&row["average_invested_cents"])?,
    };
    Ok(Financials {
        capital: capital
            .map(|c| c.financial_link(&drivers, &names))
            .transpose()?,
        drivers,
        reported_dcf,
        source: v.clone(),
    })
}

// An increase in the Part 352 deferred tax liability debits 671. A decrease
// reverses both the amounts and their account-specific paragraph witnesses.
fn tax_transfer(p: &Workpaper, v: &J) -> Checked<(i128, Map, Option<Excess>)> {
    let mut detail = Map::new();
    let mut excess = None;
    let amount = match p.book.part {
        "201" => {
            // The approved policy directs the unprotected schedule in cents.
            // A protected row supplies underlying basis reversals instead.
            let ordered = v.get("ordered_cents").is_some();
            let schedule = if ordered {
                "ordered_cents"
            } else {
                "reversals_cents"
            };
            let r = fields(
                v,
                &[
                    "book_basis_cents",
                    "tax_basis_cents",
                    "old_bps",
                    "new_bps",
                    schedule,
                    "debit_citation",
                    "credit_citation",
                ],
            )?;
            if text(&r["debit_citation"])? != "18 CFR Part 201, account 282, paragraph A"
                || text(&r["credit_citation"])? != "18 CFR Part 201, account 254, paragraph A"
            {
                return Err("missing account witness");
            }
            let amounts = array(&r[schedule])?
                .iter()
                .map(cents)
                .collect::<Checked<Vec<_>>>()?;
            let policy = if ordered {
                Amortization::Ordered {
                    order: p.policy.clone(),
                    installments: amounts,
                }
            } else {
                Amortization::Protected(amounts)
            };
            let result = remeasure(
                cents(&r["book_basis_cents"])?,
                cents(&r["tax_basis_cents"])?,
                number(&r["old_bps"])?,
                number(&r["new_bps"])?,
                policy,
            )
            .map_err(|_| "invalid rate cut or schedule")?;
            detail.insert("prior_cents".into(), money(result.old.minor()));
            detail.insert("revised_cents".into(), money(result.revised.minor()));
            detail.insert(
                if ordered {
                    "ordered_cents"
                } else {
                    "aram_cents"
                }
                .into(),
                J::Array(
                    result
                        .installments
                        .iter()
                        .map(|x| money(x.minor()))
                        .collect(),
                ),
            );
            let liability = result.liability_254.minor();
            excess = Some(result);
            liability
        }
        "352" => {
            let r = fields(
                v,
                &[
                    "opening_difference_cents",
                    "closing_difference_cents",
                    "rate_bps",
                    "debit_citation",
                    "credit_citation",
                ],
            )?;
            if text(&r["debit_citation"])? != "18 CFR Part 352, account 671(a)"
                || text(&r["credit_citation"])? != "18 CFR Part 352, account 64(a)"
            {
                return Err("missing account witness");
            }
            let bps = number(&r["rate_bps"])?;
            let liability = |k: &str| -> Checked<i128> {
                let d = cents(&r[k])?;
                if d.minor() < 0 {
                    return Err("asset classification required");
                }
                deferred(d, bps)
                    .map(|q| q.minor())
                    .map_err(|_| "invalid tax provision")
            };
            let before = liability("opening_difference_cents")?;
            let after = liability("closing_difference_cents")?;
            detail.insert("prior_cents".into(), money(before));
            detail.insert("revised_cents".into(), money(after));
            after - before
        }
        _ => return Err("unsupported book"),
    };
    if amount == 0 {
        return Err("no posting amount");
    }
    Ok((amount, detail, excess))
}

fn compile(
    p: &Workpaper,
    world: &WorldId,
    tax: &J,
    head: &str,
    prior: Option<String>,
) -> Checked<(UsdTransfer, Map, Option<Excess>)> {
    let (amount, detail, excess) = tax_transfer(p, tax)?;
    let (debit, credit) = if p.book.part == "201" {
        ("282", "254")
    } else {
        ("671", "64")
    };
    let citation = |k| text(tax.get(k).ok_or("missing account witness")?).map(str::to_owned);
    let mut transfer = UsdTransfer {
        key: format!(
            "fpline1:{world}:fa.close-adit:{}:{}.{}:PM{}:g{}",
            p.book.id, p.book.entity, p.book.system, p.period, p.generation
        ),
        effective_date: p.period.end_inclusive().to_string(),
        locator: p.locator.to_string(),
        workpaper: p.source_digest,
        ledger_vintage: p.ledger,
        approval: p.approval.to_string(),
        policy: p.policy.to_string(),
        predecessor: head.to_owned(),
        supersedes: prior,
        debit: debit.to_owned(),
        credit: credit.to_owned(),
        debit_citation: citation("debit_citation")?,
        credit_citation: citation("credit_citation")?,
        cents: amount.checked_abs().ok_or("amount overflow")?,
    };
    if amount < 0 {
        std::mem::swap(&mut transfer.debit, &mut transfer.credit);
        std::mem::swap(&mut transfer.debit_citation, &mut transfer.credit_citation);
    }
    Ok((transfer, detail, excess))
}

fn transfer_entry(
    t: &UsdTransfer,
    parties: Option<&BTreeMap<ScopeId, UsdMoney>>,
) -> Checked<Option<fpline_fa_bridge::PostEntry>> {
    let key = OutboxKey::parse(&t.key).map_err(|_| "invalid key")?;
    let line = |side, account: &str, citation: &str, amount: UsdMoney, party: Option<&ScopeId>| {
        PostingLine {
            entity: key.entity().to_owned(),
            account: account.into(),
            side,
            amount: amount.as_money(),
            dimensions: party
                .map(|id| BTreeMap::from([("party".into(), id.to_string())]))
                .unwrap_or_default(),
            ecfr_citation: Some(citation.into()),
            memo: None,
        }
    };
    let refund = key.slot_kind() == "close-refund";
    let withdrawal = matches!(
        key.slot_kind(),
        "close-tracker" | "close-refund" | "close-regamort" | "rev-firm" | "rev-usage"
    ) && t.cents == 0;
    if parties.is_some() != (refund && !withdrawal) {
        return Err("refund party scope mismatch");
    }
    let entry = if withdrawal {
        None
    } else {
        let mut lines = Vec::new();
        let mut pair = |amount, party| {
            lines.push(line(
                Side::Debit,
                &t.debit,
                &t.debit_citation,
                amount,
                party,
            ));
            lines.push(line(
                Side::Credit,
                &t.credit,
                &t.credit_citation,
                amount,
                party,
            ));
        };
        if let Some(parties) = parties {
            if parties.is_empty()
                || parties
                    .values()
                    .try_fold(0_i128, |n, v| n.checked_add(v.minor()))
                    != Some(t.cents)
            {
                return Err("refund party total mismatch");
            }
            for (shipper, amount) in parties {
                pair(*amount, Some(shipper));
            }
        } else {
            pair(UsdMoney::new(t.cents), None);
        }
        Some(
            compile_workflow_intent(match key.slot_kind() {
                "close-refund" => WorkflowIntent::Accrue {
                    description: "Synthetic rate refund provision".into(),
                    lines,
                },
                "close-tracker" => WorkflowIntent::Accrue {
                    description: "Synthetic compressor fuel deferral".into(),
                    lines,
                },
                "close-adit" => WorkflowIntent::Reclass {
                    description: "Synthetic deferred tax workpaper".into(),
                    lines,
                },
                "close-regamort" => WorkflowIntent::Reclass {
                    description: "Synthetic excess ADIT release".into(),
                    lines,
                },
                "rev-firm" | "rev-usage" => {
                    WorkflowIntent::PostEntry(fpline_fa_bridge::PostEntry {
                        description: "Synthetic transportation collections".into(),
                        source_workflow: None,
                        lines,
                    })
                }
                _ => return Err("unsupported Books slot"),
            })
            .map_err(|_| "invalid money intent")?,
        )
    };
    Ok(entry)
}

pub(super) fn append(
    log: &mut OutboxLog,
    secret: &str,
    t: UsdTransfer,
    mut receipt: Map,
    parties: Option<&BTreeMap<ScopeId, UsdMoney>>,
) -> Checked<(String, J)> {
    let entry = transfer_entry(&t, parties)?;
    if entry.is_some() {
        receipt.insert("debit".into(), J::string(&t.debit));
        receipt.insert("credit".into(), J::string(&t.credit));
    }
    append_summary(log, secret, t.into(), receipt, entry)
}

pub(super) fn append_summary(
    log: &mut OutboxLog,
    secret: &str,
    t: UsdSummary,
    mut receipt: Map,
    entry: Option<fpline_fa_bridge::PostEntry>,
) -> Checked<(String, J)> {
    let key = OutboxKey::parse(&t.key).map_err(|_| "invalid key")?;
    let withdrawal_reason = match key.slot_kind() {
        "rev-firm" | "rev-usage" => "Approved transportation revenue component reduced to zero",
        "close-regamort" => "Approved regulatory release reduced to zero",
        "close-refund" => "Approved refund provision removed",
        "close-tracker" => "Approved fuel deferral removed",
        _ => "Approved capital activity reduced to zero",
    };
    if let Some(e) = &entry {
        if e.lines.len() > 32 {
            return Err("516 EntryBudgetExceeded");
        }
        for side in [Side::Debit, Side::Credit] {
            let total = e
                .lines
                .iter()
                .filter(|l| l.side == side)
                .try_fold(0_i128, |n, l| n.checked_add(l.amount.minor()));
            if total != Some(t.cents) || t.cents <= 0 {
                return Err("513 summary does not match balanced USD legs");
            }
        }
    } else if t.cents != 0 {
        return Err("nonzero withdrawal");
    }
    let withdrawal = entry.is_none();
    let body = OutboxBody {
        key,
        principal_scope: "synthetic-books".into(),
        preparer: "fplined-books".into(),
        effective_date: parse_civil_date_strict(&t.effective_date)
            .map_err(|_| "invalid month end")?,
        entry_class: match &t.supersedes {
            Some(k) if withdrawal => EntryClass::Withdrawal {
                target_key: k.clone(),
                reason: withdrawal_reason.into(),
            },
            None if withdrawal => return Err("missing withdrawal target"),
            None => EntryClass::Original,
            Some(k) => EntryClass::Supersession {
                supersedes_key: k.clone(),
                reason: "Approved workpaper correction".into(),
            },
        },
        evidence_refs: vec![
            t.locator.clone(),
            format!("approval:{}", t.approval),
            format!("policy:{}", t.policy),
            format!("ledger:{}", t.ledger_vintage.to_hex()),
        ],
        workpaper: Some(WorkpaperBinding {
            workpaper_digest: format!("blake3:{}", t.workpaper.to_hex()),
            expected_predecessor: t.predecessor.clone(),
            compat_version: SCHEMA.into(),
        }),
        entry,
    };
    let doc = OutboxDocument::seal(body, secret).map_err(|_| "could not seal money intent")?;
    if matches!(
        doc.body.key.slot_kind(),
        "capex"
            | "inservice"
            | "close-afudc"
            | "close-depr"
            | "close-regamort"
            | "om-transmission"
            | "om-ag"
            | "payroll-accrual"
            | "close-advalorem"
    ) && doc
        .encode_json()
        .map_err(|_| "invalid summary outbox")?
        .len()
        > 8 * 1024
    {
        return Err("516 EntryBudgetExceeded");
    }
    let current = t.workpaper;
    let predecessor = log.head_digest().to_owned();
    let outcome = log
        .append_bound(doc, &format!("blake3:{}", current.to_hex()), &predecessor)
        .map_err(|_| "outbox rejected workpaper")?;
    let saved = outcome.receipt();
    let key = saved.key.clone();
    receipt.extend([
        ("key".into(), J::string(&saved.key)),
        ("body_digest".into(), J::string(&saved.body_digest)),
        ("workpaper_digest".into(), J::string(current.to_hex())),
        ("workpaper".into(), J::string(t.locator)),
        ("approval".into(), J::string(t.approval)),
        ("ledger".into(), J::string(t.ledger_vintage.to_hex())),
        ("policy".into(), J::string(t.policy)),
        ("effective_date".into(), J::string(t.effective_date)),
        ("predecessor".into(), J::string(predecessor)),
        ("amount_cents".into(), money(t.cents)),
    ]);
    if t.cents == 0 {
        receipt.insert(
            "withdraws".into(),
            J::string(t.supersedes.ok_or("missing withdrawal target")?),
        );
    }
    Ok((key, J::Object(receipt)))
}

struct Intake<'a> {
    node: &'a ServiceNode,
    seen: BTreeSet<ScopeId>,
    collections: transport::Collections,
    schedules: regulatory::Schedules,
    operating: accruals::Sources,
}

fn replay_month(
    book: Book,
    period: Month,
    previous: Option<&Period>,
    vintages: &[J],
    comparison: Option<&J>,
    world: &WorldId,
    secret: &str,
    chart: &ChartOfAccounts,
    intake: &mut Intake<'_>,
) -> Checked<Period> {
    check_budget(vintages.len()).map_err(|_| "516 EntryBudgetExceeded")?;
    let mut log = OutboxLog::new(secret)
        .map_err(|_| "shadow executor unavailable")?
        .with_compat_version(SCHEMA);
    let mut receipts = vec![];
    let mut latest = None;
    let mut previous_key = None;
    let mut origin = None;
    let mut releases = None;
    let mut transport = None;
    let mut adjustments = adjustment::History::default();
    let mut capital = None;
    let mut costs = None;
    let mut endings = Vec::new();
    let mut approvals = BTreeSet::new();
    let mut ledgers = BTreeSet::new();
    let mut cuts = Vec::new();
    let mut archive = export::Archive::default();
    for v in vintages {
        let approved = fields(v, &["workpaper", "approved_digest", "approval"])?;
        let source = &approved["workpaper"];
        let mut names = vec![
            "locator",
            "world",
            "book",
            "period",
            "ledger",
            "policy",
            "generation",
            "replaces",
            "tax",
            "returns",
        ];
        if source.get("financials").is_some() {
            names.push("financials");
        }
        if source.get("revenue_bridge").is_some() {
            names.push("revenue_bridge");
        }
        if source.get("transport").is_some() {
            names.push("transport");
        }
        if source.get("capital").is_some() {
            names.push("capital");
        }
        for field in [
            "regulatory_origin",
            "regulatory_releases",
            "operating_accruals",
            "station_windows",
        ] {
            if source.get(field).is_some() {
                names.push(field);
            }
        }
        let r = fields(source, &names)?;
        let raw = json::encode(source).map_err(|_| "invalid workpaper")?;
        let current = digest(&approved["approved_digest"])?;
        if hash(&raw) != current
            || text(&r["world"])? != world.to_string()
            || text(&r["book"])? != book.id
            || text(&r["period"])? != period.to_string()
        {
            return Err("workpaper digest or scope mismatch");
        }
        let paper = Workpaper {
            book,
            period,
            locator: id(&r["locator"])?,
            approval: id(&approved["approval"])?,
            ledger: digest(&r["ledger"])?,
            source_digest: current,
            policy: id(&r["policy"])?,
            generation: number(&r["generation"])?.into(),
            replaces: if r["replaces"] == J::Null {
                None
            } else {
                Some(digest(&r["replaces"])?)
            },
        };
        if !intake.seen.insert(paper.locator.clone())
            || !approvals.insert(paper.approval.clone())
            || !ledgers.insert(paper.ledger)
        {
            return Err("reused workpaper identity, approval or ledger vintage");
        }
        let prior = latest.as_ref().map(|(p, _, _, _)| p);
        paper
            .check(prior)
            .map_err(|_| "stale workpaper or correction")?;
        let bridge = r.get("revenue_bridge").map(bridge::parse).transpose()?;
        let basis = r["returns"].get("ending_rate_base");
        if prior.is_some() && basis.is_none() != endings.is_empty()
            || previous.is_some_and(|p| p.endings.is_empty() != basis.is_none())
        {
            return Err("ending rate base mode changed");
        }
        let has_tax = r["tax"] != J::Null;
        if let Some(base) = basis {
            if book.id != "bk_gas" || has_tax && !r.contains_key("regulatory_origin") {
                return Err("ending rate base requires tracked gas ADIT");
            }
            if r.contains_key("transport") != base.get("include_fuel_policy").is_some() {
                return Err("ending rate base requires transport and fuel policy together");
            }
        }
        if prior.is_some() && has_tax != previous_key.is_some() {
            return Err("cannot change tax recognition on correction");
        }
        let change = if has_tax {
            let (t, mut detail, excess) =
                compile(&paper, world, &r["tax"], log.head_digest(), previous_key)?;
            if let Some(value) = r.get("regulatory_origin") {
                origin = Some(
                    intake.schedules.register(
                        &paper,
                        value,
                        excess
                            .as_ref()
                            .ok_or("regulatory origin requires gas excess ADIT")?,
                    )?,
                );
                detail.insert("regulatory_origin".into(), value.clone());
            } else if origin.is_some() {
                return Err("cannot drop regulatory origin on correction");
            }
            let (key, receipt) = append(&mut log, secret, t, detail, None)?;
            previous_key = Some(key);
            receipts.push(receipt);
            excess
        } else if (basis.is_none() && !r.contains_key("regulatory_releases"))
            || r.contains_key("regulatory_origin")
        {
            return Err("missing tax recognition or regulatory releases");
        } else {
            None
        };
        if let Some(value) = r.get("regulatory_releases") {
            releases = Some(regulatory::replay(
                value,
                &paper,
                world,
                &intake.schedules,
                releases,
                &mut log,
                secret,
                &mut receipts,
            )?);
        } else if releases.is_some() {
            return Err("cannot drop regulatory releases on correction");
        }
        if let Some(value) = r.get("transport") {
            let mut link = transport::Binding::parse(
                intake.node,
                value,
                &paper,
                transport.as_ref(),
                &mut intake.collections,
                &mut adjustments,
            )?;
            link.append(&paper, world, &mut log, secret, &mut receipts)?;
            transport = Some(link);
        } else if transport.is_some() {
            return Err("cannot drop transport evidence on correction");
        }
        if let Some(value) = r.get("capital") {
            capital = Some(capital::replay(
                value,
                &paper,
                world,
                capital,
                &mut log,
                secret,
                &mut receipts,
            )?);
        } else if capital.is_some() {
            return Err("cannot drop capital evidence on correction");
        }
        if r.contains_key("station_windows") && !r.contains_key("operating_accruals") {
            return Err("station windows require operating controls");
        }
        if let Some(value) = r.get("operating_accruals") {
            let stations = r
                .get("station_windows")
                .map(|v| {
                    station::derive(
                        intake.node,
                        &mut intake.operating,
                        &paper,
                        v,
                        costs
                            .as_ref()
                            .and_then(|c: &accruals::Costs| c.stations.as_ref()),
                    )
                })
                .transpose()?;
            costs = Some(intake.operating.replay(
                value,
                &paper,
                world,
                stations,
                costs,
                &mut log,
                secret,
                &mut receipts,
            )?);
        } else if costs.is_some() {
            return Err("cannot drop operating accruals on correction");
        }
        check_budget(receipts.len()).map_err(|_| "516 EntryBudgetExceeded")?;
        if let Some(input) = basis {
            endings.push(ending::Basis::derive(
                input,
                &paper,
                previous,
                capital
                    .as_ref()
                    .ok_or("missing plant for ending rate base")?,
                change.as_ref(),
                releases.as_ref(),
                transport.as_ref(),
            )?);
        }
        let returns = parse_returns(&r["returns"], endings.last())?;
        let financials = r
            .get("financials")
            .map(|v| parse_financials(v, returns, capital.as_ref()))
            .transpose()?;
        if let Some(c) = &costs {
            if c.income != returns.income
                || financials
                    .as_ref()
                    .is_some_and(|f| f.drivers.operating_income != c.operating_income)
            {
                return Err("513 operating income does not reconcile");
            }
        }
        let mut inventory: Vec<_> = previous_key.iter().cloned().collect();
        if let Some(c) = &costs {
            inventory.extend(c.active_keys());
        }
        if let Some(rows) = &releases {
            inventory.extend(rows.active_key().cloned());
        }
        if let Some(link) = &transport {
            inventory.extend(link.active_keys());
        }
        if let Some(rows) = &capital {
            inventory.extend(rows.active_keys());
        }
        archive.record(
            intake.node,
            &paper,
            &log,
            &receipts,
            inventory,
            transport.as_ref(),
            costs.as_ref(),
            chart,
            secret,
        )?;
        cuts.push((paper.clone(), receipts.len()));
        latest = Some((paper, returns, financials, bridge));
    }
    let (current, returns, financials, bridge) = latest.ok_or("no approved workpapers")?;
    ending::Basis::check_chain(&endings, previous)?;
    let operating_chart = costs
        .as_ref()
        .map(|_| ChartOfAccounts::part201_accruals())
        .transpose()
        .map_err(|_| "gas operating chart")?;
    let chart = operating_chart.as_ref().unwrap_or(chart);
    let fold = ShadowExecutor::new(chart, BTreeMap::new())
        .fold(log.documents(), secret)
        .map_err(|_| "invalid shadow fold")?;
    let has_tax = previous_key.is_some();
    if let Some(c) = &mut costs {
        if let (Some(current), Some(previous)) = (
            c.stations.as_mut(),
            previous
                .and_then(|p| p.costs.as_ref())
                .and_then(|c| c.stations.as_ref()),
        ) {
            current.link_previous(previous)?;
        }
        c.reconcile(book.entity, &fold)?;
    }
    if let Some(rows) = &releases {
        rows.reconcile(&fold)?;
    }
    if let Some(rows) = &capital {
        capital::reconcile_history(book.entity, &fold, &receipts)?;
        rows.reconcile(&fold)?;
    }
    if !archive.matches_final(&fold) {
        return Err("inconsistent shadow receipt");
    }
    let trial = basis::trial(&current, &fold, &receipts)?;
    let transport_revenue = match &transport {
        Some(link) => link.statement(&fold, &receipts, &trial)?,
        None => None,
    };
    let reserve = refund::reconcile(
        &current,
        &receipts,
        &fold,
        &trial,
        transport.as_ref().and_then(|link| link.refund()),
    )?;
    let mut history = history::History::from_fold(&cuts, &receipts, &fold, &trial)?;
    let adjustment =
        adjustments.reconcile(&cuts, &receipts, &fold, &trial, &mut history.corrections)?;
    let comparison = comparison
        .map(|input| basis::compare(input, &current, &fold, &trial))
        .transpose()?;
    Ok(Period {
        archive,
        adjustment,
        transport_revenue,
        has_tax,
        reserve,
        comparison,
        history,
        costs,
        excess_adit: None,
        releases,
        capital,
        fold,
        current,
        receipts,
        returns,
        endings,
        financials,
        bridge,
        transport,
    })
}

impl ServiceNode {
    pub fn install_books_replay(
        &mut self,
        raw: &[u8],
        pin: Digest,
        signing_key: [u8; 32],
    ) -> Checked<()> {
        let world = self.sessions.active_world().clone();
        if self.books_replay.is_some()
            || !matches!(world, WorldId::ShadowOperator { .. } | WorldId::Sim { .. })
            || signing_key.iter().fold(0u8, |any, byte| any | *byte) == 0
            || raw.len() > json::MAX_BYTES
            || hash(raw) != pin
        {
            return Err("duplicate, oversized or unpinned books replay");
        }
        let root = json::parse(raw).map_err(|_| "invalid books JSON")?;
        let map = fields(&root, &["schema", "world", "months"])?;
        if text(&map["schema"])? != SCHEMA || text(&map["world"])? != world.to_string() {
            return Err("books scope mismatch");
        }
        let months = array(&map["months"])?;
        if months.is_empty() || months.len() > 240 {
            return Err("invalid replay horizon");
        }
        let gas = ChartOfAccounts::from_toml(GAS).map_err(|_| "gas chart")?;
        let oil = ChartOfAccounts::from_toml(OIL).map_err(|_| "oil chart")?;
        let registry = books().map_err(|_| "book registry")?;
        let secret = Digest::from_bytes(signing_key).to_hex();
        let mut periods: BTreeMap<(String, String), Period> = BTreeMap::new();
        let mut intake = Intake {
            node: self,
            seen: BTreeSet::new(),
            collections: BTreeMap::new(),
            schedules: regulatory::Schedules::default(),
            operating: accruals::Sources::default(),
        };
        // A later release may occur earlier in the package's input array.
        let mut ordered = months.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|m| m.get("period").and_then(J::as_str).unwrap_or_default());
        for month in ordered {
            let m = if month.get("basis_bridge").is_some() {
                fields(month, &["book", "period", "vintages", "basis_bridge"])?
            } else {
                fields(month, &["book", "period", "vintages"])?
            };
            let name = text(&m["book"])?;
            let book = registry
                .iter()
                .copied()
                .find(|b| b.id == name)
                .ok_or("unknown book")?;
            let period = text(&m["period"])?;
            let first =
                parse_civil_date_strict(&format!("{period}-01")).map_err(|_| "invalid period")?;
            let ym = Month::new(first.year(), first.month()).map_err(|_| "invalid period")?;
            let chart = if book.part == "201" { &gas } else { &oil };
            let result = replay_month(
                book,
                ym,
                periods.values().rev().find(|p| p.current.book == book),
                array(&m["vintages"])?,
                m.get("basis_bridge"),
                &world,
                &secret,
                chart,
                &mut intake,
            )?;
            if periods
                .insert((book.id.to_owned(), period.to_owned()), result)
                .is_some()
            {
                return Err("duplicate book period");
            }
        }
        capital::check_periods(&periods)?;
        accruals::check_assessments(&periods)?;
        intake.schedules.check_coverage(&periods)?;
        intake.schedules.reconcile_balances(&mut periods)?;
        self.books_replay = Some(Replay {
            world,
            pin,
            periods,
        });
        Ok(())
    }
}
