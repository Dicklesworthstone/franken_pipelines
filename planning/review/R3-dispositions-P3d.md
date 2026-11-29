# Round 3 dispositions for P3d

Line numbers refer to the integrated Part. Three agree and one somewhat. The same-family row was written by Codex and checked against its owning sections and binding decisions under L3-04.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R3-agy1-06 | agree | §25.4.2, ll. 174–200, caps short-term funding at CWIP and specifies the zero-CWIP path. §25.14, l. 606, checks all three fixtures. | FERC assigns short-term debt first and applies the remaining-capital weights only when CWIP exceeds it. Independent calculation gives $303,333.33 and $320,000.00 at S < W, $416,666.67 and zero at S > W, and no accrual at W = 0. The M0 test stays behind D-12's firewall. [18 CFR Part 201, Gas Plant Instruction 3(17)](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-F/part-201), [173 FERC ¶ 61,248, ¶77](https://www.ferc.gov/sites/default/files/2020-12/G-7-FA15-16-000.pdf) |
| R3-agy1-10 | somewhat | §28.2, ll. 1357–1361 and 1375–1382, ties Form 3-Q to the Form 2/2-A criteria, specifies the Form 6 annual page tiers and uses ICA §20 coverage for Form 6-Q. §25.8, ll. 484–485, points to Stamp for the applicable forms and dates. | §260.300(b)(1) incorporates the form instructions, which give the two gas thresholds and projected data for new entities. For oil, §357.4(b)(1) and FERC's 2025 notice state the quarterly jurisdiction test. The instructions expressly cover full filers and describe the annual partial schedules. The proposed exclusion of every partial filer from Form 6-Q was omitted. [18 CFR 260.300](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-G/part-260/section-260.300), [FERC gas form instructions §II](https://www.ferc.gov/sites/default/files/2022-08/Form2-2A-2-3Q-Instructions-20220804.pdf), [18 CFR 357.2](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-R/part-357/section-357.2), [18 CFR 357.4](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-R/part-357/section-357.4), [FERC oil form instructions §II](https://www.ferc.gov/sites/default/files/2022-02/Form6-6Q-Instructions-20220221_0.pdf), [90 FR 13742](https://www.govinfo.gov/content/pkg/FR-2025-03-26/html/2025-05108.htm) |
| R3-agy1-16 | agree | §26.4, ll. 742–743, replaces the duplicated crosswalk with §7.6's pointer. §27.11, ll. 1272–1273, uses canonical FPLINE-REF-790 and retains the operative pressure citation. | §7.6 already carries the ten historical mappings. System behavior uses the canonical refusals and their domain owners. |
| R3-cod3-19 **(same-family)** | agree | §28.4, ll. 1433–1439, uses the canonical guard. §28.10, l. 1561 and ll. 1568–1576, makes M1 closure a stable `record` with a result or typed oracle-blocked reason and requires all three passes for assured output. | FINAL D-11/D-12 and P7 C-31 distinguish the production CosShadow gate, the independent row oracle and the renderer test. Passing the row oracle therefore cannot alter the base M1 acceptance class. The guard covers each pending or failed prerequisite, including a failed renderer after the oracle passes. §26.8 continues to govern CosShadow challenge packets. |

## Registry requests

No new IDs. The existing KA-FA-01 and KA-FILE-01 rows cover the revised fixtures and acceptance rules. `FilingSpec` holds the verified applicability sources and exceptions.

## Cross-Part notes

- **P7 §52.3 and P8 BD-090.** Keep both nonzero AFUDC cases and the W = 0 case in KA-FA-01. The detailed BD-090 row already includes all three. The shorter P8 evidence row at l. 205 still needs the zero-CWIP case or a pointer to the owning fixture.
- **P7 §§51.10, 52.3 and P8 §55.4/BD-144.** The revised shared rows already match the stable `record` class and the three assurance prerequisites. Keep §52.3's GATE-TRF-01 as the canonical ID. **P3b §19.8** owns the independent CosShadow proofs and can point renderer consumers to §28.10.
- **P3b §19.9, P4 and P6.** R3-agy1-16 also routes to these Parts. §7.6 remains the crosswalk, and §19.9 already points to it. P4 and P6 retain their own refusal usages.
- **P1/P5, L3-05.** Their R3-cod1-09 and R3-cod1-10 work names the committing effects and filing act. P1's dispositions already carry the effect-family requests. §26.12 and §28.9 are the domain references for a later registry sync.

## Lines before → after

1,572 → 1,586 (+14, 0.89%). `plan_lint.py` exited 0 with zero errors. The single-Part run reported cross-Part reference and numeric-label warnings.
