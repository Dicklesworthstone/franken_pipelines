//! Independent calendar audit on a Shadow ledger. The synthetic issuer's
//! earlier 2025 filing must never resolve its 2027 target.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

mod cos_rpc_common;
#[path = "forecast_filing/signed.rs"] mod signed;
#[path = "forecast_filing/socket.rs"] mod socket;

use std::collections::BTreeMap;
use cos_rpc_common::at;
use fpline_envelope::{ExitCode, JsonValue};
use fpline_forecast::{sign_ed25519, transparency::LogReceiptProof};
use fpline_ledger::ContextId;
use fpline_service::ServiceRequest;

const START: i64 = 1_798_761_600;
const END: i64 = 1_830_297_600;

#[test]
fn audit_frozen_calendar_against_retained_service() -> std::io::Result<()> {
    let fixture = signed::prepare_period(true, false, 2027, START, END, true);
    // Record the existing pre-period receipt after midnight. This dates the
    // audit of missed routes without backdating or moving the signed window.
    let records = socket::run(964, std::path::Path::new(env!("CARGO_BIN_EXE_fplined")),
        Some(START + 20 - at(0).unix_seconds()), fixture)?;
    let steps = [
        "run.start", "orient", "register", "unverified", "boundary", "uncertainty",
        "disclosures", "roster", "missing", "cut", "timing", "population", "reconcile",
        "wrong_nonce", "altered_bytes", "restatement", "quarterly", "replacement", "nonmatching",
        "verify.pending", "replay", "run.end",
    ];
    assert_eq!(records.len(), steps.len());
    for (row, step) in records.iter().zip(steps) {
        assert_eq!(row.get("step").unwrap().as_str(), Some(step));
        assert_eq!(row.get("bead").unwrap().as_str(), Some("BD-964"));
        assert_eq!(row.get("verdict").unwrap().as_str(), Some("PASS"), "{step}");
        if matches!(step, "orient" | "register" | "unverified" | "missing" | "cut" | "timing"
            | "population" | "verify.pending" | "replay") {
            assert_eq!(row.get("exec").unwrap().get("bin").unwrap().as_str(), Some("fpline"));
        }
        if matches!(step, "wrong_nonce" | "altered_bytes" | "restatement" | "quarterly"
            | "replacement" | "verify.pending") {
            assert_eq!(row.get("decision").unwrap().as_str(), Some("caught"));
        }
    }
    Ok(())
}

#[test]
fn unpinned_witness_cannot_fill_a_miss_and_the_upper_bound_controls() {
    let (mut rig, reg) = signed::prepare_period(true, false, 2027, START, END, false);
    let original = rig.node.ledger().head(ContextId::CellFcst);
    let mut forged = LogReceiptProof::decode(&reg.receipt).unwrap();
    forged.witness_signature = sign_ed25519(&[85; 32], &forged.witness_signing_bytes(&reg.policy)).1;
    let refused = signed::attach_receipt(&mut rig, &reg, &forged.encode().unwrap());
    assert_eq!(refused.envelope.refusal().unwrap().code(), 608);
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), original);
    let proof = signed::signed_receipt_at(&reg.policy, reg.commitment, START - 1, START - 2, START);
    let reply = signed::attach_receipt_at(&mut rig, &reg, &proof, START + 10 - at(0).unix_seconds());
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let cut = reply.envelope.anchor().unwrap();
    let verified = signed::call(&mut rig.node, &rig.credential, "forecast.show", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg.id)), ("as_of".into(), JsonValue::string(cut)),
        ("verify_receipt".into(), JsonValue::Bool(true)),
    ]));
    assert_eq!(verified.exit, ExitCode::Ok, "{}", verified.human);
    let data = verified.envelope.data();
    assert_eq!(data["receipt_latest_unix_secs"], JsonValue::Number(START.to_string()));
    assert_eq!(data["receipt_before_target_start"], JsonValue::Bool(false));
    assert_eq!(data["counted_eligible"], JsonValue::Bool(false));
    assert!(!data.contains_key("earliest_public_disclosure_unix_secs"));
}

// A past period supplies a positive control for disclosure replay only.
#[test]
fn only_source_replay_exposes_first_publication() {
    let (mut rig, reg) = signed::prepare(true);
    let attached = signed::attach_receipt(&mut rig, &reg, &reg.receipt);
    let cut = attached.envelope.anchor().unwrap();
    rig.set_time(30);
    let resolved = rig.node.dispatch(ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "forecast.resolve".into(), idempotency_key: Some(format!(
            "fpline1:{}:fc:C001060:{}:resolve:g0", cos_rpc_common::world(), reg.id)),
        args: BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg.id)), ("from_source".into(), JsonValue::Bool(true)),
            ("as_of".into(), JsonValue::string(cut)), ("expect_anchor".into(), JsonValue::string(cut)),
        ]),
    });
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    for verify in [false, true] {
        let mut args = BTreeMap::from([("registration_id".into(), JsonValue::string(&reg.id))]);
        if verify { args.insert("verify".into(), JsonValue::Bool(true)); }
        let reply = signed::call(&mut rig.node, &rig.credential, "forecast.show", args);
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let data = reply.envelope.data();
        assert_eq!(data["counted_eligible"], JsonValue::Bool(verify));
        assert_eq!(data.get("earliest_public_disclosure_unix_secs").cloned(),
            verify.then(|| JsonValue::Number(at(-15).unix_seconds().to_string())));
    }
}
