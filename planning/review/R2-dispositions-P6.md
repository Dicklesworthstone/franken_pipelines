# Round 2 dispositions: P6 (Survey, the public-data lane: §46–§50)

Part file: `planning/draft/P6_survey_public_data.md`. Bundle: `planning/review/R2_bundle_P6.md` (5 items, all from
R2-cc2). Line numbers are in the integrated file. Binding sources applied: the §0.8 order (R1_STATS, FINAL, ADRs,
PLAN_SPINE §D), L2-04 to L2-06, and the round-1 rulings, with the EBB posture of FINAL D-12/D-13 (no collection,
probes included, until `OPEN-EBB-HARVEST` is approved). Before each item, P6 was grepped for every other statement
of the same rule (brief, R2 addition 3); the copies changed are listed per row.

Checks made on 2026-11-28:
- The CFR part set was re-derived by grep of every Part draft (`P*.md`), including list forms ("18 CFR 284, 342",
  "191/192/195/199", "Part 352", "49 CFR part 1520"). It finds 27 parts. The bundle's list has 25: it misses
  30 CFR 1202 (P5 l.107, 1202.558(a)(1)) and 49 CFR 1520 (P5 l.1613, SSI).
- §47.5 terms readings: GTN `silent`; Viking's Trellis `unknown` (FPLINE-REF-340). Northern Natural has a robots
  result (§46.4 l.142) and a B7 index download (§46.3 l.96), but no terms reading.
- P3c §21.14 (l.497) and §22.15 (l.1063) own GEN-01 and GEN-02. P7 §52.3 has both at M4. FINAL D-33 line 296 holds
  GEN-01, and R1 AM-12 replaces GEN-02.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-cc2-03 | somewhat | **§47.9 `reg.ecfr` (l.540):** pins every CFR part named in `registries/reg_citations.toml`, derived and never hand-listed. A dated snapshot of the 27 parts found at this draft is labelled [FACT; grep of the Part drafts, 2026-11-28]. GATE-REG-01 fails a citation whose part has no pinned edition. GATE-REG-02 and its emissions instance GATE-BLOW-02 watch the same set. **§47.9 `cer.opendata` (l.543):** adds project condition status (`conditions.csv`, after qualification and its first CSV fixture, §46.11), checked daily and feeding the §27.9 diligence twin (M4). The BD-165 hunk is P8's and is not applied (L2-06). | Three hand-kept lists drift, and one derived set ends that. The bundle's own snapshot was hand-kept and had already missed two load-bearing parts. I added them and labelled the list a dated snapshot, not the rule. P7 has already applied its side (GATE-REG-01 l.693, GATE-REG-02 l.694), so this row now matches P7. |
| R2-cc2-07 | agree | **§47.9 `phmsa.files` (l.544):** GATE-HOOP-GEN-01 M3 → M4. **§49.6 (l.886–891):** "(D-25 as amended, OPEN-SAFE-1)" → "(D-33 GEN-01 with OPEN-SAFE-1's joint calibration)", and "(GATE-HOOP-GEN-01; D-25)" → "(…; D-33)". **§49.10 (l.943):** owners are §21.14 (GEN-01) and §22.15 (GEN-02); the pass is "as the owning rows (D-33; GEN-02 as amended by R1 AM-12)"; M4. **§50.5 (l.1042):** consumer "Girth and Hoop", M4, with "targets frozen earlier; collection may precede use, D-12". **Copy found by grep:** §49.6 l.891 tagged the AM-12 GEN-02 rule "[TARGET; B6 §7.2]", the superseded source. It is now "[TARGET; R1 AM-12]". | Each fact was checked against the owning rows (see above). D-25 as amended is AM-06's hazard compensator, a different mechanism. These are citation and milestone corrections, and pointing a stale restatement to its AM-nn is allowed by L2-04. No statistics rule changes. |
| R2-cc2-13 | somewhat | **§47.9 `ebb.ioc` (l.542):** adds Northern Natural (C000060, §46.3) as a second fixture host. Terms are read per host by M0 (INV-DATA-02), with collection at M1. A host whose `automated_access` is `unknown` (Trellis, §47.5), or whose index renders only by script, gets no plan and a recorded `refused` gap. The M1 pilot's acceptance runs on GTN (terms `silent`, §47.5) and on any other host whose reading is recorded, and never waits on the rest. **§50.4 NBPL (l.1022):** "M1 (`CapacityRight` history)" → "M1 (current `CapacityRight` snapshot, if its host's terms clear; quarterly history accrues from M1, §49.7)". | Applied, with one correction. The bundle names GTN and Northern Natural as hosts "already read". §47.5 records no terms reading for Northern Natural: B7 downloaded its index, and §46.4 has only its robots result. Writing that its terms clear would be a FACT with no source, so the pilot is pinned to GTN and widens to any host once its reading is recorded. |
| R2-cc2-17 | agree | **§46.14 (l.340–341):** applied as proposed. **Copies found by grep** (the bundle calls l.340 "the last one", but four more stated a backfill or archive result without the approval condition): **§48.9 GATE-DATA-05 (l.790)** "M3 (reads archive data, so it sits after the D-12 firewall)" → "M3, class `cond:OPEN-EBB-HARVEST` (…no archive exists under the default)". **KA-DATA-05 (l.792)** "30 backfilled days" → "30 days from an approved backfill", class `cond:OPEN-EBB-HARVEST`. **§50.8 KA-DATA-09 (l.1158)** M3 → class `cond:OPEN-EBB-HARVEST`. **§50.4 GTN (l.1021)** "`ebb.archive` (backfill)" → "(backfill, after `OPEN-EBB-HARVEST` approval)". **§50.6 `HC-URI-2021` (l.1056)** "the whole window from the backfill" → "the rest of the window only from an approved backfill…; under the default the set holds the one recorded day". **§47.9 `ebb.archive` (l.541)** consumers list the three `cond` rows. | FINAL D-12/D-13 make collection conditional on owner approval. Under the default no archive exists, so an unconditional M3 pass on archive data could never close M3. P7's GATE-SCHED-03 (l.491) already uses `cond:OPEN-EBB-HARVEST` for the same reason, and §51.10's `cond` class ships each row's existing fallback (`conflicted`; "Report only"). |
| R2-cc2-18 | agree | **§47.11 (l.574):** "(D-31; §44.3. Modes" → "(D-31; §44.3). Modes". **§47.12 (l.618):** "(§7.6. Gym hook" → "(§7.6). Gym hook". **Same assembly-defect class** (sibling of R2-cc1-09): §47.11 (l.587) "lead decision 7" → ADR-LEAD-07, and §46.1 table row 50 (l.35) "lead decision 2, as amended after P5 harmonization" → ADR-LEAD-02, per P0 §0.8 (l.284–292: ADR-LEAD-02 puts survey calibration in `fpline-harvest::calib`, and ADR-LEAD-07 makes `record` the fifth class). The P3b and §25.10 hunks are other Parts'. | Mechanical. After the edit, the bundle's regex matches nothing in any Part, so the P3b and P3d copies are closed too (P3b l.493, l.855; P3d l.546). |

## Registry requests

None. No new code, verb, gate, OPEN, OB id or bead. `cond:OPEN-EBB-HARVEST` uses the existing OPEN-010 and the
§51.10 class.

## Cross-Part notes

- **P7 §52.3 (for the P7+P8 integrator, L2-06):**
  - GATE-DATA-05 (l.682), KA-DATA-05 (l.684) and KA-DATA-09 (l.691) are still plain `M3`. Make each
    "M3, class `cond:OPEN-EBB-HARVEST`", as GATE-SCHED-03 (l.491) already is. KA-DATA-05's input "30 harvested days"
    should read "30 days from an approved backfill".
  - GATE-HOOP-GEN-01 (l.542) is titled "R · defect generator (D-25)" and scoped "§21, §22". FINAL places GEN-01
    under D-33, and §21.14 owns it. Retitle it "(D-33)" with scope §21, mirroring R2-cc2-07.
  - GATE-REG-01 and GATE-REG-02 already carry the derived set (l.693–694). GATE-BLOW-02 (l.564) should say that it
    watches the 40 CFR parts of that same derived set.
- **P8 §57.4 BD-165 (l.1279):** still polls "49 CFR 191/192/195/199, 18 CFR 284/342/343/358 and 40 CFR 60/98". Apply
  R2-cc2-03's BD-165 hunk: poll every part in `reg_citations.toml`, and fail GATE-REG-01 on a citation to a part
  outside the watched set.
- **P3c §22.10 (l.904):** says `reg_citations.toml` holds "every load-bearing §21–§24 citation". P5 l.504 says
  "each load-bearing citation". The derived pin set is only as complete as that registry. If its scope stays
  §21–§24, parts cited only in §16–§19, §25–§28 and §46–§47 (154, 157, 341, 346, 352, 357, 385, 1202, 1520) get no
  pinned edition. Widen the P3c line to every load-bearing citation in the plan.
- **P3d §27.9:** the diligence twin's condition table now has its registered feed (`cer.opendata`, conditions daily,
  M4).

## Lines before → after

1208 → 1209 (+1, +0.1%; cap +8% ≈ +96). Lint (`python3 planning/tools/plan_lint.py
planning/draft/P6_survey_public_data.md`): 0 errors; 148 warnings, all `XREF-NOT-IN-SET` (147) and `NUM-UNLABELLED`
(heuristic, 333), against 146 before.
