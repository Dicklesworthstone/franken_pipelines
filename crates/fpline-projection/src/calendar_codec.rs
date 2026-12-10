//! Pure JSON decoder for `business_calendar` request arguments (`BD-954`).

use fpline_core::{CalendarId, Digest};
use fpline_formats::json::{Value, parse};
use fpline_time::CivilDate;
use fpline_time::business::{
    BusinessCalendarRegistry, BusinessCalendarSpec, BusinessDayCalendar, CalendarRequest,
    CalendarScope, CalendarSource, DateRange, HolidayObservance, RollConvention,
};

fn parse_strict_u64_val(v: &Value) -> Option<u64> {
    let raw = match v {
        Value::Number(s) | Value::String(s) => s.trim(),
        _ => return None,
    };
    if raw.is_empty()
        || !raw.bytes().all(|b| b.is_ascii_digit())
        || (raw.len() > 1 && raw.starts_with('0'))
    {
        return None;
    }
    raw.parse().ok()
}

/// Decode a JSON `business_calendar` value (as UTF-8 JSON bytes) into a validated
/// single-entry `BusinessCalendarRegistry` and lookup `CalendarRequest`.
///
/// Returns `Ok(None)` when `raw_json` is JSON `null`.
pub fn parse_business_calendar_json(
    raw_json: &[u8],
    expected_zone: &str,
) -> Result<Option<(BusinessCalendarRegistry, CalendarRequest)>, String> {
    let val = parse(raw_json).map_err(|e| format!("invalid business_calendar JSON: {e}"))?;
    if matches!(val, Value::Null) {
        return Ok(None);
    }
    let Value::Object(entries) = &val else {
        return Err("business_calendar must be a JSON object.".into());
    };
    if let Some((k, _)) = entries.iter().find(|(k, _)| {
        !matches!(
            k.as_str(),
            "calendar_id"
                | "jurisdiction"
                | "authority"
                | "rule"
                | "zone"
                | "epoch"
                | "effective_from"
                | "effective_to"
                | "weekend"
                | "holidays"
                | "observance"
                | "roll"
                | "sources"
        )
    }) {
        return Err(format!("unknown business_calendar field '{k}'."));
    }
    let req_s = |k: &str| {
        val.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("business_calendar.{k} must be a non-empty string."))
    };
    let cal_id =
        CalendarId::parse(req_s("calendar_id")?).map_err(|e| format!("invalid calendar_id: {e:?}"))?;
    let scope = CalendarScope::new(req_s("jurisdiction")?, req_s("authority")?, req_s("rule")?)
        .map_err(|e| format!("invalid scope: {e}"))?;
    let zone = match val.get("zone") {
        None | Some(Value::Null) => expected_zone,
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim(),
        _ => return Err("business_calendar.zone must be a non-empty string.".into()),
    };
    let epoch = match val.get("epoch") {
        None | Some(Value::Null) => 1u64,
        Some(v) => parse_strict_u64_val(v)
            .ok_or("business_calendar.epoch must be a non-negative u64 integer.")?,
    };
    let ef: CivilDate = req_s("effective_from")?
        .parse()
        .map_err(|_| "invalid business_calendar.effective_from (YYYY-MM-DD).")?;
    let et: CivilDate = req_s("effective_to")?
        .parse()
        .map_err(|_| "invalid business_calendar.effective_to (YYYY-MM-DD).")?;
    let effective = DateRange::new(ef, et).map_err(|e| format!("invalid effective interval: {e}"))?;
    let Some(Value::Array(wk_raw)) = val.get("weekend") else {
        return Err(
            "business_calendar.weekend must be an explicit JSON array of ISO weekday numbers (1..=7)."
                .into(),
        );
    };
    let weekend: Vec<u8> = wk_raw
        .iter()
        .map(|item| {
            match item {
                Value::Number(s) | Value::String(s)
                    if matches!(s.as_str(), "1" | "2" | "3" | "4" | "5" | "6" | "7") =>
                {
                    s.parse::<u8>().ok()
                }
                _ => None,
            }
            .ok_or("weekend entries must be canonical integers 1..=7.")
        })
        .collect::<Result<_, _>>()?;
    let holidays: Vec<CivilDate> = match val.get("holidays") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(hs)) => hs
            .iter()
            .map(|h| {
                h.as_str()
                    .and_then(|s| s.trim().parse().ok())
                    .ok_or("holidays entries must be YYYY-MM-DD strings.")
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err("business_calendar.holidays must be a JSON array.".into()),
    };
    let observance = match val.get("observance") {
        None | Some(Value::Null) => HolidayObservance::ListedDates,
        Some(Value::String(s)) => match s.trim() {
            "listed_dates" => HolidayObservance::ListedDates,
            "nearest_weekday" => HolidayObservance::NearestWeekday,
            "following_monday" => HolidayObservance::FollowingMonday,
            _ => {
                return Err(
                    "invalid observance (listed_dates|nearest_weekday|following_monday).".into(),
                );
            }
        },
        _ => return Err("observance must be a string.".into()),
    };
    let roll = match val.get("roll") {
        None | Some(Value::Null) => RollConvention::Following,
        Some(Value::String(s)) => match s.trim() {
            "following" => RollConvention::Following,
            "preceding" => RollConvention::Preceding,
            "unadjusted" => RollConvention::Unadjusted,
            _ => return Err("invalid roll (following|preceding|unadjusted).".into()),
        },
        _ => return Err("roll must be a string.".into()),
    };
    let Some(Value::Array(src_raw)) = val.get("sources") else {
        return Err(
            "business_calendar.sources must be a non-empty array of {reference, digest}.".into(),
        );
    };
    let mut sources = Vec::with_capacity(src_raw.len());
    for s in src_raw {
        let Value::Object(sm) = s else {
            return Err("business_calendar.sources entry must be an object.".into());
        };
        if sm
            .iter()
            .any(|(k, _)| !matches!(k.as_str(), "reference" | "digest"))
        {
            return Err("unknown field in business_calendar.sources entry.".into());
        }
        let r = s
            .get("reference")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .ok_or("source.reference required.")?;
        let d = s
            .get("digest")
            .and_then(Value::as_str)
            .and_then(|v| Digest::parse_hex(v.trim()).ok())
            .filter(|d| d.as_bytes() != &[0u8; 32])
            .ok_or("source.digest must be a non-zero 64-hex digest.")?;
        sources.push(CalendarSource::new(r, d).map_err(|e| format!("invalid source: {e}"))?);
    }
    let cal_req = CalendarRequest::new(cal_id.clone(), scope.clone(), zone)
        .map_err(|e| format!("invalid calendar zone: {e}"))?;
    let lookup_req = CalendarRequest::new(cal_id, scope, expected_zone)
        .map_err(|e| format!("invalid calendar request: {e}"))?;
    let cal = BusinessDayCalendar::new(BusinessCalendarSpec {
        request: cal_req,
        epoch,
        effective,
        weekend,
        holidays,
        observance,
        roll,
        sources,
    })
    .map_err(|e| format!("invalid business calendar: {e}"))?;
    let reg =
        BusinessCalendarRegistry::new(vec![cal]).map_err(|e| format!("calendar registry error: {e}"))?;
    Ok(Some((reg, lookup_req)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_rejects_unknown_field() {
        assert!(parse_business_calendar_json(b"null", "America/Chicago").unwrap().is_none());
        let good = br#"{"calendar_id":"CAL-US-FERC","jurisdiction":"US","authority":"FERC","rule":"18 CFR 385.2007","effective_from":"2026-01-01","effective_to":"2026-12-31","weekend":[6,7],"holidays":["2026-07-04"],"observance":"nearest_weekday","roll":"following","sources":[{"reference":"18 CFR 385.2007","digest":"1111111111111111111111111111111111111111111111111111111111111111"}]}"#;
        let (_reg, req) = parse_business_calendar_json(good, "America/Chicago")
            .unwrap()
            .unwrap();
        assert_eq!(req.zone(), "America/Chicago");
        let bad = br#"{"calendar_id":"CAL-US-FERC","extra":1}"#;
        assert!(parse_business_calendar_json(bad, "America/Chicago").is_err());
    }
}
