//! Adversarial BD-077 source-ledger controls over actual FilingHistory selections.
//! The independent workbook values are declared in lineage_support, never
//! synthesized from a reconstruction result. Identity qualification is withheld.
mod lineage_support;

use fpline_claim::*;
use fpline_money::Ccy;
use fpline_ratebase::{lineage::*, workpaper::*};
use fpline_time::AvailabilityTime;
use fpline_units::Rational;
use lineage_support::*;
use std::collections::BTreeMap;

fn visible<T>(result: Result<Projected<Result<T, LineageError>>, ClaimError>) -> T {
    match result {
        Ok(Projected::Visible(Ok(value))) => value,
        _ => panic!("expected authorized lineage projection"),
    }
}
fn domain_error<T>(result: Result<Projected<Result<T, LineageError>>, ClaimError>) -> LineageError {
    match result {
        Ok(Projected::Visible(Err(error))) => error,
        _ => panic!("expected authorized lineage refusal"),
    }
}
fn rights_refusal<T>(result: Result<Projected<Result<T, LineageError>>, ClaimError>) {
    assert!(matches!(
        result,
        Err(ClaimError::Refused(Refusal {
            code: RefusalCode::GrantConditionsExceeded,
            ..
        }))
    ));
}
fn has_issue(view: &ReconstructionView, predicate: impl Fn(&LineageIssue) -> bool) -> bool {
    view.issues()
        .iter()
        .chain(view.rows().iter().flat_map(|row| {
            row.issues()
                .iter()
                .chain(row.operands().values().flat_map(OperandLedger::issues))
        }))
        .any(predicate)
}
fn row<'a>(view: &'a ReconstructionView, cid: &str) -> &'a FilerLedger {
    view.rows().iter().find(|row| row.cid() == cid).unwrap()
}
fn assert_incomplete(view: &ReconstructionView) {
    assert_eq!(view.arithmetic_status(), ArithmeticStatus::Incomplete);
    assert!(view.input().is_none());
    assert!(view.kahn().is_none());
    assert_eq!(view.lineage_status(), LineageStatus::Incomplete);
}
fn close_to_independent_100(value: f64) {
    // Source100→3200 with equal volumes has factor32 and fifth root2.
    // PPI is unchanged; the independent differential is exactly100pp.
    assert!((value - 100.0).abs() <= 1e-10);
}
fn add_second_eligible(fixture: &mut Fixture) -> FilingFactId {
    let mut operands = BTreeMap::new();
    let mut removable = None;
    for (operand, source_key) in [
        (Operand::BaseCost, "second-base-cost"),
        (Operand::EndCost, "second-end-cost"),
        (Operand::BaseBarrelMiles, "second-base-bm"),
        (Operand::EndBarrelMiles, "second-end-bm"),
    ] {
        let mut case = FilingCase::new(operand);
        case.cid = "C000002".into();
        case.source_byte = if matches!(operand, Operand::BaseCost | Operand::BaseBarrelMiles) {
            "51".into()
        } else {
            "52".into()
        };
        let selected = selected(case, source_key);
        if operand == Operand::BaseBarrelMiles {
            removable = Some(selected.requirement.fact_id.clone());
        }
        fixture.extra_rights.extend(selected.rights);
        fixture
            .spec
            .sources
            .insert(scope(source_key), selected.authority);
        fixture
            .selections
            .insert(selected.selection.fact().id().clone(), selected.selection);
        operands.insert(
            operand,
            OperandPlan {
                initial: selected.requirement,
                transforms: vec![],
            },
        );
    }
    fixture.spec.rows[1].disposition = PlannedDisposition::Eligible {
        authority: scope("eligibility-cutoff"),
        operands,
    };
    removable.unwrap()
}

#[test]
fn exact_selected_filings_and_workbook_tie_cannot_qualify_identity_lineage() {
    let fixture = Fixture::new();
    let reader = fixture.reader();
    let reconstruction = fixture.reconstruction();
    let view = visible(reconstruction.project(&Label::public(), &reader.context()));
    assert_eq!(view.arithmetic_status(), ArithmeticStatus::Complete);
    assert_eq!(view.input().unwrap().rows().len(), 1);
    close_to_independent_100(view.kahn().unwrap().differential_pp().get());
    assert_eq!(
        row(&view, "C000001").operands()[&Operand::BaseCost].amount(),
        Some(Rational::from_integer(100))
    );
    assert_eq!(
        row(&view, "C000002").disposition(),
        FilerDisposition::Excluded
    );
    assert!(view.rows().iter().all(|row| {
        row.issues()
            .contains(&LineageIssue::IdentityResolutionRequired)
    }));
    assert_eq!(view.lineage_status(), LineageStatus::Incomplete);

    let comparison = visible(reconstruction.compare_workpaper(
        &fixture.workpaper(),
        &Label::public(),
        &reader.context(),
    ));
    assert_eq!(
        comparison.arithmetic_verdict(),
        RowComparisonVerdict::ExactTie
    );
    assert!(comparison.mismatches().is_empty());
    assert_eq!(comparison.lineage_status(), LineageStatus::Incomplete);
    let difference = comparison.differential().unwrap();
    close_to_independent_100(difference.observed().get());
    close_to_independent_100(difference.expected().get());
    assert_eq!(difference.observed_display(), difference.expected_display());
}

// Synthetic regression for the two B7 failure shapes. This is deliberately
// independent of the historical source bytes. The workbook has 194 eligible
// rows with equal weights and symmetric growth about -6.9%. Type 7 retains
// zero-based indices 20..=173. The fifth root of 0.931 displays as -1.42 pp.
fn proxy_panel(tied_boundaries: bool) -> Fixture {
    let mut panel = Fixture::new();
    panel.spec.rows.clear();
    panel.selections.clear();
    let book = &mut panel.workbook;
    book.rows.clear();
    book.declared_cids.clear();
    book.sources
        .retain(|id, _| !matches!(id, WorkpaperSourceId::Exclusion(_)));
    let percentile = |address: &str, fraction: &str| {
        WorkbookText::new(
            WorkbookCell::new("Summary", address).unwrap(),
            format!("=PERCENTILE.INC(Inputs!F2:F195,{fraction})"),
        )
        .unwrap()
    };
    book.quantiles.lower_formula = percentile("B10", "0.1");
    book.quantiles.upper_formula = percentile("B11", "0.9");
    for index in 0..194 {
        let cid = format!("C{:06}", 1000 + index);
        let cell =
            |column: char| WorkbookCell::new("Inputs", format!("{column}{}", index + 2)).unwrap();
        let endpoint = |year, column, cost: i128, volume| WorkpaperEndpoint {
            year,
            cost: WorkbookDecimal::new(cell(column), cost.to_string()).unwrap(),
            currency: Ccy::Usd,
            barrel_miles: WorkbookDecimal::new(cell(volume), "100").unwrap(),
            barrel_mile_basis: basis(),
        };
        book.declared_cids.insert(cid.clone());
        book.rows.push(WorkpaperRow {
            cid: WorkbookText::new(cell('A'), cid).unwrap(),
            disposition: WorkpaperDisposition::Eligible {
                base: endpoint(2019, 'B', 1_000_000, 'D'),
                end: endpoint(2024, 'C', 930_807 + 2 * index, 'E'),
            },
        });
    }

    // Omit both extremes. With 192 filers Type 7 retains ranks 21..=172
    // unless the two boundary pairs tie. Move the two values symmetrically
    // so all three central statistics stay unchanged in both cases.
    for rank in 1..=192 {
        let cid = format!("C{:06}", 1000 + rank);
        let position = match (tied_boundaries, rank) {
            (true, 20) => 21,
            (true, 173) => 172,
            _ => rank,
        };
        let mut operands = BTreeMap::new();
        for (operand, source, amount) in [
            (Operand::BaseCost, "base-cost-source", 1_000_000),
            (
                Operand::EndCost,
                "end-cost-source",
                931_000 + (2 * position - 193),
            ),
            (Operand::BaseBarrelMiles, "base-bm-source", 100),
            (Operand::EndBarrelMiles, "end-bm-source", 100),
        ] {
            let mut case = FilingCase::new(operand);
            case.cid = cid.clone();
            case.amount = amount;
            let raw = selected(case, source);
            panel.extra_rights.extend(raw.rights);
            panel.spec.sources.insert(scope(source), raw.authority);
            assert!(
                panel
                    .selections
                    .insert(raw.requirement.fact_id.clone(), raw.selection)
                    .is_none()
            );
            operands.insert(
                operand,
                OperandPlan {
                    initial: raw.requirement,
                    transforms: vec![],
                },
            );
        }
        panel.spec.rows.push(FilerPlan {
            cid,
            disposition: PlannedDisposition::Eligible {
                authority: scope("eligibility-cutoff"),
                operands,
            },
        });
    }
    panel
}

#[test]
fn both_historical_proxy_counts_fail_even_with_identical_minus_142_displays() {
    let eligible_range = 193..=199;
    let retained_range = 153..=159;
    for (ties, retained) in [(true, 154), (false, 152)] {
        let panel = proxy_panel(ties);
        let reader = panel.reader();
        let context = reader.context();
        let book = panel.workpaper();
        let Ok(Projected::Visible(Ok(calculation))) = book.project(&Label::public(), &context)
        else {
            panic!("independent synthetic comparator must calculate");
        };
        let Ok(Projected::Visible(Ok(expected))) = calculation.project(&context) else {
            panic!("authorized reader must see the comparator");
        };
        assert_eq!(expected.receipt().eligible_count(), 194);
        assert_eq!(expected.receipt().retained_count(), 154);
        assert!(eligible_range.contains(&expected.receipt().eligible_count()));
        assert!(retained_range.contains(&expected.receipt().retained_count()));
        let result = visible(panel.reconstruction().compare_workpaper(
            &book,
            &Label::public(),
            &context,
        ));
        let actual = result.reconstruction().kahn().unwrap();
        assert_eq!(
            (actual.eligible_count(), actual.retained_count()),
            (192, retained)
        );
        assert!(!eligible_range.contains(&actual.eligible_count()));
        assert_eq!(retained_range.contains(&actual.retained_count()), ties);
        let diff = result.differential().unwrap();
        assert_eq!(diff.expected_display().value, -142);
        assert_eq!(diff.observed_display().value, -142);
        assert!((diff.observed().get() + 1.42).abs() <= 0.05);
        assert_eq!(result.arithmetic_verdict(), RowComparisonVerdict::Failed);
        assert_eq!(result.lineage_status(), LineageStatus::Incomplete);
        for cid in ["C001000", "C001193"] {
            assert!(
                result
                    .mismatches()
                    .contains(&RowMismatch::MissingCid(cid.into()))
            );
        }
        for cid in ["C001020", "C001173"] {
            assert_eq!(
                result
                    .mismatches()
                    .contains(&RowMismatch::MissingRetainedCid(cid.into())),
                !ties
            );
        }
    }
}

#[test]
fn equal_value_current_prior_and_restatement_substitutions_keep_the_filer_incomplete() {
    for amended in [false, true] {
        let mut fixture = Fixture::new();
        let wanted = fixture.operands()[&Operand::BaseCost].initial.clone();
        let expected_fact = fixture.selections[&wanted.fact_id].fact().clone();
        let mut changed = FilingCase::new(Operand::BaseCost);
        changed.source_byte = if amended { "42" } else { "41" }.into();
        if amended {
            changed.vintage = FilingVintage::Amended(1);
        } else {
            changed.filing_year = 2019;
            changed.column = "current".into();
        }
        let replacement = selected(changed, "substitute-source");
        let actual_id = replacement.selection.fact().id().clone();
        assert_eq!(
            replacement.selection.fact().key().cell.period,
            expected_fact.key().cell.period
        );
        assert_eq!(
            replacement
                .selection
                .fact()
                .value()
                .exact_money()
                .unwrap()
                .0
                .minor(),
            expected_fact.value().exact_money().unwrap().0.minor()
        );
        assert_ne!(actual_id, wanted.fact_id);
        if amended {
            assert_ne!(
                replacement.selection.fact().key().vintage,
                expected_fact.key().vintage
            );
        } else {
            assert_ne!(
                replacement.selection.fact().key().cell.locator,
                expected_fact.key().cell.locator
            );
        }
        fixture.extra_rights.extend(replacement.rights);
        // Deliberately supply another real selection under the registered key.
        // The constructor must retain it for guarding and diagnose it lazily.
        fixture
            .selections
            .insert(wanted.fact_id.clone(), replacement.selection);
        let reader = fixture.reader();
        let reconstruction = fixture.reconstruction();
        let view = visible(reconstruction.project(&Label::public(), &reader.context()));
        assert_incomplete(&view);
        assert_eq!(
            row(&view, "C000001").disposition(),
            FilerDisposition::Incomplete
        );
        assert!(has_issue(
            &view,
            |issue| matches!(issue, LineageIssue::FactIdentityMismatch(id) if id == &wanted.fact_id)
        ));
        let ledger = &row(&view, "C000001").operands()[&Operand::BaseCost];
        assert_eq!(ledger.expected(), &fixture.operands()[&Operand::BaseCost]);
        assert_eq!(ledger.expected().initial, wanted);
        assert_ne!(ledger.expected().initial.fact_id, actual_id);
        assert!(
            row(&view, "C000001").operands()[&Operand::BaseCost]
                .facts()
                .iter()
                .any(|fact| fact.selection().fact().id() == &actual_id)
        );
        let comparison = visible(reconstruction.compare_workpaper(
            &fixture.workpaper(),
            &Label::public(),
            &reader.context(),
        ));
        assert_eq!(
            comparison.arithmetic_verdict(),
            RowComparisonVerdict::Incomplete
        );
        assert_eq!(comparison.lineage_status(), LineageStatus::Incomplete);
    }
}

#[test]
fn missing_eligible_filer_operand_never_becomes_a_reduced_cohort() {
    let mut fixture = Fixture::new();
    let missing = add_second_eligible(&mut fixture);
    let reader = fixture.reader();
    let complete = visible(
        fixture
            .reconstruction()
            .project(&Label::public(), &reader.context()),
    );
    assert_eq!(complete.kahn().unwrap().eligible_count(), 2);
    close_to_independent_100(complete.kahn().unwrap().differential_pp().get());

    fixture.selections.remove(&missing);
    let incomplete = visible(
        fixture
            .reconstruction()
            .project(&Label::public(), &reader.context()),
    );
    assert_incomplete(&incomplete);
    assert_eq!(incomplete.rows().len(), 2);
    assert_eq!(
        row(&incomplete, "C000001").disposition(),
        FilerDisposition::Eligible
    );
    assert_eq!(
        row(&incomplete, "C000002").disposition(),
        FilerDisposition::Incomplete
    );
    assert!(has_issue(
        &incomplete,
        |issue| matches!(issue, LineageIssue::MissingFact(id) if id == &missing)
    ));
    assert_eq!(
        row(&incomplete, "C000002").operands()[&Operand::BaseBarrelMiles]
            .expected()
            .initial
            .fact_id,
        missing
    );
}

#[test]
fn historical_public_selection_stays_incomplete_after_current_source_authorization() {
    let mut fixture = Fixture::new();
    let mut historical = FilingCase::new(Operand::BaseCost);
    historical.mode = FilingReadMode::HistoricalPublic;
    historical.label = private();
    fixture.replace_filing(historical, "base-cost-source");
    let required = fixture.operands()[&Operand::BaseCost].initial.clone();
    let selection = &fixture.selections[&required.fact_id];
    assert!(selection.is_hindcast());
    assert!(selection.public_proof().is_some());
    let reconstruction = fixture.reconstruction();
    let denied = fixture.reader();
    assert!(matches!(
        reconstruction
            .project(&Label::public(), &denied.context())
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = fixture.private_reader();
    let view = visible(reconstruction.project(&Label::public(), &allowed.context()));
    assert_incomplete(&view);
    assert!(has_issue(&view, |issue| {
        matches!(issue, LineageIssue::HistoricalSelection(id) if id == &required.fact_id)
            && issue.refusal_code() == Some(208)
    }));
    let operand = &row(&view, "C000001").operands()[&Operand::BaseCost];
    assert_eq!(operand.expected().initial, required);
    assert!(operand.facts()[0].selection().is_hindcast());
    let comparison = visible(reconstruction.compare_workpaper(
        &fixture.workpaper(),
        &Label::public(),
        &allowed.context(),
    ));
    assert_eq!(
        comparison.arithmetic_verdict(),
        RowComparisonVerdict::Incomplete
    );
    assert_eq!(comparison.lineage_status(), LineageStatus::Incomplete);
}

#[test]
fn missing_eligibility_cutoff_authority_does_not_create_an_eligible_row() {
    let mut fixture = Fixture::new();
    fixture.spec.sources.remove(&scope("eligibility-cutoff"));
    let reader = fixture.reader();
    let view = visible(
        fixture
            .reconstruction()
            .project(&Label::public(), &reader.context()),
    );
    assert_incomplete(&view);
    assert!(has_issue(
        &view,
        |issue| matches!(issue, LineageIssue::MissingAuthority(id) if id == &scope("eligibility-cutoff"))
    ));
}

#[test]
fn equal_display_and_cohort_cannot_hide_wrong_exact_base_year_weights() {
    let mut fixture = Fixture::new();
    for (operand, source_key) in [
        (Operand::BaseBarrelMiles, "base-bm-source"),
        (Operand::EndBarrelMiles, "end-bm-source"),
    ] {
        let mut changed = FilingCase::new(operand);
        changed.amount = 200;
        fixture.replace_filing(changed, source_key);
    }
    let reader = fixture.reader();
    let reconstruction = fixture.reconstruction();
    let candidate = visible(reconstruction.project(&Label::public(), &reader.context()));
    assert_eq!(candidate.arithmetic_status(), ArithmeticStatus::Complete);
    close_to_independent_100(candidate.kahn().unwrap().differential_pp().get());
    let comparison = visible(reconstruction.compare_workpaper(
        &fixture.workpaper(),
        &Label::public(),
        &reader.context(),
    ));
    assert_eq!(
        comparison.arithmetic_verdict(),
        RowComparisonVerdict::Failed
    );
    assert!(comparison.mismatches().iter().any(|mismatch| matches!(
        mismatch, RowMismatch::BaseWeight { cid, observed, expected }
            if cid == "C000001"
                && *observed == Rational::from_integer(200)
                && *expected == Rational::from_integer(100)
    )));
    let difference = comparison.differential().unwrap();
    assert_eq!(difference.observed_display(), difference.expected_display());
    assert_eq!(comparison.lineage_status(), LineageStatus::Incomplete);
}

#[test]
fn comparison_cells_cannot_fill_or_change_the_frozen_filing_candidate() {
    let mut fixture = Fixture::new();
    let reconstruction = fixture.reconstruction();
    let reader = fixture.reader();
    let before = visible(reconstruction.project(&Label::public(), &reader.context()));
    if let WorkpaperDisposition::Eligible { end, .. } = &mut fixture.workbook.rows[0].disposition {
        end.cost =
            WorkbookDecimal::new(WorkbookCell::new("Inputs", "C2").unwrap(), "6400").unwrap();
    }
    let comparison = visible(reconstruction.compare_workpaper(
        &fixture.workpaper(),
        &Label::public(),
        &reader.context(),
    ));
    assert_eq!(
        comparison.arithmetic_verdict(),
        RowComparisonVerdict::Failed
    );
    assert!(comparison.mismatches().iter().any(|mismatch| matches!(
        mismatch, RowMismatch::Operand { operand: Operand::EndCost, observed, expected, .. }
            if *observed == Rational::from_integer(3200) && *expected == Rational::from_integer(6400)
    )));
    let after = visible(reconstruction.project(&Label::public(), &reader.context()));
    assert_eq!(before.digest(), after.digest());
    assert_eq!(
        before.input().unwrap().digest(),
        after.input().unwrap().digest()
    );
    close_to_independent_100(after.kahn().unwrap().differential_pp().get());
}

#[test]
fn hidden_unused_filing_and_excluded_authority_precede_numeric_diagnostics() {
    for hidden_exclusion in [false, true] {
        let mut fixture = Fixture::new();
        let missing = fixture.operands()[&Operand::BaseCost]
            .initial
            .fact_id
            .clone();
        fixture.selections.remove(&missing);
        if hidden_exclusion {
            fixture
                .spec
                .sources
                .get_mut(&scope("excluded-source"))
                .unwrap()
                .admission
                .restrictions
                .label = private();
        } else {
            let mut unused = FilingCase::new(Operand::BaseCost);
            unused.filing_year = 2019;
            unused.column = "current".into();
            unused.source_byte = "77".into();
            unused.label = private();
            let mut extra = selected(unused, "unused-filing-source");
            fixture.extra_rights.extend(extra.rights);
            // Only the actual selected fact is private in this arm. A public
            // auxiliary authority must not erase that original source taint.
            extra.authority.admission.restrictions.label = Label::public();
            fixture
                .spec
                .sources
                .insert(scope("unused-filing-source"), extra.authority);
            fixture
                .selections
                .insert(extra.selection.fact().id().clone(), extra.selection);
        }
        let reconstruction = fixture.reconstruction();
        let denied = fixture.reader();
        assert!(matches!(
            reconstruction
                .project(&Label::public(), &denied.context())
                .unwrap(),
            Projected::NotFound
        ));
        assert!(matches!(
            reconstruction
                .compare_workpaper(&fixture.workpaper(), &Label::public(), &denied.context(),)
                .unwrap(),
            Projected::NotFound
        ));
        let allowed = fixture.private_reader();
        let view = visible(reconstruction.project(&Label::public(), &allowed.context()));
        assert_incomplete(&view);
        assert!(has_issue(
            &view,
            |issue| matches!(issue, LineageIssue::MissingFact(id) if id == &missing)
        ));
    }
}

#[test]
fn every_material_source_right_is_rechecked_on_reconstruction_and_comparison() {
    let fixture = Fixture::new();
    let reconstruction = fixture.reconstruction();
    let allowed = fixture.reader();
    let initial = visible(reconstruction.project(&Label::public(), &allowed.context()));
    assert_eq!(initial.arithmetic_status(), ArithmeticStatus::Complete);
    for key in [
        "lineage-manifest",
        "eligibility-cutoff",
        "excluded-source",
        "ppi-source",
        "quantile-source",
        "basis-source",
        "base-cost-source",
        "end-cost-source",
    ] {
        let omitted = rights(fixture.spec.sources[&scope(key)].pin.rights_source());
        let revoked = reader(fixture.rights(), Some(omitted), internal());
        rights_refusal(reconstruction.project(&Label::public(), &revoked.context()));
        rights_refusal(reconstruction.compare_workpaper(
            &fixture.workpaper(),
            &Label::public(),
            &revoked.context(),
        ));
    }
    let workbook_right =
        rights(WorkpaperSourceId::Workbook(fixture.workbook.source_sha256).rights_source());
    let comparator_revoked = reader(fixture.rights(), Some(workbook_right), internal());
    // A declared use of the revoked workbook remains forbidden even when the
    // reconstruction does not need it. A reconstruction-only operation omits
    // that source from its actual use as well as from its grants.
    rights_refusal(reconstruction.project(&Label::public(), &comparator_revoked.context()));
    let mut reconstruction_rights = fixture.rights();
    assert!(reconstruction_rights.remove(&workbook_right));
    let reconstruction_reader = reader(reconstruction_rights, None, internal());
    assert_eq!(
        visible(reconstruction.project(&Label::public(), &reconstruction_reader.context(),))
            .arithmetic_status(),
        ArithmeticStatus::Complete
    );
    // Workbook custody is material to comparison; revocation cannot
    // manufacture a mismatch report.
    rights_refusal(reconstruction.compare_workpaper(
        &fixture.workpaper(),
        &Label::public(),
        &comparator_revoked.context(),
    ));
}

#[test]
fn hidden_comparator_authority_suppresses_cut_mismatch_until_authorized() {
    let mut fixture = Fixture::new();
    fixture.workbook.cut = QueryCut::new(
        fpline_core::RuntimeId::parse("anc_other-workbook-cut").unwrap(),
        100,
        cut().at(),
    )
    .unwrap();
    fixture
        .workbook
        .sources
        .get_mut(&WorkpaperSourceId::Workbook(fixture.workbook.source_sha256))
        .unwrap()
        .restrictions
        .label = private();
    let reconstruction = fixture.reconstruction();
    let denied = fixture.reader();
    assert!(matches!(
        reconstruction
            .compare_workpaper(&fixture.workpaper(), &Label::public(), &denied.context(),)
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = fixture.private_reader();
    assert_eq!(
        domain_error(reconstruction.compare_workpaper(
            &fixture.workpaper(),
            &Label::public(),
            &allowed.context(),
        )),
        LineageError::CutMismatch
    );
}

#[test]
fn final_roe_adjustment_retains_as_filed_and_adjusted_amounts_with_its_authority() {
    let mut fixture = Fixture::new();
    let mut authority = artifact_authority(
        "roe-authority",
        "synthetic final-order2019ROE adjustment locator",
    );
    authority.admission.restrictions.label = private();
    fixture
        .spec
        .sources
        .insert(scope("roe-authority"), authority);
    fixture
        .operands_mut()
        .get_mut(&Operand::BaseCost)
        .unwrap()
        .transforms
        .push(Transform::FinalRoeAdjustment {
            delta: Rational::from_integer(25),
            authority: scope("roe-authority"),
        });
    let reconstruction = fixture.reconstruction();
    let denied = fixture.reader();
    assert!(matches!(
        reconstruction
            .project(&Label::public(), &denied.context())
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = fixture.private_reader();
    let view = visible(reconstruction.project(&Label::public(), &allowed.context()));
    let operand = &row(&view, "C000001").operands()[&Operand::BaseCost];
    assert_eq!(operand.amount(), Some(Rational::from_integer(125)));
    assert_eq!(operand.steps().len(), 1);
    let transform = &operand.steps()[0];
    assert_eq!(transform.kind(), TransformKind::FinalRoeAdjustment);
    assert_eq!(transform.before(), Rational::from_integer(100));
    assert_eq!(transform.after(), Rational::from_integer(125));
    assert_eq!(transform.parameter(), Rational::from_integer(25));
    assert!(!transform.authority().locator.is_empty());
    assert_eq!(
        operand.facts()[0]
            .selection()
            .fact()
            .value()
            .exact_money()
            .unwrap()
            .0
            .minor(),
        10_000
    );
    assert_eq!(view.lineage_status(), LineageStatus::Incomplete);

    fixture.spec.sources.remove(&scope("roe-authority"));
    let missing_authority = visible(
        fixture
            .reconstruction()
            .project(&Label::public(), &allowed.context()),
    );
    assert_incomplete(&missing_authority);
    assert!(has_issue(
        &missing_authority,
        |issue| matches!(issue, LineageIssue::MissingAuthority(id) if id == &scope("roe-authority"))
    ));
}

#[test]
fn final_2019_roe_cannot_adjust_a_complete_different_year_cohort() {
    let mut fixture = Fixture::new();
    fixture.spec.base_period = annual(2018);
    fixture.spec.end_period = annual(2023);
    for (operand, source_key) in [
        (Operand::BaseCost, "base-cost-source"),
        (Operand::EndCost, "end-cost-source"),
        (Operand::BaseBarrelMiles, "base-bm-source"),
        (Operand::EndBarrelMiles, "end-bm-source"),
    ] {
        let mut changed = FilingCase::new(operand);
        changed.year -= 1;
        changed.filing_year -= 1;
        fixture.replace_filing(changed, source_key);
    }
    let reader = fixture.reader();
    let source = fixture.reconstruction();
    let complete = visible(source.project(&Label::public(), &reader.context()));
    assert_eq!(complete.arithmetic_status(), ArithmeticStatus::Complete);
    close_to_independent_100(complete.kahn().unwrap().differential_pp().get());
    // Equal numeric rows in a different annual interval are not row ties.
    let comparison = visible(source.compare_workpaper(
        &fixture.workpaper(),
        &Label::public(),
        &reader.context(),
    ));
    assert_eq!(
        comparison.arithmetic_verdict(),
        RowComparisonVerdict::Failed
    );
    assert!(comparison.mismatches().contains(&RowMismatch::Period));
    assert_eq!(
        comparison
            .rows()
            .iter()
            .find(|row| row.cid() == "C000001")
            .unwrap()
            .verdict(),
        RowComparisonVerdict::Failed
    );

    fixture.spec.sources.insert(
        scope("roe-authority"),
        artifact_authority("roe-authority", "synthetic final-order 2019 ROE adjustment"),
    );
    fixture
        .operands_mut()
        .get_mut(&Operand::BaseCost)
        .unwrap()
        .transforms
        .push(Transform::FinalRoeAdjustment {
            delta: Rational::from_integer(25),
            authority: scope("roe-authority"),
        });
    let reader = fixture.reader();
    let view = visible(
        fixture
            .reconstruction()
            .project(&Label::public(), &reader.context()),
    );
    assert_incomplete(&view);
    assert!(has_issue(&view, |issue| {
        matches!(issue, LineageIssue::UnsupportedTransform(Operand::BaseCost))
    }));
    let operand = &row(&view, "C000001").operands()[&Operand::BaseCost];
    assert_eq!(operand.expected(), &fixture.operands()[&Operand::BaseCost]);
    assert!(operand.steps().is_empty());
    assert!(operand.amount().is_none());
}

#[test]
fn consolidation_requires_a_canonical_contributor_cid_without_inventing_identity_assurance() {
    // The filing owner permits variable-length issuer CID digits. The bounded
    // Kahn lineage cohort requires the exact C+six-digit identity convention.
    for contributor in ["C000003", "C123"] {
        let mut fixture = Fixture::new();
        let mut changed = FilingCase::new(Operand::BaseCost);
        changed.cid = contributor.into();
        changed.source_byte = "47".into();
        changed.amount = 25;
        let selected = selected(changed, "contributor-source");
        let required = selected.requirement.clone();
        fixture.extra_rights.extend(selected.rights);
        fixture
            .spec
            .sources
            .insert(scope("contributor-source"), selected.authority);
        fixture.spec.sources.insert(
            scope("consolidation-authority"),
            artifact_authority(
                "consolidation-authority",
                "synthetic source-declared contributor mapping",
            ),
        );
        fixture
            .selections
            .insert(selected.selection.fact().id().clone(), selected.selection);
        fixture
            .operands_mut()
            .get_mut(&Operand::BaseCost)
            .unwrap()
            .transforms
            .push(Transform::Consolidate {
                fact: required.clone(),
                authority: scope("consolidation-authority"),
            });
        let reader = fixture.reader();
        let view = visible(
            fixture
                .reconstruction()
                .project(&Label::public(), &reader.context()),
        );
        let operand = &row(&view, "C000001").operands()[&Operand::BaseCost];
        assert_eq!(operand.expected(), &fixture.operands()[&Operand::BaseCost]);
        assert_eq!(operand.facts().len(), 2);
        assert_eq!(
            operand.facts()[1].selection().fact().id(),
            &required.fact_id
        );
        assert_eq!(view.lineage_status(), LineageStatus::Incomplete);
        if contributor == "C000003" {
            assert_eq!(view.arithmetic_status(), ArithmeticStatus::Complete);
            assert_eq!(operand.amount(), Some(Rational::from_integer(125)));
            assert_eq!(operand.steps().len(), 1);
            assert_eq!(operand.steps()[0].kind(), TransformKind::Consolidate);
            assert_eq!(operand.steps()[0].added_fact(), Some(&required.fact_id));
        } else {
            assert_incomplete(&view);
            assert!(has_issue(&view, |issue| {
                matches!(issue, LineageIssue::WrongRespondent(id) if id == &required.fact_id)
            }));
            assert!(operand.amount().is_none());
            assert!(operand.steps().is_empty());
        }
    }
}

#[test]
fn pinned_plan_and_source_cut_cannot_be_changed_after_registration() {
    let mut fixture = Fixture::new();
    let frozen = LineagePlan::content_digest(&fixture.spec).unwrap();
    fixture
        .operands_mut()
        .get_mut(&Operand::BaseCost)
        .unwrap()
        .transforms
        .push(Transform::Correction {
            delta: Rational::from_integer(1),
            authority: scope("eligibility-cutoff"),
        });
    assert!(matches!(
        LineagePlan::from_pinned(fixture.spec.clone(), frozen),
        Err(LineageError::PlanPinMismatch)
    ));

    let mut other_cut = Fixture::new();
    other_cut.spec.cut = QueryCut::new(
        fpline_core::RuntimeId::parse("anc_replayed-under-another-cut").unwrap(),
        100,
        cut().at(),
    )
    .unwrap();
    let reader = other_cut.reader();
    let view = visible(
        other_cut
            .reconstruction()
            .project(&Label::public(), &reader.context()),
    );
    assert_incomplete(&view);
    assert!(has_issue(&view, |issue| matches!(
        issue,
        LineageIssue::CutMismatch(_)
    )));
}

#[test]
fn wrong_currency_and_unknown_original_availability_supply_no_candidate() {
    let mut currency = Fixture::new();
    let mut changed = FilingCase::new(Operand::BaseCost);
    changed.currency = Ccy::Cad;
    currency.replace_filing(changed, "base-cost-source");
    let reader = currency.reader();
    let view = visible(
        currency
            .reconstruction()
            .project(&Label::public(), &reader.context()),
    );
    assert_incomplete(&view);
    assert!(has_issue(&view, |issue| matches!(
        issue,
        LineageIssue::UnitMismatch(_)
    )));

    let mut unknown = Fixture::new();
    unknown
        .spec
        .sources
        .get_mut(&scope("eligibility-cutoff"))
        .unwrap()
        .admission
        .available_to_decider = AvailabilityTime::Unknown;
    let reader = unknown.reader();
    let view = visible(
        unknown
            .reconstruction()
            .project(&Label::public(), &reader.context()),
    );
    assert_incomplete(&view);
    assert!(has_issue(&view, |issue| issue.refusal_code() == Some(221)));
}

#[test]
fn input_permutation_preserves_plan_reconstruction_and_reconciliation_identities() {
    let mut fixture = Fixture::new();
    let reader = fixture.reader();
    let first = fixture.reconstruction();
    let before = visible(first.project(&Label::public(), &reader.context()));
    let comparison_before =
        visible(first.compare_workpaper(&fixture.workpaper(), &Label::public(), &reader.context()));
    fixture.spec.rows.reverse();
    fixture.workbook.rows.reverse();
    let reordered = fixture.reconstruction();
    let after = visible(reordered.project(&Label::public(), &reader.context()));
    let comparison_after = visible(reordered.compare_workpaper(
        &fixture.workpaper(),
        &Label::public(),
        &reader.context(),
    ));
    assert_eq!(first.plan_digest(), reordered.plan_digest());
    assert_eq!(before.digest(), after.digest());
    assert_eq!(comparison_before.digest(), comparison_after.digest());
}
