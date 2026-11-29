# Round 8 lead decisions: the defects found in polishing round PR3

**Input.** `planning/review/R8-from-beads.md`, the PR3 lead integration, Part A. It holds 18 findings: 5 class M,
already fixed in the drafts; 1 class R; and 12 class N.

The trend across rounds is 188 findings from PR1, 36 from PR2 and 18 from PR3.

- **L8-01 · BDF8-15, scoped check 3 (option 1).**
  - At M1 and M2, GATE-TRF-06's checks 1 and 2 are the stage pass rule over the declared scope.
  - Check 3 runs only on renders that already exist for that scope. Otherwise the stage records a typed pre-render
    disposition and claims no render parity.
  - M4 keeps the full zero-drift check, BD-258's render, BD-373's verification and the withholding on failure.
  - BD-165 and BD-189 carry the disposition.
  - The ruling is additive: it moves no deliverable into M0–M2, and the firewalls are unchanged (L6-04).
- **L8-02 · Correction to L7-05.** L7-05 called the 625/711 registry mirror complete. That was wrong: the canonical
  table in REGISTRIES §1.3 lacked rows 625 and 711, and still named 704 `BasisLinkedNegotiated`.
  - The lead added rows 625 `AdvisoryTrialProtocolUnregistered` (§36.8) and 711 `DecidableUndueDiscrimination`
    (§19.9). The lead renamed 704 `NegotiatedFormulaUnauthorized`, the name round 5 gave it.
  - The lint now counts 268 canonical codes, with 0 errors and the 22-warning baseline.
  - Any bead that cites 266 codes, or the old name of 704, is refreshed in PR4.
- **L8-03 · Bead consequences.** These go to `planning/review/R8-bead-actions.md` for PR4. They include the class-M
  quoter audit of `R8-from-beads.md`.
- **L8-04 · BD-171 (GR3-07): no split.** The plan keeps M1 at task granularity, and the proposed children overlap.
  A split would not shorten the longest chain. BD-171 stays one task; its high betweenness is coordination, not a
  defect.
- **L8-05 · BD-170's wording (PR3 Part B ruling 2).** This follows BDF8-10's class-M fix in the plan. BD-170's body
  and title say it is "in no M0–M2 acceptance closure", not "outside every closure". The BD-205 → BD-170 edge stays,
  and the §57.6 firewalls are unchanged. PR4 applies this in BD-170's batch.
- **L8-06 · BD-036's registry columns (PR3 Part B ruling 3).** `refusals.toml` keeps exactly the row shape in
  §44.2. The proposed `owner`, `cause` and `status` relations stay outside the row, as typed relation checks in
  BD-036's validator over the existing columns and the owning sections. A new row column would change a durable
  format, and it needs a plan change and an ADR, not a bead edit (L6-05).
- **L8-07 · The registry mirror holds all 272 codes.** This finding came from PR4 B01 and was verified by script. The
  canonical table in REGISTRIES §1.3 also lacked the round-5 allocations, so the lead made three changes:
  - added rows 125 `ParameterFamilyMismatch` (§12.10), 159 `MakeupCreditOverdrawn` (§16.3.8), 542 `WriterDegraded`
    (§39.3) and 543 `AccessAuditUnavailable` (§45.3);
  - renamed 344 `GrantConditionsExceeded`, the name round 4 gave it;
  - corrected the stale count in P2 §7.6 and P8 §57.3 from 268 to 272.

  The lint now parses 272 canonical codes, with 0 errors. In PR4's lead integration, BD-009 and BD-018 (and any bead
  that cites 266 or 268 as the target) are refreshed to 272. The historical 266-row receipt is kept as provenance.
