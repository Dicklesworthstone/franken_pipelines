# Run 20261127T235105Z: state

**Phase reached: `final`.**

## Audit merge, synthesis and final snapshot (2026-11-28)

- **Audit coverage.** All 129 claims have exactly one audit record, in batches B1–B6 under auditors `auditor-A1` to `auditor-A6`. No record is missing, duplicated or orphaned. No auditor matches any author role or assignment, including merged provenance.
- **Outcomes.** 72 VERIFIED, 54 PARTIALLY_SUPPORTED, 3 HYPOTHESIS (C007, C081, C123), 0 REJECTED, DUPLICATE, NON_MATERIAL or SUPERSEDED.
- **Merge (Prompt 5).** The merge script is `repro/merge-synthesis/scripts/merge_audits.py`. It wrote `MOR_CLAIMS.next.jsonl`; `--phase audited --claims-file` gave 0 errors and 0 warnings; the file was renamed over the canonical ledger with `mv`; re-validation gave 0/0.
  - **Folded.** status, statement (from corrected_statement), auditor, audit_record_refs, evidence_refs (the E-ids the auditor inspected), independence_groups (from independence_assessment), alternative_or_defeater_check and uncertainty.
  - **Added.** `audit_evidence_inspected`, `audit_execution_performed`, `audit_decision_impact`, `audit_timestamp_utc`. `resolution_or_reversal` now holds the pre-audit reversal condition plus the audit resolution.
  - **Preserved.** The pre-audit values, as `pre_audit_*`.
- **Second validated rename.** `plan_text_must_assert` became `pre_audit_plan_text_must_assert` on 47 claims, because C013's and C093's items contradict their audited statements. Validation gave 0/0 before and after the `mv`.
- **Conflict screen (Prompt 6).** No genuine conflict, so Prompt 7 was not needed. The candidates and their classes are listed in the report's method note.
- **Tail screen (Prompt 8).** Admitted C123 (H001) and C081 (H002). C007 was rejected as a tail hypothesis and routed to pivotal unknowns.
- **Report (Prompt 9).** `planning/mor/MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`. Every claim it cites resolves in the ledger with a matching status, and every E-id resolves in the case file.
- **Final snapshot.** The three artifacts were copied into `final/` and their SHA-256 hashes match the root files. `--phase final` gave 0 errors and 0 warnings.
- **MOR_CASE.md is unchanged.** Its "not yet independently re-read" labels on E076–E126 reflect the state at case build. The re-reads are in `audit/`.

**Next object-level actions (not done here)**

- **SYN-01 needs independent audit.** It is a synthesis-created amendment: the F2 promotion threshold should state Δt and Δx as well as the core count. It is not in the canonical ledger.
- **Owner questions are open.** C003, C019, C024, C040, C061 and C082.
- **Counsel questions are open.** C041, C125, C126 and C127.

**Integrity incidents:** none. A shell-safety hook blocked two commands, one for a dynamic redirect path and one for a heredoc it misparsed. Both were rerun with literal paths or a script file. Nothing was deleted.

## Normalization record (phase `normalized`, preserved)

The candidate ledger is at `planning/mor/MOR_CLAIMS.jsonl`. It has 129 claims, C001–C129.

`validate_mor_run.py --phase normalized` gave 0 errors and 0 warnings twice: once against `MOR_CLAIMS.next.jsonl` and again after the move.

The normalizer assigned no truth status. Every claim is `AUDIT_PENDING`. There are no preliminary DUPLICATE, NON_MATERIAL or SUPERSEDED dispositions, because every semantic duplicate was merged into a single claim instead.

## Counts

**By claim_type**

| claim_type | count |
|---|---:|
| deductive | 37 |
| design_option | 30 |
| observation | 29 |
| question | 13 |
| recommendation | 13 |
| causal | 5 |
| forecast | 2 |
| **total** | **129** |

**By status**

| status | count |
|---|---:|
| AUDIT_PENDING | 129 |

**By novelty_class**

| novelty_class | count |
|---|---:|
| NOVEL | 71 |
| ELABORATED_KNOWN | 55 |
| CONFIRMED_KNOWN | 3 |
| UNASSESSED | 0 |

**Other counts**

- 19 claims carry more than one source id.
- 47 claims carry the optional `plan_text_must_assert` field.

## New evidence ids

There are 51 new ids, E076–E126, in MOR_CASE.md under `## Evidence Index — additions from run 20261127T235105Z raw passes`. Each row is marked "as reported by `<assignment>`; not yet independently re-read".

- E076–E079
- E080–E089
- E090–E099
- E100–E109
- E110–E119
- E120–E126

**Validator workaround.** `validate_mor_run.py` collects E-ids only under a heading whose text is exactly "Evidence Index". Any other heading resets that scope. The mandated additions heading alone would therefore hide E076+ from the validator. For this reason the table sits under a `### Evidence Index` sub-heading inside the new section, and a note in the section says so. No other part of MOR_CASE.md was edited.

## Suggested audit batches (by evidence locality)

| Batch | Locality | Claim ids | n |
|---|---|---|---:|
| B1 | gym / scoring (fmine-gen code E078/E092, refining R4 §6 E072, value capture) | C005, C016, C017, C021, C027–C039, C043–C048, C051–C053 | 26 |
| B2 | physics / scale (fs-gas source E093/E094, Fermi scripts E098, fidelity) | C006, C007, C014, C015, C054–C065 | 16 |
| B3 | commercial / regulatory (eCFR Title 18 E099/E077, FR 809 E100, USC E091; SoC) | C004, C040–C042, C066–C083 | 22 |
| B4 | wedge / data (PUDL E103, CER E102, P04 scripts E104, [S] searches E106–E109, DR) | C008, C009, C018–C020, C025, C026, C084–C096 | 20 |
| B5 | substrate (closure walk E110, manifests E080/E081/E114–E120, LICENSE E084, FA) | C010–C013, C022–C024, C097–C115 | 26 |
| B6 | authority / safety (49 CFR via E076/E121, MP/FSS/alignment E085/E123/E124) | C001–C003, C049, C050, C116–C129 | 19 |

Batch B6 includes one gym-reward claim, C123. It sits there because its evidence is the same 192.933 text as C121–C122.

## Normalization notes for auditors

**Ordering**

- C-ids follow raw source order: P00 first, then P01–P06, each in file order.
- A merged claim sits at the position of its first listed source.
- The first listed source is the pass that contributes the claim's main content. In C029, C042 and C093, P00 contributed only a "plan must assert" item, so the P00 id is listed second.

**Merges** (cross-pass duplicates; every source id and independence group is kept)

| Claim | Merged sources |
|---|---|
| C002 | P00-C2 + P06-C3 (the path) |
| C003 | P00-C3 + P03-C17(a) + P06-C10 |
| C004 | P00-C4 + P01-C8 + P06-C8 |
| C005 | P00-C5 + P03-C15 |
| C011 | P00-C10 + P05-C5 |
| C013 | P00-C10 + P05-C2 |
| C016 | P00-C12 + P01-C1 |
| C019 | P00-C14 + P04-C11 |
| C021 | P00-C16 + P04-C10 |
| C023 | P00-C18 + P05-C13 |
| C024 | P00-C18 + P04-C11 + P05-C13 |
| C026 | P00-C20 + P04-C6 |
| C029 | P01-C2 + P00-C12 |
| C041 | P01-C8 + P03-C17(b) + P06-C11(c) + P06-C8 |
| C042 | P01-C8 + P06-C8 + P00-C4 |
| C049 | P01-C12 + P06-C2 |
| C074 | P03-C8 + P06-C8 |
| C093 | P04-C9 + P00-C7 |

**Splits.** Bundled raw claims were split into atomic claims, and every split part keeps the raw id. Examples:

- P05-C4, C7, C12 and C14, which were typed "observation + deductive/recommendation";
- P04-C6 and C12;
- P06-C7 and C11;
- P03-C17(c), which became C082;
- P01-C1, C3–C7, C11 and C12.

**Synthetic source ids.** Three raw sections have no provisional id. They are ledgered under these labels:

| Label | Claim |
|---|---|
| `P01-H-gym-incentives-GAMING-PATHS` | C052 |
| `P01-H-gym-incentives-COMPETENT-NULL` | C053 |
| `P03-B6-commercial-transfer-DEPENDENCY-TRACE` | C083 |

**Folded content** (not separately ledgered)

- P00 decision-model tables F1–F14 and U1–U7. They map into existing claims or restate case A-02–A-04 and E031.
- The P01 actors table.
- The P02 parameter tables and null summary.
- The P05 null-check list, whose seven points are C097–C115.
- The P06 premises P1–P7 and R1–R12, which are mapped to E-ids in the claims' inference text.
- The P06 derived mode table, embedded in C117.
- P04-C12 cruxes 1, 3 and 6, folded into the resolution text of C084, C090 and C085 respectively. Cruxes 2, 4 and 5 are C094–C096.

**Supporting references.** All raw supporting references were mapped to canonical C-ids; none was dropped. C020 (P00-C15) and C062 (P02-C9) list no raw supporting claims, and their inference text says so.

**`plan_text_must_assert`.** Each raw "plan must assert" item is carried in this optional field. None is a separate recommendation claim.

**Flags for audit.** These are recorded in the claims' inference text. They are not resolved here.

- C066 (P03-C1): the summary sentence says "seven transfer … three break", but its table has four rows with breakpoint "none". The counts should be reconciled.
- C075 (P03-C9): cites counsel question "C15", which is C17(b) in P03's own numbering.
- C124 (P06-C9): its cheapest prototype names Northern Border. C084 (P04-C1) reports that NBPL's free daily boundary now covers only 13–22% of receipts.

**Next phase (as of normalization; now complete).** Audit, by batch. At normalization, `auditor` was null and `audit_record_refs` was empty on every claim. Both are now filled; see the top section.
