//! `fplined` binary entry point (roles `daemon` and `harvester`, BD-046).
//!
//! Opens ONLY a local Unix domain socket (never a TCP listener, `OPEN-SUB-12`),
//! issues an operator session credential to stderr on startup when requested,
//! and dispatches requests through `ServiceNode`.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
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
    let mut file = File::open("/dev/urandom")
        .map_err(|e| format!("failed opening /dev/urandom for per-boot session secret: {e}"))?;
    let mut secret = [0u8; 32];
    file.read_exact(&mut secret)
        .map_err(|e| format!("failed reading 32 bytes from /dev/urandom: {e}"))?;
    Ok(secret)
}

fn main() -> process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut role = ProcessRole::Daemon;
    let mut data_dir = PathBuf::from("./fplined-data");
    let mut socket_path = PathBuf::from("./fplined-data/fplined.sock");
    let mut credential_out: Option<PathBuf> = None;
    let mut owner_credential_out: Option<PathBuf> = None;
    let mut max_requests: Option<usize> = None;
    let mut filing_config_path: Option<PathBuf> = None;
    let mut log_config_path: Option<PathBuf> = None;
    let mut print_log_policies = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--role" if i + 1 < args.len() => {
                match ProcessRole::parse(&args[i + 1]) {
                    Some(r) => role = r,
                    None => {
                        eprintln!("invalid --role '{}': expected daemon|harvester", args[i + 1]);
                        return process::ExitCode::from(2);
                    }
                }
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
            "--help" | "-h" => {
                eprintln!(
                    "fplined --role <daemon|harvester> --data-dir <dir> --socket <unix-path> [--credential-out <0600-json>] [--owner-credential-out <0600-json>] [--filing-config <owner-json>] [--forecast-log-config <owner-json>] [--print-forecast-log-policies] [--max-requests N]"
                );
                return process::ExitCode::from(0);
            }
            other => {
                eprintln!("unknown argument '{other}'");
                return process::ExitCode::from(2);
            }
        }
    }

    if (print_log_policies && log_config_path.is_none())
        || (role == ProcessRole::Harvester && log_config_path.is_some()) {
        eprintln!("forecast log policies require daemon mode and --forecast-log-config <owner-json>");
        return process::ExitCode::from(2);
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

    if role == ProcessRole::Harvester && filing_config_path.is_some() {
        eprintln!("--filing-config is a daemon read configuration; it does not authorize harvesting");
        return process::ExitCode::from(2);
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

    let Ok(deployment) = DeploymentId::new("deplocal") else {
        return process::ExitCode::from(5);
    };
    let Ok(opid) = Opid::new(1) else {
        return process::ExitCode::from(5);
    };
    let world = WorldId::ShadowOperator { deployment, opid };
    #[cfg(feature = "m0")]
    let world = filing_config.as_ref().map_or(world, |config| config.world().clone());
    let secret = match load_session_secret() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("fplined session secret error: {e}");
            return process::ExitCode::from(5);
        }
    };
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
            return process::ExitCode::from(5);
        }
    };

    if role == ProcessRole::Harvester {
        eprintln!(
            "fplined harvester role ready (data_dir={}, parsers remain sans-I/O over CAS)",
            data_dir.display()
        );
        return process::ExitCode::from(0);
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

    #[cfg(feature = "m0")]
    if let Some(logs) = forecast_logs
        && let Err(error) = node.install_forecast_log_policies(logs) {
        eprintln!("fplined forecast policy enrollment refused: {error}");
        return process::ExitCode::from(5);
    }

    let all_roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::CertRead,
        ServiceRoleCap::RepairAdmin,
    ]
    .into_iter()
    .collect();
    let effective_uid = match fpline_runtime::unix_peer::current_process_uid() {
        Ok(uid) => uid,
        Err(error) => {
            eprintln!("fplined could not verify its kernel process identity: {error}");
            return process::ExitCode::from(5);
        }
    };
    let bootstrap_cred = node.sessions_mut().issue(
        "operator-local",
        all_roles,
        CallerSurface::InteractiveHuman,
        "fplined",
        effective_uid,
    );
    let cred_path = credential_out.unwrap_or_else(|| data_dir.join("operator.cred.json"));
    if let Some(parent) = cred_path.parent()
        && !parent.as_os_str().is_empty()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        eprintln!("fplined failed creating credential parent dir: {e}");
        return process::ExitCode::from(5);
    }
    let cred_json = JsonValue::Object(BTreeMap::from([
        (
            "credential_id".into(),
            JsonValue::string(&bootstrap_cred.credential_id),
        ),
        ("token".into(), JsonValue::string(&bootstrap_cred.token)),
        ("peer_uid".into(), JsonValue::unsigned(u64::from(effective_uid))),
        (
            "socket".into(),
            JsonValue::string(socket_path.display().to_string()),
        ),
    ]));
    match json::encode(&cred_json).map_err(|e| e.to_string()).and_then(|bytes| {
        let staging = cred_path.with_file_name(format!(
            ".{}.staging.{}.tmp",
            cred_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("operator.cred.json"),
            process::id()
        ));
        let mut f = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&staging)
            .map_err(|e| e.to_string())?;
        std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
        f.write_all(&bytes)
            .and_then(|()| f.write_all(b"\n"))
            .and_then(|()| f.sync_all())
            .map_err(|e| e.to_string())?;
        drop(f);
        std::fs::rename(&staging, &cred_path).map_err(|e| e.to_string())?;
        if let Some(parent) = cred_path.parent()
            && !parent.as_os_str().is_empty()
            && let Ok(dir) = File::open(parent)
        {
            let _ = dir.sync_all();
        }
        Ok(())
    }) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("fplined failed writing 0600 bootstrap credential file: {e}");
            return process::ExitCode::from(5);
        }
    }
    eprintln!(
        "fplined daemon listening on unix:{} (bootstrap credential_id={} written 0600 to {})",
        socket_path.display(),
        bootstrap_cred.credential_id,
        cred_path.display()
    );

    if let Some(owner_path) = owner_credential_out {
        let owner_roles: BTreeSet<ServiceRoleCap> = [
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::Owner,
        ]
        .into_iter()
        .collect();
        let owner_cred = node.sessions_mut().issue(
            "owner-local",
            owner_roles,
            CallerSurface::InteractiveHuman,
            "fplined",
            effective_uid,
        );
        if let Some(parent) = owner_path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            eprintln!("fplined failed creating owner credential parent dir: {e}");
            return process::ExitCode::from(5);
        }
        let owner_json = JsonValue::Object(BTreeMap::from([
            (
                "credential_id".into(),
                JsonValue::string(&owner_cred.credential_id),
            ),
            ("token".into(), JsonValue::string(&owner_cred.token)),
            ("peer_uid".into(), JsonValue::unsigned(u64::from(effective_uid))),
            (
                "socket".into(),
                JsonValue::string(socket_path.display().to_string()),
            ),
            ("role".into(), JsonValue::string("owner")),
        ]));
        if let Err(e) = json::encode(&owner_json).map_err(|e| e.to_string()).and_then(|bytes| {
            let staging = owner_path.with_file_name(format!(
                ".{}.staging.{}.tmp",
                owner_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("owner.cred.json"),
                process::id()
            ));
            let mut f = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .mode(0o600)
                .open(&staging)
                .map_err(|e| e.to_string())?;
            std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
            f.write_all(&bytes)
                .and_then(|()| f.write_all(b"\n"))
                .and_then(|()| f.sync_all())
                .map_err(|e| e.to_string())?;
            drop(f);
            std::fs::rename(&staging, &owner_path).map_err(|e| e.to_string())?;
            if let Some(parent) = owner_path.parent()
                && !parent.as_os_str().is_empty()
                && let Ok(dir) = File::open(parent)
            {
                let _ = dir.sync_all();
            }
            Ok(())
        }) {
            eprintln!("fplined failed writing 0600 owner credential file: {e}");
            return process::ExitCode::from(5);
        }
        eprintln!(
            "fplined owner credential_id={} written 0600 to {}",
            owner_cred.credential_id,
            owner_path.display()
        );
    }

    match serve_unix_socket(&mut node, &socket_path, max_requests) {
        Ok(_) => process::ExitCode::from(0),
        Err(e) => {
            eprintln!("fplined socket error: {e}");
            process::ExitCode::from(5)
        }
    }
}
