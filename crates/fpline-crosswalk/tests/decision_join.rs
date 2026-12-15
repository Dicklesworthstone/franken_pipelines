//! Synthetic adversarial coverage of the complete identity decision boundary.
//! These fixtures do not qualify official capture or BD-073 calibration.
use fpline_claim::*;
use fpline_core::{Digest, RuntimeId, hash::hash};
use fpline_crosswalk::identity::Evidence;
use fpline_crosswalk::{history::*, identity::*, matching::*};
use fpline_time::{AvailabilityTime, Instant, TimeInterval};
use fpline_units::WorldId;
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
fn sha(byte: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&byte.repeat(32)).unwrap()
}
fn source_digest(value: SourceSha256) -> Digest {
    Digest::from_bytes(*value.as_bytes())
}
fn world() -> WorldId {
    WorldId::parse("shp.crosswalkadversarial").unwrap()
}
fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: world(),
        context: scope("synthetic-crosswalk-decision"),
        principal: scope("reviewer"),
        observation_policy: digest("synthetic identity observation policy"),
    }
}
fn company(last: char) -> CompanyId {
    CompanyId::parse(&format!("00000000-0000-4000-8000-00000000000{last}")).unwrap()
}
fn key_point(last: char) -> KeyPointId {
    KeyPointId::parse(&format!("10000000-0000-4000-8000-00000000000{last}")).unwrap()
}
fn identifier(scheme: IdentifierScheme, value: &str) -> Identifier {
    Identifier::new(scheme, value.to_owned()).unwrap()
}
fn internal() -> Label {
    Label::new([Restriction::Internal]).unwrap()
}
fn hidden() -> Label {
    Label::new([Restriction::ShipperConfidential(scope(
        "private-identity-source",
    ))])
    .unwrap()
}
fn rights(source: Digest) -> SourceRights {
    SourceRights {
        source,
        terms: digest("synthetic crosswalk source terms"),
    }
}
fn admission(name: &str, sequence: u64, sources: &[Digest]) -> FilingAdmission {
    FilingAdmission {
        sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(time(20)),
        witness: digest(&format!("synthetic admission {name}")),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new(sources.iter().copied().map(rights)).unwrap(),
        },
    }
}
fn manifest_spec() -> SnapshotManifestSpec {
    let source = digest("synthetic independent snapshot manifest");
    let review_source = digest("synthetic independent snapshot review");
    SnapshotManifestSpec {
        source,
        opid_sha256: sha("11"),
        county_mileage_sha256: sha("22"),
        eia176_company_sha256: sha("33"),
        vintage: scope("synthetic-2025-01"),
        admission: admission("manifest", 1, &[source]),
        review_source,
        review_admission: admission("manifest-review", 2, &[review_source]),
    }
}
fn row_spec(name: &str, grain: SourceGrain, assertion: Option<IssuerAssertion>) -> SnapshotRowSpec {
    let manifest = manifest_spec();
    let raw_sha256 = match &grain {
        SourceGrain::PhmsaOpid => manifest.opid_sha256,
        SourceGrain::NpmsCountyMileage => manifest.county_mileage_sha256,
        SourceGrain::Eia176Company => manifest.eia176_company_sha256,
        _ => sha("55"),
    };
    let needs_manifest = matches!(
        &grain,
        SourceGrain::PhmsaOpid | SourceGrain::NpmsCountyMileage | SourceGrain::Eia176Company
    );
    let content_digest = digest(&format!("synthetic exact row {name}"));
    let schema_sha256 = sha("44");
    SnapshotRowSpec {
        world: world(),
        grain,
        source_key: scope(name),
        url: format!("https://example.invalid/synthetic-crosswalk/{name}"),
        retrieved_at: time(20),
        raw_sha256,
        content_digest,
        schema_sha256,
        parser: FilingExtraction {
            parser: scope("synthetic-snapshot-parser"),
            parser_version: scope("1"),
        },
        locator: RowLocator {
            table: "synthetic-issuer-table".into(),
            row: name.into(),
            column: "identifier".into(),
        },
        valid: interval(0, 1000),
        admission: admission(
            name,
            3,
            &[
                source_digest(raw_sha256),
                content_digest,
                source_digest(schema_sha256),
            ],
        ),
        manifest: needs_manifest.then(|| SnapshotManifest::from_admitted(manifest).unwrap()),
        issuer_assertion: assertion,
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
    sources: BTreeSet<SourceRights>,
    omitted: Option<SourceRights>,
    compartments: Label,
) -> Reader {
    let viewer = ViewerContext::from_resolved(
        world(),
        Recipient::Principal(scope("reviewer")),
        scope("identity-review"),
        time(500),
    );
    let venue = DisclosureVenue::Internal(scope("private-identity-review"));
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
            forms: BTreeSet::from([DisclosureForm::TypedValue]),
            fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity: interval(0, 1000),
        })
        .collect();
    let entitlement = EntitlementGrant {
        id: scope("internal-review"),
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
            sources: sources
                .into_iter()
                .map(|source| (source, SourceUse::default()))
                .collect(),
        },
    }
}
#[derive(Clone, Default)]
struct Panel {
    companies: Vec<Company>,
    points: Vec<KeyPoint>,
    respondents: Vec<JurisdictionalRespondent>,
    evidence: Vec<Evidence>,
    links: Vec<IdentifierLink>,
    events: Vec<LinkEvent>,
    sources: BTreeSet<SourceRights>,
}
impl Panel {
    fn remember(&mut self, admitted: &FilingAdmission) {
        self.sources
            .extend(admitted.restrictions.rights.sources().iter().copied());
    }
    fn add_evidence(&mut self, spec: SnapshotRowSpec) -> Digest {
        self.remember(&spec.admission);
        if spec.manifest.is_some() {
            let manifest = manifest_spec();
            self.remember(&manifest.admission);
            self.remember(&manifest.review_admission);
        }
        let evidence = Evidence::from_snapshot(SnapshotRow::from_admitted(spec).unwrap());
        let id = evidence.id();
        self.evidence.push(evidence);
        id
    }
    fn add_entity(
        &mut self,
        name: &str,
        entity: EntityRef,
        evidence: Digest,
        sequence: u64,
        available: i64,
    ) {
        let mut admitted = admission(
            &format!("entity-{name}"),
            sequence,
            &[digest(&format!("entity source {name}"))],
        );
        admitted.available_to_decider = AvailabilityTime::at(time(available));
        self.remember(&admitted);
        match entity {
            EntityRef::Company(id) => self.companies.push(
                Company::from_admitted(CompanySpec {
                    world: world(),
                    id,
                    legal_name: format!("Synthetic {name} Company"),
                    aliases: BTreeSet::new(),
                    kind: CompanyKind::PipelineCompany,
                    valid: interval(0, 1000),
                    evidence: BTreeSet::from([evidence]),
                    admission: admitted,
                })
                .unwrap(),
            ),
            EntityRef::KeyPoint(id) => self.points.push(
                KeyPoint::from_admitted(KeyPointSpec {
                    world: world(),
                    id,
                    name: format!("Synthetic {name} Point"),
                    valid: interval(0, 1000),
                    evidence: BTreeSet::from([evidence]),
                    admission: admitted,
                })
                .unwrap(),
            ),
        }
    }
    fn add_exact(
        &mut self,
        name: &str,
        identifier: Identifier,
        entity: EntityRef,
        grain: SourceGrain,
        admission_cut: (u64, i64),
        label: Label,
    ) -> Digest {
        let (sequence, available) = admission_cut;
        let mut source = row_spec(
            name,
            grain,
            Some(IssuerAssertion {
                identifier: identifier.clone(),
                entity: entity.clone(),
            }),
        );
        source.admission.sequence = sequence;
        source.admission.available_to_decider = AvailabilityTime::at(time(available));
        source.admission.restrictions.label = label;
        self.add_exact_source(name, source, identifier, entity, sequence, available)
    }
    fn add_exact_source(
        &mut self,
        name: &str,
        source: SnapshotRowSpec,
        identifier: Identifier,
        entity: EntityRef,
        sequence: u64,
        available: i64,
    ) -> Digest {
        let evidence = self.add_evidence(source);
        self.add_entity(name, entity.clone(), evidence, sequence, available);
        let mut admitted = admission(
            &format!("link-{name}"),
            sequence + 1,
            &[digest(&format!("link source {name}"))],
        );
        admitted.available_to_decider = AvailabilityTime::at(time(available));
        self.remember(&admitted);
        let link = IdentifierLink::from_admitted(LinkSpec {
            world: world(),
            identifier,
            entity,
            valid: interval(0, 1000),
            method: MatchMethod::IssuerExact { evidence },
            evidence: BTreeSet::from([evidence]),
            admission: admitted,
        })
        .unwrap();
        let id = link.id();
        self.links.push(link);
        id
    }
    fn add_event(
        &mut self,
        name: &str,
        kind: LinkEventKind,
        sequence: u64,
        available: i64,
        label: Label,
    ) -> SourceRights {
        let mut source = row_spec(name, SourceGrain::FercDbfRespondent, None);
        source.admission.sequence = sequence;
        source.admission.available_to_decider = AvailabilityTime::at(time(available));
        source.admission.restrictions.label = label;
        let right = rights(source.content_digest);
        let evidence = self.add_evidence(source);
        let mut admitted = admission(
            &format!("event-{name}"),
            sequence,
            &[digest(&format!("event source {name}"))],
        );
        admitted.available_to_decider = AvailabilityTime::at(time(available));
        self.remember(&admitted);
        self.events.push(
            LinkEvent::from_admitted(LinkEventSpec {
                world: world(),
                kind,
                valid: interval(0, 1000),
                evidence: BTreeSet::from([evidence]),
                admission: admitted,
            })
            .unwrap(),
        );
        right
    }
    fn history(&self) -> CrosswalkHistory {
        CrosswalkHistory::from_admitted(
            decision_scope(),
            self.companies.clone(),
            self.points.clone(),
            self.respondents.clone(),
            self.evidence.clone(),
            self.links.clone(),
            self.events.clone(),
        )
        .unwrap()
    }
    fn reader(&self) -> Reader {
        reader(self.sources.clone(), None, internal())
    }
    fn private_reader(&self) -> Reader {
        reader(
            self.sources.clone(),
            None,
            internal().join(&hidden()).unwrap(),
        )
    }
}
fn query(identifier: Identifier, sequence: u64, at: i64) -> CrosswalkQuery {
    CrosswalkQuery {
        identifier,
        valid_at: time(50),
        cut: QueryCut::new(
            RuntimeId::parse("anc_crosswalk-adversarial").unwrap(),
            sequence,
            time(at),
        )
        .unwrap(),
        require_link: None,
    }
}
fn visible<T>(result: Result<Projected<Result<T, CrosswalkError>>, ClaimError>) -> T {
    match result {
        Ok(Projected::Visible(Ok(value))) => value,
        _ => panic!("expected authorized identity result"),
    }
}
fn domain_error<T>(
    result: Result<Projected<Result<T, CrosswalkError>>, ClaimError>,
) -> CrosswalkError {
    match result {
        Ok(Projected::Visible(Err(error))) => error,
        _ => panic!("expected authorized crosswalk refusal"),
    }
}
fn rights_refusal<T>(result: Result<Projected<Result<T, CrosswalkError>>, ClaimError>) {
    assert!(matches!(
        result,
        Err(ClaimError::Refused(Refusal {
            code: RefusalCode::GrantConditionsExceeded,
            ..
        }))
    ));
}

#[test]
fn later_private_competitor_cannot_rewrite_an_earlier_pinned_join() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut before = Panel::default();
    before.add_exact(
        "original",
        identifier.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::PhmsaOpid,
        (3, 20),
        Label::public(),
    );
    let earlier = query(identifier.clone(), 10, 100);
    let before_reader = before.reader();
    let old = visible(before.history().join(
        &earlier,
        0.98,
        &Label::public(),
        &before_reader.context(),
    ));
    let mut after = before.clone();
    after.add_exact(
        "later-private",
        identifier,
        EntityRef::Company(company('2')),
        SourceGrain::PhmsaOpid,
        (11, 101),
        hidden(),
    );
    let after_reader = after.reader();
    let replay = visible(after.history().join(
        &earlier,
        0.98,
        &Label::public(),
        &after_reader.context(),
    ));
    assert_eq!(old.entity(), replay.entity());
    assert_eq!(old.fingerprint(), replay.fingerprint());
    assert_eq!(replay.confidence().get(), 1.0);
}

#[test]
fn later_first_entity_record_cannot_rewrite_missing_provenance_at_an_old_cut() {
    for (identifier, entity, grain) in [
        (
            identifier(IdentifierScheme::PhmsaOpid, "101"),
            EntityRef::Company(company('1')),
            SourceGrain::PhmsaOpid,
        ),
        (
            identifier(IdentifierScheme::CerKeyPoint, "Synthetic Border"),
            EntityRef::KeyPoint(key_point('1')),
            SourceGrain::CerKeyPoint,
        ),
    ] {
        let mut panel = Panel::default();
        panel.add_exact(
            "original-without-entity-record",
            identifier.clone(),
            entity.clone(),
            grain,
            (3, 20),
            Label::public(),
        );
        let original_evidence = panel.evidence[0].id();
        panel.companies.clear();
        panel.points.clear();
        let before = panel.history();
        let old_cut = query(identifier, 10, 100);
        let original_reader = panel.reader();
        assert_eq!(
            domain_error(before.get(&old_cut, &Label::public(), &original_reader.context(),))
                .refusal_code(),
            Some(246)
        );

        for (sequence, availability, label) in [
            (11, AvailabilityTime::at(time(20)), Label::public()),
            (11, AvailabilityTime::at(time(20)), hidden()),
            (5, AvailabilityTime::at(time(101)), Label::public()),
            (5, AvailabilityTime::at(time(101)), hidden()),
            (5, AvailabilityTime::Unknown, Label::public()),
            (5, AvailabilityTime::Unknown, hidden()),
        ] {
            let mut admitted = admission(
                "later-first-entity",
                sequence,
                &[digest("later first entity source")],
            );
            admitted.available_to_decider = availability;
            admitted.restrictions.label = label;
            let mut sources = panel.sources.clone();
            sources.extend(admitted.restrictions.rights.sources().iter().copied());
            let (companies, points) = match &entity {
                EntityRef::Company(id) => (
                    vec![
                        Company::from_admitted(CompanySpec {
                            world: world(),
                            id: id.clone(),
                            legal_name: "Synthetic Later Company".into(),
                            aliases: BTreeSet::new(),
                            kind: CompanyKind::PipelineCompany,
                            valid: interval(0, 1000),
                            evidence: BTreeSet::from([original_evidence]),
                            admission: admitted,
                        })
                        .unwrap(),
                    ],
                    vec![],
                ),
                EntityRef::KeyPoint(id) => (
                    vec![],
                    vec![
                        KeyPoint::from_admitted(KeyPointSpec {
                            world: world(),
                            id: id.clone(),
                            name: "Synthetic Later Point".into(),
                            valid: interval(0, 1000),
                            evidence: BTreeSet::from([original_evidence]),
                            admission: admitted,
                        })
                        .unwrap(),
                    ],
                ),
            };
            let after = before
                .append_admitted(companies, points, vec![], vec![], vec![], vec![])
                .unwrap();
            let current_reader = reader(sources, None, internal());
            // A later row is absent from this cut, even when its private label
            // would suppress the current reader. It cannot replace the old
            // missing-provenance result with a new 208, 221 or NotFound result.
            assert_eq!(
                domain_error(after.get(&old_cut, &Label::public(), &current_reader.context(),))
                    .refusal_code(),
                Some(246)
            );
            assert_eq!(
                domain_error(after.join(
                    &old_cut,
                    0.98,
                    &Label::public(),
                    &current_reader.context(),
                ))
                .refusal_code(),
                Some(246)
            );
        }
    }
}

#[test]
fn hidden_eligible_competitor_suppresses_the_entire_candidate_universe() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    panel.add_exact(
        "public",
        identifier.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::PhmsaOpid,
        (3, 20),
        Label::public(),
    );
    panel.add_exact(
        "private-competitor",
        identifier.clone(),
        EntityRef::Company(company('2')),
        SourceGrain::PhmsaOpid,
        (5, 30),
        hidden(),
    );
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let hidden_reader = panel.reader();
    assert!(matches!(
        history
            .get(&query, &Label::public(), &hidden_reader.context())
            .unwrap(),
        Projected::NotFound
    ));
    assert!(matches!(
        history
            .join(&query, 0.0, &Label::public(), &hidden_reader.context())
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = panel.private_reader();
    let read = visible(history.get(&query, &Label::public(), &allowed.context()));
    let view = visible(read.project(&allowed.context()));
    assert_eq!(view.candidates().len(), 2);
    assert!(
        view.candidates()
            .iter()
            .all(|candidate| candidate.state() == LinkState::Conflicted)
    );
    assert_eq!(
        domain_error(read.join(0.0, &allowed.context())).refusal_code(),
        Some(248)
    );
    assert!(matches!(
        read.project(&hidden_reader.context()).unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn retirement_evidence_remains_guarded_when_it_removes_the_only_candidate() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    let link = panel.add_exact(
        "original",
        identifier.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::PhmsaOpid,
        (3, 20),
        Label::public(),
    );
    let retirement_right = panel.add_event(
        "retirement",
        LinkEventKind::Retire { link },
        5,
        30,
        hidden(),
    );
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let hidden_reader = panel.reader();
    assert!(matches!(
        history
            .get(&query, &Label::public(), &hidden_reader.context())
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = panel.private_reader();
    let read = visible(history.get(&query, &Label::public(), &allowed.context()));
    let view = visible(read.project(&allowed.context()));
    assert!(
        view.candidates()
            .iter()
            .any(|candidate| candidate.id() == link && candidate.state() == LinkState::Retired)
    );
    assert_eq!(
        domain_error(read.join(0.98, &allowed.context())).refusal_code(),
        Some(201)
    );
    let revoked = reader(
        panel.sources.clone(),
        Some(retirement_right),
        internal().join(&hidden()).unwrap(),
    );
    rights_refusal(read.project(&revoked.context()));
}

#[test]
fn later_queries_cannot_repair_backdated_retirement_or_supersession_prerequisites() {
    // Independently vary the retirement target, supersession predecessor and
    // supersession successor. Each existed at an earlier authority sequence,
    // but was unavailable to the original decider until after the event.
    for delayed in 0..3 {
        let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
        let mut panel = Panel::default();
        let predecessor = panel.add_exact(
            "lifecycle-predecessor",
            identifier.clone(),
            EntityRef::Company(company('1')),
            SourceGrain::PhmsaOpid,
            (3, if delayed == 2 { 20 } else { 200 }),
            Label::public(),
        );
        let kind = if delayed == 0 {
            LinkEventKind::Retire { link: predecessor }
        } else {
            let successor = panel.add_exact(
                "lifecycle-successor",
                identifier.clone(),
                EntityRef::Company(company('2')),
                SourceGrain::PhmsaOpid,
                (5, if delayed == 2 { 200 } else { 20 }),
                Label::public(),
            );
            LinkEventKind::Supersede {
                predecessor,
                successor,
            }
        };
        panel.add_event("backdated-lifecycle-authority", kind, 7, 30, hidden());
        let history = panel.history();
        let later = query(identifier, 10, 300);
        let reader = panel.reader();
        assert!(matches!(
            history
                .get(&later, &Label::public(), &reader.context())
                .unwrap(),
            Projected::NotFound
        ));
        let allowed = panel.private_reader();
        assert_eq!(
            domain_error(history.get(&later, &Label::public(), &allowed.context())).refusal_code(),
            Some(208)
        );
        assert_eq!(
            domain_error(history.join(&later, 0.98, &Label::public(), &allowed.context()))
                .refusal_code(),
            Some(208)
        );
    }
}

#[test]
fn cyclic_supersession_preserves_conflict_instead_of_retiring_every_candidate() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    let first = panel.add_exact(
        "cycle-first",
        identifier.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::PhmsaOpid,
        (3, 20),
        Label::public(),
    );
    let second = panel.add_exact(
        "cycle-second",
        identifier.clone(),
        EntityRef::Company(company('2')),
        SourceGrain::PhmsaOpid,
        (5, 30),
        Label::public(),
    );
    panel.add_event(
        "cycle-forward",
        LinkEventKind::Supersede {
            predecessor: first,
            successor: second,
        },
        7,
        40,
        Label::public(),
    );
    panel.add_event(
        "cycle-backward-private",
        LinkEventKind::Supersede {
            predecessor: second,
            successor: first,
        },
        8,
        50,
        hidden(),
    );
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let unauthorized = panel.reader();
    assert!(matches!(
        history
            .get(&query, &Label::public(), &unauthorized.context())
            .unwrap(),
        Projected::NotFound
    ));
    assert!(matches!(
        history
            .join(&query, 0.98, &Label::public(), &unauthorized.context())
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = panel.private_reader();
    let read = visible(history.get(&query, &Label::public(), &allowed.context()));
    let view = visible(read.project(&allowed.context()));
    assert_eq!(view.candidates().len(), 2);
    assert!(
        view.candidates()
            .iter()
            .all(|candidate| candidate.state() == LinkState::Conflicted)
    );
    // Both IDs are predecessors, but a cycle is a contradictory assertion
    // graph. Treating them both as retired would erase that conflict as201.
    assert_eq!(
        domain_error(read.join(0.98, &allowed.context())).refusal_code(),
        Some(248)
    );
}

#[test]
fn superseded_source_and_supersession_authority_remain_material_to_the_winner() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    let first = panel.add_exact(
        "private-original",
        identifier.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::PhmsaOpid,
        (3, 20),
        hidden(),
    );
    let second = panel.add_exact(
        "public-successor",
        identifier.clone(),
        EntityRef::Company(company('2')),
        SourceGrain::PhmsaOpid,
        (5, 30),
        Label::public(),
    );
    let event_right = panel.add_event(
        "replacement-authority",
        LinkEventKind::Supersede {
            predecessor: first,
            successor: second,
        },
        7,
        40,
        Label::public(),
    );
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let hidden_reader = panel.reader();
    assert!(matches!(
        history
            .join(&query, 0.98, &Label::public(), &hidden_reader.context())
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = panel.private_reader();
    let read = visible(history.get(&query, &Label::public(), &allowed.context()));
    assert_eq!(
        visible(read.join(0.98, &allowed.context())).entity(),
        &EntityRef::Company(company('2'))
    );
    for omitted in [
        rights(digest("synthetic exact row private-original")),
        event_right,
    ] {
        let revoked = reader(
            panel.sources.clone(),
            Some(omitted),
            internal().join(&hidden()).unwrap(),
        );
        rights_refusal(read.project(&revoked.context()));
        rights_refusal(read.join(0.98, &revoked.context()));
    }
}

#[test]
fn cer_company_names_and_key_points_with_the_same_text_never_cross_join() {
    let name = identifier(IdentifierScheme::CerCompanyName, "Synthetic Border");
    let point = identifier(IdentifierScheme::CerKeyPoint, "Synthetic Border");
    let mut panel = Panel::default();
    panel.add_exact(
        "cer-company",
        name.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::CerCompany,
        (3, 20),
        Label::public(),
    );
    panel.add_exact(
        "cer-point",
        point.clone(),
        EntityRef::KeyPoint(key_point('1')),
        SourceGrain::CerKeyPoint,
        (5, 30),
        Label::public(),
    );
    let history = panel.history();
    let allowed = panel.reader();
    let company_join = visible(history.join(
        &query(name.clone(), 10, 100),
        0.98,
        &Label::public(),
        &allowed.context(),
    ));
    let point_join = visible(history.join(
        &query(point.clone(), 10, 100),
        0.98,
        &Label::public(),
        &allowed.context(),
    ));
    assert_eq!(company_join.identifier(), &name);
    assert_eq!(point_join.identifier(), &point);
    assert_eq!(company_join.entity(), &EntityRef::Company(company('1')));
    assert_eq!(point_join.entity(), &EntityRef::KeyPoint(key_point('1')));
    assert_ne!(company_join.fingerprint(), point_join.fingerprint());
    let invalid = row_spec(
        "wrong-grain",
        SourceGrain::CerKeyPoint,
        Some(IssuerAssertion {
            identifier: point,
            entity: EntityRef::Company(company('1')),
        }),
    );
    assert!(SnapshotRow::from_admitted(invalid).is_err());
}

#[test]
fn missing_snapshot_or_manifest_own_rights_refuses_only_after_visibility() {
    for missing in 0..5 {
        let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
        let entity = EntityRef::Company(company('1'));
        let mut source = row_spec(
            "own-pin",
            SourceGrain::PhmsaOpid,
            Some(IssuerAssertion {
                identifier: identifier.clone(),
                entity: entity.clone(),
            }),
        );
        source.admission.restrictions.label = hidden();
        if missing < 3 {
            let omitted = [
                source_digest(source.raw_sha256),
                source.content_digest,
                source_digest(source.schema_sha256),
            ][missing];
            source.admission.restrictions.rights = RightsManifest::new(
                source
                    .admission
                    .restrictions
                    .rights
                    .sources()
                    .iter()
                    .copied()
                    .filter(|right| right.source != omitted),
            )
            .unwrap();
        } else {
            let mut manifest = manifest_spec();
            if missing == 3 {
                manifest.admission.restrictions.rights = RightsManifest::default();
            } else {
                manifest.review_admission.restrictions.rights = RightsManifest::default();
            }
            source.manifest = Some(SnapshotManifest::from_admitted(manifest).unwrap());
        }
        let mut panel = Panel::default();
        panel.add_exact_source("own-pin", source, identifier.clone(), entity, 3, 20);
        let history = panel.history();
        let query = query(identifier, 10, 100);
        let limited = panel.reader();
        assert!(
            matches!(
                history
                    .get(&query, &Label::public(), &limited.context())
                    .unwrap(),
                Projected::NotFound
            ),
            "missing source index {missing}"
        );
        let allowed = panel.private_reader();
        assert_eq!(
            domain_error(history.get(&query, &Label::public(), &allowed.context())).refusal_code(),
            Some(344),
            "missing source index {missing}"
        );
    }
}

#[test]
fn snapshot_manifest_binds_each_source_role_and_exact_source_coordinates() {
    for grain in [
        SourceGrain::PhmsaOpid,
        SourceGrain::NpmsCountyMileage,
        SourceGrain::Eia176Company,
    ] {
        let mut source = row_spec("wrong-snapshot", grain, None);
        source.raw_sha256 = sha("99");
        assert!(SnapshotRow::from_admitted(source).is_err());
    }
    let original = row_spec("exact-coordinate", SourceGrain::Eia176Company, None);
    let before =
        Evidence::from_snapshot(SnapshotRow::from_admitted(original.clone()).unwrap()).id();
    let mut changed = original.clone();
    changed.locator.row = "a-different-row".into();
    let changed = Evidence::from_snapshot(SnapshotRow::from_admitted(changed).unwrap()).id();
    assert_ne!(before, changed);
    let mut changed = original;
    let mut manifest = manifest_spec();
    manifest.vintage = scope("synthetic-2025-02");
    changed.manifest = Some(SnapshotManifest::from_admitted(manifest).unwrap());
    assert_ne!(
        before,
        Evidence::from_snapshot(SnapshotRow::from_admitted(changed).unwrap()).id()
    );
}

#[test]
fn every_snapshot_manifest_and_review_grant_is_rechecked_for_cached_reads() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    panel.add_exact(
        "original",
        identifier.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::PhmsaOpid,
        (3, 20),
        Label::public(),
    );
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let allowed = panel.reader();
    let cached = visible(history.get(&query, &Label::public(), &allowed.context()));
    let joined = visible(cached.join(0.98, &allowed.context()));
    assert_eq!(joined.confidence().get(), 1.0);
    let row = joined.evidence()[0].snapshot.as_ref().unwrap();
    let pins = row.manifest.as_ref().unwrap();
    let expected = manifest_spec();
    assert_eq!(row.grain, SourceGrain::PhmsaOpid);
    assert_eq!(row.schema_sha256, sha("44"));
    assert_eq!(row.content_digest, digest("synthetic exact row original"));
    assert_eq!(pins.opid_sha256, joined.evidence()[0].raw_sha256);
    assert_eq!(pins.county_mileage_sha256, expected.county_mileage_sha256);
    assert_eq!(pins.eia176_company_sha256, expected.eia176_company_sha256);
    assert_eq!(pins.review_source, expected.review_source);
    assert_eq!(
        pins.digest,
        SnapshotManifest::from_admitted(expected).unwrap().digest()
    );
    for omitted in &panel.sources {
        let revoked = reader(panel.sources.clone(), Some(*omitted), internal());
        rights_refusal(cached.project(&revoked.context()));
        rights_refusal(cached.join(0.98, &revoked.context()));
    }
}

#[test]
fn missing_transitive_evidence_cannot_be_ignored_by_an_issuer_exact_link() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let entity = EntityRef::Company(company('1'));
    let mut panel = Panel::default();
    panel.add_exact(
        "original",
        identifier.clone(),
        entity.clone(),
        SourceGrain::PhmsaOpid,
        (3, 20),
        hidden(),
    );
    let evidence = panel.evidence[0].id();
    let admitted = admission(
        "missing-chain-link",
        4,
        &[digest("missing-chain authority")],
    );
    panel.remember(&admitted);
    panel.links = vec![
        IdentifierLink::from_admitted(LinkSpec {
            world: world(),
            identifier: identifier.clone(),
            entity,
            valid: interval(0, 1000),
            method: MatchMethod::IssuerExact { evidence },
            evidence: BTreeSet::from([evidence, digest("absent evidence reference")]),
            admission: admitted,
        })
        .unwrap(),
    ];
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let limited = panel.reader();
    assert!(matches!(
        history
            .get(&query, &Label::public(), &limited.context())
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = panel.private_reader();
    assert_eq!(
        domain_error(history.get(&query, &Label::public(), &allowed.context())).refusal_code(),
        Some(246)
    );
}

fn statistical_model(panel: &mut Panel, prior: f64, m: f64, u: f64) -> (FsModel, BTreeSet<Digest>) {
    let model_row = row_spec("statistical-model", SourceGrain::MatchModel, None);
    let registry_row = row_spec("method-registry", SourceGrain::MethodRegistry, None);
    let model_source = model_row.content_digest;
    let registry_source = registry_row.content_digest;
    let evidence = BTreeSet::from([
        panel.add_evidence(model_row),
        panel.add_evidence(registry_row),
    ]);
    let parameters = vec![FeatureParameters::new(Feature::Name, m, u).unwrap()];
    let binding = ModelBinding {
        source: model_source,
        registry: registry_source,
        model: FsModel::parameter_digest(prior, &parameters).unwrap(),
    };
    (FsModel::new(prior, parameters, binding).unwrap(), evidence)
}
fn add_statistical(
    panel: &mut Panel,
    name: &str,
    identifier: Identifier,
    entity: EntityRef,
    model_and_evidence: (&FsModel, &BTreeSet<Digest>),
    comparison: Comparison,
    label: Label,
) -> Digest {
    let (model, model_evidence) = model_and_evidence;
    let mut observation = row_spec(name, SourceGrain::PhmsaOpid, None);
    observation.admission.restrictions.label = label;
    let source = panel.add_evidence(observation);
    panel.add_entity(name, entity.clone(), source, 3, 20);
    let mut evidence = model_evidence.clone();
    evidence.insert(source);
    let input =
        candidate_input_digest(&world(), &identifier, &entity, interval(0, 1000), &evidence);
    let score = score(model, input, BTreeMap::from([(Feature::Name, comparison)])).unwrap();
    let admitted = admission(
        &format!("stat-link-{name}"),
        4,
        &[digest(&format!("statistical authority {name}"))],
    );
    panel.remember(&admitted);
    let link = IdentifierLink::from_admitted(LinkSpec {
        world: world(),
        identifier,
        entity,
        valid: interval(0, 1000),
        method: MatchMethod::Statistical {
            technique: MatchTechnique::NormalizedName,
            score,
        },
        evidence,
        admission: admitted,
    })
    .unwrap();
    let id = link.id();
    panel.links.push(link);
    id
}

#[test]
fn an_extreme_unaudited_probability_never_becomes_a_calibrated_join() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    let (model, evidence) = statistical_model(&mut panel, 0.999, 0.999, 0.001);
    add_statistical(
        &mut panel,
        "high-score",
        identifier.clone(),
        EntityRef::Company(company('1')),
        (&model, &evidence),
        Comparison::Agree,
        Label::public(),
    );
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let allowed = panel.reader();
    let read = visible(history.get(&query, &Label::public(), &allowed.context()));
    let view = visible(read.project(&allowed.context()));
    assert_eq!(view.candidates().len(), 1);
    assert_eq!(view.candidates()[0].proposed_state(), LinkState::Known);
    assert_eq!(view.candidates()[0].state(), LinkState::Estimated);
    for floor in [0.0, 0.5, 0.98] {
        assert_eq!(
            domain_error(read.join(floor, &allowed.context())).refusal_code(),
            Some(210)
        );
    }
}

#[test]
fn conflict_precedes_confidence_floor_even_when_both_candidate_scores_are_low() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    let (model, evidence) = statistical_model(&mut panel, 0.01, 0.9, 0.1);
    for (name, entity) in [("candidate-a", company('1')), ("candidate-b", company('2'))] {
        add_statistical(
            &mut panel,
            name,
            identifier.clone(),
            EntityRef::Company(entity),
            (&model, &evidence),
            Comparison::Disagree,
            Label::public(),
        );
    }
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let allowed = panel.reader();
    let read = visible(history.get(&query, &Label::public(), &allowed.context()));
    let view = visible(read.project(&allowed.context()));
    assert_eq!(view.candidates().len(), 2);
    assert!(
        view.candidates()
            .iter()
            .all(|candidate| candidate.state() == LinkState::Conflicted)
    );
    for floor in [0.0, 0.98, 1.0] {
        assert_eq!(
            domain_error(read.join(floor, &allowed.context())).refusal_code(),
            Some(248)
        );
    }
}

#[test]
fn a_hidden_statistical_loser_cannot_be_removed_to_publish_a_confident_winner() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    let (model, evidence) = statistical_model(&mut panel, 0.999, 0.999, 0.001);
    let winner = add_statistical(
        &mut panel,
        "winner",
        identifier.clone(),
        EntityRef::Company(company('1')),
        (&model, &evidence),
        Comparison::Agree,
        Label::public(),
    );
    let loser = add_statistical(
        &mut panel,
        "hidden-loser",
        identifier.clone(),
        EntityRef::Company(company('2')),
        (&model, &evidence),
        Comparison::Disagree,
        hidden(),
    );
    let history = panel.history();
    let query = query(identifier, 10, 100);
    let ordinary = panel.reader();
    assert!(matches!(
        history
            .get(&query, &Label::public(), &ordinary.context())
            .unwrap(),
        Projected::NotFound
    ));
    let allowed = panel.private_reader();
    let read = visible(history.get(&query, &Label::public(), &allowed.context()));
    let view = visible(read.project(&allowed.context()));
    let winner = view
        .candidates()
        .iter()
        .find(|candidate| candidate.id() == winner)
        .unwrap();
    let loser = view
        .candidates()
        .iter()
        .find(|candidate| candidate.id() == loser)
        .unwrap();
    assert_eq!(winner.proposed_state(), LinkState::Known);
    assert_eq!(loser.proposed_state(), LinkState::Estimated);
    assert_eq!(winner.state(), LinkState::Estimated);
    assert_eq!(loser.state(), LinkState::Estimated);
    assert!(matches!(
        read.project(&ordinary.context()).unwrap(),
        Projected::NotFound
    ));
    assert_eq!(
        domain_error(read.join(0.98, &allowed.context())).refusal_code(),
        Some(210)
    );
}

#[test]
fn iteration_order_cannot_change_a_resolved_link_or_candidate_explanation() {
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    let first = panel.add_exact(
        "older",
        identifier.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::PhmsaOpid,
        (3, 20),
        Label::public(),
    );
    let second = panel.add_exact(
        "newer",
        identifier.clone(),
        EntityRef::Company(company('2')),
        SourceGrain::PhmsaOpid,
        (5, 30),
        Label::public(),
    );
    panel.add_event(
        "replace",
        LinkEventKind::Supersede {
            predecessor: first,
            successor: second,
        },
        7,
        40,
        Label::public(),
    );
    let query = query(identifier, 10, 100);
    let allowed = panel.reader();
    let original = visible(
        panel
            .history()
            .get(&query, &Label::public(), &allowed.context()),
    );
    let original_view = visible(original.project(&allowed.context()));
    panel.companies.reverse();
    panel.evidence.reverse();
    panel.links.reverse();
    panel.events.reverse();
    let permuted = visible(
        panel
            .history()
            .get(&query, &Label::public(), &allowed.context()),
    );
    let permuted_view = visible(permuted.project(&allowed.context()));
    assert_eq!(original_view.fingerprint(), permuted_view.fingerprint());
    assert_eq!(
        original_view
            .candidates()
            .iter()
            .map(|candidate| candidate.id())
            .collect::<Vec<_>>(),
        permuted_view
            .candidates()
            .iter()
            .map(|candidate| candidate.id())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        visible(original.join(0.98, &allowed.context())).fingerprint(),
        visible(permuted.join(0.98, &allowed.context())).fingerprint()
    );
}

#[test]
fn an_explicit_missing_or_other_identifier_link_cannot_fall_back_to_a_winner() {
    let other_identifier = identifier(IdentifierScheme::PhmsaOpid, "202");
    let identifier = identifier(IdentifierScheme::PhmsaOpid, "101");
    let mut panel = Panel::default();
    panel.add_exact(
        "original",
        identifier.clone(),
        EntityRef::Company(company('1')),
        SourceGrain::PhmsaOpid,
        (3, 20),
        Label::public(),
    );
    let other = panel.add_exact(
        "other-identifier",
        other_identifier,
        EntityRef::Company(company('2')),
        SourceGrain::PhmsaOpid,
        (5, 30),
        Label::public(),
    );
    let history = panel.history();
    let allowed = panel.reader();
    let mut query = query(identifier, 10, 100);
    assert_eq!(
        visible(history.join(&query, 0.98, &Label::public(), &allowed.context())).entity(),
        &EntityRef::Company(company('1'))
    );
    for required in [digest("missing requested link"), other] {
        query.require_link = Some(required);
        assert!(matches!(
            history
                .get(&query, &Label::public(), &allowed.context())
                .unwrap(),
            Projected::NotFound
        ));
        assert!(matches!(
            history
                .join(&query, 0.98, &Label::public(), &allowed.context())
                .unwrap(),
            Projected::NotFound
        ));
    }
}
