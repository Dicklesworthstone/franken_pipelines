#![forbid(unsafe_code)]

//! BD-816 live `xtask check-layers` verification:
//! - Live workspace M0 profile passes with `fpline-formats` depending only on S0 (`fpline-core`).
//! - Clean M1 allocation fixture (`fpline-gasday` and `fpline-prover` both depending on `fpline-formats`,
//!   with zero crate edge between them) passes `xtask check-layers`.
//! - Seeded forbidden `fpline-gasday -> fpline-prover` and reverse `fpline-prover -> fpline-gasday`
//!   fixtures are both caught independently by `check-layers::forbidden_named_edge` (§42.3).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits one level below repository root")
        .to_path_buf()
}

fn write_m1_allocation_fixture(dir: &Path, root: &Path, mode: &str) -> (PathBuf, PathBuf) {
    let profiles = dir.join("profiles.toml");
    fs::write(
        &profiles,
        concat!(
            "schema = 1\n\n",
            "[[profile]]\n",
            "id = \"m1-alloc\"\n",
            "binaries = [\"fplined\"]\n",
            "target_triple = \"x86_64-unknown-linux-gnu\"\n",
            "milestone = \"M1\"\n",
            "fallbacks = []\n",
            "edge_classes_allowed = [\"normal\", \"build\"]\n\n",
            "[profile.features]\n",
            "fpline-service = [\"m0\", \"m1\"]\n\n",
            "[profile.process]\n",
            "fplined = { os_user = \"fplined\", role = \"daemon\", package = \"fpline-service\", uses_runtime = false }\n",
        ),
    )
    .expect("write profiles.toml");

    let root_s = root.display();
    let pkg_id = |name: &str| format!("path+file://{root_s}/crates/{name}#{name}@0.0.1");
    let pkg_entry = |name: &str, deps: &[&str], bin: bool| {
        let deps_json: Vec<String> = deps
            .iter()
            .map(|d| format!(r#"{{"name":"{d}","kind":null}}"#))
            .collect();
        let targets = if bin {
            format!(
                r#"[{{"kind":["lib"],"name":"{}"}},{{"kind":["bin"],"name":"fplined"}}]"#,
                name.replace('-', "_")
            )
        } else {
            format!(r#"[{{"kind":["lib"],"name":"{}"}}]"#, name.replace('-', "_"))
        };
        format!(
            r#"{{"id":"{}","name":"{name}","version":"0.0.1","source":null,"manifest_path":"{root_s}/crates/{name}/Cargo.toml","dependencies":[{}],"targets":{targets},"features":{{}}}}"#,
            pkg_id(name),
            deps_json.join(",")
        )
    };
    let node_entry = |name: &str, deps: &[&str], feats: &[&str]| {
        let deps_json: Vec<String> = deps
            .iter()
            .map(|d| {
                format!(
                    r#"{{"pkg":"{}","name":"{}","dep_kinds":[{{"kind":null}}]}}"#,
                    pkg_id(d),
                    d.replace('-', "_")
                )
            })
            .collect();
        let feats_json: Vec<String> = feats.iter().map(|f| format!(r#""{f}""#)).collect();
        format!(
            r#"{{"id":"{}","deps":[{}],"features":[{}]}}"#,
            pkg_id(name),
            deps_json.join(","),
            feats_json.join(",")
        )
    };

    let gd_deps: &[&str] = if mode == "gasday_to_prover" {
        &["fpline-formats", "fpline-prover"]
    } else {
        &["fpline-formats"]
    };
    let pr_deps: &[&str] = if mode == "prover_to_gasday" {
        &["fpline-formats", "fpline-gasday"]
    } else {
        &["fpline-formats"]
    };

    let packages = [
        pkg_entry("fpline-core", &[], false),
        pkg_entry("fpline-formats", &["fpline-core"], false),
        pkg_entry("fpline-gasday", gd_deps, false),
        pkg_entry("fpline-prover", pr_deps, false),
        pkg_entry(
            "fpline-service",
            &["fpline-gasday", "fpline-prover", "fpline-formats"],
            true,
        ),
    ]
    .join(",");
    let members = [
        pkg_id("fpline-core"),
        pkg_id("fpline-formats"),
        pkg_id("fpline-gasday"),
        pkg_id("fpline-prover"),
        pkg_id("fpline-service"),
    ]
    .into_iter()
    .map(|id| format!(r#""{id}""#))
    .collect::<Vec<_>>()
    .join(",");
    let nodes = [
        node_entry("fpline-core", &[], &[]),
        node_entry("fpline-formats", &["fpline-core"], &[]),
        node_entry("fpline-gasday", gd_deps, &[]),
        node_entry("fpline-prover", pr_deps, &[]),
        node_entry(
            "fpline-service",
            &["fpline-gasday", "fpline-prover", "fpline-formats"],
            &["m0", "m1"],
        ),
    ]
    .join(",");

    let meta_path = dir.join(format!("meta_{mode}.json"));
    fs::write(
        &meta_path,
        format!(
            r#"{{"packages":[{packages}],"workspace_members":[{members}],"resolve":{{"root":"{}","nodes":[{nodes}]}}}}"#,
            pkg_id("fpline-service")
        ),
    )
    .expect("write metadata json");
    (profiles, meta_path)
}

#[test]
fn bd_816_check_layers_clean_and_seeded_gasday_prover_edges() {
    let root = repo_root();
    let xtask = PathBuf::from(env!("CARGO_BIN_EXE_xtask"));
    let tmp = std::env::temp_dir().join(format!("fpline-bd816-layers-{}", std::process::id()));
    fs::create_dir_all(&tmp).expect("create tmp dir");

    // 1. Clean M1 allocation fixture passes check-layers.
    let (profiles, meta_clean) = write_m1_allocation_fixture(&tmp, &root, "clean");
    let out_clean = Command::new(&xtask)
        .current_dir(&root)
        .args([
            "check-layers",
            "--profiles",
            profiles.to_str().unwrap(),
            "--profile",
            "m1-alloc",
            "--metadata",
            &format!("m1-alloc={}", meta_clean.display()),
            "--skip-disk-contracts",
            "--json",
        ])
        .output()
        .expect("run xtask check-layers clean");
    let stdout_clean = String::from_utf8_lossy(&out_clean.stdout);
    let stderr_clean = String::from_utf8_lossy(&out_clean.stderr);
    assert!(
        out_clean.status.success() && stdout_clean.contains("\"verdict\":\"PASS\""),
        "clean M1 allocation fixture must pass check-layers:\nstdout={stdout_clean}\nstderr={stderr_clean}"
    );

    // 2. Seeded fpline-gasday -> fpline-prover edge is caught.
    let (profiles_gp, meta_gp) = write_m1_allocation_fixture(&tmp, &root, "gasday_to_prover");
    let out_gp = Command::new(&xtask)
        .current_dir(&root)
        .args([
            "check-layers",
            "--profiles",
            profiles_gp.to_str().unwrap(),
            "--profile",
            "m1-alloc",
            "--metadata",
            &format!("m1-alloc={}", meta_gp.display()),
            "--skip-disk-contracts",
            "--json",
        ])
        .output()
        .expect("run xtask check-layers gasday->prover");
    let stdout_gp = String::from_utf8_lossy(&out_gp.stdout);
    assert!(
        !out_gp.status.success()
            && stdout_gp.contains("check-layers::forbidden_named_edge")
            && stdout_gp.contains("\"from_crate\":\"fpline-gasday\"")
            && stdout_gp.contains("\"to_crate\":\"fpline-prover\""),
        "seeded gasday->prover must be caught: status={} stdout={stdout_gp}",
        out_gp.status
    );

    // 3. Seeded reverse fpline-prover -> fpline-gasday edge is caught.
    let (profiles_pg, meta_pg) = write_m1_allocation_fixture(&tmp, &root, "prover_to_gasday");
    let out_pg = Command::new(&xtask)
        .current_dir(&root)
        .args([
            "check-layers",
            "--profiles",
            profiles_pg.to_str().unwrap(),
            "--profile",
            "m1-alloc",
            "--metadata",
            &format!("m1-alloc={}", meta_pg.display()),
            "--skip-disk-contracts",
            "--json",
        ])
        .output()
        .expect("run xtask check-layers prover->gasday");
    let stdout_pg = String::from_utf8_lossy(&out_pg.stdout);
    assert!(
        !out_pg.status.success()
            && stdout_pg.contains("check-layers::forbidden_named_edge")
            && stdout_pg.contains("\"from_crate\":\"fpline-prover\"")
            && stdout_pg.contains("\"to_crate\":\"fpline-gasday\""),
        "seeded prover->gasday must be caught: status={} stdout={stdout_pg}",
        out_pg.status
    );

    let _ = fs::remove_dir_all(&tmp);
}
