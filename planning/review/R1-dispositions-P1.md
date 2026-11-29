# Round 1 dispositions: Part I (thesis)

Integrator: round-1 P0+P1 integrator. Bundle: `planning/review/R1_bundle_P1.md`. Lead decisions:
`planning/review/R1_LEAD_DECISIONS.md`. Line numbers are those of `planning/draft/P1_thesis.md` after integration.
None of these items re-opens a §D or FINAL decision, so none goes to the lead.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc2-01 WorkflowCards | agree (lead) | New §5.3, with the WF-01..WF-09 table and its rules, lines 711–752. BET-08 gains GATE-ROBOT-02 and an M4 workflow falsifier, line 301. NS-06 links its M2 fixture to WF-04, lines 614–620 | Accepted, with the ids as given. Lead adjustments applied: WF-01 uses `company agenda show`; `workflow` is a utility noun with `list`, `show` and `run`; `workflow run` behaves like `question run` and never runs `admin`. One addition: it stops at the first `prepare` **or `record`** step, the same rule R1-cod1-17 gives `question run`, so that "behaves like" stays true. A `record` verb writes to the authority log. I also added a Why/Alternative line (S1 justification rule), the item's fallback rule for steps whose renderer is not yet built, and a one-line summary of GATE-WF-01 and GATE-ROBOT-02. I checked that the cited ids exist: DC-R1, DC-L1, DC-O3, test T4, `stp_`, `drf_`, `dsa_`, `igp_`, `cpg_`, `xop_`, `rgc_`, `abn_`, `cbr_`, `aqc_`, `rfd_`, `pev_`, SCN-OSN-01, SCN-COLD-02, SCN-MNA-01, `stamp calendar show`, `stamp draft prepare`, `books close`, `company diff`, §17.3.6 and §28.2. `rcl_` and SCN-DECLINE-01 come from R1-cc2-04 and -13, which the lead accepted. |
| R1-cc2-02 Binding sources, ADR-LEAD | agree (lead) | Part I opening points to Part 0's §0.8, lines 4–5. Finding 2's flag bullet cites ADR-LEAD-01, line 117. §3 cites the §44.3 verb registry and ADR-LEAD-03 and -06 in place of "REGISTRIES.md and the lead's decisions", line 331. §0.8 itself is in P0 | Accepted as written. The pointer reads "Part 0 section 0.8" without the section sign. PLAN_SPINE S4 does not list 0.8, so a single-file lint of P1 reports "§0.8" as XREF-BROKEN (3 errors). See the registry requests. |
| R1-cc2-03 D-21 rule and budget stated once | agree (lead) | Finding 5: the first four bullets become two, lines 158–165. NS-01 Limits points to §30.5, lines 529–531. §1.6 item 5 points to §33.6, line 236 | Accepted. The canonical text in P4 §30.5, §33.5–§33.6 and §34.5 is untouched, for the statistics track. Two wording choices. (1) Finding 5's OPEN sentence now carries the binding PLAN_SPINE B7 status: D-21 and D-24 are frozen but not converged, and no published rank or G interval relies on them until `OPEN-GYM-STAT-1` closes. This is stricter than "claims stay within the registered generator family", and both bind. (2) Limits drops its 30-year sentence, because NS-01's After now states it (R1-cod1-27). |
| R1-cc2-05 Company agenda | agree (lead) | §3: new Q-AGENT-07 row, line 347 | Accepted, with the lead's rename to `company agenda show`. The refusal 610 is written with its registry name, TruthWorldTool. P5 adds the verb and the Agenda row; P7 adds GATE-AGENDA-01. |
| R1-cc2-07 BET-13 and GATE-WORK-01 | agree (lead) | §1.3: the "massive … efficiencies" row adds BET-13 and the COS-embedded A&G bound, line 84. §2: new BET-13 row, line 306 | Accepted, with the proposed ids. I checked the COS-embedded claim against P3b §19.7.3: O&M savings on recourse service are kept until reset, and A&G is O&M. I also took the item's own anti-gaming guard into the falsifier: the baseline tasks and reviewers are fixed in the registered `rdt_` trial before any agent draft is seen. P5 adds `auth docket`; P7 adds GATE-WORK-01. |
| R1-cc2-09 Stale notes | somewhat (lead) | §5.2: the OPEN-THESIS-3 row becomes a one-line tombstone, line 702 | The stale text ("still awaits the ten-flag decision") is removed, but the row is kept as a tombstone, not deleted. Two reasons: §0.3 says retired ids are tombstoned, and P4 §37 (P4 line 1528) still cites OPEN-THESIS-3. P7 removes its §54.3 copies. OPEN-THESIS-2 stays defined in §5.2, because §3 cites it. |
| R1-cc2-15 Part I points to the never lists | agree (lead) | §1.9 becomes a two-line pointer, lines 282–283. NONGOAL-002 gains KILL-LIVE-CR and NONGOAL-003 gains ADR-LEAD-01, §6.5 and GATE-CORE-02, lines 474–475. New ANTIGOAL-013 and -014, lines 502–503 | Accepted. I checked that FPLINE-REF-346 RealPipelineNamed is in REGISTRIES, and that ANTIGOAL-014's run-manifest default is P7 OPEN-001's own default. §1.9 keeps "not policy text alone". The P0 side, §0.4, is in R1-dispositions-P0. |
| R1-cc2-19 Checked, no change | agree | None | Nothing to apply. |
| R1-cod1-01 Frankensim lifts | somewhat (lead) | None in P1 | Under the lead's ruling only the closure-inspection part applies (P5 §43.4), plus a conditional alternative in OPEN-001 (P7). Finding 6 already says that the rider is in asupersync too and that "no dependency posture removes the exposure". The P1 match is a table separator. |
| R1-cod1-07 Cross-epoch handoff fixture | somewhat | NS-06 TARGETs, lines 614–620 | Applied: the D-12 fixture is stated as a paired change of only the dated expiry. The workflow rehearsal runs as WF-04 under GATE-WF-01 at M2, on scripted controllers: find the expiry, assign a named function with a deadline, RateBasis and capture clause, prepare and compare with doing nothing, and pause and resume with the same open decision. A fresh agent carries WF-04 at M4 (GATE-ROBOT-02). Left out: (a) a fresh LLM agent as an M2 acceptance condition, which would put agent performance inside the M2 program gate and clash with GATE-ROBOT-02 at M4; (b) "reconcile the receipt into the next rate review", which is WF-02's chain; (c) the M4 walled-principal repeat with a company-level budget, which no gate specifies. P5 owns the bare `fpline` row. |
| R1-cod1-08 Stable world namespace, mode parity | agree | NS-11: After and TARGETs, lines 675–683 | The defect is real. P2 and P5 put the world in every `fpline1:` key (INV-SUB-29), so verb calls cannot be byte-identical across modes. NS-11 now says that the canonical intent and the result or refusal schema are identical, and that the adapter binds the world and deployment fields of the key. D-01's identical verbs, effects and refusals still hold. "No mint outside Live" becomes "`fpline auth mint` succeeds only in Live", because the gym's sealed approver also mints. This depends on P2 applying its §6.3, §6.4 and GATE-CORE-04 side (see the cross-Part notes). |
| R1-cod1-17 Recipes at one snapshot | agree | §3 `question run` paragraph, lines 321–326. NS-10 After: "prepare or record", line 667 | `record` verbs write to the authority log (P5 §44.3 "Five classes"), so a read verb must not run one. A recipe that reads two implicit anchors can mix vintages. Applied: one pinned authorized anchor; typed slots; only read and side-effect-free compute steps; a stop at the first `prepare` or `record` step with a typed `next_action` and its preconditions; CI rejects `admin` steps; budget. I kept the term `next_action` so that the lead's `workflow run` wording still matches. |
| R1-cod1-18 Held-out agent tasks | agree | BET-08 falsifier, line 301. Coverage rule, lines 426–430. NS-10 TARGETs, lines 668–670 | Tasks drawn from the registry and reworded can be passed by lookup, and "no authority writes" cannot tell a sandbox draft from a prohibited transition. Applied: 20 held-out, independently written tasks; expected results and forbidden transitions frozen first; "unauthorized authority write"; the A/B judged on preregistered outcome and resource metrics. I used "unauthorized authority write", to match the item's own P5 GATE-ROBOT-01 text, instead of "crosses its registered authority boundary". |
| R1-cod1-19 Durable watch cursor | somewhat | NS-03 After, lines 561–564 | Applied: the new filing vintage opens a durable watch item whose receipt links the screen rerun, the packet move and the resolutions, with pending or refused legs shown (§39.8). Left out: replacing "persistence" with "a same-input baseline". The text keeps D-26's own wording, "persistence or a consensus baseline". P5 owns OB-WATCH and the watch rule. |
| R1-cod1-22 Series provenance manifest | somewhat | GOAL-007, line 444 | Applied: a homogeneous typed series may share one addressable header, with per-member overrides. Left out: dropping "with an evidence class, a knowledge state and an unknown-unknowns term". That clause is D-07's content and stays. P2 (§8) and P5 (§44.7) own the rest. |
| R1-cod1-27 Succession and long-horizon playability | agree | NS-01 After, lines 519–525 | NS-01 promised "[G_lo, G_hi] per qualified cell" for a 30-year run that no qualified protocol covers. Under the PLAN_SPINE B7 status that cannot be published. Applied: succession handoffs from walled checkpoints (D-22); a private, model-conditional debrief that gives each column with its qualification status; a published rank or G only after `OPEN-GYM-STAT-1` closes and `OPEN-GYM-LONG-CONFIRM` has a qualified protocol. D-21 and D-24 are unchanged. |
| R1-cod1-30 Duplicate milestone table | somewhat | §1.5 ladder: the 9-row table becomes one paragraph that points to §55, lines 211–218 | Agreed that the table duplicated §55 and had already lost the KA-RB-05 fallback oracle. The reviewer's replacement also dropped the M2 gate timing, M3–M5 and the owner-default rule. The NS-01..12 headings carry milestone tags, so a thesis reader needs the outline. Kept: the 36-month timeline; GATE-PROG-01 at about 12 months; one clause per milestone; the firewall; the D-12 owner-default sentence. The §39.8 timestamp hunk is P5's. |
| R1-cod2-07 Allocation closure | agree | None in P1 | This is a routing artefact: the P1 match is a blank or separator `-` line. I did not judge the substance here. P3a and P3b own it. |

## Registry requests

- **BET-13** (in BET-01–20, free).
- **ANTIGOAL-013, ANTIGOAL-014** (in 001–029, free).
- **WF-01 … WF-09.** The `WF-` prefix is new (P0 §0.3).
- **Q-AGENT-07.**
- **Verbs.**
  - `workflow list|show|run`, as a declared utility noun `workflow`.
  - `company agenda show` (`company.agenda.show`, read), the lead's rename.
  - Both are defined in P5 §44.3.
- **Runtime prefix.** `wfr_` (WorkflowRun projection).
- **Gates cited by P1 and defined elsewhere.**
  - GATE-WF-01 and GATE-ROBOT-02: P5 §44.7 and P7 §52.3.
  - GATE-AGENDA-01: P7 §52.3.
  - GATE-WORK-01: P7 §52.3.
- **PLAN_SPINE S4.** Please add "0.8 Binding sources and precedence". Until then P1 cannot write "§0.8" and pass
  single-file lint.

## Cross-Part notes

- **R1-cc2-01.** P5 adds the `workflow` verb row and the Workflows reader-surface row, with GATE-WF-01 and
  GATE-ROBOT-02 in §44.7. P7 adds both §52.3 rows. P0 adds `WF-`. P1 §3 and §5.3 say that `question run` and
  `workflow run` stop at the first `prepare` **or `record`** step (R1-cod1-17). P5's §44.3 text and its Workflows row
  should say the same.
- **R1-cc2-05.** P5: the `company agenda show` verb row and the Agenda row. P7: GATE-AGENDA-01.
- **R1-cc2-07.** P5: `auth docket`. P7: GATE-WORK-01.
- **R1-cc2-03.** The other sides are P2 (§10.5), P3b (§19.7.4), P3d (§26.9), P8 (§55.5) and P9 (K.6). P4's
  canonical copies are untouched.
- **R1-cc2-09.** P7 §54.3 removes OPEN-THESIS-2 and -3. P1 keeps the definitions: OPEN-THESIS-3 as a tombstone,
  because P4 cites it, and OPEN-THESIS-2 as resolved, because P1 §3 cites it.
- **R1-cod1-08.** NS-11 now says "same canonical intent". If P2 keeps "byte-identical verb calls" in GATE-CORE-04,
  the lead must reconcile the two. The P1 wording follows the key grammar P2 and P5 already state (INV-SUB-29).
- **R1-cod1-18.** P5 rewrites GATE-ROBOT-01. If P5 rejects the rewrite, BET-08 and NS-10's "held-out" and
  "unauthorized" wording should revert.
- **R1-cod1-19.** P5: OB-WATCH and the watch rule (§39.7–§39.8).
- **R1-cod1-22.** P2: §8.1–§8.2, INV-CORE-13. P5: §44.7.
- **R1-cod1-07.** P5: the bare `fpline` row.
- **R1-cod1-30.** P5: §39.8.
- **§0.8 pointers.** Every Part applying R1-cc2-02 meets the same single-file lint error on "§0.8" until PLAN_SPINE S4
  lists 0.8.

## Lines before → after

`planning/draft/P1_thesis.md`: 722 → 752 (+30, +4.2%; the limit is +8%).

| Change | Lines |
|---|---:|
| §5.3 | +43 |
| BET-13 | +1 |
| Q-AGENT-07 | +1 |
| ANTIGOAL-013 and -014 | +2 |
| NS-06 | +4 |
| §1.9 cut | −19 |
| §1.5 cut | −5 |
| Finding 5 cut | −8 |
| Part I opening cut | −1 |
| NS-01 Limits cut | −1 |
| Small rewraps | net +13 |

Lint: `python3 planning/tools/plan_lint.py planning/draft/P1_thesis.md` reports 0 errors and 159 warnings. All the
warnings are XREF-NOT-IN-SET or NUM-UNLABELLED, the same classes as before. A joint lint of P0 and P1 also reports
0 errors.
