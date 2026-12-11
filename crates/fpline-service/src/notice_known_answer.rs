//! Selected annual notice comparisons for KA-RB-02. This reuses the same
//! captured notice/BLS and retained legal-authority path as movement ceilings.
//! A successful selected comparison does not qualify either complete M0 stage.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{FilingDecisionScope, Projected, ScopeId, ViewContext};
use fpline_envelope::JsonValue;
use fpline_ledger::Anchor;
use fpline_regscreen::{multiplier::MultiplierError, notice_source::NoticeSourceError};
use fpline_units::Registry;

use crate::ServiceNode;
use crate::filing_access::FilingReader;
use crate::fuel_inputs::codec::atoms::{number, object, text};
use crate::notice_inputs::{NoticeInput, NoticeInputError, guard_notice_input, resolve_notice_from_stores};

pub const MAX_KNOWN_NOTICE_CASES: usize = 64;
const MAX_INSTALLED_NOTICES: usize = 1024;

/// Owner-installed declarations have complete source custody already encoded by
/// NoticeInput. One selector may never ambiguously refer to two interpretations.
pub fn validate_notice_known_answers(inputs: &[NoticeInput], readers: &BTreeMap<ScopeId, FilingReader>)
    -> Result<(), &'static str> {
    if inputs.len() > MAX_INSTALLED_NOTICES { return Err("notice configuration exceeds its bounded input roster"); }
    for (index, input) in inputs.iter().enumerate() {
        input.validate().map_err(|_| "invalid captured notice declaration")?;
        if !(2017..=2026).contains(&input.spec.index_year)
            || !readers.values().any(|reader| reader.scope == input.spec.scope) {
            return Err("known-answer notices require a configured reader and a 2017-2026 index year");
        }
        if inputs[..index].iter().any(|previous| previous.spec.scope == input.spec.scope
            && previous.spec.id == input.spec.id && previous.spec.index_year == input.spec.index_year) {
            return Err("ambiguous notice declaration for one reader, selector and index year");
        }
        if inputs.iter().filter(|other| other.spec.scope == input.spec.scope
            && other.spec.index_year == input.spec.index_year).count() > MAX_KNOWN_NOTICE_CASES {
            return Err("one reader's annual notice comparison exceeds its case bound");
        }
    }
    Ok(())
}

pub(crate) struct NoticeKnownAnswerResolved {
    pub(crate) conforms: bool,
    pub(crate) data: BTreeMap<String, JsonValue>,
}

fn multiplier_error(error: &NoticeInputError) -> Option<&MultiplierError> {
    match error {
        NoticeInputError::Multiplier(error) | NoticeInputError::Notice(NoticeSourceError::Multiplier(error)) => Some(error),
        _ => None,
    }
}

/// Called only after every selected declaration passed its current source and
/// legal metadata guards. Keep diagnostics typed; source text is never a reason.
fn failed_case(input: &NoticeInput, error: &NoticeInputError) -> Option<JsonValue> {
    let multiplier = multiplier_error(error);
    let reason = match multiplier {
        Some(MultiplierError::PublishedMismatch { .. }) => "published_multiplier_mismatch",
        Some(MultiplierError::AvailabilityLookahead) => "availability_lookahead",
        Some(MultiplierError::VintageUnspecified) => "vintage_unspecified",
        Some(MultiplierError::SeriesMismatch) => "notice_series_mismatch",
        Some(MultiplierError::MonthlyVintageMismatch) => "monthly_vintage_mismatch",
        Some(MultiplierError::MonthlySetMismatch) => "monthly_set_mismatch",
        Some(MultiplierError::PrecisionUnstated) => "annual_precision_unstated",
        Some(MultiplierError::AdjustmentMismatch) => "signed_adjustment_mismatch",
        Some(MultiplierError::Arithmetic(_)) => "arithmetic_unavailable",
        _ => match error.refusal_code() {
            Some(208) => "availability_lookahead", Some(221) => "vintage_unspecified",
            Some(222) => "legal_status_insufficient", _ => "source_reconstruction_unavailable",
        },
    };
    let mut fields = BTreeMap::from([
        ("id".into(), text(input.spec.id.as_str())), ("index_year".into(), number(input.spec.index_year)),
        ("declaration_digest".into(), text(input.fingerprint().ok()?)),
        ("state".into(), text(if matches!(multiplier, Some(MultiplierError::PublishedMismatch { .. })) { "mismatch" } else { "incomplete" })),
        ("conforms".into(), JsonValue::Bool(false)), ("reason".into(), text(reason)),
        ("refusal_code".into(), error.refusal_code().map_or(JsonValue::Null, number)),
    ]);
    if let Some(MultiplierError::PublishedMismatch { computed_millionths, published_millionths }) = multiplier {
        fields.insert("computed_millionths".into(), number(computed_millionths));
        fields.insert("published_millionths".into(), number(published_millionths));
        fields.insert("residual_millionths".into(), computed_millionths.checked_sub(*published_millionths).map_or(JsonValue::Null, number));
    }
    Some(JsonValue::Object(fields))
}

/// Batch preflight is a noninterference boundary: a hidden final member must
/// suppress earlier members' numbers and failures before any source CAS opens.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve(node: &ServiceNode, inputs: &[&NoticeInput], scope: &FilingDecisionScope,
    anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>, index_year: Option<i32>)
    -> Option<NoticeKnownAnswerResolved> {
    if inputs.is_empty() || inputs.len() > MAX_KNOWN_NOTICE_CASES
        || inputs.iter().any(|input| &input.spec.scope != scope || !(2017..=2026).contains(&input.spec.index_year)
            || index_year.is_some_and(|year| year != input.spec.index_year)) { return None; }
    for input in inputs {
        if !matches!(guard_notice_input(&node.ledger, input, scope, anchor, context), Ok(Projected::Visible(_))) {
            return None;
        }
    }
    let mut ordered = inputs.to_vec();
    ordered.sort_by_key(|input| (input.spec.index_year, input.spec.id.clone()));
    if ordered.windows(2).any(|pair| pair[0].spec.index_year == pair[1].spec.index_year && pair[0].spec.id == pair[1].spec.id) {
        return None;
    }
    let mut cases = Vec::with_capacity(inputs.len());
    let mut untrusted = Vec::new();
    let mut resolved_count = 0usize;
    let mut matched_count = 0usize;
    let mut unique_versions = BTreeSet::new();
    for input in ordered {
        let value = match resolve_notice_from_stores(&node.ledger, &node.cas, input, scope, anchor, registry, context) {
            Ok(Projected::Visible(resolved)) => {
                resolved_count += 1;
                unique_versions.insert((resolved.view.index_year, resolved.view.accession.clone(),
                    resolved.view.version.clone(), resolved.view.selected_fact.clone()));
                let (conforms, value) = crate::notice_known_answer_wire::case(input, &resolved)?;
                matched_count += usize::from(conforms);
                value
            }
            Ok(_) => return None,
            Err(error) => failed_case(input, &error)?,
        };
        let JsonValue::Object(mut fields) = value else { return None; };
        if let Some(terms) = fields.remove("untrusted") {
            let JsonValue::Array(terms) = terms else { return None; };
            untrusted.extend(terms);
        }
        cases.push(JsonValue::Object(fields));
    }
    let conforms = matched_count == inputs.len();
    let data = BTreeMap::from([
        ("ka_id".into(), text("KA-RB-02")), ("comparison_scope".into(), text("selected_notice_multipliers")),
        ("conforms".into(), JsonValue::Bool(conforms)),
        ("known_answer_qualified".into(), JsonValue::Bool(false)),
        ("multiplier_stage_qualified".into(), JsonValue::Bool(false)),
        ("movement_stage_qualified".into(), JsonValue::Bool(false)),
        ("tariff_effectiveness_claim".into(), JsonValue::Bool(false)),
        ("full_multiplier_roster_complete".into(), JsonValue::Bool(false)),
        ("required_multiplier_versions".into(), number(14)),
        ("selected_case_count".into(), number(inputs.len())), ("resolved_case_count".into(), number(resolved_count)),
        ("matched_case_count".into(), number(matched_count)), ("distinct_selected_version_count".into(), number(unique_versions.len())),
        ("index_year".into(), index_year.map_or(JsonValue::Null, number)),
        ("input_anchor".into(), text(&anchor.anchor_id)), ("input_anchor_digest".into(), text(anchor.digest())),
        ("qualification_boundary".into(), text("Selected source-backed multiplier comparisons only. The independent 14-version historical roster, movement/PCT comparator and same-cut stage qualification remain required.")),
        ("movement_comparison".into(), object([("state", text("not_compared")), ("conforms", JsonValue::Bool(false))])),
        ("cases".into(), JsonValue::Array(cases)),
        ("untrusted".into(), JsonValue::Array(untrusted)),
    ]);
    Some(NoticeKnownAnswerResolved { conforms, data })
}
