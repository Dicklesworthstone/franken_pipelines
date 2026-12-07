//! Scope-bound, byte-bounded pages over a verified whole filing cut.
use std::collections::BTreeMap;

use fpline_core::{Digest, hash::Hasher};
use fpline_envelope::{ExitCode, JsonValue, PageScope, PageTokenCodec, json};
use fpline_projection::{FilingFactRow, ProjectionCut};

use crate::daemon::{ServiceNode, ServiceReply, hex_bytes, json_u64};
use crate::session::VerifiedSession;

pub(crate) struct FilingPage {
    pub cut: ProjectionCut,
    pub offset: u64,
    pub limit: u32,
    fingerprint: Digest,
}

impl ServiceNode {
    fn invalid_filing_cursor(&self) -> Box<ServiceReply> {
        Box::new(self.reply_refusal(
            "filing.query", 305, "WorldMismatch",
            "This continuation is unavailable for the requested cut, filters or principal. Restart the query.",
            ExitCode::Authorization, vec![],
        ))
    }

    pub(crate) fn resolve_filing_page(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        allow_older_cut: bool,
        want_aggregate: bool,
    ) -> Result<FilingPage, Box<ServiceReply>> {
        let limit = match args.get("limit") {
            None | Some(JsonValue::Null) => 100,
            Some(value) => match json_u64(value) {
                Some(n @ 1..=100) => n as u32,
                _ => {
                    return Err(Box::new(self.reply_refusal(
                        "filing.query",
                        201,
                        "InvalidLimit",
                        "filing query --limit must be an integer between 1 and 100.",
                        ExitCode::Usage,
                        vec![],
                    )));
                }
            },
        };
        // Bind the selection, aggregate semantics, verb and world. Page size
        // may change between requests without changing the immutable ordering.
        let filters: BTreeMap<_, _> = args
            .iter()
            .filter(|(key, value)| {
                !matches!(
                    key.as_str(),
                    "cursor" | "limit" | "as_of" | "allow_older_cut" | "aggregate"
                ) && **value != JsonValue::Null
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .chain([("aggregate".into(), JsonValue::Bool(want_aggregate))])
            .collect();
        let fingerprint = match json::encode_object(&filters) {
            Ok(bytes) => {
                let mut hash = Hasher::new();
                hash.update(b"fpline.service.filing.query.page/1\0");
                hash.update(session.world.to_string().as_bytes());
                hash.update(b"\0");
                hash.update(&bytes);
                hash.finalize()
            }
            Err(_) => {
                return Err(Box::new(self.reply_refusal(
                    "filing.query",
                    201,
                    "InvalidFilter",
                    "The query filters exceed the supported size.",
                    ExitCode::Usage,
                    vec![],
                )));
            }
        };
        let codec = PageTokenCodec::new(self.lane_secret);
        let cursor = match args.get("cursor") {
            None | Some(JsonValue::Null) => None,
            Some(value) => {
                let Some(token) = value.as_str() else {
                    return Err(self.invalid_filing_cursor());
                };
                let Ok(cursor) = codec.resume_at_pinned_cut(
                    token,
                    &session.principal_id,
                    session.policy_epoch,
                    fingerprint,
                ) else {
                    return Err(self.invalid_filing_cursor());
                };
                Some(cursor)
            }
        };
        let mut cut_args = BTreeMap::new();
        if let Some(value) = args.get("as_of") {
            cut_args.insert("as_of".into(), value.clone());
        }
        let mut offset = 0;
        if let Some(cursor) = &cursor {
            let pinned = cursor.scope().anchor();
            if cut_args
                .get("as_of")
                .is_some_and(|value| value != &JsonValue::Null && value.as_str() != Some(pinned))
            {
                return Err(self.invalid_filing_cursor());
            }
            let Some((rank, digest)) = cursor.sort_key().split_once('.') else {
                return Err(self.invalid_filing_cursor());
            };
            let Some(anchor) = self.anchor_at(pinned) else {
                return Err(self.invalid_filing_cursor());
            };
            if anchor.digest().to_hex() != digest {
                return Err(self.invalid_filing_cursor());
            }
            let Ok(rank) = rank.parse::<u64>() else {
                return Err(self.invalid_filing_cursor());
            };
            offset = rank;
            cut_args.insert("as_of".into(), JsonValue::string(pinned));
        }
        let cut = self.filing_read_cut(
            session,
            "filing.query",
            &cut_args,
            allow_older_cut && cursor.is_none(),
        )?;
        Ok(FilingPage {
            limit,
            offset,
            cut,
            fingerprint,
        })
    }

    pub(crate) fn filing_page_rows(
        &self,
        page: &FilingPage,
        session: &VerifiedSession,
        facts: &[FilingFactRow],
    ) -> Result<(Vec<JsonValue>, JsonValue), Box<ServiceReply>> {
        // Bound the encoded array as well as its row count. This leaves room
        // for the envelope, socket wrapper and authenticated continuation.
        const MAX_ROWS_BYTES: usize = 768 * 1024;
        let mut rows = Vec::new();
        let mut row_bytes = 2_usize; // opening and closing brackets
        for r in facts.iter().take(page.limit as usize) {
            let value = JsonValue::Object(BTreeMap::from([
                ("fact_id".into(), JsonValue::string(&r.fact_id)),
                ("company_id".into(), JsonValue::string(&r.company_id)),
                ("form_kind".into(), JsonValue::string(&r.form_kind)),
                (
                    "report_year".into(),
                    JsonValue::unsigned(u64::from(r.report_year)),
                ),
                ("schedule".into(), JsonValue::string(&r.schedule)),
                ("line_code".into(), JsonValue::string(&r.line_code)),
                ("account".into(), JsonValue::string(&r.account)),
                (
                    "amount_mantissa".into(),
                    JsonValue::string(r.amount_mantissa.to_string()),
                ),
                (
                    "amount_scale".into(),
                    JsonValue::unsigned(u64::from(r.amount_scale)),
                ),
                ("amount_unit".into(), JsonValue::string(&r.amount_unit)),
                ("cell_fil_seq".into(), JsonValue::unsigned(r.seq)),
                (
                    "source_cas_digest".into(),
                    JsonValue::string(hex_bytes(&r.source_cas_digest)),
                ),
            ]));
            let bytes = json::encode(&value).map_or(usize::MAX, |encoded| encoded.len());
            row_bytes = row_bytes
                .saturating_add(bytes)
                .saturating_add(usize::from(!rows.is_empty()));
            if row_bytes > MAX_ROWS_BYTES {
                if rows.is_empty() {
                    return Err(Box::new(self.filing_reply_at_cut(self.reply_refusal("filing.query", 201,
                        "FilingRowTooLarge", "One filing row exceeds the query page byte limit. Narrow the query or retrieve the fact by ID.",
                        ExitCode::DomainLaw, vec![]), &page.cut)));
                }
                break;
            }
            rows.push(value);
        }
        let returned = rows.len();
        let next_cursor = if returned < facts.len() {
            let anchor = self
                .anchor_at(&page.cut.anchor_id)
                .expect("verified filing read cut");
            let Ok(scope) = PageScope::new(
                &page.cut.anchor_id,
                &session.principal_id,
                session.policy_epoch,
                page.fingerprint,
            ) else {
                return Err(self.invalid_filing_cursor());
            };
            let Some(next) = page.offset.checked_add(returned as u64) else {
                return Err(self.invalid_filing_cursor());
            };
            let Ok(token) = PageTokenCodec::new(self.lane_secret)
                .issue(&scope, format!("{next}.{}", anchor.digest().to_hex()))
            else {
                return Err(self.invalid_filing_cursor());
            };
            JsonValue::string(token)
        } else {
            JsonValue::Null
        };
        Ok((rows, next_cursor))
    }
}
