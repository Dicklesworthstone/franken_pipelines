# Round 5 dispositions: Part 0 (document control), group G01

Integrator: Claude family (cross-family to the GPT-family reviewer; L5-09). No departure from the review's substance.
One renaming was forced by the linter's banned-word list: "robust decision certificates" (X-03) appears as
"decision-sufficiency certificates" in the Part I thesis entry. The precedence list in §0.8 was not edited; the lead
adds `planning/PLAN_SPINE_D_R5_EXT.md` and its SHA there.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| A-09 (primary) | agree | New **§0.9 "The executable specification bundle (A-09)"** (lines 332–378). It covers the diagnosis (a hash authenticates but does not deliver), the five-part release bundle (resolved text plus immutable originals, commit identities and snapshots, golden inputs, oracles, scripts and environment manifests, a generated requirement → object → consumer → bead → check map, and "historical report only"), typed semantic objects, and [TARGET] acceptance (offline resolution; the seeded regressions of the 2003 basis-rate ban, the s(ṁ)/Re < 2,000 rows and the unconditional fnx gate; reproduction-or-historical status), with placement. §0.7 rule 7 now extends "one registry per id" to **one owning statement per rule** (277–282). §0.8 gains a closing sentence pointing to §0.9, outside the numbered list (328–330). §0.6 gains provenance step 7 for the external review (230) and a second cross-family independence bullet (237–240). | Confirmed by this round's own evidence: Appendix E reinstated the s(ṁ) regularization §13.5 rejects, put the laminar bound at 2,000 against §13.6's 2,300, and dropped /Δt from the line balance. The 2003 rule survived its 2006 withdrawal (fetched: 71 FR 4362 ¶7). Valid ids caught none of it. A content hash is not a delivery mechanism. No binding clause conflicts, so there is no fragment; the S4 outline row is a registry request. |
| X-01 (secondary) | agree | §0.9 item 2 names X-01's compiler as the generator of the requirement map, validators and rendered tables, with the owner at §42.6 (Part V). It keeps the review's caveat that independent oracles are still needed, and §0.9 item 3's seeded regressions are a subset of P5's GATE-SPEC-01 list. | P5 (G08) had already written §42.6 citing §0.9; the two now agree on owner, seeded errors and M3 first slice. |

Consequential P0 edit for C-21 (secondary item, routed to P9 and owned by P3b). §0.7 rule 6 (lines 266–271) now says
that an edition date is not enough: policy statements, rehearing orders, case orders, filed tariffs or agreements and
court outcomes can change an operative proposition without a CFR change. Each legal rule is therefore cited with its
authority type and lineage as a `LegalProposition`. The disposition row is in `R5-dispositions-P9.md`.

## Registry requests

- **Lead, outside `planning/draft/P*.md`:** add to `planning/PLAN_SPINE.md` S4 under PART 0:
  "0.9 The executable specification bundle (review round 5, A-09)". Until then a single-file lint of another Part
  that cites "§0.9" reports XREF-BROKEN, so P1 and P9 name it in words ("Part 0's specification bundle (A-09)"). The
  sync pass can convert those to "§0.9" once S4 has the row.
- **P7 §52.3 (requested):** `GATE-SPEC-02`, a check of offline bundle resolution and reproduction (§0.9 item 3, first
  and third bullets). It is distinct from P5's GATE-SPEC-01, which tests the compiler on seeded semantic regressions.
  Its milestone is the P7+P8 integrator's call: the review asks for it "before the next implementation baseline". It
  must not become a new M0–M2 acceptance condition without a lead ruling.
- No new code, verb, KA or record prefix.

## Cross-Part notes

- **A-09, for P7 (gates).** Register GATE-SPEC-02 as above. Extend §52.5's C-32 lint rule so that a hand-maintained
  copy of an owning equation, legal proposition or gate predicate is a defect, not only a hand edit inside a
  generated marker. Seed the three regressions named in §0.9 item 3.
- **A-09, for P8 (beads).** One bead for the bundle format, the offline-resolution check and the "historical report
  only" status, ordered before the first implementation baseline is frozen. One bead to generate Appendix G.1's
  requirement map from the registries, depending on X-01's first slice (GATE-SPEC-01, M3). Use free numbers from
  BD-238 onwards.
- **X-01, for P7 and P8.** GATE-SPEC-01 and KILL-SPEC already exist in P5 §42.6 and need §52.3 rows and an X-01 epic.
  §0.9 adds nothing to them.
- **Lead.** §0.8 must gain `planning/PLAN_SPINE_D_R5_EXT.md` with its SHA-256 (not edited here, as instructed). The new
  §0.6 row says "binding amendments assembled by the lead and listed in §0.8".
- **Appendix H corrections.** None needed: Appendix H restates none of the corrected rules (grep for 2003/basis,
  s(ṁ), 2,000, the PIT interval, "SE of 0.1", Q_min, V_std, sin(πτ/2), u*, linefill and reservation-fee wording found
  nothing). The H.10 round-5 entry is the lead's to write.

## Amendment fragments written

None for Part 0. A-09 conflicts with no binding clause. Its one binding-file need, the S4 outline row, is listed under
Registry requests. G01's fragment AM-R5:X-08 is in `planning/review/R5-amend-P1.md`.

## Lines before → after

`planning/draft/P0_document_control.md`: 316 → 378 (+62). Lint: 0 errors (warnings only, of kinds
XREF-NOT-IN-SET, NUM-UNLABELLED and one pre-existing FPIPE).
