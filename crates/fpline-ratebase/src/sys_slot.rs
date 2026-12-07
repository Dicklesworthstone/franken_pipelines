//! `BD-087` — Typed, append-only D-14 `SYS` slot designations (`sys_`) and
//! `GATE-SYS-01/M0/coverage` evaluator (§55.3, §50, B7 FINAL D-14).
//!
//! Records the five first-system slots (`SYS-GAS-1`, `SYS-GAS-2`, `SYS-HYD-1`,
//! `SYS-LIQ-1`, `SYS-LIQ-2`), the two demoted systems (`GTN`, `NBPL`), and
//! non-slot candidates (`Marketlink`). Enforces `FPLINE-REF-254` on promotion
//! of systems failing D-14 rule-1 coverage, `FPLINE-REF-108` on in-place edits
//! (requiring append-only supersession), and unnamed public rendering
//! (`OPEN-NAMING-PUBLIC` / `INV-RB-09`).

use std::collections::BTreeMap;

use fpline_core::Digest;
use fpline_core::hash::Hasher;

/// Minimum annual coverage (80.00% = 8_000 bps) and strict quarterly floor (> 80.00%).
pub const D14_MIN_COVERAGE_BPS: u32 = 8_000;
/// Maximum `GATE-DATA-08` discrepancy (0.10 pp = 10 bps) before supersession is required.
pub const MAX_DISCREPANCY_BPS: u32 = 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SlotCode {
    SysGas1,
    SysGas2,
    SysHyd1,
    SysLiq1,
    SysLiq2,
}

impl SlotCode {
    pub const ALL: [Self; 5] = [Self::SysGas1, Self::SysGas2, Self::SysHyd1, Self::SysLiq1, Self::SysLiq2];
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SysGas1 => "SYS-GAS-1",
            Self::SysGas2 => "SYS-GAS-2",
            Self::SysHyd1 => "SYS-HYD-1",
            Self::SysLiq1 => "SYS-LIQ-1",
            Self::SysLiq2 => "SYS-LIQ-2",
        }
    }
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "SYS-GAS-1" => Some(Self::SysGas1),
            "SYS-GAS-2" => Some(Self::SysGas2),
            "SYS-HYD-1" => Some(Self::SysHyd1),
            "SYS-LIQ-1" => Some(Self::SysLiq1),
            "SYS-LIQ-2" => Some(Self::SysLiq2),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotState {
    Active,
    Provisional,
    Designated,
    Demoted,
    CandidateOnly,
}

impl SlotState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Provisional => "provisional",
            Self::Designated => "designated",
            Self::Demoted => "demoted",
            Self::CandidateOnly => "candidate_only",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WindowKind {
    Annual,
    Quarterly,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoverageWindowReceipt {
    pub label: String,
    pub kind: WindowKind,
    /// Observed coverage in basis points (`8757` = `87.57%`).
    pub coverage_bps: u32,
    pub receipt_digest: Digest,
}

impl CoverageWindowReceipt {
    #[must_use]
    pub const fn passes_d14_rule1(&self) -> bool {
        match self.kind {
            WindowKind::Annual => self.coverage_bps >= D14_MIN_COVERAGE_BPS,
            WindowKind::Quarterly => self.coverage_bps > D14_MIN_COVERAGE_BPS,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlotEvidence {
    GasBoundaryRule1 {
        bcv_id: String,
        windows: Vec<CoverageWindowReceipt>,
        min_quarter_bps: u32,
        b7_reference_min_bps: u32,
        fuel_excluded_reason: Option<String>,
    },
    ManufacturedHydraulic {
        benchmark_nodes: u32,
        scale_fixture_min_nodes: u32,
        gaslib_excluded: bool,
        gaslib_open_id: String,
        validation_milestone: String,
    },
    LiquidsMonthlyRule3 {
        ka_gate: String,
        cadence_rule: String,
        evidence_digest: Digest,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SysSlotRecord {
    pub record_id: String,
    pub key: String,
    pub slot: Option<SlotCode>,
    pub version: u32,
    pub supersedes: Option<String>,
    pub state: SlotState,
    /// Internal-only legal name; NEVER emitted by [`Self::public_render`].
    pub internal_name: String,
    /// Internal-only FERC CID(s); NEVER emitted by [`Self::public_render`].
    pub internal_cids: Vec<String>,
    pub decision_class: String,
    pub attached_opens: Vec<String>,
    pub cut_anchor_id: String,
    pub evidence: SlotEvidence,
    pub notes: String,
    pub digest: Digest,
}

/// Unnamed public summary obeying `OPEN-NAMING-PUBLIC` / `INV-RB-09` (no company names or CIDs).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicSlotSummary {
    pub record_id: String,
    pub key: String,
    pub version: u32,
    pub state: SlotState,
    pub decision_class: String,
    pub attached_opens: Vec<String>,
    pub cut_anchor_id: String,
    pub digest: Digest,
}

impl SysSlotRecord {
    #[must_use]
    pub fn public_render(&self) -> PublicSlotSummary {
        PublicSlotSummary {
            record_id: self.record_id.clone(),
            key: self.key.clone(),
            version: self.version,
            state: self.state,
            decision_class: self.decision_class.clone(),
            attached_opens: self.attached_opens.clone(),
            cut_anchor_id: self.cut_anchor_id.clone(),
            digest: self.digest,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SysSlotError {
    /// `FPLINE-REF-254`: system failed D-14 rule-1 coverage windows and cannot be promoted.
    CoverageInsufficient { key: String, failing_windows: Vec<String> },
    /// `FPLINE-REF-108`: attempted in-place edit instead of append-only supersession.
    EditNotSupersede { key: String, existing_version: u32, attempted_version: u32 },
    /// `FPLINE-REF-201`: malformed or missing required D-14 field / open tag / predecessor.
    InvalidRecord(&'static str),
    /// `FPLINE-REF-270`: `GATE-SYS-01/M0/coverage` witness rejected (stale version, wrong cut, or bare GATE-DATA-08).
    IneligibleCoverageWitness(&'static str),
}

impl SysSlotError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::CoverageInsufficient { .. } => 254,
            Self::EditNotSupersede { .. } => 108,
            Self::InvalidRecord(_) => 201,
            Self::IneligibleCoverageWitness(_) => 270,
        }
    }
}

fn hash_len_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn compute_slot_digest(rec: &SysSlotRecord) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.sys_slot.v2\0");
    hash_len_str(&mut h, &rec.key);
    hash_len_str(&mut h, rec.slot.map_or("", SlotCode::as_str));
    h.update(&rec.version.to_le_bytes());
    hash_len_str(&mut h, rec.supersedes.as_deref().unwrap_or(""));
    hash_len_str(&mut h, rec.state.as_str());
    hash_len_str(&mut h, &rec.internal_name);
    hash_len_str(&mut h, &rec.decision_class);
    hash_len_str(&mut h, &rec.cut_anchor_id);
    hash_len_str(&mut h, &rec.notes);
    h.update(&(rec.internal_cids.len() as u64).to_le_bytes());
    for c in &rec.internal_cids {
        hash_len_str(&mut h, c);
    }
    h.update(&(rec.attached_opens.len() as u64).to_le_bytes());
    for o in &rec.attached_opens {
        hash_len_str(&mut h, o);
    }
    match &rec.evidence {
        SlotEvidence::GasBoundaryRule1 {
            bcv_id,
            windows,
            min_quarter_bps,
            b7_reference_min_bps,
            fuel_excluded_reason,
        } => {
            h.update(&[1]);
            hash_len_str(&mut h, bcv_id);
            h.update(&min_quarter_bps.to_le_bytes());
            h.update(&b7_reference_min_bps.to_le_bytes());
            hash_len_str(&mut h, fuel_excluded_reason.as_deref().unwrap_or(""));
            h.update(&(windows.len() as u64).to_le_bytes());
            for w in windows {
                hash_len_str(&mut h, &w.label);
                h.update(&[match w.kind { WindowKind::Annual => 1, WindowKind::Quarterly => 2 }]);
                h.update(&w.coverage_bps.to_le_bytes());
                h.update(w.receipt_digest.as_bytes());
            }
        }
        SlotEvidence::ManufacturedHydraulic {
            benchmark_nodes,
            scale_fixture_min_nodes,
            gaslib_excluded,
            gaslib_open_id,
            validation_milestone,
        } => {
            h.update(&[2]);
            h.update(&benchmark_nodes.to_le_bytes());
            h.update(&scale_fixture_min_nodes.to_le_bytes());
            h.update(&[u8::from(*gaslib_excluded)]);
            hash_len_str(&mut h, gaslib_open_id);
            hash_len_str(&mut h, validation_milestone);
        }
        SlotEvidence::LiquidsMonthlyRule3 {
            ka_gate,
            cadence_rule,
            evidence_digest,
        } => {
            h.update(&[3]);
            hash_len_str(&mut h, ka_gate);
            hash_len_str(&mut h, cadence_rule);
            h.update(evidence_digest.as_bytes());
        }
    }
    h.finalize()
}

/// Append-only D-14 slot registry enforcing version chaining and rule-1 promotion guards.
#[derive(Clone, Debug, Default)]
pub struct SysSlotTable {
    history: BTreeMap<String, Vec<SysSlotRecord>>,
}

impl SysSlotTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, mut rec: SysSlotRecord) -> Result<SysSlotRecord, SysSlotError> {
        if rec.key.trim().is_empty() || rec.cut_anchor_id.trim().is_empty() || rec.version == 0 {
            return Err(SysSlotError::InvalidRecord("slot key, cut_anchor_id, and positive version required"));
        }
        if let SlotEvidence::GasBoundaryRule1 { windows, min_quarter_bps, .. } = &rec.evidence {
            if let Some(actual_min) = windows
                .iter()
                .filter(|w| w.kind == WindowKind::Quarterly)
                .map(|w| w.coverage_bps)
                .min()
                && actual_min != *min_quarter_bps
            {
                return Err(SysSlotError::InvalidRecord(
                    "min_quarter_bps must equal minimum Quarterly window coverage_bps",
                ));
            }
        }
        if matches!(rec.state, SlotState::Active | SlotState::Provisional) {
            if let SlotEvidence::GasBoundaryRule1 { windows, .. } = &rec.evidence {
                let failing: Vec<String> = windows
                    .iter()
                    .filter(|w| !w.passes_d14_rule1())
                    .map(|w| format!("{}({}.{:02}%)", w.label, w.coverage_bps / 100, w.coverage_bps % 100))
                    .collect();
                if windows.is_empty() || !failing.is_empty() {
                    return Err(SysSlotError::CoverageInsufficient {
                        key: rec.key,
                        failing_windows: if failing.is_empty() { vec!["no_windows".into()] } else { failing },
                    });
                }
            }
        }
        if rec.slot == Some(SlotCode::SysGas2) && rec.state != SlotState::Demoted {
            if rec.state != SlotState::Provisional
                || !rec.attached_opens.iter().any(|o| o == "OPEN-VIKING-HEAT")
                || !rec.attached_opens.iter().any(|o| o == "OPEN-SYS-GAS-2-FALLBACK")
            {
                return Err(SysSlotError::InvalidRecord(
                    "SYS-GAS-2 must be provisional with OPEN-VIKING-HEAT and OPEN-SYS-GAS-2-FALLBACK attached",
                ));
            }
        }
        if rec.slot == Some(SlotCode::SysHyd1) {
            match &rec.evidence {
                SlotEvidence::ManufacturedHydraulic { gaslib_excluded: true, gaslib_open_id, .. }
                    if gaslib_open_id == "OPEN-017" => {}
                _ => return Err(SysSlotError::InvalidRecord("SYS-HYD-1 must record GasLib excluded pending OPEN-017")),
            }
        }
        let chain = self.history.entry(rec.key.clone()).or_default();
        if let Some(prev) = chain.last() {
            if rec.version <= prev.version {
                return Err(SysSlotError::EditNotSupersede {
                    key: rec.key,
                    existing_version: prev.version,
                    attempted_version: rec.version,
                });
            }
            if rec.supersedes.as_deref() != Some(prev.record_id.as_str()) {
                return Err(SysSlotError::InvalidRecord("superseding slot record must cite exact predecessor sys_ id"));
            }
        } else if rec.version != 1 || rec.supersedes.is_some() {
            return Err(SysSlotError::InvalidRecord("initial slot record must have version 1 and no predecessor"));
        }
        rec.digest = compute_slot_digest(&rec);
        rec.record_id = format!("sys_{}", &rec.digest.to_hex()[..16]);
        chain.push(rec.clone());
        Ok(rec)
    }

    #[must_use]
    pub fn latest(&self, key: &str) -> Option<&SysSlotRecord> {
        self.history.get(key).and_then(|v| v.last())
    }

    #[must_use]
    pub fn history_of(&self, key: &str) -> &[SysSlotRecord] {
        self.history.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    #[must_use]
    pub fn latest_public_rows(&self) -> Vec<PublicSlotSummary> {
        self.history.values().filter_map(|v| v.last().map(SysSlotRecord::public_render)).collect()
    }
}

/// Independent input offered to `GATE-SYS-01/M0/coverage` (`BD-087` AC #10).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateSys01CoverageInput {
    pub cut_anchor_id: String,
    pub candidate_commit: String,
    pub slot_key: String,
    pub bound_slot_record_id: String,
    pub bound_slot_version: u32,
    pub bd059_bcv_id: String,
    pub observed_min_quarter_bps: u32,
    pub b7_reference_min_bps: u32,
    /// `true` only when paired with direct BD-059 coverage witness (never bare `GATE-DATA-08` alone).
    pub includes_bd059_witness: bool,
    pub witness_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateSys01CoverageVerdict {
    pub stage: &'static str,
    pub slot_key: String,
    pub bound_slot_record_id: String,
    pub bound_slot_version: u32,
    pub cut_anchor_id: String,
    pub discrepancy_bps: u32,
    pub requires_supersession: bool,
    pub passed: bool,
    pub receipt_digest: Digest,
}

/// Evaluate `GATE-SYS-01/M0/coverage`: requires exact latest slot version, same cut, and
/// non-zero BD-059 witness (rejects bare `GATE-DATA-08` receipts offered alone).
pub fn evaluate_gate_sys01_m0_coverage(
    table: &SysSlotTable,
    input: &GateSys01CoverageInput,
) -> Result<GateSys01CoverageVerdict, SysSlotError> {
    if !input.includes_bd059_witness || input.bd059_bcv_id.trim().is_empty() || input.witness_digest.as_bytes() == &[0u8; 32] {
        return Err(SysSlotError::IneligibleCoverageWitness(
            "bare GATE-DATA-08 receipt is ineligible; direct BD-059 bcv_ witness required",
        ));
    }
    let Some(slot) = table.latest(&input.slot_key) else {
        return Err(SysSlotError::IneligibleCoverageWitness("referenced slot key not registered"));
    };
    if slot.version != input.bound_slot_version || slot.record_id != input.bound_slot_record_id {
        return Err(SysSlotError::IneligibleCoverageWitness("stale slot version or mismatched sys_ record_id"));
    }
    if input.candidate_commit.trim().is_empty() {
        return Err(SysSlotError::IneligibleCoverageWitness("candidate_commit must be non-empty"));
    }
    if !matches!(slot.state, SlotState::Active | SlotState::Provisional) {
        return Err(SysSlotError::IneligibleCoverageWitness(
            "only active or provisional slots are eligible for GATE-SYS-01/M0/coverage",
        ));
    }
    match &slot.evidence {
        SlotEvidence::GasBoundaryRule1 { bcv_id, b7_reference_min_bps, .. } => {
            if bcv_id != &input.bd059_bcv_id {
                return Err(SysSlotError::IneligibleCoverageWitness(
                    "bd059_bcv_id disagrees with slot GasBoundaryRule1 bcv_id",
                ));
            }
            if *b7_reference_min_bps != input.b7_reference_min_bps {
                return Err(SysSlotError::IneligibleCoverageWitness(
                    "b7_reference_min_bps disagrees with pinned slot evidence reference",
                ));
            }
        }
        _ => {
            return Err(SysSlotError::IneligibleCoverageWitness(
                "GATE-SYS-01/M0/coverage requires GasBoundaryRule1 slot evidence",
            ));
        }
    }
    if slot.cut_anchor_id != input.cut_anchor_id {
        return Err(SysSlotError::IneligibleCoverageWitness("coverage witness cut_anchor_id disagrees with slot cut"));
    }
    let discrepancy_bps = input.observed_min_quarter_bps.abs_diff(input.b7_reference_min_bps);
    let requires_supersession = discrepancy_bps > MAX_DISCREPANCY_BPS;
    let passed = !requires_supersession && input.observed_min_quarter_bps > D14_MIN_COVERAGE_BPS;
    let mut h = Hasher::new();
    h.update(b"fpline.gate_sys01.m0.coverage.v1\0");
    h.update(input.candidate_commit.as_bytes());
    h.update(input.cut_anchor_id.as_bytes());
    h.update(slot.record_id.as_bytes());
    h.update(input.bd059_bcv_id.as_bytes());
    h.update(input.witness_digest.as_bytes());
    h.update(&discrepancy_bps.to_le_bytes());
    Ok(GateSys01CoverageVerdict {
        stage: "GATE-SYS-01/M0/coverage",
        slot_key: input.slot_key.clone(),
        bound_slot_record_id: slot.record_id.clone(),
        bound_slot_version: slot.version,
        cut_anchor_id: input.cut_anchor_id.clone(),
        discrepancy_bps,
        requires_supersession,
        passed,
        receipt_digest: h.finalize(),
    })
}
