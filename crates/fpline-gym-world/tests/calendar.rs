//! Integer DES time is deliberately independent of protocol scheduling.
use fpline_core::hash::hash;
use fpline_gym_contract::{EpisodeSpec, Tier, TrackCard};
use fpline_gym_world::{
    Error,
    clock::{Clock, Event, discount_gamma},
    task_list,
};
use fpline_registry::Mode;
use std::collections::{BTreeMap, BTreeSet};

fn spec() -> EpisodeSpec {
    EpisodeSpec::decode(include_bytes!(
        "../../../fixtures/gym/episode_spec/v0/discovery_episode.bin"
    ))
    .unwrap()
}

#[test]
fn task_list_includes_tutor_track() {
    let s = spec();
    let card = TrackCard::decode(include_bytes!(
        "../../../fixtures/gym/track_card/v0/trk_tutor_01.bin"
    ))
    .unwrap();
    let registered = [(&card, &s)];
    let tasks = task_list(Mode::Gym, &registered, Some("TRK-TUTOR-01")).unwrap();
    assert_eq!(tasks.len(), 1);
    let row = &tasks[0];
    assert_eq!(row.id, s.task);
    assert_eq!(row.card, card);
    assert_eq!(row.archetype, s.company_archetype);
    assert_eq!(row.budget, s.budgets);
    assert_eq!(row.budget.max_tokens, 250_000);
    let rendered = format!("{row:?}");
    for hidden in [
        s.episode.as_str(),
        &s.campaign,
        s.company_brief.as_str(),
        s.org_spec.as_str(),
    ] {
        assert!(!rendered.contains(hidden));
    }
    assert!(
        task_list(Mode::Gym, &registered, Some("TRK-NONE"))
            .unwrap()
            .is_empty()
    );
    for mode in [Mode::Live, Mode::Shadow] {
        assert_eq!(task_list(mode, &registered, None), Err(Error::OutsideGym));
    }
    assert!(task_list(Mode::Gym, &[(&card, &s), (&card, &s)], None).is_err());
}

#[test]
fn discount_gamma_matches_closed_form() {
    let year = 365 * 86_400;
    let gamma = |n| discount_gamma(700, n, year).unwrap().get();
    assert_eq!(gamma(0), 1.);
    assert!((gamma(year) - 1. / 1.07).abs() <= f64::EPSILON);
    assert!((gamma(3600) * gamma(year - 3600) - gamma(year)).abs() <= 2. * f64::EPSILON);
    assert_eq!(discount_gamma(0, u64::MAX, year).unwrap().get(), 1.);
    assert_eq!(
        discount_gamma(700, 1 << 53, 1 << 53).unwrap().get(),
        gamma(year)
    );
    assert!(discount_gamma(700, (1 << 53) + 1, year).is_err());
    assert!(discount_gamma(700, 1, (1 << 53) + 1).is_err());
    assert!(discount_gamma(700, 0, 0).is_err());
}

#[test]
fn five_central_nominations_span_the_spring_clock_change() {
    let mut s = spec();
    s.horizon.start_gas_day = "2025-03-09".into();
    s.horizon.end_gas_day = Some("2025-03-09".into());
    let clock = Clock::management(&s, vec![]).unwrap();
    // Independent America/Chicago conversions. D-1 is CST, D is CDT.
    for (at, label) in [
        (1741460400, "TIM"),
        (1741478400, "EVE"),
        (1741532400, "ID1"),
        (1741548600, "ID2"),
        (1741564800, "ID3"),
    ] {
        assert!(clock.tick(at).unwrap().decisions[&Tier::O].contains(label));
    }
    assert_eq!(clock.start(), 1741460400);
    assert_eq!(clock.end(), 1741615200);
    assert_eq!(clock.remaining_scheduled(Tier::O, clock.start()), 5);
    assert_eq!(clock.after(i64::MAX).count(), 0);
}

#[test]
fn annual_quarterly_and_month_close_merge_causes_without_duplicate_steps() {
    let mut s = spec();
    s.horizon.end_gas_day = Some("2026-01-01".into());
    s.decision_cadence =
        BTreeMap::from([(Tier::C, 604800), (Tier::R, 7776000), (Tier::L, 31536000)]);
    s.tiers_controlled = s.decision_cadence.keys().copied().collect();
    s.interrupts.clear();
    let clock = Clock::management(&s, vec![]).unwrap();
    assert_eq!(clock.start(), 1735743600);
    assert_eq!(clock.remaining_scheduled(Tier::L, clock.start()), 2);
    assert_eq!(clock.remaining_scheduled(Tier::R, clock.start()), 5);
    let month = &clock.tick(1738422000).unwrap().decisions[&Tier::C];
    assert_eq!(
        month,
        &BTreeSet::from(["month_close".into(), "billing".into(), "cash_out".into()])
    );
    assert!(clock.tick(1743516000).unwrap().decisions[&Tier::R].contains("quarterly"));
    let jan = &clock.tick(1767279600).unwrap().decisions;
    assert!(jan[&Tier::L].contains("annual"));
    assert_eq!(
        jan[&Tier::R],
        BTreeSet::from(["quarterly".into(), "annual".into()])
    );
    assert!(jan[&Tier::C].contains("billing"));
    assert!(clock.tick(1735743600 + 7 * 86400).unwrap().decisions[&Tier::C].contains("weekly"));
}

#[test]
fn stable_draw_tie_order_subscription_and_no_cadence_drift() {
    let mut s = spec();
    s.decision_cadence.insert(Tier::O, 60);
    let event = |id: &str, at, class: &str| Event {
        component: "meter".into(),
        id: id.into(),
        at,
        tier: Tier::O,
        class: class.into(),
        draw: hash(id.as_bytes()),
    };
    let a = event("a", 35, "compressor_trip");
    let b = event("b", 35, "ofo_notice");
    let quiet = event("c", 12, "unsubscribed");
    let clock = Clock::prescribed(&s, 0, 180, vec![b.clone(), quiet.clone(), a.clone()]).unwrap();
    assert_eq!(
        clock,
        Clock::prescribed(&s, 0, 180, vec![a.clone(), b.clone(), quiet]).unwrap()
    );
    assert_eq!(clock.tick(35).unwrap().events, [a.clone(), b]);
    assert_eq!(clock.next_decision(0, &s.tiers_controlled), Some(35));
    assert_eq!(clock.next_decision(35, &s.tiers_controlled), Some(60));
    assert_eq!(clock.remaining_scheduled(Tier::O, 0), 3);
    assert!(Clock::prescribed(&s, 0, 180, vec![a.clone(), Event { at: 80, ..a }]).is_err());
    assert!(Clock::prescribed(&s, 0, 180, vec![event("d", 181, "ofo_notice")]).is_err());
    assert!(Clock::prescribed(&s, i64::MIN, i64::MAX, vec![]).is_err());
}
