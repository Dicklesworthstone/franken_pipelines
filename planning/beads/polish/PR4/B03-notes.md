# PR4 B03 bead polish (cross-model round, Claude)

Batch B03 has 30 beads: BD-058 to BD-082, BD-288 (PR1) and BD-408 to BD-411 (PR2). PR3 created none. The last pass was
by Codex. Every `br` call used `--lock-timeout 60000`, and long text went through a Python subprocess argument list.
Each edit was an exact, single-occurrence replacement on the live description, checked first against a pre-change
snapshot. Each saved body in `PR4/B03/` equals the live tracker description. 21 of the 30 beads changed. BD-060,
BD-067 to BD-071, BD-074, BD-082 and BD-411 were reviewed and left as they are. No title, status, priority or label
changed, no edge was removed, and no bead got shorter.

## 1. Beads changed

### R8 action (BDF8-09)

- **BD-061.** The `NoticeBasis` field that held −0.0055 under the name `offset` is now `signed_adjustment`, the
  signed index adjustment `a`. Following §19.8.5 and App. E.11, `offset = −a` is derived from it and never stored with
  a sign of its own (RM26-6: `a = −0.0055`, `offset = 0.0055`). Updated:
  - the field list (`adjustment` keeps the original token `PPI-FG − 0.55%`);
  - the Coupon fact description;
  - the July 2026 table row;
  - acceptance 4.

  New tests: `signed_adjustment_sign` and `offset_sign_stored_as_adjustment`. The e2e `notice_basis_emit` step now
  logs the token, `a` and the derived offset. BD-099 is named downstream.
- **BD-078.** The prose now reads that `adjustment_y` is BD-061's `NoticeBasis.signed_adjustment` a. The PR1 binding
  list, the provenance list and `signed_notice_adjustment` were aligned to match. The formula `offset = −adjustment_y`,
  the double-negation test (1.025290) and `fault_wrong_offset` are unchanged. BD-094 is named downstream.

### Fresh correctness fixes

- **BD-066.** This restores the plan's governing quote rule. §22.10 and §39.8 say `xtask check-quotes` verifies each
  span "verbatim after whitespace normalisation", and a span it cannot find goes to hand review and never passes.
  - **What was wrong.** PR2 and PR3 had made the normalised match a diagnostic with no acceptance authority. Under that
    rule GATE-REG-01 would fail every plan quote whose line breaks differ from the XML.
  - **The normalisation.** It is `ws-collapse-v1` [DESIGN, PR4]. Runs of white space collapse to one space and the ends
    are trimmed. Nothing else changes, so a one-word or one-character drift still fails.
  - **What else stays.** The raw-exact result is logged separately as a diagnostic, and KA-DATA-01 stays byte for byte.
  - **Updated text.** Acceptance 1 (the log fields now include the governing verdict and the raw-exact diagnostic), the
    `whitespace_only` and `canonicalization_cannot_mask_drift` tests, and the notes.
  - **New test.** `normalisation_scope`.
  - **Dependencies.** BD-410 moved from the downstream list to the upstream list, because it is a direct prerequisite.
    BD-063's line no longer claims "PHMSA staging", which moved to BD-408.
- **BD-079.** §57.3's row says the bead "reconstructs 141.84¢"; acceptance 2 only said "preserve". Epping's 141.84¢
  cannot come from the July 2026 multiplier, since 139.06¢ × 1.014290 = 141.05¢.
  - **Design.** `I_y` is the applicable version's published six-decimal multiplier (§19.6), never BD-078's unrounded
    1.01429045…. It is selected by the movement's effective date, not by the cohort's July 2026 label. [HYP] For
    IS25-634 that is the index year beginning 1 July 2025.
  - **Acceptance 2.** It now requires the reconstruction.
  - **New tests.** `epping_index_year_selection` and `published_multiplier_not_unrounded`. The e2e `load_multiplier`
    step states the selection.
  - **Dependencies.** BD-409 and BD-410 moved from the downstream list to the upstream list. BD-087 and BD-471 are
    named downstream.
- **BD-076.** "Linear interpolation" did not fix the quantile type. The PR1 test `quantile_linear_interpolation` passes
  for both Hyndman–Fan type 6 and type 7, yet on distinct values type 7 keeps the frozen 156/196 and 155/195, while type
  6 keeps 158 and 157.
  - **Design** [DESIGN, PR4]. `Q_p` is type 7 (`PERCENTILE.INC`). The sealed workbook's own percentile formula is read
    from BD-060's cells, logged, and binds if it differs.
  - **New test.** `quantile_type7_counts`.
  - No statistic changed (L6-02).
- **BD-081.** Acceptance 3 said "Supply Ratebase banned/allowed pairs to GATE-WORD-01". That could be read as the
  screen authoring the oracle it is scored on. It now reads:
  - Ratebase supplies its `wording.toml` mappings through BD-019 and proposes pairs to BD-264's corpus.
  - BD-264 reviews those pairs independently of the lint before freezing, and the score is taken on that frozen
    300-pair corpus (zero false negatives, ≤2% false positives).

  The e2e `word_corpus` step loads that corpus by digest. BD-409 moved to the upstream list, and BD-092 is named
  downstream.
- **BD-065.** The new text covers:
  - the `NoticeBasis` field name, now `signed_adjustment`;
  - [FACT V-P, §46.8] BLS revises monthly values for up to four months, so the release vintage decides availability;
  - the `download.bls.gov` flat files, which returned 403 to the generic client, so the scripted flat-file route
    records 342 and is never retried under another client identity;
  - API v1, which is the scripted route; its daily limits are UNV, so requests are budgeted and a limit response is
    handled as §47.4 backoff that leaves the set `incomplete` [DESIGN, PR4].

  - **New acceptance 5.** The BLS reader's fuzz entry point for BD-103. §52.3's GATE-SEC-01 names BLS in the M0 census,
    and BD-103 already depends on this bead but the bead never produced the target.
  - **New tests.** `revision_window_vintage`, `flat_file_403_refused`, `api_limit_backoff` and a fuzz smoke. The e2e
    gains `fault_flat_file_403`.
  - **Downstream.** BD-103 and BD-099 are named.

### Fuzz-target registration (GATE-SEC-01, §52.3: "BD-011 inventories every deployed parser")

Only BD-058 named a fuzz entry point, and only for the CER CSV. BD-103 says that a parser crate in the profile with no
registry row makes the check incomplete.
- **BD-058.** Acceptance 3 adds the EIA WNGSR CSV and `eia.bulk` manifest readers; the raw-archived ZIP contents have no
  M0 parser. A fuzz-smoke test was added. The downstream list was completed with BD-411, BD-300, BD-324, BD-138 and
  BD-478.
- **BD-063.**
  - **New acceptance 6.** Fuzz entry points for the eTariff XML/RTF reader and the eCFR versioner XML reader, with a
    fuzz-smoke test.
  - **Filer identifier** [DESIGN, PR4]. The eTariff filer company identifier is kept as a raw token, so BD-326 can
    cross-check `ebb.ioc` scope. Canonical CIDs stay with eCollection and PUDL (§47.9 `ferc.data_api`). Test:
    `filer_cid_token_kept`.
  - **Downstream.** Eight consumers were missing and are now named: BD-410, BD-099, BD-336, BD-316, BD-314, BD-313,
    BD-326 and BD-471.
- **BD-288.** New acceptance 6: fuzz entry points for the OPID-list XLSX, NPMS county-mileage XLSX and NGQS EIA-176
  readers, with a fuzz-smoke test. BD-042, a direct edge, moved from "Related, not edges" into the upstream list. BD-073
  is named downstream.
- **BD-408.** New acceptance 5: register the M1 PHMSA readers (annual report, incident, flagged file, enforcement TXT)
  as fuzz targets, with a fuzz test. No M0 smoke depends on them. BD-353 is named among the consumers.

### Dependency-list corrections

PR2 had appended bullets for new upstream beads under "Direct downstream".
- **BD-059.** BD-411 moved to the upstream list. BD-084, which reuses the BoundaryCoverage numerator, denominator and
  matching rule, is named downstream.
- **BD-073.** BD-288 moved to the upstream list, and BD-106 is named downstream. Each decile now also logs a Wilson 95%
  interval, report-only [DESIGN, PR4]; 8 of 10 gives 0.490–0.943. With about 10 links per bin, a reader can then see
  when a ±0.05 breach is within sampling noise. The binding ≥100 / ≥0.98 / ±0.05 rules are unchanged. Test:
  `bin_wilson_report_only`.
- **BD-080.** BD-072 moved to the upstream list. A direct producer edge to BD-014 was added; BD-014's `fpline-units`
  supplies the exact barrel the conversion reads. BD-087 and BD-104 are named downstream.
- **BD-410.** Acceptance 3 implied that BD-098 consumes this bead's freeze. BD-098 actually reads BD-063's records
  directly (§57.3 BD-063 row), so the line now says so.
- **Downstream-only completions.** These beads named fewer consumers than the graph has:
  - BD-062: BD-409 and BD-099;
  - BD-064: BD-315 and BD-099;
  - BD-072: BD-080, BD-336, BD-315 and BD-353;
  - BD-075 and BD-077: BD-106;
  - BD-409: BD-081.

## 2. Beads created

None. `B03-created.jsonl` is empty.

## 3. Edges added

- BD-080 (`fpl-bd-080-jgf`) → BD-014 (`fpl-bd-014-gxf`). This is a direct producer edge under the graph convention
  (RC-06). The barrel constant comes from `fpline-units`. The dependency was already reachable through BD-058, so the
  edge adds no new ordering.

## 4. Proposals for the lead (edges outside B03)

1. **Add BD-103 → BD-288 and name BD-288 in BD-103's parser list.** BD-288's three M0 readers link into the M0 profile,
   and BD-103 treats a linked parser with no registry row as an incomplete check. BD-103 does not reach BD-288.
2. **Add BD-099 → BD-288.** GATE-DATA-02 covers "every fact in a release vs its raw bytes" (§52.3, §47.10). BD-288's
   OPID, NPMS and EIA-176 rows are M0 facts with `ProvenanceRecord`s, but BD-099 reaches neither BD-288 nor BD-072, and
   its input list names neither. Consider BD-099 → BD-072 too, for the link facts.
3. **Reword BD-326.** It says it "uses BD-063's CID / company-id registry". BD-063 has no CID registry: §47.9 takes
   CIDs from eCollection and PUDL. BD-063 now keeps the eTariff filer-identifier token [DESIGN, PR4]. BD-326's text
   should cross-check against that token and take canonical CIDs from eCollection and PUDL.
4. **Name an owner for GATE-SEC-01 at M1.** BD-103 is the M0 closure. BD-408's M1 PHMSA targets (and any later
   parser) need the owner that reruns GATE-SEC-01 on M1 candidates. Confirm it, or record that BD-103's registry check
   carries forward.
5. `bv --robot-suggest` raised no suggestion that touches a B03 bead.

## 5. `[DESIGN, proposed at polish PR4]` items

- BD-066: the `ws-collapse-v1` normalisation. It works on XML text content, with entities decoded and markup removed.
  Each run of Unicode White_Space characters (including no-break space) becomes one U+0020, and the ends are trimmed.
  Nothing else is normalised.
- BD-076: the band quantile is Hyndman–Fan type 7 (`PERCENTILE.INC`), bound to the sealed workbook formula.
- BD-073: a report-only Wilson 95% interval for each calibration bin.
- BD-063: the eTariff filer company identifier, kept as a raw token for BD-326's scope cross-check.
- BD-065: a small multi-year request budget under the unverified BLS v1 limit. A throttle is handled as §47.4 backoff,
  and the set stays `incomplete` rather than missing a month.

## 6. Plan defects

1. **§52.3 GATE-REG-01 row.** It says "every quoted span verbatim at its edition" and omits the "after whitespace
   normalisation" that §22.10 and §39.8 specify for the same check. The plan also never defines the normalisation.
   Read literally, the row conflicts with the mechanism sections, and the conflict misled two polish rounds. The row
   should carry §22.10's wording.
2. **§52.3 KA-RB-02 row, §19.8.6 table and §57.3 BD-079 row.**
   - The rows group Epping with "SFPP's ten pairs (×1.014290)", and §57.3 says BD-079 "reconstructs 141.84¢".
   - The plan never names the index year or multiplier version that yields 141.84¢ from 139.06¢. ×1.014290 gives
     141.05¢; a multiplier in [1.019955, 1.020027) is needed.
   - The plan should name Epping's effective date and the notice version.
3. **§19.8.5/§57.3 BD-076 row.** The "inclusive 10th–90th band" is not tied to a quantile definition. On distinct values,
   type 7 reproduces the frozen 156/155 retained counts and type 6 gives 158/157. The plan should name type 7, or the
   workbook's function.
4. **§52.3 GATE-NET-XWALK-01.** "Calibration within ±0.05 per decile" on ≥100 links leaves about 10 links per decile.
   - The sampling standard error at p = 0.8, n = 10 is about 0.13, so a well-calibrated matcher can fail by chance.
   - Empty or thin bins have no rule.
   - Statistics are frozen (L6-02), so the beads keep the rule and expose support and a report-only interval. The plan
     should state a minimum bin support or a pooled rule.
5. **§52.3 GATE-SEC-01 row.** The row lists "RSS, eCFR, BLS and EIA alongside XBRL, VFP DBF, eTariff and CER". It omits
   the M0 identity-pin XLSX readers (PHMSA OPID list, NPMS county mileage, NGQS EIA-176), even though "BD-011
   inventories every deployed parser".
6. **Already known.** The historical §57.3 BD-063 row still names PHMSA annual reports. This was ruled under BDF-045
   (BD-408 owns them at M1); no action.

## 7. Verification and verdict

- **Checker.** `beads_check.py` on the 30 batch beads reports 30/30 clean before and after, with no failures.
- **Graph.** 357 beads, 1,433 edges, zero nodes in cycles, one root (BD-001).
- **Dependency sections.** Every direct edge is now named in its bead's upstream list, and every graph dependent is
  named somewhere in its producer's body.
- **Bodies.** All 21 saved bodies equal the live descriptions. Titles, status, priority and labels are unchanged.
- **Size of change.** The median word-level change over the 30 beads is 2.8%. The largest changes are BD-066 (30.5%),
  BD-065 (26.0%), BD-061 (17.9%), BD-063 (15.9%) and BD-079 (15.1%).

**Verdict: material.** The R8 carry is BD-061 and BD-078. The rest are fresh findings that the PR2 and PR3 passes
shared as blind spots:
- a governing quote rule inverted against §22.10;
- Epping's ceiling arithmetic, which could not pass with the multiplier the bead implied;
- an unpinned quantile type that the existing test could not catch;
- GATE-SEC-01 fuzz targets missing from four parser beads;
- an ambiguous oracle-independence clause;
- PR2's upstream bullets filed under "downstream" in seven beads.

Eight of the 21 changed beads changed only their dependency lists or one sentence: BD-059, BD-062, BD-064, BD-072,
BD-075, BD-077, BD-409 and BD-410.
