//! One immutable book per (world, system, filer). A snapshot is a complete
//! observation, not a patch over the last quarter's list of customers.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Vintage {
    LatestAtCut,
    OriginallyFiled,
    Quarter(CivilDate),
}

pub(crate) struct Right {
    pub(crate) id: RuntimeId,
    pub(crate) legal: LegalFact,
    pub(crate) scope: FilingScope,
    pub(crate) known: QueryCut,
    pub(crate) terms: PostedTerms,
    pub(crate) end: CivilDate,
    pub(crate) finding: Finding,
    pub(crate) restrictions: SourceRestrictions,
    body: V,
}

impl Right {
    fn build(
        key: Digest,
        lines: Vec<&IndexLine>,
        joins: &Joins,
        prior: Option<&Right>,
        view: &ViewContext<'_>,
    ) -> Result<Self> {
        let first = lines.first().copied().ok_or(Error::Unavailable)?;
        let source = &first.detail;
        let scope = &source.scope;
        let mut terms = first.terms.clone();
        let (end, interval) = terms.term()?;
        let mut detail = Vec::new();
        let mut sources = BTreeMap::new();
        // A repeated key is one path. Preserve every amount with its source.
        // Only display an amount on the path itself when the details agree.
        for row in lines {
            let mut common = row.terms.clone();
            common.mdq = first.terms.mdq.clone();
            common.msq = first.terms.msq.clone();
            if common != first.terms {
                return Err(Error::Support);
            }
            if row.terms.mdq != terms.mdq {
                terms.mdq = None
            }
            if row.terms.msq != terms.msq {
                terms.msq = None
            }
            if joins.agreement.is_some() && row.terms != first.terms {
                return Err(Error::Authority);
            }
            detail.push(row.value());
            for f in std::iter::once(&row.detail).chain(&row.related) {
                sources.insert(f.id(), f);
            }
        }
        let finding = joins.evaluate(first, end)?;
        for f in joins.sources() {
            sources.insert(f.id(), f);
        }
        let mut restrictions = source.restrictions.clone();
        let mut provenance = RecordProvenance::default();
        let mut material = BTreeSet::new();
        for f in sources.values() {
            restrictions = restrictions
                .join(&f.restrictions)
                .map_err(|_| Error::Grant)?;
            provenance.sources.insert(f.raw.sha256);
            provenance.legal_facts.insert(f.act.id());
            material.insert(RecordInputId::Source(f.raw.sha256));
            material.insert(RecordInputId::Legal(f.act.id()));
        }
        if let Some(a) = &joins.agreement {
            restrictions = restrictions
                .join(&a.restrictions)
                .map_err(|_| Error::Grant)?;
            provenance.legal_facts.insert(a.fact.id());
            material.insert(RecordInputId::Legal(a.fact.id()));
        }
        if let Some(p) = prior {
            restrictions = restrictions
                .join(&p.restrictions)
                .map_err(|_| Error::Grant)?;
        }
        access(&scope.world, &restrictions, source.fact.digest(), view)?;
        let body = object([
            ("schema", text("fpline.capacity-right/1")),
            ("scope", scope.value()),
            ("instrument", text(key)),
            ("jurisdictional_basis", text("Part284")),
            ("parent", V::Null),
            ("deliverability_envelope", V::Null),
            ("legal_status", text("filed")),
            ("as_known", cut_value(&source.known)),
            (
                "as_effective",
                object([
                    ("from", instant(interval.start())),
                    ("until", instant(interval.end())),
                ]),
            ),
            ("supersedes", prior.map_or(V::Null, |p| text(p.id.as_str()))),
            ("issuing_act", text(source.act.id())),
            ("terms", terms.value(end)),
            ("details", V::Array(detail)),
            (
                "evidence",
                V::Array(sources.values().map(|f| f.citation()).collect()),
            ),
            ("findings", finding.value.clone()),
        ]);
        let digest = pin(&body)?;
        let right_id = RuntimeId::parse(&format!("cr_{digest}")).map_err(|_| Error::Replay)?;
        let issuer_time = source.act.time();
        let spec = LegalFactSpec {
            kind: LegalKind::CapacityRight,
            issuer: source.act.issuer().clone(),
            instrument: LegalInstrument {
                identity: id(&format!("path-{key}"))?,
                version: id(right_id.as_str())?,
                locator: source.act.instrument().locator.clone(),
            },
            act: source.act.act().clone(),
            payload: LegalPayload::right(id(terms.contract.as_str())?, digest)
                .map_err(|_| Error::Replay)?,
            time: LegalTime::new(
                issuer_time.act_time(),
                interval,
                issuer_time.publication_time(),
                issuer_time.record_time(),
            ),
            status: LegalStatus::Filed,
            retroactivity: source.act.retroactivity().clone(),
            jurisdiction: source.act.jurisdiction().clone(),
            record_support: None,
            conditions: source.act.conditions().clone(),
            refund_conditions: source.act.refund_conditions().clone(),
            provenance,
            input_restrictions: material
                .into_iter()
                .map(|k| (k, restrictions.clone()))
                .collect(),
            confidentiality: restrictions.label.clone(),
            rights: restrictions.rights.clone(),
            existence: Existence::ContentOnly,
        };
        let legal = match prior {
            None => LegalFact::from_admitted_act(spec, &restrictions.label),
            Some(p) => LegalFact::supersede(
                &p.legal,
                spec,
                LegalChange::Correction,
                BTreeSet::new(),
                &restrictions.label,
            ),
        }
        .map_err(|_| Error::Supersession)?;
        let right = Self {
            id: right_id,
            legal,
            scope: scope.clone(),
            known: source.known.clone(),
            terms,
            end,
            finding,
            restrictions,
            body,
        };
        right.dates()?;
        Ok(right)
    }

    fn project(&self, cut: &QueryCut, view: &ViewContext<'_>) -> Result<RightView> {
        access(
            &self.scope.world,
            &self.restrictions,
            self.legal.id().digest(),
            view,
        )?;
        check_cut(&self.known, cut)?;
        if cut.at() > view.viewer.at() {
            return Err(Error::Future);
        }
        let (legal, _) = authorized(SourceRestrictions::from_legal(&self.legal, view))?;
        Ok(RightView {
            id: self.id.clone(),
            body: self.body.clone(),
            restrictions: self.restrictions.clone(),
            legal,
            authority: self.finding.eligible.as_ref().map(|(_, _, a)| a.clone()),
            events: self.dates()?,
        })
    }
}

/// A private projection for this read only. Persist the book and project it
/// again on later reads so a revoked grant cannot be reused.
pub struct RightView {
    id: RuntimeId,
    body: V,
    restrictions: SourceRestrictions,
    legal: LegalView,
    authority: Option<LegalView>,
    events: Vec<DecisionEvent>,
}
impl RightView {
    pub fn id(&self) -> &RuntimeId {
        &self.id
    }
    pub fn body(&self) -> &V {
        &self.body
    }
    /// Retained source policy for a derived projection. A reader must
    /// reapply it to the current viewer before opening the stored body.
    pub fn restrictions(&self) -> &SourceRestrictions {
        &self.restrictions
    }
    pub fn canonical(&self) -> Result<Vec<u8>> {
        bytes(&self.body)
    }
    pub fn legal(&self) -> &LegalView {
        &self.legal
    }
    pub fn events(&self) -> &[DecisionEvent] {
        &self.events
    }
    pub fn notice_authority(&self) -> Option<&LegalView> {
        self.authority.as_ref()
    }
}

struct Edition {
    known: QueryCut,
    scope: FilingScope,
    vintage: FilingVintage,
    rights: BTreeMap<Digest, Right>,
    digest: Digest,
}
#[derive(Default)]
pub struct Book {
    editions: Vec<Edition>,
}

// Always use instrument-key order, both at publication and on replay.
pub(crate) fn snapshot_digest<'a>(
    scope: &FilingScope,
    cut: &QueryCut,
    rights: impl Iterator<Item = (&'a RuntimeId, LegalFactId)>,
) -> Result<Digest> {
    pin(&object([
        ("schema", text("fpline.firm-snapshot/1")),
        ("scope", scope.value()),
        ("known", cut_value(cut)),
        (
            "rights",
            V::Array(
                rights
                    .map(|(right, legal)| {
                        object([("right", text(right.as_str())), ("legal", text(legal))])
                    })
                    .collect(),
            ),
        ),
    ]))
}

impl Book {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append one quarter or issuer amendment atomically. Attach joins by
    /// the exact detail fact, never by shipper text or an array offset.
    pub fn append(
        &mut self,
        lines: &[IndexLine],
        joins: &BTreeMap<FilingFactId, Joins>,
        view: &ViewContext<'_>,
    ) -> Result<Digest> {
        self.append_checked(lines, joins, view, |right| {
            if right.events().is_empty() {
                Err(Error::Orphan)
            } else {
                Ok(())
            }
        })
    }

    /// Validate each projected right in the owning calendar before making
    /// the edition visible. A refused date leaves this book unchanged.
    pub fn append_checked(
        &mut self,
        lines: &[IndexLine],
        joins: &BTreeMap<FilingFactId, Joins>,
        view: &ViewContext<'_>,
        mut validate: impl FnMut(&RightView) -> Result<()>,
    ) -> Result<Digest> {
        let first = &lines.first().ok_or(Error::Unavailable)?.detail;
        let scope = &first.scope;
        let cut = &first.known;
        let vintage = first.fact.key().vintage;
        if cut.at() > view.viewer.at() {
            return Err(Error::Future);
        }
        let mut grouped: BTreeMap<Digest, BTreeMap<FilingFactId, &IndexLine>> = BTreeMap::new();
        let mut all = BTreeSet::new();
        for line in lines {
            line.validate(first)?;
            if !all.insert(line.detail.id()) {
                return Err(Error::Replay);
            }
            grouped
                .entry(line.terms.identity(scope)?)
                .or_default()
                .insert(line.detail.id().clone(), line);
        }
        if joins.keys().any(|k| !all.contains(k)) {
            return Err(Error::Support);
        }
        let repeat = self.editions.iter().position(|e| e.known == *cut);
        let preceding = &self.editions[..repeat.unwrap_or(self.editions.len())];
        if let Some(last) = preceding.last() {
            if last.scope.world != scope.world {
                return Err(Error::World);
            }
            if last.scope.system != scope.system || last.scope.respondent != scope.respondent {
                return Err(Error::Support);
            }
            let revision = match (last.vintage, vintage) {
                (
                    FilingVintage::OriginallyFiled,
                    FilingVintage::Amended(_) | FilingVintage::Resubmitted(_),
                ) => true,
                (FilingVintage::Amended(a), FilingVintage::Amended(b))
                | (FilingVintage::Resubmitted(a), FilingVintage::Resubmitted(b)) => b > a,
                _ => false,
            };
            if last.known.sequence() >= cut.sequence()
                || last.known.at() > cut.at()
                || last.scope.quarter > scope.quarter
                || (last.scope.quarter == scope.quarter && !revision)
            {
                return Err(Error::Supersession);
            }
        }
        let mut rights = BTreeMap::new();
        let empty = Joins::default();
        for (key, rows) in grouped {
            let mut attached = rows.keys().filter_map(|id| joins.get(id));
            let evidence = attached.next().unwrap_or(&empty);
            // Owners may join by detail or by instrument. Collapse only
            // identical evidence, including the source cut and grants.
            if attached.any(|also| also != evidence) {
                return Err(Error::Support);
            }
            let prev = preceding.iter().rev().find_map(|e| e.rights.get(&key));
            rights.insert(
                key,
                Right::build(key, rows.into_values().collect(), evidence, prev, view)?,
            );
        }
        for right in rights.values() {
            validate(&right.project(cut, view)?)?;
        }
        let digest = snapshot_digest(scope, cut, rights.values().map(|r| (&r.id, r.legal.id())))?;
        if let Some(i) = repeat {
            return if self.editions[i].digest == digest {
                Ok(digest)
            } else {
                Err(Error::Supersession)
            };
        }
        self.editions.push(Edition {
            known: cut.clone(),
            scope: scope.clone(),
            vintage,
            rights,
            digest,
        });
        Ok(digest)
    }

    /// An exact content address pins a single vintage. No implicit fallback
    /// to the latest version, including when an authorization has changed.
    pub fn right(
        &self,
        id: &RuntimeId,
        cut: &QueryCut,
        view: &ViewContext<'_>,
    ) -> Result<RightView> {
        if !id.as_str().starts_with("cr_") {
            return Err(Error::Support);
        }
        let right = self
            .editions
            .iter()
            .flat_map(|e| e.rights.values())
            .find(|row| row.id == *id)
            .ok_or(Error::Unavailable)?;
        right.project(cut, view)
    }

    pub(crate) fn selected(
        &self,
        cut: &QueryCut,
        vintage: Option<Vintage>,
        view: &ViewContext<'_>,
    ) -> Result<&BTreeMap<Digest, Right>> {
        if cut.at() > view.viewer.at() {
            return Err(Error::Future);
        }
        let mut selected = None;
        let mut count = 0;
        let mut later = None;
        let authorize = |e: &Edition| -> Result<()> {
            for right in e.rights.values() {
                access(
                    &right.scope.world,
                    &right.restrictions,
                    right.legal.id().digest(),
                    view,
                )?;
            }
            Ok(())
        };
        for e in &self.editions {
            if let Some(Vintage::Quarter(q)) = vintage
                && q != e.scope.quarter
            {
                continue;
            }
            if vintage == Some(Vintage::OriginallyFiled)
                && e.vintage != FilingVintage::OriginallyFiled
            {
                continue;
            }
            if e.known.at() > cut.at() || e.known.sequence() > cut.sequence() {
                later.get_or_insert(e);
                continue;
            }
            // Anchor mismatches and ambiguous vintages disclose existence.
            authorize(e)?;
            check_cut(&e.known, cut)?;
            count += 1;
            selected = Some(&e.rights);
        }
        if count > 1 && vintage.is_none() {
            return Err(Error::Vintage);
        }
        // A future edition must not influence a successful historical
        // read. Only consult its grant when it would explain an empty result.
        if let Some(rows) = selected {
            return Ok(rows);
        }
        if let Some(future) = later {
            authorize(future)?;
            return Err(Error::Future);
        }
        Err(Error::Unavailable)
    }

    pub fn snapshot(
        &self,
        cut: &QueryCut,
        vintage: Option<Vintage>,
        view: &ViewContext<'_>,
    ) -> Result<Vec<RightView>> {
        self.selected(cut, vintage, view)?
            .values()
            .map(|r| r.project(cut, view))
            .collect()
    }
}
