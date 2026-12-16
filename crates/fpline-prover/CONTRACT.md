# Crate Contract: `fpline-prover`

- **Crate:** `fpline-prover`
- **Layer (§42.2):** `K`
- **Subsystem (§42.3):** `Prover`
- **First-ship milestone (§42.3, §42.4):** `M1`
- **Authoring bead:** `BD-121`
- **Earliest consuming bead:** `BD-122`

## Purpose

Compare reported fuel and lost and unaccounted-for gas (LAUF) with reported
in-kind receipts. Compute tariff assessments and shipper credits separately
when the caller supplies a matching, admitted legal basis.

## Inputs

On an M0 + M1 daemon with the owner's Page 520 deployment and operator read
access, select a Form 2 CID and calendar period. Each non-total system member
keeps its own row. Repeat a read with the returned anchor via `--as-of`.

```sh
fpline prover fuel show --system C001060 --period 2025
fpline prover fuel show --system C001060 --period 2025-02
```

The pinned `fpline.page520.snapshot/3` extends the census roster with
`fuel_scope` and `fuel_concepts`. Choose `filing_preflight` for issuer data.
The mapping requires three keys, `fuel_used`, `retained_fuel` and
`retained_lauf`. Each has a unique printed `line` string and a `concept`
pair of namespace and local name, distinct from the four census lines.
If the snapshot uses `releases`, key the mapping by every release ID.
The census oracle must pin the new snapshot digest. Retain each original
XBRL source, extraction map and admission. Versions 1 and 2 still expose
lines 30 and 32 with the three supplemental terms marked `unmapped`.

The `synthetic_replay` scope is for generated regression data. It requires
synthetic issuer schemes, axes and concepts in the `urn:synthetic:`
namespace across the original sources. The service rejects a mixed panel.
See the [executable fixture](../fpline-service/tests/filing_fuel/page520/retention.rs).

## Outputs

The service returns annual evidence with each reported fact ID, unit,
accuracy when declared, original concept, context, coordinates and source
identity. It returns the annual actual only if both operands are available.
Month reads keep the annual evidence and return no monthly estimate.

Coverage counts distinct CIDs in the requested year. A filer counts once
if any of its non-total members reports negative LAUF. Missing values never
count as negative. A small panel can match its own oracle while
`full_census_conforms` remains false.

## Invariants

The caller supplies a complete set of eligible zones for one service,
period and energy basis, with one effective clause and each rate reference.
Retained Dth equals the sum of each fraction times its own determinant.
The opening shipper credit reduces the next recovery. Closing credit equals
opening credit plus recovery less actual cost and separately settled credits.
Recovery already includes any posted true-up. A filed difference never
adjusts a meter, establishes physical loss or selects a tariff mechanism.

## Refusals

Missing amounts refuse numeric access with 250. Unknown units, unconverted
Mcf and incompatible bases return 184, 181 and 180. Attribution and forced
adjustment of LAUF return 104 and 146. Ambiguous mappings, incomplete raw
admission, unavailable evidence and disagreements with the owner oracle
withhold the entire read. Request arguments cannot provide operands.

## Determinism class

Exact. Checked rational arithmetic, sorted zone keys and the frozen
publication cut determine the result. Filing ties use the census filing ID
order. No clock or I/O enters the arithmetic.

## Evidence class of outputs

The service preserves reported evidence and labels the study scope.
Arithmetic is derived. The read creates no measurement vintage or billing
entry. A negative signed LAUF is a measurement screen only.

## Validity domain

Form 2 annual 2021–2025 integral Dth on the admitted energy basis.
No heating-value conversion, modelled fuel, EBB inputs or public ranking.

## Oracles

The [arithmetic cases](tests/fuel_bd_121.rs) include two zones yielding
12,000 Dth and a 10 Dth opening credit reducing recovery from 100 to 90.
The service fixture reopens the retained source panel and compares result
bytes. Its [independent checks](../../tests/e2e/bd121_fuel_retention_ledger.py)
recalculate the expected annual values and verify missing terms.

## Known gaps

BD-314 requires a witnessed panel declaration through BD-038 before
unblinding issuer comparisons. Until that input is available, preflight
withholds retained quantities and exceptions. The tariff manifest, the
BD-063 legal selection and durable annual CELL-MEAS replay remain pending.
The service reports unavailable tariff coverage as null. The synthetic
fixture supplies no official taxonomy, historical reproduction or gate result.
