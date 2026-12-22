# fpline-ratebase contract (BD-076/BD-077, partial implementation)

- **Authoring beads:** `BD-076`, `BD-077`
- **Earliest consuming bead:** `BD-082` (`fpl-bd-082-oen`)

## Purpose

Provide the shared D-11 five-year Kahn oil-index calculation, an admitted workbook
cell adapter and a source-guarded comparison against independently supplied oracle
expectations, plus independently pinned selected-filing reconstruction and its
transformation ledger. Calculations expose their cohort and intermediate witnesses. They
do not certify the Commission's NOPR or final workpaper, independent filing
lineage, a regulatory finding or a completed delivery milestone.

## Inputs

`kahn::KahnInput` contains an explicitly declared eligible cohort. Each row has
a canonical CID and exact compatible USD costs and barrel-mile quantities for
both endpoints. Separate exact PPI endpoints and the workbook's admitted
percentile convention are mandatory. The numerical caller owns period, currency,
unit, source and scope admission; no input is silently inferred from a label.

Rows normalize to CID order. Duplicate CIDs, nonpositive base costs, negative
endpoint costs, nonpositive volumes and nonpositive PPI refuse. A zero endpoint
cost is valid. The implementation supports type 7; a supplied type-6 convention
refuses rather than silently changing the workbook's method.

`workpaper::WorkpaperSpec` is a handoff from the extraction/admission owner, not
an XLSX parser. It retains exact decimal/scientific tokens and worksheet/A1 cells,
workbook SHA-256, accession and vintage, original publication and admission
clocks, a mapping digest, the complete declared CID universe, explicit exclusions,
PPI endpoints/series, percentile formulas and every consumed source admission.
Five-year endpoint dates, USD costs and a complete compatible barrel-mile basis
are checked. Each source must explicitly bind its own digest in its rights
manifest; an empty manifest does not implicitly authorize it.

`oracle::KahnOracleSpec` separately supplies a frozen expected eligible panel,
retained CID set, base weights, endpoint operands, expected unrounded answer,
original world/cut, answer cell and registered absolute tolerance. The caller
must obtain the expected content pin independently and authenticate the
admission. A caller-supplied matching digest alone does not prove independence.

## Outputs

`kahn::compute_kahn` returns a receipt retaining every exact per-CID growth ratio,
inclusive band membership, full and retained cohort counts, exact interpolation
witnesses, full-cohort and diagnostic band medians, simple and base-weighted
trimmed means, separate annualization components, PPI growth and the signed
percentage-point differential. Input and receipt identities are canonical.

`Workpaper::project` returns an opaque calculation; projecting it under current
permissions releases the admitted source cells, exact kernel inputs and receipt.
`oracle::compare_workpaper` aggregates actual and expected source restrictions
before calculation or comparison. Its opaque cached handle repeats that check.
The comparison records structural mismatches or an exact unrounded residual,
absolute error, tolerance verdict and separately rounded display witnesses.
Source, adapter, numerical and comparison function identities are bound in the
corresponding fingerprints.

## Invariants

The median is over all eligible rows. Only the two means use the inclusive
linearly interpolated 10th-to-90th percentile band. Base-year barrel-miles supply
the weights. Each statistic is annualized separately before averaging; the
workbook PPI endpoint ratio is annualized separately before subtraction.

Membership is decided using exact rational comparisons, including ties and
values that collapse to the same binary64 representation. A bounded private wide
integer workspace avoids overflow in comparisons. Means use a fixed balanced
reduction in CID order, avoiding an ever-growing product of unrelated rational
denominators. Positive growth factors are retained through annualization so a
near-total decline does not become an exact total decline after rounding.

The implementation never drops an invalid eligible row, silently changes a
quantile convention, substitutes an endpoint weight, or uses display rounding
to establish agreement. The diagnostic median of the retained band never enters
the differential. No network, filesystem, host clock or locale participates.

The workbook adapter enforces the declared universe including excluded rows.
Exclusion, mapping and basis sources remain authorization inputs even when they
contribute no number. Original source availability must precede the original cut.
The literal `PERCENTILE`/`PERCENTILE.INC` formula profile preserves the original
range expression. Captured reports with complete per-CID growth-cell mappings
resolve bounded local A1 ranges and check their exact membership before source
replay agreement. Direct `WorkpaperSpec` handoffs retain the extraction owner's
responsibility for cohort resolution. Arbitrary Excel evaluation is outside this
adapter.

Oracle comparison checks workbook identity, exact eligible and retained CID
sets, exact base weights and all endpoint operands before numerical acceptance.
Agreement of counts or displayed answers cannot compensate for a structural
mismatch. The actual binary64 answer is decoded exactly for rational residual
comparison against a registered tolerance no greater than 1e-9 percentage points.
An unrepresentable comparison refuses; it never underflows into acceptance.

Actual workbook, expected workbook, oracle-manifest and tolerance-source rights
all participate in the combined guard. A substituted candidate cannot expose
an inaccessible expected workbook. Hidden material suppresses the operation
before temporal or numeric diagnostics. Full views require current internal
TypedValue disclosure, and cached handles retain their original sender taint.

## Refusals

`KahnError` distinguishes missing or oversized cohorts, malformed or repeated
CIDs, invalid operand domains, unsupported percentile methods, empty retained
bands and arithmetic/range failures. These are library errors, not invented
FPLINE refusal-registry entries. An unrepresentable exact row growth refuses
instead of silently converting its selection to floating point.

The source adapter distinguishes schema/formula errors (242), source-rights
coverage (344), incompatible basis (180), currency (182), unknown availability
(221) and known future availability/admission (208). Existing shared projection
refusals and hidden-record precedence remain authoritative. These are existing
registered codes; numerical and structural mismatches do not invent new ones.

## Determinism class

Row operands and growth ratios are Exact. Receipts, means and fifth roots use
canonical binary64 and the sole `fpline_core::det::pow` software boundary with
fixed ordering. Their declared class is BitwisePortable, matching the core's
deterministic arithmetic contract; cross-platform execution remains pending.
This is not an interval enclosure or a proof of a numerical-error bound.

## Evidence class of outputs

A numerical receipt is a calculation over supplied inputs. It is not a Reported
FilingFact, authenticated source capture, production GateRecord, tariff
effectiveness assertion or authority to publish named pipeline information.
No official-source conformance or independent filing-lineage claim is made.

## Validity domain

The bounded panel accepts up to 4,096 eligible CIDs. Exact operands and reduced
row-growth values must fit the shared i128/u128 Rational boundary. The model is
the five-year D-11 formula and supports only explicit type-7 percentiles.
Physical dimensions and the five-year dates must be verified by a source owner;
the bare numerical kernel is not a source-admission or disclosure boundary.
The adapter checks declared dimensions and dates, but does not authenticate the
source bytes, execute extraction, infer missing inputs or establish that a
supplied mapping came from the named workbook. The pure `oracle::compare` helper
is for callers already entitled to its inputs; the combined guarded API is the
owning projection boundary.

## Oracles

Authored synthetic Rust regressions cover asymmetric quantile ties, full versus
band median, exact 196/156 and 195/155 selection counts, base-year weights,
annualization order, realistic coprime denominators, scalar re-expression,
permutation, source-independent receipt identity and near-total declines.

`tests/fixtures/kahn_reference.py` uses Python Fraction and 100-digit Decimal
Newton fifth roots to check frozen synthetic expected values independently of
the Rust/libm path. It neither imports the candidate nor rewrites its targets.
These examples are not the BD-060 sealed workbooks. The Rust regressions require
the repository's remote runner or central CI before any runtime PASS is claimed.

Source and oracle regressions cover missing or substituted CIDs and weights,
raw-token/cell changes, stale pins, display-only agreement, exact tolerance
boundaries, full source revocation, hidden-input precedence, cached rereads,
world/cut isolation and original availability. Expected synthetic answers are
declared independently of candidate results. No test constructs an official
workbook acceptance claim from a candidate-generated target.
## Workpaper comparison

`comparison::compare_workpaper` checks the supplied bytes against a reviewed
BLAKE3 pin, compares the eligible and retained CIDs and every exact base-year
weight, then checks the complete extracted numerical input digest. On agreement
it returns the signed residual, exact decimal tolerance comparison and
two-place display for the specified RM26-6 answer cell. The manifest owner
must establish workbook custody and independently obtain the pin, rows and
expected input identity. The comparison does not extract an XLSX or issue a
gate receipt. Synthetic panels exercise both population shapes and each
mismatch, including adjacent binary64 values on both sides of the tolerance.

## Reading an admitted RM26-6 workbook

The offline capture-side extractor reads original XLSX bytes and a separately
reviewed cell map. Run it once for each accession. The command writes its JSON
result only after resolving every cell and checking the cohorts.

```sh
python3 crates/fpline-ratebase/tools/read_rm26_workpaper.py \
  workbook.xlsx receipt.json cell-map.json --map-sha256 "$REVIEWED_MAP_SHA256"
```

The receipt requires `docket` (`RM26-6-000`), `accession`, `availability`
(`P`), original `file_name`, integer `byte_size`, and lowercase `sha256`.
Obtain the receipt, exact original and map pin through the admitted capture
route. File listing metadata alone cannot supply the workbook SHA-256.

The map has schema `fpline.rm26-cell-map/1`, the same `accession` and
`source_sha256`, and absolute worksheet coordinates written as
`["worksheet name","A1"]`. Each row of `eligible` maps `cid`, `base_cost`,
`base_barrel_miles`, `end_cost` and `end_barrel_miles`. To verify the actual
percentile cohort, every row also maps `growth` to its distinct cached fractional
growth cell; a partial growth map or reuse of an input or summary cell refuses. The `retained` list
locates the independently selected CID cells. `ppi_base`, `ppi_end`,
`quantile_lower` and `quantile_upper` each locate one numeric cell. The
two percentile cells must contain a local formula. The answer coordinate is
fixed by accession. The output carries original numeric spellings including
exponents, decoded string values, formula text and cached values as stored
in the workbook. Excel percentage formatting is not applied to raw values.
Reviewers retain units, basis, endpoint years, terms, custody and independent
approval in the capture record. `capture::admit_rm26_report` consumes this JSON with a reviewed report BLAKE3,
both reviewed map digests, source SHA-256, source admissions, physical basis,
complete declared universe and any explicit exclusions. The capture reader
recomputes SHA-256 from the exact map bytes. The admitting owner supplies the
BLAKE3 of those same bytes as the mapping rights key. Verifying the reviewed
pair belongs to that owner. The Rust importer checks the report BLAKE3 and
both SHA-256 fields against custody pins. The JSON report is limited to 1 MiB
including the final newline before it is emitted. Include a `ppi_series`
text coordinate in the map when constructing the guarded Rust calculation.
The importer reads every operand from its located raw token and restores the
Excel formula prefix for the existing workpaper validation. The retained and
answer cells stay on the comparison side of the calculation.

A reviewed map may specify `answer_unit` as `fraction` or `percentage_points`.
The internal `WorkpaperView::compare_captured_outputs` compares calculated
retained CIDs with the workbook table and reports both set differences. With
matching membership and a declared unit it compares the source cell's exact
decimal to the calculated differential in percentage points, using the 1e-9 pp
tolerance and the two-decimal display. Older maps retain the membership check
and return `MissingAnswerUnit` for a matched roster. The view includes source
coordinates, original tokens and the pin of the complete extraction report.
This comparison checks agreement with cached workbook outputs. Independent
KA-RB-01 qualification still requires its separately frozen evidence.

The replay also reports the exact cells missing from or unexpectedly selected by
each source percentile expression. Local rectangular A1 ranges support absolute
markers and quoted worksheet names, including escaped apostrophes. A range
covering more than 4,096 cells, a named range, external workbook, indirect
expression or other unsupported syntax cannot establish cohort agreement.
Legacy maps without growth coordinates remain readable and expose
`MissingGrowthCells`; an otherwise matching final answer cannot make
`Rm26Replay::agrees()` true. Both percentile ranges must match all eligible
growth cells exactly, including their worksheet identity.

Authorized views retain every mapped growth cache and both percentile caches,
alongside the calculated exact growth, quantile interpolation witness and signed
residual. These intermediate residuals are diagnostics: no source precision or
tolerance is guessed, and cached values never replace endpoint operands or
determine the calculation's retained set. A residual outside the exact rational
boundary is explicitly `OutsideExactRange`. These observations do not evaluate
the source growth formulas or establish independent capture custody.

## Independent selected-filing reconstruction

`lineage::LineagePlan` freezes the complete CID roster, eligibility and exclusion
authorities, endpoint periods, exact selected-fact identities, filing keys and
vintages, parser/version, publication support, raw-source pins and encoding
scales. It is constructed and checked against an externally supplied content
pin without receiving a comparator workpaper. The owner must independently
register and authenticate that plan; a matching content digest is not proof of
independence or official custody.

`lineage::Reconstruction` retains actual `FilingSelection` objects. Every raw
operand must match its frozen source selection, original scope and cut, Form 6
Page 700 or mapped numeric XBRL cell, annual endpoint period, currency or complete
barrel-mile basis, and exact declared scale. Current and prior columns, equal
values from different filing vintages and different source locators remain
distinct. Historical-public hindcast selections cannot enter this operational
calculation. Missing or mismatched required facts leave the CID incomplete; no
comparator cell fills the gap and no incomplete filer is silently dropped.

The ledger retains original facts and explicitly sourced scale, correction,
2019 final-order ROE and consolidation steps with pre/post rational values,
source URI/locator, admission and any added fact. It does not infer a merger or
legal adjustment from a name. Frozen expected operands remain inspectable even
when the observed filing is absent or mismatched. The named ROE step requires a
2019 base-cost operand; every consolidation contributor requires a canonical
Form 6 CID. Each declared exclusion remains in the report
with its reason and authority. Only a complete numerical population reaches the
existing shared `kahn::compute_kahn` path; this module introduces no alternate
median, percentile or annualization implementation.

`Reconstruction::compare_workpaper` first reconstructs the independent filing
candidate, then opens the separately supplied workbook under one aggregate
current disclosure guard. It reports each workbook row/cell, exact operand and
base-weight residual, missing/unexpected CID, eligibility difference, retained
set difference, basis/period/PPI mismatch and signed differential. Matching
counts or a two-decimal display cannot overcome an exact row or weight mismatch.
All source, mapping, exclusion and comparator rights remain material, including
unused supplied selections, and every call rechecks them before diagnostics.

This K-layer source calculator does not import or execute the V-layer crosswalk.
Its arithmetic may be Complete or an ExactTie, but every filer retains
`IdentityResolutionRequired` and lineage status is permanently Incomplete in
this boundary. No caller flag can promote it. Actual qualified crosswalk
composition belongs to a permitted orchestration owner; statistical audit,
official source equality and the sealed independent workpaper remain separate
prerequisites. These diagnostics do not assert KA-RB-01R or a production gate.

Synthetic integration controls construct actual legal and filing histories and
independently declared workbook constants. They cover equal-value column and
restatement substitutions, missing eligible rows, unsupported source clocks,
explicit ROE adjustments, hidden material, grant revocation and permutation.
An independently controlled 100-to-3200 cost case with unchanged volumes and PPI
has a 100 pp differential; changing both volume endpoints preserves that display
while the exact base-weight comparator still fails. Native Rust execution and
official-source qualification remain pending.

## Known gaps

The two official captures and their reviewed cell maps, independently frozen BD-060
oracle manifests, both official residuals at 1e-9 pp, qualified KA-RB-01R filing lineage,
Coupon gate records, durable storage and the registered product CLI remain
incomplete. Existing publication defaults and production qualification
prerequisites remain binding. No bead is closed by this increment.

## Retained-versus-used candidate (BD-121 / BD-131)

`retention::comparison::candidate` takes the complete retained filing ledger and
a separately admitted `ComparisonForm` map and a `TrueUpCoverage` map, both keyed
by the exact census scope.
Generic `fuel-lauf` component metadata alone cannot establish a combined
comparison. The caller owns source admission, clause interpretation, units and
current disclosure; this pure calculation is not an independent oracle.

For an admitted combined form, the exact filed residual is retained-for-fuel
minus fuel used minus signed LAUF. Retained-LAUF is never added or substituted.
If only that other element is present, the required identity is withheld while
its separately labelled reported diagnostic survives. Missing and nil operands
remain absent. Missing/non-in-kind clauses keep their applicable unsupported
cause; unresolved forms keep one unclassified case without a numerical identity.

The fixed-retention tariff-consistency leg recomputes the rate-times-quantity
total from the admitted tariff operands. Its signed and absolute discrepancies
remain exact rationals. Missing determinants leave the filed comparison feasible;
registered tolerances and true-up filing coverage are never inferred. Exact
filed equality is accounted, as is a feasible fixed-retention case whose separate
tariff leg lacks its required basis. A feasible nonzero tracker case with a
valid cited true-up proof is `accounted{tracker_item}`; absent coverage leaves
it pending. Other feasible cases await the applicable evidence prerequisites;
the calculation does not invent documentary exception causes.

Counts include every admitted row, even zero-receipt or missing-operand rows,
and do not depend on the ledger's cached assessments or exception set. Covered
counts every feasible case; accounted and pending classification are its
subsets. Complete equals covered plus unsupported plus unresolved form. The
source owner must compute this report before display selection and pagination.
An independent BD-792 census, its reviewer and a qualified KA-MEAS-05 witness
remain separate prerequisites; none is generated from this candidate.

### Cited tracker true-up coverage

`TrueUpCoverage::from_selected` consumes a source-owner-admitted original
`LegalView`. Its private fields retain the exact census key, tariff service,
covered account interval, legal true-up period token, source SHA, selected fact,
query cut and status witness. The constructor requires a transporter matching
the CID, a `FilingAct` or `TariffRecord` with a clause payload, original source
provenance and matching `Retroactivity::TrueUp`. A filed record is documentary
coverage; an operative record retains its review/remand/refund semantics.
Effective-subject-to-refund requires refund conditions, and actual vacatur or
a nonoperative terminal/suspended status refuses.

Coverage must span the key's complete calendar year, preserving the same
source-supported whole-minute civil offset at both annual boundaries. The
service owner authenticates the clause bytes and interprets the service, period
and scope; the legal effective interval is a separate source selector, not an
account-year surrogate. The candidate rechecks annual shape, scope, service,
decision time, tracker mechanism and nonzero evidence against the full ledger,
and rejects out-of-population proofs.

A proof can classify a feasible nonzero combined tracker residual; it cannot
supply a missing comparison form or filed operand. Exact zero retains its
`foots` disposition. Accounting/capture values and population membership are
unchanged. Source admission, current permissions, real settlement, billing,
effect preparation and independent qualification remain separate boundaries.
