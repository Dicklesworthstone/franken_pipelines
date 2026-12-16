# Crate Contract: `fpline-books`

- **Crate:** `fpline-books`
- **Layer (§42.2):** `K`
- **Subsystem (§42.3):** `Ledger`
- **First-ship milestone (§42.3, §42.4):** `M1`
- **Authoring bead:** `BD-142`
- **Earliest consuming bead:** `BD-143`

## Purpose

Compute exact synthetic deferred-tax workpapers, transport collections, named metrics and
period-close readiness. The M1 service passes neutral USD transfers through
the existing BD-090 outbox and shadow executor. Neither Books nor the bridge
depends on the other. The default service and M0 do not enable this adapter.

## Inputs

The operator supplies an independently retained BLAKE3 pin and a synthetic
`fpline.books-replay/1` file to an M1 daemon with
`--books-replay <path> <64 lowercase hex characters>`. Use private operator
storage. The startup pin is the trust boundary. A row digest only checks
consistency with that pinned package. It cannot confer production authority.

For a local example input, run the following from the repository root.
The [hand fixture](../../fixtures/fa_bridge/ka_fa_03_08.json)
and [example builder](../../tests/e2e/bd142_books.py) use separate synthetic
tax cohorts for each period. No FA instance is needed.

```sh
demo_dir=$(mktemp -d /tmp/fpl-books.XXXXXXXX) || exit 1
pin=$(python3 -I -B - "$demo_dir/my-books.json" <<'PY'
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path("tests/e2e").resolve()))
import bd142_books as example
assert example.tl.blake3_file(str(example.FIXTURE)) == example.PIN
payload = example.encode(example.package(json.loads(example.FIXTURE.read_bytes())))
with open(sys.argv[1], "xb") as output:
    output.write(payload)
print(example.tl.blake3_hex(payload))
PY
) || exit 1
printf 'Example directory %s\nPackage digest %s\n' "$demo_dir" "$pin"
```

With a matching `fpline` and an M1-enabled `fplined` on the same host,
start the daemon in this shell. Leave it running during the example.

```sh
fplined --role daemon --data-dir "$demo_dir/node" --socket "$demo_dir/s" \
  --credential-out "$demo_dir/operator" --books-replay "$demo_dir/my-books.json" "$pin"
```

The file is at most 1 MiB and contains `schema`, `world` and 1–240
`months`. Each book and production month appears once. Its ordered
`vintages` contain the workpaper, approval reference and approved digest
of the canonical JSON workpaper. The digest uses sorted keys, compact
separators and UTF-8. All amounts are integer USD cents written as strings.
Rates are integer basis points. Each workpaper names its book, period,
world, ledger vintage, policy, locator, zero-based generation, predecessor
workpaper digest, tax inputs and return inputs. The first predecessor is
null. Corrections must use new approvals and ledger vintages.

Gas workpapers supply exactly one schedule. Use `reversals_cents` for
protected underlying differences or `ordered_cents` for unprotected
installments directed by the cited policy. The March 2024 example uses
an order with a zero installment. The April oil example reduces a liability
and reverses the accounts along with their citations.

## Outputs

In another shell on that host, set `demo_dir` to the printed example
directory. Keep the operator file private. Run these reads after the socket
and operator file appear.

```sh
export FPLINE_SOCKET="${demo_dir:?}/s" FPLINE_CREDENTIAL_FILE="$demo_dir/operator"
fpline books book list
fpline books slot check --book bk_gas --period 2024-02
fpline books slot show --book bk_gas --period 2024-02
fpline books trial-balance show --book bk_oil --period 2024-02
fpline books trial-balance explain --book bk_gas --period 2024-02 --account 254
fpline books metric run --book bk_gas --period 2024-02 --metric ReturnOnRateBase --definition ferc-after-tax-ending-total
fpline books metric run --book bk_gas --period 2024-02 --metric EarnedEquityReturn --definition ferc-after-tax-ending-equity-net-of-debt
fpline books metric run --book bk_gas --period 2024-05 --metric DCF --definition adjusted-less-cash-costs-and-maintenance
fpline books metric run --book bk_gas --period 2024-05 --metric Coverage --definition dcf-over-declared-distributions
fpline books close status --book bk_gas --period 2024-02
```

In this example balances cover the month's `close-adit` postings. The register retains
the superseded entry, reversal and replacement. Net debit is debit less
credit. The two return calculations use the current workpaper's explicit
after-tax operating income, ending rate base, equity share and applicable
debt return. Each output carries its definition and exact fractional value.

The optional `financials` section of a workpaper supplies the other six
[named definitions](../../registries/metrics/metrics_v1.toml). The May 2024
gas example reports EBITDA of 1,400 cents from statutory operating income
and depreciation. A named 50-cent adjustment, 100 cents of maintenance
and 150 cents of cash costs leave DCF of 1,200 cents and coverage of 12/5.
The 200-cent expansion has its own certificate reference. The replay
uses these approved classifications without verifying external documents.
It also reports leverage of 2 and ROIC of 1/10. The monetary metrics
use `USD_cents` and the others use `ratio`.

Try the same DCF or coverage command for June and July. June lacks
project evidence (521) and July has a one-cent DCF discrepancy (520).
Both withhold the affected value. The independent tax folds remain readable.
Missing financials on a replacement workpaper never inherit older values.

### Revenue attribution

Run `fpline books metric-bridge run --book bk_gas --period 2024-08`
to explain the $730,000 decline in the public KA-FA-04 example. This
replays an unsealed analytical example from the [BD-090 vectors](../../fixtures/fa_bridge/ka_fa_smoke_vectors.toml).
The comparison cuts on the workpaper define its horizon, independently of
the month holding it. The result cannot create a bill or post revenue.

The optional `revenue_bridge` input names two distinct cuts and a matched
contract identity version. Each continuing contract has base and current
pairs of integer strings for observed cents, rate in millionths of a dollar,
MDQ in Dth per day and days. Positive observations must reconcile exactly
to cents. Gross absolute observed cents across both cuts and individual
factor values must fit within 2^52. The coordinator passes the observations
to BD-090 for deterministic LMDI-I. It rounds effects half-even to cents,
reports display rounding separately and refuses a residual of half a cent
or more. Entries, expiries, signed items and nonpositive inputs have
separate additive lines. September holds a mix shift, October includes
an expiry, November has equal revenues and December deliberately scales
both observations incorrectly (520).

## Invariants

USD amounts stay in exact cents. Each ARAM installment is the difference
between successive cumulative entitlements rounded half-even.
Protected reversals must exhaust the underlying
difference. An ordered unprotected schedule must exhaust its liability.
The trial balance comes only from the shadow fold. No field in the read
API can supply an amount or change a workpaper. A successful tax replay
leaves period close incomplete without the other admitted receipts.
The `clr_` identifier names the readiness snapshot at the specified
book, period, workpaper, ledger, stage and set of task receipts.

## Refusals

Invalid packages fail at startup, before the socket is published. The
domain API rejects unnamed definitions, mixed return bases, unreconciled
bridges (514), excess entries (516), unexplained metric gaps (520) and
untagged capex (521). A missing economic denominator cannot yield zero.

## Determinism class

`Exact` rational arithmetic and HalfEven cents. The ephemeral signing key
is independent of the session key and excluded from canonical economic
results. Restarting from identical pinned inputs preserves fold identities.

## Evidence class of outputs

Synthetic, `ShadowUncertified`, operator-only. These figures have no
owner-value, production posting, certification or milestone authority.

## Validity domain

The gas fixture uses [18 CFR Part 201](https://www.law.cornell.edu/cfr/text/18/part-201),
accounts 282(A) and 254(A), for the plan's synthetic rate-cut example.
The oil fixture uses [18 CFR Part 352](https://www.law.cornell.edu/cfr/text/18/part-352),
accounts 671(a) and 64(a), for the change in a deferred tax liability.
Those references cover only these examples. OPEN-FA-4 remains open.

## Oracles

BD-142 uses KA-FA-03 and KA-FA-08 hand values. The two-binary harness
reconstructs BD-090 body and fold digests separately from Rust, checks
48 book-months and a February correction, and verifies the log in CAS.

## Link a gas month to transportation receipts

Use the M1 daemon with `--simulation-world`, `--meter-plan FILE PIN` and
`--books-replay FILE PIN` in the same data directory. The simulation operator
needs operator read, measurement, tracker and billing roles. The plan selects
every agreement in the named tariff system and production month. The
workpaper still names the accounting book `bk_gas` and period `2027-03`.

1. Add a `transport` object to the workpaper before calculating its approved
   digest. Set `system` to the tariff system, `meter_plan_digest` to the
   lowercase hex plan pin and `settlement` to JSON null. Approve and pin
   the package as above. This preview only replays the tax entries.
2. Read `fpline books close status --book bk_gas --period 2027-03`.
   Inspect `data.transport.agreements` for missing closes, true-ups, bills
   and adopted corrections. The `bills` array contains signed increments.
   The `cumulative` object already includes those increments. A true-up
   reports the original physical basis and carries no USD valuation.
   The boundary shows the latest close and the original billing close
   separately. A later statement must advance the vintage under the same
   policy. The physical task needs current tickets and a zero residual.
3. When `eligible` is true, compare the full population with independently
   supplied synthetic collection receipts. In the next approved vintage,
   replace null with an object like the following. Use the envelope anchor
   and `data.transport.input_digest` from the same response. Replace both
   bracketed values and supply the actual receipt rows.

```json
{
  "anchor": "<retained anchor>",
  "input_digest": "<64 lowercase hex digits>",
  "credit_citation": "18 CFR Part 201 Account 489.2",
  "collections": [
    {"agreement": "sa_A", "receipt": "cash_1", "amount_cents": "634880000"}
  ]
}
```

4. Restart with the newly pinned package, retaining earlier vintages.
   `books slot check` reports the active keys and their source digests.
   The shadow register debits 131 and credits 489.2 once per nonzero
   `rev-firm` or `rev-usage` summary. Use `books trial-balance explain`
   on 131 or 489.2 to see reversals and the current receipt IDs in
   `data.transport.collections`. The approval covers full payments by agreement. Split
   receipts are allowed. Other line types, overpayment, short payment,
   duplicate receipts and reassigned receipt IDs fail closed.

The [linked replay case](../../tests/e2e/bd142_transport.py) starts with
634,880,000 cents. Two compensations of −51,898 and +1,898 produce a
replacement total of 634,830,000 cents. A proposal leaves the prior
approval intact. Adoption or withdrawal changes the evidence. Close status
then returns the refreshed inputs and withholds the old fold digest.
Other period reads refuse with 561 until the correction is approved.
The corrected amount can reconcile while a fresh balanced physical close
and tracker valuation are still outstanding.

## Known gaps

The file describes monthly workpapers. It does not
represent a closed company, a cumulative balance sheet, an independently
admitted FIX-SIM-1 episode or production billing. A full close needs
current evidence for every task, including an independently priced
tracker, any cashouts and refund provisions. The collection path does
not issue invoices, move cash, infer payment or certify a close. Live
preparation and the Q-FA recipes remain outside this read-only path.
The revenue bridge explains synthetic observations, independent of
the tax account balances.
