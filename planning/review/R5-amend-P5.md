# Round 5 amendment fragments: P5 (§38–§45)

Integrator: G08 (round-5 P5). Under L5-02, a fragment is written only where a P5 item cannot be applied without
contradicting binding text. Binding text means `planning/PLAN_SPINE_D_R2_STATS.md`,
`planning/PLAN_SPINE_D_R1_STATS.md`, `planning/PLAN_SPINE_D_B7_FINAL.md`, an ADR, `planning/PLAN_SPINE.md` §D, or a
round 1–4 lead ruling.

**No P5 fragment is written.** None of the nine P5-primary items (X-01, A-01, A-02, A-03, A-05, A-07, A-08, A-11,
A-12) conflicts with binding text, and neither does P5's side of the secondary items (C-03, P-09, A-04, A-06, A-09).
I grepped each binding file on 2026-11-28 for the clauses the changes touch. The terms were fsync, N−1, 24 months,
exit 1, AccessEvent, package id, budget and over-scoped, Armijo and merit, k_ij and reducing, gas day and 86,400,
retention, r_U and loss allowance, truncation, backup and restore, asupersync-executor, rustls and ring, and feature
unification. I also read R1_, R2_, R3_ and R5_LEAD_DECISIONS.

| Item | Binding clause checked | Result |
|---|---|---|
| A-01 ClosePolicy | PLAN_SPINE §D D-08 (line 357): "Title balances per system and period are reconciled at *period close* with measurement vintages … LAUF is the posterior gap between title and physical. It is a residual that is ranked and flagged, and never attributed to a cause the evidence cannot identify." FINAL KA-RB-04: "Keep filed LAUF and the D-08 reconciliation residual separate." FINAL M1 (line 86): "the fuel/retention ledger". | No conflict. The physical component's residual is the gap between measured custody flows and the physical inventory change, which is D-08's LAUF. Title reconciliation at close with vintages is kept as its own component. No binding text puts a tariff retention or loss allowance inside the conservation residual, so taking them out restores D-08 rather than amending it. |
| A-02 EquationSet | FINAL D-15 (line 134): "Use one spatial gas residual for isothermal or energy-coupled one-dimensional Euler with implicit θ time advance. The steady solve removes temporal terms in the same residual." PLAN_SPINE D-15 (line 421). | No conflict. One registered `EQSET-*` row per rung is the "one spatial gas residual". The R2 row's omission of the O(Ma²) convective flux is P3a §13.4's existing content, recorded as a qualified omission. No binding text requires every rung to retain it. θ range, step limits and the D-15 fixture table are unchanged. |
| A-03 Newton scaling | No binding clause names the merit function, trust region or stopping norms (Armijo, merit and τ do not appear in the binding files). B1 I-9 replay is kept. | No conflict. |
| A-05 Persistence contract | No binding clause on fsync count or flush ordering. SLO-SUB-01's 250 ms p99 and D-29 (single host) are kept. | No conflict. "One fsync per batch" was Part-level design. |
| A-07 Backup, restore, replay classes | D-29 (single writer, single host); no binding retention horizon ("24 months" appears in no binding file). | No conflict. Backups are copies of sealed cuts, not a second writer. The 24-month figure stays the `reexecute` default. |
| A-08 BuildProfile, TUI, TLS | D-27 (the eight Cx crates); FINAL D-28 (leaf admission per exact feature set, line 274); Appendix F.8 is Part text. | No conflict. The eight crates are unchanged, and the ftui feature stays off as F.8 already says. FINAL line 274 ("Qualify the selected Git revision and exact downstream feature set before consuming it") supports per-profile resolution. |
| A-11 LOC variance | MP §28 (external precedent, not binding); no binding budget protocol. | No conflict. |
| A-12 Audit and abnormal outcomes | MP §30 (external precedent); no binding exit-code text. | No conflict. The plan's own claim that reserving exit 1 makes a panic distinguishable was a factual error. A Rust main-thread panic exits with code 101 ([FACT], doc.rust-lang.org/std/macro.panic.html, accessed 2026-11-28). It is corrected in §44.2 and needs no fragment. |
| X-01 Specification compiler | L5-06 (program placement), D-27 (crate count). | No conflict. M3 first slice after its dependencies; no new crate; no M0–M2 acceptance depends on it. |
| C-03, P-09, A-04, A-06, A-09 (P5 sides) | D-10 and D-26 (time and disclosure), FINAL D-18 (GERG-2008), D-27, D-29, PLAN_SPINE §0.8 list | No conflict. |

No round 1–4 lead ruling mentions fsync, exit codes, AccessEvent, the budget protocol, TimeBasis, Armijo, the close
equation, reader versions, ftui's executor feature or truncation.

**Statistics.** No R1 or R2 statistics number moved, so no statistics sim needed rerunning. The four new P5 sims
under `planning/review/R5-sims/P5/` are arithmetic and numerical checks, not statistics amendments.
