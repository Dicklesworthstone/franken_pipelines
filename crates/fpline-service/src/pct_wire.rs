//! Exact PCT results and original legal/filing provenance after current guards.
use std::collections::{BTreeMap, BTreeSet};
use fpline_claim::{
    FilingSelection, Issuer, Jurisdiction, LegalKind, LegalPayloadView, LegalStatus,
    LegalView, Retroactivity, ViewContext,
};
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_filing::etariff::EtariffLocator;
use fpline_ledger::ContextRef;
use fpline_money::Price;
use fpline_regscreen::{pct::{PctDisposition, PctRole, PctUndecidableReason}, pct_source::PctUnavailableReason};
use fpline_time::{AvailabilityTime, SupportedTime, TimeInterval};
use fpline_units::Rational;
use crate::legal_store::LegalSourceEvidence;
use crate::pct_inputs::{EtariffRateUnit, PctInput, PctRateToken, ResolvedPct};

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn ratio(value: Rational) -> JsonValue { text(format!("{}/{}", value.numerator(), value.denominator())) }
fn role(value: PctRole) -> &'static str { match value {
    PctRole::PriorFiledRate => "prior_filed_rate", PctRole::ProposedRate => "proposed_rate",
    PctRole::EarlierFiledCos => "earlier_filed_cos", PctRole::LaterFiledCos => "later_filed_cos",
} }
pub(crate) fn reference(value: ContextRef) -> JsonValue { object([
    ("context", text(value.context.as_str())), ("seq", number(value.seq)), ("digest", text(value.digest)),
]) }
pub(crate) fn interval(value: TimeInterval) -> JsonValue { object([
    ("start_unix_seconds", number(value.start().unix_seconds())),
    ("end_unix_seconds", number(value.end().unix_seconds())), ("end_exclusive", JsonValue::Bool(true)),
]) }
pub(crate) fn supported(value: SupportedTime) -> JsonValue { object([
    ("earliest_unix_seconds", number(value.earliest().unix_seconds())),
    ("latest_unix_seconds", number(value.latest().unix_seconds())),
]) }
pub(crate) fn availability(value: AvailabilityTime) -> JsonValue { match value {
    AvailabilityTime::Unknown => JsonValue::Null, AvailabilityTime::Supported(at) => supported(at),
} }
pub(crate) fn price(value: &Price) -> JsonValue { object([
    ("currency", text(value.ccy().code())), ("mantissa", text(value.mantissa())), ("scale", number(value.scale())),
    ("denominator_kind", text(value.per().kind)), ("basis_id", text(value.per().basis.as_str())),
]) }
pub(crate) fn status(value: LegalStatus) -> JsonValue {
    let (kind, review, vacatur) = match value {
        LegalStatus::Filed => ("filed", None, None), LegalStatus::Suspended => ("suspended", None, None),
        LegalStatus::EffectiveSubjectToRefund => ("effective_subject_to_refund", None, None),
        LegalStatus::Final { judicial_review_pending } => ("final", Some(judicial_review_pending), None),
        LegalStatus::VacatedOrRemanded { vacatur } => ("vacated_or_remanded", None, Some(vacatur)),
        LegalStatus::Rejected => ("rejected", None, None), LegalStatus::Withdrawn => ("withdrawn", None, None),
        LegalStatus::Superseded => ("superseded", None, None), LegalStatus::Expired => ("expired", None, None),
    };
    object([("kind", text(kind)), ("judicial_review_pending", review.map_or(JsonValue::Null, JsonValue::Bool)),
        ("vacatur", vacatur.map_or(JsonValue::Null, JsonValue::Bool))])
}
pub(crate) fn retroactivity(value: &Retroactivity) -> JsonValue {
    let (kind, id) = match value {
        Retroactivity::RefundWithInterest { rule } => ("refund_with_interest", Some(rule)),
        Retroactivity::ProspectiveOnly => ("prospective_only", None),
        Retroactivity::PpaToProductionMonth { clause } => ("ppa_to_production_month", Some(clause)),
        Retroactivity::TrueUp { period } => ("true_up", Some(period)), Retroactivity::None => ("none", None),
    };
    object([("kind", text(kind)), ("reference", id.map_or(JsonValue::Null, |id| text(id.as_str())))])
}
pub(crate) fn jurisdiction(value: &Jurisdiction) -> JsonValue {
    let (kind, state) = match value {
        Jurisdiction::Nga4 => ("nga4", None), Jurisdiction::Nga5 => ("nga5", None),
        Jurisdiction::Nga7 => ("nga7", None), Jurisdiction::Ngpa311 => ("ngpa311", None),
        Jurisdiction::Hinshaw => ("hinshaw", None), Jurisdiction::Ica => ("ica", None),
        Jurisdiction::State(state) => ("state", Some(state)), Jurisdiction::Undetermined => ("undetermined", None),
    };
    object([("kind", text(kind)), ("state", state.map_or(JsonValue::Null, |id| text(id.as_str())))])
}
fn legal_view(value: &LegalView) -> Option<JsonValue> {
    let Issuer::Transporter(cid) = value.issuer() else { return None; };
    let LegalPayloadView::Rate { schedule, component, value: rate, minimum, maximum } = value.payload() else { return None; };
    let kind = match value.kind() { LegalKind::TariffRecord => "tariff_record", LegalKind::RateComponent => "rate_component", _ => return None };
    let witness = value.status_witness().ok()?;
    Some(object([
        ("fact_id", text(value.id())), ("fact_digest", text(value.id().digest())), ("kind", text(kind)),
        ("issuer", object([("kind", text("transporter")), ("company_id", text(cid.as_str()))])),
        ("instrument", object([("identity", text(value.instrument().identity.as_str())),
            ("version", text(value.instrument().version.as_str())), ("locator", text(&value.instrument().locator))])),
        ("schedule", text(schedule.as_str())), ("component", text(component.as_str())), ("rate", price(rate)),
        ("minimum", minimum.as_ref().map_or(JsonValue::Null, price)), ("maximum", maximum.as_ref().map_or(JsonValue::Null, price)),
        ("status", status(value.status())), ("status_witness", text(witness.receipt)),
        ("status_witness_cut", crate::fuel_inputs::codec::atoms::cut(&witness.cut)),
        ("effective", interval(value.time().effective())), ("act_time", supported(value.act().time())),
        ("publication", availability(value.time().publication_time())),
        ("record_time_unix_seconds", number(value.time().record_time().observed_at().unix_seconds())),
        ("issuer_act", object([
            ("actor", text(value.act().admitted().actor.as_str())), ("role", text(value.act().admitted().role.as_str())),
            ("receipt", text(value.act().admitted().receipt)),
        ])),
        ("retroactivity", retroactivity(value.retroactivity())), ("jurisdiction", jurisdiction(value.jurisdiction())),
        ("conditions", JsonValue::Array(value.conditions().iter().map(|id| text(id.as_str())).collect())),
        ("refund_conditions", JsonValue::Array(value.refund_conditions().iter().map(|id| text(id.as_str())).collect())),
        ("refund_resolutions", JsonValue::Array(value.resolutions().iter().map(|resolution| object([
            ("condition", text(resolution.condition.as_str())), ("order", text(resolution.order)),
        ])).collect())),
        ("history", JsonValue::Array(value.history().iter().map(text).collect())),
        ("source_sha256s", JsonValue::Array(value.provenance().sources.iter().map(|source| text(source.to_hex())).collect())),
    ]))
}
pub(crate) fn legal_source(value: &LegalSourceEvidence) -> JsonValue { object([
    ("fact_id", text(value.fact)), ("source_sha256", text(value.source_sha256.to_hex())),
    ("cas_root", text(value.cas_root)), ("content_digest", text(value.content_digest)),
    ("committed", reference(value.committed)), ("source_key", text(&value.source_key)), ("endpoint", text(&value.endpoint)),
    ("retrieved_at_unix_seconds", number(value.retrieved_at.unix_seconds())),
    ("authority_witness", JsonValue::Bool(value.authority_witness)),
    ("evidence_refs", JsonValue::Array(value.refs.iter().copied().map(reference).collect())),
]) }
pub(crate) fn locator(value: &EtariffLocator) -> JsonValue { object([
    ("source_sha256", text(Digest::from_bytes(value.source_sha256))), ("element_path", text(&value.element_path)),
    ("element_byte_range", JsonValue::Array(vec![number(value.element_range.start), number(value.element_range.end)])),
    ("content_byte_range", JsonValue::Array(vec![number(value.content_range.start), number(value.content_range.end)])),
]) }
fn token(value: &PctRateToken) -> JsonValue { object([
    ("role", text(role(value.role))), ("fact_id", text(value.fact)),
    ("source_sha256", text(value.source_sha256.to_hex())), ("cas_root", text(value.cas_root)),
    ("content_digest", text(value.content_digest)), ("source_committed", reference(value.source_committed)),
    ("record", object([
        ("company_id", text(&value.record.company_id)), ("tariff_id", text(value.record.tariff_id)),
        ("record_id", text(value.record.record_id)), ("option_code", text(&value.record.option_code)), ("version", text(&value.record.version)),
    ])),
    ("record_xml_locator", locator(&value.record_locator)), ("field_xml_locator", locator(&value.field_locator)),
    ("record_content_sha256", text(Digest::from_bytes(value.record_content_sha256))),
    ("decoded_field", text("record_plain_text")), ("decoded_token_start", number(value.token_start)),
    ("decoded_token_end", number(value.token_end)), ("decoded_numeric_token", text(&value.token)),
    ("printed_unit", text(match value.unit {
        EtariffRateUnit::DollarsPerBarrel => "usd_per_barrel", EtariffRateUnit::CentsPerBarrel => "cents_per_barrel",
    })),
]) }
pub(crate) fn filing_selection(value: &FilingSelection, evidence: &mut BTreeSet<Digest>) -> JsonValue {
    evidence.extend([value.selection_digest(), value.admission_witness()]);
    evidence.extend(value.revision_witnesses().iter().copied()); evidence.extend(value.order_witness());
    object([
        ("fact_id", text(value.fact().id().as_str())), ("selection_digest", text(value.selection_digest())),
        ("admission_witness", text(value.admission_witness())),
        ("revision_witnesses", JsonValue::Array(value.revision_witnesses().iter().map(text).collect())),
        ("order_witness", value.order_witness().map_or(JsonValue::Null, text)),
        ("material_sources", JsonValue::Array(value.material_source_sha256s().iter().map(|source| text(source.to_hex())).collect())),
    ])
}

pub(crate) fn pct_data(input: &PctInput, resolved: &ResolvedPct, context: &ViewContext<'_>)
    -> Option<BTreeMap<String, JsonValue>>
{
    let report = resolved.view.arithmetic();
    let declaration = input.fingerprint().ok()?;
    let mut evidence = BTreeSet::from([declaration, resolved.view.fingerprint(), resolved.view.mapping().fingerprint(),
        input.spec.admission.witness]);
    let mut legal = Vec::new();
    for (rate_role, stored) in &resolved.legal {
        let selected = &stored.selection;
        evidence.insert(selected.fingerprint());
        evidence.extend(selected.sources().iter().map(|source| source.status_witness()));
        let binding = match rate_role {
            PctRole::PriorFiledRate => input.spec.prior_rate.as_ref()?,
            PctRole::ProposedRate => input.spec.proposed_rate.as_ref()?, _ => return None,
        };
        legal.push(object([
            ("role", text(role(*rate_role))), ("selection_digest", text(selected.fingerprint())),
            ("cut", crate::fuel_inputs::codec::atoms::cut(selected.cut())), ("interval", interval(selected.interval())),
            ("denominator", crate::pct_inputs::codec::liquid_basis(&binding.denominator).ok()?),
            ("segments", JsonValue::Array(selected.segments().iter().map(|segment| Some(object([
                ("interval", interval(segment.interval())), ("legal_fact", legal_view(segment.view())?),
            ]))).collect::<Option<Vec<_>>>()?)),
            ("admissions", JsonValue::Array(selected.sources().iter().map(|source| object([
                ("fact_id", text(source.fact())), ("cell_reg_seq", number(source.admitted_sequence())),
                ("ordinal", number(source.ordinal())), ("available_to_decider", availability(source.available_to_decider())),
                ("status_witness", text(source.status_witness())),
            ])).collect())),
            ("sources", JsonValue::Array(stored.sources.iter().map(legal_source).collect())),
        ]));
    }
    let filing_selections = [
        (PctRole::EarlierFiledCos, &resolved.view.inputs().earlier_filed_cos),
        (PctRole::LaterFiledCos, &resolved.view.inputs().later_filed_cos),
    ].into_iter().map(|(source_role, selected)| object([
        ("role", text(role(source_role))),
        ("selection", selected.as_ref().map_or(JsonValue::Null, |value| filing_selection(value, &mut evidence))),
    ])).collect();
    let filing_inputs = resolved.filings.values().map(|source| object([
        ("fact_id", text(source.fact.id().as_str())), ("fact_digest", text(source.fact.digest())),
        ("filing_id", text(source.fact.filing_id().as_str())), ("filing_act", text(source.fact.filing_act())),
        ("source_sha256", text(source.fact.source_sha256().to_hex())),
        ("issuer_vintage", crate::filing_wire::vintage(source.fact.key().vintage)),
        ("locator", crate::filing_wire::locator(&source.fact.key().cell.locator)),
        ("value", crate::filing_wire::filing_value(source.fact.value())), ("raw_token", text(source.fact.raw_token())),
        ("committed", reference(source.committed)), ("provenance", source.provenance.clone()),
    ])).collect();
    let reasons = report.reasons().iter().map(|reason| {
        let (kind, input) = match reason {
            PctUndecidableReason::MissingInput(role) => ("missing_input", Some(*role)),
            PctUndecidableReason::ZeroDenominator(role) => ("zero_denominator", Some(*role)),
            PctUndecidableReason::ExactThresholdTie => ("exact_threshold_tie", None),
        };
        object([("kind", text(kind)), ("role", input.map_or(JsonValue::Null, |input| text(role(input))))])
    }).collect();
    let unavailable = resolved.view.unavailable().iter().map(|input| {
        let (kind, reason) = match &input.reason {
            PctUnavailableReason::Absent => ("absent", None), PctUnavailableReason::UnknownAccuracy => ("unknown_accuracy", None),
            PctUnavailableReason::ReportedNil(reason) => ("reported_nil", Some(reason)),
            PctUnavailableReason::Withdrawn(reason) => ("withdrawn", Some(reason)),
        };
        object([("role", text(role(input.role))), ("state", text(kind)),
            ("reason", reason.map_or(JsonValue::Null, |reason| text(reason.as_str())))])
    }).collect();
    let disposition = match report.disposition() {
        PctDisposition::BelowThreshold => "below_threshold", PctDisposition::AboveThreshold => "above_threshold",
        PctDisposition::Undecidable => "undecidable",
    };
    let mapping = input.mapping_capture();
    let mut data = BTreeMap::from([
        ("recipe".into(), text("pct")), ("source_evidence_schema".into(), text(crate::pct_compute::SOURCE_SCHEMA)),
        ("engine".into(), text("fpline-regscreen::pct_source::assess_pct")), ("status".into(), text("screen-only")),
        ("company_id".into(), text(&input.spec.movement.carrier)), ("year".into(), number(input.spec.index_year)),
        ("movement_id".into(), text(input.spec.id.as_str())),
        ("movement".into(), crate::pct_inputs::codec::movement(&input.spec.movement).ok()?),
        ("assured".into(), JsonValue::Bool(false)), ("slot_promoted".into(), JsonValue::Bool(false)),
        ("known_answer_qualified".into(), JsonValue::Bool(false)), ("index_applicability".into(), text("not_assessed")),
        ("docket_outcome".into(), text("not_assessed")), ("mapping_authority".into(), text("owner-declared")),
        ("declaration_digest".into(), text(declaration)), ("mapping_digest".into(), text(resolved.view.mapping().fingerprint())),
        ("source_calculation_digest".into(), text(resolved.view.fingerprint())),
        ("function_digest".into(), text(fpline_regscreen::pct::function_digest())),
        ("mapping_capture".into(), object([
            ("source_sha256", text(mapping.raw.source_sha256.to_hex())), ("cas_root", text(mapping.raw.cas_root)),
            ("content_digest", text(mapping.raw.content_digest)), ("committed", reference(mapping.committed)),
        ])),
        ("owner_admission".into(), crate::fuel_inputs::codec::atoms::admission(&input.spec.admission).ok()?),
        ("input_anchor".into(), text(resolved.cut.anchor().as_str())), ("input_anchor_digest".into(), text(resolved.input_anchor_digest)),
        ("cell_fil_seq".into(), number(resolved.cut.sequence())), ("cell_reg_seq".into(), number(resolved.legal_cut.sequence())),
        ("decision_unix_seconds".into(), number(resolved.cut.at().unix_seconds())), ("vintage".into(), text("latest-at-cut")),
        ("reporting_utc_offset_seconds".into(), number(input.spec.reporting_utc_offset_seconds)),
        ("disposition".into(), text(disposition)), ("threshold_pp".into(), number(fpline_regscreen::pct::THRESHOLD_PERCENTAGE_POINTS)),
        ("rate_change_pct_exact".into(), report.rate_change_percent().map_or(JsonValue::Null, ratio)),
        ("cos_change_pct_exact".into(), report.cos_change_percent().map_or(JsonValue::Null, ratio)),
        ("gap_pp_exact".into(), report.gap_percentage_points().map_or(JsonValue::Null, ratio)),
        ("reasons".into(), JsonValue::Array(reasons)), ("unavailable_inputs".into(), JsonValue::Array(unavailable)),
        ("legal_inputs".into(), JsonValue::Array(legal)), ("rate_tokens".into(), JsonValue::Array(resolved.rates.iter().map(token).collect())),
        ("filing_selections".into(), JsonValue::Array(filing_selections)), ("filing_inputs".into(), JsonValue::Array(filing_inputs)),
        ("evidence_refs".into(), JsonValue::Array(resolved.evidence_refs.iter().copied().map(reference).collect())),
        ("evidence_digests".into(), JsonValue::Array(evidence.into_iter().map(text).collect())),
    ]);
    let digest = hash(&json::encode_object(&data).ok()?);
    data.insert("calculation_digest".into(), text(digest));
    data.insert("disclosure_policy_epoch".into(), number(context.policy.epoch()));
    data.insert("disclosure_policy_digest".into(), text(context.policy.digest()));
    Some(data)
}
