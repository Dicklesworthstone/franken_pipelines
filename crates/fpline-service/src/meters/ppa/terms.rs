//! The pinned simulation plan supplies authority and time, never the amount.
use super::*;
use fpline_claim::ScopeId;
use fpline_tariff::correction::{
    Boundary, CorrectionWindow, Deadlines, SimulationTariff, Terms, production_month, start,
};
use fpline_time::Instant;

pub(in crate::meters) type Windows = BTreeMap<(String, String), Rule>;
pub(in crate::meters) struct Rule {
    pub scope: String,
    pub basis: String,
    pub signed: bool,
    pub at: Instant,
    pub verified_until: Instant,
    pub window: CorrectionWindow,
    pub pin: Digest,
}
fn number<T: std::str::FromStr>(j: &J) -> Option<T> {
    let J::Number(n) = j else { return None };
    n.parse().ok()
}
fn tariff(j: &J) -> Option<SimulationTariff> {
    let t = plan::fields(
        j,
        &[
            "transporter",
            "id",
            "version",
            "clause",
            "from",
            "until",
            "submit_months",
            "rebuttal_months",
            "boundary",
        ],
    )?;
    let scope = |name: &str| ScopeId::parse(t[name].as_str()?).ok();
    Some(SimulationTariff {
        transporter: scope("transporter")?,
        tariff: scope("id")?,
        version: scope("version")?,
        clause: scope("clause")?,
        from: production_month(t["from"].as_str()?).ok()?,
        until: production_month(t["until"].as_str()?).ok()?,
        terms: Terms {
            submit_months: number(&t["submit_months"])?,
            rebuttal_months: number(&t["rebuttal_months"])?,
            boundary: match t["boundary"].as_str()? {
                "midnight-cct" => Boundary::Midnight,
                "gas-day-cct" => Boundary::GasDay,
                "unresolved" => Boundary::Unresolved,
                _ => return None,
            },
        },
    })
}
pub(in crate::meters) fn windows(
    input: Option<&J>,
    world: &WorldId,
    periods: &BTreeMap<(String, String), plan::Period>,
) -> Option<Windows> {
    let mut out = Windows::new();
    let Some(input) = input else { return Some(out) };
    let J::Array(rows) = input else { return None };
    if !matches!(world, WorldId::Sim { .. }) || rows.is_empty() || rows.len() > 1920 {
        return None;
    }
    let mut versions = BTreeMap::new();
    for row in rows {
        let r = plan::fields(
            row,
            &[
                "point",
                "period",
                "scope",
                "as_of",
                "verified_until",
                "tariff",
            ],
        )?;
        let point = r["point"].as_str()?;
        let suffix = point
            .strip_prefix("PT-")
            .or_else(|| point.strip_prefix("MTR-"))?;
        if suffix.is_empty()
            || !suffix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return None;
        }
        let ticket_point = format!("pt_syn_{point}");
        let period = r["period"].as_str()?;
        let pm = production_month(period).ok()?;
        let scope = r["scope"].as_str()?;
        if scope.strip_prefix("CTR-")?.is_empty()
            || !scope
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return None;
        }
        let at = Instant::from_unix_seconds(number(&r["as_of"])?);
        if at < start(pm.month().checked_add_months(1).ok()?, Boundary::GasDay).ok()? {
            return None;
        }
        let verified_until = Instant::from_unix_seconds(number(&r["verified_until"])?);
        let mut boundary = None;
        for ((_, date), p) in periods {
            if !date.starts_with(period.strip_prefix("PM")?) {
                continue;
            }
            if let Some(axis) = p.points.iter().position(|s| s == &ticket_point) {
                let pair = (&p.basis, axis == 3);
                if boundary.replace(pair).is_some_and(|old| old != pair) {
                    return None;
                }
            }
        }
        let (basis, signed) = boundary?;
        let window = match &r["tariff"] {
            J::Null => CorrectionWindow::missing_text(pm).ok()?,
            t => {
                let spec = tariff(t)?;
                let key = (
                    spec.transporter.clone(),
                    spec.tariff.clone(),
                    spec.version.clone(),
                    spec.clause.clone(),
                );
                if versions.insert(key, t).is_some_and(|prior| prior != t) {
                    return None;
                }
                spec.resolve(world, pm, at).ok()?
            }
        };
        let pin = hash(
            &json::encode(&J::Array(vec![
                J::string(world.to_string()),
                row.clone(),
                J::string(basis),
                J::Bool(signed),
            ]))
            .ok()?,
        );
        let item = Rule {
            scope: scope.into(),
            basis: basis.clone(),
            signed,
            at,
            verified_until,
            window,
            pin,
        };
        if out.insert((point.into(), period.into()), item).is_some() {
            return None;
        }
    }
    Some(out)
}

fn time(at: Instant) -> J {
    J::Number(at.unix_seconds().to_string())
}
fn limits(d: Deadlines) -> J {
    J::Object(Map::from([
        ("submit_before".into(), time(d.submit_before)),
        ("rebuttal_before".into(), time(d.rebuttal_before)),
    ]))
}
impl Rule {
    pub(super) fn describe(&self) -> J {
        let w = &self.window;
        let rule = w.governing_rule();
        let [midnight, gas_day] = w.sensitivities();
        J::Object(Map::from([
            ("window_pin".into(), J::string(self.pin.to_hex())),
            ("scope".into(), J::string(&self.scope)),
            (
                "governing_rule".into(),
                rule.map_or(J::Null, |x| J::string(x.to_string())),
            ),
            (
                "basis".into(),
                J::string(if rule.is_some() {
                    "synthetic_tariff"
                } else {
                    "Assumed"
                }),
            ),
            ("boundary".into(), J::string(w.terms().boundary.label())),
            ("as_of".into(), time(self.at)),
            ("verified_until".into(), time(self.verified_until)),
            (
                "freshness".into(),
                J::string(if self.at >= self.verified_until {
                    "expired"
                } else {
                    "current"
                }),
            ),
            (
                "finality".into(),
                J::string(if w.deadlines().is_some() {
                    "provisional"
                } else {
                    "held"
                }),
            ),
            ("deadlines".into(), w.deadlines().map_or(J::Null, limits)),
            ("sensitivity_midnight".into(), limits(midnight)),
            ("sensitivity_gas_day".into(), limits(gas_day)),
        ]))
    }
}
