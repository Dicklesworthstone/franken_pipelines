//! `fpline-verbs` behind the page's terminal: the CLI's own command catalogue (the same source file
//! `fpline` is built from), its parser, its help, and the registries it carries.
//!
//! Commands the binary answers without a server are answered here from the same embedded data. The rest
//! are parsed and checked by the real catalogue and reported as accepted, never as run.
use crate::{Answer, Args, Stop, gas, json};
use catalog::Handler;
use fpline_verbs::wire::{JsonValue, json as wire};
use fpline_verbs::{CanonicalQuestions, CanonicalRefusals, DocsFilter, StackSnapshot, SurfaceCatalog};
use std::sync::OnceLock;

#[allow(dead_code)]
#[path = "../../../crates/fpline-cli/src/catalog.rs"]
mod catalog;

struct Cli {
    catalog: SurfaceCatalog<Handler>,
    snapshot: StackSnapshot,
}

fn cli() -> Result<&'static Cli, Stop> {
    static CLI: OnceLock<Option<Cli>> = OnceLock::new();
    CLI.get_or_init(|| {
        let snapshot = StackSnapshot::embedded().ok()?;
        let catalog = catalog::build(&snapshot).ok()?;
        Some(Cli { catalog, snapshot })
    })
    .as_ref()
    .ok_or_else(|| Stop::bad("the command catalogue did not build"))
}

/// Shell words: spaces separate, single or double quotes group.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quote, mut open) = (Vec::new(), String::new(), None, false);
    for c in line.chars() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => word.push(c),
            (None, '\'' | '"') => (quote, open) = (Some(c), true),
            (None, _) if c.is_whitespace() => {
                if open || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                open = false;
            }
            (None, _) => word.push(c),
        }
    }
    if open || !word.is_empty() {
        out.push(word);
    }
    out
}

fn reply(kind: &str, exit: u8, body: String) -> Answer {
    Ok(json::object([("kind", json::text(kind)), ("exit", exit.to_string()), ("body", body)]))
}

fn encoded(value: &JsonValue) -> Result<String, Stop> {
    wire::encode(value).ok().and_then(|b| String::from_utf8(b).ok()).ok_or_else(|| Stop::bad("the answer is too large"))
}

/// One command's own documentation: class, effect, description, schemas and refusals.
fn docs(cli: &Cli, verb: &str) -> Result<String, Stop> {
    let bytes = cli.catalog.robot_docs(DocsFilter::Verb(verb)).map_err(|e| Stop::refused(None, e))?;
    String::from_utf8(bytes).map_err(|_| Stop::bad("documentation is not UTF-8"))
}

fn refusal(code: &str) -> Option<String> {
    let digits = code.trim_start_matches("FPLINE-REF-");
    let row = CanonicalRefusals::embedded().rows().iter().find(|r| r.code.to_string() == digits)?;
    Some(json::object([
        ("code", row.code.to_string()),
        ("family", json::text(&row.family)),
        ("name", json::text(&row.name)),
        ("meaning", json::text(&row.meaning)),
    ]))
}

/// Argument: one command line, with or without the leading `fpline`.
pub fn run(mut args: Args<'_>) -> Answer {
    let cli = cli()?;
    let mut argv = words(args.text()?);
    if argv.first().map(String::as_str) != Some("fpline") {
        argv.insert(0, "fpline".into());
    }
    let rest: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    match rest.as_slice() {
        [] | ["--help" | "help"] => {
            let bytes = cli.catalog.robot_docs(DocsFilter::All).map_err(|e| Stop::refused(None, e))?;
            reply("commands", 0, String::from_utf8(bytes).map_err(|_| Stop::bad("documentation is not UTF-8"))?)
        }
        [path @ .., option @ ("--help" | "--schema")] => {
            let Some(verb) = cli.catalog.verb_for_path(path) else {
                return reply("unknown", 2, json::text("command is not registered in this catalog"));
            };
            if *option == "--help" {
                reply("help", 0, json::text(&cli.catalog.help(verb).map_err(|e| Stop::refused(None, e))?))
            } else {
                reply("schema", 0, encoded(cli.catalog.output_schema(verb).map_err(|e| Stop::refused(None, e))?)?)
            }
        }
        ["robot-docs", "--verb", verb] => match docs(cli, verb) {
            Ok(body) => reply("docs", 0, body),
            Err(_) => reply("unknown", 2, json::text("command is not registered in this catalog")),
        },
        ["question", "list", ..] => reply("questions", 0, json::array(CanonicalQuestions::embedded().cards().iter().map(|c| {
            json::object([("id", json::text(&c.id)), ("reader", json::text(&c.reader)), ("question", json::text(&c.question))])
        }))),
        ["question", "show", id] => match CanonicalQuestions::embedded().get(id) {
            Some(c) => reply("question", 0, json::object([
                ("id", json::text(&c.id)),
                ("question", json::text(&c.question)),
                ("sources", json::array(c.sources.iter().map(|s| json::text(s)))),
                ("answers", json::array(c.answer_fields.iter().map(|s| json::text(s)))),
                ("refusals", json::array(c.expected_refusals.iter().map(u16::to_string))),
            ])),
            None => reply("unknown", 2, json::text("no saved question has that id")),
        },
        ["explain", code] | ["world", "explain", code] if code.starts_with("FPLINE-REF-") => match refusal(code) {
            Some(body) => reply("refusal", 0, body),
            None => reply("unknown", 2, json::text("no refusal has that code")),
        },
        ["time", "gasday", "show", "--date", date] => reply("gasday", 0, gas::gas_day(Args::of(date))?),
        _ => match cli.catalog.parse_cli(&argv) {
            Ok(parsed) => {
                if let Ok(Handler::OfflineStackShow(show)) = cli.catalog.handler_for(&parsed)
                    && let Some(fields) = show(&cli.snapshot, parsed.arguments().get("row").and_then(JsonValue::as_str))
                {
                    return reply("stack", 0, encoded(&JsonValue::Object(fields))?);
                }
                let given = JsonValue::Object(parsed.arguments().clone());
                reply("accepted", 0, json::object([
                    ("verb", json::text(parsed.verb_id())),
                    ("arguments", encoded(&given)?),
                    ("docs", docs(cli, parsed.verb_id())?),
                ]))
            }
            Err(e) => reply("rejected", 2, json::text(&e.to_string())),
        },
    }
}
