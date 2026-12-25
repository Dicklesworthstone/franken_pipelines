//! Serve the signed Shadow ledger through the same authenticated socket handler as fplined.
use crate::{cos_rpc_common, signed};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{ErrorKind, Write},
    os::unix::{fs::{DirBuilderExt, OpenOptionsExt}, net::UnixListener},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{CallerSurface, ServiceRoleCap, handle_connection};

pub(super) fn run(number: u16, daemon: &Path, later_cut: Option<i64>,
    (mut rig, registration): (cos_rpc_common::Rig, signed::Registered))
    -> std::io::Result<Vec<fpline_formats::testlog::Record>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let cli = std::env::var_os("FPLINE_BIN").map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate fpline through FPLINE_BIN");
    let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    // Under /tmp because it holds a Unix socket, whose path can be 107 bytes: an rch worker's temporary folder alone is 80.
    let dir = Path::new("/tmp").join(format!("bd{number}-{}-{}", std::process::id(), start.as_nanos()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let log = dir.join("forecast.ndjson");
    // Use the same prepublication fixture as the signed filing tests. The
    // CLI uses the real socket handler, including kernel peer authentication.
    assert_eq!(registration.source.question_id, signed::QUESTION);
    assert_ne!(registration.before_source, rig.commit.anchor);
    let recorded = if matches!(number, 94 | 95 | 966) {
        let at = cos_rpc_common::at(35).unix_seconds();
        assert_eq!(registration.receipt, signed::signed_receipt_at(
            &registration.policy, registration.commitment, at, at - 1, at + 1));
        signed::attach_at_head(&mut rig, &registration, &registration.receipt,
            later_cut.unwrap(), &registration.before_source)
    } else {
        assert_eq!(registration.receipt, signed::signed_receipt(&registration.policy, registration.commitment));
        match later_cut {
            Some(seconds) => signed::attach_receipt_at(&mut rig, &registration, &registration.receipt, seconds),
            None => signed::attach_receipt(&mut rig, &registration, &registration.receipt),
        }
    };
    assert_eq!(recorded.exit, ExitCode::Ok, "{}", recorded.human);
    if matches!(number, 95 | 966) {
        rig = rig.reopen();
        signed::log(&mut rig.node);
    }
    if number == 966 { rig.configure(); }
    rig.set_time(later_cut.unwrap_or(20) + 10);
    // What the service serves before the script's first call: opening it again publishes an anchor of its own.
    let observer = rig.node.sessions_mut().issue("anchor-observer", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Service, "fplined", 501);
    let served = signed::call(&mut rig.node, &observer, "anchor.show", BTreeMap::new());
    assert_eq!(served.exit, ExitCode::Ok, "{}", served.human);
    let uid = fpline_runtime::unix_peer::current_process_uid()?;
    let mut roles = BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite]);
    if later_cut.is_some() { roles.insert(ServiceRoleCap::PublicRead); }
    let private = dir.join("reader");
    let reviewer = dir.join("reviewer");
    let mut issue = |name: &str, caps, path: &Path| -> std::io::Result<()> {
        let credential = rig.node.sessions_mut().issue(name, caps, CallerSurface::Service, "fplined", uid);
        let fields = JsonValue::Object(BTreeMap::from([
            ("credential_id".into(), JsonValue::string(credential.credential_id)),
            ("token".into(), JsonValue::string(credential.token)),
            ("peer_uid".into(), JsonValue::unsigned(uid.into())),
        ]));
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?
            .write_all(&json::encode(&fields).unwrap())
    };
    if number == 94 {
        // The second independently blinded forecast has its own author.
        // Cross-author comparison also requires authority to see both openings.
        roles.insert(ServiceRoleCap::RepairAdmin);
        issue("second-forecaster", roles, &private)?;
    } else {
        issue("reader", roles, &private)?;
    }
    if matches!(number, 95 | 966) {
        issue("independent-reviewer", BTreeSet::from([ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin]), &reviewer)?;
    }
    let socket = dir.join("signed.sock");
    let card = dir.join("calendar-card.json");
    if let Some(target) = registration.source.calendar_card() {
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&card)?
            .write_all(&json::encode(&target).unwrap())?;
    }
    let listener = UnixListener::bind(&socket)?;
    listener.set_nonblocking(true)?;
    let script = if number == 94 { "tests/e2e/bd094_comparators".to_owned() }
        else if number == 95 { "tests/e2e/bd095_t1_register".to_owned() }
        else { format!("tests/e2e/bd-{number}.sh") };
    let mut command = Command::new("bash");
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    if number == 966 {
        let xtask = std::env::var_os("XTASK_BIN").map(PathBuf::from)
            .unwrap_or_else(|| daemon.with_file_name("xtask"));
        command.env("XTASK_BIN", xtask.canonicalize()?)
            .env("BD966_FILING_CUT", &rig.commit.anchor)
            .env("BD966_PROFILE", if cfg!(feature = "projection-segments") { "m0-kill-fsql" }
                else if cfg!(feature = "projection-fsqlite") { "m0" }
                else { "m0-service-only" });
    }
    let mut child = command.current_dir(root).arg(root.join(script))
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_BIN", cli.canonicalize()?)
        .env("FPLINE_TESTLOG_OUT", &log)
        .env(format!("BD{number}_SIGNED_SOCKET"), socket)
        .env(format!("BD{number}_SIGNED_READER"), private)
        .env(format!("BD{number}_SIGNED_REVIEWER"), reviewer)
        .env(format!("BD{number}_SIGNED_CARD"), card)
        .env(format!("BD{number}_SIGNED_ID"), &registration.id)
        .env(format!("BD{number}_SIGNED_CUT"), recorded.envelope.anchor().unwrap())
        .env(format!("BD{number}_SIGNED_HEAD"), served.envelope.anchor().unwrap())
        .env(format!("BD{number}_SIGNED_WORLD"), cos_rpc_common::world().to_string())
        .env(format!("BD{number}_SIGNED_BEFORE"), &registration.before_source)
        .env(format!("BD{number}_SIGNED_COMMITMENT"), registration.commitment.to_hex())
        .env(format!("BD{number}_SIGNED_SOURCE"), registration.source.source_policy_digest().to_hex())
        .env(format!("BD{number}_SIGNED_POLICY"), registration.policy.policy_digest().to_hex())
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // A launcher failure must not strand the parent waiting for a fixed
    // number of connections. The CLI bounds each RPC independently.
    let deadline = Instant::now() + Duration::from_secs(600);
    let serve = (|| -> std::io::Result<()> {
        while child.try_wait()?.is_none() {
            if Instant::now() >= deadline {
                return Err(std::io::Error::new(ErrorKind::TimedOut, format!("BD-{number} launcher timed out")));
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false)?;
                    handle_connection(&mut rig.node, stream).map_err(std::io::Error::other)?;
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(10)),
                Err(error) => return Err(error),
            }
        }
        Ok(())
    })();
    if let Err(error) = serve {
        child.kill()?;
        child.wait()?;
        return Err(error);
    }
    let run = child.wait_with_output()?;
    let bytes = std::fs::read(&log)?;
    let records = fpline_formats::testlog::decode(&bytes).expect("valid FMT-TESTLOG-1");
    if number == 966 {
        assert_eq!(heads, rig.node.ledger().all_heads(), "read altered ledger");
        assert_eq!(roots, *rig.node.cas().published_roots(), "read altered CAS roots");
    }
    let text = String::from_utf8_lossy(&bytes);
    let failed: Vec<_> = text.lines().filter(|line| line.contains(r#""verdict":"FAIL""#)).collect();
    assert!(run.status.success(), "BD-{number} {:?}, log {log:?}: {} {}\n{}",
        run.status.code(), String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr), failed.join("\n"));
    Ok(records)
}
