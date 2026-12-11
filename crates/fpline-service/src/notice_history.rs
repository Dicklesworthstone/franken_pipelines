//! Complete fourteen-version KA-RB-02 multiplier replay at captured cuts.
//! A comparison is separate from the independently registered gate verdict.
use std::collections::BTreeMap;

use fpline_claim::SourceSha256;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};

use crate::{ServiceNode, ServiceReply, VerifiedSession};

mod manifest;
mod resolve;
mod wire;

const MAX_RESPONSE: usize = 768 * 1024;

struct Comparison {
    conforms: bool,
    data: BTreeMap<String, JsonValue>,
}

impl ServiceNode {
    pub(crate) fn run_notice_history_known_answer(&self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        let invalid = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
            201, "InvalidNoticeHistorySelection",
            "Select KA-RB-02 with stage historical, an optional captured roster SHA-256 and retained anchor. The installed roster fixes all fourteen notice versions and their replay cuts.",
            ExitCode::Usage, vec![]);
        let id = args.get("ka_id").or_else(|| args.get("id")).and_then(JsonValue::as_str);
        if id.map(str::trim) != Some("KA-RB-02")
            || args.get("stage").and_then(JsonValue::as_str) != Some("historical")
            || (args.contains_key("id") && args.contains_key("ka_id"))
            || args.keys().any(|key| !matches!(key.as_str(),
                "id" | "ka_id" | "stage" | "oracle" | "as_of" | "allow_older_cut")) { return invalid(); }
        let pin = match args.get("oracle") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::String(value)) => match SourceSha256::parse_hex(value) {
                Ok(pin) if pin.to_hex() == *value => Some(pin), _ => return invalid(),
            },
            _ => return invalid(),
        };
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false,
            Some(JsonValue::Bool(value)) => *value, _ => return invalid(),
        };
        let unavailable = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
            270, "IndependentReceiptRequired",
            "The complete captured historical roster and every required notice, monthly source and replay cut are unavailable under current disclosure policy.",
            ExitCode::DomainLaw, vec![]);
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return self.filing_reply_at_cut(unavailable(), &cut);
        };
        let result = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let config = self.filing_reads.as_ref()?;
            let mut candidates = config.notice_history_known_answers().iter()
                .filter(|input| input.scope == reader.scope);
            let input = candidates.next()?;
            if candidates.next().is_some()
                || pin.is_some_and(|expected| expected != input.manifest.raw.source_sha256) { return None; }
            resolve::resolve(self, input, config.notice_inputs(), anchor, registry, context)
        });
        let result = match result {
            Ok(Some(result)) => result,
            Ok(None) => return self.filing_reply_at_cut(unavailable(), &cut),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        if !json::encode_object(&result.data).is_ok_and(|bytes| bytes.len() <= MAX_RESPONSE) {
            return self.filing_reply_at_cut(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                270, "NoticeHistoryTooLarge", "The complete historical comparison exceeds its response size bound.",
                ExitCode::DomainLaw, vec![]), &cut);
        }
        if !result.conforms {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                270, "NoticeHistoryMismatch",
                "The complete historical replay contains a mismatch or incomplete reconstruction. Inspect every version's captured expectation and source-backed result.",
                ExitCode::DomainLaw, vec![]);
            let mut data = reply.envelope.data().clone(); data.extend(result.data);
            reply.envelope = Envelope::new(EnvelopeSpec {
                event: reply.envelope.event(), verb: verb.to_owned(), anchor: Some(cut.anchor_id.clone()),
                mode: reply.envelope.mode(), data, certificate: None, warnings: vec![],
                refusal: reply.envelope.refusal().cloned(), next_actions: reply.envelope.next_actions().to_vec(),
            }).expect("preserve bounded historical notice refusal");
            return reply;
        }
        self.reply_ok(verb, Some(cut.anchor_id), result.data,
            "All fourteen captured notice versions agree at their retained replay cuts. This screen-only comparison requires separate independent gate evidence for qualification.".into())
    }
}
