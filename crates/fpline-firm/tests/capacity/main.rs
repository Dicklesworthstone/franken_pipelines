//! GATE-CAP-02 and its unit cases (BD-140). The production capacity algebra (BD-139) runs every operation;
//! `oracle` replays each accepted one independently, and every refused one must leave the rights byte-identical.
//! Cargo builds this folder as the `capacity` test target.
mod campaign;
mod cases;
mod controls;
mod corridor;
mod driver;
mod guards;
mod model;
mod oracle;
mod random;
mod scenario;

use driver::assert_pass;

#[test]
fn philox_matches_random123_and_every_lab_seed_has_its_own_key() {
    random::check_streams();
}

#[test]
fn named_unit_cases() {
    // Each sample's step starts with its case's label, so a failure names the case.
    for case in cases::UNITS {
        assert_pass(&cases::unit(case));
    }
}

#[test]
fn segment_order_and_rejoin_are_metamorphic() {
    assert_pass(&cases::metamorphic());
}

#[test]
fn time_guards_and_bidding_exceptions_route_through_production() {
    assert_pass(&guards::guards());
}

#[test]
fn every_seeded_mutation_is_caught_by_its_named_control() {
    let rows = controls::mutations();
    assert_pass(&rows);
    let caught: Vec<_> = rows.iter().filter_map(|s| s.fault).collect();
    assert_eq!(
        caught,
        controls::FAULTS.to_vec(),
        "a mutation did not reach its detector"
    );
}

#[test]
fn gate_cap_02_ten_thousand_seeded_sequences() {
    random::check_streams();
    let mut campaign = campaign::Campaign::new();
    for seed in 0..random::COUNT {
        assert_pass(&campaign.sequence(seed));
    }
    assert!(
        campaign.coverage.complete(),
        "incomplete coverage: {}",
        campaign.coverage.summary()
    );
}
