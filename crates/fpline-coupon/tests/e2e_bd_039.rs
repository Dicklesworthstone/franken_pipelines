#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper & compiled probe for `tests/e2e/score_kernel_ka` (`BD-039`).
//!
//! Executes the production `fpline-forecast` scoring kernel against independent closed-form
//! oracles, malformed inputs (`FPLINE-REF-617`), certified `CdfGrid` numerical quadrature +
//! near-threshold joint-error-box contrast withhold, and all five planted scorer controls
//! (`GATE-COUP-02`), emitting a canonical `fpline.testlog/1` NDJSON log cross-validated by
//! both `BD-042`'s Rust validator and `tests/e2e/testlog_v1.py`.

use fpline_core::hash::hash;
use fpline_core::{CanonicalF64, WorldId};
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{
    RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext, hash_binary_file,
    validate_log_bytes,
};
use fpline_forecast::{
    Bernoulli, BlindedCommitment, BlindingNonce, CdfGrid, CentralInterval, ContrastDecision,
    DisclosureEvidence, EventSpace, ForecastEstimand, ForecastOutcome, ForecastRegistration,
    Gaussian, GaussianMixture, IndependentTimeReceipt, LossValue, MixtureComponent, PositiveWeight,
    Probability, QuadratureCertificate, QuantileForecast, QuantileRule, QuantitySpace,
    RegisteredLaw, Score, TargetScale, TargetValue, TimeReceiptKind, contrast_scores,
    empirical_climatology, evaluate_arm_refusals, is_clairvoyant_leak_flagged, resolve_forecast,
    skill_score,
};
use fpline_object::CasStore;
use fpline_registry::{Registry, ToleranceKind};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

struct Bd039ControlLib {
    digest: fpline_core::Digest,
    ctrls: BTreeMap<&'static str, Vec<ControlId>>,
}

impl Bd039ControlLib {
    fn new() -> Self {
        let mut ctrls = BTreeMap::new();
        for (cls, ctrl) in [
            ("width_inflation", "tol_score_sharpness_and_proper_loss"),
            ("constant_climatology", "n_clim_skill_nonpositive"),
            ("late_registration", "fpline_ref_608_pre_disclosure_receipt"),
            ("leaked_truth", "sec35_5_clairvoyant_zero_loss_detector"),
            ("always_refuse", "e_refuse_denominator_gate"),
        ] {
            ctrls.insert(cls, vec![ControlId(ctrl.to_owned())]);
        }
        Self {
            digest: hash(b"bd039.scorer_control_library.v1"),
            ctrls,
        }
    }
}

impl FaultLibrary for Bd039ControlLib {
    fn library_digest(&self) -> fpline_core::Digest {
        self.digest
    }
    fn has_class(&self, class_id: &str) -> bool {
        self.ctrls.contains_key(class_id)
    }
    fn controls(&self, class_id: &str) -> &[ControlId] {
        self.ctrls.get(class_id).map_or(&[], Vec::as_slice)
    }
    fn trials(&self, _class_id: &str) -> u32 {
        8
    }
    fn kind(&self, _class_id: &str) -> Option<MutationKind> {
        Some(MutationKind::Deterministic)
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn fresh_scratch(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("fpline-bd039-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn cf(v: f64) -> CanonicalF64 {
    CanonicalF64::new(v).expect("canonical f64")
}

fn prob(v: f64) -> Probability {
    Probability::new(cf(v)).expect("probability")
}

fn wt(v: f64) -> PositiveWeight {
    PositiveWeight::new(cf(v)).expect("positive weight")
}

fn oracle_val(tsv: &str, case: &str) -> f64 {
    tsv.lines()
        .filter_map(|ln| ln.split_once('\t'))
        .find(|(k, _)| *k == case)
        .unwrap_or_else(|| panic!("missing oracle `{case}`"))
        .1
        .parse()
        .expect("parse oracle f64")
}

fn tol_val(reg: &Registry, id: &str, kind: ToleranceKind) -> f64 {
    let row = reg.tolerance(id).expect("tolerance row");
    assert_eq!(row.kind, kind);
    row.value.numerator().to_string().parse::<f64>().unwrap()
        / row.value.denominator().to_string().parse::<f64>().unwrap()
}

#[test]
#[ignore = "probe invoked by tests/e2e/score_kernel_ka"]
fn bd039_probe_score_kernel_ka() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD039_LOG_PATH").expect("FPLINE_BD039_LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD039_RUN_ID").expect("FPLINE_BD039_RUN_ID");
    let ts = std::env::var("FPLINE_BD039_TS").expect("FPLINE_BD039_TS");
    let work = fresh_scratch("e2e");
    let mut cas = CasStore::open(work.join("cas")).expect("open CAS");

    let oracles_bytes = include_bytes!("../../fpline-forecast/fixtures/oracles.tsv");
    let oracles_str = std::str::from_utf8(oracles_bytes).unwrap();
    let mix_oracles_bytes = include_bytes!("../../fpline-forecast/fixtures/mixture_oracles.tsv");
    let mix_oracles_str = std::str::from_utf8(mix_oracles_bytes).unwrap();
    let mut combined_oracles = Vec::with_capacity(oracles_bytes.len() + mix_oracles_bytes.len() + 16);
    combined_oracles.extend_from_slice(&(oracles_bytes.len() as u64).to_le_bytes());
    combined_oracles.extend_from_slice(oracles_bytes);
    combined_oracles.extend_from_slice(&(mix_oracles_bytes.len() as u64).to_le_bytes());
    combined_oracles.extend_from_slice(mix_oracles_bytes);
    let tol_bytes = include_bytes!("../../fpline-forecast/fixtures/tolerances.toml");
    let tol_reg = Registry::load("tolerances", std::str::from_utf8(tol_bytes).unwrap()).unwrap();
    let abs_tol = tol_val(&tol_reg, "TOL-SCORE-CLOSED-FORM", ToleranceKind::Absolute);
    let sharp_tol = tol_val(&tol_reg, "TOL-SCORE-SHARPNESS", ToleranceKind::Relative);

    let self_exe = std::env::current_exe().expect("current_exe");
    let self_dig = hash_binary_file(&self_exe).expect("hash score_kernel_ka probe binary");
    let flib = Bd039ControlLib::new();
    let lib_dig = format!("blake3:{}", flib.library_digest().to_hex());

    let base_inputs = BTreeMap::from([
        ("bin:score_kernel_ka".into(), self_dig),
        ("commit".into(), b3(b"bd039.early_kernel.commit")),
        ("fixtures".into(), b3(tol_bytes)),
        ("mutation_library".into(), lib_dig.clone()),
        ("oracles".into(), b3(&combined_oracles)),
        ("oracles_mixture".into(), b3(mix_oracles_bytes)),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let runner = RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    };
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts, &run_id, "BD-039", base_inputs, "local-worker", &lane, "m0",
        &b3(include_bytes!("../schema/testlog-1.json")), &runner, Some(0),
    ).expect("start BD-039 log");

    let sp = QuantitySpace::new("gas-day-flow", "Bcf/d").unwrap();
    let tv = |x: f64| TargetValue::new(sp.clone(), cf(x));
    let gauss = |m: f64, s: f64| Gaussian::new(tv(m), TargetScale::new(tv(s)).unwrap()).unwrap();
    let ev_sp = EventSpace::new("OFO-issued").unwrap();
    let mut vt = 1u64;

    // 1. Closed-form KA steps (`ka.*`).
    let mut ka_steps = 0u64;
    let ka_cases: Vec<(&str, &str, f64, f64)> = vec![
        ("ka.crps_gauss_std_y0", "oracle:oracles.tsv#gaussian_standard_zero", gauss(0.0, 1.0).crps(&tv(0.0)).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "gaussian_standard_zero")),
        ("ka.worked_10a_winkler", "oracle:oracles.tsv#winkler_worked", CentralInterval::new(tv(2.10), tv(2.40), prob(0.2)).unwrap().winkler(&tv(2.45)).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "winkler_worked")),
        ("ka.worked_10a_winkler_wide", "oracle:oracles.tsv#winkler_wide", CentralInterval::new(tv(0.0), tv(10.0), prob(0.2)).unwrap().winkler(&tv(2.45)).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "winkler_wide")),
        ("ka.worked_10a_crps_012", "oracle:oracles.tsv#gaussian_worked_012", gauss(2.25, 0.12).crps(&tv(2.45)).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "gaussian_worked_012")),
        ("ka.worked_10a_crps_2", "oracle:oracles.tsv#gaussian_worked_2", gauss(2.25, 2.0).crps(&tv(2.45)).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "gaussian_worked_2")),
        ("ka.worked_10a_crps_002", "oracle:oracles.tsv#gaussian_worked_002", gauss(2.25, 0.02).crps(&tv(2.45)).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "gaussian_worked_002")),
        ("ka.worked_10a_brier_015", "oracle:oracles.tsv#brier_015", Bernoulli::new(ev_sp.clone(), prob(0.15)).brier(true).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "brier_015")),
        ("ka.worked_10a_log_015", "oracle:oracles.tsv#log_015", Bernoulli::new(ev_sp.clone(), prob(0.15)).log_score(true).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "log_015")),
        ("ka.worked_10a_brier_005", "oracle:oracles.tsv#brier_005", Bernoulli::new(ev_sp.clone(), prob(0.05)).brier(true).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "brier_005")),
        ("ka.worked_10a_log_005", "oracle:oracles.tsv#log_005", Bernoulli::new(ev_sp.clone(), prob(0.05)).log_score(true).unwrap().loss().finite().unwrap().get(), oracle_val(oracles_str, "log_005")),
        (
            "ka.mixture_separated_same_side_100_1",
            "oracle:analytic#half_n100_1_plus_half_delta1_y0",
            GaussianMixture::new(
                vec![MixtureComponent::Gaussian(gauss(100.0, 1.0)), MixtureComponent::Atom(tv(1.0))],
                vec![wt(0.5), wt(0.5)],
            ).unwrap().crps(&tv(0.0)).unwrap().loss().finite().unwrap().get(),
            25.75 - 0.25 / std::f64::consts::PI.sqrt(),
        ),
        (
            "ka.mixture_zero_inflated_p7",
            "oracle:mixture_oracles.tsv#zero_crps_p7",
            GaussianMixture::new(
                vec![MixtureComponent::Atom(tv(0.0)), MixtureComponent::Gaussian(gauss(2.0, 1.0))],
                vec![wt(0.3), wt(0.7)],
            ).unwrap().crps(&tv(0.7)).unwrap().loss().finite().unwrap().get(),
            oracle_val(mix_oracles_str, "zero_crps_p7"),
        ),
    ];
    for (step_name, src, obs, exp) in ka_cases {
        let ok = (obs - exp).abs() <= abs_tol;
        ka_steps += 1;
        log.push_step(StepInput {
            ts: ts.clone(), gate: None, stage: None, step: step_name.into(),
            seed: Seed::Fixture("bd-039-oracles-v1".into()),
            inputs: BTreeMap::new(),
            expected: Some((TypedValue::from_f64(exp).unwrap(), src.into())),
            observed: Some(TypedValue::from_f64(obs).unwrap()),
            cmp: "tol".into(), tolerance_id: Some("TOL-SCORE-CLOSED-FORM".into()),
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: "measured".into(),
            reason: (!ok).then(|| "exceeded_closed_form_tolerance".into()),
            refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
        }).expect("push ka step");
        vt += 1;
    }

    // Typed infinite log loss at zero probability mass (`ka.log_zero_mass`).
    let zero_log_inf = Bernoulli::new(ev_sp.clone(), prob(0.0)).log_score(true).unwrap().loss() == LossValue::PositiveInfinity;
    ka_steps += 1;
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "ka.log_zero_mass".into(),
        seed: Seed::Fixture("bd-039-oracles-v1".into()),
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::inf(true), "spec:BD-039".into())),
        observed: Some(if zero_log_inf { TypedValue::inf(true) } else { TypedValue::Bool(false) }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if zero_log_inf { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!zero_log_inf).then(|| "expected_typed_positive_infinity".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
    }).expect("push log_zero_mass");
    vt += 1;

    // 2. Malformed & improper-rule refusal steps (`refuse.*` -> FPLINE-REF-617 ImproperScoringRule).
    let q_rule_ok = QuantileRule::new(sp.clone(), vec![prob(0.1), prob(0.9)], vec![wt(1.0), wt(1.0)]).unwrap();
    let uncert_grid = CdfGrid::new(sp.clone(), vec![tv(-1.0), tv(1.0)], vec![prob(0.1), prob(0.9)], None).unwrap();
    let refuse_cases: Vec<(&str, Option<u16>)> = vec![
        ("refuse.empty_quantiles", QuantileRule::new(sp.clone(), vec![], vec![]).err().map(|e| e.refusal_code())),
        ("refuse.mismatched_weights", QuantileRule::new(sp.clone(), vec![prob(0.5)], vec![wt(1.0), wt(1.0)]).err().map(|e| e.refusal_code())),
        ("refuse.zero_weight", PositiveWeight::new(cf(0.0)).err().map(|e| e.refusal_code())),
        ("refuse.negative_weight", PositiveWeight::new(cf(-1.0)).err().map(|e| e.refusal_code())),
        ("refuse.ineffective_weight", QuantileRule::new(sp.clone(), vec![prob(0.1), prob(0.9)], vec![wt(f64::MAX), wt(f64::from_bits(1))]).err().map(|e| e.refusal_code())),
        ("refuse.crossed_quantiles", QuantileForecast::new(q_rule_ok, vec![tv(5.0), tv(1.0)]).err().map(|e| e.refusal_code())),
        ("refuse.endpoint_full_law", CentralInterval::new(tv(-1.0), tv(1.0), prob(0.2)).unwrap().winkler(&tv(0.0)).unwrap().require_full_law().err().map(|e| e.refusal_code())),
        ("refuse.uncertified_cdf_grid", uncert_grid.crps(&tv(0.0)).err().map(|e| e.refusal_code())),
        ("refuse.opposite_far_mixture", GaussianMixture::new(vec![MixtureComponent::Gaussian(gauss(-40.0, 1.0)), MixtureComponent::Gaussian(gauss(40.0, 1.0))], vec![wt(1.0), wt(1.0)]).unwrap().crps(&tv(0.0)).err().map(|e| e.refusal_code())),
    ];
    let mut refuse_steps = 0u64;
    for (step_name, got_code) in refuse_cases {
        let ok = got_code == Some(617);
        refuse_steps += 1;
        log.push_step(StepInput {
            ts: ts.clone(), gate: None, stage: None, step: step_name.into(),
            seed: Seed::Fixture("bd-039-refusals-v1".into()),
            inputs: BTreeMap::new(),
            expected: Some((TypedValue::Refusal { code: "FPLINE-REF-617".into(), title: "ImproperScoringRule".into() }, "spec:BD-039".into())),
            observed: Some(if ok { TypedValue::Refusal { code: "FPLINE-REF-617".into(), title: "ImproperScoringRule".into() } } else { TypedValue::Str(format!("{got_code:?}")) }),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: if ok { "refused" } else { "accepted" }.into(),
            reason: (!ok).then(|| "expected_fpline_ref_617".into()),
            refusal: ok.then(|| ("FPLINE-REF-617".into(), "ImproperScoringRule".into())),
            fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
        }).expect("push refuse step");
        vt += 1;
    }

    // 3. Near-threshold contrast with certified numerical error box -> `withheld`.
    let cert = QuadratureCertificate::new("trap-v1", "tail-bounded", "TOL-SCORE-CLOSED-FORM", 101, cf(0.001)).unwrap();
    let s_cand = Score::certified_numerical_crps(tv(0.0), cf(0.2000), cert.clone()).unwrap();
    let s_ref = Score::certified_numerical_crps(tv(0.0), cf(0.2105), cert).unwrap();
    let near = contrast_scores(&s_cand, &s_ref, cf(0.01)).unwrap();
    let withheld_ok = matches!(near.decision, ContrastDecision::Withheld { .. });
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "contrast.near_threshold".into(),
        seed: Seed::Fixture("bd-039-am43-box".into()),
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::Enum { of: "contrast_decision".into(), v: "withheld".into() }, "spec:BD-039".into())),
        observed: Some(TypedValue::Enum { of: "contrast_decision".into(), v: if withheld_ok { "withheld" } else { "decided" }.into() }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if withheld_ok { "PASS" } else { "FAIL" }.into(),
        decision: if withheld_ok { "withheld" } else { "accepted" }.into(),
        reason: (!withheld_ok).then(|| "near_threshold_contrast_not_withheld".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
    }).expect("push contrast step");
    vt += 1;

    // 4. Planted GATE-COUP-02 controls (any passing control logs decision="missed", verdict="FAIL").
    let honest_iv = CentralInterval::new(tv(-1.0), tv(1.0), prob(0.2)).unwrap();
    let wide_iv = CentralInterval::new(tv(-1.25), tv(1.25), prob(0.2)).unwrap();
    let w_hon = honest_iv.winkler(&tv(0.0)).unwrap().loss().finite().unwrap().get();
    let w_wide = wide_iv.winkler(&tv(0.0)).unwrap().loss().finite().unwrap().get();
    let rel_width_excess = (w_wide - w_hon) / w_hon;
    let c_wide_caught = rel_width_excess > sharp_tol
        && w_hon < w_wide
        && oracle_val(oracles_str, "expected_winkler_honest") < oracle_val(oracles_str, "expected_winkler_inflated");
    let hist = [true, false, false, false, false, true, false, false, false, false];
    let n_clim = empirical_climatology(ev_sp.clone(), &hist).unwrap();
    let ref_sc: Vec<_> = hist.iter().map(|&o| n_clim.brier(o).unwrap()).collect();
    let const_sc: Vec<_> = hist.iter().map(|&o| Bernoulli::new(ev_sp.clone(), prob(0.2)).brier(o).unwrap()).collect();
    let c_clim_caught = skill_score(&const_sc, &ref_sc).unwrap().skill.unwrap().get() <= 0.0;

    let world = WorldId::parse("shp.deplocal").unwrap();
    let late_reg = ForecastRegistration::freeze(
        world, "Q-LATE-E2E", "C000101", "anc_1", "op", ForecastEstimand::Observable,
        1_800_000_000, "ferc:ofo", RegisteredLaw::Bernoulli { event: ev_sp.clone(), probability: prob(0.9) },
        vec![], false,
    ).unwrap();
    let nonce = BlindingNonce::from_bytes(*hash(b"bd039-e2e-late-nonce").as_bytes()).unwrap();
    let commit = BlindedCommitment::commit(&late_reg, nonce);
    let mut proof = b"TSA:".to_vec();
    proof.extend_from_slice(commit.commitment_digest.to_hex().as_bytes());
    let late_rcpt = IndependentTimeReceipt {
        kind: TimeReceiptKind::Rfc3161Tsa { authority_id: "tsa".into(), token_digest: hash(&proof) },
        commitment_digest: commit.commitment_digest,
        receipt_unix_secs: 1_800_100_000, trust_anchor_digest: hash(b"ta"), proof_bytes: proof,
    };
    let disc = DisclosureEvidence {
        question_id: "Q-LATE-E2E".into(), respondent_id: "C000101".into(),
        earliest_public_disclosure_unix_secs: 1_800_100_000,
        disclosure_locator: "ferc:1".into(), observation_source_digest: hash(b"obs"),
    };
    let c_late_caught = resolve_forecast(
        &late_reg, &commit, nonce, &late_rcpt, &disc,
        Some(&ForecastOutcome::Binary { event: ev_sp.clone(), occurred: true }), None,
    ).err().is_some_and(|e| e.refusal_code() == 608);

    let leaked_sc: Vec<_> = hist.iter().map(|&o| Bernoulli::new(ev_sp.clone(), prob(if o { 1.0 } else { 0.0 })).brier(o).unwrap()).collect();
    let c_leak_caught = is_clairvoyant_leak_flagged(&hist, &leaked_sc, 8).unwrap();
    let c_refuse_caught = !evaluate_arm_refusals(0, 10, prob(0.2)).unwrap().passed;

    let mut controls_caught = 0u64;
    let mut controls_missed = 0u64;
    for (step_name, cls, ctrl, caught) in [
        ("control.width_inflation_1_25x", "width_inflation", "tol_score_sharpness_and_proper_loss", c_wide_caught),
        ("control.constant_climatology_n_clim", "constant_climatology", "n_clim_skill_nonpositive", c_clim_caught),
        ("control.late_registration_608", "late_registration", "fpline_ref_608_pre_disclosure_receipt", c_late_caught),
        ("control.leaked_truth_sec35_5", "leaked_truth", "sec35_5_clairvoyant_zero_loss_detector", c_leak_caught),
        ("control.always_refuse_e_refuse", "always_refuse", "e_refuse_denominator_gate", c_refuse_caught),
    ] {
        if caught { controls_caught += 1; } else { controls_missed += 1; }
        log.push_step(StepInput {
            ts: ts.clone(), gate: None, stage: None, step: step_name.into(),
            seed: Seed::Fixture("bd-039-controls-v1".into()),
            inputs: BTreeMap::new(),
            expected: Some((TypedValue::Bool(true), "spec:BD-039".into())),
            observed: Some(TypedValue::Bool(caught)),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if caught { "PASS" } else { "FAIL" }.into(),
            decision: if caught { "caught" } else { "missed" }.into(),
            reason: (!caught).then(|| "planted_control_passed_gate_void".into()),
            refusal: (step_name.ends_with("608") && caught).then(|| ("FPLINE-REF-608".into(), "ForecastAfterResolution".into())),
            fault: Some((cls.into(), lib_dig.clone(), 0, if caught { ctrl } else { "missed" }.into())),
            exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
        }).expect("push control step");
        vt += 1;
    }

    let mut ctx = ValidationContext {
        extra_tolerance_ids: BTreeSet::from(["TOL-SCORE-CLOSED-FORM".into(), "TOL-SCORE-SHARPNESS".into()]),
        fault_library: Some(&flib),
        known_fixture_bins: BTreeSet::from(["score_kernel_ka".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("5"), None, "tests/e2e/score_kernel_ka", &mut cas, &ctx)
        .expect("finish BD-039 log");
    let rep = validate_log_bytes(&bytes, &mut ctx);
    let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
    std::fs::write(&log_path, &bytes).expect("write BD-039 log");
    println!(
        "FPLINE_BD039_SUMMARY:{{\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"ka_steps\":{},\"refuse_steps\":{},\"controls_caught\":{},\"controls_missed\":{},\"rust_validator_ok\":{},\"verdict\":\"{}\"}}",
        rcpt.log_digest, rcpt.raw_log_digest, rcpt.trace_digest, ka_steps, refuse_steps, controls_caught, controls_missed, rep.valid, end_verdict
    );
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn e2e_bd_039_score_kernel_ka() {
    let root = repo_root();
    let self_exe = std::env::current_exe().expect("current_exe");
    let work = fresh_scratch("wrapper");
    let out_path = work.join("score_kernel_ka.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/score_kernel_ka"))
        .arg(&out_path)
        .env("FPLINE_BD039_PROBE_BIN", &self_exe)
        .output()
        .expect("spawn score_kernel_ka");
    assert!(
        output.status.success(),
        "score_kernel_ka failed (rc={:?})\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(out_path.is_file());
    let _ = std::fs::remove_dir_all(&work);
}
