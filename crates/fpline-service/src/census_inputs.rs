//! Source-owned Page 520 roster, assignment of calculation-linkbase concepts,
//! registered tolerance and independently frozen oracle member rows (BD-083).
//! Filing amounts are recovered separately from the admitted FilingFacts.
use std::collections::{BTreeMap, BTreeSet};

use crate::fuel_inputs::{FuelInputError, codec::atoms::*};
use fpline_claim::{FilingDimensionValue, FilingExtraction, FilingFactId, FilingQName, ScopeId, SourceSha256};
use fpline_core::hash::sha256_bytes;
use fpline_envelope::{JsonValue, json};
use fpline_ratebase::census::{
    CensusKey, CensusPins, ReceiptsState, comparison::{ExpectedCensusRow, FrozenCensusPanel},
    source::{Page520Concepts, Page520Taxonomy},
};
use fpline_time::Instant;
use fpline_units::{BasisRow, Unit};

mod linkbase;

pub(crate) struct CensusFiling {
    pub(crate) key: CensusKey,
    pub(crate) filing_id: ScopeId,
    pub(crate) published: Instant,
    pub(crate) source: SourceSha256,
    /// Per-filing extractor provenance when the reviewed deployment changed.
    pub(crate) extraction: Option<FilingExtraction>,
    pub(crate) release: Option<String>,
    pub(crate) lines: [Option<FilingFactId>; 4],
}

/// Original filing taxonomy and reviewed correspondence to the canonical census.
pub(crate) struct CensusRelease {
    pub(crate) schema_ref: String,
    pub(crate) taxonomy: Page520Taxonomy,
}

pub(crate) struct CensusDocuments {
    #[cfg(feature = "m1")]
    pub(crate) fuel: crate::retention::Mappings,
    #[cfg(feature = "m1")]
    pub(crate) synthetic_replay: bool,
    pub(crate) releases: BTreeMap<String, CensusRelease>,
    pub(crate) roster: Vec<CensusFiling>,
    pub(crate) panel: FrozenCensusPanel,
    pub(crate) concepts: Page520Concepts,
    pub(crate) system_axis: FilingQName,
    pub(crate) members: BTreeMap<FilingDimensionValue, FilingDimensionValue>,
    pub(crate) totals: BTreeSet<FilingDimensionValue>,
    pub(crate) basis: BasisRow,
    pub(crate) minutes_east_of_utc: i16,
    pub(crate) extraction: FilingExtraction,
}

const MAX_ROWS: usize = 100_000;
const LINES: [&str; 4] = ["16", "30", "32", "34"];
type Parsed<T> = Result<T, FuelInputError>;
fn invalid() -> FuelInputError { FuelInputError::Invalid("invalid Page 520 capture field") }

fn read_key(row: &JsonValue) -> Parsed<CensusKey> {
    let year = i32_value(get(row, "year")?)?;
    if !(2021..=2025).contains(&year) { return Err(invalid()); }
    Ok(CensusKey { cid: id(get(row, "cid")?)?, year, system: read_dimension(get(row, "system")?)? })
}

fn instant(row: &JsonValue, key: &str) -> Parsed<Instant> {
    Ok(Instant::from_unix_seconds(integer(get(row, key)?)?))
}

fn nonempty_rows(value: &JsonValue) -> Parsed<&[JsonValue]> {
    let rows = array(value, MAX_ROWS)?;
    if rows.is_empty() { return Err(invalid()); }
    Ok(rows)
}

fn read_extraction(parser: &JsonValue) -> Parsed<FilingExtraction> {
    fields(parser, &["parser", "parser_version"])?;
    Ok(FilingExtraction { parser: id(get(parser, "parser")?)?, parser_version: id(get(parser, "parser_version")?)? })
}

fn read_roster(value: &JsonValue, known_members: &BTreeSet<FilingDimensionValue>,
    default_extraction: &FilingExtraction, releases: &BTreeMap<String, CensusRelease>) -> Parsed<Vec<CensusFiling>> {
    let release_members: BTreeMap<_, BTreeSet<_>> = releases.iter().map(|(name, release)|
        (name.as_str(), release.taxonomy.members.values().collect())).collect();
    let mut source_releases = BTreeMap::new();
    let mut roster = Vec::new();
    let mut vintages = BTreeSet::new();
    let mut identities = BTreeMap::new();
    let mut facts = BTreeSet::new();
    for row in nonempty_rows(value)? {
        let mut keys = vec!["cid", "year", "system", "filing_id", "published_unix_secs", "source_sha256", "lines"];
        if row.get("extraction").is_some() { keys.push("extraction"); }
        if !releases.is_empty() { keys.push("release"); }
        fields(row, &keys)?;
        let extraction = row.get("extraction").map(read_extraction).transpose()?;
        let key = read_key(row)?;
        let release = row.get("release").map(string).transpose()?;
        if let Some(release) = release {
            let valid = release_members.get(release).ok_or_else(invalid)?;
            if !valid.contains(&key.system) { return Err(invalid()); }
        }
        let filing_id = id(get(row, "filing_id")?)?;
        let published = instant(row, "published_unix_secs")?;
        let source = source(get(row, "source_sha256")?)?;
        if source_releases.insert(source, release).is_some_and(|previous| previous != release) {
            return Err(invalid());
        }
        if !known_members.contains(&key.system) || !vintages.insert((key.clone(), filing_id.clone())) {
            return Err(invalid());
        }
        let identity = (source, published, extraction.as_ref().unwrap_or(default_extraction).clone());
        if identities.insert((key.cid.clone(), filing_id.clone()), identity.clone()).is_some_and(|old| old != identity) {
            return Err(invalid());
        }
        let slots = array(get(row, "lines")?, 4)?;
        if slots.len() != 4 { return Err(invalid()); }
        let mut lines = [None, None, None, None];
        for (slot, input) in lines.iter_mut().zip(slots) {
            let fact = optional(input, |v| FilingFactId::parse(string(v)?).map_err(|_| invalid()))?;
            if let Some(id) = &fact && !facts.insert(id.clone()) { return Err(invalid()); }
            *slot = fact;
        }
        roster.push(CensusFiling { key, filing_id, published, source, extraction, release: release.map(str::to_owned), lines });
    }
    Ok(roster)
}

fn boolean(value: &JsonValue) -> Parsed<bool> {
    match value { JsonValue::Bool(value) => Ok(*value), _ => Err(invalid()) }
}

fn read_panel(value: &JsonValue, manifest: SourceSha256) -> Parsed<FrozenCensusPanel> {
    fields(value, &["schema", "snapshot_sha256", "linkbase_sha256", "tolerance_sha256", "cut_unix_secs", "rows"])?;
    if field(value, "schema")? != "fpline.page520.oracle/1" { return Err(invalid()); }
    let pins = CensusPins {
        snapshot: source(get(value, "snapshot_sha256")?)?, linkbase: source(get(value, "linkbase_sha256")?)?,
        tolerance_row: source(get(value, "tolerance_sha256")?)?,
    };
    let cut = instant(value, "cut_unix_secs")?;
    let mut rows = BTreeMap::new();
    for row in nonempty_rows(get(value, "rows")?)? {
        fields(row, &["cid", "year", "system", "filing_id", "published_unix_secs", "source_sha256",
            "receipts_state", "presence", "filed_arithmetic", "complete_receipts", "zero_fill_receipts"])?;
        let key = read_key(row)?;
        let published = instant(row, "published_unix_secs")?;
        if published > cut { return Err(invalid()); }
        let receipts_state = match field(row, "receipts_state")? {
            "positive" => ReceiptsState::Positive, "missing" => ReceiptsState::Missing,
            "nonpositive" => ReceiptsState::Nonpositive, _ => return Err(invalid()),
        };
        let [delivery, lauf, total] = array(get(row, "presence")?, 3)? else { return Err(invalid()); };
        let expected = ExpectedCensusRow {
            filing_id: id(get(row, "filing_id")?)?, published, source: source(get(row, "source_sha256")?)?,
            receipts_state, present_30_32_34: (boolean(delivery)?, boolean(lauf)?, boolean(total)?),
            filed_arithmetic: optional(get(row, "filed_arithmetic")?, boolean)?,
            complete_receipts: optional(get(row, "complete_receipts")?, boolean)?,
            zero_fill_receipts: optional(get(row, "zero_fill_receipts")?, boolean)?,
        };
        if rows.insert(key, expected).is_some() { return Err(invalid()); }
    }
    Ok(FrozenCensusPanel { manifest, pins, cut, rows })
}

fn tolerance(value: &JsonValue) -> Parsed<()> {
    fields(value, &["schema", "unit", "absolute", "relative_ppm", "relative_to"])?;
    if field(value, "schema")? != "fpline.page520.tolerance/1" || field(value, "unit")? != "Dth"
        || integer(get(value, "absolute")?)? != 1 || integer(get(value, "relative_ppm")?)? != 1
        || field(value, "relative_to")? != "receipts_16" { return Err(invalid()); }
    Ok(())
}

fn read_taxonomy(value: &JsonValue) -> Parsed<Page520Taxonomy> {
    let names = get(value, "concepts")?;
    fields(names, &LINES)?;
    let concepts = Page520Concepts {
        receipts_16: read_name(get(names, "16")?)?, deliveries_30: read_name(get(names, "30")?)?,
        lauf_32: read_name(get(names, "32")?)?, filed_total_34: read_name(get(names, "34")?)?,
    };
    let system_axis = read_name(get(value, "system_axis")?)?;
    let distinct = [&concepts.receipts_16, &concepts.deliveries_30, &concepts.lauf_32, &concepts.filed_total_34]
        .into_iter().collect::<BTreeSet<_>>();
    if distinct.len() != 4 || distinct.contains(&&system_axis) { return Err(invalid()); }
    let value = get(value, "members")?;
    let mut members = BTreeMap::new();
    for entry in nonempty_rows(value)? {
        fields(entry, &["raw", "canonical"])?;
        let raw = read_dimension(get(entry, "raw")?)?;
        let canonical = read_dimension(get(entry, "canonical")?)?;
        if members.insert(raw, canonical).is_some() { return Err(invalid()); }
    }
    Ok(Page520Taxonomy { concepts, system_axis, members })
}

fn read_releases(value: &JsonValue, known: &BTreeSet<FilingDimensionValue>) -> Parsed<BTreeMap<String, CensusRelease>> {
    let mut releases = BTreeMap::new();
    let mut references = BTreeSet::new();
    for item in nonempty_rows(value)? {
        fields(item, &["id", "schema_ref", "concepts", "system_axis", "members"])?;
        let name = field(item, "id")?;
        let schema_ref = field(item, "schema_ref")?;
        if schema_ref.chars().any(|c| c.is_whitespace() || c.is_control())
            || !references.insert(schema_ref) { return Err(invalid()); }
        let taxonomy = read_taxonomy(item)?;
        if taxonomy.members.values().any(|member| !known.contains(member)) { return Err(invalid()); }
        let release = CensusRelease { schema_ref: schema_ref.to_owned(), taxonomy };
        if releases.insert(name.to_owned(), release).is_some() { return Err(invalid()); }
    }
    Ok(releases)
}

fn snapshot_header(value: &JsonValue) -> Parsed<Page520Taxonomy> {
    let mut keys = vec!["schema", "cut_unix_secs", "minutes_east_of_utc", "basis", "extraction", "system_axis",
        "members", "totals", "concepts", "calculation_role", "locators", "roster"];
    match field(value, "schema")? {
        "fpline.page520.snapshot/1" => (),
        "fpline.page520.snapshot/2" => keys.push("releases"),
        #[cfg(feature = "m1")]
        "fpline.page520.snapshot/3" => {
            keys.extend(["fuel_concepts", "fuel_scope"]);
            if value.get("releases").is_some() { keys.push("releases"); }
        }
        _ => return Err(invalid()),
    }
    fields(value, &keys)?;
    read_taxonomy(value)
}

/// BD-314 needs the original filing identities, never the oracle's arithmetic,
/// the XBRL objects or the retention measurements. Use the same roster decoder.
#[cfg(feature = "m1")]
pub(crate) fn fuel_inventory(value: &JsonValue) -> Parsed<(Instant, Vec<CensusFiling>, BTreeSet<FilingDimensionValue>)> {
    let taxonomy = snapshot_header(value)?;
    let known = taxonomy.members.into_values().collect();
    let extraction = read_extraction(get(value, "extraction")?)?;
    let releases = value.get("releases").map(|rows| read_releases(rows, &known)).transpose()?.unwrap_or_default();
    let roster = read_roster(get(value, "roster")?, &known, &extraction, &releases)?;
    // Match the system-level census. A taxonomy total is not another
    // service and cannot disqualify a single-system candidate.
    let totals = unique(get(value, "totals")?, MAX_ROWS, read_dimension)?;
    if !totals.is_subset(&known) { return Err(invalid()); }
    Ok((instant(value, "cut_unix_secs")?, roster, totals))
}

fn read_snapshot(value: &JsonValue, linkbase: &[u8], panel: FrozenCensusPanel) -> Parsed<CensusDocuments> {
    if instant(value, "cut_unix_secs")? != panel.cut { return Err(invalid()); }
    let Page520Taxonomy { concepts, system_axis, members } = snapshot_header(value)?;
    let line_names = [&concepts.receipts_16, &concepts.deliveries_30, &concepts.lauf_32, &concepts.filed_total_34];
    let mapped = get(value, "locators")?;
    fields(mapped, &LINES)?;
    let locators = [field(mapped, "16")?, field(mapped, "30")?, field(mapped, "32")?, field(mapped, "34")?];
    for (href, concept) in locators.iter().zip(line_names) {
        let (_, fragment) = href.rsplit_once('#').ok_or_else(invalid)?;
        if fragment != concept.local_name
            && !fragment.strip_suffix(concept.local_name.as_str()).is_some_and(|prefix| prefix.ends_with('_'))
        { return Err(invalid()); }
    }
    linkbase::validate(linkbase, field(value, "calculation_role")?, locators).map_err(|_| invalid())?;
    let known: BTreeSet<_> = members.values().cloned().collect();
    let totals = unique(get(value, "totals")?, MAX_ROWS, read_dimension)?;
    if !totals.is_subset(&known) { return Err(invalid()); }
    let basis = read_basis(get(value, "basis")?)?;
    let minutes_east_of_utc = i16::try_from(integer(get(value, "minutes_east_of_utc")?)?).map_err(|_| invalid())?;
    if basis.unit() != Unit::Dth || !(-840..=840).contains(&minutes_east_of_utc) { return Err(invalid()); }
    let extraction = read_extraction(get(value, "extraction")?)?;
    let releases = value.get("releases").map(|rows| read_releases(rows, &known)).transpose()?.unwrap_or_default();
    let roster = read_roster(get(value, "roster")?, &known, &extraction, &releases)?;
    #[cfg(feature = "m1")]
    let fuel = crate::retention::read_mappings(value, &releases, &concepts, &system_axis)?;
    #[cfg(feature = "m1")]
    let synthetic_replay = match value.get("fuel_scope").map(string).transpose()? {
        None | Some("filing_preflight") => false,
        Some("synthetic_replay") => true,
        _ => return Err(invalid()),
    };
    Ok(CensusDocuments {
        #[cfg(feature = "m1")]
        fuel,
        #[cfg(feature = "m1")]
        synthetic_replay,
        releases, roster, panel, concepts, system_axis, members, totals, basis, minutes_east_of_utc, extraction })
}

pub(crate) fn decode(snapshot: &[u8], linkbase: &[u8], tolerance_row: &[u8], oracle: &[u8],
    pins: CensusPins, manifest: SourceSha256) -> Result<CensusDocuments, &'static str> {
    if [snapshot, tolerance_row, oracle].iter().any(|bytes| bytes.len() > json::MAX_BYTES)
        || linkbase.len() > fpline_formats::xml::XmlLimits::default().max_input_bytes
    { return Err("Page 520 source capture exceeds the supported document size"); }
    for (bytes, pin) in [(snapshot, pins.snapshot), (linkbase, pins.linkbase),
        (tolerance_row, pins.tolerance_row), (oracle, manifest)] {
        if &sha256_bytes(bytes) != pin.as_bytes() { return Err("Page 520 captured source digest mismatch"); }
    }
    let document = |bytes: &[u8]| json::parse(bytes).map_err(|_| "malformed Page 520 capture");
    tolerance(&document(tolerance_row)?).map_err(|_| "invalid Page 520 tolerance")?;
    let panel = read_panel(&document(oracle)?, manifest).map_err(|_| "invalid Page 520 oracle member manifest")?;
    if panel.pins != pins { return Err("Page 520 oracle references different source inputs"); }
    read_snapshot(&document(snapshot)?, linkbase, panel).map_err(|_| "invalid Page 520 filing roster or taxonomy mapping")
}

#[cfg(test)]
mod tests;
