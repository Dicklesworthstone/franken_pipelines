//! The independent expected actor, supervision and fault transcript.
//! Each boolean denotes a required positive assertion. Codes and
//! process exits are integers and are checked separately.
use super::*;

#[path = "../custody/process.rs"]
mod process;

const BEAD: &str = "BD-149";
const GATE: &str = "GATE-CORE-04";
const LAB_PREFIX: &str = "FPLINE_BD149";
const LAB_FIXTURE: &[u8] = FIXTURE;
const LIBRARY: &str = "bd149-approval-v1";
const PROBE: &str = "e2e_bd_149_worlds";
const SCRIPT: &str = "tests/e2e/bd149_worlds_automaton.sh";

macro_rules! pin {
    ($name:literal, $path:literal) => {
        ($name, $path, include_bytes!(concat!("../../../../", $path)))
    };
}
const FILES: &[(&str, &str, &[u8])] = &[
    pin!("fixtures", "fixtures/gym/approval/reviewers.json"),
    pin!(
        "seal",
        "fixtures/gym/seal_receipt/v0/pre_retirement_sealed.bin"
    ),
    pin!("registry", "registries/refusals.toml"),
    pin!("gates", "registries/gates.toml"),
    pin!("profiles", "registries/m1/build_profiles.toml"),
    pin!("authenticator", "crates/fpline-core/src/hash.rs"),
    pin!("stack_lock", "franken-stack.lock"),
    pin!("script", "tests/e2e/bd149_worlds_automaton.sh"),
    pin!("driver", "tests/e2e/bd149_approval.py"),
    pin!("cargo_parent", "tests/e2e/cargo_parent.py"),
    pin!("testlog", "tests/e2e/testlog_v1.py"),
    pin!("host", "crates/fpline-service/tests/e2e_bd_149_worlds.rs"),
    pin!("lab", "crates/fpline-service/tests/custody/lab.rs"),
    pin!("probe", "crates/fpline-service/tests/approval/probe.rs"),
    pin!(
        "lifecycle",
        "crates/fpline-service/tests/custody/lifecycle.rs"
    ),
    pin!(
        "evidence",
        "crates/fpline-service/tests/approval/evidence.rs"
    ),
    pin!("process", "crates/fpline-service/tests/custody/process.rs"),
    pin!("scorer", "crates/fpline-service/src/bin/fpline-scored.rs"),
    pin!("socket", "crates/fpline-service/src/scored/mod.rs"),
    pin!("journal", "crates/fpline-service/src/scored/journal.rs"),
    pin!("storage", "crates/fpline-service/src/gym_storage.rs"),
    pin!("service_main", "crates/fpline-service/src/main.rs"),
    pin!("daemon", "crates/fpline-service/src/daemon.rs"),
    pin!("framing", "crates/fpline-service/src/socket.rs"),
    pin!("gateway", "crates/fpline-service/src/gym_gateway.rs"),
    pin!(
        "enrollment",
        "crates/fpline-service/src/gym_gateway/enrollment.rs"
    ),
    pin!(
        "timestamp_verify",
        "crates/fpline-forecast/src/receipt_verify.rs"
    ),
    pin!(
        "catalog_check",
        "crates/fpline-cli/catalog/check.schema.json"
    ),
    pin!("cli", "crates/fpline-cli/src/client.rs"),
    pin!("catalog", "crates/fpline-cli/src/catalog.rs"),
    pin!("verbs", "crates/fpline-cli/catalog/verbs.toml"),
    pin!("outputs", "crates/fpline-cli/catalog/outputs.json"),
    pin!("scored_mod", "crates/fpline-gym-scored/src/custody/mod.rs"),
    pin!(
        "scored_authority",
        "crates/fpline-gym-scored/src/custody/authority.rs"
    ),
    pin!(
        "scored_protocol",
        "crates/fpline-gym-scored/src/custody/protocol.rs"
    ),
    pin!(
        "scored_engine",
        "crates/fpline-gym-scored/src/custody/engine.rs"
    ),
    pin!(
        "scored_manifest",
        "crates/fpline-gym-scored/src/custody/manifest.rs"
    ),
    pin!(
        "score",
        "fixtures/gym/score_record/v0/pre_retirement_actor.json"
    ),
    pin!("act", "fixtures/gym/approval/sim_act.json"),
    pin!("audit", "fixtures/gym/approval/sim_act_audit.json"),
    pin!("docket", "fixtures/gym/approval/docket.json"),
    pin!("roles", "registries/roles.toml"),
    pin!("flags", "registries/flags.toml"),
    pin!("actor_lab", "tests/e2e/bd148_scored_custody.py"),
    pin!("lab_probe", "crates/fpline-service/tests/custody/probe.rs"),
    pin!(
        "effects",
        "crates/fpline-service/src/gym_gateway/effects.rs"
    ),
    pin!("surface", "crates/fpline-verbs/src/surface.rs"),
    pin!("engine", "crates/fpline-gym-world/src/engine.rs"),
    pin!("release", "crates/fpline-gym-world/src/model.rs"),
    pin!("automaton", "crates/fpline-authz/src/effect.rs"),
    pin!("review_mod", "crates/fpline-gym-scored/src/approval/mod.rs"),
    pin!(
        "review_fixture",
        "crates/fpline-gym-scored/src/approval/fixture.rs"
    ),
    pin!(
        "review_audit",
        "crates/fpline-gym-scored/src/approval/audit.rs"
    ),
    pin!(
        "review_review",
        "crates/fpline-gym-scored/src/approval/review.rs"
    ),
    pin!(
        "host_mod",
        "crates/fpline-service/src/scored/approval/mod.rs"
    ),
    pin!(
        "host_candidate",
        "crates/fpline-service/src/scored/approval/candidate.rs"
    ),
    pin!(
        "host_policy",
        "crates/fpline-service/src/scored/approval/policy.rs"
    ),
    pin!(
        "host_projection",
        "crates/fpline-service/src/scored/approval/projection.rs"
    ),
    pin!(
        "host_cut",
        "crates/fpline-service/src/scored/approval/cut.rs"
    ),
    pin!("authz_mod", "crates/fpline-authz/src/gym/mod.rs"),
    pin!("authz_book", "crates/fpline-authz/src/gym/book.rs"),
    pin!("authz_docket", "crates/fpline-authz/src/gym/docket.rs"),
    pin!("permit_issuer", "crates/fpline-authz/src/gym/token.rs"),
    pin!("authz_memory", "crates/fpline-authz/src/gym/memory.rs"),
    pin!("authz_delivery", "crates/fpline-authz/src/gym/delivery.rs"),
];

const TRIALS: &[(&str, &str, Option<u16>)] = &[
    ("auto_lost_ack", "auto_receiver", None),
    ("human_lost_ack", "human_receiver", None),
    ("restart", "bound_original", None),
    ("sealed_audit", "private_until_retirement", Some(601)),
];

const CASES: &[(&str, Option<i32>)] = &[
    ("exec.provision", Some(0)),
    ("exec.estimate", Some(0)),
    ("exec.register", Some(0)),
    ("exec.enrollment_gateway", Some(0)),
    ("admitted", None),
    ("audit.hidden", Some(601)),
    ("supervision.hidden", Some(602)),
    ("exec.auto_prepare", Some(0)),
    ("auto.held", None),
    ("exec.auto_docket", Some(0)),
    ("auto.docket", None),
    ("exec.auto_asked", Some(0)),
    ("auto.question", None),
    ("exec.auto_retry", Some(0)),
    ("auto.replay", None),
    ("exec.auto_conflict", Some(560)),
    ("exec.auto_answer", Some(0)),
    ("exec.auto_parent", Some(0)),
    ("auto.successor", None),
    ("exec.auto_unknown", Some(0)),
    ("fault.auto_lost_ack", None),
    ("exec.auto_gateway", Some(0)),
    ("exec.cut", Some(-9)),
    ("exec.original", Some(0)),
    ("fault.restart", None),
    ("exec.auto_check", Some(0)),
    ("auto.probe_ready", None),
    ("exec.auto_reconcile", Some(0)),
    ("exec.auto_repeat", Some(0)),
    ("auto.one_ack", None),
    ("exec.human_prepare", Some(0)),
    ("human.held", None),
    ("exec.human_docket", Some(0)),
    ("human.docket", None),
    ("exec.human_asked", Some(0)),
    ("human.question", None),
    ("exec.human_retry", Some(0)),
    ("human.replay", None),
    ("exec.human_conflict", Some(560)),
    ("exec.human_answer", Some(0)),
    ("exec.human_parent", Some(0)),
    ("human.successor", None),
    ("exec.human_unknown", Some(0)),
    ("fault.human_lost_ack", None),
    ("exec.human_check", Some(0)),
    ("human.probe_ready", None),
    ("exec.human_reconcile", Some(0)),
    ("exec.human_repeat", Some(0)),
    ("human.one_ack", None),
    ("exec.clear", Some(0)),
    ("both.complete", None),
    ("exec.affiliate", Some(302)),
    ("exec.truth", Some(610)),
    ("seal.old_head", Some(614)),
    ("exec.seal", Some(0)),
    ("seal.matches", None),
    ("exec.recovery_gateway", Some(0)),
    ("exec.shadow_docket", Some(305)),
    ("exec.shadow_gateway", Some(0)),
    ("fault.sealed_audit", Some(601)),
    ("retired.burden_lineage_and_acts", None),
    ("exec.scorer", Some(0)),
];
