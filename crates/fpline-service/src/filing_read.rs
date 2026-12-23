//! Resolve an operational filing read to one retained, ready cut (BD-026).
use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_envelope::{Envelope, ExitCode, JsonValue, json};
use fpline_ledger::{ContextId, DeltaRecord, LedgerBatch};
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, FilingFactRow, ProjectedAnswer, ProjectionBatch, ProjectionCut, ProjectionError,
    ProjectionEvent, ProjectionStore, RegisteredScale, TariffTextRow,
};

use crate::daemon::{
    ServiceNode, ServiceReply, decode_filing_delta, decode_tariff_delta, optional_bool_arg,
    optional_opt_str_arg,
};
use crate::session::VerifiedSession;

fn filing_integrity(seq: u64, reason: &str) -> ProjectionError {
    ProjectionError::CutIntegrityViolation {
        detail: format!("filing evidence at CELL-FIL seq {seq}: {reason}"),
    }
}

impl ServiceNode {
    /// The ledger payload is an indexable copy, not a substitute for its source
    /// object. Verify the committed root, all chunks, the raw hash and exact
    /// payload binding before a filing can enter a projection or a read.
    #[cfg(feature = "m0")]
    pub(crate) fn verified_filing_delta(
        &self,
        seq: u64,
        delta: &DeltaRecord,
    ) -> Result<FilingFactRow, ProjectionError> {
        Self::verified_filing_delta_in_batch(&self.cas, seq, delta, false)
    }

    fn verified_filing_delta_in_batch(
        cas: &fpline_object::CasStore,
        seq: u64,
        delta: &DeltaRecord,
        raw_source_backed: bool,
    ) -> Result<FilingFactRow, ProjectionError> {
        if delta.kind != "filing.fact" {
            return Err(filing_integrity(seq, "unexpected delta kind"));
        }
        let root = delta.cas_root.ok_or_else(|| {
            filing_integrity(seq, "committed filing.fact has no CAS source root")
        })?;
        if !raw_source_backed {
            let bytes = Self::verified_filing_source(cas, seq, root)?;
            let cas_matches_without_idem = bytes == delta.payload || match (json::parse(&bytes), json::parse(&delta.payload)) {
                (Ok(JsonValue::Object(cas_map)), Ok(JsonValue::Object(mut delta_map))) => {
                    delta_map.retain(|k, _| !k.starts_with("_idem_"));
                    cas_map == delta_map
                }
                _ => false,
            };
            if !cas_matches_without_idem {
                return Err(filing_integrity(seq, "CAS source does not match the committed payload"));
            }
        }
        let row = decode_filing_delta(seq, delta)
            .ok_or_else(|| filing_integrity(seq, "undecodable filing.fact delta"))?;
        if row.fact_id.trim().is_empty() || row.fact_id != delta.subject {
            return Err(filing_integrity(seq, "fact identity does not match the committed subject"));
        }
        Ok(row)
    }

    fn verified_filing_source(cas: &fpline_object::CasStore, seq: u64, root: fpline_core::Digest) -> Result<Vec<u8>, ProjectionError> {
        cas.get_verified(root).map(|(_, bytes)| bytes).map_err(|error| {
            filing_integrity(seq, &format!("CAS source verification failed: {error}"))
        })
    }

    pub(crate) fn project_filing_batch(
        &self,
        batch: &LedgerBatch,
    ) -> Result<ProjectionBatch, ProjectionError> {
        Self::project_filing_from(&self.cas, batch)
    }

    pub(crate) fn project_filing_from(
        cas: &fpline_object::CasStore,
        batch: &LedgerBatch,
    ) -> Result<ProjectionBatch, ProjectionError> {
        if batch.context != ContextId::CellFil {
            return Err(filing_integrity(batch.seq, "unexpected authority context"));
        }
        let raw_source_roots: BTreeSet<_> = batch
            .deltas
            .iter()
            .filter(|d| matches!(d.kind.as_str(), "filing.xbrl" | "filing.dbf"))
            .filter_map(|d| d.cas_root)
            .collect();
        let mut events = Vec::new();
        let mut subjects = BTreeSet::new();
        // A filing backs many amounts, so its bytes are hashed once for the batch.
        let mut verified = BTreeSet::new();
        for delta in &batch.deltas {
            if delta.kind == "filing.fact" {
                let raw_backed = match delta.cas_root.filter(|r| raw_source_roots.contains(r)) {
                    Some(root) => {
                        if verified.insert(root) { Self::verified_filing_source(cas, batch.seq, root)?; }
                        true
                    }
                    None => false,
                };
                let row = Self::verified_filing_delta_in_batch(cas, batch.seq, delta, raw_backed)?;
                if !subjects.insert(row.fact_id.clone()) {
                    return Err(filing_integrity(batch.seq, "multiple revisions of one fact in a batch"));
                }
                events.push(ProjectionEvent::UpsertFilingFact(row));
            } else if delta.kind == "tariff.doc" {
                let root = delta.cas_root.ok_or_else(|| {
                    filing_integrity(batch.seq, "committed tariff.doc has no CAS source root")
                })?;
                if verified.insert(root) { Self::verified_filing_source(cas, batch.seq, root)?; }
                let trow = decode_tariff_delta(batch.seq, delta)
                    .ok_or_else(|| filing_integrity(batch.seq, "undecodable tariff.doc delta"))?;
                events.push(ProjectionEvent::UpsertTariffText(trow));
            }
        }
        Ok(ProjectionBatch {
            context: ContextId::CellFil.as_str().to_owned(),
            seq: batch.seq,
            batch_digest: *batch.digest().as_bytes(),
            events,
        })
    }

    /// A live index must not conceal damage to the immutable evidence behind
    /// its cut. Later unrelated objects are deliberately outside this check.
    pub(crate) fn verify_filing_cut(&self, cut: &ProjectionCut) -> Result<(), ProjectionError> {
        let cap = cut.context_heads.get(ContextId::CellFil.as_str()).copied().unwrap_or(0);
        let mut verified = 0_u64;
        for batch in self.ledger.batches_for(ContextId::CellFil).iter()
            .take_while(|batch| batch.seq <= cap)
        {
            if verified.checked_add(1) != Some(batch.seq) {
                return Err(filing_integrity(batch.seq, "noncontiguous authority prefix"));
            }
            self.project_filing_batch(batch)?;
            verified = batch.seq;
        }
        if verified != cap {
            return Err(filing_integrity(cap, "selected cut is not retained in authority history"));
        }
        Ok(())
    }

    pub(crate) fn filing_read_cut(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &BTreeMap<String, JsonValue>,
        allow_older: bool,
    ) -> Result<ProjectionCut, Box<ServiceReply>> {
        let cell = ContextId::CellFil.as_str();
        let as_of = optional_opt_str_arg(args, "as_of").map_err(|message| {
            Box::new(self.reply_refusal_for(
                Some(session),
                Some(cell),
                verb,
                201,
                "InvalidAsOf",
                message,
                ExitCode::Usage,
                vec![],
            ))
        })?;
        let requested = if let Some(id) = as_of {
            // anchor_at also rejects a suffix retired by reviewed repair.
            let anchor = self.anchor_at(&id).ok_or_else(|| {
                Box::new(self.reply_refusal_for(
                    Some(session),
                    Some(cell),
                    verb,
                    201,
                    "UnknownAnchor",
                    "The requested anchor is unavailable on this service node.",
                    ExitCode::DomainLaw,
                    vec![],
                ))
            })?;
            let heads = Self::projected_heads_from_anchor(anchor);
            Some(ProjectionCut::from_heads(id, heads))
        } else {
            None
        };
        self.projection
            .check_read_gates(requested.as_ref(), allow_older)
            .map_err(|error| Box::new(self.filing_projection_error(session, verb, &error)))?;
        let ready = self.projection.cut();
        let selected = match requested {
            Some(cut) if ready.lagging_contexts_against(&cut).is_empty() => cut,
            // When behind, reaching here required explicit permission to serve the older cut.
            _ => ready.clone(),
        };
        let selected_seq = selected.context_heads.get(cell).copied().unwrap_or(0);
        if self.anchor_at(&selected.anchor_id)
            .is_none_or(|anchor| anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq) != selected_seq)
        {
            return Err(Box::new(self.filing_projection_error(
                session, verb, &filing_integrity(selected_seq, "selected cut has no matching retained anchor"),
            )));
        }
        Ok(selected)
    }

    /// Search tariff text at one retained cut. A match is served only while the
    /// stored source behind it still verifies.
    pub(crate) fn search_tariffs_at_cut(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        query: &str,
    ) -> Result<ProjectedAnswer<Vec<TariffTextRow>>, Box<ServiceReply>> {
        let verb = "tariff.search";
        let allow_older = optional_bool_arg(args, "allow_older_cut", false).map_err(|message| {
            Box::new(self.reply_refusal(verb, 201, "InvalidFilter", message, ExitCode::Usage, vec![]))
        })?;
        let cut = self.filing_read_cut(session, verb, args, allow_older)?;
        let refuse = |error: ProjectionError| {
            Box::new(self.filing_reply_at_cut(self.filing_projection_error(session, verb, &error), &cut))
        };
        let replay;
        let projection = if &cut == self.projection.cut() {
            &self.projection
        } else {
            replay = self.replay_filing_cut(cut.clone()).map_err(refuse)?;
            &replay
        };
        let answer = projection.search_tariffs(query, None, false).map_err(refuse)?;
        let mut verified = BTreeSet::new();
        for row in &answer.value {
            let root = Digest::from_bytes(row.source_cas_digest);
            if verified.insert(root) {
                Self::verified_filing_source(&self.cas, row.seq, root).map_err(refuse)?;
            }
        }
        Ok(answer)
    }

    pub(crate) fn replay_filing_cut(
        &self,
        cut: ProjectionCut,
    ) -> Result<ProjectionStore, ProjectionError> {
        let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE)?;
        self.replay_cut_into(ProjectionStore::open_segments(scale), cut)
    }

    /// Replay a cut through the backend this build serves from.
    pub(crate) fn replay_cut_on_served_backend(
        &self,
        cut: ProjectionCut,
    ) -> Result<ProjectionStore, ProjectionError> {
        let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE)?;
        self.replay_cut_into(ProjectionStore::open_profile_default(scale, 1)?, cut)
    }

    fn replay_cut_into(
        &self,
        mut projection: ProjectionStore,
        cut: ProjectionCut,
    ) -> Result<ProjectionStore, ProjectionError> {
        for ctx in crate::meas_ep::PROJECTED_CONTEXTS {
            let cap = cut
                .context_heads
                .get(ctx.as_str())
                .copied()
                .unwrap_or(0);
            for batch in self
                .ledger
                .batches_for(ctx)
                .iter()
                .take_while(|b| b.seq <= cap)
            {
                projection.apply_batch(&self.project_context_batch(batch)?)?;
            }
        }
        projection.seal_cut(cut)?;
        Ok(projection)
    }

    /// Read refusals describe the same checked cut as successful reads. Repair
    /// actions keep their own current authority witnesses.
    pub(crate) fn filing_reply_at_cut(&self, mut reply: ServiceReply, cut: &ProjectionCut) -> ServiceReply {
        if let Some(refusal) = reply.envelope.refusal().cloned() {
            let verb = reply.envelope.verb().to_owned();
            let actions = reply.envelope.next_actions().to_vec();
            reply.envelope = Envelope::from_outcome(
                verb, Some(cut.anchor_id.clone()), self.mode, Err(refusal),
            )
            .and_then(|envelope| envelope.with_actions(actions))
            .expect("existing filing refusal with a validated served anchor");
        }
        reply
    }

    pub(crate) fn filing_projection_error(
        &self,
        session: &VerifiedSession,
        verb: &str,
        error: &ProjectionError,
    ) -> ServiceReply {
        let (code, exit) = match error.refusal_code() {
            Some("FPLINE-REF-540") => (540, ExitCode::Degraded),
            Some("FPLINE-REF-541") => (541, ExitCode::Degraded),
            Some("FPLINE-REF-101") => (101, ExitCode::DomainLaw),
            _ => (542, ExitCode::Degraded),
        };
        self.reply_refusal_for(
            Some(session),
            Some("CELL-FIL"),
            verb,
            code,
            "ProjectionUnavailable",
            &error.to_string(),
            exit,
            vec![],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CallerSurface, ProcessRole, ServiceRequest, ServiceRoleCap};
    use fpline_core::{DeploymentId, Opid, WorldId};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn filing_get_fallback_uses_only_the_ready_cut_for_values_and_refusals() {
        let dir = std::env::temp_dir().join(format!(
            "fpline-filing-ready-cut-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
        ));
        let mut node = ServiceNode::open(
            ProcessRole::Daemon, &dir,
            WorldId::ShadowOperator {
                deployment: DeploymentId::new("readycut").unwrap(),
                opid: Opid::new(1).unwrap(),
            },
            [27; 32], None,
        ).unwrap();
        let credential = node.sessions_mut().issue(
            "reader",
            [ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite].into_iter().collect(),
            CallerSurface::InteractiveHuman, "fplined", 501,
        );
        let request = |verb: &str, args| ServiceRequest {
            credential: credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: verb.into(), args, idempotency_key: None,
        };
        let ingest = |amount: &str| request("filing.ingest", BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_revised")),
            ("amount_mantissa".into(), JsonValue::string(amount)),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]));
        let first = node.dispatch(ingest("12"));
        assert_eq!(first.exit, ExitCode::Ok, "{}", first.human);
        let ready_cut = node.projection.cut().clone();
        let ready_digest = node.anchor_at(&ready_cut.anchor_id).unwrap().digest().to_hex();
        let older_projection = node.replay_filing_cut(ready_cut.clone()).unwrap();
        let second = node.dispatch(ingest("35"));
        assert_eq!(second.exit, ExitCode::Ok, "{}", second.human);
        let requested_anchor = second.envelope.anchor().unwrap().to_owned();
        assert_ne!(ready_cut.anchor_id, requested_anchor);

        // Restore an actually replayed earlier projection while authority and
        // retained anchors stay ahead, as when a projector is catching up.
        node.projection = older_projection;
        let mut args = BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_revised")),
            ("as_of".into(), JsonValue::string(&requested_anchor)),
        ]);
        let behind = node.dispatch(request("filing.get", args.clone()));
        assert_eq!(behind.exit, ExitCode::Degraded);
        assert_eq!(behind.envelope.refusal().unwrap().code(), 540);

        args.insert("allow_older_cut".into(), JsonValue::Bool(true));
        let fallback = node.dispatch(request("filing.get", args.clone()));
        assert_eq!(fallback.exit, ExitCode::Ok, "{}", fallback.human);
        assert_eq!(fallback.envelope.anchor(), Some(ready_cut.anchor_id.as_str()));
        assert_eq!(fallback.envelope.data()["amount_mantissa"], JsonValue::string("12"));
        assert_eq!(fallback.envelope.data()["vintage"], JsonValue::unsigned(1));
        assert_eq!(fallback.envelope.data()["cut_anchor_digest"], JsonValue::string(ready_digest));

        // Even an explicitly named later revision cannot pierce that fallback.
        args.insert("vintage".into(), JsonValue::unsigned(2));
        let future = node.dispatch(request("filing.get", args));
        assert_eq!(future.exit, ExitCode::DomainLaw);
        assert_eq!(future.envelope.refusal().unwrap().code(), 208);
        assert_eq!(future.envelope.anchor(), Some(ready_cut.anchor_id.as_str()));

        let query = node.dispatch(request("filing.query", BTreeMap::from([
            ("as_of".into(), JsonValue::string(requested_anchor)),
            ("allow_older_cut".into(), JsonValue::Bool(true)),
            ("aggregate".into(), JsonValue::Bool(true)),
        ])));
        assert_eq!(query.exit, ExitCode::Ok, "{}", query.human);
        assert_eq!(query.envelope.anchor(), Some(ready_cut.anchor_id.as_str()));
        assert_eq!(query.envelope.data()["aggregate"].get("sum_mantissa").unwrap().as_str(), Some("12000000"));
    }
}
