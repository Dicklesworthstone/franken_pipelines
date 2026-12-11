# Source-backed movement ceilings

The M0 ceiling commands resolve a captured movement declaration against retained
tariff and notice histories. They recover rates from exact eTariff records,
reconstruct the selected annual notice from retained notice text and BLS releases,
and invoke the shared movement ceiling engine.

```sh
fpline tariff ceiling run --movement movement-epping-2025 --index-year 2025 \
  --as-of anc_RETAINED

fpline ratebase screen run --recipe ceiling --movement movement-epping-2025 \
  --index-year 2025 --as-of anc_RETAINED
```

Movement and anchor names in these examples are selectors for records installed
by the service owner. The commands do not provision official source captures.
Caller-supplied rates, multipliers, basis classifications, legal statuses and
source verification flags are rejected.

## What the result means

The result preserves the movement's carrier, route, service or tariff item,
customer scope, effective interval, and explicit known-basis interpretation.
It lists the **prior ceiling**, **prior filed rate**, **proposed rate**, applicable
ceiling, reset base and any evidenced grandfathered floor separately.

For an indexed continuation, the production adapter uses only the published
six-decimal factor that matches the independent reconstruction. A factor changed
in its sixth decimal is rejected even if both factors happen to round to the
same movement ceiling. The actual legal selection determines the notice version;
the filed new ceiling never selects or fits that factor.

The exact ceiling kernel rounds to $0.0001 per barrel. An exact half retains both
candidates and `rounding_tie`; it does not choose a rounding convention to match
a filed result. Initial rates, resets from a non-index basis, alternate bases,
required decreases, late decrease filings and grandfathered floors use the
existing `fpline-tariff::movement` rules.

`tariff ceiling run` requires the mathematical ceiling/decrease rules by default.
A ceiling breach produces 706 and a missing or late required decrease produces
707, with authorized diagnostics preserved. `--require-rules=false` returns the
internal diagnostic. The ceiling screen returns that diagnostic by default;
`--require-rules` makes the screen enforce the same checks.

These outputs remain internal and `screen-only`. They do not establish authority
to charge a rate, resolve a docket, qualify a known-answer gate, classify tariff
prose, promote a slot, or assess PCT. The response states those limits explicitly.
The separately source-backed PCT recipe remains available for its own declared
movement and filing inputs.

## Installing actual source inputs

Use `CeilingInput::from_captured` with an owner-captured interpretation. Its
`CeilingSpec` contains source selectors and one explicit seed:

| Seed | Required evidence |
| --- | --- |
| `Indexed` | Previous and current basis clauses, prior `IndexCeiling`, prior filed rate, and the applicable notice declaration. |
| `ResetFromNonIndex` | Previous non-index basis, current basis, and the actual previous filed rate used as the reset base. |
| `InitialRate` | Current basis and the actual initial rate. |

Optional proposed-rate and grandfathered-floor selectors have distinct legal
roles. A rate record cannot supply the prior ceiling just because its amount and
movement match. The adapter verifies each selected fact against the raw capture,
XML record identity and version, decoded text coordinates, complete numeric token,
declared cents/dollars interpretation, and registered barrel basis.

Basis selectors identify exact clauses, immutable legal fact IDs, instrument
versions, and original tags. Their explicit owner interpretation uses the shared
five-tag basis contract. Unknown or missing operative basis evidence remains a
272 refusal. This is the M0 known-basis path; no prose classifier runs.

`NoticeInput::from_captured` retains the notice interpretation and its complete
capture roster. Each immutable notice version declares exact UTF-8 spans for the
admitted clause, docket, series, signed adjustment, precision evidence, annual
figures where applicable, and published factor. It also selects the two actual
BLS monthly releases. The adapter:

1. Resolves the operative FERC notice from the retained legal history.
2. Verifies each text source against that selected fact's provenance and exact
   captured material; the published factor must be inside its admitted clause.
3. Decodes twelve distinct ordinary months per year from the pinned BLS response,
   preserving release vintage, raw token, source coordinate and preliminary status.
4. Applies the declared source-supported annual precision and signed adjustment,
   computes the six-decimal result, and compares it with the published factor.
5. Binds that match to the actual selected status witness before supplying it to
   the movement calculation.

The supported notice profile reads exact UTF-8 source bytes. It does not perform
PDF extraction, OCR, HTML entity decoding or source-text normalization. Missing
publication/availability support, missing months, unsupported source text,
substituted clauses and mismatched factors remain unavailable or refused.

Install complete declarations with `FilingReadConfig::with_ceiling_inputs`, or
encode them with `encode_ceiling_input` in the `ceiling_inputs` array of
`fpline.filing-deployment/8`. Earlier deployment schemas retain their existing
behavior. The full declaration participates in the durable configuration
authorization digest, including its nested notice captures and interpretation.
One reader scope has at most one declaration per movement ID and index year.

## Cuts and disclosure

Every calculation retains the independent `CELL-FIL` interpretation cut,
`CELL-REG` legal selection cut, and `CELL-SRC` capture cut at the same retained
anchor and decision time. Sequence numbers are compared only within their native
contexts. Actual acquisition, completion and material-check references must be
available at that cut; retrieval time does not substitute for publication time.
The original interpretation boundary is also checked when serving a later cut.

The entire eligible legal scope and declared capture metadata are checked under
current permissions before source CAS is opened. The ceiling source field is
`ceiling.etariff.source`; notice text additionally uses `notice.source.text`.
Legal and interpretation text require the corresponding typed and free-text
uses. Monthly BLS observations retain their typed-value use. A historical cut
does not restore a revoked grant or select an older disclosure clock.

Exact clause and notice excerpts appear only in the standard `untrusted` array.
Typed provenance records retain their hashes, immutable fact IDs, source records,
byte spans, native ledger references and calculation fingerprints.

## Recording and replay

```sh
fpline ratebase screen register --recipe ceiling --movement movement-epping-2025 \
  --company-id C000412 --year 2025 --index-year 2025 --as-of anc_RETAINED \
  --key fpline1:sho.local.1:rsc:C000412:ceiling:FY2025:g0
```

Registration requires the shared authenticated write authority and a current
`CELL-SCR` write witness. The registration year must agree with the index year,
and any supplied CID must match the declared movement. A complete-body artifact
grant is required in addition to the computation's source permissions.

The original canonical declaration is retained privately in the same committed
batch as the screen. Restart, idempotency replay, explanation and anchor-diff
visibility recover that declaration and recompute the original cut under current
rights before reading the archive. They do not silently substitute a newly
installed interpretation. If an allowed older cut was served, registration
records that actual input cut independently of its current write witness.

Ceiling screens remain outside packet preparation and packet replay eligibility.
The source integration tests use genuine governed captures and legal admissions
of explicitly synthetic documents. They do not replace the separate official
14-version notice cohort, SFPP/Item 310/Epping oracle captures, or qualifying
known-answer receipts required by BD-078/079/089.
