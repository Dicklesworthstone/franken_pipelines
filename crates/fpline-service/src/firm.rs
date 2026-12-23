//! BD-138 private service projection. The harvest owner opens each issuer
//! snapshot through BD-326. A current operator read rechecks the original
//! source ledger, every material grant and the exact CAS roots at its cut.
//! Reads accept no bytes, policy, identifiers of source files or terms.
use crate::harvest_store::{self, CapturedBytes, RetainedSourceInput};
use crate::{ServiceNode, ServiceReply, ServiceRoleCap, VerifiedSession};
use fpline_claim::{FilingFactId, Projected, QueryCut, ScopeId, SourceRestrictions, ViewContext};
use fpline_core::{Digest, RuntimeId, WorldId};
use fpline_envelope::{ExitCode, JsonValue as J, json};
use fpline_firm::{Book, DecisionDate, Error, Gap, Joins, Result, RightView, Route, Vintage};
use fpline_ledger::ContextId;
use fpline_ratebase::position_event::{PositionEvent, PositionEventCalendar, PositionEventError};
use fpline_time::{CivilDate, Instant};
use std::collections::{BTreeMap, BTreeSet};

mod cer;
mod index;
mod ladder;
mod parent;
pub use cer::LiquidsSelection;
mod read;
mod store;
pub use fpline_firm::ladder::ParentSelection;
pub use index::{IndexEdition, PostingMap};

struct Edition {
    digest: Digest,
    cut: QueryCut,
    quarter: CivilDate,
    original: bool,
    inputs: Vec<RetainedSourceInput>,
    refused: BTreeMap<FilingFactId, Error>,
    rights: BTreeSet<String>,
    material: SourceRestrictions,
    data: Data,
    historical: bool,
    parent: Option<parent::Pin>,
}
enum Data {
    Assembled(PositionEventCalendar),
    Retained(Digest),
}
#[derive(Default)]
struct History {
    book: Book,
    editions: Vec<Edition>,
}

/// One owner-installed authority, always paired with a current FilingReadConfig.
/// Rebuild from retained governed captures when reopening the service.
pub struct Pilot {
    world: WorldId,
    issuers: BTreeMap<String, History>,
    gaps: BTreeMap<(String, String), Error>,
}

fn event_error(e: PositionEventError) -> Error {
    match e {
        PositionEventError::AvailabilityLookahead { .. } => Error::Future,
        PositionEventError::LegalStatusInsufficient { .. } => Error::Authority,
        PositionEventError::EditNotSupersede { .. } => Error::Supersession,
        _ => Error::Orphan,
    }
}
fn dates(
    row: &RightView,
    cal: &mut PositionEventCalendar,
    seen: &mut BTreeSet<String>,
) -> Result<()> {
    use fpline_ratebase::position_event::PositionEventKind;
    let dates = cal
        .append_firm_right(row.legal(), row.body(), row.notice_authority())
        .map_err(event_error)?;
    if dates.len() != row.events().len() || dates.is_empty() {
        return Err(Error::Orphan);
    }
    for (actual, event) in dates.iter().zip(row.events()) {
        let kind_matches = match (&actual.kind, &event.date) {
            (PositionEventKind::ContractExpiry { .. }, DecisionDate::Expiry { .. }) => true,
            (
                PositionEventKind::RofrWindow {
                    clause,
                    closes_exclusive,
                },
                DecisionDate::Rofr {
                    clause: expected,
                    closes_exclusive: end,
                    ..
                },
            ) => clause == expected.as_str() && closes_exclusive.iso() == end.to_string(),
            _ => false,
        };
        if !kind_matches
            || actual
                .event_date
                .is_none_or(|d| d.iso() != event.starts().to_string())
            || actual.legal_fact_digest != event.legal.digest()
            || actual.system_key != event.system.as_str()
            || actual.available_at_unix_secs != event.available_at.unix_seconds()
            || actual.right_id != row.id().as_str()
            || event.right != *row.id()
            || !seen.insert(actual.event_id.clone())
        {
            return Err(Error::Orphan);
        }
    }
    Ok(())
}

fn inputs(
    edition: &IndexEdition,
    joins: &BTreeMap<FilingFactId, Joins>,
    captures: &[&CapturedBytes],
) -> Result<Vec<RetainedSourceInput>> {
    let mut retained = vec![edition.snapshot.input.clone()];
    let mut expected = BTreeMap::new();
    for f in joins.values().flat_map(Joins::sources) {
        let raw = f.source();
        let value = (f.route(), raw.sha256, raw.run);
        if expected
            .insert(raw.root, value)
            .is_some_and(|old| old != value)
        {
            return Err(Error::Replay);
        }
    }
    if expected.len() != captures.len() || captures.len() > 15 {
        return Err(Error::Replay);
    }
    for captured in captures {
        let input = harvest_store::retain_source_input(captured).map_err(|_| Error::Replay)?;
        let (route, sha, run) = expected.remove(&input.raw.cas_root).ok_or(Error::Replay)?;
        let correct = match route {
            Route::Tariff => captured.source_key() == "ferc.etariff",
            Route::Form2Page313 => {
                matches!(captured.source_key(), "ferc.ecollection" | "ferc.form2.313")
            }
            _ => false,
        };
        if !correct
            || sha != input.raw.source_sha256
            || run != input.committed.digest
            || input.world != *edition.scope.world()
            || input.committed.seq > edition.cut().sequence()
        {
            return Err(Error::Replay);
        }
        retained.push(input);
    }
    Ok(retained)
}
fn cid_valid(cid: &str) -> bool {
    cid.len() == 7 && cid.starts_with('C') && cid.as_bytes()[1..].iter().all(u8::is_ascii_digit)
}

impl Pilot {
    pub fn new(world: WorldId) -> Result<Self> {
        if !matches!(world, WorldId::ShadowPublic { .. }) {
            return Err(Error::World);
        }
        Ok(Self {
            world,
            issuers: BTreeMap::new(),
            gaps: BTreeMap::new(),
        })
    }

    /// Coverage for a route cannot mask another route, even for the same
    /// issuer. A missing posting is unavailable. No zero observation exists.
    pub fn record_gap(&mut self, cid: &str, route: Route, reason: Gap) -> Result<()> {
        if !cid_valid(cid) {
            return Err(Error::Support);
        }
        let error = route.check().err().unwrap_or_else(|| reason.refusal());
        let key = (cid.to_owned(), route.name().to_owned());
        if self.gaps.get(&key).is_some_and(|prior| *prior != error)
            || (route == Route::PostedIndex && self.issuers.contains_key(cid))
        {
            return Err(Error::Supersession);
        }
        self.gaps.insert(key, error);
        Ok(())
    }
    pub fn gap(&self, cid: &str, route: Route) -> Option<Error> {
        self.gaps
            .get(&(cid.to_owned(), route.name().to_owned()))
            .copied()
    }

    /// All joined inputs must be verified captures from their actual routes.
    /// The committed CELL-SRC digest supplies the run identity for auxiliary
    /// captures. The posted route uses the separate BD-326 HarvestRun.
    pub fn append(
        &mut self,
        edition: IndexEdition,
        joins: &BTreeMap<FilingFactId, Joins>,
        auxiliary: &[&CapturedBytes],
        view: &ViewContext<'_>,
    ) -> Result<Digest> {
        if self.world != *edition.scope.world() || view.viewer.world() != &self.world {
            return Err(Error::World);
        }
        let cid = edition.snapshot.reported().scope().cid().to_owned();
        if self.gap(&cid, Route::PostedIndex).is_some() {
            return Err(Error::Supersession);
        }
        let inputs = inputs(&edition, joins, auxiliary)?;
        let mut cal = PositionEventCalendar::new();
        let mut rights = BTreeSet::new();
        let cut = edition.cut().clone();
        let mut fresh = History::default();
        let history = self.issuers.get_mut(&cid).unwrap_or(&mut fresh);
        let mut seen = BTreeSet::new();
        let mut material = edition.snapshot.admission.restrictions.clone();
        let digest = history
            .book
            .append_checked(&edition.lines, joins, view, |r| {
                if !rights.insert(r.id().as_str().to_owned()) {
                    return Err(Error::Replay);
                }
                material = material.join(r.restrictions()).map_err(|_| Error::Grant)?;
                dates(r, &mut cal, &mut seen)
            })?;
        let historical = matches!(
            edition.snapshot.reported().mode(),
            fpline_harvest::ebb_ioc::Mode::Historical
        );
        if let Some(prev) = history.editions.iter().find(|e| e.cut == cut) {
            return if prev.digest == digest
                && prev.historical == historical
                && prev.refused == edition.refused
                && prev.material == material
                && prev.inputs == inputs
            {
                Ok(digest)
            } else {
                Err(Error::Supersession)
            };
        }
        history.editions.push(Edition {
            digest,
            cut,
            quarter: edition.scope.quarter(),
            original: edition.vintage == fpline_claim::FilingVintage::OriginallyFiled,
            inputs,
            refused: edition.refused,
            rights,
            material,
            data: Data::Assembled(cal),
            historical,
            parent: None,
        });
        self.issuers.entry(cid).or_insert(fresh);
        Ok(digest)
    }
}

impl ServiceNode {
    /// Resolve a real retained source cut. Use the returned pair when opening
    /// the index. Never synthesize an anchor from a timestamp or client input.
    pub fn firm_source_cut(
        &self,
        anchor_id: &str,
    ) -> Result<(harvest_store::CaptureCut, QueryCut)> {
        let anchor = self.anchor_at(anchor_id).ok_or(Error::Replay)?;
        let head = anchor
            .contexts
            .get(&ContextId::CellSrc)
            .ok_or(Error::Unavailable)?;
        if head.seq == 0 {
            return Err(Error::Unavailable);
        }
        let at =
            Instant::from_unix_seconds(self.anchor_observed_at(anchor_id).ok_or(Error::Replay)?);
        let query = QueryCut::new(
            RuntimeId::parse(anchor_id).map_err(|_| Error::Replay)?,
            head.seq,
            at,
        )
        .map_err(|_| Error::Replay)?;
        let source = fpline_ledger::ContextRef {
            context: ContextId::CellSrc,
            seq: head.seq,
            digest: head.digest,
        };
        Ok((harvest_store::CaptureCut { source, at }, query))
    }

    pub fn configure_firm(&mut self, pilot: Pilot) -> Result<()> {
        if self.sessions.active_world() != &pilot.world {
            return Err(Error::World);
        }
        for history in pilot.issuers.values() {
            for e in &history.editions {
                if self.firm_source_cut(e.cut.anchor().as_str())?.1 != e.cut {
                    return Err(Error::Replay);
                }
                if let Data::Assembled(cal) = &e.data {
                    cal.check_inv_trf_04(&e.rights, e.cut.at().unix_seconds())
                        .map_err(event_error)?;
                }
            }
        }
        // Reinstallations can extend a history, never replace a known cut.
        if let Some(current) = &self.firm {
            if current
                .gaps
                .iter()
                .any(|(k, v)| pilot.gaps.get(k) != Some(v))
            {
                return Err(Error::Supersession);
            }
            for (issuer, prior) in &current.issuers {
                let next = pilot.issuers.get(issuer).ok_or(Error::Supersession)?;
                if prior.editions.len() > next.editions.len()
                    || prior.editions.iter().zip(&next.editions).any(|(a, b)| {
                        a.digest != b.digest
                            || (a.parent.is_some() && a.parent != b.parent)
                            || a.historical != b.historical
                            || a.original != b.original
                            || a.quarter != b.quarter
                            || a.inputs != b.inputs
                            || a.refused != b.refused
                            || a.cut != b.cut
                            || a.material != b.material
                            || a.rights != b.rights
                    })
                {
                    return Err(Error::Supersession);
                }
            }
        }
        self.firm = Some(pilot);
        Ok(())
    }
}
