//! Read-only discovery across retained Page 700 declarations. Only a fully
//! evidenced indexed carrier in both years can enter the dollar ordering.
//! A carrier gap is never a movement rate, a reset prediction or a refund.
use super::{
    Anchor, BTreeMap, ExitCode, FilingReader, FilingRespondent, JsonValue as J, MAX_REPLY_BYTES,
    Projected, Registry, ServiceNode, ServiceReply, VerifiedSession, ViewContext, hash, json,
    json_u64,
};
use crate::rev_cos_inputs::{ResolvedRevCos, rev_cos_at_cut};
use fpline_core::rate_basis::RateBasisKind;
use fpline_ledger::ContextId;
use std::cmp::Reverse;

type Map = BTreeMap<String, J>;
const VERB: &str = "ratebase.screen";
const POLICY: &str = "latest-at-cut";

fn cents(amount: Option<i128>) -> J {
    amount.map_or(J::Null, |n| J::string(n.to_string()))
}

struct Year {
    gap: Option<i128>,
    qualifies: bool,
    offset: i32,
    evidence: J,
}

fn coverage(
    total: Option<i128>,
    indexed: Option<i128>,
    unknown: Option<i128>,
    conflicted: Option<i128>,
) -> &'static str {
    match (total, indexed, unknown, conflicted) {
        (Some(r), Some(i), Some(0), Some(0)) if r > 0 && r == i => "indexed",
        (Some(r), Some(0), Some(0), Some(0)) if r > 0 => "non_indexed",
        (Some(r), Some(i), Some(0), Some(0)) if i > 0 && i < r => "mixed",
        (_, _, _, Some(c)) if c > 0 => "conflicted",
        (_, _, Some(u), _) if u > 0 => "unknown",
        _ => "unavailable",
    }
}

// For positive COS and integer cents, gap > floor(COS/20) is exactly
// revenue/COS > 21/20, without multiplying either i128 operand.
fn above(gap: i128, cos: i128) -> bool {
    cos > 0 && gap > cos / 20
}

fn annual(cid: &str, year: i32, offset: i32, source: &ResolvedRevCos, data: &Map) -> Option<Year> {
    let report = &source.view;
    let money = |v: &fpline_claim::FilingSelection| {
        v.fact().value().exact_money().ok().map(|(m, _)| m.minor())
    };
    let revenue = report.inputs().revenue.as_ref().and_then(money);
    let cos = report.inputs().filed_cos.as_ref().and_then(money);
    let amounts = report.coverage().as_ref().ok();
    let indexed = amounts.map(|a| {
        a.confirmed
            .get(&RateBasisKind::Index)
            .map_or(0, |n| n.minor())
    });
    let unknown = amounts.map(|a| a.unknown.minor());
    let conflicted = amounts.map(|a| a.conflicted.minor());
    let basis = coverage(revenue, indexed, unknown, conflicted);
    let gap = match (revenue, cos) {
        (Some(r), Some(c)) => Some(r.checked_sub(c)?),
        _ => None,
    };
    let clears = gap
        .zip(cos)
        .filter(|(_, c)| *c > 0)
        .map(|(g, c)| above(g, c));
    let year_text = year.to_string();
    let argv = [
        "fpline",
        "ratebase",
        "screen",
        "run",
        "--recipe",
        "rev_cos",
        "--company-id",
        cid,
        "--year",
        &year_text,
        "--vintage",
        POLICY,
        "--as-of",
        source.cut.anchor().as_str(),
        "--allow-older-cut",
        "--json",
    ];
    let mut evidence = Map::from([
        ("year".into(), J::Number(year_text.clone())),
        (
            "reporting_utc_offset_seconds".into(),
            J::Number(offset.to_string()),
        ),
        ("revenue_cents".into(), cents(revenue)),
        ("filed_cos_cents".into(), cents(cos)),
        ("gap_cents".into(), cents(gap)),
        ("above_threshold".into(), clears.map_or(J::Null, J::Bool)),
        ("basis".into(), J::string(basis)),
        ("indexed_revenue_cents".into(), cents(indexed)),
        ("unknown_revenue_cents".into(), cents(unknown)),
        ("conflicted_revenue_cents".into(), cents(conflicted)),
        (
            "inspect_argv".into(),
            J::Array(argv.into_iter().map(J::string).collect()),
        ),
    ]);
    for key in [
        "ratio_exact",
        "state",
        "declaration_digest",
        "calculation_digest",
    ] {
        evidence.insert(key.into(), data.get(key)?.clone());
    }
    Some(Year {
        gap,
        qualifies: basis == "indexed" && clears == Some(true),
        offset,
        evidence: J::Object(evidence),
    })
}

type Roster = BTreeMap<String, [Option<Year>; 2]>;

fn order(roster: Roster) -> Option<Map> {
    let mut rows = Vec::with_capacity(roster.len());
    let mut total = 0i128;
    let mut ranked = 0u64;
    let mut pairs = 0u64;
    for (cid, [prior, current]) in roster {
        let mut change = None;
        let mut recurring = None;
        let status = match (&prior, &current) {
            (None, _) => "prior_unavailable",
            (_, None) => "current_unavailable",
            (Some(p), Some(c)) if p.offset != c.offset => "reporting_offset_changed",
            (Some(p), Some(c)) => {
                pairs += 1;
                if let (Some(a), Some(b)) = (p.gap, c.gap) {
                    change = Some(b.checked_sub(a)?);
                }
                if p.qualifies && c.qualifies {
                    let amount = p.gap?.min(c.gap?);
                    total = total.checked_add(amount)?;
                    recurring = Some(amount);
                    ranked += 1;
                    "persistent"
                } else {
                    "excluded"
                }
            }
        };
        let row = J::Object(Map::from([
            ("company_id".into(), J::string(&cid)),
            ("status".into(), J::string(status)),
            ("prior".into(), prior.map_or(J::Null, |y| y.evidence)),
            ("current".into(), current.map_or(J::Null, |y| y.evidence)),
            ("gap_change_cents".into(), cents(change)),
            ("recurring_gap_cents".into(), cents(recurring)),
        ]));
        rows.push(((Reverse(recurring), cid), row));
    }
    rows.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    Some(Map::from([
        ("carrier_count".into(), J::unsigned(rows.len() as u64)),
        ("paired_count".into(), J::unsigned(pairs)),
        ("ranked_count".into(), J::unsigned(ranked)),
        (
            "ranked_gap_cents".into(),
            cents((ranked > 0).then_some(total)),
        ),
        (
            "rows".into(),
            J::Array(rows.into_iter().map(|(_, r)| r).collect()),
        ),
    ]))
}

impl ServiceNode {
    fn persistence_data(
        &self,
        end: i32,
        anchor: &Anchor,
        registry: &Registry,
        reader: &FilingReader,
        context: &ViewContext<'_>,
    ) -> Option<Map> {
        let inputs = self.filing_reads.as_ref()?.rev_cos_inputs();
        // validate_rev_cos_inputs caps this roster at 256 unique carrier-years.
        let at = anchor.record_time.observed_at();
        let fil = anchor
            .contexts
            .get(&ContextId::CellFil)
            .map_or(0, |h| h.seq);
        let mut roster = Roster::new();
        let mut resolve = rev_cos_at_cut(
            &self.ledger,
            &self.cas,
            &reader.scope,
            anchor,
            registry,
            context,
        );
        for input in inputs {
            let spec = &input.spec;
            if spec.scope != reader.scope
                || !(end - 1..=end).contains(&spec.calendar_year)
                || spec.cut.at() > at
                || spec.cut.sequence() > fil
                || spec.admission.sequence > fil
                || !spec.admission.available_to_decider.available_by(at)
            {
                continue;
            }
            // Do not expose the existence of a hidden declaration in either
            // rows or counts. An error reading evidence fails the comparison.
            let Projected::Visible(source) = resolve(input).ok()? else {
                continue;
            };
            let FilingRespondent::Cid(id) = &spec.respondent else {
                return None;
            };
            let data = crate::rev_cos_wire::rev_cos_data(input, &source, context, false)?;
            if json::encode_object(&data).ok()?.len() > MAX_REPLY_BYTES {
                return None;
            }
            let observation = annual(
                id.as_str(),
                spec.calendar_year,
                spec.reporting_utc_offset_seconds,
                &source,
                &data,
            )?;
            let slots = roster.entry(id.as_str().to_owned()).or_default();
            if slots[usize::from(spec.calendar_year == end)]
                .replace(observation)
                .is_some()
            {
                return None;
            }
        }
        if roster.is_empty() {
            return None;
        }
        let mut data = order(roster)?;
        data.extend([
            ("schema".into(), J::string("fpline.rev-cos-persistence/1")),
            ("recipe".into(), J::string("rev_cos_persistence")),
            ("year".into(), J::Number(end.to_string())),
            ("prior_year".into(), J::Number((end - 1).to_string())),
            ("input_anchor".into(), J::string(&anchor.anchor_id)),
            (
                "input_anchor_digest".into(),
                J::string(anchor.digest().to_hex()),
            ),
            ("vintage".into(), J::string(POLICY)),
            ("threshold_exclusive".into(), J::string("21/20")),
            ("currency".into(), J::string("USD")),
            (
                "population".into(),
                J::string("visible_installed_declarations"),
            ),
            (
                "disclosure_policy_digest".into(),
                J::string(context.policy.digest().to_hex()),
            ),
            ("mapping_authority".into(), J::string("owner-declared")),
            ("visibility".into(), J::string("internal")),
            ("status".into(), J::string("screen-only")),
            ("assured".into(), J::Bool(false)),
            ("classifier_qualified".into(), J::Bool(false)),
            ("docket_outcome".into(), J::string("not_assessed")),
            ("index_applicability".into(), J::string("not_assessed")),
        ]);
        let digest = hash(&json::encode_object(&data).ok()?);
        data.insert("calculation_digest".into(), J::string(digest.to_hex()));
        (json::encode_object(&data).ok()?.len() <= MAX_REPLY_BYTES).then_some(data)
    }

    pub(crate) fn run_rev_cos_persistence(
        &self,
        session: &VerifiedSession,
        args: &Map,
    ) -> ServiceReply {
        let invalid = || {
            self.reply_refusal_for(
                Some(session), Some("CELL-SCR"), VERB, 201, "NoClaimInDomain",
                "Select only the ending year, latest-at-cut vintage and optional exact retained anchor for rev_cos_persistence.",
                ExitCode::DomainLaw, vec![],
            )
        };
        let Some(year) = args
            .get("year")
            .and_then(json_u64)
            .filter(|y| (2..=9998).contains(y))
        else {
            return invalid();
        };
        if args.keys().any(|k| {
            !matches!(
                k.as_str(),
                "recipe" | "year" | "as_of" | "vintage" | "allow_older_cut"
            )
        }) || args
            .get("allow_older_cut")
            .is_some_and(|v| !matches!(v, J::Bool(_)))
            || args
                .get("as_of")
                .is_some_and(|v| v.as_str().is_none_or(str::is_empty))
        {
            return invalid();
        }
        if args.get("vintage").and_then(J::as_str) != Some(POLICY) {
            return self.reply_refusal_for(
                Some(session),
                Some("CELL-FIL"),
                VERB,
                221,
                "VintageUnspecified",
                "Supply --vintage latest-at-cut for both annual observations.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        let cut = match self.filing_read_cut(
            session,
            VERB,
            args,
            args.get("allow_older_cut") == Some(&J::Bool(true)),
        ) {
            Ok(cut) => cut,
            Err(reply) => return *reply,
        };
        if args
            .get("as_of")
            .and_then(J::as_str)
            .is_some_and(|a| a != cut.anchor_id)
        {
            return invalid();
        }
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return self.rev_cos_unavailable(session, VERB);
        };
        match self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
            self.persistence_data(year as i32, anchor, registry, reader, context)
        }) {
            Err(reply) => *reply,
            Ok(None) => self.rev_cos_unavailable(session, VERB),
            Ok(Some(data)) => self.reply_ok(
                VERB, Some(cut.anchor_id), data,
                "Two-year carrier revenue and filed cost comparison for the visible roster. Internal diagnostic only.".into(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_threshold_handles_fractional_cents_and_extreme_costs() {
        for cost in 1..=1000 {
            for gap in -1..=52 {
                assert_eq!(above(gap, cost), (cost + gap) * 20 > cost * 21);
            }
        }
        assert!(!above(i128::MAX, 0));
        assert!(!above(i128::MAX, -1));
        assert!(!above(i128::MAX / 20, i128::MAX));
        assert!(above(i128::MAX / 20 + 1, i128::MAX));
        assert_eq!(coverage(Some(100), Some(50), Some(0), Some(0)), "mixed");
        assert_eq!(
            coverage(Some(100), Some(0), Some(0), Some(0)),
            "non_indexed"
        );
        assert_eq!(coverage(Some(100), Some(50), Some(50), Some(0)), "unknown");
        assert_eq!(
            coverage(Some(100), Some(50), Some(25), Some(25)),
            "conflicted"
        );
        assert_eq!(coverage(Some(100), None, None, None), "unavailable");
    }

    #[test]
    fn smaller_annual_gaps_sort_first_with_stable_ties_and_no_netting() {
        let obs = |n: i128| {
            Some(Year {
                gap: Some(n),
                qualifies: n > 0,
                offset: 0,
                evidence: cents(Some(n)),
            })
        };
        let inputs = [
            ("C000003", [obs(200), obs(100)]),
            ("C000002", [obs(500), obs(100)]),
            ("C000004", [obs(150), obs(300)]),
            ("C000001", [obs(-999), obs(1000)]),
            ("C000005", [None, obs(9999)]),
        ];
        let result = order(inputs.into_iter().map(|(k, v)| (k.into(), v)).collect()).unwrap();
        assert_eq!(result["ranked_count"], J::unsigned(3));
        assert_eq!(result["ranked_gap_cents"], J::string("350"));
        let J::Array(rows) = &result["rows"] else {
            panic!("missing carrier rows")
        };
        assert_eq!(
            rows.iter()
                .filter_map(|r| r.get("company_id")?.as_str())
                .collect::<Vec<_>>(),
            ["C000004", "C000002", "C000003", "C000001", "C000005"]
        );
        assert_eq!(rows[1].get("gap_change_cents"), Some(&J::string("-400")));
        assert_eq!(rows[4].get("recurring_gap_cents"), Some(&J::Null));
        assert!(
            order(Roster::from([
                ("C000001".into(), [obs(i128::MAX), obs(i128::MAX)]),
                ("C000002".into(), [obs(1), obs(1)])
            ]))
            .is_none()
        );
        assert!(
            order(Roster::from([(
                "C000001".into(),
                [obs(i128::MIN), obs(i128::MAX)]
            )]))
            .is_none()
        );
    }
}
