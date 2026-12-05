//! Resolve an operational filing read to one retained, ready cut (BD-026).
use std::collections::BTreeMap;

use fpline_envelope::{ExitCode, JsonValue};
use fpline_ledger::{ContextId, LedgerBatch};
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, ProjectionBatch, ProjectionCut, ProjectionError, ProjectionEvent,
    ProjectionStore, RegisteredScale,
};

use crate::daemon::{ServiceNode, ServiceReply, decode_filing_delta, optional_opt_str_arg};
use crate::session::VerifiedSession;

pub(crate) fn project_filing_batch(
    batch: &LedgerBatch,
) -> Result<ProjectionBatch, ProjectionError> {
    let mut events = Vec::new();
    for delta in batch.deltas.iter().filter(|d| d.kind == "filing.fact") {
        let row = decode_filing_delta(batch.seq, delta).ok_or_else(|| {
            ProjectionError::CutIntegrityViolation {
                detail: format!(
                    "undecodable filing.fact delta at CELL-FIL seq {}",
                    batch.seq
                ),
            }
        })?;
        events.push(ProjectionEvent::UpsertFilingFact(row));
    }
    Ok(ProjectionBatch {
        context: ContextId::CellFil.as_str().to_owned(),
        seq: batch.seq,
        batch_digest: *batch.digest().as_bytes(),
        events,
    })
}

impl ServiceNode {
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
            let heads = anchor
                .contexts
                .get(&ContextId::CellFil)
                .filter(|head| head.seq != 0)
                .map(|head| (cell.to_owned(), head.seq))
                .into_iter()
                .collect();
            Some(ProjectionCut::from_heads(id, heads))
        } else {
            None
        };
        self.projection
            .check_read_gates(requested.as_ref(), allow_older)
            .map_err(|error| Box::new(self.filing_projection_error(session, verb, &error)))?;
        let ready = self.projection.cut();
        match requested {
            Some(cut) if ready.lagging_contexts_against(&cut).is_empty() => Ok(cut),
            // When behind, reaching here required explicit permission to serve the older cut.
            _ => Ok(ready.clone()),
        }
    }

    pub(crate) fn replay_filing_cut(
        &self,
        cut: ProjectionCut,
    ) -> Result<ProjectionStore, ProjectionError> {
        let mut projection =
            ProjectionStore::open_segments(RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE)?);
        let cap = cut
            .context_heads
            .get(ContextId::CellFil.as_str())
            .copied()
            .unwrap_or(0);
        for batch in self
            .ledger
            .batches_for(ContextId::CellFil)
            .iter()
            .take_while(|b| b.seq <= cap)
        {
            projection.apply_batch(&project_filing_batch(batch)?)?;
        }
        projection.seal_cut(cut)?;
        Ok(projection)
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
