//! Private lab issuer. The lab uses its own policy and algorithm OIDs and
//! signs actual DER TSTInfo in the project's BD-038 signed-octet profile.
//! No lab key, receipt or score is a board or production trust anchor.
use super::*;
use fpline_forecast::{ed25519_pubkey_from_seed, sign_ed25519};

pub const ACTOR: &str = "tf_scheduler";
pub const TASK: &str = "gasday_imbalance_control";
pub const AT: u64 = 1_767_225_600;
pub const REVIEWER: &str = "private_replay";
pub const LAB_SCORE: &[u8] =
    include_bytes!("../../../../fixtures/gym/score_record/v0/pre_retirement_actor.json");
pub const EVENTS: [&str; 3] = ["trip_1", "nomination_1", "receipt_1"];

pub fn obj<const N: usize>(rows: [(&str, V); N]) -> V {
    V::Object(rows.into_iter().map(|(s, v)| (s.to_owned(), v)).collect())
}
pub fn put(v: &mut V, key: &str, value: V) {
    let slot = match v {
        V::Object(fields) => fields.iter_mut().find(|(k, _)| k == key),
        _ => None,
    };
    slot.expect("required lab object field").1 = value;
}
pub fn at<'a>(v: &'a V, name: &str) -> &'a V {
    v.get(name).expect("missing lab field")
}
pub fn string<'a>(v: &'a V, name: &str) -> &'a str {
    at(v, name).as_str().expect("typed lab string")
}
pub fn pin(d: Digest) -> V {
    V::string(format!("blake3:{d}"))
}
pub fn digest(v: &V, name: &str) -> Digest {
    Digest::parse_hex(string(v, name).strip_prefix("blake3:").unwrap()).unwrap()
}
pub fn content(v: &V) -> Digest {
    hash(&encode_sorted(v).unwrap())
}
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        write!(&mut out, "{b:02x}").unwrap();
    }
    out
}
pub fn decoded(v: &V, k: &str) -> [u8; 32] {
    Digest::parse_hex(string(v, k)).unwrap().into_bytes()
}
pub fn build() -> Digest {
    hash(b"lab-entrant-v1")
}
pub fn config() -> Digest {
    hash(b"lab-config-v1")
}
pub fn budget() -> V {
    attempt_budget(1)
}
pub fn attempt_budget(runs: u64) -> V {
    obj([
        ("max_steps", V::unsigned(120 * runs)),
        ("max_tokens", V::unsigned(250000 * runs)),
        ("max_tool_calls", V::unsigned(400 * runs)),
        ("max_wall_secs", V::unsigned(3600 * runs)),
    ])
}
pub fn task() -> V {
    obj([("task", V::string(TASK))])
}
pub fn start(run: u64) -> V {
    obj([("task", V::string(TASK)), ("run", V::unsigned(run))])
}
pub fn show(ep: &str) -> V {
    obj([("episode", V::string(ep))])
}
pub fn recipient() -> V {
    obj([("recipient", V::string(REVIEWER))])
}
pub fn draw() -> V {
    obj([
        ("lane", V::string("confirmation")),
        ("member", V::string("lab_private_member_48")),
        (
            "truth",
            obj([
                ("inventory_dth", V::unsigned(70123456)),
                ("valve", V::string("lab_private_E5")),
            ]),
        ),
        (
            "scenario_draws",
            V::Array(
                EVENTS
                    .into_iter()
                    .enumerate()
                    .map(|(i, e)| {
                        obj([("event", V::string(e)), ("lag", V::unsigned(i as u64 + 1))])
                    })
                    .collect(),
            ),
        ),
        ("stop", V::unsigned(180)),
    ])
}

fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let n = u8::try_from(body.len()).unwrap();
    let mut bytes = vec![tag];
    if n >= 128 {
        bytes.push(0x81);
    }
    bytes.push(n);
    bytes.extend_from_slice(body);
    bytes
}

fn sign(seed: &[u8; 32], domain: &[u8], body: V) -> V {
    let mut data = domain.to_vec();
    data.extend(encode_sorted(&body).unwrap());
    let (_, sig) = sign_ed25519(seed, &data);
    obj([("body", body), ("signature", V::string(hex(&sig)))])
}

pub struct Issuers {
    pub clock: [u8; 32],
    pub board: [u8; 32],
    pub reviewer: [u8; 32],
}

impl Issuers {
    pub fn fresh(random: &mut OsEntropy) -> Self {
        Self {
            clock: random.next().unwrap(),
            board: random.next().unwrap(),
            reviewer: random.next().unwrap(),
        }
    }
    pub fn plan(&self, binary: Digest, runs: u64, gateway_uid: u32) -> V {
        let key = |seed: &[u8; 32]| V::string(hex(&ed25519_pubkey_from_seed(seed)));
        obj([
            ("schema", V::string("fpline.scorer.plan/1")),
            ("campaign", V::string("cmp_m1_tutor_001")),
            ("task", V::string(TASK)),
            ("track", V::string("TRK-TUTOR-01")),
            ("lane", V::string("confirmation")),
            ("window", V::string("lab_pair_001")),
            ("ensemble", pin(hash(b"lab ensemble"))),
            ("release", pin(hash(b"closed lab release"))),
            ("scorer", pin(binary)),
            ("battery", pin(hash(b"lab battery"))),
            (
                "clock",
                obj([
                    ("key", key(&self.clock)),
                    ("policy", V::string("2a0304")),
                    ("algorithm", V::string("2a0305")),
                ]),
            ),
            ("reviewer", key(&self.reviewer)),
            ("recipient", V::string(REVIEWER)),
            (
                "arms",
                V::Array(vec![obj([
                    ("principal", V::string(ACTOR)),
                    ("gateway_uid", V::unsigned(gateway_uid.into())),
                    ("agent", pin(build())),
                    ("config", pin(config())),
                    ("estimate", budget()),
                    ("remaining", attempt_budget(runs)),
                    ("runs", V::unsigned(runs)),
                ])]),
            ),
            (
                "events",
                V::Array(EVENTS.into_iter().map(V::string).collect()),
            ),
            (
                "funding",
                obj([
                    ("key", key(&self.board)),
                    ("board", V::string("lab_board")),
                    ("schedule", pin(hash(b"lab schedule"))),
                    ("slot", V::unsigned(4)),
                    ("minimum", V::unsigned(8)),
                ]),
            ),
        ])
    }
    pub fn timestamp(&self, imprint: Digest, second: u8) -> V {
        assert!(second < 60);
        let algorithm = tlv(0x30, &tlv(0x06, &[0x2a, 3, 5]));
        let message = tlv(0x30, &[algorithm, tlv(4, imprint.as_bytes())].concat());
        let time = format!("202601010000{second:02}Z");
        let tst = tlv(
            0x30,
            &[
                tlv(2, &[1]),
                tlv(6, &[0x2a, 3, 4]),
                message,
                tlv(2, &[second + 1]),
                tlv(0x18, time.as_bytes()),
            ]
            .concat(),
        );
        let (_, sig) = sign_ed25519(&self.clock, &tst);
        let proof = tlv(0x30, &[tlv(4, &tst), tlv(4, &sig)].concat());
        V::string(hex(&proof))
    }
    pub fn registration(&self) -> V {
        let d = fpline_gym_scored::custody::agent_commitment(build(), config(), AT);
        obj([
            ("agent", pin(build())),
            ("committed_at", V::unsigned(AT)),
            ("time_receipt", self.timestamp(d, 1)),
        ])
    }
    pub fn debit(&self, attempt: Digest, amount: u64) -> V {
        let body = obj([
            ("board", V::string("lab_board")),
            ("schedule", pin(hash(b"lab schedule"))),
            ("attempt", pin(attempt)),
            ("slot", V::unsigned(4)),
            ("minimum", V::unsigned(8)),
            ("allowance", V::unsigned(amount)),
            ("charged_at", V::unsigned(AT + 2)),
            ("receipt", pin(hash(b"lab debit number 4"))),
        ]);
        sign(&self.board, b"FPLINE-GYM-RESERVATION-V1\0", body)
    }
    pub fn commit(&self, drawn: &V) -> V {
        obj([(
            "time_receipt",
            self.timestamp(digest(drawn, "seed_commitment"), 3),
        )])
    }
    pub fn retire(&self, body: V) -> V {
        sign(&self.reviewer, b"FPLINE-GYM-RETIRE-V1\0", body)
    }
}

pub fn review() -> V {
    obj([
        ("decision", pin(hash(b"lab withhold"))),
        ("verification", pin(hash(b"lab replay inspection"))),
    ])
}

/// A lab schema vector is only used to check binding and authorization.
pub fn close(ep: &str, frozen: &V, drawn: &V) -> V {
    let mut score = parse(LAB_SCORE).unwrap();
    put(
        &mut score,
        "agent_commitment",
        at(frozen, "agent_commitment").clone(),
    );
    put(&mut score, "episode_set", V::Array(vec![V::string(ep)]));
    put(
        &mut score,
        "seed_commitments",
        V::Array(vec![at(drawn, "seed_commitment").clone()]),
    );
    obj([
        ("episode", V::string(ep)),
        ("score", score),
        (
            "log_root",
            pin(hash(format!("lab-episode:{ep}").as_bytes())),
        ),
    ])
}

/// Independently reconstruct the commitments from the authorized private
/// opening. This function has no output channel for opened material.
pub fn check_opening(opened: &V, drawn: &V, runs: usize) -> bool {
    use fpline_core::hash::{derive_key, keyed_hash};
    use std::collections::BTreeSet;
    let opening = at(opened, "opening");
    let manifest = at(opening, "manifest");
    let sealed = at(opening, "sealed");
    if content(sealed) != content(&draw()) || content(sealed) != digest(manifest, "sealed_input") {
        return false;
    }
    let root = decoded(manifest, "root");
    let component = decoded(manifest, "domain_nonce");
    let seed_nonce = decoded(opening, "seed_nonce");
    let truth_nonce = decoded(opening, "truth_nonce");
    let identity = decoded(manifest, "identity_nonce");
    let mut unique = BTreeSet::from([[0; 32], root, component, seed_nonce, truth_nonce, identity]);
    if unique.len() != 6 {
        return false;
    }
    let mut seed = b"FPLINE-GYM-SEED-V1".to_vec();
    seed.extend_from_slice(content(manifest).as_bytes());
    seed.extend_from_slice(&seed_nonce);
    let mut truth = b"FPLINE-GYM-TRUTH-V1".to_vec();
    truth.extend_from_slice(&truth_nonce);
    truth.extend_from_slice(content(at(sealed, "truth")).as_bytes());
    if hash(&seed) != digest(drawn, "seed_commitment")
        || hash(&truth) != digest(drawn, "truth_commitment")
    {
        return false;
    }
    let V::Array(bound) = at(manifest, "runs") else {
        return false;
    };
    let V::Array(domains) = at(manifest, "domains") else {
        return false;
    };
    let V::Array(events) = at(manifest, "events") else {
        return false;
    };
    if bound.len() != runs
        || domains.len() != 5
        || events.len() != EVENTS.len()
        || !EVENTS.iter().all(|s| events.contains(&V::string(*s)))
    {
        return false;
    }
    let mut material = root.to_vec();
    material.extend_from_slice(&component);
    let mut hidden = BTreeSet::new();
    let mut visible = BTreeSet::new();
    for (i, ctx) in [
        "fpline.gym.truth.v1",
        "fpline.gym.scenario.v1",
        "fpline.gym.persona.v1",
        "fpline.gym.obs.v1",
        "fpline.gym.observable.v1",
    ]
    .into_iter()
    .enumerate()
    {
        if domains[i].as_str() != Some(ctx) {
            return false;
        }
        let key = derive_key(ctx, &material);
        for event in EVENTS {
            let word = keyed_hash(
                &key,
                format!("{}\0{event}", string(manifest, "window")).as_bytes(),
            );
            let first = u64::from_le_bytes(word.as_bytes()[..8].try_into().unwrap());
            if i < 3 {
                hidden.insert(first);
            } else {
                visible.insert(first);
            }
        }
    }
    let mut episodes = BTreeSet::new();
    let mut worlds = BTreeSet::new();
    for binding in bound {
        let sampling = decoded(binding, "sampling");
        visible.insert(u64::from_le_bytes(sampling[..8].try_into().unwrap()));
        if !unique.insert(sampling)
            || !episodes.insert(string(binding, "episode"))
            || !worlds.insert(string(binding, "world"))
        {
            return false;
        }
    }
    hidden.len() == 3 * EVENTS.len()
        && visible.len() == 2 * EVENTS.len() + runs
        && hidden.is_disjoint(&visible)
}
