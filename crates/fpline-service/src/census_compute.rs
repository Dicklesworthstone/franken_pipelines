//! Read-only known-answer replay over the installed Page 520 source panel.
use std::collections::BTreeMap;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_claim::SourceSha256;

use crate::{ServiceNode, ServiceReply, VerifiedSession};

// Keep the full denominator and all its witnesses together under the envelope limit.
const MAX_RESPONSE: usize = 768 * 1024;

impl ServiceNode {
    pub(crate) fn run_frozen_page520(&self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        let known_answer = verb == "ratebase.known_answer";
        let invalid = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 201, "InvalidCensusSelection",
            "Select the retained anchor and the installed Page 520 panel. Census operands are recovered from evidence.",
            ExitCode::Usage, vec![]);
        let id = args.get("ka_id").or_else(|| args.get("id")).and_then(JsonValue::as_str);
        if (known_answer && !matches!(id.map(str::trim), Some("KA-RB-04" | "KA-MEAS-02")))
            || (args.contains_key("ka_id") && args.contains_key("id")) || args.keys().any(|key| match key.as_str() {
            "as_of" | "allow_older_cut" => false,
            "ka_id" | "id" | "oracle" => !known_answer,
            "recipe" => known_answer,
            _ => true,
        }) { return invalid(); }
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false, Some(JsonValue::Bool(value)) => *value, _ => return invalid(),
        };
        let unavailable = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270,
            "IndependentReceiptRequired", "The frozen Page 520 inputs and independent comparison evidence are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![]);
        if self.filing_reads.as_ref().is_none_or(|config| config.census_panels.is_empty()) { return unavailable(); }
        let expected = match args.get("oracle") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::String(value)) => match SourceSha256::parse_hex(value) {
                Ok(pin) => Some(pin), Err(_) => return invalid(),
            },
            _ => return invalid(),
        };
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return unavailable(); };
        let run = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let input = self.filing_reads.as_ref()?.census_panels.iter().find(|input| input.scope == reader.scope)?;
            if expected.is_some_and(|pin| pin != input.sources[3].raw.source_sha256) { return None; }
            crate::census_resolve::resolve(self, input, anchor, registry, context)
        });
        let (result, comparison) = match run {
            Ok(Some(value)) => value, Ok(None) => return self.filing_reply_at_cut(unavailable(), &cut),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        let data = crate::census_wire::data(&result, &comparison);
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_RESPONSE) {
            return self.filing_reply_at_cut(self.reply_refusal(verb, 201, "CensusViewTooLarge",
                "The complete measured census exceeds the bounded response size.", ExitCode::DomainLaw, vec![]), &cut);
        }
        if known_answer && !comparison.agrees() {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270, "CensusComparisonMismatch",
                "The measured census differs from the frozen comparison. Inspect the exact tallies and changed membership.",
                ExitCode::DomainLaw, vec![]);
            let mut fields = reply.envelope.data().clone();
            fields.extend(data);
            reply.envelope = Envelope::new(EnvelopeSpec {
                event: reply.envelope.event(), verb: verb.to_owned(), anchor: Some(cut.anchor_id.clone()),
                mode: reply.envelope.mode(), data: fields, certificate: None, warnings: vec![],
                refusal: reply.envelope.refusal().cloned(), next_actions: reply.envelope.next_actions().to_vec(),
            }).expect("preserve bounded census comparison refusal");
            return reply;
        }
        self.reply_ok(verb, Some(cut.anchor_id), data, format!("Page 520 census measured {} retained filing rows; frozen comparison {}.",
            result.rows.len(), if comparison.agrees() { "agrees" } else { "differs" }))
    }
}
