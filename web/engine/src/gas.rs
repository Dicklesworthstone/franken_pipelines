//! `fpline-time` gas days and nomination cycles; `fpline-prover` point allocation and lost gas.
use crate::{Answer, Args, Stop, json};
use fpline_claim::FilingFactId;
use fpline_core::{ContractId, MeasurementVintageId, NominationId, ReceiptId, ScheduledQuantityId, hash::hash};
use fpline_formats::allocation::{self as wire, AllocationParty, ReceiptRef};
use fpline_prover::{
    Annual, Filed, LaufUse, Screen,
    allocation::{By, Error, IDENTITY, Member, Method, Policy, Prepared, Remainder, Selection, Settlement, Weight, Window},
};
use fpline_time::{CivilDate, Cycle, CycleRegistry, Instant, chicago::resolve_chicago_gas_day};
use fpline_units::{BasisDefinition, BasisId, BasisRow, BtuDef, Rational as Q, Source, Unit};

const ZONE: &str = "America/Chicago";

/// Argument: a gas day, YYYY-MM-DD.
pub fn gas_day(mut args: Args<'_>) -> Answer {
    let date: CivilDate = args.text()?.parse().map_err(|_| Stop::bad("bad date"))?;
    let (zones, day) = resolve_chicago_gas_day(date).map_err(|e| Stop::refused(None, format!("{e:?}")))?;
    let time = |e: fpline_time::TimeError| Stop::refused(None, format!("{e:?}"));
    let at = |i: Instant| -> Result<String, Stop> {
        Ok(json::object([
            ("unix", i.unix_seconds().to_string()),
            ("offset", zones.offset_at(ZONE, i).map_err(time)?.to_string()),
        ]))
    };
    let registry = CycleRegistry::naesb_reference(day.calendar()).map_err(time)?;
    let mut cycles = Vec::new();
    for (name, cycle) in [
        ("Timely", Cycle::Timely),
        ("Evening", Cycle::Evening),
        ("Intraday 1", Cycle::Intraday1),
        ("Intraday 2", Cycle::Intraday2),
        ("Intraday 3", Cycle::Intraday3),
    ] {
        let s = registry.schedule(&day, cycle, &zones).map_err(time)?;
        cycles.push(json::object([
            ("name", json::text(name)),
            ("nominations", at(s.nominations())?),
            ("confirmations", at(s.confirmations())?),
            ("scheduled", at(s.scheduled())?),
            ("flow_start", at(s.flow_start())?),
            ("elapsed", s.elapsed_hours().map_err(time)?.to_string()),
            ("bumping", json::text(&format!("{:?}", s.bumping()))),
        ]));
    }
    Ok(json::object([
        ("hours", day.hours().map_err(time)?.to_string()),
        ("start", at(day.span().start())?),
        ("end", at(day.span().end())?),
        ("cycles", json::array(cycles)),
        ("tz_digest", json::text(&zones.snapshot().digest().to_hex())),
    ]))
}

const SCOPE: &str = "scope:public-tariff-curtailment";
const MS: &[u8] = include_bytes!("../../../fixtures/formats/allocation/v1/ms_pt100_100dth.bin");
const SCH: &[u8] = include_bytes!("../../../fixtures/formats/allocation/v2/sch_bumped_epsq_curt_1.bin");

fn bad<E>(what: &'static str) -> impl FnOnce(E) -> Stop {
    move |_| Stop::bad(what)
}

fn receipt(label: &str) -> Result<ReceiptRef, Stop> {
    Ok(ReceiptRef {
        receipt_id: ReceiptId::parse(&format!("rcpt_site_{label}")).map_err(|_| Stop::bad("receipt id"))?,
        digest: *hash(label.as_bytes()).as_bytes(),
    })
}

fn stop(e: Error) -> Stop {
    Stop::refused(e as u16, format!("{e:?}"))
}

fn settlement(s: &Settlement) -> String {
    let nums = |rows: &[wire::Allocation]| json::array(rows.iter().map(|r| r.qty.mantissa.to_string()));
    json::object([
        ("measured", s.measurement().measured_qty.mantissa.to_string()),
        ("rows", nums(s.rows())),
        ("deltas", nums(s.deltas())),
        ("residues", json::array(s.residues().iter().map(i128::to_string))),
        ("digest", json::text(&s.digest().to_hex())),
        ("predecessor", s.predecessor().map_or_else(|| "null".into(), |d| json::text(&d.to_hex()))),
    ])
}

/// Arguments: method (prorata, ranked, swing, oba), measured Dth, corrected Dth (or empty),
/// 1 if the correction window has closed, then one scheduled quantity per line.
pub fn allocate(mut args: Args<'_>) -> Answer {
    let method = match args.text()? {
        "prorata" => Method::ProRata { by: By::FinalScheduled, remainder: Remainder::Largest },
        "ranked" => Method::Ranked,
        "swing" => Method::Swing { rank: 1 },
        "oba" => Method::Oba { account: "OBA-SITE-01".into() },
        other => return Err(Stop::bad(format!("unknown method {other}"))),
    };
    let measured: i128 = args.num()?;
    let corrected = args.text()?.trim().parse::<i128>().ok();
    let window = if args.flag()? { Window::Expired } else { Window::Open };

    let mut ms = wire::decode_measurement_vintage(MS).map_err(|_| Stop::bad("measurement fixture"))?;
    ms.measured_qty.mantissa = measured;
    let mut members = Vec::new();
    for (i, line) in args.rest().enumerate() {
        let qty: i128 = line.trim().parse().map_err(|_| Stop::bad("bad scheduled quantity"))?;
        let mut schedule = wire::decode_scheduled_quantity(SCH).map_err(|_| Stop::bad("schedule fixture"))?.record;
        schedule.id = ScheduledQuantityId::parse(&format!("sch_site_{i}")).map_err(bad("schedule id"))?;
        schedule.nom = NominationId::parse(&format!("nom_site_{i}")).map_err(bad("nomination id"))?;
        schedule.qty.mantissa = qty;
        schedule.curtailment_ref = None;
        schedule.posted_receipt = Some(receipt(&format!("sch{i}"))?);
        members.push(Member {
            rank: u32::try_from(i).map_err(|_| Stop::bad("too many shippers"))? + 1,
            party: AllocationParty::ShipperContract {
                shipper_id: format!("SHP-{}", i + 1),
                contract_id: ContractId::parse(&format!("CTR-{}", i + 1)).map_err(bad("contract id"))?,
            },
            schedule,
            weight: Weight::Scheduled,
        });
    }
    let policy = Policy {
        point: ms.point.clone(), day: ms.gas_day, basis: ms.measured_qty.basis.clone(), basis_ref: ms.basis_ref.clone(),
        scale: 0, scope: SCOPE.into(), method: method.clone(), zero_weight_rank: None, members,
    };
    let book = Prepared::synthetic(policy, hash(b"franken-pipelines.com synthetic exercise"), SCOPE, IDENTITY).map_err(stop)?;
    let pin = |ms: &wire::MeasurementVintage| -> Result<Selection, Stop> {
        Ok(Selection {
            method: method.clone(), book: book.book(), measurement: ms.id.clone(), vintage: ms.vintage,
            measurement_digest: ms.canonical_digest().map_err(|_| Stop::bad("measurement digest"))?,
        })
    };
    let first = book.bind(&ms, &pin(&ms)?).map_err(stop)?;
    let second = match corrected {
        None => "null".into(),
        Some(n) => {
            let mut next = ms.clone();
            next.measured_qty.mantissa = n;
            next.vintage = 2;
            next.id = MeasurementVintageId::parse("ms_site_2").map_err(bad("measurement id"))?;
            next.source_receipt = receipt("ms2")?;
            match first.correct(first.digest(), &next, &pin(&next)?, window) {
                Ok(s) => settlement(&s),
                Err(e) => json::object([("code", (e as u16).to_string()), ("why", json::text(&format!("{e:?}")))]),
            }
        }
    };
    Ok(json::object([("first", settlement(&first)), ("second", second)]))
}

/// Arguments: lost-and-unaccounted-for Dth (or empty when the filing has none), then the use:
/// screen, cause or balance.
pub fn lauf(mut args: Args<'_>) -> Answer {
    let raw = args.text()?.trim();
    let request = match args.text()? {
        "cause" => LaufUse::AttributeCause,
        "balance" => LaufUse::AdjustToBalance,
        _ => LaufUse::Screen,
    };
    let source = Source::new("site:synthetic-btu", hash(b"site:synthetic-btu")).map_err(|_| Stop::bad("source"))?;
    let basis = BasisRow::new(
        BasisId::parse("BTU-IT").map_err(|_| Stop::bad("basis id"))?, Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() }, source,
    ).map_err(|_| Stop::bad("basis row"))?;
    let lu = if raw.is_empty() { Filed::Absent } else {
        let n: i128 = raw.parse().map_err(|_| Stop::bad("bad quantity"))?;
        Filed::reported(FilingFactId::parse("ff_site_lu").map_err(|_| Stop::bad("fact id"))?, Q::from_integer(n), "Dth", &basis, &basis)
            .map_err(|e| Stop::refused(e.refusal(), format!("{e:?}")))?
    };
    let year = Annual { deliveries: Filed::Absent, fuel_used: Filed::Absent, lu, retained_fuel: Filed::Absent, retained_lauf: Filed::Absent };
    match year.screen(request) {
        Ok(s) => Ok(json::object([("screen", json::text(match s {
            Screen::Missing => "Missing",
            Screen::NonNegative => "NonNegative",
            Screen::MeasurementDominated => "MeasurementDominated",
        }))])),
        Err(e) => Err(Stop::refused(e.refusal(), format!("{e:?}"))),
    }
}
