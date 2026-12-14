# Prover calculation boundary

`fpline-prover` supplies pure calculations. It does not issue a LegalFact, admit
an external source, commit a schedule or allocation, post a PPA, close a ledger,
or declare a delivery gate passed. The service/coordinator remains responsible
for admission, current disclosure, authorization, posting, and durability.

## Exact point/day allocation

The allocation module implements the six PDA methods in plan §14.6 / BD-338:

| Method | Exact calculation | Difference owner |
| --- | --- | --- |
| OBA | Keep each shipper's committed schedule | The PDA's typed operator account, including a negative leg |
| Pro rata | Normalize the PDA's selected confirmed nomination or final scheduled weights | Authorized largest remainder or the named residual account |
| Ranked | Fill earlier parties up to their scheduled capacity in the PDA's confirmed priority order | The last party receives the remainder, including excess or a negative total |
| Swing | Keep every other party's committed schedule | The named swing party |
| Percentage | Multiply by fixed, nonnegative contractual fractions that sum exactly to one | Largest remainder |
| Theoretical / well-test | Normalize the cited nonnegative theoretical or well-test quantities | Largest remainder |

All allocations are signed integer counts of the PDA's positive settlement
quantum. All ratios are exact. Checked `i128` accumulation proves that the account
sum equals the measurement exactly. The result must cite the loaded
`TOL-ALLOCATION-EXACT` absolute-zero/Exact registry row; a numerical tolerance
never closes an allocation gap. Arithmetic overflow returns an error before any
receipt is returned.

Largest remainder truncates each signed share toward zero, orders the absolute
fractional remainders, and distributes the remaining signed single quanta. PDA
party order breaks ties. Fraction comparisons avoid overflowing cross products.
No other method silently opts into this rule. A nonzero measurement with zero
sharing weights refuses 101 unless the exact PDA names a lawful zero-weight
residual account. Zero measurement and zero weights produce zero allocations.

### Inputs and authority

`PdaAuthorization::from_selected` consumes a complete `LegalIntervalSelection`,
not a point-only status. One selected fact and witness must cover the entire
resolved GasDay. Its operative `Right` payload must name the point and commit
the complete `PdaContract` digest, including the quantum, quantity basis,
direction, component, method, determinant, ordered party roster, fixed shares,
rounding rule, and lawful residual account. The authorization retains its fact,
source hashes, status, whole-interval fingerprint, query cut, and refund
conditions. Ordinary legal conditions require an upstream discharge handoff and
are currently refused rather than assumed satisfied. A refund-conditional PDA
retains its refund conditions; this calculation cannot recognize revenue.

The request must use the same world and exact legal knowledge cut. A resolved
`fpline-time::GasDay` supplies the actual 23/24/25-hour interval and pinned zone
snapshot. Measurements, schedules, and weight witnesses must agree on world,
point/day, direction, component, quantity basis, and support. Measurements must
be available after the complete support; every input must be available by the
knowledge cut. The declared source scopes and admission/receipt commitments are
checked and retained, with positive source admission sequences no later than
the cut. These owner-supplied handoffs are not authentication or
disclosure grants; callers must resolve them before calling this kernel.

Neutral `ScheduledQuantity` records must carry committed schedule receipts,
positive and matching schedule vintages, unique party/record identities, and
nonnegative quantum-integral scheduled/bumped/EPSQ quantities. Confirmed and
theoretical weights retain their own explicit source vintages and receipts.
Unexpected, duplicate, missing, negative, or differently scoped weights refuse.
No unit conversion, rate integration, annual/monthly imputation, or fallback
source selection occurs here.

Existing S0 `sch_`, `ms_`, and `alc_` records are consumed/emitted unchanged.
Percentage and theoretical subtypes use S0's existing `Pda` method tag and are
distinguished by the receipt's full PDA contract. A schedule's `curt_` citation
and originating receipt pass through byte-for-byte to its allocation; Prover
does not reinterpret or supersede the curtailment event. An unapproved citation
scope refuses before output.

### Prepared results and correction vintages

Fresh allocation rows have `Provisional` state. A prepared correction has
`PriorPeriodAdjusted` rows with explicit `supersedes` identities. These tags
describe the neutral prepared record; they do not assert an issuer act, binding
admission, posting, or an exactly-once effect. Binding promotion is deliberately
left to the service's authorized commit path.

Receipts expose immutable references, canonical bytes, content digests, every
source witness, rounding decisions, lawful residual ownership, and an exact
Identity I witness. Independently permuted source rows produce the same bytes
when the PDA's contractual order is unchanged. `verify_identity` recomputes the
closure from the actual neutral output quantities and measurement.

`correct` requires the expected predecessor digest before calculating anything.
It accepts exactly measurement vintage v+1 under the same PDA fact/terms,
world, resolved day, settlement basis, committed schedule vintage and schedule
and weight commitments. Reusing a measurement identity, editing its vintage,
or changing the governing schedules refuses. The predecessor is borrowed and
never mutated. Knowledge time and sequence cannot move backward, and an
immutable anchor identity cannot acquire a different sequence or content
digest. The exact tolerance row cannot change across the correction. The
returned signed per-account new-minus-old quantities sum
exactly to the measured difference. Deterministic replay returns the same
witness; it does not claim exactly-once posting. The coordinator owns source
correction admission, production-month posting keys, late-window 142 policy,
idempotency/key-conflict 560, and the actual `ppa` effect.

### Authored validation

Tests include hand calculations for all six methods, OBA −5/0/+5, confirmed
versus scheduled determinants, positive/negative rounding, zero denominators,
PDA-authorized residuals, deterministic ties and input permutations, immutable
corrections, stale predecessors, source/basis/quantum/scope failures, actual DST
days, neutral-codec round trips, and a real LegalHistory interval handoff.

The authored synthetic property denominators are **1,000 point-days for each of
the six methods**, each with an independent integer oracle and correction sum,
and **1,000,000 seeded splits** against a separate quotient/modulo implementation.
These are tests to run through the repository's remote Rust execution path;
their presence is not evidence of execution or production qualification.

## E0 and E1 period reconciliation

The BD-162 reconciliation module consumes immutable, owner-admitted synthetic
period-total handoffs. Every observation carries its own Claim identity, source
digest, availability and positive admission sequence, exact Dth quantity and
registered energy-basis provenance. All terms must share the system, Sim world,
complete half-open period, snapshot vintage and knowledge cut, including the
retained anchor digest. Period totals remain indivisible; they are never
represented as invented single-day measurement-vintage records.

The physical equation is receipts minus deliveries, fuel, flare/vent, shrink,
linepack change and storage change. All seven terms must be explicit, including
zero terms; omitted measurements do not become zero. Linepack and storage
changes are signed. Tariff retention, recovery and tracker balances are absent
from this equation. The 1,000 receipts / 990 deliveries / +10 linepack example
therefore has zero physical residual regardless of a 10-unit retention charge.

E0 preserves the signed parity residual. Its variance is available only when
every component has a sourced standard uncertainty and an explicit, sourced
independent-error assumption covering the same period and cut. E1 applies the
diagonal-covariance weighted least-squares projection, returning adjustments,
the full posterior covariance matrix and chi-squared statistic. Zero residual
variance cannot be inverted. Missing covariance assumptions are not inferred.
All arithmetic is checked rational arithmetic in a fixed role order with
pairwise sums. The projected balance must close exactly against the actual
`TOL-PROVER-BALANCE-EXACT` registry row. The authority result is Exact; the
separately typed square-root display is DeterministicPerIsa and is excluded
from canonical authority bytes.

Results are always screen-only. `FlowEstimate::binding()` is hard false and a
binding request refuses 144. Cause attribution always refuses 104 at E0/E1:
physical loss, receipt-meter bias and delivery-meter bias remain unsupported
directions. A request to fix LAUF refuses 146. Negative residuals retain their
sign and set `measurement_reconciliation_required`; a negative balance beyond
uncertainty is explicitly measurement-dominated, never a physical gain.
Sealed simulator truth refuses 650 as either an observation or error model.
The M1 operator-source lane remains closed with 350; E2/E3 are unsupported.

Canonical receipts bind every operand, source and error-model witness, original
quantity precision, complete basis definition/provenance, knowledge cut,
tolerance registry and row digest, exact outputs, limitations and nonbinding
status. Input order cannot change the result. `reconcile_revision` requires the
retained predecessor digest, the next snapshot vintage, unchanged physical
support/basis and a monotone knowledge cut. An immutable anchor cannot name two
heads. Existing Claim identities cannot be changed or reassigned to another
role. The old result remains unchanged and the new-minus-old residual stays
signed; this is a calculation receipt, not a correction admission or posting.

The authored tests include KA-MEAS-01's registered ±1 Dth adjustment and 0.001
chi-squared tolerances, the covariance null direction, signed storage/linepack
balances, negative residuals, incomplete uncertainty and physical coverage,
sealed truth, source availability, zero admission sequences, basis and anchor
binding, deterministic input permutations, immutable/reassigned-Claim
corrections, zero variance and checked overflow. Independent Fraction arithmetic
reproduces the known-answer values; Rust execution remains pending the remote
runner. This slice does not materialize CELL-MEAS, create operator cases, supply
the source-admission service, or qualify GATE-MEAS/G-PROV deployment actions.
