//! Real disclosure-boundary composition over synthetic admitted source records.
//! This is neither an official capture fixture nor a calibration qualification.
use fpline_claim::*;
use fpline_core::{Digest, RuntimeId, WorldId, hash::hash};
use fpline_crosswalk::{
    history::*,
    identity::{self, *},
};
use fpline_time::{
    AvailabilityTime, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource,
};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
};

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
    WorldId::parse("shp.crosswalk-composition").unwrap()
}
fn sha(byte: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&byte.repeat(32)).unwrap()
}
fn sha_digest(value: SourceSha256) -> Digest {
    Digest::from_bytes(*value.as_bytes())
}
fn original_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: world(),
        context: scope("original-context"),
        principal: scope("original-decider"),
        observation_policy: digest("original observation policy"),
    }
}
fn cut(sequence: u64, at: i64) -> QueryCut {
    QueryCut::new(
        RuntimeId::parse("anc_composition").unwrap(),
        sequence,
        time(at),
    )
    .unwrap()
}
fn confidential() -> Label {
    Label::new([Restriction::ShipperConfidential(scope("private-crosswalk"))]).unwrap()
}
fn right(source: Digest) -> SourceRights {
    SourceRights {
        source,
        terms: digest("synthetic explicit source terms"),
    }
}
fn admission(name: &str, sequence: u64, label: Label, sources: &[Digest]) -> FilingAdmission {
    FilingAdmission {
        sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(time(10)),
        witness: digest(&format!("synthetic admission {name}")),
        restrictions: SourceRestrictions {
            label,
            rights: RightsManifest::new(sources.iter().copied().map(right)).unwrap(),
        },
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
fn reader(
    sources: &BTreeSet<SourceRights>,
    omitted: Option<SourceRights>,
    compartments: Label,
) -> Reader {
    let viewer = ViewerContext::from_resolved(
        world(),
        Recipient::Principal(scope("current-reader")),
        scope("current-review"),
        time(500),
    );
    let venue = DisclosureVenue::Internal(scope("review"));
    let grants = sources
        .iter()
        .filter(|source| Some(**source) != omitted)
        .enumerate()
        .map(|(index, source)| RightsGrant {
            id: scope(&format!("grant-{index}")),
            source: *source,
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
        })
        .collect();
    let entitlement = EntitlementGrant {
        id: scope("compartments"),
        principal: scope("current-reader"),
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
            sources: sources
                .iter()
                .copied()
                .map(|source| (source, SourceUse::default()))
                .collect(),
        },
    }
}
fn visible<T>(result: Result<Projected<Result<T, CrosswalkError>>, ClaimError>) -> T {
    match result {
        Ok(Projected::Visible(Ok(value))) => value,
        _ => panic!("expected complete authorized projection"),
    }
}
fn refusal<T>(result: Result<Projected<Result<T, CrosswalkError>>, ClaimError>) -> u16 {
    match result {
        Ok(Projected::Visible(Err(error))) => error.refusal_code().unwrap(),
        Err(ClaimError::Refused(error)) => error.code.number(),
        _ => panic!("expected refusal"),
    }
}
struct Fixture {
    companies: Vec<Company>,
    evidence: Vec<identity::Evidence>,
    links: Vec<IdentifierLink>,
    sources: BTreeSet<SourceRights>,
    query: CrosswalkQuery,
    original_scope: FilingDecisionScope,
}
impl Fixture {
    fn new(identifier: &str) -> Self {
        Self {
            companies: Vec::new(),
            evidence: Vec::new(),
            links: Vec::new(),
            sources: BTreeSet::new(),
            query: CrosswalkQuery {
                identifier: Identifier::new(IdentifierScheme::CerCompanyName, identifier).unwrap(),
                valid_at: time(50),
                cut: cut(10, 100),
                require_link: None,
            },
            original_scope: original_scope(),
        }
    }
    fn add(&mut self, name: &str, entity: u8, label: Label) -> Digest {
        let company = CompanyId::parse(&format!("00000000-0000-4000-8000-{entity:012x}")).unwrap();
        let entity = EntityRef::Company(company.clone());
        let pins = [sha_digest(sha("11")), digest(name), sha_digest(sha("22"))];
        self.sources.extend(pins.into_iter().map(right));
        let evidence = identity::Evidence::from_snapshot(
            SnapshotRow::from_admitted(SnapshotRowSpec {
                world: world(),
                grain: SourceGrain::CerCompany,
                source_key: scope(name),
                url: format!("https://example.invalid/{name}"),
                retrieved_at: time(10),
                raw_sha256: sha("11"),
                content_digest: digest(name),
                schema_sha256: sha("22"),
                parser: FilingExtraction {
                    parser: scope("synthetic-parser"),
                    parser_version: scope("1"),
                },
                locator: RowLocator {
                    table: "synthetic-companies".into(),
                    row: name.into(),
                    column: "identifier".into(),
                },
                valid: interval(0, 1000),
                admission: admission(name, 1, label, &pins),
                manifest: None,
                issuer_assertion: Some(IssuerAssertion {
                    identifier: self.query.identifier.clone(),
                    entity: entity.clone(),
                }),
            })
            .unwrap(),
        );
        let refs = BTreeSet::from([evidence.id()]);
        self.companies.push(
            Company::from_admitted(CompanySpec {
                world: world(),
                id: company,
                legal_name: format!("Synthetic {name}"),
                aliases: BTreeSet::new(),
                kind: CompanyKind::PipelineCompany,
                valid: interval(0, 1000),
                evidence: refs.clone(),
                admission: admission(&format!("company-{name}"), 2, Label::public(), &[]),
            })
            .unwrap(),
        );
        let link = IdentifierLink::from_admitted(LinkSpec {
            world: world(),
            identifier: self.query.identifier.clone(),
            entity,
            valid: interval(0, 1000),
            method: MatchMethod::IssuerExact {
                evidence: evidence.id(),
            },
            evidence: refs,
            admission: admission(&format!("link-{name}"), 3, Label::public(), &[]),
        })
        .unwrap();
        let id = link.id();
        self.evidence.push(evidence);
        self.links.push(link);
        id
    }
    fn read(&self, sender: &Label, reader: &Reader) -> CrosswalkRead {
        let history = CrosswalkHistory::from_admitted(
            self.original_scope.clone(),
            self.companies.clone(),
            vec![],
            vec![],
            self.evidence.clone(),
            self.links.clone(),
            vec![],
        )
        .unwrap();
        visible(history.get(&self.query, sender, &reader.context()))
    }
}

#[test]
fn aggregate_views_preserve_original_metadata_order_and_required_link() {
    let mut first = Fixture::new("Synthetic CER A");
    let required = first.add("a-first", 1, Label::public());
    first.add("a-second", 1, Label::public());
    first.query.require_link = Some(required);
    let mut second = Fixture::new("Synthetic CER B");
    second.add("b", 2, Label::public());
    second.original_scope.context = scope("another-original-context");
    second.original_scope.principal = scope("another-original-decider");
    second.original_scope.observation_policy = digest("another original policy");
    second.query.cut = cut(11, 110);
    second.query.valid_at = time(60);
    let sources = first.sources.union(&second.sources).copied().collect();
    let reader = reader(&sources, None, Label::public());
    let a = first.read(&Label::public(), &reader);
    let b = second.read(&Label::public(), &reader);
    let decisions = visible(project_crosswalk_calculation(
        &world(),
        &[&a, &b],
        &[],
        &[],
        &Label::public(),
        &reader.context(),
        |views| {
            assert_eq!(views.len(), 2);
            for (view, fixture) in views.iter().zip([&first, &second]) {
                assert_eq!(view.view().scope(), &fixture.original_scope);
                assert_eq!(view.view().cut(), &fixture.query.cut);
                assert_eq!(view.view().valid_at(), fixture.query.valid_at);
                assert_eq!(view.view().identifier(), &fixture.query.identifier);
            }
            views
                .iter()
                .map(|view| view.join(0.98))
                .collect::<Result<Vec<_>, _>>()
        },
    ));
    assert_eq!(decisions[0].links(), &BTreeSet::from([required]));
    for (decision, fixture) in decisions.iter().zip([&first, &second]) {
        assert_eq!(decision.scope(), &fixture.original_scope);
        assert_eq!(decision.cut(), &fixture.query.cut);
        assert_eq!(decision.valid_at(), fixture.query.valid_at);
    }
    // The aggregate guard does not quietly merge original contexts. A domain
    // callback has the exact metadata needed to refuse a mixed calculation.
    assert!(matches!(
        project_crosswalk_calculation(
            &world(),
            &[&a, &b],
            &[],
            &[],
            &Label::public(),
            &reader.context(),
            |views| {
                if views[0].view().scope() != views[1].view().scope() {
                    Err::<(), _>(CrosswalkError::Invalid("mixed original scopes"))
                } else {
                    Ok(())
                }
            }
        )
        .unwrap(),
        Projected::Visible(Err(CrosswalkError::Invalid("mixed original scopes")))
    ));
}

#[test]
fn a_hidden_losing_candidate_suppresses_other_reads_conflict_and_domain_diagnostics() {
    let mut conflict = Fixture::new("Conflicted public identity");
    conflict.add("conflict-a", 1, Label::public());
    conflict.add("conflict-b", 2, Label::public());
    let mut private = Fixture::new("Identity with private competitor");
    private.add("visible-candidate", 3, Label::public());
    private.add("private-loser", 4, confidential());
    let sources = conflict.sources.union(&private.sources).copied().collect();
    let authorized = reader(&sources, None, confidential());
    let public = reader(&sources, None, Label::public());
    let a = conflict.read(&Label::public(), &authorized);
    let b = private.read(&Label::public(), &authorized);
    assert_eq!(refusal(a.join(0.98, &public.context())), 248);
    for reads in [[&a, &b], [&b, &a]] {
        let called = Cell::new(false);
        let result = project_crosswalk_calculation(
            &world(),
            &reads,
            &[],
            &[],
            &Label::public(),
            &public.context(),
            |views| {
                called.set(true);
                views[0].join(0.98)
            },
        )
        .unwrap();
        assert!(matches!(result, Projected::NotFound));
        assert!(!called.get());
    }
    let admitted = visible(project_crosswalk_calculation(
        &world(),
        &[&a, &b],
        &[],
        &[],
        &Label::public(),
        &authorized.context(),
        |views| {
            Ok::<_, CrosswalkError>(
                views
                    .iter()
                    .map(|view| view.join(0.98).unwrap_err().refusal_code().unwrap())
                    .collect::<Vec<_>>(),
            )
        },
    ));
    assert_eq!(admitted, vec![248, 248]);
}

fn filing_right() -> SourceRights {
    right(sha_digest(sha("33")))
}
fn selected_filing(label: Label) -> FilingSelection {
    let source = sha("33");
    let restrictions = SourceRestrictions {
        label: label.clone(),
        rights: RightsManifest::new([filing_right()]).unwrap(),
    };
    let act = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: scope("filer"),
            role: scope("officer"),
            world: world(),
            at: time(5),
            receipt: digest("synthetic filing act"),
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(time(5)),
    )
    .unwrap();
    let legal = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer: Issuer::Transporter(scope("C001060")),
            instrument: LegalInstrument {
                identity: scope("form6"),
                version: scope("1"),
                locator: "synthetic filing".into(),
            },
            act,
            payload: LegalPayload::clause("synthetic official-source input".into(), source)
                .unwrap(),
            time: LegalTime::new(
                SupportedTime::at(time(5)),
                interval(0, 1000),
                AvailabilityTime::at(time(6)),
                TimeEvidence::new(TimeSource::Filing, time(6), Some(0)).unwrap(),
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Nga4,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([source]),
                ..RecordProvenance::default()
            },
            input_restrictions: BTreeMap::from([(
                RecordInputId::Source(source),
                restrictions.clone(),
            )]),
            confidentiality: label.clone(),
            rights: RightsManifest::new([filing_right()]).unwrap(),
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .unwrap();
    let cell = FilingCell {
        respondent: FilingRespondent::Cid(scope("C001060")),
        form: FilingForm::Form6,
        period: FilingPeriod::Duration(interval(0, 1000)),
        locator: FilingLocator::PageLine {
            page: "700".into(),
            line: "9".into(),
            column: Some("current".into()),
        },
    };
    let parser = FilingExtraction {
        parser: scope("synthetic-form6-parser"),
        parser_version: scope("1"),
    };
    let fact = FilingFact::from_admitted_act(
        FilingFactSpec {
            world: world(),
            key: FilingKey {
                cell: cell.clone(),
                vintage: FilingVintage::OriginallyFiled,
            },
            filing_id: scope("form6"),
            value: FilingValue::nil(scope("not-numeric-test-input")),
            publication_time: AvailabilityTime::at(time(6)),
            raw_token: "nil".into(),
            source_sha256: source,
            extraction: parser.clone(),
            confidentiality: label.clone(),
            rights: RightsManifest::new([filing_right()]).unwrap(),
            existence: Existence::ContentOnly,
        },
        &legal,
        &restrictions,
        &Label::public(),
    )
    .unwrap();
    let mut admitted = admission("filing", 1, label.clone(), &[sha_digest(source)]);
    admitted.available_to_decider = AvailabilityTime::at(time(10));
    let history = FilingHistory::from_admitted(
        original_scope(),
        vec![AdmittedFilingFact {
            fact,
            admission: admitted,
            public_proof: Some(FilingPublicationProof {
                public_at: SupportedTime::at(time(6)),
                source_sha256: source,
                witness: digest("independent synthetic public posting"),
                restrictions,
            }),
        }],
        vec![],
        vec![],
    )
    .unwrap();
    let reader = reader(&BTreeSet::from([filing_right()]), None, label);
    let query = FilingQuery {
        cell,
        policy: Some(FilingVintagePolicy::AsOriginallyFiled),
        cut: cut(10, 100),
        parser,
        mode: FilingReadMode::Operational,
        require_fact: None,
    };
    match history.project(&query, &reader.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection,
        _ => panic!("actual synthetic filing selection must be admitted"),
    }
}

#[test]
fn every_projection_rechecks_crosswalk_filings_and_additional_mapping_rights_together() {
    let mut fixture = Fixture::new("Synthetic CER with filing");
    fixture.add("rights-row", 1, Label::public());
    let filing = selected_filing(Label::public());
    let mapping_right = right(digest("mapping authority"));
    let mapping = SourceRestrictions {
        label: Label::public(),
        rights: RightsManifest::new([mapping_right]).unwrap(),
    };
    let mut sources = fixture.sources.clone();
    sources.extend([filing_right(), mapping_right]);
    let authorized = reader(&sources, None, Label::public());
    let read = fixture.read(&Label::public(), &authorized);
    let before = visible(project_crosswalk_calculation(
        &world(),
        &[&read],
        &[&filing],
        &[&mapping],
        &Label::public(),
        &authorized.context(),
        |views| views[0].join(0.98),
    ));
    for revoked in [right(digest("rights-row")), filing_right(), mapping_right] {
        let reader = reader(&sources, Some(revoked), Label::public());
        let called = Cell::new(false);
        let result = project_crosswalk_calculation(
            &world(),
            &[&read],
            &[&filing],
            &[&mapping],
            &Label::public(),
            &reader.context(),
            |views| {
                called.set(true);
                views[0].join(0.98)
            },
        );
        assert_eq!(refusal(result), 344);
        assert!(!called.get());
    }
    let after = visible(project_crosswalk_calculation(
        &world(),
        &[&read],
        &[&filing],
        &[&mapping],
        &Label::public(),
        &authorized.context(),
        |views| views[0].join(0.98),
    ));
    assert_eq!(before.fingerprint(), after.fingerprint());
}

#[test]
fn hidden_extra_filing_and_mapping_suppress_before_identity_diagnostics() {
    let mut fixture = Fixture::new("Conflicted identity with hidden extra");
    fixture.add("public-a", 1, Label::public());
    fixture.add("public-b", 2, Label::public());
    let filing = selected_filing(confidential());
    let mapping_right = right(digest("hidden mapping"));
    let mapping = SourceRestrictions {
        label: confidential(),
        rights: RightsManifest::new([mapping_right]).unwrap(),
    };
    let mut sources = fixture.sources.clone();
    sources.extend([filing_right(), mapping_right]);
    let allowed = reader(&sources, None, confidential());
    let public = reader(&sources, None, Label::public());
    let read = fixture.read(&Label::public(), &allowed);
    for (filings, sources) in [(vec![&filing], vec![]), (vec![], vec![&mapping])] {
        let called = Cell::new(false);
        let result = project_crosswalk_calculation(
            &world(),
            &[&read],
            &filings,
            &sources,
            &Label::public(),
            &public.context(),
            |views| {
                called.set(true);
                views[0].join(0.98)
            },
        )
        .unwrap();
        assert!(matches!(result, Projected::NotFound));
        assert!(!called.get());
    }
}

#[test]
fn cached_and_outer_sender_taint_and_typed_form_remain_monotone() {
    let mut fixture = Fixture::new("Synthetic sender identity");
    fixture.add("sender-row", 1, Label::public());
    let allowed = reader(&fixture.sources, None, confidential());
    let public = reader(&fixture.sources, None, Label::public());
    let private_read = fixture.read(&confidential(), &allowed);
    let public_read = fixture.read(&Label::public(), &public);
    for (read, sender) in [
        (&private_read, Label::public()),
        (&public_read, confidential()),
    ] {
        let called = Cell::new(false);
        let result = project_crosswalk_calculation(
            &world(),
            &[read],
            &[],
            &[],
            &sender,
            &public.context(),
            |views| {
                called.set(true);
                views[0].join(0.98)
            },
        )
        .unwrap();
        assert!(matches!(result, Projected::NotFound));
        assert!(!called.get());
    }
    for form in [DisclosureForm::Identifier, DisclosureForm::Log] {
        let mut narrowed = reader(&fixture.sources, None, confidential());
        narrowed.usage.form = form;
        let called = Cell::new(false);
        assert_eq!(
            refusal(project_crosswalk_calculation(
                &world(),
                &[&private_read],
                &[],
                &[],
                &Label::public(),
                &narrowed.context(),
                |views| {
                    called.set(true);
                    views[0].join(0.98)
                }
            )),
            344
        );
        assert!(!called.get());
    }
}

#[test]
fn wrong_world_and_aggregate_bounds_suppress_while_empty_identity_inputs_stay_explicit() {
    let mut fixture = Fixture::new("Bounded identity");
    fixture.add("bound-row", 1, Label::public());
    let reader = reader(&fixture.sources, None, Label::public());
    let read = fixture.read(&Label::public(), &reader);
    let called = Cell::new(false);
    let wrong = WorldId::parse("shp.other").unwrap();
    assert!(matches!(
        project_crosswalk_calculation(
            &wrong,
            &[&read],
            &[],
            &[],
            &Label::public(),
            &reader.context(),
            |views| {
                called.set(true);
                views[0].join(0.98)
            }
        )
        .unwrap(),
        Projected::NotFound
    ));
    assert!(!called.get());
    let source = SourceRestrictions {
        label: Label::public(),
        rights: RightsManifest::new([]).unwrap(),
    };
    let excessive = vec![&source; MAX_RECORD_ITEMS + 1];
    assert!(matches!(
        project_crosswalk_calculation(
            &world(),
            &[],
            &[],
            &excessive,
            &Label::public(),
            &reader.context(),
            |_| {
                called.set(true);
                Ok::<_, CrosswalkError>(())
            }
        )
        .unwrap(),
        Projected::NotFound
    ));
    assert!(!called.get());
    // Each read contributes its snapshot, entity and link admissions even when
    // the caller repeats a cached handle. The flattened bound also applies.
    let excessive_reads = vec![&read; MAX_RECORD_ITEMS / 3 + 1];
    assert!(matches!(
        project_crosswalk_calculation(
            &world(),
            &excessive_reads,
            &[],
            &[],
            &Label::public(),
            &reader.context(),
            |_| {
                called.set(true);
                Ok::<_, CrosswalkError>(())
            },
        )
        .unwrap(),
        Projected::NotFound
    ));
    assert!(!called.get());
    // No identity input grants a join. The owning domain can keep a protected
    // incomplete record instead of silently deleting its roster row.
    assert_eq!(
        refusal(project_crosswalk_calculation(
            &world(),
            &[],
            &[],
            &[&source],
            &Label::public(),
            &reader.context(),
            |views| {
                assert!(views.is_empty());
                Err::<(), _>(CrosswalkError::NoProvenance)
            }
        )),
        246
    );
}
