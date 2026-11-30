# Part VII — Open Questions Register (Fixture Excerpt)

### 54.2 The owner decision queue

Only the owner can close these by an `odr_`, sorted by `needed_by` then `id`.

<!-- generated: open queue:owner -->
| ID [aliases] | Question | Owner | Default until decided | Blocks | Needed by |
|---|---|---|---|---|---|
| OPEN-010 [OPEN-EBB-HARVEST] | EBB harvesting posture, collection rate, and archived history purchase terms | Owner | No collection, probes included; M0–M2 do not depend on the archive | GATE-DATA-04; GATE-DATA-05; GATE-SCHED-03 | 2026-12-07 |
| OPEN-001 [OPEN-FSIM-LICENSE] | Licence rider scope for executing or testing frankensim-, asupersync-, or fsqlite-derived code | Owner, on counsel's advice | No covered use by or for a Restricted Party without prior written permission | BD-001 covered work; GATE-FSIM-LEAF-01 | 2027-02-26 |
<!-- end generated -->

### 54.4 Section items and full OPEN map

The full OPEN map replays all authored rows from `open.toml` in declared ordinal order:

<!-- generated: open all -->
| ID | Question | Owner | Decided by | Default until decided | Needed by | Status |
|---|---|---|---|---|---|---|
| OPEN-010 | EBB harvesting posture, collection rate, and archived history purchase terms | Owner | Owner decision (odr_) | No collection, probes included; M0–M2 do not depend on the archive | 2026-12-07 | Open |
| OPEN-001 | Licence rider scope for executing or testing frankensim-, asupersync-, or fsqlite-derived code | Owner, on counsel's advice | Owner decision (odr_) | No covered use by or for a Restricted Party without prior written permission | 2027-02-26 | Open |
| OPEN-015 | Accept the §52.5 conflict resolutions C-32 and C-33 | Lead | One DEC- record per conflict | §52.3 is written to the recommendation | 2027-02-26 | Open |
| OPEN-CORE-3 | Which regulation anchors custody_transfer_certified? | §14 | A primary measurement rule, read | Flag kept false (D-02) | 2027-05-28 | Open |
| OPEN-CORE-13 | May any Live family release without a per-effect token, for example by standing approval? | Owner | Owner decision | Per-effect tokens only | 2028-11-30 | Open |
| OPEN-021 | The §40.4 example cited an undefined known-answer id | Lead, §12 | Check the portability example against §12 | Resolved: §40.4 cites KA-FLU-04 | 2026-11-28 | Resolved |
<!-- end generated -->

Postscript prose in §54 remains preserved byte-for-byte.
