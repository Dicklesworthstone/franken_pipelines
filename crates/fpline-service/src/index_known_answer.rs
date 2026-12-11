//! Captured annual KA-RB-02 comparisons over existing source-only declarations.
//! A declared cohort never claims the complete fourteen-version qualification.
use std::collections::BTreeMap;

use fpline_claim::SourceSha256;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};

use crate::{ServiceNode, ServiceReply, VerifiedSession};
use crate::daemon::json_u64;

mod oracle;
mod resolve;
mod wire;

const MAX_RESPONSE: usize = 768 * 1024;

struct Comparison {
    conforms: bool,
    data: BTreeMap<String, JsonValue>,
}

impl ServiceNode {
    pub(crate) fn run_index_known_answer(&self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        let invalid = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
            201, "InvalidIndexComparisonSelection",
            "Select KA-RB-02 with stage movements, an index_year, optional captured oracle SHA-256 and retained anchor. Expected values and declarations come from the installed annual cohort.",
            ExitCode::Usage, vec![]);
        let id = args.get("ka_id").or_else(|| args.get("id")).and_then(JsonValue::as_str);
        if id.map(str::trim) != Some("KA-RB-02")
            || args.get("stage").and_then(JsonValue::as_str) != Some("movements")
            || (args.contains_key("id") && args.contains_key("ka_id"))
            || args.keys().any(|key| !matches!(key.as_str(),
                "id" | "ka_id" | "stage" | "index_year" | "oracle" | "as_of" | "allow_older_cut")) { return invalid(); }
        let Some(year) = args.get("index_year").and_then(json_u64)
            .filter(|year| (1995..=2100).contains(year)) else { return invalid(); };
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
            "The complete fixed annual comparison and its declared notice, movement and PCT sources are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![]);
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return self.filing_reply_at_cut(unavailable(), &cut);
        };
        let run = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let config = self.filing_reads.as_ref()?;
            let mut candidates = config.index_known_answers().iter().filter(|input|
                input.scope == reader.scope && input.index_year == year as i32);
            let input = candidates.next()?;
            if candidates.next().is_some()
                || pin.is_some_and(|expected| expected != input.oracle.raw.source_sha256) { return None; }
            let mut ceilings: Vec<_> = config.ceiling_inputs().iter().filter(|declaration|
                declaration.spec.scope == reader.scope && declaration.spec.index_year == year as i32).collect();
            let mut pcts: Vec<_> = config.pct_inputs().iter().filter(|declaration|
                declaration.spec.scope == reader.scope && declaration.spec.index_year == year as i32).collect();
            ceilings.sort_by(|left, right| left.spec.id.cmp(&right.spec.id));
            pcts.sort_by(|left, right| left.spec.id.cmp(&right.spec.id));
            resolve::resolve(self, input, &ceilings, &pcts, anchor, registry, context)
        });
        let result = match run {
            Ok(Some(result)) => result,
            Ok(None) => return self.filing_reply_at_cut(unavailable(), &cut),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        if !json::encode_object(&result.data).is_ok_and(|bytes| bytes.len() <= MAX_RESPONSE) {
            return self.filing_reply_at_cut(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                270, "IndexComparisonTooLarge", "The complete annual comparison exceeds the response size bound.",
                ExitCode::DomainLaw, vec![]), &cut);
        }
        if !result.conforms {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                270, "IndexComparisonMismatch",
                "The source-resolved annual cohort differs from its captured comparison. Inspect the exact price roles, notice factors, ceiling bounds and signed PCT gaps.",
                ExitCode::DomainLaw, vec![]);
            let mut data = reply.envelope.data().clone(); data.extend(result.data);
            reply.envelope = Envelope::new(EnvelopeSpec {
                event: reply.envelope.event(), verb: verb.to_owned(), anchor: Some(cut.anchor_id.clone()),
                mode: reply.envelope.mode(), data, certificate: None, warnings: vec![],
                refusal: reply.envelope.refusal().cloned(), next_actions: reply.envelope.next_actions().to_vec(),
            }).expect("preserve bounded index comparison refusal");
            return reply;
        }
        self.reply_ok(verb, Some(cut.anchor_id), result.data,
            "The declared annual cohort agrees with its captured comparison; this screen-only result does not verify the full historical suite or qualify KA-RB-02.".into())
    }
}
