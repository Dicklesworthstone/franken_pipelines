# Round 5 amendment fragments: P3d (§25–§28)

Integrator: G06 (round-5 P3d). Per L5-02, a fragment is written only where a P3d-primary item cannot be applied
without contradicting binding text. Binding text means `planning/PLAN_SPINE_D_R2_STATS.md`,
`planning/PLAN_SPINE_D_R1_STATS.md`, `planning/PLAN_SPINE_D_B7_FINAL.md`, an ADR, `planning/PLAN_SPINE.md` §D, or a
round 1–4 lead ruling.

**No P3d fragment is written.** None of the nine P3d-primary items conflicts with binding text. I grepped each file
on 2026-11-28, as follows.

| Item | Binding clause checked | Result |
|---|---|---|
| C-10 ARO | PLAN_SPINE §D line 577 (`abn_` "with ARO"); no binding ARO recognition rule | No conflict. The record's states are Part-level design. |
| C-11 return metric | No binding definition of "return on rate base"; D-11's ROR/ROE vocabulary (INV-RB-02) is kept | No conflict. |
| C-13 build multiple | "build multiple", "KILL-OSN-MULT" and "8×" appear in no binding file (PLAN_SPINE line 540's "3–8×" is an event-weight ratio) | No conflict. |
| C-14 regime cohort | "GATE-OSN-REGIME" appears in no binding file | No conflict. |
| C-17 cohort wealth | D-40 (owner-captured PV after reset) is kept as the value basis; "per unit" appears in no binding file | No conflict. ΔW_cohort refines D-40's owner and does not replace it. |
| C-18 exact VOI | D-37 (VOI computed, never asserted) is kept. "VoiStatus", "EVSI" and a VOI "2·SE" appear in no binding file (R1-stats lines 327 and 333 concern other fixtures) | No conflict. |
| C-19 seller selection | D-41 (the eight records, `acq_` among them) is kept | No conflict. |
| C-20 Ratebase receipt | FINAL D-12 sets M0 acceptance (KA-RB-01 replays, KA-RB-02, -03, -04 and the D-11 mutation gate; "M0–M2 acceptance has no dependency on … FA integration"). FINAL D-30 (line 284) reads "By M1, produce an internal money-only outbox/adapter … An early adapter is optional behind the D-12 firewall." | No conflict. GATE-RB-05 adds a product receipt and leaves D-12's M0 acceptance unchanged. Requiring KA-FA-01/02/04 at M1 and making them optional at M0 follows D-30's text. |
| X-07 lab | No binding clause; L5-06 governs placement | No conflict. |

**Placeholder cited, not written here.** §27.1 doctrine 6 cites **AM-R5:C-01**. C-01 is P3b-primary (R5_ROUTING
line 61), so P3b's integrator writes it. It supersedes PLAN_SPINE §D line 596 (D-42, bullet 4): "Commodity
optionality applies only to G&P, intrastate systems and market-based storage." P3d's side keeps D-42's owner-held
scope and admits interstate basis exposure only through an authorized negotiated-rate formula (§15.3.1, §16.3.6).
The `Copies` list of AM-R5:C-01 should name P3d §27.1 doctrine 6 and §27.14's rate-form dimension.

The other secondary items (E-04, C-04, C-12, C-16, C-22, X-04) are owned by P2 or P3b. P3d applies only its side and
needs no placeholder for them.
