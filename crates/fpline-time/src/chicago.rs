//! Pinned IANA `2026c` `America/Chicago` TZif loader and NAESB WGQ 1.3.1 gas-day helpers (`BD-954`).

use fpline_core::hash::hash;
use fpline_core::{CalendarId, Digest};

use crate::{CalendarEvidence, CivilDate, Cycle, GasDay, GasDayCalendar, LocalTime, ZoneDatabase};

pub const CHICAGO_TZIF_BYTES: &[u8] =
    include_bytes!("../fixtures/iana-2026c/America_Chicago.tzif");
pub const CHICAGO_TZIF_BLAKE3: &str =
    "c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05";
pub const REFERENCE_CALENDAR: &str = "CAL-NAESB-CCT";

pub fn pinned_chicago_zones() -> Result<ZoneDatabase, String> {
    let pin = Digest::parse_hex(CHICAGO_TZIF_BLAKE3).map_err(|_| "invalid TZif pin".to_owned())?;
    ZoneDatabase::from_tzif("2026c", "America/Chicago", CHICAGO_TZIF_BYTES, pin)
        .map_err(|e| format!("pinned America/Chicago TZif: {e}"))
}

#[must_use]
pub fn parse_naesb_cycle(raw: &str) -> Option<Cycle> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "timely" | "tim" => Some(Cycle::Timely),
        "evening" | "eve" => Some(Cycle::Evening),
        "intraday1" | "id1" => Some(Cycle::Intraday1),
        "intraday2" | "id2" => Some(Cycle::Intraday2),
        "intraday3" | "id3" => Some(Cycle::Intraday3),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GasDayResolveErr {
    CalendarUnavailable,
    InvalidDate,
}

pub fn resolve_chicago_gas_day(
    date: CivilDate,
) -> Result<(ZoneDatabase, GasDay), GasDayResolveErr> {
    let zones = pinned_chicago_zones().map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let cal_id =
        CalendarId::parse(REFERENCE_CALENDAR).map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let start = LocalTime::new(9, 0, 0).map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let ev = CalendarEvidence::synthetic(
        "NAESB WGQ 1.3.1 09:00 Central reference",
        hash(CHICAGO_TZIF_BYTES),
    )
    .map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let cal = GasDayCalendar::new(cal_id, "America/Chicago", start, zones.snapshot(), ev)
        .map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let day = cal.day(date, &zones).map_err(|_| GasDayResolveErr::InvalidDate)?;
    Ok((zones, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_chicago_and_cycle_parse() {
        assert_eq!(parse_naesb_cycle("TIM"), Some(Cycle::Timely));
        assert_eq!(parse_naesb_cycle("id3"), Some(Cycle::Intraday3));
        assert_eq!(parse_naesb_cycle("bogus"), None);
        let spring_gas_day: CivilDate = "2026-03-07".parse().unwrap();
        let (_z, day) = resolve_chicago_gas_day(spring_gas_day).unwrap();
        assert_eq!(day.duration_seconds(), 23 * 3600);
        let after_dst: CivilDate = "2026-03-08".parse().unwrap();
        let (_z2, day2) = resolve_chicago_gas_day(after_dst).unwrap();
        assert_eq!(day2.duration_seconds(), 24 * 3600);
    }
}
