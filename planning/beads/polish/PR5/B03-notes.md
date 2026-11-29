# PR5 B03 notes

Batch B03: 30 beads, BD-058 to BD-082 plus BD-288 and BD-408 to BD-411. Inputs were R9-bead-actions `## B03`, L9-01 to L9-06, PR4 B03-notes and LEAD.md, `beads_check.py`, and my own review. The checker was clean before this pass (358/358). It is clean after it: 30/30 checked, 0 failures, 0 nodes in cycles. Every edit was a single-occurrence replacement made on a fresh live read. Body records are in `PR5/B03/<plan-id>.md`.

## 1. Beads changed (13)

- **BD-066** (`fpl-bd-066-x6l`). R9 B03 row, group A (BDF9-13; L9-01). `ws-collapse-v1` now cites P3c §22.10's [DESIGN] definition in place of the `[DESIGN, proposed at polish PR4]` label, and AC1 also cites §52.3 GATE-REG-01. P5 §39.8 and §52.3 name the definition. The normalised governing match and the raw-exact diagnostic (BDF9-12) are unchanged.
- **BD-073** (`fpl-bd-073-7rk`). R9 B03 row, group F (BDF9-16; L9-01, L9-02).
  - Cites OPEN-GYM-STAT-7 (P7 §54.3) and its record-only default. Each decile reports its support and the report-only Wilson 95% interval, which has no acceptance authority. An empty decile is reported as unsupported and claims nothing.
  - Replaces "disposition by the gate owner" with the OPEN's owners and GATE-GYM-STATREV-01.
  - Adds the OPEN to the OPENs, AC2 and a new test, `empty_decile_unsupported`.
  - The ≥ 100-link floor, ≥ 0.98 precision and ±0.05 rule are unchanged.
- **BD-079** (`fpl-bd-079-stz`). BDF9-14 Part B. PR4 Part B left this undone: PR4/LEAD has no BD-079 body.
  - Epping's effective year and applicable notice version now come from BD-062's pinned tariff fields, never from the cohort label.
  - Added the known-answer window: the six-decimal I_y values for which round(139.06 × I_y) = 141.84 run from 1.019956 to 1.020027 inclusive (72 values; 141.84/139.06 = 1.019991; no tie is possible).
  - If no pinned version reproduces 141.84¢, the leg is reported as a KA-RB-02 failure with its residual. No multiplier is fitted.
  - AC2 and the E2E `load_multiplier` step are updated, with two new unit tests.
- **BD-062** (`fpl-bd-062-9v1`). BDF9-14 Part B.
  - The Epping fixture records three fields by hand-registered locators in the pinned tariff 2.16.0 and IS25-634 bytes: the effective year, the index year that contains 1 August, and the applicable notice version (FR citation or accession as the filing cites it, or `not_stated`).
  - The fixture computes no multiplier; BD-079 checks the version against BD-061.
  - AC2, the E2E `field_extract` step and the new test `epping_effective_year_recorded` are updated to match.
- **BD-072** (`fpl-bd-072-ytt`).
  - Added the GATE-DATA-02 interface. §52.3 reads "Every fact in a release vs its raw bytes | 100% traced; re-parse bit-identical", and links persist in CELL-FIL as identity rows (§39.2). Each `evidence_refs` entry now traces to a hashed `RawObject` (INV-DATA-01; a broken chain refuses 246), and same-cut replay re-derives the link bit for bit.
  - New AC5, a `link_trace_and_rederive` unit test and one [DESIGN, PR5] item (§5).
  - AC3 now follows OPEN-GYM-STAT-7.
  - Restated the BD-058 upstream bullet (CER company and key-point names, not EIA storage) and the BD-077 downstream bullet (CID resolution with 248 and 210 leaving a filer `incomplete`). Both used to describe the other bead's own role.
- **BD-059** (`fpl-bd-059-mve`).
  - GTN's break-even now quotes the plan's "≥ 38.57" (§50.3) as the annual-share figure: 37.80 × 80/78.38 = 38.58 (2.07% above 37.80). It is kept distinct from the minimum-quarter `h*`, which is at least as large on the same receipts scope. The bead used to say "about 38.57", next to an `h*` defined on the minimum quarter.
  - Added §52.3 GATE-DATA-08's fail-branch rule: the slot follows the reproduced result (qualified, provisional, refused or the GATE-SYS-01 fallback), and "The slot is never frozen indefinitely".
  - Two unit tests added.
- **BD-081** (`fpl-bd-081-k9r`). Applied BDF9-03's rule (§6.5 item 6, §19.8.8). Flag content refuses 307, and any other banned phrase, the INV-RB-02 phrases included, refuses 618 `BannedWording` in every context class. The negative test for "over-earning" or "unjust" now names 618. The R9 register did not list this bead, but it named no code for the non-flag hit.
- **BD-408** (`fpl-bd-408-z5hw`). GATE-SEC-01 at M1.
  - §52.3 names BD-103 as the smoke runner "For each M0 candidate" only.
  - AC5 now states that BD-103's registry rule (a linked parser without a row is an incomplete check) carries forward to the four PHMSA targets. There is no edge, because D-12 and §55.10 keep M1 PHMSA unreachable from M0.
  - Until an M1 runner is named, the bead's own 10⁶-input smoke is evidence, never a GATE-SEC-01 pass. The fuzz test states the 10⁶ size.
- **BD-411** (`fpl-bd-411-spqw`).
  - §52.3 KA-DATA-02 says "× 37.80 for Kingsgate and Monchy". The bead said "37.80 at Foothills", and now names both points.
  - Added the dated Monchy 2020 rows by source vintage and the D-14 caveat ("does not supply the independent heat-basis evidence").
  - Added the exact unit-test answers: 2 × 37.500 = 75.000 GJ/d and 2 × 37.80 = 75.60 GJ/d.
- **BD-058** (`fpl-bd-058-ykt`). Named BD-684 (`fpl-bd-684-2sak`), an existing downstream edge that had no bullet. Restated the BD-072 bullet, which had copied BD-072's own role text, as BD-072's use of the CER company and key-point names (§48.2: no numeric ids).
- **BD-069** (`fpl-bd-069-zjv`). The BD-068 upstream bullet said BD-068 "supplies GTN probe and checkpointed backfill results". BD-068's design says the BD-069 → BD-068 edge stands for the shared `ebb.archive` collector's readiness and GTN's initial scope and tests, so the bullet now says that.
- **BD-065** (`fpl-bd-065-8of`). The PR1 plan-defect paragraph was stale: §57.3's BD-065 row and §52.5 C-02 now say that the notice and B5 both use unadjusted `WPUFD49207`, and that the miss has no established series-mismatch explanation. The paragraph now records the correction. Behaviour is unchanged.
- **BD-288** (`fpl-bd-288-5ao4`). Notes only. The PR4 note "BD-103 has no edge to this bead yet" is superseded: PR4 lead integration added BD-103 → BD-288 and BD-099 → BD-288. The body is unchanged, so no body record was written.

**Reviewed, no change (17).** BD-060, 061, 063, 064, 067, 068, 070, 071, 074, 075, 076, 077, 078, 080, 082, 409 and 410.

I rechecked these known answers, and they hold:
- BD-078: 262.8/257.7 − 0.0055 = 1.0142905 → 1.014290; double negation gives 1.025290; 1.014222 is 0.000068 below.
- BD-079: ×1.014290 gives 141.04717 → 141.05¢.
- BD-082: 8 + 4 × 200 = 808; 8 classes at 100% and 4 at 40% average 80%.
- BD-072: P(match) = 0.2; J = 2/3.
- BD-073: Wilson 8/10 gives 0.490–0.943.
- BD-080: B7's 99.67%–100.24% gives |Δ| ≤ 0.33%.
- BD-059: Viking `h*` 37.193.

BD-076's type-7 quantile binding stays [DESIGN, PR4] (BDF9-15, ruled N).

## 2. Beads created

None. BD-768 to BD-779 are unused: every gap found was a body fix inside an existing owner.

## 3. Edges added

None.

## 4. Proposals for the lead

1. **Add the edge BD-099 → BD-072** (`br dep add fpl-bd-099-fge fpl-bd-072-ytt`). BD-099 is in B04; BD-072 is in B03.
   - **Evidence.**
     - §52.3 GATE-DATA-02: "Every fact in a release vs its raw bytes | 100% traced; re-parse bit-identical".
     - §46: "Survey writes facts, never decisions: `FilingFact`s (D-11), …, `IdentifierLink`s (Alignment, §11.10) … A value with no provenance chain to a hashed raw object does not exist (INV-DATA-01)".
     - §39.2 CELL-FIL holds "the CID–OPID–CER identity rows of `fpline-crosswalk`'s M0 slice".
     - BD-099's census enumerates CELL-FIL, and its identity direct control names "the crosswalk". Yet BD-099 neither depends on BD-072 nor names it.
   - **Safety.** BD-072 does not reach BD-099 and BD-099 does not reach BD-072, so no cycle forms. BD-240 and BD-107 already reach BD-072, so the M0 closure is unchanged.
   - **Why I did not add it.** The X check needs the BD-099 body to name the new upstream bead, and BD-099 is outside B03.
   - **Proposed BD-099 text.**
     - Upstream bullet: "- BD-072 (`fpl-bd-072-ytt`) supplies the CELL-FIL identity rows (`IdentifierLink`, `JurisdictionalRespondent`) whose `evidence_refs` the census traces to raw bytes."
     - Algorithm step 3, appended: "[DESIGN, proposed at polish PR5] A derived row, such as a crosswalk link, has disposition `derived`. Each evidence reference is traced as in step 2, and the row is re-derived from the pinned inputs at the same cut and compared bytewise in step 4, never skipped as unparsed."
2. **Name an M1 runner for GATE-SEC-01.** §52.3 says "For each M0 candidate BD-103 runs one smoke per target linked in the BD-238 shipped-profile census". BD-011 "inventories every deployed parser in `registries/fuzz_targets.toml`". Several M1 readers register targets and name no runner: BD-408's four PHMSA readers, and BD-128's eTariff XML-to-section parser ("passes GATE-SEC-01's 10⁶-input fuzz smoke"). BD-103 cannot take them, because D-12 and §55.10 keep M1 PHMSA unreachable from M0. One option is an M1 release-candidate counterpart of BD-103 that depends on the M1 parsers. BD-408 now states the carry-forward and reports its own smoke as evidence only.

## 5. [DESIGN, proposed at polish PR5] items

- **BD-072, derived-link GATE-DATA-02 check.** A link is derived, not parsed, so its GATE-DATA-02 check is trace-to-raw of each `evidence_refs` entry plus bit-identical re-derivation at the same cut. The plan states the gate for parsed facts only. Proposal 4.1 above gives the matching BD-099 disposition.

The BD-062 `not_stated` value and the BD-079 failure reporting carry out BDF9-14's ruling ("If no pinned notice reproduces 141.84¢, that is a KA-RB-02 failure to report, not a plan defect"), so they are not new design.

## 6. Plan defects found

1. **§52.3 GATE-SEC-01 names no M1 owner.** The row is milestone M0 and names BD-103 "For each M0 candidate" only. BD-011's inventory covers every deployed parser, including the M1 PHMSA and eTariff XML readers (BD-408 AC5, BD-128 AC6). After M0, no bead runs the smoke for parsers first linked at M1. See proposal 4.2.
2. **GTN break-even value and cite (§50.3; App. K.7).**
   - §50.3 says "GTN … would need ≥ 38.57 GJ/10³m³ in 2024, 2.0% above CER's 37.80". App. K.7 says "Reaching 80% in 2024 would need a heat factor of 38.57 GJ/10³ m³ (P6 §50.2)".
   - From the displayed 78.38%, 37.80 × 80/78.38 = 38.581, which is 2.07% above 37.80 (2.1% at one decimal). A value of 38.57 implies a share of 78.403%.
   - §50.3's "≥" still holds as a lower bound, but K.7's "would need … 38.57" is not exact at display precision.
   - K.7 cites §50.2, while the figure appears only in §50.3.
   - Display-level only, with no gate effect. BD-059 logs the recomputed value beside the plan's.
3. **Not raised as defects, per ruling.** BDF9-14 (Epping's multiplier version) and BDF9-15 (quantile type) were both ruled N. Their bead sides are applied (BD-062, BD-079) or kept (BD-076 [DESIGN, PR4]).

## 7. Verdict

`material`. The changes add a new GATE-DATA-02 interface and acceptance item (BD-072), apply BDF9-14 Part B with a known-answer window and failure branch (BD-062, BD-079), and add exact refusal codes (BD-081). They also correct the ownership and edge descriptions in BD-058, BD-069, BD-072 and BD-408, and apply the two R9 B03 rows (BD-066, BD-073).
