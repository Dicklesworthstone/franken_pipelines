# Documentary explanations for gas cross-schedule screens

An owner can attach a retained documentary interpretation to a specific station
fuel or annual-versus-quarter discrepancy. The source-backed screen preserves
all filed values, station rows, quarter constructions and exact signed residuals.
When the evidence matches, the comparison receives an `explained` disposition
with the typed cause and source citation. Its internal draft packet retains the
same evidence.

The permitted causes are the BD-084 documentary cases:

| Rust cause | Encoded cause |
|---|---|
| `FuelExplanationCause::MidYearSystemChange` | `mid_year_system_change` |
| `FuelExplanationCause::FootnotedReclassification` | `footnoted_reclassification` |
| `FuelExplanationCause::DocumentedLineConvention` | `documented_line_convention` |

Subtotal handling keeps its existing cited-row calculation. CER explanations
keep their existing coverage-window inputs and matching rules. The separate
Page 518 diagnostic has no documentary override through this API.

## Owner workflow

1. Install the complete declared source selectors and compute the source-backed
   comparison at the intended retained cut. Use
   `ServiceNode::compute_cross_schedule_fuel` with the authenticated reader and
   current disclosure context. This returns actual filing selections and the
   shared engine's `CrossScheduleView`.
2. Identify the comparison with `FuelComparisonKey`. Its `case` contains the
   exact CID, reporting year and system. Its `comparison` is either
   `FuelComparison::StationFuel` or `FuelComparison::AnnualQuarters(line_id)`.
   Obtain `resolved.view.comparison_fingerprint(&key)` from that observed view.
3. Capture the supporting document through the governed source owner and obtain
   its current exact-byte material handoff. Review and admit the interpretation
   for this comparison, including the documentary cause, exact source hash,
   source locator, availability and inherited source restrictions. The owner is
   responsible for that review; a matching digest does not authenticate it.
4. Construct `FuelExplanation` with the comparison fingerprint and that admitted
   evidence. Use `CrossScheduleInput::with_documentary_explanations` to retain
   the new captures while preserving the declaration's existing source evidence.
   Owners that already retained every supporting capture with `with_evidence`
   can use `with_explanations` instead.
5. Encode the declaration with `encode_cross_schedule_input` and install it in
   the existing deployment bundle's `cross_schedule_inputs` array. The ordinary
   owner authorization fence applies to any declaration change. The source-backed
   `ratebase.screen`, screen registration and packet routes use the same owner
   declaration.

The construction below shows the typed handoff. `documentary_admission` and
`captured_document` must come from the reviewed owner workflow and actual governed
capture; they are not request fields.

```rust
let key = FuelComparisonKey {
    case: declared_case.clone(),
    comparison: FuelComparison::AnnualQuarters(line_id.clone()),
};
let explanation = FuelExplanation {
    cause: FuelExplanationCause::FootnotedReclassification,
    comparison_fingerprint: resolved.view.comparison_fingerprint(&key)?,
    source: captured_document.metadata().source_sha256,
    locator: reviewed_locator,
    admission: documentary_admission,
};
let input = input.with_documentary_explanations(
    BTreeMap::from([(key, explanation)]),
    &[&captured_document],
)?;
let canonical = encode_cross_schedule_input(&input)?;
```

The fingerprint binds the decision scope, source mapping, physical basis,
reporting offset, comparison key, complete station roster or quarter inputs,
actual fact identities and source/admission lineage, quarter constructions and
exact residuals. It excludes the current serving anchor and disclosure policy,
so unchanged operands remain usable at a later cut. A revised fact, a changed
roster or a different operand combination cannot reuse the explanation merely
because it produces the same residual or rounded display. A mismatched pin on a
discrepancy refuses with the existing source-mismatch refusal 247.

## Current permissions and retained evidence

The effective rights and original capture permissions for every documentary
source must cover both `TypedValue` and `FreeText`. The configured reader's
source use must include the exact field `fuel.comparison.explanation`, and the
corresponding grants must permit that field. All documentary restrictions and
source guards run before any filing, mapping or documentary CAS archive is
opened. A hidden or revoked source suppresses the entire source-dependent
response. The resolver subsequently verifies the actual retained bytes and
material handoffs at the selected anchor.

The documentary capture and the admitted interpretation must be available at
the served cut. A later capture cannot justify an earlier decision. Permission
checks remain current when a historical screen or packet is reopened. Recording
a screen or packet also requires explicit Artifact permission for its complete
body, as before.

`FuelExplanation::source_payload_is_authorized` is the pure engine's disclosure
preflight. It grants neither source custody nor archive permission. Embedded
owners should use the source-backed service resolver to obtain verified capture
and filing authority.

## Output and classification

An affected station or annual-quarter result includes an `explanation` object
with `cause`, `source_sha256`, `locator`, `comparison_fingerprint`,
`admission_witness`, and `applied`. Its raw and adjusted sums, exact residuals and
source slots remain present. The complete declaration, witness and capture
references are part of the recorded screen's evidence.

Only a supported `issuer_discrepancy` with the matching operand fingerprint can
become `explained`. Missing operands, source refusals, ambiguous or unestablished
subtotals, negative-fuel unsupported cases, and Q4 constructed as annual minus
YTD keep their existing dispositions. A retained explanation is marked
`applied: false` when that comparison is ineligible for documentary
classification. Consistent results also stay consistent. No numeric input is
replaced or adjusted by documentary evidence.

The request interface accepts the existing CID, year, anchor, vintage and
reported-arithmetic selectors. It accepts no documentary narrative, source
grant or numeric override. Physical-cause requests retain their existing 104
refusal. The typed cause vocabulary adds no meter-bias, measurement-quality,
LAUF-behavior or physical-capacity assertion.

## Encoding and replay

Declarations containing documentary explanations use canonical
`fpline.cross-schedule-input/3`. They can also contain the existing matched CER
declarations. Empty explanation maps retain the exact prior `/1` or `/2` schema,
payload and declaration identity. The enclosing filing-deployment schema does
not change: its cross-schedule field already delegates to this canonical codec.
Unknown causes or fields, empty `/3` explanation maps, duplicate targets,
invalid locators, zero pins and checksum/fingerprint mismatches refuse decoding.

Screen registration retains the original canonical declaration in CELL-SCR.
Packet and screen replay therefore recover the original explanations after
restart or replacement of the owner's current declaration, while repeating
current source and complete-body permission checks. Read-only recomputation and
idempotent replay create no new domain writes.

These documentary classifications remain internal screens. They do not qualify
the independent `FIX-XSCHED-FUEL` census, a KA-MEAS-05 stage, source authenticity,
or a physical finding. Synthetic regressions exercise the real governor,
captures, filing authority, engine, source guards and archive replay; their Rust
execution remains subject to the repository's prescribed remote verification.
