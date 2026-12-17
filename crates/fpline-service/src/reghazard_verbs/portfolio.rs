//! Read-only treasury scenario over a caller-provided calendar.
use super::{BTreeMap, ExitCode, JsonValue as J, ServiceNode, ServiceReply, reply_reghazard_error};
use fpline_money::Money;
use fpline_tariff::{
    RefundExposureKind,
    reghazard::portfolio::{Bounds, PortfolioAccrual, from_json},
};

fn dollars(cents: i128) -> String {
    let magnitude = cents.unsigned_abs();
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", magnitude / 100, magnitude % 100)
}

fn money(amount: Money) -> J {
    J::Object(BTreeMap::from([
        ("cents".into(), J::string(amount.minor().to_string())),
        ("usd".into(), J::string(dollars(amount.minor()))),
    ]))
}

fn bounds(value: Bounds) -> J {
    J::Object(BTreeMap::from([
        ("low".into(), money(value.low)),
        ("high".into(), money(value.high)),
    ]))
}

fn accrual_fields(a: &PortfolioAccrual) -> J {
    let claims = a
        .claims
        .iter()
        .map(|c| {
            J::Object(BTreeMap::from([
                ("claim_id".into(), J::string(&c.claim_id)),
                ("interest".into(), bounds(c.interest)),
                ("total".into(), bounds(c.total)),
            ]))
        })
        .collect();
    J::Object(BTreeMap::from([
        ("schema".into(), J::string("fpline.refund.accrued/1")),
        ("input_digest".into(), J::string(a.input_digest.to_hex())),
        ("through".into(), J::string(a.through.to_string())),
        ("unpaid_assumed".into(), J::Bool(true)),
        ("payment_authorized".into(), J::Bool(false)),
        ("rate_source".into(), J::string("caller_annual_bps")),
        ("day_count".into(), J::string("inclusive_fixed_365")),
        ("compounding".into(), J::string("calendar_quarter_end")),
        (
            "rounding".into(),
            J::string("half_even_cents_per_claim_at_cut"),
        ),
        ("interest".into(), bounds(a.interest)),
        ("total".into(), bounds(a.total)),
        (
            "first_shortfall".into(),
            J::Object(BTreeMap::from([
                (
                    "low_exposure".into(),
                    a.first_shortfall_low
                        .map_or(J::Null, |d| J::string(d.to_string())),
                ),
                (
                    "high_exposure".into(),
                    a.first_shortfall_high
                        .map_or(J::Null, |d| J::string(d.to_string())),
                ),
            ])),
        ),
        ("claims".into(), J::Array(claims)),
    ]))
}

impl ServiceNode {
    pub(super) fn refund_portfolio(&self, args: &BTreeMap<String, J>) -> ServiceReply {
        const VERB: &str = "legal.exposure.show";
        let bad =
            |why: &str| self.reply_refusal(VERB, 201, "InvalidInput", why, ExitCode::Usage, vec![]);
        let Some(raw) = args
            .get("calendar_json")
            .and_then(J::as_str)
            .filter(|s| !s.trim().is_empty())
        else {
            return bad("Portfolio mode requires an explicit --calendar-file or --calendar-json.");
        };
        for key in ["company_id", "reserve_usd", "as_of"] {
            if args
                .get(key)
                .is_some_and(|v| v.as_str().is_none_or(str::is_empty))
            {
                return bad("Use a nonempty string for a supplied CID, cash reserve or anchor.");
            }
        }
        let cid = args.get("company_id").and_then(J::as_str);
        let reserve = args.get("reserve_usd").and_then(J::as_str);
        let pin = args.get("as_of").and_then(J::as_str);
        let portfolio = match from_json(raw.as_bytes(), cid, reserve) {
            Ok(p) => p,
            Err(e) => return reply_reghazard_error(self, VERB, e),
        };
        if pin.is_some_and(|id| id != portfolio.snapshot || self.anchor_at(id).is_none()) {
            return self.reply_refusal(
                VERB,
                561,
                "StaleAnchor",
                "Select a retained anchor matching every selected exposure.",
                ExitCode::Conflict,
                vec![],
            );
        }

        let accrual = if let Some(schedule) = args.get("accrual") {
            let Ok(bytes) = fpline_envelope::json::encode(schedule) else {
                return bad("Invalid accrual schedule.");
            };
            match portfolio.accrue(&bytes) {
                Ok(a) => Some(a),
                Err(e) => return reply_reghazard_error(self, VERB, e),
            }
        } else {
            None
        };
        let mut rows = Vec::with_capacity(portfolio.cases.len());
        for case in &portfolio.cases {
            let Some(claim) = &case.exposure else {
                return bad("A selected case lacks its refund claim.");
            };
            let mut row = Self::exposure_fields(claim);
            row.extend([
                ("company_id".into(), J::string(&case.pipeline_cid)),
                ("system_key".into(), J::string(&case.system_key)),
                ("lineage_id".into(), J::string(&case.lineage_id)),
                (
                    "principal".into(),
                    claim.kind.principal_bounds().map_or(J::Null, bounds),
                ),
                (
                    "high_reduction_if_final_rate_up_one_cent_per_dth".into(),
                    claim
                        .kind
                        .high_reduction_for_one_cent()
                        .map_or(J::Null, money),
                ),
            ]);
            rows.push(J::Object(row));
        }
        let cash = accrual
            .as_ref()
            .map_or_else(|| portfolio.cash_comparison(), |a| a.cash);
        let count = portfolio.cases.len();
        let mut data = BTreeMap::from([
            ("kind".into(), J::string("refund_portfolio")),
            ("source".into(), J::string("caller_scenario")),
            ("source_attested".into(), J::Bool(false)),
            ("source_anchor".into(), J::string(&portfolio.snapshot)),
            ("interest_included".into(), J::Bool(accrual.is_some())),
            ("currency".into(), J::string("USD")),
            (
                "input_digest".into(),
                J::string(portfolio.input_digest.to_hex()),
            ),
            (
                "calendar_digest".into(),
                J::string(portfolio.calendar_digest.to_hex()),
            ),
            ("company_id".into(), cid.map_or(J::Null, J::string)),
            (
                "calendar_cases".into(),
                J::unsigned(portfolio.calendar_cases as u64),
            ),
            ("selected_cases".into(), J::unsigned(count as u64)),
            (
                "quantified".into(),
                J::unsigned(portfolio.quantified as u64),
            ),
            (
                "prospective_only".into(),
                J::unsigned(portfolio.prospective_only as u64),
            ),
            ("withheld".into(), J::unsigned(portfolio.withheld as u64)),
            ("complete".into(), J::Bool(portfolio.total().is_some())),
            ("supported_subtotal".into(), bounds(portfolio.supported)),
            (
                "principal".into(),
                portfolio.total().map_or(J::Null, bounds),
            ),
            ("reserve".into(), portfolio.reserve.map_or(J::Null, money)),
            (
                "headroom".into(),
                cash.map_or(J::Null, |x| bounds(x.headroom)),
            ),
            (
                "shortfall".into(),
                cash.map_or(J::Null, |x| bounds(x.shortfall)),
            ),
            ("cases".into(), J::Array(rows)),
        ]);
        let mut human = format!(
            "Caller scenario for {count} cases ({} priced, {} prospective only, {} withheld).",
            portfolio.quantified, portfolio.prospective_only, portfolio.withheld
        );
        let compared = if let Some(a) = accrual {
            data.insert("accrual".into(), accrual_fields(&a));
            human.push_str(&format!(
                " Unpaid including assumed interest through {}.",
                a.through
            ));
            Some(a.total)
        } else {
            human.push_str(" Principal excludes interest.");
            portfolio.total()
        };
        if let Some(total) = compared {
            human.push_str(&format!(
                " USD {} to {}.",
                dollars(total.low.minor()),
                dollars(total.high.minor())
            ));
            if let (Some(reserve), Some(cash)) = (portfolio.reserve, cash) {
                human.push_str(&format!(
                    "\nReserve USD {}. Headroom USD {} to {}. Shortfall USD {} to {}.",
                    dollars(reserve.minor()),
                    dollars(cash.headroom.low.minor()),
                    dollars(cash.headroom.high.minor()),
                    dollars(cash.shortfall.low.minor()),
                    dollars(cash.shortfall.high.minor())
                ));
            }
        } else {
            human.push_str(&format!(
                " Supported subtotal USD {} to {}. Total and reserve comparison unavailable.",
                dollars(portfolio.supported.low.minor()),
                dollars(portfolio.supported.high.minor())
            ));
            if let Some(case) = portfolio.cases.iter().find(|c| {
                matches!(
                    c.exposure.as_ref().map(|claim| &claim.kind),
                    Some(RefundExposureKind::Withheld { .. })
                )
            }) {
                human.push_str(&format!(" Check {} ({}).", case.case_id, case.docket));
            }
        }
        if data.contains_key("accrual") {
            human.push_str("\nCase amounts below are principal only.");
        }
        for case in portfolio.cases.iter().take(portfolio.quantified.min(3)) {
            if let Some(claim) = &case.exposure
                && let Some(principal) = claim.kind.principal_bounds()
                && let Some(change) = claim.kind.high_reduction_for_one_cent()
            {
                human.push_str(&format!(
                    "\n{}  {}  {}  USD {} to {}. Raising the low final rate 1 cent/Dth reduces the high by USD {}.",
                    case.pipeline_cid,
                    case.docket,
                    case.case_id,
                    dollars(principal.low.minor()),
                    dollars(principal.high.minor()),
                    dollars(change.minor())
                ));
            }
        }
        self.reply_ok(VERB, pin.map(str::to_owned), data, human)
    }
}
