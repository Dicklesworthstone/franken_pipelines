//! Offline public discovery. No ambient session, private store, or network I/O.
#![forbid(unsafe_code)]
mod catalog;

use catalog::{Handler, VERB};
use fpline_verbs::wire::{Envelope, ExitCode, JsonValue, Mode, json};
use fpline_verbs::{DocsFilter, SurfaceCatalog, SurfaceError};
use fpline_verbs::StackSnapshot as Snapshot;
use std::{collections::BTreeMap, io::{self, IsTerminal, Write}, process};

type Fields = BTreeMap<String, JsonValue>;

struct Reply {
    verb: &'static str,
    data: Fields,
    exit: ExitCode,
    human: String,
}

impl Reply {
    fn diagnostic(exit: ExitCode, message: &str) -> Self {
        // Parser/environment diagnostics have no registered domain refusal code.
        Self {
            verb: "faceplate.diagnostic",
            data: BTreeMap::from([
                ("exit_code".into(), JsonValue::unsigned(exit as u64)),
                ("diagnostic".into(), JsonValue::string(message)),
            ]),
            exit, human: message.into(),
        }
    }
}

fn invoke(
    args: &[String], catalog: &SurfaceCatalog<Handler>, snapshot: &Snapshot,
) -> Result<Reply, SurfaceError> {
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    let mut data = Fields::new();
    let (verb, human) = match words.as_slice() {
        ["--help"] | ["stack", "show", "--help"] => {
            let help = catalog.help(VERB)?;
            let human = format!("fpline robot-docs [--verb ID | --noun NAME | --cluster NAME]\n{help}");
            data.insert("help".into(), JsonValue::string(&human));
            ("faceplate.help", human)
        }
        ["robot-docs", rest @ ..] => {
            let filter = match rest {
                [] => DocsFilter::All,
                ["--verb", id] => DocsFilter::Verb(id),
                ["--noun", name] => DocsFilter::Noun(name),
                ["--cluster", name] => DocsFilter::Cluster(name),
                _ => return Err(SurfaceError::InvalidArgument),
            };
            let docs = catalog.robot_docs(filter)?;
            let human = String::from_utf8(docs.clone()).map_err(|_| SurfaceError::InvalidBinding)?;
            data.insert("catalog".into(), json::parse(&docs).map_err(|_| SurfaceError::InvalidBinding)?);
            ("faceplate.robot_docs", human)
        }
        ["stack", "show", "--schema"] => {
            let schema = catalog.output_schema(VERB)?;
            let bytes = json::encode(schema).map_err(|_| SurfaceError::InvalidBinding)?;
            let human = String::from_utf8(bytes).map_err(|_| SurfaceError::InvalidBinding)?;
            data.insert("schema".into(), schema.clone());
            ("faceplate.schema", human)
        }
        _ => {
            let mut argv = vec!["fpline".to_owned()];
            argv.extend_from_slice(args);
            let parsed = catalog.parse_cli(&argv)?;
            let handler = catalog.handler_for(&parsed)?;
            let row = parsed.arguments().get("row").and_then(JsonValue::as_str);
            data = handler(snapshot, row).ok_or(SurfaceError::InvalidArgument)?;
            let mut human = String::from("Public build snapshot of franken-stack.lock (stale)\n");
            if let Some(JsonValue::Array(rows)) = data.get("rows") {
                for item in rows {
                    let column = |key| item.get(key).and_then(JsonValue::as_str).unwrap_or("");
                    human.push_str(&format!("{}  {}  {}  {}\n", column("id"), column("name"), column("pin"), column("admission_gate")));
                }
            }
            (VERB, human)
        }
    };
    Ok(Reply { verb, data, exit: ExitCode::Ok, human })
}

fn output_options() -> Result<(Vec<String>, bool), SurfaceError> {
    let mut human = None;
    let mut words = Vec::new();
    let mut options = true;
    let mut bytes = 0;
    for (index, raw) in std::env::args_os().skip(1).enumerate() {
        let word = raw.into_string().map_err(|_| SurfaceError::InvalidArgument)?;
        bytes += word.len();
        if index >= 255 || bytes > json::MAX_BYTES { return Err(SurfaceError::Limit); }
        if options && matches!(word.as_str(), "--human" | "--json") {
            if human.replace(word == "--human").is_some() { return Err(SurfaceError::DuplicateArgument); }
        } else {
            if word == "--" { options = false; }
            words.push(word);
        }
    }
    Ok((words, human.unwrap_or_else(|| io::stdout().is_terminal())))
}

fn run(args: &[String]) -> Reply {
    let Ok(snapshot) = Snapshot::embedded() else {
        return Reply::diagnostic(ExitCode::FoundationIo, "The embedded foundation snapshot is invalid.");
    };
    let Ok(catalog) = catalog::build(&snapshot) else {
        return Reply::diagnostic(ExitCode::FoundationIo, "The embedded command catalog is invalid.");
    };
    invoke(args, &catalog, &snapshot).unwrap_or_else(|error| Reply::diagnostic(ExitCode::Usage, &error.to_string()))
}

fn main() -> process::ExitCode {
    let (reply, human) = match output_options() {
        Ok((args, human)) => (run(&args), human),
        Err(error) => (Reply::diagnostic(ExitCode::Usage, &error.to_string()), false),
    };
    let frame = Envelope::result(reply.verb, None, Mode::Shadow, reply.data).and_then(|env| env.encode_line());
    let mut stdout = io::stdout().lock();
    let Ok(bytes) = frame else { return process::ExitCode::from(ExitCode::FoundationIo as u8); };
    if stdout.write_all(&bytes).and_then(|()| stdout.flush()).is_err() {
        return process::ExitCode::from(ExitCode::FoundationIo as u8);
    }
    if human { let _ = writeln!(io::stderr().lock(), "{}", reply.human.trim_end()); }
    process::ExitCode::from(reply.exit as u8)
}
