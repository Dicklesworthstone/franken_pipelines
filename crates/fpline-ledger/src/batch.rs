//! FMT-LEDGER-1 batches, FMT-SEG-1 segments (v1/v2 N & N-1), MMR peak list,
//! and M0 context identifiers (BD-023, BD-026).

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest, Hasher};
use fpline_formats::CodecError;
use fpline_formats::frame::{self, VersionPolicy};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::fmt;

/// FPLN frame kind for FMT-SEG-1 batch records.
pub const FMT_SEG_RECORD_KIND: u16 = 0x4C44;
/// FPLN frame kind for FMT-SEG-1 MMR footers.
pub const FMT_SEG_FOOTER_KIND: u16 = 0x4C46;
/// Current live segment version N = 2; live readers accept N (2) and N-1 (1).
pub const SEG_VERSION_POLICY: VersionPolicy = match VersionPolicy::new(1, 2) {
    Ok(p) => p,
    Err(_) => panic!("valid version policy"),
};
pub const MAX_BATCH_BYTES: usize = 16 * 1024 * 1024;

/// Authoritative Trench contexts (§39.2, BD-026, BD-097, BD-110).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ContextId {
    CellSrc,
    CellFil,
    CellReg,
    CellScr,
    CellFcst,
    CellPost,
    CellQuar,
    CellDec,
    CellGate,
    CellAud,
    CellMeas,
    CellEp,
}

impl ContextId {
    pub const M0_CONTEXTS: [Self; 8] = [
        Self::CellSrc,
        Self::CellFil,
        Self::CellReg,
        Self::CellScr,
        Self::CellFcst,
        Self::CellPost,
        Self::CellQuar,
        Self::CellDec,
    ];

    pub const M1_CONTEXTS: [Self; 3] = [Self::CellMeas, Self::CellEp, Self::CellAud];

    pub const ALL_KNOWN: [Self; 12] = [
        Self::CellSrc,
        Self::CellFil,
        Self::CellReg,
        Self::CellScr,
        Self::CellFcst,
        Self::CellPost,
        Self::CellQuar,
        Self::CellDec,
        Self::CellGate,
        Self::CellAud,
        Self::CellMeas,
        Self::CellEp,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CellSrc => "CELL-SRC",
            Self::CellFil => "CELL-FIL",
            Self::CellReg => "CELL-REG",
            Self::CellScr => "CELL-SCR",
            Self::CellFcst => "CELL-FCST",
            Self::CellPost => "CELL-POST",
            Self::CellQuar => "CELL-QUAR",
            Self::CellDec => "CELL-DEC",
            Self::CellGate => "CELL-GATE",
            Self::CellAud => "CELL-AUD",
            Self::CellMeas => "CELL-MEAS",
            Self::CellEp => "CELL-EP",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "CELL-SRC" => Some(Self::CellSrc),
            "CELL-FIL" => Some(Self::CellFil),
            "CELL-REG" => Some(Self::CellReg),
            "CELL-SCR" => Some(Self::CellScr),
            "CELL-FCST" => Some(Self::CellFcst),
            "CELL-POST" => Some(Self::CellPost),
            "CELL-QUAR" => Some(Self::CellQuar),
            "CELL-DEC" => Some(Self::CellDec),
            "CELL-GATE" => Some(Self::CellGate),
            "CELL-AUD" => Some(Self::CellAud),
            "CELL-MEAS" => Some(Self::CellMeas),
            "CELL-EP" => Some(Self::CellEp),
            _ => None,
        }
    }

    /// Contexts shared across confidentiality lanes render an opaque per-lane commitment
    /// in served anchors instead of revealing clear sequence numbers (ADR-LEAD-08).
    pub const fn is_lane_shared(self) -> bool {
        matches!(self, Self::CellQuar | Self::CellAud)
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::CellSrc => 1,
            Self::CellFil => 2,
            Self::CellReg => 3,
            Self::CellScr => 4,
            Self::CellFcst => 5,
            Self::CellPost => 6,
            Self::CellQuar => 7,
            Self::CellDec => 8,
            Self::CellGate => 9,
            Self::CellAud => 10,
            Self::CellMeas => 11,
            Self::CellEp => 12,
        }
    }

    pub const fn from_code(c: u8) -> Option<Self> {
        match c {
            1 => Some(Self::CellSrc),
            2 => Some(Self::CellFil),
            3 => Some(Self::CellReg),
            4 => Some(Self::CellScr),
            5 => Some(Self::CellFcst),
            6 => Some(Self::CellPost),
            7 => Some(Self::CellQuar),
            8 => Some(Self::CellDec),
            9 => Some(Self::CellGate),
            10 => Some(Self::CellAud),
            11 => Some(Self::CellMeas),
            12 => Some(Self::CellEp),
            _ => None,
        }
    }
}

impl fmt::Display for ContextId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl ClassifiedOutput for ContextId {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Cross-context or single-context causal reference `(context, seq, digest)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ContextRef {
    pub context: ContextId,
    pub seq: u64,
    pub digest: Digest,
}

impl ClassifiedOutput for ContextRef {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Optimistic concurrency witness asserting the state a batch was computed against.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct HeadWitness {
    pub context: ContextId,
    pub subject: String,
    pub expected_seq: u64,
    pub expected_digest: Digest,
}

impl ClassifiedOutput for HeadWitness {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Typed delta payload stored inside a `LedgerBatch` in canonical key order.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct DeltaRecord {
    pub subject: String,
    pub kind: String,
    /// Optional lane label for lane-scoped filtering (BD-026, INV-SUB-32).
    pub lane: String,
    /// Optional CAS object digest referenced by this delta.
    pub cas_root: Option<Digest>,
    /// Optional cross-context causal references checked on anchor publication.
    pub refs: Vec<ContextRef>,
    /// Canonical domain payload bytes.
    pub payload: Vec<u8>,
}

impl ClassifiedOutput for DeltaRecord {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Authoritative FMT-LEDGER-1 batch record (§39.3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LedgerBatch {
    pub batch_id: String,
    pub context: ContextId,
    /// Reserved for future multi-cell Bedrock sync (always 0 in M0, D-29).
    pub cell: u32,
    /// Reserved writer epoch (always 0 in M0, D-29).
    pub epoch: u64,
    /// Dense monotonically increasing 1-based sequence number per context.
    pub seq: u64,
    /// BLAKE3 digest of previous batch's canonical bytes (`[0; 32]` at seq 1).
    pub prev_hash: Digest,
    pub durability: DurabilityClass,
    pub deltas: Vec<DeltaRecord>,
    pub witnesses: Vec<HeadWitness>,
    pub producer: String,
    pub code_rev: String,
    pub stack_lock_digest: Digest,
    /// Journaled time evidence from BD-016 (`fpline-time`).
    pub record_time: TimeEvidence,
    /// Optional cross-context combiner transaction id.
    pub combiner_tx_id: Option<String>,
}

impl LedgerBatch {
    /// Canonical deterministic bytes for hashing and FMT-SEG-1 v2 storage.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        self.encode_body_version(2)
    }

    pub fn digest(&self) -> Digest {
        hash::hash(&self.canonical_bytes())
    }

    /// Encode batch body at version `1` (N-1, omits `combiner_tx_id`) or `2` (N, full).
    pub fn encode_body_version(&self, version: u16) -> Vec<u8> {
        let mut out = Vec::new();
        write_str(&mut out, &self.batch_id);
        out.push(self.context.code());
        out.extend_from_slice(&self.cell.to_le_bytes());
        out.extend_from_slice(&self.epoch.to_le_bytes());
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(self.prev_hash.as_bytes());
        out.push(match self.durability {
            DurabilityClass::Durable => 1,
            DurabilityClass::Checkpoint => 2,
            DurabilityClass::Episodic => 3,
        });
        // Canonical order for deltas and witnesses.
        let mut deltas = self.deltas.clone();
        deltas.sort();
        out.extend_from_slice(&(deltas.len() as u32).to_le_bytes());
        for d in &deltas {
            write_str(&mut out, &d.subject);
            write_str(&mut out, &d.kind);
            write_str(&mut out, &d.lane);
            match d.cas_root {
                None => out.push(0),
                Some(r) => {
                    out.push(1);
                    out.extend_from_slice(r.as_bytes());
                }
            }
            let mut refs = d.refs.clone();
            refs.sort();
            out.extend_from_slice(&(refs.len() as u32).to_le_bytes());
            for r in &refs {
                out.push(r.context.code());
                out.extend_from_slice(&r.seq.to_le_bytes());
                out.extend_from_slice(r.digest.as_bytes());
            }
            out.extend_from_slice(&(d.payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&d.payload);
        }

        let mut witnesses = self.witnesses.clone();
        witnesses.sort();
        out.extend_from_slice(&(witnesses.len() as u32).to_le_bytes());
        for w in &witnesses {
            out.push(w.context.code());
            write_str(&mut out, &w.subject);
            out.extend_from_slice(&w.expected_seq.to_le_bytes());
            out.extend_from_slice(w.expected_digest.as_bytes());
        }

        write_str(&mut out, &self.producer);
        write_str(&mut out, &self.code_rev);
        out.extend_from_slice(self.stack_lock_digest.as_bytes());

        // TimeEvidence
        out.push(encode_time_source(self.record_time.source()));
        out.extend_from_slice(&self.record_time.observed_at().unix_seconds().to_le_bytes());
        out.extend_from_slice(&self.record_time.offset_bound().to_le_bytes());

        if version >= 2 {
            match &self.combiner_tx_id {
                None => out.push(0),
                Some(tx) => {
                    out.push(1);
                    write_str(&mut out, tx);
                }
            }
        }
        out
    }

    pub fn encode_frame(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        SEG_VERSION_POLICY.check(version)?;
        let body = self.encode_body_version(version);
        frame::encode(FMT_SEG_RECORD_KIND, version, &body, MAX_BATCH_BYTES)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<(Self, u16), CodecError> {
        let f = frame::decode(bytes, FMT_SEG_RECORD_KIND, SEG_VERSION_POLICY, MAX_BATCH_BYTES)?;
        let batch = Self::decode_body_version(f.body, f.version)?;
        Ok((batch, f.version))
    }

    pub fn decode_body_version(body: &[u8], version: u16) -> Result<Self, CodecError> {
        let mut cursor = 0usize;
        let batch_id = read_str(body, &mut cursor)?;
        let context = ContextId::from_code(read_u8(body, &mut cursor)?)
            .ok_or(CodecError::InvalidField("context"))?;
        let cell = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?);
        let epoch = u64::from_le_bytes(read_array::<8>(body, &mut cursor)?);
        let seq = u64::from_le_bytes(read_array::<8>(body, &mut cursor)?);
        let prev_hash = Digest::from_bytes(read_array::<32>(body, &mut cursor)?);
        let durability = match read_u8(body, &mut cursor)? {
            1 => DurabilityClass::Durable,
            2 => DurabilityClass::Checkpoint,
            3 => DurabilityClass::Episodic,
            _ => return Err(CodecError::InvalidField("durability")),
        };

        let delta_count = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?) as usize;
        let max_possible_deltas = body.len().saturating_sub(cursor) / 16;
        if delta_count > max_possible_deltas {
            return Err(CodecError::Truncated {
                needed: cursor.saturating_add(delta_count.saturating_mul(16)),
                available: body.len(),
            });
        }
        let mut deltas = Vec::with_capacity(delta_count);
        for _ in 0..delta_count {
            let subject = read_str(body, &mut cursor)?;
            let kind = read_str(body, &mut cursor)?;
            let lane = read_str(body, &mut cursor)?;
            let cas_root = match read_u8(body, &mut cursor)? {
                0 => None,
                1 => Some(Digest::from_bytes(read_array::<32>(body, &mut cursor)?)),
                _ => return Err(CodecError::InvalidField("cas_root")),
            };
            let ref_count = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?) as usize;
            let max_possible_refs = body.len().saturating_sub(cursor) / 41;
            if ref_count > max_possible_refs {
                return Err(CodecError::Truncated {
                    needed: cursor.saturating_add(ref_count.saturating_mul(41)),
                    available: body.len(),
                });
            }
            let mut refs = Vec::with_capacity(ref_count);
            for _ in 0..ref_count {
                let rctx = ContextId::from_code(read_u8(body, &mut cursor)?)
                    .ok_or(CodecError::InvalidField("ref.context"))?;
                let rseq = u64::from_le_bytes(read_array::<8>(body, &mut cursor)?);
                let rdig = Digest::from_bytes(read_array::<32>(body, &mut cursor)?);
                refs.push(ContextRef {
                    context: rctx,
                    seq: rseq,
                    digest: rdig,
                });
            }
            let plen = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?) as usize;
            let end = cursor.saturating_add(plen);
            if end > body.len() {
                return Err(CodecError::Truncated {
                    needed: end,
                    available: body.len(),
                });
            }
            let payload = body[cursor..end].to_vec();
            cursor = end;
            deltas.push(DeltaRecord {
                subject,
                kind,
                lane,
                cas_root,
                refs,
                payload,
            });
        }

        let witness_count = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?) as usize;
        let max_possible_witnesses = body.len().saturating_sub(cursor) / 45;
        if witness_count > max_possible_witnesses {
            return Err(CodecError::Truncated {
                needed: cursor.saturating_add(witness_count.saturating_mul(45)),
                available: body.len(),
            });
        }
        let mut witnesses = Vec::with_capacity(witness_count);
        for _ in 0..witness_count {
            let wctx = ContextId::from_code(read_u8(body, &mut cursor)?)
                .ok_or(CodecError::InvalidField("witness.context"))?;
            let subject = read_str(body, &mut cursor)?;
            let expected_seq = u64::from_le_bytes(read_array::<8>(body, &mut cursor)?);
            let expected_digest = Digest::from_bytes(read_array::<32>(body, &mut cursor)?);
            witnesses.push(HeadWitness {
                context: wctx,
                subject,
                expected_seq,
                expected_digest,
            });
        }

        let producer = read_str(body, &mut cursor)?;
        let code_rev = read_str(body, &mut cursor)?;
        let stack_lock_digest = Digest::from_bytes(read_array::<32>(body, &mut cursor)?);

        let ts_src = decode_time_source(read_u8(body, &mut cursor)?)
            .ok_or(CodecError::InvalidField("record_time.source"))?;
        let unix_secs = i64::from_le_bytes(read_array::<8>(body, &mut cursor)?);
        let offset_bound = u64::from_le_bytes(read_array::<8>(body, &mut cursor)?);
        let record_time = TimeEvidence::new(
            ts_src,
            Instant::from_unix_seconds(unix_secs),
            Some(offset_bound),
        )
        .map_err(|_| CodecError::InvalidField("record_time"))?;

        let combiner_tx_id = if version >= 2 {
            match read_u8(body, &mut cursor)? {
                0 => None,
                1 => Some(read_str(body, &mut cursor)?),
                _ => return Err(CodecError::InvalidField("combiner_tx_id")),
            }
        } else {
            None
        };

        if cursor != body.len() {
            return Err(CodecError::TrailingBytes);
        }

        Ok(Self {
            batch_id,
            context,
            cell,
            epoch,
            seq,
            prev_hash,
            durability,
            deltas,
            witnesses,
            producer,
            code_rev,
            stack_lock_digest,
            record_time,
            combiner_tx_id,
        })
    }
}

impl ClassifiedOutput for LedgerBatch {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Merkle Mountain Range (MMR) peak accumulator for FMT-SEG-1 footers.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MmrAccumulator {
    /// Peaks indexed by height `(height, digest)` in descending height order.
    peaks: Vec<(u8, Digest)>,
    leaf_count: u64,
}

impl MmrAccumulator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, leaf_digest: Digest) {
        let mut node = leaf_digest;
        let mut height = 0u8;
        while let Some(&(top_h, top_d)) = self.peaks.last() {
            if top_h != height {
                break;
            }
            self.peaks.pop();
            let mut h = Hasher::new();
            h.update(b"fpline.mmr.v1.node\0");
            h.update(&[height + 1]);
            h.update(top_d.as_bytes());
            h.update(node.as_bytes());
            node = h.finalize();
            height = height.saturating_add(1);
        }
        self.peaks.push((height, node));
        self.leaf_count += 1;
    }

    pub fn peaks(&self) -> Vec<Digest> {
        self.peaks.iter().map(|(_, d)| *d).collect()
    }

    pub fn bag_peaks(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.mmr.v1.bag\0");
        h.update(&self.leaf_count.to_le_bytes());
        for &(height, d) in &self.peaks {
            h.update(&[height]);
            h.update(d.as_bytes());
        }
        h.finalize()
    }

    pub const fn leaf_count(&self) -> u64 {
        self.leaf_count
    }
}

impl ClassifiedOutput for MmrAccumulator {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// FMT-SEG-1 segment footer holding sequence bounds and MMR peaks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SegmentFooter {
    pub context: ContextId,
    pub first_seq: u64,
    pub last_seq: u64,
    pub head_digest: Digest,
    pub mmr_peaks: Vec<Digest>,
}

impl SegmentFooter {
    pub fn encode_frame(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        SEG_VERSION_POLICY.check(version)?;
        let mut body = Vec::new();
        body.push(self.context.code());
        body.extend_from_slice(&self.first_seq.to_le_bytes());
        body.extend_from_slice(&self.last_seq.to_le_bytes());
        body.extend_from_slice(self.head_digest.as_bytes());
        body.extend_from_slice(&(self.mmr_peaks.len() as u32).to_le_bytes());
        for p in &self.mmr_peaks {
            body.extend_from_slice(p.as_bytes());
        }
        frame::encode(FMT_SEG_FOOTER_KIND, version, &body, MAX_BATCH_BYTES)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<Self, CodecError> {
        Self::decode_frame_with_version(bytes).map(|(footer, _)| footer)
    }

    pub(crate) fn decode_frame_with_version(bytes: &[u8]) -> Result<(Self, u16), CodecError> {
        let f = frame::decode(bytes, FMT_SEG_FOOTER_KIND, SEG_VERSION_POLICY, MAX_BATCH_BYTES)?;
        let mut cursor = 0usize;
        let context = ContextId::from_code(read_u8(f.body, &mut cursor)?)
            .ok_or(CodecError::InvalidField("footer.context"))?;
        let first_seq = u64::from_le_bytes(read_array::<8>(f.body, &mut cursor)?);
        let last_seq = u64::from_le_bytes(read_array::<8>(f.body, &mut cursor)?);
        let head_digest = Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?);
        let peak_count = u32::from_le_bytes(read_array::<4>(f.body, &mut cursor)?) as usize;
        let remaining = f.body.len().saturating_sub(cursor);
        let needed_peak_bytes = peak_count.saturating_mul(32);
        if peak_count > 64 {
            return Err(CodecError::InvalidField("footer.peak_count"));
        }
        if needed_peak_bytes > remaining {
            return Err(CodecError::Truncated {
                needed: cursor.saturating_add(needed_peak_bytes),
                available: f.body.len(),
            });
        }
        let mut mmr_peaks = Vec::with_capacity(peak_count);
        for _ in 0..peak_count {
            mmr_peaks.push(Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?));
        }
        if cursor != f.body.len() {
            return Err(CodecError::TrailingBytes);
        }
        Ok((Self {
            context,
            first_seq,
            last_seq,
            head_digest,
            mmr_peaks,
        }, f.version))
    }
}

impl ClassifiedOutput for SegmentFooter {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Encode a complete FMT-SEG-1 segment file (`[len:u32, batch_frame]... [len:u32, footer_frame]`).
pub fn encode_segment(
    context: ContextId,
    batches: &[LedgerBatch],
    version: u16,
) -> Result<(Vec<u8>, SegmentFooter), CodecError> {
    SEG_VERSION_POLICY.check(version)?;
    let mut out = Vec::new();
    let mut mmr = MmrAccumulator::new();
    let mut first_seq = 0u64;
    let mut last_seq = 0u64;
    let mut head_digest = Digest::from_bytes([0u8; 32]);
    for (idx, b) in batches.iter().enumerate() {
        if idx == 0 {
            first_seq = b.seq;
        }
        last_seq = b.seq;
        head_digest = b.digest();
        mmr.push(head_digest);
        let framed = b.encode_frame(version)?;
        out.extend_from_slice(&(framed.len() as u32).to_le_bytes());
        out.extend_from_slice(&framed);
    }
    let footer = SegmentFooter {
        context,
        first_seq,
        last_seq,
        head_digest,
        mmr_peaks: mmr.peaks(),
    };
    let footer_frame = footer.encode_frame(version)?;
    out.extend_from_slice(&(footer_frame.len() as u32).to_le_bytes());
    out.extend_from_slice(&footer_frame);
    Ok((out, footer))
}

fn encode_time_source(s: TimeSource) -> u8 {
    match s {
        TimeSource::Gnss => 1,
        TimeSource::Ntp => 2,
        TimeSource::DeviceRtc => 3,
        TimeSource::Filing => 4,
        TimeSource::Manual => 5,
    }
}

fn decode_time_source(v: u8) -> Option<TimeSource> {
    match v {
        1 => Some(TimeSource::Gnss),
        2 => Some(TimeSource::Ntp),
        3 => Some(TimeSource::DeviceRtc),
        4 => Some(TimeSource::Filing),
        5 => Some(TimeSource::Manual),
        _ => None,
    }
}

fn read_u8(buf: &[u8], cursor: &mut usize) -> Result<u8, CodecError> {
    let Some(&b) = buf.get(*cursor) else {
        return Err(CodecError::Truncated {
            needed: *cursor + 1,
            available: buf.len(),
        });
    };
    *cursor += 1;
    Ok(b)
}

fn read_array<const N: usize>(buf: &[u8], cursor: &mut usize) -> Result<[u8; N], CodecError> {
    let end = cursor.saturating_add(N);
    if end > buf.len() {
        return Err(CodecError::Truncated {
            needed: end,
            available: buf.len(),
        });
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&buf[*cursor..end]);
    *cursor = end;
    Ok(out)
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn read_str(buf: &[u8], cursor: &mut usize) -> Result<String, CodecError> {
    let len = u32::from_le_bytes(read_array::<4>(buf, cursor)?) as usize;
    let end = cursor.saturating_add(len);
    if end > buf.len() {
        return Err(CodecError::Truncated {
            needed: end,
            available: buf.len(),
        });
    }
    let s = std::str::from_utf8(&buf[*cursor..end])
        .map_err(|_| CodecError::InvalidUtf8)?
        .to_owned();
    *cursor = end;
    Ok(s)
}
