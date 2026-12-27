//! Pure JSON codec for `BD-086` (`KA-RB-GAS` `staff_roe_replay`) requests.

use std::collections::BTreeMap;

use fpline_claim::SourceSha256;
use fpline_core::Digest;
use fpline_formats::json::{Value, parse};
use fpline_units::{Rational, RoundingMode, rational::parse_rational_str};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParsedEvidenceOrigin {
    AuthenticCapturedBd064,
    SyntheticUnitFixture,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParsedUnresolvedReason {
    InputNotDisclosed,
    AppendixTermAmbiguous,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParsedCaseExpectation {
    DisplayedTenthsPp(i64),
    Unresolved(ParsedUnresolvedReason),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParsedReturnMetric {
    EarnedEquityReturn,
    ReturnOnRateBase,
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum ParsedStaffRoeInputs {
    Supported {
        operating_income: Rational,
        tax_and_other_adjustment: Rational,
        rate_base: Rational,
        debt_share: Rational,
        debt_cost: Rational,
        equity_share: Rational,
        dollar_scale_factor: Rational,
        citations: BTreeMap<String, String>,
    },
    Undisclosed {
        missing_terms: Vec<String>,
        reason: ParsedUnresolvedReason,
    },
}

#[derive(Clone, Debug)]
pub struct ParsedC2C3Attribution {
    pub concept_id: String,
    pub balance_sheet_locator: Option<String>,
    pub expected_vintage: String,
    pub actual_vintage: String,
    pub independent_support_sha256: Option<SourceSha256>,
}

#[derive(Clone, Debug)]
pub struct ParsedStaffRoeCase {
    pub case_id: String,
    pub pipeline_name: String,
    pub public_alias: String,
    pub cid: String,
    pub year: i32,
    pub docket: String,
    pub order_locator: String,
    pub order_vintage: String,
    pub appendix_page_row: String,
    pub source_sha256: SourceSha256,
    pub expected: ParsedCaseExpectation,
    pub card_version: u32,
    pub metric: ParsedReturnMetric,
    pub rounding_mode: RoundingMode,
    pub author: String,
    pub reviewer: String,
    pub inputs: ParsedStaffRoeInputs,
    pub c2_c3_attribution: Option<ParsedC2C3Attribution>,
}

#[derive(Clone, Debug)]
pub struct ParsedStaffRoeRequest {
    pub oracle_id: String,
    pub captured_by: String,
    pub reviewer: String,
    pub evidence_origin: ParsedEvidenceOrigin,
    pub frozen_at_unix_secs: i64,
    pub compared_at_unix_secs: i64,
    pub tolerance_id: String,
    pub tolerance_row_digest: Digest,
    pub tolerance_max_tenths_pp: i64,
    pub expected_manifest_digest: Option<Digest>,
    pub expected_bundle_digest: Option<Digest>,
    pub audience_internal: bool,
    pub naming_odr: Option<String>,
    pub note: Option<String>,
    pub cases: Vec<ParsedStaffRoeCase>,
}

fn req_s(obj: &Value, k: &str) -> Result<String, String> {
    obj.get(k)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("missing string `{k}`"))
}

fn opt_s(obj: &Value, k: &str) -> Result<Option<String>, String> {
    match obj.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("`{k}` must be string or null")),
    }
}

fn req_i64(obj: &Value, k: &str) -> Result<i64, String> {
    match obj.get(k) {
        Some(Value::Number(s) | Value::String(s)) => s
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("`{k}` must be i64")),
        _ => Err(format!("missing integer `{k}`")),
    }
}

fn req_rat(obj: &Value, k: &str) -> Result<Rational, String> {
    match obj.get(k) {
        Some(Value::String(s) | Value::Number(s)) => {
            parse_rational_str(s.trim()).map_err(|e| format!("`{k}` invalid rational: {e}"))
        }
        _ => Err(format!("missing rational `{k}`")),
    }
}

fn parse_reason(s: &str) -> Result<ParsedUnresolvedReason, String> {
    match s {
        "input_not_disclosed" => Ok(ParsedUnresolvedReason::InputNotDisclosed),
        "appendix_term_ambiguous" => Ok(ParsedUnresolvedReason::AppendixTermAmbiguous),
        other => Err(format!("unknown unresolved reason `{other}`")),
    }
}

fn parse_rounding(s: &str) -> Result<RoundingMode, String> {
    match s {
        "half_up" => Ok(RoundingMode::HalfUp),
        "half_down" => Ok(RoundingMode::HalfDown),
        "half_even" => Ok(RoundingMode::HalfEven),
        "half_away_from_zero" => Ok(RoundingMode::HalfAwayFromZero),
        "half_toward_zero" => Ok(RoundingMode::HalfTowardZero),
        "toward_zero" => Ok(RoundingMode::TowardZero),
        "away_from_zero" => Ok(RoundingMode::AwayFromZero),
        "floor" => Ok(RoundingMode::Floor),
        "ceiling" => Ok(RoundingMode::Ceiling),
        "exact" => Ok(RoundingMode::Exact),
        other => Err(format!("unknown rounding_mode `{other}`")),
    }
}

fn parse_opt_digest(obj: &Value, k: &str) -> Result<Option<Digest>, String> {
    match opt_s(obj, k)? {
        None => Ok(None),
        Some(hex) => Digest::parse_hex(hex.trim())
            .map(Some)
            .map_err(|_| format!("`{k}` must be 64 lowercase hex chars")),
    }
}

pub fn decode_staff_roe_request_json(raw: &[u8]) -> Result<ParsedStaffRoeRequest, String> {
    let root = parse(raw).map_err(|e| format!("parse staff_roe_replay JSON: {e}"))?;
    let evidence_origin = match opt_s(&root, "evidence_origin")?.as_deref() {
        Some("authentic_captured_bd064") => ParsedEvidenceOrigin::AuthenticCapturedBd064,
        Some("synthetic_unit_fixture") | None => ParsedEvidenceOrigin::SyntheticUnitFixture,
        Some(other) => return Err(format!("unknown evidence_origin `{other}`")),
    };
    let Some(tol @ Value::Object(_)) = root.get("tolerance") else {
        return Err("missing `tolerance` object".into());
    };
    let tol_hex = req_s(tol, "row_digest")?;
    let tolerance_row_digest = Digest::parse_hex(tol_hex.trim())
        .map_err(|_| "tolerance.row_digest must be 64 lowercase hex chars")?;
    let tolerance_max_tenths_pp = match tol.get("max_abs_display_residual_tenths_pp") {
        None | Some(Value::Null) => 0,
        _ => req_i64(tol, "max_abs_display_residual_tenths_pp")?,
    };
    let audience_internal = match opt_s(&root, "audience")?.as_deref() {
        Some("internal") => true,
        Some("public") | None => false,
        Some(other) => return Err(format!("audience must be `internal` or `public`, got `{other}`")),
    };
    let Some(Value::Array(raw_cases)) = root.get("cases") else {
        return Err("staff_roe_replay requires `cases` array".into());
    };
    if raw_cases.len() > 64 {
        return Err("staff_roe_replay `cases` exceeds bound".into());
    }
    let mut cases = Vec::with_capacity(raw_cases.len());
    for item in raw_cases {
        if !matches!(item, Value::Object(_)) {
            return Err("each case entry must be a JSON object".into());
        }
        let year = i32::try_from(req_i64(item, "year")?).map_err(|_| "year out of i32 range")?;
        let source_sha256 = SourceSha256::parse_hex(req_s(item, "source_sha256")?.trim())
            .map_err(|_| "case source_sha256 must be valid non-zero 64-hex sha256")?;
        let expected = if let Some(reason_s) = opt_s(item, "expected_unresolved")? {
            ParsedCaseExpectation::Unresolved(parse_reason(&reason_s)?)
        } else {
            ParsedCaseExpectation::DisplayedTenthsPp(req_i64(item, "expected_display_tenths_pp")?)
        };
        let card_version = u32::try_from(req_i64(item, "card_version").unwrap_or(1))
            .map_err(|_| "card_version out of u32 range")?;
        let metric = match opt_s(item, "metric")?.as_deref() {
            Some("earned_equity_return") | None => ParsedReturnMetric::EarnedEquityReturn,
            Some("return_on_rate_base") => ParsedReturnMetric::ReturnOnRateBase,
            Some(other) => return Err(format!("unknown metric `{other}`")),
        };
        let rounding_mode =
            parse_rounding(opt_s(item, "rounding_mode")?.as_deref().unwrap_or("half_up"))?;
        let Some(inp @ Value::Object(_)) = item.get("inputs") else {
            return Err("case missing `inputs` object".into());
        };
        let inputs = match req_s(inp, "kind")?.as_str() {
            "supported" => {
                let mut citations = BTreeMap::new();
                if let Some(Value::Object(cmap)) = inp.get("citations") {
                    for (k, v) in cmap {
                        let s = v.as_str().ok_or("citation value must be string")?;
                        citations.insert(k.clone(), s.to_owned());
                    }
                }
                ParsedStaffRoeInputs::Supported {
                    operating_income: req_rat(inp, "operating_income")?,
                    tax_and_other_adjustment: match inp.get("tax_and_other_adjustment") {
                        None | Some(Value::Null) => Rational::ZERO,
                        _ => req_rat(inp, "tax_and_other_adjustment")?,
                    },
                    rate_base: req_rat(inp, "rate_base")?,
                    debt_share: req_rat(inp, "debt_share")?,
                    debt_cost: req_rat(inp, "debt_cost")?,
                    equity_share: req_rat(inp, "equity_share")?,
                    dollar_scale_factor: match inp.get("dollar_scale_factor") {
                        None | Some(Value::Null) => Rational::ONE,
                        _ => req_rat(inp, "dollar_scale_factor")?,
                    },
                    citations,
                }
            }
            "undisclosed" => {
                let Some(Value::Array(terms)) = inp.get("missing_terms") else {
                    return Err("undisclosed inputs require `missing_terms` array".into());
                };
                let mut missing_terms = Vec::with_capacity(terms.len());
                for t in terms {
                    let s = t.as_str().ok_or("missing_terms entries must be strings")?;
                    missing_terms.push(s.to_owned());
                }
                let reason = parse_reason(
                    opt_s(inp, "reason")?.as_deref().unwrap_or("input_not_disclosed"),
                )?;
                ParsedStaffRoeInputs::Undisclosed { missing_terms, reason }
            }
            other => return Err(format!("unknown inputs.kind `{other}`")),
        };
        let c2_c3_attribution = match item.get("c2_c3_attribution") {
            None | Some(Value::Null) => None,
            Some(att @ Value::Object(_)) => {
                let independent_support_sha256 = match opt_s(att, "independent_support_sha256")? {
                    None => None,
                    Some(h) => Some(
                        SourceSha256::parse_hex(h.trim())
                            .map_err(|_| "independent_support_sha256 invalid")?,
                    ),
                };
                Some(ParsedC2C3Attribution {
                    concept_id: req_s(att, "concept_id")?,
                    balance_sheet_locator: opt_s(att, "balance_sheet_locator")?,
                    expected_vintage: req_s(att, "expected_vintage")?,
                    actual_vintage: req_s(att, "actual_vintage")?,
                    independent_support_sha256,
                })
            }
            Some(_) => return Err("c2_c3_attribution must be object or null".into()),
        };
        cases.push(ParsedStaffRoeCase {
            case_id: req_s(item, "case_id")?,
            pipeline_name: req_s(item, "pipeline_name")?,
            public_alias: req_s(item, "public_alias")?,
            cid: req_s(item, "cid")?,
            year,
            docket: req_s(item, "docket")?,
            order_locator: req_s(item, "order_locator")?,
            order_vintage: req_s(item, "order_vintage")?,
            appendix_page_row: req_s(item, "appendix_page_row")?,
            source_sha256,
            expected,
            card_version,
            metric,
            rounding_mode,
            author: req_s(item, "author")?,
            reviewer: req_s(item, "reviewer")?,
            inputs,
            c2_c3_attribution,
        });
    }
    Ok(ParsedStaffRoeRequest {
        oracle_id: req_s(&root, "oracle_id")?,
        captured_by: req_s(&root, "captured_by")?,
        reviewer: req_s(&root, "reviewer")?,
        evidence_origin,
        frozen_at_unix_secs: req_i64(&root, "frozen_at_unix_secs")?,
        compared_at_unix_secs: req_i64(&root, "compared_at_unix_secs")?,
        tolerance_id: req_s(tol, "id")?,
        tolerance_row_digest,
        tolerance_max_tenths_pp,
        expected_manifest_digest: parse_opt_digest(&root, "expected_manifest_digest")?,
        expected_bundle_digest: parse_opt_digest(&root, "expected_bundle_digest")?,
        audience_internal,
        naming_odr: opt_s(&root, "naming_odr")?,
        note: opt_s(&root, "note")?,
        cases,
    })
}
