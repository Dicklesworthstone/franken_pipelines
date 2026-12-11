//! Authenticated selected-year annual notice comparisons for KA-RB-02.

use std::collections::BTreeMap;

use fpline_claim::ScopeId;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};

use crate::{ServiceNode, ServiceReply, VerifiedSession};

const MAX_RESPONSE: usize = 768 * 1024;

impl ServiceNode {
    pub(crate) fn run_notice_known_answer(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        verb: &str,
    ) -> ServiceReply {
        let invalid = || self.reply_refusal_for(
            Some(session), Some("CELL-FIL"), verb, 201, "InvalidNoticeSelection",
            "Select KA-RB-02 and index_year in 2017..=2026, with an optional installed oracle ID and retained anchor. Notice amounts and source rights come from captured evidence.",
            ExitCode::Usage, vec![],
        );
        let id = args.get("ka_id").or_else(|| args.get("id")).and_then(JsonValue::as_str);
        if id.map(str::trim) != Some("KA-RB-02")
            || (args.contains_key("ka_id") && args.contains_key("id"))
            || args.keys().any(|key| !matches!(key.as_str(),
                "ka_id" | "id" | "index_year" | "oracle" | "as_of" | "allow_older_cut"))
        {
            return invalid();
        }
        let index_year = match args.get("index_year") {
            Some(JsonValue::Number(value)) => match value.parse::<i32>() {
                Ok(year) if (2017..=2026).contains(&year) => year,
                _ => return invalid(),
            },
            _ => return invalid(),
        };
        let oracle = match args.get("oracle") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::String(value)) => match ScopeId::parse(value) {
                Ok(id) => Some(id),
                Err(_) => return invalid(),
            },
            _ => return invalid(),
        };
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false,
            Some(JsonValue::Bool(value)) => *value,
            _ => return invalid(),
        };
        let unavailable = || self.reply_refusal_for(
            Some(session), Some("CELL-FIL"), verb, 270, "IndependentReceiptRequired",
            "The selected captured notices, BLS releases and legal authority are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![],
        );
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut,
            Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return self.filing_reply_at_cut(unavailable(), &cut);
        };
        let run = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let inputs = self.filing_reads.as_ref()?.notice_inputs().iter().filter(|input| {
                input.spec.scope == reader.scope && input.spec.index_year == index_year
                    && oracle.as_ref().is_none_or(|id| *id == input.spec.id)
            }).collect::<Vec<_>>();
            crate::notice_known_answer::resolve(self, &inputs, &reader.scope, anchor, registry, context, Some(index_year))
        });
        let result = match run {
            Ok(Some(result)) => result,
            Ok(None) => return self.filing_reply_at_cut(unavailable(), &cut),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        if !json::encode_object(&result.data).is_ok_and(|bytes| bytes.len() <= MAX_RESPONSE) {
            return self.filing_reply_at_cut(self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), verb, 270, "NoticeViewTooLarge",
                "The selected notice evidence exceeds the response size bound. Select one installed oracle ID.",
                ExitCode::DomainLaw, vec![],
            ), &cut);
        }
        if !result.conforms {
            let mut reply = self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), verb, 270, "NoticeComparisonMismatch",
                "At least one selected notice reconstruction is incomplete or differs from its published multiplier or fixed benchmark controls.",
                ExitCode::DomainLaw, vec![],
            );
            let mut data = reply.envelope.data().clone();
            data.extend(result.data);
            reply.envelope = Envelope::new(EnvelopeSpec {
                event: reply.envelope.event(), verb: verb.to_owned(), anchor: Some(cut.anchor_id.clone()),
                mode: reply.envelope.mode(), data, certificate: None, warnings: vec![],
                refusal: reply.envelope.refusal().cloned(), next_actions: reply.envelope.next_actions().to_vec(),
            }).expect("preserve bounded notice comparison refusal");
            return reply;
        }
        self.reply_ok(verb, Some(cut.anchor_id), result.data,
            format!("Selected {index_year} captured notice multipliers agree. Historical-panel and movement-stage qualification remain separate."))
    }
}
