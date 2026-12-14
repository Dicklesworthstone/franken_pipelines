//! Canonical calculation identity retains inputs and source commitments.
use super::*;
use fpline_time::Instant;

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}
fn text(value: impl Into<String>) -> JsonValue { JsonValue::string(value) }
fn digest(value: Digest) -> JsonValue { text(value.to_hex()) }
fn time(value: Instant) -> JsonValue { JsonValue::Number(value.unix_seconds().to_string()) }
fn rational(value: Rational) -> JsonValue {
    object([("numerator", text(value.numerator().to_string())), ("denominator", text(value.denominator().to_string()))])
}
fn optional(value: Option<Rational>) -> JsonValue { value.map_or(JsonValue::Null, rational) }
fn interval(value: TimeInterval) -> JsonValue {
    object([("start", time(value.start())), ("end", time(value.end()))])
}
fn status(value: LegalStatus) -> JsonValue {
    let (kind, facet) = match value {
        LegalStatus::Filed => ("filed", None), LegalStatus::Suspended => ("suspended", None),
        LegalStatus::EffectiveSubjectToRefund => ("effective_subject_to_refund", None),
        LegalStatus::Final { judicial_review_pending } => ("final", Some(("judicial_review_pending", judicial_review_pending))),
        LegalStatus::VacatedOrRemanded { vacatur } => ("vacated_or_remanded", Some(("vacatur", vacatur))),
        LegalStatus::Rejected => ("rejected", None), LegalStatus::Withdrawn => ("withdrawn", None),
        LegalStatus::Superseded => ("superseded", None), LegalStatus::Expired => ("expired", None),
    };
    let mut fields = vec![("kind".into(), text(kind))];
    if let Some((name, value)) = facet { fields.push((name.into(), JsonValue::Bool(value))); }
    JsonValue::Object(fields)
}
fn clause(value: &ClauseEvidence) -> JsonValue {
    object([
        ("legal_fact_id", text(value.fact.to_string())), ("locator", text(value.locator.clone())),
        ("source_sha256", text(value.source.to_hex())), ("witness", digest(value.witness)),
        ("world", text(value.world.to_string())), ("scope", text(value.scope.to_string())),
        ("effective", interval(value.effective)), ("known_at", time(value.known_at)),
        ("status", status(value.status)),
        ("refund_conditions", JsonValue::Array(value.refund_conditions.iter().map(|id| text(id.to_string())).collect())),
    ])
}
fn context(value: &CaptureContext) -> JsonValue {
    object([
        ("world", text(value.world.to_string())), ("scope", text(value.scope.to_string())),
        ("effective_at", time(value.at)), ("decision_at", time(value.decision_at)),
        ("input_anchor", digest(value.input_anchor)), ("input_digest", digest(value.input_digest)),
    ])
}
fn implementation_digest() -> Digest {
    let mut bytes = include_bytes!("../tracker.rs").to_vec();
    bytes.extend_from_slice(include_bytes!("wire.rs"));
    hash(&bytes)
}

pub(super) fn record(record: &TrackerProjection, include_identity: bool) -> JsonValue {
    let input = &record.request;
    let view = &record.view;
    let mut fields = vec![
        ("schema".into(), text("fpline.tracker.projection.v1")),
        ("implementation_digest".into(), digest(implementation_digest())),
        ("context".into(), context(&input.context)),
        ("closed_period".into(), interval(input.closed_period)),
        ("next_period".into(), interval(input.next_period)),
        ("unit".into(), text("Dth")), ("rate_unit".into(), text("Dth_per_Dth")),
        ("opening".into(), optional(input.opening)),
        ("forecast_cost".into(), optional(input.forecast_cost)),
        ("forecast_determinant".into(), optional(input.forecast_determinant)),
        ("policy".into(), object([
            ("kind", text("full_liquidation")), ("lag_periods", JsonValue::Number("0".into())),
            ("smoothing", text("none")), ("interest", text("none")),
            ("forecast_separately_settled_credits", rational(Rational::ZERO)),
            ("source_digest", digest(input.policy.source_digest)),
            ("floor", optional(input.policy.floor)), ("cap", optional(input.policy.cap)),
            ("clause", clause(&input.policy.clause)),
        ])),
        ("state".into(), text(if view.complete() { "complete" } else { "incomplete" })),
        ("missing".into(), JsonValue::Array(view.missing.iter().map(|value| text(value.as_str())).collect())),
        ("raw_rate".into(), optional(view.raw_rate)),
        ("applied_rate".into(), optional(view.applied_rate)),
        ("projected_recovery".into(), optional(view.projected_recovery)),
        ("carry_balance".into(), optional(view.carry_balance)),
        ("bound_applied".into(), view.bound_applied.map_or(JsonValue::Null, |value| text(value.as_str()))),
        ("prospective_at_decision".into(), JsonValue::Bool(view.prospective_at_decision)),
        ("conditional_legal_status".into(), JsonValue::Bool(view.conditional_legal_status)),
        ("claim_level".into(), text("screen-only")),
        ("projected_rate_filed".into(), JsonValue::Bool(false)),
        ("true_up_issued".into(), JsonValue::Bool(false)),
        ("qualified".into(), JsonValue::Bool(false)),
        ("physical_savings_attribution".into(), JsonValue::Bool(false)),
        ("flags".into(), crate::TariffFlags::new().to_json()),
    ];
    if include_identity { fields.push(("digest".into(), digest(record.digest))); }
    JsonValue::Object(fields)
}
