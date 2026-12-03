# `BUDGET-AMEND-001`: LOC Budget Amendment for `fpline-envelope`

- **Record ID:** `BUDGET-AMEND-001`
- **Status:** `approved`
- **Date:** `2026-11-30`
- **Crate:** `fpline-envelope`
- **Layer (§42.2):** `S0`
- **Subsystem (§42.3):** `Faceplate`
- **Current kLOC:** `3.0`
- **Proposed kLOC:** `3.6`
- **Raise-or-Split:** `raise`
- **Consuming beads affected:** `BD-012, BD-014`
- **Profiles affected:** `m0, m0-kill-fsql`

## Reason (§0.7 rule 3)

Canonical FMT-ENV-1 wire framing and schema-error diagnostics require additional exhaustive serialization tests and schema encoders within `fpline-envelope`.

## Raise-or-Split Decision

Raise target within the existing single-responsibility envelope crate; splitting would duplicate S0 serde isolation.

## Consuming Beads Affected

- `BD-012`: consumes canonical envelope framing.
- `BD-014`: consumes refusal wire encoding.
