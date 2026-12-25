//! BD-149. Test-only synthetic approvers and lab issuance. The process
//! driver consumes the separately built gateway and CLI on a Linux worker.
#![forbid(unsafe_code)]
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{Flags, JsonValue};
use fpline_formats::json::{Value as V, encode_sorted, parse};
use fpline_gym_scored::custody::{Entropy, Plan};
use fpline_service::scored::OsEntropy;
use std::{
    env, fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

#[path = "custody/probe.rs"]
pub mod custody_probe;
#[path = "approval/evidence.rs"]
mod evidence;
#[path = "custody/lab.rs"]
mod lab;
#[path = "approval/probe.rs"]
mod probe;

fn scratch() -> PathBuf {
    let base = env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let root = fs::canonicalize(base).unwrap().join(format!(
        "bd149-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    root
}

#[test]
#[ignore = "launched in the scorer UID by the required process driver"]
fn bd149_lab_action() {
    probe::dispatch();
}

const FIXTURE: &[u8] = include_bytes!("../../../fixtures/gym/approval/reviewers.json");

#[test]
fn pinned_synthetic_claims_and_role_catalog_are_reproducible() {
    let f = fpline_gym_scored::approval::Fixture::parse(FIXTURE).unwrap();
    assert_eq!(
        f.role_registry(),
        hash(include_bytes!("../../../registries/roles.toml"))
    );
    assert_eq!(f.cases().count(), 3);
    for case in f.cases() {
        let evidence = format!(
            "BD-149 synthetic term claim {} {} 2027-03",
            case.scope, case.subject
        );
        assert_eq!(case.evidence, hash(evidence.as_bytes()));
    }
}

#[test]
fn standalone_flag_decoder_is_exact_and_false_only() {
    let JsonValue::Object(fields) = Flags::new().to_value().unwrap() else {
        panic!("flags object")
    };
    assert_eq!(fields.len(), 10);
    for (name, value) in &fields {
        assert_eq!(*value, JsonValue::Bool(false));
        let mut absent = fields.clone();
        absent.remove(name);
        assert!(Flags::from_value(JsonValue::Object(absent)).is_err());
        let mut extra = fields.clone();
        extra.insert(format!("{name}_claim"), JsonValue::Bool(false));
        assert!(Flags::from_value(JsonValue::Object(extra)).is_err());
        for invalid in [
            JsonValue::Bool(true),
            JsonValue::Null,
            JsonValue::unsigned(0),
            JsonValue::string("false"),
        ] {
            let mut changed = fields.clone();
            changed.insert(name.clone(), invalid);
            assert!(Flags::from_value(JsonValue::Object(changed)).is_err());
        }
    }
    assert_eq!(
        Flags::from_value(JsonValue::Object(fields)).unwrap(),
        Flags::new()
    );
}
