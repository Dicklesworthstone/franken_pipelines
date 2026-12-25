//! Owner-file and restart regressions; all configuration and identities here
//! are synthetic. These tests do not qualify source rights or storage support.
#![cfg(all(feature = "m0", unix))]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::WorldId;
use fpline_envelope::{JsonValue, json};
use fpline_service::{
    CallerSurface, FilingDeploymentConfig, ProcessRole, ServiceNode, ServiceRoleCap,
    filing_config::MAX_FILING_CONFIG_BYTES, filing_config_io::load_filing_deployment,
};

const DENY_ALL: &[u8] = include_bytes!("fixtures/filing-deployment-deny-all.json");
static NEXT: AtomicU64 = AtomicU64::new(1);

fn private_dir(name: &str) -> PathBuf {
    use std::os::unix::fs::MetadataExt;
    let candidate = std::env::temp_dir();
    let uid = fpline_runtime::unix_peer::current_process_uid().unwrap_or(u32::MAX);
    let trusted = fs::canonicalize(&candidate).ok().is_some_and(|dir| {
        dir.ancestors().all(|ancestor| {
            fs::symlink_metadata(ancestor).ok().is_some_and(|m| {
                let sticky_root = m.uid() == 0 && m.mode() & 0o1000 != 0;
                m.is_dir() && (m.uid() == uid || m.uid() == 0) && (m.mode() & 0o022 == 0 || sticky_root)
            })
        })
    });
    // Up to 48 more bytes follow, and a Unix socket's path can be 103 on a Mac.
    let base = if trusted && candidate.as_os_str().len() <= 55 { candidate } else { PathBuf::from("/tmp") };
    let nonce = (SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() & 0xffff_ffff) as u32;
    let short: String = name.chars().take(12).collect();
    let path = base.join(format!(
        "fcio-{short}-{}-{nonce:08x}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    DirBuilder::new().mode(0o700).create(&path).unwrap();
    path
}

fn object(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    match value { JsonValue::Object(fields) => fields, _ => panic!("fixture object required") }
}
fn field<'a>(value: &'a mut JsonValue, path: &[&str]) -> &'a mut JsonValue {
    let mut current = value;
    for key in path { current = object(current).get_mut(*key).unwrap(); }
    current
}
fn bundle(policy_epoch: u64, bases_epoch: u64) -> JsonValue {
    let mut value = json::parse(DENY_ALL).unwrap();
    *field(&mut value, &["policy", "epoch"]) = JsonValue::unsigned(policy_epoch);
    *field(&mut value, &["registry", "bases_toml"]) = JsonValue::string(format!(
        "registry = \"bases\"\nschema_version = 1\nepoch = {bases_epoch}\nbases = []\n"
    ));
    value
}
fn parsed(value: &JsonValue) -> FilingDeploymentConfig {
    FilingDeploymentConfig::parse(&json::encode(value).unwrap()).unwrap()
}
fn write_file(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new().create_new(true).write(true).mode(0o600).open(path).unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}
fn open(path: &Path) -> ServiceNode {
    ServiceNode::open(ProcessRole::Daemon, path, WorldId::parse("shp.fixture").unwrap(), [43; 32], None).unwrap()
}
fn fence(path: &Path) -> PathBuf { path.join("ops").join("filing-config").join("current.json") }
fn install(path: &Path, value: &JsonValue) {
    let mut node = open(path);
    node.install_filing_deployment(parsed(value)).unwrap();
    assert_eq!(node.sessions().policy_epoch(), parsed(value).policy_epoch());
}

#[test]
fn owner_file_loader_rejects_links_writable_files_special_paths_and_oversize() {
    let root = private_dir("file-boundary");
    let path = root.join("owner.json");
    write_file(&path, DENY_ALL);
    assert_eq!(load_filing_deployment(&path).unwrap().world(), &WorldId::parse("shp.fixture").unwrap());
    fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
    assert!(load_filing_deployment(&path).is_ok());
    for mode in [0o620, 0o602, 0o666] {
        fs::set_permissions(&path, Permissions::from_mode(mode)).unwrap();
        assert!(load_filing_deployment(&path).is_err());
    }
    fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
    let link = root.join("linked.json");
    symlink(&path, &link).unwrap();
    assert!(load_filing_deployment(&link).is_err());
    let dangling = root.join("dangling.json");
    symlink(root.join("absent.json"), &dangling).unwrap();
    assert!(load_filing_deployment(&dangling).is_err());
    assert!(load_filing_deployment(&root).is_err());
    let oversized = root.join("oversized.json");
    write_file(&oversized, &vec![b' '; MAX_FILING_CONFIG_BYTES + 1]);
    assert!(load_filing_deployment(&oversized).is_err());
    fs::set_permissions(&root, Permissions::from_mode(0o777)).unwrap();
    assert!(load_filing_deployment(&path).is_err(), "uncontrolled parent must not permit a file substitution race");
    fs::set_permissions(&root, Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn policy_and_registry_floors_survive_reopen_and_advance_independently() {
    let root = private_dir("epochs");
    let data = root.join("data");
    let initial = bundle(3, 4);
    install(&data, &initial);
    let saved = fs::read(fence(&data)).unwrap();
    install(&data, &initial);
    assert_eq!(fs::read(fence(&data)).unwrap(), saved, "same-byte retry preserves the fence");
    let mut changed_policy = initial.clone();
    *field(&mut changed_policy, &["policy", "worlds"]) = JsonValue::Array(vec![
        JsonValue::Object(BTreeMap::from([
            ("world".into(), JsonValue::string("shp.fixture")),
            ("label".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                ("kind".into(), JsonValue::string("internal")), ("scope".into(), JsonValue::Null),
            ]))])),
        ])),
    ]);
    for rejected in [bundle(2, 4), bundle(4, 3), changed_policy] {
        let mut node = open(&data);
        assert!(node.install_filing_deployment(parsed(&rejected)).is_err());
        assert_eq!(fs::read(fence(&data)).unwrap(), saved);
    }
    install(&data, &bundle(4, 4));
    install(&data, &bundle(4, 5));
    assert_ne!(fs::read(fence(&data)).unwrap(), saved);
    assert_eq!(fs::metadata(fence(&data)).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::metadata(fence(&data).parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
    assert!(open(&data).ensure_no_pinned_filing_deployment().is_err());
}

#[test]
fn population_schema_upgrade_requires_policy_advance_and_preserves_the_existing_fence() {
    let root = private_dir("population-schema-upgrade");
    let data = root.join("data");
    let initial = bundle(3, 4);
    install(&data, &initial);
    let saved = fs::read(fence(&data)).unwrap();
    let mut upgraded = initial.clone();
    *field(&mut upgraded, &["schema"]) = JsonValue::string("fpline.filing-deployment/2");
    object(&mut upgraded).insert("return_mappings".into(), JsonValue::Array(vec![]));
    let mut node = open(&data);
    assert!(node.install_filing_deployment(parsed(&upgraded)).is_err(),
        "the schema and population selection are part of the persisted authority");
    assert_eq!(fs::read(fence(&data)).unwrap(), saved);
    drop(node);
    *field(&mut upgraded, &["policy", "epoch"]) = JsonValue::unsigned(4);
    install(&data, &upgraded);
    let accepted = fs::read(fence(&data)).unwrap();
    install(&data, &upgraded);
    assert_eq!(fs::read(fence(&data)).unwrap(), accepted);
    let mut prior_schema = initial;
    *field(&mut prior_schema, &["policy", "epoch"]) = JsonValue::unsigned(4);
    let mut node = open(&data);
    assert!(node.install_filing_deployment(parsed(&prior_schema)).is_err(),
        "removing population selectors also requires a new policy epoch");
    assert_eq!(fs::read(fence(&data)).unwrap(), accepted);
}

#[test]
fn changed_unit_assignments_and_reader_bindings_need_their_own_epoch_advance() {
    let root = private_dir("configuration-equivalence");
    let data = root.join("data");
    let mut initial = bundle(1, 1);
    *field(&mut initial, &["registry", "bases_toml"]) = JsonValue::string(include_str!(
        "../../../fixtures/golden/registry/bases/input.toml"));
    *field(&mut initial, &["registry", "bindings"]) = JsonValue::Array(vec![
        JsonValue::Object(BTreeMap::from([
            ("basis".into(), JsonValue::string("BTU-IT")), ("unit".into(), JsonValue::string("Dth")),
        ])),
    ]);
    install(&data, &initial);
    let saved = fs::read(fence(&data)).unwrap();
    let mut changed_units = initial.clone();
    *field(&mut changed_units, &["registry", "bindings"]) = JsonValue::Array(vec![]);
    *field(&mut changed_units, &["policy", "epoch"]) = JsonValue::unsigned(2);
    let mut node = open(&data);
    assert!(node.install_filing_deployment(parsed(&changed_units)).is_err(),
        "policy advance cannot reinterpret persisted quantities at the same basis epoch");
    drop(node);
    let mut changed_reader = initial.clone();
    *field(&mut changed_reader, &["readers"]) = JsonValue::Array(vec![
        JsonValue::Object(BTreeMap::from([
            ("principal".into(), JsonValue::string("operator-local")),
            ("scope".into(), JsonValue::Object(BTreeMap::from([
                ("world".into(), JsonValue::string("shp.fixture")),
                ("context".into(), JsonValue::string("CELL-FIL")),
                ("principal".into(), JsonValue::string("synthetic-original-decider")),
                ("observation_policy".into(), JsonValue::string(fpline_core::hash::hash(b"synthetic observation policy").to_hex())),
            ]))),
            ("purpose".into(), JsonValue::string("analysis")),
            ("usage".into(), JsonValue::Object(BTreeMap::from([
                ("venue".into(), JsonValue::Object(BTreeMap::from([
                    ("kind".into(), JsonValue::string("internal")), ("scope".into(), JsonValue::string("analysis")),
                ]))),
                ("form".into(), JsonValue::string("typed_value")), ("sources".into(), JsonValue::Array(vec![])),
            ]))),
        ])),
    ]);
    let mut node = open(&data);
    assert!(node.install_filing_deployment(parsed(&changed_reader)).is_err());
    assert_eq!(fs::read(fence(&data)).unwrap(), saved);
    drop(node);
    *field(&mut changed_reader, &["policy", "epoch"]) = JsonValue::unsigned(2);
    install(&data, &changed_reader);
}

#[test]
fn missing_or_corrupt_fence_never_resets_deployment_history() {
    for (case, bytes) in [
        ("truncated", b"{".to_vec()),
        ("unknown", b"{\"schema\":\"future\"}".to_vec()),
        ("oversized", vec![b' '; 4097]),
    ] {
        let root = private_dir(case);
        let data = root.join("data");
        install(&data, &bundle(2, 1));
        fs::write(fence(&data), &bytes).unwrap();
        let mut node = open(&data);
        assert!(node.install_filing_deployment(parsed(&bundle(1, 1))).is_err());
        assert_eq!(fs::read(fence(&data)).unwrap(), bytes);
    }
    let root = private_dir("missing-fence");
    let data = root.join("data");
    let mut node = open(&data);
    DirBuilder::new().mode(0o700).create(fence(&data).parent().unwrap()).unwrap();
    assert!(node.install_filing_deployment(parsed(&bundle(1, 1))).is_err());
    assert!(!fence(&data).exists());
    assert!(node.ensure_no_pinned_filing_deployment().is_err());
}

#[test]
fn foreign_world_or_existing_sessions_refuse_before_creating_a_fence() {
    let root = private_dir("installation-order");
    let data = root.join("data");
    let mut node = open(&data);
    let mut foreign = bundle(1, 1);
    *field(&mut foreign, &["world"]) = JsonValue::string("shp.other");
    *field(&mut foreign, &["policy", "worlds"]) = JsonValue::Array(vec![
        JsonValue::Object(BTreeMap::from([
            ("world".into(), JsonValue::string("shp.other")), ("label".into(), JsonValue::Array(vec![])),
        ])),
    ]);
    assert!(node.install_filing_deployment(parsed(&foreign)).is_err());
    assert!(!fence(&data).parent().unwrap().exists());
    node.sessions_mut().issue("operator-local", BTreeSet::from([ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman, "fplined", 501);
    assert!(node.install_filing_deployment(parsed(&bundle(1, 1))).is_err());
    assert!(!fence(&data).parent().unwrap().exists());
}

#[test]
fn policy_advance_rejects_previous_credentials_even_with_the_same_boot_secret() {
    let root = private_dir("session-epoch");
    let data = root.join("data");
    let issue = |node: &mut ServiceNode| node.sessions_mut().issue(
        "operator-local", BTreeSet::from([ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let mut old = open(&data);
    old.install_filing_deployment(parsed(&bundle(1, 1))).unwrap();
    let old_credential = issue(&mut old);
    drop(old);
    let mut new = open(&data);
    new.install_filing_deployment(parsed(&bundle(2, 1))).unwrap();
    let new_credential = issue(&mut new);
    assert_eq!(old_credential.credential_id, new_credential.credential_id);
    assert!(old_credential.token != new_credential.token, "owner policy epoch must change the credential MAC");
    assert!(new.sessions().authenticate(&old_credential, 501, "fplined").is_err());
    assert_eq!(new.sessions().authenticate(&new_credential, 501, "fplined").unwrap().policy_epoch, 2);
}

fn run_binary(root: &Path, config: Option<&Path>, label: &str) -> (Output, PathBuf, PathBuf) {
    let credential = root.join(format!("credential-{label}.json"));
    let socket = root.join("daemon.sock");
    let mut command = Command::new(env!("CARGO_BIN_EXE_fplined"));
    command.arg("--data-dir").arg(root.join("data"))
        .arg("--socket").arg(&socket)
        .arg("--credential-out").arg(&credential)
        .arg("--max-requests").arg("0");
    if let Some(config) = config { command.arg("--filing-config").arg(config); }
    (command.output().unwrap(), credential, socket)
}

#[test]
fn real_binary_installs_owner_bundle_and_blocks_restart_rollback_before_credentials() {
    let root = private_dir("binary-startup");
    let config = root.join("owner.json");
    write_file(&config, &json::encode(&bundle(7, 3)).unwrap());
    let (first, first_credential, socket) = run_binary(&root, Some(&config), "first");
    assert!(first.status.success(), "{}", String::from_utf8_lossy(&first.stderr));
    assert!(first_credential.is_file());
    assert!(!socket.exists(), "zero-request daemon closes its socket normally");
    let saved = fs::read(fence(&root.join("data"))).unwrap();
    let persisted = json::parse(&saved).unwrap();
    assert_eq!(persisted.get("world").and_then(JsonValue::as_str), Some("shp.fixture"));
    let (same, second_credential, _) = run_binary(&root, Some(&config), "same");
    assert!(same.status.success(), "{}", String::from_utf8_lossy(&same.stderr));
    assert!(second_credential.is_file());
    fs::write(&config, json::encode(&bundle(6, 3)).unwrap()).unwrap();
    let (refused, refused_credential, refused_socket) = run_binary(&root, Some(&config), "rollback");
    assert_eq!(refused.status.code(), Some(5));
    assert!(!refused_credential.exists());
    assert!(!refused_socket.exists());
    assert_eq!(fs::read(fence(&root.join("data"))).unwrap(), saved);
    let (missing, missing_credential, _) = run_binary(&root, None, "missing");
    assert_eq!(missing.status.code(), Some(5));
    assert!(!missing_credential.exists());
}

#[test]
fn real_binary_refuses_invalid_config_without_logging_it_or_issuing_credentials() {
    let root = private_dir("binary-rejection");
    let config = root.join("owner.json");
    let mut invalid = bundle(1, 1);
    object(&mut invalid).insert("private_mistake".into(), JsonValue::string("synthetic-secret-must-not-be-logged"));
    write_file(&config, &json::encode(&invalid).unwrap());
    let (result, credential, socket) = run_binary(&root, Some(&config), "invalid");
    assert_eq!(result.status.code(), Some(5));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("synthetic-secret-must-not-be-logged"));
    assert!(!credential.exists());
    assert!(!socket.exists());
    assert!(!root.join("data").exists(), "parse failure precedes opening any service state");
}

#[test]
fn real_binary_prints_forecast_source_policy_without_opening_service_state() {
    let root = private_dir("forecast-source-policy");
    let config = root.join("owner.json");
    let value = bundle(1, 1);
    write_file(&config, &json::encode(&value).unwrap());
    let data = root.join("data");
    let credential = root.join("operator.json");
    let socket = root.join("daemon.sock");
    let result = Command::new(env!("CARGO_BIN_EXE_fplined"))
        .arg("--role").arg("daemon")
        .arg("--filing-config").arg(&config)
        .arg("--print-filing-forecast-policies")
        .arg("--data-dir").arg(&data)
        .arg("--credential-out").arg(&credential)
        .arg("--socket").arg(&socket).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert_eq!(json::parse(&result.stdout).unwrap(), parsed(&value).forecast_filing_manifest());
    assert!(!data.exists());
    assert!(!credential.exists());
    assert!(!socket.exists());

    for args in [
        vec!["--print-filing-forecast-policies"],
        vec!["--role", "harvester", "--filing-config", config.to_str().unwrap(), "--print-filing-forecast-policies"],
        vec!["--filing-config", config.to_str().unwrap(), "--print-filing-forecast-policies", "--print-forecast-log-policies"],
    ] {
        let refused = Command::new(env!("CARGO_BIN_EXE_fplined")).args(args).output().unwrap();
        assert_eq!(refused.status.code(), Some(2));
        assert!(refused.stdout.is_empty());
    }
}
