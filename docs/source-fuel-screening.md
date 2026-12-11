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
| CER receipts comparison | Captured daily CER energy against actual Page 520 receipts through the shared boundary-coverage owner. The output preserves the full three-year panel and this case's annual/four-quarter comparisons. Without an owner-installed series it remains `unsupported` with `no_matched_series`. |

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

## Match captured CER receipts

Use `FuelCerInput::from_captured` with a `FuelCerSpec`, actual `CapturedBytes`
CSV captures, and captured supporting documents. The specification declares the
exact CER company, pipeline, point, direction, trade type and optional
commodity/product; the pinned CSV schema; reporting heat convention; and
unresolved annual and quarterly filing selectors. Each capture retains explicit
issuer revision and publication interpretations with their source pins. Attach
the result to its existing `FuelCaseKey` using
`CrossScheduleInput::with_cer_inputs`.

This extension serializes as `fpline.cross-schedule-input/2` and works in the
same deployment `/3` bundle. Declarations without CER retain their exact `/1`
encoding and fingerprint. Neither format accepts daily observations, already
computed coverage ratios or selected filing operands. The service recovers the
governed source bytes, verifies their SHA and committed capture evidence, parses
the CSV with the existing CER reader, and resolves every filing selector from the
same retained filing scope as the other fuel comparisons.

The required panel is the latest three complete reporting-calendar years at the
served cut: three annual windows and twelve quarters. An incomplete future year
refuses with 208; a stale panel cannot substitute for the latest required years.
Missing annual or quarterly selectors remain explicit refused windows. Missing,
blank, withdrawn and duplicate daily observations retain their source
dispositions. A newer revision's missing day is never filled from an older
capture. A missing required window, including one outside the screen's selected
year, yields 270 with the authorized full panel; the denominator never shrinks.

`cer_comparison.coverage` contains all fifteen windows, their expected periods,
exact numerator and receipts quantities, ratios and lower ratios, missing and
duplicate dates, conversion registry ID and heat margin.
`cer_comparison.source_slots` retains the annual and quarterly receipt selectors;
`cer_comparison.windows` contains this case's five comparison-C results.
Acquisition evidence names actual CELL-SRC references, source keys, hashes,
retrieval times and row locators. Owner interpretation witnesses remain separate
from those committed records.

The shared engine distinguishes partial border coverage (`ratio <= 1`) from an
issuer discrepancy. An excess within an independently supported adverse heat
bound remains `within_heat_bound`. A larger excess is an issuer discrepancy.
Without an independent bound, excess daily-heat values remain `undecidable`;
an excess using a posted fixed factor remains explicitly
`explained_unbounded_fixed_heat` and does not establish a complete comparison.
A `FuelCerHeatBound` must name the exact captured series SHA, revision, reporting
period, independent evidence source and locator. A new series revision cannot
inherit a prior bound silently.

The numerical `coverage_rule_state` is distinct from the comparison result and
from system designation. A low border share may be a valid partial-coverage
comparison while failing the coverage rule. Even a numerical `qualified` result
keeps `assured: false` and `system_slot_promoted: false`; this route writes no
system-slot or gate record. Captured publication, revision, heat and entity
interpretations remain owner-declared.

Current CER source rights must allow both `typed_value` and `free_text`, and the
reader's source use must name `cer.gas.series`. All CER, base-declaration and
filing-scope permissions are checked before any source CAS object is opened.
Revocation hides source-derived diagnostics and archived packets as well as
new calculations.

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
