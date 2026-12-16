//! Only the requested CID's operands are disclosed. Shares count distinct
//! filers, regardless of how many system members a filer reports.
use super::*;
use crate::fuel_manifest::handoff::Review;
use fpline_prover::{Balance, ClauseReview, LaufUse, Screen};
use fpline_ratebase::census::{Page520Filing, comparison::CensusComparison};
use fpline_tariff::capture::{CaptureSchedule, Rule};

fn dth(value: Option<Rational>) -> JsonValue {
    value.map_or(JsonValue::Null, |n| {
        object([
            ("numerator", text(n.numerator())),
            ("denominator", text(n.denominator())),
        ])
    })
}

fn filed(value: &Filed, evidence: Option<&Evidence>) -> Option<JsonValue> {
    let state = match value {
        Filed::Withheld => return Some(object([("state", text("withheld_pending_panel_freeze"))])),
        Filed::Absent => return Some(object([("state", text("absent"))])),
        Filed::Unmapped => return Some(object([("state", text("unmapped"))])),
        Filed::Nil(_) => "nil",
        Filed::Reported { .. } => "reported",
    };
    let evidence = evidence?;
    let fact = evidence.selection.fact();
    let FilingLocator::Xbrl {
        element,
        context,
        dimensions: axes,
    } = &fact.key().cell.locator
    else {
        return None;
    };
    let (unit, accuracy) = match fact.value() {
        FilingValueView::ReportedQuantity { unit, accuracy, .. } => (
            text(unit),
            object([
                ("attribute", text(accuracy.attribute())),
                ("raw", text(accuracy.raw())),
            ]),
        ),
        FilingValueView::Quantity { unit, .. } => (text(unit), JsonValue::Null),
        FilingValueView::Nil { reason } => {
            (JsonValue::Null, object([("nil_reason", text(reason))]))
        }
        _ => return None,
    };
    Some(object([
        ("state", text(state)),
        ("fact_id", text(fact.id())),
        ("dth", dth(value.amount().ok())),
        ("unit", unit),
        ("accuracy", accuracy),
        ("concept", name(element).ok()?),
        ("context", text(context)),
        ("dimensions", dimensions(axes).ok()?),
        ("address", evidence.address.clone()),
        ("coordinate", evidence.coordinate.clone()),
    ]))
}

fn scope(filing: &Page520Filing) -> Option<JsonValue> {
    Some(object([
        ("cid", text(&filing.key.cid)),
        ("system_member", dimension(&filing.key.system).ok()?),
        ("year", number(filing.key.year)),
        ("filing_id", text(&filing.filing_id)),
        (
            "published_unix_secs",
            number(filing.published.unix_seconds()),
        ),
        ("source_sha256", text(filing.source.to_hex())),
    ]))
}

fn annual(row: &Row, a: &Annual, ledger: Option<&FuelRetentionLedger>) -> Option<JsonValue> {
    let screen = match a.screen(LaufUse::Screen).ok()? {
        Screen::MeasurementDominated => "measurement_dominated",
        Screen::NonNegative => "nonnegative",
        Screen::Missing => "missing",
    };
    Some(object([
        ("fuel_used", filed(&a.fuel_used, row.cells[0].as_ref())?),
        (
            "retained_fuel",
            filed(&a.retained_fuel, row.cells[1].as_ref())?,
        ),
        (
            "retained_lauf",
            filed(&a.retained_lauf, row.cells[2].as_ref())?,
        ),
        (
            "deliveries_30",
            filed(&a.deliveries, row.cells[3].as_ref())?,
        ),
        ("lu", filed(&a.lu, row.cells[4].as_ref())?),
        ("lauf_screen", text(screen)),
        ("actual", dth(a.actual().ok()?)),
        ("filed_retained", dth(ledger.and_then(|r| r.filed_retained))),
        (
            "filed_difference",
            dth(ledger.and_then(|r| r.filed_difference)),
        ),
    ]))
}

fn coverage(
    year: i32,
    terms: &BTreeMap<CensusKey, Annual>,
    synthetic: bool,
    review: Option<&Review>,
    captures: &AnnualCaptures,
    human: &mut String,
) -> Option<JsonValue> {
    let mut filers = BTreeSet::new();
    let mut reported = BTreeSet::new();
    let mut negative = BTreeSet::new();
    let mut complete = BTreeSet::new();
    for (key, a) in terms.iter().filter(|(k, _)| k.year == year) {
        filers.insert(&key.cid);
        match a.screen(LaufUse::Screen).ok()? {
            Screen::Missing => continue,
            Screen::NonNegative => (),
            Screen::MeasurementDominated => {
                negative.insert(&key.cid);
            }
        }
        reported.insert(&key.cid);
        if [&a.fuel_used, &a.retained_fuel, &a.retained_lauf]
            .iter()
            .all(|v| v.amount().is_ok())
        {
            complete.insert(&key.cid);
        }
    }
    let share = |n: usize| {
        object([
            ("numerator", number(n)),
            ("denominator", number(filers.len())),
        ])
    };
    let mut result = BTreeMap::new();
    if let Some(review) = review {
        if !review.matches(terms.keys()) {
            return None;
        }
        let roster = filers
            .iter()
            .map(|cid| Some((cid.as_str(), review.basis(cid.as_str(), year)?)))
            .collect::<Option<BTreeMap<_, _>>>()?;
        let counts = count_mechanisms(&roster, &captures.classified)?;
        let classified = counts.fixed + counts.tracker + counts.mixed;
        human.push_str(&format!(
            "\n{year} tariff coverage · {} filers · {} in-kind · {} non-in-kind · {classified} classified · {} unknown",
            filers.len(), counts.captured, counts.non_in_kind, filers.len() - classified
        ));
        result.insert("tariff_manifest".into(), text("verified_review"));
        result.insert("captured".into(), share(counts.captured));
        result.insert("non_in_kind_clause".into(), share(counts.non_in_kind));
        result.insert("classified".into(), share(classified));
        result.insert(
            "classified_by_mechanism".into(),
            object([
                ("fixed_retention", share(counts.fixed)),
                ("tracker", share(counts.tracker)),
                ("mixed", share(counts.mixed)),
            ]),
        );
        result.insert(
            "unknown".into(),
            JsonValue::Object(
                counts
                    .unknown
                    .into_iter()
                    .map(|(k, n)| (k.into(), share(n)))
                    .collect(),
            ),
        );
    } else {
        result.insert("tariff_manifest".into(), text("unavailable"));
        result.insert("captured".into(), JsonValue::Null);
        result.insert("classified".into(), JsonValue::Null);
        result.insert(
            "unknown".into(),
            object([("missing_clause", share(filers.len()))]),
        );
    }
    result.insert("year".into(), number(year));
    result.insert("distinct_filers".into(), number(filers.len()));
    result.insert("reported_lauf".into(), share(reported.len()));
    result.insert("any_negative_lauf".into(), share(negative.len()));
    result.insert(
        "any_complete_fuel_comparison".into(),
        if synthetic {
            share(complete.len())
        } else {
            JsonValue::Null
        },
    );
    Some(JsonValue::Object(result))
}

#[derive(Default, Debug, Eq, PartialEq)]
struct MechanismCounts {
    captured: usize,
    non_in_kind: usize,
    fixed: usize,
    tracker: usize,
    mixed: usize,
    unknown: BTreeMap<&'static str, usize>,
}

fn count_mechanisms(
    roster: &BTreeMap<&str, TariffBasis>,
    classified: &BTreeMap<String, Mechanism>,
) -> Option<MechanismCounts> {
    let mut counts = MechanismCounts::default();
    for (&cid, &basis) in roster {
        if let TariffBasis::Reviewed { disposition, .. } = basis {
            match disposition {
                ClauseReview::Captured => {
                    counts.captured += 1;
                    if let Some(class) = classified.get(cid) {
                        match class {
                            Mechanism::Fixed => counts.fixed += 1,
                            Mechanism::Tracker => counts.tracker += 1,
                            Mechanism::Mixed => counts.mixed += 1,
                        }
                        continue;
                    }
                }
                ClauseReview::NonInKind => counts.non_in_kind += 1,
                _ => (),
            }
        }
        *counts.unknown.entry(basis.unknown_reason()?).or_default() += 1;
    }
    Some(counts)
}

#[test]
fn mechanism_denominator_includes_unresolved_and_non_in_kind_once() {
    let basis = |disposition| TariffBasis::Reviewed {
        review_sha256: fpline_claim::SourceSha256::parse_hex(&"ab".repeat(32)).unwrap(),
        disposition,
    };
    let rows = [
        ("C000001", basis(ClauseReview::Captured)),
        ("C000002", basis(ClauseReview::Captured)),
        ("C000003", basis(ClauseReview::Captured)),
        ("C000004", basis(ClauseReview::Captured)),
        ("C000005", basis(ClauseReview::NonInKind)),
        ("C000006", basis(ClauseReview::DownloadDenied)),
    ];
    let mut claims = BTreeMap::from([
        ("C000001".into(), Mechanism::Fixed),
        ("C000002".into(), Mechanism::Tracker),
        ("C000003".into(), Mechanism::Mixed),
        ("C000005".into(), Mechanism::Tracker),
        ("C099999".into(), Mechanism::Fixed),
    ]);
    let roster = BTreeMap::from(rows);
    let counts = count_mechanisms(&roster, &claims).unwrap();
    assert_eq!(
        counts,
        MechanismCounts {
            captured: 4,
            non_in_kind: 1,
            fixed: 1,
            tracker: 1,
            mixed: 1,
            unknown: BTreeMap::from([
                ("no_operative_legal_fact", 1),
                ("non_in_kind_clause", 1),
                ("download_denied", 1)
            ]),
        }
    );
    let reversed = rows.into_iter().rev().collect();
    assert_eq!(count_mechanisms(&reversed, &claims), Some(counts));
    claims.remove("C000002");
    let revoked = count_mechanisms(&roster, &claims).unwrap();
    assert_eq!(revoked.tracker, 0);
    assert_eq!(revoked.captured, 4);
    assert_eq!(revoked.unknown["no_operative_legal_fact"], 2);
    assert_eq!(
        revoked.fixed + revoked.tracker + revoked.mixed + revoked.unknown.values().sum::<usize>(),
        roster.len()
    );
}

type Data = BTreeMap<String, JsonValue>;

fn display_term(value: &Filed) -> String {
    match value {
        Filed::Reported { dth, .. } => format!("{} Dth", dth.numerator()),
        Filed::Withheld => "withheld".into(),
        Filed::Unmapped => "unmapped".into(),
        Filed::Absent => "absent".into(),
        Filed::Nil(_) => "nil".into(),
    }
}

fn basis_for_year(
    reviewed: TariffBasis,
    schedule: Option<&CaptureSchedule>,
) -> Option<TariffBasis> {
    // The ledger accepts only a single legal fact as its annual basis. A
    // change of version must stay dated even if the principal share agrees.
    let Some([cat]) = schedule.map(CaptureSchedule::periods) else {
        return Some(reviewed);
    };
    match (reviewed, cat.rule()) {
        (
            TariffBasis::Reviewed {
                disposition: ClauseReview::NonInKind,
                ..
            },
            Rule::CosEmbedded | Rule::Tracker,
        ) => Some(TariffBasis::NonInKind(cat.fact())),
        (
            TariffBasis::Reviewed {
                disposition: ClauseReview::Captured,
                ..
            },
            Rule::FixedRetention,
        ) => Some(TariffBasis::FixedRetention(cat.fact())),
        (
            TariffBasis::Reviewed {
                disposition: ClauseReview::Captured,
                ..
            },
            Rule::Tracker,
        ) => Some(TariffBasis::Tracker(cat.fact())),
        _ => None,
    }
}

fn row_basis(basis: TariffBasis, schedule: Option<&CaptureSchedule>) -> Option<JsonValue> {
    // A cash clause can support a capture class without identifying any
    // in-kind fuel mechanism. Keep the cited claim visible in both cases.
    let parts = schedule.map(CaptureSchedule::periods).unwrap_or_default();
    let state = match basis {
        TariffBasis::FixedRetention(_) => "fixed_retention",
        TariffBasis::Tracker(_) => "tracker",
        TariffBasis::Reviewed {
            disposition: ClauseReview::Captured,
            ..
        } if parts.len() > 1 => "by_period",
        _ => "unknown",
    };
    let mut fields = BTreeMap::from([("state".into(), text(state))]);
    if state == "unknown" {
        fields.insert("reason".into(), text(basis.unknown_reason()?));
    }
    match parts {
        [] => (),
        [cat] => {
            fields.insert("legal_fact".into(), text(cat.fact()));
            fields.insert("cat_id".into(), text(cat.id()));
        }
        _ => {
            fields.insert(
                "cat_ids".into(),
                JsonValue::Array(parts.iter().map(|cat| text(cat.id())).collect()),
            );
        }
    }
    Some(JsonValue::Object(fields))
}

pub(super) fn render(
    panel: Panel,
    measured: &CensusResult,
    comparison: &CensusComparison,
    cid: &str,
    year: i32,
    requested: &str,
    slice: Slice,
    captures: &AnnualCaptures,
) -> Option<Result<(Data, String), Error>> {
    let capture = captures.requested.as_ref();
    let terms = match panel.projected? {
        Ok(values) => values,
        Err(error) => return Some(Err(error)),
    };
    let review = panel.review.as_ref();
    let mut rows = Vec::new();
    let mut exceptions = Vec::new();
    let mut human = format!("Form 2 · {cid} · annual {year}");
    if slice == Slice::Month {
        human.push_str(&format!("\nNo monthly basis for {requested}."));
    }
    if panel.synthetic_replay {
        if capture.is_none() {
            human.push_str("\nSynthetic replay. Tariff basis unavailable.");
        }
    } else {
        human.push_str(
            "\nFiling preflight. Retention comparison withheld until the study panel is frozen.",
        );
    }
    let denominator = coverage(
        year,
        &terms,
        panel.synthetic_replay,
        review,
        captures,
        &mut human,
    )?;
    let tariff_basis = if let Some(review) = review {
        let basis = review.basis(cid, year)?;
        let state = field(review.row(cid, year)?, "disposition").ok()?;
        if capture.is_some() {
            human.push_str(&format!("\nAnnual entitlement for {cid} in {year} · {state}. Valuation requires matched determinants."));
        } else {
            let reason = basis.unknown_reason()?;
            human.push_str(&format!(
                "\nTariff review for {cid} in {year} · {state}. Mechanism unknown ({reason})."
            ));
        }
        basis_for_year(basis, capture)?
    } else {
        TariffBasis::MissingClause
    };
    for (key, terms) in terms {
        if key.cid.as_str() != cid || key.year != year {
            continue;
        }
        let source = scope(&measured.rows.get(&key)?.filing)?;
        let row = panel.evidence.get(&key)?;
        if rows.len() < 5 {
            let actual = terms.actual().ok()?.map_or_else(
                || "unavailable".to_owned(),
                |q| format!("{} Dth", q.numerator()),
            );
            human.push_str(&format!(
                "\nRow {} · fuel used {} · signed LAUF {} · total {}",
                rows.len() + 1,
                display_term(&terms.fuel_used),
                display_term(&terms.lu),
                actual
            ));
            if terms.screen(LaufUse::Screen).ok()? == Screen::MeasurementDominated {
                human.push_str(" · measurement dominated");
            }
        }
        // BD-314 requires a witnessed BD-038 panel declaration before
        // creating any study ledger row or revealing the residual.
        if !panel.synthetic_replay {
            let actual = if slice == Slice::Annual {
                terms.actual().ok()?
            } else {
                None
            };
            rows.push(object([
                ("source", source),
                ("basis_status", text("missing_basis")),
                ("annual", annual(row, &terms, None)?),
                ("actual", dth(actual)),
            ]));
            continue;
        }
        // A filed recovery is never evidence that a tariff provision exists.
        let ledger = match FuelRetentionLedger::new(terms, slice, tariff_basis, vec![], None) {
            Ok(value) => value,
            Err(error) => return Some(Err(error)),
        };
        let evidence = annual(row, &ledger.annual, Some(&ledger))?;
        if let Some(delta) = ledger.filed_difference.filter(|d| *d != Rational::ZERO) {
            exceptions.push(object([
                ("kind", text("annual_filed_retained_minus_actual")),
                ("retained_scope", source.clone()),
                ("actual_scope", source.clone()),
                ("difference", dth(Some(delta))),
            ]));
        }
        rows.push(object([
            ("source", source),
            ("component", text("fuel_and_lauf")),
            ("service", text("form2_system")),
            ("tariff_basis", row_basis(ledger.tariff_basis, capture)?),
            ("basis_status", text("missing_basis")),
            ("annual", evidence),
            ("actual", dth(ledger.actual)),
            ("determinant", JsonValue::Null),
            ("rate_ref", JsonValue::Null),
            ("retained", JsonValue::Null),
            ("true_up_posted", JsonValue::Null),
            (
                "tracker_balance",
                object([(
                    "state",
                    text(match ledger.tracker_balance {
                        Balance::Unknown => "unknown",
                        Balance::NotApplicable => "not_applicable",
                        Balance::MissingBasis => "missing_basis",
                        Balance::Credit(_) => return None, // No posted settlement input in this read.
                    }),
                )]),
            ),
        ]));
    }
    if rows.is_empty() {
        return None;
    }
    if rows.len() > 5 {
        human.push_str(&format!(
            "\nShowing 5 of {} systems. See the full result for each member.",
            rows.len()
        ));
    }
    let mut data = BTreeMap::from([
        ("system".into(), text(cid)),
        ("period".into(), text(requested)),
        ("unit".into(), text("Dth")),
        ("basis".into(), basis(panel.basis.as_ref()?).ok()?),
        ("cut_unix_secs".into(), number(measured.cut.unix_seconds())),
        (
            "snapshot_sha256".into(),
            text(measured.pins.snapshot.to_hex()),
        ),
        ("oracle_sha256".into(), text(comparison.manifest.to_hex())),
        (
            "linkbase_sha256".into(),
            text(measured.pins.linkbase.to_hex()),
        ),
        (
            "tolerance_sha256".into(),
            text(measured.pins.tolerance_row.to_hex()),
        ),
        (
            "full_census_conforms".into(),
            JsonValue::Bool(comparison.agrees()),
        ),
        ("coverage".into(), denominator),
        ("rows".into(), JsonValue::Array(rows)),
        (
            "fuel_scope".into(),
            text(if panel.synthetic_replay {
                "synthetic_replay"
            } else {
                "filing_preflight"
            }),
        ),
        (
            "annual_exceptions".into(),
            if panel.synthetic_replay {
                JsonValue::Array(exceptions)
            } else {
                JsonValue::Null
            },
        ),
    ]);
    if let Some(review) = review {
        let citation = review.citation(cid, year)?;
        if let Some(schedule) = capture {
            let term = schedule.periods().first()?.term();
            let (entitlement, description) = crate::tariff_capture::render(
                term,
                Some(&citation),
                Some(schedule),
                Some(panel.synthetic_replay),
            )?;
            human.push('\n');
            human.push_str(&description);
            data.insert("tariff_capture".into(), JsonValue::Object(entitlement));
        }
        data.insert("tariff_review".into(), citation);
    }
    Some(Ok((data, human)))
}
