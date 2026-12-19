//! Check the codec results against the candidate bytes, then follow the
//! native summary through the measured run to the exact BD-013 receipt.
use super::{Json, LaneReceipt, blake3, is_valid_blake3_digest, json};
use std::{collections::BTreeMap, fs, path::Path};

const GOLDENS: &str = "fixtures/golden/formats";

// BD-013 asserts a byte-identical round trip for each quantity and for
// the protocol log. The migrated dispatch must be the v3 golden.
fn expected_outputs(root: &Path) -> Result<[(&'static str, String); 3], String> {
    let read =
        |name: &str| fs::read(root.join(GOLDENS).join(name)).map_err(|e| format!("{name}: {e}"));
    let mut qty = b"fpline.bd013.fmt_qty_1_v1/1\0".to_vec();
    for name in [
        "bbl",
        "cad",
        "dth",
        "fraction",
        "max",
        "mcf",
        "min",
        "negative",
        "precision2",
        "precision3",
        "usd",
    ] {
        let raw = read(&format!("fmt-qty-1/v1/{name}.bin"))?;
        for bytes in [name.as_bytes(), raw.as_slice()] {
            qty.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            qty.extend_from_slice(bytes);
        }
    }
    Ok([
        ("fmt_qty_1_v1", blake3::prefixed_digest(&qty)),
        (
            "fmt_testlog_1_v1",
            blake3::prefixed_digest(&read("fmt-testlog-1/v1/protocol.ndjson")?),
        ),
        (
            "kit_dispatch_v3",
            blake3::prefixed_digest(&read("kit-dispatch/v3.bin")?),
        ),
    ])
}

// The seven corruptions share a single invocation of the mutation probe.
const STEPS: [(&str, &str); 15] = [
    ("goldens.manifest_and_governance", ""),
    ("mutation.fpln_codec_separate_24h_receipt_false", ""),
    ("crc32c.rfc3720_independent_oracle", "crc32c_vectors"),
    ("qty.fmt_qty_1_v1_goldens_roundtrip", "qty_goldens"),
    ("dispatch.n_and_n_minus_1_and_archived", "kit_dispatch"),
    ("testlog.fmt_testlog_1_v1_protocol", "testlog_v1"),
    ("mutation.crc_bitflip", "mutations"),
    ("mutation.truncated", "mutations"),
    ("mutation.bad_magic", "mutations"),
    ("mutation.unsupported_version", "mutations"),
    ("mutation.oversized_length", "mutations"),
    ("mutation.trailing_bytes_and_duplicate_key", "mutations"),
    ("mutation.canonical_float_nan_and_neg_zero", "mutations"),
    ("fuzz.fpln_codec_seeded_smoke", "fuzz_smoke"),
    ("lane.emit_and_validate_receipt", ""),
];

fn field<'a>(row: &'a Json, key: &str) -> Result<&'a str, String> {
    row.get(key)
        .and_then(Json::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("missing {key}"))
}

fn observed(row: &Json, key: &str, kind: &str, expected: &str) -> bool {
    row.get("observed")
        .and_then(|map| map.get("v"))
        .and_then(|fields| fields.get(key))
        .is_some_and(|value| {
            value.get("t").and_then(Json::as_str) == Some(kind)
                && value.get("v").and_then(Json::as_str) == Some(expected)
        })
}

fn check_run(
    summary: &Json,
    log: &str,
    lane: &LaneReceipt,
    manifest: &str,
    receipt: &str,
) -> Result<(), String> {
    let run = field(summary, "run_id")?;
    if field(summary, "bead")? != "BD-013"
        || field(summary, "lane_id")? != lane.lane_id
        || field(summary, "candidate_rev")? != lane.candidate_rev
        || field(summary, "verdict")? != "PASS"
        || !is_valid_blake3_digest(field(summary, "trace_digest")?)
        || field(summary, "log_digest")? != blake3::prefixed_digest(log.as_bytes())
    {
        return Err("codec summary or log mismatch".into());
    }
    let count = STEPS.len();
    for (key, n) in [
        ("steps_total", count),
        ("steps_pass", count),
        ("steps_fail", 0),
        ("steps_not_run", 0),
    ] {
        if summary.get(key).and_then(Json::as_usize) != Some(n) {
            return Err(format!("codec {key} mismatch"));
        }
    }
    if !log.ends_with('\n') || log.lines().count() != count + 2 {
        return Err("incomplete codec log".into());
    }
    let mut rows = log.lines().enumerate();
    let mut next = |step: &str, decision: &str| {
        let (i, line) = rows.next().ok_or("missing codec step")?;
        let row = json::parse(line)?;
        if row.get("seq").and_then(Json::as_usize) != Some(i)
            || field(&row, "schema")? != "fpline.testlog/1"
            || field(&row, "bead")? != "BD-013"
            || field(&row, "run_id")? != run
            || field(&row, "step")? != step
            || field(&row, "verdict")? != "PASS"
            || field(&row, "decision")? != decision
        {
            return Err(format!("invalid codec step {step}"));
        }
        Ok(row)
    };
    let start = next("run.start", "none")?;
    let machine = match lane.target.as_str() {
        "x86_64-unknown-linux-gnu" => "x86_64-linux",
        "aarch64-apple-darwin" => "aarch64-darwin",
        _ => return Err("unknown codec target".into()),
    };
    if !observed(&start, "determinism_lane", "str", machine)
        || !observed(&start, "build_profile", "str", "m0")
    {
        return Err("codec machine or profile mismatch".into());
    }
    let inputs = start.get("inputs").ok_or("missing codec inputs")?;
    let bin = field(inputs, "bin:fpline_formats_test")?;
    if !is_valid_blake3_digest(bin)
        || field(inputs, "commit")? != blake3::prefixed_digest(lane.candidate_rev.as_bytes())
        || field(inputs, "stack_lock")? != lane.stack_lock_digest
        || field(inputs, "fixtures")? != manifest
    {
        return Err("codec inputs mismatch".into());
    }
    for (step, probe) in STEPS {
        let row = next(
            step,
            if step.starts_with("mutation.") {
                "caught"
            } else {
                "accepted"
            },
        )?;
        if !probe.is_empty() {
            let exec = row.get("exec").ok_or("missing codec probe")?;
            let name = format!("bd013_probe_{probe}");
            let argv = exec
                .get("argv")
                .and_then(Json::as_array)
                .ok_or("missing codec argv")?;
            if field(exec, "bin")? != "fpline_formats_test"
                || field(exec, "bin_digest")? != bin
                || field(exec, "outcome")? != "exit_no_envelope"
                || exec.get("exit").and_then(Json::as_usize) != Some(0)
                || exec.get("signal") != Some(&Json::Null)
                || argv.iter().filter_map(Json::as_str).ne([
                    "fpline_formats_test",
                    "--exact",
                    name.as_str(),
                    "--ignored",
                    "--nocapture",
                ])
                || argv.len() != 5
            {
                return Err(format!("invalid codec probe {probe}"));
            }
        }
        if probe == "fuzz_smoke"
            && (!observed(&row, "cases", "int", "5000") || !observed(&row, "crashes", "int", "0"))
        {
            return Err("codec smoke counts mismatch".into());
        }
        if step == "lane.emit_and_validate_receipt"
            && (!observed(&row, "lane", "str", machine)
                || !observed(&row, "errors", "int", "0")
                || !observed(&row, "verdict", "str", "PASS")
                || field(
                    row.get("inputs").ok_or("missing receipt inputs")?,
                    "lane_receipt",
                )? != receipt)
        {
            return Err("codec receipt mismatch".into());
        }
    }
    let end = next("run.end", "none")?;
    let counts = end.get("observed").ok_or("missing codec counts")?;
    if field(counts, "t")? != "counts"
        || field(counts, "n")? != count.to_string()
        || field(counts, "pass")? != count.to_string()
        || field(counts, "fail")? != "0"
        || field(counts, "not_run")? != "0"
    {
        return Err("codec terminal counts mismatch".into());
    }
    Ok(())
}

pub(super) fn verify(
    root: &Path,
    path: &Path,
    lane: &LaneReceipt,
    raw: &str,
    outputs: &BTreeMap<String, Json>,
) -> Result<String, String> {
    for (key, expected) in expected_outputs(root)? {
        if outputs.get(key).and_then(Json::as_str) != Some(expected.as_str()) {
            return Err(format!("{key} disagrees with golden bytes"));
        }
    }
    // The writer hashes its compact receipt before adding the file's final LF.
    let receipt = raw
        .strip_suffix('\n')
        .ok_or("missing codec receipt newline")?;
    let read = |name: &str| {
        fs::read_to_string(path.with_file_name(name)).map_err(|e| format!("{name}: {e}"))
    };
    let summary = read("testlog-summary.json")?;
    let manifest = fs::read(root.join(GOLDENS).join("manifest.json")).map_err(|e| e.to_string())?;
    check_run(
        &json::parse(&summary)?,
        &read("testlog.ndjson")?,
        lane,
        &blake3::prefixed_digest(&manifest),
        &blake3::prefixed_digest(receipt.as_bytes()),
    )?;
    Ok(blake3::prefixed_digest(summary.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_codec_bytes_match_independent_known_answers() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert_eq!(
            expected_outputs(root).unwrap(),
            [
                (
                    "fmt_qty_1_v1",
                    "blake3:f8476e4f4e7e249a827d5b8737aa7fb7ae951484cd38cc8f3f1bf8c980a769aa"
                        .to_owned()
                ),
                (
                    "fmt_testlog_1_v1",
                    "blake3:899fb57b27f9d4d8000cd1a57062bb75a521413fb1c8a481ac18ca34a9934b2b"
                        .to_owned()
                ),
                (
                    "kit_dispatch_v3",
                    "blake3:26fb6ac812110227565f4490dba67bffa8af0478d6bedcdbe727ccd4db225e27"
                        .to_owned()
                ),
            ]
        );
    }
}
