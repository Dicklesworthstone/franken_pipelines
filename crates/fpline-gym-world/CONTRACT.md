# Crate Contract: fpline-gym-world

- **Crate:** `fpline-gym-world`
- **Layer (§42.2):** E
- **Subsystem (§42.3):** Hydrotest (episode engine, DES clock)
- **kLOC target:** 18.0
- **First ship:** M1
- **Authoring bead:** `BD-147` (`fpl-bd-147-ckh`)
- **Earliest consuming bead:** `BD-149` (`fpl-bd-149-e8u`)
- **Status:** Partial. The local staging contract is distinct from integrated M1 acceptance.

## Purpose

Run a single Hydrotest episode in scorer custody. A decision consumes each admitted
turn once. The host can lose its reply or restart between any two operations and
reconstruct the same lane-specific result. The engine owns the simulated clock,
decision ordering, budget, review and obligation state, and committed log.

## Inputs

The scorer supplies the authenticated `Caller`, immutable `Registration`, private
`Journal`, and a `Domain` implementing the observation, validation, controller,
routing, dispatch and time-advance operations. Each operation works on private
candidate state. The host supplies elapsed run and turn seconds, metered tokens,
tool calls and wall seconds independently of the signed integer simulation clock.
Registration binds the canonical BD-146 episode, simulation alias, ordered seats,
submission limits, publication time, controller floors, model revision, event
identities and draw commitments, engine, seed, campaign and numerics policy.

The direct dependencies are `fpline-core`, `fpline-formats`, `fpline-gym-contract`,
`fpline-registry` and `fpline-time`. K/E domain engines enter through `Domain`.
Layer E has no runtime context, authorization engine, network, or filesystem
dependency. The service supplies the persistence boundary under `role-scorer`.

## Outputs

Task discovery returns public cards and budgets. A caller receives its own
`Cursor`, an opaque checkpoint handle, an opaque pending status, or a committed
BD-146 `StepResult` including its final observation. Evaluation omits reward.
The scorer alone sees the journal, checkpoint prefix, candidate state, full log
and `LocalReplay`. The CELL-EP boundary carries a commitment-only manifest,
an authorized BD-110 publication and the observed ledger receipt. Domain facts
retain their upstream evidence and units. No actuator instruction or independent
legal determination is produced here.

Public v0 records use BD-146 codecs. Journal and checkpoint version 1 are private
to the scorer and reject an unknown header or damaged prefix. The service test
emits BD-042 `fpline.testlog/1` NDJSON. The shipped version window starts
at 1. Rust and Python check v1 and refuse version zero. There is no shipped
N−1 reader until v2.
Installed robot transport and caller authentication belong to the host.

## Invariants

BD-149 shares `Release::stage` between the event engine and the scorer's
synthetic approval journal. The writer checks the proposed effect against
its prepared identity and records one use of the opaque token reference
per durable episode. The applied action may differ under a shield. The
engine never receives a signing key, persona law or token verifier.

- L-1 through L-3 and D-27 require a single-threaded, context-free engine,
  `#![forbid(unsafe_code)]`, zero nightly features and no `fpline-authz` edge.
- GYM-E1 through E5 preserve reset, final observations, disjoint end conditions,
  invalid traces and validation before and after earlier reservations.
- D-20, INV-SUB-32 and INV-SUB-33 keep pending status independent of a sibling's
  identity, submission, meter and timeout. A published deadline freezes missing
  turns before any staged effect. A retry checks authorization and the admitted
  body before inspecting the current queue or episode end.
- GYM-E10 through E13 and INV-GYM-10 freeze the engine, calendar, interrupts and
  draw identity. Log the proposer and any change to an applied action.
- Only the committed cut advances the clock and spends attention. An open
  nomination, dig, filing draft, filing act or effect survives restart until its
  matching source settles. A refused review can settle without dispatching.
- The host must handle cancellation, crash, partition and lost acknowledgements
  by reopening a verified prefix. A storage fault cannot become an in-model loss.
  LabRuntime orders protocol events. It supplies no numerical time or randomness.

## Refusals

The following numbers have prefix `FPLINE-REF-`. Correct malformed input (201),
use Gym mode (305), or recover the original authorized lane (602). A different
body for the same key requires retrieving the first result (560). A fresh stale
request requires the authorized current cursor (561). Use a fresh episode after
termination (603), the correct registered handle for an unknown or foreign
checkpoint (604), and the frozen engine after a fidelity mismatch (605).
An unfunded takeover refuses and a step over budget truncates (606). Register a
missing consequence channel before running a new episode (607). Withhold invalid
or ineligible comparisons (614) and recover a verified checkpoint or publication
after a digest mismatch (621). Infrastructure interruptions have no model charge.

## Determinism class

The primary protocol class is **Exact**. Compare C0 integer columns with their
registered units and basis exactly. Compare C1 canonical trajectories bitwise
on the same ISA and frozen numerical policy. The scorer supplies stable draws
per component and event. A different execution number cannot allocate a new draw.
Transport timestamps and retry costs are outside the canonical result.

## Evidence class of outputs

Local staging evidence is unqualified for integrated GATE-GYM-RESUME-01.
INV-GYM-01 excludes training signals from evaluation. C3 and C4 comparisons
refuse. Invalid traces are preserved and withhold dependent comparisons. No
fixture, target, open decision or provisional rate creates a fact or score claim.

## Validity domain

Only registered simulations in G mode are admitted. Prescribed calendars use
integer seconds. Management calendars use the pinned Chicago gas-day deadlines,
weekly and monthly close, quarterly and annual boundaries, with subscribed
interrupts. Rates are provisional basis points with an explicit year in seconds.
Run time is capped at 3,600 host seconds, with no budget extension on resume.
Each request has at most 4,096 references. The local inventory example is in
integer Dth and carries no pressure, operational safety or tariff authority.

## Oracles

`fixtures/gym/world/discovery.tsv` has BLAKE3
`d07a3826230d42a7827164df48e5271bcd8eb2a06b0e1dad6a15c2e8ce1dc2fc`.
`tests/e2e/bd_147_golden.py` uses the pinned BD-146 discovery inputs and an
independent inventory balance. `tests/calendar.rs` checks civil time and
discounting. The service's `e2e_bd_147` integration target runs
`tests/e2e/bd_147.sh`. Its target is 1,000 paired local episodes with four crash
sites each, conflicting and duplicate arrivals, registered timeouts, nine
refusal controls, retained CAS evidence and separate verification of the log.
Only the observed test log can establish results.

## Known gaps

Runtime and cross-lane evidence remain separate from source and compilation.
BD-148 owns scorer identity, custody, signed receipts and the real TruthWorld.
BD-149 owns minted releases and SimAct, BD-156 the certified controllers, and
BD-157 OrgSpec. BD-154 owns full step conformance. BD-328 alone can issue the
integrated resume witness. BD-329 owns external replay verification. OPEN-GYM-5
remains open on the scope of the resource cap. Local recovery re-simulates
the journal from the initial state and checks the saved prefix.
