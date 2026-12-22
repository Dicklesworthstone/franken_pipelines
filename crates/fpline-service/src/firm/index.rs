//! The only route from a customer listing to a service-owned Firm edition.
//! Snapshot is constructed behind BD-326's current guards and CAS checks.
//! Neither a file path nor client JSON can stand in for it.
use super::*;
use crate::ebb_ioc::Snapshot;
use fpline_claim::{FilingRespondent, FilingVintage};
use fpline_core::{ClauseId, ContractId, PointId, hash::hash};
use fpline_firm::{
    Amount, Daily, Filed, FilingScope, Holder, IndexLine, PostedPath, PostedTerms, PostedUnit, Raw,
    Service,
};
use fpline_formats::json::{Value as V, encode_sorted};
use fpline_harvest::ebb_ioc::{Column as C, Record, RecordType as Kind, ReportedView};

/// Exact, source-owner reviewed crosswalk for one issuer layout. Unmapped
/// schedules or units with a reported value are never inferred from names.
pub struct PostingMap {
    pub cid: ScopeId,
    pub system: ScopeId,
    pub schema: Digest,
    pub schedules: BTreeMap<String, Service>,
    pub units: BTreeMap<String, PostedUnit>,
    pub contract_day: ClauseId,
}

impl PostingMap {
    fn scope(&self, index: &Snapshot) -> Result<FilingScope> {
        let posted = index.reported().scope();
        if self.cid.as_str() != posted.cid()
            || self.schema != index.schema().structure_hash
            || self.schedules.is_empty()
            || self.schedules.len() > 4096
            || self.units.len() > 8
        {
            return Err(Error::Schema);
        }
        let rules = V::Object(vec![
            ("domain".into(), V::string("fpline.firm-posting-map/1")),
            ("filer".into(), V::string(index.filer_evidence().to_hex())),
            ("schema".into(), V::string(self.schema.to_hex())),
            ("cid".into(), V::string(self.cid.as_str())),
            ("system".into(), V::string(self.system.as_str())),
            ("basis".into(), V::string(self.contract_day.as_str())),
            (
                "schedules".into(),
                V::Object(
                    self.schedules
                        .iter()
                        .map(|(k, v)| {
                            (
                                k.clone(),
                                V::string(match v {
                                    Service::FirmTransport => "transport",
                                    Service::FirmStorage => "storage",
                                }),
                            )
                        })
                        .collect(),
                ),
            ),
            (
                "units".into(),
                V::Object(
                    self.units
                        .iter()
                        .map(|(k, v)| (k.clone(), V::string(v.name())))
                        .collect(),
                ),
            ),
        ]);
        let identity = hash(&encode_sorted(&rules).map_err(|_| Error::Schema)?);
        FilingScope::new(
            index.input.world.clone(),
            self.system.clone(),
            FilingRespondent::Cid(self.cid.clone()),
            posted.quarter(),
            identity,
        )
    }

    fn amount(&self, row: &Record, quantity: C, unit: C) -> Result<Option<Amount>> {
        let Some(token) = row.structured(quantity) else {
            return Ok(None);
        };
        let code = row.structured(unit).ok_or(Error::Support)?;
        let unit = self.units.get(code).ok_or(Error::Support)?;
        // A flat, spelled-out unit cannot be redefined by a code mapping.
        if matches!(code, "Dth" | "Mcf" | "MMBtu") && unit.name() != code {
            return Err(Error::Support);
        }
        Amount::reported(token, *unit).map(Some)
    }
}

fn date(s: &str) -> Result<CivilDate> {
    if s.is_ascii() && s.len() == 10 && s.as_bytes()[2] == b'/' && s.as_bytes()[5] == b'/' {
        return format!("{}-{}-{}", &s[6..], &s[..2], &s[3..5])
            .parse()
            .map_err(|_| Error::Schema);
    }
    s.parse().map_err(|_| Error::Schema)
}
fn flag(r: &Record, c: C) -> Result<Option<bool>> {
    match r.structured(c) {
        None => Ok(None),
        Some("Y") => Ok(Some(true)),
        Some("N") => Ok(Some(false)),
        _ => Err(Error::Schema),
    }
}
fn opaque(domain: &str, pieces: &[&str]) -> Digest {
    let mut bytes = domain.as_bytes().to_vec();
    for s in pieces {
        bytes.extend_from_slice(&(s.len() as u64).to_le_bytes());
        bytes.extend_from_slice(s.as_bytes());
    }
    hash(&bytes)
}
fn point(fields: &[&str]) -> Result<PointId> {
    PointId::parse(&format!("PT-{}", opaque("firm-point/1", fields))).map_err(|_| Error::Schema)
}
fn code(s: &str) -> String {
    // Preserve common issuer IDs, including leading zeros. The reserved
    // escape prefix makes encoding of spaces or punctuation injective.
    if !s.starts_with("x0")
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.as_bytes().last().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return s.to_owned();
    }
    let mut result = String::from("x0");
    for b in s.as_bytes() {
        result.push_str(&format!("{b:02x}"))
    }
    result
}

fn terms(
    map: &PostingMap,
    detail: &ReportedView<'_>,
    children: &[&ReportedView<'_>],
) -> Result<PostedTerms> {
    let r = detail.record();
    let expiry = date(r.structured(C::Expiration).ok_or(Error::Orphan)?)?;
    let start = date(r.structured(C::Effective).ok_or(Error::Unavailable)?)?;
    let schedule = r.structured(C::Schedule).ok_or(Error::Unavailable)?;
    let service = *map.schedules.get(schedule).ok_or(Error::Support)?;
    let contract = code(r.structured(C::Contract).ok_or(Error::Unavailable)?);
    let mut holder = Holder {
        party: r
            .structured(C::ShipperId)
            .map(|v| opaque("firm-shipper-id/1", &[v]))
            .or_else(|| {
                detail
                    .data_field(C::Shipper)
                    .map(|v| opaque("firm-reported-party/1", &[map.cid.as_str(), v]))
            }),
        affiliate: flag(r, C::Affiliate)?,
        ..Holder::default()
    };
    let mut path = PostedPath::default();
    if let Some(name) = detail.data_field(C::Agent) {
        holder.agents.insert(opaque("firm-agent/1", &[name]));
    }
    // A flat export's field is one reported reference. Its punctuation
    // provides no evidence of a list delimiter, order or physical topology.
    if let Some(s) = detail.data_field(C::Receipt) {
        path.receipts.insert(point(&[map.cid.as_str(), s])?);
    }
    if let Some(s) = detail.data_field(C::Delivery) {
        path.deliveries.insert(point(&[map.cid.as_str(), s])?);
    }
    for child in children {
        let row = child.record();
        match row.kind() {
            Kind::Agent => {
                if let Some(name) = child.data_field(C::Agent) {
                    holder.agents.insert(opaque("firm-agent/1", &[name]));
                }
            }
            Kind::Point => {
                let kind = row.structured(C::PointType).ok_or(Error::Schema)?;
                let location = row.structured(C::Location);
                let name = child.data_field(C::Point);
                let zone = child.data_field(C::Zone);
                if location.is_none() && name.is_none() && zone.is_none() {
                    return Err(Error::Support);
                }
                let p = if let Some(v) = location {
                    point(&[
                        map.cid.as_str(),
                        kind,
                        row.structured(C::Qualifier).unwrap_or(""),
                        v,
                    ])?
                } else {
                    point(&[
                        map.cid.as_str(),
                        kind,
                        "reported",
                        name.unwrap_or(""),
                        zone.unwrap_or(""),
                    ])?
                };
                match kind {
                    "M2" => path.receipts.insert(p),
                    "MQ" => path.deliveries.insert(p),
                    _ => path.other.insert(p),
                };
            }
            _ => return Err(Error::Schema),
        }
    }
    let posted = PostedTerms {
        contract: ContractId::parse(&format!("CTR-{contract}")).map_err(|_| Error::Schema)?,
        schedule: ScopeId::parse(&code(schedule)).map_err(|_| Error::Schema)?,
        service,
        holder,
        path,
        start,
        expiry: Some(expiry),
        evergreen_days: r
            .structured(C::EvergreenDays)
            .map(|v| v.parse::<u32>().map_err(|_| Error::Schema))
            .transpose()?,
        negotiated: flag(r, C::Negotiated)?,
        mdq: map.amount(r, C::Mdq, C::Unit)?.map(|amount| Daily {
            amount,
            clause: map.contract_day.clone(),
        }),
        msq: map.amount(r, C::Msq, C::StorageUnit)?,
    };
    if start > expiry || service == Service::FirmTransport && posted.msq.is_some() {
        return Err(Error::Support);
    }
    Ok(posted)
}

/// Every rejected detail remains accountable. Its reason and identity
/// leave the service only under the same grant as the whole snapshot.
pub struct IndexEdition {
    pub(super) snapshot: Snapshot,
    pub(super) scope: FilingScope,
    pub(super) vintage: FilingVintage,
    pub(super) lines: Vec<IndexLine>,
    pub(super) refused: BTreeMap<FilingFactId, Error>,
}
impl IndexEdition {
    pub fn from_snapshot(
        snapshot: Snapshot,
        map: &PostingMap,
        view: &ViewContext<'_>,
    ) -> Result<Self> {
        let scope = map.scope(&snapshot)?;
        let index = snapshot.reported();
        let source = Raw {
            sha256: snapshot.input.raw.source_sha256,
            root: snapshot.input.raw.cas_root,
            run: snapshot.run().id(),
        };
        let mut data = Vec::new();
        let mut facts = Vec::new();
        let mut header = None;
        let mut notes = BTreeMap::new();
        let mut children: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
        for (i, row) in index.rows().iter().enumerate() {
            let read = row.project(view).map_err(|e| match e.code() {
                344 => Error::Grant,
                _ => Error::Replay,
            })?;
            if read.data().refusal_code().is_some() {
                return Err(Error::Quarantine);
            }
            if read.source() != source.sha256 || read.run() != source.run {
                return Err(Error::Replay);
            }
            let record = read.record();
            match record.kind() {
                Kind::Header => header = Some(i),
                Kind::Footnote => {
                    let number = record.structured(C::NoteId).ok_or(Error::Schema)?;
                    if notes.insert(format!("x{number}"), i).is_some() {
                        return Err(Error::Schema);
                    }
                }
                Kind::Point | Kind::Agent => children
                    .entry(record.detail_row().ok_or(Error::Schema)?)
                    .or_default()
                    .push(i),
                Kind::Flat | Kind::Detail => (),
            }
            facts.push(Filed::from_admitted(
                scope.clone(),
                Route::PostedIndex,
                source,
                row.fact(),
                &snapshot.filing,
                &snapshot.admission,
                index.cut(),
                view,
            )?);
            data.push(read);
        }
        let vintage = facts.first().ok_or(Error::Unavailable)?.vintage();
        let mut refused = BTreeMap::new();
        let mut lines = Vec::new();
        let mut links = 0usize;
        for (i, row) in data.iter().enumerate() {
            if !matches!(row.record().kind(), Kind::Detail | Kind::Flat) {
                continue;
            }
            let kids = children.remove(&row.record().index()).unwrap_or_default();
            let refs = kids.iter().map(|&k| &data[k]).collect::<Vec<_>>();
            let posted = match terms(map, row, &refs) {
                Ok(t) => t,
                Err(e @ (Error::Orphan | Error::Unavailable | Error::Support)) => {
                    refused.insert(facts[i].id().clone(), e);
                    continue;
                }
                Err(e) => return Err(e),
            };
            let mut related = header.into_iter().chain(kids).collect::<BTreeSet<_>>();
            let mut note_ids = BTreeSet::new();
            for k in std::iter::once(&i).chain(&related) {
                if let Some(tokens) = data[*k].data_field(C::Footnotes) {
                    for token in tokens.split(|c: char| c == ',' || c.is_ascii_whitespace()) {
                        if let Some(&n) = notes.get(token) {
                            note_ids.insert(n);
                        }
                    }
                }
            }
            related.extend(note_ids);
            links = links.checked_add(related.len()).ok_or(Error::Support)?;
            if links > fpline_harvest::ebb_ioc::ROW_LIMIT * 8 {
                return Err(Error::Support);
            }
            lines.push(IndexLine {
                detail: facts[i].clone(),
                related: related.into_iter().map(|k| facts[k].clone()).collect(),
                terms: posted,
            });
        }
        if !children.is_empty() {
            return Err(Error::Replay);
        }
        if lines.is_empty() {
            return Err(if refused.values().any(|e| *e == Error::Orphan) {
                Error::Orphan
            } else {
                Error::Unavailable
            });
        }
        Ok(Self {
            snapshot,
            scope,
            vintage,
            lines,
            refused,
        })
    }
    pub fn scope(&self) -> &FilingScope {
        &self.scope
    }
    pub fn rows(&self) -> &[IndexLine] {
        &self.lines
    }
    pub fn refusals(&self) -> &BTreeMap<FilingFactId, Error> {
        &self.refused
    }
    pub fn cut(&self) -> &QueryCut {
        self.snapshot.reported().cut()
    }
}
