//! `fpline-verbs` behind the page's terminal: the CLI's own command catalogue (the same source file
//! `fpline` is built from), its parser, its help, and the registries it carries.
//!
//! Commands the binary answers without a server are answered here from the same embedded data. The rest
//! are parsed and checked by the real catalogue and reported as accepted, never as run. Either way the
//! real parser reads the line first, so a flag it would refuse is refused here.
use crate::{Answer, Args, Stop, gas, json};
use catalog::Handler;
use fpline_verbs::wire::{JsonValue, json as wire};
use fpline_verbs::{CanonicalQuestions, CanonicalRefusals, DocsFilter, ParsedCommand, StackSnapshot, SurfaceCatalog, SurfaceError};
use std::sync::OnceLock;

#[allow(dead_code)]
#[path = "../../../crates/fpline-cli/src/catalog.rs"]
mod catalog;

struct Cli {
    catalog: SurfaceCatalog<Handler>,
    snapshot: StackSnapshot,
}

fn cli() -> Result<&'static Cli, Stop> {
    static CLI: OnceLock<Result<Cli, String>> = OnceLock::new();
    CLI.get_or_init(|| {
        let snapshot = StackSnapshot::embedded().map_err(str::to_owned)?;
        let catalog = catalog::build(&snapshot).map_err(|why| why.to_string())?;
        Ok(Cli { catalog, snapshot })
    })
    .as_ref()
    .map_err(|why| Stop::bad(format!("the command catalogue did not build: {why}")))
}

/// Shell words: spaces separate, single or double quotes group. Nothing, if a quote is left open.
fn words(line: &str) -> Option<Vec<String>> {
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
    quote.is_none().then_some(out)
}

fn reply(kind: &str, exit: u8, body: String) -> Answer {
    Ok(json::object([("kind", json::text(kind)), ("exit", exit.to_string()), ("body", body)]))
}

fn encoded(value: &JsonValue) -> Result<String, Stop> {
    wire::encode(value).ok().and_then(|b| String::from_utf8(b).ok()).ok_or_else(|| Stop::bad("the answer is too large"))
}

/// The catalogue's own documentation: class, effect, description, schemas and refusals.
fn docs(cli: &Cli, filter: DocsFilter<'_>) -> Result<String, Stop> {
    let bytes = cli.catalog.robot_docs(filter).map_err(|e| Stop::refused(None, e))?;
    String::from_utf8(bytes).map_err(|_| Stop::bad("documentation is not UTF-8"))
}

/// The command a help or schema request names. The short forms are the ones `fpline` itself takes
/// (`resolve_meta_verb_id` in crates/fpline-cli/src/main.rs).
fn named<'a>(cli: &'a Cli, path: &[&str]) -> Option<&'a str> {
    cli.catalog.verb_for_path(path).or_else(|| {
        let full: &[&str] = match path {
            ["doctor"] => &["doctor", "run"],
            ["explain", "id"] => &["explain"],
            ["orient", "show"] => &["world", "show"],
            ["tariff", "ceiling"] => &["tariff", "ceiling", "run"],
            ["ratebase", "screen"] => &["ratebase", "screen", "run"],
            ["ratebase", "screen", "record"] => &["ratebase", "screen", "register"],
            ["ratebase", "known-answer"] => &["ratebase", "known-answer", "run"],
            _ => return None,
        };
        cli.catalog.verb_for_path(full)
    })
}

const NO_COMMAND: &str = "command is not registered in this catalog";

fn explain(id: &str) -> Option<Answer> {
    let digits = id.strip_prefix("FPLINE-REF-").filter(|d| d.len() == 3)?;
    let code: u16 = digits.parse().ok()?;
    let registry = CanonicalRefusals::embedded();
    Some(if let Some(row) = registry.by_code(code) {
        reply("refusal", 0, json::object([
            ("code", row.code.to_string()),
            ("family", json::text(&row.family)),
            ("name", json::text(&row.name)),
            ("meaning", json::text(&row.meaning)),
        ]))
    } else if let Some(old) = registry.tombstone(code) {
        // The replacements are written as "101 (P3a), 106 (P3b)".
        let now = old.use_instead.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.len() == 3 && w.bytes().all(|b| b.is_ascii_digit()));
        reply("retired", 0, json::object([("code", code.to_string()), ("now", json::array(now.map(str::to_owned)))]))
    } else {
        reply("unknown", 0, json::text("the registry has no refusal with that code"))
    })
}

/// Answers a parsed command from the data built into the program, where that is all it needs.
fn answer(cli: &Cli, parsed: &ParsedCommand) -> Option<Answer> {
    let given = parsed.arguments();
    let text = |name: &str| given.get(name).and_then(JsonValue::as_str);
    match parsed.verb_id() {
        "question.list" if given.is_empty() => Some(reply("questions", 0, json::array(CanonicalQuestions::embedded().cards().iter().map(|c| {
            json::object([("id", json::text(&c.id)), ("reader", json::text(&c.reader)), ("question", json::text(&c.question))])
        })))),
        "question.show" => Some(match CanonicalQuestions::embedded().get(text("question_id")?) {
            Some(c) => reply("question", 0, json::object([
                ("id", json::text(&c.id)),
                ("question", json::text(&c.question)),
                ("sources", json::array(c.sources.iter().map(|s| json::text(s)))),
                ("answers", json::array(c.answer_fields.iter().map(|s| json::text(s)))),
                ("refusals", json::array(c.expected_refusals.iter().map(u16::to_string))),
            ])),
            None => reply("unknown", 3, json::text("no saved question has that id")),
        }),
        "explain.id" | "world.explain" if given.len() == 1 => explain(text("id")?.trim()),
        "time.gasday.show" if given.len() == 1 => Some(match gas::gas_day(Args::of(text("date")?.trim())) {
            Ok(day) => reply("gasday", 0, day),
            Err(Stop::BadRequest(_)) => reply("rejected", 2, json::text("date must be a valid YYYY-MM-DD civil date")),
            Err(Stop::Refused { why, .. }) => reply("rejected", 3, json::text(&why)),
        }),
        _ => {
            let Ok(Handler::OfflineStackShow(show)) = cli.catalog.handler_for(parsed) else { return None };
            let fields = show(&cli.snapshot, text("row"))?;
            Some(encoded(&JsonValue::Object(fields)).and_then(|body| reply("stack", 0, body)))
        }
    }
}

/// Argument: one command line, with or without the leading `fpline`.
pub fn run(mut args: Args<'_>) -> Answer {
    let cli = cli()?;
    let Some(mut argv) = words(args.text()?) else {
        return reply("rejected", 2, json::text("a quotation mark is still open"));
    };
    if argv.first().map(String::as_str) != Some("fpline") {
        argv.insert(0, "fpline".into());
    }
    // `fpline` also takes this id by name (`normalize_explain_options` in crates/fpline-cli/src/client.rs).
    if argv.get(1).is_some_and(|w| w == "explain") {
        if argv.len() == 5 && argv[2] == "id" && argv[3] == "--id" {
            argv.remove(2);
        }
        if argv.len() == 4 && argv[2] == "--id" {
            argv.remove(2);
        }
    }
    let rest: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    match rest.as_slice() {
        [] | ["--help" | "help"] | ["robot-docs"] => reply("commands", 0, docs(cli, DocsFilter::All)?),
        ["robot-docs", "--verb", id] => match docs(cli, DocsFilter::Verb(id)) {
            Ok(body) => reply("docs", 0, body),
            Err(_) => reply("unknown", 2, json::text(NO_COMMAND)),
        },
        ["robot-docs", option @ ("--noun" | "--cluster"), name] => {
            let filter = if *option == "--noun" { DocsFilter::Noun(name) } else { DocsFilter::Cluster(name) };
            match docs(cli, filter) {
                Ok(body) => reply("commands", 0, body),
                Err(_) => reply("unknown", 2, json::text(NO_COMMAND)),
            }
        }
        ["robot-docs", ..] => reply("rejected", 2, json::text(&SurfaceError::InvalidArgument.to_string())),
        [path @ .., option @ ("--help" | "--schema")] => {
            let Some(verb) = named(cli, path) else {
                return reply("unknown", 2, json::text(NO_COMMAND));
            };
            if *option == "--help" {
                reply("help", 0, json::text(&cli.catalog.help(verb).map_err(|e| Stop::refused(None, e))?))
            } else {
                reply("schema", 0, encoded(cli.catalog.output_schema(verb).map_err(|e| Stop::refused(None, e))?)?)
            }
        }
        _ => match cli.catalog.parse_cli(&argv) {
            Ok(parsed) => match answer(cli, &parsed) {
                Some(done) => done,
                None => reply("accepted", 0, json::object([
                    ("verb", json::text(parsed.verb_id())),
                    ("arguments", encoded(&JsonValue::Object(parsed.arguments().clone()))?),
                    ("docs", docs(cli, DocsFilter::Verb(parsed.verb_id()))?),
                ])),
            },
            Err(e) => reply("rejected", 2, json::text(&e.to_string())),
        },
    }
}
