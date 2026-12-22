//! BD-129. Internal T-3 diagnostics on the declared Page 700 scope. An
//! installed set is not an exhaustive, externally receipted BD-316 population.
//! In particular an unrecognized excerpt never proves terminal impossibility.
use super::{ResolvedRevCos, RevCosInput, Reviewed, number, object, ratio, reviewed, text};
use fpline_claim::FilingRespondent;
use fpline_core::{hash::hash, rate_basis::RateBasisDisposition};
use fpline_envelope::{JsonValue, json};
use fpline_regscreen::rev_cos::RevenueCosView;
use fpline_tariff::rate_basis::RULES_VERSION;
use fpline_units::Rational;
use std::collections::{BTreeMap, BTreeSet};

/// All amounts are USD cents. Unallocated and unattributable amounts remain
/// in the denominator even when none of a carrier's determinants are usable.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
struct Partition {
    total: i128,
    confirmed: i128,
    conflicted: i128,
    unresolved: i128,
    other_unknown: i128,
}

impl Partition {
    fn new(total: i128) -> Option<Self> {
        (total >= 0).then_some(Self {
            total,
            other_unknown: total,
            ..Self::default()
        })
    }

    fn assign(&mut self, part: Part, amount: i128) -> Option<()> {
        if amount < 0 || amount > self.other_unknown {
            return None;
        }
        self.other_unknown -= amount;
        match part {
            Part::Confirmed => self.confirmed += amount,
            Part::Conflicted => self.conflicted += amount,
            Part::Unresolved => self.unresolved += amount,
        }
        Some(())
    }

    fn checked_add(self, other: Self) -> Option<Self> {
        // Each disjoint nonnegative component is bounded by this total.
        let total = self.total.checked_add(other.total)?;
        Some(Self {
            total,
            confirmed: self.confirmed + other.confirmed,
            conflicted: self.conflicted + other.conflicted,
            unresolved: self.unresolved + other.unresolved,
            other_unknown: self.other_unknown + other.other_unknown,
        })
    }

    fn summary(self, missing: usize) -> JsonValue {
        let share = |amount| {
            if self.total == 0 {
                JsonValue::Null
            } else {
                ratio(Rational::new(amount, self.total as u128).expect("positive denominator"))
            }
        };
        object([
            ("currency", text("USD")),
            ("documented_total_minor", text(self.total)),
            ("confirmed_minor", text(self.confirmed)),
            ("conflicted_minor", text(self.conflicted)),
            ("unresolved_minor", text(self.unresolved)),
            ("other_unknown_minor", text(self.other_unknown)),
            ("impossible_minor", text(0)),
            ("confirmed_share_exact", share(self.confirmed)),
            ("conflicted_share_exact", share(self.conflicted)),
            ("unresolved_share_exact", share(self.unresolved)),
            ("other_unknown_share_exact", share(self.other_unknown)),
            ("impossible_share_exact", share(0)),
            ("terminal_search_evidence", text("unavailable")),
            ("missing_revenue_count", number(missing)),
            // ceil(4D/5) avoids overflowing even at the i128 limit.
            (
                "meets_80_percent_diagnostic",
                if self.total == 0 || missing != 0 {
                    JsonValue::Null
                } else {
                    JsonValue::Bool(self.confirmed >= self.total - self.total / 5)
                },
            ),
            (
                "disposition",
                text(if self.total == 0 {
                    "not_run"
                } else if missing != 0 {
                    "partial_denominator"
                } else {
                    "measured_unqualified"
                }),
            ),
            ("qualified", JsonValue::Bool(false)),
            ("kill_fired", JsonValue::Bool(false)),
        ])
    }
}

#[derive(Clone, Copy)]
enum Part {
    Confirmed,
    Conflicted,
    Unresolved,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::Conflicted => "conflicted",
            Self::Unresolved => "unresolved",
        }
    }
}

fn decision(row: &Reviewed<'_>) -> Part {
    use RateBasisDisposition::{Conflicted, Supported};
    match (row.selected.disposition(), row.review.handoff.disposition()) {
        (Conflicted { .. }, _) | (_, Conflicted { .. }) => Part::Conflicted,
        (Supported(left), Supported(right)) if left != right => Part::Conflicted,
        (Supported(_), Supported(_))
            if !row.review.findings.is_empty()
                && row.review.handoff.require_operative().is_ok() =>
        {
            Part::Confirmed
        }
        _ => Part::Unresolved,
    }
}

fn denominator(report: &RevenueCosView) -> Option<i128> {
    // The owner coverage may be unavailable for lack of determinants.
    // The admitted total still belongs to D in that case.
    let fact = report.inputs().revenue.as_ref()?.fact();
    Some(fact.value().exact_money().ok()?.0.minor())
}

fn partition(
    report: &RevenueCosView,
    rows: &[Reviewed<'_>],
) -> Option<(Option<Partition>, JsonValue)> {
    let mut partition = denominator(report).and_then(Partition::new);
    let unusable = report
        .basis()
        .iter()
        .any(|row| row.revenue.is_some_and(|v| v.minor() < 0));
    if unusable && let Some(ref mut buckets) = partition {
        buckets.assign(Part::Unresolved, buckets.total)?;
    }
    if report.basis().len() != rows.len() || report.inputs().basis.len() != rows.len() {
        return None;
    }
    let mut evidence = Vec::with_capacity(rows.len());
    for ((row, basis), selection) in rows.iter().zip(report.basis()).zip(&report.inputs().basis) {
        if row.id != &basis.id || row.id != &selection.id {
            return None;
        }
        let state = match (&mut partition, basis.revenue) {
            (None, _) => "unusable_total",
            (_, _) if unusable => "negative_determinant",
            (_, None) => "no_same_scope_determinant",
            (Some(buckets), Some(value)) => {
                let part = decision(row);
                buckets.assign(part, value.minor())?;
                part.name()
            }
        };
        evidence.push(object([
            ("row_id", text(row.id.as_str())),
            ("partition", text(state)),
            (
                "revenue_minor",
                basis.revenue.map_or(JsonValue::Null, |v| text(v.minor())),
            ),
            (
                "determinant_fact",
                selection
                    .revenue
                    .as_ref()
                    .map_or(JsonValue::Null, |s| text(s.fact().id().as_str())),
            ),
            ("classification_digest", text(row.review.fingerprint())),
        ]));
    }
    Some((partition, JsonValue::Array(evidence)))
}

pub(super) fn add_carrier_coverage(
    data: &mut BTreeMap<String, JsonValue>,
    report: &RevenueCosView,
    rows: &[Reviewed<'_>],
) -> Option<()> {
    let (measured, evidence) = partition(report, rows)?;
    data.insert(
        "classification_coverage".into(),
        measured
            .unwrap_or_default()
            .summary(usize::from(measured.is_none())),
    );
    data.insert(
        "partition_digest".into(),
        text(hash(&json::encode(&evidence).ok()?)),
    );
    data.insert("revenue_partitions".into(), evidence);
    Some(())
}

/// Evaluate the whole authorized installed scope together. The caller must
/// reject the whole request if any installed declaration cannot be disclosed.
/// Pin the sorted denominator and classifier rules before opening any results.
pub(crate) fn basis_coverage_data(
    rows: Vec<(&RevCosInput, ResolvedRevCos)>,
    context: &fpline_claim::ViewContext<'_>,
) -> Option<BTreeMap<String, JsonValue>> {
    let (first, anchor) = rows.first()?;
    let year = first.spec.calendar_year;
    let mut cohort = BTreeMap::new();
    let mut facts = BTreeSet::new();
    let mut source_cells = BTreeSet::new();
    for (input, resolved) in &rows {
        let spec = resolved.view.mapping().spec();
        let FilingRespondent::Cid(cid) = &input.spec.respondent else {
            return None;
        };
        if input.spec.scope != first.spec.scope
            || input.spec.calendar_year != year
            || spec.scope != input.spec.scope
            || spec.calendar_year != year
            || spec.respondent != input.spec.respondent
            || resolved.input_anchor_digest != anchor.input_anchor_digest
            || resolved.cut != anchor.cut
            || resolved.legal_cut != anchor.legal_cut
            || spec.mapping_digest != input.fingerprint().ok()?
        {
            return None;
        }
        // Selection already checks each individual mapping. Check across
        // carriers too, including distinct parser identities for one DBF cell.
        for (id, source) in &resolved.filings {
            let range = source.provenance.get("coordinate")?.get("byte_range")?;
            let bytes = json::encode(range).ok()?;
            if !facts.insert(id) || !source_cells.insert((source.fact.source_sha256(), bytes)) {
                return None;
            }
        }
        let fact = resolved.view.inputs().revenue.as_ref().map(|s| s.fact());
        let member = object([
            ("company_id", text(cid.as_str())),
            ("declaration_digest", text(spec.mapping_digest)),
            (
                "revenue_minor",
                denominator(&resolved.view).map_or(JsonValue::Null, text),
            ),
            (
                "revenue_fact",
                fact.map_or(JsonValue::Null, |f| {
                    object([
                        ("fact_id", text(f.id().as_str())),
                        ("fact_digest", text(f.digest())),
                        ("filing_id", text(f.filing_id().as_str())),
                        (
                            "issuer_vintage",
                            crate::filing_wire::vintage(f.key().vintage),
                        ),
                        (
                            "locator",
                            crate::filing_wire::locator(&f.key().cell.locator),
                        ),
                        ("source_sha256", text(f.source_sha256().to_hex())),
                    ])
                }),
            ),
        ]);
        if cohort.insert(cid, (member, resolved)).is_some() {
            return None;
        }
    }
    let mut data = BTreeMap::from([
        ("recipe".into(), text("basis_coverage")),
        ("scope".into(), text("installed_rev_cos_declarations")),
        ("visibility".into(), text("internal")),
        ("status".into(), text("screen-only")),
        ("year".into(), number(year)),
        ("input_anchor".into(), text(anchor.cut.anchor().as_str())),
        (
            "input_anchor_digest".into(),
            text(anchor.input_anchor_digest),
        ),
        ("vintage".into(), text("latest-at-cut")),
        ("basis_rules".into(), text(RULES_VERSION)),
        ("carrier_count".into(), number(cohort.len())),
        (
            "cohort".into(),
            JsonValue::Array(cohort.values().map(|(member, _)| member.clone()).collect()),
        ),
    ]);
    let digest = hash(&json::encode_object(&data).ok()?);
    data.insert("cohort_digest".into(), text(digest));
    let mut measured = Partition::default();
    let mut missing = 0usize;
    let mut carriers = Vec::with_capacity(cohort.len());
    for (cid, (_, resolved)) in cohort {
        let report = &resolved.view;
        let reviews = reviewed(
            report
                .mapping()
                .spec()
                .basis
                .iter()
                .map(|row| (&row.id, &row.handoff)),
            &resolved.clauses,
        )?;
        let (amounts, evidence) = partition(report, &reviews)?;
        if let Some(amounts) = amounts {
            measured = measured.checked_add(amounts)?;
        } else {
            missing += 1;
        }
        carriers.push(object([
            ("company_id", text(cid.as_str())),
            ("source_calculation_digest", text(report.fingerprint())),
            // Reopen basis_review at this CID/year/anchor for the exact filing
            // determinants, dated instrument selections and clause citations.
            (
                "partition_digest",
                text(hash(&json::encode(&evidence).ok()?)),
            ),
            (
                "classification_coverage",
                amounts
                    .unwrap_or_default()
                    .summary(usize::from(amounts.is_none())),
            ),
        ]));
    }
    data.insert("carriers".into(), JsonValue::Array(carriers));
    data.insert("missing_revenue_count".into(), number(missing));
    data.insert("classification_coverage".into(), measured.summary(missing));
    data.insert("stage".into(), text("GATE-RB-06/M1/t3"));
    data.insert("procedure".into(), text("OPEN-GYM-STAT-2"));
    for flag in [
        "assured",
        "classifier_qualified",
        "known_answer_qualified",
        "slot_promoted",
        "population_receipted",
    ] {
        data.insert(flag.into(), JsonValue::Bool(false));
    }
    let digest = hash(&json::encode_object(&data).ok()?);
    data.insert("calculation_digest".into(), text(digest));
    data.insert(
        "disclosure_policy_epoch".into(),
        number(context.policy.epoch()),
    );
    data.insert(
        "disclosure_policy_digest".into(),
        text(context.policy.digest()),
    );
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_threshold_is_weighted_by_filed_revenue_and_never_promotes() {
        let mut large = Partition::new(8_000).unwrap();
        large.assign(Part::Confirmed, 8_000).unwrap();
        let mut small = Partition::new(2_000).unwrap();
        small.assign(Part::Conflicted, 500).unwrap();
        small.assign(Part::Unresolved, 750).unwrap();
        let full = large.checked_add(small).unwrap();
        assert_eq!(Some(full), small.checked_add(large));
        assert_eq!(Some(full), full.checked_add(Partition::new(0).unwrap()));
        let data = full.summary(0);
        for (name, value) in [
            ("confirmed_share_exact", "4/5"),
            ("conflicted_share_exact", "1/20"),
            ("unresolved_share_exact", "3/40"),
            ("other_unknown_share_exact", "3/40"),
            ("impossible_share_exact", "0/1"),
        ] {
            assert_eq!(data.get(name), Some(&text(value)));
        }
        assert_eq!(
            data.get("meets_80_percent_diagnostic"),
            Some(&JsonValue::Bool(true))
        );
        assert_eq!(data.get("qualified"), Some(&JsonValue::Bool(false)));
        assert_eq!(
            full.summary(1).get("meets_80_percent_diagnostic"),
            Some(&JsonValue::Null)
        );
        assert_eq!(
            full.summary(1).get("disposition"),
            Some(&text("partial_denominator"))
        );
        let below = full.checked_add(Partition::new(1).unwrap()).unwrap();
        assert_eq!(
            below.summary(0).get("meets_80_percent_diagnostic"),
            Some(&JsonValue::Bool(false))
        );
    }

    #[test]
    fn allocations_conserve_the_denominator_at_domain_limits() {
        let mut amounts = Partition::new(i128::MAX).unwrap();
        assert!(amounts.assign(Part::Unresolved, -1).is_none());
        amounts
            .assign(Part::Confirmed, i128::MAX - i128::MAX / 5)
            .unwrap();
        assert_eq!(
            amounts.summary(0).get("meets_80_percent_diagnostic"),
            Some(&JsonValue::Bool(true))
        );
        assert!(amounts.assign(Part::Confirmed, i128::MAX).is_none());
        assert!(amounts.checked_add(Partition::new(1).unwrap()).is_none());
        assert!(Partition::new(-1).is_none());
        let no_data = Partition::default().summary(1);
        assert_eq!(no_data.get("confirmed_share_exact"), Some(&JsonValue::Null));
        assert_eq!(no_data.get("disposition"), Some(&text("not_run")));
    }
}
