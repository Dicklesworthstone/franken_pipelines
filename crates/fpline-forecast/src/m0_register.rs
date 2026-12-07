//! `BD-095` — M0 T-1 and 1 July 2027 ceiling nowcast registration batch, pinned per-family receipt
//! policies, `BDF-070` GTN XPress holdout exclusions, `RM26-6` exact oil-index multiplier &
//! `18 CFR 342.3` hundredth-of-a-cent ceiling nowcast arithmetic (`KA-RB-02/M0/ceiling-nowcast`),
//! and distinct-reviewer `GATE-CORE-12/M0/internal` opening audit.
//!
//! Pure Rust (`#![forbid(unsafe_code)]`, zero external deps beyond `fpline-core` per rule L-1).

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_core::hash::Hasher;

use crate::ledger::{
    BlindedCommitment, BlindingNonce, ForecastRegistration, IndependentTimeReceipt,
};
use crate::real_lane::{MULTIPLIER_SCALE, div_round_half_to_even};
use crate::receipt_verify::{ReceiptSignatureVerifier, verify_receipt_strict};

/// UTC Unix seconds for `2027-02-26T00:00:00Z` (M0 end cutoff under P-14 00:00 UTC rule).
pub const M0_END_CUTOFF_2027_02_26_UTC: i64 = 1_803_600_000;
/// `RM26-6` (195 FERC ¶61,062) oil-index adder `-0.0055` expressed in millionths (`-5_500`).
pub const RM26_6_ADDER_MILLIONTHS: i128 = -5_500;
/// Canonical docket for the `BDF-070` / `MOR C087` GTN XPress holdout items.
pub const GTN_XPRESS_DOCKET: &str = "CP22-2-000";

fn hash_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn hash_opt_i64(h: &mut Hasher, v: Option<i64>) {
    match v {
        Some(n) => {
            h.update(&[1]);
            h.update(&n.to_le_bytes());
        }
        None => { h.update(&[0]); }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum M0TargetFamily {
    T1Page700,
    T1Page520,
    July2027Multiplier,
    SysLiq2July2027Ceiling,
}

impl M0TargetFamily {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::T1Page700 => "t1.page700",
            Self::T1Page520 => "t1.page520",
            Self::July2027Multiplier => "july2027.multiplier",
            Self::SysLiq2July2027Ceiling => "july2027.sys_liq_2.ceiling",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PinnedReceiptAuthority {
    Rfc3161Tsa {
        authority_id: String,
        policy_oid_der: Vec<u8>,
        trust_anchor_digest: Digest,
    },
    TransparencyLog {
        log_id: String,
        trust_anchor_digest: Digest,
        checkpoint_root_digest: Digest,
    },
}

/// Receipt policy pinned before a family's first registration (`BD-095` AC #1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FamilyReceiptPolicy {
    pub policy_id: String,
    pub family: M0TargetFamily,
    pub pinned_at_unix_secs: i64,
    pub authority: PinnedReceiptAuthority,
    pub policy_digest: Digest,
}

impl FamilyReceiptPolicy {
    pub fn pin(
        policy_id: impl Into<String>,
        family: M0TargetFamily,
        pinned_at_unix_secs: i64,
        authority: PinnedReceiptAuthority,
    ) -> Result<Self, M0RegisterError> {
        let policy_id = policy_id.into();
        if policy_id.trim().is_empty() || pinned_at_unix_secs <= 0 {
            return Err(M0RegisterError::InvalidInput(
                "receipt policy requires non-empty policy_id and positive pinned_at_unix_secs",
            ));
        }
        match &authority {
            PinnedReceiptAuthority::Rfc3161Tsa {
                authority_id,
                policy_oid_der,
                trust_anchor_digest,
            } => {
                if authority_id.trim().is_empty()
                    || policy_oid_der.is_empty()
                    || trust_anchor_digest.as_bytes() == &[0u8; 32]
                {
                    return Err(M0RegisterError::InvalidInput(
                        "RFC 3161 pinned policy requires authority_id, policy_oid_der, and non-zero trust_anchor_digest",
                    ));
                }
            }
            PinnedReceiptAuthority::TransparencyLog {
                log_id,
                trust_anchor_digest,
                checkpoint_root_digest,
            } => {
                if log_id.trim().is_empty()
                    || trust_anchor_digest.as_bytes() == &[0u8; 32]
                    || checkpoint_root_digest.as_bytes() == &[0u8; 32]
                {
                    return Err(M0RegisterError::InvalidInput(
                        "transparency-log pinned policy requires log_id and non-zero anchor & checkpoint digests",
                    ));
                }
            }
        }
        let mut h = Hasher::new();
        h.update(b"fpline.bd095.receipt_policy.v1\0");
        hash_str(&mut h, &policy_id);
        hash_str(&mut h, family.as_str());
        h.update(&pinned_at_unix_secs.to_le_bytes());
        match &authority {
            PinnedReceiptAuthority::Rfc3161Tsa {
                authority_id,
                policy_oid_der,
                trust_anchor_digest,
            } => {
                h.update(&[1]);
                hash_str(&mut h, authority_id);
                h.update(&(policy_oid_der.len() as u64).to_le_bytes());
                h.update(policy_oid_der);
                h.update(trust_anchor_digest.as_bytes());
            }
            PinnedReceiptAuthority::TransparencyLog {
                log_id,
                trust_anchor_digest,
                checkpoint_root_digest,
            } => {
                h.update(&[2]);
                hash_str(&mut h, log_id);
                h.update(trust_anchor_digest.as_bytes());
                h.update(checkpoint_root_digest.as_bytes());
            }
        }
        Ok(Self {
            policy_id,
            family,
            pinned_at_unix_secs,
            authority,
            policy_digest: h.finalize(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum M0RegisterError {
    /// `FPLINE-REF-201`: malformed policy, opening, or arithmetic input.
    InvalidInput(&'static str),
    /// `FPLINE-REF-208`: information cutoff contaminated (`>= effective_cutoff`).
    InformationLookahead(&'static str),
    /// `FPLINE-REF-255`: hindcast (`HC-XPRESS-2024`) offered as prospective skill.
    HindcastAsSkill(&'static str),
    /// `FPLINE-REF-505`: exact `i128` arithmetic overflow.
    ArithmeticOverflow,
    /// `FPLINE-REF-560`: canonical target key reused with changed commitment/policy payload.
    KeyConflict { target_key: String },
    /// `FPLINE-REF-608`: receipt unverifiable, policy mismatch, or latest defensible time `>= cutoff`.
    ReceiptRejected(&'static str),
}

impl M0RegisterError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::InvalidInput(_) => 201,
            Self::InformationLookahead(_) => 208,
            Self::HindcastAsSkill(_) => 255,
            Self::ArithmeticOverflow => 505,
            Self::KeyConflict { .. } => 560,
            Self::ReceiptRejected(_) => 608,
        }
    }
}

/// Exact `RM26-6` (195 FERC ¶61,062) oil-index multiplier in millionths (`6` decimals):
/// `I_y = round_half_to_even(ppi_prev / ppi_prev2 * 1_000_000) + RM26_6_ADDER_MILLIONTHS`.
/// `ppi_prev` and `ppi_prev2` must share the same positive integer scale (e.g. tenths `2781`, `2628`).
pub fn compute_rm26_6_multiplier_millionths(
    ppi_prev_scaled: i128,
    ppi_prev2_scaled: i128,
) -> Result<u64, M0RegisterError> {
    if ppi_prev_scaled <= 0 || ppi_prev2_scaled <= 0 {
        return Err(M0RegisterError::InvalidInput("PPI-FG operands must be strictly positive"));
    }
    let num = ppi_prev_scaled
        .checked_mul(MULTIPLIER_SCALE)
        .ok_or(M0RegisterError::ArithmeticOverflow)?;
    let ratio = div_round_half_to_even(num, ppi_prev2_scaled)
        .ok_or(M0RegisterError::ArithmeticOverflow)?;
    let adjusted = ratio
        .checked_add(RM26_6_ADDER_MILLIONTHS)
        .ok_or(M0RegisterError::ArithmeticOverflow)?;
    if adjusted <= 0 {
        return Err(M0RegisterError::InvalidInput("resulting oil-index multiplier must be positive"));
    }
    u64::try_from(adjusted).map_err(|_| M0RegisterError::ArithmeticOverflow)
}

/// Exact `18 CFR 342.3(d)(1),(d)(3)` oil tariff ceiling arithmetic rounded to the nearest
/// hundredth of a cent (`$0.0001` = `1` unit; e.g. `139.06¢` is `13_906`).
pub fn compute_ceiling_hundredths_cent(
    prev_ceiling_hundredths_cent: i128,
    multiplier_millionths: u64,
) -> Result<i128, M0RegisterError> {
    if prev_ceiling_hundredths_cent <= 0 || multiplier_millionths == 0 {
        return Err(M0RegisterError::InvalidInput(
            "previous ceiling and multiplier must be strictly positive",
        ));
    }
    let scaled = prev_ceiling_hundredths_cent
        .checked_mul(i128::from(multiplier_millionths))
        .ok_or(M0RegisterError::ArithmeticOverflow)?;
    div_round_half_to_even(scaled, MULTIPLIER_SCALE).ok_or(M0RegisterError::ArithmeticOverflow)
}

/// Three canonical undefined GTN XPress items held out of M0 T-1 and all prospective counts (`BDF-070`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GtnXpressHoldout {
    pub item_key: String,
    pub station_or_scope: String,
    pub docket: String,
    pub certificated_hp: Option<u32>,
    pub form2_2025_p508_hp: Option<u32>,
    pub status: &'static str,
    pub reason: String,
}

/// Return the three canonical `BDF-070` / `MOR C087` GTN XPress holdout records (`CP22-2-000`).
#[must_use]
pub fn canonical_gtn_xpress_holdouts() -> [GtnXpressHoldout; 3] {
    [
        GtnXpressHoldout {
            item_key: "gtn.xpress.athol_hp".into(),
            station_or_scope: "Athol Compressor Station (p.508 HP 49,300 vs certificated 58,470)".into(),
            docket: GTN_XPRESS_DOCKET.into(),
            certificated_hp: Some(58_470),
            form2_2025_p508_hp: Some(49_300),
            status: "not_registered{spec_unreviewed}",
            reason: "BDF-070: held out until explicit target, owner, provenance, and D-26 eligibility exist".into(),
        },
        GtnXpressHoldout {
            item_key: "gtn.xpress.starbuck_hp".into(),
            station_or_scope: "Starbuck Compressor Station (p.508 HP 53,800 vs certificated 86,640)".into(),
            docket: GTN_XPRESS_DOCKET.into(),
            certificated_hp: Some(86_640),
            form2_2025_p508_hp: Some(53_800),
            status: "not_registered{spec_unreviewed}",
            reason: "BDF-070: held out until explicit target, owner, provenance, and D-26 eligibility exist".into(),
        },
        GtnXpressHoldout {
            item_key: "gtn.xpress.kent_hp".into(),
            station_or_scope: "Kent Compressor Station (p.508 HP 47,900 vs certificated 57,070; NGA §4 cost allocation deferred)".into(),
            docket: GTN_XPRESS_DOCKET.into(),
            certificated_hp: Some(57_070),
            form2_2025_p508_hp: Some(47_900),
            status: "not_registered{spec_unreviewed}",
            reason: "BDF-070: held out until explicit target, owner, provenance, and D-26 eligibility exist; no April 2027 filing resolves existing-shipper allocation".into(),
        },
    ]
}

/// Guard rejecting attempts to count `HC-XPRESS-2024` (or any hindcast) as prospective skill (`FPLINE-REF-255`).
pub fn reject_hindcast_as_prospective_skill(
    target_key: &str,
    is_hindcast: bool,
) -> Result<(), M0RegisterError> {
    if is_hindcast || target_key.contains("HC-XPRESS-2024") {
        return Err(M0RegisterError::HindcastAsSkill(
            "FPLINE-REF-255: HC-XPRESS-2024 / hindcast items cannot be counted as prospective skill",
        ));
    }
    Ok(())
}

/// Per-target registration entry recorded inside the `BD-095` batch manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchRegistrationEntry {
    pub target_key: String,
    pub registration_id: String,
    pub family: M0TargetFamily,
    pub policy_digest: Digest,
    pub commitment_digest: Digest,
    pub receipt_digest: Digest,
    pub latest_defensible_receipt_unix_secs: i64,
    pub effective_cutoff_unix_secs: i64,
    pub information_cutoff_unix_secs: i64,
    pub model_spec_digest: Digest,
    pub is_nowcast: bool,
}

/// Explicit exclusion recorded on a missed cutoff (`608`) or held-out undefined item (`BDF-070`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchExclusion {
    pub target_key: String,
    pub family: M0TargetFamily,
    pub refusal_code: Option<u16>,
    pub reason: String,
    pub evidence_digest: Digest,
}

/// Unnamed public commitment proof entry (`OPEN-NAMING-PUBLIC`: `cmt` and non-identifying proof only).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicCommitmentRow {
    pub registration_id: String,
    pub family: M0TargetFamily,
    pub policy_digest: Digest,
    pub commitment_digest: Digest,
    pub receipt_digest: Digest,
    pub latest_defensible_receipt_unix_secs: i64,
    pub effective_cutoff_unix_secs: i64,
    pub is_nowcast: bool,
}

/// Input submitted to `M0RegistrationBatch::register_verified`.
#[derive(Clone, Debug)]
pub struct M0Submission<'a> {
    pub target_key: &'a str,
    pub family: M0TargetFamily,
    pub commitment: &'a BlindedCommitment,
    pub receipt: &'a IndependentTimeReceipt,
    pub information_cutoff_unix_secs: i64,
    pub earliest_verifiable_disclosure_unix_secs: i64,
    /// Optional earlier derived-target cutoff (e.g. BLS Jan 2027 release of Dec 2026 PPI-FG).
    pub extra_cutoff_unix_secs: Option<i64>,
    pub is_hindcast: bool,
    pub model_spec_digest: Digest,
}

/// Internal opening packet supplied to an independent reviewer for `GATE-CORE-12/M0/internal`.
#[derive(Clone, Debug)]
pub struct InternalOpeningPacket<'a> {
    pub target_key: &'a str,
    pub registrar_principal: &'a str,
    pub registration: &'a ForecastRegistration,
    pub commitment: &'a BlindedCommitment,
    pub nonce: BlindingNonce,
    pub receipt: &'a IndependentTimeReceipt,
}

/// Deterministic verdict emitted by `GATE-CORE-12/M0/internal` (`class = pass`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateCore12InternalAudit {
    pub stage: &'static str,
    pub reviewer_principal: String,
    pub total_registered: usize,
    pub verified_external_receipts: usize,
    pub nowcast_count: usize,
    pub counted_prospective_count: usize,
    pub holdout_count: usize,
    pub excluded_missed_cutoff_count: usize,
    pub passed: bool,
    pub manifest_digest: Digest,
}

fn check_policy_match(
    policy: &FamilyReceiptPolicy,
    authority_or_log: &str,
    trust_anchor: Digest,
    policy_oid_der: Option<&[u8]>,
    latest_receipt_ts: i64,
) -> Result<(), M0RegisterError> {
    if latest_receipt_ts < policy.pinned_at_unix_secs {
        return Err(M0RegisterError::ReceiptRejected(
            "receipt predates pinned family receipt policy (policy must be pinned before registration)",
        ));
    }
    match &policy.authority {
        PinnedReceiptAuthority::Rfc3161Tsa {
            authority_id,
            policy_oid_der: expected_oid,
            trust_anchor_digest,
        } => {
            if authority_id != authority_or_log
                || *trust_anchor_digest != trust_anchor
                || policy_oid_der != Some(expected_oid.as_slice())
            {
                return Err(M0RegisterError::ReceiptRejected(
                    "RFC 3161 receipt authority, trust anchor, or policy OID does not match pinned family policy",
                ));
            }
        }
        PinnedReceiptAuthority::TransparencyLog {
            log_id,
            trust_anchor_digest,
            ..
        } => {
            if log_id != authority_or_log
                || *trust_anchor_digest != trust_anchor
                || policy_oid_der.is_some()
            {
                return Err(M0RegisterError::ReceiptRejected(
                    "transparency-log receipt log_id or trust anchor does not match pinned family policy",
                ));
            }
        }
    }
    Ok(())
}

/// Append-only M0 registration batch (`BD-095`).
#[derive(Clone, Debug)]
pub struct M0RegistrationBatch {
    policies: BTreeMap<M0TargetFamily, FamilyReceiptPolicy>,
    registrations: BTreeMap<String, BatchRegistrationEntry>,
    exclusions: BTreeMap<String, BatchExclusion>,
    holdouts: [GtnXpressHoldout; 3],
    holdout_keys: BTreeSet<String>,
}

impl Default for M0RegistrationBatch {
    fn default() -> Self {
        Self::new()
    }
}

impl M0RegistrationBatch {
    #[must_use]
    pub fn new() -> Self {
        let holdouts = canonical_gtn_xpress_holdouts();
        let holdout_keys = holdouts.iter().map(|h| h.item_key.clone()).collect();
        Self {
            policies: BTreeMap::new(),
            registrations: BTreeMap::new(),
            exclusions: BTreeMap::new(),
            holdouts,
            holdout_keys,
        }
    }

    pub fn pin_policy(&mut self, policy: FamilyReceiptPolicy) -> Result<(), M0RegisterError> {
        if let Some(prev) = self.policies.get(&policy.family) {
            if prev == &policy {
                return Ok(());
            }
            return Err(M0RegisterError::KeyConflict {
                target_key: format!("policy:{}", policy.family.as_str()),
            });
        }
        self.policies.insert(policy.family, policy);
        Ok(())
    }

    /// Register one nonce-blinded M0 target against its pinned family receipt policy.
    /// Rejects `BDF-070` GTN XPress holdout keys, `HC-XPRESS-2024` hindcasts (`255`), missing
    /// policy, unverified signatures (`608`), and late receipts (`>= min(cutoffs)`, recording an
    /// explicit `608` exclusion without back-dating).
    pub fn register_verified(
        &mut self,
        sub: &M0Submission<'_>,
        sig_verifier: &dyn ReceiptSignatureVerifier,
    ) -> Result<BatchRegistrationEntry, M0RegisterError> {
        if sub.target_key.trim().is_empty()
            || sub.information_cutoff_unix_secs <= 0
            || sub.earliest_verifiable_disclosure_unix_secs <= 0
            || sub.extra_cutoff_unix_secs.is_some_and(|c| c <= 0)
            || sub.model_spec_digest.as_bytes() == &[0u8; 32]
        {
            return Err(M0RegisterError::InvalidInput(
                "submission requires target_key, positive timestamps, and non-zero model_spec_digest",
            ));
        }
        reject_hindcast_as_prospective_skill(sub.target_key, sub.is_hindcast)?;
        if self.holdout_keys.contains(sub.target_key) {
            return Err(M0RegisterError::InvalidInput(
                "BDF-070: GTN XPress undefined item is held out of T-1 registration (not_registered{spec_unreviewed})",
            ));
        }
        if self.exclusions.contains_key(sub.target_key) {
            return Err(M0RegisterError::KeyConflict {
                target_key: sub.target_key.to_owned(),
            });
        }
        let policy = self.policies.get(&sub.family).ok_or(M0RegisterError::InvalidInput(
            "family receipt policy must be pinned before first registration (BD-095 AC #1)",
        ))?;
        let mut effective_cutoff = M0_END_CUTOFF_2027_02_26_UTC
            .min(sub.earliest_verifiable_disclosure_unix_secs);
        if let Some(extra) = sub.extra_cutoff_unix_secs {
            effective_cutoff = effective_cutoff.min(extra);
        }
        if sub.information_cutoff_unix_secs >= effective_cutoff {
            return Err(M0RegisterError::InformationLookahead(
                "information_cutoff_unix_secs must strictly precede effective cutoff (FPLINE-REF-208)",
            ));
        }
        let att = verify_receipt_strict(sub.receipt, sub.commitment, sig_verifier)
            .map_err(|_| M0RegisterError::ReceiptRejected("strict external receipt verification failed"))?;
        check_policy_match(
            policy,
            &att.authority_or_log_id,
            att.trust_anchor_digest,
            att.policy_oid_der.as_deref(),
            att.latest_defensible_unix_secs,
        )?;
        if att.latest_defensible_unix_secs >= effective_cutoff {
            if self.registrations.contains_key(sub.target_key) {
                return Err(M0RegisterError::KeyConflict {
                    target_key: sub.target_key.to_owned(),
                });
            }
            self.exclusions.entry(sub.target_key.to_owned()).or_insert(BatchExclusion {
                target_key: sub.target_key.to_owned(),
                family: sub.family,
                refusal_code: Some(608),
                reason: format!(
                    "latest defensible receipt {} >= effective cutoff {}",
                    att.latest_defensible_unix_secs, effective_cutoff
                ),
                evidence_digest: att.proof_digest,
            });
            return Err(M0RegisterError::ReceiptRejected(
                "FPLINE-REF-608: receipt latest defensible time missed per-target cutoff; recorded in exclusion manifest",
            ));
        }
        let entry = BatchRegistrationEntry {
            target_key: sub.target_key.to_owned(),
            registration_id: sub.commitment.registration_id.clone(),
            family: sub.family,
            policy_digest: policy.policy_digest,
            commitment_digest: att.commitment_digest,
            receipt_digest: att.proof_digest,
            latest_defensible_receipt_unix_secs: att.latest_defensible_unix_secs,
            effective_cutoff_unix_secs: effective_cutoff,
            information_cutoff_unix_secs: sub.information_cutoff_unix_secs,
            model_spec_digest: sub.model_spec_digest,
            is_nowcast: true,
        };
        if let Some(prev) = self.registrations.get(sub.target_key) {
            if prev == &entry {
                return Ok(prev.clone());
            }
            return Err(M0RegisterError::KeyConflict {
                target_key: sub.target_key.to_owned(),
            });
        }
        self.registrations.insert(sub.target_key.to_owned(), entry.clone());
        Ok(entry)
    }

    #[must_use]
    pub fn holdouts(&self) -> &[GtnXpressHoldout; 3] {
        &self.holdouts
    }

    #[must_use]
    pub fn exclusions(&self) -> Vec<&BatchExclusion> {
        self.exclusions.values().collect()
    }

    /// Unnamed public manifest sorted by opaque `registration_id` (`OPEN-NAMING-PUBLIC`).
    #[must_use]
    pub fn public_manifest(&self) -> Vec<PublicCommitmentRow> {
        let mut rows: Vec<PublicCommitmentRow> = self
            .registrations
            .values()
            .map(|e| PublicCommitmentRow {
                registration_id: e.registration_id.clone(),
                family: e.family,
                policy_digest: e.policy_digest,
                commitment_digest: e.commitment_digest,
                receipt_digest: e.receipt_digest,
                latest_defensible_receipt_unix_secs: e.latest_defensible_receipt_unix_secs,
                effective_cutoff_unix_secs: e.effective_cutoff_unix_secs,
                is_nowcast: e.is_nowcast,
            })
            .collect();
        rows.sort_by(|a, b| a.registration_id.cmp(&b.registration_id));
        rows
    }

    #[must_use]
    pub fn manifest_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.bd095.manifest.v1\0");
        h.update(&(self.policies.len() as u64).to_le_bytes());
        for (fam, pol) in &self.policies {
            hash_str(&mut h, fam.as_str());
            h.update(pol.policy_digest.as_bytes());
        }
        h.update(&(self.registrations.len() as u64).to_le_bytes());
        for e in self.registrations.values() {
            hash_str(&mut h, &e.target_key);
            hash_str(&mut h, &e.registration_id);
            hash_str(&mut h, e.family.as_str());
            h.update(e.policy_digest.as_bytes());
            h.update(e.commitment_digest.as_bytes());
            h.update(e.receipt_digest.as_bytes());
            h.update(&e.latest_defensible_receipt_unix_secs.to_le_bytes());
            h.update(&e.effective_cutoff_unix_secs.to_le_bytes());
            h.update(&e.information_cutoff_unix_secs.to_le_bytes());
            h.update(e.model_spec_digest.as_bytes());
            h.update(&[u8::from(e.is_nowcast)]);
        }
        h.update(&(self.exclusions.len() as u64).to_le_bytes());
        for ex in self.exclusions.values() {
            hash_str(&mut h, &ex.target_key);
            hash_str(&mut h, ex.family.as_str());
            hash_opt_i64(&mut h, ex.refusal_code.map(i64::from));
            hash_str(&mut h, &ex.reason);
            h.update(ex.evidence_digest.as_bytes());
        }
        h.finalize()
    }

    /// Run `GATE-CORE-12/M0/internal` (class `pass`): requires a reviewer principal distinct from
    /// every registrar principal, opens and recomputes every commitment with its blinding nonce,
    /// re-verifies every external receipt under its pinned policy, and asserts `0` counted M0 rows.
    pub fn audit_gate_core_12_m0_internal(
        &self,
        reviewer_principal: &str,
        openings: &[InternalOpeningPacket<'_>],
        sig_verifier: &dyn ReceiptSignatureVerifier,
    ) -> Result<GateCore12InternalAudit, M0RegisterError> {
        let reviewer = reviewer_principal.trim();
        if reviewer.is_empty() {
            return Err(M0RegisterError::InvalidInput("reviewer_principal must not be empty"));
        }
        let mut by_key: BTreeMap<&str, &InternalOpeningPacket<'_>> = BTreeMap::new();
        for pkt in openings {
            if pkt.registrar_principal.trim().is_empty() {
                return Err(M0RegisterError::InvalidInput("registrar_principal must not be empty"));
            }
            if pkt.registrar_principal.trim() == reviewer
                || pkt.registration.author_principal.trim() == reviewer
            {
                return Err(M0RegisterError::InvalidInput(
                    "GATE-CORE-12/M0/internal requires reviewer principal distinct from registrar and author",
                ));
            }
            if by_key.insert(pkt.target_key, pkt).is_some() {
                return Err(M0RegisterError::InvalidInput("duplicate opening packet target_key"));
            }
        }
        let mut verified = 0usize;
        let mut nowcasts = 0usize;
        let mut counted = 0usize;
        for (key, entry) in &self.registrations {
            let Some(pkt) = by_key.get(key.as_str()) else {
                continue;
            };
            let Some(policy) = self.policies.get(&entry.family) else {
                continue;
            };
            if pkt.commitment.commitment_digest != entry.commitment_digest {
                continue;
            }
            if pkt.commitment.verify_reveal(pkt.registration, pkt.nonce).is_err() {
                continue;
            }
            let Ok(att) = verify_receipt_strict(pkt.receipt, pkt.commitment, sig_verifier) else {
                continue;
            };
            if att.proof_digest != entry.receipt_digest
                || check_policy_match(
                    policy,
                    &att.authority_or_log_id,
                    att.trust_anchor_digest,
                    att.policy_oid_der.as_deref(),
                    att.latest_defensible_unix_secs,
                )
                .is_err()
                || att.latest_defensible_unix_secs >= entry.effective_cutoff_unix_secs
            {
                continue;
            }
            verified += 1;
            if pkt.registration.is_nowcast_at_issue && entry.is_nowcast {
                nowcasts += 1;
            } else {
                counted += 1;
            }
        }
        let total = self.registrations.len();
        let passed = total > 0 && verified == total && counted == 0 && nowcasts == total;
        Ok(GateCore12InternalAudit {
            stage: "GATE-CORE-12/M0/internal",
            reviewer_principal: reviewer.to_owned(),
            total_registered: total,
            verified_external_receipts: verified,
            nowcast_count: nowcasts,
            counted_prospective_count: counted,
            holdout_count: self.holdouts.len(),
            excluded_missed_cutoff_count: self.exclusions.len(),
            passed,
            manifest_digest: self.manifest_digest(),
        })
    }
}
