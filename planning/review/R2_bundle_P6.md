# Round 2 items routed to P6

<!-- from R2-cc2.md -->
## R2-cc2-03 · Derive the eCFR pin set and the rule watch from `reg_citations.toml`; register the CER conditions feed

**Sections:** §47.9 (`reg.ecfr`, `cer.opendata`), §57.4 BD-165 (Part VIII). §28.2, §24.2, §27.4 and §25.4 depend on
this change.

**Analysis.**
- D-27 and §46's crate rule allow network I/O only in `fplined --role harvester`, and the harvester register (§47.9)
  is what gets fetched. `reg.ecfr` pins "18 CFR 260, 284, 342, 388; 49 CFR 191, 192, 195". It is the only fetcher
  for GATE-REG-01's quote check, KA-DATA-01 and GATE-REG-02.
- The plan cites many other parts as load-bearing. A grep of the plan finds:
  - 18 CFR 1c.1, 154 (25 section cites), 157 (31), 201 and 352 (the chart files), 341, 343.2, 346, 357 (10), 358
    (74), 380.4 and 385;
  - 40 CFR 60, 98 and 121.6;
  - 17 CFR 244;
  - 49 CFR 190.233.
- Round 1 added §28.2's NGA §4 (Part 154), §7 (Part 157) and tariff (Parts 341, 342, 346) rows. Its text says "IW-08
  re-verifies editions" and "GATE-REG-01 re-verifies each cited edition before a renderer ships". No harvester fetches
  those parts.
- The pending-rule watch disagrees with the pin set. BD-165 polls 49 CFR 191/192/195/199, 18 CFR 284/342/343/358 and
  40 CFR 60/98: it adds four parts `reg.ecfr` does not pin and omits 260 and 388, which `reg.ecfr` does pin.
  GATE-BLOW-02 (40 CFR 60/98) is "an instance of GATE-REG-02", but `reg.ecfr` has no Title 40 at all.
- Round 1 also added CER's project-condition dataset (§46.11, read 2026-11-28) for §27.9's diligence twin. The
  `cer.opendata` row does not list it, so INV-DATA-03 ("the tables are rendered from" `sources.toml`) and the
  diligence twin have no registered feed.

**Rationale.**
- Three hand-kept lists of regulated parts (the `reg.ecfr` row, BD-165 and the citations themselves) will keep
  drifting.
- The fix is one derived set. `reg.ecfr` pins every part named in `registries/reg_citations.toml`, and the watch polls
  the same set.
- GATE-REG-01 then fails any citation whose part has no pinned edition. This also turns a future round's omission into
  a build failure instead of a silent gap.
- Regulatory work end to end (tariff filings, certificates, abandonment, SRC and emissions) needs the text it cites
  to be current.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §47.9 harvester register (l.13496) @@
-| `reg.ecfr` | eCFR XML via the versioner API, pinned editions: 18 CFR 260, 284, 342, 388; 49 CFR 191, 192, 195; Federal Register NPRMs on cited parts (PHMSA-2025-0019) | Weekly (OB-REGWATCH) | M0 | KA-DATA-01, GATE-REG-01 quote check (M0); GATE-REG-02 watch (M1) (IW-08) | none |
+| `reg.ecfr` | eCFR XML via the versioner API: a pinned edition of every CFR part named in `registries/reg_citations.toml`, derived from that registry, never listed by hand (at this draft 17 CFR 244; 18 CFR 1c, 154, 157, 201, 260, 284, 341, 342, 343, 346, 352, 357, 358, 380, 385, 388; 40 CFR 60, 98, 121; 49 CFR 190, 191, 192, 195, 199); Federal Register NPRMs on the same set (PHMSA-2025-0019) | Weekly (OB-REGWATCH) | M0 | KA-DATA-01, GATE-REG-01 quote check (M0), which fails any citation whose part has no pinned edition; GATE-REG-02 and GATE-BLOW-02 watch (M1) (IW-08) | none |
@@ §47.9 harvester register (l.13499) @@
-| `cer.opendata` | Throughput and capacity (all files), apportionment, incidents, tolls, financials, attributes | Daily check; every quarterly update archived (overwritten in place) | Week 1 | KA-RB-03 and BoundaryCoverage (M0); reality lane (M2) | OGL attribution |
+| `cer.opendata` | Throughput and capacity (all files), apportionment, incidents, tolls, financials, attributes; project condition status (`conditions.csv`, after source qualification and its first CSV fixture, §46.11) | Daily check; every quarterly update archived (overwritten in place); conditions daily | Week 1 | KA-RB-03 and BoundaryCoverage (M0); reality lane (M2); §27.9 diligence twin's condition table (M4) | OGL attribution |
@@ §57.4 BD-165 (l.16607), first cells only; the rest of the row is unchanged @@
-| BD-165 | Pending-rule watch OB-REGWATCH (IW-08): Federal Register API polling for 49 CFR 191/192/195/199, 18 CFR 284/342/343/358 and 40 CFR 60/98, and `fpline legal regtext list --pending` | task | WP-09 | BD-066, BD-028 | GATE-REG-02: a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 turns every dependent `RegimeRow`, refusal hint and KA tolerance `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates replay exactly; stored classes are never edited, and re-evaluations append receipts | PHMSA-2025-0019 (the 2025 ANPRM, 90 FR 21715, and the NPRM) is pending, so the floor must notice when its text moves. |
+| BD-165 | Pending-rule watch OB-REGWATCH (IW-08): Federal Register API polling for every CFR part in `registries/reg_citations.toml`, the same derived set `reg.ecfr` pins (§47.9), and `fpline legal regtext list --pending` | task | WP-09 | BD-066, BD-028 | GATE-REG-02: a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 turns every dependent `RegimeRow`, refusal hint and KA tolerance `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates replay exactly; stored classes are never edited, and re-evaluations append receipts; a citation added to a part outside the watched set fails GATE-REG-01 | PHMSA-2025-0019 (the 2025 ANPRM, 90 FR 21715, and the NPRM) is pending, so the floor must notice when its text moves. |
```

**Confidence:** high. **Category:** robustness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-07 · Part VI integrity-calibration rows: wrong milestone (M3), wrong decision (D-25) and superseded pass (B6)

**Sections:** §47.9 (`phmsa.files`), §49.6, §49.10, §50.5.

**Analysis.**
- The integrity generator's gates are M4 everywhere they are owned: §21.15 ("M4: the defect generator,
  GATE-HOOP-GEN-01"), §22.15 ("M4: … GEN-02"), §52.3 (both rows M4), WP-26 and BD-219. Part VI says M3 three times
  (§47.9 `phmsa.files`, §49.10, §50.5). A reader planning the M3 Survey deliverables would schedule calibration work
  for a gate that does not run until M4.
- §49.6 cites "(D-25 as amended, OPEN-SAFE-1)" and "(GATE-HOOP-GEN-01; D-25)". FINAL puts GEN-01 under **D-33**
  (`PLAN_SPINE_D_B7_FINAL.md` line 296, under "## D-33"). "D-25 as amended" is AM-06's hazard compensator, a
  different mechanism.
- §49.10 says the pass is "As B6 §7.2". B6's GEN-02 left 0.2 ≤ τ < 0.6 undefined and was superseded twice: by FINAL
  (C-16 in §52.5) and by R1 AM-12 (frozen claim roster, smallest compatible τ). §49.6 itself already cites AM-12, so
  the table contradicts its own section.
- §49.10 also says "Owned by §22", but GEN-01 is §21's (§21.14) and GEN-02 is §22's.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §47.9 harvester register (l.13500) @@
-| `phmsa.files` | OPID list, NPMS county mileage (M0); annual reports, incidents, flagged file (M1); enforcement TXT (M1) | Monthly | M0 / M1 | GATE-NET-XWALK-01 (M0); GATE-GIRTH-PUB-01 (M2); GATE-HOOP-GEN-01 (M3) | Manual download for the blocked host |
+| `phmsa.files` | OPID list, NPMS county mileage (M0); annual reports, incidents, flagged file (M1); enforcement TXT (M1) | Monthly | M0 / M1 | GATE-NET-XWALK-01 (M0); GATE-GIRTH-PUB-01 (M2); GATE-HOOP-GEN-01 (M4) | Manual download for the blocked host |
@@ §49.6 calibration (l.13842–13845) @@
-and λ₀, a, b and the dig rule of a scripted national-practice operator are solved jointly (D-25 as amended,
-OPEN-SAFE-1), so the generator and the policy together reproduce the 2025 Part F marginals of 0.247
+and λ₀, a, b and the dig rule of a scripted national-practice operator are solved jointly (D-33 GEN-01 with
+OPEN-SAFE-1's joint calibration), so the generator and the policy together reproduce the 2025 Part F marginals of 0.247
 excavations, 0.138 repairs and 0.0031 immediate conditions per tool-mile within ±30%, and the accident pressure /
-MOP p50 of 0.83 within ±0.05 (GATE-HOOP-GEN-01; D-25) [FACT for the targets; B6 Q2, Q9]. On a frozen claim roster of ≥ 5
+MOP p50 of 0.83 within ±0.05 (GATE-HOOP-GEN-01; D-33) [FACT for the targets; B6 Q2, Q9]. On a frozen claim roster of ≥ 5
@@ §49.10 tests (l.13899) @@
-| GATE-HOOP-GEN-01 / -02 | Owned by §22; Survey supplies the calibration targets | As B6 §7.2 | M3 |
+| GATE-HOOP-GEN-01 / -02 | Owned by §21.14 (GEN-01) and §22.15 (GEN-02); Survey supplies the calibration targets | As the owning rows (D-33; GEN-02 as amended by R1 AM-12) | M4 |
@@ §50.5 calibration targets (l.13998) @@
-| Integrity marginals | PHMSA Part F 2025 rates; accident/MOP p50 0.83 | ±30%; ±0.05 (GATE-HOOP-GEN-01) | Hoop | M3 |
+| Integrity marginals | PHMSA Part F 2025 rates; accident/MOP p50 0.83 | ±30%; ±0.05 (GATE-HOOP-GEN-01) | Girth and Hoop | M4 (targets frozen earlier; collection may precede use, D-12) |
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-13 · `ebb.ioc`: read every host's terms by M0, pin the fixture hosts, and stop calling NBPL's M1 data "history"

**Sections:** §47.9 (`ebb.ioc`), §50.4 (NBPL row). Read against §46.4, §47.5, §49.7, FINAL D-11 and D-13.

**Analysis.**
- FINAL D-13 makes the 284.13(c) customer index "a distinct snapshot source that can seed CapacityRight when
  obtainable under D-11", so `ebb.ioc` is lawful under the no-collection default. Its hosts, though, are EBBs with the
  same terms problems as the archive:
  - Viking's Trellis has "unread terms: `automated_access` is `unknown`, so no plan exists until a reading is
    recorded (FPLINE-REF-340)" (§47.5).
  - Alliance's informational postings render by script with "content not enumerated" (§46.4).
  - NBPL's eConnects downloads "did not render to a plain fetch".
- Only GTN (TC PLUS, terms `silent`, index fetched with 200) and Northern Natural (read by B7) are known to work
  without a key, and Northern Natural is not on the `ebb.ioc` list.
- The `ebb.archive` row reads terms "from M0", but `ebb.ioc` has no terms step, although it feeds the M1
  `CapacityRight` pilot (FINAL D-12 M1).
- §50.4 tags NBPL "M1 (`CapacityRight` history)". A posted index gives only the current quarter, and §49.7 says
  "history accrues from the M1 quarterly snapshots", so at M1 there is one snapshot, not a history.

**Rationale.** M1 is the first milestone that seeds the contract book from public data, and the gym's whole commercial
lane rests on it. Naming the hosts that work, reading terms at M0, and recording unavailable hosts as `refused` gaps
keeps the M1 pilot from silently waiting on an unread Trellis page.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §47.9 harvester register (l.13498) @@
-| `ebb.ioc` | Posted 284.13(c) indexes: Alliance, Viking, GTN, NBPL | Quarterly (first business day) | M1 | `CapacityRight` and `PositionEvent` starter (M1, D-11); §49.7; NBPL recontracting (D-38) | none (no key; OPEN-DLV-6 resolved) |
+| `ebb.ioc` | Posted 284.13(c) indexes: Alliance, Viking, GTN, NBPL; Northern Natural (read by B7) as a pinned fixture | Quarterly (first business day) | Terms read per host by M0 (INV-DATA-02); collection M1 | `CapacityRight` and `PositionEvent` starter (M1, D-11); §49.7; NBPL recontracting (D-38) | none (no key; OPEN-DLV-6 resolved). A host whose `automated_access` is `unknown` (Viking's Trellis, §47.5) or whose index renders only by script yields no plan and a recorded `refused` gap. The M1 pilot's acceptance runs on hosts already read (GTN, Northern Natural) and never waits on the others |
@@ §50.4 first systems (l.13978) @@
-| Demoted | NBPL (C000626) | Monchy 13.0–22.2%; 0/12 quarters | Historical recontracting and 549B position-event case (D-38); capacity conflict ΔE-B5-1 | `ebb.ioc`, `ebb.archive` (P04 C1 test) | M1 (`CapacityRight` history) |
+| Demoted | NBPL (C000626) | Monchy 13.0–22.2%; 0/12 quarters | Historical recontracting and 549B position-event case (D-38); capacity conflict ΔE-B5-1 | `ebb.ioc`, `ebb.archive` (P04 C1 test) | M1 (current `CapacityRight` snapshot, if its host's terms clear; quarterly history accrues from M1, §49.7) |
```

**Confidence:** medium. **Category:** robustness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-17 · OPEN-DATA-1's resolution omits the owner-approval condition of FINAL D-13

**Sections:** §46.14. §46.4 and §47.8 are already correct.

**Analysis.**
- Round 1 withdrew the lead's "bounded forward probe" (H.3) and rewrote §46.4, §47.4 and §47.8 to "no collection,
  probes included" until `OPEN-EBB-HARVEST` is approved.
- §46.14 still records "OPEN-DATA-1 (resolved) by B7's D-13 and MOR C008/C093: backfill first, retention measured per
  dataset". Read alone, that sounds like a standing instruction to backfill.
- I grepped the plan for every other "probe", "backfill first" and "bounded" phrasing. This line is the last one
  without the approval condition.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §46.14 (l.13297) @@
-**OPEN-DATA-1 (resolved)** by B7's D-13 and MOR C008/C093: backfill first, retention measured per dataset (§47.8).
+**OPEN-DATA-1 (resolved)** by B7's D-13 and MOR C008/C093: once the owner approves `OPEN-EBB-HARVEST`, backfill
+first, with retention measured per dataset (§47.8); under the D-12 default nothing is collected, probes included.
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-18 · Five parentheses closed by a full stop (`(§7.6.`), the class sync row 115 fixed once

**Sections:** §25.10, §47.11, §47.12; also §16.x and §17.x in P3b (l.4828, l.5169), which are cc1's range.

**Analysis.** Sync row 115 fixed one "(§7.6. A superseded…" in P3c. The same assembly defect, a closing parenthesis
replaced by a full stop, is still present in five places. Two are in §25.10, where a refusal-family sentence runs
into the next one and the second parenthesis never closes. A regex over the plan (`\((§|D-)[0-9.]+(; ?§[0-9.]+)?\.(
[A-Z]|$)`) finds exactly these five. Each one breaks a cross-reference that the lint and readers rely on. The fix is
mechanical.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §25.10 (l.8680) @@
-franken_pipelines bug (§7.6. Ledger keeps its 5xx codes under collisions C5–C7 (§7.6.
+franken_pipelines bug (§7.6). Ledger keeps its 5xx codes under collisions C5–C7 (§7.6).
@@ §47.11 (l.13530) @@
-Verbs are generated from the one registry (D-31; §44.3. Modes: G Gym, S Shadow, L Live.
+Verbs are generated from the one registry (D-31; §44.3). Modes: G Gym, S Shadow, L Live.
@@ §47.12 (l.13574) @@
-221 VintageUnspecified and 208 AvailabilityLookahead (§7.6. Gym hook: harvesting never runs in Gym
+221 VintageUnspecified and 208 AvailabilityLookahead (§7.6). Gym hook: harvesting never runs in Gym
@@ P3b, cc1's range (l.4828) @@
-Refusal codes (§7.6. P3b holds the 1xx block 150–169 for §16–§18; rights over-subscription merges into P2's
+Refusal codes (§7.6). P3b holds the 1xx block 150–169 for §16–§18; rights over-subscription merges into P2's
@@ P3b, cc1's range (l.5169) @@
-Refusal codes (§7.6. The 1xx conservation refusals merge into P2's 101 and 102; Gasday's 7xx is 740–759.
+Refusal codes (§7.6). The 1xx conservation refusals merge into P2's 101 and 102; Gasday's 7xx is 740–759.
```

**Confidence:** high. **Category:** correctness.

---

