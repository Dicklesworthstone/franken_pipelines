#![forbid(unsafe_code)]

//! BD-146 unit, property (`10^4` instances per schema + insertion-order invariance +
//! cross-member `obs_id` non-collision), golden fixture, golden access-pair, and
//! negative tests for `fpline-gym-contract` (`franken.gym.<object>.v0`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fpline_core::hash::hash;
use fpline_forecast::{ElicitedObject, Representation};
use fpline_formats::frame;
use fpline_formats::json::{Value as JsonValue, encode_sorted, parse as parse_json};
use fpline_gym_contract::{
    AccessView, ActionEnvelope, BudgetSpec, CampaignManifest, ContractRecord, DigestHex,
    DiscountRateSpec, EngineSpec, EpisodeSpec, ExactDecimal, ForecastColumnMeta, GInterval,
    GymError, GymFlags, HorizonSpec, IdempotencyKeySpec, KIND_ACTION_ENVELOPE, KIND_OBSERVATION,
    KIND_SCORE_CLAIM, Lane, Observation, ObservationAccessClass, OpaqueEpisodeId, OpaqueObsId,
    PrincipalScope, Purpose, QuadStamp, SCHEMA_ACTION_ENVELOPE_V0, SCHEMA_OBSERVATION_V0,
    SCHEMA_SCORE_CLAIM_V0, ScoreClaim, ScoreRecord, SealReceipt, SealedSeed, SimAlias, StepResult,
    StepState, Tier, TrackCard, TruthWorld, UntrustedTextSlot, authorize_retired_release,
    canonical_hard_false_flag_names, decode_any, lint_actor_json,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-gym-contract sits two levels below repo root")
        .to_path_buf()
}

fn gym_fixtures_dir() -> PathBuf {
    repo_root().join("fixtures/gym")
}

fn b3(label: &str) -> DigestHex {
    DigestHex::from_digest(hash(label.as_bytes()))
}

fn read_golden(rel: &str) -> Vec<u8> {
    fs::read(gym_fixtures_dir().join(rel))
        .unwrap_or_else(|e| panic!("failed reading golden {rel}: {e}"))
}

fn sample_episode_spec(ep_hex: &str) -> EpisodeSpec {
    let mut tiers = BTreeSet::new();
    tiers.insert(Tier::O);
    tiers.insert(Tier::C);
    let mut controllers = BTreeMap::new();
    controllers.insert(Tier::O, "ctrl_timely_v1".into());
    let mut controller_params = BTreeMap::new();
    controller_params.insert("pressure_band".into(), "tight".into());
    let mut cadence = BTreeMap::new();
    cadence.insert(Tier::O, 3600);
    cadence.insert(Tier::C, 86400);
    let mut interrupts = BTreeMap::new();
    interrupts.insert(Tier::O, vec!["ofo_notice".into(), "compressor_trip".into()]);
    let mut verb_scope = BTreeMap::new();
    verb_scope.insert(
        "tf_scheduler".into(),
        vec!["fpline anchor show".into(), "fpline alignment event prepare".into()],
    );
    EpisodeSpec {
        episode: OpaqueEpisodeId::parse(&format!("ep_{ep_hex}")).unwrap(),
        campaign: "cmp_m1_tutor_001".into(),
        task: "gasday_imbalance_control".into(),
        track: "TRK-TUTOR-01".into(),
        company_archetype: b3("archetype:tutor"),
        tiers_controlled: tiers,
        controllers,
        controller_params,
        horizon: HorizonSpec {
            start_gas_day: "2025-01-01".into(),
            end_gas_day: Some("2025-03-31".into()),
            horizon_support_id: "HOR-Q1-90D".into(),
            truncation_rule: "mark_to_terminal_rule_v0".into(),
        },
        engine: EngineSpec {
            rung_id: "RUNG-M1-GAS-01".into(),
            eos_id: "EOS-AGA8-DETAIL-v1".into(),
            dt_secs: 300,
            physics_lane: "steady_quasi_dynamic".into(),
        },
        decision_cadence: cadence,
        interrupts,
        budgets: BudgetSpec {
            max_steps: 120,
            max_wall_secs: 3600,
            max_tokens: 250_000,
            max_tool_calls: 400,
        },
        observation_catalogue: vec!["obs.schedule.timely".into(), "obs.meter.daily".into()],
        verb_scope,
        principals: vec!["tf_scheduler".into(), "mf_ops_lead".into()],
        org_spec: b3("org:tutor"),
        company_brief: b3("cbr:tutor"),
        purchases: vec!["feed.weather.noaa".into()],
        terminal_value_spec: "TV-RAB-MULTIPLE-V0".into(),
        discount_rate: DiscountRateSpec {
            provisional_bps: 800,
            r_lo_bps: 600,
            r_mid_bps: 800,
            r_hi_bps: 1000,
        },
    }
}

fn sample_observation(obs_hex: &str) -> Observation {
    Observation {
        obs_id: OpaqueObsId::parse(&format!("obs_{obs_hex}")).unwrap(),
        record_type: "Claim".into(),
        payload: JsonValue::Object(vec![
            ("point_id".into(), JsonValue::string("PT-100")),
            ("measured_dth".into(), JsonValue::unsigned(98500)),
        ]),
        knowledge_state: "Known".into(),
        evidence_class: "admitted_measurement".into(),
        stamp: QuadStamp {
            effective_unix_secs: 1_738_407_600,
            availability_unix_secs: 1_738_411_200,
            recorded_unix_secs: 1_738_411_260,
            decision_cut_anchor: "anc_0000000000000105".into(),
        },
        valid_until_unix_secs: Some(1_738_494_000),
        access_class: ObservationAccessClass::Actor,
        principal_scope: PrincipalScope::Tf,
        untrusted: Some(UntrustedTextSlot {
            source_ref: "src:ebb-notice-01".into(),
            sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into(),
            lane: "public".into(),
            text: "Operational flow order notice.".into(),
        }),
    }
}

fn sample_action_envelope(idx: u64) -> ActionEnvelope {
    let mut inputs = BTreeMap::new();
    inputs.insert("point".into(), JsonValue::string("PT-100"));
    inputs.insert("step".into(), JsonValue::unsigned(idx));
    ActionEnvelope {
        action_id: format!("act_{idx:016x}"),
        idempotency_key: IdempotencyKeySpec {
            world: SimAlias::parse("sim.wabcdef.0123abcd").unwrap(),
            key: format!("idem_{idx:08x}"),
        },
        verb: "fpline alignment event prepare".into(),
        principal: "tf_scheduler".into(),
        inputs,
        cited_claims: vec!["clm_b".into(), "clm_a".into()],
        effect_digest: b3(&format!("eff:{idx}")),
        consequence_channels: vec!["netedit.planned".into()],
        deviation_acts: vec![],
        rationale: "Data rationale only.".into(),
        flags: GymFlags::new(),
    }
}

// ============================================================================
// Unit tests explicitly named by BD-146
// ============================================================================

#[test]
fn episode_spec_roundtrip() {
    let bytes = read_golden("episode_spec/v0/discovery_episode.bin");
    let rec = EpisodeSpec::decode(&bytes).expect("decode golden EpisodeSpec");
    assert_eq!(rec.encode().unwrap(), bytes);
    assert_eq!(rec.track, "TRK-TUTOR-01");
}

#[test]
fn track_card_roundtrip() {
    let bytes = read_golden("track_card/v0/trk_tutor_01.bin");
    let card = TrackCard::decode(&bytes).expect("decode TRK-TUTOR-01 TrackCard");
    assert_eq!(card.track, "TRK-TUTOR-01");
    assert_eq!(card.encode().unwrap(), bytes);
    assert!(lint_actor_json(&card.to_json().unwrap()).is_ok());
}

#[test]
fn campaign_manifest_roundtrip() {
    let disc_bytes = read_golden("campaign_manifest/v0/discovery_training.bin");
    let disc = CampaignManifest::decode(&disc_bytes).expect("decode discovery CampaignManifest");
    assert_eq!(disc.lane, Lane::Discovery);
    assert_eq!(disc.purpose, Purpose::Training);
    assert_eq!(disc.encode().unwrap(), disc_bytes);

    let conf_bytes = read_golden("campaign_manifest/v0/confirmation_eval.bin");
    let mut conf = CampaignManifest::decode(&conf_bytes).expect("decode confirmation CampaignManifest");
    assert_eq!(conf.lane, Lane::Confirmation);
    assert_eq!(conf.purpose, Purpose::Evaluation);
    assert_eq!(conf.encode().unwrap(), conf_bytes);

    // OPEN-GYM-2: Confirmation + Training MUST refuse.
    conf.purpose = Purpose::Training;
    assert_eq!(conf.encode(), Err(GymError::TrainingForbiddenInConfirmation));
}

#[test]
fn observation_roundtrip() {
    let bytes = read_golden("observation/v0/actor_claim_with_untrusted.bin");
    let obs = Observation::decode_actor(&bytes).expect("decode golden Observation");
    assert_eq!(obs.access_class, ObservationAccessClass::Actor);
    assert!(obs.untrusted.is_some());
    assert_eq!(obs.encode().unwrap(), bytes);
}

#[test]
fn action_envelope_roundtrip() {
    let bytes = read_golden("action_envelope/v0/prepare_action.bin");
    let act = ActionEnvelope::decode(&bytes).expect("decode golden ActionEnvelope");
    assert_eq!(act.flags.entries().len(), 10);
    assert!(act.flags.entries().iter().all(|(_, hf)| !hf.value()));
    assert_eq!(act.encode().unwrap(), bytes);
}

#[test]
fn step_result_roundtrip() {
    // Evaluation fixture OMITS `training_signal` completely (absent, not zero/null).
    let eval_bytes = read_golden("step_result/v0/evaluation_committed.bin");
    let eval = StepResult::decode(&eval_bytes).expect("decode evaluation StepResult");
    assert!(eval.training_signal.is_none());
    let eval_json = String::from_utf8(encode_sorted(&eval.to_json().unwrap()).unwrap()).unwrap();
    assert!(
        !eval_json.contains("training_signal"),
        "evaluation StepResult must omit training_signal key completely"
    );
    assert_eq!(eval.encode().unwrap(), eval_bytes);

    // Discovery training fixture carries `training_signal`.
    let train_bytes = read_golden("step_result/v0/discovery_training_committed.bin");
    let train = StepResult::decode(&train_bytes).expect("decode discovery training StepResult");
    assert!(train.training_signal.is_some());
    assert_eq!(train.encode().unwrap(), train_bytes);
}

#[test]
fn score_record_roundtrip() {
    let actor_bytes = read_golden("score_record/v0/pre_retirement_actor.bin");
    let actor_rec = ScoreRecord::decode_for_view(&actor_bytes, AccessView::Actor).unwrap();
    assert!(actor_rec.member.is_none());
    assert!(actor_rec.seed_openings.is_empty());
    assert_eq!(actor_rec.encode_for_view(AccessView::Actor).unwrap(), actor_bytes);

    let ret_bytes = read_golden("score_record/v0/post_retirement_authorized.bin");
    let ret_rec =
        ScoreRecord::decode_for_view(&ret_bytes, AccessView::AuthorizedRetired).unwrap();
    assert_eq!(ret_rec.member.as_deref(), Some("MEM-TUTOR-COLD-01"));
    assert_eq!(ret_rec.seed_openings.len(), 1);
    assert_eq!(
        ret_rec.encode_for_view(AccessView::AuthorizedRetired).unwrap(),
        ret_bytes
    );
}

#[test]
fn seal_receipt_roundtrip() {
    let sealed_bytes = read_golden("seal_receipt/v0/pre_retirement_sealed.bin");
    let sealed = SealReceipt::decode_for_view(&sealed_bytes, AccessView::Actor).unwrap();
    assert!(sealed.revealed_seed.is_none());
    assert!(sealed.allows_computational_secrecy_claim());
    assert_eq!(sealed.encode_for_view(AccessView::Actor).unwrap(), sealed_bytes);

    let ret_bytes = read_golden("seal_receipt/v0/post_retirement_authorized.bin");
    let ret = SealReceipt::decode_for_view(&ret_bytes, AccessView::AuthorizedRetired).unwrap();
    assert!(ret.revealed_seed.is_some());
    assert_eq!(
        ret.encode_for_view(AccessView::AuthorizedRetired).unwrap(),
        ret_bytes
    );
}

#[test]
fn score_claim_roundtrip() {
    for rel in [
        "score_claim/v0/model_conditional.bin",
        "score_claim/v0/real_lane.bin",
        "score_claim/v0/parity.bin",
        "score_claim/v0/performance.bin",
    ] {
        let bytes = read_golden(rel);
        let claim = ScoreClaim::decode(&bytes).unwrap_or_else(|e| panic!("{rel}: {e}"));
        assert_eq!(claim.encode().unwrap(), bytes);
    }
}

#[test]
fn score_claim_exactly_one_variant() {
    let mc = ScoreClaim::decode(&read_golden("score_claim/v0/model_conditional.bin")).unwrap();
    assert_eq!(mc.variant_name(), "model_conditional");
    let rl = ScoreClaim::decode(&read_golden("score_claim/v0/real_lane.bin")).unwrap();
    assert_eq!(rl.variant_name(), "real_lane");
    let pr = ScoreClaim::decode(&read_golden("score_claim/v0/parity.bin")).unwrap();
    assert_eq!(pr.variant_name(), "parity");
    let pf = ScoreClaim::decode(&read_golden("score_claim/v0/performance.bin")).unwrap();
    assert_eq!(pf.variant_name(), "performance");

    // Blending fields from two variants (e.g. model_conditional + slo) refuses at decode.
    let mut blended = mc.to_json().unwrap();
    if let JsonValue::Object(ref mut entries) = blended {
        entries.push(("slo".into(), JsonValue::string("illegal_blend")));
    }
    assert!(matches!(
        ScoreClaim::from_json(&blended),
        Err(GymError::UnknownField(k)) if k == "slo"
    ));
}

#[test]
fn score_claim_am38_form_required() {
    // Stripping `form` or `harm_status` from ModelConditional JSON must refuse.
    let mc_val = ScoreClaim::decode(&read_golden("score_claim/v0/model_conditional.bin"))
        .unwrap()
        .to_json()
        .unwrap();
    let JsonValue::Object(entries) = mc_val else {
        panic!("expected object");
    };
    let without_form = JsonValue::Object(
        entries.iter().filter(|(k, _)| k != "form").cloned().collect(),
    );
    assert_eq!(
        ScoreClaim::from_json(&without_form),
        Err(GymError::MissingField("form"))
    );
    let without_harm = JsonValue::Object(
        entries.iter().filter(|(k, _)| k != "harm_status").cloned().collect(),
    );
    assert_eq!(
        ScoreClaim::from_json(&without_harm),
        Err(GymError::MissingField("harm_status"))
    );
}

#[test]
fn score_record_am43_representation_required() {
    let mut rec = ScoreRecord::decode_for_view(
        &read_golden("score_record/v0/pre_retirement_actor.bin"),
        AccessView::Actor,
    )
    .unwrap();
    // Forecast column without ForecastColumnMeta MUST refuse (AM-43).
    rec.columns
        .iter_mut()
        .find(|c| c.is_forecast_column)
        .unwrap()
        .forecast_meta = None;
    assert!(matches!(
        rec.encode_for_view(AccessView::Actor),
        Err(GymError::InvalidField { field: "columns[].forecast_meta", .. })
    ));

    // Constructor from fpline_forecast types works cleanly.
    let meta = ForecastColumnMeta::from_forecast_types(
        Representation::CdfGrid,
        ElicitedObject::FullDistribution,
        "QUAD-TRAP-256",
        "clamped",
        "TOL-1E9",
        ExactDecimal::new(1, 9).unwrap(),
    );
    assert!(meta.validate().is_ok());
}

#[test]
fn g_interval_never_point() {
    // Reject inverted interval (g_lo > g_hi).
    let inverted = GInterval::interval(
        ExactDecimal::new(60, 2).unwrap(),
        ExactDecimal::new(20, 2).unwrap(),
    );
    assert!(inverted.is_err());

    // Reject fabricated "point" kind at JSON decode (D-21 / INV-GYM-21).
    let point_json = JsonValue::Object(vec![
        ("kind".into(), JsonValue::string("point")),
        ("value".into(), ExactDecimal::new(35, 2).unwrap().to_json()),
    ]);
    assert!(GInterval::from_json(&point_json).is_err());

    // Valid conditional & undefined variants round-trip.
    for v in [
        GInterval::ConditionalOnPositiveHeadroom,
        GInterval::UndefinedNullCertifiedOptimal,
    ] {
        assert_eq!(GInterval::from_json(&v.to_json()).unwrap(), v);
    }
}

#[test]
fn seal_receipt_am44_budgets_typed() {
    let mut rcpt = SealReceipt::decode_for_view(
        &read_golden("seal_receipt/v0/pre_retirement_sealed.bin"),
        AccessView::Actor,
    )
    .unwrap();
    assert!(rcpt.allows_computational_secrecy_claim());

    // AM-44: adv_budgets == None forbids computational_secrecy claim.
    rcpt.adv_budgets = None;
    assert!(!rcpt.allows_computational_secrecy_claim());
    assert!(matches!(
        rcpt.encode_for_view(AccessView::Actor),
        Err(GymError::InvalidField { field: "assurance_contracts", .. })
    ));

    // Removing computational_secrecy allows encoding without adv_budgets.
    rcpt.assurance_contracts = vec!["process_custody_v0".into()];
    assert!(rcpt.encode_for_view(AccessView::Actor).is_ok());
}

#[test]
fn step_result_awaiting_commit_opaque() {
    let bytes = read_golden("step_result/v0/awaiting_step_commit.bin");
    let sr = StepResult::decode(&bytes).expect("decode awaiting_step_commit");
    assert_eq!(sr.step_state, StepState::AwaitingStepCommit);
    assert!(sr.observations.is_empty());
    assert!(sr.effects.is_empty());
    assert!(sr.proposed_vs_applied.is_empty());
    assert!(sr.training_signal.is_none());
    let json_text = String::from_utf8(encode_sorted(&sr.to_json().unwrap()).unwrap()).unwrap();
    for forbidden in ["sibling", "pending_count", "wait_ms", "other_principal"] {
        assert!(!json_text.contains(forbidden), "opaque awaiting commit must not leak {forbidden}");
    }
    // Attempting to attach observations while AwaitingStepCommit refuses.
    let mut bad = sr;
    bad.observations.push(sample_observation("0123456789abcdef0123456789abcdef"));
    assert!(bad.encode().is_err());
}

// ============================================================================
// Property tests (10^4 instances per schema, insertion order, obs_id uniqueness)
// ============================================================================

#[test]
fn property_10k_encode_decode_identity_across_all_9_schemas() {
    const N: u64 = 10_000;

    let base_ep = EpisodeSpec::decode(&read_golden("episode_spec/v0/discovery_episode.bin")).unwrap();
    let base_tc = TrackCard::decode(&read_golden("track_card/v0/trk_tutor_01.bin")).unwrap();
    let base_cm =
        CampaignManifest::decode(&read_golden("campaign_manifest/v0/confirmation_eval.bin")).unwrap();
    let base_obs =
        Observation::decode_actor(&read_golden("observation/v0/actor_claim_with_untrusted.bin")).unwrap();
    let base_act = ActionEnvelope::decode(&read_golden("action_envelope/v0/prepare_action.bin")).unwrap();
    let base_sr = StepResult::decode(&read_golden("step_result/v0/evaluation_committed.bin")).unwrap();
    let base_sc = ScoreRecord::decode_for_view(
        &read_golden("score_record/v0/pre_retirement_actor.bin"),
        AccessView::Actor,
    )
    .unwrap();
    let base_rcpt = SealReceipt::decode_for_view(
        &read_golden("seal_receipt/v0/pre_retirement_sealed.bin"),
        AccessView::Actor,
    )
    .unwrap();
    let base_claim = ScoreClaim::decode(&read_golden("score_claim/v0/real_lane.bin")).unwrap();

    for i in 1..=N {
        let ep_id = OpaqueEpisodeId::parse(&format!("ep_{i:032x}")).unwrap();
        let obs_id = OpaqueObsId::parse(&format!("obs_{:032x}", i.wrapping_mul(0x9E37_79B9) ^ 0xA5A5)).unwrap();

        let mut ep = base_ep.clone();
        ep.episode = ep_id.clone();
        ep.budgets.max_steps = 10 + (i % 500);
        let b = ep.encode().unwrap();
        assert_eq!(EpisodeSpec::decode(&b).unwrap(), ep);

        let mut tc = base_tc.clone();
        tc.track = format!("TRK-PROP-{i:05}");
        let b = tc.encode().unwrap();
        assert_eq!(TrackCard::decode(&b).unwrap(), tc);

        let mut cm = base_cm.clone();
        cm.campaign = format!("cmp_prop_{i:05}");
        let b = cm.encode().unwrap();
        assert_eq!(CampaignManifest::decode(&b).unwrap(), cm);

        let mut obs = base_obs.clone();
        obs.obs_id = obs_id;
        obs.stamp.recorded_unix_secs += i as i64;
        let b = obs.encode().unwrap();
        assert_eq!(Observation::decode_actor(&b).unwrap(), obs);

        let mut act = base_act.clone();
        act.action_id = format!("act_{i:016x}");
        let b = act.encode().unwrap();
        assert_eq!(ActionEnvelope::decode(&b).unwrap(), act);

        let mut sr = base_sr.clone();
        sr.episode = ep_id.clone();
        sr.decision_point = i;
        let b = sr.encode().unwrap();
        assert_eq!(StepResult::decode(&b).unwrap(), sr);

        let mut sc = base_sc.clone();
        sc.score_id = format!("sc_prop_{i:05}");
        sc.episode_set = vec![ep_id.clone()];
        let b = sc.encode_for_view(AccessView::Actor).unwrap();
        assert_eq!(ScoreRecord::decode_for_view(&b, AccessView::Actor).unwrap(), sc);

        let mut rcpt = base_rcpt.clone();
        rcpt.receipt = format!("rcpt_prop_{i:05}");
        rcpt.episode = ep_id;
        let b = rcpt.encode_for_view(AccessView::Actor).unwrap();
        assert_eq!(SealReceipt::decode_for_view(&b, AccessView::Actor).unwrap(), rcpt);

        let mut cl = base_claim.clone();
        if let ScoreClaim::RealLane { ref mut n_resolved, .. } = cl {
            *n_resolved = i;
        }
        let b = cl.encode().unwrap();
        assert_eq!(ScoreClaim::decode(&b).unwrap(), cl);
    }
}

#[test]
fn property_canonical_encoding_invariant_to_insertion_order() {
    let ep_a = sample_episode_spec("00112233445566778899aabbccddeeff");
    let mut ep_b = ep_a.clone();
    ep_b.principals.reverse();
    ep_b.observation_catalogue.reverse();
    for v in ep_b.interrupts.values_mut() {
        v.reverse();
    }
    for v in ep_b.verb_scope.values_mut() {
        v.reverse();
    }
    let bytes_a = ep_a.encode().unwrap();
    let bytes_b = ep_b.encode().unwrap();
    assert_eq!(bytes_a, bytes_b);
    assert_eq!(hash(&bytes_a), hash(&bytes_b));

    let act_a = sample_action_envelope(7);
    let mut act_b = act_a.clone();
    act_b.cited_claims.reverse();
    assert_eq!(act_a.encode().unwrap(), act_b.encode().unwrap());

    // Reversing raw JSON object field order before decoding gives identical canonical wire bytes.
    let json_val = ep_a.to_json().unwrap();
    let JsonValue::Object(mut entries) = json_val else {
        panic!("expected object");
    };
    entries.reverse();
    let decoded_rev = EpisodeSpec::from_json(&JsonValue::Object(entries)).unwrap();
    assert_eq!(decoded_rev.encode().unwrap(), bytes_a);
}

#[test]
fn property_obs_id_differs_across_two_members_for_same_fixture() {
    // Draw per-episode random obs_ids keyed by two distinct sealed seeds / members for the same fixture.
    let seed_m1 = SealedSeed::from_custody_bytes([0x11u8; 32]);
    let seed_m2 = SealedSeed::from_custody_bytes([0x22u8; 32]);
    let truth_m1 = TruthWorld::from_custody(b3("truth:m1"), "MEM-01").unwrap();
    let truth_m2 = TruthWorld::from_custody(b3("truth:m2"), "MEM-02").unwrap();
    assert_ne!(seed_m1.commitment(), seed_m2.commitment());
    assert_ne!(truth_m1.truth_commitment(), truth_m2.truth_commitment());

    let mut seen_m1 = BTreeSet::new();
    let mut seen_m2 = BTreeSet::new();
    for step in 0u32..64 {
        let d1 = hash(format!("{}:fixture-row:{step}", seed_m1.commitment()).as_bytes());
        let d2 = hash(format!("{}:fixture-row:{step}", seed_m2.commitment()).as_bytes());
        let h1 = &d1.to_string()[..32];
        let h2 = &d2.to_string()[..32];
        let o1 = sample_observation(h1);
        let o2 = sample_observation(h2);
        assert_ne!(o1.obs_id, o2.obs_id, "obs_id must differ across members");
        assert!(seen_m1.insert(o1.obs_id.clone()));
        assert!(seen_m2.insert(o2.obs_id.clone()));
    }
    assert!(seen_m1.is_disjoint(&seen_m2));
}

// ============================================================================
// Golden manifest & Golden Access Pair boundary verification
// ============================================================================

#[test]
fn golden_all_17_fixtures_match_pinned_bytes_json_and_blake3() {
    let dir = gym_fixtures_dir();
    let manifest_raw = fs::read(dir.join("manifest.json")).expect("read fixtures/gym/manifest.json");
    let JsonValue::Object(top) = parse_json(&manifest_raw).expect("parse manifest.json") else {
        panic!("manifest must be object");
    };
    let JsonValue::Object(files) = top
        .iter()
        .find(|(k, _)| k == "files")
        .map(|(_, v)| v)
        .expect("manifest.files")
    else {
        panic!("manifest.files must be object");
    };
    assert_eq!(files.len(), 17, "expected 17 pinned BD-146 goldens across all 9 schemas");

    for (rel_bin, meta_val) in files {
        let JsonValue::Object(meta) = meta_val else {
            panic!("entry {rel_bin} must be object");
        };
        let expected_b3 = meta
            .iter()
            .find(|(k, _)| k == "blake3")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap();
        let expected_bytes: usize = meta
            .iter()
            .find(|(k, _)| k == "bytes")
            .and_then(|(_, v)| match v {
                JsonValue::Number(n) => n.parse().ok(),
                _ => None,
            })
            .unwrap();
        let rel_json = meta
            .iter()
            .find(|(k, _)| k == "json")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap();
        let view = match meta
            .iter()
            .find(|(k, _)| k == "access_view")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap()
        {
            "actor" => AccessView::Actor,
            "authorized_retired" => AccessView::AuthorizedRetired,
            other => panic!("unexpected access_view {other}"),
        };

        let raw = fs::read(dir.join(rel_bin)).unwrap();
        assert_eq!(raw.len(), expected_bytes, "size mismatch for {rel_bin}");
        assert_eq!(format!("blake3:{}", hash(&raw)), expected_b3, "BLAKE3 mismatch for {rel_bin}");

        let decoded: ContractRecord = decode_any(&raw, view)
            .unwrap_or_else(|e| panic!("decode_any failed for {rel_bin}: {e}"));
        let reencoded = decoded.encode(view).unwrap();
        assert_eq!(reencoded, raw, "round-trip mismatch for {rel_bin}");

        let golden_json = encode_sorted(&parse_json(&fs::read(dir.join(rel_json)).unwrap()).unwrap()).unwrap();
        let rendered_json = decoded.to_canonical_json_bytes(view).unwrap();
        assert_eq!(
            String::from_utf8(rendered_json).unwrap(),
            String::from_utf8(golden_json).unwrap(),
            "canonical JSON mismatch for {rel_bin}"
        );
    }
}

#[test]
fn golden_access_pair_actor_custody_and_authorized_retired_boundary() {
    let actor_score_bytes = read_golden("score_record/v0/pre_retirement_actor.bin");
    let retired_score_bytes = read_golden("score_record/v0/post_retirement_authorized.bin");
    let sealed_rcpt_bytes = read_golden("seal_receipt/v0/pre_retirement_sealed.bin");
    let retired_rcpt_bytes = read_golden("seal_receipt/v0/post_retirement_authorized.bin");

    // Retired records loaded into custody:
    let retired_score =
        ScoreRecord::decode_for_view(&retired_score_bytes, AccessView::AuthorizedRetired).unwrap();
    let retired_rcpt =
        SealReceipt::decode_for_view(&retired_rcpt_bytes, AccessView::AuthorizedRetired).unwrap();

    // 1. Actor serializer MUST strip member, seed_openings, and revealed_seed even if present in custody!
    assert_eq!(
        retired_score.encode_for_view(AccessView::Actor).unwrap(),
        actor_score_bytes
    );
    assert_eq!(
        retired_rcpt.encode_for_view(AccessView::Actor).unwrap(),
        sealed_rcpt_bytes
    );
    assert_eq!(
        retired_score.encode_for_view(AccessView::CustodySealed).unwrap(),
        actor_score_bytes
    );
    assert_eq!(
        retired_rcpt.encode_for_view(AccessView::CustodySealed).unwrap(),
        sealed_rcpt_bytes
    );

    // 2. Decoding a retired binary through Actor or CustodySealed view MUST refuse!
    assert!(matches!(
        ScoreRecord::decode_for_view(&retired_score_bytes, AccessView::Actor),
        Err(GymError::ForbiddenActorField(_))
    ));
    assert!(matches!(
        ScoreRecord::decode_for_view(&retired_score_bytes, AccessView::CustodySealed),
        Err(GymError::CustodyRequired(_))
    ));
    assert!(matches!(
        SealReceipt::decode_for_view(&retired_rcpt_bytes, AccessView::Actor),
        Err(GymError::ForbiddenActorField(_))
    ));
    assert!(matches!(
        SealReceipt::decode_for_view(&retired_rcpt_bytes, AccessView::CustodySealed),
        Err(GymError::CustodyRequired(_))
    ));

    // 3. Closed episode with an open sharing-set sibling still has NO opening!
    assert!(matches!(
        authorize_retired_release(&retired_rcpt, &retired_score, false, true),
        Err(GymError::CustodyRequired(_))
    ));
    // 4. Unverified offline replay rights also refuse!
    assert!(matches!(
        authorize_retired_release(&retired_rcpt, &retired_score, true, false),
        Err(GymError::CustodyRequired(_))
    ));
    // 5. Whole-release retirement + verified rights releases the exact golden retired bundle!
    let bundle = authorize_retired_release(&retired_rcpt, &retired_score, true, true).unwrap();
    assert_eq!(bundle.score_bytes, retired_score_bytes);
    assert_eq!(bundle.receipt_bytes, retired_rcpt_bytes);
}

// ============================================================================
// Negative tests (unknown schema/version, HardFalse=true, access_class!=actor 602)
// ============================================================================

#[test]
fn negative_unknown_schema_version_hardfalse_true_and_non_actor_observation_602() {
    // 1. Unknown FPLN kind refuses UnknownSchema.
    let bad_kind = frame::encode(0xB999, 1, b"{}", 1024).unwrap();
    assert!(matches!(
        decode_any(&bad_kind, AccessView::Actor),
        Err(GymError::UnknownSchema(_))
    ));

    // 2. Unknown schema string or unsupported schema_version (v1) refuses.
    let bad_schema = frame::encode(
        KIND_SCORE_CLAIM,
        1,
        br#"{"schema":"franken.gym.unknown.v0","schema_version":0}"#,
        1024,
    )
    .unwrap();
    assert!(matches!(
        decode_any(&bad_schema, AccessView::Actor),
        Err(GymError::UnknownSchema(s)) if s == "franken.gym.unknown.v0"
    ));

    let bad_ver = frame::encode(
        KIND_SCORE_CLAIM,
        1,
        format!(r#"{{"schema":"{SCHEMA_SCORE_CLAIM_V0}","schema_version":1,"slo":"x","variant":"performance"}}"#).as_bytes(),
        1024,
    )
    .unwrap();
    assert!(matches!(
        decode_any(&bad_ver, AccessView::Actor),
        Err(GymError::UnsupportedVersion { observed: 1, .. })
    ));

    // 3. ActionEnvelope with ANY of the ten D-02 flags set to `true` refuses HardFalseViolation.
    let base_act_val = ActionEnvelope::decode(&read_golden("action_envelope/v0/prepare_action.bin"))
        .unwrap()
        .to_json()
        .unwrap();
    for flag_name in canonical_hard_false_flag_names() {
        let mut mutated = base_act_val.clone();
        if let JsonValue::Object(ref mut top) = mutated
            && let Some((_, JsonValue::Object(flag_entries))) = top.iter_mut().find(|(k, _)| k == "flags")
            && let Some((_, val)) = flag_entries.iter_mut().find(|(k, _)| k == flag_name)
        {
            *val = JsonValue::Bool(true);
        }
        let body = encode_sorted(&mutated).unwrap();
        let framed = frame::encode(KIND_ACTION_ENVELOPE, 1, &body, 65536).unwrap();
        assert!(
            matches!(
                decode_any(&framed, AccessView::Actor),
                Err(GymError::HardFalseViolation(_))
            ),
            "setting protected flag `{flag_name}` to true must refuse"
        );
    }

    // 4. D-01 unregistered gym-only verb refuses.
    let mut bad_verb = ActionEnvelope::decode(&read_golden("action_envelope/v0/prepare_action.bin")).unwrap();
    bad_verb.verb = "fpline gym cheat_step".into();
    assert!(matches!(
        bad_verb.encode(),
        Err(GymError::InvalidField { field: "verb", .. })
    ));

    // 5. Observation with access_class != actor refuses ActorAccessDenied (refusal code 602).
    let mut bad_obs_val = Observation::decode_actor(&read_golden("observation/v0/actor_claim_with_untrusted.bin"))
        .unwrap()
        .to_json()
        .unwrap();
    if let JsonValue::Object(ref mut top) = bad_obs_val
        && let Some((_, val)) = top.iter_mut().find(|(k, _)| k == "access_class")
    {
        *val = JsonValue::string("custody_only");
    }
    let bad_obs_framed =
        frame::encode(KIND_OBSERVATION, 1, &encode_sorted(&bad_obs_val).unwrap(), 65536).unwrap();
    match decode_any(&bad_obs_framed, AccessView::Actor) {
        Err(ref e @ GymError::ActorAccessDenied { refusal_code: 602, .. }) => {
            assert_eq!(e.refusal_code(), Some(602));
        }
        other => panic!("expected ActorAccessDenied(602), got {other:?}"),
    }

    // 6. Actor-visible Observation carrying forbidden `seed` or `truth` key inside payload refuses.
    let mut leaky_obs = sample_observation("fedcba9876543210fedcba9876543210");
    leaky_obs.payload = JsonValue::Object(vec![("seed_root".into(), JsonValue::string("leaked"))]);
    assert_eq!(
        leaky_obs.encode(),
        Err(GymError::ForbiddenActorField("seed_root".into()))
    );

    // 7. Missing required field refuses MissingField.
    let missing_verb = frame::encode(
        KIND_ACTION_ENVELOPE,
        1,
        format!(r#"{{"schema":"{SCHEMA_ACTION_ENVELOPE_V0}","schema_version":0}}"#).as_bytes(),
        1024,
    )
    .unwrap();
    assert!(matches!(
        decode_any(&missing_verb, AccessView::Actor),
        Err(GymError::MissingField(_))
    ));
    let _ = SCHEMA_OBSERVATION_V0;
}
