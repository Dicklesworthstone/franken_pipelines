//! Local, read-only restart path. Only a service which checked an assembled
//! book and its source ledger can issue a replay reference for this data
//! directory. The reference binds the world, source cuts and all material
//! restrictions. It conveys neither a grant nor a new source admission.
//!
//! The private index contains selectors and storage metadata only. A reader
//! cannot open a protected row until the current policy and every underlying
//! captured input have been rechecked. The cache is never an issuer act.
use super::*;
use crate::fuel_inputs::codec::atoms as a;
use fpline_claim::{DisclosureForm, Existence, GuardedOutput, LegalFactId, guard};
use fpline_core::hash::{hash, keyed_hash};
use fpline_object::CasStore;

const MAX_INDEX: usize = 32 * 1024 * 1024;
const MAX_EDITION: usize = 256 * 1024 * 1024;
const MAX_LINES: usize = fpline_harvest::ebb_ioc::ROW_LIMIT;

fn get<'a>(v: &'a J, k: &str) -> Result<&'a J> {
    v.get(k).ok_or(Error::Replay)
}
fn field<'a>(v: &'a J, k: &str) -> Result<&'a str> {
    get(v, k)?.as_str().ok_or(Error::Replay)
}
fn digest(v: &J, k: &str) -> Result<Digest> {
    Digest::parse_hex(field(v, k)?).map_err(|_| Error::Replay)
}
fn boolean(v: &J, k: &str) -> Result<bool> {
    match get(v, k)? {
        J::Bool(v) => Ok(*v),
        _ => Err(Error::Replay),
    }
}
fn parse(bytes: &[u8]) -> Result<J> {
    json::parse(bytes).map_err(|_| Error::Replay)
}
fn put_line(out: &mut Vec<u8>, value: &J, limit: usize) -> Result<()> {
    let bytes = json::encode(value).map_err(|_| Error::Support)?;
    if out.len().saturating_add(bytes.len()) >= limit {
        return Err(Error::Support);
    }
    out.extend(bytes);
    out.push(b'\n');
    Ok(())
}
pub(super) fn read(cas: &CasStore, root: Digest, limit: usize) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut reader = cas.open_verified(root).map_err(|_| Error::Replay)?;
    let n = usize::try_from(reader.remaining_bytes()).map_err(|_| Error::Support)?;
    if n > limit || n == 0 {
        return Err(Error::Support);
    }
    let mut out = Vec::with_capacity(n);
    reader.read_to_end(&mut out).map_err(|_| Error::Replay)?;
    if out.len() != n {
        return Err(Error::Replay);
    }
    Ok(out)
}
fn put(cas: &mut CasStore, bytes: &[u8]) -> Result<Digest> {
    let root = cas.put_bytes(bytes).map_err(|_| Error::Replay)?.0.root;
    if read(cas, root, bytes.len())? != bytes {
        return Err(Error::Replay);
    }
    Ok(root)
}
fn lines(bytes: &[u8]) -> Result<impl Iterator<Item = &[u8]>> {
    let rest = bytes.strip_suffix(b"\n").ok_or(Error::Replay)?;
    Ok(rest.split(|b| *b == b'\n'))
}

pub(super) struct Date {
    pub start: CivilDate,
    pub until: CivilDate,
    pub id: String,
    pub right: String,
    pub kind: &'static str,
    pub value: J,
}
pub(super) fn events(row: &J) -> Result<Vec<Date>> {
    let J::Array(list) = get(row, "events")? else {
        return Err(Error::Replay);
    };
    let rid = field(row, "right_id")?;
    let legal = field(row, "legal_fact_id")?;
    let body = get(row, "right")?;
    let mut expiry = false;
    let mut notice = false;
    let mut dates = Vec::new();
    for raw in list {
        let start = field(raw, "event_date")?
            .parse::<CivilDate>()
            .map_err(|_| Error::Orphan)?;
        let id = field(raw, "event_id")?;
        let fact = LegalFactId::parse(field(raw, "legal_fact_id")?).map_err(|_| Error::Replay)?;
        if field(raw, "right_id")? != rid
            || field(raw, "system_key")? != field(get(body, "scope")?, "system")?
            || get(raw, "available_at_unix_secs")? != get(get(body, "as_known")?, "at")?
            || get(raw, "version")? != &a::number(1)
            || get(raw, "supersedes")? != &J::Null
            || id != format!("pev_{}", &digest(raw, "digest")?.to_hex()[..16])
            || digest(raw, "legal_fact_digest")? != fact.digest()
        {
            return Err(Error::Replay);
        }
        let (kind, until) = match field(raw, "kind")? {
            "contract_expiry"
                if !expiry
                    && field(raw, "legal_status")? == "filed"
                    && field(raw, "event_key")? == format!("firm/{rid}/expiry")
                    && field(raw, "source_selection_rule")?
                        == "ebb.ioc/284.13.c/last-service-date"
                    && fact.to_string() == legal =>
            {
                expiry = true;
                let term = get(get(body, "terms")?, "term")?;
                let until = start.checked_add_days(1).map_err(|_| Error::Orphan)?;
                if field(term, "last_service_date")? != start.to_string()
                    || field(term, "end_exclusive")? != until.to_string()
                {
                    return Err(Error::Orphan);
                }
                ("expiry", until)
            }
            "rofr_window" if !notice && field(raw, "legal_status")? == "final" => {
                notice = true;
                let until = field(raw, "closes_exclusive")?
                    .parse::<CivilDate>()
                    .map_err(|_| Error::Orphan)?;
                let findings = get(body, "findings")?;
                let rofr = get(findings, "rofr")?;
                let window = get(rofr, "notice_window")?;
                let agreement = get(findings, "agreement")?;
                let terms = get(agreement, "terms")?;
                if until <= start
                    || field(raw, "event_key")? != format!("firm/{rid}/rofr")
                    || fact.to_string() != field(agreement, "lf")?
                    || field(raw, "clause")? != field(rofr, "clause")?
                    || field(raw, "clause")? != field(terms, "rofr_clause")?
                    || get(terms, "window")? != window
                    || field(window, "opens")? != start.to_string()
                    || field(window, "closes_exclusive")? != until.to_string()
                {
                    return Err(Error::Orphan);
                }
                ("ROFR opens", until)
            }
            _ => return Err(Error::Orphan),
        };
        dates.push(Date {
            start,
            until,
            id: id.to_owned(),
            right: rid.to_owned(),
            kind,
            value: raw.clone(),
        });
    }
    let expected = get(get(body, "findings")?, "rofr")?.get("eligible") == Some(&J::Bool(true));
    if !expiry || notice != expected {
        return Err(Error::Orphan);
    }
    Ok(dates)
}

impl Edition {
    // Same exit path for fresh and restored records, including the civil
    // half-open interval check and the independent right digest.
    pub(super) fn visit(
        &self,
        node: &ServiceNode,
        history: &History,
        view: &ViewContext<'_>,
        target: Option<&RuntimeId>,
        mut visit: impl FnMut(J) -> Result<()>,
    ) -> Result<()> {
        self.checked(node, view)?;
        let mut seen = BTreeSet::new();
        let mut deliver = |value: J| -> Result<()> {
            let rid = field(&value, "right_id")?;
            if !self.rights.contains(rid) || !seen.insert(rid.to_owned()) {
                return Err(Error::Replay);
            }
            if target.is_some_and(|t| t.as_str() != rid) {
                return Ok(());
            }
            let body = json::encode(get(&value, "right")?).map_err(|_| Error::Replay)?;
            if rid != format!("cr_{}", hash(&body)) {
                return Err(Error::Replay);
            }
            visit(value)
        };
        match &self.data {
            Data::Assembled(calendar) => {
                let mut dates = BTreeMap::<&str, Vec<J>>::new();
                for e in calendar.latest_events_as_of(self.cut.at().unix_seconds()) {
                    if target.is_none_or(|t| t.as_str() == e.right_id) {
                        dates.entry(&e.right_id).or_default().push(read::render(e)?);
                    }
                }
                let rights = match target {
                    Some(id) => vec![history.book.right(id, &self.cut, view)?],
                    None => history
                        .book
                        .snapshot(&self.cut, Some(Vintage::LatestAtCut), view)?,
                };
                for right in rights {
                    let id = right.id().as_str();
                    let events = dates.remove(id).ok_or(Error::Orphan)?;
                    if events.len() != right.events().len() {
                        return Err(Error::Orphan);
                    }
                    deliver(a::object([
                        ("right_id", a::text(id)),
                        ("legal_fact_id", a::text(right.legal().id())),
                        ("events", J::Array(events)),
                        ("right", parse(&right.canonical()?)?),
                    ]))?;
                }
                if !dates.is_empty() {
                    return Err(Error::Orphan);
                }
            }
            Data::Retained(root) => {
                let bytes = read(&node.cas, *root, MAX_EDITION)?;
                for line in lines(&bytes)? {
                    deliver(parse(line)?)?;
                }
            }
        }
        if target.map_or_else(|| seen != self.rights, |t| !seen.contains(t.as_str())) {
            return Err(Error::Replay);
        }
        Ok(())
    }

    fn pack(&self, node: &ServiceNode, h: &History, view: &ViewContext<'_>) -> Result<Vec<u8>> {
        if !matches!(self.data, Data::Assembled(_)) {
            return Err(Error::Supersession);
        }
        let mut bytes = Vec::new();
        self.visit(node, h, view, None, |row| {
            events(&row)?;
            put_line(&mut bytes, &row, MAX_EDITION)
        })?;
        Ok(bytes)
    }

    fn authorize_storage(
        &self,
        world: &WorldId,
        key: Digest,
        view: &ViewContext<'_>,
    ) -> Result<()> {
        // A private deployment also retains the parent's scope review.
        // Require its current storage grant here, without making an
        // unrelated later right read depend on the optional document.
        let material = match &self.parent {
            Some(doc) => self
                .material
                .join(doc.storage_material(view)?)
                .map_err(|_| Error::Grant)?,
            None => self.material.clone(),
        };
        let mut usage = view.usage.clone();
        usage.form = DisclosureForm::Artifact;
        for source in material.rights.sources() {
            usage
                .sources
                .entry(*source)
                .or_default()
                .byte_objects
                .insert(key);
        }
        let artifact = ViewContext {
            usage: &usage,
            ..*view
        };
        let object = GuardedOutput {
            world,
            label: &material.label,
            rights: &material.rights,
            existence: &Existence::ContentOnly,
            digest: key,
        };
        if !matches!(
            guard(Some(object), &artifact, || ()),
            Ok(Projected::Visible(()))
        ) {
            return Err(Error::Grant);
        }
        Ok(())
    }
    fn index(&self, cid: &str, root: Digest, out: &mut Vec<u8>) -> Result<()> {
        let inputs = self
            .inputs
            .iter()
            .map(harvest_store::encode_source_input)
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|_| Error::Replay)?;
        put_line(
            out,
            &a::object([
                ("type", a::text("edition")),
                ("cid", a::text(cid)),
                ("snapshot", a::text(self.digest)),
                ("cut", a::cut(&self.cut)),
                ("quarter", a::text(self.quarter)),
                ("original", J::Bool(self.original)),
                ("historical", J::Bool(self.historical)),
                (
                    "parent",
                    self.parent
                        .as_ref()
                        .map(parent::Pin::encode)
                        .transpose()?
                        .unwrap_or(J::Null),
                ),
                ("inputs", J::Array(inputs)),
                (
                    "material",
                    a::restrictions(&self.material).map_err(|_| Error::Support)?,
                ),
                ("root", a::text(root)),
            ]),
            MAX_INDEX,
        )?;
        for id in &self.rights {
            put_line(out, &a::text(id), MAX_INDEX)?;
        }
        for (id, reason) in &self.refused {
            put_line(
                out,
                &a::object([
                    ("type", a::text("refusal")),
                    ("ff", a::text(id.as_str())),
                    ("code", a::number(reason.code())),
                ]),
                MAX_INDEX,
            )?;
        }
        Ok(())
    }
    fn from_index(v: &J) -> Result<Self> {
        let J::Array(raw) = get(v, "inputs")? else {
            return Err(Error::Replay);
        };
        if raw.is_empty() || raw.len() > 16 {
            return Err(Error::Replay);
        }
        Ok(Self {
            digest: digest(v, "snapshot")?,
            cut: a::read_cut(get(v, "cut")?).map_err(|_| Error::Replay)?,
            quarter: field(v, "quarter")?.parse().map_err(|_| Error::Replay)?,
            original: boolean(v, "original")?,
            historical: boolean(v, "historical")?,
            // Earlier signed deployments predate the disclosure handoff.
            parent: match v.get("parent") {
                None | Some(J::Null) => None,
                Some(pin) => Some(parent::Pin::decode(pin)?),
            },
            inputs: raw
                .iter()
                .map(harvest_store::decode_source_input)
                .collect::<std::result::Result<_, _>>()
                .map_err(|_| Error::Replay)?,
            material: a::read_restrictions(get(v, "material")?).map_err(|_| Error::Replay)?,
            data: Data::Retained(digest(v, "root")?),
            rights: BTreeSet::new(),
            refused: BTreeMap::new(),
        })
    }
}

fn reason(v: &J) -> Result<Error> {
    use Error::*;
    let code = a::unsigned(get(v, "code")?).map_err(|_| Replay)?;
    [
        Orphan,
        Support,
        Unavailable,
        Terms,
        Robots,
        Wall,
        Grant,
        Cease,
        Schema,
        Stale,
        Quarantine,
    ]
    .into_iter()
    .find(|e| u64::from(e.code()) == code)
    .ok_or(Replay)
}
fn stamp(node: &ServiceNode, index: Digest) -> Digest {
    keyed_hash(
        &node.lane_secret,
        format!(
            "fpline.firm-replay/1\0{}\0{index}",
            node.sessions.active_world()
        )
        .as_bytes(),
    )
}
fn seal(node: &ServiceNode, index: Digest) -> Result<Vec<u8>> {
    let envelope = a::object([
        ("index", a::text(index)),
        ("receipt", a::text(stamp(node, index))),
    ]);
    json::encode(&envelope).map_err(|_| Error::Replay)
}
impl ServiceNode {
    /// Allow an owner to ask for an exact internal artifact grant before
    /// storage. No inferred rights and no writes to the data directory.
    pub fn firm_replay_digests(&self, view: &ViewContext<'_>) -> Result<BTreeMap<Digest, Digest>> {
        let pilot = self.firm.as_ref().ok_or(Error::Unavailable)?;
        let mut out = BTreeMap::new();
        for h in pilot.issuers.values() {
            for e in &h.editions {
                out.insert(e.digest, hash(&e.pack(self, h, view)?));
            }
        }
        if out.is_empty() {
            return Err(Error::Unavailable);
        }
        Ok(out)
    }
    /// Store only an already checked book. A content pin alone is insufficient
    /// to create a deployment. Bind its private index to this service owner.
    pub fn save_firm_replay(&mut self, view: &ViewContext<'_>) -> Result<Digest> {
        let pilot = self.firm.as_ref().ok_or(Error::Unavailable)?;
        if pilot.issuers.is_empty() {
            return Err(Error::Unavailable);
        }
        let mut index = Vec::new();
        for ((cid, route), err) in &pilot.gaps {
            put_line(
                &mut index,
                &a::object([
                    ("type", a::text("gap")),
                    ("cid", a::text(cid)),
                    ("route", a::text(route)),
                    ("code", a::number(err.code())),
                ]),
                MAX_INDEX,
            )?;
        }
        for (cid, h) in &pilot.issuers {
            for e in &h.editions {
                let bytes = e.pack(self, h, view)?;
                e.authorize_storage(&pilot.world, hash(&bytes), view)?;
                let root = put(&mut self.cas, &bytes)?;
                e.index(cid, root, &mut index)?;
            }
        }
        let root = put(&mut self.cas, &index)?;
        let envelope = seal(self, root)?;
        put(&mut self.cas, &envelope)
    }

    /// Startup only. Parse the private metadata after verifying the local
    /// receipt. Protected bodies stay closed until a current authorized read.
    pub fn install_firm_replay(&mut self, root: Digest) -> Result<()> {
        let envelope = read(&self.cas, root, 512)?;
        let index = digest(&parse(&envelope)?, "index")?;
        // Only the canonical envelope this service issued can identify a
        // deployment. Extra fields and alternative encodings change that root.
        if envelope != seal(self, index)? {
            return Err(Error::Replay);
        }
        let bytes = read(&self.cas, index, MAX_INDEX)?;
        let mut pilot = Pilot::new(self.sessions.active_world().clone())?;
        let mut last: Option<String> = None;
        for line in lines(&bytes)? {
            let v = parse(line)?;
            if let J::String(id) = v {
                let e = last
                    .as_ref()
                    .and_then(|key| pilot.issuers.get_mut(key))
                    .and_then(|h| h.editions.last_mut())
                    .ok_or(Error::Replay)?;
                if !id
                    .strip_prefix("cr_")
                    .is_some_and(|hex| Digest::parse_hex(hex).is_ok())
                    || e.rights.len() >= MAX_LINES
                    || !e.rights.insert(id)
                {
                    return Err(Error::Replay);
                }
                continue;
            }
            if field(&v, "type")? == "refusal" {
                let e = last
                    .as_ref()
                    .and_then(|key| pilot.issuers.get_mut(key))
                    .and_then(|h| h.editions.last_mut())
                    .ok_or(Error::Replay)?;
                let ff = FilingFactId::parse(field(&v, "ff")?).map_err(|_| Error::Replay)?;
                if e.refused.len() >= MAX_LINES || e.refused.insert(ff, reason(&v)?).is_some() {
                    return Err(Error::Replay);
                }
                continue;
            }
            let cid = field(&v, "cid")?;
            if !cid_valid(cid) {
                return Err(Error::Replay);
            }
            match field(&v, "type")? {
                "gap" if last.is_none() => {
                    let key = (cid.to_owned(), field(&v, "route")?.to_owned());
                    if pilot.gaps.insert(key, reason(&v)?).is_some() {
                        return Err(Error::Replay);
                    }
                }
                "edition" => {
                    let history = pilot.issuers.entry(cid.to_owned()).or_default();
                    let e = Edition::from_index(&v)?;
                    if history
                        .editions
                        .last()
                        .is_some_and(|p| p.cut.sequence() >= e.cut.sequence())
                    {
                        return Err(Error::Supersession);
                    }
                    history.editions.push(e);
                    last = Some(cid.to_owned());
                }
                _ => return Err(Error::Replay),
            }
        }
        if pilot.issuers.is_empty()
            || pilot
                .issuers
                .values()
                .flat_map(|h| &h.editions)
                .any(|e| e.rights.is_empty())
        {
            return Err(Error::Replay);
        }
        self.configure_firm(pilot)
    }
}
