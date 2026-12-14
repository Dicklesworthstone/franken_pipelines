//! `BD-087` — Typed, append-only D-14 `SYS` slot designations (`sys_`) and
//! `GATE-SYS-01/M0/coverage` evaluator (§55.3, §50, B7 FINAL D-14).
//!
//! Records the five first-system slots (`SYS-GAS-1`, `SYS-GAS-2`, `SYS-HYD-1`,
//! `SYS-LIQ-1`, `SYS-LIQ-2`), the two demoted systems (`GTN`, `NBPL`), and
//! non-slot candidates (`Marketlink`). Enforces `FPLINE-REF-254` on promotion
//! of systems failing D-14 rule-1 coverage, `FPLINE-REF-108` on in-place edits
//! (requiring append-only supersession), and unnamed public rendering
//! (`OPEN-NAMING-PUBLIC` / `INV-RB-09`).

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_core::hash::{Hasher, keyed_hash};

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

/// Unnamed public summary obeying `OPEN-NAMING-PUBLIC` / `INV-RB-09` (no company names, CIDs,
/// internal keys, or unblinded digest bits).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicSlotSummary {
    pub record_id: String,
    pub slot: Option<SlotCode>,
    pub version: u32,
    pub state: SlotState,
    pub decision_class: String,
    pub attached_opens: Vec<String>,
    pub cut_anchor_id: String,
    pub public_digest: Digest,
}

impl SysSlotRecord {
    /// Render an unnamed public summary with a 256-bit caller-supplied blinding key so neither
    /// `record_id` nor `public_digest` exposes unblinded internal slot digest bits.
    pub fn public_render(&self, blinding_key: &[u8; 32]) -> Result<PublicSlotSummary, SysSlotError> {
        if blinding_key.iter().all(|&b| b == blinding_key[0]) {
            return Err(SysSlotError::InvalidRecord("blinding_key must have non-constant 256-bit entropy"));
        }
        validate_sys_slot_stateless(self)?;
        if self.digest.as_bytes() == &[0u8; 32]
            || self.digest != compute_slot_digest(self)
            || self.record_id != format!("sys_{}", &self.digest.to_hex()[..16])
        {
            return Err(SysSlotError::InvalidRecord("slot record must be frozen with unmodified canonical digest before public_render"));
        }
        let mut msg = Vec::with_capacity(29 + 32);
        msg.extend_from_slice(b"fpline.sys_slot.public_id.v1\0");
        msg.extend_from_slice(self.digest.as_bytes());
        let record_id = format!("sys_{}", &keyed_hash(blinding_key, &msg).to_hex()[..16]);
        let mut h = Hasher::new();
        h.update(b"fpline.sys_slot.public.v1\0");
        hash_len_str(&mut h, &record_id);
        hash_opt_str(&mut h, self.slot.map(SlotCode::as_str));
        h.update(&self.version.to_le_bytes());
        hash_len_str(&mut h, self.state.as_str());
        hash_len_str(&mut h, &self.decision_class);
        hash_len_str(&mut h, &self.cut_anchor_id);
        h.update(&(self.attached_opens.len() as u64).to_le_bytes());
        for o in &self.attached_opens {
            hash_len_str(&mut h, o);
        }
        Ok(PublicSlotSummary {
            record_id,
            slot: self.slot,
            version: self.version,
            state: self.state,
            decision_class: self.decision_class.clone(),
            attached_opens: self.attached_opens.clone(),
            cut_anchor_id: self.cut_anchor_id.clone(),
            public_digest: h.finalize(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SysSlotError {
    /// `FPLINE-REF-254`: system failed D-14 rule-1 coverage windows or ineligible provisional slot.
    CoverageInsufficient { key: String, failing_windows: Vec<String> },
    /// `FPLINE-REF-108`: attempted in-place edit instead of append-only supersession.
    EditNotSupersede { key: String, existing_version: u32, attempted_version: u32 },
    /// `FPLINE-REF-201`: malformed or missing required D-14 field / open tag / predecessor.
    InvalidRecord(&'static str),
    /// `FPLINE-REF-340` (`TermsUnresolved`): `SYS-HYD-1` GasLib exclusion / `OPEN-017` unresolved.
    TermsUnresolved(&'static str),
    /// `FPLINE-REF-561` (`StaleAnchor`): `GATE-SYS-01/M0/coverage` witness stale/wrong cut/ineligible.
    IneligibleCoverageWitness(&'static str),
}

impl SysSlotError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::CoverageInsufficient { .. } => 254,
            Self::EditNotSupersede { .. } => 108,
            Self::InvalidRecord(_) => 201,
            Self::TermsUnresolved(_) => 340,
            Self::IneligibleCoverageWitness(_) => 561,
        }
    }
}

fn hash_len_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn hash_opt_str(h: &mut Hasher, s: Option<&str>) {
    match s {
        Some(v) => { h.update(&[1]); hash_len_str(h, v); }
        None => { h.update(&[0]); }
    }
}

fn compute_slot_digest(rec: &SysSlotRecord) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.sys_slot.v3\0");
    hash_len_str(&mut h, &rec.key);
    hash_opt_str(&mut h, rec.slot.map(SlotCode::as_str));
    h.update(&rec.version.to_le_bytes());
    hash_opt_str(&mut h, rec.supersedes.as_deref());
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
            hash_opt_str(&mut h, fuel_excluded_reason.as_deref());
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

fn validate_sys_slot_stateless(rec: &SysSlotRecord) -> Result<(), SysSlotError> {
    let ok_tok = |s: &str| !s.trim().is_empty() && s == s.trim();
    if !ok_tok(&rec.key) || !ok_tok(&rec.internal_name) || !ok_tok(&rec.cut_anchor_id) || !ok_tok(&rec.decision_class) || rec.version == 0 {
        return Err(SysSlotError::InvalidRecord("trimmed key, internal_name, cut_anchor_id, decision_class, and positive version required"));
    }
    let (mut seen_cids, mut seen_opens) = (BTreeSet::new(), BTreeSet::new());
    for cid in &rec.internal_cids {
        if !ok_tok(cid) || !seen_cids.insert(cid.as_str()) { return Err(SysSlotError::InvalidRecord("internal_cids must be trimmed, non-empty, and unique")); }
    }
    for open_id in &rec.attached_opens {
        if !ok_tok(open_id) || !seen_opens.insert(open_id.as_str()) { return Err(SysSlotError::InvalidRecord("attached_opens must be trimmed, non-empty, and unique")); }
    }
    if matches!(rec.state, SlotState::Active | SlotState::Provisional | SlotState::Designated) && rec.slot.is_none() {
        return Err(SysSlotError::InvalidRecord("Active, Provisional, and Designated records require a SlotCode"));
    }
    if rec.state == SlotState::CandidateOnly && rec.slot.is_some() { return Err(SysSlotError::InvalidRecord("CandidateOnly records must have slot = None")); }
    if rec.state == SlotState::Provisional && rec.slot != Some(SlotCode::SysGas2) {
        return Err(SysSlotError::CoverageInsufficient { key: rec.key.clone(), failing_windows: vec!["provisional_only_allowed_for_SYS-GAS-2".into()] });
    }
    if rec.state == SlotState::Designated && rec.slot != Some(SlotCode::SysHyd1) {
        return Err(SysSlotError::InvalidRecord("Designated state is permitted only for SYS-HYD-1"));
    }
    match rec.slot {
        Some(SlotCode::SysGas1 | SlotCode::SysGas2) if !matches!(rec.evidence, SlotEvidence::GasBoundaryRule1 { .. }) => return Err(SysSlotError::InvalidRecord("gas slots require GasBoundaryRule1 evidence")),
        Some(SlotCode::SysLiq1 | SlotCode::SysLiq2) if !matches!(rec.evidence, SlotEvidence::LiquidsMonthlyRule3 { .. }) => return Err(SysSlotError::InvalidRecord("liquids slots require LiquidsMonthlyRule3 evidence")),
        Some(SlotCode::SysHyd1) if !matches!(rec.state, SlotState::Designated | SlotState::Demoted) => return Err(SysSlotError::InvalidRecord("SYS-HYD-1 may only be Designated or Demoted at M0")),
        Some(SlotCode::SysHyd1) if !matches!(rec.evidence, SlotEvidence::ManufacturedHydraulic { .. }) => return Err(SysSlotError::InvalidRecord("SYS-HYD-1 requires ManufacturedHydraulic evidence")),
        _ => {}
    }
    match &rec.evidence {
        SlotEvidence::GasBoundaryRule1 { bcv_id, windows, min_quarter_bps, .. } => {
            if !ok_tok(bcv_id) { return Err(SysSlotError::InvalidRecord("GasBoundaryRule1 requires trimmed non-empty bcv_id")); }
            let mut labels = BTreeSet::new();
            for w in windows {
                if !ok_tok(&w.label) || w.receipt_digest.as_bytes() == &[0u8; 32] || !labels.insert(w.label.as_str()) {
                    return Err(SysSlotError::InvalidRecord("coverage window requires trimmed unique label and non-zero receipt_digest"));
                }
            }
            let has_annual = windows.iter().any(|w| w.kind == WindowKind::Annual);
            let q_min = windows.iter().filter(|w| w.kind == WindowKind::Quarterly).map(|w| w.coverage_bps).min();
            if matches!(rec.state, SlotState::Active | SlotState::Provisional) {
                let Some(actual_min) = q_min else { return Err(SysSlotError::CoverageInsufficient { key: rec.key.clone(), failing_windows: vec!["no_quarterly_windows".into()] }); };
                if !has_annual { return Err(SysSlotError::CoverageInsufficient { key: rec.key.clone(), failing_windows: vec!["no_annual_windows".into()] }); }
                if actual_min != *min_quarter_bps { return Err(SysSlotError::InvalidRecord("min_quarter_bps must equal minimum Quarterly window coverage_bps")); }
                let failing: Vec<String> = windows.iter().filter(|w| !w.passes_d14_rule1()).map(|w| format!("{}({}.{:02}%)", w.label, w.coverage_bps / 100, w.coverage_bps % 100)).collect();
                if !failing.is_empty() { return Err(SysSlotError::CoverageInsufficient { key: rec.key.clone(), failing_windows: failing }); }
            } else if let Some(actual_min) = q_min {
                if actual_min != *min_quarter_bps { return Err(SysSlotError::InvalidRecord("min_quarter_bps must equal minimum Quarterly window coverage_bps")); }
            } else if windows.is_empty() || *min_quarter_bps != 0 {
                return Err(SysSlotError::InvalidRecord("annual-only Demoted/CandidateOnly record requires non-empty windows and min_quarter_bps == 0"));
            }
        }
        SlotEvidence::ManufacturedHydraulic { benchmark_nodes, scale_fixture_min_nodes, .. } if *benchmark_nodes == 0 || *scale_fixture_min_nodes == 0 => {
            return Err(SysSlotError::InvalidRecord("hydraulic benchmark requires positive node counts"));
        }
        SlotEvidence::LiquidsMonthlyRule3 { ka_gate, cadence_rule, evidence_digest } if !ok_tok(ka_gate) || !ok_tok(cadence_rule) || evidence_digest.as_bytes() == &[0u8; 32] => {
            return Err(SysSlotError::InvalidRecord("LiquidsMonthlyRule3 requires trimmed ka_gate, cadence_rule, and non-zero digest"));
        }
        _ => {}
    }
    if rec.slot == Some(SlotCode::SysHyd1) && !matches!(&rec.evidence, SlotEvidence::ManufacturedHydraulic { gaslib_excluded: true, gaslib_open_id, .. } if gaslib_open_id == "OPEN-017") {
        return Err(SysSlotError::TermsUnresolved("SYS-HYD-1 must record GasLib excluded pending OPEN-017"));
    }
    let valid_sup = |s: &str| s.len() == 20 && s.starts_with("sys_") && s[4..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if (rec.version == 1 && rec.supersedes.is_some()) || (rec.version >= 2 && !rec.supersedes.as_deref().is_some_and(valid_sup)) {
        return Err(SysSlotError::InvalidRecord("version 1 forbids supersedes; version >= 2 requires canonical sys_<16 lower hex> predecessor"));
    }
    if rec.slot == Some(SlotCode::SysGas2) {
        let has_heat = rec.attached_opens.iter().any(|o| o == "OPEN-VIKING-HEAT");
        let has_fb = rec.attached_opens.iter().any(|o| o == "OPEN-SYS-GAS-2-FALLBACK");
        match rec.state {
            SlotState::Provisional if has_heat && has_fb => {}
            SlotState::Active if rec.version >= 2 && !has_heat && !has_fb => {}
            SlotState::Demoted => {}
            _ => return Err(SysSlotError::InvalidRecord("SYS-GAS-2 requires Provisional with OPEN-VIKING-HEAT and OPEN-SYS-GAS-2-FALLBACK (or v>=2 Active promoted from Provisional once both are resolved)")),
        }
    }
    Ok(())
}

impl SysSlotTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, mut rec: SysSlotRecord) -> Result<SysSlotRecord, SysSlotError> {
        let ok_tok = |s: &str| !s.trim().is_empty() && s == s.trim();
        if !ok_tok(&rec.key) || rec.version == 0 {
            return Err(SysSlotError::InvalidRecord("trimmed key and positive version required"));
        }
        if let Some(prev) = self.history.get(&rec.key).and_then(|c| c.last())
            && rec.version <= prev.version
        {
            return Err(SysSlotError::EditNotSupersede { key: rec.key, existing_version: prev.version, attempted_version: rec.version });
        }
        validate_sys_slot_stateless(&rec)?;
        let prev_state = if let Some(prev) = self.history.get(&rec.key).and_then(|c| c.last()) {
            if prev.version.checked_add(1) != Some(rec.version) {
                return Err(SysSlotError::InvalidRecord("superseding slot version must increment by exactly 1"));
            }
            if rec.slot != prev.slot {
                return Err(SysSlotError::InvalidRecord("superseding slot record must preserve SlotCode"));
            }
            if rec.supersedes.as_deref() != Some(prev.record_id.as_str()) {
                return Err(SysSlotError::InvalidRecord("superseding slot record must cite exact predecessor sys_ id"));
            }
            Some(prev.state)
        } else if rec.version != 1 {
            return Err(SysSlotError::InvalidRecord("initial slot record must have version 1 and no predecessor"));
        } else {
            None
        };
        if rec.slot == Some(SlotCode::SysGas2)
            && rec.state == SlotState::Active
            && !matches!(prev_state, Some(SlotState::Provisional | SlotState::Active))
        {
            return Err(SysSlotError::InvalidRecord("SYS-GAS-2 Active promotion requires a Provisional or Active predecessor"));
        }
        if let Some(code) = rec.slot
            && matches!(rec.state, SlotState::Active | SlotState::Provisional | SlotState::Designated)
            && self.history.iter().any(|(k, v)| k != &rec.key && v.last().is_some_and(|l| l.slot == Some(code) && matches!(l.state, SlotState::Active | SlotState::Provisional | SlotState::Designated)))
        {
            return Err(SysSlotError::InvalidRecord("slot code is already occupied by another active/provisional/designated key"));
        }
        rec.digest = compute_slot_digest(&rec);
        rec.record_id = format!("sys_{}", &rec.digest.to_hex()[..16]);
        self.history.entry(rec.key.clone()).or_default().push(rec.clone());
        Ok(rec)
    }

    #[must_use]
    pub fn latest(&self, key: &str) -> Option<&SysSlotRecord> {
        self.history.get(key).and_then(|v| v.last())
    }

    /// Resolve a respondent against the latest decision in each chain at
    /// this table's cut. An ambiguous assignment cannot fall back to CID.
    pub fn filing_slot(&self, cid: &str) -> Result<Option<SlotCode>, SysSlotError> {
        let mut result = None;
        for row in self.history.values().filter_map(|chain| chain.last()) {
            if matches!(row.state, SlotState::Active | SlotState::Provisional | SlotState::Designated)
                && row.internal_cids.iter().any(|member| member == cid) {
                if result.is_some() {
                    return Err(SysSlotError::InvalidRecord("ambiguous filing respondent slot"));
                }
                result = row.slot;
            }
        }
        Ok(result)
    }

    #[must_use]
    pub fn history_of(&self, key: &str) -> &[SysSlotRecord] {
        self.history.get(key).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn latest_public_rows(&self, blinding_key: &[u8; 32]) -> Result<Vec<PublicSlotSummary>, SysSlotError> {
        if blinding_key.iter().all(|&b| b == blinding_key[0]) {
            return Err(SysSlotError::InvalidRecord("blinding_key must have non-constant 256-bit entropy"));
        }
        let mut rows = Vec::with_capacity(self.history.len());
        for v in self.history.values() {
            if let Some(last) = v.last() {
                rows.push(last.public_render(blinding_key)?);
            }
        }
        rows.sort_by(|a, b| a.record_id.cmp(&b.record_id));
        Ok(rows)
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
    h.update(b"fpline.gate_sys01.m0.coverage.v2\0");
    hash_len_str(&mut h, &input.candidate_commit);
    hash_len_str(&mut h, &input.cut_anchor_id);
    hash_len_str(&mut h, &input.slot_key);
    hash_len_str(&mut h, &slot.record_id);
    h.update(&slot.version.to_le_bytes());
    hash_len_str(&mut h, &input.bd059_bcv_id);
    h.update(input.witness_digest.as_bytes());
    h.update(&input.observed_min_quarter_bps.to_le_bytes());
    h.update(&input.b7_reference_min_bps.to_le_bytes());
    h.update(&discrepancy_bps.to_le_bytes());
    h.update(&[u8::from(requires_supersession), u8::from(passed)]);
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
