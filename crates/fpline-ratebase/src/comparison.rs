//! D-11 comparison against an externally reviewed RM26-6 workbook manifest.
//! Source custody and extraction belong to BD-060. This comparison does not
//! authenticate a supplied manifest or issue a Coupon gate record.

use crate::kahn::{KahnReceipt, compare_rational};
use fpline_core::{CanonicalF64, Digest, hash::hash};
use fpline_units::Rational;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Workpaper {
    Nopr,
    Final,
}

impl Workpaper {
    pub const fn accession(self) -> &'static str {
        match self {
            Self::Nopr => "20251120-3018",
            Self::Final => "20260424-4000",
        }
    }

    pub const fn answer_cell(self) -> &'static str {
        match self {
            Self::Nopr => "'Exhibit 1'!C11",
            Self::Final => "Exh1!D12",
        }
    }

    pub const fn counts(self) -> (usize, usize) {
        match self {
            Self::Nopr => (196, 156),
            Self::Final => (195, 155),
        }
    }

    // Exact differential in trillionths of a percentage point (D-11).
    const fn answer_trillionths(self) -> i128 {
        match self {
            Self::Nopr => -1_423_294_048_624,
            Self::Final => -547_985_307_557,
        }
    }

    pub const fn published_display(self) -> &'static str {
        match self {
            Self::Nopr => "-1.42",
            Self::Final => "-0.55",
        }
    }
}

/// One independently extracted eligible filer. Weights are the exact
/// base-year barrel-miles, including for rows outside the retained band.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExpectedRow {
    pub cid: String,
    pub base_barrel_miles: Rational,
    pub retained: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkpaperManifest {
    workpaper: Workpaper,
    workbook_blake3: Digest,
    extracted_input_digest: Digest,
    rows: Vec<ExpectedRow>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ManifestError {
    Counts { eligible: usize, retained: usize },
    InvalidCid(String),
    DuplicateCid(String),
    NonPositiveWeight(String),
}

impl WorkpaperManifest {
    /// The source owner supplies independently pinned workbook bytes' BLAKE3,
    /// canonical numerical input identity, and an expected cohort. Constructing
    /// a manifest from the candidate's own receipt supplies no independent evidence.
    pub fn new(
        workpaper: Workpaper,
        workbook_blake3: Digest,
        extracted_input_digest: Digest,
        mut rows: Vec<ExpectedRow>,
    ) -> Result<Self, ManifestError> {
        let eligible = rows.len();
        let retained = rows.iter().filter(|row| row.retained).count();
        if (eligible, retained) != workpaper.counts() {
            return Err(ManifestError::Counts { eligible, retained });
        }
        rows.sort_by(|left, right| left.cid.cmp(&right.cid));
        for (index, row) in rows.iter().enumerate() {
            let cid = row.cid.as_bytes();
            if cid.len() != 7 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit) {
                return Err(ManifestError::InvalidCid(row.cid.clone()));
            }
            if index > 0 && rows[index - 1].cid == row.cid {
                return Err(ManifestError::DuplicateCid(row.cid.clone()));
            }
            if !row.base_barrel_miles.is_positive() {
                return Err(ManifestError::NonPositiveWeight(row.cid.clone()));
            }
        }
        Ok(Self { workpaper, workbook_blake3, extracted_input_digest, rows })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplayMismatch {
    WorkbookBytes { expected: Digest, observed: Digest },
    EligibleCount { expected: usize, observed: usize },
    EligibleCid { expected: String, observed: String },
    Retention { cid: String, expected: bool, observed: bool },
    BaseWeight { cid: String, expected: Rational, observed: Rational },
    ExtractedInputs { expected: Digest, observed: Digest },
}

/// Available only after workbook, cohort, weights and input identity agree.
/// The signed residual is candidate minus the frozen D-11 answer, in pp.
#[derive(Clone, Debug, PartialEq)]
pub struct NumericalComparison {
    workpaper: Workpaper,
    workbook_blake3: Digest,
    input_digest: Digest,
    receipt_digest: Digest,
    observed_pp: CanonicalF64,
    signed_residual_pp: CanonicalF64,
    within_tolerance: bool,
    observed_display: String,
}

impl NumericalComparison {
    pub const fn workpaper(&self) -> Workpaper { self.workpaper }
    pub const fn workbook_blake3(&self) -> Digest { self.workbook_blake3 }
    pub const fn input_digest(&self) -> Digest { self.input_digest }
    pub const fn receipt_digest(&self) -> Digest { self.receipt_digest }
    pub const fn observed_pp(&self) -> CanonicalF64 { self.observed_pp }
    pub const fn signed_residual_pp(&self) -> CanonicalF64 { self.signed_residual_pp }
    pub const fn within_tolerance(&self) -> bool { self.within_tolerance }
    pub fn observed_display(&self) -> &str { &self.observed_display }

    pub fn agrees(&self) -> bool {
        self.within_tolerance && self.observed_display == self.workpaper.published_display()
    }
}

fn within_tolerance(workpaper: Workpaper, observed: CanonicalF64) -> bool {
    // Both reference values (including their +/- 1e-9 pp bands) are strictly
    // inside [-2, -0.25]. There a binary64 value has an exact, bounded rational
    // representation. Compare it to decimal bounds directly: subtracting two
    // rounded floats could admit the first representable number outside a band.
    let value = observed.get();
    if !(-2.0..=-0.25).contains(&value) {
        return false;
    }
    let bits = observed.to_bits();
    let mantissa = i128::from((1_u64 << 52) | (bits & ((1_u64 << 52) - 1)));
    let exponent = (bits >> 52) & 0x7ff;
    let exact = Rational::new(-mantissa, 1_u128 << (1075 - exponent)).unwrap();
    let center = workpaper.answer_trillionths();
    let lower = Rational::new(center - 1000, 1_000_000_000_000).unwrap();
    let upper = Rational::new(center + 1000, 1_000_000_000_000).unwrap();
    !compare_rational(exact, lower).is_lt() && !compare_rational(exact, upper).is_gt()
}

/// Compare an existing Kahn result to a reviewed manifest. The workbook byte
/// check is local content integrity, not verification of the source owner's
/// authority. The receipt carries its numerical input digest, which includes
/// the PPI cells and both cost and volume endpoints for every CID.
pub fn compare_workpaper(
    manifest: &WorkpaperManifest,
    workbook_bytes: &[u8],
    receipt: &KahnReceipt,
) -> Result<NumericalComparison, ReplayMismatch> {
    let observed_hash = hash(workbook_bytes);
    if observed_hash != manifest.workbook_blake3 {
        return Err(ReplayMismatch::WorkbookBytes {
            expected: manifest.workbook_blake3, observed: observed_hash,
        });
    }
    if receipt.eligible_count() != manifest.rows.len() {
        return Err(ReplayMismatch::EligibleCount {
            expected: manifest.rows.len(), observed: receipt.eligible_count(),
        });
    }
    for (expected, candidate) in manifest.rows.iter().zip(receipt.rows()) {
        let observed = candidate.row();
        if expected.cid != observed.cid() {
            return Err(ReplayMismatch::EligibleCid {
                expected: expected.cid.clone(), observed: observed.cid().to_owned(),
            });
        }
        if expected.retained != candidate.retained() {
            return Err(ReplayMismatch::Retention {
                cid: expected.cid.clone(), expected: expected.retained, observed: candidate.retained(),
            });
        }
        if expected.base_barrel_miles != observed.base_barrel_miles() {
            return Err(ReplayMismatch::BaseWeight {
                cid: expected.cid.clone(), expected: expected.base_barrel_miles,
                observed: observed.base_barrel_miles(),
            });
        }
    }
    if manifest.extracted_input_digest != receipt.input_digest() {
        return Err(ReplayMismatch::ExtractedInputs {
            expected: manifest.extracted_input_digest, observed: receipt.input_digest(),
        });
    }
    let observed_pp = receipt.differential_pp();
    let target = manifest.workpaper.answer_trillionths() as f64 / 1e12;
    let residual = observed_pp.get() - target;
    Ok(NumericalComparison {
        workpaper: manifest.workpaper,
        workbook_blake3: observed_hash,
        input_digest: receipt.input_digest(),
        receipt_digest: receipt.digest(),
        observed_pp,
        // The finite candidate minus either O(1) target cannot overflow.
        signed_residual_pp: CanonicalF64::new(if residual == 0.0 { 0.0 } else { residual }).unwrap(),
        within_tolerance: within_tolerance(manifest.workpaper, observed_pp),
        observed_display: format!("{:.2}", observed_pp.get()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_decimal_tolerance_rejects_adjacent_outside_floats() {
        // Each pair straddles an exact decimal endpoint at adjacent IEEE values.
        for (oracle, inside, outside) in [
            (Workpaper::Nopr, 0xbff6_c5cf_fb3b_9faa, 0xbff6_c5cf_fb3b_9fab),
            (Workpaper::Nopr, 0xbff6_c5cf_fab2_2f4c, 0xbff6_c5cf_fab2_2f4b),
            (Workpaper::Final, 0xbfe1_8918_7c5e_1ae6, 0xbfe1_8918_7c5e_1ae7),
            (Workpaper::Final, 0xbfe1_8918_7b4b_3a29, 0xbfe1_8918_7b4b_3a28),
        ] {
            assert!(within_tolerance(oracle, CanonicalF64::new(f64::from_bits(inside)).unwrap()));
            assert!(!within_tolerance(oracle, CanonicalF64::new(f64::from_bits(outside)).unwrap()));
        }
    }
}
