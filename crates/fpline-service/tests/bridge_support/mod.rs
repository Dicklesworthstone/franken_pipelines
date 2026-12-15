//! Run on the same worker as the three independently built executables.
use fpline_core::hash::Hasher;
use fpline_coupon::testlog::{ValidationContext, validate_log_bytes};
use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

fn pin(path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = Hasher::new();
    let mut bytes = [0_u8; 65536];
    loop {
        let n = file.read(&mut bytes)?;
        if n == 0 {
            return Ok(format!("blake3:{}", hash.finalize().to_hex()));
        }
        hash.update(&bytes[..n]);
    }
}

pub fn run(
    bead: &str,
    script: &str,
    daemon: &Path,
    additional: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let profile = match (
        cfg!(feature = "projection-fsqlite"),
        cfg!(feature = "projection-segments"),
    ) {
        (true, false) => "m0",
        (false, true) => "m0-kill-fsql",
        _ => return Err("run each projection profile in its own Cargo invocation".into()),
    };
    let started = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
    let root = std::env::temp_dir().join(format!(
        "bridge-{bead}-{}-{}",
        std::process::id(),
        started.as_nanos()
    ));
    fs::create_dir(&root)?;
    let log = root.join("bridge.ndjson");
    let mut cmd = Command::new("bash");
    cmd.current_dir(repo)
        .arg(repo.join("tests/e2e").join(script))
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("FPLINE_BRIDGE_PROFILE", profile);
    let mut ctx = ValidationContext::default();
    if let Some(source) = option_env!("RCH_BUILD_SOURCE") {
        cmd.env("FPLINE_BRIDGE_BUILD_SOURCE", source);
    }
    let mut processes = vec![
        "tools.deps",
        "tools.stack",
        "tools.layers",
        "tools.scope",
        "tools.flags",
        "tools.security",
        "tools.contract",
        "worker.ebb",
        "worker.publish",
        "worker.repeat",
        "worker.interrupt",
        "worker.resume",
        "gate.write",
        "gate.denied",
        "orient.bare",
        "orient.next",
        "orient.list",
        "daemon.initial",
        "daemon.warm",
        "daemon.corrupt",
        "daemon.missing",
        "ingest.1",
        "ingest.2",
        "ingest.3",
    ];
    if bead == "BD-967" {
        processes.extend([
            "daemon.lost",
            "lost.write",
            "daemon.reopen",
            "reopen.retry",
            "reopen.show",
            "reopen.bytes",
            "reopen.anchor",
            "authority.refusal",
        ]);
        ctx.require_fault_steps
            .extend(["reopen.once", "authority.refusal"].map(String::from));
    }
    ctx.require_exec_steps
        .extend(processes.iter().copied().map(String::from));
    for (name, var) in [
        ("fpline", "FPLINE_BIN"),
        ("fplined", "FPLINED_BIN"),
        ("xtask", "XTASK_BIN"),
    ] {
        let path = if name == "fplined" {
            daemon.to_owned()
        } else {
            std::env::var_os(var)
                .map(PathBuf::from)
                .unwrap_or_else(|| daemon.with_file_name(name))
        };
        let path = path
            .canonicalize()
            .map_err(|e| format!("supply matching {var}: {e}"))?;
        let digest = pin(&path)?;
        ctx.expected_bin_digests.insert(name.into(), digest.clone());
        cmd.env(var, path).env(format!("{var}_BLAKE3"), digest);
    }
    let result = cmd.output()?;
    assert!(
        result.status.success(),
        "{bead} {profile} {log:?}\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let bytes = fs::read(&log)?;
    let validation = validate_log_bytes(&bytes, &mut ctx);
    assert!(validation.valid, "{:?}", validation.failures);
    let rows = fpline_formats::testlog::decode(&bytes).unwrap();
    let mut seen = BTreeSet::new();
    let mut bins = BTreeSet::new();
    for row in &rows {
        assert_eq!(row.get("bead").unwrap().as_str(), Some(bead));
        assert_eq!(row.get("verdict").unwrap().as_str(), Some("PASS"));
        let step = row.get("step").unwrap().as_str().unwrap();
        assert!(seen.insert(step), "duplicate {step}");
        if let Some(exec) = row.get("exec").and_then(|v| v.get("bin")) {
            bins.insert(exec.as_str().unwrap());
        }
    }
    assert_eq!(bins, BTreeSet::from(["fpline", "fplined", "xtask"]));
    let required = [
        "scenario.tools",
        "scenario.registry",
        "scenario.discovery",
        "scenario.gate",
        "scenario.orientation",
        "scenario.harvest",
        "scenario.projection",
        "coverage",
        "closure.witness",
        "docs.replacement",
        "gate.denied",
        "gate.write",
        "worker.zero_hits",
        "worker.raw",
        "worker.once",
        "worker.recovered",
        "offline.stopped",
        "orient.read",
        "initial.digests",
        "warm.digests",
        "missing.digests",
        "corrupt.digests",
    ];
    for step in required
        .into_iter()
        .chain(processes)
        .chain(additional.iter().copied())
    {
        assert!(seen.contains(step), "missing {step}");
    }
    let mut cas = fpline_object::CasStore::open(root.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&bytes).unwrap();
    assert_eq!(
        validation.cas_root,
        format!("blake3:{}", manifest.root.to_hex())
    );
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, bytes);
    println!(
        "{bead} {profile} verified log {} in {root:?}",
        validation.cas_root
    );
    Ok(())
}
