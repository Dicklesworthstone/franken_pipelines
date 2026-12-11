use fpline_verbs::Registry;
use fpline_verbs::StackSnapshot as Snapshot;
use fpline_verbs::wire::{JsonValue, json};
use fpline_verbs::{
    Argument, ArgumentKind, CommandBinding, InputContract, OutputSchema, SurfaceCatalog,
};
use std::collections::BTreeMap;

const VERBS: &str = include_str!("../catalog/verbs.toml");
const REFUSALS: &str = r#"
registry = "refusals"
schema_version = 1
epoch = 1

[[refusals]]
code = 104
family = "evidence"
exit = 3
title = "NonIdentifiable"
why = "Reported cross-schedule arithmetic does not identify physical causes, LAUF behavior or pipeline capacity."
disposition = "terminal"
fix = [{ verb = "explain.id", arguments = [{ name = "id", kind = "literal", value = "FPLINE-REF-104" }] }]
retryable = false
docs = "spec:19.8.5"

[[refusals]]
code = 208
family = "evidence"
exit = 3
title = "AvailabilityLookahead"
why = "The retained filing or mapping evidence is not operationally available at the requested decision cut."
disposition = "terminal"
fix = [{ verb = "explain.id", arguments = [{ name = "id", kind = "literal", value = "FPLINE-REF-208" }] }]
retryable = false
docs = "spec:19.5"

[[refusals]]
code = 221
family = "evidence"
exit = 3
title = "VintageUnspecified"
why = "Source-extracted filing reads require an explicit vintage policy; source-derived Page 700, return and fuel calculations require latest-at-cut."
disposition = "read_or_compute"
fix = [{ verb = "explain.id", arguments = [{ name = "id", kind = "literal", value = "FPLINE-REF-221" }] }]
retryable = false
docs = "spec:19.5"

[[refusals]]
code = 270
family = "evidence"
exit = 3
title = "FilingIncomplete"
why = "Required source filing or mapping evidence is unavailable, or observed calculation inputs are incomplete under current disclosure policy."
disposition = "terminal"
fix = [{ verb = "explain.id", arguments = [{ name = "id", kind = "literal", value = "FPLINE-REF-270" }] }]
retryable = false
docs = "spec:19.5"

[[refusals]]
code = 271
family = "evidence"
exit = 3
title = "RankRefused"
why = "The interval spans a comparison median or the admitted return population is unavailable. The computed interval remains available."
disposition = "read_or_compute"
fix = [{ verb = "explain.id", arguments = [{ name = "id", kind = "literal", value = "FPLINE-REF-271" }] }]
retryable = false
docs = "spec:19.8.8"

[[refusals]]
code = 561
family = "integration"
exit = 6
title = "StaleAnchor"
why = "The expected CELL-SCR head no longer matches the current head. Refresh the write witness before retrying."
disposition = "read_or_compute"
fix = [{ verb = "log.show", arguments = [{ name = "context", kind = "literal", value = "CELL-SCR" }] }]
retryable = true
docs = "spec:44.4"
"#;
const SCHEMA: &[u8] = include_bytes!("../catalog/stack-show.schema.json");
const FORECAST_SHOW_SCHEMA: &[u8] = br##"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "urn:fpline:forecast.show:output:1",
  "title": "Authorized forecast opening and append-only history at the served anchor",
  "type": "object",
  "required": [
    "registration_id", "commitment_digest", "registration", "opening", "resolved",
    "original_resolution", "corrections", "disposition", "proof_digest",
    "cell_fcst_seq", "receipt_authentication", "effective_disposition", "counted_eligible"
  ],
  "properties": {
    "registration_id": {"type": "string"},
    "commitment_digest": {"type": "string", "pattern": "^[0-9a-f]{64}$"},
    "registration": {
      "type": "object",
      "description": "Frozen named registration, visible only to its author or an authorized repair administrator."
    },
    "opening": {
      "type": "object",
      "required": ["canonical_record_hex", "nonce_hex"],
      "properties": {
        "canonical_record_hex": {"type": "string"},
        "nonce_hex": {"type": "string", "pattern": "^[0-9a-f]{64}$"}
      }
    },
    "resolved": {"type": "boolean"},
    "original_resolution": {
      "type": ["object", "null"],
      "description": "Original retained resolution evidence and immutable score, or null before resolution."
    },
    "corrections": {
      "type": "array",
      "items": {"type": "object"},
      "description": "Append-only eligibility corrections visible at the requested cut, in ledger order."
    },
    "disposition": {
      "type": "string",
      "enum": ["unresolved", "counted", "nowcast", "void", "withheld", "uncounted"]
    },
    "proof_digest": {
      "type": ["string", "null"],
      "description": "Current proof predecessor for a correction; null before resolution."
    },
    "cell_fcst_seq": {"type": "integer", "minimum": 0},
    "receipt_authentication": {"enum": ["not_verified", "timing_verified", "independently_verified"]},
    "effective_disposition": {"enum": ["unresolved", "counted", "nowcast", "void", "withheld", "uncounted"]},
    "counted_eligible": {"type": "boolean"},
    "receipt_latest_unix_secs": {"type": "integer", "minimum": 1},
    "receipt_earliest_unix_secs": {"type": "integer", "minimum": 1},
    "receipt_policy_digest": {"$ref": "#/$defs/digest"},
    "receipt_proof_digest": {"$ref": "#/$defs/digest"},
    "receipt_checkpoint_size": {"type": "integer", "minimum": 1},
    "receipt_source": {"enum": ["submitted", "retained_commitment", "retained_resolution"]},
    "resolved_vintage": {"type": "string", "minLength": 1},
    "source_observation_digest": {"$ref": "#/$defs/digest"},
    "observation_source_digest": {"$ref": "#/$defs/digest"},
    "disclosure_proof_digest": {"$ref": "#/$defs/digest"},
    "target_rule_digest": {"$ref": "#/$defs/digest"},
    "history_tip": {"$ref": "#/$defs/digest"}
  },
  "$defs": {"digest": {"type": "string", "pattern": "^[0-9a-f]{64}$"}},
  "if": {"properties": {"receipt_authentication": {"const": "independently_verified"}}},
  "then": {
    "required": ["receipt_latest_unix_secs", "source_observation_digest", "observation_source_digest",
                 "disclosure_proof_digest", "target_rule_digest", "history_tip", "resolved_vintage"],
    "properties": {"resolved": {"const": true}, "original_resolution": {"type": "object"}},
    "if": {"properties": {"effective_disposition": {"const": "counted"}}},
    "then": {"properties": {"counted_eligible": {"const": true}}},
    "else": {"properties": {"counted_eligible": {"const": false}}}
  },
  "else": {
    "properties": {"counted_eligible": {"const": false}},
    "if": {"properties": {"receipt_authentication": {"const": "timing_verified"}}},
    "then": {
      "required": ["receipt_earliest_unix_secs", "receipt_latest_unix_secs", "receipt_proof_digest",
                   "receipt_policy_digest", "receipt_source", "receipt_checkpoint_size"],
      "if": {"properties": {"receipt_source": {"const": "retained_resolution"}}},
      "then": {"properties": {"resolved": {"const": true}, "original_resolution": {"type": "object"}}},
      "else": {
        "if": {"properties": {"receipt_source": {"const": "submitted"}}},
        "then": {"properties": {"resolved": {"const": false}, "original_resolution": {"type": "null"}}}
      }
    }
  }
}"##;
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

fn choice_arg(name: &str, description: &str, choices: &[&str]) -> Argument {
    Argument {
        kind: ArgumentKind::StringEnum(choices.iter().map(|value| (*value).to_owned()).collect()),
        ..str_arg(name, description, false)
    }
}

fn number_arg(name: &str, description: &str) -> Argument {
    Argument {
        kind: ArgumentKind::Number,
        ..str_arg(name, description, false)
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
    let refusals = Registry::load("offline-refusals.toml", REFUSALS)?;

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
        "replay.verify", "replay_verify",
        "Verify the retained ledger cut and rebuild its scalar filing projection from source evidence.",
        vec![str_arg("anchor", "Canonical retained anchor ID.", true)], None,
    );
    add_daemon(
        "explain.id",
        "explain_id",
        "Resolve a record or refusal. Filing, screen and packet evidence is checked at the requested anchor under current read permissions.",
        vec![
            Argument { position: Some(0), ..str_arg("id", "Record ID, registered OPEN item or refusal code.", true) },
            str_arg("as_of", "Retained anchor for historical evidence.", false),
            str_arg("as_of_date", "Optional civil date for OPEN decision expiry.", false),
        ],
        None,
    );
    add_daemon(
        "filing.get",
        "filing_get",
        "Read a filing fact at a retained cut. Canonical ff_ digests resolve verified source extraction archives under current disclosure rights.",
        vec![
            str_arg("fact_id", "Content-addressed ff_ record ID or an existing scalar projection key.", true),
            str_arg("as_of", "Anchor ID cut.", false),
            str_arg("vintage", "Positive CELL-FIL sequence or latest-at-cut.", false),
            bool_arg("allow_older_cut", "Allow the explicitly served ready cut when the requested filing projection is behind."),
        ],
        None,
    );
    add_daemon(
        "filing.query",
        "filing_query",
        "Discover source-extracted filing facts or page through scalar projections at one authorized anchor. Extracted reads require an explicit parser, vintage policy and decision time.",
        vec![
            choice_arg("source", "extracted selects captured filing authority in fact-ID order; projection (default) selects scalar rows in amount/ID order.", &["projection", "extracted"]),
            str_arg("as_of", "Retained anchor. A continuation keeps the cut from its first page.", false),
            bool_arg("allow_older_cut", "Permit an older ready projection on the initial read."),
            str_arg("company_id", "Filter by company identifier.", false),
            str_arg("form_kind", "Filter by filing form.", false),
            str_arg("parser", "Required for extracted source: exact admitted parser identifier.", false),
            str_arg("parser_version", "Required for extracted source: exact admitted parser version.", false),
            choice_arg("read_mode", "Extracted source only. Operational (default) uses what the deciding principal knew. Historical-public reconstructs a hindcast using publication witnesses retained at the served anchor.", &["operational", "historical-public"]),
            choice_arg("vintage_policy", "Required for extracted source: original or latest selection at the retained cut.", &["as-originally-filed", "latest-as-known-at"]),
            number_arg("decided_at_unix_secs", "Required for extracted source: decision time or historical public cutoff, no later than the served anchor. Current disclosure rights are always rechecked."),
            str_arg("schedule", "Extracted source only: exact admitted schedule page.", false),
            str_arg("concept", "Extracted source only: exact XBRL concept in Clark notation ({namespace}local).", false),
            number_arg("report_year_min", "Inclusive first reporting year."),
            number_arg("report_year_max", "Inclusive last reporting year."),
            str_arg("min_amount_mantissa", "Inclusive lower decimal bound, as a signed integer string.", false),
            number_arg("min_amount_scale", "Decimal scale of the lower bound."),
            str_arg("max_amount_mantissa", "Inclusive upper decimal bound, as a signed integer string.", false),
            number_arg("max_amount_scale", "Decimal scale of the upper bound."),
            bool_arg("aggregate", "Projection source only: return exact aggregates across the full filtered result."),
            number_arg("limit", "Maximum rows per reply, from 1 to 100. The byte limit can shorten a page."),
            str_arg("cursor", "Opaque next_cursor from a preceding page. Repeat the same filters and aggregate option.", false),
        ],
        None,
    );
    add_daemon(
        "tariff.ceiling.run",
        "tariff_ceiling_run",
        "Resolve a dated movement ceiling from retained tariff, notice and BLS evidence.",
        vec![
            str_arg("movement", "Exact owner-declared movement interpretation ID.", true),
            Argument { required: true, ..number_arg("index_year", "Year beginning the applicable July-to-June index period.") },
            str_arg("as_of", "Retained input anchor for the legal, source and interpretation cuts.", false),
            bool_arg("allow_older_cut", "Permit the explicitly retained input cut."),
            bool_arg("require_rules", "Defaults to true. False retains an internal diagnostic for a breach, missed decrease or rounding tie."),
        ],
        None,
    );
    add_daemon(
        "tariff.cos.run",
        "tariff_cos_run",
        "Compute exact Page 700 cost of service and signed residual from source-extracted filings under the current disclosure policy.",
        vec![
            str_arg("company_id", "FERC respondent CID; the owner supplies the pinned filing input set.", true),
            Argument { required: true, ..number_arg("year", "Annual Form 6 reporting year.") },
            str_arg("rules", "Owner-admitted rules version; defaults to p700-v1.", false),
            str_arg("as_of", "Retained anchor. Omit to use the served ready cut, which must have its own installed input set.", false),
            Argument { required: true, ..choice_arg("vintage", "Explicit operational filing selection policy.", &["latest-at-cut"]) },
            bool_arg("allow_older_cut", "Permit an older ready cut only when the owner has installed that exact input set."),
        ],
        None,
    );
    add_daemon(
        "ratebase.screen.run",
        "ratebase_screen_run",
        "Run an M0 Ratebase screen recipe (ceiling|pct|kahn|keystone|census|rev_cos|ror_interval|cross-schedule-fuel).",
        vec![
            str_arg("recipe", "Screen recipe name. census replays the full owner-installed Page 520 panel. ceiling, pct, rev_cos, ror_interval, cross-schedule-fuel and keystone resolve captured source evidence.", false),
            str_arg("company_id", "Canonical FERC CID; required for source-derived screens. Keystone requires C001060.", false),
            number_arg("year", "Annual reporting year, or index year for PCT. Keystone requires 2020 through 2025 and retains its complete six-year panel."),
            str_arg("movement", "Ceiling and PCT require the exact owner-declared movement interpretation ID.", false),
            number_arg("index_year", "Ceiling index period beginning July 1; any supplied year must agree."),
            bool_arg("require_rules", "Refuse a ceiling breach, missed required decrease or unresolved rounding tie, retaining authorized evidence."),
            str_arg("as_of", "Retained input anchor. Actual captures and filing admissions must be available at this cut.", false),
            choice_arg("vintage", "Required for source-derived PCT, revenue/COS, return, fuel and Keystone screens.", &["latest-at-cut"]),
            choice_arg("purpose", "Fuel and Keystone screening support reported arithmetic; physical attribution requests refuse 104.", &["reported-arithmetic", "meter-bias", "lauf-behavior", "physical-capacity", "measurement-quality", "hydraulics"]),
            bool_arg("allow_older_cut", "Permit the explicitly retained input cut."),
            str_arg("oracle", "Expected SHA-256 of the independently captured Page 520 comparison panel.", false),
            number_arg("limit", "Maximum evidence keys in this Page 520 response. All tallies cover the complete panel."),
            number_arg("row_offset", "Start at the preceding response's next_offset. Continuation requires its as_of anchor and oracle SHA-256."),
            choice_arg("metric", "The return screen measures total-capital return, not equity ROE.", &["return_on_rate_base"]),
            bool_arg("require_complete", "Revenue/COS requires a usable ratio and fully evidenced, unconflicted revenue coverage; ror_interval checks its documented minimum constructions."),
            bool_arg("rank", "Request a rank against the complete admitted population; unavailable or inclusive median-spanning ranks refuse 271."),
        ],
        None,
    );
    add_daemon(
        "ratebase.screen.register",
        "ratebase_screen_register",
        "Record a screen result at an anchor cut in CAS and CELL-SCR.",
        vec![
            str_arg("recipe", "Screen recipe name. Source-derived return and fuel screens require typed-value and whole-body artifact permission.", false),
            str_arg("company_id", "Company CID.", true),
            Argument { required: true, ..number_arg("year", "Screen filing year.") },
            str_arg("movement", "Ceiling and PCT require the exact owner-declared movement interpretation ID.", false),
            number_arg("index_year", "Ceiling index period; must equal the registration year."),
            bool_arg("require_rules", "Require the mathematical ceiling/decrease rules before recording."),
            bool_arg("require_complete", "Refuse an undecidable PCT or incomplete revenue/COS ratio/coverage, retaining authorized diagnostics."),
            str_arg("as_of", "Retained input anchor; independent of the current write witness.", false),
            choice_arg("vintage", "Required for source-derived return and fuel screens.", &["latest-at-cut"]),
            choice_arg("purpose", "Fuel screen purpose.", &["reported-arithmetic", "meter-bias", "lauf-behavior", "physical-capacity"]),
            bool_arg("allow_older_cut", "Permit the explicitly retained input cut."),
            bool_arg("rank", "Require a supported population rank before recording."),
            choice_arg("metric", "ROR computes total-capital return_on_rate_base.", &["return_on_rate_base"]),
            str_arg("expect_anchor", "Anchor supplying the expected CELL-SCR write head.", false),
        ],
        None,
    );
    add_daemon(
        "ratebase.known-answer.run",
        "ratebase_known_answer_run",
        "Run a Ratebase known answer against independent source evidence.",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("ka_id", "Known-answer identifier KA-RB-01..04. KA-RB-01 compares RM26-6 workpapers; KA-RB-02 compares captured notice multipliers or annual movement cohorts; KA-RB-04 (also KA-MEAS-02) replays the Form 2 Page 520 census.", true)
            },
            str_arg("oracle", "KA-RB-01 requires nopr or final. KA-RB-02 multipliers optionally selects a notice declaration ID; movements optionally pins its independent oracle SHA-256. KA-RB-04 accepts its captured panel SHA-256.", false),
            choice_arg("stage", "KA-RB-02 stage: multipliers (default) reconstructs notices; movements compares the complete installed annual ceiling/PCT cohort.", &["multipliers", "movements"]),
            number_arg("index_year", "Required by KA-RB-02: 2017 through 2026 for multipliers, or the installed movement cohort year from 1995 through 2100."),
            str_arg("as_of", "Retained anchor for source-backed replay. All selected source material must be available at this cut; current source rights still apply.", false),
            bool_arg("allow_older_cut", "Permit an explicitly retained older anchor."),
            number_arg("limit", "Maximum evidence keys in this Page 520 response. All tallies cover the complete panel."),
            number_arg("row_offset", "Start at the preceding response's next_offset. Continuation requires its as_of anchor and oracle SHA-256."),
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
        vec![str_arg("anchor", "Optional anchor ID.", false)],
        None,
    );
    add_daemon(
        "anchor.diff",
        "anchor_diff",
        "Page through authorized authoritative changes between two retained anchors.",
        vec![
            str_arg("from", "Required retained start anchor; the suffix excludes this cut.", true),
            str_arg("to", "Retained target anchor or latest (default). Continuations keep the initially resolved cut.", false),
            str_arg("subject", "Exact subject filter, at most 4096 UTF-8 bytes; preserve it on every continuation.", false),
            str_arg("kind", "Exact kind filter, at most 4096 UTF-8 bytes; epoch selects recorded epoch changes.", false),
            number_arg("limit", "Visible entries per page: integer 1 through 100 (default 100), also subject to the encoded byte limit."),
            str_arg("cursor", "Opaque returned continuation. Same cuts, filters, principal and permissions; limit may change. Restart after daemon restart or cursor eviction.", false),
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
        "Register a blinded probabilistic forecast in CELL-FCST.",
        vec![
            str_arg("question_id", "Forecast question identifier.", true),
            str_arg("respondent_id", "Respondent identifier.", true),
            Argument {
                required: true,
                ..number_arg("target_start_unix_secs", "Positive UTC Unix timestamp at the start of the target period.")
            },
            str_arg("as_of", "Retained input anchor. Defaults to the current visible anchor at registration.", false),
            Argument {
                kind: ArgumentKind::Array,
                ..str_arg("filing_facts", "1 to 128 distinct filing fact IDs from the respondent. Freeze the latest committed version of each at the input anchor.", false)
            },
            choice_arg("law_kind", "Forecast representation. Defaults to gaussian.", &["gaussian", "interval", "bernoulli", "discrete", "quantiles", "mixture"]),
            Argument {
                kind: ArgumentKind::Array,
                ..str_arg("law_points", "Discrete [atom, weight] or quantile [level, value, weight] rows in increasing order. Mixture rows are [gaussian, mean, std_dev, weight] or [atom, coordinate, weight]. Use strings for tags and all numbers.", false)
            },
            Argument {
                kind: ArgumentKind::Array,
                ..str_arg("measure_atoms", "For mixtures, the shared log-score measure is Lebesgue plus a unit mass at each listed coordinate. Supply strictly increasing decimal strings or [] for Lebesgue alone.", false)
            },
            choice_arg("estimand", "Frozen estimand. Defaults to observable.", &["observable", "interventional", "counterfactual"]),
            Argument {
                kind: ArgumentKind::Object,
                ..str_arg("resolution_policy", "Observable target policy with source_locator, target_end_unix_secs, vintage (first_published or an object with named), first_disclosure_search, information_cutoff_unix_secs, source_policy and time_policy digests.", false)
            },
            str_arg("disclosure_search_rule", "Rule for identifying the earliest matching public disclosure. Supply this or a resolution policy.", false),
            bool_arg("nowcast", "Mark the registration as a nowcast at issue."),
            str_arg("quantity", "Quantity for a real-valued forecast.", false),
            str_arg("unit", "Unit for a real-valued forecast.", false),
            str_arg("mean", "Gaussian mean as a finite decimal string.", false),
            str_arg("std_dev", "Positive Gaussian standard deviation as a decimal string.", false),
            str_arg("lower", "Interval lower endpoint as a finite decimal string.", false),
            str_arg("upper", "Interval upper endpoint as a finite decimal string.", false),
            str_arg("alpha", "Interval tail probability, strictly between zero and one.", false),
            str_arg("event", "Bernoulli event identifier. Defaults to the question ID.", false),
            str_arg("probability", "Bernoulli event probability from zero to one as a decimal string.", false),
        ],
        None,
    );
    add_daemon(
        "forecast.show",
        "forecast_show",
        "Read a forecast opening, original score and correction history at one anchor; author or repair administrator only.",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("registration_id", "Forecast registration ID (fc_...); also accepts --registration-id.", true)
            },
            str_arg("as_of", "Optional anchor ID; the reply identifies the exact served cut.", false),
            bool_arg("verify_receipt", "Verify the independent time window for the blinded commitment under its enrolled log policy."),
            str_arg("log_proof_hex", "Signed log proof in hexadecimal for an outstanding forecast. Resolved forecasts use the proof in the original resolution.", false),
            bool_arg("verify", "Use the node's installed verifier to authenticate the receipt, read the registered source and replay the score and corrections at this anchor."),
        ],
        None,
    );
    add_daemon(
        "forecast.receipt.record", "forecast_receipt_record",
        "Record an independently witnessed receipt against an unresolved, private forecast.",
        vec![
            Argument { position: Some(0), ..str_arg("registration_id", "Blinded forecast registration ID.", true) },
            str_arg("log_proof_hex", "Canonical signed transparency log proof in hexadecimal.", true),
            str_arg("expect_anchor", "Optional anchor whose CELL-FCST head must still be current.", false),
        ],
        None,
    );
    add_daemon(
        "forecast.resolve",
        "forecast_resolve",
        "Resolve a forecast or append an evidenced eligibility correction without changing its original score.",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("registration_id", "Forecast registration ID (fc_...); also accepts --registration-id.", true)
            },
            choice_arg("correction", "Append a correction instead of an initial resolution. Requires reason, evidence_locator, evidence_hex, expect_predecessor and an explicit canonical fc key; do not mix with receipt or outcome arguments.", &["withheld", "uncounted"]),
            str_arg("reason", "Required for corrections: nonempty reason, at most 4096 UTF-8 bytes.", false),
            str_arg("evidence_locator", "Required for corrections: retained evidence locator, at most 4096 UTF-8 bytes.", false),
            str_arg("evidence_hex", "Required for corrections: hex encoding of 1 to 65536 evidence bytes, retained in the correction record.", false),
            str_arg("expect_predecessor", "Required for corrections: exact 64-lowercase-hex proof_digest from forecast show.", false),
            str_arg("expect_anchor", "Optional expected anchor; the server checks its CELL-FCST head before appending.", false),
            str_arg("question_id", "Initial resolution only: defaults to the frozen question; a mismatch is refused.", false),
            str_arg("respondent_id", "Initial resolution only: defaults to the frozen respondent; a mismatch is refused.", false),
            choice_arg("receipt_kind", "Initial resolution only: retained independent time receipt format.", &["rfc3161_tsa", "transparency_log"]),
            number_arg("receipt_unix_secs", "Initial resolution only: receipt time in UTC Unix seconds."),
            number_arg("disclosure_unix_secs", "Initial resolution only: first-disclosure cutoff in UTC Unix seconds."),
            str_arg("tsa_authority", "Initial resolution only: RFC 3161 authority identity.", false),
            str_arg("log_id", "Initial resolution only: transparency log identity.", false),
            number_arg("checkpoint_index", "Initial resolution only: transparency log checkpoint index."),
            str_arg("receipt_token_digest", "Initial resolution only: BLAKE3 digest of retained proof bytes.", false),
            str_arg("trust_anchor_digest", "Initial resolution only: pinned receipt trust-anchor digest.", false),
            str_arg("proof_hex", "Initial resolution only: retained receipt proof bytes encoded as hex.", false),
            str_arg("disclosure_locator", "Initial resolution only: locator of matching public disclosure.", false),
            str_arg("observation_source_digest", "Initial resolution only: digest of the resolving observation source.", false),
            str_arg("outcome_value", "Initial resolution only: finite decimal outcome for a real-valued law.", false),
            bool_arg("outcome_occurred", "Initial resolution only: whether the registered event occurred."),
            str_arg("void_reason", "Initial resolution only: reason the resolution source failed.", false),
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

    for output in &mut outputs {
        if output.id == "urn:fpline:explain.id:output:1" {
            output.document = json::parse(include_bytes!("../catalog/explain.schema.json"))?;
        } else if output.id == "urn:fpline:forecast.show:output:1" {
            output.document = json::parse(FORECAST_SHOW_SCHEMA)?;
        } else if output.id == "urn:fpline:filing.query:output:1" {
            output.document = json::parse(include_bytes!("../catalog/filing-query.schema.json"))?;
        } else if output.id == "urn:fpline:filing.get:output:1" {
            output.document = json::parse(include_bytes!("../catalog/filing-get.schema.json"))?;
        } else if output.id == "urn:fpline:replay.verify:output:1" {
            output.document = json::parse(include_bytes!("../catalog/replay-verify.schema.json"))?;
        } else if output.id == "urn:fpline:anchor.diff:output:1" {
            output.document = json::parse(include_bytes!("../catalog/anchor-diff.schema.json"))?;
        } else if output.id == "urn:fpline:tariff.cos.run:output:1" {
            output.document = json::parse(include_bytes!("../catalog/tariff-cos.schema.json"))?;
        }
    }

    Ok(SurfaceCatalog::new(&verbs, &refusals, bindings, handlers, outputs)?)
}
