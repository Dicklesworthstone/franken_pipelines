//! Material handoffs. The harvester, filing and authority owners establish
//! admissibility and authenticate the issuer. This boundary never guesses
//! identity from a company name, a tariff filename or a public web page.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    PostedIndex,
    Dataset34,
    OperationalArchive,
    Tariff,
    Form2Page313,
    CerOil,
    Design,
}
impl Route {
    pub fn check(self) -> Result<()> {
        match self {
            Self::Dataset34 => Err(Error::Wall),
            Self::OperationalArchive => Err(Error::Terms),
            _ => Ok(()),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::PostedIndex => "ebb.ioc",
            Self::Dataset34 => "ferc.data_api.34",
            Self::OperationalArchive => "ebb.archive",
            Self::Tariff => "ferc.etariff",
            Self::Form2Page313 => "ferc.form2.313",
            Self::CerOil => "cer.throughput",
            Self::Design => "segment-design",
        }
    }
}

/// This observation of source coverage does not create a zero-volume row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gap {
    Missing,
    Unresolved,
    Robots,
    Access,
    Exceeded,
    Cease,
    Drift,
    Stale,
    Quarantined,
}
impl Gap {
    pub const fn refusal(self) -> Error {
        match self {
            Self::Missing => Error::Unavailable,
            Self::Unresolved => Error::Terms,
            Self::Robots => Error::Robots,
            Self::Access => Error::Wall,
            Self::Exceeded => Error::Grant,
            Self::Cease => Error::Cease,
            Self::Drift => Error::Schema,
            Self::Stale => Error::Stale,
            Self::Quarantined => Error::Quarantine,
        }
    }
}

/// The source owner's resolved entity-to-system mapping. A document with
/// the same name but a different world, period or respondent cannot join.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingScope {
    pub(crate) world: WorldId,
    pub(crate) system: ScopeId,
    pub(crate) respondent: FilingRespondent,
    pub(crate) quarter: CivilDate,
    pub(crate) span: TimeInterval,
    pub(crate) identity: Digest,
}
impl FilingScope {
    pub fn new(
        world: WorldId,
        system: ScopeId,
        respondent: FilingRespondent,
        quarter: CivilDate,
        identity: Digest,
    ) -> Result<Self> {
        if !matches!(world, WorldId::ShadowPublic { .. }) {
            return Err(Error::World);
        }
        if quarter.day() != 1
            || !matches!(quarter.month(), 1 | 4 | 7 | 10)
            || !system.as_str().starts_with("SYS-")
        {
            return Err(Error::Support);
        }
        nonzero(identity)?;
        let span = period(quarter, add_months(quarter, 3)?)?;
        Ok(Self {
            world,
            system,
            respondent,
            quarter,
            span,
            identity,
        })
    }
    pub fn quarter(&self) -> CivilDate {
        self.quarter
    }
    pub fn period(&self) -> TimeInterval {
        self.span
    }
    pub fn system(&self) -> &ScopeId {
        &self.system
    }
    pub fn respondent(&self) -> &FilingRespondent {
        &self.respondent
    }
    pub fn world(&self) -> &WorldId {
        &self.world
    }
    pub(crate) fn entity(&self) -> String {
        match &self.respondent {
            FilingRespondent::Cid(cid) => cid.as_str().to_owned(),
            FilingRespondent::Opid(n) => format!("OPID-{n}"),
        }
    }
    pub(crate) fn value(&self) -> V {
        object([
            ("world", text(&self.world)),
            ("system", text(self.system.as_str())),
            ("entity", text(self.entity())),
            ("quarter", text(self.quarter)),
            ("identity", text(self.identity)),
        ])
    }
}

/// Exact source and capture, independent of the parser's filing identifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Raw {
    pub sha256: SourceSha256,
    pub root: Digest,
    pub run: Digest,
}

#[derive(Clone, Eq, PartialEq)]
pub struct Filed {
    pub(crate) scope: FilingScope,
    pub(crate) route: Route,
    pub(crate) raw: Raw,
    pub(crate) fact: FilingFactView,
    pub(crate) act: LegalView,
    pub(crate) restrictions: SourceRestrictions,
    pub(crate) known: QueryCut,
    pub(crate) admitted: Digest,
}
pub(crate) fn authorized<T>(
    v: std::result::Result<
        Projected<std::result::Result<T, fpline_claim::RecordError>>,
        fpline_claim::ClaimError,
    >,
) -> Result<T> {
    match v {
        Ok(Projected::Visible(Ok(v))) => Ok(v),
        _ => Err(Error::Grant),
    }
}
/// A full capacity-right projection, including its evidence and calendar.
/// This is distinct from access to a source inventory or individual field.
pub const FIRM_RIGHT_FIELD: &str = "firm.right";

/// Authorize a projection against the current disclosure policy and both
/// delivery forms. Callers restore the complete authenticated restrictions.
pub fn access(
    world: &WorldId,
    restrictions: &SourceRestrictions,
    key: Digest,
    view: &ViewContext<'_>,
) -> Result<()> {
    access_field(world, restrictions, key, view, FIRM_RIGHT_FIELD)
}

pub(crate) fn access_field(
    world: &WorldId,
    restrictions: &SourceRestrictions,
    key: Digest,
    view: &ViewContext<'_>,
    field: &str,
) -> Result<()> {
    if view.viewer.world() != world {
        return Err(Error::World);
    }
    if !matches!(view.viewer.recipient(), Recipient::Principal(_))
        || !matches!(view.usage.venue, DisclosureVenue::Internal(_))
        || view.usage.form != DisclosureForm::TypedValue
    {
        return Err(Error::Grant);
    }
    // The generic guard checks requested fields against the grant. This
    // projection always emits the whole material field. An empty request
    // (or one for a different field) cannot narrow the actual disclosure.
    let material = id(field)?;
    if restrictions.rights.sources().iter().any(|source| {
        view.usage
            .sources
            .get(source)
            .is_none_or(|used| !used.fields.contains(&material))
    }) {
        return Err(Error::Grant);
    }
    // The canonical record can include shipper, point or agreement text.
    // Always check both forms, even when looking up only its calendar.
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        let mut usage = view.usage.clone();
        usage.form = form;
        let current = ViewContext {
            viewer: view.viewer,
            policy: view.policy,
            usage: &usage,
        };
        let output = GuardedOutput {
            world,
            label: &restrictions.label,
            rights: &restrictions.rights,
            digest: key,
            existence: &Existence::ContentOnly,
        };
        if !matches!(
            guard(Some(output), &current, || ()),
            Ok(Projected::Visible(()))
        ) {
            return Err(Error::Grant);
        }
    }
    Ok(())
}
impl Filed {
    /// Consume the actual guarded ff_ and its issuer's lf_. Calendar time,
    /// source publication, admission and the viewer's clock all stay distinct.
    #[allow(clippy::too_many_arguments)]
    pub fn from_admitted(
        scope: FilingScope,
        route: Route,
        raw: Raw,
        row: &FilingFact,
        filing: &LegalFact,
        admission: &FilingAdmission,
        known: &QueryCut,
        view: &ViewContext<'_>,
    ) -> Result<Self> {
        route.check()?;
        let (fact, leaf) = authorized(SourceRestrictions::from_filing(row, view))?;
        let (act, issuer) = authorized(SourceRestrictions::from_legal(filing, view))?;
        if !row.verify_identity()
            || !filing.verify_identity()
            || raw.sha256 != fact.source_sha256()
            || !act.provenance().sources.contains(&raw.sha256)
            || fact.filing_act() != act.id()
            || act.kind() != LegalKind::FilingAct
            || fact.filing_id() != &act.instrument().identity
        {
            return Err(Error::Replay);
        }
        if fact.world() != &scope.world || act.world() != &scope.world {
            return Err(Error::World);
        }
        let cell = &fact.key().cell;
        if cell.respondent != scope.respondent {
            return Err(Error::Support);
        }
        let admitted = admission.fingerprint().map_err(|_| Error::Replay)?;
        if known.at() > view.viewer.at()
            || admission.sequence > known.sequence()
            || !admission.available_to_decider.available_by(known.at())
            || !fact.publication_time().available_by(known.at())
            || !act.time().publication_time().available_by(known.at())
            || !act
                .time()
                .record_time()
                .supported()
                .available_by(known.at())
        {
            return Err(Error::Future);
        }
        if act.status() != LegalStatus::Filed || fact.filing_status() != LegalStatus::Filed {
            return Err(Error::Authority);
        }
        if !admission
            .restrictions
            .rights
            .sources()
            .iter()
            .any(|s| s.source.as_bytes() == raw.sha256.as_bytes())
        {
            return Err(Error::Grant);
        }
        nonzero(raw.root)?;
        nonzero(raw.run)?;
        let restrictions = leaf
            .join(&issuer)
            .and_then(|r| r.join(&admission.restrictions))
            .and_then(|r| {
                Ok(SourceRestrictions {
                    label: r.label.join(&Label::new([Restriction::Internal])?)?,
                    rights: r.rights,
                })
            })
            .map_err(|_| Error::Grant)?;
        let field = if route == Route::CerOil {
            CER_OIL_FIELD
        } else {
            FIRM_RIGHT_FIELD
        };
        access_field(&scope.world, &restrictions, fact.digest(), view, field)?;
        let FilingPeriod::Duration(span) = cell.period else {
            return Err(Error::Support);
        };
        let respondent_issuer = matches!(act.issuer(),Issuer::Transporter(cid)|Issuer::Operator(cid) if cid.as_str()==scope.entity());
        let valid = match route {
            Route::PostedIndex => {
                matches!(&cell.form,FilingForm::Other(f) if f.as_str()=="form-549b")
                    && span == scope.span
                    && act.time().effective().contains_interval(span)
                    && known.at() >= span.start()
                    && respondent_issuer
            }
            Route::Tariff => {
                matches!(&cell.form,FilingForm::Other(f) if f.as_str()=="etariff")
                    && (respondent_issuer || matches!(act.issuer(), Issuer::Ferc))
                    && span.contains_interval(scope.span)
                    && act.time().effective().contains_interval(scope.span)
            }
            Route::Form2Page313 => {
                matches!(cell.form, FilingForm::Form2 | FilingForm::Form2A)
                    && respondent_issuer
                    && act.time().effective().contains_interval(span)
                    && span == scope.span
                    && matches!(&cell.locator,fpline_claim::FilingLocator::PageLine{page,..} if page=="313")
            }
            Route::CerOil => {
                matches!(&cell.form, FilingForm::Cer(_))
                    && scope.span.contains_interval(span)
                    && act.time().effective().contains_interval(span)
                    && matches!(act.issuer(), Issuer::Cer)
            }
            Route::Design => {
                matches!(&cell.form,FilingForm::Other(f) if f.as_str()=="segment-design")
                    && span.contains_interval(scope.span)
                    && act.time().effective().contains_interval(scope.span)
                    && respondent_issuer
            }
            Route::OperationalArchive | Route::Dataset34 => false,
        };
        if !valid {
            return Err(Error::Support);
        }
        Ok(Self {
            scope,
            route,
            raw,
            fact,
            act,
            restrictions,
            known: known.clone(),
            admitted,
        })
    }
    pub fn id(&self) -> &FilingFactId {
        self.fact.id()
    }
    pub fn vintage(&self) -> FilingVintage {
        self.fact.key().vintage
    }
    pub fn source(&self) -> Raw {
        self.raw
    }
    pub fn route(&self) -> Route {
        self.route
    }
    pub(crate) fn compatible(&self, primary: &Filed, route: Route) -> Result<()> {
        if self.route != route || self.scope != primary.scope {
            return Err(Error::Support);
        }
        check_cut(&self.known, &primary.known)?;
        if self.fact.key().vintage != primary.fact.key().vintage {
            return Err(Error::Vintage);
        }
        Ok(())
    }
    pub(crate) fn citation(&self) -> V {
        let v = match self.fact.key().vintage {
            FilingVintage::OriginallyFiled => "original".to_owned(),
            FilingVintage::Amended(n) => format!("amended-{n}"),
            FilingVintage::Resubmitted(n) => format!("resubmitted-{n}"),
        };
        object([
            ("source", text(self.route.name())),
            ("ff", text(self.id().as_str())),
            ("lf", text(self.act.id())),
            ("sha256", text(self.raw.sha256.to_hex())),
            ("root", text(self.raw.root)),
            ("run", text(self.raw.run)),
            ("vintage", text(v)),
            ("admission", text(self.admitted)),
            ("known", cut_value(&self.known)),
        ])
    }
}
