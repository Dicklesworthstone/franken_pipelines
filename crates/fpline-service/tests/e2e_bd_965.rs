//! Exercise the shipped CLI and daemon together on an isolated Shadow ledger.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

mod cos_rpc_common;
#[path = "forecast_filing/signed.rs"] mod signed;

#[path = "forecast_filing/socket.rs"] mod socket;

#[test]
fn forecast_protocol_is_separate_from_prospective_membership() -> std::io::Result<()> {
    let records = socket::run(965, std::path::Path::new(env!("CARGO_BIN_EXE_fplined")), None, signed::prepare(true))?;
    let expected = [
        "run.start", "orient.0", "register.counted", "schedule.matrix", "tie.counted",
        "tie.unchanged", "population.pending", "resolve.counted", "show.protocol", "show.verify",
        "gate.unverified", "register.nowcast", "resolve.nowcast", "population.final", "head",
        "orient.1", "retry.counted", "replay.counted", "population.restored", "population.historical",
        "unchanged", "signed.timing", "signed.pending", "signed.resolve", "signed.verify",
        "signed.population", "signed.historical", "run.end",
    ];
    assert_eq!(records.len(), expected.len());
    for (record, step) in records.iter().zip(expected) {
        assert_eq!(record.get("step").unwrap().as_str(), Some(step));
        assert_eq!(record.get("bead").unwrap().as_str(), Some("BD-965"));
        assert_eq!(record.get("verdict").unwrap().as_str(), Some("PASS"), "{step}");
        if !step.starts_with("run.") {
            let execution = record.get("exec").unwrap();
            assert_eq!(execution.get("bin").unwrap().as_str(), Some("fpline"));
        }
        if matches!(step, "show.verify" | "tie.counted" | "gate.unverified") {
            assert_eq!(record.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-608"));
            assert_eq!(record.get("decision").unwrap().as_str(), Some("caught"));
        }
    }
    Ok(())
}
