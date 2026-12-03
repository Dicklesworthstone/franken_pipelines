//! M0 domain-engine verb handlers wired into `ServiceNode` (`fplined`).
//!
//! Connects real finished M0 crates directly to the local Unix-socket daemon:
//! - `explain.id` (`BD-047`): refusal codes (incl. tombstones via `fpline-registry::refusal_rules`) & runtime ID prefixes
//! - `packet.prepare` (`BD-092`): anchor-pinned, wording-lint-verified Ratebase evidence packet in CAS + `CELL-SCR`
//! - `ratebase.pct` (`BD-079`/`BD-089`): exact 18 CFR 342.3/343.2 Percentage Comparison Test via `fpline-regscreen::pct`
//! - `ratebase.kahn` (`BD-076`): exact RM26-6 five-year Kahn trimmed cohort via `fpline-ratebase::kahn`
//! - `forecast.register` & `forecast.resolve` (`BD-038`/`BD-039`): blinded commitments + `CELL-FCST` + `FPLINE-REF-608` + proper scores
//! - `crosswalk.normalize` (`BD-072`): issuer identifier validation + Unicode suffix policy via `fpline-crosswalk`

use std::collections::BTreeMap;

#[cfg(feature = "m0")]
use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::{ContextId, DeltaRecord, HeadWitness};
use fpline_projection::FilingQuery;
use fpline_registry::refusal_rules::{
    CAUSE_RELATIONS, allowed_exits_for_code, owner_block_for, resolve_tombstone,
};
use fpline_registry::wording::RenderContext;
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{Instant, TimeEvidence, TimeSource};

#[cfg(feature = "m0")]
use crate::daemon::{json_u64, optional_bool_arg};
use crate::daemon::{
    ServiceNode, ServiceReply, hex_bytes, optional_opt_str_arg, optional_str_arg,
};
use crate::session::{ServiceRoleCap, VerifiedSession};

#[cfg(feature = "m0")]
pub(crate) struct StoredForecast {
    pub registration: fpline_forecast::ForecastRegistration,
    pub nonce: fpline_forecast::BlindingNonce,
    pub commitment: fpline_forecast::BlindedCommitment,
    pub resolved: bool,
    pub resolution_digest: Option<fpline_core::Digest>,
}

impl ServiceNode {
    /// `fpline explain <id>` (`BD-047`, IW-01): resolves refusal codes (including permanent tombstones
    /// such as `FPLINE-REF-381 -> 301`), runtime ID prefixes, and authorized live records.
    pub(crate) fn handle_explain_id(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("explain.id", &e);
        }
        let Some(id) = args.get("id").and_then(JsonValue::as_str) else {
            return self.reply_refusal(
                "explain.id",
                201,
                "MissingId",
                "explain requires --id <FPLINE-REF-nnn|anc_...|fc_...|cert_...|prefix>.",
                ExitCode::Usage,
                vec![],
            );
        };
        let id = id.trim();
        if id.is_empty() {
            return self.reply_refusal(
                "explain.id",
                201,
                "EmptyId",
                "explain --id must not be empty.",
                ExitCode::Usage,
                vec![],
            );
        }

        let mut data = BTreeMap::new();
        data.insert("id".into(), JsonValue::string(id));

        // 1. Refusal codes (`FPLINE-REF-nnn` or 3-digit code)
        if let Some(num_str) = id.strip_prefix("FPLINE-REF-")
            && num_str.len() == 3
            && let Ok(code) = num_str.parse::<u16>()
        {
            data.insert("kind".into(), JsonValue::string("refusal_code"));
            data.insert("code".into(), JsonValue::unsigned(u64::from(code)));
            if let Some(tomb) = resolve_tombstone(code) {
                data.insert("tombstoned".into(), JsonValue::Bool(true));
                data.insert(
                    "replacement_code".into(),
                    JsonValue::string(format!("FPLINE-REF-{:03}", tomb.replacement_code)),
                );
                data.insert("tombstone_reason".into(), JsonValue::string(tomb.reason));
            } else {
                data.insert("tombstoned".into(), JsonValue::Bool(false));
            }
            if let Some(block) = owner_block_for(code) {
                data.insert("family".into(), JsonValue::string(block.family));
                data.insert(
                    "owner_section".into(),
                    JsonValue::string(block.owner_section),
                );
            }
            let exits: Vec<JsonValue> = allowed_exits_for_code(code)
                .iter()
                .map(|&e| JsonValue::unsigned(u64::from(e)))
                .collect();
            data.insert("allowed_exits".into(), JsonValue::Array(exits));
            let parents: Vec<JsonValue> = CAUSE_RELATIONS
                .iter()
                .filter(|r| r.child_code == code)
                .map(|r| {
                    JsonValue::Object(BTreeMap::from([
                        (
                            "parent_code".into(),
                            JsonValue::string(format!("FPLINE-REF-{:03}", r.parent_code)),
                        ),
                        ("note".into(), JsonValue::string(r.note)),
                    ]))
                })
                .collect();
            data.insert("cause_parents".into(), JsonValue::Array(parents));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id}"));
        }

        // 2. Runtime prefixes (`anc_`, `fc_`, `cert_`, `ff_`, `gtr_`, `odr_`, `bcv_`, `pev_`)
        let prefix_info: Option<(&str, &str, &str)> = if id.starts_with("anc_") {
            Some(("anchor", "CELL-ALL (FMT-ANCHOR-1)", "§39.8 causal cut anchor"))
        } else if id.starts_with("fc_") {
            Some(("forecast_registration", "CELL-FCST (BD-038)", "§10.4 blinded forecast registration"))
        } else if id.starts_with("cert_") {
            Some(("certificate", "CELL-GATE", "§51 signed/verified evidence certificate"))
        } else if id.starts_with("ff_") {
            Some(("filing_fact", "CELL-FIL (BD-035)", "§47.6 vintage-keyed FilingFact"))
        } else if id.starts_with("gtr_") {
            Some(("gate_record", "CELL-GATE (BD-097)", "§51.10 authority gate record"))
        } else if id.starts_with("odr_") {
            Some(("owner_decision_record", "CELL-DEC (BD-047)", "§54.5 append-only owner decision"))
        } else if id.starts_with("bcv_") {
            Some(("boundary_coverage", "CELL-SRC (BD-059)", "D-14 rule 1 boundary coverage record"))
        } else if id.starts_with("pev_") {
            Some(("position_event", "CELL-REG (BD-088)", "regulatory ceiling/moratorium calendar event"))
        } else if id.starts_with("pkt_") {
            Some(("evidence_packet", "CELL-SCR (BD-092)", "anchor-pinned screen-only Ratebase evidence packet"))
        } else {
            None
        };

        let Some((kind, context, summary)) = prefix_info else {
            return self.reply_refusal(
                "explain.id",
                201,
                "UnknownIdPrefix",
                "Unrecognized identifier prefix; expected FPLINE-REF-nnn or registered runtime prefix.",
                ExitCode::DomainLaw,
                vec![],
            );
        };

        data.insert("kind".into(), JsonValue::string(kind));
        data.insert("owning_context".into(), JsonValue::string(context));
        data.insert("summary".into(), JsonValue::string(summary));

        // Attach live existence metadata ONLY when authorized by caller's role.
        if id.starts_with("anc_") && self.anchors.contains_key(id) {
            data.insert("found_live".into(), JsonValue::Bool(true));
        } else if id.starts_with("cert_")
            && session.roles.contains(&ServiceRoleCap::CertRead)
            && let Some(cert) = self.certificates.get(id)
        {
            data.insert("found_live".into(), JsonValue::Bool(true));
            data.insert("gate_id".into(), JsonValue::string(&cert.gate_id));
            data.insert("subject".into(), JsonValue::string(&cert.subject));
        } else {
            #[cfg(feature = "m0")]
            if id.starts_with("fc_")
                && session.roles.contains(&ServiceRoleCap::OperatorRead)
                && let Some(fc) = self.forecasts.get(id)
            {
                data.insert("found_live".into(), JsonValue::Bool(true));
                data.insert(
                    "question_id".into(),
                    JsonValue::string(&fc.registration.question_id),
                );
                data.insert(
                    "commitment_digest".into(),
                    JsonValue::string(fc.commitment.commitment_digest.to_hex()),
                );
                data.insert("resolved".into(), JsonValue::Bool(fc.resolved));
                if let Some(rd) = fc.resolution_digest {
                    data.insert("resolution_digest".into(), JsonValue::string(rd.to_hex()));
                }
            }
        }

        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("explain.id", anchor, data, format!("explain {id} ({kind})"))
    }

    /// `fpline packet prepare --kind ratebase` (`BD-092`): assembles an anchor-pinned,
    /// wording-lint-checked Ratebase evidence packet over live `ProjectionStore` facts,
    /// stores it durably in CAS (`FMT-CAS-1`), and commits a `CELL-SCR` delta.
    pub(crate) fn handle_packet_prepare(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err("packet.prepare", &e);
        }
        let kind = match optional_str_arg(args, "kind", "ratebase") {
            Ok(s) => s,
            Err(msg) => {
                return self.reply_refusal("packet.prepare", 201, "InvalidKind", msg, ExitCode::Usage, vec![]);
            }
        };
        if kind != "ratebase" {
            return self.reply_refusal(
                "packet.prepare",
                201,
                "UnsupportedPacketKind",
                "M0 packet prepare supports --kind ratebase.",
                ExitCode::Usage,
                vec![],
            );
        }
        let company_id = match optional_opt_str_arg(args, "company_id") {
            Ok(v) => v,
            Err(msg) => {
                return self.reply_refusal("packet.prepare", 201, "InvalidCompanyId", msg, ExitCode::Usage, vec![]);
            }
        };
        let summary_note = match optional_str_arg(
            args,
            "summary_note",
            "Preliminary ratebase screen assembled from admitted filing facts; screen-only evidence.",
        ) {
            Ok(s) => s,
            Err(msg) => {
                return self.reply_refusal("packet.prepare", 201, "InvalidSummaryNote", msg, ExitCode::Usage, vec![]);
            }
        };

        // Enforce unified wording lint (`BD-019` / `INV-RB-02`) before admitting packet prose!
        if let Some(ref lint) = self.wording {
            let verdict = lint.check_text(RenderContext::Ratebase, summary_note);
            if !verdict.passed {
                let first = &verdict.findings[0];
                return self.reply_refusal(
                    "packet.prepare",
                    first.refusal_code,
                    if first.refusal_code == 307 {
                        "FlagAssertion"
                    } else {
                        "BannedWording"
                    },
                    &first.replacement,
                    ExitCode::Authorization,
                    vec![first.rule_id.clone()],
                );
            }
        }

        let query = FilingQuery {
            company_id: company_id.clone(),
            ..FilingQuery::default()
        };
        let ans = match self.projection.query_filing_facts(&query) {
            Ok(a) => a,
            Err(e) => {
                let code = match e.refusal_code() {
                    Some("FPLINE-REF-540") => 540,
                    Some("FPLINE-REF-541") => 541,
                    _ => 542,
                };
                return self.reply_refusal(
                    "packet.prepare",
                    code,
                    "ProjectionUnavailable",
                    &e.to_string(),
                    ExitCode::Degraded,
                    vec![],
                );
            }
        };

        let fact_refs: Vec<JsonValue> = ans
            .value
            .iter()
            .map(|r| {
                JsonValue::Object(BTreeMap::from([
                    ("fact_id".into(), JsonValue::string(&r.fact_id)),
                    ("company_id".into(), JsonValue::string(&r.company_id)),
                    ("form_kind".into(), JsonValue::string(&r.form_kind)),
                    ("report_year".into(), JsonValue::unsigned(u64::from(r.report_year))),
                    ("amount_mantissa".into(), JsonValue::string(r.amount_mantissa.to_string())),
                    ("amount_scale".into(), JsonValue::unsigned(u64::from(r.amount_scale))),
                    ("source_cas_digest".into(), JsonValue::string(hex_bytes(&r.source_cas_digest))),
                ]))
            })
            .collect();
        let packet_obj = JsonValue::Object(BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.packet.ratebase/1")),
            ("status".into(), JsonValue::string("screen-only-internal-draft")),
            ("anchor".into(), JsonValue::string(&ans.anchor.anchor_id)),
            ("projection_digest".into(), JsonValue::string(hex_bytes(&ans.projection_digest))),
            ("prepared_by".into(), JsonValue::string(&session.principal_id)),
            ("summary_note".into(), JsonValue::string(summary_note)),
            ("fact_count".into(), JsonValue::unsigned(fact_refs.len() as u64)),
            ("facts".into(), JsonValue::Array(fact_refs)),
        ]));
        let packet_bytes = match json::encode(&packet_obj) {
            Ok(b) => b,
            Err(e) => {
                return self.reply_refusal(
                    "packet.prepare",
                    542,
                    "PacketEncodeFailed",
                    &e.to_string(),
                    ExitCode::FoundationIo,
                    vec![],
                );
            }
        };
        let (cas_manifest, _) = match self.cas.put_bytes(&packet_bytes) {
            Ok(m) => m,
            Err(e) => {
                return self.reply_refusal(
                    "packet.prepare",
                    542,
                    "CasWriteFailed",
                    &e.to_string(),
                    ExitCode::FoundationIo,
                    vec![],
                );
            }
        };
        let packet_id = format!("pkt_{}", &cas_manifest.root.to_hex()[..16]);

        let head = self.ledger.head(ContextId::CellScr);
        let ts = Instant::from_unix_seconds(1_751_328_000);
        let evidence = TimeEvidence::new(TimeSource::Filing, ts, Some(1)).expect("time evidence");
        let delta = DeltaRecord {
            subject: packet_id.clone(),
            kind: "packet.ratebase".into(),
            lane: "operator".into(),
            cas_root: Some(cas_manifest.root),
            refs: Vec::new(),
            payload: packet_bytes,
        };
        let witness = HeadWitness {
            context: ContextId::CellScr,
            subject: "*".into(),
            expected_seq: head.seq,
            expected_digest: head.digest,
        };
        let receipt = match self.ledger.append_batch(
            ContextId::CellScr,
            format!("batch-scr-{}", head.seq + 1),
            "fplined-CELL-SCR",
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => {
                return self.reply_refusal(
                    "packet.prepare",
                    542,
                    "LedgerAppendFailed",
                    &e.to_string(),
                    ExitCode::FoundationIo,
                    vec![],
                );
            }
        };
        let _ = self
            .supervisor
            .record_verified_commit(ContextId::CellScr.as_str(), receipt.seq);
        let anchor_id = match self.publish_current_anchor() {
            Ok(a) => a,
            Err(e) => {
                return self.reply_refusal(
                    "packet.prepare",
                    542,
                    "AnchorPublishFailed",
                    &e,
                    ExitCode::FoundationIo,
                    vec![],
                );
            }
        };

        let mut data = BTreeMap::new();
        data.insert("packet_id".into(), JsonValue::string(&packet_id));
        data.insert("kind".into(), JsonValue::string(kind));
        data.insert("status".into(), JsonValue::string("screen-only-internal-draft"));
        data.insert("fact_count".into(), JsonValue::unsigned(ans.value.len() as u64));
        data.insert("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        data.insert("cell_scr_seq".into(), JsonValue::unsigned(receipt.seq));
        self.reply_ok(
            "packet.prepare",
            Some(anchor_id),
            data,
            format!(
                "prepared ratebase packet {packet_id} ({} facts, cas={})",
                ans.value.len(),
                &cas_manifest.root.to_hex()[..12]
            ),
        )
    }

    /// Exact 18 CFR 342.3 / 343.2 Preliminary Percentage Comparison Test wired to `fpline-regscreen::pct::evaluate`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_ratebase_pct(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err("ratebase.pct", &e);
        }
        let draft_note = match optional_opt_str_arg(args, "draft_note") {
            Ok(v) => v,
            Err(m) => {
                return self.reply_refusal("ratebase.pct", 201, "InvalidDraftNote", m, ExitCode::Usage, vec![]);
            }
        };
        if let Some(ref lint) = self.wording
            && let Some(ref note) = draft_note
        {
            let verdict = lint.check_text(RenderContext::Ratebase, note);
            if !verdict.passed {
                let first = &verdict.findings[0];
                return self.reply_refusal(
                    "ratebase.pct",
                    first.refusal_code,
                    if first.refusal_code == 307 {
                        "FlagAssertion"
                    } else {
                        "BannedWording"
                    },
                    &first.replacement,
                    ExitCode::Authorization,
                    vec![first.rule_id.clone()],
                );
            }
        }

        let parse_opt_i128 = |key: &str| -> Result<Option<i128>, String> {
            match args.get(key) {
                None | Some(JsonValue::Null) => Ok(None),
                Some(JsonValue::String(s)) => s
                    .parse::<i128>()
                    .map(Some)
                    .map_err(|_| format!("{key} must be an exact signed i128 string")),
                Some(_) => Err(format!("{key} must be an exact signed i128 string")),
            }
        };

        let prior_rate_u = match parse_opt_i128("prior_rate_units") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("ratebase.pct", 201, "InvalidOperand", &m, ExitCode::Usage, vec![]),
        };
        let proposed_rate_u = match parse_opt_i128("proposed_rate_units") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("ratebase.pct", 201, "InvalidOperand", &m, ExitCode::Usage, vec![]),
        };
        let earlier_cos_cents = match parse_opt_i128("earlier_cos_cents") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("ratebase.pct", 201, "InvalidOperand", &m, ExitCode::Usage, vec![]),
        };
        let later_cos_cents = match parse_opt_i128("later_cos_cents") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("ratebase.pct", 201, "InvalidOperand", &m, ExitCode::Usage, vec![]),
        };

        let Ok(basis_id) = fpline_units::BasisId::new("BASE-BBL-60F-GSV") else {
            return self.reply_refusal("ratebase.pct", 180, "BasisError", "Invalid barrel basis.", ExitCode::DomainLaw, vec![]);
        };
        let make_price = |units: Option<i128>| -> Result<Option<fpline_money::Price>, String> {
            units
                .map(|u| {
                    fpline_money::Price::new(
                        fpline_money::Ccy::Usd,
                        u,
                        fpline_tariff::ceiling::CEILING_SCALE,
                        fpline_units::KindAndBasis {
                            kind: "liq_volume",
                            basis: basis_id.clone(),
                        },
                    )
                    .map_err(|e| e.to_string())
                })
                .transpose()
        };
        let prior_filed_rate = match make_price(prior_rate_u) {
            Ok(p) => p,
            Err(m) => return self.reply_refusal("ratebase.pct", 182, "InvalidPrice", &m, ExitCode::DomainLaw, vec![]),
        };
        let proposed_rate = match make_price(proposed_rate_u) {
            Ok(p) => p,
            Err(m) => return self.reply_refusal("ratebase.pct", 182, "InvalidPrice", &m, ExitCode::DomainLaw, vec![]),
        };
        let inputs = fpline_regscreen::pct::PctInputs {
            prior_filed_rate,
            proposed_rate,
            earlier_filed_cos: earlier_cos_cents.map(|c| fpline_money::Money::new(fpline_money::Ccy::Usd, c)),
            later_filed_cos: later_cos_cents.map(|c| fpline_money::Money::new(fpline_money::Ccy::Usd, c)),
        };

        let report = match fpline_regscreen::pct::evaluate(inputs) {
            Ok(r) => r,
            Err(e) => {
                return self.reply_refusal(
                    "ratebase.pct",
                    180,
                    "PctEvalFailed",
                    &e.to_string(),
                    ExitCode::DomainLaw,
                    vec![],
                );
            }
        };

        let disp_str = match report.disposition() {
            fpline_regscreen::pct::PctDisposition::BelowThreshold => "below_threshold",
            fpline_regscreen::pct::PctDisposition::AboveThreshold => "above_threshold",
            fpline_regscreen::pct::PctDisposition::Undecidable => "undecidable",
        };
        let reasons: Vec<JsonValue> = report
            .reasons()
            .iter()
            .map(|r| JsonValue::string(format!("{r:?}")))
            .collect();

        let mut data = BTreeMap::new();
        data.insert("disposition".into(), JsonValue::string(disp_str));
        data.insert(
            "threshold_pp".into(),
            JsonValue::unsigned(fpline_regscreen::pct::THRESHOLD_PERCENTAGE_POINTS as u64),
        );
        data.insert("reasons".into(), JsonValue::Array(reasons));
        data.insert(
            "function_digest".into(),
            JsonValue::string(fpline_regscreen::pct::function_digest().to_hex()),
        );
        if let Some(rc) = report.rate_change_percent() {
            data.insert("rate_change_pct_exact".into(), JsonValue::string(format!("{}/{}", rc.numerator(), rc.denominator())));
        }
        if let Some(cc) = report.cos_change_percent() {
            data.insert("cos_change_pct_exact".into(), JsonValue::string(format!("{}/{}", cc.numerator(), cc.denominator())));
        }
        if let Some(gap) = report.gap_percentage_points() {
            data.insert("gap_pp_exact".into(), JsonValue::string(format!("{}/{}", gap.numerator(), gap.denominator())));
        }
        // Attach six-place nearest-half display under an explicit RoundingRule.
        if let (Ok(rule_id), Ok(src)) = (
            fpline_core::RuleId::new("ROUND-PCT-DISPLAY-1"),
            fpline_units::Source::new("18 CFR 342.3 display", hash(b"18-cfr-342-3-display")),
        ) && let Ok(rule) =
            fpline_units::RoundingRule::new(rule_id, fpline_units::RoundingMode::HalfEven, src)
            && let Ok(disp) = report.display(&rule)
            && let Some(g) = disp.gap_percentage_points()
        {
            data.insert(
                "gap_pp_display_micro".into(),
                JsonValue::string(g.mantissa().to_string()),
            );
            data.insert("gap_pp_display".into(), JsonValue::string(g.to_string()));
        }
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "ratebase.pct",
            anchor,
            data,
            format!("ratebase pct screen: disposition={disp_str}"),
        )
    }

    /// Exact D-11 / RM26-6 five-year Kahn oil-index calculation wired to `fpline-ratebase::kahn::compute_kahn`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_ratebase_kahn(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err("ratebase.kahn", &e);
        }
        let parse_rat = |val: &JsonValue, label: &str| -> Result<fpline_units::Rational, String> {
            let Some(s) = val.as_str() else {
                return Err(format!("{label} must be an integer or 'num/den' string"));
            };
            if let Some((n_str, d_str)) = s.split_once('/') {
                let n: i128 = n_str.trim().parse().map_err(|_| format!("invalid numerator in {label}"))?;
                let d: u128 = d_str.trim().parse().map_err(|_| format!("invalid denominator in {label}"))?;
                fpline_units::Rational::new(n, d).map_err(|e| e.to_string())
            } else {
                let n: i128 = s.trim().parse().map_err(|_| format!("invalid integer in {label}"))?;
                Ok(fpline_units::Rational::from_integer(n))
            }
        };

        let Some(ppi_base_v) = args.get("ppi_base") else {
            return self.reply_refusal("ratebase.kahn", 201, "MissingPpiBase", "ratebase kahn requires ppi_base.", ExitCode::Usage, vec![]);
        };
        let Some(ppi_end_v) = args.get("ppi_end") else {
            return self.reply_refusal("ratebase.kahn", 201, "MissingPpiEnd", "ratebase kahn requires ppi_end.", ExitCode::Usage, vec![]);
        };
        let Some(JsonValue::Array(raw_rows)) = args.get("rows") else {
            return self.reply_refusal("ratebase.kahn", 201, "MissingRows", "ratebase kahn requires rows array.", ExitCode::Usage, vec![]);
        };

        let ppi_base = match parse_rat(ppi_base_v, "ppi_base") {
            Ok(r) => r,
            Err(m) => return self.reply_refusal("ratebase.kahn", 201, "InvalidPpi", &m, ExitCode::Usage, vec![]),
        };
        let ppi_end = match parse_rat(ppi_end_v, "ppi_end") {
            Ok(r) => r,
            Err(m) => return self.reply_refusal("ratebase.kahn", 201, "InvalidPpi", &m, ExitCode::Usage, vec![]),
        };

        let mut rows = Vec::with_capacity(raw_rows.len());
        for item in raw_rows {
            let Some(cid) = item.get("cid").and_then(JsonValue::as_str) else {
                return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing cid", ExitCode::Usage, vec![]);
            };
            let Some(bc_v) = item.get("base_cost") else {
                return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing base_cost", ExitCode::Usage, vec![]);
            };
            let Some(ec_v) = item.get("end_cost") else {
                return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing end_cost", ExitCode::Usage, vec![]);
            };
            let Some(bbm_v) = item.get("base_barrel_miles") else {
                return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing base_barrel_miles", ExitCode::Usage, vec![]);
            };
            let Some(ebm_v) = item.get("end_barrel_miles") else {
                return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing end_barrel_miles", ExitCode::Usage, vec![]);
            };
            let (Ok(bc), Ok(ec), Ok(bbm), Ok(ebm)) = (
                parse_rat(bc_v, "base_cost"),
                parse_rat(ec_v, "end_cost"),
                parse_rat(bbm_v, "base_barrel_miles"),
                parse_rat(ebm_v, "end_barrel_miles"),
            ) else {
                return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "invalid rational operand in Kahn row", ExitCode::Usage, vec![]);
            };
            match fpline_ratebase::kahn::KahnRow::new(cid, bc, ec, bbm, ebm) {
                Ok(r) => rows.push(r),
                Err(e) => {
                    return self.reply_refusal(
                        "ratebase.kahn",
                        101,
                        "InvalidKahnRow",
                        &e.to_string(),
                        ExitCode::DomainLaw,
                        vec![],
                    );
                }
            }
        }

        let input = match fpline_ratebase::kahn::KahnInput::new(
            rows,
            ppi_base,
            ppi_end,
            fpline_ratebase::kahn::QuantileConvention::Type7,
        ) {
            Ok(i) => i,
            Err(e) => {
                return self.reply_refusal(
                    "ratebase.kahn",
                    101,
                    "InvalidKahnInput",
                    &e.to_string(),
                    ExitCode::DomainLaw,
                    vec![],
                );
            }
        };
        let receipt = match fpline_ratebase::kahn::compute_kahn(&input) {
            Ok(r) => r,
            Err(e) => {
                return self.reply_refusal(
                    "ratebase.kahn",
                    101,
                    "KahnComputeFailed",
                    &e.to_string(),
                    ExitCode::DomainLaw,
                    vec![],
                );
            }
        };

        let mut data = BTreeMap::new();
        data.insert("eligible_count".into(), JsonValue::unsigned(receipt.eligible_count() as u64));
        data.insert("retained_count".into(), JsonValue::unsigned(receipt.retained_count() as u64));
        data.insert(
            "differential_pp".into(),
            JsonValue::string(format!("{:.12}", receipt.differential_pp().get())),
        );
        data.insert("input_digest".into(), JsonValue::string(receipt.input_digest().to_hex()));
        data.insert("function_digest".into(), JsonValue::string(receipt.function_digest().to_hex()));
        data.insert("receipt_digest".into(), JsonValue::string(receipt.digest().to_hex()));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "ratebase.kahn",
            anchor,
            data,
            format!(
                "kahn cohort {}/{} retained, differential_pp={:.6}",
                receipt.retained_count(),
                receipt.eligible_count(),
                receipt.differential_pp().get()
            ),
        )
    }

    /// `fpline forecast register` (`BD-038`): freezes a `ForecastRegistration` (`fc_...`),
    /// blinds it with 256-bit OS entropy from `OperationsRegion`, stores the commitment in CAS,
    /// and appends to `CELL-FCST` via `"fplined-CELL-FCST"`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_forecast_register(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        use std::fs::File;
        use std::io::Read;

        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err("forecast.register", &e);
        }
        let Some(question_id) = args.get("question_id").and_then(JsonValue::as_str) else {
            return self.reply_refusal("forecast.register", 201, "MissingQuestionId", "forecast register requires question_id.", ExitCode::Usage, vec![]);
        };
        let disclosure_rule = match optional_str_arg(
            args,
            "disclosure_search_rule",
            "ferc.ecollection:earliest-public-filing",
        ) {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let estimand_str = match optional_str_arg(args, "estimand", "observable") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let Some(estimand) = fpline_forecast::ForecastEstimand::parse(estimand_str) else {
            return self.reply_refusal("forecast.register", 201, "InvalidEstimand", "estimand must be observable|interventional|counterfactual.", ExitCode::Usage, vec![]);
        };
        let is_nowcast = match optional_bool_arg(args, "nowcast", false) {
            Ok(b) => b,
            Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let law_kind = match optional_str_arg(args, "law_kind", "gaussian") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };

        let parse_f64 = |key: &str| -> Result<fpline_core::CanonicalF64, String> {
            let s = args
                .get(key)
                .and_then(JsonValue::as_str)
                .ok_or_else(|| format!("{key} must be a finite decimal string"))?;
            let v: f64 = s.parse().map_err(|_| format!("{key} is not a valid f64"))?;
            fpline_core::CanonicalF64::new(v).map_err(|e| e.to_string())
        };

        let law = match law_kind {
            "gaussian" => {
                let qty = match optional_str_arg(args, "quantity", "page700_cos") {
                    Ok(s) => s,
                    Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
                };
                let unit = match optional_str_arg(args, "unit", "USD") {
                    Ok(s) => s,
                    Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
                };
                let (Ok(space), Ok(mean), Ok(std_dev)) = (
                    fpline_forecast::QuantitySpace::new(qty, unit),
                    parse_f64("mean"),
                    parse_f64("std_dev"),
                ) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "gaussian registration requires valid quantity, unit, mean, and positive std_dev.", ExitCode::Authorization, vec![]);
                };
                fpline_forecast::RegisteredLaw::Gaussian {
                    space,
                    mean,
                    std_dev,
                }
            }
            "interval" => {
                let qty = match optional_str_arg(args, "quantity", "page700_cos") {
                    Ok(s) => s,
                    Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
                };
                let unit = match optional_str_arg(args, "unit", "USD") {
                    Ok(s) => s,
                    Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
                };
                let (Ok(space), Ok(lower), Ok(upper), Ok(alpha_raw)) = (
                    fpline_forecast::QuantitySpace::new(qty, unit),
                    parse_f64("lower"),
                    parse_f64("upper"),
                    parse_f64("alpha"),
                ) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "interval registration requires valid quantity, unit, lower <= upper, and alpha in (0,1).", ExitCode::Authorization, vec![]);
                };
                let Ok(alpha) = fpline_forecast::Probability::new(alpha_raw) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "alpha must lie strictly between 0 and 1.", ExitCode::Authorization, vec![]);
                };
                fpline_forecast::RegisteredLaw::CentralInterval {
                    space,
                    lower,
                    upper,
                    alpha,
                }
            }
            "bernoulli" => {
                let ev_name = match optional_str_arg(args, "event", question_id) {
                    Ok(s) => s,
                    Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
                };
                let (Ok(event), Ok(p_raw)) = (
                    fpline_forecast::EventSpace::new(ev_name),
                    parse_f64("probability"),
                ) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "bernoulli registration requires valid event and probability in [0,1].", ExitCode::Authorization, vec![]);
                };
                let Ok(probability) = fpline_forecast::Probability::new(p_raw) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "probability must lie in [0, 1].", ExitCode::Authorization, vec![]);
                };
                fpline_forecast::RegisteredLaw::Bernoulli { event, probability }
            }
            _ => {
                return self.reply_refusal("forecast.register", 201, "InvalidLawKind", "law_kind must be gaussian|interval|bernoulli.", ExitCode::Usage, vec![]);
            }
        };

        let anchor_id = self
            .latest_anchor_id
            .clone()
            .unwrap_or_else(|| "anc_0000000000000001".to_owned());
        let reg = match fpline_forecast::ForecastRegistration::freeze(
            self.sessions.active_world().clone(),
            question_id,
            &anchor_id,
            &session.principal_id,
            estimand,
            disclosure_rule,
            law,
            vec![],
            is_nowcast,
        ) {
            Ok(r) => r,
            Err(e) => {
                return self.reply_refusal(
                    "forecast.register",
                    e.refusal_code(),
                    "ForecastRegistrationRefused",
                    &e.to_string(),
                    ExitCode::try_from(e.exit_code()).unwrap_or(ExitCode::DomainLaw),
                    vec![],
                );
            }
        };

        let mut nonce_bytes = [0u8; 32];
        if let Err(e) = File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut nonce_bytes)) {
            return self.reply_refusal(
                "forecast.register",
                542,
                "EntropyUnavailable",
                &format!("failed reading 256-bit blinding nonce from /dev/urandom: {e}"),
                ExitCode::FoundationIo,
                vec![],
            );
        }
        let Ok(nonce) = fpline_forecast::BlindingNonce::from_bytes(nonce_bytes) else {
            return self.reply_refusal("forecast.register", 542, "WeakNonce", "entropy check failed.", ExitCode::FoundationIo, vec![]);
        };
        let commitment = fpline_forecast::BlindedCommitment::commit(&reg, nonce);

        // Publish ONLY the blinded commitment to CAS + CELL-FCST (never exposing raw nonce publicly).
        let commit_doc = JsonValue::Object(BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&commitment.registration_id)),
            ("commitment_digest".into(), JsonValue::string(commitment.commitment_digest.to_hex())),
            ("anchor_id".into(), JsonValue::string(&anchor_id)),
            ("is_nowcast_at_issue".into(), JsonValue::Bool(is_nowcast)),
        ]));
        let commit_bytes = match json::encode(&commit_doc) {
            Ok(b) => b,
            Err(e) => {
                return self.reply_refusal("forecast.register", 542, "EncodeFailed", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
        };
        let (cas_manifest, _) = match self.cas.put_bytes(&commit_bytes) {
            Ok(m) => m,
            Err(e) => {
                return self.reply_refusal("forecast.register", 542, "CasWriteFailed", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
        };
        let head = self.ledger.head(ContextId::CellFcst);
        let ts = Instant::from_unix_seconds(1_751_328_000);
        let evidence = TimeEvidence::new(TimeSource::Filing, ts, Some(1)).expect("time evidence");
        let delta = DeltaRecord {
            subject: commitment.registration_id.clone(),
            kind: "forecast.commit".into(),
            lane: "operator".into(),
            cas_root: Some(cas_manifest.root),
            refs: Vec::new(),
            payload: commit_bytes,
        };
        let witness = HeadWitness {
            context: ContextId::CellFcst,
            subject: "*".into(),
            expected_seq: head.seq,
            expected_digest: head.digest,
        };
        let receipt = match self.ledger.append_batch(
            ContextId::CellFcst,
            format!("batch-fcst-{}", head.seq + 1),
            "fplined-CELL-FCST",
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => {
                return self.reply_refusal("forecast.register", 542, "LedgerAppendFailed", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
        };
        let _ = self
            .supervisor
            .record_verified_commit(ContextId::CellFcst.as_str(), receipt.seq);
        let new_anchor = match self.publish_current_anchor() {
            Ok(a) => a,
            Err(e) => {
                return self.reply_refusal("forecast.register", 542, "AnchorPublishFailed", &e, ExitCode::FoundationIo, vec![]);
            }
        };

        let reg_id = reg.registration_id.clone();
        let commit_hex = commitment.commitment_digest.to_hex();
        self.forecasts.insert(
            reg_id.clone(),
            StoredForecast {
                registration: reg,
                nonce,
                commitment,
                resolved: false,
                resolution_digest: None,
            },
        );
        if let Err(e) = self.persist_forecast_vault() {
            return self.reply_refusal(
                "forecast.register",
                542,
                "VaultPersistFailed",
                &e,
                ExitCode::FoundationIo,
                vec![],
            );
        }

        let mut data = BTreeMap::new();
        data.insert("registration_id".into(), JsonValue::string(&reg_id));
        data.insert("commitment_digest".into(), JsonValue::string(&commit_hex));
        data.insert("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        data.insert("cell_fcst_seq".into(), JsonValue::unsigned(receipt.seq));
        data.insert("is_nowcast_at_issue".into(), JsonValue::Bool(is_nowcast));
        self.reply_ok(
            "forecast.register",
            Some(new_anchor),
            data,
            format!("registered blinded forecast {reg_id} (commitment={})", &commit_hex[..12]),
        )
    }

    /// `fpline forecast resolve` (`BD-038`/`BD-039`): opens blinded commitment, enforces
    /// `FPLINE-REF-608` (`LateRegistration`, exit 7) against independent time receipt &
    /// earliest public disclosure, evaluates exact BD-039 proper scores, and appends to `CELL-FCST`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_forecast_resolve(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err("forecast.resolve", &e);
        }
        let Some(reg_id) = args.get("registration_id").and_then(JsonValue::as_str) else {
            return self.reply_refusal("forecast.resolve", 201, "MissingRegistrationId", "forecast resolve requires registration_id.", ExitCode::Usage, vec![]);
        };
        let Some(stored) = self.forecasts.get(reg_id) else {
            return self.reply_refusal("forecast.resolve", 201, "ForecastNotFound", "Unknown forecast registration_id.", ExitCode::DomainLaw, vec![]);
        };
        if stored.resolved {
            return self.reply_refusal("forecast.resolve", 560, "AlreadyResolved", "Forecast registration is already resolved.", ExitCode::Conflict, vec![]);
        }

        let Some(receipt_ts) = args.get("receipt_unix_secs").and_then(json_u64).and_then(|v| i64::try_from(v).ok()) else {
            return self.reply_refusal("forecast.resolve", 201, "MissingReceiptTime", "forecast resolve requires receipt_unix_secs.", ExitCode::Usage, vec![]);
        };
        let Some(disclosure_ts) = args.get("disclosure_unix_secs").and_then(json_u64).and_then(|v| i64::try_from(v).ok()) else {
            return self.reply_refusal("forecast.resolve", 201, "MissingDisclosureTime", "forecast resolve requires disclosure_unix_secs.", ExitCode::Usage, vec![]);
        };
        let receipt_kind_str = match optional_str_arg(args, "receipt_kind", "rfc3161_tsa") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let Some(token_hex) = args.get("receipt_token_digest").and_then(JsonValue::as_str) else {
            return self.reply_refusal(
                "forecast.resolve",
                201,
                "MissingReceiptDigest",
                "forecast resolve requires 64-hex receipt_token_digest from an independent TSA or transparency log.",
                ExitCode::Usage,
                vec![],
            );
        };
        let Ok(token_digest) = fpline_core::Digest::parse_hex(token_hex.trim()) else {
            return self.reply_refusal(
                "forecast.resolve",
                201,
                "InvalidReceiptDigest",
                "receipt_token_digest must be a 64-character hex digest.",
                ExitCode::Usage,
                vec![],
            );
        };
        let receipt_kind = match receipt_kind_str {
            "rfc3161_tsa" => {
                let tsa_id = match optional_str_arg(args, "tsa_authority", "rfc3161.tsa.verified") {
                    Ok(s) => s,
                    Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
                };
                fpline_forecast::TimeReceiptKind::Rfc3161Tsa {
                    authority_id: tsa_id.to_owned(),
                    token_digest,
                }
            }
            "transparency_log" => {
                let log_id = match optional_str_arg(args, "log_id", "tlog.public.v1") {
                    Ok(s) => s,
                    Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
                };
                let Some(checkpoint_index) = args.get("checkpoint_index").and_then(json_u64) else {
                    return self.reply_refusal(
                        "forecast.resolve",
                        201,
                        "MissingCheckpointIndex",
                        "transparency_log receipt requires checkpoint_index.",
                        ExitCode::Usage,
                        vec![],
                    );
                };
                fpline_forecast::TimeReceiptKind::TransparencyLog {
                    log_id: log_id.to_owned(),
                    checkpoint_index,
                    inclusion_proof_digest: token_digest,
                }
            }
            _ => {
                return self.reply_refusal(
                    "forecast.resolve",
                    201,
                    "InvalidReceiptKind",
                    "receipt_kind must be rfc3161_tsa|transparency_log.",
                    ExitCode::Usage,
                    vec![],
                );
            }
        };
        let locator = match optional_str_arg(args, "disclosure_locator", "ferc:elibrary:realized") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let Some(obs_hex) = args.get("observation_source_digest").and_then(JsonValue::as_str) else {
            return self.reply_refusal(
                "forecast.resolve",
                201,
                "MissingObservationDigest",
                "forecast resolve requires 64-hex observation_source_digest.",
                ExitCode::Usage,
                vec![],
            );
        };
        let Ok(observation_source_digest) = fpline_core::Digest::parse_hex(obs_hex.trim()) else {
            return self.reply_refusal(
                "forecast.resolve",
                201,
                "InvalidObservationDigest",
                "observation_source_digest must be a 64-character hex digest.",
                ExitCode::Usage,
                vec![],
            );
        };
        let void_reason = match optional_opt_str_arg(args, "void_reason") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };

        let receipt = fpline_forecast::IndependentTimeReceipt {
            commitment_digest: stored.commitment.commitment_digest,
            receipt_unix_secs: receipt_ts,
            kind: receipt_kind,
        };
        let disclosure = fpline_forecast::DisclosureEvidence {
            earliest_public_disclosure_unix_secs: disclosure_ts,
            disclosure_locator: locator.to_owned(),
            observation_source_digest,
        };

        let outcome = if void_reason.is_some() {
            None
        } else {
            match &stored.registration.law {
                fpline_forecast::RegisteredLaw::Gaussian { space, .. }
                | fpline_forecast::RegisteredLaw::CentralInterval { space, .. } => {
                    let Some(val_str) = args.get("outcome_value").and_then(JsonValue::as_str) else {
                        return self.reply_refusal("forecast.resolve", 201, "MissingOutcome", "forecast resolve requires outcome_value for real-valued law.", ExitCode::Usage, vec![]);
                    };
                    let Ok(parsed) = val_str.parse::<f64>() else {
                        return self.reply_refusal("forecast.resolve", 201, "InvalidOutcome", "outcome_value must be a finite decimal string.", ExitCode::Usage, vec![]);
                    };
                    let Ok(cf) = fpline_core::CanonicalF64::new(parsed) else {
                        return self.reply_refusal("forecast.resolve", 617, "ImproperScoringRule", "outcome_value must be finite.", ExitCode::Authorization, vec![]);
                    };
                    Some(fpline_forecast::ForecastOutcome::Real {
                        space: space.clone(),
                        value: cf,
                    })
                }
                fpline_forecast::RegisteredLaw::Bernoulli { event, .. } => {
                    let Ok(occurred) = optional_bool_arg(args, "outcome_occurred", false) else {
                        return self.reply_refusal("forecast.resolve", 201, "InvalidOutcome", "outcome_occurred must be boolean.", ExitCode::Usage, vec![]);
                    };
                    if !args.contains_key("outcome_occurred") {
                        return self.reply_refusal("forecast.resolve", 201, "MissingOutcome", "bernoulli resolve requires outcome_occurred boolean.", ExitCode::Usage, vec![]);
                    }
                    Some(fpline_forecast::ForecastOutcome::Binary {
                        event: event.clone(),
                        occurred,
                    })
                }
            }
        };

        let resolved = match fpline_forecast::resolve_forecast(
            &stored.registration,
            &stored.commitment,
            stored.nonce,
            &receipt,
            &disclosure,
            outcome.as_ref(),
            void_reason.as_deref(),
        ) {
            Ok(r) => r,
            Err(e) => {
                let code = e.refusal_code();
                let title = if code == 608 {
                    "LateRegistration"
                } else if code == 617 {
                    "ImproperScoringRule"
                } else {
                    "ForecastResolveRefused"
                };
                return self.reply_refusal(
                    "forecast.resolve",
                    code,
                    title,
                    &e.to_string(),
                    ExitCode::try_from(e.exit_code()).unwrap_or(ExitCode::Authorization),
                    vec![],
                );
            }
        };

        let mut data = BTreeMap::new();
        data.insert("registration_id".into(), JsonValue::string(&resolved.registration_id));
        data.insert("disposition".into(), JsonValue::string(resolved.disposition.as_str()));
        data.insert(
            "resolution_digest".into(),
            JsonValue::string(resolved.resolution_digest.to_hex()),
        );
        if let Some(ref s) = resolved.primary_score {
            data.insert("rule".into(), JsonValue::string(format!("{:?}", s.contract().rule())));
            data.insert(
                "primary_loss".into(),
                match s.loss().finite() {
                    Some(v) => JsonValue::string(format!("{:.12}", v.get())),
                    None => JsonValue::string("+inf"),
                },
            );
        }
        if let Some(ref s) = resolved.secondary_log_score {
            data.insert(
                "log_loss".into(),
                match s.loss().finite() {
                    Some(v) => JsonValue::string(format!("{:.12}", v.get())),
                    None => JsonValue::string("+inf"),
                },
            );
        }

        if let Some(cov) = resolved.coverage_diagnostic {
            data.insert("interval_covered".into(), JsonValue::Bool(cov.covered()));
        }

        let res_bytes = match json::encode(&JsonValue::Object(data.clone())) {
            Ok(b) => b,
            Err(e) => {
                return self.reply_refusal("forecast.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
        };
        let (cas_manifest, _) = match self.cas.put_bytes(&res_bytes) {
            Ok(m) => m,
            Err(e) => {
                return self.reply_refusal("forecast.resolve", 542, "CasWriteFailed", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
        };
        let head = self.ledger.head(ContextId::CellFcst);
        let ts = Instant::from_unix_seconds(1_751_328_000);
        let evidence = TimeEvidence::new(TimeSource::Filing, ts, Some(1)).expect("time evidence");
        let delta = DeltaRecord {
            subject: resolved.registration_id.clone(),
            kind: "forecast.resolve".into(),
            lane: "operator".into(),
            cas_root: Some(cas_manifest.root),
            refs: Vec::new(),
            payload: res_bytes,
        };
        let witness = HeadWitness {
            context: ContextId::CellFcst,
            subject: "*".into(),
            expected_seq: head.seq,
            expected_digest: head.digest,
        };
        let ledger_rec = match self.ledger.append_batch(
            ContextId::CellFcst,
            format!("batch-fcst-{}", head.seq + 1),
            "fplined-CELL-FCST",
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => {
                return self.reply_refusal("forecast.resolve", 542, "LedgerAppendFailed", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
        };
        let _ = self
            .supervisor
            .record_verified_commit(ContextId::CellFcst.as_str(), ledger_rec.seq);
        if let Some(entry) = self.forecasts.get_mut(reg_id) {
            entry.resolved = true;
            entry.resolution_digest = Some(resolved.resolution_digest);
        }
        let _ = self.persist_forecast_vault();
        let anchor_id = match self.publish_current_anchor() {
            Ok(a) => a,
            Err(e) => {
                return self.reply_refusal("forecast.resolve", 542, "AnchorPublishFailed", &e, ExitCode::FoundationIo, vec![]);
            }
        };
        data.insert("cell_fcst_seq".into(), JsonValue::unsigned(ledger_rec.seq));
        data.insert("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        self.reply_ok(
            "forecast.resolve",
            Some(anchor_id),
            data,
            format!(
                "resolved forecast {reg_id} ({})",
                resolved.disposition.as_str()
            ),
        )
    }

    /// `fpline crosswalk normalize` (`BD-072`): validates issuer identifiers (`ferc_cid`, `phmsa_opid`,
    /// `eia176_company`, `ferc_dbf_respondent`, `cer_company_name`, `cer_key_point`) and normalizes
    /// legal names through `fpline-crosswalk::normalization::NamePolicy`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_crosswalk_normalize(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err("crosswalk.normalize", &e);
        }
        let name_opt = match optional_opt_str_arg(args, "name") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("crosswalk.normalize", 201, "InvalidName", m, ExitCode::Usage, vec![]),
        };
        let scheme_opt = match optional_opt_str_arg(args, "scheme") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("crosswalk.normalize", 201, "InvalidScheme", m, ExitCode::Usage, vec![]),
        };
        let identifier_opt = match optional_opt_str_arg(args, "identifier") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("crosswalk.normalize", 201, "InvalidIdentifier", m, ExitCode::Usage, vec![]),
        };
        if name_opt.is_none() && identifier_opt.is_none() {
            return self.reply_refusal(
                "crosswalk.normalize",
                201,
                "MissingInput",
                "crosswalk normalize requires --name and/or (--scheme + --identifier).",
                ExitCode::Usage,
                vec![],
            );
        }

        let mut data = BTreeMap::new();
        if let Some(raw_name) = name_opt {
            let Ok(scope) = fpline_claim::ScopeId::parse("xwalk.m0.corporate_suffixes") else {
                return self.reply_refusal("crosswalk.normalize", 542, "PolicyError", "Invalid crosswalk scope.", ExitCode::FoundationIo, vec![]);
            };
            let policy = match fpline_crosswalk::normalization::NamePolicy::from_admitted(
                scope,
                hash(b"fpline.xwalk.m0.suffix-policy.v1"),
                [
                    "llc",
                    "l.l.c.",
                    "l.p.",
                    "lp",
                    "inc",
                    "corp",
                    "corporation",
                    "company",
                    "co",
                    "limited",
                    "ltd",
                ]
                .into_iter()
                .map(ToOwned::to_owned),
            ) {
                Ok(p) => p,
                Err(e) => {
                    return self.reply_refusal("crosswalk.normalize", 201, "PolicyError", &e.to_string(), ExitCode::DomainLaw, vec![]);
                }
            };
            match policy.normalize(&raw_name) {
                Ok(norm) => {
                    data.insert("raw_name".into(), JsonValue::string(&raw_name));
                    data.insert("normalized_name".into(), JsonValue::string(norm.as_str()));
                    data.insert("policy_digest".into(), JsonValue::string(policy.digest().to_hex()));
                    data.insert(
                        "unicode_version".into(),
                        JsonValue::string(fpline_crosswalk::normalization::UNICODE_VERSION),
                    );
                }
                Err(e) => {
                    return self.reply_refusal("crosswalk.normalize", 201, "NormalizationRefused", &e.to_string(), ExitCode::DomainLaw, vec![]);
                }
            }
        }
        if let Some(raw_id) = identifier_opt {
            let Some(scheme_str) = scheme_opt else {
                return self.reply_refusal("crosswalk.normalize", 201, "MissingScheme", "--identifier requires --scheme.", ExitCode::Usage, vec![]);
            };
            let scheme = match scheme_str.as_str() {
                "ferc_cid" => fpline_crosswalk::identity::IdentifierScheme::FercCid,
                "ferc_dbf_respondent" => fpline_crosswalk::identity::IdentifierScheme::FercDbfRespondent,
                "phmsa_opid" => fpline_crosswalk::identity::IdentifierScheme::PhmsaOpid,
                "eia176_company" => fpline_crosswalk::identity::IdentifierScheme::Eia176Company,
                "cer_company_name" => fpline_crosswalk::identity::IdentifierScheme::CerCompanyName,
                "cer_key_point" => fpline_crosswalk::identity::IdentifierScheme::CerKeyPoint,
                _ => {
                    return self.reply_refusal(
                        "crosswalk.normalize",
                        201,
                        "UnknownScheme",
                        "scheme must be ferc_cid|ferc_dbf_respondent|phmsa_opid|eia176_company|cer_company_name|cer_key_point.",
                        ExitCode::Usage,
                        vec![],
                    );
                }
            };
            match fpline_crosswalk::identity::Identifier::new(scheme, raw_id) {
                Ok(valid) => {
                    data.insert("scheme".into(), JsonValue::string(valid.scheme().as_str()));
                    data.insert("identifier".into(), JsonValue::string(valid.value()));
                    data.insert("identifier_valid".into(), JsonValue::Bool(true));
                }
                Err(e) => {
                    return self.reply_refusal(
                        "crosswalk.normalize",
                        e.refusal_code().unwrap_or(201),
                        "InvalidIdentifier",
                        &e.to_string(),
                        ExitCode::DomainLaw,
                        vec![],
                    );
                }
            }
        }

        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("crosswalk.normalize", anchor, data, "crosswalk normalize ok".into())
    }

    /// Persist private forecast reveal vault (`0o600`, atomic temp+sync+rename) under
    /// `<data_dir>/ops/forecast_vault.json`, keeping raw blinding nonces strictly outside
    /// public CAS objects and `CELL-FCST` ledger deltas.
    #[cfg(feature = "m0")]
    pub(crate) fn persist_forecast_vault(&self) -> Result<(), String> {
        use std::fs::{File, OpenOptions};
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        use std::sync::atomic::{AtomicU64, Ordering};

        static VAULT_NONCE: AtomicU64 = AtomicU64::new(1);

        let ops_dir = self.data_dir.join("ops");
        std::fs::create_dir_all(&ops_dir).map_err(|e| format!("create ops dir: {e}"))?;
        let mut items = Vec::with_capacity(self.forecasts.len());
        for stored in self.forecasts.values() {
            let reg = &stored.registration;
            let law_obj = match &reg.law {
                fpline_forecast::RegisteredLaw::Gaussian {
                    space,
                    mean,
                    std_dev,
                } => JsonValue::Object(BTreeMap::from([
                    ("kind".into(), JsonValue::string("gaussian")),
                    ("quantity".into(), JsonValue::string(space.quantity())),
                    ("unit".into(), JsonValue::string(space.unit())),
                    ("mean_bits".into(), JsonValue::string(mean.to_bits().to_string())),
                    ("std_dev_bits".into(), JsonValue::string(std_dev.to_bits().to_string())),
                ])),
                fpline_forecast::RegisteredLaw::CentralInterval {
                    space,
                    lower,
                    upper,
                    alpha,
                } => JsonValue::Object(BTreeMap::from([
                    ("kind".into(), JsonValue::string("interval")),
                    ("quantity".into(), JsonValue::string(space.quantity())),
                    ("unit".into(), JsonValue::string(space.unit())),
                    ("lower_bits".into(), JsonValue::string(lower.to_bits().to_string())),
                    ("upper_bits".into(), JsonValue::string(upper.to_bits().to_string())),
                    ("alpha_bits".into(), JsonValue::string(alpha.value().to_bits().to_string())),
                ])),
                fpline_forecast::RegisteredLaw::Bernoulli { event, probability } => {
                    JsonValue::Object(BTreeMap::from([
                        ("kind".into(), JsonValue::string("bernoulli")),
                        ("event".into(), JsonValue::string(event.id())),
                        (
                            "probability_bits".into(),
                            JsonValue::string(probability.value().to_bits().to_string()),
                        ),
                    ]))
                }
            };
            let source_digests: Vec<JsonValue> = reg
                .source_digests
                .iter()
                .map(|d| JsonValue::string(d.to_hex()))
                .collect();
            let mut obj = BTreeMap::from([
                ("registration_id".into(), JsonValue::string(&reg.registration_id)),
                ("question_id".into(), JsonValue::string(&reg.question_id)),
                ("anchor_id".into(), JsonValue::string(&reg.anchor_id)),
                ("author_principal".into(), JsonValue::string(&reg.author_principal)),
                ("estimand".into(), JsonValue::string(reg.estimand.as_str())),
                (
                    "disclosure_search_rule".into(),
                    JsonValue::string(&reg.disclosure_search_rule),
                ),
                ("law".into(), law_obj),
                ("source_digests".into(), JsonValue::Array(source_digests)),
                ("is_nowcast_at_issue".into(), JsonValue::Bool(reg.is_nowcast_at_issue)),
                ("nonce_hex".into(), JsonValue::string(hex_bytes(stored.nonce.as_bytes()))),
                (
                    "commitment_digest".into(),
                    JsonValue::string(stored.commitment.commitment_digest.to_hex()),
                ),
                ("resolved".into(), JsonValue::Bool(stored.resolved)),
            ]);
            if let Some(rd) = stored.resolution_digest {
                obj.insert("resolution_digest".into(), JsonValue::string(rd.to_hex()));
            }
            items.push(JsonValue::Object(obj));
        }
        let doc = JsonValue::Object(BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.forecast_vault/1")),
            ("entries".into(), JsonValue::Array(items)),
        ]));
        let bytes = json::encode(&doc).map_err(|e| format!("encode forecast vault: {e}"))?;
        let seq = VAULT_NONCE.fetch_add(1, Ordering::Relaxed);
        let staging = ops_dir.join(format!(
            ".forecast_vault.json.staging.{}.{seq}.tmp",
            std::process::id()
        ));
        let final_path = ops_dir.join("forecast_vault.json");
        let mut f = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&staging)
            .map_err(|e| format!("open forecast vault staging: {e}"))?;
        std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("chmod forecast vault staging: {e}"))?;
        f.write_all(&bytes)
            .and_then(|()| f.write_all(b"\n"))
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("write forecast vault staging: {e}"))?;
        drop(f);
        std::fs::rename(&staging, &final_path).map_err(|e| format!("rename forecast vault: {e}"))?;
        if let Ok(dir) = File::open(&ops_dir) {
            let _ = dir.sync_all();
        }
        Ok(())
    }

    /// Reload private forecast reveal vault on daemon startup and reconcile resolved IDs
    /// against committed `CELL-FCST` `forecast.resolve` deltas.
    #[cfg(feature = "m0")]
    pub(crate) fn reload_forecast_vault(&mut self) -> Result<(), String> {
        let path = self.data_dir.join("ops/forecast_vault.json");
        if !path.is_file() {
            return Ok(());
        }
        let raw = std::fs::read(&path).map_err(|e| format!("read forecast vault: {e}"))?;
        let val = json::parse(&raw).map_err(|e| format!("parse forecast vault: {e}"))?;
        let Some(JsonValue::Array(entries)) = val.get("entries") else {
            return Err("forecast vault missing entries array".into());
        };
        let mut resolved_in_ledger: BTreeMap<String, Option<fpline_core::Digest>> = BTreeMap::new();
        for b in self.ledger.batches_for(ContextId::CellFcst) {
            for d in &b.deltas {
                if d.kind == "forecast.resolve" {
                    let rd = json::parse(&d.payload)
                        .ok()
                        .and_then(|v| {
                            v.get("resolution_digest")
                                .and_then(JsonValue::as_str)
                                .and_then(|s| fpline_core::Digest::parse_hex(s).ok())
                        });
                    resolved_in_ledger.insert(d.subject.clone(), rd);
                }
            }
        }
        let parse_bits = |obj: &JsonValue, key: &str| -> Result<fpline_core::CanonicalF64, String> {
            let s = obj
                .get(key)
                .and_then(JsonValue::as_str)
                .ok_or_else(|| format!("vault entry missing {key}"))?;
            let bits: u64 = s.parse().map_err(|_| format!("invalid u64 bits for {key}"))?;
            fpline_core::CanonicalF64::new(f64::from_bits(bits))
                .map_err(|e| format!("invalid f64 for {key}: {e}"))
        };

        for item in entries {
            let question_id = item
                .get("question_id")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing question_id")?;
            let anchor_id = item
                .get("anchor_id")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing anchor_id")?;
            let author_principal = item
                .get("author_principal")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing author_principal")?;
            let estimand_str = item
                .get("estimand")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing estimand")?;
            let estimand = fpline_forecast::ForecastEstimand::parse(estimand_str)
                .ok_or("vault entry invalid estimand")?;
            let disclosure_rule = item
                .get("disclosure_search_rule")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing disclosure_search_rule")?;
            let is_nowcast = matches!(item.get("is_nowcast_at_issue"), Some(JsonValue::Bool(true)));
            let law_val = item.get("law").ok_or("vault entry missing law")?;
            let law_kind = law_val
                .get("kind")
                .and_then(JsonValue::as_str)
                .ok_or("vault law missing kind")?;
            let law = match law_kind {
                "gaussian" => {
                    let qty = law_val
                        .get("quantity")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault gaussian missing quantity")?;
                    let unit = law_val
                        .get("unit")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault gaussian missing unit")?;
                    let space = fpline_forecast::QuantitySpace::new(qty, unit)
                        .map_err(|e| format!("vault space: {e}"))?;
                    fpline_forecast::RegisteredLaw::Gaussian {
                        space,
                        mean: parse_bits(law_val, "mean_bits")?,
                        std_dev: parse_bits(law_val, "std_dev_bits")?,
                    }
                }
                "interval" => {
                    let qty = law_val
                        .get("quantity")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault interval missing quantity")?;
                    let unit = law_val
                        .get("unit")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault interval missing unit")?;
                    let space = fpline_forecast::QuantitySpace::new(qty, unit)
                        .map_err(|e| format!("vault space: {e}"))?;
                    let alpha = fpline_forecast::Probability::new(parse_bits(law_val, "alpha_bits")?)
                        .map_err(|e| format!("vault alpha: {e}"))?;
                    fpline_forecast::RegisteredLaw::CentralInterval {
                        space,
                        lower: parse_bits(law_val, "lower_bits")?,
                        upper: parse_bits(law_val, "upper_bits")?,
                        alpha,
                    }
                }
                "bernoulli" => {
                    let ev = law_val
                        .get("event")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault bernoulli missing event")?;
                    let event = fpline_forecast::EventSpace::new(ev)
                        .map_err(|e| format!("vault event: {e}"))?;
                    let probability =
                        fpline_forecast::Probability::new(parse_bits(law_val, "probability_bits")?)
                            .map_err(|e| format!("vault probability: {e}"))?;
                    fpline_forecast::RegisteredLaw::Bernoulli { event, probability }
                }
                _ => return Err("vault entry unknown law kind".into()),
            };
            let mut source_digests = Vec::new();
            if let Some(JsonValue::Array(arr)) = item.get("source_digests") {
                for s in arr {
                    let hex_s = s.as_str().ok_or("vault source_digest must be string")?;
                    let d = fpline_core::Digest::parse_hex(hex_s)
                        .map_err(|e| format!("vault source_digest: {e}"))?;
                    source_digests.push(d);
                }
            }
            let reg = fpline_forecast::ForecastRegistration::freeze(
                self.sessions.active_world().clone(),
                question_id,
                anchor_id,
                author_principal,
                estimand,
                disclosure_rule,
                law,
                source_digests,
                is_nowcast,
            )
            .map_err(|e| format!("vault registration: {e}"))?;
            let nonce_hex = item
                .get("nonce_hex")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing nonce_hex")?;
            let nonce_digest = fpline_core::Digest::parse_hex(nonce_hex)
                .map_err(|e| format!("vault nonce_hex: {e}"))?;
            let nonce = fpline_forecast::BlindingNonce::from_bytes(*nonce_digest.as_bytes())
                .map_err(|e| format!("vault nonce: {e}"))?;
            let commitment = fpline_forecast::BlindedCommitment::commit(&reg, nonce);
            if let Some(expected_commit) = item.get("commitment_digest").and_then(JsonValue::as_str)
                && commitment.commitment_digest.to_hex() != expected_commit
            {
                return Err(format!(
                    "forecast vault integrity failure for {}: recomputed commitment does not match stored commitment",
                    reg.registration_id
                ));
            }
            let mut resolved = matches!(item.get("resolved"), Some(JsonValue::Bool(true)));
            let mut resolution_digest = item
                .get("resolution_digest")
                .and_then(JsonValue::as_str)
                .and_then(|s| fpline_core::Digest::parse_hex(s).ok());
            if let Some(ledger_rd) = resolved_in_ledger.get(&reg.registration_id) {
                resolved = true;
                if resolution_digest.is_none() {
                    resolution_digest = *ledger_rd;
                }
            }
            self.forecasts.insert(
                reg.registration_id.clone(),
                StoredForecast {
                    registration: reg,
                    nonce,
                    commitment,
                    resolved,
                    resolution_digest,
                },
            );
        }
        Ok(())
    }
}
