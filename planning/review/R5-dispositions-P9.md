# Round 5 dispositions: Appendices (P9, all but Appendix H), group G01

Integrator: Claude family (cross-family to the GPT-family reviewer; L5-09). No departure from the review's substance.
Appendix H was not touched; a diff of the Appendix H block against the pre-round snapshot is empty. Every numeric
claim added here reruns from `planning/review/R5-sims/P9/` with `python3 -I`:
- `e11_pit_support_stakes.py`;
- `appendix_e_checks.py` (P-01, P-03, P-04, P-11, P-13, P-16, P-22 and A-02);
- `p03_k2_constrained_loss.py`;
- `c18_c19_appendix_d.py`.

All four exit 0. The R1 and R2 statistics-integration sims (`k5_rofr_post_u.py`, `k6_gym_campaign.py`,
`s375_worked_campaign.py`, `probe_revisions.py`) were rerun and all exit 0. No K.5 or K.6 number moved, because this
round changed neither.

Principle applied throughout (A-09, P-03, L5-10). An appendix row now either repeats its owning section's corrected
form or points to it. The appendices intro (lines 9–15) and the Appendix E intro state the rule, and each replaced
row names the review item.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| E-11 | agree | E.13 rows (995–996): ψ_loc ∈ (−1, 1); ψ_disp ∈ [−0.387269, 1.074848), with c₀ = −0.0748481. Stake intervals: λ ∈ [−1, 1] for location and [−0.930364, 2.582184] for dispersion. The row explains the old confusion and cites AM-25 and the placeholder AM-R5:E-11. Glossary GasDayPit row (165) now names the per-process alarm and the support/stake distinction. | Script: c₀ = −0.0748480617592766 (trapezoid and Hermite agree to about 3×10⁻¹⁶); min at z = 0; both stake bounds give 1 + λψ ≥ 0; 1 + (−0.9)(2.582) = −1.32 if the stake interval is read as the support. AM-25 in R2_STATS carries the ambiguous wording, so the binding fix is G02's fragment AM-R5:E-11; this row cites it. |
| P-01 | agree | E.1 energy row (807): stores E = e + u²/2 + gz, or uses the equivalent −ṁg ∂z/∂x source; keeps one convention throughout; separates thermodynamic energy from the HHV inventory. | Script: with gz in the flux only, a 100 m datum shift changes the energy budget by g·c·Δm = 1.77×10⁷ J for an 18 t inventory change; storing gz cancels it. |
| P-03 | agree | E.1 R_q now uses φ(ṁ̄), and the s(ṁ) row is replaced by φ = f·ṁ\|ṁ\| (laminar 16πDμṁ, finite slope) with the old row retracted (812–813). E.2 laminar row is Re < 2,300 with the 2,300–4,000 blend (830). E.9 line balance has ΔLP_k/Δt (930). K.2 gains (b) "unconstrained algebra illustration" (prior 25.25%, displayed posterior 19.04%), (c) a constrained λ ≥ 0 posterior (mean 0.108, sd 0.069, 5/50/95% 0.013/0.100/0.233) and (d) the observation-design refusal surviving a strong prior (ratio 0.255, rank 1/3, REF-104) (2005–2018). G.1 seeds both regressions. | Script: the old s(ṁ) form gives ±16πDμε (a jump of 2.27×10⁻⁴ at the illustrative inputs) and φ is continuous. K.2's table reproduces exactly. One nuance: 19.04% is P(λ < 0) under the displayed rounded N(0.078, 0.089²); the unrounded posterior gives 18.90%. Both are stated. |
| P-04 | agree | E.5 steady-line row is [fL/D + ΣK]ρu\|u\|/2 in graph orientation, with directional K cards and separate pump, check-valve and reverse-pump laws (862). Taylor-dispersion row uses u* = \|u\|√(f/8) (870). | Script: the u² form gives −509 kW "dissipation" on reversal; the u\|u\| form gives +509 kW both ways; u* < 0 would make K_T negative. The MoC row was already signed and is kept. |
| P-11 | agree | E.9 blowdown row (933): V_b = V·(Z_bT_b/p_b)·[p₁/(Z₁T₁) − p₂/(Z₂T₂)], with the old row named as the Z_b = 1, T₁ = T₂ special case, the distributed-state rule, and W-14A kept separate with `basis_gap`. | Script: omitting Z_b = 0.998 overstates by 0.2004%. The W-14A row (already FACT) is unchanged. |
| P-13 | agree | E.9 line-balance row (930): σ_I² = aΣaᵀ; threshold z₁₋α·σ_I against detectable (z₁₋α + z₁₋β)·σ_I (4.735 against 3.090); about 50% detection at the threshold; σ_LP²/Δt²; correlated errors; random against worst-case bias; the sequential false-alarm contract. NPW row (932): σ_x is timing-only. | Script: z₀.₉₉₉ + z₀.₉₅ = 4.7351; power at the threshold is 0.50; 24 equicorrelated samples at ρ = 0.5 give 0.722σ, not 0.204σ. Agrees with G05's `P3c/p13_detection_power.py`. |
| P-22 | agree | E.14 copula row (1011): continuous pairs only; PSD fit or projection receipt; nominal categories never ordered (categorical conditionals); distinct ordinal and continuous observation models; derived stress from sampled primitives. | Script: pairwise τ (0.5, 0.5, −0.5) gives eigenvalue −0.414, and the projection receipt records a Frobenius distance of 0.507. Relabelling a three-category nominal attribute changes P(category, low wall), for example from 0.0896 to 0.0378. The pairwise τ set comes from pairwise-complete estimates, which need not be jointly attainable; that is the review's point. |
| C-01 | agree | Glossary "Negotiated rate" (94) rewritten: 1996 policy; 2006 order restores basis differentials; 2003 ban historical. B.3 H-B3-7 (314) keeps B3's verdict as history and reopens it as a narrower [HYP] about legally capturable value. J.5 replaces the single "2003" row with four rows (1901–1904): 1996 statement, 2003 modification (historical), 2006 order (¶7 quoted; ¶10–¶11 safeguards), and CP25-528-000 (n. 45–46). E.10 basis-margin row (941): v is the holder's option, not pipeline revenue. G.1 seeds the regression. | [FACT, fetched 2026-11-28]: 71 FR 4362–4364 (FR Doc E6-941), Docket PL02-6-001, issued 2006-01-19, ¶7: "to again permit the use of gas commodity basis differentials in negotiated rate transactions without regard to the existence of a revenue cap". The 114 FERC ¶61,042 and ¶61,304 citations come from 195 FERC ¶61,218 (CP25-528-000, issued 2026-06-18), n. 46. Primary for C-01 is P3b (G04); this Part cites no AM placeholder, because no binding clause states the 2003 rule. |
| C-02 | agree | J.1 284.7 row (1791) carries (e) in full: "may impose"; the Subpart C exception; Commission-permitted volumetric fixed-cost recovery; the "except as provided in this paragraph" bar on minimum bills. Glossary SFV (120) and Appendix I C076 (1659) point to it. G.1 seeds the regression. | [FACT, fetched 2026-11-28]: 18 CFR Ch. I (4–1–25 Edition) p. 865, §284.7(e), read in full. The paragraph matches the review's account exactly. |
| C-18 | agree | D.0's status column becomes "NumericalStatus (exact, SE 0)"; D.5 is Positive at +0.172. A new note (559–574) defines the four statuses, withdraws the assumed SE of 0.1, and gives D.5's ParameterRobustness (flip at accuracy 0.8930; [0.88, 0.92] straddles: −0.322 to +0.666), ModelAdequacy (independent acceptance unqualified) and Materiality (1.3%). D.3 is relabelled a non-binding pure-signal experiment, and binding seasons go to §26.5 staged-policy valuation (625–631). The glossary VoiStatus row (172) and the E.14 VOI row are updated. | Script (exact Fractions): EVSI 793/250, net 43/250; D.3 EV 31.5, EVPI 67.5, EVSI 50.85 reproduce. Exact enumeration has no Monte Carlo error. |
| C-19 | agree | D.5 (683–691): independent acceptance is labelled a toy. The adverse-selection variant (P(accept \| clean) = 5/17, marginal 0.4) gives EV(bid lower) = −0.1 and P(liability \| accepted) = 0.375 > 0.373, so walk wins. The real policy tree (acceptance by seller type, auctions, conditional diligence, financing, escrow and warranty as a contingent claim) is owned by §27.9. | Script reproduces −0.1 and 0.375 exactly. G06's P3d §27.9 example (KA-CAPX-06) uses the same numbers. |
| C-21 | agree | J intro (1767–1776): Appendix J is a rendered view of the `LegalProposition` registry, carrying authority type, lineage and a review on source change that records operative, prospective, historical or unresolved. J.7 intro (1938–1943): the watch covers authority lineage, with the 2003→2006 change as the seeded case plus the amended exception, the superseded order and the statutory-clock cases. Glossary LegalProposition entry. P0 §0.7 rule 6 changed to match (see `R5-dispositions-P0.md`). | The C-01 propagation is the demonstration. An edition check on 284.x would not have caught it. |
| A-02 | agree | E.1 new row (809): ∂ρ/∂p = (M/(ZRT))[1 − (p/Z)∂Z/∂p], with the constant-Z coefficient as the reduced limit only and §43.2 consuming §13.4's EquationSet. Glossary EquationSet entry. | Script: 14.0% low at 7 MPa with Z = 0.86 and ∂Z/∂p = −2×10⁻⁸ Pa⁻¹ (illustrative); a finite-difference check agrees to 10⁻⁶. E.1's R_m already uses a conservative storage difference, and E.4's constant-Z box identity is kept as the review requires. |
| A-08 | agree | F.8 frankentui row (1109): the pinned manifest line 82 has no `default-features = false`; Cargo unifies features, so ftui's request would bring asupersync's defaults (including `nightly-outcome-try`, F.3). The requested change is now an upstream ask, plus a test of both the selected profile and accidental activation (§40.2). New F.3 row "TLS provider boundary" (1064): `tls → tls-ring → rustls/ring`; `tls-core` is the provider-injection route; ring's README states C and assembly; the narrower claim is stated. | [FACT, 2026-11-28]: `ftui-runtime/Cargo.toml` @ `50f141494` (lines 57, 82) and `asupersync/Cargo.toml` @ `d6364ac47` (lines 296–307), read through the GitHub API (`gh api`); ring README; Cargo Book "Feature unification" (doc.rust-lang.org/cargo/reference/features.html). |
| A-09 (P9 side) | agree | Appendices intro rule (9–15). New **Appendix G.1 "Normative-owner map seed"** (1157–1181): 11 requirements, each with its owner, object, consumers, check and the seeded regression that must fail, plus the "historical report only" rule. Glossary entries for the executable contracts, MediumPack and the specification bundle (184–196). The Appendix G row §1.5–§1.10 adds the R5 review and D-15, D-16 and D-18 (scoped). | Gives §0.9's requirement map a first, checkable instance. |

Related fixes in this Part outside the routed list, each a superseded copy found by the grep:
- E.9's PoF_seg = 1 − Π(1 − PoF_f) now says it is a union only under independence (P-16, owned by P3c).
- The glossary Linefill row no longer says "owned by shippers": ownership is evidenced per title lot (C-08, owned by
  P3b).
- E.1's Newton row points to §43.3's nondimensional scaling (A-03, owned by P5).

## Registry requests

- **No new code, verb, gate, KA, KILL or record prefix is defined in P9.**
- **Appendix A gains glossary entries:**
  - "Executable semantic contracts" (a group header);
  - TransformContract, ClaimState, EquationSet, ClosePolicy, LegalProposition;
  - RightSpell/TimeBasis, Estimand/ObservationOperator, PublicationClaim/DefenseContract,
    BuildProfile/PersistenceContract, EvidenceRecoveryBundle;
  - MediumPack and Specification bundle.

  Each entry points to the owning section as it stood on 2026-11-28. The sync pass should align each pointer with the
  section where its integrator finally defined the object. For example, LegalProposition appears at §19.6.1 in P3b's
  current text.

## Cross-Part notes

- **Owning sections must match these rows.** The sync pass should check every E row against its owner after the
  concurrent edits. The checks, by owner:
  - **P3a (G03):**
    - §13.4 energy convention, matching E.1;
    - §13.5 φ, already consistent;
    - §13.6 laminar blend, already 2,300–4,000;
    - §13.10, which still prints u² in its steady-line equation (line ~1139 pre-round) and u* = u√(f/8);
    - K.2's (c) and (d) mirror §14.9's λ ≥ 0 and its observation-design check.
  - **P3c (G05):**
    - §23.5, which still prints "Q_min(w) ≈ z_{1−α}·√(σ_rand²/n_w + σ_bias²)" called "the detectable leak", and
      "Random meter error averages as 1/√n";
    - §24.3's V_std, which omits Z_b. Its worked case uses Z₂ = 1 at 14.7 psia while a base factor of about 0.998
      applies, so the base convention should be stated.
  - **P2 (G02):** the §10.6 GasDayPit row still has the swapped parenthetical, which is AM-R5:E-11.
  - **P6 (G09):** §49.4, for PSD and nominal categories.
  - **P3d (G06):** §26.5's VoiStatus enum `{Positive, Negative, Indeterminate{se}}` must gain the separate
    ParameterRobustness, ModelAdequacy and Materiality statuses that D.0 now uses.
  - **P3b (G04):**
    - §16.3.6 ("not tied to basis (2003)");
    - §16.3.8 ("a reservation fee must recover the fixed costs");
    - §15.3.1;
    - INV-MKT-02 and refusal 704.

  Every Appendix row above already shows the corrected form.
- **For P7 (gates).**
  - KA or known-answer rows:
    - the PIT support and stake contract (E-11; c₀, minimum, supremum, both stake bounds, and a transcription of the
      old range failing);
    - the datum-shift energy test (P-01);
    - the finite-slope friction test and the Re-blend check (P-03);
    - the reversal-symmetry test (P-04);
    - the nonunit-Z_b and unequal-T blowdown closed form (P-11);
    - the fixed-window power test (P-13);
    - the PSD receipt and label-permutation test (P-22);
    - exact-VOI status (C-18);
    - the adverse-selection acquisition fixture (C-19);
    - supported and unsupported basis-linked agreements with formula replay (C-01);
    - the three 284.7(e) branches plus a failing minimum take (C-02);
    - the 2003→2006 lineage ingest (C-21).
  - The resolved-feature-graph check for the TUI profile and accidental activation (A-08).
  - GATE-SPEC-02 (offline bundle; see `R5-dispositions-P0.md`).
  - Each should cite the Appendix G.1 row whose seeded regression it must fail.
- **For P8 (beads).**
  - One bead to make Appendix E and Appendix J generated views, under X-01's M4–M6 generation phase.
  - One bead for the Appendix D statuses split, depending on §26.5.
  - One bead for the J lineage watch (IW-08 extension).
  - Use free numbers from BD-238.
- **For the lead.**
  - AM-R5:E-11 (G02) supersedes the AM-25 and R1 AM-10 parenthetical "dispersion [−0.930, 2.582]". It is quoted
    at `PLAN_SPINE_D_R2_STATS.md:529, 535` and `PLAN_SPINE_D_R1_STATS.md:569`.
  - If G02 writes no fragment, E.13's "AM-R5:E-11" should point to §10.6 instead.
- **Appendix H corrections.** None found. A grep of Appendix H for every corrected rule found no copy. The H.10 round-5
  entry is the lead's.

## Amendment fragments written

None from P9; G01's fragment is AM-R5:X-08, in `planning/review/R5-amend-P1.md`. This Part cites one placeholder,
AM-R5:E-11, whose primary is P2.

## Lines before → after

`planning/draft/P9_appendices.md`: 2087 → 2202 (+115). Lint: 0 errors (warnings only: XREF-NOT-IN-SET,
NUM-UNLABELLED and pre-existing FPIPE).
