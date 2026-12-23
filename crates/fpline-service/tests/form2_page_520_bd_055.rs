#![cfg(all(feature = "m0", unix))]
//! BD-055: a Form 2 too large for one request, read by the daemon from its own
//! `ops/filings` folder, and the `page520` screen over what that stored.
//!
//! The filings are three real ones for 2025 from `data/fixtures/bd-055/form2`.
//! The expected amounts are from Catalyst Cooperative's separate extract of them.

mod filing_daemon_common;
#[path = "../../fpline-filing/tests/support/form2.rs"]
mod form2;

use filing_daemon_common::{Daemon, at, copy_folder, list, number, refusal, text};
use fpline_core::hash::sha256_bytes;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_formats::hex;
use std::collections::BTreeMap;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const MAINLINE: &str = "Kern River Gas Transmission Mainline and Common Facilities";
const LATERAL: &str = "Kern River High Desert Lateral";
/// What Vector typed as its system name.
const VECTOR_SYSTEM: &str = "261812de2372c0f5a7f5946861cc24c9";
const REQUEST_LIMIT: usize = 1024 * 1024;

fn owner_only(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// FERC's 2025 Form 2 taxonomy, unpacked the way an operator would.
fn install_taxonomy(data_dir: &Path) {
    let to = data_dir.join("taxonomies/form2-2025-04-01");
    copy_folder(form2::Unpacked::open("form-2-2025-04-01.zip").path(), &to);
    let shared = repository().join("data/fixtures/bd-055");
    copy_folder(&shared.join("form2/standards"), &to);
    copy_folder(
        &shared.join("form6-2025-04-01/www.xbrl.org"),
        &to.join("www.xbrl.org"),
    );
    owner_only(data_dir, 0o700);
}

fn repository() -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "../.."].iter().collect()
}

fn daemon(label: &str) -> Daemon {
    let daemon = Daemon::open(label);
    install_taxonomy(&daemon.folder);
    daemon
}

/// Put a filing where the daemon's owner would, named by its SHA-256.
fn stage(daemon: &Daemon, filing: &str) -> String {
    let folder = daemon.folder.join("ops/filings");
    fs::create_dir_all(&folder).unwrap();
    owner_only(&daemon.folder.join("ops"), 0o700);
    owner_only(&folder, 0o700);
    let name = hex::encode(&sha256_bytes(filing.as_bytes()));
    let file = folder.join(format!("{name}.xbrl"));
    fs::write(&file, filing).unwrap();
    owner_only(&file, 0o600);
    name
}

fn staged(name: &str, company: &str) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("record_kind".into(), text("xbrl_instance")),
        ("staged_xbrl_sha256".into(), text(name)),
        ("company_id".into(), text(company)),
        ("report_year".into(), number(2025)),
    ])
}

fn filing_of(company: &str) -> String {
    form2::annual_filings()
        .into_iter()
        .find(|filing| (filing.year, filing.company.as_str()) == (2025, company))
        .unwrap()
        .text
}

fn screen(daemon: &mut Daemon, company: Option<&str>) -> (ExitCode, JsonValue) {
    let mut args = BTreeMap::from([
        ("recipe".into(), text("page520")),
        ("year".into(), number(2025)),
    ]);
    if let Some(company) = company {
        args.insert("company_id".into(), text(company));
    }
    daemon.call("ratebase.screen", args)
}

#[test]
fn a_filing_larger_than_a_request_is_stored_and_its_gas_accounts_compared() {
    let mut daemon = daemon("form2");
    // White space after the last element is still the same XML document.
    let mut kern_river = filing_of("C000962");
    kern_river.push_str(&"\n".repeat(REQUEST_LIMIT));
    for (company, filing) in [
        ("C000962", kern_river),
        ("C001209", filing_of("C001209")),
        ("C000047", filing_of("C000047")),
    ] {
        let name = stage(&daemon, &filing);
        let (exit, reply) = daemon.call("filing.ingest", staged(&name, company));
        assert_eq!(exit, ExitCode::Ok, "{company}: {reply:?}");
        assert_eq!(
            at(&reply, &["data", "concept_map_id"]),
            &text("ferc-form2-p520-2025-04-01")
        );
    }

    let (exit, reply) = screen(&mut daemon, Some("C000962"));
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let accounts = list(at(&reply, &["data", "accounts"]));
    assert_eq!(accounts.len(), 2, "{reply:?}");
    for (account, system, lines) in [
        (
            &accounts[0],
            MAINLINE,
            [
                ("L16", "701107307"),
                ("L28", "9630485"),
                ("L30", "699794851"),
                ("L32", "1312456"),
                ("L34", "701107307"),
            ],
        ),
        (
            &accounts[1],
            LATERAL,
            [
                ("L9", "-104232"),
                ("L16", "24400478"),
                ("L30", "24380057"),
                ("L32", "20421"),
                ("L34", "24400478"),
            ],
        ),
    ] {
        assert_eq!(at(account, &["system"]), &text(system));
        for (line, dth) in lines {
            assert_eq!(
                at(account, &["lines_dth", line]),
                &text(dth),
                "{system} {line}"
            );
        }
        for (key, value) in [
            ("receipts_less_deliveries_and_line32_dth", text("0")),
            ("receipts_match", JsonValue::Bool(true)),
            ("line34_matches", JsonValue::Bool(true)),
            ("blank_totals", JsonValue::Array(vec![])),
        ] {
            assert_eq!(at(account, &[key]), &value, "{system} {key}");
        }
    }
    let items: Vec<_> = list(at(&accounts[0], &["items"]))
        .iter()
        .map(|item| ["line", "label", "dth"].map(|key| at(item, &[key]).as_str().unwrap()))
        .collect();
    assert_eq!(
        items,
        [
            [
                "15",
                "Other Receipts (Specify) (footnote details)",
                "340607"
            ],
            [
                "29",
                "Other Deliveries and Gas Used for Other Operations",
                "137221"
            ],
        ]
    );

    // Vector's receipts exceed its deliveries and line 32 by 138,298,067 Dth as filed.
    // Empire left line 32 blank, which is not read as zero.
    let (exit, reply) = screen(&mut daemon, None);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let rows: Vec<_> = list(at(&reply, &["data", "rows"]))
        .iter()
        .map(|row| {
            [
                "company_id",
                "system",
                "receipts_less_deliveries_and_line32_dth",
            ]
            .map(|key| at(row, &[key]).as_str().unwrap_or("blank"))
        })
        .collect();
    assert_eq!(
        rows,
        [
            ["C001209", VECTOR_SYSTEM, "138298067"],
            ["C000047", "Empire Pipeline, Inc", "blank"],
            ["C000962", MAINLINE, "0"],
            ["C000962", LATERAL, "0"],
        ]
    );
    let tally = |matched, denominator| {
        JsonValue::Object(BTreeMap::from([
            ("matched".into(), number(matched)),
            ("denominator".into(), number(denominator)),
        ]))
    };
    for (key, value) in [
        ("companies", number(3)),
        ("filings", number(3)),
        ("systems", number(4)),
        ("with_positive_receipts", number(4)),
        ("receipts_match", tally(2, 3)),
        ("line34_matches", tally(3, 3)),
        (
            "blank_total_counts",
            JsonValue::Object(BTreeMap::from([("L32".into(), number(1))])),
        ),
        ("next_offset", JsonValue::Null),
    ] {
        assert_eq!(at(&reply, &["data", key]), &value, "{key}");
    }

    let (exit, reply) = screen(&mut daemon, Some("C010477"));
    assert_ne!(exit, ExitCode::Ok);
    assert!(refusal(&reply).contains("NoStoredPage520"), "{reply:?}");
    let (exit, replay) = daemon.call("replay.verify", BTreeMap::new());
    assert_eq!(exit, ExitCode::Ok, "{replay:?}");
}

#[test]
fn only_the_owners_file_under_its_own_hash_is_read() {
    let mut daemon = daemon("form2-staging");
    let filing = filing_of("C001209");
    let absent = hex::encode(&sha256_bytes(b"not staged"));
    let (exit, reply) = daemon.call("filing.ingest", staged(&absent, "C001209"));
    assert_ne!(exit, ExitCode::Ok, "no staging folder");
    assert!(refusal(&reply).contains("InvalidStagedFiling"), "{reply:?}");

    let name = stage(&daemon, &filing);
    let file = |name: &str| daemon.folder.join(format!("ops/filings/{name}.xbrl"));
    let (misnamed, shared) = (hex::encode(&sha256_bytes(b"other")), file(&name));
    fs::write(file(&misnamed), &filing).unwrap();
    owner_only(&file(&misnamed), 0o600);

    let mut with_text = staged(&name, "C001209");
    with_text.insert("raw_xbrl".into(), text(&filing));
    let mut as_fact = staged(&name, "C001209");
    as_fact.insert("record_kind".into(), text("fact"));
    for (why, args, keyed) in [
        ("a missing file", staged(&absent, "C001209"), true),
        ("another file's hash", staged(&misnamed, "C001209"), true),
        (
            "a path instead of a hash",
            staged("../filings", "C001209"),
            true,
        ),
        (
            "an uppercase hash",
            staged(&name.to_uppercase(), "C001209"),
            true,
        ),
        ("no idempotency key", staged(&name, "C001209"), false),
        ("the filing twice", with_text, true),
        ("another record kind", as_fact, true),
    ] {
        let (exit, reply) = daemon.call_with("filing.ingest", args, keyed);
        assert_ne!(exit, ExitCode::Ok, "{why}");
        assert!(
            refusal(&reply).contains("InvalidStagedFiling"),
            "{why}: {reply:?}"
        );
    }
    owner_only(&shared, 0o620);
    let (exit, _) = daemon.call("filing.ingest", staged(&name, "C001209"));
    assert_ne!(exit, ExitCode::Ok, "a file its group can change");
    let (_, reply) = screen(&mut daemon, Some("C001209"));
    assert!(refusal(&reply).contains("NoStoredPage520"), "{reply:?}");

    owner_only(&shared, 0o600);
    let (exit, reply) = daemon.call("filing.ingest", staged(&name, "C001209"));
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
}

/// The packaged daemon, stopped when the test ends.
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_whole_archive_goes_in_from_the_command_line_and_only_once() {
    let fplined = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let fpline =
        std::env::var_os("FPLINE_BIN").map_or_else(|| fplined.with_file_name("fpline"), Into::into);
    assert!(fpline.is_file(), "build fpline-cli in the same command");
    let folder = std::env::temp_dir().join(format!("p520-{}", std::process::id()));
    let (data_dir, filings) = (folder.join("data"), folder.join("filings"));
    fs::create_dir_all(&data_dir).unwrap();
    fs::create_dir(&filings).unwrap();
    owner_only(&folder, 0o700);
    install_taxonomy(&data_dir);

    // Empire's filing with every 2025 turned into 2019: a year FERC had no XBRL taxonomy for.
    let empire = filing_of("C000047");
    for (name, filing) in [
        ("Vector_form2_Q4_1776371410.xbrl", filing_of("C001209")),
        ("Empire_form2_Q4_1776196651.xbrl", empire.clone()),
        (
            "Old_form2_Q4_1586894651.xbrl",
            empire.replace("2025", "2019"),
        ),
        (
            "Empire_form2_Q2_1755700000.xbrl",
            "a quarterly filing".into(),
        ),
    ] {
        fs::write(filings.join(name), filing).unwrap();
    }
    let archive = folder.join("ferc2.zip");
    let zipped = Command::new("python3")
        .args(["-I", "-m", "zipfile", "-c"])
        .args([&archive, &filings])
        .status()
        .unwrap();
    assert!(zipped.success());

    let (socket, credential) = (folder.join("s"), folder.join("operator.json"));
    let mut running = Running(
        Command::new(fplined)
            .args(["--role", "daemon", "--data-dir"])
            .arg(&data_dir)
            .arg("--socket")
            .arg(&socket)
            .arg("--credential-out")
            .arg(&credential)
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    );
    let started = Instant::now();
    while !(socket.exists() && credential.is_file()) {
        assert!(running.0.try_wait().unwrap().is_none(), "fplined stopped");
        assert!(started.elapsed() < Duration::from_secs(60), "no socket");
        std::thread::sleep(Duration::from_millis(50));
    }
    let client = |mut command: Command| -> Output {
        command
            .env("FPLINE_SOCKET", &socket)
            .env("FPLINE_CREDENTIAL_FILE", &credential)
            .output()
            .unwrap()
    };
    let load = || {
        let mut command = Command::new("python3");
        command
            .arg("-I")
            .arg(repository().join("scripts/load_annual_filings.py"))
            .arg("--data-dir")
            .arg(&data_dir)
            .args(["--world", "sho.deplocal.1", "--fpline"])
            .arg(&fpline)
            .arg(&archive);
        client(command)
    };
    let year = || {
        let mut command = Command::new(&fpline);
        command.args(["--json", "ratebase", "screen", "run"]);
        command.args(["--recipe", "page520", "--year", "2025"]);
        let out = client(command);
        assert!(out.status.success(), "{out:?}");
        json::parse(out.stdout.trim_ascii()).unwrap()
    };

    let first = load();
    let (said, refused) = (
        String::from_utf8_lossy(&first.stdout),
        String::from_utf8_lossy(&first.stderr),
    );
    assert_eq!(first.status.code(), Some(1), "{said} {refused}");
    assert_eq!(
        said.trim(),
        "2 of 3 annual filings loaded, 1 refused",
        "{refused}"
    );
    assert!(
        refused.contains("Form 2 2019 C000047: NoTaxonomyForYear"),
        "{refused}"
    );
    let loaded = year();
    assert_eq!(at(&loaded, &["data", "companies"]), &number(2));
    assert_eq!(at(&loaded, &["data", "filings"]), &number(2));

    let again = load();
    assert_eq!(again.stdout, first.stdout, "{again:?}");
    // The rows carry the ledger sequence each filing was stored at.
    let still = year();
    for key in ["rows", "filings"] {
        assert_eq!(at(&still, &["data", key]), at(&loaded, &["data", key]));
    }
    let left = fs::read_dir(data_dir.join("ops/filings")).unwrap();
    assert_eq!(left.count(), 0, "a staged copy was left behind");
    drop(running);
    fs::remove_dir_all(&folder).unwrap();
}
