//! BD-110 (`§39.2`, `§39.3`, `§39.6`, `§39.12`):
//! Neutral S0 wire codecs for `CELL-MEAS` (vintaged measurement claims, period-close
//! claims, reconciliation cases) and `CELL-EP` (sealed episode bundle roots, scorer
//! receipts, and campaign manifest digests — never plant state or sealed truth).
//!
//! Every record uses canonical `FPLN` framing (little-endian, CRC32C) with N (`v2`) and
//! N-1 (`v1`) live reader support (`VersionPolicy::new(1, 2)`), `FMT-QTY-1` exact
//! quantities, and strict rejection of forbidden plant-state / sealed-truth fields.
#![forbid(unsafe_code)]

use std::fmt;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, hash};

use crate::frame::{self, VersionPolicy};
use crate::hex::encode as hex_bytes;
use crate::{CodecError, QtyParts, canonical_set, qty};

/// `FPLN` frame kind for `CELL-MEAS` `MeasVintageDelta` (`v1` / `v2`).
pub const KIND_MEAS_VINTAGE_DELTA: u16 = 0xA201;
/// `FPLN` frame kind for `CELL-MEAS` `PeriodCloseDelta` (`v1` / `v2`).
pub const KIND_PERIOD_CLOSE_DELTA: u16 = 0xA202;
/// `FPLN` frame kind for `CELL-MEAS` `ReconciliationCaseDelta` (`v1` / `v2`).
pub const KIND_RECONCILIATION_CASE_DELTA: u16 = 0xA203;
/// `FPLN` frame kind for `CELL-EP` `EpisodeRootPublication` (`v1` / `v2`).
pub const KIND_EPISODE_ROOT_PUBLICATION: u16 = 0xA204;

pub const TRENCH_M1_LEGACY_VERSION: u16 = 1;
pub const TRENCH_M1_CURRENT_VERSION: u16 = 2;

pub const TRENCH_M1_VERSION_POLICY: VersionPolicy = match VersionPolicy::new(1, 2) {
    Ok(p) => p,
    Err(_) => unreachable!(),
};

pub const MAX_TRENCH_M1_BODY_BYTES: usize = 256 * 1024;
pub const MAX_ID_LEN: usize = 256;
pub const MAX_NOTE_LEN: usize = 1024;
pub const MAX_CITED_CLAIMS: usize = 512;

/// Separate component close statuses per `§39.6` (`ClosePolicy` / `CLOSEPOL-*`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CloseComponentStatus {
    Open,
    Provisional,
    Closed,
    Withheld,
    Finalized,
}

impl CloseComponentStatus {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Open => 1,
            Self::Provisional => 2,
            Self::Closed => 3,
            Self::Withheld => 4,
            Self::Finalized => 5,
        }
    }

    #[must_use]
    pub const fn from_code(c: u8) -> Option<Self> {
        match c {
            1 => Some(Self::Open),
            2 => Some(Self::Provisional),
            3 => Some(Self::Closed),
            4 => Some(Self::Withheld),
            5 => Some(Self::Finalized),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Provisional => "provisional",
            Self::Closed => "closed",
            Self::Withheld => "withheld",
            Self::Finalized => "finalized",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "open" => Some(Self::Open),
            "provisional" => Some(Self::Provisional),
            "closed" => Some(Self::Closed),
            "withheld" => Some(Self::Withheld),
            "finalized" => Some(Self::Finalized),
            _ => None,
        }
    }
}

impl fmt::Display for CloseComponentStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl ClassifiedOutput for CloseComponentStatus {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Lifecycle state of a `CELL-MEAS` reconciliation case (`§39.6`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ReconciliationStatus {
    Open,
    Investigating,
    Resolved,
    Withheld,
}

impl ReconciliationStatus {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Open => 1,
            Self::Investigating => 2,
            Self::Resolved => 3,
            Self::Withheld => 4,
        }
    }

    #[must_use]
    pub const fn from_code(c: u8) -> Option<Self> {
        match c {
            1 => Some(Self::Open),
            2 => Some(Self::Investigating),
            3 => Some(Self::Resolved),
            4 => Some(Self::Withheld),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Investigating => "investigating",
            Self::Resolved => "resolved",
            Self::Withheld => "withheld",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "open" => Some(Self::Open),
            "investigating" => Some(Self::Investigating),
            "resolved" => Some(Self::Resolved),
            "withheld" => Some(Self::Withheld),
            _ => None,
        }
    }
}

impl ClassifiedOutput for ReconciliationStatus {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// `CELL-MEAS` vintaged meter-quantity and heating-value claim delta (`BD-110`, `INV-SUB-10`).
///
/// A correction writes `vintage = v + 1` with `supersedes_vintage = Some(v)` and NEVER
/// mutates vintage `v`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeasVintageDelta {
    /// Claim identifier (`clm_...`).
    pub claim_id: String,
    /// Measurement point identifier (e.g. `pt_meter_01`).
    pub point_id: String,
    /// Civil gas day (`YYYY-MM-DD`).
    pub gas_day: String,
    /// Monotonic non-negative vintage index (`0` initial; PPA writes `v + 1`).
    pub vintage: u32,
    /// Immediate predecessor vintage superseded by this record (`None` for `v = 0`, `Some(v - 1)` for `v > 0`).
    pub supersedes_vintage: Option<u32>,
    /// Exact meter quantity in `FMT-QTY-1` with basis and source precision.
    pub quantity: QtyParts,
    /// Optional heating-value `FMT-QTY-1` Claim for the same point/day/vintage.
    pub heating_value: Option<QtyParts>,
    /// Authoritative CAS digest of supporting meter/statement evidence.
    pub source_cas_digest: Digest,
    /// Optional correction reason (`v2` only; `None` on legacy `v1` wire frames).
    pub correction_reason: Option<String>,
}

impl MeasVintageDelta {
    pub fn validate(&self) -> Result<(), CodecError> {
        validate_prefixed_id(&self.claim_id, "clm_", "meas.claim_id")?;
        validate_token(&self.point_id, MAX_ID_LEN, "meas.point_id")?;
        validate_iso_date(&self.gas_day, "meas.gas_day")?;
        match (self.vintage, self.supersedes_vintage) {
            (0, None) => {}
            (v, Some(prev)) if v > 0 && prev == v - 1 => {}
            _ => return Err(CodecError::InvalidField("meas.supersedes_vintage")),
        }
        self.quantity.validate()?;
        if let Some(hv) = &self.heating_value {
            hv.validate()?;
        }
        if is_zero_digest(self.source_cas_digest) {
            return Err(CodecError::InvalidField("meas.source_cas_digest"));
        }
        if let Some(note) = &self.correction_reason {
            validate_note(note, "meas.correction_reason")?;
        }
        Ok(())
    }

    pub fn canonical_digest(&self) -> Result<Digest, CodecError> {
        Ok(hash(&self.encode_version(TRENCH_M1_CURRENT_VERSION)?))
    }

    /// Subject key `(point_id, gas_day, vintage)` for witness & immutability indexing.
    #[must_use]
    pub fn vintage_subject(&self) -> String {
        format!("meas:{}:{}:v{}", self.point_id, self.gas_day, self.vintage)
    }

    /// Series key `(point_id, gas_day)` tracking the active un-superseded vintage.
    #[must_use]
    pub fn series_subject(&self) -> String {
        format!("meas:{}:{}", self.point_id, self.gas_day)
    }

    pub fn encode_version(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        TRENCH_M1_VERSION_POLICY.check(version)?;
        self.validate()?;
        if version == TRENCH_M1_LEGACY_VERSION && self.correction_reason.is_some() {
            return Err(CodecError::NonCanonical("meas.v1_cannot_encode_correction_reason"));
        }
        let mut body = Vec::new();
        write_str(&mut body, &self.claim_id);
        write_str(&mut body, &self.point_id);
        write_str(&mut body, &self.gas_day);
        body.extend_from_slice(&self.vintage.to_le_bytes());
        match self.supersedes_vintage {
            None => body.push(0),
            Some(prev) => {
                body.push(1);
                body.extend_from_slice(&prev.to_le_bytes());
            }
        }
        let qty_bytes = qty::encode(&self.quantity)?;
        write_bytes(&mut body, &qty_bytes);
        match &self.heating_value {
            None => body.push(0),
            Some(hv) => {
                body.push(1);
                let hv_bytes = qty::encode(hv)?;
                write_bytes(&mut body, &hv_bytes);
            }
        }
        body.extend_from_slice(self.source_cas_digest.as_bytes());
        if version >= TRENCH_M1_CURRENT_VERSION {
            write_opt_str(&mut body, self.correction_reason.as_deref());
        }
        frame::encode(KIND_MEAS_VINTAGE_DELTA, version, &body, MAX_TRENCH_M1_BODY_BYTES)
    }

    pub fn encode(&self) -> Result<Vec<u8>, CodecError> {
        self.encode_version(TRENCH_M1_CURRENT_VERSION)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<(Self, u16), CodecError> {
        let f = frame::decode(
            bytes,
            KIND_MEAS_VINTAGE_DELTA,
            TRENCH_M1_VERSION_POLICY,
            MAX_TRENCH_M1_BODY_BYTES,
        )?;
        let mut cur = Cursor::new(f.body);
        let claim_id = cur.read_str(MAX_ID_LEN, "meas.claim_id")?;
        let point_id = cur.read_str(MAX_ID_LEN, "meas.point_id")?;
        let gas_day = cur.read_str(16, "meas.gas_day")?;
        let vintage = cur.read_u32()?;
        let supersedes_vintage = match cur.read_u8()? {
            0 => None,
            1 => Some(cur.read_u32()?),
            _ => return Err(CodecError::InvalidField("meas.supersedes_vintage")),
        };
        let qty_bytes = cur.read_bytes(qty::MAX_BODY_LEN + 32)?;
        let quantity = qty::decode(qty_bytes)?;
        let heating_value = match cur.read_u8()? {
            0 => None,
            1 => {
                let hv_bytes = cur.read_bytes(qty::MAX_BODY_LEN + 32)?;
                Some(qty::decode(hv_bytes)?)
            }
            _ => return Err(CodecError::InvalidField("meas.heating_value")),
        };
        let source_cas_digest = Digest::from_bytes(cur.read_array::<32>()?);
        let correction_reason = if f.version >= TRENCH_M1_CURRENT_VERSION {
            cur.read_opt_str(MAX_NOTE_LEN, "meas.correction_reason")?
        } else {
            None
        };
        cur.finish()?;
        let rec = Self {
            claim_id,
            point_id,
            gas_day,
            vintage,
            supersedes_vintage,
            quantity,
            heating_value,
            source_cas_digest,
            correction_reason,
        };
        rec.validate()?;
        Ok((rec, f.version))
    }
}

impl ClassifiedOutput for MeasVintageDelta {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// `CELL-MEAS` period-close claim citing one `ClosePolicy` (`CLOSEPOL-*`) with five
/// orthogonal component statuses (`§39.6`, `BD-110`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeriodCloseDelta {
    pub close_id: String,
    /// Accounting/production period label (`YYYY-MM`).
    pub period: String,
    /// Registered `ClosePolicy` identifier (`CLOSEPOL-*`).
    pub close_policy_id: String,
    pub vintage: u32,
    pub physical_status: CloseComponentStatus,
    pub evidence_status: CloseComponentStatus,
    pub title_status: CloseComponentStatus,
    pub tracker_status: CloseComponentStatus,
    pub settlement_status: CloseComponentStatus,
    pub net_imbalance: QtyParts,
    pub source_cas_digest: Digest,
    /// Optional correction-window deadline (`YYYY-MM-DD`, `v2` only; `None` on `v1`).
    pub correction_deadline: Option<String>,
}

impl PeriodCloseDelta {
    pub fn validate(&self) -> Result<(), CodecError> {
        validate_prefixed_id(&self.close_id, "clm_", "close.close_id")?;
        validate_iso_month(&self.period, "close.period")?;
        validate_prefixed_id(&self.close_policy_id, "CLOSEPOL-", "close.close_policy_id")?;
        self.net_imbalance.validate()?;
        if is_zero_digest(self.source_cas_digest) {
            return Err(CodecError::InvalidField("close.source_cas_digest"));
        }
        if let Some(dl) = &self.correction_deadline {
            validate_iso_date(dl, "close.correction_deadline")?;
        }
        Ok(())
    }

    pub fn canonical_digest(&self) -> Result<Digest, CodecError> {
        Ok(hash(&self.encode_version(TRENCH_M1_CURRENT_VERSION)?))
    }

    pub fn encode_version(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        TRENCH_M1_VERSION_POLICY.check(version)?;
        self.validate()?;
        if version == TRENCH_M1_LEGACY_VERSION && self.correction_deadline.is_some() {
            return Err(CodecError::NonCanonical("close.v1_cannot_encode_correction_deadline"));
        }
        let mut body = Vec::new();
        write_str(&mut body, &self.close_id);
        write_str(&mut body, &self.period);
        write_str(&mut body, &self.close_policy_id);
        body.extend_from_slice(&self.vintage.to_le_bytes());
        body.push(self.physical_status.code());
        body.push(self.evidence_status.code());
        body.push(self.title_status.code());
        body.push(self.tracker_status.code());
        body.push(self.settlement_status.code());
        let imb_bytes = qty::encode(&self.net_imbalance)?;
        write_bytes(&mut body, &imb_bytes);
        body.extend_from_slice(self.source_cas_digest.as_bytes());
        if version >= TRENCH_M1_CURRENT_VERSION {
            write_opt_str(&mut body, self.correction_deadline.as_deref());
        }
        frame::encode(KIND_PERIOD_CLOSE_DELTA, version, &body, MAX_TRENCH_M1_BODY_BYTES)
    }

    pub fn encode(&self) -> Result<Vec<u8>, CodecError> {
        self.encode_version(TRENCH_M1_CURRENT_VERSION)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<(Self, u16), CodecError> {
        let f = frame::decode(
            bytes,
            KIND_PERIOD_CLOSE_DELTA,
            TRENCH_M1_VERSION_POLICY,
            MAX_TRENCH_M1_BODY_BYTES,
        )?;
        let mut cur = Cursor::new(f.body);
        let close_id = cur.read_str(MAX_ID_LEN, "close.close_id")?;
        let period = cur.read_str(16, "close.period")?;
        let close_policy_id = cur.read_str(MAX_ID_LEN, "close.close_policy_id")?;
        let vintage = cur.read_u32()?;
        let physical_status = CloseComponentStatus::from_code(cur.read_u8()?)
            .ok_or(CodecError::InvalidField("close.physical_status"))?;
        let evidence_status = CloseComponentStatus::from_code(cur.read_u8()?)
            .ok_or(CodecError::InvalidField("close.evidence_status"))?;
        let title_status = CloseComponentStatus::from_code(cur.read_u8()?)
            .ok_or(CodecError::InvalidField("close.title_status"))?;
        let tracker_status = CloseComponentStatus::from_code(cur.read_u8()?)
            .ok_or(CodecError::InvalidField("close.tracker_status"))?;
        let settlement_status = CloseComponentStatus::from_code(cur.read_u8()?)
            .ok_or(CodecError::InvalidField("close.settlement_status"))?;
        let imb_bytes = cur.read_bytes(qty::MAX_BODY_LEN + 32)?;
        let net_imbalance = qty::decode(imb_bytes)?;
        let source_cas_digest = Digest::from_bytes(cur.read_array::<32>()?);
        let correction_deadline = if f.version >= TRENCH_M1_CURRENT_VERSION {
            cur.read_opt_str(16, "close.correction_deadline")?
        } else {
            None
        };
        cur.finish()?;
        let rec = Self {
            close_id,
            period,
            close_policy_id,
            vintage,
            physical_status,
            evidence_status,
            title_status,
            tracker_status,
            settlement_status,
            net_imbalance,
            source_cas_digest,
            correction_deadline,
        };
        rec.validate()?;
        Ok((rec, f.version))
    }
}

impl ClassifiedOutput for PeriodCloseDelta {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// `CELL-MEAS` reconciliation case delta (`§39.2`, `§39.6`, `BD-110`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconciliationCaseDelta {
    pub case_id: String,
    pub period: String,
    pub point_id: String,
    pub status: ReconciliationStatus,
    pub residual: QtyParts,
    /// Canonically sorted, duplicate-free list of cited measurement claim IDs.
    pub cited_claim_ids: Vec<String>,
    /// Optional resolution note (`v2` only; `None` on `v1`).
    pub resolution_note: Option<String>,
}

impl ReconciliationCaseDelta {
    pub fn validate(&self) -> Result<(), CodecError> {
        validate_prefixed_id(&self.case_id, "case_", "recon.case_id")?;
        validate_iso_month(&self.period, "recon.period")?;
        validate_token(&self.point_id, MAX_ID_LEN, "recon.point_id")?;
        self.residual.validate()?;
        if self.cited_claim_ids.is_empty() || self.cited_claim_ids.len() > MAX_CITED_CLAIMS {
            return Err(CodecError::InvalidField("recon.cited_claim_ids"));
        }
        for id in &self.cited_claim_ids {
            validate_prefixed_id(id, "clm_", "recon.cited_claim_id")?;
        }
        let sorted = canonical_set(self.cited_claim_ids.clone(), |s| s.as_bytes().to_vec())?;
        if sorted != self.cited_claim_ids {
            return Err(CodecError::NonCanonical("recon.cited_claim_ids"));
        }
        if let Some(note) = &self.resolution_note {
            validate_note(note, "recon.resolution_note")?;
        }
        Ok(())
    }

    pub fn encode_version(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        TRENCH_M1_VERSION_POLICY.check(version)?;
        self.validate()?;
        if version == TRENCH_M1_LEGACY_VERSION && self.resolution_note.is_some() {
            return Err(CodecError::NonCanonical("recon.v1_cannot_encode_resolution_note"));
        }
        let mut body = Vec::new();
        write_str(&mut body, &self.case_id);
        write_str(&mut body, &self.period);
        write_str(&mut body, &self.point_id);
        body.push(self.status.code());
        let res_bytes = qty::encode(&self.residual)?;
        write_bytes(&mut body, &res_bytes);
        body.extend_from_slice(&(self.cited_claim_ids.len() as u32).to_le_bytes());
        for cid in &self.cited_claim_ids {
            write_str(&mut body, cid);
        }
        if version >= TRENCH_M1_CURRENT_VERSION {
            write_opt_str(&mut body, self.resolution_note.as_deref());
        }
        frame::encode(
            KIND_RECONCILIATION_CASE_DELTA,
            version,
            &body,
            MAX_TRENCH_M1_BODY_BYTES,
        )
    }

    pub fn encode(&self) -> Result<Vec<u8>, CodecError> {
        self.encode_version(TRENCH_M1_CURRENT_VERSION)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<(Self, u16), CodecError> {
        let f = frame::decode(
            bytes,
            KIND_RECONCILIATION_CASE_DELTA,
            TRENCH_M1_VERSION_POLICY,
            MAX_TRENCH_M1_BODY_BYTES,
        )?;
        let mut cur = Cursor::new(f.body);
        let case_id = cur.read_str(MAX_ID_LEN, "recon.case_id")?;
        let period = cur.read_str(16, "recon.period")?;
        let point_id = cur.read_str(MAX_ID_LEN, "recon.point_id")?;
        let status = ReconciliationStatus::from_code(cur.read_u8()?)
            .ok_or(CodecError::InvalidField("recon.status"))?;
        let res_bytes = cur.read_bytes(qty::MAX_BODY_LEN + 32)?;
        let residual = qty::decode(res_bytes)?;
        let cited_count = cur.read_u32()? as usize;
        if cited_count == 0 || cited_count > MAX_CITED_CLAIMS {
            return Err(CodecError::InvalidField("recon.cited_claim_ids"));
        }
        let mut cited_claim_ids = Vec::with_capacity(cited_count.min(cur.remaining() / 5));
        for _ in 0..cited_count {
            cited_claim_ids.push(cur.read_str(MAX_ID_LEN, "recon.cited_claim_id")?);
        }
        let resolution_note = if f.version >= TRENCH_M1_CURRENT_VERSION {
            cur.read_opt_str(MAX_NOTE_LEN, "recon.resolution_note")?
        } else {
            None
        };
        cur.finish()?;
        let rec = Self {
            case_id,
            period,
            point_id,
            status,
            residual,
            cited_claim_ids,
            resolution_note,
        };
        rec.validate()?;
        Ok((rec, f.version))
    }
}

impl ClassifiedOutput for ReconciliationCaseDelta {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// `CELL-EP` sealed episode bundle-root publication delta (`BD-110`, `D-20`, `INV-SUB-13`).
///
/// Carries ONLY the sealed `FMT-EPISODE-1` CAS root, `franken.gym.campaign_manifest.v0`
/// digest, `fpline-scored` `SealReceipt` (`rcpt_`) reference, and `seed_commitment` digest.
/// Never carries plant state, sealed seed bytes, or sealed truth!
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EpisodeRootPublication {
    /// Episode identifier (`ep_...`).
    pub episode_id: String,
    /// Campaign identifier (`cmp_...`).
    pub campaign_id: String,
    /// CAS root digest of the sealed `FMT-EPISODE-1` bundle (root-last published).
    pub episode_bundle_root: Digest,
    /// Digest of the pinned `franken.gym.campaign_manifest.v0` object.
    pub campaign_manifest_digest: Digest,
    /// `fpline-scored` `SealReceipt` identifier (`rcpt_...`).
    pub scorer_receipt_id: String,
    /// BLAKE3 digest of the `fpline-scored` `SealReceipt` object.
    pub scorer_receipt_digest: Digest,
    /// Scorer principal that minted the seal receipt (must be `"fpline-scored"` or `"fpline-scored:*"`).
    pub scorer_principal: String,
    /// Published `seed_commitment` digest ONLY (sealed seed bytes excluded per D-20 / BDF-023).
    pub seed_commitment: Digest,
    /// Digest of the sealed action log inside `FMT-EPISODE-1`.
    pub action_log_digest: Digest,
    /// Digest of the sealed observation log inside `FMT-EPISODE-1`.
    pub observation_digest: Digest,
    /// Exact scaled primary leaderboard score (`i128` mantissa + scale + unit).
    pub primary_score_mantissa: i128,
    pub primary_score_scale: u8,
    pub primary_score_unit: String,
    /// Present only if the episode aborted with reason rather than scoring normally.
    pub aborted_reason: Option<String>,
    /// Optional `clm_...` `ScoreClaim` identifier (`v2` only; `None` on `v1`).
    pub score_claim_id: Option<String>,
}

impl EpisodeRootPublication {
    pub fn validate(&self) -> Result<(), CodecError> {
        validate_prefixed_id(&self.episode_id, "ep_", "ep.episode_id")?;
        validate_prefixed_id(&self.campaign_id, "cmp_", "ep.campaign_id")?;
        if is_zero_digest(self.episode_bundle_root) {
            return Err(CodecError::InvalidField("ep.episode_bundle_root"));
        }
        if is_zero_digest(self.campaign_manifest_digest) {
            return Err(CodecError::InvalidField("ep.campaign_manifest_digest"));
        }
        validate_prefixed_id(&self.scorer_receipt_id, "rcpt_", "ep.scorer_receipt_id")?;
        if is_zero_digest(self.scorer_receipt_digest) {
            return Err(CodecError::InvalidField("ep.scorer_receipt_digest"));
        }
        if self.scorer_principal != "fpline-scored"
            && !self.scorer_principal.starts_with("fpline-scored:")
        {
            return Err(CodecError::InvalidField("ep.scorer_principal"));
        }
        if is_zero_digest(self.seed_commitment) {
            return Err(CodecError::InvalidField("ep.seed_commitment"));
        }
        if is_zero_digest(self.action_log_digest) {
            return Err(CodecError::InvalidField("ep.action_log_digest"));
        }
        if is_zero_digest(self.observation_digest) {
            return Err(CodecError::InvalidField("ep.observation_digest"));
        }
        if self.primary_score_scale > 18 {
            return Err(CodecError::InvalidField("ep.primary_score_scale"));
        }
        validate_token(&self.primary_score_unit, 64, "ep.primary_score_unit")?;
        if let Some(reason) = &self.aborted_reason {
            validate_note(reason, "ep.aborted_reason")?;
        }
        if let Some(sc_id) = &self.score_claim_id {
            validate_prefixed_id(sc_id, "clm_", "ep.score_claim_id")?;
        }
        Ok(())
    }

    pub fn canonical_digest(&self) -> Result<Digest, CodecError> {
        Ok(hash(&self.encode_version(TRENCH_M1_CURRENT_VERSION)?))
    }

    pub fn encode_version(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        TRENCH_M1_VERSION_POLICY.check(version)?;
        self.validate()?;
        if version == TRENCH_M1_LEGACY_VERSION && self.score_claim_id.is_some() {
            return Err(CodecError::NonCanonical("ep.v1_cannot_encode_score_claim_id"));
        }
        let mut body = Vec::new();
        write_str(&mut body, &self.episode_id);
        write_str(&mut body, &self.campaign_id);
        body.extend_from_slice(self.episode_bundle_root.as_bytes());
        body.extend_from_slice(self.campaign_manifest_digest.as_bytes());
        write_str(&mut body, &self.scorer_receipt_id);
        body.extend_from_slice(self.scorer_receipt_digest.as_bytes());
        write_str(&mut body, &self.scorer_principal);
        body.extend_from_slice(self.seed_commitment.as_bytes());
        body.extend_from_slice(self.action_log_digest.as_bytes());
        body.extend_from_slice(self.observation_digest.as_bytes());
        body.extend_from_slice(&self.primary_score_mantissa.to_le_bytes());
        body.push(self.primary_score_scale);
        write_str(&mut body, &self.primary_score_unit);
        write_opt_str(&mut body, self.aborted_reason.as_deref());
        if version >= TRENCH_M1_CURRENT_VERSION {
            write_opt_str(&mut body, self.score_claim_id.as_deref());
        }
        frame::encode(
            KIND_EPISODE_ROOT_PUBLICATION,
            version,
            &body,
            MAX_TRENCH_M1_BODY_BYTES,
        )
    }

    pub fn encode(&self) -> Result<Vec<u8>, CodecError> {
        self.encode_version(TRENCH_M1_CURRENT_VERSION)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<(Self, u16), CodecError> {
        let f = frame::decode(
            bytes,
            KIND_EPISODE_ROOT_PUBLICATION,
            TRENCH_M1_VERSION_POLICY,
            MAX_TRENCH_M1_BODY_BYTES,
        )?;
        let mut cur = Cursor::new(f.body);
        let episode_id = cur.read_str(MAX_ID_LEN, "ep.episode_id")?;
        let campaign_id = cur.read_str(MAX_ID_LEN, "ep.campaign_id")?;
        let episode_bundle_root = Digest::from_bytes(cur.read_array::<32>()?);
        let campaign_manifest_digest = Digest::from_bytes(cur.read_array::<32>()?);
        let scorer_receipt_id = cur.read_str(MAX_ID_LEN, "ep.scorer_receipt_id")?;
        let scorer_receipt_digest = Digest::from_bytes(cur.read_array::<32>()?);
        let scorer_principal = cur.read_str(MAX_ID_LEN, "ep.scorer_principal")?;
        let seed_commitment = Digest::from_bytes(cur.read_array::<32>()?);
        let action_log_digest = Digest::from_bytes(cur.read_array::<32>()?);
        let observation_digest = Digest::from_bytes(cur.read_array::<32>()?);
        let primary_score_mantissa = i128::from_le_bytes(cur.read_array::<16>()?);
        let primary_score_scale = cur.read_u8()?;
        let primary_score_unit = cur.read_str(64, "ep.primary_score_unit")?;
        let aborted_reason = cur.read_opt_str(MAX_NOTE_LEN, "ep.aborted_reason")?;
        let score_claim_id = if f.version >= TRENCH_M1_CURRENT_VERSION {
            cur.read_opt_str(MAX_ID_LEN, "ep.score_claim_id")?
        } else {
            None
        };
        cur.finish()?;
        let rec = Self {
            episode_id,
            campaign_id,
            episode_bundle_root,
            campaign_manifest_digest,
            scorer_receipt_id,
            scorer_receipt_digest,
            scorer_principal,
            seed_commitment,
            action_log_digest,
            observation_digest,
            primary_score_mantissa,
            primary_score_scale,
            primary_score_unit,
            aborted_reason,
            score_claim_id,
        };
        rec.validate()?;
        Ok((rec, f.version))
    }

    /// Lowercase hex digest summary helper for logs (never includes raw seed material).
    #[must_use]
    pub fn seed_commitment_hex(&self) -> String {
        hex_bytes(self.seed_commitment.as_bytes())
    }
}

impl ClassifiedOutput for EpisodeRootPublication {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Decoded union of all four `BD-110` `CELL-MEAS` / `CELL-EP` S0 delta wire records.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnyTrenchM1Delta {
    MeasVintage(MeasVintageDelta, u16),
    PeriodClose(PeriodCloseDelta, u16),
    ReconciliationCase(ReconciliationCaseDelta, u16),
    EpisodeRoot(EpisodeRootPublication, u16),
}

impl AnyTrenchM1Delta {
    pub fn reencode(&self) -> Result<Vec<u8>, CodecError> {
        match self {
            Self::MeasVintage(r, v) => r.encode_version(*v),
            Self::PeriodClose(r, v) => r.encode_version(*v),
            Self::ReconciliationCase(r, v) => r.encode_version(*v),
            Self::EpisodeRoot(r, v) => r.encode_version(*v),
        }
    }
}

/// Unified fuzz-target entrypoint dispatching all four `BD-110` `CELL-MEAS`/`CELL-EP`
/// N and N-1 decoders as `trench_m1_codec` (`§39.12`).
#[doc = "fpline-fuzz-entry: trench_m1_codec"]
pub fn decode_any(bytes: &[u8]) -> Result<AnyTrenchM1Delta, CodecError> {
    if bytes.len() < 6 {
        return Err(CodecError::Truncated {
            needed: 6,
            available: bytes.len(),
        });
    }
    if &bytes[..4] != b"FPLN" {
        return Err(CodecError::BadMagic);
    }
    let kind = u16::from_le_bytes([bytes[4], bytes[5]]);
    match kind {
        KIND_MEAS_VINTAGE_DELTA => {
            let (r, v) = MeasVintageDelta::decode_frame(bytes)?;
            Ok(AnyTrenchM1Delta::MeasVintage(r, v))
        }
        KIND_PERIOD_CLOSE_DELTA => {
            let (r, v) = PeriodCloseDelta::decode_frame(bytes)?;
            Ok(AnyTrenchM1Delta::PeriodClose(r, v))
        }
        KIND_RECONCILIATION_CASE_DELTA => {
            let (r, v) = ReconciliationCaseDelta::decode_frame(bytes)?;
            Ok(AnyTrenchM1Delta::ReconciliationCase(r, v))
        }
        KIND_EPISODE_ROOT_PUBLICATION => {
            let (r, v) = EpisodeRootPublication::decode_frame(bytes)?;
            Ok(AnyTrenchM1Delta::EpisodeRoot(r, v))
        }
        other => Err(CodecError::WrongKind {
            expected: KIND_MEAS_VINTAGE_DELTA,
            observed: other,
        }),
    }
}

fn is_zero_digest(d: Digest) -> bool {
    d.as_bytes() == &[0u8; 32]
}

fn validate_token(s: &str, max_len: usize, field: &'static str) -> Result<(), CodecError> {
    if s.is_empty() || s.len() > max_len {
        return Err(CodecError::InvalidField(field));
    }
    if !s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
    {
        return Err(CodecError::InvalidField(field));
    }
    Ok(())
}

fn validate_prefixed_id(s: &str, prefix: &str, field: &'static str) -> Result<(), CodecError> {
    if !s.starts_with(prefix) || s.len() <= prefix.len() {
        return Err(CodecError::InvalidField(field));
    }
    validate_token(s, MAX_ID_LEN, field)
}

fn validate_note(s: &str, field: &'static str) -> Result<(), CodecError> {
    if s.is_empty() || s.len() > MAX_NOTE_LEN || s.bytes().any(|b| b < 0x20 && b != b'\t') {
        return Err(CodecError::InvalidField(field));
    }
    Ok(())
}

fn validate_iso_month(s: &str, field: &'static str) -> Result<(), CodecError> {
    let b = s.as_bytes();
    if b.len() != 7 || b[4] != b'-' {
        return Err(CodecError::InvalidField(field));
    }
    let year: u16 = s[0..4].parse().map_err(|_| CodecError::InvalidField(field))?;
    let month: u8 = s[5..7].parse().map_err(|_| CodecError::InvalidField(field))?;
    if !(1900..=2999).contains(&year) || !(1..=12).contains(&month) {
        return Err(CodecError::InvalidField(field));
    }
    Ok(())
}

fn validate_iso_date(s: &str, field: &'static str) -> Result<(), CodecError> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(CodecError::InvalidField(field));
    }
    let year: u16 = s[0..4].parse().map_err(|_| CodecError::InvalidField(field))?;
    let month: u8 = s[5..7].parse().map_err(|_| CodecError::InvalidField(field))?;
    let day: u8 = s[8..10].parse().map_err(|_| CodecError::InvalidField(field))?;
    if !(1900..=2999).contains(&year) || !(1..=12).contains(&month) {
        return Err(CodecError::InvalidField(field));
    }
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) {
                29
            } else {
                28
            }
        }
        _ => return Err(CodecError::InvalidField(field)),
    };
    if day == 0 || day > max_day {
        return Err(CodecError::InvalidField(field));
    }
    Ok(())
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn write_opt_str(out: &mut Vec<u8>, opt: Option<&str>) {
    match opt {
        None => out.push(0),
        Some(s) => {
            out.push(1);
            write_str(out, s);
        }
    }
}

fn write_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    const fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    fn read_u8(&mut self) -> Result<u8, CodecError> {
        let Some(&b) = self.buf.get(self.pos) else {
            return Err(CodecError::Truncated {
                needed: self.pos + 1,
                available: self.buf.len(),
            });
        };
        self.pos += 1;
        Ok(b)
    }

    fn read_u32(&mut self) -> Result<u32, CodecError> {
        Ok(u32::from_le_bytes(self.read_array::<4>()?))
    }

    fn read_array<const N: usize>(&mut self) -> Result<[u8; N], CodecError> {
        let end = self.pos.saturating_add(N);
        if end > self.buf.len() {
            return Err(CodecError::Truncated {
                needed: end,
                available: self.buf.len(),
            });
        }
        let mut arr = [0u8; N];
        arr.copy_from_slice(&self.buf[self.pos..end]);
        self.pos = end;
        Ok(arr)
    }

    fn read_bytes(&mut self, max_len: usize) -> Result<&'a [u8], CodecError> {
        let len = self.read_u32()? as usize;
        if len > max_len {
            return Err(CodecError::LengthLimit {
                declared: len,
                maximum: max_len,
            });
        }
        let end = self.pos.saturating_add(len);
        if end > self.buf.len() {
            return Err(CodecError::Truncated {
                needed: end,
                available: self.buf.len(),
            });
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_str(&mut self, max_len: usize, field: &'static str) -> Result<String, CodecError> {
        let bytes = self.read_bytes(max_len)?;
        let s = std::str::from_utf8(bytes).map_err(|_| CodecError::InvalidUtf8)?;
        if s.is_empty() {
            return Err(CodecError::InvalidField(field));
        }
        Ok(s.to_owned())
    }

    fn read_opt_str(
        &mut self,
        max_len: usize,
        field: &'static str,
    ) -> Result<Option<String>, CodecError> {
        match self.read_u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.read_str(max_len, field)?)),
            _ => Err(CodecError::InvalidField(field)),
        }
    }

    fn finish(&self) -> Result<(), CodecError> {
        if self.pos != self.buf.len() {
            return Err(CodecError::TrailingBytes);
        }
        Ok(())
    }
}
