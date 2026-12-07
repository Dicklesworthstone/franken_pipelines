//! Atomic whole-instance extraction into the canonical admitted-filing log.
//! Source-owner publication/delivery evidence remains an explicit input.
use super::*;
use fpline_claim::Label;
use fpline_envelope::json;
use fpline_filing::{
    admission::{FilingAdmissionContext, PeriodConvention, XbrlRespondentBinding, admit_xbrl_observation},
    extract::{CellStatus, ExtractionRequest, extract_xbrl}, mapping::ConceptMap,
};
use fpline_xbrl::taxonomy::TaxonomySet;
use crate::harvest_store::{CapturedBytes, material_binding_bytes};

const BATCH_KIND: &str = "filing.admitted.batch";
const BATCH_SCHEMA: &str = "fpline.admitted-filing-batch/1";
const MAX_FACTS: usize = 4096;
const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;
const MAX_BATCH_METADATA: usize = 8 * 1024 * 1024;

/// The owner supplies the actual issuer act, mapping and availability witness.
/// The adapter extracts retained bytes; no fact or amount override is accepted.
pub struct XbrlBatchWrite<'a, 'taxonomy> {
    pub key: &'a str,
    pub capture: &'a CapturedBytes,
    pub taxonomy: &'a TaxonomySet<'taxonomy>,
    pub mapping: &'a ConceptMap,
    pub request: &'a ExtractionRequest,
    pub respondent: &'a XbrlRespondentBinding,
    pub admission: &'a FilingAdmissionContext,
    pub convention: PeriodConvention,
    pub filing_act: &'a LegalFact,
    pub sender_taint: &'a Label,
    pub evidence: FilingAvailabilityEvidence,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingCellCoverage { pub rule_id: String, pub status: CellStatus, pub observations: u64 }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingBatchCommit {
    pub receipts: Vec<FilingAdmissionReceipt>,
    pub cells: Vec<FilingCellCoverage>,
    pub unmapped_facts: u64,
    pub input_digest: Digest,
    pub already_prepared: bool,
    pub anchor: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct ManifestFact { id: FilingFactId, key: String, input: Digest }
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Manifest {
    scope: FilingDecisionScope,
    pub key: String,
    facts: Vec<ManifestFact>,
    cells: Vec<FilingCellCoverage>,
    unmapped: u64,
    input: Digest,
}
#[derive(Clone)]
pub(super) struct RecordedBatch {
    pub manifest: Manifest,
    pub committed: ContextRef,
    pub record_time: TimeEvidence,
}
impl RecordedBatch {
    pub(super) fn receipts(&self) -> Vec<FilingAdmissionReceipt> {
        self.manifest.facts.iter().map(|fact| FilingAdmissionReceipt {
            fact: fact.id.clone(), committed: self.committed, record_time: self.record_time, input_digest: fact.input,
        }).collect()
    }
    pub(super) fn finish(self, already_prepared: bool, anchor: String) -> FilingBatchCommit {
        FilingBatchCommit { receipts: self.receipts(), cells: self.manifest.cells, unmapped_facts: self.manifest.unmapped,
            input_digest: self.manifest.input, already_prepared, anchor }
    }
}
pub(super) enum PreparedBatch {
    Replay(RecordedBatch),
    Fresh { manifest: Manifest, rows: Vec<(Event, RecordArchive, RecordArchive)>, expected_head: ContextRef },
}
fn child_key(key: &str, index: usize) -> String { format!("fpline-batch:{}:{index}", hash(key.as_bytes())) }

pub(super) fn prepare_xbrl(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    write: &XbrlBatchWrite<'_, '_>, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<PreparedBatch>, FilingStoreError> {
    if write.key.is_empty() || write.key.len() > 1024 { return Err(FilingStoreError::Invalid("bounded nonempty filing batch key required")); }
    if write.capture.scope().world != scope.world || write.capture.scope().principal != scope.principal
        || write.admission.world != scope.world || write.filing_act.world() != &scope.world {
        return Err(FilingStoreError::Invalid("captured extraction belongs to another owner or world"));
    }
    let raw = write.capture.receipt().raw.as_ref().ok_or(FilingStoreError::Invalid("captured extraction has no retained source"))?;
    let retained_restrictions = &write.capture.admission().restrictions;
    let gate = GuardedOutput { world: &scope.world, label: &retained_restrictions.label,
        rights: &retained_restrictions.rights, existence: &Existence::ContentOnly, digest: raw.content_digest };
    if !matches!(guard(Some(gate), context, || ())?, Projected::Visible(())) { return Ok(Projected::NotFound); }
    let source = RetainedFilingSource { raw: raw.clone(), committed: write.capture.receipt().committed };
    let material_binding = material_binding_bytes(write.capture)?;
    let Projected::Visible((restrictions, _)) = source_restrictions(ledger, cas, scope, &source,
        &write.evidence, material_binding.as_deref(), context.viewer.at(), context, None)?
        else { return Ok(Projected::NotFound); };
    if restrictions.label != retained_restrictions.label.join(&restrictions.label)?
        || !retained_restrictions.rights.sources().iter().all(|r| restrictions.rights.sources().contains(r))
        || !restrictions.rights.sources().iter().any(|right|
            right.source == Digest::from_bytes(*raw.source_sha256.as_bytes())) {
        return Err(FilingStoreError::Invalid("captured extraction lacks the actual raw-SHA material restriction"));
    }
    let manifest = cas.verify_object(raw.cas_root)?;
    if manifest.total_bytes > fpline_filing::extract::ExtractionLimits::default().xbrl.xml.max_input_bytes as u64 {
        return Err(ExtractionError::ResourceLimit("input bytes").into());
    }
    if manifest.total_bytes != write.capture.bytes().len() as u64 {
        return Err(FilingStoreError::Integrity("opaque captured size differs from its retained source"));
    }
    let retained = cas.get_verified(raw.cas_root)?.1;
    if retained != write.capture.bytes() || hash(&retained) != raw.content_digest
        || fpline_core::hash::sha256_bytes(&retained) != *raw.source_sha256.as_bytes() {
        return Err(FilingStoreError::Integrity("opaque captured bytes differ from the verified retained source"));
    }
    let extracted = extract_xbrl(&retained, *raw.source_sha256.as_bytes(), write.taxonomy, write.mapping, write.request)?;
    // Deterministic repeat of the real extractor, not independent oracle proof.
    let repeated = extract_xbrl(&retained, *raw.source_sha256.as_bytes(), write.taxonomy, write.mapping, write.request)?;
    extracted.verify_reparse(&repeated).map_err(AdmissionError::from)?;
    let mut admitted = Vec::new();
    let mut cells = Vec::new();
    for cell in extracted.cells() {
        if cells.len() >= MAX_FACTS { return Err(FilingStoreError::Invalid("filing batch mapping-cell bound")); }
        cells.push(FilingCellCoverage { rule_id: cell.rule_id().into(), status: cell.status(), observations: cell.facts().len() as u64 });
        for occurrence in 0..cell.facts().len() {
            if admitted.len() >= MAX_FACTS { return Err(FilingStoreError::Invalid("filing batch observation bound")); }
            admitted.push(admit_xbrl_observation(&extracted, cell.rule_id(), occurrence, write.respondent,
                write.admission, write.convention, registry, write.filing_act, &restrictions, write.sender_taint)?);
        }
    }
    if admitted.is_empty() { return Err(FilingStoreError::Invalid("instance has no admissible observed mapping cells")); }
    admitted.sort_by(|a, b| a.fact().id().cmp(b.fact().id()));
    if admitted.windows(2).any(|pair| pair[0].fact().id() == pair[1].fact().id()) {
        return Err(FilingStoreError::Invalid("mapping emitted duplicate immutable filing identities"));
    }
    cells.sort_by(|a, b| a.rule_id.cmp(&b.rule_id));
    let mut rows = Vec::new();
    let mut archive_bytes = 0usize;
    let mut metadata_bytes = 0usize;
    for (index, extraction) in admitted.iter().enumerate() {
        let key = child_key(write.key, index);
        let fact = FilingWrite { key: &key, extraction, filing_act: write.filing_act, source: source.clone(),
            evidence: write.evidence.clone(), replaces: None };
        let Projected::Visible(row) = prepare_event(ledger, cas, scope, &fact, material_binding.clone(), context, None)?
            else { return Ok(Projected::NotFound); };
        archive_bytes = archive_bytes.checked_add(row.1.body().len()).and_then(|n| n.checked_add(row.2.body().len()))
            .ok_or(FilingStoreError::Invalid("filing archive size overflow"))?;
        metadata_bytes = metadata_bytes.checked_add(codec::encode(&row.0)?.len())
            .ok_or(FilingStoreError::Invalid("filing metadata size overflow"))?;
        if archive_bytes > MAX_ARCHIVE_BYTES || metadata_bytes > MAX_BATCH_METADATA {
            return Err(FilingStoreError::Invalid("filing batch storage bound"));
        }
        rows.push(row);
    }
    let head = ledger.head(ContextId::CellFil);
    let Projected::Visible(state) = recover(ledger, cas, scope, registry, context, head.seq, None, None)?
        else { return Ok(Projected::NotFound); };
    for (event, _, _) in &mut rows { event.refs = required_refs(event, &state)?; }
    let facts = rows.iter().map(|(event, _, _)| Ok(ManifestFact { id: event.fact.clone(), key: event.key.clone(), input: event.input_digest()? }))
        .collect::<Result<Vec<_>, FilingStoreError>>()?;
    let mut manifest = Manifest { scope: scope.clone(), key: write.key.into(), facts, cells,
        unmapped: extracted.unmapped().len() as u64, input: Digest::from_bytes([0; 32]) };
    manifest.input = hash(&manifest_bytes(&manifest, false)?);
    if let Some(recorded) = state.batches.get(write.key) {
        if recorded.manifest != manifest { return Err(FilingStoreError::Conflict("filing batch key names different source, mapping or observations")); }
        return Ok(Projected::Visible(PreparedBatch::Replay(recorded.clone())));
    }
    if state.receipts.len().checked_add(rows.len()).is_none_or(|n| n > MAX_EVENTS) {
        return Err(FilingStoreError::Invalid("filing history admission bound reached"));
    }
    let seq = head.seq.checked_add(1).ok_or(FilingStoreError::Invalid("filing sequence exhausted"))?;
    let mut versions = Vec::new();
    let mut revisions = Vec::new();
    for (index, (event, fact_archive, act_archive)) in rows.iter().enumerate() {
        if state.receipts.contains_key(&event.key) { return Err(FilingStoreError::Conflict("filing batch child key is already committed")); }
        preflight_fresh_event(event, state.receipts.len() + index)?;
        let (fact, _) = restore_prepared(scope, event, fact_archive, act_archive, &state, registry)?;
        // Manifest subject sorts before ff_ subjects; each fact contributes three rows.
        let ordinal = u32::try_from(1 + index * 3).map_err(|_| FilingStoreError::Invalid("filing ordinal overflow"))?;
        let (version, revision) = history_rows(event, fact, seq, ordinal);
        versions.push(version); revisions.extend(revision);
    }
    // All rows enter one NEW history sequence; repeated same-sequence appends
    // would be edits and are deliberately rejected by FilingHistory.
    state.history.append_admitted(versions, revisions, vec![])?;
    let events: Vec<_> = rows.iter().map(|(event, _, _)| event.clone()).collect();
    verify_manifest(&manifest, &events)?;
    encoded_bundle(&manifest, &events, None)?;
    Ok(Projected::Visible(PreparedBatch::Fresh { manifest, rows,
        expected_head: ContextRef { context: ContextId::CellFil, seq: head.seq, digest: head.digest } }))
}

pub(super) fn commit_batch(
    ledger: &mut LedgerStore, cas: &mut CasStore, manifest: Manifest,
    mut rows: Vec<(Event, RecordArchive, RecordArchive)>, expected_head: ContextRef,
    producer: String, stack_lock: Digest, time: TimeEvidence,
) -> Result<RecordedBatch, FilingStoreError> {
    check_admission_time(ledger, time)?;
    let head = ledger.head(ContextId::CellFil);
    if head.seq != expected_head.seq || head.digest != expected_head.digest {
        return Err(FilingStoreError::Conflict("filing authority advanced after batch preparation"));
    }
    for (event, _, _) in &rows { check_dependencies(ledger, cas, event, time)?; }
    let preview_events: Vec<_> = rows.iter().map(|(event, _, _)| event.clone()).collect();
    let preview = LedgerBatch { batch_id: format!("filing-batch-{}", manifest.input), context: ContextId::CellFil,
        cell: 0, epoch: 0, seq: head.seq.checked_add(1).ok_or(FilingStoreError::Invalid("filing sequence exhausted"))?,
        prev_hash: head.digest, durability: DurabilityClass::Durable,
        deltas: encoded_bundle(&manifest, &preview_events, None)?,
        witnesses: vec![HeadWitness { context: ContextId::CellFil, subject: "*".into(),
            expected_seq: head.seq, expected_digest: head.digest }],
        producer: producer.clone(), code_rev: "m0-dev".into(), stack_lock_digest: stack_lock,
        record_time: time, combiner_tx_id: None };
    // Check the complete ledger frame, including duplicated references and
    // metadata, before CAS writes. Replacing fixed-length roots preserves size.
    let frame = preview.encode_frame(2).map_err(|_| FilingStoreError::Invalid("filing batch exceeds ledger frame bounds"))?;
    let (decoded, _) = LedgerBatch::decode_frame(&frame).map_err(|_| FilingStoreError::Invalid("filing batch is not canonically restartable"))?;
    if decoded != preview { return Err(FilingStoreError::Invalid("filing batch is not canonically restartable")); }
    for (event, fact, act) in &mut rows {
        event.fact_root = cas.put_bytes(fact.body())?.0.root;
        event.act_root = cas.put_bytes(act.body())?.0.root;
    }
    let events: Vec<_> = rows.into_iter().map(|(event, _, _)| event).collect();
    let deltas = encoded_bundle(&manifest, &events, Some(cas))?;
    let receipt = ledger.append_batch(ContextId::CellFil, preview.batch_id, producer,
        "m0-dev", stack_lock, DurabilityClass::Durable, deltas, preview.witnesses, Some(time))?;
    Ok(RecordedBatch { manifest, committed: ContextRef { context: ContextId::CellFil,
        seq: receipt.seq, digest: receipt.digest }, record_time: time })
}

fn encoded_bundle(manifest: &Manifest, events: &[Event], mut cas: Option<&mut CasStore>) -> Result<Vec<DeltaRecord>, FilingStoreError> {
    let bytes = manifest_bytes(manifest, true)?;
    let mut size = bytes.len();
    let root = if let Some(cas) = cas.as_deref_mut() { cas.put_bytes(&bytes)?.0.root } else { Digest::from_bytes([0; 32]) };
    let mut deltas = vec![manifest_delta(manifest, events, root, bytes)];
    for event in events {
        let bytes = codec::encode(event)?;
        size = size.checked_add(bytes.len()).ok_or(FilingStoreError::Invalid("filing batch metadata overflow"))?;
        if size > MAX_BATCH_METADATA { return Err(FilingStoreError::Invalid("filing batch metadata bound")); }
        let root = if let Some(cas) = cas.as_deref_mut() { cas.put_bytes(&bytes)?.0.root } else { Digest::from_bytes([0; 32]) };
        deltas.extend(event_deltas(event, root, bytes)?);
    }
    deltas.sort();
    Ok(deltas)
}

pub(super) struct RetainedBatch { pub events: Vec<(u32, Event)>, pub manifest: Option<Manifest> }

pub(super) fn decode_retained(
    ledger: &LedgerStore, batch: &LedgerBatch, cas: &CasStore, scope: &FilingDecisionScope, context: &ViewContext<'_>,
) -> Result<Projected<Option<RetainedBatch>>, FilingStoreError> {
    let rows: Vec<_> = batch.deltas.iter().enumerate().filter(|(_, d)| d.kind == EVENT_KIND).collect();
    if rows.is_empty() { return Ok(Projected::Visible(None)); }
    if rows.len() > MAX_FACTS { return Ok(Projected::NotFound); }
    let mut events = Vec::new();
    for (ordinal, delta) in &rows {
        let Ok(event) = codec::decode(&delta.payload) else { return Ok(Projected::NotFound); };
        events.push((*ordinal as u32, event));
    }
    if !events.iter().any(|(_, event)| &event.scope == scope) { return Ok(Projected::Visible(None)); }
    if events.iter().any(|(_, event)| &event.scope != scope) { return Ok(Projected::NotFound); }
    // Decide all in-scope disclosure before opening event/source/archive CAS.
    for (_, event) in &events { if !permitted(event, context)? { return Ok(Projected::NotFound); } }
    // Guard every effective handoff and every original source admission before
    // any row's raw, material-policy, archive or manifest CAS is inspected.
    for (_, event) in &events {
        if !matches!(guard_captured_sources(ledger, &[(&event.source.raw, event.source.committed),
            (&event.evidence.witness.raw, event.evidence.witness.committed)], context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        if let Some(inputs) = &event.material
            && !matches!(guard_source_inputs(ledger, &[&inputs[0], &inputs[1]], context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
    }
    for (_, event) in &events {
        let Projected::Visible((restrictions, source_refs)) = source_restrictions(ledger, cas, scope,
            &event.source, &event.evidence, event.material_binding.as_deref(), batch.record_time.observed_at(),
            context, event.material.as_ref())? else { return Ok(Projected::NotFound); };
        if restrictions != event.restrictions || source_refs != event.source_refs {
            return Err(FilingStoreError::Integrity("filing source restrictions or dependencies changed in retained admission"));
        }
        if let Some(inputs) = &event.material {
            for input in inputs {
                if source_input_checked_at(input)?.is_some_and(|at| at > batch.record_time.observed_at()) {
                    return Err(FilingStoreError::Integrity("filing was recorded before its material permission check"));
                }
            }
        }
    }
    let manifests: Vec<_> = batch.deltas.iter().filter(|d| d.kind == BATCH_KIND).collect();
    let manifest = match manifests.as_slice() {
        [] if rows.len() == 1 => None,
        [delta] => Some(decode_manifest(&delta.payload)?),
        _ => return Err(FilingStoreError::Integrity("filing batch has no unique atomic manifest")),
    };
    let plain: Vec<_> = events.iter().map(|(_, event)| event.clone()).collect();
    if let Some(manifest) = &manifest { verify_manifest(manifest, &plain)?; }
    let mut expected = Vec::new();
    for ((_, delta), (_, event)) in rows.iter().zip(&events) {
        let root = delta.cas_root.ok_or(FilingStoreError::Integrity("typed filing event lacks CAS"))?;
        if cas.verify_object(root)?.total_bytes != delta.payload.len() as u64
            || cas.get_verified(root)?.1 != delta.payload {
            return Err(FilingStoreError::Integrity("typed filing event differs from its committed CAS bytes"));
        }
        expected.extend(event_deltas(event, root, delta.payload.clone())?);
    }
    if let Some(manifest) = &manifest {
        let delta = manifests[0];
        let root = delta.cas_root.ok_or(FilingStoreError::Integrity("filing batch manifest lacks CAS"))?;
        if cas.verify_object(root)?.total_bytes != delta.payload.len() as u64
            || cas.get_verified(root)?.1 != delta.payload {
            return Err(FilingStoreError::Integrity("filing batch manifest differs from committed CAS bytes"));
        }
        expected.push(manifest_delta(manifest, &plain, root, delta.payload.clone()));
    }
    expected.sort();
    if expected != batch.deltas { return Err(FilingStoreError::Integrity("typed filing bundle differs from its exact committed deltas")); }
    Ok(Projected::Visible(Some(RetainedBatch { events, manifest })))
}
fn manifest_delta(manifest: &Manifest, events: &[Event], root: Digest, payload: Vec<u8>) -> DeltaRecord {
    DeltaRecord { subject: format!("batch-{}", manifest.input), kind: BATCH_KIND.into(), lane: "operator".into(),
        cas_root: Some(root), refs: events.iter().flat_map(|e| e.refs.iter().copied()).collect::<BTreeSet<_>>().into_iter().collect(), payload }
}
fn verify_manifest(manifest: &Manifest, events: &[Event]) -> Result<(), FilingStoreError> {
    if manifest.key.is_empty() || manifest.key.len() > 1024 || events.is_empty() || events.len() > MAX_FACTS
        || manifest.facts.len() != events.len() || manifest.cells.is_empty() || manifest.cells.len() > MAX_FACTS
        || manifest.facts.windows(2).any(|pair| pair[0].id >= pair[1].id)
        || manifest.cells.windows(2).any(|pair| pair[0].rule_id >= pair[1].rule_id)
        || manifest.cells.iter().any(|cell| cell.rule_id.is_empty() || cell.rule_id.len() > 8192
            || (cell.status == CellStatus::Present) != (cell.observations != 0))
        || manifest.cells.iter().try_fold(0u64, |sum, cell| sum.checked_add(cell.observations)) != Some(events.len() as u64)
        || hash(&manifest_bytes(manifest, false)?) != manifest.input {
        return Err(FilingStoreError::Integrity("atomic filing manifest is invalid"));
    }
    for (index, (fact, event)) in manifest.facts.iter().zip(events).enumerate() {
        if event.scope != manifest.scope || event.fact != fact.id || event.key != fact.key
            || fact.key != child_key(&manifest.key, index) || event.input_digest()? != fact.input {
            return Err(FilingStoreError::Integrity("atomic filing manifest differs from its admitted facts"));
        }
    }
    Ok(())
}
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn manifest_bytes(manifest: &Manifest, digest: bool) -> Result<Vec<u8>, FilingStoreError> {
    let mut value = object([
        ("schema", JsonValue::string(BATCH_SCHEMA)), ("key", JsonValue::string(&manifest.key)),
        ("world", JsonValue::string(manifest.scope.world.to_string())),
        ("context", JsonValue::string(manifest.scope.context.as_str())),
        ("principal", JsonValue::string(manifest.scope.principal.as_str())),
        ("observation_policy", JsonValue::string(manifest.scope.observation_policy.to_hex())),
        ("facts", JsonValue::Array(manifest.facts.iter().map(|fact| object([
            ("id", JsonValue::string(fact.id.as_str())), ("key", JsonValue::string(&fact.key)),
            ("input", JsonValue::string(fact.input.to_hex())),
        ])).collect())),
        ("cells", JsonValue::Array(manifest.cells.iter().map(|cell| object([
            ("rule", JsonValue::string(&cell.rule_id)), ("observations", JsonValue::unsigned(cell.observations)),
            ("status", JsonValue::string(match cell.status { CellStatus::Present => "present", CellStatus::Absent => "absent", CellStatus::NotCollected => "not_collected" })),
        ])).collect())), ("unmapped", JsonValue::unsigned(manifest.unmapped)),
    ]);
    if digest && let JsonValue::Object(ref mut fields) = value { fields.insert("input".into(), JsonValue::string(manifest.input.to_hex())); }
    json::encode(&value).map_err(|_| FilingStoreError::Invalid("filing batch manifest byte bound"))
}
fn decode_manifest(bytes: &[u8]) -> Result<Manifest, FilingStoreError> {
    let bad = || FilingStoreError::Integrity("invalid canonical filing batch manifest");
    let value = json::parse(bytes).map_err(|_| bad())?;
    fn text<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, FilingStoreError> {
        value.get(key).and_then(JsonValue::as_str).filter(|s| s.len() <= 8192)
            .ok_or(FilingStoreError::Integrity("invalid filing batch string"))
    }
    fn array<'a>(value: &'a JsonValue, key: &str) -> Result<&'a [JsonValue], FilingStoreError> {
        match value.get(key) { Some(JsonValue::Array(rows)) if rows.len() <= MAX_FACTS => Ok(rows),
            _ => Err(FilingStoreError::Integrity("invalid filing batch array")) }
    }
    fn number(value: &JsonValue, key: &str) -> Result<u64, FilingStoreError> {
        if let Some(JsonValue::Number(value)) = value.get(key)
            && let Ok(number) = value.parse::<u64>() && number.to_string() == *value { return Ok(number); }
        Err(FilingStoreError::Integrity("invalid filing batch number"))
    }
    if text(&value, "schema")? != BATCH_SCHEMA { return Err(bad()); }
    let facts = array(&value, "facts")?.iter().map(|row| Ok(ManifestFact {
        id: FilingFactId::parse(text(row, "id")?).map_err(|_| bad())?, key: text(row, "key")?.into(),
        input: Digest::parse_hex(text(row, "input")?).map_err(|_| bad())?,
    })).collect::<Result<Vec<_>, FilingStoreError>>()?;
    let cells = array(&value, "cells")?.iter().map(|row| Ok(FilingCellCoverage {
        rule_id: text(row, "rule")?.into(), observations: number(row, "observations")?,
        status: match text(row, "status")? { "present" => CellStatus::Present, "absent" => CellStatus::Absent,
            "not_collected" => CellStatus::NotCollected, _ => return Err(bad()) },
    })).collect::<Result<Vec<_>, FilingStoreError>>()?;
    let manifest = Manifest { scope: FilingDecisionScope {
        world: fpline_core::WorldId::parse(text(&value, "world")?).map_err(|_| bad())?,
        context: fpline_claim::ScopeId::parse(text(&value, "context")?).map_err(|_| bad())?,
        principal: fpline_claim::ScopeId::parse(text(&value, "principal")?).map_err(|_| bad())?,
        observation_policy: Digest::parse_hex(text(&value, "observation_policy")?).map_err(|_| bad())?,
    }, key: text(&value, "key")?.into(), facts, cells, unmapped: number(&value, "unmapped")?,
        input: Digest::parse_hex(text(&value, "input")?).map_err(|_| bad())? };
    if manifest_bytes(&manifest, true)? != bytes { return Err(bad()); }
    Ok(manifest)
}
