# Reality check: baseline before implementation (2026-11-29, 19:30 EST)

Method: `/reality-check-for-project`, variant A. Code is the ground truth for where the project is; README and the
plan say where it promised to be. The next check, about six hours into the implementation swarm, is measured
against this file.

## Where we really are

**There is no product code.** The repository holds:
- the plan (24,506 lines);
- its review record (rounds 1–10);
- 362 beads with 1,555 edges;
- Python planning tools.

The 16 `.rs` and `.toml` files in git are scratch reproductions from the modes-of-reasoning audit
(`planning/mor/.mor/`), not product code. There is no Cargo workspace, `src/` or `crates/`, and no test passes,
because none exists.

| State | Beads |
|---|---|
| Open | 362 (185 tasks, 106 tests, 70 epics) |
| In progress | 0 |
| Closed | 0 |
| Ready now | 1: BD-001, the workspace skeleton (the graph's only root) |

The frontier is narrow early on. If each wave closed in full, the next waves would be 3, 3, 1, 1, 3 and 2 beads
wide. By milestone, the beads split m0 139, m1 110, m2 49, m3 19, m4 23, m5 8 and m6 14.

## Vision checklist (README and plan)

| # | Goal | Source | Status | Bead coverage |
|---|---|---|---|---|
| 1 | Plumb core: typed claims, evidence classes, typed refusals (272 codes), time and the gas day | Part II, §7.6 | NOT_STARTED | WP-01..WP-05 beads (M0) |
| 2 | The pipeline end to end: hydraulics, measurement, scheduling, tariffs, integrity, emissions, ledger | Part III | NOT_STARTED | WP-06..WP-28 beads (M0–M3) |
| 3 | Hydrotest gym: sealed worlds, null policies, scoring | Part IV | NOT_STARTED; rankings are gated | M2+ beads; GATE-GYM-STATREV-01 is open |
| 4 | Survey: free FERC/CER/PHMSA/EIA/eCFR data with provenance | Part VI | NOT_STARTED | WP-29/30 beads (M0–M1) |
| 5 | Agent-ergonomic CLI and registries (verbs, schemas, refusals) | §44 | NOT_STARTED | BD-097, BD-102, BD-183 |
| 6 | M0 delivery gate GATE-DLV-00 by Fri 2027-02-26 | §55.3 | NOT_STARTED | BD-107's closure |

No vision goal lacks a bead: the beads were generated from §57's table and polished in six rounds, which assigned
owners to the deliverables that had none. Two parts of the vision are deliberately gated, not missing:
- the gym's published rankings and intervals (frozen statistics, GATE-GYM-STATREV-01);
- the owner-only OPENs, each of which runs on its default.

## The five questions

1. **What is working?** The planning system: plan assembly and lint (0 errors), the bead checker (clean), the
   review and polishing pipeline, and a public repository.
2. **What is not?** Everything the product promises; none of it is implemented.
3. **What blocks it?**
   - The critical path is serial at the start: BD-001 first, then a frontier three beads wide.
   - Owner decisions run on defaults. These include licence-rider question (b), OPEN-NAMING-PUBLIC, OPEN-EBB-HARVEST
     and OPEN-DATA-KEY.
   - Model quotas.
   - The toolchain pin, `nightly-2026-08-31`, must exist on the rch workers.
4. **Would implementing every open bead close the gap?** For the plan's M0–M6 scope, yes, with two exceptions that
   are by design. The gym's rankings stay withheld until the statistics review closes, and the owner-gated items
   stay on their defaults until the owner rules.
5. **Goals with no bead?** None found. The beads are not at steady state: PR4 and PR6 were material in every batch.

## Build roster for this session (BD-001 roster note)

The owner directed on 2026-11-29 that a swarm of three agy panes (Gemini 4 Neon, xhigh) implements the beads.
Claude orchestrates and reviews. Licence-rider question (b), whether Restricted-Party model families may build or
test derived code, remains the owner's decision; this roster does not settle it.

## What the six-hour check should measure

- **Beads closed with proof.** Each closure needs a build or test that passed through rch, not a status change
  alone.
- **The M0 critical path.** BD-001, its wave (BD-002, BD-004, BD-232), and what that wave unblocks.
- **Real code only.** No stubs, mocks or ceremony (`/mock-code-finder`), and every test runs for real.
