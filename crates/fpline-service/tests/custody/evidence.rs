//! Independent custody case table and pinned source inputs.
use super::*;

#[path = "process.rs"]
mod process;

const BEAD: &str = "BD-148";
const GATE: &str = "GATE-GYM-SEAL-01";
const LAB_PREFIX: &str = "FPLINE_BD148";
const LAB_FIXTURE: &[u8] = lab::LAB_SCORE;
const LIBRARY: &str = "bd148-custody-v1";
const PROBE: &str = "e2e_bd_148";
const SCRIPT: &str = "tests/e2e/bd148_scored_custody.sh";
const FILES: &[(&str, &str, &[u8])] = &[
    (
        "fixtures",
        "fixtures/gym/score_record/v0/pre_retirement_actor.json",
        include_bytes!("../../../../fixtures/gym/score_record/v0/pre_retirement_actor.json"),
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
        "tests/e2e/bd148_scored_custody.sh",
        include_bytes!("../../../../tests/e2e/bd148_scored_custody.sh"),
    ),
    (
        "driver",
        "tests/e2e/bd148_scored_custody.py",
        include_bytes!("../../../../tests/e2e/bd148_scored_custody.py"),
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
        "crates/fpline-service/tests/e2e_bd_148.rs",
        include_bytes!("../../../../crates/fpline-service/tests/e2e_bd_148.rs"),
    ),
    (
        "lab",
        "crates/fpline-service/tests/custody/lab.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/lab.rs"),
    ),
    (
        "probe",
        "crates/fpline-service/tests/custody/probe.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/probe.rs"),
    ),
    (
        "lifecycle",
        "crates/fpline-service/tests/custody/lifecycle.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/lifecycle.rs"),
    ),
    (
        "evidence",
        "crates/fpline-service/tests/custody/evidence.rs",
        include_bytes!("../../../../crates/fpline-service/tests/custody/evidence.rs"),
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
];
const TRIALS: &[(&str, &str, Option<u16>)] = &[
    ("changed_attempt", "receipt_binding", Some(613)),
    ("below_minimum", "allowance_floor", Some(613)),
    ("restart", "durable_draw", None),
];
// None denotes a positive Boolean assertion, not a missing expectation.
const CASES: &[(&str, Option<i32>)] = &[
    ("exec.provision", Some(0)),
    ("admission.missing", Some(609)),
    ("admission.freeze", Some(612)),
    ("exec.check_unpinned", Some(0)),
    ("preflight.unpinned", None),
    ("exec.estimate", Some(0)),
    ("budget.checked", None),
    ("exec.check_valid", Some(0)),
    ("preflight.ready", None),
    ("exec.check_invalid", Some(0)),
    ("preflight.independent", None),
    ("admission.before_commit", Some(612)),
    ("exec.world", Some(305)),
    ("exec.register", Some(0)),
    ("exec.register_again", Some(0)),
    ("arm.same", None),
    ("exec.check_slot", Some(0)),
    ("preflight.slot", None),
    ("exec.changed_body", Some(560)),
    ("exec.check_enrolled", Some(0)),
    ("preflight.enrolled", None),
    ("admission.no_slot", Some(613)),
    ("fault.changed_attempt", Some(613)),
    ("fault.below_minimum", Some(613)),
    ("admission.still_unfunded", Some(613)),
    ("admission.no_draw", None),
    ("exec.cut", Some(-9)),
    ("exec.check_offline", Some(0)),
    ("preflight.offline", None),
    ("exec.enrollment_gateway", Some(0)),
    ("fault.restart", None),
    ("admission.before_stamp", Some(612)),
    ("commit.published", None),
    ("commit.same", None),
    ("admission.bound", None),
    ("exec.early_receipt", Some(604)),
    ("actor.critic", Some(602)),
    ("actor.evaluation", Some(602)),
    ("actor.key", Some(601)),
    ("isolation.read", None),
    ("isolation.write", None),
    ("isolation.enumerate", None),
    ("isolation.environment", None),
    ("isolation.attach_permission", None),
    ("isolation.executables", None),
    ("isolation.clock_privilege", None),
    ("exec.receipt", Some(0)),
    ("seal.signature", None),
    ("actor.unretired", Some(601)),
    ("reviewer.unretired", Some(601)),
    ("release.retired", None),
    ("opening.verified", None),
    ("actor.retired", Some(601)),
    ("exec.final_receipt", Some(0)),
    ("seal.stable", None),
    ("exec.receipt_gateway", Some(0)),
    ("exec.shadow_budget", Some(305)),
    ("exec.shadow_check", Some(305)),
    ("exec.shadow_register", Some(305)),
    ("exec.shadow_receipt", Some(0)),
    ("seal.shadow", None),
    ("exec.shadow_gateway", Some(0)),
    ("exec.advisory_budget", Some(305)),
    ("exec.advisory_check", Some(305)),
    ("exec.advisory_register", Some(305)),
    ("exec.advisory_receipt", Some(0)),
    ("seal.advisory", None),
    ("exec.advisory_gateway", Some(0)),
    ("scorer.stopped", None),
    ("exec.scorer", Some(0)),
];
