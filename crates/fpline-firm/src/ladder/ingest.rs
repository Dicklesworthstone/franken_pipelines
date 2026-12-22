//! Reconstruct the ordered BD-138 snapshot commitment while streaming
//! canonical bodies. A subset, duplicate, mixed edition or altered right
//! cannot acquire the digest of the complete snapshot.
use super::*;

pub(super) fn get<'a>(v: &'a V, key: &str) -> Result<&'a V> {
    v.get(key).ok_or(Error::Replay)
}
pub(super) fn field<'a>(v: &'a V, key: &str) -> Result<&'a str> {
    get(v, key)?.as_str().ok_or(Error::Replay)
}
pub(super) fn array<'a>(v: &'a V, key: &str) -> Result<&'a [V]> {
    match get(v, key)? {
        V::Array(items) => Ok(items),
        _ => Err(Error::Replay),
    }
}
fn digest(v: &V, key: &str) -> Result<Digest> {
    Digest::parse_hex(field(v, key)?).map_err(|_| Error::Replay)
}
fn flag(v: &V) -> Result<Option<bool>> {
    match v {
        V::Bool(b) => Ok(Some(*b)),
        other if other == &unknown() => Ok(None),
        _ => Err(Error::Replay),
    }
}
fn rate_basis(terms: &V, findings: &V) -> Result<RateBasis> {
    let posted = flag(get(terms, "negotiated_flag")?)?;
    let rate = get(findings, "rate_basis")?;
    if rate == &unknown() {
        return Ok(match posted {
            Some(true) => RateBasis::Negotiated,
            Some(false) => RateBasis::NonNegotiated,
            None => RateBasis::Unknown,
        });
    }
    let basis = match field(rate, "kind")? {
        "max_recourse" => RateBasis::Maximum,
        "discounted" => RateBasis::Discounted,
        "negotiated" => RateBasis::Negotiated,
        _ => return Err(Error::Replay),
    };
    if posted.is_some() && basis.negotiated() != posted {
        return Err(Error::Support);
    }
    Ok(basis)
}

#[derive(PartialEq, Eq)]
struct Posting {
    source: SourceSha256,
    vintage: String,
    root: Digest,
    run: Digest,
    admission: Digest,
}
impl Posting {
    fn read(citation: &V, known: &QueryCut) -> Result<Self> {
        if field(citation, "source")? != Route::PostedIndex.name()
            || bytes(get(citation, "known")?)? != bytes(&cut_value(known))?
        {
            return Err(Error::Replay);
        }
        let vintage = field(citation, "vintage")?;
        if vintage != "original"
            && !["amended-", "resubmitted-"].iter().any(|prefix| {
                vintage
                    .strip_prefix(*prefix)
                    .is_some_and(|s| s.parse::<u32>().is_ok_and(|n| n > 0 && n.to_string() == s))
            })
        {
            return Err(Error::Vintage);
        }
        let out = Self {
            source: SourceSha256::parse_hex(field(citation, "sha256")?)
                .map_err(|_| Error::Replay)?,
            vintage: vintage.to_owned(),
            root: digest(citation, "root")?,
            run: digest(citation, "run")?,
            admission: digest(citation, "admission")?,
        };
        for d in [out.root, out.run, out.admission] {
            nonzero(d)?;
        }
        Ok(out)
    }
}

/// The source owner must authorize the whole edition, including joined
/// sources and rejections, before exposing any part of this view.
pub struct Builder {
    world: WorldId,
    cid: ScopeId,
    quarter: CivilDate,
    cut: QueryCut,
    expected: Digest,
    scope: Option<FilingScope>,
    posting: Option<Posting>,
    basis: Option<(PostedUnit, ClauseId)>,
    instruments: BTreeMap<Digest, (RuntimeId, LegalFactId)>,
    entries: BTreeMap<FilingFactId, Entry>,
    failed: Option<Error>,
}
impl Builder {
    pub fn new(
        world: &WorldId,
        cid: &str,
        quarter: CivilDate,
        cut: &QueryCut,
        snapshot: Digest,
    ) -> Result<Self> {
        if !matches!(world, WorldId::ShadowPublic { .. }) {
            return Err(Error::World);
        }
        if cid.len() != 7
            || !cid.starts_with('C')
            || !cid.as_bytes()[1..].iter().all(u8::is_ascii_digit)
            || quarter.day() != 1
            || !matches!(quarter.month(), 1 | 4 | 7 | 10)
        {
            return Err(Error::Support);
        }
        nonzero(snapshot)?;
        Ok(Self {
            world: world.clone(),
            cid: id(cid)?,
            quarter,
            cut: cut.clone(),
            expected: snapshot,
            scope: None,
            posting: None,
            basis: None,
            instruments: BTreeMap::new(),
            entries: BTreeMap::new(),
            failed: None,
        })
    }

    /// Check one authorized canonical body and its accompanying LegalFact.
    /// A failed append poisons the fold, even if the caller ignores the error.
    pub fn push(&mut self, right: &str, legal: &str, canonical: &[u8]) -> Result<()> {
        if let Some(error) = self.failed {
            return Err(error);
        }
        let result = self.ingest(right, legal, canonical);
        self.failed = result.as_ref().err().copied();
        result
    }

    fn ingest(&mut self, right: &str, legal: &str, canonical: &[u8]) -> Result<()> {
        if right != format!("cr_{}", hash(canonical)) {
            return Err(Error::Replay);
        }
        let rid = RuntimeId::parse(right).map_err(|_| Error::Replay)?;
        let lf = LegalFactId::parse(legal).map_err(|_| Error::Replay)?;
        let body = fpline_formats::json::parse(canonical).map_err(|_| Error::Replay)?;
        if bytes(&body)? != canonical
            || field(&body, "schema")? != "fpline.capacity-right/1"
            || field(&body, "jurisdictional_basis")? != "Part284"
            || get(&body, "parent")? != &V::Null
            || field(&body, "legal_status")? != "filed"
            || bytes(get(&body, "as_known")?)? != bytes(&cut_value(&self.cut))?
        {
            return Err(Error::Replay);
        }
        let raw_scope = get(&body, "scope")?;
        let scope = FilingScope::new(
            self.world.clone(),
            id(field(raw_scope, "system")?)?,
            FilingRespondent::Cid(self.cid.clone()),
            self.quarter,
            digest(raw_scope, "identity")?,
        )?;
        if bytes(raw_scope)? != bytes(&scope.value())?
            || self
                .scope
                .as_ref()
                .is_some_and(|previous| previous != &scope)
        {
            return Err(Error::Support);
        }
        self.scope = Some(scope);
        let key = digest(&body, "instrument")?;
        if self.instruments.insert(key, (rid.clone(), lf)).is_some() {
            return Err(Error::Replay);
        }
        let mut sources = BTreeMap::new();
        for citation in array(&body, "evidence")? {
            let ff = field(citation, "ff")?;
            if sources.insert(ff, citation).is_some() {
                return Err(Error::Replay);
            }
        }
        let terms = get(&body, "terms")?;
        let details = array(&body, "details")?;
        if details.is_empty() {
            return Err(Error::Replay);
        }
        for detail in details {
            if field(detail, "grain")? != "contract_path_detail"
                || field(detail, "evidence")? != "Reported"
            {
                return Err(Error::Replay);
            }
            let ff = field(detail, "ff")?;
            let citation = sources.get(ff).ok_or(Error::Replay)?;
            let posting = Posting::read(citation, &self.cut)?;
            if self
                .posting
                .as_ref()
                .is_some_and(|previous| previous != &posting)
            {
                return Err(Error::Vintage);
            }
            self.posting = Some(posting);
            let outcome = match field(terms, "kind")? {
                "firm_storage" => Outcome::Storage,
                "firm_transport" => self.transport(terms, get(&body, "findings")?, detail)?,
                _ => return Err(Error::Replay),
            };
            self.insert(
                ff,
                Entry {
                    right: Some(rid.clone()),
                    outcome,
                },
            )?;
        }
        Ok(())
    }

    fn transport(&mut self, terms: &V, findings: &V, detail: &V) -> Result<Outcome> {
        let term = get(terms, "term")?;
        let last = get(term, "last_service_date")?;
        if last == &unknown() {
            return Ok(Outcome::Rejected(Error::Orphan));
        }
        let expiry: CivilDate = last
            .as_str()
            .ok_or(Error::Replay)?
            .parse()
            .map_err(|_| Error::Replay)?;
        if field(term, "basis")? != "posted_civil_day"
            || field(term, "end_exclusive")?
                != expiry
                    .checked_add_days(1)
                    .map_err(|_| Error::Support)?
                    .to_string()
        {
            return Err(Error::Replay);
        }
        // The right-level amount can be unknown when its details differ.
        // Each path row is measured at its own supported, reported amount.
        let daily = get(detail, "mdq")?;
        if daily == &unknown() {
            return Ok(Outcome::MissingMdq);
        }
        let amount = get(daily, "amount")?;
        let unit = match field(amount, "unit")? {
            "Dth" => PostedUnit::Dth,
            "Mcf" => PostedUnit::Mcf,
            "MMBtu" => PostedUnit::MMBtu,
            _ => return Err(Error::Support),
        };
        let observed = Daily {
            amount: Amount::reported(field(amount, "token")?, unit)?,
            clause: ClauseId::parse(field(daily, "clause")?).map_err(|_| Error::Replay)?,
        };
        if bytes(&observed.canonical())? != bytes(daily)? {
            return Err(Error::Replay);
        }
        let basis = (unit, observed.clause);
        if self
            .basis
            .as_ref()
            .is_some_and(|previous| previous != &basis)
        {
            return Err(Error::Support);
        }
        self.basis = Some(basis);
        Ok(Outcome::Path(Path {
            contract: ContractId::parse(field(terms, "contract")?).map_err(|_| Error::Replay)?,
            expiry,
            amount: observed.amount.value(),
            rate: rate_basis(terms, findings)?,
            affiliate: flag(get(get(terms, "holder")?, "affiliate")?)?,
        }))
    }

    fn insert(&mut self, raw: &str, entry: Entry) -> Result<()> {
        let ff = FilingFactId::parse(raw).map_err(|_| Error::Replay)?;
        Digest::parse_hex(raw.strip_prefix("ff_").ok_or(Error::Replay)?)
            .map_err(|_| Error::Replay)?;
        if self.entries.insert(ff, entry).is_some() {
            return Err(Error::Replay);
        }
        Ok(())
    }

    /// Admission withholds the entire cr_ for an undated detail (151).
    /// Preserve the original ff_ and distinguish it from a known zero.
    pub fn rejected(&mut self, ff: &FilingFactId, error: Error) -> Result<()> {
        if let Some(previous) = self.failed {
            return Err(previous);
        }
        let result = match error {
            Error::Orphan | Error::Unavailable | Error::Support => self.insert(
                ff.as_str(),
                Entry {
                    right: None,
                    outcome: Outcome::Rejected(error),
                },
            ),
            _ => Err(error),
        };
        self.failed = result.as_ref().err().copied();
        result
    }

    pub fn finish(self) -> Result<Ladder> {
        if let Some(error) = self.failed {
            return Err(error);
        }
        let scope = self.scope.ok_or(Error::Unavailable)?;
        let posting = self.posting.ok_or(Error::Unavailable)?;
        let snapshot = book::snapshot_digest(
            &scope,
            &self.cut,
            self.instruments.values().map(|(rid, lf)| (rid, *lf)),
        )?;
        if snapshot != self.expected {
            return Err(Error::Replay);
        }
        Ladder::calculate(
            scope,
            snapshot,
            posting.source,
            &posting.vintage,
            self.basis.ok_or(Error::Unavailable)?,
            self.entries,
        )
    }
}
