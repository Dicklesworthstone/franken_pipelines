mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{BasisId, ClaimId, WorldId};
use fpline_time::AvailabilityTime;

const RES: TemporalResolution = TemporalResolution::DailyOrCoarser;

fn metadata() -> RenderMetadata {
    RenderMetadata::new("synthetic vintage at anc_fixture", "exact fixture; not production qualification").unwrap()
}

#[test]
fn registered_transform_to_render_keeps_screen_only_and_weakest_evidence() {
    let restriction = QualificationRestriction {
        gate: "GATE-CLAIM-FIXTURE".into(), disposition: GateDisposition::Failed, purpose: Purpose::AsFiled,
    };
    let restricted = reported().restricted(restriction.clone()).unwrap();
    let a = member(restricted.clone(), Coverage::complete(domain("meter", 0, 86_400)).unwrap());
    let b = member(source(SourceEvidence::Assumed), Coverage::complete(domain("meter", 86_400, 172_800)).unwrap());
    let derived = compose(&[&a, &b], &qualified("transform.additive_union"), MappingRequest::Natural, RES).unwrap();
    assert_eq!(derived.evidence().ceiling(), Ceiling::Assumed);
    assert_eq!(derived.state().knowledge(), Knowledge::Estimated);
    assert!(derived.evidence().screen_only());
    let Rendered::Value { value, qualification_restrictions, knowledge, ceiling, .. } =
        render(Some(805_000_i128), Some(derived.state()), metadata()) else { panic!("screen display must remain available") };
    assert_eq!(value, 805_000);
    assert_eq!(qualification_restrictions.into_iter().collect::<Vec<_>>(), vec![restriction]);
    assert_eq!(knowledge, Knowledge::Estimated);
    assert_eq!(ceiling, Ceiling::Assumed);
    let mut conclusion = request(Meaning::Other, Meaning::Other);
    conclusion.requirement = UseRequirement::QualifiedConclusion;
    assert_eq!(refusal(guard_use(derived.evidence(), &conclusion).unwrap_err()).rule, "NL-22");
    let attested = derived.evidence().attest(digest("signature is authority, not additional evidence"));
    assert_eq!(attested.evidence(), derived.evidence());
    assert!(attested.evidence().require_ceiling(Ceiling::Measured).is_err());

    let physical_only = reported().restricted(QualificationRestriction {
        gate: "GATE-PHYSICAL-FIXTURE".into(), disposition: GateDisposition::Pending, purpose: Purpose::Physical,
    }).unwrap();
    assert!(!physical_only.screen_only());
    assert!(guard_use(&physical_only, &conclusion).is_ok());
    let Rendered::Value { qualification_restrictions, .. } =
        render(Some(1), Some(&state(&physical_only)), metadata()) else { panic!("as-filed display is eligible") };
    assert!(qualification_restrictions.is_empty());
}

#[test]
fn reported_is_known_as_filed_and_estimated_as_physical() {
    let source = SourceEvidence::Reported {
        filing: FilingFactId::parse("ff_report").unwrap(), source: digest("filing"),
        reporting_basis: scope("fixture"),
    };
    let as_filed = Evidence::source(source.clone(), Purpose::AsFiled, scope("fixture"));
    let physical = Evidence::source(source, Purpose::Physical, scope("fixture"));
    assert_eq!(as_filed.ceiling(), Ceiling::Reported);
    assert_eq!(state(&as_filed).knowledge(), Knowledge::Known);
    assert_eq!(physical.ceiling(), Ceiling::Uncalibrated);
    assert_eq!(state(&physical).knowledge(), Knowledge::Estimated);
    assert!(matches!(physical.color(), Color::Estimated { .. }));
    for bad in ["ff_a.b", "ff_-", "ff_a_", "ff_", "not_a_filing"] {
        assert!(FilingFactId::parse(bad).is_err());
    }
}

#[test]
fn current_provisional_then_superseded_at_later_cut() {
    let evidence = reported();
    let mut fact = facts();
    let window = CorrectionWindow { correction_deadline: time(30), governing_rule: scope("rule.correction") };
    fact.settlement = SettlementEvidence::Correctable(window.clone());
    fact.supersession = Some(SupersessionEvidence {
        by: ClaimId::parse("clm_replacement").unwrap(), admitted_sequence: 20,
    });
    let before = ClaimState::evaluate(&evidence, &fact, &cut(10), ViewDecision::Visible);
    assert_eq!(before.freshness(), &Freshness::Current);
    let Rendered::Value { finality, .. } = render(Some(7), Some(&before), metadata()) else { panic!("current provisional number should display") };
    assert!(matches!(finality, Finality::Provisional { windows } if windows.contains(&window)));
    let after = ClaimState::evaluate(&evidence, &fact, &cut(20), ViewDecision::Visible);
    assert!(matches!(render(Some(7), Some(&after), metadata()), Rendered::State { blocking: BlockingAxis::Freshness(_) }));
    assert_eq!(after.blocking_axis().unwrap().refusal_code(), Some(RefusalCode::Stale));

    fact.supersession = None;
    fact.review_by = Some(time(10));
    let expired = ClaimState::evaluate(&evidence, &fact, &cut(10), ViewDecision::Visible);
    assert!(matches!(expired.freshness(), Freshness::Stale { reasons } if reasons.contains(&StaleReason::Expired)));
    fact.review_by = None;
    fact.settlement = SettlementEvidence::Closed { event: digest("close event") };
    assert!(matches!(ClaimState::evaluate(&evidence, &fact, &cut(10), ViewDecision::Visible).finality(), Finality::Final { .. }));
}

#[test]
fn g_exec_precedence_hidden_existence_and_unknown_zero() {
    let evidence = reported();
    let tolerance = AbsoluteTolerance::from_registry(scope("TOL-FIXTURE"), rat(1, 1), digest("tolerance registry")).unwrap();
    let comparison = Disagreement::compare(ClaimId::parse("clm_a").unwrap(), rat(5,1),
        ClaimId::parse("clm_b").unwrap(), rat(7,1), &tolerance).unwrap();
    assert!(comparison.disagrees());
    let mut fact = facts();
    fact.comparisons.push(comparison);
    fact.review_by = Some(time(0));
    let redacted = ClaimState::evaluate(&evidence, &fact, &cut(10), ViewDecision::Redacted { lane: scope("lane.private") });
    assert!(matches!(render(Some(7), Some(&redacted), metadata()), Rendered::State { blocking: BlockingAxis::Visibility(_) }));
    let visible = ClaimState::evaluate(&evidence, &fact, &cut(10), ViewDecision::Visible);
    assert!(matches!(visible.blocking_axis(), Some(BlockingAxis::Conflict(_))));
    fact.observation = Observation::NotObservable(NotObservableReason::NotCollected);
    let unobserved = ClaimState::evaluate(&evidence, &fact, &cut(10), ViewDecision::Visible);
    assert!(matches!(render(Some(0), Some(&unobserved), metadata()), Rendered::State { blocking: BlockingAxis::Observability(_) }));
    let hidden = ClaimState::evaluate(&evidence, &fact, &cut(10), ViewDecision::HideExistence);
    assert_eq!(render(Some(42), Some(&hidden), metadata()), render::<i32>(None, None, metadata()));
    let assertion = source(SourceEvidence::Assertion);
    assert!(matches!(render(Some(0), Some(&state(&assertion)), metadata()), Rendered::State { blocking: BlockingAxis::Knowledge(Knowledge::Unknown) }));
    let mut indeterminate = facts();
    indeterminate.assessment = EvidenceAssessment::UnboundedFlipMargin;
    assert!(matches!(render(Some(0), Some(&ClaimState::evaluate(&evidence, &indeterminate, &cut(10), ViewDecision::Visible)), metadata()),
        Rendered::State { blocking: BlockingAxis::Knowledge(Knowledge::Indeterminate) }));
    assert!(RenderMetadata::new("", "uncertainty").is_err());
}

#[test]
fn future_availability_and_cross_world_cannot_enter_composition() {
    let evidence = reported();
    let mut future = facts();
    future.availability = AvailabilityTime::at(time(11));
    let unavailable = ClaimState::evaluate(&evidence, &future, &cut(10), ViewDecision::Visible);
    assert!(matches!(unavailable.observability(), Observability::NotObservable { reasons } if reasons.contains(&NotObservableReason::NotYetAvailable)));
    let current = state(&evidence);
    let later = ClaimState::evaluate(&evidence, &facts(), &cut(11), ViewDecision::Visible);
    assert_eq!(refusal(ClaimState::compose(&[&current, &later]).unwrap_err()).code, RefusalCode::AvailabilityLookahead);
    let a = member(evidence.clone(), Coverage::complete(domain("meter", 0, 86_400)).unwrap());
    let other = ClaimInput::new(ClaimInputParts {
        evidence: evidence.clone(), state: state(&evidence), coverage: Coverage::complete(domain("meter", 86_400, 172_800)).unwrap(),
        validity: facts().validity, dimension: energy_dimension(), role: InputRole::Series,
        world: WorldId::parse("shp.other").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: RES,
    }).unwrap();
    assert_eq!(refusal(compose(&[&a, &other], &qualified("transform.additive_union"), MappingRequest::Natural, RES).unwrap_err()).code, RefusalCode::WorldMismatch);
    assert!(ClaimInput::new(ClaimInputParts {
        evidence: source(SourceEvidence::Assumed), state: state(&evidence),
        coverage: Coverage::complete(domain("meter", 0, 86_400)).unwrap(), validity: facts().validity,
        dimension: energy_dimension(), role: InputRole::Series, world: WorldId::parse("shp.fixture").unwrap(),
        calibration: Calibration::Uncalibrated, origin: DataOrigin::Public, resolution: RES,
    }).is_err());
}

#[test]
fn distinct_propositions_do_not_launder_into_measurements_or_physical_facts() {
    let evidence = measured();
    for (from, to, rule) in [
        (Meaning::Scheduled, Meaning::Measured, "NL-9"),
        (Meaning::Confirmed, Meaning::Measured, "NL-9"),
        (Meaning::Nominated, Meaning::Scheduled, "NL-10"),
        (Meaning::FlowPosterior, Meaning::Allocated, "NL-11"),
        (Meaning::TariffMaop, Meaning::MaopOfRecord, "NL-12"),
        (Meaning::CertificateMaop, Meaning::MaopOfRecord, "NL-12"),
        (Meaning::DesignMaop, Meaning::MaopOfRecord, "NL-12"),
        (Meaning::PostedAvailableCapacity, Meaning::PhysicalCapacity, "NL-13"),
        (Meaning::CertificatedHorsepower, Meaning::AvailableHorsepower, "NL-14"),
        (Meaning::DesignDayCapacity, Meaning::CurrentDeliverability, "NL-14"),
        (Meaning::ReportedLauf, Meaning::PhysicalLoss, "NL-15"),
        (Meaning::RecourseRate, Meaning::RealizedRate, "NL-17"),
    ] {
        assert_eq!(refusal(guard_use(&evidence, &request(from, to)).unwrap_err()).rule, rule);
    }
    let mut act = request(Meaning::Nominated, Meaning::Scheduled);
    act.act = Some(ActTransition { from: Meaning::Nominated, to: Meaning::Scheduled, receipt: digest("admitted act fixture") });
    assert!(guard_use(&evidence, &act).is_ok());
    let proxy = guard_use(&evidence, &request(Meaning::Scheduled, Meaning::FlowEstimate)).unwrap();
    assert_eq!(proxy.ceiling(), Ceiling::Uncalibrated);
    assert_eq!(proxy.proxy(), Some(&Proxy { of: Meaning::Measured, by: Meaning::Scheduled }));
    let mut balance = request(Meaning::Measured, Meaning::Measured);
    balance.requirement = UseRequirement::MeasurementBalance;
    assert!(guard_use(&evidence, &balance).is_ok());
    assert!(guard_use(&reported(), &balance).is_err());
}

#[test]
fn refund_heating_value_intraday_and_regulatory_basis_require_explicit_support() {
    let evidence = measured();
    let mut refund = request(Meaning::CollectedSubjectToRefund, Meaning::EarnedRevenue);
    assert_eq!(refusal(guard_use(&evidence, &refund).unwrap_err()).rule, "NL-18");
    refund.refund_exposure = Some(ClaimId::parse("clm_refund").unwrap());
    assert_eq!(guard_use(&evidence, &refund).unwrap().refund_exposure(), refund.refund_exposure.as_ref());
    let mut conversion = request(Meaning::GasVolume, Meaning::Energy);
    assert_eq!(refusal(guard_use(&evidence, &conversion).unwrap_err()).code, RefusalCode::HeatingValueOrEosMismatch);
    conversion.heating_value = Some(HeatingValueEvidence {
        claim: ClaimId::parse("clm_heat").unwrap(), volume_basis: BasisId::parse("BASE-a").unwrap(),
        heating_volume_basis: BasisId::parse("BASE-b").unwrap(),
    });
    assert_eq!(refusal(guard_use(&evidence, &conversion).unwrap_err()).code, RefusalCode::BasisMismatch);
    conversion.heating_value.as_mut().unwrap().heating_volume_basis = BasisId::parse("BASE-a").unwrap();
    assert!(guard_use(&evidence, &conversion).is_ok());
    let mut intraday = request(Meaning::Other, Meaning::Other);
    intraday.target_resolution = TemporalResolution::Intraday;
    assert_eq!(guard_use(&evidence, &intraday).unwrap().ceiling(), Ceiling::Uncalibrated);
    intraday.minimum_ceiling = Ceiling::Reported;
    assert_eq!(refusal(guard_use(&evidence, &intraday).unwrap_err()).code, RefusalCode::IntradayCap);
    let mut regulatory = request(Meaning::Other, Meaning::Other);
    regulatory.supplied_basis = PropositionBasis::BestEstimate;
    regulatory.required_basis = PropositionBasis::Regulatory { rule: scope("rule.a"), edition: scope("edition.2025") };
    assert_eq!(refusal(guard_use(&evidence, &regulatory).unwrap_err()).code, RefusalCode::BasisSubstitution);
    regulatory.supplied_basis = regulatory.required_basis.clone();
    assert!(guard_use(&evidence, &regulatory).is_ok());
    let forecast = Evidence::source(SourceEvidence::ModelledCalibrated {
        calibration: CalibrationId::parse("calib_forecast").unwrap(), record: digest("forecast score"), domain: scope("fixture"),
    }, Purpose::Prediction, scope("fixture"));
    for target in [Meaning::InterventionOutcome, Meaning::PolicyValue, Meaning::IndividualCounterfactual] {
        assert_eq!(refusal(guard_use(&forecast, &request(Meaning::Prediction, target)).unwrap_err()).rule, "NL-23");
    }
}

#[test]
fn refusal_is_absorbing_and_explicit_fallback_keeps_own_evidence() {
    let original = Refusal { code: RefusalCode::NoClaimInDomain, rule: "NL-6", reason: "no admissible source".into() };
    assert_eq!(require_inputs(vec![Ok(12), Err(original.clone()), Ok(99)]), Err(original.clone()));
    let transform = qualified("transform.additive_union");
    let fallback = FallbackDeclaration::new(original.code, &transform);
    let coverage = Coverage::complete(domain("meter", 0, 86_400)).unwrap();
    let input = NumericClaim::from_admitted(
        member(source(SourceEvidence::Assumed), coverage.clone()), ScalarSemantics::IntervalTotal,
        vec![(SupportCell::new(scope("meter"), interval(0, 86_400)), rat(42, 1))],
        ClaimId::parse("clm_fallback").unwrap(), metadata(),
    ).unwrap();
    let output = NumericClaim::additive_union(&[&input], &transform, RES).unwrap();
    let applied = apply_fallback(original.clone(), &fallback, &transform, output.clone()).unwrap();
    let Rendered::Value { value, ceiling, .. } = render_fallback_total(
        Some(&applied), &request(Meaning::Other, Meaning::Other), TotalScope::Complete,
    ).unwrap() else { panic!("the executed fallback must render with its own evidence") };
    assert_eq!(value.original_refusal(), &original);
    assert_eq!(value.value().value(), rat(42, 1));
    assert_eq!(ceiling, Ceiling::Assumed);
    assert_eq!(value.value().metadata().admission().ceiling(), Ceiling::Assumed);
    assert_eq!(value.value().metadata().coverage(), &coverage);
    assert!(value.value().metadata().transforms().iter().any(|receipt|
        receipt.id() == transform.contract().id() && receipt.qualification() == transform.witness()));
    let wrong = Refusal { code: RefusalCode::Stale, ..original.clone() };
    assert!(apply_fallback(wrong, &fallback, &transform, output.clone()).is_err());

    let registry = registry();
    let id = TransformId::parse("transform.additive_union").unwrap();
    let mut another_receipt = witness(&registry, &id);
    another_receipt.receipt = digest("different fallback qualification");
    let another = registry.qualify(&id, &another_receipt, &cut(10)).unwrap();
    let unrelated = NumericClaim::additive_union(&[&input], &another, RES).unwrap();
    assert!(apply_fallback(original.clone(), &fallback, &transform, unrelated).is_err());
    let different_transform = qualified("transform.spatial_aggregate");
    let other_output = NumericClaim::spatial_aggregate(&[&output], &different_transform, RES).unwrap();
    assert!(apply_fallback(original, &fallback, &transform, other_output).is_err());
}

#[test]
fn source_validity_cannot_be_extended_after_state_evaluation() {
    let evidence = reported();
    let result = ClaimInput::new(ClaimInputParts {
        evidence: evidence.clone(), state: state(&evidence),
        coverage: Coverage::complete(domain("meter", 0, 86_400)).unwrap(),
        validity: interval(-100_000, 50_000_000), dimension: energy_dimension(), role: InputRole::Series,
        world: WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: RES,
    });
    assert_eq!(refusal(result.unwrap_err()).code, RefusalCode::Laundering);
}

#[test]
fn deterministic_hundred_thousand_node_dags_preserve_ancestor_ceiling() {
    let leaves = [measured(), reported(), source(SourceEvidence::ModelledUncalibrated),
        source(SourceEvidence::Transferred { area: scope("outside") }), source(SourceEvidence::Assumed),
        source(SourceEvidence::Assertion)];
    let source_ceilings: Vec<_> = leaves.iter().map(Evidence::ceiling).collect();
    let base: Vec<_> = leaves.into_iter().map(|e| member(e, Coverage::complete(domain("meter", 0, 86_400)).unwrap())).collect();
    let mut nodes: Vec<_> = base.iter().enumerate().map(|(i, input)| (input.clone(), 1_u8 << i)).collect();
    let transform = qualified("transform.additive_union");
    let mut seed = 0x9e37_79b9_u64;
    for index in 0..100_000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let left_index = usize::try_from(seed % 6).unwrap();
        let (right, mask) = if index % 4 == 0 {
            let selected = usize::try_from((seed >> 8) % 6).unwrap();
            (&base[selected], 1_u8 << selected)
        } else {
            let selected = usize::try_from((seed >> 8) % u64::try_from(nodes.len()).unwrap()).unwrap();
            (&nodes[selected].0, nodes[selected].1)
        };
        let all_ancestors = mask | (1_u8 << left_index);
        let expected = source_ceilings.iter().enumerate().filter(|(i, _)| all_ancestors & (1 << i) != 0)
            .map(|(_, ceiling)| *ceiling).min().unwrap();
        let output = compose(&[&base[left_index], right], &transform, MappingRequest::Natural, RES).unwrap();
        assert_eq!(output.evidence().ceiling(), expected, "node {index}");
        if all_ancestors & (1 << 5) != 0 { assert_eq!(output.state().knowledge(), Knowledge::Unknown); }
        if index % 257 == 0 {
            let reversed = compose(&[right, &base[left_index]], &transform, MappingRequest::Natural, RES).unwrap();
            assert_eq!(output, reversed);
            assert_eq!(output.evidence().attest(digest("authority")).evidence().ceiling(), expected);
        }
        let node = (output.into_input(InputRole::Series), all_ancestors);
        if nodes.len() < 64 { nodes.push(node); } else { nodes[usize::try_from(index % 64).unwrap()] = node; }
    }
}

#[test]
fn missing_numeric_payload_does_not_turn_known_blocking_states_into_absence() {
    let evidence = reported();
    let mut not_collected = facts();
    not_collected.observation = Observation::NotObservable(NotObservableReason::NotCollected);
    let mut expired = facts();
    expired.review_by = Some(time(0));
    let mut unknown = facts();
    unknown.assessment = EvidenceAssessment::NoAdmissibleEvidence;
    let mut conflicted = facts();
    let tolerance = AbsoluteTolerance::from_registry(scope("TOL-RENDER"), rat(0, 1), digest("render tolerance")).unwrap();
    conflicted.comparisons.push(Disagreement::compare(
        ClaimId::parse("clm_left").unwrap(), rat(1, 1),
        ClaimId::parse("clm_right").unwrap(), rat(2, 1), &tolerance,
    ).unwrap());
    let states = [
        ClaimState::evaluate(&evidence, &not_collected, &cut(10), ViewDecision::Visible),
        ClaimState::evaluate(&evidence, &expired, &cut(10), ViewDecision::Visible),
        ClaimState::evaluate(&evidence, &unknown, &cut(10), ViewDecision::Visible),
        ClaimState::evaluate(&evidence, &conflicted, &cut(10), ViewDecision::Visible),
        ClaimState::evaluate(&evidence, &facts(), &cut(10), ViewDecision::Redacted { lane: scope("lane.private") }),
    ];
    for state in &states {
        let expected = Rendered::<i32>::State { blocking: state.blocking_axis().unwrap() };
        assert_eq!(render(None, Some(state), metadata()), expected);
        assert_eq!(render(Some(0), Some(state), metadata()), expected);
    }
    assert_eq!(
        render::<i32>(None, Some(&state(&evidence)), metadata()),
        Rendered::State { blocking: BlockingAxis::Knowledge(Knowledge::Unknown) },
    );
    let hidden = ClaimState::evaluate(&evidence, &facts(), &cut(10), ViewDecision::HideExistence);
    assert_eq!(render::<i32>(None, Some(&hidden), metadata()), Rendered::NotFound);
    assert_eq!(render::<i32>(None, None, metadata()), Rendered::NotFound);
}

#[test]
fn hidden_state_diagnostics_do_not_disclose_the_bound_source_record() {
    let evidence = Evidence::source(SourceEvidence::Reported {
        filing: FilingFactId::parse("ff_hidden_canary").unwrap(),
        source: digest("hidden source"), reporting_basis: scope("fixture"),
    }, Purpose::AsFiled, scope("fixture"));
    let hidden = ClaimState::evaluate(&evidence, &facts(), &cut(10), ViewDecision::HideExistence);
    let redacted = ClaimState::evaluate(&evidence, &facts(), &cut(10),
        ViewDecision::Redacted { lane: scope("lane.hidden-canary") });
    for state in [hidden, redacted] {
        let diagnostic = format!("{state:?}");
        assert!(!diagnostic.contains("ff_hidden_canary"));
        assert!(!diagnostic.contains("lane.hidden-canary"));
        assert!(!diagnostic.contains("binding"));
    }
}

#[test]
fn screen_only_measurements_cannot_enter_qualified_balance_identities() {
    for disposition in [GateDisposition::Pending, GateDisposition::Failed] {
        let restricted = measured().restricted(QualificationRestriction {
            gate: "GATE-MEASUREMENT-FIXTURE".into(), disposition, purpose: Purpose::AsFiled,
        }).unwrap();
        let mut balance = request(Meaning::Measured, Meaning::Measured);
        balance.requirement = UseRequirement::MeasurementBalance;
        assert_eq!(refusal(guard_use(&restricted, &balance).unwrap_err()).rule, "NL-22");
        let display = request(Meaning::Measured, Meaning::Measured);
        assert!(guard_use(&restricted, &display).is_ok());
        let Rendered::Value { qualification_restrictions, .. } =
            render(Some(7), Some(&state(&restricted)), metadata()) else { panic!("screen display must retain its warning") };
        assert_eq!(qualification_restrictions.len(), 1);
    }
    let mut balance = request(Meaning::Measured, Meaning::Measured);
    balance.requirement = UseRequirement::MeasurementBalance;
    assert!(guard_use(&measured(), &balance).is_ok());
}

#[test]
fn lowering_the_requested_ceiling_cannot_admit_an_assertion() {
    let assertion = source(SourceEvidence::Assertion);
    assert!(assertion.require_ceiling(Ceiling::Assertion).is_err());
    for requirement in [UseRequirement::DisplayOrCompute, UseRequirement::QualifiedConclusion] {
        let mut use_request = request(Meaning::Other, Meaning::Other);
        use_request.minimum_ceiling = Ceiling::Assertion;
        use_request.requirement = requirement;
        assert_eq!(refusal(guard_use(&assertion, &use_request).unwrap_err()).rule, "NL-1");
    }
    let attested = assertion.attest(digest("signature does not admit source evidence"));
    assert!(attested.evidence().require_ceiling(Ceiling::Assertion).is_err());
}

#[test]
fn a_posterior_or_proxy_cannot_be_relabelled_as_a_measurement() {
    for from in [Meaning::FlowPosterior, Meaning::FlowEstimate] {
        assert_eq!(refusal(guard_use(&measured(), &request(from, Meaning::Measured)).unwrap_err()).rule, "NL-9");
    }
}

#[test]
fn re_scoping_or_deriving_a_forecast_cannot_erase_its_predictive_origin() {
    let calibration_source = SourceEvidence::ModelledCalibrated {
        calibration: CalibrationId::parse("calib_prediction").unwrap(),
        record: digest("prediction qualification"), domain: scope("fixture"),
    };
    let causal_targets = [
        Meaning::InterventionOutcome, Meaning::PolicyValue, Meaning::IndividualCounterfactual,
    ];
    for purpose in [Purpose::AsFiled, Purpose::Physical, Purpose::Prediction, Purpose::InterventionOutcome] {
        let evidence = Evidence::source(calibration_source.clone(), purpose, scope("fixture"));
        for target in causal_targets {
            assert_eq!(
                refusal(guard_use(&evidence, &request(Meaning::Other, target)).unwrap_err()).rule,
                "NL-23",
            );
        }
    }
    // Re-scoping removes the calibration ceiling, but must not erase the
    // provenance before an operation changes the class marker to Derived.
    let rescoped = Evidence::source(calibration_source, Purpose::AsFiled, scope("fixture"));
    assert_eq!(rescoped.ceiling(), Ceiling::Uncalibrated);
    let input = member(rescoped, Coverage::complete(domain("meter", 0, 86_400)).unwrap());
    let output = compose(&[&input], &qualified("transform.additive_union"), MappingRequest::Natural, RES).unwrap();
    assert!(matches!(output.evidence().class(), EvidenceClass::Derived { .. }));
    let descendant = output.into_input(InputRole::Series);
    let second = compose(&[&descendant], &qualified("transform.additive_union"), MappingRequest::Natural, RES).unwrap();
    for target in causal_targets {
        assert_eq!(
            refusal(guard_use(second.evidence(), &request(Meaning::Other, target)).unwrap_err()).rule,
            "NL-23",
        );
    }
}

