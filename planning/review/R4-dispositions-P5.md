# Round 4 dispositions · P5

Line references use the resulting Part. R4-cod2-03 is same-family under L3-04. The other items are cross-family.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R4-agy1-01 | agree | §44.3 L1468, L1503 and L1506 plus §44.4 L1577 bind the authenticated caller's step and the Gym continuation to §30.7. | D-05 and INV-SUB-32 preclude a shared caller queue. Per-principal submission, opaque pending status and one durable decision-point cut preserve the walled execution path. |
| R4-agy1-02 | agree | §44.3 L1505 and L1511–1515 include visible Gym `Held` effects and an eligible interactive rejection of `InfoRequested`. §44.4 L1578–1582 carries the existing separate review keys. | §6.4 owns the transitions. The same `eff_` can have a question and an eligible rejection with distinct dispositions. Gym holds stay within the sealed authority path. |
| R4-agy1-03 | agree | §44.3 L1431–1432 and L1454 and §44.4 L1550–1558 and L1574 bind a new repair generation to an eligible recorded prior outcome. | A same-key replay recovers its attempt. A fresh eligible probe preserves the business key and dispatch identity and compares the active repair and effect before admission. Terminal outcomes remain replayable. |
| R4-agy1-04 | agree | §39.7 L456–458, §44.3 L1421–1424 and L1469–1470, and §44.4 L1535–1536 and L1563–1571 separate clocks, families, modes and authorized actions. | D-01 and §28 distinguish a draft, a permitted advisory or simulated submission, and evidence of an actual filing. ShadowOperator historical evidence confers no mint or dispatch capability. |
| R4-agy1-07 | agree | §44.3 L1420–1424 and L1465 and §44.4 L1576 register §19.10's stage-qualified `ratecase` subjects. | The §6.4 receipt rule protects each completed stage. A distinct subject lets the next registered docket action coexist on the same case. |
| R4-agy1-08 | agree | §44.3 L1466 and §44.4 L1576–1577 use §19.3's agreement base and production-month PPA compensation slots. | A new correction-vintage subject preserves the original receipt and agreement history under §6.4, §9.5 and INV-FA-09. |
| R4-agy1-09 | agree | §44.2 L1358–1361 and L1382–1392 and §44.5 L1588–1593 give both `fix` and `next_actions` one typed schema, with authorized routing, key and context bindings. | D-31 requires consistent surfaces. A callable write needs reproducible identity and arguments. A wait or terminal action carries its reason separately from an eligible callable status read. |
| R4-agy1-11 | somewhat | §44.3 L1419–1432, L1453 and L1505 and §44.4 L1541–1545 generate shared write options and bind the owning prepare route. CLI takes a JSON workflow-origin object rather than the proposed colon-delimited syntax. | §5.3 and §6.4 require the same structured origin and open-question bindings on CLI and MCP. JSON avoids a second grammar for an occurrence or step id. A workflow-owned write requires its origin. |
| R4-agy1-13 | somewhat | §44.3 L1406–1408 and L1475–1479 fence reserved writes and point to the Survey owners. §44.4 L1546–1550 aligns the replay tag and §44.5 L1593–1596 applies the dispatch guard. The replay tag applies to accepted keyed requests. | The service, intake and roster principals own the actual writes. Source check can compute in GSL under §47.3 admission. A blanket exit 0 on any repeated request would obscure refusals, so the original typed outcome is preserved. |
| R4-agy1-14 | agree | §44.3 L1413 covers unserved verb or mode options while deferring specific interactive refusals to the rows and §7.6. | The release docket and Survey already use 305 for mode mismatch. ADR-LEAD-05 remains in force, and the interactive surface retains its registered 309 cases. |
| R4-cod2-03 **(same-family)** | agree | §44.2 L1382–1392, §44.3 L1495–1518, §44.5 L1590–1596 and §44.7 L1662 give ready record and reviewer handoffs bound authorized actions. | Independently checked §5.3's first eligible write boundary, D-01's separate approval authority and §45.6's interactive session checks. A ready WF-01 report can be submitted from its continuation. A fresh read in the reviewer's own session binds the current digest and admin action. |

## Registry requests

- Allocate `OB-FILING-DRAFT` and `OB-FILING-ACT` in the existing obligations register. Retain `OB-FILING` for
  observation and ingest. Register `KEY-FILING-DRAFT` (`filing_draft`), `EFFECT-FILE-SUBMIT` (`filing_submit`)
  and `KEY-FILING-ACT` (`filing_act`) in §44.4's effect and operation families. The existing Stamp and generic
  prepare verbs carry these schemas. Keep the `FilingOfficer` role, existing record prefixes and mode-specific
  evidence selectors.
- Update the existing key and verb schemas for stage-qualified `ratecase`, the `EFFECT-TRF-BILL` adjustment
  subject, per-principal `gym` step and eligible `KEY-RECONCILE` retries. Generate the shared write fields once
  in CLI and MCP schemas and align the examples and the typed FMT-ENV-1 actions.
- Sync 305 and 309's existing wording, Survey's GSL check and reserved write capability rows, and the accepted
  keyed replay tag. Add the current §44.3 mode and routing metadata to the generated surfaces.
- No new verb word, record prefix, refusal number, gate, OPEN or bead requested.

## Cross-Part notes

- **P4 §§30.7, 30.9, 32.6 and P7 §52.3.** P4 owns the barrier, frozen principal order, independent visible
  collection boundary and lane-local rendering. Exercise matching replay and timeout paths in the existing Gym
  resume and wall fixtures. GATE-ROBOT-02 should consume the bound Gym step instead of repeatedly reading status.
- **P2 §§6.4, 6.6, 6.12 and 7.6.** P2 owns review and repair lifecycle edges, required roles, typed successor
  answers and refusal definitions. Exercise the first nonterminal reconcile probe, its exact replay, a later
  successful probe on the same delivery, and a terminal replay. Preserve the original dispatch identity.
- **P1 §§3 and 5.3, P3b §§19.3 and 19.10 and P3d §28.9.** Cards bind the owning stage, eligible correction or
  finalized filing draft, and their workflow origins. Recipes stop at the first write. In Gym and Live, release
  stays on its mode-specific path. The P3b and P3d domain changes are integrated.
- **P6 §§47.3, 47.11–47.12 and 50.10.** Mirror the registered check mode and refusals, non-agent harvest, raw
  registration and roster roles, and the separately eligible roster read where repeated.
- **P7 §52.3 and P8's existing workflow, billing and transport producers.** Test actual returned record and
  status invocations, the Live reviewer's separate docket read, cross-cluster key and origin preservation, and
  stage-specific filing evidence. Synchronize KA-TRF-01, INT-FMCP-001, GATE-VERBS-01, GATE-WF-01 and
  GATE-ROBOT-02 with the existing producing stages. The gate register and bead edits belong to the sync pass.

## Lines before → after

1,777 → 1,816. Part lint reported 0 errors and 227 warnings. **9 agree, 2 somewhat**.
