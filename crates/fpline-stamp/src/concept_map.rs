//! Shared FERC XBRL concept map v0 loader (`INV-FILE-04`, `BD-091`).
//!
//! Reads the exact same TOML schema as `fpline-filing::mapping::ConceptMap` so ingest
//! and render verify identical file bytes (`sha256`) from `registries/ferc_xbrl_concepts/`.

use crate::StampError;
use fpline_core::hash::sha256_bytes;
use fpline_registry::profile::{self, Table, Value};
use fpline_time::CivilDate;
use std::collections::{BTreeMap, BTreeSet};

/// Supported schema version matching `fpline_filing::mapping::MAP_SCHEMA_VERSION`.
pub const CONCEPT_MAP_SCHEMA_VERSION: i64 = 1;

/// Maximum decimal scale matching `FMT-QTY-1` (`fpline_formats::qty::MAX_SCALE`).
const MAX_SCALE: u8 = 38;

/// Expanded XML QName (`{namespace}local`).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ConceptQName {
    pub namespace: String,
    pub local_name: String,
}

fn is_valid_ncname(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let start_ok = first.is_ascii_alphabetic() || first == '_';
    start_ok
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

impl ConceptQName {
    /// Parse Clark notation `{namespace}local`, rejecting control characters, extra braces,
    /// and non-NCName local names.
    pub fn parse(text: &str) -> Result<Self, StampError> {
        let Some(rest) = text.strip_prefix('{') else {
            return Err(StampError::TaxonomyUnmapped("concept must use {namespace}local Clark notation"));
        };
        let Some((ns, local)) = rest.split_once('}') else {
            return Err(StampError::TaxonomyUnmapped("concept missing closing brace"));
        };
        if ns.is_empty()
            || ns.contains(['{', '}'])
            || ns.chars().any(|c| c.is_whitespace() || c.is_control())
            || !is_valid_ncname(local)
        {
            return Err(StampError::TaxonomyUnmapped("concept namespace or local_name invalid"));
        }
        Ok(Self {
            namespace: ns.to_owned(),
            local_name: local.to_owned(),
        })
    }

    #[must_use]
    pub fn to_clark(&self) -> String {
        format!("{{{}}}{}", self.namespace, self.local_name)
    }
}

/// One Form 6 Page 700 line mapping entry from the shared concept map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConceptEntry {
    pub id: String,
    pub form: String,
    pub page: String,
    pub line: String,
    pub column: String,
    pub period: String,
    pub required: bool,
    pub concept: ConceptQName,
    /// Original shared-map datatype and source unit, retained for XBRL export.
    pub declared_type: Option<ConceptQName>,
    pub unit_measures: Vec<ConceptQName>,
    pub unit_denominator: Vec<ConceptQName>,
    pub unit_output: String,
    pub currency: Option<String>,
    pub basis: Option<String>,
    pub sign: String,
    pub scale: u8,
    pub caption: String,
    pub authority: String,
    /// Complete source dimension selectors, shared with Survey's map schema.
    pub dimensions: Vec<ConceptDimension>,
    pub transform: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConceptDimension {
    pub container: String,
    pub axis: ConceptQName,
    pub member: ConceptMember,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConceptMember {
    Explicit(ConceptQName),
    Typed { domain: ConceptQName, text: Option<String>, excluded_texts: BTreeSet<String> },
}

/// Validated immutable concept map pinned to exact raw SHA-256 bytes (`INV-FILE-04`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConceptMap {
    id: String,
    taxonomy_version: String,
    package_id: String,
    entrypoint: String,
    package_sha256: Option<[u8; 32]>,
    entrypoint_sha256: Option<[u8; 32]>,
    sha256: [u8; 32],
    effective_from: CivilDate,
    effective_to: CivilDate,
    entries_by_line: BTreeMap<String, ConceptEntry>,
    entries_by_id: BTreeMap<String, ConceptEntry>,
}

fn is_valid_sha256_pin(s: &str) -> bool {
    let hex = s.strip_prefix("sha256:").unwrap_or(s);
    hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl ConceptMap {
    /// Load and verify a shared concept map against its pinned SHA-256 digest.
    pub fn load(text: &str, expected_sha256: [u8; 32]) -> Result<Self, StampError> {
        if text.len() > profile::MAX_BYTES {
            return Err(StampError::TaxonomyUnmapped("concept map exceeds registry byte bound"));
        }
        let actual = sha256_bytes(text.as_bytes());
        if actual != expected_sha256 {
            return Err(StampError::ConceptMapDigestMismatch {
                expected: hex32(expected_sha256),
                actual: hex32(actual),
            });
        }
        Self::parse_verified(text, actual)
    }

    /// Load a shared concept map and return its computed raw SHA-256 pin.
    pub fn load_unpinned(text: &str) -> Result<Self, StampError> {
        if text.len() > profile::MAX_BYTES {
            return Err(StampError::TaxonomyUnmapped("concept map exceeds registry byte bound"));
        }
        let actual = sha256_bytes(text.as_bytes());
        Self::parse_verified(text, actual)
    }

    fn parse_verified(text: &str, sha256: [u8; 32]) -> Result<Self, StampError> {
        let root = profile::parse(text)
            .map_err(|_| StampError::TaxonomyUnmapped("malformed concept map TOML"))?;
        match root.get("schema_version") {
            Some(Value::Int(v)) if *v == CONCEPT_MAP_SCHEMA_VERSION => {}
            _ => return Err(StampError::TaxonomyUnmapped("unsupported concept map schema_version")),
        }
        let id = req_str(&root, "id")?;
        let taxonomy_version = req_str(&root, "taxonomy_version")?;
        let package_id = req_str(&root, "package_id")?;
        let entrypoint = req_str(&root, "entrypoint")?;
        let package_sha256 = parse_pin(opt_str_strict(&root, "package_sha256")?)?;
        let entrypoint_sha256 = parse_pin(opt_str_strict(&root, "entrypoint_sha256")?)?;
        let effective_from: CivilDate = req_str(&root, "effective_from")?
            .parse()
            .map_err(|_| StampError::TaxonomyUnmapped("invalid effective_from date"))?;
        let effective_to: CivilDate = req_str(&root, "effective_to")?
            .parse()
            .map_err(|_| StampError::TaxonomyUnmapped("invalid effective_to date"))?;
        if effective_from >= effective_to {
            return Err(StampError::TaxonomyUnmapped("concept map effective interval is empty"));
        }
        let Some(Value::Array(rows)) = root.get("concepts") else {
            return Err(StampError::TaxonomyUnmapped("concept map missing concepts array"));
        };
        if rows.is_empty() {
            return Err(StampError::TaxonomyUnmapped("concept map contains zero entries"));
        }
        let mut entries_by_line = BTreeMap::new();
        let mut entries_by_id = BTreeMap::new();
        let mut seen_ids = BTreeSet::new();
        let mut seen_concepts = BTreeSet::new();
        for item in rows {
            let Value::Table(t) = item else {
                return Err(StampError::TaxonomyUnmapped("concept entry must be table"));
            };
            let entry_id = req_str(t, "id")?;
            if !seen_ids.insert(entry_id.clone()) {
                return Err(StampError::TaxonomyUnmapped("duplicate concept entry id"));
            }
            let form = req_str(t, "form")?;
            if !matches!(form.as_str(), "2" | "2A" | "3Q" | "6" | "6Q") {
                return Err(StampError::TaxonomyUnmapped("unsupported FERC form in concept map"));
            }
            let collected = req_bool(t, "collected")?;
            let required = req_bool(t, "required")?;
            if !collected {
                if required {
                    return Err(StampError::TaxonomyUnmapped("uncollected concept entry cannot be required"));
                }
                continue;
            }
            let page = req_str(t, "page")?;
            let line = req_str(t, "line")?;
            let column = req_str(t, "column")?;
            let period = req_str(t, "period")?;
            let authority = req_str(t, "authority")?;
            let concept = ConceptQName::parse(&req_str(t, "concept")?)?;
            let declared_type = opt_str_strict(t, "declared_type")?
                .map(|value| ConceptQName::parse(&value)).transpose()?;
            let dimensions = parse_dimensions(t)?;
            let transform = req_str(t, "transform")?;
            let has_dims = match t.get("dimensions") {
                None => false,
                Some(Value::Array(d)) => !d.is_empty(),
                Some(_) => return Err(StampError::TaxonomyUnmapped("concept dimensions must be array")),
            };
            if !has_dims && !seen_concepts.insert((form.clone(), page.clone(), period.clone(), concept.clone())) {
                return Err(StampError::TaxonomyUnmapped("duplicate un-dimensioned concept QName in schedule"));
            }
            let Some(Value::Table(unit_tbl)) = t.get("unit") else {
                return Err(StampError::TaxonomyUnmapped("collected entry missing unit table"));
            };
            let unit_output = req_str(unit_tbl, "output")?;
            let unit_measures = parse_unit_qnames(unit_tbl, "measures")?;
            let unit_denominator = parse_unit_qnames(unit_tbl, "denominator")?;
            if unit_measures.iter().any(|measure| unit_denominator.contains(measure)) {
                return Err(StampError::TaxonomyUnmapped("unsimplified source unit divide"));
            }
            if transform == "duration_hours" && (!unit_measures.is_empty() || !unit_denominator.is_empty()) {
                return Err(StampError::TaxonomyUnmapped("duration source has no unitRef"));
            }
            let currency = opt_str_strict(unit_tbl, "currency")?;
            let basis = opt_str_strict(unit_tbl, "basis")?;
            let unbased_duration = transform == "duration_hours" && currency.is_none()
                && basis.is_none() && unit_output == "h";
            if currency.is_some() == basis.is_some() && !unbased_duration {
                return Err(StampError::TaxonomyUnmapped(
                    "concept unit table must specify exactly one of currency or basis",
                ));
            }
            if let Some(ref ccy) = currency {
                if !matches!(ccy.as_str(), "USD" | "CAD") || ccy != &unit_output {
                    return Err(StampError::TaxonomyUnmapped(
                        "concept unit currency must be USD or CAD and match unit.output",
                    ));
                }
            }
            let (sign, scale, caption) = match t.get("attributes") {
                None => ("+".to_owned(), 2u8, line.clone()),
                Some(Value::Table(attrs)) => {
                    let sg = match opt_str_strict(attrs, "sign")? {
                        None => "+".to_owned(),
                        Some(s) if s == "+" || s == "-" => s,
                        Some(_) => return Err(StampError::TaxonomyUnmapped("attributes.sign must be '+' or '-'")),
                    };
                    let sc = match opt_str_strict(attrs, "scale")? {
                        None => 2u8,
                        Some(s) => {
                            let parsed = s
                                .parse::<u8>()
                                .map_err(|_| StampError::TaxonomyUnmapped("attributes.scale must be u8 decimal string"))?;
                            if parsed > MAX_SCALE {
                                return Err(StampError::TaxonomyUnmapped("attributes.scale exceeds MAX_SCALE (38)"));
                            }
                            parsed
                        }
                    };
                    let cap = opt_str_strict(attrs, "caption")?.unwrap_or_else(|| line.clone());
                    (sg, sc, cap)
                }
                Some(_) => return Err(StampError::TaxonomyUnmapped("concept attributes must be a table")),
            };
            let is_page700 = form == "6" && page == "700";
            if is_page700 {
                let is_core_cos = matches!(line.as_str(), "1" | "2" | "3" | "4" | "7c" | "8" | "9");
                if is_core_cos && sign != "+" {
                    return Err(StampError::TaxonomyUnmapped(
                        "Page 700 core COS lines consume signed facts and require sign = '+'",
                    ));
                }
            }
            let entry = ConceptEntry {
                id: entry_id,
                form,
                page,
                line: line.clone(),
                column,
                period,
                required,
                concept,
                declared_type,
                unit_measures,
                unit_denominator,
                unit_output,
                currency,
                basis,
                sign,
                scale,
                caption,
                authority,
                dimensions,
                transform,
            };
            entries_by_id.insert(entry.id.clone(), entry.clone());
            if is_page700 && entries_by_line.insert(line, entry).is_some() {
                return Err(StampError::TaxonomyUnmapped("duplicate Page 700 line in concept map"));
            }
        }
        Ok(Self {
            id,
            taxonomy_version,
            package_id,
            entrypoint,
            package_sha256,
            entrypoint_sha256,
            sha256,
            effective_from,
            effective_to,
            entries_by_line,
            entries_by_id,
        })
    }

    #[must_use]
    pub fn id(&self) -> &str { &self.id }
    #[must_use]
    pub fn taxonomy_version(&self) -> &str { &self.taxonomy_version }
    #[must_use]
    pub fn package_id(&self) -> &str { &self.package_id }
    #[must_use]
    pub fn entrypoint(&self) -> &str { &self.entrypoint }
    /// Canonical local taxonomy manifest pin, not an acquisition ZIP digest.
    pub const fn package_sha256(&self) -> Option<[u8; 32]> { self.package_sha256 }
    pub const fn entrypoint_sha256(&self) -> Option<[u8; 32]> { self.entrypoint_sha256 }
    #[must_use]
    pub const fn sha256(&self) -> [u8; 32] { self.sha256 }
    #[must_use]
    pub fn sha256_hex(&self) -> String { hex32(self.sha256) }
    #[must_use]
    pub fn entry_for_line(&self, printed_line: &str) -> Option<&ConceptEntry> {
        self.entries_by_line.get(printed_line)
    }
    #[must_use]
    pub fn entries(&self) -> &BTreeMap<String, ConceptEntry> { &self.entries_by_line }

    /// Every collected schedule entry. Page 700's existing line API is unchanged.
    pub fn schedule_entries(&self) -> &BTreeMap<String, ConceptEntry> { &self.entries_by_id }

    pub fn entry_by_id(&self, id: &str) -> Option<&ConceptEntry> { self.entries_by_id.get(id) }

    /// Ensure the entire annual reporting calendar year `[YYYY-01-01, YYYY-12-31]` falls
    /// strictly within `[effective_from, effective_to)` (`FPLINE-REF-797`).
    pub fn require_covers_year(&self, form_year: i32) -> Result<(), StampError> {
        let jan1 = CivilDate::new(form_year, 1, 1)
            .map_err(|_| StampError::TaxonomyUnmapped("invalid form year"))?;
        let dec31 = CivilDate::new(form_year, 12, 31)
            .map_err(|_| StampError::TaxonomyUnmapped("invalid form year"))?;
        if jan1 >= self.effective_from && dec31 < self.effective_to {
            Ok(())
        } else {
            Err(StampError::TaxonomyUnmapped("form year is outside concept map effective window"))
        }
    }
}

fn parse_pin(value: Option<String>) -> Result<Option<[u8; 32]>, StampError> {
    let Some(value) = value else { return Ok(None); };
    if !is_valid_sha256_pin(&value) { return Err(StampError::TaxonomyUnmapped("invalid taxonomy digest pin")); }
    let text = value.strip_prefix("sha256:").unwrap_or(&value);
    let mut bytes = [0; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16)
            .map_err(|_| StampError::TaxonomyUnmapped("invalid taxonomy digest pin"))?;
    }
    Ok(Some(bytes))
}

fn parse_unit_qnames(table: &Table, key: &str) -> Result<Vec<ConceptQName>, StampError> {
    let Some(value) = table.get(key) else { return Ok(Vec::new()); };
    let Value::Array(values) = value else { return Err(StampError::TaxonomyUnmapped("unit measures must be an array")); };
    if values.len() > 32 { return Err(StampError::TaxonomyUnmapped("too many source unit measures")); }
    let mut names = values.iter().map(|value| match value {
        Value::Str(value) => ConceptQName::parse(value),
        _ => Err(StampError::TaxonomyUnmapped("unit measure must be a QName")),
    }).collect::<Result<Vec<_>, _>>()?;
    names.sort();
    Ok(names)
}

fn parse_dimensions(t: &Table) -> Result<Vec<ConceptDimension>, StampError> {
    let Some(value) = t.get("dimensions") else { return Ok(Vec::new()); };
    let Value::Array(rows) = value else {
        return Err(StampError::TaxonomyUnmapped("concept dimensions must be an array"));
    };
    if rows.len() > 32 { return Err(StampError::TaxonomyUnmapped("too many concept dimensions")); }
    let mut dimensions = Vec::new();
    let mut seen = BTreeSet::new();
    for row in rows {
        let Value::Table(row) = row else { return Err(StampError::TaxonomyUnmapped("dimension must be a table")); };
        if row.keys().any(|k| !matches!(k.as_str(), "container" | "axis" | "member" | "domain" | "text" | "exclude_texts")) {
            return Err(StampError::TaxonomyUnmapped("unknown dimension field"));
        }
        let container = req_str(row, "container")?;
        if !matches!(container.as_str(), "segment" | "scenario") {
            return Err(StampError::TaxonomyUnmapped("invalid dimension container"));
        }
        let axis = ConceptQName::parse(&req_str(row, "axis")?)?;
        if !seen.insert(axis.clone()) {
            return Err(StampError::TaxonomyUnmapped("duplicate dimension axis"));
        }
        let member = if row.contains_key("member") {
            if ["domain", "text", "exclude_texts"].iter().any(|k| row.contains_key(*k)) {
                return Err(StampError::TaxonomyUnmapped("explicit dimension also has typed fields"));
            }
            ConceptMember::Explicit(ConceptQName::parse(&req_str(row, "member")?)?)
        } else {
            let domain = ConceptQName::parse(&req_str(row, "domain")?)?;
            let text = match row.get("text") {
                None => None,
                Some(Value::Str(value)) => Some(value.clone()),
                _ => return Err(StampError::TaxonomyUnmapped("typed-member text must be a string")),
            };
            let mut excluded_texts = BTreeSet::new();
            if let Some(value) = row.get("exclude_texts") {
                let Value::Array(values) = value else { return Err(StampError::TaxonomyUnmapped("invalid typed exclusions")); };
                for value in values {
                    let Value::Str(value) = value else { return Err(StampError::TaxonomyUnmapped("invalid typed exclusion")); };
                    if !excluded_texts.insert(value.clone()) {
                        return Err(StampError::TaxonomyUnmapped("duplicate typed exclusion"));
                    }
                }
            }
            if text.as_ref().is_some_and(|v| excluded_texts.contains(v)) {
                return Err(StampError::TaxonomyUnmapped("typed selector excludes its own value"));
            }
            ConceptMember::Typed { domain, text, excluded_texts }
        };
        dimensions.push(ConceptDimension { container, axis, member });
    }
    dimensions.sort_by(|a, b| (&a.container, &a.axis).cmp(&(&b.container, &b.axis)));
    Ok(dimensions)
}

fn req_str(t: &Table, k: &str) -> Result<String, StampError> {
    match t.get(k) {
        Some(Value::Str(s)) if !s.trim().is_empty() => Ok(s.clone()),
        _ => Err(StampError::TaxonomyUnmapped("missing required string field in concept map")),
    }
}

fn req_bool(t: &Table, k: &str) -> Result<bool, StampError> {
    match t.get(k) {
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(StampError::TaxonomyUnmapped("missing required boolean field in concept map")),
    }
}

fn opt_str_strict(t: &Table, k: &str) -> Result<Option<String>, StampError> {
    match t.get(k) {
        None => Ok(None),
        Some(Value::Str(s)) if !s.trim().is_empty() => Ok(Some(s.clone())),
        Some(_) => Err(StampError::TaxonomyUnmapped("optional concept map field must be non-empty string")),
    }
}

#[must_use]
pub(crate) fn hex32(bytes: [u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
