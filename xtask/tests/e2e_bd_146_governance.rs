#![forbid(unsafe_code)]

//! BD-146 live `xtask` governance verification for `fpline-gym-contract`:
//! - `xtask check-budgets --json` passes with `fpline-gym-contract` active (`<= 5.0 kLOC`, 10-section `CONTRACT.md`)
//! - `xtask check-flags --live --json` passes (zero literal D-02 flag identifiers or retired aliases)
//! - `xtask check-claims --json` passes (Layer K zero bare `f64`/`f32` in public signatures or casts)
//! - `xtask check-layers` passes on clean M1 Hydrotest fixture (`fpline-gym-contract` -> `claim`, `forecast`,
//!   zero `fpline-authz`) and catches a seeded `fpline-gym-contract -> fpline-authz` edge via `GATE-CORE-14`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits one level below repository root")
        .to_path_buf()
}

fn write_hydrotest_layer_fixture(dir: &Path, root: &Path, seed_authz: bool) -> (PathBuf, PathBuf) {
    let profiles = dir.join("profiles.toml");
    fs::write(
        &profiles,
        concat!(
            "schema = 1\n\n",
            "[[profile]]\n",
            "id = \"m1-gym\"\n",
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

    let gc_deps: &[&str] = if seed_authz {
        &["fpline-core", "fpline-formats", "fpline-registry", "fpline-claim", "fpline-forecast", "fpline-authz"]
    } else {
        &["fpline-core", "fpline-formats", "fpline-registry", "fpline-claim", "fpline-forecast"]
    };

    let mut packages = vec![
        pkg_entry("fpline-core", &[], false),
        pkg_entry("fpline-formats", &["fpline-core"], false),
        pkg_entry("fpline-registry", &["fpline-formats"], false),
        pkg_entry("fpline-claim", &["fpline-core", "fpline-formats", "fpline-registry"], false),
        pkg_entry("fpline-forecast", &["fpline-core", "fpline-registry"], false),
        pkg_entry("fpline-gym-contract", gc_deps, false),
        pkg_entry("fpline-gym-world", &["fpline-gym-contract"], false),
        pkg_entry("fpline-service", &["fpline-gym-world"], true),
    ];
    let mut members = vec![
        pkg_id("fpline-core"),
        pkg_id("fpline-formats"),
        pkg_id("fpline-registry"),
        pkg_id("fpline-claim"),
        pkg_id("fpline-forecast"),
        pkg_id("fpline-gym-contract"),
        pkg_id("fpline-gym-world"),
        pkg_id("fpline-service"),
    ];
    let mut nodes = vec![
        node_entry("fpline-core", &[], &[]),
        node_entry("fpline-formats", &["fpline-core"], &[]),
        node_entry("fpline-registry", &["fpline-formats"], &[]),
        node_entry("fpline-claim", &["fpline-core", "fpline-formats", "fpline-registry"], &[]),
        node_entry("fpline-forecast", &["fpline-core", "fpline-registry"], &[]),
        node_entry("fpline-gym-contract", gc_deps, &[]),
        node_entry("fpline-gym-world", &["fpline-gym-contract"], &[]),
        node_entry("fpline-service", &["fpline-gym-world"], &["m0", "m1"]),
    ];
    if seed_authz {
        packages.push(pkg_entry("fpline-authz", &["fpline-core"], false));
        members.push(pkg_id("fpline-authz"));
        nodes.push(node_entry("fpline-authz", &["fpline-core"], &[]));
    }

    let members_json = members
        .into_iter()
        .map(|id| format!(r#""{id}""#))
        .collect::<Vec<_>>()
        .join(",");

    let meta_path = dir.join(if seed_authz { "meta_seeded_authz.json" } else { "meta_clean.json" });
    fs::write(
        &meta_path,
        format!(
            r#"{{"packages":[{}],"workspace_members":[{members_json}],"resolve":{{"root":"{}","nodes":[{}]}}}}"#,
            packages.join(","),
            pkg_id("fpline-service"),
            nodes.join(",")
        ),
    )
    .expect("write metadata json");
    (profiles, meta_path)
}

#[test]
fn bd_146_xtask_budgets_flags_claims_and_layers_gates() {
    let root = repo_root();
    let xtask = PathBuf::from(env!("CARGO_BIN_EXE_xtask"));

    // 1. check-budgets passes with fpline-gym-contract active & CONTRACT.md verified.
    let out_budgets = Command::new(&xtask)
        .current_dir(&root)
        .args(["check-budgets", "--json"])
        .output()
        .expect("run xtask check-budgets");
    let sb = String::from_utf8_lossy(&out_budgets.stdout);
    let eb = String::from_utf8_lossy(&out_budgets.stderr);
    assert!(
        out_budgets.status.success() && sb.contains("\"verdict\":\"PASS\"") && sb.contains("fpline-gym-contract"),
        "check-budgets failed: status={} stdout={sb} stderr={eb}",
        out_budgets.status
    );

    // 2. check-flags --live passes with zero D-02 flag violations.
    let out_flags = Command::new(&xtask)
        .current_dir(&root)
        .args(["check-flags", "--live", "--json"])
        .output()
        .expect("run xtask check-flags --live");
    let sf = String::from_utf8_lossy(&out_flags.stdout);
    let ef = String::from_utf8_lossy(&out_flags.stderr);
    assert!(
        out_flags.status.success() && sf.contains("\"verdict\":\"PASS\""),
        "check-flags --live failed: status={} stdout={sf} stderr={ef}",
        out_flags.status
    );

    // 3. check-claims passes with fpline-gym-contract Layer K scanned (zero bare floats).
    let out_claims = Command::new(&xtask)
        .current_dir(&root)
        .args(["check-claims", "--json"])
        .output()
        .expect("run xtask check-claims");
    let sc = String::from_utf8_lossy(&out_claims.stdout);
    let ec = String::from_utf8_lossy(&out_claims.stderr);
    assert!(
        out_claims.status.success() && sc.contains("\"verdict\":\"PASS\""),
        "check-claims failed: status={} stdout={sc} stderr={ec}",
        out_claims.status
    );

    // 4. check-layers clean M1 Hydrotest fixture passes; seeded authz edge caught by GATE-CORE-14.
    let tmp = std::env::temp_dir().join(format!("fpline-bd146-layers-{}", std::process::id()));
    fs::create_dir_all(&tmp).expect("create tmp dir");

    let (prof_c, meta_c) = write_hydrotest_layer_fixture(&tmp, &root, false);
    let out_lc = Command::new(&xtask)
        .current_dir(&root)
        .args([
            "check-layers",
            "--profiles",
            prof_c.to_str().unwrap(),
            "--profile",
            "m1-gym",
            "--metadata",
            &format!("m1-gym={}", meta_c.display()),
            "--skip-disk-contracts",
            "--json",
        ])
        .output()
        .expect("run check-layers clean");
    let slc = String::from_utf8_lossy(&out_lc.stdout);
    let elc = String::from_utf8_lossy(&out_lc.stderr);
    assert!(
        out_lc.status.success() && slc.contains("\"verdict\":\"PASS\""),
        "clean M1 Hydrotest layer fixture must pass: stdout={slc} stderr={elc}"
    );

    let (prof_a, meta_a) = write_hydrotest_layer_fixture(&tmp, &root, true);
    let out_la = Command::new(&xtask)
        .current_dir(&root)
        .args([
            "check-layers",
            "--profiles",
            prof_a.to_str().unwrap(),
            "--profile",
            "m1-gym",
            "--metadata",
            &format!("m1-gym={}", meta_a.display()),
            "--skip-disk-contracts",
            "--json",
        ])
        .output()
        .expect("run check-layers seeded authz");
    let sla = String::from_utf8_lossy(&out_la.stdout);
    assert!(
        !out_la.status.success() && sla.contains("check-layers::authz_closure_deny"),
        "seeded fpline-gym-contract -> fpline-authz edge must be caught by GATE-CORE-14: stdout={sla}"
    );

    let _ = fs::remove_dir_all(&tmp);
}
