//! Offline archive controls. Fixtures never confer collection permission.
mod source_common;

use fpline_claim::Projected;
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_harvest::{
    AcquisitionAction, ConditionalGet, HarvestCadence, HarvestError, HarvestPlan, HarvestPlanSpec,
    OwnerDecisionScope, SourceRequest,
    archive::*,
    governor::{
        Governor, GovernorConfig, GovernorError, HostClass, HostConfig, PipelineDay,
        TransportOutcome,
    },
};
use fpline_time::{CivilDate, TimeInterval};
use source_common::{Fixture, at, digest, id, visible};
use std::collections::{BTreeMap, BTreeSet};

fn config() -> GovernorConfig {
    GovernorConfig::new(
        vec![HostConfig {
            host: "example.invalid".into(),
            class: HostClass::Ebb,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 16,
        }],
        digest("queue"),
    )
    .unwrap()
}

fn admitted(source: &str) -> (Fixture, HarvestPlan, SourceRequest) {
    let mut f = Fixture::many(&[source]);
    let scope = OwnerDecisionScope::Archive {
        source_key: source.into(),
        operator: id("operator"),
        dataset: id("archive"),
        endpoint: f.endpoint(),
        actions: BTreeSet::from([AcquisitionAction::Fetch]),
    };
    // The synthetic catalogue's terms reference this ruling (source_common::registry); a decision they don't
    // reference is refused before any archive budget is checked.
    f.spec
        .owner_decisions
        .push(f.decision("OWNER-ARCHIVE", scope));
    let request = f.request();
    let spec = HarvestPlanSpec {
        dataset: id("archive"),
        action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(7 * 86400)).unwrap(),
        cadence: HarvestCadence::EverySeconds(10),
        coordinate: "2026-11-30".into(),
        generation: 1,
        client: "fpline-source".into(),
        governor_config: config().fingerprint(),
        conditional_get: ConditionalGet::Disabled,
        requests: vec![request.clone()],
    };
    let plan = visible(HarvestPlan::prepare(
        spec,
        &f.catalog,
        &f.policy(),
        &f.context(),
    ));
    (f, plan, request)
}
fn day(i: i64) -> PipelineDay {
    PipelineDay {
        pipeline: "operator".into(),
        calendar: digest("gas"),
        interval: TimeInterval::new(at(i * 86400), at((i + 1) * 86400)).unwrap(),
    }
}
fn due<'a>(
    plan: &'a HarvestPlan,
    request: &'a SourceRequest,
    day: &'a PipelineDay,
    slot: u64,
    purpose: Purpose,
    until: i64,
) -> DuePage<'a> {
    DuePage {
        plan,
        request,
        day,
        slot,
        attempt: 0,
        purpose,
        expires: Some((at(until), digest("schedule"))),
    }
}

#[test]
fn expiry_first_queue() {
    let (_, g, gr) = admitted("ebb.gtn");
    let (_, v, vr) = admitted("ebb.viking");
    let gov = Governor::new(config(), at(0));
    let d = day(0);
    for (gtn, viking, expected) in [(100, 80, &v), (80, 80, &v), (79, 80, &g)] {
        let pages = [
            due(&g, &gr, &d, 0, Purpose::Backfill, gtn),
            due(&v, &vr, &d, 0, Purpose::Forward, viking),
        ];
        let next = scan_due(&pages, &gov, at(0)).unwrap().next.unwrap();
        assert_eq!(next.request_id(), expected.request_id(0, 0).unwrap());
    }
    let pages = [
        due(&v, &vr, &d, 0, Purpose::Forward, 10),
        due(&g, &gr, &d, 0, Purpose::Backfill, 20),
    ];
    let scan = scan_due(&pages, &gov, at(10)).unwrap();
    assert_eq!(scan.expired.len(), 1);
    assert_eq!(scan.expired[0].expired_at, at(10));
    assert_eq!(scan.next.unwrap().request_id(), g.request_id(0, 0).unwrap());
}

#[test]
fn forward_reserve_held() {
    let (mut f, p, r) = admitted("ebb.gtn");
    let mut gov = Governor::new(config(), at(0));
    for i in 0..7 {
        let d = day(i);
        for n in 0..60 {
            let t = i * 86400 + n * 10;
            let slot = (t / 10) as u64;
            f.set_time(t);
            let b = due(&p, &r, &d, slot, Purpose::Backfill, t + 30);
            let a = due(&p, &r, &d, slot + 1, Purpose::Forward, t + 90);
            let more = [b, a];
            let scan = scan_due(&more, &gov, at(t)).unwrap();
            if n >= 40 {
                assert!(scan.next.is_none());
                assert_eq!(scan.reserved, [p.request_id(slot, 0).unwrap()]);
                let before = gov.checkpoint().unwrap();
                let direct = p
                    .dispatch(
                        &r,
                        slot,
                        0,
                        Some(d.clone()),
                        &mut gov,
                        &f.catalog,
                        &f.policy(),
                        &f.context(),
                    )
                    .unwrap();
                assert!(matches!(
                    direct,
                    Projected::Visible(Err(HarvestError::Governor(
                        GovernorError::PipelineBudgetExceeded { .. }
                    )))
                ));
                assert_eq!(gov.checkpoint().unwrap(), before);
            }
            let pages = [due(
                &p,
                &r,
                &d,
                slot,
                if n < 40 {
                    Purpose::Backfill
                } else {
                    Purpose::Forward
                },
                t + 60,
            )];
            let choice = scan_due(&pages, &gov, at(t)).unwrap().next.unwrap();
            let dispatch =
                visible(choice.dispatch(&mut gov, &f.catalog, &f.policy(), &f.context()));
            assert!(scan_due(&pages, &gov, at(t)).unwrap().next.is_none());
            gov.complete(
                dispatch.governed().reservation(),
                TransportOutcome::Http(200),
                None,
                at(t),
            )
            .unwrap();
            if n == 39 || n == 59 {
                gov = Governor::restore(config(), &gov.checkpoint().unwrap()).unwrap();
            }
        }
        let pages = [due(
            &p,
            &r,
            &d,
            (i * 8640 + 60) as u64,
            Purpose::Forward,
            i * 86400 + 800,
        )];
        assert_eq!(
            scan_due(&pages, &gov, at(i * 86400 + 600))
                .unwrap()
                .reserved
                .len(),
            1
        );
    }
}

#[test]
fn queued_forward_work_rechecks_revocation_before_spending() {
    let (mut f, p, r) = admitted("ebb.gtn");
    let d = day(0);
    let pages = [due(&p, &r, &d, 0, Purpose::Forward, 60)];
    let mut gov = Governor::new(config(), at(0));
    let choice = scan_due(&pages, &gov, at(0)).unwrap().next.unwrap();
    let before = gov.checkpoint().unwrap();
    f.spec.owner_decisions.clear();
    f.spec.epoch += 1;
    assert!(!matches!(
        choice.dispatch(&mut gov, &f.catalog, &f.policy(), &f.context()),
        Ok(Projected::Visible(Ok(_)))
    ));
    assert_eq!(gov.checkpoint().unwrap(), before);
}

fn date(day: &str) -> CivilDate {
    day.parse().unwrap()
}
fn interval(first: &str, last: &str) -> Window {
    Window {
        first: date(first),
        last: date(last),
    }
}
const EARLY: &str = "2015-06-01";
const NEXT: &str = "2015-06-02";
const URI: &str = "2021-02-16";

fn shape(n: usize, cycles: usize) -> ExpectedDay {
    ExpectedDay {
        locations: (0..n).map(|i| format!("pt{i}")).collect(),
        cycles: ["TIM", "EVE", "ID1", "ID2", "ID3"]
            .into_iter()
            .take(cycles)
            .map(str::to_owned)
            .collect(),
    }
}
fn rows(day: &str, s: &ExpectedDay) -> Vec<String> {
    s.locations.iter().flat_map(|loc| s.cycles.iter().map(move |cycle|
        format!(r#"{{"tsp":"006912885","location":"{loc}","gas_day":"{day}","cycle":"{cycle}","posted_at":"{day}T02:00:00Z","design":13,"operating":11,"oac":4,"scheduled":7}}"#))).collect()
}
fn capture(name: &str, window: Window, offset: u32, total: usize, rows: &[String]) -> Capture {
    let body = format!(
        r#"{{"total":{total},"unit":"MMBtu","rows":[{}]}}"#,
        rows.join(",")
    );
    Capture {
        request: digest(&format!("{name}-{offset}")),
        batch: digest(name),
        window,
        offset,
        requested_at: at(0).unix_seconds(),
        observed_at: at(1).unix_seconds(),
        status: 200,
        admitted: true,
        sha256: Digest::from_bytes(sha256_bytes(body.as_bytes())),
        body,
    }
}
fn sample() -> History {
    History {
        scope: interval("2015-05-31", "2026-11-26"),
        expected: BTreeMap::new(),
        at: at(10).unix_seconds(),
        odr: "odr_synthetic".into(),
        valid_from: at(-1).unix_seconds(),
        revoked_at: None,
        captures: vec![],
    }
}
fn served(h: &mut History, day: &str, s: ExpectedDay) -> Vec<String> {
    let data = rows(day, &s);
    h.expected.insert(date(day), s);
    h.captures
        .push(capture(day, interval(day, day), 0, data.len(), &data));
    data
}

#[test]
fn gtn_day_and_cycle_count() {
    let mut h = sample();
    served(&mut h, URI, shape(58, 5));
    served(&mut h, EARLY, shape(56, 4));
    h.captures.push(capture(
        "empty",
        interval("2015-05-31", "2015-05-31"),
        0,
        0,
        &[],
    ));
    let p = replay_history(&h).unwrap();
    assert_eq!(p.first, Some(date(EARLY)));
    assert_eq!(p.facts.len(), 514);
    assert_eq!(
        p.facts.keys().filter(|k| k.gas_day == date(URI)).count(),
        290
    );
    assert_eq!(p.empty_hashes[&date("2015-05-31")], h.captures[2].sha256);
    assert!(
        p.intervals
            .iter()
            .any(|i| i.state == Availability::Unknown && i.window.contains(date(NEXT)))
    );
    let k = p
        .facts
        .values()
        .find(|v| v.request == h.captures[0].request && v.row == 3)
        .unwrap();
    assert_eq!(k.values.scheduled, ScheduledMmbtu(7));
    assert_eq!(k.sha256, h.captures[0].sha256);
}

#[test]
fn range_pagination() {
    let mut h = sample();
    let s = shape(1, 2);
    let data = rows(EARLY, &s);
    h.expected.insert(date(EARLY), s);
    let w = interval(EARLY, EARLY);
    h.captures.push(capture("scan", w, 1, 2, &data[1..]));
    let p = replay_history(&h).unwrap();
    assert_eq!(p.gaps[0].next_offset, 0);
    assert!(p.facts.is_empty());
    assert_eq!(p.last_success_at, None);
    h.captures.push(capture("scan", w, 0, 2, &data[..1]));
    let p = replay_history(&h).unwrap();
    assert_eq!((p.requests, p.facts.len()), (2, 2));
    h.captures.reverse();
    h.captures.push(h.captures[0].clone());
    assert_eq!(p, replay_history(&h).unwrap());
    let mut retry = h.captures[0].clone();
    retry.request = digest("retry");
    retry.observed_at += 1;
    let added = retry.body.len() as u64;
    h.captures.push(retry);
    let more = replay_history(&h).unwrap();
    assert_eq!(more.facts, p.facts);
    assert_eq!(more.intervals, p.intervals);
    assert_eq!(p.last_success_at, Some(at(1).unix_seconds()));
    assert_eq!(more.last_success_at, Some(at(2).unix_seconds()));
    h.captures.reverse();
    assert_eq!(more, replay_history(&h).unwrap());
    h.captures.reverse();
    assert_eq!((more.requests, more.bytes), (3, p.bytes + added));
    h.captures.last_mut().unwrap().sha256 = digest("wrong");
    assert!(replay_history(&h).is_err());
}

#[test]
fn incomplete_or_unmatched_ranges_cannot_advance_the_success_clock() {
    let mut h = sample();
    let mut rows = served(&mut h, EARLY, shape(1, 1));
    rows.extend(served(&mut h, NEXT, shape(1, 1)));
    let mut range = capture("later", interval(EARLY, NEXT), 0, 2, &rows);
    range.observed_at = at(6).unix_seconds();
    h.captures.push(range);
    assert_eq!(
        replay_history(&h).unwrap().last_success_at,
        Some(at(6).unix_seconds())
    );
    for total in [1, 2] {
        let mut bad = capture("later", interval(EARLY, NEXT), 0, total, &rows[..1]);
        bad.observed_at = at(8).unix_seconds();
        h.captures[2] = bad;
        let p = replay_history(&h).unwrap();
        assert_eq!(p.range_mismatches, 1);
        assert_eq!(p.last_success_at, Some(at(1).unix_seconds()));
    }
}

#[test]
fn two_day_union_complete() {
    let mut h = sample();
    h.scope.first = date(EARLY);
    let mut data = served(&mut h, EARLY, shape(2, 2));
    data.extend(served(&mut h, NEXT, shape(2, 2)));
    let w = interval(EARLY, NEXT);
    let full = capture("range", w, 0, 8, &data);
    h.captures.push(full);
    let p = replay_history(&h).unwrap();
    assert_eq!(
        (
            p.range_matches,
            p.measured_days,
            p.minimum_requests,
            p.minimum_backfill_days
        ),
        (1, 2, 2099, 53)
    );
    for truncated in [
        capture("range", w, 0, 7, &data[..7]),
        capture("range", w, 0, 8, &data[..7]),
    ] {
        h.captures[2] = truncated;
        let p = replay_history(&h).unwrap();
        assert_eq!(
            (p.measured_days, p.range_mismatches, p.minimum_requests),
            (1, 1, 4197)
        );
    }
    data[1] = data[1].replace("\"scheduled\":7", "\"scheduled\":6");
    h.captures[2] = capture("range", w, 0, 8, &data);
    assert_eq!(replay_history(&h).unwrap().range_mismatches, 1);
}

#[test]
fn hole_silent_truncation_not_modified_and_grant_withdrawal() {
    let mut h = sample();
    served(&mut h, EARLY, shape(2, 2));
    served(&mut h, URI, shape(1, 1));
    h.expected.insert(date(NEXT), shape(2, 2));
    h.captures.push(capture(
        "short",
        interval(NEXT, NEXT),
        0,
        2,
        &rows(NEXT, &shape(1, 2)),
    ));
    let p = replay_history(&h).unwrap();
    assert_eq!(p.holes, [date(NEXT)]);
    assert_eq!(p.facts.len(), 5);
    h.captures[0].status = 304;
    let p = replay_history(&h).unwrap();
    assert_eq!(p.unsupported, 1);
    assert_eq!(p.first, Some(date(URI)));
    h.revoked_at = Some(at(1).unix_seconds());
    let p = replay_history(&h).unwrap();
    assert_eq!(
        (p.denied_requests, p.denied_admissions, p.facts.len()),
        (0, 3, 0)
    );
    h.revoked_at = Some(at(0).unix_seconds());
    assert_eq!(replay_history(&h).unwrap().denied_requests, 3);
}

#[test]
fn catalogue_age_is_not_absence_or_admission() {
    let old = date("2018-06-01");
    let offer = CatalogueCoverage::Purchasable {
        catalogue: digest("catalogue"),
    };
    assert_eq!(
        catalogue_at(old, interval("2016-01-01", "2026-01-01"), offer.clone()).unwrap(),
        offer
    );
    assert_eq!(
        catalogue_at(old, interval("2023-01-01", "2026-01-01"), offer).unwrap(),
        CatalogueCoverage::Unknown
    );
    assert!(replay_history(&sample()).unwrap().facts.is_empty());
}
