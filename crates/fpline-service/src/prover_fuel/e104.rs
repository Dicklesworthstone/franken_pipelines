//! Filed-energy reproduction of the fixed KA-MEAS-03 cohort. All expected
//! values come from an independent capture, never a request or derived rate.
//! This diagnostic does not mint an independent receipt or a gate record.
use super::*;
use fpline_envelope::{Envelope, EnvelopeSpec};
use fpline_projection::ProjectionCut;
use fpline_ratebase::retention::e104::{self, Case};
use fpline_registry::{DeterminismClass, Registry, ToleranceKind};

const VERB: &str = "ratebase.known_answer";
const EXACT: &str = "TOL-E104-FILED-DTH";
const BOUND: &str = "TOL-E104-BOUND-DTH";

pub(super) fn selection(args: &Fields) -> Option<(Page<'_>, Option<SourceSha256>)> {
    if args.contains_key("id") == args.contains_key("ka_id")
        || args.keys().any(|k| {
            !matches!(
                k.as_str(),
                "ka_id" | "id" | "oracle" | "as_of" | "allow_older_cut"
            )
        })
    {
        return None;
    }
    let oracle = match args.get("oracle") {
        Some(v) => Some(SourceSha256::parse_hex(v.as_str()?).ok()?),
        None => None,
    };
    let older = match args.get("allow_older_cut") {
        None => false,
        Some(JsonValue::Bool(value)) => *value,
        _ => return None,
    };
    Some((
        Page {
            cid: None,
            year: None,
            offset: 0,
            limit: 0,
            snapshot: None,
            older,
        },
        oracle,
    ))
}

fn rules() -> Option<(i128, JsonValue)> {
    let registry = Registry::load(
        "tolerances",
        include_str!("../../../../registries/tolerances.toml"),
    )
    .ok()?;
    let exact = registry.tolerance(EXACT).ok()?;
    let bound = registry.tolerance(BOUND).ok()?;
    if [exact, bound]
        .iter()
        .any(|t| t.kind != ToleranceKind::Absolute || t.value.denominator() != 1)
        || exact.class != DeterminismClass::Exact
        || exact.value.numerator() != 0
        || bound.class != DeterminismClass::WithinTol
        || bound.value.numerator() <= 0
    {
        return None;
    }
    Some((
        bound.value.numerator(),
        object([
            ("registry_digest", text(registry.digest())),
            ("epoch", JsonValue::unsigned(registry.epoch())),
            ("equality_id", text(EXACT)),
            ("equality_digest", text(exact.content_digest())),
            ("bound_id", text(BOUND)),
            ("bound_digest", text(bound.content_digest())),
            ("absolute_limit_dth", text(bound.value.numerator())),
        ]),
    ))
}

fn case_data(case: &Case, ledger: &FuelRetentionLedger) -> JsonValue {
    let row = case.key.as_ref().and_then(|k| ledger.rows.get(k));
    let reported = row.map_or(JsonValue::Null, |row| {
        object([
            ("filing_id", text(&row.filing.filing_id)),
            (
                "published_unix_secs",
                JsonValue::Number(row.filing.published.unix_seconds().to_string()),
            ),
            ("source_sha256", text(row.filing.source.to_hex())),
            ("fuel_used", line(row.filed.fuel_used)),
            ("lauf_32", line(row.filing.lauf_32)),
            (
                "retained",
                line(if case.comparable {
                    row.filed.retained_fuel
                } else {
                    row.filed.retained_lauf
                }),
            ),
        ])
    });
    object([
        ("cid", text(case.cid)),
        ("year", JsonValue::Number(case.year.to_string())),
        ("key", case.key.as_ref().map_or(JsonValue::Null, key)),
        ("in_claim", JsonValue::Bool(case.comparable)),
        (
            "retained_element",
            text(if case.comparable {
                "retained_fuel"
            } else {
                "retained_lauf"
            }),
        ),
        ("reported", reported),
        (
            "expected_dth",
            case.expected_dth.map_or(JsonValue::Null, text),
        ),
        (
            "observed_dth",
            case.observed_dth.map_or(JsonValue::Null, text),
        ),
        ("exact", case.exact.map_or(JsonValue::Null, JsonValue::Bool)),
        (
            "within_bound",
            case.within_bound.map_or(JsonValue::Null, JsonValue::Bool),
        ),
        ("status", text(case.status)),
    ])
}

impl ServiceNode {
    pub(super) fn fuel_reproduction_reply(
        &self,
        session: &VerifiedSession,
        cut: &ProjectionCut,
        ledger: &FuelRetentionLedger,
        evidence: &Supplements,
        manifest: SourceSha256,
    ) -> ServiceReply {
        let refuse = |code, name, message| {
            self.filing_reply_at_cut(
                self.reply_refusal_for(
                    Some(session),
                    Some("CELL-FIL"),
                    VERB,
                    code,
                    name,
                    message,
                    ExitCode::DomainLaw,
                    vec![],
                ),
                cut,
            )
        };
        let Some((limit, tolerance)) = rules() else {
            return refuse(
                187,
                "ToleranceUnregistered",
                "Both signed Dth and absolute limit rules are required.",
            );
        };
        let report = match e104::compare(ledger, &evidence.e104, limit) {
            Ok(value) => value,
            Err(error) => {
                return refuse(
                    error.refusal_code(),
                    "InvalidRetentionComparison",
                    "The comparison requires a consistent, non-future manifest and distinct filed operands.",
                );
            }
        };
        let cases = report
            .cases
            .iter()
            .filter(|case| case.comparable)
            .map(|case| case_data(case, ledger))
            .collect::<Vec<_>>();
        let excluded = report
            .cases
            .iter()
            .find(|case| !case.comparable)
            .map_or(JsonValue::Null, |case| case_data(case, ledger));
        // A source hash proves which bytes were compared. The historical
        // review receipt and the independent tariff and determinant proof
        // are separate evidence and cannot be deduced from those bytes.
        let mut reply = refuse(
            270,
            "IndependentReceiptRequired",
            "Filed arithmetic only. Qualification requires independent review of the frozen E104 inputs and their tariff basis.",
        );
        let mut data = reply.envelope.data().clone();
        data.extend(Fields::from([
            ("ka_id".into(), text("KA-MEAS-03")),
            ("kind".into(), text("R")),
            ("unit".into(), text("Dth")),
            ("verdict".into(), text("unqualified")),
            ("arithmetic".into(), text(report.arithmetic)),
            ("known_answer_qualified".into(), JsonValue::Bool(false)),
            ("retention_status".into(), text("assumed")),
            ("physical_attribution".into(), JsonValue::Bool(false)),
            ("oracle_sha256".into(), text(manifest.to_hex())),
            ("oracle_cases".into(), count(evidence.e104.len())),
            (
                "snapshot_sha256".into(),
                text(ledger.pins.snapshot.to_hex()),
            ),
            (
                "cut_unix_secs".into(),
                JsonValue::Number(ledger.cut.unix_seconds().to_string()),
            ),
            ("tolerances".into(), tolerance),
            ("required".into(), count(cases.len())),
            ("matched".into(), count(report.matched)),
            ("missing".into(), count(report.missing)),
            ("mismatched".into(), count(report.mismatched)),
            ("cases".into(), JsonValue::Array(cases)),
            ("excluded".into(), excluded),
        ]));
        if !json::encode_object(&data).is_ok_and(|bytes| bytes.len() <= MAX_PAGE_BYTES) {
            return refuse(
                270,
                "ComparisonUnavailable",
                "The complete fixed cohort exceeds the evidence response size.",
            );
        }
        let Ok(envelope) = Envelope::new(EnvelopeSpec {
            event: reply.envelope.event(),
            verb: VERB.to_owned(),
            anchor: Some(cut.anchor_id.clone()),
            mode: reply.envelope.mode(),
            data,
            certificate: None,
            warnings: vec![],
            refusal: reply.envelope.refusal().cloned(),
            next_actions: reply.envelope.next_actions().to_vec(),
        }) else {
            return reply;
        };
        reply.envelope = envelope;
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_precision_and_magnitude_use_separate_registered_rules() {
        let (limit, applied) = rules().unwrap();
        assert_eq!(limit, 650_000);
        assert_ne!(applied.get("equality_digest"), applied.get("bound_digest"));
        let mut args = Fields::from([("ka_id".into(), text("KA-MEAS-03"))]);
        assert!(selection(&args).is_some());
        for forbidden in [
            "year",
            "company_id",
            "limit",
            "rows",
            "expected_dth",
            "oracle",
        ] {
            args.insert(forbidden.into(), text("1"));
            assert!(selection(&args).is_none());
            args.remove(forbidden);
        }
    }
}
