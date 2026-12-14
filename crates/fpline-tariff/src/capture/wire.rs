//! Canonical capture bodies retain every influential input and no ambient clock.
use super::*;
use fpline_formats::json::encode_sorted;

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}
fn text(value: impl Into<String>) -> JsonValue { JsonValue::string(value) }
fn digest(value: Digest) -> JsonValue { text(value.to_hex()) }
fn time(value: Instant) -> JsonValue { JsonValue::Number(value.unix_seconds().to_string()) }
fn rational(value: Rational) -> JsonValue {
    object([("numerator", text(value.numerator().to_string())), ("denominator", text(value.denominator().to_string()))])
}
fn interval(value: TimeInterval) -> JsonValue {
    object([("start", time(value.start())), ("end", time(value.end()))])
}

pub(super) fn digest_value(value: &JsonValue) -> Result<Digest, CaptureError> {
    encode_sorted(value).map(|bytes| hash(&bytes))
        .map_err(|_| CaptureError::Invalid("capture canonical encoding"))
}

fn status(value: LegalStatus) -> JsonValue {
    let (kind, facet) = match value {
        LegalStatus::Filed => ("filed", None),
        LegalStatus::Suspended => ("suspended", None),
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

fn coverage(value: &ClauseCoverage) -> JsonValue {
    object([
        ("period", interval(value.period)),
        ("slices", JsonValue::Array(value.slices.iter().map(|slice| object([
            ("zone", text(slice.zone.to_string())),
            ("period", interval(slice.period)),
            ("clause", clause(&slice.clause)),
        ])).collect())),
    ])
}

fn context(value: &CaptureContext) -> JsonValue {
    object([
        ("world", text(value.world.to_string())), ("scope", text(value.scope.to_string())),
        ("effective_at", time(value.at)), ("decision_at", time(value.decision_at)),
        ("input_anchor", digest(value.input_anchor)), ("input_digest", digest(value.input_digest)),
    ])
}

pub(super) fn formula(value: &BasisFormula) -> JsonValue {
    object([
        ("schema", text("fpline.capture.basis_formula.v1")),
        ("operator", text("capped_positive_basis_payoff")),
        ("alpha", rational(value.alpha)), ("threshold", rational(value.threshold)),
        ("cap", rational(value.cap)),
    ])
}

fn authorization(value: &FormulaAuthorization) -> JsonValue {
    let qualification = match &value.qualification {
        FormulaQualification::Unqualified => object([("kind", text("unqualified"))]),
        FormulaQualification::LabelledFixture => object([("kind", text("labelled_fixture"))]),
        FormulaQualification::Qualified { gate_receipt } => object([
            ("kind", text("qualified")), ("gate_receipt", digest(*gate_receipt)),
        ]),
    };
    object([
        ("proposition", text(value.proposition.clone())), ("clause", text(value.clause.to_string())),
        ("world", text(value.world.to_string())), ("scope", text(value.scope.to_string())),
        ("effective", interval(value.effective)), ("known_at", time(value.known_at)),
        ("witness", digest(value.witness)), ("formula_digest", digest(value.formula_digest)),
        ("qualification", qualification),
    ])
}

fn draw(value: &MarketDraw) -> JsonValue {
    object([
        ("identity", digest(value.identity)), ("world", text(value.world.to_string())),
        ("scope", text(value.scope.to_string())), ("at", time(value.at)),
        ("input_anchor", digest(value.input_anchor)), ("currency", text(value.currency.code())),
        ("basis", rational(value.basis)), ("quantity", rational(value.quantity)),
        ("total_surplus", rational(value.total_surplus)), ("holder_rent", rational(value.holder_rent)),
        ("recourse_bound", rational(value.recourse_bound)),
    ])
}

fn terms(value: &CaptureTerms) -> JsonValue {
    match value {
        CaptureTerms::Unattributed { reason } => object([
            ("kind", text("unattributed")), ("reason", text(reason.to_string())),
        ]),
        CaptureTerms::FixedRetention { retained_dth, fuel_dth, lauf_dth, .. }
        | CaptureTerms::FixedRetentionSlices { retained_dth, fuel_dth, lauf_dth, .. } => object([
            ("kind", text("fixed_retention")), ("retained_dth", rational(*retained_dth)),
            ("fuel_dth", rational(*fuel_dth)), ("lauf_dth", rational(*lauf_dth)),
            ("owner_function", text("retained_minus_fuel_minus_signed_lauf")),
        ]),
        CaptureTerms::Tracker { timing_interest, settlement_at, .. }
        | CaptureTerms::TrackerSlices { timing_interest, settlement_at, .. } => object([
            ("kind", text("tracker_with_true_up")), ("timing_interest", rational(*timing_interest)),
            ("settlement_at", time(*settlement_at)), ("owner_function", text("zero_principal_separate_authorized_timing")),
        ]),
        CaptureTerms::CosEmbedded { reset_at, .. } => object([
            ("kind", text("cos_embedded")), ("reset_at", time(*reset_at)),
            ("owner_function", text("saving_until_reset")),
        ]),
        CaptureTerms::ContractFixed { contract_end, .. } => object([
            ("kind", text("contract_fixed")), ("contract_end", time(*contract_end)),
            ("owner_function", text("fixed_price_share_one")),
        ]),
        CaptureTerms::ContractFormula { authorization: auth, formula: expression, draw: state, contract_end, .. } => object([
            ("kind", text("contract_fixed")), ("contract_end", time(*contract_end)),
            ("owner_function", text("per_draw_authorized_formula")),
            ("authorization", authorization(auth)), ("formula", formula(expression)), ("draw", draw(state)),
        ]),
        CaptureTerms::PassThrough { .. } => object([
            ("kind", text("pass_through")), ("owner_function", text("zero")),
        ]),
    }
}

fn holding(value: HoldingPeriod) -> JsonValue {
    match value {
        HoldingPeriod::UntilNextRateCase => object([("kind", text("until_next_rate_case"))]),
        HoldingPeriod::UntilReset { at } => object([("kind", text("until_reset")), ("at", time(at))]),
        HoldingPeriod::UntilSettlement { at } => object([("kind", text("until_authorized_settlement")), ("at", time(at))]),
        HoldingPeriod::Contract { end } => object([("kind", text("contract_term")), ("end", time(end))]),
        HoldingPeriod::None => object([("kind", text("none"))]),
        HoldingPeriod::Unattributed => object([("kind", text("unattributed"))]),
    }
}

pub(super) fn record(record: &CaptureAttribution, include_identity: bool) -> JsonValue {
    let view = &record.view;
    let mut fields = vec![
        ("schema".into(), text(if view.clause_coverage.is_some() {
            "fpline.capture.attribution.v2"
        } else { "fpline.capture.attribution.v1" })),
        ("term".into(), text(view.term.to_string())), ("context".into(), context(&view.context)),
        ("unit".into(), text(view.unit.as_str())),
        ("class".into(), view.class.map_or(JsonValue::Null, |value| text(value.as_str()))),
        ("clause".into(), view.clause.as_ref().map_or(JsonValue::Null, clause)),
        ("total".into(), rational(view.total)), ("owner".into(), rational(view.owner)),
        ("holder".into(), rational(view.holder)), ("system".into(), rational(view.system)),
        ("timing_interest".into(), object([
            ("owner", rational(view.timing_interest)),
            // build checked both signs before publishing this immutable value.
            ("holder", rational(Rational::ZERO.checked_sub(view.timing_interest)
                .expect("validated capture timing transfer"))),
        ])),
        ("holding_period".into(), holding(view.holding)),
        ("conditional_legal_status".into(), JsonValue::Bool(view.conditional_legal_status)),
        ("measurement_dominated".into(), JsonValue::Bool(view.measurement_dominated)),
        ("physical_savings_attribution".into(), JsonValue::Bool(false)),
        ("unattributed_reason".into(), view.unattributed_reason.as_ref().map_or(JsonValue::Null, |id| text(id.to_string()))),
        ("terms".into(), terms(&record.request.terms)),
        ("labelled_fixture".into(), JsonValue::Bool(view.labelled_fixture)),
        ("claim_level".into(), text("screen-only")),
        ("valuation".into(), text("undiscounted_no_objective_booking")),
        ("flags".into(), crate::TariffFlags::new().to_json()),
        ("supersedes".into(), record.predecessor.map_or(JsonValue::Null, |id| text(format!("cat_{}", id.to_hex())))),
    ];
    // Preserve the original single-clause canonical contract byte-for-byte.
    // Composite records have their own schema and retain every legal input.
    if let Some(value) = &view.clause_coverage {
        fields.push(("clause_coverage".into(), coverage(value)));
    }
    if include_identity {
        fields.push(("id".into(), text(record.id())));
        fields.push(("digest".into(), digest(record.digest)));
    }
    JsonValue::Object(fields)
}
