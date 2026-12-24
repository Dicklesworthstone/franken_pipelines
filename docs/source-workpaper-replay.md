# Captured RM26-6 workpaper replay

`ratebase known-answer run KA-RB-01` recomputes the proposed or final RM26-6
Kahn workpaper from owner-admitted extracted cells. It compares the result with
separately captured expectations, using the existing exact operand and cohort
checks before numerical acceptance. The command is read-only.

```sh
fpline ratebase known-answer run KA-RB-01 --oracle nopr
fpline ratebase known-answer run KA-RB-01 --oracle final
fpline ratebase known-answer run KA-RB-01 --oracle final \
  --as-of "$RETAINED_ANCHOR" --allow-older-cut
```

The authenticated reader selects an installed review. RPC operands, source pins,
replacement tolerances, pagination flags and index-year overrides are refused.
The service always reports `known_answer_qualified: false` and
`physical_workbook_verified: false`. A matching calculation does not establish
physical XLSX extraction correctness, independent filing lineage or a CELL-GATE
qualification receipt.

## Install five captured sources

The service owner supplies five distinct governed captures in the same world:

| Capture | Required content |
|---|---|
| `workbook` | The original workbook bytes. Both the retained SHA-256 and BLAKE3 identity are checked. |
| `mapping` | A reviewed `fpline.rm26-cell-map/1` document, with the admission extension below. It names every eligible operand, retained CID, PPI cell and percentile cell. |
| `report` | The corresponding `fpline.rm26-extracted-cells/1` report, including exact raw tokens, locators, formula evidence, source SHA-256 and map SHA-256. |
| `tolerance` | A `fpline.rm26-tolerance/1` declaration with a registry ID and exact absolute error in percentage points. |
| `oracle` | A separately authored `fpline.rm26-oracle/1` declaration containing expected exact operands, eligible and retained CIDs, and the unrounded answer. |

The existing `crates/fpline-ratebase/tools/read_rm26_workpaper.py` extractor can
produce the report from a reviewed cell map and source-owner acquisition receipt.
It preserves raw cell values. The service verifies the captured report's hashes
and map coordinates; it does not open the XLSX package and independently extract
those values. Keep the physical extraction review and its evidence separate.

Before extraction, the cell map must include an `admission` object containing
`vintage`, `publication`, `barrel_mile_basis`, `declared_cids`, and `exclusions`.
`publication` is a supported `[earliest_unix_seconds, latest_unix_seconds]`
interval. The basis declares `id`, `liquid`, and the source `reference`;
supported liquid bases are `gsv60f`, `nsv60f`, `gsv15c`, `nsv15c`, and `observed`.
It is bound to the mapping capture's governed source address. Each exclusion
contains a located `cid` and located `reason`, each with `sheet`, `cell`, and
`value`. The complete declared cohort includes eligible and excluded CIDs.
No source time, basis or missing exclusion is inferred by the service.

Include the reviewed `answer_unit` (`fraction` or `percentage_points`) and
`ppi_series` locator. To obtain an agreeing captured replay, include each
eligible row's `growth` cell and percentile formulas referencing the complete
eligible growth range. Missing or mismatched percentile populations remain
explicit comparison failures even when the final displayed number matches.

### Check a saved extraction against the workbook

Start with the admitted local XLSX, its acquisition receipt and the independently
reviewed map. The receipt contains `accession`, `docket`, `availability`, `file_name`,
`byte_size` and `sha256`. Obtain the lowercase SHA-256 pins from the original
review. A replacement report must retain its own identity.

```sh
python3 -I -B crates/fpline-ratebase/tools/read_rm26_workpaper.py \
    "$WORKBOOK" "$RECEIPT" "$CELL_MAP" --map-sha256 "$MAP_SHA256" \
    --verify-report "$SAVED_REPORT" --report-sha256 "$REPORT_SHA256"
```

This reads the original package again and compares each saved locator, raw
token, formula and cached value. Row ordering may differ. Reusing one endpoint
cell for two operands fails review even if their amounts agree. Every declared
CID must occur exactly once as eligible or excluded. This mode requires
workbook cells for both the excluded CID and the reason. An exclusion supported
only by an external note cannot pass this physical check.

To also compare the exact attachment, add `--file-list "$LISTING"` and
`--file-list-sha256 "$LISTING_SHA256"`. The receipt must include `file_id`.
The saved listing must bind the same accession and docket to a unique public
entry with the expected name, byte count and file ID. Either form is accepted:
the raw body of `/eLibraryWebAPI/api/File/GetFileListFromP8/{accession}`
(`DataList` rows keyed `ID`, `Orig_File_Name`, `File_Size_Num`,
`Availability_Mode` and `Accession_Number`, with an empty `ErrorList`), or a
normalized `{accession, docket, files}` listing. The live body carries no
docket, so every row must name the receipt's accession and the receipt must
name RM26-6-000. The BD-232 example listings are synthetic and cannot supply
that evidence.

Success prints a short JSON comparison with the checked hashes, cohort counts
and `known_answer_qualified: false`. A null `file_list_sha256` means the listing
was not checked. Failure exits 2 with the reason on stderr and no partial
result on stdout. All inputs stay unchanged. Omit both report options for
the original extraction command, which writes the full report to stdout.

This check uses the same byte reader as extraction. Independent review,
source authorization and the candidate calculation remain separate.

### Bind the tolerance and oracle

The tolerance document has exactly these fields:

```json
{
  "schema": "fpline.rm26-tolerance/1",
  "id": "rm26.d11.pp",
  "unit": "percentage_points",
  "absolute": "1/1000000000"
}
```

The example is a schema illustration, not an admitted registry record. An owner
must supply the actual captured tolerance authority. Its absolute tolerance may
be stricter, but cannot exceed one billionth of a percentage point.

The oracle document contains `schema`, `id`, `accession`, `workbook_sha256`,
`mapping_sha256`, `report_sha256`, `tolerance_sha256`, `expected_pp`,
`answer_worksheet`, `answer_cell`, `ppi_base`, `ppi_end`, `rows`, and
`retained_cids`. Every row has `cid`, `base_cost`, `end_cost`,
`base_barrel_miles`, and `end_barrel_miles`. All numeric expectations use exact
canonical reduced `numerator/denominator` strings, including integer values
such as `1/1`. Decimal or floating-point approximations are rejected.

| Review | Accession | Eligible / retained | Answer locator | Expected percentage points |
|---|---|---|---|---|
| `nopr` | `20251120-3018` | 196 / 156 | `Exhibit 1!C11` | `-88955878039/62500000000` |
| `final` | `20260424-4000` | 195 / 155 | `Exh1!D12` | `-547985307557/1000000000000` |

Expected operands and cohort identities must come from the independent source
review. Copying them from the candidate calculation does not provide an
independent comparison.

## Recalculate from the original cells

Run the following from the repository root with authorized local files.
Supply the oracle SHA-256 from independent review. That oracle pins the
workbook, map, saved report and tolerance. Use `--review final` with the
corresponding final files to check the other accession.

```sh
python3 -I -B crates/fpline-coupon/tools/replay_rm26.py \
    --review nopr --workbook "$WORKBOOK" --receipt "$RECEIPT" \
    --mapping "$CELL_MAP" --report "$SAVED_REPORT" --tolerance "$TOLERANCE" \
    --oracle "$ORACLE" --oracle-sha256 "$ORACLE_SHA256"
```

This repeats the physical cell comparison above. Run the separate file-list
check when reviewing the acquisition. Both percentile formulas must specify
literal type-7 ranges covering all eligible growth cells. The command compares
each endpoint and PPI value with the oracle, then recomputes growth from the
endpoints. It uses exact fractions for ranking, inclusive trimming, the full
median and the two means. The existing Python reference takes each fifth root
separately at 100-digit precision. The JSON output distinguishes the diagnostic
band median, calculated differential, workbook answer and signed residuals.
The saved cell and recalculation must both meet the unrounded tolerance and
match the displayed hundredths. A refusal exits 2 with no partial JSON.

To check a saved CLI result as well, append all three options to the same command.

```sh
    --answer "$SAVED_RESULT" --binding "$CAPTURE_HANDLES" --anchor "$SERVED_ANCHOR"
```

Use a single JSON result envelope and the original `captures` object described
below. Supply the read anchor independently. The original decision cut comes
from the handles and may predate that read. The checker compares those pins,
source references, row identities, located tokens and exact binary64 residuals
against the selected material. A mismatch fails even if the display agrees.

Keep inputs and output in the authorized review environment. The checker
does not authenticate a saved envelope, replay CAS history, issue an oracle
seal, or prove independent filing lineage. A workbook by itself leaves the
BLS comparison unavailable and `known_answer_qualified` stays false. Only the optional
comparison sets `saved_answer_checked` to true.

## Inspect a BLS calendar year

For an authorized, saved BLS API v1 JSON response, the existing M0 filing
writer can ingest a selected series and calendar year. This command writes
to the connected daemon. Use the reviewed response digest, an authenticated
filing writer and a distinct idempotency key per selection.

```sh
fpline filing ingest --record-kind bls --raw-json-file "$BLS_RESPONSE" \
    --expected-sha256 "$BLS_SHA256" --series-id "$SERIES" --year "$YEAR" \
    --idempotency-key "$FILING_KEY"
```

The response gives the exact unrounded `raw_monthly_mean_exact` as a reduced
fraction. The twelve observations retain their original tokens, locators and
preliminary markers. The reader excludes M13, rejects missing or duplicate
months and requires a positive decimal for each ordinary month before writing.
An unmarked month carries no claim of finality.

This diagnostic lets a reviewer compare calendar years from the same response
without fetching the latest series. Ingesting bytes cannot establish a release
vintage. A historical replay still needs the independent publication and
availability evidence for that release. The notice's published annual figures
retain their own precision and the workbook continues to use its own PPI cells.

## Freeze the original binding

After acquisition and material authorization, retain an anchor containing all
five captures and their material audit references. Its `QueryCut.sequence`
must be that anchor's **CELL-SRC** head. The reader's original decision scope
remains **CELL-FIL**. The cut time must cover all acquisition and authorization
availability and be supported by the original anchor.

`WorkpaperKnownAnswer::binding_pins` validates the five captures and independently
supplied expectations, returning the workpaper identity and oracle identity for
owner review. It performs no Kahn calculation. Freeze those reviewed pins and
pass them, the original cut, scope, review and five `CapturedBytes` values to
`WorkpaperKnownAnswer::from_captured`.

Both pins are outside the captured oracle bytes. This avoids a circular hash:
the original anchor already commits the oracle capture, while the workpaper
identity includes that anchor. Runtime reads use the installed pins unchanged.

For an embedded service, install the resulting value with
`FilingReadConfig::with_workpaper_inputs`. For a standalone daemon, use
[`fpline.filing-deployment/9`](filing-deployment-config.md) and add one row per
review to `workpaper_inputs`:

```text
{ "reader": <configured authenticated principal>,
  "oracle": "nopr" or "final",
  "captures": <WorkpaperKnownAnswer::capture_handles() object> }
```

The serialized object preserves `cut`, `workpaper_pin`, `oracle_pin`, and the
five named handles. It is suitable for restart without rebuilding an in-memory
declaration. Changing any source selection, original cut or pin requires a
policy epoch advance under the existing durable configuration fence.

### Compare the workbook PPI cells to BLS releases

The source owner can attach two governed `bls.ppi_fg` responses with
`WorkpaperKnownAnswer::with_ppi_releases((base, base_spec), (end, end_spec))`
before installing the declaration. Use 2019 for the base and 2024 for the end.
Each argument pairs a captured response with the existing `NoticeCaptureSpec`
for its publisher release. A single response covering both years can be used
twice with the same release declaration.

The optional `captures.ppi_releases` object contains `base` and `end`. Each
uses the notice capture fields `source` (SHA-256), `vintage`, `publication`,
`available_to_decider` and `capture` (the retained handle). Use supported
time intervals in Unix seconds. Both acquisitions and their material
permissions must exist at the original workpaper cut. Publication must be
supported by retrieval time. Retrieval alone cannot supply a release date.
The reader selects the exact series ID in the workbook and checks the
current reader's permission to see the sources together.

When a saved result contains a comparison, include the two original JSON
responses in the [offline check](#recalculate-from-the-original-cells) along
with the result, capture handles and read anchor.

```sh
    --bls-base "$BLS_2019" --bls-end "$BLS_2024"
```

The offline reader independently recomputes the signed differences from
the pinned monthly observations. For one multi-year response, use the same
file for both options. Omit both when the comparison is unavailable.

## Read the result

`conforms` requires both the independent structural/numeric comparison and the
captured-output replay to agree. A mismatch returns 270 `FilingIncomplete`, with
`WorkpaperComparisonMismatch` first in its reason, while preserving the authorized diagnostics. Matching rounded displays
alone cannot pass. Unavailable or withheld sources return a generic refusal
without source-specific diagnostics.

The response includes:

- Exact eligible and retained CID sets, every located operand, base-year
  weight, exact growth ratio and retained membership.
- Type-7 inclusive quantiles, the **full-cohort median**, trimmed and weighted
  means, annualization factors and the resulting percentage-point differential.
  The band median is explicitly diagnostic.
- Expected and observed answers, exact signed residual and absolute error,
  declared tolerance, displayed hundredths and structural mismatch categories.
- Captured-answer comparison, percentile formula/population comparisons and
  per-row cached-growth residuals. Intermediate cached values are diagnostic
  and do not replace the calculated endpoint arithmetic.
- Original cut, fixed pins, calculation fingerprints, all five source hashes,
  retained evidence references and source-owned text in the `untrusted` channel.

`ppi_cell_vs_bls` is report-only. When both releases are available, each
endpoint reports the workbook cell, the unrounded twelve-month mean, the
cell minus that mean, preliminary months and release evidence. If either
release is absent, withheld, too late, incomplete or for another series,
the comparison is `unavailable` and shows neither endpoint. The same applies
if the comparison would crowd the full cohort out of the response. A difference
does not change the Kahn result, conformance verdict or qualification.

Before reading protected bytes, the resolver checks the complete source set
under the owner's current typed-value and free-text permissions. It then checks
all capture, policy and material references against both the original and served
anchors. Revocation and expiry therefore still apply to historical replay.
The envelope identifies the served anchor; `original_cut` preserves the fixed
calculation identity. Successful reads append no ledger records or CAS objects.

## Trace a workpaper difference to Form 6

`KA-RB-01R` compares a filing reconstruction with an admitted workpaper.
Use the subject IDs of an `admitted_lineage_plan`, an
`admitted_ratebase_workpaper` and an `admitted_disclosure_policy` from the
same history. Supply the same internal `typed_value` disclosure-use JSON as
`ratebase screen run --recipe lineage_kahn`, covering the sources of both
inputs for `internal-lineage-kahn`. The decision time is in Unix seconds.

```sh
fpline ratebase known-answer run KA-RB-01R \
  --mapping-id "$LINEAGE_PLAN" --workpaper-id "$COMPARATOR" \
  --policy-id "$POLICY" --disclosure-use-file "$USE" --cut-unix-secs "$CUTOFF"
```

Start with the whole cohort. Check `arithmetic_verdict`, `mismatches` and
`issues` even when the read succeeds. Each eligible workbook row gives
cell addresses and exact operands, including the base-year barrel-mile
weight. Residuals are reconstructed minus workbook values. Unknown amounts
and unavailable residuals are null. A missing observation can prevent the
entire cohort calculation and differential.

Keep the response's `anchor` and `data.comparison_digest`. To investigate
one CID, repeat the same calculation with those values pinned.

```sh
fpline ratebase known-answer run KA-RB-01R \
  --mapping-id "$LINEAGE_PLAN" --workpaper-id "$COMPARATOR" \
  --policy-id "$POLICY" --disclosure-use-file "$USE" --cut-unix-secs "$CUTOFF" \
  --as-of "$ANCHOR" --allow-older-cut --comparison-digest "$DIGEST" \
  --company-id "$CID"
```

The CID narrows the displayed rows after comparison. The cohort and digest
still cover all filers. Inspect `filer` for exclusions, required versus
selected facts, publication dates, filing vintages, Page 700 coordinates,
source hashes and each applied transformation's authority and before/after
values. Compare `planned_steps` with `steps` to find adjustments prevented
by a missing or invalid input. A workbook-only row has a null `filer`. Source URI and locator
references resolve in `data.untrusted` only with separate free-text rights.
The service evaluates the selected policy at the current time even when
reading an older cut. A decision time beyond the anchor or current time is
refused with 208. A missing CID or changed comparison digest returns 270.

Optional `--oracle nopr` or `--oracle final` checks the workpaper accession.
Neither an accession match nor an exact arithmetic tie establishes independent
filing identity. This diagnostic keeps `known_answer_qualified` false and
`lineage_status` incomplete pending the independent evidence.

## Check the companies behind a filing

To check a FERC CID against a PHMSA operator, choose an admitted
`admitted_crosswalk_history` and a policy covering both sides, including
competing links. Use an `internal-crosswalk` disclosure with form
`typed_value`. Set `VALID_AT` to the date the relationship should hold and
`CUTOFF` to the latest evidence time allowed for the decision. Both take Unix
seconds. Use actual identifiers from that history.

```sh
fpline alignment xwalk get "ferc_cid:$CID" --compare-to "phmsa_opid:$OPID" \
  --history-id "$HISTORY" --policy-id "$POLICY" --disclosure-use-file "$XWALK_USE" \
  --cut-unix-secs "$CUTOFF" --valid-at-unix-secs "$VALID_AT"
```

`data.same_company` compares the two company UUIDs. A false result means
both identifiers resolved to different companies. The default floor is
0.98. Conflicting links return 248, an unqualified match returns 210 and
an unavailable identifier returns 201. A missing source grant can return
344. Lowering `--join-floor` cannot promote an unaudited estimate.

Save the anchor, `data.comparison_digest` and a link ID from
`data.right.decision_join.link_ids` or `data.left.decision_join.link_ids`.
If a comparison was refused, omit `--compare-to` and `--join-floor` and
inspect each identifier's `data.candidates` separately at the same cut.

```sh
fpline alignment xwalk explain "$LINK_ID" --history-id "$HISTORY" \
  --as-of "$ANCHOR" --policy-id "$POLICY" --disclosure-use-file "$XWALK_USE" \
  --cut-unix-secs "$CUTOFF" --valid-at-unix-secs "$VALID_AT"
```

Follow each candidate's `evidence_ids` into `data.evidence`. Filing entries
identify the fact. Snapshot entries carry the table content and schema pins
and, where required, the three source hashes, vintage and review digest in
`snapshot.manifest`. URL and table coordinate references resolve in
`data.untrusted` only with current free-text permission. For a statistical
match, inspect `method.contributions`. An unavailable field records a reason
and a null weight. The posterior measures the model's confidence. Independent
audit still governs decision eligibility.

For Page 700, add `--history-id "$HISTORY"` to either `KA-RB-01R` command
above. Keep the `internal-lineage-kahn` venue and include the crosswalk
evidence in the use and grants. The filing scope and scope tag must agree.
Each eligible or consolidated CID needs a readable link at the last second
of each filing period and a Form 6 respondent for that company. An
unavailable link or undisclosed evidence can prevent the whole review.
For visible candidates, `data.identity.rows` records both decisions,
including any refusal code. A change in company needs separate review
before combining the filings. It establishes no merger or succession.

`data.identity.identity_digest` covers both endpoints across the full CID
set even with `--company-id`. Retain it alongside the arithmetic
`data.comparison_digest`. The latter pins only the workpaper comparison.
These checks trace admitted evidence and leave independent source
qualification open.
