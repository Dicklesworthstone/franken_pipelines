//! Read the original FMT-PROJ-1 writer's 16-byte header, body, CRC32C and BLAKE3 trailer.

use super::{FORMAT_VERSION, KIND_PROJ_SEG, MAGIC, SegmentsEngine};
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
}

fn body(frame: &[u8]) -> Result<Reader<'_>, ProjectionError> {
    let mut input = Reader(frame);
    if &input.array::<4>()? != MAGIC
        || u16::from_le_bytes(input.array()?) != KIND_PROJ_SEG
        || u16::from_le_bytes(input.array()?) != FORMAT_VERSION
    {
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
    Ok(Reader(body))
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
        let mut input = body(frame)?;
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
