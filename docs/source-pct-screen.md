# Source-backed PCT screens

The M0 `ratebase.pct` and `ratebase screen --recipe pct` routes resolve their
operands from retained legal and filing authority. They accept a company, index
year, declared movement and knowledge cut. Caller-supplied rate, cost, status,
source-verification and qualification values are rejected.

```sh
fpline ratebase screen run --recipe pct --company-id C001060 --year 2026 \
  --movement pct-movement-2026 --vintage latest-at-cut --as-of anc_RETAINED
```

`pct-movement-2026` and `anc_RETAINED` stand for an installed owner declaration
and an actual retained anchor. The declaration supplies the exact origin,
destination, service or tariff item, customer scope and effective interval.
The year is the index year: its filed cost comparison uses annual Form 6
Page 700 line 9 for the preceding two calendar years.

## Durable legal authority

The authenticated harvester owner first calls `ServiceNode::admit_legal_fact`
with a `LegalWrite`. It supplies an independently constituted `LegalFact`, the
actual governed source captures, a separate captured issuer-act/status witness,
and original availability to the decider. The admitted issuer-act receipt must
equal the content digest of that witness. Every provenance source must have its
exact retained capture; the legal record must preserve all source and witness
disclosure restrictions.

These admissions live in `CELL-REG`. Receipts bind the actual commit reference,
record clock and input identity. Repeating the same key and input recovers the
original receipt without appending another admission. A different input under
the same key conflicts. Corrections and status transitions preserve immutable
predecessors and their source evidence.

`ServiceNode::read_admitted_legal` recovers a complete legal interval at a
retained anchor. The native regulatory sequence controls legal history; a
filing sequence never substitutes for it. Selection retains status facets,
refund conditions, original availability, influential predecessors and source
witnesses. Gaps and conflicting eligible records remain refusals.

Retrieval timestamps and eTariff viewer status do not establish publication,
legal effectiveness or authority. The source owner's interpretation is still
an explicit admission, not independent legal qualification.

## Owner declaration

Build a `PctInput` with `PctInput::from_captured`. Its `PctSpec` contains the
original filing decision scope, interpretation admission, index year, reporting
offset, movement, and two source-only `FilingQuarterSource` selectors. Optional
prior and proposed `PctRateSpec` entries name the actual legal instruments,
schedule, component and full liquid barrel basis.

The interpretation admission's witness must equal the captured mapping's actual
content digest. A different nonzero witness cannot stand in for that evidence.

Each selected legal version has its own `EtariffRateSelector`:

- The actual captured SHA-256 and exact eTariff company/tariff/record/option/version key.
- Byte offsets into the XML-decoded `record_plain_text`, on valid UTF-8 boundaries.
- The explicit printed denomination: USD per barrel or cents per barrel.

The resolver parses the retained export, finds exactly that record and verifies
one complete decimal token. It preserves scientific spelling and converts cents
to dollars with exact rational arithmetic. Partial numbers, changed record
keys, substituted sources, mismatched legal prices and unregistered full basis
rows refuse. Decoded text offsets and raw XML locators remain separate in the
response.

The filing adapter checks the actual retained extraction address as well as the
shared PCT engine's line 9, carrier, period, currency, parser, source-lineage and
vintage checks. A declaration cannot turn a different extracted schedule line
into line 9. Nil, withdrawn, missing and unknown-accuracy observations are not
coerced to zero.

`encode_pct_input` and `decode_pct_input` provide a strict canonical declaration
format. It retains the original captured mapping and source selectors, with a
checksum and identity. It stores no calculated operand or selected legal or
filing result. Decoding grants no access.

Install declarations through `FilingReadConfig::with_pct_inputs`, or supply their
canonical JSON objects in `pct_inputs` in `fpline.filing-deployment/5`. Version 5
also requires the existing `return_mappings`, `cross_schedule_inputs` and
`keystone_inputs` fields. The complete PCT declaration participates in the
deployment authorization digest and same-epoch restart fence. Earlier deployment
schema versions remain readable.

## Cuts and current disclosure

One retained whole anchor supplies independent `CELL-FIL` and `CELL-REG` caps.
The resulting PCT mapping binds both caps, the common anchor and decision time,
the original owner declaration, and actual selected records. A larger head in
one ledger cannot make future evidence from the other ledger eligible.

The mapping capture and complete eligible legal and filing scopes pass metadata
guards before any source or record archive is opened. Legal and mapping sources
need the `pct.etariff.rate` field in the owner-selected source use and current
grants for both `TypedValue` and `FreeText`. Filing sources retain their existing
typed extraction contract. Current source permissions are independent of
historical availability and are checked again after restart and during replay.

## Results and recording

The shared engine computes the signed percentage point gap exactly:

```text
100 × (proposed rate / prior rate − 1)
− 100 × (later filed line 9 / earlier filed line 9 − 1)
```

An exact ten percentage point tie remains undecidable. Missing inputs and zero
denominators retain explicit reasons and any independently calculable component.
`--require-complete` returns refusal 270 for an undecidable result while retaining
the authorized diagnostic evidence in the response. Threshold classification
uses exact arithmetic, without a rounded display or absolute-value conversion.

Responses include both authority sequences, original rate tokens and XML
locators, selected legal status and refund conditions, filing values and raw
tokens, issuer vintages, source digests, causal references and calculation
identities. They always report `screen-only`, `assured: false`,
`known_answer_qualified: false`, and `slot_promoted: false`. Index applicability
and docket outcomes remain `not_assessed`.

`ratebase screen register` records the authorized result in CAS and `CELL-SCR`.
It requires the separate current grant for the exact complete archive body.
The original canonical owner declaration is retained privately in the same
commit. Idempotent retries and `explain id` recover that declaration and recompute
the original cuts under current permissions; they do not substitute today's
configuration. Revoked source or archive rights suppress the result before its
archived body is opened.

The separate RateBasis/index-applicability join remains required for packet
preparation. A source-backed PCT calculation alone does not satisfy that gate or
authorize a rate change, legal finding or qualified known-answer claim.
