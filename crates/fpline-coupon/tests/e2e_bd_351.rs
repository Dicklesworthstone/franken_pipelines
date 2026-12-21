//! Independent GATE-GYM-TV-01 known answers. No evaluator or RegCo dependency.
#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

use fpline_core::hash::hash;
use fpline_formats::json::parse;
use std::path::Path;

const REGISTRATION: &[u8] =
    include_bytes!("../../../fixtures/gym/dated_event/v1/registration.json");
const REGISTRATION_PIN: &str = "2b2db12ce7ea15d6303e30c4a3d02351ec2a64ba78bb7d565d86ac498b3c32be";
const ANSWERS: &[u8] = include_bytes!("../../../fixtures/gym/dated_event/v1/answers.json");
const ANSWERS_PIN: &str = "e527ca2cc96528507922c5bc2ba7132dca2e5431fb2ec93d28b70785edaf6c4b";

#[test]
fn preregistered_decision_cut() -> Result<(), String> {
    assert_eq!(hash(REGISTRATION).to_hex(), REGISTRATION_PIN);
    let spec = parse(REGISTRATION).map_err(|error| format!("registration: {error:?}"))?;
    assert_eq!(
        spec.get("gate").and_then(|v| v.as_str()),
        Some("GATE-GYM-TV-01")
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let on_disk = std::fs::read(root.join("fixtures/gym/dated_event/v1/registration.json"))
        .map_err(|error| error.to_string())?;
    assert_eq!(on_disk, REGISTRATION);
    assert_eq!(hash(ANSWERS).to_hex(), ANSWERS_PIN);
    let reference = parse(ANSWERS).map_err(|error| format!("answer set: {error:?}"))?;
    let expected = format!("blake3:{REGISTRATION_PIN}");
    assert_eq!(
        reference.get("registration").and_then(|v| v.as_str()),
        Some(expected.as_str())
    );
    let answers = std::fs::read(root.join("fixtures/gym/dated_event/v1/answers.json"))
        .map_err(|error| error.to_string())?;
    assert_eq!(answers, ANSWERS);
    Ok(())
}
