//! `fpline-tariff`: the oil index ceiling and the refund exposure scenario.
use crate::{Answer, Args, Stop, json};
use fpline_core::hash::hash;
use fpline_money::{BasisDefinition, BasisRow, Ccy, LiqBasis, Price, Unit};
use fpline_tariff::{
    CeilingCents, CeilingError, CeilingOperand, CeilingRules, NoticeMultiplier, SourceIdentity,
    ceiling::{CEILING_SCALE, NOTICE_SCALE, next},
    reghazard::portfolio::from_json,
};
use fpline_time::CivilDate;
use fpline_units::{BasisId, KindAndBasis, Source};

fn refused(e: CeilingError) -> Stop {
    Stop::refused(e.refusal_code(), e)
}

fn barrel() -> Result<BasisRow, Stop> {
    let source = Source::new("site:synthetic-barrel-basis", hash(b"site:synthetic-barrel-basis")).map_err(|_| Stop::bad("basis source"))?;
    let id = BasisId::new("BASE-BBL-60F-GSV").map_err(|_| Stop::bad("basis id"))?;
    BasisRow::new(id, Unit::Barrel, BasisDefinition::Liquid(LiqBasis::Gsv60F), source).map_err(|_| Stop::bad("basis row"))
}

/// Arguments: prior ceiling in USD 0.0001/bbl, notice multiplier in millionths, currency (USD or CAD).
pub fn ceiling(mut args: Args<'_>) -> Answer {
    let units: i128 = args.num()?;
    let millionths: i128 = args.num()?;
    let ccy = if args.text()? == "CAD" { Ccy::Cad } else { Ccy::Usd };
    let row = barrel()?;
    let price = Price::new(ccy, units, CEILING_SCALE, KindAndBasis { kind: "liq_volume", basis: row.id().clone() })
        .map_err(|e| Stop::refused(None, format!("{e:?}")))?;
    let amount = CeilingCents::from_price(price, row).map_err(refused)?;
    let prior = CeilingOperand::new(amount, SourceIdentity::new("site:prior-ceiling", hash(b"site:prior-ceiling")).map_err(refused)?);
    let notice = NoticeMultiplier::from_decimal(millionths, NOTICE_SCALE, SourceIdentity::new("site:notice", hash(b"site:notice")).map_err(refused)?)
        .map_err(refused)?;
    let out = next(&prior, &notice, &CeilingRules::v1()).map_err(refused)?;
    let w = out.rounding_witness();
    Ok(json::object([
        ("lower", out.lower().units().to_string()),
        ("upper", out.upper().units().to_string()),
        ("tie", out.rounding_tie().to_string()),
        ("single", out.single_value().map_or_else(|_| "null".into(), |v| v.units().to_string())),
        ("remainder", w.half_down.remainder[0].to_string()),
        ("denominator", w.half_down.denominator[0].to_string()),
        ("rounding", json::text(out.rules().rounding_id())),
        ("fingerprint", json::text(&out.fingerprint().to_hex())),
    ]))
}

/// Arguments: collected rate, assumed final rate low, assumed final rate high (cents/Dth), daily Dth,
/// annual interest in basis points, reserve in whole USD, first collection day, days collected,
/// then one cut date per line. Each cut prices the collections made up to that day.
pub fn refund(mut args: Args<'_>) -> Answer {
    let collected: u64 = args.num()?;
    let low: u64 = args.num()?;
    let high: u64 = args.num()?;
    let daily: u64 = args.num()?;
    let bps: u64 = args.num()?;
    let reserve: u64 = args.num()?;
    let from: CivilDate = args.text()?.parse().map_err(|_| Stop::bad("bad start date"))?;
    let days: i64 = args.num()?;
    let last = from.checked_add_days(days - 1).map_err(|_| Stop::bad("bad collection length"))?;
    let refuse = |e: fpline_tariff::reghazard::RegHazardError| Stop::refused(None, format!("{e:?}"));

    let mut rows = Vec::new();
    for raw in args.rest() {
        let cut: CivilDate = raw.parse().map_err(|_| Stop::bad("bad cut date"))?;
        let end = cut.min(last);
        let billed = daily * u64::try_from(end.unix_days() - from.unix_days() + 1).map_err(|_| Stop::bad("the cut precedes the first collection"))?;
        let calendar = format!(
            r#"{{"schema":"fpline.reghazard.calendar/1","coverage":[],"cases":[{{"case_id":"RC-SITE-01","legal_fact_id":"lf_site_01","pipeline_cid":"C900001","system_key":"SYS-SYNTH-01","docket":"RP27-9001-000","consolidated_dockets":[],"lineage_id":"lin_site_01","kind":"sec4","test_period":"2026-01-01..2026-12-31","filed_cos_cents":25000000000,"is_owner_action":true,"operative_route":"nga_section_4_notice","states":[{{"state":"effective_subject_to_refund","effective_from":"{from}","effective_to":null,"known_at":"{from}","legal_status":"Effective","source_citation":"synth:site"}}],"moratorium":null,"comeback_pev":null,"exposure":{{"claim_id":"rfd_site_01","kind":"subject_to_refund_range","collected_rate_cents_per_dth":{collected},"r_final_low_cents_per_dth":{low},"r_final_high_cents_per_dth":{high},"billing_determinants_dth":{billed},"legal_status":"Effective","open_due_to_vacatur_or_rehearing":false,"anchor_id":"anc_0000000000000001"}}}}]}}"#
        );
        let portfolio = from_json(calendar.as_bytes(), None, Some(&reserve.to_string())).map_err(refuse)?;
        let (mut year, mut quarter) = (from.year(), (from.month() - 1) / 3 + 1);
        let stop = (cut.year(), (cut.month() - 1) / 3 + 1);
        let mut prime = Vec::new();
        while (year, quarter) <= stop {
            prime.push(format!(r#"{{"year":{year},"quarter":{quarter},"annual_bps":{bps}}}"#));
            (year, quarter) = if quarter == 4 { (year + 1, 1) } else { (year, quarter + 1) };
        }
        let schedule = format!(
            r#"{{"schema":"fpline.refund.accrual/1","calendar_input_digest":"{}","through":"{cut}","prime":[{}],"collections":[{{"claim_id":"rfd_site_01","from":"{from}","through":"{end}","daily_dth":{daily}}}]}}"#,
            portfolio.input_digest.to_hex(), prime.join(",")
        );
        let a = portfolio.accrue(schedule.as_bytes()).map_err(refuse)?;
        let day = |d: Option<CivilDate>| d.map_or_else(|| "null".into(), |d| json::text(&d.to_string()));
        rows.push(json::object([
            ("cut", json::text(raw)),
            ("principal_low", portfolio.supported.low.minor().to_string()),
            ("principal_high", portfolio.supported.high.minor().to_string()),
            ("interest_low", a.interest.low.minor().to_string()),
            ("interest_high", a.interest.high.minor().to_string()),
            ("total_low", a.total.low.minor().to_string()),
            ("total_high", a.total.high.minor().to_string()),
            ("short_low", day(a.first_shortfall_low)),
            ("short_high", day(a.first_shortfall_high)),
        ]));
    }
    Ok(json::object([("rows", json::array(rows))]))
}
