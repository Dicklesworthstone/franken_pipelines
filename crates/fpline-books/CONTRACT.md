# Crate Contract: `fpline-books`

- **Crate:** `fpline-books`
- **Layer (§42.2):** `K`
- **Subsystem (§42.3):** `Ledger`
- **First-ship milestone (§42.3, §42.4):** `M1`
- **Authoring bead:** `BD-142`
- **Earliest consuming bead:** `BD-143`

## Purpose

Compute exact synthetic deferred-tax workpapers, named metrics and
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

Balances cover only the month's `close-adit` postings. The register retains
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

## Known gaps

The file describes independent monthly tax workpapers. It does not
represent a closed company, a cumulative balance sheet, an independently
admitted FIX-SIM-1 episode or production billing. A full close needs
the current Prover claim, billing and the other task receipts. Live
preparation and the Q-FA recipes remain outside this read-only path.
The revenue bridge explains synthetic observations, independent of
the tax account balances.
