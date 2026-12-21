//! Independent GATE-GYM-TV-01 known answers. No evaluator or RegCo dependency.
#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

use fpline_core::hash::hash;
use fpline_formats::json::parse;
use std::path::Path;

const REGISTRATION: &[u8] =
    include_bytes!("../../../fixtures/gym/dated_event/v1/registration.json");
const REGISTRATION_PIN: &str = "2b2db12ce7ea15d6303e30c4a3d02351ec2a64ba78bb7d565d86ac498b3c32be";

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
    Ok(())
}
