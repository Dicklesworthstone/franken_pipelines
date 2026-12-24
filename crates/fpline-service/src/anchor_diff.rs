//! Authorized log suffix pages. Positions stay server-side because even a MACed
//! plaintext sequence number would disclose records excluded by lane policy.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::{
    Digest,
    hash::{Hasher, keyed_hash},
};
use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, Disposition, Envelope,
    EnvelopeError, ExitCode, JsonValue, McpRoute, PageScope, PageTokenCodec, Refusal, json,
};
use fpline_ledger::{Anchor, ContextHead, ContextId, ServedAnchor, ServedContextHead};
use fpline_registry::canonical::{FILING_DIFF_KIND, valid_filing_subject};
use fpline_registry::{Idempotency, VerbClass, VerbEffect, VerbRow};

use super::{ModeToRegistry, ServiceNode, ServiceReply, anchor_number};
use crate::session::{CallerSurface, ServiceRoleCap, VerifiedSession};

const MAX_ROWS: u64 = 100;
const MAX_ROWS_BYTES: usize = 512 * 1024;
const MAX_COUNTS_BYTES: usize = 64 * 1024;
const MAX_FILTER_BYTES: usize = 4096;
const EPOCH_FIELDS: [&str; 3] = ["registry_epoch", "schema_epoch", "policy_epoch"];

#[derive(Clone, Debug)]
enum Position {
    Log { context: u8, seq: u64, delta: usize },
    Epoch { field: usize },
}

const FIRST_DELTA: Position = Position::Log { context: 1, seq: 0, delta: 0 };
type Admissions = BTreeMap<String, (u64, BTreeMap<String, JsonValue>)>;

#[derive(Clone, Debug)]
pub(super) struct Continuation {
    from_digest: Digest,
    to_digest: Digest,
    filing_access: Option<Digest>,
    previous: u64,
    position: Position,
    counts: BTreeMap<String, u64>,
    seen: u64,
}

struct Selection<'a> {
    from: &'a str,
    to: Option<&'a str>,
    subject: Option<&'a str>,
    kind: Option<&'a str>,
    cursor: Option<&'a str>,
    limit: u64,
}

impl<'a> Selection<'a> {
    fn parse(args: &'a BTreeMap<String, JsonValue>) -> Result<Self, &'static str> {
        if args.keys().any(|key| {
            !matches!(key.as_str(), "from" | "to" | "subject" | "kind" | "cursor" | "limit")
        }) {
            return Err("Unknown anchor diff argument.");
        }
        let text = |key: &str, max: usize| match args.get(key) {
            None | Some(JsonValue::Null) => Ok(None),
            Some(JsonValue::String(value))
                if !value.is_empty()
                    && value.len() <= max
                    && !value.chars().any(char::is_control) =>
            {
                Ok(Some(value.as_str()))
            }
            _ => Err("Anchor diff arguments must be nonempty bounded strings without control characters."),
        };
        let from = text("from", 64)?.ok_or("anchor diff requires --from <anc_...>.")?;
        if anchor_number(from).is_none() {
            return Err("--from must name a canonical retained anchor.");
        }
        let to = text("to", 64)?;
        if to.is_some_and(|id| id != "latest" && anchor_number(id).is_none()) {
            return Err("--to must name a canonical retained anchor or latest.");
        }
        let limit = match args.get("limit") {
            None | Some(JsonValue::Null) => MAX_ROWS,
            Some(JsonValue::Number(value)) => match value.parse::<u64>() {
                Ok(n @ 1..=MAX_ROWS) => n,
                _ => return Err("anchor diff --limit must be an integer between 1 and 100."),
            },
            Some(_) => return Err("anchor diff --limit must be an integer between 1 and 100."),
        };
        let subject = text("subject", MAX_FILTER_BYTES)?;
        let kind = text("kind", MAX_FILTER_BYTES)?;
        if kind == Some(FILING_DIFF_KIND) {
            if !cfg!(feature = "m0") {
                return Err("Filing changes require the M0 service.");
            }
            if !subject.is_some_and(valid_filing_subject) {
                return Err("Filing changes require --subject with a source key or FERC CID.");
            }
        }
        Ok(Self {
            from,
            to,
            subject,
            kind,
            cursor: text("cursor", 16 * 1024)?,
            limit,
        })
    }

    fn matches(&self, subject: &str, kind: &str) -> bool {
        if self.kind == Some(FILING_DIFF_KIND) {
            // The selected subject belongs to the recovered filing, while
            // the ledger subject is the immutable filing fact ID.
            return kind == "filing.admitted";
        }
        self.subject.is_none_or(|value| value == subject)
            && self.kind.is_none_or(|value| value == kind)
    }

    fn fingerprint(&self, session: &VerifiedSession) -> Digest {
        let mut hash = Hasher::new();
        hash.update(b"fpline.service.anchor.diff.publication-context-sequence-delta-epochs/2\0");
        // Token scope separately binds principal, policy epoch and target. The
        // exact role set prevents same-principal privilege downgrade reuse.
        for field in [
            session.world.to_string(),
            format!("{:?}", session.roles),
            self.from.into(),
            self.subject.unwrap_or("").into(),
            self.kind.unwrap_or("").into(),
        ] {
            hash.update(&(field.len() as u64).to_le_bytes());
            hash.update(field.as_bytes());
        }
        hash.finalize()
    }
}

impl ServiceNode {
    pub(crate) fn handle_anchor_diff(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if !session.roles.contains(&ServiceRoleCap::PublicRead) {
            if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
                return self.reply_auth_err("anchor.diff", &error);
            }
        }
        let selection = match Selection::parse(args) {
            Ok(selection) => selection,
            Err(why) => {
                return self.diff_refusal(session, 201, "InvalidArgument", why, ExitCode::Usage);
            }
        };
        if selection.kind == Some(FILING_DIFF_KIND)
            && let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err("anchor.diff", &error);
        }
        // The current gate also applies to old endpoints and existing cursors.
        if self.measured_k_failure("GATE-DIFF-01") {
            return self.reply_refusal(
                "anchor.diff", 614, "ReplayMismatch",
                "GATE-DIFF-01 failed. A matching measured pass is required before serving diffs.",
                ExitCode::Authorization, vec![],
            );
        }
        let fingerprint = selection.fingerprint(session);
        let codec = PageTokenCodec::new(self.lane_secret);
        let authenticated = match selection.cursor {
            None => None,
            Some(token) => match codec.resume_at_pinned_cut(
                token,
                &session.principal_id,
                session.policy_epoch,
                fingerprint,
            ) {
                Ok(cursor) => Some(cursor),
                Err(_) => return self.invalid_diff_cursor(session),
            },
        };
        let to_id = match &authenticated {
            Some(cursor) => {
                if selection.to.is_some_and(|id| id != "latest" && id != cursor.scope().anchor()) {
                    return self.invalid_diff_cursor(session);
                }
                cursor.scope().anchor().to_owned()
            }
            None => selection
                .to
                .filter(|id| *id != "latest")
                .or(self.latest_anchor_id.as_deref())
                .unwrap_or("")
                .to_owned(),
        };
        // anchor_at verifies every named context head against the retained
        // authority batches, including its digest. Archive membership alone
        // does not make a cut usable after an immutable ledger repair.
        let Some(from) = self.anchor_at(selection.from).cloned() else {
            return self.stale_diff_cut(session);
        };
        let Some(to) = self.anchor_at(&to_id).cloned() else {
            return self.stale_diff_cut(session);
        };
        if !ordered_cuts(&from, &to) {
            return self.stale_diff_cut(session);
        }
        let (Some(start), Some(target)) = (anchor_number(&from.anchor_id), anchor_number(&to_id)) else {
            return self.stale_diff_cut(session);
        };
        let (filing_access, admissions) = self.diff_filings(session, &from, &to, &selection);
        let mut state = if let Some(cursor) = &authenticated {
            let Some(page) = self.diff_pages.pages.get(cursor.sort_key()) else {
                return self.invalid_diff_cursor(session);
            };
            if page.from_digest != from.digest() || page.to_digest != to.digest()
                || page.filing_access != filing_access
            {
                return self.invalid_diff_cursor(session);
            }
            page.clone()
        } else {
            Continuation {
                from_digest: from.digest(),
                to_digest: to.digest(),
                filing_access,
                previous: start,
                position: FIRST_DELTA,
                counts: BTreeMap::new(),
                seen: 0,
            }
        };
        let lane = if session.roles.contains(&ServiceRoleCap::OperatorRead) {
            "operator"
        } else {
            "public"
        };
        let mut rows = Vec::new();
        let mut bytes = 2_usize;
        let mut batch_digests = BTreeMap::new();
        // Iterate publication intervals, so polling a->b and b->c produces the
        // same ordered stream as polling a->c, including epoch transitions.
        let Some(mut lower) = self.anchor_at(&format!("anc_{:016}", state.previous)) else {
            return self.stale_diff_cut(session);
        };
        let mut upper = self.next_diff_anchor(state.previous, target);
        // One authorized lookahead determines completion. Hidden-only suffixes
        // cannot manufacture empty incomplete pages or consume a visible limit.
        // Without a lane index this may scan hidden records; no scan-time SLO is
        // established by the row and encoded-response bounds.
        let complete = loop {
            let Some((number, next_cut)) = upper else {
                // Do not report completion if the retained archive has a gap
                // before the requested endpoint.
                if state.previous < target { return self.stale_diff_cut(session); }
                break true;
            };
            if !ordered_cuts(lower, next_cut) { return self.stale_diff_cut(session); }
            let Some((row, next)) = self.next_diff_row(
                session, lower, next_cut, &selection, lane, &state.position, &mut batch_digests, &admissions,
            ) else {
                state.previous = number;
                state.position = FIRST_DELTA;
                lower = next_cut;
                upper = self.next_diff_anchor(number, target);
                continue;
            };
            if rows.len() == selection.limit as usize {
                break false;
            }
            let size = json::encode(&row).map_or(usize::MAX, |value| value.len());
            let next_bytes = bytes.saturating_add(size).saturating_add(usize::from(!rows.is_empty()));
            if next_bytes > MAX_ROWS_BYTES {
                if rows.is_empty() {
                    return self.diff_refusal(
                        session, 201, "DiffRowTooLarge",
                        "One visible change exceeds the diff page byte limit. Narrow the selection or inspect its authorized source record.",
                        ExitCode::DomainLaw,
                    );
                }
                break false;
            }
            let kind = row.get("kind").and_then(JsonValue::as_str).expect("typed diff row");
            let count = state.counts.entry(kind.to_owned()).or_default();
            let Some(incremented) = count.checked_add(1) else {
                return self.diff_summary_limit(session);
            };
            *count = incremented;
            if json::encode(&counts_json(&state.counts))
                .map_or(true, |value| value.len() > MAX_COUNTS_BYTES)
            {
                return self.diff_summary_limit(session);
            }
            let Some(seen) = state.seen.checked_add(1) else {
                return self.diff_summary_limit(session);
            };
            state.seen = seen;
            state.position = next;
            rows.push(row);
            bytes = next_bytes;
        };
        let next_cursor = if complete {
            None
        } else {
            let scope = match PageScope::new(
                &to_id, &session.principal_id, session.policy_epoch, fingerprint,
            ) {
                Ok(scope) => scope,
                Err(_) => return self.invalid_diff_cursor(session),
            };
            // Only this opaque keyed handle is present in the token, never a
            // global ordinal, context sequence, batch ID or hidden count.
            let handle = keyed_hash(
                &self.lane_secret,
                format!("fpline.anchor.diff.cursor/1\0{scope:?}\0{state:?}").as_bytes(),
            ).to_hex();
            let token = match codec.issue(&scope, &handle) {
                Ok(token) => token,
                Err(_) => return self.invalid_diff_cursor(session),
            };
            self.diff_pages.retain(handle, state.clone());
            Some(token)
        };
        let actions = if let Some(token) = &next_cursor {
            let mut next_args = BTreeMap::from([
                ("from".into(), JsonValue::string(selection.from)),
                ("to".into(), JsonValue::string(&to_id)),
                ("limit".into(), JsonValue::unsigned(selection.limit)),
                ("cursor".into(), JsonValue::string(token)),
            ]);
            if let Some(subject) = selection.subject {
                next_args.insert("subject".into(), JsonValue::string(subject));
            }
            if let Some(kind) = selection.kind {
                next_args.insert("kind".into(), JsonValue::string(kind));
            }
            match self.diff_action(
                session, "anchor.diff", next_args, Some(to_id.clone()),
                "Continue the authorized suffix at these exact two cuts.",
            ) {
                Ok(action) => vec![action],
                Err(_) => {
                    return self.diff_refusal(
                        session, 542, "DiffContinuationFailed",
                        "The typed continuation could not be constructed. Restart the diff.",
                        ExitCode::Degraded,
                    );
                }
            }
        } else {
            Vec::new()
        };
        let count = rows.len();
        let data = BTreeMap::from([
            ("from_anchor".into(), JsonValue::string(selection.from)),
            ("to_anchor".into(), JsonValue::string(&to_id)),
            ("from_cut".into(), self.diff_served_cut(&from, lane)),
            ("to_cut".into(), self.diff_served_cut(&to, lane)),
            ("delta_count".into(), JsonValue::unsigned(count as u64)),
            ("seen_delta_count".into(), JsonValue::unsigned(state.seen)),
            ("counts".into(), counts_json(&state.counts)),
            ("entries".into(), JsonValue::Array(rows)),
            ("complete".into(), JsonValue::Bool(complete)),
            ("next_cursor".into(), next_cursor.map_or(JsonValue::Null, JsonValue::string)),
        ]);
        let mut reply = self.reply_ok(
            "anchor.diff", Some(to_id.clone()), data,
            format!(
                "anchor diff {} -> {to_id}: {count} visible change(s) on this page; complete={complete}",
                selection.from,
            ),
        );
        let Ok(envelope) = reply.envelope.with_actions(actions) else {
            return self.diff_refusal(
                session, 542, "DiffEnvelopeFailed",
                "The bounded diff response could not be encoded.", ExitCode::Degraded,
            );
        };
        // Reserve transport-wrapper space, including the count dictionary,
        // scoped cuts, and the complete typed continuation action.
        if envelope.encode_line().map_or(true, |bytes| bytes.len() > 900 * 1024) {
            return self.diff_summary_limit(session);
        }
        reply.envelope = envelope;
        reply
    }

    fn diff_filings(
        &self,
        session: &VerifiedSession,
        from: &Anchor,
        to: &Anchor,
        selection: &Selection<'_>,
    ) -> (Option<Digest>, Admissions) {
        #[cfg(feature = "m0")]
        {
            let head = |cut: &Anchor| cut.contexts.get(&ContextId::CellFil).map_or(0, |h| h.seq);
            if session.roles.contains(&ServiceRoleCap::OperatorRead)
                && head(to) > head(from)
                && selection.kind.is_none_or(|kind| matches!(kind, "filing.admitted" | FILING_DIFF_KIND))
                && let Some((pin, rows)) = crate::filing_store::diff_admissions(
                    self, session, to, head(from), selection.subject.filter(|_| selection.kind == Some(FILING_DIFF_KIND)),
                )
            {
                return (Some(pin), rows);
            }
        }
        #[cfg(not(feature = "m0"))]
        let _ = (session, from, to, selection);
        (None, Admissions::new())
    }

    #[allow(clippy::too_many_arguments)]
    fn next_diff_row(
        &self,
        session: &VerifiedSession,
        from: &Anchor,
        to: &Anchor,
        selection: &Selection<'_>,
        lane: &str,
        position: &Position,
        batch_digests: &mut BTreeMap<(ContextId, u64), Digest>,
        admissions: &Admissions,
    ) -> Option<(JsonValue, Position)> {
        if let Position::Log { context: start_context, seq, delta } = position {
            for context in ContextId::ALL_KNOWN {
                let code = context.code();
                if code < *start_context { continue; }
                let lower = from.contexts.get(&context).copied().unwrap_or(ContextHead::GENESIS).seq;
                let upper = to.contexts.get(&context).copied().unwrap_or(ContextHead::GENESIS).seq;
                if lower >= upper {
                    continue;
                }
                let start = lower.saturating_add(1)
                    .max(if code == *start_context { *seq } else { 0 });
                let batches = self.ledger.batches_for(context);
                for batch in &batches[batches.partition_point(|batch| batch.seq < start)..] {
                    if batch.seq > upper {
                        break;
                    }
                    let skip = if code == *start_context && batch.seq == *seq { *delta } else { 0 };
                    for (ordinal, record) in batch.deltas.iter().enumerate().skip(skip) {
                        // Legal content identities and admission existence need
                        // the typed source/compartment projection. An operator
                        // lane grant cannot disclose them through a generic
                        // suffix view, including a caller's exact-ID filter.
                        // Companion idempotency records are internal index rows.
                        if matches!(
                            record.kind.as_str(),
                            "legal.admitted" | "legal.admitted.fact-archive" | "filing.idempotency"
                        ) {
                            continue;
                        }
                        if !visible_lane(context, &record.lane, lane)
                            || !selection.matches(&record.subject, &record.kind)
                        {
                            continue;
                        }
                        // One admission per authorized fact. Archive companions
                        // and batch manifests are storage details, never deltas.
                        let filing_fields = if record.kind.starts_with("filing.admitted") {
                            if context != ContextId::CellFil || record.kind != "filing.admitted" {
                                continue;
                            }
                            let Some((seq, fields)) = admissions.get(&record.subject) else { continue };
                            if *seq != batch.seq { continue; }
                            Some(fields)
                        } else {
                            None
                        };
                        // A lane match alone cannot disclose a recorded screen or
                        // packet. Apply the same current source and artifact
                        // permissions as a direct read before counting its ID.
                        if context == ContextId::CellScr {
                            match record.kind.as_str() {
                                "screen.ratebase" if self.visible_screen_delta(session, batch, record).is_none() => continue,
                                #[cfg(feature = "m0")]
                                "packet.ratebase" if self.visible_packet_delta(session, batch, record).is_none() => continue,
                                #[cfg(not(feature = "m0"))]
                                "packet.ratebase" => continue,
                                _ => {}
                            }
                        }
                        // Bind all retained batch fields, including metadata,
                        // refs and record time. A repaired replacement at the
                        // same sequence must not inherit a retired row's ID.
                        // Each encountered visible batch is encoded once per
                        // page, even when it contains many returned deltas.
                        let digest = batch_digests.entry((context, batch.seq))
                            .or_insert_with(|| batch.digest());
                        let mut hash = Hasher::new_keyed(&self.lane_secret);
                        hash.update(b"fpline.anchor.diff.record/1\0");
                        hash.update(self.sessions.active_world().to_string().as_bytes());
                        hash.update(&[0, code]);
                        hash.update(digest.as_bytes());
                        hash.update(&(ordinal as u64).to_le_bytes());
                        // A batch ID can itself contain the global sequence.
                        let mut row = BTreeMap::from([
                            ("record_type".into(), JsonValue::string("delta")),
                            ("record_ref".into(), JsonValue::string(hash.finalize().to_hex())),
                            ("context".into(), JsonValue::string(context.as_str())),
                            ("subject".into(), JsonValue::string(&record.subject)),
                            ("kind".into(), JsonValue::string(&record.kind)),
                        ]);
                        if let Some(fields) = filing_fields {
                            row.extend(fields.clone());
                        }
                        return Some((
                            JsonValue::Object(row),
                            Position::Log { context: code, seq: batch.seq, delta: ordinal + 1 },
                        ));
                    }
                }
            }
        }
        let field = match position {
            Position::Log { .. } => 0,
            Position::Epoch { field } => *field,
        };
        let old_epochs = [from.registry_epoch, from.schema_epoch, from.policy_epoch];
        let new_epochs = [to.registry_epoch, to.schema_epoch, to.policy_epoch];
        let transitions = EPOCH_FIELDS.into_iter().zip(old_epochs).zip(new_epochs);
        for (index, ((name, old), new)) in transitions.enumerate().skip(field) {
            if old == new || !selection.matches(name, "epoch") {
                continue;
            }
            let record_ref = keyed_hash(
                &self.lane_secret,
                format!("fpline.anchor.diff.epoch/1\0{}\0{name}", to.digest())
                    .as_bytes(),
            ).to_hex();
            return Some((
                JsonValue::Object(BTreeMap::from([
                    ("record_type".into(), JsonValue::string("epoch")),
                    ("record_ref".into(), JsonValue::string(record_ref)),
                    ("subject".into(), JsonValue::string(name)),
                    ("kind".into(), JsonValue::string("epoch")),
                    ("old_epoch".into(), JsonValue::unsigned(old)),
                    ("new_epoch".into(), JsonValue::unsigned(new)),
                ])),
                Position::Epoch { field: index + 1 },
            ));
        }
        None
    }

    /// Numeric archive order also works when the counter exceeds its minimum
    /// sixteen-digit width; no complete archive copy is needed for paging.
    fn next_diff_anchor(&self, after: u64, target: u64) -> Option<(u64, &Anchor)> {
        let first = after.checked_add(1)?;
        for digits in 16..=20 {
            let low = first.max(if digits == 16 { 0 } else { 10_u64.pow(digits - 1) });
            let high = target.min(if digits == 20 { u64::MAX } else { 10_u64.pow(digits) - 1 });
            if low <= high {
                for (id, _) in self.anchors.range(format!("anc_{low:016}")..=format!("anc_{high:016}")) {
                    // A reviewed repair may retire an intermediate publication.
                    if let Some(retained) = self.anchor_at(id) {
                        return Some((anchor_number(id)?, retained));
                    }
                }
            }
        }
        None
    }

    fn diff_served_cut(&self, anchor: &Anchor, lane: &str) -> JsonValue {
        // Lane labels may coexist in any context. Until full-context read
        // authority is represented explicitly, every head remains opaque.
        // Keep the key set fixed too: first activity in an otherwise absent
        // context must only change an opaque value, never reveal its presence.
        let mut view_cut = anchor.clone();
        for context in ContextId::ALL_KNOWN {
            view_cut.contexts.entry(context).or_insert(ContextHead::GENESIS);
        }
        let served = ServedAnchor::from_anchor(
            &view_cut, lane, &BTreeSet::new(), &self.lane_secret,
        );
        let commitments = served.contexts.into_iter().filter_map(|(context, head)| match head {
            ServedContextHead::OpaqueCommitment(digest) => {
                Some((context.as_str().into(), JsonValue::string(digest.to_hex())))
            }
            ServedContextHead::Clear(_) => None,
        }).collect();
        JsonValue::Object(BTreeMap::from([
            ("anchor_id".into(), JsonValue::string(&anchor.anchor_id)),
            ("lane".into(), JsonValue::string(lane)),
            ("opaque_commitments".into(), JsonValue::Object(commitments)),
            ("registry_epoch".into(), JsonValue::unsigned(anchor.registry_epoch)),
            ("schema_epoch".into(), JsonValue::unsigned(anchor.schema_epoch)),
            ("policy_epoch".into(), JsonValue::unsigned(anchor.policy_epoch)),
        ]))
    }

    fn invalid_diff_cursor(&self, session: &VerifiedSession) -> ServiceReply {
        self.diff_refusal(
            session, 305, "WorldMismatch",
            "This continuation is unavailable for the requested cuts, filters or current permissions. Restart the diff; continuations expire after daemon restart or cache eviction.",
            ExitCode::Authorization,
        )
    }

    fn stale_diff_cut(&self, session: &VerifiedSession) -> ServiceReply {
        self.diff_refusal(
            session, 561, "StaleAnchor",
            "The diff requires retained anchors in forward publication and context-head order. Refresh the cuts before restarting.",
            ExitCode::Conflict,
        )
    }

    fn diff_summary_limit(&self, session: &VerifiedSession) -> ServiceReply {
        self.diff_refusal(
            session, 201, "DiffSummaryTooLarge",
            "The visible diff summary exceeds the bounded response size. Restart with a subject or kind filter.",
            ExitCode::DomainLaw,
        )
    }

    fn diff_refusal(
        &self,
        session: &VerifiedSession,
        code: u16,
        title: &str,
        why: &str,
        exit: ExitCode,
    ) -> ServiceReply {
        let read = if session.roles.contains(&ServiceRoleCap::PublicRead) {
            Some(("anchor.show", BTreeMap::new()))
        } else {
            self.latest_anchor_id.as_ref().map(|id| {
                ("anchor.diff", BTreeMap::from([
                    ("from".into(), JsonValue::string(id)),
                    ("to".into(), JsonValue::string(id)),
                ]))
            })
        };
        let action = read.and_then(|(verb, args)| {
            self.diff_action(
                session, verb, args, self.latest_anchor_id.clone(),
                "Inspect the current retained cut before restarting the diff.",
            ).ok()
        }).unwrap_or_else(|| {
            Action::wait(
                Disposition::AwaitOutcome, format!("FPLINE-REF-{code:03}"),
                "Refresh the authenticated session before requesting a new diff.",
            ).expect("static diff fallback action")
        });
        let actions = vec![action];
        let (title, why) = crate::refusals::worded(code, title, why, exit);
        let refusal = Refusal::new(code, &title, &why, vec![], actions.clone())
            .expect("static diff refusal");
        let envelope = Envelope::from_outcome(
            "anchor.diff", self.latest_anchor_id.clone(), self.mode, Err(refusal),
        ).and_then(|envelope| envelope.with_actions(actions)).expect("typed diff refusal");
        ServiceReply { envelope, exit, human: format!("FPLINE-REF-{code:03} {title}: {why}") }
    }

    fn diff_action(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: BTreeMap<String, JsonValue>,
        anchor: Option<String>,
        why: &str,
    ) -> Result<Action, EnvelopeError> {
        let row = VerbRow {
            id: verb.into(),
            class: VerbClass::Read,
            effect: VerbEffect::None,
            key_family: None,
            modes: vec![self.mode.into_registry_mode()],
            input_schema: format!("urn:fpline:{verb}:input:1"),
            output_schema: format!("urn:fpline:{verb}:output:1"),
            refusals: vec![],
            idempotency: Idempotency::None,
            examples: vec![],
            mcp_cluster: "ops".into(),
            tui_view: "anchor".into(),
            required_principal: None,
        };
        let bindings = ActionBindings {
            cursor: args.get("cursor").and_then(JsonValue::as_str).map(ToOwned::to_owned),
            ..ActionBindings::default()
        };
        let spec = ActionSpec {
            schema_version: 1,
            args,
            anchor,
            route: Some(McpRoute { cluster: "ops".into(), tool: verb.replace('.', "_") }),
            key: ActionKey::None,
            bindings,
            why: why.into(),
        };
        let context = ActionContext {
            world: self.sessions.active_world(),
            mode: self.mode,
            principal: &session.principal_id,
            interactive: session.surface == CallerSurface::InteractiveHuman,
            expected_schema_version: 1,
        };
        Action::from_registry(&row, spec, &context)
    }
}

fn ordered_cuts(from: &Anchor, to: &Anchor) -> bool {
    let (Some(left), Some(right)) = (anchor_number(&from.anchor_id), anchor_number(&to.anchor_id))
    else {
        return false;
    };
    if left > right || from.registry_epoch > to.registry_epoch
        || from.schema_epoch > to.schema_epoch || from.policy_epoch > to.policy_epoch
    {
        return false;
    }
    from.contexts.iter().all(|(context, head)| {
        let end = to.contexts.get(context).copied().unwrap_or(ContextHead::GENESIS);
        head.seq <= end.seq && (head.seq != end.seq || head.digest == end.digest)
    })
}

fn visible_lane(context: ContextId, record: &str, lane: &str) -> bool {
    record == lane || (lane != "public" && !context.is_lane_shared() && record == "public")
}

fn counts_json(counts: &BTreeMap<String, u64>) -> JsonValue {
    JsonValue::Object(counts.iter().map(|(kind, count)| {
        (kind.clone(), JsonValue::unsigned(*count))
    }).collect())
}

#[cfg(test)]
#[path = "anchor_diff_tests.rs"]
mod tests;
