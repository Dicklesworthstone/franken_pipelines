//! Candidate retained-versus-used cases beside the original fuel-ledger rows.
//! Full-population denominators do not change with selection or pagination.
use super::*;
use fpline_ratebase::census::CensusKey;
use fpline_ratebase::retention::comparison::{Case, Component, Report, Tally, TariffConsistency};

fn tally(value: &Tally) -> JsonValue {
    object([
        ("filers", count(value.filers)),
        ("complete", count(value.complete)),
        ("covered", count(value.covered)),
        ("accounted", count(value.accounted)),
        // No documentary classification evidence is admitted on this path.
        ("cleaning_hazards", count(0)),
        ("issuer_discrepancies", count(0)),
        ("unsupported", count(value.unsupported)),
        ("unclassified", count(value.unclassified)),
        (
            "pending_classification",
            count(value.pending_classification),
        ),
        ("unresolved_form", count(value.unresolved_form)),
        (
            "filed_comparison_feasible",
            count(value.filed_comparison_feasible),
        ),
    ])
}

fn consistency(value: TariffConsistency) -> JsonValue {
    match value {
        TariffConsistency::NotEvaluated => object([("status", text("not_evaluated"))]),
        TariffConsistency::MissingBasis => object([
            ("status", text("unsupported")),
            ("cause", text("missing_basis")),
            ("identity_withheld", JsonValue::Bool(true)),
        ]),
        TariffConsistency::Unqualified {
            retained_dth,
            difference_dth,
            absolute_difference_dth,
        } => object([
            ("status", text("unqualified")),
            ("cause", text("registered_tolerance_required")),
            ("tariff_retained_dth", ratio(retained_dth)),
            ("difference_dth", ratio(difference_dth)),
            ("absolute_difference_dth", ratio(absolute_difference_dth)),
            ("tolerance_id", JsonValue::Null),
            ("within_tolerance", JsonValue::Null),
        ]),
    }
}

fn case(value: &Case, row: &RetentionRow, evidence: &Supplements) -> JsonValue {
    let filing = &row.filing;
    let tariff = row_tariff_evidence(row, evidence);
    let mut case_key = key(&filing.key);
    if let JsonValue::Object(fields) = &mut case_key {
        fields.insert("component".into(), text(value.component.as_str()));
    }
    let terms = match value.component {
        Component::Combined => vec![
            text("retained_for_fuel"),
            text("fuel_used"),
            text("lauf_32"),
        ],
        Component::Unresolved => vec![],
    };
    object([
        ("key", case_key),
        ("filing_id", text(&filing.filing_id)),
        (
            "published_unix_secs",
            JsonValue::Number(filing.published.unix_seconds().to_string()),
        ),
        ("source_sha256", text(filing.source.to_hex())),
        (
            "locators",
            evidence
                .locators
                .get(&filing.key)
                .cloned()
                .map_or(JsonValue::Null, JsonValue::Object),
        ),
        (
            "reported",
            object([
                ("fuel_used", line(row.filed.fuel_used)),
                ("lauf_32", line(filing.lauf_32)),
                ("retained_for_fuel", line(row.filed.retained_fuel)),
                ("retained_lauf", line(row.filed.retained_lauf)),
                ("receipts_16", line(filing.receipts_16)),
                ("deliveries_30", line(filing.deliveries_30)),
            ]),
        ),
        ("comparison_form", text(value.component.as_str())),
        ("terms_used", JsonValue::Array(terms)),
        ("used_dth", amount(value.used_dth)),
        ("retained_dth", amount(value.retained_dth)),
        ("difference_dth", amount(value.difference_dth)),
        (
            "identity_withheld",
            JsonValue::Bool(value.difference_dth.is_none()),
        ),
        (
            "other_element_reported_difference_dth",
            amount(value.other_element_difference_dth),
        ),
        ("tariff_consistency", consistency(value.tariff_consistency)),
        ("tariff_evidence", tariff),
        (
            "tracker_sources",
            evidence
                .tracker_sources
                .get(&filing.key)
                .cloned()
                .unwrap_or(JsonValue::Null),
        ),
        (
            "disposition",
            object([
                ("class", text(value.disposition.class())),
                ("cause", text(value.disposition.cause())),
            ]),
        ),
    ])
}

/// Render only cases on the requested page; the report itself always came
/// from the complete authorized population before CID/year filtering.
pub(super) fn render<'a>(
    report: &Report,
    ledger: &FuelRetentionLedger,
    evidence: &Supplements,
    keys: impl Iterator<Item = &'a CensusKey>,
) -> JsonValue {
    let cases = keys
        .filter_map(|key| report.cases.get(key).zip(ledger.rows.get(key)))
        .map(|(value, row)| case(value, row, evidence))
        .collect();
    object([
        ("schema", text("fpline.retained-used-candidate/1")),
        ("status", text("screen-only")),
        ("identity_scope", text("filed_retained_vs_used")),
        ("unit", text("Dth")),
        ("known_answer_qualified", JsonValue::Bool(false)),
        ("physical_attribution", JsonValue::Bool(false)),
        ("independent_census", JsonValue::Null),
        ("stage_witness", text("withheld")),
        (
            "classification_complete",
            JsonValue::Bool(report.total.unclassified == 0),
        ),
        ("population", tally(&report.total)),
        (
            "annual_population",
            JsonValue::Array(
                report
                    .years
                    .iter()
                    .map(|(year, value)| {
                        object([
                            ("year", JsonValue::Number(year.to_string())),
                            ("counts", tally(value)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("cases_in_page", JsonValue::Array(cases)),
    ])
}

#[cfg(test)]
mod tests;
