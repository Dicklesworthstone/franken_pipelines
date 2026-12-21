# Crate Contract: fpline-automata

- Crate: fpline-automata
- Layer: K
- Subsystem: Trench, Plumb
- First ship: M0
- Bead: BD-028
- **Earliest consuming bead:** `BD-031` (`fpl-bd-031-2wa`)
- Direct dependencies: fpline-core, fpline-registry, fpline-time

## Purpose

Provide the data-driven transition automaton substrate (`registries/automata/*.toml`),
durable obligation registry (`registries/obligations.toml`), Tarjan SCC reachability
and livelock-freedom verifier, exact Petri P-invariant token conservation checker
(`reserved == committed + aborted + live`), and regulatory clock evaluators for
`OB-PIN`, `OB-OAC` (per NAESB cycle), `OB-NONOTICE` (strictly before 11:30 a.m. CCT
on D+3 plus ten business days after month end), `OB-SEAL`, and `OB-M0-STOP`.

## Inputs

- Bounded TOML automaton tables (`registries/automata/{posting,effect,harvest,episode,close,nomination}.toml`)
  and obligation metadata (`registries/obligations.toml`) parsed through `fpline-registry::profile`.
- Pinned gas-day calendars, TZif zone databases, and source-bound business-day calendars
  from `fpline-time` (no second calendar implementation and no wall-clock reads).
- Keyed `ObligationTransition` records replayed from the authority log by `fpline-service`.

## Outputs

- Immutable validated `AutomatonTable` with single deterministic `step(state, event)`
  and `VerificationReport` proving reachability and progress without trap SCCs.
- Deterministic `ObligationLedger` state, `ConservationSummary`, `QuiescenceRefusal`
  (`INV-SUB-14`), and canonically ordered `ObligationView` rows for `fpline obligation list [--live]`.
- Exact typed clock evaluations for `OB-PIN`, `OB-OAC`, `OB-NONOTICE`, and `PostingFact`
  quantity-class enforcement.

## Invariants

- Every state in an admitted automaton is reachable from `initial`, and every non-terminal
  state can reach a terminal state with zero non-terminal sink SCCs.
- Transition lookup `(from, event)` is deterministic; undeclared transitions refuse with
  zero state mutation.
- Exact Petri token conservation holds for every obligation kind after every transition
  and replay: `reserved == committed + aborted + live` (where `live` includes `overdue`).
- Replay identifies a transition by its key, batch, automaton digest and canonical
  body. Reusing the key with any of the other three changed gives `560 KeyConflict`.
  A terminal step must consume exactly one reservation by commit or abort.
- A foundation reservation uses the stack-lock row and the supplied observation
  date. The writer keeps the row, lock digest and age at reservation. A separate
  receipt for `mark_stale` (abort) or `reverify` (commit) records how the duty ended.
- A region cannot quiesce while any live obligation reservation lacks a durable persistence
  receipt (`INV-SUB-14`).
- `OB-OAC` is strictly per scheduling cycle `(gas_day, cycle)` and rejects any D+3 deadline
  (`§9.3`, MOR C079/C080).
- `OB-NONOTICE` best-estimate timeliness is strictly exclusive (`published_at < D+3 11:30 CCT`),
  preserving actual publication receipts and independent availability times; missing or
  wrong-jurisdiction business-day calendars suppress only the derived monthly revision
  deadline (`unavailable{missing_business_day_calendar}`) while preserving the obligation.
- A missed posting deadline moves an obligation to `overdue` and never resolves it;
  due clocks never fabricate availability.

## CELL-POST replay

The internal writer binds the original subject, date, cycle and quantity class.
The read handler replays the captured inputs through the same clock logic at the
requested anchor, checks the durable CAS body and compares the saved disposition
and evidence. Historical undated capacity rows remain undated.

A no-notice `post_timely` or `post_late` records the estimate and leaves a live
`revision_pending` reservation. A missing calendar can be supplied once through
`bind_calendar`. The read view keeps the original calendar input digest and the
replacement's effective interval, edition, rule and sources. A late revision
passes through `revision_overdue`. Each publication has its own receipt,
publication instant and independently recorded availability instant.

## Refusals

- `245 ScheduledAsMeasured` (exit 3): scheduled `PostingFact` offered where a measured
  quantity class is required.
- `507 FoundationStale` (exit 0 warning or exit 8 when freshness is required): `OB-PIN`
  cadence expiry; carries `stale_foundation`.
- `560 KeyConflict` (exit 6): conflicting transition body submitted under an already
  applied `transition_id`.
- `748 PostingMissed` (exit 3): `OB-NONOTICE` or `OB-OAC` deadline passed with no
  evidenced posting.
- Structured `AutomatonError` / `StepRefusal` / `QuiescenceRefusal` for malformed tables,
  unreachable states, livelock traps, illegal transitions, or unpersisted live obligations.

## Determinism class

Exact. All state sets, transition maps, Tarjan SCC traversals, conservation counters,
and calendar queries operate over sorted `BTreeMap`/`BTreeSet` structures and exact
integer timestamps with zero floating-point arithmetic and zero ambient wall clocks.

## Evidence class of outputs

Deterministic state-machine transitions, conservation proofs, and regulatory deadline
calculations over caller-supplied calendars and evidenced postings. Deadlines and
open obligations never attest that an external posting occurred or is available.

## Validity domain

Bounded by `fpline-registry::profile::MAX_BYTES` (4 MiB per TOML file), finite state
tables, and `fpline-time`'s proleptic Gregorian civil dates (`0001-01-01`..`9999-12-31`)
and pinned TZif snapshots.

## Oracles

- Pinned `America/Chicago` TZif snapshot (`iana-2026c`, BLAKE3
  `c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05`) via `fpline-time`.
- Order No. 809 cycle schedules (`TIM`, `EVE`, `ID1`, `ID2`, `ID3`) and Order No. 720
  no-notice D+3 11:30 CCT + 10-business-day month-end revision rules.
- Unit, metamorphic, negative, and conservation tests in `crates/fpline-automata/tests/obligations.rs`.
- `tests/e2e/bd-028-obligations.sh`, driven by the service integration test, uses
  `fixtures/obligations/` to compare 23 transition prefixes at three interruption
  points and to compare the final segment bytes across both restart schedules.
  These synthetic cases cover local recovery and do not establish external availability.

## Known gaps

- Full authority-log crash-matrix injection (`BD-031`), `CELL-MEAS`/`CELL-EP` obligation
  extensions (`BD-110`), `OB-WATCH` (`BD-111`), `OB-REGWATCH` (`BD-165`), and independent
  business-day replay (`BD-384`) belong to their downstream beads.
- `OB-SEAL` runtime staging transitions remain owned by `fpline-object` (`BD-024`).
