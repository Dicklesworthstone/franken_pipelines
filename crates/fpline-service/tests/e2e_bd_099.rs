//! BD-099. Two controlled issuer vintages through real capture, extraction,
//! storage, daemon and CLI. This fixture does not qualify the M0 release cut.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
mod filing_config_common;
mod filing_rpc_common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;

use filing_config_common::{bundle, object, path, text};
use filing_rpc_common::{Rig, filing, reparse_retained};
use fpline_claim::{FilingVintage, Label, Recipient};
use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{JsonValue, json};
use fpline_time::AvailabilityTime;
use source_common::{at, id, world};
use std::{
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
};

fn owner_file(path: &Path, bytes: &[u8]) {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
}

#[test]
fn filing_history_cli_verifies_original_and_amendment_through_restart() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "provide the same-candidate CLI through FPLINE_BIN");
    let original = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let amended = filing("12.500", FilingVintage::Amended(1), 150, "v1", None);
    let mut rig = Rig::new(&[&original, &amended]);
    let (raw, proof) = rig.input(&original, 0);
    let start = rig.node.dispatch(fpline_service::ServiceRequest {
        credential: rig.credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "doctor.run".into(),
        idempotency_key: None,
        args: Default::default(),
    });
    assert_eq!(start.exit, fpline_envelope::ExitCode::Ok, "{}", start.human);
    let before = start.envelope.anchor().unwrap();
    let first = rig.admit(
        &original,
        &raw,
        &proof,
        "data02-original",
        100,
        AvailabilityTime::at(at(20)),
        None,
    );
    let (raw2, proof2) = rig.input(&amended, 200);
    let second = rig.admit(
        &amended,
        &raw2,
        &proof2,
        "data02-amendment",
        300,
        AvailabilityTime::at(at(250)),
        Some(original.extracted.fact().id().clone()),
    );
    // Reopen before constructing the independent replay inventory. Read the
    // original cut under the same later disclosure clock as the amendment.
    rig = rig.reopen();
    rig.set_time(400);
    let reader = bundle(
        &world(),
        1,
        &Label::public(),
        &rig.fixture.entitlements,
        &rig.fixture.current_rights,
        &rig.scope,
        &rig.fixture.usage,
    );
    let reader = fpline_service::FilingDeploymentConfig::parse(&json::encode(&reader).unwrap()).unwrap();
    rig.node
        .configure_filing_reads(reader.into_read_config())
        .unwrap();
    let mut subjects = Vec::new();
    for (row, source, commit, vintage, published, decision) in [
        (&original, &raw, first, FilingVintage::OriginallyFiled, -20, 100),
        (&amended, &raw2, second, FilingVintage::Amended(1), 150, 300),
    ] {
        let (manifest, bytes) = rig.node.cas().get_verified(source.raw.cas_root).unwrap();
        assert_eq!(manifest.raw_sha256_hex(), source.raw.source_sha256.to_hex());
        let reparsed = reparse_retained(String::from_utf8(bytes).unwrap(), vintage, published, "v1");
        assert_eq!(reparsed.extracted.fact().id(), &commit.receipt.fact);
        assert_eq!(reparsed.extracted.fact().digest(), row.extracted.fact().digest());
        let p = reparsed.extracted.provenance_for_storage();
        assert_eq!(p, row.extracted.provenance_for_storage());
        let read = rig.node.dispatch(fpline_service::ServiceRequest {
            credential: rig.credential.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "filing.get".into(),
            idempotency_key: None,
            args: [
                ("fact_id".into(), text(commit.receipt.fact.as_str())),
                ("as_of".into(), text(&commit.anchor)),
                (
                    "vintage".into(),
                    JsonValue::unsigned(commit.receipt.committed.seq),
                ),
            ]
            .into_iter()
            .collect(),
        });
        assert_eq!(read.exit, fpline_envelope::ExitCode::Ok, "{}", read.human);
        assert_eq!(read.envelope.anchor(), Some(commit.anchor.as_str()));
        assert_eq!(
            read.envelope.data()["fact_digest"],
            text(reparsed.extracted.fact().digest())
        );
        subjects.push(object([
            ("before", text(before)),
            ("decision", JsonValue::Number(at(decision).unix_seconds().to_string())),
            ("published", JsonValue::Number(at(published).unix_seconds().to_string())),
            ("admission", JsonValue::unsigned(commit.receipt.committed.seq)),
            ("cut", text(commit.anchor)),
            ("fact", text(commit.receipt.fact.as_str())),
            ("sha", text(source.raw.source_sha256.to_hex())),
            ("root", text(source.raw.cas_root.to_hex())),
            ("parser", text(p.parser.parser.as_str())),
            ("version", text(p.parser.parser_version.as_str())),
            ("digest", text(reparsed.extracted.fact().digest().to_hex())),
        ]));
    }

    // The local daemon issues operator-local. The original decider remains
    // reader, independently of the reviewer granted current disclosure.
    let mut rights = rig.fixture.current_rights.clone();
    for grant in &mut rights {
        grant
            .recipients
            .insert(Recipient::Principal(id("operator-local")));
    }
    let mut entitlements = rig.fixture.entitlements.clone();
    for grant in &mut entitlements {
        grant.principal = id("operator-local");
    }
    let mut config = bundle(
        &world(),
        2,
        &Label::public(),
        &entitlements,
        &rights,
        &rig.scope,
        &rig.fixture.usage,
    );
    *path(&mut config, &["readers", "0", "principal"]) = text("operator-local");
    let data = rig.dir.clone();
    drop(rig);
    let files = data.with_extension("data02");
    fs::DirBuilder::new().mode(0o700).create(&files).unwrap();
    let log = files.join("gate.ndjson");
    let owner = files.join("filing.json");
    let inventory = files.join("inventory.json");
    owner_file(&owner, &json::encode(&config).unwrap());
    fpline_service::filing_config_io::load_filing_deployment(&owner).unwrap();
    owner_file(&inventory, &json::encode(&JsonValue::Array(subjects)).unwrap());
    let run = Command::new("bash")
        .arg(repo.join("tests/e2e/gate_data_02.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("FPLINE_TEST_CAPTURE_DIR", data)
        .env("FPLINE_TEST_OWNER", owner)
        .env("FPLINE_TEST_INVENTORY", &inventory)
        .output()
        .expect("launch BD-099");
    assert!(
        run.status.success(),
        "BD-099 {:?} log {log:?}: {} {}",
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let raw = fs::read(&log).unwrap();
    let mut ctx = ValidationContext::default();
    for (bin, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
        ctx.expected_bin_digests
            .insert(bin.into(), hash_binary_file(path).unwrap());
    }
    ctx.expected_inputs
        .insert("fixtures".into(), hash_binary_file(&inventory).unwrap());
    ctx.expected_inputs.insert(
        "question_registry".into(),
        hash_binary_file(&repo.join("registries/questions.toml")).unwrap(),
    );
    let report = validate_log_bytes(&raw, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    let mut cas = fpline_object::CasStore::open(files.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(report.cas_root, format!("blake3:{}", manifest.root.to_hex()));
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let rows = fpline_formats::testlog::decode(&raw).unwrap();
    for (step, expected) in [
        ("census.facts", 1),
        ("census.raw", 1),
        ("trace.fact", 2),
        ("reparse.object", 2),
        ("vintage.retained", 2),
        ("question.trace", 2),
        ("question.exact", 1),
        ("question.before_admission", 1),
        ("question.before_availability", 1),
        ("question.superseded", 1),
        ("question.changes.source", 1),
        ("question.changes.cid", 1),
        ("question.changes.original", 1),
        ("question.changes.identity", 1),
        ("question.changes.unrelated", 1),
        ("restart.question.changes", 1),
        ("restart.question", 2),
        ("diff.full", 1),
        ("diff.original", 1),
        ("diff.amendment", 1),
        ("diff.identity", 1),
        ("diff.page", 2),
        ("diff.bad_filter", 1),
        ("diff.restart", 1),
        ("compare.sets", 1),
        ("wrong.cut", 1),
        ("wrong.sha", 1),
        ("unauthorized", 1),
        ("restart.trace", 1),
    ] {
        assert_eq!(
            rows.iter()
                .filter(|r| r.get("step").and_then(|v| v.as_str()) == Some(step)
                    && r.get("verdict").and_then(|v| v.as_str()) == Some("PASS"))
                .count(),
            expected,
            "{step}"
        );
    }
}
