//! Authenticated node entry points. Source/disclosure policy resolution stays
//! with its trusted owner; no JSON request can manufacture that policy.
use super::*;
use fpline_claim::{DisclosureForm, FilingQuery, FilingSelection, QueryCut, Recipient};
use fpline_projection::ProjectionCut;
use fpline_units::RuntimeId;
use crate::{ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential};

impl ServiceNode {
    /// Admit a real source-bound extraction under the authenticated Survey owner.
    /// `context` is the policy owner's current resolved disclosure snapshot, not
    /// a policy supplied by an untrusted wire caller. Its time remains separate
    /// from the single record-clock observation made for a fresh durable write.
    /// The owner independently qualifies the issuer/publication/delivery witness;
    /// this boundary verifies its retained bytes and exact content bindings.
    #[allow(clippy::too_many_arguments)]
    pub fn admit_extracted_filing(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &FilingWrite<'_>,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<FilingCommit>, FilingStoreError> {
        self.admit_filing_with_material(credential, peer_uid, scope, write, None, registry, context)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn admit_filing_with_material(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &FilingWrite<'_>, material: Option<FilingMaterial<'_>>,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<FilingCommit>, FilingStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.sessions.require_role(&session, ServiceRoleCap::Harvester)?;
        self.filing_owner_context(&session, scope, context)?;
        if self.role != ProcessRole::Harvester || scope.principal.as_str() != session.principal_id {
            return Err(FilingStoreError::Invalid("typed filing admission requires its authenticated harvester/decider owner"));
        }
        if self.ledger.is_degraded(ContextId::CellFil).is_some() {
            return Err(FilingStoreError::Integrity("filing authority writer is degraded"));
        }
        // Authentication and owner scoping precede even the handoff encoding.
        let retained = material.map(|input| -> Result<_, FilingStoreError> {
            Ok([retain_source_input(input.source)?, retain_source_input(input.witness)?])
        }).transpose()?;
        let Projected::Visible(prepared) = prepare(&self.ledger, &self.cas, scope, write, registry, context, retained)?
            else { return Ok(Projected::NotFound); };
        let (receipt, already_prepared) = match prepared {
            Prepared::Replay(receipt) => (receipt, true),
            Prepared::Fresh { event, fact, act, expected_head } => {
                // Auth, current rights, source integrity and same-key replay all
                // precede this observation. A replay needs no working new clock.
                let time = self.observe_record_time().map_err(FilingStoreError::Clock)?;
                if time.observed_at() < context.viewer.at() {
                    return Err(FilingStoreError::Invalid("filing record clock precedes its current permission check"));
                }
                let viewer = fpline_claim::ViewerContext::from_resolved(context.viewer.world().clone(),
                    context.viewer.recipient().clone(), context.viewer.purpose().clone(), time.observed_at());
                let current = ViewContext { viewer: &viewer, ..*context };
                if !permitted(&event, &current)? || !permitted_archives(&event, &fact, &act, &current)? {
                    return Ok(Projected::NotFound);
                }
                let producer = self.ledger.writer_owner(ContextId::CellFil)
                    .unwrap_or("fplined-CELL-FIL").to_owned();
                (commit(&mut self.ledger, &mut self.cas, event, fact, act, expected_head,
                    producer, self.stack_lock_digest, time)?, false)
            }
        };
        let anchor = self.reconcile_admitted_filing(&receipt)?;
        Ok(Projected::Visible(FilingCommit { receipt, already_prepared, anchor }))
    }

    /// Extract a retained XBRL instance and commit every admitted observed cell
    /// in one canonical CELL-FIL batch. Missing/uncollected cells remain explicit
    /// coverage; the owner still supplies independent availability evidence.
    #[allow(clippy::too_many_arguments)]
    pub fn admit_captured_xbrl(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &XbrlBatchWrite<'_, '_>,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<FilingBatchCommit>, FilingStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.sessions.require_role(&session, ServiceRoleCap::Harvester)?;
        self.filing_owner_context(&session, scope, context)?;
        if self.role != ProcessRole::Harvester || scope.principal.as_str() != session.principal_id {
            return Err(FilingStoreError::Invalid("atomic filing admission requires its authenticated harvester/decider owner"));
        }
        if self.ledger.is_degraded(ContextId::CellFil).is_some() {
            return Err(FilingStoreError::Integrity("filing authority writer is degraded"));
        }
        let Projected::Visible(prepared) = batch::prepare_xbrl(&self.ledger, &self.cas, scope, write, registry, context)?
            else { return Ok(Projected::NotFound); };
        let (recorded, already_prepared) = match prepared {
            batch::PreparedBatch::Replay(recorded) => (recorded, true),
            batch::PreparedBatch::Fresh { manifest, rows, expected_head } => {
                let time = self.observe_record_time().map_err(FilingStoreError::Clock)?;
                if time.observed_at() < context.viewer.at() {
                    return Err(FilingStoreError::Invalid("filing record clock precedes its current permission check"));
                }
                let viewer = fpline_claim::ViewerContext::from_resolved(session.world.clone(),
                    context.viewer.recipient().clone(), context.viewer.purpose().clone(), time.observed_at());
                let current = ViewContext { viewer: &viewer, ..*context };
                for (event, fact, act) in &rows {
                    if !permitted(event, &current)? || !permitted_archives(event, fact, act, &current)? {
                        return Ok(Projected::NotFound);
                    }
                }
                let producer = self.ledger.writer_owner(ContextId::CellFil)
                    .unwrap_or("fplined-CELL-FIL").to_owned();
                (batch::commit_batch(&mut self.ledger, &mut self.cas, manifest, rows,
                    expected_head, producer, self.stack_lock_digest, time)?, false)
            }
        };
        let receipts = recorded.receipts();
        let receipt = receipts.first().ok_or(FilingStoreError::Integrity("committed filing batch contains no fact"))?;
        let anchor = self.reconcile_admitted_filing(receipt)?;
        Ok(Projected::Visible(recorded.finish(already_prepared, anchor)))
    }

    /// Resolve the actual retained anchor before constructing the typed cut.
    /// The original decider and frozen policy come from the exact retained scope;
    /// current viewer permissions are independently checked on every read.
    /// HistoricalPublic is labelled by FilingSelection and cannot become an
    /// operational Claim. An Order policy requires a retained input manifest;
    /// this extraction-admission path never invents such a manifest.
    #[allow(clippy::too_many_arguments)]
    pub fn read_admitted_filing(
        &self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, read: &FilingRead,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<FilingSelection, FilingQueryError>>, FilingStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        self.filing_owner_context(session, scope, context)?;
        let anchor = self.anchor_at(&read.anchor).ok_or(FilingStoreError::Invalid("typed filing anchor is unavailable or retired"))?;
        let cap = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
        // LatestAsKnownAt can freeze knowledge before the enclosing query cut.
        // Retained record and causal clocks must honor that earlier boundary as
        // well as the source's declared delivery time checked by FilingHistory.
        let effective_at = match &read.policy {
            Some(FilingVintagePolicy::LatestAsKnownAt(at)) => read.decided_at.min(*at),
            _ => read.decided_at,
        };
        let operational_at = (read.mode == FilingReadMode::Operational).then_some(effective_at);
        let Projected::Visible(state) = recover(&self.ledger, &self.cas, scope, registry, context, cap, Some(anchor), operational_at)?
            else { return Ok(Projected::NotFound); };
        let cut = QueryCut::new(RuntimeId::parse(&read.anchor).map_err(|_| FilingStoreError::Invalid("invalid retained filing anchor identity"))?, cap, read.decided_at)?;
        state.history.project(&FilingQuery { cell: read.cell.clone(), policy: read.policy.clone(), cut,
            parser: read.parser.clone(), mode: read.mode, require_fact: read.require_fact.clone() }, context).map_err(Into::into)
    }

    fn filing_owner_context(
        &self, session: &crate::VerifiedSession, scope: &FilingDecisionScope,
        context: &ViewContext<'_>,
    ) -> Result<(), FilingStoreError> {
        if scope.world != session.world || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(
                fpline_claim::ScopeId::parse(&session.principal_id)?)
            || scope.context.as_str() != ContextId::CellFil.as_str()
            || scope.observation_policy == Digest::from_bytes([0; 32])
            || context.usage.form != DisclosureForm::TypedValue {
            return Err(FilingStoreError::Invalid("typed filing scope/viewer does not match its authenticated world and read form"));
        }
        Ok(())
    }

    fn reconcile_admitted_filing(&mut self, receipt: &FilingAdmissionReceipt) -> Result<String, FilingStoreError> {
        self.reconcile_cell_fil_commit(receipt.committed, receipt.record_time)
            .map_err(FilingStoreError::Publication)
    }

    /// Reconcile one already durable CELL-FIL admission through the shared
    /// projection and whole-anchor publisher. Source-specific owners retain
    /// their own admission schemas; this method never supplies source clocks.
    pub(crate) fn reconcile_cell_fil_commit(
        &mut self, committed: ContextRef, record_time: TimeEvidence,
    ) -> Result<String, String> {
        verify_reference(&self.ledger, committed).map_err(|e| e.to_string())?;
        if committed.context != ContextId::CellFil {
            return Err("reconciliation requires a CELL-FIL admission".into());
        }
        let head = self.ledger.head(ContextId::CellFil);
        self.supervisor.record_verified_commit(ContextId::CellFil.as_str(), head.seq)
            .map_err(|e| e.to_string())?;
        // An already published receipt keeps the ordinary idempotent read path
        // free of clock and durable writes, including after a process restart.
        let published = self.latest_anchor_id.as_deref().and_then(|id| self.anchor_at(id))
            .filter(|anchor| anchor.contexts.get(&ContextId::CellFil).is_some_and(|h| *h == head))
            .map(|anchor| anchor.anchor_id.clone());
        if let Some(id) = published
            && !self.projection.is_rebuilding()
            && self.projection.high_water_marks().get(ContextId::CellFil.as_str()).copied().unwrap_or(0) == head.seq {
            return Ok(id);
        }

        let hwm = self.projection.high_water_marks().get(ContextId::CellFil.as_str()).copied().unwrap_or(0);
        if self.projection.is_rebuilding() {
            let batches = self.ledger.batches_for(ContextId::CellFil).iter()
                .map(|batch| self.project_filing_batch(batch)).collect::<Result<Vec<_>,_>>()
                .map_err(|e| e.to_string())?;
            let staged = ProjectionCut::from_heads(self.latest_anchor_id.clone().unwrap_or_else(|| "anc_genesis".into()),
                BTreeMap::from([(ContextId::CellFil.as_str().into(),head.seq)]));
            self.projection.rebuild_from_log(&batches,staged).map_err(|e| e.to_string())?;
        } else {
            for batch in self.ledger.batches_for(ContextId::CellFil).iter().filter(|b| b.seq > hwm) {
                let projected = self.project_filing_batch(batch).map_err(|e| e.to_string())?;
                if let Err(e) = self.projection.apply_batch(&projected) {
                    self.projection.begin_rebuild("typed filing committed; projection reconciliation required");
                    return Err(e.to_string());
                }
            }
        }
        // Use the latest actual committed observation if recovery includes later
        // source/other-context writes. This is record evidence, never publication.
        let time = self.ledger.all_heads().keys().filter_map(|context|
            self.ledger.batches_for(*context).last().map(|batch| batch.record_time))
            .max_by_key(|time| time.observed_at()).unwrap_or(record_time);
        let id = self.publish_current_anchor_with_evidence(time)?;
        let cut = ProjectionCut::from_heads(id.clone(), self.projection.high_water_marks());
        self.projection.seal_cut(cut).map_err(|e| e.to_string())?;
        self.supervisor.set_projection_ready(head.seq);
        Ok(id)
    }
}
