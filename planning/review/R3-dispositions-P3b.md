# Round 3 dispositions for P3b

Line numbers refer to the integrated Part. Seven agree and two somewhat. Rows marked **same-family** were written by Codex and checked against the owning sections and binding decisions under L3-04.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R3-agy1-01 | agree | §17.3.2, ll. 691–706 and 723–733. §17.4, ll. 850–851, points to the floors and curtailment rule. §17.8, l. 947, adds the PF/SIP/IT case with the result integrated alongside R3-cod3-15. | Freezing the surviving IT floor after PF can starve SIP. Keeping EPSQ through all firm classes preserves D-36 and §16.3.3. With cap 100, PF 20 and accrued IT 25, SIP has 55 available, leaving 5 unserved. |
| R3-agy1-07 | agree | §18.3.1, ll. 1041–1053, defines the iterative allocation for a capped equal-share recipe. §18.8, l. 1220, adds the synthetic 2/8 award fixture. | A one-pass 2/5 award spills 3 despite eligible demand. The example is synthetic. The filed vintage governs the real sequence, as illustrated by North Dakota's 2026 minimum tender, lottery and distinct residual sequence. [FERC No. 2.13.0, Item 70(b)](https://www.enbridge.com/~/media/Enb/Documents/Tariffs/2026/NDPL-FERC-2130.pdf?hash=AD46AEDBD9494C6F21448196AB68F9FF&rev=38dde10ba1a94e66887d0577c7b37d63) |
| R3-agy1-11 | agree | §17.3.2, ll. 699–701, points to the remaining-day bound. §17.3.3, ll. 747–758, uses the tariff's common proration basis. §17.8, l. 943, pins a full actual-hours day to exactly MDQ on both clock changes. | A 24-hour divisor on a tariff using actual hours fails both boundaries. §9.3 and OPEN-CORE-7 already delegate the convention to the tariff. |
| R3-agy1-12 | somewhat | §19.3, ll. 1326–1327, now points to the registered `extsub` kind. The ensemble hunk in §15.6, l. 160, and the one in §19.10, l. 2045, are LEAD-STATS. | §25.6 already lists `extsub`. L3-01 reserves the Shadow panel restatements for the statistics lane. |
| R3-agy1-13 | agree | §18.8, l. 1217, merges the duplicate KA/GATE row at M2. §19.8.6, l. 1795, distinguishes the M0 Appendix replay from the M1 independent rebuild required for a staff-comparable claim. | §52.3 already owns the liquids alias and qualification rule. D-11, D-12 and BD-086/119 distinguish gas ROE reporting from qualification. |
| R3-agy1-14 | somewhat | §19.6, ll. 1483–1486 and 1499–1501, anchors the calculation to the notice and BLS series. §19.8.5, ll. 1729–1732, preserves the six-decimal result and B5's miss. §19.8.11, ll. 1962–1963, points to the same source rule. | The July 2026 notice identifies `WPUFD49207`, 257.7 and 262.8. The BLS catalogue marks the series unadjusted. The proposal's explanation of the B5 miss and its claims about all notices or annual series coverage go beyond the checked evidence. [FERC notice](https://www.govinfo.gov/content/pkg/FR-2026-05-19/pdf/2026-09998.pdf) · [BLS series catalogue](https://download.bls.gov/pub/time.series/wp/wp.series) |
| R3-agy1-16 | agree | §19.9, ll. 1991–2007, removes the duplicate legacy map and legacy column. The operative refusal reasons and owner references remain in place. | §7.6 already gives all ten mappings from historical B3 codes to canonical codes. |
| R3-cod2-13 **(same-family)** | agree | §19.3, ll. 1327–1329, binds repeated invocation of one WF-10 bill to its owning workflow reference, effect key and eligible evidence. | §5.3 makes WF-01 consume WF-10's monthly close. §6.4 and §44.4 make `workflow_ref` part of the keyed body. Using a single owning occurrence keeps retry safe and preserves FPLINE-REF-560 for a mismatched body. |
| R3-cod3-15 **(same-family)** | agree | §17.8, l. 947, specifies the same divisible confirmation of 31 in both protected-class fixtures. | With capacity 100 and an incumbent floor of 70, the new confirmation clears 30 and 1 is unserved. This outcome differs from the separate infeasible-floor case. |

## Registry requests

None. The workflow handoff uses existing WF-01, WF-10, `bill`, `bil_` and FPLINE-REF-560. `extsub` already appears in §25.6.

## Cross-Part notes

- **P7 §52.3 and P8 BD-160.** Fold R3-agy1-01 and R3-cod3-15 into the single KA-SCHED-06 fixture. In the protected cases, preserve 70 and clear 30 of 31. In the ID1 case, clear PF 20, SIP 55 and IT 25. Keep the M1 feasibility fixture and the M2 full automaton distinct. Mirror R3-agy1-11's full-day DST assertion in KA-SCHED-02. P2 §9.3's single-schedule formula applies only to an unchanged schedule and should point to §17.3.3 for revised schedules. P9 E.10 and K.1 now follow that section.
- **P7 §52.3 KA-LIQ-04 and P8's producer.** Add the synthetic equal-share case from R3-agy1-07 independently of the historical North Dakota parameters. The M2 KA-LIQ-01/GATE-LIQ-01 alias and the BD-200 test already match the merged P3b row.
- **P7 §52.3 KA-RB-GAS.** Record the separately reported M0 Appendix replay and M1 independent rebuild before any staff-comparable gas claim. P8 BD-086 and BD-119 already distinguish those stages. Other item R3-agy1-13 owners are P3a (PIR and leaves) and P3c/P9 (Paris law).
- **P1 §5.3, P2 §6.4, P5 §§44.3–44.4, P7 GATE-WF-01 and P8 BD-201.** Mirror R3-cod2-13's canonical child occurrence. Exercise WF-10's monthly close independently and through WF-01 in both arrival orders, including a parent outside the child's lane. Require one bill and one child completion, with the inaccessible child evidence shown only as an opaque dependency.
- **P3d §26.4, P4 and P6.** For R3-agy1-16, point to §7.6 for the historical B3 mapping wherever a routed line restates it. P3d §25.6 is the `extsub` owner. The P3a and P3b ensemble passages from R3-agy1-12 go to the statistics lane.
- **P9 E.11.** The oil-index compendium follows the notice-specific inputs in §§19.6 and 19.8.5.

## Lines before → after

2,206 → 2,208 (+2, 0.09%). `plan_lint.py` exited 0 with zero errors.
