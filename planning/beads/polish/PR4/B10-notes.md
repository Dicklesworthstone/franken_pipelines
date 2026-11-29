# B10 bead polish, PR4

Reviewed all 32 live B10 work orders (`BD-244`..`BD-263`, `BD-372`..`BD-383`) against the reassembled round-8 plan (`COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`), the §0.8 binding files, `planning/draft/REGISTRIES.md`, `planning/review/R8_LEAD_DECISIONS.md` (`L8-01`..`L8-06`), `planning/review/R8-bead-actions.md` (`## B10`), `planning/beads/polish/PR3/B10-notes.md`, and `planning/beads/polish/PR3/LEAD.md`. Cross-model pass (Gemini following Codex's PR3 pass). The baseline checker passed 32/32 before edits. All 32 beads retain their WP-31 program and frontier scopes outside every `GATE-DLV` closure (§55.12, L5-06, L6-04).

Per `PR3/LEAD.md`, Section 1 separates **R8 carry-in edits** from **fresh PR4 findings** so convergence can be measured independently of R8 carry-in work.

## 1. Beads changed

Eight existing beads changed (`BD-244`, `BD-245`, `BD-248`, `BD-251`, `BD-252`, `BD-253`, `BD-257`, `BD-259`). Twenty-four beads were verified clean and left untouched to avoid churn.

### R8 carry-in edits (`R8-bead-actions.md` `## B10`)

- **BD-244** (`fpl-bd-244-xu8x`): applied `BDF8-04` (§57.7 rule 4) — replaced "blocks at 1.15× until a BUDGET-AMEND bead is approved" with the exact rule-4 budget mechanism (warn at 80%; `BUDGET-AMEND` ADR at 100% to raise the budget with a reason or split the crate; CI block at 1.15× of the governing budget under `BD-003`; an approved amendment changes the governing budget the ceiling is measured against and never waives the ceiling). Also cleaned up the resolved PR1 parenthetical on owning-object handles (`(Resolved by BDF-157 in §42.6.)`).
- **BD-245** (`fpl-bd-245-0b8p`): applied `BDF8-04` (§57.7 rule 4) — replaced "block at 1.15× until a BUDGET-AMEND bead is approved" with the exact rule-4 `BUDGET-AMEND` ADR / 1.15× governing-budget ceiling text. *(Also carries two fresh PR4 correctness fixes listed below.)*
- **BD-251** (`fpl-bd-251-lei8`): applied `BDF8-04` (§57.7 rule 4) — replaced "block at 1.15× without a BUDGET-AMEND bead" with the exact rule-4 `BUDGET-AMEND` ADR / 1.15× governing-budget ceiling text. *(Also carries a fresh PR4 verb-table completeness fix listed below.)*
- **BD-257** (`fpl-bd-257-c8b1`): applied `BDF8-04` (§57.7 rule 4) — replaced "a block at 1.15× until a BUDGET-AMEND" with the exact rule-4 `BUDGET-AMEND` ADR / 1.15× governing-budget ceiling text.

**Other R8 `## B10` audit items verified clean (no edit needed):**
- `BDF8-14` (`BD-263`, `fpl-bd-263-g9k6`): already uses exact `NumericalStatus = Exact or MonteCarlo{se, gap}` and `VoiStatus ∈ {Positive, Negative, Indeterminate{se}}`.
- `BDF8-15` / `L8-01` (`BD-258`, `fpl-bd-258-yujq`; `BD-373`, `fpl-bd-373-dwi6`): already retain M4 check-3 zero-drift renders, failure withholding, and WP-31 exclusion outside every `GATE-DLV` closure.
- `L8-02` sweep across all 32 B10 beads: zero hits for `266` canonical refusal codes, zero hits for `BasisLinkedNegotiated`, and zero hits for `gate run GSL`.

### Fresh PR4 cross-model findings

- **BD-245** (`fpl-bd-245-0b8p`, also edited above for `BDF8-04`):
  1. Fixed milestone contradiction in §7 (`Later generation fixture reuse`): changed "At the M3 decomposition, reuse BD-421 (`fpl-bd-421-bp7e`)'s versioned fixture schema" to **M4 decomposition**, matching `BD-245`'s M4–M6 milestone and its own §§1, 3, and 7.
  2. Replaced stale PR1 logging text in §7 (`gate is "GATE-SPEC-01" ... [DESIGN, proposed at polish PR1; no separate gate id exists], and "GATE-TRF-06"`) with the registered §52.3 stage keys `GATE-SPEC-01/M4-M6/generated-views` and `GATE-TRF-06/M4/full-lineage`, matching §6 and the round-6 acceptance block.
- **BD-248** (`fpl-bd-248-eorr`): removed stale "The lead decides; the alternative (a trait in `fpline-claim` implemented by `fpline-decide`) is recorded in the notes" from §4 Layering — that sentence directly contradicted the same bullet's `[DESIGN, BDF-165 and L6-07]` heading and the bead's `NOTES`, since `L6-07` (Group 12) already settled top-layer composition over neutral records.
- **BD-251** (`fpl-bd-251-lei8`, also edited above for `BDF8-04`): added the missing registered §44.3 / §50.9 row for `fpline survey pack-state register <scope> --disposition <suspend|reinstate> --expect-head <receipt>` (`record → pack_state`, pack admission principal only, no MCP tool, refusals `305, 306, 309, 344, 560, 561`) to the §4 verb table and updated §1's "three Survey verbs" phrasing so §1, the §4 verb table, and §4 `Audited pack state action` agree.
- **BD-252** (`fpl-bd-252-vptx`):
  1. Fixed false refusal-table claim for code `230`: replaced `(§13.15, evidence; §7.6 gives no name)` with `EvidenceCeilingExceeded` (§7.6 L2337; matches `BD-255`, `BD-379`, and `BD-260`).
  2. Fixed factually false claim in §4 (`Balance cell`) that `GATE-BLOW-01` "has no owning bead (lead proposal)": `GATE-BLOW-01` is owned by `BD-222` (`fpl-bd-222-0n26`, stage `GATE-BLOW-01/M4/balance-cell`, required by `BD-223` `GATE-DLV-04`).
  3. Replaced stale pre-R6 misquote of §23.14 (`"§24.9's engine where GATE-BLOW-03 has passed"`) and dead pointer (`"See the plan defect in the notes"`) in §2 with the live §23.14 text (`"GATE-HOOP-LDS-01, on §23.12's base release path; §24.9's engine consumes it and is never its prerequisite"`).
- **BD-253** (`fpl-bd-253-qo73`): updated two stale PR1 pointers ("plan gap recorded in the notes" in §2; "conservative reading, recorded as a plan ambiguity in the notes" in §5) to cite the now-binding §24.9 text (`GATE-GYM-STATREV-01/M6/tail-severity`, `OPEN-GYM-STAT-5`, and original preregistered natural-ensemble witnesses for all AM-38 harm predicates).
- **BD-259** (`fpl-bd-259-bs6y`): fixed wrong §7.6 refusal name in §4 refusal table — replaced `| 305 | Wrong mode |` with `| 305 | WorldMismatch |` (§7.6 L2325).

## 2. Beads created

Zero. All 12 first-gate test children (`BD-372`..`BD-383`) are already present and linked directly to `BD-042`; the remaining 8 later-stage epic test suites (`BD-245`, `BD-253`, `BD-254`, `BD-259`, `BD-260`, `BD-261`, `BD-262`, `BD-263`) remain deferred to their milestone planning rounds under `L6-06`, `L7-01`, `L7-03`, and §57.1. Plan ids `BD-732`..`BD-743` are unused. `planning/beads/polish/PR4/B10-created.jsonl` is empty.

## 3. Edges added

Zero. Every declared upstream edge is in place, every transitive dependency cited in §8 resolves through live graph edges, and the intentional soft/conditional non-edges (`BD-262` → `BD-246`, `BD-259`/`BD-260` → `BD-257`, `BD-256` → `BD-258`) remain documented.

## 4. Proposals for the lead

No new graph-mutation proposals. Prior deferred dispositions from PR1–PR3 remain intact (`P-B10-01`..`P-B10-17`, `L7-05` groups 6–8, and future allocation of a shared D-16a pack-framework task if X-08 expands beyond the single-phase liquid pack).

## 5. `[DESIGN, proposed at polish]` items

None added in PR4. Every PR4 edit aligns bead text with existing binding plan sections, registries, or rulings (`§7.6`, `§23.14`, `§24.9`, `§42.6`, `§44.3`, `§52.3`, `§57.7` rule 4, `L6-07`, `BDF8-04`).

## 6. Plan defects

**`COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §7.6 / §57.3 vs `planning/draft/REGISTRIES.md` §1.3 (`<!-- registry:refusals -->`) — refusal count and mirror drift (new fresh finding; do not edit plan here):**
1. **Four live §7.6 canonical refusal codes are missing from `planning/draft/REGISTRIES.md` §1.3** (all four are listed in `REGISTRIES.md` L1287–1288's R5 provenance note, but were never added to the §1.3 table):
   - `125 ParameterFamilyMismatch` (Plan §7.6 L2334; §12.10; cited in B10 `BD-257`, `BD-259`, `BD-260`, `BD-383`);
   - `159 MakeupCreditOverdrawn` (Plan §7.6 L2335; §16.3.8);
   - `542 WriterDegraded` (Plan §7.6 L2345; §39.3; exit 4);
   - `543 AccessAuditUnavailable` (Plan §7.6 L2345; §45.3; exit 4; cited in B10 `BD-258`, `BD-373`).
2. **Stale name for `344` in `REGISTRIES.md` §1.3:** `REGISTRIES.md` L254 still lists `FPLINE-REF-344 | 3xx | LicenceBlocksPublication` instead of `GrantConditionsExceeded` (renamed in Round 3 per `REGISTRIES.md` L1271 and live in Plan §7.6 L2340; cited in B10 `BD-246`, `BD-251`, `BD-262`, `BD-263`, `BD-374`, `BD-380`).
3. **Stale canonical count `268` vs 272 live codes in §7.6:** Plan §7.6 L2303 (`"all 268 codes"`) and §57.3 L21326 (`"The canonical acceptance count is the 268 codes in §7.6, including the round-6 allocations 625 and 711"`) reflect `REGISTRIES.md` §1.3's 268 rows rather than §7.6's own tables, which enumerate **272** distinct live canonical codes (268 + `125`, `159`, `542`, `543`).

Because §7.6 is ground truth under §0.8, the B10 beads citing `125 ParameterFamilyMismatch`, `543 AccessAuditUnavailable`, and `344 GrantConditionsExceeded` are correct and were not altered. Recommends a round-9 lead/registry sync to add `125`, `159`, `542`, `543` to `REGISTRIES.md` §1.3, rename `344` to `GrantConditionsExceeded` in `REGISTRIES.md` L254, and reconcile the 268 vs 272 count across §7.6, §57.3, and `L8-02`.

## 7. Verification and verdict

- `python3 planning/tools/beads_check.py BD-244 ... BD-263 BD-372 ... BD-383`: **32/32 clean**, `0` failures (`357` total beads, `1,430` edges, `0` nodes in cycles).
- `br dep cycles --lock-timeout 60000`: `0` dependency cycles.
- `bv --robot-insights`: `cycles = None` (`0` cycles).
- All 8 saved bodies in `planning/beads/polish/PR4/B10/` match BOTH live `br show --json` and `.beads/issues.jsonl` byte-for-byte.
- All 32 B10 beads match their pre-pass `id`, `status`, `title`, `priority`, `labels`, `issue_type`, and dependency edges identically.
- `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`, `planning/draft/REGISTRIES.md`, and all five `planning/PLAN_SPINE*.md` binding files match their pre-pass SHA-256 digests identically.
- §57.6 firewall audit across all seven `GATE-DLV` closures and `BD-240` (Ratebase release):

| Closure | Root | Prerequisites | Firewall violations |
|---|---|---:|---:|
| GATE-DLV-00 | `BD-107` | 124 | 0 |
| GATE-DLV-01 | `BD-184` | 232 | 0 |
| GATE-DLV-02 | `BD-204` | 280 | 0 |
| GATE-DLV-03 | `BD-215` | 297 | 0 |
| GATE-DLV-04 | `BD-223` | 307 | 0 |
| GATE-DLV-05 | `BD-226` | 309 | 0 |
| GATE-DLV-06 | `BD-231` | 314 | 0 |
| Ratebase release | `BD-240` | 92 | 0 |

**Verdict: material.** Eight existing beads changed (4 R8 `BDF8-04` carry-in fixes — 2 of which also had fresh PR4 fixes — plus 4 purely fresh PR4 correctness fixes across `BD-248`, `BD-252`, `BD-253`, and `BD-259`), zero beads created, zero edges added, plus one concrete plan/registry defect (`§7.6` 272 codes vs `REGISTRIES.md` §1.3 268 rows + stale `344` name) reported in §6.
