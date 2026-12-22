//! Source-bound movement ceilings, exact notices and separate price roles.
use std::collections::{BTreeMap, BTreeSet};
use fpline_claim::{Issuer, LegalKind, LegalPayloadView, LegalView, ViewContext};
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_money::Price;
use fpline_regscreen::multiplier::{AnnualReconstruction, MonthlySet, ObservationStatus};
use fpline_tariff::{CeilingCents, CeilingComparison, DecreaseDisposition, MovementChange};
use fpline_units::Rational;
use crate::ceiling_inputs::{CeilingInput, CeilingRateToken, ResolvedCeiling};
use crate::legal_store::StoredLegalSelection;
use crate::notice_inputs::ResolvedNotice;
use crate::pct_inputs::EtariffRateUnit;
use crate::pct_wire::{availability, interval, jurisdiction, legal_source, locator, reference, retroactivity, status, supported};

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn ratio(value: Rational) -> JsonValue { text(format!("{}/{}", value.numerator(), value.denominator())) }
fn price(value: &Price) -> JsonValue { object([
    ("currency", text(value.ccy().code())), ("mantissa", text(value.mantissa())), ("scale", number(value.scale())),
    ("denominator_kind", text(value.per().kind)), ("basis_id", text(value.per().basis.as_str())),
]) }
fn amount(value: &CeilingCents) -> JsonValue { object([
    ("units", text(value.units())), ("scale", number(fpline_tariff::ceiling::CEILING_SCALE)),
    ("unit", text("USD/bbl")), ("price", price(value.price())),
    ("basis_id", text(value.basis().id().as_str())),
]) }

fn legal_view(value: &LegalView) -> Option<JsonValue> {
    let issuer = match value.issuer() {
        Issuer::Transporter(cid) => object([("kind", text("transporter")), ("company_id", text(cid.as_str()))]),
        Issuer::ContractParties(parties) => object([("kind", text("contract_parties")),
            ("parties", JsonValue::Array(parties.iter().map(|party| text(party.as_str())).collect()))]),
        Issuer::Ferc => object([("kind", text("ferc"))]), _ => return None,
    };
    let kind = match value.kind() {
        LegalKind::TariffRecord => "tariff_record", LegalKind::RateComponent => "rate_component",
        LegalKind::IndexCeiling => "index_ceiling", LegalKind::Notice => "notice",
        LegalKind::Order => "order", LegalKind::ContractTerm => "contract_term", LegalKind::Settlement => "settlement",
        _ => return None,
    };
    let payload = match value.payload() {
        LegalPayloadView::Rate { schedule, component, value, minimum, maximum } => object([
            ("kind", text("rate")), ("schedule", text(schedule.as_str())), ("component", text(component.as_str())),
            ("value", price(value)), ("minimum", minimum.as_ref().map_or(JsonValue::Null, price)),
            ("maximum", maximum.as_ref().map_or(JsonValue::Null, price)),
        ]),
        LegalPayloadView::Clause { locator, text_sha256 } => object([
            ("kind", text("clause")), ("locator", text(locator)), ("text_sha256", text(text_sha256.to_hex())),
        ]),
        _ => return None,
    };
    let witness = value.status_witness().ok()?;
    Some(object([
        ("fact_id", text(value.id())), ("kind", text(kind)), ("issuer", issuer), ("payload", payload),
        ("instrument", object([("identity", text(value.instrument().identity.as_str())),
            ("version", text(value.instrument().version.as_str())), ("locator", text(&value.instrument().locator))])),
        ("status", status(value.status())), ("status_witness", text(witness.receipt)),
        ("status_witness_cut", crate::fuel_inputs::codec::atoms::cut(&witness.cut)),
        ("effective", interval(value.time().effective())), ("act_time", supported(value.act().time())),
        ("publication", availability(value.time().publication_time())),
        ("record_time_unix_seconds", number(value.time().record_time().observed_at().unix_seconds())),
        ("issuer_act", object([("actor", text(value.act().admitted().actor.as_str())),
            ("role", text(value.act().admitted().role.as_str())), ("receipt", text(value.act().admitted().receipt))])),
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
fn selection(stored: &StoredLegalSelection, evidence: &mut BTreeSet<Digest>) -> Option<JsonValue> {
    let selected = &stored.selection;
    evidence.insert(selected.fingerprint());
    evidence.extend(selected.sources().iter().map(|source| source.status_witness()));
    Some(object([
        ("fingerprint", text(selected.fingerprint())), ("cut", crate::fuel_inputs::codec::atoms::cut(selected.cut())),
        ("interval", interval(selected.interval())),
        ("segments", JsonValue::Array(selected.segments().iter().map(|segment| Some(object([
            ("interval", interval(segment.interval())), ("legal_fact", legal_view(segment.view())?),
        ]))).collect::<Option<Vec<_>>>()?)),
        ("admissions", JsonValue::Array(selected.sources().iter().map(|source| object([
            ("fact_id", text(source.fact())), ("cell_reg_seq", number(source.admitted_sequence())),
            ("ordinal", number(source.ordinal())), ("available_to_decider", availability(source.available_to_decider())),
            ("status_witness", text(source.status_witness())),
        ])).collect())),
        ("sources", JsonValue::Array(stored.sources.iter().map(legal_source).collect())),
    ]))
}
fn rate_token(value: &CeilingRateToken) -> JsonValue { object([
    ("role", text(value.role.as_str())), ("fact_id", text(value.fact)),
    ("source_sha256", text(value.source_sha256.to_hex())), ("cas_root", text(value.cas_root)),
    ("content_digest", text(value.content_digest)), ("source_committed", reference(value.source_committed)),
    ("record", object([("company_id", text(&value.record.company_id)), ("tariff_id", text(value.record.tariff_id)),
        ("record_id", text(value.record.record_id)), ("option_code", text(&value.record.option_code)), ("version", text(&value.record.version))])),
    ("record_xml_locator", locator(&value.record_locator)), ("field_xml_locator", locator(&value.field_locator)),
    ("record_content_sha256", text(Digest::from_bytes(value.record_content_sha256))),
    ("decoded_field", text("record_plain_text")), ("token_start", number(value.token_start)),
    ("token_end", number(value.token_end)), ("raw_token", text(&value.token)),
    ("unit", text(match value.unit { EtariffRateUnit::DollarsPerBarrel => "USD/bbl", EtariffRateUnit::CentsPerBarrel => "cents/bbl" })),
]) }
fn annual(value: &AnnualReconstruction) -> JsonValue { object([
    ("year", number(value.year())), ("raw_monthly_mean", ratio(value.raw_monthly_mean())),
    ("applied_annual_value", ratio(value.applied_annual_value())),
    ("mean_minus_published", value.mean_minus_published().map_or(JsonValue::Null, ratio)),
]) }
fn months(value: &MonthlySet) -> JsonValue { object([
    ("fingerprint", text(value.fingerprint())), ("series_id", text(&value.spec().series_id)),
    ("year", number(value.spec().calendar_year)), ("release_vintage", text(&value.spec().release_vintage)),
    ("observations", JsonValue::Array(value.spec().observations.iter().map(|row| object([
        ("year", number(row.period.year())), ("month", number(row.period.month())), ("raw_token", text(&row.raw_token)),
        ("status", text(match row.status { ObservationStatus::Preliminary => "preliminary", ObservationStatus::Final => "final",
            ObservationStatus::Unmarked => "unmarked" })),
        ("source_fingerprint", text(row.source.fingerprint())),
        ("source_sha256", text(Digest::from_bytes(row.source.spec().source_sha256))),
        ("locator", text(&row.source.spec().locator)), ("source_sequence", number(row.source.spec().sequence)),
        ("available_to_decider", availability(row.source.spec().available_to_decider)),
        ("publication", supported(row.source.spec().publication_time)),
    ])).collect())),
]) }
fn notice(value: &ResolvedNotice, evidence: &mut BTreeSet<Digest>) -> Option<JsonValue> {
    let report = &value.view;
    let reconstruction = &value.reconstruction;
    evidence.extend([report.fingerprint, report.reconstruction_fingerprint, report.notice_fingerprint]);
    let terms = value.terms.iter().map(|term| object([
        ("role", text(&term.role)), ("source_sha256", text(term.span.source.to_hex())),
        ("start", number(term.span.start)), ("end", number(term.span.end)), ("text_sha256", text(term.text_sha256.to_hex())),
        ("cas_root", text(term.cas_root)), ("content_digest", text(term.content_digest)), ("committed", reference(term.committed)),
    ])).collect();
    Some(object([
        ("status", text("matched")), ("fingerprint", text(report.fingerprint)),
        ("accession", text(&report.accession)), ("version", text(&report.version)), ("docket", text(&report.docket)),
        ("index_year", number(report.index_year)), ("effective", interval(report.interval)),
        ("selected_fact", text(report.selected_fact)), ("selected_status", status(report.legal_status)),
        ("status_witness", text(report.status_witness)), ("publication", supported(report.publication_time)),
        ("published_millionths", text(report.published_millionths)),
        ("computed_millionths", text(reconstruction.computed_millionths())),
        ("unrounded_exact", ratio(reconstruction.exact_unrounded())),
        ("raw_monthly_unrounded_exact", ratio(reconstruction.raw_monthly_unrounded())),
        ("signed_adjustment", ratio(reconstruction.notice().spec().signed_adjustment)),
        ("reconstruction_digest", text(reconstruction.fingerprint())),
        ("source_cut", crate::fuel_inputs::codec::atoms::cut(&value.source_cut)),
        ("interpretation_cut", crate::fuel_inputs::codec::atoms::cut(&value.cut)),
        ("legal_cut", crate::fuel_inputs::codec::atoms::cut(&value.legal_cut)),
        ("legal_selection", selection(&value.legal, evidence)?),
        ("prior_annual", annual(reconstruction.prior())), ("recent_annual", annual(reconstruction.recent())),
        ("prior_monthly_set", months(reconstruction.prior_monthly_set())),
        ("recent_monthly_set", months(reconstruction.recent_monthly_set())),
        ("terms", JsonValue::Array(terms)),
        ("sources", JsonValue::Array(value.sources.iter().map(|source| object([
            ("source_sha256", text(source.spec.source.to_hex())), ("vintage", text(&source.spec.vintage)),
            ("publication", availability(source.spec.publication)), ("available_to_decider", availability(source.spec.available_to_decider)),
            ("cas_root", text(source.capture.raw.cas_root)), ("content_digest", text(source.capture.raw.content_digest)),
            ("committed", reference(source.capture.committed)), ("endpoint", text(&source.endpoint)),
            ("source_key", text(&source.source_key)),
            ("evidence_refs", JsonValue::Array(source.evidence_refs.iter().copied().map(reference).collect())),
        ])).collect())),
    ]))
}

pub(crate) fn ceiling_data(input: &CeilingInput, resolved: &ResolvedCeiling, context: &ViewContext<'_>)
    -> Option<BTreeMap<String, JsonValue>>
{
    ceiling_screen_data(input, resolved, context, false)
}

pub(crate) fn ceiling_screen_data(input: &CeilingInput, resolved: &ResolvedCeiling, context: &ViewContext<'_>, review: bool)
    -> Option<BTreeMap<String, JsonValue>>
{
    let view = &resolved.view;
    let declaration = input.fingerprint().ok()?;
    let mut evidence = BTreeSet::from([declaration, view.fingerprint, input.spec.admission.witness]);
    let bases = resolved.bases.iter().map(|(id, row)| Some(object([
        ("id", text(id.as_str())), ("handoff", crate::rev_cos_wire::handoff(&row.handoff)?),
        ("instruments", JsonValue::Array(row.legal.iter().map(|(instrument, stored)| Some(object([
            ("instrument", text(instrument.as_str())), ("selection", selection(stored, &mut evidence)?),
        ]))).collect::<Option<Vec<_>>>()?)),
    ]))).collect::<Option<Vec<_>>>()?;
    let legal = resolved.legal.iter().map(|(role, stored)| Some(object([
        ("role", text(role.as_str())), ("selection", selection(stored, &mut evidence)?),
    ]))).collect::<Option<Vec<_>>>()?;
    let notice = match &resolved.notice { Some(value) => notice(value, &mut evidence)?, None => JsonValue::Null };
    let comparison = match view.comparison {
        CeilingComparison::WithinCeiling => "within_ceiling", CeilingComparison::AboveCeiling => "above_ceiling",
        CeilingComparison::RoundingTie => "rounding_tie", CeilingComparison::NotIndexed => "not_indexed",
    };
    let change = match view.change {
        MovementChange::Increase => "increase", MovementChange::Unchanged => "unchanged",
        MovementChange::DecreaseRequired => "decrease_required", MovementChange::DecreaseFiled => "decrease_filed",
        MovementChange::ChangedBasis => "changed_basis", MovementChange::InitialBase => "initial_base",
        MovementChange::Undecidable => "undecidable",
    };
    let decrease = match view.decrease {
        DecreaseDisposition::NotRequired => object([("state", text("not_required"))]),
        DecreaseDisposition::Required { due } => object([("state", text("required")), ("due_unix_seconds", number(due.unix_seconds()))]),
        DecreaseDisposition::Missing { due } => object([("state", text("missing")), ("due_unix_seconds", number(due.unix_seconds()))]),
        DecreaseDisposition::Filed { effective, due, on_time } => object([
            ("state", text("filed")), ("effective_unix_seconds", number(effective.unix_seconds())),
            ("due_unix_seconds", number(due.unix_seconds())), ("on_time", JsonValue::Bool(on_time)),
        ]),
    };
    let rules = fpline_tariff::CeilingRules::v1();
    let calculation = view.calculation.as_ref().map_or(JsonValue::Null, |value| {
        evidence.insert(value.fingerprint());
        object([
            ("fingerprint", text(value.fingerprint())), ("lower", amount(value.lower())), ("upper", amount(value.upper())),
            ("rounding_tie", JsonValue::Bool(value.rounding_tie())),
            ("single", value.single_value().ok().map_or(JsonValue::Null, amount)),
            ("prior_source", object([("reference", text(value.prior().source().reference())),
                ("digest", text(value.prior().source().digest()))])),
            ("notice_source", object([("reference", text(value.multiplier().source().reference())),
                ("digest", text(value.multiplier().source().digest()))])),
            ("notice_millionths", text(value.multiplier().mantissa())),
        ])
    });
    let check = match view.require_ceiling_rules() {
        Ok(()) => object([("state", text("satisfied"))]),
        Err(error) => object([("state", text("not_satisfied")),
            ("refusal_code", error.refusal_code().map_or(JsonValue::Null, number)), ("reason", text(error))]),
    };
    let lane = if resolved.restrictions.label.is_public() { "public".to_owned() }
        else { format!("label.{}", resolved.restrictions.label.digest()) };
    let mut untrusted = resolved.clauses.iter().map(|value| object([
        ("source_ref", text(value.fact)), ("sha256", text(value.text_sha256.to_hex())),
        ("lane", text(&lane)), ("text", text(&value.text)),
    ])).collect::<Vec<_>>();
    if let Some(notice) = &resolved.notice {
        untrusted.extend(notice.terms.iter().map(|term| object([
            ("source_ref", text(format!("{}:{}..{}", term.span.source.to_hex(), term.span.start, term.span.end))),
            ("sha256", text(term.text_sha256.to_hex())), ("lane", text(&lane)), ("text", text(&term.text)),
        ])));
    }
    let mapping = &resolved.mapping_capture;
    let mut data = BTreeMap::from([
        ("recipe".into(), text("ceiling")), ("source_evidence_schema".into(), text(crate::ceiling_compute::SOURCE_SCHEMA)),
        ("engine".into(), text("fpline-tariff::movement::assess_movement_at")), ("status".into(), text("screen-only")),
        ("visibility".into(), text("internal")), ("assured".into(), JsonValue::Bool(false)),
        ("known_answer_qualified".into(), JsonValue::Bool(false)), ("classifier_qualified".into(), JsonValue::Bool(false)),
        ("slot_promoted".into(), JsonValue::Bool(false)), ("docket_outcome".into(), text("not_assessed")),
        ("charge_authority".into(), text("not_assessed")), ("pct_status".into(), text("not_assessed")),
        ("basis_profile".into(), text("m0-owner-declared-known-basis")),
        ("company_id".into(), text(&view.movement.carrier)), ("movement_id".into(), text(input.spec.id.as_str())),
        ("declaration_id".into(), text(input.spec.id.as_str())), ("index_year".into(), number(view.index_year)),
        ("year".into(), number(view.index_year)), ("movement".into(), crate::pct_inputs::codec::movement(&view.movement).ok()?),
        ("basis".into(), text(view.basis.as_str())), ("basis_rows".into(), JsonValue::Array(bases)),
        ("prior_ceiling".into(), view.prior_ceiling.as_ref().map_or(JsonValue::Null, amount)),
        ("prior_filed_rate".into(), view.prior_filed_rate.as_ref().map_or(JsonValue::Null, amount)),
        ("proposed_rate".into(), view.proposed_rate.as_ref().map_or(JsonValue::Null, amount)),
        ("reset_base".into(), view.reset_base.as_ref().map_or(JsonValue::Null, amount)),
        ("grandfathered_floor".into(), view.grandfathered_floor.as_ref().map_or(JsonValue::Null, amount)),
        ("ceiling".into(), calculation), ("comparison".into(), text(comparison)), ("change".into(), text(change)),
        ("decrease".into(), decrease), ("rule_check".into(), check), ("notice".into(), notice),
        ("ceiling_fn".into(), object([("rules_version", text(rules.rules_version())),
            ("rounding_id", text(rules.rounding_id())), ("fn_digest", text(rules.fn_digest()))])),
        ("evaluated_at_unix_seconds".into(), number(view.evaluated_at.unix_seconds())),
        ("reporting_utc_offset_seconds".into(), number(input.spec.reporting_utc_offset_seconds)),
        ("declaration_digest".into(), text(declaration)), ("source_calculation_digest".into(), text(view.fingerprint)),
        ("input_anchor".into(), text(resolved.cut.anchor().as_str())), ("input_anchor_digest".into(), text(resolved.input_anchor_digest)),
        ("interpretation_cut".into(), crate::fuel_inputs::codec::atoms::cut(&resolved.cut)),
        ("legal_cut".into(), crate::fuel_inputs::codec::atoms::cut(&resolved.legal_cut)),
        ("source_cut".into(), crate::fuel_inputs::codec::atoms::cut(&resolved.source_cut)),
        ("cell_fil_seq".into(), number(resolved.cut.sequence())), ("cell_reg_seq".into(), number(resolved.legal_cut.sequence())),
        ("cell_src_seq".into(), number(resolved.source_cut.sequence())), ("vintage".into(), text("latest-at-cut")),
        ("decision_unix_seconds".into(), number(resolved.cut.at().unix_seconds())),
        ("mapping_capture".into(), object([("source_sha256", text(mapping.raw.source_sha256.to_hex())),
            ("cas_root", text(mapping.raw.cas_root)), ("content_digest", text(mapping.raw.content_digest)),
            ("committed", reference(mapping.committed))])),
        ("owner_admission".into(), crate::fuel_inputs::codec::atoms::admission(&input.spec.admission).ok()?),
        ("legal_inputs".into(), JsonValue::Array(legal)),
        ("rate_tokens".into(), JsonValue::Array(resolved.rates.iter().map(rate_token).collect())),
        ("clauses".into(), JsonValue::Array(resolved.clauses.iter().map(crate::rev_cos_wire::clause).collect())),
        ("legal_statuses".into(), JsonValue::Array(view.legal_statuses.iter().map(|row| object([
            ("fact_id", text(row.fact)), ("interval", interval(row.interval)), ("status", status(row.status)),
            ("refund_conditions", JsonValue::Array(row.refund_conditions.iter().map(|id| text(id.as_str())).collect())),
        ])).collect())),
        ("evidence_refs".into(), JsonValue::Array(resolved.evidence_refs.iter().copied().map(reference).collect())),
        ("evidence_digests".into(), JsonValue::Array(evidence.into_iter().map(text).collect())),
        ("untrusted".into(), JsonValue::Array(untrusted)),
    ]);
    if review {
        crate::rev_cos_wire::add_basis_review(&mut data, resolved.bases.iter()
            .map(|(id, row)| (id, &row.handoff)), &resolved.clauses)?;
    }
    let digest = hash(&json::encode_object(&data).ok()?);
    data.insert("calculation_digest".into(), text(digest));
    data.insert("disclosure_policy_epoch".into(), number(context.policy.epoch()));
    data.insert("disclosure_policy_digest".into(), text(context.policy.digest()));
    Some(data)
}
