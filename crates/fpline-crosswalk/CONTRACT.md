# fpline-crosswalk contract (BD-072, partial implementation)

## Purpose

Provide the deterministic comparison and scoring kernel for Survey's M0 identity
crosswalk. A score explains an admitted comparison; it does not establish issuer
identity, calibration, source authenticity or permission to join records.

## Inputs and outputs

`matching::FsModel` requires an explicit feature roster, strictly interior finite
agreement probabilities and match prior, a source pin, a registry pin and the
exact canonical parameter pin. `score` requires a nonzero candidate identity and
exactly that roster of agreement, disagreement or explicitly unavailable fields.
It returns each field's contribution, the likelihood weight, separate prior log
odds, posterior probabilities and source/model/candidate/function identities.
An unavailable field contributes no term. Jaccard overlap uses exact Rational
counts; an empty union has no comparison rather than perfect agreement.

`fit_em` takes an explicitly initialized model, unique pinned observations and a
bounded stopping policy. The receipt retains initialization, cohort, policy,
per-iteration likelihood and parameter changes, fitted parameters and either
`Converged` or `IterationLimit`. Unidentified or degenerate features refuse;
there is no default prior, random initialization, silent clamp or convergence
claim on an iteration limit. Unavailable comparisons contribute to neither
feature denominator. Independently computed complementary responsibilities keep
representable nonmatch tails when the displayed match probability rounds to one.

`normalization::NamePolicy` requires an admitted corporate suffix list and source
pin. Names undergo Unicode 15.0.0 canonical decomposition, full case folding,
mark removal and punctuation tokenization. Only complete trailing suffix tokens
are removed, longest first. The last nonempty token is preserved. There is no
implicit suffix dictionary, compatibility transliteration or fuzzy identity
claim. Controls, private-use and unassigned scalars refuse under this profile.
Original legal names remain with their sources, outside this comparison key.

## Invariants and determinism

All reductions follow canonical feature or candidate order. Logarithms and
exponentials use the sole `fpline_core::det` boundary. Models, scores and fitting
receipts bind the matching implementation. Name-policy identity binds both the
normalizer and its frozen Unicode tables. Runtime behavior uses neither host
Unicode tables, locale, filesystem, network, wall clock nor randomness.

The numerical output class is BitwisePortable under the core arithmetic
contract. Cross-platform execution remains pending. This is not an interval
error bound or statistical audit. Source admission and disclosure belong to the
owning evidence/history boundary; the pure kernels assume access to their inputs.

## Bounds and errors

EM accepts at most 65,536 observations and 1,000 iterations. The complete roster
has at most the five named features. Names and suffixes are bounded at 4,096
input bytes, and a policy holds at most 64 distinct canonical suffixes.
`MatchError` and `NormalizationError` report schema, domain, pin, convergence
input and representation failures. They are library errors, not invented
FPLINE refusal-registry entries.

## Oracles and remaining qualification

The synthetic Rust regressions cover the bead's exact one-fifth posterior,
exact two-thirds Jaccard overlap, missing terms, permutation, contribution sums,
source pins, EM degeneracy and tiny complementary responsibilities. The separate
Fraction and 90-digit Decimal reference script verifies frozen arithmetic
expectations without importing the candidate implementation. Name regressions
cover decomposed accents, Greek combining iota, Hangul, full case folding,
suffix boundaries and explicit Unicode/policy bounds. The table generator is
reproducible Unicode data generation, not a source-identity oracle.

This increment does not supply source acquisition, the complete official filer
population, issuer-evidence history, candidate blocking, durable CELL-FIL rows,
the product `xwalk get`/`explain` CLI, or the independent labelled BD-073 audit.
No score constitutes GATE-NET-XWALK-01 or GATE-DATA-02 acceptance. Native Rust
regressions need the genuine remote runner or central CI; no bead is closed.
