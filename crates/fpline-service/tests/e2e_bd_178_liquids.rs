//! BD-178, Batch. The installed CLI examples run against a live daemon, the
//! answers match figures worked by hand from the plan's filed terms, and a
//! prepared apportionment or cycle survives withdrawal, replacement and restart.
#![cfg(all(unix, feature = "m1"))]
#![forbid(unsafe_code)]

use fpline_core::{WorldId, hash::hash};
use fpline_envelope::{Envelope, ExitCode, JsonValue as J, json, validate_ndjson};
use fpline_ledger::ContextId;
use fpline_registry::{Registry, Rows};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
};
use fpline_time::Month;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const PLAN: &str = include_str!("../../../fixtures/batch/liquids_plan_v1.json");
const VERBS: &str = include_str!("../../fpline-cli/catalog/verbs.toml");
const OUTPUTS: &[u8] = include_bytes!("../../fpline-cli/catalog/outputs.json");
const CHECK: &[u8] = include_bytes!("../../fpline-cli/catalog/check.schema.json");
const WORLD: &str = "sim.wabcdef.0123abcd";
const READS: [&str; 4] = [
    "batch.apportionment.show",
    "batch.linefill.show",
    "batch.position.show",
    "batch.qbank.show",
];

fn directory(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    // A worker's own temporary folder is so deep that a socket inside it exceeds Linux's path limit.
    let p = PathBuf::from("/tmp").join(format!("liq-{label}-{}-{stamp}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
    p
}

fn node(world: &str) -> ServiceNode {
    ServiceNode::open(
        ProcessRole::Daemon,
        &directory("node"),
        WorldId::parse(world).unwrap(),
        *hash(b"liquids host").as_bytes(),
        None,
    )
    .unwrap()
}

fn ask(
    node: &mut ServiceNode,
    role: ServiceRoleCap,
    verb: &str,
    args: &[(&str, J)],
) -> ServiceReply {
    send(node, "reader", &[role], verb, args, None)
}

fn send(
    node: &mut ServiceNode,
    who: &str,
    roles: &[ServiceRoleCap],
    verb: &str,
    args: &[(&str, J)],
    key: Option<&str>,
) -> ServiceReply {
    let credential = node.sessions_mut().issue(
        who,
        roles.iter().copied().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    node.dispatch(ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        idempotency_key: key.map(str::to_owned),
    })
}

fn installed(plan: &str) -> ServiceNode {
    let mut n = node(WORLD);
    n.install_liquids_plan(plan.as_bytes(), hash(plan.as_bytes()))
        .unwrap();
    n
}

fn at<'a>(root: &'a J, path: &str) -> &'a J {
    path.split('/').fold(root, |j, key| match j {
        J::Array(rows) => &rows[key.parse::<usize>().unwrap()],
        _ => j.get(key).expect(path),
    })
}

fn expect(root: &J, rows: &[(&str, &str)]) {
    for (path, want) in rows {
        let seen = match at(root, path) {
            J::String(s) | J::Number(s) => s.clone(),
            J::Bool(b) => b.to_string(),
            J::Null => "null".into(),
            J::Array(_) | J::Object(_) => "not a scalar".into(),
        };
        assert_eq!(&seen, want, "{path}");
    }
}

fn answer(n: &mut ServiceNode, verb: &str, args: &[(&str, J)]) -> J {
    let r = ask(n, ServiceRoleCap::OperatorRead, verb, args);
    assert_eq!(r.exit, ExitCode::Ok, "{verb}: {}", r.human);
    J::Object(r.envelope.data().clone())
}

#[test]
fn awards_positions_settlements_and_title_match_hand_calculations() {
    let mut n = installed(PLAN);
    let s = J::string;

    // Capacity 3,000,000. The new-shipper pool is 300,000 with a 75,000 cap, so
    // dogwood takes 75,000 and elm its full 50,000. The unused 175,000 joins the
    // regular pool. Birch tenders less than its 30% share, which leaves
    // 2,175,000 for ash and cedar to split 6 to 1 on history.
    let a = answer(
        &mut n,
        "batch.apportionment.show",
        &[("seg", s("SEG-1")), ("month", s("2027-03"))],
    );
    expect(
        &a,
        &[
            ("shippers/0/shipper", "ship_ash"),
            ("shippers/0/awarded_bbl/exact", "13050000/7"),
            ("shippers/0/awarded_bbl/decimal", "1864285.71"),
            ("shippers/0/limited_by", "SEG-1"),
            ("shippers/1/awarded_bbl/exact", "700000"),
            ("shippers/1/limited_by", "null"),
            ("shippers/2/awarded_bbl/exact", "2175000/7"),
            ("shippers/2/verified", "false"),
            ("shippers/3/status", "new"),
            ("shippers/3/awarded_bbl/exact", "75000"),
            ("shippers/4/awarded_bbl/exact", "50000"),
            // 400,000 submitted, none verified. Nothing is tendered or awarded.
            ("shippers/5/submitted_bbl/exact", "400000"),
            ("shippers/5/tendered_bbl/exact", "0"),
            ("shippers/5/awarded_bbl/exact", "0"),
            ("tendered_bbl/exact", "3450000"),
            ("awarded_bbl/exact", "3000000"),
            ("cut_fraction/exact", "3/23"),
            ("identity_swap_passed", "true"),
            ("prepared", "false"),
            ("binding", "false"),
        ],
    );
    let open = answer(
        &mut n,
        "batch.apportionment.show",
        &[("seg", s("SEG-1")), ("month", s("2027-04"))],
    );
    expect(
        &open,
        &[
            ("awarded_bbl/exact", "2650000"),
            ("cut_fraction/exact", "0"),
        ],
    );

    // 23.25 inches holds 2,772.6158 bbl/mile. At 10,000 bbl/h the head covers
    // 43.2804 miles in twelve hours and 27,720 bbl trail 9.9978 miles behind.
    let p = answer(
        &mut n,
        "batch.position.show",
        &[("batch_id", s("btch_m1_001"))],
    );
    expect(
        &p,
        &[
            ("head_mile/decimal", "43.2804"),
            ("tail_mile/decimal", "33.2826"),
            ("transit_hours/decimal", "27.7262"),
            ("eta_unix_secs", "1803959014"),
            ("eta_utc", "2027-03-02T03:43:34Z"),
            ("state", "in_transit"),
        ],
    );
    for (when, state) in [
        (1_803_859_199, "not_tendered"),
        (1_803_859_200, "in_transit"),
        (1_803_959_015, "arriving"),
        (1_803_969_814, "arrived"),
    ] {
        let p = answer(
            &mut n,
            "batch.position.show",
            &[
                ("batch_id", s("btch_m1_001")),
                ("at_unix_secs", J::unsigned(when)),
            ],
        );
        expect(&p, &[("state", state)]);
    }

    // 1,000 bbl at 800 kg/m3 and no sulfur meets 1,000 bbl at 1,000 kg/m3 and 2%.
    // The blend is 1/90 sulfur by mass. At -$0.50/bbl per 1% it nets +$1000/9.
    // Tender masses are stored to 1e-6 kg, so compare the published decimals.
    let q = answer(&mut n, "batch.qbank.show", &[("month", s("2027-03"))]);
    expect(
        &q,
        &[
            ("blend/sulfur_mass_fraction/decimal", "0.011111"),
            ("blend/density_kg_m3/decimal", "900.00"),
            ("blend/api_gravity/decimal", "25.57"),
            ("entries/0/adjustment_minor", "55556"),
            ("entries/1/adjustment_minor", "-44444"),
            ("net/decimal", "111.111111"),
            ("net_minor", "11111"),
            ("entries_net_minor", "11112"),
            ("residual/holder", "RES-QB-1"),
        ],
    );
    let even = answer(&mut n, "batch.qbank.show", &[("month", s("2027-04"))]);
    expect(
        &even,
        &[
            ("entries/0/adjustment_minor", "37500"),
            ("entries/0/supersedes_assay", "asy_0401"),
            ("entries/1/adjustment_minor", "-37500"),
            ("net_minor", "0"),
        ],
    );

    // The carrier has custody of every lot. Ash still owns its 110,905 bbl.
    let l = answer(&mut n, "batch.linefill.show", &[("shipper", s("ship_ash"))]);
    expect(
        &l,
        &[
            ("matching_bbl/exact", "110905"),
            ("segments/0/pipe_bbl/exact", "277262"),
            ("segments/0/title_bbl/shipper:ship_ash/exact", "110905"),
            ("segments/0/title_bbl/carrier:car_prairie/exact", "124768"),
            ("segments/0/title_bbl/jv:jv_hardisty/exact", "41589"),
            ("segments/0/lots/0/custodian", "car_prairie"),
            ("segments/0/lots/0/owner_class", "shipper"),
            (
                "segments/0/lots/0/return_obligation/exit_date",
                "2027-09-30",
            ),
            (
                "segments/0/lots/0/return_obligation/return_bbl/exact",
                "110905",
            ),
            ("segments/0/rate_base_treatment_asserted", "false"),
        ],
    );
    let all = answer(&mut n, "batch.linefill.show", &[]);
    expect(
        &all,
        &[
            ("matching_bbl/exact", "508867"), // 277,262 + 226,605 + 5,000 of heel
            ("segments/1/required_bbl/exact", "231605"),
            ("segments/1/lots/1/holders/1", "ship_cedar"),
        ],
    );
}

#[test]
fn adverse_plans_keep_their_registered_refusals() {
    let month = [("month", J::string("2027-03"))];
    let proration = [("seg", J::string("SEG-1")), ("month", J::string("2027-03"))];
    type Fault<'a> = (&'a str, &'a str, &'a str, &'a [(&'a str, J)], u16);
    let faults: [Fault<'_>; 7] = [
        // One barrel too many. Custody must not absorb the difference.
        (
            r#""quantity_bbl": "110905""#,
            r#""quantity_bbl": "110906""#,
            READS[1],
            &[],
            102,
        ),
        (
            r#""rate_base_treatment": false"#,
            r#""rate_base_treatment": true"#,
            READS[1],
            &[],
            764,
        ),
        (
            r#""tariff_cap_bbl": null"#,
            r#""tariff_cap_bbl": "110904""#,
            READS[1],
            &[],
            764,
        ),
        (
            r#""rate_on_file": true"#,
            r#""rate_on_file": false"#,
            READS[0],
            &proration,
            767,
        ),
        (
            r#""committed": false"#,
            r#""committed": true"#,
            READS[0],
            &proration,
            767,
        ),
        // A US tariff cannot carry a Canadian nomination.
        (
            "\"agreement\": null,\n     \"jurisdiction\": \"ICA-oil\"",
            "\"agreement\": null,\n     \"jurisdiction\": \"CER-oil\"",
            READS[0],
            &proration,
            767,
        ),
        // The residual is real money, so a bank that names no holder refuses.
        (
            "\"kind\": \"residual_key\",\n    \"key\": \"RES-QB-1\",\n    \"clause\": \"ITEM-20-D\"",
            "\"kind\": \"undeclared\"",
            READS[3],
            &month,
            155,
        ),
    ];
    for (from, to, verb, args, code) in faults {
        assert!(PLAN.contains(from), "{from}");
        let mut n = installed(&PLAN.replacen(from, to, 1));
        let r = ask(&mut n, ServiceRoleCap::OperatorRead, verb, args);
        let refusal = r.envelope.refusal().expect(to);
        assert_eq!(
            (refusal.code(), r.exit),
            (code, ExitCode::DomainLaw),
            "{to}"
        );
        for absent in ["shippers", "entries", "segments", "net"] {
            assert!(
                !r.envelope.data().contains_key(absent),
                "{to} leaked {absent}"
            );
        }
    }
}

#[test]
fn a_plan_is_pinned_to_its_world_and_hidden_from_public_readers() {
    let pin = hash(PLAN.as_bytes());
    assert!(
        node("sho.deplocal.1")
            .install_liquids_plan(PLAN.as_bytes(), pin)
            .is_err()
    );
    let mut n = node(WORLD);
    let missing = ask(
        &mut n,
        ServiceRoleCap::OperatorRead,
        READS[3],
        &[("month", J::string("2027-03"))],
    );
    assert_eq!(
        missing.envelope.refusal().unwrap().title(),
        "NoClaimInDomain"
    );
    assert!(missing.envelope.refusal().unwrap().why().starts_with("MissingLiquidsPlan: "));
    assert!(
        n.install_liquids_plan(PLAN.as_bytes(), hash(b"another file"))
            .is_err()
    );
    for (from, to) in [
        // A batch, tariff month or title table on a line the plan does not have.
        ("\"segment\": \"SEG-2\"", "\"segment\": \"SEG-9\""),
        // Two assays for one shipper would overwrite a settlement entry.
        (
            "\"shipper\": \"ship_birch\",\n     \"assay\"",
            "\"shipper\": \"ship_ash\",\n     \"assay\"",
        ),
        ("\"lnm_0302\"", "\"lnm_0301\""),
        ("\"month\": \"2027-04\"", "\"month\": \"2027-4\""),
        ("\"2027-09-30\"", "\"2027-09-31\""),
        (
            "\"flow_bbl_per_hour\": \"10000\"",
            "\"flow_bbl_per_hour\": 10000",
        ),
        ("\"clock_unix_secs\"", "\"clock\""),
        // A cycle on a line the plan does not have, and two for one month.
        (
            "\"segment\": \"SEG-2\",\n   \"period\"",
            "\"segment\": \"SEG-9\",\n   \"period\"",
        ),
        (
            "\"segment\": \"SEG-2\",\n   \"period\"",
            "\"segment\": \"SEG-1\",\n   \"period\"",
        ),
        // A cycle that closes as it opens.
        (
            "\"tenders_close_unix_secs\": 1806537600",
            "\"tenders_close_unix_secs\": 1803859200",
        ),
    ] {
        assert!(PLAN.contains(from), "{from}");
        let bad = PLAN.replacen(from, to, 1);
        assert!(
            n.install_liquids_plan(bad.as_bytes(), hash(bad.as_bytes()))
                .is_err(),
            "{to}"
        );
    }
    n.install_liquids_plan(PLAN.as_bytes(), pin).unwrap();
    assert!(n.install_liquids_plan(PLAN.as_bytes(), pin).is_err());

    let month = ("month", J::string("2027-03"));
    let public = ask(
        &mut n,
        ServiceRoleCap::PublicRead,
        READS[3],
        std::slice::from_ref(&month),
    );
    assert_eq!(public.exit, ExitCode::Authorization);
    assert!(!public.envelope.data().contains_key("entries"));
    let override_attempt = [month, ("net_minor", J::string("0"))];
    let r = ask(
        &mut n,
        ServiceRoleCap::OperatorRead,
        READS[3],
        &override_attempt,
    );
    assert_eq!(
        (r.exit, r.envelope.refusal().unwrap().code()),
        (ExitCode::Usage, 201)
    );
}

fn march(segment: &str, month: &'static str) -> [(&'static str, J); 2] {
    [("seg", J::string(segment)), (month, J::string("2027-03"))]
}

fn key(family: &str, segment: &str, generation: u32) -> String {
    format!("fpline1:{WORLD}:{family}:SYS-LIQ-1:{segment}:NM2027-03:g{generation}")
}

fn post_head(n: &ServiceNode) -> u64 {
    n.ledger().head(ContextId::CellPost).seq
}

fn code(r: &ServiceReply) -> (u16, ExitCode) {
    (r.envelope.refusal().expect(&r.human).code(), r.exit)
}

fn data(r: &ServiceReply) -> J {
    assert_eq!(
        r.exit,
        ExitCode::Ok,
        "{}: {:?}",
        r.human,
        r.envelope.refusal()
    );
    J::Object(r.envelope.data().clone())
}

#[test]
fn a_prepared_apportionment_is_withdrawn_replaced_and_kept_across_a_restart() {
    const PREPARE: &str = "batch.apportionment.prepare";
    let desk = [ServiceRoleCap::OperatorRead, ServiceRoleCap::Scheduler];
    let dir = directory("records");
    let open = |plan: &str| {
        let world = WorldId::parse(WORLD).unwrap();
        let seed = *hash(b"liquids host").as_bytes();
        let mut n = ServiceNode::open(ProcessRole::Daemon, &dir, world, seed, None).unwrap();
        let installed = n.install_liquids_plan(plan.as_bytes(), hash(plan.as_bytes()));
        (n, installed)
    };
    let (mut n, plan) = open(PLAN);
    plan.unwrap();
    let ask_for = march("SEG-1", "month");
    let show = |n: &mut ServiceNode, who: &str| {
        data(&send(
            n,
            who,
            &desk,
            READS[0],
            &march("SEG-1", "month"),
            None,
        ))
    };
    let before = show(&mut n, "desk");
    expect(&before, &[("prepared", "false"), ("effect_id", "null")]);

    // None of these may leave a record.
    let g0 = key("apr", "SEG-1", 0);
    let month = Month::new(2027, 3).unwrap();
    assert_eq!(
        g0,
        fpline_batch::apportionment_effect_key("wabcdef", "0123abcd", "SYS-LIQ-1", "SEG-1", month)
    );
    let empty = post_head(&n);
    let reader = [ServiceRoleCap::OperatorRead];
    for (roles, supplied, want) in [
        (
            &reader[..],
            Some(g0.clone()),
            (306, ExitCode::Authorization),
        ),
        (&desk[..], None, (201, ExitCode::Usage)),
        (
            &desk[..],
            Some(key("cyc", "SEG-1", 0)),
            (201, ExitCode::Usage),
        ),
        (
            &desk[..],
            Some(key("apr", "SEG-2", 0)),
            (103, ExitCode::DomainLaw),
        ),
        (
            &desk[..],
            Some(key("apr", "SEG-1", 1)),
            (561, ExitCode::Conflict),
        ),
        (
            &desk[..],
            Some(g0.replace(WORLD, "sim.wabcdeg.0123abcd")),
            (305, ExitCode::Authorization),
        ),
    ] {
        let r = send(
            &mut n,
            "desk",
            roles,
            PREPARE,
            &ask_for,
            supplied.as_deref(),
        );
        assert_eq!(code(&r), want, "{supplied:?}");
    }
    let mut dictated = ask_for.to_vec();
    dictated.push(("awarded_bbl", J::string("3000001")));
    let r = send(&mut n, "desk", &desk, PREPARE, &dictated, Some(&g0));
    assert_eq!(code(&r), (201, ExitCode::Usage));
    let check = send(
        &mut n,
        "desk",
        &desk,
        "batch.apportionment.check",
        &ask_for,
        Some(&g0),
    );
    let check = data(&check);
    expect(
        &check,
        &[
            ("ready", "true"),
            ("status", "checked"),
            ("owning_prepare", PREPARE),
        ],
    );
    let wrong = key("apr", "SEG-2", 0);
    let refused = send(
        &mut n,
        "desk",
        &desk,
        "batch.apportionment.check",
        &ask_for,
        Some(&wrong),
    );
    let refused = data(&refused);
    expect(
        &refused,
        &[
            ("ready", "false"),
            ("preconditions/0/code", "FPLINE-REF-103"),
        ],
    );
    assert!(refused.get("shippers").is_none());
    assert_eq!(post_head(&n), empty);

    let made = data(&send(&mut n, "desk", &desk, PREPARE, &ask_for, Some(&g0)));
    expect(
        &made,
        &[
            ("status", "prepared"),
            ("slot", "apr:SYS-LIQ-1:SEG-1:NM2027-03"),
            ("awarded_bbl/exact", "3000000"),
            ("shippers/0/awarded_bbl/exact", "13050000/7"),
            ("issued", "false"),
            ("posted", "false"),
        ],
    );
    for same in ["shippers", "result_digest", "plan_digest"] {
        assert_eq!(at(&made, same), at(&before, same), "{same}");
        assert_eq!(at(&made, same), at(&check, same), "{same}");
    }
    assert_eq!(post_head(&n), empty + 1);
    let first = at(&made, "effect_id").as_str().unwrap();

    // The same request returns the original record. Another request cannot take its key.
    let again = data(&send(&mut n, "desk", &desk, PREPARE, &ask_for, Some(&g0)));
    expect(
        &again,
        &[("status", "already_prepared"), ("effect_id", first)],
    );
    let april = [("seg", J::string("SEG-1")), ("month", J::string("2027-04"))];
    let r = send(&mut n, "desk", &desk, PREPARE, &april, Some(&g0));
    assert_eq!(code(&r), (560, ExitCode::Conflict));
    // A second scheduler neither replaces it nor learns of it.
    let r = send(&mut n, "other", &desk, PREPARE, &ask_for, Some(&g0));
    assert_eq!(code(&r), (201, ExitCode::Usage));
    expect(
        &show(&mut n, "other"),
        &[("prepared", "false"), ("effect_id", "null")],
    );
    expect(
        &show(&mut n, "desk"),
        &[("prepared", "true"), ("effect_id", first)],
    );
    assert_eq!(post_head(&n), empty + 1);

    let gone = send(
        &mut n,
        "desk",
        &desk,
        "effect.withdraw",
        &[
            ("target", J::string(first)),
            ("expect_digest", at(&made, "effect_digest").clone()),
        ],
        Some(&format!("fpline1:{WORLD}:withdraw:SYS-LIQ-1:{first}:NT:g0")),
    );
    expect(&data(&gone), &[("status", "withdrawn")]);
    expect(&show(&mut n, "desk"), &[("prepared", "false")]);
    let g1 = key("apr", "SEG-1", 1);
    let r = send(&mut n, "desk", &desk, PREPARE, &ask_for, Some(&g1));
    assert_eq!(code(&r), (561, ExitCode::Conflict));
    let mut next = ask_for.to_vec();
    next.push(("supersede", J::string(&g0)));
    let next = data(&send(&mut n, "desk", &desk, PREPARE, &next, Some(&g1)));
    expect(
        &next,
        &[("status", "prepared"), ("supersedes_effect", first)],
    );
    let second = at(&next, "effect_id").as_str().unwrap();
    assert_ne!(first, second);
    let head = post_head(&n);
    drop(n);

    // The restarted service rebuilds the same docket from the ledger.
    let (mut n, plan) = open(PLAN);
    plan.unwrap();
    assert_eq!(post_head(&n), head);
    expect(
        &show(&mut n, "desk"),
        &[("prepared", "true"), ("effect_id", second)],
    );
    let waiting = [
        ("awaiting_release", J::Bool(true)),
        ("family", J::string("apr")),
    ];
    let list = data(&send(&mut n, "desk", &desk, "effect.list", &waiting, None));
    expect(
        &list,
        &[
            ("count", "1"),
            ("families/apr/0/effect_id", second),
            ("families/apr/0/generation", "1"),
            ("families/apr/0/role_required", "scheduler"),
            ("families/apr/0/witness_stale", "false"),
        ],
    );
    // Public obligations are read from the same ledger context.
    let public = [ServiceRoleCap::PublicRead];
    data(&send(
        &mut n,
        "public",
        &public,
        "obligation.list",
        &[],
        None,
    ));
    drop(n);

    // Records of one plan cannot be read against another.
    let (_, other) = open(&PLAN.replacen("\"3000000\"", "\"3000001\"", 1));
    assert!(other.unwrap_err().contains("another liquids plan"));
}

#[test]
fn a_prepared_cycle_holds_every_tender_in_the_filed_grade_order() {
    const PREPARE: &str = "batch.cycle.prepare";
    let desk = [ServiceRoleCap::Scheduler];
    let prepare = |plan: &str, args: &[(&str, J)], key: &str| {
        let mut n = installed(plan);
        let empty = post_head(&n);
        let r = send(&mut n, "desk", &desk, PREPARE, args, Some(key));
        assert_eq!(post_head(&n) - empty, u64::from(r.exit == ExitCode::Ok));
        r
    };
    let g0 = key("cyc", "SEG-1", 0);
    // MSW goes first although the WCS batch was tendered a day earlier. The
    // fifth batch was tendered the second the cycle closed, so it is not in it.
    let made = data(&prepare(PLAN, &march("SEG-1", "period"), &g0));
    expect(
        &made,
        &[
            ("cycle", "cyc_2027_03_1"),
            ("slot", "cyc:SYS-LIQ-1:SEG-1:NM2027-03"),
            ("grades/0/grade", "MSW"),
            ("grades/1/minimum_bbl/exact", "25000"),
            ("batches/0/batch", "btch_m1_003"),
            ("batches/0/sequence", "1"),
            ("batches/1/batch", "btch_m1_001"),
            ("batches/1/tendered_unix_secs", "1803859200"),
            ("batches/2/batch", "btch_m1_004"),
            ("batches/2/shipper", "ship_cedar"),
            // 18,000 + 27,720 + 30,000
            ("total_bbl/exact", "75720"),
            ("status", "prepared"),
        ],
    );
    let J::Array(batches) = at(&made, "batches") else {
        panic!("batches is a list")
    };
    assert_eq!(batches.len(), 3);

    let third = "\"shipper\": \"ship_cedar\",\n   \"grade\": \"WCS\"";
    for (from, to, want) in [
        // 27,720 bbl is under this filed minimum.
        (
            "\"minimum_bbl\": \"25000\"",
            "\"minimum_bbl\": \"27721\"",
            (763, ExitCode::DomainLaw),
        ),
        // A grade the filed sequence does not carry.
        (
            third,
            "\"shipper\": \"ship_cedar\",\n   \"grade\": \"HVY\"",
            (763, ExitCode::DomainLaw),
        ),
        // One grade in two places leaves the order undecided.
        (
            "\"grade\": \"WCS\",\n     \"minimum_bbl\"",
            "\"grade\": \"MSW\",\n     \"minimum_bbl\"",
            (201, ExitCode::DomainLaw),
        ),
    ] {
        assert!(PLAN.contains(from), "{from}");
        let plan = PLAN.replacen(from, to, 1);
        let r = prepare(&plan, &march("SEG-1", "period"), &g0);
        assert_eq!(code(&r), want, "{to}");
        assert!(!r.envelope.data().contains_key("batches"));
    }
    // SEG-2's only batch now arrives as its cycle closes, which leaves nothing to pump.
    let late = PLAN.replacen("1803945600", "1806537600", 1);
    let r = prepare(&late, &march("SEG-2", "period"), &key("cyc", "SEG-2", 0));
    assert_eq!(r.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(r.envelope.refusal().unwrap().why().starts_with("EmptyCycle: "), "{}", r.human);
    // A plan written before cycles were served still installs, and has none to prepare.
    let J::Object(mut older) = json::parse(PLAN.as_bytes()).unwrap() else {
        panic!("the plan is an object")
    };
    assert!(older.remove("cycles").is_some());
    let older = String::from_utf8(json::encode(&J::Object(older)).unwrap()).unwrap();
    let r = prepare(&older, &march("SEG-1", "period"), &g0);
    assert_eq!(r.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(r.envelope.refusal().unwrap().why().starts_with("MissingCycle: "), "{}", r.human);

    // Outside a simulation there is no release path, so nothing is prepared.
    let world = "sho.deplocal.1";
    let mut n = node(world);
    let plan = PLAN.replace(WORLD, world);
    n.install_liquids_plan(plan.as_bytes(), hash(plan.as_bytes()))
        .unwrap();
    assert!(!n.has_simulated_liquids());
    let shadow = g0.replace(WORLD, world);
    let r = send(
        &mut n,
        "desk",
        &desk,
        PREPARE,
        &march("SEG-1", "period"),
        Some(&shadow),
    );
    assert_eq!(code(&r), (305, ExitCode::Authorization));
}

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The catalog's schema subset, minus string patterns. Unlike JSON Schema it
/// also rejects a field the schema does not describe.
fn conforms(root: &J, schema: &J, v: &J, path: &str) {
    if let Some(name) = schema.get("$ref").and_then(J::as_str) {
        let key = name.strip_prefix("#/$defs/").unwrap();
        return conforms(root, root.get("$defs").unwrap().get(key).unwrap(), v, path);
    }
    if let Some(J::Array(arms)) = schema.get("anyOf") {
        let nullable = matches!(v, J::Null);
        let null_arm = |a: &&J| a.get("type").and_then(J::as_str) == Some("null");
        let arm = arms.iter().find(|a| null_arm(a) == nullable).unwrap();
        return conforms(root, arm, v, path);
    }
    if let Some(want) = schema.get("const") {
        return assert_eq!(v, want, "{path}");
    }
    if let Some(J::Array(allowed)) = schema.get("enum") {
        return assert!(allowed.contains(v), "{path} is {v:?}");
    }
    let kind = match v {
        J::Null => "null",
        J::Bool(_) => "boolean",
        J::Number(_) => "integer",
        J::String(_) => "string",
        J::Array(_) => "array",
        J::Object(_) => "object",
    };
    let typed = match schema.get("type").unwrap() {
        J::Array(kinds) => kinds.contains(&J::string(kind)),
        one => one.as_str() == Some(kind),
    };
    assert!(typed, "{path} is a {kind}");
    match v {
        J::Array(rows) => {
            for (i, row) in rows.iter().enumerate() {
                conforms(
                    root,
                    schema.get("items").unwrap(),
                    row,
                    &format!("{path}/{i}"),
                );
            }
        }
        J::Object(map) => {
            if let Some(J::Array(keys)) = schema.get("required") {
                for k in keys {
                    assert!(map.contains_key(k.as_str().unwrap()), "{path} lacks {k:?}");
                }
            }
            for (k, field) in map {
                let here = format!("{path}/{k}");
                let rule = schema
                    .get("properties")
                    .and_then(|p| p.get(k))
                    .or_else(|| schema.get("additionalProperties"))
                    .expect(&here);
                conforms(root, rule, field, &here);
            }
        }
        _ => {}
    }
}

fn run(cli: &Path, dir: &Path, words: &[String]) -> (Option<i32>, Envelope) {
    let out = Command::new(cli)
        .args(words)
        .arg("--socket")
        .arg(dir.join("s"))
        .arg("--credential-file")
        .arg(dir.join("cred.json"))
        .arg("--json")
        .output()
        .unwrap();
    let shown = format!(
        "{words:?}\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let envelope = validate_ndjson(&out.stdout).expect(&shown);
    (out.status.code(), envelope)
}

#[test]
fn every_installed_example_runs_through_the_cli_and_matches_its_schema() {
    let fplined = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| fplined.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate FPLINE_BIN");
    let dir = directory("cli");
    let plan = dir.join("plan.json");
    fs::write(&plan, PLAN).unwrap();
    let mut daemon = Daemon(
        Command::new(fplined)
            .args(["--role", "daemon", "--simulation-world", WORLD])
            .arg("--data-dir")
            .arg(dir.join("data"))
            .arg("--socket")
            .arg(dir.join("s"))
            .arg("--credential-out")
            .arg(dir.join("cred.json"))
            .arg("--liquids-plan")
            .arg(&plan)
            .arg(hash(PLAN.as_bytes()).to_hex())
            .stdout(Stdio::null())
            .stderr(fs::File::create(dir.join("daemon.log")).unwrap())
            .spawn()
            .unwrap(),
    );
    let log = || fs::read_to_string(dir.join("daemon.log")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while !dir.join("s").exists() {
        assert!(daemon.0.try_wait().unwrap().is_none(), "{}", log());
        assert!(Instant::now() < deadline, "no socket: {}", log());
        std::thread::sleep(Duration::from_millis(25));
    }

    let schemas = json::parse(OUTPUTS).unwrap();
    let check = json::parse(CHECK).unwrap();
    let registry = Registry::load("offline-verbs.toml", VERBS).unwrap();
    let rows = match registry.rows() {
        Rows::Verbs(rows) => rows.as_slice(),
        _ => &[],
    };
    let rows: BTreeMap<_, _> = rows
        .iter()
        .filter(|r| r.id.starts_with("batch."))
        .map(|r| (r.id.as_str(), r))
        .collect();
    let mut verbs = READS.to_vec();
    verbs.extend([
        "batch.apportionment.check",
        "batch.apportionment.prepare",
        "batch.cycle.check",
        "batch.cycle.prepare",
    ]);
    verbs.sort_unstable();
    assert_eq!(rows.keys().copied().collect::<Vec<_>>(), verbs);
    let mut digests = BTreeSet::new();
    for (id, row) in rows {
        for example in &row.examples {
            let (code, envelope) = run(&cli, &dir, &example.argv[1..]);
            assert_eq!(
                code,
                Some(0),
                "{:?}: {:?}",
                example.argv,
                envelope.refusal()
            );
            assert_eq!(envelope.verb(), id);
            let data = J::Object(envelope.data().clone());
            if let Some(noun) = id.strip_suffix(".check") {
                // The shared check fields, then what the preparation would record.
                expect(&data, &[("ready", "true"), ("status", "checked")]);
                let record = schemas.get(&format!("{noun}.prepare")).unwrap();
                let (shared, mut own): (BTreeMap<_, _>, BTreeMap<_, _>) = envelope
                    .data()
                    .clone()
                    .into_iter()
                    .partition(|(k, _)| check.get("properties").unwrap().get(k).is_some());
                conforms(&check, &check, &J::Object(shared), id);
                own.remove("status");
                for (k, v) in &own {
                    let here = format!("{id}/{k}");
                    let rule = record.get("properties").and_then(|p| p.get(k));
                    conforms(record, rule.expect(&here), v, &here);
                }
                assert!(!own.contains_key("effect_id"), "{id} made a record");
            } else {
                let schema = schemas.get(id).unwrap();
                conforms(schema, schema, &data, id);
            }
            if id == "batch.apportionment.show" {
                // The prepare examples ran first, under the same credential.
                expect(&data, &[("prepared", "true")]);
            }
            if id.ends_with(".prepare") {
                let (code, again) = run(&cli, &dir, &example.argv[1..]);
                assert_eq!(code, Some(0));
                let again = J::Object(again.data().clone());
                let effect = at(&data, "effect_id").as_str().unwrap();
                expect(
                    &again,
                    &[("status", "already_prepared"), ("effect_id", effect)],
                );
            }
            assert_eq!(at(&data, "world").as_str(), Some(WORLD));
            assert!(
                digests.insert(json::encode(&data).unwrap()),
                "{:?} repeats an answer",
                example.argv
            );
        }
    }
    assert_eq!(digests.len(), 16);

    let words = ["batch", "position", "show", "btch_unknown"].map(str::to_owned);
    let (code, envelope) = run(&cli, &dir, &words);
    assert_eq!(code, Some(3));
    assert_eq!(envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(envelope.refusal().unwrap().why().starts_with("MissingBatch: "));
}
