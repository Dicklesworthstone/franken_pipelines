//! Coupon KA runner, tolerance-registry enforcement, composite `K ∧ F` gate receipts,
//! `docs/delivery/` measured-only renderer, and analytical Barlow 192.105 / manufactured-network KAs.

use std::collections::BTreeMap;
use std::fmt;

use fpline_core::hash::Hasher;

use crate::oracle::{OracleCaptureRecord, OracleError, OracleStore};

/// Four epistemic claim kinds + descriptive census (§51.2, §0.7 rule 4 — never conflated).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ClaimKind {
    Parity,
    KnownAnswer,
    Reconciliation,
    Performance,
    Descriptive,
}

impl ClaimKind {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Parity => "P",
            Self::KnownAnswer => "K",
            Self::Reconciliation => "R",
            Self::Performance => "F",
            Self::Descriptive => "D",
        }
    }
}

/// Registered KA tolerance row (INV-SUB-26, INV-COUP-05 — test code holds no literal tolerances).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KaToleranceRow {
    pub ka_id: String,
    pub qoi: String,
    /// Exact maximum allowed absolute difference at `scale` (scaled `i128`, >= 0).
    pub max_abs_error_mantissa: i128,
    pub scale: u8,
    pub source_rule: String,
}

/// Registry of allowed KA tolerances (missing row refuses `FPLINE-REF-187`).
#[derive(Clone, Debug, Default)]
pub struct ToleranceTable {
    rows: BTreeMap<String, KaToleranceRow>,
}

impl ToleranceTable {
    pub fn register(&mut self, row: KaToleranceRow) -> Result<(), CouponError> {
        if [&row.ka_id, &row.qoi, &row.source_rule].iter().any(|s| s.trim().is_empty()) {
            return Err(CouponError::InvalidTolerance("KA, quantity and source rule are required".into()));
        }
        if row.max_abs_error_mantissa < 0 {
            return Err(CouponError::InvalidTolerance(format!(
                "tolerance for '{}' cannot be negative",
                row.ka_id
            )));
        }
        if self.rows.contains_key(&row.ka_id) {
            return Err(CouponError::ToleranceLooseningRefused {
                ka_id: row.ka_id,
            });
        }
        self.rows.insert(row.ka_id.clone(), row);
        Ok(())
    }

    pub fn lookup(&self, ka_id: &str) -> Result<&KaToleranceRow, CouponError> {
        self.rows
            .get(ka_id)
            .ok_or_else(|| CouponError::ToleranceUnregistered {
                ka_id: ka_id.to_owned(),
            })
    }
}

/// Typed child gate receipt (`gtr_...`) carrying measured values and denominators, NEVER targets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateChildReceipt {
    pub gtr_id: String,
    pub gate_id: String,
    pub claim_kind: ClaimKind,
    pub oracle_id: Option<String>,
    pub oracle_version: Option<u32>,
    pub oracle_record_digest: Option<[u8; 32]>,
    pub passed: bool,
    pub measured_display: String,
    pub expected_display: String,
    pub max_error_display: String,
    pub denominator_passed: u64,
    pub denominator_total: u64,
    pub is_target_placeholder: bool,
}

/// Umbrella composite gate receipt (`A-10`: e.g. `K ∧ F`).
///
/// A passing `F` child NEVER masks a failing `K` child; every child keeps its truthful `gtr_`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompositeGateReceipt {
    pub umbrella_gate_id: String,
    pub children: Vec<GateChildReceipt>,
    pub passed: bool,
    pub receipt_digest: [u8; 32],
}

fn push_lp(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn valid_cell(text: &str) -> bool {
    !text.trim().is_empty() && !text.chars().any(|c| c.is_control() || matches!(c, '|' | '`'))
}

impl CompositeGateReceipt {
    pub fn compose(
        umbrella_gate_id: impl Into<String>,
        children: Vec<GateChildReceipt>,
    ) -> Result<Self, CouponError> {
        let umbrella_gate_id = umbrella_gate_id.into();
        if children.is_empty() {
            return Err(CouponError::EmptyComposite(umbrella_gate_id));
        }
        if !valid_cell(&umbrella_gate_id) {
            return Err(CouponError::InvalidReceipt(umbrella_gate_id));
        }
        let mut seen_legs = std::collections::BTreeSet::new();
        let mut seen_ids = std::collections::BTreeSet::new();
        let mut has_k = false;
        let mut has_non_k = false;
        for child in &children {
            if child.is_target_placeholder {
                return Err(CouponError::TargetUsedAsMeasurement {
                    gate_id: child.gate_id.clone(),
                });
            }
            if child.denominator_total == 0 || child.denominator_passed > child.denominator_total {
                return Err(CouponError::InvalidDenominator {
                    gate_id: child.gate_id.clone(),
                    passed: child.denominator_passed,
                    total: child.denominator_total,
                });
            }
            if !seen_legs.insert((child.gate_id.clone(), child.claim_kind)) {
                return Err(CouponError::DuplicateChildLeg {
                    umbrella_gate_id,
                    gate_id: child.gate_id.clone(),
                });
            }
            if !seen_ids.insert(&child.gtr_id)
                || !child.gtr_id.strip_prefix("gtr_").is_some_and(valid_cell)
                || [&child.gate_id, &child.measured_display, &child.expected_display, &child.max_error_display]
                    .iter().any(|s| !valid_cell(s))
            {
                return Err(CouponError::InvalidReceipt(child.gate_id.clone()));
            }
            let has_pin = child.oracle_id.is_some() || child.oracle_version.is_some()
                || child.oracle_record_digest.is_some();
            if child.claim_kind == ClaimKind::KnownAnswer || has_pin {
                if !child.oracle_id.as_deref().is_some_and(valid_cell)
                    || child.oracle_version.is_none_or(|v| v == 0)
                    || child.oracle_record_digest.is_none_or(|d| d == [0; 32])
                {
                    return Err(CouponError::UnverifiedKnownAnswer {
                        gate_id: child.gate_id.clone(),
                    });
                }
            }
            if child.claim_kind == ClaimKind::KnownAnswer {
                has_k = true;
            } else if child.claim_kind != ClaimKind::Descriptive {
                has_non_k = true;
            }
        }
        // A-10 K ∧ F discipline: composite umbrella receipts MUST include BOTH at least one
        // verified KnownAnswer (K) leg AND at least one non-K verifiable leg (F/P/R).
        if !has_k {
            return Err(CouponError::MissingRequiredLeg {
                umbrella_gate_id,
                missing_kind: "K (KnownAnswer)",
            });
        }
        if !has_non_k {
            return Err(CouponError::MissingRequiredLeg {
                umbrella_gate_id,
                missing_kind: "F/P/R (functional/performance/reliability)",
            });
        }
        let passed = children
            .iter()
            .filter(|c| c.claim_kind != ClaimKind::Descriptive)
            .all(|c| c.passed);

        let mut h = Hasher::new();
        h.update(b"fpline.coupon.composite_gate.v3\0");
        push_lp(&mut h, &umbrella_gate_id);
        h.update(&(children.len() as u32).to_le_bytes());
        for c in &children {
            push_lp(&mut h, &c.gtr_id);
            push_lp(&mut h, &c.gate_id);
            push_lp(&mut h, c.claim_kind.code());
            h.update(&[u8::from(c.passed)]);
            push_lp(&mut h, &c.measured_display);
            push_lp(&mut h, &c.expected_display);
            push_lp(&mut h, &c.max_error_display);
            h.update(&c.denominator_passed.to_le_bytes());
            h.update(&c.denominator_total.to_le_bytes());
            push_lp(&mut h, c.oracle_id.as_deref().unwrap_or_default());
            h.update(&c.oracle_version.unwrap_or_default().to_le_bytes());
            match c.oracle_record_digest {
                Some(d) => {
                    h.update(&[1]);
                    h.update(&d);
                }
                None => {
                    h.update(&[0]);
                }
            }
        }
        Ok(Self {
            umbrella_gate_id,
            children,
            passed,
            receipt_digest: *h.finalize().as_bytes(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CouponError {
    Oracle(OracleError),
    ToleranceUnregistered { ka_id: String },
    ToleranceLooseningRefused { ka_id: String },
    InvalidTolerance(String),
    TargetUsedAsMeasurement { gate_id: String },
    UnverifiedKnownAnswer { gate_id: String },
    InvalidDenominator {
        gate_id: String,
        passed: u64,
        total: u64,
    },
    MissingRequiredLeg {
        umbrella_gate_id: String,
        missing_kind: &'static str,
    },
    DuplicateChildLeg {
        umbrella_gate_id: String,
        gate_id: String,
    },
    EmptyComposite(String),
    InvalidReceipt(String),
    InvalidExpectedEncoding(String),
}

impl CouponError {
    #[must_use]
    pub const fn refusal_code(&self) -> Option<&'static str> {
        match self {
            Self::ToleranceUnregistered { .. } => Some("FPLINE-REF-187"),
            _ => None,
        }
    }
}

impl fmt::Display for CouponError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Oracle(e) => write!(f, "{e}"),
            Self::InvalidReceipt(id) => write!(f, "inconsistent gate receipt for '{id}'"),
            Self::ToleranceUnregistered { ka_id } => write!(
                f,
                "FPLINE-REF-187 ToleranceUnregistered: no registered tolerance row for '{ka_id}'"
            ),
            Self::ToleranceLooseningRefused { ka_id } => write!(
                f,
                "refused in-place tolerance update for '{ka_id}' (INV-COUP-05 / C-09)"
            ),
            Self::InvalidTolerance(m) => write!(f, "invalid tolerance: {m}"),
            Self::TargetUsedAsMeasurement { gate_id } => {
                write!(f, "gate '{gate_id}' attempted to render a target as a measurement")
            }
            Self::UnverifiedKnownAnswer { gate_id } => {
                write!(f, "K gate '{gate_id}' lacks a verified FMT-ORACLE-1 capture")
            }
            Self::InvalidDenominator {
                gate_id,
                passed,
                total,
            } => write!(
                f,
                "gate '{gate_id}' has invalid denominator {passed}/{total} (requires total > 0 and passed <= total)"
            ),
            Self::MissingRequiredLeg {
                umbrella_gate_id,
                missing_kind,
            } => write!(
                f,
                "composite gate '{umbrella_gate_id}' missing required {missing_kind} leg (A-10)"
            ),
            Self::DuplicateChildLeg {
                umbrella_gate_id,
                gate_id,
            } => write!(
                f,
                "composite gate '{umbrella_gate_id}' contains duplicate child leg '{gate_id}'"
            ),
            Self::EmptyComposite(id) => write!(f, "composite gate '{id}' has no children"),
            Self::InvalidExpectedEncoding(m) => write!(f, "invalid oracle payload encoding: {m}"),
        }
    }
}

impl std::error::Error for CouponError {}

impl From<OracleError> for CouponError {
    fn from(value: OracleError) -> Self {
        Self::Oracle(value)
    }
}

/// Exact-decimal scalar KA runner wired to `OracleStore` + `ToleranceTable`.
pub struct KaRunner<'a> {
    store: &'a OracleStore,
    tolerances: &'a ToleranceTable,
}

impl<'a> KaRunner<'a> {
    #[must_use]
    pub fn new(store: &'a OracleStore, tolerances: &'a ToleranceTable) -> Self {
        Self { store, tolerances }
    }

    /// Run a known-answer check against a pinned CAS oracle using a registered tolerance row.
    ///
    /// Oracle `outputs` payload format: decimal integer mantissa string at the tolerance's `scale`
    /// (e.g. `"-1423294048624"` for `-1.423294048624` at scale 12).
    pub fn run_exact_scalar_ka<F>(
        &self,
        ka_id: &str,
        oracle_id: &str,
        oracle_version: u32,
        denominator_passed: u64,
        denominator_total: u64,
        candidate_eval: F,
    ) -> Result<GateChildReceipt, CouponError>
    where
        F: FnOnce(&[u8]) -> Result<i128, String>,
    {
        if denominator_total == 0 || denominator_passed > denominator_total {
            return Err(CouponError::InvalidDenominator {
                gate_id: ka_id.to_owned(),
                passed: denominator_passed,
                total: denominator_total,
            });
        }
        let tol = self.tolerances.lookup(ka_id)?;
        let verified = self.store.verify_and_read(oracle_id, oracle_version)?;
        let expected = expected_value(&verified.outputs)?;
        let measured = candidate_eval(&verified.inputs).map_err(CouponError::InvalidExpectedEncoding)?;
        // The evaluator may run arbitrary candidate code. Do not issue a
        // receipt if it changed either CAS object or the index.
        drop(verified);
        let checked = self.store.verify_and_read(oracle_id, oracle_version)?;
        Self::scalar_receipt(tol, &checked.record, expected, measured, denominator_passed, denominator_total)
    }

    /// Recompute each scalar K comparison from its measured value, the pinned
    /// capture and the registered tolerance. This checks recorded evidence,
    /// without claiming a new execution of the candidate.
    pub fn render_verified_delivery_markdown(
        &self, receipts: &[CompositeGateReceipt],
    ) -> Result<String, CouponError> {
        let markdown = render_delivery_markdown(receipts)?;
        for child in receipts.iter().flat_map(|r| &r.children)
            .filter(|c| c.claim_kind == ClaimKind::KnownAnswer)
        {
            let invalid = || CouponError::InvalidReceipt(child.gate_id.clone());
            let id = child.oracle_id.as_deref().ok_or_else(invalid)?;
            let version = child.oracle_version.ok_or_else(invalid)?;
            let verified = self.store.verify_and_read(id, version)?;
            let tol = self.tolerances.lookup(&child.gate_id)?;
            let display = &child.measured_display;
            let measured = if tol.scale > 38 {
                display.strip_suffix(&format!("e-{}", tol.scale)).ok_or_else(invalid)?.parse()
            } else {
                display.replace('.', "").parse()
            }.map_err(|_| invalid())?;
            let replay = Self::scalar_receipt(tol, &verified.record, expected_value(&verified.outputs)?,
                measured, child.denominator_passed, child.denominator_total)?;
            if &replay != child {
                return Err(invalid());
            }
        }
        Ok(markdown)
    }

    fn scalar_receipt(
        tol: &KaToleranceRow,
        record: &OracleCaptureRecord,
        expected_mantissa: i128,
        measured_mantissa: i128,
        denominator_passed: u64,
        denominator_total: u64,
    ) -> Result<GateChildReceipt, CouponError> {
        let ka_id = tol.ka_id.as_str();
        let abs_diff = measured_mantissa.abs_diff(expected_mantissa);
        let tol_u128 = u128::try_from(tol.max_abs_error_mantissa).unwrap_or(0);
        let passed = abs_diff <= tol_u128;
        let recorded_passed = if passed || denominator_passed < denominator_total {
            denominator_passed
        } else if denominator_total == 1 {
            0
        } else {
            // Never fabricate a passing count (e.g. turning 4/4 into 3/4) on a multi-item FAIL!
            return Err(CouponError::InvalidDenominator {
                gate_id: ka_id.to_owned(),
                passed: denominator_passed,
                total: denominator_total,
            });
        };

        let rec_digest = record.record_digest();
        let mut h = Hasher::new();
        h.update(b"fpline.coupon.gtr.v2\0");
        push_lp(&mut h, ka_id);
        push_lp(&mut h, &tol.qoi);
        push_lp(&mut h, &tol.source_rule);
        h.update(&[tol.scale]);
        h.update(&tol.max_abs_error_mantissa.to_le_bytes());
        h.update(&recorded_passed.to_le_bytes());
        h.update(&denominator_total.to_le_bytes());
        h.update(&rec_digest);
        h.update(&measured_mantissa.to_le_bytes());
        h.update(&[u8::from(passed)]);
        let gtr_hex = hex_prefix(&h.finalize().as_bytes()[..8]);

        Ok(GateChildReceipt {
            gtr_id: format!("gtr_{gtr_hex}"),
            gate_id: ka_id.to_owned(),
            claim_kind: ClaimKind::KnownAnswer,
            oracle_id: Some(record.oracle_id.clone()),
            oracle_version: Some(record.version),
            oracle_record_digest: Some(rec_digest),
            passed,
            measured_display: format_scaled(measured_mantissa, tol.scale),
            expected_display: format_scaled(expected_mantissa, tol.scale),
            max_error_display: format_scaled_u128(abs_diff, tol.scale),
            denominator_passed: recorded_passed,
            denominator_total,
            is_target_placeholder: false,
        })
    }
}

fn expected_value(bytes: &[u8]) -> Result<i128, CouponError> {
    std::str::from_utf8(bytes)
        .map_err(|e| CouponError::InvalidExpectedEncoding(e.to_string()))?
        .trim()
        .parse::<i128>()
        .map_err(|e| CouponError::InvalidExpectedEncoding(e.to_string()))
}

/// Render structurally consistent composites. For scalar KA delivery, use
/// [KaRunner::render_verified_delivery_markdown] to also verify external pins.
pub fn render_delivery_markdown(receipts: &[CompositeGateReceipt]) -> Result<String, CouponError> {
    let mut md = String::from("# Delivery Gate Evidence (Measured Only)\n\n");
    md.push_str("| Umbrella Gate | Child `gtr_` | Claim | Verdict | Measured | Expected | Max Error | Denominator | Oracle |\n");
    md.push_str("|---|---|---|---|---|---|---|---|---|\n");
    for comp in receipts {
        let rebuilt = CompositeGateReceipt::compose(&comp.umbrella_gate_id, comp.children.clone())?;
        if &rebuilt != comp {
            return Err(CouponError::InvalidReceipt(comp.umbrella_gate_id.clone()));
        }
        for c in &comp.children {
            let verdict = if c.claim_kind == ClaimKind::Descriptive {
                "DESCRIPTIVE"
            } else if c.passed { "PASS" } else { "FAIL" };
            let oracle = match (&c.oracle_id, c.oracle_version) {
                (Some(id), Some(v)) => format!("{id}@v{v}"),
                _ => "n/a".to_owned(),
            };
            md.push_str(&format!(
                "| {} | `{}` | {} | **{}** | `{}` | `{}` | `{}` | `{}/{}` | `{}` |\n",
                comp.umbrella_gate_id,
                c.gtr_id,
                c.claim_kind.code(),
                verdict,
                c.measured_display,
                c.expected_display,
                c.max_error_display,
                c.denominator_passed,
                c.denominator_total,
                oracle
            ));
        }
    }
    Ok(md)
}

/// Exact analytical Barlow 49 CFR 192.105 design pressure calculation:
/// `P = (2 * S * t / D) * F * E * T` computed in exact scaled `i128` arithmetic (scale 6 psig).
///
/// Inputs (all exact fixed-point integers):
/// - `smys_psi`: specified minimum yield strength S (psi, e.g. 52000 for API 5L X52)
/// - `wall_in_micro`: wall thickness `t` in micro-inches (`t * 10^6`)
/// - `od_in_micro`: outside diameter `D` in micro-inches (`D * 10^6`)
/// - `f_micro`: design factor `F * 10^6` (e.g. `720_000` for Class 1 = 0.72)
/// - `e_micro`: longitudinal joint factor `E * 10^6` (e.g. `1_000_000` for seamless = 1.00)
/// - `t_micro`: temperature derating factor `T * 10^6` (e.g. `1_000_000` for <= 250°F = 1.00)
///
/// Returns `P * 10^6` (micro-psi, truncated toward zero) via exact integer arithmetic.
pub fn barlow_192_105_micro_psi(
    smys_psi: i128,
    wall_in_micro: i128,
    od_in_micro: i128,
    f_micro: i128,
    e_micro: i128,
    t_micro: i128,
) -> Result<i128, String> {
    if od_in_micro <= 0
        || wall_in_micro <= 0
        || smys_psi <= 0
        || f_micro <= 0
        || e_micro <= 0
        || t_micro <= 0
    {
        return Err("non-positive Barlow geometry, SMYS, or derating factor".into());
    }
    if wall_in_micro.saturating_mul(2) >= od_in_micro {
        return Err("wall thickness must be strictly less than half the outside diameter".into());
    }
    if f_micro > 1_000_000 || e_micro > 1_000_000 || t_micro > 1_000_000 {
        return Err("Barlow design, joint, and temperature factors cannot exceed 1.000000".into());
    }
    // P * 10^6 = (2 * S * wall_micro * f_micro * e_micro * t_micro) / (od_micro * 10^12)
    // Prefer exact full-precision i128 numerator/denominator without intermediate truncation;
    // fall back to two-stage scaling only if the full numerator would overflow i128.
    let base = 2i128
        .checked_mul(smys_psi)
        .and_then(|v| v.checked_mul(wall_in_micro))
        .ok_or_else(|| "overflow in 2*S*t".to_owned())?;
    let fe = f_micro
        .checked_mul(e_micro)
        .ok_or_else(|| "overflow in F*E".to_owned())?;
    let num_hi = base
        .checked_mul(fe)
        .ok_or_else(|| "overflow in 2*S*t*F*E".to_owned())?;
    if let (Some(full_num), Some(full_denom)) = (
        num_hi.checked_mul(t_micro),
        od_in_micro.checked_mul(1_000_000_000_000),
    ) {
        return Ok(full_num / full_denom);
    }
    let stage = num_hi / 1_000_000;
    let num = stage
        .checked_mul(t_micro)
        .ok_or_else(|| "overflow in Barlow numerator".to_owned())?;
    let denom = od_in_micro
        .checked_mul(1_000_000)
        .ok_or_else(|| "overflow in Barlow denominator".to_owned())?;
    Ok(num / denom)
}

/// Manufactured 3-node loop gas network steady-state conservation residual (exact micro-MMscfd).
/// Given receipts `r`, deliveries `d`, and linepack delta `dl`, exact mass conservation requires
/// `residual = sum(r) - sum(d) - dl == 0`.
pub fn checked_network_mass_residual(
    receipts_micro: &[i128],
    deliveries_micro: &[i128],
    linepack_delta_micro: i128,
) -> Result<i128, String> {
    let mut r = 0i128;
    for &v in receipts_micro {
        r = r
            .checked_add(v)
            .ok_or_else(|| "receipt sum overflowed i128".to_owned())?;
    }
    let mut d = 0i128;
    for &v in deliveries_micro {
        d = d
            .checked_add(v)
            .ok_or_else(|| "delivery sum overflowed i128".to_owned())?;
    }
    r.checked_sub(d)
        .and_then(|net| net.checked_sub(linepack_delta_micro))
        .ok_or_else(|| "mass balance residual overflowed i128".to_owned())
}

/// Convenience wrapper returning the exact residual (or `i128::MAX` on overflow so overflow can never falsely equal 0).
#[must_use]
pub fn manufactured_network_mass_residual(
    receipts_micro: &[i128],
    deliveries_micro: &[i128],
    linepack_delta_micro: i128,
) -> i128 {
    checked_network_mass_residual(receipts_micro, deliveries_micro, linepack_delta_micro)
        .unwrap_or(i128::MAX)
}

fn format_scaled(mantissa: i128, scale: u8) -> String {
    let neg = mantissa < 0;
    let body = format_scaled_u128(mantissa.unsigned_abs(), scale);
    if neg { format!("-{body}") } else { body }
}

fn format_scaled_u128(abs: u128, scale: u8) -> String {
    if scale == 0 {
        return abs.to_string();
    }
    if scale > 38 {
        return format!("{abs}e-{scale}");
    }
    let div = 10u128.pow(u32::from(scale));
    let whole = abs / div;
    let frac = abs % div;
    format!("{whole}.{frac:0width$}", width = usize::from(scale))
}

fn hex_prefix(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}
