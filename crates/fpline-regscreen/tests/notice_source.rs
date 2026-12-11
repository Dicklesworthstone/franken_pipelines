//! Synthetic admitted LegalHistory, capture and extraction fixtures. These tests
//! do not supply official notice captures, independently sealed KAs or legal acts.
use fpline_claim::*;
use fpline_regscreen::multiplier::*;
use fpline_regscreen::notice_source::*;
use fpline_time::{
    AvailabilityTime, CivilDate, Instant, LegalTime, Month, SupportedTime, TimeEvidence,
    TimeInterval, TimeSource,
};
use fpline_units::rate_basis::{
    RateBasisAuthority, RateBasisAuthorityStatus, RateBasisKnowledgeCut,
};
use fpline_units::{ClauseId, Digest, Rational, RoundingMode, RuntimeId, WorldId, hash};
use std::collections::{BTreeMap, BTreeSet};

fn scope(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}
fn world() -> WorldId {
    WorldId::parse("shp.noticesource").unwrap()
}
fn at(year: i32, month: u8, day: u8) -> Instant {
    Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap()
}
fn interval(start: Instant, end: Instant) -> TimeInterval {
    TimeInterval::new(start, end).unwrap()
}
fn period() -> TimeInterval {
    interval(at(2026, 7, 1), at(2027, 7, 1))
}
fn cut() -> QueryCut {
    QueryCut::new(
        RuntimeId::parse("anc_notice").unwrap(),
        100,
        at(2026, 6, 30),
    )
    .unwrap()
}
fn sha(byte: u8) -> SourceSha256 {
    SourceSha256::parse_hex(&format!("{byte:02x}").repeat(32)).unwrap()
}
fn raw_rights(byte: u8) -> SourceRights {
    SourceRights {
        source: Digest::from_bytes([byte; 32]),
        terms: hash(&[byte, 0x51]),
    }
}
fn legal_rights() -> SourceRights {
    SourceRights {
        source: Digest::from_bytes([17; 32]),
        terms: hash(b"legal selection terms"),
    }
}
fn all_rights() -> Vec<SourceRights> {
    vec![
        raw_rights(17),
        raw_rights(18),
        raw_rights(19),
        raw_rights(20),
        legal_rights(),
    ]
}
fn restriction(rights: SourceRights) -> SourceRestrictions {
    SourceRestrictions {
        label: Label::public(),
        rights: RightsManifest::new([rights]).unwrap(),
    }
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
fn reader(internal: bool, sources: &[SourceRights]) -> Reader {
    let principal = scope("notice-reviewer");
    let purpose = scope("notice-reconstruction");
    let viewer = ViewerContext::from_resolved(
        world(),
        Recipient::Principal(principal.clone()),
        purpose.clone(),
        cut().at(),
    );
    let mut usage = DisclosureUse {
        venue: DisclosureVenue::Internal(scope("notice-review")),
        form: DisclosureForm::TypedValue,
        sources: BTreeMap::new(),
    };
    let validity = interval(
        Instant::from_unix_seconds(0),
        Instant::from_unix_seconds(4_000_000_000),
    );
    let entitlements = if internal {
        vec![EntitlementGrant {
            id: scope("notice-internal"),
            principal,
            world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: BTreeSet::from([purpose]),
            access: EntitlementAccess::Content,
            validity,
        }]
    } else {
        vec![]
    };
    let grants = sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            usage.sources.insert(*source, SourceUse::default());
            RightsGrant {
                id: scope(&format!("notice-rights-{index}")),
                source: *source,
                world: world(),
                recipients: BTreeSet::from([viewer.recipient().clone()]),
                purposes: BTreeSet::from([viewer.purpose().clone()]),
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
    let policy =
        DisclosurePolicy::new(1, vec![(world(), Label::public())], entitlements, grants).unwrap();
    Reader {
        viewer,
        policy,
        usage,
    }
}
fn visible<T, E>(value: Projected<Result<T, E>>) -> Result<T, E> {
    match value {
        Projected::Visible(result) => result,
        _ => panic!("expected authorized projection"),
    }
}
fn pin(locator: &str, vintage: &str, byte: u8) -> SourcePin {
    SourcePin::from_supplied(SourcePinSpec {
        world: world(),
        receipt: RuntimeId::parse("rcpt_synthetic_capture").unwrap(),
        receipt_digest: hash(locator.as_bytes()),
        source_sha256: [byte; 32],
        locator: locator.into(),
        vintage: vintage.into(),
        publication_time: SupportedTime::at(at(2026, 5, 20)),
        available_to_decider: AvailabilityTime::at(at(2026, 5, 21)),
        sequence: 1,
    })
    .unwrap()
}
fn monthly(year: i32, value: &str) -> MonthlySet {
    MonthlySet::from_supplied(MonthlySetSpec {
        series_id: "WPUFD49207".into(),
        calendar_year: year,
        release_vintage: "monthly-v1".into(),
        source: pin(&format!("monthly/{year}"), "monthly-v1", 18),
        observations: (1..=12)
            .map(|month| MonthlyObservation {
                series_id: "WPUFD49207".into(),
                period: Month::new(year, month).unwrap(),
                release_vintage: "monthly-v1".into(),
                raw_token: value.into(),
                status: ObservationStatus::Final,
                source: pin(&format!("monthly/{year}/{month}"), "monthly-v1", 18),
            })
            .collect(),
    })
    .unwrap()
}
fn legal_spec(status: LegalStatus) -> LegalFactSpec {
    let acted = at(2026, 5, 19);
    let publication = at(2026, 5, 20);
    let rights = RightsManifest::new([legal_rights()]).unwrap();
    LegalFactSpec {
        kind: LegalKind::Notice,
        issuer: Issuer::Ferc,
        instrument: LegalInstrument {
            identity: scope("notice-2026"),
            version: scope("v1"),
            locator: "notice".into(),
        },
        act: RecordedIssuerAct::from_admitted(
            IssuerAct {
                actor: scope("synthetic-FERC"),
                role: scope("synthetic-notice-issuer"),
                world: world(),
                at: acted,
                receipt: hash(b"synthetic issuer act"),
                origin: IssuerActOrigin::Ingested,
            },
            SupportedTime::at(acted),
        )
        .unwrap(),
        payload: LegalPayload::clause("notice/multiplier".into(), sha(22)).unwrap(),
        time: LegalTime::new(
            SupportedTime::at(acted),
            period(),
            AvailabilityTime::at(publication),
            TimeEvidence::new(TimeSource::Filing, publication, Some(0)).unwrap(),
        ),
        status,
        retroactivity: Retroactivity::None,
        jurisdiction: Jurisdiction::Ica,
        record_support: None,
        conditions: BTreeSet::new(),
        refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance {
            sources: BTreeSet::from([sha(17)]),
            ..RecordProvenance::default()
        },
        input_restrictions: BTreeMap::from([(
            RecordInputId::Source(sha(17)),
            restriction(legal_rights()),
        )]),
        confidentiality: Label::public(),
        rights,
        existence: Existence::ContentOnly,
    }
}
fn selected(spec: LegalFactSpec, span: TimeInterval, reader: &Reader) -> LegalIntervalSelection {
    let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let history = LegalHistory::from_admitted(vec![AdmittedLegalVersion {
        fact,
        admitted_sequence: 3,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(at(2026, 5, 21)),
        witness: LegalWitness {
            digest: hash(b"actual selected status witness"),
            invalidated_at_sequence: None,
        },
    }])
    .unwrap();
    visible(
        history
            .project_interval(&world(), span, &cut(), &reader.context())
            .unwrap(),
    )
    .unwrap()
}
fn basis_spec(
    selection: &LegalIntervalSelection,
    prior: &MonthlySet,
    recent: &MonthlySet,
) -> NoticeBasisSpec {
    NoticeBasisSpec {
        context: NoticeContext {
            world: world(),
            cut: RateBasisKnowledgeCut {
                anchor: cut().anchor().clone(),
                sequence: cut().sequence(),
                at_unix_seconds: cut().at().unix_seconds(),
            },
            index_year: 2026,
            notice_version: "v1".into(),
            accession: "notice-2026".into(),
            docket: "RM93-11-000/synthetic".into(),
            effective: selection.interval(),
            reporting_utc_offset_seconds: 0,
            notice_source: pin("notice", "v1", 17),
            selection_source: pin("notice-selection", "selection-v1", 19),
            authority: RateBasisAuthority {
                fact: RuntimeId::parse(&selection.segments()[0].view().id().to_string()).unwrap(),
                clause: ClauseId::parse("CLAUSE-published-multiplier").unwrap(),
                status: RateBasisAuthorityStatus::Operative,
            },
            history: Vec::new(),
        },
        series_id: "WPUFD49207".into(),
        monthly_calendar: MonthlyCalendar::CalendarYear,
        prior_monthly_set: prior.fingerprint(),
        recent_monthly_set: recent.fingerprint(),
        annual_precision: AnnualPrecision::PublishedFigures {
            decimal_places: 1,
            prior: PublishedAnnualFigure {
                year: 2024,
                raw_token: "257.7".into(),
                source: pin("annual-2024", "v1", 19),
            },
            recent: PublishedAnnualFigure {
                year: 2025,
                raw_token: "262.8".into(),
                source: pin("annual-2025", "v1", 19),
            },
        },
        adjustment_token: "PPI-FG - 0.55%".into(),
        signed_adjustment: Rational::new(-11, 2000).unwrap(),
        adjustment_source: pin("adjustment", "order-v1", 19),
        multiplier_rounding: PinnedRounding {
            id: "synthetic.half_even@1".into(),
            mode: RoundingMode::HalfEven,
            source: pin("rounding", "rule-v1", 19),
        },
        published_multiplier_token: "1.014290".into(),
        published_multiplier_source: pin("notice/multiplier", "v1", 17),
    }
}
fn source_admissions(reconstruction: &MultiplierReconstruction) -> Vec<NoticeSourceAdmission> {
    reconstruction
        .material_sources()
        .into_iter()
        .map(|pin| {
            let source = pin.spec();
            (
                pin.fingerprint(),
                NoticeSourceAdmission {
                    source_fingerprint: pin.fingerprint(),
                    admission: FilingAdmission {
                        sequence: source.sequence,
                        ordinal: 0,
                        available_to_decider: source.available_to_decider,
                        witness: source.receipt_digest,
                        restrictions: restriction(raw_rights(source.source_sha256[0])),
                    },
                },
            )
        })
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}
struct Fixture {
    spec: NoticeSourceSpec,
    reader: Reader,
}
fn fixture_with(status: LegalStatus, span: TimeInterval) -> Fixture {
    let reader = reader(true, &all_rights());
    let selection = selected(legal_spec(status), span, &reader);
    let prior = monthly(2024, "257.7");
    let recent = monthly(2025, "262.8");
    let notice = NoticeBasis::from_supplied(basis_spec(&selection, &prior, &recent)).unwrap();
    let reconstruction = reconstruct(&notice, &prior, &recent).unwrap();
    let extraction = NoticeExtractionBinding {
        reconstruction_fingerprint: reconstruction.fingerprint(),
        selection_fingerprint: selection.fingerprint(),
        expected_status_witness: selection.segments()[0]
            .view()
            .status_witness()
            .unwrap()
            .receipt,
        published_text_sha256: sha(22),
        admission: FilingAdmission {
            sequence: 2,
            ordinal: 0,
            available_to_decider: AvailabilityTime::at(at(2026, 5, 21)),
            witness: hash(b"numeric extraction admission"),
            restrictions: restriction(raw_rights(20)),
        },
    };
    let sources = source_admissions(&reconstruction);
    Fixture {
        spec: NoticeSourceSpec {
            reconstruction,
            selection,
            extraction,
            sources,
            sender: Label::public(),
        },
        reader,
    }
}
fn fixture() -> Fixture {
    fixture_with(
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        period(),
    )
}
fn rebind(fixture: &mut Fixture, change: impl FnOnce(&mut NoticeBasisSpec)) {
    let mut notice = fixture.spec.reconstruction.notice().spec().clone();
    change(&mut notice);
    let prior = fixture.spec.reconstruction.prior_monthly_set().clone();
    let recent = fixture.spec.reconstruction.recent_monthly_set().clone();
    let reconstruction = reconstruct(
        &NoticeBasis::from_supplied(notice).unwrap(),
        &prior,
        &recent,
    )
    .unwrap();
    fixture.spec.extraction.reconstruction_fingerprint = reconstruction.fingerprint();
    fixture.spec.sources = source_admissions(&reconstruction);
    fixture.spec.reconstruction = reconstruction;
}
fn change_pin(source: &SourcePin, change: impl FnOnce(&mut SourcePinSpec)) -> SourcePin {
    let mut spec = source.spec().clone();
    change(&mut spec);
    SourcePin::from_supplied(spec).unwrap()
}
fn assess(fixture: &Fixture) -> AdmittedNoticeReconstruction {
    visible(assess_notice(&fixture.spec, &fixture.reader.context()).unwrap()).unwrap()
}
fn view(fixture: &Fixture) -> NoticeReconstructionView {
    visible(assess(fixture).project(&fixture.reader.context()).unwrap()).unwrap()
}

#[test]
fn actual_selected_notice_yields_neutral_six_decimal_tariff_handoff() {
    let fixture = fixture();
    let output = view(&fixture);
    assert_eq!(output.published_millionths, 1_014_290);
    assert_eq!(output.source_reference, "notice-2026/v1");
    assert_eq!(
        output.selection_fingerprint,
        fixture.spec.selection.fingerprint()
    );
    assert_eq!(
        output.extraction_admission,
        fixture.spec.extraction.admission
    );
    assert_eq!(
        output.status_witness,
        fixture.spec.selection.segments()[0]
            .view()
            .status_witness()
            .unwrap()
            .receipt
    );
    assert_ne!(
        output.status_witness,
        fixture
            .spec
            .reconstruction
            .context()
            .notice_source
            .spec()
            .receipt_digest
    );
    assert_eq!(output.publication_time, SupportedTime::at(at(2026, 5, 20)));
    assert_eq!(output.source_effective, period());
    assert_eq!(output.docket, "RM93-11-000/synthetic");
    assert_eq!(output.require_assured(), Err(NoticeSourceError::ScreenOnly));
    assert_eq!(output, view(&fixture));
    assert!(!format!("{:?}", assess(&fixture)).contains("1014290"));
    assert!(!format!("{:?}", assess(&fixture)).contains("notice-2026"));
}

#[test]
fn movement_slice_keeps_actual_notice_effective_period_separate() {
    let span = interval(at(2026, 8, 1), at(2027, 7, 1));
    let fixture = fixture_with(
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        span,
    );
    let output = view(&fixture);
    assert_eq!(output.interval, span);
    assert_eq!(output.source_effective, period());
    assert_ne!(output.interval.start(), output.publication_time.earliest());
}

#[test]
fn claimed_operative_label_cannot_promote_actual_filed_or_suspended_status() {
    for status in [LegalStatus::Filed, LegalStatus::Suspended] {
        let fixture = fixture_with(status, period());
        assert!(matches!(
            assess_notice(&fixture.spec, &fixture.reader.context()).unwrap(),
            Projected::Visible(Err(NoticeSourceError::Record(
                RecordError::LegalStatusInsufficient
            )))
        ));
    }
    let mut fixture = fixture();
    rebind(&mut fixture, |spec| {
        spec.context.authority.status = RateBasisAuthorityStatus::Filed
    });
    assert!(matches!(
        assess_notice(&fixture.spec, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::Record(
            RecordError::LegalStatusInsufficient
        )))
    ));
}

#[test]
fn missing_mapping_or_raw_sha_floor_suppresses_before_semantic_errors() {
    let mut fixture = fixture();
    fixture.spec.extraction.expected_status_witness = hash(b"deliberately wrong status");
    let mut absent = fixture.spec.clone();
    absent.sources.pop();
    assert!(matches!(
        assess_notice(&absent, &fixture.reader.context()).unwrap(),
        Projected::NotFound
    ));
    let mut unbound = fixture.spec.clone();
    unbound.sources[0].admission.restrictions.rights = RightsManifest::default();
    assert!(matches!(
        assess_notice(&unbound, &fixture.reader.context()).unwrap(),
        Projected::NotFound
    ));
    let mut wrong_raw = fixture.spec.clone();
    wrong_raw.sources[0].admission.restrictions.rights =
        RightsManifest::new([raw_rights(99)]).unwrap();
    assert!(matches!(
        assess_notice(&wrong_raw, &fixture.reader.context()).unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn all_raw_sources_extraction_and_legal_selection_rights_are_current() {
    let fixture = fixture();
    let cached = assess(&fixture);
    for omitted in [
        raw_rights(17),
        raw_rights(18),
        raw_rights(19),
        raw_rights(20),
        legal_rights(),
    ] {
        let retained: Vec<_> = all_rights()
            .into_iter()
            .filter(|right| right != &omitted)
            .collect();
        let denied = reader(true, &retained);
        assert!(matches!(
            assess_notice(&fixture.spec, &denied.context()),
            Err(ClaimError::Refused(Refusal {
                code: RefusalCode::GrantConditionsExceeded,
                ..
            }))
        ));
        assert!(matches!(
            cached.project(&denied.context()),
            Err(ClaimError::Refused(Refusal {
                code: RefusalCode::GrantConditionsExceeded,
                ..
            }))
        ));
    }
}

#[test]
fn cached_projection_rechecks_revoked_entitlement_and_source_grants() {
    let fixture = fixture();
    let cached = assess(&fixture);
    let revoked_lane = reader(false, &all_rights());
    assert!(matches!(
        cached.project(&revoked_lane.context()).unwrap(),
        Projected::NotFound
    ));
    let mut revoked_grants = reader(true, &all_rights());
    revoked_grants.policy = DisclosurePolicy::new(
        2,
        vec![(world(), Label::public())],
        vec![EntitlementGrant {
            id: scope("retained-internal"),
            principal: scope("notice-reviewer"),
            world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: BTreeSet::from([scope("notice-reconstruction")]),
            access: EntitlementAccess::Content,
            validity: interval(
                Instant::from_unix_seconds(0),
                Instant::from_unix_seconds(4_000_000_000),
            ),
        }],
        vec![],
    )
    .unwrap();
    assert!(matches!(
        cached.project(&revoked_grants.context()),
        Err(ClaimError::Refused(Refusal {
            code: RefusalCode::GrantConditionsExceeded,
            ..
        }))
    ));
}

#[test]
fn authorization_precedes_bad_extraction_or_numeric_diagnostics() {
    let mut fixture = fixture();
    rebind(&mut fixture, |spec| {
        spec.published_multiplier_token = "1.014222".into()
    });
    fixture.spec.extraction.selection_fingerprint = hash(b"wrong selection");
    let denied = reader(true, &[]);
    assert!(matches!(
        assess_notice(&fixture.spec, &denied.context()),
        Err(ClaimError::Refused(Refusal {
            code: RefusalCode::GrantConditionsExceeded,
            ..
        }))
    ));
    let denied = reader(false, &all_rights());
    assert!(matches!(
        assess_notice(&fixture.spec, &denied.context()).unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn numerical_mismatch_never_yields_a_usable_notice_multiplier() {
    let mut fixture = fixture();
    rebind(&mut fixture, |spec| {
        spec.published_multiplier_token = "1.014222".into()
    });
    assert!(matches!(
        assess_notice(&fixture.spec, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::Multiplier(
            MultiplierError::PublishedMismatch {
                computed_millionths: 1_014_290,
                published_millionths: 1_014_222,
            }
        )))
    ));
}

#[test]
fn status_receipt_capture_receipt_and_extraction_are_not_interchangeable() {
    let fixture = fixture();
    let mut wrong = fixture.spec.clone();
    wrong.extraction.expected_status_witness = wrong
        .reconstruction
        .context()
        .notice_source
        .spec()
        .receipt_digest;
    assert!(matches!(
        assess_notice(&wrong, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::Invalid(_)))
    ));
    for field in 0..3 {
        let mut wrong = fixture.spec.clone();
        match field {
            0 => wrong.sources[0].admission.witness = hash(b"other capture receipt"),
            1 => wrong.sources[0].admission.sequence += 1,
            _ => {
                wrong.sources[0].admission.available_to_decider =
                    AvailabilityTime::at(at(2026, 5, 22))
            }
        }
        assert!(matches!(
            assess_notice(&wrong, &fixture.reader.context()).unwrap(),
            Projected::Visible(Err(NoticeSourceError::Invalid(_)))
        ));
    }
    let mut future = fixture.spec.clone();
    future.extraction.admission.sequence = cut().sequence() + 1;
    assert!(matches!(
        assess_notice(&future, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::AvailabilityLookahead))
    ));
}

#[test]
fn exact_cut_interval_and_authority_fact_are_required() {
    for field in 0..4 {
        let mut fixture = fixture();
        rebind(&mut fixture, |spec| match field {
            0 => spec.context.cut.sequence -= 1,
            1 => spec.context.cut.anchor = RuntimeId::parse("anc_other").unwrap(),
            2 => spec.context.effective = interval(at(2026, 8, 1), at(2027, 7, 1)),
            _ => spec.context.authority.fact = RuntimeId::parse("lf_other").unwrap(),
        });
        assert!(matches!(
            assess_notice(&fixture.spec, &fixture.reader.context()).unwrap(),
            Projected::Visible(Err(NoticeSourceError::Invalid(_)))
        ));
    }
    let fixture = fixture();
    let mut foreign = reader(true, &all_rights());
    foreign.viewer = ViewerContext::from_resolved(
        WorldId::parse("shp.foreign").unwrap(),
        Recipient::Principal(scope("notice-reviewer")),
        scope("notice-reconstruction"),
        cut().at(),
    );
    assert!(matches!(
        assess_notice(&fixture.spec, &foreign.context()).unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn wrong_notice_kind_issuer_accession_or_version_is_rejected() {
    for field in 0..4 {
        let mut fixture = fixture();
        let mut legal = legal_spec(LegalStatus::Final {
            judicial_review_pending: false,
        });
        match field {
            0 => legal.kind = LegalKind::Order,
            1 => legal.issuer = Issuer::Phmsa,
            2 => legal.instrument.identity = scope("other-notice"),
            _ => legal.instrument.version = scope("v2"),
        }
        fixture.spec.selection = selected(legal, period(), &fixture.reader);
        fixture.spec.extraction.selection_fingerprint = fixture.spec.selection.fingerprint();
        if field >= 2 {
            let actual_fact =
                RuntimeId::parse(&fixture.spec.selection.segments()[0].view().id().to_string())
                    .unwrap();
            rebind(&mut fixture, |spec| {
                spec.context.authority.fact = actual_fact
            });
        }
        assert!(matches!(
            assess_notice(&fixture.spec, &fixture.reader.context()).unwrap(),
            Projected::Visible(Err(_))
        ));
    }
}

#[test]
fn raw_source_vintage_publication_and_clause_span_are_bound() {
    for field in 0..5 {
        let mut fixture = fixture();
        rebind(&mut fixture, |spec| match field {
            0 => {
                spec.context.notice_source = change_pin(&spec.context.notice_source, |pin| {
                    pin.source_sha256 = [19; 32]
                })
            }
            1 => {
                spec.context.notice_source = change_pin(&spec.context.notice_source, |pin| {
                    pin.publication_time = SupportedTime::at(at(2026, 5, 19))
                })
            }
            2 => {
                spec.context.notice_source =
                    change_pin(&spec.context.notice_source, |pin| pin.vintage = "v2".into())
            }
            3 => {
                spec.published_multiplier_source =
                    change_pin(&spec.published_multiplier_source, |pin| {
                        pin.locator = "other-clause".into()
                    })
            }
            _ => {
                spec.published_multiplier_source =
                    change_pin(&spec.published_multiplier_source, |pin| {
                        pin.source_sha256 = [19; 32]
                    })
            }
        });
        assert!(matches!(
            assess_notice(&fixture.spec, &fixture.reader.context()).unwrap(),
            Projected::Visible(Err(NoticeSourceError::Invalid(_)))
        ));
    }
    let mut fixture = fixture();
    fixture.spec.extraction.published_text_sha256 = sha(23);
    assert!(matches!(
        assess_notice(&fixture.spec, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::Invalid(_)))
    ));
}

#[test]
fn exact_duplicate_admissions_and_permutation_preserve_identity() {
    let fixture = fixture();
    let expected = view(&fixture);
    let mut changed = fixture.spec.clone();
    changed.sources.reverse();
    changed.sources.push(changed.sources[0].clone());
    let cached = visible(assess_notice(&changed, &fixture.reader.context()).unwrap()).unwrap();
    let output = visible(cached.project(&fixture.reader.context()).unwrap()).unwrap();
    assert_eq!(expected.fingerprint, output.fingerprint);
    let mut conflict = changed;
    conflict.sources.last_mut().unwrap().admission.ordinal += 1;
    assert!(matches!(
        assess_notice(&conflict, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::Invalid(_)))
    ));
}

#[test]
fn extraction_must_pin_both_reconstruction_and_selected_notice() {
    let fixture = fixture();
    for which in 0..2 {
        let mut spec = fixture.spec.clone();
        if which == 0 {
            spec.extraction.reconstruction_fingerprint = hash(b"other reconstruction");
        } else {
            spec.extraction.selection_fingerprint = hash(b"other notice selection");
        }
        assert!(matches!(
            assess_notice(&spec, &fixture.reader.context()).unwrap(),
            Projected::Visible(Err(NoticeSourceError::Invalid(_)))
        ));
    }
}

#[test]
fn bounds_and_missing_bindings_do_not_disclose_material_identity() {
    let fixture = fixture();
    let mut excessive = fixture.spec.clone();
    excessive.sources = vec![fixture.spec.sources[0].clone(); MAX_NOTICE_SOURCE_BINDINGS + 1];
    let result = assess_notice(&excessive, &fixture.reader.context()).unwrap();
    assert!(matches!(result, Projected::NotFound));
    assert_eq!(
        result.suppressed_json().as_deref(),
        Some("{\"t\":\"not_found\"}")
    );
    let mut extra = fixture.spec.clone();
    let mut row = extra.sources[0].clone();
    row.source_fingerprint = hash(b"unconsumed source");
    extra.sources.push(row);
    assert!(matches!(
        assess_notice(&extra, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::Invalid(_)))
    ));
}

#[test]
fn internal_label_join_overflow_suppresses_before_disclosure_or_semantics() {
    let mut fixture = fixture();
    fixture.spec.sender =
        Label::new((0..MAX_LABEL_RESTRICTIONS).map(|index| {
            Restriction::Restricted(scope(&format!("synthetic-compartment-{index}")))
        }))
        .unwrap();
    fixture.spec.extraction.expected_status_witness = hash(b"hidden incorrect witness");
    assert!(matches!(
        assess_notice(&fixture.spec, &fixture.reader.context()).unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn extraction_interpretation_uses_its_native_cut_not_the_legal_sequence() {
    let fixture = fixture();
    let interpretation = QueryCut::new(cut().anchor().clone(), 2, cut().at()).unwrap();
    let assessed = visible(assess_notice_at(&fixture.spec, &interpretation, &fixture.reader.context()).unwrap()).unwrap();
    let output = visible(assessed.project(&fixture.reader.context()).unwrap()).unwrap();
    assert_eq!(output.cut.sequence(), 100);
    assert_eq!(output.source_cut.sequence(), 100);
    assert_eq!(output.interpretation_cut.sequence(), 2);
    assert_eq!(output.published_millionths, 1_014_290);
    let early = QueryCut::new(cut().anchor().clone(), 1, cut().at()).unwrap();
    assert!(matches!(assess_notice_at(&fixture.spec, &early, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::AvailabilityLookahead))));
    let later = QueryCut::new(cut().anchor().clone(), 3, cut().at()).unwrap();
    let later = visible(assess_notice_at(&fixture.spec, &later, &fixture.reader.context()).unwrap()).unwrap();
    assert_ne!(output.fingerprint, visible(later.project(&fixture.reader.context()).unwrap()).unwrap().fingerprint);
}

#[test]
fn source_admissions_use_capture_cut_and_preserve_actual_legal_selection() {
    let mut fixture = fixture();
    let mut spec = fixture.spec.reconstruction.notice().spec().clone();
    spec.adjustment_source = change_pin(&spec.adjustment_source, |pin| pin.sequence = 200);
    let source_cut = RateBasisKnowledgeCut { sequence: 200, ..spec.context.cut.clone() };
    let notice = NoticeBasis::from_supplied_at_source_cut(spec, source_cut).unwrap();
    let reconstruction = reconstruct(&notice, fixture.spec.reconstruction.prior_monthly_set(),
        fixture.spec.reconstruction.recent_monthly_set()).unwrap();
    fixture.spec.sources = source_admissions(&reconstruction);
    fixture.spec.extraction.reconstruction_fingerprint = reconstruction.fingerprint();
    fixture.spec.reconstruction = reconstruction;
    let interpretation = QueryCut::new(cut().anchor().clone(), 2, cut().at()).unwrap();
    let assessed = visible(assess_notice_at(&fixture.spec, &interpretation, &fixture.reader.context()).unwrap()).unwrap();
    let output = visible(assessed.project(&fixture.reader.context()).unwrap()).unwrap();
    assert_eq!(output.source_cut.sequence(), 200);
    assert_eq!(output.cut.sequence(), 100);
    assert_eq!(output.selected_fact, fixture.spec.selection.segments()[0].view().id());
}

#[test]
fn native_cut_mismatch_is_guarded_before_semantics_and_cached_output_rechecks_rights() {
    let fixture = fixture();
    let interpretation = QueryCut::new(RuntimeId::parse("anc_wrong").unwrap(), 2, cut().at()).unwrap();
    assert!(matches!(assess_notice_at(&fixture.spec, &interpretation, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::Invalid(_)))));
    let denied = reader(false, &[]);
    assert!(matches!(assess_notice_at(&fixture.spec, &interpretation, &denied.context()).unwrap(), Projected::NotFound));
    let valid = QueryCut::new(cut().anchor().clone(), 2, cut().at()).unwrap();
    let assessed = visible(assess_notice_at(&fixture.spec, &valid, &fixture.reader.context()).unwrap()).unwrap();
    assert!(matches!(assessed.project(&denied.context()).unwrap(), Projected::NotFound));
    let late = QueryCut::new(cut().anchor().clone(), 2, at(2026, 7, 1)).unwrap();
    assert!(matches!(assess_notice_at(&fixture.spec, &late, &fixture.reader.context()).unwrap(),
        Projected::Visible(Err(NoticeSourceError::Invalid(_)))));
}
