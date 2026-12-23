//! Quality bank (`KA-LIQ-02`, §18.3.5, `INV-LIQ-03`, R5-ext1 C-07, §38.2 Prices law).
//!
//! Computes the physical blend FIRST strictly from conserved extensive totals (standard volume,
//! mass, component mass) using shared `fpline-units` kinds (`LiquidVolume`, `MassKind`,
//! `DensityKind`), derives intensive properties (`ρ_blend`, `w_S_blend`, `API_60F` — NEVER
//! averaging API gravity!), and settles money SECOND on the filed billing basis via
//! `fpline_money::Price::quote` (enforcing `FPLINE-REF-182` on `kg × USD/bbl`).
//!
//! Zero bare floating-point types or casts (`INV-CORE-13`).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher};
use fpline_money::{Ccy, Money, Price};
use fpline_units::{
    BasisId, Density, ExactQty, KindAndBasis, LiqBasis, LiquidVolume, Mass, Rational, Registry,
    RoundingMode, RoundingRule, constants,
};

use crate::error::{BatchError, abs_rat, cmp_rat, format_rat_scaled, hash_rat, hash_str};

/// Exact ASTM / API 60°F pure-water density in kg/m³ (`999.016 kg/m³`).
/// Gives `API(900.0 kg/m³) = 25.5675 -> 25.57` and `mean(API(800), API(1000)) = 27.5308 -> 27.53`,
/// matching R5-sims `c07_qbank_basis.py` and `BD-161` KA-LIQ-02 exactly!
pub const WATER_DENSITY_60F_NUM: i128 = 999_016;
pub const WATER_DENSITY_60F_DEN: u128 = 1_000;

/// Exact API gravity at 60°F from density `ρ` in kg/m³:
/// `API = 141.5 / (ρ / 999.016) - 131.5 = (141.5 * 999.016) / ρ - 131.5`.
pub fn api_gravity_from_density_kg_m3(density_kg_m3: Rational) -> Result<Rational, BatchError> {
    if !density_kg_m3.is_positive() {
        return Err(BatchError::InvalidInput {
            field: "density_kg_m3",
            detail: "density must be positive".into(),
        });
    }
    let water = Rational::new(WATER_DENSITY_60F_NUM, WATER_DENSITY_60F_DEN)?;
    let sg = density_kg_m3.checked_div(water)?;
    let c141_5 = Rational::new(1_415, 10)?;
    let c131_5 = Rational::new(1_315, 10)?;
    Ok(c141_5.checked_div(sg)?.checked_sub(c131_5)?)
}

/// Reject any attempt to use an arithmetic average of API gravities as a physical blend property
/// (R5-ext1 C-07: API gravity is hyperbolic in density and NEVER additive!).
pub fn reject_api_mean_as_blend(
    tender_densities_kg_m3: &[Rational],
    candidate_api: Rational,
) -> Result<(), BatchError> {
    if tender_densities_kg_m3.len() < 2 {
        return Ok(());
    }
    let mut sum_api = Rational::ZERO;
    for &rho in tender_densities_kg_m3 {
        sum_api = sum_api.checked_add(api_gravity_from_density_kg_m3(rho)?)?;
    }
    let mean_api = sum_api.checked_div(Rational::from_integer(
        i128::try_from(tender_densities_kg_m3.len()).unwrap_or(1),
    ))?;
    let diff = abs_rat(candidate_api.checked_sub(mean_api)?)?;
    // If candidate matches the arithmetic mean of APIs (within 0.01 API) while densities differ:
    let all_equal = tender_densities_kg_m3
        .windows(2)
        .all(|w| w[0] == w[1]);
    if !all_equal && cmp_rat(diff, Rational::new(1, 100)?)? != Ordering::Greater {
        return Err(BatchError::QualityBankMethodUnfiled {
            detail: format!(
                "R5-ext1 C-07: arithmetic mean API ({}) is rejected as a blend property; derive API strictly from conserved blended density",
                format_rat_scaled(mean_api, 2)?
            ),
        });
    }
    Ok(())
}

/// Typed extensive tender entering a monthly quality bank (using shared `fpline-units` kinds).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualityTender {
    pub shipper_id: String,
    pub assay_id: String,
    /// Optional prior assay superseded by this corrected assay (D-07 / Claim supersession).
    pub supersedes_assay_id: Option<String>,
    /// Standard liquid volume (`ExactQty<LiquidVolume>`, e.g. `bbl` at `Gsv60F`).
    pub std_volume: ExactQty<LiquidVolume>,
    /// Conserved total mass (`ExactQty<MassKind>`, `kg`).
    pub total_mass: Mass,
    /// Intensive density at cited standard state (`ExactQty<DensityKind>`, `kg/m³`).
    pub density: Density,
    /// Conserved sulfur component mass (`ExactQty<MassKind>`, `kg`).
    pub sulfur_mass: Mass,
    pub standard_state: LiqBasis,
    /// Sulfur mass fraction as the assay declared it. The masses above are rounded to 1e-6 kg, and
    /// a fraction rebuilt from them has a denominator so large that a bank of ordinary tenders
    /// overflows exact arithmetic.
    sulfur_mass_fraction: Rational,
}

impl QualityTender {
    /// Construct a physically consistent `QualityTender` from `(volume_bbl, density_kg_m3, sulfur_mass_fraction)`
    /// using exact `fpline_units::constants::barrel_cubic_metres()`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_bbl_density_sulfur(
        shipper_id: impl Into<String>,
        assay_id: impl Into<String>,
        supersedes_assay_id: Option<String>,
        volume_bbl: Rational,
        density_kg_m3: Rational,
        sulfur_mass_fraction: Rational,
        standard_state: LiqBasis,
        vol_basis: BasisId,
        mass_basis: BasisId,
        dens_basis: BasisId,
        registry: &Registry,
    ) -> Result<Self, BatchError> {
        if !volume_bbl.is_positive() || !density_kg_m3.is_positive() {
            return Err(BatchError::InvalidInput {
                field: "tender",
                detail: "tender volume and density must be positive".into(),
            });
        }
        if cmp_rat(sulfur_mass_fraction, Rational::ZERO)? == Ordering::Less
            || cmp_rat(sulfur_mass_fraction, Rational::ONE)? == Ordering::Greater
        {
            return Err(BatchError::InvalidInput {
                field: "sulfur_mass_fraction",
                detail: "sulfur mass fraction must lie in [0, 1]".into(),
            });
        }
        let vol_m3 = volume_bbl.checked_mul(constants::barrel_cubic_metres())?;
        let total_mass_kg = vol_m3.checked_mul(density_kg_m3)?;
        let sulfur_mass_kg = total_mass_kg.checked_mul(sulfur_mass_fraction)?;

        // Store high-precision exact decimal quantities (scale 6) in shared `fpline-units` types.
        let vol_scaled = volume_bbl.round_scaled(6, RoundingMode::HalfUp)?.value;
        let mass_scaled = total_mass_kg.round_scaled(6, RoundingMode::HalfUp)?.value;
        let dens_scaled = density_kg_m3.round_scaled(6, RoundingMode::HalfUp)?.value;
        let sulf_scaled = sulfur_mass_kg.round_scaled(6, RoundingMode::HalfUp)?.value;

        let std_volume = ExactQty::<LiquidVolume>::new(vol_scaled, 6, 6, 2, vol_basis, registry)?;
        let total_mass = Mass::new(mass_scaled, 6, 6, 3, mass_basis.clone(), registry)?;
        let density = Density::new(dens_scaled, 6, 6, 3, dens_basis, registry)?;
        let sulfur_mass = Mass::new(sulf_scaled, 6, 6, 6, mass_basis, registry)?;

        Ok(Self {
            shipper_id: shipper_id.into(),
            assay_id: assay_id.into(),
            supersedes_assay_id,
            std_volume,
            total_mass,
            density,
            sulfur_mass,
            standard_state,
            sulfur_mass_fraction,
        })
    }

    /// Exact tender sulfur mass fraction `w_S`, as declared by the assay.
    #[must_use]
    pub const fn sulfur_mass_fraction(&self) -> Rational {
        self.sulfur_mass_fraction
    }

    /// `V * rho` in bbl kg/m³: the tender's exact mass before the barrel-to-m³ constant, which is
    /// the same for every tender and so belongs outside the sums.
    fn barrel_density(&self) -> Result<Rational, BatchError> {
        Ok(self.std_volume.as_rational()?.checked_mul(self.density.as_rational()?)?)
    }
}

/// Physical blend derived strictly from conserved extensive sums (NEVER from price schedules or API means!).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhysicalBlend {
    pub standard_state: LiqBasis,
    pub total_std_volume_bbl: Rational,
    pub total_std_volume_m3: Rational,
    pub total_mass_kg: Rational,
    pub total_sulfur_mass_kg: Rational,
    pub blend_density_kg_m3: Rational,
    pub blend_api_60f: Rational,
    pub blend_sulfur_mass_fraction: Rational,
    pub digest: Digest,
}

impl ClassifiedOutput for PhysicalBlend {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Compute physical blend strictly from extensive sums, using each tender's exact mass `V_i * rho_i`:
/// `V_tot = Σ V_i`, `m_tot = Σ m_i`, `m_S,tot = Σ m_S,i`,
/// `ρ_blend = m_tot / V_tot_m3`, `w_S,blend = m_S,tot / m_tot`, `API_blend = API(ρ_blend)`.
pub fn compute_physical_blend(tenders: &[QualityTender]) -> Result<PhysicalBlend, BatchError> {
    if tenders.is_empty() {
        return Err(BatchError::InvalidInput {
            field: "tenders",
            detail: "quality bank requires at least one tender".into(),
        });
    }
    let state = tenders[0].standard_state;
    let mut sum_vol_bbl = Rational::ZERO;
    // Mass and sulfur mass, each still to be multiplied by the barrel-to-m³ constant.
    let mut sum_mass = Rational::ZERO;
    let mut sum_sulfur = Rational::ZERO;

    for t in tenders {
        if t.standard_state != state {
            return Err(BatchError::InvalidInput {
                field: "standard_state",
                detail: "all tenders in a physical blend must share one declared LiqBasis standard state".into(),
            });
        }
        let mass = t.barrel_density()?;
        sum_vol_bbl = sum_vol_bbl.checked_add(t.std_volume.as_rational()?)?;
        sum_mass = sum_mass.checked_add(mass)?;
        sum_sulfur = sum_sulfur.checked_add(mass.checked_mul(t.sulfur_mass_fraction)?)?;
    }

    let barrel_m3 = constants::barrel_cubic_metres();
    let sum_vol_m3 = sum_vol_bbl.checked_mul(barrel_m3)?;
    let sum_mass_kg = sum_mass.checked_mul(barrel_m3)?;
    let sum_sulf_kg = sum_sulfur.checked_mul(barrel_m3)?;
    let blend_density_kg_m3 = sum_mass.checked_div(sum_vol_bbl)?;
    let blend_sulfur_mass_fraction = sum_sulfur.checked_div(sum_mass)?;
    let blend_api_60f = api_gravity_from_density_kg_m3(blend_density_kg_m3)?;

    let mut h = Hasher::new();
    h.update(b"fpline.batch.physical_blend.v1\0");
    hash_rat(&mut h, sum_vol_bbl);
    hash_rat(&mut h, sum_mass_kg);
    hash_rat(&mut h, sum_sulf_kg);
    hash_rat(&mut h, blend_density_kg_m3);
    hash_rat(&mut h, blend_sulfur_mass_fraction);
    hash_rat(&mut h, blend_api_60f);

    Ok(PhysicalBlend {
        standard_state: state,
        total_std_volume_bbl: sum_vol_bbl,
        total_std_volume_m3: sum_vol_m3,
        total_mass_kg: sum_mass_kg,
        total_sulfur_mass_kg: sum_sulf_kg,
        blend_density_kg_m3,
        blend_api_60f,
        blend_sulfur_mass_fraction,
        digest: h.finalize(),
    })
}

/// Billing basis for quality-bank money settlement (enforced via §38.2 Prices law `REF-182`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BillingBasis {
    /// Settled per standard barrel (`liq_volume`, `USD/bbl` or `CAD/bbl`).
    PerBarrel { basis: BasisId },
    /// Settled per kilogram (`mass`, `USD/kg` or `CAD/kg`).
    PerKilogram { basis: BasisId },
}

impl BillingBasis {
    #[must_use]
    pub fn kind_and_basis(&self) -> KindAndBasis {
        match self {
            Self::PerBarrel { basis } => KindAndBasis {
                kind: "liq_volume",
                basis: basis.clone(),
            },
            Self::PerKilogram { basis } => KindAndBasis {
                kind: "mass",
                basis: basis.clone(),
            },
        }
    }
}

/// Explicit zero-sum case declaration required on every filed quality-bank method (§18.3.5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ZeroSumDeclaration {
    /// Case 1: linear schedule on one additive measure — nets to zero within rounding (`±$0.01`).
    PoolBalancingAdditiveMeasure,
    /// Case 2: non-zero residual governed by a cited residual key.
    CitedResidualKey {
        residual_key: String,
        tariff_clause: String,
    },
    /// Case 3: explicit non-zero-sum design with named residual bearer.
    NonZeroSumNamedBearer {
        bearer: String,
        tariff_clause: String,
    },
    /// Missing residual declaration -> refuses `FPLINE-REF-155 QualityBankNotNetting` if `|ΣQB| > $0.01`!
    Undeclared,
}

/// Filed quality-bank valuation schedule `v(q)` (§18.3.5, `KA-LIQ-02`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QualitySchedule {
    /// Linear sulfur valuation `v(w_S) = slope_per_1pct * (w_S * 100)` (e.g. `-$0.50/bbl per 1% S`).
    LinearSulfur {
        tariff_clause: String,
        ccy: Ccy,
        billing_basis: BillingBasis,
        /// Value change in major currency per 1% (0.01 mass fraction) of sulfur (e.g. `-1/2` = `-$0.50`).
        dollars_per_1pct_sulfur: Rational,
    },
    /// Multi-component linear vector `v(ρ, w_S) = a*(ρ - ρ_ref) + b*(w_S*100 - S_ref_pct)`.
    DensityAndSulfurVector {
        tariff_clause: String,
        ccy: Ccy,
        billing_basis: BillingBasis,
        ref_density_kg_m3: Rational,
        dollars_per_kg_m3: Rational,
        ref_sulfur_pct: Rational,
        dollars_per_1pct_sulfur: Rational,
    },
    /// Nonlinear filed tiered sulfur penalty: linear below `threshold_pct`, steeper quadratic/tiered
    /// penalty above `threshold_pct`, with explicit tariff rounding per entry.
    NonlinearTieredSulfur {
        tariff_clause: String,
        ccy: Ccy,
        billing_basis: BillingBasis,
        base_dollars_per_1pct: Rational,
        threshold_pct: Rational,
        excess_quadratic_dollars_per_pct2: Rational,
    },
    /// Unfiled method -> refuses `FPLINE-REF-765 QualityBankMethodUnfiled`!
    UnfiledMethod { reason: String },
}

impl QualitySchedule {
    fn evaluate_unit_value(&self, density_kg_m3: Rational, sulfur_frac: Rational) -> Result<Rational, BatchError> {
        let hundred = Rational::from_integer(100);
        let s_pct = sulfur_frac.checked_mul(hundred)?;
        match self {
            Self::LinearSulfur {
                dollars_per_1pct_sulfur,
                ..
            } => Ok(dollars_per_1pct_sulfur.checked_mul(s_pct)?),
            Self::DensityAndSulfurVector {
                ref_density_kg_m3,
                dollars_per_kg_m3,
                ref_sulfur_pct,
                dollars_per_1pct_sulfur,
                ..
            } => {
                let d_term = density_kg_m3
                    .checked_sub(*ref_density_kg_m3)?
                    .checked_mul(*dollars_per_kg_m3)?;
                let s_term = s_pct
                    .checked_sub(*ref_sulfur_pct)?
                    .checked_mul(*dollars_per_1pct_sulfur)?;
                Ok(d_term.checked_add(s_term)?)
            }
            Self::NonlinearTieredSulfur {
                base_dollars_per_1pct,
                threshold_pct,
                excess_quadratic_dollars_per_pct2,
                ..
            } => {
                let linear = base_dollars_per_1pct.checked_mul(s_pct)?;
                let excess = s_pct.checked_sub(*threshold_pct)?;
                if excess.is_positive() {
                    let quad = excess
                        .checked_mul(excess)?
                        .checked_mul(*excess_quadratic_dollars_per_pct2)?;
                    Ok(linear.checked_add(quad)?)
                } else {
                    Ok(linear)
                }
            }
            Self::UnfiledMethod { reason } => Err(BatchError::QualityBankMethodUnfiled {
                detail: format!("quality bank adjustment method is not on file: {reason}"),
            }),
        }
    }

    fn meta(&self) -> Result<(&str, Ccy, &BillingBasis), BatchError> {
        match self {
            Self::LinearSulfur {
                tariff_clause,
                ccy,
                billing_basis,
                ..
            }
            | Self::DensityAndSulfurVector {
                tariff_clause,
                ccy,
                billing_basis,
                ..
            }
            | Self::NonlinearTieredSulfur {
                tariff_clause,
                ccy,
                billing_basis,
                ..
            } => {
                if tariff_clause.trim().is_empty() {
                    return Err(BatchError::QualityBankMethodUnfiled {
                        detail: "quality bank schedule is missing tariff_clause".into(),
                    });
                }
                Ok((tariff_clause.as_str(), *ccy, billing_basis))
            }
            Self::UnfiledMethod { reason } => Err(BatchError::QualityBankMethodUnfiled {
                detail: format!("quality bank method not on file: {reason}"),
            }),
        }
    }
}

/// Per-shipper quality-bank settlement entry (`qbe_`, §18.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualityBankEntry {
    pub entry_id: String,
    pub shipper_id: String,
    pub month_label: String,
    pub assay_id: String,
    pub supersedes_assay_id: Option<String>,
    pub std_volume_bbl: Rational,
    pub mass_kg: Rational,
    pub sulfur_mass_kg: Rational,
    pub density_kg_m3: Rational,
    pub api_60f: Rational,
    pub sulfur_mass_fraction: Rational,
    pub billing_kind: String,
    pub billing_basis: String,
    pub value_differential_major: Rational,
    pub adjustment: Money,
}

/// Full monthly quality-bank settlement (`KA-LIQ-02`, §18.3.5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualityBankSettlement {
    pub month_label: String,
    pub tariff_clause: String,
    pub physical_blend: PhysicalBlend,
    pub zero_sum_case: ZeroSumDeclaration,
    pub entries: BTreeMap<String, QualityBankEntry>,
    /// Exact unrounded sum `Σ_s Qty_s · (v(q_s) - v(q̄))` in major currency units.
    pub sum_qb_exact_major: Rational,
    /// Exact residual rounded once to minor units under the governing tariff rounding rule
    /// (e.g., `+$111.11` = `11_111` cents on the R5-sims `c07_qbank_basis.py` sulfur case).
    pub sum_qb_money: Money,
    /// Sum of individually cent-rounded shipper postings (within `±N/2` cents of `sum_qb_money`).
    pub sum_qb_entries_money: Money,
    pub digest: Digest,
}

impl ClassifiedOutput for QualityBankSettlement {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Enforce §38.2 Prices law (`FPLINE-REF-182`) when posting a `Price` against a `Mass` quantity
/// (e.g., rejecting `kg × USD/bbl` before ANY money posts!).
pub fn quote_mass_against_price(
    price: &Price,
    mass_qty: &Mass,
    rounding: &RoundingRule,
) -> Result<Money, BatchError> {
    let expected = price.per();
    let observed = mass_qty.kind_and_basis();
    if *expected != observed {
        return Err(BatchError::CurrencyMismatch {
            expected_kind: expected.kind.to_owned(),
            expected_basis: expected.basis.as_str().to_owned(),
            observed_kind: observed.kind.to_owned(),
            observed_basis: observed.basis.as_str().to_owned(),
            detail: format!(
                "§38.2 Prices law (C-07): cannot settle {} ({}) against price denominated per {} ({})",
                observed.kind,
                observed.basis.as_str(),
                expected.kind,
                expected.basis.as_str()
            ),
        });
    }
    Ok(price.quote(mass_qty, rounding)?.amount)
}

/// Enforce §38.2 Prices law (`FPLINE-REF-182`) when posting a `Price` against a `LiquidVolume` quantity.
pub fn quote_volume_against_price(
    price: &Price,
    vol_qty: &ExactQty<LiquidVolume>,
    rounding: &RoundingRule,
) -> Result<Money, BatchError> {
    let expected = price.per();
    let observed = vol_qty.kind_and_basis();
    if *expected != observed {
        return Err(BatchError::CurrencyMismatch {
            expected_kind: expected.kind.to_owned(),
            expected_basis: expected.basis.as_str().to_owned(),
            observed_kind: observed.kind.to_owned(),
            observed_basis: observed.basis.as_str().to_owned(),
            detail: format!(
                "§38.2 Prices law (C-07): cannot settle {} ({}) against price denominated per {} ({})",
                observed.kind,
                observed.basis.as_str(),
                expected.kind,
                expected.basis.as_str()
            ),
        });
    }
    Ok(price.quote(vol_qty, rounding)?.amount)
}

/// Settle a quality bank: physical blend FIRST from conserved extensive totals, money SECOND on
/// the filed billing basis via `fpline_money::Price::quote`.
pub fn settle_quality_bank(
    month_label: &str,
    tenders: &[QualityTender],
    schedule: &QualitySchedule,
    zero_sum_case: ZeroSumDeclaration,
    rounding: &RoundingRule,
) -> Result<QualityBankSettlement, BatchError> {
    // 1. Validate schedule is filed (`FPLINE-REF-765` if unfiled).
    let (tariff_clause, ccy, billing_basis) = schedule.meta()?;

    // 2. Resolve corrected assays (if a later tender supersedes an earlier assay_id for a shipper,
    //    keep the latest superseding tender so double-counting never occurs!).
    let mut superseded_ids = std::collections::BTreeSet::new();
    for t in tenders {
        if let Some(ref old) = t.supersedes_assay_id {
            superseded_ids.insert(old.as_str());
        }
    }
    let active_tenders: Vec<&QualityTender> = tenders
        .iter()
        .filter(|t| !superseded_ids.contains(t.assay_id.as_str()))
        .collect();
    if active_tenders.is_empty() {
        return Err(BatchError::InvalidInput {
            field: "tenders",
            detail: "no active tenders remain after assay supersession".into(),
        });
    }
    let owned_active: Vec<QualityTender> = active_tenders.iter().copied().cloned().collect();

    // 3. Physical blend FIRST (strictly from extensive totals, independent of all price schedules!).
    let physical_blend = compute_physical_blend(&owned_active)?;
    let v_blend = schedule.evaluate_unit_value(
        physical_blend.blend_density_kg_m3,
        physical_blend.blend_sulfur_mass_fraction,
    )?;

    // 4. Money settlement SECOND on the filed billing basis through `Price::quote`.
    let per = billing_basis.kind_and_basis();
    let mut entries = BTreeMap::new();
    let mut sum_qb_exact_major = Rational::ZERO;
    let mut sum_minor: i128 = 0;

    for t in &owned_active {
        let rho_s = t.density.as_rational()?;
        let w_s = t.sulfur_mass_fraction();
        let v_s = schedule.evaluate_unit_value(rho_s, w_s)?;
        let diff_major = v_s.checked_sub(v_blend)?;

        // Exact settlement contribution before cent rounding:
        let exact_qty_rat = match billing_basis {
            BillingBasis::PerBarrel { .. } => t.std_volume.as_rational()?,
            BillingBasis::PerKilogram { .. } => {
                t.barrel_density()?.checked_mul(constants::barrel_cubic_metres())?
            }
        };
        let exact_contrib = exact_qty_rat.checked_mul(diff_major)?;
        sum_qb_exact_major = sum_qb_exact_major.checked_add(exact_contrib)?;

        // Express unit price differential at scale 10 to preserve tariff precision through Price::quote.
        let diff_mantissa = diff_major.round_scaled(10, RoundingMode::HalfUp)?.value;
        let price = Price::new(ccy, diff_mantissa, 10, per.clone())?;
        let adjustment = match billing_basis {
            BillingBasis::PerBarrel { .. } => {
                quote_volume_against_price(&price, &t.std_volume, rounding)?
            }
            BillingBasis::PerKilogram { .. } => {
                quote_mass_against_price(&price, &t.total_mass, rounding)?
            }
        };
        sum_minor = sum_minor
            .checked_add(adjustment.minor())
            .ok_or_else(|| BatchError::InvalidInput {
                field: "sum_qb_money",
                detail: "i128 overflow summing quality bank cents".into(),
            })?;

        let api_s = api_gravity_from_density_kg_m3(rho_s)?;
        let mut eh = Hasher::new();
        eh.update(b"fpline.batch.qbe.v1\0");
        hash_str(&mut eh, month_label);
        hash_str(&mut eh, &t.shipper_id);
        hash_str(&mut eh, &t.assay_id);
        eh.update(&adjustment.minor().to_le_bytes());
        let entry_id = format!("qbe_{}", &eh.finalize().to_hex()[..16]);

        entries.insert(
            t.shipper_id.clone(),
            QualityBankEntry {
                entry_id,
                shipper_id: t.shipper_id.clone(),
                month_label: month_label.to_owned(),
                assay_id: t.assay_id.clone(),
                supersedes_assay_id: t.supersedes_assay_id.clone(),
                std_volume_bbl: t.std_volume.as_rational()?,
                mass_kg: t.total_mass.as_rational()?,
                sulfur_mass_kg: t.sulfur_mass.as_rational()?,
                density_kg_m3: rho_s,
                api_60f: api_s,
                sulfur_mass_fraction: w_s,
                billing_kind: per.kind.to_owned(),
                billing_basis: per.basis.as_str().to_owned(),
                value_differential_major: diff_major,
                adjustment,
            },
        );
    }

    // 5. Compute exact residual rounded once to minor units AND sum of rounded entries;
    //    enforce §18.3.5 three zero-sum cases:
    //    If |Σ QB| > $0.01 (1 minor cent), require an explicit CitedResidualKey or NonZeroSumNamedBearer;
    //    otherwise refuse `FPLINE-REF-155 QualityBankNotNetting`!
    let exact_residual_minor = sum_qb_exact_major
        .round_scaled(ccy.minor_scale(), rounding.mode())?
        .value;
    let abs_minor = exact_residual_minor.unsigned_abs().max(sum_minor.unsigned_abs());
    match &zero_sum_case {
        ZeroSumDeclaration::PoolBalancingAdditiveMeasure => {
            if abs_minor > 1 {
                return Err(BatchError::QualityBankNotNetting {
                    net_minor: exact_residual_minor,
                    currency: ccy.code().to_owned(),
                    detail: "pool-balancing quality bank residual exceeds ±$0.01 without residual key".into(),
                });
            }
        }
        ZeroSumDeclaration::CitedResidualKey { residual_key, .. } => {
            if residual_key.trim().is_empty() {
                return Err(BatchError::QualityBankNotNetting {
                    net_minor: exact_residual_minor,
                    currency: ccy.code().to_owned(),
                    detail: "cited residual key must be non-empty".into(),
                });
            }
        }
        ZeroSumDeclaration::NonZeroSumNamedBearer { bearer, .. } => {
            if bearer.trim().is_empty() {
                return Err(BatchError::QualityBankNotNetting {
                    net_minor: exact_residual_minor,
                    currency: ccy.code().to_owned(),
                    detail: "named residual bearer must be non-empty".into(),
                });
            }
        }
        ZeroSumDeclaration::Undeclared => {
            if abs_minor > 1 {
                return Err(BatchError::QualityBankNotNetting {
                    net_minor: exact_residual_minor,
                    currency: ccy.code().to_owned(),
                    detail: "non-zero quality bank residual lacks a cited residual key or named bearer (INV-LIQ-03)".into(),
                });
            }
        }
    }

    let sum_qb_money = Money::new(ccy, exact_residual_minor);
    let sum_qb_entries_money = Money::new(ccy, sum_minor);
    let mut h = Hasher::new();
    h.update(b"fpline.batch.qbank_settlement.v1\0");
    hash_str(&mut h, month_label);
    hash_str(&mut h, tariff_clause);
    h.update(physical_blend.digest.as_bytes());
    h.update(&exact_residual_minor.to_le_bytes());
    h.update(&sum_minor.to_le_bytes());
    for e in entries.values() {
        hash_str(&mut h, &e.entry_id);
        h.update(&e.adjustment.minor().to_le_bytes());
    }

    Ok(QualityBankSettlement {
        month_label: month_label.to_owned(),
        tariff_clause: tariff_clause.to_owned(),
        physical_blend,
        zero_sum_case,
        entries,
        sum_qb_exact_major,
        sum_qb_money,
        sum_qb_entries_money,
        digest: h.finalize(),
    })
}

/// Diagnostic comparison showing why a naive volume-weighted sulfur blend nets zero money on
/// barrels while mispricing physical sulfur (C-07 counterexample: `1.00% S` vs true `1.1111% S`,
/// pricing quality `0.1111` percentage points too low!).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VolumeWeightedDiagnostic {
    pub volume_weighted_sulfur_fraction: Rational,
    pub true_mass_weighted_sulfur_fraction: Rational,
    pub quality_underpricing_pct_points: Rational,
    pub volume_weighted_barrel_sum_major: Rational,
}

pub fn compare_volume_weighted_diagnostic(
    tenders: &[QualityTender],
    dollars_per_1pct_sulfur: Rational,
) -> Result<VolumeWeightedDiagnostic, BatchError> {
    let blend = compute_physical_blend(tenders)?;
    let mut weighted_s = Rational::ZERO;
    for t in tenders {
        let v = t.std_volume.as_rational()?;
        let w = t.sulfur_mass_fraction();
        weighted_s = weighted_s.checked_add(v.checked_mul(w)?)?;
    }
    let vol_w_s = weighted_s.checked_div(blend.total_std_volume_bbl)?;
    let hundred = Rational::from_integer(100);
    let underpricing_pct_pts = blend
        .blend_sulfur_mass_fraction
        .checked_sub(vol_w_s)?
        .checked_mul(hundred)?;

    let v_vol_blend = dollars_per_1pct_sulfur.checked_mul(vol_w_s.checked_mul(hundred)?)?;
    let mut sum_major = Rational::ZERO;
    for t in tenders {
        let v = t.std_volume.as_rational()?;
        let w = t.sulfur_mass_fraction();
        let v_s = dollars_per_1pct_sulfur.checked_mul(w.checked_mul(hundred)?)?;
        sum_major = sum_major.checked_add(v.checked_mul(v_s.checked_sub(v_vol_blend)?)?)?;
    }

    Ok(VolumeWeightedDiagnostic {
        volume_weighted_sulfur_fraction: vol_w_s,
        true_mass_weighted_sulfur_fraction: blend.blend_sulfur_mass_fraction,
        quality_underpricing_pct_points: underpricing_pct_pts,
        volume_weighted_barrel_sum_major: sum_major,
    })
}
