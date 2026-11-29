# Assembly notes (lead agent; reconcile when assembling the plan)

## Refusal-code reconciliation (one registry in §7.6)

- **Legality codes.** P2 (§7.6) placed the commercial and regulatory legality codes at FPLINE-REF-150–169. The spine
  S3 7xx family was added after P2 started. P3b and P3d use 7xx, and P3d claimed 701–710, 740–747 and 760–766.
  Decision: legality codes are 7xx. Remap P2's 150–169 to 7xx and keep 1xx for conservation, physics and hydraulics.
- **5xx overlap.** P3d claims 510–521. P5 claims 500–559. Give P5 500–509 and 522–559, and leave P3d's 510–521 as
  they are. Check for collisions at assembly.
- **Other claimed ranges.** P3d also claims 280–287. Check them against P6's 2xx.

## Open items raised by drafts against §D

- **P3d.** OPEN-FA-1 is fixed in the spine (cap per certified episode). OPEN-FA-6 is resolved: D-30 governs.
  OPEN-DEC-3 is resolved: 7xx is confirmed.
- **P2.**
  - OPEN-CORE-1: the qualified individual is the role named in the operator's RoleRegistry for non-49-CFR effects.
    Accept this.
  - OPEN-CORE-8: the correction window is set per tariff. Accept this.
  - OPEN-CORE-4: whether to add a tenth hard-false flag, `tariff_effectiveness_claim`. Decide at assembly; lean yes.
  - OPEN-CORE-14 and OPEN-CORE-15: the code ranges above.
- **P2 new evidence class.** The `Reported{ff_}` evidence class for issuer-filed numbers is accepted. All Parts must
  use it for Form 2/6, CER and EBB values.

## Changes pending from B7 (apply to §D and the drafts at assembly)

- **D-11 KA list.**
  - Add the official FERC workpaper oracle: eLibrary accession 20260424-4000, Attachment A.xlsx, final-order
    differential −0.548 pp, 195/155.
  - The NOPR reconstruction stays a tolerance-based independent check without a fixed cohort gate.
  - Certify per filer with fault injection.
  - Anchor on the annual 1 July ceiling.
  - The gas earned-return KA is separate.
  - KA-RB-04 (512/537) is a reporting-convention census. It is not evidence that LAUF is a plug.
  - Exact text comes from B7 round 2, pane 1.
- **D-14.** GTN-first is refuted (receipts denominator, T-6 passed by a no-physics null, the 2024 HP reporting
  change). Alliance and the "first observable decision" rule survive. Exact text comes from round 2, pane 3.
- **D-21.** G as specified is refuted. The replacement comes from round 2, pane 0: an interval G, paired
  differences, translation invariance, and a costed confirmation design.
- **Licence rider.** frankensim/LICENSE:18-39 restricts evaluation-harness use by named restricted parties without
  written permission. This affects gym evaluation of some external model families. Owner-only OPEN; state it
  prominently in §1, §29 and §54.
- **Framing and safety.** H-P3-6 (an agent-ergonomic deterministic workbench) and H-P3-3 (a thin OT firewall plus a
  constraint envelope) survived round 1. See round 2, pane 2, for the D-11/D-12 and D-03/D-33 text.

## After P3b landed

- **7xx sub-ranges.** P3b holds 7xx by section:
  - Tariff 700–719;
  - Firm 720–739;
  - Gasday 740–759;
  - Batch 760–774;
  - Cushion/Cryo 775–789.

  P3d's 701–710, 740–747 and 760–766 collide with these, so P3d's legality codes go to 790–799: Ledger, Manifold,
  Openseason, Dealroom and Stamp. P3b put conservation codes at 150–158. P2 used 150–169 for legality, so P2's
  legality codes go to 7xx and the 150s stay conservation.
- **Spine fixes.** INV-TRF- is added to S5 (OPEN-TRF-1). The Form 549B ingest is moved to M1 (OPEN-CAP-1).
- **P3b OPEN-SCHED-1.** The default penalty-revenue credit goes to non-offending shippers. A cited tariff clause
  overrides it. Accepted.
- **P3b OPEN-RB-1.** Forecast registration happens at the end of M0, before the April 2027 filings. Accepted. Fix
  the B5 T-1 month labels in §55.
- **P3b OPEN-RB-2.** The PPI-FG must be seasonally adjusted (342.3(d)(2)). B7 round 1, pane 2, reproduced
  1.014290 exactly with an independent decimal method, so make the KA-RB-02 oracle the published FERC value with
  the stated series.

## After P4 and P6 landed

- **D-14 is independently refuted twice.**
  - P6 OPEN-DATA-2 recomputed GTN at 80.3%, 78.4% and 79.3% for 2023–2025, so it fails ≥0.8 for 3 years.
  - B7 round 1, pane 0, refuted GTN on the receipts denominator and the T-6 null.
  - P6 OPEN-DATA-3: CER oil data is monthly, so Keystone fails "daily". The rule needs a resolution clause: daily for
    gas, monthly for liquids. There is no free boundary series for Marketlink.
  - The final text waits on B7 round 2, pane 3.
- **D-13 premise is wrong (P6 OPEN-DATA-1).**
  - 18 CFR 284.12(b)(3)(v) requires pipelines to keep three years of postings and sell them "for a reasonable fee".
  - GTN's EBB returned per-cycle data for 2021-02-16.
  - Amend: backfill where the EBB serves history; buying a three-year archive is an owner OPEN; the harvester still
    starts in week 1.
- **OPEN-GYM-4 (compute).** A ≤30-min step on every tier makes a campaign cost about 1,770 core-hours, against 71.
  The candidate amendment, consistent with B7 H-P1-6 (which survived) and B3 §8.1:
  - Tiers R and L run the commercial world with fitted physics: fuel = f(throughput) fitted to Form 2 p.508/520, and
    design capacity from p.518.
  - Physics episodes (tier O, and anything that scores hydraulic quantities) run the ≤30-min engine and are scored
    separately.
  - A declared daily-step lane is allowed only where GATE-PHYS-ADEQ proves it adequate for the scored quantities.
  - Confirm against B7 round 2.
- **INV-GYM numbering.** P4 keeps B2's 01–04, 06 and 08 and assigns 05 and 07. Accept this, and fix the spine's
  "01..06" note.
- **Binaries.** P4 and P5 add `fpline-scored` as the scorer binary (a fifth binary). Accept it, and add it to D-32.
- **Refusal codes.** P4 used 608 for late registration and adopted 630–632 from Part III. Check them at assembly.

## After P3c landed

- **OPEN-SAFE-1 (D-25).** A ±30% match to the Part F rates validates the generator and the dig policy together, so
  it is calibrated jointly with a scripted national-practice operator. Accepted. Amend the D-25 wording.
- **Refusal codes.** P3c uses 420–459 and treats 410–413 as §7.6's. Crate: `fpline-integrity`.
- **Shared types.** P3c and P2 both use `SimAct` and a `RegulatoryBasis` vs `BestEstimate` tag. These must be
  consistent across Parts II, III-C and IV.

## After P3a and P5 landed

- **OPEN-HYD-1 (D-19), arithmetic.** At 10⁵ sim-days/h on one core, a 10-year episode takes 131.5 s, not ≤60 s.
  Amend D-19 to "≥10⁵ sim-days/h/core; a 10-year episode ≤150 s on one core; parallelism across episodes". P5's
  16.4 ms per simulated gas day for a 60 s episode is consistent with 2.2×10⁵ sim-days/h. Keep 60 s as a stretch
  TARGET.
- **OPEN-HYD-2 (D-12).** The M2 RegCo gym has no hydraulics. This is intended: B3 says the commercial core needs
  only fitted fuel and capacity functions. The plan must state it plainly, and it links to OPEN-GYM-4.
- **OPEN-HYD-3 (D-18).** A gym world that steps on PR builds 0.1–1.3% of fake LAUF into sealed truth. Amend: any
  episode that scores a LAUF, energy or measurement quantity uses GERG-based truth; PR world truth is allowed only
  when no such quantity is scored.
- **OPEN-FLU-1.** Adopt the tolerance definition NIST's own tests use: absolute 10⁻⁸ on tabulated values, per
  quantity. The D-18 relative wording is wrong for near-zero values.
- **OPEN-FLU-2.** Port only NIST's public-domain C, Fortran and VB AGA8/GERG code. Never port the unlicensed
  contributed Rust directory.
- **P3a identifiability.** The absolute LAUF level is not identifiable against a shared meter bias. Attribution is
  refused if posterior correlation > 0.8 or the posterior is prior-dominated. Fold this into D-08.
- **P5 crate names.**
  - Accounting is `fpline-books`; Trench is `fpline-ledger`. Check that P3d does not use `fpline-ledger` for
    accounting.
  - The scorer is a feature-gated binary of `fpline-service` (OPEN-SUB-8), keeping D-27 at 8 Cx crates.
  - `fpline-units` is fs-qty-free on stable.
  - `fpline-numerics` carries an unsymmetric LU, because fs-sparse is symmetric-only; upstream ask P06.
- **P5 TSA.** The SD-02G text is public; only operators' plans and results are SSI. This corrects B6 W14.

## Integrity incident to report to the owner

MOR auditor A2 deleted a 171-byte error stub: its own failed eCFR download, inside its repro scratch folder
`planning/mor/.mor/run-20261127T235105Z/repro/B2-physics-scale/`. That breaches the no-delete rule, although the file
was trivial agent-created scratch data. Report it to the owner.

## MOR audit corrections to fold in (B3 commercial batch, auditor A3)

- **C079/C080: two posting obligations.** The 284.13(d)(1) deadline of "11:30 a.m. CCT, 3 days after gas flow" applies to
  no-notice volumes only (Order 720 ¶160). Capacity and scheduled-quantity postings are due "whenever capacity is
  scheduled", per cycle. The plan needs both:
  - OB-OAC, triggered per cycle;
  - OB-NONOTICE, with the day+3 deadline.

  Check P2 §9, P3b §17 and P6 §47.
- **C075: SoC walls have a release transition.** Information can be released by public posting to all customers,
  which is also the remedy for a breach (358.7(a)(1)). For customer-confidential information and CEII, only a notice
  is posted (358.7(a)(2)). Model both in P2 §6 and P5 §45.
- **C004: Part 358 exclusions.** Under 358.3(c)(2)(iii)–(iv), an affiliate that sells only its own production or
  processed gas does not trigger Part 358.
- **C070: Subpart B is NGPA §311 authority, not NGA.**
- **C072: NAESB versions.** NAESB 4.0 (Order 587-AA) did not change the nominations manual. Order 587-AB still names
  five standard cycles.
- **C078: confirmed.** PPI-FG − 0.55% (an RM26-6 order, not a CFR amendment) and 1.014290 are confirmed in the Federal
  Register.
- **C066: drop the count.** Remove "seven transfer, three break". The table has 12 rows: 4 transfer as-is and 8 need a
  named change.

## MOR audit corrections to fold in (B6 authority/safety batch, auditor A6)

- **Pending PHMSA NPRM PHMSA-2025-0019** (91 FR 42272, 2026-07-08; comments closed 2026-09-08; not in force).
  - It would rewrite 192.712 and 192.714 and shrink 192.933 to a pointer.
  - Every regulation citation row must carry an edition date. The regulatory floor (D-03) must be versioned by CFR
    edition, and the plan needs a "pending rule" watch.
  - Add a RISK and an OPEN. Check P3c §21–§22 and Appendix J.
- **C121/C122: deviation is not a free economic option.** The paths in 192.933(c) apply only on inability or safety
  need ("unable to", "if necessary for safe operation").
  - The gym regulator checks the justification against sealed facts, so boilerplate justifications fail.
  - The over-365-day notice is required.
  - Check that P3c's "Deviable" class requires a facts-backed justification.
- **C124: Monchy shares recomputed fresh.** Monchy covers 20.4%, 22.2%, 13.9%, 13.0% and 13.8% of Northern Border
  receipts for 2021–2025. CER lags 7–8 weeks.
  - Northern Border can still serve the forecast lane if forecasts are scored against posted scheduled quantities
    under 284.13(d)(1).
  - Kingsgate covers about 78–83% of GTN receipts.
- **C118: add `return_to_service_authorized`.** Check the D-02 list: it has `return_to_service`. Keep one name.
- **C129: amend the count.** The null is refuted for 2 boundary cases and partly fails for 4, not "refuted for 4".
- **192.631(a)(1)(ii).** A transmission control room without a compressor station is exempt from 192.631(b). Reflect
  this in P3c §23.

## MOR audit corrections to fold in (B4 wedge/data batch, auditor A4)

- **Coverage shares reproduced independently**, to within 0.1 pp:
  - GTN: 81.5, 82.5, 80.3, 78.4, 79.3%;
  - Alliance: 87.3, 89.8, 89.0, 88.8, 88.9%;
  - Northern Border: 20.4, 22.2, 13.9, 13.0, 13.8%.

  This is the third independent confirmation that GTN fails ≥0.8 for 3 years.
- **C008/C093: EBB history is not lost for GTN.** GTN's historical capacity report serves daily scheduled quantities
  by point and cycle back to at least 2016-01-01. M0 backfills first and measures retention depth per dataset. This
  amends D-13 and agrees with P6 OPEN-DATA-1.
- **C020/C092: the M0 balance check closes by construction.**
  - In the Form 2 gas account, receipts − deliveries = reported loss for about 95% of filers. Deliveries already
    include fuel, so the check as written double-subtracts fuel and closes trivially.
  - Real exceptions come from cross-schedule comparison: station fuel against the gas account differs for 23–28
    filers a year.
  - Ratebase's gas-balance screen must be cross-schedule, and KA-RB-04 is a census of reporting convention only.
- **Forecast skill tests.** Calendar-2026 forecasts are weak, because quarterly 3-Q filings already publish about 9
  months of 2026. GTN's Jan–Sep filing appeared on 2026-11-27. Register Q4-only forecasts, or forecasts conditioned
  on year-to-date data.
- **C087: GTN XPress.** The 2023 certificate left existing-shipper cost allocation to a future rate case. The project
  was in service in Dec 2024, but the 2025 Form 2 still shows the old horsepower. April 2027 is therefore a doubtful
  resolution event for any GTN forecast.

## MOR audit corrections to fold in (B5 substrate batch, auditor A5)

- **C013: fs-exec-reaching frankensim crates can be consumed directly.** franken_robotics does it with path deps
  and `[patch.crates-io]` to `../asupersync`: one 0.7.0, 111 fs-* crates. Pinning by git rev does fail (cargo
  metadata reproduced this). Keep worker-first, but justify it by reproducibility and the cost of untagged revs, not
  by impossibility. Fix P5 §41 wording.
- **C099/C108: version constraints.**
  - crates.io fnx-runtime 0.4.1 caps asupersync below 0.7.
  - Mining's move to fsqlite 0.5.1 and asupersync 0.6.2 is committed (021a58e6).
  - For FA to reach 0.7.0, three repos must move: FA itself, fastmcp_rust (pins =0.5.0), and FA's fgdb 0.5.0
    backport branch.
  - "Structural for 24–36 months" is a forecast. Label it [HYP].
- **C105: try `cargo install --git` of frankensim's xtask** (12 asupersync-free build deps) before lifting the
  10.6k-line pack compiler. Update P5 §41 and the upstream-asks appendix F.
- **C012: the two-asupersync lock is only in frankensim's uncommitted tree.** The committed lock has a single 0.6.2
  and fsqlite 0.5.0. Correct B4 row 7 citations.
- **C010: the FA post cost is a debug-build measurement**, and 10⁵ is a target. Consistent with P5 OPEN-SUB-10;
  label the D-30 cap as [HYP] pending a release-build measurement.
- **Small counts.**
  - Compiler IDs run v1–v9.
  - The matdb mining seed has 44 MINING_*.md files plus 18 card folders.
  - Mining sets `publish = false` on all 46 manifests.

## MOR audit corrections to fold in (B1 gym batch, auditor A1)

- **C017/C029: protect the world seeds, not only the seal.**
  - Confirmation-world generation seeds must be OS-entropy, held only by the scorer, and never present in
    observations.
  - The u64 `seed_root` caps entropy at 64 bits. Fold in a ≥128-bit OS nonce.
  - Use commit-then-reveal, so runs stay replayable.
  - The precedent to follow is mining's `review.rs` (OS nonce, nonce-keyed shuffle, indistinguishable build log),
    not `junior.rs`, whose forbidden-token test is weak because doc ids leak the class.
  - Check P4 §35 and D-20.
- **C035/C036.**
  - 192.933(b) has an impracticability exception and a PHMSA notification step.
  - Gym "truth events" mean legal trigger events, not latent physical truth. This fits P4's "regulatory clocks start
    from truth events" only if those are discovery or trigger events. Fix the wording.
  - 18 CFR 1c.1(a) does not on its own create a reporting duty.
  - The OFO citation is DR L125.
- **Citations to fix.** Gaussian CRPS is at `fmine-calib/src/lib.rs:98`. Mining's `gate_plumb_e5.rs` already scores
  CRPS and Winkler and has a width-inflation control. Cite it as a reusable precedent in P2 §10 and P4 §33.

## MOR run complete (final phase validated)

The run ended with 72 VERIFIED, 54 PARTIALLY_SUPPORTED and 3 HYPOTHESIS claims. The report is
`planning/mor/MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`.

- **Reconcile with B7 in Appendix I/B.**
  - MOR's verified C085/C086 rank GTN first and Alliance second. That ranking holds against Northern Border: GTN is
    at 79–83% and Northern Border at 13–22%.
  - B7's D-14 applies the stricter literal rule: ≥0.80 in each of 3 years and 12/12 quarters, plus the no-physics
    null gate. GTN fails it: 78.4% in 2024, 79.3% in 2025, and only 5/12 quarters. The N2 run-hours null passes
    92% of GTN's stations.
  - The plan follows B7 D-14: Alliance for boundary reconciliation, Viking for fuel and forecast, and GTN demoted.
  - Both methods agree that Northern Border is demoted and that GTN has deep public EBB history, back to 2016.
- **SYN-01 (unaudited amendment from synthesis).** The physics promotion threshold must state its time step and grid
  size as well as its core count. It does not conflict with B7 D-19, which states the step. Fold it into D-19.
- **MOR tail hypotheses.**
  - H001 (C123): agents learn to defer repairs to the maximum the rules allow. This is covered by P3c's deferral
    detector and the D-24 terminal value.
  - H002 (C081): liquids need their own commercial modules. This is consistent with P3b §18.

## After P7 landed

- **What P7 registers.** 259 gate ids, RISK-01..60 with 15 pre-mortem stories, and 150 OPENs.
- **Gate conflicts.** There are 30. The binding text settles 23. The lead accepts P7's recommendations for the
  remaining 7 (C-09, C-12, C-14, C-21..24) unless D_B7 v2 contradicts them.
- **Re-harmonization needed.** P7 applied F01–F18 from the stacked D_B7 file. B7 fresh-eyes round 2 (F19–F30) showed
  that several of F01–F18 deleted definitions, softened gates or carried a corrupted number. **The consolidated
  `deliverables/PLAN_SPINE_D_B7_v2.md` is authoritative once it passes fresh-eyes round 3.** Re-harmonize P7 against
  v2, including the null count (4 vs 5) and the M0 acceptance set.

## After P8 landed (OPEN-DLV list, to fix in harmonization)

- **DLV-1.** P5 ships crates later than other parts need them: crosswalk, firm, gasday, batch, hub, books, stamp and
  integrity. P5 must re-time them to the earliest consuming milestone in P8.
- **DLV-2.** 19 crate names are missing from P5 §42. REGISTRIES (d) settles them, and P5 adds them.
- **DLV-3.** GTN is still the first system in P0, P3a, P3b, P4 and P6. Rebind per D_B7 v2 D-14: Alliance
  (SYS-GAS-1, boundary and rate screen), Viking (SYS-GAS-2, fuel and forecast), SYS-HYD-1 (manufactured plus
  GasLib), Keystone (SYS-LIQ-1), SFPP cohort (SYS-LIQ-2).
- **DLV-4.** P3b's KA tolerances and P4's KILL-RLPIPE predate B7. Apply D_B7 v2: exact workpaper oracles, and the
  rank gate.
- **DLV-5.** P6 omits Viking, harvests EBB forward-only, and puts eLibrary at M1. Fix P6:
  - add Viking (C000581) and CER TC Mainline Emerson I;
  - EBB backfill first (GTN back to 2016);
  - fetch the eLibrary workpapers at M0, because KA-RB-01 needs them.
- **DLV-8, -9, -10.**
  - The throughput figures in P3a and these notes are stale. D_B7 v2 D-19 governs.
  - The fastmcp pins conflict. REGISTRIES and P5 settle them.
- **OPEN-DLV-6 (resolved by lead).** The B7 round-2 pane 2 anomalies show that a current public customer index can
  be read without a key. Form 549B / the Index of Customers is therefore inside the firewall at M1. Verify this in
  P6 §46. The data.ferc.gov key is not required for 549B.
- **OPEN-DLV-7 (owner).** The packet reader kit identifies the pipeline, so the owner's naming decision gates the
  M2 program gate. Default: the private reader trial under INV-RB-09 (private by default) satisfies GATE-PROG-01
  without public naming.

## Idea wizard dispositions (lead): all 15 adopted, two conditionally

Source: `planning/idea_wizard/IDEA_WIZARD_ROUND1.md`, with detail for each idea. Every Part integrates the ideas
whose sections it owns.

| IW | Owner Parts | Disposition |
|---|---|---|
| IW-01 registry-first assembly, plan linter, `fpline explain <id>` | P0 §0.7, P2 §7.6, P5 §44 | Adopt. `planning/tools/plan_lint.py` and REGISTRIES.md exist. `fpline explain` becomes a P5 §44 verb |
| IW-02 CompanyBrief | P3a §11, P3b §16/§19.8, P3c §21, P3d §27, P4 §30, P5 §44 | Adopt (M1 gym, M2 public) |
| IW-03 reader questions as an executable registry | Part I §3, every §N.1 questions table, P5 §44 (GATE-ROBOT-01) | Adopt (M0, M2) |
| IW-04 OrgSpec and typed intra-company channels | P2 §6/§7, P4 §32/§37, P5 §45 | Adopt; this is how D-05 SoC walls are realised |
| IW-05 anchor diffs, watch rules, filing-day SLO | P2 §9, P3b §19.8, P5 §39, P5 §44, P6 §47 | Adopt (M0, M1) |
| IW-06 UntrustedText and adversarial counterparty text (SCN-TEXT-01) | P4 §31/§32/§35, P5 §44/§45 | Adopt. Defence against prompt injection from EBB, filing and counterparty text |
| IW-07 gate records as authority objects, `fpline gate` | P0 §0.2/§0.7, P5 §39, P7 §52, P8 §55 | Adopt (M0) |
| IW-08 eCFR quote and edition verifier, pending-rule watch | P0 §0.7, P2 §6, P3c §21–§22, P5 §39, Appendix J | Adopt (M0/M1). Covers PHMSA-2025-0019 |
| IW-09 discovery-lane debrief with counterfactual attribution | P3d §26, P4 §33/§35 | Adopt (M1/M2) |
| IW-10 complete precondition reports, refusal-fix efficacy | P2 §6/§7, P4 §30, P5 §44 | Adopt (M1) |
| IW-11 owner decision queue with blocking dates | §D-I, P3b §19.8, P7 §54 | Adopt (assembly, M0) |
| IW-12 unified wording lint | P2 §6.5, P3b §19.8.4, P3d §28, P4 §29, P5 §44 | Adopt (M0) |
| IW-13 tutorial ladder TRK-TUTOR-01 | P4 §34/§35/§37, P5 §44 | Adopt (M1) |
| IW-14 reality-lane open rounds | P2 §10, P4 §34/§36 | Adopt as an M2 TARGET |
| IW-15 world-step memoization across paired arms | P4 §30/§35, P5 §41 | Adopt conditionally. Only inside the sealed scorer process, with no information flowing between arms. GATE: replay bit-identity with memoization on vs off |

## Lead decisions on REGISTRIES.md open points (binding)

1. **`tariff_effectiveness_claim` becomes the TENTH hard-false flag.**
   - Reason: whether a tariff is legally in force is a LegalFact status that only FERC orders establish. The system
     must never assert it.
   - Amend D-02 and every "nine flags" site to "ten".
   - The canonical spelling of the return-to-service flag is `return_to_service` (one name). Remove
     `return_to_service_authorized`.
2. **Survey calibration crate.** `fpline-survey-calib` maps to `fpline-survey`, as its `calib` module, not to
   `fpline-filing`. Calibration and hindcast sets belong to Survey (Part VI).
3. **The accounting CLI noun is `books`,** matching `fpline-books`. The noun `ledger` is retired from the CLI to
   avoid confusion with the Trench crate `fpline-ledger`. The Trench log noun is `log`.
4. **6xx (gym) refusals get exit code 7.**
5. **Gym-only verbs outside the gym** refuse with FPLINE-REF-305 (mode not permitted).
6. **One packet verb.** It is `fpline packet prepare --kind <ratebase|decision|integrity|…>`, and the top-level
   noun `packet` matches the Packet plane. There are no aliases. `ratebase packet prepare` and
   `manifold packet prepare` are remapped.
7. **`record` becomes the fifth verb class.** It appends a human or field observation or attestation to the
   authority log. It is not an effect on the world and needs no release token. It does need an authenticated
   principal.

## REGISTRIES.md fixes to make at assembly (reported by the P3d harmonizer)

- §2.2: the accounting noun is `books`, not `ledger` (lead decision 3).
- §10 item 6: superseded by lead decision 6 (`fpline packet prepare --kind`).
- Row 288: cite INV-CAPX-01, not "INV-CAP-08".
- The remap of P3d legality codes stands as REGISTRIES gives it: 701/724/703/704/727/706/730/790/709/301,
  288–291, 790–798, 307/107/405 and 560. It supersedes the brief's shorthand "790–799".

## After P3a harmonization (lead)

- **OPEN-HYD-6 (GasLib terms).** gaslib.zib.de publishes the networks under CC BY 3.0. Default: use them with
  attribution in SYS-HYD-1 and every gym world. That needs no owner action, because the licence grants it. The owner
  decision is narrower: whether to publish derived networks and results that name GasLib instances in public packets.
  Where B7 D-14/D-19 say "owner terms", read "attribution per CC BY 3.0; publication of derivatives is an owner OPEN".
- **EOS tolerance (FLU-1 vs B7 D-18).** GATE-EOS-NIST applies both: relative ≤1×10⁻⁸, and absolute 10⁻⁸ near zero
  values, with the zero threshold recorded. This is binding.
- **Throughput.** The HYD-1 entry "≤150 s" is superseded by B7 D-19 (≤60 s per 10-year episode, ≥219,150 sim-days
  per hour per core).
- **Linter.** REF-REMAP must not flag canonical code 220 (NullNotBeaten) where it is reused under REGISTRIES §1.5.
  Fix at assembly.

## After P5 harmonization (lead, binding)

- **Survey calibration.** There is no `fpline-survey` crate. Calibration and hindcast code is the `calib` module of
  `fpline-harvest`. This amends lead decision 2.
- **Wording lint (IW-12).** It is a module of `fpline-registry`, not a 76th crate. The crate count stays 75 with
  exactly 8 Cx crates, including `fpline-authz` at M0.
- **Crate timing.** The P5 §42 re-timing is canonical: 31 crates at M0 (about 115k LOC, about 32 agent-days), and
  no crate first used at M5. P8 must match it.
- **D-19 throughput workloads.** SYS-HYD-1 plus a scale fixture of at least 100 nodes, per B7, not SYS-GAS-1/-2. The
  P8 BD-182 wording must match.
- **D-18 / FLU-1 tolerance.** Use both: relative ≤1×10⁻⁸, and absolute 10⁻⁸ near zero, with the zero threshold
  recorded (same as the P3a note).
- **Owner decision queue verb.** It is `fpline open list [--owner] [--blocking <M>]` (P5 §44). No `--due` flag.
- **Verb classes.** Five: read, compute, prepare, record and admin (REGISTRIES §2.1, P5 §44). Gym is a mode, not a
  class. Release is `fpline auth mint`, an admin verb. (This corrects an earlier lead note.)

## Pending: B7 final-version delta pass

Once B7 freezes, send each Part's drafter one message: "apply the D_B7 change-log rows from your bound version to the
final version". Bound versions as reported:

| Part | Bound version |
|---|---|
| P3a | v3 |
| P3d | v3 |
| P5 | v4 (applied F54, F55, F59) |
| P1 | v2 (the thesis drafter) |
| P9 appendices | v3. In the delta pass, also add Part I §1–§5 entries to Appendix G, and fill Appendix B from the frozen B7 |
| P6 | v3 |
| P2, P3b, P3c, P4, P7, P8 | TBD; record each as it reports |

## After P6 harmonization (lead)

- **Viking (SYS-GAS-2) data risk, new evidence from the P6 harmonizer:**
  - Viking's postings moved to Trellis from gas day 2025-12-01, and `oneok.com/vgt` now redirects (301) to the ONEOK
    home page. Earlier free EBB history is probably not served anywhere.
  - The heat-basis margin is thin: an error of only 0.82% would fail it (OPEN-VIKING-HEAT).
  - Binding plan text: SYS-GAS-2 is "Viking, provisional". The fuel-and-forecast pilot proceeds on Viking's CER Emerson
    I boundary series (free, still served) and its FERC filings. EBB-dependent Viking checks run only on data
    harvested from now on.
  - If Viking fails the heat-margin test, or forward harvest is unavailable for 12 consecutive months, the slot passes
    to the next candidate that clears the same three D-14 gates. That candidate is chosen by the pre-declared P6 §50
    ranking, not by inspecting results. This goes to B7 (if another round runs) or to Part VII as
    OPEN-SYS-GAS-2-FALLBACK.
- **GTN EBB history** starts 2015-06-01 (measured), not 2016-01-01.
- **MOR C093 vs B7 OPEN-EBB-HARVEST.** B7's default (no bulk collection without owner approval) governs. A bounded
  forward probe per dataset is allowed.
- **MOR C124.** The ten-business-day update applies only to no-notice volumes (284.13(d)(1)).
- **REGISTRIES §3.2.** The tcoord form `<W…|GD…|PM…>` must be written `<tcoord>`, with tcoord defined separately.
  Fix at assembly.
- **BLS.** Use the v1 API; the flat files return 403.
- **P6 is bound to v3.**

## After P2 harmonization (lead)

- **P2 is bound to v3.** §7.6 is now the refusal-code registry: 267 codes, 6xx with exit 7, 7xx with exit 3.
- **Ownership of definitions.** P2 defines GATE-ORG-01, GATE-WORD-01 and GATE-CHECK-01; other Parts cite them. At
  assembly, every other Part's code-table row must point at §7.6 ("(§7.6)" in the cell after the code), so the
  whole-set lint does not flag duplicate definitions.
- **B2 citation fix.** The ≥0.70 coverage check is at `fmine-gen/src/harness.rs:347`, not `fmine-calib`.
- **Codes for IW-04 and IW-08.** The proposed codes 323 and 224 are not in REGISTRIES. Use 301 and 206.
- **OB-OAC.** It fires per cycle and must not carry the day+3 deadline. P3b line ~790 still has it; sent to the P3b
  harmonizer.
- **Infrastructure incident.** `/Volumes/SANDISK_SSD` filled up (ENOSPC) during this pass. Shell commands in this
  session and its subagents cannot run until space is freed. Nothing was deleted.

## After P3c harmonization (lead)

- **P3c is bound to v3.** Lint errors went from 4 to 0. The banned-word and long-line checks could not be re-run
  after the disk filled; re-run them at assembly.
- **IW-08 milestones (binding).**
  - GATE-REG-01, the quote and edition verifier over the citations in this plan and in `reg_citations.toml`, is M0.
  - GATE-REG-02, the OB-REGWATCH pending-rule poller, is M1.
  - P7 must match.
- **IW-08 refusal code conflict.** P2 used 206 and P3c used 404. Resolve at assembly against the REGISTRIES
  meanings:
  - general citation or edition provenance failures take the 2xx code;
  - an integrity-floor edition mismatch keeps 404 only if 404's registry meaning covers it.
- **Noun `reg`.** Add `fpline reg show|diff|list` (class read) to the REGISTRIES §2.1 and P5 §44 verb tables at
  assembly.
- **Appendix J.** Docket PHMSA-2025-0019 also holds the 2025 ANPRM (90 FR 21715). The NPRM preamble cites
  192.714(b) for the remaining-strength sentence, but the amendatory text puts it in 192.712. Cite the amendatory
  text.
- **P3c's pre-trim backup** is in the session scratchpad (`scratchpad/draft/P3c_…/backup_harmonize_pre_trim.md`).

## After P3b harmonization (lead, binding)

- **P3b is bound to v6.**
- **Forecasts versus nowcasts (B7 F67, v6).** A commitment made after its target period begins is a nowcast. Nowcasts
  are reported separately and never count for M2 or T8 skill. Consequences:
  - **Wedge 1 July ceiling and multiplier.** A forecast registered in year Y of the multiplier for 1 July Y+1 uses
    PPI-FG(Y)/PPI-FG(Y−1), and year Y is already partly observed, so it is a *registered nowcast*. At M0 it shows
    the register-before-resolve mechanics (digest, receipt, resolution) and Ratebase's reproduction accuracy, but
    it is not prospective skill.
  - **Prospective-skill wedge forecasts.** Commit before the target period starts. Example: the multiplier for
    1 July Y+2, registered before 1 January Y+1.
  - **YTD-conditioned forecasts (MOR C020/C092).** The target is redefined as the remaining sub-period: the months
    after the registration cutoff (the "remainder target"). The target period then starts after commitment, so it
    can count. Calendar-year totals registered mid-year are nowcasts.
  - P7 GATE-RB-03, P8 §55 M0/M2 and P4 §36 must match.
- **P7 gate corrections (from P3b).**
  - GATE-RB-01 (M0 acceptance) includes KA-RB-03 and KA-RB-04, per D-12 and F20.
  - GATE-RB-04 uses 100% detection per mutation class, all 12 classes (F43). No "D̄ ≥ 0.80".
  - The KA-RB-05 rule is ≥95% within $1, with historical replay or the preregistered official row oracle (v5/v6).
- **In-kind share correction.** About 81% (81/100 in FY2023; 84/104 = 80.8% in FY2024), not "81–84%". Fix it in
  PLAN_SPINE D-38, P1 and every other site at assembly (rg "81–84").
- **KA-LIQ-01** cannot use Keystone nominations, because the column is empty (MOR C081). It uses deliveries and
  receipts only.
- **REGISTRIES.** Row 703 conflicts with lead decision 6. The nouns `company`, `watch` and `open` are added to §2.1
  at assembly (P5 §44 already has them).

## After P7 harmonization (lead)

- **P7 is bound to v6**, plus F72 and F75 from the lead's messages. Re-check it against the B7 FINAL.
- **Registers.** §52 has 258 gate records and 292 ids, the single definition point for every GATE/KILL id. Other
  Parts cite §52 or restate a threshold exactly as §52 gives it. §54 holds the IW-11 owner queue, including
  OPEN-SYS-GAS-2-FALLBACK and RISK-60 (the agent-deleted-artifact risk).
- **KA-FILE-01** is defined once, in P3d §28. P3b keeps a pointer alias. Fix at assembly.
- **Hand counts to re-verify by machine at assembly:** the §52.6 by-kind split and the §54.4 OPEN count (168).

## After P4 harmonization (lead)

- **P4 is bound to v8.** 1,529 lines and 27.6k words, with dense tables. It is a candidate for tightening in the
  review rounds.
- **REGISTRIES world key (binding fix).** In `sim.<scenario>.<seal8>`, both segments must be per-episode opaque
  aliases (P4 §32.9). The plain scenario name would leak which ensemble member is in use. Fix REGISTRIES §3 and P2's
  key table at assembly.
- **Verb table.** Add `fpline gym debrief` (IW-09, class read, gym mode) to REGISTRIES §2.1 and P5 §44.
- **OPEN-GYM-13** is narrowed by MOR C072 to a single eTariff check.

## After P8 harmonization (lead, binding)

- **P8 is bound to v8 (= FINAL).** 227 beads and 553 edges, acyclic. Firewall clean.
- **GATE-TRF-02** is at M2, as in P3b §19 and P8. P7 §52.3 must change from M1.
- **Missing gate records.** Add INT-FSIM-PACK-01 and INT-FTUI-01 to P7 §52.
- **fpline-fa-bridge (M0) → fpline-books (M1) edge.** Per D-30, M0 carries only the money-only FA shadow. That
  shadow is a module of `fpline-fa-bridge` with no dependency on `fpline-books`. The edge to `fpline-books` applies
  when the bridge proper lands at M2–M3. P5 §42 and P8 must show the edge from M2.
- **GasLib (this supersedes the earlier lead note on OPEN-HYD-6).**
  - FINAL D-14 requires owner-approved terms, and that binds.
  - The licence fact (CC BY 3.0, gaslib.zib.de) is recorded as evidence for the owner.
  - OPEN-HYD-6 sits in the owner queue, blocking M3.
  - Default if not approved by M3: SYS-HYD-1 runs on the manufactured network alone, and GasLib instances are
    excluded.
- **EBB backfill.** MOR C008/C093 "backfill first" yields to FINAL D-13: no bulk collection without owner approval
  (OPEN-DLV-8). A bounded forward probe per dataset is allowed.

## After P5 delta pass (lead)

- **P5 is bound to FINAL.**
- **IW-08 refusal codes, resolved.**
  - 206 `Stale` covers general superseded-edition use (P2 and P5).
  - Final, after the P3c delta: every Part uses 206 for any superseded-edition use, including integrity
    computations. 404 `StaleAsCurrent` keeps its canonical meaning: a stale instrument, record or point value.
  - Fix at assembly: REGISTRIES' revised-meaning row for 404 must drop "or superseded regulation edition".
- **GATE-ROBOT-01 (P7 §52)** must carry P5's IW-10 refusal-fix efficacy clause (≥0.8). Sent to P7.

## After P6 delta pass (lead, accepted)

- **P6 is bound to FINAL.** §50.10 is the SYS-GAS-2 fallback roster procedure; the roster is frozen empty until the
  end of M0.
- **Interpretations accepted.**
  - Fallback trigger T2 (12 months without forward harvest) counts only months after the owner approves EBB
    collection.
  - The bounded forward probe means current postings only. Retention bisection waits for owner approval.
- **Verbs to add to P5 §44.** `fpline survey roster freeze` (record) and `fpline survey roster show` (read).
  **Done (lead, 2026-11-28):** `freeze` is not in the closed verb list (§44.3), so the record verb is
  `roster register <slot>` (it freezes the roster); P6 §50.9 and §50.10 renamed, P5 §44.3 row added.
- **Refusal code.** An out-of-order fallback promotion uses FPLINE-REF-254 for now. A dedicated code from the free
  257–259 range is optional at review.
- **B7 status (lead, after DRIFT-CHECK).** B7 is a round-cap freeze, not convergence. D-21 and D-24 are frozen but
  unconverged (PLAN_SPINE). Planning review round 1 includes a dedicated out-of-family statistics reviewer for D-21
  and D-24.

## Assembly and whole-set lint (lead, 2026-11-28)

- **P9 is bound to FINAL.** Appendix B is filled (B1–B7 register); Appendix G has the Part I rows. Appendix H is
  the review fold-in and stays a placeholder until review round 1 integrates.
- **KA-RB-05 wording.** In FINAL, KA-RB-05 is the historical row replay, with a preregistered official row oracle as
  fallback. The ≥95%-within-$1 rule belongs to GATE-TRF-COS. HANDBACK and `planning/brenner/B7_cross_family_replication.md`
  were corrected to match.
- **Linter rules added** (`planning/tools/plan_lint.py`; pre-edit copy `plan_lint.py.pre-registerrule`).
  - A refusal-code cell carrying "(§7.6)" is a pointer into Part II §7.6, not a definition.
  - A §7.6 range row ("110–146"), or a compact row whose description starts "§nn:", is a pointer; a single-code
    row in the owning Part is the definition.
  - GATE-, KILL-, INT-, KA- and OPEN- ids may appear once in an owning section, plus once each in a register Part
    (VII §52 and §54) and the glossary (Appendix A). Two owning-section definitions remain an error.
  - The assembled plan is split by its `# PART` headings, so the same rules apply to it as to the drafts.
- **Cross-file fixes.**
  - 36 references of the form `REGISTRIES §n` now point at the in-plan registries: §1→§7.6, §2→§44.3,
    §3→§44.4, §4→§42, §5→§6.5, §6→§7, §8→§0.3.
  - P3c line 244 and P3d line 1524 were reflowed, so an external standard's section number ("B31.8S §2.2",
    "R6 §3.4") no longer begins a line and parses as an internal ref.
  - P5 GATE-WORD-01 and GATE-CHECK-01 rows now say "Owned by Part II".
- **Result.** The drafts and the assembled plan have 0 errors. The assembled plan is 17,860 lines.
  The remaining warnings are 9 `fpipe` mentions, all historical (Appendix B/C rows and B7 workspace paths), plus
  heuristic NUM-UNLABELLED warnings.
- **Review round 1 dispatched.** ntm `franken_pipelines--review`: panes 0–2 Codex (`cod1`–`cod3`), pane 3 Gemini
  (`agy1-stats`, the out-of-family D-21/D-24 review). Claude subagents: `cc1` (Parts VII–IX) and `cc2` (cut/merge
  and owner fit). See `planning/review/R1_ASSIGNMENTS.md`.

## Review round 1: reviews in, integration started (lead, 2026-11-28)

- **Reviews in.** Six reviewers produced 174 items:

  | Reviewer | Items |
  |---|---|
  | cod1 | 30 |
  | cod2 | 33 |
  | cod3 | 31 |
  | agy1-stats | 20 |
  | cc1 | 21 |
  | cc2 | 19 |

  `planning/tools/route_review.py` routed them by the Part files where their quoted `-` lines occur; 4 of
  1,341 quotes did not match. Eight pure-addition items were routed by hand, by section. The tables are
  `planning/review/R1_ROUTING.md` and `R1_bundle_<Part>.md`.
- **Statistics track.** The Codex re-audit (`R1-stats-reaudit.md`) gave 14 CONFIRMED-DEFECT/REVISE-FIX,
  3 ALREADY-HANDLED and 3 NO-DEFECT. The Gemini fixes did not pass as written, so a Claude third-family audit
  (`R1-cc3-stats-third-audit.md`) checks the Codex revisions. After it, one integrator applies the statistics items
  plus P4's non-statistics items, so that only one agent edits P4.
- **Lead decisions.** `planning/review/R1_LEAD_DECISIONS.md`.
  - The WorkflowCards noun is `workflow`.
  - The company agenda verb is `company agenda show`, because `agenda` is not in the closed verb list.
  - cc2-14 (move the provenance registers out of the plan) is rejected; cc2-18 (Appendix E as an index) is deferred.
  - cc1-02 (rider scope) is accepted as procedural, with no interpretation of the rider.
  - cod1-01 is applied only as the closure-inspection part, plus a conditional alternative in OPEN-001.
- **Licence rider.** The lead verified it: `frankensim/LICENSE` L12–62 is byte-identical in asupersync,
  frankensqlite, franken_accounting and franken_mining. Restricted Parties are OpenAI, Anthropic, their affiliates and
  anyone acting for them. The owner's question (b), whether agents from those families may build and test derived
  code, therefore has to be answered before BD-001. This goes in the owner report.
- **Snapshot.** The pre-round-1 copies of every Part are in `planning/draft/.assembly/P*.md`.
- **Integrators.** Nine Claude subagents: P0+P1, P2, P3a, P3b, P3c+P6, P3d, P5, P7, P8+P9. Each writes
  `planning/review/R1-dispositions-<Part>.md`.
- **Lead ruling: GasLib and M3** (raised by the P3a integrator). FINAL D-14 says only "Add GasLib cases only under
  owner-approved terms". OPEN-HYD-6 therefore gates the GasLib cases alone, and does not block M3, which runs on the
  manufactured standard and scale cases (D-15, D-19). P5 §43 said "OPEN-HYD-6 blocks M3"; its integrator was told to
  fix it. The P7 integrator was told to sync the §52.3 rows for GATE-PHYS-VER, KA-HYD and the card gates with P3a's
  revised rows.
- **Routing gaps, closed by message.** Some pure-addition hunks named a section in a Part where none of the item's
  quotes occurred, so the router missed that Part. The fixes:
  - R1-cc2-04 RecoveryLink: §19.7.3 to P3b, GATE-TRF-05 to P7.
  - R1-cc2-07: §44.3 to P5, GATE-WORK-01 to P7.
  - R1-cc2-02's P0 hunk was already applied by the P0 integrator.

  `route_review.py` now also routes by the `§n` in hunk headers, mapped through the real `## n.` headings
  (§20 is in P3b). `--no-bundles` writes only the routing table, and `--suffix` names both outputs.
- **Lead's tooling slip.** A check run on the integrated drafts rewrote `R1_ROUTING.md`. It was regenerated from
  the pre-round-1 snapshot (`--draft-dir planning/draft/.assembly --no-bundles`), and the live bundles were not
  touched. The run left 14 `planning/review/R1_bundle_*_check.md` files. They are redundant, but RULE 1 says they
  may not be deleted without the owner's command, so they go in the owner report.
- **Lead rulings from the P0/P1 integrator.**
  - `question run` and `workflow run` stop at the first `prepare` or `record` step, because a record step writes
    authority. P5 was told.
  - PLAN_SPINE S4 now lists §0.8 and §5.3. Its pre-edit copy is `planning/PLAN_SPINE.md.pre-r1`.
  - §0.8 makes ASSEMBLY_NOTES provenance only. The gate-sync pass after integration checks that each ruling
    beyond ADR-LEAD-01..07 is carried by its owning Part: GasLib/M3, the EOS tolerance, 206/404, and the run-stop
    rule.
- **Lead correction: EOS tolerance** (caught by the P5 integrator). The earlier lead ruling on FLU-1 vs D-18
  (sections "EOS tolerance" and "D-18 / FLU-1 tolerance" above) is **withdrawn**. It accepted an absolute 10⁻⁸ near
  zero, which relaxes FINAL D-18. D-18 requires relative error ≤ 1×10⁻⁸ at every published comparison point, with
  exact-zero oracle values checked explicitly under a convention recorded before the run. NIST's absolute test is
  reported as a diagnostic only. Corrected: P3a §12.9 and OPEN-FLU-1, P8 BD-206 and WP M3, HANDBACK line 45 and
  its plan copy. P7 was told to fix GATE-EOS-NIST, C-10, oracle class 4 and OPEN-FLU-1.
- **Lead correction: the EBB probe** (raised by the P3c+P6 integrator). The earlier lead allowance of "a bounded
  forward probe per dataset" before owner approval (OPEN-DLV-8; "EBB backfill" above) is **withdrawn**. FINAL D-13
  starts the collector only "after owner approval", and the D-12 default is "No collection", which a default may
  never widen. The posture is now "no collection, probes included" until OPEN-EBB-HARVEST is approved. Corrected:
  P3a (§11 sources row and the §14 posture), P3b (§17 rows at lines 556 and 908), P6 §47 (lines 413, 486 and 540),
  P7 (OPEN-010, GATE-DATA-04) and P8 (BD-067 and the WP-09 note). The 2026-11-27 planning-time GTN probe (P6 §46.4)
  remains a recorded fact of planning research, not system collection.

## Round 1 sync: lead confirmations (2026-11-28)

- **FPLINE-REF-613 → `AlphaAllowanceUnavailable`.** Confirmed. Under AM-13, 613 fires when a release's scheduled
  allowance αᵢ is below the registered α_min, or when no funded slot remains. "Budget exhausted" was wrong, because
  the sum Σαᵢ ≤ α is never exhausted under α/[i(i+1)].
- **KA-SCHED-06 at M1.** Confirmed. Its owner is P3b §17.3.2, the Gasday scheduling feasibility row, and Gasday
  Timely and allocation are WP-20 (M1).
- **Done by the lead outside the Parts, from the sync report §2.3:**
  - PLAN_SPINE S3 gains `WF-`, `Q-` and `AM-`, plus `wfr_` and `rcl_`.
  - REGISTRIES rows 102, 208 and 344 and the tailboard row now carry the P2, P6 and P3c wording.
  - The REGISTRIES prefix list gains `rcl_` and `wfr_`.
  - The SHA-256 of PLAN_SPINE_D_R1_STATS.md is pinned in §0.8 and in the spine status block.
- **Already done.** The `gates.toml` acceptance-class column is in P7 §51.10, at the "Milestones are computed"
  bullet.
- **Not minted.** The OB ids for the reporting clocks. They are optional, and round 2 may propose them.
- **Appendix H** (H.1–H.6) is filled from the round-1 dispositions and the sync report.
- **Reassembled.** The plan is 18,690 lines. Lint gives 0 errors on the drafts, on the assembled plan and on the
  R1 statistics file.
- **Round 2 dispatched** (`planning/review/R2_ASSIGNMENTS.md`). Draft Parts stay frozen until all six reviews are
  in, so that quotes match during routing.

## Review round 2: lead confirmations

- **R2-cc2-11 (P3c §22.9) is confirmed.** FINAL D-24 has K cover "the applicable short statutory clocks". A
  reassessment cycle runs 7 calendar years for gas and 68 months for liquids, which is not a short clock. K therefore
  spans one only when the task card scores reassessment timing. Otherwise the reassessment stays an open obligation
  at its date in the post-U state, and the residual values its owner cash. §0.8 rule 1 governs, so MOR C034 cannot
  widen D-24.

## Review round 2: integration status and tooling (2026-11-28)

- **Integration.** Twelve Parts were integrated by six Claude integrators, and each Part lints to 0 errors.
- **The statistics chain.**
  - Codex reviewed 17 items.
  - Gemini re-audited them: 16 defects confirmed, 10 fixes revised, 1 misreading, and a fix-induced rate of 69–75%
    from round 1.
  - The Claude third-family audit was cut off by the weekly usage limit (resets 2026-12-04). It produced no
    findings.
  - Substitute chain: Gemini re-audits the six held-back items (part B). A fresh Codex pane then integrates,
    verifying each Gemini revision by script. A revision it finds defective goes to round 3 (LEAD-R3) rather than
    getting a third, unaudited version.
  - The brief is `planning/review/R2_STATS_INTEGRATE_BRIEF.md`.
- **The cross-Part sync** runs on a Codex pane (`planning/review/R2_SYNC_BRIEF.md`). Claude subagents are
  unavailable until 2026-12-04.
- **Lead changes to tooling and registries:**
  - `planning/tools/plan_lint.py` WORLD_RE gains `shp\.[^:\s]+` (R2-agy1-05); the pre-edit copy is
    `plan_lint.py.pre-r2`.
  - In REGISTRIES, FPLINE-REF-381 is tombstoned into 301 (R2-agy1-10).
  - The key grammar's world line becomes `shp.<dep> | sho.<dep>.<opid> | live.<dep>.<opid>`.
- **Still to do in REGISTRIES:**
  - the memo kind `service_request`;
  - the wall-crossing effect families;
  - the FD-CORE-00 stack-lock row;
  - the remap examples that still print `shp:`.

## Review rounds 3 and 4 (2026-11-28)

- **Round 3.** Codex and Gemini reviewed 73 items. They were integrated by four panes, partly within one family
  (L3-04). The sync made 119 fixes. The plan reassembled to 19,544 lines.
- **Round 4.** Each Part was reviewed by the family that had not integrated it in round 3. There were 39 items, plus
  the validation loop. Integration was cross-family, and the sync made 66 fixes. The plan reassembled to 19,731
  lines. Lint reports 0 errors. The DAG has 237 beads and 663 edges, with no cycles.
- **Status.** The plan is not at steady state at the contract level (H.9), and the statistics track is not converged
  (H.7). Round 5 runs with Claude from 2026-12-04 (H.10).
- **Lead changes in these rounds:**
  - PLAN_SPINE S3 gains `rdt_`, `KEY-`, `KA-`, `drf_`, `dsa_` and `gtr_`.
  - REGISTRIES gains pointer sections for rounds 3 and 4.
  - H.8 and H.9 were written. H.9 corrects H.8's "did not restructure" wording (R4-cod2-10).
- **Owner report:** `planning/OWNER_REPORT_2026-11-28.md`.

## Review round 5: the external deep review (2026-11-28)

- **Input.** The owner supplied `planning/review/R5-ext1.md`, written by a GPT-family model, with the instruction to
  reflect all of it. It has 77 findings and 8 programs.
- **Integration.** Ten Claude integrators worked under the L5 rulings and resumed after a usage limit. They produced
  314 Part rows: 287 agree, 27 somewhat, 0 disagree. Their verification is in 59 scripts and a set of primary-source
  fetches.
- **Binding amendments.** The integrators' fragments became `planning/PLAN_SPINE_D_R5_EXT.md`, AM-36..AM-51,
  registered in §0.8 and applied everywhere by the placeholder pass.
- **Sync and statistics.** The Codex sync made 237 fixes. Gemini audited the 12 statistics amendments and found 8
  defects. Codex verified those fixes by script: 1 applied as written, 7 corrected, 3 nits, 0 unresolved.
- **Result.** The plan reassembled to 23,360 lines, and lint reports 0 errors. The DAG has 263 beads and 754 edges,
  with no cycles and BD-001 as its only root. The worked-example sims reproduce. The snapshot is in
  `planning/draft/.assembly-r5/`.
- **Lead edits:**
  - S3 gains the round-5 prefixes and the `CLOSEPOL-`, `EQSET-` and `LAW-` ids.
  - S4 gains §0.9.
  - REGISTRIES gains a round-5 pointer section.
  - Refusal 704 is renamed `NegotiatedFormulaUnauthorized`. 542 and 543 are allocated.
  - H.10 and H.11 are written.
- **Next.** The owner directed bead conversion with polishing rounds (H.11). The tools are
  `planning/tools/beads_import.py` and `planning/beads/ENRICH_BRIEF.md`.

## Bead conversion and round 6 (2026-11-28 to 2026-11-29)

- **Import and enrichment.** The §57 rows became 263 beads and 754 edges in `br`, with prefix `fpl`. Ten enrichment
  batches made every bead a self-contained work order (`planning/beads/`).
- **Polish round PR1.** Families were rotated so no batch went to the family that wrote it. All ten batches were
  `material`: 65 beads and 463 edges added, nothing removed, and the checker is clean on 328 beads. Snapshots are
  `issues-pre-pr1` and `issues-pr1`.
- **Round 6.** The bead workers reported 188 plan defects (`planning/review/R6-from-beads.md`): 55 M, fixed; 115 R,
  ruled under L6-01 to L6-07; 18 N. Six integrators, one per Part, applied 278 Part-items. The sync allocated
  refusals 625 and 711 and queued 116 bead actions for PR2.
- **Lead edits:**
  - the REGISTRIES round-6 pointers;
  - H.11 and the planned H.12;
  - the §57.1 and §57.6 counts, and the conversion record.
- **Result.** The plan reassembled to 24,249 lines, with 0 lint errors (22 warnings in the drafts). The snapshot is
  in `planning/draft/.assembly-r6/`.
- **Next.** Polish round PR2 runs on Codex and Gemini, because Claude subagents hit their weekly limit until Dec 5.
