//! Actual FilingFact/FilingHistory selections feed this synthetic identity boundary.
use fpline_claim::*;
use fpline_core::{Digest, RuntimeId, WorldId, hash::hash};
use fpline_crosswalk::{
    history::*,
    identity::{self, *},
};
use fpline_time::{
    AvailabilityTime, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource,
};
use std::collections::{BTreeMap, BTreeSet};

fn digest(value: &str) -> Digest {
    hash(value.as_bytes())
}
fn scope(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}
fn time(value: i64) -> Instant {
    Instant::from_unix_seconds(value)
}
fn interval(start: i64, end: i64) -> TimeInterval {
    TimeInterval::new(time(start), time(end)).unwrap()
}
fn world() -> WorldId {
    WorldId::parse("shp.crosswalk-filings").unwrap()
}
fn source() -> SourceSha256 {
    SourceSha256::parse_hex(&"11".repeat(32)).unwrap()
}
fn right() -> SourceRights {
    SourceRights {
        source: Digest::from_bytes(*source().as_bytes()),
        terms: digest("synthetic filing terms"),
    }
}
fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: world(),
        context: scope("filing-context"),
        principal: scope("original-decider"),
        observation_policy: digest("original observation policy"),
    }
}
fn cut(sequence: u64, at: i64) -> QueryCut {
    QueryCut::new(
        RuntimeId::parse("anc_identity").unwrap(),
        sequence,
        time(at),
    )
    .unwrap()
}
fn admission(sequence: u64) -> FilingAdmission {
    FilingAdmission {
        sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(time(20)),
        witness: digest(&format!("synthetic original receipt {sequence}")),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new([]).unwrap(),
        },
    }
}
fn company_id() -> CompanyId {
    CompanyId::parse("00000000-0000-4000-8000-000000000001").unwrap()
}
fn cid() -> Identifier {
    Identifier::new(IdentifierScheme::FercCid, "C001060").unwrap()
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
fn reader(allow_source: bool, compartments: Label) -> Reader {
    let viewer = ViewerContext::from_resolved(
        world(),
        Recipient::Principal(scope("reviewer")),
        scope("identity-review"),
        time(500),
    );
    let venue = DisclosureVenue::Internal(scope("review"));
    let grants = if allow_source {
        vec![RightsGrant {
            id: scope("filing-source-grant"),
            source: right(),
            world: world(),
            recipients: BTreeSet::from([viewer.recipient().clone()]),
            purposes: BTreeSet::from([viewer.purpose().clone()]),
            venues: BTreeSet::from([venue.clone()]),
            forms: BTreeSet::from([
                DisclosureForm::TypedValue,
                DisclosureForm::Identifier,
                DisclosureForm::Log,
            ]),
            fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity: interval(0, 1000),
        }]
    } else {
        vec![]
    };
    let entitlement = EntitlementGrant {
        id: scope("identity-compartment"),
        principal: scope("reviewer"),
        world: world(),
        compartments,
        purposes: BTreeSet::from([viewer.purpose().clone()]),
        access: EntitlementAccess::Content,
        validity: interval(0, 1000),
    };
    Reader {
        viewer,
        policy: DisclosurePolicy::new(
            1,
            vec![(world(), Label::public())],
            vec![entitlement],
            grants,
        )
        .unwrap(),
        usage: DisclosureUse {
            venue,
            form: DisclosureForm::TypedValue,
            sources: BTreeMap::from([(right(), SourceUse::default())]),
        },
    }
}
fn visible<T>(result: Result<Projected<Result<T, CrosswalkError>>, ClaimError>) -> T {
    match result {
        Ok(Projected::Visible(Ok(value))) => value,
        _ => panic!("expected guarded identity result"),
    }
}
fn refusal<T>(result: Result<Projected<Result<T, CrosswalkError>>, ClaimError>) -> u16 {
    match result {
        Ok(Projected::Visible(Err(error))) => error.refusal_code().unwrap(),
        Err(ClaimError::Refused(error)) => error.code.number(),
        _ => panic!("expected a refusal"),
    }
}
fn selected(label: Label, mode: FilingReadMode, selection_cut: QueryCut) -> FilingSelection {
    let restrictions = SourceRestrictions {
        label: label.clone(),
        rights: RightsManifest::new([right()]).unwrap(),
    };
    let act = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: scope("synthetic-filer"),
            role: scope("filing-officer"),
            world: world(),
            at: time(9),
            receipt: digest("synthetic filing act receipt"),
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(time(9)),
    )
    .unwrap();
    let issuer = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer: Issuer::Transporter(scope("C001060")),
            instrument: LegalInstrument {
                identity: scope("synthetic-form2"),
                version: scope("v1"),
                locator: "synthetic filing".into(),
            },
            act,
            payload: LegalPayload::clause("synthetic issuer filing".into(), source()).unwrap(),
            time: LegalTime::new(
                SupportedTime::at(time(9)),
                interval(0, 1000),
                AvailabilityTime::at(time(10)),
                TimeEvidence::new(TimeSource::Filing, time(10), Some(0)).unwrap(),
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Nga4,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([source()]),
                ..RecordProvenance::default()
            },
            input_restrictions: BTreeMap::from([(
                RecordInputId::Source(source()),
                restrictions.clone(),
            )]),
            confidentiality: label.clone(),
            rights: RightsManifest::new([right()]).unwrap(),
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .unwrap();
    let cell = FilingCell {
        respondent: FilingRespondent::Cid(scope("C001060")),
        form: FilingForm::Form2,
        period: FilingPeriod::Duration(interval(0, 1000)),
        locator: FilingLocator::PageLine {
            page: "102".into(),
            line: "identity".into(),
            column: Some("value".into()),
        },
    };
    let extraction = FilingExtraction {
        parser: scope("synthetic-filing-parser"),
        parser_version: scope("v1"),
    };
    let fact = FilingFact::from_admitted_act(
        FilingFactSpec {
            world: world(),
            key: FilingKey {
                cell: cell.clone(),
                vintage: FilingVintage::OriginallyFiled,
            },
            filing_id: scope("synthetic-form2"),
            value: FilingValue::nil(scope("synthetic-observation")),
            publication_time: AvailabilityTime::at(time(10)),
            raw_token: "nil".into(),
            source_sha256: source(),
            extraction: extraction.clone(),
            confidentiality: label.clone(),
            rights: RightsManifest::new([right()]).unwrap(),
            existence: Existence::ContentOnly,
        },
        &issuer,
        &restrictions,
        &Label::public(),
    )
    .unwrap();
    let mut admitted = admission(3);
    admitted.restrictions = restrictions.clone();
    let history = FilingHistory::from_admitted(
        decision_scope(),
        vec![AdmittedFilingFact {
            fact,
            admission: admitted,
            public_proof: Some(FilingPublicationProof {
                public_at: SupportedTime::at(time(10)),
                source_sha256: source(),
                witness: digest("synthetic independent posting proof"),
                restrictions,
            }),
        }],
        vec![],
        vec![],
    )
    .unwrap();
    let query = FilingQuery {
        cell,
        policy: Some(FilingVintagePolicy::AsOriginallyFiled),
        cut: selection_cut,
        parser: extraction,
        mode,
        require_fact: None,
    };
    let reader = reader(true, label);
    match history.project(&query, &reader.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection,
        _ => panic!("synthetic actual filing selection must be authorized"),
    }
}
struct Panel {
    selection: FilingSelection,
    evidence: identity::Evidence,
    company: Company,
    respondent: JurisdictionalRespondent,
    link: IdentifierLink,
    query: CrosswalkQuery,
}
fn panel(label: Label, mode: FilingReadMode) -> Panel {
    panel_from_selection(selected(label, mode, cut(3, 20)))
}
fn panel_from_selection(selection: FilingSelection) -> Panel {
    let entity = EntityRef::Company(company_id());
    let evidence = identity::Evidence::from_filing(
        selection.clone(),
        entity.clone(),
        "https://example.invalid/synthetic-form2".into(),
        time(10),
    )
    .unwrap();
    let refs = BTreeSet::from([evidence.id()]);
    let company = Company::from_admitted(CompanySpec {
        world: world(),
        id: company_id(),
        legal_name: "Synthetic Pipeline LP".into(),
        aliases: BTreeSet::from(["Synthetic Former Name LP".into()]),
        kind: CompanyKind::Partnership,
        valid: interval(0, 1000),
        evidence: refs.clone(),
        admission: admission(4),
    })
    .unwrap();
    let respondent = JurisdictionalRespondent::from_admitted(JurisdictionalRespondentSpec {
        world: world(),
        cid: cid(),
        company: company_id(),
        forms: BTreeSet::from([FilingForm::Form2]),
        valid: interval(0, 1000),
        evidence: refs.clone(),
        admission: admission(5),
    })
    .unwrap();
    let link = IdentifierLink::from_admitted(LinkSpec {
        world: world(),
        identifier: cid(),
        entity,
        valid: interval(0, 1000),
        method: MatchMethod::IssuerExact {
            evidence: evidence.id(),
        },
        evidence: refs,
        admission: admission(6),
    })
    .unwrap();
    Panel {
        selection,
        evidence,
        company,
        respondent,
        link,
        query: CrosswalkQuery {
            identifier: cid(),
            valid_at: time(50),
            cut: cut(10, 100),
            require_link: None,
        },
    }
}
impl Panel {
    fn history(&self) -> CrosswalkHistory {
        CrosswalkHistory::from_admitted(
            decision_scope(),
            vec![self.company.clone()],
            vec![],
            vec![self.respondent.clone()],
            vec![self.evidence.clone()],
            vec![self.link.clone()],
            vec![],
        )
        .unwrap()
    }
}

#[test]
fn an_actual_filing_selection_binds_cid_company_respondent_and_explanation() {
    let panel = panel(Label::public(), FilingReadMode::Operational);
    let reader = reader(true, Label::public());
    let history = panel.history();
    let cached = visible(history.get(&panel.query, &Label::public(), &reader.context()));
    let view = visible(cached.project(&reader.context()));
    let joined = visible(cached.join(0.98, &reader.context()));
    assert_eq!(joined.identifier(), &cid());
    assert_eq!(joined.entity(), &EntityRef::Company(company_id()));
    assert_eq!(joined.confidence().get(), 1.0);
    assert_eq!(view.candidates()[0].state(), LinkState::Known);
    assert_eq!(view.companies()[0].legal_name, "Synthetic Pipeline LP");
    assert_eq!(
        view.respondents()[0].forms,
        BTreeSet::from([FilingForm::Form2])
    );
    assert_eq!(
        joined.evidence()[0].raw_sha256,
        panel.selection.fact().source_sha256()
    );
    assert!(
        matches!(&joined.evidence()[0].locator, EvidenceLocator::Filing(id) if id == panel.selection.fact().id())
    );
    let explained = visible(history.explain(
        panel.link.id(),
        time(50),
        cut(10, 100),
        &Label::public(),
        &reader.context(),
    ));
    assert_eq!(
        visible(explained.project(&reader.context())).candidates()[0].id(),
        panel.link.id()
    );
}
#[test]
fn original_scope_must_match_context_principal_policy_and_world() {
    let panel = panel(Label::public(), FilingReadMode::Operational);
    for field in 0..4 {
        let mut wrong = decision_scope();
        match field {
            0 => wrong.context = scope("another-context"),
            1 => wrong.principal = scope("another-original-decider"),
            2 => wrong.observation_policy = digest("another original policy"),
            _ => wrong.world = WorldId::parse("shp.other").unwrap(),
        }
        assert!(
            CrosswalkHistory::from_admitted(
                wrong,
                vec![panel.company.clone()],
                vec![],
                vec![panel.respondent.clone()],
                vec![panel.evidence.clone()],
                vec![panel.link.clone()],
                vec![]
            )
            .is_err()
        );
    }
}
#[test]
fn historical_reconstructions_and_later_original_selection_cuts_cannot_join_operationally() {
    let reader = reader(true, Label::public());
    let reconstructed = panel(Label::public(), FilingReadMode::HistoricalPublic);
    assert_eq!(
        refusal(reconstructed.history().join(
            &reconstructed.query,
            0.98,
            &Label::public(),
            &reader.context()
        )),
        208
    );
    let operational = panel(Label::public(), FilingReadMode::Operational);
    for cut in [cut(5, 100), cut(10, 19)] {
        let mut query = operational.query.clone();
        query.cut = cut;
        query.require_link = Some(operational.link.id());
        assert_eq!(
            refusal(
                operational
                    .history()
                    .get(&query, &Label::public(), &reader.context())
            ),
            208
        );
    }
    // A selected receipt bound to a later cut cannot have been referenced by
    // a company/link recorded earlier, even if the underlying fact is old.
    let later_receipt = panel_from_selection(selected(
        Label::public(),
        FilingReadMode::Operational,
        cut(10, 100),
    ));
    let mut late_query = later_receipt.query.clone();
    late_query.cut = cut(20, 200);
    assert_eq!(
        refusal(
            later_receipt
                .history()
                .get(&late_query, &Label::public(), &reader.context())
        ),
        208
    );
}

#[test]
fn respondent_form_coverage_requires_the_actual_matching_filing_selection() {
    let panel = panel(Label::public(), FilingReadMode::Operational);
    let reader = reader(true, Label::public());
    let wrong_form = JurisdictionalRespondent::from_admitted(JurisdictionalRespondentSpec {
        world: world(),
        cid: cid(),
        company: company_id(),
        forms: BTreeSet::from([FilingForm::Form2, FilingForm::Form6]),
        valid: interval(0, 1000),
        evidence: BTreeSet::from([panel.evidence.id()]),
        admission: admission(5),
    })
    .unwrap();
    let history = CrosswalkHistory::from_admitted(
        decision_scope(),
        vec![panel.company.clone()],
        vec![],
        vec![wrong_form],
        vec![panel.evidence.clone()],
        vec![panel.link.clone()],
        vec![],
    )
    .unwrap();
    assert_eq!(
        refusal(history.get(&panel.query, &Label::public(), &reader.context())),
        246
    );
}

#[test]
fn a_source_receipt_overlapping_the_original_admission_interval_does_not_prove_chronology() {
    let panel = panel(Label::public(), FilingReadMode::Operational);
    let reader = reader(true, Label::public());
    let mut origin = admission(6);
    origin.available_to_decider =
        AvailabilityTime::Supported(SupportedTime::new(time(15), time(25)).unwrap());
    let link = IdentifierLink::from_admitted(LinkSpec {
        world: world(),
        identifier: cid(),
        entity: EntityRef::Company(company_id()),
        valid: interval(0, 1000),
        method: MatchMethod::IssuerExact {
            evidence: panel.evidence.id(),
        },
        evidence: BTreeSet::from([panel.evidence.id()]),
        admission: origin,
    })
    .unwrap();
    let history = CrosswalkHistory::from_admitted(
        decision_scope(),
        vec![panel.company.clone()],
        vec![],
        vec![panel.respondent.clone()],
        vec![panel.evidence.clone()],
        vec![link],
        vec![],
    )
    .unwrap();
    // The source selection is known at20. The derived link may have been
    // admitted at15, so a query at100 cannot turn the overlap into proof.
    assert_eq!(
        refusal(history.get(&panel.query, &Label::public(), &reader.context())),
        208
    );
}
#[test]
fn original_filing_grants_and_labels_cannot_be_replaced_by_crosswalk_metadata() {
    let confidential =
        Label::new([Restriction::ShipperConfidential(scope("private-filer"))]).unwrap();
    let panel = panel(confidential.clone(), FilingReadMode::Operational);
    let allowed = reader(true, confidential);
    let public = reader(true, Label::public());
    let revoked = reader(
        false,
        Label::new([Restriction::ShipperConfidential(scope("private-filer"))]).unwrap(),
    );
    let cached = visible(
        panel
            .history()
            .get(&panel.query, &Label::public(), &allowed.context()),
    );
    assert!(matches!(
        cached.project(&public.context()).unwrap(),
        Projected::NotFound
    ));
    assert!(matches!(
        cached.join(0.98, &public.context()).unwrap(),
        Projected::NotFound
    ));
    assert_eq!(refusal(cached.join(0.98, &revoked.context())), 344);
    for form in [DisclosureForm::Identifier, DisclosureForm::Log] {
        let mut narrowed = reader(
            true,
            Label::new([Restriction::ShipperConfidential(scope("private-filer"))]).unwrap(),
        );
        narrowed.usage.form = form;
        assert_eq!(refusal(cached.project(&narrowed.context())), 344);
    }
}
#[test]
fn later_entity_or_respondent_metadata_cannot_repair_an_original_link_prerequisite() {
    let panel = panel(Label::public(), FilingReadMode::Operational);
    let reader = reader(true, Label::public());
    for late_company in [true, false] {
        for late_sequence in [true, false] {
            let mut later = admission(if late_sequence { 7 } else { 4 });
            if !late_sequence {
                later.available_to_decider =
                    AvailabilityTime::Supported(SupportedTime::new(time(20), time(25)).unwrap());
            }
            let company = if late_company {
                Company::from_admitted(CompanySpec {
                    world: world(),
                    id: company_id(),
                    legal_name: "Synthetic Pipeline LP".into(),
                    aliases: BTreeSet::new(),
                    kind: CompanyKind::Partnership,
                    valid: interval(0, 1000),
                    evidence: BTreeSet::from([panel.evidence.id()]),
                    admission: later.clone(),
                })
                .unwrap()
            } else {
                panel.company.clone()
            };
            let respondent = if late_company {
                panel.respondent.clone()
            } else {
                JurisdictionalRespondent::from_admitted(JurisdictionalRespondentSpec {
                    world: world(),
                    cid: cid(),
                    company: company_id(),
                    forms: BTreeSet::from([FilingForm::Form2]),
                    valid: interval(0, 1000),
                    evidence: BTreeSet::from([panel.evidence.id()]),
                    admission: later,
                })
                .unwrap()
            };
            let history = CrosswalkHistory::from_admitted(
                decision_scope(),
                vec![company],
                vec![],
                vec![respondent],
                vec![panel.evidence.clone()],
                vec![panel.link.clone()],
                vec![],
            )
            .unwrap();
            // Both the entity and Form2 coverage exist by the query cut. They
            // must already have existed by the link's original seq6/time20;
            // uncertain availability through25 is insufficient for that proof.
            assert_eq!(
                refusal(history.join(&panel.query, 0.98, &Label::public(), &reader.context())),
                208
            );
        }
    }
}
#[test]
fn later_aliases_of_the_same_company_leave_an_old_cut_bit_identical() {
    let panel = panel(Label::public(), FilingReadMode::Operational);
    let reader = reader(true, Label::public());
    let old = panel.history();
    let before = visible(
        visible(old.get(&panel.query, &Label::public(), &reader.context()))
            .project(&reader.context()),
    );
    let alias = Company::from_admitted(CompanySpec {
        world: world(),
        id: company_id(),
        legal_name: "Synthetic Pipeline LP".into(),
        aliases: BTreeSet::from(["A later reported alias".into()]),
        kind: CompanyKind::Partnership,
        valid: interval(0, 1000),
        evidence: BTreeSet::from([panel.evidence.id()]),
        admission: admission(11),
    })
    .unwrap();
    let new = old
        .append_admitted(vec![alias], vec![], vec![], vec![], vec![], vec![])
        .unwrap();
    let after = visible(
        visible(new.get(&panel.query, &Label::public(), &reader.context()))
            .project(&reader.context()),
    );
    assert_eq!(before.fingerprint(), after.fingerprint());
    assert_eq!(before.companies().len(), after.companies().len());
    let mut newer = panel.query.clone();
    newer.cut = cut(11, 100);
    let current = visible(
        visible(new.get(&newer, &Label::public(), &reader.context())).project(&reader.context()),
    );
    assert_eq!(current.companies().len(), 2);
    assert!(
        old.append_admitted(
            vec![panel.company.clone()],
            vec![],
            vec![],
            vec![],
            vec![],
            vec![]
        )
        .is_err()
    );
}
