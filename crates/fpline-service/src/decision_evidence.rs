//! Read-only, single gas-day evidence traversal for M1 (BD-1007).
//! Authority stays with the caller. Supply a contiguous, independently pinned
//! history through the desired cutoff, from the same authorized Trench view.
//! Each revision replaces a complete allocation. Revisions never sum together.
//! Dth strings are canonical positive integers or reduced fractions. Each
//! edge must be an exact multiple of its own meter's settlement quantum.
//! All views, including reverse lookups, retain the joined disclosure label.
//! These internal values are not cleared for export.
use crate::station_capture::{ClauseComparison, FuelInvoice, StationDay, StationSeries};
use fpline_claim::{Ceiling, Label};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_fa_bridge::{
    ChartOfAccounts, OutboxDocument, OutboxKey, PostEntry,
    month::{self, SigningKey},
};
use fpline_formats::json::{self, Value as V};
use fpline_formats::trench_m1::MeasVintageDelta;
use fpline_ledger::{Anchor, ContextId, GasAllocationCheck, verify_gas_allocation};
use fpline_object::merkle::build_merkle_layout;
use fpline_tariff::capture::{CaptureAttribution, Rule, compressor::Clause};
use fpline_time::{CivilDate, GasDay, Instant, Month};
use fpline_units::{
    Rational, RoundingMode, UnitError,
    rational::{format_rational, parse_rational_str},
};
use std::collections::{BTreeMap, BTreeSet};

type Checked<T> = Result<T, &'static str>;

/// Pins must come from reviewed records outside the packet under examination.
pub struct Admission<'a> {
    pub anchor: &'a Anchor,
    pub revision_digest: Digest,
    pub sources: BTreeMap<Digest, Measurement>,
}

/// Original, version-preserving CELL-MEAS payload and reviewed claim limits.
/// M1 requires the meter writer's evidence root. Offline replay checks its
/// contents. Only retained replay can also check storage and provenance.
pub struct Measurement {
    pub frame: Vec<u8>,
    pub recorded: u64,
    pub label: Label,
    pub ceiling: Ceiling,
}

// Matching digests in an approved frame and a packet do not prove that the
// referenced object describes this claim, vintage and exact decimal reading.
fn check_meter_root(v: &MeasVintageDelta) -> Checked<()> {
    let bytes = crate::meas_ep::meter_evidence(
        &v.claim_id,
        &v.point_id,
        &v.gas_day,
        v.vintage,
        &v.quantity,
    );
    if build_merkle_layout(&bytes).root != v.source_cas_digest {
        return Err("cas");
    }
    Ok(())
}

impl crate::ServiceNode {
    /// Select the last revision of this authorized prefix for a Books read.
    /// Keep the node borrowed so a second installation cannot be substituted
    /// between checking the original meter records and reading the journal.
    pub fn retained_decision(
        &mut self,
        scope: &Scope<'_>,
        packets: &[&[u8]],
        cuts: &[Admission<'_>],
    ) -> Checked<RetainedDecision<'_>> {
        let decision = self
            .replay_retained_decision(scope, packets, cuts)?
            .pop()
            .ok_or("coverage")?;
        Ok(RetainedDecision {
            node: self,
            decision,
        })
    }

    /// Check an already authorized input against retained ledger and CAS
    /// records. A repaired suffix or a later meter vintage at this cut makes
    /// an otherwise well-formed offline explanation inadmissible.
    pub fn replay_retained_decision(
        &self,
        scope: &Scope<'_>,
        packets: &[&[u8]],
        cuts: &[Admission<'_>],
    ) -> Checked<Vec<Explanation>> {
        if scope.world != self.sessions.active_world() {
            return Err("world");
        }
        let history = scope.replay(packets, cuts)?;
        self.check_retained_meters(&scope.day.date().to_string(), cuts)?;
        Ok(history)
    }

    fn check_retained_meters(&self, day: &str, cuts: &[Admission<'_>]) -> Checked<()> {
        // Cuts already passed the monotone-head check. Consume the retained
        // prefix once, keeping the active vintage per point for this day.
        let mut batches = self
            .ledger
            .batches_for(ContextId::CellMeas)
            .iter()
            .peekable();
        let mut active = BTreeMap::new();
        for cut in cuts {
            if self.anchor_at(&cut.anchor.anchor_id) != Some(cut.anchor) {
                return Err("anchor");
            }
            let cap = cut
                .anchor
                .contexts
                .get(&ContextId::CellMeas)
                .ok_or("anchor")?
                .seq;
            while let Some(batch) = batches.next_if(|b| b.seq <= cap) {
                for d in batch
                    .deltas
                    .iter()
                    .filter(|d| d.kind.starts_with("meas.vintage"))
                {
                    let (v, _) =
                        MeasVintageDelta::decode_frame(&d.payload).map_err(|_| "measurement")?;
                    if v.gas_day != day {
                        continue;
                    }
                    let prev =
                        active.insert(v.point_id.clone(), (v.vintage, batch.seq, hash(&d.payload)));
                    if v.supersedes_vintage != prev.map(|p| p.0)
                        || d.subject != v.vintage_subject()
                        || d.cas_root != Some(v.source_cas_digest)
                    {
                        return Err("measurement");
                    }
                }
            }
            for (pin, source) in &cut.sources {
                let (v, _) =
                    MeasVintageDelta::decode_frame(&source.frame).map_err(|_| "measurement")?;
                if active.get(&v.point_id) != Some(&(v.vintage, source.recorded, *pin)) {
                    return Err("stale");
                }
                if !self.has_verified_meter_source(&v) {
                    return Err("cas");
                }
            }
        }
        Ok(())
    }
}

pub struct Scope<'a> {
    pub world: &'a WorldId,
    pub book: &'a str,
    pub fork: &'a str,
    pub day: &'a GasDay,
    pub basis: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Observed,
    Estimated,
    Derived,
}

struct Reading<'a> {
    mantissa: i128,
    scale: u8,
    origin: Origin,
    content: Digest,
    revision: u32,
    cas: Digest,
    uncertainty: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Outbox,
    Entry,
    Certificate,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Stop {
    pub at: Stage,
    pub reason: String,
}

/// Identify the kind of evidence before following its digest. A document
/// is an individual posting request, not the entire monthly export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceRef {
    Measurement(Digest),
    Cas(Digest),
    Clause(Digest),
    Price(Digest),
    Approval(Digest),
    Workpaper(Digest),
    Outbox(Digest),
    Entry(Digest),
    Certificate(Digest),
}

/// One complete, non-duplicated slice of the measurement. Money references
/// belong to the destination as a whole and are not amounts on every edge.
#[derive(Debug)]
pub struct Allocation {
    pub source: String,
    pub origin: Origin,
    pub source_digest: Digest,
    pub source_cas: Digest,
    pub source_revision: u32,
    pub uncertainty: String,
    pub destination: String,
    pub agreement: String,
    pub tracker: String,
    pub effective: CivilDate,
    pub until: CivilDate,
    /// Physical Dth, independent of the source meter's decimal scale.
    pub dth: Rational,
    /// One settlement count is 10^-meter_scale Dth at this source.
    pub meter_scale: u8,
    pub clause: Digest,
    pub price: Digest,
    pub approval: Digest,
    pub workpaper: Digest,
    pub outbox: Option<Digest>,
    pub entry: Option<Digest>,
    pub certificate: Option<Digest>,
    pub stop: Option<Stop>,
}

#[derive(Debug)]
pub struct Explanation {
    pub revision_digest: Digest,
    pub predecessor: Option<Digest>,
    pub anchor: Digest,
    pub label: Label,
    pub ceiling: Ceiling,
    /// Includes source revisions and roots, uncertainty, price, clause,
    /// approval, mandate interval and the exact day and action coordinates.
    pub canonical: Vec<u8>,
    world: WorldId,
    book: String,
    period: Month,
    day: GasDay,
    observed_at: Instant,
    fork: String,
    action: String,
    arm: String,
    asset: String,
    boundary: String,
    basis: String,
    // Only this revision's prefix, including any earlier cuts independently
    // pinned by the caller. An earlier approval can still have a live slot.
    publications: Vec<(u64, Digest)>,
    rows: Vec<Allocation>,
}

/// One active Books request, regardless of how many meters and agreements
/// contributed. The money belongs to the whole request, never to each edge.
pub struct DecisionPosting<'a> {
    pub key: OutboxKey,
    pub body_digest: Digest,
    pub approval_generation: usize,
    pub request: PostEntry,
    pub allocations: Vec<&'a Allocation>,
}

/// Only the selected decision's portion of an authenticated shadow journal.
/// Retain the source restrictions even when some edges stop before dispatch.
pub struct DecisionMonth<'a> {
    pub digest: Digest,
    pub label: &'a Label,
    pub ceiling: Ceiling,
    pub postings: Vec<DecisionPosting<'a>>,
    pub awaiting_outbox: Vec<&'a Allocation>,
}

/// One reconciled fuel invoice and its contributing agreements. The
/// journal request can include other stations, days and expense accounts.
pub struct DecisionFuel<'a> {
    pub day: StationDay,
    pub month: DecisionMonth<'a>,
}

/// A retained decision and its verified station purchase. Keep both private
/// so a caller cannot substitute another day's invoices or change an arm.
pub struct FuelArm {
    decision: Explanation,
    day: StationDay,
}

/// Internal synthetic valuation. The decision pins identify the two
/// allocations. The comparison carries both signed month digests.
#[derive(Debug)]
pub struct FuelValuation {
    pub baseline_revision: Digest,
    pub intervention_revision: Digest,
    pub authority: fpline_formats::decision_header::CaptureAttribution,
    pub label: Label,
    pub ceiling: Ceiling,
    pub comparison: ClauseComparison,
}

impl FuelArm {
    pub fn window_digest(&self) -> Digest {
        self.day.window_digest()
    }

    /// BD-1008 assumes one reviewed, synthetic fuel term across all
    /// agreements. Each allocation must cite the exact attribution body.
    /// The caller supplies the independently authorized legal selection and
    /// the provisional Dth from the contract (only for a full true-up).
    pub fn compare(
        &self,
        intervention: &Self,
        authority: &CaptureAttribution,
        approved_cents_per_dth: Rational,
        provisional_dth: Option<Rational>,
    ) -> Checked<FuelValuation> {
        let (base, action) = (&self.decision, &intervention.decision);
        if base.arm != "baseline"
            || action.arm != "intervention"
            || base.action != action.action
            || base.fork != action.fork
            || base.book != action.book
            || base.day != action.day
            || base.world != action.world
            || !matches!(base.world, WorldId::Sim { .. })
        {
            return Err("decision pair");
        }
        let cut = authority
            .single_cut_for(&base.world, base.day.span())
            .filter(|_| authority.term().as_str() == "fuel")
            .ok_or("fuel authority")?;
        let serial = fpline_ledger::anchor::anchor_number(cut.anchor().as_str()).ok_or("anchor")?;
        let pin = hash(authority.body());
        for decision in [base, action] {
            if serial > decision.publications.last().ok_or("anchor")?.0
                || cut.at() > decision.observed_at
            {
                return Err("future");
            }
            if decision.rows.iter().any(|row| row.clause != pin) {
                return Err("fuel clause");
            }
        }
        if mandates(&base.rows) != mandates(&action.rows) {
            return Err("fuel agreements");
        }
        let clause = fuel_clause(authority.rule(), provisional_dth)?;
        let date = base.day.date();
        let comparison = self.day.compare_clause(
            &intervention.day,
            date..date.checked_add_days(1).map_err(|_| "gas_day")?,
            clause,
            approved_cents_per_dth,
        )?;
        Ok(FuelValuation {
            baseline_revision: base.revision_digest,
            intervention_revision: action.revision_digest,
            authority: authority.decision_reference(),
            label: base.label.join(&action.label).map_err(|_| "label")?,
            ceiling: base.ceiling.min(action.ceiling),
            comparison,
        })
    }
}

// The compressor ledger checks that a common provisional amount balances
// the baseline. Inferring it from the invoice would make that check vacuous.
fn fuel_clause(rule: Rule, provisional_dth: Option<Rational>) -> Checked<Clause> {
    match (rule, provisional_dth) {
        (Rule::ContractFixed, None) => Ok(Clause::Fixed {
            owner_share: Rational::ONE,
        }),
        (Rule::Tracker, Some(provisional)) => Ok(Clause::Tracker { provisional }),
        (Rule::ContractFixed | Rule::Tracker, _) => Err("fuel provisional"),
        _ => Err("fuel rule"),
    }
}

fn mandates(rows: &[Allocation]) -> BTreeSet<(&str, &str, CivilDate, CivilDate)> {
    rows.iter()
        .map(|r| {
            (
                r.agreement.as_str(),
                r.tracker.as_str(),
                r.effective,
                r.until,
            )
        })
        .collect()
}

/// An already authorized decision, tied to the service retaining its meters.
/// Books access still requires the reader's ordinary operator session.
pub struct RetainedDecision<'node> {
    node: &'node mut crate::ServiceNode,
    decision: Explanation,
}

impl RetainedDecision<'_> {
    pub fn explanation(&self) -> &Explanation {
        &self.decision
    }

    /// Read only the requested approval through the normal Books handler.
    /// The expected export digest and verification key are independent of
    /// the service response. Nothing falls back to an offline export.
    pub fn trace_month(
        &mut self,
        request: crate::ServiceRequest,
        expected: &month::Expected<'_>,
        chart: &ChartOfAccounts,
        key: &SigningKey,
    ) -> Checked<DecisionMonth<'_>> {
        let (raw, _) = self.read_month(request, expected, false)?;
        self.decision.trace_signed_month(&raw, expected, chart, key)
    }

    /// As for trace_month, with station_detail requested explicitly. The
    /// approved workpaper must come from outside the Books response.
    pub fn trace_station_fuel(
        &mut self,
        request: crate::ServiceRequest,
        expected: &month::Expected<'_>,
        key: &SigningKey,
        paper: &J,
    ) -> Checked<DecisionFuel<'_>> {
        let (raw, detail) = self.read_month(request, expected, true)?;
        self.decision.trace_station_fuel(
            &raw,
            expected,
            key,
            paper,
            &detail.ok_or("station detail")?,
        )
    }

    /// Finish one arm before opening the other installation. Only the
    /// retained operator read can produce an arm for a paired valuation.
    pub fn into_fuel_arm(
        mut self,
        request: crate::ServiceRequest,
        expected: &month::Expected<'_>,
        key: &SigningKey,
        paper: &J,
    ) -> Checked<FuelArm> {
        let day = self.trace_station_fuel(request, expected, key, paper)?.day;
        Ok(FuelArm {
            decision: self.decision,
            day,
        })
    }

    fn read_month(
        &mut self,
        request: crate::ServiceRequest,
        expected: &month::Expected<'_>,
        station: bool,
    ) -> Checked<(Vec<u8>, Option<J>)> {
        self.decision.check_month_scope(expected)?;
        let paper = expected.workpaper.to_hex();
        let selection = [
            ("book", expected.book),
            ("period", expected.period),
            ("outbox_at", expected.recorded),
            ("approved_digest", paper.as_str()),
        ];
        // A discovery row may carry the exact outbox pin. It cannot
        // replace the independently retained digest of this decision.
        let pin = request.args.get("outbox_digest");
        if request.verb != "books.slot.show"
            || request.idempotency_key.is_some()
            || request.args.len()
                != selection.len() + usize::from(station) + usize::from(pin.is_some())
            || pin.is_some_and(|v| v.as_str() != Some(expected.digest.to_hex().as_str()))
            || (station && request.args.get("station_detail") != Some(&J::Bool(true)))
            || selection
                .iter()
                .any(|(k, v)| request.args.get(*k).and_then(J::as_str) != Some(*v))
        {
            return Err("selection");
        }
        let reply = self.node.dispatch(request);
        match reply.exit {
            ExitCode::Ok => {}
            ExitCode::Authorization => return Err("authorization"),
            ExitCode::Conflict => return Err("stale"),
            _ => return Err("books"),
        }
        let mut data = reply.envelope.into_spec().data;
        if data.get("synthetic") != Some(&J::Bool(true))
            || data.get("basis_state").and_then(J::as_str) != Some("ShadowUncertified")
            || data.get("outbox_digest").and_then(J::as_str)
                != Some(expected.digest.to_hex().as_str())
        {
            return Err("month pin");
        }
        let raw = fpline_envelope::json::encode(data.get("outbox").ok_or("books")?)
            .map_err(|_| "month encoding")?;
        Ok((raw, data.remove("station_detail")))
    }
}

impl Explanation {
    pub fn allocations(&self) -> &[Allocation] {
        &self.rows
    }
    pub fn forward<'a>(&'a self, source: &'a str) -> impl Iterator<Item = &'a Allocation> {
        self.rows.iter().filter(move |r| r.source == source)
    }
    pub fn backward<'a>(&'a self, destination: &'a str) -> impl Iterator<Item = &'a Allocation> {
        self.rows
            .iter()
            .filter(move |r| r.destination == destination)
    }

    /// Follow a retained reference at this revision only. A report certificate
    /// can cover several entries. Yield each contributing edge once, in
    /// canonical order, with the same disclosure limits as the explanation.
    pub fn trace(&self, reference: EvidenceRef) -> impl Iterator<Item = &Allocation> {
        self.rows.iter().filter(move |row| match reference {
            EvidenceRef::Measurement(d) => row.source_digest == d,
            EvidenceRef::Cas(d) => row.source_cas == d,
            EvidenceRef::Clause(d) => row.clause == d,
            EvidenceRef::Price(d) => row.price == d,
            EvidenceRef::Approval(d) => row.approval == d,
            EvidenceRef::Workpaper(d) => row.workpaper == d,
            EvidenceRef::Outbox(d) => row.outbox == Some(d),
            EvidenceRef::Entry(d) => row.entry == Some(d),
            EvidenceRef::Certificate(d) => row.certificate == Some(d),
        })
    }

    fn check_month_scope(&self, expected: &month::Expected<'_>) -> Checked<()> {
        if expected.world != &self.world {
            return Err("world");
        }
        if expected.book != self.book {
            return Err("book");
        }
        if expected.period != self.period.to_string() {
            return Err("period");
        }
        Ok(())
    }

    /// Verify a complete Books month against independent pins before
    /// following any links. A superseded document remains authentic but
    /// cannot supply a charge at this cut. Use its earlier signed prefix
    /// to explain the original decision. Ledger-only approvals have no
    /// comparable Trench clock, so their cutoff comes from `expected`.
    /// This does not certify downstream FA entries or certificates.
    pub fn trace_signed_month(
        &self,
        raw: &[u8],
        expected: &month::Expected<'_>,
        chart: &ChartOfAccounts,
        key: &SigningKey,
    ) -> Checked<DecisionMonth<'_>> {
        self.check_month_scope(expected)?;
        let verified = month::verify(raw, expected, chart, key)?;
        self.trace_verified_month(expected.digest, &verified)
    }

    /// Follow a fully allocated compressor fuel purchase. A generic
    /// document link is insufficient here because om-transmission covers
    /// the whole fleet. Replay its complete approved schedule before
    /// selecting the decision's station and exact Chicago gas day.
    pub fn trace_station_fuel(
        &self,
        raw: &[u8],
        expected: &month::Expected<'_>,
        key: &SigningKey,
        paper: &J,
        detail: &J,
    ) -> Checked<DecisionFuel<'_>> {
        self.check_month_scope(expected)?;
        let (_, day) = fpline_time::chicago::resolve_chicago_gas_day(self.day.date())
            .map_err(|_| "gas_day")?;
        if day != self.day {
            return Err("gas_day");
        }
        let series = StationSeries::read(raw, expected, key, paper, detail)?;
        let month = self.trace_verified_month(expected.digest, &series.month)?;
        let [posting] = month.postings.as_slice() else {
            return Err("station posting");
        };
        if !month.awaiting_outbox.is_empty() || posting.key.slot_kind() != "om-transmission" {
            return Err("station posting");
        }
        let day = series.station_day(&self.asset, self.day.date())?;
        day.check_fuel_scope(&self.boundary, &self.basis)?;
        check_fuel_allocation(day.fuel_invoice(), &self.rows)?;
        Ok(DecisionFuel {
            day: day.clone(),
            month,
        })
    }

    // Both callers authenticated the signed export and its scope here.
    // Keep this private: a caller-supplied Verified has editable fields.
    fn trace_verified_month(
        &self,
        digest: Digest,
        verified: &month::Verified,
    ) -> Checked<DecisionMonth<'_>> {
        let mut pending = BTreeMap::<Digest, Vec<&Allocation>>::new();
        let mut awaiting_outbox = Vec::new();
        for row in &self.rows {
            match row.outbox {
                Some(pin) => pending.entry(pin).or_default().push(row),
                None => awaiting_outbox.push(row),
            }
        }
        let mut postings = Vec::new();
        for approval in &verified.approvals {
            if let Some(pin) = approval.anchor_digest {
                check_publication(&self.publications, &approval.recorded, pin)?;
            }
            // An unchanged live slot may have been issued before the final
            // approval. Check the paper and mandate that actually issued it.
            for doc in verified
                .documents
                .get(approval.document_range.clone())
                .ok_or("outbox")?
            {
                let pin = body_pin(doc)?;
                let Some(edges) = pending.remove(&pin) else {
                    continue;
                };
                if !verified.fold.active_keys.contains(doc.body.key.as_str()) {
                    return Err("superseded");
                }
                check_authority(&edges, approval.workpaper_digest, &approval.approval)?;
                postings.push(DecisionPosting {
                    key: doc.body.key.clone(),
                    body_digest: pin,
                    approval_generation: approval.generation,
                    request: doc.body.entry.clone().ok_or("entry")?,
                    allocations: edges,
                });
            }
        }
        if !pending.is_empty() {
            return Err("outbox");
        }
        Ok(DecisionMonth {
            digest,
            label: &self.label,
            ceiling: self.ceiling,
            postings,
            awaiting_outbox,
        })
    }

    /// Authenticate one synthetic Books document before following its
    /// allocation. The packet pins the FMT-OUTBOX-1 body digest and the
    /// BLAKE3 of the approval identifier (without the "approval:" prefix).
    /// This proves the document link only. The caller still needs independent
    /// evidence of any downstream FA posting or certificate.
    pub fn trace_signed_outbox(&self, raw: &[u8], key: &SigningKey) -> Checked<Vec<&Allocation>> {
        if key.iter().fold(0u8, |any, byte| any | byte) == 0 {
            return Err("authentication");
        }
        let doc = OutboxDocument::decode_and_verify(raw, &Digest::from_bytes(*key).to_hex())
            .map_err(|_| "authentication")?;
        if doc.encode_json().map_err(|_| "encoding")? != raw {
            return Err("encoding");
        }
        let body = &doc.body;
        if !matches!(
            self.world,
            WorldId::Sim { .. } | WorldId::ShadowOperator { .. }
        ) || body.key.world() != &self.world
        {
            return Err("world");
        }
        if body.key.book() != self.book {
            return Err("book");
        }
        if body.key.period() != self.period.to_string()
            || body.effective_date != self.period.end_inclusive()
        {
            return Err("period");
        }
        if body.principal_scope != "synthetic-books" || body.preparer != "fplined-books" {
            return Err("principal");
        }
        let binding = body.workpaper.as_ref().ok_or("workpaper")?;
        if binding.compat_version != "fpline.books-replay/1" {
            return Err("workpaper");
        }
        let mut refs = body
            .evidence_refs
            .iter()
            .filter_map(|s| s.strip_prefix("approval:"));
        let approval = refs.next().filter(|s| !s.is_empty()).ok_or("approval")?;
        if refs.next().is_some() {
            return Err("approval");
        }
        let pin = body_pin(&doc)?;
        let edges: Vec<_> = self.trace(EvidenceRef::Outbox(pin)).collect();
        if edges.is_empty() {
            return Err("outbox");
        }
        let paper = binding
            .workpaper_digest
            .strip_prefix("blake3:")
            .and_then(|s| Digest::parse_hex(s).ok())
            .ok_or("workpaper")?;
        check_authority(&edges, paper, approval)?;
        Ok(edges)
    }
}

fn check_fuel_allocation(invoice: FuelInvoice<'_>, edges: &[Allocation]) -> Checked<()> {
    let mut allocated = Rational::ZERO;
    for edge in edges {
        // The retained frame binds point, claim, date, vintage and decimal
        // precision. Two stations can share both the quote and the tracker.
        if edge.source_digest != invoice.frame || edge.source_cas != invoice.cas {
            return Err("station fuel meter");
        }
        if edge.tracker != invoice.tracker || edge.price != invoice.quote {
            return Err("station fuel terms");
        }
        allocated = allocated.checked_add(edge.dth).map_err(|_| "overflow")?;
    }
    if allocated != invoice.dth {
        return Err("station fuel allocation");
    }
    Ok(())
}

fn check_publication(publications: &[(u64, Digest)], recorded: &str, pin: Digest) -> Checked<()> {
    let serial = fpline_ledger::anchor::anchor_number(recorded).ok_or("anchor")?;
    if serial > publications.last().ok_or("anchor")?.0 {
        return Err("future");
    }
    // A publication before the decision may fall between two revisions.
    // If either its serial or digest is known, both must identify that cut.
    if publications
        .iter()
        .any(|&(n, digest)| (serial == n) != (pin == digest))
    {
        return Err("anchor");
    }
    Ok(())
}

fn body_pin(doc: &OutboxDocument) -> Checked<Digest> {
    doc.body_digest
        .strip_prefix("blake3:")
        .and_then(|s| Digest::parse_hex(s).ok())
        .ok_or("outbox")
}

fn check_authority(edges: &[&Allocation], paper: Digest, approval: &str) -> Checked<()> {
    let approved = hash(approval.as_bytes());
    for edge in edges {
        if paper != edge.workpaper {
            return Err("workpaper");
        }
        if approved != edge.approval {
            return Err("approval");
        }
    }
    Ok(())
}

fn shape(row: &V, keys: &str) -> Checked<()> {
    let V::Object(fields) = row else {
        return Err("object");
    };
    let names = keys.split_ascii_whitespace();
    if names.clone().count() != fields.len() || !names.into_iter().all(|k| row.get(k).is_some()) {
        return Err("fields");
    }
    Ok(())
}
fn get<'a>(row: &'a V, key: &str) -> Checked<&'a V> {
    row.get(key).ok_or("field")
}
fn text<'a>(row: &'a V, key: &str) -> Checked<&'a str> {
    get(row, key)?
        .as_str()
        .filter(|s| {
            (1..=128).contains(&s.len())
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._:-/".contains(&b))
        })
        .ok_or("token")
}
fn digest(row: &V, key: &str) -> Checked<Digest> {
    let s = text(row, key)?;
    let d = Digest::parse_hex(s).map_err(|_| "digest")?;
    if d.to_hex() != s || d == Digest::from_bytes([0; 32]) {
        return Err("digest");
    }
    Ok(d)
}
fn optional_digest(row: &V, key: &str) -> Checked<Option<Digest>> {
    match get(row, key)? {
        V::Null => Ok(None),
        _ => digest(row, key).map(Some),
    }
}
fn amount(row: &V) -> Checked<Rational> {
    let s = text(row, "dth")?;
    let n = parse_rational_str(s).map_err(|_| "quantity")?;
    if !n.is_positive() || format_rational(n) != s {
        return Err("quantity");
    }
    Ok(n)
}

// Trench compares scaled integers at one point. Converting only the sum
// would let two sub-quantum allocations cancel before verification.
fn counts(dth: Rational, scale: u8) -> Checked<i128> {
    dth.round_scaled(scale, RoundingMode::Exact)
        .map(|n| n.value)
        .map_err(|err| match err {
            UnitError::PrecisionLoss => "quantum",
            _ => "overflow",
        })
}
fn date(row: &V, key: &str) -> Checked<CivilDate> {
    text(row, key)?.parse().map_err(|_| "date")
}
fn rows<'a>(row: &'a V, key: &str) -> Checked<&'a [V]> {
    match get(row, key)? {
        V::Array(a) if (1..=1024).contains(&a.len()) => Ok(a),
        _ => Err("population"),
    }
}

/// Only the three sets are order independent. No duplicate is silently
/// collapsed. No input is allowed to name its own trusted digest.
fn canonicalize(value: &mut V) -> Checked<Vec<u8>> {
    let V::Object(fields) = value else {
        return Err("object");
    };
    for (name, entries) in fields {
        let keys: &[&str] = match name.as_str() {
            "sources" | "destinations" => &["id"],
            "links" => &["from", "to"],
            _ => continue,
        };
        let V::Array(items) = entries else {
            return Err("population");
        };
        if !(1..=1024).contains(&items.len()) {
            return Err("population");
        }
        let mut indexed = BTreeMap::new();
        for item in std::mem::take(items) {
            let key = keys
                .iter()
                .map(|k| text(&item, k).map(str::to_owned))
                .collect::<Checked<Vec<_>>>()?;
            if indexed.insert(key, item).is_some() {
                return Err("duplicate");
            }
        }
        items.extend(indexed.into_values());
    }
    json::encode_sorted(value).map_err(|_| "codec")
}

fn stop(row: &V, at: Option<Stage>) -> Checked<Option<Stop>> {
    match (get(row, "missing")?, at) {
        (V::Null, None) => Ok(None),
        (missing, Some(stage)) => {
            shape(missing, "at reason")?;
            let key = match stage {
                Stage::Outbox => "outbox",
                Stage::Entry => "entry",
                Stage::Certificate => "certificate",
            };
            if text(missing, "at")? != key {
                return Err("gap");
            }
            Ok(Some(Stop {
                at: stage,
                reason: text(missing, "reason")?.into(),
            }))
        }
        _ => Err("gap"),
    }
}

#[derive(Default)]
struct History {
    claims: BTreeMap<String, Digest>,
    sources: BTreeMap<String, (u64, u32, Digest)>,
    destinations: BTreeMap<String, (u64, Digest)>,
    agreements: BTreeMap<(String, String), (u64, Digest)>,
    papers: BTreeMap<Digest, Posting>,
    outboxes: BTreeMap<Digest, Digest>,
    entries: BTreeMap<Digest, Digest>,
}

#[derive(Clone, Copy)]
struct Posting {
    terms: Digest,
    outbox: Option<Digest>,
    entry: Option<Digest>,
}

impl History {
    // Each signed document names one approved paper and each posted
    // entry comes from one document. Check both directions once per
    // paper, even when a posting covers several agreements.
    fn record_posting(&mut self, paper: Digest, posting: Posting) -> Checked<()> {
        if let Some(old) = self.papers.insert(paper, posting) {
            if old.terms != posting.terms {
                return Err("workpaper");
            }
            if old.outbox.is_some() && old.outbox != posting.outbox {
                return Err("outbox");
            }
            if old.entry.is_some() && old.entry != posting.entry {
                return Err("entry");
            }
        }
        if let Some(doc) = posting.outbox {
            if self
                .outboxes
                .insert(doc, paper)
                .is_some_and(|old| old != paper)
            {
                return Err("outbox");
            }
            if let Some(post) = posting.entry
                && self.entries.insert(post, doc).is_some_and(|old| old != doc)
            {
                return Err("entry");
            }
        }
        Ok(())
    }

    // The packet is canonical and allocation has already checked every
    // endpoint. Group its sorted links once, preserving source order.
    fn record(&mut self, root: &V, paths: &[Allocation]) -> Checked<()> {
        let pin = |v: &V| {
            json::encode_sorted(v)
                .map(|bytes| hash(&bytes))
                .map_err(|_| "codec")
        };
        let sequence = |r: &V| text(r, "recorded")?.parse::<u64>().map_err(|_| "sequence");
        for row in rows(root, "sources")? {
            let id = text(row, "id")?.to_owned();
            let seq = sequence(row)?;
            let version = text(row, "revision")?
                .parse::<u32>()
                .map_err(|_| "revision")?;
            let content = pin(row)?;
            if let Some((old_seq, old_version, old)) =
                self.sources.insert(id, (seq, version, content))
                && content != old
                && (seq <= old_seq || version <= old_version)
            {
                return Err("stale");
            }
        }
        let mut incoming = BTreeMap::<&str, Vec<V>>::new();
        for path in paths {
            incoming
                .entry(&path.destination)
                .or_default()
                .push(V::Array(vec![
                    V::string(path.source_digest.to_hex()),
                    V::string(format_rational(path.dth)),
                ]));
        }
        let mut papers = BTreeMap::<Digest, (&V, Vec<String>)>::new();
        for row in rows(root, "destinations")? {
            let id = text(row, "id")?;
            let pair = (
                text(row, "agreement")?.to_owned(),
                text(row, "tracker")?.to_owned(),
            );
            let seq = sequence(row)?;
            let content = pin(row)?;
            // Both the local row name and the commercial identity survive
            // corrections. Renaming a row cannot backdate the same account.
            for old in [
                self.destinations.insert(id.into(), (seq, content)),
                self.agreements.insert(pair, (seq, content)),
            ]
            .into_iter()
            .flatten()
            {
                if content != old.1 && seq <= old.0 {
                    return Err("stale");
                }
            }
            // Later posting evidence may complete a partial path. The same
            // paper cannot authorize a different split, vintage or price.
            let mut terms = [
                "agreement",
                "tracker",
                "dth",
                "effective",
                "until",
                "clause",
                "price",
                "approval",
            ]
            .into_iter()
            .map(|k| get(row, k).cloned())
            .collect::<Checked<Vec<_>>>()?;
            terms.push(V::Array(incoming.remove(id).ok_or("join")?));
            // Books can post several agreements as a single revenue entry.
            // Their terms and weighted inputs remain distinct, but evidence
            // for the common posting must agree at this cut.
            let paper = digest(row, "workpaper")?;
            let (first, members) = papers.entry(paper).or_insert_with(|| (row, Vec::new()));
            for field in ["approval", "outbox", "entry", "certificate"] {
                if get(first, field)? != get(row, field)? {
                    return Err(field);
                }
            }
            if !members.is_empty() && pin(get(first, "missing")?)? != pin(get(row, "missing")?)? {
                return Err("missing");
            }
            members.push(pin(&V::Array(terms))?.to_hex());
        }
        for (paper, (row, mut members)) in papers {
            // Local destination names may change. Bind all commercial
            // identities in a name-independent order, including their splits.
            members.sort_unstable();
            let posting = Posting {
                terms: pin(&V::Array(members.into_iter().map(V::string).collect()))?,
                outbox: optional_digest(row, "outbox")?,
                entry: optional_digest(row, "entry")?,
            };
            self.record_posting(paper, posting)?;
        }
        Ok(())
    }
}

impl Scope<'_> {
    fn matched(&self, row: &V) -> Checked<()> {
        if WorldId::parse(text(row, "world")?).as_ref() != Ok(self.world) {
            return Err("world");
        }
        if text(row, "book")? != self.book {
            return Err("book");
        }
        if text(row, "unit")? != "Dth" || text(row, "basis")? != self.basis {
            return Err("basis");
        }
        Ok(())
    }

    fn validate_day(&self, header: &V) -> Checked<()> {
        shape(
            header,
            "world book unit basis fork action arm asset boundary calendar zone tz day start end",
        )?;
        self.matched(header)?;
        for k in ["action", "arm", "asset", "boundary"] {
            text(header, k)?;
        }
        let day = self.day;
        if text(header, "fork")? != self.fork {
            return Err("fork");
        }
        if date(header, "day")? != day.date()
            || text(header, "start")? != day.span().start().unix_seconds().to_string()
            || text(header, "end")? != day.span().end().unix_seconds().to_string()
            || text(header, "zone")? != day.calendar().zone()
            || text(header, "calendar")? != day.calendar().id().as_str()
            || digest(header, "tz")? != day.snapshot().digest()
        {
            return Err("gas_day");
        }
        Ok(())
    }

    /// Validate the whole chain at the requested cutoff. A prefix is queried
    /// by supplying its own pinned anchors and packets, never by filtering a
    /// newer packet. Corrected rows keep the original scope and gas day.
    pub fn replay(&self, packets: &[&[u8]], cuts: &[Admission<'_>]) -> Checked<Vec<Explanation>> {
        if packets.len() != cuts.len() || !(1..=64).contains(&cuts.len()) {
            return Err("coverage");
        }
        let mut history = Vec::new();
        let mut previous = None;
        let mut identity = None;
        let mut seen = BTreeSet::new();
        let mut versions = History::default();
        let mut publications = Vec::with_capacity(cuts.len());
        let mut label = Label::public();
        let mut ceiling = Ceiling::Measured;
        let day = self.day.date();
        let period = Month::new(day.year(), day.month()).map_err(|_| "gas_day")?;
        for (i, (packet, cut)) in packets.iter().zip(cuts).enumerate() {
            let mut root = json::parse(packet).map_err(|_| "codec")?;
            shape(
                &root,
                "schema scope anchor predecessor sources destinations links",
            )?;
            if text(&root, "schema")? != "fpline.decision-evidence/1" {
                return Err("schema");
            }
            let canonical = canonicalize(&mut root)?;
            let header = get(&root, "scope")?;
            self.validate_day(header)?;
            let coordinates = json::encode_sorted(header).map_err(|_| "codec")?;
            if identity
                .replace(coordinates.clone())
                .is_some_and(|p| p != coordinates)
            {
                return Err("scope");
            }
            let anchor = digest(&root, "anchor")?;
            if anchor != cut.anchor.digest()
                || cut.anchor.tz_snapshot != self.day.snapshot().digest()
            {
                return Err("anchor");
            }
            if !seen.insert(anchor) {
                return Err("cycle");
            }
            // Several publications can share an observed second and the
            // same two context heads. Only the service counter orders them.
            let number =
                fpline_ledger::anchor::anchor_number(&cut.anchor.anchor_id).ok_or("anchor")?;
            if publications.last().is_some_and(|&(last, _)| last >= number) {
                return Err("cut");
            }
            publications.push((number, anchor));
            let predecessor = optional_digest(&root, "predecessor")?;
            if predecessor != previous {
                return Err(if predecessor.is_none() {
                    "overlap"
                } else {
                    "predecessor"
                });
            }
            if i > 0 {
                let before = cuts[i - 1].anchor;
                if before.record_time.observed_at() > cut.anchor.record_time.observed_at()
                    || [ContextId::CellMeas, ContextId::CellPost]
                        .iter()
                        .any(|ctx| {
                            let a = before.contexts.get(ctx);
                            let b = cut.anchor.contexts.get(ctx);
                            a.map(|h| h.seq) > b.map(|h| h.seq)
                                || (a.map(|h| h.seq) == b.map(|h| h.seq) && a != b)
                        })
                {
                    return Err("cut");
                }
            }
            let allocations =
                self.allocate(&root, cut, &mut versions.claims, &mut label, &mut ceiling)?;
            versions.record(&root, &allocations)?;
            let revision_digest = hash(&canonical);
            if revision_digest != cut.revision_digest {
                return Err("pin");
            }
            history.push(Explanation {
                revision_digest,
                predecessor,
                anchor,
                label: label.clone(),
                ceiling,
                canonical,
                world: self.world.clone(),
                book: self.book.into(),
                period,
                day: self.day.clone(),
                observed_at: cut.anchor.record_time.observed_at(),
                fork: self.fork.into(),
                action: text(header, "action")?.into(),
                arm: text(header, "arm")?.into(),
                asset: text(header, "asset")?.into(),
                boundary: text(header, "boundary")?.into(),
                basis: self.basis.into(),
                publications: publications.clone(),
                rows: allocations,
            });
            previous = Some(revision_digest);
        }
        Ok(history)
    }

    fn allocate(
        &self,
        root: &V,
        cut: &Admission<'_>,
        claims: &mut BTreeMap<String, Digest>,
        label: &mut Label,
        ceiling: &mut Ceiling,
    ) -> Checked<Vec<Allocation>> {
        let mut inputs = BTreeMap::new();
        let mut sources = BTreeSet::new();
        let mut outputs = BTreeMap::new();
        let mut agreements = BTreeSet::new();
        let mut allocated = BTreeMap::<&str, Vec<(String, i128)>>::new();
        let mut received = BTreeMap::<&str, Rational>::new();
        let sequence = |row: &V, ctx| -> Checked<()> {
            let s = text(row, "recorded")?;
            let seq = s.parse::<u64>().map_err(|_| "sequence")?;
            if seq.to_string() != s
                || cut.anchor.cut_membership(ctx, seq) != fpline_time::CutMembership::Included
            {
                return Err("future");
            }
            Ok(())
        };
        for row in rows(root, "sources")? {
            shape(
                row,
                "id world book unit basis dth recorded revision content cas origin uncertainty",
            )?;
            self.matched(row)?;
            sequence(row, ContextId::CellMeas)?;
            let uncertainty = text(row, "uncertainty")?;
            let revision = text(row, "revision")?
                .parse::<u32>()
                .map_err(|_| "revision")?;
            if revision == 0 || revision.to_string() != text(row, "revision")? {
                return Err("revision");
            }
            let content = digest(row, "content")?;
            if digest(row, "cas")? == content {
                return Err("cas");
            }
            if !sources.insert(content) {
                return Err("repeated_source");
            }
            let source = cut.sources.get(&content).ok_or("unapproved")?;
            let (v, _) =
                MeasVintageDelta::decode_frame(&source.frame).map_err(|_| "measurement")?;
            let dth = amount(row)?;
            if content != hash(&source.frame)
                || v.point_id != text(row, "id")?
                || v.gas_day != self.day.date().to_string()
                || v.quantity.kind != "Dth"
                || v.quantity.basis != self.basis
                || v.quantity.currency.is_some()
                || Rational::from_decimal(v.quantity.mantissa, v.quantity.scale).ok() != Some(dth)
            {
                return Err("measurement");
            }
            // The allocation codec numbers the initial observation one.
            // Trench starts at zero and records the immediate predecessor.
            if v.vintage.checked_add(1) != Some(revision)
                || text(row, "recorded")? != source.recorded.to_string()
            {
                return Err("stale");
            }
            if digest(row, "cas")? != v.source_cas_digest {
                return Err("cas");
            }
            check_meter_root(&v)?;
            // The same observation may survive several posting cuts. A
            // correction needs its own claim, even on a different meter.
            if claims
                .insert(v.claim_id, content)
                .is_some_and(|old| old != content)
            {
                return Err("claim");
            }
            *label = label.join(&source.label).map_err(|_| "label")?;
            *ceiling = (*ceiling).min(source.ceiling);
            let origin = match text(row, "origin")? {
                "observed" if source.ceiling == Ceiling::Measured => Origin::Observed,
                "estimated" => {
                    *ceiling = (*ceiling).min(Ceiling::Uncalibrated);
                    Origin::Estimated
                }
                "derived" => Origin::Derived,
                _ => return Err("origin"),
            };
            inputs.insert(
                text(row, "id")?,
                Reading {
                    mantissa: v.quantity.mantissa,
                    scale: v.quantity.scale,
                    origin,
                    content,
                    revision,
                    cas: v.source_cas_digest,
                    uncertainty,
                },
            );
        }
        if sources.len() != cut.sources.len() {
            return Err("coverage");
        }
        for row in rows(root, "destinations")? {
            shape(
                row,
                "id world book unit basis dth recorded agreement tracker effective until clause price approval workpaper outbox entry certificate missing",
            )?;
            self.matched(row)?;
            sequence(row, ContextId::CellPost)?;
            if date(row, "effective")? > self.day.date() || date(row, "until")? <= self.day.date() {
                return Err("effective");
            }
            let id = text(row, "id")?;
            if inputs.contains_key(id) {
                return Err("cycle");
            }
            if !agreements.insert((text(row, "agreement")?, text(row, "tracker")?)) {
                return Err("overlap");
            }
            for field in ["clause", "price", "approval"] {
                digest(row, field)?;
            }
            outputs.insert(id, (row, amount(row)?));
        }
        let mut paths = Vec::new();
        for link in rows(root, "links")? {
            shape(link, "from to dth basis")?;
            if text(link, "basis")? != self.basis {
                return Err("basis");
            }
            let from = text(link, "from")?;
            let to = text(link, "to")?;
            if from == to || outputs.contains_key(from) || inputs.contains_key(to) {
                return Err("cycle");
            }
            let reading = inputs.get(from).ok_or("source")?;
            let (dest, _) = *outputs.get(to).ok_or("destination")?;
            let dth = amount(link)?;
            let n = counts(dth, reading.scale)?;
            allocated.entry(from).or_default().push((to.into(), n));
            // A single agreement can receive gas from meters with distinct
            // scales. Join in physical units, never by adding raw counts.
            let total = received.entry(to).or_insert(Rational::ZERO);
            *total = total.checked_add(dth).map_err(|_| "overflow")?;
            let outbox = optional_digest(dest, "outbox")?;
            let entry = optional_digest(dest, "entry")?;
            let certificate = optional_digest(dest, "certificate")?;
            let missing = match (outbox, entry, certificate) {
                (None, None, None) => Some(Stage::Outbox),
                (Some(_), None, None) => Some(Stage::Entry),
                (Some(_), Some(_), None) => Some(Stage::Certificate),
                (Some(_), Some(_), Some(_)) => None,
                _ => return Err("gap"),
            };
            paths.push(Allocation {
                source: from.into(),
                destination: to.into(),
                agreement: text(dest, "agreement")?.into(),
                tracker: text(dest, "tracker")?.into(),
                effective: date(dest, "effective")?,
                until: date(dest, "until")?,
                dth,
                meter_scale: reading.scale,
                origin: reading.origin,
                source_digest: reading.content,
                source_revision: reading.revision,
                source_cas: reading.cas,
                uncertainty: reading.uncertainty.into(),
                clause: digest(dest, "clause")?,
                price: digest(dest, "price")?,
                approval: digest(dest, "approval")?,
                workpaper: digest(dest, "workpaper")?,
                outbox,
                entry,
                certificate,
                stop: stop(dest, missing)?,
            });
        }
        // Check every source against the Trench law, then every destination.
        // A balanced grand total alone could hide a swap.
        for (id, reading) in inputs {
            verify_gas_allocation(&GasAllocationCheck {
                point_id: id.into(),
                gas_day: self.day.date().to_string(),
                vintage: reading.revision,
                unit: "Dth".into(),
                shipper_allocations: allocated.remove(id).ok_or("unallocated")?,
                oba_imbalance: 0,
                metered_total: reading.mantissa,
            })
            .map_err(|_| "split")?;
        }
        for (id, (_, expected)) in outputs {
            if received.get(id) != Some(&expected) {
                return Err("join");
            }
        }
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuel_rules_preserve_approved_recovery_without_guessing_terms() {
        assert!(matches!(
            fuel_clause(Rule::ContractFixed, None),
            Ok(Clause::Fixed { owner_share }) if owner_share == Rational::ONE
        ));
        assert_eq!(
            fuel_clause(Rule::Tracker, None).unwrap_err(),
            "fuel provisional"
        );
        for n in 0..=100 {
            let amount = Rational::new(n, 7).unwrap();
            assert!(matches!(
                fuel_clause(Rule::Tracker, Some(amount)),
                Ok(Clause::Tracker { provisional }) if provisional == amount
            ));
            assert_eq!(
                fuel_clause(Rule::ContractFixed, Some(amount)).unwrap_err(),
                "fuel provisional"
            );
            for rule in [Rule::FixedRetention, Rule::PassThrough, Rule::CosEmbedded] {
                assert_eq!(fuel_clause(rule, Some(amount)).unwrap_err(), "fuel rule");
            }
        }
    }

    #[test]
    fn every_fuel_share_needs_the_same_ticket_and_authorized_quote() {
        let invoice = FuelInvoice {
            dth: Rational::ONE,
            cents_per_dth: Rational::new(801, 2).unwrap(),
            booked_cents: 400,
            carry_delta_cents: Rational::new(1, 2).unwrap(),
            frame: hash(b"fuel frame"),
            cas: hash(b"fuel ticket"),
            quote: hash(b"dated quote"),
            tracker: "joint",
        };
        let share = |id: &str, ticks| Allocation {
            source: "east".into(),
            source_digest: invoice.frame,
            source_cas: invoice.cas,
            source_revision: 1,
            origin: Origin::Observed,
            uncertainty: "meter".into(),
            destination: id.into(),
            agreement: id.into(),
            tracker: invoice.tracker.into(),
            effective: "2026-02-01".parse().unwrap(),
            until: "2026-03-01".parse().unwrap(),
            dth: Rational::new(ticks, 100).unwrap(),
            meter_scale: 2,
            clause: hash(id.as_bytes()),
            price: invoice.quote,
            approval: hash(b"approval"),
            workpaper: hash(b"paper"),
            outbox: Some(hash(b"expense")),
            entry: None,
            certificate: None,
            stop: Some(Stop {
                at: Stage::Entry,
                reason: "pending".into(),
            }),
        };
        for ticks in 1..100 {
            let mut edges = [share("A", ticks), share("B", 100 - ticks)];
            assert_eq!(check_fuel_allocation(invoice, &edges), Ok(()));
            edges.reverse();
            assert_eq!(check_fuel_allocation(invoice, &edges), Ok(()));
            assert_eq!(
                check_fuel_allocation(invoice, &edges[..1]),
                Err("station fuel allocation")
            );
            edges[1].source_cas = hash(b"different ticket");
            assert_eq!(
                check_fuel_allocation(invoice, &edges),
                Err("station fuel meter")
            );
            edges[1].source_cas = invoice.cas;
            edges[1].source_digest = hash(b"different frame");
            assert_eq!(
                check_fuel_allocation(invoice, &edges),
                Err("station fuel meter")
            );
            edges[1].source_digest = invoice.frame;
            edges[1].price = hash(b"same rate, other approval");
            assert_eq!(
                check_fuel_allocation(invoice, &edges),
                Err("station fuel terms")
            );
        }
    }

    #[test]
    fn month_evidence_cannot_postdate_or_rebind_the_decision_cut() {
        let current = hash(b"decision cut");
        let other = hash(b"another publication");
        for n in 1..=64 {
            let admit = |number: u64, pin| {
                check_publication(&[(n, current)], &format!("anc_{number:016}"), pin)
            };
            assert_eq!(admit(n, current), Ok(()));
            assert_eq!(admit(n - 1, other), Ok(()));
            assert_eq!(admit(n, other), Err("anchor"));
            assert_eq!(admit(n - 1, current), Err("anchor"));
            assert_eq!(admit(n + 1, other), Err("future"));
        }
        assert_eq!(
            check_publication(&[(1, current)], "anc_1", current),
            Err("anchor")
        );
    }

    #[test]
    fn later_decisions_remember_the_identity_of_every_prior_cut() {
        let mut cuts = Vec::new();
        for i in 1..=64_u64 {
            cuts.push((2 * i, hash(&i.to_le_bytes())));
            for &(n, pin) in &cuts {
                let at = |serial, d| check_publication(&cuts, &format!("anc_{serial:016}"), d);
                let between = hash(b"intervening publication");
                assert_eq!(at(n, pin), Ok(()));
                assert_eq!(at(n - 1, between), Ok(()));
                assert_eq!(at(n, between), Err("anchor"));
                assert_eq!(at(n - 1, pin), Err("anchor"));
            }
        }
    }

    #[test]
    fn both_frame_versions_bind_the_same_exact_meter_bytes() {
        // Independently computed FMT-CAS-1 leaf for M reporting 6.00 Dth.
        let v = MeasVintageDelta {
            claim_id: "clm_M_1".into(),
            point_id: "M".into(),
            gas_day: "2026-03-07".into(),
            vintage: 0,
            supersedes_vintage: None,
            quantity: fpline_formats::QtyParts {
                mantissa: 600,
                scale: 2,
                kind: "Dth".into(),
                basis: "dry1".into(),
                source_scale: 2,
                reporting_scale: 2,
                currency: None,
            },
            heating_value: None,
            source_cas_digest: Digest::parse_hex(
                "deeabdc4834fbcf68da6f28e909ef9ad69c0a91ad59ec31695fae4d4b6b62219",
            )
            .unwrap(),
            correction_reason: None,
        };
        assert_ne!(
            hash(&v.encode_version(1).unwrap()),
            hash(&v.encode_version(2).unwrap())
        );
        for version in [1, 2] {
            let bytes = v.encode_version(version).unwrap();
            let (mut decoded, wire) = MeasVintageDelta::decode_frame(&bytes).unwrap();
            assert_eq!(wire, version);
            assert_eq!(check_meter_root(&decoded), Ok(()));
            decoded.quantity.mantissa += 1;
            assert_eq!(check_meter_root(&decoded), Err("cas"));
        }
    }

    #[test]
    fn allocation_quantities_have_one_positive_spelling() {
        let read = |s: &str| amount(&V::Object(vec![("dth".into(), V::string(s))]));
        assert_eq!(read("5"), Ok(Rational::from_integer(5)));
        assert_eq!(
            read("17/4"),
            Rational::from_decimal(425, 2).map_err(|_| "quantity")
        );
        for s in [
            "0", "-1/4", "01", "1/1", "10/4", "1/00", "1/02", "1.25", "1e2",
        ] {
            assert!(read(s).is_err(), "{s}");
        }
    }

    #[test]
    fn meter_quantum_applies_to_each_party_before_summing() {
        for scale in 0..=38 {
            for n in [1, 2, 5, 10, 125, 999, i128::MAX] {
                let physical = Rational::from_decimal(n, scale).unwrap();
                assert_eq!(counts(physical, scale), Ok(n));
                if scale != 0 && n % 10 != 0 {
                    assert_eq!(counts(physical, scale - 1), Err("quantum"));
                }
            }
        }
        let left = Rational::new(1, 3).unwrap();
        let right = Rational::new(2, 3).unwrap();
        assert_eq!(left.checked_add(right), Ok(Rational::ONE));
        for q in [left, right] {
            assert_eq!(counts(q, 38), Err("quantum"));
        }
        assert_eq!(
            counts(Rational::from_integer(i128::MAX), 1),
            Err("overflow")
        );
    }

    #[test]
    fn a_later_correction_cannot_reclaim_an_older_posting() {
        let posting = |n: u8| Posting {
            terms: hash(&[n, 1]),
            outbox: Some(hash(&[n, 2])),
            entry: Some(hash(&[n, 3])),
        };
        let original = posting(0);
        for (field, changed) in [
            (
                "outbox",
                Posting {
                    outbox: original.outbox,
                    ..posting(3)
                },
            ),
            (
                "entry",
                Posting {
                    entry: original.entry,
                    ..posting(3)
                },
            ),
        ] {
            let mut history = History::default();
            for n in 0..3 {
                history.record_posting(hash(&[n]), posting(n)).unwrap();
            }
            // An unchanged reappearance is legitimate. Reassigning just
            // one side of its document/entry pair later is not.
            history.record_posting(hash(&[0]), original).unwrap();
            history.record_posting(hash(&[2]), posting(2)).unwrap();
            assert_eq!(history.record_posting(hash(&[3]), changed), Err(field));
        }
    }

    #[cfg(unix)]
    #[test]
    fn retained_cuts_keep_their_own_meter_and_require_writer_provenance() {
        use fpline_formats::QtyParts;
        use fpline_ledger::DeltaRecord;
        use fpline_object::RawProvenance;
        use fpline_runtime::storage::DurabilityClass;
        use std::{
            fs,
            os::unix::fs::DirBuilderExt,
            time::{SystemTime, UNIX_EPOCH},
        };
        let dir = std::env::temp_dir().join(format!(
            "decision-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let mut node = crate::ServiceNode::open(
            crate::ProcessRole::Daemon,
            &dir,
            WorldId::parse("sho.deplocal.1").unwrap(),
            *hash(b"synthetic decision").as_bytes(),
            None,
        )
        .unwrap();
        let day = "2026-03-07";
        let mut retained = Vec::new();
        for vintage in 0..3u32 {
            let claim_id = format!("clm_meter_{vintage}");
            let point_id = "pt_C";
            let quantity = QtyParts {
                mantissa: 10 - i128::from(vintage),
                scale: 0,
                kind: "Dth".into(),
                basis: "dry1".into(),
                source_scale: 0,
                reporting_scale: 0,
                currency: None,
            };
            let time = node.observe_record_time().unwrap();
            let bytes =
                crate::meas_ep::meter_evidence(&claim_id, point_id, day, vintage, &quantity);
            let root = node
                .cas
                .put_raw_object(
                    &bytes,
                    RawProvenance {
                        source_key: format!("meas:{point_id}"),
                        parser_id: if vintage == 2 {
                            "wrong-writer"
                        } else {
                            "fpline-meas-writer"
                        }
                        .into(),
                        parser_version: "1.0.0".into(),
                        locator: format!("fpline://meas/{point_id}/{day}/v{vintage}"),
                        retrieved_at_utc: format!("unix:{}", time.observed_at().unix_seconds()),
                    },
                )
                .unwrap()
                .root;
            let v = MeasVintageDelta {
                claim_id,
                point_id: point_id.into(),
                gas_day: day.into(),
                vintage,
                supersedes_vintage: vintage.checked_sub(1),
                quantity,
                heating_value: None,
                source_cas_digest: root,
                correction_reason: (vintage != 0).then(|| "revision".into()),
            };
            let frame = v.encode().unwrap();
            let delta = DeltaRecord {
                subject: v.vintage_subject(),
                kind: "meas.vintage.v2".into(),
                lane: "operator".into(),
                cas_root: Some(root),
                refs: vec![],
                payload: frame.clone(),
            };
            let receipt = node
                .ledger
                .append_batch(
                    ContextId::CellMeas,
                    format!("measure-{vintage}"),
                    "synthetic-writer",
                    "m1-dev",
                    node.stack_lock_digest,
                    DurabilityClass::Durable,
                    vec![delta],
                    vec![],
                    Some(time),
                )
                .unwrap();
            let id = node.publish_current_anchor_with_evidence(time).unwrap();
            retained.push((node.anchor_at(&id).unwrap().clone(), frame, receipt.seq));
        }
        let admission = |index: usize, source: usize| {
            let (_, frame, recorded) = &retained[source];
            Admission {
                anchor: &retained[index].0,
                revision_digest: hash(frame),
                sources: BTreeMap::from([(
                    hash(frame),
                    Measurement {
                        frame: frame.clone(),
                        recorded: *recorded,
                        label: Label::public(),
                        ceiling: Ceiling::Measured,
                    },
                )]),
            }
        };
        assert_eq!(
            node.check_retained_meters(day, &[admission(0, 0), admission(1, 1)]),
            Ok(())
        );
        assert_eq!(
            node.check_retained_meters(day, &[admission(1, 0)]),
            Err("stale")
        );
        assert_eq!(
            node.check_retained_meters(day, &[admission(2, 2)]),
            Err("cas")
        );
    }

    #[test]
    fn canonical_sets_reject_duplicates_and_ambiguous_fields() {
        let canon = |s: &str| canonicalize(&mut json::parse(s.as_bytes()).unwrap());
        assert_eq!(
            canon(r#"{"links":[{"from":"m","to":"b"},{"from":"m","to":"a"}]}"#).unwrap(),
            br#"{"links":[{"from":"m","to":"a"},{"from":"m","to":"b"}]}"#
        );
        assert_eq!(
            canon(r#"{"links":[{"from":"x","to":"a"},{"from":"x","to":"a"}]}"#),
            Err("duplicate")
        );
        assert!(json::parse(br#"{"scope":{},"scope":{}}"#).is_err());
    }
}
