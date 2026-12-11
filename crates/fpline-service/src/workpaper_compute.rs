//! Read-only RM26-6 workpaper comparisons over fixed owner-installed captures.

use std::collections::BTreeMap;

use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_ratebase::comparison::Workpaper;

use crate::{ServiceNode, ServiceReply, VerifiedSession};

// Reserve space for the envelope and refusal metadata around the complete cohort.
const MAX_RESPONSE: usize = 768 * 1024;

impl ServiceNode {
    pub(crate) fn run_rm26_known_answer(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        verb: &str,
    ) -> ServiceReply {
        let invalid = || self.reply_refusal_for(
            Some(session), Some("CELL-FIL"), verb, 201, "InvalidWorkpaperSelection",
            "Select KA-RB-01 with oracle nopr or final and an optional retained anchor. Workpaper operands and pins come from the installed captures.",
            ExitCode::Usage, vec![],
        );
        let id = args.get("ka_id").or_else(|| args.get("id")).and_then(JsonValue::as_str);
        if id.map(str::trim) != Some("KA-RB-01")
            || (args.contains_key("ka_id") && args.contains_key("id"))
            || args.keys().any(|key| !matches!(key.as_str(),
                "ka_id" | "id" | "oracle" | "as_of" | "allow_older_cut"))
        {
            return invalid();
        }
        let review = match args.get("oracle").and_then(JsonValue::as_str) {
            Some("nopr") => Workpaper::Nopr,
            Some("final") => Workpaper::Final,
            _ => return invalid(),
        };
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false,
            Some(JsonValue::Bool(value)) => *value,
            _ => return invalid(),
        };
        let unavailable = || self.reply_refusal_for(
            Some(session), Some("CELL-FIL"), verb, 270, "IndependentReceiptRequired",
            "The fixed RM26-6 captures and independent comparison inputs are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![],
        );
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut,
            Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return self.filing_reply_at_cut(unavailable(), &cut);
        };
        let run = self.with_filing_read_context(session, verb, |_, reader, context, _, _| {
            let input = self.filing_reads.as_ref()?.workpaper_inputs().iter()
                .find(|input| input.scope == reader.scope && input.review == review)?;
            crate::workpaper_resolve::resolve(self, input, anchor, context)
        });
        let result = match run {
            Ok(Some(result)) => result,
            Ok(None) => return self.filing_reply_at_cut(unavailable(), &cut),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        if !json::encode_object(&result.data).is_ok_and(|bytes| bytes.len() <= MAX_RESPONSE) {
            return self.filing_reply_at_cut(self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), verb, 270, "WorkpaperViewTooLarge",
                "The complete workpaper comparison exceeds the response size bound.",
                ExitCode::DomainLaw, vec![],
            ), &cut);
        }
        if !result.conforms {
            let mut reply = self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), verb, 270, "WorkpaperComparisonMismatch",
                "The workpaper differs from the fixed independent comparison. Inspect the exact cohort, operands and numeric residuals.",
                ExitCode::DomainLaw, vec![],
            );
            let mut data = reply.envelope.data().clone();
            data.extend(result.data);
            reply.envelope = Envelope::new(EnvelopeSpec {
                event: reply.envelope.event(), verb: verb.to_owned(), anchor: Some(cut.anchor_id.clone()),
                mode: reply.envelope.mode(), data, certificate: None, warnings: vec![],
                refusal: reply.envelope.refusal().cloned(), next_actions: reply.envelope.next_actions().to_vec(),
            }).expect("preserve bounded workpaper comparison refusal");
            return reply;
        }
        self.reply_ok(verb, Some(cut.anchor_id), result.data,
            format!("RM26-6 {} extracted workpaper agrees with the fixed independent comparison; physical workbook verification and known-answer qualification remain separate.",
                match review { Workpaper::Nopr => "NOPR", Workpaper::Final => "final" }))
    }
}
