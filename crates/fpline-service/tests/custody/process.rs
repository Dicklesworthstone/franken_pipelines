//! The process test verifies its own ordered case table independently of
//! the driver's counts. Only a validated, re-read public log enters CAS.
use super::{
    lab::{at, string},
    *,
};
use fpline_core::hash::Hasher;
use fpline_coupon::{
    mutation::{ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary},
    testlog::{ValidationContext, append_validated_log, validate_log_bytes},
};
use fpline_object::CasStore;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    process::Command,
};
type Check<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
fn executable_digest(path: &Path) -> Check<Digest> {
    let mut file = fs::File::open(path)?;
    let mut h = Hasher::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(h.finalize());
        }
        h.update(&buf[..n]);
    }
}
fn verify_steps(bytes: &[u8], published: &str) -> Check {
    let rows = fpline_formats::testlog::decode(bytes)?;
    assert_eq!(rows.len(), CASES.len() + 2);
    assert_eq!(fpline_formats::testlog::encode(&rows)?, bytes);
    let mut lines = std::str::from_utf8(bytes)?.lines();
    let head = parse(lines.next().ok_or("no run header")?.as_bytes())?;
    assert_eq!(string(&head, "step"), "run.start");
    for &(step, code) in CASES {
        let line = parse(lines.next().ok_or("missing custody row")?.as_bytes())?;
        assert_eq!(string(&line, "step"), step);
        assert_eq!(string(&line, "bead"), BEAD);
        assert_eq!(string(&line, "gate"), GATE);
        assert_eq!(string(&line, "cmp"), "eq");
        assert_eq!(string(&line, "verdict"), "PASS");
        let seed = at(&line, "seed");
        assert_eq!(string(seed, "kind"), "commitment");
        assert_eq!(string(seed, "value"), published);
        let expected = at(&line, "expected");
        let observed = at(&line, "observed");
        assert_eq!(string(expected, "src"), format!("spec:{BEAD}"));
        let want = code.map_or(V::Bool(true), |x| V::string(x.to_string()));
        for side in [expected, observed] {
            assert_eq!(
                string(side, "t"),
                if code.is_some() { "int" } else { "bool" }
            );
            assert_eq!(at(side, "v"), &want);
        }
        if let Some(n) = code.filter(|x| *x > 0) {
            assert_eq!(
                string(at(&line, "refusal"), "code"),
                format!("FPLINE-REF-{n}")
            );
        } else {
            assert_eq!(at(&line, "refusal"), &V::Null);
        }
        if let Some(kind) = step.strip_prefix("fault.") {
            let trial = TRIALS
                .iter()
                .find(|(k, _, _)| *k == kind)
                .ok_or("unregistered fault")?;
            assert_eq!(string(&line, "decision"), "caught");
            assert_eq!(string(at(&line, "fault"), "control"), trial.1);
            assert_eq!(string(at(&line, "fault"), "class"), kind);
        } else {
            assert_eq!(at(&line, "fault"), &V::Null);
            assert_eq!(
                string(&line, "decision"),
                if code.is_some_and(|n| n > 0) {
                    "refused"
                } else {
                    "accepted"
                }
            );
        }
        if step.starts_with("exec.") {
            let exec = at(&line, "exec");
            let bin = match step {
                "exec.provision" => PROBE,
                "exec.scorer" | "exec.cut" => "fpline-scored",
                id if id.ends_with("_gateway") => "fplined",
                _ => "fpline",
            };
            assert_eq!(string(exec, "bin"), bin);
            if step == "exec.cut" {
                assert_eq!(at(exec, "signal"), &V::unsigned(9));
                assert_eq!(string(exec, "outcome"), "signal");
            } else {
                let refused = code.is_some_and(|n| n > 0);
                let expected_exit = match code {
                    Some(560) => 6,
                    _ if refused => 7,
                    _ => 0,
                };
                assert_eq!(at(exec, "exit"), &V::unsigned(expected_exit));
                if bin == "fpline" {
                    assert_eq!(
                        string(exec, "envelope_event"),
                        if refused { "refusal" } else { "result" }
                    );
                }
            }
        }
    }
    let end = parse(lines.next().ok_or("missing run footer")?.as_bytes())?;
    assert_eq!(string(&end, "step"), "run.end");
    assert_eq!(string(&end, "verdict"), "PASS");
    assert!(lines.next().is_none());
    Ok(())
}

#[test]
fn isolated_scorer_and_gateway() -> Check {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let probe = env::current_exe()?.canonicalize()?;
    let scorer = Path::new(env!("CARGO_BIN_EXE_fpline-scored")).canonicalize()?;
    let gateway = PathBuf::from(
        env::var_os("FPLINED_BIN").ok_or("The lab needs a separate m1-gateway FPLINED_BIN")?,
    )
    .canonicalize()?;
    let cli =
        PathBuf::from(env::var_os("FPLINE_BIN").ok_or("The lab needs the m1-gateway FPLINE_BIN")?)
            .canonicalize()?;
    if gateway.parent() == scorer.parent() {
        return Err("scorer and gateway require separate build outputs".into());
    }
    for name in [
        "FPLINE_BD148_ACTOR_UID",
        "FPLINE_BD148_SCORER_UID",
        "FPLINE_BD148_GROUP",
    ] {
        if env::var(name)
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .is_none_or(|n| n == 0)
        {
            return Err(format!("{BEAD} needs an isolated Linux lab with {name}").into());
        }
    }
    let mut binaries = BTreeMap::new();
    for (bin, path) in [
        (PROBE, &probe),
        ("fpline-scored", &scorer),
        ("fplined", &gateway),
        ("fpline", &cli),
    ] {
        binaries.insert(
            bin.to_owned(),
            format!("blake3:{}", executable_digest(path)?),
        );
    }
    let work = scratch();
    let output = env::var_os("FPLINE_TESTLOG_OUT")
        .map_or_else(|| work.join("custody.ndjson"), |p| repo.join(p));
    let store = work.join("logs.cas");
    let mut cas = CasStore::open(&store)?;
    let mut roots = BTreeMap::new();
    let mut pins = BTreeMap::new();
    for &(key, path, source) in FILES {
        assert_eq!(fs::read(repo.join(path))?, source, "changed input {key}");
        pins.insert(key.into(), format!("blake3:{}", hash(source)));
        let (saved, _) = cas.put_bytes(source)?;
        assert!(roots.insert(key, saved.root).is_none());
    }
    pins.insert(
        "world".into(),
        format!("blake3:{}", hash(b"sim.wabcdef.1234abcd")),
    );
    let classes = TRIALS
        .iter()
        .map(|&(name, control, expected)| MutationClassEntry {
            class_id: name.into(),
            description: format!("Custody boundary {name}"),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "commitment after signed publication".into(),
            applicability: format!("{BEAD} signed lab custody only"),
            fixture_digest: hash(LAB_FIXTURE),
            capture_record_id: format!("{BEAD}/lab/v1/{name}"),
            inputs: vec![],
            controls: vec![ControlId::new(control)],
            ka_check: Some(format!("fault.{name}")),
            expected_refusal_code: expected,
            in_gate_rb04_denominator: false,
            owner_bead: BEAD.into(),
        })
        .collect();
    let library = MutationLibrary::build(
        LIBRARY,
        executable_digest(&probe)?,
        hash(include_bytes!("../../../../registries/gates.toml")),
        classes,
    )?;
    let registered = LibraryRegistry::new().register_in_cas(&mut cas, library)?;
    assert_eq!(
        cas.get_verified(registered.cas_root)?.1,
        registered.library.canonical_bytes()
    );
    pins.insert(
        "mutation_library".into(),
        registered.library.digest_prefixed(),
    );
    pins.insert(
        "mutation_cas".into(),
        format!("blake3:{}", registered.cas_root),
    );
    let mut ctx = ValidationContext {
        fault_library: Some(&registered.library),
        known_fixture_bins: binaries.keys().cloned().collect(),
        expected_bin_digests: binaries,
        expected_inputs: pins,
        require_exec_steps: CASES
            .iter()
            .filter(|(s, _)| s.starts_with("exec."))
            .map(|(s, _)| s.to_string())
            .collect(),
        require_fault_steps: TRIALS
            .iter()
            .map(|(s, _, _)| format!("fault.{s}"))
            .collect(),
        canaries: BTreeSet::from([
            "lab_private_member_48".into(),
            "lab_private_E5".into(),
            "70123456".into(),
            "court-".into(),
        ]),
        ..ValidationContext::default()
    };
    let run = Command::new("bash")
        .current_dir(&repo)
        .arg(SCRIPT)
        .env("FPLINE_SCORED_BIN", &scorer)
        .env(format!("{LAB_PREFIX}_PROBE"), &probe)
        .env("FPLINED_BIN", &gateway)
        .env("FPLINE_BIN", &cli)
        .env(
            format!("{LAB_PREFIX}_TRIALS"),
            registered.library.to_v10_json(),
        )
        .env(format!("{LAB_PREFIX}_CAS"), registered.cas_root.to_hex())
        .env("FPLINE_TESTLOG_OUT", &output)
        .output()?;
    if !run.status.success() {
        return Err(format!(
            "{BEAD} isolated process check {} in {}. No gate receipt.",
            run.status,
            work.display()
        )
        .into());
    }
    let summary = parse(&run.stdout)?;
    assert_eq!(string(&summary, "verdict"), "PASS");
    assert_eq!(at(&summary, "eligible"), &V::Bool(false));
    let commitment = string(&summary, "commitment");
    assert!(
        Digest::parse_hex(
            commitment
                .strip_prefix("blake3:")
                .ok_or("missing commitment")?
        )
        .is_ok()
    );
    let bytes = fs::read(&output)?;
    verify_steps(&bytes, commitment)?;
    let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
    assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
    assert_eq!(string(&summary, "log_digest"), receipt.raw_log_digest);
    assert_eq!(string(&summary, "trace_digest"), receipt.trace_digest);
    // Testlog 1 is the initial schema. There is no supported v0 reader.
    for invalid in ["fpline.testlog/0", "fpline.testlog/2"] {
        let bad = std::str::from_utf8(&bytes)?.replacen("fpline.testlog/1", invalid, 1);
        assert!(fpline_formats::testlog::decode(bad.as_bytes()).is_err());
        let report = validate_log_bytes(bad.as_bytes(), &mut ctx);
        assert_eq!(report.exit_code(), 8);
        assert!(
            report.failures[0]
                .rule
                .log_invalid_reason()
                .starts_with("log_invalid:V-")
        );
        assert!(append_validated_log(bad.as_bytes(), &mut cas, &ctx).is_err());
    }
    let changed = std::str::from_utf8(&bytes)?.replacen(
        ctx.expected_inputs["registry"].as_str(),
        &format!("blake3:{}", hash(b"other refusal registry")),
        1,
    );
    assert_ne!(changed.as_bytes(), bytes);
    assert!(append_validated_log(changed.as_bytes(), &mut cas, &ctx).is_err());
    drop(cas);
    CasStore::inspect_existing(&store, |cas| -> Check {
        for &(key, _, source) in FILES {
            assert_eq!(cas.get_verified(roots[key])?.1, source);
        }
        let restored = receipt.restore_verified(cas, &ctx)?;
        verify_steps(&restored, commitment)
    })??;
    println!(
        "{BEAD} private lab only. cases={} log={} trace={} validation={} store={}",
        CASES.len(),
        receipt.log_digest,
        receipt.trace_digest,
        receipt.validator_report_digest,
        store.display()
    );
    Ok(())
}
