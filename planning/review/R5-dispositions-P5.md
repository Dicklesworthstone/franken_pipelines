# Round 5 dispositions: P5 (§38–§45)

Integrator: G08, the round-5 P5 integrator. It applied THE EXACT PROMPT to
`planning/draft/P5_substrate_suite_engineering.md` in place, using Edit only. Line numbers are those of the file
after integration.

**Family disclosure (L5-09).** The reviewer is GPT-family. This integrator is Claude, which makes the pass
cross-family. There is no departure from the lead rulings.

**Verdict counts:** 13 agree, 1 somewhat agree, 0 disagree. The item list is 9 primary (X-01, A-01, A-02, A-03,
A-05, A-07, A-08, A-11, A-12) and 5 secondary (C-03, P-09, A-04, A-06, A-09). The task text listed A-06 as primary,
but R5_ROUTING makes P8 its primary, so only P5's side is applied here.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| X-01 Semantic specification compiler (primary) | Somewhat agree | New §42.6 (1475–1534) is the program's owner. Its parts are: why; what it compiles; a family-owner table; where it lives (`xtask spec` plus a `semantic` module in `fpline-registry`, no new crate); a first slice of four families at M3; dependencies; GATE-SPEC-01 with §0.9's seeded regressions plus the netted close and constant-storage PDE; and KILL-SPEC with OPEN-SUB-16. The §42.5 layout gains `contracts/` (1458), and the §42.5 open items name OPEN-SUB-16 (1471). | The diagnosis is right: §14.7 and the old §39.6 cited one topic with two conservation meanings, and every ID still resolved. I agree with typed contracts, minimal fixtures, dependency receipts and independent oracles. I only somewhat agree with timing and scope. The four families' records first exist at M1–M2, so M3 is the earliest honest slice (L5-06), and plan-table generation waits for M4–M6. Generation can cost more upkeep than the drift it removes, which is why KILL-SPEC measures that over two epochs. The suite-wide reuse claim is kept as [HYP]. No M0–M2 acceptance depends on the compiler. |
| A-01 ClosePolicy (primary) | Agree | §39.6 rewritten (468–521): one `ClosePolicy` (`CLOSEPOL-*`) with four separate components (physical, title, tracker, and a five-axis close status), an acceptance rule that blocks only on a cited `required` component, three worked counterexamples, and KA-SUB-15. The superseded G = U − r_U·R and liquids U − PLA rules are quoted as superseded. Also INV-SUB-10 (681–683); GATE-CLOSE-01's KA-SUB-15 cases (a)–(d) plus liquids (745–750); the settlement axis in Vintages (522). | Verified with `R5-sims/P5/a01_close_policy.py`. On the review's case (R 1,000, D 990, ΔLP +10, 10 Dth retained, 3 Dth band), the old rule gives G = −10 and refuses a correct close. Physical U = 0, and the tracker records +10 Dth over-recovery. The matched-retention case (U = 10, G = 0) passed under the old rule and now opens a physical case. For liquids, U − PLA = −200 bbl against a 50 bbl band, and an equal PLA hid a 200 bbl residual. The rewrite restores D-08 (see R5-amend-P5.md). |
| A-02 §43 consumes the EquationSet (primary) | Agree | §43.2 rewritten (1554–1590): an `EQSET-*` registry row per rung, owned in §13.4–§13.5 with §43 generated from it; the reduced R2 row's O(Ma²) convective omission stated; the EOS storage derivative ∂ρ/∂p = (M/(ZRT))[1 − (p/Z)∂Z/∂p] (1570); and the conservative storage difference [S(xⁿ⁺¹) − S(xⁿ)]/Δt, with no constant mass matrix (1576). KA-HYD-01's telescoping identity is kept. Also FMT-CERT-1 gains `eqset` (1676), PO-NUM-4 (1688), KA-SUB-16 (1695), GATE-PHYS-VER (1702) and gym hooks (1704). | Verified with `a02_storage_derivative.py`. The formula matches a central difference to 6×10⁻¹⁰. With an illustrative Papay Z (not GERG), the superseded coefficient is 11.6% low at 7 MPa, and a lagged constant coefficient misses a 5.5→7.0 MPa fill by 12.4%. The constant-Z box residual still telescopes exactly at N = 1, 2, 16 and 128 (234.10364487134223 kg/s), which the bundle's keep-list requires. The derivative is written with molar mass M to match §13.4's convention, where the review wrote A/(ZRT) per unit area. |
| A-03 Nondimensional Newton (primary) | Agree | §43.3 Newton policy (1606–1629): D_F per equation class, D_x with floors, φ = ½‖D_F⁻¹F‖², a scaled trust region and dimensionless stopping, scales frozen per step solve, a re-scaling that restarts the line search, activation-time block scaling, and dimensional post-solve checks. Also KA-SUB-17 (1697) and certificate fields `newton_row`, `scale_digests` and `scaled_residual_inf` (1676). | Verified with `a03_newton_scaling.py`. The review's trial raises raw φ in Pa (500,000.5 → 605,000.125) and lowers it in MPa (0.5000005 → 0.125000605). Scaled, it lowers φ from 1 to 0.73 in both units. Constant row scaling leaves the exact Newton step unchanged (max relative difference < 10⁻⁶ over 200 systems), so the defect is in globalization and stopping, as the review says. |
| A-05 Persistence contract (primary) | Agree | §39.3 `Durable` and `Episodic` bullets (362–368): one flush per batch is now an optimization, not a ceiling. New six-part persistence contract (384–415): new files, directory entries, ordering, what success means, faults (`WriterDegraded`, exit 4; 505 for the in-flight batch), and environmental preconditions with darwin F_FULLFSYNC (OPEN-SUB-13). Also §39.4 root-last over durable chunks (420); INV-SUB-09 (680); INV-SUB-37 (688); PO-TRENCH-3 and PO-TRENCH-9 (696, 702); §39.9 budget row and supervision (645, 650); GATE-TRENCH-LAB-01's persistence-fault model (762); SLO-SUB-02 (796); §44.6 doctor (2032). | [FACT] Linux fsync(2), man7.org (man-pages 6.19), accessed 2026-11-28: the directory-entry passage and the 4.13 write-back error passage are quoted. [FACT] The macOS fsync(2) manual page was read on the darwin host on 2026-11-28 for F_FULLFSYNC. Device honesty, filesystem support and local storage stay preconditions, not proofs. |
| A-07 Backup, restore and replay horizons (primary) | Agree | New §39.13 (815–866): four replay classes (`integrity`, `decode`, `reproduce`, `reexecute`) with horizons; the evidence recovery bundle (`erb_`, FMT-ERB-1) with lane join and key recovery (OPEN-SUB-14); sealed-cut backups to a separate failure domain; restore onto an empty host with `met`, `partial` or `not_met`; and GATE-RESTORE-01 at M0 (integrity, decode) and M1 (reproduce a tariff calculation and a corrected close, reexecute an episode, and a missing licensed artifact → `partial`). Also reader-version text (346, 776); GC (426); §39.10 backups are not a second writer (674); INV-SUB-38 (690); milestones (771); FMT-ERB-1 (791); §40.4 step 6 (1029); verbs (1845–1847); family `erb` (1935); doctor backup age (2033). | The 24-month binary retention only covered `reexecute`, while long-lived claims implied more. GATE-RESTORE-01 starts at M0 because CELL-FCST registers forecast commitments at M0 that outlive the host. |
| A-08 Feature closure, TUI and TLS (primary) | Agree | §40.2 `BuildProfile` (896–913): one cargo invocation per process, a resolved-feature inventory, edge classes, and native and unsafe components. FD-FTUI-00 row corrected (927). §40.3 states the TLS boundary (964–969, OPEN-SUB-15) and the TUI posture (972–984: feature off, with UA-FTUI-01 or accepted consequences before enabling it, because asupersync's defaults include `nightly-outcome-try`). Also §40.4 step 1 couples FD-FTUI-00 only on a profile that admits the feature (1015); §42.2 scorer build separation (1288); L-3 limited to `fpline-*` with third-party code inventoried (1305); §44.5 INT-FTUI-01 accidental-activation case (2012). | [FACT] The Cargo Book "Dependency Resolution" page was fetched 2026-11-28: "Dependencies are resolved with the union of all features enabled on them", and the `--workspace`/`-p` unification sentence. [FACT] The ring README was fetched 2026-11-28: "Most of the C and assembly language code in ring comes from BoringSSL." The ftui-runtime @ `50f141494` and asupersync @ `d6364ac47` manifests were re-read. The review's conflict is real but conditional. The narrower boundary is accepted and stated, and a provider swap needs its own admission. |
| A-11 LOC variance (primary) | Agree | §42.4 budget protocol (1435–1448): the upper budget is a complexity warning; five variance classes; only class 4 (removed scope) needs a scope-change ADR; completion is shown by acceptance contracts, not LOC. Also GATE-SCOPE-01 never fails a crate for being small (1465). | "Far under budget means the plan over-scoped it" was an incorrect delivery inference. The acceptance pair (a smaller passing crate passes, a larger crate missing a behaviour fails) is now the stated rule. |
| A-12 Audit side effects and abnormal outcomes (primary) | Agree | §44.2 (1758–1772): designed exits; the corrected panic fact; five-case abnormal-outcome classification; recovery by key replay or status read; never infer "not applied". Also: exit-4 row (1751); §44.3 `read` and `compute` change no domain state, while audit records are security records (1805); INV-SUB-39 and KA-SUB-18 (2059–2066); GATE-VERBS-01 M1 stage (2077); §45.3 AccessEvent statement (2144) and a new "Access audit" policy row (2153): idempotent key, cache hits audited, lane join, fail-closed `AccessAuditUnavailable` for walled reads, best-effort Public reads counted as gaps, and the daemon-down snapshot writes none. Also SLO-SUB-07 (801), CELL-AUD (329) and the F1 snapshot (708). | The plan was factually wrong. "Exit 1 is never emitted, so a panic is distinguishable" fails because a Rust main-thread panic exits 101 ([FACT], doc.rust-lang.org/std/macro.panic.html, fetched 2026-11-28). That supports the review's point, and the sentence is corrected. Fail-closed is chosen for required-audit reads because an unaudited walled read is the 18 CFR 358 failure the walls exist to prevent. |
| C-03 TimeBasis (secondary; P3b primary) | Agree | §38.2 Rust block: `TimeBasis` (PhysicalDuration, GasDay, CalendarDay, ContractDay, BillingPeriod), with `PerDay<K>` replacing `PerGasDay` (62–66). The law row "Daily quantities and rates" (79). INV-SUB-05 (231), KA-SUB-14 (276), GATE-UNITS-01 now includes 14 (278). §16.3 owns the meanings. | A physical per-day rate is per 86,400 s, while a gas-day quantity spans 23, 24 or 25 h. Conflating them misstates DST-day totals. The CalendarDay definition is quoted from the EIA glossary [FACT, accessed 2026-11-28]. Refusals 180 and 186 are existing codes. |
| P-09 GERG versus PR cards (secondary; P3a primary) | Agree | §41.6 card tranche T2 (1166): four model-specific parameter families, each with its symmetry or reciprocal rule. GERG uses β_ji = 1/β_ij with γ unchanged. PR kᵢⱼ is symmetric. A PR card offered as GERG refuses at admission. NIST oracle permutation fixtures. | Verified with `p09_gerg_reciprocal.py`. The reciprocal rule reproduces f_ij to < 10⁻¹⁴, and reusing β_ij for the swapped order differs whenever β ≠ 1. That makes the old "k_ij card" wording a real error for GERG. |
| A-04 Profile-conditional admission (secondary; P7 primary) | Agree | §40.3 clause 1 (946) and INT-AS-001 per `BuildProfile` and per process (986–1002), with (a)–(d), lawful absence passing, and the M0, KILL-FSQL, M1 CLI-only, M3 fnx and satellite matrix. Also INV-SUB-16 (1042); refusal 501 wording (1049); §39.5 KILL-FSQL as its own profile with fsqlite required absent (451); L-1 (1297); L-4 restricted to production normal and build closures (1308); GATE-SCOPE-01 (1465). | A workspace-union predicate fails a lawful fsqlite-absent or pre-fnx build and misses a duplicate inside one process. §52.4 (P7) owns the INT-AS-001 gate row, which P7 has already aligned (P7 line 749). |
| A-06 No truncation in verification (secondary; P8 primary) | Agree | §39.11 F2 (709–725): the verifier classifies without mutating. (a) An uncommitted torn append, proven beyond every committed boundary, is quarantined, and the writer resumes in a new segment. (b) A possibly committed range goes through reviewed repair. (c) An unrecoverable committed range is a recorded loss. Truncation for space only happens after preservation. Also PO-TRENCH-10 (703); the GATE-TRENCH-LAB-01 three-fixture boundary (766); §44.6 (2035) diagnoses and never truncates, with F2(a) as the only automatic disposition; §39.9 supervision (650). | BD-023's "verification truncates to the last verified record" (P8 line 1031) would discard a possibly committed range without review. P8 owns the bead text. P5 now owns the rule. |
| A-09 Executable specification (secondary; P0 primary) | Agree | §44.2 IW-01 row (1789): resolves `CLOSEPOL-` and `EQSET-` and, from §0.9's release bundle, an ID's owning semantic object, consumers, beads and checks offline, with `historical_report_only`. §42.6 is the compiler that §0.9 names (1477–1481). | P0 §0.9 (added this round by the P0 integrator) owns the bundle. P5 supplies the resolver and the compiler, with one owning statement each. |

## Registry requests

The lead allocates final numbers. Each id below was grepped across all Parts, PLAN_SPINE.md and REGISTRIES.md on
2026-11-28. P1 and P7 already cite several of them consistently with this Part (see Cross-Part notes).
- **Refusal codes (two new, both exit 4, 5xx, the §39 block 540–549).** 542 and 543 are free.
  - `AccessAuditUnavailable`: a required-audit read could not make its `AccessEvent` durable, so nothing is released. Owner §45.3. Suggested 542.
  - `WriterDegraded`: a persistence fault or escalated writer put the context into read-only degraded mode. Owner §39.3. Suggested 543.

  The Part names them without numbers so that `plan_lint` stays clean. After allocation, the lead replaces the names
  in §39.3 item 5, §39.9, §44.2's exit-4 row, INV-SUB-39 and §45.3, and adds both to REGISTRIES line 507 ("Exit 4:
  506, 540, 541").
- **Refusal wording.** FPLINE-REF-501 meaning: "a second asupersync package identity in one runtime process graph, or a split Cx-coupled bump".
- **REGISTRIES line 441 (stale merge note).** "close with L&U outside the tariff band is TitleUnbalanced" contradicts A-01. Suggested: "close failing its ClosePolicy acceptance (a cited required component) is TitleUnbalanced". The canonical 102 row (line 137) is already consistent.
- **OPENs.**
  - OPEN-SUB-13: the supported filesystems, devices and flush modes for the persistence contract (§39.3).
  - OPEN-SUB-14: the backup failure domain and key-recovery custody (§39.13).
  - OPEN-SUB-15: the TLS boundary, either ring's admitted native code or a qualified `tls-core` provider route (§40.3).
  - OPEN-SUB-16: the first-slice scope and retirement test of the specification compiler (§42.6).

  All four go to §54.4.
- **Gates and kills.** GATE-RESTORE-01 (M0 and M1 stages, owner §39.13); GATE-SPEC-01 (M3, owner §42.6); KILL-SPEC (§42.6).
- **KAs.**
  - KA-SUB-14: TimeBasis, §38.11, M0.
  - KA-SUB-15: ClosePolicy cases, §39.6 and §39.12, M1.
  - KA-SUB-16: storage Jacobian, §43.6, M3.
  - KA-SUB-17: unit-invariant stopping, §43.6, M3.
  - KA-SUB-18: abnormal-outcome matrix, §44.7, M1.
- **Proof obligations.** PO-TRENCH-9 (persistence ordering), PO-TRENCH-10 (damage classification), PO-NUM-4 (interval conservation).
- **Invariants.** INV-SUB-37 (acknowledged `Durable` evidence survives modelled faults; the verifier never mutates), INV-SUB-38 (stated replay class), INV-SUB-39 (read and compute change no domain state; fail-closed audit). The header ID block now reads INV-SUB-01…39, KA-SUB-01…18, PO-TRENCH-1…10 and PO-NUM-1…4.
- **Context.** CELL-AUD (access audit, Shadow and Live, M1).
- **Formats and prefixes.** FMT-ERB-1; record prefix `erb_`; effect and record family `erb`. Plan-id prefixes `CLOSEPOL-` and `EQSET-` go in `registries/ids.toml`.
- **Registry files.** `registries/close_policies.toml`, `equation_sets.toml`, `build_profiles.toml`, `replay_classes.toml` and the `registries/contracts/` directory.
- **Verbs.** No new verb word. `replay bundle prepare|show|verify` and `replay restore run` use existing words from the closed list.
- **Upstream ask.** UA-FTUI-01: set `default-features = false` on ftui-runtime's optional asupersync edge (Appendix F.8).
- **Spine S4.** None needed. The lead added `0.9 The executable specification bundle` to PLAN_SPINE.md S4 (line 135) during this pass. The temporary `plan-lint: allow XREF-BROKEN` comments I had placed on the three §0.9 references were removed, and those references now lint as ordinary cross-Part warnings.

## Cross-Part notes

- **INT-AS-001 (P7 §52.4).** P7 line 749 already checks per `BuildProfile` and per process, with the (a)–(d) shape of §40.3. P7 should keep the profile matrix in step with §40.3: M0, M0+KILL-FSQL, M1 CLI-only, M3 with fnx, and satellites. RISK-53 and RISK-56 already point to profiles.
- **PO-TRENCH-3.** It now reads "root-last over durable chunks", and its boundary is the persistence-fault model. Any P7 or P8 copy should point to §39.11 and not restate it.
- **GATE-TRENCH-LAB-01 (P7 line 674).** Add §39.12's two new boundary groups: the persistence-fault model (PO-TRENCH-9) and the three seeded-damage fixtures (PO-TRENCH-10), each with its own F2 disposition.
- **INT-FTUI-01 (P7 line 753).** It is aligned on feature-off. It needs the failing accidental-activation case (§44.5) and the toolchain consequence (`nightly-outcome-try` in asupersync's defaults).
- **BD-023 (P8 line 1031).** The acceptance "verification truncates to the last verified record" must become §39.11 F2's three dispositions, with no truncation by a verifier (A-06, P8 primary). BD-109, BD-031 and BD-143 copies should point to §39.11 F2 and §44.6. New beads from BD-238 onward are needed for: the persistence contract and fault harness (§39.3); backup, ERB and restore with GATE-RESTORE-01 at M0 (§39.13); BuildProfile inventory (§40.2); scope variance classes (§42.4, BD-114); the abnormal-outcome matrix KA-SUB-18; the AccessEvent policy and CELL-AUD (M1); and the X-01 first slice at M3.
- **GATE-CLOSE-01 and RISK-40 (P7 lines 612 and 879).** "An out-of-band residual is refused" should become "a physical discrepancy opens a case; acceptance blocks only on a ClosePolicy component its cited rule marks required" (§39.6). P7's KA-MEAS-06 [KA-SUB-15] (line 523) already matches.
- **GATE-PHYS-VER (P7 line 500).** Add KA-SUB-17 and PO-NUM-4 alongside KA-HYD-07 [KA-SUB-16] (line 498), which already matches.
- **GATE-VERBS-01 (P7 line 695).** Its M1 transport stage includes KA-SUB-18.
- **New gates and OPENs.** GATE-RESTORE-01, GATE-SPEC-01 and KILL-SPEC go in §52; OPEN-SUB-13 to 16 go in §54.4. P1 already cites GATE-SPEC-01, KILL-SPEC and OPEN-SUB-16 at M3 (P1 lines 270, 326 and 396), consistent with §42.6.
- **P3a.** The §13.5 Newton text should point to §43.3's `NEWTON-*` row and not restate the merit or stopping rules. §13.13 should register one `EQSET-*` row per rung. §14.7 remains the physical-balance owner that §39.6 cites, and its retention and tracker text should name `ClosePolicy`. §12.4 owns the GERG reciprocal rule.
- **P3b.** §16.3 owns the TimeBasis meanings, the hourly-profile rule and `uniform_profile` (C-03 primary).
- **P3d.** The GATE-CLOSE-01 pass condition (§25) should follow the ClosePolicy wording above.
- **P9.**
  - E.1 should point to §43.2's EquationSet and storage difference, §43.3's Newton row, and the corrected laminar blend.
  - E.7's balance row should be the ClosePolicy physical component, with no tariff term.
  - F.8 should list UA-FTUI-01.
  - UA-FSIM-05 shares only a mixture-pair id across the card families (§41.6).
- **P0.** §0.9 owns the release bundle (A-09). §42.6 is the compiler that §0.9 names. P0 should cite §42.6 as X-01's owner, which it already does.
- **P2.** §7.3 knowledge-state axes are listed as an X-01 family. GATE-CORE-05's audit should accept the §45.3 AccessEvent policy: fail-closed for walled reads.
- **P4.** §35.7 exploit-defense predicates are an X-01 first-slice family. Gym AccessEvents live in the exchange journal (§39.3), and D-23 conduct scoring reads attempted crossings from it.

## Amendment fragments written

None. `planning/review/R5-amend-P5.md` records that no P5 item conflicts with binding text, and lists the clauses
checked: D-08, FINAL D-15, D-27, D-29, FINAL line 274, KA-RB-04 and R1–R3 and R5 lead decisions.

## Verification and lint

- **Sims.** All four sims pass under `python3 -I`, numpy only: `a01_close_policy.py`, `a02_storage_derivative.py`, `a03_newton_scaling.py` and `p09_gerg_reciprocal.py`. No R1 or R2 statistics number moved, so no statistics sim was rerun.
- **External facts (fetched 2026-11-28).**
  - Linux fsync(2), from man7.org;
  - the macOS fsync(2) manual page, read on the host;
  - the Cargo Book "Dependency Resolution" page;
  - the Rust std `panic!` page (exit code 101);
  - the ring README (C and assembly from BoringSSL);
  - the EIA glossary (calendar day);
  - the ftui-runtime @ `50f141494` and asupersync @ `d6364ac47` manifests.
- **Lint.** `python3 planning/tools/plan_lint.py planning/draft/P5_substrate_suite_engineering.md` reports 0 errors and 274 warnings: 273 XREF-NOT-IN-SET, which are cross-Part references expected in a single-file lint, plus the NUM-UNLABELLED heuristic summary. The Part carries no lint suppression.

## Lines before → after

`planning/draft/P5_substrate_suite_engineering.md` went from 1,830 to 2,242 lines (+412, +22.5%; no growth cap under
L5-10). Most of the growth is the new §39.13 (52 lines), §42.6 (60), the §39.3 persistence contract (32), the §39.6
ClosePolicy rewrite, §40.2–§40.3 (BuildProfile, TLS, TUI and INT-AS-001), and §43.2–§43.3. No existing feature was
removed. Each replaced rule survives only as a quoted "superseded" counterexample, and each duplicate copy now
points to its owner. Those copies are INV-SUB-09, -10 and -16, refusal 501, L-1, L-3, L-4, SLO-SUB-02, the §39.9
budget row, the formats intro, PO-TRENCH-3 and §40.4 steps 1 and 6.
