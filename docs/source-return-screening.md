# Source-derived return screening

The service route `ratebase.screen` can run `ror_interval` over an explicit
owner-admitted population of retained Form 2 filing cells. It calls the shared
typed return engine and reports total-capital return, its construction interval,
and population-based rank evidence.

## Owner integration

An embedding service owner installs a current `FilingReadConfig` with
`with_return_populations(Vec<ReturnPopulationInput>)`. Each input contains a
validated `fpline_regscreen::ror_interval::ReturnPopulationMapping` and explicit
sender taint. The mapping selects a complete original-decider scope, retained
cut, reporting year, source-bound member cells, construction cards and independent
concept-review receipts. Monetary values are selected from retained FilingFacts.

The mapping must have been admitted through the existing typed population
constructors using actual owner-resolved evidence. This adapter creates no
official Form 2 line map, source right, concept-check receipt or source admission.

The standalone `--filing-config` file currently supplies current policy, reader
bindings, physical bases and durable Page 700 selectors. It does **not** contain a
return-population loader. Until a durable return-population codec and resolver
are integrated, the ROR handoff is an embedding-owner API and must be reinstalled
after reopening the node. A stock daemon without that handoff returns
`FilingIncomplete` (270).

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
Changed payloads or explicit cuts under a used key retain conflict 560; an
outdated write witness retains refusal 561 before an artifact is published.
