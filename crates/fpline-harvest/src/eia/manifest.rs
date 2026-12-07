//! The public EIA bulk manifest's `dataset` object, with no network side effects.
use super::*;
use fpline_formats::{CodecError, json::{self, Value}};
use fpline_time::{CivilDate, Instant};
use std::collections::BTreeMap;

pub const M0_BULK_DATASETS: [&str; 4] = ["NG", "PET", "STEO", "EBA"];

/// A publisher timestamp with an explicit UTC offset. `-00:00` is unknown
/// offset, so it is refused. Neither field establishes when bytes were public.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EiaTimestamp {
    pub raw: String,
    pub instant: Instant,
    pub offset_seconds: i32,
}
impl EiaTimestamp {
    pub fn parse(raw: &str) -> Result<Self, EiaError> {
        if !raw.is_ascii() || !matches!(raw.len(), 20 | 25)
            || raw.as_bytes()[4] != b'-' || raw.as_bytes()[7] != b'-'
            || raw.as_bytes()[10] != b'T' || raw.as_bytes()[13] != b':'
            || raw.as_bytes()[16] != b':' {
            return Err(EiaError::InvalidTimestamp);
        }
        let date: CivilDate = raw[..10].parse().map_err(|_| EiaError::InvalidTimestamp)?;
        let number = |s: &str| -> Result<u8, EiaError> {
            if !s.bytes().all(|b| b.is_ascii_digit()) { return Err(EiaError::InvalidTimestamp); }
            s.parse().map_err(|_| EiaError::InvalidTimestamp)
        };
        let offset_seconds = if &raw[19..] == "Z" { 0 } else {
            if raw.len() != 25 || !matches!(raw.as_bytes()[19], b'+' | b'-')
                || raw.as_bytes()[22] != b':' {
                return Err(EiaError::InvalidTimestamp);
            }
            let hour = number(&raw[20..22])?;
            let minute = number(&raw[23..25])?;
            if hour > 23 || minute > 59 || (hour == 0 && minute == 0 && raw.as_bytes()[19] == b'-') {
                return Err(EiaError::InvalidTimestamp);
            }
            let value = i32::from(hour) * 3600 + i32::from(minute) * 60;
            if raw.as_bytes()[19] == b'-' { -value } else { value }
        };
        let instant = Instant::from_utc(date, number(&raw[11..13])?, number(&raw[14..16])?,
            number(&raw[17..19])?).and_then(|i| i.checked_add_seconds(-i64::from(offset_seconds)))
            .map_err(|_| EiaError::InvalidTimestamp)?;
        // Refuse a conversion outside the supported civil-date domain as well.
        instant.to_utc().map_err(|_| EiaError::InvalidTimestamp)?;
        Ok(Self { raw: raw.to_owned(), instant, offset_seconds })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BulkDataset {
    id: String,
    url: String,
    last_updated: EiaTimestamp,
    modified: EiaTimestamp,
    metadata: BTreeMap<String, Value>,
    locator: String,
}
impl BulkDataset {
    pub fn id(&self) -> &str { &self.id }
    /// A checked descriptor, not permission to dispatch. The Survey governor
    /// must re-admit this URL, its redirects, source terms and host budget.
    pub fn archive_url(&self) -> &str { &self.url }
    pub fn last_updated(&self) -> &EiaTimestamp { &self.last_updated }
    pub fn modified(&self) -> &EiaTimestamp { &self.modified }
    /// All supplied metadata is retained, including access-level qualifications
    /// and per-series copyright notices. A public descriptor grants no rights.
    pub fn metadata(&self) -> &BTreeMap<String, Value> { &self.metadata }
    pub fn locator(&self) -> &str { &self.locator }
    /// Changes in either publisher clock or URL require another acquisition
    /// decision. Even equal descriptors do not prove equal ZIP contents.
    pub fn same_archive_descriptor(&self, earlier: &Self) -> bool {
        self.id == earlier.id && self.url == earlier.url
            && self.last_updated == earlier.last_updated && self.modified == earlier.modified
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct BulkManifest {
    source: SourceSha256,
    raw: Vec<u8>,
    datasets: BTreeMap<String, BulkDataset>,
    digest: Digest,
}
impl fmt::Debug for BulkManifest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BulkManifest").finish_non_exhaustive()
    }
}
impl BulkManifest {
    /// Parse the complete bounded JSON document atomically. Duplicate keys
    /// anywhere in it refuse before any archive descriptor can be returned.
    pub fn parse(bytes: &[u8], expected_sha256: SourceSha256) -> Result<Self, EiaError> {
        check_bytes(bytes, expected_sha256)?;
        let root = json::parse(bytes).map_err(|error| match error {
            CodecError::DuplicateKey => EiaError::DuplicateDataset,
            CodecError::LengthLimit { .. } | CodecError::DepthLimit => EiaError::Limit,
            _ => EiaError::InvalidJson,
        })?;
        let Value::Object(root_fields) = &root else { return Err(EiaError::SchemaDrift); };
        if root_fields.len() != 1 || root_fields[0].0 != "dataset" { return Err(EiaError::SchemaDrift); }
        let Some(Value::Object(entries)) = root.get("dataset") else { return Err(EiaError::SchemaDrift); };
        if entries.is_empty() { return Err(EiaError::MissingDataset); }
        if entries.len() > MAX_EIA_DATASETS { return Err(EiaError::Limit); }
        let mut datasets = BTreeMap::new();
        for (id, value) in entries {
            if id.is_empty() || id.len() > 64 || !id.bytes().all(|b|
                b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')) {
                return Err(EiaError::SchemaDrift);
            }
            let Value::Object(fields) = value else { return Err(EiaError::SchemaDrift); };
            if fields.len() > 64 { return Err(EiaError::Limit); }
            for key in ["identifier", "data_set"] {
                if field(value, key)? != id.as_str() { return Err(EiaError::SchemaDrift); }
            }
            for key in ["name", "title", "publisher", "accessLevel"] { field(value, key)?; }
            let url = field(value, "accessURL")?.to_owned();
            if !safe_archive(&url) { return Err(EiaError::UnsafeArchiveUrl); }
            // Known M0 identities have an exact archive binding. A swapped
            // descriptor must not cause PET bytes to be interpreted as NG.
            if M0_BULK_DATASETS.contains(&id.as_str())
                && url != format!("https://www.eia.gov/opendata/bulk/{id}.zip") {
                return Err(EiaError::UnsafeArchiveUrl);
            }
            let dataset = BulkDataset {
                id: id.clone(), url,
                last_updated: EiaTimestamp::parse(field(value, "last_updated")?)?,
                modified: EiaTimestamp::parse(field(value, "modified")?)?,
                metadata: fields.iter().cloned().collect(),
                locator: format!("{BULK_MANIFEST_PARSER_ID}:/dataset/{id}"),
            };
            datasets.insert(id.clone(), dataset);
        }
        Ok(Self { source: expected_sha256, raw: bytes.to_vec(), datasets,
            digest: source_fingerprint(BULK_MANIFEST_PARSER_ID, expected_sha256) })
    }
    pub const fn source_sha256(&self) -> SourceSha256 { self.source }
    pub const fn fingerprint(&self) -> Digest { self.digest }
    pub fn source_bytes(&self) -> &[u8] { &self.raw }
    pub fn datasets(&self) -> &BTreeMap<String, BulkDataset> { &self.datasets }
    pub fn dataset(&self, id: &str) -> Option<&BulkDataset> { self.datasets.get(id) }
    /// All four planned M0 archive descriptors in declared order. A missing
    /// dataset is explicit; an incomplete manifest never becomes a full plan.
    pub fn m0_archives(&self) -> Result<Vec<&BulkDataset>, EiaError> {
        M0_BULK_DATASETS.iter().map(|id| self.dataset(id).ok_or(EiaError::MissingDataset)).collect()
    }
}

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a str, EiaError> {
    let result = value.get(key).and_then(Value::as_str).ok_or(EiaError::SchemaDrift)?;
    if result.is_empty() || result.len() > MAX_EIA_FIELD_BYTES || result.contains('\0') {
        return Err(EiaError::SchemaDrift);
    }
    Ok(result)
}
fn safe_archive(url: &str) -> bool {
    let Some(name) = url.strip_prefix("https://www.eia.gov/opendata/bulk/") else { return false; };
    let Some(stem) = name.strip_suffix(".zip") else { return false; };
    !stem.is_empty() && stem.len() <= 128 && !stem.contains("..")
        && stem.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}
