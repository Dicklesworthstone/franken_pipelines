# PR6 lead integration

Seven cross-batch work orders corrected, zero lead edges added and one redundant edge removed.
Fifteen further work orders were updated to quote the corrected plan. Overall PR6 adds BD-948 and
15 edges, and removes one edge. The [round 10 register](../../../review/R10-from-beads.md)
contains 25 class-M fixes, 8 open rulings and 18 class-N dispositions.

## Cross-batch fixes

| Work order | Change and plan basis |
|---|---|
| [BD-069 (fpl-bd-069-zjv)](LEAD/BD-069.md) | B03. Retitled the Alliance/Viking archive work and synchronized its heading. §47.8 reserves forward polling from the first approved day. Probes and served backfill proceed alongside it within the approved scope. The polling cadence remains in the work order. |
| [BD-092 (fpl-bd-092-ypt)](LEAD/BD-092.md) | B05. The M0 packet-prepare roster and tests follow P2 §6.5, P3b §19.8.4 and BDF9-03. A hard-false flag assertion is 307 and non-flag banned wording, including “the rate is unjust”, is 618 in every context. |
| [BD-096 (fpl-bd-096-bwn)](LEAD/BD-096.md) | B02. Added BD-048's deferred shipped gate-list example through BD-097 on an independently pinned M0 fixture. P5 §44.3 and P7 §51.11 register the read and its output. Both dependencies were already direct. The four Ratebase goldens, four GATE-QST-01 fixtures and the first-write boundary remain required as before. |
| [BD-097 (fpl-bd-097-en2)](LEAD/BD-097.md) | B02. Added isolated manifest, refusal-envelope and comparison-provenance checks to gate registration under §§51.10 and 57.2. The valid observation comparison uses a separately specified expectation. Invalid log ingest keeps exit 8 and the actual log_invalid V-id. |
| [BD-102 (fpl-bd-102-3rw)](LEAD/BD-102.md) | B02. Added the corresponding checks to shipped CLI example replay under §§44.2, 44.7, 52.3 and 57.2. Product refusals keep their terminal envelope and exit, and validator diagnostics remain distinct. |
| [BD-171 (fpl-bd-171-1nj7)](LEAD/BD-171.md) | B06. Added the matching Q-FA-01/03/04 replay over assembled FIX-SIM-1 books, with the expected envelopes independently pinned by existing prerequisite BD-142. The work order remains a single task under L8-04. |
| [BD-184 (fpl-bd-184-v6sm)](LEAD/BD-184.md) | B05–B07. The body and short acceptance field report the private T-2 verdict outside M1 acceptance under C-33 and retain GATE-DEC-01's two-retrospective witness and the T-2 re-scope. The body now describes the actual ladder-handler route. |

**Removed BD-184 → BD-141 (blocking).** The alternate blocking path is BD-184 → BD-183
(fpl-bd-183-66z8) → BD-564 (fpl-bd-564-95j7) → BD-141 (fpl-bd-141-2gg). §55.4 keeps the
GATE-CAP-01 pilot outside acceptance. §52.3's required transport replay still consumes BD-564's shipped
Q-CAP-01 recipe (§16.6) through BD-141's ladder-show handler. The direct prerequisite was transitively
implied under §57.7 rule 2. The optional NBPL fixture, its typed unavailable branch, the keyless
CapacityRight deliverable and BD-140's separate stage remain. The full M1 closure membership is preserved.

## Plan fixes and bead quotations

The register gives old and controlling text, dispositions and owners. Quotations were audited by searching the
live descriptions, short acceptance fields and titles, then reading the surrounding test contract. The 15
saved body changes are listed here. BD-107, BD-222 and BD-379 also needed their short acceptance fields aligned.

| Register | Bead quotations refreshed |
|---|---|
| BDF10-04 | [BD-039](LEAD/BD-039.md), [BD-135](LEAD/BD-135.md), [BD-193](LEAD/BD-193.md) use the closed form and identify the rounded CRPS display. |
| BDF10-05 | [BD-049](LEAD/BD-049.md) uses the thirteen runtime fields and the eleven-column projection. |
| BDF10-09, -10 | [BD-107](LEAD/BD-107.md) shows both crosswalk predicates and distinguishes the BD-410/411 witnesses from the BD-063/058 inputs. The earlier B04 stop/remediation correction to BD-310 and final continue assignment to BD-108 were already present. |
| BDF10-12 | [BD-059](LEAD/BD-059.md) uses the corrected GTN annual figure and keeps the minimum-quarter quantity separate. |
| BDF10-22 | [BD-240](LEAD/BD-240.md) reflects the dependent and independent platform failure dispositions. |
| BDF10-26 | The BD-184 cross-batch edit above also updates the live GATE-RB-02 disposition. |
| BDF10-27 | [BD-087](LEAD/BD-087.md), [BD-211](LEAD/BD-211.md) use the exact Viking heat-margin product. BD-123 already did. |
| BDF10-31 | [BD-227](LEAD/BD-227.md) mirrors §39.6's prerequisites in its copy of GATE-CLOSE-01. |
| BDF10-34 | [BD-175](LEAD/BD-175.md), [BD-203](LEAD/BD-203.md) use the exact measured-budget break-even values. The main BD-175 short criterion and BD-184 comparison already used exact denominators. |
| BDF10-46 | [BD-222](LEAD/BD-222.md), [BD-255](LEAD/BD-255.md), [BD-379](LEAD/BD-379.md) use the unrounded P-24 bound for the shared-ratchet refusal and certificate. |

## Proposal dispositions

| Batch | Retained, declined or deferred |
|---|---|
| B01 | Keep BD-011's bootstrap inventory row planned until BD-232 publishes its capture data. The scaffold tests the row on pinned inputs, and BD-103 already reaches both producers for the actual candidate inventory (§52.3 GATE-SEC-01). Keep package coordination at the projection layer under L7-02. Route the authored OPEN replay to BDF10-01. |
| B02 | Preserve BD-012 as WorldId grammar owner, the declined BD-044 → BD-034 edge and BD-052's recorded negatives. BD-076 already reaches BD-035 and BD-097 already reaches BD-047. §57.7 rule 9 covers early records at validation/citation. Keep the BD-107 → BD-102 → BD-281 matrix path. |
| B03 | BD-107's diagnosis/final-continue ownership was already corrected by B04 under L9-07. Candidate BD-410/411 witness reachability is verified in BD-107 and BD-240. L9-06 supplies no separate M1 GATE-SEC-01 runner, so BD-408 retains the independent carry-forward smoke. |
| B04 | Keep BD-096's independent fixture without a live BD-095 prerequisite and keep BD-239 separate from BD-102's shipped BD-308 path. GATE-RB-01 requires the stage-k witness for PASS at evaluation. A BD-236 → BD-100 build dependency would serialize the early stop path on platform performance work (§§51.10, 52.3). The stage and key proposals go to BDF10-13–19. The PR5 §25.7 example already uses MMDth/d. |
| B05 | The named prerequisite paths are already reachable (BD-183/120, BD-182/313, BD-181/308, BD-171/124, BD-179/121, BD-143/110, BD-147/110 and BD-218/319). Retain the explicit BD-109 → BD-312 direct audit use. Decline the previously rejected BD-165 → BD-126 (shared refusal registry), BD-111 → BD-052 (BD-135 owns the real feed), BD-109 → BD-107 (shared manifest from BD-031/046) and BD-126 → BD-160 (independent pinned test and neutral types). BD-148 and its CELL-EP path retain their scorer handoff. Keep the watch-clock/wall-witness split. T-3, T-4, VOI and the BD-211 post-trigger roster follow their existing OPEN or later stage. Escalate the proposed hazard 601 case below. |
| B06 | No reverse BD-142 → BD-171 edge. BD-444's early deadline precedes the BD-055/057/093 feed work (§19.8.7), so those edges stay declined. The BD-331 engine links are live. Decline BD-564 → BD-165 (the optional citation path is independent). BD-193 already names both the Q4 BD-325 and daily BD-684 inputs through BD-136. Q4 remains pending at M2, and the BD-192 audit stays separate. Keep the existing fixture/registry dispositions and retained owner gates. |
| B07 | Defer BD-193 → BD-817 to M2 decomposition if the M2 suite consumes the M1 toy oracle digest. Keep M2 evidence candidate-specific. Retain the §42.3 independent-kernel decision declining BD-162 → BD-160. BD-183 already reaches BD-564 directly and BD-113/114 through BD-178. BD-152 remains the separate wall witness. Keep BD-241's full and stripped price-tape manifests. BD-170's historical plan row keeps its R9 import disposition (BDF10-38). |
| B08 | The registry binds the actual stage cases at M2 decomposition for P-B08-189-01, -190, -193, -202 and BD-237. Do not pre-wire candidate domain edges by a broad roster (L9-06). BD-235 keeps BD-097 as its direct prerequisite. Keep the discovery/deadline pairs, independent held-out and calibration producers, BD-204's candidate/owner decision boundary, and BD-234's separate audit/custody and later review scope. BD-948's independent BD-474 comparator and BD-197's installed renderer are live. BD-354 reads eligible BD-948 evidence only for the draft trial branch. §52.3 GATE-WORK-01 requires a class NOT-RUN record when its applicable input is absent, so a whole-bead blocking edge would be wrong. |
| B09 | Decide the M3 Gasday producer and M3–M6 suite children when their fixture rosters are frozen. At M4 bind BD-242's soil/CP overlay only after scope and rights admission, preserving the independent thermal path. At M6 bind BD-229's C4 to the C5/C6 witnesses when those children are defined. BD-026's served anchor is already reachable. Prior Assay, liquids, Alliance CAL, response-authority, storage and standing-watch rulings remain applicable. |
| B10 | P-B10-01–08 retain rule-9 coverage, the BD-256/258 fixture split, the BD-242/263 scoped response split, earlier gas and physics paths, and on-scope storage admission. No standing BD-262 dependency. P-B10-09–14 stay at milestone decomposition for the compiler, WorldChallenge, CAPX, upper-rung, release-engine and clearing children. P-B10-15–17 use neutral Manifold/Prover composition and the registered reads. Later public WorldChallenge surfaces and durable wrapper naming require the owner registry. Keep the existing pack-local D-16a and KILL-MEDIUM scope. |

## Graph health

- **Full live graph.** 362 beads, 1,555 blocking edges, zero cycles, one root (BD-001), no isolated
  beads and 17 leaves. Full JSONL articulation points are BD-050, BD-067 and BD-227. The leading exact
  betweenness bottlenecks are BD-204, BD-184, BD-206, BD-205 and BD-042. The longest path is 69 beads
  (68 edges), from BD-001 to BD-231. The full path, scores, leaves and checksum are in the [graph report](LEAD/graph.json).
- **Firewalls.** GATE-DLV-00 through -06 have respectively 124, 236, 285, 302, 312, 314 and 319
  transitive prerequisites. BD-107/184/204 exclude WP-06, WP-18, WP-28, BD-056/067/170 and M3 onward.
  WP-31 is absent from every delivery closure. M3–M6 each contain exactly BD-145/196/214 from WP-18
  and exclude WP-06, WP-28 and BD-056/067. BD-240 has 93 prerequisites and retains its independent
  Ratebase firewall. The BD-135 filing clock reaches BD-111 and BD-312, with BD-152 and BD-432
  reserved for the independent M1 acceptance path. [Full JSONL check](LEAD/graph_check.py)
- **Package coordination.** 61 slices and 249 projected edges excluding same-WP and WP-30 edges.
  The five coordination groups are M0 WP-05/07 and WP-09/11/12/15, M1 WP-02/03/04/12/14/15/16/17/19/20,
  M2 WP-20/21 and M3 WP-22/24.
- **BV scope.** All five requested robot views ran. This BV binary includes 256 task/epic beads and
  omits all 106 test issues. Its 874-edge view reports zero cycles and orphans. The one info alert is
  BD-001's blocking cascade. The robot plan lists one actionable and 255 blocked issues in this view.
  The robot suggestions give 30 label candidates and 20 keyword-based link candidates. The full JSONL
  check supplies the counts and bottleneck/path metrics for the entire export.
  [Insights](LEAD/bv-insights.json) · [Plan](LEAD/bv-plan.json) · [Suggestions](LEAD/bv-suggest.json) · [Alerts](LEAD/bv-alerts.json)
- **Priority.** BV reports ten high-confidence changes at 1.00, all downgrades. Retain BD-042 at P0
  (suggested P1) and BD-001/008/012/013/018/033/041/050/097 at P0 (suggested P2). They are M0
  foundation, capture or evidence work. Import priority follows milestone and lane. On the full
  graph there are no inversions, and all 139 M0, 110 M1
  and 49 M2 beads hold respectively P0, P1 and P2. [Priority suggestions](LEAD/bv-priority.json)

## Round comparison and batch verdicts

The required pre-pr6/live comparison shows 361 → 362 beads. BD-948 (fpl-bd-948-g6u0) is the sole new
bead and all previous beads remain. There are 15 added edges and one removed edge. Text changed on
262 existing work orders, with median 0.62% and mean 1.39% word-sequence change. The two changes above
10% are BD-817 (30.0%, 1,226 → 1,778 words) and BD-816 (20.4%, 1,504 → 1,990 words).
The additions reconcile to the notes as B02 three, B06 three, B07 two and B08 seven. The lead
removed the redundant M1 edge described above.

| Batch | Verdict | Main change in the batch report |
|---|---|---|
| B01 | material | Assay row, target-age endpoint, staged qualification and wording oracles |
| B02 | material | Testlog v1, staged capture/recipe proofs, three edges |
| B03 | material | Operative notice choice, stop ownership and archive/fixture checks |
| B04 | material | Acceptance and stop states, cut-bound log tests and corrected fixture dates |
| B05 | material | Independent retained/used controls, protected clocks and bounded capture/ordering cases |
| B06 | material | Close conditions, real-handler reach and gate records |
| B07 | material | Exact token comparisons, M1 toy evidence, two prerequisite changes |
| B08 | material | BD-948, seven prerequisites, independent filing and frozen AM-23/38 fixtures |
| B09 | material | Numerical fixtures, scoped witnesses and tariff fallback |
| B10 | material | Structural fixture, authority and claim-scope corrections |

## Rulings for the lead

- **BDF10-01:** Assign authored OPEN replay after BD-047. BD-421 already reaches BD-018/385 but does
  not reach BD-047. Decide the owner before adding the required path.
- **BDF10-13/14/15/17/18:** Register the KA-RB-02 M0 selectors, GATE-SYS-01 coverage selector and
  BD-095 reported-nowcast address. Resolve internal/public GATE-CORE-12 and CLI/transport GATE-VERBS-01
  selectors while keeping their current evidence classes.
- **BDF10-16:** Decide the canonical non-SYS forecast subject in §44.4 before writing T-1 filer fixtures.
- **BDF10-48:** Confirm the engineering-oracle diagnostic default and the required rights and authorization.
- **Bead ownership:** Decide BD-145's ask-filing writer and BD-127's proposed 601 sealed-law negative
  under the current registered surfaces. The generated hazard metadata must mirror the existing 221.
  See also the versioned oracle transcript requests in the [register](../../../review/R10-from-beads.md).

## Verification receipt

The required draft linter reports zero errors, 22 baseline warnings and 272 canonical refusals. The
checker reports 362/362 clean. The 22 saved bodies equal their live exported descriptions. A separate
snapshot comparison shows one title change (BD-069) and identical statuses, types, labels and priorities
for all 361 pre-existing beads. No new registry name was allocated. The binding file hashes match §0.8.

One read-only Git status command ran during initial intake before the brief's prohibition was read.
The subsequent integration used the allowed tools. Plan reassembly and the commit are lead actions.
