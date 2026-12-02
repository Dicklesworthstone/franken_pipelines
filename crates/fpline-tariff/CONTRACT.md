# fpline-tariff contract

## 1. Purpose

Implement the shared, pure oil-index ceiling arithmetic in BD-089, consumed by
the BD-079 movement decision path. `ceiling::next` multiplies the prior ceiling
by the published notice multiplier and rounds once to USD 0.0001 per barrel.
An exact half-way product retains both candidates and remains undecidable for
any use requiring one ceiling. The same function is available to every caller;
there is no separate gym formula.

This is a bounded M0 arithmetic slice. A source citation identifies supplied
evidence; it does not authenticate the source or establish operative authority.
The dated movement adapter is responsible for applicable basis, effective dates,
legal status, source disclosure and the separate filed-rate and PCT decisions.

## 2. Inputs

- `CeilingCents`: a nonnegative exact USD `Price`, a complete cited `BasisRow`,
  and its validated integer count of hundredths of a cent per barrel. The price
  denominator must be `liq_volume`, identify that row, and have `Unit::Barrel`
  with a `Liquid` definition. Gross, net, temperature and observed constructions
  are retained. Cubic metres and a different basis are never implicit barrels.
- `CeilingOperand`: the prior ceiling and its own `SourceIdentity`. Callers must
  establish the ceiling role; a prior filed rate is not a substitute seed.
- `NoticeMultiplier`: a nonnegative decimal at exactly six declared places and
  its source identity. The published decimal is required; a reconstruction with
  a different declared precision is rejected, even if it would round similarly.
- `CeilingRules`: the supported `oil-index-ceiling-v1` rules and
  `ceiling.nearest_hundredth_cent@1` rounding identity. Constructors reject every
  other pair. The function digest comes from the actual kernel source bytes and
  cannot be supplied by a caller.

Each source reference is nonempty, at most 4096 UTF-8 bytes, has no control
characters, and has a nonzero digest. The denominator row's source obeys these
same checks. Values and input units use the nonnegative range of `i128`; exact
decimal input scale is bounded by `Price`'s existing maximum of 38. Conversion
to hundredth-cent units must be exact and representable.

## 3. Outputs

`CeilingOutcome` retains the original ceiling Price and its full basis, both
source identities, the published multiplier, rules version, rounding identity,
function digest, lower and upper nearest-rounding results, exact rounding
witnesses, and a canonical receipt fingerprint.

The rounding witnesses preserve the discarded exact fraction using the shared
wide arithmetic representation. An unrounded product is never narrowed to an
`i128` Price before rounding. For a non-tie, the two results are identical and
`single_value` returns that ceiling. For an exact half, the candidates are the
two adjacent hundredth-cent units and `single_value` returns `RoundingTie`.

`canonical_bytes` is a versioned arithmetic receipt, not a new registered
persistent `oic_` record, `LegalFact`, Claim, qualification receipt or export.
The kernel's getters are usable by callers already holding these supplied
inputs. A wrapper that adds named or restricted evidence must preserve and
reapply its own aggregate disclosure guard.

## 4. Invariants

1. USD/barrel ceiling units are USD 0.0001. They are never confused with
   `Money`'s USD 0.01 minor units.
2. Every operand is exact. There are no floating-point inputs, intermediate
   products, epsilon comparisons, implicit FX, guessed units or omitted sources.
3. The published multiplier has exactly six declared decimal places. This
   constructor cannot select or authenticate the applicable notice.
4. Rounding is nearest at scale four, once per index year. Exact halves are
   retained as two candidates. No convenience method silently picks one.
5. Chained years use the preceding rounded result with its receipt as an input;
   a combined multiplier with only final rounding is a different computation.
6. Numerical comparisons require the complete same denominator row. Sharing a
   name does not collapse different physical bases or source identities.
7. Receipt identity includes every supplied source, declared Price scale, full
   basis definition and source, rules and function identity, output, and exact
   rounding witness. A source substitution cannot leave the identity unchanged.
8. `ceiling::next` is the single ceiling formula. It makes no statement that a
   filed rate is effective, a legal action is permitted, or an oracle has passed.

## 5. Refusals

| Condition | Result |
|---|---|
| Currency other than USD | 182 `CurrencyMismatch` |
| Non-barrel or incompatible exact denominator/basis | 180 `BasisMismatch` |
| Negative value, unsupported rule, non-six-decimal notice, invalid source | Typed invalid-input error |
| Prior Price not exact at USD 0.0001 | Checked `PrecisionLoss`; no automatic rounding |
| Unrepresentable final amount | Checked `Overflow` |
| Single-value request for an exact half | Typed `RoundingTie`, with both candidates retained |

The kernel assigns no fabricated legal refusal number to a rounding tie.
Movement-level 706, 707, 221, 222 and 272 belong to the dated source/authority
assessment; an arithmetic result alone cannot supply those decisions.

## 6. Determinism class

The arithmetic and canonical receipts are exact and deterministic over identical
inputs and implementation bytes. Fixed-width little-endian integer fields,
length-delimited UTF-8, fixed enum tags and raw digests define the receipt. No
`Debug` formatting, map iteration order, process clock, network, filesystem I/O
or runtime context enters the computation. `include_bytes!` binds the kernel
module at build time.

Equivalent decimal representations produce identical numerical ceilings and
rounding fractions, while retaining distinct receipt identities when the source
Price representations differ. The module-source digest is an implementation
identity, not an attestation of executable bytes or of the shared arithmetic
dependency. Build and gate owners must also bind the applicable dependency
revision and independent replay evidence.

## 7. Evidence class of outputs

The output is derived exact arithmetic over explicitly supplied inputs. Source
references are provenance, not independent proof of admission. No constructor
claims authenticated issuer evidence, a valid applicable notice chain, a legal
disposition, a production gate, or reproducibility assurance. There is no
caller-controlled assurance Boolean.

Synthetic tests and values stated in a bead remain specification tests. Their
agreement cannot qualify KA-RB-02 or establish source extraction accuracy.

## 8. Validity domain

One nonnegative USD/barrel prior ceiling, one published six-decimal nonnegative
multiplier, one explicitly supplied liquid-volume basis, and one rounding step.
Gross/net and physical conditions are carried exactly as declared; no conversion
between them occurs. A zero multiplier or zero prior value has an exact numeric
result, but this does not establish a legally applicable notice or rate.

The enclosing movement path must select the governing notice by effective date
and knowledge cut, preserve rate and ceiling roles, determine basis and reset
applicability, and retain non-final status and refund exposure. Docket outcomes,
PCT and revenue/COS have separate meanings and are not inferred here.

## 9. Oracles

`tests/ceiling.rs` contains synthetic and bead-specification regressions:

- the supplied Epping numerical example and its 72-value rounding window, with
  the prior filed-rate and wrong-notice substitutions kept distinct;
- exact halves and the last exact digit on each side of a half;
- scale-four units, equivalent decimal representations, source scales and
  strict published notice precision;
- zero, negative, currency, unit, physical-basis and source-identity boundaries;
- wide intermediates near `i128::MAX`, and genuinely unrepresentable results;
- a bounded independent integer quotient/remainder oracle, half-unit error
  bounds and monotonicity of both candidate ceilings;
- per-year rounding, order-independent replay, receipt source sensitivity and
  actual source-file function identity.

These tests do not contain the sealed independent BD-061 notice chain or all
BD-062 SFPP/Epping movement captures. They are not official-source goldens.

## 10. Known gaps

This arithmetic slice alone does not close BD-079 or BD-089. Their independent
official captures, all SFPP and Item 310 comparisons, dated authority chain,
production extraction/comparator replay, shared-path absorption comparison,
candidate-cut multiplier and movement witnesses, registered CLI, FMT-TESTLOG-1
evidence and CAS retention must be completed by their owning paths. No M0
KA-RB-02 PASS or tariff-effectiveness claim follows from these unit regressions.
