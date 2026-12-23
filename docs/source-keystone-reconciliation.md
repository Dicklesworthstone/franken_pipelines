# Captured Keystone reconciliation

The `keystone` Ratebase screen compares monthly CER Haskett export observations
with source-extracted Form 6 Page 700 line 11. It always retains the complete
2020–2025 panel: six annual comparisons, twelve calendar months per year and two
product rows per month. The selected `year` identifies the screen and packet
subject; it does not reduce that panel or its required denominators.

```sh
fpline ratebase screen run --recipe keystone --cid C001060 --year 2025 \
  --vintage latest-at-cut --as-of anc_RETAINED
```

The RPC accepts `recipe`, `company_id`, `year`, `vintage`, `as_of`,
`allow_older_cut` and `purpose=reported-arithmetic`, plus the normal screen
recording fields. Caller-supplied `cer_flows`, `filed_barrels`, publication
timestamps, receipt hashes or source grants are rejected. The service selects
the amounts from retained capture and filing authority.

## Installing an owner declaration

`KeystoneInput::from_captured` takes a complete `KeystoneSpec`, the owner's
sender label, the actual captured mapping, one or more `KeystoneCapture`
revisions and retained supporting captures. The spec contains no extracted
flow or filed amount. It binds:

- The original CELL-FIL decision scope, cut, vintage policy and owner admission.
- The captured mapping and exact CER header/date schema.
- The complete filed barrel basis, including its source citation, and the
  reporting calendar offset.
- Exact published heavy/light series keys for each year, including company,
  pipeline, Haskett point, direction, trade type and optional commodity/service
  dimensions. The keys must use the spelling CER publishes, unchanged in the
  2024-05, 2025-12 and 2026-12 vintages: direction `south`, trade type `export`,
  products `domestic heavy` and `domestic light`. Only those two products enter
  this comparison. The monthly `total` row and other source dimensions are never
  merged.
- Each annual source-only filing selector and its declared coordinate. An
  absent selector stays an explicit missing year. Supplied selected facts or
  quantities are refused.

The filing coordinates are `f6_annual_cost_serv`, respondent 286, printed row
110, current-year column for 2020, and the exact admitted taxonomy's
`NumberOfBarrelsReceivedAndDeliveredOutInterstate` concept for 2021–2025. The
actual selected fact must belong to CID C001060, Form 6, the correct annual
period and that complete barrel basis.

Use `FilingDeploymentConfig::quantity_registry()` to construct the declaration
from the same complete basis rows used by the standalone daemon. A matching
basis identifier alone is insufficient when its definition or source differs.

`encode_keystone_input` emits canonical `fpline.keystone-input/1` JSON with a
payload checksum. `decode_keystone_input` requires exact canonical bytes,
bounded arrays and text, all required fields, unique years and capture
coordinates, and source-only selectors. It restores original private capture
handles and material-permission audits. Neither decoding nor a checksum grants
source rights or qualifies the owner's interpretation.

Standalone startup accepts these complete declaration objects in the required
`keystone_inputs` array of `fpline.filing-deployment/4`. Version 4 also requires
the existing `/3` fields. The full declarations participate in the durable
authorization digest: changing a declaration requires the appropriate policy
epoch advance. Versions `/1` through `/3` retain their prior digest spelling
and behavior. See [filing-deployment-config.md](filing-deployment-config.md).

For decisions that require fresh throughput, call
`KeystoneInput::with_decision_catalog` with the SourceCard registry text
before encoding the declaration. The daemon verifies its epoch and digest
against the CELL-SRC policy in force at the requested anchor. The clock starts
at the issuer publication of the last change to the complete set of 144
required throughput values. A later receipt, reordered rows, changes to other
months, and equivalent decimal spellings preserve that clock. Overdue complete
panels return refusal 241. Missing product-months retain their annual
dispositions. The screen and its packet carry the catalog pin, cadence and
original material publication under `provenance.throughput_decision`.
Earlier declarations continue to produce their historical arithmetic evidence.

## Selecting source bytes and filing vintages

The resolver first checks current source metadata, typed-value and free-text
permission for `cer.oil.series`, and the complete filing scope. These checks
precede CAS reads, parsing, source-dependent errors and revision conflicts.
Historical cuts never restore expired or revoked disclosure grants.

At the served retained anchor, the resolver verifies the actual captured bytes,
hashes, material permissions and acquisition references. It opens only CER
captures whose acquisition, material audit and declared publication are
available at that cut. An unpublished later capture cannot change an earlier
result through malformed source bytes. Mapping and supporting evidence must
also be operationally available at the cut.

`CerOilHistory` selects one whole eligible issuer revision before filtering
exact series keys. Missing products, missing months, blank observations and
complete withdrawals are preserved. Older revisions supply publication and
withdrawal lineage; they never fill gaps in the selected revision. Conflicting
bytes for one issuer revision refuse. Every actual raw capture reference
remains a CELL-SRC reference, separate from the owner's CELL-FIL interpretation.

The same guarded filing history supplies the annual Form 6 selections. The
resolver verifies their source pins, parser identity and actual retained
admissions. A hidden filing is not reinterpreted as an absent filing. A selected
fact from another source, year, entity or basis cannot stand in for the declared
operand.

## Exact arithmetic and complete evidence

The shared `fpline-regscreen::keystone::reconcile_year` engine integrates each
reported monthly rate using the number of days in that calendar month and the
exact barrel conversion from `fpline-units`. Leap years are preserved. Quoted
or scientific decimal CSV fields are normalized exactly for the calculation;
their original source spelling, byte span and row locator remain in the result.
No floating-point conversion is used.

Every annual result retains its selected filing, matching coordinate, source
rows, integrated monthly volumes, annual CER and filed barrels, signed and
absolute relative residuals and inclusive one-percent comparison. A missing
required month, product or filing produces an explicit refused year with the
required period and denominator. An out-of-tolerance complete year remains an
issuer discrepancy alongside the other five results.

The `fpline.keystone-source/1` response includes all six `years`, fixed and
observed `denominators`, selected CER revision, original capture references,
publication and schema evidence, actual filing inputs, owner interpretation
witnesses, a declaration digest and a calculation digest. Source rows retain
their original numeric tokens and locators. The response is bounded; an
oversized complete evidence body is refused instead of silently truncated.

## Screens, packets and restart

`ratebase screen register` records a successful complete source-backed result
in CAS and CELL-SCR. A missing-input refusal cannot be recorded as a successful
screen. The result can also be a complete issuer-discrepancy screen.

`packet prepare --kind ratebase` retains the complete six-year result and its
source evidence as an internal draft. Recording either artifact requires
current artifact permission for its exact complete body, in addition to the
underlying typed/text source rights. Neither recipe nor archive metadata can
grant those permissions.

After restart, screen replay, packet replay and packet explanation recompute
the original cut from the retained declaration under current policy. The
declaration and calculation digests must match. A changed declaration or
revoked underlying source right withholds the old artifact before archive CAS
is opened. Replaying an authorized identical key does not append a second
record; a changed authorized payload remains a key conflict.

These outputs reconcile issuer reports. `assured`, `slot_promoted` and
`known_answer_qualified` remain false. `ratebase known-answer run KA-RB-03`
continues to require the independently bound producer evidence; successful
arithmetic does not supply that evidence, a SYS slot or a hydraulic claim.

## Replaying KA-RB-03

```sh
fpline ratebase known-answer run KA-RB-03 --as-of anc_RETAINED --allow-older-cut
```

Install the independently frozen annual comparison as an additional
material-authorized supporting capture in `KeystoneInput::from_captured`.
The oracle uses schema `fpline.keystone.oracle/2` and these fields.

| Field | Required value |
| --- | --- |
| `mapping_sha256` | SHA-256 of the reviewed mapping capture |
| `cer_sha256` and `cer_revision` | SHA-256 and positive revision of the expected CER source |
| `legacy_fields` | Exact DBF column names under `respondent`, `year`, `row`, and `current` |
| `relative_tolerance` | The string `1/100` |
| `years` | One row for each year from 2020 through 2025 |

Each year row carries integer `year`, the original `filing_sha256` and
`fact_id`, plus independently calculated `cer_barrels_exact` and
`filed_barrels_exact`. Express both volumes as reduced rational strings
such as `365/1`. The runner selects a unique captured oracle. Supply
`--oracle <sha256>` to select a specific installed comparison.

The service reads the retained 2020 DBF under current raw-source rights. It
verifies respondent 286, report year 2020 and printed row 110 at the selected
physical record, then checks the current-year field, original token and byte
ranges. Older `fpline.keystone.oracle/1` panels report the annual comparison
and `physical_key_verified=false`. Supply a version 2 panel to establish
the missing physical coordinate without changing the original filing.

The response includes all 144 expected product-months, each annual filing
coordinate, the exact signed residuals and per-year oracle comparisons.
Conformance requires matching source identities and volumes and six
absolute relative residuals at or below one percent. A discrepancy returns
the measured evidence to an authorized operator. A missing or inaccessible
oracle withholds the comparison. Source conformance and release qualification
remain separate decisions.
