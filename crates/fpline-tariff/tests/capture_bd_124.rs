//! Specification arithmetic and real LegalHistory handoff, not official-source
//! captures or independent KA-TRF-03 qualification.
mod movement_common;

use std::collections::BTreeSet;
use fpline_claim::{LegalFactId, LegalKind, LegalPayload, LegalStatus, Issuer, RightsManifest, ScopeId, SourceSha256};
use fpline_core::{Digest, WorldId};
use fpline_formats::json::{self, Value};
use fpline_money::{Ccy, Rational};
use fpline_tariff::capture::*;
use fpline_time::{Instant, TimeInterval};

fn r(value: i128) -> Rational { Rational::from_integer(value) }
fn fraction(n: i128, d: u128) -> Rational { Rational::new(n, d).unwrap() }
fn at(value: i64) -> Instant { Instant::from_unix_seconds(value) }
fn digest(byte: u8) -> Digest { Digest::from_bytes([byte; 32]) }
fn scope(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
fn context() -> CaptureContext {
    CaptureContext {
        world: WorldId::parse("shp.capturetest").unwrap(), scope: scope("C000118.fuel"),
        at: at(100), decision_at: at(150), input_anchor: digest(1), input_digest: digest(2),
    }
}
fn clause() -> ClauseEvidence {
    ClauseEvidence {
        fact: LegalFactId::parse(&format!("lf_{}", digest(3))).unwrap(),
        locator: "tariff/item-17/fuel".into(),
        source: SourceSha256::parse_hex(&digest(4).to_hex()).unwrap(), witness: digest(5),
        world: context().world, scope: context().scope,
        effective: TimeInterval::new(at(0), at(200)).unwrap(), known_at: at(120),
        status: LegalStatus::Final { judicial_review_pending: false }, refund_conditions: BTreeSet::new(),
    }
}
fn request(total: i128, unit: CaptureUnit, terms: CaptureTerms) -> CaptureRequest {
    CaptureRequest { term: scope("fuel.C000118.2025"), context: context(), total: r(total), unit, terms }
}
fn fixed(retained: i128, fuel: i128, lauf: i128) -> CaptureRequest {
    request(retained - fuel - lauf, CaptureUnit::Dth, CaptureTerms::FixedRetention {
        clause: clause(), retained_dth: r(retained), fuel_dth: r(fuel), lauf_dth: r(lauf),
    })
}
fn conserved(value: &CaptureAttribution) {
    let v = value.view();
    assert_eq!(v.owner.checked_add(v.holder).unwrap().checked_add(v.system).unwrap(), v.total);
    assert!(value.verify_identity());
    assert_eq!(fpline_core::hash::hash(value.canonical_bytes()), value.digest());
}
fn formula_request(alpha: Rational) -> CaptureRequest {
    let mut context = context();
    context.world = WorldId::parse("sim.capturetest.1234abcd").unwrap();
    let mut clause = clause(); clause.world = context.world.clone();
    let formula = BasisFormula { alpha, threshold: fraction(1, 10), cap: r(700_000) };
    let authorization = FormulaAuthorization {
        proposition: "lpr_fixture-negotiated-basis".into(), clause: clause.fact,
        world: context.world.clone(), scope: context.scope.clone(), effective: clause.effective,
        known_at: at(120), witness: digest(6), formula_digest: formula.digest().unwrap(),
        qualification: FormulaQualification::LabelledFixture,
    };
    let draw = MarketDraw {
        identity: digest(7), world: context.world.clone(), scope: context.scope.clone(),
        at: context.at, input_anchor: context.input_anchor, currency: Ccy::Usd,
        basis: fraction(3, 2), quantity: r(500_000), total_surplus: r(1_450_000),
        holder_rent: r(700_000), recourse_bound: r(700_000),
    };
    CaptureRequest { term: scope("basis-rent"), context, total: r(1_450_000), unit: CaptureUnit::Money(Ccy::Usd),
        terms: CaptureTerms::ContractFormula { clause, authorization, formula, draw, contract_end: at(190) } }
}

#[test]
fn fixed_retention_owner_keeps_difference_and_signed_deficits() {
    for (retained, fuel, lauf, expected) in [(250, 200, 10, 40), (80, 100, 5, -25), (0, 0, 0, 0)] {
        let result = attribute(fixed(retained, fuel, lauf)).unwrap();
        assert_eq!(result.view().class, Some(CaptureClass::FixedRetention));
        assert_eq!(result.view().owner, r(expected));
        assert_eq!(result.view().holder, r(0));
        assert_eq!(result.view().holding, HoldingPeriod::UntilNextRateCase);
        conserved(&result);
    }
}

#[test]
fn signed_reported_lauf_remains_a_measurement_dominated_screen() {
    let result = attribute(fixed(100, 100, -5)).unwrap();
    assert_eq!(result.view().owner, r(5));
    assert!(result.view().measurement_dominated);
    assert_eq!(result.to_json().get("physical_savings_attribution"), Some(&Value::Bool(false)));
    assert_eq!(result.to_json().get("claim_level"), Some(&Value::string("screen-only")));
    conserved(&result);
}

#[test]
fn fixed_retention_rejects_unrelated_total_energy_and_missing_clause_effectivity() {
    let mut input = fixed(250, 200, 10); input.total = r(41);
    assert_eq!(attribute(input).unwrap_err(), CaptureError::SupportMismatch);
    let mut input = fixed(250, 200, 10); input.unit = CaptureUnit::Money(Ccy::Usd);
    assert_eq!(attribute(input).unwrap_err(), CaptureError::UnitMismatch);
    let mut input = fixed(250, 200, 10);
    if let CaptureTerms::FixedRetention { clause, .. } = &mut input.terms { clause.status = LegalStatus::Filed; }
    assert_eq!(attribute(input).unwrap_err().refusal_code(), Some(222));
}

#[test]
fn tracker_principal_zero_including_negative_true_up() {
    // KA-TRF-02: 10 opening credit + 90 recovered - 100 actual = zero.
    let balance = r(10).checked_add(r(90)).unwrap().checked_sub(r(100)).unwrap();
    assert_eq!(balance, r(0));
    for principal in [10, 0, -15] {
        let result = attribute(request(principal, CaptureUnit::Dth, CaptureTerms::Tracker {
            clause: clause(), timing_interest: r(0), settlement_at: at(180),
        })).unwrap();
        assert_eq!(result.view().owner, r(0));
        assert_eq!(result.view().holder, r(principal));
        assert_eq!(result.view().timing_interest, r(0));
        conserved(&result);
    }
}

#[test]
fn tracker_timing_is_a_separate_signed_conserving_transfer() {
    for interest in [-12, 0, 12] {
        let result = attribute(request(1_000, CaptureUnit::Money(Ccy::Cad), CaptureTerms::Tracker {
            clause: clause(), timing_interest: r(interest), settlement_at: at(180),
        })).unwrap();
        assert_eq!(result.view().owner, r(0));
        assert_eq!(result.view().holder, r(1_000));
        assert_eq!(result.view().timing_interest, r(interest));
        let json = result.to_json();
        let transfer = json.get("timing_interest").unwrap();
        assert_eq!(transfer.get("holder").unwrap().get("numerator"), Some(&Value::string((-interest).to_string())));
        conserved(&result);
    }
    let input = request(1, CaptureUnit::Dth, CaptureTerms::Tracker {
        clause: clause(), timing_interest: r(1), settlement_at: at(180),
    });
    assert_eq!(attribute(input).unwrap_err(), CaptureError::UnitMismatch);
}

#[test]
fn cos_embedded_saving_retains_reset_time_and_no_automatic_discount() {
    let total = r(60_400_000).checked_mul(fraction(1, 10)).unwrap();
    let mut input = request(0, CaptureUnit::Money(Ccy::Usd), CaptureTerms::CosEmbedded {
        clause: clause(), reset_at: at(180),
    }); input.total = total;
    let result = attribute(input).unwrap();
    assert_eq!(result.view().owner, r(6_040_000));
    assert_eq!(result.view().holding, HoldingPeriod::UntilReset { at: at(180) });
    assert_eq!(result.to_json().get("valuation"), Some(&Value::string("undiscounted_no_objective_booking")));
    conserved(&result);
}

#[test]
fn fixed_price_contract_pass_through_and_unattributed_have_distinct_columns() {
    for total in [-7, 0, 11] {
        let fixed = attribute(request(total, CaptureUnit::Money(Ccy::Usd), CaptureTerms::ContractFixed {
            clause: clause(), contract_end: at(180),
        })).unwrap();
        let pass = attribute(request(total, CaptureUnit::Money(Ccy::Usd), CaptureTerms::PassThrough { clause: clause() })).unwrap();
        let unknown = attribute(request(total, CaptureUnit::Money(Ccy::Usd), CaptureTerms::Unattributed {
            reason: scope("unknown-mechanism"),
        })).unwrap();
        assert_eq!(fixed.view().owner, r(total));
        assert_eq!(pass.view().owner, r(0)); assert_eq!(pass.view().holder, r(total));
        assert_eq!(unknown.view().owner, r(0)); assert_eq!(unknown.view().holder, r(0));
        assert_eq!(unknown.view().system, r(total));
        assert_eq!(unknown.require_owner_value().unwrap_err().refusal_code(), Some(286));
        for result in [&fixed, &pass, &unknown] { conserved(result); }
    }
}

#[test]
fn two_node_am50_same_draw_alpha_sweep_matches_hand_computation() {
    let requests = vec![formula_request(r(0)), formula_request(fraction(1, 2)), formula_request(r(1))];
    let results = attribute_same_draw(requests.clone()).unwrap();
    for (result, owner) in results.iter().zip([0, 350_000, 700_000]) {
        assert_eq!(result.view().owner, r(owner));
        assert_eq!(result.view().holder, r(1_450_000 - owner));
        assert_eq!(result.view().total, r(1_450_000));
        assert!(result.view().labelled_fixture);
        conserved(result);
    }
    let mut reversed = requests; reversed.reverse();
    let mut reversed_results = attribute_same_draw(reversed).unwrap(); reversed_results.reverse();
    assert_eq!(results, reversed_results);
}

#[test]
fn formula_changes_payoff_each_draw_and_applies_cap_and_recourse_bound() {
    let mut input = formula_request(fraction(1, 2));
    if let CaptureTerms::ContractFormula { draw, .. } = &mut input.terms { draw.basis = fraction(9, 10); }
    assert_eq!(attribute(input).unwrap().view().owner, r(200_000));
    let mut input = formula_request(r(1));
    if let CaptureTerms::ContractFormula { formula, authorization, .. } = &mut input.terms {
        formula.cap = r(100_000); authorization.formula_digest = formula.digest().unwrap();
    }
    assert_eq!(attribute(input).unwrap().view().owner, r(100_000));
    let mut input = formula_request(fraction(1, 2));
    if let CaptureTerms::ContractFormula { draw, .. } = &mut input.terms { draw.recourse_bound = r(349_999); }
    assert_eq!(attribute(input).unwrap_err(), CaptureError::RecourseAlternativeExceeded);
    let mut input = formula_request(r(1));
    if let CaptureTerms::ContractFormula { draw, .. } = &mut input.terms { draw.basis = fraction(-1, 2); }
    assert_eq!(attribute(input).unwrap().view().owner, r(0));
}

#[test]
fn same_draw_id_cannot_hide_price_or_population_changes() {
    for mutate in 0..4 {
        let first = formula_request(r(0)); let mut second = formula_request(r(1));
        if let CaptureTerms::ContractFormula { draw, .. } = &mut second.terms {
            match mutate {
                0 => draw.identity = digest(8), 1 => draw.basis = r(2),
                2 => draw.quantity = r(400_000), _ => draw.recourse_bound = r(600_000),
            }
        }
        assert_eq!(attribute_same_draw(vec![first, second]).unwrap_err(), CaptureError::SupportMismatch);
    }
}

#[test]
fn formula_requires_date_scope_clause_and_exact_expression_authorization() {
    for mutate in 0..7 {
        let mut input = formula_request(r(1));
        if let CaptureTerms::ContractFormula { authorization, .. } = &mut input.terms {
            match mutate {
                0 => authorization.proposition.clear(),
                1 => authorization.formula_digest = digest(9),
                2 => authorization.clause = LegalFactId::parse(&format!("lf_{}", digest(9))).unwrap(),
                3 => authorization.scope = scope("other-scope"),
                4 => authorization.known_at = at(151),
                5 => authorization.effective = TimeInterval::new(at(101), at(200)).unwrap(),
                _ => authorization.witness = digest(0),
            }
        }
        assert_eq!(attribute(input).unwrap_err().refusal_code(), Some(704));
    }
}

#[test]
fn formula_requires_canonical_legal_proposition_identity() {
    let mut invalid: Vec<String> = ["lpr_", "lpr_..", "lpr_-bad", "lpr_bad-",
        "lpr_bad.clause", "lpr_bad clause", "lf_valid-other-family"]
        .into_iter().map(str::to_owned).collect();
    invalid.push(format!("lpr_{}", "a".repeat(4096)));
    for proposition in invalid {
        let mut input = formula_request(r(1));
        if let CaptureTerms::ContractFormula { authorization, .. } = &mut input.terms {
            authorization.proposition = proposition.clone();
        }
        assert_eq!(attribute(input).unwrap_err(), CaptureError::NegotiatedFormulaUnauthorized,
            "noncanonical legal proposition was accepted: {proposition}");
    }
}

#[test]
fn unqualified_or_fixture_only_formula_cannot_be_used_in_real_world() {
    let mut input = formula_request(r(1));
    if let CaptureTerms::ContractFormula { authorization, .. } = &mut input.terms {
        authorization.qualification = FormulaQualification::Unqualified;
    }
    assert_eq!(attribute(input).unwrap_err(), CaptureError::FormulaUnqualified);
    let mut input = formula_request(r(1));
    input.context.world = context().world;
    if let CaptureTerms::ContractFormula { clause, authorization, draw, .. } = &mut input.terms {
        clause.world = input.context.world.clone(); authorization.world = input.context.world.clone();
        draw.world = input.context.world.clone();
    }
    assert_eq!(attribute(input.clone()).unwrap_err(), CaptureError::FormulaUnqualified);
    if let CaptureTerms::ContractFormula { authorization, .. } = &mut input.terms {
        authorization.qualification = FormulaQualification::Qualified { gate_receipt: digest(10) };
    }
    assert!(!attribute(input).unwrap().view().labelled_fixture);
}

#[test]
fn source_clocks_status_scope_and_holding_periods_fail_closed() {
    for status in [LegalStatus::Filed, LegalStatus::Suspended, LegalStatus::Rejected,
        LegalStatus::Withdrawn, LegalStatus::Superseded, LegalStatus::Expired,
        LegalStatus::VacatedOrRemanded { vacatur: true }] {
        let mut input = fixed(100, 90, 1);
        if let CaptureTerms::FixedRetention { clause, .. } = &mut input.terms { clause.status = status; }
        assert_eq!(attribute(input).unwrap_err().refusal_code(), Some(222));
    }
    let mut input = fixed(100, 90, 1); input.context.at = at(200);
    assert_eq!(attribute(input).unwrap_err().refusal_code(), Some(222));
    let mut input = fixed(100, 90, 1); input.context.decision_at = at(119);
    assert_eq!(attribute(input).unwrap_err().refusal_code(), Some(208));
    let mut input = fixed(100, 90, 1); input.context.scope = scope("different-scope");
    assert_eq!(attribute(input).unwrap_err().refusal_code(), Some(103));
    let input = request(1, CaptureUnit::Money(Ccy::Usd), CaptureTerms::ContractFixed {
        clause: clause(), contract_end: at(100),
    });
    assert_eq!(attribute(input).unwrap_err().refusal_code(), Some(222));
    // A retrospective transaction can use evidence learned after its effective
    // date when that evidence is already available at the distinct decision cut.
    assert!(attribute(fixed(100, 90, 1)).is_ok());
}

#[test]
fn operative_refund_condition_and_remand_remain_explicitly_conditional() {
    for status in [LegalStatus::EffectiveSubjectToRefund,
        LegalStatus::Final { judicial_review_pending: true },
        LegalStatus::VacatedOrRemanded { vacatur: false }] {
        let mut input = fixed(100, 90, 1);
        if let CaptureTerms::FixedRetention { clause, .. } = &mut input.terms {
            clause.status = status; clause.refund_conditions.insert(scope("refund-case-1"));
        }
        let result = attribute(input).unwrap();
        assert!(result.view().conditional_legal_status);
        assert!(result.view().clause.as_ref().unwrap().refund_conditions.contains(&scope("refund-case-1")));
        let Value::Object(flags) = result.to_json().get("flags").unwrap().clone() else { panic!("flags object"); };
        assert_eq!(flags.len(), 10);
        assert!(flags.iter().all(|(_, value)| *value == Value::Bool(false)));
    }
}

#[test]
fn source_terms_and_predecessors_are_material_to_immutable_identity() {
    let original = attribute(fixed(100, 90, 1)).unwrap();
    let bytes = original.canonical_bytes().to_vec(); let id = original.id();
    assert_eq!(original, attribute(fixed(100, 90, 1)).unwrap());
    let mut next_input = fixed(100, 91, 1); next_input.context.input_digest = digest(12);
    next_input.context.decision_at = at(160);
    let replacement = CaptureAttribution::supersede(&original, next_input).unwrap();
    assert_eq!(replacement.supersedes(), Some(original.digest()));
    assert_ne!(replacement.id(), id); assert_eq!(original.canonical_bytes(), bytes);
    assert_eq!(replacement.require_identity(&id).unwrap_err().refusal_code(), Some(108));
    assert_eq!(CaptureAttribution::supersede(&original, fixed(100, 90, 1)).unwrap_err().refusal_code(), Some(108));
    let mut different_witness = fixed(100, 90, 1);
    if let CaptureTerms::FixedRetention { clause, .. } = &mut different_witness.terms { clause.witness = digest(13); }
    assert_ne!(attribute(different_witness).unwrap().id(), id);
}

#[test]
fn pure_computation_preserves_fractional_and_extreme_signed_exact_values() {
    let mut input = request(0, CaptureUnit::Money(Ccy::Usd), CaptureTerms::PassThrough { clause: clause() });
    input.total = fraction(-1, 3);
    let result = attribute(input).unwrap(); assert_eq!(result.view().holder, fraction(-1, 3)); conserved(&result);
    let mut input = fixed(0, 0, 0);
    if let CaptureTerms::FixedRetention { fuel_dth, lauf_dth, .. } = &mut input.terms {
        *fuel_dth = r(i128::MAX); *lauf_dth = r(1);
    }
    assert_eq!(attribute(input).unwrap_err(), CaptureError::ArithmeticOverflow);
    let input = request(1, CaptureUnit::Money(Ccy::Usd), CaptureTerms::Tracker {
        clause: clause(), timing_interest: r(i128::MIN), settlement_at: at(180),
    });
    assert_eq!(attribute(input).unwrap_err(), CaptureError::ArithmeticOverflow);
}

#[test]
fn class_conservation_and_order_stability_hold_over_seeded_signed_values() {
    // Fixed deterministic generator; no random dependency or wall clock.
    let mut seed = 0x7a9b_1234_u64;
    for _ in 0..4096 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let total = i128::from(seed % 2_000_001) - 1_000_000;
        let terms = match seed % 4 {
            0 => CaptureTerms::ContractFixed { clause: clause(), contract_end: at(180) },
            1 => CaptureTerms::CosEmbedded { clause: clause(), reset_at: at(180) },
            2 => CaptureTerms::Tracker { clause: clause(), timing_interest: r(0), settlement_at: at(180) },
            _ => CaptureTerms::PassThrough { clause: clause() },
        };
        let input = request(total, CaptureUnit::Money(Ccy::Usd), terms);
        let result = attribute(input.clone()).unwrap(); conserved(&result);
        assert_eq!(result, attribute(input).unwrap());
    }
}

#[test]
fn preferred_handoff_retains_real_legal_history_selection_and_source() {
    use movement_common as mc;
    let reader = mc::reader(true, &[]);
    let selection = mc::legal_selection("capture-clause", (LegalKind::ContractTerm, Issuer::Ferc),
        LegalPayload::clause("Synthetic capture clause".into(), mc::source()).unwrap(),
        (mc::period(), mc::period()), LegalStatus::Final { judicial_review_pending: false },
        RightsManifest::default(), &reader);
    let view = selection.segments()[0].view();
    let evidence = ClauseEvidence::from_selected(view, scope("capture-scope")).unwrap();
    assert_eq!(evidence.fact, view.id()); assert_eq!(evidence.source, mc::source());
    assert_eq!(evidence.locator, "Synthetic capture clause");
    assert_eq!(evidence.witness, view.status_witness().unwrap().receipt);
    assert_eq!(evidence.known_at, mc::cut().at());
    let input = CaptureRequest {
        term: scope("same-selected-clause"),
        context: CaptureContext { world: mc::world(), scope: evidence.scope.clone(), at: mc::period().start(),
            decision_at: mc::cut().at(), input_anchor: digest(1), input_digest: digest(2) },
        total: r(10), unit: CaptureUnit::Money(Ccy::Usd),
        terms: CaptureTerms::PassThrough { clause: evidence },
    };
    assert_eq!(attribute(input).unwrap().view().holder, r(10));
}

#[test]
fn canonical_fixed_retention_body_matches_independent_specification_golden() {
    let result = attribute(fixed(250, 200, 10)).unwrap();
    let golden = include_str!("fixtures/capture/fixed_retention.json").trim_end();
    assert_eq!(result.canonical_bytes(), golden.as_bytes());
    assert_eq!(json::parse(result.canonical_bytes()).unwrap().get("owner").unwrap().get("numerator"),
        Some(&Value::string("40")));
}
