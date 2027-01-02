# fpline-filing contract (BD-055 / BD-063, partial implementation)

- **Earliest consuming bead:** `BD-057` (`fpl-bd-057-r63`)

## Purpose

Turn pinned filing bytes into exact, source-bound schedule observations, with
explicit missing and ineligible outcomes. Share one immutable concept map between
Survey ingestion and future Stamp consumers. Decode actual FERC eTariff export
records and compare snapshots without inferring operative legal authority.
Map legacy DBF schedule cells and bridge usable XBRL/DBF observations into
immutable Plumb FilingFacts using a separate admitted FilingAct.
Append source-bound parser and mapping corrections on the same issuer vintage,
preserving the earlier extraction and its restrictions (BD-035 / BD-051).
Decode pinned eCFR versioner PART and SECTION XML into source-preserving
hierarchy, section and paragraph views for later citation verification.

## Inputs

The crate is sans-I/O. Callers supply raw bytes, expected SHA-256 pins, a verified
local `TaxonomySet`, a pinned `ConceptMap`, explicit entity and reporting-period
selectors, and resource limits. No filesystem, network, wall clock, global state
or automatic taxonomy download is used by these APIs.

`annual::AnnualSchedule` picks the reviewed map and document list for a filing of
2021 to 2025: Page 700 for a Form 6, Page 520 for a Form 2. `read` extracts that
year's column for one company from the filing and the caller's taxonomy files, and
`typed_members` gives the names the filer typed for a fact, such as its system,
without the white space around them.

`ConceptMap::load(text, expected_sha256)` reads the existing bounded registry TOML
profile. Each map names its exact taxonomy package/version/entrypoint and both
package and entrypoint digests, plus a half-open civil effective-date interval.
Rows map form/page/line/column to expanded concept/type names, exact named periods,
complete dimension predicates, declared unit measures and output unit/basis or
currency. Every row carries its cited interpretation authority. These supplied
pins and citations are not independently authenticated by loading the map.

`extract_xbrl` and `extract_xbrl_with_limits` accept bytes and invoke the actual
decoder internally. `ExtractionRequest.effective_on` is an explicit source-owner
coordinate; it is not inferred publication evidence. Current/prior selectors are
exact XBRL periods. No period, context or taxonomy fallback is available.

`decode_etariff` and `decode_etariff_with_limits` read the public FERC export V1
wire profile. It is distinct from the submission XML schemas. Export creation
time is not a publication timestamp.

`decode_ecfr` and `decode_ecfr_with_limits` consume exact source bytes, their
expected SHA-256 and explicit `EcfrSource { title, part, edition }` coordinates.
Processed XML does not independently authenticate its title or edition: those
remain acquisition-owner assertions. Source part/section designations must
match the supplied part. No source date or metadata field substitutes for
publication evidence, and no network retrieval occurs.

`extract_dbf` accepts the exact DBF/FPT byte pair, expected digests, an immutable
`DbfScheduleMap`, explicit table/respondent/report-year selectors and bounds. The
map pins the physical descriptor structure, supported reporting years, row and
additional field selectors, current/prior columns and output unit bindings.

`admit_xbrl` and `admit_dbf` select an observation inside its immutable batch.
Callers also supply an admitted FilingAct, source restrictions, sender taint,
filing metadata and a registered exact unit basis. Respondent identity requires
an explicit authority-pinned entity-scheme binding or period-scoped legacy
crosswalk. Zone-less reporting dates require an explicit offset convention and
its source-owner authority; no geography or host timezone is consulted.

`reextract_xbrl` and `reextract_dbf` take the previous opaque FilingFact followed
by the corresponding admission arguments. They use the same immutable-batch
selection and validation paths as initial admission. The current parser version,
mapping digest, respondent authority, period convention and applicable mapping
date determine the new extraction identity; callers cannot supply a replacement
number or a fabricated parser identity.

## Outputs

An immutable `ExtractionBatch` retains the decoded source document, mapping,
request, all mapped observations and a census of unmapped/ineligible observations.
Every source fact remains at its original locator. Values distinguish exact
decimal, duration-hours, observed date support, text, nil and blank; separate cell
states distinguish absent and not collected. Reparse comparison includes source,
mapping, request, exclusions and diagnostics, not just numerical equality.

`lexical` parses decimal/scientific strings with checked `i128` arithmetic,
retaining exponent-adjusted scale and source precision. Money conversion requires
exact minor units and never rounds. Supported ISO day/hour/minute/second durations
produce exact rational hours; finite decimal hours are emitted only when exactly
representable. Observed dates retain single dates, noncontiguous lists and
inclusive ranges as civil support, together with original text.

The immutable eTariff result retains filing headers, all published export record
fields, raw/decoded company-identifier tokens, record/version/option keys, dates,
status strings and source ranges. Embedded base64 payloads retain exact decoded
bytes and SHA-256. RTF receives bounded structural validation; it is not rendered
or executed. Snapshot diff retains original and new record locations. Omission
from a later export is `AbsentFromExport`, never an inferred legal withdrawal.

DBF observations retain original fixed-width field bytes, physical record/field
coordinates, deletion markers and descriptor precision. Selected respondent/year
records outside the mapping remain in an explicit unmatched census. An
`AdmittedExtraction` couples the opaque FilingFact with companion provenance for
trusted storage; external record projections still use Plumb's disclosure guard.
Successful re-extraction returns another `AdmittedExtraction`, with current
source provenance and a FilingFact whose ancestry names the exact predecessor.
The earlier body remains available unchanged; the issuer vintage is retained.

The immutable eCFR document retains its original XML tree, DIV5–DIV9 hierarchy,
source designations, headings and source-order paragraph occurrences. Each
text view has separate exact-element and decoded-text digests and checked byte
locators. Duplicate sections remain visible; exact lookup refuses to choose
one. Paragraph ordinals do not infer nesting from repeated `(a)/(1)/(i)` labels.
Tables, source credits, footnotes and appendices remain in the original tree.

## Invariants

- Source bytes are hashed before decoding; taxonomy and mapping pins must agree.
- The request's entity scheme and identifier must equal every source context.
- Map rows bind exact namespace/local names, datatypes, complete axis membership,
  source unit measures and named reporting periods. No rename is guessed.
- Typed station membership retains full nested text and exact XML. Explicit total
  exclusions are part of the pinned rule; a total is never implicitly a station.
- Revenue/COS, barrels/barrel-miles, current/prior and distinct scopes remain
  separate coordinates. p.520 conventions are retained attributes, not imputed
  arithmetic. A reported negative residual remains a signed reported value.
- Duplicate observations are retained even when identical. Use refuses an
  arbitrary winner. Missing, blank, nil and unasked values are never zero-filled.
- XBRL accuracy declarations survive verbatim and are not numerical scale factors.
- No date parser invents a timezone or converts a list with gaps into a range.
- eTariff status, export timestamps and version ordering establish no effective
  legal authority, publication evidence or complete action history.
- Unknown schemas and exhausted limits return typed failures without partial
  successful documents.
- DBF numeric identifiers and character selectors match exact declared types;
  deleted rows remain auditable but cannot supply an admitted value.
- Admission binds the original source, filing instrument, publication, world,
  mapping digest, mapping date, respondent authority and period convention.
  Source, FilingAct and sender restrictions survive admission.
- Re-extraction additionally preserves the prior world, cell key, issuer vintage,
  filing instrument, FilingAct, publication, raw source digest and exact token.
  Its extraction identity must change. Core `FilingFact::reextract` joins the
  predecessor's confidentiality, rights and existence restrictions directly;
  a weaker new handoff cannot remove them.
- Reporting accuracy remains separate from lexical scale. Fractional currency
  minor units refuse instead of rounding. An admitted XBRL decimal retains its
  exact `decimals` or `precision` attribute in the FilingFact; no declaration
  rescales or rounds the source value. Unknown precision remains explicit.
  `ExtractionBatch::at_stated_accuracy` gives a caller a rounded copy together
  with the filed text, and only where `decimals` claims no finer accuracy.

## Refusals

Map/schema drift is 242 `SchemaDrift`; changed source/reparse identity is 247
`ReparseMismatch`; duplicate use is 207 `Conflicted`; incompatible or absent unit
bindings are 184 `UndeclaredUnit`; unasked use is 250 `UnaskedAsZero`; required
missing, blank or unsupported cells are 270 `FilingIncomplete`.
The explicit observation admission APIs may retain a present, structurally checked blank as a
nonnumeric FilingFact; they do not satisfy this numeric completeness requirement.
At re-extraction, a changed source/token, key/vintage, instrument, FilingAct or
publication, or an unchanged extraction identity, refuses 108 `EditNotSupersede`.
A changed world refuses 305 `WorldMismatch`. The shared source checks still
refuse duplicate, unavailable, unmapped or incompatible-unit observations before
construction; a correction does not bypass those checks.

Lexical parsing rejects malformed and nonfinite numbers, overflow, excess scale,
fractional currency minor units, unsupported calendar duration components,
nonterminating decimal hours and invalid/ambiguous date forms. Raw tokens remain
available at the immutable source even when a mapped value is unavailable.

The eTariff reader rejects unsupported export versions/namespaces, unexpected or
reordered fields, duplicate header fields, malformed base64, illegal nil content,
unclosed or malformed RTF groups/binary spans and exhausted limits. Export diff
refuses duplicate keys or unavailable company identity instead of inventing them.
Untrusted text remains data; no payload can request tool or parser execution.

eCFR rejects a source-pin mismatch (247), incompatible source scope or hierarchy
(242), absent requested sections (270) and ambiguous section identity (207).
Malformed XML, DTDs/entities outside the XML profile and exhausted resource
budgets fail without returning a partial successful document. Locators from
other bytes, or altered locations, do not resolve.

## Determinism class

Exact. The same bytes, pins, selectors and limits produce the same output. Stable
map identities and deterministic ordering do not erase source occurrence order.
No binary floating point, implicit clock or locale-dependent numeric parsing is
used. Synthetic tests and reparse checks are not independent official oracles.

## Evidence class of outputs

Extraction outputs are neutral source representations and interpretation results.
They do not themselves authenticate an issuer, prove acquisition/publication,
admit a schema, mint legal authority, certify a schedule or establish measured
physical truth. Official source acquisition, mapping qualification and FilingAct
admission remain separate source-owner responsibilities.
The optional bridge consumes that upstream admission; it does not replace it or
upgrade reported values into measured evidence or operative tariff authority.

## Validity domain

XBRL uses the supported BD-053 decoder domain and explicitly pinned local packages.
Maps use the registry's bounded 4 MiB TOML profile. Extraction separately bounds
mapped rows, candidate/dimension comparisons, one value and retained value bytes.
The default extraction limits are 100,000 rows, two million comparisons, 1 MiB per
mapped value and 32 MiB of retained mapped text, in addition to decoder limits.
Canonical dimensional identities have a separate 32 MiB cumulative budget.
Numeric, duration and observed-date duplicates cannot be split into usable observations merely by
changing language, context IDs, unit IDs, XML prefixes or CDATA boundaries.

Decimal scales are at most 38. Duration parsing covers nonnegative ordered day,
hour, minute and second components; years, months and weeks are unsupported.
Date support covers explicit ISO/US/English-month single dates, lists and the
documented compact range forms; ambiguous free prose remains refused.

eTariff supports the export V1 namespace `http://ferc.gov/etariffExport.xsd`
and the field sequence published in the public September 2015 Viewer Guide.
Limits bound XML, headers/records, decoded payload bytes, retained text and RTF
nesting. Opaque non-RTF payloads are preserved without document validation.

DBF mapping currently covers numeric cells in annual Forms 2, 2-A and 6; quarterly
forms refuse rather than being assigned an annual interval. Limits separately
bound decoded bytes, one million mapped observations and eight million selector
checks. Annual current/prior columns retain distinct reporting years.

FilingFact admission covers registered exact quantities, money, civil date support
and XBRL nil. Observed date values retain `Single`, ordered `List` and
`InclusiveRange` shapes in the core and its guarded archive. Lists preserve gaps
and repeated dates; dates are not converted into instants or assigned a guessed
year from the reporting context. Their original source spelling remains attached.
Physical quantities include duration (`h`, `s`), power (`hp_mechanical`, `W`) and
international length (`mi`, `m`). The duration-hours transformation admits only
exact finite hours and retains the original ISO token. Its transformed decimal
scales do not assert the source duration's accuracy. Plain `hp` is ambiguous and
refuses. Every output still requires its matching registered basis; admission
does not silently convert a seconds basis into hours or miles into metres.

`admit_xbrl_observation` and `admit_dbf_observation`, with their matching
`reextract_*_observation` functions, also preserve present blanks. They retain
the original lexical or padded field bytes, full source coordinates, mapping,
issuer act, period, vintage and restrictions. The core's existing nonnumeric
`Nil` value carries a distinct `xbrl-blank` or `dbf-blank` reason; explicit XBRL
nil keeps `xsi-nil`. Absent, unasked, deleted, malformed and conflicting cells
cannot enter as blanks. Exact numeric zero remains a numerical observation.
The original admission functions and the extraction completeness/use checks
continue to refuse blanks. No new path supplies a zero or authorizes arithmetic:
a consumer needs a separately admitted interpretation matching the retained
reason and source. Blank records use the existing guarded archive format and
preserve their state through replay and parser-correction ancestry.

The decoder's `BlankNumeric` state makes empty or XML-whitespace-only numeric
items available to this observation path after the usual context, unit,
accuracy and content checks. These newly supported observations use filing
parser profile `4`; existing successful numeric/date observations keep profile
`2`, and textual observations keep profile `3` with their language coordinate.
Previously supported text, date and custom-simple blank observations do not
change profiles. Nonempty malformed numeric tokens fail decoding before an
extraction batch exists, even alongside an otherwise retainable blank; no
partial batch or blank substitute is returned. This is source retention, not
an assertion of XSD validity or numeric schedule completeness.

Nine added source-byte integration regressions exercise both decoders through
admission and disclosure, including exact lexical retention, archive restore,
nil/zero separation, duplicate/deleted/absent/unasked rows, invalid values and
unit mappings, source substitution, restriction retention and re-extraction.
They are synthetic regressions, not official-source or gate qualification;
Rust execution through the required remote verification path remains pending.

eCFR supports processed versioner PART/DIV5 and standalone SECTION/DIV8 documents
with increasing, possibly skipped subdivision levels. Whole-title bulk XML and
eCFR JSON metadata are outside this reader's profile. Its XML bounds are joined
by limits of 100,000 divisions, 50,000 sections, 250,000 paragraphs, 512 bytes per
identity, 2 MiB per decoded text and 64 MiB of cumulative retained metadata/text.
Section and paragraph selection require exact source coordinates.

XBRL numeric admission accepts signed `decimals` in the `i32` range, nonnegative
significant-digit `precision` in the `u32` range, and `INF` for either attribute.
Exactly one declaration is required, bounded to 256 bytes. The original decoded
attribute spelling, including XML whitespace, survives in a typed FilingFact v2
body independently of the exact amount and its source encoding. Decimal places
inferred from significant digits use exact integer digit counting, including
negative amounts and zero; `precision="0"` means unknown and cannot become a
numeric Reported Claim. Positive precision on zero has infinite inferred
decimals. These are source declarations, not measurement uncertainty estimates.
Parser version 2 distinguishes this interpretation from earlier extractions;
existing v1 FilingFact archives and the DBF precision contract remain supported.

Date-only XBRL end/instant values use the following midnight, while dateTime values
retain their stated instant. Fractional seconds that the integer-second core
cannot represent refuse; explicit timezones and source-owner offsets are range
checked.

## Oracles

Authored synthetic tests cover exact mapping pins, date effectiveness, entity,
period, type, unit and dimension mismatches, missing-value distinctions, duplicate
retention, typed station text and totals, separate Page 700 quantities, p.520
non-imputation, durations and observed dates, resource bounds and deterministic
reparse. No synthetic source is presented as a BD-285 hand-checked official filing.

eTariff synthetic tests cover the published export grammar, every source field,
nil/blank/source distinctions, base64 and RTF faults, limits, duplicate keys and
version diffs. The actual `etariff_xml` cargo-fuzz entry point uses the same real
decoder driver as integration tests and retains three synthetic corpus seeds.
Registry execution counts remain zero until an executed campaign supplies evidence.

eCFR regressions cover both processed source shapes, hierarchy, exact raw and
decoded text, duplicate sections, source mismatch, locator tampering, reserved
sections, hostile XML, truncation and resource limits. The real `ecfr_xml` fuzz
target shares its decoder driver with an authored 1,024-input mutation test and
four retained synthetic seeds. Neither the synthetic fixtures nor unexecuted
tests supply independent KA-DATA-01 or million-input campaign qualification.

Synthetic DBF and admission integration tests exercise actual physical decoding,
pinned mapping, exact current/prior values, crosswalk identity, source byte
coordinates, separate lexical/reporting precision, missing/deleted/duplicate
refusals, leap-year intervals, source/act binding and guarded disclosure. These
are authored regression tests, not independently qualified official filings.
Correction regressions use separately pinned synthetic mapping interpretations
over identical raw XBRL/DBF bytes. They cover immutable predecessor links and
issuer vintages, unchanged-identity and changed-source/key refusals, and inherited
restrictions through the core constructor.
XBRL accuracy regressions cover signed decimal places, significant digits,
unknown precision, source spelling, exact quantity/money values and the new
guarded views. Core tests additionally exercise v1 compatibility, v2 archive
round trips, malformed bodies and the numeric projection's unknown-precision
refusal. Authored tests do not assert a completed native test run.

### Primary format references

- [FERC eTariff Viewer Guide, public September 2015 edition, export schema pp.44–45](https://www.ferc.gov/sites/default/files/2020-06/etariff-viewer-guide.pdf).
- [FERC submission XML schema V2, a distinct wire profile](https://www.ferc.gov/sites/default/files/2024-11/XML%20Schema%20Version%202.pdf).
- [XBRL 2.1, corrected 2013 errata](https://www.xbrl.org/Specification/XBRL-2.1/REC-2003-12-31/XBRL-2.1-REC-2003-12-31%2Bcorrected-errata-2013-02-20.html).
- [eCFR versioner API contract](https://www.ecfr.gov/developers/documentation/api/v1.json).
- [GPO eCFR XML User Guide](https://github.com/usgpo/bulk-data/blob/main/ECFR-XML-User-Guide.md).

## Known gaps

### CER-to-BoundaryCoverage handoff (BD-058/059)

`boundary_coverage` reexports the single checked claim owner and adds the
source-layer bridge. `project_cer_series` consumes an opaque, currently
authorized `fpline-harvest::cer::CerSeriesSnapshot`. It preserves exact series
labels, reported GJ/day values, source row locators, nulls and duplicate rows.
The adapter selects precisely the declared three-year civil date range from
the potentially much longer source history, retaining the full selected
history's material sources, restrictions, admission witnesses, maximum sequence
and supported availability. Missing or withdrawn daily rows are never filled
from a predecessor revision. Heat and fixed-offset calendar conventions are
explicit source-owner inputs, not guesses from a point name or a fixed numeric
conversion observed in a CSV.

`CerBoundaryCoverage::from_admitted` retains the immutable source selection and
the neutral calculation request. Each `project` first guards declared and actual
source lineages, then rebuilds the neutral series from the retained parsed rows
and refuses changes under unchanged source pins. Row order may change; row
multiplicity, exact values, locators, source identity and admission lineage may
not. Original taint and source rights cannot be dropped. The checked output's
`request().clone()` is the source-owner handoff for kernel consumers such as the
cross-schedule screen; it retains all provenance and is reauthorized there.
This handoff does not mint an authenticated admission, issuer authority, or a
SYS slot designation. A caller supplying the low-level neutral request directly
is responsible for admitting its true source interpretation.

`tests/boundary_coverage.rs` runs the actual SHA-checked CSV decoder, immutable
as-of source selection, adapter and filing calculation with generated synthetic
bytes. It covers long-history slicing, exact energy, duplicate/missing dates,
withdrawals, retained earlier-revision admission, modified-value substitution,
input-order replay and current-rights revocation. The historical official
CER/FERC panel, independent heat qualification, GATE-DATA-08 recorded replay and
BD-087 slot handoff remain outstanding; these source tests do not replace them.

### Shared quarterly source handoff (BD-057)

`quarters` reexports the checked `fpline-claim::filing_quarters` owner so source
extraction and K-layer consumers use one interval-total arithmetic path. Actual
direct and compatible YTD observations retain their original selections and
current source restrictions. An annual-minus-Q3 remainder stays explicitly
dependent on the annual value. This adds no second quarter formula, fabricated
source observation, complete quarterly roster, or production ingestion route.

Official per-vintage FERC maps and independent BD-285 witnesses are not supplied
or qualified here. Full XSD/custom datatype validation, full-form census gates,
governed acquisition, persistent schema-quarantine admission, live weekly harvest,
eCFR JSON/full-title and submission-XML readers, independent publication proof, CLI integration and
the full BD-055/BD-063 acceptance suites remain outstanding.
The eCFR XML reader does not qualify legal authority, resolve a citation
registry, acquire an edition, or mint a RegulationText record.
The correction APIs construct immutable records; they do not append an admission
event, update an anchor or qualify a changed schema for decision use. BD-051's
historical cuts and operational admission coordinates remain store responsibilities.

Mapped text cells retain both their XML-decoded string and original lexical token
as FilingFacts. A nonempty inherited xml:lang is part of the cell identity, with
case-insensitive language matching. Nil retains its language coordinate. Blank
observations follow the same strict and observational admission modes as other cells.
Text and localized nil records restore through v3 archives. Licensed text projections
require current typed-record and free-text permissions. Text cannot enter a
numerical Reported Claim or monetary calculation. Civil date support does not become a numeric Claim. The new physical kinds
do not establish operating availability, certificated capacity, calendar-day
semantics or an interval-total Claim. Official captures, fresh-process/ISA replay,
native tests and million-input fuzz campaigns are not claimed by the authored
fixtures. No bead or acceptance gate is closed.

## Pinned monthly BLS input (BD-065)

`bls::decode_bls_months` takes immutable BLS Public Data API JSON bytes, their supplied
SHA-256, a series ID and calendar year. It verifies the SHA-256 before parsing,
selects exactly one series and derives the twelve ordinary observations directly from
the response. Each carries its decimal token and versioned JSON row
locator. Coupon binds these rows to the supplied capture and replays RegScreen's notice.
Annual observations (M13) cannot fill a missing month. An unmarked observation remains
unmarked. Release time, admission and availability come from the capture owner.

Extracted filing queries with reporting-year bounds use the original finite
XBRL period. Each selected occurrence must resolve to its retained source
SHA-256, XML locator, expanded concept and context reference. The source
period must reproduce the issued FilingFact support under its original
timezone convention. A date-only instant reports its stated civil year. An
exact dateTime instant reports the year at that local point. A duration
qualifies when its source-local boundaries describe a calendar quarter,
January-to-June or January-to-September year-to-date period, or a January-to-December
calendar year. A date-only end includes its printed day. An exact dateTime end
is the exclusive endpoint. Other durations stay available without year bounds. The original CAS instance and existing
provenance support this lookup for older admissions. A missing or inconsistent
source binding refuses the query.
