//! Reader-question registry executor (`BD-048`, `BD-096`), durable obligations (`BD-028`),
//! NS-10 bare `fpline` orientation, and daemon-side `survey.source.harvest` (`BD-953`).

use std::collections::BTreeMap;
use std::fs;

use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue, Mode, json};
use fpline_ledger::ContextId;
use fpline_registry::canonical::{CanonicalQuestions, QuestionCard};
use fpline_runtime::storage::{
    DurabilityClass, IntegrityCheck, OsDurableFs, publish_durable_with_fs,
};

use crate::daemon::{ServiceNode, ServiceReply, optional_bool_arg, optional_opt_str_arg, wall_clock_seconds};
use crate::session::{ServiceRoleCap, VerifiedSession};

impl ServiceNode {
    /// `fpline obligation list [--live]` (`BD-028`, `BD-310`).
    pub(crate) fn handle_obligation_list(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("obligation.list", &e);
        }
        let live_only = optional_bool_arg(args, "live", false).unwrap_or(false);
        let mut items = Vec::new();

        // 1. OB-M0-STOP derived from CELL-GATE adverse hard stops & CELL-DEC stop records.
        let stop = self.compute_stop_obligation();
        if stop.open || !live_only {
            let latest_dec_json = stop.latest_decision.as_ref().map_or(JsonValue::Null, |d| {
                JsonValue::Object(BTreeMap::from([
                    ("decision_id".into(), JsonValue::string(&d.decision_id)),
                    ("seq".into(), JsonValue::unsigned(d.seq)),
                    ("decision".into(), JsonValue::string(&d.decision)),
                    ("gate_id".into(), JsonValue::string(&d.gate_id)),
                    ("cited_record_id".into(), JsonValue::string(&d.cited_record_id)),
                    ("reason".into(), JsonValue::string(&d.reason)),
                    ("lifts_stop".into(), JsonValue::Bool(d.lifts_stop)),
                    ("recorded_at_unix".into(), JsonValue::Number(d.recorded_at_unix.to_string())),
                    ("fix_cycle".into(), JsonValue::unsigned(d.fix_cycle)),
                ]))
            });
            items.push(JsonValue::Object(BTreeMap::from([
                ("id".into(), JsonValue::string("OB-M0-STOP")),
                ("state".into(), JsonValue::string(if stop.open { "open" } else { "discharged" })),
                ("gate_id".into(), stop.triggering_gate.map_or(JsonValue::Null, JsonValue::string)),
                ("triggering_gtr".into(), stop.triggering_gtr.map_or(JsonValue::Null, JsonValue::string)),
                ("ka_rb_01_fix_cycle".into(), JsonValue::unsigned(stop.ka_rb_01_fix_cycle)),
                ("delivery_stopped".into(), JsonValue::Bool(stop.delivery_stopped)),
                ("latest_decision".into(), latest_dec_json),
            ])));
        }

        // 2. CELL-POST posting / clock obligations (OB-OAC, OB-NONOTICE, OB-PIN) if recorded.
        for batch in self.ledger.batches_for(ContextId::CellPost) {
            for delta in &batch.deltas {
                if let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) {
                    let st = map.get("state").and_then(JsonValue::as_str).unwrap_or("open");
                    if live_only && st != "open" {
                        continue;
                    }
                    let mut row = map.clone();
                    row.insert("cell_post_seq".into(), JsonValue::unsigned(batch.seq));
                    items.push(JsonValue::Object(row));
                }
            }
        }

        let open_count = items
            .iter()
            .filter(|v| v.get("state").and_then(JsonValue::as_str) == Some("open"))
            .count();
        let mut data = BTreeMap::new();
        data.insert("live_only".into(), JsonValue::Bool(live_only));
        data.insert("open_count".into(), JsonValue::unsigned(open_count as u64));
        data.insert("count".into(), JsonValue::unsigned(items.len() as u64));
        data.insert("obligations".into(), JsonValue::Array(items));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "obligation.list",
            anchor,
            data,
            format!("obligations: open={open_count} (live_only={live_only})"),
        )
    }

    /// `fpline question list [--reader R] [--milestone M] [--match TEXT]` (`BD-048`).
    pub(crate) fn handle_question_list(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("question.list", &e);
        }
        let reader = optional_opt_str_arg(args, "reader").ok().flatten();
        let milestone = optional_opt_str_arg(args, "milestone").ok().flatten();
        let match_text = optional_opt_str_arg(args, "match").ok().flatten();
        let qs = CanonicalQuestions::embedded();
        let cards = qs.list(reader.as_deref(), milestone.as_deref(), match_text.as_deref());
        let rows: Vec<JsonValue> = cards.iter().map(|c| question_card_summary(c)).collect();
        let mut data = BTreeMap::new();
        data.insert("count".into(), JsonValue::unsigned(rows.len() as u64));
        data.insert("questions_registry_digest".into(), JsonValue::string(qs.digest().to_hex()));
        data.insert("questions".into(), JsonValue::Array(rows));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("question.list", anchor, data, format!("questions: {} cards", cards.len()))
    }

    /// `fpline question show <Q-id>` (`BD-048`).
    pub(crate) fn handle_question_show(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("question.show", &e);
        }
        let Some(qid) = args.get("question_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else {
            return self.reply_refusal("question.show", 201, "MissingQuestionId", "question show requires --question-id <Q-id>.", ExitCode::Usage, vec![]);
        };
        let qs = CanonicalQuestions::embedded();
        let Some(card) = qs.get(qid) else {
            return self.reply_refusal("question.show", 201, "QuestionNotFound", &format!("Unknown question card '{qid}'."), ExitCode::DomainLaw, vec![]);
        };
        let mut data = BTreeMap::new();
        data.insert("card".into(), question_card_full(card));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("question.show", anchor, data, format!("question {}: {}", card.id, card.question))
    }

    /// `fpline question run <Q-id>` (`BD-048`, `BD-096`, `GATE-QST-01`):
    /// Pins ONE anchor cut, executes strictly `read` and `compute` steps, NEVER mutates authority,
    /// and stops at the VERY FIRST `prepare` or `record` step returning it as ONE typed `next_action`.
    pub(crate) fn handle_question_run(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("question.run", &e);
        }
        let Some(qid) = args.get("question_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else {
            return self.reply_refusal("question.run", 201, "MissingQuestionId", "question run requires --question-id <Q-id>.", ExitCode::Usage, vec![]);
        };
        let qs = CanonicalQuestions::embedded();
        let Some(card) = qs.get(qid) else {
            return self.reply_refusal("question.run", 201, "QuestionNotFound", &format!("Unknown question card '{qid}'."), ExitCode::DomainLaw, vec![]);
        };
        let mode_letter = match self.mode {
            Mode::Gym => "G",
            Mode::Shadow => "S",
            Mode::LiveAdvisory => "L",
        };
        if !card.modes.iter().any(|m| m == mode_letter) {
            return self.reply_refusal("question.run", 305, "WorldMismatch", &format!("Question '{}' is not permitted in mode {mode_letter}.", card.id), ExitCode::Authorization, vec![]);
        }
        if card.status != "active" {
            return self.reply_refusal(
                "question.run",
                201,
                "QuestionNotActiveInM0",
                &format!("Question '{}' is declared for milestone {} and not runnable in M0.", card.id, card.milestone),
                ExitCode::DomainLaw,
                vec![],
            );
        }

        // Resolve typed slots against explicit caller overrides + declared defaults.
        let mut slot_values: BTreeMap<String, String> = BTreeMap::new();
        for slot in &card.slots {
            if let Some(v) = args.get(&slot.name).and_then(JsonValue::as_str) {
                slot_values.insert(slot.name.clone(), v.to_owned());
            } else if let Some(def) = &slot.default {
                slot_values.insert(slot.name.clone(), def.clone());
            } else if slot.required {
                return self.reply_refusal(
                    "question.run",
                    201,
                    "MissingQuestionSlot",
                    &format!("Question '{}' requires slot '{}' ({}).", card.id, slot.name, slot.kind),
                    ExitCode::Usage,
                    vec![],
                );
            }
        }

        // Pin ONE anchor cut for the entire recipe execution (mid-run appends cannot move the cut).
        let pinned_anchor = args
            .get("as_of")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| self.latest_anchor_id.clone());
        let heads_before = self.ledger.all_heads();

        let mut step_results = Vec::new();
        let mut next_action: Option<JsonValue> = None;

        for (idx, step) in card.recipe.iter().enumerate() {
            // Substitute `{slot}` bindings into step args.
            let mut step_args = BTreeMap::new();
            for (k, template) in &step.args {
                let mut val = template.clone();
                for (sn, sv) in &slot_values {
                    val = val.replace(&format!("{{{sn}}}"), sv);
                }
                if !val.contains('{') && !val.is_empty() {
                    if val == "true" {
                        step_args.insert(k.clone(), JsonValue::Bool(true));
                    } else if val == "false" {
                        step_args.insert(k.clone(), JsonValue::Bool(false));
                    } else if matches!(k.as_str(), "limit" | "report_year_min" | "report_year_max")
                        && let Ok(n) = val.parse::<u64>()
                    {
                        step_args.insert(k.clone(), JsonValue::unsigned(n));
                    } else {
                        step_args.insert(k.clone(), JsonValue::string(val));
                    }
                }
            }
            if let Some(ref anc) = pinned_anchor
                && !step_args.contains_key("as_of")
            {
                step_args.insert("as_of".into(), JsonValue::string(anc));
            }

            // STOP at the VERY FIRST prepare or record step (ZERO authority writes!).
            if matches!(step.class.as_str(), "prepare" | "record") {
                next_action = Some(JsonValue::Object(BTreeMap::from([
                    ("verb".into(), JsonValue::string(&step.verb)),
                    ("class".into(), JsonValue::string(&step.class)),
                    ("step_index".into(), JsonValue::unsigned(idx as u64)),
                    ("args".into(), JsonValue::Object(step_args)),
                    ("pinned_anchor".into(), pinned_anchor.as_ref().map_or(JsonValue::Null, JsonValue::string)),
                    ("requires_explicit_caller_invocation".into(), JsonValue::Bool(true)),
                ])));
                break;
            }

            let step_reply = self.dispatch_read_or_compute_step(session, &step.verb, &step_args);
            let step_ok = step_reply.exit == ExitCode::Ok;
            let step_env_bytes = step_reply.envelope.encode_line().unwrap_or_default();
            let step_env_json = json::parse(step_env_bytes.trim_ascii_end())
                .unwrap_or(JsonValue::Null);
            step_results.push(JsonValue::Object(BTreeMap::from([
                ("step_index".into(), JsonValue::unsigned(idx as u64)),
                ("verb".into(), JsonValue::string(&step.verb)),
                ("class".into(), JsonValue::string(&step.class)),
                ("ok".into(), JsonValue::Bool(step_ok)),
                ("exit_code".into(), JsonValue::unsigned(step_reply.exit as u64)),
                ("envelope".into(), step_env_json),
            ])));
            if !step_ok {
                break;
            }
        }

        // Verify INV-BD-048: zero authority ledger mutation occurred during question.run!
        let heads_after = self.ledger.all_heads();
        let authority_unchanged = heads_before == heads_after;

        let mut data = BTreeMap::new();
        data.insert("question_id".into(), JsonValue::string(&card.id));
        data.insert("reader".into(), JsonValue::string(&card.reader));
        data.insert("question".into(), JsonValue::string(&card.question));
        data.insert("pinned_anchor".into(), pinned_anchor.as_ref().map_or(JsonValue::Null, JsonValue::string));
        data.insert("authority_unchanged".into(), JsonValue::Bool(authority_unchanged));
        data.insert("steps_executed".into(), JsonValue::unsigned(step_results.len() as u64));
        data.insert("steps".into(), JsonValue::Array(step_results));
        data.insert("next_action".into(), next_action.unwrap_or(JsonValue::Null));
        data.insert(
            "expected_refusals".into(),
            JsonValue::Array(card.expected_refusals.iter().map(|c| JsonValue::unsigned(u64::from(*c))).collect()),
        );
        self.reply_ok(
            "question.run",
            pinned_anchor,
            data,
            format!("question run {}: authority_unchanged={authority_unchanged}", card.id),
        )
    }

    fn dispatch_read_or_compute_step(
        &mut self,
        session: &VerifiedSession,
        verb: &str,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        match verb {
            "anchor.show" => self.handle_anchor_show(session),
            "anchor.diff" => self.handle_anchor_diff(session, args),
            "doctor.run" => self.handle_doctor(session),
            "log.show" => self.handle_log_show(session, args),
            "filing.query" => self.handle_filing_query(session, args),
            "filing.get" => self.handle_filing_get(session, args),
            "open.list" => self.handle_open_list(session, args),
            "open.show" => self.handle_open_show(session, args),
            "gate.list" => self.handle_gate_list(session, args),
            "gate.show" => self.handle_gate_show(session, args),
            "gate.check" => self.handle_gate_check(session, args),
            "obligation.list" => self.handle_obligation_list(session, args),
            #[cfg(feature = "m0")]
            "tariff.ceiling" => self.handle_tariff_ceiling(session, args),
            #[cfg(feature = "m0")]
            "ratebase.screen" => self.handle_ratebase_screen(session, args),
            #[cfg(feature = "m0")]
            "ratebase.known_answer" => self.handle_ratebase_known_answer(session, args),
            other => self.reply_refusal(
                "question.run",
                201,
                "StepUnavailable",
                &format!("Read/compute step '{other}' is not installed in this M0 service."),
                ExitCode::DomainLaw,
                vec![],
            ),
        }
    }

    /// NS-10 bare `fpline` orientation (`BD-048`): compact status + open obligations + top 3 eligible `question run` actions.
    pub(crate) fn handle_orient(&self, session: &VerifiedSession) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("orient.show", &e);
        }
        let stop = self.compute_stop_obligation();
        let probe = self.supervisor.doctor_probe();
        let health = if probe.degraded_contexts.is_empty() && !stop.open { "healthy" } else { "degraded" };
        let mode_str = match self.mode {
            Mode::Gym => "G",
            Mode::Shadow => "S",
            Mode::LiveAdvisory => "L",
        };
        let qs = CanonicalQuestions::embedded();
        let top3: Vec<JsonValue> = qs
            .cards()
            .iter()
            .filter(|c| c.status == "active" && c.milestone == "M0" && c.modes.iter().any(|m| m == mode_str))
            .take(3)
            .map(|c| {
                JsonValue::Object(BTreeMap::from([
                    ("verb".into(), JsonValue::string("question.run")),
                    ("question_id".into(), JsonValue::string(&c.id)),
                    ("question".into(), JsonValue::string(&c.question)),
                    ("cli".into(), JsonValue::string(format!("fpline question run {}", c.id))),
                ]))
            })
            .collect();
        let mut heads = BTreeMap::new();
        for (ctx, h) in self.ledger.all_heads() {
            heads.insert(ctx.as_str().to_owned(), JsonValue::unsigned(h.seq));
        }

        let mut data = BTreeMap::new();
        data.insert("mode".into(), JsonValue::string(mode_str));
        data.insert("world".into(), JsonValue::string(session.world.to_string()));
        data.insert("principal".into(), JsonValue::string(&session.principal_id));
        data.insert(
            "roles".into(),
            JsonValue::Array(session.roles.iter().map(|r| JsonValue::string(r.as_str())).collect()),
        );
        data.insert(
            "latest_anchor".into(),
            self.latest_anchor_id.as_ref().map_or(JsonValue::Null, JsonValue::string),
        );
        data.insert("health".into(), JsonValue::string(health));
        data.insert("open_obligations".into(), JsonValue::unsigned(u64::from(stop.open)));
        data.insert("context_heads".into(), JsonValue::Object(heads));
        data.insert("next_actions".into(), JsonValue::Array(top3));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "orient.show",
            anchor,
            data,
            format!(
                "franken_pipelines ({mode_str}) principal={} world={} health={health} open_obligations={}",
                session.principal_id, session.world, u64::from(stop.open)
            ),
        )
    }

    /// Daemon-side `survey.source.harvest` (`BD-953`): strictly ZERO outbound network I/O in `ProcessRole::Daemon`.
    /// Inspects committed `CELL-SRC` `HarvestRun` receipts (`OperatorRead`) or stages a validated harvest plan
    /// for `fplined --role harvester` (`Harvester` role).
    pub(crate) fn handle_survey_source_harvest(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        let stage_mode = optional_bool_arg(args, "stage", false).unwrap_or(false)
            || args.get("endpoint").and_then(JsonValue::as_str).is_some();

        if stage_mode {
            if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::Harvester) {
                return self.reply_auth_err("survey.source.harvest", &e);
            }
            let Some(source_key) = args.get("source_key").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else {
                return self.reply_refusal("survey.source.harvest", 201, "MissingSourceKey", "staging requires --source-key.", ExitCode::Usage, vec![]);
            };
            let Some(endpoint) = args.get("endpoint").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else {
                return self.reply_refusal("survey.source.harvest", 201, "MissingEndpoint", "staging requires --endpoint.", ExitCode::Usage, vec![]);
            };
            let host_class = args.get("host_class").and_then(JsonValue::as_str).unwrap_or("federal_bulk");
            if host_class == "ebb" {
                return self.reply_refusal("survey.source.harvest", 340, "TermsUnresolved", "OPEN-EBB-HARVEST default forbids staging EBB harvest plans.", ExitCode::Authorization, vec![]);
            }
            if optional_bool_arg(args, "requires_api_key", false).unwrap_or(false) {
                return self.reply_refusal("survey.source.harvest", 340, "TermsUnresolved", "OPEN-DATA-KEY default forbids staging keyed sources.", ExitCode::Authorization, vec![]);
            }
            let now_unix = wall_clock_seconds().unwrap_or(1_751_328_000);
            let req_id = args
                .get("request_id")
                .and_then(JsonValue::as_str)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("hrq_{}", &hash(format!("{source_key}:{endpoint}:{now_unix}").as_bytes()).to_hex()[..16]));
            let plan = JsonValue::Object(BTreeMap::from([
                (
                    "items".into(),
                    JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                        ("request_id".into(), JsonValue::string(&req_id)),
                        ("source_key".into(), JsonValue::string(source_key)),
                        ("feed".into(), JsonValue::string(args.get("feed").and_then(JsonValue::as_str).unwrap_or("public.feed"))),
                        ("endpoint".into(), JsonValue::string(endpoint)),
                        ("host_class".into(), JsonValue::string(host_class)),
                        ("requires_api_key".into(), JsonValue::Bool(false)),
                        ("terms_resolved".into(), JsonValue::Bool(optional_bool_arg(args, "terms_resolved", false).unwrap_or(false))),
                        ("terms_reviewed_at_unix".into(), JsonValue::Number(now_unix.to_string())),
                        ("robots_disallowed".into(), JsonValue::Bool(false)),
                    ]))]),
                ),
            ]));
            let bytes = match json::encode(&plan) {
                Ok(b) => b,
                Err(e) => return self.reply_refusal("survey.source.harvest", 500, "EncodeFailed", &e.to_string(), ExitCode::FoundationIo, vec![]),
            };
            let pending_dir = self.data_dir.join("harvester").join("pending_plans");
            let _ = fs::create_dir_all(&pending_dir);
            let filename = format!("{req_id}.json");
            let mut fs_impl = OsDurableFs::default();
            if let Err(e) = publish_durable_with_fs(
                &mut fs_impl,
                &pending_dir,
                &filename,
                &bytes,
                IntegrityCheck::Blake3(hash(&bytes)),
                DurabilityClass::Durable,
                false,
            ) {
                return self.reply_refusal("survey.source.harvest", 500, "StageWriteFailed", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
            let mut data = BTreeMap::new();
            data.insert("staged".into(), JsonValue::Bool(true));
            data.insert("daemon_outbound_network".into(), JsonValue::Bool(false));
            data.insert("request_id".into(), JsonValue::string(&req_id));
            data.insert("plan_file".into(), JsonValue::string(pending_dir.join(&filename).display().to_string()));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok(
                "survey.source.harvest",
                anchor,
                data,
                format!("staged harvest plan {req_id} for fplined --role harvester (zero daemon outbound network)"),
            );
        }

        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err("survey.source.harvest", &e);
        }
        let filter_source = optional_opt_str_arg(args, "source_key").ok().flatten();
        let mut receipts = Vec::new();
        for batch in self.ledger.batches_for(ContextId::CellSrc) {
            for delta in &batch.deltas {
                if delta.kind != "harvest.run" {
                    continue;
                }
                if filter_source.as_deref().is_some_and(|s| delta.subject != s) {
                    continue;
                }
                if let Ok(JsonValue::Object(mut map)) = json::parse(&delta.payload) {
                    map.insert("cell_src_seq".into(), JsonValue::unsigned(batch.seq));
                    receipts.push(JsonValue::Object(map));
                }
            }
        }
        let mut data = BTreeMap::new();
        data.insert("daemon_outbound_network".into(), JsonValue::Bool(false));
        data.insert("receipt_count".into(), JsonValue::unsigned(receipts.len() as u64));
        data.insert("receipts".into(), JsonValue::Array(receipts));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "survey.source.harvest",
            anchor,
            data,
            "survey source harvest status (zero daemon outbound network)".to_string(),
        )
    }
}

fn question_card_summary(c: &QuestionCard) -> JsonValue {
    JsonValue::Object(BTreeMap::from([
        ("id".into(), JsonValue::string(&c.id)),
        ("reader".into(), JsonValue::string(&c.reader)),
        ("question".into(), JsonValue::string(&c.question)),
        ("milestone".into(), JsonValue::string(&c.milestone)),
        ("status".into(), JsonValue::string(&c.status)),
        ("fixture".into(), JsonValue::string(&c.fixture)),
        ("modes".into(), JsonValue::Array(c.modes.iter().map(JsonValue::string).collect())),
    ]))
}

fn question_card_full(c: &QuestionCard) -> JsonValue {
    let slots = c.slots.iter().map(|s| {
        JsonValue::Object(BTreeMap::from([
            ("name".into(), JsonValue::string(&s.name)),
            ("kind".into(), JsonValue::string(&s.kind)),
            ("required".into(), JsonValue::Bool(s.required)),
            ("default".into(), s.default.as_ref().map_or(JsonValue::Null, JsonValue::string)),
        ]))
    }).collect();
    let recipe = c.recipe.iter().map(|st| {
        JsonValue::Object(BTreeMap::from([
            ("verb".into(), JsonValue::string(&st.verb)),
            ("class".into(), JsonValue::string(&st.class)),
            ("page_limit".into(), JsonValue::unsigned(u64::from(st.page_limit))),
        ]))
    }).collect();
    JsonValue::Object(BTreeMap::from([
        ("id".into(), JsonValue::string(&c.id)),
        ("reader".into(), JsonValue::string(&c.reader)),
        ("question".into(), JsonValue::string(&c.question)),
        ("slots".into(), JsonValue::Array(slots)),
        ("modes".into(), JsonValue::Array(c.modes.iter().map(JsonValue::string).collect())),
        ("recipe".into(), JsonValue::Array(recipe)),
        ("answer_fields".into(), JsonValue::Array(c.answer_fields.iter().map(JsonValue::string).collect())),
        ("expected_refusals".into(), JsonValue::Array(c.expected_refusals.iter().map(|r| JsonValue::unsigned(u64::from(*r))).collect())),
        ("owner".into(), JsonValue::string(&c.owner)),
        ("milestone".into(), JsonValue::string(&c.milestone)),
        ("fixture".into(), JsonValue::string(&c.fixture)),
        ("status".into(), JsonValue::string(&c.status)),
    ]))
}
