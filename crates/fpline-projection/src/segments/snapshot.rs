//! Read the original FMT-PROJ-1 writer's 16-byte header, body, CRC32C and BLAKE3 trailer.

use super::{FORMAT_VERSION, KIND_PROJ_SEG, MAGIC, SegmentsEngine};
use crate::model::{EpisodeLeaderboardRow, MeasVintageRow, PeriodCloseRow};
use crate::snapshot::FORMAT_VERSION_M1;
use crate::{FilingFactRow, ProjectionCut, ProjectionError, RegisteredScale, TariffTextRow};
use fpline_core::hash::hash;
use fpline_runtime::storage::crc32c_portable;

fn invalid(reason: &'static str) -> ProjectionError {
    ProjectionError::CutIntegrityViolation {
        detail: format!("invalid FMT-PROJ-1 snapshot: {reason}"),
    }
}

/// All lengths and counts consume the supplied slice. A wire count never sizes an allocation.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], ProjectionError> {
        let (bytes, rest) = self.0.split_at_checked(count).ok_or_else(|| invalid("truncated field"))?;
        self.0 = rest;
        Ok(bytes)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ProjectionError> {
        self.take(N)?.try_into().map_err(|_| invalid("truncated field"))
    }

    fn u32(&mut self) -> Result<u32, ProjectionError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn string(&mut self) -> Result<String, ProjectionError> {
        let len = self.u32()? as usize;
        let text = std::str::from_utf8(self.take(len)?).map_err(|_| invalid("invalid UTF-8"))?;
        Ok(text.to_owned())
    }

    fn fact(&mut self) -> Result<FilingFactRow, ProjectionError> {
        Ok(FilingFactRow {
            fact_id: self.string()?,
            context: self.string()?,
            seq: u64::from_le_bytes(self.array()?),
            company_id: self.string()?,
            form_kind: self.string()?,
            report_year: self.u32()?,
            schedule: self.string()?,
            line_code: self.string()?,
            account: self.string()?,
            amount_mantissa: i128::from_le_bytes(self.array()?),
            amount_scale: u8::from_le_bytes(self.array()?),
            amount_unit: self.string()?,
            source_cas_digest: self.array()?,
            effective_utc_ns: i64::from_le_bytes(self.array()?),
            decision_utc_ns: i64::from_le_bytes(self.array()?),
        })
    }

    fn tariff(&mut self) -> Result<TariffTextRow, ProjectionError> {
        Ok(TariffTextRow {
            tariff_id: self.string()?,
            context: self.string()?,
            seq: u64::from_le_bytes(self.array()?),
            pipeline_id: self.string()?,
            section_id: self.string()?,
            title: self.string()?,
            body: self.string()?,
            effective_utc_ns: i64::from_le_bytes(self.array()?),
            source_cas_digest: self.array()?,
        })
    }

    fn meas(&mut self) -> Result<MeasVintageRow, ProjectionError> {
        let claim_id = self.string()?;
        let context = self.string()?;
        let seq = u64::from_le_bytes(self.array()?);
        let point_id = self.string()?;
        let gas_day = self.string()?;
        let vintage = self.u32()?;
        let superseded_by = match self.array::<1>()?[0] {
            0 => None,
            1 => Some(self.u32()?),
            _ => return Err(invalid("invalid meas superseded_by tag")),
        };
        Ok(MeasVintageRow {
            claim_id,
            context,
            seq,
            point_id,
            gas_day,
            vintage,
            superseded_by,
            qty_mantissa: i128::from_le_bytes(self.array()?),
            qty_scale: self.array::<1>()?[0],
            qty_unit: self.string()?,
            qty_basis: self.string()?,
            source_cas_digest: self.array()?,
            record_digest: self.array()?,
        })
    }

    fn period_close(&mut self) -> Result<PeriodCloseRow, ProjectionError> {
        Ok(PeriodCloseRow {
            close_id: self.string()?,
            context: self.string()?,
            seq: u64::from_le_bytes(self.array()?),
            period: self.string()?,
            close_policy_id: self.string()?,
            vintage: self.u32()?,
            physical_status: self.string()?,
            evidence_status: self.string()?,
            title_status: self.string()?,
            tracker_status: self.string()?,
            settlement_status: self.string()?,
            imbalance_mantissa: i128::from_le_bytes(self.array()?),
            imbalance_scale: self.array::<1>()?[0],
            imbalance_unit: self.string()?,
            source_cas_digest: self.array()?,
        })
    }

    fn episode(&mut self) -> Result<EpisodeLeaderboardRow, ProjectionError> {
        let episode_id = self.string()?;
        let context = self.string()?;
        let seq = u64::from_le_bytes(self.array()?);
        let campaign_id = self.string()?;
        let episode_bundle_root = self.array()?;
        let campaign_manifest_digest = self.array()?;
        let scorer_receipt_id = self.string()?;
        let scorer_receipt_digest = self.array()?;
        let seed_commitment = self.array()?;
        let score_mantissa = i128::from_le_bytes(self.array()?);
        let score_scale = self.array::<1>()?[0];
        let score_unit = self.string()?;
        let aborted_reason = match self.array::<1>()?[0] {
            0 => None,
            1 => Some(self.string()?),
            _ => return Err(invalid("invalid episode aborted_reason tag")),
        };
        Ok(EpisodeLeaderboardRow {
            episode_id,
            context,
            seq,
            campaign_id,
            episode_bundle_root,
            campaign_manifest_digest,
            scorer_receipt_id,
            scorer_receipt_digest,
            seed_commitment,
            score_mantissa,
            score_scale,
            score_unit,
            aborted_reason,
        })
    }
}

fn body(frame: &[u8]) -> Result<(Reader<'_>, u16), ProjectionError> {
    let mut input = Reader(frame);
    if &input.array::<4>()? != MAGIC || u16::from_le_bytes(input.array()?) != KIND_PROJ_SEG {
        return Err(invalid("unknown magic, kind or version"));
    }
    let version = u16::from_le_bytes(input.array()?);
    if version != FORMAT_VERSION && version != FORMAT_VERSION_M1 {
        return Err(invalid("unknown magic, kind or version"));
    }
    let count = usize::try_from(u64::from_le_bytes(input.array()?))
        .map_err(|_| invalid("body length exceeds address space"))?;
    let body = input.take(count)?;
    let checksum = u32::from_le_bytes(input.array()?);
    let digest: [u8; 32] = input.array()?;
    if !input.0.is_empty() {
        return Err(invalid("trailing frame bytes"));
    }
    // Exact consumption above proves these prefix lengths.
    if crc32c_portable(&frame[..frame.len() - 36]) != checksum
        || hash(&frame[..frame.len() - 32]).as_bytes() != &digest
    {
        return Err(invalid("checksum or frame digest mismatch"));
    }
    Ok((Reader(body), version))
}

impl SegmentsEngine {
    /// Restore a snapshot from its original wire format. The caller supplies the
    /// cut and projection root from its trusted checkpoint, independently of the bytes.
    pub fn from_snapshot(
        scale: RegisteredScale,
        frame: &[u8],
        expected_cut: &ProjectionCut,
        expected_root: [u8; 32],
    ) -> Result<Self, ProjectionError> {
        let (mut input, version) = body(frame)?;
        if input.array::<32>()? != expected_root
            || input.string()? != expected_cut.anchor_id
            || input.array::<32>()? != expected_cut.anchor_digest
        {
            return Err(invalid("checkpoint cut or state root mismatch"));
        }
        let mut engine = Self::new(scale);
        for _ in 0..input.u32()? {
            let context = input.string()?;
            let seq = u64::from_le_bytes(input.array()?);
            if seq == 0
                || expected_cut.context_heads.get(&context) != Some(&seq)
                || engine.hwm.last_key_value().is_some_and(|(last, _)| last >= &context)
            {
                return Err(invalid("unexpected or unordered context head"));
            }
            engine.hwm.insert(context, (seq, input.array()?));
        }
        engine.seal_cut(expected_cut.clone())?;
        for _ in 0..input.u32()? {
            let stored_key: [u8; 16] = input.array()?;
            let row = input.fact()?;
            let (_, key) = row.ordered_amount_key(&engine.amount_scale)?;
            if key.as_bytes() != &stored_key
                || engine.facts.contains_key(&row.fact_id)
                || engine.amount_index.last().is_some_and(|(last_key, last_id)| {
                    (last_key, last_id) >= (&key, &row.fact_id)
                })
            {
                return Err(invalid("incorrect decimal key, duplicate or unordered fact"));
            }
            engine.upsert_fact(key, row);
        }
        for _ in 0..input.u32()? {
            let row = input.tariff()?;
            if engine.tariffs.last_key_value().is_some_and(|(last, _)| last >= &row.tariff_id) {
                return Err(invalid("duplicate or unordered tariff"));
            }
            engine.tariffs.insert(row.tariff_id.clone(), row);
        }
        if version == FORMAT_VERSION_M1 {
            for _ in 0..input.u32()? {
                let stored_key: [u8; 16] = input.array()?;
                let row = input.meas()?;
                let (_, key) = row.ordered_qty_key(&engine.amount_scale)?;
                if key.as_bytes() != &stored_key
                    || engine.meas_vintages.contains_key(&row.claim_id)
                    || engine.meas_qty_index.last().is_some_and(|(lk, lid)| (lk, lid) >= (&key, &row.claim_id))
                {
                    return Err(invalid("incorrect decimal key, duplicate or unordered meas vintage"));
                }
                engine.meas_qty_index.insert((key, row.claim_id.clone()));
                engine.meas_vintages.insert(row.claim_id.clone(), (key, row));
            }
            for _ in 0..input.u32()? {
                let row = input.period_close()?;
                if engine.period_closes.last_key_value().is_some_and(|(last, _)| last >= &row.close_id) {
                    return Err(invalid("duplicate or unordered period close"));
                }
                engine.period_closes.insert(row.close_id.clone(), row);
            }
            for _ in 0..input.u32()? {
                let stored_key: [u8; 16] = input.array()?;
                let row = input.episode()?;
                let (_, key) = row.ordered_score_key(&engine.amount_scale)?;
                if key.as_bytes() != &stored_key
                    || engine.episodes.contains_key(&row.episode_id)
                    || engine.episode_score_index.last().is_some_and(|(lk, lid)| (lk, lid) >= (&key, &row.episode_id))
                {
                    return Err(invalid("incorrect decimal key, duplicate or unordered episode"));
                }
                engine.episode_score_index.insert((key, row.episode_id.clone()));
                engine.episodes.insert(row.episode_id.clone(), (key, row));
            }
        }
        if !input.0.is_empty() {
            return Err(invalid("trailing body bytes"));
        }
        let actual = engine.canonical_digest();
        if actual != expected_root {
            return Err(ProjectionError::DriftDetected { expected: expected_root, actual });
        }
        // Only a verified data set may amplify tariff terms into postings.
        for row in engine.tariffs.values() {
            Self::index_tariff(&mut engine.tariff_inverted, row);
        }
        Ok(engine)
    }
}
