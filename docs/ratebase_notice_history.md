# Historical KA-RB-02 multiplier replay

`fpline ratebase known-answer run KA-RB-02 --stage historical --as-of <anchor> --allow-older-cut`
replays the complete independently captured historical multiplier roster. It uses
the same governed notice, BLS, legal-authority and exact arithmetic paths as the
selected-year multiplier command. It accepts an optional `--oracle <sha256>` to
pin the installed roster. Years, roster members and expected numbers cannot be
supplied through this compute request.

The owner installs `notice_history_known_answers` in a
`fpline.filing-deployment/12` bundle. Each row contains a configured `reader` and
`captures`, produced by `NoticeHistoryKnownAnswer::capture_handles()` after
`NoticeHistoryKnownAnswer::from_captured(scope, &captured_manifest)`. One roster
is allowed per reader scope. Its capture must be independent of the calculation
operands and must have current typed-value and free-text grants. Installation
does not create source rights.

## Captured roster

The captured UTF-8 JSON document has exactly two top-level fields:
`schema: "fpline.notice-history/1"` and `cases`. The array must contain exactly
fourteen members:

- Ten `operative_or_reinstated` cases, one for every index year 2017 through 2026.
- Four `lower_regime` cases, one for every index year 2021 through 2024.

The same year's two regime members must identify distinct legal versions.
Array order has no meaning. The service orders results by year and regime and
never drops a failed, missing or incomplete member to improve the denominator.
One source document may supply multiple annual entries; each entry still binds
its own declared annual interpretation, effective interval and legal version.

Every member contains exactly these fields. Unknown fields are rejected.

| Fields | Required value |
|---|---|
| `index_year`, `regime` | Integer year and one of the two regime names above |
| `declaration_id`, `declaration_fingerprint` | Existing installed `NoticeInput` identifier and its exact lowercase BLAKE3 fingerprint |
| `replay_anchor`, `replay_anchor_digest` | Retained native anchor identifier and exact BLAKE3 digest; the anchor must be included in the requested outer cut |
| `selected_fact`, `accession`, `version` | Expected legal fact identifier, notice instrument identity and source version |
| `notice_sha256` | Exact SHA-256 of the selected notice source |
| `prior_monthly_sha256`, `recent_monthly_sha256` | Exact SHA-256 of each original BLS capture, including when both annual sets use one document |
| `prior_release_vintage`, `recent_release_vintage` | Expected original BLS release vintages |
| `series_id` | Notice-prescribed BLS series identifier |
| `annual_precision`, `decimal_places` | `published_figures` or `rounded_monthly_mean`, with integer precision from 0 through 12; unsupported precision cannot qualify by numerical coincidence |
| `prior_annual_exact`, `recent_annual_exact`, `signed_adjustment_exact` | Independently captured canonical reduced rational strings, such as `2577/10`, `1314/5` and `-11/2000` |
| `expected_millionths` | Positive canonical integer string for the independently published six-decimal multiplier; July 2026 is `"1014290"` |
| `effective_interval` | Exact half-open interval as two signed integer Unix seconds |

Digests must be canonical lowercase hexadecimal. Identity and vintage tokens are
bounded. The complete roster is bounded to 128 KiB. Independently freeze these
expectations from the notice record and the selected monthly captures before
running the comparison; do not generate expected values from a successful
candidate run.

## Cuts, visibility and results

The outer request anchor must contain the roster capture. Each member's
`replay_anchor` separately fixes the actual source and authority cut used for
that historical version. These are real retained anchors, including native
CELL-SRC, CELL-FIL and CELL-REG coordinates. A public notice date does not make a
later local capture operationally available at an earlier anchor. Old reads
also recheck current source permissions.

The service first authorizes the roster, then preflights every exact member
before opening any notice or BLS operand. A hidden, absent, replaced or
out-of-cut requirement returns an unavailable refusal without partial members,
counts or numbers. A fully visible reconstruction mismatch returns refusal 270
with all fourteen cases and their original denominator. Each case retains the
source hashes, monthly observations, raw and applied annual values, precision,
signed adjustment, selected legal version, native cuts and exact comparison
controls. Source quotations remain in the standard four-field `untrusted`
channel.

Successful output has `comparison_scope: "historical_notice_multipliers"` and
`full_multiplier_roster_complete: true`. This means all fourteen captured
identities were resolved. `conforms` separately requires every identity,
precision, input value and computed/published multiplier to match. The result
remains internal and `screen-only`; `known_answer_qualified`,
`multiplier_stage_qualified`, `movement_stage_qualified` and
`full_historical_suite_verified` remain false. Independent source review,
candidate and log bindings, movement evidence and eligible CELL-GATE records
are still required for qualification.

The service regression suite uses synthetic captures and actual source
acquisition, legal admission, durable deployment and restart paths. Those
fixtures test behavior and supply no official notice or gate evidence.
