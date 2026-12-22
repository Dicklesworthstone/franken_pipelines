# Crate Contract: fpline-gym-scored

- **Crate:** `fpline-gym-scored`
- **Layer (§42.2):** K
- **Subsystem (§42.3):** Hydrotest (scorer logic)
- **kLOC target:** 7.0
- **First ship:** M1
- **Authoring bead:** `BD-477` (`fpl-bd-477-c0v8`) for the M2 continuation slice
- **Earliest consuming bead for this slice:** `BD-191` (`fpl-bd-191-jz1z`)
- **Status:** Partial. Only the M2 finite D-24 calculation is implemented here.

## Purpose

Compute the continuation of a registered decision from each arm's attained
position. Preserve the distinction between fuel saved, owner cash and amounts
owed to shippers. The host holds the law, states and private evidence.

## Inputs

The `m2` feature takes the exact dated-event registration frozen at 7c5fa1f2,
the prospective decision date, each physically balanced service order,
equipment and dated liabilities, evidence observed on its clock, the paired
finite law and both preregistered successor rules. Units are Dth, USD,
anniversaries and civil dates. The only dependencies are core, formats,
time and units. The crate performs no I/O.

## Outputs

`Frozen::evaluate` provides paired cash paths, exact present values, support
bounds, remaining tail contribution, a dollar bound and a trigger for the
next registration. `replay_both` rechecks T and U states, rule version, source
receipts, timed owner and shipper payments and both contrasts. The resulting
`PrescribedReplay` binds its scope and both decisions with one digest.
`withheld` preserves booked payments and unresolved obligations without
assigning unsupported cash. These are scorer-side records.

## Invariants

- Both arms begin from the same dated position. Each successor receives
  only information available at its choice, on its own attained position.
- Each payment enters exactly one of the intervals through T, (T,U], or
  strictly after U. U equals T + K. Settle the refund before valuing U.
- Information sufficiency depends on evidence. The deadline, exception,
  late notice, response, inspection, vintage and reassessment retain their
  separate dates. The common reassessment remains open across U.
- Compare both contracts with one collection and renewal law. Apply the
  reset once. A discretionary disallowance cannot become earned recovery.
- Retain both policies and all three rates, including an adverse result.

## Refusals

A typed `Hold` identifies the failed control. Supply the original registered
input, attained states and recorded evidence before retrying. A rank-feeding
replay mismatch maps to FPLINE-REF-614 at the gateway. An unproven law,
insufficient horizon, unresolved duty, material omitted cash, changing sign
or failed policy contrast withholds the dependent comparison.

## Determinism class

Exact C0. Checked rational USD values retain all digits. The 100-anniversary
capacity recurrence uses common integer scales and reduces only on output.
Only K.5 display values round, to the nearest $10,000 with ties to even.

## Evidence class of outputs

Finite synthetic calculation with an exact support interval conditional on
its registered law. No sampled inference, operational advice, real-asset
qualification, integrated RegCo evidence, normalized G or ranked score.

## Validity domain

The pinned prescribed corridor, one prospective fuel expiry, two actions,
two successor policies, two possible paired draws and the frozen anniversary
calendar. The 180-day, 6+3-month and two-year clocks are rules of this
exercise. Cash outside the explicitly finite horizon requires a new law.

## Oracles

`fixtures/gym/dated_event/v1/registration.json` is pinned to
`2b2db12ce7ea15d6303e30c4a3d02351ec2a64ba78bb7d565d86ac498b3c32be`.
The independent BD-351 `answers.json` is pinned to
`e527ca2cc96528507922c5bc2ba7132dca2e5431fb2ec93d28b70785edaf6c4b`.
The host test `e2e_bd_477` compares the candidate with those vectors and
the separate full-cash reference in `tests/e2e/bd351_full_cash.py` from
`f8db8e37`, pinned to
`d302b4937e89335747f822f704003f793f58561868487480be5a2657aa7d6634`.

## Known gaps

BD-148 owns the scorer process and custody. BD-190 owns the authenticated
RegCo decisions and matched-position legality. BD-191 owns the selector
and integrated reversal claim. No local result substitutes for any of those
records. OPEN-VALUE-CONVENTIONS remains open. Conditional continuation
evidence cannot establish a release or confirmation rank.
