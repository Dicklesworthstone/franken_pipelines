# Ratebase source replay

- **Authoring bead:** `BD-078` (`fpl-bd-078-6j2`)
- **Earliest consuming bead:** `BD-082` (`fpl-bd-082-oen`)

## Purpose

Replay a caller-selected Ratebase notice against supplied BLS release bytes. The
current implementation covers the source replay for BD-078's annual multiplier
comparison.

## Inputs

With the `m0-ratebase` feature enabled, `bls::reconstruct_from_captures` takes a
pinned notice and two frozen BLS response captures. The two input years and the
series come from the notice. One capture may supply both years. Each input
includes its bytes and a `SourcePin` carrying source identity and release
vintage. The adapter uses `fpline-filing` to decode BLS rows and `fpline-regscreen`
to reconstruct the multiplier.

## Outputs

`bls::monthly_set` returns a typed `MonthlySet` with the original numeric
tokens, source row locators and preliminary or unmarked status. The replay
returns `MultiplierReconstruction`. A result retains the mismatch and the
observed precision when the published and reconstructed multipliers differ.

## Invariants

The filing decoder checks each raw SHA-256, and the RegScreen kernel checks the
annual set fingerprints, the cut and the notice's stated precision before
calculating its six-decimal comparison. The notice selects the series and the
two years. An observation's source locator is taken from its decoded row.

## Refusals

`ReplayError::Source` carries a filing decoder error, such as a digest mismatch
or an unsupported monthly input. `ReplayError::Multiplier` carries a RegScreen
error, such as an annual set fingerprint mismatch or a source outside the
notice's knowledge cut. A numerical mismatch remains visible in the
reconstruction for inspection.

## Determinism class

`Exact` (§43.1). Replay is a function of the supplied bytes, source pins and
notice. The adapter retains decimal tokens for the kernel's checked exact
arithmetic and uses no randomness.

## Evidence class of outputs

The caller owns capture rights, source admissions and notice selection. A replay
result alone provides no known-answer qualification or authority to charge.
The result is a numerical reconstruction with its source pins. It does not
establish a legal selection or produce a gate record.

## Validity domain

Replay covers the BLS series named by the supplied notice and complete monthly
sets for the two calendar years preceding its index year. The supplied notice
governs the release fingerprints, historical cut and precision. The adapter
uses frozen captures and performs no network acquisition.

## Oracles

`tests/bls.rs` exercises the source-byte digest, vintage, decoded row locators,
two-year reconstruction from one capture, and the notice's fingerprint and
cut checks. These tests use synthetic BLS response bytes. BD-078 names the
independent six-decimal comparison across fourteen published versions,
including the July 2026 multiplier.

## Known gaps

The source replay is partial. The fourteen-version known-answer run and
its qualification receipt remain open under BD-078. Capture authentication,
current rights and operative notice selection remain with the caller.
