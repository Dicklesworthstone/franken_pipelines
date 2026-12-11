# Captured annual index comparisons

`ratebase known-answer run KA-RB-02 --stage movements` compares the installed source-backed
ceiling and PCT declarations for one index year with a separately captured
expected cohort. It uses the existing notice, BLS, tariff, legal-selection and
Page 700 resolvers. Request callers select the year, reference pin and retained
anchor; they cannot supply expected results or replacement calculation inputs.

```sh
fpline ratebase known-answer run KA-RB-02 \
  --stage movements \
  --index-year 2026 \
  --oracle "$INDEPENDENT_ORACLE_SHA256" \
  --as-of "$RETAINED_ANCHOR" \
  --allow-older-cut
```

Without `--stage movements`, KA-RB-02 keeps its existing
[notice multiplier comparison](source-notice-comparison.md) behavior. The
explicit `--stage multipliers` selects that same notice workflow; its `--oracle`
selector names a notice declaration instead of an oracle hash.

For `--stage movements`, the optional `--oracle` must match the installed capture's SHA-256. Omitting it
selects the unique owner-installed comparison for the reader's original scope
and index year. Use each movement's actual effective index year: an August 2025
movement must retain its 2025 factor when assessed alongside later work.

## Prepare the sources and expected cohort

First construct and install the existing
[movement ceiling](source-movement-ceiling.md) and
[PCT](source-pct-screen.md) declarations. Retain their original source captures,
legal authority, interpretation cuts and declaration fingerprints. A comparison
cohort covers **all** installed declarations for the same reader scope and
index year. Missing, extra or differently pinned declarations cannot be hidden
by comparing a convenient subset.

Capture an independently authored UTF-8 JSON document with schema
`fpline.index.oracle/1`. It has exactly four top-level fields:

| Field | Meaning |
|---|---|
| `schema` | `fpline.index.oracle/1`. |
| `index_year` | JSON integer matching the installed comparison year. |
| `ceilings` | Expected ceiling rows, at most 64. |
| `pcts` | Expected PCT rows, at most 64. |

Either array may be empty, but their combined cohort must be nonempty. Duplicate
declaration identities are rejected. Each ceiling row contains:

| Field | Meaning |
|---|---|
| `declaration_id` | Exact installed ceiling declaration identity. |
| `declaration_fingerprint` | Fingerprint of that complete source declaration. |
| `selected_notice_fact` | Expected selected legal notice fact. |
| `published_millionths` | Exact six-place published index factor in millionths. |
| `prior_ceiling_units` | Prior ceiling, kept separate from the prior filed rate. |
| `prior_filed_rate_units` | Prior filed rate. |
| `proposed_rate_units` | Proposed rate, or `null` when absent. |
| `ceiling_lower_units` | Expected lower result of ceiling rounding. |
| `ceiling_upper_units` | Expected upper result of ceiling rounding. |
| `comparison` | `within_ceiling`, `above_ceiling`, or `rounding_tie`. |
| `change` | `increase`, `unchanged`, `decrease_required`, `decrease_filed`, or `undecidable`. |

Price fields use `CeilingCents::units()`: one unit is **0.0001 USD/bbl**, or
**0.01 cent/bbl**. Integers use canonical decimal strings; values must preserve
their actual price roles. A rounding tie retains both bounds.
Ceiling rows require an indexed prior-ceiling seed and a selected notice.
Initial-base and changed-basis declarations remain available through the
movement-ceiling workflow; this annual comparator does not invent missing
prior rates or factors for them.

Each PCT row contains `declaration_id`, `declaration_fingerprint`,
`gap_pp_exact` and `disposition`. The signed gap is a reduced exact fraction
`numerator/denominator` in percentage points. A missing operand is unavailable;
it does not become an expected zero. A fully sourced exact threshold tie can
be compared with its explicit `undecidable` disposition. The other supported
PCT dispositions are `below_threshold` and `above_threshold`.

Expected values must be frozen independently of the candidate calculation.
Do not generate or refresh the expected oracle from a run being evaluated.
Source declaration fingerprints identify inputs and do not certify expected
results. Retain the oracle after the referenced declarations have their fixed
original identities, avoiding a circular anchor-to-oracle identity.

## Install the retained comparison

Embedded owners construct:

```rust
let comparison = IndexKnownAnswer::from_captured(scope, index_year, &oracle_capture)?;
let captures = comparison.capture_handles()?;
let reads = reads.with_index_known_answers(vec![comparison])?;
```

Standalone deployments use `fpline.filing-deployment/11`. Keep all fields from
version 10, including `notice_inputs`, and add `index_known_answers`. Each entry contains `reader`,
`index_year`, and the `captures` value returned above. The `reader` names a
configured principal. Two principals sharing an original scope cannot install
different comparison captures for that scope and year. Advance `policy.epoch`
when installing or changing these declarations; the authorization fence includes
their complete retained handles.

Installation grants no source permission. The oracle and every constituent
source must be available at the requested retained anchor and permitted under
the daemon's current disclosure policy. Historical replay does not revive an
expired or revoked grant. A hidden or unavailable constituent suppresses the
whole comparison's source-dependent data.

## Interpret the result

The response identifies `KA-RB-02`, the year and captured oracle, and reports
`comparison_scope = declared_annual_cohort`. It compares declaration identity
before numeric results. Authorized numeric mismatches retain their expected
and actual evidence so the difference can be inspected; a partially resolved
cohort cannot conform. Ceiling and PCT evidence retain their separate source
lineage and actual dispositions.

`conforms` describes equality with the installed reference cohort. A correctly
reproduced above-ceiling finding, above-threshold PCT result or bounded rounding
tie can conform to that reference. It does not establish tariff compliance.
The command writes no ledger records or CAS artifacts.

Both `known_answer_qualified` and `full_historical_suite_verified` remain false.
The fourteen-version notice history, full official SFPP/Epping coverage,
changed-base and decrease cases, independent witness receipts and gate admission
remain separate requirements of BD-078/079. This annual comparison does not
substitute synthetic test fixtures or a selected cohort for that evidence.
