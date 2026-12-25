use fpline_verbs::{CanonicalRefusals, Registry};
use fpline_verbs::StackSnapshot as Snapshot;
use fpline_verbs::wire::{JsonValue, json};
use fpline_verbs::{
    Argument, ArgumentKind, CommandBinding, InputContract, OutputSchema, SurfaceCatalog,
};
use std::collections::BTreeMap;

const VERBS: &str = include_str!("../catalog/verbs.toml");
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

// Resolve contracts from the installed registry. No command gets a default
// success shape. The service alias and check twins share reviewed wire formats.
fn output_contracts(verbs: &Registry, bindings: &[CommandBinding])
    -> Result<Vec<OutputSchema>, Box<dyn std::error::Error>>
{
    use fpline_verbs::{Rows, SurfaceError};
    let Rows::Verbs(rows) = verbs.rows() else { return Err(SurfaceError::WrongRegistry.into()) };
    let JsonValue::Object(mut documents) = json::parse(include_bytes!("../catalog/outputs.json"))?
        else { return Err(SurfaceError::InvalidBinding.into()) };
    let specialized: &[(&str, &[u8])] = &[
        ("stack.show", SCHEMA),
        ("forecast.show", FORECAST_SHOW_SCHEMA),
        ("explain.id", include_bytes!("../catalog/explain.schema.json")),
        ("tariff.ceiling.run", include_bytes!("../catalog/tariff-ceiling.schema.json")),
        ("ratebase.screen.run", include_bytes!("../catalog/ratebase-screen.schema.json")),
        ("legal.show", include_bytes!("../catalog/legal-show.schema.json")),
        ("firm.right.show", include_bytes!("../catalog/firm-right-show.schema.json")),
        ("firm.event.list", include_bytes!("../catalog/firm-event-list.schema.json")),
        ("firm.ladder.show", include_bytes!("../catalog/firm-ladder-show.schema.json")),
        ("legal.exposure.show", include_bytes!("../catalog/legal-exposure.schema.json")),
        ("packet.check", include_bytes!("../catalog/packet-check.schema.json")),
        ("question.run", include_bytes!("../catalog/question-run.schema.json")),
        ("packet.prepare", include_bytes!("../catalog/packet-prepare.schema.json")),
        ("filing.query", include_bytes!("../catalog/filing-query.schema.json")),
        ("filing.get", include_bytes!("../catalog/filing-get.schema.json")),
        ("replay.verify", include_bytes!("../catalog/replay-verify.schema.json")),
        ("survey.coverage.show", include_bytes!("../catalog/survey-coverage.schema.json")),
        ("anchor.diff", include_bytes!("../catalog/anchor-diff.schema.json")),
        ("log.show", include_bytes!("../catalog/log-show.schema.json")),
        ("tariff.cos.run", include_bytes!("../catalog/tariff-cos.schema.json")),
    ];
    for &(verb, bytes) in specialized {
        if documents.insert(verb.into(), json::parse(bytes)?).is_some() {
            return Err(SurfaceError::DuplicateBinding.into());
        }
    }
    let twin = json::parse(include_bytes!("../catalog/check.schema.json"))?;
    let explain = documents["explain.id"].clone();
    let mut outputs = Vec::with_capacity(rows.len());
    for row in rows {
        let verb = row.id.as_str();
        if row.output_schema != format!("urn:fpline:{verb}:output:1") {
            return Err(SurfaceError::InvalidBinding.into());
        }
        let mut document = match verb {
            "world.explain" => {
                let JsonValue::Object(mut fields) = explain.clone() else {
                    return Err(SurfaceError::InvalidBinding.into());
                };
                fields.insert("$id".into(), JsonValue::string(&row.output_schema));
                JsonValue::Object(fields)
            }
            "repair.check" | "stamp.draft.check" | "replay.bundle.check" | "effect.check"
            | "tariff.bill.check" | "tariff.true-up.check" | "prover.ppa.check" | "gym.agent.check"
            | "batch.apportionment.check" | "batch.cycle.check" => {
                let JsonValue::Object(mut fields) = twin.clone() else {
                    return Err(SurfaceError::InvalidBinding.into());
                };
                let Some(JsonValue::Object(properties)) = fields.get_mut("properties") else {
                    return Err(SurfaceError::InvalidBinding.into());
                };
                let wire = verb.replace('-', "_");
                let owner = if verb == "gym.agent.check" {
                    "gym.agent.register".to_owned()
                } else {
                    format!("{}.prepare", wire.trim_end_matches(".check"))
                };
                let constant = |value| JsonValue::Object(BTreeMap::from([
                    ("const".into(), JsonValue::string(value)),
                ]));
                properties.insert("verb".into(), constant(wire));
                // effect.check also dispatches to concrete M1 family checks.
                let owning_prepare = if verb == "effect.check" {
                    JsonValue::Object(BTreeMap::from([("enum".into(), JsonValue::Array([
                        "effect.prepare", "effect.withdraw", "effect.reconcile", "prover.ppa.prepare",
                        "tariff.bill.prepare", "tariff.true_up.prepare",
                        "batch.apportionment.prepare", "batch.cycle.prepare",
                    ].into_iter().map(JsonValue::string).collect()))]))
                } else {
                    constant(owner)
                };
                properties.insert("owning_prepare".into(), owning_prepare);
                fields.insert("$id".into(), JsonValue::string(&row.output_schema));
                JsonValue::Object(fields)
            }
            _ => documents.remove(verb).ok_or(SurfaceError::MissingSchema)?,
        };
        if verb != "stack.show" && let JsonValue::Object(fields) = &mut document
            && !fields.contains_key("title")
        {
            let binding = bindings.iter().find(|binding| binding.verb_id == verb)
                .ok_or(SurfaceError::MissingBinding)?;
            fields.insert("title".into(), JsonValue::string(&binding.description));
        }
        outputs.push(OutputSchema { id: row.output_schema.clone(), document });
    }
    if !documents.is_empty() { return Err(SurfaceError::InvalidBinding.into()); }
    Ok(outputs)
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
        bindings.push(CommandBinding {
            verb_id: verb_id.into(),
            handler_id: handler_id.into(),
            description: description.into(),
            input: InputContract {
                id: input_id,
                arguments,
            },
            workflow_ref: verb_id == "effect.prepare",
            prepare_stage: prepare_stage.map(ToOwned::to_owned),
        });
        handlers.insert(handler_id.into(), Handler::Daemon);
    };

    add_daemon(
        "gym.budget.check",
        "gym_budget_check",
        "Record the dry-run estimate for a registered gym task before enrollment.",
        vec![Argument { position: Some(0), ..str_arg("task", "Registered task.", true) }],
        None,
    );
    let enrollment_arguments = || vec![
            str_arg("agent", "Agent build digest with the blake3 prefix.", true),
            Argument { required: true, ..number_arg("committed_at", "Commitment time in Unix seconds.") },
            str_arg("time_receipt", "Lowercase hex of the signed RFC 3161 proof for the agent commitment.", true),
    ];
    add_daemon(
        "gym.agent.check",
        "gym_agent_check",
        "Check enrollment against the visible budget snapshot on this gateway without contacting the scorer.",
        enrollment_arguments(),
        None,
    );
    add_daemon(
        "gym.agent.register",
        "gym_agent_register",
        "Freeze the registered build and configuration using an external timestamp.",
        enrollment_arguments(),
        Some("register"),
    );
    add_daemon(
        "gym.receipt.show",
        "gym_receipt_show",
        "Read the signed seal receipt and timestamp proofs for your closed episode.",
        vec![Argument { position: Some(0), ..str_arg("episode", "Your opaque ep_ handle.", true) }],
        None,
    );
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
        "stack.verify",
        "stack_verify",
        "Verify the embedded franken-stack.lock BLAKE3 digest against the running daemon and optional pinned expected_digest (BD-022/BD-045).",
        vec![str_arg("expected_digest", "Optional pinned 64-hex BLAKE3 digest for franken-stack.lock.", false)],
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
        "Resolve a movement ceiling from retained tariff, notice and BLS evidence. Reuse its input_anchor and calculation_digest to rank base freight invoice exceptions.",
        vec![
            str_arg("movement", "Exact owner-declared movement interpretation ID (source-backed mode).", false),
            number_arg("index_year", "Year beginning the applicable July-to-June index period."),
            str_arg("as_of", "Retained input anchor for the legal, source and interpretation cuts.", false),
            bool_arg("allow_older_cut", "Permit the explicitly retained input cut."),
            bool_arg("require_rules", "Defaults to true. False retains an internal diagnostic for a breach, missed decrease or rounding tie."),
            object_arg("invoice_batch", "Use --invoice-batch-file or inline JSON per output_schema.$defs.invoice_batch. For CSV use --freight-controls-file per $defs.freight_csv. Pin --as-of to input_anchor, strict rules. USD /1 ceiling, /2 tickets, /3 component, /4 closed registers, /5 payables. Use settlement_screen.open_priority and paid_priority separately. Keep revenue_screen.rows[].gap_cents and rate_screen.additional_review_cents separate. Route missing_ticket rows for evidence."),
            str_arg("utc_offset_seconds", "Optional signed 32-bit UTC offset seconds (defaults to 0).", false),
            str_arg("movement_id", "Admitted CELL-FIL movement spec subject for fpline-tariff::movement::assess_movement.", false),
            str_arg("rollover_id", "Admitted CELL-FIL rollover inventory spec subject for fpline-tariff::rollover.", false),
            str_arg("policy_id", "Admitted CELL-FIL disclosure policy subject (required with movement_id or rollover_id).", false),
            str_arg("cut_unix_secs", "Explicit integer UTC Unix seconds knowledge cut (required with movement_id or rollover_id).", false),
            str_arg("evaluated_at_unix_secs", "Optional integer UTC Unix seconds evaluation timestamp (defaults to cut_unix_secs).", false),
            str_arg("purpose", "Optional disclosure purpose label (defaults to analysis).", false),
            array_arg("reconcile_movement_ids", "Optional admitted movement spec IDs to reconcile against rollover_id."),
            object_arg("disclosure_use", "Optional disclosure venue, form, and declared source-rights usage."),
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
        "tariff.hazard.run",
        "tariff_hazard_run",
        "Compute anchored M1 RegHazard (rhz_) scenario intervals, cause-specific drivers, scoped moratorium masks, and competing-event lineages (BD-127, Q-EXEC-01).",
        vec![
            str_arg("company_id", "Canonical FERC respondent CID (passed via --cid).", true),
            str_arg("horizon", "Evaluation horizon (e.g. 5y or 12m; defaults to 5y).", false),
            str_arg("as_of", "Retained input anchor pin.", false),
            str_arg("as_effective", "Effective evaluation civil date YYYY-MM-DD.", false),
            str_arg("as_known", "Knowledge cut civil date YYYY-MM-DD.", false),
            str_arg("party", "Optional party identifier for party-scoped moratorium evaluation.", false),
            str_arg("vintage_policy", "Explicit filing vintage policy (unspecified|latest-at-cut|explicit:<id>).", false),
            str_arg("vintages", "Optional comma-separated filing vintage IDs present at the cut.", false),
            bool_arg("gym", "Evaluate synthetic company v0 actor-visible estimate in Gym mode."),
            bool_arg("sealed_law", "Probe direct sealed-law read boundary (always refuses 601 SealedTruthAccess)."),
            str_arg("calendar_json", "Optional rate-event calendar JSON (enforces INV-TRF-04 151 at load).", false),
        ],
        None,
    );
    add_daemon(
        "firm.right.show",
        "firm_right_show",
        "Inspect one posted contract path, its filing evidence, last service day and supported notice window.",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("right_id", "Exact right version (cr_ and 64 lowercase hex digits).", true)
            },
            str_arg("as_of", "Retained service anchor for this knowledge cut.", false),
        ],
        None,
    );
    add_daemon(
        "firm.event.list",
        "firm_event_list",
        "List reported expiry dates and supported ROFR windows that overlap the selected horizon.",
        vec![
            str_arg("cid", "FERC respondent CID, including the leading C.", true),
            str_arg("horizon", "Positive number of calendar months, such as 36m.", true),
            str_arg("vintage_policy", "Select latest-at-cut, originally-filed or a quarter start (YYYY-MM-DD). Required for multiple editions.", false),
            str_arg("as_of", "Retained service anchor. Reuse the same anchor for all pages.", false),
            number_arg("limit", "Return 1 through 256 events per page. Defaults to 128."),
            number_arg("row_offset", "Resume at next_offset using --as-of and the original selectors."),
        ],
        None,
    );
    add_daemon(
        "firm.ladder.show",
        "firm_ladder_show",
        "Show contracted path MDQ by expiry year, rate basis, negotiated and affiliate shares and weighted remaining term.",
        vec![
            str_arg("cid", "FERC respondent CID, including the leading C.", true),
            str_arg("as_of", "Reporting quarter in YYYYQn form, measured on the first day.", true),
            str_arg("vintage_policy", "Select latest-at-cut or originally-filed when several filings cover the quarter.", false),
            str_arg("anchor", "Retained service anchor for this knowledge cut.", false),
        ],
        None,
    );
    add_daemon(
        "legal.show",
        "legal_show",
        "Inspect an admitted legal fact at a retained anchor, with optional history and effective and knowledge times.",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("legal_fact_id", "Admitted legal fact ID (lf_ followed by 64 lowercase hex digits).", true)
            },
            bool_arg("history", "Include the authorized history of the instrument."),
            str_arg("as_of", "Retained anchor ID. Reuse this anchor for every page.", false),
            number_arg("as_effective", "Effective instant, in signed Unix seconds."),
            number_arg("as_known", "Knowledge cut, in signed Unix seconds."),
            number_arg("limit", "Maximum --history rows to return, from 1 through 128. Defaults to 32."),
            number_arg("row_offset", "Resume from next_offset with --history, the same --as-of and the same time selectors."),
        ],
        None,
    );
    add_daemon(
        "legal.exposure.show",
        "legal_exposure_show",
        "Inspect one refund claim, an admitted rate's refund conditions, or rank a portfolio by upper USD principal. Compare against cash with optional unpaid interest and find the first shortfall date.",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("legal_fact_id", "LegalFact (lf_...), case (RC-...) or portfolio. An lf_ ID with 64 hex digits reads the admitted rate history.", true)
            },
            str_arg("as_of", "Retained input anchor pin.", false),
            str_arg("calendar_json", "Rate-event calendar JSON or --calendar-file PATH. Required for portfolio. Single-case reads otherwise use a bundled example.", false),
            str_arg("company_id", "Portfolio only. Exact carrier CID via --cid or --company-id.", false),
            str_arg("reserve_usd", "Portfolio only. Available cash in USD with up to two decimal places.", false),
            object_arg("accrual", "Portfolio only. Supply --accrual-file PATH or --accrual JSON per output_schema.$defs.accrual_input. Pin calendar_input_digest to input_digest from a principal read. Cover all selected priced claims and quarters. Headroom and shortfall then use accrual.total. Check accrual.first_shortfall.high_exposure against the fixed reserve."),
        ],
        None,
    );
    add_daemon(
        "ratebase.screen.run",
        "ratebase_screen_run",
        "Run an M0 Ratebase screen recipe (ceiling|pct|pct_discovery|kahn|keystone|census|rev_cos|rev_cos_persistence|basis_review|basis_coverage|page700|page700_restated|page520|cos_cohort|ror_interval|ror_stability|rm26_6|boundary_coverage|ecollection_feed|cross_schedule_fuel|cross-schedule-fuel|multiplier_notice|workpaper_kahn|lineage_kahn|tariff_pct|forecast_score|rm26_report|crosswalk_candidates|crosswalk_em|staff_roe_replay). For pct_discovery or rev_cos_persistence use --year and --vintage latest-at-cut.",
        vec![
            str_arg("recipe", "Screen recipe name. census replays the full owner-installed Page 520 panel; source-derived and admitted witness M0 recipes resolve captured evidence. Read-only basis_review checks retained tariff clauses against owner declarations. Use movement and index_year for ceiling evidence or company_id, year and vintage for revenue/COS. Use basis_coverage with year and vintage for all installed carriers. Use ror_stability with company_id, year and vintage for C1–C3 deciles and membership changes.", false),
            str_arg("company_id", "Canonical FERC CID for individual screens. Omit for rev_cos_persistence to rank recurring USD gaps over the visible two-year roster, for page700 or page520 with year to add up every stored Form 6 or Form 2, and for page700_restated to list every company whose next filing changed the year. Keystone requires C001060.", false),
            number_arg("year", "Annual reporting year, or index year for PCT. Keystone requires 2020 through 2025 and retains its complete six-year panel."),
            str_arg("movement", "Ceiling and PCT require the exact owner-declared movement interpretation ID.", false),
            number_arg("index_year", "Ceiling index period beginning July 1; any supplied year must agree."),
            bool_arg("require_rules", "Refuse a ceiling breach, missed required decrease or unresolved rounding tie, retaining authorized evidence."),
            str_arg("as_of", "Retained input anchor. Actual captures and filing admissions must be available at this cut.", false),
            choice_arg("vintage", "Required for source-derived PCT, revenue/COS, return, fuel and Keystone screens.", &["latest-at-cut"]),
            choice_arg("purpose", "Fuel and Keystone screening support reported arithmetic; physical attribution requests refuse 104.", &["reported-arithmetic", "meter-bias", "lauf-behavior", "physical-capacity", "measurement-quality", "hydraulics", "analysis"]),
            bool_arg("allow_older_cut", "Permit the explicitly retained input cut."),
            str_arg("oracle", "Expected SHA-256 of the independently captured Page 520 comparison panel.", false),
            number_arg("limit", "Maximum Page 520 evidence keys, 1 to 100 eCollection filings, page700 or page700_restated companies or page520 systems, or 1 to 16 PCT movements. Tallies span the full selection."),
            str_arg("cursor", "Continue ecollection_feed or pct_discovery with the original filters using next_cursor.", false),
            str_arg("form_filter", "Filter ecollection_feed by form, for example 3q-gas, 2a or 6q.", false),
            bool_arg("only_eligible_downloads", "Show eCollection filings with public in-scope XBRL or HTML descriptors."),
            number_arg("row_offset", "Start at the preceding response's next_offset. Continuation requires its as_of anchor and oracle SHA-256."),
            choice_arg("metric", "The return screen measures total-capital return, not equity ROE.", &["return_on_rate_base"]),
            bool_arg("require_complete", "Revenue/COS requires a usable ratio and fully evidenced, unconflicted revenue coverage; ror_interval checks its documented minimum constructions."),
            bool_arg("rank", "Request a rank against the complete admitted population; unavailable or inclusive median-spanning ranks refuse 271."),
            bool_arg("panel", "Run full multi-year panel reconciliation (keystone)."),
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
            str_arg("recipe", "Screen recipe name. Source-derived return and fuel screens require typed-value and whole-body artifact permission.", false),
            str_arg("company_id", "Company CID.", true),
            Argument { required: true, ..number_arg("year", "Four-digit screen filing year.") },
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
        "Run a Ratebase known answer against independent source evidence (KA-RB-01|KA-RB-01R|KA-RB-02|KA-RB-03|KA-RB-04|KA-RB-GAS).",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("ka_id", "Known-answer identifier (KA-RB-01|KA-RB-01R|KA-RB-02|KA-RB-03|KA-RB-04|KA-RB-GAS). KA-RB-01 compares RM26-6 workpapers; KA-RB-02 compares selected notices, the full historical notice roster or annual movement cohorts; KA-RB-04 (also KA-MEAS-02) replays the Form 2 Page 520 census.", true)
            },
            str_arg("oracle", "KA-RB-01 requires nopr or final. KA-RB-01R optionally checks that accession against its admitted workpaper. KA-RB-02 multipliers optionally selects a notice declaration ID; movements and historical optionally pin their captured oracle or roster SHA-256. KA-RB-04 accepts its captured panel SHA-256.", false),
            choice_arg("stage", "KA-RB-02 stage: multipliers (default) reconstructs selected notices; historical compares all fourteen notice versions; movements compares the complete installed annual ceiling/PCT cohort.", &["multipliers", "movements", "historical"]),
            number_arg("index_year", "Required by KA-RB-02 multipliers (2017 through 2026) and movements (installed cohort year, 1995 through 2100). Omit for the complete historical roster."),
            str_arg("as_of", "Retained anchor for source-backed replay. All selected source material must be available at this cut; current source rights still apply.", false),
            bool_arg("allow_older_cut", "Permit an explicitly retained older anchor."),
            number_arg("limit", "Maximum evidence keys in this Page 520 response. All tallies cover the complete panel."),
            str_arg("company_id", "KA-RB-01R filing and transformation detail for one CID, preserving the full comparison. For Page 520 supply with report-year to filter evidence rows only.", false),
            number_arg("report_year", "Filing year for the selected Page 520 member."),
            number_arg("row_offset", "Start at the preceding response's next_offset. Continuation requires its as_of anchor and oracle SHA-256."),
            str_arg("manifest_id", "Optional admitted CELL-FIL WorkpaperManifest subject for KA-RB-01 comparison.", false),
            str_arg("mapping_id", "Optional admitted CELL-FIL witness subject for live KA-RB evaluation.", false),
            str_arg("workpaper_id", "KA-RB-01R comparison workpaper subject. Use with mapping-id for an internal, unqualified lineage attempt.", false),
            str_arg("history_id", "KA-RB-01R admitted crosswalk history for Form 6 respondent checks at both period ends.", false),
            str_arg("comparison_digest", "KA-RB-01R comparison digest to recheck at the supplied as-of anchor.", false),
            object_arg("disclosure_use", "KA-RB-01R internal typed disclosure use. The CLI also accepts --disclosure-use-file."),
            str_arg("policy_id", "Optional admitted CELL-FIL disclosure policy subject.", false),
            str_arg("cut_unix_secs", "Optional integer UTC Unix seconds knowledge cut.", false),
        ],
        None,
    );
    add_daemon(
        "packet.prepare",
        "packet_prepare",
        "Prepare one internal draft from the exact screen and current archive grant. Submit the checked arguments and key unchanged for replay. A PCT diagnostic cannot authorize a draft.",
        vec![
            str_arg("kind", "Packet kind (ratebase).", false),
            str_arg("company_id", "CID bound to the committed screen.", true),
            str_arg("screen_ref", "Committed CELL-SCR rsc_ reference. In the examples, substitute the registration's data.screen_id in both --screen and --key.", true),
            number_arg("year", "If supplied, must match the registered filing year."),
            str_arg("as_of", "Original input anchor of the screen.", false),
            str_arg("summary_note", "Authored packet summary subject to wording and archive checks.", false),
            str_arg("title", "Optional title covered by the packet grant.", false),
            object_arg("decision_header", "Validated decision header supplied via --decision-header-json or --decision-header-file."),
            str_arg("expect_anchor", "Anchor supplying the expected CELL-SCR write head.", false),
        ],
        Some("prepare"),
    );
    add_daemon(
        "packet.check",
        "packet_check",
        "Read-only check for packet.prepare. Supply the intended --key to verify the exact archive grant and receive a callable action. A keyless check reports diagnostics only. No key is claimed.",
        vec![
            str_arg("kind", "Packet kind (ratebase).", false),
            str_arg("company_id", "CID bound to the committed screen.", false),
            str_arg("screen_ref", "Committed CELL-SCR rsc_ reference.", false),
            number_arg("year", "If supplied, must match the registered filing year."),
            str_arg("as_of", "Original input anchor of the screen.", false),
            object_arg("decision_header", "Validated decision header supplied via --decision-header-json or --decision-header-file."),
            str_arg("summary_note", "Optional authored packet summary note screened by wording lint.", false),
            str_arg("title", "Optional authored packet title screened by wording lint.", false),
            str_arg("expect_anchor", "Anchor supplying the expected CELL-SCR write head.", false),
        ],
        None,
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
        vec![
            str_arg("context", "Context cell ID (e.g. CELL-FIL, CELL-DEC).", false),
            str_arg("batch", "Exact batch or transaction ID for recovery. Requires a context and excludes paging.", false),
            str_arg("as_of", "Published anchor for the first page. Omit it or repeat the same anchor on continuation. Excludes batch lookup.", false),
            number_arg("limit", "Visible batches per page. Defaults to 10 and is clamped to 1 through 100. May change between pages."),
            str_arg("cursor", "Opaque next_cursor from log show. Continue at the same cut with the same permissions. Omit the context or repeat it exactly.", false),
        ],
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
        "Page through authorized authoritative changes between two retained anchors.",
        vec![
            str_arg("from", "Required retained start anchor; the suffix excludes this cut.", true),
            str_arg("to", "Retained target anchor or latest (default). Continuations keep the initially resolved cut.", false),
            str_arg("subject", "Exact subject filter, at most 4096 UTF-8 bytes; preserve it on every continuation.", false),
            str_arg("kind", "Exact kind filter up to 4096 UTF-8 bytes. Use epoch for epoch changes or CELL-SRC,CELL-FIL with --subject for filing changes by source key or FERC CID.", false),
            number_arg("limit", "Visible entries per page: integer 1 through 100 (default 100), also subject to the encoded byte limit."),
            str_arg("cursor", "Opaque returned continuation. Same cuts, filters, principal and permissions; limit may change. Restart after daemon restart or cursor eviction.", false),
        ],
        None,
    );
    add_daemon(
        "repair.prepare",
        "repair_prepare",
        "Prepare a non-mutating F2 repair plan for a context segment.",
        vec![
            str_arg("context", "Context cell ID.", true),
            str_arg("expect_anchor", "Optional checked witness anchor revalidated before commit.", false),
        ],
        Some("prepare"),
    );
    add_daemon(
        "repair.check",
        "repair_check",
        "Read-only IW-10 precondition check twin for repair.prepare (evaluates all visible guards without stopping or claiming a key).",
        vec![
            str_arg("context", "Context cell ID.", false),
            str_arg("expect_anchor", "Optional checked witness anchor.", false),
        ],
        None,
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
            array_arg("components", "Mixture component array (--components-json / --components-file)."),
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
        "Resolve a forecast from supplied evidence or owner-configured filing sources, or append an evidenced eligibility correction (BD-038/BD-095).",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("registration_id", "Forecast registration ID (fc_...); also accepts --registration-id.", true)
            },
            bool_arg("from_source", "Derive the initial outcome and disclosure from the configured original filing. Requires an attached independently witnessed log receipt; do not supply outcome, disclosure, receipt or correction fields."),
            str_arg("as_of", "For from_source: retained source and receipt anchor. Defaults to the current retained anchor.", false),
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
            bool_arg("strict_receipt", "Require strict cryptographic receipt verification via pinned trust anchors."),
            str_arg("disclosure_locator", "Initial resolution only: locator of matching public disclosure.", false),
            str_arg("observation_source_digest", "Initial resolution only: digest of the resolving observation source.", false),
            str_arg("outcome_value", "Initial resolution only: finite decimal outcome for a real-valued law.", false),
            bool_arg("outcome_occurred", "Initial resolution only: whether the registered event occurred."),
            str_arg("void_reason", "Initial resolution only: reason the resolution source failed.", false),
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
        "Show a gate and its history, or inspect a single committed witness.",
        vec![str_arg("gate_id", "Canonical gate ID, alias or gtr_ record ID.", true),
             str_arg("as_of", "Limit the search to this retained anchor.", false)],
        None,
    );
    add_daemon(
        "oracle.verify",
        "oracle_verify",
        "Verify both CAS objects of an installed capture. Defaults to the active version. Requires operator read access.",
        vec![
            Argument { position: Some(0), ..str_arg("oracle_id", "Installed capture identifier.", true) },
            number_arg("oracle_version", "Exact positive version, including superseded versions."),
            str_arg("expected_digest", "Independently pinned record digest in lowercase hexadecimal.", false),
        ],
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
        "tariff.capture.show",
        "tariff_capture_show",
        "Show the cited capture rule and holding period. Unattributed fuel stays in system value.",
        vec![
            str_arg("term", "Owner-declared value term or fuel.CID.YYYY for a Page 520 filer.", true),
            str_arg("as_of", "Retained evidence anchor.", false),
            bool_arg("allow_older_cut", "Permit an explicitly selected older ready cut."),
        ],
        None,
    );
    for (verb, handler, stage, description) in [
        ("tariff.bill.prepare", "tariff_bill_prepare", Some("prepare"), "Prepare a simulated agreement bill or an adjustment from an adopted correction."),
        ("tariff.bill.check", "tariff_bill_check", None, "Check agreement, service period, prior receipts and rate authority."),
    ] {
        add_daemon(verb, handler, description, vec![
            str_arg("system", "Commercial system SYS- identifier.", true),
            str_arg("shipper", "Shipper on the agreement.", true),
            str_arg("agreement", "Service agreement sa_ identifier.", true),
            str_arg("month", "Original production month PMyyyy-mm.", true),
            str_arg("adjustment_of", "Immutable original bil_ receipt, paired with source vintage.", false),
            str_arg("source_vintage", "Adopted correction claim, paired with adjustment-of.", false),
        ], stage);
    }
    for (verb, handler, stage, description) in [
        ("tariff.true-up.prepare", "tariff_true_up_prepare", Some("prepare"), "Prepare a simulated tracker roll-forward under a pinned clause."),
        ("tariff.true-up.check", "tariff_true_up_check", None, "Check tracker deadlines, rate bounds and retained credits."),
    ] {
        add_daemon(verb, handler, description, vec![
            str_arg("trk", "Tracker trk_ identifier.", true),
            str_arg("period", "Tracker period PMyyyy-mm.", true),
        ], stage);
    }
    for (verb, handler, stage, description) in [
        ("prover.ppa.prepare", "prover_ppa_prepare", Some("prepare"), "Prepare a staged simulated correction. Adopt its ppa_ref separately in CELL-MEAS."),
        ("prover.ppa.check", "prover_ppa_check", None, "Check the meter, tariff clock and predecessor without reserving a key."),
    ] {
        add_daemon(verb, handler, description, vec![
            str_arg("point_or_meter", "Synthetic measurement point.", true),
            str_arg("production_month", "Original production month PMyyyy-mm.", true),
            str_arg("source_vintage", "Claim ID of the staged correction.", true),
            str_arg("expect_predecessor", "Claim ID of the effective measurement.", true),
        ], stage);
    }
    add_daemon(
        "prover.fuel.show",
        "prover_fuel_show",
        "Show Form 2 evidence or measured synthetic fuel. Annual filings are never imputed to a month.",
        vec![
            str_arg("system", "Form 2 CID or installed synthetic sys_ identifier.", true),
            str_arg("period", "Filing year or month, or the configured synthetic month or gas day.", true),
            str_arg("as_of", "Retained filing or measurement anchor.", false),
            bool_arg("allow_older_cut", "Permit an explicitly identified older ready filing cut."),
        ],
        None,
    );
    add_daemon(
        "prover.lauf-posterior.run",
        "prover_lauf_posterior_run",
        "Compute a signed gas balance or a non-binding independent-meter reconciliation.",
        vec![
            str_arg("system", "Installed synthetic sys_ identifier.", true),
            str_arg("period", "Production month YYYY-MM or gas day YYYY-MM-DD.", true),
            str_arg("level", "E0 for parity or E1 for weighted least squares.", true),
            str_arg("as_of", "Retained measurement anchor.", false),
            str_arg("use", "Diagnostic use only. Attribution, allocation, editing and sealed queries are refused.", false),
        ],
        None,
    );
    add_daemon(
        "batch.apportionment.show",
        "batch_apportionment_show",
        "Apportion one oil segment for a month under the plan's filed rule. Shows every award, the shipper swap check and whether you have prepared it.",
        vec![
            str_arg("seg", "Installed synthetic SEG- identifier.", true),
            str_arg("month", "Nomination month, YYYY-MM.", true),
        ],
        None,
    );
    for (verb, handler, month, stage, description) in [
        ("batch.apportionment.prepare", "batch_apportionment_prepare", "month", Some("prepare"), "Prepare one segment's apportionment for review. Shippers are not notified and no line space is assigned."),
        ("batch.apportionment.check", "batch_apportionment_check", "month", None, "Check an apportionment against the filed rule and capacity without reserving a key."),
        ("batch.cycle.prepare", "batch_cycle_prepare", "period", Some("prepare"), "Prepare a pumping cycle for review: the filed grade order, with every batch tendered while the cycle was open."),
        ("batch.cycle.check", "batch_cycle_check", "period", None, "Check a cycle's grades and minimum batch sizes without reserving a key."),
    ] {
        add_daemon(verb, handler, description, vec![
            str_arg("seg", "Installed synthetic SEG- identifier.", true),
            str_arg(month, "Nomination month, YYYY-MM.", true),
        ], stage);
    }
    add_daemon(
        "batch.position.show",
        "batch_position_show",
        "Locate a batch along its segment at constant flow, with its computed arrival.",
        vec![
            Argument { position: Some(0), ..str_arg("batch_id", "Installed synthetic btch_ identifier.", true) },
            number_arg("at_unix_secs", "Time to evaluate, in Unix seconds. Defaults to the plan's clock."),
        ],
        None,
    );
    add_daemon(
        "batch.qbank.show",
        "batch_qbank_show",
        "Settle a month's quality bank. The blend comes from conserved volume, mass and sulfur, and any residual names its holder.",
        vec![str_arg("month", "Quality-bank month, YYYY-MM.", true)],
        None,
    );
    add_daemon(
        "batch.linefill.show",
        "batch_linefill_show",
        "Show who holds title to the oil that fills the line, by lot, with return obligations. Custody alone never gives title.",
        vec![
            str_arg("shipper", "Show only this shipper's lots.", false),
            str_arg("seg", "Show only this SEG- segment.", false),
        ],
        None,
    );
    add_daemon(
        "linepack.solve.run",
        "linepack_solve_run",
        "Run the installed gas network through its day: pressures, flows, stored gas, station work and every customer's lowest pressure.",
        vec![],
        None,
    );
    add_daemon(
        "linepack.whatif.run",
        "linepack_whatif_run",
        "Run the same day with extra events, such as a station trip, and compare each customer's lowest pressure with the plan.",
        vec![str_arg("events", "Events separated by semicolons, each an hour and what happens: `12 stop midway; 15 start midway`.", true)],
        None,
    );
    add_daemon(
        "linepack.inventory.get",
        "linepack_inventory_get",
        "Show the gas each pipe holds when the installed network has settled, and how well its change over a day can be known.",
        vec![str_arg("unsure", "How far off each kind of input may be, nine times out of ten: pressure_pa, drift_pa (by the end of the day), take_percent, efficiency_percent and temperature_k, each as name=value. One left out is taken as exact.", false)],
        None,
    );
    add_daemon(
        "linepack.capacity.run",
        "linepack_capacity_run",
        "Find the most gas one customer can take before a pressure floor, a station's power or another limit stops it.",
        vec![str_arg("place", "The customer's place name in the installed network.", true)],
        None,
    );
    add_daemon(
        "linepack.contract.explain",
        "linepack_contract_explain",
        "Measure which steps are the cheapest that work the installed run out accurately enough, and why every other was passed over.",
        vec![str_arg("within", "How far off an answer may be: swing_percent, pressure_pa and work_percent, each as name=value. Left out, they are 1, 50000 and 1.", false)],
        None,
    );
    add_daemon(
        "linepack.surge.check",
        "linepack_surge_check",
        "Follow the pressure wave of a valve closing on a level liquid line and check its peak against the limit.",
        vec![str_arg("line", "The line and its valve: length_m, bore_m, wave_m_s, density_kg_m3, friction, head_m, speed_m_s, shut_s, limit_pa and vapour_pa (the pressure at which the liquid boils, from a vacuum), each as name=value.", true)],
        None,
    );
    add_daemon(
        "books.book.list",
        "books_book_list",
        "List synthetic FERC books on the M1 daemon.",
        vec![],
        None,
    );
    add_daemon(
        "books.slot.show",
        "books_slot_show",
        "Show approved workpapers and shadow keys. Select a listed cut with --outbox-at and --approved-digest for the signed synthetic outbox.",
        vec![
            str_arg("book", "Synthetic book id.", true),
            str_arg("period", "Production month, YYYY-MM.", true),
            str_arg("outbox_at", "Recorded anchor or ledger digest from outbox_cuts. Requires --approved-digest.", false),
            str_arg("approved_digest", "Exact approved workpaper digest for --outbox-at.", false),
            str_arg("outbox_digest", "Require the signed month digest from the same outbox_cuts row. Use with --outbox-at and --approved-digest.", false),
            bool_arg("station_detail", "Include the approved station report alongside the signed outbox. Requires --outbox-at and --approved-digest."),
        ],
        None,
    );
    add_daemon(
        "books.slot.check",
        "books_slot_check",
        "Check the approved tax and collection slots against the shadow fold.",
        vec![
            str_arg("book", "Synthetic book id.", true),
            str_arg("period", "Production month, YYYY-MM.", true),
        ],
        None,
    );
    add_daemon(
        "books.trial-balance.show",
        "books_trial_balance_show",
        "Show the monthly shadow trial balance in USD cents, including prior reversals.",
        vec![
            str_arg("book", "Synthetic book id.", true),
            str_arg("period", "Production month, YYYY-MM.", true),
        ],
        None,
    );
    add_daemon(
        "books.trial-balance.explain",
        "books_trial_balance_explain",
        "Explain an account through the shadow register and approval references.",
        vec![
            str_arg("book", "Synthetic book id.", true),
            str_arg("period", "Production month, YYYY-MM.", true),
            str_arg("account", "FERC account code.", true),
        ],
        None,
    );
    add_daemon(
        "books.close.status",
        "books_close_status",
        "Check the synthetic close, linked billing evidence and missing inputs.",
        vec![
            str_arg("book", "Synthetic book id.", true),
            str_arg("period", "Production month, YYYY-MM.", true),
        ],
        None,
    );
    add_daemon(
        "books.metric-bridge.run",
        "books_metric_bridge_run",
        "Explain the revenue change by contract using the approved LMDI factors and signed additive lines.",
        vec![
            str_arg("book", "Synthetic book id.", true),
            str_arg("period", "Production month, YYYY-MM.", true),
        ],
        None,
    );
    add_daemon(
        "books.metric.run",
        "books_metric_run",
        "Compute a named metric from approved workpaper inputs. Use the matching metrics@1 definition for EBITDA, AdjustedEBITDA, DCF, Coverage, Leverage, ROIC, ReturnOnRateBase or EarnedEquityReturn.",
        vec![
            str_arg("book", "Synthetic book id.", true),
            str_arg("period", "Production month, YYYY-MM.", true),
            str_arg("metric", "Registered metric ID.", true),
            str_arg("definition", "Matching metrics@1 definition.", true),
        ],
        None,
    );
    add_daemon(
        "gate.run",
        "gate_run",
        "Verify a pinned CELL-GATE record or run an evaluator offline. Check reproduced for execution and cas_payload_verified for integrity. GATE-DATA-02 checks source tokens and locators for authorized filing history. A complete trace alone leaves the gate NOT-RUN.",
        vec![
            str_arg("gate_id", "Optional canonical gate ID for evaluator runs (GATE-RB-01|GATE-RB-05|GATE-SYS-01|GATE-CORE-12|GATE-DATA-02|GATE-DATA-04|KA-DATA-10).", false),
            str_arg("from_record", "Pinned CELL-GATE record ID (gtr_...) when replaying a witness record.", false),
            str_arg("anchor", "Retained input anchor (--cut). Defaults to the latest retained anchor for GATE-DATA-02.", false),
            str_arg("expected_digest", "Expected 64-hex witness, CAS, measured verdict, GATE-DATA-02 trace_digest or archive evaluation_digest (GATE-DATA-04 or KA-DATA-10).", false),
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
            str_arg("outcome", "Witness outcome (PASS|FAIL|NOT-RUN|KILL-TRIGGERED).", true),
            str_arg("reason", "Explain the outcome. Required for NOT-RUN.", false),
            str_arg("claim_kind", "Claim kind (K|R|D|P|F).", false),
            str_arg("commit", "Commit SHA.", false),
            str_arg("log_digest", "Optional 64-hex testlog BLAKE3 digest.", false),
            str_arg("trace_digest", "Optional 64-hex trace BLAKE3 digest.", false),
            str_arg("measured_denominators", "Assert the measured denominator count.", false),
            str_arg("subject", "Test subject shared by the selected measurements.", false),
            str_arg("scope", "Evidence scope.", false),
            str_arg("profile", "Pinned build profile.", false),
            str_arg("anchor", "Input anchor shared by the selected measurements.", false),
            str_arg("expected_digest", "Recompute a Ratebase composite against this verdict digest before registration.", false),
            str_arg("testlog", "KA-RB-01/M0 PASS requires a BD-076 review log. Supply a local file with --testlog-file.", false),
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
        "List active and declared reader question cards from registries/questions.toml.",
        vec![
            str_arg("reader", "Filter by reader code, such as AGENT, RATES, EXEC or CTRL.", false),
            bool_arg("coverage", "List questions through the requested milestone without an eligible recipe pass. Defaults to M0."),
            str_arg("milestone", "Filter by milestone (e.g. M0).", false),
            str_arg("match", "Substring filter on question ID or prose.", false),
        ],
        None,
    );
    add_daemon(
        "question.show",
        "question_show",
        "Show typed slots, modes, recipe, and expected refusals for one question card.",
        vec![Argument { position: Some(0), ..str_arg("question_id", "Question card ID (e.g. Q-RATES-02).", true) }],
        None,
    );
    let mut question_args = vec![
        Argument { position: Some(0), ..str_arg("question_id", "Question card ID (e.g. Q-RATES-02).", true) },
        str_arg("as_of", "Optional pinned anchor ID.", false),
        str_arg("from", "Q-AGENT-03 or Q-DATA-03 starting anchor, excluded from the changes.", false),
        str_arg("to", "Q-AGENT-03 or Q-DATA-03 ending anchor, included in the changes. Defaults to the selected cut.", false),
        choice_arg("oracle", "Q-RATES-01 compares captured cells from the final RM26-6 workpaper by default. Select nopr for the proposal.", &["nopr", "final"]),
        bool_arg("allow_older_cut", "Permit a retained workpaper or census anchor. Current disclosure rights still apply."),
        str_arg("ka_id", "Q-RATES-06 gate ID (default KA-RB-02).", false),
        str_arg("commit", "Q-RATES-06 candidate revision (default HEAD).", false),
        str_arg("profile", "Q-RATES-06 build profile (default m0).", false),
    ];
    for card in fpline_verbs::CanonicalQuestions::embedded().cards().iter().filter(|c| c.status == "active") {
        for slot in &card.slots {
            if question_args.iter().any(|a| a.name == slot.name) { continue; }
            let help = format!("{} selector. See question show for each card's defaults.", slot.kind);
            question_args.push(match slot.kind.as_str() {
                "books_id" => str_arg(&slot.name, "Q-FA-01/03/04 synthetic book, e.g. bk_gas. Requires the M1 service and operator read access.", false),
                "books_month" => str_arg(&slot.name, "Q-FA-01/03/04 production month, YYYY-MM.", false),
                "books_account" => str_arg(&slot.name, "Q-FA-01 FERC account, e.g. 254 or 407.4.", false),
                "books_rules" => str_arg(&slot.name, "Q-FA-04 named financial definitions, default metrics@1. Requires a revenue bridge on the same workpaper.", false),
                "year" => number_arg(&slot.name, &help),
                "source_feed" => str_arg(&slot.name,
                    "Q-DATA-01 requires an exact plan section (48.6) or named feed (ferc.552). Uses the latest catalogue.", false),
                "filing_subject" => str_arg(&slot.name, "Q-DATA-03 source key or FERC CID, for example ferc.ecollection or C001060.", false),
                "coverage_system" => str_arg(&slot.name,
                    "Q-DATA-04 installed system for D-14 coverage. Select one case with --company-id and --year if needed.", false),
                "ebb_pipeline" => str_arg(&slot.name, "Q-DATA-05 source key, e.g. ebb.gtn.", false),
                "ebb_dataset" => str_arg(&slot.name, "Q-DATA-05 installed archive feed, e.g. ebb.oac.", false),
                "retention_view" => str_arg(&slot.name, "Q-DATA-05 summary (default) or evidence (operator offline replay only).", false),
                "pct_page_size" => number_arg(&slot.name, "Q-REGR-01 visible movements per page (1 to 16, default 8). Start with --index-year alone."),
                "pct_cursor" => str_arg(&slot.name, "Q-REGR-01 next_cursor. Repeat --index-year with the same reader to retain the original filing cut.", false),
                "phmsa_opid" => str_arg(&slot.name, "Q-DATA-06 PHMSA operator ID, for example 47. Use --company-id for the FERC CID.", false),
                "fact_id" => str_arg(&slot.name, "Q-DATA-02 or Q-REGR-01 filing fact ID (ff_ and 64 lowercase hex digits).", false),
                "unix_seconds" => number_arg(&slot.name, if slot.name == "cut_unix_secs" {
                    "Decision time in UTC Unix seconds, no later than the selected anchor. Required for Q-DATA-06. For Q-DATA-02 require the latest known fact at this time."
                } else {
                    "Q-DATA-06 valid time in UTC Unix seconds. Defaults to the decision time."
                }),
                "witness_subject" => str_arg(&slot.name, "Q-DATA-06 admitted history or disclosure policy subject.", false),
                "disclosure_use" => object_arg(&slot.name,
                    "Q-DATA-06 internal-crosswalk typed disclosure use. Also accepts --disclosure-use-file."),
                _ => str_arg(&slot.name, &help, false),
            });
        }
    }
    add_daemon(
        "question.run",
        "question_run",
        "Run read/compute steps of a question card at one pinned anchor, stopping at the first write.",
        question_args,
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
            str_arg("source_key", "Source key identifier (e.g. ferc.ecollection).", true),
            object_arg("params", "Template parameters passed as repeatable --param key=value pairs."),
            bool_arg("link_check", "Emit deterministic LinkCheckPlan dry-run targets (Data, Terms, Robots) for --source-key."),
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
        vec![
            str_arg("tag", "Match an exact verification tag.", false),
            str_arg("family", "Match a whole source key or dotted family, e.g. phmsa.files.", false),
            str_arg("feeds", "Require this exact feed, e.g. crosswalk.identity or ferc.552.", false),
            choice_arg("licence", "Filter by catalogue licence class. A class alone grants no rights.",
                &["L0", "L1", "L2", "L3", "L4"]),
            choice_arg("access", "Filter by access category.",
                &["public_keyless", "keyed", "private", "walled"]),
        ],
        None,
    );
    add_daemon(
        "survey.coverage.show",
        "survey_coverage_show",
        "Read the D-14 gas boundary panel, heat basis and independence for one owner-configured system. A failed panel returns 254 with all 15 windows. This read never promotes a slot.",
        vec![
            Argument { position: Some(0), ..str_arg("system", "Exact system ID from the filing declaration.", true) },
            str_arg("company_id", "FERC CID to disambiguate systems.", false),
            number_arg("year", "Filing case year to select one declaration. The panel states its last complete year."),
            str_arg("as_of", "Retained evidence anchor. Current disclosure rights still apply.", false),
        ],
        None,
    );
    add_daemon(
        "survey.source.show",
        "survey_source_show",
        "Show a registered §46 SourceCard by source_key (refuses 240 NoSourceCard if absent).",
        vec![
            Argument { position: Some(0), ..str_arg("source_key", "Registered source, e.g. ferc.ecollection or ebb.gtn.", true) },
            str_arg("dataset", "Show retained EBB history for this feed, e.g. ebb.oac. No collection.", false),
            str_arg("retention_view", "Public summary or operator evidence from the installed replay.", false),
            str_arg("as_of", "Retained evidence anchor for the selected dataset.", false),
        ],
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
        "survey.provenance.show",
        "survey_provenance_show",
        "Verify CELL-SRC raw bytes or a CELL-FIL filing fact. For extracted facts, inspect extraction.coordinate and source_trace_verified. Older operator rows verify stored bytes only. Refusals include 242 SchemaDrift, 246 NoProvenanceChain and 247 ReparseMismatch.",
        vec![
            Argument { position: Some(0), ..str_arg("fact_id", "Fact identifier, raw_ identifier, or source SHA-256.", true) },
            str_arg("as_of", "Optional retained anchor ID cut.", false),
            str_arg("expected_sha256", "Optional 64-hex expected raw SHA-256 (disagreement refuses 247 ReparseMismatch).", false),
        ],
        None,
    );
    add_daemon(
        "survey.raw.get",
        "survey_raw_get",
        "Retrieve verified source bytes at a retained anchor. Large objects support hex pages with --limit and --byte-offset.",
        vec![
            Argument { position: Some(0), ..str_arg("raw_id", "Source SHA-256 (64 hex digits, optionally prefixed with sha256:) or raw_ identifier.", true) },
            number_arg("limit", "Return up to 262144 bytes in raw_hex. A null next_offset marks the last page."),
            number_arg("byte_offset", "Start at next_offset. Continuations need --limit, --as-of and the source SHA-256 as identifier or --expected-sha256."),
            str_arg("as_of", "Optional retained anchor ID cut.", false),
            str_arg("expected_sha256", "Optional 64-hex expected raw SHA-256 (disagreement refuses 247 ReparseMismatch).", false),
        ],
        None,
    );
    add_daemon(
        "survey.vintage.list",
        "survey_vintage_list",
        "List ordered distinct vintages, schema quarantine counts, and transport vs. coverage state for a harvested series (BD-051).",
        vec![
            str_arg("source_key", "Source key identifier.", true),
            str_arg("respondent_id", "Respondent identifier (e.g. C000640).", true),
            str_arg("schedule", "Schedule or table identifier (e.g. p.521).", true),
            str_arg("concept_or_line", "Concept or line code.", true),
            str_arg("period_key", "Reporting period key (e.g. FY2025).", true),
            object_arg("bundle", "Optional structured BD-051 vintage store bundle (--bundle-json / --bundle-file)."),
            array_arg("facts", "Optional HarvestFactRecord array (--facts-json / --facts-file)."),
            array_arg("amendments", "Optional AmendmentEdge array (--amendments-json / --amendments-file)."),
        ],
        None,
    );
    add_daemon(
        "survey.vintage.diff",
        "survey_vintage_diff",
        "Compute typed schedule/concept differences between two vintages respecting NamedSchedules partial amendments (BD-051).",
        vec![
            str_arg("source_key", "Source key identifier.", true),
            str_arg("respondent_id", "Respondent identifier.", true),
            str_arg("from_vintage", "Baseline vintage ID (also accepts --from).", true),
            str_arg("to_vintage", "Target vintage ID (also accepts --to).", true),
            object_arg("bundle", "Optional structured BD-051 vintage store bundle (--bundle-json / --bundle-file)."),
            array_arg("facts", "Optional HarvestFactRecord array (--facts-json / --facts-file)."),
            array_arg("amendments", "Optional AmendmentEdge array (--amendments-json / --amendments-file)."),
        ],
        None,
    );
    add_daemon(
        "survey.vintage.get",
        "survey_vintage_get",
        "Use --fact-id with --anchor for a retained filing. For a supplied series, --source-key, --respondent-id, --schedule, --concept-or-line, --period-key and --as-of are all required (§47.7, BD-051).",
        vec![
            str_arg("fact_id", "Retained ff_ filing fact. Requires --anchor and excludes supplied series inputs.", false),
            number_arg("cut_unix_secs", "For --fact-id, also require the latest known fact at this decision time (UTC Unix seconds)."),
            str_arg("source_key", "Source key identifier.", false),
            str_arg("respondent_id", "Respondent identifier.", false),
            str_arg("schedule", "Schedule or table identifier.", false),
            str_arg("concept_or_line", "Concept or line code.", false),
            str_arg("period_key", "Reporting period key.", false),
            str_arg("as_of", "Series decision or public-availability timestamp (Unix seconds or ISO-8601 UTC).", false),
            choice_arg("read_mode", "Read mode label: operational (default) or historical.", &["operational", "historical"]),
            number_arg("cut_seq", "Operational admission sequence. May narrow the anchor cut. Widening it refuses 208."),
            str_arg("anchor", "Pin a CELL-SRC cut and verify the selected fact's raw source and receipt against retained bytes.", false),
            str_arg("policy", "Vintage policy: as_originally_filed | latest_as_known_at | as_used_by:<order> (omission across restated vintages refuses 221).", false),
            str_arg("force_vintage", "Optional forced vintage ID checked for lookahead (refuses 208).", false),
            str_arg("explicit_historical_vintage", "Explicit complete historical vintage ID bypassing decision-facing staleness.", false),
            bool_arg("decision_facing", "Whether query is decision-facing (default true; enforces freshness 241 and schema quarantine 242)."),
            bool_arg("require_measured", "Refuse 245 ScheduledAsMeasured when selected vintage is an EBB ScheduledPosting."),
            bool_arg("require_resolved", "Require a single resolved fact. Ambiguous revisions or parser admissions refuse 207."),
            str_arg("expected_reparse_digest", "Optional 64-hex expected re-parse digest (mismatch refuses 247 ReparseMismatch).", false),
            object_arg("bundle", "Optional structured BD-051 vintage store bundle (--bundle-json / --bundle-file)."),
            array_arg("facts", "Optional HarvestFactRecord array (--facts-json / --facts-file)."),
            array_arg("amendments", "Optional AmendmentEdge array (--amendments-json / --amendments-file)."),
        ],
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
        "replay.bundle.check",
        "replay_bundle_check",
        "Read-only IW-10 precondition check twin for replay.bundle.prepare (evaluates all visible guards without mutating state or claiming a key).",
        vec![
            str_arg("anchor", "Published sealed-cut anchor ID (anc_...).", false),
            str_arg("class", "Requested replay class (integrity|decode|reproduce|reexecute).", false),
            str_arg("destination", "Optional separate failure-domain backup directory.", false),
            str_arg("destination_domain", "Separate failure-domain host identifier.", false),
            bool_arg("include_blinding_vault", "Include owner forecast blinding vault if present."),
        ],
        None,
    );
    add_daemon(
        "replay.bundle.show",
        "replay_bundle_show",
        "Show a sealed FMT-ERB-1 bundle manifest, lane join, absence list, and supported replay classes (BD-308).",
        vec![
            str_arg("erb_id", "Bundle ID (erb_...) or 64-hex bundle digest.", true),
            str_arg("expected_digest", "Require this full 64-hex bundle digest.", false),
            str_arg("destination", "Read the manifest from this backup directory.", false),
        ],
        None,
    );
    add_daemon(
        "replay.bundle.verify",
        "replay_bundle_verify",
        "Verify a sealed FMT-ERB-1 bundle against bytes on a separate failure-domain destination, with optional clean-room projection rebuild check (BD-308).",
        vec![
            str_arg("erb_id", "Bundle ID (erb_...) or 64-hex bundle digest.", true),
            str_arg("expected_digest", "Require this full 64-hex bundle digest.", false),
            str_arg("destination", "Backup directory path to verify.", false),
            str_arg("destination_domain", "Separate failure-domain host identifier.", false),
            bool_arg("verify_rebuild", "Rebuild projections from bundle ledger segments into a clean temp dir and verify digest match."),
        ],
        None,
    );
    add_daemon(
        "replay.verify",
        "replay_verify",
        "Non-mutating deterministic replay verifying retained ledger segments, CAS digests, and scalar filing projection rebuild at an anchor cut (G/S/L; mismatch->614).",
        vec![
            str_arg("anchor", "Canonical retained anchor ID (anc_...).", true),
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
            str_arg("expected_digest", "Require this full 64-hex bundle digest before installation.", false),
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
            str_arg("calendar", "Reference calendar ID CAL-NAESB-CCT. An uninstalled ID refuses.", false),
            str_arg("cycle", "Show reference nomination, confirmation, scheduled and flow instants for TIM, EVE, ID1, ID2 or ID3.", false),
            bool_arg("include_nonotice", "Include the separate no-notice estimate and monthly revision deadlines."),
            str_arg("nonotice_published_unix", "No-notice publication time in Unix seconds.", false),
            str_arg("nonotice_available_unix", "No-notice availability in Unix seconds. Requires publication time.", false),
        ],
        None,
    );
    add_daemon(
        "units.basis.list",
        "units_basis_list",
        "List exact §38.2 rational conversion constants and declared unit/basis declarations from fpline-units (BD-014).",
        vec![
            str_arg("kind", "Optional unit kind filter (e.g. energy, std_gas_volume, liq_volume, duration, power, length).", false),
            bool_arg("registered", "List owner-installed bases and citations for the configured internal reader."),
            str_arg("basis", "Select an installed basis by exact ID.", false),
            str_arg("tariff", "Filter installed bases by exact TRF- source reference.", false),
        ],
        None,
    );
    add_daemon(
        "units.conversion.run",
        "units_conversion_run",
        "Perform an exact rational unit conversion without floating point, refusing implicit heating values (181), missing gas/liquid bases (180), or undeclared units (184) (BD-014).",
        vec![
            str_arg("value", "Exact signed decimal value string (no f64 rounding).", true),
            str_arg("from", "Source unit symbol (e.g. Dth, MMBtu, GJ, Mcf, bbl, kPa, psia, Pa, h, s, mi, m).", true),
            str_arg("to", "Target declared unit symbol.", true),
            bool_arg("same_base", "Acknowledge identical pressure/temperature base when converting Mcf<->10^3m3 or bbl<->m3."),
            str_arg("from_basis", "Installed source basis ID. Requires to_basis and excludes same_base.", false),
            str_arg("to_basis", "Installed target basis ID. Requires from_basis.", false),
            bool_arg("ideal", "Apply the ideal gas pressure and temperature ratio for two named gas bases. The result is modelled and uncalibrated."),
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
            str_arg("compare_to", "Second scheme:value to join at the same cut and valid time. Requires an admitted history.", false),
            str_arg("link_id", "Restrict a single lookup to a specific admitted link.", false),
            object_arg("disclosure_use", "Internal crosswalk disclosure use. CLI accepts --disclosure-use-file."),
            str_arg("history_id", "Optional admitted CELL-FIL crosswalk_history subject.", false),
            str_arg("policy_id", "Disclosure policy subject (required with history_id).", false),
            str_arg("cut_unix_secs", "Knowledge cut UTC Unix seconds (required with history_id).", false),
            str_arg("valid_at_unix_secs", "Valid-time UTC Unix seconds for bitemporal crosswalk lookup.", false),
            str_arg("join_floor", "Numeric minimum confidence in [0,1]. Comparisons default to 0.98 and require known links.", false),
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
            str_arg("join_floor", "Numeric minimum confidence in [0,1] for a decision join.", false),
            object_arg("disclosure_use", "Internal crosswalk disclosure use. CLI accepts --disclosure-use-file."),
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
    add_daemon(
        "stamp.draft.check",
        "stamp_draft_check",
        "Read-only IW-10 precondition check twin for stamp.draft.prepare (evaluates all visible guards without mutating CAS or claiming a key).",
        vec![
            str_arg("rules_id", "Admitted CELL-FIL p700 rules/spec subject.", false),
            str_arg("policy_id", "Admitted CELL-FIL disclosure policy subject.", false),
            str_arg("cut_unix_secs", "Explicit integer UTC Unix seconds knowledge cut.", false),
            str_arg("audience", "Target disclosure audience (internal|public).", false),
            str_arg("as_of", "Optional published anchor ID capping replay.", false),
            str_arg("expect_anchor", "Optional checked witness anchor.", false),
        ],
        None,
    );
    add_daemon(
        "effect.prepare",
        "effect_prepare",
        "Prepare a registered recontract decision in an admitted Gym window, or answer the previous review.",
        vec![
            Argument { position: Some(0), required: true,
                ..choice_arg("family", "Registered effect family.", &["recontract"]) },
            Argument { required: true, ..object_arg("body", "Choice, term in months, recipient and purpose.") },
            str_arg("expect_anchor", "Require the current authorized docket anchor.", false),
            str_arg("remediation", "Digest of the remediating claim on an eligible successor.", false),
        ],
        Some("recontract"),
    );
    add_daemon(
        "effect.reconcile",
        "effect_reconcile",
        "Probe an indeterminate simulated delivery under a separate repair key. Never dispatch again.",
        vec![Argument { position: Some(0), ..str_arg("original", "Original business key.", true) }],
        Some("probe"),
    );
    add_daemon(
        "effect.list",
        "effect_list",
        "Group visible pending effects by family, including Gym holds and questions.",
        vec![
            Argument { required: true, ..bool_arg("awaiting_release", "List pending effects.") },
            str_arg("family", "Restrict to an installed family: bill, trueup, apr, cyc or recontract.", false),
            str_arg("since", "Retained anchor before a preparation or witness change.", false),
        ],
        None,
    );
    add_daemon(
        "effect.status",
        "effect_status",
        "Inspect a simulation effect, its digest and the freshness of its evidence.",
        vec![Argument { position: Some(0), ..str_arg("target", "Effect ID or preparation key.", true) }],
        None,
    );
    add_daemon(
        "effect.withdraw",
        "effect_withdraw",
        "Withdraw a pending simulation effect with its current digest. Other worlds refuse.",
        vec![
            Argument { position: Some(0), ..str_arg("target", "Effect ID.", true) },
            str_arg("expect_digest", "Digest from effect status.", true),
        ],
        Some("withdraw"),
    );
    add_daemon(
        "effect.check",
        "effect_check",
        "Generic IW-10 check twin for effect families (`effect check <family> --body <json>`); authorizes first, evaluates visible guards without stopping, never previews approvers or advances Gym time.",
        vec![
            Argument {
                position: Some(0),
                ..str_arg("family", "Effect family identifier (e.g. rate_filing, withdraw, reconcile).", true)
            },
            str_arg("body", "JSON effect body object to evaluate against visible guards.", false),
            bool_arg("tainted", "Simulate a tainted session for Q-AGENT-04 302 authorization-first verification."),
        ],
        None,
    );

    let outputs = output_contracts(&verbs, &bindings)?;
    Ok(SurfaceCatalog::new(&verbs, &refusals, bindings, handlers, outputs)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::parse_daemon_command;
    use fpline_verbs::DocsFilter;
    use std::collections::BTreeSet;

    #[test]
    fn effect_prepare_declares_intent_and_narrows_it_at_release() {
        let snapshot = Snapshot::embedded().unwrap();
        let catalog = build(&snapshot).unwrap();
        let output = catalog.output_schema("effect.prepare").unwrap();
        let schema =
            crate::invoke(&[], &["effect", "prepare", "--schema"], &catalog, &snapshot).unwrap();
        assert_eq!(schema.data.get("schema"), Some(output));
        assert!(
            matches!(output.get("required"), Some(JsonValue::Array(keys))
            if keys.contains(&JsonValue::string("intent")))
        );

        // Discovery reads the top-level properties before evaluating a stage.
        fn intent(node: &JsonValue) -> &JsonValue {
            node.get("properties").unwrap().get("intent").unwrap()
        }
        assert_eq!(
            intent(output),
            &json::parse(br#"{"type":["string","null"],"pattern":"^[0-9a-f]{64}$"}"#).unwrap()
        );
        let guard = output
            .get("if")
            .unwrap()
            .get("properties")
            .unwrap()
            .get("stage")
            .unwrap();
        let stages = guard
            .get("enum")
            .and_then(|items| match items {
                JsonValue::Array(list) => Some(list),
                _ => None,
            })
            .expect("release stage names");
        let stages: BTreeSet<_> = stages.iter().map(|s| s.as_str().unwrap()).collect();
        assert_eq!(
            stages,
            BTreeSet::from([
                "released",
                "dispatched",
                "receipted",
                "reconciled",
                "indeterminate",
                "confirmed_not_applied"
            ])
        );
        let released = output.get("then").unwrap();
        let pending = output.get("else").unwrap();
        let act = JsonValue::Array(vec![JsonValue::string("sim_act")]);
        assert_eq!(released.get("required"), Some(&act));
        assert_eq!(
            intent(released),
            &json::parse(br#"{"type":"string","pattern":"^[0-9a-f]{64}$"}"#).unwrap()
        );
        assert_eq!(pending.get("not").unwrap().get("required"), Some(&act));
        assert_eq!(
            intent(pending),
            &json::parse(br#"{"type":"null"}"#).unwrap()
        );
    }

    #[test]
    fn persistence_contract_reaches_agent_discovery() {
        let snapshot = Snapshot::embedded().unwrap();
        let catalog = build(&snapshot).unwrap();
        let id = "ratebase.screen.run";
        let docs = json::parse(&catalog.robot_docs(DocsFilter::Verb(id)).unwrap()).unwrap();
        let Some(JsonValue::Array(rows)) = docs.get("verbs") else { panic!("missing robot docs") };
        assert_eq!(rows.len(), 1);
        let output = rows[0].get("output_schema").unwrap();
        assert_eq!(output, catalog.output_schema(id).unwrap());
        assert!(output.get("$defs").unwrap().get("persistence").is_some());
        let schema = crate::invoke(&[], &["ratebase", "screen", "run", "--schema"], &catalog, &snapshot).unwrap();
        assert_eq!(schema.data.get("schema"), Some(output));
        for code in [201, 221, 272] { assert!(catalog.validate_refusal(id, code).is_ok()); }
    }

    #[test]
    fn freight_batch_contract_reaches_agent_discovery() {
        let snapshot = Snapshot::embedded().unwrap();
        let catalog = build(&snapshot).unwrap();
        let id = "tariff.ceiling.run";
        let docs = json::parse(&catalog.robot_docs(DocsFilter::Verb(id)).unwrap()).unwrap();
        let Some(JsonValue::Array(rows)) = docs.get("verbs") else { panic!("missing robot docs") };
        assert_eq!(rows.len(), 1);
        let input = rows[0].get("input_schema").unwrap().get("properties").unwrap();
        assert_eq!(input.get("invoice_batch").unwrap().get("type").and_then(JsonValue::as_str), Some("object"));
        let output = rows[0].get("output_schema").unwrap();
        assert_eq!(output, catalog.output_schema(id).unwrap());
        let schema = crate::invoke(&[], &["tariff", "ceiling", "run", "--schema"], &catalog, &snapshot).unwrap();
        assert_eq!(schema.data.get("schema"), Some(output));
        let defs = output.get("$defs").unwrap();
        for name in ["invoice_batch", "invoice_screen", "line", "amounts", "ticket", "ticket_screen", "ticket_row",
            "rate_reference", "rate_screen", "rate_ticket", "registers", "revenue_screen", "revenue_row",
            "settlement", "allocation", "ap_controls", "ap_balance", "settlement_screen", "settlement_amounts",
            "freight_csv", "csv_ticket_columns", "csv_line_columns", "csv_ap_columns"] {
            assert!(defs.get(name).unwrap().get("required").is_some());
        }
        let versions = defs.get("invoice_batch").unwrap().get("properties").unwrap().get("schema").unwrap();
        assert_eq!(versions.get("enum"), Some(&JsonValue::Array(vec![
            JsonValue::string("fpline.freight-invoices/1"), JsonValue::string("fpline.freight-invoices/2"),
            JsonValue::string("fpline.freight-invoices/3"), JsonValue::string("fpline.freight-invoices/4"),
            JsonValue::string("fpline.freight-invoices/5"),
        ])));
        for code in [201, 272, 706, 707] { assert!(catalog.validate_refusal(id, code).is_ok()); }
    }

    #[test]
    fn exposure_schema_and_portfolio_example_are_discoverable() {
        let snapshot = Snapshot::embedded().unwrap();
        let catalog = build(&snapshot).unwrap();
        let id = "legal.exposure.show";
        let schema = json::parse(include_bytes!("../catalog/legal-exposure.schema.json")).unwrap();
        assert_eq!(catalog.output_schema(id).unwrap(), &schema);
        let offline = crate::invoke(&[], &["legal", "exposure", "show", "--schema"], &catalog, &snapshot).unwrap();
        assert_eq!(offline.data.get("schema"), Some(&schema));
        let docs = json::parse(&catalog.robot_docs(DocsFilter::Verb(id)).unwrap()).unwrap();
        assert!(matches!(docs.get("verbs"), Some(JsonValue::Array(rows))
            if rows.len() == 1 && rows[0].get("output_schema") == Some(&schema)));
        let registry = Registry::load("offline-verbs.toml", VERBS).unwrap();
        let fpline_verbs::Rows::Verbs(rows) = registry.rows() else { panic!("verb rows") };
        let example = rows.iter().find(|r| r.id == id).unwrap().examples.iter()
            .find(|e| e.argv.iter().any(|v| v == "portfolio")).unwrap();
        let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let mut args = example.argv[1..].to_vec();
        let i = args.iter().position(|s| s == "--calendar-file").unwrap() + 1;
        args[i] = sample.join(&args[i]).to_string_lossy().into_owned();
        let words = args.iter().map(String::as_str).collect::<Vec<_>>();
        let cmd = parse_daemon_command(&words, &catalog).unwrap().unwrap();
        assert_eq!(cmd.verb, id);
        assert_eq!(cmd.args["reserve_usd"].as_str(), Some("8000000.00"));
        assert_eq!(cmd.args["calendar_json"].as_str(), Some(include_str!("../../../fixtures/tariff/reghazard/calendar_bd127.json")));
        assert!(!cmd.args.contains_key("accrual"));
        assert!(schema.get("$defs").unwrap().get("accrual_input").is_some());
        let example = rows.iter().find(|r| r.id == id).unwrap().examples.iter()
            .find(|e| e.argv.iter().any(|v| v == "--accrual-file")).unwrap();
        let mut args: Vec<_> = example.argv[1..].iter().filter(|s| s.as_str() != "--json").cloned().collect();
        for name in ["--calendar-file", "--accrual-file"] {
            let i = args.iter().position(|s| s == name).unwrap() + 1;
            args[i] = sample.join(&args[i]).to_string_lossy().into_owned();
        }
        let mut words = args.iter().map(String::as_str).collect::<Vec<_>>();
        let file = parse_daemon_command(&words, &catalog).unwrap().unwrap();
        let schedule = include_str!("../../../fixtures/tariff/reghazard/accrual_bd1001.json");
        assert_eq!(file.args["accrual"], json::parse(schedule.as_bytes()).unwrap());
        let i = words.iter().position(|s| *s == "--accrual-file").unwrap();
        words[i] = "--accrual";
        words[i + 1] = schedule;
        assert_eq!(parse_daemon_command(&words, &catalog).unwrap().unwrap().args, file.args);
        words.extend(["--accrual", "{}"]);
        assert!(parse_daemon_command(&words, &catalog).is_err());
        words.truncate(i + 2);
        words[i + 1] = "[]";
        assert!(parse_daemon_command(&words, &catalog).is_err());
    }

    #[test]
    fn packet_output_contracts_reach_the_installed_catalog() {
        let snapshot = Snapshot::embedded().unwrap();
        let catalog = build(&snapshot).unwrap();
        for (verb, schema, fields) in [
            ("packet.check", include_bytes!("../catalog/packet-check.schema.json").as_slice(),
                ["ready", "preconditions", "policy_epoch", "witnesses"]),
            ("packet.prepare", include_bytes!("../catalog/packet-prepare.schema.json").as_slice(),
                ["packet_id", "already_prepared", "screen_ref", "cas_blake3"]),
        ] {
            let output = catalog.output_schema(verb).unwrap();
            assert_eq!(output, &json::parse(schema).unwrap());
            let (_, action) = verb.split_once('.').unwrap();
            let offline = crate::invoke(&[], &["packet", action, "--schema"], &catalog, &snapshot).unwrap();
            assert_eq!(offline.data.get("schema"), Some(output));
            let docs = json::parse(&catalog.robot_docs(DocsFilter::Verb(verb)).unwrap()).unwrap();
            assert!(matches!(docs.get("verbs"), Some(JsonValue::Array(rows)) if rows.len() == 1
                && rows[0].get("output_schema") == Some(output)
                && rows[0].get("mcp_cluster").and_then(JsonValue::as_str) == Some("packet")));
            for field in fields {
                assert!(matches!(output.get("required"), Some(JsonValue::Array(keys))
                    if keys.contains(&JsonValue::string(field))));
                assert!(output.get("properties").unwrap().get(field).is_some());
            }
            assert!(output.get("then").is_some() && output.get("else").is_some());
        }
    }

    #[test]
    fn installed_meter_tariff_coverage_and_book_examples_reach_daemon_routes() {
        let catalog = build(&Snapshot::embedded().unwrap()).unwrap();
        let registry = Registry::load("offline-verbs.toml", VERBS).unwrap();
        let fpline_verbs::Rows::Verbs(rows) = registry.rows() else { panic!("verb rows") };
        let mut seen = BTreeSet::new();
        for row in rows.iter().filter(|v| v.id.starts_with("prover.") || v.id.starts_with("books.")
            || v.id.starts_with("tariff.bill.") || v.id.starts_with("tariff.true-up.")
            || v.id.starts_with("batch.") || v.id.starts_with("linepack.")
            || matches!(v.id.as_str(), "survey.coverage.show" | "tariff.capture.show")) {
            let mut distinct = BTreeSet::new();
            for example in &row.examples {
                // Global output options are consumed before domain parsing.
                let words: Vec<_> = example.argv.iter().skip(1).map(String::as_str)
                    .filter(|w| !matches!(*w, "--json" | "--human")).collect();
                let cmd = parse_daemon_command(&words, &catalog).unwrap_or_else(|e|
                    panic!("{}: {words:?} failed with {e}", row.id)).expect("live command");
                assert_eq!(cmd.verb, row.id.replace('-', "_"));
                assert_eq!(cmd.idempotency_key.is_some(), row.key_family.is_some());
                assert!(!cmd.args.contains_key("key"));
                assert!(distinct.insert(&example.argv));
            }
            assert!(distinct.len() >= 2);
            seen.insert(row.id.as_str());
        }
        for id in ["prover.ppa.prepare", "prover.ppa.check", "prover.lauf-posterior.run",
                   "tariff.bill.prepare", "tariff.bill.check", "tariff.true-up.prepare", "tariff.true-up.check",
                   "books.trial-balance.explain", "books.metric-bridge.run", "survey.coverage.show",
                   "batch.apportionment.prepare", "batch.apportionment.check", "batch.cycle.prepare", "batch.cycle.check",
                   "batch.apportionment.show", "batch.position.show", "batch.qbank.show", "batch.linefill.show",
                   "linepack.solve.run", "linepack.whatif.run", "linepack.inventory.get", "linepack.capacity.run", "linepack.surge.check",
                   "linepack.contract.explain"] {
            assert!(seen.contains(id), "missing {id}");
        }
    }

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
            if let Some(JsonValue::Object(input)) = v.get("input_schema")
                && let Some(JsonValue::Object(props)) = input.get("properties")
            {
                for name in props.keys() {
                    arg_names.insert(name.clone());
                }
            }
            descs.insert(id.clone(), desc);
            args_by_verb.insert(id, arg_names);
        }

        for recipe in [
            "ceiling", "pct", "kahn", "keystone", "census", "rev_cos", "rev_cos_persistence", "basis_review", "basis_coverage", "page700", "page700_restated", "page520", "cos_cohort",
            "ror_interval", "ror_stability", "rm26_6", "boundary_coverage", "ecollection_feed", "cross_schedule_fuel",
            "multiplier_notice", "workpaper_kahn", "lineage_kahn", "tariff_pct", "forecast_score",
            "rm26_report", "crosswalk_candidates", "crosswalk_em", "staff_roe_replay",
        ] {
            let rb_desc = descs.get("ratebase.screen.run").expect("ratebase.screen.run");
            assert!(rb_desc.contains(recipe), "missing recipe `{recipe}` in catalog description");
        }

        let cases: &[(&str, &[&str], &[&str])] = &[
            ("survey.source.list", &["survey", "source", "list", "--tag", "m0_catalog_manual_host_403",
                "--family", "phmsa.files", "--feeds", "crosswalk.identity", "--licence", "L0",
                "--access", "public_keyless"], &["tag", "family", "feeds", "licence", "access"]),
            ("time.gasday.show", &["time", "gasday", "show", "--date", "2027-07-01", "--calendar", "CAL-NAESB-CCT", "--cycle", "TIM", "--include-nonotice", "--peer-uid", "1000"], &["date", "calendar", "cycle", "include_nonotice"]),
            ("units.basis.list", &["units", "basis", "list", "--registered", "--tariff", "TRF-SYNTHETIC-US", "--basis", "BASE-US", "--peer-uid", "1000"], &["registered", "tariff", "basis"]),
            ("units.conversion.run", &["units", "conversion", "run", "--from", "Mcf", "--to", "10^3m3", "--value", "1000.00", "--from-basis", "BASE-US", "--to-basis", "BASE-CA", "--ideal", "--peer-uid", "1000"], &["from_basis", "to_basis", "ideal"]),
            ("doctor.run", &["doctor", "run", "--rebuild-projections", "--peer-uid", "1000"], &["rebuild_projections"]),
            ("replay.bundle.verify", &["replay", "bundle", "verify", "erb_1234", "--verify-rebuild", "--peer-uid", "1000"], &["erb_id", "verify_rebuild"]),
            ("reg.show", &["reg", "show", "18 CFR 342.3", "--as-of", "2025-07-01", "--reject-quarantined", "--peer-uid", "1000"], &["cite", "as_of", "reject_quarantined"]),
            ("reg.diff", &["reg", "diff", "--kind", "etariff", "--before-xml", "<a/>", "--after-xml", "<b/>", "--peer-uid", "1000"], &["kind", "before_xml", "after_xml"]),
            ("survey.source.check", &["survey", "source", "check", "ferc.ecollection", "--param", "month=11", "--param", "year=2026", "--link-check", "--peer-uid", "1000"], &["source_key", "params", "link_check"]),
            ("gate.run", &["gate", "run", "GATE-DATA-02", "--cut", "anc_0000000000000001", "--expected-digest", "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", "--peer-uid", "1000"], &["gate_id", "anchor", "expected_digest"]),
            ("survey.provenance.show", &["survey", "provenance", "show", "raw_0123456789abcdef", "--as-of", "anc_0000000000000001", "--expected-sha256", "0000000000000000000000000000000000000000000000000000000000000000", "--peer-uid", "1000"], &["fact_id", "as_of", "expected_sha256"]),
            ("survey.raw.get", &["survey", "raw", "get", "raw_0123456789abcdef", "--as-of", "anc_0000000000000001", "--peer-uid", "1000"], &["raw_id", "as_of"]),
            ("survey.raw.get", &["survey", "raw", "get", "aaaabbbbccccddddaaaabbbbccccddddaaaabbbbccccddddaaaabbbbccccdddd", "--as-of", "anc_0000000000000001", "--byte-offset", "4096", "--limit", "4096", "--peer-uid", "1000"], &["raw_id", "as_of", "byte_offset", "limit"]),
            ("survey.vintage.list", &["survey", "vintage", "list", "--source-key", "ferc.form2", "--respondent-id", "C000640", "--schedule", "p.521", "--concept-or-line", "l1", "--period-key", "FY2025", "--peer-uid", "1000"], &["source_key", "respondent_id", "schedule", "concept_or_line", "period_key"]),
            ("survey.vintage.diff", &["survey", "vintage", "diff", "--source-key", "ferc.form2", "--respondent-id", "C000640", "--from-vintage", "v1", "--to-vintage", "v2", "--peer-uid", "1000"], &["source_key", "respondent_id", "from_vintage", "to_vintage"]),
            ("survey.vintage.get", &["survey", "vintage", "get", "--source-key", "ferc.form2", "--respondent-id", "C000640", "--schedule", "p.521", "--concept-or-line", "l1", "--period-key", "FY2025", "--as-of", "2026-08-19", "--read-mode", "operational", "--policy", "latest_as_known_at", "--require-resolved", "--peer-uid", "1000"], &["source_key", "respondent_id", "schedule", "concept_or_line", "period_key", "as_of", "read_mode", "policy", "require_resolved"]),
            ("survey.source.harvest", &["survey", "source", "harvest", "--source-key", "ferc.ecollection", "--endpoint", "https://example.invalid/x", "--feed", "f1", "--host-class", "federal_bulk", "--request-id", "req-1", "--terms-resolved", "--stage-plan", "--peer-uid", "1000"], &["source_key", "endpoint", "feed", "host_class", "request_id", "terms_resolved", "stage_plan"]),
            ("ratebase.screen.run", &["ratebase", "screen", "run", "--recipe", "census", "--census-id", "c1", "--panel-id", "p1", "--manifest-id", "m1", "--workbook-hex", "aabb", "--rm26-report-json", "{}", "--crosswalk-json", "{}", "--request-json", "{\"mode\":\"score\"}", "--peer-uid", "1000"], &["recipe", "census_id", "panel_id", "manifest_id", "workbook_hex", "rm26_report_json", "crosswalk_json", "request"]),
            ("ratebase.known-answer.run", &["ratebase", "known-answer", "run", "KA-RB-01R", "--oracle", "nopr", "--index-year", "2026", "--manifest-id", "m1", "--peer-uid", "1000"], &["ka_id", "oracle", "index_year", "manifest_id"]),
            ("forecast.resolve", &["forecast", "resolve", "--registration-id", "fc_1", "--strict-receipt", "--proof-hex", "aa", "--log-id", "rekor-1", "--checkpoint-index", "0", "--peer-uid", "1000"], &["registration_id", "strict_receipt", "proof_hex", "log_id", "checkpoint_index"]),
            ("alignment.xwalk.get", &["alignment", "xwalk", "get", "--history-id", "xh1", "--policy-id", "pol1", "--cut-unix-secs", "1700000000", "--valid-at-unix-secs", "1700000000", "--join-floor", "verified", "--peer-uid", "1000"], &["history_id", "policy_id", "cut_unix_secs", "valid_at_unix_secs", "join_floor"]),
            ("alignment.xwalk.explain", &["alignment", "xwalk", "explain", "--history-id", "xh1", "--link-id", "lk1", "--policy-id", "pol1", "--cut-unix-secs", "1700000000", "--peer-uid", "1000"], &["history_id", "link_id", "policy_id", "cut_unix_secs"]),
        ];

        for &(catalog_verb, argv, required_keys) in cases {
            let declared = args_by_verb.get(catalog_verb).unwrap_or_else(|| panic!("missing catalog verb {catalog_verb}"));
            let inv = parse_daemon_command(argv, &cat)
                .unwrap_or_else(|e| panic!("failed parsing {argv:?}: {e}"))
                .unwrap_or_else(|| panic!("not routed as daemon command: {argv:?}"));
            for &k in required_keys {
                assert!(inv.args.contains_key(k), "parsed args for {catalog_verb} missing `{k}`");
                assert!(declared.contains(k), "catalog schema for {catalog_verb} missing `{k}`");
            }
        }
    }
}
