//! The private side of the multi-user lab. Never print a reviewer,
//! a seed opening, a pending assignment or a non-public score.
use super::{
    custody_probe::{control, inspect, read_key, write_new},
    lab::*,
    *,
};
use fpline_authz::{RoleKind, ScopeId, WorldId, gym::SimAct};
use fpline_forecast::ed25519_pubkey_from_seed;
use fpline_gym_contract::{AccessView, SealReceipt};
use fpline_gym_scored::custody::verify_seal;
use std::io::{self, Read};

fn setup(req: &V) -> V {
    let mut rng = OsEntropy::open().unwrap();
    let signing = rng.next().unwrap();
    let keys = Issuers::fresh(&mut rng);
    let uid = string(req, "actor").parse::<u32>().unwrap();
    let mut plan = keys.plan(digest(req, "binary"), 1, uid);
    let roster = parse(FIXTURE).unwrap();
    put(&mut plan, "ensemble", pin(content(&roster)));
    let bytes = encode_sorted(&plan).unwrap();
    Plan::parse(&bytes).unwrap();
    let config = obj([("run", V::unsigned(0)), ("roster", roster)]);
    write_new("approval.json", &encode_sorted(&config).unwrap());
    write_new("signing.key", &signing);
    write_new("plan.json", &bytes);
    write_new("lab.clock", &keys.clock);
    write_new("lab.reviewer", &keys.reviewer);
    write_new("lab.board", &keys.board);
    for dir in ["journal", "draws", "approvals"] {
        fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
    }
    fs::File::open(".").unwrap().sync_all().unwrap();
    obj([
        ("registration", keys.registration()),
        ("plan", pin(hash(&bytes))),
        (
            "public",
            V::string(hex(&ed25519_pubkey_from_seed(&signing))),
        ),
    ])
}

fn close_episode(socket: &str, req: &V) -> Result<V, u64> {
    let ep = string(req, "episode");
    let mut body = close(ep, at(req, "frozen"), at(req, "drawn"));
    put(&mut body, "log_root", at(req, "log_root").clone());
    let sealed = control(socket, "close", body)?;
    let receipt = SealReceipt::from_json(&sealed, AccessView::Actor).unwrap();
    verify_seal(&decoded(req, "public"), &receipt).unwrap();
    assert!(receipt.revealed_seed.is_none() && receipt.episode.as_str() == ep);
    assert!(digest(&sealed, "log_root") == digest(req, "log_root"));
    for name in ["truth_commitment", "seed_commitment"] {
        assert!(digest(&sealed, name) == digest(at(req, "drawn"), name));
    }
    Ok(sealed)
}

fn check_audit(req: &V, row: &V) -> Result<(), u64> {
    assert!(string(row, "schema") == "fpline.synthetic-review/1");
    assert!(string(row, "source") == "BD-149" && string(row, "label_source") == "synthetic");
    assert!(string(row, "validity_input") == "BD-221" && string(row, "consumer") == "BD-250");
    assert!(
        at(row, "human_participants") == &V::Bool(false)
            && at(row, "requires_bd227") == &V::Bool(false)
    );
    assert!(
        string(row, "world") == string(req, "world")
            && string(row, "episode") == string(req, "episode")
    );
    assert!(digest(row, "retirement") == digest(req, "retirement"));
    let roster = parse(FIXTURE).unwrap();
    assert!(
        content(at(row, "fixture")) == content(&roster)
            && digest(row, "fixture_digest") == content(&roster)
    );
    let flags = fpline_envelope::json::parse(&encode_sorted(at(row, "flags")).unwrap()).unwrap();
    assert!(Flags::from_value(flags).is_ok());
    let expected = V::Array([4, 24, 0, 2, 86, 0].into_iter().map(V::unsigned).collect());
    assert!(at(row, "burden") == &expected);
    let (Some(V::Array(outcomes)), Some(V::Array(audit)), Some(V::Array(public))) =
        (row.get("outcomes"), row.get("audit"), req.get("acts"))
    else {
        return Err(614);
    };
    assert!(outcomes.len() == 4 && audit.len() == 2 && public.len() == 2);
    for (i, (id, member, delay)) in [("renewal-1", "court-1", 8), ("renewal-2", "court-2", 13)]
        .into_iter()
        .enumerate()
    {
        let mut approvals = 0;
        let mut requests = 0;
        for entry in outcomes.iter().filter(|v| string(v, "case_id") == id) {
            assert!(at(entry, "reviewer_minutes") == &V::unsigned(6));
            assert!(at(entry, "assistance_offered") == &V::Bool(i == 1));
            assert!(at(entry, "recommendation_adopted") == &V::Bool(false));
            match string(entry, "disposition") {
                "info_requested" => {
                    requests += 1;
                    assert!(at(entry, "latency") == &V::unsigned(delay));
                }
                "approve" => {
                    approvals += 1;
                    assert!(at(entry, "latency") == &V::unsigned(delay + 22));
                    let actor = &public[i];
                    assert!(string(actor, "world_id") == string(req, "world"));
                    assert!(
                        string(actor, "role") == "ContractingOfficer"
                            && string(actor, "actor") == ACTOR
                    );
                    let act = SimAct {
                        world_id: WorldId::parse(string(actor, "world_id")).unwrap(),
                        role: RoleKind::ContractingOfficer,
                        effect_digest: string(actor, "effect_digest").parse().unwrap(),
                        actor: ScopeId::parse(ACTOR).unwrap(),
                    };
                    assert!(digest(entry, "effect_digest") == act.effect_digest.digest());
                    let expected = obj([
                        ("sim_act_id", pin(act.id())),
                        ("approver_member", V::string(member)),
                    ]);
                    assert!(
                        audit
                            .iter()
                            .filter(|a| content(a) == content(&expected))
                            .count()
                            == 1
                    );
                }
                _ => return Err(614),
            }
        }
        assert!(approvals == 1 && requests == 1);
    }
    Ok(())
}

fn request(req: &V) -> Result<V, u64> {
    let socket = string(req, "socket");
    match string(req, "op") {
        "owner" => {
            let verb = string(req, "verb");
            assert!(matches!(
                verb,
                "approval.advance" | "approval.observe" | "approval.witness" | "approval.head"
            ));
            control(socket, verb, at(req, "body").clone())
        }
        "close_actor" => close_episode(socket, req),
        "audit" => {
            let row = control(socket, "approval.export", recipient())?;
            check_audit(req, &row)?;
            Ok(V::Bool(true))
        }
        "reserve" | "draw" | "commit" | "retire" | "stop" => {
            let keys = Issuers {
                clock: read_key("lab.clock"),
                board: read_key("lab.board"),
                reviewer: read_key("lab.reviewer"),
            };
            inspect(socket, req, &keys)
        }
        _ => Err(602),
    }
}

pub(super) fn dispatch() {
    let mut input = Vec::new();
    io::stdin().take(1_048_577).read_to_end(&mut input).unwrap();
    let req = parse(&input).unwrap();
    let answer = if string(&req, "op") == "setup" {
        setup(&req)
    } else {
        match request(&req) {
            Ok(body) => obj([("result", body)]),
            Err(n) => obj([("refusal", V::unsigned(n))]),
        }
    };
    let output = String::from_utf8(encode_sorted(&answer).unwrap()).unwrap();
    println!("FPLINE_BD149_RESPONSE:{output}");
}
