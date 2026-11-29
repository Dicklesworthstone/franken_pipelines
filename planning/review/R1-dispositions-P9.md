# Round 1 dispositions: P9 (Appendices)

Integrator: round-1 P8/P9 integrator. Bundle: `planning/review/R1_bundle_P9.md` (13 items). Lead decisions applied as
binding (`R1_LEAD_DECISIONS.md`). Appendix H is not touched; the lead fills it. The statistics items (agy1-stats) are
not in this bundle.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc1-02 | agree (lead) | A.6 Rider row (L227): cites `frankensim/LICENSE:12–62`, byte-identical in asupersync, frankensqlite and the other siblings, with the Parts citing the operative L18–44. The other hunks are P7's and P8's | Lead decision: cite the whole block L12–62. I.1 C023 is left as audited, as the item says |
| R1-cc1-05 | agree | B.7: new "Convergence label" paragraph after the stopping-rule paragraph (L427–431); the live-thread row "Gym statistics" now records GATE-GYM-STATREV-01 first, owner "plan and an out-of-family reviewer, before M2" | Checked against `planning/PLAN_SPINE.md` L271–281 (frozen at the round cap, two trivial rounds required, 13 of 16 highs from prior fixes, 17 of 36 critical/high in D-21 and D-24, review before M2). B.7's own round table also sums to 16 highs in rounds 4–8 and 36 critical or high |
| R1-cc1-18 | agree | Appendix F preamble (L959–961): P0 now means "without the ask a named gate runs on its local fallback; the gate still closes"; UA-FSIM-02's priority cell notes the spike BD-170 is in no acceptance closure | The old preamble said P0 "blocks a milestone gate" and also that no milestone waits on a sibling. That contradicts D-12 |
| R1-cc1-21 | agree | No change | It is a check-only item; it confirms Appendices C, D, E.12–E.14 and K |
| R1-cc2-02 | agree (lead) | Preface (L3–7): binding sources point to §0.8; an appendix that replaces superseded Part text names it. §0.8 uses the P3a `plan-lint: allow XREF-BROKEN` convention until P0's heading is in the file set | Lead decision. It removes a second, divergent precedence statement |
| R1-cc2-03 | agree (lead) | K.6 Budget paragraph (L1648–1651): it now uses §30.5's budget (41,472 calls per LLM arm [computed], expected unranked). It keeps the sizing [HYP] and α₁ [DESIGN] and drops the stale "replaces P4 §37.5" sentence | Lead decision; canonical substance not edited. 41,472 = 2 × 12 × 24 × 72 checked. "The budget below" in K.6 still resolves |
| R1-cc2-04 | agree (lead) | D.7 CaptureAttribution sentence (L681–682) now points to the spend line's `RecoveryLink` (`rcl_`, §19.7.3) with its lag PV and prudence interval. The §19.7.3, §26.3 and §52.3 hunks are P3b's, P3d's and P7's | Lead decision ("as written") |
| R1-cc2-09 | agree (lead) | No P9 hunk. Its appendix side (the preface and K.6's "replaces P4 §37.5") is applied through cc2-02 and cc2-03 above | Lead decision |
| R1-cc2-14 | disagree (lead) | Not applied; Appendices B, G and I stay | The lead rejected it. The owner asked for a self-contained plan, and these registers record that work |
| R1-cc2-15 | agree (lead) | No P9 hunk. The A.4 "Hard-false flag" match is coincidental: the `-` text is §1.9's list. A.4 is the glossary definition and already cites §6.5 | Lead decision. The canonical flag list stays §6.5 |
| R1-cc2-18 | deferred (lead) | Not applied | The lead deferred it to round 2: the statistics amendments cite E.12 and E.13. For round 2, the reviewer's fallback is to state q_w's sign convention in E.1 |
| R1-cod1-01 | somewhat (lead) | No P9 hunk (the matches were table separators). F.1's frankensim rows are unchanged | Lead decision: keep the lift rows. P5 applies the closure inspection, and P7 adds the conditional alternative to OPEN-001 |
| R1-cod2-07 | agree | No P9 hunk (separator matches only). K.1's OBA sentence already books the residue to the OBA account | Consistent with the item; P3a and P3b apply it |

**Counts.** 10 agree (6 of them lead), 1 somewhat (lead), 1 disagree (lead), 1 LEAD (cc2-18, deferred by the lead).

## Registry requests

- **GATE-GYM-STATREV-01** (cc1-05): B.7 cites it. P7 adds the §52.3 row, and P8 BD-202 records the gate.
- **`rcl_` RecoveryLink** (cc2-04): a new object key prefix (§44.4). D.7 cites it. P3b defines it in §19.7.3, and P7
  adds GATE-TRF-05.

## Cross-Part notes

- **P0:** §0.8 (cc2-02). The preface points to it.
- **P4:** §30.5 is the canonical budget that K.6 now points to (cc2-03). The stale K.6 claim to replace P4 §37.5's
  campaign is removed. The statistics track still amends E.12, E.13 and K.6.
- **P3b, P3d and P7:** RecoveryLink is defined in §19.7.3 and the §26.3 `igp_` row, and gated by GATE-TRF-05 at M4
  (cc2-04). D.7 now depends on §19.7.3 existing.
- **P7 and P8:** B.7 depends on GATE-GYM-STATREV-01 (the P7 row and the P8 BD-202 rewrite). The A.6 L12–62 citation
  matches RISK-01, OPEN-001 and BD-001 (cc1-02).
- **P5:** Appendix F's new P0 definition matches D-28's GATE-FSIM-LEAF-01 spike sitting outside every acceptance
  closure (P8 §57.6). The F.1 licence-rider row still says "P0 (owner)". It is an owner question, not a gate fallback.
  I left it because the lead's L12–62 list does not name F.1.

## Lines before → after

P9: 1679 → 1679 (0). Lint: 0 errors (warnings 961 → 958).
