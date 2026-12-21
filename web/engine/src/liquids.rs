//! `fpline-batch`: apportionment, the quality bank and batches in a line.
use crate::{Answer, Args, Stop, json};
use fpline_batch::{
    ApportionmentRule, Batch, BatchError, BillingBasis, HistoryAccrualBasis, JurisdictionalBasis, LiquidsNomination,
    QualitySchedule, QualityTender, SegmentFlowSpec, ShipperHistory, ShipperStatus, ZeroSumDeclaration,
    api_gravity_from_density_kg_m3, apportion_segment, compare_volume_weighted_diagnostic, compute_physical_blend,
    evaluate_batch_position, format_rat_scaled, reject_api_mean_as_blend, settle_quality_bank,
};
use fpline_core::hash::hash;
use fpline_money::Ccy;
use fpline_time::Month;
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, LiqBasis, Rational, Registry, RoundingMode, RoundingRule, RuleId, Source, Unit,
};
use std::collections::BTreeMap;

fn stop(e: BatchError) -> Stop {
    Stop::refused(e.refusal_code(), e)
}
fn exact<E: std::fmt::Debug>(e: E) -> Stop {
    Stop::refused(None, format!("{e:?}"))
}
fn rat(n: i128, d: u128) -> Result<Rational, Stop> {
    Rational::new(n, d).map_err(exact)
}
fn fixed(r: Rational, scale: u8) -> Result<String, Stop> {
    Ok(json::text(&format_rat_scaled(r, scale).map_err(stop)?))
}

/// Arguments: capacity, new-shipper pool in per mille, per-shipper cap in per mille, then one shipper per
/// line as `id,regular|new,history,nominated`.
pub fn apportion(mut args: Args<'_>) -> Answer {
    let capacity: i128 = args.num()?;
    let phi: i128 = args.num()?;
    let kappa: i128 = args.num()?;
    let month = Month::new(2027, 3).map_err(exact)?;
    let rule = ApportionmentRule {
        rule_id: "rule_site_history_and_new_pool".into(),
        tariff_ref: "SYNTH-TARIFF".into(),
        clause_citation: "SYNTH-ITEM-14".into(),
        jurisdictional_basis: JurisdictionalBasis::IcaOil,
        phi: rat(phi, 1000)?,
        kappa: rat(kappa, 1000)?,
        new_pool_volume_override: None,
        new_cap_volume_override: None,
        unused_new_to_regular: true,
        unused_regular_to_new: false,
        accrual_basis: HistoryAccrualBasis::Shipments,
    };
    let mut noms = Vec::new();
    let mut history = BTreeMap::new();
    for line in args.rest() {
        let mut parts = line.split(',');
        let mut field = || parts.next().ok_or_else(|| Stop::bad("shipper row needs four fields"));
        let id = field()?.to_owned();
        let status = if field()? == "regular" { ShipperStatus::Regular } else { ShipperStatus::New };
        let past: i128 = field()?.parse().map_err(|_| Stop::bad("bad history"))?;
        let nominated: i128 = field()?.parse().map_err(|_| Stop::bad("bad nomination"))?;
        let volume = Rational::from_integer(nominated);
        noms.push(LiquidsNomination {
            nomination_id: format!("lnm_{id}"), shipper_id: id.clone(), month, nomination_month: None,
            forbidden_gas_cycle: None, origin: "ORG-1".into(), destination: "DST-1".into(),
            route_segments: vec!["SEG-1".into()], receiving_terminal: None, grade: "SYNTH".into(),
            submitted_volume: volume, verified_volume: Some(volume), committed: false,
            jurisdictional_basis: JurisdictionalBasis::IcaOil, agreement_ref: None, tariff_ref: "SYNTH-TARIFF".into(),
            clause_citation: "SYNTH-ITEM-14".into(), timestamp_unix_secs: 1_800_000_000, creditworthy: true,
            in_spec: true, rate_on_file: true,
        });
        if past > 0 {
            history.insert(id.clone(), ShipperHistory {
                history_id: format!("hst_{id}"), shipper_id: id, base_period: "2026-03..2027-02".into(),
                shipments: Rational::from_integer(past), status, status_change_date: None, transfer_restricted: true,
                transferred_from: None, transfer_approved: false,
            });
        }
    }
    let event = apportion_segment("SEG-1", month, Rational::from_integer(capacity), &rule, &noms, &history).map_err(stop)?;
    let mut rows = Vec::new();
    for a in event.allocations.values() {
        rows.push(json::object([
            ("id", json::text(&a.shipper_id)),
            ("status", json::text(a.effective_status.as_str())),
            ("nominated", fixed(a.verified_volume, 0)?),
            ("awarded", fixed(a.awarded_volume, 2)?),
        ]));
    }
    Ok(json::object([
        ("regular_pool", fixed(event.regular_pool, 2)?),
        ("new_pool", fixed(event.new_pool, 2)?),
        ("nominated", fixed(event.total_nominated, 2)?),
        ("awarded", fixed(event.total_awarded, 2)?),
        ("pct", fixed(event.apportionment_pct.checked_mul(Rational::from_integer(100)).map_err(exact)?, 4)?),
        ("swap_passed", event.identity_swap_self_check_passed.to_string()),
        ("digest", json::text(&event.digest.to_hex())),
        ("rows", json::array(rows)),
    ]))
}

type Bases = (Registry, BasisId, BasisId, BasisId, RoundingRule);
fn bases() -> Result<Bases, Stop> {
    let source = |label: &str| Source::new(format!("site:{label}"), hash(label.as_bytes())).map_err(exact);
    let bbl = BasisId::parse("BASE-GSV60F-BBL").map_err(exact)?;
    let kg = BasisId::parse("SI").map_err(exact)?;
    let dens = BasisId::parse("BASE-DENS-GSV60F").map_err(exact)?;
    let rounding = RoundingRule::new(RuleId::parse("ROUND-HALF-UP").map_err(exact)?, RoundingMode::HalfUp, source("round-half-up")?)
        .map_err(exact)?;
    let rows = vec![
        BasisRow::new(bbl.clone(), Unit::Barrel, BasisDefinition::Liquid(LiqBasis::Gsv60F), source("bbl")?).map_err(exact)?,
        BasisRow::new(kg.clone(), Unit::Kilogram, BasisDefinition::Mass, source("kg")?).map_err(exact)?,
        BasisRow::new(dens.clone(), Unit::KgPerCubicMetre, BasisDefinition::Density(LiqBasis::Gsv60F), source("dens")?).map_err(exact)?,
    ];
    let registry = Registry::new(rows, vec![rounding.clone()]).map_err(exact)?;
    Ok((registry, bbl, kg, dens, rounding))
}

/// Arguments: price in cents per barrel per 1% sulfur, 1 if the tariff names who holds the residual, then
/// one tender per line as `id,barrels,density kg/m3,sulfur basis points of mass`.
pub fn quality(mut args: Args<'_>) -> Answer {
    let cents: i128 = args.num()?;
    let cited = args.flag()?;
    let (registry, bbl, kg, dens, rounding) = bases()?;
    let mut tenders = Vec::new();
    let mut densities = Vec::new();
    for line in args.rest() {
        let f: Vec<&str> = line.split(',').collect();
        let [id, volume, density, sulfur] = f[..] else { return Err(Stop::bad("tender row needs four fields")) };
        let int = |s: &str| s.parse::<i128>().map_err(|_| Stop::bad("bad tender number"));
        let density = Rational::from_integer(int(density)?);
        densities.push(density);
        tenders.push(QualityTender::from_bbl_density_sulfur(
            id, format!("asy_{id}"), None, Rational::from_integer(int(volume)?), density, rat(int(sulfur)?, 10_000)?,
            LiqBasis::Gsv60F, bbl.clone(), kg.clone(), dens.clone(), &registry,
        ).map_err(stop)?);
    }
    let hundred = Rational::from_integer(100);
    let pct = |r: Rational| r.checked_mul(hundred).map_err(exact);
    let blend = compute_physical_blend(&tenders).map_err(stop)?;
    let diag = compare_volume_weighted_diagnostic(&tenders, rat(-cents, 100)?).map_err(stop)?;
    let mut api = Rational::ZERO;
    for d in &densities {
        api = api.checked_add(api_gravity_from_density_kg_m3(*d).map_err(stop)?).map_err(exact)?;
    }
    let mean = api.checked_div(Rational::from_integer(densities.len() as i128)).map_err(exact)?;
    let mean_refusal = reject_api_mean_as_blend(&densities, mean).err().map(|e| e.refusal_code());
    let schedule = QualitySchedule::LinearSulfur {
        tariff_clause: "SYNTH-ITEM-20".into(), ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: bbl }, dollars_per_1pct_sulfur: rat(-cents, 100)?,
    };
    let zero = if cited {
        ZeroSumDeclaration::CitedResidualKey { residual_key: "RES-SYNTH-01".into(), tariff_clause: "SYNTH-ITEM-20(d)".into() }
    } else { ZeroSumDeclaration::Undeclared };
    let settled = match settle_quality_bank("NM2027-03", &tenders, &schedule, zero, &rounding) {
        Ok(s) => json::object([
            ("entries", json::array(s.entries.values().map(|e| json::object([
                ("id", json::text(&e.shipper_id)), ("cents", e.adjustment.minor().to_string()),
            ])))),
            ("residual", s.sum_qb_money.minor().to_string()),
            ("digest", json::text(&s.digest.to_hex())),
        ]),
        Err(e) => json::object([("code", e.refusal_code().to_string()), ("why", json::text(&e.to_string()))]),
    };
    Ok(json::object([
        ("density", fixed(blend.blend_density_kg_m3, 1)?),
        ("api", fixed(blend.blend_api_60f, 2)?),
        ("sulfur", fixed(pct(blend.blend_sulfur_mass_fraction)?, 4)?),
        ("mean_api", fixed(mean, 2)?),
        ("mean_api_refusal", mean_refusal.map_or_else(|| "null".into(), |c| c.to_string())),
        ("volume_sulfur", fixed(pct(diag.volume_weighted_sulfur_fraction)?, 4)?),
        ("gap", fixed(diag.quality_underpricing_pct_points, 4)?),
        ("settled", settled),
    ]))
}

/// Arguments: line length in miles, barrels per mile, flow in barrels per hour, elapsed minutes, then one
/// batch per line as `id,barrels`, in the order they enter the line.
pub fn train(mut args: Args<'_>) -> Answer {
    let length: i128 = args.num()?;
    let area: i128 = args.num()?;
    let flow: i128 = args.num()?;
    let minutes: i64 = args.num()?;
    let spec = SegmentFlowSpec {
        segment_id: "SEG-1".into(), basis: LiqBasis::Gsv60F, length: Rational::from_integer(length),
        area_vol_per_len: Rational::from_integer(area), flow_rate_vol_per_time: Rational::from_integer(flow),
        time_unit: "hours".into(), seconds_per_time_unit: 3600,
    };
    let mut entered: i64 = 0;
    let mut rows = Vec::new();
    for (i, line) in args.rest().enumerate() {
        let (id, volume) = line.split_once(',').ok_or_else(|| Stop::bad("batch row needs two fields"))?;
        let volume: i128 = volume.parse().map_err(|_| Stop::bad("bad batch volume"))?;
        let batch = Batch {
            batch_id: format!("btch_{id}"), shipper_id: "SHP-1".into(), grade: id.into(), volume_bbl: Rational::from_integer(volume),
            basis: LiqBasis::Gsv60F, origin: "ORG-1".into(), destination: "DST-1".into(), tender_time_unix_secs: entered,
            sequence_position: i as u32, head_mile: Rational::ZERO, tail_mile: Rational::ZERO,
            delivery_time_unix_secs: None, delivery_ticket_legal_fact_id: None,
            tracking_evidence_class: "ModelledUncalibrated".into(),
        };
        let now = minutes * 60;
        if now >= entered {
            let p = evaluate_batch_position(&batch, &spec, now).map_err(stop)?;
            rows.push(json::object([
                ("id", json::text(id)), ("head", fixed(p.head_position, 3)?), ("tail", fixed(p.tail_position, 3)?),
                ("eta", p.eta_unix_secs.to_string()), ("evidence", json::text(&p.evidence_class)),
            ]));
        }
        entered += i64::try_from(volume * 3600 / flow).map_err(|_| Stop::bad("bad batch volume"))?;
    }
    Ok(json::object([("rows", json::array(rows))]))
}
