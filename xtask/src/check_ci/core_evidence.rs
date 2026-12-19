//! The DSR manifest authenticates the standalone lane JSON. Follow its
//! summary pin to the exact log and compare the first KA probe with the
//! independent rerun used for the lane's BitwisePortable digest.
use super::{Json, LaneReceipt, Value, blake3, is_valid_blake3_digest, json, toml_lite};
use std::{fs, path::Path};

const KA_MANIFEST: &str = "fixtures/golden/det/ka-sub-12/manifest.toml";

fn field<'a>(value: &'a Json, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing {key}"))
}

fn require(value: &Json, key: &str, expected: &str) -> Result<(), String> {
    if field(value, key)? != expected {
        return Err(format!("{key} mismatch"));
    }
    Ok(())
}

pub(super) fn load(root: &Path, path: &Path, lane: &LaneReceipt) -> Result<String, String> {
    if !super::EXPECTED_LANES
        .iter()
        .any(|(id, ..)| *id == lane.lane_id)
    {
        return Err("ci_core_evidence: unknown lane".into());
    }
    let dir = path.with_file_name(format!("{}-bd012", lane.lane_id));
    let error = |detail: String| format!("ci_core_evidence ({}): {detail}", dir.display());
    let read = |p: &Path| fs::read_to_string(p).map_err(|e| error(format!("{}: {e}", p.display())));
    let summary = read(&dir.join("summary.json"))?;
    let log = read(&dir.join("testlog.ndjson"))?;
    let manifest = read(&root.join(KA_MANIFEST))?;
    verify(&summary, &log, &manifest, lane).map_err(error)?;
    Ok(blake3::prefixed_digest(summary.as_bytes()))
}

fn verify(raw: &str, log: &str, manifest: &str, lane: &LaneReceipt) -> Result<(), String> {
    let summary = json::parse(raw)?;
    let config = lane
        .dsr_config_digest
        .as_deref()
        .ok_or("missing DSR recipe")?;
    for (key, expected) in [
        ("bead", "BD-012"),
        ("verdict", "PASS"),
        ("log_path", "testlog.ndjson"),
        ("candidate_rev", lane.candidate_rev.as_str()),
        ("lane_id", &lane.lane_id),
        ("dsr_config_digest", config),
    ] {
        require(&summary, key, expected)?;
    }
    require(
        &summary,
        "log_digest",
        &blake3::prefixed_digest(log.as_bytes()),
    )?;
    if !is_valid_blake3_digest(field(&summary, "trace_digest")?) {
        return Err("invalid trace digest".into());
    }
    let receipt = field(&summary, "lane_receipt")?;
    let probe = json::parse(receipt)?;
    let machine = if lane.target == "x86_64-unknown-linux-gnu" {
        "x86_64-linux"
    } else {
        "aarch64-darwin"
    };
    for (key, expected) in [
        ("schema", "fpline.bd012_lane_receipt/1"),
        ("verdict", "PASS"),
        ("lane_machine", machine),
        ("lane_profile", &lane.mode),
        ("lane_id", &lane.lane_id),
        ("target_triple", &lane.target),
        ("toolchain", &lane.toolchain),
    ] {
        require(&probe, key, expected)?;
    }
    let pins = toml_lite::parse(manifest)?;
    let ka = pins
        .root
        .get("expected_output_blake3")
        .and_then(Value::as_str)
        .filter(|s| is_valid_blake3_digest(s))
        .ok_or("invalid KA-SUB-12 manifest")?;
    require(&probe, "ka_sub_12_output_blake3", ka)?;
    let exact = lane.exact_digest.as_deref().ok_or("missing Exact digest")?;
    if lane.bitwise_portable_digest.as_ref() != Some(&super::bitwise_digest(exact, ka)) {
        return Err("BitwisePortable digest disagrees with KA-SUB-12".into());
    }
    verify_log(&summary, log, lane, manifest, ka, receipt)
}

// The producer validates the complete FMT-TESTLOG-1 stream before publishing
// either digest. Check the exact bytes, run boundaries and semantic bindings
// again here without executing any code in the supplied checkout.
fn verify_log(
    summary: &Json,
    log: &str,
    lane: &LaneReceipt,
    manifest: &str,
    ka: &str,
    receipt: &str,
) -> Result<(), String> {
    let n = log
        .lines()
        .count()
        .checked_sub(2)
        .ok_or("missing run boundaries")?;
    if n < 14 || !log.ends_with('\n') {
        return Err("incomplete BD-012 log".into());
    }
    for (key, count) in [
        ("steps_total", n),
        ("steps_pass", n),
        ("steps_fail", 0),
        ("steps_not_run", 0),
    ] {
        if summary.get(key).and_then(Json::as_usize) != Some(count) {
            return Err(format!("{key} mismatch"));
        }
    }
    let run = field(summary, "run_id")?;
    let mut saw_ka = false;
    for (index, line) in log.lines().enumerate() {
        let row = json::parse(line)?;
        require(&row, "schema", "fpline.testlog/1")?;
        require(&row, "run_id", run)?;
        require(&row, "bead", "BD-012")?;
        require(&row, "verdict", "PASS")?;
        if row.get("seq").and_then(Json::as_usize) != Some(index) {
            return Err("log sequence mismatch".into());
        }
        let inputs = row.get("inputs").ok_or("missing log inputs")?;
        let step = field(&row, "step")?;
        if index == 0 {
            require(&row, "step", "run.start")?;
            require(
                inputs,
                "commit",
                &blake3::prefixed_digest(lane.candidate_rev.as_bytes()),
            )?;
            require(inputs, "stack_lock", &lane.stack_lock_digest)?;
        } else if index == n + 1 {
            require(&row, "step", "run.end")?;
            let counts = row.get("observed").ok_or("missing counts")?;
            for (key, count) in [("n", n), ("pass", n), ("fail", 0), ("not_run", 0)] {
                require(counts, key, &count.to_string())?;
            }
        } else if index == n {
            require(&row, "step", "lane.emit_and_validate_receipt")?;
            require(
                inputs,
                "lane_receipt",
                &blake3::prefixed_digest(receipt.as_bytes()),
            )?;
        } else if step == "det.ka_sub_12_golden" && !saw_ka {
            require(
                inputs,
                "ka_sub_12_manifest",
                &blake3::prefixed_digest(manifest.as_bytes()),
            )?;
            let result = row
                .get("observed")
                .and_then(|o| o.get("v"))
                .and_then(|o| o.get("output_blake3"))
                .ok_or("missing observed KA-SUB-12 output")?;
            require(result, "t", "digest")?;
            require(result, "v", ka)?;
            saw_ka = true;
        } else if matches!(
            step,
            "run.start" | "run.end" | "det.ka_sub_12_golden" | "lane.emit_and_validate_receipt"
        ) {
            return Err(format!("unexpected {step}"));
        }
    }
    saw_ka
        .then_some(())
        .ok_or_else(|| "missing KA-SUB-12".into())
}
