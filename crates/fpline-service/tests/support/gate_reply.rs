//! Check a real `gate.run` reply against the contract the installed CLI publishes
//! (BD-980). The checker also refuses the same reply under an unregistered gate.
use std::io::Write;
use std::process::{Command, Stdio};

use fpline_envelope::{JsonValue, json};

pub fn check(data: &JsonValue) {
    let mut child = Command::new("python3")
        .args(["-B", "tests/e2e/bd_980.py", "--gate-reply"])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let payload = json::encode(data).unwrap();
    child.stdin.take().unwrap().write_all(&payload).unwrap();
    assert!(
        child.wait().unwrap().success(),
        "gate.run output contract: {data:?}"
    );
}
