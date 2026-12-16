# fpline-tariff contract

- **Authoring bead:** `BD-089`
- **Earliest consuming bead:** `BD-092` (`fpl-bd-092-ypt`)

## 1. Purpose

Implement the shared, pure oil-index ceiling arithmetic in BD-089, consumed by
the BD-079 movement decision path. `ceiling::next` multiplies the prior ceiling
by the published notice multiplier and rounds once to USD 0.0001 per barrel.
An exact half-way product retains both candidates and remains undecidable for
any use requiring one ceiling. The same function is available to every caller;
there is no separate gym formula.

This is a bounded M0 arithmetic slice. A source citation identifies supplied
evidence; it does not authenticate the source or establish operative authority.
The dated movement adapter is responsible for applicable basis, effective dates,
legal status, source disclosure and the separate filed-rate and PCT decisions.


`assess_movement` connects this shared function to actual retained legal interval
selections and the neutral BD-409 rate-basis handoff. It checks movement grain,
knowledge cut, operative source status, the separate price roles, notice vintage,
physical basis and annual reset eligibility before producing an internal,
`screen-only` assessment. It does not create a registered persistent record.


`screen_pct` adds the separate signed preliminary percentage comparison test.
It consumes an opaque validated movement plus actual selected annual Form 6
Page 700 line 9 amounts. It calls the shared `fpline-money::pct::evaluate` implementation reexported by
`fpline-regscreen::pct`, then formats six decimals. That shared function computes
both percentage changes and the signed gap exactly and compares with ten
percentage points.
A ceiling-rule result never substitutes for this preliminary screen or a docket
outcome.

## 2. Inputs

- `CeilingCents`: a nonnegative exact USD `Price`, a complete cited `BasisRow`,
  and its validated integer count of hundredths of a cent per barrel. The price
  denominator must be `liq_volume`, identify that row, and have `Unit::Barrel`
  with a `Liquid` definition. Gross, net, temperature and observed constructions
  are retained. Cubic metres and a different basis are never implicit barrels.
- `CeilingOperand`: the prior ceiling and its own `SourceIdentity`. Callers must
  establish the ceiling role; a prior filed rate is not a substitute seed.
- `NoticeMultiplier`: a nonnegative decimal at exactly six declared places and
  its source identity. The published decimal is required; a reconstruction with
  a different declared precision is rejected, even if it would round similarly.
- `CeilingRules`: the supported `oil-index-ceiling-v1` rules and
  `ceiling.nearest_hundredth_cent@1` rounding identity. Constructors reject every
  other pair. The function digest comes from the actual kernel source bytes and
  cannot be supplied by a caller.

Each source reference is nonempty, at most 4096 UTF-8 bytes, has no control
characters, and has a nonzero digest. The denominator row's source obeys these
same checks. Values and input units use the nonnegative range of `i128`; exact
decimal input scale is bounded by `Price`'s existing maximum of 38. Conversion
to hundredth-cent units must be exact and representable.


### Dated movement inputs

`MovementCeilingSpec` carries a current `SelectedMovementBasis`, an explicit
indexed, non-index reset or initial-rate seed, optional proposed rate and evidenced
grandfathered floor, applicable notice, index year, fixed reporting UTC offset,
evaluation time, source-owner mapping admission, rules and sender restrictions.
Each basis handoff retains its actual `LegalIntervalSelection` sources. Rate
operands retain selected Rate payloads plus the admitted movement, schedule,
component and complete denominator row.

A `SelectedIndexNotice` binds an actual operative FERC Notice selection to its
accession, version, year and explicit six-decimal `NoticeMultiplier` extraction.
The extraction carries its own `FilingAdmission`; its source reference and digest
must identify that exact selected notice. This is an admitted source-owner term,
not a parser or source authentication facility. A Notice Clause can carry the
underlying published text. Ordinary bounded fractions are not abused to represent
an index multiplier greater than one. Mapping and extraction admissions must be
available by the knowledge cut and have valid nonzero admission witnesses.


### PCT inputs

`PctRequest` retains a `MovementCeiling`, immutable `PctCostRules`, optional
earlier and later `FilingSelection` values, and sender taint. The rules pin the
same CID, filing decision scope, knowledge cut, vintage policy, index year,
reporting offset, exact earlier/later cell and parser identities, source-owner
mapping digest and mapping admission. The required cost periods are the two
calendar years immediately preceding the movement's index year. Each binding
must identify Form 6 Page 700 line 9 or an explicit admitted XBRL equivalent;
no local-name heuristic supplies that equivalence.

Two printed bindings are supported, as are two XBRL bindings with exactly the
same dimensions. Printed/XBRL transitions and differently dimensioned XBRL
records need an additional admitted comparability mapping and are refused by
this slice. The two years need not share an actual issuer filing ID or vintage.

The PCT arithmetic reads the selected filed monetary line 9 amounts. It retains
the source raw token, precision metadata and full selection lineage. Unknown
source precision refuses through the shared exact-money boundary; missing, nil
and withdrawn amounts are retained as typed unavailable inputs. There is no
blank-to-zero interpretation in this path.

## 3. Outputs

`CeilingOutcome` retains the original ceiling Price and its full basis, both
source identities, the published multiplier, rules version, rounding identity,
function digest, lower and upper nearest-rounding results, exact rounding
witnesses, and a canonical receipt fingerprint.

The rounding witnesses preserve the discarded exact fraction using the shared
wide arithmetic representation. An unrounded product is never narrowed to an
`i128` Price before rounding. For a non-tie, the two results are identical and
`single_value` returns that ceiling. For an exact half, the candidates are the
two adjacent hundredth-cent units and `single_value` returns `RoundingTie`.

`canonical_bytes` is a versioned arithmetic receipt, not a new registered
persistent `oic_` record, `LegalFact`, Claim, qualification receipt or export.
The kernel's getters are usable by callers already holding these supplied
inputs. A wrapper that adds named or restricted evidence must preserve and
reapply its own aggregate disclosure guard.


`MovementCeiling` is opaque and retains the complete input specification. Its
`project` method rechecks current source rights before releasing a
`MovementCeilingView`. The view distinguishes prior ceiling, prior filed rate,
proposed rate, reset base, grandfathered floor, arithmetic outcome, ceiling
comparison, change classification, required decrease disposition, and each
consumed legal status with refund conditions. Filed proposals remain identified
as Filed; they do not establish an operative rate or discharge an effective
decrease. `require_ceiling_rules` checks only the supported mathematical screen;
`require_assured` always refuses while this path is unqualified.


`PctScreen` is opaque and reprojects through the combined legal/filing guard.
Its authorized `PctScreenView` retains the movement assessment, rules, both
original selections, exact rate and cost percentage changes, signed gap,
six-decimal display with rounding witnesses, state and receipt fingerprint.
States distinguish below threshold, above threshold, undecidable with reasons,
and not applicable. An exact gap of ten percentage points is undecidable even
though its numerical components remain available. Missing rates/costs and zero
denominators remain explicit. Non-indexed movements and movements with no filed
increase are not applicable. `require_assured` always returns `ScreenOnly`.

## 4. Invariants

1. USD/barrel ceiling units are USD 0.0001. They are never confused with
   `Money`'s USD 0.01 minor units.
2. Every operand is exact. There are no floating-point inputs, intermediate
   products, epsilon comparisons, implicit FX, guessed units or omitted sources.
3. The published multiplier has exactly six declared decimal places. This
   constructor cannot select or authenticate the applicable notice.
4. Rounding is nearest at scale four, once per index year. Exact halves are
   retained as two candidates. No convenience method silently picks one.
5. Chained years use the preceding rounded result with its receipt as an input;
   a combined multiplier with only final rounding is a different computation.
6. Numerical comparisons require the complete same denominator row. Sharing a
   name does not collapse different physical bases or source identities.
7. Receipt identity includes every supplied source, declared Price scale, full
   basis definition and source, rules and function identity, output, and exact
   rounding witness. A source substitution cannot leave the identity unchanged.
8. `ceiling::next` is the single ceiling formula. It makes no statement that a
   filed rate is effective, a legal action is permitted, or an oracle has passed.


9. Basis evidence must resolve to the actual selected legal facts and match the
   source digest, vintage, locator and status witness. Every selected status
   interval is checked; a supported label cannot promote a Filed authority.
10. A prior ceiling must come from an IndexCeiling record. Prior and current
    rates require their own rate records. All selections use the same world and
    knowledge cut and the exact declared movement intervals. Prior and current
    movement keys match and their intervals are adjacent.
11. The movement interval lies within the explicitly offset July index year.
    A prior ceiling or non-index reset can enter one annual multiplication only
    when its actual legal effective start falls in the preceding index year. A reset inside
    the current year or with missing intervening years is refused; it is never
    silently compounded. Initial-rate assessment requires an actual effective start in the current
    index year and establishes its base without an additional proposal, notice
    or grandfather floor. Evaluation time cannot exceed the knowledge cut.
12. Required decreases use the underlying rate's legal effective start, not the
    start of a sliced query interval. The July deadline is inclusive. A
    grandfathered floor can limit a required decrease but cannot authorize an
    increase above the nominal indexed ceiling.
13. The union of restrictions includes the complete legal query, nonwinning
    selection evidence, mapping admission, notice extraction admission and
    sender taint. Named TypedValue access and internal disclosure are required
    before semantic inspection. Cached results retain inputs, not access grants.


14. PCT uses `100 * (proposed / prior_filed - 1)` minus
    `100 * (later_filed_L9 / earlier_filed_L9 - 1)`. Signed costs are used as filed
    when the earlier amount is nonzero. No absolute value, revenue/COS
    prerequisite or computed-COS substitution enters this formula.
15. PCT compares the exact signed rational gap with ten before independently
    rounding each displayed value to six decimals under the explicit display
    rule. A displayed 10.000000 can correspond to below, above or an exact tie.
16. PCT checks all supplied filing grains, scopes, cuts, vintage policies,
    extraction identities and original-decider availability inside one guard
    covering its movement, filing, mapping and notice evidence. A public winning
    amendment does not erase a material restricted predecessor.

## 5. Refusals

| Condition | Result |
|---|---|
| Currency other than USD | 182 `CurrencyMismatch` |
| Non-barrel or incompatible exact denominator/basis | 180 `BasisMismatch` |
| Negative value, unsupported rule, non-six-decimal notice, invalid source | Typed invalid-input error |
| Prior Price not exact at USD 0.0001 | Checked `PrecisionLoss`; no automatic rounding |
| Unrepresentable final amount | Checked `Overflow` |
| Single-value request for an exact half | Typed `RoundingTie`, with both candidates retained |

The kernel assigns no fabricated legal refusal number to a rounding tie.
Movement-level 706, 707, 221, 222 and 272 belong to the dated source/authority
assessment; an arithmetic result alone cannot supply those decisions.


The movement adapter additionally reports 221 for a missing applicable notice,
222 for insufficient actual legal status, 272 for an unresolved or missing basis,
208 for an admission unavailable at the cut, 706 for an indexed ceiling breach,
and 707 for an overdue required decrease. These are diagnostic outcomes; this
slice does not resolve a production legal proposition or authorize a charge.
Wrong movement, year, cut, source binding, price role or unsupported reset timing
is a typed input error. Unauthorized aggregate reads return the common suppressed
projection without revealing semantic errors or a result fingerprint.


PCT returns 103 for incompatible source joins, 182 for non-USD costs, 184 for a
nonmonetary cost input, 202 for unknown source precision, 208 for unavailable
mapping evidence and the shared disclosure refusals. Missing/nil/withdrawn facts,
a zero prior rate or earlier cost, and exact threshold equality have explicit
undecidable states. Checked arithmetic or display-range overflow refuses; it
never falls back to floating point or a guessed display.

## 6. Determinism class

Exact. The arithmetic and canonical receipts are exact and deterministic over identical
inputs and implementation bytes. Fixed-width little-endian integer fields,
length-delimited UTF-8, fixed enum tags and raw digests define the receipt. No
`Debug` formatting, map iteration order, process clock, network, filesystem I/O
or runtime context enters the computation. `include_bytes!` binds the kernel
module at build time.

Equivalent decimal representations produce identical numerical ceilings and
rounding fractions, while retaining distinct receipt identities when the source
Price representations differ. The module-source digest is an implementation
identity, not an attestation of executable bytes or of the shared arithmetic
dependency. Build and gate owners must also bind the applicable dependency
revision and independent replay evidence.


Movement identity binds the complete basis handoffs and selected evidence,
role-tagged rates, all physical denominator definitions and their sources, mapping
and notice extraction admissions, exact notice term, year, offset, evaluation
time, sender restriction, movement implementation source and arithmetic receipt. Canonically sorted selection
identities make basis citation ordering irrelevant while retaining duplicates.
The assessment takes an explicit evaluation time and reads no process clock.


PCT receipts bind both adapter and shared numeric-kernel source, complete
mapping rules, full filing
coordinates and extraction identities, each selection and fact identity, the
movement receipt, combined sender restrictions, exact rational components,
state, display rounding identity and witnesses. Rendering uses half-even only
for display; threshold comparison never consumes a rendered number.

## 7. Evidence class of outputs

The output is derived exact arithmetic over explicitly supplied inputs. Source
references are provenance, not independent proof of admission. No constructor
claims authenticated issuer evidence, a valid applicable notice chain, a legal
disposition, a production gate, or reproducibility assurance. There is no
caller-controlled assurance Boolean.

Synthetic tests and values stated in a bead remain specification tests. Their
agreement cannot qualify KA-RB-02 or establish source extraction accuracy.

## 8. Validity domain

One nonnegative USD/barrel prior ceiling, one published six-decimal nonnegative
multiplier, one explicitly supplied liquid-volume basis, and one rounding step.
Gross/net and physical conditions are carried exactly as declared; no conversion
between them occurs. A zero multiplier or zero prior value has an exact numeric
result, but this does not establish a legally applicable notice or rate.

The enclosing movement path must select the governing notice by effective date
and knowledge cut, preserve rate and ceiling roles, determine basis and reset
applicability, and retain non-final status and refund exposure. Docket outcomes,
PCT and revenue/COS have separate meanings and are not inferred here.


The movement adapter supports one complete interval with stable rate values;
a rate change within that interval requires a split. Aggregate selection and
segment bounds are checked before derived allocations. Initial assessments and
non-index assessments reject inapplicable notice/floor inputs. Non-index reset
bases require an operative current rate. A Filed-only indexed proposal may be
screened arithmetically while its nonoperative status remains visible.


PCT is limited to a filed indexed increase with a nonzero prior rate, two
comparable annual filed USD costs and a nonzero earlier cost. Signed cost amounts
are permitted. Exact rationals and six-decimal displays must be representable in
the existing checked arithmetic domain. A successful screen supplies no legal
finding, protest disposition, dollar exposure or production assurance.

## 9. Oracles

`tests/ceiling.rs` contains synthetic and bead-specification regressions:

- the supplied Epping numerical example and its 72-value rounding window, with
  the prior filed-rate and wrong-notice substitutions kept distinct;
- exact halves and the last exact digit on each side of a half;
- scale-four units, equivalent decimal representations, source scales and
  strict published notice precision;
- zero, negative, currency, unit, physical-basis and source-identity boundaries;
- wide intermediates near `i128::MAX`, and genuinely unrepresentable results;
- a bounded independent integer quotient/remainder oracle, half-unit error
  bounds and monotonicity of both candidate ceilings;
- per-year rounding, order-independent replay, receipt source sensitivity and
  actual source-file function identity.

These tests do not contain the sealed independent BD-061 notice chain or all
BD-062 SFPP/Epping movement captures. They are not official-source goldens.


`tests/movement.rs` builds actual LegalFacts and LegalHistory selections. Its
synthetic regressions exercise the Epping specification values, explicit notice
extractions, source and status binding, incorrect price roles, basis/cut/movement
mismatches, annual resets, initial and non-index cases, required-decrease timing,
grandfathered floors, rounding ties, fingerprint identity and current disclosure
on both calculation and cached projection. They are not sealed official captures.


`tests/pct.rs` uses actual FilingFacts, FilingHistory selections and opaque
movement assessments. Regressions cover signed changes, exact threshold/display
ties, rate and cost applicability, missing values and zero denominators,
source precision, source-grain/cut/policy/admission mismatches, deterministic
identity, both source families' current rights, influential filing predecessors,
mapping and notice permissions, hidden-input diagnostics and cached reads.

## 10. Declared July rollover population (BD-079 increment)

`freeze_rollover_inventory` validates an owner-declared inventory of indexed
movements active immediately before the July boundary.
`reconcile_rollover` joins that inventory to actual opaque `MovementCeiling`
assessments in both directions. Both calls return guarded, opaque calculations;
`RolloverInventory::project` and `Rollover::project` repeat current disclosure
checks against their complete retained sources.

Each `RolloverAnchor` carries an actual operative `SelectedMovementBasis`,
selected `IndexCeiling` and selected filed rate. The selected movement interval
ends exactly at July 1 under the declared reporting offset. The existing movement
owner validates the basis citations, price roles, issuer, world, cut, schedule,
component, full physical barrel basis and operative status. An equal numeric
amount from another record cannot replace the anchored rate or ceiling.

The population binds its explicit identity, carrier, index year, reporting
offset, knowledge cut, mapping admission and sender restrictions. Its
`InventoryTiming` reports `RetrospectiveAtCut` whenever the cut is on or after
rollover, even when the underlying sources have earlier dates.
`BeforeRolloverAtCut` describes a knowledge state whose cut precedes the
boundary. Neither state is an independently witnessed historical precommitment.
The admission must be available at the same cut as all retained selections.
Every supplied assessment must also share one exact rule-evaluation time.
The result exposes that time as `evaluated_at`, which may precede the knowledge
cut for an explicit retrospective calculation. A mixed pre-deadline/post-deadline
population refuses before grouping, after disclosure. An empty assessment set
has `evaluated_at = None` and supplies no evaluated population decision.

Reconciliation preserves the complete declared baseline:

- A supplied assessment beginning exactly at July 1 must consume the same prior
  basis handoff, actual legal selections, prior ceiling and prior filed rate.
  Its source roles, mapping and physical denominator identities must match.
- Every baseline movement produces a row. A wholly missing assessment or
  evidence beginning after July 1 produces
  `Undecidable(MissingBoundaryAssessment)`. Later intervals remain visible as
  later evidence; they cannot repair the boundary decision.
- Valid boundary assessments retain increase, decrease required, decrease filed,
  unchanged and changed-basis states. A no-proposal assessment can distinguish an
  unchanged supplied case from a missing required decrease. This does not prove
  that the input set contains every filing.
- An exact ceiling rounding tie remains undecidable and retains both numerical
  candidates. Grandfathering, legal status and decrease timeliness stay in the
  original movement assessment.
- Current movement grains absent from the declared baseline appear separately in
  `entrants`. They are new **to this declared inventory**; the library does not
  infer that those movements were newly created. An explicitly empty declared
  baseline is allowed under the same admission and disclosure checks.
- Missing evidence never establishes retirement. No retirement classification or
  undocumented retirement-source schema is invented by this adapter.

A grain includes carrier, endpoints, service **or** tariff item, and customer
scope. Duplicate baseline grains and overlapping intervals within a current
grain refuse. Service/item ambiguity and all-customer/specific-customer overlap
refuse instead of silently joining by endpoints or double-counting. Distinct
current intervals for one exact grain are sorted and retained. Their independent
assessments do not constitute a new order-driven rate-history reconstruction.

Every matched row reports signed differences in USD 0.0001 per barrel while
retaining the full physical denominator:

- `filed_rate_change`: supplied proposed rate minus the anchored prior filed
  rate; unavailable when no proposed rate was supplied;
- `ceiling_change`: lower and upper applicable ceilings minus the separately
  anchored prior ceiling;
- `ceiling_headroom`: lower and upper applicable ceilings minus the anchored
  prior filed rate.

For example, prior ceiling 100, prior filed rate 80 and applicable ceiling 90
give ceiling change −10 and nominal headroom +10. The two baselines never
collapse into one number. Nominal headroom is not authorization to charge and
does not replace the retained grandfathering or rule comparison.

`RolloverCoverage` reports the declared denominator, rows assessed at the
boundary, rows missing at the boundary, baseline rows with later evidence and
unmatched current grains. `population_scope()` is always
`declared-inventory-only`. `require_ceiling_rules()` refuses an incomplete
baseline and applies the existing 706/707/tie checks to every supplied boundary,
later and entrant assessment. It does not certify a complete census or tariff
effectiveness. `require_assured()` always refuses.

The aggregate guard includes baseline sources even when their assessments are
missing, unmatched entrant sources, all influential legal predecessors retained
by each selection, inventory/notice/movement interpretation restrictions and
every sender restriction. Hidden sources suppress the complete result before
row counts, joins or semantic diagnostics. Cached reads recheck the same union.

Fingerprints bind the implementation, declared population, admission, cut,
complete source selections and all supplied movement assessments. Baseline and
arrival-order permutations preserve output order and identity. Input counts,
total selected segments and scope-comparison work are bounded.

`tests/rollover.rs` uses real admitted synthetic LegalHistory selections to
exercise omitted movements, empty baselines, unmatched entrants, decrease and
no-filing cases, alternate basis, later-only evidence, rounding ties,
grandfathering, separate delta baselines, source substitution, exact movement
grain, duplicate and ambiguous scope refusal, admission timing, current source
rights, hidden diagnostics and deterministic permutation. These are library
regressions, not independently captured official fixtures or a July census.

## 11. Known gaps

These arithmetic and movement slices do not close BD-079 or BD-089. Their independent
official captures, all SFPP and Item 310 comparisons, automatic dated-authority acquisition,
production extraction/comparator replay, shared-path absorption comparison,
candidate-cut multiplier and movement witnesses, registered CLI, FMT-TESTLOG-1
evidence and CAS retention must be completed by their owning paths. No M0
KA-RB-02 PASS or tariff-effectiveness claim follows from these unit regressions.

Docket exceptions, source-backed retirement and next-disposition events,
population completeness and the all-filer July audit, same-year reset comparisons
and order-driven ceiling recomputation remain separate work.
The explicit admissions are trusted in-process handoffs; authenticated mapping,
notice-term storage and source acquisition remain upstream responsibilities.

## 12. Who keeps a saving (BD-124)

With both service features enabled, an operator can ask
`fpline tariff capture show --term fuel.C001060.2025` for the reviewed annual
Page 520 term, or use an owner-declared term such as `transport`. The optional
`--as-of` anchor selects knowledge time. Access still depends on the reader's
current typed-value and free-text permissions. The output includes the class,
holding period, principal share, legal fact and locator, evidence hashes and
the ten false flags. The `cat_` suffix is BLAKE3 of the canonical `capture`
object. No one can supply an amount, status, fraction or legal text via this read.

Deployment version 16 adds a `tariff_captures` array to version 15. Each entry
binds one `reader` and `term` to the selected `expected_fact` (`lf_`) and
`mapping` from `fpline_service::tariff_capture::mapping_handle`. The latter
identifies a governed JSON source. Its exact fields are

| Field | Meaning |
| --- | --- |
| `schema` | `fpline.tariff-capture/1` |
| `term`, `instrument` | Exact term and legal instrument identities |
| `interval` | Half-open pair of integer Unix seconds |
| `review_sha256` | Annual manifest hash for fuel, otherwise null |
| `selector` | Revenue/COS eTariff clause selector with source SHA-256, record key, clause ID, decoded byte offsets and original tag |
| `rule` | `fixed_retention`, `tracker_with_true_up`, `cos_embedded`, `contract_fixed` or `pass_through` |

The service verifies the mapping, legal selection and retained XML at the
same cut. For a single fuel version the plain-text record must cover the
whole reviewed service year. For an amended year, use
`fpline.tariff-capture/2` with the same term, instrument, calendar-year
interval and review hash. Replace the top-level rule and selector with
`segments`, an ordered array of 2 to 128 objects. Each supplies exactly
`expected_fact`, `rule` and `selector`. The deployment pins the first
fact and the complete mapping. The legal history supplies the dates. Each
period must match the reviewed record, text span and half-open UTC dates
for that service. A gap, conflicting version or inaccessible input withholds
the entire interpretation.

For a configured reader, `prover fuel show` embeds the same annual result
under `tariff_capture`. The raw review and its coverage describe the source
panel alone. A missing interpretation leaves the term in system value.
An amended year returns `disposition = segmented`, a dated `cat_` per
segment and null annual `cat_id` and `capture`. A monthly request still
shows the annual evidence. Neither request supplies a monthly allocation,
a tariff determinant or an inferred tracker settlement.

Use `Objective::record_schedule` with one signed benefit per exact legal
period. For example, a 50 Dth saving under fixed retention followed by
a 9 Dth loss under a tracker assigns 50 Dth to the owner and −9 Dth to
shippers. An annual total of 41 Dth alone cannot establish those amounts.

`capture::Objective` keeps signed energy, USD minor units and CAD minor units
separate. The shipper keeps tracker principal. A positive open balance is owed
to shippers. Signed owner timing and interest use independently supplied,
preregistered provisional and low/mid/high settlement factors. A sign change
is visible via `stable_sign`. The basis-linked calculation is a laboratory
illustration only. A fitted share or unqualified negotiated formula cannot
establish a claim. KA-TRF-03 authority remains with M2.

The `filing_fuel` and `filing_ceiling` integration tests feed synthetic
service replies into `tests/e2e/tariff_capture.sh` and retain the validated
testlogs in CAS. Official panel coverage and independent qualification remain open.

## Prior-period measurement adjustments (BD-112)

The `correction` module selects a governing tariff clause for the original
production month. A deadline is exclusive. For a six-month submission
window after March 2027 the last eligible day label is September 30.
The cutoff is October 1 at midnight or 09:00 Chicago time, according to
the clause. A missing boundary holds the decision. Missing text exposes
the six-plus-three-month assumption for comparison only.

The service adapter is limited to a pinned simulation. Use an isolated
daemon data directory, `--simulation-world sim.w7kq2ma.3e81c0d9` and
`--meter-plan PLAN BLAKE3`. The `plan` function in
`tests/e2e/bd112_correction_windows.py` shows the full input shape.
The operator supplies a fixed evaluation instant and verification expiry
per point and month. A restart must retain the rules and times bound to
recorded tickets. Only this explicit simulation startup gives the local
operator measurement authority.

Commit the original reading to `meas.vintage.commit` as vintage zero.
A subsequent ticket at `pt_syn_PT-100` reserves OB-PPA and remains
outside the effective series. For claims named as in the fixture, run

```sh
fpline prover ppa check --point-or-meter PT-100 --production-month PM2027-03 \
  --source-vintage clm_mar_v1 --expect-predecessor clm_mar_v0
fpline prover ppa prepare --point-or-meter PT-100 --production-month PM2027-03 \
  --source-vintage clm_mar_v1 --expect-predecessor clm_mar_v0 \
  --key fpline1:sim.w7kq2ma.3e81c0d9:ppa:CTR-42:PT-100.clm_mar_v1:PM2027-03:g0
```

Pass the returned `ppa_ref` as the sole argument to the daemon RPC
`meas.vintage.commit`. Adoption compares the predecessor again and
records the superseding ticket and signed Dth change in one batch.
`obligation list` shows reservations and their outcomes. A late prepare
records a dispute and returns 142. A close requires a complete month of
verified tickets, the system ID and a balanced simulated title. The
close receipt includes each governing window and the earliest last
eligible day. There is no final settlement by timer.

The frozen producer covers all twelve complete monthly closes, with
the March case also exercising corrections across a daemon restart.
Independent source review, integrated close qualification and any
compensating bill or accounting entry require separate evidence.

## Preparing a simulated bill

An M1 daemon started with a pinned simulation and a meter plan containing
`billing` enables two additional roles for its local operator. The
`plan` function in `tests/e2e/bd126_billing_trueup_refund.py` builds the
input from the frozen March examples. Agreement rows bind the commercial
system, shipper, point, service dates, meter boundary, share, tariff
schedule and determinant policy. Tracker rows specify the filed fraction,
permitted range, deadline and opening balance. Amounts in the plan use
reduced rational strings. A tracker linked to agreements must reconcile
its actual basis to their closed volumes. The tracker records each
close root. Each linked bill cites that same tracker receipt. A recorded
preparation pins the whole plan across restarts.

After committing the provisional measurement close, use the matching
tracker and agreement. The corresponding `check` commands omit the key
and leave the ledger unchanged.

```sh
fpline tariff true-up prepare --trk trk_billing --period PM2027-03 \
  --key fpline1:sim.w7kq2ma.3e81c0d9:trueup:SYS-A:trk_billing:PM2027-03:g0
fpline tariff bill prepare --system SYS-A --shipper ship_one --agreement sa_A --month PM2027-03 \
  --key fpline1:sim.w7kq2ma.3e81c0d9:bill:SYS-A:sa_A:PM2027-03:g0
```

Keep the returned `bil_` reference as `ORIGINAL`. After adopting a
correction with `meas.vintage.commit`, prepare the signed adjustment.

```sh
fpline tariff bill prepare --system SYS-A --shipper ship_one --agreement sa_A --month PM2027-03 \
  --adjustment-of "$ORIGINAL" --source-vintage clm_mar_v1 \
  --key fpline1:sim.w7kq2ma.3e81c0d9:bill:SYS-A:sa_A.ppa.clm_mar_v1:PM2027-03:g0
```

Each adjustment cites the original bill, the preceding bill, and the
separate PPA preparation and adoption receipts. Its measured change must
equal the adopted difference times the agreement share. The signed lines
are the difference between rounded
cumulative totals. The billing example yields −51,898 cents and −623 Dth,
then +1,898 cents and +23 Dth. The reservation line stays unchanged.
The money summary carries USD minor units and input references only.

These are preparation receipts. They grant no authority to issue a bill,
file a rate or post to the books. The separately labelled refund example
uses the fixture's inclusive payment date, /365 convention and quarterly
compounding. Its amount never enters the monthly invoice. The simulation
adapter accepts single-version USD usage schedules, daily or monthly
reservation, a surcharge, cash or in-kind fuel and LAUF. An optional
`service_credit` row carries `contract`, `rate_cents`, and the hex frames
`event`, `schedules` (an array), `allocation` and `credit` from BD-816.
The row must cite a public outage on a service day and a binding
allocation to the same shipper and contract. Each right draws once from
the shared shortfall. An adjustment carries the citation forward and
charges only the difference. Overrun and release inputs remain library-only.
