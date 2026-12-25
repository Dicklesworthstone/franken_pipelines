//! Faceplate robot CLI (`fpline`, BD-045):
//! - Offline public discovery (`stack show`, `robot-docs`, `--schema`, `--help`) with zero ambient I/O.
//! - Daemon-backed M0 verbs (`doctor`, `log`, `anchor`, `repair`, `filing`, `tariff`, `cert`, `snapshot`)
//!   over local Unix socket to `fplined`, enforcing §39.11 F1 stopped-daemon exit 4.
//! - Designed exits are strictly 0 and 2..=9 (never exit 1), with 1 valid `FMT-ENV-1` line on stdout.
#![forbid(unsafe_code)]
mod catalog;
mod client;

use catalog::{Handler, VERB};
use fpline_verbs::StackSnapshot as Snapshot;
use fpline_verbs::wire::{Envelope, ExitCode, JsonValue, Mode, json};
use fpline_verbs::{CanonicalQuestions, CanonicalRefusals, DocsFilter, SurfaceCatalog, SurfaceError};
use std::time::Instant;
use std::{
    collections::BTreeMap,
    io::{self, IsTerminal, Write},
    process,
};

type Fields = BTreeMap<String, JsonValue>;

struct Reply {
    verb: &'static str,
    data: Fields,
    exit: ExitCode,
    human: String,
    pre_encoded: Option<Vec<u8>>,
}

impl Reply {
    fn diagnostic(exit: ExitCode, message: &str) -> Self {
        // Parser/environment diagnostics have no registered domain refusal code and never echo user args.
        Self {
            verb: "faceplate.diagnostic",
            data: BTreeMap::from([
                ("exit_code".into(), JsonValue::unsigned(exit as u64)),
                ("diagnostic".into(), JsonValue::string(message)),
            ]),
            exit,
            human: message.into(),
            pre_encoded: None,
        }
    }
}

fn fast_daemon_dispatch(words: &[&str]) -> Option<Result<Reply, SurfaceError>> {
    // Bare `fpline` (NS-10 orientation, BD-048): dispatch directly to daemon when configured,
    // bypassing offline catalog/registry parsing on the SLO-SUB-06 cold-start hot path.
    if words.is_empty() {
        let daemon_configured = std::env::var("FPLINE_SOCKET").is_ok()
            || std::env::var("FPLINE_CREDENTIAL_FILE").is_ok();
        if daemon_configured
            && let Ok(Some(daemon_inv)) = client::parse_daemon_command_fast(&["world", "show"])
        {
            let outcome = client::execute_daemon_invocation(&daemon_inv);
            return Some(Ok(Reply {
                verb: daemon_inv.verb,
                data: Fields::new(),
                exit: outcome.exit,
                human: outcome.human,
                pre_encoded: Some(outcome.envelope_line),
            }));
        }
        return None;
    }
    // Registry-driven `--schema` and `--help` always use the offline catalog.
    if words.len() >= 2 && matches!(words.last(), Some(&"--schema" | &"--help")) {
        return None;
    }
    // Catalog-validated read verbs fall through to `invoke` so the installed catalog validates selectors.
    if client::needs_catalog_for_parse(words) {
        return None;
    }
    match client::parse_daemon_command_fast(words) {
        Ok(Some(daemon_inv)) => {
            let outcome = client::execute_daemon_invocation(&daemon_inv);
            Some(Ok(Reply {
                verb: daemon_inv.verb,
                data: Fields::new(),
                exit: outcome.exit,
                human: outcome.human,
                pre_encoded: Some(outcome.envelope_line),
            }))
        }
        Ok(None) => None,
        Err(_) => Some(Err(SurfaceError::InvalidArgument)),
    }
}

fn resolve_meta_verb_id<'a>(
    catalog: &'a SurfaceCatalog<Handler>,
    path: &[&str],
) -> Option<&'a str> {
    if let Some(id) = catalog.verb_for_path(path) {
        return Some(id);
    }
    let alias = match path {
        ["doctor"] => "doctor.run",
        ["explain", "id"] => "explain.id",
        ["orient", "show"] => "world.show",
        ["tariff", "ceiling"] => "tariff.ceiling.run",
        ["ratebase", "screen"] => "ratebase.screen.run",
        ["ratebase", "screen", "record"] => "ratebase.screen.register",
        ["ratebase", "known-answer"] => "ratebase.known-answer.run",
        _ => return None,
    };
    catalog.output_schema(alias).ok().map(|_| alias)
}

fn invoke(
    args: &[String],
    words: &[&str],
    catalog: &SurfaceCatalog<Handler>,
    snapshot: &Snapshot,
) -> Result<Reply, SurfaceError> {
    // Bare `fpline` offline orientation when daemon is not configured.
    if words.is_empty() {
        let qs = CanonicalQuestions::embedded();
        let top3: Vec<JsonValue> = qs
            .cards()
            .iter()
            .filter(|c| c.status == "active" && c.milestone == "M0")
            .filter(|c| c.slots.iter().all(|slot| !slot.required || slot.default.is_some()))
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
        let mut data = Fields::new();
        data.insert("mode".into(), JsonValue::string("S"));
        data.insert("principal".into(), JsonValue::string("offline"));
        data.insert("health".into(), JsonValue::string("offline"));
        data.insert("latest_anchor".into(), JsonValue::Null);
        data.insert("open_obligations".into(), JsonValue::unsigned(0));
        data.insert(
            "canonical_refusal_count".into(),
            JsonValue::unsigned(CanonicalRefusals::embedded().rows().len() as u64),
        );
        data.insert("next_actions".into(), JsonValue::Array(top3));
        return Ok(Reply {
            verb: "world.show",
            data,
            exit: ExitCode::Ok,
            human: "franken_pipelines (offline) — run `fpline robot-docs`, `fpline stack show`, or start fplined for `fpline question run Q-AGENT-01`.".into(),
            pre_encoded: None,
        });
    }

    // Registry-driven `--schema` and `--help` for ANY installed verb BEFORE daemon routing (BD-952, BD-102).
    if let [path @ .., option @ ("--schema" | "--help")] = words
        && !path.is_empty()
    {
        let id = resolve_meta_verb_id(catalog, path).ok_or(SurfaceError::UnknownVerb)?;
        let (verb, field, value, human) = if *option == "--help" {
            let help = catalog.help(id)?;
            ("faceplate.help", "help", JsonValue::string(&help), help)
        } else {
            let schema = catalog.output_schema(id)?;
            let bytes = json::encode(schema).map_err(|_| SurfaceError::InvalidBinding)?;
            let human = String::from_utf8(bytes).map_err(|_| SurfaceError::InvalidBinding)?;
            ("faceplate.schema", "schema", schema.clone(), human)
        };
        return Ok(Reply {
            verb,
            data: Fields::from([(field.into(), value)]),
            exit: ExitCode::Ok,
            human,
            pre_encoded: None,
        });
    }

    let mut data = Fields::new();
    let (verb, human) = match words {
        ["--help"] => {
            let help = catalog.help(VERB)?;
            let human = format!(
                "fpline robot-docs [--verb ID | --noun NAME | --cluster NAME]\n{help}\nDaemon verbs (Unix socket via --socket, --credential-file, or FPLINE_SOCKET): doctor, stack verify, log show|verify, anchor show|diff, repair prepare|run, replay verify --anchor <id>, replay bundle prepare|show|verify, replay restore run, filing get|ingest|query, tariff search|cos run|ceiling [run], ratebase screen [run|register]|known-answer [run]|pct|kahn, stamp draft prepare, oracle verify <oracle_id> [--oracle-version N] [--expected-digest HEX], gate list|show|check|run|register|decision register, obligation list|register, question list|show|run, world show|explain, principal show, survey raw register|get, survey coverage show <system>, survey slot register, survey source check|list|show|harvest, survey terms show, survey provenance show, survey vintage list|diff|get, reg show|diff|list, open list|show|resolve, forecast register|show|receipt record|resolve|real-lane evaluate, position event register|list, crosswalk normalize, alignment xwalk get|explain, packet prepare, time gasday show, units basis list|conversion run, lane show <id> [--venue V], explain <id>, cert show, snapshot export-public"
            );
            let human = format!("{human}\n\nFERC eCollection (m0)\n  fpline filing ingest --record-kind ecollection_rss --retrieved-at-unix-secs SECONDS (--raw-rss-file FILE | --staged-rss-sha256 HEX --key KEY)\n  fpline ratebase screen --recipe ecollection_feed [--cid C000633] [--form-filter 6q] [--only-eligible-downloads] [--limit 1..100] [--cursor TOKEN]");
            let human = format!("{human}\n\nAnnual FERC filings as filed (m0)\n  fpline filing ingest --record-kind xbrl_instance --cid C010477 --report-year 2025 (--raw-xbrl-file FILE | --staged-xbrl-sha256 HEX --key KEY)\n  Reads Page 700 of a Form 6 or Page 520 of a Form 2. Stage a filing over 1 MiB as ops/filings/HEX.xbrl in the data directory.");
            let human = format!("{human}\n\nForm 2 fuel (m0 + m1)\n  fpline prover fuel show --system C001060 --period 2025 [--as-of ANCHOR]\n  A YYYY-MM period shows the annual evidence without a monthly estimate.");
            let human = format!("{human}\n\nSynthetic meters (m1)\n  fpline prover fuel show --system sys_demo --period 2025-03\n  fpline prover lauf-posterior run --system sys_demo --period 2025-03 --level E1 [--as-of ANCHOR]");
            let human = format!("{human}\n\nSynthetic oil lines (m1)\n  fpline batch apportionment show --seg SEG-1 --month 2027-03\n  fpline batch position show btch_ID [--at-unix-secs SECONDS]\n  fpline batch qbank show --month 2027-03\n  fpline batch linefill show [--shipper ID] [--seg SEG-1]\n  fpline batch apportionment check|prepare --seg SEG-1 --month 2027-03 [--key KEY]\n  fpline batch cycle check|prepare --seg SEG-1 --period 2027-03 [--key KEY]\n  Prepare runs in a simulation and requires a key. It notifies no shipper and pumps nothing.\n  Start fplined with --liquids-plan FILE BLAKE3.");
            let human = format!("{human}\n\nGas pressures and flows (m3)\n  fpline linepack solve run\n  fpline linepack whatif run --events '12 stop midway; 15 start midway'\n  fpline linepack inventory get [--unsure 'pressure_pa=20000 drift_pa=50000 take_percent=1 efficiency_percent=5 temperature_k=2']\n  fpline linepack capacity run --place city\n  fpline linepack contract explain [--within 'swing_percent=1 pressure_pa=50000 work_percent=1']\n  fpline linepack surge check --line 'length_m=10500 bore_m=0.5 wave_m_s=1050 density_kg_m3=850 friction=0.02 head_m=400 speed_m_s=2 shut_s=60 limit_pa=6e6 vapour_pa=5e4'\n  Start fplined with --linepack-network FILE BLAKE3. Answers come from a model that no real pipeline has calibrated yet.");
            let human = format!("{human}\n  fpline prover ppa check|prepare --point-or-meter ID --production-month PMyyyy-mm --source-vintage CLAIM --expect-predecessor CLAIM [--key KEY]\n  Prepare requires a ppa key. Adoption is a separate meas.vintage.commit with ppa_ref.");
            let human = format!("{human}\n\nSimulated billing (m1)\n  fpline tariff true-up check|prepare --trk ID --period PMyyyy-mm [--key KEY]\n  fpline tariff bill check|prepare --system SYS --shipper ID --agreement sa_ID --month PMyyyy-mm [--adjustment-of bil_ID --source-vintage CLAIM] [--key KEY]\n  Prepare requires a key. Receipts do not issue an invoice or post money.");
            let human = format!("{human}\n\nSimulation docket (m1)\n  fpline effect list --awaiting-release [--family bill|trueup|apr|cyc] [--since anc_ID]\n  fpline effect status eff_ID|KEY\n  fpline effect withdraw eff_ID --expect-digest DIGEST --key KEY\n  See fpline effect withdraw --help for complete examples. Use the preparation's world, scope and effect ID.\n  After withdrawal, prepare the next generation with --supersede OLD_KEY and --key NEW_KEY.");
            let human = format!("{human}\n\nPosted firm rights (m0 + m1, private)\n  fpline firm right show cr_ID [--as-of ANCHOR]\n  fpline firm event list --cid C000000 --horizon 36m [--vintage-policy latest-at-cut|originally-filed|YYYY-MM-DD]\n  For another page, reuse --as-of ANCHOR with --limit 1..256 and --row-offset N.\n  fpline firm ladder show --cid C000000 --as-of YYYYQn [--anchor ANCHOR] [--vintage-policy latest-at-cut|originally-filed]\n  The ladder measures contracted path MDQ and remaining years from quarter start.");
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
            let human =
                String::from_utf8(docs.clone()).map_err(|_| SurfaceError::InvalidBinding)?;
            data.insert(
                "catalog".into(),
                json::parse(&docs).map_err(|_| SurfaceError::InvalidBinding)?,
            );
            ("faceplate.robot_docs", human)
        }
        _ => {
            match client::parse_daemon_command(words, catalog) {
                Ok(Some(daemon_inv)) => {
                    let outcome = client::execute_daemon_invocation(&daemon_inv);
                    return Ok(Reply {
                        verb: daemon_inv.verb,
                        data: Fields::new(),
                        exit: outcome.exit,
                        human: outcome.human,
                        pre_encoded: Some(outcome.envelope_line),
                    });
                }
                Ok(None) => {}
                // The parser returns static diagnostics only. Keep bad exports
                // distinguishable from missing pins without echoing file data.
                Err(message) if words.starts_with(&["tariff", "ceiling"])
                    && words.iter().any(|word| word.starts_with("--freight-")) => {
                    return Ok(Reply::diagnostic(ExitCode::Usage, message));
                }
                Err(_) => return Err(SurfaceError::InvalidArgument),
            }
            let mut argv = vec!["fpline".to_owned()];
            argv.extend_from_slice(args);
            let parsed = catalog.parse_cli(&argv)?;
            let handler = catalog.handler_for(&parsed)?;
            let Handler::OfflineStackShow(func) = handler else {
                return Err(SurfaceError::InvalidArgument);
            };
            let row = parsed.arguments().get("row").and_then(JsonValue::as_str);
            data = func(snapshot, row).ok_or(SurfaceError::InvalidArgument)?;
            let mut human = String::from("Public build snapshot of franken-stack.lock (stale)\n");
            if let Some(JsonValue::Array(rows)) = data.get("rows") {
                for item in rows {
                    let column = |key| item.get(key).and_then(JsonValue::as_str).unwrap_or("");
                    human.push_str(&format!(
                        "{}  {}  {}  {}\n",
                        column("id"),
                        column("name"),
                        column("pin"),
                        column("admission_gate")
                    ));
                }
            }
            (VERB, human)
        }
    };
    Ok(Reply {
        verb,
        data,
        exit: ExitCode::Ok,
        human,
        pre_encoded: None,
    })
}

fn output_options() -> Result<(Vec<String>, bool), SurfaceError> {
    let mut human = None;
    let mut words = Vec::new();
    let mut options = true;
    let mut bytes = 0;
    for (index, raw) in std::env::args_os().skip(1).enumerate() {
        let word = raw.into_string().map_err(|_| SurfaceError::InvalidArgument)?;
        bytes += word.len();
        if index >= 255 || bytes > json::MAX_BYTES {
            return Err(SurfaceError::Limit);
        }
        if options && matches!(word.as_str(), "--human" | "--json") {
            if human.replace(word == "--human").is_some() {
                return Err(SurfaceError::DuplicateArgument);
            }
        } else {
            if word == "--" {
                options = false;
            }
            words.push(word);
        }
    }
    Ok((words, human.unwrap_or_else(|| io::stdout().is_terminal())))
}

fn run(args: &[String]) -> Reply {
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    if let Some(res) = fast_daemon_dispatch(&words) {
        return res.unwrap_or_else(|error| Reply::diagnostic(ExitCode::Usage, &error.to_string()));
    }
    let Ok(snapshot) = Snapshot::embedded() else {
        return Reply::diagnostic(
            ExitCode::FoundationIo,
            "The embedded foundation snapshot is invalid.",
        );
    };
    let Ok(catalog) = catalog::build(&snapshot) else {
        return Reply::diagnostic(
            ExitCode::FoundationIo,
            "The embedded command catalog is invalid.",
        );
    };
    invoke(args, &words, &catalog, &snapshot)
        .unwrap_or_else(|error| Reply::diagnostic(ExitCode::Usage, &error.to_string()))
}

fn main() -> process::ExitCode {
    let started = Instant::now();
    let (reply, human) = match output_options() {
        Ok((args, human)) => (run(&args), human),
        Err(error) => (Reply::diagnostic(ExitCode::Usage, &error.to_string()), false),
    };
    let bytes = match reply.pre_encoded {
        Some(raw) => raw,
        None => {
            let frame = Envelope::result(reply.verb, None, Mode::Shadow, reply.data)
                .and_then(|env| env.encode_line());
            match frame {
                Ok(b) => b,
                Err(_) => return process::ExitCode::from(ExitCode::FoundationIo as u8),
            }
        }
    };
    let mut stdout = io::stdout().lock();
    if stdout.write_all(&bytes).and_then(|()| stdout.flush()).is_err() {
        return process::ExitCode::from(ExitCode::FoundationIo as u8);
    }
    if human {
        let elapsed_us = started.elapsed().as_micros();
        let _ = writeln!(
            io::stderr().lock(),
            "{}\n[slo-sub-06 elapsed_us={elapsed_us}]",
            reply.human.trim_end()
        );
    }
    process::ExitCode::from(reply.exit as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withdrawal_help_leads_to_the_documented_catalog_example() {
        let snapshot = Snapshot::embedded().unwrap();
        let cat = catalog::build(&snapshot).unwrap();
        let root = invoke(&[], &["--help"], &cat, &snapshot).unwrap();
        assert!(root.human.contains("fpline effect withdraw --help"));
        assert!(root.human.contains("fpline firm right show cr_ID"));
        assert!(root.human.contains("fpline firm event list --cid"));
        assert!(root.human.contains("fpline firm ladder show --cid C000000 --as-of YYYYQn"));
        assert!(!root.human.contains("fpline1:WORLD:"));
        let help = invoke(&[], &["effect", "withdraw", "--help"], &cat, &snapshot).unwrap();
        let example = include_str!("../../fpline-authz/CONTRACT.md")
            .lines()
            .find(|s| s.starts_with("fpline effect withdraw eff_") && s.contains("fpline1:sim."))
            .unwrap();
        assert!(help.human.lines().any(|line| line.trim() == example));
    }

    #[test]
    fn embedded_command_catalog_builds_without_error() {
        let snapshot = Snapshot::embedded().expect("embedded stack snapshot");
        let cat = catalog::build(&snapshot).expect("embedded command catalog must validate cleanly");
        assert!(cat.robot_docs(DocsFilter::All).is_ok());
        let help = invoke(&[], &["oracle", "verify", "--help"], &cat, &snapshot).unwrap();
        assert!(help.human.contains("--oracle-version") && help.human.contains("--expected-digest"));
        let schema = invoke(&[], &["oracle", "verify", "--schema"], &cat, &snapshot).unwrap();
        assert!(schema.human.contains("urn:fpline:oracle.verify:output:1"));
        let docs = cat.robot_docs(DocsFilter::Verb("oracle.verify")).unwrap();
        assert!(String::from_utf8(docs).unwrap().contains("oracle_id"));
    }
}
