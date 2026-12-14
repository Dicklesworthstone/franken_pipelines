//! Strict, versioned S0 registry loading (BD-017).
//!
//! Canonical bytes retain schema, epoch and every validated field. Loading a row
//! checks its data contract; it does not verify its cited source or authorize use.
#![forbid(unsafe_code)]
#[path = "bin/registry-check.rs"]
mod cli;
pub mod canonical;
pub mod gate_eval;
mod model;
pub mod open_queue;
pub mod refusal_rules;
mod schema;
mod toml;
pub mod wording;
/// The bounded TOML syntax shared by domain-owned registries. Parsing and
/// canonicalization do not validate a domain schema or confer authority.
pub mod profile {
    pub use crate::toml::{MAX_BYTES, Table, Value, canonical, parse};
}
pub use cli::run_cli;
pub use model::*;

// Registry consumers share the catalog's identity and digest value types.
pub use fpline_core::{Digest, EffectDigest, WorldId, ids::RuntimeId};
pub use fpline_core::hash::{hash, keyed_hash};
use std::{collections::BTreeSet, fmt};
use toml::{Table, Value};

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_REGISTRY_BYTES: usize = toml::MAX_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorKind {
    Syntax,
    MissingField,
    UnknownField,
    WrongType,
    InvalidValue,
    DuplicateIdentity,
    UnsupportedSchema,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryError {
    pub registry: String,
    pub row: String,
    pub field: String,
    pub kind: ErrorKind,
    pub message: String,
}
impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "registry {}, row {}, field {}: {}",
            self.registry, self.row, self.field, self.message
        )
    }
}
impl std::error::Error for RegistryError {}
fn error(
    registry: &str,
    row: &str,
    field: &str,
    kind: ErrorKind,
    message: impl Into<String>,
) -> RegistryError {
    RegistryError {
        registry: registry.into(),
        row: row.into(),
        field: field.into(),
        kind,
        message: message.into(),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Registry {
    kind: RegistryKind,
    epoch: u64,
    rows: Rows,
    canonical: String,
    digest: Digest,
}
impl Registry {
    pub fn load(name: &str, text: &str) -> Result<Self, RegistryError> {
        let mut doc = toml::parse(text)
            .map_err(|e| error(name, "<document>", "<syntax>", ErrorKind::Syntax, e))?;
        let header = schema::Reader::new(name, "<document>", &doc);
        let version = header.uint("schema_version")?;
        if version != u64::from(SCHEMA_VERSION) {
            return Err(header.err(
                "schema_version",
                ErrorKind::UnsupportedSchema,
                "only schema version 1 is supported",
            ));
        }
        let kind = header.enumeration("registry", RegistryKind::parse)?;
        let epoch = header.uint("epoch")?;
        if epoch == 0 {
            return Err(header.invalid("epoch", "epoch must be positive"));
        }
        let arrays: &[&str] = match kind {
            RegistryKind::Units => &["units"],
            RegistryKind::Bases => &["bases"],
            RegistryKind::GasDayCalendars => &["calendars", "business_days"],
            RegistryKind::Tolerances => &["tolerances"],
            RegistryKind::SourceSchema => &["sources", "access_terms"],
            RegistryKind::Refusals => &["refusals"],
            RegistryKind::Verbs => &["verbs"],
            RegistryKind::Transforms => &["transforms"],
        };
        let mut allowed = vec!["registry", "schema_version", "epoch"];
        allowed.extend_from_slice(arrays);
        header.fields(&allowed)?;
        let rows = match kind {
            RegistryKind::Units => Rows::Units(group(name, &mut doc, "units", "id", schema::unit)?),
            RegistryKind::Bases => {
                Rows::Bases(group(name, &mut doc, "bases", "id", schema::basis)?)
            }
            RegistryKind::GasDayCalendars => {
                let calendars = group(name, &mut doc, "calendars", "id", schema::gas_day)?;
                let business_days =
                    group(name, &mut doc, "business_days", "id", schema::business_day)?;
                schema::calendar_editions(name, &calendars, &business_days)?;
                Rows::GasDayCalendars {
                    calendars,
                    business_days,
                }
            }
            RegistryKind::Tolerances => Rows::Tolerances(group(
                name,
                &mut doc,
                "tolerances",
                "id",
                schema::tolerance,
            )?),
            RegistryKind::SourceSchema => {
                let sources = group(name, &mut doc, "sources", "source_key", schema::source_card)?;
                let access_terms =
                    group(name, &mut doc, "access_terms", "id", schema::access_terms)?;
                schema::source_links(name, &sources, &access_terms)?;
                Rows::SourceSchema {
                    sources,
                    access_terms,
                }
            }
            RegistryKind::Refusals => {
                Rows::Refusals(group(name, &mut doc, "refusals", "code", schema::refusal)?)
            }
            RegistryKind::Verbs => Rows::Verbs(group(name, &mut doc, "verbs", "id", schema::verb)?),
            RegistryKind::Transforms => {
                let transforms = group(name, &mut doc, "transforms", "id", schema::transform)?;
                schema::transforms_complete(name, &transforms)?;
                Rows::Transforms(transforms)
            }
        };
        let canonical = toml::canonical(&doc);
        if canonical.len() > MAX_REGISTRY_BYTES {
            return Err(error(
                name,
                "<document>",
                "<canonical>",
                ErrorKind::InvalidValue,
                "canonical output exceeds the 4 MiB replay bound",
            ));
        }
        if let Rows::Refusals(ref refusals) = rows
            && let Err(errs) = refusal_rules::validate_refusal_rows(refusals)
            && let Some(first) = errs.into_iter().next()
        {
            return Err(RegistryError {
                registry: name.into(),
                ..first
            });
        }
        let digest = hash(canonical.as_bytes());
        Ok(Self {
            kind,
            epoch,
            rows,
            canonical,
            digest,
        })
    }
    pub const fn kind(&self) -> RegistryKind {
        self.kind
    }
    pub const fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn rows(&self) -> &Rows {
        &self.rows
    }
    pub fn canonical_toml(&self) -> &str {
        &self.canonical
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }

    pub fn tolerance(&self, id: &str) -> Result<&ToleranceRow, ToleranceUnavailable> {
        if let Rows::Tolerances(rows) = &self.rows
            && let Some(row) = rows.iter().find(|row| row.id == id)
        {
            return Ok(row);
        }
        Err(ToleranceUnavailable { id: id.into() })
    }
    /// Select the applicable gas-day edition without treating its qualification
    /// as a permission to use it. Never fall back to the first loaded row.
    pub fn gas_day_calendar(
        &self,
        scope: &str,
        jurisdiction: &str,
        date: &str,
    ) -> Option<&GasDayCalendarRow> {
        let Rows::GasDayCalendars { calendars, .. } = &self.rows else {
            return None;
        };
        if !schema::valid_date(date) {
            return None;
        }
        calendars.iter().find(|row| {
            row.scope == scope
                && row.jurisdiction == jurisdiction
                && row.effective.from.as_str() <= date
                && date < row.effective.to.as_str()
        })
    }

    /// Select by the caller's exact scope and jurisdiction. No shared holiday
    /// default, expired-edition fallback or derived deadline is supplied.
    pub fn business_day_calendar(
        &self,
        scope: &str,
        jurisdiction: &str,
        date: &str,
    ) -> Result<&BusinessDayCalendarRow, CalendarUnavailable> {
        if schema::valid_date(date)
            && let Rows::GasDayCalendars { business_days, .. } = &self.rows
            && let Some(row) = business_days.iter().find(|row| {
                row.scope == scope
                    && row.jurisdiction == jurisdiction
                    && row.effective.from.as_str() <= date
                    && date < row.effective.to.as_str()
            })
        {
            return Ok(row);
        }
        Err(CalendarUnavailable {
            scope: scope.into(),
            jurisdiction: jurisdiction.into(),
            date: date.into(),
        })
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToleranceUnavailable {
    pub id: String,
}
impl ToleranceUnavailable {
    pub const fn refusal_code(&self) -> u16 {
        187
    }
    pub const fn exit_code(&self) -> u8 {
        3
    }
}
impl fmt::Display for ToleranceUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FPLINE-REF-187 ToleranceUnregistered: {}", self.id)
    }
}
impl std::error::Error for ToleranceUnavailable {}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalendarUnavailable {
    pub scope: String,
    pub jurisdiction: String,
    pub date: String,
}
impl fmt::Display for CalendarUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unavailable{{missing_business_day_calendar}}: scope {}, jurisdiction {}, date {}",
            self.scope, self.jurisdiction, self.date
        )
    }
}
impl std::error::Error for CalendarUnavailable {}

fn identity(
    name: &str,
    group: &str,
    id_field: &str,
    value: &Value,
) -> Result<String, RegistryError> {
    let Value::Table(table) = value else {
        return Err(error(
            name,
            group,
            group,
            ErrorKind::WrongType,
            "expected row table",
        ));
    };
    let reader = schema::Reader::new(name, group, table);
    if id_field == "code" {
        let code = reader.uint(id_field)?;
        if !(1..=999).contains(&code) {
            return Err(reader.invalid(id_field, "code must be 1..999"));
        }
        Ok(format!("{code:03}"))
    } else {
        reader.string(id_field)
    }
}
fn group<T>(
    name: &str,
    doc: &mut Table,
    field: &str,
    id_field: &str,
    parse: fn(schema::Reader<'_>) -> Result<T, RegistryError>,
) -> Result<Vec<T>, RegistryError> {
    let values = doc.get_mut(field).ok_or_else(|| {
        error(
            name,
            "<document>",
            field,
            ErrorKind::MissingField,
            "required row array is absent",
        )
    })?;
    let Value::Array(rows) = values else {
        return Err(error(
            name,
            "<document>",
            field,
            ErrorKind::WrongType,
            "expected row array",
        ));
    };
    let mut seen = BTreeSet::new();
    let mut keys = Vec::with_capacity(rows.len());
    for row in rows.iter() {
        let id = identity(name, field, id_field, row)?;
        if !seen.insert(id.clone()) {
            return Err(error(
                name,
                &id,
                id_field,
                ErrorKind::DuplicateIdentity,
                "duplicate identity; neither row overrides the other",
            ));
        }
        keys.push(id);
    }
    let keyed: Vec<_> = keys.into_iter().zip(std::mem::take(rows)).collect();
    // Use the neutral canonical-set boundary, after contextual duplicate checks.
    let sorted =
        fpline_formats::canonical_set(keyed, |(key, _)| key.as_bytes().to_vec()).map_err(|e| {
            error(
                name,
                field,
                id_field,
                ErrorKind::DuplicateIdentity,
                e.to_string(),
            )
        })?;
    let mut output = Vec::with_capacity(sorted.len());
    for (id, mut value) in sorted {
        schema::normalize(name, &id, "", &mut value)?;
        let Value::Table(table) = &value else {
            return Err(error(
                name,
                &id,
                field,
                ErrorKind::WrongType,
                "expected row table",
            ));
        };
        output.push(parse(schema::Reader::new(name, &id, table))?);
        rows.push(value);
    }
    Ok(output)
}
