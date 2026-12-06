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
`forecast show` / `forecast resolve` (with private `0o600` reveal vault), and
`crosswalk normalize`.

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
- **Filing evidence and cuts (BD-026):** startup replay, `filing.get`,
  `filing.query`, and `packet.prepare` require an explicit verified CAS root,
  byte equality with the committed payload, and matching fact identity.
  A batch cannot supply two revisions of the same fact. An allowed older-cut
  fallback pins values, vintages, refusals, and retry actions to the actually
  served cut; damage outside an earlier selected cut does not contaminate it.
- **Forecast recovery (BD-038):** every committed forecast requires exactly one
  matching private opening. Resolution state comes from verified CELL-FCST
  records, with exact outcome bits, receipt variant and proof bytes, disclosure
  evidence, and void reason replayed against the committed digest and scores.
  Cached vault resolution flags are not authority. An indeterminate append
  retains its opening, returns `505`, and blocks fresh writes pending recovery.
- **Forecast review and corrections (BD-038):** `forecast.show` exposes the
  frozen registration, private opening, original resolution and ordered
  correction history only to its author or an authorized repair administrator,
  at the requested anchor. `forecast.resolve --correction` appends an evidenced
  `withheld` or `uncounted` disposition using an explicit same-world canonical
  `fc` key and the current proof digest as a predecessor witness. Every correction
  retains its evidence in CAS, extends the preceding proof, and preserves the
  original score. Restart and historical reads replay the chain; corrections
  cannot grant counted eligibility. Receipt authentication remains unverified.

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

`tests/filing_get_cut.rs` covers missing/corrupt sources, payload and subject
binding, duplicate revisions, and earlier-cut isolation. The unit regression
in `filing_read.rs` installs a replayed older projection to exercise an actual
readiness fallback. `tests/forecast_recovery.rs` covers all supported forecast
laws, both receipt variants, voids, missing/altered/duplicate openings, cached
flag tampering, incomplete resolution evidence, and indeterminate-write reveal
retention. These regressions are not power-loss or external-proof qualification.

`tests/forecast_lifecycle.rs` covers private opening verification, immutable
scores, multiple corrections and historical cuts, current proof materialization
on retries, sidecar loss, revoked reviewer privileges, validation before any
CAS mutation, broken or duplicated correction chains, missing evidence, and
indeterminate-append recovery. CLI parser and discovery regressions cover the
same fields and keep private forecast reads off the F1 Public snapshot path.

## Known gaps

Reference-host SLO-SUB-08 (`<= 5 s`) qualification belongs to `BD-282`; full
multi-process key matrix belongs to `BD-281`; power-loss durability
qualification (`OPEN-SUB-13`) belongs to `BD-109`.

Older filing records without retained CAS evidence and older forecast resolution
records without complete replay operands fail closed; recovery requires the
original evidence. Forecast replay verifies internal consistency, not the
signature or trust chain of an external TSA or transparency-log receipt.
