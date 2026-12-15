# fpline-crosswalk contract (BD-072, partial implementation)

- **Earliest consuming bead:** `BD-073` (`fpl-bd-073-7rk`)

## Purpose

Provide deterministic comparison, scoring and source-guarded identity history
for Survey's M0 crosswalk. A score explains an admitted comparison; it does not
establish issuer identity, calibration, source authenticity or permission to
join records. The guarded history releases issuer-exact joins only when the
retained evidence supports them without an unresolved identity conflict.

## Inputs

### Scoring and normalization

`matching::FsModel` requires an explicit feature roster, strictly interior finite
agreement probabilities and match prior, a source pin, a registry pin and the
exact canonical parameter pin. `score` requires a nonzero candidate identity and
exactly that roster of agreement, disagreement or explicitly unavailable fields.
It returns each field's contribution, the likelihood weight, separate prior log
odds, posterior probabilities and source/model/candidate/function identities.
An unavailable field contributes no term. Jaccard overlap uses exact Rational
counts; an empty union has no comparison rather than perfect agreement.

`fit_em` takes an explicitly initialized model, unique pinned observations and a
bounded stopping policy. The receipt retains initialization, cohort, policy,
per-iteration likelihood and parameter changes, fitted parameters and either
`Converged` or `IterationLimit`. Unidentified or degenerate features refuse;
there is no default prior, random initialization, silent clamp or convergence
claim on an iteration limit. Unavailable comparisons contribute to neither
feature denominator. Independently computed complementary responsibilities keep
representable nonmatch tails when the displayed match probability rounds to one.

`normalization::NamePolicy` requires an admitted corporate suffix list and source
pin. Names undergo Unicode 15.0.0 canonical decomposition, full case folding,
mark removal and punctuation tokenization. Only complete trailing suffix tokens
are removed, longest first. The last nonempty token is preserved. There is no
implicit suffix dictionary, compatibility transliteration or fuzzy identity
claim. Controls, private-use and unassigned scalars refuse under this profile.
Original legal names remain with their sources, outside this comparison key.

### Candidate generation

`candidates::CandidateIndex` holds a bounded, source-pinned profile universe.
Its commodity and state postings are indexed by vocabulary, so only observed,
comparable disjoint sets block a pair. Missing fields or different identifier
vocabularies remain eligible and carry explicit unavailable reasons. An empty
set refuses at construction; absence must be declared as unavailable. Physical
validity must overlap under half-open intervals. Duplicate IDs, foreign worlds
and a query that rebinds an indexed ID to different content refuse.

### Offline identity sources (BD-288)

From the repository root, use Python 3.11 or newer with three local public
captures, the custodian's manifest, and a separately supplied review SHA-256.
Keep the results internal. The full output includes published company names.
The command reads the pinned registry at `registries/sources.toml` by default.
An archived registry can be selected with `--registry`.

```bash
reader=(python3 -I -B crates/fpline-crosswalk/tools/read_identity_sources.py
  --manifest "$manifest" --review "$review" --review-sha256 "$review_sha256"
  --opid "$operators" --county "$mileage" --eia "$companies"
  --cut "$decision_unix_seconds" --sequence "$served_cell_src_sequence")
"${reader[@]}" --summary
"${reader[@]}" --verify "$saved_report"
"${reader[@]}" --manifest-only
"${reader[@]}" --evidence opid:2:opid
"${reader[@]}" --candidates "$selection"
```

With no output selector, stdout contains the canonical UTF-8 JSON report.
`--verify` compares all saved bytes against a new parse, including coordinates,
raw tokens and exact quantities. `--summary` includes the report SHA-256 and
observed counts alongside the planning estimates. The estimates are diagnostic.
Refusals write a code to stderr and no rows to stdout.

The `fpline.identity-review/1` JSON names the reviewer, approval, review time,
manifest SHA-256 and the terms pins for manifest and review. The reviewed
`fpline.identity-sources/1` manifest names the curator, vintage, registry
SHA-256 and exactly three sources keyed by `opid`, `county` and `eia`.
Each includes its receipt, release, terms, acquisition method, classification,
availability, half-open validity and raw object metadata. The registry must
authorize the exact URL, list `fpline.identity-sources` in `parser_ids`
and bind the terms to the source's own slash-separated artifact scope.
The BD-049 pending notice cannot serve as a licence, terms or robots reading.
An OPID card can use `{yyyy-mm}` for its dated folder or pin that folder
directly. Only the canonical OpIDs workbook in that folder qualifies.
OPID requires a manual receipt. NPMS county mileage and the EIA-176
company table require keyless bulk access with explicit automated permission.
The reader checks these bindings offline. Its caller must authenticate the
review, source rights, CAS custody and served anchor.

Each source selects one table, header row and ordered pairs of field name and
published header. The two PHMSA tables require XLSX. EIA also accepts a UTF-8
company CSV with a header in record 1. Extra populated columns, formulas in
the selected table, changed headers and incomplete rows refuse the parse.
`tests/test_identity_sources.py` contains executable synthetic examples of
all three schemas, including optional `flag:*` operator fields.

`--evidence ROLE:ROW:FIELD` selects an Excel row or logical CSV record
(one-based, including the header). It emits one snapshot for
`admitted_crosswalk_history`, including the same reviewed three-source manifest
as `--manifest-only`. The caller supplies any independently established issuer
assertion. The reader never creates one.

`--candidates` accepts JSON with the existing comparison `policy` and `query`
objects and a nonempty selection of `opids`, `eia_rows`, or both. Pass the
result to `fpline ratebase screen run --recipe crosswalk_candidates
--crosswalk-file FILE`. Only positive miles contribute states and counties.
Zero miles and absent observations remain distinguishable. Each selected EIA
row retains its company ID and year, and contributes its published name.
The company state cannot stand in for mileage coverage. The native engine
owns normalization, comparison, blocking and policy validation.

### Source identity and historical reads

`identity` keeps company UUIDs distinct from key-point UUIDs. FERC CID, legacy
DBF respondent, PHMSA OPID, EIA-176 company, CER company name and CER key point
are separate issuer schemes. Identifier spelling is preserved; normalized name
agreement cannot become issuer-exact evidence. The Company, KeyPoint and
JurisdictionalRespondent records retain declared valid intervals, original
admissions and explicit evidence references.

Snapshot evidence retains source grain, source key and URL, raw SHA-256,
content and schema pins, parser/version, exact table/row/column, retrieval time
and physical validity. The OPID, NPMS county-mileage and EIA-176 company rows
must bind the matching source role in a BD-288 manifest and its independently
supplied review handoff. A full EIA report is not implicitly a company-table
row. Authenticating those captures, parser results and independent review
remains the source owner's responsibility. A source, raw content, schema,
manifest or review cannot omit its own material rights pin.

Filing evidence retains an actual guarded `FilingSelection`. It cannot replace
the selected fact's transitive source restrictions with a new label. Histories
require one original `FilingDecisionScope`; all imported selections must match
its world, context, principal and observation policy. The authority owner must
authenticate membership of admissions and query cuts in that context. Opaque
anchor names and numerical sequence comparisons alone do not prove ancestry.

## Outputs

Each surviving pair has all five feature outcomes and explanations: normalized
name, commodity, state and county Jaccard ratios, and coordinates. State/county
thresholds are explicitly admitted exact rationals. Continued-fraction
comparison handles their complete integer domain without cross-product
overflow. Coordinates use bounded integer latitude/longitude microdegrees,
an explicit reference and per-axis angular tolerance, with wrapped longitude.
Different references are unavailable; this is not a geodesic distance or an
implicit coordinate transform.

The receipt binds the query, complete declared universe, source pins, name and
comparison policies, implementation, feature details, every blocked ID and all
applicable block reasons. Counts form a complete canonical partition. Input
permutation changes neither the universe nor its result. The source owner must
freeze the original-cut universe before constructing this pure index; changing
that manifest is a different input, even when extra profiles are blocked.

`CrosswalkHistory::get` and `explain` retain the complete eligible candidate
universe, not only a winning score. `join` checks conflict before confidence:
issuer disagreement and distinct top candidate weights within two nats remain
conflicted (248). Issuer-exact links have confidence one absent contradiction.
Statistical scores retain their proposed state, including the 0.98 threshold,
but remain Estimated for decision use without the independent audit; an
unsupported join refuses 210 even when its numerical posterior is near one.

`history::project_crosswalk_calculation` combines several retained reads with
actual filing selections, additional source restrictions and all original and
current sender labels before invoking a domain callback. The callback can join
each authorized view at its required floor; a hidden losing candidate suppresses
the whole combined calculation before another row's conflict or missing-input
diagnostic. Views and decision joins retain their original scope, cut and valid-at
time so the composition owner can check them against its selected filing period.
This crosswalk-side helper does not create a forbidden dependency from a
Ratebase kernel to Survey, or itself qualify the downstream calculation.

## Invariants

Explicit retirement and supersession events preserve predecessors, sources and
authority evidence. They never rewrite links. Cyclic supersessions remain
conflicted. Appends cannot revise a published sequence, and later entity aliases
and links do not alter an earlier eligible view. A requested link cannot fall
back to a different winner. Each respondent's declared form must be supported
by an actual selection for that CID and company. Source receipts must precede
the original derived-record admission; overlapping availability intervals do
not establish definite chronology.

Current disclosure covers company and respondent records, source and review
manifests, fitted-model and registry inputs, losing candidates, retired rows
and lifecycle authority. Hidden material suppresses the whole operation before
schema, provenance, temporal, conflict or score diagnostics. The cached
`CrosswalkRead` repeats that guard and retains its original sender taint on each
projection or join. An already released view is not a continuing grant.

All reductions follow canonical feature or candidate order. Logarithms and
exponentials use the sole `fpline_core::det` boundary. Models, scores and fitting
receipts bind the matching implementation. Name-policy identity binds both the
normalizer and its frozen Unicode tables. Runtime behavior uses neither host
Unicode tables, locale, filesystem, network, wall clock nor randomness.

## Refusals

Broken evidence chains refuse 246, missing source-rights coverage 344, unknown
original availability 221 and future original availability 208. These are
existing refusal codes. A derived receipt is neither durable CELL-FIL admission
nor proof that a company is the physical operator of a pipeline or point.

## Determinism class

The numerical output class is BitwisePortable under the core arithmetic
contract. Cross-platform execution remains pending. This is not an interval
error bound or statistical audit. Source admission and disclosure belong to the
owning evidence/history boundary; the pure kernels assume access to their inputs.

## Evidence class of outputs

A candidate-pair receipt is not `history::candidate_input_digest`. An owner must
admit the comparison evidence, bind the actual identifier, entity, validity and
source references, and score that historical input before requesting a guarded
join. This numerical API never authenticates source features, promotes a
statistical match or grants disclosure.

## Validity domain

### Bounds and errors

EM accepts at most 65,536 observations and 1,000 iterations. The complete roster
has at most the five named features. Names and suffixes are bounded at 4,096
input bytes, and a policy holds at most 64 distinct canonical suffixes.
Candidate indexes accept at most 4,096 profiles, 4,096 members per observed
feature set and 262,144 members across the declared universe.
`MatchError` and `NormalizationError` report schema, domain, pin, convergence
input and representation failures. They are library errors, not invented
FPLINE refusal-registry entries.

## Oracles

The synthetic Rust regressions cover the bead's exact one-fifth posterior,
exact two-thirds Jaccard overlap, missing terms, permutation, contribution sums,
source pins, EM degeneracy and tiny complementary responsibilities. The separate
Fraction and 90-digit Decimal reference script verifies frozen arithmetic
expectations without importing the candidate implementation. Name regressions
cover decomposed accents, Greek combining iota, Hangul, full case folding,
suffix boundaries and explicit Unicode/policy bounds. The table generator is
reproducible Unicode data generation, not a source-identity oracle.

Candidate regressions cover exact threshold boundaries beyond safe cross-product
width, missingness and vocabulary mismatch, source and policy substitution,
half-open validity, incompatible coordinate frames, longitude wrapping,
same-ID rebinding and a complete 800-profile partition.

Source/history regressions use actual guarded FilingHistory selections alongside
clearly synthetic snapshot handoffs. They cover original-context isolation,
form/CID evidence, availability, explicit and cyclic lifecycle changes,
same-cut replay, hidden losing evidence, source revocation, missing provenance
and refusal precedence. They do not substitute for the official source audit.

## Known gaps

The offline reader depends on authorized source capture and independently
reviewed inputs. Missing registry entries or unresolved terms prevent use
with the official releases. The Wave 25 service scenario exercises
`alignment xwalk get` and `alignment xwalk explain` with synthetic records.
Official-source replay, complete filer coverage and the independently labelled
BD-073 audit remain prerequisites for the corresponding data and identity gates.
