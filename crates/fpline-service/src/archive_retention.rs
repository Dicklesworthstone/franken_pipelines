//! Q-DATA-05 consumes the same checked pages as KA-DATA-10. No caller
//! can provide an observed day, a receipt or an approval on this read.
use super::{
    ExitCode, J, Map, ServiceNode, ServiceReply, ServiceRoleCap, VerifiedSession, json, obj,
};
use fpline_harvest::archive::{Availability, History, Probe, Window};
use fpline_harvest::archive_monitor::valid_decision_ref;
use std::sync::atomic::{AtomicBool, Ordering};

const VERB: &str = "survey.source.show";

pub(super) struct Retained {
    at: i64,
    revoked_at: Option<i64>,
    revocation_seen: AtomicBool,
    authorized: bool,
    challenged: bool,
    fields: Map,
}

fn span(w: Window) -> J {
    obj([
        ("first", J::string(w.first.to_string())),
        ("last", J::string(w.last.to_string())),
    ])
}

impl Retained {
    pub(super) fn from_probe(h: &History, p: &Probe) -> Self {
        // The replay's sampled holes exclude unprobed days. Include every
        // unsupported interval here, even those between two successes.
        let mut verified = Vec::new();
        let mut gaps = Vec::new();
        for interval in &p.intervals {
            let reason = match interval.state {
                Availability::Served => {
                    verified.push(span(interval.window));
                    continue;
                }
                Availability::Empty => "empty_reply",
                Availability::Incomplete => "incomplete",
                Availability::Unknown => "unknown",
            };
            gaps.push(obj([
                ("span", span(interval.window)),
                ("reason", J::string(reason)),
            ]));
        }
        let state = if p.requests == 0 {
            "no_probes"
        } else if verified.is_empty() {
            "unknown"
        } else if gaps.is_empty()
            && p.gaps.is_empty()
            && p.range_mismatches == 0
            && p.unsupported == 0
        {
            "verified"
        } else {
            "partial"
        };
        let latest = p.last_success_at;
        let observed = p
            .first
            .zip(p.last)
            .map_or(J::Null, |(first, last)| span(Window { first, last }));
        Self {
            at: h.at,
            revoked_at: h.revoked_at,
            revocation_seen: AtomicBool::new(false),
            authorized: valid_decision_ref(&h.odr)
                && h.valid_from <= h.at
                && p.denied_requests == 0
                && p.denied_admissions == 0,
            challenged: h
                .captures
                .iter()
                .any(|c| matches!(c.status, 401 | 403 | 407)),
            fields: Map::from([
                ("view".into(), J::string("evidence")),
                ("state".into(), J::string(state)),
                ("basis".into(), J::string("offline_replay")),
                ("requested_span".into(), span(h.scope)),
                ("observed_span".into(), observed),
                ("verified_intervals".into(), J::Array(verified)),
                ("gaps".into(), J::Array(gaps)),
                (
                    "last_success_unix_secs".into(),
                    latest.map_or(J::Null, |v| J::Number(v.to_string())),
                ),
                ("evaluated_at_unix_secs".into(), J::Number(h.at.to_string())),
                ("recorded_requests".into(), J::unsigned(p.requests)),
                ("pagination_gaps".into(), J::unsigned(p.gaps.len() as u64)),
                ("range_mismatches".into(), J::unsigned(p.range_mismatches)),
                ("unsupported_replies".into(), J::unsigned(p.unsupported)),
                ("checkpoint".into(), J::string(p.checkpoint.to_hex())),
            ]),
        }
    }
}

impl ServiceNode {
    pub(crate) fn read_archive_retention(
        &self,
        session: &VerifiedSession,
        args: &Map,
    ) -> ServiceReply {
        let usage = || {
            self.reply_refusal(
                VERB, 201, "InvalidArg",
                "Select a registered EBB pipeline and archive dataset. The view is summary or evidence.",
                ExitCode::Usage, vec![],
            )
        };
        let stale = || {
            self.reply_refusal(
                VERB,
                561,
                "StaleAnchor",
                "Use a retained cut matching the installed archive and its observation time.",
                ExitCode::Conflict,
                vec![],
            )
        };
        let withheld = || {
            self.reply_refusal(
                VERB,
                340,
                "TermsUnresolved",
                "No authorized offline evidence for this selection. EBB collection is disabled.",
                ExitCode::Authorization,
                vec![],
            )
        };
        let unavailable = || {
            self.reply_refusal(
                VERB,
                542,
                "RetentionUnavailable",
                "Cannot encode a bounded retention answer.",
                ExitCode::Degraded,
                vec![],
            )
        };
        let (Some(source), Some(dataset)) = (
            args.get("source_key").and_then(J::as_str),
            args.get("dataset").and_then(J::as_str),
        ) else {
            return usage();
        };
        if args.keys().any(|k| {
            !matches!(
                k.as_str(),
                "source_key" | "dataset" | "as_of" | "retention_view"
            )
        }) {
            return usage();
        }
        let evidence = match args.get("retention_view") {
            None => false,
            Some(J::String(s)) if s == "summary" => false,
            Some(J::String(s)) if s == "evidence" => true,
            _ => return usage(),
        };
        if evidence
            && let Err(err) = self
                .sessions
                .require_role(session, ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err(VERB, &err);
        }
        let anchor = match args.get("as_of") {
            None => self.latest_anchor_id.as_deref(),
            Some(J::String(s)) => Some(s.as_str()),
            _ => return usage(),
        };
        let time = match anchor {
            Some(id) => {
                let Some(cut) = self.anchor_at(id) else {
                    return stale();
                };
                Some(cut.record_time.supported())
            }
            None => None,
        };
        let Ok(cat) = fpline_harvest::SourceCatalog::embedded() else {
            return unavailable();
        };
        if cat.source(source).is_none() {
            return self.reply_refusal(
                VERB,
                240,
                "NoSourceCard",
                "Unknown source key.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        if !crate::ebb_posture::has_archive_pair(source, dataset) {
            return usage();
        }
        let Ok(Some(bytes)) = fpline_harvest::plan_codec::encode_retention_summary_json(
            &cat,
            source,
            dataset,
            time.as_ref().map(|t| t.earliest().unix_seconds()),
        ) else {
            return unavailable();
        };
        let Ok(J::Object(mut report)) = json::parse(&bytes) else {
            return unavailable();
        };
        if evidence {
            let Some(saved) = self.archive_history.as_ref() else {
                return withheld();
            };
            if saved.world != session.world {
                return self.reply_refusal(
                    VERB,
                    305,
                    "WorldMismatch",
                    "Evidence belongs to a different world.",
                    ExitCode::Authorization,
                    vec![],
                );
            }
            if saved.data.get("source").and_then(J::as_str) != Some(source)
                || saved.data.get("dataset").and_then(J::as_str) != Some(dataset)
            {
                return withheld();
            }
            let Some(history) = saved.retention.as_ref() else {
                return withheld();
            };
            let Some(time) = time else { return stale() };
            if saved.data.get("anchor").and_then(J::as_str) != anchor
                || history.at > time.earliest().unix_seconds()
            {
                return stale();
            }
            if !history.authorized {
                return withheld();
            }
            // A historical cut freezes the observations, not permission to
            // disclose them. Bound both the selected cut and the read itself.
            if let Some(end) = history.revoked_at {
                let Some(latest) = self
                    .latest_anchor_id
                    .as_deref()
                    .and_then(|id| self.anchor_at(id))
                else {
                    return withheld();
                };
                let Ok(now) = self.observe_record_time() else {
                    return withheld();
                };
                let published = latest.record_time.supported();
                if now.supported().latest() < published.earliest() {
                    return withheld();
                }
                let upper = time
                    .latest()
                    .max(published.latest())
                    .max(now.supported().latest());
                // A later clock rollback cannot reopen this installed replay.
                if upper.unix_seconds() >= end {
                    history.revocation_seen.store(true, Ordering::Relaxed);
                }
                if history.revocation_seen.load(Ordering::Relaxed) {
                    return withheld();
                }
            }
            if history.challenged {
                return self.reply_refusal(
                    VERB,
                    342,
                    "AccessControlPresent",
                    "A recorded access challenge prevents verification.",
                    ExitCode::Authorization,
                    vec![],
                );
            }
            report.extend(history.fields.clone());
            for key in [
                "input_digest",
                "evaluation_digest",
                "terms_digest",
                "approval_receipt",
            ] {
                let Some(value) = saved.data.get(key) else {
                    return unavailable();
                };
                report.insert(key.into(), value.clone());
            }
        }
        let state = report.get("state").and_then(J::as_str).unwrap_or("unknown");
        let first = report
            .get("observed_span")
            .and_then(|s| s.get("first"))
            .and_then(J::as_str);
        let human = if let Some(day) = first {
            format!(
                "{source} {dataset} · {state} offline replay · first observed {day}. See verified intervals and gaps. Floor unknown."
            )
        } else if state == "historical_observation" {
            format!(
                "{source} {dataset} · observed on 2026-11-27 back to 2015-06-01. Continuous coverage and floor unknown."
            )
        } else {
            format!("{source} {dataset} · {state}. No verified first served day. Floor unknown.")
        };
        let data = Map::from([
            ("source_key".into(), J::string(source)),
            ("dataset".into(), J::string(dataset)),
            ("input_anchor".into(), anchor.map_or(J::Null, J::string)),
            ("retention".into(), J::Object(report)),
            (
                "process_transport_attempts".into(),
                J::unsigned(crate::harvester::process_transport_attempts()),
            ),
        ]);
        // Leave room for the outer question envelope, never truncate an interval.
        if !json::encode_object(&data).is_ok_and(|b| b.len() <= 768 * 1024) {
            return unavailable();
        }
        self.reply_ok(VERB, anchor.map(str::to_owned), data, human)
    }
}
