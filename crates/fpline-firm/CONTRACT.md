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

`ladder` (BD-141) measures the expiry of contracted path MDQ, the basis of each reported
rate and the negotiated and affiliate shares. It compares remaining term with a reviewed filing.

`algebra` (BD-139) holds the capacity-right operations: `issue`, `segment`, `flex`, `release`,
`rerelease`, `recall`, `permanent`, `expire`, `rofr` and a contract's own continuation. It also holds
the 284.8 release automaton and the operations between time bases.

## Inputs

The source owner supplies a governed snapshot, issuer act, filing facts, reporting scope, admitted
source restrictions, authenticated viewer and query cut. The service maps the posted schedule,
contract day and units. It verifies the approved route, exact bytes, material custody and mapping.
An optional agreement must commit to the exact contract and schedule before any terms can bind.

A ladder consumes one entire index edition and its rejected rows. A parent reference requires a
separately admitted keyless document, a retrieval receipt and the owner's byte-range and scope review.

The algebra takes a system (directed segments with design capacity, declared deliverability
envelopes, tariff parameters), filed maximum rates, resolved gas days and nomination cycles, and the
legal facts each operation needs. A missing fact is a refusal, never a default.

## Outputs

A book of immutable `LegalKind::CapacityRight` records with BLAKE3-addressed `cr_` bodies in
canonical sorted JSON. Each authorized projection includes a last service date and every supported
ROFR window. The service materializes and verifies `pev_` events. A screen returns the contributing
and unresolved rights, the cited design limit and a three-valued finding.

Each ladder subtotal cites the underlying filing rows by index into the ordered evidence array.
Remaining years use actual days from quarter start to the reported last service date divided by
365.25, floored at zero per row. A missing end date is counted separately. Unknown flags retain
their MDQ and prevent a point estimate of the affected share.

Each algebra operation returns a new state, with the right, notice or priority class it produced.

## Invariants

- One root per issuer, contract, schedule and path per edition. Preserve each detail row and quantity.
- An inclusive reported last service day becomes the next day's exclusive end. Refuse missing dates.
- A posted rate flag alone never prices the right. Page 313 shares stay at respondent-period grain.
- The delivered service, physical flow, capacity, renewal, recall and next holder require separate evidence.
- Corrections retain the issuer and history. Every contributing source must allow the material
  field (`firm.right` for private rights and dates, `cer.oil.series` for liquids), including on replay.
  Both typed-value and free-text disclosure must be authorized.
- A monthly service-labelled CER throughput observation cannot create a dated contract or a delivery envelope.
- Only transport detail rows on a single unit and contract day enter the ladder. Multiple paths
  on one right stay separate. Segment design checks use root entitlements through `Book::screen`.
- A comparison needs a complete ladder and matching entity set, system, period end, measurement
  date and MDQ weighting. Undecidable observations contribute zero to its denominator.
- `INV-CAP-01`, `INV-CAP-02`: on every segment, direction and instant, a right's entitlement less its
  children's is never negative, and each derived right has one parent. A refused operation returns no state.
- `INV-CAP-04`, `INV-CAP-09`: a new root fits the unsold design capacity of each directed segment.
  Every authorized movement lies in its cited envelope and within that envelope's shared limits. Gas
  crossing several limited segments along one contract path counts once. A right with a secondary
  route through the limit counts for all it has left. A right recorded from a filing is neither
  screened nor given an envelope.
- A recall changes entitlement from its flow instant only.
- The cap and the bidding exemption are settled before any rate is compared. Contracting never delays
  a first nomination.
- `INV-CAP-06`: a continuation clause and the regulatory right of first refusal are separate
  operations. A public flag or a long term without the agreement is `unknown`.
- A daily quantity becomes hourly only through a cited profile, on the day's actual hours.

## Refusals

`103` support, `106` oversubscribed, `108` supersession, `151` orphan, `180` typed basis or unruled
hourly profile, `186` gas-day boundary, `201` unavailable, `203` outside the envelope, `208` lookahead,
`221` vintage, `222` authority, `241` stale, `242` drift, `305` world, `340` unresolved terms or archive
route, `341` robots, `342` access control, `344` grant, `347` cease, `483` quarantine, `560` key
conflict, `614` replay, `720` release above the cap, `721` not the highest bid, `722` release without
its posting, `723` rollover inside 28 days, `724` first refusal refused, `725` first refusal
ineligible, `726` segmentation refused, `727` capacity withheld, `729` grammar, `730` service before
certificate, `742` recall below the elapsed prorated quantity.

## Determinism class

Exact. Integer date arithmetic, exact decimal rationals, ordered identifiers and canonical bodies.
No system time, network, ambient credentials or floating point.

## Evidence class of outputs

Reported values cite the original `ff_` rows. The right is filed. Only verified operative terms
support a notice window. An unpriced negotiated flag has an assumed, unknown value. Unavailable
evidence never creates a zero.

The parent comparison records the absolute difference and threshold flags. It awards no gate
receipt. GATE-CAP-01 first applies at M4.

## Validity domain

Private operator views of the keyless quarterly 284.13(c) index in a ShadowPublic world.
The CER slice is monthly, with exact series dimensions and service types, for SYS-LIQ-1.
The algebra covers Part 284 firm transportation on one pipeline system and one gas-day calendar.

## Oracles

BD-326 schema mirrors, typed filing and legal records, ledger cut checks, exact rational comparisons,
randomized input permutations, and the BD-138 socket and CAS integration test.

KA-CAP-02 uses only the historical 2025Q2 T-1 export. The original bytes can be verified locally
with `tests/e2e/bd141_nbpl.py`. The checked-in aggregate cells exercise the exact arithmetic without
redistributing customer rows. The historical 51.6% expiry estimate has no replicated oracle.

`tests/ka_cap_bd_139.rs` holds KA-CAP-01, one hand-worked case per numbered provision, and KA-CAP-03,
the 23-, 24- and 25-hour days. Random release trees check conservation and the elapsed past.

## Known gaps

Live coverage depends on the source owner's terms, receipts, publication evidence and grants.
The design mirrors cannot qualify a live host. The pilot makes no renewal calibration, hydraulic
deliverability, market valuation or public disclosure determination.

The algebra has no command yet, and nothing loads a filed right into it. Its tests write no evidence
log and register no gate receipt. Credit events and remarketing (16.3.7) are not implemented.
