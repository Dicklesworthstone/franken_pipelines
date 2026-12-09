//! Source-bound PCT regressions using real immutable FilingHistory and
//! LegalHistory selections. Synthetic admissions are not official filing oracles.
#[path = "../../fpline-cos/tests/common/mod.rs"]
mod filing_fixture;
#[path = "pct_source/cuts.rs"]
mod cuts;

use filing_fixture as ff;
use fpline_claim::rate_basis::*;
use fpline_claim::*;
use fpline_cos::{Page700Binding, Page700Line};
use fpline_money::{Ccy, Money, Price};
use fpline_regscreen::pct::{PctDisposition, PctRole, PctUndecidableReason};
use fpline_regscreen::pct_source::*;
use fpline_time::{
    AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval,
    TimeSource,
};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, Digest, KindAndBasis, LiqBasis, Rational, RuntimeId,
    Source, Unit, hash,
};
use std::collections::{BTreeMap, BTreeSet};

fn scope(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}
fn at(year: i32, month: u8, day: u8) -> Instant {
    Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap()
}
fn span(year: i32) -> TimeInterval {
    TimeInterval::new(at(year, 7, 1), at(year + 1, 7, 1)).unwrap()
}
fn barrel() -> BasisRow {
    BasisRow::new(
        BasisId::parse("BASE-PCT-BBL-GSV60").unwrap(),
        Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Gsv60F),
        Source::new("fixture:pct-barrel", hash(b"fixture:pct-barrel")).unwrap(),
    )
    .unwrap()
}
fn price(mantissa: i128, scale: u8) -> Price {
    Price::new(
        Ccy::Usd,
        mantissa,
        scale,
        KindAndBasis {
            kind: "liq_volume",
            basis: barrel().id().clone(),
        },
    )
    .unwrap()
}
fn movement(interval: TimeInterval) -> RateBasisMovement {
    RateBasisMovement {
        carrier: "C000001".into(),
        origin: "synthetic-origin".into(),
        destination: "synthetic-destination".into(),
        service_or_tariff_item: RateBasisService::TariffItem("Item 12".into()),
        customer_scope: RateBasisCustomerScope::AllCustomers("ordinary service".into()),
        effective: RateBasisInterval::new(
            interval.start().unix_seconds(),
            interval.end().unix_seconds(),
        )
        .unwrap(),
    }
}
fn declared_right() -> SourceRights {
    SourceRights {
        source: Digest::from_bytes(*ff::source().as_bytes()),
        terms: hash(b"synthetic declared snapshot terms"),
    }
}
fn extra_right(name: &str) -> SourceRights {
    SourceRights {
        source: hash(name.as_bytes()),
        terms: hash(format!("terms:{name}").as_bytes()),
    }
}
fn secret() -> Restriction {
    Restriction::Restricted(scope("PCT-SOURCE-SECRET"))
}
fn restrictions(label: Label, rights: &[SourceRights]) -> SourceRestrictions {
    SourceRestrictions {
        label,
        rights: RightsManifest::new(rights.iter().copied()).unwrap(),
    }
}
fn public_restrictions() -> SourceRestrictions {
    restrictions(Label::public(), &[])
}

struct Reader {
    viewer: ViewerContext,
    policy: DisclosurePolicy,
    usage: DisclosureUse,
}
impl Reader {
    fn context(&self) -> ViewContext<'_> {
        ViewContext {
            viewer: &self.viewer,
            policy: &self.policy,
            usage: &self.usage,
        }
    }
}
fn reader(extra_labels: Vec<Restriction>, extra_rights: &[SourceRights], declared: bool) -> Reader {
    let principal = scope("pct-reviewer");
    let purpose = scope("pct-review");
    let viewer = ViewerContext::from_resolved(
        ff::world(),
        Recipient::Principal(principal.clone()),
        purpose.clone(),
        ff::cut().at(),
    );
    let mut usage = DisclosureUse {
        venue: DisclosureVenue::Internal(scope("pct-internal")),
        form: DisclosureForm::TypedValue,
        sources: BTreeMap::new(),
    };
    let validity = ff::interval(0, 4_000_000_000);
    let labels = Label::new(std::iter::once(Restriction::Internal).chain(extra_labels)).unwrap();
    let mut sources: BTreeSet<_> = extra_rights.iter().copied().collect();
    if declared {
        sources.insert(declared_right());
    }
    let grants = sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            usage.sources.insert(*source, SourceUse::default());
            RightsGrant {
                id: scope(&format!("pct-right-{index}")),
                source: *source,
                world: ff::world(),
                recipients: BTreeSet::from([viewer.recipient().clone()]),
                purposes: BTreeSet::from([purpose.clone()]),
                venues: BTreeSet::from([usage.venue.clone()]),
                forms: BTreeSet::from([DisclosureForm::TypedValue]),
                fields: BTreeSet::new(),
                byte_objects: BTreeSet::new(),
                reconstruction_inputs: BTreeSet::new(),
                required_conditions: BTreeSet::new(),
                validity,
            }
        })
        .collect();
    let policy = DisclosurePolicy::new(
        1,
        vec![(ff::world(), Label::public())],
        vec![EntitlementGrant {
            id: scope("pct-entitlement"),
            principal,
            world: ff::world(),
            compartments: labels,
            purposes: BTreeSet::from([purpose]),
            access: EntitlementAccess::Content,
            validity,
        }],
        grants,
    )
    .unwrap();
    Reader {
        viewer,
        policy,
        usage,
    }
}
fn visible<T, E>(value: Projected<Result<T, E>>) -> Result<T, E> {
    match value {
        Projected::Visible(value) => value,
        _ => panic!("expected an authorized result"),
    }
}

fn selected_rate(
    name: &str,
    value: Price,
    interval: TimeInterval,
    kind: LegalKind,
    status: LegalStatus,
    source_restrictions: SourceRestrictions,
    reader: &Reader,
) -> LegalIntervalSelection {
    let history = rate_history(name, value, interval, kind, status, source_restrictions, 1);
    visible(
        history
            .project_interval(&ff::world(), interval, &ff::cut(), &reader.context())
            .unwrap(),
    )
    .unwrap()
}
fn rate_history(
    name: &str,
    value: Price,
    interval: TimeInterval,
    kind: LegalKind,
    status: LegalStatus,
    source_restrictions: SourceRestrictions,
    admitted_sequence: u64,
) -> LegalHistory {
    let issued = interval.start().checked_add_seconds(-30 * 86_400).unwrap();
    let published = issued.checked_add_seconds(1).unwrap();
    let act = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: scope("synthetic-carrier"),
            role: scope("synthetic-filing-officer"),
            world: ff::world(),
            at: issued,
            receipt: hash(format!("act:{name}").as_bytes()),
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(issued),
    )
    .unwrap();
    let fact = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind,
            issuer: Issuer::Transporter(scope("C000001")),
            instrument: LegalInstrument {
                identity: scope(name),
                version: scope("v1"),
                locator: format!("synthetic/{name}/rate"),
            },
            act,
            payload: LegalPayload::rate(scope("schedule"), scope("oil-rate"), value, None, None)
                .unwrap(),
            time: LegalTime::new(
                SupportedTime::at(issued),
                interval,
                AvailabilityTime::at(published),
                TimeEvidence::new(TimeSource::Filing, published, Some(0)).unwrap(),
            ),
            status,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Ica,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([ff::source()]),
                ..RecordProvenance::default()
            },
            input_restrictions: BTreeMap::from([(
                RecordInputId::Source(ff::source()),
                source_restrictions.clone(),
            )]),
            confidentiality: source_restrictions.label,
            rights: source_restrictions.rights,
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .unwrap();
    LegalHistory::from_admitted(vec![AdmittedLegalVersion {
        fact,
        admitted_sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(published),
        witness: LegalWitness {
            digest: hash(format!("witness:{name}").as_bytes()),
            invalidated_at_sequence: None,
        },
    }])
    .unwrap()
}
fn total_binding(f: &ff::Fixture) -> Page700Binding {
    f.rules
        .spec()
        .bindings
        .iter()
        .find(|b| b.line == Page700Line::FiledTotal)
        .unwrap()
        .clone()
}
fn total(f: &ff::Fixture) -> FilingSelection {
    let cell = total_binding(f).cell;
    f.selections
        .iter()
        .find(|s| s.fact().key().cell == cell)
        .unwrap()
        .clone()
}
fn reselect_total(
    f: &ff::Fixture,
    source_restrictions: SourceRestrictions,
    decision_scope: FilingDecisionScope,
    cut: QueryCut,
    policy: FilingVintagePolicy,
    reader: &Reader,
) -> FilingSelection {
    let binding = total_binding(f);
    let mut version = f
        .versions
        .iter()
        .find(|v| v.fact.id() == total(f).fact().id())
        .unwrap()
        .clone();
    version.admission.restrictions = source_restrictions;
    let history =
        FilingHistory::from_admitted(decision_scope, vec![version], vec![], vec![]).unwrap();
    visible(
        history
            .project(
                &FilingQuery {
                    cell: binding.cell,
                    parser: binding.extraction,
                    policy: Some(policy),
                    cut,
                    mode: FilingReadMode::Operational,
                    require_fact: None,
                },
                &reader.context(),
            )
            .unwrap(),
    )
    .unwrap()
}

struct Scenario {
    mapping: PctSourceMapping,
    inputs: PctSourceInputs,
    earlier: ff::Fixture,
    later: ff::Fixture,
    reader: Reader,
}
fn scenario_with(prior: Price, proposed: Price, earlier: i128, later: i128) -> Scenario {
    // All six COS components are deliberately zero. The adapter must use the
    // actual filed line 9 values, not a reconstructed component sum.
    let earlier = ff::fixture_for("C000001", 2024, [0, 0, 0, 0, 0, 0, earlier]);
    let later = ff::fixture_for("C000001", 2025, [0, 0, 0, 0, 0, 0, later]);
    let reader = reader(vec![], &[], true);
    let prior = selected_rate(
        "prior-rate",
        prior,
        span(2025),
        LegalKind::RateComponent,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        public_restrictions(),
        &reader,
    );
    let proposed = selected_rate(
        "proposed-rate",
        proposed,
        span(2026),
        LegalKind::TariffRecord,
        LegalStatus::Filed,
        public_restrictions(),
        &reader,
    );
    let mut admission = ff::admission(2, 0);
    admission.restrictions.rights = RightsManifest::new([declared_right()]).unwrap();
    let mapping = PctSourceMapping::from_admitted(PctSourceMappingSpec {
        id: scope("synthetic-pct-mapping"),
        mapping_digest: hash(b"synthetic-pct-interpretation"),
        scope: ff::decision_scope(),
        cut: ff::cut(),
        legal_cut: ff::cut(),
        vintage_policy: FilingVintagePolicy::LatestAsKnownAt(ff::cut().at()),
        index_year: 2026,
        reporting_utc_offset_seconds: 0,
        movement: movement(span(2026)),
        prior_rate: Some(PctRateBinding {
            movement: movement(span(2025)),
            selection_fingerprint: prior.fingerprint(),
            schedule: scope("schedule"),
            component: scope("oil-rate"),
            denominator: barrel(),
        }),
        proposed_rate: Some(PctRateBinding {
            movement: movement(span(2026)),
            selection_fingerprint: proposed.fingerprint(),
            schedule: scope("schedule"),
            component: scope("oil-rate"),
            denominator: barrel(),
        }),
        earlier_total: PctFiledTotalBinding {
            binding: total_binding(&earlier),
            source_sha256s: total(&earlier).material_source_sha256s().clone(),
        },
        later_total: PctFiledTotalBinding {
            binding: total_binding(&later),
            source_sha256s: total(&later).material_source_sha256s().clone(),
        },
        admission,
    })
    .unwrap();
    let inputs = PctSourceInputs {
        prior_filed_rate: Some(prior),
        proposed_rate: Some(proposed),
        earlier_filed_cos: Some(total(&earlier)),
        later_filed_cos: Some(total(&later)),
    };
    Scenario {
        mapping,
        inputs,
        earlier,
        later,
        reader,
    }
}
fn scenario() -> Scenario {
    scenario_with(price(100, 2), price(110, 2), 10_000, 10_500)
}
fn bind_rate(s: &mut Scenario, role: PctRole, selection: LegalIntervalSelection) {
    let mut spec = s.mapping.spec().clone();
    match role {
        PctRole::PriorFiledRate => {
            spec.prior_rate.as_mut().unwrap().selection_fingerprint = selection.fingerprint();
            s.inputs.prior_filed_rate = Some(selection);
        }
        PctRole::ProposedRate => {
            spec.proposed_rate.as_mut().unwrap().selection_fingerprint = selection.fingerprint();
            s.inputs.proposed_rate = Some(selection);
        }
        _ => panic!("legal rate role required"),
    }
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
}
fn calculate(s: &Scenario, reader: &Reader) -> Result<PctSourceCalculation, PctSourceError> {
    visible(assess_pct(&s.mapping, &s.inputs, &Label::public(), &reader.context()).unwrap())
}
fn view(s: &Scenario) -> PctSourceView {
    let receipt = calculate(s, &s.reader).unwrap();
    visible(receipt.project(&s.reader.context()).unwrap()).unwrap()
}

#[test]
fn actual_filed_totals_and_legal_prices_produce_one_auditable_signed_result() {
    let s = scenario();
    let result = view(&s);
    assert_eq!(
        result.arithmetic().rate_change_percent(),
        Some(Rational::from_integer(10))
    );
    assert_eq!(
        result.arithmetic().cos_change_percent(),
        Some(Rational::from_integer(5))
    );
    assert_eq!(
        result.arithmetic().gap_percentage_points(),
        Some(Rational::from_integer(5))
    );
    assert_eq!(
        result.arithmetic().disposition(),
        PctDisposition::BelowThreshold
    );
    assert_eq!(
        result
            .arithmetic()
            .inputs()
            .earlier_filed_cos
            .unwrap()
            .minor(),
        10_000
    );
    assert_eq!(
        result
            .arithmetic()
            .inputs()
            .later_filed_cos
            .unwrap()
            .minor(),
        10_500
    );
    assert_eq!(result.inputs(), &s.inputs);
    assert_eq!(result.mapping(), &s.mapping);
    assert!(result.unavailable().is_empty());
    assert_eq!(
        result.inputs().proposed_rate.as_ref().unwrap().segments()[0]
            .view()
            .status(),
        LegalStatus::Filed
    );
    assert_eq!(result.status(), "screen-only");
    assert_eq!(result.require_assured(), Err(PctSourceError::ScreenOnly));
    assert_eq!(result.fingerprint(), view(&s).fingerprint());
    assert!(!format!("{:?}", calculate(&s, &s.reader).unwrap()).contains("10_500"));
    assert!(!format!("{:?}", calculate(&s, &s.reader).unwrap()).contains("synthetic-pct"));
}

#[test]
fn selected_threshold_neighbors_keep_the_exact_three_different_dispositions() {
    for (proposed, disposition) in [
        (1_099_999_996, PctDisposition::BelowThreshold),
        (1_100_000_000, PctDisposition::Undecidable),
        (1_100_000_004, PctDisposition::AboveThreshold),
    ] {
        let s = scenario_with(price(1, 0), price(proposed, 9), 10_000, 10_000);
        assert_eq!(view(&s).arithmetic().disposition(), disposition);
    }
}

#[test]
fn missing_roles_and_reported_nil_remain_undecidable_without_zero_fill() {
    for role in [
        PctRole::PriorFiledRate,
        PctRole::ProposedRate,
        PctRole::EarlierFiledCos,
        PctRole::LaterFiledCos,
    ] {
        let mut s = scenario();
        match role {
            PctRole::PriorFiledRate => s.inputs.prior_filed_rate = None,
            PctRole::ProposedRate => s.inputs.proposed_rate = None,
            PctRole::EarlierFiledCos => s.inputs.earlier_filed_cos = None,
            PctRole::LaterFiledCos => s.inputs.later_filed_cos = None,
        }
        let result = view(&s);
        assert_eq!(
            result.arithmetic().disposition(),
            PctDisposition::Undecidable
        );
        assert_eq!(
            result.arithmetic().reasons(),
            &[PctUndecidableReason::MissingInput(role)]
        );
        assert_eq!(
            result.unavailable(),
            &[PctUnavailableInput {
                role,
                reason: PctUnavailableReason::Absent
            }]
        );
    }
    let mut s = scenario();
    let nil = ff::fixture_with("C000001", 2025, [0; 7], |line, fact, _| {
        if line == Page700Line::FiledTotal {
            fact.value = FilingValue::nil(scope("source-blank"));
            fact.raw_token.clear();
        }
    });
    s.inputs.later_filed_cos = Some(total(&nil));
    let result = view(&s);
    assert_eq!(result.arithmetic().inputs().later_filed_cos, None);
    assert_eq!(
        result.unavailable(),
        &[PctUnavailableInput {
            role: PctRole::LaterFiledCos,
            reason: PctUnavailableReason::ReportedNil(scope("source-blank")),
        }]
    );
    assert!(matches!(
        result
            .inputs()
            .later_filed_cos
            .as_ref()
            .unwrap()
            .fact()
            .value(),
        FilingValueView::Nil { .. }
    ));
}

#[test]
fn actual_zero_denominators_are_undecidable_and_zero_numerators_are_valid() {
    let s = scenario_with(price(0, 2), price(110, 2), 0, 10_500);
    let result = view(&s);
    assert_eq!(
        result.arithmetic().reasons(),
        &[
            PctUndecidableReason::ZeroDenominator(PctRole::PriorFiledRate),
            PctUndecidableReason::ZeroDenominator(PctRole::EarlierFiledCos),
        ]
    );
    let s = scenario_with(price(100, 2), price(0, 2), 10_000, 0);
    let result = view(&s);
    assert_eq!(
        result.arithmetic().gap_percentage_points(),
        Some(Rational::ZERO)
    );
    assert_eq!(
        result.arithmetic().disposition(),
        PctDisposition::BelowThreshold
    );
    assert!(result.unavailable().is_empty());
    let s = scenario_with(price(100, 2), price(110, 2), -10_000, -15_000);
    assert_eq!(
        view(&s).arithmetic().gap_percentage_points(),
        Some(Rational::from_integer(-40))
    );
}

#[test]
fn exact_role_fingerprint_prevents_a_new_rate_or_ceiling_from_replacing_the_prior_rate() {
    let mut s = scenario();
    s.inputs.prior_filed_rate = s.inputs.proposed_rate.clone();
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::SelectionMismatch(PctRole::PriorFiledRate)
    );

    // Even an explicitly re-bound new operative fact cannot prove the prior rate.
    let new = selected_rate(
        "new-effective-rate",
        price(110, 2),
        span(2026),
        LegalKind::RateComponent,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        public_restrictions(),
        &s.reader,
    );
    s.inputs.prior_filed_rate = Some(new.clone());
    s.inputs.proposed_rate = Some(new.clone());
    let mut spec = s.mapping.spec().clone();
    for binding in [&mut spec.prior_rate, &mut spec.proposed_rate]
        .into_iter()
        .flatten()
    {
        binding.movement = movement(span(2026));
        binding.selection_fingerprint = new.fingerprint();
    }
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    assert!(matches!(
        calculate(&s, &s.reader),
        Err(PctSourceError::SupportMismatch(_))
    ));

    let mut s = scenario();
    let ceiling = selected_rate(
        "actual-index-ceiling",
        price(13906, 4),
        span(2025),
        LegalKind::IndexCeiling,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        public_restrictions(),
        &s.reader,
    );
    bind_rate(&mut s, PctRole::PriorFiledRate, ceiling);
    assert!(matches!(
        calculate(&s, &s.reader),
        Err(PctSourceError::Invalid(_))
    ));
}

#[test]
fn wrong_cell_parser_or_unpinned_source_cannot_supply_a_total() {
    let mut s = scenario();
    s.inputs.earlier_filed_cos = s.inputs.later_filed_cos.clone();
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::SchemaDrift
    );
    let mut s = scenario();
    let mut spec = s.mapping.spec().clone();
    spec.earlier_total.binding.extraction.parser_version = scope("different-parser-version");
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::SchemaDrift
    );

    let mut s = scenario();
    let other =
        SourceSha256::parse_hex("88d4266fd4e6338d13b845fcf289579d209c897823b9217da3e161936f031589")
            .unwrap();
    let right = SourceRights {
        source: Digest::from_bytes(*other.as_bytes()),
        terms: hash(b"other snapshot terms"),
    };
    let mut spec = s.mapping.spec().clone();
    spec.earlier_total.source_sha256s = BTreeSet::from([other]);
    spec.admission.restrictions.rights = RightsManifest::new([declared_right(), right]).unwrap();
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    let allowed = reader(vec![], &[right], true);
    assert_eq!(
        calculate(&s, &allowed).unwrap_err(),
        PctSourceError::SourceOutsideMapping(PctRole::EarlierFiledCos)
    );
}

#[test]
fn decision_scope_cut_and_vintage_policy_are_not_replaced_by_equal_values() {
    for field in 0..3 {
        let mut s = scenario();
        let mut decision_scope = ff::decision_scope();
        let mut cut = ff::cut();
        let mut policy = FilingVintagePolicy::LatestAsKnownAt(ff::cut().at());
        match field {
            0 => decision_scope.context = scope("another-decision-context"),
            1 => {
                cut = QueryCut::new(
                    RuntimeId::parse("anc_other").unwrap(),
                    cut.sequence(),
                    cut.at(),
                )
                .unwrap()
            }
            _ => policy = FilingVintagePolicy::AsOriginallyFiled,
        }
        s.inputs.earlier_filed_cos = Some(reselect_total(
            &s.earlier,
            public_restrictions(),
            decision_scope,
            cut,
            policy,
            &s.reader,
        ));
        assert!(matches!(
            calculate(&s, &s.reader),
            Err(PctSourceError::SupportMismatch(_))
        ));
    }
}

#[test]
fn mapping_requires_two_preceding_calendar_years_and_one_exact_barrel_basis() {
    let s = scenario();
    let mut wrong = s.mapping.spec().clone();
    wrong.earlier_total.binding = wrong.later_total.binding.clone();
    assert!(PctSourceMapping::from_admitted(wrong).is_err());
    let mut wrong = s.mapping.spec().clone();
    wrong.index_year = 2027;
    assert!(PctSourceMapping::from_admitted(wrong).is_err());
    let mut wrong = s.mapping.spec().clone();
    wrong.proposed_rate.as_mut().unwrap().movement.destination = "another-destination".into();
    assert!(PctSourceMapping::from_admitted(wrong).is_err());
    let mut wrong = s.mapping.spec().clone();
    wrong.proposed_rate.as_mut().unwrap().denominator = BasisRow::new(
        barrel().id().clone(),
        Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Nsv60F),
        barrel().source().clone(),
    )
    .unwrap();
    assert_eq!(
        PctSourceMapping::from_admitted(wrong).unwrap_err(),
        PctSourceError::PriceBasisMismatch
    );
}

#[test]
fn each_mapping_coordinate_and_admission_remain_part_of_identity() {
    let s = scenario();
    let original = view(&s).fingerprint();
    let mut spec = s.mapping.spec().clone();
    spec.id = scope("another-mapping");
    let mapping = PctSourceMapping::from_admitted(spec).unwrap();
    let receipt =
        visible(assess_pct(&mapping, &s.inputs, &Label::public(), &s.reader.context()).unwrap())
            .unwrap();
    assert_ne!(
        visible(receipt.project(&s.reader.context()).unwrap())
            .unwrap()
            .fingerprint(),
        original
    );
    let mut spec = s.mapping.spec().clone();
    spec.admission.ordinal += 1;
    assert_ne!(
        PctSourceMapping::from_admitted(spec).unwrap().fingerprint(),
        s.mapping.fingerprint()
    );
}

#[test]
fn future_mapping_admission_refuses_and_never_uses_viewer_time_as_original_cut() {
    let mut s = scenario();
    let mut spec = s.mapping.spec().clone();
    spec.admission.sequence = spec.cut.sequence() + 1;
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::AvailabilityLookahead
    );
    let mut spec = s.mapping.spec().clone();
    spec.admission.sequence = 1;
    spec.admission.available_to_decider =
        AvailabilityTime::at(ff::cut().at().checked_add_seconds(1).unwrap());
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::AvailabilityLookahead
    );
}

#[test]
fn declared_snapshot_rights_remain_required_when_selected_inputs_are_absent() {
    let mut s = scenario();
    s.inputs = PctSourceInputs {
        prior_filed_rate: None,
        proposed_rate: None,
        earlier_filed_cos: None,
        later_filed_cos: None,
    };
    let receipt = calculate(&s, &s.reader).unwrap();
    assert_eq!(
        visible(receipt.project(&s.reader.context()).unwrap())
            .unwrap()
            .arithmetic()
            .disposition(),
        PctDisposition::Undecidable
    );
    let revoked = reader(vec![], &[], false);
    assert!(receipt.project(&revoked.context()).is_err());
    assert!(assess_pct(&s.mapping, &s.inputs, &Label::public(), &revoked.context()).is_err());

    let mut spec = s.mapping.spec().clone();
    spec.admission.restrictions.rights = RightsManifest::default();
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    assert!(matches!(
        assess_pct(&s.mapping, &s.inputs, &Label::public(), &s.reader.context()),
        Ok(Projected::NotFound)
    ));
}

#[test]
fn hidden_filing_suppresses_both_legal_rights_errors_and_bad_legal_semantics() {
    let mut s = scenario();
    let legal_right = extra_right("legal-source");
    let all = reader(vec![secret()], &[legal_right], true);
    let bad = selected_rate(
        "bad-private-legal-role",
        price(13906, 4),
        span(2025),
        LegalKind::IndexCeiling,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        restrictions(Label::public(), &[legal_right]),
        &all,
    );
    bind_rate(&mut s, PctRole::PriorFiledRate, bad);
    s.inputs.earlier_filed_cos = Some(reselect_total(
        &s.earlier,
        restrictions(Label::new([secret()]).unwrap(), &[]),
        ff::decision_scope(),
        ff::cut(),
        FilingVintagePolicy::LatestAsKnownAt(ff::cut().at()),
        &all,
    ));
    assert!(matches!(
        calculate(&s, &all),
        Err(PctSourceError::Invalid(_))
    ));
    let denied = reader(vec![], &[], true);
    assert!(matches!(
        assess_pct(&s.mapping, &s.inputs, &Label::public(), &denied.context()),
        Ok(Projected::NotFound)
    ));
}

#[test]
fn hidden_legal_suppresses_both_filing_rights_errors_and_bad_filing_semantics() {
    let mut s = scenario();
    let filing_right = extra_right("filing-source");
    let all = reader(vec![secret()], &[filing_right], true);
    let hidden = selected_rate(
        "hidden-prior-rate",
        price(100, 2),
        span(2025),
        LegalKind::RateComponent,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        restrictions(Label::new([secret()]).unwrap(), &[]),
        &all,
    );
    bind_rate(&mut s, PctRole::PriorFiledRate, hidden);
    // A real selected later-year total is invalid in the earlier-year role.
    s.inputs.earlier_filed_cos = Some(reselect_total(
        &s.later,
        restrictions(Label::public(), &[filing_right]),
        ff::decision_scope(),
        ff::cut(),
        FilingVintagePolicy::LatestAsKnownAt(ff::cut().at()),
        &all,
    ));
    assert_eq!(
        calculate(&s, &all).unwrap_err(),
        PctSourceError::SchemaDrift
    );
    let denied = reader(vec![], &[], true);
    assert!(matches!(
        assess_pct(&s.mapping, &s.inputs, &Label::public(), &denied.context()),
        Ok(Projected::NotFound)
    ));
}

#[test]
fn cached_results_recheck_rights_from_both_source_families() {
    let mut s = scenario();
    let legal_right = extra_right("cached-legal");
    let filing_right = extra_right("cached-filing");
    let all = reader(vec![], &[legal_right, filing_right], true);
    let prior = selected_rate(
        "licensed-prior-rate",
        price(100, 2),
        span(2025),
        LegalKind::RateComponent,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        restrictions(Label::public(), &[legal_right]),
        &all,
    );
    bind_rate(&mut s, PctRole::PriorFiledRate, prior);
    s.inputs.later_filed_cos = Some(reselect_total(
        &s.later,
        restrictions(Label::public(), &[filing_right]),
        ff::decision_scope(),
        ff::cut(),
        FilingVintagePolicy::LatestAsKnownAt(ff::cut().at()),
        &all,
    ));
    let receipt = calculate(&s, &all).unwrap();
    assert!(matches!(
        receipt.project(&all.context()),
        Ok(Projected::Visible(Ok(_)))
    ));
    for remaining in [legal_right, filing_right] {
        let revoked = reader(vec![], &[remaining], true);
        assert!(receipt.project(&revoked.context()).is_err());
    }
}

#[test]
fn cached_results_recheck_compartments_from_each_source_family() {
    for protect_legal in [true, false] {
        let mut s = scenario();
        let all = reader(vec![secret()], &[], true);
        if protect_legal {
            let prior = selected_rate(
                "confidential-prior",
                price(100, 2),
                span(2025),
                LegalKind::RateComponent,
                LegalStatus::Final {
                    judicial_review_pending: false,
                },
                restrictions(Label::new([secret()]).unwrap(), &[]),
                &all,
            );
            bind_rate(&mut s, PctRole::PriorFiledRate, prior);
        } else {
            s.inputs.earlier_filed_cos = Some(reselect_total(
                &s.earlier,
                restrictions(Label::new([secret()]).unwrap(), &[]),
                ff::decision_scope(),
                ff::cut(),
                FilingVintagePolicy::LatestAsKnownAt(ff::cut().at()),
                &all,
            ));
        }
        let receipt = calculate(&s, &all).unwrap();
        let revoked = reader(vec![], &[], true);
        assert!(matches!(
            receipt.project(&revoked.context()),
            Ok(Projected::NotFound)
        ));
    }
}

#[test]
fn saturated_sender_label_suppresses_without_a_pre_guard_error() {
    let s = scenario();
    let sender = Label::new(
        (0..MAX_LABEL_RESTRICTIONS)
            .map(|i| Restriction::Restricted(scope(&format!("PCT-SENDER-{i}")))),
    )
    .unwrap();
    assert!(matches!(
        assess_pct(&s.mapping, &s.inputs, &sender, &s.reader.context()),
        Ok(Projected::NotFound)
    ));
}

#[test]
fn actual_money_currency_and_legal_status_are_checked_after_authorization() {
    let mut s = scenario();
    let cad = ff::fixture_with("C000001", 2025, [0; 7], |line, fact, _| {
        if line == Page700Line::FiledTotal {
            fact.value = FilingValue::money(Money::new(Ccy::Cad, 10_500));
            fact.raw_token = "105.00".into();
        }
    });
    s.inputs.later_filed_cos = Some(total(&cad));
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::CurrencyMismatch
    );
    let mut s = scenario();
    let unestablished = selected_rate(
        "filed-prior-only",
        price(100, 2),
        span(2025),
        LegalKind::RateComponent,
        LegalStatus::Filed,
        public_restrictions(),
        &s.reader,
    );
    bind_rate(&mut s, PctRole::PriorFiledRate, unestablished);
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::Record(RecordError::LegalStatusInsufficient)
    );
}

#[test]
fn independent_rate_scale_reexpression_preserves_the_value_and_source_encoding() {
    let s = scenario_with(price(100, 2), price(110_000, 5), 10_000, 10_500);
    let result = view(&s);
    assert_eq!(
        result.arithmetic().gap_percentage_points(),
        Some(Rational::from_integer(5))
    );
    assert_eq!(
        result
            .arithmetic()
            .inputs()
            .prior_filed_rate
            .as_ref()
            .unwrap()
            .scale(),
        2
    );
    assert_eq!(
        result
            .arithmetic()
            .inputs()
            .proposed_rate
            .as_ref()
            .unwrap()
            .scale(),
        5
    );
}

#[test]
fn wrong_viewer_world_and_external_release_never_reveal_a_cached_calculation() {
    let s = scenario();
    let receipt = calculate(&s, &s.reader).unwrap();
    let mut foreign = reader(vec![], &[], true);
    foreign.viewer = ViewerContext::from_resolved(
        "shp.other".parse().unwrap(),
        foreign.viewer.recipient().clone(),
        foreign.viewer.purpose().clone(),
        ff::cut().at(),
    );
    assert!(matches!(
        receipt.project(&foreign.context()),
        Ok(Projected::NotFound)
    ));
    let mut external = reader(vec![], &[], true);
    external.usage.venue = DisclosureVenue::External(scope("external-review"));
    assert!(!matches!(
        receipt.project(&external.context()),
        Ok(Projected::Visible(Ok(_)))
    ));
}

fn amended_total(s: &Scenario, revision_right: SourceRights, reader: &Reader) -> FilingSelection {
    let amendment_source =
        SourceSha256::parse_hex("88d4266fd4e6338d13b845fcf289579d209c897823b9217da3e161936f031589")
            .unwrap();
    let revision_source =
        SourceSha256::parse_hex("ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb")
            .unwrap();
    let published = ff::time(ff::PUBLICATION + 100);
    let act = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: scope("synthetic-amending-filer"),
            role: scope("filing-officer"),
            world: ff::world(),
            at: published,
            receipt: hash(b"PCT amendment issuer act"),
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(published),
    )
    .unwrap();
    let filing_id = scope("synthetic-line9-amendment");
    let filing_act = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer: Issuer::Transporter(scope("C000001")),
            instrument: LegalInstrument {
                identity: filing_id.clone(),
                version: scope("amended1"),
                locator: "synthetic amended line 9".into(),
            },
            act,
            payload: LegalPayload::clause(
                "synthetic amended filing bytes".into(),
                amendment_source,
            )
            .unwrap(),
            time: LegalTime::new(
                SupportedTime::at(published),
                s.later.rules.period(),
                AvailabilityTime::at(published),
                TimeEvidence::new(TimeSource::Filing, published, Some(0)).unwrap(),
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Ica,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([amendment_source]),
                ..RecordProvenance::default()
            },
            input_restrictions: BTreeMap::from([(
                RecordInputId::Source(amendment_source),
                public_restrictions(),
            )]),
            confidentiality: Label::public(),
            rights: RightsManifest::default(),
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .unwrap();
    let original = s
        .later
        .versions
        .iter()
        .find(|version| version.fact.id() == total(&s.later).fact().id())
        .unwrap()
        .clone();
    let replacement = FilingFact::from_admitted_act(
        FilingFactSpec {
            key: FilingKey {
                cell: total_binding(&s.later).cell,
                vintage: FilingVintage::Amended(1),
            },
            world: ff::world(),
            filing_id,
            value: FilingValue::money(Money::new(Ccy::Usd, 11_500)),
            publication_time: AvailabilityTime::at(published),
            raw_token: "115.00".into(),
            source_sha256: amendment_source,
            extraction: ff::parser(),
            confidentiality: Label::public(),
            rights: RightsManifest::default(),
            existence: Existence::ContentOnly,
        },
        &filing_act,
        &public_restrictions(),
        &Label::public(),
    )
    .unwrap();
    let mut replacement_admission = ff::admission(3, 0);
    replacement_admission.available_to_decider = AvailabilityTime::at(published);
    let mut revision_admission = ff::admission(4, 0);
    revision_admission.available_to_decider = AvailabilityTime::at(published);
    revision_admission.restrictions = restrictions(Label::public(), &[revision_right]);
    let revision = FilingRevision {
        predecessor: original.fact.id().clone(),
        successor: replacement.id().clone(),
        source_sha256: revision_source,
        admission: revision_admission,
        public_proof: None,
    };
    let history = FilingHistory::from_admitted(
        ff::decision_scope(),
        vec![
            original,
            AdmittedFilingFact {
                fact: replacement,
                admission: replacement_admission,
                public_proof: None,
            },
        ],
        vec![revision],
        vec![],
    )
    .unwrap();
    let binding = total_binding(&s.later);
    visible(
        history
            .project(
                &FilingQuery {
                    cell: binding.cell,
                    parser: binding.extraction,
                    cut: ff::cut(),
                    policy: Some(FilingVintagePolicy::LatestAsKnownAt(ff::cut().at())),
                    mode: FilingReadMode::Operational,
                    require_fact: None,
                },
                &reader.context(),
            )
            .unwrap(),
    )
    .unwrap()
}

#[test]
fn amendment_lineage_requires_every_material_source_pin_and_its_current_rights() {
    let mut s = scenario();
    let revision_right = extra_right("PCT-line9-revision-witness");
    let initial_reader = reader(vec![], &[revision_right], true);
    let selected = amended_total(&s, revision_right, &initial_reader);
    assert!(selected.material_source_sha256s().len() >= 3);
    assert!(!selected.revision_witnesses().is_empty());
    s.inputs.later_filed_cos = Some(selected.clone());
    assert_eq!(
        calculate(&s, &initial_reader).unwrap_err(),
        PctSourceError::SourceOutsideMapping(PctRole::LaterFiledCos)
    );

    let pin_rights: Vec<_> = selected
        .material_source_sha256s()
        .iter()
        .filter(|source| **source != ff::source())
        .map(|source| SourceRights {
            source: Digest::from_bytes(*source.as_bytes()),
            terms: hash(b"synthetic amendment snapshot terms"),
        })
        .collect();
    let mut spec = s.mapping.spec().clone();
    spec.later_total.source_sha256s = selected.material_source_sha256s().clone();
    spec.admission.restrictions.rights =
        RightsManifest::new(std::iter::once(declared_right()).chain(pin_rights.iter().copied()))
            .unwrap();
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    let mut all_rights = pin_rights.clone();
    all_rights.push(revision_right);
    let all = reader(vec![], &all_rights, true);
    let receipt = calculate(&s, &all).unwrap();
    let result = visible(receipt.project(&all.context()).unwrap()).unwrap();
    assert_eq!(
        result.arithmetic().gap_percentage_points(),
        Some(Rational::from_integer(-5))
    );
    assert_eq!(
        result
            .inputs()
            .later_filed_cos
            .as_ref()
            .unwrap()
            .fact()
            .raw_token(),
        "115.00"
    );
    assert_eq!(
        result
            .inputs()
            .later_filed_cos
            .as_ref()
            .unwrap()
            .revision_witnesses(),
        selected.revision_witnesses()
    );
    let revoked_revision = reader(vec![], &pin_rights, true);
    assert!(receipt.project(&revoked_revision.context()).is_err());
}

#[test]
fn explicit_xbrl_line9_equivalents_require_exact_context_parser_and_common_dimensions() {
    let mut s = scenario();
    let make = |year, amount| {
        ff::fixture_with(
            "C000001",
            year,
            [0, 0, 0, 0, 0, 0, amount],
            |line, fact, _| {
                if line == Page700Line::FiledTotal {
                    fact.key.cell.locator = FilingLocator::Xbrl {
                        element: FilingQName {
                            namespace: "urn:synthetic:pct".into(),
                            local_name: "FiledCostOfService".into(),
                        },
                        context: format!("annual-{year}"),
                        dimensions: BTreeMap::from([(
                            FilingQName {
                                namespace: "urn:synthetic:pct".into(),
                                local_name: "ServiceAxis".into(),
                            },
                            FilingDimensionValue::Explicit(FilingQName {
                                namespace: "urn:synthetic:pct".into(),
                                local_name: "AllCarrierService".into(),
                            }),
                        )]),
                    };
                }
            },
        )
    };
    let earlier = make(2024, 10_000);
    let later = make(2025, 10_500);
    let mut spec = s.mapping.spec().clone();
    spec.earlier_total.binding.cell = earlier.selections[6].fact().key().cell.clone();
    spec.later_total.binding.cell = later.selections[6].fact().key().cell.clone();
    s.inputs.earlier_filed_cos = Some(earlier.selections[6].clone());
    s.inputs.later_filed_cos = Some(later.selections[6].clone());
    s.mapping = PctSourceMapping::from_admitted(spec.clone()).unwrap();
    assert_eq!(
        view(&s).arithmetic().gap_percentage_points(),
        Some(Rational::from_integer(5))
    );
    if let FilingLocator::Xbrl { context, .. } = &mut spec.earlier_total.binding.cell.locator {
        *context = "different-source-context".into();
    }
    s.mapping = PctSourceMapping::from_admitted(spec).unwrap();
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::SchemaDrift
    );
    let mut spec = s.mapping.spec().clone();
    if let FilingLocator::Xbrl { dimensions, .. } = &mut spec.later_total.binding.cell.locator {
        dimensions.clear();
    }
    assert!(matches!(
        PctSourceMapping::from_admitted(spec),
        Err(PctSourceError::SupportMismatch(_))
    ));
}

#[test]
fn unknown_source_accuracy_is_undecidable_without_materializing_the_filed_amount() {
    for (role, year, amount) in [
        (PctRole::EarlierFiledCos, 2024, 10_000),
        (PctRole::LaterFiledCos, 2025, 10_500),
        (PctRole::LaterFiledCos, 2025, 0),
    ] {
        let mut s = scenario();
        let accuracy = FilingAccuracy::from_xbrl(None, Some(" -0000 ")).unwrap();
        let source = ff::fixture_with(
            "C000001",
            year,
            [0, 0, 0, 0, 0, 0, amount],
            |line, fact, _| {
                if line == Page700Line::FiledTotal {
                    fact.value = FilingValue::money(Money::new(Ccy::Usd, amount))
                        .with_xbrl_accuracy(accuracy.clone())
                        .unwrap();
                }
            },
        );
        let selected = total(&source);
        match role {
            PctRole::EarlierFiledCos => s.inputs.earlier_filed_cos = Some(selected.clone()),
            _ => s.inputs.later_filed_cos = Some(selected.clone()),
        }
        let result = view(&s);
        assert_eq!(
            result.arithmetic().disposition(),
            PctDisposition::Undecidable
        );
        assert_eq!(result.arithmetic().cos_change_percent(), None);
        assert_eq!(result.arithmetic().gap_percentage_points(), None);
        assert_eq!(
            result.arithmetic().rate_change_percent(),
            Some(Rational::from_integer(10))
        );
        assert_eq!(
            result.unavailable(),
            &[PctUnavailableInput {
                role,
                reason: PctUnavailableReason::UnknownAccuracy,
            }]
        );
        let (retained, numeric) = match role {
            PctRole::EarlierFiledCos => (
                result.inputs().earlier_filed_cos.as_ref().unwrap(),
                result.arithmetic().inputs().earlier_filed_cos,
            ),
            _ => (
                result.inputs().later_filed_cos.as_ref().unwrap(),
                result.arithmetic().inputs().later_filed_cos,
            ),
        };
        assert_eq!(numeric, None);
        assert_eq!(retained, &selected);
        assert_eq!(retained.fact().value().xbrl_accuracy(), Some(&accuracy));
        assert_eq!(
            retained.fact().value().xbrl_accuracy().unwrap().raw(),
            " -0000 "
        );
        // The underlying filing API keeps its stricter numeric-extraction refusal.
        assert!(retained.fact().value().exact_money().is_err());
    }

    let mut s = scenario();
    let source = ff::fixture_with("C000001", 2025, [0; 7], |line, fact, _| {
        if line == Page700Line::FiledTotal {
            fact.value = FilingValue::money(Money::new(Ccy::Cad, 0))
                .with_xbrl_accuracy(FilingAccuracy::from_xbrl(None, Some("0")).unwrap())
                .unwrap();
        }
    });
    s.inputs.later_filed_cos = Some(total(&source));
    assert_eq!(
        calculate(&s, &s.reader).unwrap_err(),
        PctSourceError::CurrencyMismatch
    );
}
