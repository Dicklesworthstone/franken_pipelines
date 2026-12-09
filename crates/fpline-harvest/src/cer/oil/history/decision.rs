//! Decision freshness over the exact requested throughput values. The cadence
//! starts at publication of the current continuous run of complete values.
use super::*;
use crate::{CatalogPin, SourceCatalog};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerOilPanelRequest {
    pub schema: Digest,
    pub months: BTreeMap<CerMonthlySeriesKey, BTreeSet<Month>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerOilDecision {
    pub catalog: CatalogPin,
    pub expected_seconds: u64,
    pub tolerance_seconds: u64,
    pub required_product_months: usize,
    /// Earliest material revision of the current complete grid. Missing cells
    /// on the selected revision leave this absent, including withdrawals.
    pub complete_since: Option<CerPublication>,
}

pub(super) fn check(
    request: &CerOilPanelRequest, catalog: &SourceCatalog, pin: CatalogPin, cut: &QueryCut,
    revisions: &BTreeMap<u64, &CerOilSnapshot>, receipts: &[&CerOilSnapshot], canonical: &mut Vec<u8>,
) -> Result<CerOilDecision, CerError> {
    if catalog.pin() != pin { return Err(CerError::SourceMismatch); }
    let selected = revisions.last_key_value().ok_or(CerError::NoObservation)?.1;
    if request.schema != selected.schema.fingerprint() { return Err(CerError::SchemaDrift); }
    let latency = &catalog.source(&selected.capture.source_key).ok_or(CerError::NoSourceCard)?.latency;

    let mut required = 0usize;
    let mut indexed = BTreeMap::new();
    canonical.extend_from_slice(b"fpline.cer-oil-throughput-panel/1\0");
    canonical.extend_from_slice(&pin.epoch.to_le_bytes());
    canonical.extend_from_slice(pin.digest.as_bytes());
    canonical.extend_from_slice(request.schema.as_bytes());
    // Keys already have their stable, sorted encoding in the series fingerprint.
    for (index, (key, months)) in request.months.iter().enumerate() {
        if months.is_empty() { return Err(CerError::InvalidCapture); }
        required = required.checked_add(months.len()).filter(|n| *n <= MAX_CER_ROWS)
            .ok_or(CerError::Limit)?;
        indexed.insert(key, (index, months));
        canonical.extend_from_slice(&(months.len() as u64).to_le_bytes());
        for month in months {
            canonical.extend_from_slice(&month.year().to_le_bytes());
            canonical.push(month.month());
        }
    }

    let mut prior = None;
    let mut material = None;
    for (&revision, snapshot) in revisions {
        let mut values = BTreeMap::new();
        if snapshot.schema.fingerprint() == request.schema {
            for row in &snapshot.rows {
                if let Some(&(key, months)) = indexed.get(&row.key)
                    && months.contains(&row.month)
                    && let Some(quantity) = &row.throughput
                {
                    values.insert((key, row.month), quantity.value());
                }
            }
        }
        if values.len() != required {
            prior = None;
            material = None;
        } else {
            if prior.as_ref() != Some(&values) { material = Some(revision); }
            prior = Some(values);
        }
    }
    // A duplicate receipt for identical bytes cannot make a vintage younger.
    // Keep the actual witness with the earliest supported publication bound.
    let complete_since = material.map(|revision| receipts.iter()
        .filter(|snapshot| snapshot.capture.revision == revision)
        .filter_map(|snapshot| {
            let c = &snapshot.capture;
            let AvailabilityTime::Supported(publication) = c.publication else { return None; };
            Some(CerPublication { revision, publication, source_sha256: c.source_sha256,
                publication_source: c.publication_source })
        })
        .min_by_key(|origin| (origin.publication.earliest(), origin.publication.latest(), origin.publication_source))
        .ok_or(CerError::AvailabilityLookahead)).transpose()?;
    if let Some(origin) = &complete_since {
        let age = i128::from(cut.at().unix_seconds()) - i128::from(origin.publication.earliest().unix_seconds());
        if age > i128::from(latency.expected_seconds) + i128::from(latency.tolerance_seconds) {
            return Err(CerError::StaleSource);
        }
    }
    Ok(CerOilDecision { catalog: pin, expected_seconds: latency.expected_seconds,
        tolerance_seconds: latency.tolerance_seconds, required_product_months: required, complete_since })
}
