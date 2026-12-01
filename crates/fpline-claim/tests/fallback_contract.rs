mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{ClaimId, Digest, WorldId};

const RES: TemporalResolution = TemporalResolution::DailyOrCoarser;

fn original() -> Refusal {
    Refusal {
        code: RefusalCode::NoClaimInDomain,
        rule: "NL-6",
        reason: "the requested measured path has no admissible source".into(),
    }
}

fn leaf_at(
    name: &str, evidence: Evidence, coverage: Coverage,
    values: Vec<(SupportCell, fpline_units::Rational)>,
    facts: StateFacts, at: &QueryCut,
) -> NumericClaim {
    let state = ClaimState::evaluate(&evidence, &facts, at, ViewDecision::Visible);
    let input = ClaimInput::new(ClaimInputParts {
        evidence, state, coverage, validity: facts.validity,
        dimension: energy_dimension(), role: InputRole::Series,
        world: WorldId::parse("shp.fixture").unwrap(),
        calibration: Calibration::Uncalibrated, origin: DataOrigin::Public, resolution: RES,
    }).unwrap();
    NumericClaim::from_admitted(
        input, ScalarSemantics::IntervalTotal, values, ClaimId::parse(name).unwrap(),
        RenderMetadata::new("fallback source vintage", "unbounded source uncertainty").unwrap(),
    ).unwrap()
}

fn leaf(name: &str, evidence: Evidence, end: i64, amount: i128) -> NumericClaim {
    leaf_at(
        name, evidence, Coverage::complete(domain("meter", 0, end)).unwrap(),
        vec![(SupportCell::new(scope("meter"), interval(0, end)), rat(amount, 1))],
        facts(), &cut(10),
    )
}

fn use_request() -> UseRequest { request(Meaning::Other, Meaning::Other) }

#[test]
fn fallback_renders_the_executed_numbers_with_its_own_lineage_and_refusal() {
    let evidence = source(SourceEvidence::Assumed);
    let input = leaf_at(
        "clm_fallback_sum", evidence, Coverage::complete(domain("meter", 0, 20)).unwrap(),
        vec![
            (SupportCell::new(scope("meter"), interval(0, 10)), rat(17, 1)),
            (SupportCell::new(scope("meter"), interval(10, 20)), rat(25, 1)),
        ],
        facts(), &cut(10),
    );
    let transform = qualified("transform.additive_union");
    let declaration = FallbackDeclaration::new(original().code, &transform);
    let output = NumericClaim::additive_union(&[&input], &transform, RES).unwrap();
    let fallback = apply_fallback(original(), &declaration, &transform, output).unwrap();
    let Rendered::Value { value, ceiling, knowledge, metadata, .. } =
        render_fallback_total(Some(&fallback), &use_request(), TotalScope::Complete).unwrap()
    else { panic!("an eligible fallback must render") };
    assert_eq!(value.value().value(), rat(42, 1));
    assert_eq!(value.original_refusal(), &original());
    assert_eq!(value.declaration(), &declaration);
    assert_eq!(ceiling, Ceiling::Assumed);
    assert_eq!(knowledge, Knowledge::Estimated);
    assert_eq!(metadata.uncertainty(), "unbounded source uncertainty");
    let numeric = value.value().metadata();
    assert_eq!(numeric.admission().ceiling(), Ceiling::Assumed);
    assert_eq!(numeric.sources().len(), 1);
    assert_eq!(numeric.sources().values().next().unwrap().uncertainty(), metadata.uncertainty());
    assert_eq!(numeric.transforms().len(), 1);
    let trace = numeric.transforms().iter().next().unwrap();
    assert_eq!(trace.id(), transform.contract().id());
    assert_eq!(trace.registry(), transform.registry_digest());
    assert_eq!(trace.qualification(), transform.witness());
    assert_eq!(trace.shift(), None);
    assert_eq!(declaration.cut(), transform.cut());
    assert_eq!(declaration.parameters(), &FallbackParameters::None);
    assert!(matches!(numeric.color(), Color::Estimated { unbounded: true }));

    let Rendered::Value { value: series, .. } =
        render_fallback_series(Some(&fallback), &use_request()).unwrap()
    else { panic!("the same fallback must expose its admitted cells") };
    assert_eq!(series.value().values().len(), 2);
    assert_eq!(series.original_refusal(), value.original_refusal());
    assert_eq!(series.value().metadata(), numeric);
}

#[test]
fn source_admission_alone_cannot_impersonate_executed_fallback() {
    let transform = qualified("transform.additive_union");
    let declaration = FallbackDeclaration::new(original().code, &transform);
    let source = leaf("clm_fallback_unexecuted", reported(), 10, 999);
    let error = refusal(apply_fallback(original(), &declaration, &transform, source).unwrap_err());
    assert_eq!(error.code, RefusalCode::Laundering);
    assert_eq!(error.rule, "NL-6");
}

#[test]
fn final_producer_must_match_even_when_the_declared_receipt_is_an_ancestor() {
    let transform = qualified("transform.additive_union");
    let input = leaf("clm_fallback_ancestor", reported(), 10, 7);
    let first = NumericClaim::additive_union(&[&input], &transform, RES).unwrap();
    let registry = registry();
    let id = transform.contract().id();
    let mut later_witness = witness(&registry, id);
    later_witness.receipt = digest("second qualification of the same operator");
    let later = registry.qualify(id, &later_witness, &cut(10)).unwrap();
    let descendant = NumericClaim::additive_union(&[&first], &later, RES).unwrap();
    let Rendered::Value { value, .. } = render_numeric_series(Some(&descendant), &use_request()).unwrap()
    else { panic!("descendant must render before fallback selection") };
    assert!(value.metadata().transforms().iter().any(|trace| trace.qualification() == transform.witness()));
    assert!(value.metadata().transforms().iter().any(|trace| trace.qualification() == later.witness()));
    let declaration = FallbackDeclaration::new(original().code, &transform);
    assert_eq!(refusal(apply_fallback(
        original(), &declaration, &transform, descendant.clone(),
    ).unwrap_err()).code, RefusalCode::Laundering);
    let correct = FallbackDeclaration::new(original().code, &later);
    assert!(apply_fallback(original(), &correct, &later, descendant).is_ok());

    let shift = qualified("transform.pushforward");
    let shifted = first.pushforward(1, digest("ancestor rejection shift"), &shift, RES).unwrap();
    assert!(apply_fallback(original(), &declaration, &transform, shifted).is_err());
}

#[test]
fn refusal_code_qualification_and_pinned_cut_cannot_be_substituted() {
    let transform = qualified("transform.additive_union");
    let declaration = FallbackDeclaration::new(original().code, &transform);
    let input = leaf("clm_fallback_cut", reported(), 10, 9);
    let output = NumericClaim::additive_union(&[&input], &transform, RES).unwrap();
    let wrong_refusal = Refusal { code: RefusalCode::Stale, ..original() };
    assert!(apply_fallback(wrong_refusal, &declaration, &transform, output.clone()).is_err());

    let registry = registry();
    let id = transform.contract().id();
    let other_cut = cut(11);
    let later_transform = registry.qualify(id, &witness(&registry, id), &other_cut).unwrap();
    assert!(apply_fallback(original(), &declaration, &later_transform, output.clone()).is_err());
    let later_declaration = FallbackDeclaration::new(original().code, &later_transform);
    assert!(apply_fallback(original(), &later_declaration, &later_transform, output).is_err());
    let later_input = leaf_at(
        "clm_fallback_later_cut", reported(), Coverage::complete(domain("meter", 0, 10)).unwrap(),
        vec![(SupportCell::new(scope("meter"), interval(0, 10)), rat(9, 1))],
        facts(), &other_cut,
    );
    let later_output = NumericClaim::additive_union(&[&later_input], &later_transform, RES).unwrap();
    assert!(apply_fallback(original(), &declaration, &transform, later_output.clone()).is_err());
    assert!(apply_fallback(original(), &later_declaration, &later_transform, later_output).is_ok());
}

#[test]
fn declared_time_shift_requires_the_exact_seconds_and_map_receipt() {
    let transform = qualified("transform.pushforward");
    let map = digest("declared fallback time map");
    let input = leaf("clm_fallback_shift", reported(), 10, 11);
    let output = input.pushforward(10, map, &transform, RES).unwrap();
    let declaration = FallbackDeclaration::time_shift(original().code, &transform, 10, map).unwrap();
    let fallback = apply_fallback(original(), &declaration, &transform, output.clone()).unwrap();
    let Rendered::Value { value, .. } = render_fallback_series(Some(&fallback), &use_request()).unwrap()
    else { panic!("declared time-shift fallback must render") };
    let cell = value.value().values().keys().next().unwrap();
    assert_eq!(cell.interval(), interval(10, 20));
    assert_eq!(value.declaration().parameters(), &FallbackParameters::TimeShift { seconds: 10, map_receipt: map });
    for mismatch in [
        FallbackDeclaration::new(original().code, &transform),
        FallbackDeclaration::time_shift(original().code, &transform, 11, map).unwrap(),
        FallbackDeclaration::time_shift(original().code, &transform, 10, digest("a different map")).unwrap(),
    ] {
        assert!(apply_fallback(original(), &mismatch, &transform, output.clone()).is_err());
    }
    let zero = Digest::from_bytes([0; 32]);
    assert!(FallbackDeclaration::time_shift(original().code, &transform, 10, zero).is_err());
    assert!(FallbackDeclaration::time_shift(
        original().code, &qualified("transform.additive_union"), 10, map,
    ).is_err());
}

#[test]
fn fallback_never_fills_missing_coverage_with_zero_or_an_invented_total() {
    let coverage = Coverage::measured(domain("meter", 0, 20), domain("meter", 0, 10)).unwrap();
    let input = leaf_at(
        "clm_fallback_partial", source(SourceEvidence::Assumed), coverage.clone(),
        vec![(SupportCell::new(scope("meter"), interval(0, 10)), rat(21, 1))],
        facts(), &cut(10),
    );
    let transform = qualified("transform.additive_union");
    let declaration = FallbackDeclaration::new(original().code, &transform);
    let output = NumericClaim::additive_union(&[&input], &transform, RES).unwrap();
    let fallback = apply_fallback(original(), &declaration, &transform, output).unwrap();
    assert_eq!(refusal(render_fallback_total(
        Some(&fallback), &use_request(), TotalScope::Complete,
    ).unwrap_err()).code, RefusalCode::SupportMismatch);
    let Rendered::Value { value, .. } =
        render_fallback_total(Some(&fallback), &use_request(), TotalScope::Covered).unwrap()
    else { panic!("the explicit covered subtotal must remain available") };
    assert_eq!(value.value().value(), rat(21, 1));
    assert_eq!(value.value().scope(), TotalScope::Covered);
    assert_eq!(value.value().metadata().coverage(), &coverage);
    assert_eq!(value.value().metadata().coverage().missing(), &domain("meter", 10, 20));
    assert_eq!(value.original_refusal(), &original());
}

#[test]
fn output_freshness_blocks_fallback_numbers_before_arithmetic_or_semantic_diagnostics() {
    let mut source_facts = facts();
    source_facts.validity = interval(-100, 100);
    let input = leaf_at(
        "clm_fallback_stale", reported(), Coverage::complete(domain("meter", 0, 20)).unwrap(),
        vec![
            (SupportCell::new(scope("meter"), interval(0, 10)), rat(i128::MAX, 1)),
            (SupportCell::new(scope("meter"), interval(10, 20)), rat(1, 1)),
        ],
        source_facts, &cut(10),
    );
    let transform = qualified("transform.pushforward");
    let map = digest("shift current validity outside the pinned query");
    let output = input.pushforward(200, map, &transform, RES).unwrap();
    let declaration = FallbackDeclaration::time_shift(original().code, &transform, 200, map).unwrap();
    let secret_refusal = Refusal { reason: "private original-path detail".into(), ..original() };
    let fallback = apply_fallback(secret_refusal, &declaration, &transform, output).unwrap();
    let debug = format!("{fallback:?}");
    assert!(!debug.contains(&i128::MAX.to_string()));
    assert!(!debug.contains("private original-path detail"));
    let mut invalid_request = use_request();
    invalid_request.to = Meaning::Measured;
    assert!(matches!(
        render_fallback_total(Some(&fallback), &invalid_request, TotalScope::Complete).unwrap(),
        Rendered::State { blocking: BlockingAxis::Freshness(_) },
    ));
    assert!(matches!(
        render_fallback_series(Some(&fallback), &invalid_request).unwrap(),
        Rendered::State { blocking: BlockingAxis::Freshness(_) },
    ));
}

#[test]
fn pending_and_failed_qualifications_remain_screen_only_in_fallbacks() {
    for disposition in [GateDisposition::Pending, GateDisposition::Failed] {
        let restriction = QualificationRestriction {
            gate: "GATE-FALLBACK-FIXTURE".into(), disposition, purpose: Purpose::AsFiled,
        };
        let input = leaf("clm_fallback_screen", reported().restricted(restriction.clone()).unwrap(), 10, 31);
        let transform = qualified("transform.additive_union");
        let declaration = FallbackDeclaration::new(original().code, &transform);
        let output = NumericClaim::additive_union(&[&input], &transform, RES).unwrap();
        let fallback = apply_fallback(original(), &declaration, &transform, output).unwrap();
        let Rendered::Value { value, qualification_restrictions, .. } =
            render_fallback_total(Some(&fallback), &use_request(), TotalScope::Complete).unwrap()
        else { panic!("screen-only values remain labelled and displayable") };
        assert_eq!(value.value().value(), rat(31, 1));
        assert_eq!(qualification_restrictions.into_iter().collect::<Vec<_>>(), vec![restriction]);
        let mut conclusion = use_request();
        conclusion.requirement = UseRequirement::QualifiedConclusion;
        assert_eq!(refusal(render_fallback_total(
            Some(&fallback), &conclusion, TotalScope::Complete,
        ).unwrap_err()).rule, "NL-22");
    }
}

#[test]
fn absent_fallback_is_absent_in_both_renderers() {
    assert_eq!(render_fallback_total(None, &use_request(), TotalScope::Complete).unwrap(), Rendered::NotFound);
    assert_eq!(render_fallback_series(None, &use_request()).unwrap(), Rendered::NotFound);
}
