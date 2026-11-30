# Crate Contract: `<crate-name>`

> Canonical ten-section crate contract template (§0.2, rule L-5).
> Every active crate in `registries/budgets.toml` carries a filled `CONTRACT.md` with all ten `## ` headings below, once each and in exact order.
> A capability is *implemented* only when all seven §0.2 conditions hold; anything short of all seven MUST be labeled *partial*.
> This template defines obligations only; it adds no runtime verb, idempotency key, or refusal code.

- **Crate:** `<fpline-... | xtask>`
- **Layer (§42.2):** `<S0 | R | K | E | V | H | U | T | satellite>`
- **Subsystem (§42.3):** `<S2 subsystem(s)>`
- **kLOC TARGET (§42.3, §0.7 rule 3, A-11):** `<N.0>` *(TARGET at M6, counting non-test Rust; LOC measures scope creep, never completion)*
- **First-ship milestone (§42.3, §42.4):** `<M0..M6>` *(slices: `<list>`)*
- **Earliest consuming bead (§42.4 timing rule):** `<BD-nnn>`

## Purpose

State the single responsibility of this crate, the §42.3 subsystem(s) it owns, the readers it serves, and what explicitly stays out of scope (naming the owning crate or bead for out-of-scope work).

## Inputs

List every input type, file, registry, fixture, external wire format (`FMT-*`), and explicit runtime context passed into this crate:
- Domain kernels (`K`) and engines (`E`) receive explicit `now`, seeds, and `Checkpoint` values; they never carry `Cx` (L-2, INV-SUB-16).
- Specify required basis, vintage, unit, currency, or world-scope qualifiers on every numerical or legal input.
- Name every allowed dependency from the §42.3 allow-list and any explicit forbidden crate edges (L-1).

## Outputs

List every public output type and interface produced by this crate:
- Every domain output crossing a crate boundary MUST be a typed `Claim` or `LegalFact` (§8), carrying evidence class, knowledge state, calibration flag, and—where applicable—an unknown-unknowns term. No naked numbers (`f64` quantities) cross a crate boundary (INV-CORE-13).
- For robot-facing interfaces (§44), document the exact NDJSON envelope schema (`FMT-ENV-1`) and exit codes (`0` or `2..=9`; exit `1` is never designed).
- For durable formats (`FMT-*`), state the versioned codec contract (`N` and `N-1` readers, §39).

## Invariants

Enumerate the invariant IDs (`INV-*`), proof obligations (`PO-*`), no-laundering rules (`NL-*`), guards (`G-*`), and structural rules (L-1..L-7, D-02 hard-false flags, INV-SUB-33 secret/non-public hygiene) enforced by this crate:
- For every runtime protocol this crate participates in, specify the deterministic `LabRuntime` protocol coverage required: **cancellation**, **crash**, **partition**, and **replay**.
- State any `#![forbid(unsafe_code)]` and zero-`#![feature]` obligation (L-3), or cite the ADR naming the unsafe function and proof test.

## Refusals

List every registered refusal code (`FPLINE-REF-nnn`, §7.6) this crate can emit, its exact condition, and its recovery or escalation path:
- Never invent unregistered refusal codes or silent fallbacks; every refusal is a typed result, never a free-form error string.
- If a check produces CI diagnostics rather than product refusals (e.g., dev-only `xtask` checks), state that explicitly and document the diagnostic format and exit behavior.

## Determinism class

Declare exactly one primary determinism class from §43.1 (and per-output classes if a crate hosts multiple lanes):
- `Exact` — bit-for-bit identical across all supported targets and builds; compared bit for bit across BD-008's `x86_64-linux` and `aarch64-darwin` lanes.
- `BitwisePortable` — bit-for-bit identical IEEE-754 / integer output across `x86_64-linux` and `aarch64-darwin` debug and release lanes (PO-NUM-3).
- `DeterministicPerIsa` — deterministic on a fixed ISA/lane; state the registered tolerance row (`registries/tolerances.toml`, INV-COUP-05) for cross-ISA comparisons.
- `ThreadVariant` — scheduling-dependent; **never certified or scored** (INV-SUB-23).

Document seed provenance (public Philox4x32-10 streams via keyed BLAKE3 per §43.4 / ADR-RNG-01, or sealed scorer commitment per §51.9).

## Evidence class of outputs

Specify the evidence class(es) assigned to every output produced by this crate (`§7–§8`), including:
- How upstream evidence classes propagate and degrade across transforms (`TransformContract`, §7.4).
- Conditions under which outputs remain `screen-only`, `withheld`, or `unqualified` (e.g., unpassed gate status per D-11).
- Confirmation that no candidate output launders a `TARGET`, `HYP`, or `OPEN` default into a `FACT` or `LegalFact`.

## Validity domain

Define the exact physical, regulatory, temporal, numerical, and operational boundaries within which this crate's outputs are valid:
- Supported jurisdictions, filing forms, unit bases, fluid/pressure/temperature regimes, or milestone profiles (`BuildProfile`, §40.2).
- Behavior outside the validity domain (refusal code such as `FPLINE-REF-203 OutsideValidity`, or explicit withholding).
- Explicit no-claim boundaries: what this crate does **not** prove, actuate, or model (D-01, D-04).

## Oracles

List every pinned known-answer test (`KA-*`), conformance oracle, metamorphic invariant, and gate (`GATE-*`, §52) that verifies this crate:
- Gate evidence MUST record the **measured values** (never the targets) and cite a **pinned oracle that was never regenerated from the candidate** (§0.2, §51.3).
- Cite exact fixture/golden paths, their BLAKE3 digests, external regulatory/reference citations, and the `fpline.testlog/1` (`FMT-TESTLOG-1`) end-to-end script under `tests/e2e/`.

## Known gaps

Record every unimplemented slice, deferred milestone integration, open question (`OPEN-*` with its active default), variance classification under §42.4 / A-11, and known limitation honestly:
- Never conceal a partial implementation; state which of the seven §0.2 conditions remain open and which downstream bead closes each gap.
- Distinguish planned future-milestone slices from current defects.
