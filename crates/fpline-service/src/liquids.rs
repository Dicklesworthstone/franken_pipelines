//! BD-178, §18.5. Oil-pipeline views over one pinned synthetic plan.
//! The plan supplies nominations, tenders, assays and title lots. It cannot
//! state an award, sequence, position, blend or balance: `fpline-batch` computes
//! them. `meters::billing::batch` retains the two results a scheduler prepares.
use crate::daemon::{ServiceNode, ServiceReply};
use crate::meters::{amount, fields, token};
use crate::session::{ServiceRoleCap, VerifiedSession};
use fpline_batch::{
    ApportionmentRule, Batch, BatchError, BillingBasis, Cycle, HistoryAccrualBasis,
    JurisdictionalBasis, LinefillLot, LinefillRecord, LiquidsNomination, QualitySchedule,
    QualityTender, SegmentFlowSpec, ShipperHistory, ShipperStatus, TitleOwner, ZeroSumDeclaration,
    apportion_segment, format_rat_scaled, handle_batch_position_show, handle_cycle_prepare,
    handle_linefill_show, handle_qbank_show, pipe_linefill_bbl_per_mile_exact,
    pipe_linefill_whole_bbl,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue as J, json};
use fpline_money::Ccy;
use fpline_time::{CivilDate, Month};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, LiqBasis, Rational as Q, Registry, RoundingMode,
    RoundingRule, RuleId, Source, Unit,
    rational::{cmp_rational, format_rational},
};
use std::collections::{BTreeMap, BTreeSet};

type Map = BTreeMap<String, J>;

/// 9999-12-31T23:59:59Z. Keeps clock arithmetic and dates inside their types.
const LAST_SECOND: i64 = 253_402_300_799;

struct Segment {
    system: String,
    diameter_inches: Q,
    length_miles: Q,
    flow_bbl_per_hour: Q,
}

struct Proration {
    month: Month,
    capacity: Q,
    rule: ApportionmentRule,
    nominations: Vec<LiquidsNomination>,
    histories: BTreeMap<String, ShipperHistory>,
}

/// One pumping cycle's filed grade order. Its batches are the ones tendered on
/// the segment while it was open.
struct Pumping {
    id: String,
    tariff: String,
    clause: String,
    opens: i64,
    closes: i64,
    grades: Vec<(String, Q)>,
}

struct Assay {
    shipper: String,
    id: String,
    supersedes: Option<String>,
    volume: Q,
    density: Q,
    sulfur: Q,
}

struct Bank {
    system: String,
    assays: Vec<Assay>,
    schedule: QualitySchedule,
    zero_sum: ZeroSumDeclaration,
}

struct Fill {
    heel: Q,
    valuation: String,
    lots: Vec<LinefillLot>,
    exits: Vec<(String, CivilDate, String)>,
}

pub(crate) struct Plan {
    world: WorldId,
    digest: Digest,
    clock: i64,
    segments: BTreeMap<String, Segment>,
    prorations: BTreeMap<(String, String), Proration>,
    batches: BTreeMap<String, (String, Batch)>,
    cycles: BTreeMap<(String, String), Pumping>,
    banks: BTreeMap<String, Bank>,
    fills: BTreeMap<String, Fill>,
}

fn name(j: &J) -> Option<String> {
    token(j).map(str::to_owned)
}
fn maybe(j: &J) -> Option<Option<String>> {
    match j {
        J::Null => Some(None),
        v => name(v).map(Some),
    }
}
fn prefixed(j: &J, prefix: &str) -> Option<String> {
    name(j).filter(|s| s.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty()))
}
fn flag(j: &J) -> Option<bool> {
    match j {
        J::Bool(v) => Some(*v),
        _ => None,
    }
}
fn second(j: &J) -> Option<i64> {
    let J::Number(n) = j else { return None };
    n.parse().ok().filter(|t| (0..=LAST_SECOND).contains(t))
}
fn rows(j: &J, max: usize) -> Option<&[J]> {
    match j {
        J::Array(v) if v.len() <= max => Some(v),
        _ => None,
    }
}
fn month(j: &J) -> Option<(String, Month)> {
    let s = token(j)?;
    let (y, m) = s.split_once('-')?;
    let month = Month::new(y.parse().ok()?, m.parse().ok()?).ok()?;
    (month.to_string() == s).then(|| (s.to_owned(), month))
}
fn jurisdiction(j: &J) -> Option<JurisdictionalBasis> {
    [JurisdictionalBasis::IcaOil, JurisdictionalBasis::CerOil]
        .into_iter()
        .find(|v| j.as_str() == Some(v.as_str()))
}

fn segment(j: &J) -> Option<(String, Segment)> {
    let m = fields(
        j,
        &[
            "id",
            "system",
            "inside_diameter_inches",
            "length_miles",
            "flow_bbl_per_hour",
        ],
    )?;
    let size = |k: &str| amount(&m[k]).filter(|v| v.is_positive());
    Some((
        prefixed(&m["id"], "SEG-")?,
        Segment {
            system: prefixed(&m["system"], "SYS-")?,
            diameter_inches: size("inside_diameter_inches")?,
            length_miles: size("length_miles")?,
            flow_bbl_per_hour: size("flow_bbl_per_hour")?,
        },
    ))
}

fn rule(j: &J) -> Option<ApportionmentRule> {
    let m = fields(
        j,
        &[
            "id",
            "tariff",
            "clause",
            "jurisdiction",
            "new_shipper_pool_share",
            "new_shipper_cap_share",
            "unused_new_to_regular",
            "unused_regular_to_new",
            "history_accrues_from",
        ],
    )?;
    Some(ApportionmentRule {
        rule_id: name(&m["id"])?,
        tariff_ref: name(&m["tariff"])?,
        clause_citation: name(&m["clause"])?,
        jurisdictional_basis: jurisdiction(&m["jurisdiction"])?,
        phi: amount(&m["new_shipper_pool_share"])?,
        kappa: amount(&m["new_shipper_cap_share"])?,
        new_pool_volume_override: None,
        new_cap_volume_override: None,
        unused_new_to_regular: flag(&m["unused_new_to_regular"])?,
        unused_regular_to_new: flag(&m["unused_regular_to_new"])?,
        accrual_basis: match m["history_accrues_from"].as_str()? {
            "shipments" => HistoryAccrualBasis::Shipments,
            "allocations" => HistoryAccrualBasis::Allocations,
            _ => return None,
        },
    })
}

// The plan lists tenders the carrier has accepted into the month. A tender that
// fails credit or quality review belongs outside the plan, so it cannot be
// given capacity here with the reason left out of the answer.
fn nomination(j: &J, segment: &str, month: Month, tariff: &str) -> Option<LiquidsNomination> {
    let m = fields(
        j,
        &[
            "id",
            "shipper",
            "origin",
            "destination",
            "grade",
            "submitted_bbl",
            "verified_bbl",
            "committed",
            "agreement",
            "jurisdiction",
            "clause",
            "rate_on_file",
            "received_unix_secs",
        ],
    )?;
    Some(LiquidsNomination {
        nomination_id: prefixed(&m["id"], "lnm_")?,
        shipper_id: name(&m["shipper"])?,
        month,
        nomination_month: None,
        forbidden_gas_cycle: None,
        origin: name(&m["origin"])?,
        destination: name(&m["destination"])?,
        route_segments: vec![segment.to_owned()],
        receiving_terminal: None,
        grade: name(&m["grade"])?,
        submitted_volume: amount(&m["submitted_bbl"])?,
        verified_volume: match &m["verified_bbl"] {
            J::Null => None,
            v => Some(amount(v)?),
        },
        committed: flag(&m["committed"])?,
        jurisdictional_basis: jurisdiction(&m["jurisdiction"])?,
        agreement_ref: maybe(&m["agreement"])?,
        tariff_ref: tariff.to_owned(),
        clause_citation: name(&m["clause"])?,
        timestamp_unix_secs: second(&m["received_unix_secs"])?,
        creditworthy: true,
        in_spec: true,
        rate_on_file: flag(&m["rate_on_file"])?,
    })
}

fn history(j: &J) -> Option<ShipperHistory> {
    let m = fields(
        j,
        &[
            "id",
            "shipper",
            "base_period",
            "shipments_bbl",
            "status",
            "transferred_from",
            "transfer_restricted",
            "transfer_approved",
        ],
    )?;
    Some(ShipperHistory {
        history_id: prefixed(&m["id"], "hst_")?,
        shipper_id: name(&m["shipper"])?,
        base_period: name(&m["base_period"])?,
        shipments: amount(&m["shipments_bbl"]).filter(|v| v.numerator() >= 0)?,
        status: [ShipperStatus::Regular, ShipperStatus::New]
            .into_iter()
            .find(|v| m["status"].as_str() == Some(v.as_str()))?,
        status_change_date: None,
        transfer_restricted: flag(&m["transfer_restricted"])?,
        transferred_from: maybe(&m["transferred_from"])?,
        transfer_approved: flag(&m["transfer_approved"])?,
    })
}

fn proration(j: &J) -> Option<((String, String), Proration)> {
    let m = fields(
        j,
        &[
            "segment",
            "month",
            "capacity_bbl",
            "rule",
            "nominations",
            "histories",
        ],
    )?;
    let segment = name(&m["segment"])?;
    let (label, month) = month(&m["month"])?;
    let rule = rule(&m["rule"])?;
    let mut nominations = Vec::new();
    let mut ids = BTreeSet::new();
    for row in rows(&m["nominations"], 512)? {
        let n = nomination(row, &segment, month, &rule.tariff_ref)?;
        if !ids.insert(n.nomination_id.clone()) {
            return None;
        }
        nominations.push(n);
    }
    let mut histories = BTreeMap::new();
    for row in rows(&m["histories"], 512)? {
        let h = history(row)?;
        if histories.insert(h.shipper_id.clone(), h).is_some() {
            return None;
        }
    }
    let capacity = amount(&m["capacity_bbl"])?;
    Some((
        (segment, label),
        Proration {
            month,
            capacity,
            rule,
            nominations,
            histories,
        },
    ))
}

fn batch(j: &J) -> Option<(String, (String, Batch))> {
    let m = fields(
        j,
        &[
            "id",
            "segment",
            "shipper",
            "grade",
            "volume_bbl",
            "origin",
            "destination",
            "tendered_unix_secs",
            "delivery_ticket",
        ],
    )?;
    let id = prefixed(&m["id"], "btch_")?;
    let batch = Batch {
        batch_id: id.clone(),
        shipper_id: name(&m["shipper"])?,
        grade: name(&m["grade"])?,
        volume_bbl: amount(&m["volume_bbl"]).filter(|v| v.is_positive())?,
        basis: LiqBasis::Gsv60F,
        origin: name(&m["origin"])?,
        destination: name(&m["destination"])?,
        tender_time_unix_secs: second(&m["tendered_unix_secs"])?,
        sequence_position: 0,
        head_mile: Q::ZERO,
        tail_mile: Q::ZERO,
        delivery_time_unix_secs: None,
        delivery_ticket_legal_fact_id: maybe(&m["delivery_ticket"])?,
        tracking_evidence_class: "synthetic".into(),
    };
    Some((id, (name(&m["segment"])?, batch)))
}

fn pumping(j: &J) -> Option<((String, String), Pumping)> {
    let m = fields(
        j,
        &[
            "id",
            "segment",
            "period",
            "tariff",
            "clause",
            "tenders_open_unix_secs",
            "tenders_close_unix_secs",
            "grades",
        ],
    )?;
    let mut grades = Vec::new();
    for row in rows(&m["grades"], 64)? {
        let g = fields(row, &["grade", "minimum_bbl"])?;
        let minimum = amount(&g["minimum_bbl"]).filter(|v| v.is_positive())?;
        grades.push((name(&g["grade"])?, minimum));
    }
    let cycle = Pumping {
        id: prefixed(&m["id"], "cyc_")?,
        tariff: name(&m["tariff"])?,
        clause: name(&m["clause"])?,
        opens: second(&m["tenders_open_unix_secs"])?,
        closes: second(&m["tenders_close_unix_secs"])?,
        grades,
    };
    let slot = (name(&m["segment"])?, month(&m["period"])?.0);
    (cycle.opens < cycle.closes && !cycle.grades.is_empty()).then_some((slot, cycle))
}

struct Bases {
    registry: Registry,
    barrel: BasisId,
    kilogram: BasisId,
    density: BasisId,
    rounding: RoundingRule,
}

fn bases() -> Option<Bases> {
    let source = || {
        Source::new(
            "synthetic:liquids-plan",
            hash(b"fpline.synthetic-liquids/1"),
        )
        .ok()
    };
    let [barrel, kilogram, density] =
        ["BASE-GSV60F-BBL", "SI", "BASE-DENS-GSV60F"].map(|id| BasisId::parse(id).ok());
    let (barrel, kilogram, density) = (barrel?, kilogram?, density?);
    let rounding = RoundingRule::new(
        RuleId::parse("ROUND-HALF-UP").ok()?,
        RoundingMode::HalfUp,
        source()?,
    )
    .ok()?;
    let gsv = LiqBasis::Gsv60F;
    let basis = [
        (&barrel, Unit::Barrel, BasisDefinition::Liquid(gsv)),
        (&kilogram, Unit::Kilogram, BasisDefinition::Mass),
        (
            &density,
            Unit::KgPerCubicMetre,
            BasisDefinition::Density(gsv),
        ),
    ]
    .into_iter()
    .map(|(id, unit, definition)| BasisRow::new(id.clone(), unit, definition, source()?).ok())
    .collect::<Option<Vec<_>>>()?;
    let registry = Registry::new(basis, vec![rounding.clone()]).ok()?;
    Some(Bases {
        registry,
        barrel,
        kilogram,
        density,
        rounding,
    })
}

fn schedule(j: &J, bases: &Bases) -> Option<QualitySchedule> {
    let kind = j.get("kind")?.as_str()?;
    if kind == "unfiled" {
        let m = fields(j, &["kind", "reason"])?;
        return Some(QualitySchedule::UnfiledMethod {
            reason: name(&m["reason"])?,
        });
    }
    let extra: &[&str] = match kind {
        "linear_sulfur" => &[],
        "density_and_sulfur" => &[
            "reference_density_kg_m3",
            "per_kg_m3",
            "reference_sulfur_pct",
        ],
        "tiered_sulfur" => &["threshold_sulfur_pct", "per_excess_pct_squared"],
        _ => return None,
    };
    let mut keys = vec!["kind", "clause", "currency", "per", "per_sulfur_pct"];
    keys.extend(extra);
    let m = fields(j, &keys)?;
    let tariff_clause = name(&m["clause"])?;
    let ccy: Ccy = m["currency"].as_str()?.parse().ok()?;
    let billing_basis = match m["per"].as_str()? {
        "barrel" => BillingBasis::PerBarrel {
            basis: bases.barrel.clone(),
        },
        "kilogram" => BillingBasis::PerKilogram {
            basis: bases.kilogram.clone(),
        },
        _ => return None,
    };
    let sulfur = amount(&m["per_sulfur_pct"])?;
    Some(match kind {
        "linear_sulfur" => QualitySchedule::LinearSulfur {
            tariff_clause,
            ccy,
            billing_basis,
            dollars_per_1pct_sulfur: sulfur,
        },
        "density_and_sulfur" => QualitySchedule::DensityAndSulfurVector {
            tariff_clause,
            ccy,
            billing_basis,
            ref_density_kg_m3: amount(&m["reference_density_kg_m3"])?,
            dollars_per_kg_m3: amount(&m["per_kg_m3"])?,
            ref_sulfur_pct: amount(&m["reference_sulfur_pct"])?,
            dollars_per_1pct_sulfur: sulfur,
        },
        _ => QualitySchedule::NonlinearTieredSulfur {
            tariff_clause,
            ccy,
            billing_basis,
            base_dollars_per_1pct: sulfur,
            threshold_pct: amount(&m["threshold_sulfur_pct"])?,
            excess_quadratic_dollars_per_pct2: amount(&m["per_excess_pct_squared"])?,
        },
    })
}

fn zero_sum(j: &J) -> Option<ZeroSumDeclaration> {
    Some(match j.get("kind")?.as_str()? {
        "pool_balancing" => {
            fields(j, &["kind"])?;
            ZeroSumDeclaration::PoolBalancingAdditiveMeasure
        }
        "undeclared" => {
            fields(j, &["kind"])?;
            ZeroSumDeclaration::Undeclared
        }
        "residual_key" => {
            let m = fields(j, &["kind", "key", "clause"])?;
            ZeroSumDeclaration::CitedResidualKey {
                residual_key: name(&m["key"])?,
                tariff_clause: name(&m["clause"])?,
            }
        }
        "named_bearer" => {
            let m = fields(j, &["kind", "bearer", "clause"])?;
            ZeroSumDeclaration::NonZeroSumNamedBearer {
                bearer: name(&m["bearer"])?,
                tariff_clause: name(&m["clause"])?,
            }
        }
        _ => return None,
    })
}

fn bank(j: &J, bases: &Bases) -> Option<(String, Bank)> {
    let m = fields(j, &["system", "month", "schedule", "zero_sum", "tenders"])?;
    let mut assays = Vec::new();
    let mut shippers = BTreeSet::new();
    for row in rows(&m["tenders"], 512)? {
        let t = fields(
            row,
            &[
                "shipper",
                "assay",
                "supersedes_assay",
                "volume_bbl",
                "density_kg_m3",
                "sulfur_mass_fraction",
            ],
        )?;
        let assay = Assay {
            shipper: name(&t["shipper"])?,
            id: prefixed(&t["assay"], "asy_")?,
            supersedes: maybe(&t["supersedes_assay"])?,
            volume: amount(&t["volume_bbl"])?,
            density: amount(&t["density_kg_m3"])?,
            sulfur: amount(&t["sulfur_mass_fraction"])?,
        };
        // Settlement entries are keyed by shipper. A repeat would replace one.
        if !shippers.insert(assay.shipper.clone()) {
            return None;
        }
        assays.push(assay);
    }
    Some((
        month(&m["month"])?.0,
        Bank {
            system: prefixed(&m["system"], "SYS-")?,
            assays,
            schedule: schedule(&m["schedule"], bases)?,
            zero_sum: zero_sum(&m["zero_sum"])?,
        },
    ))
}

fn owner(j: &J) -> Option<TitleOwner> {
    let m = fields(j, &["class", "holders"])?;
    let mut ids = rows(&m["holders"], 16)?
        .iter()
        .map(name)
        .collect::<Option<Vec<_>>>()?;
    if m["class"].as_str()? == "shared" {
        return (ids.len() > 1).then_some(TitleOwner::Shared(ids));
    }
    let id = ids.pop().filter(|_| ids.is_empty())?;
    Some(match m["class"].as_str()? {
        "shipper" => TitleOwner::Shipper(id),
        "carrier" => TitleOwner::Carrier(id),
        "affiliate" => TitleOwner::Affiliate(id),
        "joint_venture" => TitleOwner::JointVenture(id),
        _ => return None,
    })
}

fn fill(j: &J) -> Option<(String, Fill)> {
    let m = fields(
        j,
        &[
            "segment",
            "tank_heel_bbl",
            "valuation_basis",
            "lots",
            "exits",
        ],
    )?;
    let mut lots = Vec::new();
    let mut ids = BTreeSet::new();
    for row in rows(&m["lots"], 512)? {
        let l = fields(
            row,
            &[
                "id",
                "owner",
                "custodian",
                "quantity_bbl",
                "grade",
                "funded_by",
                "accounting_policy",
                "clause",
                "tariff_cap_bbl",
                "rate_base_treatment",
                "booked_as_carrier_revenue",
            ],
        )?;
        let lot = LinefillLot {
            lot_id: name(&l["id"])?,
            owner: owner(&l["owner"])?,
            custodian: name(&l["custodian"])?,
            quantity_bbl: amount(&l["quantity_bbl"])?,
            basis: LiqBasis::Gsv60F,
            grade: name(&l["grade"])?,
            funded_by: name(&l["funded_by"])?,
            accounting_policy: name(&l["accounting_policy"])?,
            tariff_clause: name(&l["clause"])?,
            tariff_cap_bbl: match &l["tariff_cap_bbl"] {
                J::Null => None,
                v => Some(amount(v)?),
            },
            return_obligation: None,
            rate_base_treatment_asserted: flag(&l["rate_base_treatment"])?,
            booked_as_carrier_revenue: flag(&l["booked_as_carrier_revenue"])?,
        };
        if !ids.insert(lot.lot_id.clone()) {
            return None;
        }
        lots.push(lot);
    }
    let mut exits = Vec::new();
    for row in rows(&m["exits"], 64)? {
        let e = fields(row, &["shipper", "date", "clause"])?;
        let raw = token(&e["date"])?;
        let date: CivilDate = raw.parse().ok()?;
        if date.to_string() != raw {
            return None;
        }
        exits.push((name(&e["shipper"])?, date, name(&e["clause"])?));
    }
    Some((
        name(&m["segment"])?,
        Fill {
            heel: amount(&m["tank_heel_bbl"])?,
            valuation: name(&m["valuation_basis"])?,
            lots,
            exits,
        },
    ))
}

fn table<K: Ord, V>(
    j: &J,
    max: usize,
    read: impl Fn(&J) -> Option<(K, V)>,
) -> Option<BTreeMap<K, V>> {
    let mut out = BTreeMap::new();
    for row in rows(j, max)? {
        let (k, v) = read(row)?;
        if out.insert(k, v).is_some() {
            return None;
        }
    }
    Some(out)
}

fn read(raw: &[u8], world: WorldId, digest: Digest) -> Option<Plan> {
    let J::Object(mut root) = json::parse(raw).ok()? else {
        return None;
    };
    // A plan written before cycles were served has no such table.
    let cycles = root
        .remove("cycles")
        .unwrap_or_else(|| J::Array(Vec::new()));
    let root = J::Object(root);
    let m = fields(
        &root,
        &[
            "schema",
            "world",
            "clock_unix_secs",
            "segments",
            "prorations",
            "batches",
            "quality_banks",
            "linefill",
        ],
    )?;
    if m["schema"].as_str()? != "fpline.synthetic-liquids/1"
        || m["world"].as_str()? != world.to_string()
    {
        return None;
    }
    let units = bases()?;
    let plan = Plan {
        world,
        digest,
        clock: second(&m["clock_unix_secs"])?,
        segments: table(&m["segments"], 128, segment)?,
        prorations: table(&m["prorations"], 480, proration)?,
        batches: table(&m["batches"], 4096, batch)?,
        cycles: table(&cycles, 480, pumping)?,
        banks: table(&m["quality_banks"], 480, |j| bank(j, &units))?,
        fills: table(&m["linefill"], 128, fill)?,
    };
    let connected = {
        let known = |id: &String| plan.segments.contains_key(id);
        !plan.segments.is_empty()
            && plan.prorations.keys().all(|(id, _)| known(id))
            && plan.batches.values().all(|(id, _)| known(id))
            && plan.cycles.keys().all(|(id, _)| known(id))
            && plan.fills.keys().all(known)
            && plan
                .banks
                .values()
                .all(|b| plan.segments.values().any(|s| s.system == b.system))
    };
    connected.then_some(plan)
}

// Pipe volumes carry pi to eighteen digits, so an exact fraction alone is
// unreadable. The decimal is the same number rounded half up.
fn number(q: Q, scale: u8) -> Result<J, BatchError> {
    Ok(J::Object(Map::from([
        ("exact".into(), J::string(format_rational(q))),
        ("decimal".into(), J::string(format_rat_scaled(q, scale)?)),
    ])))
}
fn optional(s: &Option<String>) -> J {
    s.as_ref().map_or(J::Null, J::string)
}
fn time(t: i64) -> J {
    J::Number(t.to_string())
}
fn utc(t: i64) -> Option<String> {
    let day = CivilDate::from_unix_days(t.div_euclid(86_400)).ok()?;
    let s = t.rem_euclid(86_400);
    Some(format!(
        "{day}T{:02}:{:02}:{:02}Z",
        s / 3600,
        s / 60 % 60,
        s % 60
    ))
}

pub(crate) enum Refusal {
    Query(&'static str),
    Missing(&'static str, &'static str),
    Domain(BatchError),
}
pub(crate) const NO_PLAN: Refusal = Refusal::Missing(
    "MissingLiquidsPlan",
    "No synthetic liquids plan is installed for this world.",
);
impl Refusal {
    pub(crate) fn parts(self) -> (u16, &'static str, String, ExitCode) {
        match self {
            Self::Query(why) => (201, "InvalidBatchQuery", why.into(), ExitCode::Usage),
            Self::Missing(title, why) => (201, title, why.into(), ExitCode::DomainLaw),
            Self::Domain(e) => (
                e.refusal_code(),
                e.refusal_title(),
                e.to_string(),
                ExitCode::DomainLaw,
            ),
        }
    }
}
impl From<BatchError> for Refusal {
    fn from(e: BatchError) -> Self {
        Self::Domain(e)
    }
}
type Answer = Result<(Map, String), Refusal>;

impl Plan {
    pub(crate) fn digest(&self) -> Digest {
        self.digest
    }

    pub(crate) fn system(&self, segment: &str) -> Option<&str> {
        self.segments.get(segment).map(|s| s.system.as_str())
    }

    fn flow(&self, segment: &str) -> Result<SegmentFlowSpec, BatchError> {
        let line = &self.segments[segment];
        Ok(SegmentFlowSpec {
            segment_id: segment.to_owned(),
            basis: LiqBasis::Gsv60F,
            length: line.length_miles,
            area_vol_per_len: pipe_linefill_bbl_per_mile_exact(line.diameter_inches)?,
            flow_rate_vol_per_time: line.flow_bbl_per_hour,
            time_unit: "hours".into(),
            seconds_per_time_unit: 3600,
        })
    }

    pub(crate) fn apportionment(&self, args: &Map) -> Answer {
        let (id, label) = (text(args, "seg")?, text(args, "month")?);
        let p = self
            .prorations
            .get(&(id.to_owned(), label.to_owned()))
            .ok_or(Refusal::Missing(
                "MissingProration",
                "No such segment and month in the pinned plan.",
            ))?;
        let event = apportion_segment(
            id,
            p.month,
            p.capacity,
            &p.rule,
            &p.nominations,
            &p.histories,
        )?;
        let mut shippers = Vec::new();
        for a in event.allocations.values() {
            let verified = p
                .nominations
                .iter()
                .any(|n| n.nomination_id == a.nomination_id && n.verified_volume.is_some());
            shippers.push(J::Object(Map::from([
                ("shipper".into(), J::string(&a.shipper_id)),
                ("nomination".into(), J::string(&a.nomination_id)),
                ("status".into(), J::string(a.effective_status.as_str())),
                ("submitted_bbl".into(), number(a.submitted_volume, 2)?),
                ("verified".into(), J::Bool(verified)),
                ("tendered_bbl".into(), number(a.verified_volume, 2)?),
                ("awarded_bbl".into(), number(a.awarded_volume, 2)?),
                ("limited_by".into(), optional(&a.limiting_resource)),
                ("clause".into(), J::string(&a.clause_citation)),
            ])));
        }
        let cut = event.apportionment_pct;
        let percent = format_rat_scaled(
            cut.checked_mul(Q::from_integer(100))
                .map_err(BatchError::from)?,
            2,
        )?;
        let human = format!(
            "Synthetic {id} {label}: {} bbl tendered against {} bbl of capacity. Clause {} awards {} bbl, a {percent}% cut.",
            format_rat_scaled(event.total_nominated, 0)?,
            format_rat_scaled(event.capacity, 0)?,
            event.clause_citation,
            format_rat_scaled(event.total_awarded, 0)?,
        );
        let data = Map::from([
            ("apportionment".into(), J::string(&event.event_id)),
            ("segment".into(), J::string(id)),
            ("system".into(), J::string(&self.segments[id].system)),
            ("month".into(), J::string(label)),
            ("rule".into(), J::string(&event.rule_id)),
            ("tariff".into(), J::string(&p.rule.tariff_ref)),
            ("clause".into(), J::string(&event.clause_citation)),
            (
                "jurisdiction".into(),
                J::string(p.rule.jurisdictional_basis.as_str()),
            ),
            ("capacity_bbl".into(), number(event.capacity, 2)?),
            ("tendered_bbl".into(), number(event.total_nominated, 2)?),
            ("awarded_bbl".into(), number(event.total_awarded, 2)?),
            ("new_shipper_pool_bbl".into(), number(event.new_pool, 2)?),
            ("regular_pool_bbl".into(), number(event.regular_pool, 2)?),
            ("cut_fraction".into(), number(cut, 6)?),
            (
                "identity_swap_passed".into(),
                J::Bool(event.identity_swap_self_check_passed),
            ),
            ("shippers".into(), J::Array(shippers)),
            ("result_digest".into(), J::string(event.digest.to_hex())),
        ]);
        Ok((data, human))
    }

    pub(crate) fn cycle(&self, args: &Map) -> Answer {
        let (id, label) = (text(args, "seg")?, text(args, "period")?);
        let c = self
            .cycles
            .get(&(id.to_owned(), label.to_owned()))
            .ok_or(Refusal::Missing(
                "MissingCycle",
                "No pumping cycle for that segment and month in the pinned plan.",
            ))?;
        // The plan cannot leave a tender out: every batch in the window is a candidate.
        let candidates: Vec<Batch> = self
            .batches
            .values()
            .filter(|(segment, b)| {
                segment == id && (c.opens..c.closes).contains(&b.tender_time_unix_secs)
            })
            .map(|(_, b)| b.clone())
            .collect();
        if candidates.is_empty() {
            return Err(Refusal::Missing(
                "EmptyCycle",
                "No batch was tendered on that segment while the cycle was open.",
            ));
        }
        let s = handle_cycle_prepare(
            Cycle {
                cycle_id: c.id.clone(),
                segment_id: id.to_owned(),
                period: format!("NM{label}"),
                grade_sequence: c.grades.iter().map(|(grade, _)| grade.clone()).collect(),
                minimum_batch_sizes_bbl: c.grades.iter().cloned().collect(),
            },
            &candidates,
            &self.flow(id)?,
        )?;
        let mut grades = Vec::new();
        for (grade, minimum) in &c.grades {
            grades.push(J::Object(Map::from([
                ("grade".into(), J::string(grade)),
                ("minimum_bbl".into(), number(*minimum, 2)?),
            ])));
        }
        let mut batches = Vec::new();
        for b in &s.batches {
            batches.push(J::Object(Map::from([
                (
                    "sequence".into(),
                    J::unsigned(u64::from(b.sequence_position)),
                ),
                ("batch".into(), J::string(&b.batch_id)),
                ("shipper".into(), J::string(&b.shipper_id)),
                ("grade".into(), J::string(&b.grade)),
                ("volume_bbl".into(), number(b.volume_bbl, 2)?),
                ("tendered_unix_secs".into(), time(b.tender_time_unix_secs)),
            ])));
        }
        let human = format!(
            "Synthetic {id} {label} cycle {}: {} batches, {} bbl, pumped in the order {} under clause {}.",
            c.id,
            batches.len(),
            format_rat_scaled(s.total_volume_bbl, 0)?,
            s.cycle.grade_sequence.join(", "),
            c.clause,
        );
        let data = Map::from([
            ("cycle".into(), J::string(&c.id)),
            ("segment".into(), J::string(id)),
            ("system".into(), J::string(&self.segments[id].system)),
            ("period".into(), J::string(label)),
            ("tariff".into(), J::string(&c.tariff)),
            ("clause".into(), J::string(&c.clause)),
            ("tenders_open_unix_secs".into(), time(c.opens)),
            ("tenders_close_unix_secs".into(), time(c.closes)),
            ("grades".into(), J::Array(grades)),
            ("batches".into(), J::Array(batches)),
            ("total_bbl".into(), number(s.total_volume_bbl, 2)?),
            ("result_digest".into(), J::string(s.digest.to_hex())),
        ]);
        Ok((data, human))
    }

    fn position(&self, args: &Map) -> Answer {
        let id = text(args, "batch_id")?;
        let (segment, batch) = self.batches.get(id).ok_or(Refusal::Missing(
            "MissingBatch",
            "No such batch in the pinned plan.",
        ))?;
        let at = match args.get("at_unix_secs") {
            None => self.clock,
            Some(v) => second(v).ok_or(Refusal::Query(
                "Give --at-unix-secs as whole seconds from 1970 through 9999.",
            ))?,
        };
        let line = &self.segments[segment];
        let p = handle_batch_position_show(batch, &self.flow(segment)?, at)?;
        let state = if at < batch.tender_time_unix_secs {
            "not_tendered"
        } else if cmp_rational(p.head_position, line.length_miles).is_lt() {
            "in_transit"
        } else if cmp_rational(p.tail_position, line.length_miles).is_lt() {
            "arriving"
        } else {
            "arrived"
        };
        let eta =
            utc(p.eta_unix_secs).ok_or(Refusal::Query("The arrival falls after year 9999."))?;
        let head = format_rat_scaled(p.head_position, 1)?;
        let miles = format_rat_scaled(line.length_miles, 1)?;
        let human = match state {
            "not_tendered" => {
                format!("Synthetic {id} has not entered {segment} yet. Computed arrival {eta}.")
            }
            "in_transit" => format!(
                "Synthetic {id} is {head} of {miles} miles along {segment}. Computed arrival {eta}."
            ),
            "arriving" => format!(
                "Synthetic {id} is arriving at the end of {segment}. Its head arrived {eta}."
            ),
            _ => format!("Synthetic {id} has cleared {segment}. Its head arrived {eta}."),
        };
        let data = Map::from([
            ("batch".into(), J::string(id)),
            ("segment".into(), J::string(segment)),
            ("system".into(), J::string(&line.system)),
            ("shipper".into(), J::string(&batch.shipper_id)),
            ("grade".into(), J::string(&batch.grade)),
            ("volume_bbl".into(), number(batch.volume_bbl, 2)?),
            ("segment_miles".into(), number(line.length_miles, 2)?),
            (
                "flow_bbl_per_hour".into(),
                number(line.flow_bbl_per_hour, 2)?,
            ),
            (
                "tendered_unix_secs".into(),
                time(batch.tender_time_unix_secs),
            ),
            ("at_unix_secs".into(), time(at)),
            ("state".into(), J::string(state)),
            ("head_mile".into(), number(p.head_position, 4)?),
            ("tail_mile".into(), number(p.tail_position, 4)?),
            ("transit_hours".into(), number(p.arrival_duration_units, 4)?),
            ("eta_unix_secs".into(), time(p.eta_unix_secs)),
            ("eta_utc".into(), J::string(eta)),
            ("model".into(), J::string("constant_flow")),
            (
                "delivery_ticket".into(),
                optional(&p.delivery_ticket_legal_fact_id),
            ),
            ("result_digest".into(), J::string(p.digest.to_hex())),
        ]);
        Ok((data, human))
    }

    fn quality_bank(&self, args: &Map) -> Answer {
        let label = text(args, "month")?;
        let bank = self.banks.get(label).ok_or(Refusal::Missing(
            "MissingQualityBank",
            "No quality bank for that month in the pinned plan.",
        ))?;
        let units = bases().ok_or(Refusal::Missing(
            "MissingUnitBasis",
            "The liquid unit bases could not be built.",
        ))?;
        let tenders = bank
            .assays
            .iter()
            .map(|a| {
                QualityTender::from_bbl_density_sulfur(
                    &a.shipper,
                    &a.id,
                    a.supersedes.clone(),
                    a.volume,
                    a.density,
                    a.sulfur,
                    LiqBasis::Gsv60F,
                    units.barrel.clone(),
                    units.kilogram.clone(),
                    units.density.clone(),
                    &units.registry,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let s = handle_qbank_show(
            label,
            &tenders,
            &bank.schedule,
            bank.zero_sum.clone(),
            &units.rounding,
        )?;
        let currency = s.sum_qb_money.ccy().code();
        let minor = |v: i128| J::string(v.to_string());
        let mut entries = Vec::new();
        for e in s.entries.values() {
            entries.push(J::Object(Map::from([
                ("entry".into(), J::string(&e.entry_id)),
                ("shipper".into(), J::string(&e.shipper_id)),
                ("assay".into(), J::string(&e.assay_id)),
                ("supersedes_assay".into(), optional(&e.supersedes_assay_id)),
                ("volume_bbl".into(), number(e.std_volume_bbl, 2)?),
                ("density_kg_m3".into(), number(e.density_kg_m3, 2)?),
                ("api_gravity".into(), number(e.api_60f, 2)?),
                (
                    "sulfur_mass_fraction".into(),
                    number(e.sulfur_mass_fraction, 6)?,
                ),
                ("billed_by".into(), J::string(&e.billing_kind)),
                (
                    "value_against_blend".into(),
                    number(e.value_differential_major, 6)?,
                ),
                ("adjustment_minor".into(), minor(e.adjustment.minor())),
            ])));
        }
        let (kind, holder, clause) = match &s.zero_sum_case {
            ZeroSumDeclaration::PoolBalancingAdditiveMeasure => ("pool_balancing", None, None),
            ZeroSumDeclaration::Undeclared => ("undeclared", None, None),
            ZeroSumDeclaration::CitedResidualKey {
                residual_key,
                tariff_clause,
            } => ("residual_key", Some(residual_key), Some(tariff_clause)),
            ZeroSumDeclaration::NonZeroSumNamedBearer {
                bearer,
                tariff_clause,
            } => ("named_bearer", Some(bearer), Some(tariff_clause)),
        };
        let text = |v: Option<&String>| v.map_or(J::Null, J::string);
        let b = &s.physical_blend;
        let net = format_rat_scaled(s.sum_qb_exact_major, 2)?;
        let human = format!(
            "Synthetic {label} quality bank: {} bbl blend at {} API and {}% sulfur. Adjustments across {} shippers net to {net} {currency}.",
            format_rat_scaled(b.total_std_volume_bbl, 0)?,
            format_rat_scaled(b.blend_api_60f, 2)?,
            format_rat_scaled(
                b.blend_sulfur_mass_fraction
                    .checked_mul(Q::from_integer(100))
                    .map_err(BatchError::from)?,
                4
            )?,
            entries.len(),
        );
        let data = Map::from([
            ("system".into(), J::string(&bank.system)),
            ("month".into(), J::string(label)),
            ("clause".into(), J::string(&s.tariff_clause)),
            (
                "blend".into(),
                J::Object(Map::from([
                    ("volume_bbl".into(), number(b.total_std_volume_bbl, 2)?),
                    ("mass_kg".into(), number(b.total_mass_kg, 2)?),
                    ("sulfur_mass_kg".into(), number(b.total_sulfur_mass_kg, 2)?),
                    ("density_kg_m3".into(), number(b.blend_density_kg_m3, 2)?),
                    ("api_gravity".into(), number(b.blend_api_60f, 2)?),
                    (
                        "sulfur_mass_fraction".into(),
                        number(b.blend_sulfur_mass_fraction, 6)?,
                    ),
                ])),
            ),
            ("entries".into(), J::Array(entries)),
            ("currency".into(), J::string(currency)),
            ("net".into(), number(s.sum_qb_exact_major, 6)?),
            ("net_minor".into(), minor(s.sum_qb_money.minor())),
            (
                "entries_net_minor".into(),
                minor(s.sum_qb_entries_money.minor()),
            ),
            (
                "residual".into(),
                J::Object(Map::from([
                    ("kind".into(), J::string(kind)),
                    ("holder".into(), text(holder)),
                    ("clause".into(), text(clause)),
                ])),
            ),
            ("result_digest".into(), J::string(s.digest.to_hex())),
        ]);
        Ok((data, human))
    }

    fn linefill(&self, args: &Map) -> Answer {
        let pick = |k: &str| args.contains_key(k).then(|| text(args, k)).transpose();
        let (shipper, only) = (pick("shipper")?, pick("seg")?);
        let mut segments = Vec::new();
        let mut total = Q::ZERO;
        let mut count = 0_usize;
        for (id, fill) in self
            .fills
            .iter()
            .filter(|(id, _)| only.is_none_or(|s| s == id.as_str()))
        {
            let line = &self.segments[id];
            let pipe = Q::from_integer(pipe_linefill_whole_bbl(
                line.diameter_inches,
                line.length_miles,
            )?);
            let mut record = LinefillRecord::build_validated(
                id,
                LiqBasis::Gsv60F,
                pipe,
                fill.heel,
                &fill.valuation,
                fill.lots.clone(),
            )?;
            for (who, date, clause) in &fill.exits {
                record.process_shipper_exit(who, *date, clause)?;
            }
            let view = handle_linefill_show(&record, shipper)?;
            if view.matching_lots.is_empty() {
                continue;
            }
            let mut lots = Vec::new();
            for l in &view.matching_lots {
                total = total
                    .checked_add(l.quantity_bbl)
                    .map_err(BatchError::from)?;
                count += 1;
                let holders: Vec<J> = match &l.owner {
                    TitleOwner::Shared(ids) => ids.iter().map(J::string).collect(),
                    TitleOwner::Shipper(id)
                    | TitleOwner::Carrier(id)
                    | TitleOwner::Affiliate(id)
                    | TitleOwner::JointVenture(id) => vec![J::string(id)],
                };
                lots.push(J::Object(Map::from([
                    ("lot".into(), J::string(&l.lot_id)),
                    ("owner_class".into(), J::string(l.owner.owner_class())),
                    ("holders".into(), J::Array(holders)),
                    ("custodian".into(), J::string(&l.custodian)),
                    ("quantity_bbl".into(), number(l.quantity_bbl, 2)?),
                    ("grade".into(), J::string(&l.grade)),
                    ("funded_by".into(), J::string(&l.funded_by)),
                    ("accounting_policy".into(), J::string(&l.accounting_policy)),
                    ("clause".into(), J::string(&l.tariff_clause)),
                    (
                        "return_obligation".into(),
                        match &l.return_obligation {
                            None => J::Null,
                            Some(o) => J::Object(Map::from([
                                ("obligation".into(), J::string(&o.obligation_id)),
                                ("exit_date".into(), J::string(o.exit_date.to_string())),
                                ("return_bbl".into(), number(o.quantity_bbl, 2)?),
                                (
                                    "replacement_bbl".into(),
                                    number(o.replacement_needed_bbl, 2)?,
                                ),
                                ("clause".into(), J::string(&o.tariff_clause)),
                            ])),
                        },
                    ),
                ])));
            }
            let mut columns = Map::new();
            for (k, v) in &view.owner_columns {
                columns.insert(k.clone(), number(*v, 2)?);
            }
            segments.push(J::Object(Map::from([
                ("linefill".into(), J::string(&view.linefill_id)),
                ("segment".into(), J::string(id)),
                ("system".into(), J::string(&line.system)),
                ("pipe_bbl".into(), number(record.physical_pipe_bbl, 2)?),
                (
                    "tank_heel_bbl".into(),
                    number(record.required_tank_heel_bbl, 2)?,
                ),
                ("required_bbl".into(), number(view.physical_total_bbl, 2)?),
                ("title_bbl".into(), J::Object(columns)),
                ("lots".into(), J::Array(lots)),
                (
                    "rate_base_treatment_asserted".into(),
                    J::Bool(view.rate_base_treatment_asserted),
                ),
                ("result_digest".into(), J::string(view.digest.to_hex())),
            ])));
        }
        if segments.is_empty() {
            return Err(Refusal::Missing(
                "MissingLinefill",
                "No title lot in the pinned plan matches that shipper and segment.",
            ));
        }
        let human = format!(
            "Synthetic linefill: {} title lots hold {} bbl{} across {} segments.",
            count,
            format_rat_scaled(total, 0)?,
            shipper.map_or_else(String::new, |s| format!(" for {s}")),
            segments.len(),
        );
        let data = Map::from([
            ("shipper".into(), shipper.map_or(J::Null, J::string)),
            ("matching_bbl".into(), number(total, 2)?),
            ("segments".into(), J::Array(segments)),
        ]);
        Ok((data, human))
    }
}

pub(crate) fn text<'a>(args: &'a Map, key: &str) -> Result<&'a str, Refusal> {
    args.get(key).and_then(token).ok_or(Refusal::Query(
        "Name the segment, month, batch or shipper as the pinned plan spells it.",
    ))
}

impl ServiceNode {
    pub fn install_liquids_plan(&mut self, raw: &[u8], pin: Digest) -> Result<(), &'static str> {
        let world = self.sessions.active_world().clone();
        if self.liquids_plan.is_some()
            || raw.len() > json::MAX_BYTES
            || hash(raw) != pin
            || !matches!(world, WorldId::Sim { .. } | WorldId::ShadowOperator { .. })
        {
            return Err(
                "expected a single pinned synthetic liquids plan in a simulation or operator shadow",
            );
        }
        let plan = read(raw, world, pin)
            .ok_or("invalid segment, nomination, batch, cycle, assay or title lot")?;
        if !self.batch_records_match(pin) {
            return Err("this data directory holds preparations made under another liquids plan");
        }
        self.liquids_plan = Some(plan);
        Ok(())
    }

    /// Whether a scheduler can prepare an apportionment or cycle on this node.
    #[must_use]
    pub fn has_simulated_liquids(&self) -> bool {
        self.liquids_plan
            .as_ref()
            .is_some_and(|p| matches!(p.world, WorldId::Sim { .. }))
    }

    pub(crate) fn liquids_for(&self, session: &VerifiedSession) -> Option<&Plan> {
        self.liquids_plan
            .as_ref()
            .filter(|p| p.world == session.world)
    }

    pub(crate) fn show_liquids(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &Map,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err(verb, &e);
        }
        let deny = |code, title: &str, why: &str, exit| {
            self.reply_refusal(verb, code, title, why, exit, vec![])
        };
        let allowed: &[&str] = match verb {
            "batch.apportionment.show" => &["seg", "month"],
            "batch.position.show" => &["batch_id", "at_unix_secs"],
            "batch.qbank.show" => &["month"],
            _ => &["shipper", "seg"],
        };
        if args.keys().any(|k| !allowed.contains(&k.as_str())) {
            return deny(
                201,
                "InvalidBatchQuery",
                "This read does not take that option.",
                ExitCode::Usage,
            );
        }
        let refuse = |refusal: Refusal| {
            let (code, title, why, exit) = refusal.parts();
            deny(code, title, &why, exit)
        };
        let Some(plan) = self.liquids_for(session) else {
            return refuse(NO_PLAN);
        };
        let answer = match verb {
            "batch.apportionment.show" => plan.apportionment(args),
            "batch.position.show" => plan.position(args),
            "batch.qbank.show" => plan.quality_bank(args),
            _ => plan.linefill(args),
        };
        let (mut data, mut human) = match answer {
            Ok(found) => found,
            Err(e) => return refuse(e),
        };
        if verb == "batch.apportionment.show" {
            let part = |k: &str| data[k].as_str().unwrap_or_default();
            let Ok(held) =
                self.held_apportionment(session, part("system"), part("segment"), part("month"))
            else {
                return deny(
                    542,
                    "EffectIntegrity",
                    "The retained preparations cannot be verified.",
                    ExitCode::Degraded,
                );
            };
            human.push_str(&match &held {
                Some(id) => format!(" You prepared it as {id}."),
                None => " You have nothing prepared for it.".into(),
            });
            data.insert("prepared".into(), J::Bool(held.is_some()));
            data.insert("effect_id".into(), held.map_or(J::Null, J::string));
        }
        data.extend([
            ("world".into(), J::string(plan.world.to_string())),
            ("plan_digest".into(), J::string(plan.digest.to_hex())),
            ("evidence_class".into(), J::string("synthetic")),
            ("knowledge_state".into(), J::string("derived")),
            ("binding".into(), J::Bool(false)),
        ]);
        self.reply_ok_latest(verb, data, human)
    }
}
