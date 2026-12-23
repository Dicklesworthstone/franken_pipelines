//! Batch arrival on constant-flow, constant-area segments (`KA-LIQ-03`, §18.3.2) and cycle
//! sequencing (`cyc_`, `btch_`, `FPLINE-REF-763 BatchBelowMinimum`).
//!
//! All quantities are exact `fpline_units::Rational` — zero bare floats (`INV-CORE-13`).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher};
use fpline_units::{LiqBasis, Rational, RoundingMode};

use crate::error::{BatchError, cmp_rat, hash_rat, hash_str, max_rat, min_rat};

/// Constant-flow, constant-area physical segment specification on one declared liquid basis
/// (`KA-LIQ-03`, §18.3.2).
///
/// Exact arrival duration: `Δt = (L · A) / Q` where `L · A` is the segment's linefill volume
/// and `Q` is the constant volumetric flow rate on the SAME declared basis!
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SegmentFlowSpec {
    pub segment_id: String,
    pub basis: LiqBasis,
    /// Segment length `L` in declared length units (e.g., miles or metres).
    pub length: Rational,
    /// Cross-sectional volume-per-unit-length `A` (e.g., bbl/mile or m² so `L * A` is volume on `basis`).
    pub area_vol_per_len: Rational,
    /// Constant volumetric flow rate `Q` in volume-per-hour (or volume-per-second, matching `time_unit`).
    pub flow_rate_vol_per_time: Rational,
    /// Declared time unit for `flow_rate_vol_per_time` (e.g., `"seconds"` or `"hours"`).
    pub time_unit: String,
    /// Seconds per `time_unit` (e.g., `1` for `"seconds"`, `3600` for `"hours"`, `86400` for `"days"`).
    pub seconds_per_time_unit: u64,
}

impl SegmentFlowSpec {
    /// Exact segment volume `V = L * A` on the declared basis.
    pub fn segment_volume(&self) -> Result<Rational, BatchError> {
        if !self.length.is_positive() || !self.area_vol_per_len.is_positive() {
            return Err(BatchError::InvalidInput {
                field: "segment_geometry",
                detail: "segment length L and area A must be strictly positive".into(),
            });
        }
        Ok(self.length.checked_mul(self.area_vol_per_len)?)
    }

    /// Exact arrival transit duration `Δt = (L · A) / Q` in `self.time_unit` (`KA-LIQ-03`).
    pub fn arrival_duration_exact(&self) -> Result<Rational, BatchError> {
        if !self.flow_rate_vol_per_time.is_positive() || self.seconds_per_time_unit == 0 {
            return Err(BatchError::InvalidInput {
                field: "flow_rate_vol_per_time",
                detail: "constant flow Q and seconds_per_time_unit must be strictly positive".into(),
            });
        }
        let vol = self.segment_volume()?;
        Ok(vol.checked_div(self.flow_rate_vol_per_time)?)
    }

    /// Exact arrival duration in seconds `(L · A / Q) * seconds_per_time_unit`.
    pub fn arrival_duration_seconds(&self) -> Result<Rational, BatchError> {
        let dur = self.arrival_duration_exact()?;
        Ok(dur.checked_mul(Rational::from_integer(i128::from(self.seconds_per_time_unit)))?)
    }
}

/// Liquids batch record (`btch_`, §18.2).
/// Delivery ticket is a `LegalFact` citation; linear-referenced head/tail positions are `Claim`s (D-07).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Batch {
    pub batch_id: String,
    pub shipper_id: String,
    pub grade: String,
    pub volume_bbl: Rational,
    pub basis: LiqBasis,
    pub origin: String,
    pub destination: String,
    pub tender_time_unix_secs: i64,
    pub sequence_position: u32,
    pub head_mile: Rational,
    pub tail_mile: Rational,
    pub delivery_time_unix_secs: Option<i64>,
    pub delivery_ticket_legal_fact_id: Option<String>,
    pub tracking_evidence_class: String,
}

/// Round an exact number of seconds half up.
fn whole_seconds(seconds: Rational) -> Result<i64, BatchError> {
    i64::try_from(seconds.round(RoundingMode::HalfUp)?.value).map_err(|_| BatchError::InvalidInput {
        field: "eta",
        detail: "ETA seconds overflow i64".into(),
    })
}

/// Tracking position & ETA `Claim` returned by `fpline batch position show <btch_>` (§18.5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchPositionClaim {
    pub batch_id: String,
    pub segment_id: String,
    pub as_of_unix_secs: i64,
    pub head_position: Rational,
    pub tail_position: Rational,
    pub arrival_duration_units: Rational,
    pub arrival_time_unit: String,
    pub eta_unix_secs: i64,
    pub evidence_class: String,
    pub delivery_ticket_legal_fact_id: Option<String>,
    pub digest: Digest,
}

impl ClassifiedOutput for BatchPositionClaim {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Evaluate exact linear-referenced head/tail positions and arrival ETA on a constant-Q,
/// constant-A segment (`KA-LIQ-03`, §18.3.2).
///
/// Head velocity `v = Q / A`. At time `t >= t_0`:
/// - `x_head(t) = min(L, (t - t_0) * v)`
/// - `batch_length = V_batch / A`
/// - `x_tail(t) = max(0, min(L, (t - t_0) * v - batch_length))`
/// - `ETA = t_0 + (L * A / Q)` (head arrival at destination).
pub fn evaluate_batch_position(
    batch: &Batch,
    spec: &SegmentFlowSpec,
    as_of_unix_secs: i64,
) -> Result<BatchPositionClaim, BatchError> {
    if batch.basis != spec.basis {
        return Err(BatchError::InvalidInput {
            field: "basis",
            detail: "batch basis must match segment flow basis".into(),
        });
    }
    if !batch.volume_bbl.is_positive() {
        return Err(BatchError::InvalidInput {
            field: "volume_bbl",
            detail: "batch volume must be positive".into(),
        });
    }
    let dur_units = spec.arrival_duration_exact()?;
    let dur_secs_i64 = whole_seconds(spec.arrival_duration_seconds()?)?;
    let eta_unix_secs = batch
        .tender_time_unix_secs
        .checked_add(dur_secs_i64)
        .ok_or_else(|| BatchError::InvalidInput {
            field: "eta",
            detail: "ETA timestamp overflow".into(),
        })?;

    let elapsed_secs = (as_of_unix_secs - batch.tender_time_unix_secs).max(0);
    let elapsed_units = Rational::from_integer(i128::from(elapsed_secs))
        .checked_div(Rational::from_integer(i128::from(spec.seconds_per_time_unit)))?;
    // Velocity v = Q / A in length / time_unit
    let velocity = spec
        .flow_rate_vol_per_time
        .checked_div(spec.area_vol_per_len)?;
    let raw_head = velocity.checked_mul(elapsed_units)?;
    let head_position = min_rat(spec.length, raw_head)?;
    let batch_len = batch.volume_bbl.checked_div(spec.area_vol_per_len)?;
    let raw_tail = raw_head.checked_sub(batch_len)?;
    let tail_position = max_rat(Rational::ZERO, min_rat(spec.length, raw_tail)?)?;

    let mut h = Hasher::new();
    h.update(b"fpline.batch.position_claim.v1\0");
    hash_str(&mut h, &batch.batch_id);
    hash_str(&mut h, &spec.segment_id);
    h.update(&as_of_unix_secs.to_le_bytes());
    hash_rat(&mut h, head_position);
    hash_rat(&mut h, tail_position);
    hash_rat(&mut h, dur_units);
    h.update(&eta_unix_secs.to_le_bytes());

    Ok(BatchPositionClaim {
        batch_id: batch.batch_id.clone(),
        segment_id: spec.segment_id.clone(),
        as_of_unix_secs,
        head_position,
        tail_position,
        arrival_duration_units: dur_units,
        arrival_time_unit: spec.time_unit.clone(),
        eta_unix_secs,
        evidence_class: batch.tracking_evidence_class.clone(),
        delivery_ticket_legal_fact_id: batch.delivery_ticket_legal_fact_id.clone(),
        digest: h.finalize(),
    })
}

/// Liquids pumping cycle specification (`cyc_`, §18.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cycle {
    pub cycle_id: String,
    pub segment_id: String,
    pub period: String,
    /// Ordered grade sequence permitted in this cycle.
    pub grade_sequence: Vec<String>,
    /// Minimum batch volume per grade (bbl).
    pub minimum_batch_sizes_bbl: BTreeMap<String, Rational>,
}

/// Sequenced cycle schedule output from `fpline batch cycle prepare`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SequencedCycle {
    pub cycle: Cycle,
    pub batches: Vec<Batch>,
    pub total_volume_bbl: Rational,
    pub digest: Digest,
}

impl ClassifiedOutput for SequencedCycle {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Validate and sequence candidate batches into a pumping `Cycle`:
/// - Refuses `FPLINE-REF-763 BatchBelowMinimum` if a batch grade is outside `cycle.grade_sequence`
///   OR its volume is strictly below `minimum_batch_sizes_bbl[grade]`.
/// - Deterministically orders batches by `(grade_sequence_index, tender_time_unix_secs, batch_id)`.
/// - Times each head's arrival behind the batches ahead of it. A batch enters the line at its
///   tender or when the batch ahead has been pumped, whichever is later.
/// - Refuses `FPLINE-REF-201` if the flow describes another segment, a grade appears twice in the
///   sequence, a batch is listed twice, or a batch is measured on another basis.
pub fn sequence_cycle(
    cycle: Cycle,
    candidates: &[Batch],
    spec: &SegmentFlowSpec,
) -> Result<SequencedCycle, BatchError> {
    if cycle.cycle_id.trim().is_empty() || !cycle.cycle_id.starts_with("cyc_") {
        return Err(BatchError::InvalidInput {
            field: "cycle_id",
            detail: "cycle_id must start with `cyc_`".into(),
        });
    }
    if cycle.grade_sequence.is_empty() {
        return Err(BatchError::InvalidInput {
            field: "grade_sequence",
            detail: "cycle grade_sequence must be non-empty".into(),
        });
    }
    if cycle.segment_id != spec.segment_id {
        return Err(BatchError::InvalidInput {
            field: "segment_id",
            detail: format!(
                "cycle `{}` runs on `{}`, but the flow describes `{}`",
                cycle.cycle_id, cycle.segment_id, spec.segment_id
            ),
        });
    }

    let mut grade_rank: BTreeMap<&str, usize> = BTreeMap::new();
    for (idx, g) in cycle.grade_sequence.iter().enumerate() {
        if grade_rank.insert(g.as_str(), idx).is_some() {
            return Err(BatchError::InvalidInput {
                field: "grade_sequence",
                detail: format!("grade `{g}` appears twice in cycle `{}`", cycle.cycle_id),
            });
        }
    }

    let mut ordered: Vec<(usize, Batch)> = Vec::with_capacity(candidates.len());
    let mut listed = BTreeSet::new();
    for b in candidates {
        if !listed.insert(b.batch_id.as_str()) {
            return Err(BatchError::InvalidInput {
                field: "candidates",
                detail: format!("batch `{}` is listed twice", b.batch_id),
            });
        }
        if b.basis != spec.basis || !b.volume_bbl.is_positive() {
            return Err(BatchError::InvalidInput {
                field: "volume_bbl",
                detail: format!(
                    "batch `{}` needs a positive volume on the segment's basis",
                    b.batch_id
                ),
            });
        }
        let Some(&rank) = grade_rank.get(b.grade.as_str()) else {
            return Err(BatchError::BatchBelowMinimum {
                batch_id: b.batch_id.clone(),
                detail: format!(
                    "batch `{}` grade `{}` is outside cycle `{}` grade sequence",
                    b.batch_id, b.grade, cycle.cycle_id
                ),
            });
        };
        if let Some(&min_vol) = cycle.minimum_batch_sizes_bbl.get(&b.grade)
            && cmp_rat(b.volume_bbl, min_vol)? == Ordering::Less
        {
            return Err(BatchError::BatchBelowMinimum {
                batch_id: b.batch_id.clone(),
                detail: format!(
                    "batch `{}` volume is below cycle `{}` minimum for grade `{}`",
                    b.batch_id, cycle.cycle_id, b.grade
                ),
            });
        }
        ordered.push((rank, b.clone()));
    }

    ordered.sort_by(|(ra, a), (rb, b)| {
        ra.cmp(rb)
            .then_with(|| a.tender_time_unix_secs.cmp(&b.tender_time_unix_secs))
            .then_with(|| a.batch_id.cmp(&b.batch_id))
    });

    let transit = spec.arrival_duration_seconds()?;
    let seconds_per_bbl = Rational::from_integer(i128::from(spec.seconds_per_time_unit))
        .checked_div(spec.flow_rate_vol_per_time)?;
    let mut pumped: Option<Rational> = None;
    let mut batches = Vec::with_capacity(ordered.len());
    let mut total_volume_bbl = Rational::ZERO;

    for (pos, (_, mut b)) in ordered.into_iter().enumerate() {
        b.sequence_position = u32::try_from(pos + 1).unwrap_or(u32::MAX);
        b.head_mile = Rational::ZERO;
        b.tail_mile = Rational::ZERO;
        let tendered = Rational::from_integer(i128::from(b.tender_time_unix_secs));
        let enters = match pumped {
            Some(clear) => max_rat(clear, tendered)?,
            None => tendered,
        };
        pumped = Some(enters.checked_add(b.volume_bbl.checked_mul(seconds_per_bbl)?)?);
        b.delivery_time_unix_secs = Some(whole_seconds(enters.checked_add(transit)?)?);
        total_volume_bbl = total_volume_bbl.checked_add(b.volume_bbl)?;
        batches.push(b);
    }

    let mut h = Hasher::new();
    h.update(b"fpline.batch.cycle_seq.v2\0");
    hash_str(&mut h, &cycle.cycle_id);
    hash_str(&mut h, &cycle.segment_id);
    hash_str(&mut h, &cycle.period);
    h.update(&(cycle.grade_sequence.len() as u64).to_le_bytes());
    for grade in &cycle.grade_sequence {
        hash_str(&mut h, grade);
        match cycle.minimum_batch_sizes_bbl.get(grade) {
            Some(minimum) => {
                h.update(b"1");
                hash_rat(&mut h, *minimum);
            }
            None => {
                h.update(b"0");
            }
        }
    }
    hash_rat(&mut h, total_volume_bbl);
    for b in &batches {
        hash_str(&mut h, &b.batch_id);
        h.update(&b.sequence_position.to_le_bytes());
        hash_rat(&mut h, b.volume_bbl);
        h.update(&b.delivery_time_unix_secs.unwrap_or_default().to_le_bytes());
    }

    Ok(SequencedCycle {
        cycle,
        batches,
        total_volume_bbl,
        digest: h.finalize(),
    })
}
