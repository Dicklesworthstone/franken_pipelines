use super::*;
use crate::workpaper::{WorkpaperDisposition, WorkpaperView};
use fpline_units::RoundingMode;
use std::collections::BTreeSet;

pub(super) fn compare(
    reconstruction: ReconstructionView,
    plan: &LineagePlan,
    workpaper: &WorkpaperView,
) -> Result<LineageComparisonView, LineageError> {
    let mut mismatches = Vec::new();
    let declared: BTreeMap<_, _> = plan
        .spec
        .rows
        .iter()
        .map(|row| (row.cid.as_str(), row))
        .collect();
    let observed: BTreeMap<_, _> = reconstruction
        .rows
        .iter()
        .map(|row| (row.cid.as_str(), row))
        .collect();
    let expected: BTreeMap<_, _> = workpaper
        .spec()
        .rows
        .iter()
        .map(|row| (row.cid.raw(), row))
        .collect();
    let all: BTreeSet<_> = declared.keys().chain(expected.keys()).copied().collect();
    let mut rows = Vec::new();
    for cid in all {
        let mut row = FilerComparison {
            cid: cid.to_owned(),
            workbook_cid_cell: expected.get(cid).map(|row| row.cid.cell().clone()),
            operands: BTreeMap::new(),
            verdict: RowComparisonVerdict::ExactTie,
        };
        let (Some(planned), Some(expected)) = (declared.get(cid), expected.get(cid)) else {
            mismatches.push(if declared.contains_key(cid) {
                RowMismatch::UnexpectedCid(cid.to_owned())
            } else {
                RowMismatch::MissingCid(cid.to_owned())
            });
            row.verdict = RowComparisonVerdict::Failed;
            rows.push(row);
            continue;
        };
        let actual = observed[cid];
        let eligible = matches!(planned.disposition, PlannedDisposition::Eligible { .. });
        if eligible != matches!(expected.disposition, WorkpaperDisposition::Eligible { .. }) {
            mismatches.push(RowMismatch::Disposition(cid.to_owned()));
            row.verdict = RowComparisonVerdict::Failed;
        }
        if let WorkpaperDisposition::Eligible { base, end } = &expected.disposition {
            for (field, expected) in [
                (Operand::BaseCost, &base.cost),
                (Operand::EndCost, &end.cost),
                (Operand::BaseBarrelMiles, &base.barrel_miles),
                (Operand::EndBarrelMiles, &end.barrel_miles),
            ] {
                let value = actual
                    .operands
                    .get(&field)
                    .and_then(|operand| operand.amount);
                let residual = value.and_then(|value| {
                    if value == expected.value() {
                        Some(Rational::ZERO)
                    } else {
                        value.checked_sub(expected.value()).ok()
                    }
                });
                row.operands.insert(
                    field,
                    OperandComparison {
                        cell: expected.cell().clone(),
                        observed: value,
                        expected: expected.value(),
                        residual,
                    },
                );
                if let Some(value) = value {
                    if value != expected.value() {
                        mismatches.push(RowMismatch::Operand {
                            cid: cid.to_owned(),
                            operand: field,
                            observed: value,
                            expected: expected.value(),
                            residual,
                        });
                        if field == Operand::BaseBarrelMiles {
                            mismatches.push(RowMismatch::BaseWeight {
                                cid: cid.to_owned(),
                                observed: value,
                                expected: expected.value(),
                            });
                        }
                        row.verdict = RowComparisonVerdict::Failed;
                    }
                } else if row.verdict != RowComparisonVerdict::Failed {
                    row.verdict = RowComparisonVerdict::Incomplete;
                }
            }
            if base.barrel_mile_basis != plan.spec.barrel_mile_basis
                || end.barrel_mile_basis != plan.spec.barrel_mile_basis
            {
                if !mismatches.contains(&RowMismatch::Basis) {
                    mismatches.push(RowMismatch::Basis);
                }
                row.verdict = RowComparisonVerdict::Failed;
            }
        }
        if actual.disposition == FilerDisposition::Incomplete
            && row.verdict != RowComparisonVerdict::Failed
        {
            row.verdict = RowComparisonVerdict::Incomplete;
        }
        rows.push(row);
    }
    if workpaper.spec().base_year != encoding::period_year(plan.spec.base_period)?
        || workpaper.spec().end_year != encoding::period_year(plan.spec.end_period)?
    {
        mismatches.push(RowMismatch::Period);
        // Equal values in different annual periods are not exact row ties.
        for row in &mut rows {
            row.verdict = RowComparisonVerdict::Failed;
        }
    }
    if workpaper.spec().ppi.series.raw() != plan.spec.ppi.series.as_str() {
        mismatches.push(RowMismatch::PpiSeries);
    }
    if workpaper.input().ppi_base() != plan.spec.ppi.base {
        mismatches.push(RowMismatch::PpiBase {
            observed: plan.spec.ppi.base,
            expected: workpaper.input().ppi_base(),
        });
    }
    if workpaper.input().ppi_end() != plan.spec.ppi.end {
        mismatches.push(RowMismatch::PpiEnd {
            observed: plan.spec.ppi.end,
            expected: workpaper.input().ppi_end(),
        });
    }
    if workpaper.input().convention() != plan.spec.quantiles {
        mismatches.push(RowMismatch::Quantiles);
    }
    let differential = if let Some(receipt) = &reconstruction.kahn {
        let observed: BTreeSet<_> = receipt
            .rows()
            .iter()
            .filter(|row| row.retained())
            .map(|row| row.row().cid())
            .collect();
        let expected: BTreeSet<_> = workpaper
            .receipt()
            .rows()
            .iter()
            .filter(|row| row.retained())
            .map(|row| row.row().cid())
            .collect();
        for cid in expected.difference(&observed) {
            mismatches.push(RowMismatch::MissingRetainedCid((*cid).to_owned()));
        }
        for cid in observed.difference(&expected) {
            mismatches.push(RowMismatch::UnexpectedRetainedCid((*cid).to_owned()));
        }
        let observed = receipt.differential_pp();
        let expected = workpaper.receipt().differential_pp();
        let numeric = (|| {
            let observed_display = exact_binary64(observed)?
                .round_scaled(2, RoundingMode::HalfEven)
                .ok()?;
            let expected_display = exact_binary64(expected)?
                .round_scaled(2, RoundingMode::HalfEven)
                .ok()?;
            let residual = CanonicalF64::new(observed.get() - expected.get()).ok()?;
            Some(DifferentialComparison {
                observed,
                expected,
                residual,
                observed_display,
                expected_display,
            })
        })();
        match &numeric {
            Some(value) if value.observed_display.value != value.expected_display.value => {
                mismatches.push(RowMismatch::Display)
            }
            None => mismatches.push(RowMismatch::NumericRange),
            _ => {}
        }
        numeric
    } else {
        None
    };
    let arithmetic_verdict =
        if !mismatches.is_empty() || reconstruction.arithmetic_status == ArithmeticStatus::Failed {
            RowComparisonVerdict::Failed
        } else if reconstruction.arithmetic_status == ArithmeticStatus::Incomplete {
            RowComparisonVerdict::Incomplete
        } else {
            RowComparisonVerdict::ExactTie
        };
    let mut view = LineageComparisonView {
        reconstruction,
        workpaper: workpaper.identity().clone(),
        rows,
        mismatches,
        arithmetic_verdict,
        differential,
        digest: Digest::from_bytes([0; 32]),
    };
    let mut out = Encoder::new(b"fpline.ratebase.lineage-workpaper-comparison/1\0");
    out.digest(function_digest());
    out.digest(view.reconstruction.digest);
    out.digest(workpaper.fingerprint());
    out.byte(match view.arithmetic_verdict {
        RowComparisonVerdict::ExactTie => 0,
        RowComparisonVerdict::Failed => 1,
        RowComparisonVerdict::Incomplete => 2,
    });
    out.u64(view.rows.len() as u64);
    for row in &view.rows {
        out.text(&row.cid);
        out.byte(match row.verdict {
            RowComparisonVerdict::ExactTie => 0,
            RowComparisonVerdict::Failed => 1,
            RowComparisonVerdict::Incomplete => 2,
        });
        match &row.workbook_cid_cell {
            None => out.byte(0),
            Some(cell) => {
                out.byte(1);
                out.text(cell.sheet());
                out.text(cell.a1());
            }
        }
        out.u64(row.operands.len() as u64);
        for (field, value) in &row.operands {
            out.byte(field.tag());
            out.text(value.cell.sheet());
            out.text(value.cell.a1());
            optional_rational(&mut out, value.observed);
            out.rational(value.expected);
            optional_rational(&mut out, value.residual);
        }
    }
    out.u64(view.mismatches.len() as u64);
    for mismatch in &view.mismatches {
        encode_mismatch(&mut out, mismatch);
    }
    match &view.differential {
        None => out.byte(0),
        Some(value) => {
            out.byte(1);
            out.u64(value.observed.to_bits());
            out.u64(value.expected.to_bits());
            out.u64(value.residual.to_bits());
            for display in [value.observed_display, value.expected_display] {
                out.bytes(&display.value.to_le_bytes());
                out.bytes(&display.remainder.to_le_bytes());
                out.bytes(&display.denominator.to_le_bytes());
                out.byte(u8::from(display.negative));
            }
        }
    }
    view.digest = out.finish();
    Ok(view)
}
fn optional_rational(out: &mut Encoder, value: Option<Rational>) {
    match value {
        None => out.byte(0),
        Some(value) => {
            out.byte(1);
            out.rational(value);
        }
    }
}
fn encode_mismatch(out: &mut Encoder, value: &RowMismatch) {
    match value {
        RowMismatch::MissingCid(cid) => {
            out.byte(0);
            out.text(cid);
        }
        RowMismatch::UnexpectedCid(cid) => {
            out.byte(1);
            out.text(cid);
        }
        RowMismatch::Disposition(cid) => {
            out.byte(2);
            out.text(cid);
        }
        RowMismatch::Operand {
            cid,
            operand,
            observed,
            expected,
            residual,
        } => {
            out.byte(3);
            out.text(cid);
            out.byte(operand.tag());
            out.rational(*observed);
            out.rational(*expected);
            optional_rational(out, *residual);
        }
        RowMismatch::BaseWeight {
            cid,
            observed,
            expected,
        } => {
            out.byte(4);
            out.text(cid);
            out.rational(*observed);
            out.rational(*expected);
        }
        RowMismatch::MissingRetainedCid(cid) => {
            out.byte(5);
            out.text(cid);
        }
        RowMismatch::UnexpectedRetainedCid(cid) => {
            out.byte(6);
            out.text(cid);
        }
        RowMismatch::Period => out.byte(7),
        RowMismatch::Basis => out.byte(8),
        RowMismatch::PpiSeries => out.byte(9),
        RowMismatch::PpiBase { observed, expected } => {
            out.byte(10);
            out.rational(*observed);
            out.rational(*expected);
        }
        RowMismatch::PpiEnd { observed, expected } => {
            out.byte(11);
            out.rational(*observed);
            out.rational(*expected);
        }
        RowMismatch::Quantiles => out.byte(12),
        RowMismatch::Display => out.byte(13),
        RowMismatch::NumericRange => out.byte(14),
    }
}
// Preserve binary64 exactly for display rounding; an unrepresentable diagnostic
// is reported as NumericRange, never rounded through a decimal string or epsilon.
fn exact_binary64(value: CanonicalF64) -> Option<Rational> {
    let bits = value.to_bits();
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    let mut magnitude = u128::from(bits & ((1_u64 << 52) - 1));
    let mut exponent = if exponent_bits == 0 {
        -1074
    } else {
        magnitude |= 1_u128 << 52;
        exponent_bits - 1023 - 52
    };
    if magnitude == 0 {
        return Some(Rational::ZERO);
    }
    let trailing = magnitude.trailing_zeros();
    magnitude >>= trailing;
    exponent += trailing as i32;
    let denominator = if exponent >= 0 {
        let shift = exponent as u32;
        if shift >= 128 || magnitude > (u128::MAX >> shift) {
            return None;
        }
        magnitude <<= shift;
        1
    } else {
        let shift = exponent.unsigned_abs();
        if shift >= 128 {
            return None;
        }
        1_u128 << shift
    };
    let negative = bits >> 63 != 0;
    let numerator = if negative && magnitude == 1_u128 << 127 {
        i128::MIN
    } else {
        let value = i128::try_from(magnitude).ok()?;
        if negative { -value } else { value }
    };
    Rational::new(numerator, denominator).ok()
}
