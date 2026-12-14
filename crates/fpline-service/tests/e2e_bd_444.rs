//! Signed Shadow schedule through the same-candidate client and service.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

mod cos_rpc_common;
#[path = "forecast_filing/signed.rs"] mod signed;
#[path = "forecast_filing/socket.rs"] mod socket;

#[test]
fn a_witness_cannot_be_reused_from_another_period_or_overlap_the_input_cut() {
    use fpline_ledger::ContextId;
    let (_past, prior) = signed::prepare(true);
    let (mut rig, current) = signed::prepare_period(true, false, 2027, 1_798_761_600, 1_830_297_600, true);
    let cutoff = cos_rpc_common::at(signed::ISSUE).unix_seconds();
    let head = rig.node.ledger().head(ContextId::CellFcst);
    for proof in [
        prior.receipt,
        signed::signed_receipt_at(&current.policy, current.commitment, cutoff + 1, cutoff, cutoff + 2),
    ] {
        let refused = signed::attach_receipt(&mut rig, &current, &proof);
        assert_eq!(refused.envelope.refusal().unwrap().code(), 608);
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
    let attached = signed::attach_receipt(&mut rig, &current, &current.receipt);
    assert_eq!(attached.exit, fpline_envelope::ExitCode::Ok, "{}", attached.human);
}

#[test]
fn register_and_replay_the_frozen_filing_schedule() -> std::io::Result<()> {
    let fixture = signed::prepare_period(true, false, 2027, 1_798_761_600, 1_830_297_600, true);
    let records = socket::run(444, std::path::Path::new(env!("CARGO_BIN_EXE_fplined")), None, fixture)?;
    let steps = [
        "run.start", "orient", "witness", "lookahead", "absent_vintage", "changed_authority",
        "wrong_score", "register", "retry", "opening", "missing_receipt", "population", "historical", "run.end",
    ];
    assert_eq!(records.len(), steps.len());
    for (row, step) in records.iter().zip(steps) {
        assert_eq!(row.get("bead").unwrap().as_str(), Some("BD-444"));
        assert_eq!(row.get("step").unwrap().as_str(), Some(step));
        assert_eq!(row.get("verdict").unwrap().as_str(), Some("PASS"), "{step}");
        if !step.starts_with("run.") {
            assert_eq!(row.get("exec").unwrap().get("bin").unwrap().as_str(), Some("fpline"));
        }
        let refusal = match step {
            "lookahead" => "FPLINE-REF-208",
            "absent_vintage" => "FPLINE-REF-221",
            "changed_authority" | "missing_receipt" => "FPLINE-REF-608",
            "wrong_score" => "FPLINE-REF-617",
            _ => continue,
        };
        assert_eq!(row.get("decision").unwrap().as_str(), Some("caught"));
        assert_eq!(row.get("refusal").unwrap().get("code").unwrap().as_str(), Some(refusal));
    }
    Ok(())
}
