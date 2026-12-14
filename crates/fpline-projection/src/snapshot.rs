//! Disposable, cut-verified `FMT-PROJ-1` projection warm-start checkpoints (`BD-955`, `SLO-SUB-08`).
//!
//! Projections are strictly disposable derived views (`INV-SUB-12`). Every checkpoint binds the
//! exact `RegisteredScale`, sealed `ProjectionCut`, per-context high-water marks `(seq, batch_digest)`,
//! canonically sorted filing facts and tariff text rows, and the canonical BLAKE3 `projection_digest`,
//! wrapped in an `FPLN` frame protected by both CRC32C and BLAKE3. Any missing file, byte corruption,
//! truncation, scale mismatch, cut mismatch, or HWM drift rejects warm-load and triggers a clean
//! deterministic genesis rebuild from the authority log.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fpline_core::hash::{Hasher, hash};
use fpline_runtime::storage::{
    DurabilityClass, IntegrityCheck, OsDurableFs, crc32c_portable, publish_durable_with_fs,
};

use crate::keys::{OrderedDecimalKey, RegisteredScale};
use crate::model::{
    EpisodeLeaderboardRow, FilingFactRow, MeasVintageRow, PeriodCloseRow, ProjectionCut,
    ProjectionError, TariffTextRow, compute_canonical_digest_full,
};

pub const MAGIC: &[u8; 4] = b"FPLN";
pub const KIND_PROJ_SEG: u16 = 0x5052;
pub const FORMAT_VERSION: u16 = 1;
pub const FORMAT_VERSION_M1: u16 = 2;
const HEADER_BYTES: usize = 16;
const TRAILER_BYTES: usize = 36;
const MAX_SNAPSHOT_ROWS: usize = 5_000_000;
const MAX_SNAPSHOT_STR_BYTES: usize = 16 * 1024 * 1024;

/// Decoded, cryptographically verified `FMT-PROJ-1` checkpoint ready to bulk-load.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedSnapshot {
    pub canonical_digest: [u8; 32],
    pub amount_scale: RegisteredScale,
    pub cut: ProjectionCut,
    pub hwm: BTreeMap<String, (u64, [u8; 32])>,
    pub facts: Vec<(OrderedDecimalKey, FilingFactRow)>,
    pub tariffs: Vec<TariffTextRow>,
    pub meas_vintages: Vec<(OrderedDecimalKey, MeasVintageRow)>,
    pub period_closes: Vec<PeriodCloseRow>,
    pub episodes: Vec<(OrderedDecimalKey, EpisodeLeaderboardRow)>,
}

/// Typed reason a disposable warm checkpoint was rejected before triggering deterministic rebuild.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SnapshotRejectReason {
    Missing,
    IoError(String),
    CorruptFrame(String),
    ChecksumMismatch(String),
    ScaleMismatch {
        expected_column: String,
        expected_scale: u8,
        found_column: String,
        found_scale: u8,
    },
    HwmMismatch(String),
    CutMismatch(String),
    DigestMismatch {
        stored: [u8; 32],
        recomputed: [u8; 32],
    },
}

impl std::fmt::Display for SnapshotRejectReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(f, "warm checkpoint missing"),
            Self::IoError(msg) => write!(f, "warm checkpoint read error: {msg}"),
            Self::CorruptFrame(msg) => write!(f, "corrupt FMT-PROJ-1 frame: {msg}"),
            Self::ChecksumMismatch(msg) => write!(f, "FMT-PROJ-1 integrity check failed: {msg}"),
            Self::ScaleMismatch {
                expected_column,
                expected_scale,
                found_column,
                found_scale,
            } => write!(
                f,
                "scale mismatch: expected {expected_column}@{expected_scale}, found {found_column}@{found_scale}"
            ),
            Self::HwmMismatch(msg) => write!(f, "high-water-mark mismatch: {msg}"),
            Self::CutMismatch(msg) => write!(f, "sealed cut mismatch: {msg}"),
            Self::DigestMismatch { .. } => {
                write!(f, "recomputed projection_digest disagreed with checkpoint header")
            }
        }
    }
}

/// Encode a canonically ordered, CRC32C + BLAKE3 framed `FMT-PROJ-1` checkpoint.
/// Writes `FORMAT_VERSION` (v1) when no M1 rows exist (100% M0 wire-compatible) and
/// `FORMAT_VERSION_M1` (v2) when `CELL-MEAS` / `CELL-EP` rows are present.
#[allow(clippy::too_many_arguments)]
pub fn encode_verified_snapshot_full(
    amount_scale: &RegisteredScale,
    cut: &ProjectionCut,
    hwm: &BTreeMap<String, (u64, [u8; 32])>,
    ordered_facts: &[(OrderedDecimalKey, &FilingFactRow)],
    ordered_tariffs: &[&TariffTextRow],
    ordered_meas: &[(OrderedDecimalKey, &MeasVintageRow)],
    ordered_closes: &[&PeriodCloseRow],
    ordered_episodes: &[(OrderedDecimalKey, &EpisodeLeaderboardRow)],
) -> (Vec<u8>, [u8; 32]) {
    let has_m1 = !ordered_meas.is_empty() || !ordered_closes.is_empty() || !ordered_episodes.is_empty();
    let wire_version = if has_m1 { FORMAT_VERSION_M1 } else { FORMAT_VERSION };
    let digest = compute_canonical_digest_full(
        amount_scale,
        cut,
        hwm,
        ordered_facts,
        ordered_tariffs,
        ordered_meas,
        ordered_closes,
        ordered_episodes,
    );
    let mut body = Vec::new();
    body.extend_from_slice(&digest);
    write_str(&mut body, &amount_scale.column);
    body.push(amount_scale.scale);
    write_str(&mut body, &cut.anchor_id);
    body.extend_from_slice(&cut.anchor_digest);
    body.extend_from_slice(&checked_u32_len(cut.context_heads.len()).to_le_bytes());
    for (ctx, seq) in &cut.context_heads {
        write_str(&mut body, ctx);
        body.extend_from_slice(&seq.to_le_bytes());
    }
    body.extend_from_slice(&checked_u32_len(hwm.len()).to_le_bytes());
    for (ctx, (seq, bd)) in hwm {
        write_str(&mut body, ctx);
        body.extend_from_slice(&seq.to_le_bytes());
        body.extend_from_slice(bd);
    }
    body.extend_from_slice(&checked_u32_len(ordered_facts.len()).to_le_bytes());
    for (key, row) in ordered_facts {
        body.extend_from_slice(key.as_bytes());
        write_str(&mut body, &row.fact_id);
        write_str(&mut body, &row.context);
        body.extend_from_slice(&row.seq.to_le_bytes());
        write_str(&mut body, &row.company_id);
        write_str(&mut body, &row.form_kind);
        body.extend_from_slice(&row.report_year.to_le_bytes());
        write_str(&mut body, &row.schedule);
        write_str(&mut body, &row.line_code);
        write_str(&mut body, &row.account);
        body.extend_from_slice(&row.amount_mantissa.to_le_bytes());
        body.push(row.amount_scale);
        write_str(&mut body, &row.amount_unit);
        body.extend_from_slice(&row.source_cas_digest);
        body.extend_from_slice(&row.effective_utc_ns.to_le_bytes());
        body.extend_from_slice(&row.decision_utc_ns.to_le_bytes());
    }
    body.extend_from_slice(&checked_u32_len(ordered_tariffs.len()).to_le_bytes());
    for row in ordered_tariffs {
        write_str(&mut body, &row.tariff_id);
        write_str(&mut body, &row.context);
        body.extend_from_slice(&row.seq.to_le_bytes());
        write_str(&mut body, &row.pipeline_id);
        write_str(&mut body, &row.section_id);
        write_str(&mut body, &row.title);
        write_str(&mut body, &row.body);
        body.extend_from_slice(&row.effective_utc_ns.to_le_bytes());
        body.extend_from_slice(&row.source_cas_digest);
    }
    if has_m1 {
        body.extend_from_slice(&checked_u32_len(ordered_meas.len()).to_le_bytes());
        for (key, row) in ordered_meas {
            body.extend_from_slice(key.as_bytes());
            write_str(&mut body, &row.claim_id);
            write_str(&mut body, &row.context);
            body.extend_from_slice(&row.seq.to_le_bytes());
            write_str(&mut body, &row.point_id);
            write_str(&mut body, &row.gas_day);
            body.extend_from_slice(&row.vintage.to_le_bytes());
            match row.superseded_by {
                None => body.push(0),
                Some(v) => {
                    body.push(1);
                    body.extend_from_slice(&v.to_le_bytes());
                }
            }
            body.extend_from_slice(&row.qty_mantissa.to_le_bytes());
            body.push(row.qty_scale);
            write_str(&mut body, &row.qty_unit);
            write_str(&mut body, &row.qty_basis);
            body.extend_from_slice(&row.source_cas_digest);
            body.extend_from_slice(&row.record_digest);
        }
        body.extend_from_slice(&checked_u32_len(ordered_closes.len()).to_le_bytes());
        for row in ordered_closes {
            write_str(&mut body, &row.close_id);
            write_str(&mut body, &row.context);
            body.extend_from_slice(&row.seq.to_le_bytes());
            write_str(&mut body, &row.period);
            write_str(&mut body, &row.close_policy_id);
            body.extend_from_slice(&row.vintage.to_le_bytes());
            write_str(&mut body, &row.physical_status);
            write_str(&mut body, &row.evidence_status);
            write_str(&mut body, &row.title_status);
            write_str(&mut body, &row.tracker_status);
            write_str(&mut body, &row.settlement_status);
            body.extend_from_slice(&row.imbalance_mantissa.to_le_bytes());
            body.push(row.imbalance_scale);
            write_str(&mut body, &row.imbalance_unit);
            body.extend_from_slice(&row.source_cas_digest);
        }
        body.extend_from_slice(&checked_u32_len(ordered_episodes.len()).to_le_bytes());
        for (key, row) in ordered_episodes {
            body.extend_from_slice(key.as_bytes());
            write_str(&mut body, &row.episode_id);
            write_str(&mut body, &row.context);
            body.extend_from_slice(&row.seq.to_le_bytes());
            write_str(&mut body, &row.campaign_id);
            body.extend_from_slice(&row.episode_bundle_root);
            body.extend_from_slice(&row.campaign_manifest_digest);
            write_str(&mut body, &row.scorer_receipt_id);
            body.extend_from_slice(&row.scorer_receipt_digest);
            body.extend_from_slice(&row.seed_commitment);
            body.extend_from_slice(&row.score_mantissa.to_le_bytes());
            body.push(row.score_scale);
            write_str(&mut body, &row.score_unit);
            match &row.aborted_reason {
                None => body.push(0),
                Some(r) => {
                    body.push(1);
                    write_str(&mut body, r);
                }
            }
        }
    }

    let mut frame = Vec::with_capacity(HEADER_BYTES + body.len() + TRAILER_BYTES);
    frame.extend_from_slice(MAGIC);
    frame.extend_from_slice(&KIND_PROJ_SEG.to_le_bytes());
    frame.extend_from_slice(&wire_version.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u64).to_le_bytes());
    frame.extend_from_slice(&body);
    let crc = crc32c_portable(&frame);
    frame.extend_from_slice(&crc.to_le_bytes());
    let mut h = Hasher::new();
    h.update(&frame);
    let frame_hash = *h.finalize().as_bytes();
    frame.extend_from_slice(&frame_hash);
    (frame, digest)
}

pub fn encode_verified_snapshot(
    amount_scale: &RegisteredScale,
    cut: &ProjectionCut,
    hwm: &BTreeMap<String, (u64, [u8; 32])>,
    ordered_facts: &[(OrderedDecimalKey, &FilingFactRow)],
    ordered_tariffs: &[&TariffTextRow],
) -> (Vec<u8>, [u8; 32]) {
    encode_verified_snapshot_full(
        amount_scale,
        cut,
        hwm,
        ordered_facts,
        ordered_tariffs,
        &[],
        &[],
        &[],
    )
}

/// Maximum permitted serialized `FMT-PROJ-1` disposable checkpoint frame size (256 MiB).
pub const MAX_CHECKPOINT_BYTES: usize = 256 * 1024 * 1024;

/// Atomically publish `FMT-PROJ-1` bytes to `dir/filename` via `fpline-runtime` (zero `rm` syscalls).
pub fn persist_snapshot_bytes(
    dir: &Path,
    filename: &str,
    frame: &[u8],
) -> Result<(), ProjectionError> {
    persist_snapshot_bytes_bounded(dir, filename, frame, MAX_CHECKPOINT_BYTES)
}

#[doc(hidden)]
pub fn persist_snapshot_bytes_bounded(
    dir: &Path,
    filename: &str,
    frame: &[u8],
    max_bytes: usize,
) -> Result<(), ProjectionError> {
    let cap = max_bytes.min(MAX_CHECKPOINT_BYTES);
    if frame.len() > cap {
        return Err(ProjectionError::Backend {
            detail: format!(
                "checkpoint frame ({} bytes) exceeds {cap}-byte cap",
                frame.len()
            ),
        });
    }
    let full_hash = hash(frame);
    let mut fs = OsDurableFs::default();
    publish_durable_with_fs(
        &mut fs,
        dir,
        filename,
        frame,
        IntegrityCheck::Blake3(full_hash),
        DurabilityClass::Checkpoint,
        false,
    )
    .map_err(|e| ProjectionError::Backend {
        detail: e.to_string(),
    })?;
    Ok(())
}

/// Strictly decode and verify a disposable `FMT-PROJ-1` checkpoint against `expected_scale`
/// and authoritative `expected_hwms`. Rejects any corruption, truncation, scale drift, HWM
/// mismatch, unsealed cut, or canonical digest mismatch.
pub fn decode_verified_snapshot(
    bytes: &[u8],
    expected_scale: &RegisteredScale,
    expected_hwms: &BTreeMap<String, (u64, [u8; 32])>,
) -> Result<DecodedSnapshot, SnapshotRejectReason> {
    decode_verified_snapshot_bounded(bytes, expected_scale, expected_hwms, MAX_CHECKPOINT_BYTES)
}

#[doc(hidden)]
pub fn decode_verified_snapshot_bounded(
    bytes: &[u8],
    expected_scale: &RegisteredScale,
    expected_hwms: &BTreeMap<String, (u64, [u8; 32])>,
    max_bytes: usize,
) -> Result<DecodedSnapshot, SnapshotRejectReason> {
    let cap = max_bytes.min(MAX_CHECKPOINT_BYTES);
    if bytes.len() > cap {
        return Err(SnapshotRejectReason::CorruptFrame(format!(
            "frame ({} bytes) exceeds {cap}-byte cap",
            bytes.len()
        )));
    }
    if bytes.len() < HEADER_BYTES + TRAILER_BYTES {
        return Err(SnapshotRejectReason::CorruptFrame(format!(
            "frame too short ({} bytes)",
            bytes.len()
        )));
    }
    if &bytes[0..4] != MAGIC {
        return Err(SnapshotRejectReason::CorruptFrame("bad magic".into()));
    }
    let kind = u16::from_le_bytes([bytes[4], bytes[5]]);
    if kind != KIND_PROJ_SEG {
        return Err(SnapshotRejectReason::CorruptFrame(format!(
            "unexpected frame kind 0x{kind:04x}"
        )));
    }
    let version = u16::from_le_bytes([bytes[6], bytes[7]]);
    if version != FORMAT_VERSION && version != FORMAT_VERSION_M1 {
        return Err(SnapshotRejectReason::CorruptFrame(format!(
            "unsupported FMT-PROJ-1 version {version}"
        )));
    }
    let declared_body_len = u64::from_le_bytes([
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    ]);
    let actual_body_len = (bytes.len() - HEADER_BYTES - TRAILER_BYTES) as u64;
    if declared_body_len != actual_body_len {
        return Err(SnapshotRejectReason::CorruptFrame(format!(
            "body length mismatch: header declares {declared_body_len}, frame has {actual_body_len}"
        )));
    }

    let hash_offset = bytes.len() - 32;
    let crc_offset = bytes.len() - 36;
    let stored_hash = &bytes[hash_offset..];
    let mut h = Hasher::new();
    h.update(&bytes[..hash_offset]);
    let computed_hash = *h.finalize().as_bytes();
    if computed_hash.as_slice() != stored_hash {
        return Err(SnapshotRejectReason::ChecksumMismatch(
            "BLAKE3 trailer mismatch".into(),
        ));
    }
    let stored_crc = u32::from_le_bytes([
        bytes[crc_offset],
        bytes[crc_offset + 1],
        bytes[crc_offset + 2],
        bytes[crc_offset + 3],
    ]);
    let computed_crc = crc32c_portable(&bytes[..crc_offset]);
    if computed_crc != stored_crc {
        return Err(SnapshotRejectReason::ChecksumMismatch(format!(
            "CRC32C mismatch: stored 0x{stored_crc:08x} != computed 0x{computed_crc:08x}"
        )));
    }

    let mut cur = Cursor::new(&bytes[HEADER_BYTES..crc_offset]);
    let stored_digest = cur.read_array32()?;
    let found_column = cur.read_str()?;
    let found_scale = cur.read_u8()?;
    if found_column != expected_scale.column || found_scale != expected_scale.scale {
        return Err(SnapshotRejectReason::ScaleMismatch {
            expected_column: expected_scale.column.clone(),
            expected_scale: expected_scale.scale,
            found_column,
            found_scale,
        });
    }
    let amount_scale = RegisteredScale::new(found_column, found_scale)
        .map_err(|e| SnapshotRejectReason::CorruptFrame(e.to_string()))?;

    let anchor_id = cur.read_str()?;
    if anchor_id.is_empty() {
        return Err(SnapshotRejectReason::CorruptFrame(
            "cut.anchor_id must not be empty".into(),
        ));
    }
    let anchor_digest = cur.read_array32()?;
    if anchor_digest == [0u8; 32] {
        return Err(SnapshotRejectReason::CorruptFrame(
            "cut.anchor_digest must not be all-zero".into(),
        ));
    }
    let head_count = cur.read_count("cut.context_heads")?;
    let mut context_heads = BTreeMap::new();
    for _ in 0..head_count {
        let ctx = cur.read_str()?;
        let seq = cur.read_u64()?;
        if context_heads.last_key_value().is_some_and(|(last, _)| last >= &ctx) {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "context heads not in strict canonical wire order at '{ctx}'"
            )));
        }
        context_heads.insert(ctx, seq);
    }
    let cut = ProjectionCut {
        anchor_id,
        anchor_digest,
        context_heads,
    };

    let hwm_count = cur.read_count("hwm")?;
    let mut hwm = BTreeMap::new();
    for _ in 0..hwm_count {
        let ctx = cur.read_str()?;
        let seq = cur.read_u64()?;
        let batch_digest = cur.read_array32()?;
        if hwm.last_key_value().is_some_and(|(last, _)| last >= &ctx) {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "HWM contexts not in strict canonical wire order at '{ctx}'"
            )));
        }
        hwm.insert(ctx, (seq, batch_digest));
    }

    // Verify sealed cut consistency against HWM and exact equality against authoritative expected_hwms.
    for (ctx, &cut_seq) in &cut.context_heads {
        let hwm_seq = hwm.get(ctx).map_or(0, |(s, _)| *s);
        if cut_seq != hwm_seq {
            return Err(SnapshotRejectReason::CutMismatch(format!(
                "context '{ctx}' cut seq {cut_seq} != checkpoint hwm {hwm_seq}"
            )));
        }
    }
    for (ctx, &(hwm_seq, _)) in &hwm {
        let cut_seq = cut.context_heads.get(ctx).copied().unwrap_or(0);
        if hwm_seq != cut_seq {
            return Err(SnapshotRejectReason::CutMismatch(format!(
                "context '{ctx}' checkpoint hwm {hwm_seq} != cut seq {cut_seq}"
            )));
        }
    }
    if !hwms_equal(&hwm, expected_hwms) {
        return Err(SnapshotRejectReason::HwmMismatch(format!(
            "checkpoint HWMs ({} contexts) do not match authoritative ledger HWMs ({} contexts)",
            hwm.len(),
            expected_hwms.len()
        )));
    }

    let fact_count = cur.read_count("facts")?;
    let mut facts = Vec::with_capacity(fact_count.min(cur.remaining() / 64).min(65_536));
    let mut seen_facts = BTreeSet::new();
    let mut prev_fact_ord: Option<(OrderedDecimalKey, String)> = None;
    for _ in 0..fact_count {
        let stored_key_bytes = cur.read_array16()?;
        let stored_key = OrderedDecimalKey::from_slice(&stored_key_bytes)
            .map_err(|e| SnapshotRejectReason::CorruptFrame(e.to_string()))?;
        let fact_id = cur.read_str()?;
        let (context, seq) = cur.read_row_position(&cut)?;
        let company_id = cur.read_str()?;
        let form_kind = cur.read_str()?;
        let report_year = cur.read_u32()?;
        let schedule = cur.read_str()?;
        let line_code = cur.read_str()?;
        let account = cur.read_str()?;
        let amount_mantissa = cur.read_i128()?;
        let row_scale = cur.read_u8()?;
        let amount_unit = cur.read_str()?;
        let source_cas_digest = cur.read_array32()?;
        let effective_utc_ns = cur.read_i64()?;
        let decision_utc_ns = cur.read_i64()?;
        if !seen_facts.insert(fact_id.clone()) {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "duplicate fact_id '{fact_id}'"
            )));
        }
        let row = FilingFactRow {
            fact_id,
            context,
            seq,
            company_id,
            form_kind,
            report_year,
            schedule,
            line_code,
            account,
            amount_mantissa,
            amount_scale: row_scale,
            amount_unit,
            source_cas_digest,
            effective_utc_ns,
            decision_utc_ns,
        };
        let (_, computed_key) = row
            .ordered_amount_key(&amount_scale)
            .map_err(|e| SnapshotRejectReason::CorruptFrame(e.to_string()))?;
        if computed_key != stored_key {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "stored OrderedDecimalKey disagreed with exact row value for '{}'",
                row.fact_id
            )));
        }
        if let Some((ref prev_key, ref prev_id)) = prev_fact_ord
            && (computed_key, row.fact_id.as_str()) <= (*prev_key, prev_id.as_str())
        {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "facts not in canonical wire order at '{}'",
                row.fact_id
            )));
        }
        prev_fact_ord = Some((computed_key, row.fact_id.clone()));
        facts.push((computed_key, row));
    }

    let tariff_count = cur.read_count("tariffs")?;
    let mut tariffs = Vec::with_capacity(tariff_count.min(cur.remaining() / 48).min(65_536));
    let mut seen_tariffs = BTreeSet::new();
    let mut prev_tariff_id: Option<String> = None;
    for _ in 0..tariff_count {
        let tariff_id = cur.read_str()?;
        let (context, seq) = cur.read_row_position(&cut)?;
        let pipeline_id = cur.read_str()?;
        let section_id = cur.read_str()?;
        let title = cur.read_str()?;
        let body = cur.read_str()?;
        let effective_utc_ns = cur.read_i64()?;
        let source_cas_digest = cur.read_array32()?;
        if !seen_tariffs.insert(tariff_id.clone()) {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "duplicate tariff_id '{tariff_id}'"
            )));
        }
        if let Some(ref prev_id) = prev_tariff_id
            && tariff_id.as_str() <= prev_id.as_str()
        {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "tariffs not in canonical wire order at '{tariff_id}'"
            )));
        }
        prev_tariff_id = Some(tariff_id.clone());
        tariffs.push(TariffTextRow {
            tariff_id,
            context,
            seq,
            pipeline_id,
            section_id,
            title,
            body,
            effective_utc_ns,
            source_cas_digest,
        });
    }

    let mut meas_vintages = Vec::new();
    let mut period_closes = Vec::new();
    let mut episodes = Vec::new();
    if version == FORMAT_VERSION_M1 {
        let meas_count = cur.read_count("meas_vintages")?;
        let mut seen_meas = BTreeSet::new();
        let mut prev_meas_ord: Option<(OrderedDecimalKey, String)> = None;
        for _ in 0..meas_count {
            let stored_key = OrderedDecimalKey::from_slice(&cur.read_array16()?)
                .map_err(|e| SnapshotRejectReason::CorruptFrame(e.to_string()))?;
            let claim_id = cur.read_str()?;
            let (context, seq) = cur.read_row_position(&cut)?;
            let point_id = cur.read_str()?;
            let gas_day = cur.read_str()?;
            let vintage = cur.read_u32()?;
            let superseded_by = match cur.read_u8()? {
                0 => None,
                1 => Some(cur.read_u32()?),
                _ => return Err(SnapshotRejectReason::CorruptFrame("invalid meas superseded_by tag".into())),
            };
            let qty_mantissa = cur.read_i128()?;
            let qty_scale = cur.read_u8()?;
            let qty_unit = cur.read_str()?;
            let qty_basis = cur.read_str()?;
            let source_cas_digest = cur.read_array32()?;
            let record_digest = cur.read_array32()?;
            if !seen_meas.insert(claim_id.clone()) {
                return Err(SnapshotRejectReason::CorruptFrame(format!("duplicate meas claim_id '{claim_id}'")));
            }
            let row = MeasVintageRow {
                claim_id,
                context,
                seq,
                point_id,
                gas_day,
                vintage,
                superseded_by,
                qty_mantissa,
                qty_scale,
                qty_unit,
                qty_basis,
                source_cas_digest,
                record_digest,
            };
            let (_, computed_key) = row
                .ordered_qty_key(&amount_scale)
                .map_err(|e| SnapshotRejectReason::CorruptFrame(e.to_string()))?;
            if computed_key != stored_key {
                return Err(SnapshotRejectReason::CorruptFrame("meas OrderedDecimalKey mismatch".into()));
            }
            if let Some((ref pk, ref pid)) = prev_meas_ord
                && (computed_key, row.claim_id.as_str()) <= (*pk, pid.as_str())
            {
                return Err(SnapshotRejectReason::CorruptFrame("meas_vintages not in canonical wire order".into()));
            }
            prev_meas_ord = Some((computed_key, row.claim_id.clone()));
            meas_vintages.push((computed_key, row));
        }

        let close_count = cur.read_count("period_closes")?;
        let mut seen_closes = BTreeSet::new();
        let mut prev_close_id: Option<String> = None;
        for _ in 0..close_count {
            let close_id = cur.read_str()?;
            let (context, seq) = cur.read_row_position(&cut)?;
            let period = cur.read_str()?;
            let close_policy_id = cur.read_str()?;
            let vintage = cur.read_u32()?;
            let physical_status = cur.read_str()?;
            let evidence_status = cur.read_str()?;
            let title_status = cur.read_str()?;
            let tracker_status = cur.read_str()?;
            let settlement_status = cur.read_str()?;
            let imbalance_mantissa = cur.read_i128()?;
            let imbalance_scale = cur.read_u8()?;
            let imbalance_unit = cur.read_str()?;
            let source_cas_digest = cur.read_array32()?;
            if !seen_closes.insert(close_id.clone()) {
                return Err(SnapshotRejectReason::CorruptFrame(format!("duplicate close_id '{close_id}'")));
            }
            if let Some(ref pid) = prev_close_id
                && close_id.as_str() <= pid.as_str()
            {
                return Err(SnapshotRejectReason::CorruptFrame("period_closes not in canonical wire order".into()));
            }
            prev_close_id = Some(close_id.clone());
            period_closes.push(PeriodCloseRow {
                close_id,
                context,
                seq,
                period,
                close_policy_id,
                vintage,
                physical_status,
                evidence_status,
                title_status,
                tracker_status,
                settlement_status,
                imbalance_mantissa,
                imbalance_scale,
                imbalance_unit,
                source_cas_digest,
            });
        }

        let ep_count = cur.read_count("episodes")?;
        let mut seen_eps = BTreeSet::new();
        let mut prev_ep_ord: Option<(OrderedDecimalKey, String)> = None;
        for _ in 0..ep_count {
            let stored_key = OrderedDecimalKey::from_slice(&cur.read_array16()?)
                .map_err(|e| SnapshotRejectReason::CorruptFrame(e.to_string()))?;
            let episode_id = cur.read_str()?;
            let (context, seq) = cur.read_row_position(&cut)?;
            let campaign_id = cur.read_str()?;
            let episode_bundle_root = cur.read_array32()?;
            let campaign_manifest_digest = cur.read_array32()?;
            let scorer_receipt_id = cur.read_str()?;
            let scorer_receipt_digest = cur.read_array32()?;
            let seed_commitment = cur.read_array32()?;
            let score_mantissa = cur.read_i128()?;
            let score_scale = cur.read_u8()?;
            let score_unit = cur.read_str()?;
            let aborted_reason = match cur.read_u8()? {
                0 => None,
                1 => Some(cur.read_str()?),
                _ => return Err(SnapshotRejectReason::CorruptFrame("invalid ep aborted_reason tag".into())),
            };
            if !seen_eps.insert(episode_id.clone()) {
                return Err(SnapshotRejectReason::CorruptFrame(format!("duplicate episode_id '{episode_id}'")));
            }
            let row = EpisodeLeaderboardRow {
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
            };
            let (_, computed_key) = row
                .ordered_score_key(&amount_scale)
                .map_err(|e| SnapshotRejectReason::CorruptFrame(e.to_string()))?;
            if computed_key != stored_key {
                return Err(SnapshotRejectReason::CorruptFrame("episode OrderedDecimalKey mismatch".into()));
            }
            if let Some((ref pk, ref pid)) = prev_ep_ord
                && (computed_key, row.episode_id.as_str()) <= (*pk, pid.as_str())
            {
                return Err(SnapshotRejectReason::CorruptFrame("episodes not in canonical wire order".into()));
            }
            prev_ep_ord = Some((computed_key, row.episode_id.clone()));
            episodes.push((computed_key, row));
        }
    }

    if !cur.is_eof() {
        return Err(SnapshotRejectReason::CorruptFrame(format!(
            "unexpected {} trailing bytes in body",
            cur.remaining()
        )));
    }

    // Canonical wire order has already been strictly verified above; recompute digest directly.

    let fact_refs: Vec<(OrderedDecimalKey, &FilingFactRow)> =
        facts.iter().map(|(k, r)| (*k, r)).collect();
    let tariff_refs: Vec<&TariffTextRow> = tariffs.iter().collect();
    let meas_refs: Vec<(OrderedDecimalKey, &MeasVintageRow)> =
        meas_vintages.iter().map(|(k, r)| (*k, r)).collect();
    let close_refs: Vec<&PeriodCloseRow> = period_closes.iter().collect();
    let ep_refs: Vec<(OrderedDecimalKey, &EpisodeLeaderboardRow)> =
        episodes.iter().map(|(k, r)| (*k, r)).collect();
    let recomputed = compute_canonical_digest_full(
        &amount_scale,
        &cut,
        &hwm,
        &fact_refs,
        &tariff_refs,
        &meas_refs,
        &close_refs,
        &ep_refs,
    );
    if recomputed != stored_digest {
        return Err(SnapshotRejectReason::DigestMismatch {
            stored: stored_digest,
            recomputed,
        });
    }

    Ok(DecodedSnapshot {
        canonical_digest: stored_digest,
        amount_scale,
        cut,
        hwm,
        facts,
        tariffs,
        meas_vintages,
        period_closes,
        episodes,
    })
}

pub(crate) fn hwms_equal(
    actual: &BTreeMap<String, (u64, [u8; 32])>,
    expected: &BTreeMap<String, (u64, [u8; 32])>,
) -> bool {
    let mut keys: BTreeSet<&str> = BTreeSet::new();
    for k in actual.keys() {
        keys.insert(k.as_str());
    }
    for k in expected.keys() {
        keys.insert(k.as_str());
    }
    for ctx in keys {
        let a = actual.get(ctx).copied().unwrap_or((0, [0u8; 32]));
        let e = expected.get(ctx).copied().unwrap_or((0, [0u8; 32]));
        if a != e {
            return false;
        }
    }
    true
}

fn checked_u32_len(len: usize) -> u32 {
    u32::try_from(len).expect("FMT-PROJ-1 length exceeds u32::MAX")
}

fn write_str(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&checked_u32_len(s.len()).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    const fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    const fn is_eof(&self) -> bool {
        self.pos == self.bytes.len()
    }

    // The frame digest covers what the producer wrote. Independently check
    // that every row is possible at the already verified ledger heads.
    fn read_row_position(&mut self, cut: &ProjectionCut) -> Result<(String, u64), SnapshotRejectReason> {
        let context = self.read_str()?;
        let seq = self.read_u64()?;
        let head = cut.context_heads.get(&context).copied().unwrap_or(0);
        if seq == 0 || seq > head {
            return Err(SnapshotRejectReason::CutMismatch(format!(
                "row in '{context}' at seq {seq} outside committed range 1..={head}"
            )));
        }
        Ok((context, seq))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], SnapshotRejectReason> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| SnapshotRejectReason::CorruptFrame("cursor overflow".into()))?;
        if end > self.bytes.len() {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "truncated snapshot: needed {n} bytes with {} remaining",
                self.remaining()
            )));
        }
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, SnapshotRejectReason> {
        Ok(self.take(1)?[0])
    }

    fn read_u32(&mut self) -> Result<u32, SnapshotRejectReason> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, SnapshotRejectReason> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_i64(&mut self) -> Result<i64, SnapshotRejectReason> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_i128(&mut self) -> Result<i128, SnapshotRejectReason> {
        let b = self.take(16)?;
        let mut arr = [0u8; 16];
        arr.copy_from_slice(b);
        Ok(i128::from_le_bytes(arr))
    }

    fn read_array16(&mut self) -> Result<[u8; 16], SnapshotRejectReason> {
        let b = self.take(16)?;
        let mut arr = [0u8; 16];
        arr.copy_from_slice(b);
        Ok(arr)
    }

    fn read_array32(&mut self) -> Result<[u8; 32], SnapshotRejectReason> {
        let b = self.take(32)?;
        let mut arr = [0u8; 32];
        arr.copy_from_slice(b);
        Ok(arr)
    }

    fn read_count(&mut self, label: &str) -> Result<usize, SnapshotRejectReason> {
        let count = self.read_u32()? as usize;
        if count > MAX_SNAPSHOT_ROWS {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "{label} count {count} exceeds maximum {MAX_SNAPSHOT_ROWS}"
            )));
        }
        Ok(count)
    }

    fn read_str(&mut self) -> Result<String, SnapshotRejectReason> {
        let len = self.read_u32()? as usize;
        if len > MAX_SNAPSHOT_STR_BYTES {
            return Err(SnapshotRejectReason::CorruptFrame(format!(
                "string length {len} exceeds maximum {MAX_SNAPSHOT_STR_BYTES}"
            )));
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw)
            .map(ToOwned::to_owned)
            .map_err(|e| SnapshotRejectReason::CorruptFrame(format!("invalid UTF-8: {e}")))
    }
}
