//! Exact reported revenue/COS, evidenced coverage and original source citations.
mod basis_coverage;

pub(crate) use basis_coverage::basis_coverage_data;
use std::collections::{BTreeMap, BTreeSet};
use fpline_claim::{FilingRespondent, Issuer, LegalKind, LegalPayloadView, LegalView, ViewContext};
use fpline_core::{Digest, hash::hash, rate_basis::{RateBasisAuthorityStatus, RateBasisDisposition,
    RateBasisHandoff, RateBasisSourceDigest, RateBasisUnresolvedReason}};
use fpline_envelope::{JsonValue, json};
use fpline_money::Money;
use fpline_regscreen::rev_cos::{RevenueBasisApplication, RevenueCosState, RevenueCoverage,
    RevenueCoverageUnavailable, RevenueRatio, RevenueUnavailable};
use fpline_units::Rational;
use crate::pct_wire::{availability, filing_selection, interval, jurisdiction, legal_source,
    locator, reference, retroactivity, status, supported};
use crate::rev_cos_inputs::{RevCosClause, RevCosInput, ResolvedRevCos, REV_COS_BASIS_PROFILE};

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn ratio(value: Rational) -> JsonValue { text(format!("{}/{}", value.numerator(), value.denominator())) }
fn money(value: Money) -> JsonValue { object([
    ("currency", text(value.ccy().code())), ("minor", text(value.minor())),
]) }
fn unavailable(value: &RevenueUnavailable) -> JsonValue {
    let (kind, detail) = match value {
        RevenueUnavailable::Absent => ("absent", None), RevenueUnavailable::UnknownAccuracy => ("unknown_accuracy", None),
        RevenueUnavailable::ReportedNil(reason) => ("reported_nil", Some(reason)),
        RevenueUnavailable::Withdrawn(reason) => ("withdrawn", Some(reason)),
    };
    object([("state", text(kind)), ("reason", detail.map_or(JsonValue::Null, |value| text(value.as_str())))])
}
fn disposition(value: &RateBasisDisposition) -> JsonValue { match value {
    RateBasisDisposition::Supported(kind) => object([("state", text("supported")), ("kind", text(kind.as_str()))]),
    RateBasisDisposition::Unresolved { reason, detail } => object([
        ("state", text("unresolved")), ("reason", text(match reason {
            RateBasisUnresolvedReason::Missing => "missing", RateBasisUnresolvedReason::Unavailable => "unavailable",
            RateBasisUnresolvedReason::Unrecognized => "unrecognized",
        })), ("detail", text(detail)),
    ]),
    RateBasisDisposition::Conflicted { reason } => object([("state", text("conflicted")), ("reason", text(reason))]),
} }
struct Reviewed<'a> {
    id: &'a fpline_claim::ScopeId,
    selected: &'a RateBasisHandoff,
    review: fpline_tariff::rate_basis::Classification,
}

/// Both the cohort and the individual review use the same disclosed clauses
/// and independent classifier. Do not infer a method from an owner's label.
fn reviewed<'a>(
    bindings: impl Iterator<Item = (&'a fpline_claim::ScopeId, &'a RateBasisHandoff)>,
    clauses: &[RevCosClause],
) -> Option<Vec<Reviewed<'a>>> {
    use fpline_tariff::rate_basis::{BasisClause, classify};

    let mut by_row = BTreeMap::<_, Vec<_>>::new();
    for clause in clauses {
        by_row.entry(clause.row.clone()).or_default().push(
            BasisClause::decoded(&clause.clause, clause.source_sha256, &clause.text,
                clause.text_start, clause.text_end, clause.text_sha256).for_fact(clause.fact)
        );
    }
    let mut reviews = Vec::new();
    for (id, selected) in bindings {
        let excerpts = by_row.remove(id).unwrap_or_default();
        let review = classify(selected, &excerpts).ok()?;
        reviews.push(Reviewed { id, selected, review });
    }
    by_row.is_empty().then_some(reviews)
}

pub(crate) fn add_basis_review<'a>(
    data: &mut BTreeMap<String, JsonValue>,
    bindings: impl Iterator<Item = (&'a fpline_claim::ScopeId, &'a RateBasisHandoff)>,
    clauses: &[RevCosClause],
) -> Option<()> {
    render_reviews(data, &reviewed(bindings, clauses)?)
}

fn render_reviews(data: &mut BTreeMap<String, JsonValue>, rows: &[Reviewed<'_>]) -> Option<()> {
    use fpline_tariff::rate_basis::RULES_VERSION;
    let mut reviews = Vec::with_capacity(rows.len());
    for Reviewed { id, selected, review } in rows {
        let agrees = selected.require_basis().ok().zip(review.handoff.require_basis().ok())
            .map_or(JsonValue::Null, |(owner, inferred)| JsonValue::Bool(owner == inferred));
        let findings = review.findings.iter().zip(review.handoff.evidence()).map(|(finding, evidence)| {
            Some(object([
                ("fact_id", text(evidence.authority.as_ref()?.fact.as_str())),
                ("clause_id", text(finding.clause.as_str())),
                ("text_start", number(finding.text_start)), ("text_end", number(finding.text_end)),
                ("text_sha256", text(finding.text_sha256.to_hex())),
                ("kind", finding.kind.map_or(JsonValue::Null, |kind| text(kind.as_str()))),
                ("recourse_available", finding.recourse_available.map_or(JsonValue::Null, JsonValue::Bool)),
            ]))
        }).collect::<Option<Vec<_>>>()?;
        reviews.push(object([
            ("id", text(id.as_str())), ("owner_fingerprint", text(selected.fingerprint())),
            ("classification_digest", text(review.fingerprint())),
            ("disposition", disposition(review.handoff.disposition())),
            ("agrees_with_owner", agrees), ("findings", JsonValue::Array(findings)),
        ]));
    }
    let source_recipe = data.insert("recipe".into(), text("basis_review"))?;
    data.insert("source_recipe".into(), source_recipe);
    data.insert("basis_rules".into(), text(RULES_VERSION));
    data.insert("basis_reviews".into(), JsonValue::Array(reviews));
    Some(())
}
pub(crate) fn handoff(value: &RateBasisHandoff) -> Option<JsonValue> {
    Some(object([
        ("fingerprint", text(value.fingerprint())),
        ("movement", crate::pct_inputs::codec::movement(value.movement()).ok()?),
        ("disposition", disposition(value.disposition())),
        ("cut", object([("anchor", text(value.cut().anchor.as_str())),
            ("cell_reg_seq", number(value.cut().sequence)), ("at_unix_seconds", number(value.cut().at_unix_seconds))])),
        ("evidence", JsonValue::Array(value.evidence().iter().map(|evidence| object([
            ("original_tag", evidence.original_tag.as_ref().map_or(JsonValue::Null, text)),
            ("source_vintage", text(&evidence.source_vintage)),
            ("native_admission_receipt", text(evidence.receipt.as_str())), ("receipt_digest", text(evidence.receipt_digest)),
            ("source_digest", match evidence.source_digest {
                RateBasisSourceDigest::Sha256(bytes) => object([("algorithm", text("sha256")), ("digest", text(Digest::from_bytes(bytes)))]),
                RateBasisSourceDigest::Blake3(digest) => object([("algorithm", text("blake3")), ("digest", text(digest))]),
            }),
            ("locator", evidence.locator.as_ref().map_or(JsonValue::Null, text)),
            ("authority", evidence.authority.as_ref().map_or(JsonValue::Null, |authority| object([
                ("fact_id", text(authority.fact.as_str())), ("clause_id", text(authority.clause.as_str())),
                ("selected_status", text(match authority.status {
                    RateBasisAuthorityStatus::Proposed => "proposed", RateBasisAuthorityStatus::Filed => "filed",
                    RateBasisAuthorityStatus::Operative => "operative",
                })),
            ]))),
        ])).collect())),
    ]))
}
fn legal_view(value: &LegalView) -> Option<JsonValue> {
    let issuer = match value.issuer() {
        Issuer::Transporter(cid) => object([("kind", text("transporter")), ("company_id", text(cid.as_str()))]),
        Issuer::ContractParties(parties) => object([("kind", text("contract_parties")),
            ("parties", JsonValue::Array(parties.iter().map(|party| text(party.as_str())).collect()))]),
        Issuer::Ferc => object([("kind", text("ferc"))]), _ => return None,
    };
    let LegalPayloadView::Clause { locator, text_sha256 } = value.payload() else { return None; };
    let kind = match value.kind() {
        LegalKind::TariffRecord => "tariff_record", LegalKind::RateComponent => "rate_component",
        LegalKind::ContractTerm => "contract_term", LegalKind::Settlement => "settlement", LegalKind::Order => "order",
        _ => return None,
    };
    let witness = value.status_witness().ok()?;
    Some(object([
        ("fact_id", text(value.id())), ("fact_digest", text(value.id().digest())), ("kind", text(kind)), ("issuer", issuer),
        ("instrument", object([("identity", text(value.instrument().identity.as_str())),
            ("version", text(value.instrument().version.as_str())), ("locator", text(&value.instrument().locator))])),
        ("clause_locator", text(locator)), ("clause_text_sha256", text(text_sha256.to_hex())),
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
pub(crate) fn clause(value: &RevCosClause) -> JsonValue { object([
    ("row_id", text(value.row.as_str())), ("instrument", text(value.instrument.as_str())),
    ("fact_id", text(value.fact)), ("clause_id", text(value.clause.as_str())), ("clause_locator", text(&value.locator)),
    ("source_sha256", text(value.source_sha256.to_hex())), ("cas_root", text(value.cas_root)),
    ("content_digest", text(value.content_digest)), ("source_committed", reference(value.source_committed)),
    ("record", object([("company_id", text(&value.record.company_id)), ("tariff_id", text(value.record.tariff_id)),
        ("record_id", text(value.record.record_id)), ("option_code", text(&value.record.option_code)), ("version", text(&value.record.version))])),
    ("record_xml_locator", locator(&value.record_locator)), ("field_xml_locator", locator(&value.field_locator)),
    ("record_content_sha256", text(Digest::from_bytes(value.record_content_sha256))),
    ("decoded_field", text("record_plain_text")), ("decoded_text_start", number(value.text_start)),
    ("decoded_text_end", number(value.text_end)),
    ("clause_text_sha256", text(value.text_sha256.to_hex())),
]) }
fn coverage(value: &Result<RevenueCoverage, RevenueCoverageUnavailable>) -> JsonValue { match value {
    Ok(value) => object([
        ("state", text("available")), ("total_revenue", money(value.total_revenue)),
        ("confirmed", JsonValue::Array(value.confirmed.iter().map(|(kind, amount)| object([
            ("kind", text(kind.as_str())), ("revenue", money(*amount)), ("share_exact", ratio(value.confirmed_shares[kind])),
        ])).collect())),
        ("conflicted_revenue", money(value.conflicted)), ("conflicted_share_exact", ratio(value.conflicted_share)),
        ("unknown_revenue", money(value.unknown)), ("unknown_share_exact", ratio(value.unknown_share)),
    ]),
    Err(reason) => object([("state", text("unavailable")), ("reason", text(match reason {
        RevenueCoverageUnavailable::RevenueUnavailable => "revenue_unavailable",
        RevenueCoverageUnavailable::NonpositiveRevenue => "nonpositive_revenue",
        RevenueCoverageUnavailable::NoUsableRevenueDeterminants => "no_usable_revenue_determinants",
        RevenueCoverageUnavailable::NegativeRevenueDeterminant => "negative_revenue_determinant",
    }))]),
} }

pub(crate) fn rev_cos_data(input: &RevCosInput, resolved: &ResolvedRevCos, context: &ViewContext<'_>, review: bool)
    -> Option<BTreeMap<String, JsonValue>>
{
    let FilingRespondent::Cid(cid) = &input.spec.respondent else { return None; };
    let report = &resolved.view;
    let declaration = input.fingerprint().ok()?;
    let mut evidence = BTreeSet::from([declaration, report.fingerprint(), report.mapping().fingerprint(), input.spec.admission.witness]);
    let mut legal = Vec::new();
    for (row, instruments) in &resolved.legal {
        for (instrument, stored) in instruments {
            let selected = &stored.selection;
            evidence.insert(selected.fingerprint());
            evidence.extend(selected.sources().iter().map(|source| source.status_witness()));
            legal.push(object([
                ("row_id", text(row.as_str())), ("instrument", text(instrument.as_str())),
                ("selection_digest", text(selected.fingerprint())), ("cut", crate::fuel_inputs::codec::atoms::cut(selected.cut())),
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
            ]));
        }
    }
    let basis = report.basis().iter().map(|row| {
        let binding = report.mapping().spec().basis.iter().find(|binding| binding.id == row.id)?;
        Some(object([
            ("id", text(row.id.as_str())), ("handoff", handoff(&binding.handoff)?),
            ("application", text(match row.application {
                RevenueBasisApplication::IndexedMovementNeedsOwnScreen => "indexed_movement_needs_own_screen",
                RevenueBasisApplication::ExcludedFromIndexRecipe => "excluded_from_index_recipe",
                RevenueBasisApplication::Unresolved => "unresolved", RevenueBasisApplication::Conflicted => "conflicted",
            })),
            ("revenue", row.revenue.map_or(JsonValue::Null, money)),
            ("unavailable", row.unavailable.as_ref().map_or(JsonValue::Null, unavailable)),
        ]))
    }).collect::<Option<Vec<_>>>()?;
    let mut selections = [("revenue", &report.inputs().revenue), ("filed_cos", &report.inputs().filed_cos)]
        .into_iter().map(|(role, value)| object([("role", text(role)), ("row_id", JsonValue::Null),
            ("selection", value.as_ref().map_or(JsonValue::Null, |value| filing_selection(value, &mut evidence)))])).collect::<Vec<_>>();
    selections.extend(report.inputs().basis.iter().map(|row| object([
        ("role", text("movement_revenue")), ("row_id", text(row.id.as_str())),
        ("selection", row.revenue.as_ref().map_or(JsonValue::Null, |value| filing_selection(value, &mut evidence))),
    ])));
    let filings = resolved.filings.values().map(|source| object([
        ("fact_id", text(source.fact.id().as_str())), ("fact_digest", text(source.fact.digest())),
        ("filing_id", text(source.fact.filing_id().as_str())), ("filing_act", text(source.fact.filing_act())),
        ("source_sha256", text(source.fact.source_sha256().to_hex())),
        ("issuer_vintage", crate::filing_wire::vintage(source.fact.key().vintage)),
        ("locator", crate::filing_wire::locator(&source.fact.key().cell.locator)),
        ("value", crate::filing_wire::filing_value(source.fact.value())), ("raw_token", text(source.fact.raw_token())),
        ("committed", reference(source.committed)), ("provenance", source.provenance.clone()),
    ])).collect();
    let (exact, missing) = match report.ratio() {
        RevenueRatio::Exact(value) => (ratio(*value), JsonValue::Null),
        RevenueRatio::Undecidable { revenue, filed_cos, zero_denominator } => (JsonValue::Null, object([
            ("revenue", revenue.as_ref().map_or(JsonValue::Null, unavailable)),
            ("filed_cos", filed_cos.as_ref().map_or(JsonValue::Null, unavailable)),
            ("zero_denominator", JsonValue::Bool(*zero_denominator)),
        ])),
    };
    let state = match report.state() {
        RevenueCosState::ExplainedNonIndexed => "explained", RevenueCosState::ReportOnly => "report_only",
        RevenueCosState::Undecidable => "undecidable",
    };
    // Captured legal prose stays in FMT-ENV-1's untrusted text channel. The
    // immutable fact ID joins each excerpt to the typed clause provenance.
    let lane = if resolved.restrictions.label.is_public() { "public".to_owned() }
        else { format!("label.{}", resolved.restrictions.label.digest()) };
    let untrusted = resolved.clauses.iter().map(|value| object([
        ("source_ref", text(value.fact)), ("sha256", text(value.text_sha256.to_hex())),
        ("lane", text(&lane)), ("text", text(&value.text)),
    ])).collect();
    let mapping = input.mapping_capture();
    let mut data = BTreeMap::from([
        ("untrusted".into(), JsonValue::Array(untrusted)),
        ("recipe".into(), text("rev_cos")), ("source_evidence_schema".into(), text(crate::rev_cos_compute::SOURCE_SCHEMA)),
        ("engine".into(), text("fpline-regscreen::rev_cos::screen")), ("status".into(), text("screen-only")),
        ("company_id".into(), text(cid.as_str())), ("year".into(), number(input.spec.calendar_year)),
        ("declaration_id".into(), text(input.spec.id.as_str())), ("basis_profile".into(), text(REV_COS_BASIS_PROFILE)),
        ("mapping_authority".into(), text("owner-declared")), ("classifier_qualified".into(), JsonValue::Bool(false)),
        ("assured".into(), JsonValue::Bool(false)), ("slot_promoted".into(), JsonValue::Bool(false)),
        ("known_answer_qualified".into(), JsonValue::Bool(false)), ("index_applicability".into(), text("not_assessed")),
        ("docket_outcome".into(), text("not_assessed")), ("visibility".into(), text("internal")),
        ("declaration_digest".into(), text(declaration)), ("mapping_digest".into(), text(report.mapping().fingerprint())),
        ("source_calculation_digest".into(), text(report.fingerprint())),
        ("mapping_capture".into(), object([("source_sha256", text(mapping.raw.source_sha256.to_hex())),
            ("cas_root", text(mapping.raw.cas_root)), ("content_digest", text(mapping.raw.content_digest)),
            ("committed", reference(mapping.committed))])),
        ("owner_admission".into(), crate::fuel_inputs::codec::atoms::admission(&input.spec.admission).ok()?),
        ("input_anchor".into(), text(resolved.cut.anchor().as_str())), ("input_anchor_digest".into(), text(resolved.input_anchor_digest)),
        ("filing_cut".into(), crate::fuel_inputs::codec::atoms::cut(&resolved.cut)),
        ("legal_cut".into(), crate::fuel_inputs::codec::atoms::cut(&resolved.legal_cut)),
        ("cell_fil_seq".into(), number(resolved.cut.sequence())), ("cell_reg_seq".into(), number(resolved.legal_cut.sequence())),
        ("decision_unix_seconds".into(), number(resolved.cut.at().unix_seconds())), ("vintage".into(), text("latest-at-cut")),
        ("reporting_utc_offset_seconds".into(), number(input.spec.reporting_utc_offset_seconds)),
        ("state".into(), text(state)), ("ratio_exact".into(), exact), ("ratio_unavailable".into(), missing),
        ("coverage".into(), coverage(report.coverage())), ("basis_rows".into(), JsonValue::Array(basis)),
        ("legal_inputs".into(), JsonValue::Array(legal)), ("clauses".into(), JsonValue::Array(resolved.clauses.iter().map(clause).collect())),
        ("filing_selections".into(), JsonValue::Array(selections)), ("filing_inputs".into(), JsonValue::Array(filings)),
        ("evidence_refs".into(), JsonValue::Array(resolved.evidence_refs.iter().copied().map(reference).collect())),
        ("evidence_digests".into(), JsonValue::Array(evidence.into_iter().map(text).collect())),
    ]);
    if review {
        let rows = reviewed(report.mapping().spec().basis.iter()
            .map(|row| (&row.id, &row.handoff)), &resolved.clauses)?;
        render_reviews(&mut data, &rows)?;
        basis_coverage::add_carrier_coverage(&mut data, report, &rows)?;
    }
    let digest = hash(&json::encode_object(&data).ok()?);
    data.insert("calculation_digest".into(), text(digest));
    data.insert("disclosure_policy_epoch".into(), number(context.policy.epoch()));
    data.insert("disclosure_policy_digest".into(), text(context.policy.digest()));
    Some(data)
}
