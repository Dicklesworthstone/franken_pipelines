//! Additive LMDI-I revenue bridge at contract grain (`KA-FA-04`, `§25.7`).
//!
//! `E_f = sum_c L(R_{c,1}, R_{c,0}) * ln(f_{c,1} / f_{c,0})` where
//! `L(x, y) = (x - y) / (ln x - ln y)` and `L(x, x) = x`.
//! Zero or negative factors never take a forced logarithm; they route to a labelled signed
//! additive fallback line. Entries, expiries, and non-multiplicative items remain additive.

use crate::error::BridgeError;
use fpline_core::det;
use std::collections::{BTreeMap, BTreeSet};

/// Relative consistency tolerance verifying `R1 / R0 == prod(f1 / f0)` on positive contracts.
const PRODUCT_RATIO_TOL: f64 = 1.0e-9;

/// Per-contract factor pair `(base, current)` keyed deterministically by factor name.
#[derive(Clone, Debug, PartialEq)]
pub struct LmdiContract {
    pub contract_id: String,
    pub base_revenue: f64,
    pub current_revenue: f64,
    pub factors: BTreeMap<String, (f64, f64)>,
}

/// Kind of additive bridge line (`§25.7`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdditiveKind {
    Entry,
    Expiry,
    NonMultiplicative,
}

/// Signed additive line outside the continuing multiplicative set.
#[derive(Clone, Debug, PartialEq)]
pub struct AdditiveLine {
    pub id: String,
    pub kind: AdditiveKind,
    pub base_amount: f64,
    pub current_amount: f64,
}

/// Labelled signed additive fallback emitted whenever a continuing contract has a non-positive
/// revenue or factor value (`§25.7`).
#[derive(Clone, Debug, PartialEq)]
pub struct FallbackSplit {
    pub contract_id: String,
    pub reason: String,
    pub signed_delta: f64,
    pub factor_deltas: BTreeMap<String, f64>,
}

/// Complete LMDI-I decomposition result.
#[derive(Clone, Debug, PartialEq)]
pub struct LmdiReport {
    pub total_base: f64,
    pub total_current: f64,
    pub total_delta: f64,
    /// Log-mean weight `L(R_{c,1}, R_{c,0})` per multiplicatively decomposed contract.
    pub contract_log_means: BTreeMap<String, f64>,
    /// Factor attribution totals summed in canonical ascending `contract_id` order.
    pub factor_effects: BTreeMap<String, f64>,
    /// Continuing contracts diverted away from logarithm because a revenue or factor was `<= 0`.
    pub additive_fallbacks: Vec<FallbackSplit>,
    /// Signed deltas for explicit entries, expiries, and non-multiplicative lines.
    pub additive_lines: Vec<(String, AdditiveKind, f64)>,
    /// Sum of `factor_effects + additive_fallbacks + additive_lines - total_delta`.
    pub residual: f64,
}

/// Numerically stable logarithmic mean `L(x, y)` for finite `x > 0`, `y > 0`, computed
/// exclusively through `fpline_core::det::ln` (`ADR-SUB-001`, overflow/underflow-safe).
pub fn log_mean(x: f64, y: f64) -> Result<f64, BridgeError> {
    if !x.is_finite() || !y.is_finite() || x <= 0.0 || y <= 0.0 {
        return Err(BridgeError::InvalidInput(
            "log_mean requires finite strictly positive operands".into(),
        ));
    }
    if x == y {
        return Ok(x);
    }
    let val = if 0.5 * y <= x && x <= 2.0 * y {
        let delta = (x - y) / y;
        if delta.abs() < 1.0e-6 {
            let denom = 1.0 - delta / 2.0 + (delta * delta) / 3.0 - (delta * delta * delta) / 4.0;
            y / denom
        } else {
            let ln_diff = det::ln(x).map_err(|e| BridgeError::Arithmetic(e.to_string()))?
                - det::ln(y).map_err(|e| BridgeError::Arithmetic(e.to_string()))?;
            (x - y) / ln_diff
        }
    } else {
        let ln_diff = det::ln(x).map_err(|e| BridgeError::Arithmetic(e.to_string()))?
            - det::ln(y).map_err(|e| BridgeError::Arithmetic(e.to_string()))?;
        (x - y) / ln_diff
    };
    if !val.is_finite() || val <= 0.0 {
        return Err(BridgeError::Arithmetic("log_mean overflowed or lost positivity".into()));
    }
    Ok(val)
}

/// Compute the deterministic contract-grain additive LMDI-I revenue bridge.
pub fn compute_lmdi_bridge(
    contracts: &[LmdiContract],
    additive: &[AdditiveLine],
) -> Result<LmdiReport, BridgeError> {
    let mut ordered: BTreeMap<&str, &LmdiContract> = BTreeMap::new();
    let mut factor_names: BTreeSet<String> = BTreeSet::new();
    for c in contracts {
        if c.contract_id.trim().is_empty() {
            return Err(BridgeError::InvalidInput(
                "contract_id must not be empty".into(),
            ));
        }
        if ordered.insert(c.contract_id.as_str(), c).is_some() {
            return Err(BridgeError::InvalidInput(format!(
                "duplicate contract_id `{}`",
                c.contract_id
            )));
        }
        if !c.base_revenue.is_finite() || !c.current_revenue.is_finite() {
            return Err(BridgeError::InvalidInput(format!(
                "contract `{}` has non-finite revenue",
                c.contract_id
            )));
        }
        if c.factors.is_empty() {
            return Err(BridgeError::InvalidInput(format!(
                "contract `{}` must specify at least one factor",
                c.contract_id
            )));
        }
        for (fname, (f0, f1)) in &c.factors {
            if fname.trim().is_empty() || !f0.is_finite() || !f1.is_finite() {
                return Err(BridgeError::InvalidInput(format!(
                    "contract `{}` factor `{fname}` must have non-empty name and finite values",
                    c.contract_id
                )));
            }
            factor_names.insert(fname.clone());
        }
    }

    let mut total_base = 0.0_f64;
    let mut total_current = 0.0_f64;
    let mut contract_log_means = BTreeMap::new();
    let mut factor_effects: BTreeMap<String, f64> =
        factor_names.iter().map(|n| (n.clone(), 0.0_f64)).collect();
    let mut additive_fallbacks = Vec::new();

    for (&cid, c) in &ordered {
        total_base += c.base_revenue;
        total_current += c.current_revenue;
        let non_pos_factor = c
            .factors
            .iter()
            .find(|(_, (f0, f1))| *f0 <= 0.0 || *f1 <= 0.0)
            .map(|(k, _)| k.clone());
        if c.base_revenue <= 0.0 || c.current_revenue <= 0.0 || non_pos_factor.is_some() {
            let reason = match non_pos_factor {
                Some(fname) => format!("non_positive_factor:{fname}"),
                None => "non_positive_revenue".into(),
            };
            let mut factor_deltas = BTreeMap::new();
            for (k, (f0, f1)) in &c.factors {
                let d = f1 - f0;
                if !d.is_finite() {
                    return Err(BridgeError::Arithmetic(format!(
                        "contract `{cid}` fallback delta for factor `{k}` is non-finite"
                    )));
                }
                factor_deltas.insert(k.clone(), d);
            }
            let signed_delta = c.current_revenue - c.base_revenue;
            if !signed_delta.is_finite() {
                return Err(BridgeError::Arithmetic(format!(
                    "contract `{cid}` fallback revenue delta is non-finite"
                )));
            }
            additive_fallbacks.push(FallbackSplit {
                contract_id: cid.to_owned(),
                reason,
                signed_delta,
                factor_deltas,
            });
            continue;
        }
        let mut sum_ln_f = 0.0_f64;
        for (f0, f1) in c.factors.values() {
            let lf1 = det::ln(*f1).map_err(|e| BridgeError::Arithmetic(e.to_string()))?;
            let lf0 = det::ln(*f0).map_err(|e| BridgeError::Arithmetic(e.to_string()))?;
            sum_ln_f += lf1 - lf0;
        }
        let ln_rev = det::ln(c.current_revenue)
            .map_err(|e| BridgeError::Arithmetic(e.to_string()))?
            - det::ln(c.base_revenue).map_err(|e| BridgeError::Arithmetic(e.to_string()))?;
        if !sum_ln_f.is_finite() || !ln_rev.is_finite() || (sum_ln_f - ln_rev).abs() > PRODUCT_RATIO_TOL {
            return Err(BridgeError::InvalidInput(format!(
                "contract `{cid}` log revenue ratio ({ln_rev}) inconsistent with sum of log factor ratios ({sum_ln_f})"
            )));
        }
        let lm = log_mean(c.current_revenue, c.base_revenue)?;
        contract_log_means.insert(cid.to_owned(), lm);
        for (fname, (f0, f1)) in &c.factors {
            let eff = if f0 == f1 {
                0.0
            } else {
                let lf1 = det::ln(*f1).map_err(|e| BridgeError::Arithmetic(e.to_string()))?;
                let lf0 = det::ln(*f0).map_err(|e| BridgeError::Arithmetic(e.to_string()))?;
                lm * (lf1 - lf0)
            };
            if !eff.is_finite() {
                return Err(BridgeError::Arithmetic(format!(
                    "contract `{cid}` effect for factor `{fname}` is non-finite"
                )));
            }
            if let Some(slot) = factor_effects.get_mut(fname) {
                *slot += eff;
            }
        }
    }

    let mut ordered_add: BTreeMap<&str, &AdditiveLine> = BTreeMap::new();
    for line in additive {
        if line.id.trim().is_empty()
            || !line.base_amount.is_finite()
            || !line.current_amount.is_finite()
        {
            return Err(BridgeError::InvalidInput(format!(
                "additive line `{}` must have non-empty id and finite amounts",
                line.id
            )));
        }
        if ordered_add.insert(line.id.as_str(), line).is_some() {
            return Err(BridgeError::InvalidInput(format!(
                "duplicate additive line `{}`",
                line.id
            )));
        }
    }
    let mut additive_lines = Vec::with_capacity(ordered_add.len());
    for (&id, line) in &ordered_add {
        total_base += line.base_amount;
        total_current += line.current_amount;
        additive_lines.push((id.to_owned(), line.kind, line.current_amount - line.base_amount));
    }

    let total_delta = total_current - total_base;
    let explained = factor_effects.values().sum::<f64>()
        + additive_fallbacks.iter().map(|f| f.signed_delta).sum::<f64>()
        + additive_lines.iter().map(|(_, _, d)| *d).sum::<f64>();
    let residual = explained - total_delta;
    if !residual.is_finite() {
        return Err(BridgeError::Arithmetic("non-finite LMDI residual".into()));
    }

    Ok(LmdiReport {
        total_base,
        total_current,
        total_delta,
        contract_log_means,
        factor_effects,
        additive_fallbacks,
        additive_lines,
        residual,
    })
}
