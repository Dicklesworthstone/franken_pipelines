# Crate Contract: fpline-gym-contract

- Crate: fpline-gym-contract
- Layer: K
- Subsystem: Hydrotest
- First ship: M1
- Bead: BD-146 (`fpl-bd-146-v18`)
- **Earliest consuming bead:** `BD-147` (`fpl-bd-147-ckh`)
- Direct dependencies: `fpline-claim`, `fpline-core`, `fpline-forecast`, `fpline-formats`, `fpline-registry`, `fpline-time`, `fpline-units`
- Forbidden transitive dependency: `fpline-authz` (`GATE-CORE-14`), `fpline-runtime`, `fpline-envelope`, and `frankensim` (`OPEN-FSIM-LICENSE`).

## Purpose

Own the versioned v0 data contract (`franken.gym.<object>.v0`) of Hydrotest, the `franken_pipelines`
evaluation gym, across all nine record schemas: `EpisodeSpec`, `TrackCard`, `CampaignManifest`,
`Observation`, `ActionEnvelope`, `StepResult`, `ScoreRecord`, `SealReceipt`, and `ScoreClaim`.
Enforce the D-20 / `INV-GYM-02` actor-vs-custody boundary in the Rust type system, dynamic D-02
`HardFalse` flags loaded from `registries/flags.toml`, live-registry-only `D-01` verbs loaded from
`registries/verbs.toml`, `INV-GYM-04` / `INV-GYM-23` / R5 AM-38 single-variant `ScoreClaim` and
publication forms, R5 AM-43 forecast score representations and numerical-error bounds, R5 AM-44
assurance-contract and adversary budget metadata, D-21 / `INV-GYM-21` interval-only `GInterval`,
and `OPEN-GYM-2` evaluation-default omission of `training_signal`.

## Inputs

- Structured Rust values or FPLN-framed canonical UTF-8 JSON bytes carrying explicit schema id
  (`franken.gym.<object>.v0`) and `schema_version = 0`.
- Embedded canonical flag catalogue (`registries/flags.toml`) and live verb catalogue
  (`registries/verbs.toml`) parsed through `fpline_registry::profile::parse`.
- Explicit `AccessView` (`Actor`, `CustodySealed`, `AuthorizedRetired`) plus whole-release
  retirement and rights-verification witnesses when projecting sealed `ScoreRecord` and
  `SealReceipt` fields.

## Outputs

- Validated immutable Rust contract records for all nine `franken.gym.<object>.v0` schemas.
- Deterministic FPLN-framed canonical binary encodings (magic `FPLN`, little-endian header,
  CRC32C trailer, sorted canonical JSON body) and canonical JSON renderings with identical
  BLAKE3 digests across `x86_64-linux` and `aarch64-darwin`.
- Actor-channel serializers and recursive forbidden-field lint guarantees ensuring no seed,
  world label, member label, condition label, realized family, probe label, or raw truth crosses
  the actor boundary.

## Invariants

- Pure sans-I/O Layer K crate (`#![forbid(unsafe_code)]`, Cx-free, zero bare `f64`/`f32` in
  public signatures or casts under `xtask check-claims`, zero external crate dependencies,
  zero `fpline-authz` transitive edge under `GATE-CORE-14`).
- `INV-GYM-02` / D-20: actor-visible types (`EpisodeSpec`, `TrackCard`, `Observation`,
  `ActionEnvelope`, `StepResult`) structurally exclude `SealedSeed`, `TruthWorld`, member labels,
  realized family labels, condition labels, and cross-member constant IDs; verified by type
  separation, compile-fail doctests, and recursive `lint_actor_json`.
- `INV-GYM-04` / `INV-GYM-23` / AM-38: `ScoreClaim` admits exactly one of `ModelConditional`,
  `RealLane`, `Parity`, or `Performance`; `ModelConditional` requires an AM-38 `PublicationForm`,
  `HarmStatus`, and `GInterval`.
- `INV-GYM-21` / D-21: `GInterval` is strictly an interval or typed undefined/conditional marker,
  never a single point scalar.
- `AM-43`: every forecast column on `ScoreRecord` declares `representation`, `elicited_object`,
  and numerical-error certification metadata aligned with `fpline-forecast`.
- `AM-44`: `SealReceipt` carries explicit `assurance_contracts` and optional `adv_budgets`;
  `adv_budgets = None` forbids any computational-secrecy claim.
- `D-02` / `INV-GYM-12`: `ActionEnvelope.flags` holds all ten `HardFalse` flags loaded dynamically
  from `registries/flags.toml` with zero literal flag identifiers in source; decoding any `true`
  flag refuses.
- `D-01`: `ActionEnvelope.verb` must name a verb present in `registries/verbs.toml`.
- `OPEN-GYM-2`: `StepResult.training_signal` is absent (omitted from wire JSON, not zero) in
  evaluation instances and forbidden in `Confirmation` campaigns.
- Access boundary: `ScoreRecord` and `SealReceipt` strip sealed `member`, `openings`, and
  `revealed_seed` on `Actor` and `CustodySealed` views; `AuthorizedRetired` refuses release while
  any sharing-set sibling remains open or rights are unverified.

## Refusals

- `GymError::UnknownSchema` / `GymError::UnsupportedVersion`: unknown schema id or version outside v0.
- `GymError::ActorAccessDenied { refusal_code: 602, .. }`: decoding an `Observation` whose
  `access_class != actor` on the agent channel.
- `GymError::HardFalseViolation`: any D-02 flag decoded as `true`, missing, unknown, or retired alias.
- `GymError::ForbiddenActorField`: actor-visible payload carrying a forbidden seed/truth/label key.
- `GymError::TrainingForbiddenInConfirmation`: `CampaignManifest` combining `lane = confirmation`
  with `purpose = training`.
- `GymError::CustodyRequired`: attempting retired reveal with open sharing siblings or unverified rights.

## Determinism class

`Exact` across every schema, field, `ExactDecimal`, canonical sorted JSON, FPLN frame bytes, and
BLAKE3 digest on both CI determinism lanes (`x86_64-linux`, `aarch64-darwin`).

## Evidence class of outputs

Unqualified schema and wire-contract encodings (`v0`). Schema decoding proves structural validity
and type-level boundary separation; runtime process custody, seal signing, episode execution, and
leak audits belong to `BD-147`, `BD-148`, `BD-155`, and `BD-329`.

## Validity domain

Hydrotest M1–M2 v0 schemas (`franken.gym.<object>.v0`, `schema_version = 0`) frozen at M1 by
`BD-177`. Post-freeze schema changes require `v1` with N and N-1 readers.

## Oracles

- Frozen golden vectors under `fixtures/gym/<object>/v0/*.bin` + `*.json` + `fixtures/gym/manifest.json`
  with pinned BLAKE3 digests across all nine schemas (including discovery vs. confirmation and
  pre- vs. post-retirement access pairs).
- Unit, 10^4-iteration encode/decode and insertion-order property tests, negative tests, compile-fail
  doctests, and `tests/e2e/bd146_contract_v0_roundtrip.sh` emitting `FMT-TESTLOG-1` (`BD-042`).

## Known gaps

- Scorer custody, OS nonce drawing, `EpisodeBinding`, and Ed25519 `SealReceipt` signing belong to
  `BD-148` (`fpline-gym-scored`).
- World-step loop, discrete-event clock, and checkpoint/resume belong to `BD-147` (`fpline-gym-world`).
- `SimAct` tokens and effect automaton belong to `BD-149`; independent verifier `fpline-gym-verify`
  belongs to `BD-329`; M2 `ShadowMember`/`ScenarioCard` population belongs to `BD-186`; contract
  freeze in `CELL-DEC` belongs to `BD-177`.
