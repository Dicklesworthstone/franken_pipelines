//! Authenticated source-owner admission and retained-anchor reconciliation.
use super::*;
use fpline_claim::{Recipient, ViewerContext};
use fpline_core::WorldId;
use fpline_projection::ProjectionCut;
use fpline_prover::reconciliation::reconcile;
use fpline_registry::Registry;
use fpline_units::RuntimeId;
use crate::{CallerSurface, ServiceNode, ServiceRoleCap, SessionCredential, VerifiedSession};

impl ServiceNode {
    /// Admit a complete synthetic period from its exact governed source. A
    /// duplicate key replays before observing the clock or writing any CAS/log
    /// bytes. A correction is a new source-bound consecutive immutable vintage.
    pub fn admit_prover_measurement(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &ProverMeasurementWrite<'_>, context: &ViewContext<'_>,
    ) -> Result<Projected<ProverMeasurementCommit>, ProverMeasurementError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::Owner)?;
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.prover_measurement_context(&session, scope, context)?;
        if session.surface != CallerSurface::Service {
            return Err(AuthError::MintSurface("synthetic period admission requires its authenticated service owner".into()).into());
        }
        if scope.principal.as_str() != session.principal_id
            || write.source.scope().principal != scope.principal || write.source.scope().world != scope.world {
            return Err(ProverMeasurementError::Invalid("synthetic period requires its same-world authenticated capture owner"));
        }
        if self.ledger.is_degraded(ContextId::CellMeas).is_some() || self.ledger.is_degraded(ContextId::CellSrc).is_some() {
            return Err(ProverMeasurementError::Integrity("period source or measurement authority is degraded"));
        }
        let source = write.source.source.clone();
        if !source_permitted(scope, &source, context)?
            || !guard_original_source(&self.ledger, &source, context)? {
            return Ok(Projected::NotFound);
        }
        if write.key.is_empty() || write.key.len() > 1024 {
            return Err(ProverMeasurementError::Invalid("period admission needs a bounded idempotency key"));
        }
        let document = document::parse(write.source.bytes(), source.source_sha256)?;
        if document.world() != &scope.world {
            return Err(ProverMeasurementError::Invalid("synthetic document belongs to a different scenario world"));
        }
        let mut event = Event { scope: scope.clone(), key: write.key.into(), source,
            system: document.system.clone(), period: document.period.clone(), vintage: document.vintage,
            predecessor: document.predecessor, declared_available: document.available,
            parser: document::parser_fingerprint(), refs: vec![] };
        let Projected::Visible(refs) = verify_source(&self.ledger, &self.cas, &event, context)?
            else { return Ok(Projected::NotFound); };
        event.refs = refs;
        let head = self.ledger.head(ContextId::CellMeas);
        let Projected::Visible(records) = recover(&self.ledger, &self.cas, scope, context, head.seq, None, None)?
            else { return Ok(Projected::NotFound); };
        if event.vintage > 1 {
            if let Some(previous) = records.iter().find(|record| record.event.system == event.system
                && record.event.period == event.period && record.event.vintage.checked_add(1) == Some(event.vintage)
                && Some(record.receipt.source_sha256) == event.predecessor) {
                event.refs.push(previous.receipt.committed); event.refs.sort(); event.refs.dedup();
            }
        }
        let digest = event.input_digest()?;
        if let Some(previous) = records.iter().find(|record| record.event.key == write.key) {
            if previous.receipt.input_digest != digest {
                return Err(ProverMeasurementError::Conflict("period idempotency key names different captured bytes or support"));
            }
            let receipt = previous.receipt.clone();
            let anchor = self.reconcile_prover_measurement_commit(receipt.committed, receipt.record_time)
                .map_err(ProverMeasurementError::Publication)?;
            return Ok(Projected::Visible(ProverMeasurementCommit { receipt, already_prepared: true, anchor }));
        }
        // The canonical measurement owner cannot create a parallel vintage
        // series by changing its observation-policy or principal scope.
        for batch in self.ledger.batches_for(ContextId::CellMeas) {
            for delta in batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND) {
                let Ok(other) = codec::decode(&delta.payload) else { return Ok(Projected::NotFound); };
                if other.system == event.system && other.period == event.period && other.scope != event.scope {
                    return Ok(Projected::NotFound);
                }
            }
        }
        let previous = records.iter().rev().find(|record|
            record.event.system == event.system && record.event.period == event.period);
        check_revision(&event, previous.map(|record| &record.event))?;
        if records.len() >= MAX_SCOPE_RECORDS {
            return Err(ProverMeasurementError::Invalid("period admission scope record bound reached"));
        }
        codec::decode(&codec::encode(&event)?)?;
        let time = self.observe_record_time().map_err(ProverMeasurementError::Clock)?;
        if time.observed_at() < context.viewer.at() {
            return Err(ProverMeasurementError::Clock("record precedes current material/disclosure check".into()));
        }
        let viewer = ViewerContext::from_resolved(session.world.clone(), context.viewer.recipient().clone(),
            context.viewer.purpose().clone(), time.observed_at());
        let record_context = ViewContext { viewer: &viewer, policy: context.policy, usage: context.usage };
        if !permitted(&event, &record_context)?
            || !guard_original_source(&self.ledger, &event.source, &record_context)? {
            return Ok(Projected::NotFound);
        }
        if self.ledger.writer_owner(ContextId::CellMeas).is_none() {
            self.ledger.register_writer(ContextId::CellMeas, "fplined-CELL-MEAS");
        }
        let producer = self.ledger.writer_owner(ContextId::CellMeas)
            .ok_or(ProverMeasurementError::Integrity("measurement writer is unavailable"))?.to_owned();
        let receipt = commit(&mut self.ledger, &mut self.cas, event,
            ContextRef { context: ContextId::CellMeas, seq: head.seq, digest: head.digest },
            producer, self.stack_lock_digest, time)?;
        let anchor = self.reconcile_prover_measurement_commit(receipt.committed, receipt.record_time)
            .map_err(ProverMeasurementError::Publication)?;
        Ok(Projected::Visible(ProverMeasurementCommit { receipt, already_prepared: false, anchor }))
    }

    /// Recompute a period from the original retained source and the exact
    /// served CELL-MEAS/CELL-SRC cut. This read never writes a case, posting,
    /// allocation or gate record; E0/E1 output remains screen-only.
    pub fn read_prover_measurement_at(
        &self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, read: &ProverMeasurementRead, context: &ViewContext<'_>, registry: &Registry,
    ) -> Result<Projected<ProverMeasurementView>, ProverMeasurementError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.read_prover_measurement_for_session(session, scope, read, context, registry)
    }

    pub(crate) fn read_prover_measurement_for_session(
        &self, session: &VerifiedSession, scope: &FilingDecisionScope, read: &ProverMeasurementRead,
        context: &ViewContext<'_>, registry: &Registry,
    ) -> Result<Projected<ProverMeasurementView>, ProverMeasurementError> {
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        self.prover_measurement_context(session, scope, context)?;
        if read.decided_at > context.viewer.at() {
            return Err(ProverMeasurementError::Invalid("208 AvailabilityLookahead: period decision time is in the future"));
        }
        document::period_interval(&read.period)?;
        if read.vintage == Some(0) { return Err(ProverMeasurementError::Invalid("period vintages begin at one")); }
        let anchor = self.anchor_at(&read.anchor)
            .ok_or(ProverMeasurementError::Invalid("period anchor is unavailable or retired"))?;
        let cap = anchor.contexts.get(&ContextId::CellMeas).map_or(0, |head| head.seq);
        let Projected::Visible(records) = recover(&self.ledger, &self.cas, scope, context, cap, Some(anchor), Some(read))?
            else { return Ok(Projected::NotFound); };
        let mut available = BTreeMap::new();
        let selected = records.iter().rev().find(|record|
            record.event.system == read.system && record.event.period == read.period
                && read.vintage.is_none_or(|vintage| vintage == record.event.vintage)
                && record.receipt.available.available_by(read.decided_at)
                && crate::filing_store::operationally_available(&self.ledger, record.receipt.committed,
                    read.decided_at, &mut available));
        let Some(selected) = selected else { return Ok(Projected::NotFound); };
        let cut = QueryCut::new(RuntimeId::parse(&read.anchor)
            .map_err(|_| ProverMeasurementError::Invalid("invalid retained period anchor identity"))?, cap, read.decided_at)?;
        let input = selected.document.input(&selected.receipt, cut, anchor.digest())?;
        let reconciliation = reconcile(&input, read.level, read.purpose, registry)?;
        Ok(Projected::Visible(ProverMeasurementView { receipt: selected.receipt.clone(), reconciliation }))
    }

    pub(super) fn prover_measurement_context(
        &self, session: &VerifiedSession, scope: &FilingDecisionScope, context: &ViewContext<'_>,
    ) -> Result<(), ProverMeasurementError> {
        if !matches!(&session.world, WorldId::Sim { .. }) {
            return Err(ProverMeasurementError::Invalid("350 M1 period measurements require an explicitly synthetic Gym world"));
        }
        if scope.world != session.world || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(ScopeId::parse(&session.principal_id)?)
            || scope.context.as_str() != ContextId::CellMeas.as_str()
            || scope.observation_policy == Digest::from_bytes([0; 32])
            || context.usage.form != DisclosureForm::TypedValue {
            return Err(ProverMeasurementError::Invalid("period scope/viewer differs from its authenticated world or typed read form"));
        }
        Ok(())
    }

    fn reconcile_prover_measurement_commit(
        &mut self, committed: ContextRef, record_time: TimeEvidence,
    ) -> Result<String, String> {
        let batches = self.ledger.batches_for(ContextId::CellMeas);
        if committed.context != ContextId::CellMeas || !batches.iter()
            .any(|batch| batch.seq == committed.seq && batch.digest() == committed.digest) {
            return Err("period reconciliation requires its retained CELL-MEAS admission".into());
        }
        let head = self.ledger.head(ContextId::CellMeas);
        self.supervisor.record_verified_commit(ContextId::CellMeas.as_str(), head.seq).map_err(|e| e.to_string())?;
        let published = self.latest_anchor_id.as_deref().and_then(|id| self.anchor_at(id))
            .filter(|anchor| anchor.contexts.get(&ContextId::CellMeas).is_some_and(|h| *h == head))
            .map(|anchor| anchor.anchor_id.clone());
        if let Some(id) = published
            && !self.projection.is_rebuilding()
            && self.projection.high_water_marks().get(ContextId::CellMeas.as_str()).copied().unwrap_or(0) == head.seq {
            return Ok(id);
        }
        if self.projection.is_rebuilding() {
            // Rebuild every projected authority together; a measurement-only
            // rebuild must not discard retained filing or rate-period state.
            let mut projected = Vec::new();
            for context in [ContextId::CellFil, ContextId::CellMeas, ContextId::CellEp] {
                for batch in self.ledger.batches_for(context) {
                    projected.push(self.project_context_batch(batch).map_err(|e| e.to_string())?);
                }
            }
            let (_, heads) = self.projected_ledger_hwms();
            let staged = ProjectionCut::from_heads(self.latest_anchor_id.clone()
                .unwrap_or_else(|| "anc_genesis".into()), heads);
            self.projection.rebuild_from_log(&projected, staged).map_err(|e| e.to_string())?;
        } else {
            let hwm = self.projection.high_water_marks().get(ContextId::CellMeas.as_str()).copied().unwrap_or(0);
            for batch in self.ledger.batches_for(ContextId::CellMeas).iter().filter(|batch| batch.seq > hwm) {
                let projected = self.project_meas_batch(batch).map_err(|e| e.to_string())?;
                if let Err(error) = self.projection.apply_batch(&projected) {
                    self.projection.begin_rebuild("period measurement committed; projection reconciliation required");
                    return Err(error.to_string());
                }
            }
        }
        let time = self.ledger.all_heads().keys().filter_map(|context|
            self.ledger.batches_for(*context).last().map(|batch| batch.record_time))
            .max_by_key(|time| time.observed_at()).unwrap_or(record_time);
        let anchor = self.publish_current_anchor_with_evidence(time)?;
        self.projection.seal_cut(ProjectionCut::from_heads(anchor.clone(), self.projection.high_water_marks()))
            .map_err(|e| e.to_string())?;
        self.supervisor.set_projection_ready(head.seq);
        Ok(anchor)
    }
}
