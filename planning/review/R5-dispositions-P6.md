# Round 5 dispositions: P6 (§46–§50, Survey)

Integrator: G09 (Claude). Reviewer: GPT-family. This is a cross-family pairing, as L5-09 expects, with no departure.
Inputs: `R5_bundle_G09.md` (items quoted verbatim from `R5-ext1.md`), `R5_LEAD_DECISIONS.md` L5-01 to L5-10, and
`INTEGRATE_BRIEF.md`. I re-read the Part before editing. All edits use Edit; nothing was deleted and no other Part
was touched.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| P-20 (primary) · what route reconstruction may change | agree | §48.6 (l.800–842) rewritten. It points to P3a §11.3's five location objects, and the fit changes only `ReconstructedGeometry`. `SourceGeometry` is never edited (INV-DATA-08), and reported mileage is an observation. Restationing and recalibration leave county lengths unchanged. Error model M_c = Σ m_c(g_r) + e_c with a σ_c budget from named parts: rounding and basis, boundary vintage, simplification error, and slope (5% grade = +0.1249%). Objective with displacement priors Λ_r. A partial-coverage county adds no term and reports U_c, never spread. A county with σ_c above the bound is listed apart. Rival geometries stay separate hypotheses, with static-head spread per hypothesis. Also: section map row 48 (l.33); §46.5 NPMS row "county-total observation, with its error model" (l.175); §46.13 (l.346); recon verb output (l.882); the §48.9 GATE-NET-RECON-01 mirror made a pointer to §11.15 (l.892) | The old text minimized geodesic county length by moving only LRS events, which cannot change it. `R5-sims/P6/p20_route_reconstruction.py` shows restation and recalibration are bitwise invariant; a 0.300 mi vertex shift moves county A by +0.0221 and B by −0.0038 mi; two geometries share 10/10 mi totals 2.18 mi apart. I drafted a KA-DATA-14 for these fixtures, then dropped it: P3a's GATE-NET-RECON-01 already holds them (L5-10, one owning statement). |
| P-21 (primary) · three-year retention is a minimum | agree | §46.4 284.12(b)(3)(v) row (l.124); §46.14 OPEN-DATA-1 pointer (l.377); §47.2 `RetentionProbe` gains availability per interval {`served`, `purchasable{catalogue}`, `independently_archived{holder}`, `absent{evidence}`, `unknown`}, and `absent` needs positive evidence (l.395); §47.8 the wrong sentence replaced (l.569–579): Uri and Elliott are "unverified, not impossible", the catalogue is inspected before valuing, and acquisition is kept apart from contemporaneous publication under §47.7; KA-DATA-10 synthetic availability fixtures for ten-year retention, day 1,096 and admission (l.701); OPEN-DATA-10 reworded (l.708–712) | Re-read 284.12(b)(3)(v) in the eCFR versioner XML for 2026-11-25 (https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-18.xml?part=284&section=284.12, accessed 2026-11-28, SHA-256 a2cea7f9…8752). It says "maintain, for a period of three years … available in electronic form for a reasonable fee" and sets no ceiling and no deletion rule. The old inference did not follow from the rule. |
| P-22 (primary) · valid, qualified mixed-attribute copula | agree | §49.4 (l.936–978): an observation model per type. Continuous attributes are latent Gaussian; ordinal ones are latent with thresholds; nominal ones (seam, coating, material, joint) use explicit categorical conditionals; derived %SMYS, design pressure and hoop stress are computed, never sampled. "A valid R" requires a mixed likelihood fit, or a Higham projection with a receipt (eigenvalues, distances, subset sizes, tail changes). Selection, transfer and parameter uncertainty are three separate axes. §49.2 `DependenceModel` fields (l.915); KA-DATA-08 uses derived %SMYS (l.1144); new KA-DATA-13 (l.1146). Feasible-support-first raking is kept (L5-07) | `R5-sims/P6/p22_copula_validity.py`: τ = (0.6, 0.6, −0.2) gives eigenvalue −0.309 and Cholesky fails. The projection moves entries by up to 0.168 and moves the low–low 5% tail from 0.0253 to 0.0171. A complete-data seed has a PSD τ matrix but a sin-transform eigenvalue of −0.075. Swapping nominal labels moves E[x\|A] from −0.695 to +0.077. Quote checked in Zhao, Roeder and Liu (https://pmc.ncbi.nlm.nih.gov/articles/PMC4219653/, accessed 2026-11-28). |
| C-15 (primary) · canonical right histories first | agree | §49.7 (l.1055–1084): a `RightSpellPanel` built first, with identity lineage, eight dispositions with evidence, transitions estimated with delayed entry, interval censoring and competing events or else bounds, and Kaplan–Meier kept only as a diagnostic on a valid subset. HHI only on a declared market and exposure basis, with rights counted once. Unresolved identity widens bounds and never invents churn. §49.2 new `RightSpellPanel` row and a revised `ShipperPopulationCard` (l.918–919); section map row 49 (l.34); new KA-DATA-12 (l.1145) | `R5-sims/P6/c15_rights_and_p02_hoop.py`: raw-row HHI is 0.556 against 0.500 at right level. In a synthetic panel the old renewal rule finds 37.7% renewals, so it reports 62.3% churn against a true exit share of 29.9%. P3b §15.3.4 and GATE-MKT-02 already consume the panel by this name. |
| X-05 (primary) · operator-hosted validation packs | agree | New §50.11 (l.1429–1494). It sets out the status ([DESIGN], value [HYP]), owner and consumers (§20.5, §34.9, §14), and the `ValidationPack` (`vpk_`) contents. The `rcpt_` receipt of kind `pack_run` holds a salted input commitment and a coverage statement, and states that a signature changes authority, not evidence class (NL-3). Release goes by allowlist through a one-way file drop (INV-OT-01 to -03, D-35, refusals 343 and 344). Qualification is separate (GATE-DATA-10 at M4; a real-data run no earlier than M5 under `cond:OPEN-OPERATOR-SHADOW` after GATE-OT-01). Expansion is [HYP] post-M6 and reported per regime. Also milestones and dependencies, kill and retirement criteria, and OPEN-DATA-11. §50.9: three verbs (l.1349–1351), GATE-DATA-10 row (l.1374), the milestones line, and the open-items list (l.1384). Section map row 50 (l.35) | Covers every L5-06 element. M0–M2 are untouched. The D-12 M5 default holds: no real-data pack runs until the owner decides. |
| P-19 (secondary) · observable storage scopes, §46.6 side | agree | §46.3 Form 2 adds p.220 as an account schedule (l.94); §46.6 NGQS row (l.199) and a new paragraph with the three scopes (l.209–239); §46.10 PUDL row (l.288); §46.13 two rows (l.346, 349); INV-DATA-04 adds `not_observable{withheld}` (l.362); §47.9 `eia.bulk` and `eia.files` consumers (l.600–601); §48.2 EIA-191 field-ID scheme for the holder–operator–field–account bridge (l.733); §50.5 storage rows and the never-synthesize rule (l.1245–1251); FPLINE-REF-250 text (l.1357) | Sources, all accessed 2026-11-28. EIA-191 instructions, OMB 1905-0175, expiring 06/30/2024 (https://www.reginfo.gov/public/do/DownloadDocument?objectID=141988701) and expiring 07/31/2027 (the PUDL repository copy, SHA-256 cb5fa5e0…28f9): Part 3 and base gas are public, and working and total gas are protected. PUDL source on raw.githubusercontent.com, used because the rendered docs served a bot challenge, which I did not bypass. The Form 2 blank (https://www.ferc.gov/sites/default/files/2021-04/form-2.pdf, p.220 = PDF p.45). EIA monthly state storage (https://www.eia.gov/dnav/ng/ng_stor_sum_dcu_nus_m.htm). Naming the three gate fields belongs to §20.5. |
| P-02 (secondary) · physical vs legal, §49.5 side | agree | §49.5 (l.980–1018): mechanical feasibility and legal compliance are two tests reported separately. 192.619(a) with its (c), (d) and (e) routes is quoted from the eCFR. A labelled population covers record errors, legacy exceptions and noncompliant-but-possible states. A compliant-only benchmark is a cohort selection. Example: 86,400 psi = 1.66 × SMYS. Feasible-support-first is kept and scoped. KA-DATA-07 split (l.1143); GATE-DATA-07 fixture (l.1142). Points to P3a §13.2 item 5 and §11.13 | 49 CFR 192.619 re-read in the eCFR versioner XML for 2026-11-25 (accessed 2026-11-28, SHA-256 796fa8ee…4bbb). The hoop arithmetic is in `c15_rights_and_p02_hoop.py`. I give no X52 burst or UTS figure: that is the material card's question, and I could not source it as a FACT. |
| P-18 (secondary) · policy-dependent summaries, §49.6 side | agree | §49.6 paragraph (l.1044–1053): no target is policy-invariant. It points to §21.12's compatible set and cites the **AM-R5:P-18** placeholder. Survey freezes each target with its period's policy and reporting context. §50.5 integrity row (l.1247) | Consistent with P3c §21.12 and `R5-amend-P3c.md`. GEN-01's pass criterion is unchanged. |
| E-06 (secondary) · station-fuel side | agree | §49.8 (l.1105–1122): the panel is a `PredictionQualification` (§34.8), and a response needs an `InterventionQualification` (`ivq_`, §34.9) on a named action domain. Viking is a named challenge cohort, not a population estimate. N2 stays a hindcast, and post-action hours never enter a pre-action comparator. Cites **AM-R5:E-06**. §50.5 Viking row (l.1243); link to §50.11 | Uses the record names P4 §34.8 and §34.9 already define. Survey's frozen panel and five-null battery are unchanged. |
| C-21 (secondary) · authority watch, §47 and BD-165 side | agree | §47.9: the `ferc.elibrary` watch adds authority-chain dockets derived from the `lpr_` registry, and `ferc.etariff` and `reg.ecfr` gain consumers (l.592–595). New "Authority watch (C-21)" in §47.10 (l.630–643): regulations, orders, filed provisions and court outcomes each go to a channel, and a change raises OB-REGWATCH against each citing `lpr_`. The review and its outcomes are left to P3b §19.6.1 | One owning statement: I removed my first copy of the four review outcomes and pointed to §19.6.1. |

Counts: 10 agree, 0 somewhat, 0 disagree, 0 LEAD.

## Registry requests

- **Gates and tests.** GATE-DATA-10 (§50.9 row, owned by §50.11, M4). KA-DATA-12 (§49.10, M1 synthetic, M4 consumer).
  KA-DATA-13 (§49.10, M1 synthetic, M3 AER fit). KA-DATA-14 is not used.
- **OPEN.** OPEN-DATA-11 (§50.11, owner then partner). §54 needs a global number; OPEN-024 is the last one used.
- **Verbs (§2.2), under the existing noun `survey`, with `pack` as the sub-noun and closed-set verbs:**
  - `fpline survey pack register <pack>`: class `prepare`, effect `record → pack`, modes GSL. G is for synthetic
    packs only. Refusal 344.
  - `fpline survey pack show <pack>`: `read`, `none`, GSL.
  - `fpline survey pack verify <receipt>`: `compute`, `none`, GSL. Refusals 343 and 344.
- **Key family (§3.3).** A new record family `pack`.
- **Prefix and receipt kind (§8).** `vpk_` for `ValidationPack` (no use found in any Part). `rcpt_` kind `pack_run`,
  as with `kind = harvest`; no new receipt prefix.
- **Knowledge-state reason (§6; P2 §7.3).** Add `withheld` to `not_observable{reason}`: collected but protected by
  its publisher (EIA-191 Parts 1 and 4).
- **Refusal text.** Update FPLINE-REF-250's canonical description to `not_observable{not_collected|not_reported|withheld}`.
  No new refusal code: X-05 reuses 343 and 344.
- **Beads (P8; next free BD-238).** (a) Validation-pack v0 at M4: format, the three verbs, the `pack_run` receipt
  and GATE-DATA-10. (b) A partner pack run at M5 under `cond:OPEN-OPERATOR-SHADOW`, as a child or sibling of BD-225,
  after GATE-OT-01. (c) The `RightSpellPanel` builder and KA-DATA-12 at M1, ahead of BD-216. The P8 integrator may
  fold (c) into the `ebb.ioc` bead.

## Cross-Part notes

- **P7.**
  - §52: add a GATE-DATA-10 row, and KA-DATA-12 and KA-DATA-13 rows next to KA-DATA-07 and -08.
  - Update the KA-DATA-07 row (l.745) to P6's split of mechanical feasibility and compliance. Its pass is zero
    mechanical violations, and zero compliance violations only on a compliant-only cohort. The current text,
    "0 accepted segments violating … 192.619(a)(1)", contradicts P-02.
  - Update the KA-DATA-08 row (l.746): %SMYS is derived.
  - Update the KA-DATA-10 row (l.738): add the availability fixtures.
  - The GATE-STOR-01 row (l.579) already has the three scopes. Its `aggregate` text says EIA's "regional, state or
    company series", but EIA publishes no company-level working gas. PUDL says those data are "not published at the
    company-level", and EIA's storage tables go to state. Drop "or company".
  - OPEN-010 (l.1041) still reads "buying three-year archives". Make it "buying archived EBB history: the at least
    three years 284.12(b)(3)(v) guarantees and any older history a catalogue shows (OPEN-DATA-10)".
  - §54: register OPEN-DATA-11.
- **P8.**
  - BD-216: depends on the `RightSpellPanel` and KA-DATA-12, never on raw row differences.
  - BD-165, with BD-063: extend the watch to the non-CFR authority chain of each `lpr_` (the `ferc.elibrary`
    dockets and `ferc.etariff` diffs, §47.10). A change raises a §19.6.1 review and never auto-decides.
  - BD-222: acceptance should read GATE-STOR-01's `public` and `aggregate` stages, not "Storage balances close for
    3 fields to reported precision".
  - New beads as requested above.
- **P9.** The E.14 copula row (l.1010) and the qualification row (l.1174) agree with §49.4. I checked its quoted
  eigenvalue: τ = (0.5, 0.5, −0.5) gives −0.414. Glossary candidates: `RightSpellPanel`, `ValidationPack`. I did not
  touch Appendix H.
- **P3a.** §48.6 now uses §11.3's names and points to §11.15's fixtures. §49.5 points to §13.2 item 5 and §11.13.
- **P3b.**
  - §20.5 GATE-STOR-01 (l.2765) still reads "closes Form 2 p.220 and EIA-191 inventory balances for 3 fields to
    reported precision". P-19's primary should split it to match P7 and P6 §46.6.
  - §15.3.4's disposition list could add `extension`. P6 keeps a same-id extension apart from a renewal.
  - §19.6.1 owns the review that P6's watch raises.
- **P3c.** The `Copies` list of AM-R5:P-18 should name P6 §49.6 and the §50.5 integrity-marginals row.
- **P4.** The `Copies` list of AM-R5:E-06 should name P6 §49.8 and the §50.5 Viking station-fuel row. The §31.4
  row 2 copula (l.539) should point to §49.4's observation models and its PSD receipt.
- **P2.** Add the `withheld` reason to §7.3. §50.11 relies on NL-3.
- **P5.** §50.11 relies on INV-OT-01 to -03 and GATE-OT-01 (§45.4, §45.8).

## Amendment fragments written

None. `planning/review/R5-amend-P6.md` records the binding-text checks: none of P-20, P-21, P-22, C-15 or X-05
contradicts FINAL, R1 or R2 stats, PLAN_SPINE §D or a lead ruling. It also lists the two placeholders P6 cites,
AM-R5:E-06 (P4) and AM-R5:P-18 (P3c).

## Verification

- Scripts, all numpy-only and run with `python3 -I`, in `planning/review/R5-sims/P6/`:
  - `p20_route_reconstruction.py`;
  - `p22_copula_validity.py`;
  - `c15_rights_and_p02_hoop.py`.

  Every number this round added to the Part comes from one of them or from a quoted source.
- The R1 and R2 stats-integration sims were rerun and are unchanged. P6's edits do not touch them.
- Lint:
  - `python3 planning/tools/plan_lint.py planning/draft/P6_survey_public_data.md` gives **0 errors** and 192
    warnings: 191 `XREF-NOT-IN-SET`, expected on a single-file lint, and 1 `NUM-UNLABELLED` summary.
  - The full-set `P*.md` lint gives 0 P6 errors and 0 P6 `XREF-BROKEN`.
- Not verified:
  - the full rendered PUDL docs page (bot challenge; read the source instead);
  - any field-level coverage for the three GATE-STOR-01 candidate fields;
  - X52 burst or flow-stress values, which the Part deliberately does not state.

## Lines before → after

1,230 → 1,494 (+264, +21.5%). L5-10 lifts the +8% cap for this round. The growth is the new §50.11 (66 lines), the
§46.6 storage paragraph (31), and the rewritten §48.6, §49.4, §49.5 and §49.7. No existing content was pared.
