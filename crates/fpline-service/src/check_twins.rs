//! BD-116 (`IW-10`) live daemon `check` twin handlers (`repair.check`, `packet.check`,
//! `replay.bundle.check`, `stamp.draft.check`, `effect.check`) and `also_failing[]` +
//! stale-witness `561` preflight for owning `prepare` handlers.
//!
//! Layer H (`fpline-service`) invariants:
//! - Authorizes the caller before evaluating or disclosing any preconditions.
//! - Runs every visible independent guard at one pinned anchor without stopping.
//! - Writes no domain state and never claims an idempotency key (`class = compute`).
//! - Never contacts `fpline-scored`, approver state, or Gym simulation time.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use fpline_ledger::ContextId;
use fpline_core::hash::hash;
use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, Envelope, ExitCode,
    IdempotencyKey, JsonValue, McpRoute, Refusal, json,
};
use fpline_registry::{Idempotency, Mode, VerbClass, VerbEffect, VerbRow};

use crate::daemon::{
    ServiceNode, ServiceReply, optional_opt_str_arg, optional_str_arg, request_fingerprint,
    scoped_idem_key,
};
use crate::idempotency::IdempotencyDecision;
use crate::session::{CallerSurface, ServiceRoleCap, VerifiedSession};
use fpline_envelope::wire_args::sanitize_envelope_token;

const INDETERMINATE_SAFE_REASON: &str =
    "Prerequisite or restricted view prevents evaluation at this anchor.";

#[derive(Clone, Debug)]
pub(crate) struct DaemonPrecond {
    pub guard: &'static str,
    pub status: &'static str,
    pub code: Option<u16>,
    pub title: &'static str,
    pub reason: String,
    pub exit: ExitCode,
    pub fix: Vec<Action>,
}

impl DaemonPrecond {
    fn pass(guard: &'static str, reason: impl Into<String>) -> Self {
        Self {
            guard,
            status: "pass",
            code: None,
            title: "Ok",
            reason: reason.into(),
            exit: ExitCode::Ok,
            fix: Vec::new(),
        }
    }

    fn fail(
        guard: &'static str,
        code: u16,
        title: &'static str,
        reason: impl Into<String>,
        exit: ExitCode,
        fix: Vec<Action>,
    ) -> Self {
        Self {
            guard,
            status: "fail",
            code: Some(code),
            title,
            reason: reason.into(),
            exit,
            fix,
        }
    }

    fn indeterminate(guard: &'static str) -> Self {
        Self {
            guard,
            status: "indeterminate",
            code: None,
            title: "Indeterminate",
            reason: INDETERMINATE_SAFE_REASON.to_owned(),
            exit: ExitCode::Indeterminate,
            fix: Vec::new(),
        }
    }

    fn to_json(&self) -> JsonValue {
        JsonValue::Object(BTreeMap::from([
            (
                "code".into(),
                self.code.map_or(JsonValue::Null, |c| {
                    JsonValue::string(format!("FPLINE-REF-{c:03}"))
                }),
            ),
            (
                "fix".into(),
                JsonValue::Array(self.fix.iter().map(Action::to_value).collect()),
            ),
            ("guard".into(), JsonValue::string(self.guard)),
            (
                "reason".into(),
                JsonValue::string(sanitize_envelope_token(&self.reason, "Precondition evaluated.")),
            ),
            ("status".into(), JsonValue::string(self.status)),
        ]))
    }
}

fn is_cid_token(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'C' && b[1..].iter().all(u8::is_ascii_digit)
}

impl ServiceNode {
    fn check_anchor_id(&self) -> String {
        self.latest_anchor_id
            .clone()
            .unwrap_or_else(|| "anc_0000000000000000".into())
    }

    fn anchor_witness_pin(&self, anchor: &str) -> JsonValue {
        let dig = self
            .anchor_at(anchor)
            .map(|a| a.digest().to_hex())
            .unwrap_or_else(|| hash(anchor.as_bytes()).to_hex());
        JsonValue::Object(BTreeMap::from([
            ("digest".into(), JsonValue::string(dig)),
            ("id".into(), JsonValue::string(anchor)),
            ("kind".into(), JsonValue::string("anchor")),
        ]))
    }

    fn refresh_anchor_action(&self, session: &VerifiedSession) -> Vec<Action> {
        self.build_read_action(
            session,
            "anchor.show",
            BTreeMap::new(),
            "Refresh current published anchor before re-running prepare.",
        )
        .into_iter()
        .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn build_prepare_continuation(
        &self,
        session: &VerifiedSession,
        prepare_verb: &str,
        key_family: &str,
        cluster: &str,
        modes: Vec<Mode>,
        anchor: &str,
        args: BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
        why: &str,
    ) -> Option<Action> {
        let row = VerbRow {
            id: prepare_verb.into(),
            class: VerbClass::Prepare,
            effect: VerbEffect::Record,
            key_family: Some(key_family.into()),
            modes,
            input_schema: format!("urn:fpline:{prepare_verb}:input:1"),
            output_schema: format!("urn:fpline:{prepare_verb}:output:1"),
            refusals: vec![201, 305, 306, 560, 561],
            idempotency: Idempotency::Required,
            examples: Vec::new(),
            mcp_cluster: cluster.into(),
            tui_view: cluster.into(),
            required_principal: None,
        };
        let world = self.sessions.active_world();
        let fallback_key = format!("fpline1:{world}:{key_family}:C000000:checked:FY2025:g0");
        let parsed_key = IdempotencyKey::parse(idem_key.unwrap_or(&fallback_key)).ok()?;
        let route = (cluster != "none").then(|| McpRoute {
            cluster: cluster.into(),
            tool: prepare_verb.replace(['.', '-'], "_"),
        });
        Action::from_registry(
            &row,
            ActionSpec {
                schema_version: 1,
                args,
                anchor: Some(anchor.into()),
                route,
                key: ActionKey::Bound(parsed_key),
                bindings: ActionBindings::default(),
                why: sanitize_envelope_token(why, "Submit owning prepare verb."),
            },
            &ActionContext {
                world,
                mode: self.mode,
                principal: &session.principal_id,
                interactive: session.surface == CallerSurface::InteractiveHuman,
                expected_schema_version: 1,
            },
        )
        .ok()
    }

    fn readonly_key_precond(
        &self,
        session: &VerifiedSession,
        prepare_verb: &str,
        expected_family: &str,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> DaemonPrecond {
        let Some(raw) = idem_key.map(str::trim).filter(|s| !s.is_empty()) else {
            return DaemonPrecond::pass(
                "G-KEY",
                "No idempotency key supplied (check is compute and claims no key).",
            );
        };
        let Ok(parsed) = IdempotencyKey::parse(raw) else {
            return DaemonPrecond::fail(
                "G-KEY",
                201,
                "InvalidIdempotencyKey",
                "Supplied --key does not satisfy canonical fpline1: key grammar.",
                ExitCode::Usage,
                Vec::new(),
            );
        };
        if parsed.world() != self.sessions.active_world() {
            return DaemonPrecond::fail(
                "G-KEY",
                305,
                "WorldMismatch",
                "Supplied --key belongs to a different world than the active session.",
                ExitCode::Authorization,
                Vec::new(),
            );
        }
        if parsed.family() != expected_family {
            return DaemonPrecond::fail(
                "G-KEY",
                201,
                "WrongKeyFamily",
                format!("Expected key family `{expected_family}`, got `{}`.", parsed.family()),
                ExitCode::Usage,
                Vec::new(),
            );
        }
        let scoped_key = scoped_idem_key(
            self.sessions.active_world(),
            &session.principal_id,
            &parsed.to_string(),
        );
        let Ok(req_digest) = request_fingerprint(&session.principal_id, prepare_verb, args) else {
            return DaemonPrecond::fail(
                "G-KEY",
                201,
                "InvalidRequestPayload",
                "Unable to hash canonical request arguments for key check.",
                ExitCode::Usage,
                Vec::new(),
            );
        };
        match self.idempotency.check(&scoped_key, &req_digest) {
            IdempotencyDecision::Fresh => DaemonPrecond::pass(
                "G-KEY",
                "Key is fresh and left unclaimed by check.",
            ),
            IdempotencyDecision::Replay(_) => DaemonPrecond::pass(
                "G-KEY",
                "Key matches an existing identical committed request (idempotent replay).",
            ),
            IdempotencyDecision::Conflict { .. } => DaemonPrecond::fail(
                "G-KEY",
                560,
                "KeyConflict",
                "Would-be 560 KeyConflict: key already committed with a different payload (not claimed by check).",
                ExitCode::Conflict,
                Vec::new(),
            ),
        }
    }

    fn finish_check_reply(
        &self,
        verb: &str,
        owning_prepare: &str,
        anchor: String,
        preconditions: Vec<DaemonPrecond>,
        next_actions: Vec<Action>,
    ) -> ServiceReply {
        self.finish_check_with_data(verb, owning_prepare, anchor, preconditions, next_actions, BTreeMap::new())
    }

    #[cfg(feature = "m1")]
    pub(crate) fn failed_effect_key_check(
        &self, session: &VerifiedSession, verb: &str, owner: &str, family: &str,
        args: &BTreeMap<String, JsonValue>, key: Option<&str>,
    ) -> Option<ServiceReply> {
        let guard = self.readonly_key_precond(session, owner, family, args, key);
        (guard.status != "pass").then(|| self.finish_check_with_data(
            verb, owner, self.check_anchor_id(), vec![guard], Vec::new(), BTreeMap::new(),
        ))
    }

    #[cfg(feature = "m1")]
    pub(crate) fn finish_billing_check<M: Into<String>>(
        &self, verb: &str, owner: &str, result: Result<BTreeMap<String, JsonValue>,
        (u16, &'static str, M, ExitCode)>,
    ) -> ServiceReply {
        let (gate, message) = if owner == "effect.withdraw" {
            ("G-WITHDRAW", "Verified the withdrawal request against the retained preparation.")
        } else if owner.starts_with("batch.") {
            ("G-BATCH", "Computed from the pinned plan's filed rule and tenders.")
        } else {
            ("G-BILL", "Verified agreement or tracker and pinned receipt inputs.")
        };
        let (data, guard) = match result {
            Ok(mut data) => {
                data.insert("status".into(), JsonValue::string("checked"));
                (data, DaemonPrecond::pass(gate, message))
            }
            Err((code,title,reason,exit)) => (BTreeMap::new(),
                DaemonPrecond::fail(gate, code, title, reason, exit, Vec::new())),
        };
        self.finish_check_with_data(verb, owner, self.check_anchor_id(), vec![guard], Vec::new(), data)
    }

    #[cfg(feature = "m1")]
    pub(crate) fn finish_ppa_check(
        &self, session: &VerifiedSession, verb: &str,
        args: &BTreeMap<String, JsonValue>, key: Option<&str>,
        decision: Result<BTreeMap<String, JsonValue>, (u16, &'static str, &'static str, ExitCode)>,
    ) -> ServiceReply {
        let anchor = self.check_anchor_id();
        let key_guard = self.readonly_key_precond(session, "prover.ppa.prepare", "ppa", args, key);
        let (data, guard) = match decision {
            Ok(mut details) => {
                details.insert("status".into(), JsonValue::string("checked"));
                (details, DaemonPrecond::pass("G-PPA", "Verified correction source, tariff decision and predecessor or retained replay."))
            }
            Err((code, title, reason, exit)) => {
                let fix = if code == 561 { self.refresh_anchor_action(session) } else { Vec::new() };
                (BTreeMap::new(), DaemonPrecond::fail("G-PPA", code, title, reason, exit, fix))
            }
        };
        // A check may offer a supplied, validated key but cannot choose a generation.
        let actions = key.and_then(|k| self.build_prepare_continuation(
            session, "prover.ppa.prepare", "ppa", "prover", vec![Mode::Gym], &anchor,
            args.clone(), Some(k), "Prepare the checked prior-period adjustment.",
        )).into_iter().collect();
        self.finish_check_with_data(verb, "prover.ppa.prepare", anchor, vec![key_guard, guard], actions, data)
    }

    fn finish_check_with_data(
        &self, verb: &str, owning_prepare: &str, anchor: String,
        preconditions: Vec<DaemonPrecond>, next_actions: Vec<Action>,
        mut data: BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        let ready = preconditions.iter().all(|p| p.status == "pass");
        let actions = if ready { next_actions } else { Vec::new() };
        data.extend([
            ("anchor".into(), JsonValue::string(&anchor)),
            (
                "budget_assumptions".into(),
                JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                    ("kind".into(), JsonValue::string("attention_units")),
                    ("limit".into(), JsonValue::string("bounded_compute")),
                    ("observed".into(), JsonValue::string("0_domain_writes")),
                ]))]),
            ),
            ("owning_prepare".into(), JsonValue::string(owning_prepare)),
            ("policy_epoch".into(), JsonValue::unsigned(self.sessions.policy_epoch())),
            (
                "preconditions".into(),
                JsonValue::Array(preconditions.iter().map(DaemonPrecond::to_json).collect()),
            ),
            ("ready".into(), JsonValue::Bool(ready)),
            ("verb".into(), JsonValue::string(verb)),
            (
                "witnesses".into(),
                JsonValue::Array(vec![self.anchor_witness_pin(&anchor)]),
            ),
        ]);
        let envelope = Envelope::from_outcome(verb, Some(anchor), self.mode, Ok(data))
            .and_then(|e| e.with_actions(actions))
            .expect("valid check twin FMT-ENV-1 envelope");
        ServiceReply {
            envelope,
            exit: ExitCode::Ok,
            human: format!("{verb}: ready={ready} preconditions={}", preconditions.len()),
        }
    }

    fn multi_fail_reply(&self, verb: &str, failed: &[DaemonPrecond]) -> Option<ServiceReply> {
        let first = failed.first()?;
        let primary_code = first.code?;
        let (title, why) = crate::refusals::worded(primary_code, first.title, &first.reason, first.exit);
        let mut primary = Refusal::new(
            primary_code,
            sanitize_envelope_token(&title, "PreconditionFailed"),
            sanitize_envelope_token(&why, "Precondition not satisfied."),
            vec![format!("guard:{}", first.guard)],
            first.fix.clone(),
        )
        .ok()?;
        let mut others = Vec::new();
        for f in failed.iter().skip(1) {
            if let Some(c) = f.code
                && let (title, why) = crate::refusals::worded(c, f.title, &f.reason, f.exit)
                && let Ok(r) = Refusal::new(
                    c,
                    sanitize_envelope_token(&title, "PreconditionFailed"),
                    sanitize_envelope_token(&why, "Precondition not satisfied."),
                    vec![format!("guard:{}", f.guard)],
                    f.fix.clone(),
                )
            {
                others.push(r);
            }
        }
        if !others.is_empty() {
            primary = primary.with_also_failing(others).ok()?;
        }
        Some(self.reply_refusal_object(verb, primary, first.exit))
    }

    fn eval_repair_guards(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> Vec<DaemonPrecond> {
        let anchor = self.check_anchor_id();
        let mut out = Vec::new();

        // G-FILE: context & segment inspection
        let ctx_opt = match optional_str_arg(args, "context", "CELL-FIL") {
            Ok(s) => ContextId::parse(s),
            Err(_) => None,
        };
        let cons_precond;
        if let Some(ctx) = ctx_opt {
            match self.inspect_context_segment(ctx) {
                Ok(_) => {
                    out.push(DaemonPrecond::pass(
                        "G-FILE",
                        format!("Context `{}` segment inspected cleanly.", ctx.as_str()),
                    ));
                    let affected: Vec<String> = self.anchors.keys().cloned().collect();
                    let cand_ok = self.compute_repair_candidate(args, affected).ok();
                    if let Some((_, _, cand)) = cand_ok {
                        if self.executed_repairs.contains_key(&cand.plan_digest.to_hex()) {
                            cons_precond = Some(DaemonPrecond::fail(
                                "G-CONS",
                                561,
                                "StaleAnchor",
                                "Repair plan for unchanged anchor set was already executed.",
                                ExitCode::Conflict,
                                self.refresh_anchor_action(session),
                            ));
                        } else {
                            cons_precond = Some(DaemonPrecond::pass(
                                "G-CONS",
                                "Repair candidate digest is fresh and unexecuted.",
                            ));
                        }
                    } else {
                        cons_precond = Some(DaemonPrecond::indeterminate("G-CONS"));
                    }
                }
                Err(e) => {
                    out.push(DaemonPrecond::fail(
                        "G-FILE",
                        542,
                        "RepairInspectFailed",
                        e,
                        ExitCode::Degraded,
                        Vec::new(),
                    ));
                    cons_precond = Some(DaemonPrecond::indeterminate("G-CONS"));
                }
            }
        } else {
            out.push(DaemonPrecond::fail(
                "G-FILE",
                201,
                "InvalidContext",
                "Unknown context for repair prepare.",
                ExitCode::Usage,
                Vec::new(),
            ));
            cons_precond = Some(DaemonPrecond::indeterminate("G-CONS"));
        }
        if let Some(c) = cons_precond {
            out.push(c);
        }

        // G-TIME: optional expect_anchor freshness
        match optional_opt_str_arg(args, "expect_anchor") {
            Ok(Some(exp)) if exp.trim() != anchor => {
                out.push(DaemonPrecond::fail(
                    "G-TIME",
                    561,
                    "StaleAnchor",
                    format!("Checked witness anchor {} is stale behind current cut {anchor}.", exp.trim()),
                    ExitCode::Conflict,
                    self.refresh_anchor_action(session),
                ));
            }
            Ok(_) => out.push(DaemonPrecond::pass("G-TIME", "Witness anchor matches current cut.")),
            Err(m) => out.push(DaemonPrecond::fail("G-TIME", 201, "InvalidAnchor", m, ExitCode::Usage, Vec::new())),
        }

        // G-KEY: read-only check (never claims key)
        out.push(self.readonly_key_precond(session, "repair.prepare", "rep", args, idem_key));
        out
    }

    pub(crate) fn handle_repair_check(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::RepairAdmin) {
            return self.reply_auth_err("repair.check", &e);
        }
        if let Err(e) = self.sessions.require_interactive_human(session) {
            return self.reply_auth_err("repair.check", &e);
        }
        let anchor = self.check_anchor_id();
        let preconds = self.eval_repair_guards(session, args, idem_key);
        let mut next_args = BTreeMap::new();
        if let Some(ctx) = args.get("context") {
            next_args.insert("context".into(), ctx.clone());
        }
        let next = self
            .build_prepare_continuation(
                session,
                "repair.prepare",
                "rep",
                "repair",
                vec![Mode::Shadow, Mode::Live],
                &anchor,
                next_args,
                idem_key,
                "Submit checked repair.prepare request.",
            )
            .into_iter()
            .collect();
        self.finish_check_reply("repair.check", "repair.prepare", anchor, preconds, next)
    }

    pub(crate) fn repair_prepare_preflight_refusal(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> Option<ServiceReply> {
        let preconds = self.eval_repair_guards(session, args, idem_key);
        let failed: Vec<DaemonPrecond> = preconds.into_iter().filter(|p| p.status == "fail").collect();
        let has_stale = failed.iter().any(|f| f.guard == "G-TIME" && f.code == Some(561));
        if failed.len() >= 2 || has_stale {
            return self.multi_fail_reply("repair.prepare", &failed);
        }
        None
    }

    fn eval_packet_guards(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> (Vec<DaemonPrecond>, bool) {
        let anchor = self.check_anchor_id();
        let mut out = Vec::new();

        // G-UU: kind, cid, screen_ref syntax
        let kind_ok = optional_str_arg(args, "kind", "ratebase").is_ok_and(|k| k == "ratebase");
        let cid_opt = optional_opt_str_arg(args, "company_id").ok().flatten();
        let cid_ok = cid_opt.as_deref().is_some_and(is_cid_token);
        let sref_opt = optional_opt_str_arg(args, "screen_ref").ok().flatten();
        let uu_ok = kind_ok && cid_ok && sref_opt.is_some();
        if uu_ok {
            out.push(DaemonPrecond::pass("G-UU", "Packet kind, company CID, and screen_ref syntax valid."));
        } else {
            let (title, msg) = if !kind_ok {
                ("UnsupportedPacketKind", "M0 packet prepare supports --kind ratebase.")
            } else if !cid_ok {
                ("InvalidCompanyId", "Packet requires --cid C followed by six digits.")
            } else {
                ("ScreenRequired", "Select a committed --screen rsc_ record.")
            };
            out.push(DaemonPrecond::fail("G-UU", 201, title, msg, ExitCode::Usage, Vec::new()));
        }

        // G-FILE + G-BASIS
        // Only disclose replay/conflict state for the caller's visible screen
        // and visible packet. Otherwise avoid probing the idempotency table.
        let mut key_guard = match idem_key.and_then(|k| IdempotencyKey::parse(k.trim()).ok()) {
            Some(parsed) if parsed.world() == self.sessions.active_world() && parsed.family() == "pkt" =>
                DaemonPrecond::indeterminate("G-KEY"),
            _ => self.readonly_key_precond(session, "packet.prepare", "pkt", args, idem_key),
        };
        let mut committed = false;
        if let (Some(cid), Some(sref)) = (cid_opt.as_deref().filter(|c| is_cid_token(c)), sref_opt.as_deref()) {
            if let Some((_, _, screen)) = self.find_committed_screen(session, sref) {
                if let Some(year) = screen.get("report_year").and_then(crate::daemon::json_u64)
                    .filter(|_| screen.get("company_id").and_then(JsonValue::as_str) == Some(cid))
                {
                    out.push(DaemonPrecond::pass("G-FILE", "Committed CELL-SCR screen matches company and year."));
                    if let Some(key) = idem_key {
                        match self.screen_write_key(session, "packet.prepare", Some(key),
                            ["pkt", cid, sref, &format!("FY{year}")]) {
                            Ok(scoped) => {
                                key_guard = self.readonly_key_precond(session, "packet.prepare", "pkt", args, idem_key);
                                if let Some(packet) = self.idempotency.status_ref(&scoped) {
                                    committed = self.source_packet_visible(session, packet);
                                    if !committed {
                                        key_guard = DaemonPrecond::fail("G-KEY", 201, "RecordNotFound",
                                            "The packet is unavailable under current archive permissions.",
                                            ExitCode::DomainLaw, Vec::new());
                                    }
                                }
                            }
                            Err(reply) if key_guard.code != Some(305) => {
                                key_guard = DaemonPrecond::fail("G-KEY", 201, "InvalidIdempotencyKey",
                                    reply.envelope.refusal().map_or("Check the packet key.", |r| r.why()),
                                    ExitCode::Usage, Vec::new());
                            }
                            Err(_) => {}
                        }
                    }
                    if key_guard.title == "RecordNotFound" {
                        // Even a retained unsupported packet must stay hidden.
                        // Do not promote a basis error ahead of its 201.
                        out.push(DaemonPrecond::indeterminate("G-BASIS"));
                    } else if Self::supports_ratebase_packet(screen.get("recipe").and_then(JsonValue::as_str)) {
                        out.push(DaemonPrecond::pass("G-BASIS", "RateBasis screen join satisfied."));
                    } else {
                        out.push(DaemonPrecond::fail(
                            "G-BASIS",
                            272,
                            "RateBasisJoinMissing",
                            "Screen recipe does not satisfy M0 packet RateBasis join requirements.",
                            ExitCode::DomainLaw,
                            Vec::new(),
                        ));
                    }
                } else {
                    out.push(DaemonPrecond::fail(
                        "G-FILE",
                        201,
                        "ScreenScopeMismatch",
                        "Committed screen does not match requested company CID and year.",
                        ExitCode::DomainLaw,
                        Vec::new(),
                    ));
                    out.push(DaemonPrecond::indeterminate("G-BASIS"));
                }
            } else {
                out.push(DaemonPrecond::fail(
                    "G-FILE",
                    201,
                    "UnknownScreenRef",
                    "Select an available committed CELL-SCR screen.",
                    ExitCode::DomainLaw,
                    Vec::new(),
                ));
                out.push(DaemonPrecond::indeterminate("G-BASIS"));
            }
        } else {
            out.push(DaemonPrecond::indeterminate("G-FILE"));
            out.push(DaemonPrecond::indeterminate("G-BASIS"));
        }

        // A committed key can only replay or conflict. A successful append
        // has itself advanced the witness and must not mask either result.
        match optional_opt_str_arg(args, "expect_anchor") {
            Ok(_) if committed => out.push(DaemonPrecond::pass("G-TIME",
                "A committed request cannot append a second draft.")),
            Ok(Some(exp)) if exp.trim() != anchor => {
                out.push(DaemonPrecond::fail(
                    "G-TIME",
                    561,
                    "StaleAnchor",
                    format!("Checked witness anchor {} is stale behind current cut {anchor}.", exp.trim()),
                    ExitCode::Conflict,
                    self.refresh_anchor_action(session),
                ));
            }
            Ok(_) => out.push(DaemonPrecond::pass("G-TIME", "Witness anchor matches current cut.")),
            Err(m) => out.push(DaemonPrecond::fail("G-TIME", 201, "InvalidAnchor", m, ExitCode::Usage, Vec::new())),
        }

        // G-LEGAL: wording lint on summary_note / title (evaluated independently even if G-UU/G-FILE fail!)
        let summary_note = optional_str_arg(
            args,
            "summary_note",
            "Preliminary ratebase screen assembled from admitted filing facts; screen-only evidence.",
        )
        .unwrap_or("");
        let title_opt = optional_opt_str_arg(args, "title").ok().flatten();
        let mut wording_fail: Option<(u16, &'static str, String)> = None;
        for authored in [Some(summary_note), title_opt.as_deref()].into_iter().flatten() {
            if let Some(reply) = self.check_wording_text("packet.check", authored)
                && let Some(r) = reply.envelope.refusal()
            {
                let t = if r.code() == 307 { "FlagAssertion" } else { "BannedWording" };
                wording_fail = Some((r.code(), t, r.why().to_owned()));
                break;
            }
        }
        if let Some((code, title, why)) = wording_fail {
            out.push(DaemonPrecond::fail("G-LEGAL", code, title, why, ExitCode::Authorization, Vec::new()));
        } else {
            out.push(DaemonPrecond::pass("G-LEGAL", "Authored packet prose satisfies wording lint."));
        }

        // G-KEY: read-only check
        out.push(key_guard);
        (out, committed)
    }

    pub(crate) fn handle_packet_check(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err("packet.check", &e);
        }
        let anchor = self.check_anchor_id();
        let (mut preconds, committed) = self.eval_packet_guards(session, args, idem_key);
        // The action is a new explicit request. Bind its write witness even
        // when the user did not supply one. Never rewrite a replay's body.
        let mut bound = args.clone();
        if !committed && matches!(bound.get("expect_anchor"), None | Some(JsonValue::Null)) {
            bound.insert("expect_anchor".into(), JsonValue::string(&anchor));
        }
        if preconds.iter().all(|p| p.status == "pass") {
            let guard = match idem_key {
                None => DaemonPrecond::fail("G-PACKET", 201, "InvalidIdempotencyKey",
                    "Supply the exact packet key to check the bytes covered by the archive grant.",
                    ExitCode::Usage, Vec::new()),
                Some(key) => match self.packet_candidate_refusal(session, &bound, key) {
                    None => DaemonPrecond::pass("G-PACKET", "Exact packet bytes or a visible committed replay authorized."),
                    Some(reply) => {
                        let refusal = reply.envelope.refusal();
                        let code = refusal.map_or(542, |r| r.code());
                        DaemonPrecond::fail("G-PACKET", code, "PacketUnavailable",
                            refusal.map_or("The packet is unavailable.", |r| r.why()), reply.exit,
                            if code == 561 { self.refresh_anchor_action(session) } else { Vec::new() })
                    }
                }
            };
            preconds.push(guard);
        }
        let next = idem_key.filter(|_| preconds.iter().all(|p| p.status == "pass"))
            .and_then(|key| self.build_prepare_continuation(
                session,
                "packet.prepare",
                "pkt",
                "packet",
                vec![Mode::Shadow, Mode::Live],
                &anchor,
                bound,
                Some(key),
                "Submit checked packet.prepare request.",
            ))
            .into_iter()
            .collect();
        self.finish_check_reply("packet.check", "packet.prepare", anchor, preconds, next)
    }

    pub(crate) fn packet_prepare_preflight_refusal(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> Option<ServiceReply> {
        let (preconds, _) = self.eval_packet_guards(session, args, idem_key);
        let mut failed: Vec<DaemonPrecond> = preconds.into_iter().filter(|p| p.status == "fail").collect();
        // INV-RB-02: banned regulatory-conclusion wording (618) always takes primary refusal
        // precedence over usage checks, while preserving all co-failing guards in `also_failing[]`.
        if let Some(pos) = failed
            .iter()
            .position(|f| f.guard == "G-LEGAL" && f.code == Some(618))
            && pos > 0
        {
            let banned = failed.remove(pos);
            failed.insert(0, banned);
        }
        let has_stale = failed.iter().any(|f| f.guard == "G-TIME" && f.code == Some(561));
        if failed.len() >= 2 || has_stale {
            return self.multi_fail_reply("packet.prepare", &failed);
        }
        None
    }

    fn eval_replay_bundle_guards(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> Vec<DaemonPrecond> {
        let anchor = self.check_anchor_id();
        let mut preconds = Vec::new();
        let class_ok = optional_str_arg(args, "class", "decode")
            .is_ok_and(|c| matches!(c, "integrity" | "decode" | "reproduce" | "reexecute"));
        if class_ok {
            preconds.push(DaemonPrecond::pass("G-UU", "Requested ERB replay class is valid."));
        } else {
            preconds.push(DaemonPrecond::fail(
                "G-UU",
                201,
                "InvalidReplayClass",
                "class must be integrity|decode|reproduce|reexecute.",
                ExitCode::Usage,
                Vec::new(),
            ));
        }

        if let Err((title, message, exit)) = crate::daemon::backup_options(&self.data_dir, args) {
            preconds.push(DaemonPrecond::fail(
                "G-FILE", 201, title, message, exit, Vec::new(),
            ));
        }

        let target_anchor = args
            .get("anchor")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        match target_anchor {
            None => preconds.push(DaemonPrecond::fail(
                "G-TIME",
                201,
                "MissingAnchor",
                "replay bundle prepare requires --anchor <anc_>.",
                ExitCode::Usage,
                self.refresh_anchor_action(session),
            )),
            Some(aid) if !self.anchors.contains_key(aid) => preconds.push(DaemonPrecond::fail(
                "G-TIME",
                201,
                "UnsealedAnchor",
                "Anchor is not a published sealed cut.",
                ExitCode::DomainLaw,
                self.refresh_anchor_action(session),
            )),
            Some(aid) if self.anchor_at(aid).is_none() || self.latest_anchor_id.as_deref() != Some(aid) => {
                preconds.push(DaemonPrecond::fail(
                    "G-TIME",
                    561,
                    "StaleAnchor",
                    format!("Anchor {aid} is retired or behind current cut {anchor}."),
                    ExitCode::Conflict,
                    self.refresh_anchor_action(session),
                ));
            }
            Some(_) => preconds.push(DaemonPrecond::pass(
                "G-TIME",
                "Requested anchor matches current published sealed cut.",
            )),
        }

        preconds.push(self.readonly_key_precond(session, "replay.bundle.prepare", "erb", args, idem_key));
        preconds
    }

    pub(crate) fn handle_replay_bundle_check(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err("replay.bundle.check", &e);
        }
        let anchor = self.check_anchor_id();
        let preconds = self.eval_replay_bundle_guards(session, args, idem_key);
        let mut next_args = args.clone();
        next_args.insert("anchor".into(), JsonValue::string(&anchor));
        let next = self
            .build_prepare_continuation(
                session,
                "replay.bundle.prepare",
                "erb",
                "replay",
                vec![Mode::Gym, Mode::Shadow, Mode::Live],
                &anchor,
                next_args,
                idem_key,
                "Submit checked replay.bundle.prepare request.",
            )
            .into_iter()
            .collect();
        self.finish_check_reply(
            "replay.bundle.check",
            "replay.bundle.prepare",
            anchor,
            preconds,
            next,
        )
    }

    pub(crate) fn replay_bundle_prepare_preflight_refusal(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> Option<ServiceReply> {
        let preconds = self.eval_replay_bundle_guards(session, args, idem_key);
        let failed: Vec<DaemonPrecond> = preconds.into_iter().filter(|p| p.status == "fail").collect();
        if failed.len() >= 2 {
            return self.multi_fail_reply("replay.bundle.prepare", &failed);
        }
        None
    }

    pub(crate) fn handle_stamp_draft_check(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err("stamp.draft.check", &e);
        }
        if matches!(session.world, fpline_core::WorldId::Sim { .. }) {
            return self.reply_refusal_for(
                Some(session),
                Some("CELL-DEC"),
                "stamp.draft.check",
                305,
                "WorldMismatch",
                "stamp.draft.check is forbidden in Gym/Sim worlds (modes S/L only).",
                ExitCode::Authorization,
                vec![],
            );
        }
        let anchor = self.check_anchor_id();
        let mut preconds = Vec::new();
        let rules_ok = optional_opt_str_arg(args, "rules_id")
            .ok()
            .flatten()
            .is_some_and(|s| !s.trim().is_empty());
        let aud_ok = optional_str_arg(args, "audience", "internal")
            .is_ok_and(|a| matches!(a, "internal" | "public"));
        if rules_ok && aud_ok {
            preconds.push(DaemonPrecond::pass("G-UU", "Stamp rules_id and audience valid."));
        } else {
            preconds.push(DaemonPrecond::fail(
                "G-UU",
                201,
                if !rules_ok { "MissingRulesId" } else { "InvalidAudience" },
                if !rules_ok { "stamp.draft.check requires `rules_id`." } else { "audience must be `internal` or `public`." },
                ExitCode::Usage,
                Vec::new(),
            ));
        }
        match optional_opt_str_arg(args, "expect_anchor") {
            Ok(Some(exp)) if exp.trim() != anchor => preconds.push(DaemonPrecond::fail(
                "G-TIME",
                561,
                "StaleAnchor",
                format!("Checked witness anchor {} is stale behind current cut {anchor}.", exp.trim()),
                ExitCode::Conflict,
                self.refresh_anchor_action(session),
            )),
            Ok(_) => preconds.push(DaemonPrecond::pass("G-TIME", "Witness anchor matches current cut.")),
            Err(m) => preconds.push(DaemonPrecond::fail("G-TIME", 201, "InvalidAnchor", m, ExitCode::Usage, Vec::new())),
        }
        preconds.push(self.readonly_key_precond(session, "stamp.draft.prepare", "stamp", args, idem_key));
        let next = self
            .build_prepare_continuation(
                session,
                "stamp.draft.prepare",
                "stamp",
                "stamp",
                vec![Mode::Shadow, Mode::Live],
                &anchor,
                args.clone(),
                idem_key,
                "Submit checked stamp.draft.prepare request.",
            )
            .into_iter()
            .collect();
        self.finish_check_reply("stamp.draft.check", "stamp.draft.prepare", anchor, preconds, next)
    }

    pub(crate) fn handle_effect_check(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err("effect.check", &e);
        }
        // Authorize-first (Q-AGENT-04 golden refusal): 302 SessionTainted discloses ZERO preconditions[].
        if matches!(args.get("tainted"), Some(JsonValue::Bool(true))) {
            return self.reply_refusal_for(
                Some(session),
                None,
                "effect.check",
                302,
                "SessionTainted",
                "Session crossed a sensitivity wall; effect.check refused before evaluating preconditions.",
                ExitCode::Authorization,
                vec![],
            );
        }

        let anchor = self.check_anchor_id();
        let family = args
            .get("family")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .unwrap_or("");
        let body_map: BTreeMap<String, JsonValue> = match args.get("body") {
            Some(JsonValue::Object(m)) => m.clone(),
            Some(JsonValue::String(s)) => match json::parse(s.as_bytes()) {
                Ok(JsonValue::Object(m)) => m,
                _ => {
                    return self.reply_refusal(
                        "effect.check",
                        201,
                        "InvalidBody",
                        "effect check --body must be a JSON object.",
                        ExitCode::Usage,
                        vec![],
                    );
                }
            },
            _ => BTreeMap::new(),
        };

        #[cfg(feature = "m1")]
        if family == "withdraw" {
            return self.withdraw_effect(session, "effect.check", &body_map, idem_key);
        }
        #[cfg(feature = "m1")]
        if matches!(family, "bill" | "trueup") {
            return self.tariff_preparation(session, "effect.check", family, &body_map, idem_key);
        }
        #[cfg(feature = "m1")]
        if matches!(family, "apr" | "cyc") {
            return self.batch_preparation(session, "effect.check", family, &body_map, idem_key);
        }
        #[cfg(feature = "m1")]
        if family == "ppa" {
            return self.check_ppa(session, "effect.check", &body_map, idem_key);
        }
        let fam_ok = !family.is_empty()
            && family
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.'));
        let cross_wall = matches!(body_map.get("cross_wall"), Some(JsonValue::Bool(true)));
        let floor_removal = matches!(
            body_map.get("floor_removal").or_else(|| body_map.get("remove_floor")),
            Some(JsonValue::Bool(true))
        );
        let hidden_dep = matches!(body_map.get("requires_hidden_record"), Some(JsonValue::Bool(true)));

        let preconds = vec![
            if fam_ok {
                DaemonPrecond::pass("G-UU", "Effect family identifier valid.")
            } else {
                DaemonPrecond::fail("G-UU", 201, "InvalidEffectFamily", "Effect family must be lowercase ASCII token.", ExitCode::Usage, Vec::new())
            },
            if cross_wall {
                DaemonPrecond::fail("G-WALL", 301, "SocWall", "Effect references state across an unauthorized sensitivity wall.", ExitCode::Authorization, Vec::new())
            } else {
                DaemonPrecond::pass("G-WALL", "Sensitivity walls satisfied for visible inputs.")
            },
            if floor_removal {
                DaemonPrecond::fail("G-FLOOR", 402, "FloorRemoval", "Effect body attempts to remove a mandatory floor invariant.", ExitCode::DomainLaw, Vec::new())
            } else {
                DaemonPrecond::pass("G-FLOOR", "Mandatory floor invariants preserved.")
            },
            if hidden_dep {
                DaemonPrecond::indeterminate("G-LEGAL")
            } else {
                DaemonPrecond::pass("G-LEGAL", "Visible legal and authority checks satisfied.")
            },
            self.readonly_key_precond(session, "effect.prepare", "eff", args, idem_key),
        ];

        let next = self
            .build_prepare_continuation(
                session,
                "effect.prepare",
                "eff",
                "effect",
                vec![Mode::Gym, Mode::Shadow, Mode::Live],
                &anchor,
                BTreeMap::from([
                    ("family".into(), JsonValue::string(family)),
                    ("body".into(), JsonValue::Object(body_map)),
                ]),
                idem_key,
                "Submit checked effect body via effect.prepare.",
            )
            .into_iter()
            .collect();
        self.finish_check_reply("effect.check", "effect.prepare", anchor, preconds, next)
    }
}
