# fpline-cli

- **Authoring bead:** `BD-045`
- **Earliest consuming bead:** `BD-046` (`fpl-bd-046-k82`)

## Purpose

Expose installed Faceplate commands through the `fpline` binary. This BD-045
slice serves the public, build-time foundation policy snapshot and its schemas.

## Inputs

`fpline stack show [--row ID]`, `fpline stack show --schema`,
`fpline stack show --help`, and `fpline robot-docs [--verb ID | --noun NAME |
--cluster NAME]`. The row argument is an enum generated from the embedded
`franken-stack.lock`. Output selection accepts `--json` or `--human`.

## Outputs

One flushed FMT-ENV-1 terminal line on stdout. TTY or explicit human output
adds text on stderr. The stack result includes the public row fields, exact
source digest, stale marker and access-record status. Help and discovery return
their own metadata envelopes. `--schema` returns the stack result envelope
schema under `data.schema`.

## Invariants

The binary reads no ambient files, session, wall clock or network. Snapshot
rows are sorted and only the explicit public columns are copied. Current
entitlement and existence of private runtime records are never consulted.
The schema, argument parsing, row enum, help and discovery use one joined
catalog. Protected flags use the shared hard-false envelope type.

## Refusals

Invalid input exits 2 with a `faceplate.diagnostic` parser result. A malformed
embedded catalog or snapshot exits 5. A diagnostic carries no submitted
argument or domain refusal code. Broken stdout exits 5 and can leave a
truncated response. A missing terminal frame has no valid outcome.

## Determinism class

Exact on a given embedded lock and catalog. No request creates or changes state.

## Evidence class of outputs

Build metadata about authored policy pins. A gate name identifies a dependency
on that gate. It confers no admission or production-verification status.

## Validity domain

Public metadata in this build only. Shadow is the offline framing mode.
`anchor` is null because no runtime snapshot was read. The source content digest
identifies the public build snapshot independently of service availability.

## Oracles

`tests/offline.rs` runs the real binary, checks the shared stream decoder,
compares the rows and digest with the lock, and exercises schema discovery,
output selection, unknown options, private-looking arguments and shell delimiters.

## Known gaps

BD-045 remains open for daemon transport, anchored snapshots, service reads
and writes, eligible refusal continuations, pagination, timings and integration
qualification. The build-local catalog describes the installed command slice.
