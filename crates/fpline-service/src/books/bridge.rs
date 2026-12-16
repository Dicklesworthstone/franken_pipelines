//! Attribute existing signed revenue observations. No billing, ledger writes or
//! logarithms here. BD-090 owns the deterministic contract-grain decomposition.
use super::replay::{array, fields, id, text};
use super::{Checked, J, Map, money, obj};
use fpline_fa_bridge::{AdditiveKind, AdditiveLine, LmdiContract, compute_lmdi_bridge};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Inputs {
    identity_version: String,
    base_cut: String,
    current_cut: String,
    contracts: Vec<LmdiContract>,
    additive: Vec<AdditiveLine>,
    totals: [i128; 2],
    reconciles: bool,
}

// Keep integer observations and the gross portfolio within exact f64 range.
// Only the existing attribution routine needs floating point.
const LIMIT: i128 = 1 << 52;
fn integer(v: &J) -> Checked<i128> {
    let s = text(v)?;
    s.parse::<i128>()
        .ok()
        .filter(|n| (-LIMIT..=LIMIT).contains(n) && n.to_string() == s)
        .ok_or("invalid revenue bridge integer")
}
fn pair(v: &J) -> Checked<[i128; 2]> {
    let [a, b] = array(v)? else {
        return Err("expected base and current values");
    };
    Ok([integer(a)?, integer(b)?])
}
pub(super) fn parse(v: &J) -> Checked<Inputs> {
    let r = fields(
        v,
        &[
            "identity_version",
            "base_cut",
            "current_cut",
            "contracts",
            "additive",
        ],
    )?;
    let base_cut = id(&r["base_cut"])?.to_string();
    let current_cut = id(&r["current_cut"])?.to_string();
    if base_cut == current_cut {
        return Err("identical revenue cuts");
    }
    let identity_version = id(&r["identity_version"])?.to_string();
    let mut contracts = Vec::new();
    let mut additive = Vec::new();
    let mut seen = BTreeSet::new();
    let mut totals = [0i128; 2];
    let mut gross = 0;
    let mut reconciles = true;
    for (continuing, rows) in [
        (true, array(&r["contracts"])?),
        (false, array(&r["additive"])?),
    ] {
        for row in rows {
            let line = if continuing {
                fields(
                    row,
                    &["id", "revenue_cents", "rate_micros", "mdq_dth", "days"],
                )?
            } else {
                fields(row, &["id", "revenue_cents", "kind"])?
            };
            let name = id(&line["id"])?.to_string();
            if !seen.insert(name.clone()) {
                return Err("repeated revenue identity");
            }
            let rev = pair(&line["revenue_cents"])?;
            for k in 0..2 {
                gross += rev[k].abs();
                if gross > LIMIT {
                    return Err("revenue exceeds exact observation range");
                }
                totals[k] += rev[k];
            }
            if continuing {
                let rate = pair(&line["rate_micros"])?;
                let mdq = pair(&line["mdq_dth"])?;
                let days = pair(&line["days"])?;
                // Validate each positive observation independently. A common
                // scaling error would survive a ratio-only consistency check.
                for k in 0..2 {
                    if rev[k] > 0 && rate[k] > 0 && mdq[k] > 0 && days[k] > 0 {
                        reconciles &= rate[k]
                            .checked_mul(mdq[k])
                            .and_then(|n| n.checked_mul(days[k]))
                            == Some(rev[k] * 10_000);
                    }
                }
                let factors = BTreeMap::from([("rate", rate), ("mdq", mdq), ("days", days)])
                    .into_iter()
                    .map(|(name, [a, b])| (name.to_owned(), (a as f64, b as f64)))
                    .collect();
                contracts.push(LmdiContract {
                    contract_id: name,
                    base_revenue: rev[0] as f64,
                    current_revenue: rev[1] as f64,
                    factors,
                });
            } else {
                let kind = match text(&line["kind"])? {
                    "entry" if rev[0] == 0 => AdditiveKind::Entry,
                    "expiry" if rev[1] == 0 => AdditiveKind::Expiry,
                    "non_multiplicative" => AdditiveKind::NonMultiplicative,
                    _ => return Err("invalid additive revenue line"),
                };
                additive.push(AdditiveLine {
                    id: name,
                    kind,
                    base_amount: rev[0] as f64,
                    current_amount: rev[1] as f64,
                });
            }
        }
    }
    if seen.is_empty() {
        return Err("empty revenue bridge");
    }
    Ok(Inputs {
        identity_version,
        base_cut,
        current_cut,
        contracts,
        additive,
        totals,
        reconciles,
    })
}

fn display_cents(value: f64) -> Checked<i128> {
    if value.is_finite() && value.abs() <= LIMIT as f64 {
        Ok(value.round_ties_even() as i128)
    } else {
        Err("unrepresentable bridge effect")
    }
}

impl Inputs {
    pub(super) fn project(&self) -> Checked<Map> {
        if !self.reconciles {
            return Err("observed revenue does not match factors");
        }
        let report = compute_lmdi_bridge(&self.contracts, &self.additive)
            .map_err(|_| "invalid revenue bridge")?;
        let [base, current] = self.totals;
        let delta = current - base;
        if report.total_base != base as f64
            || report.total_current != current as f64
            || report.total_delta != delta as f64
            || !report.residual.is_finite()
            || report.residual.abs() >= 0.5
        {
            return Err("unreconciled revenue");
        }
        let mut effects = Map::new();
        let mut explained = 0;
        let mut lines = Vec::new();
        for (factor, value) in report.factor_effects {
            let n = display_cents(value)?;
            explained += n;
            effects.insert(factor, money(n));
        }
        for fallback in report.additive_fallbacks {
            let n = display_cents(fallback.signed_delta)?;
            explained += n;
            lines.push(obj([
                ("id", J::string(fallback.contract_id)),
                ("kind", J::string("fallback")),
                ("reason", J::string(fallback.reason)),
                ("delta_cents", money(n)),
            ]));
        }
        for (name, kind, value) in report.additive_lines {
            let n = display_cents(value)?;
            explained += n;
            let label = match kind {
                AdditiveKind::Entry => "entry",
                AdditiveKind::Expiry => "expiry",
                AdditiveKind::NonMultiplicative => "non_multiplicative",
            };
            lines.push(obj([
                ("id", J::string(name)),
                ("kind", J::string(label)),
                ("delta_cents", money(n)),
            ]));
        }
        // Never let an unexplained difference masquerade as display rounding.
        let rounding = delta - explained;
        if rounding.abs() > (effects.len() as i128 + 1) / 2 {
            return Err("bridge rounding exceeds bound");
        }
        Ok(Map::from([
            ("method".into(), J::string("LMDI-I")),
            ("identity_version".into(), J::string(&self.identity_version)),
            ("base_cut".into(), J::string(&self.base_cut)),
            ("current_cut".into(), J::string(&self.current_cut)),
            ("base_cents".into(), money(base)),
            ("current_cents".into(), money(current)),
            ("delta_cents".into(), money(delta)),
            ("effects_cents".into(), J::Object(effects)),
            ("rounding_cents".into(), money(rounding)),
            ("additive".into(), J::Array(lines)),
        ]))
    }
}
