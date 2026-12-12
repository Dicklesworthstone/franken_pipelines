//! Pure projection delta payload decoders (`tariff.doc` and `filing.fact`).
//!
//! Translates committed `CELL-FIL` delta bytes into `TariffTextRow` /
//! `FilingFactRow` values without coupling to service or ledger I/O.

use crate::model::{
    EpisodeLeaderboardRow, FilingFactRow, MeasVintageRow, PeriodCloseRow, TariffTextRow,
};
use fpline_core::hash::{Digest, hash};
use fpline_formats::json::{self, Value as JsonValue};
use fpline_formats::trench_m1::{EpisodeRootPublication, MeasVintageDelta, PeriodCloseDelta};

fn json_u64(val: &JsonValue) -> Option<u64> {
    match val {
        JsonValue::Number(s) => s.parse::<u64>().ok(),
        _ => None,
    }
}

/// Decode a `tariff.doc` delta payload into a `TariffTextRow`.
pub fn decode_tariff_delta_payload(
    seq: u64,
    cas_root: Option<Digest>,
    payload: &[u8],
) -> Option<TariffTextRow> {
    let source_cas_digest = cas_root
        .map(|d| *d.as_bytes())
        .unwrap_or_else(|| *hash(payload).as_bytes());
    let val = json::parse(payload).ok()?;
    let JsonValue::Object(_) = &val else {
        return None;
    };
    let opt_str = |k: &str, default: &str| match val.get(k) {
        None | Some(JsonValue::Null) => Some(default.to_owned()),
        Some(JsonValue::String(s)) => Some(s.clone()),
        _ => None,
    };
    let effective_utc_ns = match val.get("effective_utc_ns") {
        None | Some(JsonValue::Null) => 1_751_328_000_000_000_000,
        Some(JsonValue::Number(s) | JsonValue::String(s)) => s.parse::<i64>().ok()?,
        _ => return None,
    };
    let tariff_id = val
        .get("tariff_id")
        .and_then(JsonValue::as_str)
        .filter(|s| !s.trim().is_empty())?
        .to_owned();
    let pipeline_id = opt_str("pipeline_id", "FERC-001").filter(|s| !s.trim().is_empty())?;
    let section_id = opt_str("section_id", "S1").filter(|s| !s.trim().is_empty())?;
    let title = opt_str("title", "")?;
    let body = opt_str("body", "")?;
    if title.trim().is_empty() && body.trim().is_empty() {
        return None;
    }
    Some(TariffTextRow {
        tariff_id,
        context: "CELL-FIL".into(),
        seq,
        pipeline_id,
        section_id,
        title,
        body,
        effective_utc_ns,
        source_cas_digest,
    })
}

/// Decode a `filing.fact` delta payload (JSON or legacy pipe-delimited format) into a `FilingFactRow`.
pub fn decode_filing_delta_payload(
    seq: u64,
    cas_root: Option<Digest>,
    payload: &[u8],
) -> Option<FilingFactRow> {
    let source_cas_digest = cas_root
        .map(|d| *d.as_bytes())
        .unwrap_or_else(|| *hash(payload).as_bytes());
    if let Ok(val @ JsonValue::Object(_)) = json::parse(payload) {
        let fact_id = val.get("fact_id").and_then(JsonValue::as_str)?.to_owned();
        let company_id = val
            .get("company_id")
            .and_then(JsonValue::as_str)?
            .to_owned();
        let form_kind = val.get("form_kind").and_then(JsonValue::as_str)?.to_owned();
        let report_year = u32::try_from(json_u64(val.get("report_year")?)?).ok()?;
        let schedule = val
            .get("schedule")
            .and_then(JsonValue::as_str)
            .unwrap_or("S110")
            .to_owned();
        let line_code = val
            .get("line_code")
            .and_then(JsonValue::as_str)
            .unwrap_or("L01")
            .to_owned();
        let account = val
            .get("account")
            .and_then(JsonValue::as_str)
            .unwrap_or("101")
            .to_owned();
        let amount_mantissa = val
            .get("amount_mantissa")
            .and_then(JsonValue::as_str)?
            .parse::<i128>()
            .ok()?;
        let amount_scale = u8::try_from(json_u64(val.get("amount_scale")?)?).ok()?;
        let amount_unit = val
            .get("amount_unit")
            .and_then(JsonValue::as_str)
            .unwrap_or("USD")
            .to_owned();
        return Some(FilingFactRow {
            fact_id,
            context: "CELL-FIL".into(),
            seq,
            company_id,
            form_kind,
            report_year,
            schedule,
            line_code,
            account,
            amount_mantissa,
            amount_scale,
            amount_unit,
            source_cas_digest,
            effective_utc_ns: 1_751_328_000_000_000_000,
            decision_utc_ns: 1_751_328_000_000_000_000,
        });
    }
    let text = std::str::from_utf8(payload).ok()?;
    let parts: Vec<&str> = text.split('|').collect();
    if parts.len() != 5 {
        return None;
    }
    let report_year = parts[3].parse::<u32>().ok()?;
    let (m_str, s_str) = parts[4].split_once("e-")?;
    let amount_mantissa = m_str.parse::<i128>().ok()?;
    let amount_scale = s_str.parse::<u8>().ok()?;
    Some(FilingFactRow {
        fact_id: parts[0].to_owned(),
        context: "CELL-FIL".into(),
        seq,
        company_id: parts[1].to_owned(),
        form_kind: parts[2].to_owned(),
        report_year,
        schedule: "S110".into(),
        line_code: "L01".into(),
        account: "101".into(),
        amount_mantissa,
        amount_scale,
        amount_unit: "USD".into(),
        source_cas_digest,
        effective_utc_ns: 1_751_328_000_000_000_000,
        decision_utc_ns: 1_751_328_000_000_000_000,
    })
}

/// Encode `FilingFactRow` slice to canonical JSON array bytes (`BD-954`).
pub fn encode_filing_rows_json(rows: &[FilingFactRow]) -> Result<Vec<u8>, String> {
    let arr: Vec<JsonValue> = rows.iter().map(|r| JsonValue::Object(vec![
        ("fact_id".into(), JsonValue::string(&r.fact_id)), ("company_id".into(), JsonValue::string(&r.company_id)),
        ("form_kind".into(), JsonValue::string(&r.form_kind)), ("report_year".into(), JsonValue::unsigned(u64::from(r.report_year))),
        ("schedule".into(), JsonValue::string(&r.schedule)), ("line_code".into(), JsonValue::string(&r.line_code)),
        ("account".into(), JsonValue::string(&r.account)), ("amount_mantissa".into(), JsonValue::string(r.amount_mantissa.to_string())),
        ("amount_scale".into(), JsonValue::unsigned(u64::from(r.amount_scale))), ("amount_unit".into(), JsonValue::string(&r.amount_unit)),
    ])).collect();
    json::encode_sorted(&JsonValue::Array(arr)).map_err(|e| format!("encode filing rows: {e}"))
}

/// Encode `ExactAggregate` to canonical JSON object bytes (`BD-954`).
pub fn encode_filing_aggregate_json(a: &crate::keys::ExactAggregate) -> Result<Vec<u8>, String> {
    json::encode_sorted(&JsonValue::Object(vec![
        ("count".into(), JsonValue::unsigned(a.count)), ("scale".into(), JsonValue::unsigned(u64::from(a.scale))),
        ("sum_mantissa".into(), JsonValue::string(a.sum_mantissa.to_string())),
        ("mean_quotient_mantissa".into(), JsonValue::string(a.mean_quotient_mantissa.to_string())),
        ("mean_remainder".into(), JsonValue::string(a.mean_remainder.to_string())),
        ("min_mantissa".into(), JsonValue::string(a.min_mantissa.to_string())),
        ("max_mantissa".into(), JsonValue::string(a.max_mantissa.to_string())),
    ])).map_err(|e| format!("encode filing aggregate: {e}"))
}

/// Decode a `CELL-MEAS` `meas.vintage*` delta payload (either `FPLN` binary `MeasVintageDelta`
/// or canonical JSON) into a `MeasVintageRow` (`BD-110`).
pub fn decode_meas_vintage_delta_payload(
    seq: u64,
    cas_root: Option<Digest>,
    payload: &[u8],
) -> Option<MeasVintageRow> {
    let record_digest = *hash(payload).as_bytes();
    if payload.starts_with(b"FPLN") {
        let (rec, _) = MeasVintageDelta::decode_frame(payload).ok()?;
        let source_cas_digest = cas_root
            .map(|d| *d.as_bytes())
            .unwrap_or(*rec.source_cas_digest.as_bytes());
        return Some(MeasVintageRow {
            claim_id: rec.claim_id,
            context: "CELL-MEAS".into(),
            seq,
            point_id: rec.point_id,
            gas_day: rec.gas_day,
            vintage: rec.vintage,
            superseded_by: None,
            qty_mantissa: rec.quantity.mantissa,
            qty_scale: rec.quantity.scale,
            qty_unit: rec.quantity.kind,
            qty_basis: rec.quantity.basis,
            source_cas_digest,
            record_digest,
        });
    }
    let val = json::parse(payload).ok()?;
    let JsonValue::Object(_) = &val else {
        return None;
    };
    let claim_id = val.get("claim_id").and_then(JsonValue::as_str)?.to_owned();
    let point_id = val.get("point_id").and_then(JsonValue::as_str)?.to_owned();
    let gas_day = val.get("gas_day").and_then(JsonValue::as_str)?.to_owned();
    let vintage = u32::try_from(json_u64(val.get("vintage")?)?).ok()?;
    let qty_mantissa = val
        .get("qty_mantissa")
        .and_then(JsonValue::as_str)?
        .parse::<i128>()
        .ok()?;
    let qty_scale = u8::try_from(json_u64(val.get("qty_scale")?)?).ok()?;
    let qty_unit = val
        .get("qty_unit")
        .and_then(JsonValue::as_str)
        .unwrap_or("Dth")
        .to_owned();
    let qty_basis = val
        .get("qty_basis")
        .and_then(JsonValue::as_str)
        .unwrap_or("dry_60F_14.73psia")
        .to_owned();
    let source_cas_digest = cas_root
        .map(|d| *d.as_bytes())
        .or_else(|| {
            val.get("source_cas_digest")
                .and_then(JsonValue::as_str)
                .and_then(|h| Digest::parse_hex(h).ok())
                .map(|d| *d.as_bytes())
        })
        .unwrap_or(record_digest);
    Some(MeasVintageRow {
        claim_id,
        context: "CELL-MEAS".into(),
        seq,
        point_id,
        gas_day,
        vintage,
        superseded_by: None,
        qty_mantissa,
        qty_scale,
        qty_unit,
        qty_basis,
        source_cas_digest,
        record_digest,
    })
}

/// Decode a `CELL-MEAS` `meas.close*` delta payload (either `FPLN` binary `PeriodCloseDelta`
/// or canonical JSON) into a `PeriodCloseRow` (`BD-110`).
pub fn decode_period_close_delta_payload(
    seq: u64,
    cas_root: Option<Digest>,
    payload: &[u8],
) -> Option<PeriodCloseRow> {
    if payload.starts_with(b"FPLN") {
        let (rec, _) = PeriodCloseDelta::decode_frame(payload).ok()?;
        let source_cas_digest = cas_root
            .map(|d| *d.as_bytes())
            .unwrap_or(*rec.source_cas_digest.as_bytes());
        return Some(PeriodCloseRow {
            close_id: rec.close_id,
            context: "CELL-MEAS".into(),
            seq,
            period: rec.period,
            close_policy_id: rec.close_policy_id,
            vintage: rec.vintage,
            physical_status: rec.physical_status.as_str().to_owned(),
            evidence_status: rec.evidence_status.as_str().to_owned(),
            title_status: rec.title_status.as_str().to_owned(),
            tracker_status: rec.tracker_status.as_str().to_owned(),
            settlement_status: rec.settlement_status.as_str().to_owned(),
            imbalance_mantissa: rec.net_imbalance.mantissa,
            imbalance_scale: rec.net_imbalance.scale,
            imbalance_unit: rec.net_imbalance.kind,
            source_cas_digest,
        });
    }
    let val = json::parse(payload).ok()?;
    let JsonValue::Object(_) = &val else {
        return None;
    };
    let close_id = val.get("close_id").and_then(JsonValue::as_str)?.to_owned();
    let period = val.get("period").and_then(JsonValue::as_str)?.to_owned();
    let close_policy_id = val.get("close_policy_id").and_then(JsonValue::as_str)?.to_owned();
    let vintage = u32::try_from(json_u64(val.get("vintage")?)?).ok()?;
    let get_s = |k: &str| val.get(k).and_then(JsonValue::as_str).map(ToOwned::to_owned);
    let imbalance_mantissa = val
        .get("imbalance_mantissa")
        .and_then(JsonValue::as_str)
        .unwrap_or("0")
        .parse::<i128>()
        .ok()?;
    let imbalance_scale = val
        .get("imbalance_scale")
        .and_then(json_u64)
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(2);
    let imbalance_unit = get_s("imbalance_unit").unwrap_or_else(|| "Dth".into());
    let source_cas_digest = cas_root
        .map(|d| *d.as_bytes())
        .unwrap_or_else(|| *hash(payload).as_bytes());
    Some(PeriodCloseRow {
        close_id,
        context: "CELL-MEAS".into(),
        seq,
        period,
        close_policy_id,
        vintage,
        physical_status: get_s("physical_status")?,
        evidence_status: get_s("evidence_status")?,
        title_status: get_s("title_status")?,
        tracker_status: get_s("tracker_status")?,
        settlement_status: get_s("settlement_status")?,
        imbalance_mantissa,
        imbalance_scale,
        imbalance_unit,
        source_cas_digest,
    })
}

/// Decode a `CELL-EP` `ep.root*` delta payload (either `FPLN` binary `EpisodeRootPublication`
/// or canonical JSON) into an `EpisodeLeaderboardRow` (`BD-110`).
pub fn decode_episode_root_delta_payload(
    seq: u64,
    cas_root: Option<Digest>,
    payload: &[u8],
) -> Option<EpisodeLeaderboardRow> {
    if payload.starts_with(b"FPLN") {
        let (rec, _) = EpisodeRootPublication::decode_frame(payload).ok()?;
        let bundle_root = cas_root
            .map(|d| *d.as_bytes())
            .unwrap_or(*rec.episode_bundle_root.as_bytes());
        return Some(EpisodeLeaderboardRow {
            episode_id: rec.episode_id,
            context: "CELL-EP".into(),
            seq,
            campaign_id: rec.campaign_id,
            episode_bundle_root: bundle_root,
            campaign_manifest_digest: *rec.campaign_manifest_digest.as_bytes(),
            scorer_receipt_id: rec.scorer_receipt_id,
            scorer_receipt_digest: *rec.scorer_receipt_digest.as_bytes(),
            seed_commitment: *rec.seed_commitment.as_bytes(),
            score_mantissa: rec.primary_score_mantissa,
            score_scale: rec.primary_score_scale,
            score_unit: rec.primary_score_unit,
            aborted_reason: rec.aborted_reason,
        });
    }
    let val = json::parse(payload).ok()?;
    let JsonValue::Object(_) = &val else {
        return None;
    };
    let req_dig = |k: &str| {
        val.get(k)
            .and_then(JsonValue::as_str)
            .and_then(|s| Digest::parse_hex(s).ok())
            .map(|d| *d.as_bytes())
    };
    let episode_id = val.get("episode_id").and_then(JsonValue::as_str)?.to_owned();
    let campaign_id = val.get("campaign_id").and_then(JsonValue::as_str)?.to_owned();
    let episode_bundle_root = cas_root
        .map(|d| *d.as_bytes())
        .or_else(|| req_dig("episode_bundle_root"))?;
    let campaign_manifest_digest = req_dig("campaign_manifest_digest")?;
    let scorer_receipt_id = val.get("scorer_receipt_id").and_then(JsonValue::as_str)?.to_owned();
    let scorer_receipt_digest = req_dig("scorer_receipt_digest")?;
    let seed_commitment = req_dig("seed_commitment")?;
    let score_mantissa = val
        .get("primary_score_mantissa")
        .or_else(|| val.get("score_mantissa"))
        .and_then(JsonValue::as_str)
        .unwrap_or("0")
        .parse::<i128>()
        .ok()?;
    let score_scale = val
        .get("primary_score_scale")
        .or_else(|| val.get("score_scale"))
        .and_then(json_u64)
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(6);
    let score_unit = val
        .get("primary_score_unit")
        .or_else(|| val.get("score_unit"))
        .and_then(JsonValue::as_str)
        .unwrap_or("score_pts")
        .to_owned();
    let aborted_reason = val
        .get("aborted_reason")
        .and_then(JsonValue::as_str)
        .map(ToOwned::to_owned);
    Some(EpisodeLeaderboardRow {
        episode_id,
        context: "CELL-EP".into(),
        seq,
        campaign_id,
        episode_bundle_root,
        campaign_manifest_digest,
        scorer_receipt_id,
        scorer_receipt_digest,
        seed_commitment,
        score_mantissa,
        score_scale,
        score_unit,
        aborted_reason,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_json_tariff_and_filing_deltas() {
        let t = decode_tariff_delta_payload(
            3,
            None,
            br#"{"tariff_id":"t-1","title":"Rates","body":"$1.25/Dth"}"#,
        )
        .expect("tariff row");
        assert_eq!(t.seq, 3);
        assert_eq!(t.pipeline_id, "FERC-001");
        assert_eq!(t.section_id, "S1");

        let f = decode_filing_delta_payload(
            4,
            None,
            br#"{"fact_id":"ff_1","company_id":"C000640","form_kind":"FORM-2","report_year":2024,"amount_mantissa":"12345","amount_scale":2}"#,
        )
        .expect("filing row");
        assert_eq!(f.amount_mantissa, 12345);
        assert_eq!(f.amount_scale, 2);
        assert_eq!(f.schedule, "S110");

        let legacy = decode_filing_delta_payload(5, None, b"ff_2|C000640|FORM-2|2024|9900e-2")
            .expect("legacy pipe filing row");
        assert_eq!(legacy.amount_mantissa, 9900);
        assert_eq!(legacy.amount_scale, 2);
    }
}
