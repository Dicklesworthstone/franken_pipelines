//! BD-980. The driver exercises the installed client and a matching native daemon.
//! AC1 and AC2 cover every registry row. AC3 uses typed responses and mutations.
#![forbid(unsafe_code)]

use fpline_coupon::testlog::{ValidationContext, append_validated_log, hash_binary_file};
use fpline_object::CasStore;
use fpline_verbs::{
    Registry, Rows,
    wire::{JsonValue, json},
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn installed_output_contracts() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("missing crates directory")?
        .parent()
        .ok_or("missing project root")?;
    let cli = Path::new(env!("CARGO_BIN_EXE_fpline")).canonicalize()?;
    // `cargo test -p fpline-service -p fpline-cli` builds the daemon beside the CLI.
    let supplied = env::var_os("FPLINED_BIN").map(PathBuf::from);
    let built_together = supplied.is_none();
    let daemon = supplied
        .unwrap_or_else(|| cli.with_file_name("fplined"))
        .canonicalize()
        .map_err(|e| format!("supply the same candidate's M0 FPLINED_BIN: {e}"))?;
    let dir = env::temp_dir().join(format!(
        "fpl980-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir(&dir)?;
    let log = dir.join("contracts.ndjson");
    let mut ctx = ValidationContext::default();
    let mut cmd = Command::new("bash");
    cmd.current_dir(root)
        .arg("tests/e2e/bd-980.sh")
        .env("FPLINE_TESTLOG_OUT", &log);
    let bins = [("fpline", &cli), ("fplined", &daemon)];
    for (name, path) in bins {
        let pin = hash_binary_file(path)?;
        let var = format!("{}_BIN", name.to_ascii_uppercase());
        let expected = env::var(format!("{var}_BLAKE3"));
        match expected {
            Ok(expected) => assert_eq!(pin, expected, "candidate changed for {name}"),
            Err(env::VarError::NotPresent) if name == "fpline" || built_together => {}
            Err(_) => return Err(format!("supply {var}_BLAKE3 from the candidate build").into()),
        }
        cmd.env(&var, path).env(format!("{var}_BLAKE3"), &pin);
        ctx.expected_bin_digests.insert(name.into(), pin);
    }
    for (key, path) in [
        ("stack_lock", "franken-stack.lock"),
        ("fixtures", "crates/fpline-cli/catalog/outputs.json"),
        ("registry", "crates/fpline-cli/catalog/verbs.toml"),
        ("driver", "tests/e2e/bd_980.py"),
        ("script", "tests/e2e/bd-980.sh"),
        ("client", "tests/e2e/keys_m0_matrix.py"),
        ("testlog", "tests/e2e/testlog_v1.py"),
        ("carrier", "crates/fpline-cli/tests/e2e_bd_980.rs"),
        ("questions", "registries/questions.toml"),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&root.join(path))?);
    }
    let registry = Registry::load("verbs.toml", include_str!("../catalog/verbs.toml"))?;
    let Rows::Verbs(rows) = registry.rows() else {
        return Err("expected verb registry".into());
    };
    let mut steps = vec!["catalog".to_owned()];
    let mut ids: Vec<_> = rows.iter().map(|row| row.id.as_str()).collect();
    ids.sort_unstable();
    steps.extend(
        ids.into_iter()
            .map(|id| format!("schema.{}", id.replace('-', "_"))),
    );
    steps.extend(
        [
            "stack",
            "doctor",
            "gate",
            "card",
            "answer",
            "page",
            "units",
            "sources",
            "effect",
            "reply.gate_rb_01",
            "reply.gate_rb_05",
            "reply.gate_data_04",
            "reply.ka_data_10",
            "denial",
        ]
        .map(String::from),
    );
    ctx.require_exec_steps.extend(steps.iter().cloned());
    assert_eq!(
        ctx.require_exec_steps.len(),
        steps.len(),
        "colliding step IDs"
    );
    let output = cmd.output()?;
    assert!(
        output.status.success(),
        "{log:?} {:?} {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    for (name, path) in bins {
        assert_eq!(hash_binary_file(path)?, ctx.expected_bin_digests[name]);
    }
    let raw = fs::read(&log)?;
    let mut cas = CasStore::open(dir.join("evidence"))?;
    let receipt = append_validated_log(&raw, &mut cas, &ctx)?;
    let restored = receipt.restore_verified(&cas, &ctx)?;
    assert_eq!(restored, raw);
    let summary = json::parse(&output.stdout)?;
    assert_eq!(
        summary.get("log_digest").and_then(JsonValue::as_str),
        Some(receipt.raw_log_digest.as_str())
    );
    assert_eq!(
        summary.get("trace_digest").and_then(JsonValue::as_str),
        Some(receipt.trace_digest.as_str())
    );
    let mut expected = vec!["run.start".to_owned()];
    expected.extend(steps);
    expected.push("run.end".to_owned());
    let records = std::str::from_utf8(&restored)?.lines().collect::<Vec<_>>();
    assert_eq!(records.len(), expected.len());
    for (line, name) in records.into_iter().zip(expected) {
        let r = json::parse(line.as_bytes())?;
        assert_eq!(r.get("bead").and_then(JsonValue::as_str), Some("BD-980"));
        assert_eq!(
            r.get("step").and_then(JsonValue::as_str),
            Some(name.as_str())
        );
        assert_eq!(r.get("verdict").and_then(JsonValue::as_str), Some("PASS"));
    }
    Ok(())
}
