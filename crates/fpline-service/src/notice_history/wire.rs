//! Complete deterministic comparison output, with source text kept untrusted.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::ViewContext;
use fpline_core::hash::hash;
use fpline_envelope::{JsonValue, json};
use fpline_ledger::Anchor;

use crate::fuel_inputs::codec::atoms::{number, object, text};
use crate::harvest_store::VerifiedSourceInput;
use crate::notice_history_capture::NoticeHistoryKnownAnswer;
use crate::notice_known_answer::NoticeKnownAnswerResolved;

use super::{Comparison, manifest::{CASE_COUNT, Case, SCHEMA}};

fn path<'a>(value: &'a JsonValue, keys: &[&str]) -> Option<&'a JsonValue> {
    keys.iter().try_fold(value, |value, key| value.get(key))
}

fn checks(case: &Case, observed: &JsonValue, mappings: &[(&str, &[&str])]) -> BTreeMap<String, JsonValue> {
    mappings.iter().map(|(expected, observed_path)| {
        let matches = case.expected.get(expected).is_some_and(|value| path(observed, observed_path) == Some(value));
        ((*expected).into(), JsonValue::Bool(matches))
    }).collect()
}

fn all(values: &BTreeMap<String, JsonValue>) -> bool {
    values.values().all(|value| *value == JsonValue::Bool(true))
}

pub(super) fn encode(input: &NoticeHistoryKnownAnswer, verified: &VerifiedSourceInput,
    anchor: &Anchor, context: &ViewContext<'_>, results: &[(&Case, NoticeKnownAnswerResolved)])
    -> Option<Comparison> {
    if results.len() != CASE_COUNT { return None; }
    let mut cases = Vec::with_capacity(CASE_COUNT);
    let mut untrusted = BTreeMap::new();
    let mut versions = BTreeSet::new();
    let (mut resolved_count, mut identity_count, mut matched_count) = (0usize, 0usize, 0usize);
    for (case, result) in results {
        let JsonValue::Array(rows) = result.data.get("cases")? else { return None; };
        if rows.len() != 1 { return None; }
        let observed = &rows[0];
        let resolved = observed.get("notice_basis").is_some();
        resolved_count += usize::from(resolved);
        let identity = checks(case, observed, &[
            ("index_year", &["index_year"]), ("declaration_id", &["id"]),
            ("declaration_fingerprint", &["declaration_digest"]), ("selected_fact", &["selected_fact"]),
            ("accession", &["accession"]), ("version", &["version"]),
            ("notice_sha256", &["notice_source_sha256"]),
            ("prior_monthly_sha256", &["monthly_sets", "prior", "source", "sha256"]),
            ("recent_monthly_sha256", &["monthly_sets", "recent", "source", "sha256"]),
            ("prior_release_vintage", &["monthly_sets", "prior", "release_vintage"]),
            ("recent_release_vintage", &["monthly_sets", "recent", "release_vintage"]),
        ]);
        let basis = checks(case, observed, &[
            ("series_id", &["notice_basis", "series_id"]),
            ("annual_precision", &["notice_basis", "annual_precision", "kind"]),
            ("decimal_places", &["notice_basis", "annual_precision", "decimal_places"]),
            ("prior_annual_exact", &["prior_annual", "applied_annual_value_exact"]),
            ("recent_annual_exact", &["recent_annual", "applied_annual_value_exact"]),
            ("signed_adjustment_exact", &["notice_basis", "signed_adjustment_exact"]),
            ("effective_interval", &["effective_interval"]),
        ]);
        let expected_multiplier = case.expected.get("expected_millionths")?.as_str()?;
        let expected_number = JsonValue::Number(expected_multiplier.into());
        let computed_matches = observed.get("computed_millionths") == Some(&expected_number);
        let published_matches = observed.get("published_millionths") == Some(&expected_number);
        let identity_matches = all(&identity);
        identity_count += usize::from(identity_matches);
        let conforms = result.conforms && identity_matches && all(&basis) && computed_matches && published_matches;
        matched_count += usize::from(conforms);
        if resolved {
            versions.insert((case.year, observed.get("selected_fact")?.as_str()?.to_owned(),
                observed.get("accession")?.as_str()?.to_owned(), observed.get("version")?.as_str()?.to_owned()));
        }
        let JsonValue::Array(terms) = result.data.get("untrusted")? else { return None; };
        for term in terms { untrusted.insert(json::encode(term).ok()?, term.clone()); }
        cases.push(object([
            ("index_year", number(case.year)), ("regime", text(case.regime.as_str())),
            ("state", text(if conforms { "matched" } else if resolved { "mismatch" } else { "incomplete" })),
            ("conforms", JsonValue::Bool(conforms)), ("identity_conforms", JsonValue::Bool(identity_matches)),
            ("basis_conforms", JsonValue::Bool(all(&basis))),
            ("computed_conforms", JsonValue::Bool(computed_matches)),
            ("published_conforms", JsonValue::Bool(published_matches)),
            ("identity_checks", JsonValue::Object(identity)), ("basis_checks", JsonValue::Object(basis)),
            ("expected", case.expected.clone()), ("observed", observed.clone()),
        ]));
    }
    let conforms = matched_count == CASE_COUNT && versions.len() == CASE_COUNT;
    let mut code = Vec::new();
    for source in [include_bytes!("../notice_history.rs").as_slice(),
        include_bytes!("manifest.rs").as_slice(), include_bytes!("resolve.rs").as_slice(),
        include_bytes!("wire.rs").as_slice(), include_bytes!("../notice_known_answer.rs").as_slice(),
        include_bytes!("../notice_known_answer_wire.rs").as_slice()] {
        code.extend_from_slice(hash(source).as_bytes());
    }
    let mut data = BTreeMap::from([
        ("ka_id".into(), text("KA-RB-02")), ("comparison_scope".into(), text("historical_notice_multipliers")),
        ("status".into(), text("screen-only")), ("visibility".into(), text("internal")),
        ("conforms".into(), JsonValue::Bool(conforms)),
        ("known_answer_qualified".into(), JsonValue::Bool(false)),
        ("multiplier_stage_qualified".into(), JsonValue::Bool(false)),
        ("movement_stage_qualified".into(), JsonValue::Bool(false)),
        ("full_historical_suite_verified".into(), JsonValue::Bool(false)),
        ("full_multiplier_roster_complete".into(), JsonValue::Bool(identity_count == CASE_COUNT && versions.len() == CASE_COUNT)),
        ("required_multiplier_versions".into(), number(CASE_COUNT)),
        ("expected_case_count".into(), number(CASE_COUNT)), ("resolved_case_count".into(), number(resolved_count)),
        ("identity_matched_case_count".into(), number(identity_count)), ("matched_case_count".into(), number(matched_count)),
        ("distinct_selected_version_count".into(), number(versions.len())),
        ("manifest_sha256".into(), text(input.manifest.raw.source_sha256.to_hex())),
        ("manifest".into(), object([
            ("schema", text(SCHEMA)), ("cas_root", text(input.manifest.raw.cas_root)),
            ("content_digest", text(input.manifest.raw.content_digest)),
            ("committed", crate::pct_wire::reference(input.manifest.committed)),
            ("source_key", text(&verified.source_key)),
            ("evidence_refs", JsonValue::Array(verified.refs.iter().copied().map(crate::pct_wire::reference).collect())),
        ])),
        ("input_anchor".into(), text(&anchor.anchor_id)), ("input_anchor_digest".into(), text(anchor.digest())),
        ("qualification_boundary".into(), text("All fourteen independent roster members are replayed at their actual retained capture cuts under current source rights. Historical publication dates do not imply earlier operational availability. Candidate, gate-log and same-cut movement evidence remain separately required.")),
        ("movement_comparison".into(), object([("state", text("not_compared")), ("conforms", JsonValue::Bool(false))])),
        ("cases".into(), JsonValue::Array(cases)),
        ("untrusted".into(), JsonValue::Array(untrusted.into_values().collect())),
        ("engine".into(), text("fpline-service::notice_history")), ("function_digest".into(), text(hash(&code))),
    ]);
    data.insert("calculation_digest".into(), text(hash(&json::encode_object(&data).ok()?)));
    data.insert("disclosure_policy_epoch".into(), number(context.policy.epoch()));
    data.insert("disclosure_policy_digest".into(), text(context.policy.digest()));
    Some(Comparison { conforms, data })
}
