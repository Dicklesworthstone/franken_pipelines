//! Simulation design and optional neutral citations supplied by the daemon
//! operator. Only committed tickets contribute to the measured quantities.
use super::*;
use fpline_claim::ScopeId;
use fpline_prover::{PostedTrueUp, Tracker, meters::ZoneShare};
use fpline_time::CivilDate;
use fpline_units::rational::parse_rational_str;

pub(super) struct Period {
    pub days: Vec<String>,
    pub points: [String; 4],
    pub basis: String,
    pub sigma: Option<[Q; 4]>,
    pub scenario: Option<Scenario>,
    pub links: Result<neutral::Links, ReadError>,
}

pub(super) struct Scenario {
    pub on_receipts: bool,
    pub tracker: bool,
    pub zones: Vec<ZoneShare>,
    pub position: Option<(Digest, Tracker)>,
    pub source: J,
}

pub(crate) struct Plan {
    pub(super) world: WorldId,
    pub(super) digest: Digest,
    pub(super) periods: BTreeMap<(String, String), Period>,
    pub(super) corrections: ppa::Windows,
    pub(super) billing: billing::Book,
}

pub(crate) fn fields<'a>(j: &'a J, names: &[&str]) -> Option<&'a Map> {
    let J::Object(m) = j else { return None };
    (m.len() == names.len() && names.iter().all(|n| m.contains_key(*n))).then_some(m)
}

pub(crate) fn token(j: &J) -> Option<&str> {
    j.as_str().filter(|s| {
        !s.is_empty()
            && s.len() <= 96
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
    })
}

pub(crate) fn amount(j: &J) -> Option<Q> {
    let s = j.as_str()?;
    let q = parse_rational_str(s).ok()?;
    (format_rational(q) == s).then_some(q)
}

fn days(period: &str) -> Option<Vec<String>> {
    if period.len() == 10 {
        let d: CivilDate = period.parse().ok()?;
        return (d.to_string() == period).then(|| vec![period.to_owned()]);
    }
    let first = format!("{period}-01");
    let mut d: CivilDate = first.parse().ok()?;
    if first != d.to_string() {
        return None;
    }
    let month = d.month();
    let mut days = vec![];
    while month == d.month() {
        days.push(d.to_string());
        d = d.checked_add_days(1).ok()?;
    }
    Some(days)
}

fn scenario(j: &J) -> Option<Scenario> {
    let m = fields(j, &["rule", "determinant", "zones", "position"])?;
    let tracker = match token(&m["rule"])? {
        "fixed_retention" => false,
        "tracker" => true,
        _ => return None,
    };
    let on_receipts = match token(&m["determinant"])? {
        "receipts" => true,
        "deliveries" => false,
        _ => return None,
    };
    let J::Array(rows) = &m["zones"] else {
        return None;
    };
    if rows.is_empty() || rows.len() > 128 {
        return None;
    }
    let mut zones = Vec::new();
    for row in rows {
        let z = fields(row, &["id", "share", "rate"])?;
        zones.push(ZoneShare {
            id: token(&z["id"])?.to_owned(),
            share: amount(&z["share"])?,
            rate: amount(&z["rate"])?,
        });
    }
    zones.sort_by(|a, b| a.id.cmp(&b.id));
    // Validate the partition and rates before accepting any queries.
    Parity::measure([Q::ZERO; 4])
        .ok()?
        .assess(on_receipts, &zones, None)
        .ok()?;
    let position = match &m["position"] {
        J::Null => None,
        v if tracker => {
            let p = fields(
                v,
                &[
                    "tickets_digest",
                    "opening_credit",
                    "settled_credit",
                    "true_up",
                ],
            )?;
            let pin = Digest::parse_hex(p["tickets_digest"].as_str()?).ok()?;
            let true_up_posted = match &p["true_up"] {
                J::Null => None,
                raw => {
                    let t = fields(raw, &["reference", "dth"])?;
                    let id = token(&t["reference"])?;
                    if id.strip_prefix("tup_")?.is_empty() {
                        return None;
                    }
                    Some(PostedTrueUp {
                        reference: ScopeId::parse(id).ok()?,
                        dth: amount(&t["dth"])?,
                    })
                }
            };
            let separately_settled = amount(&p["settled_credit"])?;
            if separately_settled.numerator() < 0 {
                return None;
            }
            Some((
                pin,
                Tracker {
                    opening_credit: amount(&p["opening_credit"])?,
                    separately_settled,
                    true_up_posted,
                },
            ))
        }
        _ => return None,
    };
    let mut labels = m.clone();
    labels.remove("position");
    Some(Scenario {
        on_receipts,
        tracker,
        zones,
        position,
        source: J::Object(labels),
    })
}

fn read(raw: &[u8], world: WorldId, digest: Digest) -> Option<Plan> {
    let root = json::parse(raw).ok()?;
    let m = fields(&root, &["schema", "world", "periods"])
        .or_else(|| fields(&root, &["schema", "world", "periods", "correction_windows"]))
        .or_else(|| fields(&root, &["schema", "world", "periods", "correction_windows", "billing"]))?;
    if m["schema"].as_str()? != "fpline.synthetic-meters/1"
        || m["world"].as_str()? != world.to_string()
    {
        return None;
    }
    let J::Array(rows) = &m["periods"] else {
        return None;
    };
    if rows.is_empty() || rows.len() > 480 {
        return None;
    }
    let mut periods = BTreeMap::new();
    for row in rows {
        let mut keys = vec![
            "system",
            "period",
            "basis",
            "points",
            "sigma_dth",
            "assumed_tariff",
        ];
        if row.get("neutral").is_some() {
            keys.push("neutral");
        }
        let r = fields(row, &keys)?;
        let system = token(&r["system"])?;
        if system.strip_prefix("sys_")?.is_empty() {
            return None;
        }
        let period = token(&r["period"])?;
        let basis = token(&r["basis"])?.to_owned();
        let mapping = fields(&r["points"], &AXES)?;
        let points: [String; 4] = AXES
            .iter()
            .map(|&axis| token(&mapping[axis]).map(str::to_owned))
            .collect::<Option<Vec<_>>>()?
            .try_into()
            .ok()?;
        if points.iter().collect::<BTreeSet<_>>().len() != 4
            || points
                .iter()
                .any(|p| !p.starts_with("pt_syn_") || p.len() <= 7)
        {
            return None;
        }
        let sigma = match &r["sigma_dth"] {
            J::Null => None,
            v => {
                let values = fields(v, &AXES)?;
                Some(
                    AXES.iter()
                        .map(|&k| amount(&values[k]).filter(|v| v.is_positive()))
                        .collect::<Option<Vec<_>>>()?
                        .try_into()
                        .ok()?,
                )
            }
        };
        let scenario = match &r["assumed_tariff"] {
            J::Null => None,
            j => Some(scenario(j)?),
        };
        let days = days(period)?;
        let links = match r.get("neutral") {
            None => Ok(BTreeMap::new()),
            Some(input) => neutral::read(input, system, &days, &points, &basis),
        };
        let entry = Period {
            days,
            links,
            points,
            basis,
            sigma,
            scenario,
        };
        if periods
            .insert((system.into(), period.into()), entry)
            .is_some()
        {
            return None;
        }
    }
    Some(Plan {
        corrections: ppa::windows(m.get("correction_windows"), &world, &periods)?,
        billing: billing::read(m.get("billing"), &world)?,
        world,
        digest,
        periods,
    })
}

impl ServiceNode {
    pub fn install_meter_plan(&mut self, raw: &[u8], pin: Digest) -> Result<(), &'static str> {
        let world = self.sessions.active_world().clone();
        if self.meter_plan.is_some()
            || raw.len() > json::MAX_BYTES
            || hash(raw) != pin
            || !matches!(world, WorldId::Sim { .. } | WorldId::ShadowOperator { .. })
        {
            return Err(
                "expected a single pinned synthetic meter plan in a simulation or operator shadow",
            );
        }
        let plan = read(raw, world, pin).ok_or("invalid meter boundary, world or scenario")?;
        if !plan.matches_history(self) {
            return Err("correction rules disagree with retained meter evidence");
        }
        if !plan.matches_billing(self) {
            return Err("meter plan disagrees with retained tariff preparations");
        }
        self.meter_plan = Some(plan);
        Ok(())
    }
}
