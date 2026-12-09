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
    pub unit_output: String,
    pub currency: Option<String>,
    pub basis: Option<String>,
    pub sign: String,
    pub scale: u8,
    pub caption: String,
    pub authority: String,
}

/// Validated immutable concept map pinned to exact raw SHA-256 bytes (`INV-FILE-04`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConceptMap {
    id: String,
    taxonomy_version: String,
    package_id: String,
    entrypoint: String,
    sha256: [u8; 32],
    effective_from: CivilDate,
    effective_to: CivilDate,
    entries_by_line: BTreeMap<String, ConceptEntry>,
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
        if let Some(pkg_sha) = opt_str_strict(&root, "package_sha256")?
            && !is_valid_sha256_pin(&pkg_sha)
        {
            return Err(StampError::TaxonomyUnmapped("invalid package_sha256 digest"));
        }
        if let Some(ep_sha) = opt_str_strict(&root, "entrypoint_sha256")?
            && !is_valid_sha256_pin(&ep_sha)
        {
            return Err(StampError::TaxonomyUnmapped("invalid entrypoint_sha256 digest"));
        }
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
            let currency = opt_str_strict(unit_tbl, "currency")?;
            let basis = opt_str_strict(unit_tbl, "basis")?;
            if currency.is_some() == basis.is_some() {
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
            if form == "6" && page == "700" {
                let is_core_cos = matches!(line.as_str(), "1" | "2" | "3" | "4" | "7c" | "8" | "9");
                if is_core_cos && sign != "+" {
                    return Err(StampError::TaxonomyUnmapped(
                        "Page 700 core COS lines consume signed facts and require sign = '+'",
                    ));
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
                    unit_output,
                    currency,
                    basis,
                    sign,
                    scale,
                    caption,
                    authority,
                };
                if entries_by_line.insert(line, entry).is_some() {
                    return Err(StampError::TaxonomyUnmapped("duplicate Page 700 line in concept map"));
                }
            }
        }
        Ok(Self {
            id,
            taxonomy_version,
            package_id,
            entrypoint,
            sha256,
            effective_from,
            effective_to,
            entries_by_line,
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
