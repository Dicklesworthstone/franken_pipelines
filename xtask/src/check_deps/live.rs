//! Live BD-004 evidence. Cargo metadata supplies package records and lock identities.
//! Cargo's unit graph supplies the actual dependencies and features of one binary.

use super::*;
use crate::check_cx::{jobj, jstr};
use crate::check_layers::build_live_cargo_metadata_args;
use crate::profile_activation::{LockedWorkspaceMetadata, load_locked_workspace_metadata, profile_activation};
use crate::check_security::CARGO_METADATA_ONLINE_TIMEOUT;
use std::{fmt, process::Output};

const NOT_RUN: u8 = 3;
// Keep in sync with CARGO_DENY_VERSION in .github/workflows/ci.yml.
const CARGO_DENY_VERSION: &str = "0.20.2";

fn array<'a>(value: &'a JsonValue, key: &str) -> Result<&'a [JsonValue], String> {
    value
        .get(key)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| format!("Cargo output missing {key} array"))
}

fn string<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("Cargo output missing {key} string"))
}

fn has_kind(target: &JsonValue, kind: &str) -> bool {
    target
        .get("kind")
        .and_then(JsonValue::as_array)
        .is_some_and(|kinds| kinds.iter().any(|entry| entry.as_str() == Some(kind)))
}

fn cargo_output(args: &[String], root: &Path) -> Result<Output, String> {
    let timeout = if args.iter().any(|arg| arg == "--offline") {
        CARGO_METADATA_OFFLINE_TIMEOUT
    } else {
        CARGO_METADATA_ONLINE_TIMEOUT
    };
    timed_output(
        Command::new("cargo").args(args).current_dir(root).env("CARGO_TERM_COLOR", "never"),
        timeout,
        ProcessIo::Capture,
    )
    .map_err(|error| format!("cargo {}: {error}", args.join(" ")))
}

fn decode_cargo_json(args: &[String], out: Output) -> Result<JsonValue, String> {
    if !out.status.success() {
        return Err(format!(
            "cargo {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let context = |error: &dyn fmt::Display| format!("cargo {}: {error}", args.join(" "));
    let stdout = std::str::from_utf8(&out.stdout).map_err(|error| context(&error))?;
    parse_json(stdout).map_err(|error| context(&error))
}

fn cargo_json(args: &[String], root: &Path) -> Result<JsonValue, String> {
    decode_cargo_json(args, cargo_output(args, root)?)
}

pub(crate) fn load_target_cfg(root: &Path, target: &str) -> Result<String, String> {
    // Cargo's print-only path asks the same configured compiler for target cfg.
    let args = [
        "rustc", "-Z", "unstable-options", "--locked", "--no-default-features",
        "--target", target, "--print", "cfg",
    ].map(str::to_owned);
    let out = cargo_output(&args, root)?;
    if !out.status.success() {
        return Err(format!("Cargo target cfg for {target}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    String::from_utf8(out.stdout).map_err(|error| format!("Cargo target cfg for {target}: {error}"))
}

fn binary_target<'a>(package: &'a JsonValue, binary: &str) -> Option<&'a JsonValue> {
    array(package, "targets").ok()?.iter().find(|target| {
        has_kind(target, "bin") && target.get("name").and_then(JsonValue::as_str) == Some(binary)
    })
}

enum LiveProfileError {
    RequiredFeatures(String),
    ToolVersionMismatch { observed: String },
    Failed(String),
}

impl From<String> for LiveProfileError {
    fn from(error: String) -> Self {
        Self::Failed(error)
    }
}

fn required_features_refusal(package: &JsonValue, binary: &str, out: &Output) -> Option<String> {
    if out.status.code() != Some(101) {
        return None;
    }
    let name = string(package, "name").ok()?;
    let target = binary_target(package, binary)?;
    let required = target.get("required-features")?.as_array()?;
    if required.is_empty() {
        return None;
    }
    let required = required
        .iter()
        .map(|feature| feature.as_str().map(|feature| format!("`{feature}`")))
        .collect::<Option<Vec<_>>>()?
        .join(", ");
    // Cargo evaluates indirect and dependency features for this isolated bin.
    // Its refusal lists the complete manifest requirement, even if partly enabled.
    let expected =
        format!("error: target `{binary}` in package `{name}` requires the features: {required}");
    let primary_error = std::str::from_utf8(&out.stderr)
        .ok()?
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("error:"))?;
    (primary_error == expected).then(|| {
        format!(
            "binary `{binary}` in package `{name}` has unmet required features (requires {required})"
        )
    })
}

fn binary_args(
    profile: &BuildProfile,
    binary: &str,
    package: &JsonValue,
) -> Result<Vec<String>, String> {
    let name = string(package, "name")?;
    let mut args = [
        "check",
        "-Z",
        "unstable-options",
        "--unit-graph",
        "--locked",
        "--offline",
        "--no-default-features",
        "--package",
        name,
        "--bin",
        binary,
        "--target",
        &profile.target_triple,
    ]
    .map(str::to_owned)
    .to_vec();
    let mut features = BTreeSet::new();
    if let Some(own) = profile.features.get(name) {
        features.extend(own.iter().cloned());
    }
    for dependency in array(package, "dependencies")? {
        if dependency.get("kind").and_then(JsonValue::as_str) == Some("dev") {
            continue;
        }
        let dep = string(dependency, "name")?;
        if let Some(requested) = profile.features.get(dep) {
            let alias = dependency
                .get("rename")
                .and_then(JsonValue::as_str)
                .unwrap_or(dep);
            features.extend(requested.iter().map(|feat| format!("{alias}/{feat}")));
        }
    }
    if !features.is_empty() {
        args.extend([
            "--features".into(),
            features.into_iter().collect::<Vec<_>>().join(","),
        ]);
    }
    Ok(args)
}

struct UnitGraph<'a> {
    features: BTreeMap<&'a str, BTreeSet<&'a str>>,
    edges: BTreeSet<(&'a str, &'a str, bool)>,
}

fn binary_graph<'a>(
    json: &'a JsonValue,
    root: &str,
    binary: &str,
) -> Result<UnitGraph<'a>, String> {
    if json.get("version").and_then(JsonValue::as_usize) != Some(1) {
        return Err("unsupported Cargo unit graph version".into());
    }
    let units = array(json, "units")?;
    let get_unit = |index: usize| {
        units
            .get(index)
            .ok_or_else(|| format!("invalid Cargo unit index {index}"))
    };
    let [entry] = array(json, "roots")? else {
        return Err("Cargo unit graph must have one binary root".into());
    };
    let index = entry.as_usize().ok_or("invalid Cargo unit root index")?;
    let unit = get_unit(index)?;
    let target = unit.get("target").ok_or("Cargo unit missing target")?;
    if string(unit, "pkg_id")? != root
        || !has_kind(target, "bin")
        || string(target, "name")? != binary
    {
        return Err(format!(
            "Cargo unit root does not match binary `{binary}` in `{root}`"
        ));
    }
    collect_units(units, vec![index])
}

fn collect_units(units: &[JsonValue], mut pending: Vec<usize>) -> Result<UnitGraph<'_>, String> {
    let get_unit = |index: usize| {
        units.get(index).ok_or_else(|| format!("invalid Cargo unit index {index}"))
    };
    let mut graph = UnitGraph {
        features: BTreeMap::new(),
        edges: BTreeSet::new(),
    };
    let mut visited = BTreeSet::new();
    while let Some(index) = pending.pop() {
        if !visited.insert(index) {
            continue;
        }
        let unit = get_unit(index)?;
        let package = string(unit, "pkg_id")?;
        let features = graph.features.entry(package).or_default();
        for feature in array(unit, "features")? {
            features.insert(feature.as_str().ok_or("invalid Cargo unit feature")?);
        }
        let build = has_kind(
            unit.get("target").ok_or("Cargo unit missing target")?,
            "custom-build",
        );
        for edge in array(unit, "dependencies")? {
            let next = edge
                .get("index")
                .and_then(JsonValue::as_usize)
                .ok_or("invalid Cargo unit dependency index")?;
            let dependency = string(get_unit(next)?, "pkg_id")?;
            if dependency != package {
                graph.edges.insert((package, dependency, build));
            }
            pending.push(next);
        }
    }
    Ok(graph)
}

/// What a projected edge carries in `dep_kinds`.
#[derive(Clone, Copy)]
enum EdgeTargets {
    /// One entry per kind, with a null target: the units already chose this target's edges.
    /// check-stack-lock and check-flags accept only this form.
    Resolved,
    /// Cargo's own entries for the kinds the units kept. cargo-deny matches each one to the
    /// crate's declared dependency, target included, and panics when none matches (krates 0.21.2).
    Cargo,
}

/// Keep Cargo's real package records, replacing the resolve graph with the units
/// reached from the selected binary. Cargo already evaluated target conditions.
fn project_metadata(
    raw: &JsonValue,
    graph: &UnitGraph<'_>,
    roots: &BTreeSet<&str>,
    include_dev: bool,
    targets: EdgeTargets,
) -> Result<JsonValue, String> {
    let resolve = raw.get("resolve").ok_or("Cargo metadata missing resolve")?;
    let mut entries = raw
        .as_object()
        .ok_or("Cargo metadata is not an object")?
        .clone();
    let packages = array(raw, "packages")?
        .iter()
        .filter(|pkg| {
            pkg.get("id")
                .and_then(JsonValue::as_str)
                .is_some_and(|id| graph.features.contains_key(id))
        })
        .cloned()
        .collect::<Vec<_>>();
    if packages.len() != graph.features.len() {
        return Err("Cargo units include packages absent from profile metadata".into());
    }
    let mut matched = BTreeSet::new();
    let mut nodes = Vec::new();
    for node in array(resolve, "nodes")? {
        let package = string(node, "id")?;
        let Some(features) = graph.features.get(package) else {
            continue;
        };
        let mut deps = Vec::new();
        let mut ids = BTreeSet::new();
        for edge in array(node, "deps")? {
            let dep = string(edge, "pkg")?;
            let mut kinds = BTreeSet::new();
            let mut cargo_kinds = Vec::new();
            for kind in array(edge, "dep_kinds")? {
                let Some((class, build)) = (match kind.get("kind") {
                    Some(JsonValue::Null) => Some((None, false)),
                    Some(JsonValue::Str(value)) if value == "build" => Some((Some("build"), true)),
                    Some(JsonValue::Str(value)) if include_dev && value == "dev" => Some((Some("dev"), false)),
                    _ => None,
                }) else {
                    continue;
                };
                if graph.edges.contains(&(package, dep, build)) {
                    matched.insert((package, dep, build));
                    kinds.insert(class);
                    cargo_kinds.push(kind.clone());
                }
            }
            if kinds.is_empty() {
                continue;
            }
            ids.insert(dep);
            let dep_kinds = match targets {
                EdgeTargets::Cargo => cargo_kinds,
                EdgeTargets::Resolved => kinds
                    .into_iter()
                    .map(|kind| {
                        jobj(vec![
                            ("kind", kind.map_or(JsonValue::Null, jstr)),
                            ("target", JsonValue::Null),
                        ])
                    })
                    .collect(),
            };
            deps.push(jobj(vec![
                ("pkg", jstr(dep)),
                ("name", jstr(string(edge, "name")?)),
                ("dep_kinds", JsonValue::Array(dep_kinds)),
            ]));
        }
        nodes.push(jobj(vec![
            ("id", jstr(package)),
            ("deps", JsonValue::Array(deps)),
            ("dependencies", strings(ids)),
            ("features", strings(features.iter().copied())),
        ]));
    }
    if matched != graph.edges || nodes.len() != graph.features.len() {
        return Err(format!(
            "Cargo unit graph diverged from metadata (unmapped edges: {:?})",
            graph.edges.difference(&matched).collect::<Vec<_>>()
        ));
    }
    let members = array(raw, "workspace_members")?
        .iter()
        .filter_map(JsonValue::as_str)
        .filter(|id| graph.features.contains_key(id));
    entries.insert("workspace_members".into(), strings(members));
    entries.insert("workspace_default_members".into(), strings(roots.iter().copied()));
    let root = if roots.len() == 1 { roots.first().copied() } else { None };
    entries.insert("packages".into(), JsonValue::Array(packages));
    entries.insert(
        "resolve".into(),
        jobj(vec![
            ("root", root.map_or(JsonValue::Null, jstr)),
            ("nodes", JsonValue::Array(nodes)),
        ]),
    );
    Ok(JsonValue::Object(entries))
}

fn locked_metadata_args(profile: &BuildProfile, offline: bool) -> Vec<String> {
    let mut args = build_live_cargo_metadata_args(profile);
    // The units select target and host edges. Keep metadata edges for both during the join.
    if let Some(at) = args.iter().position(|arg| arg == "--filter-platform") {
        args.drain(at..=at + 1);
    }
    args.push("--locked".into());
    if offline { args.push("--offline".into()); }
    args
}

pub(crate) struct IsolatedProfileGraph {
    pub(crate) metadata: String,
    pub(crate) metadata_invocation: String,
    pub(crate) unit_graph_invocation: String,
    pub(crate) unit_graph_argv: Vec<String>,
    pub(crate) unit_graph_digest: String,
    pub(crate) production_units: BTreeSet<ProductionUnit>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ProductionUnit {
    pub(crate) package_id: String,
    pub(crate) source: PathBuf,
    pub(crate) features: Vec<String>,
}

fn production_units(units: &[JsonValue], mut pending: Vec<usize>) -> Result<BTreeSet<ProductionUnit>, String> {
    let mut visited = BTreeSet::new();
    let mut production = BTreeSet::new();
    while let Some(index) = pending.pop() {
        if !visited.insert(index) { continue; }
        let unit = &units[index]; // collect_units has already validated all indices.
        let target = unit.get("target").ok_or("Cargo unit missing target")?;
        if !matches!(string(unit, "mode")?, "check" | "build")
            || !["bin", "lib", "rlib", "dylib", "cdylib", "staticlib"].iter().any(|kind| has_kind(target, kind))
        {
            continue;
        }
        let mut features = array(unit, "features")?.iter().map(|value| {
            value.as_str().map(str::to_owned).ok_or("invalid Cargo unit feature")
        }).collect::<Result<Vec<_>, _>>()?;
        features.sort();
        features.dedup();
        production.insert(ProductionUnit {
            package_id: string(unit, "pkg_id")?.to_owned(),
            source: PathBuf::from(string(target, "src_path")?),
            features,
        });
        pending.extend(array(unit, "dependencies")?.iter().filter_map(|edge| edge.get("index").and_then(JsonValue::as_usize)));
    }
    Ok(production)
}

/// Canonical argv after `cargo` for the package-rooted profile graph.
pub(crate) fn build_isolated_unit_graph_args(profile: &BuildProfile) -> Vec<String> {
    let mut unit_args = [
        "check", "-Z", "unstable-options", "--unit-graph", "--locked",
        "--no-default-features", "--target", &profile.target_triple,
    ].map(str::to_owned).to_vec();
    for name in profile.package_roots() {
        unit_args.extend(["--package".into(), name.to_owned()]);
    }
    if profile.allows_edge_class("dev") { unit_args.push("--all-targets".into()); }
    let metadata_args = build_live_cargo_metadata_args(profile);
    if let Some(features) = metadata_args.windows(2).find(|pair| pair[0] == "--features") {
        unit_args.extend_from_slice(features);
    }
    unit_args
}

/// Resolve only the profile packages, then join the selected Cargo units to package metadata.
pub(crate) fn load_isolated_profile_graph(
    profile: &BuildProfile, workspace: &LockedWorkspaceMetadata, repo_root: &Path,
) -> Result<IsolatedProfileGraph, String> {
    let ids = profile.package_roots().into_iter().map(|name| {
        let package = workspace.package(name).ok_or_else(|| format!("missing workspace package `{name}`"))?;
        string(package, "id")
    }).collect::<Result<BTreeSet<_>, _>>()?;
    if ids.is_empty() {
        return Err(format!("profile `{}` has no package roots", profile.id));
    }
    let include_dev = profile.allows_edge_class("dev");
    let unit_args = build_isolated_unit_graph_args(profile);
    let metadata_args = locked_metadata_args(profile, false);
    let units = cargo_json(&unit_args, repo_root)?;
    if units.get("version").and_then(JsonValue::as_usize) != Some(1) {
        return Err("unsupported Cargo unit graph version".into());
    }
    let unit_list = array(&units, "units")?;
    let mut root_ids = BTreeSet::new();
    let mut roots = Vec::new();
    for root in array(&units, "roots")? {
        let index = root.as_usize().ok_or("invalid Cargo unit root index")?;
        let unit = unit_list.get(index).ok_or("Cargo unit root index out of range")?;
        root_ids.insert(string(unit, "pkg_id")?);
        roots.push(index);
    }
    if root_ids != ids {
        return Err(format!("Cargo unit roots disagree with profile packages for `{}`", profile.id));
    }
    let graph = collect_units(unit_list, roots.clone())?;
    let production_units = production_units(unit_list, roots)?;
    let raw = cargo_json(&metadata_args, repo_root)?;
    let metadata = project_metadata(&raw, &graph, &ids, include_dev, EdgeTargets::Resolved)?
        .to_canonical_json();
    Ok(IsolatedProfileGraph {
        metadata,
        metadata_invocation: format!("cargo {}", metadata_args.join(" ")),
        unit_graph_invocation: format!("cargo {}", unit_args.join(" ")),
        unit_graph_argv: std::iter::once("cargo".to_owned()).chain(unit_args).collect(),
        unit_graph_digest: blake3_digest(units.to_canonical_json().as_bytes()),
        production_units,
    })
}

fn strings<'a>(values: impl IntoIterator<Item = &'a str>) -> JsonValue {
    JsonValue::Array(values.into_iter().map(jstr).collect())
}

struct DenyTool {
    path: PathBuf,
    version: String,
    digest: String,
}

fn deny_tool() -> Result<DenyTool, LiveProfileError> {
    let path = std::env::var_os("PATH")
        .and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join("cargo-deny"))
                .find(|path| {
                    #[cfg(unix)]
                    use std::os::unix::fs::PermissionsExt;
                    fs::metadata(path).is_ok_and(|meta| {
                        #[cfg(unix)]
                        let executable = meta.permissions().mode() & 0o111 != 0;
                        #[cfg(not(unix))]
                        let executable = true;
                        meta.is_file() && executable
                    })
                })
        })
        .ok_or_else(|| "cargo-deny not found on PATH".to_owned())?
        .canonicalize()
        .map_err(|error| format!("resolve cargo-deny: {error}"))?;
    let out = timed_output(
        Command::new(&path).arg("--version"),
        CARGO_METADATA_OFFLINE_TIMEOUT,
        ProcessIo::Capture,
    )
    .map_err(|error| format!("cargo-deny --version: {error}"))?;
    if !out.status.success() {
        return Err(format!("cargo-deny --version: {}", out.status).into());
    }
    let version = String::from_utf8_lossy(&out.stdout);
    let version = version.trim();
    let observed = version.strip_prefix("cargo-deny ").unwrap_or(version);
    if version.strip_prefix("cargo-deny ") != Some(CARGO_DENY_VERSION) {
        return Err(LiveProfileError::ToolVersionMismatch {
            observed: if observed.is_empty() { "<empty>" } else { observed }.to_owned(),
        });
    }
    let digest = blake3_digest(
        &fs::read(&path).map_err(|error| format!("read cargo-deny executable: {error}"))?,
    );
    Ok(DenyTool {
        path,
        version: version.to_owned(),
        digest,
    })
}

fn run_deny(
    tool: &DenyTool,
    cfg: &CliArgs,
    profile: &BuildProfile,
    manifest: &str,
    bytes: &[u8],
) -> Result<std::process::Output, String> {
    let mut command = Command::new(&tool.path);
    command.args([
        "--color",
        "never",
        "--locked",
        "--offline",
        "--metadata-path",
        "/dev/stdin",
        "--manifest-path",
        manifest,
        "--target",
        &profile.target_triple,
    ]);
    command.arg("--config").arg(&cfg.deny_path).arg("check");
    command.args(["bans", "licenses", "sources"]);
    timed_output(
        &mut command,
        CARGO_METADATA_OFFLINE_TIMEOUT,
        ProcessIo::StdinCapture(bytes),
    )
    .map_err(|error| format!("cargo-deny: {error}"))
}

struct LiveProfileCheck<'a> {
    cfg: &'a CliArgs,
    manifest: &'a BuildProfilesManifest,
    policy: &'a DenyPolicy,
    workspace: &'a LockedWorkspaceMetadata,
}

impl LiveProfileCheck<'_> {
    fn check(&self, profile: &BuildProfile) -> Result<(u8, JsonValue), LiveProfileError> {
        let mut binary_units = Vec::new();
        for (bin, spec) in &profile.process {
            let package = self.workspace.package(&spec.package)
                .ok_or_else(|| format!("missing workspace package `{}` for `{bin}`", spec.package))?;
            if binary_target(package, bin).is_none() {
                return Err(format!("missing binary `{bin}` in `{}`", spec.package).into());
            }
            let args = binary_args(profile, bin, package)?;
            let output = cargo_output(&args, Path::new("."))?;
            if let Some(reason) = required_features_refusal(package, bin, &output) {
                return Err(LiveProfileError::RequiredFeatures(reason));
            }
            let units = decode_cargo_json(&args, output)?;
            binary_units.push((bin, package, args, units));
        }

        let metadata_args = locked_metadata_args(profile, true);
        let raw = cargo_json(&metadata_args, Path::new("."))?;
        let (checksums, lock_digest) =
            load_cargo_lock(&Path::new(string(&raw, "workspace_root")?).join("Cargo.lock"))?;
        let extra_layers = load_budget_layers(Path::new("registries/budgets.toml"));
        let deny = deny_tool()?;
        let mut processes = Vec::new();
        let mut code = 0;
        let mut used_features = BTreeSet::new();
        for (bin, package, args, units) in binary_units {
            let root = string(package, "id")?;
            let graph = binary_graph(&units, root, bin)?;
            // cargo-deny reads this projection too, so its edges keep Cargo's targets.
            let projected = project_metadata(
                &raw,
                &graph,
                &BTreeSet::from([root]),
                false,
                EdgeTargets::Cargo,
            )?
            .to_canonical_json();
            let metadata = parse_cargo_metadata_json(&projected, None)?;
            let mut binary_profile = profile.clone();
            binary_profile.binaries.retain(|binary| binary == bin);
            binary_profile.process.retain(|binary, _| binary == bin);
            for (name, features) in &profile.features {
                let package = self.workspace.package(name)
                    .ok_or_else(|| format!("missing workspace package `{name}`"))?;
                let id = string(package, "id")?;
                if let Some(selected) = graph.features.get(id) {
                    for feature in features {
                        if !selected.contains(feature.as_str()) {
                            return Err(format!(
                                "`{bin}` did not activate declared feature `{name}/{feature}`"
                            )
                            .into());
                        }
                        used_features.insert((name, feature));
                    }
                }
            }
            let mut report = evaluate_profile_deps(
                &metadata,
                &EvalOptions {
                    profile: Some(&binary_profile),
                    profiles_manifest: Some(self.manifest),
                    require_m0_pair: false,
                    workspace_union_flag: false,
                    satellite_mode: self.cfg.satellite || profile.is_satellite(),
                    lock_checksums: &checksums,
                    lock_digest: Some(lock_digest.clone()),
                    receipt: None,
                    deny_policy: self.policy,
                    extra_layers: &extra_layers,
                    allow_missing_runtime: false,
                },
            );
            let manifests = metadata
                .workspace_members
                .iter()
                .map(|id| {
                    let package = &metadata.packages[id];
                    (package.name.as_str(), Path::new(&package.manifest_path))
                })
                .collect::<Vec<_>>();
            scan_workspace_raw_manifests(
                Path::new(&metadata.workspace_root),
                &manifests,
                Some(&profile.id),
                &mut report.diagnostics,
            );
            let denied = run_deny(
                &deny,
                self.cfg,
                profile,
                string(package, "manifest_path")?,
                projected.as_bytes(),
            )?;
            let deny_output = format!(
                "{}\n{}",
                String::from_utf8_lossy(&denied.stdout),
                String::from_utf8_lossy(&denied.stderr)
            );
            let deny_ok = denied.status.success()
                && !deny_output.contains("[ERROR]")
                && !deny_output.contains("error[")
                && deny_output.lines().any(|line| {
                    ["bans ok", "licenses ok", "sources ok"]
                        .iter()
                        .all(|status| line.split(',').any(|entry| entry.trim() == *status))
                });
            code = code.max(report.exit_code()).max(u8::from(!deny_ok));
            processes.push(jobj(vec![
                ("binary", jstr(bin)),
                ("invocation", jstr(format!("cargo {}", args.join(" ")))),
                (
                    "unit_graph_digest",
                    jstr(blake3_digest(units.to_canonical_json().as_bytes())),
                ),
                (
                    "metadata_digest",
                    jstr(blake3_digest(projected.as_bytes())),
                ),
                ("check_deps", report.to_json_value()),
                (
                    "cargo_deny",
                    jobj(vec![
                        ("verdict", jstr(if deny_ok { "PASS" } else { "FAIL" })),
                        ("version", jstr(&deny.version)),
                        ("bin_digest", jstr(&deny.digest)),
                        (
                            "exit",
                            denied.status.code().map_or(JsonValue::Null, |value| {
                                JsonValue::Number(value.to_string())
                            }),
                        ),
                        ("output", jstr(deny_output.trim())),
                    ]),
                ),
            ]));
        }
        for (name, features) in &profile.features {
            for feature in features {
                if !used_features.contains(&(name, feature)) {
                    return Err(format!("no binary uses declared feature `{name}/{feature}`").into());
                }
            }
        }
        Ok((
            code,
            jobj(vec![
                ("lock_digest", jstr(&lock_digest)),
                (
                    "metadata_invocation",
                    jstr(format!("cargo {}", metadata_args.join(" "))),
                ),
                ("processes", JsonValue::Array(processes)),
            ]),
        ))
    }
}

pub(super) fn run(
    cfg: &CliArgs,
    manifest: &BuildProfilesManifest,
    policy: &DenyPolicy,
    diagnostics: Vec<CheckDiagnostic>,
) -> ExitCode {
    if cfg.metadata_path.is_some()
        || cfg.fixture_root.is_some()
        || cfg.receipt_path.is_some()
        || cfg.lock_path.is_some()
        || cfg.workspace_union
        || !cfg.raw_manifests.is_empty()
        || cfg.source_root.is_some()
    {
        eprintln!(
            "check-deps: live profiles require live Cargo metadata, the workspace lock, and profile-defined inputs"
        );
        return ExitCode::from(2);
    }
    for diagnostic in &diagnostics {
        eprintln!("check-deps: [{}] {}", diagnostic.code, diagnostic.detail);
    }
    let require_pair = cfg.require_m0_pair
        && ["m0", "m0-kill-fsql"]
            .iter()
            .any(|id| !manifest.profiles.contains_key(*id));
    if !diagnostics.is_empty() || require_pair || manifest.profiles.is_empty() {
        eprintln!("check-deps: invalid policy baseline or missing required profile rows");
        return ExitCode::FAILURE;
    }
    let selected = manifest
        .profiles
        .values()
        .filter(|profile| cfg.profile_id.as_ref().is_none_or(|id| profile.id == *id))
        .collect::<Vec<_>>();
    if selected.is_empty() {
        eprintln!("check-deps: unknown live profile {:?}", cfg.profile_id);
        return ExitCode::from(2);
    }
    let workspace = match load_locked_workspace_metadata(Path::new(".")) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("check-deps: {error}");
            return ExitCode::FAILURE;
        }
    };
    let check = LiveProfileCheck {
        cfg,
        manifest,
        policy,
        workspace: &workspace,
    };
    let mut rows = Vec::new();
    let mut failure = 0;
    let mut blocked = false;
    let mut inactive = false;
    for profile in selected {
        let mut profile = profile.clone();
        if let Some(target) = &cfg.target_override {
            profile.target_triple = target.clone();
        }
        let mut fields = vec![
            ("profile_id", jstr(&profile.id)),
            ("profile_row_digest", jstr(profile.row_digest())),
        ];
        if let Some(proof) = profile_activation(&profile, &workspace).inactive_proof(&profile.id) {
            inactive = true;
            fields.extend([
                ("verdict", jstr("NOT-ACTIVE")),
                ("reason", jstr(&proof.reason)),
                ("reason_code", jstr("profile_not_active")),
                ("activation", proof.missing),
                ("activation_digest", jstr(&proof.digest)),
                ("evidence", JsonValue::Null),
                ("tool_version_refusal", JsonValue::Null),
            ]);
        } else {
            let (code, reason, reason_code, evidence, tool_version_refusal) = match check.check(&profile) {
                Ok((code, evidence)) => {
                    failure = failure.max(code);
                    (code, JsonValue::Null, JsonValue::Null, evidence, JsonValue::Null)
                }
                Err(LiveProfileError::RequiredFeatures(reason)) => {
                    failure = failure.max(1);
                    (1, jstr(&reason), jstr("required_features_unmet"), JsonValue::Null, JsonValue::Null)
                }
                Err(LiveProfileError::ToolVersionMismatch { observed }) => {
                    blocked = true;
                    (
                        NOT_RUN,
                        jstr(format!("cargo-deny version {observed}; required {CARGO_DENY_VERSION}")),
                        jstr("tool_version_mismatch"),
                        JsonValue::Null,
                        jobj(vec![
                            ("code", jstr("tool_version_mismatch")),
                            ("tool", jstr("cargo-deny")),
                            ("expected", jstr(CARGO_DENY_VERSION)),
                            ("observed", jstr(&observed)),
                        ]),
                    )
                }
                Err(LiveProfileError::Failed(error)) => {
                    failure = failure.max(1);
                    (1, jstr(&error), JsonValue::Null, JsonValue::Null, JsonValue::Null)
                }
            };
            fields.extend([
                ("verdict", jstr(verdict(code))),
                ("reason", reason),
                ("reason_code", reason_code),
                ("activation", JsonValue::Null),
                ("activation_digest", JsonValue::Null),
                ("evidence", evidence),
                ("tool_version_refusal", tool_version_refusal),
            ]);
        }
        rows.push(jobj(fields));
    }
    let code = if failure != 0 {
        failure
    } else if blocked {
        NOT_RUN
    } else {
        0
    };
    let receipt = jobj(vec![
        ("check", jstr("check-deps")),
        ("mode", jstr("live_profiles")),
        ("verdict", jstr(if code == 0 && inactive { "NOT-ACTIVE" } else { verdict(code) })),
        ("activation_history", jstr("current_workspace_snapshot_only")),
        ("manifest_digest", jstr(&manifest.canonical_digest)),
        ("profiles", JsonValue::Array(rows)),
    ])
    .to_canonical_json();
    if cfg.json_output {
        println!("{receipt}");
    } else {
        eprintln!("{receipt}");
    }
    ExitCode::from(code)
}

fn verdict(code: u8) -> &'static str {
    match code {
        0 => "PASS",
        NOT_RUN => "NOT-RUN",
        _ => "FAIL",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `a` reaches libc on unix only, and has dev edges to libc and to `t`.
    const RAW: &str = r#"{"workspace_members":["a 0.1.0"],
        "packages":[{"id":"a 0.1.0","name":"a"},{"id":"libc 0.2.0","name":"libc"},{"id":"t 0.1.0","name":"t"}],
        "resolve":{"root":null,"nodes":[
            {"id":"a 0.1.0","dependencies":["libc 0.2.0","t 0.1.0"],"features":[],"deps":[
                {"pkg":"libc 0.2.0","name":"libc","dep_kinds":[{"kind":null,"target":"cfg(unix)"},{"kind":"dev","target":null}]},
                {"pkg":"t 0.1.0","name":"t","dep_kinds":[{"kind":"dev","target":null}]}]},
            {"id":"libc 0.2.0","dependencies":[],"features":[],"deps":[]},
            {"id":"t 0.1.0","dependencies":[],"features":[],"deps":[]}]}}"#;

    fn libc_kinds(targets: EdgeTargets) -> String {
        let raw = parse_json(RAW).unwrap();
        let graph = UnitGraph {
            features: BTreeMap::from([
                ("a 0.1.0", BTreeSet::new()),
                ("libc 0.2.0", BTreeSet::new()),
            ]),
            edges: BTreeSet::from([("a 0.1.0", "libc 0.2.0", false)]),
        };
        let projected =
            project_metadata(&raw, &graph, &BTreeSet::from(["a 0.1.0"]), false, targets).unwrap();
        let nodes = array(projected.get("resolve").unwrap(), "nodes").unwrap();
        let deps = array(&nodes[0], "deps").unwrap();
        assert_eq!(deps.len(), 1, "the dev-only edge to `t` is dropped");
        deps[0].get("dep_kinds").unwrap().to_canonical_json()
    }

    #[test]
    fn cargo_deny_projection_keeps_cargo_targets_and_the_resolved_one_nulls_them() {
        // cargo-deny (krates 0.21.2) panics unless an edge's target matches the declaration's.
        assert_eq!(
            libc_kinds(EdgeTargets::Cargo),
            r#"[{"kind":null,"target":"cfg(unix)"}]"#
        );
        assert_eq!(
            libc_kinds(EdgeTargets::Resolved),
            r#"[{"kind":null,"target":null}]"#
        );
    }
}
