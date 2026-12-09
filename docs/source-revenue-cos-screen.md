# Source-backed revenue/COS screens

The M0 `ratebase screen --recipe rev_cos` route calculates the carrier's annual
Form 6 Page 700 line 10 revenue divided by line 9 filed cost of service. It also
reports how much revenue has separately evidenced rate-basis coverage, with
unknown and conflicted shares kept explicit.

```sh
fpline ratebase screen run --recipe rev_cos --company-id C001060 --year 2025 \
  --vintage latest-at-cut --as-of anc_RETAINED
```

`anc_RETAINED` stands for an actual retained anchor. The owner must install the
carrier-year declaration and current source permissions before this call. The
alias `rev-cos` selects the same recipe. RPC arguments select the carrier, year,
cut and completeness requirement; numeric operands, basis rows, source-status
claims and qualification flags are rejected.

## Captured owner declaration

Build `RevCosInput` through `RevCosInput::from_captured`. Its `RevCosSpec` binds
the original filing scope, admitted interpretation, reporting year and UTC
offset, and source-only selectors for the actual Page 700 totals. The admission
witness must equal the retained mapping capture's content digest.

Each `RevCosBasisSpec` supplies an explicit owner interpretation for an exact
carrier, origin, destination, service or tariff item, customer scope and
effective interval. Supported, unresolved and conflicted interpretations remain
distinct. Negotiated and settlement interpretations require explicit customer
scope. Original source tags are preserved, including the distinction between
an absent tag and an empty tag.

For each selected legal version, `EtariffClauseSelector` identifies the retained
source SHA-256, exact eTariff record key, clause ID and UTF-8 byte span in the
XML-decoded `record_plain_text`. The resolver verifies the actual export and
record, the decoded excerpt's SHA-256, and the selected immutable LegalFact's
clause payload. XML byte coordinates and decoded-text coordinates remain
separate. The legal selection supplies status, issuer act, source vintage,
refund conditions and the actual native admission witness.

Movement revenue comes only from its own selected filing cell at the same
carrier, scope, period, USD currency and issuer vintage as the total. A clause
citation establishes no revenue amount. Throughput, commitment percentages and
the carrier total cannot substitute for movement revenue. Independent maps
cannot reuse the same physical source SHA-256 and byte range for multiple
operands, even when they give that field different logical addresses.

Install declarations using `FilingReadConfig::with_rev_cos_inputs`, or encode
them with `encode_rev_cos_input` into the `rev_cos_inputs` array of
`fpline.filing-deployment/7`. This schema also requires all earlier fields,
including `pct_inputs` and `page520_panels`; use an empty array for an unselected
declaration family. The complete declarations participate in the deployment's
authorization digest and same-epoch restart fence. Schemas `/1` through `/6`
remain readable with their original required fields.

The canonical `fpline.rev-cos-input/1` payload contains the captured mapping and
source selectors. It stores no calculated amount, cached selection, legal
status assertion or permission grant. Its profile is explicitly
`m0-owner-declared-known-basis`. Decoding it neither classifies tariff prose nor
qualifies the owner interpretation as an independent classifier.

## Cuts, disclosure and results

One retained anchor supplies independent native `CELL-FIL` and `CELL-REG`
sequences. Both histories must be operationally available to the original
decider at that anchor. A sequence from one context never substitutes for the
other context's cap.

The complete eligible filing, legal and mapping scopes pass current metadata
disclosure checks before any record or raw source CAS object is opened.
Mapping and legal source uses require the selected `rev_cos.etariff.clause`
field and current permission for both `TypedValue` and `FreeText`. Filing
sources retain their typed extraction permission. Historical availability does
not restore a revoked current right.

`ratio_exact` is an exact rational string, such as `21/25`; it is null when the
ratio cannot be computed. Missing, nil, withdrawn and unknown-accuracy values
retain their own reasons. A zero cost denominator remains undecidable.
Coverage reports exact confirmed shares by basis kind, conflicted revenue and
unknown revenue. If coverage cannot be calculated, it carries an explicit
reason instead of a fabricated percentage. `--require-complete` returns refusal
270 unless the ratio is usable and coverage is available with zero unknown and
conflicted revenue; the authorized diagnostics remain in that refusal.

The response includes actual filing selections and raw tokens, issuer vintages,
legal selections, exact source coordinates, both context sequences, causal
references and calculation identities. Verified clause prose appears only in
`data.untrusted[]`, with its actual LegalFact source reference, text SHA-256 and
joined disclosure lane. The typed `clauses[]` metadata joins those references
to the source export, record and decoded offsets. Source text never becomes a
suggested next action.

An explained non-indexed result can account for a low carrier-level ratio;
an indexed movement still requires its own applicable movement analysis. The
output remains internal and `screen-only`, with `assured`, `slot_promoted`,
`known_answer_qualified` and `classifier_qualified` all false. Index applicability
and docket outcomes remain `not_assessed`.

## Durable registration and replay

```sh
fpline ratebase screen register --recipe rev_cos --company-id C001060 --year 2025 \
  --vintage latest-at-cut --as-of anc_RETAINED \
  --key fpline1:sho.local.1:rsc:C001060:rev_cos:FY2025:g0
```

Use the deployment's real world and canonical idempotency key. The retained
input cut and the current `CELL-SCR` write witness are separate. Registration
requires an Artifact grant for the exact complete archive body from every
transitive source. Typed-value or text permission alone does not release that
body.

The result, including its untrusted clause excerpts, is retained in CAS and
`CELL-SCR`. The original canonical owner declaration is retained privately in
the same batch. Idempotent retries, `explain id` and visible anchor differences
recover that original declaration and re-evaluate its original input cut under
current permissions. Replay works after restart without reinstalling that
historical declaration. Revoked source or archive rights suppress the result
before its archived body is opened.

Revenue/COS registration supplies diagnostic evidence. It does not satisfy the
separate classifier, independent known-answer or packet qualification gates.
