//! End-to-end daemon tests for wired `fpline-forecast::cdf::PiecewiseCubicCdf`
//! (`ratebase.screen --recipe forecast_score --mode cubic_cdf_crps`) and certified contrast.
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};

fn setup() -> (ServiceNode, SessionCredential) {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("fpline-cubic-cdf-{}-{nanos}", std::process::id()));
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("cubic").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [43; 32], None).unwrap();
    let cred = node.sessions_mut().issue(
        "operator",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    (node, cred)
}

fn call(node: &mut ServiceNode, cred: &SessionCredential, req: BTreeMap<String, JsonValue>) -> ServiceReply {
    node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "ratebase.screen".into(),
        args: BTreeMap::from([
            ("recipe".into(), JsonValue::string("forecast_score")),
            ("request".into(), JsonValue::Object(req)),
        ]),
        idempotency_key: None,
    })
}

fn uniform_cubic_req(start: &str, right: &str, outcome: &str, tol_abs: &str) -> BTreeMap<String, JsonValue> {
    // Linear CDF F(x) = (x - start)/(right - start) in cubic Bernstein basis has
    // controls [1/3, 2/3, 1]. We use exact dyadic-friendly Bernstein controls [0.25, 0.75, 1.0]
    // or Uniform(0, 1) with exact analytical CRPS(U(0,1), y=0.5) = 1/12 = 0.083333333333...
    let row_digest = hash(b"TOL-CUBIC-CRPS-01").to_hex();
    let seg = JsonValue::Object(BTreeMap::from([
        ("right".into(), JsonValue::string(right)),
        (
            "controls".into(),
            JsonValue::Array(vec![
                JsonValue::string("0.3333333333333333"),
                JsonValue::string("0.6666666666666666"),
                JsonValue::string("1.0"),
            ]),
        ),
    ]));
    BTreeMap::from([
        ("mode".into(), JsonValue::string("cubic_cdf_crps")),
        ("quantity".into(), JsonValue::string("cost_of_service")),
        ("unit".into(), JsonValue::string("USD")),
        ("start".into(), JsonValue::string(start)),
        ("segments".into(), JsonValue::Array(vec![seg])),
        ("outcome".into(), JsonValue::string(outcome)),
        (
            "tolerance".into(),
            JsonValue::Object(BTreeMap::from([
                ("id".into(), JsonValue::string("TOL-CUBIC-CRPS-01")),
                ("row_digest".into(), JsonValue::string(row_digest)),
                ("absolute".into(), JsonValue::string(tol_abs)),
            ])),
        ),
    ])
}

#[test]
fn cubic_cdf_crps_evaluates_certified_enclosure_and_contrast_through_daemon() {
    let (mut node, cred) = setup();
    let req = uniform_cubic_req("0.0", "1.0", "0.5", "1e-9");
    let reply = call(&mut node, &cred, req.clone());
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let data = reply.envelope.data();
    assert_eq!(data["mode"], JsonValue::string("cubic_cdf_crps"));
    assert_eq!(data["method"], JsonValue::string("cdf.cubic-bernstein.newton-cotes-7.v1"));
    assert_eq!(data["evaluation"], JsonValue::string("CertifiedCubicCdfQuadrature"));
    assert_eq!(data["tolerance_id"], JsonValue::string("TOL-CUBIC-CRPS-01"));
    let est: f64 = data["estimate"].as_str().unwrap().parse().unwrap();
    let lower: f64 = data["lower"].as_str().unwrap().parse().unwrap();
    let upper: f64 = data["upper"].as_str().unwrap().parse().unwrap();
    let err: f64 = data["absolute_error"].as_str().unwrap().parse().unwrap();
    assert!((est - (1.0 / 12.0)).abs() < 1e-11, "est={est}");
    assert!(lower <= est && est <= upper, "enclosure violated: {lower} <= {est} <= {upper}");
    assert!(err < 1e-11, "err={err}");

    // Certified paired contrast: narrower Uniform(0.25, 0.75) beats wider Uniform(0, 1) at y=0.5.
    let mut sharper = uniform_cubic_req("0.25", "0.75", "0.5", "1e-9");
    sharper.insert("reference".into(), JsonValue::Object(req));
    sharper.insert("threshold".into(), JsonValue::string("0.01"));
    let cmp_reply = call(&mut node, &cred, sharper);
    assert_eq!(cmp_reply.exit, ExitCode::Ok, "{}", cmp_reply.human);
    let cmp = cmp_reply.envelope.data()["contrast"].clone();
    assert_eq!(cmp.get("decision").and_then(JsonValue::as_str), Some("above"));
    let cmp_low: f64 = cmp.get("lower").and_then(JsonValue::as_str).unwrap().parse().unwrap();
    assert!((cmp_low - (1.0 / 24.0)).abs() < 1e-9, "expected ~1/24 improvement, got {cmp_low}");
}

#[test]
fn cubic_cdf_crps_refuses_nonmonotone_controls_bad_tolerance_and_mismatched_outcome() {
    let (mut node, cred) = setup();

    // 1. Non-monotone Bernstein controls -> FPLINE-REF-617.
    let mut bad_mono = uniform_cubic_req("0.0", "1.0", "0.5", "1e-9");
    bad_mono.insert(
        "segments".into(),
        JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("right".into(), JsonValue::string("1.0")),
            (
                "controls".into(),
                JsonValue::Array(vec![
                    JsonValue::string("0.8"),
                    JsonValue::string("0.4"),
                    JsonValue::string("1.0"),
                ]),
            ),
        ]))]),
    );
    let r1 = call(&mut node, &cred, bad_mono);
    assert_eq!(r1.exit, ExitCode::Authorization);
    assert_eq!(r1.envelope.refusal().unwrap().code(), 617);

    // 2. All-zero tolerance row digest -> FPLINE-REF-617.
    let mut zero_tol = uniform_cubic_req("0.0", "1.0", "0.5", "1e-9");
    zero_tol.insert(
        "tolerance".into(),
        JsonValue::Object(BTreeMap::from([
            ("id".into(), JsonValue::string("TOL-CUBIC-CRPS-01")),
            ("row_digest".into(), JsonValue::string("00".repeat(32))),
            ("absolute".into(), JsonValue::string("1e-9")),
        ])),
    );
    let r2 = call(&mut node, &cred, zero_tol);
    assert_eq!(r2.exit, ExitCode::Authorization);
    assert_eq!(r2.envelope.refusal().unwrap().code(), 617);

    // 3. Paired contrast with different observed outcomes -> FPLINE-REF-617.
    let mut diff_obs = uniform_cubic_req("0.25", "0.75", "0.5", "1e-9");
    diff_obs.insert("reference".into(), JsonValue::Object(uniform_cubic_req("0.0", "1.0", "0.6", "1e-9")));
    let r3 = call(&mut node, &cred, diff_obs);
    assert_eq!(r3.exit, ExitCode::Authorization);
    assert_eq!(r3.envelope.refusal().unwrap().code(), 617);
}
