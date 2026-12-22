# Crate Contract: `fpline-books`

- **Crate:** `fpline-books`
- **Layer (§42.2):** `K`
- **Subsystem (§42.3):** `Ledger`
- **First-ship milestone (§42.3, §42.4):** `M1`
- **Authoring bead:** `BD-142`
- **Earliest consuming bead:** `BD-143`

## Purpose

Compute synthetic plant activity, construction allowances, depreciation,
operating accruals, deferred tax, fuel deferrals, transport collections, refund provisions,
named metrics and period-close readiness. The M1 service passes USD summaries through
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
Tax and return rates are integer basis points. Each workpaper names its book, period,
world, ledger vintage, policy, locator, zero-based generation, predecessor
workpaper digest, tax inputs and return inputs. The first predecessor is
null. Corrections must use new approvals and ledger vintages.

Gas tax recognitions supply exactly one schedule. Use `reversals_cents` for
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

For those six metrics, read `data.calculation` in order. Each cash step
names an `input` in `data.financials`. For adjustments, capex and DCF
items, `index` locates the project or reason in that array, starting at
zero. Start at zero cents and apply `add` or `subtract` to the signed
`amount_cents`. An `exclude` step shows a growth project and leaves the
subtotal unchanged. Check each result against `subtotal_cents`.

For example, the May DCF calculation reaches 1,450 cents after the
adjustment, falls to 1,350 after maintenance, stays there through expansion
and ends at 1,200. Coverage adds a `divide` step with the original 1,200
and 500 cent inputs. Leverage uses debt and trailing adjusted EBITDA.
The numerator is an exact fraction of a cent so ROIC can preserve
fractional after-tax earnings. DCF and coverage carry `dcf_status` set to
`matched` when the calculated DCF equals the reported one, or `unreported`
when the workpaper omits a reported value. A refusal withholds the
calculation. These figures describe synthetic books only.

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

## Find the next missing close input

Run `fpline books close status --book bk_gas --period 2027-03 --human`
on the [March example](#trace-plant-spending-into-distributable-cash-flow).
The human summary names the first missing task in `tasks`. A waiting task already has
evidence and names the earlier task it needs. The `task_evidence` map
gives the digest for each complete or waiting task.

Check `metric_readiness.metrics` for each named definition. A ready
metric can be read with `books metric run` at this cut. Missing inputs
and refused calculations are separate. For example, a zero declared
distribution leaves DCF readable and blocks coverage. Missing project
qualifications block both (521). Eight readable metrics still leave
task 15 open until the shared annual RegScreen supplies evidence.
Stale transport inputs withhold readiness, evidence digests and correction
history until the affected workpaper is current again.

## Read corrections across workpapers

`books close status`, `books trial-balance show` and `books slot show`
include `corrections` in workpaper order. Each entry identifies the
replacement approval, ledger, workpaper digest and preceding digest.
Use `postings` to follow each slot's own key and predecessor. A new
posting after a withdrawal has no live predecessor. Workpaper and
slot generations may differ.

`accounts` shows signed net debit cents before and after the correction.
The change includes reversals. A negative change moves the balance toward
credit. An account with a zero change remains visible if allocations
between projects, payees or cost centers changed. For example, the
March correction moves 20,000,000 cents from mains to extension on
account 101 and the opposite way on 131. Account 107 clears for each
project. A reapproval with identical activity retains the posting links
and has an empty list of changed accounts.

Use `books trial-balance explain` to trace the original `source_key` and
`source_workpaper_digest` on any reversal. An ordinary workpaper
revision remains provisional. A new compensating bill can support an
[adjustment close](#trace-an-adjustment-close). Final settlement still
requires independent tariff and dispute clearance.

## Trace an adjustment close

Run `fpline question run Q-FA-03 --book bk_gas --period 2027-03 --human`.
For an approved adjustment, the answer, close status and slots share
`data.adjustment_close`. Its `evidence` links the prior and current
workpaper and transport input digests. Each affected agreement lists
the prior bill and root followed by only the newly compensated changes.
Each change identifies its source vintage, gas day, point, window pin
and adoption receipt. The original billing digest stays unchanged.

For example, the March replay moves from 634,880,000 to 634,830,000
cents. The two new bills change usage by −51,898 and +1,898 cents.
Under `evidence.postings`, follow the prior and replacement keys for
`rev-firm` and `rev-usage`. The net change on 489.2 is a 50,000-cent
debit and the matching change on 131 is a 50,000-cent credit. Capital
payments on 131 are excluded. A change that rounds to zero retains
its adoption receipt. The next approval of the same bills adds no
adjustment and preserves the earlier `corrections[].adjustment_digest`.

The `delta_digest` is BLAKE3 over `fpline.books.adjustment.v1`, a
zero byte and the canonical JSON bytes of `evidence`. Both this digest
and the immediately replaced workpaper enter the adjustment `clr_`
identifier. A proposal, first approval or reapproval alone leaves the
stage provisional. Stale close status withholds the adjustment.
The adjustment stage describes the posting. The physical close retains
its own finality and the 16 tasks still determine readiness.

## Refusals

Invalid packages fail at startup, before the socket is published. The
domain API rejects unnamed definitions, mixed return bases, unreconciled
bridges (514), excess entries (516), unexplained metric gaps (520) and
untagged capex (521). A missing economic denominator cannot yield zero.

## Determinism class

`Exact` rational arithmetic and HalfEven cents. The daemon keeps the books
signer in its private data directory at `ops/books/lane_secret.key` (0600),
independent of session and operational keys. Preserve it across restarts.
It never enters canonical economic results or service replies. An existing
signer directory with a missing or invalid key stops books startup.

Run `fpline books slot show --book bk_gas --period 2024-02 --human` as an
operator. The CLI lists the original approval and each correction on stderr,
with a command to retrieve that exact signed export. Reuse the same connection
and credentials. The CLI leaves those options out of the displayed commands.
Each row counts receipts added by that approval and slots active immediately
after it. An approval can add no receipts and still have its own export.
The summary counts approved workpapers, shadow receipts and active slots
separately. Each correction shows the signed net debit changes in USD
cents above its command. Read the rows in order to see changes that a
later workpaper reversed. A transfer between projects, cost centers or
payees appears even if the account total stayed flat.
If the original approval posted no receipts and a correction followed, run
the original command to see its workpaper and approval. Stdout remains one
JSON envelope for both discovery and retrieval.

For scripts, use `--json` and retain one row of `data.outbox_cuts`.
Use its three values together.
`outbox_at` names a retained station or transport anchor when available,
otherwise the ledger vintage. `approved_digest` distinguishes workpapers
at that cut. `outbox_digest` pins the canonical JSON of the signed
`outbox` alone, so the same prefix survives later package extensions.

```sh
fpline books slot show --book bk_gas --period 2024-02 \
    --outbox-at "$outbox_at" --approved-digest "$approved_digest" \
    --outbox-digest "$outbox_digest" --json
```

The optional `--outbox-digest` protects against a changed installation
between discovery and retrieval. For example, reissuing an earlier
approval under a different ID changes the signed history even if the
workpapers and all amounts stay the same. The service refuses the old
pin with `561 StaleAnchor` and returns no export. Compare the two
approvals before accepting a new pin. Omitting the option selects the
installed version for that workpaper and cut.

Save the complete JSON response, including its final newline. An offline
consumer with the `m1` feature can pass those bytes directly to
`fpline_service::books_export::verify(&line, &expected, &chart, &key)`.
Build `month::Expected` from the retained selection and the independently
known world, book, legal entity and period. Supply the chart and signer key
locally. Never put the key in requests or logs.

The reader requires a single successful export for that world and cut.
It checks an attached station report against the signed approval before
returning the journal. Use `StationSeries::read_export` with the approved
workpaper to check the station calculations too. The installation's
`package_digest` can change after a correction. The signed month authenticates
the selected history only and grants no current service permissions.

### Compare a correction with a saved export

Retain the earlier CLI response and its independent selection before
accepting a corrected month. Pass both complete responses to
`fpline_service::books_export::verify_extension(&earlier_line, &earlier_expected, &later_line, &later_expected, &chart, &key)`.
The reader authenticates each export and requires the same world, book,
entity and period. The later export must preserve every earlier approval
and signed receipt in order and add at least one approval. Reissuing an
earlier approval under a new ID fails this check even when neither export
contains a posting. A repeated selection or a rollback also fails.

On success, `month` contains the full later shadow fold. `corrections`
contains only the intervening workpapers in `books slot show` order,
including their posting keys, reversal targets and account changes by
dimension. For example, a net debit that moves from $42 million to
$56 million and back produces two changes of opposite sign. Starting at
the second approval returns just the decrease. An approval with no new
receipts still has a correction row with empty postings and accounts.

### Inspect the signed journal

Consumers that already hold the canonical `outbox` bytes can continue to
use `fpline_fa_bridge::month::verify`. Each document string contains the
exact signed UTF-8 bytes. Both readers return the same synthetic,
`ShadowUncertified` fold.

The reader checks the book, legal entity and chart against
`registries/books.toml` even when a cut has no postings. Ordinary keys use
the registered system, such as `GasCo.gas` or `OilCo.oil`. Gas fuel
deferrals use the measured boundary instead. A February gas approval
cannot select the oil export for the same month. Each book retains its
own chart, posting history and balances.

On discovery the CLI checks the requested book and period, the registered
entity and the synthetic world's compatibility with the reply mode. Each advertised
cut needs a distinct workpaper digest and a distinct export digest.
The last must identify the current workpaper. Repricing can reuse an anchor.
The CLI follows the corrections back to the first advertised workpaper
and checks the receipts in journal order. A workpaper with no postings
still needs its own export choice. A withdrawal removes its target from
`active_keys` and consumes a generation. A later reinstatement takes the
next generation. The CLI reverses the prior receipt's legs and applies
the replacement, including the project, cost center and shipper splits.
It checks the resulting keys against the advertised inventory and each
correction against the account balances and allocation changes before
printing any commands. This checks the consistency of the discovery
reply. Use the signed export and independent key for authentication.
For a selected export the CLI checks the same scope, recorded cut,
approved digest, checksum, requested export pin and signature format.
A station or billing anchor must match the reply
envelope. When both sources are present they must agree on the snapshot
digest. A ledger-only selection carries no envelope anchor. The local
reader verifies the signatures with the independent books key.

`Verified::approvals` retains every workpaper in signed order. Each row
identifies the approval, policy, ledger, month-end date, predecessor,
recorded cut and any station report digest. Its `document_range` selects
only the receipts added by that approval. Its `active_keys` describe the
whole journal after applying them. Use `verified.approval_for_key(key)`
to find the issuing workpaper for an exact journal key, including one
later superseded or withdrawn.

Use `verified.explain_account("254")?` on the verified export to see gross
debits and credits and the lines in register order. A fully reversed
account retains its activity. Only an account with no activity returns
`None`. Each line links the approval that caused the change to the
workpaper and signed posting it used. On a reversal, `row.log_index`
identifies the correcting document, while `row.source_log_index` and
`row.source_line_index` select the original document and leg. These
zero-based positions are derived during replay. Read the effective
side from `row` and the original side, citation and memo from
`source_line`. The lookup checks gross totals against the trial balance.
It does not reauthenticate an edited in-memory result or change the
`ShadowUncertified` basis.

For example, the synthetic April 2025 correction withdraws an earlier
regulatory release. The reader retains both the original receipt and
the withdrawal. In May the scheduled amount is already zero. Approving
it twice adds two workpapers and no receipts. Both months finish with
no live keys. The reader checks the approval chain and civil month-end
even when the document range is empty.

Oil approvals always recognize deferred tax. A gas month can omit tax
throughout, for example when it only releases a regulatory liability.
Once the first workpaper recognizes tax, each correction must start
with a new `close-adit` receipt that supersedes the prior one, even if
the cents stay unchanged. Carrying the prior key forward would leave
the correction without its own tax evidence. The reader checks a
balanced USD reclassification between gas accounts 282 and 254 or oil
accounts 671 and 64. A decrease reverses the sides and keeps each
citation with its account.

For plant and regulatory schedules, the reader checks that a correction
replaces or withdraws each previously active slot. A later zero after
withdrawal needs no receipt. Cash additions, transfers into service and
construction allowances must balance within each project. The reader
checks depreciation, retirement, removal and salvage as separate pairs.

With the operating chart, every approval must include transmission,
administrative and payroll summaries. The original approval determines
whether property tax and station evidence are in scope for the month.
The reader reconciles postings by party and
cost center. When one expense account funds a payable, both legs must
carry the same source root. Multiple expense accounts can share a single
payable. Rebuilding their individual source roots requires the underlying
workpaper and invoice records.

In `fpline.signed-month/2`, `manifest_mac` covers the canonical export
with that field omitted. It uses the outbox signing routine with preparer
`fplined-books-month-v2`. This binds agreement splits, station evidence,
zero amounts and withdrawals even when no new journal entry is required.
The journal documents retain their own signatures. A version 1 export
lacks the month signature. Re-export the approved cut with the original
books key and retain the new digest before using the version 2 reader.

The reader checks every receipt within each approval, including withdrawals.
After tax and any regulatory release, Books posts fuel trackers in boundary
order, then the refund provision, firm revenue and usage revenue. Plant and
operating schedules follow. Each slot can change once per approval. A
posting and its reversal in the same approval would add register lines
without changing the net balance. The reader refuses that history.
A later approval can withdraw a live slot and a subsequent one can
reinstate it under the next generation.

Each tracker receipt needs billing evidence. Its key identifies the
boundary. Only the refund provision splits by shipper. Refunds and revenue
require an approved settlement. The reader reconciles each transport
summary against its own active journal entries. Firm and usage splits must
cover the same agreements and add to their respective totals.
Refunds and each fuel boundary must
match their gross posted cents. A priced tracker that rounds to zero has
an explicit zero amount and no active entry. Withdrawing it still changes
its label to `withdrawn`. It stays withdrawn until a new valuation, even
if it never produced a journal entry.

Each paid approval carries `settlement_inputs` in the signed manifest.
Its `billing` object is the exact input to the approved billing digest.
Its `collections` are the approved cash receipts. The reader recomputes
the digest, checks each agreement's firm and usage cents against its
cumulative bill, and adds the original and signed changes exactly once.
Each correction must match its adoption. Receipts must cover each
agreement in full. A later approval can repeat a receipt only for the
same agreement and amount. Revenue debits 131 and credits 489.2.

For each paid agreement, look up its boundary in
`VerifiedSettlement::meter_closes`. Agreements on one boundary share a
single record. The original `billing_close_root` stays fixed across the
month. A new provisional close advances the ledger sequence and vintage.
At the same close sequence, the statement and its `closed_tickets`
remain fixed even as a correction changes `current_tickets`. A correction
back to the original quantity still has a new ticket vintage. A superseded
ticket digest or statement cannot become current again.

A bill can be fully paid while corrected tickets await the next close.
For example, correcting usage from one cent to zero can leave the firm
charge paid and `balanced_current_close` false. The reader checks the
ticket digests and exact residual at each cut, including approvals with
no reserve or fuel price. Fuel pricing and refund accrual still require
a balanced current close.

Across the whole month, each prepared bill reference and storage root
identify one agreement, predecessor and signed amount. Repeating a final
bill preserves its firm and usage split. A reissued preparation can have
a new reference and root. If multiple agreements cite one physical
correction, its source vintage and adoption receipt must agree.

`Verified::settlements` lists paid approvals in order, with their recorded
cuts, workpapers, journal keys, bills, adoptions and receipts. A zero
component has no live key. Previews and price-only approvals omit
`settlement_inputs`. The service checks the retained billing records.
The offline reader checks the signed evidence without contacting the
meter store or a bank. For an older version 2 month containing payments
without this evidence, re-export the cut and retain its new digest.
The billing digest and signed journal documents stay unchanged.

For each approval that accrues a refund, `refund_bills` holds the original
prepared bill for every exposed agreement. It contains the exact synthetic
records committed to storage, without the response-only root and effect
identifiers. A reader recomputes each FMT-CAS-1 root and compares it with
the original bill on the paid agreement. It checks the filing, original
close and month-end provision, then reconciles both 496 and 229 by shipper.
Principal cannot exceed collections on that agreement. Interest due after
month end stays out of the provision.

The reader also checks the meter close for every paid boundary, including
agreements without refund exposure. A reserve needs ordered closes, matching
closed and current tickets, and zero residual even when fuel is unpriced.
An unchanged set of bills and tickets cannot justify withdrawing a reserve.
Changed tickets retire the prior basis even after a fresh close balances.

Read `VerifiedSettlement::refund` in approval order. `Accrued` gives the
posting key, cutoff, principal, interest, agreement details and total for
each shipper. A replacement supersedes the earlier amount. `Withdrawn`
identifies the reversal and its target. `Unapproved` means there was no
approved provision. Neither state carries new bills. Re-export older
version 2 months containing refund postings without this evidence and keep
the new export digest. The billing digest and journal bytes stay unchanged.

Every priced vintage includes `tracker_inputs` in the signed manifest.
These are the same boundary records as `tracker_valuation.prices` in the
approved transport view. Each retains opening and closing Dth, the approved
price document and its digest, rounding rule and gross cents. Unapproved
and withdrawn vintages omit the field. A price approved before payment
includes the original billing input in `tracker_billing`. An explicit
withdrawal before payment includes its own input in `withdrawal_billing`,
even when the prior price rounded to zero and never posted. Carrying the
withdrawn state forward consumes no new fuel input. With payment, the
source appears only in `settlement_inputs.billing`. For an older version
2 export missing a required input, re-export the cut
and retain its new digest. The billing digest and individual signed journal
documents stay unchanged.

The reader checks the billing digest even before collection. Every priced
boundary needs an ordered, balanced close with unchanged tickets and no
adoptions. All agreements sharing the boundary must name the same original
true-up, clause, tracker and signed closing Dth. The system, meter plan
and agreement assignments must agree across prices, withdrawals and
payments. A withdrawal needs a missing true-up, an adopted correction
or a changed or unqualified meter close. A new bill alone cannot retire
a price. The same recorded anchor always identifies the same billing
input. A price, withdrawal or settlement must use the same or a later
billing anchor than the last one consumed in the month. Carrying a
withdrawal forward without new evidence cannot make an older price
eligible again. Each billing input must preserve the ordered correction
history for every agreement, including adoptions first seen in an unpaid
withdrawal. A later input may append corrections. It cannot drop one or
change its reference, source vintage or receipt. Repricing at the same
anchor remains valid. A missing true-up may return if the agreement
still has no adopted corrections and the original close qualifies.
`VerifiedApproval::billing_input_digest` identifies the input on every
approval that consumed it.

The reader checks the document digest, system, period, tracker and true-up
root. Repricing the same true-up must preserve its boundary, clause and
opening and closing quantities. The reader multiplies signed closing Dth
by the exact price and rounds once
per boundary. A shortfall debits 182.3 and credits 854. An excess debits
854 and credits 254. Rounded zeros require empty account witnesses and no
active posting. Each approval is checked against its own active keys,
including approvals later superseded. The service verifies the retained
true-ups at the selected cut. The offline reader verifies consistency of
the signed inputs and postings without accessing the meter store.

`Verified::billing_scope` gives the common system and meter plan once
the signed history includes a billing input. It remains available after
a price withdrawal, even if no agreement has been paid.

`Verified::fuel_history` has one state per approval in order. The last
state describes the selected cut. A `Priced` state gives the agreements,
quantities, price, evidence digests and signed cents once per boundary.
Positive cents are owed to shippers and negative cents represent a shortfall.
A rounded zero stays priced. `Withdrawn`, `Unapproved` and `NoTransport`
are distinct. Do not add prices across successive approvals.

## Metered compressor costs

For `bk_gas`, a pinned workpaper may supply `station_windows` alongside
`operating_accruals`. Each approval names an existing Trench anchor. The
station and transport cuts must agree when both are present. The service
reads the named CELL-MEAS claims at that cut and checks the original CAS
evidence. Operator reads also require measurement authority in a simulation
or filing write access in a shadow deployment, as for meter entry.

The [independent example](../../tests/e2e/bd_1017.py) constructs the fleet,
inclusive first and last gas days within one civil month, four point ids per
station, and one window per station per day. Install the pinned meter plan
before replay in a simulation. For each gas day with a plan, all four
points must match a single planned boundary in their assigned roles and
on the same basis. The signed station detail binds the plan digest, or
records null for an operator shadow without a plan. The Cargo probe supplies
the anchor returned by meter commit. A proposed correction leaves the
approved books unchanged through reservation and preparation. Only adoption
makes the new reading effective. Quantities are canonical rational strings.
The station, tracker, boundary, quality, composition reference, basis and
service remain fixed across corrections. Each observation has a positive
standard deviation in Dth. Variance sums assume independent errors. The
unallocated balance is receipts less deliveries, fuel, signed inventory
change and identified losses. It stays outside every fuel charge.
Receipts, deliveries and fuel must each be nonnegative before any loss
or boundary aggregation. For consecutive gas days the last approved closing
inventory must equal the next opening inventory on the same basis. At
month-end, match by station name or inventory point. A station rename
preserves the link through the meter, and a meter replacement preserves it
through the station. Reject a name and point that identify different prior
balances or two openings claiming one close. A station sharing neither
identifier starts independently. Correcting the prior closing day's inventory
ticket makes the dependent read stale. A later approved change to the absolute
closing balance also makes the dependent read stale, even when the metered
change is identical. A receipt correction that preserves the closing balance
and inventory ticket leaves the opening valid.

The signed station detail includes `opening_inventory` for each station
carried across month-end. It identifies the closing day, amount, meter,
claim, CAS root and retained anchor that supplied the opening. The service
omits this field for standalone periods to preserve their signed bytes.
It selects the latest prior-month approval available at the recorded cut.
An adjoining series with only future evidence or an already superseded
inventory ticket cannot supply an opening.
Live reads recheck the evidence behind the full fold. A historical export
checks only the selected prefix. Missing or damaged evidence blocks the
dependent reads until it is restored, including when a later correction
has superseded the original posting.

Each window carries its own source and dated quote references. Purchased
gas and power use approved cents per Dth and cents per kWh respectively.
Stations may share an identical dated quote. A price change requires a
new quote reference. A change to the dated operating record, such as
maintenance cents or labor minutes, requires a new source reference.
Revising only the meter claims leaves these references available for reuse.
For each station and account, post differences of cumulative HalfEven cents
over the approved window series. The remainder carries into the next day
within that series. In-kind fuel has a separate valuation and no cash charge.
Labor uses hourly cents and minutes per time record. Maintenance uses invoice
cents. Accounts 854, 855 and 864 credit 232. Account 853 credits 242.
The service combines these with separate A&G and tax records and checks the
independent controls and income before making the month available. A newer
meter observation requires a fresh approval. Earlier approved signed cuts
remain available with their station evidence digests. These are bounded
synthetic observations, with no simulation, actual tariff or posting authority.

### Recover the station report from a specific approval

Run `fpline books slot show --book bk_gas --period 2026-02 --json`.
Choose one row of `data.outbox_cuts`. Use all three values from that row,
even if two approvals share a recorded cut.

```sh
fpline books slot show --book bk_gas --period 2026-02 \
    --outbox-at "$outbox_at" --approved-digest "$approved_digest" \
    --outbox-digest "$outbox_digest" --station-detail --json
```

`data.station_detail` contains only the report for that approval.
Its canonical BLAKE3 digest must match `stations.detail_digest` in the
last vintage of `data.outbox`. The additional field leaves the signed
month and its digest unchanged. Without the flag, the export omits the
report. A request for detail on a workpaper without stations fails.
The service requires the same operator and measurement permissions and
checks the retained inputs through that approval. Losing a later
correction's evidence does not invalidate an intact earlier prefix.

### Follow a decision into a signed month

An authentic outbox document can remain in the archive after a correction
reverses its charge. To check the charge against the service retaining the
measurements, supply the authorized decision history up to the desired
cut. The last revision in that prefix selects the decision.

```rust
let mut retained = node.retained_decision(&scope, &packets, &cuts)?;
let trace = retained.trace_month(request, &expected, &chart, &key)?;
```

Use an operator's `books.slot.show` request with `book`, `period`,
`outbox_at` and `approved_digest`. The optional `outbox_digest` and
the other selectors must match the independent `month::Expected`
selection. The service checks the meter vintages and
their stored evidence, then reads the installed Books prefix on that
same node. A stale cut, missing permission or mismatched export fails
the trace. A request for an earlier decision needs its own prefix.

For offline analysis, supply the selected month's full signed outbox,
scope, chart and verification key. This verifies the supplied bytes
without checking the current service installation.

```rust
let trace = decision.trace_signed_month(&signed_month, &expected, &chart, &key)?;
for posting in &trace.postings {
    // Read the journal amounts once for this request.
    let lines = &posting.request.lines;
    let contributors = &posting.allocations;
}
```

Each request must be active at the selected cut and match its issuing
approval and workpaper. Multiple meters and agreements can share one
request. Its lines cover the complete request and do not price individual
allocations. For example, the BD-1007 compressor work order with four
contributing edges has a single 4,000-cent expense. A correction replaces
it with 3,200 cents. The earlier decision still traces at the earlier cut.

`awaiting_outbox` retains the allocations whose dispatch is explicitly
pending. A claimed document that is absent or superseded fails the entire
trace. An approval with a Trench anchor cannot postdate the decision.
Every anchor shared with an earlier decision revision must match both
its publication number and its digest.
For ledger-only approvals the caller selects the cutoff by digest.
Keep the decision's disclosure label and ceiling with the trace. A shadow
request alone establishes neither a downstream FA entry nor a certificate.

### Identify the fuel charge for a single decision

Several stations can share one `om-transmission` request. Its total can
include an entire month's purchased gas, power and maintenance. To check
the fuel for one station, use the same operator request as above with
`station_detail` set to true. Supply the approved workpaper separately.

```rust
let trace = retained.trace_station_fuel(request, &expected, &key, &paper)?;
let invoice = trace.day.fuel_invoice();
let edges = &trace.month.postings[0].allocations;
```

For offline replay use
`decision.trace_station_fuel(&signed_month, &expected, &key, &paper, &detail)`.
Both readers verify the complete signed month and operating schedule.
The decision's asset selects the station. The Chicago gas day, boundary,
basis and fuel ticket must match the approved window. Every allocation
must cite its tracker, dated quote and live expense request. The shares
must sum to the fully purchased fuel, with zero unexplained gas. A missing
dispatch prevents this reconciliation. Use `trace_month` to inspect the
remaining partial paths.

In the synthetic `decision_fuel` example, two agreements take 40 and 60 Dth.
East and west each burn 100 Dth on February 2 at 400.505 cents per Dth.
East's first purchase left half a cent unpaid. East posts 40,051 cents
on the second day and `carry_delta_cents` is −½ cent. West posts 40,050.
The combined 854 debit for both stations and both days is 80,501 cents.
Use the daily invoice once across the two agreements. The split describes
physical quantities and grants no authority to divide the money.

### Compare decisions under the cited fuel clause

For a synthetic BD-1008 decision, select each arm through its own
`retained_decision` and operator request. Pass the independently reviewed
`CaptureAttribution` for the synthetic `fuel` term and the approved
replacement price in cents per Dth. Supply `None` for fixed terms or
`Some(provisional_dth)` for a tracker. The tracker must independently
balance the baseline before the comparison can proceed.

```rust
let before = baseline.into_fuel_arm(base_request, &base_month, &base_key, &base_paper)?;
let after = intervention.into_fuel_arm(new_request, &new_month, &new_key, &new_paper)?;
let value = before.compare(&after, &capture, price, recovery)?;
let preference = value.comparison.effects.owner_preference();
```

Every destination's `clause` is the BLAKE3 digest of `capture.body()`.
Both arms must cover the same agreements, trackers and mandate dates.
Use `baseline` and `intervention` on the same action and fork. One rule
must cover the whole Chicago gas day in that simulated world. The legal
selection cannot postdate either decision. The caller remains responsible
for the interpretation, the authorized legal history and its disclosure
rights. Keep the joined meter label and lower evidence ceiling with the
result. The result records both revisions, both signed months and the
tariff citation. It cannot authorize a transfer.

The `decision_capture` example holds deliveries at 1,000 Dth and reduces
receipts from 1,100 to 1,090 Dth. At 400 cents per Dth the 10 Dth saving
covers the extra 1,500 cents of maintenance under a fixed contract without
sharing. The owner gains 2,500 cents. Under a full true-up the common
provisional recovery equals baseline fuel, 100 Dth. The shipper gets one
10 Dth credit worth 4,000 cents and the owner loses 1,500 cents. For a
sharing rider or retention fraction, use `compare_clause` below for
sensitivity analysis. The decision reader refuses to infer those terms.

### Reconcile an approved fleet

Use `StationSeries` from `fpline_service::station_capture` with the `m1`
feature. Supply the complete station export line, the independently pinned
`month::Expected`, the local signing key and the approved workpaper object.

```rust
use fpline_service::station_capture::StationSeries;

let series = StationSeries::read_export(&line, &scope, &key, &paper)?;
let joint = series.boundaries.get("boundary_joint").ok_or("missing boundary")?;
let fleet = series.expenses()?;
let posted = fleet.posted_cents()?;
let exact = fleet.exact_cents()?;
let joint_cost = joint.expenses().exact_cents()?;
let totals = joint.residual_totals()?;
for difference in &joint.residuals {
    println!("{} {} {} Dth", difference.station, difference.day,
             fpline_units::rational::format_rational(difference.unallocated_dth));
}
```

Each boundary reports the signed inventory change, losses, unallocated
Dth, variance and split between purchased and retained gas. It also
reports gas, power, labor and maintenance charges. The reader rebuilds
each station's dated invoices and checks their posting lines and source
roots against the active journal. For a historical export, it uses only
that approval's report and journal prefix. Offline checks cover the
supplied evidence. Checking whether a later reading has superseded it
requires the service.

`series.expenses()` checks the whole fleet against the selected approval's
net trial balances for purchased gas (854), power (855), labor (853)
and maintenance (864). Account 854 can also include signed tracker
adjustments. The check counts each currently priced boundary once and
leaves those adjustments out of `fleet.gas_cents`. A withdrawn price
contributes no active posting. Use `series.month.fuel_history.last()`
to distinguish a withdrawal, an unapproved price and a priced zero.

`posted_cents()` sums the four station charges. `exact_cents()` restores
the outstanding gas and power remainders. Payroll retains the approved
rounding of each time record. Both totals exclude administrative charges,
the separate `retained_value_cents` and all unallocated gas.
`joint.expenses()` gives the same breakdown for just that boundary.

In `opposing_carries`, each of two stations buys 400.5 cents of gas and
1.5 cents of power. The posted amounts are 800 cents for gas and 4 for
power. The gas remainder is +1 cent and the power remainder is −1 cent.
Rounding the fleet invoices together would incorrectly post 801 and 3.
Both calculations give 3,804 cents including wages and maintenance.
Only the first agrees with each signed account.

When the same approval computes an ending rate base, the live close also
checks account 854 against the posted station purchases plus the signed
tracker adjustment. Only the tracker asset and liability enter the fuel
component of rate base. In `ending_purchased` and `ending_retained`, the
station burns 100 Dth. Buying that gas adds 40,000 cents to expense.
Both approvals give the same ending rate base of 37,350,000,000 cents.

When a station workpaper includes transport, `StationSeries::read` also
checks its plan, system, recorded cut, billing input and full set of
approved price documents against the signed evidence. An index from
another source at the same price fails this check. Independent station
and billing boundaries can coexist. If they share a boundary or tracker
identifier, the pair must agree. The service checks this pairing before
signing, including when the price rounds to zero.

In the [March transport replay](../../tests/e2e/bd142_transport.py),
the March 1 station burns 15,000 Dth and buys 100 Dth at 400 cents each.
The remaining 14,900 Dth incur no cash expense. The same 40,000-cent
purchase appears in each of these synthetic month-end results.

| Approval | Tracker adjustment in cents | Net debit to 854 in cents | Ending rate base in cents |
|---|---:|---:|---:|
| Shared credit | 42,347,550 | 42,387,550 | 27,332,652,450 |
| Repriced to a rounded zero | 0 | 40,000 | 27,375,000,000 |
| Shortfall | −93,164,610 | −93,124,610 | 27,468,164,610 |

In the `shared_boundary` example, two stations burn 400 Dth over two
days. They retain 397½ Dth and purchase 2½ Dth at 400½ cents per Dth.
Account 854 receives 1,001 cents. The outstanding quarter cent is the
sum of each station's **last** gas carry. The stations post 7,007 cents
of expense at an exact cost of 7,007.25 cents. Adding every day's carry
would count outstanding balances twice. The unexplained 6 Dth remain
outside both purchases and retained fuel.

Use `joint.residuals.is_empty()` to check whether every station and day
balances. The signed net `unallocated_dth` alone can hide discrepancies.
In the `offsetting_windows` example, east has +3 and −3 Dth on successive
days. West has −3 and +3 Dth on those same days. Each station and each
day nets to zero. The four differences still total 6 Dth of excess
receipts and 6 Dth of shortfalls. `residual_totals()` returns both as
nonnegative amounts in `excess_dth` and `shortfall_dth`.

Each difference includes the window's balance variance in Dth squared.
Match its `source_digest` to `source` in the selected report's `windows`
to inspect the four meter tickets. These differences stay unallocated
and have no effect on charges. If a gross total exceeds the arithmetic
range, the individual differences remain readable.

### Check opening stock against the previous month

Retain the prior station export at the approval that supplied the opening.
Read each export with its own expected pins and approved workpaper.

```rust
let january = StationSeries::read_export(&jan_line, &jan_scope, &key, &jan_paper)?;
let february = StationSeries::read_export(&feb_line, &feb_scope, &key, &feb_paper)?;
let openings = february.opening_from(&january)?;
let source = openings.get("east_new").ok_or("missing prior close")?;
```

Here `source.station` is the January name and `source.closing_dth` is
the absolute stock in that workpaper. The last meter reading measures
only the day's change. A correction can move both endpoints by 1 Dth
and leave that reading unchanged.

The two series must meet at a month boundary in the same simulated world,
entity and meter plan. The reader matches each station by name or inventory
point and checks the basis, closing amount, day, point, claim, CAS root
and recorded anchor against the signed opening. An independent station
has no entry. An ambiguous match, missing link or extra link fails the
whole comparison. A single export can establish internal consistency
but cannot establish which prior records were omitted. The pair checks
the selected approvals, even after a later correction.

### Compare a compressor action with its baseline

With the `m1` feature, use `fpline_service::station_capture` on two
authorized synthetic gas books. For each run, retain the original approved
`workpaper` object and the complete JSON output line from the selected
station export, including the final newline. Keep the expected month
digest and the local books signing key independently of the response.

```rust
use fpline_service::station_capture::{Alternatives, StationDay};
use fpline_units::Rational;

let baseline = StationDay::read_export(&base_line, &base_scope, &key, &base_paper)?;
let action = StationDay::read_export(&action_line, &action_scope, &key, &action_paper)?;
let change = baseline.compare(&action, Alternatives {
    effective,
    end_exclusive,
    cents_per_dth: Rational::from_integer(400),
    fixed_owner_share: Rational::from_integer(1),
    provisional_dth: Rational::from_integer(100),
})?;
```

Each scope is a `fpline_fa_bridge::month::Expected`. For separately saved
inputs, `StationDay::read` accepts canonical `data.outbox` bytes and the
original `data.operating_accruals.stations` report. The reader checks the
approved workpaper and station report against that cut, reconstructs
the operating entries with their invoice references, and checks both
sides against the active signed postings.

For each of the four readings, the reader reconstructs the CELL-MEAS
evidence and checks its FMT-CAS-1 root. The report contains reduced
rationals, so the reader tries each exact FMT-QTY-1 scale up to 38.
It never rounds a reading to fit. It also checks the gas-day duration,
runtime, rounding rule, residual, meter variance and boundary totals.
When the report cites a prior close, its date must be the preceding
gas day and its inventory must match the approved opening. This lets
an offline reader detect changed quantities
even when receipts and deliveries move together and the posting amounts
stay unchanged. The service still verifies the stored objects and their
writer provenance when it serves the cut.

The `StationDay` readers require a single station and gas day. For a fleet
or a longer interval, read each complete export with `StationSeries` and
select the same station and date from both verified reports.

```rust
let before = base_series.station_day("east", day)?;
let after = action_series.station_day("east", day)?;
let change = before.compare_operating_costs(after, terms)?;
```

Use `before.window_digest()` and `after.window_digest()` to locate the
two `source` values in the signed reports. Selecting a day never changes
the month digests. An absent station or date fails the lookup. Each
selected day requires fully purchased fuel. Earlier days can include
retained gas. Only their purchases enter the supplier invoice.

Daily gas and power charges are differences of cumulative rounded invoices
for the same station. Each day's remainder is the closing balance less
the opening balance. For example, in `fleet_tie` both arms use 1 kWh at
1½ cents on the second day. The earlier power costs are 1½ and 2 cents.
The second day therefore posts 1 cent in the baseline and 2 in the
intervention. At 150 cents per Dth, the 10 Dth saving covers the extra
1,500 cents of maintenance exactly. A booked loss of 1 cent plus a
1-cent carry adjustment gives a tie. Another station on the same tracker
adds 9,000 cents of maintenance to the fleet and leaves this decision unchanged.

The runs must share the physical and commercial scope and the
dated price document. Service, delivery, inventory endpoints, quality
and other losses must agree. A fleet total, an in-kind allocation or a
nonzero residual cannot establish savings here. When two approvals cite
the same station record, its operating inputs must match. Meter tickets
and quotes have their own evidence.

`compare` holds electricity use and paid minutes constant. Maintenance
can increase or stay unchanged. For an intervention that also changes
power or labor, call `baseline.compare_operating_costs(&action, terms)`.
Its `change` gives the action minus the baseline for posted labor (853),
power (855), maintenance (864) and the separate power invoice remainder.
The tariff requires a nonnegative total `exact_cost_cents`. This total
includes the power remainder and uses wages rounded per time record.

Both methods return a `Comparison`, directly or in `outcome`.
`booked_saving_cents` is the reduction in purchased gas expense (854)
less the change in the three other posted accounts. Add `carry_delta_cents`
to restore the gas and power remainders before assigning the benefit.
Both `fixed` and `tracker` give gas quantities and the unrounded
`exact_owner_net_cents` and `exact_shipper_value_cents`. These two values
sum to the booked saving plus the carry delta. Each principal's value
rounds independently to the nearest cent, with ties to even, for
`owner_net_cents` and `shipper_value_cents`. The two signed month digests
identify the inputs.

The BD-1017 integration test checks the result against the independent
BD-1008 gas-day examples. At 400 cents per Dth, saving
10 Dth lowers account 854 by 4,000 cents. Account 864 adds 1,500 cents.
Under the fixed bill, the owner keeps 2,500 cents. Under full true-up,
the shipper receives 10 Dth and the owner bears the 1,500-cent cost.
These are alternative allocations of the same benefit. The comparison
creates no additional journal entries and requires zero unexplained gas.

### Apply one clause to the approved gas days

Use `compare_clause` when only one clause applies. It takes the effective
interval, the clause and an approved price that must match both station
quotes. It derives changes in paid time, power and maintenance from the
same signed records as `compare_operating_costs`.

```rust
use fpline_tariff::capture::compressor::Clause;

let result = baseline.compare_clause(
    &action,
    effective..end_exclusive,
    Clause::Retention { fraction: Rational::new(1, 11)? },
    Rational::from_integer(400),
)?;
let owner = result.effects.exact_owner_net_cents;
let shipper = result.effects.exact_shipper_value_cents;
```

At one eleventh of receipts, the bill falls from 100 to 1,090/11 Dth.
The shipper keeps 10/11 Dth through that smaller bill. No second credit
is due. The owner keeps 100/11 Dth of the 10 Dth saved. Under the
synthetic assumption that this gas offsets purchases at the approved
price, the owner nets 23,500/11 cents after the 1,500-cent cost. The
shipper gains 4,000/11 cents. Together they account for the 2,500-cent
saving. Both books still show the operator's original purchases.

The clause changes the decision at 160 cents per Dth. The fixed bill
leaves the owner 100 cents ahead. Retention leaves the owner 500/11
cents behind. The respective break-even prices are 150 and 165 cents
per Dth. Use the exact amounts for that comparison. The purchase
saving in `booked_saving_cents` plus `carry_delta_cents` includes both
principals and already deducts the change in non-gas expenses.

### Find the owner's break-even point

Use `fixed.owner_preference()` or `tracker.owner_preference()` to compare
the owner's alternatives before rounding. At 3/8 fixed capture, the
owner keeps 3.75 Dth. Prices of 399.9, 400 and 400.1 cents per Dth give
owner returns of −3/8, 0 and +3/8 cent. All three round to zero. Only
the middle price is a tie.

Use `break_even_price()` on either allocation to find the replacement
price in cents per Dth at which the owner's exact return is zero.
Full fixed capture gives `At(150)`. Full true-up gives `Unreachable`
because the owner keeps no gas and still pays 1,500 cents.
`break_even_fixed_share()` asks how much of the physical saving the
owner would need to keep under a fixed contract at the approved price.
Both allocations give `At(3/8)` at 400 cents per Dth. These sensitivities
use the unrounded cost and confer no authority to change the terms.

Prices must be nonnegative and shares must lie between zero and one.
`EveryValue` means the cost and the quantity being valued are both zero.
With extra fuel use and zero cost, a price of zero can be the only tie.
In that case a higher price favors the baseline.

At the same gas price, using 2,000 more kWh at 1.5 cents per kWh adds
3,000 cents. The owner now loses 500 cents under the fixed bill despite
saving the same 10 Dth. Full capture now needs 450 cents per Dth to
break even. At 400 cents per Dth no feasible share covers the cost.
Even a change from 1 to 1.5 kWh matters. Both
bills post 2 cents, but the extra 0.75 cent reduces the rounded fixed
benefit from 2,500 to 2,499 cents.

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

BD-142 uses KA-FA-03 and KA-FA-08 hand values and the
[public BD-090 vectors](../../fixtures/fa_bridge/ka_fa_smoke_vectors.toml)
for KA-FA-01, KA-FA-02 and KA-FA-04. These vectors are unsealed.
The CLI and daemon harness reconstructs body and fold digests separately
from Rust, checks 48 tax book-months, two gas plant months, seven
excess-ADIT months and a four-month return example with a restatement,
and verifies the log in CAS.

## Ask questions about one workpaper

The [August package](../../fixtures/fa_bridge/books_questions.json)
contains two approvals for the same synthetic gas month. The corrected
one includes the tax workpaper, financial drivers and contract revenue
observations. Each calculation uses separate illustrative inputs.

From the repository root, start an M1 service with its own private directory.
Keep this shell running and copy the printed directory to the next shell.

```sh
demo_dir=$(mktemp -d /tmp/fpl-questions.XXXXXXXX) || exit 1
printf '%s\n' "$demo_dir"
fplined --role daemon --data-dir "$demo_dir/node" --socket "$demo_dir/s" \
  --credential-out "$demo_dir/operator" \
  --books-replay fixtures/fa_bridge/books_questions.json \
  93e52478a6b13813d6b5cd3d2b3418bff7f136866b9bfb43bf1f65e80962028a
```

Set `demo_dir` in the second shell. Use the matching CLI after the
socket and operator credential appear. List the available questions
and inspect the financial selectors before running the example.

```sh
export FPLINE_SOCKET="${demo_dir:?}/s" FPLINE_CREDENTIAL_FILE="$demo_dir/operator"
fpline question list --milestone M1 --match Q-FA- --human
fpline question show Q-FA-04 --human
fpline question run Q-FA-01 --book bk_gas --period 2024-08 --account 254 --human
fpline question run Q-FA-03 --book bk_gas --period 2024-08 --human
fpline question run Q-FA-04 --book bk_gas --period 2024-08 --definition metrics@1 --human
```

The JSON answer stays on stdout. `--human` adds a summary on stderr.
Use `data.steps[].envelope.data` to inspect the supporting evidence.

* **Q-FA-01** reconciles the selected account to every register line,
  including reversals. The $42 million credit, its reversing debit and
  the new $56 million credit leave account 254 with a $56 million credit
  balance. Cite the workpaper and fold digests. The shadow supplies no
  certificate.
* **Q-FA-03** pairs the provisional close with its active keys and
  receipts. The corrected tax posting is active. Its close task still
  waits on the missing Prover period close.
* **Q-FA-04** uses `metrics@1` by default. The example yields $14 EBITDA,
  $12 DCF, 2.4× coverage and a 2× ratio of debt to trailing twelve-month
  adjusted EBITDA ($60 / $30 under `debt-over-ltm-adjusted`).
  Each step preserves its named
  definition, exact fraction, units and calculation. The final step
  explains a $730,000 decrease in contract revenue. It does not attribute
  the change in DCF. Both schedules must exist on the same approval.

The recipes require operator read access in Gym or Shadow. A supplied
`--as-of` must match the current anchor. The package digest identifies
the installed inputs. If a later step refuses, the caller gets the
refusal without earlier results. For a workpaper without a revenue
bridge, use `books metric run` for an individual metric.

## Derive returns from the ending gas balances

This synthetic example follows one gas plant and its deferred tax liability.
The operator approves the income, debt return, equity share and working
capital. The service computes the denominator for both return measures.
The package cannot supply a second rate base.

Generate the input from the repository root.

```sh
demo_dir=$(mktemp -d /tmp/fpl-ending.XXXXXXXX) || exit 1
pin=$(python3 -I -B - "$demo_dir/my-books.json" <<'PY'
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path("tests/e2e").resolve()))
import bd142_books as example
assert example.tl.blake3_file(str(example.FIXTURE)) == example.PIN
assert example.tl.blake3_file(str(example.VECTORS)) == example.VECTORS_PIN
raw = example.encode(example.ending_package(json.loads(example.FIXTURE.read_bytes())))
with open(sys.argv[1], "xb") as output:
    output.write(raw)
print(example.tl.blake3_hex(raw))
PY
) || exit 1
printf 'Example directory %s\nPackage digest %s\n' "$demo_dir" "$pin"
```

Run the [daemon command](#inputs) in that shell with this directory and pin.
In a second shell, set `demo_dir` to the printed directory. Once the socket
and credential file appear, compare February with March.

```sh
export FPLINE_SOCKET="${demo_dir:?}/s" FPLINE_CREDENTIAL_FILE="$demo_dir/operator"
for month in 2024-02 2024-03; do
  fpline books metric run --book bk_gas --period "$month" --metric ReturnOnRateBase --definition ferc-after-tax-ending-total
  fpline books metric run --book bk_gas --period "$month" --metric EarnedEquityReturn --definition ferc-after-tax-ending-equity-net-of-debt
done
fpline books slot check --book bk_gas --period 2024-02
fpline books trial-balance explain --book bk_gas --period 2024-03 --account 254
fpline books close status --book bk_gas --period 2024-04
```

Read `data.ending_rate_base` for the calculation in USD cents. The table
uses dollars. Subtract the accumulated depreciation reserve from gross
in-service plant to get net plant. Subtract the applicable ADIT deduction
and the remaining customer liability, then add $15 million working capital.
Construction work in progress stays outside the calculation.

| Month | Net plant | ADIT deduction | Customer liability | Ending rate base |
| --- | ---: | ---: | ---: | ---: |
| Jan 2024 | 398,958,333.33 | 84,000,000 | 56,000,000 | 273,958,333.33 |
| Feb 2024 | 499,457,137.49 | Excluded | 42,000,000 | 472,457,137.49 |
| Mar 2024 | 497,958,079.16 | 84,000,000 | 0 | 428,958,079.16 |
| Apr 2024 | 496,459,020.83 | 84,000,000 | 0 | 427,459,020.83 |

In February the no-allowance policy makes `adit_deduction_cents` null.
The $84 million balance in account 282 remains visible. A $14 million
release leaves $42 million in account 254. In March the approved addendum
restores the deduction and the final release clears 254. In April the
installed plant still depreciates. Carrying ADIT into April supplies no
new tax close receipt.

For total return, divide $20 million of after-tax operating income by the
ending rate base. For equity return, subtract $5 million of debt return
from income and divide by exactly half the base. The CLI preserves the
fraction even when the equity base includes half a cent.

### Workpaper requirements

* Use `returns.ending_rate_base` in place of `returns.rate_base_cents`
  throughout a contiguous gas series. Include signed `working_capital_cents`,
  `tax_policies` and `previous_workpaper_digest`. The first predecessor is
  null. Each later current approval names the previous month's current
  workpaper digest. The separate `replaces` field links corrections within
  the month. To inspect a January revision followed by reapproval of
  February, use `example.restated_ending_package` in the builder above.
* Start with a gas tax remeasurement and a [tracked origin](#follow-excess-adit-through-the-last-installment).
  The old amount opens 282. Later cuts must carry the previous ending
  ADIT. Use `tax: null` in months without a new cut and include each due
  release, even a zero. The register must reconcile both 282 and 254.
* Supply effective-dated tax policies in strictly increasing order.
  Each row has a unique `pol_` ID in `policy`, an `effective` month,
  a `regime` and an `addendum`. Use null for `Corporate` and
  `PassThroughNoAllowance`. For `PassThroughWithAddendum`, name the
  addendum with a `pol_` ID. Retain the history through the prior
  approval. A new row takes effect in the current month.
* Include the [capital schedule](#replay-gas-plant-and-construction-costs).
  The example above has only tracked excess ADIT in regulatory accounts.
  A transport workpaper also needs the [approved fuel treatment](#include-fuel-in-the-ending-rate-base).
  Both examples are synthetic and leave the close incomplete.

## Follow excess ADIT through the last installment

This synthetic example records two $56 million excess deferred tax
liabilities. The first follows the average rate assumption method (ARAM).
An order sets the second schedule. Each release uses the installment
calculated when the original liability was recognized.

Generate the input from the repository root.

```sh
demo_dir=$(mktemp -d /tmp/fpl-releases.XXXXXXXX) || exit 1
pin=$(python3 -I -B - "$demo_dir/my-books.json" <<'PY'
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path("tests/e2e").resolve()))
import bd142_books as example
assert example.tl.blake3_file(str(example.FIXTURE)) == example.PIN
raw = example.encode(example.regulatory_package(json.loads(example.FIXTURE.read_bytes())))
with open(sys.argv[1], "xb") as output:
    output.write(raw)
print(example.tl.blake3_hex(raw))
PY
) || exit 1
printf 'Example directory %s\nPackage digest %s\n' "$demo_dir" "$pin"
```

Run the [daemon command](#inputs) in this shell using the new directory
and pin. In a second shell set `demo_dir` to the printed directory. When
the socket and operator file appear, inspect the releases.

```sh
export FPLINE_SOCKET="${demo_dir:?}/s" FPLINE_CREDENTIAL_FILE="$demo_dir/operator"
fpline books trial-balance show --book bk_gas --period 2025-01
fpline books slot check --book bk_gas --period 2025-03
fpline books trial-balance explain --book bk_gas --period 2025-04 --account 254
fpline books slot show --book bk_gas --period 2025-05
fpline books trial-balance explain --book bk_gas --period 2025-06 --account 407.4
fpline books close status --book bk_gas --period 2025-06
```

Read `data.excess_adit` for the combined balance and its
`closing_by_item_cents` field for the split. The API uses USD cents.
The table uses millions of dollars and reflects the latest approvals.

| Month | Opening | Recognized | Released | Closing |
| --- | ---: | ---: | ---: | ---: |
| Dec 2024 | 0 | 56 | 0 | 56 |
| Jan 2025 | 56 | 56 | 14 | 98 |
| Feb 2025 | 98 | 0 | 14 | 84 |
| Mar 2025 | 84 | 0 | 38 | 46 |
| Apr 2025 | 46 | 0 | 0 | 46 |
| May 2025 | 46 | 0 | 0 | 46 |
| Jun 2025 | 46 | 0 | 46 | 0 |

March combines $28 million of ARAM with $10 million under the order.
April retains the original $20 million debit and its reversal. May has an
approved zero installment and no journal lines. Both leave $46 million
outstanding. On slot reads, account explanations and close status,
`data.regulatory.items` shows only items due that month, including each
source workpaper, evidence reference, policy, approval and installment.

Use `data.excess_adit_schedule` on the same reads or the trial balance
to look ahead from each month's closing balance. Q-FA-03 and Q-FA-01
for 254 or 407.4 show the same schedule. In March, the corrected order's
`next` release is zero in April. Its `next_positive` release is $46 million
in June. After June both fields are null. These amounts follow the
approved recognition workpaper even if later periods are absent from
the replay. Future installments create no posting in the selected month.
The schedule covers only identified excess ADIT. Other entries in 254,
including fuel deferrals, stay separate.

To track a gas liability, add `regulatory_origin` to its recognition
workpaper. Include a unique `rga_` item ID in `item`, a legal fact ID in
`origin_lf`, the named decision maker in `principal`, a nonzero evidence
digest in `evidence`, an explicit `recovery_state` of `Probable`, and
`start` as a later YYYY-MM. The operator pin covers these synthetic
assertions. The daemon does not authenticate the underlying decision.
Uncertain or disallowed items require separate review and cannot use this
release path.

In each due month supply `regulatory_releases` with one reference per
item. Each reference contains exactly `item`, `workpaper` and
`workpaper_digest` from the recognition vintage. Set `tax` to `null` when
the month has releases and no new tax recognition. The daemon sums the
due installments into one `close-regamort` entry, debiting 254 and
crediting 407.4. It checks the resulting register against the schedules
and excludes unrelated fuel deferrals and untracked tax cohorts.

Keep every installment through the latest gas month in the package,
even when an order sets it to zero. A correction keeps the item identity,
start and period count. Update all affected release references to the
latest approved recognition. A replacement to zero withdraws a live
entry. A release-only workpaper leaves the tax close task missing.

## Replay gas plant and construction costs

The [example builder](../../tests/e2e/bd142_books.py) includes a separate
two-month package for the synthetic gas book. From the repository root,
generate a fresh pinned input with the following command.

```sh
demo_dir=$(mktemp -d /tmp/fpl-plant.XXXXXXXX) || exit 1
pin=$(python3 -I -B - "$demo_dir/my-books.json" <<'PY'
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path("tests/e2e").resolve()))
import bd142_books as example
assert example.tl.blake3_file(str(example.FIXTURE)) == example.PIN
raw = example.encode(example.capital_package(json.loads(example.FIXTURE.read_bytes())))
with open(sys.argv[1], "xb") as output:
    output.write(raw)
print(example.tl.blake3_hex(raw))
PY
) || exit 1
printf 'Example directory %s\nPackage digest %s\n' "$demo_dir" "$pin"
```

Run the [daemon command](#inputs) in this shell with the new directory
and pin. In a second shell set `demo_dir` to the printed path and run
these reads after the socket and operator file appear.

```sh
export FPLINE_SOCKET="${demo_dir:?}/s" FPLINE_CREDENTIAL_FILE="$demo_dir/operator"
fpline books trial-balance explain --book bk_gas --period 2024-01 --account 107
fpline books slot check --book bk_gas --period 2024-02
fpline books trial-balance explain --book bk_gas --period 2024-02 --account 432
fpline books trial-balance explain --book bk_gas --period 2024-02 --account 108
fpline books close status --book bk_gas --period 2024-02
```

January's projects carry 60% and 40% of eligible construction work in
progress (CWIP). The allowance for funds used during construction (AFUDC)
adds 30,333,333 borrowed cents and 32,000,000 equity cents to account 107.
The February correction puts the remaining work in service. Account 432
retains both the original 5,000,000-cent credit and its offsetting debit.
Use these expected amounts in USD cents to check the two February vintages.

| February workpaper | Eligible CWIP | AFUDC | Depreciation | Closing reserve |
| --- | ---: | ---: | ---: | ---: |
| Original | 1,200,000,000 | 5,000,000 | 135,952,917 | 10,015,119,584 |
| Corrected | 0 | 0 | 137,452,917 | 10,016,619,584 |

Use `data.capital` on close status, slot reads and account explanations
for the current project and group calculations. The trial balance shows
the month's movements. The opening balances come from the pinned workpaper.
The service checks the closing balances against the shadow register, including
reversals, and checks adjacent capital months in chronological order.

The optional `capital` workpaper section follows these conventions.

* Set `timing` to `first_of_month`. Each project specifies opening CWIP
  net of asset retirement costs, cash additions (107 against 131), and
  the amount placed in service (101 against 107). Both movements occur
  before computing the eligible average. Each project names its plant
  group, state and last milestone. Cancelled or overdue projects refuse
  with 517. A zero eligible balance accrues nothing. Once all projects
  are settled, use `projects: []` with the existing plant groups to keep
  recording depreciation. Outstanding CWIP must still carry forward.
* Supply one annual `funding` basis with a source, equity rate source,
  cessation window in months, and the four financing balances and rates.
  Use integer cent strings and reduced annual fractions such as `1/20`.
  The bridge applies short-term debt once to the total eligible balance.
  Each rounded component is split by eligible project balance using
  largest remainders. Equal remainders favor the lower project ID.
* Each `groups` row names an account from 366 through 369, opening gross
  plant and reserve, retirement at original cost, removal cost, salvage
  and effective-dated studies. Project transfers supply the additions.
  The bridge applies the latest effective study to average opening and
  closing plant. Retirements and removal debit 108. Salvage credits 108.
* Include the complete schedule again on corrections. The `capex`,
  `inservice`, `close-afudc` and `close-depr` slots each have an independent
  generation. A correction to zero withdraws the earlier entry. The
  current annual inputs and past effective studies must agree across
  linked months. A summary over 32 legs or 8 KiB, or more than 20 total
  entries in a book-month, refuses with 516.

This synthetic convention covers cash-funded additions and first-day
transfers only. The source and study identifiers record the operator's
approved inputs. The service does not independently authenticate them.
Missing earlier close tasks keep these receipts waiting.

## Trace a corrected invoice and payroll

From the project root, prepare a synthetic gas month with two approved
vintages. The [example builder](../../tests/e2e/bd142_transport.py) uses
the pinned tax fixture and an explicit ending rate base. It needs no
meter plan. Start the M1 daemon as described under [Inputs](#inputs).

```sh
demo_dir=$(mktemp -d /tmp/fpl-costs.XXXXXXXX) || exit 1
pin=$(python3 -I -B - "$demo_dir/my-books.json" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0, str(Path("tests/e2e").resolve()))
import bd142_transport as example
raw = example.encode(example.operating_package())
with open(sys.argv[1], "xb") as output:
    output.write(raw)
print(example.tl.blake3_hex(raw))
PY
) || exit 1
printf 'Example directory %s\nPackage digest %s\n' "$demo_dir" "$pin"
```

In the second shell, use the credentials described under [Outputs](#outputs).

```sh
fpline books slot check --book bk_gas --period 2027-03
fpline books trial-balance explain --book bk_gas --period 2027-03 --account 232
fpline books trial-balance explain --book bk_gas --period 2027-03 --account 242
fpline question run Q-FA-01 --book bk_gas --period 2027-03 --account 232
fpline question run Q-FA-03 --book bk_gas --period 2027-03
fpline books metric run --book bk_gas --period 2027-03 --metric EBITDA --definition ferc-operating-income-plus-da
fpline books close status --book bk_gas --period 2027-03
```

The two station work orders first total $120. Correcting `wo_a` from
$100 to $95 reverses $120 and credits $115. The $80 professional bill
still belongs to the other vendor. Account 232 therefore ends with
$195 payable. Account 242 carries $30.02 of earned, unpaid wages.
March's share of a $1,200.06 annual net property levy is $100.01.
Total expense falls from $330.03 to $325.03. The approved income-tax
provision stays fixed, so both EBITDA and after-tax income rise by $5.

The corrected March 31 snapshot splits the two station work orders
across two dates even though they share a single posting.

| Due in 2027 | Payees | Amount due | Cumulative |
| --- | --- | ---: | ---: |
| April 1 | Both employees | $30.02 | $30.02 |
| April 15 | Parts vendor and auditor | $100.00 | $130.02 |
| April 22 | Parts vendor, corrected invoice | $95.00 | $225.02 |
| April 30 | County | $100.01 | $325.03 |

Close status, slot reads, trial balance and Q-FA-03 include
`operating_payables` for the approved month. Read `by_due` for daily
and cumulative cents. Follow each `by_account` obligation's `source_key`
to an active receipt and `items` to the documents in `operating_accruals`.
Trial balance explanations and Q-FA-01 scope the schedule to the requested
payable account. The service omits it for unrelated accounts, absent
schedules and stale transportation evidence. These amounts cover the
selected month's accruals only. Later payments and unpaid balances from
earlier months are outside this view.

The optional `workpaper.operating_accruals` object selects
`pol_gas_operations_v1`. Each `items` entry holds a `document` and its
canonical BLAKE3 `digest`. The document names a unique monthly line
`id`, `source_digest`, `party`, `cost_center`, `kind`, service `date`
in the period and `due` within 365 days after month-end.
The [Part 201](https://www.law.cornell.edu/cfr/text/18/part-201)
account pairs below are choices for this synthetic policy.

| Kind | Additional inputs | Debit | Credit | Control in cents |
| --- | --- | --- | --- | --- |
| `compressor_maintenance` | `invoice_cents` | 864 | 232 | `om-transmission` |
| `professional_services` | `invoice_cents` | 923 | 232 | `om-ag` |
| `compressor_payroll` | `hourly_cents`, integer `minutes` | 853 | 242 | `payroll-accrual` |
| `admin_payroll` | `hourly_cents`, integer `minutes` | 920 | 242 | `payroll-accrual` |
| `ad_valorem` | `assessment`, `annual_net_levy_cents` | 408.1 | 236 | `close-advalorem` |

The `controls` object must reconcile all three operating slots. Each
charge must be positive. Round each time record half-even. Use
`other_tax_scope: null` to leave other taxes missing. The only supported
complete scope, `"ad_valorem_only"`, requires the fourth control and
one month-end record per assessment. Use stable annual assessments and
distinct monthly evidence. The charge equals the difference between
rounded year-to-date shares of the net levy.

Subtract these expenses from `income_before_cents` to get statutory
operating income. If present, `financials.operating_income_cents` must
agree. Subtract the separately approved `income_tax_cents` provision
to obtain `returns.income_cents`. The provision is an input to this
reconciliation. It creates no additional posting.

Start the schedule at generation zero. A correction must retain previous
item IDs and tax scope, supply fresh source evidence for changed items and
replace each summary in full. The service checks every reversal and
replacement by account, party and cost center. Each receipt leg lists
the contributing IDs in lexical order and their Merkle mountain range
root, also sealed in the posting memo. On a reversal, `key` names the
correcting entry. Follow `source_key` and `source_workpaper_digest`
to the prior receipt and its historical documents in the input file.
The replacement line carries its own root and item IDs.

The adapter refuses schedules above 128 lines, entries above 32 legs or
8 KiB, and months above 20 receipts including corrections. It does not
split oversized entries, pay bills or authenticate external evidence.
The standalone example leaves the close incomplete because it supplies
no measurement, tracker or billing receipts. The linked transport test
exercises the first seven tasks together.

## Trace plant spending into distributable cash flow

Run the [corrected invoice example](#trace-a-corrected-invoice-and-payroll)
with `example.capital_metrics_package()` in place of
`example.operating_package()`. Start the M1 daemon with the new file and
digest under [Inputs](#inputs). In the [operator shell](#outputs), run

```sh
fpline books slot check --book bk_gas --period 2027-03
fpline books trial-balance explain --book bk_gas --period 2027-03 --account 131
fpline books trial-balance explain --book bk_gas --period 2027-03 --account 403
fpline books metric run --book bk_gas --period 2027-03 --metric DCF --definition adjusted-less-cash-costs-and-maintenance --human
fpline books metric run --book bk_gas --period 2027-03 --metric Coverage --definition dcf-over-declared-distributions
```

| March activity in USD | Original | Corrected |
|---|---:|---:|
| Maintenance of existing mains | 800,000 | 600,000 |
| Incremental capacity | 1,200,000 | 1,400,000 |
| Depreciation added back | 1,252,500 | 1,252,500 |
| EBITDA | 26,249,669.97 | 26,249,674.97 |
| Cash interest and taxes | 10,000,000 | 10,000,000 |
| Distributable cash flow | 15,449,669.97 | 15,649,674.97 |

The invoice correction accounts for the $5 increase in EBITDA. DCF also
increases by $200,000 because the replacement workpaper allocates less to
maintenance. Coverage divides DCF by $10 million of declared distributions.
The JSON amounts are integer cents. Coverage is a reduced fraction.

When a gas workpaper includes both `capital` and `financials`, each vintage
must reconcile before startup. This synthetic schedule covers depreciation
in account 403 only. Its group charges must sum to `da_cents`. Every positive
cash addition must appear once in `financials.capex` under the same project
and amount. Project order is immaterial. An unknown project, a missing
addition, or a one-cent difference fails reconciliation (513). Workpapers
with financials alone still use their approved standalone inputs.

Read `capital_reconciliation` on EBITDA and AdjustedEBITDA for the
depreciation amount and active posting key. DCF and Coverage also show
the cash key, project classes, maintenance deducted and growth excluded.
Only the cash addition debits 107 against 131. The transfer to 101 and
the construction financing allowance contribute no additional cash cost.
The approved workpaper supplies classification evidence. The service
does not authenticate external certificates. Missing qualifications (521)
or an unexplained reported DCF difference (520) withhold DCF and Coverage.

For a reversal, `key` identifies the correction and `source_key` and
`source_workpaper_digest` identify the original plant entry. Repeat
with `example.capital_metrics_package(withdraw=True)` to withdraw both
projects. Account 131 retains the original credits and reversing debits,
the current capex key is null, and the existing plant continues to depreciate.

## Compare FERC and GAAP activity

Run the [corrected invoice example](#trace-a-corrected-invoice-and-payroll)
with `example.basis_package()` in place of `example.operating_package()`.
This adds plant depreciation and a separate GAAP schedule. Start the
daemon under [Inputs](#inputs) and use the operator shell under
[Outputs](#outputs).

```sh
fpline books slot check --book bk_gas --period 2027-03 --human
fpline books trial-balance show --book bk_gas --period 2027-03 --human
fpline books trial-balance explain --book bk_gas --period 2027-03 --account 108 --human
fpline books close status --book bk_gas --period 2027-03 --human
```

The terminal summary on stderr shows gross turnover and each changed
account with its signed adjustment. The JSON on stdout retains the
complete comparison under `data.basis_bridge`.
The original, reversal and replacement each
contribute to gross activity. The corrected month has twelve receipts,
six active entries and 17,175,098,509 cents on each gross side. The GAAP
schedule reclassifies $5,000 of the $1,250,000 depreciation credit.
Signed amounts below use debit-positive USD cents.

| Account | FERC movement | CostOfRemovalReclass | GAAP movement |
| --- | ---: | ---: | ---: |
| 108 | -125000000 | 500000 | -124500000 |
| 254 | -5600000000 | -500000 | -5600500000 |

All other movements match one to one. The FERC register, ending rate
base and returns stay unchanged. This check covers period activity in
the synthetic gas book. It neither posts GAAP entries nor certifies an
ending balance sheet.

To supply a comparison, put `basis_bridge` beside `vintages` on the
month. Wrap its `document` with the canonical BLAKE3 `digest` of that
document and pin the complete package. The document contains
`book`, `period`, the current `ledger` and `workpaper_digest`, policy
`pol_gas_presentation_v1`, a `reviewer`, a separate `approval` and
the comparison's `source_digest`. Supply two arrays of up to 128 rows each.

* In `accounts`, include each `account` and its `net_debit_cents` once.
  Include every account with turnover, even if it nets to zero, and any
  new adjustment destination.
* In `adjustments`, supply a `reason`, positive `amount_cents` and
  distinct `source_digest` for each change. Use an empty array for an
  identity comparison. The [reason registry](../../registries/basis_reasons.toml)
  currently supports one removal reclassification bounded by the
  net credit to 108. The operator supplies the removal component.
  The service never derives it from a difference.

Bad pins, repeated accounts or stale workpaper links prevent startup.
A well-formed schedule that disagrees with the fold keeps the FERC reads
available. `books slot check` returns `FPLINE-REF-514` with exit 8.
The refusal explains what to correct. Read `basis_bridge.first_difference`
in the trial balance for the cause and, when applicable, the account.
Reapprove and repin after correction.
A stale transport cut hides the comparison until the cut is current.

The standalone example lacks upstream transport receipts, so its
reconciled comparison waits in the close sequence. The linked transport
test adds a February origin and March release alongside the current
tax recognition, refund and costs. That case supplies task 14 and still
leaves `metrics_and_regscreen` missing. A monthly return alone cannot
satisfy the shared annual screen.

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

   For correction review, both close status and `Q-FA-03` expose
   `data.correction_windows` keyed by physical boundary. Each retained
   close counts once across shared agreements. An empty map means there
   is no retained close to review. Check `points` under the boundary for
   the governing rule, window pin, `as_of`, `submission` and `deadlines`.
   Times are Unix seconds. Both cutoffs are exclusive. A submission at
   `submit_before` is already late, even when another point is still open.

   `open_corrections` and `commercial_disputes` count duties across the
   month's tickets at the selected measurement cut. Each point's
   `affected_days` lists only gas days with an outstanding correction
   or dispute and gives both counts for that day. A proposal alone
   preserves the approved input digest. Adoption changes the effective
   tickets and requires adjustment review. Neither a clear queue nor
   elapsed time proves final settlement.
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

For a current approval, close status, slots, the trial balance and Q-FA-03
return `data.transport_revenue`. Account explanations and Q-FA-01 include
it for 131 and 489.2. In each `by_agreement` row, add `original_cents` and
the signed `adjustment_cents` once. The result must equal both firm plus
usage and the sum of the `collections` amounts keyed by receipt ID.
Each adjustment retains its bill reference, CAS root and PPA reference.
Use `active_keys` to locate the contributing postings. On a reversing
line, `by_agreement_cents` belongs to the original `source_key`.

When one component falls to zero, its withdrawal reverses the prior
posting once. A subsequent zero produces no entry. Reinstatement advances
the generation. Each agreement still needs a positive, fully paid total.
Only the transport legs of 131 count here because capital also uses cash.

The [linked replay case](../../tests/e2e/bd142_transport.py) starts with
634,880,000 cents. Two compensations of −51,898 and +1,898 produce a
replacement total of 634,830,000 cents. A proposal leaves the prior
approval intact. Adoption or withdrawal changes the evidence. Close status
then returns the refreshed inputs and withholds the old fold digest.
Other period reads refuse with 561 until the correction is approved.
The corrected amount can reconcile while a fresh balanced physical close
and tracker valuation are still outstanding.

## Value compressor fuel before or alongside collections

Inspect `data.transport.tracker_state` in close status. When the state is
`ineligible`, `tracker_gap` explains which evidence is missing or inconsistent.
Compare `metered_fuel_dth` by boundary with `fuel_true_ups` by tracker.
The latter shows the retained quantity, eligible cost and settlements once
per tracker, even if multiple agreements cite it.
Each meter boundary needs a balanced current close, one in-kind tracker
and a full allocation of its receipt or delivery measurement. Agreements
sharing the tracker must cite the same original close. Prover applies the
filed fraction to each share, totals retention and subtracts measured fuel
and separately settled quantities from retention plus the opening credit.
Books requires agreement with the tariff true-up and its clause. This path
excludes LAUF, amended measurement bases and unallocated trackers.

When the state is `unpriced`, add `tracker_valuation` inside `transport` in
the next approved workpaper. Use the same retained anchor and input digest
as any settlement. Leave `settlement` null if no collections have been
approved. Supply one document per tracker, even for a zero balance.
The following example uses a synthetic March index of 325.25 cents per Dth.

```json
{
  "anchor": "<retained anchor>",
  "input_digest": "<transport input digest>",
  "prices": [{
    "document": {
      "source": "idx_march",
      "kind": "compressor_fuel",
      "period": "2027-03",
      "system": "SYS-A",
      "tracker": "trk_billing",
      "clause": "fuel-reset-1",
      "true_up_root": "<true_up.cas_root from the agreement>",
      "cents_per_dth": "1301/4",
      "accounts": ["18 CFR Part 201 Account 182.3", "18 CFR Part 201 Account 854"]
    },
    "digest": "<BLAKE3 of the canonical document>"
  }]
}
```

Replace the bracketed values. Hash the document alone as compact JSON
with sorted keys and no trailing newline. Use lowercase hex. Include the
whole valuation in the workpaper before approving and pinning the package.
The [example generator](../../tests/e2e/bd142_transport.py) shows the order.

The index must be a positive integer or reduced fraction in cents per Dth.
Multiply once per tracker and round once to the nearest cent, ties to even.
For 178,560 Dth retained and 465,000 Dth used, the shortfall is 286,440 Dth.
At the example price the shadow debits 182.3 and credits 854 for 93,164,610
cents. For excess retention supply citations in debit and credit order for
854 and 254. For a rounded zero supply an empty `accounts` array. No zero
entry posts. An existing deferral reverses in full.

Inspect `books slot check` for each boundary's `close-tracker` generations.
Repricing supersedes the prior generation. The account explanation retains
the original, reversal and replacement. Current approval completes the
tracker task even when the rest of the month remains incomplete.

After a correction or withdrawal invalidates the original true-up, close
status withholds the stale valuation and fold. To retire the prior deferral
in an approved correction, replace `tracker_valuation` with an object
containing the new `anchor`, new `input_digest` and `"withdraw": true`.
Omitting an approved valuation or withdrawing one that still reconciles
is refused. Retirement leaves the tracker task missing. It requires no
payment and supplies no corrected tariff true-up.

## Include fuel in the ending rate base

Start with the [gas ending balances](#derive-returns-from-the-ending-gas-balances)
and the [transport evidence](#link-a-gas-month-to-transportation-receipts)
for the same month. To include fuel, approve a workpaper with a complete
`transport.tracker_valuation` and add `"include_fuel_policy": "pol_fuel_deferrals"`
to `returns.ending_rate_base`. Use the ID of the policy that authorizes the
treatment. The operator's pinned approval is the authority for this simulation.
The service accepts neither fuel amounts nor a second rate base in that object.

With the simulation billing operator's credentials, compare the price evidence,
the two sources of account 254 credits and the resulting returns.

```sh
fpline books close status --book bk_gas --period 2027-03
fpline books trial-balance explain --book bk_gas --period 2027-03 --account 254
fpline books metric run --book bk_gas --period 2027-03 --metric ReturnOnRateBase --definition ferc-after-tax-ending-total
fpline books metric run --book bk_gas --period 2027-03 --metric EarnedEquityReturn --definition ferc-after-tax-ending-equity-net-of-debt
```

Match `data.ending_rate_base.fuel.valuation_digest` to the digest in
`data.transport.tracker_valuation` on close status. Each shortfall adds
its `asset_cents` in 182.3. Each shipper credit subtracts its
`liability_cents` in 254. The service checks the offset in 854 and
reconciles the combined 254 movement. Only tax enters `data.excess_adit`.
Transport collections and refund provisions do not change this denominator.

The [two-month harness](../../tests/e2e/bd142_transport.py) uses 325.25 cents
per Dth. Two contracts share one March credit. April opens with the exact
130,200 Dth credit, retains 288,000 Dth and consumes 450,000 Dth. The new
position is a 31,800 Dth shortfall. April also releases $14 million of
excess ADIT and records $1.25 million of depreciation.

| Month | Base before fuel (USD) | Fuel asset (USD) | Fuel liability (USD) | Ending base (USD) |
| --- | ---: | ---: | ---: | ---: |
| Mar 2027 | 273,750,000.00 | 0.00 | 423,475.50 | 273,326,524.50 |
| Apr 2027 | 286,500,000.00 | 103,429.50 | 0.00 | 286,603,429.50 |

Each approval uses the full closing quantity once. A later price replaces
the earlier valuation. Continue with the same system and carry outstanding
Dth by tracker and meter boundary, even if the price rounded to zero cents.
An unpriced or withdrawn true-up cannot support an ending-base approval.
While evidence is stale, metric reads return 561. Close status withholds
the fold digest and rate base. For an earlier stale cut, inspect
`stale_fuel_period` and correct the chain from that month forward.

## Approve a month-end refund provision

For a linked synthetic gas month, run `books close status` before approving
collections. Inspect `data.transport.refund_state` alongside the agreements.

* `ineligible` includes a `refund_gap`. Each exposed agreement needs one filing
  and an original bill with an unpaid provision through the last day of
  service month. The plan's collections must fall inside that agreement's
  service interval, with payment after month end. An August illustration on
  a March bill leaves the exposure visible and supplies no March amount.
* `unapproved` includes a `refund_candidate`. Compare its agreement keys,
  shipper, bill root, filing, cutoff, method and amounts against the original
  `bil_` records. Check the citations for 496 and 229. To accept the entire
  set, include the unchanged candidate as `transport.settlement.refund_provision`
  on the same approved workpaper as the full collections. Keep the anchor
  and input digest from that cut. Approving cash alone accrues nothing.
* `approved` means the shadow register has a `close-refund` entry. Inspect
  `books slot check` for its source workpaper and `refund_provision.items`.
  Use `books trial-balance explain` on accounts 496 and 229 to trace each
  debit and credit to its `party`, including reversals. The summary supports
  up to 16 shippers. The close task waits for earlier missing evidence.
* `stale` withholds the prior fold and its refund witness. A measurement
  correction requires a new refund basis. When the old provision is no
  longer eligible, approve the corrected collections with
  `"refund_provision": {"withdraw": true}` to reverse it explicitly. This
  leaves the task missing. A silent omission or withdrawal of an eligible
  provision is refused.

### Inspect an unresolved filing

On a current billing cut, inspect `data.refund_exposure` independently of
the reserve. Each claim identifies the agreement, shipper, filing and the
original bill reference and root. Match `input_digest` to the selected
transport cut. A correction can change that digest while the original
filing remains open. An unpriced illustration, an unapproved candidate
and a withdrawn provision all retain the filing. Before the first
subject-to-refund preparation there is no claim to display. A stale close
suppresses the projection until a current cut is available.

`production_amount` and `payment_due` stay `withheld`. The uncertainty
list distinguishes the governing order, day count, payment trigger,
applicable calendar and the synthetic calculation convention. A review
must match the original bill, cover the month through the proposed
payment horizon and be available at the requested knowledge cut. The
day-count receipt cannot also qualify the trigger. Even a complete review
supplies no authority to pay the illustrative amount.

Use the same views listed below for the reserve. In `Q-FA-01` on 229
or 496 and `Q-FA-03`, both steps must agree on the filing, its original
preparation and the billing cut. The exposure carries no posting and
adds nothing to account balances.

### Trace a shipper's reserve

Read `data.refund_reserve` on the trial balance, close status, slot views
or `Q-FA-03`. For the register, use `books trial-balance explain` or
`Q-FA-01` on account 229 or 496. The reserve is the approved service
month's provision, in USD cents. It excludes subsequent payment activity.

* For `accrued`, follow `by_shipper` to each party's principal, interest,
  total and `agreements`. Each agreement retains the bill root, filing,
  cutoff and tariff calculation method. The total is a credit on 229
  and a debit on 496. Count it once.
* Each register line's `refund_components` follows its `source_key` and
  `source_workpaper_digest`. A reversal uses the prior allocation even
  when the replacement posts the same total to different parties.
* For `withdrawn`, the current amount is zero and the shipper map is
  empty. The withdrawal key identifies the receipt and its `withdraws`
  reference. This records a reversal and supplies no evidence of payment.
* A preview with no approved provision omits the reserve. A stale cut
  withholds it until the correction is approved.

The linked fixture collects 1,000,000 excess cents each on March 30 and 31.
Under the synthetic inclusive ACT/365 convention, the March liability is
2,000,000 principal plus 658 interest. The April 2 payment illustration
includes another 822 cents. Only the March amount enters the March fold.
This workflow neither settles refunds nor qualifies an order, calendar or
interest convention for production.

## Known gaps

The file describes monthly workpapers. It does not
represent a closed company, a cumulative balance sheet, an independently
admitted FIX-SIM-1 episode or production billing. A full close needs
current evidence for every task, including an independently priced
tracker, any cashouts and refund provisions. The collection path does
not issue invoices, move cash, infer payment or certify a close. Live
preparation remains outside this read-only path. The three Q-FA recipes
still require acceptance on the assembled FIX-SIM-1 company.
The revenue bridge explains synthetic observations, independent of
the tax account balances.
