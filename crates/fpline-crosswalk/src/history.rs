//! Append-only identity assertions and current-authorized joins (BD-072).
//!
//! Valid time is separate from the original decision cut. New records never
//! silently win by retrieval time, admission order or a higher numeric score.
//! Only explicit, sourced retirement/supersession events remove an assertion.
//! Statistical proposed states remain nonqualifying until an independent audit
//! owner exists; no supplied boolean or digest manufactures that qualification.
use crate::identity::{
    CompanyId, CompanyKind, CrosswalkError, Encoder, EntityRef, Evidence, EvidenceView, Identifier,
    IdentifierScheme, KeyPointId, SourceGrain, available, bounded_text, compatible_entity,
    eligible, evidence_set, nonzero, precedes,
};
use crate::matching::FsScore;
use fpline_claim::{
    ClaimError, FilingAdmission, FilingDecisionScope, FilingForm, FilingSelection, Label,
    MAX_RECORD_ITEMS, Projected, QueryCut, RecordError, SourceRestrictions, ViewContext,
    project_filing_calculation,
};
use fpline_core::{CanonicalF64, Digest, WorldId, hash::hash};
use fpline_time::{Instant, TimeInterval};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub const MAX_CROSSWALK_RECORDS: usize = 16_384;
const MAX_CANDIDATES: usize = 256;

pub fn function_digest() -> Digest {
    let mut out = Encoder::new(b"fpline.crosswalk.history-function/1\0");
    out.digest(hash(include_bytes!("identity.rs")));
    out.digest(hash(include_bytes!("history.rs")));
    out.finish()
}

#[derive(Clone)]
pub struct CompanySpec {
    pub world: WorldId,
    pub id: CompanyId,
    pub legal_name: String,
    pub aliases: BTreeSet<String>,
    pub kind: CompanyKind,
    pub valid: TimeInterval,
    pub evidence: BTreeSet<Digest>,
    pub admission: FilingAdmission,
}
#[derive(Clone)]
pub struct Company {
    spec: CompanySpec,
    digest: Digest,
}
impl Company {
    pub fn from_admitted(spec: CompanySpec) -> Result<Self, CrosswalkError> {
        bounded_text(&spec.legal_name)?;
        evidence_set(&spec.evidence)?;
        if spec.aliases.len() > 256 {
            return Err(CrosswalkError::Invalid("company alias bound"));
        }
        let mut out = Encoder::new(b"fpline.crosswalk.company/1\0");
        out.world(&spec.world);
        out.text(spec.id.as_str());
        out.text(&spec.legal_name);
        out.u64(spec.aliases.len() as u64);
        for alias in &spec.aliases {
            bounded_text(alias)?;
            out.text(alias);
        }
        out.byte(spec.kind as u8);
        out.interval(spec.valid);
        out.references(&spec.evidence);
        out.digest(spec.admission.fingerprint()?);
        Ok(Self {
            spec,
            digest: out.finish(),
        })
    }
    pub fn id(&self) -> &CompanyId {
        &self.spec.id
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
impl fmt::Debug for Company {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Company").finish_non_exhaustive()
    }
}
#[derive(Clone)]
pub struct KeyPointSpec {
    pub world: WorldId,
    pub id: KeyPointId,
    pub name: String,
    pub valid: TimeInterval,
    pub evidence: BTreeSet<Digest>,
    pub admission: FilingAdmission,
}
#[derive(Clone)]
pub struct KeyPoint {
    spec: KeyPointSpec,
    digest: Digest,
}
impl KeyPoint {
    pub fn from_admitted(spec: KeyPointSpec) -> Result<Self, CrosswalkError> {
        bounded_text(&spec.name)?;
        evidence_set(&spec.evidence)?;
        let mut out = Encoder::new(b"fpline.crosswalk.key-point/1\0");
        out.world(&spec.world);
        out.text(spec.id.as_str());
        out.text(&spec.name);
        out.interval(spec.valid);
        out.references(&spec.evidence);
        out.digest(spec.admission.fingerprint()?);
        Ok(Self {
            spec,
            digest: out.finish(),
        })
    }
    pub fn id(&self) -> &KeyPointId {
        &self.spec.id
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
impl fmt::Debug for KeyPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyPoint").finish_non_exhaustive()
    }
}
#[derive(Clone)]
pub struct JurisdictionalRespondentSpec {
    pub world: WorldId,
    pub cid: Identifier,
    pub company: CompanyId,
    pub forms: BTreeSet<FilingForm>,
    pub valid: TimeInterval,
    pub evidence: BTreeSet<Digest>,
    pub admission: FilingAdmission,
}
#[derive(Clone)]
pub struct JurisdictionalRespondent {
    spec: JurisdictionalRespondentSpec,
    digest: Digest,
}
impl JurisdictionalRespondent {
    pub fn from_admitted(spec: JurisdictionalRespondentSpec) -> Result<Self, CrosswalkError> {
        if spec.cid.scheme() != IdentifierScheme::FercCid
            || spec.forms.is_empty()
            || spec.forms.iter().any(|f| {
                !matches!(
                    f,
                    FilingForm::Form2
                        | FilingForm::Form2A
                        | FilingForm::Form3Q
                        | FilingForm::Form6
                        | FilingForm::Form6Q
                )
            })
        {
            return Err(CrosswalkError::Invalid(
                "jurisdictional respondent needs a CID and explicit supported forms",
            ));
        }
        evidence_set(&spec.evidence)?;
        let mut out = Encoder::new(b"fpline.crosswalk.jurisdictional-respondent/1\0");
        out.world(&spec.world);
        out.identifier(&spec.cid);
        out.text(spec.company.as_str());
        out.u64(spec.forms.len() as u64);
        for form in &spec.forms {
            out.byte(match form {
                FilingForm::Form2 => 0,
                FilingForm::Form2A => 1,
                FilingForm::Form3Q => 2,
                FilingForm::Form6 => 3,
                FilingForm::Form6Q => 4,
                _ => unreachable!(),
            });
        }
        out.interval(spec.valid);
        out.references(&spec.evidence);
        out.digest(spec.admission.fingerprint()?);
        Ok(Self {
            spec,
            digest: out.finish(),
        })
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
impl fmt::Debug for JurisdictionalRespondent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JurisdictionalRespondent")
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MatchTechnique {
    NormalizedName,
    NameCommodityState,
    CountyFootprint,
    Spatial,
    Manual,
}
#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(clippy::large_enum_variant, reason = "Preserve the public Statistical variant's by-value FsScore and avoid allocating an extra box per score")]
pub enum MatchMethod {
    IssuerExact {
        evidence: Digest,
    },
    Statistical {
        technique: MatchTechnique,
        score: FsScore,
    },
}
#[derive(Clone)]
pub struct LinkSpec {
    pub world: WorldId,
    pub identifier: Identifier,
    pub entity: EntityRef,
    pub valid: TimeInterval,
    pub method: MatchMethod,
    pub evidence: BTreeSet<Digest>,
    pub admission: FilingAdmission,
}
/// Pin to supply to the numerical scorer. Any change of entity, source row,
/// source locator, schema, original admission or interval changes this identity.
pub fn candidate_input_digest(
    world: &WorldId,
    identifier: &Identifier,
    entity: &EntityRef,
    valid: TimeInterval,
    evidence: &BTreeSet<Digest>,
) -> Digest {
    let mut out = Encoder::new(b"fpline.crosswalk.candidate-input/1\0");
    out.world(world);
    out.identifier(identifier);
    out.entity(entity);
    out.interval(valid);
    out.references(evidence);
    out.finish()
}
#[derive(Clone)]
pub struct IdentifierLink {
    spec: LinkSpec,
    id: Digest,
}
impl IdentifierLink {
    pub fn from_admitted(spec: LinkSpec) -> Result<Self, CrosswalkError> {
        evidence_set(&spec.evidence)?;
        if !compatible_entity(&spec.identifier, &spec.entity) {
            return Err(CrosswalkError::Invalid(
                "identifier scheme and entity kind disagree",
            ));
        }
        let input = candidate_input_digest(
            &spec.world,
            &spec.identifier,
            &spec.entity,
            spec.valid,
            &spec.evidence,
        );
        let mut out = Encoder::new(b"fpline.crosswalk.identifier-link/1\0");
        out.digest(input);
        match &spec.method {
            MatchMethod::IssuerExact { evidence } => {
                nonzero(*evidence)?;
                if !spec.evidence.contains(evidence) {
                    return Err(CrosswalkError::NoProvenance);
                }
                out.byte(0);
                out.digest(*evidence);
            }
            MatchMethod::Statistical { technique, score } => {
                if score.candidate_input_digest() != input {
                    return Err(CrosswalkError::Invalid(
                        "score is bound to different candidate inputs",
                    ));
                }
                out.byte(1);
                out.byte(*technique as u8);
                out.digest(score.digest());
            }
        }
        out.digest(spec.admission.fingerprint()?);
        Ok(Self {
            spec,
            id: out.finish(),
        })
    }
    pub const fn id(&self) -> Digest {
        self.id
    }
}
impl fmt::Debug for IdentifierLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdentifierLink").finish_non_exhaustive()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkEventKind {
    Retire {
        link: Digest,
    },
    Supersede {
        predecessor: Digest,
        successor: Digest,
    },
}
#[derive(Clone)]
pub struct LinkEventSpec {
    pub world: WorldId,
    pub kind: LinkEventKind,
    pub valid: TimeInterval,
    pub evidence: BTreeSet<Digest>,
    pub admission: FilingAdmission,
}
#[derive(Clone)]
pub struct LinkEvent {
    spec: LinkEventSpec,
    id: Digest,
}
impl LinkEvent {
    pub fn from_admitted(spec: LinkEventSpec) -> Result<Self, CrosswalkError> {
        evidence_set(&spec.evidence)?;
        let mut out = Encoder::new(b"fpline.crosswalk.link-event/1\0");
        out.world(&spec.world);
        out.interval(spec.valid);
        match spec.kind {
            LinkEventKind::Retire { link } => {
                nonzero(link)?;
                out.byte(0);
                out.digest(link);
            }
            LinkEventKind::Supersede {
                predecessor,
                successor,
            } => {
                nonzero(predecessor)?;
                nonzero(successor)?;
                if predecessor == successor {
                    return Err(CrosswalkError::Invalid("self supersession"));
                }
                out.byte(1);
                out.digest(predecessor);
                out.digest(successor);
            }
        }
        out.references(&spec.evidence);
        out.digest(spec.admission.fingerprint()?);
        Ok(Self {
            spec,
            id: out.finish(),
        })
    }
    pub const fn id(&self) -> Digest {
        self.id
    }
}
impl fmt::Debug for LinkEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkEvent").finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrosswalkQuery {
    pub identifier: Identifier,
    pub valid_at: Instant,
    pub cut: QueryCut,
    /// Explicit explain/forced-use requests retain the named record's guard
    /// before reporting unknown or later availability.
    pub require_link: Option<Digest>,
}
#[derive(Clone)]
pub struct CrosswalkHistory {
    scope: FilingDecisionScope,
    world: WorldId,
    companies: BTreeMap<Digest, Company>,
    points: BTreeMap<Digest, KeyPoint>,
    respondents: BTreeMap<Digest, JurisdictionalRespondent>,
    evidence: BTreeMap<Digest, Evidence>,
    links: BTreeMap<Digest, IdentifierLink>,
    events: BTreeMap<Digest, LinkEvent>,
    high_water: u64,
}
impl fmt::Debug for CrosswalkHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CrosswalkHistory").finish_non_exhaustive()
    }
}
impl CrosswalkHistory {
    /// All admission coordinates and query cuts are owner-authenticated members
    /// of this one original context, principal and observation policy. Opaque
    /// anchor IDs do not themselves establish ancestry. A filing selection from
    /// another scope cannot be imported by comparing sequence numbers.
    #[allow(clippy::too_many_arguments)]
    pub fn from_admitted(
        scope: FilingDecisionScope,
        companies: Vec<Company>,
        points: Vec<KeyPoint>,
        respondents: Vec<JurisdictionalRespondent>,
        evidence: Vec<Evidence>,
        links: Vec<IdentifierLink>,
        events: Vec<LinkEvent>,
    ) -> Result<Self, CrosswalkError> {
        nonzero(scope.observation_policy)?;
        let world = scope.world.clone();
        let count = [
            companies.len(),
            points.len(),
            respondents.len(),
            evidence.len(),
            links.len(),
            events.len(),
        ]
        .into_iter()
        .try_fold(0_usize, |total, n| total.checked_add(n))
        .ok_or(CrosswalkError::Invalid("crosswalk record bound"))?;
        if count > MAX_CROSSWALK_RECORDS {
            return Err(CrosswalkError::Invalid("crosswalk record bound"));
        }
        if companies.iter().any(|r| r.spec.world != world)
            || points.iter().any(|r| r.spec.world != world)
            || respondents.iter().any(|r| r.spec.world != world)
            || evidence.iter().any(|r| r.world() != &world)
            || links.iter().any(|r| r.spec.world != world)
            || events.iter().any(|r| r.spec.world != world)
        {
            return Err(CrosswalkError::Invalid(
                "crosswalk contains a different world",
            ));
        }
        if evidence
            .iter()
            .filter_map(Evidence::selection)
            .any(|selection| selection.scope() != &scope)
        {
            return Err(CrosswalkError::Invalid(
                "filing identity evidence belongs to a different original decision scope",
            ));
        }
        let high_water = companies
            .iter()
            .map(|r| r.spec.admission.sequence)
            .chain(points.iter().map(|r| r.spec.admission.sequence))
            .chain(respondents.iter().map(|r| r.spec.admission.sequence))
            .chain(evidence.iter().map(Evidence::sequence))
            .chain(links.iter().map(|r| r.spec.admission.sequence))
            .chain(events.iter().map(|r| r.spec.admission.sequence))
            .max()
            .unwrap_or(0);
        let mut counts = BTreeMap::new();
        for link in &links {
            let count = counts.entry(&link.spec.identifier).or_insert(0_usize);
            *count += 1;
            if *count > MAX_CANDIDATES {
                return Err(CrosswalkError::Invalid("identifier candidate bound"));
            }
        }
        let result = Self {
            scope,
            world,
            companies: unique(companies, |r| r.digest)?,
            points: unique(points, |r| r.digest)?,
            respondents: unique(respondents, |r| r.digest)?,
            evidence: unique(evidence, Evidence::id)?,
            links: unique(links, IdentifierLink::id)?,
            events: unique(events, LinkEvent::id)?,
            high_water,
        };
        // Event shape is owner-supplied input. Actual source chains and
        // eligibility are checked later, after all material disclosure guards.
        for event in result.events.values() {
            let before = result
                .links
                .get(&event_target(event))
                .ok_or(CrosswalkError::NoProvenance)?;
            if !before.spec.valid.contains_interval(event.spec.valid)
                || before.spec.admission.sequence > event.spec.admission.sequence
            {
                return Err(CrosswalkError::Invalid(
                    "retirement precedes or exceeds its assertion",
                ));
            }
            if let LinkEventKind::Supersede { successor, .. } = event.spec.kind {
                let after = result
                    .links
                    .get(&successor)
                    .ok_or(CrosswalkError::NoProvenance)?;
                if before.spec.identifier != after.spec.identifier
                    || !after.spec.valid.contains_interval(event.spec.valid)
                    || after.spec.admission.sequence > event.spec.admission.sequence
                {
                    return Err(CrosswalkError::Invalid(
                        "supersession must advance the same identifier with explicit support",
                    ));
                }
            }
        }
        Ok(result)
    }
    /// A published sequence is immutable, including its ordinals. Existing
    /// source rows can be referenced by identity without being appended again.
    #[allow(clippy::too_many_arguments)]
    pub fn append_admitted(
        &self,
        companies: Vec<Company>,
        points: Vec<KeyPoint>,
        respondents: Vec<JurisdictionalRespondent>,
        evidence: Vec<Evidence>,
        links: Vec<IdentifierLink>,
        events: Vec<LinkEvent>,
    ) -> Result<Self, CrosswalkError> {
        if companies
            .iter()
            .map(|r| r.spec.admission.sequence)
            .chain(points.iter().map(|r| r.spec.admission.sequence))
            .chain(respondents.iter().map(|r| r.spec.admission.sequence))
            .chain(evidence.iter().map(Evidence::sequence))
            .chain(links.iter().map(|r| r.spec.admission.sequence))
            .chain(events.iter().map(|r| r.spec.admission.sequence))
            .any(|sequence| sequence <= self.high_water)
        {
            return Err(CrosswalkError::Invalid(
                "append would edit an already published sequence",
            ));
        }
        Self::from_admitted(
            self.scope.clone(),
            self.companies.values().cloned().chain(companies).collect(),
            self.points.values().cloned().chain(points).collect(),
            self.respondents
                .values()
                .cloned()
                .chain(respondents)
                .collect(),
            self.evidence.values().cloned().chain(evidence).collect(),
            self.links.values().cloned().chain(links).collect(),
            self.events.values().cloned().chain(events).collect(),
        )
    }

    pub fn get(
        &self,
        query: &CrosswalkQuery,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrosswalkRead, CrosswalkError>>, ClaimError> {
        if context.viewer.world() != &self.world {
            return Ok(Projected::NotFound);
        }
        if query.require_link.is_some_and(|id| {
            self.links
                .get(&id)
                .is_none_or(|link| link.spec.identifier != query.identifier)
        }) {
            return Ok(Projected::NotFound);
        }
        let material = self.material(query);
        if material.links.is_empty() {
            return Ok(Projected::NotFound);
        }
        material.guard(&self.world, sender, context, || {
            let view = material.resolve(&self.scope, query)?;
            Ok(CrosswalkRead {
                world: self.world.clone(),
                sender: sender.clone(),
                material: material.clone(),
                view,
            })
        })
    }
    pub fn explain(
        &self,
        link: Digest,
        valid_at: Instant,
        cut: QueryCut,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrosswalkRead, CrosswalkError>>, ClaimError> {
        let Some(link_row) = self.links.get(&link) else {
            return Ok(Projected::NotFound);
        };
        self.get(
            &CrosswalkQuery {
                identifier: link_row.spec.identifier.clone(),
                valid_at,
                cut,
                require_link: Some(link),
            },
            sender,
            context,
        )
    }
    pub fn join(
        &self,
        query: &CrosswalkQuery,
        floor: f64,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<DecisionJoin, CrosswalkError>>, ClaimError> {
        match self.get(query, sender, context)? {
            Projected::Visible(Ok(read)) => read.join(floor, context),
            Projected::Visible(Err(error)) => Ok(Projected::Visible(Err(error))),
            Projected::NotFound => Ok(Projected::NotFound),
            Projected::Redacted { .. } => Ok(Projected::NotFound),
        }
    }
    fn material(&self, query: &CrosswalkQuery) -> Material {
        let mut links: BTreeMap<_, _> = self
            .links
            .values()
            .filter(|link| {
                link.spec.identifier == query.identifier
                    && (query.require_link == Some(link.id)
                        || (link.spec.valid.contains(query.valid_at)
                            && eligible(&link.spec.admission, &query.cut)))
            })
            .map(|link| (link.id, link.clone()))
            .collect();
        let mut events = Vec::new();
        for event in self.events.values().filter(|event| {
            event.spec.valid.contains(query.valid_at) && eligible(&event.spec.admission, &query.cut)
        }) {
            if let Some(before) = self.links.get(&event_target(event))
                && before.spec.identifier == query.identifier
            {
                // Every eligible lifecycle record is considered independently
                // of digest iteration order. Its unavailable dependencies stay
                // material and refuse after the aggregate guard.
                links.insert(before.id, before.clone());
                events.push(event.clone());
                if let LinkEventKind::Supersede { successor, .. } = event.spec.kind
                    && let Some(after) = self.links.get(&successor)
                {
                    links.insert(after.id, after.clone());
                }
            }
        }
        let entities: BTreeSet<_> = links
            .values()
            .map(|link| link.spec.entity.clone())
            .collect();
        // Only eligible entity versions are material. A later first record or
        // alias cannot change an earlier missing-identity diagnostic or guard.
        let mut companies = Vec::new();
        let mut points = Vec::new();
        for entity in &entities {
            match entity {
                EntityRef::Company(id) => {
                    let known = self.companies.values().filter(|r| {
                        &r.spec.id == id
                            && r.spec.valid.contains(query.valid_at)
                            && eligible(&r.spec.admission, &query.cut)
                    });
                    companies.extend(known.cloned());
                }
                EntityRef::KeyPoint(id) => {
                    let known = self.points.values().filter(|r| {
                        &r.spec.id == id
                            && r.spec.valid.contains(query.valid_at)
                            && eligible(&r.spec.admission, &query.cut)
                    });
                    points.extend(known.cloned());
                }
            }
        }
        let respondents: Vec<_> = self
            .respondents
            .values()
            .filter(|r| {
                entities.contains(&EntityRef::Company(r.spec.company.clone()))
                    && r.spec.valid.contains(query.valid_at)
                    && eligible(&r.spec.admission, &query.cut)
            })
            .cloned()
            .collect();
        let mut refs = BTreeSet::new();
        for link in links.values() {
            refs.extend(&link.spec.evidence);
        }
        for row in &companies {
            refs.extend(&row.spec.evidence);
        }
        for row in &points {
            refs.extend(&row.spec.evidence);
        }
        for row in &respondents {
            refs.extend(&row.spec.evidence);
        }
        for event in &events {
            refs.extend(&event.spec.evidence);
        }
        let evidence: BTreeMap<_, _> = refs
            .iter()
            .filter_map(|id| self.evidence.get(id).map(|row| (*id, row.clone())))
            .collect();
        let missing = refs.len() != evidence.len();
        Material {
            links: links.into_values().collect(),
            events,
            companies,
            points,
            respondents,
            evidence,
            missing,
        }
    }
}
fn unique<T>(
    values: Vec<T>,
    key: impl Fn(&T) -> Digest,
) -> Result<BTreeMap<Digest, T>, CrosswalkError> {
    let mut result = BTreeMap::new();
    for value in values {
        if result.insert(key(&value), value).is_some() {
            return Err(CrosswalkError::Invalid(
                "duplicate immutable identity record",
            ));
        }
    }
    Ok(result)
}
fn event_target(event: &LinkEvent) -> Digest {
    match event.spec.kind {
        LinkEventKind::Retire { link } => link,
        LinkEventKind::Supersede { predecessor, .. } => predecessor,
    }
}

fn supersession_cycles(events: &[LinkEvent]) -> BTreeSet<Digest> {
    let mut edges = BTreeMap::<Digest, BTreeSet<Digest>>::new();
    for event in events {
        if let LinkEventKind::Supersede {
            predecessor,
            successor,
        } = event.spec.kind
        {
            edges.entry(predecessor).or_default().insert(successor);
        }
    }
    let mut cycles = BTreeSet::new();
    for start in edges.keys() {
        let mut visited = BTreeSet::new();
        let mut pending: Vec<_> = edges[start].iter().copied().collect();
        while let Some(next) = pending.pop() {
            if next == *start {
                cycles.insert(*start);
                break;
            }
            if visited.insert(next)
                && let Some(successors) = edges.get(&next)
            {
                pending.extend(successors.iter().copied());
            }
        }
    }
    cycles
}

#[derive(Clone)]
struct Material {
    links: Vec<IdentifierLink>,
    events: Vec<LinkEvent>,
    companies: Vec<Company>,
    points: Vec<KeyPoint>,
    respondents: Vec<JurisdictionalRespondent>,
    evidence: BTreeMap<Digest, Evidence>,
    missing: bool,
}
impl Material {
    fn append_guard_inputs<'a>(
        &'a self,
        selections: &mut Vec<&'a FilingSelection>,
        sources: &mut Vec<&'a SourceRestrictions>,
    ) {
        selections.extend(self.evidence.values().filter_map(Evidence::selection));
        sources.extend(self.evidence.values().flat_map(Evidence::restrictions));
        sources.extend(self.links.iter().map(|r| &r.spec.admission.restrictions));
        sources.extend(self.events.iter().map(|r| &r.spec.admission.restrictions));
        sources.extend(
            self.companies
                .iter()
                .map(|r| &r.spec.admission.restrictions),
        );
        sources.extend(self.points.iter().map(|r| &r.spec.admission.restrictions));
        sources.extend(
            self.respondents
                .iter()
                .map(|r| &r.spec.admission.restrictions),
        );
    }
    fn guard<T>(
        &self,
        world: &WorldId,
        sender: &Label,
        context: &ViewContext<'_>,
        materialize: impl FnOnce() -> Result<T, CrosswalkError>,
    ) -> Result<Projected<Result<T, CrosswalkError>>, ClaimError> {
        let mut selections = Vec::new();
        let mut sources = Vec::new();
        self.append_guard_inputs(&mut selections, &mut sources);
        project_filing_calculation(world, &selections, &sources, sender, context, materialize)
    }
    fn resolve(
        &self,
        scope: &FilingDecisionScope,
        query: &CrosswalkQuery,
    ) -> Result<CrosswalkView, CrosswalkError> {
        if self.missing {
            return Err(CrosswalkError::NoProvenance);
        }
        for evidence in self.evidence.values() {
            evidence.check(&query.cut, query.valid_at)?;
        }
        for admission in self
            .links
            .iter()
            .map(|r| &r.spec.admission)
            .chain(self.events.iter().map(|r| &r.spec.admission))
            .chain(self.companies.iter().map(|r| &r.spec.admission))
            .chain(self.points.iter().map(|r| &r.spec.admission))
            .chain(self.respondents.iter().map(|r| &r.spec.admission))
        {
            available(admission, &query.cut)?;
        }
        for respondent in &self.respondents {
            let entity = EntityRef::Company(respondent.spec.company.clone());
            for form in &respondent.spec.forms {
                if !respondent
                    .spec
                    .evidence
                    .iter()
                    .filter_map(|id| self.evidence.get(id))
                    .any(|source| source.supports_form(&respondent.spec.cid, &entity, form))
                {
                    return Err(CrosswalkError::NoProvenance);
                }
            }
        }
        for (refs, origin) in self
            .companies
            .iter()
            .map(|r| (&r.spec.evidence, &r.spec.admission))
            .chain(
                self.points
                    .iter()
                    .map(|r| (&r.spec.evidence, &r.spec.admission)),
            )
            .chain(
                self.respondents
                    .iter()
                    .map(|r| (&r.spec.evidence, &r.spec.admission)),
            )
            .chain(
                self.links
                    .iter()
                    .map(|r| (&r.spec.evidence, &r.spec.admission)),
            )
            .chain(
                self.events
                    .iter()
                    .map(|r| (&r.spec.evidence, &r.spec.admission)),
            )
        {
            for id in refs {
                self.evidence
                    .get(id)
                    .ok_or(CrosswalkError::NoProvenance)?
                    .check_derived_at(origin)?;
            }
        }
        for link in &self.links {
            if !link.spec.valid.contains(query.valid_at) {
                return Err(CrosswalkError::NoIdentity);
            }
            let entity_exists = match &link.spec.entity {
                EntityRef::Company(id) => self.companies.iter().any(|r| &r.spec.id == id),
                EntityRef::KeyPoint(id) => self.points.iter().any(|r| &r.spec.id == id),
            };
            if !entity_exists {
                return Err(CrosswalkError::NoProvenance);
            }
            // Later aliases may enrich the explanation, but cannot repair an
            // identity assertion that lacked its entity at the original cut.
            let entity_existed_at_origin =
                match &link.spec.entity {
                    EntityRef::Company(id) => self.companies.iter().any(|r| {
                        &r.spec.id == id && precedes(&r.spec.admission, &link.spec.admission)
                    }),
                    EntityRef::KeyPoint(id) => self.points.iter().any(|r| {
                        &r.spec.id == id && precedes(&r.spec.admission, &link.spec.admission)
                    }),
                };
            if !entity_existed_at_origin {
                return Err(CrosswalkError::AvailabilityLookahead);
            }
            match &link.spec.method {
                MatchMethod::IssuerExact { evidence } => {
                    if !self.evidence.get(evidence).is_some_and(|source| {
                        source.supports(&link.spec.identifier, &link.spec.entity)
                    }) {
                        return Err(CrosswalkError::NoProvenance);
                    }
                }
                MatchMethod::Statistical { score, .. } => {
                    let binding = score.model_binding();
                    for (grain, pin) in [
                        (SourceGrain::MatchModel, binding.source),
                        (SourceGrain::MethodRegistry, binding.registry),
                    ] {
                        if !link
                            .spec
                            .evidence
                            .iter()
                            .filter_map(|id| self.evidence.get(id))
                            .any(|source| source.matches_pin(grain, pin))
                        {
                            return Err(CrosswalkError::NoProvenance);
                        }
                    }
                }
            }
            if link.spec.identifier.scheme() == IdentifierScheme::FercCid
                && !self.respondents.iter().any(|r| {
                    r.spec.cid == link.spec.identifier
                        && EntityRef::Company(r.spec.company.clone()) == link.spec.entity
                })
            {
                return Err(CrosswalkError::NoProvenance);
            }
            if link.spec.identifier.scheme() == IdentifierScheme::FercCid
                && !self.respondents.iter().any(|r| {
                    r.spec.cid == link.spec.identifier
                        && EntityRef::Company(r.spec.company.clone()) == link.spec.entity
                        && precedes(&r.spec.admission, &link.spec.admission)
                })
            {
                return Err(CrosswalkError::AvailabilityLookahead);
            }
        }
        for event in &self.events {
            let targets = match event.spec.kind {
                LinkEventKind::Retire { link } => [Some(link), None],
                LinkEventKind::Supersede {
                    predecessor,
                    successor,
                } => [Some(predecessor), Some(successor)],
            };
            for target in targets.into_iter().flatten() {
                let dependency = self
                    .links
                    .iter()
                    .find(|link| link.id == target)
                    .ok_or(CrosswalkError::NoProvenance)?;
                if !precedes(&dependency.spec.admission, &event.spec.admission) {
                    return Err(CrosswalkError::AvailabilityLookahead);
                }
            }
        }
        let retired: BTreeSet<_> = self.events.iter().map(event_target).collect();
        let cycles = supersession_cycles(&self.events);
        let mut candidates: Vec<_> = self
            .links
            .iter()
            .map(|link| {
                let (confidence, proposed) = match &link.spec.method {
                    MatchMethod::IssuerExact { .. } => {
                        (CanonicalF64::new(1.0).expect("constant"), LinkState::Known)
                    }
                    MatchMethod::Statistical { score, .. } => (
                        score.posterior(),
                        if score.posterior().get() >= 0.98 {
                            LinkState::Known
                        } else {
                            LinkState::Estimated
                        },
                    ),
                };
                let state = if cycles.contains(&link.id) {
                    LinkState::Conflicted
                } else if retired.contains(&link.id) {
                    LinkState::Retired
                } else if matches!(link.spec.method, MatchMethod::IssuerExact { .. }) {
                    LinkState::Known
                } else {
                    LinkState::Estimated
                };
                LinkView {
                    id: link.id,
                    identifier: link.spec.identifier.clone(),
                    entity: link.spec.entity.clone(),
                    valid: link.spec.valid,
                    method: link.spec.method.clone(),
                    confidence,
                    state,
                    proposed_state: if state == LinkState::Retired {
                        LinkState::Retired
                    } else {
                        proposed
                    },
                    evidence: link.spec.evidence.clone(),
                    recorded: link.spec.admission.clone(),
                }
            })
            .collect();
        let exact: BTreeSet<_> = candidates
            .iter()
            .filter(|v| {
                v.state != LinkState::Retired && matches!(v.method, MatchMethod::IssuerExact { .. })
            })
            .map(|v| &v.entity)
            .collect();
        let conflict = if !cycles.is_empty() || exact.len() > 1 {
            true
        } else if exact.is_empty() {
            let mut weights = BTreeMap::<&EntityRef, CanonicalF64>::new();
            for candidate in candidates.iter().filter(|v| v.state != LinkState::Retired) {
                if let MatchMethod::Statistical { score, .. } = &candidate.method {
                    weights
                        .entry(&candidate.entity)
                        .and_modify(|w| *w = (*w).max(score.weight()))
                        .or_insert(score.weight());
                }
            }
            let mut weights: Vec<_> = weights.into_values().collect();
            weights.sort_by(|a, b| b.cmp(a));
            weights.len() >= 2 && weights[0].get() - weights[1].get() <= 2.0
        } else {
            false
        };
        if conflict {
            for candidate in &mut candidates {
                if candidate.state != LinkState::Retired {
                    candidate.state = LinkState::Conflicted;
                    candidate.proposed_state = LinkState::Conflicted;
                }
            }
        }
        let mut out = Encoder::new(b"fpline.crosswalk.view/1\0");
        out.world(&scope.world);
        out.text(scope.context.as_str());
        out.text(scope.principal.as_str());
        out.digest(scope.observation_policy);
        out.identifier(&query.identifier);
        out.time(query.valid_at);
        out.text(query.cut.anchor().as_str());
        out.u64(query.cut.sequence());
        out.time(query.cut.at());
        if let Some(id) = query.require_link {
            out.byte(1);
            out.digest(id);
        } else {
            out.byte(0);
        }
        out.digest(function_digest());
        for ids in [
            self.links.iter().map(|r| r.id).collect::<BTreeSet<_>>(),
            self.events.iter().map(|r| r.id).collect(),
            self.companies.iter().map(|r| r.digest).collect(),
            self.points.iter().map(|r| r.digest).collect(),
            self.respondents.iter().map(|r| r.digest).collect(),
            self.evidence.keys().copied().collect(),
        ] {
            out.references(&ids);
        }
        Ok(CrosswalkView {
            scope: scope.clone(),
            cut: query.cut.clone(),
            valid_at: query.valid_at,
            identifier: query.identifier.clone(),
            required_link: query.require_link,
            candidates,
            fingerprint: out.finish(),
            evidence: self.evidence.values().map(Evidence::details).collect(),
            companies: self.companies.iter().map(|r| r.spec.clone()).collect(),
            points: self.points.iter().map(|r| r.spec.clone()).collect(),
            respondents: self.respondents.iter().map(|r| r.spec.clone()).collect(),
            events: self.events.iter().map(|r| r.spec.clone()).collect(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinkState {
    Known,
    Estimated,
    Conflicted,
    Retired,
}
#[derive(Clone)]
pub struct LinkView {
    id: Digest,
    identifier: Identifier,
    entity: EntityRef,
    valid: TimeInterval,
    method: MatchMethod,
    confidence: CanonicalF64,
    state: LinkState,
    proposed_state: LinkState,
    evidence: BTreeSet<Digest>,
    recorded: FilingAdmission,
}
impl LinkView {
    pub const fn id(&self) -> Digest {
        self.id
    }
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }
    pub fn entity(&self) -> &EntityRef {
        &self.entity
    }
    pub const fn valid(&self) -> TimeInterval {
        self.valid
    }
    pub const fn confidence(&self) -> CanonicalF64 {
        self.confidence
    }
    pub const fn state(&self) -> LinkState {
        self.state
    }
    pub const fn proposed_state(&self) -> LinkState {
        self.proposed_state
    }
    pub fn method(&self) -> &MatchMethod {
        &self.method
    }
    pub fn evidence(&self) -> &BTreeSet<Digest> {
        &self.evidence
    }
    pub fn recorded(&self) -> &FilingAdmission {
        &self.recorded
    }
}
impl fmt::Debug for LinkView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkView").finish_non_exhaustive()
    }
}
#[derive(Clone)]
pub struct CrosswalkView {
    scope: FilingDecisionScope,
    cut: QueryCut,
    valid_at: Instant,
    identifier: Identifier,
    required_link: Option<Digest>,
    candidates: Vec<LinkView>,
    fingerprint: Digest,
    evidence: Vec<EvidenceView>,
    companies: Vec<CompanySpec>,
    points: Vec<KeyPointSpec>,
    respondents: Vec<JurisdictionalRespondentSpec>,
    events: Vec<LinkEventSpec>,
}
impl CrosswalkView {
    /// Original authority context retained from the history owner. A later
    /// reader's current disclosure purpose never substitutes for this scope.
    pub fn scope(&self) -> &FilingDecisionScope {
        &self.scope
    }
    pub fn cut(&self) -> &QueryCut {
        &self.cut
    }
    pub const fn valid_at(&self) -> Instant {
        self.valid_at
    }
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }
    pub fn candidates(&self) -> &[LinkView] {
        &self.candidates
    }
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
    pub fn evidence(&self) -> &[EvidenceView] {
        &self.evidence
    }
    pub fn companies(&self) -> &[CompanySpec] {
        &self.companies
    }
    pub fn key_points(&self) -> &[KeyPointSpec] {
        &self.points
    }
    pub fn respondents(&self) -> &[JurisdictionalRespondentSpec] {
        &self.respondents
    }
    pub fn lifecycle_events(&self) -> &[LinkEventSpec] {
        &self.events
    }
    fn join(&self, floor: f64) -> Result<DecisionJoin, CrosswalkError> {
        let floor = CanonicalF64::new(floor)
            .map_err(|_| CrosswalkError::Invalid("finite canonical confidence floor required"))?;
        if !(0.0..=1.0).contains(&floor.get()) {
            return Err(CrosswalkError::Invalid("confidence floor outside [0,1]"));
        }
        if self
            .candidates
            .iter()
            .any(|candidate| candidate.state == LinkState::Conflicted)
        {
            return Err(CrosswalkError::ConflictedLinkJoin);
        }
        if self.required_link.is_some_and(|id| {
            self.candidates
                .iter()
                .any(|v| v.id == id && v.state == LinkState::Retired)
        }) {
            return Err(CrosswalkError::NoIdentity);
        }
        let known: Vec<_> = self
            .candidates
            .iter()
            .filter(|v| {
                v.state == LinkState::Known
                    && v.confidence >= floor
                    && self.required_link.is_none_or(|id| id == v.id)
            })
            .collect();
        let entities: BTreeSet<_> = known.iter().map(|v| &v.entity).collect();
        if entities.len() > 1 {
            return Err(CrosswalkError::ConflictedLinkJoin);
        }
        let Some(entity) = entities.into_iter().next() else {
            return Err(
                if self
                    .candidates
                    .iter()
                    .all(|v| v.state == LinkState::Retired)
                {
                    CrosswalkError::NoIdentity
                } else {
                    CrosswalkError::CrosswalkBelowFloor
                },
            );
        };
        let links: BTreeSet<_> = known.iter().map(|v| v.id).collect();
        let mut out = Encoder::new(b"fpline.crosswalk.decision-join/1\0");
        out.digest(self.fingerprint);
        out.raw(&floor.to_le_bytes());
        out.entity(entity);
        out.references(&links);
        Ok(DecisionJoin {
            scope: self.scope.clone(),
            cut: self.cut.clone(),
            valid_at: self.valid_at,
            identifier: self.identifier.clone(),
            entity: entity.clone(),
            confidence: CanonicalF64::new(1.0).expect("issuer-exact confidence"),
            links,
            fingerprint: out.finish(),
            evidence: self.evidence.clone(),
        })
    }
}
impl fmt::Debug for CrosswalkView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CrosswalkView").finish_non_exhaustive()
    }
}
/// A materialized authorized identity decision, not a continuing disclosure
/// grant. Retain CrosswalkRead to re-project under a later recipient/policy.
#[derive(Clone)]
pub struct DecisionJoin {
    scope: FilingDecisionScope,
    cut: QueryCut,
    valid_at: Instant,
    identifier: Identifier,
    entity: EntityRef,
    confidence: CanonicalF64,
    links: BTreeSet<Digest>,
    fingerprint: Digest,
    evidence: Vec<EvidenceView>,
}
impl DecisionJoin {
    pub fn scope(&self) -> &FilingDecisionScope {
        &self.scope
    }
    pub fn cut(&self) -> &QueryCut {
        &self.cut
    }
    pub const fn valid_at(&self) -> Instant {
        self.valid_at
    }
    pub fn identifier(&self) -> &Identifier {
        &self.identifier
    }
    pub fn entity(&self) -> &EntityRef {
        &self.entity
    }
    pub const fn confidence(&self) -> CanonicalF64 {
        self.confidence
    }
    pub fn links(&self) -> &BTreeSet<Digest> {
        &self.links
    }
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
    pub fn evidence(&self) -> &[EvidenceView] {
        &self.evidence
    }
}
impl fmt::Debug for DecisionJoin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecisionJoin").finish_non_exhaustive()
    }
}
#[derive(Clone)]
pub struct CrosswalkRead {
    world: WorldId,
    sender: Label,
    material: Material,
    view: CrosswalkView,
}
impl CrosswalkRead {
    pub fn project(
        &self,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrosswalkView, CrosswalkError>>, ClaimError> {
        self.material
            .guard(&self.world, &self.sender, context, || Ok(self.view.clone()))
    }
    pub fn join(
        &self,
        floor: f64,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<DecisionJoin, CrosswalkError>>, ClaimError> {
        self.material
            .guard(&self.world, &self.sender, context, || self.view.join(floor))
    }
}
impl fmt::Debug for CrosswalkRead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CrosswalkRead").finish_non_exhaustive()
    }
}

/// One previously resolved crosswalk after the complete calculation input set
/// has passed its current disclosure guard. Instances can only be obtained in
/// `project_crosswalk_calculation`'s callback; this is not an admission or a
/// continuing disclosure grant.
pub struct AuthorizedCrosswalk<'a> {
    view: &'a CrosswalkView,
}
impl AuthorizedCrosswalk<'_> {
    pub fn view(&self) -> &CrosswalkView {
        self.view
    }
    /// Preserve the original required-link selection, conflict refusal and
    /// qualification floor. Statistical proposed states are not promoted.
    pub fn join(&self, floor: f64) -> Result<DecisionJoin, CrosswalkError> {
        self.view.join(floor)
    }
}
impl fmt::Debug for AuthorizedCrosswalk<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthorizedCrosswalk")
            .finish_non_exhaustive()
    }
}

/// Project one named, typed calculation across retained crosswalks, official
/// filing selections, and every additional source used to interpret them.
///
/// Every candidate, losing match, lifecycle event and original source that
/// influenced any retained read remains material. The reads' original sender
/// labels are joined with `sender`. The shared filing guard checks that whole
/// set once, so a hidden input suppresses the operation before any identity,
/// chronology, missing-row or downstream-domain diagnostic runs. Wrong worlds
/// and exhausted aggregate bounds likewise return ContentOnly NotFound without
/// invoking `materialize`. Identifier/Log rights do not permit typed payloads.
///
/// Callback arguments preserve `reads` order. Inside the callback, the domain
/// owner validates each view's original scope, cut, valid-at time and identity,
/// and calls `join` at its registered floor. An identity refusal may be retained
/// as an incomplete row; it must never be silently omitted or replaced with a
/// name match. Empty reads are supported for a protected incomplete-input
/// report, and supply no identity qualification.
///
/// This helper neither authenticates the source-owner handoff nor creates a
/// calculation receipt. Retain all opaque reads, selections and admissions and
/// call this boundary again for every subsequent output projection.
/// It does not itself reconstruct filing inputs or compare Kahn workpapers;
/// a permitted downstream composition owner supplies that domain calculation.
#[allow(clippy::too_many_arguments)]
pub fn project_crosswalk_calculation<T, E>(
    world: &WorldId,
    reads: &[&CrosswalkRead],
    selections: &[&FilingSelection],
    additional_sources: &[&SourceRestrictions],
    sender: &Label,
    context: &ViewContext<'_>,
    materialize: impl FnOnce(&[AuthorizedCrosswalk<'_>]) -> Result<T, E>,
) -> Result<Projected<Result<T, E>>, ClaimError>
where
    E: From<RecordError>,
{
    if reads
        .len()
        .checked_add(selections.len())
        .and_then(|count| count.checked_add(additional_sources.len()))
        .is_none_or(|count| count > MAX_RECORD_ITEMS)
        || reads.iter().any(|read| &read.world != world)
    {
        return Ok(Projected::NotFound);
    }
    let mut all_selections = selections.to_vec();
    let mut all_sources = additional_sources.to_vec();
    for read in reads {
        read.material
            .append_guard_inputs(&mut all_selections, &mut all_sources);
        if all_selections
            .len()
            .checked_add(all_sources.len())
            .is_none_or(|count| count > MAX_RECORD_ITEMS)
        {
            return Ok(Projected::NotFound);
        }
    }
    let Ok(sender) = Label::new(
        sender.restrictions().iter().cloned().chain(
            reads
                .iter()
                .flat_map(|read| read.sender.restrictions().iter().cloned()),
        ),
    ) else {
        return Ok(Projected::NotFound);
    };
    project_filing_calculation(
        world,
        &all_selections,
        &all_sources,
        &sender,
        context,
        || {
            let authorized: Vec<_> = reads
                .iter()
                .map(|read| AuthorizedCrosswalk { view: &read.view })
                .collect();
            materialize(&authorized)
        },
    )
}
