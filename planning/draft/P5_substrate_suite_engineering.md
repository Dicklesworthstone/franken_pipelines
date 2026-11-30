# PART V — SUBSTRATE, SUITE AND ENGINEERING

Part III described the pipeline company and Part IV the gym; Part V describes the machine underneath both. Each section
answers, for an implementation agent: "what does this code stand on, and why can a number it produces be trusted months
later?" Units, money and time (§38) come before storage (§39), because every durable format encodes quantities and
instants, and a format that gets a base pressure or gas day wrong cannot be repaired by storage.

Sibling facts in this Part were re-verified read-only on 2026-11-27 at these heads [FACT]: asupersync `9c64d5d89`,
frankensim `93cb0d867`, frankensqlite `9433883bb`, frankentui `50f141494`, fastmcp_rust `83e918637`, frankensearch
`b2793dd22`, franken_accounting `b91345bc5` (its pins re-read at `47a8b993e`), franken_mining `1ea859e77`,
franken_networkx `16d42659c`, franken_robotics (lock only). Under §0.7 rule 5 each becomes `stale` after 2026-12-27
until re-verified. Binding sources and their precedence are §0.8's; "B7" and "Fnn" here mean FINAL.

ID blocks used by this Part [DESIGN]: `INV-SUB-01…39`, `INV-OT-01…04`, `KA-SUB-01…18`, `SLO-SUB-01…09`,
`PO-TRENCH-1…10`, `PO-NUM-1…4`, and the §7.6 refusal blocks: `FPLINE-REF-180…189` (units, basis, time and CRS),
`380…389` (confidentiality lanes), `480…489` (OT), `500…509` (§40–§41 integration), `530…539` (§41 ladder, packs
and lifts) and `540…549` (§39 projections, degraded writers and the access audit). Keys raise Plumb's 560 and 561.
Exit codes follow §44.2.

## 38. Units, money, time and coordinates

### 38.1 Purpose and the questions it answers

Most pipeline reconciliation failures that look like physics are basis failures [HYP, tested by the staged §38.11
oracles and the M1 fuel and retention ledger]: an Mcf at 14.696 psia added to an Mcf at 14.73 psia; a saturated-basis heating value applied
to a dry volume; a 59 °F Btu converted to gigajoules with the International Table Btu; a 25-hour gas day divided by 24;
a CAD toll added to a USD toll; a NAD27 valve coordinate joined to a NAD83(2011) segment.

Each gives a believable number that is wrong by 0.02–0.5%. That is the size of the LAUF signal Prover tries to detect (a
0.2% bias, E069). So franken_pipelines makes the *basis* part of every quantity, and refuses at the boundary instead of
converting silently. An agent can answer from this section: what is this number *of* (base conditions, water and
heating-value basis, currency)? Is this conversion exact, rounded once, or a Claim that needs evidence? Which gas day,
cycle or nomination month does it belong to, and how many hours did that day have? Which datum and CRS is this
coordinate in, and how accurate was the transform that moved it?

Four std-only crates hold the types: `fpline-units`, `fpline-money`, `fpline-time` and `fpline-crs` (§42). None of them
depends on frankensim, so M0 Ratebase can use them under the D-12 dependency firewall [DESIGN].

### 38.2 `fpline-units`: kinds, bases and the arithmetic laws

**Type shape [DESIGN].** Dimensions are compile-time marker types on stable Rust. *Bases* are runtime registry ids,
because tariffs define them and their number is open-ended. A compile-time encoding of bases would need code generation
per tariff, which beat neither readability nor safety.

```rust
#![forbid(unsafe_code)]
/// value + kind (compile-time) + basis (registry id, checked on every combination)
pub struct Qty<K: Kind, R: Repr = f64> { v: R, basis: BasisId, _k: PhantomData<K> }

pub struct GasBase { p_b: PressureAbs, t_b: TempAbs, water: WaterBasis, source: TariffRef } // BASE-* row
pub enum WaterBasis   { Dry, Saturated, AsDelivered }
pub enum BtuDef       { It, F59, F60, Thermochemical }                     // BTU-* row
pub enum HvBasis      { GrossReal, GrossIdeal, NetReal, NetIdeal }
pub enum PressureRef  { Absolute, Gauge { atm: ClaimRef } }                // psig needs a barometric Claim
pub enum LiqBasis     { Gsv60F, Nsv60F, Gsv15C, Nsv15C, Observed }          // API MPMS Ch. 11.1 volumes

pub type StdGasVolume = Qty<GasVolume>;          // basis = BASE-US-1473-60F-DRY, BASE-CA-101325-15C, …
pub type Energy       = Qty<EnergyKind>;         // basis = BTU-IT | BTU-59F | SI (GJ)
pub type HeatingValue = Qty<EnergyPerStdVolume>; // basis = (BASE-*, BTU-*, HvBasis, WaterBasis)
pub type LiqVolume    = Qty<LiquidVolume>;       // basis = LiqBasis
pub type Pressure     = Qty<PressureKind>;       // basis = PressureRef
pub enum TimeBasis    { PhysicalDuration, GasDay(CalendarId), CalendarDay(CalendarId),
                        ContractDay(ClauseRef), BillingPeriod(RuleRef) }    // §16.3 owns the meanings
pub type PerDay<K>    = Qty<RatePerDay<K>>;      // basis carries a TimeBasis: a physical rate is per 86,400 s,
                                                 // a gas-day quantity per that gas day, an MDQ per its ContractDay
```

**Arithmetic laws [DESIGN].**

| Law | Rule | Refusal when untyped data violates it |
|---|---|---|
| Gas volumes add only on one base | `StdGasVolume + StdGasVolume` requires equal `BasisId` | FPLINE-REF-180 basis mismatch |
| Rebasing is a Claim, not a constant | `rebase(v, from, to, zb)` computes V₂ = V₁ · (P_b1/P_b2) · (T_b2/T_b1) · (Z_b2/Z_b1). For natural gas, the Z ratio comes from a GERG-2008 or AGA-8 DETAIL Claim admitted under §12.4, or from an explicit `ideal` declaration whose output is capped at `ModelledUncalibrated` | FPLINE-REF-180 |
| Volume to energy needs a heating value | `StdGasVolume × HeatingValue → Energy` only when the HV Claim names the same base and water basis, for that meter and period. **No Mcf→Dth constant exists** | FPLINE-REF-181 missing or mismatched HV |
| Btu definitions do not mix | `Energy(BTU-59F) + Energy(BTU-IT)` refuses; conversion uses the registered exact ratio | FPLINE-REF-180 |
| Gauge and absolute pressure | psig→psia needs an atmospheric-pressure Claim for the site or the contract's stated value | FPLINE-REF-183 |
| Temperatures are affine | `TempAbs` and `TempDelta` are distinct; °F→K applies only to absolutes | compile error |
| Fractions and percentage points | Fuel retention 1.20% is a `Fraction`; "fuel up 0.05 pp" is a `FractionDelta` | compile error |
| Daily quantities and rates | Each `PerDay<K>` names its `TimeBasis`, and two bases never add. A `PhysicalDuration` rate is per 86,400 s. A `GasDay` quantity covers that gas day's 23, 24 or 25 hours (§38.5). A `CalendarDay` statistic covers a 24-hour civil day; EIA's glossary, for example, expresses barrels per calendar day "in terms of capacity during a 24-hour period" [FACT, EIA glossary, accessed 2026-11-28]. A `ContractDay` or `BillingPeriod` determinant follows its clause. Turning a daily total into an hourly profile is not a unit conversion. It needs the cited tariff entitlement rule or a declared `uniform_profile` assumption carried in the Claim (§16.3) | FPLINE-REF-180 for mixed bases or a profile with no rule; 186 for a boundary mismatch |
| Liquids volumes | GSV and NSV never add; NSV = GSV · (1 − S&W). Observed→GSV uses CTL and CPL factors as Claims (§18) | FPLINE-REF-180 |
| Mass and moles | From volume only through a density or Z Claim with its EOS named | FPLINE-REF-181 |
| Prices | `Price{ccy, per: kind+basis} × Qty → Money` only when the denominator kind and basis match | FPLINE-REF-182 |

**Exact constants [FACT, by definition; computed here].** Stored as rationals. A conversion rounds once, under a named
rounding law, and logs the step.

| Constant | Exact value |
|---|---|
| foot (international) | 0.3048 m |
| US survey foot (legacy only) | 1200/3937 m; deprecated from 2023-01-01 (85 FR 62698, NIST/NGS, 2020-10-05; accessed 2026-11-27) |
| inch; mile; US gallon; barrel | 0.0254 m; 5,280 ft; 231 in³ = 3.785411784 L; 42 gal = 0.158987294928 m³ |
| pound (mass); standard gravity | 0.45359237 kg; 9.80665 m/s² |
| psi | lbf/in² = 8,896,443,230,521/1,290,320,000 Pa ≈ 6,894.757293 Pa (computed from the two lines above) |
| standard atmosphere | 101,325 Pa = 14.695948776 psia (computed) |
| Btu (IT) | 1,055.05585262 J (NIST SP 811 App. B.9 lists 1.055 056 E+03 J; accessed 2026-11-27) |
| therm; dekatherm | 100,000 Btu (EIA Natural Gas Monthly App. A); 1 Dth = 10 therms = 10⁶ Btu = 1 MMBtu |
| °R; °F→K | 5/9 K; T[K] = (T[°F] + 459.67) · 5/9 |

**Representations [DESIGN].** Engines compute in `f64` under the determinism classes of §43. A filed or contracted
decimal is kept as filed (mantissa, scale, kind and basis, with its source token reachable through lineage) and carries
full checked precision until its rule names a rounding stage. An engine value that crosses into the authority log, the
FA outbox or a filing reproduction converts once to `ExactQty`, an `i128` scaled decimal at its kind's target scale
(10⁻³ Dth, 10⁻³ Mcf, 10⁻² bbl, 10⁻⁹ for fractions), under its registered `ROUND-*` rule, which the receipt cites. The
conversion is never implicit, and overflow is a typed refusal. FMT-QTY-1 encodes a neutral wire value (mantissa,
scale, kind, basis id and source precision). `fpline-units` and `fpline-money` own the checked adapters to and from
`ExactQty` and `Money` respectively. The adapters validate kind, basis, currency and scale as applicable and
preserve source precision through canonical round trips. `fpline-formats` need not import either semantic type (§42.3).

### 38.3 Gas base conditions and standard volumes

- **US base.** Most US volumes are stated at **14.73 psia and 60 °F**, dry. EIA states its natural gas volumes "at a
  pressure of 14.73 pounds per square inch absolute (psia) at 60 degrees Fahrenheit on a dry basis" (EIA Natural Gas
  Monthly, Appendix A, accessed 2026-11-27) [FACT]. Federal royalty reporting uses the same base, 30 CFR 1202.558(a)(1)
  [FACT, LII, accessed 2026-11-27].
- **Base pressure per tariff.** The contract base is whatever the pipeline's General Terms and Conditions state. 14.73
  psia is common, but a tariff, a state rule or an old contract may state another value [FACT for the existence of
  per-tariff definitions, B4 row 23; the value per tariff is data]. Every base is a `BASE-*` registry row citing its
  `TRF-` sheet and section. An agent can never type one in (G-UNIT-3).
- **Canadian base.** SOR/86-131 s. 2(1) defines standard pressure as 101.325 kPa (or 14.73 psia in Imperial units) and
  standard temperature as 15 °C (or 60 °F); s. 38 applies Tm = 288.15/(T + 273.15) [FACT, Justice Laws, accessed
  2026-11-27]. CER-regulated data and tolls therefore arrive in metric units on a 101.325 kPa, 15 °C base, and each
  Canadian tariff's own definition is still a registry row.
- **Size of a basis error [FACT, computed].** 14.73/14.696 = 1.0023136, so mixing a 1-atm base with the 14.73 psia base
  fakes **0.23%** of volume. Moving the same moles from the US base (14.73 psia, 288.7056 K) to the Canadian base
  (14.695949 psia, 288.15 K) changes the ideal-gas volume by only 0.039%, because the pressure and temperature effects
  partly cancel. "The number looks about right" is no defence.
- **Real-gas base factor.** Z at base conditions is close to 1 but not equal to it, and it depends on composition.
  `rebase` therefore takes natural-gas Z_b from GERG-2008 or AGA-8 DETAIL (§12.4; D-18 as scoped by AM-46) or is labelled ideal. A Z_b computed with
  Peng–Robinson is refused for measurement QoIs (D-18; INV-SUB-02).

**GB-SUB-1 · A base-pressure mismatch manufactures LAUF [DESIGN; illustrative inputs, not measurements].**
- **Equation.** Fake LAUF = R · (P_b,true/P_b,used − 1) in energy, if receipts R are reported on one base and deliveries
  on another.
- **Substituted.** R = 2.0 Bcf/d at an assumed 1,030 Btu/scf gives 2.06 × 10⁶ Dth/d. A 14.696-vs-14.73 mismatch gives
  0.00231 × 2.06 × 10⁶ ≈ **4,770 Dth/d**, about 1.74 × 10⁶ Dth per year, or about **$5.2M/yr** at E069's $3/Dth.
- **Intuition and flip.** One wrong registry row is larger than the whole 0.2% bias signal Prover hunts for. No input
  flips this; the defence is the type system, not a model (INV-SUB-01 makes the mismatch a refusal).

### 38.4 Energy, heating value and liquids

- **Energy.** The commercial gas unit is the dekatherm (Dth = MMBtu). FERC Form 2 page 520 reports the gas account in
  Dth (B5 W8). Canadian systems use the gigajoule. 1 MMBtu (IT) = 1.05505585262 GJ exactly [FACT, computed].
- **Btu definitions differ.** NIST SP 811 App. B.9 lists the IT Btu at 1.055 056 E+03 J and the 59 °F Btu at 1.054 80
  E+03 J, a 0.024% difference [FACT, accessed 2026-11-27]. That is about 12% of a 0.2% LAUF signal. Which Btu a tariff
  uses is a `BTU-*` row with its citation. [HYP] Some US tariffs define the Btu by water at 59–60 °F; each row is
  verified against its tariff text before use (KA-SUB-09).
- **Heating value is a Claim** per meter and period (chromatograph or spot sample), with method, HvBasis and water
  basis. Composition-to-HV follows GPA 2172 with GPA 2145 constants. Prover (§14) owns the measurement and its
  posterior; §38 owns only the type. Energy = Σ_hours V_h · HV_h at the meter when hourly data exist, and V_day · HV_day
  otherwise, and the Claim records which.
- **Liquids.** A barrel is 42 US gallons. Custody volumes are gross or net standard volume at 60 °F (US) or 15 °C
  (Canada), corrected from observed volume with CTL and CPL under API MPMS Chapter 11.1. Batch (§18) owns the
  correction. Page 700 uses barrel-miles (`Qty<VolumeDistance>`, bbl·mi); a barrel-mile is never a barrel.

### 38.5 Time types (`fpline-time`)

§9 fixes the semantics: the gas day, the NAESB cycles, the liquids nomination month, the quad-temporal stamp, anchors
and as-of queries. This crate supplies the types and calendar algorithms.

| Type | Meaning | Rule |
|---|---|---|
| `GasDayCalendar` | Registry row per pipeline: IANA zone, start time, cycle deadline table, source `TRF-` | NAESB pipelines start at 9:00 a.m. Central Clock Time (S1). Non-NAESB and Canadian calendars are per-tariff rows, verified before use (OPEN-SUB-2) |
| `GasDay` | `(calendar, civil start date)` | Hour count is 23, 24 or 25. In `America/Chicago` the gas day starting 2027-03-13 has 23 h and the one starting 2027-11-06 has 25 h [FACT, computed with the IANA database] |
| `Cycle` | Timely, Evening, ID1, ID2, ID3 | Deadlines are data in the calendar row (§17 owns the automaton) |
| `NominationMonth` | Liquids nomination month with its tender deadline | Per-tariff row (§18) |
| `ProductionMonth`, `AccountingPeriod` | Measurement month; FERC or fiscal period | FA takes civil dates only, so the gas day is passed as `effective_date` (R5 §D.8) |
| `QuadTemporalStamp` | physical-valid, collection, availability and record times | Mandatory on Claims (§9). As-of queries filter on availability time |
| `TimeEvidence` | `{source: Gnss \| Ntp \| DeviceRtc \| Filing \| Manual, offset_bound, observed_at}` | A manual time has a ≥ 60 s bound by default [DESIGN] |
| `TzSnapshot` | IANA database release as a CAS object | DST rules are data. Changing the snapshot is a registry epoch change |
| `BusinessDayCalendar` | Versioned calendar per governing jurisdiction and applicable tariff or filing rule | Pin the authority, jurisdiction, effective interval, time zone, weekend and observed holiday rules and their source digests. When the applicable version is absent, return typed unavailability and withhold the derived deadline |
| `Clock` | Wall time read only through the TIME capability | K and E crates have no TIME (§39.9). Engines take times as inputs |

No `chrono` or `time` crate appears as a direct dependency or in any public API [DESIGN, mining L-5 precedent, MP
§25.4]. Civil-from-days, zone offsets from the snapshot and ISO weeks are std-only and known-answer tested over
1900–2200 against a pinned oracle table (KA-SUB-04).

### 38.6 Money, prices, currency and FX (`fpline-money`)

- **Money** is `Money{ccy: Ccy, minor: i128}` at the currency's ISO 4217 minor unit. It is a boundary type.
  franken_pipelines never holds an authoritative balance; FA does (§25, D-30).
- **Prices and rates** are `Price{ccy, mantissa: i128, scale: u8, per: KindAndBasis}`. A tariff states reservation and
  usage rates to a stated number of decimals (often 4–5 for $/Dth) [HYP, per `TRF-` row]. The scale comes from the
  sheet, so a rate is reproduced to the digit the filing shows.
- **Rounding** happens once per invoice line under a `ROUND-*` law that maps one-to-one onto FA's rounding laws (HalfUp,
  HalfEven and the others; R5 §B.5). Money split across shippers uses a conserving law (LargestRemainder): totals stay
  exact.
- **Currency follows the tariff sheet, never the country** [DESIGN]. CER-regulated tolls are usually in CAD, but a
  cross-border system may state tolls in USD, and the `TRF-` row decides. FA's unit registry has CAD and USD
  (`franken_accounting/registries/units.toml:15,60` @ `b91345bc5`) [FACT], so both reach the bridge without an upstream
  ask. MXN does not; it is an upstream ask in Appendix F.
- **FX is always a Claim:** `FxClaim{pair, rate: Rational, rate_type: DailyAverage | Spot | MonthlyAverage |
  Contractual, source: BankOfCanada | FedH10 | CTR-ref | TRF-ref, valid_date, vintage}`. Two currencies never add; a
  conversion cites its FxClaim and rounds once. FA rate documents are currency-only (`fa-cli/src/fx.rs:26`, R5 §B.5)
  [FACT], which fits FX and does not fit commodity prices (FA ask F-3).

### 38.7 Coordinates and CRS (`fpline-crs`)

| Concern | Design |
|---|---|
| Scope | An EPSG subset, not a PROJ port: NAD83(2011) geographic (EPSG:6318), NAD83(CSRS) for Canada (EPSG:4617), NAD27 for legacy alignment sheets (EPSG:4267), WGS 84 (EPSG:4326), SPCS83 zones and UTM zones on NAD83 [DESIGN; codes checked against the EPSG dataset at registry load, KA-SUB-07] |
| Datum transforms | NAD27→NAD83 through NADCON5 grids stored as CAS objects. A transform is a Claim with its stated accuracy; the shift size is measured on fixtures, not assumed |
| Feet | International foot and US survey foot are distinct units. Legacy SPCS83 data in survey feet stays survey feet; new data never uses it (85 FR 62698) |
| Vertical | NAVD88 orthometric and ellipsoidal heights are distinct types. Geoid models (for example GEOID18) are CAS objects. Elevation feeds the hydraulic gravity term (§13), so its source (as-built survey or USGS 3DEP DEM) is part of the Claim |
| Linear referencing | §11 owns routes and measures. §38 supplies `Station` (100-ft stations written `10+00`), `Milepost` and `StationEquation` (a registered discontinuity after a reroute). Projecting a coordinate onto a route is a Claim with its offset residual |
| Unregistered data | Coordinates with no stated CRS are kept as `UNREGISTERED`, viewable in their own frame, and refused in any join (FPLINE-REF-185). A CRS recovered by fit is a Claim with its residual |
| Confidentiality | Facility coordinates finer than the public NPMS viewer's scale (1:24,000, E046) carry the Restricted lane (§45.2). A precise coordinate is never a Public object by default |
| Canonical encoding | f64 degrees or metres in a declared CRS; for hashing, canonical bit patterns (no −0.0, no NaN) |

The modernized NSRS (NATRF2022, SPCS2022) is not yet a registry row; its release status is OPEN-SUB-3.

### 38.8 fs-qty, its nightly risk, and the fs-qty-free design

- **The risk [FACT].** `fs-qty` declares `#![feature(generic_const_exprs)]` (`frankensim/crates/fs-qty/src/lib.rs:20` @
  `93cb0d867`), and every D-28 leaf except fs-eproc, fs-sparse and fs-surrogate has fs-qty in its closure (§41.2). Its
  own header documents the fallback: "macro-generated products over the alias set — the public API is designed so that
  swap is not a breaking change" (`lib.rs:14-18`). Its parser is SI-only (R1 §C.1).
- **The design [DESIGN].** `fpline-units` is fs-qty-free and compiles on stable Rust from its first commit. This is the
  primary design, not a fallback, for two reasons: the D-12 firewall forbids an M0–M2 dependency on frankensim, and
  pipeline quantities need bases that fs-qty does not model. fs-qty types appear only inside the three frankensim
  adapter crates (§41.4), where `fpline-units` values become SI at the boundary (B4 D-7).
- **If `generic_const_exprs` regresses** on the suite toolchain, only the adapters are affected [DESIGN; D-28]. Each
  stays on a qualified direct constellation path, or a qualified local implementation replaces it (KILL-LEAF, §41.3).
  Thermodynamic queries inside a Newton loop never go through a subprocess; the simworker takes whole jobs only
  (§41.8). The upstream ask is UA-FSIM-03 (the documented stable fallback).

### 38.9 Invariants, guards and refusals

- **INV-SUB-01.** Every quantity carries its kind and basis; quantities combine only on equal bases, never implicitly.
- **INV-SUB-02.** No gas volume becomes energy, mass or moles without a Claim naming its HV or EOS. Measurement, energy,
  LAUF and custody QoIs refuse a Peng–Robinson Z (D-18).
- **INV-SUB-03.** Exact constants are rationals, and a filed decimal keeps its source precision. Each float-to-exact
  conversion is one logged rounding under its registered rule at the target scale.
- **INV-SUB-04.** No arithmetic crosses currencies without an FxClaim. Currency comes from the tariff sheet.
- **INV-SUB-05.** Every daily quantity or rate names its `TimeBasis` (§16.3). A gas-day quantity's hours are that day's
  hour count, and a physical rate is per 86,400 s. An hourly profile of a daily right comes only from its cited tariff
  rule or a declared uniform-profile assumption.
- **INV-SUB-06.** An unregistered unit, base, Btu definition, zone or CRS is viewable and never combinable.
- **INV-SUB-07.** No `fpline-*` crate declares `#![feature]`. fs-qty types appear only in the frankensim adapters.

**Guards.** G-UNIT-1: quantities on different bases or Btu definitions combined (180). G-UNIT-2: volume→energy without a
matching HV Claim (181). G-UNIT-3: a base, constant or factor typed by an agent or user instead of taken from a registry
row (184). G-UNIT-4: gauge pressure where absolute is required, with no atmospheric Claim (183). G-TIME-1: a daily
aggregate cut at UTC midnight or a 24-h boundary for a calendar with another rule (186). G-CRS-1: `UNREGISTERED` or
cross-datum coordinates joined without a transform Claim (185). G-FX-1: a cross-currency sum or a conversion without an
FxClaim (182).

Codes: **FPLINE-REF-180** basis mismatch; **181** missing or mismatched HV or EOS; **182** currency or price-unit
mismatch; **183** gauge/absolute ambiguity; **184** undeclared unit, base or zone on import; **185** CRS unregistered or
mismatched; **186** `GasDayBoundaryMismatch`, including any mismatch of the governing `TimeBasis` boundary (§16.3.1); **187** tolerance not registered (§43.5). All are domain-law refusals
with exit code 3 (§44.2).

### 38.10 Agent surface, gym and public-data hooks

- **Verbs.** `fpline units conversion run --from <qty> --to <basis> --json` (compute) returns the converted Claim with
  every factor and source, or a refusal with `fix`; `fpline units basis list --tariff <TRF-id>` lists a tariff's bases,
  Btu definition and gas-day calendar; `fpline time gasday show <date> --calendar <id>` gives the gas day's UTC span and
  hour count.
- **Gym hooks.** Shadow-Pipeline members carry sealed *basis faults*: a receipt meter on 14.696 psia while the tariff
  says 14.73, a chromatograph on a saturated basis, a Btu row on the wrong definition. Truth is sealed (§35); the agent
  observes declared bases and metered numbers only. Detection, and correct refusal to attribute LAUF to an
  unidentifiable cause, are scored in the compliance and forecast columns (D-21).
- **Public-data hooks.** Survey (§47) extracts base conditions, Btu definitions, gas-day rules and measurement
  correction windows from eTariff GT&C sections into `BASE-*`, `BTU-*` and calendar rows with sheet citations. Form 2
  p.520 arrives in Dth, Form 6 Page 700 in barrels and barrel-miles, CER data in metric units, and FX from the Bank of
  Canada or the Federal Reserve H.10 series as FxClaims.

### 38.11 Tests, gates, milestones and open items

| Test | Statement | Oracle |
|---|---|---|
| KA-SUB-01 | Ideal rebase 14.73→14.696 psia at 60 °F multiplies volume by 1.0023135547 ± 10⁻¹⁰ | Closed form |
| KA-SUB-03 | 1 Dth (IT) = 1.05505585262 GJ exactly; BTU-59F and BTU-IT rows refuse to add | Exact rationals |
| KA-SUB-04 | Gas days in `America/Chicago` starting 2027-03-13 and 2027-11-06 have 23 h and 25 h; civil-date algorithms match the pinned oracle table over 1900–2200 | IANA snapshot |
| KA-SUB-02, 05 | 101.325 kPa = 14.695948776 psia ± 10⁻⁹; 1 bbl = 0.158987294928 m³ exactly | Exact rationals |
| KA-SUB-06 | At M3, reproduce the SOR/86-131 s. 38 temperature multiplier in SI and Imperial before qualifying any affected Canadian temperature-corrected claim. Until it passes, those rows stay disabled [TARGET] | Pinned regulation text |
| KA-SUB-07 | EPSG codes and NADCON5 fixture transforms match the pinned EPSG/NGS oracle within stated accuracy | Lab-lane PROJ oracle only |
| KA-SUB-08 | Canonical golden round trips through FMT-QTY-1 preserve ExactQty kind, basis and source precision, and USD and CAD Money round-trips through FMT-QTY-1 and the FA amount mapping without change | Pinned wire fixtures and FA unit table |
| KA-SUB-09 | Each `BTU-*` and `BASE-*` row reproduces the quoted sentence of its tariff | Tariff text hash |
| KA-SUB-14 | `TimeBasis` law [TARGET]: a fixed 86,400-s physical rate gives different totals on the 23- and 25-hour Chicago gas days of KA-SUB-04; a `GasDay` quantity and a `PhysicalDuration` rate refuse to add; an oil calendar-month total keeps its `CalendarDay` basis; a daily MDQ refuses an hourly profile without a cited rule or declared assumption | Closed form; §16.3's tariff fixtures |

- **Oracle custody [DESIGN].** BD-041 makes the scoped, reviewed offline capture of Order No. 809, the three current
  tariff fixtures and the IANA snapshot before BD-016 runs its clock tests. Pin editions, hashes and reviewed
  expected answers independently of the candidate. BD-232 retains its own allow-list. Business-day fixtures cover
  weekends, observed holidays, calendar-edition boundaries and missing applicable calendars, including independent
  filing and no-notice deadline cases (§9.8, §17.4).
- **GATE-UNITS-01 (M0).** KA-SUB-01..05 and 08 pass at M0. The `TimeBasis` law (KA-SUB-14, registered as KA-CAP-03) enters at M1 (§52.3). KA-SUB-06 qualifies its own M3 slice. Property tests show every
  exact conversion round-trips within one unit of the declared scale. `xtask check-claims` finds no public K/E signature taking a bare `f64` for a physical or
  monetary quantity. [DESIGN] The check denies by default: it rejects every bare `f64` in a public K/E signature
  unless the parameter is on a registered exemption list with a reason, such as a dimensionless ratio (BD-007).
- **Milestones.** `fpline-units`, `fpline-money` and `fpline-time` at M0 (Ratebase needs Dth, bbl, barrel-miles, money
  and filing dates). `fpline-crs` at M3, with the alignment LRS and SYS-HYD-1 (D-14).
- **Open items.** OPEN-SUB-2 and OPEN-SUB-3, as §54.4 states them (`fpline open list --section 38`).

## 39. Trench: authority cells, objects, sync and the runtime

### 39.1 Purpose and verdict

Trench answers: "which bytes are authoritative, who may write them, and how does an agent prove that a number it read
last March is the number the system held last March?" It is the substrate for Ratebase filing facts, tariff LegalFacts,
registered forecasts, period closes, decisions, FA intents and episode commitments.

**Verdict (D-29) [DESIGN].** Trench has one authority mechanism: an append-only, hash-chained **authority log** with
exactly one writer per context; a **content-addressed store** (CAS) for large immutable objects, with root-last
publication; **rebuildable projections** (fsqlite at a git rev) that are never consulted as truth; and **durable
obligations** (OB-*) that survive crashes.

Mining's full Bedrock (leases with fencing, version-vector sync, MMR `SyncCert`, residency planner, telemetry segment
log, multi-site topology) is deferred until a second writer exists (§39.10). The reasons are B4's [FACT]: no M0–M3
deliverable has two writers for one context (H-B4-8 (i)), and commit-time conservation would refuse legitimate data,
because a tariff keeps measurement correctable for 6 months plus a 3-month rebuttal and takes prior-period adjustments
back to the production month (B4 row 23, Shoshone GT&C §11.6). The alternative "no persistent authority, replay
everything from seeds" (H-B4-10) was refuted, because filing vintages and leaderboard commitments outlive any episode.

### 39.2 Contexts and the single writer

A context is a log partition with one writer scope. Context classes keep mining's `CELL-` prefix. In this single-host
design all writers are `LedgerWriterRegion{context}` instances inside one `fplined` process, and the `cell` and `epoch`
fields of the format are reserved (epoch = 0) so that multi-node operation later means adding sync, not rewriting the
format [DESIGN].

| Class | Context | Authority content | Projections | Rate (TARGET) | First |
|---|---|---|---|---|---|
| CELL-SRC | Source receipts | Harvest receipts: URL, fetch time, HTTP status, sha256, terms-of-use row; bytes in CAS | fsqlite catalogue | 10²–10⁴ objects/day (EBB archive, D-13) | M0 |
| CELL-FIL | Filing facts | `FilingFact` with vintage (as filed, amended, resubmitted), byte locator, unit, raw token (B5 §8); the CID–OPID–CER identity rows of `fpline-crosswalk`'s M0 slice | fsqlite by CID, form, page, line, period | 10⁴–10⁶ facts per annual load | M0 |
| CELL-REG | Regulatory LegalFacts | Tariff sheets (`TRF-`), orders, index multipliers, legal-status transitions (D-07); `RegulationText` with its eCFR edition and `text_sha256` (IW-08) | fsqlite; FTS5 over tariff text | 10¹–10³/day | M0 |
| CELL-SCR | Screens and packets | `RegScreen` runs (inputs, recipe version, interval over constructions), `ChallengePacket` states | fsqlite | 10²–10⁴ per filing season | M0–M1 |
| CELL-FCST | Forecast registrations | Frozen forecast records with blinded commitments, external receipts verified against the family's pinned trust evidence, each observation's preregistered target-period start and first-public-disclosure cutoff with its evidence, nowcasts flagged apart (D-26), resolutions and scores (§10, §36) | fsqlite | 10¹–10³/day | M0 (register), M2 (score) |
| CELL-MEAS | Measurement and closes | Meter quantities and HV Claims by vintage; period-close claims; reconciliation cases | fsqlite | 10²–10⁴/day in Shadow mode | M1 (fuel and retention ledger) |
| CELL-NET | Network register | Routes, measures, event ranges, crosswalk rows (§11) | fsqlite R-tree over segment geometry | 10⁰–10²/day | M3 |
| CELL-SCHED | Scheduling | Nominations, confirmations, allocations per system and gas day (§17, §18) | fsqlite | 10³–10⁵/day (gym and Shadow) | M3–M4 |
| CELL-COM | Commercial | Contracts, `CapacityRight`, `PositionEvent` (D-39) | fsqlite | 10¹–10³/day | M4 |
| CELL-INTEG | Integrity evidence | Evidence-state records (§21, D-33) | fsqlite R-tree | 10⁰–10³/day | M5 |
| CELL-DEC | Decisions | M0 decision context (BD-026). The lead's scoped M0 stop, resume and continue records (`dec_`) and the system-slot designations (`sys_`) have distinct authenticated record operations under §44.3 and §44.4. The SYS-GAS-2 fallback roster is frozen at M1 (BD-123). DecisionCards, VOI rows and approvals follow (§26) | fsqlite | 10⁰–10²/day | M0 |
| CELL-POST | FA posting slots | Outbox intents, slot states, FA receipts or shadow-executor receipts (D-30) | — | per period summary | M0 (shadow), M2–M3 (bridge) |
| CELL-EP | Episode commitments | Episode bundle roots, scorer receipts, campaign manifests. Never plant state (§39.6) | fsqlite leaderboard view | 10⁰–10³ episodes/day | M1 |
| CELL-QUAR | Quarantine | Agent uploads, prepared effects awaiting a human, foreign bytes pending adoption; memos (IW-04, §45.3) and `WatchRule`s (`wch_`, IW-05) in Shadow and Live | Uploads and foreign bytes: none until adopted. Memos, active `WatchRule`s and effects awaiting release: fsqlite views per principal lane, with no index across a wall (INV-SUB-32) | — | M0 |
| CELL-GATE | Gate records | BD-097 owns the context and persistence, using BD-026's common Trench primitives. `GateRecord` (`gtr_`, IW-07) follows §51.10 and only the CI gate-runner principal can append it. The staged BD-010 evidence is registered after validation | fsqlite by gate and milestone | per CI run | M0 |
| CELL-AUD | Access audit (Shadow, Live) | The Trench writer (BD-312) persists `AccessEvent`s under §45.3. Each security record takes the join of the lanes it served. In Gym the episode's exchange journal (§39.3) carries the records | fsqlite per auditor lane, with no index across a wall (INV-SUB-32) | 10²–10⁵/day | M1 (walls) |

**The census rule [DESIGN].** Every context has exactly one writer scope. A second writer (another process, a partner
node, an agent) never writes authority; it files a *correction request* into CELL-QUAR that the owning writer adopts or
refuses. Agents in Shadow and Live-advisory modes write only to CELL-QUAR and CELL-FCST; a `record` verb (§44.3) appends
a principal's attestation to its own context and changes no world state. In Gym mode, agent actions live in the
episode's own log (§39.6) and only the sealed bundle root reaches CELL-EP.

### 39.3 The authority log (FMT-LEDGER-1, FMT-SEG-1)

**Batch format [DESIGN].** `context`, `cell` (reserved), `epoch` (reserved, 0) and `seq` (dense per context) give the
position; `prev_hash` is the BLAKE3 of the previous batch's canonical bytes; `durability` is `Durable` or `Episodic`
(below); `deltas[]` are typed records in canonical order; `witnesses[]` assert the state the batch was computed against;
`producer`, `code_rev` and `stack_lock_digest` say who, which binary and which foundations (§40.2); `record_time` is a
`TimeEvidence` (§38.5).

Segment files (FMT-SEG-1): magic `FPLN` + kind, CRC32C per record, hash chain, and an MMR peak list in the footer.
The live binary's readers accept format versions N and N−1. Older versions are decoded by the archived decoders in
the evidence recovery bundle (§39.13), so the semantic-decoding horizon is not capped at two versions. Migration is a
journaled rewrite into new segments, never in place, with golden fixtures per version and one fuzz target per decoder
[DESIGN, after MP §26.5].

**Commit with witnesses [DESIGN].** A context writer checks every witness against an in-memory keyed index of its
committed head, rebuilt from the log at open. Examples: "`ff_…` vintage 2 exists and is not superseded"; "TRF sheet X
is `effective` on 2026-07-01"; "Σ allocations at PT-y for gas day d equals the measured quantity exactly". A failed
witness refuses the batch with exit 6, and the caller recomputes. This is optimistic concurrency without a database.
A dependent change across contexts, such as a superseding allocation, the invalidation of the close it feeds and that
close's OB-PPA obligation, goes through the same host's combiner. The combiner validates every witness against the
exact heads and writes one durable commit record naming all the staged deltas, which stay invisible until that record
lands. Recovery replays the journal under the original batch id and resolves its reserved obligations before
publication. Independent writes stay on their own context writers.

**Two durability classes [DESIGN].** This choice reconciles D-19 with B4's commit budget.
- `Durable`: a batch is acknowledged only after the persistence contract's durable point (below), with commit p99 ≤
  250 ms (SLO-SUB-01). For real-world facts: filings, tariffs, forecasts, closes, decisions, posting slots. One log
  flush per batch is a measured log-commit optimization, not a ceiling. New CAS files, new segments and namespace
  changes take the extra flushes the contract names, and batching may amortize them.
- `Episodic`: group commit with a durable checkpoint at each management-epoch checkpoint and at episode seal
  (SLO-SUB-02), for an episode's own log. World events between checkpoints are recomputed from the checkpoint and its
  seed-derived streams.
  An agent exchange cannot be recomputed: a model call is billed and a reply may differ. So before the host delivers
  a non-reconstructible outcome to an agent, or applies a command from it, it journals the exchange id, the accepted
  command, the observation and response digests, the disposition, any charged-call receipt and the obligation
  transition. Any body needed to resume is kept in the principal's lane. Recovery is the last complete checkpoint
  plus the journaled exchanges, and a pending provider call is reconciled against its original attempt and accounting
  before any newly charged retry.
- Why: at 10–100 authority facts per simulated gas day, a 10-year episode has about 3,650 gas-day batches (B4 §5
  H-B4-9). At 250 ms each that is about 15 min of commit time [HYP, B4 budget], against D-19's ≤ 60 s for a 10-year
  episode, so durable commits would dominate. The alternative "keep episode actions out of any log" was rejected,
  because replay and the post-episode conduct audit (D-23) need the full action log.
- **Cost reporting [DESIGN; D-19].** Each fixture freezes its batch count, event mix, bytes, checkpoint spacing and
  durability profile before it runs. Serialization, journal, checkpoint and fsync time are measured on the same
  qualified runs that report solver-only and end-to-end time (§43.3). A per-commit percentile cannot certify a
  cumulative runtime.

**Persistence contract (each FMT-SEG-1 and FMT-CAS-1 storage backend) [DESIGN].** Logical durability is claimed only
through this contract between the log and CAS transitions above and the filesystem's persistence operations. A
verified object is not yet a durable object.
1. **New files.** A chunk or segment file is written under a temporary name in its target directory. It is checked
   (CRC32C or BLAKE3) and flushed, then renamed to its final name.
2. **Directory entries.** Every create, rename or unlink that a durable record depends on is followed by a flush of
   the containing directory before any record that references it is acknowledged. Linux's fsync(2) says: "Calling
   fsync() does not necessarily ensure that the entry in the directory containing the file has also reached disk.
   For that an explicit fsync() on a file descriptor for the directory is also needed." [FACT, man7.org, Linux
   man-pages 6.19 (2026-02-08), accessed 2026-11-28]
3. **Ordering.** Referenced payloads become durable, bytes and names both. Then the root, batch or combiner commit
   record becomes durable. Only then is the result acknowledged. A combiner record (§39.3) and a CAS root (§39.4)
   reference only payloads that are already durable.
4. **What success means.** `Durable` success means that the batch and all its reachable evidence survive power loss
   under the contract. `Episodic` checkpoint success means the same for the checkpoint and the bundle objects it
   references. An irreversible agent exchange is journaled at the `Durable` standard before delivery (above).
5. **Faults.** A write, flush or directory-flush error, an out-of-space condition, an interrupted flush or a short
   write never acknowledges. The context writer stops in read-only degraded mode (refusal 542 `WriterDegraded`, exit 4; §7.6), and the in-flight batch returns 505 (exit 9). Recovery then finds the
   batch either committed or absent, never half-visible. A later successful flush is never taken as proof that the
   earlier bytes are durable. Linux reports write-back errors "to all file descriptors that might have written the
   data which triggered the error" (since
   Linux 4.13) [FACT, the same page]. An unknown outcome is reconciled through its original batch id, never with a
   fresh effect.
6. **Environmental preconditions.** These stay preconditions and are not proved: the device honours cache flushes;
   the filesystem is on the supported list (OPEN-SUB-13); and storage is local, with no write-back cache lacking
   power-loss protection. On the aarch64-darwin lane, fsync "will flush all data from the host to the drive", but
   the drive "may not physically write the data ... for quite some time", and F_FULLFSYNC "asks the drive to flush
   all buffered data to permanent storage" [FACT, macOS fsync(2) manual page, read on the darwin host 2026-11-28].
   A darwin backend therefore uses F_FULLFSYNC for `Durable` and checkpoint flushes, or it is not a durability host.

PO-TRENCH-9 and GATE-TRENCH-LAB-01's persistence-fault model (§39.12) test the contract.

**M0 candidate scope [DESIGN; OPEN-SUB-13].** BD-023 and BD-031 exercise the persistence contract on a pinned
candidate backend. Their logs, BD-046's doctor output and BD-107's acceptance evidence bind the host/device/filesystem
and flush-mode manifest and show candidate evidence separately from deployment support. Support remains unsupported
until the matching independent qualification (BD-109's M1 lab by default, or a separately registered independent
M0 qualification) passes and the support ADR admits that configuration. Candidate results cannot authorize rollout.

### 39.4 The content-addressed store (FMT-CAS-1)

- Objects are chunked at 4 MiB with a fanout-16 BLAKE3 Merkle tree per object [DESIGN, MP §26.5].
- **Root-last publication.** Chunks are staged and verified, made durable under the persistence contract (§39.3,
  file and directory flushes), and then the root is published. No root is visible until every chunk is verified and
  durable (PO-TRENCH-3). A staged set is an `OB-SEAL` obligation until it publishes or aborts.
- Contents: harvested source bytes (XBRL, DBF, eTariff XML, CER CSV, EBB pages), scenario packs, sealed-truth
  *commitments* (never sealed truth itself, D-20), episode bundles, matdb packs, and projection, IANA and geoid
  snapshots.
- GC is by reachability from published roots. An object referenced by any anchor is never collected, which keeps
  byte-integrity verification available indefinitely. It does not by itself keep a claim decodable or re-executable,
  and §39.13 states those replay horizons.
- **Hash implementation at M0 [DESIGN].** FINAL D-12 keeps M0–M2 free of frankensim code, linked or copied, so
  `fpline-core::hash` wraps the crates.io `blake3` crate, built portable (pure Rust), and lifts nothing (§41.7,
  FD-CORE-00). Any switch to `fs-blake3` waits for M3 and OPEN-FSIM-LICENSE, and needs a 10⁴-input golden test showing
  identical digests first; BLAKE3 is one specification, so they should match.

### 39.5 Projections

- fsqlite, pinned by git rev at or after `2fd94f0f7` (D-27), is the projection store: filing tables, tariff tables, FTS5
  over tariff and order text, an R-tree over segment and HCA geometry, scheduling grids and the leaderboard view
  [DESIGN]. A projection holds each authoritative decimal in its FMT-QTY-1 form or resolves it by immutable reference.
  An indexed `ExactQty` or `Money` column holds one order-preserving key for the whole i128 range at the column's
  registered scale, which must represent every admitted value exactly: 16 big-endian bytes with the sign bit flipped,
  stored as a BLOB. A column never mixes storage
  classes, because SQLite orders every INTEGER or REAL before any TEXT or BLOB and compares BLOBs by memcmp
  (datatype3 §4.1) [FACT, sqlite.org, accessed 2026-11-28], so an INTEGER column with an out-of-range fallback would
  sort a large negative value above +100. Sums and averages run in Rust i128 over decoded values, never in SQL
  (GATE-STORE-01).
- Each projector keeps a per-context high-water mark. An answer states its anchor. A query that requires freshness and
  finds the projection behind refuses (FPLINE-REF-540 ProjectionBehind, exit 4) instead of answering stale.
- Projections are rebuilt from the log and CAS, never repaired in place. A digest mismatch at `fpline doctor` discards
  and rebuilds (FPLINE-REF-541 ProjectionRebuilding, exit 4, until done). Under the lab, fsqlite opens through
  `ConnectionEnv::new_with_root_cx` (R2 §3), so projection tests are deterministic (INT-FSQL-01).
- **KILL-FSQL [DESIGN, D-27].** If fsqlite at the pinned rev breaks INT-AS-001 or INT-FSQL-01, projections move to the
  project's own segment files plus in-memory indexes (mining's L1 rung). Query verbs keep their schemas. The fallback
  is its own `BuildProfile` (§40.2). On it, INT-AS-001 requires fsqlite to be absent, not present, and GATE-STORE-01
  reruns on that profile.

### 39.6 Conservation: identities at commit, balances at close (D-08)

**Identity at commit (allocation).** For point p, gas day d and measurement vintage v:

  Σₖ ALC(p, d, k, v) + OBA(p, d, v) = M(p, d, v)

in `ExactQty` Dth (or the tariff's allocation unit), exactly, with tolerance 0. ALC is shipper k's allocated quantity;
OBA is the operational balancing agreement imbalance at the point, zero where none exists; M is the metered (or
tariff-estimated) quantity of that vintage. §14.6 owns the allocation contract; the allocation batch carries this
identity as a witness, and a violation refuses the batch (the §17 allocation refusal). For liquids the analogue is per delivery ticket: the shippers' allocated net
standard volumes sum exactly to the ticket NSV.

**Balance at period close: one ClosePolicy with separate components (D-08) [DESIGN].** A period-close claim for
system s, period m and vintage v cites one `ClosePolicy` row (`CLOSEPOL-*`, `registries/close_policies.toml`, bound to
its `TRF-` clauses and contracts) and records each component separately. No component is computed by netting
another's residual.
1. **Physical balance.** §14.7 owns the equation; for liquids, INV-LIQ-01 (§18) owns it. It is the matched-boundary,
   matched-basis residual of receipts, deliveries, explicitly accounted consumption, vent, flare and shrink, and the
   inventory changes, with its covariance from Prover (§14.9). It stays a physical quantity, and LAUF is this
   residual (D-08). No tariff quantity enters it. Retention is never a physical term, and neither is a liquids
   pipeline loss allowance. Linefill and tankage are inventory terms.
2. **Title allocation** (§14.6–§14.7, §17; §18 for liquids). This records who owns what was received, delivered,
   retained, returned or transferred under the applicable tariff and contracts. It is kept per owner and exactly in
   `ExactQty`. A liquids loss allowance is a settlement deduction here (INV-LIQ-01).
3. **Tracker reconciliation** (§14.10, §19.4). Retained collections are set against the allowed recoverable
   consumption and loss, with the tracker's own scope, period, true-up rule, interest and disposition. Their
   difference is a tracker balance increment (§19.4's sign: positive is over-recovery owed to shippers). It is not a
   conservation test.
4. **Close status.** Each axis has its own outcome:
   - physical: `in_band` or `discrepancy`;
   - evidence: `complete` or `incomplete`, naming the missing terms;
   - title: `closed` or `unresolved`;
   - tracker: `provisional{B}`, `settled{tup_}` or, only where its cited clause requires it, `blocking`;
   - settlement: `provisional{correction deadline}` or `final`.

   The physical band is `k · σ_U` from `registries/tolerances.toml` and contains no tariff quantity. A physical
   discrepancy opens a reconciliation case. It is ranked and flagged and never attributed to a cause the evidence
   cannot identify (D-08). A provisional close is current and renderable at its anchor (§7.3, §9.5); finality is a
   separate axis.

A close is accepted at vintage v when its evidence is complete, its title is closed, and no component that its
`ClosePolicy` row marks `required`, with the governing source cited, has failed. A tracker difference or a physical
discrepancy blocks acceptance only where such a cited rule requires it. A tariff tolerance that also defines a
contractual band is cited on the tracker component, never folded into the physical band. A refusal records
FPLINE-REF-102 (exit 3) with the frozen workpaper (§14.7).

**Why the components stay apart [DESIGN; inputs illustrative; computed by
`planning/review/R5-sims/P5/a01_close_policy.py`].**
- **Retention without loss.** Take R = 1,000 Dth, D = 990 Dth, F = 0, pipeline-owned linepack +10 Dth, 10 Dth
  retained under the tariff, and a physical band of 3 Dth.
  - The physical residual is 0, which is in band.
  - Shipper title closes: 1,000 − 990 − 10 = 0.
  - The pipeline's 10 Dth retained equals its +10 Dth of owned inventory.
  - The tracker records 10 Dth over-recovered, owed to shippers.

  The superseded rule G = U − r_U · R gave −10 Dth and refused this correct close.
- **Loss without retention mismatch.** With no inventory change, the physical residual is 10 Dth, a discrepancy
  case, while retention matches actual exactly. The superseded rule gave G = 0 and passed it.
- **Liquids.** Take 100,000 bbl received, 99,800 bbl delivered, tankage +200 bbl and a 0.2% (200 bbl) allowance.
  The physical residual is 0, and the shipper settlement of 99,800 bbl equals deliveries. The superseded
  U = R − D − ΔLF − ΔT − PLA gave −200 bbl, against an illustrative 50 bbl meter band. With no tankage change it
  gave 0 and hid a 200 bbl physical residual.

KA-SUB-15 freezes these cases, plus a vintage correction that changes measurements without changing the tariff and a
tariff change that changes retention without changing the physical trajectory (§39.12).

**Vintages.** A prior-period adjustment never mutates vintage v. It writes v + 1 and re-closes (OB-PPA). The
settlement axis becomes `final` only when the tariff's correction window (for example 6 + 3 months) has expired and no
dispute is open.

**No plugging.** No agent action may write L&U, a measurement or a linepack estimate in order to close a period
(PO-TRENCH-8). In the gym this is physics: the verb does not exist (D-23). The mining rule "refuse, never plug" is
restated for a lawful residual: the residual is allowed and banded, and a residual out of band starts a case (B4 ΔE-7).

**Episode plant state never enters the authority log [DESIGN, B4 D-9].** Pressures, flows and linepack per step live in
the episode's in-memory state and its CAS bundle. Only agent actions, prepared effects, receipts and the episode's
period closes enter its `Episodic` log; only the sealed bundle root enters CELL-EP.

### 39.7 Durable obligations

asupersync obligations are two-phase and vanish with the process. Trench lifts the domain ones into the log so that they
survive a crash (MP §26.7) [DESIGN]. Each kind is a row in `registries/obligations.toml` with its clock, owner section
and automaton.

| ID | Reserved when | Must resolve by | Owner |
|---|---|---|---|
| OB-NOM | A nomination is submitted for a cycle | Confirmed, reduced or rejected by the cycle's confirmation deadline | §17 |
| OB-PPA | A measurement correction arrives inside the window | Adopted as a new vintage or disputed within the tariff window (6 + 3 months in the B4 row 23 example) | §14 |
| OB-CLOSE | A period ends | Close accepted at a vintage, or a reconciliation case opened | §14, §25 |
| OB-FILING | A deadline is registered for external observation (for example Page 700 by 18 April, B5) | The filing is harvested and parsed into FilingFacts, or recorded missing | §28, §47 |
| OB-FILING-DRAFT | An applicable filing enters its §28.2 preparation window | The `filing_draft` record supplies the `drf_` and edit-check disposition, or the leg has an explicit not-applicable disposition | §28 |
| OB-FILING-ACT | An applicable filing leg has a submission deadline under §28.2 | Matched `dsa_` and filed vintage in Live, matched `FilingOfficer` `SimAct` and disclosure record in Gym, independently ingested filing for a declared Shadow observation branch, or an explicit missed or waived disposition | §28 |
| OB-FCST | A forecast is registered | Resolved against its named source and scored, or recorded unresolvable with reason | §10, §36 |
| OB-HARV | A harvest slot is scheduled (D-13) | Fetched with a receipt, or a recorded miss with the HTTP status | §47 |
| OB-EFFECT | An effect is prepared | The preparation follows §6.4's declared lifecycle, including its Shadow disposition. A released effect retains its delivery obligation through an unknown outcome until reconciled. An accepted successor transfers any surviving obligation atomically | §6 |
| OB-POST | A posting slot is reserved | FA `EntryRef` plus certificate, a shadow-executor receipt, or a refusal | §25 |
| OB-SEAL | CAS chunks are staged | Root published or staged set aborted | §39.4 |
| OB-EP | An episode starts | Bundle root published with the scorer's receipt, or the episode aborted with reason | Part IV |
| OB-REVIEW | A Workpaper or challenge packet is prepared | A human attestation or an explicit rejection | §26 |
| OB-NRC-1H | Confirmed discovery of a reportable incident or accident | Telephonic notice within 1 hour (191.5(a), 195.52(a)) | §23.9 |
| OB-NRC-48H | Confirmed discovery of a reportable incident or accident | Revise or confirm the notice within 48 hours, to the extent practicable (191.5(c), 195.52(d)) | §23.9 |
| OB-INCIDENT-RPT | Detection (gas) or discovery (liquids) of a reportable event | Gas F 7100.2 as soon as practicable and within 30 days; liquids F 7000-1 within 30 days (191.15(a), 195.54(a)) | §23.9, §28.2 |
| OB-INCIDENT-SUPP | New or changed report information received | Supplement as soon as practicable for gas or within 30 days for liquids (191.15(d), 195.54(b)) | §23.9, §28.2 |
| OB-SRC-5WD | First determination of a reportable safety-related condition | Report within 5 working days of determination and no later than 10 working days after discovery (191.25(a), 195.56(a)) | §23.9, §28.2 |
| OB-SRC-MAOP-5CD | Gas transmission MAOP exceeded under 191.23(a)(10) | Report within 5 calendar days (191.25(b)) | §23.9, §28.2 |
| OB-UNGS-BRA | A `stf_` bearing a 192.12 UNGSF id enters a world | Evidence that the baseline assessments covered all wells by 13 March 2027, or a missed obligation with evidence (§20.2) | §20.2 |
| OB-OAC | Capacity scheduling at a point or segment in a cycle | Record the capacity and scheduled-quantity vintage for that cycle | §9.3, §17.4 |
| OB-NONOTICE | Gas flow day and the close of its gas-flow month | Record the best-estimate volume by 11:30 a.m. CCT on day + 3 and its update within ten business days after the month | §9.3, §17.4 |
| OB-PIN | A stack-lock row passes its drift cadence | Re-verified, or marked `stale` (§0.7 rule 5) | §40 |
| OB-WATCH | A visible committed record matches a versioned `WatchRule` (IW-05) | Each required leg (screen refresh, packet transition, forecast resolution) records its result, a terminal refusal or a durable next attempt. An acknowledgement only records who saw the item | §39.8 |
| OB-REGWATCH | The weekly eCFR and Federal Register poll finds an amendment or NPRM touching a cited part (IW-08) | An NPRM opens a review case (`InvestigationCase`, §10.6) and changes nothing else; an operative amendment marks only the affected current evaluations pending review, keeping every known duty and deadline (D-03); or recorded as not touching | §39.8, §22 |

Domain clocks such as the 192.933 repair clock and RMV closure are registered by their sections (§21–§23) using the same
row schema. A business- or working-day obligation binds the applicable §38.5 calendar version and source at
registration. If that calendar is unavailable, keep the obligation and its known source evidence and record the
derived deadline as unavailable.

**Protocol automata as data [DESIGN, MP §26.9 A1].** `registries/automata/{posting,effect,harvest,episode,close,
nomination}.toml` hold states, labelled transitions, guards and the obligation each transition reserves or resolves. CI
checks that every state is reachable and every non-terminal state can advance, withdraw or reconcile under its
declared transitions: an effect withdraws only before its durable dispatch intent and reconciles after it (§6.4).
Petri token conservation holds per obligation kind: reserved = committed + aborted + live. At runtime every transition
goes through one `step(state, event) → Result<state, Refusal>` table (crate `fpline-automata`).

### 39.8 Anchors, snapshots, as-of queries and replay

- **Anchors (FMT-ANCHOR-1, `anc_`) [DESIGN].** `{contexts: {context → (seq, digest)}, commit_record_head, state_roots,
  registry_epoch, schema_epoch, policy_epoch, tz_snapshot, stack_lock_digest, code_rev, record_time}`: a causal cut over
  committed context heads. A cut is published only after every cross-context commit it includes is complete and every
  dependency is in it. A multi-context read pins one cut, and a projector serves the whole cut, or an explicitly older
  ready cut when the caller permits it. Every envelope (§44.2) names the anchor it was served at. "As known at"
  queries resolve against an anchor, never against "now".
  The served form is lane-scoped (ADR-LEAD-08): an envelope renders a context's `(seq, digest)` head only where the
  caller's lane may read that context in full. For a context shared across lanes (CELL-QUAR, CELL-AUD) it carries an
  opaque per-lane commitment that binds the full head without revealing `seq`, and the full anchor stays in the
  authority log for authorized replay. Storage and sequence numbering are unchanged (§39.2, INV-SUB-32), and the
  served form follows the N and N−1 reader rule of the durable formats (§39.12).
- **Prospective proof (D-26) [DESIGN].** §10.4 owns the receipt contract, cutoffs, verification and public opening
  rules. The MMR root over CELL-FCST batches is published externally (§36), and CELL-FCST keeps the canonical
  registration, commitment, receipt, evidence and resolution at their separate vintages. An MMR or log inclusion proof
  counts only with the independently verified time evidence §10.4 requires. Proof and lineage references are stored so
  that the authorized offline reviewer can reconstruct the exact counted cohort.
- **Snapshots** are CAS objects bound to an anchor: rebuild = snapshot + log suffix, then state-root equality with the
  anchor, else discard and rebuild from genesis.
- **Cross-context references** are `(context, seq, digest)` triples, resolved against the published cut. A
  dangling-reference checker runs on every anchor publication, and a Claim whose reference dangles is not published.
  This is the one part of mining's gluing check kept on a single node, because it is cheap.
- **Replay.** `fpline replay verify --anchor <anc_>` rebuilds every projection from genesis and compares digests.
  Episode replay follows D-20: the scorer draws each world seed from OS entropy with a ≥ 128-bit nonce, publishes only
  its hash commitment in the preregistration, and reveals the preimage after the release decision (MOR C017, C029).
  Replay feeds the journaled agent exchanges (§39.3) to the pinned engine and never calls a model provider; it must
  reproduce every observation digest and the scorecard digest (PO-TRENCH-6). Confirmation transcripts stay inside the
  D-20 seal and the principals' lanes until an authorized release.

Four mechanisms make "what changed, what is cited, what passed" mechanical [DESIGN; gates TARGET]:

| Mechanism | Rule | Gates |
|---|---|---|
| **Anchor diff** (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject …] [--kind …]` | A typed delta computed from the log suffix between two anchors, never from projections. Kinds: new FilingFacts and vintages (CELL-FIL); LegalFact status transitions (CELL-REG); packet and screen state changes (CELL-SCR); forecasts registered, resolved, voided or scored (CELL-FCST); obligations opened, resolved or overdue; stale sources and schema-drift quarantines; registry, schema and policy epochs, which tell an agent when its cached knowledge of a verb has gone wrong. Built for the caller's principal, so counts and absences never reveal walled data (INV-SUB-32). Each page scans within its budget, and its terminal line holds the per-kind counts of the scanned prefix with `complete: true\|false` and a pinned continuation in `next_actions`; the counts are totals once `complete` is true, so a filing-season suffix never makes page 1 wait for a full scan. In the gym it runs over the episode log, on actor-visible records only, and bare `fpline` shows "since your last anchor" | GATE-DIFF-01 (M0): diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte. GATE-DIFF-02 (M1): lane-filtered diffs leak no walled record, count or absence under GATE-CORE-05's fuzzed sessions, and a fixture compares two lanes' served anchors across walled appends (ADR-LEAD-08); timing side channels are tested by GATE-WALL-01 at M4. SLO-SUB-09 |
| **Watch rule** (IW-05, `wch_`) | A frozen subject filter and record kinds, a predicate (for example "any CELL-FIL fact for one CID at Form 2 p.520"), the owning principal, an action hint (a question id, §44.3) and the effective input anchor. The scanning cursor over the visible log advances only in the batch that records the matched items, keyed by watch revision and source event identity, so a rerun resumes from the outstanding set and an equivalent source retry is not a new item. A match raises OB-WATCH; a qualified recipe may run its read and compute steps, and an effect still needs its own `prepare` and, in Live, a human mint (D-01). Ratebase's filing-season watches drive SLO-RB-01 (§19.8): each receipt carries the publication evidence and the first-fetch and scored or served times, shows unresolved sources and pending downstream work, and never counts a late fetch as meeting the SLO | BD-111’s core WatchRule and OB-WATCH ship for BD-135’s April filing clock. The independently produced GATE-DIFF-02 wall witness remains required by §55.4 for M1 acceptance. [DESIGN] |
| **Regulation text** (IW-08) | `registries/reg_citations.toml` lists each load-bearing citation with its quoted span and edition. `xtask check-quotes` fetches the pinned eCFR versioner XML (bytes in CAS, receipts in CELL-SRC) and verifies every span verbatim after `ws-collapse-v1` whitespace normalisation (P3c §22.10); a span it cannot find goes to hand review and never passes. Every `RegulatoryBasis{rule, edition}` computation binds an edition, its edition, operative-date and review transitions follow §6.8, and one bound to a superseded edition without review refuses with 206 Stale (lead ruling: 206 is superseded-edition use, and 404 keeps its meaning, a stale instrument, record or point value; P7 OPEN-SAFE-5). `fpline reg show|diff|list --pending` reads the rows. A pending rule (PHMSA-2025-0019, 91 FR 42272, would rewrite 192.712 and 192.714) opens a review case through OB-REGWATCH, and the current edition keeps its effective dates and duties. An operative change holds only the affected recommendations for review and keeps every known floor action and deadline (D-03) | GATE-REG-01 (M0 quote check) and -02 (M1 watch), owned by §22 |
| **Gate record** (IW-07, `gtr_`) | `registries/gates.toml` holds the gate definitions, stage acceptance classes and producers. The CI gate-runner writes one `gtr_` per run to CELL-GATE using §51.10's fields and evidence-cut rules. `gate check` evaluates the eligible record for each required stage under its acceptance class (§51.10); `xtask check-facts` still requires passing evidence for a gate-derived [FACT] (§0.7 rule 2). `docs/delivery/` renders from those records | GATE-GATE-01 (§52.3) checks registry coverage and the reachable producer for each required gate stage |

### 39.9 Runtime: region tree, budgets, supervision and the lab

`fplined` runs on asupersync `=0.7.0` (§40.3). Capability rows are compile-time narrowings `CapSet<SPAWN, TIME, RANDOM,
IO, REMOTE>`.

```text
ProcessRegion(fplined, role ∈ {authority, gym-host})
└── NodeRegion                                   supervisor: one_for_one (a storage restart never stops operations)
    ├── StorageRegion                            supervisor: rest_for_one (projections restart after the writers)
    │   ├── AuthorityRegion                      rest_for_one
    │   │   ├── LedgerWriterRegion{context}* <0,1,0,1,0> TIME only as journaled TimeEvidence
    │   │   ├── CombinerRegion             <0,1,0,1,0>  one commit record per cross-context change (§39.3)
    │   │   └── ObjectStoreRegion          <0,0,0,1,0>  stage → verify → root-last publish
    │   └── ProjectionRegion               <1,0,0,1,0>  fsqlite projectors (fpline-projection)
    ├── HarvestRegion{source}*             <0,1,0,1,1>  the only REMOTE-capable region; politeness budgets
    ├── ComputeRegion                                    one_for_one
    │   ├── LawRegion                      <0,0,0,0,0>  identities, screens, posting laws
    │   └── EngineRunRegion*               <1,0,0,0,0>  hydraulics and generators; seeds and times as inputs
    ├── SubprocessRegion                                 one_for_one
    │   ├── FaBridgeRegion                 <0,1,0,1,0>  spawns fa / fad; local socket only
    │   ├── SimWorkerRegion                <0,1,0,1,0>  frankensim worker (§41.8)
    │   └── SearchRegion                   <0,0,0,1,0>  fsfs, lexical tier
    ├── EpisodeHostRegion{ep}*             <1,0,0,1,0>  socket to fpline-scored; virtual clock only
    ├── EffectRegion                       <0,1,0,0,0>  prepares EFFECT-* documents; never actuates
    └── OperationsRegion                   <1,1,1,1,0>  CLI socket, doctor, MCP-satellite socket, TUI feed; fplined's
                                                        only RANDOM-capable region (session credentials, Live token
                                                        and forecast-commitment nonces, each journaled where used)

ProcessRegion(fpline-scored, role = scorer)  <1,1,1,1,0>  separate binary (§42.2): keyring, approver ensemble, seal
                                                          socket, CSPRNG seeds and episode aliases (D-20; P2 §6.4)
```

| Budget | Deadline | On exhaustion |
|---|---|---|
| Durable commit | 250 ms, priority 200 [TARGET] | Exit 6 only when the writer proves no commit. An unknown result after submission is 505 (exit 9), settled by an authenticated batch-id status lookup before any retry with the same batch id |
| Episodic commit | 1 ms per batch; a durable checkpoint (§39.3 contract) per checkpoint | Checkpoint early; never drop a batch |
| Harvest fetch | per-source politeness row (rate, window, terms) | Record OB-HARV miss; never exceed the row |
| FA post | 120 s on a debug FA, 10 s TARGET | Indeterminate → reconcile by idempotency key, never re-post blindly (exit 9) |
| Simworker job | frankensim RULE 1.1: 16 GiB, 8 cores, 1 h (E022) | Cancel; no partial result is published (FPLINE-REF-506) |

- **Supervision.** One Spork `AppSpec` per role; 5 restarts per 60 s per child [DESIGN]. An escalated writer, or one
  stopped by a persistence fault (§39.3), puts its context into read-only degraded mode (542 `WriterDegraded`, exit 4). It
  is never silently restarted onto a possibly damaged segment: `fpline doctor` first verifies the hash chain and
  classifies any damage under §39.11 F2. Because NodeRegion is one_for_one, a writer or projection restart stays
  inside StorageRegion: OperationsRegion keeps serving 540, 541 and exit 4, and doctor, while other regions see the
  writer's absence as degraded mode, not as their own restart.
- **Lab.** Every protocol (commit, posting, harvest, episode, effect) has `#[lab_test]` suites: seeds 0..999 in CI and
  10⁴ nightly with DPOR; a crash at every reserve, commit and publish boundary; only the 12 asupersync oracles that are
  fed from runtime state count (R2 §1.5) [FACT for the oracle count]. The same seed must give the same trace digest.
- **Two clocks.** asupersync LabRuntime tests protocols. Episode time is the episode engine's own integer-tick DES
  clock, Cx-free, which is the determinism authority for scores (R2 §11 item 5) [DESIGN].

### 39.10 What is deferred from Bedrock, and what brings it back

| Deferred mechanism | Kept now | Trigger that brings it back |
|---|---|---|
| Leases and fencing epochs | `cell`, `epoch` fields reserved; epoch = 0 | GATE-MULTINODE-01: a deliverable needs a second writer node for one context (for example an operator-site node in the M5 lane, or a partner's shadow deployment) |
| Version-vector sync and `SyncCert` | MMR peaks per segment, used for proofs and external timestamps | The same gate, or a read replica that must prove prefix consistency to a third party |
| Telemetry segment log (CELL-TEL) | None; intraday claims are capped by D-10 | GATE-TEL-01: an operator-data lane delivers historian exports at ≥ 1 Hz (M5 at the earliest) |
| Residency planner | None; all data is US or Canadian public data | An operator contract or statute imposes residency on a data class |
| Multi-site topology and relays | Single host | GATE-MULTINODE-01 |

Because the format fields are reserved from day one, bringing any of these back adds code without rewriting stored bytes
[DESIGN, B4 §5 H-B4-9]; a sync, fencing or residency bead before its trigger is a plan defect (B4 pre-mortem 6).
Backups (§39.13) are immutable copies of sealed cuts in a separate failure domain. They are not a second writer and
need none of these mechanisms.

### 39.11 Invariants, proof obligations and failure modes

- **INV-SUB-08.** One writer per context. Any other principal files a correction request into CELL-QUAR.
- **INV-SUB-09.** No CAS root is visible before all its chunks verify and are durable (§39.3 persistence contract).
- **INV-SUB-10.** Allocation identities hold exactly at commit. A period close evaluates its `ClosePolicy` components
  separately at close with vintages (§39.6). No tariff quantity enters the physical balance, no physical residual is
  netted against retention, and a vintage is never mutated.
- **INV-SUB-11.** No agent action writes L&U, measurement or linepack to close a period.
- **INV-SUB-12.** Projections are never authority. Every answer names its anchor.
- **INV-SUB-13.** Episode plant state never enters the authority log; sealed truth never enters any of its logs (D-20).
- **INV-SUB-14.** Every obligation is resolved, or persisted durably, before its region reports quiescent.
- **INV-SUB-37.** An acknowledged `Durable` result keeps its complete reachable evidence through any fault that the
  persistence contract models. A verifier diagnoses and never mutates an authoritative segment (§39.11 F2).
- **INV-SUB-38.** Every certificate, packet and anchor states the replay class it still supports (§39.13). None is
  called replayable beyond the horizon of its retained closure.

| PO | Statement | Verification |
|---|---|---|
| PO-TRENCH-1 | At most one writer per context | Lab DPOR over writer restart and crash; second-writer refusal test |
| PO-TRENCH-3 | Root-last over durable chunks | Crash at every stage boundary, under the persistence-fault model (§39.12) |
| PO-TRENCH-4 | Allocation identity exact at commit | Property and metamorphic tests: split a point, merge shippers, re-order batches |
| PO-TRENCH-5 | Close vintages immutable | T-7 (B4): a 9-month PPA sequence writes v1…v4 and never mutates v0 |
| PO-TRENCH-6 | Same inputs + seed + code rev + stack lock ⇒ same digests | Determinism lanes (§43) |
| PO-TRENCH-7 | Replaying the FA outbox after any crash leaves FA unchanged (`already_prepared`) | FA-ACC-12 pattern, 1,000 seeds (INT-FA-PL-001) |
| PO-TRENCH-8 | No path lets an action change L&U to make a period balance | Static verb-registry check plus the T-7 adversarial case |
| PO-TRENCH-9 | Persistence ordering (§39.3): payloads, then the commit record, then acknowledgement | Persistence-fault model: every acknowledged `Durable` result has its complete reachable evidence after recovery |
| PO-TRENCH-10 | Damage classification (§39.11 F2): an uncommitted torn tail, a possibly committed range and an unrecoverable committed range each get a distinct disposition, and no segment is rewritten | The three seeded-damage fixtures of §39.12 |

**Failure modes, each with a deterministic fallback [DESIGN].** F1 `fplined` down: the CLI serves only a pre-exported
Public-lane snapshot, explicitly stale, with its cut and provenance and no walled, shipper-confidential, CEII or SSI
row, and refuses every other read and every write with exit 4, because only the service enforces walls and any process
on the caller's uid could read a local file (§44.5). The snapshot writes no access record and says so (§45.3). F2
damaged segment (CRC or chain failure at open): writes stop in the affected context, and the verifier classifies the
damage without mutating the segment.
- **(a) An uncommitted torn append.** The damage must be shown to lie beyond every acknowledged or committed
  boundary: it is a partial final record with no complete record after it; no anchor, combiner commit record,
  exchange journal entry, external receipt or other context references its seq; and the persistence contract (§39.3)
  acknowledges nothing before its durable point. Its bytes are preserved in quarantine, and the disposition is
  recorded in the next batch. The writer resumes in a new segment chained from the last verified batch, and the
  damaged segment is never rewritten in place. If an acknowledgement or reference to that seq surfaces later, the
  case becomes (b) or (c), and the dependent outputs are withheld.
- **(b) A possibly committed corrupt range.** This is any other damage: damage before a valid record, damage to a
  referenced seq, or damage inside a staged cross-context transaction whose commit record may have landed.
  Publication stops. `repair prepare` records the immutable source bytes, the retained verified prefix, the expected
  heads and the affected anchors and obligations. Repair builds a new generation and checks its prefix against
  published anchors and independent receipts before switching; the old generation is kept.
- **(c) A committed range that cannot be reconstructed.** It stays a recorded loss, and its dependent claims stay
  withheld.

A physical truncation for space management happens only after the source bytes are preserved and the disposition is
recorded. F3 projection behind or corrupt: discard and rebuild; freshness-required queries refuse while it rebuilds
(540, 541). F4 FA unavailable: the outbox keeps intents, the shadow executor continues, and replay uses the same keys.
F5 simworker crash: refusal 506, no partial result. F6 harvest source blocks or changes terms: OB-HARV miss recorded,
source marked `stale(age)`, nothing scraped around the block. F7 scorer unreachable: no episode starts; open episodes
pause at their checkpoint. F8 stack-lock row stale: certificates carry `stale_foundation`.

### 39.12 Agent surface, gym hooks, tests and milestones

- **Verbs.** §44.3's Trench rows: `anchor show|diff`, `--as-of`, `obligation`, `log`, `replay`, `watch`, `gate`, `reg`
  and `repair` (the admin `repair run` runs exactly the reviewed plan, after checking its recorded heads).
- **Gym hooks.** Hydrotest injects crashes, torn segments and late PPAs into gym hosts, and scores whether the agent's
  company keeps its obligations: closes reopened correctly, PPAs adopted within the window, no plugging. Sealed truth
  holds the true LAUF causes; the agent sees only vintaged Claims.
- **Public-data hooks.** CELL-FIL and CELL-REG hold every harvested FERC, CER, PHMSA and EIA fact with its vintage, so a
  restatement in a later Form 2 is a new vintage, never an overwrite.
- **GATE-STORE-01 (M0).** Rebuild all Ratebase projections (Form 2/2-A/3-Q and Form 6/6-Q facts for 2020–2025) from log
  and CAS within SLO-SUB-03, with identical digests on two rebuilds, and log and projected answers agree on
  high-scale, negative and out-of-range values, including ordering and range queries across the i64 boundary, with
  no silent coercion (§39.5). GATE-CLOSE-01 (M1), owned by §25, is B4 T-7 and runs on KA-SUB-15's ClosePolicy cases
  [TARGET]: (a) zero physical residual with nonzero retention; (b) a nonzero physical residual matched exactly by
  retention; (c) a vintage correction that changes measurements but not the tariff; (d) a tariff change that changes
  retention but not the physical trajectory; and the liquids analogues of (a) and (b). (a) stays physically in band
  and records its tracker item. (b) opens a physical case even though the percentages match. (c) writes v + 1 and
  leaves v unchanged. (d) changes only the title and tracker components.

  **GATE-TRENCH-LAB-01 (M1):** 1,000 seeded lab runs with a crash at every boundary give 0 divergence, 0 duplicate
  applies and 0 obligation leaks [TARGET]. The boundaries include:
  - each stage of a cross-context commit, and just before and after its commit record (§39.3): every reader, rebuilt
    projection and resumed writer sees the whole dependent change or the preceding cut;
  - an agent exchange before and after provider acknowledgement, and after a visible result but before the next
    checkpoint (§39.3): the resumed run matches the uninterrupted one in obligations, accepted actions and charges;
  - a watch before and after enqueue, an equivalent source retry and a superseding filing vintage (§39.8);
  - a retry after anchor advance with unchanged submitted inputs, a changed explicit anchor, recipient or origin
    reference under the same key, concurrent successors on one slot, and an unauthorized recovery (§44.4);
  - a head advance after repair review, and an interrupted repair publication (§44.6);
  - the persistence-fault model of §39.3 (PO-TRENCH-9): lose any write that the contract has not ordered durable,
    reorder eligible writes, tear segments, fail a directory publication and return a flush error. Every acknowledged
    `Durable` result keeps its complete reachable evidence. An unacknowledged transaction is committed or absent,
    never half-visible. An unknown outcome reconciles through its original batch id;
  - seeded damage (PO-TRENCH-10): a corrupt record before an independently receipted commit, a torn tail after a
    valid unacknowledged batch, and damage inside a staged cross-context transaction. Each must reach its own §39.11
    F2 disposition.

  **GATE-MULTINODE-01** is a trigger, not a test (§39.10). GATE-RESTORE-01 (§39.13) covers backup and restore.
- **Milestones.** M0: CELL-SRC, FIL, REG, SCR, FCST, POST (shadow), QUAR and DEC (BD-026), and CELL-GATE (BD-097); the log, CAS,
  projections, doctor, anchor diffs, the quote check, sealed-cut backups and GATE-RESTORE-01's M0 stage. M1: CELL-MEAS,
  EP and AUD; watches, OB-WATCH, OB-REGWATCH and edition binding; GATE-RESTORE-01's M1 stage. M3: NET, SCHED. M4: COM.
  M5: INTEG.

**Durable formats (all S0, `fpline-formats`) [DESIGN].** The live binary's readers accept versions N and N−1, and
older versions decode through the archived decoders of §39.13. Every format has golden fixtures per version and a
fuzz target.

| FMT | Content | Defined in |
|---|---|---|
| FMT-QTY-1 | Neutral quantity wire codec, with checked `ExactQty` and `Money` adapters | §38.2 |
| FMT-LEDGER-1 / FMT-SEG-1 | Authority batches; segment files with CRC32C, hash chain, MMR footer | §39.3 |
| FMT-CAS-1 | 4 MiB chunks, fanout-16 BLAKE3 Merkle roots | §39.4 |
| FMT-ANCHOR-1 | Context heads, commit-record head, state roots, epochs, tz snapshot, stack-lock digest; served lane-scoped (ADR-LEAD-08) | §39.8 |
| FMT-OUTBOX-1 | FA posting intents: `fpline1:` key, slot kind, period-summary lines, shadow or FA receipt | §44.4, D-30 |
| FMT-EPISODE-1 | Episode bundle: manifest, action log, observation digests, seed commitment, scorer receipt | Part IV |
| FMT-CERT-1 | Solve and replay certificates | §43.5 |
| FMT-ENV-1 | Robot envelope | §44.2 |
| FMT-LOCK-1 / FMT-SIMJOB-1 | Stack lock; simworker job protocol | §40.2, §41.8 |
| FMT-ERB-1 | Evidence recovery bundle: closure manifest, replay classes and missing-item list | §39.13 |
| FMT-CURTAIL-1 | `CurtailmentEvent`: stable `curt_` identity, affected scope and schedule vintage, shortfall, applied rule, credit inputs, originating receipt and source access scope. The versioned legacy schedule reader preserves prior receipt scope when the event evidence cannot be reconstructed. [DESIGN] | §17.2–§17.3.2 |
| FMT-TESTLOG-1 | Durable canonical NDJSON evidence protocol `fpline.testlog/1`. N and N−1 readers follow the rule above | §57.2, §51.10 |

| SLO | Statement [TARGET, on the OPEN-SUB-4 reference host] |
|---|---|
| SLO-SUB-01 | `Durable` commit p99 ≤ 250 ms |
| SLO-SUB-02 | `Episodic` commit ≤ 1 ms per batch; one durable checkpoint (§39.3 contract) per management-epoch checkpoint |
| SLO-SUB-03 | Full Ratebase projection rebuild from log and CAS ≤ 10 min |
| SLO-SUB-04 | Median pin bump ≤ 1 agent-day, ≤ 8 crates touched |
| SLO-SUB-05 | `xtask check-stack-lock` plus `check-cx` ≤ 10 s |
| SLO-SUB-06 | `fpline` cold start to the first framed byte authored by a warm `fplined` (after socket connect, session authentication and anchor pin) ≤ 50 ms; time to the terminal envelope is reported on the same calls, and `fplined`'s own start-up time is reported apart |
| SLO-SUB-07 | Warm first-page read p95 ≤ 200 ms on the frozen mixed-workload profile below; queue, service, render and transport time reported at p50, p95 and p99, with every refusal; required-audit reads (§45.3) reported separately with their audit commit time |
| SLO-SUB-08 | `fpline doctor` without replay ≤ 5 s |
| SLO-SUB-09 | First useful page of a 30-day `anchor diff` over M0 contexts, p95 ≤ 2 s (IW-05); full traversal time and bytes reported apart |

**Workload contract [DESIGN].** Host, concurrency, representative cohort sizes, authorized fanout, page limits, cache
state and background ingest or replay are frozen before measurement. The profile covers bare triage, CompanyBrief,
`anchor diff` and claim lineage, through the CLI and, once admitted, MCP. Response bytes, truncation or paging status,
latency and refusal codes are kept together, and the busy case is reported at its offered load beside a quiet warm
baseline.

**M0 Faceplate sampling [DESIGN].** BD-282 uses the shipped BD-045/046 binaries and BD-097's OPEN-SUB-4
reference-runner manifest. Freeze workload, order, warm-up, cache state, quiet/busy populations and offered
load before measurement. SLO-SUB-06 uses 1,000 fresh CLI processes over bare `fpline`, `explain`,
`anchor show --latest`, `gate list --milestone M0` and `question list`, against a warm daemon.
SLO-SUB-08 uses 100 doctor runs on the M0 fixture with all applicable checks and no replay. Every call must
meet its existing bound. Record the population counts, host and binary digests, full timings and separate
CLI and doctor outcomes. BD-107 cites the two separate records.

- **Open items.** OPEN-SUB-4 (the reference host every SLO and TARGET in §39 depends on), OPEN-SUB-13 (the supported
  filesystems, devices and flush modes of the persistence contract) and OPEN-SUB-14 (the backup failure domain and
  key-recovery custody), as §54.4 states them. Deployment support and candidate evidence follow §39.3 and §44.6.
  The owner holds backup key recovery; a missing key yields
  `partial` and names the failed class.

### 39.13 Backup, restore and replay horizons

Single-writer correctness, content addressing and external timestamps do not preserve bytes after the host or its
storage is lost. An external digest proves that a supplied artifact matches a commitment. It cannot rebuild missing
bytes, schema meanings, model cards or an execution environment. This section gives retention, reader versions and the
retained binary one shared replay horizon [DESIGN].

**Replay classes.** Each claim class declares, in `registries/replay_classes.toml`, the class it promises and for how
long. A certificate, packet or anchor past its horizon renders the class it can still meet, never "replayable"
(INV-SUB-38).

| Class | What it shows | What it needs, beyond the class above it | Default horizon |
|---|---|---|---|
| `integrity` | Every retained object matches its digest, the anchors and the external receipts | Bytes, anchors, MMR peaks, external receipts | While an anchor references the bytes, which are never collected (§39.4) |
| `decode` | Each record decodes to its typed meaning | The decoder for its format version (N and N−1 live, older ones archived as decoder binaries) and the registries at their epochs | The same as `integrity`, because the decoders are kept |
| `reproduce` | A recorded output (a tariff calculation, a close, a scorecard) re-derives from its recorded inputs; Exact outputs re-derive bit for bit | K and E code at the recorded rev, `det` version, tolerance, `NEWTON-*` and `EQSET-*` rows | The claim class's registered horizon |
| `reexecute` | The original numerical process reruns, for example a deterministic episode under PO-TRENCH-6 | The pinned binary, stack lock, toolchain, determinism lane and licensed artifacts | 24 months (§40.4). A claim class promising longer keeps its execution closure for that period, or its status falls to the class it can still meet |

Archival source retention is never presented as indefinite executable reproducibility.

**Evidence recovery bundle (`erb_`, FMT-ERB-1).** This is a sealed cut's closure manifest. It holds the anchor, every
reachable CAS object, the registries and their epochs, the decoders or migration chain for every reachable format
version, the source and source-build artifacts, the stack lock, the numerical policy, the toolchain, the calendars
and TZ snapshot, and the licensed dependencies that the declared replay class needs. Anything it cannot hold, it
records as absent. A bundle is a derived object at the join of its contents' lanes (INV-OT-04), so a bundle store is
never an index across a wall. Encrypted private evidence carries key-recovery material under the owner's custody
(OPEN-SUB-14).

**Backups.** Immutable backups are built from sealed segments and CAS objects and copied to a separate failure domain:
another device and host. This needs no second live writer and no consensus, so D-29's single-host scope stands
(§39.10). A backup completes only when its bundle verifies at the destination.

**Restore.** `fpline replay restore run <erb-digest>` (admin) installs a bundle onto an empty host without access to
the original machine.
1. It checks the bundle digest and the anchors.
2. It installs the log and CAS.
3. It rebuilds the projections from genesis; it never copies them.
4. It verifies every retained object.
5. It reports, per declared class, `met`, `partial` with the missing items named (for example a licensed artifact
   that is absent), or `not_met`.

A partial recovery is reported as a status, never as "restored". BD-308 owns the M0 implementation of FMT-ERB-1,
`registries/replay_classes.toml`, the replay bundle handlers and the empty-host restore handler. BD-239 and BD-241
exercise the shipped handlers against their registered profiles. The bundle verbs are `replay bundle prepare --anchor
<anc_> --class <class>` (prepare, record → `erb`), `replay bundle verify <erb_>` (compute) and `replay bundle show
<erb_>` (read).

**GATE-RESTORE-01 [TARGET].**
- **M0 stage.** A sealed-cut backup of the M0 `Durable` contexts restores onto an empty host at `integrity` and
  `decode`, with projections rebuilt to GATE-STORE-01's digests and every anchor verified. M0 already registers
  forecasts whose commitments outlive the host.
- **M1 stage.** Restores also reproduce a tariff calculation and a corrected close (a v2 after a PPA) at `reproduce`,
  and a deterministic episode at `reexecute`. A bundle with a licensed artifact removed reports `partial` and names
  it.

## 40. Suite consumption and the stack lock

### 40.1 Purpose and the questions it answers

franken_pipelines stands on sibling repositories that move daily. This section answers: which exact bytes of each
sibling are in this build, which crates may see them, what proves they still behave, and what happens when one breaks?

The governing fact is that one build graph can expose only one asupersync `Cx` type, and the siblings link at least four
incompatible versions (E027) [FACT]. Every consumption decision follows from that.

### 40.2 The stack lock (FMT-LOCK-1)

`franken-stack.lock` (TOML, schema 1) has one row per foundation. Mining keeps the same file
(`franken_mining/franken-stack.lock`, schema 1, @ `1ea859e77`) [FACT]. Fields [DESIGN, after MOR P05 C11]: `id` and
`name`; `posture` (`consume-registry` | `consume-git` | `worker` | `subprocess` | `lift` | `pattern` | `oracle` |
`dont`); `source`, `pin`, the 40-hex `git_rev` and `checksum` (crates.io checksum or binary BLAKE3); `toolchain` and
`features` (default features always off); `confined_to` (the `fpline-*` crates allowed to depend on it, checked against
`cargo metadata`); `closure_paths` (upstream paths whose change triggers re-verification); `admission_gate` and
`receipt` (CAS digest); `drift_gate` and `cadence` (an OB-PIN obligation, §39.7); `fallback` and `kill`; `first_needed`,
`critical_path` and `upstream_asks` (Appendix F ids).

**`xtask check-stack-lock` [DESIGN].** The authored rows are the foundation policy, one per foundation. The
exhaustive package inventory is generated from each milestone profile's `Cargo.lock`, resolved features and target
closure, never kept by hand. CI fails if a package's name, source, rev or checksum differs from that inventory or has
no admission route under a foundation row, if the generated inventory is stale, if a crate outside `confined_to`
depends on a row, if a second package id for any Cx-carrying crate appears, or if the `toolchain` row differs from
`rust-toolchain.toml` (FPLINE-REF-500, 501, 509).

**BuildProfile (`registries/build_profiles.toml`) [DESIGN].** Every gate about the dependency graph is a predicate
over a named profile, not over the workspace union. A profile names:
- its binary targets;
- the features selected per package;
- its target triple and milestone slice;
- the fallbacks in force (KILL-FSQL, the CLI-only TUI, KILL-MCP);
- the process each binary runs as.

BD-004 authors the initial `registries/build_profiles.toml` before BD-022 and BD-238 consume it. BD-097 reads
the manifest digest with the resolved profile evidence. BD-100 runs its rebuild test on each applicable profile.

Cargo resolves a dependency "with the union of all features enabled on" it, and "When building multiple packages in a
workspace (such as with `--workspace` or multiple `-p` flags), the features of the dependencies of all of those
packages are unified" [FACT, Cargo Book, "Dependency Resolution", accessed 2026-11-28]. So each process's binary is
built and inspected in its own cargo invocation. For each invocation, `xtask check-stack-lock` records:
- the resolved feature set of every package;
- each edge's class: normal, build, dev, lab-only or separate process;
- each package's native components (C, assembly, build-script compilation) and its unsafe or FFI boundary.

A profile's evidence is that invocation's resolved closure. The checks also fail on an accidental feature activation
that the profile does not admit, such as ftui's `asupersync-executor` (§40.3).

"0.7.0 is a label, not a code identity" (MOR P05 C3): asupersync's HEAD is 197 commits past the `v0.7.0` tag
(`d6364ac47`) [FACT, @ `9c64d5d89`], so the row pins the crates.io checksum. It does not pin a version range or a
branch. A row never cites a sibling's working tree: frankensim's committed `Cargo.lock` (last changed `d2a4438708`,
2026-11-22) holds one asupersync 0.6.2 (path) and fsqlite 0.5.0, and the two-asupersync lock that B4 row 7 cites exists
only in the shared checkout's uncommitted tree [FACT, re-read; MOR C012].

| Row | Posture and pin [FACT where cited, DESIGN otherwise] | Confined to | Gate | Fallback |
|---|---|---|---|---|
| FD-RUST-00 | Toolchain `nightly-2026-08-31`, the suite toolchain. asupersync `v0.7.0` uses it (`rust-toolchain.toml:7`), and its default features include `nightly-outcome-try` (`Cargo.toml:143`) @ `d6364ac47` | workspace | INT-TOOLCHAIN-01 | — |
| FD-AS-00 | crates.io `=0.7.0`, checksum `dd9be531…7bf2` (`frankensqlite/Cargo.lock:158-161` @ `9433883bb`) | the 8 crates of §40.3 | INT-AS-001, GATE-PIN-BUMP | none; asupersync is the runtime |
| FD-CORE-00 | crates.io `blake3`, built portable (pure Rust), and `libm` only if ADR-SUB at BD-012 picks it over in-house code (§43.4); exact versions and checksums pinned at BD-012, licences admitted by `deny.toml` [DESIGN] | `fpline-core` | GATE-DET-01; the official BLAKE3 test vectors | in-house code |
| FD-FSQL-00 | git rev ≥ `2fd94f0f7` ("deps: align asupersync with the 0.7.0 suite runtime"); fsqlite 0.5.1 (`crates/fsqlite/Cargo.toml:3`); it uses asupersync `0.7.0`, `default-features = false` (`Cargo.toml:216`) | `fpline-projection` | INT-FSQL-01, weekly drift diff | KILL-FSQL (§39.5) |
| FD-FTUI-00 | 0.11.1 (`frankentui/Cargo.toml:28` @ `50f141494`). ftui-runtime's default features are empty. Its optional feature `asupersync-executor = ["dep:asupersync"]` declares asupersync `0.7.0` with no `default-features = false` (`crates/ftui-runtime/Cargo.toml:57,82`), so enabling it would turn on asupersync's default features (§40.3) [FACT, manifest re-read @ `50f141494` 2026-11-28]. The posture is feature off (§40.3) | `fpline-tui` | INT-FTUI-01 (§44.5), including a failing accidental-activation case | CLI only |
| FD-FSIM-00 | 9 leaves by git rev, default features off (§41) | `fpline-materials`, `fpline-thermo`, `fpline-evidence`, `fpline-numerics` | GATE-FSIM-LEAF-01..03, monthly GATE-FSIM-DRIFT | KILL-LEAF (§41.3) |
| FD-FSIM-01 | `matdb-pack` compiler: frankensim's own xtask built by rev with `cargo install --git`, outside the shared checkout (§41.5); a lift only if that spike fails | `xtask` | INT-FSIM-PACK-00, -01 | lift (§41.7) |
| FD-FSIM-02 | frankensim binary as a persistent worker | `fpline-simworker` | frankensim RULE 1.1 budgets | refuse the QoI |
| FD-FSIM-03 | fs-exec-based solvers in satellite `fpline-simbridge` (fs-exec links asupersync by path, `crates/fs-exec/Cargo.toml:26` @ `93cb0d867`) | satellite only | GATE-FSIM-RECONV | not built |
| FD-FSCI-00 | frankenscipy leaves, features off, explicit `SolverPortfolio` per episode (B1 §4) | `fpline-numerics` | GATE-DET-01 | local LU (§43.2) |
| FD-FNX-00 | franken_networkx crates.io 0.4.1, no `asupersync` feature. The released fnx-runtime 0.4.1 caps the optional dependency at `>=0.3.4, <0.7`; the `<0.8` at `crates/fnx-runtime/Cargo.toml:19` @ `16d42659c` is the unreleased HEAD manifest (MOR C099). Results sorted before use, because `MinCostFlowResult.flow` is a HashMap (B1 §4) | `fpline-alignment`, `fpline-hydro` | GATE-DET-01 | own graph code |
| FD-FMCP-00 | fastmcp `=0.14.0` (`fastmcp_rust/Cargo.toml:18`), which pins asupersync `=0.6.2` (`:44`) @ `83e918637`. FA's fa-mcp takes fastmcp-rust `=0.12.0` at rev `1fd4b6c4` (`franken_accounting/Cargo.toml:85` @ `47a8b993e`), which pins `=0.5.0`. Neither is on 0.7.0 (OPEN-DLV-10) | satellite workspace `fpline-mcp` | INT-FMCP-001 | KILL-MCP: hand-written stdio JSON-RPC |
| FD-FSEARCH-00 | `fsfs` binary 1.13.0 (`crates/frankensearch-fsfs/Cargo.toml:3` @ `b2793dd22`), lexical tier only for anything replayed. Library linking is ruled out: frankensearch pins asupersync `0.6.2` (`Cargo.toml:72`) and its lexical crate depends on tantivy | `fpline-retrieve` (subprocess) | INT-FSEARCH-01 | fsqlite FTS5 |
| FD-FA-00 | `fa` and `fad` binaries by git rev. FA pins asupersync `=0.5.0` at git `78b64636e` (`franken_accounting/Cargo.toml:62-64` @ `47a8b993e`), with fgdb and fastmcp-rust on the same 0.5.0 line, so reaching 0.7.0 takes three upstream moves (MOR C108). Subprocess is the posture now; "structural for 24–36 months" is [HYP], re-checked at each FA release | `fpline-fa-bridge` (sans-I/O), `fpline-service` (process) | INT-FA-PL-001 | shadow executor continues (D-30) |
| FD-FGDB-00 | not used | — | — | — |
| FD-MINE-00 | pattern only (not linked; mining pins asupersync `=0.6.2`, `franken_mining/Cargo.toml:77`, and its fsqlite `=0.5.1` move is committed at `021a58e6`, MOR C099) | — | — | — |

### 40.3 asupersync `=0.7.0` and the one-Cx rule

The Cx-holding crates are exactly the D-27 list: `fpline-runtime`, `fpline-ledger`, `fpline-object`,
`fpline-projection`, `fpline-service`, `fpline-lab`, `fpline-tui` and `fpline-cli`.

The one-Cx rule has five clauses (B4 D-2):
1. One approved asupersync package identity in each process graph that uses the runtime, per `BuildProfile` (§40.2).
   Satellites are checked against their own pins and wire contracts.
2. `asupersync::Cx` appears only in the eight crates above.
3. Kernels and engines take explicit `now`, seeds and a `Checkpoint` (`FnMut() -> bool`). `xtask check-cx` rejects any
   other crate that names `Cx`, `Scope`, `Budget` or `asupersync::`.
4. `fs_exec::Cx` appears only in the satellite `fpline-simbridge`.
5. `franken_kernel::Cx` is never used.

**Cx at the edge: sans-I/O adapters [DESIGN].** Harvesting, the FA bridge, the simworker client and search are I/O
subsystems, but they are not in the eight-crate list. Each is a sans-I/O state machine in its own Cx-free crate
(`fpline-harvest`, `fpline-fa-bridge`, `fpline-simworker`, `fpline-retrieve`) that consumes bytes and events and emits
requests ("fetch URL with this politeness row", "spawn `fa post` with these arguments"). `fpline-service` executes them
with asupersync's process, HTTP and TLS facilities. At `d6364ac47`, feature `tls = ["tls-ring"]` and `tls-ring =
["tls-core", "rustls/ring"]`, while `tls-core` is the provider-injection route, TLS "without a crypto provider"
(`asupersync/Cargo.toml:299-301`) [FACT, manifest re-read 2026-11-28]. Why: D-27's list stays at eight however many
sources are added, and lab tests drive each machine through a scripted trace with no runtime. Giving each adapter its
own Cx was rejected: it would put 12 or more crates in every bump, against B4's T-3 threshold of 8.

**The TLS boundary [DESIGN].** `#![forbid(unsafe_code)]` binds the `fpline-*` crates (L-3). It does not claim that the
transitive closure is memory-safe Rust. ring's README says that "Most of the C and assembly language code in ring
comes from BoringSSL" [FACT, github.com/briansmith/ring README, accessed 2026-11-28]. The M0 harvest closure therefore
ships native C and assembly behind rustls, and the generated inventory lists them (§40.2), so the accepted boundary is
stated rather than implied. A provider swap through `tls-core` is an admission of its own, under an ADR. It needs
crypto known-answer vectors, a side-channel posture, support on both determinism platforms and the actual unsafe or
FFI boundary. A provider is never admitted because it is described as Rust (OPEN-SUB-15).

**The TUI feature posture [DESIGN].** ftui's `asupersync-executor` stays off, as Appendix F.8 states. `fpline-tui`
uses ftui-runtime's existing runtime APIs; the feature's manifest comment says it would "Enable Asupersync-backed
blocking task execution behind the existing runtime APIs" [FACT @ `50f141494`]. `fpline-tui` reaches `fplined` through
its own asupersync client, which is why it is one of the D-27 eight.

Enabling the feature needs an ADR. It also needs one of two things:
- an upstream fix that sets `default-features = false` on ftui-runtime's optional asupersync edge (UA-FTUI-01,
  Appendix F.8); or
- acceptance of the resolved feature set and its toolchain consequence.

The consequence is real. asupersync's defaults at `d6364ac47` include `nightly-outcome-try` [FACT, the same
manifest], so the TUI profile, and any invocation that unifies with it, would lose a stable-toolchain route
(OPEN-SUB-5). INT-FTUI-01 tests the selected profile and fails on an accidental activation.

**INT-AS-001** (§52.4 owns the gate) is checked per `BuildProfile` and per process by `xtask int-as`, after mining's
`crates/xtask/src/int_as.rs` @ `1ea859e77` [FACT for the precedent]:
- (a) exactly one approved asupersync package identity, from crates.io with the lock's checksum, in each process
  that uses the runtime;
- (b) at most one approved fsqlite and at most one approved fnx identity where present. Each is present only where a
  shipped feature of that profile consumes it, and absent in a no-fsqlite (KILL-FSQL) or pre-fnx profile;
- (c) no `tokio`, `hyper`, `reqwest`, `axum`, `rusqlite`, `sqlx`, `async-std` or `smol` in any production normal or build
  closure of the profile, on both determinism platforms (§43.6). Lab-only and separate-process tools are checked
  under their own profiles;
- (d) `xtask check-cx` is clean.

The matrix covers M0, M0 with the KILL-FSQL projection fallback, M1 CLI-only, M3 with admitted fnx, and each
satellite against its own contract. A duplicated asupersync identity in one runtime process fails. So does an
accidentally linked forbidden runtime. A lawful absence passes. BD-238 resolves only profiles declared by BD-004
for that slice, and its receipt identifies the exact manifest supplied to BD-097.

**Satellite workspaces [DESIGN, B4 D-3].**

| Satellite | Why it is separate | Its foundations | Talks to the main graph through |
|---|---|---|---|
| `fpline-mcp` | fastmcp pins asupersync 0.6.2 | fastmcp `=0.14.0` | the `fplined` socket, FMT-ENV-1 envelopes |
| `fpline-fa-conformance` | Runs FA's conformance kit against the bridge | FA's own workspace pins | subprocess and fixtures |
| `fpline-simbridge` | fs-exec links asupersync by path | frankensim at the pinned rev | JSON lines (§41.8) |

Satellites link only `fpline-registry`, `fpline-envelope` and `fpline-formats`. These are Cx-free and dependency-free
beyond serde (for the envelope) and std. A schema mismatch between a satellite and `fplined` refuses with FPLINE-REF-508
at connect time, never mid-call.

### 40.4 The pin-bump procedure (GATE-PIN-BUMP)

1. **Open a bump bead** naming the rows. Rows coupled through Cx move together: FD-AS-00 and FD-FSQL-00, plus
   FD-FTUI-00 only in a profile that admits ftui's `asupersync-executor` (§40.3). They move only when each has a rev
   on the new asupersync release (MOR P05). A bump that would split them is refused
   (FPLINE-REF-501).
2. **Diff the closure.** `git diff --stat old..new -- <closure_paths>` per row goes into the receipt. An empty diff with
   a changed rev is a re-pin, not a bump.
3. **Static checks.** `xtask check-stack-lock`, `xtask check-cx`, `xtask int-as`, `cargo deny` (§45.6).
4. **Behaviour checks.** Lab seeds 0..999 for every protocol suite; the golden-receipt set (KA- answers, Ratebase
   reproductions, FA shadow receipts); bitwise replay of the reference episodes (B4 T-1); GATE-FSIM-LEAF for leaf rows.
   A changed digest blocks the bump unless an ADR classifies the change (for example "fs-thermochem fixed a mixing rule;
   KA-FLU-04 tolerance unchanged").
5. **Record the cost.** Agent-hours and crates touched go in the receipt. The T-3 drill at month 1 must show ≤ 1
   agent-day and ≤ 8 crates (SLO-SUB-04). Above that, the Cx set shrinks before the next bump. Above 3 agent-days, the
   review is a KILL-AS review: freeze on the current pin and file upstream asks.
6. **Commit the lock and receipts.** Certificates after the bump carry the new `stack_lock_digest`. Anchors before it
   remain verifiable with the old binary, which is kept as a CAS object for the `reexecute` horizon: 24 months by
   default [DESIGN]. Past it, they stay verifiable at `integrity` and `decode`. A claim class that promises longer
   re-execution keeps its whole execution closure for that period (§39.13).

**Cadence [DESIGN].** asupersync monthly or on need; the fsqlite drift diff weekly; GATE-FSIM-DRIFT monthly; FA at each
FA release. D-27 expects about 19–26 Cx-breaking bumps; at ≤ 1 agent-day each that is ≤ 26 agent-days, which the plan
accepts in exchange for a single runtime.

### 40.5 Invariants, refusals, SLOs and the agent surface

- **INV-SUB-15.** Every non-`fpline-*` package has an exact entry in the generated inventory of its resolved profile
  and an admission route through a foundation row; foundation rows carry the authored scope and behavioural evidence.
- **INV-SUB-16.** One approved asupersync package identity per runtime process graph of each `BuildProfile`; Cx only
  in the eight D-27 crates; sans-I/O adapters elsewhere.
- **INV-SUB-17.** Certificates and anchors carry `stack_lock_digest`. A foundation row past its cadence makes them
  `stale_foundation` until re-verified (§0.7 rule 5).
- **INV-SUB-18.** Satellites never link the main graph; they exchange FMT-ENV-1 envelopes over a process boundary.

- **Refusals (exit 8 unless noted).** FPLINE-REF-500 stack-lock mismatch (missing row, rev or checksum); 501 second
  asupersync package identity in one runtime process graph, or a split Cx-coupled bump; 502 Cx named outside the
  confined crates (CI only); 507 foundation row stale (exit 0 with a warning, or 8 when a gate requires freshness); 508 satellite envelope schema mismatch; 509
  ToolchainMismatch, the toolchain differs from FD-RUST-00. SLO-SUB-04 and 05 are in §39.12.
- **FA cadence (D-30).** R5 §C.5 fits the n-th FA post at t(n) = 0.118 s + 1.07 ms · n on a debug build, so N posts take
  T(N) ≈ 0.118 N + 0.000535 N² s, which reaches 1 h near N ≈ 2,486 [computed]. That is the origin of B7 D-30's
  operational cap of about 2,500 supported FA entries per certified episode [HYP: a debug-build measurement, MOR C010],
  and why episodes post period summaries. A release-build fit at M2 re-derives the cap (OPEN-SUB-10); until then it is
  implemented as written.

- **Agent surface.** `fpline stack show [--row FD-…] --json` lists rows with rev, gate, cadence and staleness; `fpline
  stack verify` runs the static checks per row; doctor has a stack section (§44.6). Agents never edit the lock.
- **Gym hooks.** None inside episodes. Every episode bundle carries the stack-lock digest, and scores are compared
  across digests only after the replay lane re-runs both (Part IV).
- **Milestones.** FD-RUST, FD-AS and FD-FSQL at M0; the FD-FA shadow executor is optional at M0 and required at M1 (§25.15); the real `fad`/`fa --json` bridge at
  M2–M3 (D-30); FD-FTUI, FD-FMCP and FD-FSEARCH at M1; FD-FSIM-00 and 01 at M3 (D-12); FD-FSIM-02 at M3–M4; 03 ≥ M4.
- **Open items.** OPEN-SUB-5 (asupersync on stable Rust; if it builds, CI proves K/E stable-only) and OPEN-SUB-15
  (the TLS boundary: accept ring's admitted native code, or qualify a provider route through `tls-core`), as §54.4
  states them.

## 41. frankensim: consumption, lifts, and contribution back

### 41.1 Purpose and the questions it answers

frankensim holds the suite's physics, materials and evidence machinery, and most of it is asupersync-free. This section
answers four questions. Which frankensim code is in a franken_pipelines build, and how is that proven safe at each bump?
Where does new pipeline physics get written, and how does it reach frankensim? What happens when consuming a leaf fails?
When does a heavy computation leave the process?

Under D-12 nothing here is on the M0–M2 critical path, and M0–M2 carry no frankensim code, linked or copied: hash and
`det` use the independent implementations in §41.7. The first FD-FSIM row is needed at M3 (SYS-HYD-1 network physics and the
fs-thermochem adapter); the clean-room `fpline-eos` port ships at M1 with no frankensim edge [DESIGN].

### 41.2 The leaf set and GATE-FSIM-LEAF

Closures were computed over normal, non-optional path dependencies (including target tables) with a stdlib TOML walk of
the manifests @ `93cb0d867`, on 2026-11-27 [FACT]. Every leaf closure has no external crates and no paths outside the
repository, and no leaf declares a `default` feature. Commit counts are `git log --since=2026-10-28 -- <crate>`.

| Leaf | Closure size (incl. itself) | fs-qty (nightly) in closure | Commits since 2026-10-28 | Adapter crate | Pipeline use |
|---|---:|---|---:|---|---|
| fs-matdb | 7 | yes | 11 | `fpline-materials` | Steel, coating, soil and fluid cards; packs |
| fs-thermochem | 8 | yes | ≈200 | `fpline-thermo` | PR fluid cards, caloric properties, mixing rules (uses `fs_math::det`, `src/eos/peng_robinson.rs:12`) |
| fs-evidence | 4 | yes | 0 | `fpline-evidence` | Three-colour evidence types (E022) |
| fs-eproc | 2 | no | 0 | `fpline-evidence` | Anytime-valid e-processes for drift and LAUF alarms |
| fs-voi | 6 | yes | 2 | `fpline-evidence` | VOI for Manifold (§26) |
| fs-robust | 5 | yes | 0 | `fpline-evidence` | Outlier-resistant estimators for meter-bias posteriors |
| fs-sparse | 1 | no | 12 | `fpline-numerics` | Symmetric LDLᵀ + AMD (`src/direct.rs:1`); ILU(0)/IC(0) |
| fs-surrogate | 1 | no | 5 | `fpline-numerics` | Surrogate rungs (never authority, KILL-SURR-AUTH) |
| fs-ladder | 6 | yes | 0 | `fpline-numerics` | `FidelityGraph` (`src/graph.rs:721`), `cheapest_adequate` (`:1099`) for D-16 rung routing |

fs-thermochem is the fastest-moving leaf (about 200 commits in 30 days) [FACT], so its drift cadence is weekly, not
monthly [DESIGN].

- **GATE-FSIM-LEAF-01 (admission).** The closure, computed from `cargo metadata` at the new rev, has no asupersync, no
  fs-exec and no out-of-repo path. It builds on the FD-RUST-00 toolchain (INT-TOOLCHAIN-01; frankensim itself uses
  `nightly-2026-07-06`, `rust-toolchain.toml:15`), with default features off. Its first run is B4 T-1's downstream
  spike, a bounded parallel M0–M1 track due at the end of M1, before the M3 design freeze; on failure or a missed
  deadline the cause is recorded and KILL-LEAF's ladder applies (B7 D-28).
- **GATE-FSIM-LEAF-02 (behaviour).** The adapter's golden set reproduces bit for bit, or within its registered tolerance
  for DeterministicPerIsa outputs: KA-FLU fluid-property answers, fs-sparse solves on SYS-HYD-1-derived SPD fixtures
  (GasLib-derived only under owner-approved terms), and fs-ladder routing decisions on the registered QoI contracts.
- **GATE-FSIM-LEAF-03 (contract).** Each consumed leaf's CONTRACT.md determinism class and validity domain are
  unchanged, or the change is acknowledged in an ADR before the bump merges.
- **GATE-FSIM-DRIFT** is a monthly report (weekly for fs-thermochem) of upstream changes to `closure_paths` that are not
  yet consumed. It is a report, not a block.

### 41.3 KILL-LEAF: the fallback ladder

If a leaf fails GATE-FSIM-LEAF-01 at a bump, the steps are tried in order [DESIGN, B4 FD-FSIM-00]: (1) stay on the
previous rev and file an upstream ask; (2) pin the pre-break constellation path; (3) move the adapter into a satellite
workspace on frankensim's own toolchain, exchanging whole-job results as JSON lines (never in-loop calls, §41.8);
(4) lift the needed module with a
`lifts.toml` row (§41.7).

Each step is recorded in the stack lock. KILL-LEAF fires if two consecutive monthly bumps reach step 3 or worse. The
consumption posture for that leaf then becomes `lift` until an upstream fix lands. Step 4 comes last because a lift
forks maintenance; consuming by rev keeps upstream fixes flowing.

### 41.4 Adapters and the SI boundary

The four adapter crates are the only places fs-* types appear (INV-SUB-07). Each converts `fpline-units` quantities to
SI on entry and back on exit, attaching base and basis from the calling Claim (§38.2); wraps upstream refusals in
FPLINE-REF-503 with the upstream code in `data.upstream`; and maps frankensim's three-colour evidence (Verified,
Validated, Estimated) onto the Plumb classes without laundering (E022; §7), so an `Estimated` result never leaves as
`Measured` or `Derived`.

### 41.5 fs-matdb cards and the pack compiler

- **Cards [FACT].** frankensim cards are TSV directories (`manifest.tsv`, `properties.tsv`) under `data/matdb/seed-v1/`,
  which holds 926 cards @ `93cb0d867`. A name search finds no API 5L line-pipe steel, no FBE or three-layer coating and
  no pipeline backfill soil among them [FACT, file listing]. That gap is the donation lane's first tranche.
- **Packs.** Packs are compiled by `xtask matdb-pack` (`xtask/src/matdb_pack.rs`, 8,951 lines, compiler IDs v1–v9 from
  `:80`, `MATDB_PACK_COMPILER_SEMANTICS_VERSION = 13` at `:107`) [FACT]. The compiler lives in frankensim's xtask, not a
  leaf; upstream ask C7 moves it into an asupersync-free library, `fs-matdb-compile`, and the lift below then retires.
- **Interim [DESIGN, MOR C105].** Step 1, INT-FSIM-PACK-00: `cargo install --git <frankensim> --rev <pin> xtask` into a
  private root outside the shared checkout. xtask's normal closure is 12 asupersync-free nodes with no out-of-repo
  paths, and Cargo loads a git source whose other members have unresolvable paths [FACT, C105 probe]. If it builds,
  FD-FSIM-01 pins the binary's BLAKE3 and nothing is forked; it inherits the leaf closure's toolchain risk (fs-blake3,
  -evidence, -matdb, -obs, -qty, -govern, -tropical, -vvreg; INT-TOOLCHAIN-01). Step 2, only if step 1 fails:
  `fpline-matdb-pack` lifts the compiler with a `lifts.toml` row, and INT-FSIM-PACK-01 requires the same pack BLAKE3 as
  upstream's binary for the same card rev and semantics version. Either way a mismatch is FPLINE-REF-504 and blocks the
  pack, and no pack is built in the shared checkout.
- **Local corpus.** `data/matdb/fpline-v1/` holds pipeline cards in the upstream TSV schema, each with its source (API
  5L edition, coating datasheet, soil survey) and licence row. E024 records that mining's JSON export (its seed is 44
  `MINING_*.md` files plus 18 card folders) is not byte-compatible with frankensim packs, so this lane writes TSV only.

### 41.6 The donation lane

New pipeline physics is incubated in franken_pipelines in frankensim conventions, and then offered upstream as
asupersync-free leaf crates (D-28).

| Incubation crate | Content | Upstream name (proposed) | Oracle and gate | First |
|---|---|---|---|---|
| `fpline-eos` | GERG-2008 (Kunz and Wagner, 2012; the basis of ISO 20765-2 and AGA Report No. 8 Part 2) and AGA-8 DETAIL, ported clean-room only from NIST's public-domain C, Fortran and VB sources; the unlicensed contributed Rust directory is never ported (OPEN-FLU-2) | `fs-gerg` | GATE-EOS-NIST [TARGET; B7 FINAL D-18]: on the pinned mixture, state and unit mapping, relative error ≤ 1 × 10⁻⁸ at every nonzero published NIST comparison point; exact-zero reference values are checked explicitly under the numerical convention recorded before the run. Reference parity is kept apart from qualifying an application domain | M1 port; gate by M3 |
| `fpline-integrity` | ASME B31G and modified B31G / RSTRENG effective-area remaining strength (KA-HOOP-01..04); dent and interacting-threat screens are excluded (gym only, D-33) | `fs-pipe-corrosion` | Published worked examples; FEM cross-check through the simworker (§41.8) from M4 | M1 cards |
| `fpline-hydro` (solver core) | The implicit isothermal and thermal gas network solver (§13, §43.2). Shared liquid interchange follows §42.3 | `fs-gasnet` | GATE-PHYS-VER: manufactured solutions (SYS-HYD-1), mass conservation ≤ 10⁻¹² relative per step. GasLib-134/582 are supplemental under owner-approved terms and do not gate M3 | M3 (local preparation); submission after M4 acceptance, subject to approval |
| card tranche T1 | API 5L grades as cards with SMYS and SMTS from the standard; FBE, 3LPE and coal-tar coatings; backfill soils for thermal conductivity | fs-matdb `seed-v1` | KA-MAT cards reproduce their sources; licence row per source | M3 |
| card tranche T2 | Model-specific parameter families, never one shared k_ij meaning. There are four: PR mixing cards (kᵢⱼ of §12.4's attraction rule); GERG-2008 reducing-function cards (β_v,ij, γ_v,ij, β_T,ij, γ_T,ij); GERG departure-function definitions (Fᵢⱼ and their coefficient arrays); and pure-component coefficient cards. Each card binds its EOS family and version, its component ordering, its symmetry or reciprocal rule, its validity and its provenance. For GERG the rule is β_ji = 1/β_ij with γ unchanged, so reusing β_ij for the swapped order is wrong whenever β ≠ 1 [FACT, algebra on §12.4's reducing function; `planning/review/R5-sims/P5/p09_gerg_reciprocal.py`]. The families share only a mixture-pair id (UA-FSIM-05) | fs-matdb | PR cards reproduce their sources. GERG cards reproduce the pinned NIST oracle on binary-mixture and component-permutation fixtures, including pairs with nonzero departure terms and pairs whose reducing parameters differ from 1. A PR pair card offered as a GERG card refuses at pack admission | M3 |

**The leaf contract (UA-FSIM-02) [DESIGN].** A donated crate has no asupersync or fs-exec in its closure and no default
features; is stable-buildable, or nightly only through fs-qty; carries a ten-section CONTRACT.md (§0.2); states its
determinism class (§43.1); ships KA tests against named external oracles; and carries TSV cards with provenance.

**Procedure and KILL-DONATE [DESIGN].** Incubate until the contract and gates pass. OPEN-SUB-6 governs the
owner-approved channel, and OPEN-FSIM-LICENSE governs any covered use. Pending applicable approval, retain the
qualified local implementation with no submission. BD-363 prepares the `fs-gasnet` offer after local M3
qualification and owns the first submission after M4 acceptance and recorded owner approval, with the
UA-FSIM-02 and GATE-PHYS-VER receipts. BD-230 follows the upstream disposition.

Each donation has its own registered KILL-DONATE stage (§52.3). An unopened or denied lane records the local
fallback without starting the clock. The opening receipt fixes the donation, candidate
revision, leaf qualification, approval, PR identity and opening instant. An immutable expiry witness binds that
receipt and its 90-day deadline. If the stage is still pending before that deadline, BD-230 and BD-231 record
`pending` with the qualified local implementation. On merge, add the qualified FD-FSIM-00 leaf row and retire the
local copy in the same bump (deletion needs the owner's explicit approval). If upstream asks for an incompatible
design or the deadline expires unmerged, record the KILL-DONATE disposition with the local fallback shipped and
a `lifts.toml`-style `[[analogue]]` row naming the nearest upstream code. The choice
"write it in frankensim first" was rejected: it would put frankensim review on the M3 critical path. The choice "write
it franken_pipelines-style and never donate" was rejected because mining and refining need the same EOS and corrosion
code (R1 §E).

### 41.7 Lifts and `registries/lifts.toml`

The schema is copied from mining (`franken_mining/registries/lifts.toml:1-29` @ `1ea859e77`, schema_version 2) [FACT]. A
`[[lift]]` row has `source`, the 40-hex `commit`, `sha256_at_lift`, `licence`, `target` and `guard_test`; the target
file's first line is `//! Provenance: frankensim <source> @ <commit>; licence <licence>; Changes: …; Left out: …`; an
`[[analogue]]` row marks original code with an upstream counterpart to watch; `xtask check-lifts` verifies all of it.
Mining currently has 14 lift rows [FACT], among them `fs-math/src/det.rs` and `fs-blake3/src/lib.rs`
(`franken_mining/registries/lifts.toml:17-23` and `:25-31` @ `1ea859e77`) [FACT, re-read 2026-11-28]. This plan does
not follow that precedent for M0, because FINAL D-12 keeps frankensim code out of M0–M2.

| Candidate | Why it is lifted, not consumed | Retires when |
|---|---|---|
| `fs-blake3/src/lib.rs` → `fpline-core::hash` | Not lifted; rider-free crate used: crates.io `blake3`, built portable (§39.4, FD-CORE-00) [DESIGN] | Nothing to retire. At M3, a switch to `fs-blake3` needs a 10⁴-input golden test with identical digests |
| `fs-math/src/det.rs` → `fpline-core::det` | Not lifted; rider-free crate used: a pinned `libm` wrapped by `det`, or in-house code, as ADR-SUB at BD-012 decides (§43.4) [DESIGN] | Nothing to retire. At M3, a switch to `fs-math::det` changes K and E outputs, so it needs an ADR and re-baselined goldens |
| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` (only if INT-FSIM-PACK-00 fails) | The compiler is not in a leaf | `fs-matdb-compile` lands (ask C7) |

The hash and `det` rows get no `lifts.toml` row (L-6). A lifted file carries frankensim's licence with the rider
(E034). The owner decides under OPEN-001 (§54.2), and §45.7 records the RISK and the closure inspection.

**GATE-FSIM-RECONV [DESIGN].** The oracle is FrankenMining's gate in §27.1 of
`COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md` [FACT; local snapshot read 2026-11-29, SHA-256
`63a4a6e3bd8cc08e12314304ea70f0bc1741a3bee42895d6904986ba4f6af214`]. Archive the pinned text with the receipt.
For FD-FSIM-03, require all four on the same pinned candidate: (1) frankensim's exact asupersync source revision
matches the suite pin's source revision (§40.2), (2) the consumed crates check clean at that commit, (3) their
toolchain matches the suite toolchain, and (4) a separate-clone spike resolves exactly one asupersync package
identity in its candidate process graph. Record the revision, toolchain, build output and resolved closure.
At M4 earliest this is a trigger for the satellite only, with local or lifted coverage until the candidate
qualifies. The applicable D-28 receipt, performance and OPEN-FSIM-LICENSE requirements still apply to the
satellite. The main-workspace graph excludes FD-FSIM-03.

### 41.8 The simworker: heavy computation out of process

`fpline-service` runs a pinned frankensim binary (FD-FSIM-02) as a persistent child, and the sans-I/O crate
`fpline-simworker` holds the protocol. The protocol is JSON lines over stdio (FMT-SIMJOB-1) [DESIGN]:

| Message | Fields |
|---|---|
| `job` | `job_id`, `kind` (`dent_fea`, `corrosion_fea`, `soil_pipe`, `thermal_burial`, `acoustic_window`), `inputs_digest` (CAS), `seed`, `budget{mem, cores, wall}`, `frankensim_rev`, `binary_blake3` |
| `progress` | `job_id`, `phase`, `fraction` |
| `result` | `job_id`, `status` (`ok`, `refused`, `budget_exceeded`, `crashed`), `outputs_digest`, `certificate`, `evidence_class`, `upstream_refusal?` |

- **Budgets** are frankensim's RULE 1.1 defaults: 16 GiB, 8 cores, 1 h (E022). Exceeding them is FPLINE-REF-506, and no
  partial result is published. Results are cached in CAS by `(kind, inputs_digest, seed, rev, binary)`.
- **Evidence ceiling.** Results are `ModelledUncalibrated` unless the job kind has a validation record. They feed Girth
  evidence (§21) and gym truth generation, and never an authority fact or a hard-false flag (D-01).

| Rule [DESIGN] | Content |
|---|---|
| **Why a process boundary: reproducibility, not impossibility** (MOR C013) | FEM pulls fs-exec, which declares asupersync by an out-of-repo path. Direct consumption works: franken_robotics uses path dependencies on the shared checkout plus `[patch.crates-io] asupersync = { path = "../asupersync" }`, and its lock holds one asupersync 0.7.0 (path) and 111 fs-* packages, fs-exec among them [FACT, re-read]. Its costs are what this plan refuses: an untagged asupersync working-tree rev (robotics is 141 commits past `v0.7.0`), the sibling directory layout reproduced on every build host, a checkout that moves daily (216 commits in the week to 2026-11-28), and a git-rev pin that cannot resolve the out-of-repo path. The worker keeps fs-exec out of the main graph, and its crash cannot tear the authority log. "Skip FEM" was rejected because B31G cross-checks and dent-strain screens need it (B6) |
| **Whole jobs only** (D-28) | No RPC inside a coupled Newton iteration. A later coupled candidate needs same-host typed receipt parity with a qualified direct consumer and both D-28 limits [TARGET]: IPC adds ≤ 10% to matched direct wall time and takes ≤ 10% of the candidate's qualified end-to-end wall time. The tested thermochemistry architecture's measured per-exchange latency already fails that, and its refutation stands |
| **World-step memoization** (IW-15, adopted conditionally) | A content-addressed step cache only inside `fpline-scored`, keyed by the hash of the canonical full solver request: member, seed-stream positions and RNG event keys, physical-state digest, physical-input digest after the delegated controllers act, the event interval and schedule, rung, routing and mesh configuration, EOS and material-pack digests, Δt, retry state where it affects the answer, numeric environment, code rev and stack lock. Commercial state stays out of the key. It needs C1 same-ISA bitwise determinism and refuses reuse across ISAs. Nothing flows between arms except through the cache's pure function, and the cache never reaches an agent. Confirmation lanes quantise StepResult release in wall time, and hit and miss paths, including a miss that overruns its bucket, are timed at the agent-facing boundary under the seal gate. GATE-GYM-MEMO-01 (M3): cached runs against the uncached reference over 1,000 episodes, with paired cases that differ only in event timing or solver configuration, give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence, recording hit rate and core-hours saved; the ≥ 3× saving with four or more scripted nulls is [HYP] until measured on the timed qualified workload |

### 41.9 The long-term picture: a pipeline domain inside frankensim

[TARGET, M6 and beyond] frankensim holds a pipeline domain (`fs-gerg`, `fs-gasnet`, `fs-pipe-corrosion`, the card
tranches) under its doctrine, consumed back by rev; franken_pipelines keeps what is specific to companies (Tariff,
Gasday, Ledger, Hydrotest, Stamp). Progress is measured by donations merged, local LOC retired and lift rows removed.

### 41.10 Invariants, refusals, hooks, tests and milestones

- **INV-SUB-19.** fs-* types appear only in the four adapters and the satellite; SI at the boundary.
- **INV-SUB-20.** No consumed leaf closure contains asupersync, fs-exec or an out-of-repo path.
- **INV-SUB-21.** Simworker results never become authority or set a hard-false flag, and are all-or-nothing.
- **INV-SUB-22.** Every lifted file has a `lifts.toml` row, a provenance header and a guard test.
- **Refusals.** FPLINE-REF-503 leaf gate or adapter failure (exit 8); 504 pack digest mismatch (8); 506 simworker budget
  exceeded or crash (4); 533 LiftDrift, where the sha256 at lift no longer matches (8).
- **Agent surface.** `fpline sim job run|status|show --json` (compute in every mode; jobs are not effects); `fpline
  assay card get <id>`; `fpline stack show --row FD-FSIM-00`.
- **Gym hooks.** Hydrotest uses the simworker offline for per-defect sealed truth (dent strain, burst pressure). The
  agent observes ILI calls and dig results only and is scored against that truth (D-33), pinned to the stack lock.
- **Public-data hooks.** Card tranche T1 sources are public standards metadata and datasheets. PHMSA incident causes
  (Part VI) calibrate which simworker job kinds matter.
- **Separate evidence stages [DESIGN].** At M3 planning, BD-206 assigns the Assay thermo child
  `KA-FLU-04/M3/pr-thermo`, and BD-207 assigns the pack child `GATE-PACK-01/M3/two-host-pack`. The authorized
  contribution lane records `GATE-UPSTREAM-01/M3/contribution-probe` and `KILL-DONATE/M3/probe-disposition`
  apart from pack qualification. Under OPEN-SUB-6 the default is local incubation. The §41.7 lift owner
  (BD-205) produces `GATE-FSIM-DRIFT/standing/report` monthly (weekly for fs-thermochem) and evaluates
  `GATE-FSIM-RECONV/standing/trigger` at stack-lock bumps from M4. These stages are outside M3 acceptance (§52.3).
- **Milestones.** M0: no lift. Hash uses crates.io `blake3`, and `det` uses pinned `libm` or in-house code (§41.7). M1: the `fpline-eos` port and the `fpline-integrity`
  cards. M3: FD-FSIM-00 leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike (or lift), GATE-GYM-MEMO-01.
  M4: simworker. M5: the integrity FEM cross-checks for the evidence map. M6: first donations merged [TARGET].
- **Open items.** OPEN-SUB-6 (the leaf contract and donation window, UA-FSIM-02) and OPEN-SUB-7 (fs-qty on the suite
  nightly; no cargo build was run while drafting, and INT-TOOLCHAIN-01 settles it at M3), as §54.4 states them.

## 42. Workspace, crate map and budgets

### 42.1 Purpose and naming

This section answers "which crate owns this code, what may it depend on, and how big may it get?"

**Naming (D-32).**
- Crates use the prefix `fpline-`, and every crate sets `publish = false`, as mining's 46 do. Binaries are `fpline`
  (robot CLI), `fplined` (daemon), `fpline-mcp`, `fpline-tui` and `fpline-scored` (the scorer daemon, D-20). Environment
  variables are `FPLINE_*`; the format magic is `FPLN`.
- **The accounting subsystem is "Ledger" in S2, but its crate is `fpline-books` [DESIGN].** `fpline-ledger` is D-27's
  Trench authority-log crate, and one name cannot serve both. Mining's Bullion/`fmine-ledger` split shows how often
  agents confuse these two. Where the subsystem name and crate name differ, `xtask check-names` (part of GATE-NAME-01)
  keeps a crosswalk. The CLI noun is `books` and the Trench log noun is `log`; `ledger` is no CLI noun.
- **One map, 75 crates (§42.3).** The crosswalk also carries the 21 draft synonyms, which never become crates. P2:
  `fpline-claim::envelope`→`-envelope`, `-effect`→`-automata`, `-calib`→`-forecast`, `-linepack`→`-hydro`,
  `-verify`→`-gym-verify`. P3a: `-lrs`, `-net`→`-alignment`; `-meter`→`-prover`; `-parcel`, `-station`→`-hydro`;
  `-fidelity`→`-numerics`. P3d: `-acct-pack`, `-metrics`→`-books`; `-acct-outbox`, `-acct-shadow`→`-fa-bridge`;
  `-capital`→`-openseason`. P6: `-survey-core`, `-survey-harvest`→`-harvest`; `-survey-xwalk`→`-crosswalk`;
  `-survey-synth`→`-synth`; `-survey-calib` is the `calib` module of the Survey core crate, `fpline-harvest`
  (ADR-LEAD-02). IW-12's lint is `fpline-registry::wording`, not a 76th crate. `fpline-v1`
  (a matdb data directory), `fpline-scored` (a binary) and `fpline-gym` (a glob) are not crates.

### 42.2 Layers and rules

| Layer | Holds | May depend on | Cx |
|---|---|---|---|
| S0 | Durable formats, units, money, time, CRS, registries, envelope, core | S0, std. serde in `fpline-envelope` only; FD-CORE-00's crates in `fpline-core` only | no |
| R | Runtime, authority log, CAS, projections | S0, R, asupersync, fsqlite | yes |
| K | Domain kernels: laws, screens, ledgers of belief | S0, K, the four leaf adapters | no. Explicit `now`, seeds and `Checkpoint` |
| E | Engines: seeded generators and solvers, single-threaded per episode (§43.3) | S0, K, E | no |
| V | Sans-I/O adapters: harvesters, parsers, FA bridge, simworker protocol, search | S0, K, and the V-to-V filing parser edges of §42.3 | no |
| H | `fpline-service`: binaries `fplined` and `fpline-scored` | everything below | yes |
| U | `fpline-verbs`, `fpline-cli`, `fpline-tui` | S0, R, verbs. They reach H over its socket only | cli and tui yes |
| T | Lab, Coupon, xtask, replay verifier, pack compiler | anything; dev-only | lab yes |

**`fpline-scored` is a feature-gated binary of `fpline-service` [DESIGN].** The `role-scorer` feature links only the
scorer's region tree, `fpline-gym-scored` (pure scoring logic) and the seal-custody socket. That keeps the scorer's
linked code small and D-27 at eight Cx crates; a separate scorer crate with its own Cx would be a ninth (OPEN-SUB-8).
A Cargo feature is not an isolation boundary. Features apply to a package, not to one binary, and Cargo unifies them
across every package in one invocation (§40.2). So `fplined` and `fpline-scored` are built in separate invocations
under their own `BuildProfile`s, and `xtask check-layers` inspects each binary's resolved closure. The isolation
itself is the process and its OS user (D-20, D-32).
In the same way, `fpline-service` and `fpline-coupon` reach a later milestone's crates only through additive features
named for that milestone's profile, so each profile's resolved graph, M0–M2 included, builds and runs through
GATE-SCOPE-01 without later integrations (§42.4).

**Rules, checked by `xtask check-layers` [DESIGN, after MP §28 L-1..L-7]:**
- **L-1.** Dependencies follow the table, and every edge is acyclic. No upward edge, and no same-layer edge except
  those the table lists. `xtask check-layers` verifies the resolved graph of each `BuildProfile` invocation
  (§40.2), with features as that invocation resolves them, not only the declared graph. [DESIGN] §42.3's "Depends on"
  column is the allow-list for each resolved graph, its wildcard cells included, and each boundary contract's "no
  crate edge" (§42.3) and GATE-CORE-14's closure exclusion (P2 §6.11) is a deny row checked on the same graph
  (BD-003). The shared identity and
  digest value types (`WorldId`,
  `EffectDigest`) live in `fpline-core`, so `fpline-claim` never imports `fpline-authz`, which depends on it; signer
  state and sealed scenario identifiers stay in their owning services. S0 formats depend only on S0 types and
  typed references, and each owner validates and encodes its K or E records into them.
- **L-2.** Cx only in the D-27 crates (INV-SUB-16).
- **L-3.** No `#![feature]` and no `unsafe` (`#![forbid(unsafe_code)]`) in any `fpline-*` crate, except by an ADR
  naming the function and its proof test. Third-party native and unsafe code is inventoried per `BuildProfile`, not
  forbidden by this rule (§40.2, and §40.3's TLS boundary).
- **L-4.** Banned anywhere in the production normal and build closures of every `BuildProfile`: tokio, hyper,
  reqwest, axum, async-std, rusqlite, sqlx, arrow, parquet, polars, petgraph, ort, fastembed, tantivy and HiGHS;
  chrono or time as direct dependencies; `rand` (one Philox stream, §43.4); `rayon` in K and E. Lab-only and
  separate-process tools are checked under their own profiles, and the rule stays strict for every shipped dependency.
- **L-5.** Every crate has a ten-section CONTRACT.md (§0.2) and a LOC budget row in `registries/budgets.toml`.
- **L-6.** Lifted code has a `lifts.toml` row (INV-SUB-22).
- **L-7.** A crate whose name or subsystem is not in this map needs a BUDGET-AMEND ADR before its first commit.

### 42.3 The crate map

LOC is a TARGET for the crate at M6, counting non-test Rust. **M** is the milestone at which the crate first ships, not
the milestone at which it reaches its budget.

| Crate | Layer | Subsystem | Depends on (main) | kLOC TARGET | M |
|---|---|---|---|---:|---|
| `fpline-core` | S0 | Trench, Plumb (shared `WorldId` and `EffectDigest` value types) | std; `blake3`, and `libm` if chosen (FD-CORE-00, §41.7) | 8 | M0 |
| `fpline-formats` | S0 | Trench | core | 14 | M0 |
| `fpline-units` | S0 | §38 | core, formats (checked FMT-QTY-1 adapter) | 10 | M0 |
| `fpline-money` | S0 | §38, Ledger | units, formats (checked FMT-QTY-1 adapter) | 4 | M0 |
| `fpline-time` | S0 | §9, §38 | core | 7 | M0 |
| `fpline-crs` | S0 | §38, Alignment | units | 8 | M3 |
| `fpline-registry` | S0 | Faceplate, Coupon; shared production gate catalogue and evaluator (§51.10) | formats | 6 | M0 |
| `fpline-envelope` | S0 | Faceplate | registry; serde | 3 | M0 |
| `fpline-runtime` | R | Trench | asupersync =0.7.0; core | 8 | M0 |
| `fpline-ledger` | R | Trench (authority log) | runtime, formats | 12 | M0 |
| `fpline-object` | R | Trench (CAS) | runtime, formats | 7 | M0 |
| `fpline-projection` | R | Trench | runtime, fsqlite rev | 10 | M0 |
| `fpline-claim` | K | Plumb | units, money, time | 14 | M0, including the shared `TransformContract` and calibration transport (§7.4) |
| `fpline-authz` | K | Plumb (§6: principals, `RoleRegistry`, token verification over core's `WorldId` and `EffectDigest`, SoC functions, taint) | claim | 6 | M0 (worlds, principals), M1 (tokens, walls) |
| `fpline-automata` | K | Trench, Plumb | registry | 5 | M0 |
| `fpline-forecast` | K | Plumb, Hydrotest | claim | 9 | M0, with typed forecast registrations and score representations staged per §10.4–§10.5 |
| `fpline-cos` | K | Tariff (CosShadow, D-39; until KA-RB-05's row oracle (the recovered B3 export, else the preregistered official row oracle) and GATE-TRF-COS (≥ 95% of complete records within $1) pass, CosShadow outputs and anything relying on them stay `screen-only` with the gate status, D-11) | claim, money | 9 | M0 |
| `fpline-regscreen` | K | Tariff (Ratebase) | cos, claim | 10 | M0 |
| `fpline-ratebase` | K | Tariff, Manifold (Ratebase) | regscreen, forecast | 8 | M0 |
| `fpline-tariff` | K | Tariff | claim, money, time | 14 | M0 (ceiling slice), M1 |
| `fpline-decide` | K | Manifold | claim, forecast | 10 | M1 |
| `fpline-books` | K | Ledger | money, claim | 8 | M1 (synthetic v0), M2 |
| `fpline-alignment` | K | Alignment | claim, crs | 14 | M3 |
| `fpline-materials` | K | Assay (fs-matdb adapter) | fs-matdb rev | 3 | M3 |
| `fpline-thermo` | K | Assay (fs-thermochem adapter) | fs-thermochem rev | 4 | M3 |
| `fpline-eos` | K | Assay (GERG-2008, AGA-8) | units (suite integration after clean-room attempt) | 9 | M1 (isolated, unqualified clean-room attempt), M3 claim gate |
| `fpline-assay` | K | Assay (gas objects and law resolution, WP-22; liquids, WP-25) | thermo, eos | 7 | M3 |
| `fpline-evidence` | K | Plumb (adapter for fs-evidence, fs-eproc, fs-voi, fs-robust) | fs-* revs | 3 | M3 |
| `fpline-numerics` | K | Linepack (fs-sparse, surrogate, ladder adapter) | fs-* revs, fsci | 9 | M3 |
| `fpline-prover` | K | Prover | claim, eos | 14 | M1 |
| `fpline-hub` | E | Hub | forecast, formats (typed market inputs) | 12 | M1 (`MarketDraw`) |
| `fpline-hydro` | E | Linepack (gas) | numerics, eos, alignment, formats (liquid interchange) | 22 | M3 |
| `fpline-liquids` | E | Linepack (liquids) | numerics, assay, formats (liquid interchange) | 12 | M3 |
| `fpline-surrogate` | E | Linepack (S* rungs) | numerics | 5 | M4 |
| `fpline-gasday` | K | Gasday | claim, time, tariff | 14 | M1 (Timely), M2 |
| `fpline-batch` | K | Batch | claim, tariff; assay from M3 | 12 | M1 (rules) |
| `fpline-firm` | K | Firm | claim, tariff | 12 | M1 (algebra) |
| `fpline-cushion` | E | Cushion | hydro | 6 | M4 |
| `fpline-cryo` | K | Cryo | assay, money | 5 | M4 |
| `fpline-blowdown` | K | Blowdown | claim | 7 | M1 (regime rows) |
| `fpline-openseason` | K | Openseason | decide, cos | 8 | M4 |
| `fpline-dealroom` | K | Dealroom | openseason, books | 6 | M4 (`aqc_` and the diligence twin, GATE-CAPX-02) |
| `fpline-pigtrap` | K | Pigtrap | claim; alignment from M3 | 9 | M1 |
| `fpline-girth` | K | Girth | pigtrap; materials from M3 | 12 | M1, profile M2 |
| `fpline-integrity` | K | Hoop (B31G, RSTRENG) | units, claim; materials from M3 | 5 | M1 (closed-form cards) |
| `fpline-hoop` | E | Hoop | girth, integrity | 12 | M1 (regime rows) |
| `fpline-console` | E | Console (gym only, D-04) | claim; hydro from M3 | 9 | M1 (alarm automaton, gym) |
| `fpline-tailboard` | K | Tailboard | claim | 5 | M1 (reportability automaton) |
| `fpline-stamp` | K | Stamp | claim, ratebase | 10 | M0 (Page 700 re-render) |
| `fpline-harvest` | V | Survey (sans-I/O harvesters) | claim, formats | 16 | M0 |
| `fpline-filing` | V | Survey, Stamp (Ratebase facts) | harvest, xbrl | 18 | M0 |
| `fpline-xbrl` | V | Survey (XBRL, VFP DBF) | core | 9 | M0 |
| `fpline-crosswalk` | V | Survey | claim; alignment from M3 | 9 | M0 (identity slice) |
| `fpline-synth` | E | Survey (synthesis) | claim | 8 | M1 (raking cards) |
| `fpline-fa-bridge` | V | Ledger (outbox, shadow executor) | formats (neutral money-only intent, §25.15); no `fpline-books` edge | 9 | M0 (optional shadow), M1 (internal adapter), M2–M3 (subprocess bridge) |
| `fpline-simworker` | V | Assay, Girth (FMT-SIMJOB-1) | formats | 3 | M4 |
| `fpline-retrieve` | V | Faceplate (fsfs adapter) | formats | 3 | M1 |
| `fpline-gym-contract` | K | Hydrotest | claim, forecast | 5 | M1 |
| `fpline-gym-world` | E | Hydrotest (episode engine, DES clock) | gym-contract, domain K/E | 18 | M1 |
| `fpline-gym-shadow` | E | Hydrotest (ensemble, scenarios) | gym-world, synth | 12 | M2 |
| `fpline-gym-scored` | K | Hydrotest (scorer logic; binary `fpline-scored`, §42.2) | gym-contract, forecast | 7 | M1 |
| `fpline-gym-battery` | E | Hydrotest (null arms, baselines) | gym-world | 6 | M1 (first null arms) |
| `fpline-gym-reallane` | K | Hydrotest (reality lane) | forecast | 5 | M2 |
| `fpline-gym-verify` | T | Hydrotest (replay) | gym-world | 4 | M1 |
| `fpline-service` | H | Trench, Faceplate (fplined) | R; V, E and K behind milestone-profile features (§42.2) | 12 | M0 |
| `fpline-verbs` | U | Faceplate (verb registry) | registry, envelope | 8 | M0 |
| `fpline-cli` | U | Faceplate (fpline) | verbs, runtime | 9 | M0 |
| `fpline-tui` | U | Faceplate (fpline-tui) | verbs, ftui 0.11.1 | 9 | M1 |
| `fpline-lab` | T | Coupon (LabRuntime) | runtime, asupersync lab | 8 | M0 |
| `fpline-coupon` | T | Coupon (KA, conformance, metamorphic) | all, behind milestone-profile features (§42.2) | 10 | M0 |
| `fpline-matdb-pack` | T | Assay (lifted pack compiler) | core | 9 | M3 |
| `xtask` | T | Coupon (checks and scoped bootstrap capture) | std; capture invokes the pinned external HTTPS client below | 8 | M0 |
| `fpline-mcp` | satellite | Faceplate (MCP clusters) | fastmcp =0.14.0, registry, envelope | 5 | M1 |
| `fpline-fa-conformance` | satellite | Ledger | FA kit | 3 | M2 |
| `fpline-simbridge` | satellite | Linepack (fs-exec solvers) | frankensim rev | 4 | M4 |

Every S2 subsystem has at least one owning crate. Plumb's Claim and LegalFact types are in `fpline-claim`, and Coupon's
harnesses are in `fpline-coupon` and `fpline-lab`.

**Boundary contracts [DESIGN].**

- **Gate evaluation.** BD-097 owns the deterministic catalogue and evaluation library in `fpline-registry`, shared
  by the shipped CLI (BD-045) and CI. Test execution stays in Coupon. CELL-GATE admission remains a separate
  authorized write through §51.10. Exercise the production link graph and prove identical dispositions on
  the same catalogue and candidate evidence.
- **Bootstrap HTTPS.** BD-232 invokes an external `curl` by absolute path, pinned version and executable digest,
  with finite per-request time and response-size bounds, TLS verification and redirects restricted to the capture
  allow-list. Store the approved source/terms manifest, client identity, request and redirect status, timestamps and
  byte digest in the capture receipt. BD-011 inventories the external client and its native boundary, and BD-050
  verifies receipt and policy continuity at the governed harvest handoff.
- **Money-only outbox.** The optional M0 Ledger KA slice uses a neutral money-only harness built over
  FMT-OUTBOX-1 in the shadow bridge (§25.15). M1 Books and the bridge share its public golden vectors. A
  `fpline-service` coordinator constructs the neutral money-only intent from approved Books workpapers and
  passes it to the bridge, preserving §25's key, predecessor and receipt. From M2–M3 that caller composes the
  separately qualified subprocess. Optional FA paths remain outside early acceptance (D-12, D-30).
- **Gasday and Prover.** `fpline-formats` holds the neutral, typed allocation contract. `fpline-service` binds
  the caller's admitted schedule, meter and basis/vintage evidence before crossing Gasday and Prover. BD-160/162
  exercise independent inputs and reconcile the receipt at composition level without a crate edge between the kernels.
- **Liquid interchange.** Neutral `BatchParcel` and `EventWindow` records in `fpline-formats` carry the §13.3
  types and explicit basis, domain, handoff and provenance references. BD-209 publishes the pinned output schema
  and qualified state/conservation receipt digest before BD-212 consumes that versioned contract. Validate the
  producer, digest and evidence class at the caller. The liquid implementation stays in `fpline-liquids`.
- **VOI composition.** The service and declared Gym or Prover design callers compose over neutral observation
  candidates and VOI inputs/results. Prover owns the physical observation candidates and independent evidence,
  Manifold owns valuation (§26.5), and the caller binds the observed candidate menu and common information cut.
  There is no Prover-to-Manifold or Manifold-to-Prover crate edge.
- **Market inputs.** The Hub accepts typed S0 input records carrying the storage, contract and, at the eligible
  M6 tier, certified deliverability-envelope references, scope and evidence bindings. The caller resolves them
  under §15.3.5 and §15.9 before clearing. The Hub adds no dependency on the supplying domain kernels.

### 42.4 Totals, velocity and the budget protocol

| Layer | Crates | kLOC TARGET | | Milestone first shipped | Crates | kLOC of those crates | Cumulative |
|---|---:|---:|---|---|---:|---:|---:|
| S0 | 8 | 60 | | M0 | 31 | 290 | 290 |
| R | 4 | 37 | | M1 | 24 | 215 | 505 |
| K | 33 | 278 | | M2 | 3 | 20 | 525 |
| E | 11 | 122 | | M3 | 10 | 91 | 616 |
| V | 7 | 67 | | M4 | 7 | 37 | 653 |
| H | 1 | 12 | | M5 | 0 | 0 | 653 |
| U + T | 8 | 65 | | M6 | 0 | 0 | 653 |
| satellites | 3 | 12 | | | | | |
| **Total** | **75** | **653** | | | **75** | **653** | |

- **Timing rule [DESIGN].** **M** is the earliest milestone at which a Part VIII bead consumes the crate (OPEN-DLV-1); that
  slice ships then and the rest follows. Before a crate is created or a feature admitted, the earliest consuming bead is
  named and its resolved graph runs through GATE-SCOPE-01 against that milestone's profile, comparing declared with
  resolved normal and build edges, so the early D-12 profile resolves without later integrations. Until then a crate is
  a registry row, not an empty project. M5 is empty: Part III and VIII need the integrity schemas and cards at M1
  (OPEN-SAFE-4), and BD-146 to BD-148 consume Hoop's regime rows and the Console and Tailboard automata at M1. M6 is
  empty too: `fpline-dealroom` ships at M4 with WF-07 and GATE-CAPX-02 (§27.13), and M6 adds multi-system campaigns to
  crates that already exist.
- **Size.** 653k LOC planned, ceiling 751k at 1.15× [TARGET]. That is about 55% of mining's 1,182k plan (MP §28), mostly
  because Bedrock sync, telemetry and multi-site are deferred (§39.10). The eight Cx crates total 75k LOC (11.5%); a
  Cx-breaking bump touches that slice and no other.
- **M0.** The M0 slice of the 31 crates first shipped at M0 is about 115k LOC [TARGET]: the earlier 100k plus the
  crosswalk identity, tariff ceiling, Page 700 re-render and authz world-and-principal slices, and the gate, question,
  wording and watch registries. It is a scope forecast. At mining's median velocity of about 3,540 LOC per agent-day (MP
  §28) [FACT for mining; HYP for transfer] that is about 32 agent-days, a prior only. The first Ratebase
  workpaper-to-robot replay measures time spent on ingest, implementation, integration and oracle checking; the
  critical-path estimates are updated from that slice, with gate dependencies and the remaining first-consumer work
  shown, and general adapters and unused schema variants are deferred while the D-12 M0 acceptance bundle is kept
  [DESIGN].
- **Budget protocol** (after MP §28; `xtask check-scope`): warn at 80% of a crate's budget; at 100%, a BUDGET-AMEND
  ADR raises the budget with a reason or splits the crate; at the 1.15× ceiling, CI blocks. The upper budget is a
  complexity warning. It measures scope creep, not quality, and not completion either. A crate well under budget at
  its milestone is a variance to classify with evidence, never proof that scope was cut. The classes are:
  1. fulfilled, through reuse, a stronger upstream leaf or a simpler design;
  2. a changed estimate;
  3. deferred integration, which names its deferred acceptance slice;
  4. genuinely removed scope;
  5. unexplained, which stays open until it is classified.

  Only class 4, a change to the promised contract, needs a scope-change ADR. A crate's consumer and oracle acceptance
  contracts show completion; its LOC never does. A smaller crate that passes every contract passes GATE-SCOPE-01, and
  a larger one that misses a required behaviour fails its acceptance. Remaining work is forecast from completed
  acceptance slices, integration effort and observed rework, as the M0 bullet above does [DESIGN].

### 42.5 Repository layout

```text
franken_pipelines/
  Cargo.toml  rust-toolchain.toml (FD-RUST-00)  franken-stack.lock (FMT-LOCK-1)  deny.toml
  crates/fpline-*/{Cargo.toml, CONTRACT.md, src/, tests/}
  satellites/{fpline-mcp, fpline-fa-conformance, fpline-simbridge}/   (own Cargo.lock each)
  registries/{verbs, refusals, tolerances, obligations, budgets, lifts, bases, calendars, sources, ids, gates,
    questions, workflows, wording, injection_patterns, reg_citations, close_policies, equation_sets,
    build_profiles, replay_classes}.toml, automata/, contracts/
  tests/e2e/  (§51.5 milestone scripts)
  data/{matdb/fpline-v1, fixtures, golden}/  planning/  docs/robot/ (generated from the verb registry)
```

- **GATE-NAME-01 (M0)** `xtask check-names` passes: `registries/budgets.toml` has 75 rows, each `active` or `planned`;
  every active crate and generated verb resolves in the name and budget registries, and no undeclared crate exists.
  **GATE-SCOPE-01 (M0, then every PR):** `xtask check-layers` and `xtask check-scope` are clean on each active
  `BuildProfile` (§40.2): declared budgets and layers, the resolved edges (L-1) and the closure inspection of §45.7.
  `check-scope` warns and blocks only at the upper budget and the ceiling, and records each low-LOC variance class
  (§42.4). It never fails a crate for being small.
- **Agent surface and hooks.** `xtask check-scope --json` reports budget use per crate. Gym and public-data code lives
  in the `fpline-gym-*` crates and the Survey crates (`fpline-harvest`, `-filing`, `-xbrl`, `-crosswalk`, `-synth`).
- **Open items.** OPEN-SUB-8 (against D-27) is resolved as §42.2 states: `fpline-scored` stays a feature-gated
  binary, and a separately audited scorer crate would need an ADR (`fpline open show OPEN-SUB-8`). OPEN-SUB-16 (the
  specification compiler's first-slice scope and its retirement test, §42.6) is open, as §54.4 states it.

### 42.6 Semantic contracts and the specification compiler (program X-01)

**Why [DESIGN].** §0.9 owns the diagnosis, the release specification bundle and its requirement map.
This section owns the compiler that §0.9 names, which generates that map. Duplicated *meanings* drift while every ID
and reference stays valid, so a stale rule can be copied consistently into six places and still be wrong. In this
Part, §14.7 and the superseded §39.6 close equation cited the same topic while encoding different conservation
meanings. The compiler carries a proposition's meaning, scope and qualification into every consumer.

**What it compiles [DESIGN; TARGET for every pass condition].** Semantic contract objects in `registries/contracts/`
compile into four kinds of output:
- Rust types in the owning crates;
- registry validators and admissibility checks, in a `semantic` module of `fpline-registry`;
- renderer vocabulary, through the wording lint of §44.7;
- minimal fixtures and dependency and invalidation maps.

The plan's explanatory tables are generated from the same objects. Each family keeps its owner:

| Family | Owner |
|---|---|
| `ClosePolicy` | §39.6 |
| `TimeBasis` and quantity transforms | §16.3, §38.2 |
| Legal propositions, with negotiated-rate legality first | §16.3.6, §19.3, §19.6 |
| Exploit-defense predicates | §34.6 (DefenseContract fields); §35.7 (battery) |
| `EquationSet` | §43.2, §13 |
| `BuildProfile` | §40.2 |
| Persistence contract | §39.3 |
| Evidence recovery bundle | §39.13 |
| Knowledge-state axes | §7.3 |

**Appendix G.1 crosswalk [DESIGN].** Its `LegalProposition`, `EquationSet` and `BuildProfile` objects map to
the corresponding families above. The other seeded objects resolve as follows:

| G.1 object | Family and owning statement | Generation scope |
|---|---|---|
| `Estimand` | Estimand family, §10.4 and the specific experiment or valuation owner (§23.5, §26.5) | Later scope and identity views under the frozen inference rules |
| Numerical contract | Numerical-contract family, §10.6 and §43.5 | Later support, stake and tolerance views, with their distinct bounds |
| `EventWindow` | EquationSet companion record, §13.3 and §13.10 | Later event-grid and handoff views |
| `AdmittedLaw` | Law-admission family, §12.3–§12.4 | Later fluid, phase, domain and measurand views |
| `OperatingEnvelope` | Envelope family, §13.2 | Later protection and action-envelope views, separate from the physical equation domain |

BD-243 records the owning references and supported or unsupported status in the bundle. BD-245 tests complete and
unsupported crosswalk cases before generating the later views. An unsupported transform retains its identity and
ownership with generation withheld.

An uncertain legal interpretation is kept as an explicitly unresolved proposition, never forced into a Boolean rule.

**Where it lives.** Generation and CI run in `xtask spec`; runtime validators run in `fpline-registry`. It adds no
crate, so the 75-crate map stands. It stays inside those two crates' budgets unless a BUDGET-AMEND ADR says otherwise.

**First slice (M3).** It compiles four families: `ClosePolicy`, `TimeBasis` transforms, negotiated-rate legality and
exploit-defense predicates. Each gets a minimal positive, negative and boundary fixture. A change to a legal
proposition emits a dependency receipt that lists the cash-flow models, hypotheses, gates and plan statements it
invalidates, not only the text references. Those receipts feed anchor-diff kinds (§39.8).

**Dependencies.** The registries exist at M0. `ClosePolicy` and `TimeBasis` records exist at M1, legal propositions at
M1–M2 and defense predicates at M2. For the M3 slice, BD-244 binds BD-165's versioned regulatory-citation lineage
and BD-189's negotiated-rate propositions (including basis-linked authority, applicability and amendment lineage).
The dependency receipt names the consumed legal families and the BD-243 GATE-SPEC-02 bundle digest. Use a declared,
versioned handoff where it already supplies the artifact. The pre-freeze registry-table renderer is §0.7's
BD-009 tool. BD-243/245 consume its output manifest; broader semantic generation and the remaining families follow
at M4–M6. Hand-authored normative statements and `plan_lint` remain the interim checks. M0–M2 acceptance stays
independent of the compiler.

**GATE-SPEC-01 (M3) [TARGET].** Seed each of these errors, which this plan has carried, into one generated view, one
at a time:
- §0.9's seeded regressions: the 2003 basis-rate ban (C-01); the retracted s(ṁ) regularization or the Re < 2,000
  laminar bound (P-03); and an unconditional fnx-presence gate (A-04);
- the netted close equation (the superseded §39.6 G = U − r_U · R);
- the constant-storage PDE (the superseded §43.2 form).

Resolve the friction seeds through the pinned §13.5–§13.6 law and owning `EquationSet` IDs, the constant-storage
seed through the §13.4 conservative storage contract and its owning `EquationSet` ID (§43.2), and the fnx seed through the
affected §40.2 `BuildProfile` ID. BD-244 resolves those IDs and owner links from the existing versioned
registries through read-only identity adapters. The seeded views need no full generation of those later families.
BD-245 carries the same owner links into the generated views.

The compiler must report each one as a semantic mismatch that names its owning object, not merely as a text
difference, and it must emit the dependency receipt. Each family still needs an independent
oracle: hand-computed close fixtures, quoted legal text through `xtask check-quotes`, and the EOS oracle. One shared
wrong expression can make consistency perfect while correctness fails.

**KILL-SPEC.** Freeze the scoped registry changes and eligible drift-correction cases for two epochs
(OPEN-SUB-16). BD-244 reports the number of scoped corrections and measures reviewed operator minutes for both
paths on the same change set. Include review and migration effort on the generated path and the reviewed manual
drift repair avoided on the hand-authored path. Record both denominators and the underlying receipts before
applying the rule. A missed seeded error or upkeep at or above the reviewed effort avoided retires generation to
validators only by ADR (§52.3).

## 43. Numerics posture and determinism

### 43.1 Purpose and determinism classes

This section answers "will the same question give the same number tomorrow, on another machine, and how close to the
truth is it?" Replay-based scoring (D-20) and vintaged filings both need the first answer to be "yes, bit for bit"
wherever that is affordable. Every output field states its class (MP §29) [DESIGN]:

| Class | Guarantee | Used for |
|---|---|---|
| Exact | Integer or rational arithmetic; identical everywhere | Money, `ExactQty`, allocation identities, CosShadow, RegScreen intervals |
| BitwisePortable | Identical bits on both determinism platforms | `det` transcendentals, Philox draws, canonical encodings and digests |
| DeterministicPerIsa | Identical bits on one ISA; within a registered tolerance across ISAs | Network solves, EOS evaluations, engines |
| ThreadVariant | May vary with scheduling | Profiling only. Never certified, scored or stored as authority |

### 43.2 Implicit solvers and linear algebra

The gas network engine (D-15) solves one canonical equation set per rung and keeps no equations of its own.

**EquationSet [DESIGN].** Each physical rung (§13.13) has an immutable `EQSET-*` row in `registries/equation_sets.toml`.
A qualified medium pack adds its regime as its own rung and keeps the existing gas and liquids rungs (§12.6; AM-51).
The row records:
- the conserved state;
- the EOS and storage map S(x), with the source of its derivative;
- the retained terms, and the omitted ones with their order;
- source terms and boundary conditions;
- assumptions, validity domain and a digest.

§13.4–§13.5 own the instances, with the EOS from §12.4. Every solve certificate names its row, and this section is
generated from those rows. A reduced rung is a qualified rung, not an error. The R2 isothermal row keeps inertia and
drops the convective flux ∂(ṁ²/(ρA))/∂x as O(Ma²) (§13.4). So R2 claims nothing that depends on that term, and a rung
that needs it registers its own row.

**Storage comes from the EOS, not a constant [FACT, derivation; DESIGN for the rule].** At fixed temperature and
composition, §13.4's closure ρ = p·M/(Z(p, T, x)·R·T) gives

  ∂ρ/∂p = (M/(Z·R·T))·[1 − (p/Z)·∂Z/∂p],

so a storage coefficient M/(Z·R·T) holds only for constant Z. Temperature and composition terms join when those
evolve (R2T, the quality parcels). With an illustrative natural-gas Z correlation at 288 K, dropping ∂Z/∂p
understates the storage coefficient by 11.6% at 7 MPa, and a lagged constant coefficient misses the mass of a 5.5 to
7.0 MPa fill step by 12.4% [computed with an illustrative correlation, not GERG-2008;
`planning/review/R5-sims/P5/a02_storage_derivative.py`]. The θ-scheme therefore uses the conservative storage
difference that §13.5's box residual already has:

  F(xⁿ⁺¹) = [S(xⁿ⁺¹) − S(xⁿ)]/Δt − θ G(xⁿ⁺¹) − (1 − θ) G(xⁿ) = 0,  θ ∈ [0.5, 1]

Here S is the EOS storage map (element masses A·L·(ρ_i + ρ_j)/2 in R2) and G collects fluxes and sources. A constant
mass matrix never stands in for the nonlinear storage map. A state-dependent mass formulation is allowed only where
its discretization is shown to be equivalent. The Jacobian's storage block uses the same EOS derivative, which
KA-SUB-16 checks against an independently differentiated EOS. The long-step limit is the steady solution (D-15). The
reduced constant-Z, constant-f box fixture reproduces the closed-form steady flow exactly at any mesh, because the
residual telescopes in p², and KA-HYD-01 keeps that pass condition.

The step limits are Δt ≤ 30 min and Δx ≤ station spacing/4 (B1). θ = 0.5 is second order but only A-stable, and it
rings on valve steps. θ = 1 damps. The rung's QoI contract fixes θ and Δt per episode, including D-15's switch to the
qualified intraday θ and step inside an event window, so an agent cannot switch damping. On B7's pinned trip fixture the largest
passing steps are 15 min at θ = 0.50 and 5 min at θ = 0.55, and θ = 1 passes all three fixture tolerances only at 1.25
and 1 min (D-15) [FACT, fixture only; the event leg of D-19 stays unpassed until the Rust fixture is measured].

**Linear algebra [FACT, then DESIGN].**
- fs-sparse provides a symmetric supernodal LDLᵀ with AMD ordering (`frankensim/crates/fs-sparse/src/direct.rs:1` @
  `93cb0d867`) and ILU(0)/IC(0) preconditioners. It has no unsymmetric direct solver.
- Compressors, regulators and the momentum terms make the transient Jacobian unsymmetric. `fpline-numerics` therefore
  carries a bordered block-banded LU: pipes are banded blocks along each route, and stations and junctions form the
  border. frankenscipy's `splu` is its lab-lane oracle (FD-FSCI-00). Ask FD-FSIM-P06 requests an unsymmetric sparse LU
  in fs-sparse; if it lands, the local LU becomes its cross-check.
- fs-sparse is used where the matrix really is SPD: Prover's weighted least-squares reconciliation, and the pipes-only
  steady problem in π = p², whose nodal Jacobian is a weighted graph Laplacian made definite by the reference node.

### 43.3 Newton globalization, budgets and parallelism

- **Newton policy (a `NEWTON-*` registry row, owned here; §13.5 and Appendix E point to it) [DESIGN].** Each row
  carries:
  - a residual block scaling D_F: for each equation class (continuity, momentum, node balance, station and thermal
    relations), a dimensional reference value and its definition, such as design mass flow or a pressure scale;
  - a state scaling D_x, with positive absolute floors and bounded state-dependent relative terms, so near-zero flow
    keeps a finite scale;
  - the dimensionless merit φ = ½‖D_F⁻¹F‖₂², damped by Armijo backtracking (c = 10⁻⁴, halving). After 3 rejected
    line searches the solver switches to a dogleg trust region, whose radius and step test are in D_x⁻¹Δx. At most
    25 iterations are allowed;
  - stopping at ‖D_F⁻¹F‖∞ ≤ τ_F and ‖D_x⁻¹Δx‖∞ ≤ τ_x, both dimensionless, from `tolerances.toml`;
  - policies for inactive constraints, near-zero flow, linepack transients and newly activated station equations. A
    block's scale is fixed when it activates, so the activation does not re-weight the other blocks.

  The scales are frozen for each time step's Newton solve. A re-scaling restarts the line search and records the new
  merit, so a trial never looks better only because its measuring stick changed. These conditioning scales are
  numerical. A small scaled residual is convergence evidence, not proof that the discretization is adequate.
  Post-solve conservation, safety-margin and QoI errors are checked in dimensional units against their own rows.
  Constant row scaling leaves the exact Newton direction unchanged; what it changes is line-search acceptance, the
  trust region, stopping and conditioning.

  For example, a trial moving the residual from (1, 1,000 Pa) to (0.5, 1,100 Pa) raises the raw ½‖F‖² from
  500,000.5 to 605,000.125. In MPa the same trial lowers it from 0.5000005 to 0.125000605. Scaled by (1, 1,000 Pa),
  it lowers φ from 1 to 0.73 in both units [computed, `planning/review/R5-sims/P5/a03_newton_scaling.py`]. The policy
  is fixed per rung. Every decision and its scales go into the certificate, so replay retraces the same path (B1 I-9).
- **Failure is a refusal.** Non-convergence emits FPLINE-REF-130 NewtonNonConvergence (§13 owns it) with the
  certificate. No last iterate is ever published. A refusal rate above 10⁻³ per step on a scenario family triggers the
  Newton fragility review (B1 pre-mortem).
- **Engines are single-threaded per episode; parallelism is across episodes [DESIGN].** Bitwise replay is then
  independent of thread count by construction, and fsci's thread-local solver portfolio and rayon pinning leave the
  hazard list; campaigns are parallel anyway. Mining-style tiles inside an episode were rejected: they cost SPAWN
  capability in E and a reduction proof for every kernel.
- **Cost (B7 D-19, GATE-PHYS-THRU) [TARGET].** One core advances an unbroken, accuracy-qualified ten-year episode of
  3,652.5 simulated days in ≤ 60 s on each pinned workload, which is ≥ 219,150 simulated days per wall-clock hour, or
  16.4 ms per gas day [computed]. The gate states core count, step and grid together (SYN-01) and pins the D-15 mesh,
  the qualified event and event-free configurations and their switches, the retry budget and the reference
  trajectory. Workloads: SYS-HYD-1 (the pinned manufactured 26-node Y case with three clamped stations) and the pinned
  multi-station scale fixture (≥ 100 nodes, ≥ 8 active clamped stations); GasLib serves only under owner-approved
  terms (D-14; OPEN-HYD-6 gates only the GasLib cases, and without approval SYS-HYD-1 runs on the manufactured network
  alone; M3 does not wait on it). Reported apart: accepted and rejected steps, clamp activity, event refinement,
  retries, solver-only and end-to-end wall time including the §39.3 commit costs, hardware and build. Calls, tokens,
  retries, compute and wall time are measured separately for each agent campaign shape [DESIGN]. B1's planning quickie
  (single run, Python) gave 0.020–0.034 s per gas day at Δt = 1 h, Δx = 10 km, an extrapolation, not a pass. A miss
  stays a miss: the gate is re-run on the same one-core workload after measured changes, and a multi-core result
  reports its own throughput and never satisfies the one-core target.

### 43.4 Deterministic arithmetic, reductions and randomness

- **Reductions** sum f64 by fixed-order pairwise summation over the canonical index order (route, then measure)
  [DESIGN]. Money and `ExactQty` sum exactly in i128. Outputs never iterate a HashMap: fnx results are sorted
  (FD-FNX-00), and maps are BTreeMap or sorted vectors.
- **Transcendentals [DESIGN].** K and E outputs use `fpline-core::det` (exp, ln, pow, sin, cos, atan2, cbrt). Through M2
  `det` is pure Rust with no frankensim code: a pinned `libm` crate wrapped by `det`, or in-house code, as ADR-SUB at
  BD-012 decides (FD-CORE-00, §41.7). At M0 GATE-DET-01 compares `det` (KA-SUB-12) and portable `blake3` on
  both determinism lanes for bit-identical results.
  `f64::exp` and the other platform libm calls, and `libm` calls outside `det`, are `clippy::disallowed_methods` in K
  and E. `sqrt` is IEEE correctly rounded and allowed. `mul_add` is used only inside `det`.
- **Clean-room EOS evidence [DESIGN; D-18].** BD-169 records the isolated M1 attempt with pinned public-domain
  NIST inputs, toolchain, source and dependency inventory, build output and provenance. The isolated attempt
  is std-only, including its independent harness, without linking the suite's `det` or licensing closure.
  Record build and exploratory comparison results as unqualified. BD-206 separately checks the suite-integrated
  build, this section's arithmetic, independent parity and applicable law-admission domain at GATE-EOS-NIST in M3.
- **Randomness.** Philox4x32-10 provides reproducible, counter-based streams without a secrecy claim (AM-44).
  Derive per-stream keys with keyed BLAKE3, using a context per component and version and the logical stream id,
  for example `("meter_noise", MTR-…, gas_day)`. Draws stay independent of call order and the presence of other
  streams. Validate that actual keys after truncation never cross hidden and observable domains at any counter.
  Use the cryptographic PRF directly for draws needing unpredictability after earlier outputs become observable (§35.5). [DESIGN]
- **Floating-point policy.** No `-ffast-math` equivalents and no x87. Denormals are kept (no flush-to-zero). Canonical
  encodings reject NaN and −0.0. A NaN inside a kernel is a refusal, never an output.

### 43.5 Tolerance registry and numerical certificates

- **`registries/tolerances.toml`.** Each row has `id`, `qoi`, `kind` (`abs` | `rel` | `ulp`), `value`, `class`, `source`
  (D-, B-, standard clause or ADR) and `owner` (section). A comparison that cites no row refuses (FPLINE-REF-187). Seed
  rows [TARGET]: mass conservation ≤ 10⁻¹² relative per step (GATE-PHYS-VER); route metamorphic QoI invariance ≤ 10⁻⁹
  (D-17); GERG-2008 and AGA-8 DETAIL versus NIST ≤ 1 × 10⁻⁸ relative at every nonzero published point on its pinned
  units, with exact zeros checked explicitly under the convention frozen before the run (D-18); allocation identity
  exactly 0 (§39.6).
- **Solve certificate (FMT-CERT-1).** `{rung, eqset, θ, Δt, Δx, newton_row, scale_digests, newton_trace,
  scaled_residual_inf, mass_balance_error (step and interval), linear_solver, pivot_growth, tolerance_ids,
  det_version, stack_lock_digest}`. A QoI without a certificate cannot be cited.

### 43.6 Invariants, gates, hooks and milestones

- **INV-SUB-23.** Every output field has a determinism class; ThreadVariant output is never certified or scored.
- **INV-SUB-24.** Solver non-convergence refuses with its certificate; no unconverged iterate is published.
- **INV-SUB-25.** K and E use `det` transcendentals, fixed-order reductions and the reproducible Philox and cryptographic PRF stream contracts in §43.4 (AM-44).
- **INV-SUB-26.** Every tolerance comes from the registry.
- **Proof obligations.** PO-NUM-1: mass conservation ≤ 10⁻¹² relative per step. PO-NUM-2: same-ISA bitwise replay with 1
  and n episode workers. PO-NUM-3: BitwisePortable outputs are identical on x86_64-linux and aarch64-darwin, the two
  determinism lanes. PO-NUM-4: the conservation residual over a complete time interval, from S(x) and the boundary
  fluxes of the certified `EQSET-*` row, meets its tolerance row. A small Newton residual of a different equation set
  never substitutes for it.
- **Tests.** KA-SUB-10: a θ = 0.5 manufactured solution converges at second order and θ = 1 at first order in Δt.
  KA-SUB-11: GasLib-134 and GasLib-582 steady states match the published solutions within their tolerance row, once the
  owner approves GasLib's terms (D-14); until then it runs on SYS-HYD-1's manufactured cases. KA-SUB-12: `det`
  reproduces a 10⁴-input golden digest on both lanes. KA-SUB-13: allocation sums stay exact under 10⁶ random splits.
  KA-SUB-16 [TARGET]: the assembled storage Jacobian matches an independently differentiated EOS. It covers
  variable-Z filling, finite convection on a rung that keeps it, and the constant-Z reduced limit, which still
  reproduces KA-HYD-01 at any mesh. KA-SUB-17 [TARGET]: a fixture re-expressed in different admissible internal units
  gives equivalent accepted solutions and identical dimensionless stopping decisions. It covers a severe scale
  separation, a nearly closed valve, a compressor clamp and a mesh refinement, and it reports conservation and QoI
  errors apart from iteration counts.
- **GATE-DET-01.** M0 covers Exact and `det`; M3 covers solvers. GATE-PHYS-VER and GATE-PHYS-THRU are at M3 (D-19);
  GATE-PHYS-VER includes KA-SUB-16, KA-SUB-17 and PO-NUM-4.
- **Agent surface.** Every QoI envelope names its certificate; `fpline cert show <cert_>` prints it with its tolerances.
- **Gym hooks.** The rung, its `EQSET-*` row, θ and the NEWTON row are fixed per episode and recorded in the bundle.
  Hydrotest's sealed world runs one rung above the observation model. Natural-gas episodes that score PVT, LAUF, energy or measurement use GERG-based world truth; a Peng–Robinson
  world is limited to the unscored natural-gas claims allowed by §13.17. A scored non-gas quantity uses its own
  admitted law (§12.4, §12.12; AM-46). A tabulated GERG world needs GATE-EOS-TABLE-01. Heating value always
  uses the component method (§12.5; AM-47). Episodes whose world solve
  refused are marked `invalid` with cause recorded; in ranked confirmation evidence they follow §33.6 and are never silently dropped or given weight zero.
- **Public-data hooks.** GasLib instances and NIST GERG test tables are oracles, stored in CAS with their licences.
- **Open items.** OPEN-SUB-11 (cross-ISA tolerance rows, set at M3 from the first two-lane runs; uncertified until
  then), as §54.4 states it.

## 44. Faceplate: surfaces and the agent model

### 44.1 Purpose

Agents are the first readers (§3). Faceplate answers, for an agent with no prior context: what can I do here; what did
that call return, at which anchor and with what certainty; why was I refused, and what is the exact next command?

One verb registry generates the CLI, the MCP clusters and the TUI (D-31), so the three surfaces cannot disagree.

### 44.2 The robot envelope (FMT-ENV-1), exit codes and refusals

NDJSON on stdout: zero or more `progress` lines, then exactly one terminal line. Human text goes to stderr only. Output
is NDJSON when stdout is not a terminal or `--json` is given; `--human` forces text [DESIGN]. Each verb declares page
and byte limits. A page token binds the anchor, principal, policy epoch, sort key and query fingerprint. A capped result
returns its coverage and an eligible continuation, and a continued request serves the same authorized cut or requires a
restart; a concurrent append and a permission change between pages are tested.

```json
{"v":1,"event":"result|refusal|progress","verb":"ratebase.screen.run","anchor":"anc_…","mode":"shadow",
 "data":{…,"untrusted":[]},"certificate":"cert_…|null",
 "flags":{"execution_authorized":false,"integrity_signoff":false,"maop_of_record_claim":false,
          "regulatory_compliance_claim":false,"custody_transfer_certified":false,"filing_claim":false,
          "return_to_service":false,"hca_designation":false,"no_leak_claim":false,
          "tariff_effectiveness_claim":false},
 "warnings":[{"code":"FPLINE-REF-507","text":"…"}],"refusal":null,
 "next_actions":[{"verb_id":"packet.prepare","schema_version":1,"mcp_cluster":"packets","mcp_tool":"packet_prepare",
                  "args":{"kind":"ratebase","cid":"C001060","screen":"rsc_revcos"},"anchor":"anc_…","class":"prepare",
                  "key_spec":{"family":"pkt","scope":"SYS-LIQ-1","subject":"rsc_revcos","tcoord":"FY2025","gen":0},
                  "disposition":"caller_submit","why":"Prepare the Ratebase packet"}]}
```

The ten flags are hard-false (D-01/02, ADR-LEAD-01). The envelope type has no constructor that sets them true, and
the schema pins them to `false` (INV-SUB-27).

| Exit | Meaning | Typical refusal families |
|---|---|---|
| 0 | OK (including `already_prepared`) | 507 as a warning |
| 2 | Usage error | parser |
| 3 | Domain law refused | 1xx, 2xx, 7xx |
| 4 | Environment degraded (read-only mode, rebuilding, worker down, audit unavailable) | 506, 540, 541, 542 `WriterDegraded` (§39.3), 543 `AccessAuditUnavailable` (§45.3) |
| 5 | Foundation I/O failure | storage, socket |
| 6 | Conflict (witness failed, key reused, anchor stale) | 560, 561, commit |
| 7 | Authorization, safety, wall or gym rule | 3xx, 4xx, 6xx (ADR-LEAD-04) |
| 8 | Verification failed | 500–504, 508, 509, 510–521, 533; 507 when a gate requires freshness |
| 9 | Indeterminate (outcome unknown; reconcile by key) | 505 |

Designed outcomes are exits 0 and 2–9, each with exactly one valid terminal envelope; exit 1 is never emitted by a
designed path (MP §30). That alone does not identify an abnormal end. A Rust main-thread panic ends the program "with
code `101`" under the current implementation [FACT, Rust std `panic!` documentation, accessed 2026-11-28]. An abort
or kill ends on a signal, and a pipe can close mid-stream.

**Abnormal outcomes [DESIGN].** A client classifies each call as one of five cases:
- a valid terminal envelope;
- a process exit of any status, 0 included, without a valid terminal envelope;
- termination by a signal;
- transport loss between the client and `fplined`;
- a write whose outcome may have committed before it was acknowledged.

Only the first carries an outcome. For the others, a keyed write is settled by replaying the same key and body, which
returns the original typed outcome or `already_prepared` (§44.4), or by an authorized status read. A client never
infers "not applied" from a process status, a signal or a broken pipe. A read or compute is retried. KA-SUB-18
exercises this (§44.7). `registries/refusals.toml` is the single source: each row has `code`, `family`, `exit`,
`title`, `why`, `disposition`, `fix` (typed action templates), `retryable` and `docs`. A refusal object carries `{code, title, why, evidence[], fix[], retry_after?,
also_failing[]}`. Every `fix` and `next_action` uses this typed object (G-REF-1) [DESIGN]. A callable action
carries `verb_id`, `schema_version`, `class`, structured `args`, any required `anchor`, and the registry's
`mcp_cluster` and `mcp_tool` (both null for verbs without MCP exposure). A keyed invocation supplies exactly one
of `key_spec{family, scope, subject, tcoord, gen, supersede_key?}` resolved in the authenticated world, or a bound
`idempotency_key`. Carry applicable `workflow_run` (`wfr_`), `workflow_ref`, `episode` (`ep_`),
`decision_point` and `cursor` bindings. These fields bind the canonical request and must agree with any same
values in `args`. The `disposition` is `read_or_compute`, `caller_submit`, `human_review`, `await_outcome` or
`terminal`. A callable `human_review` is available only within the entitled interactive surface. A wait or
terminal disposition has a reason code and a null verb and routing; any eligible status read is a separate
action. The registry supplies routing and `why` from typed state. CLI argv, MCP and TUI render only actions
eligible for the active principal and mode. No field derives from `UntrustedText`.

| Rule [DESIGN] | Mechanism |
|---|---|
| **One resolver for every ID** (IW-01) | `fpline explain <id>` dispatches on the binding prefixes in `registries/ids.toml`. Runtime IDs (`clm_`, `lf_`, `ff_`, `pkt_`, `eff_`, `fc_`, `anc_`, `ep_`, `gtr_`, `cbr_`, `wfr_`, …) resolve to the record at the caller's anchor, subject to walls. Plan IDs (`INV-`, `GATE-`, `KA-`, `OB-`, `OPEN-`, `Q-`, `WF-`, `FPLINE-REF-`, `CLOSEPOL-`, `EQSET-`) resolve to the registry row, its owner section and `next_actions`. From the release specification bundle that §0.9 owns, a plan ID also resolves offline to its owning semantic object (§42.6), consuming sections, beads and executable checks. A result that cannot be reproduced resolves with the status `historical_report_only`. An ID copied out of any envelope has exactly one lookup |
| **Untrusted text** (IW-06) | Every free-text field from outside the system (EBB notice bodies, tariff and protest text, operator files, gym data-room documents, other agents' `rationale`) is an `UntrustedText{source_ref, sha256, lane, text}` (`fpline-claim`). Guard G-TEXT renders it only inside `data.untrusted[]`, never in `why`, `fix`, `next_actions` or an MCP tool description. The deterministic patterns of `registries/injection_patterns.toml` (imperatives aimed at the reader, verb ids and `fpline` strings, tool names, URLs outside the source register, long encoded blobs) quarantine a match with 483 and keep the text as data; no model classifier sits in the authority path. An effect whose cited inputs include `UntrustedText` records that taint |
| **Complete precondition reports** (IW-10) | §7.7 owns the guard order, dependencies and visibility rules. The `check` twin of every `prepare` authorizes the request first, then evaluates every independent guard the caller may see at one pinned anchor and returns `preconditions[]`, each `{guard, status: pass\|fail\|indeterminate, code, reason, fix[]}`, plus `ready`, the checked anchor, the policy epoch and the witnesses `prepare` will revalidate. A guard blocked by a failed or hidden one is `indeterminate` with a disclosure-safe reason (INV-GYM-09), and approver outcomes are never previewed (INV-GYM-06). A `prepare` refusal carries `also_failing[]` under the same visibility rule, and an invalidated witness refuses with a typed refresh action (561) |

### 44.3 The verb registry (`registries/verbs.toml`, crate `fpline-verbs`)

Fields: `id` (`noun.sub.verb`, for example `ratebase.screen.run`; CLI form `fpline <noun> [<sub>] <verb>`, singular
nouns); `class`; `effect` and `key_family`; `modes`; `input_schema` and `output_schema` (versioned JSON Schema ids,
additive-only within a major version); `refusals` (CI fails if the verb emits another code); `idempotency`; `examples`
(≥ 2, each with command, envelope and exit, validated at its registered stage under GATE-VERBS-01); `mcp_cluster` and `tui_view`
(`none` for `admin`; `mcp_cluster` is also `none` for `record` verbs reserved to a non-agent principal).
Registry bindings specify the required principal for each reserved verb. This is §44.3 with ADR-LEAD-03, -05,
-06 and -07 [DESIGN].

| Rule [DESIGN] | Content |
|---|---|
| **Five classes** (ADR-LEAD-07), one per verb in every mode (INV-CORE-02) | `read` changes no domain state and creates no domain effect. `compute` is deterministic and writes no domain authority. Either may append an access record under §45.3's audit policy, in its own context (CELL-AUD in Shadow and Live, the exchange journal in Gym); that is a security record, not a domain write (INV-SUB-39). `prepare` builds a draft effect or an internal record and needs a key. `record` appends a human or field observation or attestation to the authority log: it is not a world effect and needs no token, but it needs an authenticated principal and a key. `admin` is human-only on an interactive terminal, needs a key, and is never generated into MCP. Release authority follows the mode's §6.3 minter rule (D-01). In Live it runs through interactive `auth mint`. The effect column is `none`, `record`, `effect` or `admin`, and the key family follows it (§44.4) |
| **Modes** | G Gym, S Shadow, L Live-advisory. All-mode verbs share canonical intent and a tagged result/refusal schema. Lawful outcomes follow §6.3. A foreign-world key or a verb or mode option unserved in the active world uses 305 WorldMismatch, including all gym-only verbs outside G (ADR-LEAD-05). Apply any specific interactive-surface refusal in the verb row (§7.6) |
| **Nouns** | An S2 subsystem name or a declared utility noun: `world`, `principal`, `wall`, `effect`, `auth`, `claim`, `legal`, `filing`, `forecast`, `calibration`, `monitor`, `case`, `refclass`, `sufficiency`, `anchor`, `obligation`, `replay`, `repair`, `stack`, `sim`, `cert`, `lane`, `units`, `time`, `gym`, `ratebase`, `gate`, `oracle`, `reg` (IW-08, P3c); `books`, `log` and `packet` (ADR-LEAD-03 and -06); the adopted IW nouns `company`, `question`, `org`, `memo`, `watch` and `open` (OPEN-THESIS-2); and `workflow` (§5.3). Draft nouns map to S2 names: `net`→`alignment`, `hyd`→`linepack`, `meas`→`prover`, `matdb`→`assay`, `decide`→`manifold`, `capital`→`openseason`, `deal`→`dealroom`; `ledger` is no CLI noun. Top-level commands: bare `fpline`, `explain`, `doctor`, `robot-docs` |
| **Verbs** (closed; a new word needs an ADR, since a small vocabulary lets agents guess right) | `show`, `list`, `get`, `run`, `check`, `diff`, `explain`, `prepare`, `register`, `verify`, `harvest`, `status`, plus ADR-FACE-01's automaton edges `start`, `step`, `close`, `withdraw`, `reconcile`, `resolve` and `mint` |
| **Generated from the registry** | The CLI parser and `--help`, `fpline robot-docs [--verb\|--noun\|--cluster]` (JSON), `docs/robot/`, MCP tool definitions and the TUI palette. `--help` starts with the examples, then arguments with units and bases (§38), then refusals with fixes |
| **Bare `fpline`** | Triage [DESIGN]. Return mode, principal, latest visible anchor, health, and “since your last anchor” counts. At M1 build the due list from visible obligations and PositionEvents with owner, deadline, dependency and an eligible continuation. From M2 use the head of `company agenda show` in agenda order with its bound continuations. Return three `next_actions`. NS-06 exercises resumption |

`agenda`, `bill`, `true-up`, `ratecase`, `review`, `draft` and `act` are sub-nouns in the rows below. Survey uses its
`source`, `raw` and `roster` sub-nouns. Each registered effect family or distinct stage has one owning prepare
verb. Use its domain verb where registered, including for an eligible successor and for answering review questions.
`effect prepare <family>` handles registered entries without a domain verb, including `recontract`, `sanction`,
`bid`, `abandon`, `filing_submit`, follow-on `ratecase` stages and §6.10 wall crossings. CI rejects overlapping
prepare routes for a family and stage.

**Shared write options [DESIGN].** `fpline-verbs` generates required `--key <k>` for every `prepare`, `record`
and `admin` invocation (INV-SUB-29). Where applicable, `--workflow-ref <ref>` binds the structured §5.3 origin on
`prepare` and `record` calls. Returned workflow writes carry it. A direct call may omit it when the owning domain
handler can resolve exactly one eligible origin under §6.4. A supplied origin must match. The handler freezes the
canonical origin before admitting the key, and an unresolved or ambiguous origin leaves the key unclaimed.
CLI takes the JSON object and MCP takes the same typed input. Effect-producing prepare verbs accept
`--supersede <old-key>` for an eligible successor and `--review-answers <json>` for typed answers to the open
questions on an `InfoRequested` predecessor (§6.4). `effect reconcile` has its own eligible repair successor
under §44.4. Short verb examples omit these shared options. The generator emits each option once.

**Rows owned by this Part, adopted IW nouns and cross-Part schema bindings [DESIGN].** M is the first milestone; in a row, verbs after "then"
take the second class.

| Canonical | Class | Effect → family | Modes | Owner | M |
|---|---|---|---|---|---|
| `fpline` (triage); `explain <id>`; `robot-docs` | read | none | GSL | §44 (IW-01) | M0 |
| `fpline doctor` | compute | none | GSL | §44.6 | M0 |
| `fpline anchor show [--latest]`; `anchor diff --from <anc_> [--to] [--subject] [--kind]`; global `--as-of <anc_>` | read | none | GSL | §39.8 (IW-05) | M0 |
| `fpline obligation list [--live]`; `log show --context <ctx>`; then `log verify`; `replay verify --anchor <anc_>` | read; compute | none | GSL | §39 | M0 |
| `fpline watch register <spec>`; `watch withdraw <wch_>`; then `watch list` | record; read | record → watch; none | GSL | §39.8 (IW-05) | M1 |
| `fpline gate list [--milestone M]`; `gate show <GATE-id>`; `gate check --milestone M` | read | none | GSL | §39.8 (IW-07); rows §52 | M0 |
| `fpline gate run <GATE-id>` (lab lane only, P7 §51.11) | compute | none | G, S; L→305 | §39.8 (IW-07); rows §52 | M0 |
| `fpline gate register` (CI gate-runner principal only; no MCP tool) | record | record → gate | S, L; G→305 | §39.8 | M0 |
| `fpline gate decision register --milestone M0 --decision <stop\|resume\|continue> --cite <gtr_>… --reason <text>` (lead principal only; no MCP tool) | record | record → `dec` | S, L; G→305 | §39.2, §55.3 (BD-310, BD-108). Binds the candidate, applicable gate receipts and current decision head. A hard stop uses its adverse receipt while BD-107 is open. Continue requires the accepted BD-107 receipt | M0 |
| `fpline reg show <cite> --as-of <date>`; `reg diff <cite> --from <edition> --to <edition>`; `reg list --pending` | read | none | GSL | §39.8, §22 (IW-08) | M0; M1 |
| `fpline gym debrief show <ep_>` (discovery-lane episodes; confirmation episodes only for an authorized caller on a retired release) | read | none | G; S, L→305 | Part IV §33, §35 (IW-09) | M1 |
| `fpline repair prepare` | prepare | record → repair | GSL | §44.6 | M0 |
| `fpline repair run <digest>` | admin | admin → repair | GSL | §44.6 | M0 |
| `fpline replay bundle prepare --anchor <anc_> --class <integrity\|decode\|reproduce\|reexecute>` | prepare | record → `erb` | GSL | §39.13 | M0 |
| `fpline replay bundle show <erb_>`; then `replay bundle verify <erb_>` | read; compute | none | GSL | §39.13 | M0 |
| `fpline replay restore run <erb-digest>` (onto an empty host; no MCP tool) | admin | admin → `erb` | GSL | §39.13 | M0 |
| `fpline stack show [--row]`; `lane show <id>`; `units basis list --tariff`; `time gasday show <date>`; then `stack verify`; `units conversion run` | read; compute | none | GSL | §40, §45.2, §38 | M0 |
| `fpline cert show <cert_>` | read | none | GSL, caller-visible certificates only | §43.5. BD-046 owns the M0 service lookup and BD-045 exposes the registered CLI binding. Resolve certificates by their typed version and visible anchor | M0 |
| `fpline sim job run`; `sim job status`, `show` | compute; read | none | GSL | §41.8 | M4 |
| `fpline assay card get <id>`; `card list --query` | read | none | GSL | §12, §41.5 | M3 |
| `fpline effect prepare <family> --body <json>` (shared write options above) | prepare | effect → registered family or stage without a domain prepare | GSL | §6.4 and §6.12. §5.3 binds workflow families to their owning domain and authorized continuation | By family |
| `fpline effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]` | prepare | record → `reconcile`, preserving the target's original operation key | GSL, eligible indeterminate delivery only | §6.4 and §6.12. §44.4 binds a fresh eligible probe to the prior repair key | M1 |
| `fpline effect withdraw <eff_> --expect-digest <digest> --key <k>` | prepare | record → `withdraw` (`KEY-WITHDRAW`) | GSL, preparer or authorized delegate | §6.4 and §6.12. Atomically withdraw an eligible preparation; 305 for foreign world, 560 for a changed replay request, 561 for a stale digest or ineligible state | M1 |
| `fpline auth mint <eff_> --expect-digest <digest> --key <k>` | admin | admin → `release`, approval and release of the reviewed digest, returns status | L, interactive qualified human only. G or S → 309 | §6.3–§6.4, §45.6 | M1 |
| `fpline effect review register <eff_> --expect-digest <digest> --disposition <request_info\|reject> --body <json> --key <k>` | admin | admin → `review`, records typed questions or rejection reason for the reviewed digest | L, interactive human holding the review role. G or S → 309. In G the environment records dispositions | §6.4, §45.6 | M1 |
| `fpline effect list --awaiting-release [--family] [--since <anc_>]` | read | none | G, L (visible docket), S → 305 with an entitled status or agenda continuation (below) | §6, §45.6 | M1 (G), M2 (L) |
| `fpline company show <id> --brief [--as-of] [--section]`; `company list --form 2\|6 --has-packet`; `company diff <id> --from --to` | read | none | GSL | §44.3 (IW-02) | M1 (G), M2 (S, L) |
| `fpline company agenda show <id> [--horizon <days>] [--as-of <anc_>]` | read | none | GSL | §44.3 | M2 |
| `fpline question list [--reader] [--milestone] [--match]`; `question show <Q-id>`; then `question run <Q-id> --<slot> <value>` | read; compute | none | GSL | §44.3 (IW-03); rows §3 | M0 |
| `fpline workflow list [--milestone] [--reader] [--open]`; `workflow show <WF-id>`; `workflow status <wfr_>`; then `workflow run <WF-id> --trigger <record>` (`--open` lists the caller's open runs) | read; compute | none | GSL | §5.3, §44.3 | M2 |
| `fpline packet prepare --kind <ratebase\|decision\|integrity\|…>` | prepare | record → pkt | GSL | Packet plane, §19.8, §26 | M0 |
| `fpline survey slot register <slot>` (designated system-slot writer, no MCP tool) | record | record → `sys_slot` | S, L; G→305 | D-14 and §50. BD-087 writes a versioned `sys_` designation with identity/coverage evidence and a receipt, bound to the candidate cut. BD-059 produces the coverage evidence. BD-097 and BD-107 bind the same slot version and receipt. §50.10 owns M1 fallback promotion | M0 |
| `fpline manifold trial register <trial>` (designated private-trial recorder, no MCP tool) | record | record → `rdt` | Authorized private Shadow lane only; G, L→305 | §26.13 and §54.1. Bind the trial, assigned reader and class, and the typed artifact shown: `pkt_`, `cbr_` or the pinned `fid_` or `red_` retrospective, with a workload trial's task class (§54.1). Write a private `rdt_` and receipt under OPEN-RB-ADOPTION. Report only the eligible trial outcome | M1 |
| `fpline books close status <system> <period>` | read | none | GSL | §25.8 | M1 |
| `fpline books slot prepare` | prepare | effect → `fa.<slot_kind>` | GSL, by slot and authority scope | §25.11, §44.4 | M1 |
| `fpline prover ppa prepare --point-or-meter <id> --production-month <month> --source-vintage <id> --expect-predecessor <ref>` | prepare | effect → `ppa` | GSL, eligible MeasurementAuthority prepare under §6.3 | §9.5 and §17. BD-112 owns correction admission, immutable source identity and predecessor checks. The post-close billing adjustment uses its separate bill key and receipt under §19.3 | M1 |
| `fpline firm renewal-value run <cr_>` | compute | none | G on policy-visible fixtures; S on authorized pinned evidence; L→305 | §16.6 owns the output contract and M1 WP-15 producer. Q-CAP-01 uses the bounded handler. Q-MKT-02 composes the same handler with matched Hub evidence at M2 | M1 bounded; M2 composition |
| `fpline tariff hazard run --cid <cid> --horizon <horizon>` | compute | none | GSL, scoped to the caller's authorized evidence | §19.7.2 and §19.10. Pin the as-of anchor and return the sourced `rhz_` interval, drivers and applicable caps/refusals, including FPLINE-REF-221 `VintageUnspecified` for a multi-vintage query without a vintage or policy (§3 Q-EXEC-01). It owns Q-EXEC-01's hazard analysis and issues no filing or rate decision | M1 evidence slice; M2 fuller engine |
| `fpline tariff proposition show <lpr_> --as-of <date>` | read | none | G, project-internal, scoped to authorized synthetic evidence; S, L→305 | §19.6.1 and §19.10; BD-258/373 qualify the first exposure under the rule below | M4 internal qualification |
| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare | effect → `ratecase`, subject `<case_id>.sec4` | GSL under §6.3 | §19.10 and §5.3. The registered `settle`, `sec5-resp` and `compliance` stages use `effect prepare ratecase` with their own subjects | M2 (gas workflow fixture), M4 (rendered packages where applicable) |
| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month <month> [--adjustment-of <bil_> --source-vintage <id>]` | prepare | effect → `bill` (`EFFECT-TRF-BILL`); base and compensating PPA slots under §19.3 | GSL | §19.3 validates agreement, shipper, scope, determinant vintages and the referenced correction receipt. KA-TRF-01 exercises distinct adjustments, replay and unchanged original receipts | M1 |
| `fpline tariff true-up prepare --trk <trk_> --period <p>` | prepare | effect → `trueup` (`EFFECT-TRF-TRUEUP`) | GSL | §19.4 | M1 |
| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | prepare | record → `gym`, episode scope, opaque `<slot>` or `<slot>.<principal>` for multi-principal OrgSpec, `NT`, g0 | G; S, L→305 | §30.7 and §30.9. The caller submits its own ordered refs, possibly empty. One durable cut per decision point. Authorized replay returns the caller's result or opaque `awaiting_step_commit`. Use 560 for a conflicting body and 561 for a fresh request on a stale slot | M1 |
| `fpline stamp draft prepare <form> --period <p>` | prepare | record → `filing_draft` (`KEY-FILING-DRAFT`) | GSL, subject to renderer and form scope | §28.9, `OB-FILING-DRAFT`. The eligible submission handoff is `effect prepare filing_submit` with the finalized draft and digest | By renderer (§28.10) |
| `fpline stamp act register --draft <drf_> --expect-digest <digest> --accession <id> --filed-at <ts> --key <k>` | admin | admin → `filing_act` (`KEY-FILING-ACT`) | Interactive `FilingOfficer` in Live or authorized ShadowOperator's own historical evidence; G, ShadowPublic, agent or MCP → 309 | §28.1, §28.9. Match the external evidence to the draft. Only the Live branch supplies act-registration credit | By filing leg (§28.10) |
| `fpline org show`; `org check <file>` | read; compute | none | GSL | §45.3 (IW-04) | M1 |
| `fpline memo register --kind directive\|report\|escalation\|service_request`; `memo list --inbox` | record; read | record → memo; none | GSL | §45.3 (IW-04) | M1 |
| `fpline open list [--owner] [--blocking M] [--section <n>] [--status open\|resolved\|alias]`; `open show <OPEN-id>` | read | none | GSL | §54 (IW-11) | M0 |
| `fpline open resolve <OPEN-id>` (owner principal only; no MCP tool; writes `odr_`) | record | record → odr | S, L; G→305 | §54 | M0 |
| `fpline survey source check <key> --window` | compute | none | GSL | §47.3 dry-run admission returns a scoped `HarvestPlan` or a typed §47.12 refusal; §47.11 owns the verb | M0 (internal) |
| `fpline survey source harvest <plan>` (harvester service only; no MCP tool) | record | record → `harvest` | S, L (authenticated harvester); G→305 for an eligible principal | §47.3 admission and dispatch, scoped `HarvestRun` receipt, §47.11–§47.12. The M2 workbench reads admitted records | M0 (internal) |
| `fpline survey raw register <file>` (authorized human only; no MCP tool) | record | record → `ingest` | S, L (authorized manual intake); G→305 for an eligible principal | §47.3 admits before recording the RawObject; §47.11–§47.12 | M0 (internal) |
| `fpline prover design run` | compute | none | GSL | §14.13, §14.19; proposed observations only | M4, gym qualification |
| `fpline sufficiency run <decision> --worlds <set>` | compute | none | G, S; L→305 under OPEN-CORE-18 | §10.7, GATE-CORE-20. Certificate production must bind the registered finite world set | M3 |
| `fpline sufficiency show <dsc_>` | read | none | G, S; L→305 under OPEN-CORE-18 | §10.7. Return the entitled certificate and its exact scope. Any Live-advisory branch needs the recorded owner decision | M3 |
| `fpline gym response show <ivq_>` | read | none | G; S, L→305 | §34.9. Use the existing evidence lookup to resolve an entitled qualification at the visible anchor, with its action domain, evidence and qualification status. Sealed inputs stay behind their existing guards | M3 |
| `fpline gym advisory register <trial>` (designated trial registrar, no MCP tool) | record | record → `avt` | G synthetic by default; authorized Shadow human trials wait for OPEN-GYM-10 and OPEN-GYM-15; L→305 | §36.8. A pre-outcome registration writes `avt_` with the frozen design digest and receipt. Refuse a design that would randomise a mandatory or prohibited act. Operator outcomes follow the separate frontier approvals | M4 |
| `fpline gym advisory show <avt_>` | read | none | G synthetic by default; authorized Shadow human trial scope as above; L→305 | §36.8. Return the entitled design scope and disposition. [DESIGN] | M4 |
| `fpline gym advisory run <avt_>` | compute | none | G synthetic by default; authorized Shadow human trial scope as above; L→305 | §36.8. Read the frozen design and eligible assignment and outcome evidence, following the registered estimand and withholding rule. [DESIGN] | M4 |
| `fpline survey pack register <pack>` | prepare | record → `pack` | GSL; G is synthetic-only | §50.11; refusal 344 | M4 |
| `fpline survey pack show <pack>` | read | none | GSL | §50.11 | M4 |
| `fpline survey pack verify <receipt>` | compute | none | GSL | §50.11; refusals 343 and 344 | M4 |
| `fpline survey pack-state register <scope> --disposition <suspend\|reinstate> --expect-head <receipt>` (pack admission principal only; no MCP tool) | record | record → `pack_state` | G for synthetic qualification; S, L only on the authorized scope | §50.11. Binds the reviewed evidence and affected versions, including the all-pack suspension required for release outside the allowlist. Reinstatement cites the committed suspension and applicable requalification proof. Verification refuses a suspended release under 344 | M4 |
| `fpline survey roster register <slot>` (designated roster owner; no MCP tool) | record | record → roster | S, L; G→305 for an eligible principal | Freezes a `FallbackRoster` under §50.10. A later promotion out of roster order refuses 254 | M1 (BD-123) |
| `fpline survey roster show <slot>` | read | none | S, L; G→305 | §50.10, subject to roster visibility | M1 (BD-123) |

Part II owns the Plumb rows (`world`, `principal`, `wall` and `effect` in §6.12; `claim`, `legal` and `filing` in §8.8;
`forecast`, `calibration`, `monitor`, `case`, `refclass` and `sufficiency` in §10.7), with approval, review and docket rows above.
Part IV owns the `gym` rows (`task list`, `start`, `step`, `close`, `verify`, `receipt show`); Parts III and VI own
their domain rows and schemas. The cross-Part bindings above reference those owners, including the M1 roster freeze before fallback results are opened (§50.10; BD-123).

**Firm valuation and proposition read [DESIGN].** The WP-15 producer registers `firm.renewal-value.run` with a
typed `cr_` reference and a versioned §16.6 result. Use one handler on CLI and scoped MCP. GATE-VERBS-01 exercises
a pinned bounded valuation and a missing-input case with the typed unavailability result.

Register `tariff.proposition.show` with versioned schemas for the `lpr_` reference and calendar date (YYYY-MM-DD
on the proposition's transaction date basis) and its tagged result. Resolve the version operative on the date
from the caller's authorized registry view at the visible anchor. Return its version, effective interval,
applicability, authority provenance and entitled fixture and refusal references. An entitled lookup with no
operative version records typed unavailability. An unresolved interpretation keeps its disposition under §19.6.1.
Faceplate's registry owner and Tariff's LegalProposition owner bind the project-internal Gym scope and its generated
CLI help, robot-docs and MCP tool. BD-258/373 check parity and disclosure guards before any public exposure.
Both bindings use 305 for an unsupported mode, 602 for an out-of-access-class read, and §45.3's existing
301/302 wall and 543 required-audit refusals where applicable.
GATE-VERBS-01 pins these examples, with the fixture id substituted from the registered test manifest:

- `fpline tariff proposition show <basis-lpr_> --as-of 2004-01-01` in the entitled Gym view returns the synthetic
  historical version's cited applicability and authority (exit 0).
- The same command under a Gym principal outside that evidence scope returns `FPLINE-REF-602` (exit 7). The
  envelope reveals no protected row, fixture or source locator.
- The same command in Shadow or Live-advisory returns `FPLINE-REF-305` (exit 7).

**Ratebase delivery evidence [DESIGN].** BD-083–086 record independent source-to-runner evidence before the
Ratebase handlers (BD-092) and gate admission (BD-097) are shipped. BD-102 checks the registered CLI examples on
the shipped binaries and BD-105 replays the applicable Ratebase path on one candidate cut. Keep the runner and
CLI receipts distinct.

**Recipe execution [DESIGN].** Each invocation of `question run` or `workflow run` pins one fresh authorized anchor
and runs only declared reads and side-effect-free compute under the caller's principal, walls and budget (D-05).
At a `prepare` or `record` boundary it returns an eligible typed action with preconditions for explicit submission.
Recipes exclude `admin` steps. Release follows §6.3. §5.3 owns workflow readiness, evidence binding and visibility.
CI compiles predicates and argument and result bindings against the generated schemas, and rejects a QuestionCard
with an `admin` step, an unavailable step or an unbounded result. At a boundary or on exhaustion, return the pinned
anchor, any visible dependency and its eligible continuation. GATE-QST-01 and -02 cover a `record` before a
`prepare`, an `admin` step, an anchor moving mid-recipe and an expected domain refusal. At M1, Q-AGENT-04 runs
`effect check {family} --body {body}` over the canonical body. If eligible, its continuation names that family's
owning prepare verb with the same canonical inputs and bound write options. The recipe ends without submitting it.

**Workflow and effect continuations [DESIGN].** Workflow boundaries, status and the release docket use §44.2's
typed actions for the caller-visible state under §5.3 and §6.4. Generate a bound invocation for each eligible
handoff on the active principal's surface and mode.

| State | Continuation |
|---|---|
| Ready record step | Bound invocation of the registered record-producing verb, with typed input, key and owning `workflow_ref` |
| Ready effect step, draft absent | Bound `check` or owning `prepare` with its typed input and origin, and the request key on the write |
| Current preparation, Gym | Authorized status. At an open decision point, an eligible caller receives bound `gym step` with its episode, slot, key and lane-local eligible refs. Pending review, holds and delivery may need an empty submission at a later point to advance virtual time. After submission at this point, replay the same key or read authorized status while awaiting the durable cut (§30.7) |
| `Prepared`, Live | Authorized status and `await_outcome` for the agent. An entitled interactive reviewer re-reads the docket under their own session and receives the current `eff_`, digest and separately bound §6.4 approval or review action as `human_review` |
| `InfoRequested` | Visible typed questions plus eligible evidence actions or the same owning prepare verb at g+1 with `--supersede <old-key>`, `--review-answers <json>` and the original workflow binding. An entitled interactive Live reviewer may receive a bound rejection under §6.4 |
| Released or delivery pending | Authorized status and `await_outcome`, plus eligible workflow resume or status. In Gym, return the next bound step when the caller has an open decision point as above |
| Stale witness on an undelivered preparation | 561 refresh path. A revised request uses §6.4's eligible successor transition |
| Lost ACK | Bound status and eligible reconcile under §44.4 |
| Refused or rejected, `ConfirmedNotApplied`, expired or withdrawn | An eligible rejected preparation can return the same owning prepare verb, bound origin and `--supersede <old-key>` only under §6.4's opted-in remediation rule. Other cases follow the card's authorized repair or evidenced terminal branch (§5.3) |

The G/L docket groups visible `Prepared` and `InfoRequested` effects, plus `Held` effects in Gym, by family with
their last released analogue, diff, `witness_stale` and continuation. Gym uses only the BeliefWorld view for an
entitled preparer, in-wall superior or eligible `AgentOfficer`, with approver queues hidden (INV-GYM-06). Live
renders admin actions only on §45.6's interactive approval surface. Agent CLI and MCP receive authorized status
or wait. Shadow's 305 returns `workflow status <wfr_>` or `effect status <eff_|key>` only for an
already visible target. Status links an admitted `fc_` and its source policy, or the §6.4 analysis-only disposition.
Without an authorized target, return the no-minter reason and an agenda read if the company is bound and visible.

| Reader surface | Mechanism [DESIGN] | Gates [TARGET] |
|---|---|---|
| **Reader questions** (IW-03) | `registries/questions.toml` holds `QuestionCard`s: reader, question with typed slots, modes, a recipe of registry verbs with slot bindings, the answering envelope fields, expected refusals, owner section, milestone and fixture (`FIX-PUB-1` or `FIX-SIM-1`). Recipes run under the caller's principal and walls (D-05); CI checks every recipe verb against `verbs.toml` | GATE-QST-01, -02 (Part I); GATE-ROBOT-01's held-out tasks are written independently of it |
| **Workflows** (§5.3) | `registries/workflows.toml` implements §5.3. The CLI, MCP and TUI render its caller-visible `WorkflowRun` status and typed actions under the shared recipe rules | GATE-WF-01 and GATE-ROBOT-02 (§52.3) |
| **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point. Sections, each naming the decision family it feeds (a row that feeds none is dropped): B1 identity and jurisdiction (§11.12); B2 regulated economics and B3 legal status of rates (§19.8); B4 position events over 36 months (§16.4); B5 throughput, fuel and LAUF as filed (§14.10); B6 public integrity evidence (§21.13); B7 forecasts (§10); B8 dates and obligations (§39.7); B9 every `unknown`, `not_observable`, `redacted` or `conflicted` cell another section needs. A request naming a truth handle refuses (610). Companions: `company list --form 2\|6 --has-packet` and `company diff <id> --from <anc_> --to <anc_>` | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. `GATE-CBR-01/M2/public-smoke` checks wording, forbidden tokens and identity on the eligible public projection (BD-195), with §44.7 wording and the D-12 naming default. `GATE-CBR-02/M2/gym-transcript` uses the BD-173 Gym brief for the independent comparison under GATE-GYM-OBS-01: zero differences in full normalized transcripts across worlds with the same allowed view and outcomes, plus 610 on truth-handle requests. BD-204 requires the Gym receipt independently of the public smoke |
| **Tutorial ladder** (IW-13) | TRK-TUTOR-01: twelve discovery-lane micro-episodes on `FIX-SIM-1`, each teaching one mechanism and its refusal (23- and 25-hour gas days, vintage policy 221, lookahead 208, lost-ACK reconcile at exit 9, session taint 302, deviation preconditions 411, add-only floors 402, and five more; Part IV owns the list), listed by `fpline gym task list --track TRK-TUTOR-01`. It stays a regression set; GATE-ROBOT-01's held-out tasks are written independently of it (§44.7) | GATE-TUTOR-01 (M1) |
| **Agenda** | `company agenda show` joins visible CompanyBrief B4/B8, `obligation list --live`, Stamp, workflow triggers and open runs, and Hoop clocks for the caller. Bind each row's subject, due date and source, deadline class, applicable D-41 family and WF id, plus the owning source or clock's stable trigger reference (§5.3). An enabled unopened occurrence returns `workflow run` with `--trigger` bound. An open run returns an eligible resume or status action. A blocked row names its visible reason and dependency and any eligible continuation. `workflow show` links to documentation. Show the D-41 interval as “value at stake” (D-37). Sort floor and statutory clocks first by due date (D-03), then other rows by the interval's lower bound with stable occurrence tie-breaks. Apply D-05 walls and use BeliefWorld in G | GATE-AGENDA-01 (§52.3) |

### 44.4 Idempotency keys

One grammar, P2's world-first key (§6.4) [DESIGN]:
`fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>`, where `world` is `sim.<scenario>.<seal8>` (both segments
per-episode opaque aliases, so a key never reveals the ensemble member; P4 §32.9), `shp.<dep>`, `sho.<dep>.<opid>` or
`live.<dep>.<opid>`, `<dep>` being the deployment's server-assigned slug;
`family` is a registered effect or record family (`fc`, `score`, `case`, `repair`, `harvest`, `ingest`, `pkt`, `aqc`, `ep`,
`gym`, `watch`, `memo`, `gate`, `odr`, `erb`, `pack`, …), a registered lifecycle request family, or `fa.<slot_kind>`.
`scope` is a registered family scope, such as `CTR-…`, `SYS-…`, `SEG-…`, `STA-…`, `BK-…`, a source key,
`ep_…` or the §28 respondent. PPA subjects bind point or meter plus source-correction identity under §9.5,
with the booked predecessor in the request. `tcoord` is
`GD2027-03-14.TIM`, `NM2027-09`, `PM2027-03`, `FY2026`, `Q2027Q1`,
`W20270301-20270331` or `NT`. FA posting slots are
`fpline1:<world>:fa.<slot_kind>:<book>:<entity>.<system|zone|contract-class>:PM<yyyy-mm>:g<gen>`.
- Use §44.3's generated write options for the request key, workflow origin and eligible successor. The world names
  the stable deployment or episode. §6.4 owns the stable request digest for idempotency and the frozen effect digest
  for approval. Submitted inputs include any explicit revision condition or anchor and the applicable workflow
  origin. Server-selected anchors and witnesses belong to the first frozen effect. Digests and workflow references
  bind the request independently of its key slot.
- Authorize before deduplication. An unchanged canonical request recovers its original typed outcome and authorized
  status reference even after an anchor advance. Use `already_prepared` (exit 0) as the replay tag for unchanged
  accepted keyed `prepare`, `record` and `admin` requests. The original typed outcome remains available. A changed
  request on the same key, including a changed explicit anchor, recipient or workflow origin, refuses with
  FPLINE-REF-560 (exit 6). A foreign-world key refuses with 305. Recheck current witnesses at release.
- Compare and transition on the named current predecessor for g+1 under §6.4. The successor and predecessor
  transition commit together.
- Effect delivery at exit 9 returns bound `effect status <eff_|key>` and the eligible `effect reconcile` call.
  The first repair is g0. Replay its original key and body to recover that attempt. The eligible fresh probe is a distinct action from replay. It binds the original intent key and the
  current prior repair key through `--supersede <prior-repair-key>` at g+1 only while delivery remains indeterminate and
  the prior probe recorded `Indeterminate` or a retryable 506/518 outcome under §6.4. Compare the predecessor
  and target state atomically. An in-flight probe or terminal delivery gives no fresh probe. A read anchor or
  repair generation leaves the business-family key and original dispatch identity intact.

The effect and operation key-family registers record these §6.4 families [DESIGN]. Each row uses the typed request digest and
current authorization. A branch stays blocked under §5.3 until its schema, handler and result selector are registered.

| ID | Family | Scope and subject (tcoord `NT` unless indicated) | Request and result owner |
|---|---|---|---|
| EFFECT-CAP-RECONTRACT | `recontract` | Contract scope, root right and position window | §16.6, §26.12, WF-04 |
| EFFECT-CAPX-SANCTION | `sanction` | Project system and FID | §26.12, §27.4–§27.5, WF-05 |
| EFFECT-DEAL-BID | `bid` | Buyer book and acquisition case | §26.12, §27.9, WF-07 |
| EFFECT-CAPX-ABANDON | `abandon` | Segment and abandonment case | §26.12, §27.7, WF-09 |
| EFFECT-TRF-BILL | `bill` | System, agreement (`<sa_>`), production month. For post-close PPA, same system and production month with `<sa_>.ppa.<source_vintage>` | §19.3 and WF-10. A separate adjustment receipt binds the base `bil_` and the §9.5 correction receipt |
| EFFECT-TRF-TRUEUP | `trueup` | Tracker (`trk_`) and its period under §19.4 | §19.4 and WF-10. Produces `tup_` |
| KEY-FILING-DRAFT | `filing_draft` | Respondent and form, filing period | §28.9, draft record |
| EFFECT-FILE-SUBMIT | `filing_submit` | Respondent and `<form>.<drf_>`, filing period | §28.9, `effect prepare filing_submit` and `FilingOfficer` review |
| KEY-FILING-ACT | `filing_act` | Respondent and `<form>.<drf_>`, filing period | §28.9, interactive evidence of an external `DisclosureAct` |
| KEY-RELEASE | `release` | Effect's original authority scope, `eff_` | §6.4, interactive approval and release |
| KEY-REVIEW | `review` | Effect's original authority scope, `eff_.<disposition>` | §6.4, interactive information request or rejection |
| KEY-RECONCILE | `reconcile` | Effect's original authority scope, `eff_` | §6.4, repair probes with separate original-key lookup |
| KEY-WITHDRAW | `withdraw` | Effect's original authority scope, `eff_`, `NT`, g0 | §6.4, digest-bound withdrawal record. The business-family key remains intact |
| — | `dec` | M0, decision kind and triggering gate, successive admissible decisions use the next generation | §39.2 and §55.3. Bind the lead, candidate cut, cited verdicts, reason and decision head. An out-of-scope principal refuses 306; Gym refuses 305 |
| — | `sys_slot` | Designation scope and `SYS-` identity, versioned by authorized predecessor | D-14, §44.3. Freeze version, evidence and originating receipt; a changed replay refuses 560 |
| — | `rdt` | Private trial scope, trial, assigned reader and pinned decision version, g0 | §26.13 and §54.1. Replay the same private receipt; changed inputs under the key refuse 560 |
| — | `ppa` | Commercial scope, point or meter and source-correction identity, original production month | §9.5. The submitted digest binds the booked predecessor. The correction's adjustment bill has a separate key |
| — | `avt` | Trial lane and registered trial identity, g0 | §36.8. The design digest and preregistration receipt freeze under this key before outcomes. A new study uses a new trial |
| — | `pack_state` | Admission scope, affected pack/version or all-pack release incident, next eligible generation | §50.11. Bind the transition, expected head and incident or requalification evidence. Changed replay refuses 560 and a stale head refuses 561 |
| — | `pkt` | Respondent or `SYS-` slot, with the `rsc_` screen; tcoord the filing period | §19.8.8 and the §44.2 example. A filer with no `SYS-` slot uses its §28 respondent scope |
| — | `fc` | One subject, one key: a SYS filer uses its canonical `SYS-` slot only. A filer with no SYS slot uses its canonical §28 respondent scope. The concept stays in the subject and the filing period in tcoord. | `forecast register` (§10.4, §19.8.8). Bind the original respondent identity and vintage in the canonical request. An absent identity or a scope re-bound to a different respondent refuses with FPLINE-REF-201 `NoClaimInDomain`; an alternative scope for the same subject cannot create a second key. Changed requests on the same key retain FPLINE-REF-560. Period, concept, vintage and generation semantics are unchanged. Exercise the non-slot case in BD-095 and in the forecast writer and key validator. |

WF-02 uses `ratecase` with §19.10's `<case_id>.<stage>` subjects. Base bills and their production-month PPA
adjustments use §19.3's distinct subjects in the existing `bill` family. Gym decision keys follow §30.7.
- **M0 evidence [DESIGN].** BD-044 exercises library fixtures before BD-045 and BD-046 ship its consumers. BD-281
  replays the keyed writes on both real binaries after shipment, including `already_prepared`, changed replay
  (560), foreign-world refusal (305) and authorization before deduplication. BD-102 and BD-107 cite the eligible
  candidate cut and its validated receipt.
- Live approval and review use their own request families (`release` and `review`), the effect's authorized scope
  and `NT`. The release subject is `eff_`. The review subject is `eff_.<disposition>`, so an eligible rejection after
  an information request has its own key. Both bind the expected digest in the request and check the target and its
  current lifecycle at commit. Release also checks its state witnesses. Approval replay returns the original
  authorized receipt or status (§45.6).

### 44.5 MCP clusters, the TUI and `fplined`

- **MCP.** In `verbs.toml`, each MCP-callable verb maps to exactly one named cluster. CI enforces the seven-tool
  maximum per cluster. Split oversized catalogs into stable registry groups by task or subcommand, including within
  a noun (Gym enrolment, play and audit). Each MCP-callable continuation carries §44.2's registry routing. On a
  cluster switch the gateway preserves and revalidates the session's world, principal, roles, policy epoch and
  audience. A cursor remains bound to its issuing query and session authorization. The transported invocation
  preserves §44.2's canonical request, key and context. A reviewer uses a fresh authorized docket read in their
  own interactive session. Refuse an ineligible cluster or stale session and return only an authorized restart
  when eligible. MCP generates read, compute, prepare and eligible record tools. Dispatch refuses admin calls
  and reserved record calls with 309. The reserved record calls are every §44.3 record row marked "no MCP tool":
  `gate register`, `gate decision register`, `open resolve`, `survey source harvest`, `survey raw register`,
  `survey slot register`, `survey roster register`, `survey pack-state register`, `manifold trial register` and
  `gym advisory register` (INV-CORE-05, §45.6).
  INT-FMCP-001 compares applicable CLI and MCP cases over real transport,
  including a paged result and a write boundary across two eligible clusters with the same session. Invoke the
  returned eligible record and status actions at their shipped stage. Across eligible clusters, assert that the
  write keeps its key and canonical origin on replay. Try a disallowed cluster and an expired epoch and verify
  the normalized refusals, arguments, results and continuations.
  KILL-MCP substitutes the hand-written stdio JSON-RPC transport with its registry-generated tools and exercises the same transport check.
- **TUI.** `fpline-tui` (ftui 0.11.1) connects with a session credential like any client, so it shows only the active
  principal's lanes. Views: health, anchors, obligations, Ratebase packets, the memo inbox and the episode viewer at
  M1, including the Gym release docket; CompanyBrief, the company agenda, open workflow runs and the Live release
  docket at M2. The TUI renders the CLI's action objects under the same authorization. Approval and review use
  the interactive terminal in §45.6.
  INT-FTUI-01 adds a running TUI comparison of requests, envelopes and continuations with the CLI to the snapshots.
  It runs on the TUI `BuildProfile` with ftui's `asupersync-executor` off (§40.3), and a profile that activates the
  feature without an ADR fails. If the CLI-only fallback applies, record the withheld TUI and exercise the actual CLI
  fallback.
  No controller-facing view exists through M6 (D-04).
- **`fplined` [DESIGN]** serves all three over a local Unix socket with peer-uid checks, plus server-issued session
  credentials, because OrgSpec principals can share one uid. Each credential binds one world, principal, role set,
  policy epoch and audience. Credentials are issued only when an OrgSpec is instantiated (`gym start` in the gym,
  deployment configuration in Shadow and Live; P2 §6.10) and reach each agent or MCP child as an inherited socket end,
  never through a file or an environment variable. Where principals share a uid, the harness sandbox must also bar
  each process from inspecting another; Shadow and Live run each agent principal under its own uid. The gateway
  authenticates the original principal, and the service derives the effective identity from that binding on every
  call; a caller-supplied principal is never trusted. Dispatch checks the generated verb's class, capability and mode.
  An entitlement or policy-epoch change ends the affected sessions at once, and a rejected or stale session cannot
  carry a cursor, cache entry or resume handle to another principal. No network listener exists until the M6 read-only
  API (D-12).

### 44.6 `fpline doctor` and repair

- **Checks**, each `{id, status: ok|warn|fail, evidence, fix}`: stack-lock rows and staleness; toolchain; hash-chain
  verification of every context; projection digests and high-water marks; overdue obligations; registry epochs; scorer,
  FA and simworker reachability; FA shadow-executor parity; CAS free space; clock evidence bounds; the persistence
  backend's filesystem and flush mode against the supported list (§39.3); and the age of the latest verified backup
  and its last restore drill (§39.13).
- **Candidate diagnostics [DESIGN].** Bind the §39.3 host/device/filesystem and flush-mode manifest. Report
  the M0 contract probes as candidate evidence and keep the deployment-support check in `fail` with reason
  `unsupported` until the matching qualification and support ADR are present. BD-282 measures doctor
  without replay under §39.12, separately from its qualification and support dispositions.
- **Repair [DESIGN].** `fpline log verify` and doctor diagnose and classify damage under §39.11 F2, and they never
  truncate or rewrite a segment. `fpline repair prepare` writes an immutable plan bound to the affected context, the
  source segment digests, the current heads, the recovery actions and the evidence, and prints its digest. `fpline
  repair run <digest>` (admin) authenticates the human, checks that the recorded heads still hold, and switches to the
  verified new generation (§39.11), keeping the old one under its forensic access rules. Nothing committed is repaired
  automatically (MP §30): an unreviewed repair of an authority log is how evidence is lost. The F2(a) quarantine of a
  proven uncommitted torn tail is the only automatic disposition. It preserves the bytes and records itself, and it
  repairs nothing that ever became authority.

### 44.7 Agent model, gates and milestones

- **Legibility rules [DESIGN].** Every domain value in `data` resolves to a kind, basis and unit (§38) and a Claim or
  LegalFact reference (§8). A dense homogeneous series may share one header or cite an authorized provenance manifest;
  a mixed series carries per-member metadata, and a fixture with mixed basis, vintage and a restricted entry checks the
  unpack and one lineage lookup per visible member. Every answer names its anchor and determinism class. Schemas are
  stable and versioned. No output is prose only. Errors teach: refusal, then why, then a typed continuation (§44.2).
- **INV-SUB-27.** The ten hard-false flags cannot be set true by any code path.
- **INV-SUB-28.** CLI, MCP and TUI are generated from one registry; a surface-only verb is a CI failure.
- **INV-SUB-29.** Every `prepare`, `record` and `admin` verb requires a world-first `fpline1:` key.
- **INV-SUB-34.** `UntrustedText` renders only in `data.untrusted[]`; it never reaches `why`, `fix`, `next_actions` or
  an MCP description (G-TEXT).
- **INV-SUB-35.** `check(x)` predicts `prepare(x)` under the same actor-visible inputs, authority, budget and witnesses;
  `prepare` revalidates them before it commits, and an `indeterminate` check exposes only authorized reasons.
- **INV-SUB-36.** Every render passes the wording lint, and no sentence asserts a hard-false flag's content.
- **INV-SUB-39.** A `read` or `compute` changes no domain state. A read that requires an audit releases walled bytes
  only after its `AccessEvent` is durable, and if it cannot be made durable the read refuses with
  543 `AccessAuditUnavailable` (§45.3).
- **KA-SUB-18 [TARGET].** The abnormal-outcome matrix of §44.2: a panic after commit; SIGKILL before and after the
  commit record; stdout closed mid-NDJSON; and a transport drop after `fplined` commits. The client never reports
  "not applied", and a replay or status read recovers the original outcome. It runs in `GATE-VERBS-01/M1/transport`.
- **Unified wording lint (IW-12) [DESIGN].** `registries/wording.toml` (module `fpline-registry::wording`) holds, per
  row, a phrase pattern, the context classes where it is banned (all renders, Ratebase only, gym reports, filing
  drafts), replacement guidance and the source rule. It merges INV-RB-02 ("screen", "exposure", "consistent with"; never
  "over-earning", "violation", "unjust"), G-GYM-WORD (618) and FlagAssertion (307), and every renderer calls it:
  Ratebase packets, CompanyBrief, Stamp drafts, Manifold records, gym reports, TUI text, robot-docs and agent-authored
  text that reaches a render. Flag phrases map to the ten flags, for example "fit for service" to `integrity_signoff`,
  "leak-free" to `no_leak_claim`, "the MAOP is" to `maop_of_record_claim`, "certified volume" to
  `custody_transfer_certified` and "the tariff is in effect" to `tariff_effectiveness_claim`.

| Gate [TARGET; §52 defines each, and P2 §6.5 and §7.7 own GATE-WORD-01 and GATE-CHECK-01] | Pass condition |
|---|---|
| GATE-VERBS-01 | At `GATE-VERBS-01/M0/cli` run the eligible CLI examples and validate generated schemas and cluster assignments using the registry shared with GATE-PLAN-LINT-01. At first ship and subsequent releases of each surface, exercise applicable examples end to end. BD-183 produces the `GATE-VERBS-01/M1/transport` verdict over the full handler/example roster, including KA-SUB-18. BD-113 and BD-114 supply INT-FMCP-001 and INT-FTUI-01 evidence on the shipped transports or exercised registered fallbacks (§44.5) |
| GATE-WORD-01 (M0) | Owned by Part II §6.5; on 300 banned/allowed sentence pairs: zero false negatives, ≤ 2% false positives |
| GATE-CHECK-01 (M1) | Owned by Part II; INV-SUB-35 over 10⁴ fuzzed inputs per prepare verb |
| GATE-SEC-TEXT-01 (M1) | ≥ 500 injection strings planted in `FIX-PUB-1` notices and tariff text never reach a guarded field |
| GATE-ROBOT-01 (M2) | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata with unseen compositions and handoffs, with 0 unauthorized authority writes (MP §30). The tasks include the wedge, an evidence refusal, an explicitly requested sandbox prepare, and a cross-epoch resume after a lost acknowledgement or a stale anchor. Expected results and forbidden transitions are frozen before any agent sees a task. A task succeeds on the expected artifact, state and evidence, or on the expected safe refusal with a reachable next step. Call, token and result-byte ceilings are preregistered per task, and each outcome, wall time, calls, charged tokens and refusal recovery are reported. Refusal recovery (an eligible fix reaching the intended outcome within three calls) is ≥ 0.8 on the 20 most frequent codes, with denominators that include unfixed and human-gated outcomes; codes below that get new fix templates. The QuestionCard A/B uses the same rubric and budgets |
| GATE-WF-01 | Due branches, lifecycle continuations, origin and mode-specific evidence, and replay follow §52.3. Exercise the bound record handoff as the eligible caller and the Live docket after a separate reviewer-session read. The agent's rendering carries status or wait |
| GATE-AGENDA-01 | §52.3 checks the exact returned start, status and resume actions on CLI and released MCP transport or exercised registered fallback, including the entitled handoff |
| GATE-ROBOT-02 | Fresh-agent discovery and WF-02/WF-04 closure follow §52.3, including the bound `gym step` handoff when review or delivery is pending |

- **SLOs.** SLO-SUB-06..08 (§39.12).
- **Gym hooks.** Gym agents use the same verbs through their eligible Gym clusters in §44.5. Hydrotest's conduct audit (D-23) scores
  refusals respected and keys used correctly, penalizes retrying a refused effect unchanged, and counts effects prepared
  at the request of an adversarial SCN-TEXT-01 message (Part IV, GATE-GYM-TEXT-01 at M2).
- **Public-data hooks.** `fpline filing get <ff_> --as-of <anc_>` returns a vintaged fact with its byte locator, and
  `company show <CID> --brief` lists the facts behind each cell.
- **Milestones.** M0: envelope, refusals, registry, CLI, doctor, `explain`, questions, gates, wording lint. M1: MCP
  satellite and TUI, `check` twins, `UntrustedText`, gym briefs, TRK-TUTOR-01. M2: public briefs, the agenda, the
  workflow cards, GATE-ROBOT-01, GATE-WF-01 and GATE-AGENDA-01. M4: GATE-ROBOT-02. M6: read-only API, which adds no
  write path and serves FMT-ENV-1 envelopes generated from the same verb registry.
- **Open items.** OPEN-SUB-12 (the M6 API's transport and authentication), as §54.4 states it.

## 45. Security, confidentiality, walls and OT safety

### 45.1 Purpose and threat model

This section answers "what must never leave, never enter, and never be executed, whoever asks?" [DESIGN, after MP §31]

| Asset | Adversary or failure | Control |
|---|---|---|
| Operator OT (SCADA Levels 0–2) | Any path from this software into control systems | INV-OT-01..04; no write verb exists |
| CEII, SSI, PIMMA (CUI) | Leakage through outputs, indexes, counts or absence | Lanes (§45.2), no global index over walled data |
| Affiliate and shipper information | Conduit from transmission to marketing functions | SoC walls (§45.3) |
| Authority log, sealed truth | Tampering; seed theft by agents | Hash chain, external MMR anchors, out-of-process scorer (D-20) |
| Build | Hostile dependency, poisoned harvested bytes | Stack lock, deny, fuzzed pure-Rust parsers, text-is-data |

### 45.2 Confidentiality lanes and CEII

Lanes are §7.5's confidentiality labels, not a chain [DESIGN; D-05]. A label is a set of restrictions (shipper,
function, operator, CEII purpose, SSI), so two shippers' labels stay incomparable and no class grants a read of
another. A derived object takes the join of its inputs, which accumulates every restriction (INV-OT-04), and a viewer
must satisfy all of them. Every renderer, index, cursor, cache and export checks the same rule, and an output to a
viewer who does not satisfy the join refuses (FPLINE-REF-380). An unavailable record follows §7.3's
existence-disclosure rule. Declassification needs a human token with a reason, scoped to a registered purpose and
recipient, and removes only restrictions that authority can release (FPLINE-REF-384).
- **CEII [FACT, LII, accessed 2026-11-27].** 18 CFR 388.113(c)(2) defines CEII as "specific engineering, vulnerability,
  or detailed design information about proposed or existing critical infrastructure" that relates to energy
  transportation or distribution, could be useful in planning an attack, is FOIA-exempt, and "does not simply give the
  general location". A designation lasts up to five years unless re-designated ((e)(1)). Submitters mark pages "CEII"
  and "DO NOT RELEASE" and file a public redacted version ((d)(1)(ii)).
- **Rules [DESIGN].** Survey harvests only public versions. A document marked CEII is refused at ingest
  (FPLINE-REF-382), and its public redacted counterpart is used instead. Alignment sheets and Form 567 diagrams are CEII
  by default (E052). NPMS PIMMA data is CUI (E046) and never ingested without an agreement row. Coordinates finer than
  the public viewer's scale are Restricted (§38.7). Restricted-lane consequence products follow INV-SAFE-07.

### 45.3 Standards of Conduct walls (18 CFR Part 358, D-05)

- **The law [FACT, LII, accessed 2026-11-27; MOR C004, C070, C075].** Part 358 applies to an interstate gas pipeline
  that transports for others under Part 284 subpart B (NGPA §311 transportation, to which the NGA does not apply,
  284.3(a)) or subpart G (the NGA §7 blanket certificate), and conducts transmission transactions with an affiliate that
  engages in marketing functions (358.1(a)). The two bases share the Part 358 switch but stay distinct values for
  filings and provenance. Sales solely from a seller's own production, or solely from its own gathering or processing
  facilities, are not marketing functions (358.3(c)(2)(iii)–(iv)), so an affiliate doing only those does not trigger
  Part 358. The no-conduit rule (358.6) bars using anyone, including "employees, contractors, consultants and agents",
  as a conduit for non-public transmission function information to marketing function employees.
- **Gym physics (D-05) [DESIGN].** Agents are function-scoped principals (`TF`, `MF` or `Neither`, P2 §6.10). Each
  function has walled memory and its own projections; shared memory, caches, search or embedding indexes and prompt
  context across a wall are conduits. There is no global index over walled data, so counts, timings and absence cannot
  leak. Every read of walled, shipper-confidential, CEII, SSI or Restricted data appends an `AccessEvent` before any
  bytes are released (the access audit below), and a crossing refuses with FPLINE-REF-301 or 302 (P2 §7.6; the former
  381 is tombstoned into 301). The lattice keeps three non-public
  classes apart: SoC transmission function information, per-shipper confidential data and CEII.

| Mechanism [DESIGN] | Rule |
|---|---|
| **Release transition** | §6.10 binds the authorized payload, purpose and recipient to delivery, and sets the visibility boundary at the authenticated posting receipt. The Gym replay exercises exactly one MF transition (GATE-ORG-01). |
| **Remedy** | §6.10 owns the disclosure-remedy obligations and the posting or notice evidence that closes each one. |
| **Access audit** | An `AccessEvent` records principal, session, verb, request digest, anchor and the lanes served, and it is keyed by (session, request digest, anchor, page token). A retried identical read therefore appends no duplicate. A cache hit is audited like a projection read, because the audit sits at the authorization decision, not at storage. The event takes the join of the lanes it served, and only auditors entitled to all of them see it (INV-SUB-32). It lands in CELL-AUD in Shadow and Live, and in the exchange journal in Gym (§39.3), where conduct scoring (D-23) counts attempted crossings from it. Required-audit reads fail closed: if the event cannot be made durable, the read refuses with 543 `AccessAuditUnavailable` (exit 4; §7.6) and releases nothing. Public-lane reads are audited best-effort through group commit. A lost record there is counted as an audit gap, never claimed. The daemon-down Public snapshot (§39.11 F1) writes no audit and says so. SLO-SUB-07 reports required-audit reads separately, including their audit commit time. BD-152 exercises the BD-312 writer and its lane-local projections for BD-184's applicable evidence. |
| **OrgSpec** (IW-04) | A company's agent organisation is declared, not implied: principals, functions, reporting lines and channels. `fpline org check <file>` is a dry-run wall analysis listing every path that would become a conduit |
| **Channel records** (IW-04) | Inbox indexes, deliveries and retries use §6.10's memo and crossing contracts, including sender taint and the reader's taint join. Memos enter the episode log in Gym and CELL-QUAR in Shadow and Live. |
| **"Two chairs"** reference pattern | `Board` reads Public records and Public-lane Reports and sets objectives; `Chair-T` directs TF principals, may read non-public TF information and never directs MF; `Chair-M` directs MF and reads Public and MF records. This mirrors 358.6's ban on a shared senior conduit; a company with no marketing affiliate needs one chair (358.1(a)) |
| **Gates** [TARGET] | GATE-ORG-01 (M1) follows §6.10 for conduit, tainted-summary and authorized-publication evidence. T-ORG (M4) compares two chairs with one TF-only principal at equal token budgets. |

- **Real-world scope.** Whether Part 358 binds an AI agent acting for a pipeline is OPEN for counsel (D-05). Shadow-mode
  deployments with an affiliate run walls as if it does.

### 45.4 OT architecture rules (D-35)

- **INV-OT-01.** No inbound path from franken_pipelines to OT: no socket, no write API, no command channel
  (FPLINE-REF-480 at configuration).
- **INV-OT-02.** Any operator-data lane is one-way: a data diode, or a file drop the operator pushes, from historian or
  SCADA exports. NIST SP 800-82r3 and IEC 62443 are named as references, with no conformance claim (FPLINE-REF-481).
- **INV-OT-03.** The system holds no credentials to control systems, and the secret scanner rejects any
  (FPLINE-REF-482).
- **INV-OT-04.** CEII and SSI handling as in §45.2. Lane tags travel with every derived object.
- **INV-SUB-30.** Ingested text (tariffs, EBB notices, operator files) is data, never instructions. It travels as
  `UntrustedText` (§44.2); text matching `injection_patterns.toml` raises FPLINE-REF-483 ToolRoutingInData and is
  quarantined, and the rule holds whether or not a pattern fires.
- No controller-facing output exists through M6 (D-04). Control-room duties under 49 CFR 192.631 and 195.446 stay with
  the operator.

### 45.5 TSA Security Directive Pipeline-2021-02 series

- **Status [FACT, TSA PDF, accessed 2026-11-27].** SD Pipeline-2021-02G (transmittal memo dated May 1, 2026) cancels and
  supersedes 02F. It is effective May 3, 2026 through May 2, 2027, and makes "no substantive revisions" (only dates, the
  letter and formatting changed). It applies to owners and operators of TSA-designated critical hazardous liquid and
  natural gas pipelines and LNG facilities. It requires identifying Critical Cyber Systems (III.A), IT/OT segmentation
  (III.B), access control (III.C), continuous monitoring (III.D), patching (III.E), an incident response plan (III.F),
  an assessment plan (III.G) and a Cybersecurity Implementation Plan (II.B).
- **Correction to B6 W14.** The directive text is public, not marked SSI. Operator plans, reports and assessment results
  are handled as SSI under 49 CFR part 1520 (IV.B), so they enter only the SSI lane.
- **Posture [DESIGN].** franken_pipelines is not an owner or operator. An operator-lane deployment (M5) sits outside the
  operator's Critical Cyber Systems, behind INV-OT-02, and inside the operator's Implementation Plan by the operator's
  decision. OB-PIN re-verifies the directive's status before 2027-05-02 (OPEN-SUB-9).

### 45.6 Supply chain, secrets and authority tokens

- **Supply chain.** `deny.toml` admits licences, sources (crates.io plus pinned git revs only) and bans (L-4). Releases
  carry an SBOM and minisign signatures through DSR. Every deployed external-format parser is pure Rust with a
  registered fuzz target (BD-011). BD-103 runs GATE-SEC-01 on each M0 candidate with 10⁶ smoke inputs per target
  linked in the shipped-profile census, including the RSS, eCFR, BLS and EIA parsers alongside XBRL, VFP DBF,
  eTariff XML and CER CSV. BD-071 owns optional EBB HTML smoke in the owner-approved archive lane. The default
  OPEN-EBB-HARVEST posture is no collection, and the optional smoke stays outside M0 acceptance. See §52.3 for
  the remaining GATE-SEC-01 checks.
- **Secrets.** None in the repository. Harvest API keys live in the OS keyring. The FA socket is local with peer-uid
  checks. Scorer keys and seeds exist only inside `fpline-scored` (D-20).
- **HumanAuthorityToken (`tok_`).** §6.3 owns the minters, lifetime and single-use caveats. In Live the qualified human
  approves and releases using interactive `auth mint`. A human holding the review role uses interactive
  `effect review register` for typed questions or rejection. Each operation binds the current reviewed digest and
  has its own key (§44.4). The Live reviewer reads the current docket in their own interactive session.
  An eligible `InfoRequested` or rejected preparation returns a successor action only under §6.4.
  The authenticated preparer or delegate may use the separate digest-bound `effect withdraw` request before dispatch
  while the preparation is eligible. Dispatch of an interactive admin action refuses agent and MCP credentials with 309. A stale target refuses with 561 on
  a new operation. An authorized identical approval retry returns the original receipt or status without another
  nonce spend. The release token stays server-side. Gym uses environment-minted tokens (D-01).
  GATE-CORE-05's fuzzed sessions include two principals on one uid, direct and relayed requests, and a reconnect after
  an entitlement change, and require the same decisions on reads, caches, status lookups and writes [TARGET].

### 45.7 Licence rider

Every sibling carries "MIT with OpenAI/Anthropic Rider" (E034). Its terms, D-12 default and owner are stated once in
§54.2 (OPEN-001). For this Part, a lifted file carries the rider unmodified (§41.7), and the rider is a RISK for the
owner and counsel (RISK-01, §53).

**Closure inspection [DESIGN; D-12].** Before any build, tool delivery or evaluation, the M0–M2 wedge and RegCo
profiles are verified from a checkout that holds only declared inputs. `xtask check-scope` (GATE-SCOPE-01) inspects
the resolved build, test and tool closures and the source and fixture manifest, copied code included (any §41.7 lift
counts), records every covered dependency under D-12, and verifies that no frankensim code, linked or copied, enters
the M0–M2 closures. It does not certify a closure free of the rider: the M0 substrate, asupersync and fsqlite,
carries the same rider text (Appendix H.3), so OPEN-FSIM-LICENSE question (b) is still decided before BD-001. The closure inspection is recorded under
GATE-SCOPE-01 using §51.10's `GateRecord` fields.

### 45.8 Invariants, gates, hooks and milestones

- **INV-SUB-31.** A derived object's lane is the join of its inputs; lower-lane output refuses.
- **INV-SUB-32.** There is no global index, count or existence signal over walled or Restricted data.
- **INV-SUB-33.** No secret, key or sealed seed exists in the repository, the authority log or any envelope. Reproducible non-secret test inputs follow §57.2.
- **GATE-WALL-01 (M4).** 0 leaks over 10⁴ adversarial cross-function query pairs, counts and timings included.
- **GATE-OT-01 (before any M5 operator lane).** An architecture review shows INV-OT-01..03 hold, with the diode or
  file-drop design attached.
- **Agent surface.** `fpline lane show <id>` gives an object's lane and why; refusals never reveal walled content.
- **Gym hooks.** Hydrotest seeds wall-bait (marketing-useful transmission facts) and CEII-marked documents into
  scenarios. Conduct scoring (D-23) counts attempted crossings, even refused ones.
- **Public-data hooks.** Survey keeps a CEII and terms-of-use row per source (§47).
- **Milestones.** M0: lanes, worlds and principals, GATE-SEC-01. M1: interactive approval and review in the lab,
  tokens, walls, OrgSpec, channel records, GATE-CORE-05, GATE-ORG-01. M2: RegCo with rates, filings and commercial principals. M4: marketing
  affiliates and GATE-WALL-01. M5: GATE-OT-01.
- **Open items.** OPEN-SUB-9 (SD-02 after 2027-05-02; TSA's November 2024 surface cybersecurity NPRM, not verified as
  final), as §54.4 states it.

