//! Recovery of large states admitted through the actual governor API.
//! The requests are synthetic budget inputs and perform no network operation.
use fpline_core::hash::hash;
use fpline_harvest::governor::{
    BudgetRequest, Governor, GovernorConfig, GovernorError, HostClass, HostConfig, MAX_PENDING,
    PipelineDay, TransportOutcome,
};
use fpline_time::{Instant, TimeInterval};

fn at(seconds: i64) -> Instant {
    Instant::from_unix_seconds(seconds)
}

#[test]
fn maximum_pending_long_requests_round_trip_and_complete_after_recovery() {
    let config = GovernorConfig::new(
        vec![HostConfig {
            host: "example.invalid".into(),
            class: HostClass::Ebb,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 16,
        }],
        hash(b"synthetic recovery seed"),
    )
    .unwrap();
    let mut governor = Governor::new(config.clone(), at(0));
    let origin = "https://example.invalid/";
    let endpoint = format!("{origin}{}", "x".repeat(4096 - origin.len()));
    let day = TimeInterval::new(at(0), at(86_400)).unwrap();
    let binding = hash(b"synthetic exact request binding");
    let calendar = hash(b"synthetic admitted gas-day calendar");
    let mut first = None;
    let mut last = None;
    for index in 0..MAX_PENDING {
        let suffix = format!("{index:04}");
        let feed = format!("{}{}", "f".repeat(256 - suffix.len()), suffix);
        let pipeline = format!("{}{}", "p".repeat(256 - suffix.len()), suffix);
        let request = BudgetRequest {
            request_id: hash(&(index as u64).to_le_bytes()),
            binding,
            endpoint: endpoint.clone(),
            feed,
            pipeline_day: Some(PipelineDay {
                pipeline,
                calendar,
                interval: day,
            }),
        };
        // Refill one EBB token between attempts. Each source has its own feed
        // and pipeline day, so all 4096 pending requests are legitimately within
        // the shared host, per-feed and per-pipeline budget limits.
        let reservation = governor.reserve(request, at(index as i64 * 10)).unwrap();
        if first.is_none() {
            first = Some(reservation.clone());
        }
        last = Some(reservation);
    }
    let first = first.unwrap();
    let last = last.unwrap();
    let bytes = governor.checkpoint().unwrap();
    assert!(
        bytes.len() > 16 * 1024 * 1024,
        "fixture must exceed the former codec limit"
    );
    let mut recovered = Governor::restore(config.clone(), &bytes).unwrap();
    assert_eq!(recovered, governor);
    assert_eq!(recovered.pending(first.request_id()), Some(&first));
    assert_eq!(recovered.pending(last.request_id()), Some(&last));

    let completed_at = at(MAX_PENDING as i64 * 10);
    recovered
        .complete(&first, TransportOutcome::Http(200), None, completed_at)
        .unwrap();
    assert!(recovered.completed(first.request_id()));
    assert!(recovered.pending(first.request_id()).is_none());
    assert_eq!(recovered.pending(last.request_id()), Some(&last));
    let after = recovered.checkpoint().unwrap();
    assert_eq!(Governor::restore(config, &after).unwrap(), recovered);
    assert_eq!(
        recovered.complete(&first, TransportOutcome::Http(200), None, completed_at),
        Err(GovernorError::UnknownReservation),
    );
    assert_eq!(recovered.checkpoint().unwrap(), after);
}
