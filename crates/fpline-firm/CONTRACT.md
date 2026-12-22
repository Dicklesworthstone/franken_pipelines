# Crate Contract: fpline-firm

- Crate: fpline-firm
- Layer: K
- Subsystem: Firm
- First ship: M1
- Bead: BD-138 (`fpl-bd-138-zfv`)
- **Earliest consuming bead:** `BD-139` (`fpl-bd-139-0b7`)
- Direct dependencies: `fpline-claim`, `fpline-core`, `fpline-formats`, `fpline-tariff`, `fpline-time`, `fpline-units`
- Forbidden transitive dependencies: `fpline-authz`, `fpline-runtime`, `fpline-envelope`, `frankensim`

## Purpose

Keep versioned public-index contract rights, their original evidence and dates. Provide inputs for
the BD-088 calendar and an exact directed-segment oversubscription check. Keep CER reported monthly
committed volumes in a separate liquids tranche.

## Inputs

The source owner supplies a governed snapshot, issuer act, filing facts, reporting scope, admitted
source restrictions, authenticated viewer and query cut. The service maps the posted schedule,
contract day and units. It verifies the approved route, exact bytes, material custody and mapping.
An optional agreement must commit to the exact contract and schedule before any terms can bind.

## Outputs

A book of immutable `LegalKind::CapacityRight` records with BLAKE3-addressed `cr_` bodies in
canonical sorted JSON. Each authorized projection includes a last service date and every supported
ROFR window. The service materializes and verifies `pev_` events. A screen returns the contributing
and unresolved rights, the cited design limit and a three-valued finding.

## Invariants

- One root per issuer, contract, schedule and path per edition. Preserve each detail row and quantity.
- An inclusive reported last service day becomes the next day's exclusive end. Refuse missing dates.
- A posted rate flag alone never prices the right. Page 313 shares stay at respondent-period grain.
- The delivered service, physical flow, capacity, renewal, recall and next holder require separate evidence.
- Corrections retain the issuer and history. Every contributing source must allow the material
  field (`firm.right` for private rights and dates, `cer.oil.series` for liquids), including on replay.
  Both typed-value and free-text disclosure must be authorized.
- A monthly service-labelled CER throughput observation cannot create a dated contract or a delivery envelope.

## Refusals

`103` support, `108` supersession, `151` orphan, `201` unavailable, `208` lookahead, `221` vintage,
`222` authority, `241` stale, `242` drift, `305` world, `340` unresolved terms or archive route,
`341` robots, `342` access control, `344` grant, `347` cease, `483` quarantine, `614` replay, `729` grammar.

## Determinism class

Exact. Integer date arithmetic, exact decimal rationals, ordered identifiers and canonical bodies.
No system time, network, ambient credentials or floating point.

## Evidence class of outputs

Reported values cite the original `ff_` rows. The right is filed. Only verified operative terms
support a notice window. An unpriced negotiated flag has an assumed, unknown value. Unavailable
evidence never creates a zero.

## Validity domain

Private operator views of the keyless quarterly 284.13(c) index in a ShadowPublic world.
The CER slice is monthly, with exact series dimensions and service types, for SYS-LIQ-1.

## Oracles

BD-326 schema mirrors, typed filing and legal records, ledger cut checks, exact rational comparisons,
randomized input permutations, and the BD-138 socket and CAS integration test.

## Known gaps

Live coverage depends on the source owner's terms, receipts, publication evidence and grants.
The design mirrors cannot qualify a live host. The pilot makes no renewal calibration, hydraulic
deliverability, market valuation or public disclosure determination.
