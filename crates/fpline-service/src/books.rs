//! M1 read-only projections of owner-pinned synthetic workpapers. The only
//! source of account balances is the existing BD-090 shadow fold.
use crate::daemon::{ServiceNode, ServiceReply};
use crate::session::{ServiceRoleCap, VerifiedSession};
use fpline_books::{
    BASIS, Book, Workpaper, books,
    metrics::{self, Metric, ReturnInputs},
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_fa_bridge::ShadowFold;
use std::collections::BTreeMap;

pub(crate) mod accruals;
pub(crate) mod adjustment;
mod basis;
mod bridge;
mod capital;
mod ending;
mod export;
mod history;
pub(crate) mod refund;
pub(crate) mod regulatory;
mod replay;
mod station;
pub(crate) mod transport;
pub(crate) mod windows;
pub(crate) use history::signed_corrections;
pub(crate) use refund::RefundQuote;
pub(crate) use station::{InventoryCut, station_record};
type Checked<T> = Result<T, &'static str>;
type Map = BTreeMap<String, J>;

pub(crate) struct Replay {
    world: WorldId,
    pin: Digest,
    periods: BTreeMap<(String, String), Period>,
}
struct Period {
    archive: export::Archive,
    adjustment: Option<adjustment::Close>,
    transport_revenue: Option<J>,
    reserve: Option<refund::Reserve>,
    has_tax: bool,
    history: history::History,
    comparison: Option<basis::Comparison>,
    costs: Option<accruals::Costs>,
    excess_adit: Option<regulatory::Liability>,
    releases: Option<regulatory::Releases>,
    capital: Option<capital::Capital>,
    transport: Option<transport::Binding>,
    current: Workpaper,
    receipts: Vec<J>,
    fold: ShadowFold,
    returns: ReturnInputs,
    endings: Vec<ending::Basis>,
    financials: Option<Financials>,
    bridge: Option<bridge::Inputs>,
}
pub(crate) struct TransportInputs {
    pub(crate) admissions: Map,
    pub(crate) progress: String,
    pub(crate) correction_windows: Map,
    pub(crate) digest: Digest,
    pub(crate) data: Map,
    pub(crate) prover: Option<Digest>,
    pub(crate) fuel: Checked<BTreeMap<String, FuelPosition>>,
    pub(crate) refunds: Checked<RefundQuote>,
    pub(crate) refund_exposure: Option<J>,
    pub(crate) charges: Option<Vec<fpline_books::transport::Charge>>,
}
pub(crate) struct FuelPosition {
    pub(crate) boundary: String,
    pub(crate) opening: fpline_money::Rational,
    pub(crate) clause: String,
    pub(crate) root: String,
    pub(crate) closing: fpline_money::Rational,
}
struct Financials {
    drivers: metrics::Drivers,
    capital: Option<capital::FinancialLink>,
    reported_dcf: Option<fpline_money::Rational>,
    source: J,
}

fn obj<const N: usize>(values: [(&str, J); N]) -> J {
    J::Object(values.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn money(cents: i128) -> J {
    J::string(cents.to_string())
}

fn calculation_step(step: metrics::CalculationStep) -> J {
    use metrics::{CalculationStep, Operation};
    match step {
        CalculationStep::Cash {
            input,
            index,
            operation,
            amount_cents,
            subtotal_cents,
        } => obj([
            ("input", J::string(input)),
            ("index", index.map_or(J::Null, |i| J::unsigned(i as u64))),
            (
                "operation",
                J::string(match operation {
                    Operation::Add => "add",
                    Operation::Subtract => "subtract",
                    Operation::Exclude => "exclude",
                }),
            ),
            ("amount_cents", money(amount_cents)),
            ("subtotal_cents", money(subtotal_cents)),
        ]),
        CalculationStep::Divide {
            numerator,
            numerator_cents,
            denominator,
            denominator_cents,
        } => obj([
            ("operation", J::string("divide")),
            ("numerator_input", J::string(numerator)),
            (
                "numerator_cents",
                obj([
                    (
                        "numerator",
                        J::string(numerator_cents.numerator().to_string()),
                    ),
                    (
                        "denominator",
                        J::string(numerator_cents.denominator().to_string()),
                    ),
                ]),
            ),
            ("denominator_input", J::string(denominator)),
            ("denominator_cents", money(denominator_cents)),
        ]),
    }
}
/// Diagnose task 15 with the same definitions and arithmetic as a named
/// metric read. This cannot supply the separate annual RegScreen receipt.
fn metric_readiness(p: &Period) -> (J, String) {
    let mut ready = 0;
    let mut missing = 0;
    let mut refused = Vec::new();
    let mut rows = Map::new();
    for id in Metric::ALL {
        let definition = id.definition();
        let result = match (definition, &p.financials) {
            (Err(error), _) => Some(Err(error)),
            (Ok(name), _)
                if matches!(id, Metric::ReturnOnRateBase | Metric::EarnedEquityReturn) =>
            {
                Some(metrics::return_metric(
                    id,
                    metrics::VERSION,
                    name,
                    p.returns,
                ))
            }
            (Ok(name), Some(f)) => Some(metrics::financial_metric(
                id,
                metrics::VERSION,
                name,
                &f.drivers,
                f.reported_dcf,
            )),
            (Ok(_), None) => None,
        };
        let mut row = Map::from([("definition".into(), definition.map_or(J::Null, J::string))]);
        let state = match result.map(|v| v.and_then(|v| v.for_basis(id))) {
            Some(Ok(_)) => {
                ready += 1;
                "ready"
            }
            None => {
                missing += 1;
                row.insert("reason".into(), J::string("financials"));
                "missing"
            }
            Some(Err(error)) => {
                let code = format!("FPLINE-REF-{}", error.code().unwrap_or(201));
                let reason = match error {
                    fpline_books::Error::CapexClassMissing => "missing project qualification",
                    fpline_books::Error::MetricGap => "unreconciled DCF or duplicate named item",
                    fpline_books::Error::Invalid(reason) => reason,
                    fpline_books::Error::Arithmetic => "arithmetic overflow",
                    _ => "unavailable metric definition or basis",
                };
                refused.push(format!("{} {code} ({reason})", id.id()));
                row.insert("refusal".into(), J::string(code));
                row.insert("reason".into(), J::string(reason));
                "refused"
            }
        };
        row.insert("state".into(), J::string(state));
        rows.insert(id.id().into(), J::Object(row));
    }
    let mut summary = format!("{ready}/{} metrics ready", Metric::ALL.len());
    if missing > 0 {
        summary.push_str(&format!(" · {missing} need financials"));
    }
    for reason in refused {
        summary.push_str(&format!(" · {reason}"));
    }
    summary.push_str(" · annual RegScreen receipt missing");
    (
        obj([
            ("rules_version", J::string(metrics::VERSION)),
            (
                "rules_digest",
                J::string(hash(metrics::DEFINITIONS.as_bytes()).to_hex()),
            ),
            ("metrics", J::Object(rows)),
            ("regscreen", J::string("missing")),
        ]),
        summary,
    )
}

fn arguments(args: &Map, names: &[&str], exporting: bool) -> bool {
    let optional = match args.get("station_detail") {
        None => 0,
        Some(J::Bool(_)) if exporting => 1,
        _ => return false,
    };
    args.len() == names.len() + optional
        && names.iter().all(|k| {
            args.get(*k)
                .and_then(J::as_str)
                .is_some_and(|v| !v.is_empty() && v.len() <= 128)
        })
}
fn overview(book: &Book) -> J {
    obj([
        ("book", J::string(book.id)),
        ("respondent", J::string(book.respondent)),
        ("entity", J::string(book.entity)),
        ("system", J::string(book.system)),
        ("basis", J::string("FERC")),
        ("part", J::string(book.part)),
    ])
}
impl ServiceNode {
    pub(crate) fn handle_books(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &Map,
    ) -> ServiceReply {
        self.read_books(session, verb, args, None)
    }

    // A standalone replay is identified by package digest. A question
    // additionally pins its entire execution to the current service cut.
    pub(crate) fn read_books(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &Map,
        question_anchor: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err(verb, &e);
        }
        let usage = || {
            self.reply_refusal(
                verb,
                201,
                "InvalidArg",
                "Use the installed synthetic book, period and named metric definition.",
                ExitCode::Usage,
                vec![],
            )
        };
        let missing = || {
            self.reply_refusal(
                verb,
                201,
                "NoClaimInDomain",
                "No matching synthetic book, period or account at this cut.",
                ExitCode::DomainLaw,
                vec![],
            )
        };
        let mut data = Map::from([
            ("basis_state".into(), J::string(BASIS)),
            ("currency".into(), J::string("USD")),
            ("synthetic".into(), J::Bool(true)),
            ("world".into(), J::string(session.world.to_string())),
            (
                "books_digest".into(),
                J::string(hash(fpline_books::BOOKS.as_bytes()).to_hex()),
            ),
        ]);
        if verb == "books.book.list" {
            if !args.is_empty() {
                return usage();
            }
            let Ok(registered) = books() else {
                return missing();
            };
            data.insert(
                "books".into(),
                J::Array(registered.iter().map(overview).collect()),
            );
            return self.reply_ok(
                verb,
                None,
                data,
                format!(
                    "{BASIS} · synthetic FERC books · {}",
                    registered
                        .iter()
                        .map(|b| b.id)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
        let exporting = verb == "books.slot.show"
            && (args.contains_key("outbox_at") || args.contains_key("approved_digest"));
        let names: &[&str] = match verb {
            "books.slot.show" if exporting && args.contains_key("outbox_digest") => &[
                "book",
                "period",
                "outbox_at",
                "approved_digest",
                "outbox_digest",
            ],
            "books.slot.show" if exporting => &["book", "period", "outbox_at", "approved_digest"],
            "books.trial_balance.explain" => &["book", "period", "account"],
            "books.metric.run" => &["book", "period", "metric", "definition"],
            _ => &["book", "period"],
        };
        if !arguments(args, names, exporting) {
            return usage();
        }
        let get = |k: &str| args.get(k).and_then(J::as_str).unwrap_or_default();
        let Ok(digest) = args.get("outbox_digest").map(replay::digest).transpose() else {
            return usage();
        };
        let selection = exporting.then(|| export::Selection {
            recorded: get("outbox_at"),
            approved: get("approved_digest"),
            digest,
            station_detail: matches!(args.get("station_detail"), Some(J::Bool(true))),
        });
        let Some(replay) = self
            .books_replay
            .as_ref()
            .filter(|r| r.world == session.world)
        else {
            return missing();
        };
        let Some(p) = replay
            .periods
            .get(&(get("book").to_owned(), get("period").to_owned()))
        else {
            return missing();
        };
        if exporting {
            // A question pins its own current cut, never accept a second
            // selection inside the question or mix historical and live data.
            if question_anchor.is_some() {
                return usage();
            }
        }
        if let Some(stations) = p.costs.as_ref().and_then(|costs| costs.stations.as_ref()) {
            let role = if matches!(session.world, WorldId::Sim { .. }) {
                ServiceRoleCap::MeasurementAuthority
            } else {
                ServiceRoleCap::FilingWrite
            };
            if let Err(e) = self.sessions.require_role(session, role) {
                return self.reply_auth_err(verb, &e);
            }
            // An export checks its selected prefix inside Archive::select.
            // Ordinary reads use the complete history behind the active fold.
            if (!exporting && !p.archive.station_sources_valid(self))
                || ((!exporting || get("approved_digest") == p.current.source_digest.to_hex())
                    && !stations.current(self))
            {
                return self.reply_refusal(
                    verb,
                    561,
                    "StaleAnchor",
                    "Restore the retained station evidence or approve a workpaper at the revised meter cut.",
                    ExitCode::Conflict,
                    vec![],
                );
            }
        }
        // A historical prefix is checked against its own retained
        // billing inputs. The newest approval must also satisfy live
        // freshness, including prior periods feeding its opening fuel.
        if let Some(cut) = &selection
            && cut.approved != p.current.source_digest.to_hex()
        {
            return self.export_month(session, p, replay.pin, cut);
        }
        let f = &p.fold;
        let current = &p.current;
        let mut prover = None;
        let mut tracker = None;
        let mut billing = None;
        let mut refund = None;
        let mut refund_exposure = None;
        let mut stale = false;
        let mut transport_progress = None;
        if let Some(link) = &p.transport {
            let (inputs, changed) = match link.current(self, session, verb, get("period")) {
                Ok(result) => result,
                Err(reply) => return reply,
            };
            stale = changed;
            // An approved opening quantity depends on the preceding close.
            // Even a current price cannot repair a withdrawn earlier true-up.
            if !stale && !p.endings.is_empty() {
                for ((book, month), prior) in &replay.periods {
                    if book != current.book.id || prior.current.period >= current.period {
                        continue;
                    }
                    let Some(link) = &prior.transport else {
                        continue;
                    };
                    match link.current(self, session, verb, month) {
                        Ok((_, false)) => continue,
                        Err(reply) => return reply,
                        Ok((_, true)) => {
                            stale = true;
                            data.insert("stale_fuel_period".into(), J::string(month));
                            break;
                        }
                    }
                }
            }
            if stale && verb != "books.close.status" {
                return self.reply_refusal(verb,561,"StaleAnchor",
                    "Transport inputs changed. Inspect books close status and approve a correction.",
                    ExitCode::Conflict,vec![]);
            }
            prover = inputs.prover;
            if !stale {
                refund_exposure = inputs.refund_exposure;
                tracker = link.tracker_evidence();
                if link.refund().is_some() {
                    refund = Some(current.source_digest);
                }
            }
            transport_progress = Some(inputs.progress);
            if verb == "books.close.status" {
                data.insert(
                    "correction_windows".into(),
                    J::Object(inputs.correction_windows),
                );
            }
            if !stale && link.approved() {
                billing = Some(inputs.digest);
            }
            if matches!(
                verb,
                "books.close.status" | "books.slot.check" | "books.slot.show"
            ) || (verb == "books.trial_balance.explain"
                && matches!(
                    get("account"),
                    "131" | "489.2" | "182.3" | "254" | "854" | "496" | "229"
                ))
            {
                data.insert("transport".into(), J::Object(inputs.data));
            }
        }
        if let Some(cut) = &selection {
            return self.export_month(session, p, replay.pin, cut);
        }
        let whole_period = matches!(
            verb,
            "books.close.status"
                | "books.slot.check"
                | "books.slot.show"
                | "books.trial_balance.show"
        );
        let explained = (verb == "books.trial_balance.explain").then(|| get("account"));
        let adjustment = p.adjustment.as_ref().filter(|_| !stale);
        if let Some(change) = adjustment
            && matches!(
                verb,
                "books.close.status" | "books.slot.check" | "books.slot.show"
            )
        {
            data.insert("adjustment_close".into(), change.detail.clone());
        }
        let mut scope = Vec::new();
        if p.has_tax {
            scope.push("close-adit");
        }
        if p.transport.is_some() {
            scope.push("transport");
        }
        if p.capital.is_some() {
            scope.push("capital");
        }
        if p.releases.is_some() {
            scope.push("close-regamort");
        }
        if let Some(costs) = &p.costs {
            scope.push("operating_accruals");
            if !stale {
                data.insert("operating_accruals".into(), costs.detail.clone());
                if whole_period || explained.is_some() {
                    match costs.payables(current.period.end_inclusive(), explained) {
                        Ok(Some(row)) => {
                            data.insert("operating_payables".into(), row);
                        }
                        Ok(None) => (),
                        Err(_) => return missing(),
                    }
                }
            }
        }
        data.extend([
            ("scope".into(), overview(&current.book)),
            ("period".into(), J::string(current.period.to_string())),
            ("package_digest".into(), J::string(replay.pin.to_hex())),
            ("workpaper".into(), J::string(current.locator.to_string())),
            (
                "workpaper_digest".into(),
                J::string(current.source_digest.to_hex()),
            ),
            ("ledger".into(), J::string(current.ledger.to_hex())),
            ("approval".into(), J::string(current.approval.to_string())),
            ("chart_digest".into(), J::string(&f.chart_digest)),
            ("fold_digest".into(), J::string(&f.fold_digest)),
            ("scope_kind".into(), J::string(scope.join("+"))),
        ]);
        if stale {
            data.remove("fold_digest");
        }
        if !stale
            && let Some(statement) = &p.transport_revenue
            && (whole_period || matches!(explained, Some("131" | "489.2")))
        {
            data.insert("transport_revenue".into(), statement.clone());
        }
        if !stale && (whole_period || matches!(explained, Some("229" | "496"))) {
            if let Some(exposure) = refund_exposure {
                data.insert("refund_exposure".into(), exposure);
            }
            if let Some(reserve) = &p.reserve {
                data.insert("refund_reserve".into(), reserve.detail.clone());
            }
        }
        if !stale && let Some(comparison) = &p.comparison {
            if verb == "books.slot.check" && comparison.witness.is_none() {
                return self.reply_refusal(
                    verb,
                    514,
                    "FercGaapUnreasoned",
                    &comparison.summary,
                    ExitCode::Verification,
                    vec![],
                );
            }
            if whole_period || explained.is_some() {
                data.insert("basis_bridge".into(), comparison.detail.clone());
            }
        }
        if !stale
            && matches!(
                verb,
                "books.trial_balance.show" | "books.slot.show" | "books.close.status"
            )
        {
            data.insert(
                "corrections".into(),
                J::Array(p.history.corrections.clone()),
            );
        }
        if !stale && let Some(liability) = &p.excess_adit {
            data.insert("excess_adit".into(), liability.balance.clone());
            if whole_period || matches!(explained, Some("254" | "407.4")) {
                data.insert("excess_adit_schedule".into(), liability.schedule.clone());
            }
        }
        if !stale && let Some(base) = p.endings.last() {
            data.insert("ending_rate_base".into(), base.detail());
        }
        if !stale
            && (matches!(
                verb,
                "books.close.status"
                    | "books.slot.check"
                    | "books.slot.show"
                    | "books.trial_balance.explain"
            ) || (verb == "books.metric.run" && !p.endings.is_empty()))
        {
            if let Some(capital) = &p.capital {
                data.insert("capital".into(), capital.detail.clone());
            }
            if let Some(rows) = &p.releases {
                data.insert("regulatory".into(), rows.detail.clone());
            }
        }
        let mut summary = match verb {
            "books.slot.check" | "books.slot.show" => {
                if verb == "books.slot.show" {
                    data.insert("outbox_cuts".into(), p.archive.selections());
                }
                data.insert("receipts".into(), J::Array(p.receipts.clone()));
                data.insert(
                    "active_keys".into(),
                    J::Array(f.active_keys.iter().map(J::string).collect()),
                );
                // An approval can issue many receipts or none at all.
                format!(
                    "approved workpapers {} · shadow receipts {} · {} active",
                    p.history.corrections.len() + 1,
                    p.receipts.len(),
                    f.active_keys.len()
                )
            }
            "books.trial_balance.show" => {
                let mut rows = vec![];
                let mut labels = vec![];
                for (k, r) in &f.trial_balance {
                    let Ok(net) = r.net_debit_minor() else {
                        return missing();
                    };
                    rows.push(obj([
                        ("account", J::string(&k.account)),
                        ("debit_cents", money(r.debit_minor)),
                        ("credit_cents", money(r.credit_minor)),
                        ("net_debit_cents", money(net)),
                    ]));
                    labels.push(format!("{} {net}", k.account));
                }
                data.insert("accounts".into(), J::Array(rows));
                let mut parts = vec![];
                for (present, label) in [
                    (p.has_tax, "tax"),
                    (tracker.is_some(), "fuel deferrals"),
                    (billing.is_some(), "transportation collections"),
                    (refund.is_some(), "refund provisions"),
                    (p.capital.is_some(), "capital activity"),
                    (p.releases.is_some(), "regulatory releases"),
                    (p.costs.is_some(), "operating accruals"),
                ] {
                    if present {
                        parts.push(label);
                    }
                }
                let activity = match parts.as_slice() {
                    ["tax"] => "tax entries only".to_owned(),
                    [head @ .., last] if !head.is_empty() => {
                        format!("{} and {last}", head.join(", "))
                    }
                    _ => parts.join(", "),
                };
                format!(
                    "{activity} · net debit in USD cents · {}",
                    labels.join(", ")
                )
            }
            "books.trial_balance.explain" => {
                let account = get("account");
                let lines = f
                    .register
                    .iter()
                    .filter(|line| line.account == account)
                    .map(|line| {
                        let mut row = Map::from([
                            ("key".into(), J::string(&line.key)),
                            ("outbox".into(), J::string(&line.outbox_id)),
                            ("amount_cents".into(), money(line.minor)),
                            ("side".into(), J::string(line.side.as_str())),
                            ("reversed".into(), J::Bool(line.reversed)),
                        ]);
                        if let Some(party) = line.dimensions.get("party") {
                            row.insert("party".into(), J::string(party));
                        }
                        if let Some(center) = line.dimensions.get("cost_center") {
                            row.insert("cost_center".into(), J::string(center));
                            if p.costs.is_some() {
                                accruals::explain(line, &p.receipts, &mut row)?;
                            }
                        }
                        if let Some(project) = line.dimensions.get("project") {
                            row.insert("project".into(), J::string(project));
                        }
                        if p.capital.is_some() {
                            capital::explain(line, &p.receipts, &mut row)?;
                        }
                        p.history.explain(line, &p.receipts, &mut row)?;
                        if matches!(line.account.as_str(), "229" | "496")
                            && let Some(reserve) = &p.reserve
                        {
                            reserve.explain(&mut row)?;
                        }
                        Ok(J::Object(row))
                    })
                    .collect::<Checked<Vec<_>>>();
                let Ok(lines) = lines else {
                    return missing();
                };
                if lines.is_empty() {
                    return missing();
                }
                let count = lines.len();
                data.insert("account".into(), J::string(account));
                data.insert("lines".into(), J::Array(lines));
                data.insert("receipts".into(), J::Array(p.receipts.clone()));
                format!("account {account} · {count} shadow register lines including reversals")
            }
            "books.metric_bridge.run" => {
                let Some(inputs) = &p.bridge else {
                    return missing();
                };
                let Ok(projection) = inputs.project() else {
                    return self.reply_refusal(verb,520,"MetricGapUndecomposed","Reconcile the approved revenue observations with all factors and signed lines.",ExitCode::Verification,vec![]);
                };
                let summary = format!(
                    "contract LMDI-I · revenue change {} cents",
                    projection["delta_cents"].as_str().unwrap_or_default()
                );
                data.extend(projection);
                summary
            }
            "books.metric.run" => {
                let Some(id) = Metric::ALL.into_iter().find(|m| m.id() == get("metric")) else {
                    return usage();
                };
                let definition = get("definition");
                if id.definition().ok() != Some(definition) {
                    let choices = Metric::ALL
                        .into_iter()
                        .filter_map(|m| m.definition().ok().map(|d| format!("{}={d}", m.id())))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return self.reply_refusal(
                        verb,
                        201,
                        "InvalidArg",
                        &format!("Choose a matching metric and definition. {choices}"),
                        ExitCode::Usage,
                        vec![],
                    );
                }
                let is_return = matches!(id, Metric::ReturnOnRateBase | Metric::EarnedEquityReturn);
                let result = if is_return {
                    metrics::return_metric(id, metrics::VERSION, definition, p.returns)
                        .map(|v| (v, Vec::new()))
                } else {
                    let Some(fin) = &p.financials else {
                        return missing();
                    };
                    if matches!(id, Metric::Dcf | Metric::Coverage) {
                        data.insert("capex_rules".into(), J::string(metrics::CAPEX_VERSION));
                    }
                    data.insert("financials".into(), fin.source.clone());
                    metrics::financial_calculation(
                        id,
                        metrics::VERSION,
                        definition,
                        &fin.drivers,
                        fin.reported_dcf,
                    )
                };
                let (value, steps) =
                    match result.and_then(|(v, steps)| v.for_basis(id).map(|q| (q, steps))) {
                        Ok(q) => q,
                        Err(fpline_books::Error::CapexClassMissing) => {
                            return self.reply_refusal(
                                verb,
                                521,
                                "CapexClassMissing",
                                "Every capex line requires capex_class@1 project evidence.",
                                ExitCode::Verification,
                                vec![],
                            );
                        }
                        Err(fpline_books::Error::MetricGap) => {
                            return self.reply_refusal(
                                verb,
                                520,
                                "MetricGapUndecomposed",
                                "Reconcile the reported amount with unique named items.",
                                ExitCode::Verification,
                                vec![],
                            );
                        }
                        Err(_) => return missing(),
                    };
                let unit = match id {
                    Metric::Ebitda | Metric::Adjusted | Metric::Dcf => "USD_cents",
                    _ => "ratio",
                };
                data.extend([
                    ("unit".into(), J::string(unit)),
                    ("metric".into(), J::string(id.id())),
                    ("definition".into(), J::string(get("definition"))),
                    ("rules_version".into(), J::string(metrics::VERSION)),
                    (
                        "rules_digest".into(),
                        J::string(hash(metrics::DEFINITIONS.as_bytes()).to_hex()),
                    ),
                    (
                        "driver_source".into(),
                        J::string(if is_return && !p.endings.is_empty() {
                            "reconciled_ending_base"
                        } else {
                            "approved_workpaper"
                        }),
                    ),
                    ("numerator".into(), J::string(value.numerator().to_string())),
                    (
                        "denominator".into(),
                        J::string(value.denominator().to_string()),
                    ),
                    ("income_cents".into(), money(p.returns.income.minor())),
                    ("rate_base_cents".into(), money(p.returns.rate_base.minor())),
                    (
                        "equity_bps".into(),
                        J::unsigned(p.returns.equity_bps.into()),
                    ),
                    (
                        "debt_return_cents".into(),
                        money(p.returns.debt_return.minor()),
                    ),
                ]);
                let mut summary = format!(
                    "{} {}/{} {unit} · {}",
                    id.id(),
                    value.numerator(),
                    value.denominator(),
                    get("definition")
                );
                if !is_return && let Some(fin) = &p.financials {
                    data.insert(
                        "calculation".into(),
                        J::Array(steps.into_iter().map(calculation_step).collect()),
                    );
                    if let Some(link) = &fin.capital {
                        link.project(id, &mut data, &mut summary);
                    }
                    if matches!(id, Metric::Dcf | Metric::Coverage) {
                        let status = if let Some(reported) = fin.reported_dcf {
                            summary.push_str(&format!(
                                " · reported DCF matched {} USD cents",
                                reported.numerator()
                            ));
                            "matched"
                        } else {
                            summary.push_str(" · no reported DCF supplied");
                            "unreported"
                        };
                        data.insert("dcf_status".into(), J::string(status));
                    }
                    if id == Metric::Coverage {
                        summary.push_str(&format!(
                            " · distributions declared {} USD cents",
                            fin.drivers.declared.minor()
                        ));
                    } else if id == Metric::Leverage {
                        summary.push_str(&format!(
                            " · debt {} / LTM adjusted EBITDA {} USD cents",
                            fin.drivers.debt.minor(),
                            fin.drivers.ltm_adjusted.minor()
                        ));
                    }
                }
                if is_return && let Some(base) = p.endings.last() {
                    summary.push_str(&format!(
                        " · ending rate base {} USD cents",
                        base.rate_base().minor()
                    ));
                }
                summary
            }
            "books.close.status" => {
                // A partial tax fold is not a close. In particular, a zero
                // trial balance cannot stand in for the Prover or billing.
                use fpline_books::close::{self, Receipt, Stage, State, Task};
                let mut receipts = BTreeMap::new();
                let capital = p.capital.as_ref().map(|_| current.source_digest);
                for (task, witness) in [
                    (Task::Prover, prover),
                    (Task::Tracker, tracker),
                    (Task::Billing, billing),
                    (
                        Task::Accruals,
                        p.costs.as_ref().map(|_| current.source_digest),
                    ),
                    (Task::Plant, capital),
                    (Task::Afudc, capital),
                    (Task::Depreciation, capital),
                    (
                        Task::RegAmort,
                        p.releases.as_ref().map(|_| current.source_digest),
                    ),
                    (Task::Refund, refund),
                    (Task::Tax, p.has_tax.then_some(current.source_digest)),
                    (
                        Task::OtherTax,
                        p.costs
                            .as_ref()
                            .filter(|c| c.includes_tax())
                            .map(|_| current.source_digest),
                    ),
                    (
                        Task::TrialBalance,
                        p.comparison
                            .as_ref()
                            .filter(|_| !stale)
                            .and_then(|c| c.witness),
                    ),
                ] {
                    if let Some(evidence) = witness {
                        receipts.insert(
                            task,
                            Receipt {
                                book: current.book.id.into(),
                                period: current.period,
                                ledger: current.ledger,
                                evidence,
                            },
                        );
                    }
                }
                let stage = adjustment.map_or(Stage::Provisional, |change| change.stage);
                let Ok(run) = close::evaluate(current, stage, &receipts) else {
                    return missing();
                };
                let mut missing_inputs = vec![];
                let mut tasks = vec![];
                for (task, state) in run.tasks() {
                    let (status, reason) = match state {
                        State::Missing => {
                            missing_inputs.push(J::string(task.name()));
                            ("missing", J::Null)
                        }
                        State::Waiting { on, .. } => ("waiting", J::string(on.name())),
                        State::Deferred(m) => ("deferred", J::string(*m)),
                        State::Complete(_) => ("complete", J::Null),
                    };
                    tasks.push(obj([
                        ("task", J::string(task.name())),
                        ("state", J::string(status)),
                        ("reason", reason),
                    ]));
                }
                let status = if run.ready() { "ready" } else { "incomplete" };
                data.insert("close_run".into(), J::string(run.id()));
                data.insert("status".into(), J::string(status));
                data.insert(
                    "stage".into(),
                    J::string(match run.stage() {
                        Stage::Provisional => "provisional",
                        Stage::Adjustment { .. } => "adjustment",
                        Stage::Final { .. } => "final",
                    }),
                );
                data.insert("tasks".into(), J::Array(tasks));
                data.insert("missing_inputs".into(), J::Array(missing_inputs));
                data.insert(
                    "tax_workpaper_replayed".into(),
                    J::Bool(receipts.contains_key(&Task::Tax)),
                );
                let mut summary = if let Some(progress) = transport_progress {
                    let state = if data.contains_key("stale_fuel_period") {
                        "blocked by a stale prior fuel balance"
                    } else if stale {
                        "stale, review the new evidence before approving a correction"
                    } else if billing.is_some() {
                        "approved"
                    } else {
                        "unapproved"
                    };
                    format!(
                        "period close {status} · {progress} · transportation collections {state}"
                    )
                } else if p.has_tax {
                    format!("period close {status} · tax workpaper replayed")
                } else {
                    format!("period close {status}")
                };
                if !stale && p.releases.is_some() {
                    summary.push_str(" · regulatory releases replayed");
                }
                if !stale && p.capital.is_some() {
                    summary.push_str(" · plant, AFUDC and group depreciation replayed");
                }
                if !stale {
                    if let Some((next, _)) = run
                        .tasks()
                        .iter()
                        .find(|(_, state)| matches!(state, State::Missing))
                    {
                        summary.push_str(&format!(" · next missing input {}", next.name()));
                    }
                    let evidence = receipts
                        .iter()
                        .map(|(task, r)| (task.name().to_owned(), J::string(r.evidence.to_hex())))
                        .collect();
                    data.insert("task_evidence".into(), J::Object(evidence));
                    let (readiness, detail) = metric_readiness(p);
                    data.insert("metric_readiness".into(), readiness);
                    summary.push_str(&format!(" · {detail}"));
                }
                summary
            }
            _ => return usage(),
        };
        if let Some(schedule) = data.get("excess_adit_schedule") {
            let Some(text) = regulatory::describe(schedule) else {
                return missing();
            };
            summary.push_str(&text);
        }
        if let Some(row) = data.get("operating_payables") {
            let Some(text) = accruals::describe(row) else {
                return missing();
            };
            summary.push_str(&text);
        }
        if let Some(change) = data.get("adjustment_close") {
            let Some(text) = adjustment::describe(change) else {
                return missing();
            };
            summary.push_str(&text);
        }
        if let Some(statement) = data.get("transport_revenue") {
            let Some(text) = transport::describe(statement) else {
                return missing();
            };
            summary.push_str(&text);
        }
        if let Some(exposure) = data.get("refund_exposure") {
            let Some(text) = refund::describe_exposure(exposure) else {
                return missing();
            };
            summary.push_str(&text);
        }
        if let Some(reserve) = data.get("refund_reserve") {
            let Some(text) = refund::describe(reserve) else {
                return missing();
            };
            summary.push_str(&text);
        }
        if let Some(review) = data.get("correction_windows") {
            let Some(text) = windows::describe(review) else {
                return self.reply_refusal(
                    verb,
                    542,
                    "InvalidTransportEvidence",
                    "Check the retained correction windows.",
                    ExitCode::Degraded,
                    vec![],
                );
            };
            summary.push_str(&text);
        }
        // Slot discovery prints every change next to its export command.
        if verb != "books.slot.show" && data.contains_key("corrections") {
            summary.push_str(&p.history.latest_summary);
        }
        if let Some(c) = &p.comparison
            && data.contains_key("basis_bridge")
        {
            summary.push_str(if c.witness.is_some() {
                "\n"
            } else {
                "\nFPLINE-REF-514 "
            });
            summary.push_str(&c.summary);
        }
        self.reply_ok(
            verb,
            if p.transport.is_some() {
                self.latest_anchor_id.clone()
            } else {
                question_anchor.map(str::to_owned)
            },
            data,
            format!(
                "{BASIS} · synthetic {} {} · {summary}",
                current.book.id, current.period
            ),
        )
    }
}
