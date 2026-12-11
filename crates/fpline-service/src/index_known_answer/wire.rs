//! Exact comparison values remain separate from tariff and PCT rule outcomes.
use std::collections::BTreeMap;

use fpline_claim::ViewContext;
use fpline_core::hash::hash;
use fpline_envelope::{JsonValue, json};
use fpline_ledger::Anchor;
use fpline_regscreen::pct::PctDisposition;
use fpline_tariff::{CeilingComparison, MovementChange};

use crate::ceiling_inputs::{CeilingInput, ResolvedCeiling};
use crate::fuel_inputs::codec::atoms::{number, object, text};
use crate::harvest_store::VerifiedSourceInput;
use crate::index_capture::IndexKnownAnswer;
use crate::pct_inputs::{PctInput, ResolvedPct};

use super::Comparison;
use super::oracle::{CeilingValues, Oracle, PctValues, ratio};

fn ceiling_values(resolved: &ResolvedCeiling) -> Option<CeilingValues> {
    let view = &resolved.view;
    let notice = &resolved.notice.as_ref()?.view;
    let calculation = view.calculation.as_ref()?;
    let comparison = match view.comparison {
        CeilingComparison::WithinCeiling => "within_ceiling",
        CeilingComparison::AboveCeiling => "above_ceiling",
        CeilingComparison::RoundingTie => "rounding_tie",
        CeilingComparison::NotIndexed => return None,
    };
    let change = match view.change {
        MovementChange::Increase => "increase", MovementChange::Unchanged => "unchanged",
        MovementChange::DecreaseRequired => "decrease_required", MovementChange::DecreaseFiled => "decrease_filed",
        MovementChange::Undecidable => "undecidable",
        MovementChange::ChangedBasis | MovementChange::InitialBase => return None,
    };
    Some(CeilingValues {
        selected_notice_fact: notice.selected_fact, published_millionths: notice.published_millionths,
        prior_ceiling_units: view.prior_ceiling.as_ref()?.units(),
        prior_filed_rate_units: view.prior_filed_rate.as_ref()?.units(),
        proposed_rate_units: view.proposed_rate.as_ref().map(|value| value.units()),
        ceiling_lower_units: calculation.lower().units(), ceiling_upper_units: calculation.upper().units(),
        comparison, change,
    })
}

fn ceiling_json(value: &CeilingValues) -> JsonValue {
    object([("selected_notice_fact", text(value.selected_notice_fact)),
        ("published_millionths", text(value.published_millionths)),
        ("prior_ceiling_units", text(value.prior_ceiling_units)),
        ("prior_filed_rate_units", text(value.prior_filed_rate_units)),
        ("proposed_rate_units", value.proposed_rate_units.map_or(JsonValue::Null, text)),
        ("ceiling_lower_units", text(value.ceiling_lower_units)),
        ("ceiling_upper_units", text(value.ceiling_upper_units)),
        ("comparison", text(value.comparison)), ("change", text(value.change))])
}

fn pct_values(resolved: &ResolvedPct) -> Option<PctValues> {
    let report = resolved.view.arithmetic();
    let disposition = match report.disposition() {
        PctDisposition::BelowThreshold => "below_threshold",
        PctDisposition::AboveThreshold => "above_threshold", PctDisposition::Undecidable => "undecidable",
    };
    // A sourced exact threshold tie has a value. Missing operands never acquire
    // a synthetic gap or become a conforming subset of the declared cohort.
    Some(PctValues { gap_pp_exact: report.gap_percentage_points()?, disposition })
}

fn pct_json(value: &PctValues) -> JsonValue {
    object([("gap_pp_exact", text(ratio(value.gap_pp_exact))), ("disposition", text(value.disposition))])
}

fn status(count: usize, conforms: bool) -> JsonValue {
    text(if count == 0 { "not_in_declared_cohort" } else if conforms { "matches" } else { "differs" })
}

fn quotes(source: &BTreeMap<String, JsonValue>, output: &mut BTreeMap<Vec<u8>, JsonValue>) -> Option<()> {
    if let Some(value) = source.get("untrusted") {
        let JsonValue::Array(values) = value else { return None; };
        for value in values { output.insert(json::encode(value).ok()?, value.clone()); }
    }
    Some(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn encode(
    input: &IndexKnownAnswer, oracle: &Oracle, verified: &VerifiedSourceInput, anchor: &Anchor,
    ceilings: &[(&CeilingInput, ResolvedCeiling)], pcts: &[(&PctInput, ResolvedPct)],
    context: &ViewContext<'_>,
) -> Option<Comparison> {
    let mut ceiling_rows = Vec::with_capacity(ceilings.len());
    let mut pct_rows = Vec::with_capacity(pcts.len());
    let mut untrusted = BTreeMap::new();
    let (mut notices_match, mut ceilings_match, mut pcts_match) = (true, true, true);
    for (declaration, resolved) in ceilings {
        let expected = oracle.ceilings.get(&declaration.spec.id)?;
        let actual = ceiling_values(resolved)?;
        let notice_matches = actual.selected_notice_fact == expected.values.selected_notice_fact
            && actual.published_millionths == expected.values.published_millionths;
        let prices_match = actual.prior_ceiling_units == expected.values.prior_ceiling_units
            && actual.prior_filed_rate_units == expected.values.prior_filed_rate_units
            && actual.proposed_rate_units == expected.values.proposed_rate_units;
        let ceiling_matches = prices_match && actual.ceiling_lower_units == expected.values.ceiling_lower_units
            && actual.ceiling_upper_units == expected.values.ceiling_upper_units
            && actual.comparison == expected.values.comparison && actual.change == expected.values.change;
        notices_match &= notice_matches;
        ceilings_match &= ceiling_matches;
        let source = crate::ceiling_wire::ceiling_data(declaration, resolved, context)?;
        quotes(&source, &mut untrusted)?;
        ceiling_rows.push(object([
            ("declaration_id", text(declaration.spec.id.as_str())),
            ("declaration_fingerprint", text(expected.declaration_fingerprint)),
            ("conforms", JsonValue::Bool(actual == expected.values)),
            ("notice_conforms", JsonValue::Bool(notice_matches)),
            ("price_roles_conform", JsonValue::Bool(prices_match)),
            ("ceiling_conforms", JsonValue::Bool(ceiling_matches)),
            ("expected", ceiling_json(&expected.values)), ("actual", ceiling_json(&actual)),
            ("source_evidence", JsonValue::Object(source)),
        ]));
    }
    for (declaration, resolved) in pcts {
        let expected = oracle.pcts.get(&declaration.spec.id)?;
        let actual = pct_values(resolved)?;
        let conforms = actual == expected.values;
        pcts_match &= conforms;
        let source = crate::pct_wire::pct_data(declaration, resolved, context)?;
        quotes(&source, &mut untrusted)?;
        pct_rows.push(object([
            ("declaration_id", text(declaration.spec.id.as_str())),
            ("declaration_fingerprint", text(expected.declaration_fingerprint)),
            ("conforms", JsonValue::Bool(conforms)),
            ("expected", pct_json(&expected.values)), ("actual", pct_json(&actual)),
            ("source_evidence", JsonValue::Object(source)),
        ]));
    }
    let conforms = notices_match && ceilings_match && pcts_match;
    let mut code = Vec::new();
    for source in [include_bytes!("../index_known_answer.rs").as_slice(),
        include_bytes!("oracle.rs").as_slice(), include_bytes!("resolve.rs").as_slice(),
        include_bytes!("wire.rs").as_slice()] {
        code.extend_from_slice(hash(source).as_bytes());
    }
    let mut data = BTreeMap::from([
        ("ka_id".into(), text("KA-RB-02")),
        ("comparison_scope".into(), text("declared_annual_cohort")),
        ("index_year".into(), number(input.index_year)),
        ("status".into(), text("screen-only")), ("visibility".into(), text("internal")),
        ("conforms".into(), JsonValue::Bool(conforms)),
        ("known_answer_qualified".into(), JsonValue::Bool(false)),
        ("full_historical_suite_verified".into(), JsonValue::Bool(false)),
        ("assured".into(), JsonValue::Bool(false)), ("slot_promoted".into(), JsonValue::Bool(false)),
        ("charge_authority".into(), text("not_assessed")), ("docket_outcome".into(), text("not_assessed")),
        ("oracle_sha256".into(), text(input.oracle.raw.source_sha256.to_hex())),
        ("oracle".into(), object([
            ("schema", text(super::oracle::SCHEMA)), ("cas_root", text(input.oracle.raw.cas_root)),
            ("content_digest", text(input.oracle.raw.content_digest)),
            ("committed", crate::pct_wire::reference(input.oracle.committed)),
            ("source_key", text(&verified.source_key)), ("endpoint", text(&verified.metadata.endpoint)),
            ("evidence_refs", JsonValue::Array(verified.refs.iter().copied().map(crate::pct_wire::reference).collect())),
        ])),
        ("expected_ceiling_count".into(), number(oracle.ceilings.len())),
        ("resolved_ceiling_count".into(), number(ceilings.len())),
        ("expected_pct_count".into(), number(oracle.pcts.len())),
        ("resolved_pct_count".into(), number(pcts.len())),
        ("component_statuses".into(), object([
            ("multiplier", status(ceilings.len(), notices_match)),
            ("ceiling", status(ceilings.len(), ceilings_match)), ("pct", status(pcts.len(), pcts_match)),
        ])),
        ("price_unit".into(), text("USD/bbl")), ("price_unit_scale".into(), number(4)),
        ("ceiling_comparisons".into(), JsonValue::Array(ceiling_rows)),
        ("pct_comparisons".into(), JsonValue::Array(pct_rows)),
        ("untrusted".into(), JsonValue::Array(untrusted.into_values().collect())),
        ("input_anchor".into(), text(&anchor.anchor_id)), ("input_anchor_digest".into(), text(anchor.digest())),
        ("decision_unix_seconds".into(), number(anchor.record_time.observed_at().unix_seconds())),
        ("engine".into(), text("fpline-service::index_known_answer")), ("function_digest".into(), text(hash(&code))),
    ]);
    data.insert("calculation_digest".into(), text(hash(&json::encode_object(&data).ok()?)));
    data.insert("disclosure_policy_epoch".into(), number(context.policy.epoch()));
    data.insert("disclosure_policy_digest".into(), text(context.policy.digest()));
    Some(Comparison { conforms, data })
}
