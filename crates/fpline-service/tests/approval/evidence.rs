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

const FILES: &[(&str, &str, &[u8])] = &[
    (
        "fixtures",
        "fixtures/gym/approval/reviewers.json",
        include_bytes!("../../../../fixtures/gym/approval/reviewers.json"),
    ),
    (
        "seal",
        "fixtures/gym/seal_receipt/v0/pre_retirement_sealed.bin",
        include_bytes!("../../../../fixtures/gym/seal_receipt/v0/pre_retirement_sealed.bin"),
    ),
    (
        "registry",
        "registries/refusals.toml",
        include_bytes!("../../../../registries/refusals.toml"),
    ),
    (
        "gates",
        "registries/gates.toml",
        include_bytes!("../../../../registries/gates.toml"),
    ),
    (
        "profiles",
        "registries/m1/build_profiles.toml",
        include_bytes!("../../../../registries/m1/build_profiles.toml"),
    ),
    (
        "authenticator",
        "crates/fpline-core/src/hash.rs",
        include_bytes!("../../../../crates/fpline-core/src/hash.rs"),
    ),
    (
        "stack_lock",
        "franken-stack.lock",
        include_bytes!("../../../../franken-stack.lock"),
    ),
    (
        "script",
        "tests/e2e/bd149_worlds_automaton.sh",
        include_bytes!("../../../../tests/e2e/bd149_worlds_automaton.sh"),
    ),
    (
        "driver",
        "tests/e2e/bd149_approval.py",
        include_bytes!("../../../../tests/e2e/bd149_approval.py"),
    ),
    (
        "cargo_parent",
        "tests/e2e/cargo_parent.py",
        include_bytes!("../../../../tests/e2e/cargo_parent.py"),
    ),
    (
        "testlog",
        "tests/e2e/testlog_v1.py",
        include_bytes!("../../../../tests/e2e/testlog_v1.py"),
    ),
    (
        "host",
        "crates/fpline-service/tests/e2e_bd_149_worlds.rs",
        include_bytes!("../../../../crates/fpline-service/tests/e2e_bd_149_worlds.rs"),
    ),
    (
        "lab",
        "crates/fpline-service/tests/custody/lab.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/lab.rs"),
    ),
    (
        "probe",
        "crates/fpline-service/tests/approval/probe.rs",
        include_bytes!("../../../../crates/fpline-service/tests/approval/probe.rs"),
    ),
    (
        "lifecycle",
        "crates/fpline-service/tests/custody/lifecycle.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/lifecycle.rs"),
    ),
    (
        "evidence",
        "crates/fpline-service/tests/approval/evidence.rs",
        include_bytes!("../../../../crates/fpline-service/tests/approval/evidence.rs"),
    ),
    (
        "process",
        "crates/fpline-service/tests/custody/process.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/process.rs"),
    ),
    (
        "scorer",
        "crates/fpline-service/src/bin/fpline-scored.rs",
        include_bytes!("../../../../crates/fpline-service/src/bin/fpline-scored.rs"),
    ),
    (
        "socket",
        "crates/fpline-service/src/scored/mod.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/mod.rs"),
    ),
    (
        "journal",
        "crates/fpline-service/src/scored/journal.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/journal.rs"),
    ),
    (
        "storage",
        "crates/fpline-service/src/gym_storage.rs",
        include_bytes!("../../../../crates/fpline-service/src/gym_storage.rs"),
    ),
    (
        "service_main",
        "crates/fpline-service/src/main.rs",
        include_bytes!("../../../../crates/fpline-service/src/main.rs"),
    ),
    (
        "daemon",
        "crates/fpline-service/src/daemon.rs",
        include_bytes!("../../../../crates/fpline-service/src/daemon.rs"),
    ),
    (
        "framing",
        "crates/fpline-service/src/socket.rs",
        include_bytes!("../../../../crates/fpline-service/src/socket.rs"),
    ),
    (
        "gateway",
        "crates/fpline-service/src/gym_gateway.rs",
        include_bytes!("../../../../crates/fpline-service/src/gym_gateway.rs"),
    ),
    (
        "enrollment",
        "crates/fpline-service/src/gym_gateway/enrollment.rs",
        include_bytes!("../../../../crates/fpline-service/src/gym_gateway/enrollment.rs"),
    ),
    (
        "timestamp_verify",
        "crates/fpline-forecast/src/receipt_verify.rs",
        include_bytes!("../../../../crates/fpline-forecast/src/receipt_verify.rs"),
    ),
    (
        "catalog_check",
        "crates/fpline-cli/catalog/check.schema.json",
        include_bytes!("../../../../crates/fpline-cli/catalog/check.schema.json"),
    ),
    (
        "cli",
        "crates/fpline-cli/src/client.rs",
        include_bytes!("../../../../crates/fpline-cli/src/client.rs"),
    ),
    (
        "catalog",
        "crates/fpline-cli/src/catalog.rs",
        include_bytes!("../../../../crates/fpline-cli/src/catalog.rs"),
    ),
    (
        "verbs",
        "crates/fpline-cli/catalog/verbs.toml",
        include_bytes!("../../../../crates/fpline-cli/catalog/verbs.toml"),
    ),
    (
        "outputs",
        "crates/fpline-cli/catalog/outputs.json",
        include_bytes!("../../../../crates/fpline-cli/catalog/outputs.json"),
    ),
    (
        "scored_mod",
        "crates/fpline-gym-scored/src/custody/mod.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/mod.rs"),
    ),
    (
        "scored_authority",
        "crates/fpline-gym-scored/src/custody/authority.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/authority.rs"),
    ),
    (
        "scored_protocol",
        "crates/fpline-gym-scored/src/custody/protocol.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/protocol.rs"),
    ),
    (
        "scored_engine",
        "crates/fpline-gym-scored/src/custody/engine.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/engine.rs"),
    ),
    (
        "scored_manifest",
        "crates/fpline-gym-scored/src/custody/manifest.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/custody/manifest.rs"),
    ),
    (
        "score",
        "fixtures/gym/score_record/v0/pre_retirement_actor.json",
        include_bytes!("../../../../fixtures/gym/score_record/v0/pre_retirement_actor.json"),
    ),
    (
        "act",
        "fixtures/gym/approval/sim_act.json",
        include_bytes!("../../../../fixtures/gym/approval/sim_act.json"),
    ),
    (
        "audit",
        "fixtures/gym/approval/sim_act_audit.json",
        include_bytes!("../../../../fixtures/gym/approval/sim_act_audit.json"),
    ),
    (
        "docket",
        "fixtures/gym/approval/docket.json",
        include_bytes!("../../../../fixtures/gym/approval/docket.json"),
    ),
    (
        "roles",
        "registries/roles.toml",
        include_bytes!("../../../../registries/roles.toml"),
    ),
    (
        "flags",
        "registries/flags.toml",
        include_bytes!("../../../../registries/flags.toml"),
    ),
    (
        "actor_lab",
        "tests/e2e/bd148_scored_custody.py",
        include_bytes!("../../../../tests/e2e/bd148_scored_custody.py"),
    ),
    (
        "lab_probe",
        "crates/fpline-service/tests/custody/probe.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/probe.rs"),
    ),
    (
        "effects",
        "crates/fpline-service/src/gym_gateway/effects.rs",
        include_bytes!("../../../../crates/fpline-service/src/gym_gateway/effects.rs"),
    ),
    (
        "surface",
        "crates/fpline-verbs/src/surface.rs",
        include_bytes!("../../../../crates/fpline-verbs/src/surface.rs"),
    ),
    (
        "engine",
        "crates/fpline-gym-world/src/engine.rs",
        include_bytes!("../../../../crates/fpline-gym-world/src/engine.rs"),
    ),
    (
        "release",
        "crates/fpline-gym-world/src/model.rs",
        include_bytes!("../../../../crates/fpline-gym-world/src/model.rs"),
    ),
    (
        "automaton",
        "crates/fpline-authz/src/effect.rs",
        include_bytes!("../../../../crates/fpline-authz/src/effect.rs"),
    ),
    (
        "review_mod",
        "crates/fpline-gym-scored/src/approval/mod.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/approval/mod.rs"),
    ),
    (
        "review_fixture",
        "crates/fpline-gym-scored/src/approval/fixture.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/approval/fixture.rs"),
    ),
    (
        "review_audit",
        "crates/fpline-gym-scored/src/approval/audit.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/approval/audit.rs"),
    ),
    (
        "review_review",
        "crates/fpline-gym-scored/src/approval/review.rs",
        include_bytes!("../../../../crates/fpline-gym-scored/src/approval/review.rs"),
    ),
    (
        "host_mod",
        "crates/fpline-service/src/scored/approval/mod.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/approval/mod.rs"),
    ),
    (
        "host_candidate",
        "crates/fpline-service/src/scored/approval/candidate.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/approval/candidate.rs"),
    ),
    (
        "host_policy",
        "crates/fpline-service/src/scored/approval/policy.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/approval/policy.rs"),
    ),
    (
        "host_projection",
        "crates/fpline-service/src/scored/approval/projection.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/approval/projection.rs"),
    ),
    (
        "host_cut",
        "crates/fpline-service/src/scored/approval/cut.rs",
        include_bytes!("../../../../crates/fpline-service/src/scored/approval/cut.rs"),
    ),
    (
        "authz_mod",
        "crates/fpline-authz/src/gym/mod.rs",
        include_bytes!("../../../../crates/fpline-authz/src/gym/mod.rs"),
    ),
    (
        "authz_book",
        "crates/fpline-authz/src/gym/book.rs",
        include_bytes!("../../../../crates/fpline-authz/src/gym/book.rs"),
    ),
    (
        "authz_docket",
        "crates/fpline-authz/src/gym/docket.rs",
        include_bytes!("../../../../crates/fpline-authz/src/gym/docket.rs"),
    ),
    (
        "permit_issuer",
        "crates/fpline-authz/src/gym/token.rs",
        include_bytes!("../../../../crates/fpline-authz/src/gym/token.rs"),
    ),
    (
        "authz_memory",
        "crates/fpline-authz/src/gym/memory.rs",
        include_bytes!("../../../../crates/fpline-authz/src/gym/memory.rs"),
    ),
    (
        "authz_delivery",
        "crates/fpline-authz/src/gym/delivery.rs",
        include_bytes!("../../../../crates/fpline-authz/src/gym/delivery.rs"),
    ),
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
