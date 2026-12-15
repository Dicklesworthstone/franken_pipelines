//! Read-only RM26-6 workpaper comparisons over fixed owner-installed captures.

use std::collections::BTreeMap;

use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ratebase::comparison::Workpaper;

use crate::{ServiceNode, ServiceReply, VerifiedSession};

// Reserve space for the envelope and refusal metadata around the complete cohort.
const MAX_RESPONSE: usize = 768 * 1024;

/// An optional comparison must never displace the complete original cohort.
/// Restore its unavailable marker if only the five-source answer fits.
fn fit_response(data: &mut BTreeMap<String, JsonValue>, comparison: Option<JsonValue>, limit: usize) -> bool {
    let fits = |fields: &BTreeMap<String, JsonValue>| {
        json::encode_object(fields).is_ok_and(|bytes| bytes.len() <= limit)
    };
    if let Some(comparison) = comparison {
        let Some(marker) = data.get_mut("ppi_cell_vs_bls") else { return false; };
        let original = std::mem::replace(marker, comparison);
        if fits(data) { return true; }
        data.insert("ppi_cell_vs_bls".into(), original);
    }
    fits(data)
}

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
        let (mut result, comparison) = match run {
            Ok(Some(result)) => result,
            Ok(None) => return self.filing_reply_at_cut(unavailable(), &cut),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        if !fit_response(&mut result.data, comparison, MAX_RESPONSE) {
            return self.filing_reply_at_cut(self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), verb, 270, "WorkpaperViewTooLarge",
                "The complete workpaper comparison exceeds the response size bound.",
                ExitCode::DomainLaw, vec![],
            ), &cut);
        }
        if !result.conforms {
            let reply = self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), verb, 270, "WorkpaperComparisonMismatch",
                "The workpaper differs from the fixed independent comparison. Inspect the exact cohort, operands and numeric residuals.",
                ExitCode::DomainLaw, vec![],
            );
            return reply.with_comparison(cut.anchor_id, result.data);
        }
        self.reply_ok(verb, Some(cut.anchor_id), result.data,
            format!("RM26-6 {} extracted workpaper agrees with the fixed independent comparison; physical workbook verification and known-answer qualification remain separate.",
                match review { Workpaper::Nopr => "NOPR", Workpaper::Final => "final" }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_ppi_cannot_crowd_out_or_truncate_a_complete_workpaper() {
        let original = BTreeMap::from([
            ("ppi_cell_vs_bls".to_owned(), JsonValue::string("unavailable")),
            ("cohort".to_owned(), JsonValue::string("retained")),
        ]);
        let size = json::encode_object(&original).expect("original answer").len();
        let extra = JsonValue::string("diagnostic beyond the boundary");
        let mut data = original.clone();
        assert!(fit_response(&mut data, Some(extra.clone()), size));
        assert_eq!(data, original);
        assert!(!fit_response(&mut data, Some(extra.clone()), size - 1));
        assert_eq!(data, original);
        assert!(fit_response(&mut data, Some(extra.clone()), MAX_RESPONSE));
        assert_eq!(data.get("ppi_cell_vs_bls"), Some(&extra));
        assert_eq!(data.get("cohort"), original.get("cohort"));
    }
}
