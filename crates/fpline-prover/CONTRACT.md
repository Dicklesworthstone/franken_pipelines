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

### Prepare a fuel review from imported records

Run the offline commands with the `fplined` binary from `fpline-service`
built with both `m0` and `m1`. They use a standalone public export store
and the same Page 520 snapshot as the census. They do not start a daemon.
The following example uses a 2023–2025 window and one filing
year of explicitly reviewed service. Replace the example CID, date and
record identifiers with those from the actual capture.

```sh
fplined fuel-manifest import C000626 'https://etariff.ferc.gov/TariffList.aspx?cid=C000626' \
  2026-01-02T00:00:00Z export.xml public-cas > records.ndjson
jq -s '[{cid:"C000626", years:[2025], disposition:"captured",
  service:"FT-1", unit:"Dth", basis:"receipt", field:"plain",
  records:map(select(.cid=="C000626" and .tariff_id=="TRF-404" and .record_id=="4001" and
    .option_code=="A" and (.status.version=="5.2.0" or .status.version=="5.3.0")))}]' \
  records.ndjson > choices.json
fplined fuel-manifest prepare snapshot.json 2023 choices.json public-cas > draft.json
```

Each choice supplies whole objects from the import output. Select only
the versions you reviewed. The command checks every field against the XML,
splits years at the filed effective dates and clips each interval to the
requested year. The first version must cover January 1. A new version
starts on its effective date. A later export cited elsewhere in the plan
can invalidate a proposed interval, even if cited only for a cash reference.
These checks cover the supplied exports. They cannot establish completeness
of the public history or the legal effect of a filing.

For a known gap, use a choice such as
`{"cid":"C000627","years":[2024,2025],"disposition":"download_denied"}`.
Unchosen rows stay in the plan with a null disposition. Complete each one,
check the dates and service, attach any reviewed cash references, and set
the registered tolerance, policy digest and outcome boundary. Then review
the complete plan against the same export store.

```sh
fplined fuel-manifest review snapshot.json plan.json tolerances.toml public-cas
```

Keep the canonical NDJSON private.
Use `Page520KnownAnswer::with_fuel_manifest` before `capture_handles()` to
attach governed captures of the exact NDJSON, its tolerance registry and
one copy of each distinct XML export cited by a clause or cash reference.
Install those handles in the reader's existing `page520_panels` entry.
For issuer preflight, each export must be a `ferc.etariff` capture with the
same CID URL, retrieval instant and bytes as the import. A synthetic panel
can replay copies captured under its synthetic review authority.

## Outputs

The service returns annual evidence with each reported fact ID, unit,
accuracy when declared, original concept, context, coordinates and source
identity. It returns the annual actual only if both operands are available.
Month reads keep the annual evidence and return no monthly estimate.

Coverage counts distinct CIDs in the requested year. A filer counts once
if any of its non-total members reports negative LAUF. Missing values never
count as negative. A small panel can match its own oracle while
`full_census_conforms` remains false.

When a review is installed, the daemon rechecks the source and material
grants at the requested anchor, reparses the exports and reproduces the
declaration byte for byte. A missing or inconsistent attachment withholds
the fuel read. The ordinary census still uses its four original documents.
`coverage.captured` counts reviewed in-kind clauses. Cost or electric
clauses count separately in `coverage.non_in_kind_clause`. Both shares
use the whole annual filing roster. `coverage.classified` counts each
in-kind CID once when this reader can verify its complete legal schedule at
the selected cut. `coverage.classified_by_mechanism` splits that share into
`fixed_retention`, `tracker` and `mixed`. The last category requires both
rules in different periods of one fully cited year. Two versions with
the same rule count once under that rule. A cited electric or other cash
clause still counts as unknown for gas retention.

Each remaining CID counts once by reason in `coverage.unknown`. The
`no_operative_legal_fact` count includes reviewed in-kind filings without a
complete schedule visible at this cut. An unavailable mapping for the
requested CID withholds that read. Another CID's unavailable evidence
cannot reduce the denominator or disclose a partial legal history.
The same annual counts apply when a month is requested.
`tariff_review` contains only the requested CID-year's selectors, cash
references and document hashes. Its `unknown_reason` describes the raw
review before the legal join. `tariff_capture` gives the verified annual
or dated claims for the requested CID. A reference does not establish payment.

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

## Synthetic gas measurements (BD-162)

Start the M1 daemon with `--meter-plan FILE BLAKE3_HEX` and use its
operator session. The digest covers the exact JSON bytes. For example,
this plan selects four independent meters for a single gas day.

```json
{
  "schema": "fpline.synthetic-meters/1",
  "world": "sho.deplocal.1",
  "periods": [{
    "system": "sys_demo",
    "period": "2025-02-01",
    "basis": "dry_60F_14.73psia",
    "points": {
      "receipts": "pt_syn_receipts",
      "deliveries": "pt_syn_deliveries",
      "fuel": "pt_syn_fuel",
      "inventory_change": "pt_syn_inventory_change"
    },
    "sigma_dth": {
      "receipts": "50000", "deliveries": "24625",
      "fuel": "2400", "inventory_change": "20000"
    },
    "assumed_tariff": {
      "rule": "tracker", "determinant": "receipts",
      "zones": [{"id": "whole", "share": "1", "rate": "7/500"}],
      "position": null
    }
  }]
}
```

Use `meas.vintage.commit` to supply one Dth reading per point and
day. The worked example uses 10000000, 9850000, 120000 and 10000 Dth,
each at scale 0 and vintage 0. Inventory change is signed. The runnable
example in `tests/e2e/m1_fuel_retention.py` writes the readings and
replays them after correction. With the socket and credential configured,
run these commands.

```sh
fpline prover fuel show --system sys_demo --period 2025-02-01
fpline prover lauf-posterior run --system sys_demo --period 2025-02-01 --level E1
```

Use `--as-of ANCHOR` to select an earlier measurement cut. Reproducing
a result also requires the same plan digest. A month such as `2025-02`
needs its own entry and all four readings on every day. The standard
deviations apply to the whole selected period. Set `sigma_dth` to null
for E0 only. E0 gives the measured residual, E1 adds the independent-error
fit and exact covariance. The matrix follows `axis_order`. The four
adjustments are estimates. Neither level identifies a loss cause, edits
a measurement or changes an allocation.

Set `assumed_tariff` to null to leave retention unknown. For a scenario
use `fixed_retention` or `tracker`, receipts or deliveries, and reduced
fraction strings. Zone shares must sum to one. A tracker position can
cite the returned `tickets_digest` alongside `opening_credit`,
`settled_credit` and `true_up` (a `tup_` reference in `reference` and a
signed quantity in `dth`). Missing or stale positions withhold the closing
credit. Recovery already includes the true-up. Only separately settled
credits are subtracted. Scenario outputs carry no tariff authority,
posted balance or billing effect.

An optional `neutral` array attaches point-day evidence to receipts or
deliveries. Each entry contains the measured ticket's `source_root`, a
binary `measurement` frame, and arrays of `allocations`, `schedules` and
`curtailments` as hex strings. See `neutral_period` in the example.
The plan prefixes S0 identifiers with `pt_syn_` and `sys_`. The first
`ms_` vintage is 1 and the first CELL-MEAS vintage is 0. The reader checks
the selected ticket, binding quantities, current schedule format and
public curtailment citations. It rejects provisional and superseding
allocation inputs. A null ticket citation means that no allocation was
checked. Without a `pda` member the reader checks identity and total
quantity only.

## Point-day settlement (BD-338)

Supply `pda` in the neutral entry to check every party against an
independently declared synthetic rule. For the PT-100 example use

```json
{
  "method": "percentage", "remainder": null, "zero_weight_rank": null,
  "members": [
    {"rank": 10, "shipper": "SHP-ALPHA", "contract": "CTR-FT-001", "schedule": "sch_20250201_001", "weight": "3/5"},
    {"rank": 20, "shipper": "SHP-BETA", "contract": "CTR-FT-002", "schedule": "sch_20250201_002", "weight": "2/5"}
  ],
  "correction_roots": []
}
```

Ranks are unique and ascending for priority. Use reduced fractions for
percentage shares totalling one. The `confirmed`, `theoretical` and
`well-test` methods take a weight object with an exact string `value`,
a `receipt` id and a hex `digest`. Other methods take null weights.
For `scheduled` and `confirmed`, choose `"largest"` or a rank as the
remainder. For `oba` give the operator account, for `swing` give the
receiving rank, and for the remaining methods use null. The `ranked`
method sends the difference to the last rank. A named `zero_weight_rank`
can take nonzero volume with no weights in pro rata, theoretical or
well-test scenarios. The settlement quantum is one mantissa unit at
the measured Dth scale. The scheduled Dth per day uses that scale.

The example yields 60 and 40 Dth. Using the final scheduled 45 and
35 Dth as weights would yield 56 and 44 Dth. Both total 100. The
reader refuses a mismatched split and returns a witness under
`tickets[].neutral.pda` on success. It keeps the original schedule
and curtailment references. To replay replacements, pin each subsequent
CELL-MEAS source root in vintage order in `correction_roots`. The
reader verifies each source at the requested ledger cut and reports
signed changes at the original production month. Adding future pins
leaves the original allocation identity unchanged.

This simulation assumes an open correction window. For an admitted
point-day, the integration layer supplies a resolved LegalView whose
Right binds the point and `Policy::commitment()`, checks the applicable
world, time, tariff and access, and passes the resolved window to
`Settlement::correct`. BD-160 owns predecessor comparison at commit,
posting each source once, and closing title. The reader makes no
postings and grants no billing authority.

## Known gaps

BD-314 requires a witnessed panel declaration through BD-038 before
unblinding issuer comparisons. Until that input is available, preflight
withholds retained quantities and exceptions. The BD-063 legal selection
and durable annual CELL-MEAS replay remain pending. Without a review the
service reports unavailable tariff coverage as null. The synthetic
fixture supplies no official taxonomy, historical reproduction or gate result.
