//! Bind a lane to DSR's finalized manifest and its retained run state.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use crate::hash::{blake3, sha256};
use crate::json::{self, Json};

use super::{LaneReceipt, dsr_lanes};

pub(super) struct RunEvidence {
    run_id: String,
    manifest: Json,
    manifest_sha256: String,
    state: Json,
    state_sha256: String,
    recipe_digest: String,
    recipe_sha256: String,
}

fn read_document(path: &Path) -> Result<(Json, String), String> {
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    let read_error =
        |error: std::io::Error| format!("ci_dsr_manifest_read ({}): {error}", path.display());
    let metadata = fs::symlink_metadata(path).map_err(read_error)?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(format!(
            "ci_dsr_manifest_read ({}): expected a regular JSON file of at most 4 MiB",
            path.display()
        ));
    }
    let mut raw = String::new();
    File::open(path)
        .map_err(read_error)?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut raw)
        .map_err(read_error)?;
    if raw.len() as u64 > MAX_BYTES {
        return Err(format!(
            "ci_dsr_manifest_read ({}): JSON file exceeds 4 MiB",
            path.display()
        ));
    }
    let body = json::parse(&raw)
        .map_err(|error| format!("ci_dsr_manifest_parse ({}): {error}", path.display()))?;
    Ok((body, sha256::prefixed_digest(raw.as_bytes())))
}

fn field<'a>(object: &'a Json, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Json::as_str)
}

fn unique_row<'a>(
    object: &'a Json,
    array: &str,
    matches: impl Fn(&Json) -> bool,
) -> Option<&'a Json> {
    let mut rows = object
        .get(array)?
        .as_array()?
        .iter()
        .filter(|row| matches(row));
    let row = rows.next()?;
    rows.next().is_none().then_some(row)
}

fn is_run_uuid(run: &str) -> bool {
    run.len() == 36
        && run.bytes().enumerate().all(|(i, byte)| match i {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'),
        })
}

impl RunEvidence {
    pub(super) fn load(
        root: &Path,
        directory: &Path,
        mode: &str,
        candidate: &str,
    ) -> Result<Self, String> {
        let directory = directory.join("dsr").join(mode);
        let (manifest, manifest_sha256) = read_document(&directory.join("manifest.json"))?;
        let (state, state_sha256) = read_document(&directory.join("state.json"))?;
        let invalid = |detail: &str| format!("ci_dsr_manifest_binding ({mode}): {detail}");
        let recipe = fs::read(root.join(dsr_lanes::config_path(mode)))
            .map_err(|error| invalid(&format!("cannot read reviewed recipe: {error}")))?;
        let recipe_digest = blake3::prefixed_digest(&recipe);
        let recipe_sha256 = sha256::hex_digest(&recipe);
        let run_id = field(&manifest, "run_id")
            .filter(|run| is_run_uuid(run))
            .ok_or_else(|| invalid("manifest requires a DSR run UUID"))?;
        let tool = format!("franken_pipelines-ci-{mode}");
        if field(&manifest, "schema_version") != Some("1.0.0")
            || field(&manifest, "tool") != Some(tool.as_str())
            || field(&state, "tool") != Some(tool.as_str())
            || field(&state, "run_id") != Some(run_id)
        {
            return Err(invalid(
                "manifest and run state must identify the same expected DSR run and recipe",
            ));
        }
        if manifest
            .get("source")
            .and_then(|source| field(source, "git_sha"))
            != Some(candidate)
            || field(&state, "git_sha") != Some(candidate)
        {
            return Err(invalid(
                "manifest and run state must both identify the requested candidate",
            ));
        }
        if state
            .get("context")
            .and_then(|context| field(context, "repo_config_sha256"))
            != Some(recipe_sha256.as_str())
        {
            return Err(invalid(
                "installed recipe SHA-256 differs from the reviewed checkout recipe",
            ));
        }
        let count = |key| {
            manifest
                .get("summary")
                .and_then(|summary| summary.get(key))
                .and_then(Json::as_usize)
        };
        if field(&manifest, "status") != Some("success")
            || field(&state, "status") != Some("completed")
            || count("total") != Some(2)
            || count("success") != Some(2)
            || count("failed") != Some(0)
        {
            return Err(invalid(
                "DSR run must have completed both native targets successfully",
            ));
        }
        Ok(Self {
            run_id: run_id.into(),
            manifest,
            manifest_sha256,
            state,
            state_sha256,
            recipe_digest,
            recipe_sha256,
        })
    }

    pub(super) fn verify_lane(&self, lane: &LaneReceipt, raw: &str) -> Result<Json, String> {
        let invalid = |detail: &str| format!("ci_dsr_manifest_lane ({}): {detail}", lane.lane_id);
        if lane.dsr_config_digest.as_deref() != Some(self.recipe_digest.as_str()) {
            return Err(invalid(
                "receipt recipe differs from the verified run recipe",
            ));
        }
        let (platform, host) = match lane.target.as_str() {
            "x86_64-unknown-linux-gnu" => ("linux/amd64", "ts1"),
            "aarch64-apple-darwin" => ("darwin/arm64", "mmini"),
            _ => return Err(invalid("unsupported native target")),
        };
        let target = self
            .state
            .get("target_statuses")
            .and_then(|targets| targets.get(platform))
            .ok_or_else(|| invalid("run state is missing the target"))?;
        let result = target
            .get("result")
            .ok_or_else(|| invalid("run state is missing the worker result"))?;
        let is_native = |row: &Json| {
            field(row, "host") == Some(host)
                && field(row, "method") == Some("native")
                && field(row, "target_triple") == Some(lane.target.as_str())
        };
        let environment = unique_row(&self.manifest, "build_environments", |row| {
            field(row, "target") == Some(platform)
        });
        if !environment.is_some_and(is_native)
            || field(target, "host") != Some(host)
            || field(target, "status") != Some("completed")
            || !is_native(result)
            || field(result, "platform") != Some(platform)
            || field(result, "status") != Some("success")
            || result.get("exit_code").and_then(Json::as_usize) != Some(0)
        {
            return Err(invalid(
                "manifest and worker result must bind the expected successful native target and host",
            ));
        }

        let filename = format!("{}.json", lane.lane_id);
        let digest = sha256::hex_digest(raw.as_bytes());
        let matches_receipt = |row: &Json| {
            field(row, "sha256") == Some(digest.as_str())
                && row.get("size_bytes").and_then(Json::as_usize) == Some(raw.len())
        };
        let artifact = unique_row(&self.manifest, "artifacts", |row| {
            field(row, "name") == Some(filename.as_str())
        });
        if !artifact.is_some_and(|row| {
            matches_receipt(row)
                && field(row, "target") == Some(platform)
                && field(row, "target_triple") == Some(lane.target.as_str())
        }) {
            return Err(invalid("final manifest lacks the exact lane JSON artifact"));
        }
        let additional = unique_row(result, "additional_artifacts", |row| {
            field(row, "path")
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                == Some(filename.as_str())
        });
        if !additional.is_some_and(|row| {
            matches_receipt(row)
                && unique_row(result, "resume_artifacts", |frozen| {
                    field(frozen, "path") == field(row, "path")
                })
                .is_some_and(matches_receipt)
        }) {
            return Err(invalid(
                "completed worker did not retain the exact lane JSON artifact",
            ));
        }
        Ok(Json::Object(BTreeMap::from([
            ("run_id".into(), Json::Str(self.run_id.clone())),
            (
                "manifest_sha256".into(),
                Json::Str(self.manifest_sha256.clone()),
            ),
            ("state_sha256".into(), Json::Str(self.state_sha256.clone())),
            (
                "repo_config_sha256".into(),
                Json::Str(format!("sha256:{}", self.recipe_sha256)),
            ),
            (
                "lane_receipt_sha256".into(),
                Json::Str(format!("sha256:{digest}")),
            ),
        ])))
    }
}
