# fpline-service (`fplined`)

- **Authoring bead:** `BD-046` (`fpl-bd-046-k82`)
- **Earliest consuming bead:** `BD-281` (`fpl-bd-281-o15x`)

## Purpose

Ship the Layer-H `fplined` service binary with roles `daemon` (local Unix
domain socket, zero TCP listeners, zero outbound network I/O) and `harvester`
(sole outbound fetch role), integrating the Layer-R Trench (`fpline-runtime`,
`fpline-object`, `fpline-ledger`, `fpline-projection`), server-issued session
credentials, durable authorize-before-dedup idempotency, `doctor`, `log verify`,
paged `log show`, lane-scoped `anchor show`, `anchor diff`, reviewed
`repair prepare` / `repair run`, `cert show`, `explain`, `packet prepare`,
F1 Public snapshot export, and (under feature `m0`) wired domain verbs
`tariff ceiling`, `ratebase pct`, `ratebase kahn`, `forecast register` /
`forecast resolve` (with private `0o600` reveal vault), and `crosswalk normalize`.

## Inputs

Unix-socket NDJSON requests bearing server-issued `SessionCredential`, peer UID,
audience, verb ID, JSON argument object, and optional canonical idempotency key.

## Outputs

One schema-valid `FMT-ENV-1` terminal `Envelope` + designed exit code (`0` or
`2..=9`, never `1`) per request. `doctor` returns `{id, status, evidence, fix}`
rows including active BuildProfile (`m0` vs `m0-kill-fsql`), projection backend
(`fsqlite` vs `segments-only`), and `OPEN-SUB-13` candidate-only durability.

## Invariants

- **Shared-UID principal isolation (§44.5):** caller-supplied principal fields
  are never trusted; every call authenticates a MAC'd server-issued credential.
  Bumping `policy_epoch` terminates older sessions immediately.
- **Authorize before dedup (§44.4):** authentication, role checks, and surface
  checks execute strictly before idempotency lookup or replay.
- **No unreviewed repair (§44.6):** `repair run` requires interactive-human
  surface (`309` on MCP/Agent), a matching prepared digest, and unchanged heads
  (`561` exit 6 on drift); old segment generations are retained and replays
  never switch generations twice.
- **F2 damage discipline (§39.11):** proven uncommitted F2(a) torn tails can be
  quarantined with bytes preserved; F2(b) and F2(c) never auto-repair.
- **No listener (`OPEN-SUB-12`):** Unix domain socket only; no TCP socket.

## Refusals

- `305 WorldMismatch`, `306 RoleNotHeld`, `309 MintSurface` (exit 7)
- `540 ProjectionBehind`, `541 ProjectionRebuilding`, `542 WriterDegraded` (exit 4)
- `560 KeyConflict`, `561 StaleAnchor` (exit 6)
- `307 FlagAssertion`, `608 LateRegistration`, `617 ImproperScoringRule`, `618 BannedWording` (exit 7)

## Determinism class

`Exact` for ledger/projection/digest operations; `BitwisePortable` for framing
and anchor commitments.

## Evidence class of outputs

Service envelopes carry `FMT-ENV-1` hard-false flags and `OPEN-SUB-13`
candidate-only durability declarations pending `BD-109`.

## Validity domain

M0 BuildProfiles `m0` (`projection-fsqlite`) and `m0-kill-fsql`
(`projection-segments`), local Unix socket transport, and M0 contexts.

## Oracles

`tests/service_contract.rs` tests doctor checks, reviewed repair prepare/run
(including 309 MCP refusal, 561 stale head refusal, old-generation retention,
and idempotent replay), shared-UID principal isolation and policy-epoch
revocation, durable authorize-before-dedup idempotency (560 conflict + replay),
paged `log.show` cursor pinning under concurrent append + cursor-reuse refusal,
`cert.show` authorization, F1 Public snapshot export, restart projection and
forecast-vault replay, monotonic anchor numbering across restarts, `explain.id`
(including tombstone `381 -> 301`), `packet.prepare` wording enforcement, wired
M0 engines (`ratebase.pct`, `ratebase.kahn`, `forecast.register`/`resolve`,
`crosswalk.normalize`), and real Unix-socket client/server round-trips.

## Known gaps

Reference-host SLO-SUB-08 (`<= 5 s`) qualification belongs to `BD-282`; full
multi-process key matrix belongs to `BD-281`; power-loss durability
qualification (`OPEN-SUB-13`) belongs to `BD-109`.
