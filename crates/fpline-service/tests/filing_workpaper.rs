//! BD-076/092: the real capture, retained-source and daemon boundaries for
//! independently declared synthetic RM26-6 panels. These are regression inputs,
//! not Commission workbooks, independent official captures or gate evidence.
#![cfg(all(feature = "m0", unix))]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "filing_config_common/mod.rs"] mod owner_config;
#[path = "filing_workpaper/rig.rs"] mod rig;
#[path = "filing_workpaper/panel.rs"] mod panel;
#[path = "filing_workpaper/cases.rs"] mod cases;
#[path = "filing_workpaper/policy.rs"] mod policy;

use std::collections::{BTreeMap, BTreeSet};
use fpline_claim::*;
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::ContextId;
use fpline_ratebase::comparison::Workpaper;
use fpline_service::{CallerSurface, FilingDeploymentConfig, ProcessRole, ServiceNode,
    ServiceRoleCap, SessionCredential, ServiceReply, ServiceRequest, clock::RecordClock,
    harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome},
    workpaper_capture::WorkpaperKnownAnswer};
use fpline_time::{TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{Rational, RuntimeId};
use source_common::{Fixture, at, id, world};
use rig::{Rig, Setup};

type Args = BTreeMap<String, JsonValue>;

fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    owner_config::object(fields)
}
fn rational(numerator: i128, denominator: u128) -> String {
    let value = Rational::new(numerator, denominator).unwrap();
    format!("{}/{}", value.numerator(), value.denominator())
}
fn visible<T>(value: Projected<T>) -> T {
    match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic workpaper evidence") }
}
fn oracle_name(review: Workpaper) -> &'static str {
    match review { Workpaper::Nopr => "nopr", Workpaper::Final => "final" }
}
fn ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert!(reply.envelope.refusal().is_none());
}
fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
}
fn hidden(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for key in ["rows", "provenance", "comparison", "numeric", "numeric_comparison", "structural_mismatches",
        "differential_pp", "oracle_pin", "workpaper_pin", "denominators", "percentiles",
        "conforms", "source_sha256", "evidence_refs", "source_evidence", "statistics", "captured_replay"] {
        assert!(!reply.envelope.data().contains_key(key), "hidden workpaper evidence disclosed {key}");
    }
}
fn array(value: &JsonValue) -> &[JsonValue] {
    let JsonValue::Array(values) = value else { panic!("expected array") }; values
}
fn invocation(review: Workpaper, anchor: &str) -> Args {
    BTreeMap::from([
        ("ka_id".into(), JsonValue::string("KA-RB-01")),
        ("oracle".into(), JsonValue::string(oracle_name(review))),
        ("as_of".into(), JsonValue::string(anchor)),
        ("allow_older_cut".into(), JsonValue::Bool(true)),
    ])
}
