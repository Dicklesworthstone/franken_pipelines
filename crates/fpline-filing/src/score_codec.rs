//! Pure JSON codecs for `fpline-forecast` proper scoring specs (all 12 scoring rules)
//! and `--receipt-trust-anchors` Ed25519 anchor manifests (`BD-038`, `BD-039`, `BD-095`, `BD-954`).

use fpline_core::Digest;
use fpline_formats::hex::decode as decode_hex;
use fpline_formats::json::{Value, parse};

#[derive(Clone, Debug)]
pub struct ParsedQuadCert {
    pub rule_id: String,
    pub tail_treatment: String,
    pub tolerance_id: String,
    pub node_count: usize,
    pub error_bound: f64,
}

#[derive(Clone, Debug)]
pub enum ParsedMixtureComp {
    Atom { value: f64, weight: f64 },
    Gaussian { mean: f64, std_dev: f64, weight: f64 },
}

#[derive(Clone, Debug)]
pub enum ParsedScoreSpec {
    GaussianCrps { quantity: String, unit: String, mean: f64, std_dev: f64, outcome: f64 },
    GaussianLog { quantity: String, unit: String, mean: f64, std_dev: f64, outcome: f64 },
    BernoulliBrier { event: String, probability: f64, occurred: bool },
    BernoulliLog { event: String, probability: f64, occurred: bool },
    CdfGridCrps { quantity: String, unit: String, nodes: Vec<f64>, cdf: Vec<f64>, cert: Option<ParsedQuadCert>, outcome: f64 },
    QuantilePinball { quantity: String, unit: String, levels: Vec<f64>, weights: Vec<f64>, values: Vec<f64>, outcome: f64 },
    DiscreteCrps { quantity: String, unit: String, support: Vec<f64>, weights: Vec<f64>, outcome: f64 },
    DiscreteLog { quantity: String, unit: String, support: Vec<f64>, weights: Vec<f64>, outcome: f64 },
    IntervalWinkler { quantity: String, unit: String, lower: f64, upper: f64, alpha: f64, outcome: f64 },
    MixtureCrps { quantity: String, unit: String, components: Vec<ParsedMixtureComp>, outcome: f64 },
    MixtureLog { quantity: String, unit: String, components: Vec<ParsedMixtureComp>, declared_atoms: Vec<f64>, outcome: f64 },
    EvaluatedDensityLog { value: f64, sample_space: String, measure: String, observation_id: String },
}

fn pf64(v: &Value, lbl: &str) -> Result<f64, String> {
    let f = match v {
        Value::Number(s) | Value::String(s) => s.trim().parse::<f64>().map_err(|_| format!("{lbl} must be finite f64"))?,
        _ => return Err(format!("{lbl} must be number or string")),
    };
    if !f.is_finite() { return Err(format!("{lbl} must be finite")); }
    Ok(f)
}

fn rf64(obj: &Value, k: &str) -> Result<f64, String> {
    pf64(obj.get(k).ok_or_else(|| format!("missing `{k}`"))?, k)
}

fn f64_arr(obj: &Value, k: &str) -> Result<Vec<f64>, String> {
    let Some(Value::Array(arr)) = obj.get(k) else { return Err(format!("`{k}` must be array")); };
    arr.iter().map(|v| pf64(v, k)).collect()
}

fn opt_s<'a>(obj: &'a Value, k: &str, def: &'a str) -> Result<&'a str, String> {
    match obj.get(k) {
        None | Some(Value::Null) => Ok(def),
        Some(Value::String(s)) => Ok(s.as_str()),
        Some(_) => Err(format!("`{k}` must be string")),
    }
}

fn parse_mix_comps(obj: &Value) -> Result<Vec<ParsedMixtureComp>, String> {
    let Some(Value::Array(arr)) = obj.get("components") else { return Err("`components` array required".into()); };
    let mut out = Vec::with_capacity(arr.len());
    for c in arr {
        let weight = rf64(c, "weight")?;
        match c.get("kind").and_then(Value::as_str) {
            Some("atom") => out.push(ParsedMixtureComp::Atom { value: rf64(c, "value")?, weight }),
            Some("gauss" | "gaussian") => out.push(ParsedMixtureComp::Gaussian { mean: rf64(c, "mean")?, std_dev: rf64(c, "std_dev")?, weight }),
            _ => return Err("mixture component `kind` must be atom|gaussian".into()),
        }
    }
    Ok(out)
}

/// Decode any of the 12 proper-scoring rule entry specs from canonical JSON bytes.
pub fn decode_score_spec_json(raw: &[u8]) -> Result<ParsedScoreSpec, String> {
    let obj = parse(raw).map_err(|e| format!("parse score entry: {e}"))?;
    let kind = obj.get("kind").and_then(Value::as_str).ok_or("score entry missing `kind`")?;
    let qty = || opt_s(&obj, "quantity", "x").map(ToOwned::to_owned);
    let unit = || opt_s(&obj, "unit", "USD").map(ToOwned::to_owned);
    match kind {
        "gaussian_crps" => Ok(ParsedScoreSpec::GaussianCrps { quantity: qty()?, unit: unit()?, mean: rf64(&obj, "mean")?, std_dev: rf64(&obj, "std_dev")?, outcome: rf64(&obj, "outcome")? }),
        "gaussian_log" => Ok(ParsedScoreSpec::GaussianLog { quantity: qty()?, unit: unit()?, mean: rf64(&obj, "mean")?, std_dev: rf64(&obj, "std_dev")?, outcome: rf64(&obj, "outcome")? }),
        "bernoulli_brier" | "bernoulli_log" => {
            let event = opt_s(&obj, "event", "ev")?.to_owned();
            let probability = rf64(&obj, "probability")?;
            let Some(Value::Bool(occurred)) = obj.get("occurred") else { return Err(format!("{kind} requires boolean `occurred`")); };
            if kind == "bernoulli_brier" {
                Ok(ParsedScoreSpec::BernoulliBrier { event, probability, occurred: *occurred })
            } else {
                Ok(ParsedScoreSpec::BernoulliLog { event, probability, occurred: *occurred })
            }
        }
        "cdf_grid_crps" => {
            let cert = match obj.get("certificate") {
                None | Some(Value::Null) => None,
                Some(cm @ Value::Object(_)) => {
                    let rule_id = cm.get("rule_id").and_then(Value::as_str).ok_or("certificate.rule_id required")?.to_owned();
                    let tail_treatment = cm.get("tail_treatment").and_then(Value::as_str).ok_or("certificate.tail_treatment required")?.to_owned();
                    let tolerance_id = cm.get("tolerance_id").and_then(Value::as_str).ok_or("certificate.tolerance_id required")?.to_owned();
                    let node_count = match cm.get("node_count") {
                        Some(Value::Number(s) | Value::String(s)) => s.trim().parse::<usize>().map_err(|_| "certificate.node_count invalid")?,
                        _ => return Err("certificate.node_count required".into()),
                    };
                    Some(ParsedQuadCert { rule_id, tail_treatment, tolerance_id, node_count, error_bound: rf64(cm, "error_bound")? })
                }
                Some(_) => return Err("certificate must be object or null".into()),
            };
            Ok(ParsedScoreSpec::CdfGridCrps { quantity: qty()?, unit: unit()?, nodes: f64_arr(&obj, "nodes")?, cdf: f64_arr(&obj, "cdf")?, cert, outcome: rf64(&obj, "outcome")? })
        }
        "quantile_pinball" => Ok(ParsedScoreSpec::QuantilePinball {
            quantity: qty()?, unit: unit()?, levels: f64_arr(&obj, "levels")?, weights: f64_arr(&obj, "weights")?,
            values: f64_arr(&obj, "values")?, outcome: rf64(&obj, "outcome")?,
        }),
        "discrete_crps" => Ok(ParsedScoreSpec::DiscreteCrps {
            quantity: qty()?, unit: unit()?, support: f64_arr(&obj, "support")?, weights: f64_arr(&obj, "weights")?, outcome: rf64(&obj, "outcome")?,
        }),
        "discrete_log" => Ok(ParsedScoreSpec::DiscreteLog {
            quantity: qty()?, unit: unit()?, support: f64_arr(&obj, "support")?, weights: f64_arr(&obj, "weights")?, outcome: rf64(&obj, "outcome")?,
        }),
        "interval_winkler" => Ok(ParsedScoreSpec::IntervalWinkler {
            quantity: qty()?, unit: unit()?, lower: rf64(&obj, "lower")?, upper: rf64(&obj, "upper")?, alpha: rf64(&obj, "alpha")?, outcome: rf64(&obj, "outcome")?,
        }),
        "mixture_crps" => Ok(ParsedScoreSpec::MixtureCrps {
            quantity: qty()?, unit: unit()?, components: parse_mix_comps(&obj)?, outcome: rf64(&obj, "outcome")?,
        }),
        "mixture_log" => {
            let declared_atoms = match obj.get("declared_atoms") {
                None | Some(Value::Null) => Vec::new(),
                Some(_) => f64_arr(&obj, "declared_atoms")?,
            };
            Ok(ParsedScoreSpec::MixtureLog {
                quantity: qty()?, unit: unit()?, components: parse_mix_comps(&obj)?, declared_atoms, outcome: rf64(&obj, "outcome")?,
            })
        }
        "evaluated_density_log" => Ok(ParsedScoreSpec::EvaluatedDensityLog {
            value: rf64(&obj, "value")?,
            sample_space: opt_s(&obj, "sample_space", "x")?.to_owned(),
            measure: opt_s(&obj, "measure", "lebesgue")?.to_owned(),
            observation_id: opt_s(&obj, "observation_id", "obs-1")?.to_owned(),
        }),
        other => Err(format!("unsupported forecast_score entry kind `{other}`")),
    }
}

/// Decoded cubic Bernstein CDF segment for certified outward-enclosure CRPS (`fpline-forecast::cdf`).
#[derive(Clone, Debug)]
pub struct ParsedCubicCdfSegment {
    pub right: f64,
    pub controls: [f64; 3],
}

/// Decoded request for certified piecewise cubic-CDF CRPS (`fpline-forecast::cdf::PiecewiseCubicCdf`).
#[derive(Clone, Debug)]
pub struct ParsedCubicCdfSpec {
    pub quantity: String,
    pub unit: String,
    pub start: f64,
    pub segments: Vec<ParsedCubicCdfSegment>,
    pub tolerance_id: String,
    pub tolerance_row_digest: Digest,
    pub tolerance_absolute: f64,
    pub outcome: f64,
}

/// Decode a JSON request for certified cubic Bernstein CDF CRPS (`mode = "cubic_cdf_crps"`).
pub fn decode_cubic_cdf_spec_json(raw: &[u8]) -> Result<ParsedCubicCdfSpec, String> {
    let obj = parse(raw).map_err(|e| format!("parse cubic_cdf_crps request: {e}"))?;
    let quantity = opt_s(&obj, "quantity", "x")?.to_owned();
    let unit = opt_s(&obj, "unit", "USD")?.to_owned();
    let start = rf64(&obj, "start")?;
    let outcome = rf64(&obj, "outcome")?;
    let Some(Value::Array(raw_segs)) = obj.get("segments") else {
        return Err("cubic_cdf_crps requires `segments` array".into());
    };
    const MAX_CUBIC_SEGMENTS: usize = 16_384;
    if raw_segs.is_empty() || raw_segs.len() > MAX_CUBIC_SEGMENTS {
        return Err("cubic_cdf_crps `segments` array must have 1..=16384 items".into());
    }
    let mut segments = Vec::with_capacity(raw_segs.len());
    for seg in raw_segs {
        if !matches!(seg, Value::Object(_)) {
            return Err("each cubic CDF segment must be a JSON object".into());
        }
        let right = rf64(seg, "right")?;
        let ctrls = f64_arr(seg, "controls")?;
        let controls: [f64; 3] = ctrls
            .try_into()
            .map_err(|_| "each cubic CDF segment requires exactly 3 `controls` probabilities")?;
        segments.push(ParsedCubicCdfSegment { right, controls });
    }
    let Some(tol @ Value::Object(_)) = obj.get("tolerance") else {
        return Err("cubic_cdf_crps requires `tolerance` object (`id`, `row_digest`, `absolute`)".into());
    };
    let tolerance_id = tol
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .ok_or("tolerance missing bounded non-empty `id`")?
        .to_owned();
    let row_hex = tol
        .get("row_digest")
        .and_then(Value::as_str)
        .map(str::trim)
        .ok_or("tolerance missing `row_digest`")?;
    let tolerance_row_digest = Digest::parse_hex(row_hex)
        .map_err(|_| "tolerance `row_digest` must be 64 lowercase hex chars")?;
    let tolerance_absolute = rf64(tol, "absolute")?;
    Ok(ParsedCubicCdfSpec {
        quantity,
        unit,
        start,
        segments,
        tolerance_id,
        tolerance_row_digest,
        tolerance_absolute,
        outcome,
    })
}

/// Decoded row from `--receipt-trust-anchors <json>` (`{ "anchors": [ { "authority_or_log_id", "public_key_hex", "trust_anchor_digest"? } ] }`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedReceiptTrustAnchor {
    pub authority_or_log_id: String,
    pub public_key: [u8; 32],
    pub expected_digest: Option<Digest>,
}

/// Decode a JSON trust-anchor manifest for `fplined --receipt-trust-anchors`.
pub fn decode_receipt_trust_anchors_json(raw: &[u8]) -> Result<Vec<ParsedReceiptTrustAnchor>, String> {
    let root = parse(raw).map_err(|e| format!("parse receipt trust anchors JSON: {e}"))?;
    let Some(Value::Array(arr)) = root.get("anchors") else {
        return Err("receipt trust anchors JSON requires `anchors` array".into());
    };
    if arr.is_empty() {
        return Err("receipt trust anchors `anchors` array must be non-empty".into());
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let id = item.get("authority_or_log_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
            .ok_or("anchor entry missing non-empty `authority_or_log_id`")?.to_owned();
        let pk_hex = item.get("public_key_hex").and_then(Value::as_str).map(str::trim)
            .ok_or("anchor entry missing `public_key_hex`")?;
        let pk_vec = decode_hex(pk_hex).map_err(|_| "anchor `public_key_hex` invalid hex")?;
        let public_key: [u8; 32] = pk_vec.try_into().map_err(|_| "anchor `public_key_hex` must be 32 bytes (64 hex chars)")?;
        let expected_digest = match item.get("trust_anchor_digest") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(Digest::parse_hex(s.trim()).map_err(|_| "anchor `trust_anchor_digest` must be 64 lowercase hex")?),
            Some(_) => return Err("anchor `trust_anchor_digest` must be string or null".into()),
        };
        out.push(ParsedReceiptTrustAnchor { authority_or_log_id: id, public_key, expected_digest });
    }
    Ok(out)
}
