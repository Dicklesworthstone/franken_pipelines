//! Central BD-966 acceptance. The launcher checks the exit, decodes the log,
//! and compares the reopened ledger heads and published roots after all reads.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

mod cos_rpc_common;
#[path = "forecast_filing/signed.rs"] mod signed;
#[path = "forecast_filing/socket.rs"] mod socket;
#[path = "forecast_filing/t1.rs"] mod t1;

#[test]
fn retained_service_behavior_and_unchanged_scope_gates() -> std::io::Result<()> {
    let daemon = std::path::Path::new(env!("CARGO_BIN_EXE_fplined"));
    let records = socket::run(966, daemon, Some(50), t1::fixture())?;
    let mut required = vec![
        "run.start", "orient", "units.exact", "filing.open", "forecast.recovered",
        "population.once", "population.duplicate", "population.invariance", "gate.review",
        "gate.changed_proof", "filing.replay", "forecast.replay",
    ].into_iter().map(str::to_owned).collect::<Vec<_>>();
    let owners = ["fpline-service", "fpline-units", "fpline-cos", "fpline-forecast",
        "fpline-envelope", "fpline-claim"];
    required.extend(owners.map(|name| format!("bridge.{name}")));
    required.extend(["xtask.budgets".to_owned(), "xtask.layers".to_owned()]);
    for profile in ["m0", "m0-kill-fsql"] {
        required.extend(owners.map(|name| format!("scope.{profile}.{name}")));
    }
    required.extend(["xtask.scope".to_owned(), "bridge.full".to_owned(), "run.end".to_owned()]);
    assert_eq!(records.len(), required.len());
    for (row, step) in records.iter().zip(required) {
        let step = step.replace('-', "_");
        assert_eq!(row.get("bead").unwrap().as_str(), Some("BD-966"));
        assert_eq!(row.get("step").unwrap().as_str(), Some(step.as_str()));
        assert_eq!(row.get("verdict").unwrap().as_str(), Some("PASS"), "{step}");
    }
    Ok(())
}
