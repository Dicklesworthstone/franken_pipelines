//! BD-104 (`GATE-COUP-04`): End-to-end metamorphic verification across real M0
//! `fpline-tariff`, `fpline-regscreen`, and `fpline-service::ServiceNode` daemon handlers.
#![cfg(feature = "m0")]

#[path = "support/ratebase_closure.rs"]
mod ratebase_closure;
mod gate_inputs;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_money::{BasisDefinition, BasisRow, Ccy, LiqBasis, Price, Unit};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};
use fpline_tariff::ceiling::{CEILING_SCALE, NOTICE_SCALE, next};
use fpline_tariff::{CeilingCents, CeilingOperand, CeilingRules, NoticeMultiplier, SourceIdentity};
use fpline_units::{BasisId, KindAndBasis, Source};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("fpline_svc_meta_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn shadow_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    }
}

fn call(
    node: &mut ServiceNode,
    cred: &SessionCredential,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
    idem_key: Option<&str>,
) -> (ExitCode, JsonValue) {
    let reply = node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 1000,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: idem_key.map(ToOwned::to_owned),
    });
    let line = reply.envelope.encode_line().expect("encode envelope");
    let parsed = json::parse(line.trim_ascii_end()).expect("parse envelope");
    (reply.exit, parsed)
}

#[test]
fn mr_tariff_ceiling_monotonicity_linearity_and_scale_invariance() {
    let basis = BasisRow::new(
        BasisId::new("BASE-BBL-60F-GSV").unwrap(),
        Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Gsv60F),
        Source::new("meta:bbl-basis", hash(b"meta:bbl-basis")).unwrap(),
    )
    .unwrap();
    let mk_prior = |units: i128| {
        let p = Price::new(
            Ccy::Usd,
            units,
            CEILING_SCALE,
            KindAndBasis { kind: "liq_volume", basis: basis.id().clone() },
        )
        .unwrap();
        let cc = CeilingCents::from_price(p, basis.clone()).unwrap();
        CeilingOperand::new(cc, SourceIdentity::new("meta:prior", hash(b"meta:prior")).unwrap())
    };
    let july_2026 = NoticeMultiplier::from_decimal(
        1_014_290,
        NOTICE_SCALE,
        SourceIdentity::new("meta:july2026", hash(b"meta:july2026")).unwrap(),
    )
    .unwrap();
    let rules = CeilingRules::v1();

    // Exact half-way tie witness: 50_000 * 1.014290 = 50_714.500000 -> leaves tie unresolved!
    let tie_res = next(&mk_prior(50_000), &july_2026, &rules).expect("tie witness");
    assert!(tie_res.rounding_tie(), "50_000 * 1.014290 must be detected as an exact half-way tie");

    // Monotonicity: strictly higher non-tie prior ceiling -> strictly non-decreasing next ceiling under positive multiplier.
    let mut prev = 0i128;
    for units in [10_001i128, 13_906, 25_001, 50_001, 100_001] {
        let res = next(&mk_prior(units), &july_2026, &rules).expect("ceiling next");
        let cur = res.single_value().expect("non-tie ceiling").units();
        assert!(cur >= prev, "ceiling monotonicity violated at {units}: {cur} < {prev}");
        prev = cur;
    }

    // Known-change exact linearity (within 1 half-cent rounding quantum = 1 unit at scale 4):
    // next(10 * prior, m) == 10 * next(prior, m) +/- 10 units (at most 10 * 0.5 quantum).
    let base = next(&mk_prior(13_906), &july_2026, &rules)
        .unwrap()
        .single_value()
        .unwrap()
        .units();
    let scaled10 = next(&mk_prior(139_060), &july_2026, &rules)
        .unwrap()
        .single_value()
        .unwrap()
        .units();
    assert!((scaled10 - base * 10).abs() <= 5, "scaled10={scaled10}, base*10={}", base * 10);

    // Exact identity multiplier 1.000000 leaves prior ceiling bit-identical!
    let unity = NoticeMultiplier::from_decimal(
        1_000_000,
        NOTICE_SCALE,
        SourceIdentity::new("meta:unity", hash(b"meta:unity")).unwrap(),
    )
    .unwrap();
    for units in [1i128, 13_906, 999_999] {
        let got = next(&mk_prior(units), &unity, &rules)
            .unwrap()
            .single_value()
            .unwrap()
            .units();
        assert_eq!(got, units, "unity multiplier must be exact identity");
    }
}

#[test]
fn mr1_daemon_gate_rb01_and_rb05_invariant_under_reversed_cell_gate_registration_order() {
    let plan_hex = hash(b"meta-data01-plan-v1").to_hex();
    let child_specs: Vec<(&str, &str, Option<&str>, &str)> = vec![
        ("GATE-DATA-02", "M0", None, "g1"),
        ("KA-RB-01", "nopr", None, "g1"),
        ("KA-RB-01", "final", None, "g2"),
        ("KA-RB-02", "M0/multiplier", None, "g1"),
        ("KA-RB-02", "M0/movement", None, "g2"),
        ("KA-RB-03", "M0", None, "g1"),
        ("KA-RB-04", "M0", None, "g1"),
        ("GATE-RB-04", "M0", None, "g1"),
        ("GATE-STORE-01", "k", None, "g1"),
        ("KA-RB-01R", "M0", None, "g1"),
        ("KA-RB-GAS", "replay", None, "g1"),
        ("GATE-DATA-01", "M0/catalogue", Some(plan_hex.as_str()), "g1"),
        ("GATE-DATA-01", "M0/linkcheck.weekly", Some(plan_hex.as_str()), "g2"),
        ("GATE-SEC-01", "M0", None, "g1"),
        ("GATE-WORD-01", "M0", None, "g1"),
        ("GATE-QST-01", "M0", None, "g1"),
    ];

    let run_order = |tag: &str, specs: &[(&str, &str, Option<&str>, &str)]| -> (JsonValue, JsonValue) {
        let dir = temp_dir(tag);
        let input = gate_inputs::seed(&dir);
        let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), [9u8; 32], None)
            .expect("open node");
        let ci = node.sessions_mut().issue(
            "ci-meta",
            BTreeSet::from([
                ServiceRoleCap::CiGateRunner,
                ServiceRoleCap::FilingWrite,
                ServiceRoleCap::PublicRead,
            ]),
            CallerSurface::Agent,
            "fplined",
            1000,
        );
        let (ex_ing, env_ing) = call(
            &mut node,
            &ci,
            "filing.ingest",
            BTreeMap::from([
                ("fact_id".into(), JsonValue::string("ff_meta_seed")),
                ("company_id".into(), JsonValue::string("C001060")),
                ("form_kind".into(), JsonValue::string("Form6")),
                ("report_year".into(), JsonValue::unsigned(2025)),
                ("schedule".into(), JsonValue::string("p700")),
                ("line_code".into(), JsonValue::string("11")),
                ("amount_unit".into(), JsonValue::string("bbl")),
                ("amount_mantissa".into(), JsonValue::string("1000")),
                ("amount_scale".into(), JsonValue::unsigned(0)),
            ]),
            Some("fpline1:sho.deplocal.1:fil:C001060:ff_meta_seed:FY2025:g0"),
        );
        assert_eq!(ex_ing, ExitCode::Ok, "{env_ing:?}");
        let cut_anc = env_ing
            .get("anchor")
            .and_then(JsonValue::as_str)
            .expect("anchor minted by filing.ingest")
            .to_owned();
        for &(gid, stg, plan, gen_s) in specs {
            let key = format!("fpline1:sho.deplocal.1:gate:{gid}:M0:NT:{gen_s}");
            let mut a = BTreeMap::from([
                ("input_digests".into(), JsonValue::Array(vec![JsonValue::string(input.content_digest.to_hex())])),
                ("gate_id".into(), JsonValue::string(gid)),
                ("stage".into(), JsonValue::string(stg)),
                ("outcome".into(), JsonValue::string("PASS")),
                ("subject".into(), JsonValue::string("M0")),
                ("commit".into(), JsonValue::string("meta104")),
                ("anchor".into(), JsonValue::string(&cut_anc)),
            ]);
            if let Some(p) = plan {
                a.insert("catalogue_plan_digest".into(), JsonValue::string(p));
            }
            let (ex, env) = call(&mut node, &ci, "gate.register", a, Some(&key));
            assert_eq!(ex, ExitCode::Ok, "{gid}/{stg}: {env:?}");
        }
        let (ex1, env1) = call(
            &mut node,
            &ci,
            "gate.run",
            BTreeMap::from([
                ("gate_id".into(), JsonValue::string("GATE-RB-01")),
                ("anchor".into(), JsonValue::string(&cut_anc)),
                ("commit".into(), JsonValue::string("meta104")),
            ]),
            None,
        );
        assert_eq!(ex1, ExitCode::Ok, "{env1:?}");
        let count = ratebase_closure::install(&mut node, "meta104");
        let (ex5, env5) = call(
            &mut node,
            &ci,
            "gate.run",
            ratebase_closure::checked_release(BTreeMap::from([
                ("gate_id".into(), JsonValue::string("GATE-RB-05")),
                ("release".into(), JsonValue::string("rel-meta-01")),
                ("anchor".into(), JsonValue::string(&cut_anc)),
                ("commit".into(), JsonValue::string("meta104")),
            ]), count),
            None,
        );
        assert_eq!(ex5, ExitCode::Ok, "{env5:?}");
        (
            env1.get("data").cloned().expect("rb01 data"),
            env5.get("data").cloned().expect("rb05 data"),
        )
    };

    let (rb1_fwd, rb5_fwd) = run_order("fwd", &child_specs);
    let mut rev_specs = child_specs.clone();
    rev_specs.reverse();
    let (rb1_rev, rb5_rev) = run_order("rev", &rev_specs);

    assert_eq!(rb1_fwd.get("disposition"), Some(&JsonValue::string("PASS")));
    assert_eq!(rb1_fwd.get("disposition"), rb1_rev.get("disposition"));
    assert_eq!(rb1_fwd.get("acceptance_permitted"), rb1_rev.get("acceptance_permitted"));
    assert_eq!(rb5_fwd.get("outcome"), Some(&JsonValue::string("PASS")));
    assert_eq!(rb5_fwd.get("publishable"), Some(&JsonValue::Bool(true)));
    assert_eq!(rb5_fwd.get("outcome"), rb5_rev.get("outcome"));
    assert_eq!(rb5_fwd.get("publishable"), rb5_rev.get("publishable"));
    assert_eq!(rb5_fwd.get("capabilities"), rb5_rev.get("capabilities"));
}
