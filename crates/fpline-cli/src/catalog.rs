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
            str_arg("prior_units", "Prior ceiling in hundredths of a cent.", true),
            str_arg("multiplier_millionths", "Published FERC multiplier in millionths.", true),
        ],
        None,
    );
    add_daemon(
        "ratebase.screen.run",
        "ratebase_screen_run",
        "Run an M0 Ratebase screen recipe (ceiling|pct|kahn|keystone|census|rev_cos|ror_interval).",
        vec![
            str_arg("recipe", "Screen recipe name.", false),
            bool_arg("require_complete", "Refuse 270 when required operands are missing."),
            bool_arg("rank", "Request a rank from the ROR screen."),
            str_arg("comparison_median", "Optional exact comparison for a rank refusal diagnostic.", false),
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
            str_arg("year", "Screen filing year.", true),
            str_arg("as_of", "Anchor ID cut.", false),
            str_arg("expect_anchor", "Anchor supplying the expected CELL-SCR write head.", false),
        ],
        None,
    );
    add_daemon(
        "ratebase.known-answer.run",
        "ratebase_known_answer_run",
        "Run a known-answer verification harness (KA-RB-01..04).",
        vec![
            str_arg("ka_id", "Known-answer identifier KA-RB-01..04.", true),
            str_arg("oracle", "Optional pinned oracle identifier.", false),
            str_arg("index_year", "Optional oil-index year (e.g. 2026).", false),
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
        "Register a blinded probabilistic forecast in CELL-FCST.",
        vec![
            str_arg("question_id", "Forecast question identifier.", true),
            str_arg("respondent_id", "Respondent identifier.", true),
        ],
        None,
    );
    add_daemon(
        "forecast.resolve",
        "forecast_resolve",
        "Open and score a registered forecast against independent time evidence.",
        vec![str_arg("registration_id", "Forecast registration ID (fc_...).", true)],
        None,
    );
    add_daemon(
        "cert.show",
        "cert_show",
        "Inspect an admitted M0 verification certificate.",
        vec![str_arg("cert_id", "Certificate ID (cert_...).", true)],
        None,
    );

    Ok(SurfaceCatalog::new(&verbs, &refusals, bindings, handlers, outputs)?)
}
