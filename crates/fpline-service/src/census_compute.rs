//! Read-only known-answer replay over the installed Page 520 source panel.
use std::collections::BTreeMap;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_claim::SourceSha256;

use crate::{ServiceNode, ServiceReply, VerifiedSession};

// Leave space for the envelope and refusal metadata when sizing variable-width evidence pages.
const MAX_RESPONSE: usize = 768 * 1024;
const DEFAULT_PAGE_ROWS: usize = 128;

impl ServiceNode {
    pub(crate) fn run_frozen_page520(&self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        let known_answer = verb == "ratebase.known_answer";
        let invalid = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 201, "InvalidCensusSelection",
            "Select a retained Page 520 panel. An optional known-answer lookup requires both a six-digit FERC CID (company_id) and a numeric report_year in 2021–2025.",
            ExitCode::Usage, vec![]);
        let id = args.get("ka_id").or_else(|| args.get("id")).and_then(JsonValue::as_str);
        if (known_answer && !matches!(id.map(str::trim), Some("KA-RB-04" | "KA-MEAS-02")))
            || (args.contains_key("ka_id") && args.contains_key("id")) || args.keys().any(|key| match key.as_str() {
            "as_of" | "allow_older_cut" | "limit" | "row_offset" | "oracle" => false,
            "ka_id" | "id" | "company_id" | "report_year" => !known_answer,
            "recipe" => known_answer,
            _ => true,
        }) { return invalid(); }
        // BD-096: a filer question selects an annual slice of the measured
        // evidence, never a subset on which to recompute the KA verdict.
        let filer = match (args.get("company_id"), args.get("report_year")) {
            (None, None) => None,
            (Some(JsonValue::String(cid)), Some(JsonValue::Number(year)))
                if cid.len() == 7 && cid.strip_prefix('C')
                    .is_some_and(|digits| digits.bytes().all(|byte| byte.is_ascii_digit())) => {
                let Some(year) = year.parse::<i32>().ok().filter(|y| (2021..=2025).contains(y))
                    else { return invalid(); };
                Some((cid.as_str(), year))
            }
            _ => return invalid(),
        };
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
        let integer = |name: &str, default| -> Option<usize> {
            match args.get(name) {
                None => Some(default),
                Some(JsonValue::Number(n)) => n.parse::<usize>().ok(),
                _ => None,
            }
        };
        let Some(offset) = integer("row_offset", 0) else { return invalid(); };
        let Some(mut limit) = integer("limit", DEFAULT_PAGE_ROWS).filter(|n| *n > 0) else { return invalid(); };
        if offset > 0 && (expected.is_none() || args.get("as_of").and_then(JsonValue::as_str).is_none()) {
            return invalid();
        }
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
        // A requested page size is an upper bound. Long evidence rows may reduce it.
        // The underlying calculation and all source authorization checks are complete.
        limit = limit.min(result.rows.len().saturating_add(comparison.missing.len()).max(1));
        let data = loop {
            let Some(page) = crate::census_wire::data(&result, &comparison, offset, limit, filer) else {
                return self.filing_reply_at_cut(invalid(), &cut);
            };
            if json::encode_object(&page).is_ok_and(|bytes| bytes.len() <= MAX_RESPONSE) { break page; }
            if limit == 1 {
                return self.filing_reply_at_cut(self.reply_refusal(verb, 201, "CensusViewTooLarge",
                    "A single census evidence row exceeds the response size bound.", ExitCode::DomainLaw, vec![]), &cut);
            }
            limit /= 2;
        };
        if filer.is_some() && data.get("selected_key_count") == Some(&JsonValue::unsigned(0)) {
            let reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270,
                "FilingIncomplete", "No retained Page 520 member matches this company and reporting year.",
                ExitCode::DomainLaw, vec![]);
            return self.filing_reply_at_cut(reply, &cut);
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
