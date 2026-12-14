//! Service-owned admission coordinates, causal cuts and current disclosure.
use super::*;
use fpline_claim::{DisclosureForm, QueryCut, Recipient, ScopeId, ViewerContext};
use fpline_core::WorldId;
use fpline_units::RuntimeId;
use crate::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential};

impl ServiceNode {
    /// Admit an exact retained WNGSR capture and the source owner's explicit
    /// evidence interpretation. No wire-supplied sequence, source timestamp
    /// inferred from a schedule, or caller-provided parsed value is accepted.
    pub fn admit_wngsr(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &WngsrWrite<'_>, context: &ViewContext<'_>,
    ) -> Result<Projected<WngsrCommit>, WngsrStoreError> {
        self.admit_wngsr_with_parser(credential, peer_uid, scope, write,
            EiaParserVersion::CURRENT, context)
    }

    /// Admit using an explicitly supported compiled parser implementation.
    /// This supports parser-pinned source-owner imports without accepting an
    /// arbitrary identity or backdating a fresh authority record. Retrying an
    /// existing key always preserves its originally committed parser and intent.
    pub fn admit_wngsr_with_parser(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &WngsrWrite<'_>,
        parser: EiaParserVersion, context: &ViewContext<'_>,
    ) -> Result<Projected<WngsrCommit>, WngsrStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::Harvester)?;
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.wngsr_context(&session, scope, context)?;
        if session.surface != CallerSurface::Service {
            return Err(AuthError::MintSurface("WNGSR admission requires its authenticated service owner".into()).into());
        }
        if matches!(&session.world, WorldId::Sim { .. }) {
            return Err(AuthError::WorldMismatch("WNGSR acquisition evidence cannot be admitted in Gym".into()).into());
        }
        if self.role != ProcessRole::Harvester || scope.principal.as_str() != session.principal_id {
            return Err(WngsrStoreError::Invalid("WNGSR admission requires its authenticated harvester/decider owner"));
        }
        if self.ledger.is_degraded(ContextId::CellFil).is_some() || self.ledger.is_degraded(ContextId::CellSrc).is_some() {
            return Err(WngsrStoreError::Integrity("WNGSR source or observation authority is degraded"));
        }
        let Projected::Visible(prepared) = prepare(&self.ledger, &self.cas, scope, write, parser, context)?
            else { return Ok(Projected::NotFound); };
        let (receipt, already_prepared) = match prepared {
            Prepared::Replay(receipt) => (receipt, true),
            Prepared::Fresh { event, bytes, expected_head } => {
                // Same-key replay and all source/permission checks precede the
                // one fresh clock observation. A broken clock cannot block replay.
                let time = self.observe_record_time().map_err(WngsrStoreError::Clock)?;
                if time.observed_at() < context.viewer.at() {
                    return Err(WngsrStoreError::Clock("record precedes the current material/disclosure check".into()));
                }
                // A grant checked earlier may expire before this write. Its
                // validity is evaluated again at the actual record observation.
                let viewer = ViewerContext::from_resolved(session.world.clone(),
                    context.viewer.recipient().clone(), context.viewer.purpose().clone(), time.observed_at());
                let record_context = ViewContext { viewer: &viewer, policy: context.policy, usage: context.usage };
                if !permitted(&event, &record_context)? { return Ok(Projected::NotFound); }
                let producer = self.ledger.writer_owner(ContextId::CellFil)
                    .unwrap_or("fplined-CELL-FIL").to_owned();
                (commit(&mut self.ledger, &mut self.cas, event, &bytes, expected_head,
                    producer, self.stack_lock_digest, time)?, false)
            }
        };
        let anchor = self.reconcile_cell_fil_commit(receipt.committed, receipt.record_time)
            .map_err(WngsrStoreError::Publication)?;
        Ok(Projected::Visible(WngsrCommit { receipt, already_prepared, anchor }))
    }

    /// Rebuild the exact eligible history at a retained whole anchor. Later
    /// records, permission checks, and uncertain causal clocks cannot be
    /// backdated by supplying an earlier decision time with a newer anchor.
    pub fn read_wngsr_at(
        &self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, read: &WngsrRead, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<WngsrSeriesView, WngsrHistoryError>>, WngsrStoreError> {
        let Projected::Visible((history, cut)) = self.wngsr_history_at(
            credential, peer_uid, scope, read, context,
        )? else { return Ok(Projected::NotFound); };
        history.project_region(read.region, read.policy, &cut, &Label::public(), context).map_err(Into::into)
    }

    /// Read the publisher's explicit weekly net changes from the same durable
    /// captures and causal cut as stock reads. A later previous-week stock does
    /// not replace a retained change, and no difference or implied flow is used.
    pub fn read_wngsr_changes_at(
        &self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, read: &WngsrRead, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<WngsrChangeSeriesView, WngsrHistoryError>>, WngsrStoreError> {
        let Projected::Visible((history, cut)) = self.wngsr_history_at(
            credential, peer_uid, scope, read, context,
        )? else { return Ok(Projected::NotFound); };
        history.project_region_changes(read.region, read.policy, &cut, &Label::public(), context).map_err(Into::into)
    }

    fn wngsr_history_at(
        &self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, read: &WngsrRead, context: &ViewContext<'_>,
    ) -> Result<Projected<(WngsrHistory, QueryCut)>, WngsrStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        self.wngsr_context(session, scope, context)?;
        if read.decided_at > context.viewer.at() {
            return Err(WngsrHistoryError::AvailabilityLookahead.into());
        }
        let anchor = self.anchor_at(&read.anchor)
            .ok_or(WngsrStoreError::Invalid("WNGSR anchor is unavailable or retired"))?;
        let cap = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
        let Projected::Visible(state) = recover(&self.ledger, &self.cas, scope, context,
            cap, Some(anchor), Some(read.decided_at))? else { return Ok(Projected::NotFound); };
        if state.snapshots.is_empty() { return Ok(Projected::NotFound); }
        let history = WngsrHistory::new(state.snapshots)?;
        let cut = QueryCut::new(RuntimeId::parse(&read.anchor)
            .map_err(|_| WngsrStoreError::Invalid("invalid retained WNGSR anchor identity"))?, cap, read.decided_at)?;
        Ok(Projected::Visible((history, cut)))
    }

    fn wngsr_context(
        &self, session: &crate::VerifiedSession, scope: &FilingDecisionScope, context: &ViewContext<'_>,
    ) -> Result<(), WngsrStoreError> {
        if scope.world != session.world || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(ScopeId::parse(&session.principal_id)?)
            || scope.context.as_str() != ContextId::CellFil.as_str()
            || scope.observation_policy == Digest::from_bytes([0; 32])
            || context.usage.form != DisclosureForm::TypedValue {
            return Err(WngsrStoreError::Invalid("WNGSR scope/viewer does not match its authenticated world and typed read form"));
        }
        Ok(())
    }
}

