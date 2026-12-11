//! `KILL-FSQL` fallback backend: deterministic segment files + in-memory B-tree indexes.
//!
//! Produces byte-identical query results, exact `OrderedDecimalKey` ordering,
//! checked `i128` aggregates, and canonical BLAKE3 digests compared to the
//! pinned `fsqlite` backend.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fpline_core::hash::Hasher;
use fpline_runtime::storage::{
    DurabilityClass, IntegrityCheck, OsDurableFs, crc32c_portable, publish_durable_with_fs,
};

use crate::keys::{ExactAggregate, OrderedDecimalKey, RegisteredScale, checked_aggregate_i128};
use crate::model::{
    FilingFactRow, FilingQuery, ProjectionBatch, ProjectionCut, ProjectionError, ProjectionEvent,
    TariffTextRow, compute_canonical_digest, tokenize_text,
};
use crate::snapshot::{DecodedSnapshot, encode_verified_snapshot};

mod snapshot;

const MAGIC: &[u8; 4] = b"FPLN";
const KIND_PROJ_SEG: u16 = 0x5052;
const FORMAT_VERSION: u16 = 1;

/// Pure-Rust deterministic projection engine backed by atomic `FMT-PROJ-1` segment snapshots.
#[derive(Clone, Debug)]
pub struct SegmentsEngine {
    amount_scale: RegisteredScale,
    hwm: BTreeMap<String, (u64, [u8; 32])>,
    facts: BTreeMap<String, (OrderedDecimalKey, FilingFactRow)>,
    amount_index: BTreeSet<(OrderedDecimalKey, String)>,
    tariffs: BTreeMap<String, TariffTextRow>,
    tariff_inverted: BTreeMap<String, BTreeSet<String>>,
    cut: ProjectionCut,
}

impl SegmentsEngine {
    #[must_use]
    pub fn new(amount_scale: RegisteredScale) -> Self {
        Self {
            amount_scale,
            hwm: BTreeMap::new(),
            facts: BTreeMap::new(),
            amount_index: BTreeSet::new(),
            tariffs: BTreeMap::new(),
            tariff_inverted: BTreeMap::new(),
            cut: ProjectionCut::genesis(),
        }
    }

    pub(crate) fn registered_scale(&self) -> &RegisteredScale {
        &self.amount_scale
    }

    pub fn clear(&mut self) {
        self.hwm.clear();
        self.facts.clear();
        self.amount_index.clear();
        self.tariffs.clear();
        self.tariff_inverted.clear();
        self.cut = ProjectionCut::genesis();
    }

    #[must_use]
    pub fn amount_scale(&self) -> &RegisteredScale {
        &self.amount_scale
    }

    #[must_use]
    pub fn cut(&self) -> &ProjectionCut {
        &self.cut
    }

    #[must_use]
    pub fn high_water_marks(&self) -> BTreeMap<String, u64> {
        self.hwm
            .iter()
            .map(|(ctx, (seq, _))| (ctx.clone(), *seq))
            .collect()
    }

    #[must_use]
    pub fn hwm_digests(&self) -> BTreeMap<String, (u64, [u8; 32])> {
        self.hwm.clone()
    }

    /// Apply one committed authoritative batch in strict sequence order.
    pub fn apply_batch(&mut self, batch: &ProjectionBatch) -> Result<(), ProjectionError> {
        let prev_seq = self.hwm.get(&batch.context).map_or(0, |(s, _)| *s);
        if prev_seq.checked_add(1) != Some(batch.seq) {
            return Err(ProjectionError::CutIntegrityViolation {
                detail: format!(
                    "context '{}' expected a successor of seq {}, got {}",
                    batch.context,
                    prev_seq,
                    batch.seq
                ),
            });
        }

        // Validate every event's exact scale before mutating any index (all-or-nothing batch).
        let mut validated_facts = Vec::new();
        let mut validated_tariffs = Vec::new();
        for event in &batch.events {
            match event {
                ProjectionEvent::UpsertFilingFact(row) => {
                    let (_, key) = row.ordered_amount_key(&self.amount_scale)?;
                    validated_facts.push((key, row.clone()));
                }
                ProjectionEvent::UpsertTariffText(row) => {
                    validated_tariffs.push(row.clone());
                }
            }
        }

        for (key, row) in validated_facts {
            self.upsert_fact(key, row);
        }
        for row in validated_tariffs {
            self.upsert_tariff(row);
        }

        self.hwm
            .insert(batch.context.clone(), (batch.seq, batch.batch_digest));
        Ok(())
    }

    fn upsert_fact(&mut self, key: OrderedDecimalKey, row: FilingFactRow) {
        if let Some((old_key, _)) = self.facts.remove(&row.fact_id) {
            self.amount_index.remove(&(old_key, row.fact_id.clone()));
        }
        self.amount_index.insert((key, row.fact_id.clone()));
        self.facts.insert(row.fact_id.clone(), (key, row));
    }

    fn index_tariff(index: &mut BTreeMap<String, BTreeSet<String>>, row: &TariffTextRow) {
        for tok in tokenize_text(&format!("{} {}", row.title, row.body)) {
            index
                .entry(tok)
                .or_default()
                .insert(row.tariff_id.clone());
        }
    }

    fn upsert_tariff(&mut self, row: TariffTextRow) {
        if let Some(old) = self.tariffs.remove(&row.tariff_id) {
            for tok in tokenize_text(&format!("{} {}", old.title, old.body)) {
                if let Some(ids) = self.tariff_inverted.get_mut(&tok) {
                    ids.remove(&row.tariff_id);
                    if ids.is_empty() {
                        self.tariff_inverted.remove(&tok);
                    }
                }
            }
        }
        Self::index_tariff(&mut self.tariff_inverted, &row);
        self.tariffs.insert(row.tariff_id.clone(), row);
    }

    /// Pin the projection to an authoritative whole cut once HWM matches every context head.
    pub fn seal_cut(&mut self, cut: ProjectionCut) -> Result<(), ProjectionError> {
        self.verify_cut(&cut)?;
        self.cut = cut;
        Ok(())
    }

    fn verify_cut(&self, cut: &ProjectionCut) -> Result<(), ProjectionError> {
        for (ctx, &expected_seq) in &cut.context_heads {
            let have = self.hwm.get(ctx).map_or(0, |(s, _)| *s);
            if have != expected_seq {
                return Err(ProjectionError::CutIntegrityViolation {
                    detail: format!(
                        "cannot seal cut '{}': context '{}' hwm {} != cut head {}",
                        cut.anchor_id, ctx, have, expected_seq
                    ),
                });
            }
        }
        for (ctx, &(have, _)) in &self.hwm {
            let expected = cut.context_heads.get(ctx).copied().unwrap_or(0);
            if have != expected {
                return Err(ProjectionError::CutIntegrityViolation {
                    detail: format!(
                        "cannot seal cut '{}': projected context '{}' hwm {} omitted or mismatched in cut ({})",
                        cut.anchor_id, ctx, have, expected
                    ),
                });
            }
        }
        Ok(())
    }

    /// Query filing facts ordered strictly by `(OrderedDecimalKey ASC, fact_id ASC)`.
    pub fn query_filing_facts(
        &self,
        query: &FilingQuery,
    ) -> Result<Vec<FilingFactRow>, ProjectionError> {
        self.query_filing_window(query, None)
    }

    pub(crate) fn query_filing_window(
        &self, query: &FilingQuery, window: Option<(u64, u32)>,
    ) -> Result<Vec<FilingFactRow>, ProjectionError> {
        let mut skip = window.map_or(0, |(offset, _)| offset);
        let min_key = match query.min_amount {
            Some((m, s)) => Some(self.amount_scale.encode_exact(m, s)?.1),
            None => None,
        };
        let max_key = match query.max_amount {
            Some((m, s)) => Some(self.amount_scale.encode_exact(m, s)?.1),
            None => None,
        };

        let mut out = Vec::new();
        for (key, fact_id) in &self.amount_index {
            if let Some(lo) = min_key
                && *key < lo
            {
                continue;
            }
            if let Some(hi) = max_key
                && *key > hi
            {
                break;
            }
            let Some((_, row)) = self.facts.get(fact_id) else {
                continue;
            };
            if let Some(ref fk) = query.form_kind
                && &row.form_kind != fk
            {
                continue;
            }
            if let Some(ref cid) = query.company_id
                && &row.company_id != cid
            {
                continue;
            }
            if let Some(ymin) = query.report_year_min
                && row.report_year < ymin
            {
                continue;
            }
            if let Some(ymax) = query.report_year_max
                && row.report_year > ymax
            {
                continue;
            }
            if skip > 0 {
                skip -= 1;
                continue;
            }
            if window.is_some_and(|(_, limit)| out.len() >= limit as usize) {
                break;
            }
            out.push(row.clone());
        }
        Ok(out)
    }

    /// Exact checked `i128` aggregation over matching filing facts in Rust.
    /// Refuses `MixedUnits` (`FPLINE-REF-101`) if rows carry incompatible `amount_unit`s.
    pub fn aggregate_filing_amounts(
        &self,
        query: &FilingQuery,
    ) -> Result<ExactAggregate, ProjectionError> {
        let rows = self.query_filing_facts(query)?;
        let mut expected_unit: Option<&str> = None;
        let mut scaled = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Some(first) = expected_unit {
                if row.amount_unit != first {
                    return Err(ProjectionError::MixedUnits {
                        first_unit: first.to_owned(),
                        conflicting_unit: row.amount_unit.clone(),
                    });
                }
            } else {
                expected_unit = Some(row.amount_unit.as_str());
            }
            let (m, _) = row.ordered_amount_key(&self.amount_scale)?;
            scaled.push(m);
        }
        Ok(checked_aggregate_i128(&scaled, self.amount_scale.scale)?)
    }

    /// Deterministic conjunctive full-text search over indexed tariff text.
    #[must_use]
    pub fn search_tariffs(&self, query_text: &str) -> Vec<TariffTextRow> {
        let terms = tokenize_text(query_text);
        if terms.is_empty() {
            return self.tariffs.values().cloned().collect();
        }
        let mut candidates: Option<BTreeSet<String>> = None;
        for term in &terms {
            let matching = self
                .tariff_inverted
                .get(term)
                .cloned()
                .unwrap_or_default();
            candidates = Some(match candidates {
                None => matching,
                Some(prev) => prev.intersection(&matching).cloned().collect(),
            });
        }
        candidates
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| self.tariffs.get(&id).cloned())
            .collect()
    }

    /// Compute the canonical portable BLAKE3 digest over the full projected state.
    #[must_use]
    pub fn canonical_digest(&self) -> [u8; 32] {
        let ordered_facts: Vec<(OrderedDecimalKey, &FilingFactRow)> = self
            .amount_index
            .iter()
            .filter_map(|(k, id)| self.facts.get(id).map(|(_, row)| (*k, row)))
            .collect();
        let ordered_tariffs: Vec<&TariffTextRow> = self.tariffs.values().collect();
        compute_canonical_digest(
            &self.amount_scale,
            &self.cut,
            &self.hwm,
            &ordered_facts,
            &ordered_tariffs,
        )
    }

    /// Encode a verified `FMT-PROJ-1` snapshot byte frame and return `(frame_bytes, canonical_digest)`.
    #[must_use]
    pub fn export_verified_snapshot(&self) -> (Vec<u8>, [u8; 32]) {
        let ordered_facts: Vec<(OrderedDecimalKey, &FilingFactRow)> = self
            .amount_index
            .iter()
            .filter_map(|(k, id)| self.facts.get(id).map(|(_, row)| (*k, row)))
            .collect();
        let ordered_tariffs: Vec<&TariffTextRow> = self.tariffs.values().collect();
        encode_verified_snapshot(
            &self.amount_scale,
            &self.cut,
            &self.hwm,
            &ordered_facts,
            &ordered_tariffs,
        )
    }

    /// Bulk-restore a previously verified `DecodedSnapshot` without replaying individual batches.
    pub fn restore_decoded_snapshot(&mut self, decoded: DecodedSnapshot) {
        self.clear();
        for (key, row) in decoded.facts {
            self.amount_index.insert((key, row.fact_id.clone()));
            self.facts.insert(row.fact_id.clone(), (key, row));
        }
        for row in decoded.tariffs {
            for tok in tokenize_text(&format!("{} {}", row.title, row.body)) {
                self.tariff_inverted
                    .entry(tok)
                    .or_default()
                    .insert(row.tariff_id.clone());
            }
            self.tariffs.insert(row.tariff_id.clone(), row);
        }
        self.hwm = decoded.hwm;
        self.cut = decoded.cut;
    }

    /// Encode the sealed cut in the durable FMT-PROJ-1 wire format for local or CAS storage.
    pub fn snapshot_bytes(&self) -> Result<Vec<u8>, ProjectionError> {
        self.encode_snapshot().map(|(frame, _)| frame)
    }

    fn encode_snapshot(&self) -> Result<(Vec<u8>, [u8; 32]), ProjectionError> {
        self.verify_cut(&self.cut)?;
        let digest = self.canonical_digest();
        let mut body = Vec::new();
        body.extend_from_slice(&digest);
        write_str(&mut body, &self.cut.anchor_id)?;
        body.extend_from_slice(&self.cut.anchor_digest);
        write_count(&mut body, self.hwm.len())?;
        for (ctx, (seq, bd)) in &self.hwm {
            write_str(&mut body, ctx)?;
            body.extend_from_slice(&seq.to_le_bytes());
            body.extend_from_slice(bd);
        }
        write_count(&mut body, self.facts.len())?;
        for (key, id) in &self.amount_index {
            if let Some((_, row)) = self.facts.get(id) {
                body.extend_from_slice(key.as_bytes());
                write_str(&mut body, &row.fact_id)?;
                write_str(&mut body, &row.context)?;
                body.extend_from_slice(&row.seq.to_le_bytes());
                write_str(&mut body, &row.company_id)?;
                write_str(&mut body, &row.form_kind)?;
                body.extend_from_slice(&row.report_year.to_le_bytes());
                write_str(&mut body, &row.schedule)?;
                write_str(&mut body, &row.line_code)?;
                write_str(&mut body, &row.account)?;
                body.extend_from_slice(&row.amount_mantissa.to_le_bytes());
                body.push(row.amount_scale);
                write_str(&mut body, &row.amount_unit)?;
                body.extend_from_slice(&row.source_cas_digest);
                body.extend_from_slice(&row.effective_utc_ns.to_le_bytes());
                body.extend_from_slice(&row.decision_utc_ns.to_le_bytes());
            }
        }
        write_count(&mut body, self.tariffs.len())?;
        for row in self.tariffs.values() {
            write_str(&mut body, &row.tariff_id)?;
            write_str(&mut body, &row.context)?;
            body.extend_from_slice(&row.seq.to_le_bytes());
            write_str(&mut body, &row.pipeline_id)?;
            write_str(&mut body, &row.section_id)?;
            write_str(&mut body, &row.title)?;
            write_str(&mut body, &row.body)?;
            body.extend_from_slice(&row.effective_utc_ns.to_le_bytes());
            body.extend_from_slice(&row.source_cas_digest);
        }

        let mut frame = Vec::with_capacity(16 + body.len() + 36);
        frame.extend_from_slice(MAGIC);
        frame.extend_from_slice(&KIND_PROJ_SEG.to_le_bytes());
        frame.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        frame.extend_from_slice(&(body.len() as u64).to_le_bytes());
        frame.extend_from_slice(&body);
        let crc = crc32c_portable(&frame);
        frame.extend_from_slice(&crc.to_le_bytes());
        let mut h = Hasher::new();
        h.update(&frame);
        let frame_hash = *h.finalize().as_bytes();
        frame.extend_from_slice(&frame_hash);

        Ok((frame, digest))
    }

    /// Atomically publish a sealed FMT-PROJ-1 snapshot and return its projection state digest.
    pub fn persist_snapshot(&self, dir: &Path) -> Result<[u8; 32], ProjectionError> {
        let (frame, digest) = self.encode_snapshot()?;
        let full_hash = fpline_core::hash::hash(&frame);
        let mut fs = OsDurableFs::default();
        publish_durable_with_fs(
            &mut fs,
            dir,
            "projection.seg",
            &frame,
            IntegrityCheck::Blake3(full_hash),
            DurabilityClass::Checkpoint,
            false,
        )
        .map_err(|e| ProjectionError::Backend {
            detail: e.to_string(),
        })?;
        Ok(digest)
    }
}

fn write_count(buf: &mut Vec<u8>, len: usize) -> Result<(), ProjectionError> {
    let len = u32::try_from(len).map_err(|_| ProjectionError::CutIntegrityViolation {
        detail: "snapshot field exceeds the FMT-PROJ-1 length limit".into(),
    })?;
    buf.extend_from_slice(&len.to_le_bytes());
    Ok(())
}

fn write_str(buf: &mut Vec<u8>, s: &str) -> Result<(), ProjectionError> {
    write_count(buf, s.len())?;
    buf.extend_from_slice(s.as_bytes());
    Ok(())
}
