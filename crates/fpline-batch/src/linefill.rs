//! Linefill held in evidenced title lots (`KA-LIQ-05`, §18.3.4, `INV-LIQ-05`, R5-ext1 C-08,
//! `OPEN-LIQ-3`, `OPEN-LIQ-4`) and terminal tanks (`tnk_`).
//!
//! - Exact cylinder geometry: `23.25 in` ID -> `2,772.6 bbl/mile` -> `100 mi` = `277,262 bbl`
//!   (R5-sims `c08_linefill_lots.py`), computed strictly in exact `Rational` with zero floats.
//! - Custody NEVER creates title: a carrier-custodied shipper lot lands in the shipper's balance-
//!   sheet column, never in carrier title or carrier revenue.
//! - Lots MUST sum to segment physical linefill (+ tariff tank heels) on one declared basis, or
//!   commit refuses `FPLINE-REF-102 TitleUnbalanced`.
//! - Shipper exit creates an idempotent return obligation (`110,905 bbl` for 40% of `277,262 bbl`)
//!   plus an equal replacement need; replaying the exit does NOT double-post.
//! - `OPEN-LIQ-4`: no rate-base treatment of carrier linefill is asserted (`FPLINE-REF-764` if asserted).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher};
use fpline_time::CivilDate;
use fpline_units::{LiqBasis, Rational, RoundingMode};

use crate::error::{BatchError, cmp_rat, hash_rat, hash_str};

/// 18-digit exact decimal approximation of π (`3.141592653589793238`) for exact `Rational`
/// pipe-volume calculations (zero bare floats per `INV-CORE-13`).
const PI_NUM: i128 = 3_141_592_653_589_793_238;
const PI_DEN: u128 = 1_000_000_000_000_000_000;

/// Exact pipe linefill capacity in barrels per mile for inside diameter `id_inches`:
/// `V_per_mile = π * (ID² / 4) * 63360 in/mi / 9702 in³/bbl = π * ID² * (80 / 49)`.
/// For `ID = 23.25 in`: `2772.615795865... bbl/mi` (`2,772.6 bbl/mi` to 1 dp).
pub fn pipe_linefill_bbl_per_mile_exact(id_inches: Rational) -> Result<Rational, BatchError> {
    if !id_inches.is_positive() {
        return Err(BatchError::InvalidInput {
            field: "id_inches",
            detail: "pipe inside diameter must be strictly positive".into(),
        });
    }
    let pi = Rational::new(PI_NUM, PI_DEN)?;
    let id_sq = id_inches.checked_mul(id_inches)?;
    let geom_factor = Rational::new(80, 49)?;
    Ok(pi.checked_mul(id_sq)?.checked_mul(geom_factor)?)
}

/// Exact pipe linefill volume in barrels for `length_miles` of `id_inches` inside diameter.
/// For `100 mi` of `23.25 in` ID: `277,261.5795865... bbl` -> `277,262 bbl` rounded to whole bbl!
pub fn pipe_linefill_bbl_exact(
    id_inches: Rational,
    length_miles: Rational,
) -> Result<Rational, BatchError> {
    if !length_miles.is_positive() {
        return Err(BatchError::InvalidInput {
            field: "length_miles",
            detail: "segment length must be strictly positive".into(),
        });
    }
    let per_mile = pipe_linefill_bbl_per_mile_exact(id_inches)?;
    Ok(per_mile.checked_mul(length_miles)?)
}

/// Whole-barrel physical linefill rounded half-up (e.g. `277,262 bbl` for 100 mi of 23.25-in ID).
pub fn pipe_linefill_whole_bbl(
    id_inches: Rational,
    length_miles: Rational,
) -> Result<i128, BatchError> {
    let exact = pipe_linefill_bbl_exact(id_inches, length_miles)?;
    Ok(exact.round(RoundingMode::HalfUp)?.value)
}

/// Evidenced title-owner class for a linefill lot (`INV-LIQ-05`, R5-ext1 C-08).
/// Carrier ownership is NEVER a default!
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum TitleOwner {
    Shipper(String),
    Carrier(String),
    Affiliate(String),
    JointVenture(String),
    Shared(Vec<String>),
}

impl TitleOwner {
    #[must_use]
    pub fn column_key(&self) -> String {
        match self {
            Self::Shipper(id) => format!("shipper:{id}"),
            Self::Carrier(id) => format!("carrier:{id}"),
            Self::Affiliate(id) => format!("affiliate:{id}"),
            Self::JointVenture(id) => format!("jv:{id}"),
            Self::Shared(ids) => format!("shared:{}", ids.join("+")),
        }
    }

    #[must_use]
    pub const fn owner_class(&self) -> &'static str {
        match self {
            Self::Shipper(_) => "shipper",
            Self::Carrier(_) => "carrier",
            Self::Affiliate(_) => "affiliate",
            Self::JointVenture(_) => "joint_venture",
            Self::Shared(_) => "shared",
        }
    }
}

/// Lifecycle state of a per-lot shipper-exit return obligation (`BD-161` lot state).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReturnObligationState {
    OpenDue,
    SettledInKind,
    SettledInCash,
}

/// Lot-level return obligation created upon shipper exit (`INV-LIQ-05`, `KA-LIQ-05`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnObligation {
    pub obligation_id: String,
    pub owner: TitleOwner,
    pub custodian: String,
    pub exit_date: CivilDate,
    pub quantity_bbl: Rational,
    pub replacement_needed_bbl: Rational,
    pub tariff_clause: String,
    pub state: ReturnObligationState,
    pub digest: Digest,
}

/// Single evidenced title lot inside a `LinefillRecord` (`lfl_`, §18.2, §18.3.4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinefillLot {
    pub lot_id: String,
    pub owner: TitleOwner,
    /// Physical custodian (e.g. carrier). Custody alone NEVER confers title (C-08).
    pub custodian: String,
    pub quantity_bbl: Rational,
    pub basis: LiqBasis,
    pub grade: String,
    pub funded_by: String,
    pub accounting_policy: String,
    pub tariff_clause: String,
    /// Tariff maximum entitlement for this lot (if set, exceeding it fires `FPLINE-REF-764`).
    pub tariff_cap_bbl: Option<Rational>,
    pub return_obligation: Option<ReturnObligation>,
    /// `OPEN-LIQ-4`: MUST be `false` — asserting rate-base treatment of carrier linefill refuses `764`.
    pub rate_base_treatment_asserted: bool,
    /// True if mis-classified as carrier revenue -> structurally forbidden for shipper linefill!
    pub booked_as_carrier_revenue: bool,
}

/// Segment linefill record (`lfl_`, §18.2, `INV-LIQ-05`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinefillRecord {
    pub linefill_id: String,
    pub segment_id: String,
    pub basis: LiqBasis,
    pub physical_pipe_bbl: Rational,
    pub required_tank_heel_bbl: Rational,
    pub total_required_bbl: Rational,
    pub valuation_basis: String,
    pub lots: Vec<LinefillLot>,
    pub digest: Digest,
}

impl ClassifiedOutput for LinefillRecord {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl LinefillRecord {
    /// Validate and construct a `LinefillRecord` (`lfl_`), enforcing:
    /// - `FPLINE-REF-102 TitleUnbalanced`: `Σ lots.quantity_bbl == physical_pipe_bbl + required_tank_heel_bbl`
    ///   on the same declared `LiqBasis`.
    /// - `FPLINE-REF-764 LinefillBeyondTariff`: no lot exceeds `tariff_cap_bbl`, no shipper lot is
    ///   booked as carrier revenue, and `OPEN-LIQ-4` no rate-base treatment is asserted.
    pub fn build_validated(
        segment_id: impl Into<String>,
        basis: LiqBasis,
        physical_pipe_bbl: Rational,
        required_tank_heel_bbl: Rational,
        valuation_basis: impl Into<String>,
        lots: Vec<LinefillLot>,
    ) -> Result<Self, BatchError> {
        let segment_id = segment_id.into();
        let valuation_basis = valuation_basis.into();
        if physical_pipe_bbl.numerator() <= 0 || required_tank_heel_bbl.numerator() < 0 {
            return Err(BatchError::InvalidInput {
                field: "physical_pipe_bbl",
                detail: "physical_pipe_bbl must be > 0 and tank heel >= 0".into(),
            });
        }
        let total_required_bbl = physical_pipe_bbl.checked_add(required_tank_heel_bbl)?;
        if lots.is_empty() {
            return Err(BatchError::TitleUnbalanced {
                segment_id,
                expected_bbl_num: total_required_bbl.numerator(),
                expected_bbl_den: total_required_bbl.denominator(),
                lots_sum_num: 0,
                lots_sum_den: 1,
                detail: "linefill has zero evidenced title lots; custody alone creates no title (C-08)".into(),
            });
        }

        let mut lots_sum = Rational::ZERO;
        for lot in &lots {
            if lot.basis != basis {
                return Err(BatchError::TitleUnbalanced {
                    segment_id: segment_id.clone(),
                    expected_bbl_num: total_required_bbl.numerator(),
                    expected_bbl_den: total_required_bbl.denominator(),
                    lots_sum_num: lots_sum.numerator(),
                    lots_sum_den: lots_sum.denominator(),
                    detail: format!("lot `{}` basis does not match segment linefill basis", lot.lot_id),
                });
            }
            if lot.quantity_bbl.numerator() < 0 {
                return Err(BatchError::InvalidInput {
                    field: "lot.quantity_bbl",
                    detail: format!("lot `{}` has negative quantity", lot.lot_id),
                });
            }
            if lot.tariff_clause.trim().is_empty() {
                return Err(BatchError::LinefillBeyondTariff {
                    segment_id: segment_id.clone(),
                    detail: format!("lot `{}` is missing tariff_clause citation", lot.lot_id),
                });
            }
            if lot.rate_base_treatment_asserted {
                return Err(BatchError::LinefillBeyondTariff {
                    segment_id: segment_id.clone(),
                    detail: format!(
                        "OPEN-LIQ-4: lot `{}` must not assert rate-base treatment of carrier linefill",
                        lot.lot_id
                    ),
                });
            }
            if matches!(lot.owner, TitleOwner::Shipper(_)) && lot.booked_as_carrier_revenue {
                return Err(BatchError::LinefillBeyondTariff {
                    segment_id: segment_id.clone(),
                    detail: format!(
                        "INV-LIQ-05: tariff-required shipper linefill lot `{}` is never carrier revenue",
                        lot.lot_id
                    ),
                });
            }
            if let Some(cap) = lot.tariff_cap_bbl
                && cmp_rat(lot.quantity_bbl, cap)? == Ordering::Greater
            {
                return Err(BatchError::LinefillBeyondTariff {
                    segment_id: segment_id.clone(),
                    detail: format!(
                        "lot `{}` demanded linefill exceeds tariff cap on segment `{segment_id}`",
                        lot.lot_id
                    ),
                });
            }
            lots_sum = lots_sum.checked_add(lot.quantity_bbl)?;
        }

        if lots_sum != total_required_bbl {
            return Err(BatchError::TitleUnbalanced {
                segment_id,
                expected_bbl_num: total_required_bbl.numerator(),
                expected_bbl_den: total_required_bbl.denominator(),
                lots_sum_num: lots_sum.numerator(),
                lots_sum_den: lots_sum.denominator(),
                detail: "sum of linefill title lots does not equal segment physical linefill (INV-LIQ-05)".into(),
            });
        }

        let mut rec = Self {
            linefill_id: String::new(),
            segment_id,
            basis,
            physical_pipe_bbl,
            required_tank_heel_bbl,
            total_required_bbl,
            valuation_basis,
            lots,
            digest: Digest::from_bytes([0u8; 32]),
        };
        rec.recompute_id_and_digest();
        Ok(rec)
    }

    fn recompute_id_and_digest(&mut self) {
        let mut h = Hasher::new();
        h.update(b"fpline.batch.linefill.v1\0");
        hash_str(&mut h, &self.segment_id);
        hash_rat(&mut h, self.physical_pipe_bbl);
        hash_rat(&mut h, self.required_tank_heel_bbl);
        hash_str(&mut h, &self.valuation_basis);
        for lot in &self.lots {
            hash_str(&mut h, &lot.lot_id);
            hash_str(&mut h, &lot.owner.column_key());
            hash_str(&mut h, &lot.custodian);
            hash_rat(&mut h, lot.quantity_bbl);
            hash_str(&mut h, &lot.tariff_clause);
            if let Some(ref ob) = lot.return_obligation {
                hash_str(&mut h, &ob.obligation_id);
                hash_rat(&mut h, ob.quantity_bbl);
            }
        }
        self.digest = h.finalize();
        self.linefill_id = format!("lfl_{}", &self.digest.to_hex()[..16]);
    }

    /// Summarize linefill strictly by `TitleOwner` column (NOT by custodian!).
    /// Proves that a carrier-custodied shipper lot lands in `shipper:<id>`, never `carrier:<id>`.
    pub fn owner_columns(&self) -> Result<BTreeMap<String, Rational>, BatchError> {
        let mut cols: BTreeMap<String, Rational> = BTreeMap::new();
        for lot in &self.lots {
            let key = lot.owner.column_key();
            let cur = cols.get(&key).copied().unwrap_or(Rational::ZERO);
            cols.insert(key, cur.checked_add(lot.quantity_bbl)?);
        }
        Ok(cols)
    }

    /// Process a shipper exit from the segment: attaches a lot-level `ReturnObligation` and equal
    /// replacement need (`INV-LIQ-05`, `KA-LIQ-05`).
    ///
    /// **Idempotent on replay:** re-invoking for the same `(shipper_id, exit_date, tariff_clause)`
    /// preserves the existing `ReturnObligation` with zero duplicate posting!
    pub fn process_shipper_exit(
        &mut self,
        shipper_id: &str,
        exit_date: CivilDate,
        tariff_clause: &str,
    ) -> Result<Vec<ReturnObligation>, BatchError> {
        if tariff_clause.trim().is_empty() {
            return Err(BatchError::LinefillBeyondTariff {
                segment_id: self.segment_id.clone(),
                detail: "shipper exit return obligation requires tariff_clause".into(),
            });
        }
        let mut out = Vec::new();
        for lot in &mut self.lots {
            let is_shipper = matches!(&lot.owner, TitleOwner::Shipper(s) if s == shipper_id);
            if !is_shipper {
                continue;
            }
            if let Some(ref existing) = lot.return_obligation
                && existing.exit_date == exit_date
                && existing.tariff_clause == tariff_clause
            {
                // Idempotent replay: preserve existing obligation without creating a second posting!
                out.push(existing.clone());
                continue;
            }
            let mut oh = Hasher::new();
            oh.update(b"fpline.batch.linefill_return_ob.v1\0");
            hash_str(&mut oh, &self.segment_id);
            hash_str(&mut oh, &lot.lot_id);
            hash_str(&mut oh, shipper_id);
            hash_str(&mut oh, &exit_date.to_string());
            hash_rat(&mut oh, lot.quantity_bbl);
            hash_str(&mut oh, tariff_clause);
            let digest = oh.finalize();
            let ob = ReturnObligation {
                obligation_id: format!("rtob_{}", &digest.to_hex()[..16]),
                owner: lot.owner.clone(),
                custodian: lot.custodian.clone(),
                exit_date,
                quantity_bbl: lot.quantity_bbl,
                replacement_needed_bbl: lot.quantity_bbl,
                tariff_clause: tariff_clause.to_owned(),
                state: ReturnObligationState::OpenDue,
                digest,
            };
            lot.return_obligation = Some(ob.clone());
            out.push(ob);
        }
        if out.is_empty() {
            return Err(BatchError::InvalidInput {
                field: "shipper_id",
                detail: format!("no linefill lot owned by shipper `{shipper_id}` on segment `{}`", self.segment_id),
            });
        }
        self.recompute_id_and_digest();
        Ok(out)
    }
}

/// Terminal tank record (`tnk_`, §18.2, `OPEN-LIQ-3`: service jurisdiction is per-service, never defaulted).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tank {
    pub tank_id: String,
    pub terminal: String,
    pub shell_capacity_bbl: Rational,
    pub heel_bbl: Rational,
    pub working_capacity_bbl: Rational,
    pub inventory_by_owner: BTreeMap<String, Rational>,
    pub service: String,
}

impl Tank {
    pub fn new(
        tank_id: impl Into<String>,
        terminal: impl Into<String>,
        shell_capacity_bbl: Rational,
        heel_bbl: Rational,
        inventory_by_owner: BTreeMap<String, Rational>,
        service: impl Into<String>,
    ) -> Result<Self, BatchError> {
        let tank_id = tank_id.into();
        if !tank_id.starts_with("tnk_") {
            return Err(BatchError::InvalidInput {
                field: "tank_id",
                detail: "tank_id must start with `tnk_`".into(),
            });
        }
        if cmp_rat(heel_bbl, Rational::ZERO)? == Ordering::Less
            || cmp_rat(heel_bbl, shell_capacity_bbl)? == Ordering::Greater
        {
            return Err(BatchError::InvalidInput {
                field: "heel_bbl",
                detail: "tank heel must satisfy 0 <= heel <= shell_capacity".into(),
            });
        }
        let working_capacity_bbl = shell_capacity_bbl.checked_sub(heel_bbl)?;
        Ok(Self {
            tank_id,
            terminal: terminal.into(),
            shell_capacity_bbl,
            heel_bbl,
            working_capacity_bbl,
            inventory_by_owner,
            service: service.into(),
        })
    }
}
