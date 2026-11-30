## 0.8 Governance and L-MEANING fixture (missing §7.6 Parents line)

**L-MEANING dispositions [DESIGN; L6-01, L6-05, 2026-11-29] retain all six distinct meanings.**

| Pair or group | Disposition |
|---|---|
| `230` (parent) | Retain `209` as narrower child under `230`. |
| `203` (parent) | Retain `407`, `123`, `132` as narrower children under `203`. |
| `206` (parent) | Retain `241`, `404` as narrower children under `206`. |
| `207` (parent) | Retain `248` as narrower child under `207`. |
| `601` (parent) | Retain `630`, `650` as narrower children under `601`. |
| `138` and `605` | Keep both distinct: `138` is solver-side and `605` is episode-engine-side. |

### 7.6 Refusal codes

**Blocks and exits** [DESIGN]. **1xx** physics exit 3; **5xx** operational exit 5 (4 for 542); **6xx** gym exit 7; **7xx** commercial exit 3.

| Code | Names | Owner |
|---|---|---|
| 101 | `UnitMismatch` | §10.1 |
| 542 | `WriterDegraded` (exit 4) | §39.3 |
| 625 | `AdvisoryTrialProtocolUnregistered` (exit 7) | §36.8 |
| 704 | `NegotiatedFormulaUnauthorized` | §19.5 |
| 711 | `DecidableUndueDiscrimination` | §19.9 |
