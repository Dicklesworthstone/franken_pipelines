use fpline_verbs::{CanonicalRefusals, Registry};
use fpline_verbs::StackSnapshot as Snapshot;
use fpline_verbs::wire::{JsonValue, json};
use fpline_verbs::{
    Argument, ArgumentKind, CommandBinding, InputContract, OutputSchema, SurfaceCatalog,
};
use std::collections::BTreeMap;

const VERBS: &str = include_str!("../catalog/verbs.toml");
const SCHEMA: &[u8] = include_bytes!("../catalog/stack-show.schema.json");
pub const VERB: &str = "stack.show";

pub type StackShowFn = fn(&Snapshot, Option<&str>) -> Option<BTreeMap<String, JsonValue>>;

#[derive(Clone, Copy)]
pub enum Handler {
    OfflineStackShow(StackShowFn),
    Daemon,
}

fn str_arg(name: &str, description: &str, required: bool) -> Argument {
    Argument {
        name: name.into(),
        kind: ArgumentKind::String,
        description: description.into(),
        unit: None,
        basis: None,
        required,
        position: None,
    }
}

fn num_arg(name: &str, description: &str, required: bool) -> Argument {
    Argument {
        name: name.into(),
        kind: ArgumentKind::Number,
        description: description.into(),
        unit: None,
        basis: None,
        required,
        position: None,
    }
}

fn bool_arg(name: &str, description: &str) -> Argument {
    Argument {
        name: name.into(),
        kind: ArgumentKind::Boolean,
        description: description.into(),
        unit: None,
        basis: None,
        required: false,
        position: None,
    }
}

fn array_arg(name: &str, description: &str) -> Argument {
    Argument {
        name: name.into(),
        kind: ArgumentKind::Array,
        description: description.into(),
        unit: None,
        basis: None,
        required: false,
        position: None,
    }
}

fn object_arg(name: &str, description: &str) -> Argument {
    Argument {
        name: name.into(),
        kind: ArgumentKind::Object,
        description: description.into(),
        unit: None,
        basis: None,
        required: false,
        position: None,
    }
}

fn daemon_output_schema(id: &str, title: &str) -> OutputSchema {
    OutputSchema {
        id: id.into(),
        document: JsonValue::Object(BTreeMap::from([
            ("$schema".into(), JsonValue::string("https://json-schema.org/draft/2020-12/schema")),
            ("$id".into(), JsonValue::string(id)),
            ("title".into(), JsonValue::string(title)),
            ("type".into(), JsonValue::string("object")),
        ])),
    }
}

pub fn build(snapshot: &Snapshot) -> Result<SurfaceCatalog<Handler>, Box<dyn std::error::Error>> {
    let verbs = Registry::load("offline-verbs.toml", VERBS)?;
    let refusals_toml = CanonicalRefusals::embedded().to_runtime_refusal_toml();
    let refusals = Registry::load("registries/refusals.toml", &refusals_toml)?;

    let mut bindings = vec![CommandBinding {
        verb_id: VERB.into(),
        handler_id: "stack_show".into(),
        description: "Inspect foundation policy pins from the binary's public build-time snapshot.".into(),
        input: InputContract {
            id: "urn:fpline:stack.show:input:1".into(),
            arguments: vec![Argument {
                name: "row".into(),
                kind: ArgumentKind::StringEnum(snapshot.ids()),
                description: "Foundation row ID. Omit to list all public rows.".into(),
                unit: None,
                basis: None,
                required: false,
                position: None,
            }],
        },
        workflow_ref: false,
        prepare_stage: None,
    }];
    let mut outputs = vec![OutputSchema {
        id: "urn:fpline:stack.show:output:1".into(),
        document: json::parse(SCHEMA)?,
    }];
    let mut handlers = BTreeMap::from([(
        "stack_show".into(),
        Handler::OfflineStackShow(Snapshot::show),
    )]);

    let mut add_daemon = |verb_id: &'static str,
                          handler_id: &'static str,
                          description: &str,
                          arguments: Vec<Argument>,
                          prepare_stage: Option<&str>| {
        let input_id = format!("urn:fpline:{verb_id}:input:1");
        let output_id = format!("urn:fpline:{verb_id}:output:1");
        bindings.push(CommandBinding {
            verb_id: verb_id.into(),
            handler_id: handler_id.into(),
            description: description.into(),
            input: InputContract {
                id: input_id,
                arguments,
            },
            workflow_ref: false,
            prepare_stage: prepare_stage.map(ToOwned::to_owned),
        });
        outputs.push(daemon_output_schema(&output_id, description));
        handlers.insert(handler_id.into(), Handler::Daemon);
    };

    add_daemon(
        "doctor.run",
        "doctor_run",
        "Run live daemon diagnostics across all 10 ledger contexts, CAS, projection digest drift check, authz role catalog, and stack lock (optional RepairAdmin projection rebuild).",
        vec![
            bool_arg("rebuild_projections", "Rebuild projections from ledger genesis and verify digest parity (requires RepairAdmin)."),
        ],
        None,
    );
    add_daemon(
        "stack.verify",
        "stack_verify",
        "Verify the embedded franken-stack.lock BLAKE3 digest against the running daemon and optional pinned expected_digest (BD-022/BD-045).",
        vec![str_arg("expected_digest", "Optional pinned 64-hex BLAKE3 digest for franken-stack.lock.", false)],
        None,
    );
    add_daemon(
        "filing.get",
        "filing_get",
        "Look up a filing fact by fact_id at a pinned anchor cut or CELL-FIL vintage.",
        vec![
            str_arg("fact_id", "Filing fact identifier.", true),
            str_arg("as_of", "Anchor ID cut.", false),
            str_arg("vintage", "Positive CELL-FIL sequence or latest-at-cut.", false),
        ],
        None,
    );
    add_daemon(
        "tariff.ceiling.run",
        "tariff_ceiling_run",
        "Compute an exact 18 CFR 342.3 oil-index ceiling.",
        vec![
            str_arg("prior_units", "Prior ceiling in hundredths of a cent (direct mode).", false),
            str_arg("multiplier_millionths", "Published FERC multiplier in millionths (direct mode).", false),
            str_arg("index_year", "Optional integer oil-index calendar year for 1 July window metadata.", false),
            str_arg("utc_offset_seconds", "Optional signed 32-bit UTC offset seconds (requires index_year; defaults to 0).", false),
            str_arg("movement_id", "Admitted CELL-FIL movement spec subject for fpline-tariff::movement::assess_movement.", false),
            str_arg("rollover_id", "Admitted CELL-FIL rollover inventory spec subject for fpline-tariff::rollover.", false),
            str_arg("policy_id", "Admitted CELL-FIL disclosure policy subject (required with movement_id or rollover_id).", false),
            str_arg("cut_unix_secs", "Explicit integer UTC Unix seconds knowledge cut (required with movement_id or rollover_id).", false),
            str_arg("evaluated_at_unix_secs", "Optional integer UTC Unix seconds evaluation timestamp (defaults to cut_unix_secs).", false),
            str_arg("as_of", "Optional published anchor ID capping CELL-FIL witness replay.", false),
            str_arg("purpose", "Optional disclosure purpose label (defaults to analysis).", false),
            array_arg("reconcile_movement_ids", "Optional admitted movement spec IDs to reconcile against rollover_id."),
            object_arg("disclosure_use", "Optional disclosure venue, form, and declared source-rights usage."),
        ],
        None,
    );
    add_daemon(
        "ratebase.screen.run",
        "ratebase_screen_run",
        "Run an M0 Ratebase screen recipe (ceiling|pct|kahn|keystone|census|rev_cos|page700|cos_cohort|ror_interval|rm26_6|boundary_coverage|ecollection_feed|cross_schedule_fuel|multiplier_notice|workpaper_kahn|lineage_kahn|tariff_pct|forecast_score|rm26_report|crosswalk_candidates|crosswalk_em).",
        vec![
            str_arg("recipe", "Screen recipe name (one of 21 M0 recipes).", false),
            bool_arg("require_complete", "Refuse 270 when required operands are missing."),
            bool_arg("rank", "Request a rank from the ROR screen."),
            bool_arg("panel", "Run full multi-year panel reconciliation (keystone)."),
            str_arg("comparison_median", "Optional exact comparison for a rank refusal diagnostic.", false),
            str_arg("mapping_id", "Admitted CELL-FIL mapping/plan subject for live witness screens.", false),
            str_arg("rules_id", "Admitted CELL-FIL rules subject (page700/cross_schedule_fuel/multiplier_notice).", false),
            str_arg("cohort_id", "Admitted CELL-FIL cohort subject (cos_cohort).", false),
            str_arg("workpaper_id", "Admitted CELL-FIL workpaper subject (workpaper_kahn/lineage_kahn).", false),
            str_arg("oracle_id", "Admitted CELL-FIL KahnOracle subject (workpaper_kahn).", false),
            str_arg("census_id", "Admitted CELL-FIL Page520Snapshot census subject (census).", false),
            str_arg("panel_id", "Admitted CELL-FIL Page520Snapshot comparison baseline subject (census).", false),
            str_arg("manifest_id", "Admitted CELL-FIL WorkpaperManifest subject (workpaper_kahn/KA-RB-01).", false),
            str_arg("workbook_hex", "Optional hex-encoded raw workbook bytes for WorkpaperManifest verification.", false),
            str_arg("rm26_report_json", "RM26-6 report JSON payload or file for rm26_report.", false),
            str_arg("crosswalk_json", "Crosswalk entity/candidate JSON payload or file for crosswalk_candidates/crosswalk_em.", false),
            str_arg("policy_id", "Admitted CELL-FIL disclosure policy subject (required with witness-backed recipes).", false),
            str_arg("cut_unix_secs", "Explicit integer UTC Unix seconds knowledge cut.", false),
            str_arg("evaluated_at_unix_secs", "Optional integer UTC Unix seconds evaluation timestamp.", false),
            num_arg("year", "Optional 4-digit report year filter.", false),
            str_arg("as_of", "Optional published anchor ID capping CELL-FIL witness replay.", false),
            str_arg("purpose", "Optional disclosure purpose label (defaults to analysis).", false),
            object_arg("request", "Structured JSON request payload (--request-json / --request-file, e.g. forecast_score)."),
            object_arg("disclosure_use", "Optional disclosure venue, form, and declared source-rights usage."),
        ],
        None,
    );
    add_daemon(
        "ratebase.screen.register",
        "ratebase_screen_register",
        "Record a screen result at an anchor cut in CAS and CELL-SCR.",
        vec![
            str_arg("recipe", "Screen recipe name.", false),
            str_arg("company_id", "Company CID.", true),
            num_arg("year", "Four-digit screen filing year (1900..=9999).", true),
            str_arg("as_of", "Anchor ID cut.", false),
            str_arg("expect_anchor", "Anchor supplying the expected CELL-SCR write head.", false),
        ],
        None,
    );
    add_daemon(
        "ratebase.known-answer.run",
        "ratebase_known_answer_run",
        "Run a known-answer verification harness (KA-RB-01|KA-RB-01R|KA-RB-02|KA-RB-03|KA-RB-04|KA-RB-GAS).",
        vec![
            str_arg("ka_id", "Known-answer identifier (KA-RB-01|KA-RB-01R|KA-RB-02|KA-RB-03|KA-RB-04|KA-RB-GAS).", true),
            str_arg("oracle", "Optional pinned oracle identifier (e.g. rm26-6-final-order|nopr|2021-index|p700-oil-2024|p520-gas-2024).", false),
            num_arg("index_year", "Optional oil-index year (e.g. 2026).", false),
            str_arg("manifest_id", "Optional admitted CELL-FIL WorkpaperManifest subject for KA-RB-01 comparison.", false),
            str_arg("mapping_id", "Optional admitted CELL-FIL witness subject for live KA-RB evaluation.", false),
            str_arg("policy_id", "Optional admitted CELL-FIL disclosure policy subject.", false),
            str_arg("cut_unix_secs", "Optional integer UTC Unix seconds knowledge cut.", false),
            str_arg("as_of", "Optional published anchor ID capping witness replay.", false),
        ],
        None,
    );
    add_daemon(
        "packet.prepare",
        "packet_prepare",
        "Assemble an anchor-pinned, wording-lint-checked Ratebase evidence packet in CAS and CELL-SCR.",
        vec![
            str_arg("kind", "Packet kind (ratebase).", false),
            str_arg("company_id", "CID bound to the committed screen.", true),
            str_arg("screen_ref", "Committed CELL-SCR rsc_ reference. In the examples, substitute the registration's data.screen_id in both --screen and --key.", true),
            str_arg("expect_anchor", "Anchor supplying the expected CELL-SCR write head.", false),
        ],
        Some("prepare"),
    );
    add_daemon(
        "open.list",
        "open_list",
        "List OPEN queue items with filtering, milestone sort, and CELL-DEC resolution status.",
        vec![
            bool_arg("owner", "Filter to owner-owned items."),
            str_arg("blocking", "Filter by blocking milestone (e.g. M0). ", false),
            str_arg("status", "Filter by effective status (open|partial|resolved).", false),
            str_arg("as_of", "Anchor ID cut.", false),
            str_arg("as_of_date", "ISO date for decision expiry evaluation.", false),
        ],
        None,
    );
    add_daemon(
        "open.show",
        "open_show",
        "Inspect a single OPEN item or alias and its CELL-DEC decision history.",
        vec![
            str_arg("open_id", "OPEN identifier or alias.", true),
            str_arg("as_of", "Anchor ID cut.", false),
            str_arg("as_of_date", "ISO date for decision expiry evaluation.", false),
        ],
        None,
    );
    add_daemon(
        "open.resolve",
        "open_resolve",
        "Record an interactive owner decision (odr_) into CELL-DEC.",
        vec![
            str_arg("open_id", "OPEN identifier or alias.", true),
            str_arg("decision", "Decision prose.", true),
            str_arg("evidence", "Comma-separated 64-hex evidence digests.", true),
            str_arg("decided_at", "ISO YYYY-MM-DD or UTC timestamp.", false),
            str_arg("scope", "Optional partial decision scope.", false),
            str_arg("expires_at", "Optional ISO expiry date.", false),
        ],
        None,
    );
    add_daemon(
        "log.show",
        "log_show",
        "Inspect committed ledger records for a context cell.",
        vec![str_arg("context", "Context cell ID (e.g. CELL-FIL, CELL-DEC).", false)],
        None,
    );
    add_daemon(
        "log.verify",
        "log_verify",
        "Verify ledger segment integrity (F2) for a context cell.",
        vec![str_arg("context", "Context cell ID.", false)],
        None,
    );
    add_daemon(
        "anchor.show",
        "anchor_show",
        "Inspect the latest or named FMT-ANCHOR-1 anchor.",
        vec![
            str_arg("anchor", "Optional anchor ID.", false),
            bool_arg("latest", "Inspect the latest published anchor (mutually exclusive with --anchor)."),
        ],
        None,
    );
    add_daemon(
        "anchor.diff",
        "anchor_diff",
        "Compare head sequences between two anchors.",
        vec![
            str_arg("from", "Start anchor ID.", true),
            str_arg("to", "End anchor ID.", true),
        ],
        None,
    );
    add_daemon(
        "repair.prepare",
        "repair_prepare",
        "Prepare a non-mutating F2 repair plan for a context segment.",
        vec![str_arg("context", "Context cell ID.", true)],
        Some("prepare"),
    );
    add_daemon(
        "repair.run",
        "repair_run",
        "Apply an approved repair plan digest (interactive admin only).",
        vec![str_arg("digest", "64-hex prepared repair plan digest.", true)],
        None,
    );
    add_daemon(
        "forecast.register",
        "forecast_register",
        "Register a nonce-blinded probabilistic forecast in CELL-FCST with full law/estimand validation (BD-038).",
        vec![
            str_arg("question_id", "Forecast question identifier.", true),
            str_arg("respondent_id", "Respondent identifier.", true),
            str_arg("law_kind", "Registered law kind (gaussian|bernoulli|interval|mixture|discrete|quantiles).", false),
            str_arg("estimand", "Forecast estimand (observable|policy_conditional).", false),
            str_arg("disclosure_search_rule", "Earliest verifiable disclosure search rule.", false),
            num_arg("target_start_unix_secs", "Target period start UTC Unix seconds.", false),
            str_arg("quantity", "Quantity label for continuous/discrete/interval laws.", false),
            str_arg("unit", "Unit label for continuous/discrete/interval laws.", false),
            str_arg("mean", "Gaussian mean value.", false),
            str_arg("std_dev", "Gaussian positive standard deviation.", false),
            str_arg("lower", "Central interval lower bound.", false),
            str_arg("upper", "Central interval upper bound.", false),
            str_arg("alpha", "Central interval alpha in (0, 1).", false),
            str_arg("event", "Binary event identifier for Bernoulli law.", false),
            str_arg("probability", "Bernoulli probability in [0, 1].", false),
            array_arg("components", "Mixture component array (--components-json / --components-file)."),
            bool_arg("nowcast", "Explicitly mark registration as a nowcast."),
        ],
        None,
    );
    add_daemon(
        "forecast.resolve",
        "forecast_resolve",
        "Open and score a registered forecast against independent time evidence and optional pinned Ed25519 trust anchors (BD-038/BD-095).",
        vec![
            str_arg("registration_id", "Forecast registration ID (fc_...).", true),
            str_arg("receipt_kind", "External receipt kind (rfc3161|transparency_log).", false),
            num_arg("receipt_unix_secs", "External receipt UTC Unix seconds.", false),
            num_arg("disclosure_unix_secs", "Earliest verifiable disclosure UTC Unix seconds.", false),
            str_arg("tsa_authority", "RFC 3161 TSA authority identifier.", false),
            str_arg("log_id", "Transparency log identifier.", false),
            num_arg("checkpoint_index", "Transparency log checkpoint leaf index.", false),
            str_arg("trust_anchor_digest", "64-hex BLAKE3 digest of pinned authority/log trust anchor.", false),
            str_arg("receipt_token_digest", "Optional 64-hex receipt token digest.", false),
            str_arg("proof_hex", "Hex-encoded RFC 3161 TSTInfo DER or FPLMKL01 Merkle/Ed25519 STH proof frame.", false),
            bool_arg("strict_receipt", "Require strict cryptographic receipt verification via pinned trust anchors."),
            str_arg("disclosure_locator", "Verifiable disclosure locator URI.", false),
            str_arg("observation_source_digest", "64-hex BLAKE3 digest of admitted observation source.", false),
            str_arg("outcome_value", "Observed numeric outcome for real-valued laws.", false),
            bool_arg("outcome_occurred", "Observed boolean outcome for Bernoulli laws."),
            str_arg("void_reason", "Explicit void reason when closing without an observation.", false),
            str_arg("correct_disposition", "Optional correction disposition when amending a prior resolution.", false),
            str_arg("correction_reason", "Reason for post-resolution correction.", false),
        ],
        None,
    );
    add_daemon(
        "cert.show",
        "cert_show",
        "Inspect an admitted M0 verification certificate.",
        vec![str_arg("cert_id", "Certificate ID (cert_...).", true)],
        None,
    );
    add_daemon(
        "gate.list",
        "gate_list",
        "List registered gates from registries/gates.toml with latest CELL-GATE outcomes.",
        vec![str_arg("milestone", "Optional milestone filter (e.g. M0).", false)],
        None,
    );
    add_daemon(
        "gate.show",
        "gate_show",
        "Show a gate specification, stages, and committed CELL-GATE witness records.",
        vec![str_arg("gate_id", "Canonical gate ID or alias.", true)],
        None,
    );
    add_daemon(
        "gate.check",
        "gate_check",
        "Evaluate milestone gate readiness using the BD-397 gate evaluator over CELL-GATE and CELL-DEC.",
        vec![
            str_arg("milestone", "Target milestone (default M0).", false),
            str_arg("commit", "Candidate commit SHA.", false),
            str_arg("profile", "BuildProfile (default m0).", false),
            str_arg("gate_id", "Optional single gate filter.", false),
        ],
        None,
    );
    add_daemon(
        "gate.run",
        "gate_run",
        "Offline deterministic rerun of a pinned CELL-GATE witness record or GATE-RB-01/GATE-RB-05/GATE-SYS-01/GATE-CORE-12 evaluator (G/S only; L->305; mismatch->614).",
        vec![
            str_arg("gate_id", "Optional canonical gate ID for evaluator runs (GATE-RB-01|GATE-RB-05|GATE-SYS-01|GATE-CORE-12).", false),
            str_arg("from_record", "Pinned CELL-GATE record ID (gtr_...) when replaying a witness record.", false),
            str_arg("expected_digest", "Optional expected 64-hex witness or CAS digest.", false),
            str_arg("commit", "Optional pinned commit SHA assertion.", false),
            str_arg("candidate_commit", "Optional candidate commit SHA (alias for commit).", false),
            str_arg("profile", "Optional pinned BuildProfile assertion.", false),
            str_arg("slot_key", "Slot key for GATE-SYS-01/M0/coverage.", false),
            str_arg("bound_slot_record_id", "Bound sys_ record ID for GATE-SYS-01/M0/coverage.", false),
            str_arg("bound_slot_version", "Bound slot version (u32) for GATE-SYS-01/M0/coverage.", false),
            str_arg("cut_anchor_id", "Cut anchor ID (anc_...) for GATE-SYS-01/M0/coverage.", false),
            str_arg("bcv_id", "Direct BD-059 bcv_ witness ID for GATE-SYS-01/M0/coverage.", false),
            str_arg("bd059_bcv_id", "Alias for bcv_id: direct BD-059 bcv_ witness ID for GATE-SYS-01/M0/coverage.", false),
            str_arg("observed_min_quarter_bps", "Observed minimum quarterly coverage in bps for GATE-SYS-01.", false),
            str_arg("b7_reference_min_bps", "Pinned B7 reference minimum coverage in bps for GATE-SYS-01.", false),
            bool_arg("includes_bd059_witness", "True only when paired with a direct BD-059 bcv_ witness."),
            str_arg("witness_digest", "64-hex BLAKE3 digest of the BD-059 coverage witness.", false),
            array_arg("policies", "JSON array of pinned FamilyReceiptPolicy entries for GATE-CORE-12 (--policies-file / --policies-json)."),
            array_arg("items", "JSON array of M0 submission/receipt items for GATE-CORE-12 (--items-file / --items-json)."),
        ],
        None,
    );
    add_daemon(
        "gate.register",
        "gate_register",
        "Register a CI gate witness (gtr_) in CAS and CELL-GATE (CI principal only).",
        vec![
            str_arg("gate_id", "Canonical gate ID or alias.", true),
            str_arg("stage", "Gate stage identifier.", false),
            str_arg("outcome", "Witness outcome (PASS|FAIL|NOT-RUN|KILL-TRIGGERED).", false),
            str_arg("claim_kind", "Claim kind (K|R|D|P|F).", false),
            str_arg("commit", "Commit SHA.", false),
            str_arg("log_digest", "Optional 64-hex testlog BLAKE3 digest.", false),
            str_arg("trace_digest", "Optional 64-hex trace BLAKE3 digest.", false),
            str_arg("measured_denominators", "Measured denominator count (default 1).", false),
        ],
        None,
    );
    add_daemon(
        "gate.decision.register",
        "gate_decision_register",
        "Record a lead-only stop/resume/continue decision (dec_) in CELL-DEC discharging OB-M0-STOP.",
        vec![
            str_arg("decision", "Decision kind (stop|resume|continue).", true),
            str_arg("cite", "Cited gtr_ gate record ID.", true),
            str_arg("reason", "Diagnosis and decision rationale.", true),
            bool_arg("lift_stop", "Request lifting feature-work stop (requires newer PASS)."),
        ],
        None,
    );
    add_daemon(
        "obligation.list",
        "obligation_list",
        "List durable obligations (including OB-M0-STOP and automaton-verified CELL-POST postings).",
        vec![bool_arg("live", "Show only currently open obligations.")],
        None,
    );
    add_daemon(
        "obligation.register",
        "obligation_register",
        "Apply a keyed automaton-validated obligation transition (BD-028) into CELL-POST.",
        vec![
            str_arg("id", "Obligation instance identifier.", true),
            str_arg("kind", "Obligation kind (OB-PIN|OB-OAC|OB-NONOTICE|OB-SEAL).", true),
            str_arg("event", "Automaton transition event (reserve|post|deadline_missed|abort).", true),
            str_arg("subject", "Optional subject identifier.", false),
            str_arg("due_label", "Optional schedule/clock label (D+3 forbidden on OB-OAC).", false),
        ],
        None,
    );
    add_daemon(
        "question.list",
        "question_list",
        "List executable reader question cards from registries/questions.toml.",
        vec![
            str_arg("reader", "Filter by reader code (AGENT|RATES|REGR|OWNER|CTRL).", false),
            str_arg("milestone", "Filter by milestone (e.g. M0).", false),
            str_arg("match", "Substring filter on question ID or prose.", false),
        ],
        None,
    );
    add_daemon(
        "question.show",
        "question_show",
        "Show typed slots, modes, recipe, and expected refusals for one question card.",
        vec![str_arg("question_id", "Question card ID (e.g. Q-RATES-02).", true)],
        None,
    );
    add_daemon(
        "question.run",
        "question_run",
        "Run read/compute steps of a question card at one pinned anchor, stopping at the first write.",
        vec![
            str_arg("question_id", "Question card ID (e.g. Q-RATES-02).", true),
            str_arg("as_of", "Optional pinned anchor ID.", false),
        ],
        None,
    );
    add_daemon(
        "world.show",
        "world_show",
        "Emit compact NS-10 world orientation with open obligations and top 3 eligible question runs.",
        vec![],
        None,
    );
    add_daemon(
        "world.explain",
        "world_explain",
        "Explain any refusal code, OPEN item, gate, question, obligation, crate, synonym, prefix, or live authority ID.",
        vec![str_arg("id", "Identifier or alias to explain.", true)],
        None,
    );
    add_daemon(
        "survey.source.check",
        "survey_source_check",
        "Dry-run §47.3 source admission via fpline-harvest::SourceCatalog::admit (or --link-check LinkCheckPlan) returning scoped plan or typed §47.12 refusal (zero network I/O).",
        vec![
            str_arg("source_key", "Source key identifier (e.g. ferc.ecollection; optional with --link-check).", false),
            object_arg("params", "Template parameters passed as repeatable --param key=value pairs."),
            bool_arg("link_check", "Emit deterministic LinkCheckPlan dry-run targets (all 3 canonical targets or filtered by --source-key)."),
        ],
        None,
    );
    add_daemon(
        "survey.source.harvest",
        "survey_source_harvest",
        "Inspect CELL-SRC harvest receipts or stage a validated plan for fplined --role harvester.",
        vec![
            str_arg("source_key", "Source key identifier.", false),
            str_arg("endpoint", "Target URL when staging a plan.", false),
            str_arg("feed", "Optional feed identifier when staging a plan.", false),
            str_arg("host_class", "Host class (defaults to federal_bulk; ebb refuses 340).", false),
            str_arg("request_id", "Unique request identifier for the staged plan.", false),
            bool_arg("terms_resolved", "True only when AccessTerms are resolved (false refuses 340)."),
            bool_arg("requires_api_key", "True when source requires an API key (refuses 340 until OPEN-DATA-KEY)."),
            bool_arg("robots_disallowed", "True when robots.txt disallows harvest (refuses 341)."),
            bool_arg("stage_plan", "Stage a plan file (requires Harvester role; daemon never opens outbound sockets)."),
        ],
        None,
    );
    add_daemon(
        "survey.source.list",
        "survey_source_list",
        "List registered §46 SourceCard entries and fail-closed terms validity from registries/sources.toml (BD-049).",
        vec![str_arg("tag", "Optional tag filter.", false)],
        None,
    );
    add_daemon(
        "survey.source.show",
        "survey_source_show",
        "Show a registered §46 SourceCard by source_key (refuses 240 NoSourceCard if absent).",
        vec![str_arg("source_key", "Source key identifier (e.g. ferc.ecollection).", true)],
        None,
    );
    add_daemon(
        "survey.terms.show",
        "survey_terms_show",
        "Show bound AccessTerms, robots evidence, OPEN rulings, and fail-closed valid flag for a source_key (BD-049).",
        vec![str_arg("source_key", "Source key identifier (e.g. ebb.alliance).", true)],
        None,
    );
    add_daemon(
        "reg.show",
        "reg_show",
        "Show exact pinned eCFR regulation text at an as-of edition preserving raw text hashes, locators, and G-TEXT untrusted-text screening (BD-066).",
        vec![
            str_arg("cite", "CFR citation (e.g. '18 CFR 342.3' or '49 CFR 192.933').", true),
            str_arg("as_of", "Required YYYY-MM-DD as-of date (omission refuses 221 VintageUnspecified).", true),
            bool_arg("reject_quarantined", "Refuse 483 PromptInjectionQuarantined if G-TEXT detects injection patterns."),
        ],
        None,
    );
    add_daemon(
        "reg.diff",
        "reg_diff",
        "Diff two pinned eCFR editions (default) or two FERC eTariff XML exports (--kind etariff) preserving raw/text SHA-256 digests and locators (BD-066).",
        vec![
            str_arg("kind", "Diff kind: ecfr (default) or etariff.", false),
            str_arg("cite", "CFR citation (required for ecfr diff, e.g. '18 CFR 342.3').", false),
            str_arg("from", "Baseline pinned edition date YYYY-MM-DD (ecfr diff).", false),
            str_arg("to", "Target pinned edition date YYYY-MM-DD (ecfr diff).", false),
            str_arg("before_cas", "64-hex CAS digest of baseline eTariff XML export (--kind etariff).", false),
            str_arg("after_cas", "64-hex CAS digest of target eTariff XML export (--kind etariff).", false),
            str_arg("before_xml", "Inline or --before-xml-file baseline eTariff XML (--kind etariff).", false),
            str_arg("after_xml", "Inline or --after-xml-file target eTariff XML (--kind etariff).", false),
        ],
        None,
    );
    add_daemon(
        "reg.list",
        "reg_list",
        "List pinned CFR citations from registries/reg_citations.toml (filter with --pending).",
        vec![bool_arg("pending", "Only return rows carrying regime_pending (pending NPRMs).")],
        None,
    );
    add_daemon(
        "replay.bundle.prepare",
        "replay_bundle_prepare",
        "Prepare a sealed FMT-ERB-1 evidence recovery bundle at a published anchor cut (BD-308).",
        vec![
            str_arg("anchor", "Published sealed-cut anchor ID (anc_...).", true),
            str_arg("class", "Requested replay class (integrity|decode|reproduce|reexecute).", false),
            str_arg("destination", "Optional separate failure-domain backup directory to copy and verify.", false),
            str_arg("destination_domain", "Separate failure-domain host identifier.", false),
            bool_arg("include_blinding_vault", "Include owner forecast blinding vault if present (OPEN-SUB-14)."),
        ],
        Some("erb_prepare"),
    );
    add_daemon(
        "replay.bundle.show",
        "replay_bundle_show",
        "Show a sealed FMT-ERB-1 bundle manifest, lane join, absence list, and supported replay classes (BD-308).",
        vec![str_arg("erb_id", "Bundle ID (erb_...) or 64-hex bundle digest.", true)],
        None,
    );
    add_daemon(
        "replay.bundle.verify",
        "replay_bundle_verify",
        "Verify a sealed FMT-ERB-1 bundle against bytes on a separate failure-domain destination, with optional clean-room projection rebuild check (BD-308).",
        vec![
            str_arg("erb_id", "Bundle ID (erb_...) or 64-hex bundle digest.", true),
            str_arg("destination", "Backup directory path to verify.", false),
            str_arg("destination_domain", "Separate failure-domain host identifier.", false),
            bool_arg("verify_rebuild", "Rebuild projections from bundle ledger segments into a clean temp dir and verify digest match."),
        ],
        None,
    );
    add_daemon(
        "replay.verify",
        "replay_verify",
        "Non-mutating deterministic replay verifying all 10 context segments, CAS object digests, and disposable projection rebuild at an anchor cut (G/S/L; mismatch->614).",
        vec![
            str_arg("anchor", "Optional published anchor ID cut (anc_...); defaults to latest anchor.", false),
            str_arg("expected_projection_digest", "Optional expected 64-hex rebuilt projection digest (refuses 614 on mismatch).", false),
        ],
        None,
    );
    add_daemon(
        "replay.restore.run",
        "replay_restore_run",
        "Five-step empty-host restore rebuilding projections from genesis (interactive admin only, no MCP; BD-308).",
        vec![
            str_arg("digest", "Pinned 64-hex bundle digest or erb_ ID.", true),
            str_arg("target", "Empty destination host data directory.", true),
            str_arg("source_dir", "Backup source directory holding sealed ledger/, cas/, and erb/.", false),
            str_arg("destination_domain", "Recovery host domain identifier.", false),
        ],
        None,
    );

    add_daemon(
        "survey.raw.register",
        "survey_raw_register",
        "Authorized manual RawObject intake into CAS and CELL-SRC with §47.3 admission checks (harvester principal, S/L only; G->305; BD-049/BD-050).",
        vec![
            str_arg("source_key", "Source key identifier.", true),
            str_arg("locator", "Immutable retrieval locator URI or description.", true),
            str_arg("host_class", "Host class (defaults to federal_bulk; ebb refuses 340).", false),
            bool_arg("terms_resolved", "True only when AccessTerms are resolved (false refuses 340)."),
            bool_arg("requires_api_key", "True when source requires an API key (refuses 340 until OPEN-DATA-KEY)."),
            bool_arg("robots_disallowed", "True when robots.txt disallows intake (refuses 341)."),
            str_arg("raw_hex", "Hex-encoded raw payload (mutually exclusive with raw_text, <= 1 MiB).", false),
            str_arg("raw_text", "UTF-8 raw payload text (mutually exclusive with raw_hex, <= 1 MiB).", false),
        ],
        None,
    );
    add_daemon(
        "survey.slot.register",
        "survey_slot_register",
        "Append-only D-14 SYS slot designation (sys_) into CAS and CELL-DEC with blinded public summary (owner principal, S/L only; G->305; BD-087).",
        vec![
            str_arg("slot_key", "Logical slot history key (e.g. SYS-GAS-1 or DEMOTED-NBPL).", true),
            str_arg("slot", "Canonical SlotCode (SYS-GAS-1|SYS-GAS-2|SYS-HYD-1|SYS-LIQ-1|SYS-LIQ-2).", false),
            str_arg("version", "Monotonic positive version integer (v1 initial, +1 to supersede).", true),
            str_arg("supersedes", "Exact predecessor sys_ record ID when version > 1.", false),
            str_arg("slot_state", "Slot state (active|provisional|designated|demoted|candidate_only).", true),
            str_arg("internal_name", "Internal-only legal system name (blinded in public summary).", true),
            array_arg("internal_cids", "Optional repeatable --internal-cid company identifiers (blinded in public summary)."),
            str_arg("decision_class", "Decision class (e.g. D-14).", true),
            array_arg("attached_opens", "Optional repeatable --attached-open OPEN item identifiers."),
            str_arg("cut_anchor_id", "Published anchor ID cut (defaults to latest daemon anchor).", false),
            str_arg("notes", "Optional operator notes.", false),
            str_arg("evidence_json", "JSON object describing SlotEvidence (gas_boundary_rule1|manufactured_hydraulic|liquids_monthly_rule3).", true),
        ],
        None,
    );
    add_daemon(
        "time.gasday.show",
        "time_gasday_show",
        "Resolve a deterministic NAESB 09:00 Central reference gas day (23/24/25h) using the pinned IANA 2026c America/Chicago TZif snapshot (BD-016).",
        vec![
            str_arg("date", "Civil gas day date in YYYY-MM-DD format.", true),
            str_arg("zone", "IANA zone name (defaults to pinned America/Chicago).", false),
        ],
        None,
    );
    add_daemon(
        "units.basis.list",
        "units_basis_list",
        "List exact §38.2 rational conversion constants and declared unit/basis declarations from fpline-units (BD-014).",
        vec![
            str_arg("kind", "Optional unit kind filter (e.g. energy, std_gas_volume, liq_volume, duration, power, length).", false),
        ],
        None,
    );
    add_daemon(
        "units.conversion.run",
        "units_conversion_run",
        "Perform an exact rational unit conversion without floating point, refusing implicit heating values (181), missing gas/liquid bases (180), or undeclared units (184) (BD-014).",
        vec![
            str_arg("value", "Exact signed decimal value string (no f64 rounding).", true),
            str_arg("from", "Source declared unit symbol (e.g. Dth, MMBtu, GJ, Mcf, bbl, h, s, mi, m).", true),
            str_arg("to", "Target declared unit symbol.", true),
            bool_arg("same_base", "Acknowledge identical pressure/temperature base when converting Mcf<->10^3m3 or bbl<->m3."),
        ],
        None,
    );
    add_daemon(
        "lane.show",
        "lane_show",
        "Inspect a confidentiality lane descriptor or guard_lane_show projection for a live object id without existence oracles, refusing controller-facing outputs with 408 (BD-037 / Q-CTRL-02).",
        vec![
            str_arg("id", "Named lane (public|internal|non_public_tf|ssi|<kind>:<scope>) or live object id (anc_|gtr_|dec_|cert_|raw_|sys_|odr_|pkt_|rsc_|ff_|fc_|erb_).", true),
            str_arg("venue", "Optional disclosure venue preview (public|internal|external; controller/scada refuses 408).", false),
        ],
        None,
    );
    add_daemon(
        "principal.show",
        "principal_show",
        "Inspect the authenticated caller's bound world, policy epoch, surface, UID, and role set without revealing session secrets (BD-034).",
        vec![],
        None,
    );
    add_daemon(
        "alignment.xwalk.get",
        "alignment_xwalk_get",
        "Validate a jurisdictional entity identifier, normalize a legal name, or query an admitted bitemporal CrosswalkHistory via fpline-crosswalk (BD-072).",
        vec![
            str_arg("name", "Optional legal entity name to normalize under the M0 suffix policy.", false),
            str_arg("scheme", "Identifier scheme (ferc_cid|ferc_dbf_respondent|phmsa_opid|eia176_company|cer_company_name|cer_key_point).", false),
            str_arg("identifier", "Raw entity identifier paired with --scheme.", false),
            str_arg("history_id", "Optional admitted CELL-FIL crosswalk_history subject.", false),
            str_arg("policy_id", "Disclosure policy subject (required with history_id).", false),
            str_arg("cut_unix_secs", "Knowledge cut UTC Unix seconds (required with history_id).", false),
            str_arg("valid_at_unix_secs", "Valid-time UTC Unix seconds for bitemporal crosswalk lookup.", false),
            str_arg("join_floor", "Optional minimum CrosswalkJoinFloor (verified|probable|candidate).", false),
            str_arg("as_of", "Optional published anchor ID capping witness replay.", false),
            str_arg("purpose", "Optional disclosure purpose label (defaults to analysis).", false),
            bool_arg("require_admitted", "Refuse FPLINE-REF-201 if zero admitted filing facts match."),
        ],
        None,
    );
    add_daemon(
        "alignment.xwalk.explain",
        "alignment_xwalk_explain",
        "Explain exact rational token Jaccard overlap, identifier match, or an admitted CrosswalkHistory link's evidence and join floor via fpline-crosswalk (BD-072).",
        vec![
            str_arg("left_name", "Left legal entity name (direct pair mode).", false),
            str_arg("right_name", "Right legal entity name (direct pair mode).", false),
            str_arg("left_scheme", "Optional left identifier scheme.", false),
            str_arg("left_id", "Optional left identifier.", false),
            str_arg("right_scheme", "Optional right identifier scheme.", false),
            str_arg("right_id", "Optional right identifier.", false),
            str_arg("history_id", "Optional admitted CELL-FIL crosswalk_history subject.", false),
            str_arg("link_id", "Link identifier within history_id to explain.", false),
            str_arg("policy_id", "Disclosure policy subject (required with history_id).", false),
            str_arg("cut_unix_secs", "Knowledge cut UTC Unix seconds (required with history_id).", false),
            str_arg("valid_at_unix_secs", "Valid-time UTC Unix seconds.", false),
            str_arg("join_floor", "Optional minimum CrosswalkJoinFloor.", false),
            str_arg("as_of", "Optional published anchor ID capping witness replay.", false),
            str_arg("purpose", "Optional disclosure purpose label.", false),
        ],
        None,
    );
    add_daemon(
        "stamp.draft.prepare",
        "stamp_draft_prepare",
        "Render and durably record a FERC Form 6 Page 700 draft from admitted CELL-FIL witnesses and CELL-GATE records via fpline-stamp (BD-091).",
        vec![
            str_arg("rules_id", "Admitted CELL-FIL p700 rules/spec subject.", true),
            str_arg("policy_id", "Admitted CELL-FIL disclosure policy subject.", true),
            str_arg("cut_unix_secs", "Explicit integer UTC Unix seconds knowledge cut.", true),
            str_arg("audience", "Target disclosure audience (internal|public; defaults to internal).", false),
            str_arg("as_of", "Optional published anchor ID capping CELL-FIL/CELL-GATE replay.", false),
            str_arg("purpose", "Optional disclosure purpose label (defaults to analysis).", false),
            str_arg("pipeline_label", "Optional pipeline display label (enforces FPLINE-REF-346 on public audience).", false),
            str_arg("line10_revenue_cents", "Optional exact Line 10 interstate operating revenue in USD minor cents.", false),
            str_arg("line11_barrels", "Optional Line 11 interstate barrels.", false),
            str_arg("line12_barrel_miles", "Optional Line 12 interstate barrel-miles.", false),
            str_arg("pages_600_barrels", "Optional Pages 600-601 comparison barrels.", false),
            str_arg("pages_601_barrel_miles", "Optional Pages 600-601 comparison barrel-miles.", false),
            str_arg("cer_annual_barrels", "Optional annual sum of CER throughput barrels.", false),
            bool_arg("record_identity_mismatch_as_edit_failure", "Emit failed edit check instead of refusing FPLINE-REF-798."),
            array_arg("non_gaap_labels", "Optional non-GAAP item labels (refuses FPLINE-REF-796 when non-empty)."),
            array_arg("requested_flag_assertions", "Optional flag assertion names (any D-02 flag refuses FPLINE-REF-307)."),
            array_arg("notes", "Optional authored draft notes screened by wording lint."),
            str_arg("concept_map_toml", "Optional explicit FERC XBRL concept-map TOML verified against spec concept_map_sha256.", false),
            object_arg("plug_overrides", "Optional plug map (any non-empty entry refuses FPLINE-REF-107)."),
            object_arg("expected_concepts", "Optional expected concept Clark names by Page 700 line."),
            object_arg("expected_amounts", "Optional expected filed USD minor-cent amounts by line."),
            object_arg("pct", "Optional separate PCT screen inputs (proposed_increase_pp, prior_year_minus_2/1_cos_cents)."),
            object_arg("ceiling", "Optional separate 18 CFR 343.2(c)(1) ceiling comparison record."),
            object_arg("disclosure_use", "Optional disclosure venue, form, and declared source-rights usage."),
        ],
        Some("draft"),
    );
    Ok(SurfaceCatalog::new(&verbs, &refusals, bindings, handlers, outputs)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::parse_daemon_command;
    use fpline_verbs::DocsFilter;
    use std::collections::BTreeSet;

    #[test]
    fn catalog_and_daemon_cli_flag_parity_wave26() {
        let snap = Snapshot::embedded().expect("embedded stack snapshot");
        let cat = build(&snap).expect("catalog builds cleanly");
        let raw = cat.robot_docs(DocsFilter::All).expect("robot_docs JSON");
        let parsed = json::parse(&raw).expect("parse robot_docs");
        let JsonValue::Array(verbs) = parsed.get("verbs").expect("verbs array") else {
            panic!("missing verbs array");
        };
        let mut descs = BTreeMap::new();
        let mut args_by_verb: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for v in verbs {
            let id = v.get("id").and_then(JsonValue::as_str).expect("verb id").to_owned();
            let desc = v.get("description").and_then(JsonValue::as_str).unwrap_or("").to_owned();
            let mut arg_names = BTreeSet::new();
            if let Some(JsonValue::Object(input)) = v.get("input")
                && let Some(JsonValue::Array(arr)) = input.get("arguments")
            {
                for a in arr {
                    if let Some(name) = a.get("name").and_then(JsonValue::as_str) {
                        arg_names.insert(name.to_owned());
                    }
                }
            }
            descs.insert(id.clone(), desc);
            args_by_verb.insert(id, arg_names);
        }

        for recipe in [
            "ceiling", "pct", "kahn", "keystone", "census", "rev_cos", "page700", "cos_cohort",
            "ror_interval", "rm26_6", "boundary_coverage", "ecollection_feed", "cross_schedule_fuel",
            "multiplier_notice", "workpaper_kahn", "lineage_kahn", "tariff_pct", "forecast_score",
            "rm26_report", "crosswalk_candidates", "crosswalk_em",
        ] {
            let rb_desc = descs.get("ratebase.screen.run").expect("ratebase.screen.run");
            assert!(rb_desc.contains(recipe), "missing recipe `{recipe}` in catalog description");
        }

        let cases: &[(&str, &[&str], &[&str])] = &[
            ("doctor.run", &["doctor", "run", "--rebuild-projections", "--peer-uid", "1000"], &["rebuild_projections"]),
            ("replay.bundle.verify", &["replay", "bundle", "verify", "erb_1234", "--verify-rebuild", "--peer-uid", "1000"], &["erb_id", "verify_rebuild"]),
            ("reg.show", &["reg", "show", "18 CFR 342.3", "--as-of", "2025-07-01", "--reject-quarantined", "--peer-uid", "1000"], &["cite", "as_of", "reject_quarantined"]),
            ("reg.diff", &["reg", "diff", "--kind", "etariff", "--before-xml", "<a/>", "--after-xml", "<b/>", "--peer-uid", "1000"], &["kind", "before_xml", "after_xml"]),
            ("survey.source.check", &["survey", "source", "check", "--link-check", "--peer-uid", "1000"], &["link_check"]),
            ("survey.source.harvest", &["survey", "source", "harvest", "--source-key", "ferc.ecollection", "--endpoint", "https://example.invalid/x", "--feed", "f1", "--host-class", "federal_bulk", "--request-id", "req-1", "--terms-resolved", "--stage-plan", "--peer-uid", "1000"], &["source_key", "endpoint", "feed", "host_class", "request_id", "terms_resolved", "stage_plan"]),
            ("ratebase.screen.run", &["ratebase", "screen", "run", "--recipe", "census", "--census-id", "c1", "--panel-id", "p1", "--manifest-id", "m1", "--workbook-hex", "aabb", "--rm26-report-json", "{}", "--crosswalk-json", "{}", "--request-json", "{\"mode\":\"score\"}", "--peer-uid", "1000"], &["recipe", "census_id", "panel_id", "manifest_id", "workbook_hex", "rm26_report_json", "crosswalk_json", "request"]),
            ("ratebase.known-answer.run", &["ratebase", "known-answer", "run", "KA-RB-01R", "--oracle", "nopr", "--index-year", "2026", "--manifest-id", "m1", "--peer-uid", "1000"], &["ka_id", "oracle", "index_year", "manifest_id"]),
            ("forecast.resolve", &["forecast", "resolve", "--registration-id", "fc_1", "--strict-receipt", "--proof-hex", "aa", "--log-id", "rekor-1", "--checkpoint-index", "0", "--peer-uid", "1000"], &["registration_id", "strict_receipt", "proof_hex", "log_id", "checkpoint_index"]),
            ("alignment.xwalk.get", &["alignment", "xwalk", "get", "--history-id", "xh1", "--policy-id", "pol1", "--cut-unix-secs", "1700000000", "--valid-at-unix-secs", "1700000000", "--join-floor", "verified", "--peer-uid", "1000"], &["history_id", "policy_id", "cut_unix_secs", "valid_at_unix_secs", "join_floor"]),
            ("alignment.xwalk.explain", &["alignment", "xwalk", "explain", "--history-id", "xh1", "--link-id", "lk1", "--policy-id", "pol1", "--cut-unix-secs", "1700000000", "--peer-uid", "1000"], &["history_id", "link_id", "policy_id", "cut_unix_secs"]),
        ];

        for &(catalog_verb, argv, required_keys) in cases {
            let declared = args_by_verb.get(catalog_verb).unwrap_or_else(|| panic!("missing catalog verb {catalog_verb}"));
            let inv = parse_daemon_command(argv)
                .unwrap_or_else(|e| panic!("failed parsing {argv:?}: {e}"))
                .unwrap_or_else(|| panic!("not routed as daemon command: {argv:?}"));
            for &k in required_keys {
                assert!(inv.args.contains_key(k), "parsed args for {catalog_verb} missing `{k}`");
                assert!(declared.contains(k), "catalog schema for {catalog_verb} missing `{k}`");
            }
        }
    }
}
