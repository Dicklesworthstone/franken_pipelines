//! `fplined` binary entry point (daemon, harvester and M1 gym gateway).
//!
//! Opens ONLY a local Unix domain socket (never a TCP listener, `OPEN-SUB-12`),
//! writes operator credentials to a private file and dispatches through
//! either the restricted gateway or the normal service node.
#![forbid(unsafe_code)]

mod credential_file;
#[cfg(all(feature = "m0", feature = "m1"))]
#[path = "bin/fpline-fuel-manifest.rs"]
mod fuel_manifest;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
#[cfg(feature = "m0")]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process;

use fpline_core::{DeploymentId, Digest, Opid, WorldId};
use fpline_envelope::{JsonValue, json};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, serve_unix_socket,
};

const DEFAULT_WORDING_TOML: &str = include_str!("../../../registries/wording.toml");

fn load_session_secret() -> Result<[u8; 32], String> {
    if let Ok(hex_secret) = std::env::var("FPLINE_SESSION_SECRET") {
        let parsed = Digest::parse_hex(hex_secret.trim())
            .map_err(|_| "FPLINE_SESSION_SECRET must be 64 lowercase hex characters".to_owned())?;
        return Ok(*parsed.as_bytes());
    }
    fresh_session_secret()
}

fn fresh_session_secret() -> Result<[u8; 32], String> {
    let mut file = File::open("/dev/urandom")
        .map_err(|e| format!("failed opening /dev/urandom for per-boot session secret: {e}"))?;
    let mut secret = [0u8; 32];
    file.read_exact(&mut secret)
        .map_err(|e| format!("failed reading 32 bytes from /dev/urandom: {e}"))?;
    Ok(secret)
}

// A daemon restart must not silently change the MACs of an approved prefix.
// Use the runtime's atomic private-key storage, with its own directory and
// independent entropy. Never derive the signer from a session or lane key.
#[cfg(feature = "m1")]
fn books_signer(data: &Path) -> Result<[u8; 32], ()> {
    let ops = data.join("ops");
    let dir = ops.join("books");
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(&dir) {
        Ok(()) => File::open(&ops).and_then(|d| d.sync_all()).map_err(|_| ())?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
                return Err(());
            }
            // A lost key requires operator recovery, never implicit rotation.
            std::fs::symlink_metadata(dir.join("lane_secret.key")).map_err(|_| ())?;
        }
        Err(_) => return Err(()),
    }
    let mut seed = [0u8; 32];
    File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut seed)).map_err(|_| ())?;
    fpline_runtime::fs_ops::load_or_create_lane_secret(&dir, &seed).map_err(|_| ())
}

#[cfg(all(test, unix, feature = "m1"))]
#[test]
fn books_signer_is_local_stable_and_does_not_replace_a_lost_key() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!(
        "books-signer-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    let ops = dir.join("ops");
    fs::create_dir_all(&ops).unwrap();
    let key = books_signer(&dir).unwrap();
    assert!(books_signer(&dir).unwrap() == key);
    let path = ops.join("books/lane_secret.key");
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(books_signer(&dir).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    fs::rename(&path, ops.join("preserved.key")).unwrap();
    assert!(books_signer(&dir).is_err());
    assert!(!path.exists());
}

fn main() -> process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Dispatch before loading session secrets or opening a service store.
    // Manifest review uses only the operator's standalone public export CAS.
    if args.first().is_some_and(|s| s == "fuel-manifest") {
        #[cfg(all(feature = "m0", feature = "m1"))]
        return fuel_manifest::run(&args[1..]);
        #[cfg(not(all(feature = "m0", feature = "m1")))]
        {
            eprintln!("fplined fuel-manifest requires the m0 and m1 features");
            return process::ExitCode::from(2);
        }
    }
    let mut role = ProcessRole::Daemon;
    let mut explicit_role = false;
    #[cfg(feature = "m1")]
    let mut gateway = false;
    #[cfg(feature = "m1")]
    let mut custody_socket = None;
    #[cfg(feature = "m1")]
    let mut scorer_uid = None;
    let mut data_dir = PathBuf::from("./fplined-data");
    let mut socket_path = PathBuf::from("./fplined-data/fplined.sock");
    let mut credential_out: Option<PathBuf> = None;
    let mut owner_credential_out: Option<PathBuf> = None;
    let mut ci_credential_out: Option<PathBuf> = None;
    let mut max_requests: Option<usize> = None;
    let mut plan_path: Option<PathBuf> = None;
    let mut once = false;
    let mut allow_loopback = false;
    let mut outbox_mode = false;
    let mut check_robots = false;
    let mut max_bytes: Option<usize> = None;
    let mut curl_bin: Option<PathBuf> = None;
    let mut now_unix: Option<i64> = None;
    let mut receipt_trust_anchors: Option<PathBuf> = None;
    let mut filing_config_path: Option<PathBuf> = None;
    #[cfg(all(feature = "m0", feature = "m1"))]
    let mut firm_replay = None;
    let mut ratebase_issues = Vec::new();
    let mut archive_monitor = None;
    let mut archive_history = None;
    #[cfg(feature = "m1")]
    let mut books_replay = None;
    #[cfg(feature = "m1")]
    let mut meter_plan = None;
    #[cfg(feature = "m1")]
    let mut liquids_plan = None;
    #[cfg(feature = "m1")]
    #[cfg_attr(not(feature = "m3"), allow(unused_mut))]
    let mut linepack_network: Option<(PathBuf, Digest)> = None;
    #[cfg(feature = "m1")]
    let mut simulation_world = None;
    #[cfg(feature = "m1")]
    let mut receipt_world = None;
    let mut log_config_path: Option<PathBuf> = None;
    let mut print_log_policies = false;
    let mut print_filing_forecast_policies = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--role" if i + 1 < args.len() => {
                if explicit_role {
                    eprintln!("select only one --role");
                    return process::ExitCode::from(2);
                }
                explicit_role = true;
                #[cfg(feature = "m1")]
                if args[i + 1] == "gateway" {
                    gateway = true;
                    i += 2;
                    continue;
                }
                match ProcessRole::parse(&args[i + 1]) {
                    Some(r) => role = r,
                    None => {
                        eprintln!("invalid --role '{}': expected daemon|harvester", args[i + 1]);
                        return process::ExitCode::from(2);
                    }
                }
                i += 2;
            }
            #[cfg(feature = "m1")]
            "--custody-socket" if i + 1 < args.len() && custody_socket.is_none() => {
                custody_socket = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            #[cfg(feature = "m1")]
            "--scorer-uid" if i + 1 < args.len() && scorer_uid.is_none() => {
                let Ok(uid) = args[i + 1].parse::<u32>() else {
                    eprintln!("--scorer-uid requires a distinct nonzero UID");
                    return process::ExitCode::from(2);
                };
                scorer_uid = Some(uid);
                i += 2;
            }
            "--data-dir" if i + 1 < args.len() => {
                data_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--socket" if i + 1 < args.len() => {
                socket_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--credential-out" if i + 1 < args.len() => {
                credential_out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--owner-credential-out" if i + 1 < args.len() => {
                owner_credential_out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--ci-credential-out" if i + 1 < args.len() => {
                ci_credential_out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--forecast-log-config" if i + 1 < args.len() => {
                if log_config_path.replace(PathBuf::from(&args[i + 1])).is_some() {
                    eprintln!("--forecast-log-config may be specified once");
                    return process::ExitCode::from(2);
                }
                i += 2;
            }
            "--print-forecast-log-policies" => {
                print_log_policies = true;
                i += 1;
            }
            "--print-filing-forecast-policies" => {
                print_filing_forecast_policies = true;
                i += 1;
            }
            #[cfg(feature = "m1")]
            "--simulation-world" if i + 1 < args.len() => {
                let Ok(id @ WorldId::Sim { .. }) = WorldId::parse(&args[i + 1]) else {
                    eprintln!("--simulation-world requires a sim world identifier");
                    return process::ExitCode::from(2);
                };
                if simulation_world.replace(id).is_some() {
                    eprintln!("select exactly one simulation world");
                    return process::ExitCode::from(2);
                }
                i += 2;
            }
            #[cfg(feature = "m1")]
            "--receipt-world" if i + 1 < args.len() && receipt_world.is_none() => {
                let Ok(id @ (WorldId::ShadowOperator { .. } | WorldId::Live { .. })) =
                    WorldId::parse(&args[i + 1]) else {
                    eprintln!("--receipt-world requires an operator shadow or live-advisory world");
                    return process::ExitCode::from(2);
                };
                receipt_world = Some(id);
                i += 2;
            }
            #[cfg(feature = "m1")]
            "--meter-plan" if i + 2 < args.len() => {
                let Ok(pin) = Digest::parse_hex(&args[i + 2]) else {
                    eprintln!("--meter-plan expects a file and its BLAKE3 digest");
                    return process::ExitCode::from(2);
                };
                if meter_plan.replace((PathBuf::from(&args[i + 1]), pin)).is_some() {
                    eprintln!("--meter-plan takes one pinned synthetic boundary plan");
                    return process::ExitCode::from(2);
                }
                i += 3;
            }
            #[cfg(feature = "m3")]
            "--linepack-network" if i + 2 < args.len() && linepack_network.is_none() => {
                let Ok(pin) = Digest::parse_hex(&args[i + 2]) else {
                    eprintln!("--linepack-network expects a file and its BLAKE3 digest");
                    return process::ExitCode::from(2);
                };
                linepack_network = Some((PathBuf::from(&args[i + 1]), pin));
                i += 3;
            }
            #[cfg(feature = "m1")]
            "--liquids-plan" if i + 2 < args.len() && liquids_plan.is_none() => {
                let Ok(pin) = Digest::parse_hex(&args[i + 2]) else {
                    eprintln!("--liquids-plan expects a file and its BLAKE3 digest");
                    return process::ExitCode::from(2);
                };
                liquids_plan = Some((PathBuf::from(&args[i + 1]), pin));
                i += 3;
            }
            #[cfg(all(feature = "m0", feature = "m1"))]
            "--firm-replay" if i + 1 < args.len() && firm_replay.is_none() => {
                let Ok(pin) = Digest::parse_hex(&args[i + 1]) else {
                    eprintln!("--firm-replay expects a local CAS receipt root");
                    return process::ExitCode::from(2);
                };
                firm_replay = Some(pin);
                i += 2;
            }
            #[cfg(feature = "m1")]
            "--books-replay" if i + 2 < args.len() => {
                let Ok(pin) = Digest::parse_hex(&args[i + 2]) else {
                    eprintln!("--books-replay expects a file and its BLAKE3 digest");
                    return process::ExitCode::from(2);
                };
                if books_replay.replace((PathBuf::from(&args[i + 1]), pin)).is_some() {
                    eprintln!("--books-replay takes one pinned replay");
                    return process::ExitCode::from(2);
                }
                i += 3;
            }
            "--archive-monitor" | "--archive-history" if i + 2 < args.len() => {
                let option = &args[i];
                let Ok(pin) = Digest::parse_hex(&args[i + 2]) else {
                    eprintln!("{option} expects a file and its BLAKE3 digest");
                    return process::ExitCode::from(2);
                };
                let target = if option == "--archive-history" { &mut archive_history } else { &mut archive_monitor };
                if target.replace((PathBuf::from(&args[i + 1]), pin)).is_some() {
                    eprintln!("{option} takes one pinned replay");
                    return process::ExitCode::from(2);
                }
                i += 3;
            }
            "--ratebase-issues" if i + 2 < args.len() => {
                ratebase_issues.push((args[i + 1].clone(), PathBuf::from(&args[i + 2])));
                i += 3;
            }
            "--filing-config" if i + 1 < args.len() => {
                if filing_config_path.replace(PathBuf::from(&args[i + 1])).is_some() {
                    eprintln!("--filing-config must be specified exactly once");
                    return process::ExitCode::from(2);
                }
                i += 2;
            }
            "--max-requests" if i + 1 < args.len() => {
                match args[i + 1].parse::<usize>() {
                    Ok(n) => max_requests = Some(n),
                    Err(_) => {
                        eprintln!("invalid --max-requests '{}'", args[i + 1]);
                        return process::ExitCode::from(2);
                    }
                }
                i += 2;
            }
            "--plan" if i + 1 < args.len() => {
                plan_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--once" => {
                once = true;
                i += 1;
            }
            "--loopback-allow" => {
                allow_loopback = true;
                i += 1;
            }
            "--outbox" => {
                outbox_mode = true;
                i += 1;
            }
            "--check-robots" => {
                check_robots = true;
                i += 1;
            }
            "--max-bytes" if i + 1 < args.len() => {
                match args[i + 1].parse::<usize>() {
                    Ok(n) if n > 0 => max_bytes = Some(n),
                    _ => {
                        eprintln!("invalid --max-bytes '{}'", args[i + 1]);
                        return process::ExitCode::from(2);
                    }
                }
                i += 2;
            }
            "--curl-bin" if i + 1 < args.len() => {
                curl_bin = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--now-unix" if i + 1 < args.len() => {
                match args[i + 1].parse::<i64>() {
                    Ok(n) => now_unix = Some(n),
                    Err(_) => {
                        eprintln!("invalid --now-unix '{}'", args[i + 1]);
                        return process::ExitCode::from(2);
                    }
                }
                i += 2;
            }
            "--receipt-trust-anchors" if i + 1 < args.len() => {
                receipt_trust_anchors = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--help" | "-h" => {
                #[cfg(all(feature = "m0", feature = "m1"))]
                eprintln!("fplined fuel-manifest --help    Review public fuel and LAUF clauses offline");
                #[cfg(all(feature = "m0", feature = "m1"))]
                eprintln!("M1 daemon: [--firm-replay <local-cas-root>] with --filing-config for private capacity rights");
                #[cfg(feature = "m1")]
                eprintln!("M1 daemon: [--meter-plan <synthetic.json> <blake3> [--simulation-world sim.…]] for CELL-MEAS reads and simulated corrections");
                #[cfg(feature = "m1")]
                eprintln!("M1 daemon: [--liquids-plan <synthetic.json> <blake3> [--simulation-world sim.…]] for oil apportionment, batch, quality-bank and linefill reads. A simulation can also prepare apportionments and pumping cycles");
                #[cfg(feature = "m3")]
                eprintln!("M3 daemon: [--linepack-network <network.net> <blake3> [--simulation-world sim.…]] for gas pressures, flows, capacity and what-if days");
                eprintln!("M0 daemon: [--ratebase-issues <candidate> <issues.jsonl>] once per release candidate");
                eprintln!("M0 daemon: [--archive-monitor <offline.json> <blake3>] for GATE-DATA-04");
                #[cfg(feature = "m1")]
                eprintln!("M1 daemon: [--books-replay <synthetic.json> <blake3>] for read-only shadow accounting");
                eprintln!("M0 daemon: [--archive-history <offline.json> <blake3>] for KA-DATA-10");
                eprintln!(
                    "fplined --role <daemon|harvester> --data-dir <dir> --socket <unix-path> [--credential-out <0600-json>] [--owner-credential-out <0600-json>] [--ci-credential-out <0600-json>] [--filing-config <owner-json>] [--forecast-log-config <owner-json>] [--print-forecast-log-policies] [--print-filing-forecast-policies] [--receipt-trust-anchors <json>] [--max-requests N] [--plan <json>] [--once] [--loopback-allow] [--outbox] [--check-robots] [--max-bytes N] [--curl-bin <path>] [--now-unix <secs>]"
                );
                #[cfg(feature = "m1")]
                println!("fplined --role gateway (--simulation-world <sim alias> | --receipt-world <sho or live world>) --custody-socket <path> --scorer-uid <uid> --data-dir <dir> --socket <path> [--credential-out <0600-json>] [--max-requests N]");
                return process::ExitCode::from(0);
            }
            other => {
                eprintln!("unknown argument '{other}'");
                return process::ExitCode::from(2);
            }
        }
    }

    #[cfg(feature = "m1")]
    if gateway != custody_socket.is_some() || gateway != scorer_uid.is_some()
        || (!gateway && receipt_world.is_some())
        || gateway && (cfg!(feature = "role-scorer") || simulation_world.is_some() == receipt_world.is_some()
            || owner_credential_out.is_some() || ci_credential_out.is_some()
            || plan_path.is_some() || once || allow_loopback || outbox_mode || check_robots
            || max_bytes.is_some() || curl_bin.is_some() || now_unix.is_some()
            || receipt_trust_anchors.is_some() || filing_config_path.is_some()
            || !ratebase_issues.is_empty() || archive_monitor.is_some() || archive_history.is_some()
            || books_replay.is_some() || meter_plan.is_some() || liquids_plan.is_some() || linepack_network.is_some() || log_config_path.is_some()
            || print_log_policies || print_filing_forecast_policies)
    {
        eprintln!("gateway requires exactly one simulation or receipt world, a custody socket, a scorer UID and local transport options");
        return process::ExitCode::from(2);
    }
    #[cfg(all(feature = "m0", feature = "m1"))]
    if firm_replay.is_some() && (gateway || role != ProcessRole::Daemon || filing_config_path.is_none()
        || print_filing_forecast_policies || print_log_policies) {
        eprintln!("--firm-replay requires the daemon and an installed --filing-config");
        return process::ExitCode::from(2);
    }
    if (archive_monitor.is_some() || archive_history.is_some()) && (!cfg!(feature = "m0") || role != ProcessRole::Daemon) {
        eprintln!("--archive-monitor and --archive-history require an m0 daemon");
        return process::ExitCode::from(2);
    }
    if !ratebase_issues.is_empty() && (!cfg!(feature = "m0") || role != ProcessRole::Daemon) {
        eprintln!("--ratebase-issues requires an m0 daemon");
        return process::ExitCode::from(2);
    }
    if print_filing_forecast_policies
        && (filing_config_path.is_none() || role != ProcessRole::Daemon || print_log_policies)
    {
        eprintln!("--print-filing-forecast-policies requires daemon mode and --filing-config; select one policy manifest at a time");
        return process::ExitCode::from(2);
    }
    if (print_log_policies && log_config_path.is_none())
        || (role == ProcessRole::Harvester && log_config_path.is_some()) {
        eprintln!("forecast log policies require daemon mode and --forecast-log-config <owner-json>");
        return process::ExitCode::from(2);
    }
    if role == ProcessRole::Harvester && filing_config_path.is_some() {
        eprintln!("--filing-config is a daemon read configuration; it does not authorize harvesting");
        return process::ExitCode::from(2);
    }

    // ProcessRole::Harvester runs completely isolated from daemon anchors, projections, and sockets.
    if role == ProcessRole::Harvester {
        return run_harvester_role(
            &data_dir,
            plan_path.as_deref(),
            once,
            allow_loopback,
            outbox_mode,
            check_robots,
            max_bytes,
            curl_bin,
            now_unix,
        );
    }

    #[cfg(not(feature = "m0"))]
    if log_config_path.is_some() {
        eprintln!("forecast log verification requires the m0 feature");
        return process::ExitCode::from(2);
    }
    #[cfg(feature = "m0")]
    let forecast_logs = match log_config_path.as_deref()
        .map(fpline_service::filing_config_io::load_forecast_log_policies).transpose() {
        Ok(logs) => logs,
        Err(error) => {
            eprintln!("fplined forecast log configuration refused: {error}");
            return process::ExitCode::from(5);
        }
    };
    #[cfg(feature = "m0")]
    if print_log_policies {
        let manifest = forecast_logs.as_ref().expect("log config required above").manifest();
        match fpline_envelope::json::encode(&manifest) {
            Ok(bytes) => println!("{}", String::from_utf8_lossy(&bytes)),
            Err(_) => return process::ExitCode::from(5),
        }
        return process::ExitCode::SUCCESS;
    }

    #[cfg(not(feature = "m0"))]
    if filing_config_path.is_some() {
        eprintln!("--filing-config requires a service binary built with the m0 feature");
        return process::ExitCode::from(2);
    }
    #[cfg(feature = "m0")]
    let filing_config = match filing_config_path.as_deref()
        .map(fpline_service::filing_config_io::load_filing_deployment).transpose()
    {
        Ok(config) => config,
        Err(error) => {
            eprintln!("fplined filing configuration refused: {error}");
            return process::ExitCode::from(5);
        }
    };
    #[cfg(feature = "m0")]
    if print_filing_forecast_policies {
        let Some(config) = &filing_config else {
            eprintln!("filing forecast source policy configuration is unavailable");
            return process::ExitCode::from(5);
        };
        return match fpline_envelope::json::encode(&config.forecast_filing_manifest()) {
            Ok(bytes) => {
                println!("{}", String::from_utf8_lossy(&bytes));
                process::ExitCode::SUCCESS
            }
            Err(_) => {
                eprintln!("filing forecast policy manifest exceeds its encoding bound");
                process::ExitCode::from(5)
            }
        };
    }
    let Ok(deployment) = DeploymentId::new("deplocal") else {
        return process::ExitCode::from(5);
    };
    let Ok(opid) = Opid::new(1) else {
        return process::ExitCode::from(5);
    };
    let world = WorldId::ShadowOperator { deployment, opid };
    #[cfg(feature = "m0")]
    let world = filing_config.as_ref().map_or(world, |config| config.world().clone());
    #[cfg(feature = "m1")]
    let simulated = simulation_world.is_some();
    #[cfg(feature = "m1")]
    let world = if let Some(reader) = receipt_world {
        reader
    } else if let Some(id) = simulation_world {
        #[cfg(feature = "m0")]
        if filing_config.is_some() {
            eprintln!("cannot mix simulated meters and a filing deployment");
            return process::ExitCode::from(2);
        }
        if (!gateway && meter_plan.is_none() && liquids_plan.is_none() && linepack_network.is_none()) || role != ProcessRole::Daemon {
            eprintln!("--simulation-world requires a gateway or a daemon with --meter-plan, --liquids-plan or --linepack-network");
            return process::ExitCode::from(2);
        }
        id
    } else { world };
    #[cfg(feature = "m1")]
    let session_key = if gateway { fresh_session_secret() } else { load_session_secret() };
    #[cfg(not(feature = "m1"))]
    let session_key = load_session_secret();
    let secret = match session_key {
        Ok(s) => s,
        Err(e) => {
            eprintln!("fplined session secret error: {e}");
            return process::ExitCode::from(5);
        }
    };
    let effective_uid = match fpline_runtime::current_euid() {
        Ok(u) => u,
        Err(e) => {
            eprintln!("fplined: cannot determine kernel effective UID: {e}");
            return process::ExitCode::from(fpline_envelope::ExitCode::FoundationIo as u8);
        }
    };
    #[cfg(feature = "m1")]
    if let (Some(path), Some(uid)) = (custody_socket, scorer_uid) {
        // The gateway has no ledger, projection, publisher or write role.
        // Its active world was fixed before any credential was issued.
        let (endpoint, credential) = match fpline_service::gym_gateway::Gateway::open(
            world, secret, path, uid,
        ) {
            Ok(pair) => pair,
            Err(reason) => {
                eprintln!("{reason}");
                return process::ExitCode::from(2);
            }
        };
        let output = credential_out.unwrap_or_else(|| data_dir.join("operator.cred.json"));
        if let Err(e) = write_gateway_credential(&output, &credential, effective_uid, &socket_path) {
            eprintln!("gateway could not issue its local credential: {e}");
            return process::ExitCode::from(5);
        }
        return match endpoint.serve(&socket_path, max_requests) {
            Ok(()) => process::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("gateway listener failed: {e}");
                process::ExitCode::from(5)
            }
        };
    }
    let mut node = match ServiceNode::open(
        role,
        &data_dir,
        world,
        secret,
        Some(DEFAULT_WORDING_TOML),
    ) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("fplined startup failed: {e}");
            let exit = if e.starts_with("FPLINE-REF-542 ") {
                fpline_envelope::ExitCode::Degraded
            } else {
                fpline_envelope::ExitCode::FoundationIo
            };
            return process::ExitCode::from(exit as u8);
        }
    };
    #[cfg(feature = "m1")]
    if let Some((path, pin)) = meter_plan {
        let mut raw = Vec::new();
        if role != ProcessRole::Daemon || File::open(path)
            .and_then(|f| f.take(json::MAX_BYTES as u64 + 1).read_to_end(&mut raw)).is_err() {
            eprintln!("--meter-plan requires a readable plan and daemon role");
            return process::ExitCode::from(2);
        }
        if let Err(reason) = node.install_meter_plan(&raw, pin) {
            eprintln!("invalid synthetic meter plan: {reason}");
            return process::ExitCode::from(2);
        }
    }
    #[cfg(feature = "m3")]
    if let Some((path, pin)) = linepack_network {
        let mut raw = Vec::new();
        if role != ProcessRole::Daemon || File::open(path)
            .and_then(|f| f.take(json::MAX_BYTES as u64 + 1).read_to_end(&mut raw)).is_err() {
            eprintln!("--linepack-network requires a readable network document and daemon role");
            return process::ExitCode::from(2);
        }
        if let Err(reason) = node.install_linepack(&raw, pin) {
            eprintln!("invalid network document: {reason}");
            return process::ExitCode::from(2);
        }
    }
    #[cfg(feature = "m1")]
    if let Some((path, pin)) = liquids_plan {
        let mut raw = Vec::new();
        if role != ProcessRole::Daemon || File::open(path)
            .and_then(|f| f.take(json::MAX_BYTES as u64 + 1).read_to_end(&mut raw)).is_err() {
            eprintln!("--liquids-plan requires a readable plan and daemon role");
            return process::ExitCode::from(2);
        }
        if let Err(reason) = node.install_liquids_plan(&raw, pin) {
            eprintln!("invalid synthetic liquids plan: {reason}");
            return process::ExitCode::from(2);
        }
    }
    #[cfg(feature = "m1")]
    if let Some((path, pin)) = books_replay {
        if role != ProcessRole::Daemon {
            eprintln!("--books-replay requires the daemon role");
            return process::ExitCode::from(2);
        }
        let mut raw = Vec::new();
        if File::open(path).and_then(|f| f.take(fpline_envelope::json::MAX_BYTES as u64 + 1).read_to_end(&mut raw)).is_err() {
            eprintln!("cannot initialize offline books replay");
            return process::ExitCode::from(5);
        }
        let Ok(signing_key) = books_signer(&data_dir) else {
            eprintln!("cannot open private books signer");
            return process::ExitCode::from(5);
        };
        if let Err(reason) = node.install_books_replay(&raw, pin, signing_key) {
            eprintln!("invalid books replay: {reason}");
            return process::ExitCode::from(2);
        }
    }
    #[cfg(feature = "m0")]
    for (kind, archive) in [("monitor", archive_monitor), ("history", archive_history)] {
        let Some((path, pin)) = archive else { continue };
        let mut raw = Vec::new();
        if File::open(path).and_then(|file| file.take(json::MAX_BYTES as u64 + 1).read_to_end(&mut raw)).is_err() {
            eprintln!("cannot read offline archive replay");
            return process::ExitCode::from(5);
        }
        let installed = match kind {
            "history" => node.install_archive_history(&raw, pin),
            _ => node.install_archive_monitor(&raw, pin),
        };
        if let Err(error) = installed {
            eprintln!("invalid archive {kind} evidence: {error}");
            return process::ExitCode::from(2);
        }
    }
    #[cfg(feature = "m0")]
    for (candidate, path) in ratebase_issues {
        const MAX_EXPORT_BYTES: u64 = 64 * 1024 * 1024;
        let mut raw = String::new();
        match File::open(path).and_then(|file| file.take(MAX_EXPORT_BYTES + 1).read_to_string(&mut raw)) {
            Ok(len) if (len as u64) <= MAX_EXPORT_BYTES => {}
            _ => {
                eprintln!("cannot read Ratebase Beads snapshot within 64 MiB");
                return process::ExitCode::from(5);
            }
        }
        if let Err(error) = node.install_ratebase_issues(&candidate, &raw) {
            eprintln!("invalid Ratebase Beads snapshot: {error}");
            return process::ExitCode::from(2);
        }
    }
    if let Some(anchors_path) = receipt_trust_anchors {
        if let Err(code) = attach_receipt_trust_anchors(&mut node, &anchors_path) {
            return code;
        }
    }

    #[cfg(feature = "m0")]
    {
        let installation = match filing_config {
            Some(config) => node.install_filing_deployment(config),
            None => node.ensure_no_pinned_filing_deployment(),
        };
        if let Err(error) = installation {
            eprintln!("fplined filing configuration refused: {error}");
            return process::ExitCode::from(5);
        }
    }

    #[cfg(all(feature = "m0", feature = "m1"))]
    if let Some(root) = firm_replay
        && let Err(reason) = node.install_firm_replay(root)
    {
        eprintln!("fplined private firm replay refused ({})", reason.code());
        return process::ExitCode::from(5);
    }

    #[cfg(feature = "m0")]
    if let Some(logs) = forecast_logs
        && let Err(error) = node.install_forecast_log_policies(logs)
    {
        eprintln!("fplined forecast policy enrollment refused: {error}");
        return process::ExitCode::from(5);
    }

    #[cfg(feature = "m1")]
    let simulated_billing = simulated && node.has_simulated_billing();
    #[cfg(feature = "m1")]
    let simulated_liquids = simulated && node.has_simulated_liquids();
    let mut issue_cred = |principal: &str, roles: &[ServiceRoleCap], surface: CallerSurface, path: &Path, label: Option<&str>| -> Result<String, process::ExitCode> {
        let cred = node.sessions_mut().issue(principal, roles.iter().copied().collect(), surface, "fplined", effective_uid);
        if let Err(e) = write_0600_credential(path, &cred.credential_id, &cred.token, effective_uid, &socket_path, label) {
            eprintln!("fplined failed writing 0600 {} credential file: {e}", label.unwrap_or("bootstrap"));
            return Err(process::ExitCode::from(5));
        }
        Ok(cred.credential_id)
    };
    let cred_path = credential_out.unwrap_or_else(|| data_dir.join("operator.cred.json"));
    let roles = vec![ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite, ServiceRoleCap::CertRead, ServiceRoleCap::RepairAdmin, ServiceRoleCap::Harvester];
    #[cfg(feature = "m1")]
    let roles = {
        let mut roles = roles;
        if simulated {
            roles.push(ServiceRoleCap::MeasurementAuthority);
            if simulated_billing {
                roles.extend([ServiceRoleCap::BillingIssuer, ServiceRoleCap::TrackerFiler]);
            }
            if simulated_liquids {
                roles.push(ServiceRoleCap::Scheduler);
            }
        }
        roles
    };
    let Ok(bootstrap_id) = issue_cred("operator-local", &roles, CallerSurface::InteractiveHuman, &cred_path, None) else { return process::ExitCode::from(5); };
    eprintln!("fplined daemon listening on unix:{} (bootstrap credential_id={bootstrap_id} written 0600 to {})", socket_path.display(), cred_path.display());
    if let Some(owner_path) = owner_credential_out {
        let Ok(owner_id) = issue_cred("owner-local", &[ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::Owner, ServiceRoleCap::LeadDecision], CallerSurface::InteractiveHuman, &owner_path, Some("owner")) else { return process::ExitCode::from(5); };
        eprintln!("fplined owner credential_id={owner_id} written 0600 to {}", owner_path.display());
    }
    if let Some(ci_path) = ci_credential_out {
        let Ok(ci_id) = issue_cred("ci-local", &[ServiceRoleCap::PublicRead, ServiceRoleCap::CiGateRunner], CallerSurface::Service, &ci_path, Some("ci")) else { return process::ExitCode::from(5); };
        eprintln!("fplined ci credential_id={ci_id} written 0600 to {}", ci_path.display());
    }

    match serve_unix_socket(&mut node, &socket_path, max_requests) {
        Ok(_) => process::ExitCode::from(0),
        Err(e) => {
            eprintln!("fplined socket error: {e}");
            process::ExitCode::from(5)
        }
    }
}

fn credential_bytes(
    id: &str,
    token: &str,
    peer_uid: u32,
    socket: &Path,
    role_tag: Option<&str>,
) -> Result<Vec<u8>, String> {
    let mut map = BTreeMap::from([
        ("credential_id".into(), JsonValue::string(id)),
        ("token".into(), JsonValue::string(token)),
        ("peer_uid".into(), JsonValue::unsigned(u64::from(peer_uid))),
        ("socket".into(), JsonValue::string(socket.display().to_string())),
    ]);
    if let Some(r) = role_tag {
        map.insert("role".into(), JsonValue::string(r));
    }
    json::encode(&JsonValue::Object(map)).map_err(|e| e.to_string())
}

/// Ephemeral gateway sessions never replace an operator's credential.
/// Exclusive creation also rejects an existing link or another gateway.
#[cfg(feature = "m1")]
fn write_gateway_credential(
    path: &Path,
    credential: &fpline_service::SessionCredential,
    user: u32,
    socket: &Path,
) -> std::io::Result<()> {
    use std::io::{ErrorKind, Write};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
    let parent = path.parent().filter(|dir| dir.is_absolute() && path.file_name().is_some())
        .ok_or(ErrorKind::InvalidInput)?;
    if !socket.is_absolute() || path == socket || path.components().any(|p| p == std::path::Component::ParentDir) {
        return Err(ErrorKind::InvalidInput.into());
    }
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(parent)?;
    let info = parent.symlink_metadata()?;
    if !info.is_dir() || info.uid() != user || info.mode() & 0o777 != 0o700
        || parent.canonicalize()? != parent
    {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let data = credential_bytes(&credential.credential_id, &credential.token, user, socket, None)
        .map_err(|_| ErrorKind::InvalidData)?;
    let mut file = File::options().create_new(true).write(true).mode(0o600).open(path)?;
    file.write_all(&data)?;
    file.sync_all()?;
    File::open(parent)?.sync_all()
}

#[cfg(all(test, feature = "m1"))]
#[test]
fn gateway_credential_is_private_and_never_replaces_an_existing_session() {
    use fpline_core::hash::hash;
    use std::fs;
    use std::os::unix::fs::MetadataExt;
    let base = std::env::var_os("BIG_SCRATCH").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let nonce = hash(&fresh_session_secret().unwrap());
    let dir = base.canonicalize().unwrap().join(format!("bd148-gateway-{nonce}"));
    let user = fpline_runtime::current_euid().unwrap();
    let mut sessions = fpline_service::SessionAuthority::new(
        WorldId::parse("sim.wabcdef.1234abcd").unwrap(),
        fresh_session_secret().unwrap(),
        1,
    );
    let mut issue = || sessions.issue(
        "operator-local",
        [ServiceRoleCap::OperatorRead].into(),
        CallerSurface::InteractiveHuman,
        "fplined",
        user,
    );
    let path = dir.join("operator.cred.json");
    let socket = dir.join("api.sock");
    let first = issue();
    write_gateway_credential(&path, &first, user, &socket).unwrap();
    assert_eq!(fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
    let before = fs::metadata(&path).unwrap();
    assert_eq!((before.uid(), before.mode() & 0o777), (user, 0o600));
    let saved = hash(&fs::read(&path).unwrap());
    let second = issue();
    assert!(!hash(first.token.as_bytes()).matches_tag(hash(second.token.as_bytes()).as_bytes()));
    let err = write_gateway_credential(&path, &second, user, &socket).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(fs::metadata(&path).unwrap().ino(), before.ino());
    assert!(saved.matches_tag(hash(&fs::read(&path).unwrap()).as_bytes()));
    let expected = credential_bytes(&first.credential_id, &first.token, user, &socket, None).unwrap();
    assert!(saved.matches_tag(hash(&expected).as_bytes()));
}

fn write_0600_credential(
    path: &std::path::Path,
    credential_id: &str,
    token: &str,
    peer_uid: u32,
    socket_path: &std::path::Path,
    role_tag: Option<&str>,
) -> Result<(), String> {
    let raw_p = path.as_os_str().as_encoded_bytes();
    if path.file_name().is_none() {
        return Err(format!("invalid credential path `{}`", path.display()));
    }
    if raw_p.is_empty() || raw_p == b"." || raw_p.ends_with(b"/") || raw_p.ends_with(b"/.")
        || path.components().any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!("refusing non-file or traversal credential path `{}`", path.display()));
    }
    let parent_dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent_dir {
        if let Ok(m) = std::fs::symlink_metadata(parent) && (m.file_type().is_symlink() || !m.file_type().is_dir()) {
            return Err(format!("refusing symlink or non-directory credential parent `{}`", parent.display()));
        }
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        if !std::fs::symlink_metadata(parent).is_ok_and(|m| !m.file_type().is_symlink() && m.file_type().is_dir()) {
            return Err(format!("refusing symlink or non-directory credential parent `{}`", parent.display()));
        }
    }
    let bytes = credential_bytes(credential_id, token, peer_uid, socket_path, role_tag)?;
    credential_file::write(path, &bytes).map_err(|e| e.to_string())
}

#[cfg(feature = "m0")]
fn attach_receipt_trust_anchors(node: &mut ServiceNode, path: &Path) -> Result<(), process::ExitCode> {
    let fail = |stage: &str, err: String| { eprintln!("fplined --receipt-trust-anchors {stage} ({}): {err}", path.display()); process::ExitCode::from(2) };
    let bytes = fpline_service::daemon::read_bounded_regular_file(path, json::MAX_BYTES).map_err(|e| fail("read", e))?;
    let parsed = fpline_filing::score_codec::decode_receipt_trust_anchors_json(&bytes).map_err(|e| fail("decode", e))?;
    let anchors = parsed.into_iter().map(|a| fpline_forecast::PinnedTrustAnchor::new(a.authority_or_log_id, a.public_key, a.expected_digest).map_err(|e| fail("anchor", e.to_owned()))).collect::<Result<Vec<_>, _>>()?;
    let verifier = fpline_forecast::PinnedReceiptVerifier::from_anchors(anchors).map_err(|e| fail("verifier", e.to_owned()))?;
    eprintln!("fplined attached {} pinned Ed25519 receipt trust anchor(s) from {}", verifier.len(), path.display());
    node.set_receipt_signature_verifier(Some(std::sync::Arc::new(verifier)));
    Ok(())
}

#[cfg(not(feature = "m0"))]
fn attach_receipt_trust_anchors(_node: &mut ServiceNode, _path: &Path) -> Result<(), process::ExitCode> {
    eprintln!("fplined --receipt-trust-anchors requires feature 'm0' (fpline-forecast)");
    Err(process::ExitCode::from(2))
}

#[cfg(feature = "m0")]
fn emit_harvest_result(value: &JsonValue) -> Result<(), String> {
    let mut bytes = json::encode(value).map_err(|e| format!("encode harvester result: {e}"))?;
    bytes.push(b'\n');
    let mut out = std::io::stdout().lock();
    out.write_all(&bytes).and_then(|()| out.flush()).map_err(|e| format!("write harvester result: {e}"))
}

#[cfg(feature = "m0")]
#[allow(clippy::too_many_arguments)]
fn run_harvester_role(
    data_dir: &std::path::Path,
    plan_path: Option<&std::path::Path>,
    once: bool,
    allow_loopback: bool,
    outbox_mode: bool,
    check_robots: bool,
    max_bytes: Option<usize>,
    curl_bin: Option<PathBuf>,
    now_unix: Option<i64>,
) -> process::ExitCode {
    use fpline_service::harvester::{
        DefaultHarvesterTransport, HarvesterConfig, HarvesterEngine, parse_plan,
    };

    let clock = || -> Result<i64, String> {
        if let Some(now) = now_unix {
            return if allow_loopback { Ok(now) } else { Err("--now-unix requires isolated loopback mode".into()) };
        }
        let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?;
        i64::try_from(elapsed.as_secs()).map_err(|e| e.to_string())
    };
    let mut cfg = HarvesterConfig::new(data_dir.to_path_buf());
    cfg.allow_loopback = allow_loopback;
    cfg.outbox_mode = outbox_mode;
    cfg.check_robots = check_robots;
    if let Some(mb) = max_bytes {
        cfg.max_bytes = mb;
    }
    if let Some(cb) = curl_bin {
        cfg.curl_bin = cb;
    }

    let mut plan_files: Vec<PathBuf> = Vec::new();
    if let Some(p) = plan_path {
        plan_files.push(p.to_path_buf());
    } else {
        match fpline_service::daemon::ensure_harvester_dir(data_dir, Some("pending_plans"), false) {
            Ok(Some(pending_dir)) => match std::fs::read_dir(&pending_dir) {
                Ok(entries) => {
                    for entry in entries {
                        let p = match entry {
                            Ok(e) => e.path(),
                            Err(e) => { eprintln!("fplined harvester error: read pending_plans entry: {e}"); return process::ExitCode::from(4); }
                        };
                        if p.extension().and_then(|e| e.to_str()) == Some("json") { plan_files.push(p); }
                    }
                    plan_files.sort();
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => { eprintln!("fplined harvester error: read pending_plans {}: {e}", pending_dir.display()); return process::ExitCode::from(4); }
            },
            Ok(None) => {}
            Err(e) => { eprintln!("fplined harvester error: {e}"); return process::ExitCode::from(4); }
        }
    }

    if plan_files.is_empty() {
        let idle = JsonValue::Object(BTreeMap::from([
            ("role".into(), JsonValue::string("harvester")),
            ("status".into(), JsonValue::string("idle")),
            ("once".into(), JsonValue::Bool(once)),
            ("plans_processed".into(), JsonValue::unsigned(0)),
            ("data_dir".into(), JsonValue::string(data_dir.display().to_string())),
        ]));
        if let Err(e) = emit_harvest_result(&idle) {
            eprintln!("fplined harvester error: {e}");
            return process::ExitCode::from(5);
        }
        return process::ExitCode::from(0);
    }

    let transport = DefaultHarvesterTransport {
        allow_loopback: cfg.allow_loopback,
        curl_bin: cfg.curl_bin.clone(),
    };
    let mut worker: Option<HarvesterEngine> = None;
    let mut reports = Vec::new();
    let mut report_bytes = 0usize;
    let mut pending = Vec::new();
    let mut total_refused = 0usize;
    let mut total_errors = 0usize;
    let mut refusal_exit: u8 = 0;
    if once { plan_files.truncate(1); }
    for pf in &plan_files {
        let plan_bytes = match fpline_service::daemon::read_bounded_regular_file(pf, json::MAX_BYTES) {
            Ok(b) => b,
            Err(e) => { eprintln!("fplined harvester read plan: {e}"); return process::ExitCode::from(5); }
        };
        let (hosts, items) = match parse_plan(&plan_bytes) {
            Ok(parsed) => parsed,
            Err(e) => {
                eprintln!("fplined harvester plan error ({}): {e}", pf.display());
                return process::ExitCode::from(if e.starts_with("FPLINE-REF-305 ") { 7 } else { 2 });
            }
        };
        let now_secs = match clock() {
            Ok(now) => now,
            Err(e) => { eprintln!("fplined harvester clock: {e}"); return process::ExitCode::from(5); }
        };
        let engine = if let Some(engine) = &mut worker {
            if let Err(e) = engine.check_plan_hosts(hosts) {
                eprintln!("fplined harvester init error: {e}");
                return process::ExitCode::from(5);
            }
            engine
        } else {
            match HarvesterEngine::open(cfg.clone(), hosts, now_secs) {
                Ok(engine) => worker.insert(engine),
                Err(e) => {
                    eprintln!("fplined harvester init error: {e}");
                    return process::ExitCode::from(5);
                }
            }
        };
        if plan_path.is_none() && !fpline_service::daemon::read_bounded_regular_file(pf, json::MAX_BYTES).is_ok_and(|b| b == plan_bytes) {
            eprintln!("fplined harvester pending plan changed before dispatch");
            return process::ExitCode::from(6);
        }
        let report = match engine.execute_with_clock(&items, &transport, &clock) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("fplined harvester execution error: {e}");
                return process::ExitCode::from(5);
            }
        };
        total_refused += report.refused_count;
        total_errors += report.error_count;
        for it in &report.items {
            if let fpline_service::harvester::HarvestItemOutcome::Refused { code, .. } = it {
                let mapped = fpline_envelope::ExitCode::for_refusal(*code, fpline_envelope::FreshnessPolicy::RequiredByGate)
                    .map(|ec| ec as u8)
                    .unwrap_or(3);
                refusal_exit = refusal_exit.max(mapped);
            }
        }
        let row = report.encode_json().and_then(|bytes| {
            report_bytes += bytes.len();
            if report_bytes > json::MAX_BYTES {
                return Err("combined reports exceed the output limit, drain with --once".into());
            }
            json::parse(&bytes).map_err(|e| e.to_string())
        });
        match row {
            Ok(row) => reports.push(row),
            Err(e) => {
                eprintln!("fplined harvester report error: {e}");
                return process::ExitCode::from(5);
            }
        }
        if plan_path.is_none() {
            pending.push((pf, fpline_core::hash::hash(&plan_bytes)));
        }
    }
    // Keep the worker lock until the bounded result is flushed and each
    // exact queued plan is archived. On failure, durable receipts guard replay.
    let out = JsonValue::Object(BTreeMap::from([("role".into(), JsonValue::string("harvester")), ("plans_processed".into(), JsonValue::unsigned(reports.len() as u64)), ("reports".into(), JsonValue::Array(reports)),]));
    if let Err(e) = emit_harvest_result(&out) {
        eprintln!("fplined harvester error: {e}");
        return process::ExitCode::from(5);
    }
    for (pf, plan_digest) in pending {
        if let Err(e) = worker.as_ref().ok_or("missing worker".to_owned()).and_then(HarvesterEngine::locked_directory) {
            eprintln!("fplined harvester archive error: {e}");
            return process::ExitCode::from(5);
        }
        if let Some(fname) = pf.file_name() {
            let archived_dir = match fpline_service::daemon::ensure_harvester_dir(data_dir, Some("processed_plans"), true) {
                Ok(Some(d)) => d,
                Ok(None) => { eprintln!("fplined harvester missing processed_plans"); return process::ExitCode::from(5); }
                Err(e) => { eprintln!("fplined harvester processed_plans error: {e}"); return process::ExitCode::from(5); }
            };
            let dst = match fpline_service::daemon::read_bounded_regular_file(pf, json::MAX_BYTES)
                .and_then(|raw| {
                    if fpline_core::hash::hash(&raw) != plan_digest { return Err("pending plan changed during dispatch".into()) }
                    fpline_service::daemon::unique_archive_dest(&archived_dir, fname, &raw).map_err(|e| e.to_string())
                })
            {
                Ok(p) => p,
                Err(e) => { eprintln!("fplined harvester archive dest error ({}): {e}", pf.display()); return process::ExitCode::from(5); }
            };
            if let Err(e) = std::fs::rename(pf, &dst) {
                eprintln!("fplined harvester archive plan error ({}): {e}", pf.display());
                return process::ExitCode::from(5);
            }
            let mut osfs = fpline_runtime::storage::OsDurableFs::new();
            for dir in [Some(archived_dir.as_path()), pf.parent()].into_iter().flatten() {
                if let Err(e) = fpline_runtime::storage::DurableFs::flush_dir(&mut osfs, dir, fpline_runtime::storage::FlushMode::for_current_target()) {
                    eprintln!("fplined harvester archive flush: {e}");
                    return process::ExitCode::from(5);
                }
            }
        }
    }
    let err_exit: u8 = if total_errors > 0 { 4 } else { 0 };
    let ref_exit: u8 = if total_refused > 0 { if refusal_exit == 0 { 3 } else { refusal_exit } } else { 0 };
    process::ExitCode::from(err_exit.max(ref_exit))
}

#[cfg(not(feature = "m0"))]
#[allow(clippy::too_many_arguments)]
fn run_harvester_role(
    _data_dir: &std::path::Path,
    _plan_path: Option<&std::path::Path>,
    _once: bool,
    _allow_loopback: bool,
    _outbox_mode: bool,
    _check_robots: bool,
    _max_bytes: Option<usize>,
    _curl_bin: Option<PathBuf>,
    _now_unix: Option<i64>,
) -> process::ExitCode {
    eprintln!("fplined harvester requires feature 'm0' (fpline-harvest)");
    process::ExitCode::from(2)
}
