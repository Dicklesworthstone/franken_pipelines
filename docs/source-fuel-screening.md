# Source-derived cross-schedule fuel screening

The service exposes the shared gas cross-schedule engine through:

```sh
fpline ratebase screen run --recipe cross-schedule-fuel \
  --cid C000118 --year 2025 --vintage latest-at-cut \
  --as-of INPUT_ANCHOR --allow-older-cut
```

The service owner first installs a `CrossScheduleInput` for the reader's frozen
scope, CID and year. It covers one or more declared systems. Construct it with
`CrossScheduleInput::from_captured`, an unresolved `CrossScheduleSnapshot`,
sender taint and actual captured mapping/tolerance evidence. Add any further
captured explanatory material with `with_evidence`, then install the input
using `FilingReadConfig::with_cross_schedule_inputs`.

For a standalone daemon, serialize the input with
`fuel_inputs::encode_cross_schedule_input` and embed its complete JSON object in
the `cross_schedule_inputs` array of an owner
`fpline.filing-deployment/3` bundle. Start `fplined --role daemon` with
`--filing-config OWNER_CONFIG`. The loader verifies the canonical declaration and
installs it before issuing credentials, so the same file restores screening on
restart. Use the exact basis rows exposed by
`FilingDeploymentConfig::quantity_registry()` when constructing the snapshot and
quarter contracts. The
[deployment configuration guide](filing-deployment-config.md#cross-schedule-fuel-declarations)
describes the complete startup boundary and required epoch advances.

This owner API defines the interpretation of filing coordinates. Every nested
`FilingQuarterSource.selected` must be absent. The service resolves those slots
from real captured filing facts at the requested retained anchor, verifies their
material source pins and optional exact fact IDs, and uses the shared engine's
arithmetic. RPC callers supply no fuel values, station lists, subtotal claims,
quarter values, source permissions or tolerance numbers.

## Comparisons

The `cases` array retains one entry per declared system, with the original
filing identity, issuer vintage and source selectors:

| Comparison | Result |
| --- | --- |
| Page 508 station fuel against Page 520 fuel | Raw and adjusted station sums, signed differences, relative differences, tolerance, subtotal candidates and the cited excluded subtotal. Equality alone does not declare a subtotal. |
| Annual Page 520 against quarters | Each direct or compatible YTD-derived quarter, exact quarter sum, difference and disposition. An annual-minus-YTD Q4 remains `unsupported` with `construction_identity`. |
| Page 518 reported peak diagnostic | Annual deliveries including fuel divided by 365, alongside the reported peak. Physical-capacity inference remains `unsupported` with `reported_numbers_only`. |
| CER receipts comparison | Explicitly `unsupported` with `no_matched_series`. This service adapter has no admitted boundary-series input. |

Amounts use exact rational strings. Missing, nil, withdrawn, unknown-accuracy
and non-fuel observations remain distinct. Missing required operands yield a
270 refusal with the authorized per-comparison evidence. The `comparison_counts`
object retains complete, missing, unsupported and refused denominators.
An established issuer discrepancy remains visible in `state`. Otherwise,
unsupported comparisons make the aggregate state `undecidable`, even when a
different comparison is consistent or has a subtotal explanation. Missing
required inputs retain refusal priority. Read the individual dispositions and
denominators for the full coverage. These are declared-case
counts, not an independently qualified census.

Every response includes actual filing inputs and extraction provenance,
selection and admission witnesses, committed source references, a declaration
digest and a calculation digest. Owner interpretation witness annotations are
listed separately from actual committed `evidence_refs`. `assured` stays false
and the independent roster remains unevaluated. The route makes no physical
attribution or legal-effect claim. Requests with `--purpose meter-bias`,
`lauf-behavior` or `physical-capacity` refuse with 104.

## Record and prepare an internal packet

```sh
fpline ratebase screen register --recipe cross-schedule-fuel \
  --cid C000118 --year 2025 --vintage latest-at-cut \
  --as-of INPUT_ANCHOR --allow-older-cut --expect-anchor WRITE_ANCHOR \
  --key fpline1:sho.local.1:rsc:C000118:cross_schedule_fuel:FY2025:g0

fpline packet prepare --kind ratebase --cid C000118 \
  --screen SCREEN_ID --expect-anchor CURRENT_WRITE_ANCHOR \
  --key fpline1:sho.local.1:pkt:C000118:SCREEN_ID:FY2025:g0
```

Use the active world in both keys and substitute the returned `screen_id` in
the packet's `--screen` and key. The input cut and current write witness serve
different purposes. Repeating the same authorized request/key replays its
original receipt; a changed body conflicts. Both the screen and packet require
current whole-body Artifact permission in addition to permission to read the
underlying typed source evidence. Revoking source or artifact rights withholds
replay before opening archived bytes.

Captured sources and registered screens are durable. After reopening, reinstall
the same owner declaration with current disclosure configuration to replay it.
Replacing the declaration with a different interpretation does not revise an
existing screen. A changed or removed original declaration withholds replay of
that screen. Standalone configuration changes must advance `policy.epoch`; the
persisted epoch fence rejects substitutions at an unchanged epoch.

The service integration does not qualify KA-MEAS-05 or create the independent
`FIX-XSCHED-FUEL` roster. Those source and runner requirements remain separate.
