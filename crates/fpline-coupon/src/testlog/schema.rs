//! Deterministic JSON Schema (Draft 2020-12) generator for `fpline.testlog/1` (`BD-042`).
//!
//! Programmatically derived from `fpline_formats::testlog::{KEYS, SCHEMA}` and
//! `fpline_formats::qty::MAX_SCALE` so `crates/fpline-coupon/schema/testlog-1.json` stays
//! in exact lockstep with the Rust wire contract.

use fpline_formats::qty::MAX_SCALE;
use fpline_formats::testlog::{KEYS, SCHEMA};

/// Canonical `$id` URI for the published `fpline.testlog/1` JSON Schema.
pub const SCHEMA_ID: &str = "https://franken-pipelines.invalid/schema/fpline.testlog-1.json";

/// Generate the canonical formatted JSON Schema document for `fpline.testlog/1`.
#[must_use]
pub fn testlog_json_schema() -> String {
    let req_keys = KEYS
        .iter()
        .map(|k| format!("\"{k}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let mut s = String::with_capacity(4096);
    s.push_str("{\n");
    s.push_str("  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n");
    s.push_str(&format!("  \"$id\": \"{SCHEMA_ID}\",\n"));
    s.push_str(&format!("  \"title\": \"{SCHEMA} NDJSON record (FMT-TESTLOG-1, BD-042)\",\n"));
    s.push_str("  \"type\": \"object\",\n  \"additionalProperties\": false,\n");
    s.push_str(&format!("  \"required\": [{req_keys}],\n"));
    s.push_str("  \"properties\": {\n");
    s.push_str(&format!("    \"schema\": {{\"const\": \"{SCHEMA}\"}},\n"));
    s.push_str("    \"ts\": {\"type\": \"string\", \"pattern\": \"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\\\\.[0-9]{3}Z$\"},\n");
    s.push_str("    \"run_id\": {\"type\": \"string\", \"pattern\": \"^[A-Za-z0-9._:-]{8,128}$\"},\n");
    s.push_str("    \"seq\": {\"type\": \"integer\", \"minimum\": 0},\n");
    s.push_str("    \"bead\": {\"type\": \"string\", \"pattern\": \"^BD-[0-9]{3,4}$\"},\n");
    s.push_str("    \"gate\": {\"type\": [\"string\", \"null\"]},\n");
    s.push_str("    \"stage\": {\"type\": [\"string\", \"null\"]},\n");
    s.push_str("    \"step\": {\"type\": \"string\", \"pattern\": \"^[a-z0-9_]+(\\\\.[a-z0-9_]+)*$\"},\n");
    s.push_str("    \"seed\": {\"$ref\": \"#/$defs/seed\"},\n");
    s.push_str("    \"inputs\": {\"type\": \"object\", \"additionalProperties\": {\"$ref\": \"#/$defs/anyDigest\"}},\n");
    s.push_str("    \"inputs_digest\": {\"$ref\": \"#/$defs/blake3Digest\"},\n");
    s.push_str("    \"expected\": {\"anyOf\": [{\"type\": \"null\"}, {\"$ref\": \"#/$defs/expectedValue\"}]},\n");
    s.push_str("    \"observed\": {\"anyOf\": [{\"type\": \"null\"}, {\"$ref\": \"#/$defs/typedValue\"}]},\n");
    s.push_str("    \"cmp\": {\"enum\": [\"eq\", \"tol\", \"le\", \"lt\", \"ge\", \"gt\", \"in\", \"set_eq\", \"none\"]},\n");
    s.push_str("    \"tolerance_id\": {\"type\": [\"string\", \"null\"]},\n");
    s.push_str("    \"verdict\": {\"enum\": [\"PASS\", \"FAIL\", \"NOT-RUN\"]},\n");
    s.push_str("    \"decision\": {\"type\": \"string\", \"pattern\": \"^[a-z_]+$\"},\n");
    s.push_str("    \"reason\": {\"type\": [\"string\", \"null\"], \"maxLength\": 512},\n");
    s.push_str("    \"refusal\": {\"anyOf\": [{\"type\": \"null\"}, {\"$ref\": \"#/$defs/refusal\"}]},\n");
    s.push_str("    \"fault\": {\"anyOf\": [{\"type\": \"null\"}, {\"$ref\": \"#/$defs/fault\"}]},\n");
    s.push_str("    \"exec\": {\"anyOf\": [{\"type\": \"null\"}, {\"$ref\": \"#/$defs/exec\"}]},\n");
    s.push_str("    \"vt_ns\": {\"anyOf\": [{\"type\": \"null\"}, {\"$ref\": \"#/$defs/u64Decimal\"}]},\n");
    s.push_str("    \"elapsed_ms\": {\"type\": \"number\", \"minimum\": 0},\n");
    s.push_str("    \"crash_pack\": {\"anyOf\": [{\"type\": \"null\"}, {\"$ref\": \"#/$defs/blake3Digest\"}]}\n");
    s.push_str("  },\n  \"$defs\": {\n");
    s.push_str("    \"u64Decimal\": {\"type\": \"string\", \"pattern\": \"^(0|[1-9][0-9]*)$\"},\n");
    s.push_str("    \"signedDecimal\": {\"type\": \"string\", \"pattern\": \"^(0|-?[1-9][0-9]*)$\"},\n");
    s.push_str("    \"blake3Digest\": {\"type\": \"string\", \"pattern\": \"^blake3:[0-9a-f]{64}$\"},\n");
    s.push_str("    \"anyDigest\": {\"type\": \"string\", \"pattern\": \"^(blake3|sha256):[0-9a-f]{64}$\"},\n");
    s.push_str("    \"refusalCode\": {\"type\": \"string\", \"pattern\": \"^FPLINE-REF-[0-9]{3}$\"},\n");
    s.push_str("    \"refusal\": {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"code\", \"title\"], \"properties\": {\"code\": {\"$ref\": \"#/$defs/refusalCode\"}, \"title\": {\"type\": \"string\", \"minLength\": 1}}},\n");
    s.push_str("    \"fault\": {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"class\", \"library\", \"trial\", \"control\"], \"properties\": {\"class\": {\"type\": \"string\", \"minLength\": 1}, \"library\": {\"$ref\": \"#/$defs/blake3Digest\"}, \"trial\": {\"type\": \"integer\", \"minimum\": 0}, \"control\": {\"type\": \"string\", \"minLength\": 1}}},\n");
    s.push_str("    \"seed\": {\"oneOf\": [");
    s.push_str("{\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"kind\", \"value\"], \"properties\": {\"kind\": {\"const\": \"none\"}, \"value\": {\"type\": \"null\"}}}, ");
    s.push_str("{\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"kind\", \"value\"], \"properties\": {\"kind\": {\"const\": \"lab\"}, \"value\": {\"$ref\": \"#/$defs/u64Decimal\"}}}, ");
    s.push_str("{\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"kind\", \"value\"], \"properties\": {\"kind\": {\"const\": \"generator\"}, \"value\": {\"$ref\": \"#/$defs/u64Decimal\"}, \"range\": {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"lo\", \"hi\"], \"properties\": {\"lo\": {\"$ref\": \"#/$defs/u64Decimal\"}, \"hi\": {\"$ref\": \"#/$defs/u64Decimal\"}}}}}, ");
    s.push_str("{\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"kind\", \"value\"], \"properties\": {\"kind\": {\"const\": \"fixture\"}, \"value\": {\"type\": \"string\", \"minLength\": 1}}}, ");
    s.push_str("{\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"kind\", \"value\"], \"properties\": {\"kind\": {\"const\": \"commitment\"}, \"value\": {\"type\": \"string\", \"pattern\": \"^((blake3|sha256):)?[0-9a-f]{64}$\"}}}");
    s.push_str("]},\n");
    s.push_str("    \"exec\": {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"bin\", \"bin_digest\", \"argv\", \"env\", \"exit\", \"signal\", \"outcome\", \"envelope_digest\", \"envelope_event\", \"anchor_before\", \"anchor_after\", \"certs\"], \"properties\": {\"bin\": {\"type\": \"string\", \"minLength\": 1}, \"bin_digest\": {\"$ref\": \"#/$defs/anyDigest\"}, \"argv\": {\"type\": \"array\", \"items\": {\"type\": \"string\"}}, \"env\": {\"type\": \"object\", \"additionalProperties\": {\"type\": \"string\"}}, \"exit\": {\"type\": [\"integer\", \"null\"], \"minimum\": 0}, \"signal\": {\"type\": [\"integer\", \"null\"], \"minimum\": 1}, \"outcome\": {\"enum\": [\"envelope\", \"exit_no_envelope\", \"signal\", \"transport_loss\", \"indeterminate_write\"]}, \"envelope_digest\": {\"anyOf\": [{\"type\": \"null\"}, {\"$ref\": \"#/$defs/blake3Digest\"}]}, \"envelope_event\": {\"enum\": [\"result\", \"refusal\", null]}, \"anchor_before\": {\"type\": [\"string\", \"null\"]}, \"anchor_after\": {\"type\": [\"string\", \"null\"]}, \"certs\": {\"type\": \"array\", \"items\": {\"type\": \"string\"}}}},\n");
    s.push_str("    \"expectedValue\": {\"allOf\": [{\"$ref\": \"#/$defs/typedValueBase\"}, {\"required\": [\"src\"], \"properties\": {\"src\": {\"type\": \"string\", \"pattern\": \"^(oracle|fixture|gate_row|spec):.+$\"}}}]},\n");
    s.push_str("    \"typedValue\": {\"allOf\": [{\"$ref\": \"#/$defs/typedValueBase\"}, {\"not\": {\"required\": [\"src\"]}}]},\n");
    s.push_str("    \"typedValueBase\": {\"oneOf\": [\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"v\"], \"properties\": {\"t\": {\"const\": \"int\"}, \"v\": {\"$ref\": \"#/$defs/signedDecimal\"}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str(&format!("      {{\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"v\", \"scale\", \"kind\", \"basis\"], \"properties\": {{\"t\": {{\"const\": \"exact\"}}, \"v\": {{\"$ref\": \"#/$defs/signedDecimal\"}}, \"scale\": {{\"type\": \"integer\", \"minimum\": 0, \"maximum\": {MAX_SCALE}}}, \"kind\": {{\"type\": \"string\", \"minLength\": 1}}, \"basis\": {{\"type\": \"string\", \"minLength\": 1}}, \"src\": {{\"type\": \"string\"}}}}}},\n"));
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"v\", \"bits\"], \"properties\": {\"t\": {\"const\": \"f64\"}, \"v\": {\"type\": \"string\", \"minLength\": 1}, \"bits\": {\"type\": \"string\", \"pattern\": \"^[0-9a-f]{16}$\"}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"sign\"], \"properties\": {\"t\": {\"const\": \"inf\"}, \"sign\": {\"enum\": [\"+\", \"-\"]}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"v\"], \"properties\": {\"t\": {\"const\": \"bool\"}, \"v\": {\"type\": \"boolean\"}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"v\"], \"properties\": {\"t\": {\"const\": \"str\"}, \"v\": {\"type\": \"string\", \"maxLength\": 4096}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"v\"], \"properties\": {\"t\": {\"const\": \"digest\"}, \"v\": {\"$ref\": \"#/$defs/anyDigest\"}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"code\", \"title\"], \"properties\": {\"t\": {\"const\": \"refusal\"}, \"code\": {\"$ref\": \"#/$defs/refusalCode\"}, \"title\": {\"type\": \"string\", \"minLength\": 1}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"of\", \"v\"], \"properties\": {\"t\": {\"const\": \"enum\"}, \"of\": {\"type\": \"string\", \"minLength\": 1}, \"v\": {\"type\": \"string\", \"minLength\": 1}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"lo\", \"hi\"], \"properties\": {\"t\": {\"const\": \"interval\"}, \"lo\": {\"$ref\": \"#/$defs/typedValue\"}, \"hi\": {\"$ref\": \"#/$defs/typedValue\"}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"n\", \"pass\", \"fail\", \"not_run\"], \"properties\": {\"t\": {\"const\": \"counts\"}, \"n\": {\"$ref\": \"#/$defs/u64Decimal\"}, \"pass\": {\"$ref\": \"#/$defs/u64Decimal\"}, \"fail\": {\"$ref\": \"#/$defs/u64Decimal\"}, \"not_run\": {\"$ref\": \"#/$defs/u64Decimal\"}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"v\"], \"properties\": {\"t\": {\"const\": \"list\"}, \"v\": {\"type\": \"array\", \"items\": {\"$ref\": \"#/$defs/typedValue\"}}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"v\"], \"properties\": {\"t\": {\"const\": \"map\"}, \"v\": {\"type\": \"object\", \"additionalProperties\": {\"$ref\": \"#/$defs/typedValue\"}}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"reason\"], \"properties\": {\"t\": {\"const\": \"not_run\"}, \"reason\": {\"type\": \"string\", \"minLength\": 1}, \"src\": {\"type\": \"string\"}}},\n");
    s.push_str("      {\"type\": \"object\", \"additionalProperties\": false, \"required\": [\"t\", \"digest\", \"lane\"], \"properties\": {\"t\": {\"const\": \"redacted\"}, \"digest\": {\"$ref\": \"#/$defs/blake3Digest\"}, \"lane\": {\"$ref\": \"#/$defs/blake3Digest\"}, \"src\": {\"type\": \"string\"}}}\n");
    s.push_str("    ]}\n  }\n}\n");
    s
}
