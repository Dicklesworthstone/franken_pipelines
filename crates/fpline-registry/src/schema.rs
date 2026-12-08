use crate::{
    toml::{Table, Value},
    *,
};
use std::collections::BTreeSet;

#[derive(Clone)]
pub(crate) struct Reader<'a> {
    registry: &'a str,
    row: String,
    prefix: String,
    table: &'a Table,
}
impl<'a> Reader<'a> {
    pub(crate) fn new(registry: &'a str, row: &str, table: &'a Table) -> Self {
        Self {
            registry,
            row: row.into(),
            prefix: String::new(),
            table,
        }
    }
    fn path(&self, field: &str) -> String {
        if self.prefix.is_empty() {
            field.into()
        } else {
            format!("{}.{}", self.prefix, field)
        }
    }
    pub(crate) fn err(
        &self,
        field: &str,
        kind: ErrorKind,
        message: impl Into<String>,
    ) -> RegistryError {
        error(self.registry, &self.row, &self.path(field), kind, message)
    }
    pub(crate) fn invalid(&self, field: &str, message: impl Into<String>) -> RegistryError {
        self.err(field, ErrorKind::InvalidValue, message)
    }
    pub(crate) fn fields(&self, allowed: &[&str]) -> Result<(), RegistryError> {
        for key in self.table.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(self.err(key, ErrorKind::UnknownField, "unknown field"));
            }
        }
        Ok(())
    }
    fn get(&self, field: &str) -> Result<&'a Value, RegistryError> {
        self.table
            .get(field)
            .ok_or_else(|| self.err(field, ErrorKind::MissingField, "required field is absent"))
    }
    fn text(&self, field: &str) -> Result<&'a str, RegistryError> {
        match self.get(field)? {
            Value::Str(text) if !text.trim().is_empty() => Ok(text),
            Value::Str(_) => Err(self.invalid(field, "text must not be empty or whitespace")),
            _ => Err(self.err(field, ErrorKind::WrongType, "expected string")),
        }
    }
    pub(crate) fn string(&self, field: &str) -> Result<String, RegistryError> {
        self.text(field).map(str::to_owned)
    }
    fn optional(&self, field: &str) -> Result<Option<String>, RegistryError> {
        if self.table.contains_key(field) {
            self.string(field).map(Some)
        } else {
            Ok(None)
        }
    }
    pub(crate) fn uint(&self, field: &str) -> Result<u64, RegistryError> {
        match self.get(field)? {
            Value::Int(value) => u64::try_from(*value)
                .map_err(|_| self.invalid(field, "expected nonnegative integer")),
            _ => Err(self.err(field, ErrorKind::WrongType, "expected nonnegative integer")),
        }
    }
    fn signed(&self, field: &str) -> Result<i64, RegistryError> {
        match self.get(field)? {
            Value::Int(value) => Ok(*value),
            _ => Err(self.err(field, ErrorKind::WrongType, "expected integer")),
        }
    }
    fn boolean(&self, field: &str) -> Result<bool, RegistryError> {
        match self.get(field)? {
            Value::Bool(value) => Ok(*value),
            _ => Err(self.err(field, ErrorKind::WrongType, "expected boolean")),
        }
    }
    pub(crate) fn enumeration<T>(
        &self,
        field: &str,
        parse: fn(&str) -> Option<T>,
    ) -> Result<T, RegistryError> {
        parse(self.text(field)?).ok_or_else(|| self.invalid(field, "unregistered enum value"))
    }
    fn child(&self, field: &str) -> Result<Self, RegistryError> {
        match self.get(field)? {
            Value::Table(table) => Ok(Self {
                registry: self.registry,
                row: self.row.clone(),
                prefix: self.path(field),
                table,
            }),
            _ => Err(self.err(field, ErrorKind::WrongType, "expected inline record")),
        }
    }
    fn array(&self, field: &str) -> Result<&'a [Value], RegistryError> {
        match self.get(field)? {
            Value::Array(values) => Ok(values),
            _ => Err(self.err(field, ErrorKind::WrongType, "expected array")),
        }
    }
    fn children(&self, field: &str) -> Result<Vec<Self>, RegistryError> {
        self.array(field)?
            .iter()
            .enumerate()
            .map(|(index, value)| {
                if let Value::Table(table) = value {
                    Ok(Self {
                        registry: self.registry,
                        row: self.row.clone(),
                        prefix: format!("{}[{index}]", self.path(field)),
                        table,
                    })
                } else {
                    Err(self.err(
                        field,
                        ErrorKind::WrongType,
                        "expected array of inline records",
                    ))
                }
            })
            .collect()
    }
    fn strings(&self, field: &str) -> Result<Vec<String>, RegistryError> {
        self.array(field)?
            .iter()
            .map(|value| {
                if let Value::Str(text) = value {
                    if text.trim().is_empty() {
                        Err(self.invalid(field, "array text must not be blank"))
                    } else {
                        Ok(text.clone())
                    }
                } else {
                    Err(self.err(field, ErrorKind::WrongType, "expected array of strings"))
                }
            })
            .collect()
    }
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value.as_bytes()[value.len() - 1].is_ascii_alphanumeric()
}
fn dotted(value: &str) -> bool {
    value.contains('.')
        && value.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-')
                })
        })
        && value.len() <= 256
}
fn id(r: &Reader<'_>, field: &str) -> Result<String, RegistryError> {
    let text = r.string(field)?;
    if !identifier(&text) {
        return Err(r.invalid(field, "invalid canonical identity"));
    }
    Ok(text)
}
fn prefixed(r: &Reader<'_>, field: &str, prefix: &str) -> Result<String, RegistryError> {
    let value = id(r, field)?;
    if !value
        .strip_prefix(prefix)
        .is_some_and(|suffix| !suffix.is_empty())
    {
        return Err(r.invalid(field, format!("expected {prefix} identity")));
    }
    Ok(value)
}
fn dotted_id(r: &Reader<'_>, field: &str) -> Result<String, RegistryError> {
    let value = r.string(field)?;
    if !dotted(&value) {
        return Err(r.invalid(field, "expected dotted lowercase identity"));
    }
    Ok(value)
}
fn hex64(r: &Reader<'_>, field: &str) -> Result<String, RegistryError> {
    let text = r.string(field)?;
    if text.len() != 64
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    {
        return Err(r.invalid(field, "expected 64 lowercase hexadecimal digits"));
    }
    Ok(text)
}
fn ratio(r: Reader<'_>) -> Result<ExactRatio, RegistryError> {
    r.fields(&["numerator", "denominator"])?;
    let numerator = r.text("numerator")?;
    let denominator = r.text("denominator")?;
    let n = numerator
        .parse::<i128>()
        .map_err(|_| r.invalid("numerator", "outside signed i128 range"))?;
    let d = denominator
        .parse::<u128>()
        .map_err(|_| r.invalid("denominator", "outside unsigned u128 range"))?;
    if n.to_string() != numerator {
        return Err(r.invalid("numerator", "noncanonical signed decimal string"));
    }
    if d == 0 || d.to_string() != denominator {
        return Err(r.invalid("denominator", "expected positive canonical decimal string"));
    }
    let (mut a, mut b) = (n.unsigned_abs(), d);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    if a != 1 {
        return Err(r.invalid(
            "denominator",
            "rational must be reduced; zero has denominator 1",
        ));
    }
    Ok(ExactRatio {
        numerator: n,
        denominator: d,
    })
}
fn positive_ratio(r: &Reader<'_>, field: &str) -> Result<ExactRatio, RegistryError> {
    let value = ratio(r.child(field)?)?;
    if value.numerator <= 0 {
        return Err(r.invalid(field, "value must be positive"));
    }
    Ok(value)
}
fn citation(r: Reader<'_>) -> Result<Citation, RegistryError> {
    r.fields(&["reference", "locator", "digest", "origin"])?;
    let digest = r.child("digest")?;
    digest.fields(&["algorithm", "hex"])?;
    Ok(Citation {
        reference: r.string("reference")?,
        locator: r.string("locator")?,
        digest: ContentDigest {
            algorithm: digest.enumeration("algorithm", HashAlgorithm::parse)?,
            hex: hex64(&digest, "hex")?,
        },
        origin: r.enumeration("origin", EvidenceOrigin::parse)?,
    })
}
pub(crate) fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let year = u16::from(b[0] - b'0') * 1000
        + u16::from(b[1] - b'0') * 100
        + u16::from(b[2] - b'0') * 10
        + u16::from(b[3] - b'0');
    let month = (b[5] - b'0') * 10 + b[6] - b'0';
    let day = (b[8] - b'0') * 10 + b[9] - b'0';
    if year == 0 || !(1..=12).contains(&month) {
        return false;
    }
    let limit = match month {
        2 => {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    day > 0 && day <= limit
}
fn date(r: &Reader<'_>, field: &str) -> Result<DateKey, RegistryError> {
    let value = r.string(field)?;
    if !valid_date(&value) {
        return Err(r.invalid(field, "expected Gregorian YYYY-MM-DD in 0001..9999"));
    }
    Ok(DateKey(value))
}
fn utc(r: &Reader<'_>, field: &str) -> Result<UtcKey, RegistryError> {
    let value = r.string(field)?;
    let b = value.as_bytes();
    if b.len() != 20
        || !value.is_ascii()
        || !valid_date(&value[..10])
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
        || ![11, 12, 14, 15, 17, 18]
            .iter()
            .all(|&i| b[i].is_ascii_digit())
        || (b[11] - b'0') * 10 + b[12] - b'0' > 23
        || (b[14] - b'0') * 10 + b[15] - b'0' > 59
        || (b[17] - b'0') * 10 + b[18] - b'0' > 59
    {
        return Err(r.invalid(field, "expected whole-second UTC YYYY-MM-DDTHH:MM:SSZ"));
    }
    Ok(UtcKey(value))
}
fn effective(r: Reader<'_>) -> Result<EffectiveInterval, RegistryError> {
    r.fields(&["from", "to"])?;
    let from = date(&r, "from")?;
    let to = date(&r, "to")?;
    if from >= to {
        return Err(r.invalid("to", "effective interval must be nonempty and half-open"));
    }
    Ok(EffectiveInterval { from, to })
}
fn local(r: &Reader<'_>, field: &str) -> Result<LocalTime, RegistryError> {
    let s = r.text(field)?;
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' || ![0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit()) {
        return Err(r.invalid(field, "expected HH:MM"));
    }
    let hour = (b[0] - b'0') * 10 + b[1] - b'0';
    let minute = (b[3] - b'0') * 10 + b[4] - b'0';
    if hour > 23 || minute > 59 {
        return Err(r.invalid(field, "clock outside 00:00..23:59"));
    }
    Ok(LocalTime { hour, minute })
}
fn zone(r: &Reader<'_>, field: &str) -> Result<String, RegistryError> {
    let value = r.string(field)?;
    if value.len() > 128
        || !value.contains('/')
        || value.split('/').any(|part| {
            part.is_empty()
                || matches!(part, "." | "..")
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+'))
        })
    {
        return Err(r.invalid(
            field,
            "expected a canonical IANA zone name; actual lookup belongs to the pinned snapshot",
        ));
    }
    Ok(value)
}
fn url(r: &Reader<'_>, field: &str) -> Result<String, RegistryError> {
    let value = r.string(field)?;
    let rest = value
        .strip_prefix("https://")
        .ok_or_else(|| r.invalid(field, "expected HTTPS URL"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty()
        || authority.starts_with(':')
        || authority.starts_with("[]")
        || authority.contains('@')
        || authority.contains('{')
        || authority.contains('}')
        || !authority.is_ascii()
        || value.chars().any(char::is_whitespace)
        || value.chars().any(char::is_control)
    {
        return Err(r.invalid(
            field,
            "URL requires an explicit host without credentials or whitespace",
        ));
    }
    Ok(value)
}

pub(crate) fn unit(r: Reader<'_>) -> Result<UnitRow, RegistryError> {
    r.fields(&[
        "id",
        "kind",
        "exact_si",
        "representation",
        "target_scale",
        "rounding",
        "source",
    ])?;
    let id = r.string("id")?;
    let (expected_kind, expected_scale) = match id.as_str() {
        "Dth" | "MMBtu" | "GJ" => (UnitKind::Energy, 3),
        "Mcf" | "10^3m3" => (UnitKind::GasVolume, 3),
        "bbl" => (UnitKind::LiquidVolume, 2),
        "m3" => (UnitKind::LiquidVolume, 3),
        "bbl-mi" => (UnitKind::VolumeDistance, 2),
        "fraction" => (UnitKind::Fraction, 9),
        "fraction_delta" => (UnitKind::FractionDelta, 9),
        "Pa" => (UnitKind::Pressure, 3),
        "K" => (UnitKind::TemperatureAbsolute, 3),
        "delta_K" => (UnitKind::TemperatureDelta, 3),
        "h" | "s" => (UnitKind::Duration, 3),
        "hp_mechanical" | "W" => (UnitKind::Power, 3),
        "mi" | "m" => (UnitKind::Length, 3),
        _ => return Err(r.invalid("id", "unit is not in the version-1 kind/scale contract")),
    };
    let kind = r.enumeration("kind", UnitKind::parse)?;
    if kind != expected_kind {
        return Err(r.invalid("kind", "unit kind disagrees with the units contract"));
    }
    let scale = r.uint("target_scale")?;
    if scale != expected_scale {
        return Err(r.invalid(
            "target_scale",
            "unit target scale disagrees with the units contract",
        ));
    }
    let exact_si = positive_ratio(&r, "exact_si")?;
    if id == "Dth" && (exact_si.numerator(), exact_si.denominator()) != (52_752_792_631, 50) {
        return Err(r.invalid("exact_si", "Dth requires the canonical IT conversion to joules"));
    }
    Ok(UnitRow {
        id,
        kind,
        exact_si,
        representation: r.enumeration("representation", Representation::parse)?,
        target_scale: scale as u8,
        rounding: prefixed(&r, "rounding", "ROUND-")?,
        source: citation(r.child("source")?)?,
    })
}
pub(crate) fn basis(r: Reader<'_>) -> Result<BasisRow, RegistryError> {
    let kind = r.text("kind")?;
    let mut fields = vec!["id", "kind", "source"];
    fields.extend_from_slice(match kind {
        "gas" => &["pressure_pa", "temperature_k", "water"][..],
        "energy" => &["btu", "joules_per_btu"],
        "liquid" | "volume_distance" => &["liquid_basis"],
        "si_energy"
        | "dimensionless"
        | "absolute_pressure"
        | "absolute_temperature"
        | "temperature_delta"
        | "duration"
        | "power"
        | "length" => &[],
        _ => return Err(r.invalid("kind", "unknown basis kind")),
    });
    r.fields(&fields)?;
    let id = r.string("id")?;
    let valid_id = if kind == "si_energy" {
        id == "SI"
    } else if kind == "energy" {
        id.starts_with("BTU-") && identifier(&id) && id.len() > 4
    } else {
        id.starts_with("BASE-") && identifier(&id) && id.len() > 5
    };
    if !valid_id {
        return Err(r.invalid("id", "basis identity does not match its definition kind"));
    }
    let source = citation(r.child("source")?)?;
    if kind == "gas" && (!source.reference.starts_with("TRF-") || !identifier(&source.reference)) {
        return Err(r.invalid(
            "source.reference",
            "gas bases require a TRF- source reference",
        ));
    }
    let definition = match kind {
        "gas" => BasisDefinition::Gas {
            pressure_pa: positive_ratio(&r, "pressure_pa")?,
            temperature_k: positive_ratio(&r, "temperature_k")?,
            water: r.enumeration("water", WaterBasis::parse)?,
        },
        "energy" => BasisDefinition::Energy {
            definition: r.enumeration("btu", BtuDefinition::parse)?,
            joules_per_btu: positive_ratio(&r, "joules_per_btu")?,
        },
        "si_energy" => BasisDefinition::SiEnergy,
        "liquid" => BasisDefinition::Liquid {
            basis: r.enumeration("liquid_basis", LiquidBasis::parse)?,
        },
        "volume_distance" => BasisDefinition::VolumeDistance {
            basis: r.enumeration("liquid_basis", LiquidBasis::parse)?,
        },
        "dimensionless" => BasisDefinition::Dimensionless,
        "absolute_pressure" => BasisDefinition::AbsolutePressure,
        "absolute_temperature" => BasisDefinition::AbsoluteTemperature,
        "temperature_delta" => BasisDefinition::TemperatureDelta,
        "duration" => BasisDefinition::Duration,
        "power" => BasisDefinition::Power,
        "length" => BasisDefinition::Length,
        _ => return Err(r.invalid("kind", "unknown basis kind")),
    };
    Ok(BasisRow {
        id,
        definition,
        source,
    })
}
fn cycle_time(r: Reader<'_>) -> Result<CycleTime, RegistryError> {
    r.fields(&["day_offset", "time"])?;
    let offset = r.signed("day_offset")?;
    if !(-1..=1).contains(&offset) {
        return Err(r.invalid("day_offset", "cycle offset must be -1, 0 or 1"));
    }
    Ok(CycleTime {
        day_offset: offset as i8,
        time: local(&r, "time")?,
    })
}
fn cycle(r: Reader<'_>) -> Result<CycleRow, RegistryError> {
    r.fields(&[
        "id",
        "nominations",
        "confirmations",
        "scheduled",
        "flow",
        "bumping",
    ])?;
    let row = CycleRow {
        id: r.enumeration("id", CycleId::parse)?,
        nominations: cycle_time(r.child("nominations")?)?,
        confirmations: cycle_time(r.child("confirmations")?)?,
        scheduled: cycle_time(r.child("scheduled")?)?,
        flow: cycle_time(r.child("flow")?)?,
        bumping: r.enumeration("bumping", Bumping::parse)?,
    };
    let ordinal = |v: CycleTime| {
        i32::from(v.day_offset) * 1440 + i32::from(v.time.hour) * 60 + i32::from(v.time.minute)
    };
    if !(ordinal(row.nominations) < ordinal(row.confirmations)
        && ordinal(row.confirmations) < ordinal(row.scheduled)
        && ordinal(row.scheduled) <= ordinal(row.flow))
    {
        return Err(r.invalid(
            "flow",
            "cycle must satisfy nominations < confirmations < scheduled <= flow",
        ));
    }
    Ok(row)
}
pub(crate) fn gas_day(r: Reader<'_>) -> Result<GasDayCalendarRow, RegistryError> {
    r.fields(&[
        "id",
        "scope",
        "jurisdiction",
        "effective",
        "zone",
        "start",
        "naesb",
        "qualification",
        "tz_release",
        "tz_digest",
        "cycles",
        "source",
    ])?;
    let id = id(&r, "id")?;
    if !["CAL-", "CALENDAR-", "GASCAL-"]
        .iter()
        .any(|prefix| id.starts_with(prefix) && id.len() > prefix.len())
    {
        return Err(r.invalid("id", "expected calendar identity"));
    }
    let zone = zone(&r, "zone")?;
    let start = local(&r, "start")?;
    let naesb = r.boolean("naesb")?;
    if naesb && (zone != "America/Chicago" || start != (LocalTime { hour: 9, minute: 0 })) {
        return Err(r.invalid("start", "NAESB calendar requires 09:00 America/Chicago"));
    }
    let cycles: Vec<_> = r
        .children("cycles")?
        .into_iter()
        .map(cycle)
        .collect::<Result<_, _>>()?;
    let cycle_ids: BTreeSet<_> = cycles.iter().map(|c| c.id).collect();
    if cycles.len() != 5 || cycle_ids.len() != 5 {
        return Err(r.invalid(
            "cycles",
            "exactly the five distinct TIM/EVE/ID1/ID2/ID3 cycles are required",
        ));
    }
    let source = citation(r.child("source")?)?;
    if !source.reference.starts_with("TRF-") || !identifier(&source.reference) {
        return Err(r.invalid(
            "source.reference",
            "calendar requires a TRF- source reference",
        ));
    }
    let qualification = r.enumeration("qualification", CalendarQualification::parse)?;
    if (qualification == CalendarQualification::Synthetic)
        != (source.origin == EvidenceOrigin::Synthetic)
        || qualification == CalendarQualification::Reviewed
            && source.origin != EvidenceOrigin::Captured
    {
        return Err(r.invalid(
            "qualification",
            "synthetic and reviewed calendars must retain matching source origin",
        ));
    }
    Ok(GasDayCalendarRow {
        id,
        scope: id_field(&r, "scope")?,
        jurisdiction: id_field(&r, "jurisdiction")?,
        effective: effective(r.child("effective")?)?,
        zone,
        start,
        naesb,
        qualification,
        tz_release: r.string("tz_release")?,
        tz_digest: r
            .text("tz_digest")?
            .parse()
            .map_err(|_| r.invalid("tz_digest", "expected BLAKE3 digest"))?,
        cycles,
        source,
    })
}
fn id_field(r: &Reader<'_>, field: &str) -> Result<String, RegistryError> {
    id(r, field)
}
pub(crate) fn business_day(r: Reader<'_>) -> Result<BusinessDayCalendarRow, RegistryError> {
    r.fields(&[
        "id",
        "scope",
        "jurisdiction",
        "governing_rule",
        "effective",
        "zone",
        "weekend",
        "observance",
        "holidays",
        "roll",
        "source",
    ])?;
    let weekend: Vec<_> = r
        .strings("weekend")?
        .iter()
        .map(|s| Weekday::parse(s).ok_or_else(|| r.invalid("weekend", "unknown weekday")))
        .collect::<Result<_, _>>()?;
    if weekend.len() >= 7 {
        return Err(r.invalid(
            "weekend",
            "calendar must have at least one possible business weekday",
        ));
    }
    let observance = r.enumeration("observance", Observance::parse)?;
    let holidays: Vec<_> = r
        .children("holidays")?
        .into_iter()
        .map(|h| {
            h.fields(&["date", "observed", "source"])?;
            Ok(HolidayRow {
                date: date(&h, "date")?,
                observed: date(&h, "observed")?,
                source: citation(h.child("source")?)?,
            })
        })
        .collect::<Result<_, RegistryError>>()?;
    let effective = effective(r.child("effective")?)?;
    if observance == Observance::None && holidays.iter().any(|h| h.date != h.observed) {
        return Err(r.invalid("observance", "none cannot shift a holiday's date"));
    }
    if holidays.iter().any(|h| !effective.contains(&h.observed)) {
        return Err(r.invalid(
            "holidays",
            "observed holiday is outside this calendar's effective interval",
        ));
    }
    Ok(BusinessDayCalendarRow {
        id: id(&r, "id")?,
        scope: id(&r, "scope")?,
        jurisdiction: id(&r, "jurisdiction")?,
        governing_rule: r.string("governing_rule")?,
        effective,
        zone: zone(&r, "zone")?,
        weekend,
        observance,
        holidays,
        roll: r.enumeration("roll", RollConvention::parse)?,
        source: citation(r.child("source")?)?,
    })
}
pub(crate) fn tolerance(r: Reader<'_>) -> Result<ToleranceRow, RegistryError> {
    r.fields(&["id", "qoi", "kind", "value", "class", "source", "owner"])?;
    let kind = r.enumeration("kind", ToleranceKind::parse)?;
    let value = ratio(r.child("value")?)?;
    if value.numerator < 0 || kind == ToleranceKind::Ulp && value.denominator != 1 {
        return Err(r.invalid(
            "value",
            "tolerance must be nonnegative; ULP tolerance must be integral",
        ));
    }
    let class = r.enumeration("class", DeterminismClass::parse)?;
    if class == DeterminismClass::Exact && value.numerator != 0 {
        return Err(r.invalid("value", "Exact comparisons have zero tolerance"));
    }
    Ok(ToleranceRow {
        id: prefixed(&r, "id", "TOL-")?,
        qoi: r.string("qoi")?,
        kind,
        value,
        class,
        source: citation(r.child("source")?)?,
        owner: r.string("owner")?,
        content_digest: hash(toml::canonical(r.table).as_bytes()),
    })
}

pub(crate) fn source_card(r: Reader<'_>) -> Result<SourceCard, RegistryError> {
    r.fields(&[
        "source_key",
        "publisher",
        "url_template",
        "content",
        "granularity",
        "latency",
        "format",
        "access",
        "feeds",
        "tag",
        "last_verified",
        "access_terms",
        "parser_ids",
    ])?;
    let latency = r.child("latency")?;
    latency.fields(&["expected_seconds", "tolerance_seconds"])?;
    let feeds = r.strings("feeds")?;
    let parser_ids = r.strings("parser_ids")?;
    if feeds.iter().any(|s| !identifier(s)) {
        return Err(r.invalid("feeds", "invalid feed identity"));
    }
    if parser_ids.iter().any(|s| !identifier(s)) {
        return Err(r.invalid("parser_ids", "invalid parser identity"));
    }
    Ok(SourceCard {
        source_key: dotted_id(&r, "source_key")?,
        publisher: r.string("publisher")?,
        url_template: url(&r, "url_template")?,
        content: r.string("content")?,
        granularity: r.string("granularity")?,
        latency: Latency {
            expected_seconds: latency.uint("expected_seconds")?,
            tolerance_seconds: latency.uint("tolerance_seconds")?,
        },
        format: id(&r, "format")?,
        access: r.enumeration("access", SourceAccess::parse)?,
        feeds,
        tag: r.string("tag")?,
        last_verified: date(&r, "last_verified")?,
        access_terms: id(&r, "access_terms")?,
        parser_ids,
    })
}
fn artifact_scope(r: &Reader<'_>, field: &str) -> Result<String, RegistryError> {
    let value = r.string(field)?;
    if value.len() > 1024
        || value.split('/').any(|part| {
            part.is_empty()
                || matches!(part, "." | "..")
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    {
        return Err(r.invalid(
            field,
            "scope requires canonical nonempty path segments without traversal or escapes",
        ));
    }
    Ok(value)
}
pub(crate) fn access_terms(r: Reader<'_>) -> Result<AccessTerms, RegistryError> {
    r.fields(&[
        "id",
        "licence_class",
        "artifact_scope",
        "rights_holder",
        "licence_sha256",
        "attribution",
        "robots",
        "terms_url",
        "terms_sha256",
        "access_method",
        "automated_access",
        "key_requirement",
        "grants",
        "permission_refs",
        "owner_ruling_refs",
        "valid",
    ])?;
    let robots = r.child("robots")?;
    robots.fields(&["fetched_at", "sha256", "agent", "disallow"])?;
    let disallow = robots.strings("disallow")?;
    if disallow
        .iter()
        .any(|s| !(s.starts_with('/') || s == "*") || s.chars().any(char::is_whitespace))
    {
        return Err(robots.invalid("disallow", "robots paths must start with / or be *"));
    }
    let automated_access = r.enumeration("automated_access", AutomatedAccess::parse)?;
    let access_method = r.enumeration("access_method", AccessMethod::parse)?;
    let parent_scope = artifact_scope(&r, "artifact_scope")?;
    let key_requirement = r.enumeration("key_requirement", KeyRequirement::parse)?;
    if access_method == AccessMethod::AuthenticatedApi
        && key_requirement != KeyRequirement::Required
    {
        return Err(r.invalid("key_requirement", "authenticated API access requires a key"));
    }
    let permission_refs = r.strings("permission_refs")?;
    let owner_ruling_refs = r.strings("owner_ruling_refs")?;
    if permission_refs
        .iter()
        .chain(&owner_ruling_refs)
        .any(|s| !identifier(s))
    {
        return Err(r.invalid(
            "permission_refs",
            "permission and owner-ruling references must be identities",
        ));
    }
    let grants: Vec<_> = r
        .children("grants")?
        .into_iter()
        .map(|g| {
            g.fields(&[
                "operation",
                "scope",
                "conditions",
                "expires_at",
                "permission_ref",
            ])?;
            let operation = g.enumeration("operation", AccessOperation::parse)?;
            if operation == AccessOperation::Fetch
                && (automated_access == AutomatedAccess::Prohibited
                    || access_method == AccessMethod::ManualImport)
            {
                return Err(g.invalid(
                    "operation",
                    "automated fetch contradicts the recorded access restrictions",
                ));
            }
            let scope = artifact_scope(&g, "scope")?;
            if scope != parent_scope && !scope.starts_with(&format!("{parent_scope}/")) {
                return Err(g.invalid("scope", "operation grant exceeds its artifact scope"));
            }
            let permission_ref = id(&g, "permission_ref")?;
            if !permission_refs.contains(&permission_ref)
                && !owner_ruling_refs.contains(&permission_ref)
            {
                return Err(g.invalid(
                    "permission_ref",
                    "grant must resolve to an explicit permission or owner ruling",
                ));
            }
            Ok(OperationGrant {
                operation,
                scope,
                conditions: g.strings("conditions")?,
                expires_at: utc(&g, "expires_at")?,
                permission_ref,
            })
        })
        .collect::<Result<_, RegistryError>>()?;
    Ok(AccessTerms {
        id: id(&r, "id")?,
        licence_class: r.enumeration("licence_class", LicenceClass::parse)?,
        artifact_scope: parent_scope,
        rights_holder: r.string("rights_holder")?,
        licence_sha256: hex64(&r, "licence_sha256")?,
        attribution: r.string("attribution")?,
        robots: RobotsEvidence {
            fetched_at: utc(&robots, "fetched_at")?,
            sha256: hex64(&robots, "sha256")?,
            agent: robots.string("agent")?,
            disallow,
        },
        terms_url: url(&r, "terms_url")?,
        terms_sha256: hex64(&r, "terms_sha256")?,
        access_method,
        automated_access,
        key_requirement,
        grants,
        permission_refs,
        owner_ruling_refs,
        valid: r.boolean("valid")?,
    })
}
pub(crate) fn source_links(
    name: &str,
    cards: &[SourceCard],
    terms: &[AccessTerms],
) -> Result<(), RegistryError> {
    for card in cards {
        let row = terms
            .iter()
            .find(|t| t.id == card.access_terms)
            .ok_or_else(|| {
                error(
                    name,
                    &card.source_key,
                    "access_terms",
                    ErrorKind::InvalidValue,
                    "reference has no AccessTerms row in this registry",
                )
            })?;
        if card.access == SourceAccess::PublicKeyless
            && row.key_requirement == KeyRequirement::Required
        {
            return Err(error(
                name,
                &card.source_key,
                "access",
                ErrorKind::InvalidValue,
                "public_keyless contradicts the AccessTerms key requirement",
            ));
        }
        if card.access == SourceAccess::Keyed && row.key_requirement == KeyRequirement::None {
            return Err(error(
                name,
                &card.source_key,
                "access",
                ErrorKind::InvalidValue,
                "keyed access requires an explicit key requirement",
            ));
        }
    }
    Ok(())
}
fn action(r: Reader<'_>) -> Result<FixAction, RegistryError> {
    r.fields(&["verb", "arguments"])?;
    let mut seen_names = BTreeSet::new();
    let arguments = r
        .children("arguments")?
        .into_iter()
        .map(|a| {
            let kind = a.text("kind")?;
            let value = match kind {
                "literal" => {
                    a.fields(&["name", "kind", "value"])?;
                    ActionValue::Literal(a.string("value")?)
                }
                "binding" => {
                    a.fields(&["name", "kind", "binding", "schema"])?;
                    ActionValue::Binding {
                        name: id(&a, "binding")?,
                        schema: a.string("schema")?,
                    }
                }
                _ => return Err(a.invalid("kind", "action argument must be literal or binding")),
            };
            let name = id(&a, "name")?;
            if !seen_names.insert(name.clone()) {
                return Err(a.err(
                    "name",
                    ErrorKind::DuplicateIdentity,
                    "duplicate argument name in fix action",
                ));
            }
            Ok(ActionArgument { name, value })
        })
        .collect::<Result<_, RegistryError>>()?;
    Ok(FixAction {
        verb: dotted_id(&r, "verb")?,
        arguments,
    })
}
pub(crate) fn refusal(r: Reader<'_>) -> Result<RefusalRow, RegistryError> {
    r.fields(&[
        "code",
        "family",
        "exit",
        "title",
        "why",
        "disposition",
        "fix",
        "retryable",
        "docs",
    ])?;
    let code = r.uint("code")?;
    if !(1..=999).contains(&code) {
        return Err(r.invalid("code", "refusal code must be 1..999"));
    }
    let exit = r.uint("exit")?;
    if !(1..=255).contains(&exit) {
        return Err(r.invalid(
            "exit",
            "refusal exit must be nonzero and fit a process exit code",
        ));
    }
    let fix: Vec<_> = r
        .children("fix")?
        .into_iter()
        .map(action)
        .collect::<Result<_, _>>()?;
    if fix.is_empty() {
        return Err(r.invalid("fix", "at least one typed next action is required"));
    }
    Ok(RefusalRow {
        code: code as u16,
        family: id(&r, "family")?,
        exit: exit as u8,
        title: r.string("title")?,
        why: r.string("why")?,
        disposition: r.string("disposition")?,
        fix,
        retryable: r.boolean("retryable")?,
        docs: r.string("docs")?,
    })
}
pub(crate) fn verb(r: Reader<'_>) -> Result<VerbRow, RegistryError> {
    r.fields(&[
        "id",
        "class",
        "effect",
        "key_family",
        "modes",
        "input_schema",
        "output_schema",
        "refusals",
        "idempotency",
        "examples",
        "mcp_cluster",
        "tui_view",
        "required_principal",
    ])?;
    let verb_id = dotted_id(&r, "id")?;
    let class = r.enumeration("class", VerbClass::parse)?;
    let effect = r.enumeration("effect", VerbEffect::parse)?;
    // Class controls the invocation surface. Effect describes its domain
    // consequence: an internal preparation and a reserved record can both
    // append records without sharing principal or release requirements.
    if !matches!(
        (class, effect),
        (VerbClass::Read | VerbClass::Compute, VerbEffect::None)
            | (VerbClass::Prepare, VerbEffect::Record | VerbEffect::Effect)
            | (VerbClass::Record, VerbEffect::Record)
            | (VerbClass::Admin, VerbEffect::Admin)
    ) {
        return Err(r.invalid("effect", "effect is not permitted for this verb class"));
    }
    let key_family = r.optional("key_family")?;
    if key_family.as_ref().is_some_and(|key| !identifier(key)) {
        return Err(r.invalid("key_family", "invalid key family"));
    }
    let idempotency = r.enumeration("idempotency", Idempotency::parse)?;
    if (idempotency == Idempotency::Required) != key_family.is_some() {
        return Err(r.invalid(
            "key_family",
            "required idempotency needs a key family; none must not have one",
        ));
    }
    match class {
        VerbClass::Read | VerbClass::Compute if idempotency != Idempotency::None => {
            return Err(r.invalid(
                "idempotency",
                "read and compute verbs must not require a domain-write key",
            ));
        }
        VerbClass::Prepare | VerbClass::Record | VerbClass::Admin
            if idempotency != Idempotency::Required =>
        {
            return Err(r.invalid("idempotency", "prepare, record and admin verbs require a key"));
        }
        _ => {}
    }
    let modes: Vec<_> = r
        .strings("modes")?
        .iter()
        .map(|s| Mode::parse(s).ok_or_else(|| r.invalid("modes", "mode must be G, S or L")))
        .collect::<Result<_, _>>()?;
    if modes.is_empty() {
        return Err(r.invalid("modes", "at least one mode is required"));
    }
    let refusals: Vec<_> = r
        .array("refusals")?
        .iter()
        .map(|value| match value {
            Value::Int(code) if (1..=999).contains(code) => Ok(*code as u16),
            _ => Err(r.invalid("refusals", "refusals must be integer codes in 1..999")),
        })
        .collect::<Result<_, _>>()?;
    let mut seen_examples = BTreeSet::new();
    let examples: Vec<_> = r
        .children("examples")?
        .into_iter()
        .map(|e| {
            e.fields(&["description", "argv"])?;
            let argv = e.strings("argv")?;
            let words: Vec<_> = cli_command_words(&verb_id).collect();
            if argv.len() < words.len() + 1
                || argv[0] != "fpline"
                || !words
                    .iter()
                    .enumerate()
                    .all(|(i, word)| argv[i + 1] == *word)
            {
                return Err(e.invalid(
                    "argv",
                    "example must invoke fpline and this verb's ordered command words",
                ));
            }
            if !seen_examples.insert(argv.clone()) {
                return Err(e.invalid("argv", "examples must be distinct"));
            }
            Ok(VerbExample {
                description: e.string("description")?,
                argv,
            })
        })
        .collect::<Result<_, RegistryError>>()?;
    if examples.len() < 2 {
        return Err(r.invalid("examples", "at least two examples are required"));
    }
    let required_principal = r.optional("required_principal")?;
    if required_principal.as_ref().is_some_and(|p| !identifier(p)) {
        return Err(r.invalid("required_principal", "invalid principal"));
    }
    if class == VerbClass::Admin && required_principal.is_none() {
        return Err(r.invalid(
            "required_principal",
            "administrative verbs require an explicit reserved principal",
        ));
    }
    let mcp_cluster = id(&r, "mcp_cluster")?;
    let tui_view = id(&r, "tui_view")?;
    if (class == VerbClass::Admin
        || class == VerbClass::Record && required_principal.is_some())
        && mcp_cluster != "none"
    {
        return Err(r.invalid(
            "mcp_cluster",
            "admin and reserved record verbs must not expose an MCP tool",
        ));
    }
    if class == VerbClass::Admin && tui_view != "none" {
        return Err(r.invalid("tui_view", "admin verbs must not expose a TUI action"));
    }
    Ok(VerbRow {
        id: verb_id,
        class,
        effect,
        key_family,
        modes,
        input_schema: r.string("input_schema")?,
        output_schema: r.string("output_schema")?,
        refusals,
        idempotency,
        examples,
        mcp_cluster,
        tui_view,
        required_principal,
    })
}

/// This is a schema check, not the implementation of the support algebra. The
/// K-layer owner interprets these fixed version-1 contracts in fpline-claim.
pub(crate) fn transform(r: Reader<'_>) -> Result<TransformRow, RegistryError> {
    r.fields(&[
        "id", "operator", "support_mapping", "required_input_roles", "coverage_rule",
        "validity_rule", "dimensional_contract", "uncertainty_dependence", "spec_ref",
    ])?;
    let operator = r.enumeration("operator", TransformOperator::parse)?;
    let expected_id = format!("transform.{}", operator.as_str());
    let transform_id = dotted_id(&r, "id")?;
    if transform_id != expected_id {
        return Err(r.invalid("id", "version 1 uses the operator's transform.<operator> identity"));
    }
    let (support, roles, coverage, validity, dimensions, dependence):
        (&str, &[&str], &str, &str, &str, &str) = match operator {
        TransformOperator::Pointwise => (
            "intersection", &["flow", "heating_value"], "shared_support", "intersection",
            "volume_times_heating_value", "qualified_joint_law",
        ),
        TransformOperator::AdditiveUnion => (
            "union", &["series"], "overlap_once", "intersection",
            "same_additive_kind_and_basis", "dependence_retained",
        ),
        TransformOperator::Integrate => (
            "interval", &["rate"], "measured_duration", "intersection",
            "rate_times_duration", "dependence_retained",
        ),
        TransformOperator::SpatialAggregate => (
            "disjoint_union", &["population"], "populations_preserve_gaps", "intersection",
            "additive_or_energy_weighted_heat", "qualified_joint_law",
        ),
        TransformOperator::IdentityJoin => (
            "matching_identities", &["left", "right"], "unmatched_are_missing", "intersection",
            "preserve_operand_kinds", "dependence_retained",
        ),
        TransformOperator::Pushforward => (
            "declared_map", &["input", "map"], "mapped_coverage", "qualified_map",
            "map_preserves_kind_and_basis", "qualified_map",
        ),
    };
    for (field, expected) in [
        ("support_mapping", support), ("coverage_rule", coverage),
        ("validity_rule", validity), ("dimensional_contract", dimensions),
        ("uncertainty_dependence", dependence), ("spec_ref", "spec:BD-032"),
    ] {
        if r.text(field)? != expected {
            return Err(r.invalid(field, "field disagrees with the registered version-1 operator"));
        }
    }
    let input_roles = r.strings("required_input_roles")?;
    if !input_roles.iter().map(String::as_str).eq(roles.iter().copied()) {
        return Err(r.invalid("required_input_roles", "input role set disagrees with the operator"));
    }
    Ok(TransformRow {
        id: transform_id,
        operator,
        support_mapping: support.into(),
        required_input_roles: input_roles,
        coverage_rule: coverage.into(),
        validity_rule: validity.into(),
        dimensional_contract: dimensions.into(),
        uncertainty_dependence: dependence.into(),
        spec_ref: "spec:BD-032".into(),
    })
}

pub(crate) fn transforms_complete(name: &str, rows: &[TransformRow]) -> Result<(), RegistryError> {
    // Fixed identities plus duplicate checks in group imply one of each here.
    if rows.len() != 6 {
        return Err(error(
            name, "<document>", "transforms", ErrorKind::InvalidValue,
            "version 1 requires all six distinct operator contracts",
        ));
    }
    Ok(())
}

pub(crate) fn calendar_editions(
    name: &str,
    calendars: &[GasDayCalendarRow],
    business: &[BusinessDayCalendarRow],
) -> Result<(), RegistryError> {
    fn check(
        name: &str,
        rows: Vec<(&str, &str, &str, &EffectiveInterval)>,
    ) -> Result<(), RegistryError> {
        for (i, (id, scope, jurisdiction, interval)) in rows.iter().enumerate() {
            for (_, other_scope, other_jurisdiction, other) in &rows[..i] {
                if scope == other_scope
                    && jurisdiction == other_jurisdiction
                    && interval.from < other.to
                    && other.from < interval.to
                {
                    return Err(error(
                        name,
                        id,
                        "effective",
                        ErrorKind::InvalidValue,
                        "overlapping editions at the same scope and jurisdiction",
                    ));
                }
            }
        }
        Ok(())
    }
    check(
        name,
        calendars
            .iter()
            .map(|r| {
                (
                    r.id.as_str(),
                    r.scope.as_str(),
                    r.jurisdiction.as_str(),
                    &r.effective,
                )
            })
            .collect(),
    )?;
    check(
        name,
        business
            .iter()
            .map(|r| {
                (
                    r.id.as_str(),
                    r.scope.as_str(),
                    r.jurisdiction.as_str(),
                    &r.effective,
                )
            })
            .collect(),
    )
}

/// Only declared sets are reordered. Example argv, conditions, examples and
/// fallback action preference remain ordered and remain part of the digest.
pub(crate) fn normalize(
    name: &str,
    row: &str,
    prefix: &str,
    value: &mut Value,
) -> Result<(), RegistryError> {
    match value {
        Value::Table(fields) => {
            for (key, child) in fields {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                match key.as_str() {
                    "modes" | "weekend" | "feeds" | "parser_ids" | "disallow"
                    | "permission_refs" | "owner_ruling_refs" | "required_input_roles" => {
                        let Value::Array(items) = child else {
                            return Err(error(
                                name,
                                row,
                                &path,
                                ErrorKind::WrongType,
                                "expected string set",
                            ));
                        };
                        let mut keyed = Vec::with_capacity(items.len());
                        let mut seen = BTreeSet::new();
                        for item in std::mem::take(items) {
                            let Value::Str(key) = &item else {
                                return Err(error(
                                    name,
                                    row,
                                    &path,
                                    ErrorKind::WrongType,
                                    "expected string set",
                                ));
                            };
                            if !seen.insert(key.clone()) {
                                return Err(error(
                                    name,
                                    row,
                                    &path,
                                    ErrorKind::DuplicateIdentity,
                                    "duplicate set member",
                                ));
                            }
                            keyed.push((key.clone(), item));
                        }
                        keyed.sort_by(|a, b| a.0.cmp(&b.0));
                        *items = keyed.into_iter().map(|(_, v)| v).collect();
                    }
                    "refusals" => {
                        let Value::Array(items) = child else {
                            return Err(error(
                                name,
                                row,
                                &path,
                                ErrorKind::WrongType,
                                "expected refusal-code set",
                            ));
                        };
                        let mut numbers = Vec::new();
                        for item in items.iter() {
                            if let Value::Int(n) = item {
                                numbers.push(*n);
                            } else {
                                return Err(error(
                                    name,
                                    row,
                                    &path,
                                    ErrorKind::WrongType,
                                    "expected refusal-code set",
                                ));
                            }
                        }
                        numbers.sort_unstable();
                        if numbers.windows(2).any(|p| p[0] == p[1]) {
                            return Err(error(
                                name,
                                row,
                                &path,
                                ErrorKind::DuplicateIdentity,
                                "duplicate refusal code",
                            ));
                        }
                        *items = numbers.into_iter().map(Value::Int).collect();
                    }
                    "cycles" | "holidays" | "arguments" | "grants" => {
                        let Value::Array(items) = child else {
                            return Err(error(
                                name,
                                row,
                                &path,
                                ErrorKind::WrongType,
                                "expected record set",
                            ));
                        };
                        let mut keyed = Vec::with_capacity(items.len());
                        let mut seen = BTreeSet::new();
                        for item in std::mem::take(items) {
                            let Value::Table(table) = &item else {
                                return Err(error(
                                    name,
                                    row,
                                    &path,
                                    ErrorKind::WrongType,
                                    "expected record set",
                                ));
                            };
                            let r = Reader {
                                registry: name,
                                row: row.into(),
                                prefix: path.clone(),
                                table,
                            };
                            let identity = match key.as_str() {
                                "cycles" => r.string("id")?,
                                "holidays" => r.string("date")?,
                                "arguments" => r.string("name")?,
                                _ => format!("{}\0{}", r.text("operation")?, r.text("scope")?),
                            };
                            if !seen.insert(identity.clone()) {
                                return Err(error(
                                    name,
                                    row,
                                    &path,
                                    ErrorKind::DuplicateIdentity,
                                    "duplicate record identity",
                                ));
                            }
                            keyed.push((identity, item));
                        }
                        keyed.sort_by(|a, b| a.0.cmp(&b.0));
                        *items = keyed.into_iter().map(|(_, v)| v).collect();
                    }
                    _ => {}
                }
                normalize(name, row, &path, child)?;
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter_mut().enumerate() {
                normalize(name, row, &format!("{prefix}[{index}]"), child)?;
            }
        }
        _ => {}
    }
    Ok(())
}
