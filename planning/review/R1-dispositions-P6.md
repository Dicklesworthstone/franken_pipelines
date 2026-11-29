# R1 dispositions: P6 (Survey, the public-data lane: §46–§50)

Part file: `planning/draft/P6_survey_public_data.md`. Line numbers below are in the integrated file.

Sources checked on 2026-11-28, all with a generic client string:
- **FERC eForms Refresh page.** Read through the Wayback capture of 2025-12-24, because ferc.gov returns 403. The
  2022-08-26 notice says the RSS holds 650 current filings and gives month-qualified URLs such as `?month=5&year=2022`.
  The 2022-05-06 notice says the Public Submission History marks VFP-era filings converted to XBRL as "Migrated".
- **FERC eTariff Viewer Guide.** The July 2025 PDF, fetched directly (200). Its p. 3 disclaimer reads: "do not
  necessarily represent the rates or terms and conditions of service on file at a point in time". The guide itself is
  marked CUI//CEII.
- **CER compliance-with-conditions page and open.canada.ca dataset record** e8402029-…. It says "Data is updated
  daily", states that the original document controls, and gives OGL–Canada as the licence.
- **AER copyright and disclaimer.** Noncommercial reproduction is allowed with attribution. Commercial
  redistribution needs prior written permission.
- **ODbL 1.0.** Clause 4.5(c): internal use is not to the public.
- **17 U.S.C. §105.**
- **ASSEMBLY_NOTES lead note on EBB backfill (OPEN-DLV-8).**

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc2-09 | agree (lead) | Nothing in P6 | The only P6 match is a generic table separator |
| R1-cod1-01 | somewhat (lead) | Nothing in P6 | Lead: closure inspection only, owned by P5 and P7. P6 has no lift rows |
| R1-cod2-07 | agree | Nothing in P6 | The only P6 match is a table separator. P3a and P3b own it |
| R1-cod2-30 | agree | Nothing in P6 | The match ("compiled graph.") is a line fragment. P6 §48 (l.646) and INV-DATA-13 (l.783) already match the merged contract ("never writes a compiled graph"). P3a and P3b apply the cut |
| R1-cod3-04 | somewhat | §46.3 eCollection row l.93; §47.9 `ferc.ecollection` l.533; KA-DATA-03 l.624 | The FERC claims were verified (V-wb) and put in the §46.3 catalog row with their tag. The harvester opens a gap when snapshots have no overlap and reconciles it month by month against the submission inventory. Migrated records are their own source class. SLO-RB-01 latency is reported apart from completeness. **Left out:** the reviewer's trimming of the first-gate cell (the KA-RB-05/official scope, D-11 freeze, T-5) and of the 650-item note. Both are kept |
| R1-cod3-05 | somewhat | §46.2 L0 l.77, L3 l.80; §46.3 eLibrary l.90; AccessTerms l.356; §47.5 l.417–430, AER fact l.435–437; INV-DATA-10 l.595–597; REF-344 row l.611; SynthesisCard l.813; OPEN-DATA-6 l.946–947 | The maximum class drops obligations (ODbL plus CC-BY owes both), so L0–L4 becomes triage. Each operation is checked against the transitive grants. An owner ruling cannot create a permission the rights holder withheld (AER needs written permission for commercial use; verified). §105 covers only government-authored works, so eLibrary filer content is per filing. **Left out:** dropping BCER and GEM from the L3 examples, the robots-result detail and `valid` from AccessTerms, and the Reason/Alternative lines. All are kept |
| R1-cod3-12 | somewhat | §47.7 l.452–464; INV-DATA-09 l.595–596; KA-DATA-04 l.625 | Four coordinates on each fact; operational as-known-at reads versus labelled historical reconstructions; amendment edges with scope; withdrawals and nils preserved; ambiguous overlays refused. **Left out:** removing the as-of formula, which stays as the source vintage rule inside the operational read, and dropping KA-DATA-04's Northwest p.521, p.331 and p.520 specifics, which are kept beside the new cases |
| R1-cod3-17 | agree | §47.3 Fetch l.371–374; §47.10 l.558–564; GATE-DATA-03 l.623 | Terms, path, scope and shared budget are revalidated per request and redirect. Cooldown persists across restart, and Retry-After is a minimum. Transport health is tracked separately from data coverage, and staleness keys on the last complete validated vintage |
| R1-cod3-18 | agree | KA-DATA-09 l.1155 | Enforces D-14 FINAL: the margin needs an independently bounded matched heat basis. A schedule/throughput ratio cannot identify heat content, so it stays a diagnostic. "From the backfill" now reads "from an approved backfill", since D-13 gates it |
| R1-cod3-19 | agree | §48.4 l.694–700; §48.6 l.726–739; GATE-NET-RECON-01 l.788; GATE-DATA-05 l.789 | Company relation and point identity are separate evidence. County mileage binds the complete matched aggregate of routes, and aggregate closure promotes no route. The Σ_c fit objective is aligned to Σ_r. GATE-DATA-05 reads "issuer-exact at point grain" |
| R1-cod3-20 | somewhat | §49.5 l.859–868; GATE-DATA-07 l.938 | Rejection after raking moves marginals (the two-cell example). Rules now restrict the support before raking, an infeasible card is marked unqualified, and validation reads the delivered distribution. **Left out:** deleting the 347 psig example. It was rechecked (2·52,000·0.250/30 × 0.40 = 346.7) and is kept with its Reason line |
| R1-cod3-24 | somewhat; posture hunk LEAD | §46.4 l.159–162; RetentionProbe l.359; §47.4 l.413; §47.8 posture l.487–490, steps l.500–510; `ebb.archive` cadence l.540; KA-DATA-10 l.626 | Applied: bisection needs monotone availability, so probes record served intervals, holes, pagination and relaunch boundaries; 2015-06-01 is the "first observed served day"; backfill keeps checkpointed receipts and a reserved forward budget; absent, unattempted, empty and expired windows are kept distinct; seeded variants for KA-DATA-10. Also added under the default: planning and replay from receipts, and the §284.13(c) index as its own snapshot source (D-13 FINAL). The stale §46.4 sentence ("D-13 … backfills first") now follows the lead note. **LEAD:** the posture hunk would also stop the bounded forward probe per dataset under the default. D-12 FINAL reads "No collection", but the ASSEMBLY_NOTES lead note (OPEN-DLV-8) allows that probe, and P3a l.1401/1813, P3b l.103/529/860 and P8 repeat it. The probe text is unchanged pending the lead |
| R1-cod3-25 | agree | §50.8 l.1115–1121 | Not a statistics-reviewer D-21/D-24 item, and it keeps D-26's 35-resolution threshold. Lag-one n_eff misses dependence at longer lags, overlap and shared batches, so blocks or a validated model are preregistered and lag-one becomes a sensitivity diagnostic |
| R1-cod3-28 | agree (P6 side) | §46.11 new row l.279 | The row was corrected against the verified sources: the CSV URL and dataset id, daily updates, the original document controls, OGL–Canada (L1) with the §47.5 grant check, and a CSV fixture still pending. The §27.5/§27.9 diligence-twin hunk is P3d's |
| R1-cod3-29 | somewhat | §46.3 eTariff row l.91 | The viewer is a discovery source, verified from the guide's p. 3 disclaimer. Each record binds to its order and effective interval, and designation is reviewed per record: a marked or ambiguous attachment stays out. **Left out:** collapsing the content column. The content list and "bulk per tariff" are kept, now "under recorded terms" |

**Registry requests:**
- **FPLINE-REF-344.** Its meaning widens from "licence blocks the requested publication" to also cover an operation
  outside its transitive grants (fit, vendor or model disclosure). REGISTRIES §1 should take the P6 row text at l.611.
- No new codes, verbs, gates or OPEN ids.

**Cross-Part notes.**
- **Lead (cod3-24 posture).** D-12 FINAL says "No collection", while the ASSEMBLY_NOTES/OPEN-DLV-8 note allows a
  bounded forward probe per dataset. P3a, P3b, P6 and P8 all carry the probe. One ruling should settle all four.
- **P3d.** cod3-28's §27.5/§27.9 diligence-twin hunk. cod3-12's §26.10 side, if P3d's bundle carries it.
- **P3a §11.15** owns GATE-NET-RECON-01, and its definition should match the comparable-scope rule.
- **P7 §52.** These rows should mirror the new pass text: GATE-NET-RECON-01, GATE-DATA-03, GATE-DATA-07, KA-DATA-03,
  KA-DATA-04, KA-DATA-09 and KA-DATA-10. P7's KA-DATA-10 row still reads "first served gas day".
- **P2/Plumb (§7.6, §9).** REF-208 now covers operational lookahead and unsupported reconstruction (INV-DATA-09).
  REF-221 is unchanged.
- **P3a and P3b** own cod2-07 and cod2-30. **P5 and P7** own cod1-01.

**Lines before → after.** 1152 → 1206 (+54, +4.7%; cap +92). Nothing deferred for size. Lint: 0 errors and 146
warnings (143 before; the added ones are XREF-NOT-IN-SET to §27.5 and §27.9, which are in P3d).
