//! Validate and bind the four live profile checks carried by each CI lane.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::EXPECTED_LANES;
use crate::check_deps::{BuildProfilesManifest, parse_build_profiles_toml};
use crate::hash::{blake3, is_valid_blake3_digest};
use crate::json::{self, Json};
use crate::profile_activation::{load_locked_workspace_metadata, profile_activation};

pub(super) const GATES: [&str; 4] = [
    "check-deps",
    "check-layers",
    "check-scope",
    "check-stack-lock",
];
const ACTIVATION_HISTORY: &str = "current_workspace_snapshot_only";

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Evidence {
    pub(super) profiles_digest: String,
    pub(super) inactive_profiles: BTreeMap<String, Json>,
    gate_digests: BTreeMap<String, Json>,
}

impl Evidence {
    pub(super) fn to_json(&self) -> Json {
        Json::Object(BTreeMap::from([
            (
                "activation_history".into(),
                Json::Str(ACTIVATION_HISTORY.into()),
            ),
            (
                "profiles_digest".into(),
                Json::Str(self.profiles_digest.clone()),
            ),
            (
                "inactive_profiles".into(),
                Json::Object(self.inactive_profiles.clone()),
            ),
            (
                "gate_digests".into(),
                Json::Object(self.gate_digests.clone()),
            ),
        ]))
    }

    pub(super) fn resolved_profiles(&self, declared: &[String]) -> Vec<String> {
        declared
            .iter()
            .filter(|id| !self.inactive_profiles.contains_key(*id))
            .cloned()
            .collect()
    }

    pub(super) fn parse(value: &Json, declared: &[String]) -> Result<Self, String> {
        if value.get("activation_history").and_then(Json::as_str) != Some(ACTIVATION_HISTORY) {
            return Err("missing current-workspace activation evidence scope".into());
        }
        let digest = value
            .get("profiles_digest")
            .and_then(Json::as_str)
            .filter(|d| is_valid_blake3_digest(d))
            .ok_or("invalid profiles manifest digest")?;
        let gate_digests = value
            .get("gate_digests")
            .and_then(Json::as_object)
            .ok_or("missing profile-gate receipt digests")?;
        if gate_digests.len() != GATES.len()
            || GATES.iter().any(|gate| {
                !gate_digests
                    .get(*gate)
                    .and_then(Json::as_str)
                    .is_some_and(is_valid_blake3_digest)
            })
        {
            return Err("expected one digest for each of the four live profile reports".into());
        }
        let inactive_profiles = value
            .get("inactive_profiles")
            .and_then(Json::as_object)
            .ok_or("missing inactive profiles map")?;
        for (id, proof) in inactive_profiles {
            if !declared.contains(id) || !valid_missing_list(proof) {
                return Err(format!("invalid missing requirements for profile {id}"));
            }
        }
        Ok(Self {
            profiles_digest: digest.to_owned(),
            inactive_profiles: inactive_profiles.clone(),
            gate_digests: gate_digests.clone(),
        })
    }
}

fn valid_missing_list(proof: &Json) -> bool {
    let (Some(packages), Some(features)) = (
        proof.get("missing_packages").and_then(Json::as_array),
        proof.get("missing_features").and_then(Json::as_array),
    ) else {
        return false;
    };
    let named = |value: &Json| value.as_str().is_some_and(|text| !text.is_empty());
    (!packages.is_empty() || !features.is_empty())
        && packages.iter().all(named)
        && features.iter().all(|feature| {
            feature.get("package").is_some_and(named) && feature.get("feature").is_some_and(named)
        })
}

fn locked_invocation(row: &Json, field: &str) -> bool {
    row.get(field)
        .and_then(Json::as_str)
        .is_some_and(|invocation| {
            invocation.starts_with("cargo metadata ")
                && invocation.split_whitespace().any(|arg| arg == "--locked")
        })
}

fn digest(row: &Json, field: &str) -> bool {
    row.get(field)
        .and_then(Json::as_str)
        .is_some_and(is_valid_blake3_digest)
}

fn resolved_evidence(gate: &str, row: &Json) -> bool {
    match gate {
        "check-deps" => row.get("evidence").is_some_and(|evidence| {
            locked_invocation(evidence, "metadata_invocation")
                && evidence
                    .get("processes")
                    .and_then(Json::as_array)
                    .is_some_and(|processes| {
                        !processes.is_empty()
                            && processes.iter().all(|process| {
                                digest(process, "metadata_digest")
                                    && digest(process, "unit_graph_digest")
                                    && ["check_deps", "cargo_deny"].into_iter().all(|check| {
                                        process
                                            .get(check)
                                            .and_then(|r| r.get("verdict"))
                                            .and_then(Json::as_str)
                                            == Some("PASS")
                                    })
                            })
                    })
        }),
        "check-layers" => {
            locked_invocation(row, "invocation")
                && row
                    .get("packages_checked")
                    .and_then(Json::as_usize)
                    .is_some_and(|n| n > 0)
        }
        "check-scope" => {
            locked_invocation(row, "invocation")
                && row
                    .get("crates")
                    .and_then(Json::as_array)
                    .is_some_and(|crates| !crates.is_empty())
        }
        "check-stack-lock" => {
            locked_invocation(row, "invocation")
                && row
                    .get("unit_graph_invocation")
                    .and_then(Json::as_str)
                    .is_some_and(|invocation| {
                        invocation.starts_with("cargo check ")
                            && ["--unit-graph", "--locked", "--package"]
                                .into_iter()
                                .all(|flag| invocation.split_whitespace().any(|arg| arg == flag))
                    })
                && [
                    "lock_digest",
                    "inventory_digest",
                    "resolved_graph_digest",
                    "unit_graph_digest",
                ]
                .into_iter()
                .all(|key| digest(row, key))
                && row.get("inventory").and_then(Json::as_object).is_some()
        }
        _ => false,
    }
}

fn read_report(
    gate: &str,
    report: &Json,
    declared: &[String],
    profiles_digest: &str,
) -> Result<BTreeMap<String, Json>, String> {
    let (source_field, source, digest_key, id_key) = match gate {
        "check-deps" => ("mode", "live_profiles", "manifest_digest", "profile_id"),
        "check-stack-lock" => ("evidence_class", "live", "profiles_digest", "profile_id"),
        _ => ("evidence_class", "live", "profiles_digest", "profile"),
    };
    if report.get("check").and_then(Json::as_str) != Some(gate)
        || report.get(source_field).and_then(Json::as_str) != Some(source)
        || report.get(digest_key).and_then(Json::as_str) != Some(profiles_digest)
        || report.get("activation_history").and_then(Json::as_str) != Some(ACTIVATION_HISTORY)
    {
        return Err("expected a live report for this gate and profiles manifest".into());
    }
    if gate == "check-stack-lock"
        && !matches!(
            report
                .get("pins")
                .and_then(|pins| pins.get("verdict"))
                .and_then(Json::as_str),
            Some("PASS" | "WARN")
        )
    {
        return Err("missing successful stack-lock pin checks".into());
    }
    let rows = report
        .get("profiles")
        .and_then(Json::as_array)
        .ok_or("missing profile results")?;
    let mut seen = BTreeSet::new();
    let mut inactive = BTreeMap::new();
    for row in rows {
        let id = row
            .get(id_key)
            .and_then(Json::as_str)
            .ok_or("missing profile ID")?;
        if !declared.iter().any(|declared| declared == id) || !seen.insert(id) {
            return Err(format!("unexpected or duplicate profile {id}"));
        }
        match row.get("verdict").and_then(Json::as_str) {
            Some("NOT-ACTIVE") => {
                let proof = row
                    .get("activation")
                    .filter(|proof| valid_missing_list(proof))
                    .ok_or_else(|| format!("profile {id} has no valid missing requirements"))?;
                let actual = blake3::prefixed_digest(proof.to_canonical_json().as_bytes());
                if row.get("activation_digest").and_then(Json::as_str) != Some(actual.as_str())
                    || row
                        .get("evidence")
                        .is_some_and(|value| *value != Json::Null)
                {
                    return Err(format!("profile {id} has inconsistent NOT-ACTIVE evidence"));
                }
                inactive.insert(id.to_owned(), proof.clone());
            }
            Some(verdict)
                if (verdict == "PASS" || (gate == "check-stack-lock" && verdict == "WARN"))
                    && resolved_evidence(gate, row)
                    && row
                        .get("activation")
                        .is_none_or(|value| *value == Json::Null)
                    && row
                        .get("activation_digest")
                        .is_none_or(|value| *value == Json::Null) => {}
            _ => {
                return Err(format!(
                    "profile {id} has no successful live resolution evidence"
                ));
            }
        }
    }
    let verdict = if inactive.is_empty() {
        "PASS"
    } else {
        "NOT-ACTIVE"
    };
    if seen.len() != declared.len() || report.get("verdict").and_then(Json::as_str) != Some(verdict)
    {
        return Err("profile report has missing rows or an inconsistent verdict".into());
    }
    Ok(inactive)
}

pub(super) fn load(
    lane_path: &Path,
    lane_id: &str,
    declared: &[String],
    profiles_digest: &str,
) -> Result<Evidence, String> {
    if !EXPECTED_LANES.iter().any(|(id, ..)| *id == lane_id) {
        return Err(format!("ci_receipt_lane: unknown lane {lane_id:?}"));
    }
    let dir = lane_path.with_file_name(format!("{lane_id}-profile-gates"));
    let mut agreed = None;
    let mut gate_digests = BTreeMap::new();
    for gate in GATES {
        let path = dir.join(format!("{gate}.json"));
        let raw = fs::read_to_string(&path)
            .map_err(|error| format!("ci_profile_receipt_read ({}): {error}", path.display()))?;
        let report =
            json::parse(&raw).map_err(|error| format!("ci_profile_receipt ({gate}): {error}"))?;
        let inactive = read_report(gate, &report, declared, profiles_digest)
            .map_err(|error| format!("ci_profile_receipt ({gate}): {error}"))?;
        if agreed.as_ref().is_some_and(|prior| prior != &inactive) {
            return Err(format!(
                "ci_profile_receipt ({gate}): activation disagrees across live gates"
            ));
        }
        agreed = Some(inactive);
        gate_digests.insert(
            gate.to_owned(),
            Json::Str(blake3::prefixed_digest(raw.as_bytes())),
        );
    }
    Ok(Evidence {
        profiles_digest: profiles_digest.to_owned(),
        inactive_profiles: agreed.unwrap_or_default(),
        gate_digests,
    })
}

pub(super) fn verify_workspace(
    inactive: &BTreeMap<String, Json>,
    manifest: &BuildProfilesManifest,
    workspace: &Path,
) -> Result<(), String> {
    let locked = load_locked_workspace_metadata(workspace)?;
    let expected: BTreeMap<_, _> = manifest
        .profiles
        .values()
        .filter_map(|profile| {
            profile_activation(profile, &locked)
                .inactive_proof(&profile.id)
                .map(|proof| (profile.id.clone(), proof.missing))
        })
        .collect();
    if *inactive != expected {
        return Err("ci_profile_receipt: missing requirements disagree with locked Cargo workspace metadata".into());
    }
    Ok(())
}

pub(super) fn verify_receipt_activation(
    inactive: &BTreeMap<String, Json>,
    profiles_digest: &str,
    workspace: &Path,
    path: &Path,
) -> Result<(), String> {
    let raw = fs::read_to_string(path)
        .map_err(|error| format!("ci_profiles_read ({}): {error}", path.display()))?;
    let manifest = parse_build_profiles_toml(&raw)?;
    if manifest.canonical_digest != profiles_digest {
        return Err(
            "ci_receipt_profile_drift: receipt profiles differ from the workspace manifest".into(),
        );
    }
    verify_workspace(inactive, &manifest, workspace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_report_binds_inactive_proof_and_requires_active_resolution() {
        let proof = json::parse(r#"{"missing_packages":["fpline-runtime"],"missing_features":[]}"#)
            .unwrap();
        let digest = blake3::prefixed_digest(proof.to_canonical_json().as_bytes());
        let raw = format!(
            r#"{{
            "check":"check-layers","evidence_class":"live","activation_history":"{ACTIVATION_HISTORY}",
            "verdict":"NOT-ACTIVE","profiles_digest":"test-manifest","profiles":[
                {{"profile":"m0","verdict":"NOT-ACTIVE","activation":{proof},"activation_digest":"{digest}"}},
                {{"profile":"m0-kill-fsql","verdict":"PASS","packages_checked":2,
                  "invocation":"cargo metadata --locked"}}
            ]
        }}"#,
            proof = proof.to_canonical_json()
        );
        let declared = ["m0".to_owned(), "m0-kill-fsql".to_owned()];
        let read = |raw: &str| {
            read_report(
                "check-layers",
                &json::parse(raw).unwrap(),
                &declared,
                "test-manifest",
            )
        };
        assert_eq!(read(&raw).unwrap(), BTreeMap::from([("m0".into(), proof)]));

        for (from, to, diagnostic) in [
            (
                "fpline-runtime",
                "fpline-cli",
                "inconsistent NOT-ACTIVE evidence",
            ),
            (
                "cargo metadata --locked",
                "cargo metadata --offline",
                "no successful live resolution evidence",
            ),
            (
                r#""verdict":"PASS""#,
                r#""verdict":"FAIL""#,
                "no successful live resolution evidence",
            ),
            (
                r#""evidence_class":"live""#,
                r#""evidence_class":"fixture""#,
                "expected a live report",
            ),
        ] {
            assert!(
                read(&raw.replace(from, to))
                    .unwrap_err()
                    .contains(diagnostic),
                "{from}"
            );
        }
    }
}
