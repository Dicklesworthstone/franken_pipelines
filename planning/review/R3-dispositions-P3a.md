# Round 3 dispositions for P3a

Line numbers refer to the integrated Part. Two agree, one somewhat, and one LEAD-STATS. The four routed items are Gemini-family items.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R3-agy1-02 | agree | §13.8, l. 1088. The choked-flow limit and expansion factor use the same effective pressure-drop ratio, including fittings. | The Fisher sizing equations substitute `x_TP` in the expansion factor. At choke the substitution yields exactly 2/3. [Fisher Catalog 12 §2](https://documentation.emersonprocess.com/intradoc-cgi/groups/public/documents/catalog/cat12_s2.pdf) |
| R3-agy1-09 | somewhat | §13.10, l. 1146. §13.11, ll. 1198–1214. The transient copy in §13.4, ll. 911–918, now uses the same outer-area heat-transfer basis. | The steady gas balance retains elevation work when kinetic-energy change is negligible. NPSH uses absolute pressures and the existing REF-183/136 refusals. The exposed convection term applies to exposed spans. Partially covered pipe needs an in-domain boundary model because the geometry alone does not establish that air convection represents its boundary. |
| R3-agy1-12 | LEAD-STATS | §13.17, ll. 1385–1388, referred to the statistics lane. | Replacing the entrant-dependent correctly specified member changes the local statement of AM-33's panel rule. L3-01 reserves it. |
| R3-agy1-13 | agree | §11.15, l. 430, now points to the M1 PIR fixture and tolerance. §12.14, l. 820, points to the three registered leaf checks. Other copies in §12.8, ll. 656–657, §12.10, l. 771, and §12.15, ll. 829–830, also point to the registered checks and their dispositions. | C-23 and BD-167 own the PIR acceptance fixture. FINAL D-28 and §41.2 distinguish the -01 spike, -02 behaviour, and -03 contract checks and their failure dispositions. |

## Registry requests

None. The PIR alias, leaf gates and pressure refusals already exist.

## Cross-Part notes

- R3-agy1-02 and R3-agy1-09 also touch P9 E.3 and E.5. The thermal wall source in P9 E.1 was updated with §13.4. Part P9's dispositions record those changes.
- R3-agy1-12 also touches P3b §§15.6, 19.3 and 19.10. The statistics lane needs to reconcile the §§13.17, 15.6 and 19.10 ensemble statements with AM-33 and §31.3. The §19.3 `extsub` correction is independent.
- R3-agy1-13 also touches P3b, P3c, P7 and P9. P7 already has the M1 PIR alias and all three leaf checks. Retain their existing rows. The bare leaf ID in P9 A.6 was changed to the registered range.
- R3-cod3-18, a same-family Codex item routed to P9, also names §13.7. The owning LHV/HHV integral is now in §13.7, ll. 1048–1055, and its previous heat-rate shortcut in §14.8, l. 1640, points to that integral. The P9 disposition accounts for the item.

## Lines before → after

1,846 → 1,857 (+11, 0.60%). `plan_lint.py` exited 0 with zero errors.
