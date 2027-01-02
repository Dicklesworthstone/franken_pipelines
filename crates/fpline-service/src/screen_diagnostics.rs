//! Boundaries between caller arithmetic and retained source screens.
//!
//! A successful calculation does not admit a filing source, identify its
//! reporting period, or prove that its inputs existed at a ledger anchor.

use std::collections::BTreeMap;

use fpline_envelope::JsonValue;
#[cfg(feature = "m0")]
use fpline_envelope::ExitCode;

/// Only these canonical recipes can currently reconstruct an archive under
/// the reader's complete current source and artifact permissions.
#[cfg(any(feature = "m0", test))]
pub(super) fn has_source_archive(recipe: &str) -> bool {
    matches!(recipe,
        "ror_interval" | "cross_schedule_fuel" | "keystone" | "pct" | "rev_cos" | "ceiling")
}

/// The other canonical recipes that `ratebase.screen` computes for a company
/// and year. They cannot be registered, but they are not unknown names.
#[cfg(any(feature = "m0", test))]
pub(super) fn is_compute_only(recipe: &str) -> bool {
    matches!(recipe,
        "kahn" | "census" | "page700" | "page700_restated" | "page520" | "cos_cohort" | "rm26_6"
            | "boundary_coverage" | "ecollection_feed" | "multiplier_notice" | "workpaper_kahn"
            | "lineage_kahn" | "tariff_pct" | "forecast_score" | "rm26_report"
            | "crosswalk_candidates" | "crosswalk_em" | "staff_roe_replay")
}

#[cfg(feature = "m0")]
pub(super) fn census_has_source_selectors(args: &BTreeMap<String, JsonValue>) -> bool {
    ["as_of", "allow_older_cut", "oracle", "limit", "row_offset", "company_id",
        "year", "index_year", "vintage", "expect_anchor"]
        .iter().any(|key| args.contains_key(*key))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ArchiveRoute {
    Source,
    LegacyDiagnostic,
    Unavailable,
}

pub(super) fn archive_route(data: &BTreeMap<String, JsonValue>) -> ArchiveRoute {
    let recipe = data.get("recipe").and_then(JsonValue::as_str);
    if recipe == Some("census") {
        return if data.get("input_source").and_then(JsonValue::as_str) == Some("caller_supplied") {
            ArchiveRoute::LegacyDiagnostic
        } else {
            // Installed census panels contain revocable source material. The
            // originator-only compatibility path cannot reauthorize that data.
            ArchiveRoute::Unavailable
        };
    }
    if matches!(recipe, Some("ror_interval" | "cross_schedule_fuel" | "keystone"))
        || matches!((recipe, data.get("source_evidence_schema").and_then(JsonValue::as_str)),
            (Some("pct"), Some("fpline.pct-source/1"))
                | (Some("rev_cos"), Some("fpline.rev-cos-source/1"))
                | (Some("ceiling"), Some("fpline.ceiling-source/1")))
    {
        ArchiveRoute::Source
    } else {
        ArchiveRoute::LegacyDiagnostic
    }
}

#[cfg(feature = "m0")]
#[derive(Debug)]
pub(super) struct KahnDiagnostic {
    pub(super) data: BTreeMap<String, JsonValue>,
    pub(super) human: String,
}

#[cfg(feature = "m0")]
#[derive(Debug)]
pub(super) struct DiagnosticError {
    pub(super) code: u16,
    pub(super) title: &'static str,
    pub(super) message: String,
    pub(super) exit: ExitCode,
}

#[cfg(feature = "m0")]
impl DiagnosticError {
    fn usage(title: &'static str, message: impl Into<String>) -> Self {
        Self { code: 201, title, message: message.into(), exit: ExitCode::Usage }
    }

    fn domain(title: &'static str, message: impl Into<String>) -> Self {
        Self { code: 101, title, message: message.into(), exit: ExitCode::DomainLaw }
    }
}

/// Run the real shared Kahn kernel on explicitly supplied operands. Source
/// selectors are refused instead of silently pretending to honor them.
#[cfg(feature = "m0")]
pub(super) fn compute_kahn(
    args: &BTreeMap<String, JsonValue>,
) -> Result<KahnDiagnostic, DiagnosticError> {
    use fpline_ratebase::kahn::{KahnInput, KahnRow, QuantileConvention};

    if args.keys().any(|key| !matches!(key.as_str(),
        "rows" | "ppi_base" | "ppi_end" | "recipe" | "draft_note" | "record_screen"))
    {
        return Err(DiagnosticError::usage("UnsupportedDiagnosticSelector",
            "Caller-supplied Kahn arithmetic accepts only rows and PPI operands, not source, company, year, anchor or oracle selectors."));
    }
    if args.get("recipe").is_some_and(|value| value.as_str() != Some("kahn")) {
        return Err(DiagnosticError::usage("InvalidRecipe", "Kahn arithmetic requires recipe kahn."));
    }
    if args.get("record_screen").is_some_and(|value| !matches!(value, JsonValue::Bool(false))) {
        return Err(DiagnosticError::usage("RecordVerbRequired",
            "Caller-supplied Kahn arithmetic cannot register a source screen."));
    }
    let ppi_base = args.get("ppi_base").ok_or_else(||
        DiagnosticError::usage("MissingPpiBase", "ratebase kahn requires ppi_base."))?;
    let ppi_end = args.get("ppi_end").ok_or_else(||
        DiagnosticError::usage("MissingPpiEnd", "ratebase kahn requires ppi_end."))?;
    let Some(JsonValue::Array(raw_rows)) = args.get("rows") else {
        return Err(DiagnosticError::usage("MissingRows", "ratebase kahn requires rows array."));
    };
    let rational = |value: &JsonValue, label: &str| {
        value.as_str().ok_or_else(|| format!("{label} must be an integer or 'num/den' string"))
            .and_then(super::parse_rational_str)
    };
    let ppi_base = rational(ppi_base, "ppi_base")
        .map_err(|message| DiagnosticError::usage("InvalidPpi", message))?;
    let ppi_end = rational(ppi_end, "ppi_end")
        .map_err(|message| DiagnosticError::usage("InvalidPpi", message))?;

    let mut rows = Vec::with_capacity(raw_rows.len());
    for item in raw_rows {
        let cid = item.get("cid").and_then(JsonValue::as_str).ok_or_else(||
            DiagnosticError::usage("InvalidRow", "row missing cid"))?;
        let operand = |field: &str| {
            item.get(field).ok_or_else(|| format!("row missing {field}"))
                .and_then(|value| rational(value, field))
                .map_err(|message| DiagnosticError::usage("InvalidRow", message))
        };
        let row = KahnRow::new(cid, operand("base_cost")?, operand("end_cost")?,
            operand("base_barrel_miles")?, operand("end_barrel_miles")?)
            .map_err(|error| DiagnosticError::domain("InvalidKahnRow", error.to_string()))?;
        rows.push(row);
    }
    let input = KahnInput::new(rows, ppi_base, ppi_end, QuantileConvention::Type7)
        .map_err(|error| DiagnosticError::domain("InvalidKahnInput", error.to_string()))?;
    let receipt = fpline_ratebase::kahn::compute_kahn(&input)
        .map_err(|error| DiagnosticError::domain("KahnComputeFailed", error.to_string()))?;

    let data = BTreeMap::from([
        ("recipe".into(), JsonValue::string("kahn")),
        ("engine".into(), JsonValue::string("fpline-ratebase::kahn")),
        ("input_source".into(), JsonValue::string("caller_supplied")),
        ("independent_comparison".into(), JsonValue::Bool(false)),
        ("eligible_count".into(), JsonValue::unsigned(receipt.eligible_count() as u64)),
        ("retained_count".into(), JsonValue::unsigned(receipt.retained_count() as u64)),
        ("differential_pp".into(), JsonValue::string(format!("{:.12}", receipt.differential_pp().get()))),
        ("input_digest".into(), JsonValue::string(receipt.input_digest().to_hex())),
        ("function_digest".into(), JsonValue::string(receipt.function_digest().to_hex())),
        ("receipt_digest".into(), JsonValue::string(receipt.digest().to_hex())),
    ]);
    Ok(KahnDiagnostic {
        data,
        human: format!("caller-supplied kahn diagnostic: {}/{} retained, differential_pp={:.6}",
            receipt.retained_count(), receipt.eligible_count(), receipt.differential_pp().get()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(recipe: &str) -> BTreeMap<String, JsonValue> {
        BTreeMap::from([("recipe".into(), JsonValue::string(recipe))])
    }

    #[test]
    fn registration_requires_an_implemented_current_rights_archive() {
        for recipe in ["ror_interval", "cross_schedule_fuel", "keystone", "pct", "rev_cos", "ceiling"] {
            assert!(has_source_archive(recipe) && !is_compute_only(recipe), "{recipe}");
        }
        for recipe in ["kahn", "census", "rm26_6"] {
            assert!(!has_source_archive(recipe) && is_compute_only(recipe), "{recipe}");
        }
        assert!(!has_source_archive("unknown") && !is_compute_only("unknown"));
    }

    #[test]
    fn source_census_cannot_fall_back_to_originator_only_replay() {
        let mut data = metadata("census");
        assert_eq!(archive_route(&data), ArchiveRoute::Unavailable);
        data.insert("input_source".into(), JsonValue::string("retained_capture"));
        assert_eq!(archive_route(&data), ArchiveRoute::Unavailable);
        data.insert("input_source".into(), JsonValue::string("caller_supplied"));
        assert_eq!(archive_route(&data), ArchiveRoute::LegacyDiagnostic);
        // Kahn records written before the diagnostic label are still raw
        // arithmetic; they remain readable only through the originator wall.
        assert_eq!(archive_route(&metadata("kahn")), ArchiveRoute::LegacyDiagnostic);
    }

    #[test]
    fn supported_source_screens_still_select_their_guarded_replay() {
        for recipe in ["ror_interval", "cross_schedule_fuel", "keystone"] {
            assert_eq!(archive_route(&metadata(recipe)), ArchiveRoute::Source);
        }
        for (recipe, schema) in [
            ("pct", "fpline.pct-source/1"),
            ("rev_cos", "fpline.rev-cos-source/1"),
            ("ceiling", "fpline.ceiling-source/1"),
        ] {
            let mut data = metadata(recipe);
            assert_eq!(archive_route(&data), ArchiveRoute::LegacyDiagnostic);
            data.insert("source_evidence_schema".into(), JsonValue::string(schema));
            assert_eq!(archive_route(&data), ArchiveRoute::Source);
        }
    }

    #[cfg(feature = "m0")]
    #[test]
    fn raw_census_cannot_claim_an_ignored_source_cut_or_scope() {
        let mut input = BTreeMap::from([
            ("filings".into(), JsonValue::Array(vec![])),
            ("cut_unix_secs".into(), JsonValue::unsigned(1_751_328_000)),
        ]);
        assert!(!census_has_source_selectors(&input));
        for field in ["as_of", "company_id", "year", "vintage", "expect_anchor"] {
            input.insert(field.into(), JsonValue::Null);
            assert!(census_has_source_selectors(&input), "{field}");
            input.remove(field);
        }
    }

    #[cfg(feature = "m0")]
    mod kahn {
        use super::*;

        fn args() -> BTreeMap<String, JsonValue> {
            let rows = (1..=10).map(|number| JsonValue::Object(BTreeMap::from([
                ("cid".into(), JsonValue::string(format!("C{number:06}"))),
                ("base_cost".into(), JsonValue::string("100")),
                ("end_cost".into(), JsonValue::string("100")),
                ("base_barrel_miles".into(), JsonValue::string("1000")),
                ("end_barrel_miles".into(), JsonValue::string("1000")),
            ]))).collect();
            BTreeMap::from([
                ("rows".into(), JsonValue::Array(rows)),
                ("ppi_base".into(), JsonValue::string("100")),
                ("ppi_end".into(), JsonValue::string("100")),
            ])
        }

        #[test]
        fn real_kernel_keeps_zero_growth_arithmetic_without_source_authority() {
            let result = compute_kahn(&args()).unwrap();
            assert!(matches!(result.data.get("eligible_count"), Some(JsonValue::Number(n)) if n == "10"));
            assert!(matches!(result.data.get("retained_count"), Some(JsonValue::Number(n)) if n == "10"));
            assert_eq!(result.data.get("differential_pp").and_then(JsonValue::as_str), Some("0.000000000000"));
            assert_eq!(result.data.get("input_source").and_then(JsonValue::as_str), Some("caller_supplied"));
            assert!(matches!(result.data.get("independent_comparison"), Some(JsonValue::Bool(false))));
            for field in ["input_anchor", "cut_anchor_id", "company_id", "report_year", "source_evidence_schema"] {
                assert!(!result.data.contains_key(field), "diagnostic supplied authority field {field}");
            }
            assert_eq!(archive_route(&result.data), ArchiveRoute::LegacyDiagnostic);
        }

        #[test]
        fn real_kernel_preserves_permutation_invariant_receipts() {
            let mut input = args();
            let first = compute_kahn(&input).unwrap();
            let Some(JsonValue::Array(rows)) = input.get_mut("rows") else { panic!("fixture rows"); };
            rows.reverse();
            let reordered = compute_kahn(&input).unwrap();
            for field in ["input_digest", "receipt_digest", "differential_pp"] {
                assert_eq!(first.data.get(field).and_then(JsonValue::as_str),
                    reordered.data.get(field).and_then(JsonValue::as_str), "{field}");
            }
        }

        #[test]
        fn source_and_scope_selectors_are_not_silently_ignored() {
            for field in ["as_of", "allow_older_cut", "oracle", "vintage", "company_id", "year",
                "index_year", "expect_anchor", "source_evidence_schema", "filing_inputs"]
            {
                let mut input = args();
                input.insert(field.into(), JsonValue::Null);
                let error = compute_kahn(&input).unwrap_err();
                assert_eq!(error.code, 201, "{field}");
                assert_eq!(error.title, "UnsupportedDiagnosticSelector", "{field}");
                assert_eq!(error.exit, ExitCode::Usage);
            }
        }

        #[test]
        fn malformed_and_duplicate_rows_still_refuse_real_arithmetic() {
            let mut input = args();
            input.insert("ppi_base".into(), JsonValue::string("1/0"));
            assert_eq!(compute_kahn(&input).unwrap_err().title, "InvalidPpi");

            let mut input = args();
            let Some(JsonValue::Array(rows)) = input.get_mut("rows") else { panic!("fixture rows"); };
            rows.push(rows[0].clone());
            let error = compute_kahn(&input).unwrap_err();
            assert!(matches!(error.title, "InvalidKahnInput" | "KahnComputeFailed"));
            assert_eq!(error.code, 101);
            assert_eq!(error.exit, ExitCode::DomainLaw);
        }
    }
}
