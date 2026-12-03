//! D-11's five-year Kahn calculation over explicitly admitted exact operands.
//!
//! Selection is exact: rows are ordered by rational growth and the inclusive
//! percentile boundaries are compared without floating-point rounding. Means
//! use a fixed balanced binary64 reduction in canonical CID order, avoiding
//! products of hundreds of unrelated rational denominators. Fifth roots use
//! the sole software `fpline_core::det` boundary. These numerical receipts are
//! not independent oracles, error bounds, or evidence of source admission.
mod exact;
use exact::compare_interpolation;
pub(crate) use exact::compare_rational;

use fpline_core::{
    CanonicalF64, ClassifiedOutput, Digest, OutputClass, det, hash::hash, pairwise_sum,
};
use fpline_units::Rational;
use std::{cmp::Ordering, fmt};

pub const MAX_KAHN_ROWS: usize = 4096;
const METHOD: &[u8] = b"fpline.ratebase.kahn.type7.full-median.base-bm.separate-fifth-roots.v1\0";

/// Calculation-source identity, including the exact-selection helper. Build
/// flags, dependency pins and source authenticity remain with the candidate
/// declaration; this digest alone is not a qualification certificate.
pub fn function_digest() -> Digest {
    let mut bytes = METHOD.to_vec();
    bytes.extend_from_slice(b"function\0");
    for source in [
        include_bytes!("kahn.rs").as_slice(),
        include_bytes!("kahn/exact.rs").as_slice(),
    ] {
        bytes.extend_from_slice(&(source.len() as u64).to_le_bytes());
        bytes.extend_from_slice(source);
    }
    hash(&bytes)
}

/// An explicit admitted convention. A PERCENTILE.EXC workbook must not silently
/// become type 7; the named unsupported alternative yields a typed refusal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuantileConvention {
    Type7,
    Type6,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KahnError {
    EmptyCohort,
    TooManyRows,
    InvalidCid,
    DuplicateCid,
    NonPositiveBaseCost,
    NegativeEndCost,
    NonPositiveBarrelMiles,
    NonPositivePpi,
    UnsupportedQuantile,
    ArithmeticOverflow,
    NonFiniteResult,
    EmptyTrim,
    InvalidAnnualization,
}
impl fmt::Display for KahnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyCohort => "Kahn calculation needs an explicit eligible cohort",
            Self::TooManyRows => "Kahn cohort exceeds its row bound",
            Self::InvalidCid => "Kahn row requires a canonical FERC CID",
            Self::DuplicateCid => "Kahn cohort contains a duplicate CID",
            Self::NonPositiveBaseCost => "Kahn base cost must be positive",
            Self::NegativeEndCost => "Kahn endpoint cost is outside the real growth domain",
            Self::NonPositiveBarrelMiles => "Kahn endpoint barrel-miles must be positive",
            Self::NonPositivePpi => "Kahn PPI endpoints must be positive",
            Self::UnsupportedQuantile => {
                "workbook quantile convention is not implemented; no substitution made"
            }
            Self::ArithmeticOverflow => "exact Kahn operand exceeds the rational boundary",
            Self::NonFiniteResult => "Kahn calculation produced a nonfinite numerical component",
            Self::EmptyTrim => "Kahn inclusive percentile band contains no eligible row",
            Self::InvalidAnnualization => {
                "Kahn annualization is outside the nonnegative growth-factor domain"
            }
        })
    }
}
impl std::error::Error for KahnError {}

/// Exact numerical operands for one eligible filer. Costs use compatible USD
/// units and both denominators the same barrel-mile basis. The source adapter
/// owns currency, period, basis and evidence admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KahnRow {
    cid: String,
    base_cost: Rational,
    end_cost: Rational,
    base_barrel_miles: Rational,
    end_barrel_miles: Rational,
}
impl KahnRow {
    pub fn new(
        cid: impl Into<String>,
        base_cost: Rational,
        end_cost: Rational,
        base_barrel_miles: Rational,
        end_barrel_miles: Rational,
    ) -> Result<Self, KahnError> {
        let cid = cid.into();
        if cid.len() != 7
            || !cid.starts_with('C')
            || !cid.as_bytes()[1..].iter().all(u8::is_ascii_digit)
        {
            return Err(KahnError::InvalidCid);
        }
        if !base_cost.is_positive() {
            return Err(KahnError::NonPositiveBaseCost);
        }
        if end_cost.numerator() < 0 {
            return Err(KahnError::NegativeEndCost);
        }
        if !base_barrel_miles.is_positive() || !end_barrel_miles.is_positive() {
            return Err(KahnError::NonPositiveBarrelMiles);
        }
        Ok(Self {
            cid,
            base_cost,
            end_cost,
            base_barrel_miles,
            end_barrel_miles,
        })
    }
    pub fn cid(&self) -> &str {
        &self.cid
    }
    pub const fn base_cost(&self) -> Rational {
        self.base_cost
    }
    pub const fn end_cost(&self) -> Rational {
        self.end_cost
    }
    pub const fn base_barrel_miles(&self) -> Rational {
        self.base_barrel_miles
    }
    pub const fn end_barrel_miles(&self) -> Rational {
        self.end_barrel_miles
    }
    fn growth(&self) -> Result<Rational, KahnError> {
        // Cancel the complete expression before forming any product; a large
        // cost/BM intermediate must not overflow before a reciprocal cancels it.
        ratio_minus_one(
            vec![
                self.end_cost.numerator() as u128,
                self.base_barrel_miles.numerator() as u128,
                self.base_cost.denominator(),
                self.end_barrel_miles.denominator(),
            ],
            vec![
                self.end_cost.denominator(),
                self.base_barrel_miles.denominator(),
                self.base_cost.numerator() as u128,
                self.end_barrel_miles.numerator() as u128,
            ],
        )
    }
}

/// Numerical declaration, not workbook provenance. Canonical CID order binds
/// both the input digest and every reduction independent of arrival order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KahnInput {
    rows: Vec<KahnRow>,
    ppi_base: Rational,
    ppi_end: Rational,
    convention: QuantileConvention,
    digest: Digest,
}
impl KahnInput {
    pub fn new(
        mut rows: Vec<KahnRow>,
        ppi_base: Rational,
        ppi_end: Rational,
        convention: QuantileConvention,
    ) -> Result<Self, KahnError> {
        if rows.is_empty() {
            return Err(KahnError::EmptyCohort);
        }
        if rows.len() > MAX_KAHN_ROWS {
            return Err(KahnError::TooManyRows);
        }
        if !ppi_base.is_positive() || !ppi_end.is_positive() {
            return Err(KahnError::NonPositivePpi);
        }
        if convention != QuantileConvention::Type7 {
            return Err(KahnError::UnsupportedQuantile);
        }
        rows.sort_by(|a, b| a.cid.cmp(&b.cid));
        if rows.windows(2).any(|pair| pair[0].cid == pair[1].cid) {
            return Err(KahnError::DuplicateCid);
        }
        let mut bytes = METHOD.to_vec();
        bytes.extend_from_slice(b"input\0");
        bytes.extend_from_slice(&(rows.len() as u64).to_le_bytes());
        for row in &rows {
            bytes.extend_from_slice(row.cid.as_bytes());
            for value in [
                row.base_cost,
                row.end_cost,
                row.base_barrel_miles,
                row.end_barrel_miles,
            ] {
                push_rational(&mut bytes, value);
            }
        }
        push_rational(&mut bytes, ppi_base);
        push_rational(&mut bytes, ppi_end);
        let digest = hash(&bytes);
        Ok(Self {
            rows,
            ppi_base,
            ppi_end,
            convention,
            digest,
        })
    }
    pub fn rows(&self) -> &[KahnRow] {
        &self.rows
    }
    pub const fn ppi_base(&self) -> Rational {
        self.ppi_base
    }
    pub const fn ppi_end(&self) -> Rational {
        self.ppi_end
    }
    pub const fn convention(&self) -> QuantileConvention {
        self.convention
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

/// Exact interpolation `(1-fraction)*lower + fraction*upper`, including when
/// its reduced fraction cannot fit the public i128/u128 Rational. Selection
/// uses the exact witness, never its binary64 approximation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuantileWitness {
    lower: Rational,
    upper: Rational,
    fraction: Rational,
    value: CanonicalF64,
}
impl QuantileWitness {
    fn new(
        lower: Rational,
        upper: Rational,
        numerator: u128,
        denominator: u128,
    ) -> Result<Self, KahnError> {
        let fraction = Rational::new(numerator as i128, denominator)
            .map_err(|_| KahnError::ArithmeticOverflow)?;
        let value = if numerator == 0 || lower == upper {
            rational_float(lower)?
        } else {
            let f = rational_float(fraction)?.get();
            finite(
                pairwise_sum(&[
                    (1.0 - f) * rational_float(lower)?.get(),
                    f * rational_float(upper)?.get(),
                ])
                .map_err(|_| KahnError::NonFiniteResult)?,
            )?
        };
        Ok(Self {
            lower,
            upper,
            fraction,
            value,
        })
    }
    pub const fn lower(&self) -> Rational {
        self.lower
    }
    pub const fn upper(&self) -> Rational {
        self.upper
    }
    pub const fn fraction(&self) -> Rational {
        self.fraction
    }
    pub const fn value(&self) -> CanonicalF64 {
        self.value
    }
    /// Exact ordering of this witness relative to `value`.
    pub fn compare(&self, value: Rational) -> Ordering {
        compare_interpolation(self.lower, self.upper, self.fraction, value)
    }
    /// Obtain a Rational where its narrow boundary can hold the fraction.
    /// Failure does not prevent exact selection or the main calculation.
    pub fn exact_value(&self) -> Result<Rational, KahnError> {
        if self.fraction == Rational::ZERO || self.lower == self.upper {
            return Ok(self.lower);
        }
        let left_weight = Rational::ONE
            .checked_sub(self.fraction)
            .map_err(|_| KahnError::ArithmeticOverflow)?;
        self.lower
            .checked_mul(left_weight)
            .and_then(|left| {
                self.upper
                    .checked_mul(self.fraction)
                    .and_then(|right| left.checked_add(right))
            })
            .map_err(|_| KahnError::ArithmeticOverflow)
    }
    fn growth_factor(&self) -> Result<CanonicalF64, KahnError> {
        if self.fraction == Rational::ZERO || self.lower == self.upper {
            return growth_factor_float(self.lower);
        }
        let f = rational_float(self.fraction)?.get();
        finite(
            pairwise_sum(&[
                (1.0 - f) * growth_factor_float(self.lower)?.get(),
                f * growth_factor_float(self.upper)?.get(),
            ])
            .map_err(|_| KahnError::NonFiniteResult)?,
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KahnRowResult {
    row: KahnRow,
    growth: Rational,
    retained: bool,
}
impl KahnRowResult {
    pub fn row(&self) -> &KahnRow {
        &self.row
    }
    pub const fn growth(&self) -> Rational {
        self.growth
    }
    pub const fn retained(&self) -> bool {
        self.retained
    }
}

/// Fractional five-year growth, not percentage points. `band_median` is only
/// a diagnostic; it never contributes to the differential.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KahnStatistics {
    pub full_median: CanonicalF64,
    pub trimmed_mean: CanonicalF64,
    pub weighted_trimmed_mean: CanonicalF64,
    pub band_median: CanonicalF64,
}
/// The nonnegative bases actually passed to the fifth roots. Computing
/// `1+rounded_growth` loses tiny positive factors near a 100% decline. These
/// instead reduce exact per-row `1+c` under the same median/mean definitions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KahnAnnualizationFactors {
    pub full_median: CanonicalF64,
    pub trimmed_mean: CanonicalF64,
    pub weighted_trimmed_mean: CanonicalF64,
    pub ppi: CanonicalF64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KahnAnnualized {
    pub full_median: CanonicalF64,
    pub trimmed_mean: CanonicalF64,
    pub weighted_trimmed_mean: CanonicalF64,
    pub mean: CanonicalF64,
    pub ppi: CanonicalF64,
}

/// Numerical receipt, not a known-answer PASS or source admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KahnReceipt {
    input_digest: Digest,
    function_digest: Digest,
    digest: Digest,
    rows: Vec<KahnRowResult>,
    retained_count: usize,
    lower_quantile: QuantileWitness,
    upper_quantile: QuantileWitness,
    full_median: QuantileWitness,
    band_median: QuantileWitness,
    statistics: KahnStatistics,
    annualization_factors: KahnAnnualizationFactors,
    annualized: KahnAnnualized,
    ppi_growth: Rational,
    differential_pp: CanonicalF64,
}
impl KahnReceipt {
    pub fn rows(&self) -> &[KahnRowResult] {
        &self.rows
    }
    pub fn eligible_count(&self) -> usize {
        self.rows.len()
    }
    pub const fn retained_count(&self) -> usize {
        self.retained_count
    }
    pub fn lower_quantile(&self) -> &QuantileWitness {
        &self.lower_quantile
    }
    pub fn upper_quantile(&self) -> &QuantileWitness {
        &self.upper_quantile
    }
    pub fn full_median(&self) -> &QuantileWitness {
        &self.full_median
    }
    pub fn band_median(&self) -> &QuantileWitness {
        &self.band_median
    }
    pub const fn statistics(&self) -> &KahnStatistics {
        &self.statistics
    }
    pub const fn annualization_factors(&self) -> &KahnAnnualizationFactors {
        &self.annualization_factors
    }
    pub const fn annualized(&self) -> &KahnAnnualized {
        &self.annualized
    }
    pub const fn ppi_growth(&self) -> Rational {
        self.ppi_growth
    }
    pub const fn differential_pp(&self) -> CanonicalF64 {
        self.differential_pp
    }
    pub const fn input_digest(&self) -> Digest {
        self.input_digest
    }
    pub const fn function_digest(&self) -> Digest {
        self.function_digest
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

/// Compute the shared D-11 method. Every supplied row is eligible; selection
/// of the declared input universe remains the source adapter's responsibility.
pub fn compute_kahn(input: &KahnInput) -> Result<KahnReceipt, KahnError> {
    let mut rows: Vec<_> = input
        .rows
        .iter()
        .map(|row| {
            Ok(KahnRowResult {
                row: row.clone(),
                growth: row.growth()?,
                retained: false,
            })
        })
        .collect::<Result<_, KahnError>>()?;
    let mut sorted: Vec<_> = rows
        .iter()
        .map(|row| (row.growth, row.row.cid.as_str()))
        .collect();
    sorted.sort_by(|a, b| compare_rational(a.0, b.0).then_with(|| a.1.cmp(b.1)));
    let sorted: Vec<_> = sorted.into_iter().map(|(growth, _)| growth).collect();
    let lower_quantile = quantile(&sorted, 1, 10)?;
    let upper_quantile = quantile(&sorted, 9, 10)?;
    let full_median = quantile(&sorted, 1, 2)?;
    for row in &mut rows {
        row.retained = lower_quantile.compare(row.growth) != Ordering::Greater
            && upper_quantile.compare(row.growth) != Ordering::Less;
    }
    let retained: Vec<_> = rows.iter().filter(|row| row.retained).collect();
    if retained.is_empty() {
        return Err(KahnError::EmptyTrim);
    }
    let mut band: Vec<_> = retained.iter().map(|row| row.growth).collect();
    band.sort_by(|a, b| compare_rational(*a, *b));
    let band_median = quantile(&band, 1, 2)?;
    // All reductions use canonical CID order, including ties. Do not reduce
    // worker chunks or replace these with arrival-order accumulations.
    let growths: Vec<_> = retained
        .iter()
        .map(|row| rational_float(row.growth).map(CanonicalF64::get))
        .collect::<Result<_, _>>()?;
    let weights: Vec<_> = retained
        .iter()
        .map(|row| rational_float(row.row.base_barrel_miles).map(CanonicalF64::get))
        .collect::<Result<_, _>>()?;
    let factors: Vec<_> = retained
        .iter()
        .map(|row| growth_factor_float(row.growth).map(CanonicalF64::get))
        .collect::<Result<_, _>>()?;
    let weight_sum = pairwise_sum(&weights).map_err(|_| KahnError::NonFiniteResult)?;
    if weight_sum <= 0.0 {
        return Err(KahnError::NonPositiveBarrelMiles);
    }
    let statistics = KahnStatistics {
        full_median: full_median.value,
        trimmed_mean: mean(&growths)?,
        weighted_trimmed_mean: weighted_mean(&growths, &weights, weight_sum)?,
        band_median: band_median.value,
    };
    let annualization_factors = KahnAnnualizationFactors {
        full_median: full_median.growth_factor()?,
        trimmed_mean: mean(&factors)?,
        weighted_trimmed_mean: weighted_mean(&factors, &weights, weight_sum)?,
        ppi: finite(rational_float(input.ppi_end)?.get() / rational_float(input.ppi_base)?.get())?,
    };
    let ppi_growth = ratio_minus_one(
        vec![
            input.ppi_end.numerator() as u128,
            input.ppi_base.denominator(),
        ],
        vec![
            input.ppi_end.denominator(),
            input.ppi_base.numerator() as u128,
        ],
    )?;
    let a_median = annualize_factor(annualization_factors.full_median.get())?;
    let a_mean = annualize_factor(annualization_factors.trimmed_mean.get())?;
    let a_weighted = annualize_factor(annualization_factors.weighted_trimmed_mean.get())?;
    let a_average = mean(&[a_median.get(), a_mean.get(), a_weighted.get()])?;
    let a_ppi = annualize_factor(annualization_factors.ppi.get())?;
    let annualized = KahnAnnualized {
        full_median: a_median,
        trimmed_mean: a_mean,
        weighted_trimmed_mean: a_weighted,
        mean: a_average,
        ppi: a_ppi,
    };
    let differential_pp = finite(100.0 * (a_average.get() - a_ppi.get()))?;
    let retained_count = retained.len();
    let function_digest = function_digest();
    let mut bytes = METHOD.to_vec();
    bytes.extend_from_slice(b"receipt\0");
    bytes.extend_from_slice(input.digest.as_bytes());
    bytes.extend_from_slice(function_digest.as_bytes());
    for row in &rows {
        bytes.extend_from_slice(row.row.cid.as_bytes());
        push_rational(&mut bytes, row.growth);
        bytes.push(u8::from(row.retained));
    }
    for witness in [&lower_quantile, &upper_quantile, &full_median, &band_median] {
        for value in [witness.lower, witness.upper, witness.fraction] {
            push_rational(&mut bytes, value);
        }
        bytes.extend_from_slice(&witness.value.to_le_bytes());
    }
    for value in [
        statistics.full_median,
        statistics.trimmed_mean,
        statistics.weighted_trimmed_mean,
        statistics.band_median,
        annualization_factors.full_median,
        annualization_factors.trimmed_mean,
        annualization_factors.weighted_trimmed_mean,
        annualization_factors.ppi,
        annualized.full_median,
        annualized.trimmed_mean,
        annualized.weighted_trimmed_mean,
        annualized.mean,
        annualized.ppi,
        differential_pp,
    ] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    push_rational(&mut bytes, ppi_growth);
    let digest = hash(&bytes);
    Ok(KahnReceipt {
        input_digest: input.digest,
        function_digest,
        digest,
        rows,
        retained_count,
        lower_quantile,
        upper_quantile,
        full_median,
        band_median,
        statistics,
        annualization_factors,
        annualized,
        ppi_growth,
        differential_pp,
    })
}

fn quantile(
    sorted: &[Rational],
    numerator: usize,
    denominator: usize,
) -> Result<QuantileWitness, KahnError> {
    if sorted.is_empty() {
        return Err(KahnError::EmptyTrim);
    }
    // Type 7: zero-based index (n-1)*p, using exact integer index arithmetic.
    let position = (sorted.len() - 1) * numerator;
    let lower = position / denominator;
    let remainder = position % denominator;
    let upper = if remainder == 0 { lower } else { lower + 1 };
    QuantileWitness::new(
        sorted[lower],
        sorted[upper],
        remainder as u128,
        denominator as u128,
    )
}
fn mean(values: &[f64]) -> Result<CanonicalF64, KahnError> {
    if values.is_empty() {
        return Err(KahnError::EmptyTrim);
    }
    finite(pairwise_sum(values).map_err(|_| KahnError::NonFiniteResult)? / values.len() as f64)
}
fn weighted_mean(
    values: &[f64],
    weights: &[f64],
    weight_sum: f64,
) -> Result<CanonicalF64, KahnError> {
    let products: Vec<_> = values
        .iter()
        .zip(weights)
        .map(|(value, weight)| finite(value * weight).map(CanonicalF64::get))
        .collect::<Result<_, _>>()?;
    finite(pairwise_sum(&products).map_err(|_| KahnError::NonFiniteResult)? / weight_sum)
}
fn growth_factor_float(growth: Rational) -> Result<CanonicalF64, KahnError> {
    let denominator = growth.denominator();
    let numerator = if growth.numerator() < 0 {
        Some(
            denominator
                .checked_sub(growth.numerator().unsigned_abs())
                .ok_or(KahnError::InvalidAnnualization)?,
        )
    } else {
        denominator.checked_add(growth.numerator() as u128)
    };
    match numerator {
        Some(numerator) => finite(numerator as f64 / denominator as f64),
        // Only a positive factor can exceed u128 here; adding one cannot
        // cancel it and its magnitude is still safely within binary64.
        None => finite(1.0 + rational_float(growth)?.get()),
    }
}
fn annualize_factor(factor: f64) -> Result<CanonicalF64, KahnError> {
    if factor < 0.0 {
        return Err(KahnError::InvalidAnnualization);
    }
    finite(det::pow(factor, 1.0 / 5.0).map_err(|_| KahnError::NonFiniteResult)? - 1.0)
}
fn rational_float(value: Rational) -> Result<CanonicalF64, KahnError> {
    finite(value.numerator() as f64 / value.denominator() as f64)
}
fn finite(value: f64) -> Result<CanonicalF64, KahnError> {
    CanonicalF64::new(if value == 0.0 { 0.0 } else { value })
        .map_err(|_| KahnError::NonFiniteResult)
}
fn push_rational(bytes: &mut Vec<u8>, value: Rational) {
    bytes.extend_from_slice(&value.numerator().to_le_bytes());
    bytes.extend_from_slice(&value.denominator().to_le_bytes());
}
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}
fn ratio_minus_one(
    mut numerators: Vec<u128>,
    mut denominators: Vec<u128>,
) -> Result<Rational, KahnError> {
    if numerators.contains(&0) {
        return Ok(Rational::from_integer(-1));
    }
    for numerator in &mut numerators {
        for denominator in &mut denominators {
            let common = gcd(*numerator, *denominator);
            *numerator /= common;
            *denominator /= common;
        }
    }
    let product = |factors: Vec<u128>| {
        factors
            .into_iter()
            .try_fold(1_u128, |a, b| a.checked_mul(b))
            .ok_or(KahnError::ArithmeticOverflow)
    };
    let numerator = product(numerators)?;
    let denominator = product(denominators)?;
    let negative = numerator < denominator;
    let magnitude = numerator.abs_diff(denominator);
    let difference = if negative && magnitude == 1_u128 << 127 {
        i128::MIN
    } else {
        let magnitude = i128::try_from(magnitude).map_err(|_| KahnError::ArithmeticOverflow)?;
        if negative { -magnitude } else { magnitude }
    };
    Rational::new(difference, denominator).map_err(|_| KahnError::ArithmeticOverflow)
}

impl ClassifiedOutput for KahnRow {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl ClassifiedOutput for KahnInput {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}
impl ClassifiedOutput for KahnRowResult {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl ClassifiedOutput for QuantileWitness {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}
impl ClassifiedOutput for KahnStatistics {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}
impl ClassifiedOutput for KahnAnnualizationFactors {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}
impl ClassifiedOutput for KahnAnnualized {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}
impl ClassifiedOutput for KahnReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_selection_does_not_collapse_close_binary64_values() {
        let n = 1_i128 << 100;
        let a = Rational::new(n, (n + 1) as u128).unwrap();
        let b = Rational::new(n + 1, (n + 2) as u128).unwrap();
        assert_eq!(rational_float(a).unwrap(), rational_float(b).unwrap());
        assert_eq!(compare_rational(a, b), Ordering::Less);
        let mid = QuantileWitness::new(a, b, 1, 2).unwrap();
        assert_eq!(mid.compare(a), Ordering::Greater);
        assert_eq!(mid.compare(b), Ordering::Less);
        assert_eq!(mid.exact_value(), Err(KahnError::ArithmeticOverflow));
    }
    #[test]
    fn row_growth_cancels_all_endpoint_factors_first() {
        let large = Rational::from_integer(i128::MAX);
        let row = KahnRow::new("C000001", large, large, large, large).unwrap();
        assert_eq!(row.growth().unwrap(), Rational::ZERO);
    }
    #[test]
    fn zero_endpoint_cost_has_a_real_fifth_root() {
        let row = KahnRow::new(
            "C000001",
            Rational::ONE,
            Rational::ZERO,
            Rational::ONE,
            Rational::ONE,
        )
        .unwrap();
        let input = KahnInput::new(
            vec![row],
            Rational::ONE,
            Rational::ONE,
            QuantileConvention::Type7,
        )
        .unwrap();
        let receipt = compute_kahn(&input).unwrap();
        assert_eq!(receipt.differential_pp().get(), -100.0);
        assert_eq!(receipt.retained_count(), 1);
        assert_eq!(receipt.function_digest(), function_digest());
    }
}
