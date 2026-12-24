# AGENTS.md: franken_pipelines implementation rules

These rules bind every agent working in this repository. The workspace rules in `/Users/jemanuel/projects/AGENTS.md`
also bind, and they win any conflict:
- never delete a file;
- no destructive git (no reset, clean, stash, checkout of others' files or rebase);
- cargo only through the rch shim;
- signal only processes you started.

## Git branch & worktree discipline (mandatory)

- **Never use git worktrees for any reason.** Do not run `git worktree add` or create auxiliary working copies, scratch clones, or per-bead worktrees.
- **Work directly on `main` in `/Users/jemanuel/projects/franken_pipelines`.** Do not create feature branches for implementation work; commit directly on canonical `main` (and keep `master` mirrored to `main` when pushing to `origin`).
- **Coordinate edits via Agent Mail file reservations** (`file_reservation_paths`) and explicit `git add <paths>` commits on `main`, never via parallel worktrees.

## What is the spec

- **The beads are the specification and the task graph** (`br`, prefix `fpl`; the plan id is in `external_ref`,
  for example BD-001). Read your bead in full with `br show <id> --json --lock-timeout 60000` before writing code.
- **The plan.** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` is the reference. Precedence follows §0.8.
- **Do not edit the plan, `planning/` or other agents' beads.** If a bead is wrong or impossible, mail the
  orchestrator. Do not route around it.
- **Bead-polishing workers are the exception.** Workers given a `planning/beads/polish/` brief follow that brief, not
  the implementation loop below.

## The loop for each bead

1. **Claim.** Take only a bead the orchestrator assigned you, with
   `br update <id> --claim --actor <YourMailName> --lock-timeout 60000`. You hold one bead at a time.
2. **Reserve.** Reserve the paths you will edit through Agent Mail (`file_reservation_paths`, reason `BD-nnn`).
3. **Write the code and the tests together.** Write the real code and every test the bead lists (unit, property,
   golden, negative and e2e, with its NDJSON logging), in the same bead. Map each acceptance criterion to the test
   that proves it.
4. **Check only.** You may run `cargo check -p <your crate> --all-targets` (rch offloads it). Do not run
   `cargo test`, `cargo build --workspace` or a workspace-wide clippy. The orchestrator runs tests centrally;
   this is the code-first rule, and it keeps the build fleet uncontended.
   **E2E scripts run through cargo.** Local compiles are forbidden, and rch refuses to return a Linux binary to
   this Mac, so a script that builds and runs a binary locally cannot run here. Give every `tests/e2e/*.sh` a cargo
   integration test in the owning crate's `tests/` (for example `xtask/tests/e2e_bd_001.rs`). The test runs the
   script with the binary path from `env!("CARGO_BIN_EXE_<bin>")` (for example `XTASK_BIN`) and asserts success.
   The script must not call `cargo build` when that variable is set, and may use only tools a Linux worker has
   (bash, python3 stdlib, coreutils).
   **Smoke-run every e2e script before hand-off.** Run it once on this Mac as
   `XTASK_BIN=/usr/bin/false FPLINE_TESTLOG_OUT=<scratch path> bash tests/e2e/<script>`. This compiles nothing.
   Every xtask step fails, which is expected; what you are looking for is a Python or bash error (a traceback, a
   wrong name, a validator assertion), which must not occur. Report the smoke run under "ran". It is not evidence
   that any step passes.
5. **Commit.** Commit only your bead's paths: `git add <explicit paths>`, never `-A` or `.`. Run
   `ubs <changed files>` first. The message is `BD-nnn: <what changed>`. Do not push; the orchestrator pushes after
   verification.
6. **Hand off.** Set the status to `batch_pending` with
   `br update <id> --status batch_pending --actor <YourMailName> --transition-comment "<commit sha; files; tests;
   acceptance map>"`. The tracker policy (`.beads/policy.yaml`) refuses any other path to closed and refuses
   self-closes.
   Then mail the orchestrator, PeachKite, in thread `BD-nnn`. Release your reservations.
7. **Rework.** If verification fails, the bead returns to you as `rework` with the exact failure. Fix that failure
   and hand off again.

## Honesty floor (violations are reopened and reported to the owner)

- **No placeholders.** No `todo!()`, `unimplemented!()`, stub returns, "for now" fakes, hard-coded answers or
  tests that assert nothing.
- **No substitutes.** No mock standing in for the thing under test, and no fixture presented as live evidence.
- **Never weaken a test, check, tolerance or acceptance criterion** to get green.
- **Never close a bead.** Only PeachKite closes, citing an rch test run.
- **Never move acceptance out.** Do not split in-scope acceptance into a new bead to finish early.
- **No unrequested beads or process artifacts.** Do not create beads without the orchestrator's agreement. Do not
  write reports, certificates, ledgers or dashboards unless the bead names them.
- **Report exactly what you ran and what you did not.** "Not run" is an acceptable answer; a guessed result is not.

## Licence rider (frankensim/LICENSE:18–44)

Covered work is building, testing, benchmarking or executing code that derives from asupersync, fsqlite or
frankensim. Any covered work needs the owner's recorded OPEN-001 question (b) decision, and a roster row in
`docs/delivery/roster.toml` that the decision covers (BD-001). Question (b) is recorded in
`docs/delivery/decisions/odr_open_001_b_20261202_01.md` for the listed roster (questions (a) and (c) remain open).
The owner has lifted the rule that kept frankensim code out of M0–M2. The rider still applies to that code, and the
`xtask` scope, lift and closure checks still refuse it until someone updates them for its first use in a product crate.
Agents outside a covered roster row may take only uncovered beads.

## When you have no assignment

Review the code that has already landed, and file defects to PeachKite by mail with the file, line and a failing
case. Look for:
- mocks and stubs (mock-code-finder);
- lock and await hazards (deadlock-finder-and-fixer);
- logic bugs (multi-pass-bug-hunting).

Do not invent work outside the beads.
