//! Resolve the declared package and feature prerequisites of a live BuildProfile.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

use crate::check_cx::{jobj, jstr};
use crate::check_deps::{BuildProfile, parse_build_profiles_toml};
use crate::check_security::{CARGO_METADATA_OFFLINE_TIMEOUT, ProcessIo, timed_output};
use crate::hash::blake3;
use crate::json::{Json, parse};

pub(crate) struct LockedWorkspaceMetadata {
    packages: BTreeMap<String, Json>,
}

impl LockedWorkspaceMetadata {
    pub(crate) fn package(&self, name: &str) -> Option<&Json> {
        self.packages.get(name)
    }

    pub(crate) fn package_names(&self) -> impl Iterator<Item = &String> {
        self.packages.keys()
    }

    /// Combine inventories only for the repository-wide name and contract
    /// checks. Never use this union as a profile's resolution graph.
    pub(crate) fn include_satellite(&mut self, name: &str, package: Json) -> Result<(), String> {
        if self.packages.contains_key(name) {
            return Err(format!(
                "satellite `{name}` also belongs to the main workspace"
            ));
        }
        self.packages.insert(name.into(), package);
        Ok(())
    }

    fn from_listing(listing: &Json) -> Result<Self, String> {
        let member_ids = listing
            .get("workspace_members")
            .and_then(Json::as_array)
            .ok_or("Cargo metadata missing workspace_members")?;
        let mut unmatched = BTreeSet::new();
        for member in member_ids {
            let id = member.as_str().ok_or("invalid Cargo workspace member ID")?;
            if !unmatched.insert(id) {
                return Err(format!("duplicate Cargo workspace member ID `{id}`"));
            }
        }
        if unmatched.is_empty() {
            return Err("Cargo metadata listed no workspace members".into());
        }

        let mut packages = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for package in listing
            .get("packages")
            .and_then(Json::as_array)
            .ok_or("Cargo metadata missing packages")?
        {
            let id = package
                .get("id")
                .and_then(Json::as_str)
                .ok_or("invalid Cargo package ID")?;
            if !seen.insert(id) {
                return Err(format!("duplicate Cargo package ID `{id}`"));
            }
            if !unmatched.remove(id) {
                continue;
            }
            let name = package
                .get("name")
                .and_then(Json::as_str)
                .ok_or("Cargo workspace member missing package name")?;
            if package.get("features").and_then(Json::as_object).is_none() {
                return Err(format!(
                    "Cargo workspace member `{name}` missing features map"
                ));
            }
            if packages.insert(name.to_owned(), package.clone()).is_some() {
                return Err(format!("ambiguous Cargo workspace package `{name}`"));
            }
        }
        if !unmatched.is_empty() {
            return Err(format!(
                "Cargo workspace members missing package records: {unmatched:?}"
            ));
        }
        Ok(Self { packages })
    }
}

/// Load the workspace inventory independently of any profile's resolution.
/// Active profiles still need their own successful locked graph resolution.
pub(crate) fn load_locked_workspace_metadata(
    root: &Path,
) -> Result<LockedWorkspaceMetadata, String> {
    locked_metadata(root, None)
}

/// A satellite must be a separately locked singleton at its canonical
/// directory. A manifest discovered on disk is insufficient by itself.
pub(crate) fn locked_satellite(root: &Path, name: &str) -> Result<Json, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let dir = root.join("satellites").join(name);
    for file in ["Cargo.toml", "Cargo.lock"] {
        let path = dir.join(file);
        if crate::rust_scan::resolve_contained_path(&root, &path)? != path || !path.is_file() {
            return Err(format!("invalid satellite {file} for `{name}`"));
        }
    }
    let mut metadata = locked_metadata(&dir, Some(&dir))?;
    let package = metadata
        .packages
        .remove(name)
        .ok_or_else(|| format!("satellite workspace lacks package `{name}`"))?;
    let manifest = package
        .get("manifest_path")
        .and_then(Json::as_str)
        .map(Path::new);
    if !metadata.packages.is_empty() || manifest != Some(dir.join("Cargo.toml").as_path()) {
        return Err(format!(
            "expected only `{name}` in its own satellite workspace"
        ));
    }

    // --no-deps can list a package even with a copy of the root lock.
    // Check the local package identity here. Dependency resolution still
    // belongs to the satellite's own locked build.
    use crate::toml_lite::{self, Value};
    let version = package
        .get("version")
        .and_then(Json::as_str)
        .ok_or("satellite package missing version")?;
    let lock = fs::read_to_string(dir.join("Cargo.lock")).map_err(|e| e.to_string())?;
    let parsed = toml_lite::parse(&lock).map_err(|e| format!("{name}/Cargo.lock: {e}"))?;
    let mut local = parsed
        .root
        .get("package")
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_table)
        .filter(|row| {
            row.get("name").and_then(Value::as_str) == Some(name) && !row.contains_key("source")
        });
    if local
        .next()
        .and_then(|row| row.get("version"))
        .and_then(Value::as_str)
        != Some(version)
        || local.next().is_some()
    {
        return Err(format!(
            "expected a unique local `{name}` {version} in satellite Cargo.lock"
        ));
    }
    Ok(package)
}

fn locked_metadata(
    root: &Path,
    expected_root: Option<&Path>,
) -> Result<LockedWorkspaceMetadata, String> {
    let args = [
        "metadata",
        "--format-version",
        "1",
        "--no-deps",
        "--locked",
        "--offline",
    ];
    let context = || format!("cargo {}", args.join(" "));
    let output = timed_output(
        Command::new("cargo")
            .args(args)
            .current_dir(root)
            .env("CARGO_TERM_COLOR", "never"),
        CARGO_METADATA_OFFLINE_TIMEOUT,
        ProcessIo::Capture,
    )
    .map_err(|error| format!("{}: {error}", context()))?;
    if !output.status.success() {
        return Err(format!(
            "{}: {}",
            context(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let stdout =
        std::str::from_utf8(&output.stdout).map_err(|error| format!("{}: {error}", context()))?;
    let listing = parse(stdout).map_err(|error| format!("{}: {error}", context()))?;
    let workspace_root = listing
        .get("workspace_root")
        .and_then(Json::as_str)
        .map(Path::new)
        .filter(|path| path.is_absolute())
        .ok_or("Cargo metadata missing an absolute workspace_root")?;
    if expected_root.is_some_and(|expected| workspace_root != expected) {
        return Err(format!(
            "Cargo resolved a different workspace for {}",
            root.display()
        ));
    }
    if !workspace_root.join("Cargo.lock").is_file() {
        return Err(format!(
            "Cargo workspace {} has no Cargo.lock",
            workspace_root.display()
        ));
    }
    LockedWorkspaceMetadata::from_listing(&listing)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ProfileActivation {
    Active,
    NotActive {
        missing_packages: BTreeSet<String>,
        missing_features: BTreeSet<(String, String)>,
    },
}

pub(crate) fn profile_activation(
    profile: &BuildProfile,
    locked_metadata: &LockedWorkspaceMetadata,
) -> ProfileActivation {
    let packages = profile
        .features
        .keys()
        .chain(profile.process.values().map(|spec| &spec.package))
        .collect::<BTreeSet<_>>();
    let mut missing_packages = BTreeSet::new();
    let mut missing_features = BTreeSet::new();
    for name in packages {
        let Some(package) = locked_metadata.package(name) else {
            // The package entry accounts for all of its unavailable features.
            missing_packages.insert(name.clone());
            continue;
        };
        if let Some(features) = profile.features.get(name) {
            for feature in features {
                if package
                    .get("features")
                    .and_then(|map| map.get(feature))
                    .is_none()
                {
                    missing_features.insert((name.clone(), feature.clone()));
                }
            }
        }
    }
    if missing_packages.is_empty() && missing_features.is_empty() {
        ProfileActivation::Active
    } else {
        ProfileActivation::NotActive {
            missing_packages,
            missing_features,
        }
    }
}

pub(crate) struct InactiveProfileProof {
    pub missing: Json,
    pub digest: String,
    pub reason: String,
}

impl ProfileActivation {
    pub(crate) fn inactive_proof(&self, profile_id: &str) -> Option<InactiveProfileProof> {
        let Self::NotActive {
            missing_packages,
            missing_features,
        } = self
        else {
            return None;
        };
        let missing = jobj(vec![
            (
                "missing_packages",
                Json::Array(missing_packages.iter().map(jstr).collect()),
            ),
            (
                "missing_features",
                Json::Array(
                    missing_features
                        .iter()
                        .map(|(package, feature)| {
                            jobj(vec![("package", jstr(package)), ("feature", jstr(feature))])
                        })
                        .collect(),
                ),
            ),
        ]);
        let digest = format!(
            "blake3:{}",
            blake3::hex_digest(missing.to_canonical_json().as_bytes())
        );
        let mut reasons = Vec::new();
        reasons.extend(
            missing_packages
                .iter()
                .map(|name| format!("missing package `{name}`")),
        );
        reasons.extend(
            missing_features
                .iter()
                .map(|(name, feature)| format!("missing feature `{name}/{feature}`")),
        );
        let mut reason = format!("NOT-ACTIVE {profile_id}: {}", reasons.join(", "));
        // FMT-TESTLOG-1 limits reason length. The complete missing list is in the
        // live report and its digest binds the testlog input to the proof.
        if reason.len() > 512 {
            reason.truncate(reason.floor_char_boundary(509));
            reason.push_str("...");
        }
        Some(InactiveProfileProof {
            missing,
            digest,
            reason,
        })
    }
}

/// Independent locked-inventory proof for the e2e receipt verifier.
pub(crate) fn run(args: &[String]) -> ExitCode {
    let profiles_path = match args {
        [] => Path::new("registries/build_profiles.toml"),
        [flag, path] if flag == "--profiles" => Path::new(path),
        _ => {
            eprintln!("usage: xtask profile-activation [--profiles <file>]");
            return ExitCode::from(2);
        }
    };
    let report = (|| {
        let text = fs::read_to_string(profiles_path)
            .map_err(|error| format!("read {}: {error}", profiles_path.display()))?;
        let manifest = parse_build_profiles_toml(&text)?;
        if manifest.profiles.is_empty() {
            return Err("profile manifest declares no profiles".to_owned());
        }
        let inventory = load_locked_workspace_metadata(Path::new("."))?;
        let profiles = manifest
            .profiles
            .values()
            .map(|profile| {
                let proof = profile_activation(profile, &inventory).inactive_proof(&profile.id);
                let (activation, digest, reason) = match proof {
                    Some(proof) => (proof.missing, jstr(&proof.digest), jstr(&proof.reason)),
                    None => (Json::Null, Json::Null, Json::Null),
                };
                jobj(vec![
                    ("profile_id", jstr(&profile.id)),
                    (
                        "verdict",
                        jstr(if activation == Json::Null {
                            "ACTIVE"
                        } else {
                            "NOT-ACTIVE"
                        }),
                    ),
                    ("activation", activation),
                    ("activation_digest", digest),
                    ("reason", reason),
                ])
            })
            .collect();
        Ok(jobj(vec![
            ("manifest_digest", jstr(&manifest.canonical_digest)),
            ("profiles", Json::Array(profiles)),
        ]))
    })();
    match report {
        Ok(report) => {
            println!("{}", report.to_canonical_json());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("profile-activation: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> BuildProfile {
        let mut manifest = parse_build_profiles_toml(
            r#"
schema = 1
[[profile]]
id = "selected"
binaries = ["app"]
target_triple = "x86_64-unknown-linux-gnu"
milestone = "M0"
fallbacks = []
edge_classes_allowed = ["normal", "build"]
[profile.features]
app = ["release", "release"]
helper = []
[profile.process]
app = { os_user = "test", package = "entry", uses_runtime = false }
"#,
        )
        .unwrap();
        manifest.profiles.remove("selected").unwrap()
    }

    fn inventory() -> Json {
        parse(
            r#"{
            "workspace_members": ["app-id", "helper-id", "entry-id"],
            "packages": [
                {"id":"app-id","name":"app","features":{"release":[]}},
                {"id":"helper-id","name":"helper","features":{}},
                {"id":"entry-id","name":"entry","features":{}},
                {"id":"external-id","name":"external","features":{"release":[]}}
            ]
        }"#,
        )
        .unwrap()
    }

    #[test]
    fn all_declarations_present_is_active_without_a_resolve_graph() {
        let metadata = LockedWorkspaceMetadata::from_listing(&inventory()).unwrap();
        assert_eq!(
            profile_activation(&profile(), &metadata),
            ProfileActivation::Active
        );
    }

    #[test]
    fn absent_or_nonmember_packages_are_named_once() {
        let metadata = LockedWorkspaceMetadata::from_listing(&inventory()).unwrap();
        let mut profile = profile();
        profile
            .features
            .insert("external".into(), vec!["release".into()]);
        profile.process.get_mut("app").unwrap().package = "absent".into();
        assert_eq!(
            profile_activation(&profile, &metadata),
            ProfileActivation::NotActive {
                missing_packages: BTreeSet::from(["absent".into(), "external".into()]),
                missing_features: BTreeSet::new(),
            }
        );
    }

    #[test]
    fn a_missing_feature_on_a_member_is_distinct_from_a_missing_package() {
        let metadata = LockedWorkspaceMetadata::from_listing(&inventory()).unwrap();
        let mut profile = profile();
        profile
            .features
            .get_mut("app")
            .unwrap()
            .extend(["missing".into(), "missing".into()]);
        assert_eq!(
            profile_activation(&profile, &metadata),
            ProfileActivation::NotActive {
                missing_packages: BTreeSet::new(),
                missing_features: BTreeSet::from([("app".into(), "missing".into())]),
            }
        );
    }
}
