# Crate Contract: `fpline-batch`

- **Crate:** `fpline-batch`
- **Layer (§42.2):** `K`
- **Subsystem (§42.3):** `Batch`
- **kLOC TARGET (§42.3, §0.7 rule 3, A-11):** `12.0`
- **First-ship milestone (§42.3, §42.4):** `M1` *(slices: `M1 (rules)`)*
- **Authoring bead:** `BD-161`
- **Earliest consuming bead (§42.4 timing rule):** `BD-171` (`fpl-bd-171-1nj7`)

## Purpose

Implements the pure, deterministic Layer-K M1 slice of the liquids commercial kernel (`BD-161`):
monthly nomination-and-apportionment (prorationing) rules with capped equal-share new-shipper pools
and multi-constraint atomic awards (`KA-LIQ-04`), physical-blend-first quality-bank settlement
(`KA-LIQ-02`, R5-ext1 C-07), constant-flow batch arrival and cycle sequencing (`KA-LIQ-03`),
evidenced linefill title lots with idempotent shipper-exit return obligations (`KA-LIQ-05`, R5-ext1
C-08), and pure kernel handlers for the §18.5 Batch verbs.

Readers are the synthetic company v0 liquids system (`BD-171`), the M1 metamorphic preview
(`BD-179`), downstream CER apportionment replay (`BD-200`), Keystone batch tracking (`BD-212`),
the gym auditor, and CLI/MCP/TUI verb wiring (`BD-178`).

Out of scope in this M1 slice:
- `KA-LIQ-01` / `GATE-LIQ-01` real CER prorationing replay (`BD-200`).
- Keystone L1 hydraulics, Linepack transport, transmix dispersion, and `GATE-LIQ-02` (`BD-212`).
- Quality-bank and DRA cost recovery as M4 commercial terms.
- M2 `gasday swap-audit run` verdict (`BD-188`, `FPLINE-REF-762`); this crate supplies only the
  §18.5 identity-swap equivariance self-check on `apportionment prepare`.
- Committed capacity `cr_` records (`BD-138`, `BD-139`) and CLI/MCP/TUI verb wiring (`BD-178`).

## Inputs

- Pure, explicit, Cx-free inputs only (`L-2`, `INV-SUB-16`); no wall clock, filesystem, network,
  or ambient randomness.
- Apportionment inputs: `LiquidsNomination` (`lnm_`) carrying shipper, `Month` / `NominationMonth`
  (via `fpline-time`, never a gas `Cycle`), route segments, receiving terminal, grade, submitted /
  verified volumes (`Rational`), committed/uncommitted status, `JurisdictionalBasis` (`IcaOil` or
  `CerOil`), tariff clause, creditworthiness, and spec compliance; `ShipperHistory` (`hst_`) with
  explicit base period, shipments, status (`Regular` / `New`), transfer restrictions, and accrual
  basis; `ApportionmentRule` and `SegmentConstraint` capacities.
- Quality-bank inputs: `QualityTender` carrying typed `fpline-units` quantities (`ExactQty<LiquidVolume>`,
  `ExactQty<MassKind>`, `ExactQty<DensityKind>` with cited `LiqBasis` standard state, component sulfur
  `ExactQty<MassKind>`), `QualitySchedule`, `ZeroSumCase` declaration, and `fpline-money::Price` +
  `RoundingRule`.
- Batch & cycle inputs: `SegmentFlowSpec` (length, area, constant volumetric flow on one declared
  basis), `Cycle` (`cyc_`) grade sequences and minimums, and `Batch` (`btch_`) tenders.
- Linefill inputs: pipe geometry (`ID` inches, length miles), `LinefillLot` records carrying
  evidenced `TitleOwner`, custodian, `LiqBasis`, funder, accounting policy, and tariff clause, plus
  `Tank` (`tnk_`) shell/heel inventories.
- Allowed §42.3 dependencies: `S0` foundation crates (`fpline-core`, `fpline-formats`,
  `fpline-units`, `fpline-money`, `fpline-time`) plus `fpline-claim` and `fpline-tariff`.
  `fpline-assay` is forbidden prior to M3; no `R`, `E`, `V`, `H`, `U`, or `T` edges exist.

## Outputs

- Typed, deterministic domain records carrying canonical BLAKE3 digests and `OutputClass::Exact`:
  - `ApportionmentEvent` (`apr_`), `MultiConstraintResult`, `SegmentMonthBalance`, and
    `BatchIntegrationExport` (for `BD-179`).
  - `PhysicalBlend`, `QualityBankEntry` (`qbe_`), and `QualityBankSettlement` with exact `Money`
    adjustments, signed residual, and zero-sum classification.
  - `Batch` (`btch_`), `Cycle` (`cyc_`), and `BatchPositionClaim` (linear-referenced head/tail and
    exact ETA).
  - `LinefillRecord` (`lfl_`), `OwnerColumnsSummary`, `ReturnObligation`, and `Tank` (`tnk_`).
  - Pure kernel handler responses for `apportionment prepare/show`, `cycle prepare`,
    `batch position show`, `qbank show`, and `linefill show`.
- Zero bare floating-point types (`f64`/`f32`) or casts cross any public or internal boundary
  (`INV-CORE-13`).

## Invariants

- `#![forbid(unsafe_code)]`, zero `#![feature]`, Cx-free Layer K (`L-1`, `L-2`, `L-3`).
- `INV-LIQ-01`: segment-month volume conservation on one declared basis within registered meter
  uncertainty (`FPLINE-REF-154` outside band).
- `INV-LIQ-02`: `Σ a_s <= C_m` on every constrained segment and terminal; every allocation is
  produced by the filed rule and cites its tariff clause (`FPLINE-REF-158`, `FPLINE-REF-760`).
- `INV-LIQ-03` & R5-ext1 C-07: physical blend is computed strictly from conserved extensive sums
  (volume, mass, component mass); API gravity is derived from blended density at 60°F
  (`999.016 kg/m³` water reference) and never averaged; settlement is computed second on the filed
  billing basis (`Price × Qty` via `fpline-money::Price::quote`, enforcing `FPLINE-REF-182`).
- `INV-LIQ-04`: apportionment and batching are identity-swap equivariant within similarly situated
  classes, verified by the §18.5 self-check on `apportionment prepare`.
- `INV-LIQ-05` & R5-ext1 C-08: linefill title is strictly evidenced per lot (`Σ lots == physical`,
  `FPLINE-REF-102`); custody alone never creates title; shipper linefill is never carrier revenue;
  shipper exit creates an idempotent return obligation and replacement need; no rate-base treatment
  is asserted (`OPEN-LIQ-4`).
- `INV-LIQ-06`: committed/reserve services require agreement, tariff, and matching
  `JurisdictionalBasis`; `IcaOil` never qualifies a `CerOil` (Canadian) service.
- `INV-CORE-13`: all arithmetic uses exact `Rational`, `ExactQty`, `Money`, and checked integer
  types; zero bare floats anywhere in the crate.
- D-07: filed rules and delivery tickets are `LegalFact`-backed; tracking positions are `Claim`s.

## Refusals

All refusals are typed variants of `BatchError` mapped to registered §7.6 refusal codes:
- `FPLINE-REF-102 TitleUnbalanced` (exit 3): linefill lots fail to sum to segment physical volume or
  mix bases.
- `FPLINE-REF-103 SupportMismatch` (exit 3): a gas `Cycle` coordinate is supplied on a liquids
  nomination (`NominationMonth` required).
- `FPLINE-REF-154 SegmentMonthUnbalanced` (exit 3): `|Σ tendered - Σ delivered - ΔLinefill - ΔTank|`
  exceeds the registered meter-uncertainty band (`INV-LIQ-01`).
- `FPLINE-REF-155 QualityBankNotNetting` (exit 3): non-zero quality bank residual exceeds `±$0.01`
  without a cited residual key or named bearer.
- `FPLINE-REF-158 ApportionedAboveCapacity` (exit 3): apportioned awards exceed binding capacity
  `C_m`.
- `FPLINE-REF-182 CurrencyMismatch` (exit 3): §38.2 Prices law denominator or currency mismatch
  (e.g., `kg × USD/bbl`), naming expected quantity kind and filed billing basis.
- `FPLINE-REF-760 ProrationNotFiled` (exit 3): hand-edited or uncited allocation disagrees with the
  filed prorationing rule.
- `FPLINE-REF-761 TenderRefused` (exit 3): feasible, creditworthy, in-spec tender refused when
  capacity is available (`ICA §1(4)`).
- `FPLINE-REF-763 BatchBelowMinimum` (exit 3): batch volume below cycle minimum or grade outside
  cycle sequence.
- `FPLINE-REF-764 LinefillBeyondTariff` (exit 3): demanded linefill exceeds tariff obligation.
- `FPLINE-REF-765 QualityBankMethodUnfiled` (exit 3): adjustment uses an unfiled quality-bank
  method.
- `FPLINE-REF-767 MovementNotOnFile` (exit 3): movement or tariff rate is not on file (`ICA §6`).
- `FPLINE-REF-201 InvalidInput` (exit 2): malformed parameters, non-positive denominators, or
  invalid identifiers.

## Determinism class

`Exact` (§43.1). Every computation uses exact rational (`fpline_units::Rational`), exact decimal
(`ExactQty`, `Money`), and checked integer arithmetic with deterministic `BTreeMap`/`BTreeSet`
ordering and canonical BLAKE3 digests. No floating-point instructions, wall clocks, or PRNG state
affect outputs; where synthetic harness runs carry seeds, they are non-secret explicit fixture
seeds recorded in `FMT-TESTLOG-1`.

## Evidence class of outputs

- All M1 outputs operate strictly over synthetic / hand-built inputs (`D-12 FINAL`) and carry
  explicit synthetic/modelled evidence tags; no M1 output promotes a synthetic rule family to a
  real-pipeline calibrated `FACT` before `KA-LIQ-01` (`BD-200`, M2).
- Filed tariff rules and delivery tickets are represented as `LegalFact` citations; batch head/tail
  tracking positions and ETAs carry `Claim` evidence tags.
- `OPEN-LIQ-1..4` remain explicitly unasserted (Keystone tariff parameters `[U]`, 10% walk-up
  reserve unverified, tank service jurisdiction unmodelled, no carrier linefill rate-base treatment).

## Validity domain

- Applies to M1 synthetic common-carrier liquids pipeline commercial rules under explicit
  `JurisdictionalBasis::IcaOil` or `JurisdictionalBasis::CerOil` (never borrowing US ICA rules for
  Canadian CER services).
- Batch arrival (`KA-LIQ-03`) is valid strictly for incompressible constant-flow (`Q > 0`),
  constant-cross-section (`A > 0`) segments on one declared basis; hydraulic transients and
  dispersion belong to M3 (`BD-212`).
- Quality-bank API gravity conversion uses the 60°F pure-water density `999.016 kg/m³` and requires
  explicitly cited `LiqBasis` standard states on all tendered densities and volumes.
- Quality-bank sums are exact fractions within 128 bits. Linear and density-and-sulfur schedules fit
  for a dozen tenders of 500,000 bbl each, measured to 0.01 bbl. A tiered (quadratic) schedule over
  volumes finer than a whole barrel can exceed the limit and then refuses with an overflow.
- Outside-domain inputs (zero flow, negative volume, mismatched basis, unfiled method, gas cycle on
  liquids) refuse cleanly with their typed `FPLINE-REF-*` code.

## Oracles

- `KA-LIQ-02` (quality bank): linear 5-shipper one-measure case (`Σ QB = 0 ± $0.01`); R5-sims
  `c07_qbank_basis.py` unequal-density sulfur counterexample (`1.1111% S`, `900.0 kg/m³`,
  `API 25.57`, barrel settlement residual `+$111.11`, volume-weighted diagnostic `1.00% S`,
  mass-settled `$/kg` exact zero, rejection of `27.53` API mean); density-and-sulfur vector;
  nonlinear filed method with rounding and corrected assay supersession; `182` and `155` refusals.
- `KA-LIQ-03` (batch arrival): constant-Q, constant-A exact `L * A / Q` arrival. In a cycle the head
  starts when the batch ahead has been pumped, or at its own tender if that is later.
- `KA-LIQ-04` (apportionment): dated Enbridge ND `phi = 0.10`, `kappa = 0.025` and `0.01`;
  equal-share reserve `10`, cap `8`, tenders `(2, 8)` -> awards `(2, 8)` with zero spill;
  cross-segment + receiving-terminal atomic award naming limiting resource; empty new pool;
  transfer restriction; verification-failed inflating nomination earning zero shipment history;
  `NominationMonth` September 2027 due noon Friday `2027-08-13` via `fpline-time`.
- `KA-LIQ-05` (linefill lots): R5-sims `c08_linefill_lots.py` `2,772.6 bbl/mi` and `277,262 bbl`
  on `100 mi` of `23.25 in` ID; mixed-title `40/45/15` split (`110,905 / 124,768 / 41,589 bbl`);
  carrier-custodied shipper lot staying shipper title; `102` refusal when off-physical; idempotent
  `110,905 bbl` shipper-exit return obligation; `OPEN-LIQ-4` no rate-base assertion.
- Pinned fixture: `fixtures/batch/bd161_golden.json`.
- End-to-end `FMT-TESTLOG-1` (`fpline.testlog/1`) suite: `tests/e2e/bd161_liquids_month.sh`,
  `tests/e2e/bd161_liquids_month.py`, `crates/fpline-batch/tests/e2e_bd_161_liquids.rs`, and
  `CELL-GATE` `gtr_` registration test `crates/fpline-service/tests/e2e_bd_161_gate_records.rs`.

## Known gaps

- Partial M1 slice only: `KA-LIQ-01` / `GATE-LIQ-01` real CER 12-month apportionment replay is
  deferred to `BD-200` (M2).
- Keystone L1 hydraulics, Linepack coupling, `Interface` (`ifc_`), `Transmix` (`tmx_`), dispersion
  `σ_x² ≈ 2Kt`, and `GATE-LIQ-02` are deferred to `BD-212` (M3).
- `batch apportionment prepare` and `batch cycle prepare` retain a reviewable record (below). Nothing
  releases one yet: no command notifies a shipper, posts an award or schedules a pump.
- A plan names no company, so neither prepare takes the plan's `--cid`.
- A prepared cycle gives the pumping order without times. `batch position show` tracks each batch as if
  it entered the line at its tender, so a queued batch would arrive later than that view says.
- Full M2 identity-swap audit verdict (`FPLINE-REF-762`) belongs to `BD-188`; this crate provides
  the M1 §18.5 self-check and `BD-179` integration export.
- Durable `OB-` registry clocks for exit return obligations remain lot-level state pending a
  post-M1 obligation proposal.
- `OPEN-LIQ-1..4` remain at their unasserted defaults.

### Serving the commands

Start the M1 daemon with `--liquids-plan FILE BLAKE3_HEX`. Add `--simulation-world` when the plan
names a `sim.` world. The digest covers the exact JSON bytes, and the plan's `world` must match.
[`liquids_plan_v1.json`](../../fixtures/batch/liquids_plan_v1.json) answers every catalog example:

```sh
PLAN=fixtures/batch/liquids_plan_v1.json
fplined --role daemon --simulation-world sim.wabcdef.0123abcd --data-dir node --socket s \
  --liquids-plan "$PLAN" "$(b3sum --no-names "$PLAN")"
fpline batch apportionment show --seg SEG-1 --month 2027-03 --socket s --credential-file node/operator.cred.json
```

In a simulation the operator credential also holds the scheduler role:

```sh
fpline batch apportionment prepare --seg SEG-1 --month 2027-03 \
  --key fpline1:sim.wabcdef.0123abcd:apr:SYS-LIQ-1:SEG-1:NM2027-03:g0 --socket s --credential-file node/operator.cred.json
fpline batch cycle check --seg SEG-1 --period 2027-03 --socket s --credential-file node/operator.cred.json
```

A prepared record appears in `fpline effect list --awaiting-release` and can be withdrawn. To replace a
withdrawn one, pass its key with `--supersede` and use the next generation. The four prepare and check
tools form their own MCP cluster, `batch_prepare`, because a cluster holds at most seven. A data
directory that holds records opens only with the plan they came from.

A plan holds inputs only: line geometry and flow, the proration rule with its nominations and
shipper histories, batches, cycles, assays and title lots. A cycle states its grade order, minimum
batch sizes and the window in which tenders were open. Its batches are every one tendered on that
segment in the window, so a plan cannot leave one out. Pipe volume comes from the geometry. List only
tenders the carrier accepted, because this kernel does not screen credit or quality when it awards
capacity. Quantities are exact fractions with a rounded decimal beside them. Every reply is marked
synthetic and nonbinding.
