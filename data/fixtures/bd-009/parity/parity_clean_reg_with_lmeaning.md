# Parity Clean Registry Fixture

Lead ruling: exit code 7 for 6xx.

### 1.1 Families

| Family | Meaning |
|---|---|
| 1xx (3) | Physics and units |
| 5xx (5) | Substrate and operational |
| 6xx (7) | Gym and sealed scorer |
| 7xx (3) | Ratebase, tariff, market |

### 1.3 Canonical refusal table

<!-- registry:refusals -->
| Code | Family | Name | Meaning | Owner |
|---|---|---|---|---|
| FPLINE-REF-101 | 1xx | UnitMismatch | Unit dimensions do not match. | §10.1 |
| FPLINE-REF-542 | 5xx | WriterDegraded | WAL writer degraded (exit 4). | §39.3 |
| FPLINE-REF-625 | 6xx | AdvisoryTrialProtocolUnregistered | Advisory trial protocol unregistered (exit 7). | §36.8 |
| FPLINE-REF-704 | 7xx | NegotiatedFormulaUnauthorized | Negotiated rate formula unauthorized. | §19.5 |
| FPLINE-REF-711 | 7xx | DecidableUndueDiscrimination | Undue discrimination condition triggered. | §19.9 |

### 1.6 Exit exceptions
- Exit 4: 542.

### 1.6 L-MEANING Same-meaning pairs
- 209 IntradayCap ⊂ 230 EvidenceCeilingExceeded;
- 203 OutsideValidity ⊃ 407 OutsideValidityCard, 123, 132;
- 206 Stale ⊃ 241 StaleSource, 404 StaleAsCurrent;
- 207 Conflicted ⊃ 248 ConflictedLinkJoin;
- 601 SealedTruthAccess ⊃ 630, 650;
- 138 MidEpisodeWorldChange ~ 605 MidEpisodeEngineChange (domain-side and gym-side of one rule; keep both)
