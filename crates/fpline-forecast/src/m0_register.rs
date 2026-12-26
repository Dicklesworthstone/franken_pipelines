//! `BD-095` — M0 T-1 and 1 July 2027 ceiling nowcast registration batch, pinned per-family receipt
//! policies, `BDF-070` GTN XPress holdout exclusions, `RM26-6` exact oil-index multiplier &
//! `18 CFR 342.3` hundredth-of-a-cent ceiling nowcast arithmetic (`KA-RB-02/M0/ceiling-nowcast`),
//! and distinct-reviewer `GATE-CORE-12/M0/internal` opening audit.
//!
//! Pure Rust (`#![forbid(unsafe_code)]`, zero external deps beyond `fpline-core` per rule L-1).

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};

use crate::ledger::{
    BlindedCommitment, BlindingNonce, ForecastEstimand, ForecastRegistration,
    IndependentTimeReceipt, TimeReceiptKind,
};
use crate::real_lane::MULTIPLIER_SCALE;
use crate::receipt_verify::{
    ReceiptSignatureVerifier, VerifiedReceiptAttestation, validate_der_oid, verify_receipt_strict,
};

/// UTC Unix seconds for `2027-02-26T00:00:00Z` (M0 end cutoff under P-14 00:00 UTC rule).
pub const M0_END_CUTOFF_2027_02_26_UTC: i64 = 1_803_600_000;
pub const CEILING_NOWCAST_STAGE: &str = "KA-RB-02/M0/ceiling-nowcast";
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
        if policy_id.trim().is_empty() || policy_id != policy_id.trim() || pinned_at_unix_secs <= 0 {
            return Err(M0RegisterError::InvalidInput(
                "receipt policy requires trimmed non-empty policy_id and positive pinned_at_unix_secs",
            ));
        }
        match &authority {
            PinnedReceiptAuthority::Rfc3161Tsa {
                authority_id,
                policy_oid_der,
                trust_anchor_digest,
            } => {
                if authority_id.trim().is_empty()
                    || authority_id != authority_id.trim()
                    || validate_der_oid(policy_oid_der).is_err()
                    || trust_anchor_digest.as_bytes() == &[0u8; 32]
                {
                    return Err(M0RegisterError::InvalidInput(
                        "RFC 3161 pinned policy requires trimmed authority_id, canonical DER policy_oid_der, and non-zero trust_anchor_digest",
                    ));
                }
            }
            PinnedReceiptAuthority::TransparencyLog {
                log_id,
                trust_anchor_digest,
                checkpoint_root_digest,
            } => {
                if log_id.trim().is_empty()
                    || log_id != log_id.trim()
                    || trust_anchor_digest.as_bytes() == &[0u8; 32]
                    || checkpoint_root_digest.as_bytes() == &[0u8; 32]
                {
                    return Err(M0RegisterError::InvalidInput(
                        "transparency-log pinned policy requires trimmed log_id and non-zero anchor & checkpoint digests",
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
    /// `FPLINE-REF-505`: exact half-way `.5` rounding tie retained explicitly (`fpline-tariff::ceiling`).
    RoundingTie { lower: i128, upper: i128 },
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
            Self::ArithmeticOverflow | Self::RoundingTie { .. } => 505,
            Self::KeyConflict { .. } => 560,
            Self::ReceiptRejected(_) => 608,
        }
    }
}

const fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn round_pos_u128_no_tie(num: u128, den: u128) -> Result<i128, M0RegisterError> {
    let q = i128::try_from(num / den).map_err(|_| M0RegisterError::ArithmeticOverflow)?;
    let r = num % den;
    let rem_hi = den - r;
    if r == rem_hi {
        let upper = q.checked_add(1).ok_or(M0RegisterError::ArithmeticOverflow)?;
        return Err(M0RegisterError::RoundingTie { lower: q, upper });
    }
    if r > rem_hi {
        q.checked_add(1).ok_or(M0RegisterError::ArithmeticOverflow)
    } else {
        Ok(q)
    }
}

/// Exact overflow-free rounded `(r * s) / d` for any `r, s, d: u128` with `d > 0`
/// (including `r >= d` and `d >= 2^127` up to `u128::MAX`). Exact `.5` ties emit `RoundingTie`.
fn round_mul_div_u128_no_tie(r: u128, s: u128, d: u128) -> Result<i128, M0RegisterError> {
    if d == 0 {
        return Err(M0RegisterError::InvalidInput("zero denominator"));
    }
    let q_base = (r / d).checked_mul(s).ok_or(M0RegisterError::ArithmeticOverflow)?;
    let r = r % d;
    let mut q: u128 = 0;
    let mut rem: u128 = 0;
    let bits = u128::BITS - s.leading_zeros();
    for bit in (0..bits).rev() {
        q = q.checked_mul(2).ok_or(M0RegisterError::ArithmeticOverflow)?;
        if rem >= d - rem {
            rem -= d - rem;
            q = q.checked_add(1).ok_or(M0RegisterError::ArithmeticOverflow)?;
        } else {
            rem <<= 1;
        }
        if (s >> bit) & 1 == 1 {
            if rem >= d - r {
                rem -= d - r;
                q = q.checked_add(1).ok_or(M0RegisterError::ArithmeticOverflow)?;
            } else {
                rem += r;
            }
        }
    }
    let total_q = q_base.checked_add(q).ok_or(M0RegisterError::ArithmeticOverflow)?;
    let qi = i128::try_from(total_q).map_err(|_| M0RegisterError::ArithmeticOverflow)?;
    let rem_hi = d - rem;
    if rem == rem_hi {
        let upper = qi.checked_add(1).ok_or(M0RegisterError::ArithmeticOverflow)?;
        return Err(M0RegisterError::RoundingTie { lower: qi, upper });
    }
    if rem > rem_hi {
        qi.checked_add(1).ok_or(M0RegisterError::ArithmeticOverflow)
    } else {
        Ok(qi)
    }
}

/// Exact `RM26-6` (195 FERC ¶61,062) oil-index multiplier in millionths (`6` decimals):
/// `I_y = round(ppi_prev / ppi_prev2 * 1_000_000) + RM26_6_ADDER_MILLIONTHS`.
/// Reduces by `gcd` and splits `(q, r)` to avoid avoidable overflow; exact `.5` ties emit
/// [`M0RegisterError::RoundingTie`] (`505`) instead of silently picking a direction.
pub fn compute_rm26_6_multiplier_millionths(
    ppi_prev_scaled: i128,
    ppi_prev2_scaled: i128,
) -> Result<u64, M0RegisterError> {
    if ppi_prev_scaled <= 0 || ppi_prev2_scaled <= 0 {
        return Err(M0RegisterError::InvalidInput("PPI-FG operands must be strictly positive"));
    }
    let scale_u = MULTIPLIER_SCALE as u128;
    let g = gcd_u128(ppi_prev_scaled as u128, ppi_prev2_scaled as u128);
    let a = (ppi_prev_scaled as u128) / g;
    let b = (ppi_prev2_scaled as u128) / g;
    let base = i128::try_from(a / b)
        .ok()
        .and_then(|q| q.checked_mul(MULTIPLIER_SCALE))
        .ok_or(M0RegisterError::ArithmeticOverflow)?;
    let r = a % b;
    let frac = if r == 0 {
        0
    } else {
        let g2 = gcd_u128(scale_u, b);
        let s2 = scale_u / g2;
        let b2 = b / g2;
        match round_mul_div_u128_no_tie(r, s2, b2) {
            Ok(v) => v,
            Err(M0RegisterError::RoundingTie { lower, upper }) => {
                let lo = base
                    .checked_add(lower)
                    .and_then(|v| v.checked_add(RM26_6_ADDER_MILLIONTHS))
                    .ok_or(M0RegisterError::ArithmeticOverflow)?;
                let hi = base
                    .checked_add(upper)
                    .and_then(|v| v.checked_add(RM26_6_ADDER_MILLIONTHS))
                    .ok_or(M0RegisterError::ArithmeticOverflow)?;
                if hi <= 0 {
                    return Err(M0RegisterError::InvalidInput("resulting oil-index multiplier must be positive"));
                }
                if lo > i128::from(u64::MAX) {
                    return Err(M0RegisterError::ArithmeticOverflow);
                }
                return Err(M0RegisterError::RoundingTie { lower: lo, upper: hi });
            }
            Err(e) => return Err(e),
        }
    };
    let adjusted = base
        .checked_add(frac)
        .and_then(|v| v.checked_add(RM26_6_ADDER_MILLIONTHS))
        .ok_or(M0RegisterError::ArithmeticOverflow)?;
    if adjusted <= 0 {
        return Err(M0RegisterError::InvalidInput("resulting oil-index multiplier must be positive"));
    }
    u64::try_from(adjusted).map_err(|_| M0RegisterError::ArithmeticOverflow)
}

/// Exact `18 CFR 342.3(d)(1),(d)(3)` oil tariff ceiling arithmetic rounded to the nearest
/// hundredth of a cent (`$0.0001` = `1` unit; e.g. `139.06¢` is `13_906`).
/// Matches `fpline-tariff::ceiling`: exact half-way `.5` products return `RoundingTie` (`505`).
pub fn compute_ceiling_hundredths_cent(
    prev_ceiling_hundredths_cent: i128,
    multiplier_millionths: u64,
) -> Result<i128, M0RegisterError> {
    if prev_ceiling_hundredths_cent <= 0 || multiplier_millionths == 0 {
        return Err(M0RegisterError::InvalidInput(
            "previous ceiling and multiplier must be strictly positive",
        ));
    }
    let scale_u = MULTIPLIER_SCALE as u128;
    let mult_u = u128::from(multiplier_millionths);
    let g = gcd_u128(mult_u, scale_u);
    let m2 = mult_u / g;
    let s2 = scale_u / g;
    let prev_u = prev_ceiling_hundredths_cent as u128;
    let base_u = (prev_u / s2)
        .checked_mul(m2)
        .ok_or(M0RegisterError::ArithmeticOverflow)?;
    let base = i128::try_from(base_u).map_err(|_| M0RegisterError::ArithmeticOverflow)?;
    let r = prev_u % s2;
    if r == 0 {
        return Ok(base);
    }
    // r < s2 <= 1_000_000 and m2 <= u64::MAX, so r * m2 < 2^84 fits in u128 without overflow.
    match round_pos_u128_no_tie(r * m2, s2) {
        Ok(frac) => base.checked_add(frac).ok_or(M0RegisterError::ArithmeticOverflow),
        Err(M0RegisterError::RoundingTie { lower, upper }) => Err(M0RegisterError::RoundingTie {
            lower: base.checked_add(lower).ok_or(M0RegisterError::ArithmeticOverflow)?,
            upper: base.checked_add(upper).ok_or(M0RegisterError::ArithmeticOverflow)?,
        }),
        Err(e) => Err(e),
    }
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
    let upper = target_key.to_ascii_uppercase();
    if is_hindcast || upper.contains("HC-XPRESS-2024") || upper.contains("HC_XPRESS_2024") {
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

/// Internal report operands for §55.3. Only fully clocked, still admitted
/// ceiling entries can supply the record. The service binds the review cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeilingNowcastRecord<'a> {
    pub entry: &'a BatchRegistrationEntry,
    pub bls_release_unix_secs: i64,
    pub index_order_unix_secs: i64,
    pub disclosure_unix_secs: i64,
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
    att: &VerifiedReceiptAttestation,
) -> Result<(), M0RegisterError> {
    if att.earliest_defensible_unix_secs <= policy.pinned_at_unix_secs {
        return Err(M0RegisterError::ReceiptRejected(
            "family receipt policy must be pinned before the earliest defensible receipt time",
        ));
    }
    match &policy.authority {
        PinnedReceiptAuthority::Rfc3161Tsa {
            authority_id,
            policy_oid_der: expected_oid,
            trust_anchor_digest,
        } => {
            if authority_id != &att.authority_or_log_id
                || *trust_anchor_digest != att.trust_anchor_digest
                || att.policy_oid_der.as_deref() != Some(expected_oid.as_slice())
                || att.checkpoint_root.is_some()
            {
                return Err(M0RegisterError::ReceiptRejected(
                    "RFC 3161 receipt authority, trust anchor, or policy OID does not match pinned family policy",
                ));
            }
        }
        PinnedReceiptAuthority::TransparencyLog {
            log_id,
            trust_anchor_digest,
            checkpoint_root_digest,
        } => {
            if log_id != &att.authority_or_log_id
                || *trust_anchor_digest != att.trust_anchor_digest
                || att.policy_oid_der.is_some()
                || att.checkpoint_root != Some(*checkpoint_root_digest.as_bytes())
            {
                return Err(M0RegisterError::ReceiptRejected(
                    "transparency-log receipt log_id, trust anchor, or checkpoint root disagrees with pinned family policy",
                ));
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SubmissionFingerprint {
    family: M0TargetFamily,
    registration_id: String,
    commitment_digest: Digest,
    receipt_kind: TimeReceiptKind,
    receipt_digest: Digest,
    trust_anchor_digest: Digest,
    receipt_unix_secs: i64,
    earliest_verifiable_disclosure_unix_secs: i64,
    extra_cutoff_unix_secs: Option<i64>,
    index_order_unix_secs: Option<i64>,
    effective_cutoff_unix_secs: i64,
    information_cutoff_unix_secs: i64,
    model_spec_digest: Digest,
}

fn normalize_holdout_segment(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .split(['.', '-', '_', '\u{2010}', '\u{2011}', '\u{2013}', '\u{2014}', '\u{2212}'])
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(".")
}

/// Append-only M0 registration batch (`BD-095`).
#[derive(Clone, Debug)]
pub struct M0RegistrationBatch {
    policies: BTreeMap<M0TargetFamily, FamilyReceiptPolicy>,
    registrations: BTreeMap<String, BatchRegistrationEntry>,
    registration_fingerprints: BTreeMap<String, SubmissionFingerprint>,
    used_commitments: BTreeMap<Digest, String>,
    exclusions: BTreeMap<String, BatchExclusion>,
    exclusion_fingerprints: BTreeMap<String, SubmissionFingerprint>,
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
        let holdout_keys = holdouts
            .iter()
            .map(|h| normalize_holdout_segment(&h.item_key))
            .collect();
        Self {
            policies: BTreeMap::new(),
            registrations: BTreeMap::new(),
            registration_fingerprints: BTreeMap::new(),
            used_commitments: BTreeMap::new(),
            exclusions: BTreeMap::new(),
            exclusion_fingerprints: BTreeMap::new(),
            holdouts,
            holdout_keys,
        }
    }

    fn is_holdout(&self, s: &str) -> bool {
        let segs: Vec<String> = s
            .split(|c: char| {
                !c.is_alphanumeric()
                    && !matches!(c, '.' | '-' | '_' | '\u{2010}' | '\u{2011}' | '\u{2013}' | '\u{2014}' | '\u{2212}')
            })
            .map(normalize_holdout_segment)
            .filter(|seg| !seg.is_empty())
            .collect();
        let max_win = self
            .holdout_keys
            .iter()
            .map(|k| k.split('.').count())
            .max()
            .unwrap_or(4);
        for start in 0..segs.len() {
            let mut joined = String::new();
            for (offset, seg) in segs[start..(start + max_win).min(segs.len())].iter().enumerate() {
                if offset > 0 {
                    joined.push('.');
                }
                joined.push_str(seg);
                if self.holdout_keys.contains(&joined) {
                    return true;
                }
            }
        }
        false
    }

    pub fn pin_policy(&mut self, policy: FamilyReceiptPolicy) -> Result<(), M0RegisterError> {
        let revalidated = FamilyReceiptPolicy::pin(
            policy.policy_id.clone(),
            policy.family,
            policy.pinned_at_unix_secs,
            policy.authority.clone(),
        )?;
        if revalidated.policy_digest != policy.policy_digest {
            return Err(M0RegisterError::InvalidInput(
                "FamilyReceiptPolicy.policy_digest does not match canonical recomputation",
            ));
        }
        if let Some(prev) = self.policies.get(&policy.family) {
            if prev == &revalidated {
                return Ok(());
            }
            return Err(M0RegisterError::KeyConflict {
                target_key: format!("policy:{}", policy.family.as_str()),
            });
        }
        self.policies.insert(revalidated.family, revalidated);
        Ok(())
    }

    /// Register one nonce-blinded M0 target against its pinned family receipt policy.
    /// Rejects `BDF-070` GTN XPress holdout keys, `HC-XPRESS-2024` hindcasts (`255`), missing
    /// policy, unverified signatures (`608`), duplicate commitments across keys (`560`), and
    /// late receipts (`>= min(cutoffs)`, recording an explicit `608` exclusion without back-dating).
    pub fn register_verified(
        &mut self,
        sub: &M0Submission<'_>,
        sig_verifier: &dyn ReceiptSignatureVerifier,
    ) -> Result<BatchRegistrationEntry, M0RegisterError> {
        self.register_at_clocks(sub, None, sig_verifier)
    }

    /// The submitted extra cutoff is the earliest supported BLS release
    /// instant. Bind the Commission order separately, even if it is later.
    pub fn register_july_verified(
        &mut self, sub: &M0Submission<'_>, index_order_unix_secs: i64,
        sig_verifier: &dyn ReceiptSignatureVerifier,
    ) -> Result<BatchRegistrationEntry, M0RegisterError> {
        if !matches!(sub.family, M0TargetFamily::July2027Multiplier | M0TargetFamily::SysLiq2July2027Ceiling)
            || index_order_unix_secs <= 0 || sub.extra_cutoff_unix_secs.is_none_or(|t| t <= 0) {
            return Err(M0RegisterError::ReceiptRejected("July targets need both BLS and Commission order bounds"));
        }
        self.register_at_clocks(sub, Some(index_order_unix_secs), sig_verifier)
    }

    fn register_at_clocks(
        &mut self, sub: &M0Submission<'_>, index_order_unix_secs: Option<i64>,
        sig_verifier: &dyn ReceiptSignatureVerifier,
    ) -> Result<BatchRegistrationEntry, M0RegisterError> {
        if sub.target_key.trim().is_empty()
            || sub.target_key != sub.target_key.trim()
            || sub.information_cutoff_unix_secs <= 0
            || sub.earliest_verifiable_disclosure_unix_secs <= 0
            || sub.extra_cutoff_unix_secs.is_some_and(|c| c <= 0)
            || sub.model_spec_digest.as_bytes() == &[0u8; 32]
        {
            return Err(M0RegisterError::InvalidInput(
                "submission requires trimmed target_key, positive timestamps, and non-zero model_spec_digest",
            ));
        }
        reject_hindcast_as_prospective_skill(sub.target_key, sub.is_hindcast)?;
        if self.is_holdout(sub.target_key) {
            return Err(M0RegisterError::InvalidInput(
                "BDF-070: GTN XPress undefined item is held out of T-1 registration (not_registered{spec_unreviewed})",
            ));
        }
        let mut effective_cutoff = M0_END_CUTOFF_2027_02_26_UTC
            .min(sub.earliest_verifiable_disclosure_unix_secs);
        if let Some(extra) = sub.extra_cutoff_unix_secs {
            effective_cutoff = effective_cutoff.min(extra);
        }
        if let Some(order) = index_order_unix_secs {
            effective_cutoff = effective_cutoff.min(order);
        }
        let raw_proof_digest = hash(&sub.receipt.proof_bytes);
        let cur_fp = SubmissionFingerprint {
            family: sub.family,
            registration_id: sub.commitment.registration_id.clone(),
            commitment_digest: sub.commitment.commitment_digest,
            receipt_kind: sub.receipt.kind.clone(),
            receipt_digest: raw_proof_digest,
            trust_anchor_digest: sub.receipt.trust_anchor_digest,
            receipt_unix_secs: sub.receipt.receipt_unix_secs,
            earliest_verifiable_disclosure_unix_secs: sub.earliest_verifiable_disclosure_unix_secs,
            extra_cutoff_unix_secs: sub.extra_cutoff_unix_secs,
            index_order_unix_secs,
            effective_cutoff_unix_secs: effective_cutoff,
            information_cutoff_unix_secs: sub.information_cutoff_unix_secs,
            model_spec_digest: sub.model_spec_digest,
        };
        if self.registrations.contains_key(sub.target_key)
            && (self.registration_fingerprints.get(sub.target_key) != Some(&cur_fp)
                || sub.receipt.commitment_digest != sub.commitment.commitment_digest)
        {
            return Err(M0RegisterError::KeyConflict {
                target_key: sub.target_key.to_owned(),
            });
        }
        if self.exclusions.contains_key(sub.target_key) {
            if self.exclusion_fingerprints.get(sub.target_key) == Some(&cur_fp)
                && sub.receipt.commitment_digest == sub.commitment.commitment_digest
            {
                return Err(M0RegisterError::ReceiptRejected(
                    "FPLINE-REF-608: receipt already recorded in missed-cutoff exclusion manifest",
                ));
            }
            return Err(M0RegisterError::KeyConflict {
                target_key: sub.target_key.to_owned(),
            });
        }
        if let Some(owner_key) = self.used_commitments.get(&sub.commitment.commitment_digest)
            && owner_key != sub.target_key
        {
            return Err(M0RegisterError::KeyConflict {
                target_key: sub.target_key.to_owned(),
            });
        }
        if matches!(
            sub.family,
            M0TargetFamily::July2027Multiplier | M0TargetFamily::SysLiq2July2027Ceiling
        ) && sub.extra_cutoff_unix_secs.is_none()
        {
            return Err(M0RegisterError::InvalidInput(
                "derived July 2027 multiplier/ceiling families require explicit extra_cutoff_unix_secs (BLS Jan 2027 PPI-FG release)",
            ));
        }
        let policy = self.policies.get(&sub.family).ok_or(M0RegisterError::InvalidInput(
            "family receipt policy must be pinned before first registration (BD-095 AC #1)",
        ))?;
        if sub.information_cutoff_unix_secs >= effective_cutoff {
            return Err(M0RegisterError::InformationLookahead(
                "information_cutoff_unix_secs must strictly precede effective cutoff (FPLINE-REF-208)",
            ));
        }
        let att = verify_receipt_strict(sub.receipt, sub.commitment, sig_verifier)
            .map_err(|_| M0RegisterError::ReceiptRejected("strict external receipt verification failed"))?;
        if sub.information_cutoff_unix_secs >= att.earliest_defensible_unix_secs {
            return Err(M0RegisterError::InformationLookahead(
                "information cutoff must strictly precede the earliest defensible receipt instant (FPLINE-REF-208)",
            ));
        }
        check_policy_match(policy, &att)?;
        if att.latest_defensible_unix_secs >= effective_cutoff {
            if self.registrations.contains_key(sub.target_key) {
                return Err(M0RegisterError::KeyConflict {
                    target_key: sub.target_key.to_owned(),
                });
            }
            self.used_commitments
                .entry(att.commitment_digest)
                .or_insert_with(|| sub.target_key.to_owned());
            self.exclusion_fingerprints
                .entry(sub.target_key.to_owned())
                .or_insert(cur_fp);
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
        let mut entry = BatchRegistrationEntry {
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
            // The original request fingerprint was already checked. A replay
            // cannot undo an earlier disclosure established at a later cut.
            entry.effective_cutoff_unix_secs = entry.effective_cutoff_unix_secs.min(prev.effective_cutoff_unix_secs);
            if prev == &entry {
                return Ok(prev.clone());
            }
            return Err(M0RegisterError::KeyConflict {
                target_key: sub.target_key.to_owned(),
            });
        }
        self.used_commitments
            .insert(entry.commitment_digest, entry.target_key.clone());
        self.registration_fingerprints
            .insert(sub.target_key.to_owned(), cur_fp);
        self.registrations.insert(sub.target_key.to_owned(), entry.clone());
        Ok(entry)
    }

    /// Derive the view at a later evidence cut without rewriting the issued
    /// batch. The source owner authenticates observations (including mirrors)
    /// under the frozen search rule. Only the earliest publication can bind.
    /// Neither the observation fetch time nor a later snapshot resets a clock.
    pub fn at_disclosures<'a>(
        &self,
        observations: impl IntoIterator<Item = (&'a InternalOpeningPacket<'a>, &'a crate::DisclosureEvidence)>,
    ) -> Result<Self, M0RegisterError> {
        let mut earliest = BTreeMap::new();
        for (packet, evidence) in observations {
            let invalid = || M0RegisterError::ReceiptRejected("disclosure does not open the registered target");
            let entry = self.registrations.get(packet.target_key).ok_or_else(invalid)?;
            let time = evidence.earliest_public_disclosure_unix_secs;
            if time <= 0 || packet.commitment.commitment_digest != entry.commitment_digest
                || packet.commitment.registration_id != entry.registration_id
                || packet.commitment.verify_reveal(packet.registration, packet.nonce).is_err()
                || crate::ledger::validate_disclosure_binding(packet.registration, evidence).is_err() {
                return Err(invalid());
            }
            // Stable tie-break for distinct channels publishing at the same instant.
            let candidate = (time, evidence.observation_source_digest, evidence.disclosure_locator.as_str());
            earliest.entry(packet.target_key)
                .and_modify(|prior| *prior = std::cmp::min(*prior, candidate)).or_insert(candidate);
        }
        let mut view = self.clone();
        for (key, (time, source, _)) in earliest {
            let Some(entry) = view.registrations.get_mut(key) else {
                return Err(M0RegisterError::InvalidInput("unknown disclosure target"));
            };
            entry.effective_cutoff_unix_secs = entry.effective_cutoff_unix_secs.min(time);
            if entry.latest_defensible_receipt_unix_secs < entry.effective_cutoff_unix_secs { continue; }
            let exclusion = BatchExclusion {
                target_key: key.to_owned(), family: entry.family, refusal_code: Some(608),
                reason: format!("latest defensible receipt {} >= earlier matching disclosure {}",
                    entry.latest_defensible_receipt_unix_secs, time),
                evidence_digest: source,
            };
            let fingerprint = view.registration_fingerprints.remove(key)
                .ok_or(M0RegisterError::InvalidInput("missing issued fingerprint"))?;
            view.registrations.remove(key);
            view.exclusions.insert(key.to_owned(), exclusion);
            view.exclusion_fingerprints.insert(key.to_owned(), fingerprint);
            // Keep used_commitments intact to prevent re-entry under another key.
        }
        Ok(view)
    }

    #[must_use]
    pub fn holdouts(&self) -> &[GtnXpressHoldout; 3] {
        &self.holdouts
    }

    #[must_use]
    pub fn exclusions(&self) -> Vec<&BatchExclusion> {
        self.exclusions.values().collect()
    }

    /// A separate record of mechanics, never a contribution to skill.
    pub fn ceiling_nowcasts(&self) -> impl Iterator<Item = CeilingNowcastRecord<'_>> {
        self.registrations.iter().filter_map(|(key, entry)| {
            if entry.family != M0TargetFamily::SysLiq2July2027Ceiling { return None; }
            let issued = self.registration_fingerprints.get(key)?;
            Some(CeilingNowcastRecord {
                entry,
                bls_release_unix_secs: issued.extra_cutoff_unix_secs?,
                index_order_unix_secs: issued.index_order_unix_secs?,
                disclosure_unix_secs: if entry.effective_cutoff_unix_secs < issued.effective_cutoff_unix_secs {
                    entry.effective_cutoff_unix_secs
                } else { issued.earliest_verifiable_disclosure_unix_secs },
            })
        })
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
        h.update(b"fpline.bd095.manifest.v2\0");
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
        h.update(&(self.holdouts.len() as u64).to_le_bytes());
        for ho in &self.holdouts {
            hash_str(&mut h, &ho.item_key);
            hash_str(&mut h, &ho.station_or_scope);
            hash_str(&mut h, &ho.docket);
            hash_opt_i64(&mut h, ho.certificated_hp.map(i64::from));
            hash_opt_i64(&mut h, ho.form2_2025_p508_hp.map(i64::from));
            hash_str(&mut h, ho.status);
            hash_str(&mut h, &ho.reason);
        }
        // Preserve v2 bytes for old batches. The tagged suffix commits every
        // July bound, including non-binding clocks and missed targets.
        for (key, fp) in self.registration_fingerprints.iter().chain(&self.exclusion_fingerprints) {
            if let Some(order) = fp.index_order_unix_secs {
                h.update(b"fpline.bd095.july.clocks.v1\0");
                hash_str(&mut h, key);
                hash_opt_i64(&mut h, fp.extra_cutoff_unix_secs);
                h.update(&order.to_le_bytes());
                h.update(&fp.earliest_verifiable_disclosure_unix_secs.to_le_bytes());
            }
        }
        h.finalize()
    }

    /// Run `GATE-CORE-12/M0/internal` (class `pass`): requires a reviewer principal distinct from
    /// every registrar and author principal, rejects unexpected/extra opening packets, opens and
    /// validates every commitment with its blinding nonce, re-verifies every external receipt
    /// under its pinned policy and checkpoint root, checks information-cutoff precedence, and
    /// asserts `0` counted M0 rows.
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
            if pkt.target_key.trim().is_empty() || pkt.target_key != pkt.target_key.trim() {
                return Err(M0RegisterError::InvalidInput("opening packet target_key must be non-empty and trimmed"));
            }
            if !self.registrations.contains_key(pkt.target_key) {
                return Err(M0RegisterError::InvalidInput(
                    "opening packet references unknown target_key outside manifest",
                ));
            }
            if pkt.registrar_principal.trim().is_empty()
                || pkt.registration.author_principal.trim().is_empty()
            {
                return Err(M0RegisterError::InvalidInput(
                    "registrar_principal and author_principal must not be empty",
                ));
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
        let mut seen_targets: BTreeSet<(&str, &str)> = BTreeSet::new();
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
            let reg = pkt.registration;
            if reg.validate().is_err()
                || reg.estimand != ForecastEstimand::Observable
                || reject_hindcast_as_prospective_skill(&reg.question_id, false).is_err()
                || self.is_holdout(&reg.question_id)
            {
                continue;
            }
            if pkt.commitment.commitment_digest != entry.commitment_digest
                || pkt.commitment.registration_id != entry.registration_id
            {
                continue;
            }
            if pkt.commitment.verify_reveal(reg, pkt.nonce).is_err() {
                continue;
            }
            let Ok(att) = verify_receipt_strict(pkt.receipt, pkt.commitment, sig_verifier) else {
                continue;
            };
            if att.proof_digest != entry.receipt_digest
                || check_policy_match(policy, &att).is_err()
                || entry.information_cutoff_unix_secs >= att.earliest_defensible_unix_secs
                || entry.information_cutoff_unix_secs >= entry.effective_cutoff_unix_secs
                || att.latest_defensible_unix_secs >= entry.effective_cutoff_unix_secs
            {
                continue;
            }
            if !seen_targets.insert((reg.question_id.as_str(), reg.respondent_id.as_str())) {
                continue;
            }
            verified += 1;
            let effective_nowcast =
                reg.is_nowcast_at_issue || att.latest_defensible_unix_secs >= reg.target_start_unix_secs;
            if effective_nowcast && entry.is_nowcast {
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
