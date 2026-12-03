//! `fplined` binary entry point (roles `daemon` and `harvester`, BD-046).
//!
//! Opens ONLY a local Unix domain socket (never a TCP listener, `OPEN-SUB-12`),
//! issues an operator session credential to stderr on startup when requested,
//! and dispatches requests through `ServiceNode`.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::process;

use fpline_core::{DeploymentId, Digest, Opid, WorldId};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, serve_unix_socket,
};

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
    let mut max_requests: Option<usize> = None;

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
                    "fplined --role <daemon|harvester> --data-dir <dir> --socket <unix-path> [--max-requests N]"
                );
                return process::ExitCode::from(0);
            }
            other => {
                eprintln!("unknown argument '{other}'");
                return process::ExitCode::from(2);
            }
        }
    }

    let Ok(deployment) = DeploymentId::new("deplocal") else {
        return process::ExitCode::from(5);
    };
    let Ok(opid) = Opid::new(1) else {
        return process::ExitCode::from(5);
    };
    let world = WorldId::ShadowOperator { deployment, opid };
    let secret = match load_session_secret() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("fplined session secret error: {e}");
            return process::ExitCode::from(5);
        }
    };
    let mut node = match ServiceNode::open(role, &data_dir, world, secret, None) {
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

    let all_roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::CertRead,
        ServiceRoleCap::RepairAdmin,
    ]
    .into_iter()
    .collect();
    let bootstrap_cred = node.sessions_mut().issue(
        "operator-local",
        all_roles,
        CallerSurface::InteractiveHuman,
        "fplined",
        0,
    );
    eprintln!(
        "fplined daemon listening on unix:{} (bootstrap credential_id={})",
        socket_path.display(),
        bootstrap_cred.credential_id
    );

    match serve_unix_socket(&mut node, &socket_path, max_requests) {
        Ok(_) => process::ExitCode::from(0),
        Err(e) => {
            eprintln!("fplined socket error: {e}");
            process::ExitCode::from(5)
        }
    }
}
