//! Decode source-owned RM26 maps and independently frozen expectations.
//! Exact hashes and map coordinates bind the admitted report to its captures;
//! this adapter does not parse or authenticate cells inside an XLSX archive.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{AbsoluteTolerance, FilingAdmission, FilingDecisionScope, QueryCut, SourceSha256};
use fpline_core::{BasisId, Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{JsonValue, json};
use fpline_ratebase::{
    capture::{Rm26Admission, admit_rm26_report}, comparison::Workpaper as Review,
    kahn::{KahnInput, KahnRow, QuantileConvention},
    oracle::KahnOracleSpec,
    workpaper::{WorkbookCell, WorkbookText, Workpaper, WorkpaperDisposition,
        WorkpaperIdentity, WorkpaperRow, WorkpaperSourceId},
};
use fpline_units::{BasisDefinition, BasisRow, LiqBasis, Rational, Source, Unit};

use crate::fuel_inputs::codec::atoms;
use crate::harvest_store::RetainedSourceInput;

const MAX_CIDS: usize = 16_384;
const ENDPOINTS: [&str; 5] = ["cid", "base_cost", "base_barrel_miles", "end_cost", "end_barrel_miles"];

/// The governed permission address is the actual source SHA-256, as for
/// WorkpaperSourceId::Workbook. BLAKE3 byte identities remain separately verified
/// in each retained handle and appear in the response's capture evidence.
pub(crate) fn source_address(source: SourceSha256) -> Digest {
    Digest::from_bytes(*source.as_bytes())
}

pub(crate) fn ratio(text: &str) -> Option<Rational> {
    let (n, d) = text.split_once('/')?;
    let value = Rational::new(n.parse().ok()?, d.parse().ok()?).ok()?;
    (format!("{}/{}", value.numerator(), value.denominator()) == text).then_some(value)
}

fn fraction(value: &JsonValue, key: &str) -> Option<Rational> {
    ratio(atoms::field(value, key).ok()?)
}

fn cid(value: &JsonValue) -> Option<String> {
    let value = atoms::string(value).ok()?;
    (value.len() == 7 && value.starts_with('C') && value.as_bytes()[1..].iter().all(u8::is_ascii_digit))
        .then(|| value.to_owned())
}

fn cids(value: &JsonValue) -> Option<BTreeSet<String>> {
    let mut result = BTreeSet::new();
    for value in atoms::array(value, MAX_CIDS).ok()? {
        if !result.insert(cid(value)?) { return None; }
    }
    (!result.is_empty()).then_some(result)
}

fn coordinate(value: &JsonValue) -> Option<WorkbookCell> {
    let [sheet, cell] = atoms::array(value, 2).ok()? else { return None; };
    WorkbookCell::new(atoms::string(sheet).ok()?, atoms::string(cell).ok()?).ok()
}

fn located(value: &JsonValue) -> Option<WorkbookCell> {
    WorkbookCell::new(atoms::field(value, "sheet").ok()?, atoms::field(value, "cell").ok()?).ok()
}

fn text_cell(value: &JsonValue) -> Option<WorkbookText> {
    atoms::fields(value, &["sheet", "cell", "value"]).ok()?;
    WorkbookText::new(located(value)?, atoms::field(value, "value").ok()?).ok()
}

fn basis(value: &JsonValue, authority: Digest) -> Option<BasisRow> {
    atoms::fields(value, &["id", "liquid", "reference"]).ok()?;
    let liquid = match atoms::field(value, "liquid").ok()? {
        "gsv60f" => LiqBasis::Gsv60F, "nsv60f" => LiqBasis::Nsv60F,
        "gsv15c" => LiqBasis::Gsv15C, "nsv15c" => LiqBasis::Nsv15C,
        "observed" => LiqBasis::Observed, _ => return None,
    };
    BasisRow::new(BasisId::parse(atoms::field(value, "id").ok()?).ok()?, Unit::BarrelMile,
        BasisDefinition::VolumeDistance(liquid),
        Source::new(atoms::field(value, "reference").ok()?, authority).ok()?).ok()
}

/// Verify the entire reviewed coordinate map against the report, independent of
/// array ordering. This does not establish what the physical XLSX cells contain.
fn mapping_matches(mapping: &JsonValue, report: &JsonValue, review: Review, workbook: SourceSha256) -> Option<()> {
    let mut keys = vec!["schema", "accession", "source_sha256", "eligible", "retained", "ppi_base", "ppi_end",
        "ppi_series", "quantile_lower", "quantile_upper", "admission"];
    if mapping.get("answer_unit").is_some() { keys.push("answer_unit"); }
    atoms::fields(mapping, &keys).ok()?;
    if atoms::field(mapping, "schema").ok()? != "fpline.rm26-cell-map/1"
        || atoms::field(mapping, "accession").ok()? != review.accession()
        || atoms::source(mapping.get("source_sha256")?).ok()? != workbook
        || mapping.get("answer_unit") != report.get("answer_unit") { return None; }
    let mut mapped = BTreeMap::new();
    for row in atoms::array(mapping.get("eligible")?, MAX_CIDS).ok()? {
        let mut roles = ENDPOINTS.to_vec();
        if row.get("growth").is_some() { roles.push("growth"); }
        atoms::fields(row, &roles).ok()?;
        let key = coordinate(row.get("cid")?)?;
        let slots = roles.iter().map(|role| Some(((*role).to_owned(), coordinate(row.get(role)? )?)))
            .collect::<Option<BTreeMap<_, _>>>()?;
        if mapped.insert(key, slots).is_some() { return None; }
    }
    if mapped.len() != review.counts().0 { return None; }
    let observed = atoms::array(report.get("eligible")?, MAX_CIDS).ok()?;
    if observed.len() != mapped.len() { return None; }
    for row in observed {
        let expected = mapped.remove(&located(row.get("cid")?)?)?;
        if row.get("growth").is_some() != expected.contains_key("growth") { return None; }
        for (role, cell) in expected {
            if located(row.get(&role)?)? != cell { return None; }
        }
    }
    if !mapped.is_empty() { return None; }
    let mut retained = BTreeSet::new();
    for cell in atoms::array(mapping.get("retained")?, MAX_CIDS).ok()? {
        if !retained.insert(coordinate(cell)?) { return None; }
    }
    if retained.len() != review.counts().1 { return None; }
    let observed = atoms::array(report.get("retained")?, MAX_CIDS).ok()?;
    if observed.len() != retained.len() { return None; }
    for cell in observed { if !retained.remove(&located(cell)?) { return None; } }
    if !retained.is_empty() { return None; }
    for role in ["ppi_base", "ppi_end", "ppi_series", "quantile_lower", "quantile_upper"] {
        if coordinate(mapping.get(role)?)? != located(report.get(role)?)? { return None; }
    }
    Some(())
}

fn tolerance(bytes: &[u8], source: SourceSha256) -> Option<AbsoluteTolerance> {
    let value = json::parse(bytes).ok()?;
    atoms::fields(&value, &["schema", "id", "unit", "absolute"]).ok()?;
    if atoms::field(&value, "schema").ok()? != "fpline.rm26-tolerance/1"
        || atoms::field(&value, "unit").ok()? != "percentage_points" { return None; }
    let absolute = fraction(&value, "absolute")?;
    if absolute.numerator() < 0 || absolute.numerator() as u128 > absolute.denominator() / 1_000_000_000 { return None; }
    AbsoluteTolerance::from_registry(atoms::id(value.get("id")?).ok()?, absolute, source_address(source)).ok()
}

#[allow(clippy::too_many_arguments)]
fn oracle(value: &JsonValue, review: Review, sources: &[RetainedSourceInput; 5],
    scope: &FilingDecisionScope, cut: &QueryCut, expected_content: Digest,
    tolerance: AbsoluteTolerance, admissions: &[FilingAdmission; 5]) -> Option<KahnOracleSpec> {
    atoms::fields(value, &["schema", "id", "accession", "workbook_sha256", "mapping_sha256", "report_sha256", "tolerance_sha256",
        "expected_pp", "answer_worksheet", "answer_cell", "ppi_base", "ppi_end", "rows", "retained_cids"]).ok()?;
    if atoms::field(value, "schema").ok()? != "fpline.rm26-oracle/1"
        || atoms::field(value, "accession").ok()? != review.accession() { return None; }
    for (name, source) in ["workbook_sha256", "mapping_sha256", "report_sha256", "tolerance_sha256"]
        .into_iter().zip(&sources[..4]) {
        if atoms::source(value.get(name)?).ok()? != source.raw.source_sha256 { return None; }
    }
    let mut rows = Vec::new();
    for row in atoms::array(value.get("rows")?, MAX_CIDS).ok()? {
        atoms::fields(row, &["cid", "base_cost", "end_cost", "base_barrel_miles", "end_barrel_miles"]).ok()?;
        rows.push(KahnRow::new(cid(row.get("cid")?)?, fraction(row, "base_cost")?, fraction(row, "end_cost")?,
            fraction(row, "base_barrel_miles")?, fraction(row, "end_barrel_miles")?).ok()?);
    }
    let retained_cids = cids(value.get("retained_cids")?)?;
    if (rows.len(), retained_cids.len()) != review.counts() { return None; }
    let expected_pp = fraction(value, "expected_pp")?;
    let (trillionths, sheet, cell) = match review {
        Review::Nopr => (-1_423_294_048_624, "Exhibit 1", "C11"),
        Review::Final => (-547_985_307_557, "Exh1", "D12"),
    };
    if expected_pp != Rational::new(trillionths, 1_000_000_000_000).ok()?
        || atoms::field(value, "answer_worksheet").ok()? != sheet
        || atoms::field(value, "answer_cell").ok()? != cell { return None; }
    let expected_input = KahnInput::new(rows, fraction(value, "ppi_base")?, fraction(value, "ppi_end")?, QuantileConvention::Type7).ok()?;
    let mut admission = admissions[4].clone();
    // No permission aliases: every key is an actual governed SHA-256 material
    // address. The original workbook and tolerance stay guarded on mismatch.
    for supporting in [&admissions[0], &admissions[3]] {
        admission.restrictions.label = admission.restrictions.label.join(&supporting.restrictions.label).ok()?;
        admission.restrictions.rights = admission.restrictions.rights.join(&supporting.restrictions.rights).ok()?;
    }
    Some(KahnOracleSpec {
        id: atoms::id(value.get("id")?).ok()?, world: scope.world.clone(), cut: cut.clone(),
        manifest_source: source_address(sources[4].raw.source_sha256),
        workpaper: WorkpaperIdentity { source_sha256: sources[0].raw.source_sha256, content_digest: expected_content },
        expected_input, retained_cids, expected_pp, tolerance,
        answer_worksheet: sheet.into(), answer_cell: cell.into(), admission,
    })
}

/// Only binding_pins uses None, before owner review and without calculation.
/// Runtime resolution must supply the original independent workpaper pin.
#[allow(clippy::too_many_arguments)]
pub(crate) fn assemble(scope: &FilingDecisionScope, review: Review, cut: &QueryCut,
    sources: &[RetainedSourceInput; 5], payloads: [&[u8]; 5], admissions: &[FilingAdmission; 5],
    expected_content: Option<Digest>) -> Option<(Workpaper, KahnOracleSpec)> {
    for (bytes, source) in payloads.iter().zip(sources) {
        if &sha256_bytes(bytes) != source.raw.source_sha256.as_bytes() || hash(bytes) != source.raw.content_digest { return None; }
    }
    if payloads[1..].iter().any(|bytes| bytes.len() > json::MAX_BYTES) { return None; }
    let mapping = json::parse(payloads[1]).ok()?;
    let report = json::parse(payloads[2]).ok()?;
    mapping_matches(&mapping, &report, review, sources[0].raw.source_sha256)?;
    if let Some(size) = report.get("byte_size")
        && atoms::unsigned(size).ok()? != payloads[0].len() as u64 { return None; }
    let owner = mapping.get("admission")?;
    atoms::fields(owner, &["vintage", "publication", "barrel_mile_basis", "declared_cids", "exclusions"]).ok()?;
    let map_address = source_address(sources[1].raw.source_sha256);
    let basis = basis(owner.get("barrel_mile_basis")?, map_address)?;
    let mut exclusions = Vec::new();
    for row in atoms::array(owner.get("exclusions")?, MAX_CIDS).ok()? {
        atoms::fields(row, &["cid", "reason"]).ok()?;
        let cell = text_cell(row.get("cid")?)?;
        cid(row.get("cid")?.get("value")?)?;
        exclusions.push(WorkpaperRow { cid: cell, disposition: WorkpaperDisposition::Excluded {
            reason: text_cell(row.get("reason")?)?,
            evidence: BTreeSet::from([WorkpaperSourceId::Exclusion(map_address)]),
        } });
    }
    let mut provenance = BTreeMap::from([
        (WorkpaperSourceId::Workbook(sources[0].raw.source_sha256), admissions[0].clone()),
        (WorkpaperSourceId::Mapping(map_address), admissions[1].clone()),
        (WorkpaperSourceId::Basis(map_address), admissions[1].clone()),
    ]);
    if !exclusions.is_empty() { provenance.insert(WorkpaperSourceId::Exclusion(map_address), admissions[1].clone()); }
    let workpaper = admit_rm26_report(payloads[2], Rm26Admission {
        review, report_digest: sources[2].raw.content_digest,
        map_sha256: sources[1].raw.source_sha256,
        // Source-rights address, not a second inferred grant for the BLAKE3 pin.
        mapping_digest: map_address, source_sha256: sources[0].raw.source_sha256,
        world: scope.world.clone(), cut: cut.clone(), vintage: atoms::field(owner, "vintage").ok()?.into(),
        publication_time: atoms::read_availability(owner.get("publication")?).ok()?,
        admission: admissions[2].clone(), sources: provenance, barrel_mile_basis: basis,
        declared_cids: cids(owner.get("declared_cids")?)?, exclusions, quantile_convention: QuantileConvention::Type7,
    }).ok()?;
    let tolerance = tolerance(payloads[3], sources[3].raw.source_sha256)?;
    let manifest = json::parse(payloads[4]).ok()?;
    let expected = oracle(&manifest, review, sources, scope, cut,
        expected_content.unwrap_or(workpaper.identity().content_digest), tolerance, admissions)?;
    Some((workpaper, expected))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_oracle_rationals_refuse_lossy_or_ambiguous_spellings() {
        assert_eq!(ratio("1152921504606846977/1152921504606846976"),
            Rational::new((1_i128 << 60) + 1, 1_u128 << 60).ok());
        for invalid in ["1.0", "2/2", "+1/1", "01/1", "1/0", "1/-1", "NaN/1"] {
            assert!(ratio(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn reviewed_coordinate_profile_is_explicit_and_bounded() {
        let parse = |value: &str| json::parse(value.as_bytes()).unwrap();
        assert_eq!(coordinate(&parse("[\"Data\",\"XFD1048576\"]")).unwrap().a1(), "XFD1048576");
        for invalid in ["[\"Data\",\"XFE1\"]", "[\"Data\",\"A0\"]", "[\"Data\",\"$A$1\"]",
            "[\"Data\",\"A1\",\"B1\"]", "{\"sheet\":\"Data\",\"cell\":\"A1\"}"] {
            assert!(coordinate(&parse(invalid)).is_none(), "{invalid}");
        }
    }
}
