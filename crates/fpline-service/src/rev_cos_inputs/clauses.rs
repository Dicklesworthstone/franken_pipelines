//! Verify exact decoded clause spans against selected, admitted LegalFacts.
//! Source viewer labels never establish a legal status or a rate basis here.
use super::*;
use std::{collections::{BTreeMap, BTreeSet}, io::Read};
use fpline_claim::{LegalPayloadView, LegalView};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_filing::etariff::{EtariffLimits, decode_etariff};
use fpline_object::CasStore;

const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
const MAX_EXCERPT_BYTES: usize = 64 * 1024 * 1024;

struct SelectedClause<'a> {
    row: &'a ScopeId,
    instrument: &'a ScopeId,
    fact: &'a LegalView,
    selector: &'a EtariffClauseSelector,
    source: &'a RetainedSourceInput,
}

fn mismatch() -> RevCosInputError { RevenueCosError::SourceOutsideMapping.into() }

/// The complete filing, mapping and legal metadata guard must have succeeded
/// before this function is called. Group by original CAS root so many clauses
/// from one retained export neither repeatedly parse it nor multiply its byte
/// budget. Unselected future declarations never cause source objects to open.
pub(super) fn verify_clauses<'a>(
    cas: &CasStore,
    input: &'a RevCosInput,
    legal: &'a BTreeMap<ScopeId, BTreeMap<ScopeId, StoredLegalSelection>>,
) -> Result<Vec<RevCosClause>, RevCosInputError> {
    let rows: Vec<_> = input.spec.basis.iter().map(|row| (&row.id, &row.instruments)).collect();
    verify_basis_clauses(cas, &rows, legal)
}

/// Shared exact-byte verifier for an already authorized set of owner-declared
/// basis clauses. The consuming recipe supplies the separate role and guard;
/// this helper never infers a classification from source prose.
pub(crate) fn verify_basis_clauses<'a>(
    cas: &CasStore,
    rows: &[(&'a ScopeId, &'a BTreeMap<ScopeId, BTreeMap<LegalFactId, EtariffClauseSelector>>)],
    legal: &'a BTreeMap<ScopeId, BTreeMap<ScopeId, StoredLegalSelection>>,
) -> Result<Vec<RevCosClause>, RevCosInputError> {
    let mut sources: BTreeMap<Digest, Vec<SelectedClause<'a>>> = BTreeMap::new();
    let mut selected_count = 0usize;
    for (row, instruments) in rows {
        let stored = legal.get(*row).ok_or(RevenueCosError::RateBasisJoinMissing)?;
        for (instrument, versions) in *instruments {
            let stored = stored.get(instrument).ok_or(RevenueCosError::RateBasisJoinMissing)?;
            let mut seen = BTreeSet::new();
            for segment in stored.selection.segments() {
                let fact = segment.view();
                if !seen.insert(fact.id()) { continue; }
                selected_count = selected_count.checked_add(1)
                    .filter(|count| *count <= MAX_REV_COS_CLAUSES)
                    .ok_or(RevCosInputError::Invalid("revenue/COS selected clauses exceed the source bound"))?;
                if &fact.instrument().identity != instrument { return Err(mismatch()); }
                let selector = versions.get(&fact.id()).ok_or_else(mismatch)?;
                let material = stored.material.get(&fact.id()).ok_or_else(mismatch)?;
                let mut matching = material.sources.iter()
                    .filter(|source| source.raw.source_sha256 == selector.source);
                let source = matching.next().ok_or_else(mismatch)?;
                if matching.next().is_some()
                    || !fact.provenance().sources.contains(&selector.source)
                    || !stored.sources.iter().any(|evidence| evidence.fact == fact.id()
                        && !evidence.authority_witness && evidence.source_sha256 == selector.source
                        && evidence.cas_root == source.raw.cas_root
                        && evidence.content_digest == source.raw.content_digest
                        && evidence.committed == source.committed)
                { return Err(mismatch()); }
                sources.entry(source.raw.cas_root).or_default().push(SelectedClause {
                    row, instrument, fact, selector, source,
                });
            }
        }
    }
    let mut clauses = Vec::with_capacity(selected_count);
    let mut bytes_read = 0usize;
    let mut excerpt_bytes = 0usize;
    for (root, selected) in sources {
        let mut reader = cas.open_verified(root).map_err(CaptureError::from)?;
        let size = usize::try_from(reader.manifest().total_bytes).ok()
            .filter(|size| *size <= EtariffLimits::default().xml.max_input_bytes)
            .ok_or(RevCosInputError::Invalid("revenue/COS eTariff source exceeds its parser byte bound"))?;
        bytes_read = bytes_read.checked_add(size).filter(|size| *size <= MAX_SOURCE_BYTES)
            .ok_or(RevCosInputError::Invalid("revenue/COS clause sources exceed the aggregate byte bound"))?;
        if selected.iter().any(|selected|
            reader.manifest().raw_sha256 != *selected.selector.source.as_bytes())
        { return Err(mismatch()); }
        let mut bytes = Vec::with_capacity(size);
        reader.read_to_end(&mut bytes)
            .map_err(|_| CaptureError::Integrity("cannot read the retained revenue/COS tariff source"))?;
        let digest = hash(&bytes);
        if selected.iter().any(|selected| selected.source.raw.content_digest != digest) {
            return Err(mismatch());
        }
        let document = decode_etariff(&bytes)?;
        if selected.iter().any(|selected| document.source_sha256() != *selected.selector.source.as_bytes()) {
            return Err(mismatch());
        }
        let wanted: BTreeSet<_> = selected.iter().map(|selected| selected.selector.record.clone()).collect();
        let companies: BTreeSet<_> = wanted.iter().map(|record| record.company_id.as_str()).collect();
        let mut records = BTreeMap::new();
        for tariff in document.tariffs() {
            if tariff.company_id().is_none_or(|company| !companies.contains(company)) { continue; }
            for record in tariff.records() {
                let key = tariff.record_key(record)?;
                if wanted.contains(&key) && records.insert(key, record).is_some() {
                    return Err(mismatch());
                }
            }
        }
        for selected in selected {
            let selector = selected.selector;
            let record = records.get(&selector.record).ok_or_else(mismatch)?;
            let field = record.field("record_plain_text").ok_or_else(mismatch)?;
            let decoded = field.value().ok_or_else(mismatch)?;
            let text = exact_span(decoded, selector.text_start, selector.text_end)?;
            let LegalPayloadView::Clause { locator, text_sha256 } = selected.fact.payload()
                else { return Err(mismatch()); };
            if sha256_bytes(text.as_bytes()) != *text_sha256.as_bytes() { return Err(mismatch()); }
            excerpt_bytes = excerpt_bytes.checked_add(text.len())
                .filter(|size| *size <= MAX_EXCERPT_BYTES)
                .ok_or(RevCosInputError::Invalid("revenue/COS excerpts exceed the aggregate byte bound"))?;
            clauses.push(RevCosClause {
                row: selected.row.clone(), instrument: selected.instrument.clone(),
                fact: selected.fact.id(), clause: selector.clause.clone(),
                source_sha256: selector.source, cas_root: root,
                content_digest: selected.source.raw.content_digest,
                source_committed: selected.source.committed,
                record: selector.record.clone(), record_locator: record.locator().clone(),
                field_locator: field.locator().clone(), record_content_sha256: record.content_sha256(),
                text_start: selector.text_start, text_end: selector.text_end,
                text: text.to_owned(), text_sha256: *text_sha256, locator: locator.clone(),
            });
        }
    }
    clauses.sort_by(|left, right| left.row.cmp(&right.row)
        .then_with(|| left.instrument.cmp(&right.instrument)).then_with(|| left.fact.cmp(&right.fact))
        .then_with(|| left.clause.cmp(&right.clause)));
    Ok(clauses)
}

fn exact_span(text: &str, start: usize, end: usize) -> Result<&str, RevCosInputError> {
    if start >= end || end - start > MAX_REV_COS_CLAUSE_BYTES { return Err(mismatch()); }
    text.get(start..end).ok_or_else(mismatch)
}
