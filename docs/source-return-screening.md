# Source-derived return screening

The service route `ratebase.screen` can run `ror_interval` over an explicit
owner-admitted population of retained Form 2 filing cells. It calls the shared
typed return engine and reports total-capital return, its construction interval,
and population-based rank evidence.

## Owner integration

The owner can retain a complete population declaration through
`fpline_service::ror_store`, then install its actual admission reference with
`FilingReadConfig::with_return_mappings(Vec<ReturnPopulationSelector>)`. A selector
contains the reader's original-decider scope, reporting year, exact CELL-FIL
`ContextRef` and additional sender taint. One complete cohort is selected per
scope and year; a selector cannot omit members or supply monetary values.

The admission path uses actual governed captures:

1. Build the validated `ReturnPopulationInput` from the owner's explicit
   `ReturnPopulationMapping`, original retained filing cut, source-bound member
   cells, construction cards and independent concept-review receipts.
2. Serialize it with `ror_store::encode_return_population` and capture those exact
   bytes through the governed source path. The canonical, checksummed archive
   preserves the complete declaration, including its original cut and admissions.
3. Supply that `CapturedBytes` value as `ReturnPopulationWrite.source`, together
   with captured evidence for every filing-source pin, construction-card source
   and independent concept-check source. A digest string alone cannot satisfy
   this handoff, including for a currently missing filing operand.
4. Call `ServiceNode::admit_return_population` as the authenticated harvester
   owner. The write's anchor must include the captured declaration and its
   dependencies; it may be later than the declaration's original filing cut.
   The service verifies actual retained seed selections, preserves the archive
   and appends a durable CELL-FIL admission. Repeating an identical key returns
   the original receipt; changed admitted inputs conflict.
5. Copy `ReturnPopulationCommit.receipt.committed` into the owner selector.
   After reopening, install the current policy and that same selector. The loader
   reconstructs the population from retained authority and captured bytes.

The served cut must contain the population admission and every causal dependency
with supported availability. The original filing cut cannot serve a population
admitted later. Effective mapping and card admissions use the actual durable
commit; their original declarations remain available as separate provenance.
Changing the served cut changes neither formulas nor source pins. A later issuer
revision outside those pins requires a newly admitted declaration; it cannot be
silently substituted into the old cohort.

`with_return_populations(Vec<ReturnPopulationInput>)` remains available for an
embedding owner that supplies an explicit, cut-specific handoff. It cannot
overlap a durable selector for the same scope and year. The standalone
`fpline.filing-deployment/2` file accepts the same durable selectors in its
required `return_mappings` array. A missing owner population returns
`FilingIncomplete` (270).

Retention proves which source bytes were used. It does not establish an official
Form 2 line map, verify a reviewer's independence, or qualify a concept or oracle
gate. The source owner must supply those interpretations and evidence.

## Standalone daemon

Put the actual admission reference in the owner's version-2 deployment bundle:

```json
"return_mappings": [
  {
    "reader": "<configured authenticated reader>",
    "calendar_year": 2025,
    "mapping": {
      "context": "CELL-FIL",
      "seq": 1,
      "digest": "<actual ReturnPopulationCommit.receipt.committed.digest>"
    },
    "sender_taint": []
  }
]
```

This fragment describes the shape; the illustrative sequence must be replaced
with the actual receipt sequence. Keep the complete current policy, readers,
source uses, registry and `page700_mappings` fields in the same bundle. See the
[deployment schema](filing-deployment-config.md) for their full contracts.

Start the daemon with `--filing-config "$OWNER_CONFIG"`. It loads the selectors
before issuing credentials, and later reads recover the already admitted
declaration from the same deployment data directory. Restarting needs the
current configuration and retained source authority, with no in-memory population
handoff. The daemon's existing `operator-local` credential must be bound to that
outer reader identity; its nested scope identifies the original filing decider.

Version-1 bundles keep their existing behavior and fingerprints. Migrating to
version 2 or changing an annual population selector changes the authorization
fingerprint and requires a higher `policy.epoch`. The persisted fence rejects
same-epoch replacement and rollback before credentials are issued. Updating the
selector changes future direct reads; it does not replace a recorded screen's
original population admission.

## Compute a retained population

After the owner has installed that exact population and reader scope:

```sh
fpline ratebase screen run \
  --recipe ror_interval \
  --company-id "$CID" --year "$REPORTING_YEAR" \
  --as-of "$INPUT_ANCHOR" --vintage latest-at-cut \
  --allow-older-cut --rank
```

Use the actual retained input anchor. The explicit vintage prevents a caller
from silently mixing revised and originally reported cells. The company's year
is required and ranges from 1900 through 9998. The optional metric must be
`return_on_rate_base`.

The compute operation writes no domain result. RPC arguments cannot supply
money amounts, a comparison median, replacement fact IDs, construction cards,
source grants or a new population. A current-rights denial hides domain
diagnostics as unavailable evidence.

## What the result establishes

The shared typed engine applies the documented construction rules:

- The C1 rate base must be strictly greater than USD 50 million.
- Required constructions and the minimum of three valid constructions determine
  eligibility. Missing terms, cells and concept evidence stay explicit.
- Signed money and return fractions use exact rational arithmetic.
- The declared population remains intact when a member is incomplete; dropping
  that member cannot make a rank appear complete.
- Medians, tie position ranges and decile ranges come from the admitted cohort.
  An interval spanning a construction median, including equality at an endpoint,
  cannot support a rank.

The result includes `eligibility`, `constructions`, an `interval` when
supported, population counts, `median_by_construction`, and either a `rank` or
structured `rank_refusal`. Requesting an unavailable rank returns refusal 271
with the authorized interval and diagnostic evidence retained.

For eligible intervals, the established `min_return_exact`,
`max_return_exact` and applicable `c1_return_exact` through
`c5_return_exact` fields remain available. Each exact fraction is encoded as a
signed numerator/positive-denominator string.

Evidence includes the exact selected filing IDs, values, extraction provenance,
cell and concept-review bindings, construction-card coefficients and effective
periods, causal references, and mapping/recipe/calculation digests. It covers the
whole cohort needed to justify the population statistics.

For durable populations, `mapping_admission` identifies the actual CELL-FIL
commit. `population_declaration_digest`, `population_declaration_cut` and
`population_declaration_cards` identify the immutable original interpretation;
`population_archive_digest` commits to its captured canonical bytes.
`mapping_digest` identifies the mapping bound to the served cut, while
`calculation_digest` also binds the actual selected operands and sender taint.
The source and admission references are included in the screen's causal evidence.

The result remains `screen-only`. The service does not independently qualify a
concept mapping, source, oracle or staff-comparability gate.

## Record a screen and assemble its packet

Recording uses the same input selectors and a separate current write witness:

```sh
fpline ratebase screen register \
  --recipe ror_interval \
  --company-id "$CID" --year "$REPORTING_YEAR" \
  --as-of "$INPUT_ANCHOR" --vintage latest-at-cut --allow-older-cut \
  --expect-anchor "$WRITE_ANCHOR" --key "$SCREEN_KEY"
```

The `rsc` key must name the authenticated world, selected CID, return recipe and
fiscal year under the existing key grammar. The write witness checks the current
CELL-SCR head; it does not replace the retained input cut.

Permission to read typed calculation fields is insufficient to archive the
whole screen or packet. The owner's current rights must authorize the exact
complete body as `Artifact`, including the relevant byte-object digest for every
transitive source. The service checks that permission before CAS publication.

Use the returned `screen_id` with the existing `packet prepare` route and a
matching `packet` key. The packet contains the actual source-backed population
facts of that registered screen. An issuer amendment does not change the old
screen's evidence or an old-cut packet assembled after restart.

Replays preserve the original outcome without another append, but first recheck
the original source calculation and whole-body archive permissions under current
policy. Revocation can make a previously recorded screen or packet unavailable.
An archived screen resolves its original durable population admission even when
the current configuration selects a newer population. It reapplies the original
sender taint and current disclosure rights before opening protected source bytes.
Changed payloads or explicit cuts under a used key retain conflict 560; an
outdated write witness retains refusal 561 before an artifact is published.
