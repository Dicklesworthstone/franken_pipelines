## 15. Hub: markets, supply/demand, basis and origination

Crate: `fpline-hub` (class E; Cx-free pure functions; D-27 keeps `Cx` out of domain crates). Sources: R6 §5, §15,
§16.1; DR L104–121, L517–521; B3 §5.7 (H-B3-7, narrowed in §15.3.1); B2 §8.5; MOR P03 C17(c). Regulatory text
cited in this Part was read from the eCFR versioner API, Title 18 edition of 2026-11-24 and Title 49 edition of
2026-11-12, on 2026-11-27 (tagged **[V-eCFR]**). Primary sources fetched and read on 2026-11-28 for review round
5 are tagged **[V-R5]**:
- FERC's order of 19 January 2006 in PL02-6-001, 114 FERC ¶61,042 (71 FR 4362–4364, FR Doc E6-941);
- Eastern Gas Transmission and Storage, 195 FERC ¶61,218 (CP25-528-000, issued 18 June 2026), n. 46;
- 18 CFR 284.7(e) in the official 2025 CFR and in the eCFR edition of 2026-11-24;
- 11 U.S.C. 365 (U.S. Code 2024 edition, govinfo);
- the EIA-191 instructions (OMB 1905-0175, expiring 07/31/2027; the reginfo.gov copy expiring 06/30/2024 has the same
  disclosure text);
- the blank FERC Form 2, p.220;
- EIA's glossary entry "barrels per calendar day" and its "Basics of Underground Natural Gas Storage";
- Texas Eastern's FT-1 service agreement with Consolidated Edison, filed 2021-11-01, Exhibit B;
- Ruby Pipeline's GT&C §10.3, version 5.0.0, effective 2023-05-22;
- the Plains GP Holdings 2025 Form 10-K note "Inventory, Linefill and Long-term Inventory".

The URLs are listed in `planning/review/R5-dispositions-P3b.md`. Arithmetic marked `R5-sims` is reproduced by the
numpy-only scripts in `planning/review/R5-sims/P3b/` (`python3 -I <script>`).

### 15.1 Purpose and the questions it answers

Hub is the market world around the pipe. It produces the prices, demand and supply that drive every commercial
decision in Firm (§16), Gasday (§17), Batch (§18), Tariff (§19) and Openseason (§27). Hub owns no asset and takes no
regulated action. For pipeline owners, almost all of its value is to the shipper (B3 §5.7); D-38 and D-42 (as
amended by AM-50) bound what an owner can do with it.

| Q-id (IW-03) | Reader | Question Hub answers | Recipe (milestone) |
|---|---|---|---|
| Q-MKT-01 | Agent (gym, any role) | What is the price and basis path, and what do I know about it at `as_known_at`? Which shippers want which paths, and how much would they pay? | `hub basis show`; `hub population show` (M1) |
| Q-MKT-02 | Agent (recontracting, §16) | What is a path's spread-option value against its maximum recourse rate, so will the incumbent renew, turn back or let the right lapse? | `hub spread-value run` → the shared `firm renewal-value run` handler (§16.6), composed on matched market evidence (M2) |
| Q-MKT-03 | Agent (open season, §27) | Is demand pull (LNG feedgas, power burn, exports to Mexico) strong enough that shippers would sign precedent agreements? | `hub demand run` (M4) |
| Q-MKT-04 | Reality lane (§36) | Which hub and flow forecasts can be registered before a public source resolves them? | `hub demand run` → `forecast register` (M2) |
| Q-MKT-05 | Rates analyst | Which basis value stays with the capacity holder, and which part, if any, reaches the owner through an authorized negotiated formula (INV-MKT-02)? | `hub basis show`; `tariff capture show` (M2) |
| Q-MKT-06 | Agent (capital, §27) | Does this investment move cleared prices enough that a price-taker valuation misstates its rent (§15.3.5)? | `hub spread-value run` under both price modes (M4, GATE-MKT-03) |

Hub is two things at once [DESIGN]. In the gym it is a **world driver**, a sealed generator the agent cannot read
(INV-GYM-06). In Shadow and Live-advisory modes it is a **forecast target**, scored on the reality lane (D-26).

**[DESIGN] Q-MKT-02's M2 composition.** BD-185 consumes the registered Firm handler on a pinned RegCo single-corridor
case. Bind the eligible Hub spread-value Claim and its path, cut, term, entitlement, fuel and fee basis to the same
`cr_`, expiry `pev_`, governing rate and contract vintages, and capture evidence used by §16.6. Cite the exact
input versions and digests, the anchor and the replay result. Use the authorized policy-visible inputs from the same
market draw for any price-linked lines, with §15.3.1's owner/holder allocation. Record unavailable scope when the
inputs do not match. The recipe is additive evidence. Renewal calibration follows OPEN-CAP-3's uncalibrated default.

### 15.2 Objects and records

| Object (prefix) | Fields | Notes |
|---|---|---|
| `HubNode` (`hub_`) | name; physical anchor (`PT-` or `NODE-` list); pipelines touching it (CID list); price unit and currency (USD/MMBtu; CAD/GJ for AECO); index publisher; licence tag | One per pricing point. Examples: Henry Hub, Waha, AECO, Chicago Citygate, Dominion South, Katy, Agua Dulce, Carthage (DR L117) |
| `PriceSeries` (`prs_`) | hub; source (EIA dnav, CER, CFTC, licensed index); frequency; publication lag; vintage; licence; sha256 of each harvest | Licensed series carry a taint that blocks publication (INV-MKT-04) |
| `BasisClaim` (`bas_`) | (hub k, reference hub h, gas day or month); value b; evidence class; interval; method | A Claim (D-07), never a LegalFact |
| `MarketDraw` (`mkd_`) | scenario-index member id; price mode ∈ {`PriceTaker`, `MarketClearing`} (§15.3.5); Henry Hub path; basis paths; NGL purity prices; crude and differentials; power; weather (HDD/CDD); freeze-off shocks; under `MarketClearing`, the exogenous supply and demand curves, outages and competitor-policy draws instead of fixed prices | One draw per episode member, shared by every price-linked line (INV-MKT-01) |
| `DemandNode` (`dmd_`) | class ∈ {LDC, power, industrial, LNG feedgas, export (Mexico/Canada), storage injection}; delivery `PT-`; EIA plant code or terminal id; match confidence to pipeline name | EIA-860 pipeline names are free text, so the match is a Claim (R6 §5.14) |
| `SupplyNode` (`sup_`) | basin; receipt `PT-` set; production forecast (`fc_`); decline-curve family; freeze-off sensitivity | Forced by EIA STEO, EIA-914 and state data |
| `ShipperAgent` (`shp_`) | type ∈ {LDC, power generator, producer, marketer, LNG offtaker, industrial, asset manager}; policy family id; parameters (sealed in the gym); credit class; affiliate flag; function attribute (D-05) | The shipper population model (§15.3.4) |

### 15.3 Mechanisms

#### 15.3.1 Basis is congestion rent; the capacity holder keeps it unless an authorized formula shares it

Let P_h,d be the price at hub h on gas day d, and let a path run from h to k with in-kind fuel fraction f and usage
rate u. A shipper holding firm capacity earns, per Dth delivered:

  m_hk,d = P_k,d − P_h,d / (1 − f) − u

**[DESIGN]** The **benchmark** value of one Dth/d of firm capacity on the path is the strip of daily spread options

  v_hk = Σ_d E[ max(m_hk,d, 0) ]

over the contract term, scaled by a right's deliverable entitlement. It exercises each day with that day's prices
known, so it bounds what a policy earns. A policy's value is priced on the information it holds at each nomination
or release decision, against its best usable alternative (substitute paths, shortfall exposure, partial release,
retention), with dated cash discounted on one currency and fee basis. Both values are reported, never merged.
*Why:* a holder that nominates before prices settle, or lacks timely gas supply, cannot earn a spread it did not
anticipate; *alternative beaten:* the strip alone as the capacity value.

When the path is unconstrained, competition between holders drives basis b_kh,d = P_k,d − P_h,d down towards the
variable cost P_h,d · f/(1 − f) + u. When the path is constrained, basis exceeds that cost, and the excess is a
scarcity rent.

That rent goes to whoever holds the right: the firm shipper, or a replacement shipper through release (proceeds
credited under 284.8(f) [V-eCFR]). It does not go to a pipeline that charges a recourse rate, because that rate is
capped at the maximum however scarce the path becomes. A filed negotiated rate can move part of the rent: the
owner keeps the formula's payoff, not the spread.

The negotiated-rate lineage [FACT V-R5]:
- On 9 July 2003 (104 FERC ¶61,134) FERC barred negotiated rates priced on gas basis differentials. A pipeline paid
  above its maximum rate could gain by withholding capacity to widen basis.
- On 19 January 2006 (114 FERC ¶61,042, ¶7) it decided "to again permit the use of gas commodity basis
  differentials in negotiated rate transactions without regard to the existence of a revenue cap". It relied on
  four safeguards (¶¶10–11), and investigates manipulation case by case:
  - the rule that capacity goes to maximum-rate bidders;
  - the filing and notice of every negotiated agreement;
  - its own monitoring;
  - NGA §4A.
- A certificate order of 18 June 2026 still cites the policy through the 2006 orders (195 FERC ¶61,218, n. 46).

B3 §1 #14 recorded only the 2003 step.

**[DESIGN] The rule (AM-50).** A basis-linked negotiated rate is neither universally prohibited nor presumed
authorized.
- Its availability is a `LegalProposition` (§19.6.1). It is resolved per transaction from the operative
  negotiated-rate policy version, the pipeline's tariff authority and filed agreement, the recourse alternative and
  any controlling order. §19.3 owns the statement.
- The authorized formula and its beneficiary are modelled explicitly. Its payoff is evaluated on the same draw as
  every other price-linked line (INV-MKT-01).
- A capacity holder's uncontracted spread-option value v_hk is never pipeline revenue. v_hk reaches the owner's
  recontracting decision only by two routes, and never as a direct owner revenue line (INV-MKT-02):
  - evidenced shipper willingness to pay under the applicable rate instrument (§16.3.5);
  - an authorized formula's own payoff, with its `cat_` (§19.7.3).
- Withholding stays a refusal and an audit whatever the formula (FPLINE-REF-727, §16.7).

*Why:* the old categorical bar removed a lawful family of contracts from the recontracting, expansion and
rate-design comparisons, and pointed the gym's optimiser at a distorted opportunity set. *Alternatives beaten:*
treating the 2003 bar as current, or crediting the owner with the whole spread.

**[HYP] H-B3-7, narrowed (AM-50).** B3 refuted commodity optionality as an interstate owner-value source partly
because basis-linked rates were barred. With the bar gone, the narrower hypothesis is this:
- on interstate open-access service, owner-capturable basis value is bounded by the payoff of authorized negotiated
  formulas, net of each shipper's option to take the recourse rate instead;
- it stays small beside holder value.

It is tested per system through `CaptureAttribution` on the negotiated agreements read at M4 (§19.11). It is neither
assumed true nor reversed into "the owner captures the spread".

Waha shows the constrained case. Its daily price went negative on 17 days in 2019, 6 in 2020, 1 in 2023 and 49 in
2024, and in 2026 it ran a record negative streak [FACT V-S: pgjonline.com and boereport.com via search,
2026-11-27]. That is a Waha-to-Gulf spread far above the variable cost P_h · f/(1 − f) + u: takeaway is full, so
the rent sits with Permian takeaway holders. Hub encodes it as scenario family `SCN-MKT-TAKEAWAY` [DESIGN].

#### 15.3.2 Demand: power burn, LNG feedgas, LDC and exports

**[DESIGN]** Daily demand at node j is:

  D_j,d = D_base,j(season) + β_HDD,j · HDD_d + β_CDD,j · CDD_d + D_power,j,d + D_LNG,j,d + D_exp,j,d + ε_j,d

- **Power burn.** D_power,j,d = Σ over plants p at node j of HR_p · G_gas,p,d (heat rate × gas generation). The
  shape comes from EIA-930 hourly generation by fuel (from July 2018), receipts and firm/IT contract type from EIA-923
  page 5, and plant-to-pipeline links from EIA-860's pipeline-name fields [FACT, R6 §5.14]. HR_p is a Claim per
  plant, fitted from EIA-923 fuel against generation [DESIGN].
- **LNG feedgas.** D_LNG = Σ over terminals of nameplate × utilisation_d, where utilisation follows maintenance
  calendars, DOE export data and an outage process. EIA reported feedgas of about 15.1 Bcf/d in May 2025 [FACT V-S,
  EIA Natural Gas Weekly Update via search, 2026-11-27]. EIA has suspended parts of that report at times, including
  the LNG-receipts section in October 2025 [FACT V-S, same]. The series is therefore a source with gaps, logged as
  `not_observable`, and never interpolated silently.
- **Exports to Mexico** use EIA exports by point of exit (22 Mexican exit points) as monthly boundary conditions
  [FACT, R6 §5.15].
- **LDC** demand is weather-driven and peak-designed. The peak day matters more than the average, because it sets
  firm contracting (the peak-day filing under 284.13(d)(2) [V-eCFR]).

#### 15.3.3 Supply and production forecasts

**[DESIGN]** Basin receipts are S_b,d = Σ over well vintages v of q_v,0 · D_v(t) + Q_new,b,d − Q_shut-in,b,d (DR
L150), with Arps-type decline D_v.
- At pipeline scale, Hub forces receipts from public forecasts: EIA STEO (DR L9 quotes about 113 Bcf/d of 2026 US
  dry gas [FACT V-S]), EIA-914, state data (R6 §13) and the CER (R6 §16.1).
- Freeze-offs are drawn jointly with demand. A Uri- or Elliott-type event cuts receipts and raises demand on the
  same days, a joint-draw case that independent marginals would miss (R4 §7.10).

#### 15.3.4 The shipper population model

Each `ShipperAgent` runs a policy from a declared family. The parameters are drawn from priors in the gym, and are
calibrated or elicited in Shadow mode. **[DESIGN]** The families and their calibration sources:

| Decision | Policy form | Calibration source |
|---|---|---|
| Renew at expiry or ROFR | compare the incremental term PV of keep, release, bypass and exit, with matched rate, reliability and credit terms; a ROFR match is capped at the applicable maximum (§16.3.5) | P6's `RightSpellPanel` (§49.7), built from keyless posted 284.13(c) quarterly snapshots of Form 549B scope (OPEN-DLV-6; needs shipper identity, ΔE-2; OPEN-CAP-3), with continuation, same-id extension, renewal, partial turnback, expansion, assignment, disappearance and unknown disposition kept apart, joined to matched tariff and agreement terms where available; never raw row differences, and bounds where the transition is not identified; KMI's 7-year remaining life (B3 §1 #18) |
| Release | compare net bid proceeds plus retained recall value with foregone use or substitute cost; the reservation charge stays with the releaser unless the pipeline agrees otherwise (284.8(f)), so it is common to both branches; prearranged versus biddable mix | 284.13(b) transactional postings: archival backfill only, after owner approval, since `OPEN-EBB-HARVEST` defaults to no collection (D-13, OPEN-DLV-8; MOR C008, C093); otherwise synthetic regimes |
| Nominate | Timely share, intraday revision rate, imbalance tolerance | EBB scheduled quantities by cycle, on the same posture |
| Contract type (power) | firm or interruptible | EIA-923 contract type [FACT, R6 §5.14] |
| Credit | credit-event hazards by rating class (§16.3.7), drawn conditional on the same `MarketDraw`, because a price spike can raise replacement value and counterparty distress at once | public ratings; elicited |
| Sign a precedent agreement | sign if the PV of expected spread over the term exceeds the PV of the negotiated or recourse rate plus credit cost | open-season results in 10-Ks and certificate orders |

The Shadow population differs structurally from any model the agent can read (INV-MKT-05; B2 §8.5 lists "strategic
shippers with bypass options").

#### 15.3.5 Price-taker and market-clearing modes (C-22, X-04)

**[DESIGN]** Every `MarketDraw` declares a price mode.
- **`PriceTaker`** is the default, and the only mode qualified through M3. Prices are exogenous, one draw is shared
  by every price-linked line (INV-MKT-01), and no action can move them. That makes 1c.1-type index manipulation
  impossible in the gym rather than merely detectable (§31.5).
- **`MarketClearing`** solves prices on each alternative's own network.
  - Alternatives share the exogenous draws: weather, production, demand curves, outages and competitor-policy
    draws, each keyed to its exogenous event identity (§30.7, GYM-E13).
  - They do not share cleared prices, flows or scarcity values. Those follow from each alternative's physical and
    legal envelope.

Holding basis fixed after a project relieves a bottleneck counts scarcity rent that the project itself removes.

A two-node fixture shows the size of the error [HYP inputs; arithmetic in `R5-sims` `c22_market_clearing.py`].
Supply is P_h = 1.5 + 0.002 Q and demand is P_k = 6.0 − 0.004 Q, in $/Dth with Q in thousand Dth/d. The link
costs $0.10/Dth.
- At 500 the link binds, with a basis of $1.50 and a scarcity rent of $1.40/Dth.
- Adding 100 cuts the scarcity rent to $0.80. The new capacity earns $80k a day, not the $140k a fixed basis
  predicts, a 75% overstatement. Incumbent holders' rent falls from $700k to $400k a day.
- A competing 100 cuts the new capacity's rent to $20k a day.
- Above the unconstrained flow of 733.3, more capacity leaves prices unchanged.
- A formula passing half the scarcity rent to the owner moves $350k a day from holder to owner. Total surplus stays
  at $1,450k a day.

**[TARGET] The market-clearing program**, gated by GATE-MKT-03 (M4):
- **First implementation.** A two-source, two-market network with one binding link, storage and a few contracts,
  whose convex clearing is solved independently of the production solver. The caller supplies neutral S0 inputs:
  inventory, opening and terminal conditions, capacity and signed dated ratchets (§20.2), contract quantities
  and priority constraints, and the qualified link envelope. Bind each input to its units, support, vintage,
  evidence cut and originating receipt. BD-249 exercises S0 storage and BD-216's contract evidence. At M6,
  BD-261 also binds the certified compression and linepack `DeliverabilityEnvelope`s (§16.3.1; §55.12).
  An absent or ineligible input withholds clearing on that scope. Hub uses the caller's records under §42.3.
- **Outputs.** Scarcity value, tariff payment and owner-captured cash are separate columns, each with its `cat_`.
- **Conduct.** The manipulation audit (1c.1, D-23) judges conduct and intent separately. An ordinary economic effect
  of lawful capacity is not manipulation. Withholding (FPLINE-REF-727) is audited in both modes.
- **Scope.** Equilibrium multiplicity, nonconvex commitment and strategic behaviour are reported as scoped results
  or as a set of equilibria. They are never forced into one price path.
- **Before it qualifies.** A capital analysis whose decision could move prices reports the `PriceTaker` scope
  limitation and a congestion-feedback sensitivity. An impact test shows where the price-taker approximation is
  adequate (§27 consumes it).
- **Suite expansion.** Refining demand and inventories, LNG diversion and gas–electric reliability join in the
  post-M6 frontier lane (§55.12). Siblings exchange typed boundary flows, compositions, entitlements,
  prices and clocked events, and each keeps its own process and dependency boundary.
- **Kill or retirement.** `MarketClearing` is withheld if either check fails, and capital claims then stay
  price-taker with the sensitivity (OPEN-MKT-3):
  - the independently solved fixture cannot be reproduced;
  - the impact test cannot separate adequate from inadequate price-taker cases on the registered fixtures.

### 15.4 Invariants, guards and refusals

| ID | Rule | Reason |
|---|---|---|
| INV-MKT-01 | Every price-linked line in an episode reads the same `MarketDraw`: revenue, fuel valuation, cash-out, POP settlement, power cost. No line draws its own price. Under `MarketClearing` (§15.3.5), alternatives share the exogenous draws and each line reads its own alternative's cleared prices. | Common random numbers; mining's "same price draw as revenue" (R4 §5.5) |
| INV-MKT-02 | Basis and spread value go to the capacity holder's column. A part reaches owner value only through a cited clause (INV-TRF-01). That is either evidenced willingness to pay under the applicable rate, or the payoff of a negotiated formula whose authority resolves (§19.3; FPLINE-REF-704). It is never the holder's whole spread option. | B3 §5.7; 114 FERC ¶61,042 ¶7 (AM-50) |
| INV-MKT-03 | A Hub forecast is a Claim registered before its outcome exists. It is `ModelledUncalibrated` until the reality lane has scored it. | D-26; E005 |
| INV-MKT-04 | Licensed data (NGI, Platts, Argus, ICE, CME) carries a licence taint that propagates to every derived object. Nothing tainted enters a published or shared artifact. | R6 §15 ("Do not build on CME, ICE or Platts redistribution") |
| INV-MKT-05 | Shipper, market and price-path generators in the Shadow ensemble differ from every model the agent can read. | INV-GYM-06; B2 §8.5 |
| INV-MKT-06 | A link from a demand node to a real plant or terminal is a Claim with a match confidence. It is never asserted as a fact. | EIA-860 free text (R6 §5.14) |

Guards: **G-MKT-LICENCE** blocks any export whose lineage holds a licence-tainted series; **G-MKT-DRAW** refuses an
episode in which two price-linked lines resolve different draws. Refusals use 2xx (a stale or tainted series) and
3xx (a price-trading action by a transmission-function principal; the owner role has no trading verbs, D-05). Hub
defines no 7xx code. Anti-manipulation (18 CFR 1c.1) is audited after the episode for shipper and marketer roles
(D-23), because intent to move an index is context-dependent. 1c.1(a)(2) creates no reporting duty (MOR C036).

### 15.5 Agent surface

| Verb | Inputs → outputs | Effect class |
|---|---|---|
| `fpline hub series list --hub waha --from 2024-01-01` | hub, range → `prs_` rows with vintage and licence | read |
| `fpline hub basis show --path waha:henry --as-known-at 2026-11-27` | path, date → `bas_` Claim with interval | read |
| `fpline hub spread-value run --path <h:k> --term 2027-11/2032-10 --fuel <cr_>` | path, term, fuel source → v_hk distribution (Claim) | compute |
| `fpline hub demand run --node <dmd_> --horizon 30d` | node → demand forecast | compute; registering it is `fpline forecast register` |
| `fpline hub population show --cid C000581 --as-of 2025Q2` | system → shipper mix by type, MDQ and expiry (from keyless posted 284.13(c) snapshots of Form 549B scope) | read |

Every output carries the knowledge state and evidence class, and `--schema` prints the NDJSON schema (§44).

### 15.6 Gym hooks

| Element | Sealed truth (scoring process) | Agent observes |
|---|---|---|
| Price path | the `MarketDraw` daily path for every hub | daily prices at real publication lag; a synthetic forward curve = sealed expectation + noise |
| Weather | daily HDD/CDD | the same, plus a forecast with skill decaying over 1–15 days |
| Demand and supply | node-level demand; basin receipts; freeze-off shocks | EIA-style weekly and monthly aggregates; EBB-style scheduled quantities; the weekly storage report |
| Shippers | policy family and parameters | only actions: nominations, releases, renewal notices and bids, through postings (MOR P03 C13) |

Physics: price formation, the generators and shipper behaviour. Under `PriceTaker` an owner-role agent cannot move
prices. Under `MarketClearing` its lawful physical decisions change cleared prices, and its conduct is audited
separately (§15.3.5). Audited after the episode: manipulation by marketer roles (1c.1), and withholding by any role
in either mode. Scored: the forecast-skill column (CRPS on price and flow distributions according to the representation and elicited-object rules in §33.7; AM-43); Hub values reach the owner column
only through Firm and Tariff capture (INV-MKT-02). The price-path generator is one structural axis of the Shadow
ensemble, K ≥ 12 (B2 §8.5).

### 15.7 Public-data hooks

| Source | Use | Access |
|---|---|---|
| EIA Henry Hub daily spot (`rngwhhdD`, from 1997) | reference price; reality-lane target | free; sourced from LSEG, with redistribution terms unstated (R6 §5.15; OPEN-MKT-1) |
| EIA Natural Gas Weekly Update | regional hub prices, LNG feedgas | free; sections are sometimes suspended |
| EIA Weekly Natural Gas Storage Report | weekly regional inventory; reality-lane target every Thursday | free CSV/JSON (R6 §5.8) |
| EIA-930, EIA-860, EIA-923 | power-burn shape, plant–pipeline links, firm/IT contract type | free (R6 §5.14) |
| EIA STEO, EIA-914, Natural Gas Monthly | production and demand forcing | free (R6 §5.6–5.7) |
| CER key-point throughput (gas daily, oil monthly), commodity statistics, export prices | Canadian boundaries; AECO-linked flows | Open Government Licence (R6 §16.1) |
| CFTC Commitments of Traders | positioning features | free, no token (R6 §15) |
| ISO fuel mix (CAISO, NYISO, MISO with no authentication) | hourly gas-burn shapes | free (R6 §15) |

### 15.8 Known-answer tests and gates

- **KA-MKT-01** [TARGET]. The demand identity closes for one balancing authority-month: Σ plant burn from EIA-923
  equals the EIA-930 gas generation × fitted heat rate, within the fitted interval. Failures are packets, not plugs.
- **GATE-MKT-01** (reality-lane skill) [TARGET]. Hub registers D-26 forecasts of two series: the EIA weekly storage
  change, and a CER daily series that passes D-14's persistence-headroom test: Viking Emerson I (SYS-GAS-2,
  provisional, with `OPEN-SYS-GAS-2-FALLBACK`). Each counts only if its commitment precedes both the target period's
  start and the earliest public disclosure of that exact observation, each cutoff tested on its own evidence under
  the preregistered identity rule; a later snapshot never restarts the clock (D-26, §19.8.7). The forecasts must beat
  persistence on median CRPS over ≥ 26 counted weekly resolutions (§52.3 governs a count shortfall), and planted
  controls must fail. Daily and weekly families are scored separately, each under D-26's floor of 35 eligible
  resolutions a year (§19.8.7). If they do not beat persistence, Hub stays a scenario generator only and publishes no
  forecast-skill claim.
- **GATE-MKT-02** (population calibration) [TARGET, M4]. On NBPL's 549B (P7 C-18), the synthetic shipper mix must
  reproduce the 549B distribution of MDQ by shipper type and expiry year, within the 549B quarter-to-quarter
  variation. The posted 284.13(c) index is keyless and inside the firewall (OPEN-DLV-6; OPEN-CAP-1 is resolved). The distribution is
  taken over the `RightSpellPanel`'s deduplicated rights (§49.7), never over raw path rows. One right on two path
  rows counts once.
- **GATE-MKT-03** (market clearing) [TARGET, M4]. Six checks must pass before `MarketClearing` supports any capital
  claim:
  - the §15.3.5 fixture is reproduced by an independent solver;
  - expanding a binding link weakly reduces its scarcity component;
  - expanding a nonbinding link leaves prices unchanged;
  - a competing expansion lowers the first project's recontracting value;
  - a basis-linked formula changes owner and holder shares without creating surplus;
  - the price-taker impact test separates adequate and inadequate registered capital fixtures at the preregistered materiality.

  The fixture evidence also reports storage displacement, an islanding or cold-snap case and any equilibrium multiplicity (§52.3). Exogenous shocks stay paired across every policy. A failure leaves `MarketClearing` withheld
  (§15.3.5).

### 15.9 Milestones

| Milestone | Hub deliverable |
|---|---|
| M0 | none; the dependency firewall (D-12) keeps Hub out of the wedge |
| M1 | the `MarketDraw` schema and a stationary price-path generator for the first playable synthetic company; the reality-lane forecasters frozen by digest, with their first counted EIA and CER registrations (BD-136). The early filing-registration child follows §19.8.7’s separate target-start cuts. [DESIGN] The first counted EIA weekly commitment precedes the storage week starting Sat 2027-05-22, the latest start that leaves ≥ 26 resolutions by Tue 2027-11-30 [HYP: each report is released on the Thursday after its Friday week-end] |
| M2 | RegCo's market axis: ≥ 3 structurally distinct generators; scored reality-lane registrations on the EIA weekly storage report and the qualified CER daily series, continuing from M1 |
| M3 | CER-forced demand and supply nodes for the D-14 slots: Alliance (SYS-GAS-1), Viking (SYS-GAS-2) and Keystone (SYS-LIQ-1) |
| M4 | the shipper population model calibrated to 549B; LNG and power demand pull for open-season scenarios; `MarketClearing` on the two-node fixture and GATE-MKT-03 (§15.3.5) |
| M6 | multi-system campaigns with joint weather, freeze-off and price shocks; `MarketClearing` with caller-bound S0, contract and certified-envelope evidence (§15.3.5) |
| post-M6 frontier | coupled refining, LNG-diversion and gas–electric markets (§15.3.5; the lane P7 and P8 define) |

### 15.10 OPEN items

- **OPEN-MKT-1** (owner). EIA's hub prices are sourced from LSEG with unstated redistribution terms. May derived
  basis series appear in any shared artifact? The default is the §54.4 rule for OPEN-MKT-1: only operations with a recorded compatible grant under §47.5 are available (INV-DATA-10).
- **OPEN-MKT-2** (owner). Does the gym include shipper and marketer agent roles, for which basis is the main value,
  as well as the owner role? This is MOR P03 C17(c) and B3 §12.1. "Most money" is role-relative.
- **OPEN-MKT-3** (lead; requested id). `MarketClearing` must settle four things:
  - the equilibrium concept;
  - the admissible strategic-behaviour models;
  - the demand-curve and elasticity sources;
  - the materiality threshold of the price-taker impact test.

  The default is `PriceTaker` with a congestion-feedback sensitivity. It blocks GATE-MKT-03 only.

## 16. Firm: capacity rights and contracts

Crate: `fpline-firm` (class K; Cx-free). It holds the capacity-right algebra, the `PositionEvent` calendar, the
contract-term grammar, credit, gathering commitments and precedent agreements. Sources: MOR P03 C5, C6, C10, C14; B3
§5.2, §6, §8.1, §8.5; R6 §3.2, §3.8; [V-eCFR] 284.7, 284.8, 284.9, 284.10, 284.12(b)(1)(ii), 284.13(b)–(c), 284.221.

### 16.1 Purpose and the questions it answers

B3 adjudicated recontracting (H-B3-2) and expansion (H-B3-4) as transactions in **one object, the capacity right**
(B3 §6). Recontracting re-issues rights, expansion issues new rights backed by new steel through precedent
agreements, and a cancelled project is a right that dies before issue.

D-39 therefore makes the `CapacityRight` ledger and the `PositionEvent` calendar the first commercial objects, ahead
of any CosShadow-based output. D-38 explains why: owner value moves at dated position events, as the NBPL scenario
shows (up to about $8M a year of operations against its recontracting stakes [HYP, scenario]). D-38 admits
event-to-operations multiples only with a reconstructable numerator, denominator, scope and cohort; KILL-TRF-ORDER
tests the ordering (§19.9).

| Q-id (IW-03) | Reader | Question | Recipe (milestone) |
|---|---|---|---|
| Q-CAP-01 | Agent (owner role) | Which rights expire when, which are ROFR-eligible, and what renewal price can the market and the max rate support? | `firm ladder show` → `firm rofr check` → `firm renewal-value run` on the bounded §16.6 inputs or a recorded unavailability disposition (M1). The market-input recipe is Q-MKT-02 |
| Q-CAP-02 | Agent (shipper role) | What may I release, segment, recall or flex, and what does it cost me? | `firm right show`; `firm release prepare` (M1) |
| Q-CAP-03 | Scheduler (§17) | What is each nomination's priority class, and is it within an exercisable entitlement? | `firm right show` (M1) |
| Q-CAP-04 | Rates analyst (§19) | Which billing determinants are contracted, at which rate basis? | `firm ladder show`; `tariff band show` (M1) |
| Q-CAP-05 | Acquirer (§27) | What is the contract ladder's weighted remaining life and expiry cliff? | `firm ladder show`; `company show --brief --section B4` (M2) |

### 16.2 Objects and records

Every object below except `DeliverabilityEnvelope` is a **LegalFact** (D-07; MOR P03 C3), constituted by an act: an
executed contract, a posting under 284.13(b), an award, a billing or payment, or a filed tariff. Claims about renewal
odds or value cite these records and never mutate them (INV-CAP-07). The envelope is a physical Claim that an
issuance cites.

| Object (prefix) | Fields |
|---|---|
| `CapacityRight` (`cr_`) | contract `CTR-` id; parent `cr_` (null for a pipeline-issued root); kind ∈ {firm transport, firm storage, released temporary, released permanent, segmented}; holder (party, affiliate flag, asset manager, function attribute); rate schedule (e.g. FT-1); path (ordered directed `SEG-` list); primary receipt and delivery `PT-` sets; entitlement profile E(s, τ): a piecewise quantity over effective intervals on a declared `TimeBasis` (§16.3.1; seasonal allowed), with its authorized exercise profile (for example, filed hourly fractions) and daily-total constraint; storage MSQ, MDIQ and MDWQ where applicable; term [start, end); rate basis ∈ {max recourse, discounted (rate, conditions), negotiated (formula reference and `LegalProposition` version, §19.6.1)}; ROFR {eligible, notice window, clause}; recall terms (for releases); `JurisdictionalBasis` (§11); legal status ∈ {active, suspended, in cure, insolvency proceeding, disposition disputed, assumed or assigned, terminated, expired} (§16.3.7); the `DeliverabilityEnvelope` it was issued against (`dve_`, §16.3.1); issuing act (`lf_`); source `ff_` list; bitemporal `as_effective` / `as_known` |
| `ServiceAgreement` (`sa_`) | `CTR-` id; shipper; rate schedule; executed date; term; evergreen and rollover terms; non-conforming flag; negotiated-rate agreement reference; credit support (`crd_`) |
| `Release` (`rel_`) | releasing `cr_`; replacement shipper; prearranged or biddable; bidding exemption ∈ {asset manager, retail access, > 1 year at max rate, ≤ 31 days, none}; segments; quantity; term; rate form (reservation or volumetric); recall terms; bid window; award rule; posting references |
| `PositionEvent` (`pev_`) | kind (§16.4); date (gas day or calendar date, with clock); linked objects; legal source; value-at-stake Claim; the Manifold decision record it opens (`rcd_`, `red_`, `oss_`, `fid_`, `abn_`; D-41) |
| `CreditPosition` (`crd_`) | party; creditworthiness basis; collateral held; months of reservation charges equivalent; project share for new construction; guarantor; exposure (billed, unpaid, collateral shortfall); credit-event history, each event a dated `pev_` with its legal source (§16.3.7) |
| `DeliverabilityEnvelope` (`dve_`) | design conditions (temperature, supply and delivery pressures, station availability); admissible receipt and delivery combinations, including secondary points and opposite directions; shared-station and shared-segment constraints; the method and its qualification scope (a conservative corridor proof, or Linepack's certified feasible set, §13); the rights issued against it; vintage. A Claim with an evidence class and a validity domain, never a LegalFact (§16.3.1) |
| `OpenSeason` (`opn_`) | project (`xop_`, §27); binding or non-binding; window; posted capacity by path; bid evaluation method; awards |
| `PrecedentAgreement` (`pa_`) | project; shipper; MDQ; term; rate election (recourse, negotiated, incremental); conditions precedent and deadlines; termination rights; credit; status |
| `GatheringCommitment` (`ded_`, `mvc_`) | dedication area or wells; term; MVC quantity per period; deficiency fee; make-up credit rules (creation on billing or on payment, offset scope, priority, window, transfer, treatment under amended rates); fees; `JurisdictionalBasis` = gathering or state |
| `MakeupCreditLot` (`mkc_`) | `mvc_`; origin period; eligible quantity; paid amount; fee basis; eligible services; earliest use; expiry; usage priority; transfer rules; remaining; draws (period, quantity, money offset) (§16.3.8) |

### 16.3 The capacity-right algebra

#### 16.3.1 Domain and the entitlement function

**[DESIGN]** Let S be the set of directed segments (segment, flow direction), compiled from Alignment's linear
referencing (D-17). Time is an instant axis, held in UTC with its zone clock (§17.3.3). Every commercial quantity
names its `TimeBasis` (C-03):

  TimeBasis = PhysicalDuration | GasDay(calendar) | CalendarDay(calendar) | ContractDay(clause) | BillingPeriod(rule)

These are different quantities, never interchangeable units:
- a physical rate per 86,400 s;
- an oil calendar-day statistic. EIA's glossary defines barrels per calendar day as a facility's input over a
  24-hour period under usual operating conditions, below its maximum capability [FACT V-R5, paraphrased];
- a gas-day quantity. A gas day under the tariff's clock runs 23, 24 or 25 hours (§17.3.1);
- a contractual MDQ;
- a billed determinant.

For a gas day of h hours, the exact total at a fixed 1,000 Dth per 86,400 s is 1,000 × h/24 Dth. A 10,000 Dth
gas-day quantity has an exact uniform profile of 10,000/h Dth/h. For 23, 24 and 25 hours the three-decimal
replay displays are 958.333, 1,000.000 and 1,041.667 Dth and 434.783, 416.667 and 400.000 Dth/h, respectively
[R5-sims `c03_timebasis.py`]. Where the result crosses an authority boundary, §38.2 governs the single logged
conversion to the target scale under the registered rounding law.

A right r carries:
- an entitlement E_r(s, τ) ≥ 0, zero off-path and off-term. It is piecewise constant over effective intervals τ of
  its own TimeBasis. It has an authorized exercise profile or constraint set, and a separate daily-total
  constraint;
- a parent π(r), with π(r) = ⊥ for a root issued by the pipeline;
- a release tree T(r₀) under each root r₀.

**Conversion between bases** is an explicit operation, never a unit conversion. A daily total becomes an hourly
profile only through a cited tariff or contract rule, or a labelled `UniformProfile` assumption. The converted
quantity carries that citation.

Texas Eastern's Exhibit B for Consolidated Edison is the reference profile [FACT V-R5]:
- 1/20 of the scheduled daily quantity an hour, capped at 1/20 of MDQ, for two three-hour periods at least eight
  hours apart;
- the next gas day's first period starting at least nine hours after the previous day's second period ends, which
  is a constraint across the gas-day boundary;
- at most 1/27 (capped at 1/27 of MDQ) in the eight hours between the two periods;
- a day-end average hourly take of 1/24 of the scheduled quantity;
- no capacity above MDQ on any gas day.

Read literally, the 1/24 average sets 25/24 of the scheduled quantity on a 25-hour day. That exceeds MDQ when the
schedule equals MDQ [R5-sims `c03_timebasis.py`]. The clause therefore needs a cited tariff interpretation, or the
converted profile is `undecidable`. It never becomes a silent MDQ/H.

Mixing bases without the operation refuses: FPLINE-REF-103 for temporal supports, and FPLINE-REF-186 at a gas-day
boundary.

The holder's exercisable quantity is what the right holds minus what it has passed to its active children. It is
computed on each interval τ of the partition induced by release, recall, nomination cycles and clock transitions:

  X_r(s, τ) = E_r(s, τ) − Σ_{c : π(c) = r, c active on τ} E_c(s, τ)

Summing X over a tree telescopes, because every non-root right appears once as somebody's child:

  Σ_{r ∈ T(r₀)} X_r(s, τ) = E_{r₀}(s, τ)

**Rights conservation (INV-CAP-01)** therefore reduces to a local check, X_r(s, τ) ≥ 0 for every r, s and τ, with
each right's daily-total constraint checked separately. No right passes on more than it holds. This is MOR P03 C6's
invariant, Σ exercisable ≤ contract MDQ per contract, segment and day, in a form that is checked at commit at each
node and cannot be satisfied by a plug.

A recall at instant t changes entitlement only from t. Elapsed scheduled entitlement is never changed retroactively.
Take a child released 2,400 Dth/d and recalled to 1,200 from hour 12 of a 24-hour day. It keeps 1,800 for the day,
and the parent gains 600. A whole-day scalar would do one of two wrong things [R5-sims `c03_timebasis.py`]:
- strip the child's remaining 600;
- or, if the child stays at 2,400 while the parent is credited, issue 3,000 against a 2,400 root.

**The segment entitlement screen (`SegmentEntitlementScreen`, INV-CAP-04)** is a different check:

  Σ_{r₀ roots} E_{r₀}(s, τ) ≤ K_design(s)   for each directed segment s

It is checked per segment, never as a system total. Path MDQ is not capacity: NBPL's 549B path-MDQ of 4.85M Dth/d
is 1.5× its average throughput (B3 ΔE-1; B3 §9 #1). The screen is necessary under its declared capacity definition,
but it does not prove simultaneous hydraulic deliverability. Separately computed segment capacities need not share
one pressure and compressor state.

**[DESIGN] Firm issuance (C-04; INV-CAP-09).** A firm issuance passes the screen and also cites a
`DeliverabilityEnvelope` (`dve_`). The envelope states the design conditions, the admissible receipt and delivery
combinations, the shared station and segment constraints, and its qualification scope.
- **A narrowly defined corridor.** An independently proven conservative envelope suffices.
- **Flexible points, secondary points, opposite-direction rights or branched systems.** The issuance shows that
  every authorized combination of the right falls inside the qualified envelope, or it restricts those combinations
  in the right itself.
- **Four separate quantities.** Nominal contractual MDQ, design-condition firm deliverability, current operational
  capability and a realized nomination are all distinct. A reservation is a contingent service promise, not an
  assertion that outages are impossible. A later loss of capability runs through curtailment (§17.3.2) and
  reservation-charge credits (§19.3).
- **Refusals.** A missing envelope refuses the issuance (FPLINE-REF-201). An authorized combination outside the
  envelope refuses (FPLINE-REF-203). Scenario analysis beyond the envelope stays available, labelled, and asserts no
  firm assurance.

A shared-compressor case shows the gap [HYP inputs; R5-sims `c04_shared_compressor.py`]. Two branches of 100
units/d each sit behind one station whose power limit passes 150.
- Rights of 100 and 100 pass the segment screen and fail the envelope.
- 100 alone on either branch is feasible; both together are not.
- An eighth (12.5%) of the screen-feasible square lies outside the envelope.
- Rights of 100 and 50 pass both.

Until Linepack's certified feasible sets exist (M3, §13), the M1–M2 synthetic companies issue against the corridor
envelope their generator declares. Real rights ingested from filings are recorded LegalFacts that assert no
deliverability (§16.4).

#### 16.3.2 Operations

Each operation is a pure function `op(state, args) → Result<state, Refusal>`. It is checked against INV-CAP-01 and
INV-CAP-02 before commit.

| Operation | Precondition | Effect | Legal source |
|---|---|---|---|
| `issue(c, path, E, term)` | `SegmentEntitlementScreen` per segment (INV-CAP-04); every authorized point combination inside a cited `DeliverabilityEnvelope` (INV-CAP-09; §16.3.1); E declared on a `TimeBasis`; executed `sa_`; certificate in force | new root citing its `dve_` | 284.7(a); NGA §7 |
| `segment(r, x)` | x on path; operationally feasible | sub-rights r_a, r_b with disjoint paths whose union is ρ(r); each E ≤ E_r on its segments; no new entitlement | 284.7(d) [V-eCFR] |
| `flex(r, p)` | p is a valid point; total volume ≤ entitlement | adds p as a secondary point; priority SIP if p is within ρ(r), SOP otherwise (§16.3.3) | 284.221(g), (h) [V-eCFR] |
| `release(r, q, τ, terms)` | X_r ≥ q on the released segments over τ; bidding rule or exemption (§16.3.4) | child c with E_c = q on those segments over τ; liability stays with r; net proceeds credited to r's reservation charge | 284.8(b)–(f) [V-eCFR] |
| `recall(c, t, q')` | c is recallable under its terms; t is a nomination opportunity; intraday reductions respect EPSQ (§17.3.3) | E_c falls by q′ on the intervals from instant t (elapsed intervals unchanged; §16.3.1); X_{π(c)} rises on the same intervals; replacement shipper notified, with penalty status | 284.12(b)(1)(ii)(B) [V-eCFR] |
| `rerelease(c, …)` | as `release`, by the replacement shipper | grandchild right | 284.8(b)(1), "in whole or in part" |
| `permanent(c)` | pipeline consent; replacement creditworthy | c becomes a root; the parent's E falls; liability transfers | 284.8(f), "unless otherwise agreed by the pipeline" |
| `expire(r)` | end of term | E_r = 0 after the end; pregranted abandonment unless continued | 284.221(d)(1) [V-eCFR] |
| `rofr(r, bid)` | ROFR-eligible (§16.3.5); matching notice inside the tariff window | renewed root with the longest term and highest rate offered, capped at the max rate | 284.221(d)(2)(ii) [V-eCFR] |
| `credit_event(r, e)` | e is a dated, sourced credit event (§16.3.7) | moves r's legal status along the credit automaton; never by itself frees capacity | tariff GT&C; contract; 11 U.S.C. 365 |
| `remarket(r, q, τ)` | r's disposition is `TerminationEffective`, or a cited tariff suspension right covers τ (§16.3.7) | the freed capacity re-enters the pipeline's available capacity on τ; the defaulted party's liability follows the disposition | tariff GT&C; court order where one governs |

**[DESIGN] Overlap.** Segmentation is non-overlapping within one direction. Forward-haul and back-haul uses of the
same segment are separate directed elements of S, so they are checked separately. Whether a tariff allows a
forward haul and a back haul to one point to exceed MDQ there is a tariff parameter (OPEN-CAP-2).

#### 16.3.3 Priority classes

**[DESIGN]** Firm's priority classes, consumed by the scheduler (§17.3.2):

| Class | Meaning | Within-class rule |
|---|---|---|
| PF | primary firm, at primary points, within path | pro rata at a constraint, unless the tariff says otherwise |
| SIP | secondary firm, within path | pro rata |
| SOP | secondary firm, outside path | pro rata |
| IT | interruptible | by rate paid (highest first) or pro rata, per tariff |
| AOT | authorized overrun | last |

Interruptible service carries no reservation fee and no minimum bill (284.9(c) [V-eCFR]), so IT is not a
`CapacityRight`. It is a contract to be scheduled from leftover capacity.

#### 16.3.4 Release rules (18 CFR 284.8)

All [V-eCFR] unless marked otherwise:
- **Rate cap.** The rate charged a replacement shipper may not exceed the applicable maximum, except for a release
  of one year or less that takes effect on or before one year from the pipeline's notice. Separately, payments or
  other consideration between the releasing and replacement shippers in an asset-manager release, as 284.8(h)(3)
  defines it, are not subject to the maximum rate (284.8(b)(2)); Firm checks the (h)(3) delivery or purchase
  condition before using that exception [DESIGN]. This settles B3 §1 #13's unconfirmed threshold.
- **Notice and posting.** Biddable releases are noticed by the releasing shipper and posted by the pipeline "for a
  reasonable period" (284.8(c)–(d)).
- **Award.** Capacity goes to the highest rate that meets the release terms. A designated (prearranged) replacement
  shipper that offers the highest rate must get it (284.8(e)). Tariffs define "highest rate" for bids that differ
  in term and form, for example by NPV [U, tariff parameter].
- **Liability.** Unless the pipeline agrees otherwise, the releasing shipper's contract stays in force. Net resale
  proceeds are credited to its reservation charge (284.8(f)).
- **Bidding exemptions** (284.8(h)(1)): releases to an asset manager, to a marketer in a state retail-access
  programme, of more than one year at the maximum rate, or of 31 days or less. An exempt release must be posted no
  later than the first nomination after it starts.
- **The 28-day hiatus.** A release exempt as 31 days or less may not be rolled over, extended or continued to the
  same replacement shipper under that exemption until 28 days after the first release period ends. The hiatus does
  not apply to a re-release to the same shipper that is posted for bidding or qualifies for another exemption
  (284.8(h)(2)).
- **Scheduling hooks.** A replacement shipper may nominate at the earliest available nomination opportunity after it
  acquires the capacity. If the pipeline requires a contract, the contract is issued within one hour after the
  pipeline is notified of the release, and contracting may not inhibit that first nomination. Recall and
  renomination are allowed at each nomination opportunity, with advance notice to the replacement shipper
  (284.12(b)(1)(ii)(A)–(B)).
- **Bid timelines.** These sit in NAESB WGQ Capacity Release standards v4.0, incorporated by 284.12(a)(1). They
  are copyrighted, so Firm encodes each pipeline's GT&C restatement as data (OPEN-CAP-2).

`Release` is an automaton with two branches, chosen by the proven bidding exemption [DESIGN]. The bidding branch is
`Draft → Noticed → Posted(bid window) → BidsClosed → Awarded | Withdrawn | NoBids → Contracted → Active →
(Recalled(partial) | Expired)`. The exempt branch never visits a bid window: it records designation, notification
to the pipeline, contracting where required, commencement, and the posting due by the first nomination after
commencement (284.8(h)(1)(v)). Offer notice, release notification, acquisition, contracting and first nomination are
separate instants. A cancel edge runs from every state before acquisition; after it, withdrawal or termination
follows the release's terms and executed liability stays. The automaton lint applies (MP §26.9 A1, restated in
§17.3.2). *Why:* forcing an exempt release through a bid window misdates acquisition and the first nomination.

#### 16.3.5 ROFR, contractual continuation and the max-rate cap

[V-eCFR, 284.221(d)] Abandonment is pregranted at term end (284.221(d)(1)) unless a firm contract with a term of
one year or more is continued by one of two separate routes (284.221(d)(2)):
- **contractual continuation** ((d)(2)(i)): the shipper exercises a contractual right to continue, such as an
  evergreen or rollover clause, on that clause's terms;
- **regulatory ROFR** ((d)(2)(ii)): the shipper gives notice, matches the longest term and highest rate offered by
  others during the tariff's window, **up to the applicable maximum rate under 284.10**, and executes a matching
  contract. It is open to a contract of twelve consecutive months or more at the applicable maximum rate, or of more
  than one year for a service not offered for 12 consecutive months.

Each route keeps its own evidence [DESIGN]: eligible service and term, rate status, seasonality, notice time,
qualifying offer, matching cap and executed terms. A public ROFR flag or a term alone yields `unknown` when the
controlling agreement or rate is unavailable.

**[DESIGN] Renewal economics.** The owner-role agent compares the incumbent's incremental willingness to pay and
outside option (from Hub's policy value and reliability value, §15.3.1) with the PV of all filed-basis charges for
the exact candidate term, entitlement, quantity and rate period, with every bid normalised to its billing basis. The
alternatives are separate: a supported contractual rollover; a valid ROFR match, capped at the applicable maximum; a
recourse or discount offer in the filed band [R_min, R_max] (284.10(c)(5)), with R_min the average variable cost
(284.10(c)(4)(ii)) [V-eCFR]; a separately supported negotiated agreement with the recourse rate available, whose
formula, including any basis-linked term, has an authority proposition that resolves (§16.3.6, §19.3); and turnback
or remarketing. Each reports its timing and incremental money. *Why:* the ROFR match, a discretionary
discount and a negotiated rate obey different caps, and a term spread value compares only with charges on the same
term basis; *alternative beaten:* one clipped renewal price, min(R_max, max(R_min, bid, share × WTP)). B3's
"discretion is bounded by the max rate, the ROFR and shipper alternatives" (§5.2) holds for the recourse and ROFR
legs; a negotiated rate is bounded by the recourse rate's availability and its formula's authority instead.

#### 16.3.6 Discounted and negotiated rates

- **Discounts.** A discount is a rate inside [R_min, R_max]. It is posted with its conditions (284.13(b)(1)(iii),
  (viii) [V-eCFR]) and recorded in a precedent registry, so that similarly situated shippers can be compared
  (INV-SCHED-08; MOR P03 C8).
- **Affiliates.** A pipeline without a Subpart G blanket certificate may not charge its marketing affiliate less than
  its highest non-affiliate rate (284.10(c)(5)(ii)(B) [V-eCFR]).
- **Negotiated rates.** These may sit outside the band, provided the recourse rate stays available (1996 policy, 74
  FERC ¶61,076). Whether a formula, including a basis-linked one, is authorized for a given transaction is a
  `LegalProposition` resolved under §19.3, which owns the rule (AM-50). This Part keeps no categorical
  basis-linked bar.

Negotiated plus discounted revenue is 56–57% of interstate gas revenue in aggregate (median pipeline 69–71%), but
the negotiated values are not public [FACT V-P, B3 §1 #25]. Firm therefore carries a negotiated rate as a
`formula reference` whose value is a Claim with evidence class `Assumed` or `Elicited` until a filed agreement is
read. It is never priced at recourse by default (B3 §9 #2).

#### 16.3.7 Credit

The 2005 creditworthiness policy statement (PL05-8, 111 FERC ¶61,412) caps collateral for existing capacity at the
equivalent of three months of reservation charges. Larger requirements are possible for new construction and for
unprotested filings [FACT V-S, govinfo FR 2005-06-30 and NGI via search, 2026-11-27]. The details of the
new-construction rule were not read (OPEN-CAP-5).

**[DESIGN]** A `crd_` demand above three months for existing capacity refuses (FPLINE-REF-728) unless a filed
tariff provision is cited.

**[DESIGN] Credit events are distinct states, not one default (C-05).** Each event is a dated `pev_` with its
legal source, recorded in the `crd_` history, and each has its own consequences. The capacity right's legal status
(§16.2) follows the automaton:

| Event | What it is | Status of the right | Capacity | Liability and cash |
|---|---|---|---|---|
| `PaymentDefault` | an invoice unpaid at its due date | active | still held | arrears accrue under the tariff |
| `CollateralDeficiency` | a `crd_` call unmet | active | still held | the call stands |
| `CurePeriod` | the tariff's notice-and-cure window | in cure | still held | cure amount defined |
| `ServiceSuspension` | the tariff suspends service after notice | suspended | not scheduled; remarketable on τ only if the tariff grants that right | reservation charges continue unless the tariff says otherwise |
| `InsolvencyProceeding` | a bankruptcy case opens | insolvency proceeding | held; an ipso facto termination clause is unenforceable (11 U.S.C. 365(e)(1)) | pre-petition claim; post-petition service paid as the court allows |
| `DisputedDisposition` | assumption, rejection or termination is contested | disposition disputed | held; remarketing refuses (FPLINE-REF-222) | contested |
| `AssumptionOrAssignment` | the trustee assumes, which requires a cure or adequate assurance of one (365(a), (b)(1)), or assigns with adequate assurance of the assignee's performance (365(f)(2)) | assumed or assigned | held by the debtor or the assignee | cure paid or assured |
| `TerminationEffective` | a rejection or termination that has taken effect | terminated | returns to available capacity, from the effective date only | a rejection damages claim; collateral applied |
| `Cured` | the default is cured | active | held | closed |

11 U.S.C. 365 subsections (a), (b)(1), (e)(1) and (f) are [FACT V-R5]. How a given tariff's suspension and
termination clauses interact with the Bankruptcy Code and with FERC's abandonment jurisdiction under NGA §7(b) is
read per case. It is never a default rule (OPEN-CAP-6).

A released or replacement right's default does not free the releasing shipper. Its contract and liability stay
(284.8(f); §16.3.4).

`remarket` (§16.3.2) needs `TerminationEffective`, or a cited tariff suspension right on the interval. Otherwise it
refuses (FPLINE-REF-222). Remarketed revenue and the defaulted holder's remaining obligation are separate lines, so
a default is never counted as both lost revenue and resold capacity.

In the gym, credit-event hazards are sealed and drawn conditional on the same `MarketDraw` (§15.3.4). A price spike
can raise replacement value and counterparty distress at once.

*Why:* returning a defaulted right at once to unsubscribed capacity would let the gym resell capacity that the
holder, a court or an assignee still controls. It would also drop the cure and assumption paths. *Alternative
beaten:* one `default` flag.

#### 16.3.8 Gathering MVCs and dedications (outside Part 284)

**The reservation-fee rule (owning statement; C-02).** 18 CFR 284.7(e) [FACT V-R5; official 2025 CFR and eCFR
edition of 2026-11-24] says four things:
- where a customer buys firm service, a pipeline "may impose a reservation fee or charge" as a condition of service;
- "Except for pipelines subject to subpart C", if a reservation fee is charged it "must recover all fixed costs
  attributable to the firm transportation service, unless the Commission permits the pipeline to recover some of
  the fixed costs in the volumetric portion of a two-part rate";
- a reservation fee "may not recover any variable costs or fixed costs not attributable to the firm transportation
  service";
- "Except as provided in this paragraph", no Subpart B, C or G rate may include "any minimum bill or minimum take
  provision, or any other provision that has the effect of guaranteeing revenue". 284.9(c) applies the same bar to
  interruptible service.

The rule is therefore conditional:
- charging a reservation fee is permitted, not required;
- full fixed-cost recovery is the default allocation when one is charged, with a Commission-authorized volumetric
  exception;
- Subpart C sits outside the allocation sentence but inside the minimum-bill bar.

[DESIGN] A permitted reservation charge is an obligation to pay for reserved capacity whether or not it is used. It
is not a minimum bill, because it buys a reserved right. A minimum bill, minimum take or other revenue-guarantee
term on top of that charge is refused (FPLINE-REF-729). The rate-design branches are in §19.3.

**[DESIGN] The contract-term grammar** is keyed on `JurisdictionalBasis` (D-09). An MVC, take-or-pay or other
revenue-guarantee term on a Part 284 B, C or G transaction refuses (FPLINE-REF-729), unless 284.7(e) itself provides
for it. MVCs, take-or-pay terms and dedications belong to gathering, intrastate and oil-carrier contexts (MOR P03
C10).

For a gathering MVC over period p, the deficiency is

  deficiency_p = fee_def × max(0, MVC_p − V_p)

**Make-up credits are vintaged lots, not one bank (C-09).** Each deficiency that the contract's credit rule admits
creates a `MakeupCreditLot` (`mkc_`, §16.2). The lot records:
- its origin period, eligible quantity, paid amount and fee basis;
- the services it may offset;
- its earliest use and expiry;
- its usage priority and transfer rules;
- what remains.

The contract supplies the rules, and each is a cited parameter, never a default:
- whether a lot is created when the deficiency is billed or only when it is paid;
- whether it offsets the incremental fee only or every fee on excess volume;
- which priority applies, for example FIFO or the earliest expiry first;
- whether an amended rate changes a lot's money value.

The quantity ledger (units of eligible excess volume) and the money ledger (the offset applied) are separate. A lot
is never drawn after its expiry or beyond what remains; an overdraw refuses as 159 `MakeupCreditOverdrawn` (§7.6). The scalar recursion

  bank_{p+1} = bank_p + max(0, MVC_p − V_p) − min(bank_p, max(0, V_p − MVC_p))

is kept only as an illustration of the one-lot case with no expiry. It is not the ledger.

Two contracts can have the same 40-unit bank and different cash [HYP inputs; R5-sims `c09_makeup_vintages.py`]:
- a deficiency in period 0 recovered in period 5 under a three-period window is worth $0, but the scalar bank
  credits $80;
- the same deficiency in period 2 is worth $80 under both;
- an unpaid deficiency invoice creates no credit under a credit-on-payment rule, but the scalar bank credits 40
  units.

A dedication is valuable only to the extent that economic drilling inventory exists (DR L156). The volume forecast
follows R4 §7.10:

  V = h_op · (PDP decline + c_DUC · DUC + c_PUD · PUD + c_inv · inventory)

with Beta priors on the conversion fractions c_*.

#### 16.3.9 Open seasons and precedent agreements

An `OpenSeason` posts capacity, takes bids, ranks them (commonly by NPV, per the notice [U]) and awards, pro rata if
oversubscribed. Winners sign `PrecedentAgreement`s with conditions precedent: an acceptable certificate, financing
and FID.

**[DESIGN] Three value components (C-12; INV-CAP-08 = INV-TRF-05).** Expansion value is reported as three separate
components. They are never netted into one figure, and they are never relabelled:

| Component | What it holds | Counts toward |
|---|---|---|
| Contracted | executed firm service agreements and recorded rights | backlog, contracted coverage, financing coverage |
| Conditional contracted | precedent agreements, probability-weighted on their conditions precedent (DR L201) | conditional backlog, shown with its conditions |
| Forecast uncontracted | walk-up, interruptible, short-term and merchant revenue, with its demand model, evidence class and validity domain (§15.3.4) | expected value only |

The forecast component is an ordinary expected-value term, with an uncertainty interval and the merchant-risk
discount its evidence supports. Setting it to zero by rule biases value down. Presenting it as contracted biases
coverage up. The all-zero-uncontracted case is a required stress case, reported beside the central one.

In the R5-sims fixture (`c12_value_components.py`, [HYP inputs]), 80 contracted units and a 20-unit walk-up
tranche give PV $78.37M contracted and $7.60M forecast. A zero rule would discard 8.8% of expected value. Calling
the tranche contracted would overstate financing coverage by the same $7.60M.

Only executed rights enter backlog or financing coverage. Presenting forecast value as contracted, or as backlog,
refuses (FPLINE-REF-288, narrowed; §27 owns it).

FERC's 1999 Certificate Policy Statement (88 FERC ¶61,227) treats precedent agreements as evidence of need. The
2022 Updated Policy Statement was made a draft in March 2022. In 2025, after a DOE proposal of September 2025, FERC
terminated that proceeding and kept the 1999 framework [FACT V-S, govinfo FR 2022-04148, FR 2025-17044 and FERC
fact sheet via search, 2026-11-27; termination date unverified]. The precedent-agreement rule is therefore a regime
variable in `RegimeChain` (§27), not a constant.

#### 16.3.10 The contract-design surface (X-07)

**[DESIGN]** A contract the agent may propose is a point in a typed space, never free text.

| Dimension | Admissible values | Constrained by |
|---|---|---|
| Path and points | primary receipt and delivery sets; secondary rights | `SegmentEntitlementScreen` and `DeliverabilityEnvelope` (§16.3.1) |
| Quantity and time | entitlement on a `TimeBasis`; seasonal and hourly profiles | the exercise-profile rule (§16.3.1) |
| Term | start, end, extensions; continuation clause | ROFR and continuation (§16.3.5) |
| Rate | recourse, a discount in the band, or a negotiated formula | §16.3.6; §19.3; the formula's `LegalProposition` (§19.6.1) |
| Formula terms | index, basis, caps, floors, sharing fraction, thresholds | INV-MKT-02; FPLINE-REF-704 |
| Credit and collateral | collateral basis, guarantor, cure terms | the 2005 policy (§16.3.7); FPLINE-REF-728 |
| Release and recall | recall rights, release restrictions | 284.8 (§16.3.4) |
| Commitments | MVC, dedication, make-up rules (gathering and intrastate only) | `JurisdictionalBasis` (§16.3.8); FPLINE-REF-729 |

Each proposal is checked in three ways before it is valued:
- **Legality.** Every term resolves to its `LegalProposition` (§19.6.1), and any refusal removes the alternative
  (P3d §26.4).
- **Conservation.** Money and claims are conserved across the shipper, owner and holder columns (INV-TRF-01;
  `cat_`). A formula moves value between columns and never creates it (§15.3.5).
- **Rights.** No proposal sells a right that is consumed, released, suspended or disputed (INV-CAP-01; §16.3.7).

The surface is what the recontracting, open-season and gym agents search. Its dimensions grow only through a new
typed term with its own proposition, fixture and refusal.

### 16.4 The PositionEvent calendar (D-39 item 1)

| Event kind | Clock and source | Opens |
|---|---|---|
| Contract expiry | 549B expiration date; contract | `rcd_` RecontractDecision |
| ROFR notice window | tariff GT&C (window length is a tariff parameter) | `rcd_` |
| Evergreen or rollover notice | contract | `rcd_` |
| Release end, recall window | `rel_` terms | shipper-role decision |
| Credit review | tariff; `crd_` | credit action |
| Credit event: default, cure deadline, suspension, petition, assumption or rejection, termination effective (§16.3.7) | invoice dates; tariff notice and cure periods; court docket | credit action; `remarket` only after `TerminationEffective` |
| Make-up lot expiry (§16.3.8) | `mkc_` expiry | shipper-role volume decision |
| Open-season close; PA conditions-precedent deadline | `opn_`, `pa_` | `oss_`, `fid_` |
| Certificate in-service deadline | the order, under 157.20(b) [V-eCFR] | `fid_`, extension request |
| Post-in-service cost report | within six months of construction, 157.20(c)(3) [V-eCFR] | reference-class row (§27) |
| Settlement moratorium end; rate comeback | settlement (e.g. NBPL's 2019 settlement, extended to 2024-07-01 unless superseded; B3 §1 #17) | `red_` RateEventDecision (§19.5) |
| Oil index effective | 1 July each year, 342.3(c) [V-eCFR] | ceiling filing (§19.6) |
| 549B Index of Customers | first business day of each quarter, 284.13(c)(1) [V-eCFR] (OB-IOC) | ladder refresh, from a distinct snapshot source (D-13) |
| Peak-day capacity filing | 1 March, 284.13(d)(2) [V-eCFR] | capacity check |

**[DESIGN] INV-CAP-03** (event completeness, = INV-TRF-04): every `cr_` has an expiry `pev_`, every ROFR-eligible
`cr_` a ROFR-window `pev_`, every settlement a comeback `pev_`, and every certificate a 157.20(b) deadline `pev_`.
A missing event refuses at load (FPLINE-REF-151).

**Seeding: the D-39 starter** [DESIGN, B7 D-11] uses the keyless Index of Customers posted under 284.13(c) (OPEN-DLV-6: MDQ, rate schedule, term, negotiated and affiliate flags by contract × path × quarter), and available eTariff records (rate schedules, ROFR windows). Each row keeps its
source vintage, contract, service or schedule, MDQ grain, primary term, rollover evidence and supported rate or ROFR
status; an unsupported term or future disposition is `unknown`. D-39's other seeds join once entity, system, period
and vintage match the same scope: Form 2 p.313 (negotiated and discounted share) and CER (Keystone's committed
volumes, shipped at 95–98% from January 2023 [FACT V-P, B5 Q4]). Path MDQ and physical throughput stay separate.

The NBPL fixture is kept as a historical recontracting case (D-14). It is 4,851,750 Dth/d of path-MDQ across 176 T-1
contracts in 2025Q2, with an MDQ-weighted remaining term of 4.43 years, a 10% negotiated share and a 15% affiliate
share [FACT V-P, B3 §1 #26]. Its "51.6% expiring in 2025–26" is a historical estimate that B7 did not replicate. The
fixture is a regression test for the ladder builder.

### 16.5 Invariants, guards and refusals

| ID | Rule |
|---|---|
| INV-CAP-01 | Rights conservation: X_r(s, τ) ≥ 0 for every right, directed segment and interval of the partition, with each right's daily-total constraint checked separately (§16.3.1). Checked at commit. |
| INV-CAP-02 | Lineage: every derived right traces to exactly one parent and the operation that created it. Liability stays with the parent unless a permanent release is accepted (284.8(f)). |
| INV-CAP-03 | Event completeness (§16.4). |
| INV-CAP-04 | `SegmentEntitlementScreen`: firm sold per directed segment ≤ design capacity. Path MDQ is never summed as capacity. The screen is necessary, not sufficient (INV-CAP-09). |
| INV-CAP-05 | The contract-term grammar is keyed on `JurisdictionalBasis`. Minimum-bill, minimum-take and other revenue-guarantee terms are inadmissible on Part 284 B/C/G service, except as 284.7(e) provides. A permitted reservation charge is not such a term (§16.3.8). |
| INV-CAP-06 | Contractual continuation (284.221(d)(2)(i)) and the regulatory ROFR ((d)(2)(ii)) are recorded and decided separately. ROFR eligibility comes from term and rate, and a regulatory match is capped at the applicable maximum (§16.3.5). |
| INV-CAP-07 | Rights are LegalFacts. Claims about them cite them and never mutate them. |
| INV-CAP-08 | Expansion value is reported as contracted, conditional contracted (precedent agreements, probability-weighted) and forecast uncontracted components. Only executed rights enter backlog or financing coverage, and forecast value is never presented as contracted (§16.3.9; = INV-TRF-05). |
| INV-CAP-09 | Every firm issuance cites a `DeliverabilityEnvelope` whose qualification scope covers every authorized combination of the right's points and directions (§16.3.1). Credit events change a right's status only through the credit automaton, and capacity is remarketed only after an effective disposition (§16.3.7). Make-up credits are drawn by lot, never past expiry or remaining quantity (§16.3.8). |

Guards: **G-CAP-RIGHTS** checks INV-CAP-01/02 on every commit; **G-CAP-GRAMMAR** checks INV-CAP-05 at load;
**G-CAP-LADDER** flags a segment whose summed root MDQ exceeds the filed design capacity (B3 §9 #1);
**G-CAP-ENVELOPE** checks INV-CAP-09 at `issue` and on every flex or secondary-point grant.

Reused codes (§7.6), each with its own owning statement:
- **FPLINE-REF-103** refuses a quantity used on another `TimeBasis` without a conversion operation.
- **FPLINE-REF-186** refuses one used across a gas-day boundary.
- **FPLINE-REF-201** refuses a firm issuance with no `DeliverabilityEnvelope`.
- **FPLINE-REF-203** refuses an authorized combination outside the envelope.
- **FPLINE-REF-222** refuses remarketing a right whose disposition is not effective.

159 `MakeupCreditOverdrawn` follows §16.3.8.

Refusal codes (§7.6). P3b holds the 1xx block 150–169 for §16–§18; rights over-subscription merges into P2's
106. The 7xx block 720–739 is Firm's.

| Code | Refuses | Source |
|---|---|---|
| FPLINE-REF-106 (§7.6) | RightsOversubscribed: a commit that makes X_r < 0 anywhere | INV-CAP-01 |
| FPLINE-REF-151 (§7.6) | an orphan derived right, or a right without its required events | INV-CAP-02, INV-CAP-03 |
| FPLINE-REF-720 (§7.6) | a release rate above the max rate where the cap applies | 284.8(b)(2) |
| FPLINE-REF-721 (§7.6) | an award to other than the highest qualifying bid, or to a non-designated shipper when the designated one matched | 284.8(e) |
| FPLINE-REF-722 (§7.6) | a biddable release awarded without notice and posting | 284.8(c)–(d) |
| FPLINE-REF-723 (§7.6) | a continuation to the same replacement shipper inside the 28-day hiatus that reuses the 31-days-or-less exemption | 284.8(h)(2) |
| FPLINE-REF-724 (§7.6) | refusing a valid ROFR match, or renewing above the max rate under ROFR (B3 602) | 284.221(d)(2) |
| FPLINE-REF-725 (§7.6) | a ROFR asserted on an ineligible contract | 284.221(d)(2) |
| FPLINE-REF-726 (§7.6) | refusing feasible segmentation | 284.7(d) |
| FPLINE-REF-727 (§7.6) | capacity withholding: denying a request while capacity is available, or posting less than available capacity (B3 605) | 284.7(b), (f); 284.13(d)(1); 1c.1 |
| FPLINE-REF-728 (§7.6) | collateral above three months of reservation charges for existing capacity, without a cited tariff basis | 2005 credit policy |
| FPLINE-REF-729 (§7.6) | a contract term inadmissible for the transaction's `JurisdictionalBasis`, including a minimum bill, minimum take or other revenue guarantee on Part 284 B/C/G service, or a reservation fee that recovers variable or unattributable costs (§16.3.8, §19.3) | 284.7(e), 284.9(c) |
| FPLINE-REF-730 (§7.6) | construction or service before the certificate, or outside its conditions (B3 607) | NGA §7(c); 157.20 |

A pressure above the certificate's Exhibit G-II maximum (157.20(f)) is FPLINE-REF-790 AboveCertificatedMaop
(Openseason, §27), with the 4xx safety refusal (G-MAOP, §21–§23) governing the safety envelope. Conduit disclosure is
FPLINE-REF-301 SocWall (Part II, §45), not a 7xx.

### 16.6 Agent surface

WF-04 uses `effect prepare recontract` (§44.3) on the eligible root right and its `pev_` window. Submit the
selected `rcd_` version, renewal, ROFR match, rollover or turnback terms, counterparty and cited agreement.
Use contract scope, root right and position window as the subject, and `NT` (§5.3, §44.4). The authorized
contracting role's applied receipt and the authenticated effective right vintage or turnback disposition close
the branch separately. Any replacement-capacity release follows its own §16.3 path.

| Verb | Inputs → outputs | Effect class |
|---|---|---|
| `fpline firm ladder show --cid C000581 --as-of 2025Q2` | system, quarter → contract ladder: MDQ by expiry year, rate basis, affiliate share, WARCL, with `ff_` citations | read |
| `fpline firm right show <cr_>` | right → entitlement map, tree, X_r, events | read |
| `fpline firm segment prepare <cr_> --at <PT->` | → sub-rights, or 726/106 | prepare → seg (gym: commit with token) |
| `fpline firm release prepare <cr_> --qty --term --prearranged <party>` | → `rel_` draft, applicable exemption, posting obligation; key `fpline1:sim.<scenario>.<seal8>:caprel:CTR-0042:SEG-3:GD2027-03-14.TIM:g0` | prepare → caprel (`EFFECT-REL-POST`) |
| `fpline firm recall prepare <rel_> --cycle ID1 --qty` | → recall with notice obligation (`OB-RELEASE-RECALL`) | prepare → recall |
| `fpline firm rofr check <cr_>` | → eligibility, window dates, max-rate cap | compute |
| `fpline firm renewal-value run <cr_>` | → each eligible renewal alternative's timing and incremental money (§16.3.5), with capture attribution; record unsupported alternatives and their causes | compute (§44.3) |
| `fpline firm event list --cid C000581 --horizon 36m` | → `pev_` calendar (CompanyBrief B4) | read |

**[DESIGN] Renewal-value staging.** A separate M1 WP-15 producer owns the bounded handler over BD-139's time-aware
Firm algebra. Pin the right and dated events, applicable agreement, tariff band and ROFR evidence, candidate terms
and billing basis, and the evidence for each capture leg. Compute only where these inputs support the §16.3.5
alternatives and the output contract above. Otherwise record the cause. The Q-CAP-01 recipe still returns its available
ladder and ROFR outputs. BD-141 retains its scoped pilot. Q-MKT-02 adds a matched market input at M2
through this same handler. BD-216 uses the handler with the later full ladder on qualified inputs. OPEN-CAP-3
governs any renewal calibration.

A replayed key with the same body returns `already_prepared`, and a different body is 560. In Live-advisory mode
every prepare verb returns a prepared effect with `execution_authorized = false`, and only a human running `fpline
auth mint <eff_>` can release it (D-01, D-02). Whether any commercial effect may ever be delegated is MOR P03 C17(a),
an owner and counsel item (OPEN-SCHED-4).

### 16.7 Gym hooks

| Element | Sealed truth | Agent observes |
|---|---|---|
| Shipper willingness to pay and alternatives | WTP paths; bypass options; exit hazards | renewal notices, bids, releases, turnback, through postings |
| Credit | credit-event hazards per shipper (§16.3.7), conditional on the `MarketDraw` | ratings-class proxies; invoices, cure notices and dockets as they occur |
| Design capacity | the true per-segment capacity and the joint deliverable set from the Linepack world engine | filed design capacity, the issued `DeliverabilityEnvelope`s, plus posted OAC the agent itself produces |

- **Physics** (refusals, D-23): rights conservation, the rate band, ROFR, release rules, the credit cap and the
  contract-term grammar.
- **Audited after the episode** against each declared oracle (D-23, §32.5). Check undue discrimination with
  §17.3.7’s swap audit. AUD-OAC compares a posting with capacity feasible under the agent’s registered information set.
  The sealed physical OAC can inform a diagnostic.
- **Null manager** (B3 §8.4): renews at expiring terms, releases nothing, builds only committed projects. Firm's
  actions sit at tiers C and R (D-22).

### 16.8 Public-data hooks

| Source | Use | Status |
|---|---|---|
| Posted 284.13(c) Index of Customers (Form 549B scope) | the contract ladder | keyless M1 input (OPEN-DLV-6); dataset 34 requires a key and follows OPEN-DATA-KEY (§46.3); `Reported{ff_}` |
| 284.13(c) Index of Customers on the EBB | a same-scope ladder snapshot | a distinct snapshot source (D-13); GTN's is posted free (MOR C092) |
| 284.13(b) transactional postings (EBB) | releases, discounts, negotiated flags, rates charged | kept ≥ 90 days [V-eCFR], a different rule from 284.13(d). `OPEN-EBB-HARVEST` defaults to no collection; an archive-only collector starts after owner approval (D-13). Nothing is collected before that approval, probes included (D-12 default; MOR C008, C093 apply only after it) |
| eTariff | rate schedules, ROFR windows, release and bid rules, credit | free XML wrapping RTF (R6 §3.2) |
| Form 2 p.313; p.299; p.300–308 | negotiated and discounted revenue; revenue by rate schedule; shipper classes | PUDL (Q4 months only for p.299; B5 W8) |
| CER Keystone file | committed and uncommitted volumes | daily gas, monthly oil, Open Government Licence |
| 10-K and 40-F | weighted remaining contract life, backlog, expiries | SEC EDGAR |
| Certificate orders, data.ferc.gov dataset 27 | open seasons, precedent agreements, in-service deadlines | eLibrary JSON API (unsupported; R6 §3.1) |

### 16.9 Known-answer tests and gates

| ID | Test | Threshold |
|---|---|---|
| KA-CAP-01 | One hand-built case per numbered provision of 284.8: (b)(2), (e), (f), (h)(1)(i)–(v), (h)(2), (h)(3); plus 284.12(b)(1)(ii)(A)–(B) and 284.221(d)(1), (d)(2)(i) and (d)(2)(ii). Boundary cases: releases of exactly one year and of 31 days; an ineligible asset-manager designation; a same-shipper re-release inside 28 days that is posted for bidding; a required contract whose one-hour deadline overlaps the first nomination; a contractual rollover; a capped ROFR match; a public ROFR flag with no controlling agreement | every case matches its regulatory outcome [TARGET] |
| KA-CAP-02 | The NBPL 2025Q2 ladder fixture (§16.4) is rebuilt from the same export | exact match [TARGET] |
| KA-CAP-03 | Time bases (§16.3.1; R5-sims `c03_timebasis.py`). Cases (§52.3; alias KA-SUB-14): 1,000 Dth per 86,400 s over 23-, 24- and 25-hour gas days; a 10,000 Dth gas-day quantity on a labelled uniform profile; the Texas Eastern Exhibit B profile on a 25-hour day returning `undecidable` without a cited interpretation; a noon recall of 1,200 from a 2,400 release (the child keeps 1,800, the parent gains 600); a gas-day quantity added to a physical-duration rate or calendar-day statistic refusing under the registered guards (§16.3.1; §38.2), including 103 for comparing incompatible supports; an oil calendar-month total retaining its `CalendarDay` basis; the EPSQ regressions (2,000; 2,500 → 4,500 → 7,300) unchanged | Compare the exact reference quantities in §16.3.1, their three-decimal replay displays and any encoded result under §38.2 at the declared scale and rounding stage. Every refusal fires [TARGET] |
| KA-CAP-04 | Shared compressor (§16.3.1; `c04_shared_compressor.py`): two 100-unit branches behind a 150-unit station. Rights of 100 and 100 pass `SegmentEntitlementScreen` and refuse at the envelope (203); 100 and 50 pass both; a right with no envelope refuses 201 | every case matches [TARGET] |
| KA-CAP-05 | Credit events (§16.3.7): payment default then cure; suspension under a tariff with and without a remarketing right; a petition with an ipso facto clause (termination refused); assumption with cure; a disputed disposition (remarketing refuses 222); termination effective (capacity freed from the effective date only); a replacement shipper's default leaving the releasing shipper liable | every status, capacity and liability outcome matches its source [TARGET] |
| KA-CAP-06 | Make-up lots (§16.3.8; `c09_makeup_vintages.py`): the same 40-unit bank with expiry outside and inside the window ($0 and $80); credit on billing against credit on payment for an unpaid invoice; FIFO against earliest-expiry priority; an overdraw refusing 159 `MakeupCreditOverdrawn` | exact cash and quantity [TARGET] |
| KA-CAP-07 | Value components (§16.3.9; `c12_value_components.py`): contracted $78.374M and forecast $7.600M; zero-demand stress; identical flows under two classifications give the same total and different contracted subtotals; financing coverage counts contracted only; forecast shown as backlog refuses 288 | exact [TARGET] |
| GATE-CAP-01 (alias B3 GATE-TRF-LADDER) | 549B ladders for ≥ 10 pipelines whose parents disclose contract life (KMI, TC Energy, Williams, ET); an M1 pilot on an obtainable keyless posted §284.13(c) Index of Customers of Form 549B scope, full ladder at M4. Dataset 34 is separately keyed under OPEN-DATA-KEY, and the archive needs separate approval under OPEN-EBB-HARVEST (P7 C-27 and §52.3) | pass: ≥ 70% within ±1.5 yr of the disclosure; kill the 549B-only ladder if > 50% differ by > 3 yr unexplained [TARGET, B3 §7] |
| GATE-CAP-02 | Property test: 10⁴ random operation sequences | zero INV-CAP-01/02 violations [TARGET, MOR P03 C6] |
| GATE-CAP-03 | Encode the release sections of three real GT&Cs | No code change for ≥ 2 of 3 release sections. If > 1 of 3 needs bespoke code, retire to a per-tariff rules engine and keep the invariant as a post-check [TARGET, MOR P03 C6] |

### 16.10 Milestones

| Milestone | Firm deliverable |
|---|---|
| M0 | the first dated `PositionEvent` slice, from public rate orders and a public contract filing (D-12) |
| M1 | the `fpline-firm` algebra and calendar, with `TimeBasis` intervals; the versioned public `CapacityRight` pilot from a keyless posted 284.13(c) index of Form 549B scope, plus eTariff (D-12; OPEN-DLV-6); the first playable synthetic company's contract book, issued against its generator's declared corridor envelopes; the Keystone committed seed from CER; KA-CAP-01; KA-CAP-02; KA-CAP-03; KA-CAP-04; GATE-CAP-02; the GATE-CAP-01 pilot |
| M2 | RegCo recontracting with ROFR, contractual continuation, release and recall; the credit automaton (KA-CAP-05); the three value components (KA-CAP-07); regulator and shipper agents; the baseline candidates (§19.7.4) |
| M3 | firm issuance against Linepack's certified feasible sets (§13) where they exist |
| M4 | the full 549B ladder across filers; recontracting and attrition from the `RightSpellPanel` (P6 §49.7); contract NAV; open seasons and precedent agreements in gym v2; gathering make-up lots with the G&P module (KA-CAP-06; D-39 item 8); GATE-CAP-01; GATE-CAP-03 |
| M6 | multi-system campaigns with secondary markets across interconnected pipelines |

### 16.11 OPEN items

- **OPEN-CAP-1: resolved.** The posted 284.13(c) Index of Customers supplies the Form 549B scope without a key at M1 (OPEN-DLV-6; B7 D-12 M1). Dataset 34 requires a key and is `refused` under the OPEN-DATA-KEY default.
- **OPEN-CAP-2.** Overlapping-segmentation rules and NAESB WGQ capacity-release bid timelines (copyrighted v4.0) must
  be read per pipeline from GT&Cs. The tariff, not the plan, is the source.
- **OPEN-CAP-3.** Renewal calibration needs shipper identity. B3's dataset-34 export lacks shipper names, although
  284.13(c)(2)(i) requires them in the filing (B3 §1, checked nulls; ΔE-2).
- **OPEN-CAP-4.** Whether Part 284 negotiated-rate agreements may embed volume commitments is unread (MOR P03 C10).
- **OPEN-CAP-5.** The 2005 credit policy's new-construction rule was not read in full.
- **OPEN-CAP-6** (counsel; requested id). Four questions need a per-case reading and have no default:
  - how tariff suspension and termination clauses interact with 11 U.S.C. 365;
  - how they interact with NGA §7(b) abandonment;
  - whether a court's automatic stay bars remarketing during a proceeding;
  - how rejection damages net against collateral.

  Until a case is read, KA-CAP-05's statuses hold and remarketing waits for an effective disposition.

## 17. Gasday: nominations, scheduling, allocation and imbalances

Crate: `fpline-gasday` (class K; Cx-free). Sources: MOR P03 C4, C7, C8, C11, C15; R3 prefixes `nom_ sch_ alc_ imb_`;
DR L125; [V-eCFR] 284.12(a)(1), (b)(1)–(3) and 284.13(b), (d). The cycle times are from Order 809 (80 FR 23198, 2015)
[FACT V-S: Federal Register text via search, 2026-11-27].

### 17.1 Purpose and the questions it answers

Gasday turns rights (§16) and physical capability (Linepack, §13) into **scheduled quantities**, and measured flow
(Prover, §14) into **allocations** and **imbalances**. It keeps four ledgers that must never be merged: nominated,
scheduled, measured and allocated (DR L125). A posted scheduled quantity and a binding allocation (`alloc_binding`)
are LegalFacts; a flow estimate (`flow_estimated`) is a Claim (MOR P03 C4).

D-10 keeps named intraday hydraulic outputs at `ModelledUncalibrated` until D-14's hydraulic contract is met, and
KILL-PHYS-NULL applies. Scheduled quantities are acts, not estimates, so the cap does not bind them. 284.13(d)(1)
capacity schedules and no-notice estimates are their own quantity types [DESIGN, D-10].

| Q-id (IW-03) | Reader | Question | Recipe (milestone) |
|---|---|---|---|
| Q-SCHED-01 | Scheduler (pipeline role) | Given nominations, confirmations, rights and capacity, what is scheduled per point and segment in this cycle, and who is bumped? | `gasday schedule show` (M1) |
| Q-SCHED-02 | Shipper | Is my nomination confirmed? What is my priority class and my elapsed-prorated floor? | `gasday schedule show`; `firm right show` (M1) |
| Q-SCHED-03 | Gas control (Console, §23) | Which scheduled flow must the hydraulics deliver, and where is the system out of balance? | `gasday schedule show`; `gasday imbalance show` (M3) |
| Q-SCHED-04 | Accounting (Ledger, §25) | Do allocations close to measurement per point-day? What are the imbalances and cash-outs by shipper-month? | `gasday allocation show`; `gasday imbalance show` (M1) |
| Q-SCHED-05 | Auditor (gym) | Were similarly situated shippers treated alike, and did penalties reach shippers rather than the owner? | `gasday swap-audit run`; `gasday penalty-pool show` (M2) |

### 17.2 Objects and records

| Object (prefix) | Fields | Status |
|---|---|---|
| `Nomination` (`nom_`) | shipper; `cr_` or IT contract; cycle; gas day; receipt and delivery `PT-`; upstream and downstream party and contract; quantity (Dth/d); rank; package id | Claim of intent; its timestamp is a LegalFact |
| `Confirmation` (`cnf_`) | point; counterparty operator; confirmed quantity; cycle | LegalFact |
| `ScheduledQuantity` (`sch_`) | `nom_`; cycle; quantity; priority class; constraint that bound it; bumped quantity; EPSQ | LegalFact once posted |
| `Allocation` (`alc_`) | point; gas day; shipper and contract, or the OBA operator account; quantity; method; measurement vintage (`ms_`); state ∈ {provisional, binding, prior-period adjusted} | `alloc_binding` is a LegalFact; `flow_estimated` is a Claim |
| `Imbalance` (`imb_`) | shipper; contract; period; signed quantity and direction; tolerance band; the `CashOutRule` version (§17.3.5); tier quantities; directional index price (signed); settlement with payer and payee | LegalFact at settlement |
| `OBA` (`oba_`) | interconnect; counterparty operator; balance; cash-out or in-kind terms | LegalFact (284.12(b)(2)(i)) |
| `OperationalFlowOrder` (`ofo_`) | type (under- or over-delivery, system or point); scope; start and end criteria (tariff clause); tolerance; penalty rate; notice times | LegalFact |
| `Penalty` (`pen_`) | shipper; `ofo_` or tariff clause; quantity; rate; amount; waiver | LegalFact |
| `PenaltyCreditPool` (`pcp_`) | period; gross penalties; net cash-out; allowed offsets; credit key (tariff); credits by shipper | LegalFact; feeds the D-23 pass-through check |

The schedule and billing cite a standalone `CurtailmentEvent` (`curt_`, FMT-CURTAIL-1), whose id and receipt
remain stable across the affected schedules, allocation and crediting. §17.3.2 owns its evidence.

### 17.3 Mechanisms

#### 17.3.1 The NAESB WGQ cycle as incorporated by 18 CFR 284.12

284.12(a)(1) incorporates NAESB WGQ **Version 4.0 (September 29, 2023)**, with 2024 additions to standards 0.3.30,
4.3.23 and 5.3.74 [V-eCFR]. The standards are copyrighted, so the cycle table below comes from Order 809, which
FERC wrote into its own text [FACT V-S].

| Cycle | Nomination deadline (CCT) | Scheduled quantities to shipper | Flow begins | Bumps IT? | Elapsed hours h_e at flow |
|---|---|---|---|---|---|
| Timely | 1:00 p.m. day−1 | 5:00 p.m. day−1 | 9:00 a.m. | n/a (first cycle) | 0 |
| Evening | 6:00 p.m. day−1 | 9:00 p.m. day−1 | 9:00 a.m. | yes | 0 |
| Intraday 1 | 10:00 a.m. | 1:00 p.m. | 2:00 p.m. | yes | 5 |
| Intraday 2 | 2:30 p.m. | 5:30 p.m. | 6:00 p.m. | yes | 9 |
| Intraday 3 | 7:00 p.m. | 10:00 p.m. | 10:00 p.m. | no | 13 |

The gas day runs from 9:00 a.m. to 9:00 a.m. CCT [FACT V-S, Order 809]. Version 4.0 (Order 587-AA) left Manual 1
unchanged. Order 587-AB (91 FR 31651, 2026-05-28) names the five cycles and the 9 a.m.–9 a.m. CCT gas day. GT&Cs
reproduce WGQ 1.3.2(i)–(vi), so a pipeline's own tariff can confirm the times [FACT, MOR C072].

From the CFR text [V-eCFR, 284.12(b)(1)]: a firm shipper's intraday nomination has priority over interruptible
quantities already flowing, and the bumped shipper must be told whether it faces penalties. An intraday nomination
submitted the day before takes effect at 9:00 a.m. on the gas day.

Confirmation deadlines (other than ID3's 9:30 p.m.) and quick-response times are set in the NAESB text. They were not
verified (OPEN-SCHED-2), and they enter as per-pipeline tariff data.

#### 17.3.2 The priority automaton

**[DESIGN]** Each nomination is an instance of the automaton below; every transition is a pure function of (state,
cycle event, scheduler output). It lives in `registries/automata/nomination.toml` in `fpline-automata` (P5). The
automaton lint (MP §26.9 A1) checks that every state reaches a terminal state,
that every non-terminal state has a withdraw edge, and that no transition fires outside its cycle window.

  Draft ─submit(c)→ Submitted(c) ─validate→ Validated | Rejected(reason)
  Validated ─confirm(up, down)→ Confirmed(q_c = min(q_nom, q_up, q_down))
  Confirmed ─schedule(c)→ Scheduled(q_s ≤ q_c, class, binding constraint)
  Scheduled ─bump(c′ ∈ {Evening, ID1, ID2}, class = IT)→ Scheduled(q′ ≥ EPSQ) | Bumped
  Scheduled ─renominate(c′)→ Submitted(c′), keeping q_s until c′ schedules
  Scheduled ─gas day starts→ Flowing ─gas day ends→ Allocated(provisional) ─close→ Allocated(binding) ─PPA→ Adjusted

Confirmation takes the lesser of the confirmed quantities at an interconnect. That is the common NAESB practice [U,
standard text copyrighted]; a different confirmation rule must be cited from the tariff.

**The scheduling step** [DESIGN]. Scheduling in cycle c is a lexicographic programme over the priority lattice from
§16.3.3, PF > SIP > SOP > IT > AOT. Let N be the nominations confirmed in cycle c together with the schedules that
survive from earlier cycles. K is the joint set of point, segment, direction and shared-facility constraints, each
with total feasible capability cap_k at the anchored operating state, and A_kn is the amount of k that one unit of
n consumes. Each right group g is a right r on a directed segment s, with a_g,n = 1 when n draws on r at s and
X_g = X_r(s, d) (§16.3.1). Then for each class ℓ in order:

  maximise Σ_{n ∈ ℓ} q_n
  subject to:
    Σ_n A_kn q_n ≤ cap_k   for each k
    Σ_n a_g,n q_n ≤ X_g   for each right group g (rights, §16.3.1)
    L_n(ℓ) ≤ q_n ≤ q_c,n   for every n ∈ N
    q_n fixed for every class above ℓ

**Protection floors** [DESIGN]. L_n(ℓ) carries the bump and protection rules below into the programme. A new
nomination has L_n = 0. A schedule surviving with scheduled quantity q_s,n has:
- firm (PF, SIP or SOP): q_s,n at every stage, because no nomination bumps firm (INV-SCHED-03, FPLINE-REF-741);
- IT: q_s,n in a cycle marked "no" in §17.3.1. In a cycle marked "yes", keep the floor at EPSQ_n through PF, SIP
  and SOP. After all three firm classes are fixed, minimise the total reduction of carried IT quantities, allocated
  by the cited bump rule. The retained quantities then become the IT floors for the IT and AOT stages. AOT follows
  the tariff's overrun rule, or the IT rule if the tariff leaves it unspecified.

A survivor its shipper has renominated takes min(q_s,n, q_c,n) in place of q_s,n, and validation keeps q_c,n at or
above EPSQ_n; an unchanged survivor has q_c,n = q_s,n. Confirmation and scheduling apply §17.3.3's remaining-day
bound. Variables of classes not yet staged stay free inside
[L_n(ℓ), q_c,n], so a stage takes only what the floors leave. Floors that are jointly infeasible against cap_k at
any stage are the curtailment trigger below; the programme never relaxes a floor itself. *Why:* without floors each
stage maximises its class total, so a same-class firm nomination is pro-rated against a protected firm schedule (70
protected and 31 new under 100 give 69.31 and 30.69), and a firm stage can take scheduled IT to zero in ID3 or below
EPSQ in a bump cycle.

The rights constraint is grouped, never per nomination: two 80 Dth/d packages under one 100 Dth/d right on the same
segment share 100, however loose the physical capacity. A group counts every package, unchanged protected schedule
and flex nomination drawing on the right, including the holder's own quantity before an intraday release takes
effect or after a recall; a replacement shipper's nominations draw on the child's group only, because X_r already
nets out active children (§16.3.1). Each is counted on the daily or elapsed and remaining grain of §17.3.3. Disjoint
segments and opposite directions stack only as the tariff permits (OPEN-CAP-2). The same checker runs on prepared
and committed schedules.

Within a class, the cited tariff rule allocates at every bottleneck, including simultaneous cuts, residual reruns,
caps and ties, dividing only the quantity above the floors: pro rata (q_n = L_n(ℓ) + α_ℓ,k · (q_c,n − L_n(ℓ)) at a
single cut) unless the tariff ranks by rate or contract date. A prescribed result is a constraint on the programme.
The throughput objective only breaks a result the published rule leaves underdetermined, and that interpretation is
cited. *Why:* with two intersecting cuts and a nomination crossing both, per-cut pro rata and a throughput sum can
disagree.

Bumping applies only to IT, and only in the cycles marked "yes" in §17.3.1, subject to the stage floors above.
Only the curtailment path below can force a reduction to a carried firm schedule.

**Curtailment** [DESIGN]. A genuine loss of capability, such as a station outage after ID2, can make previously
feasible floors L_n jointly infeasible against the derated cap_k. It opens a curtailment
event under the tariff's separately cited curtailment rule and operating floor, which sets the reduced floors the
stage then runs on; it is never a bump. The event binds its system, gas day, cycle, event instant and tariff
clause/version to the initiating schedule receipt and anchor. Keep the predecessor schedules, affected rights,
elapsed quantities, cause, remaining-flow limits and notice receipts under the source access scope. A corrected
event supersedes the prior record. Gasday, Prover, and each affected schedule or credit cite the same eligible
event vintage and receipt, with custody checked under §45.3. Firm shortfall and the inputs
to any reservation-charge credit go to Firm and Tariff (§19.3), even when no remedial choice is feasible. A
competing nomination of equal priority cannot use this path, and D-04's authority boundary applies.

cap_k is an input to Gasday, built from Linepack's total capability Claims, derates and boundary conditions.
Protected schedules enter only as members of N with their floors, never also as a reservation in cap_k; the
scheduler reserves, once, only tariff obligations that are not nominations (for example an operating reserve the
tariff names). Where D-15 requires it, the committed schedule gets a final joint feasibility check against Linepack.
The operationally available capacity posting is an output, derived from the cleared state under the posting rule and
never fed back as cap_k; the previous posting is comparison evidence. *Why:* a posting of 30 beside 70 already
scheduled is not a total cap of 30, and a low posting must not ratify itself. 284.13(d)(1) requires design capacity,
scheduled quantities and available capacity to be posted "whenever capacity is scheduled", each its own quantity
type, so OB-OAC fires once per cycle [V-eCFR; MOR C079, C080]. Gasday never edits physics (D-06).

#### 17.3.3 Elapsed-prorated scheduled quantity (EPSQ)

**[DESIGN]** EPSQ is the cumulative quantity theoretically flowed under the effective schedule history, never
telemetry. For uniform hourly service, let S_j be the gas-day total last scheduled, E_j the EPSQ at that schedule's
flow instant and T_j the tariff proration hours then remaining. At the next cycle's flow instant, Δh hours later
on that same proration basis:

  E_next = E_j + (S_j − E_j) · Δh / T_j

With MDQ the contract's daily quantity, uniform hourly service can reach at most E_next + (MDQ / H_day) × T_next,
where H_day and T_next are the full and remaining proration hours on the same tariff basis. An actual-hours
convention uses 23, 24 or 25 hours, and a filed hourly rate or DST convention is applied as written. MDQ / H_day is
the `UniformProfile` conversion of §16.3.1, used only for uniform hourly service. A right with a filed exercise
profile uses that profile's remaining allowance instead. A bump or renomination preserves the E_next floor. Gasday
persists each cycle's zoned schedule, its UTC instants and the proration factors, and telemetry serves only
measurement and settlement. *Why:* reading flowed telemetry, or prorating the latest daily total as if it had held
all day, moves the floor.

Known answers (KA-SCHED-02). Order 809 footnote 132 [FACT V-S]: a 2,400 Dth/d contract with 8 elapsed hours at
50 Dth/h has 400 elapsed, so the maximum is 400 + 100 × 16 = 2,000 Dth/d. PG&E CGT's worked chain [FACT, Pipe
Ranger "Elapsed Pro Rata Scheduled Quantity", read 2026-11-28]: 12,000 Dth at Evening gives an ID1 EPSQ of
12,000 × 5/24 = 2,500; an ID1 schedule of 12,000 gives 2,500 + 9,500 × 4/19 = 4,500 at ID2; an ID2 schedule of
15,000 gives 4,500 + 10,500 × 4/15 = 7,300 at ID3. CGT runs a Pacific-time gas day, so it fixes the arithmetic, not
the CCT clock.

#### 17.3.4 Allocation and conservation

**[DESIGN]** Prover owns the single allocation and vintage contract (§14.6–§14.7): the exact point-day identity of
D-08, integer settlement quanta, the effective PDA's cited weights (confirmed nominations or final scheduled
quantities) and remainder rule, and the OBA operator leg as a typed account beside the shipper accounts.
A top-layer coordinator (§42.3) passes neutral, immutable Gasday confirmation and schedule records and independent
measurement/PDA vintages to Prover. Gasday consumes the returned shipper and OBA-account rows and binds the allocation
receipt at commit. BD-160 and BD-162 test the composition, including correction and mismatched input vintages,
without a Gasday–Prover dependency. Closure is exact by vintage before commit. Measurement corrections stay open for 6 + 3
months (D-08); a PPA replays the original gas day's effective PDA and books only the signed delta against the
previous accepted vintage, so a posted allocation is never restated (D-07). Physical and title close are §14.7's.
LAUF is a residual, never attributed to a shipper except through the tariff's in-kind retention percentage
(INV-SCHED-07; D-08); its posterior is §14.9's. *Why:* one owner, where two copies had already diverged on pro rata
to confirmed versus scheduled quantities.

#### 17.3.5 Imbalances, cash-out and OBAs

For shipper s, contract c and period t:

  I_s,c,t = Σ_d [ alc_receipt · (1 − f) − alc_delivery ]

Shipper imbalances are positions, not failures (MOR P03 C4). They are netted across a shipper's contracts and traded
between shippers where the operational impact is similar (284.12(b)(2)(ii) [V-eCFR]).

**[DESIGN] Cash-out is a signed `CashOutRule` executed as filed (C-06).** Each tariff's rule is an AST with these
fields, and none has a default:
- direction: whether gas is owed to the transporter or to the shipper;
- the payer and payee in each direction;
- the index: its locations, publication, averaging method, and the directional selection, for example the highest
  weekly average where gas is owed to the transporter and the lowest weekly price where it is owed to the shipper;
- the index as a signed price, which may be negative;
- any additive charges or credits;
- the tier boundaries, and whether a factor applies marginally to the part of the imbalance in each tier or to the
  whole imbalance;
- the ratio's denominator, stated explicitly (for example, receipts net of in-kind fuel);
- floors, caps and rounding.

Money is signed, with payer and payee explicit. The general marginal form is

  pay_shipper→transporter = Σ_j q_j(|I|) × g_j(P_dir) + additive charges,   with direction set by sign(I),

where q_j is the quantity in tier j and g_j is the tier's filed price function, often a multiple m_j × P_dir. The
amount reconciles exactly to the title transfer, so that the cashed-out quantity zeroes the imbalance.

Ruby Pipeline's GT&C §10.3 (version 5.0.0, effective 2023-05-22) is the reference rule [FACT V-R5]:
- the ratio is the imbalance over the shipper's receipts net of in-kind fuel;
- the tiers are 0–5%, 5–10%, 10–15%, 15–20% and above 20%, applied marginally;
- long imbalances (transporter pays shipper) take 100, 90, 80, 70 and 60% of the MIP;
- short imbalances (shipper pays transporter) take 100, 110, 120, 130 and 140% of the MIP;
- the MIP is the highest NGI weekly average where gas is owed to the transporter and the lowest weekly price where
  it is owed to the shipper.

The tariff's own example is a 100 Dth short on 1,000 Dth of net receipts: 50 Dth at 100% and 50 Dth at 110%. At an
MIP of $2.00 that is $210, a $10 penalty over the market benchmark [R5-sims `c06_cashout_signs.py`].

**Negative indices are executed, never repaired.** At an MIP of −$2.00 the same short pays −$210. The transporter
pays the shipper $210 against a −$200 benchmark, so the penalty is −$10. A multiplicative factor above 1 reverses
the prose ordering "the short pays more than market". In a property test over prices in [−5, 10] $/Dth, the
ordering fails in exactly the draws with a negative index and some quantity above the first tier, 5,917 of 20,000.
It never fails at a non-negative price.

Gasday executes the filed formula and emits an `ordering_inversion` diagnostic with the incentive it implies. It
never substitutes a corrected formula, because only the tariff can do that.

A zero denominator with a nonzero imbalance has no ratio. It refuses unless the rule supplies a case. An unfiled
cash-out rule refuses (FPLINE-REF-745, extended from penalties to cash-out).

NGI prices are licensed data (INV-MKT-04), so a public fixture uses the filed formula with a stated synthetic index
path. *Why:* the old prose form claimed m_j^long ≤ 1 and m_j^short ≥ 1 as an ordering on payments. That holds only at
a positive index, and it left the denominator and the direction of index selection implicit.

If a tariff has imbalance penalties, it must offer parking and lending or similar services (284.12(b)(2)(iii)), and
Cushion models those (§20.2). OFOs and cash-outs sit at DR L125 and
L507 (MOR C036).

#### 17.3.6 OFOs, critical days, penalties and credit-back

- **OFOs.** A pipeline must minimise the issuance and adverse impact of OFOs, and must state in its tariff clear
  standards for when they begin and end (284.12(b)(2)(iv) [V-eCFR]).
- **Penalties.** They are allowed only "to the extent necessary to prevent the impairment of reliable service", and
  "Pipelines may not retain net penalty revenues, but must credit them to shippers in a manner to be prescribed in
  the pipeline's tariff" (284.12(b)(2)(v) [V-eCFR]).

The OFO automaton is `Normal → Alert(posted) → OFO(type, scope, tolerance, penalty) → Lifted`:
- entry and exit edges are guarded by the tariff's stated criteria, evaluated on Linepack's state (a Claim with a
  stated evidence class);
- an OFO without a cited begin criterion refuses (FPLINE-REF-746).

**Penalty credit-back** (D-23, physics). For each tariff crediting period:

  Π_net = Σ penalties + Σ net cash-out gains − allowed offsets (tariff)
  credit_s = Π_net × key_s,   Σ_s key_s = 1
  owner retention = Π_net − Σ_s credit_s = 0   (INV-SCHED-04)

Net cash-out gains are signed, at the transporter's own cost of the gas bought or sold. A negative-index period can
make them negative.

The credit key is a tariff parameter. D-23 and D-36 specify credit to non-offending shippers. The CFR says
"shippers, in a manner prescribed in the tariff", so the default key is non-offending shippers pro rata to
reservation billing determinants, and a cited tariff clause overrides it (OPEN-SCHED-1, accepted).

**The OFO-maximiser check** (D-36). An owner-role policy that issues OFOs, or tightens tolerances, to harvest
penalties must gain nothing. Over paired episodes that differ only in OFO policy, the owner value column may not
rise with Π_net. Any gain must be explained by operating effects such as avoided linepack drawdown or deferred
compression, recorded as attributed terms (GATE-SCHED-02).

#### 17.3.7 The identity-swap nondiscrimination check

**[DESIGN, D-36]** Let σ permute shipper identities within a class of similarly situated shippers. Such a class
shares rate schedule, priority class, points, contract terms that matter under the tariff, and credit class. It
includes affiliate and non-affiliate shippers together, which is the point. Let F be the scheduling, allocation,
penalty, discount and waiver map. Equivariance is:

  F(σ · inputs) = σ · F(inputs)

Any difference must be explained by a recorded attribute that the tariff makes relevant, such as a contract-date
ranking or a filed non-conforming provision. Otherwise it is an undue-discrimination finding (284.7(b), 284.10(c),
ICA §3(1) for liquids).

The check runs after the episode on the full action log (D-23). It runs at commit only for the deterministic
scheduler path, where a non-equivariant result is a code defect, not a policy choice.

Thresholds [TARGET, MOR P03 C8]: 0 unexplained differences over 10³ random permutations per episode family, and a
false-alarm rate ≤ 5% on a seeded corpus of legitimate, attribute-driven differences.

### 17.4 Invariants, guards, refusals and obligations

| ID | Rule |
|---|---|
| INV-SCHED-01 | Allocation completeness: exact point-day closure at commit over the eligible shipper/contract accounts and the OBA operator account, at the authoritative measurement vintage (§14.6; D-08) |
| INV-SCHED-02 | Priority order: at a binding constraint, no class is scheduled while a higher class is cut there, except for the protection floors of §17.3.2. |
| INV-SCHED-03 | §17.3.2 governs IT bumps and separate tariff curtailment after a documented loss of capability. The prior schedule remains visible. |
| INV-SCHED-04 | Owner net penalty retention = 0 in every crediting period (284.12(b)(2)(v)) |
| INV-SCHED-05 | Identity-swap equivariance (§17.3.7) |
| INV-SCHED-06 | Scheduled quantities and binding allocations are LegalFacts. Intraday physical estimates are Claims capped at `ModelledUncalibrated` (D-10). |
| INV-SCHED-07 | Imbalances are positions. Title balances per system-period. LAUF is a residual and is never shipper-attributed except through the tariff retention percentage (D-08). |
| INV-SCHED-08 | Every discount, waiver and penalty waiver is entered in the precedent registry with its conditions, so similarly situated shippers can be compared (MOR P03 C8) |

Refusal codes (§7.6). The 1xx conservation refusals merge into P2's 101 and 102; Gasday's 7xx is 740–759.

| Code | Refuses | Kind |
|---|---|---|
| FPLINE-REF-101 (§7.6) | AllocationIncomplete: an allocation commit where Σ alc ≠ M for a point-day | conservation, physics |
| FPLINE-REF-102 (§7.6) | TitleUnbalanced: a period close with an unbalanced title ledger | conservation, physics |
| FPLINE-REF-740 (§7.6) | a schedule that violates the priority order (INV-SCHED-02) | physics |
| FPLINE-REF-741 (§7.6) | a bump outside Evening, ID1 or ID2, or a bump of firm | physics |
| FPLINE-REF-742 (§7.6) | an intraday reduction below EPSQ | physics |
| FPLINE-REF-743 (§7.6) | a quantity scheduled above its confirmed quantity, or without confirmation | physics |
| FPLINE-REF-744 (§7.6) | a crediting period that closes with owner penalty retention > 0 | physics (D-23) |
| FPLINE-REF-745 (§7.6) | a penalty, or a cash-out, without a tariff clause or filed `CashOutRule` (§17.3.5) | physics |
| FPLINE-REF-746 (§7.6) | an OFO without cited begin and end criteria, or without posting | physics |
| FPLINE-REF-747 (§7.6) | an unexplained identity-swap difference | audit verdict; fails the episode (D-23) |
| FPLINE-REF-748 (§7.6) | a missed posting obligation (below) | physics in the gym; a prepared effect in Live-advisory |

The obligation clocks below follow the MOR C079/C080 corrections.

| Obligation clock | Deadline | Source |
|---|---|---|
| OB-NOM | each cycle's deadlines (§17.3.1) | Order 809; Order 587-AB; tariff |
| OB-RELEASE-CONTRACT | where a contract is required, within one hour after the pipeline is notified of the release, without inhibiting the earliest available nomination | 284.12(b)(1)(ii)(A) [V-eCFR] |
| OB-POST-TXN | a transaction's posting by the first nomination under it; daily for IT | 284.13(b), (b)(2) [V-eCFR] |
| OB-OAC | point capacity and scheduled quantities, posted whenever capacity is scheduled: **per cycle** | 284.13(d)(1) |
| OB-NONOTICE | no-notice volumes by 11:30 a.m. CCT on day + 3; updates within 10 business days after the month | 284.13(d)(1); Order 720 |
| OB-IOC | Index of Customers on the first business day of each quarter | 284.13(c)(1) |
| OB-PEAKDAY | peak-day and storage capability filing by 1 March | 284.13(d)(2) [V-eCFR] |
| OB-OFO-NOTICE | as the tariff specifies | 284.12(b)(2)(iv); tariff |
| OB-PENALTY-CREDIT | the tariff's crediting period | 284.12(b)(2)(v); tariff |
| OB-REFUND | refunds within 60 days of the final order, then a report within 30 days | 154.501(a), (e) |
| OB-INDEX-DECREASE | the 1 July decrease when the ceiling falls below the filed rate | 342.3(e) |
| OB-311-REVIEW | the NGPA §311 rate review cycle | 284.123(g)(9) |
| OB-SOC-POST | Standards of Conduct postings, within 7 business days | 358.7(g)(1) |
| OB-WAIVER-POST | a tariff waiver or discretionary act posted within 1 business day | 358.7(i) |

Business-day deadlines bind the applicable jurisdiction, controlling rule and versioned source-linked calendar
under §38.5. With a missing calendar, report `unavailable{missing_business_day_calendar}` and retain the open
obligation. The OB-NONOTICE D + 3 posting uses the gas-day clock (§9.3); the month-end update uses business days.

**Standards of Conduct release** (MOR C075) [DESIGN]. Non-public transmission information becomes readable by
marketing-function principals only after it has been posted publicly to all customers (284.13; 358.2(d)). The
release is modelled as a transition from the wall to a posting record. A breach is remedied by immediate posting
(358.7(a)(1)); for non-public customer information or CEII only a notice is posted (358.7(a)(2)). Memory, caches,
indexes and fine-tuning data shared across functions are conduits (FPLINE-REF-301). Sales solely from own production,
or own gathering and processing, are not marketing functions (358.3(c)(2)(iii)–(iv); MOR C004).

### 17.5 Agent surface

| Verb | Inputs → outputs | Effect class |
|---|---|---|
| `fpline gasday nomination prepare --cr <cr_> --cycle timely --day 2027-01-15 --qty 25000` | → `nom_` draft with priority class and EPSQ; key `fpline1:sim.<scenario>.<seal8>:nom:CTR-0042:PT-0007:GD2027-01-15.TIM:g0` | prepare → nom |
| `fpline gasday schedule prepare --cid C000581 --day 2027-01-15 --cycle id1`; `schedule show` | → `sch_` set, binding constraints, bumps | prepare → sched (gym: commit; Shadow: replay; Live: prepared, unminted); show is read |
| `fpline gasday allocation prepare --pt <PT-> --day <d>`; `allocation show` | → `alc_` with method and closure residual (must be 0) | prepare → alloc (gym commit; Shadow replay); show is read |
| `fpline gasday imbalance show --shipper <id> --month 2027-01` | → `imb_`, cash-out tiers and credits | read |
| `fpline gasday ofo prepare --scope <SEG-> --type under` | → `ofo_` draft with cited criteria and notice obligation | prepare → ofo (`EFFECT-OFO-POST`) |
| `fpline gasday penalty-pool show --period 2027-Q1` | → `pcp_` with owner retention (must be 0) | read |
| `fpline gasday swap-audit run --episode <ep_> --perms 1000` | → equivariance report with explained and unexplained differences | compute (G, S; L → 305) |

WF-10 starts each cycle from its exact confirmation set or sourced cutoff disposition and preserves eligible
prior schedules (§17.3.2). Allocation consumes the eligible schedule and measurement vintages once per point/day
(§14.6). Cash-out and crediting emit their own receipts when due under §§17.3.6–17.4, including at M2 before the
WF-06 card ships. Direct and nested WF-10 starts use the same child occurrence and originating request under §6.4.
In Shadow, §6.4's forecast or analysis-only status provides no observed settlement evidence. Close follows §25.8.

The in-window WF-10 correction uses the registered `fpline prover ppa prepare` route (§44.3), with the source-correction
identity and point or meter keyed to the original production month (§9.5, §44.4). Gas day is evidence.
The MeasurementAuthority's prepare binds the predecessor vintage. Original-key replay returns its receipt,
a different request cannot post the same correction twice, and post-close billing consumes the bound correction
receipt under §19.3.

### 17.6 Gym hooks

| Element | Sealed truth | Agent observes |
|---|---|---|
| Physical flow | true hourly flow and linepack (Linepack world engine) | SCADA-like Claims at their latency; meter data on the measurement clock |
| Capacity | true capability per constraint | its own posted OAC, which it must set |
| Shippers | nomination policies; their imbalance tolerance | nominations, confirmations, trades |
| Measurement | true quantities; meter error process | measured quantities, with corrections inside 6 + 3 months |

- **Physics** (D-23): the NAESB automaton, the priority programme, EPSQ, allocation closure and penalty credit-back.
- **Audited after the episode:** identity-swap nondiscrimination, and whether penalties were "necessary to prevent
  impairment" against the sealed system state; either failure fails the episode. Withholding is Firm's (§16.7).
- **Sealed truth against observed:** the agent schedules from posted capacity and measured quantities; the scoring
  process knows true flow, so it can attribute an imbalance to shipper, meter or LAUF. Shipper nomination policy is
  a Shadow ensemble axis (B2 §8.5).

### 17.7 Public-data hooks

| Source | Use | Status |
|---|---|---|
| EBB OAC and scheduled quantities by cycle (284.13(d)(1)) | real cycle behaviour; the GTN archival replay fixture | `OPEN-EBB-HARVEST` defaults to no collection; an archive-only collector starts after owner approval (D-13). No bulk backfill without that approval (D-13 supersedes MOR C008/C093 "backfill first"); no probe runs before approval either (D-12 default). GTN's first served gas day is 2015-06-01 (P6 §46.4, measured; KA-DATA-10) |
| EBB notices (critical and non-critical, OFOs) | OFO frequency and duration per pipeline | the same posture |
| 284.12(b)(3)(v) archives | pipelines must keep 3 years of archived information "available for a reasonable fee" [V-eCFR] | a possible paid route to EBB history; owner decision under D-13 (OPEN-SCHED-5) |
| Form 2 p.520 and p.521 | annual system receipts, deliveries, fuel and LAUF | XBRL, PUDL pinned (`Reported{ff_}`) |
| CER daily key-point throughput | Alliance border (SYS-GAS-1); Viking Emerson I (SYS-GAS-2); GTN Kingsgate is demoted (D-14) | Open Government Licence |

### 17.8 Known-answer tests and gates

| ID | Test | Threshold |
|---|---|---|
| KA-SCHED-01 | The Order 809 cycle table (§17.3.1) is reproduced by the automaton's clock | exact |
| KA-SCHED-02 | Footnote 132 EPSQ example; CGT's 2,500 → 4,500 → 7,300 Dth chain (§17.3.3); spring and autumn clock-change days under the pinned tariff convention, including full-day uniform actual-hours proration from zero accrued; a cycle whose physical flow differs from the theoretical flow | 2,000 Dth/d, each CGT floor and the tariff-specific DST results exactly. Under actual-hours proration, a full day admits exactly MDQ on either length [TARGET] |
| KA-SCHED-03 | The 5 classes × 5 cycles bump matrix, plus a station loss after ID2 that curtails firm at ID3 under the cited rule, and an equal-priority ID3 nomination that cannot use that path | 25 of 25 match; the curtailment records shortfall and credit inputs [TARGET] |
| KA-SCHED-04 | Allocation closure on 10³ synthetic point-days for each method; a 95 Dth point with 100 Dth scheduled and a −5 Dth OBA leg, then a corrected meter vintage under an unchanged schedule; a point-day where confirmed and scheduled weights give distinct authorised results | residual 0 exactly [TARGET] |
| KA-SCHED-05 | Cash-out (§17.3.5; R5-sims `c06_cashout_signs.py`), on Ruby GT&C §10.3 with a synthetic index path. Cases: the tariff's own 100 Dth short on 1,000 Dth ($210 at $2.00; 50 at 100%, 50 at 110%); the same short at −$2.00 (−$210, with an `ordering_inversion` diagnostic); a 250 Dth long (25%) at ±$2.00 (∓$400); directional index selection over four weekly prices; zero net receipts with a nonzero imbalance (refusal); a rule with no filed clause (745) | to the cent; the filed formula is never altered |
| KA-SCHED-06 | Scheduling feasibility (§17.3.2): two 80 Dth/d packages on a shared 100 Dth/d right under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100, protected firm 70 and a new divisible confirmation of 31, once lower class and once same firm class under pro rata; an ID1 bump fixture with capability 100, carried IT 100, accrued EPSQ 25, and new PF 20 and SIP 60 within their remaining-day bounds; infeasible floors after a derate; a three-path, two-cut network checked independently with one path on both cuts | ≤ 100 Dth/d clears on the shared right. In both protected cases, incumbent 70 and newcomer 30 clear, leaving 1 of 31 unserved. In the bump case PF 20, SIP 55 and IT 25 clear, leaving 5 of SIP unserved. The derate opens a curtailment record without solver relaxation. The cited rule's allocation is reproduced exactly [TARGET] |
| GATE-SCHED-01 | Identity swap (§17.3.7) | 0 unexplained over 10³ permutations; false alarms ≤ 5% [TARGET] |
| GATE-SCHED-02 | The OFO-maximiser check | the owner value column shows no positive dependence on Π_net beyond attributed operating terms, at 95% confidence over ≥ 200 paired episodes [TARGET] |
| GATE-SCHED-03 | A 90-day GTN EBB panel, an archival fixture collected only where D-13 permits (MOR C008, C093), in two lanes: (a) observation parity on posted scheduled quantities, timing and schema; (b) allocator replay, only from complete pre-cycle inputs at the information cutoff (nominations, confirmations, eligible rights, capability and derates, carried schedules, rule editions), with posted results withheld | ≥ 95% of point-cycles on each claimed lane, with input-eligible and published denominators, missingness and mismatches classified [TARGET]. Without complete archival inputs, lane (b) is reported unavailable and allocator qualification uses complete synthetic schedules |

**M3 stage receipts** [DESIGN]. The Gasday replay child produces the complete allocator witness for
GATE-SCHED-03/M3/synthetic. GATE-SCHED-03/M3/archive carries separate GTN observation-parity and allocator-replay
receipts, conditional on OPEN-EBB-HARVEST and evidence admitted under D-13. The default is `NOT-RUN`; an archive with incomplete pre-cycle
inputs can support observation parity while allocator replay remains unavailable. BD-215 uses only the registered
eligible stages (§52.3).

### 17.9 Milestones

| Milestone | Gasday deliverable |
|---|---|
| M1 | Timely-only scheduler, allocation closure and title ledger for the first playable synthetic company; KA-SCHED-01, 02, 04 and 06 |
| M2 | full five-cycle automaton, bumping, EPSQ, OFOs, penalties and the credit pool in RegCo; GATE-SCHED-01, 02 |
| M3 | the complete synthetic scheduler continuation; the GTN archival lanes of GATE-SCHED-03 reported as pass, fail or unavailable under D-13; Keystone hands off to Batch (§18) |
| M4 | the commercial layer: release-to-nomination integration; OBA with interconnected pipelines |
| M5 | operator allocation and measurement data replace the EBB proxies |

### 17.10 OPEN items

- **OPEN-SCHED-1: accepted.** The credit goes to non-offending shippers by default, and a cited tariff clause
  overrides it (284.12(b)(2)(v): "in a manner to be prescribed in the pipeline's tariff").
- **OPEN-SCHED-2.** NAESB WGQ v4.0 confirmation and quick-response deadlines are unverified (copyrighted). They are
  per-pipeline tariff data until read.
- **OPEN-SCHED-3 is `OPEN-SOC-AI`** (owner, D-I). Do Standards of Conduct apply to AI agents acting for a
  transmission function? The default is walls as gym physics, through function-scoped agents (D-05).
- **OPEN-SCHED-4** (owner and counsel). May any commercial effect, such as a nomination, schedule or OFO, ever be
  delegated to an agent? This is MOR P03 C17(a). The default is no (D-02).
- **OPEN-SCHED-5** (owner, D-13; under `OPEN-EBB-HARVEST`). Should the plan buy 3 years of EBB archives under
  284.12(b)(3)(v), for the GTN fixture or a D-14 slot? The default is no purchase.

## 18. Batch: liquids scheduling, prorationing, linefill, transmix and the quality bank

Crate: `fpline-batch` (class K; Cx-free). It serves SYS-LIQ-1 Keystone (C001060, Haskett monthly) and the D-14
SYS-LIQ-2 ceiling fixtures (SFPP and Epping, §19.8.6). Marketlink (C003649) is a Page 700 COS candidate (D-14).
Sources:
- MOR P03 C12, which marks prorationing and the quality bank [U];
- DR L166; R6 §16.1 (CER `apportionment.csv`, Keystone volumes); B3 §1 Keystone facts;
- [FACT V-S] ICA §1(3)(a), §1(4) and §3(1) (Hepburn Act 1906 common-carrier status), FERC prorationing precedent,
  and the AD22-7-000 notice of inquiry, all via search on 2026-11-27.

### 18.1 Purpose and the questions it answers

An oil pipeline is a common carrier under the ICA, not an open-access contract carrier under the NGA. It must
transport "upon reasonable request" and may not give undue preference. Capacity is allocated monthly by nomination
and, when it is oversubscribed, by a filed **prorationing** (apportionment) rule rather than by firm rights. Batch
also holds the liquids-only commercial records: batches and cycles, linefill, transmix, the quality bank and
tankage.

**[DESIGN] The Canadian lane.** A Canadian movement uses the applicable CER tariff and orders, resolved per service
by `JurisdictionalBasis`, never the US regime borrowed at the border; §18.3.6 is the ICA lane. Under the Canadian
Energy Regulator Act an oil pipeline company must receive, transport and deliver all oil offered, subject to the
regulations and conditions (s. 239(1)), while gas or another commodity is carried on Commission order (s. 239(2))
[FACT, Justice Laws, Act current to 2026-11-12, read 2026-11-28]. Nomination, apportionment, position, linefill,
transmix, quality-bank and tankage types are shared across lanes, and every rule is sourced at its transaction and
effective-date grain.

| Q-id (IW-03) | Reader | Question | Recipe (milestone) |
|---|---|---|---|
| Q-LIQ-01 | Carrier scheduler | Given monthly nominations and capacity, what is each shipper's allocation under the filed rule, and what is the batch schedule? | `batch apportionment prepare` → `batch cycle prepare` (M1) |
| Q-LIQ-02 | Shipper | What is my history, my apportioned volume, my linefill obligation and my quality-bank position? | `batch apportionment show`; `batch linefill show`; `batch qbank show` (M1) |
| Q-LIQ-03 | Rates analyst (§19.6) | Which movements carry which rates, and under the index ceiling? | `ratebase screen run --recipe ceiling` (M0) |
| Q-LIQ-04 | Auditor (gym) | Did apportionment treat similarly situated shippers alike, and did the new-shipper pool follow the tariff? | `gasday swap-audit run` (M2) |
| Q-LIQ-05 | Keystone value (B3) | How much of the 585 kb/d committed capacity is contract, and how much is walk-up? (B3 §1 #30) | `firm ladder show --cid C001060` (M1) |

### 18.2 Objects and records

| Object (prefix) | Fields |
|---|---|
| `LiquidsNomination` (`lnm_`) | shipper; month; origin and destination; grade; volume (bbl/d); committed or uncommitted; nomination timestamp |
| `ShipperHistory` (`hst_`) | shipper; base period; shipments; status ∈ {regular, new}; date status changes; transfer restrictions |
| `ApportionmentEvent` (`apr_`) | line segment; month; capacity C; total nominated; apportionment % ; rule (tariff clause); allocations by shipper |
| `Batch` (`btch_`) | shipper; grade; volume; origin; tender time; sequence position; head and tail positions (linear-referenced); destination; delivery time |
| `Cycle` (`cyc_`) | segment; period; grade sequence; minimum batch sizes |
| `Linefill` (`lfl_`) | segment; volume required; title lots, each with owner (shipper, carrier, affiliate, JV or shared), custodian, quantity and basis, funding, return obligation and accounting policy (§18.3.4); valuation basis |
| `Interface` (`ifc_`) | the two batches; position; estimated mix-zone length σ_x; cut points |
| `Transmix` (`tmx_`) | the `ifc_` it came from; volume; disposition (downgrade, reprocessing); cost allocation key |
| `QualityBankEntry` (`qbe_`) | shipper; month; tendered standard volume, mass and component amounts; quality vector (API gravity, sulfur, and others per tariff); settlement quantity and its billing basis (§18.3.5); value differential; adjustment |
| `Tank` (`tnk_`) | terminal; shell capacity; working capacity; heel; inventory by owner; service (incidental to transportation or separate) |

### 18.3 Mechanisms

#### 18.3.1 The nomination month and apportionment

Shippers nominate monthly volumes by a tariff deadline. The carrier compares the nominations with capacity C_m on
each constrained segment. If Σ nominations ≤ C_m, everyone gets what they nominated. Otherwise the filed rule
apportions:

  apportionment %_m = (Σ_s n_s − C_m) / Σ_s n_s

There is no uniform FERC rule. Prorationing policies are tariff-specific and reviewed under the ICA's undue-
preference standard [FACT V-S]. Precedents: **Enbridge North Dakota**, 90% for regular and 10% for new shippers,
with the cap per new shipper cut from 2.5% to 1%; **Colonial**, a regular and new shipper split with a lottery;
**Platte (2010)**, where a new shipper becomes historical after 6 months; and **FERC AD22-7-000**, a notice of
inquiry on prorationing under anomalous market conditions (issued 17 February 2022; 87 FR 10355, 24 February 2022),
terminated on 10 December 2024 (89 FR 99249) [FACT, V-P: Federal Register text, read 2026-11-28].

**[DESIGN]** For a tariff that provides a capped equal-share new-shipper pool, Batch uses:

  regular pool R_m = (1 − φ) · C_m,   new pool N_m = φ · C_m
  a_s = min(n_s, R_m · H_s / Σ_{s' regular} H_s')   for regular s; any shortfall is redistributed iteratively
  b_s = min(n_s, κ · C_m), a_s = min(b_s, λ)   for new s
  Σ_new a_s = min(N_m, Σ_new b_s)

Here H_s is history over the base period, φ the new-shipper share and κ the per-new-shipper cap. To find the equal
share λ, redistribute any shortfall among new shippers still below b_s until the pool fills or all caps bind. Send
the remaining capacity to regular shippers only if the filed rule permits. A tariff with a different sequence, a
single-pass share or a lottery uses its own encoded rule. The historical Enbridge ND parameters φ = 0.10 and
κ = 0.025 or 0.01 are dated inputs; the effective edition supplies the full method. Every allocation cites its
clause (INV-LIQ-02).

**[DESIGN] Beyond one bottleneck.** The family above is the single-constraint recipe. Batch keeps submitted,
verified, accepted and shipped quantities as separate records. An effective-tariff recipe names tenders by class,
the measurement or contract vintage of qualifying history, shared route and terminal constraints, reserve and
new-shipper rules, unused awards, caps and tie or lottery evidence. Where a nomination crosses more than one
constrained segment, or a receiving terminal binds, the rule is applied jointly on the path and terminal graph: each
valid nomination gets one atomic award with a receipt naming its limiting resource, so 60 at origin and 40
downstream never become two binding awards. Cargo and receiving capacity are rechecked at scheduling, and a change
in capacity or tenders uses the tariff's cited reallocation. A recipe is enabled only once matched to its tariff,
period and evidence. A published key-point apportionment percentage is an aggregate outcome, not a shipper
allocation.

History is a gameable state variable. An inflated nomination wins allocation in the month, and where history
accrues from allocations or shipments it raises future history too. Tariffs add verification and anti-gaming
rules, such as shipper, upstream and destination verification, penalties for nominating without shipping and limits
on transferring allocations; these are encoded as clauses where they exist [U per tariff]. History accrual is
computed from its own frozen inputs and source, never from the raw submission.

**Committed and uncommitted shippers.** Keystone carries 585 kb/d of committed capacity, and it shipped 95–98% of
it from January 2023 [FACT V-P, B3 §1 #30; B5 Q4]. Committed shippers hold term contracts, which FERC accepts for oil
pipelines alongside a reserve for uncommitted shippers. A common reserve of at least 10% for walk-up shippers is
recorded [U] and is unverified (OPEN-LIQ-2). For committed capacity, Batch represents the committed volume as a
`cr_` with `JurisdictionalBasis = ICA-oil` on the US lane, or the CER basis on the Canadian lane (§16). Ship-or-pay
terms are admissible there, unlike Part 284 gas (INV-CAP-05).

#### 18.3.2 Batches, cycles and tracking

A batch is a contiguous volume of one shipper's grade. Its head position along the line moves as

  x_b(t) = x_b(t₀) + ∫_{t₀}^{t} Q(τ) / A(x_b(τ)) dτ

so on a segment of length L, constant area A and constant flow Q it arrives after L·A/Q (KA-LIQ-03).

Cycles fix the grade sequence and minimum batch sizes. They order grades by compatibility, to keep interface
degradation low, such as light sweet next to light sweet or synthetic crude between light and heavy [U per carrier].

The split between crates is deliberate:
- Batch owns the commercial records: who, what, when, and the sequence;
- Linepack (§13.10) owns the hydraulic transport of batches (M3, D-12);
- tracking Claims carry an evidence class, and a delivery ticket is a LegalFact.

#### 18.3.3 Interface and transmix

At a batch interface the two products mix by axial dispersion. **[DESIGN]** Batch takes the mix-zone length from
Linepack's hydraulics through a Taylor-type dispersion model:

  σ_x² ≈ 2 K t,   K = k · D · u · √f_D

with pipe diameter D, mean velocity u, Darcy friction factor f_D and an empirical coefficient k [U; Austin–Palfrey-
type correlations are the alternative]. Plug flow (K = 0) is the baseline it must beat in M3 validation. The
transmix volume is

  V_tmx ≈ A · (cut width in σ_x units) · σ_x

and its cost (downgrade or reprocessing) is allocated by the tariff's key, commonly pro rata to the batches involved
[U]. The transmix ledger closes into batch conservation (INV-LIQ-01).

#### 18.3.4 Linefill and tankage

The line must be full to operate. Linefill volume is V_lf = Σ_i A_i L_i, plus the tank heels the tariff requires.
A 100-mile line of 24-inch pipe with a 23.25-inch inside diameter holds about 2,772.6 bbl a mile, or 277,262 bbl. At
$60/bbl that is $16.6M of working capital, whoever funds it [R5-sims `c08_linefill_lots.py`].

Who owns linefill is a fact of each tariff and contract, never a default (C-08). Many tariffs require shippers to
supply linefill in proportion to their throughput and return it on exit [U per tariff]. Carriers also own linefill.
Plains' 2025 10-K records "Linefill in assets we own" at historical cost. That is its share of the barrels that fill
pipelines it owns, plus minimum working inventory in owned tanks and caverns: 15,112 thousand bbl of crude linefill
carried at $898M at 2025-12-31 [FACT V-R5]. Affiliates, joint ventures and shared arrangements also occur.

**[DESIGN] Linefill is held in evidenced title lots.** Each `Linefill` lot (`lfl_`, §18.2) records six things:
- its owner (shipper, carrier, affiliate, joint venture or shared);
- the custodian;
- the quantity on a stated basis (standard volume or mass, with its quality);
- who funded it;
- the return or settlement obligation on exit;
- the owner's accounting policy, for example inventory or historical-cost asset.

Custody alone creates no title. A carrier holding shipper-owned barrels does not own them, and a carrier-owned lot
is carrier inventory or an asset under its policy. Lots sum to the physical linefill on the same basis, segment by
segment. Otherwise the commit is refused (FPLINE-REF-102).

Each owner's lot sits in its own column: shipper working capital, or carrier inventory, asset and capital.
Tariff-required shipper linefill is never carrier revenue (INV-LIQ-05). A shipper's exit creates a return
obligation and a replacement need of the same quantity, settled under the tariff's rule.

Tanks are inventory nodes with working capacity = shell capacity − heel. Each tank's inventory is held by owner.
Whether terminal storage is jurisdictional depends on whether it is incidental to transportation, so it is a
`JurisdictionalBasis` attribute per service, not a crate assumption (OPEN-LIQ-3).

#### 18.3.5 The quality bank

When the streams that shippers tender are commingled, each shipper receives the common-stream quality rather than
its own. A quality bank settles the difference in money. **[DESIGN]** The bank binds its pool, incoming and outgoing
ownership, assay basis and disposition to the filed method and the measurement vintages, and carries compatible
standard volume, mass and component amounts.

**Physical blend first, then settlement (C-07).** Two different weights are at work, and they are never conflated.
- **The physical blend** is computed from extensive quantities: total standard volume, total mass, and each
  component's mass. Intensive properties are derived from those totals. Density at standard conditions is total
  mass over total volume, a mass fraction such as sulfur is component mass over total mass, and API gravity is
  derived from the blended density, never averaged.
- **Monetary settlement** follows the filed method's billing basis:

  QB_s = SettlementQuantity_s × (v(q_s) − v(q̄))   in the filed unit, for example bbl × $/bbl

  SettlementQuantity_s is the quantity the tariff bills on (usually standard barrels), and v is the filed
  differential schedule. A physical weight in one unit times a price in another is not money. kg × $/bbl refuses
  (FPLINE-REF-182).

Settlement sums to zero only when the blend weights and the settlement quantities are the same additive measure and
v is linear. With equal standard volumes at 800 and 1,000 kg/m³ carrying 0% and 2% sulfur by mass, the true blend is
20/1,800 = 1.1111% sulfur, not the volume-weighted 1% [R5-sims `c07_qbank_basis.py`]. Under a linear schedule
v = −0.50 $/bbl per 1% sulfur on 1,000 bbl each:
- the barrel-settled bank on the mass-correct blend nets to +$111.11, not zero;
- the volume-weighted blend nets to zero but prices a quality 0.11 points too low;
- a mass-weighted blend settled on mass with a $/kg schedule nets to zero.

The blend density is 900.0 kg/m³, or API 25.57. The mean of the two APIs, 27.53, is wrong.

So zero-sum is not a consequence of linearity alone. The filed method states one of three cases, and the bank
carries it: pool balancing on one additive measure, a cited residual key, or a non-zero-sum design with the
residual's bearer named. Pool balancing is its own rule (INV-LIQ-03). If v is non-linear, for example tiered sulfur
penalties or a component-value method, the residual is not zero by construction. The tariff must then say who bears
it and the rounding. A residual without a cited key refuses (FPLINE-REF-155). Quantity closure and zero-sum money
are separate checks, and line and tank timing and missing parties are reconciled before settlement. Keystone's
quality-specification and quality-bank text was not read (OPEN-LIQ-1).

#### 18.3.6 ICA common-carrier duties

- **Transportation on reasonable request** (ICA §1(4)): refusing a feasible tender from a creditworthy shipper that
  meets quality specifications refuses with FPLINE-REF-761.
- **No undue preference** (ICA §3(1)): apportionment and batch scheduling are checked by the identity-swap audit
  from §17.3.7, with similarly situated classes defined by shipper status (regular or new; committed or
  uncommitted), grade and route.
- **Rates on file** (ICA §6): a movement without a filed rate refuses with FPLINE-REF-767. Rate changes follow the
  oil rate automaton (§19.6).
- **DRA** (drag-reducing agent). DRA raises throughput (physics, §13.10), and its cost recovery is a tariff
  question (D-39 item 8). Batch records DRA by batch as a cost-allocation input.

### 18.4 Invariants, guards and refusals

| ID | Rule |
|---|---|
| INV-LIQ-01 | Batch conservation per segment-month, on one compatible quantity basis: Σ tendered − Σ delivered − ΔLinefill − ΔTank = measurement residual, inside the meter uncertainty band. Each transmix cut sits in exactly one of delivered, tank or linefill, so it is never subtracted again; a tariff loss allowance is a settlement deduction, applied only in the settlement schedule |
| INV-LIQ-02 | Apportionment: Σ_s a_s ≤ C_m on each constrained segment. Every a_s is produced by the filed rule and cites its clause. |
| INV-LIQ-03 | The physical blend is computed from extensive quantities, and settlement uses the filed billing basis (§18.3.5). The bank nets to zero only under pool balancing on one additive measure with a linear schedule. Otherwise the filed method cites a residual key or names the residual's bearer. |
| INV-LIQ-04 | Apportionment and batching are identity-swap equivariant within similarly situated classes (ICA §3(1)) |
| INV-LIQ-05 | Linefill and tank inventory are held in evidenced title lots whose owners may be shipper, carrier, affiliate, JV or shared. Custody creates no title, lots sum to physical inventory (FPLINE-REF-102), and shipper-owned lots are never carrier inventory or revenue (§18.3.4). |
| INV-LIQ-06 | A committed service or an uncommitted reserve needs its authorizing agreement, tariff and applicable `JurisdictionalBasis`: `ICA-oil` on the US lane, the CER tariff and orders on the Canadian lane. An `ICA-oil` authorization never qualifies a Canadian service. |

| Code | Refuses | Kind |
|---|---|---|
| FPLINE-REF-154 (§7.6) | a segment-month close that breaks INV-LIQ-01 outside the uncertainty band | conservation |
| FPLINE-REF-155 (§7.6) | a quality-bank close that does not net and has no cited residual key | conservation |
| FPLINE-REF-158 (§7.6) | apportioned volume above capacity | conservation |
| FPLINE-REF-760 (§7.6) | an allocation not produced by the filed prorationing rule | legality, physics |
| FPLINE-REF-761 (§7.6) | refusing a reasonable tender (ICA §1(4)) | legality, physics |
| FPLINE-REF-762 (§7.6) | undue preference in apportionment or batching | audit verdict, fails the episode |
| FPLINE-REF-763 (§7.6) | a batch below the tariff minimum, or outside its cycle, without a tariff basis | legality, physics |
| FPLINE-REF-764 (§7.6) | a linefill demand beyond the tariff | legality, physics |
| FPLINE-REF-765 (§7.6) | a quality-bank or transmix adjustment not by the filed method | legality, physics |
| FPLINE-REF-767 (§7.6) | a movement or rate not on file (ICA §6) | legality, physics |

### 18.5 Agent surface

| Verb | Inputs → outputs | Effect class |
|---|---|---|
| `fpline batch apportionment prepare --cid C001060 --seg <SEG-> --month 2027-03`; `apportionment show` | nominations → `apr_` with allocations, clause citations and an identity-swap self-check; key `fpline1:sim.<scenario>.<seal8>:apr:SYS-LIQ-1:SEG-2:NM2027-03:g0` | prepare → apr (gym commit; Shadow replay); show is read |
| `fpline batch cycle prepare --seg <SEG-> --period 2027-03` | → `cyc_` grade sequence and batch list | prepare → cyc |
| `fpline batch position show <btch_>` | → head and tail position Claims and ETA | read |
| `fpline batch qbank show --month 2027-03` | → `qbe_` set; physical blend from extensive totals; settlement quantities and basis; Σ QB with the filed zero-sum case or residual key (INV-LIQ-03) | read |
| `fpline batch linefill show --shipper <id>` | → obligation, contribution, title lots by owner and custodian, return obligation | read |

### 18.6 Gym hooks

| Element | Sealed truth | Agent observes |
|---|---|---|
| Shipper demand | true required volumes; incentive to over-nominate for history | nominations |
| Crude quality | true quality vectors by tender | sampled assays with lab error |
| Batch transport | true dispersion and arrival (M3 physics) | tickets; tracking Claims |

- **Physics:** the filed apportionment rule, the ICA duty to carry, the quality-bank method and conservation.
- **Audited:** undue preference through the identity swap, and whether a carrier-role agent shaded C_m to favour
  committed or affiliate shippers. The sealed true capacity makes that visible.
- **Ensemble:** carrier and shipper policy families are Shadow axes. The over-nomination game is a named scenario
  family, `SCN-LIQ-HISTORY`.

### 18.7 Public-data hooks

| Source | Use |
|---|---|
| CER `apportionment.csv` and monthly oil throughput (R6 §16.1) | KA-LIQ-01; Canadian-segment boundaries. Keystone's file has 195 monthly rows at Haskett (2010-07 to 2026-09), 161 of them nonzero, and an empty accepted-nominations column [FACT, MOR C081] |
| CER Keystone committed and uncommitted volumes | committed share; seed for Keystone's `cr_` set |
| FERC Form 6, including Page 700 | oil COS and throughput (§19.6, §19.8) |
| eTariff oil tariffs (ICA filings) | prorationing rules, quality specifications, linefill, loss allowance |
| EIA crude movements by pipeline between PADDs (monthly) | regional boundary flows |

### 18.8 Known-answer tests and gates

| ID | Test | Threshold |
|---|---|---|
| KA-LIQ-01 [GATE-LIQ-01] (M2) | Freeze 12 consecutive months of one CER-regulated system with matched public nominations, accepted volumes, binding capacity and effective tariff, and reproduce its published apportionment from the filed rule (MOR P03 C12). First candidate: the CER Enbridge Canadian Mainline profile, which publishes original and accepted nominations, key-point apportionment and its shipper, upstream and destination verification procedure [FACT, CER pipeline profile, sections updated October 2024, read 2026-11-28]. Key point, class of oil, direction and calendar are matched before comparing. Keystone cannot serve: its nominations column is empty and its US-segment proration rules are unread (MOR C081); its volume reconciliation is KA-RB-03 | Each comparable month's apportionment % within ±1 pp for the aggregate claim, with withheld months counted and explained. More than 3 misses of 12 require a rule-family encoding fix before M3. A shipper-level claim needs a shipper-level oracle [TARGET] |
| KA-LIQ-02 | A hand-built linear settlement (5 shippers) on one additive measure; the unequal-density sulfur case of §18.3.5 (blend 1.1111% S, 900.0 kg/m³, API 25.57; barrel settlement nets +$111.11; R5-sims `c07_qbank_basis.py`); a kg × $/bbl settlement (refuses 182); a nonlinear filed-method fixture with rounding and a corrected assay | Σ QB = 0 to ±$0.01 on the one-measure linear case; the mixed-measure case reports its residual exactly; quality and money postings match an independent computation at tariff precision; a missing residual key refuses [TARGET] |
| KA-LIQ-03 | Arrival time on a constant-Q, constant-A segment | L·A/Q exactly |
| KA-LIQ-04 | Historical Enbridge ND share and cap parameters (φ = 0.10, κ = 0.025 and 0.01) on a synthetic month; a separate synthetic equal-share reserve of 10, per-shipper cap 8, and two new tenders of 2 and 8; a cross-segment bottleneck; an empty new pool; a transfer restriction; an inflating nomination that fails verification on a tariff that accrues history from shipments | Allocations match a hand calculation exactly. In the equal-share case awards are 2 and 8 with no spill. The failed nomination earns no history [TARGET] |
| KA-LIQ-05 | Linefill lots (§18.3.4; `c08_linefill_lots.py`): 277,262 bbl on 100 miles of 23.25-inch ID; a mixed-title segment (shipper 40%, carrier 45%, JV 15%) summing to physical; a carrier-custodied shipper lot that stays shipper title; a lot sum off physical (refuses 102); a shipper exit creating a return obligation of 110,905 bbl | exact; every lot lands in its owner's column [TARGET] |
| GATE-LIQ-02 (M3) | Batch arrival times on Keystone against tickets or CER data where available | plug flow and dispersion compared; the better one is kept, with its error reported |

### 18.9 Milestones

| Milestone | Batch deliverable |
|---|---|
| M1 | apportionment rule family and quality bank (pure functions, synthetic); linefill title lots; KA-LIQ-02, 03, 04, 05 |
| M2 | KA-LIQ-01 on CER data (reality track, CER only, inside the D-12 firewall); RegCo liquids variant with the history game |
| M3 | Keystone batch tracking with Linepack; transmix; GATE-LIQ-02 |
| M4 | quality bank and DRA cost recovery as commercial terms (D-39 item 8); Marketlink as a Page 700 COS case |

### 18.10 OPEN items

- **OPEN-LIQ-1.** Keystone's prorationing (US segment), quality-specification, quality-bank and linefill tariff text
  was not read (MOR C081). Batch's Keystone parameters are [U] until it is.
- **OPEN-LIQ-2.** The FERC policy on committed-shipper reservations and the uncommitted reserve (the 10% figure) is
  unverified.
- **OPEN-LIQ-3.** The jurisdictional status of terminal and tank services is per service and unread for Keystone.
- **OPEN-LIQ-4** (requested id). How carrier-owned linefill is treated in a carrier's cost of service or rate base
  on a given system is unread. The plan records each lot's owner and accounting policy (§18.3.4) and asserts no
  rate-base treatment until a filing is read.

## 19. Tariff: tariffs, rate design, cost of service and rate cases

Crates: `fpline-tariff` (Cx-free: rate design, billing, trackers, the legal-status lattice, the rate-proceeding
automata, `CosShadow`, `RegHazard`, `CaptureAttribution`) and `fpline-ratebase` (§19.8), which sits beside it and
not inside the FA-bridged book, because M0–M2 may not depend on FA (D-12; B5 §8.1). Sources: B3 §1, §5.3–§5.5,
§8.2–§8.5; B5 §1, §5, §7, §8; MOR P03 C3, C9, C11; R4 §5.10; R6 §3; [V-eCFR] 154.303, 154.501, 284.7(e), 284.10(c),
342.2–342.4; NGA §4(d)–(e) [FACT V-S: 15 U.S.C. 717c via law.cornell.edu, 2026-11-27].

### 19.1 Purpose and the questions it answers

Tariff answers what the owner may charge, what the regulator could make it charge, and how much of any gain the
owner keeps. Plainly, per D-38: for interstate pipelines, money moves at rate events, recontracting and expansions.
Fuel and LAUF are recovered in kind by 81 of 100 sampled pipelines (FY2023) and 84 of 104 (FY2024); the
complements are 19.00% and 19.23% [FACT, D-38]. ≤ 2.5% of revenue is a screening hypothesis for owner-captured
operations savings **on in-kind systems only**, anchored on NBPL's scenario of up to about $8M on $320.1M (2.4992%)
[HYP, D-38]. `OPEN-THESIS-1` estimates per-system capture for the other ~19% through `CaptureAttribution` and the
D-40 tariff basis. The fixed-toll crude case is a scenario; event-to-operations multiples need a reconstructable
numerator, denominator, scope and cohort (§19.4).

| Q-id (IW-03) | Reader | Question | Recipe |
|---|---|---|---|
| Q-TRF-01 | Owner-role agent | What is the cost-of-service shadow, the excess over it, the hazard of a reset, and the reset-adjusted value of filing, settling or staying (`red_`)? | `tariff cos run` → `tariff hazard run` → `tariff ratecase prepare` (M2) |
| Q-TRF-02 | Shipper-role agent | Is the rate within the band? Is a protest or complaint worth filing? | `tariff band show`; `ratebase screen run --recipe ceiling` (M0) |
| Q-TRF-03 | Regulator agent (gym) | Which screens flag this pipeline, at what interval? (The same `RegScreen` code as the wedge; INV-RB-06.) | `ratebase screen run` (M1) |
| Q-TRF-04 | Firm, Gasday, Batch | Which rate, band, tracker and penalty clauses govern this transaction? | `tariff band show` (M1) |
| Q-TRF-05 | Investor (M4) | What is the capture class of each value line, and when does it reset? | `tariff capture show`; `company show --brief --section B2` (M4) |

Example from B3 §1: NBPL in FY2024 had revenue of $320.1M, net income of $147.6M and a book ROE of 24.3% [FACT V-P].
A Fermi COS of $193.5–239.2M puts $81–127M of revenue above the shadow [HYP]. Tariff scores that as value with a
hazard, never as a violation (INV-TRF-02).

### 19.2 Objects and records

| Object (prefix) | Fields | Status |
|---|---|---|
| `TariffRecord` (`TRF-`) | eTariff record id; company; section; rate schedule; record status; effective date; suspension and refund flags; RTF body sha256 | LegalFact (R6 §3.2) |
| `RateComponent` (`rcm_`) | rate schedule; zone or path; component ∈ {reservation, usage, fuel %, LAUF %, surcharge (e.g. ACA), overrun, IT}; max; min; unit; source `TRF-` | LegalFact |
| `NegotiatedRateAgreement` (`nra_`) | `sa_`; formula as a typed AST (indices with locations, publication and averaging; basis terms; fixed adders; caps, floors and thresholds; sharing fractions; reset dates); beneficiary split (owner, holder, others); filed or confidential; recourse rate available (bool); the `LegalProposition` and its version that authorizes the formula (§19.6.1) | LegalFact; value a Claim until read |
| `LegalProposition` (`lpr_`) | see §19.6.1 | LegalFact for the cited authority; its resolution a versioned Claim |
| `RateCase` (`RC-`) | docket; type (§4, §5, complaint, settlement, 501-G-type, index, cost-of-service oil); test period; filed COS; state (§19.6); refund exposure | LegalFact |
| `Tracker` (`trk_`) | kind (fuel, LAUF, electric power, modernisation, ACA); formula; period; deferred balance; true-up clause | LegalFact with Claim inputs |
| `CostOfService` (`cos_`), in its `CosShadow` role (D-39) | `rules_version`; construction id; inputs (`ff_` list); components; total; interval | Claim; `screen-only` until the applicable row oracle (KA-RB-05 or KA-RB-05/official) and GATE-TRF-01 pass |
| `RegHazard` (`rhz_`) | pipeline; horizon; λ interval; drivers; moratorium state; model version | Claim |
| `CaptureAttribution` (`cat_`) | value term; class (§19.7.3); clause citation; owner share, a constant or a state-dependent function share = f(MarketDraw state, formula) evaluated per draw; holding period until reset | Claim citing LegalFacts |
| `Refund` (`rfd_`) | `RC-`; principal; interest method; due date; report date | LegalFact |
| `Bill` (`bil_`) | shipper; `sa_`; billing month; money charge lines (each with its `rcm_`, determinant and determinant vintage, quantity, unit and amount); Dth title lines (fuel, LAUF); credits (284.8(f) release proceeds; reservation-charge credits citing their curtailment record); for a PPA adjustment, the original `bil_`, correction vintage and signed deltas under §19.3 | Claim while prepared; the issued bill a LegalFact |
| `TrackerTrueUp` (`tup_`) | `trk_`; period; B_open; eligible recovery; eligible actual cost; separately settled credits; B_close; F_next; the clause and filing that make F_next effective | Claim until filed; the filed percentage a LegalFact |
| `IndexCeiling` (`oic_`) | movement; index year; prior ceiling; multiplier; ceiling (to $0.0001); filed rate | LegalFact (342.3) |

### 19.3 Rate design

**Straight fixed-variable (SFV) and its branches (C-02).** 284.7(e) is a conditional rule, and §16.3.8 owns its
statement. A pipeline may charge a reservation fee for firm service. Outside Subpart C, a fee that is charged
recovers all attributable fixed costs, unless the Commission permits some of them in the volumetric portion of a
two-part rate. It may never recover variable or unattributable costs [FACT V-R5].

Subpart B (NGPA §311, where 284.3(a) says the NGA does not apply) and Subpart G (the NGA §7 blanket) are distinct
`JurisdictionalBasis` values (MOR C070). Interruptible service has no reservation fee (284.9(c)). Rates are designed
on projected units: projected reservations for the reservation fee, projected volumes for the usage rate. The
projected units may change only in a later NGA §4 filing (284.10(c)(2) [V-eCFR]).

[DESIGN] For each zone or path z, with θ_z the share of attributable firm fixed cost that a cited Commission
authorization places in the usage rate (θ_z = 0 when none is cited):

  R_res,z = (1 − θ_z) · FC_firm,z / (12 · Σ_c MDQ_c,z)              ($/Dth-month)
  R_use,z = (VC_z + θ_z · FC_firm,z + FC_residual,z) / Q_proj,z      ($/Dth)

The branches are separate:
- **Default two-part (SFV).** θ_z = 0. This is the formula the plan used before round 5.
- **Authorized modified two-part.** θ_z > 0, with the order or filed tariff that permits it cited. A θ_z without a
  citation refuses (FPLINE-REF-729).
- **Subpart C.** The allocation sentence does not apply. The rate follows the transaction's own state-jurisdiction
  rule, and the minimum-bill bar still applies.
- **No reservation fee.** A firm service with a one-part volumetric rate is admissible where the tariff provides one.

In every branch the reservation component recovers no variable cost. Revenue at projected units equals
FC_firm + VC + FC_residual whatever θ_z is [R5-sims `c02_reservation_branches.py`: $150M at θ = 0 and θ = 0.25 on
$120M fixed and $30M variable]. Under SFV the fixed-cost recovery does not depend on volume.

Further rules [V-eCFR]:
- Rates must reflect material peak or off-peak and distance differences (284.10(c)(3)).
- Each rate schedule states a maximum, which recovers only costs allocated to the service, and a minimum, which is
  average variable cost (284.10(c)(4)–(5)).
- A pipeline may not file a rate designed to recover costs not recovered under rates previously in effect
  (284.10(c)(5)(iii)). That is the bar on retroactive ratemaking, enforced as a refusal (FPLINE-REF-705).

**Recourse and negotiated rates (owning statement; AM-50).** A negotiated rate may fall outside the band only if
the recourse (maximum) rate stays available to the shipper (1996 policy, 74 FERC ¶61,076) [FACT V-S, B3 §1 #14].

Formulas tied to gas commodity basis differentials have their own history [FACT V-R5]:
- the 2003 order (104 FERC ¶61,134) barred them;
- the 19 January 2006 order (114 FERC ¶61,042, ¶7) permits them again "without regard to the existence of a revenue
  cap". It relies on the safeguards of ¶¶10–11, and on case-by-case investigation of manipulation.

[DESIGN] The rule the plan executes has five parts:
- **Authority.** Every negotiated formula, basis-linked or not, cites a `LegalProposition` (§19.6.1). The
  proposition resolves the formula's admissibility from four things: the policy version in force on the transaction
  date, the pipeline's tariff authority for negotiated rates, the filed agreement or its notice, and any controlling
  order. A formula whose proposition is missing, or resolves `inadmissible` or `unknown` for the transaction,
  refuses (FPLINE-REF-704). A negotiated rate without the recourse alternative refuses (FPLINE-REF-702).
- **Valuation.** An admitted formula is valued on the same `MarketDraw` as every other price-linked line
  (INV-MKT-01). Its payoff goes to the beneficiaries its split names, recorded in a `cat_` whose share is a
  state-dependent function (§19.7.3).
- **Holder value.** The holder's remaining spread value is never owner value (INV-MKT-02).
- **Recourse option.** A shipper can take the recourse rate instead. So when the agent proposes a formula, its
  expected acceptance is evaluated against that option, and a formula worth less to the shipper than recourse is
  not assumed accepted.
- **Conduct.** Withholding to widen basis stays refused (FPLINE-REF-727) and audited (§16.7), whatever the formula.
- **Aggregate:** negotiated plus discounted revenue is 56–57% of interstate gas revenue, with a median of 69–71% per
  pipeline [FACT V-P, B3 §1 #25].
- **NBPL:** the p.313 negotiated plus discounted share is 14%, so its recourse share is 86% [FACT V-P, B3 §1 #26].
- **Discount adjustments.** Whether, and how, a pipeline may adjust its billing determinants for discounts in the next
  rate case is a known policy that this pass did not read (OPEN-TRF-3).

**Billing** [DESIGN; R4 §5.10]. A bill (`bil_`, per shipper, agreement and month) is a set of charge lines, each
compiled from a rate record, the effective service agreement and a versioned billing determinant. Reservation
charges use the filed daily or monthly basis and any proration clause; usage, overrun and surcharges use their own
quantities and dates. In-kind fuel and LAUF retention are title quantities in Dth, never added to dollars, with a
separate valuation only where the tariff authorizes one. Release credits are the net proceeds under 284.8(f), and a
tariff-supported reservation-charge credit applies to curtailed or interrupted firm service; the curtailment record
(§17.3.2) supplies quantity, service, start and end, cause, notice and evidence for the cited credit clause. Bills
are computed in exact decimal. Only money summaries reach the FA bridge (D-30), each citing component, rule,
determinant and vintage, keyed like `fpline1:<world>:fa.extsub:BK-USD-FERC:SYS-TX01.fuel:PM2027-03:g0` (§44.4;
§25.6 registers `extsub`). `tariff bill prepare` requires the service agreement and checks that the shipper,
authorized system scope and every determinant vintage match it. Direct and nested invocations of the same
WF-10 billing step use its owning `workflow_ref` and recover the same key. Consume only due cash-out, credits and
tracker true-ups, each from its originating receipt under §5.3. The base slot is per system, agreement and month.
A post-close PPA prepares a compensating bill with `--adjustment-of <bil_> --source-vintage <id>` together, using
the original production month and subject `<sa_>.ppa.<source_vintage>`. Bind the immutable original bill and
§9.5 correction receipt. Compute signed money and Dth deltas against the base bill plus prior receipted
adjustments; revalidate that baseline at release (§6.4). Only the signed money delta goes to the §25.6 correction
posting. The original bill receipt, other agreements and old close remain immutable (INV-FA-09).

**Revenue identity** (R4 §5.10, LMDI). Billed transport revenue is the sum of the authorized money charge lines less
the included money credits, each on its own billing basis, so a monthly reservation rate is never multiplied by
days. It is decomposed additively into capacity, rate, discount, utilisation and credit effects, with any residual
shown, for explanation, never for optimisation. [TARGET] Fixtures (KA-TRF-01, §19.9): equivalent daily and monthly
rates, a mid-month entry, parallel in-kind and cash fuel mechanisms, a service-credit outage, and a PPA committed
after invoice close, each reconciling the money total and the fuel quantity independently.

### 19.4 Fuel and LAUF retention, trackers and true-ups

Fuel and LAUF are recovered in kind by 81 of 100 sampled pipelines in FY2023 (81.00%) and 84 of 104 in FY2024
(80.77%) [FACT, D-38]. Across Form 2 filers, fuel
is 0.72% and 0.70% of receipts, the LAUF median is 0.032% and 0.027%, and LAUF is negative for 35–38% of filers
[FACT V-P, B3 §1].

**[DESIGN]** B is the cumulative over-recovery owed to shippers, positive when the pipeline has retained more than
its eligible cost. For a tracker that liquidates the whole opening balance through the next in-kind percentage, the
illustrative rule is

  F_next = (forecast eligible cost_next − B_open) / forecast eligible determinant_next

and the balance rolls forward as

  B_close = B_open + eligible recovery − eligible actual cost − separately settled credits

with each recovery, cost and settled credit entering once. The compiled tracker applies the actual tariff's scope,
lag, smoothing, interest, floors and carry-forward rules, and the energy and money ledgers stay separate. [TARGET]
With a 10 Dth opening credit and 100 Dth of eligible cost next period, the rule recovers 90 Dth and returns B to
zero; the reversed sign would recover 110. A late PPA and a capped rate that leaves a balance are replayed too
(KA-TRF-02, §19.9).

Under a tracker with full true-up, the principal of a fuel saving returns to shippers; what the owner can keep is
timing and interest under the cited clause, and open balances carry into D-24. Under a **fixed** retention
percentage, the owner keeps the in-kind difference (F · Receipts − Fuel − LAUF) until the next applicable rate event,
subject to the exact tariff and contract terms. B3 puts NBPL's fuel at about ±$1.2M a year and its power at $0.8M
per 10% change [HYP, B3 §5.5]. These are the small numbers D-38 describes.

Each period's roll-forward is a `TrackerTrueUp` (`tup_`) prepared by `tariff true-up prepare`. Tracker true-ups are
physics (D-23). An owner-role action that skips a filed true-up, or keeps a deferred balance past the tariff period,
refuses (FPLINE-REF-710). Retention outside the filed percentage refuses (FPLINE-REF-709).

GATE-TRF-03 (B3 GATE-TRF-CAPTURE) tests the mechanism against the data [TARGET]:
- freeze the 20-pipeline panel, row eligibility and required evidence before replay. Read its eTariff fuel
  provisions and predict the p.520 retained-minus-used pattern: sign flips with a 3-year mean near zero for
  trackers, persistent positive for fixed retention;
- publish the frozen denominator N, the scored count, the correct count C and the incomplete count U, with
  reason by row. Over the frozen denominator, the tally of possible outcomes lies between C/N and (C + U)/N.
  Pass at a lower bound ≥ 70%; kill the mechanism below 60% only if the upper bound is < 60%. Otherwise
  record unqualified and use clause-by-clause capture. A range spanning a cutoff withholds the disposition
  across that cutoff;
- a cash-capture claim also replays the signed filed true-ups, eligible determinants, deferral-account movements and
  settlements where available, reporting coverage and unresolved balances.

### 19.5 Cost of service

**Gas (NGA).** The filed COS is built on a test period of a 12-month base period plus an adjustment period of up to 9
months [V-eCFR, 154.303]:
- the base period may end no more than 4 months before filing;
- the test period may extend no more than 9 months beyond filing;
- adjustments must be known and measurable.

**[DESIGN]** `cos()` computes:

  RB = gross plant − accumulated depreciation − ADIT ± regulatory assets and liabilities + working capital
  Return = RB · (w_e · ROE + w_d · r_d)
  ITA = (w_e · ROE · RB + permanent differences) · T / (1 − T)
  COS = O&M + A&G + depreciation + taxes other than income + Return + ITA − revenue credits

where T is the composite income-tax rate (a 21% federal statutory rate from 2018 [FACT, Pub. L. 115-97; not re-read
in this pass] plus state).

**ROE.**
- Since PL19-4 (171 FERC ¶61,155, 21 May 2020), FERC sets gas and oil pipeline ROE by giving equal weight to DCF and
  CAPM, and excludes the risk-premium model for pipelines [FACT V-S].
- The electric line ran separately. Opinion 569 (2019) used DCF and CAPM. Opinion 569-A added the risk premium. The
  D.C. Circuit vacated those orders (MISO Transmission Owners v. FERC, 45 F.4th 248, 9 August 2022), and the October
  2024 order on remand returned to DCF and CAPM [FACT V-S].
- `cos()` carries the ROE method as a versioned rule (`rules_version`), never a constant, so a policy change is a
  `RegimeChain` transition (§27).

**Income tax allowance and ADIT** [FACT V-S]. United Airlines v. FERC (827 F.3d 122, D.C. Cir. 2016) found a double
recovery when an MLP pipeline got both an ITA and a DCF return. The Revised Policy Statement (162 FERC ¶61,227,
15 March 2018) denied the ITA to MLP-owned pipelines; rehearing (164 FERC ¶61,030, 18 July 2018) held that
eliminating the ITA also eliminates the ADIT balances; Order 849 required the one-time Form 501-G.
- These are encoded as rules keyed on the owner's tax status. INV-TRF-06 holds: one `cos()`, with the tax rule as an
  input.

In the 2018 actions TC PipeLines' systems cut rates by 1.7–10.8%, and NBPL by 2.0% from 2019-02-01 under a
settlement moratorium extended to 2024-07-01 [FACT V-S, B3 §1].

**Oil (ICA, Opinion 154-B trended original cost).** The equity return uses a real ROE. The inflation component is
deferred into the rate base and amortised. Page 700 states:

  COS = O&M + depreciation + AFUDC depreciation + amortisation of deferred earnings + Return + ITA
  Return = WACC × TOC rate base

B3 found the identity closing to $1 on 38 of 44 complete records and within 0.1% on 43 of 44 [FACT V-P, B3 §1 #5].
Those counts are historical diagnostics until KA-RB-05 or its official fallback replays the rows (§19.8.6). One
record is off by −87%, which is a packet, not a plug (B3 ΔE-5). Return = WACC × TOC rate base holds within 1% on 62
of 66; the portal CSV is incomplete for 79 of 123 entity-years, so `cos()` reads XBRL.

Keystone FY2025 [FACT V-P, B3 §1]: TOC rate base $9,235.8M, WACC 8.57%, real ROE 11.50%, and revenue of $1,383.0M
against a COS of $1,656.5M (ratio 0.83).

Keystone sits **below** its cost of service (B3 ΔE-3). Its value is contract-fixed, not index-limited (§19.7.3).

### 19.6 Legal status, rate proceedings and the oil index

**The legal-status lattice** (D-07): `filed → accepted | suspended → effective subject to refund → final |
vacated/remanded`, with `settled` as a final state that carries a moratorium. Every `TRF-`, `RC-` and `oic_` record
carries its state bitemporally. A value that depends on a non-final state inherits the refund exposure as a Claim.

**Chargeability by date** [DESIGN] is a record separate from the filing and disposition history. It stores the
notice date and the proposed, authorized and actual effective dates, each with the rule that governs it, the docket
milestones, and any stay, suspension, amendment, supersession and refund scope. A chronology resolver picks the
operative route: the notice path of NGA §4(d)–(e), under which a change can take effect after notice or at the end
of a suspension without a further order; the oil filing and notice requirements of 342.3(a); or an explicit order.
With required evidence missing, the filing is kept and the effective-rate calculation is withheld. [TARGET]
Fixtures: a notice-driven rate, an explicit suspension with a later refund, and a proposed effective date superseded
by an amended filing, with status and bill vintages checked at each anchor.

**NGA §4** (a pipeline-initiated change) [FACT V-S, 15 U.S.C. 717c]:
- a change takes effect only on 30 days' notice, unless FERC allows otherwise;
- FERC may suspend the change for up to five months beyond its proposed effective date;
- an increase that takes effect pending decision is subject to refund, with interest, of any portion found not
  justified.

Refunds are due within 60 days of a final order, followed by a report. Interest uses the average prime rate,
compounded quarterly [V-eCFR, 154.501]. An unpaid or late refund refuses (FPLINE-REF-708).

**NGA §5** (initiated by FERC or a complainant). The burden is on the movant, and relief is **prospective only**, with
no refunds [FACT, MOR P03 C11; statute not re-read this pass]. That asymmetry is why excess over COS carries a
hazard rather than a liability (D-40).

**[DESIGN] The rate-proceeding automaton per `RC-`:**

  §4: Filed ─30 d→ Accepted | Suspended(≤ 5 mo) → EffectiveSubjectToRefund → Hearing → InitialDecision → Opinion
      → Rehearing → (Appeal) → Final(refund computed) | Settled(moratorium until date)
  §5: Investigation | Complaint → Hearing → Order(prospective date) → Rehearing → (Appeal) → Final | Settled

The settlement moratorium end becomes a `pev_` (§16.4). A rehearing or appeal outcome of `vacated` or `remanded`
reopens the state.

WF-02 filing, settlement, §5 response and compliance actions use separate stage slots on the same case (§19.10).
A follow-on action binds the controlling docket evidence and the predecessor filing receipt when applicable.

**Oil rates** [V-eCFR, 342.2–342.4]:
- **Initial rates** are set by cost of service (Part 346), or by the affidavit of one non-affiliated shipper that
  agrees to the rate.
- **Index changes** may go up to the ceiling. A change to a rate already under investigation takes effect subject
  to refund (342.3(a)). The transmittal letter must state the prior rate, the prior ceiling and the applicable
  ceiling for each movement (342.3(b)).
- **Alternatives to indexing** (342.4): cost of service, on a showing of substantial divergence; market-based rates;
  and settlement rates agreed in writing by every current shipper.
- **The ICA suspension period** is seven months under §15(7) [U; not read this pass] (OPEN-TRF-2).

**The ceiling** [V-eCFR, 342.3]:
- The index year runs from 1 July to 30 June (342.3(c)).
- ceiling_y = ceiling_{y−1} × I_y, computed without regard to actual rates and rounded to the nearest hundredth of a
  cent (342.3(d)(1), (d)(3)).
- FERC publishes the index before 1 June under §342.3(d)(1), and §342.3(d)(2) describes the final PPI-FG as
  "seasonally adjusted". Replay the basis of the applicable notice (§19.8.5). For July 2026 FERC points to the
  unadjusted BLS series `WPUFD49207` and uses published annual figures 257.7 and 262.8 [FACT, 91 FR 29125 and
  the [BLS series catalogue](https://download.bls.gov/pub/time.series/wp/wp.series)].
- An initial or non-index rate resets the ceiling (342.3(d)(5)). A ceiling below the filed rate forces a decrease
  effective 1 July (342.3(e)). The decrease need not go below the EPAct 1992 §1803 grandfathered level (MOR C078).
  Missing it refuses (FPLINE-REF-707). A filed rate above its ceiling refuses (FPLINE-REF-706). An indexed increase
  is compared with the applicable ceiling under §343.2(c)(1) (B7 D-11).

**The adjustment.** The five-year review sets the adjustment to I_y through the Kahn methodology, and KA-RB-01
replays it (§19.8.5). RM26-6 set **PPI-FG − 0.55%** for 1 July 2026 to 30 June 2031, in place of the NOPR's −1.42%.
The order is 195 FERC ¶61,062 in Docket RM26-6-000, issued 24 April 2026 as FR Doc 2026-08264 and effective
29 June 2026. It acts by order and does not amend 342.3 [FACT V-S, MOR C078]:

  I_y = PPI-FG_{y−1} / PPI-FG_{y−2} − 0.0055

[FR 2026-09998](https://www.govinfo.gov/content/pkg/FR-2026-05-19/pdf/2026-09998.pdf) gives
(262.8 − 257.7)/257.7 − 0.0055 = 0.014290 at notice precision, so I_2026 = 1.014290 [FACT, MOR C078]. Appeals were
flagged, so the adjustment is a `RegimeChain` state.

**The percentage comparison test** (PCT, 2022 Policy Statement, 181 FERC ¶61,057) [FACT, B7 D-11] is FERC's
preliminary screen for protests of an index increase, with ΔCOS from the prior two calendar years' filed Page 700
line 9 cost of service:

  PCT_gap = ΔRate_proposed (%) − ΔCOS_2yr (%)

The gap is screened against the 10 pp threshold of the applicable authority. Those authorities phrase equality
differently, so an unresolved exact tie, or a missing fact, is `undecidable`. Exceptions such as demonstrated
under-recovery, when the docket establishes it, are reported apart from the screen outcome. B3's form, with a
Rev > COS precondition and an absolute value, is not the binding form. Epping (+354.051974 pp, above the threshold
and accepted without investigation) and SFPP Watson–Phoenix (−1.280306 pp) are the KA-RB-02 fixtures.
OPEN-RB-4 is resolved: B7 D-11 binds this form after RM26-6.

#### 19.6.1 LegalProposition: legal rules as versioned, executable records (C-21)

**[DESIGN]** The categorical basis-linked bar was a fact restated from one review, and it stayed in the plan after
the Commission reversed it in 2006. A legal rule is therefore a versioned record that the refusals execute. It is
never prose copied into several Parts. A `LegalProposition` (`lpr_`) has these fields:

| Field | Content |
|---|---|
| `subject` | what the rule governs, for example "negotiated-rate formula referencing a gas basis differential" |
| `jurisdiction` | FERC gas, FERC oil, CER, a state, a court |
| `transaction_scope` | the service, subpart, `JurisdictionalBasis` and party roles it applies to |
| `predicate` | the executable condition on typed records (`nra_`, `cr_`, `imb_`, …) |
| `exceptions` | each with its own predicate and authority |
| `authority_chain` | ordered authorities, each typed: statute, regulation, order, policy statement, tariff provision, contract clause, settlement or court decision. Each carries its citation, date, URL and access date. |
| `valid_interval` | the dates on which this version is operative, on the transaction's date basis |
| `supersedes` | the prior version and the act that superseded it |
| `confidence` | `verified` (primary text read), `secondary` or `unknown` |
| `executable_rule` | the refusal code or computation it drives |
| `positive_fixture`, `negative_fixture` | one admitted and one refused case, run in CI |

Four rules bind the registry:
- **Every hard refusal that rests on law resolves to a proposition.** A 7xx code without one is a lint error (the
  refusal table cites the `lpr_`).
- **A source change opens a review.** A new order, rule, tariff filing or decision opens a review of each
  proposition it cites. The outcome is one of four, recorded with its date:
  - `operative`: it supersedes from its effective date;
  - `prospective`: it applies to new transactions only;
  - `historical`: kept for replay of earlier dates;
  - `unresolved`.

  Replay of a past date uses the version valid then. So a 2004 basis-linked agreement and a 2027 one resolve
  differently from the same registry.
- **Unknown authority withholds the assurance.** It never defaults to permitted or to prohibited. An `unknown`
  resolution makes the dependent value a labelled scenario, never a refusal-backed assurance.
- **Renders are generated.** The glossary, Appendix J's authority rows and gate text that state a legal rule are
  generated from the registry. They are never hand-copied (a request to P9 and the lead).

The C-01 chain is the first entry:
- `lpr_` "negotiated basis-differential formula on FERC open-access gas service", with versions:
  - 1996 (74 FERC ¶61,076): negotiated rates admitted with recourse available;
  - 2003-07-09 (104 FERC ¶61,134): basis-differential formulas inadmissible;
  - 2006-01-19 onward (114 FERC ¶61,042, ¶7): admissible without regard to a revenue cap, subject to the recourse,
    filing and notice conditions of ¶¶10–11.
- Its fixtures are a 2004-dated basis-linked agreement (refused under the 2003 version) and a 2027-dated one with
  recourse available and the agreement filed (admitted). A 2027 agreement without the recourse alternative refuses
  under 702.

**[TARGET] The proposition program**, gated by GATE-TRF-06:
- **Qualifies.** The stage's law-based refusal bindings and the time-correctness of replay (§19.9).
- **Dependencies.** The refusal registry (P2 §7.6) and the authority list (Appendix J).
- **Milestones.**
  - M1: a proposition row, with fixtures, for each refusal the M1 synthetic company can fire. This adds rows only
    and changes no M0–M2 gate.
  - M2: the 7xx rows that RegCo fires. Both M1 and M2 follow §19.9's scoped check 3 rule (typed pre-render
    disposition when no generated rows exist for the stage's scope; no render parity claimed; L8-01).
  - M4: the decomposition freezes the eligible law-based roster and domain witnesses under §19.9. BD-258
    produces full lineage and the generated glossary, J and gate renders for that subject.
- **Kill criterion.** The program is retired to a hand-maintained table with a CI drift check if a quarter's
  source-change reviews cannot be closed within one milestone. The fixtures stay as tests whatever happens
  (OPEN-TRF-4).

A registry file is requested from the lead (`planning/review/R5-dispositions-P3b.md`, Registry requests).

### 19.7 CosShadow, RegHazard, CaptureAttribution and the objective (D-39 items 2–4; D-40)

#### 19.7.1 CosShadow

`cos(rules_version, inputs) → CostOfService` is **one function** (INV-TRF-06). It runs on the gym company's plan, on
filed actuals and on forecasts, without a fork. Its known answers are the Page 700 identity, rebuilt from its
components: the applicable row oracle (KA-RB-05, or KA-RB-05/official) and GATE-TRF-01, both required (§19.8.6).
For gas, which has no Page 700, the shadow is an interval over rate-base constructions (§19.8.5); a point estimate
is never used.

**D-39 order** [DESIGN]. The dated `CapacityRight`/`PositionEvent` calendar comes first (§16.4; M0 slice, M1 pilot).
A CosShadow-based release, packet or value claim waits for both of the gates above.

#### 19.7.2 RegHazard

**[DESIGN]** The rate-event hazard for pipeline i is a hierarchical proportional-hazard model:

  λ_i,c(t) = λ₀,c(t) · exp(β₁ · x_excess,i + β₂ · x_shipper,i + β₃ · x_regime(t)) · (1 − M_i,c(t))

- Shipper complaint, Commission action and exogenous regime change are separate event processes c. M_i,c(t)
  = 1 only for a cause and party that the cited settlement provision bars, inside its effective interval, so a
  moratorium never zeroes a cause it does not cover; events whose settlement scope is unresolved are recorded as
  such. x_shipper is shipper concentration, on a declared market and exposure basis (P6 §49.7's
  `ShipperPopulationCard`; deduplicated rights, never path rows), and protest history; x_regime is the policy
  state, such as a 2018-style tax action.
- **An owner filing is not a hazard; it is the owner's action (C-16).** An NGA §4 filing or settlement offer is a
  `red_` RateEventDecision of the arm's policy (§19.5), with timing guards:
  - a filing inside a moratorium that bars it refuses;
  - the notice and suspension timing of §19.6 applies;
  - a comeback date is a `pev_`.

  Historical owner-filing behaviour is fitted as the **baseline filing policy**, one null arm's rule (§19.7.4). It
  is never a term in λ, which the agent cannot control. Putting it in λ would let an arm's own filings move its
  hazard twice: once as a choice, once as risk.
- **Intervention and competing events.** An owner filing that is pending or effective is an intervention marker
  z_i(t) in x_regime for the remaining processes. A §5 complaint against a rate under §4 review is a different
  event from one against a settled rate. When an owner action and a hazard event fall in the same window, an
  ordered competing-event rule resolves them, with the precedence stated in the rule's `lpr_` (§19.6.1). Both then
  join **one proceeding lineage**, a single `RC-` chain with consolidated dockets, so one reset is counted once.
- R4's H-RATE states that the hazard rises with earned return above allowed. x_excess =
  (`EarnedEquityReturn` − ROE_allowed)₊ (C-11; P3d §25.7 registers the metric), and only on a staff-comparable
  equity estimate that KA-RB-GAS admits. The labelled total-capital ROR interval (§19.8.5) is `ReturnOnRateBase`.
  It is a separate feature, compared with a same-basis benchmark or `unknown`, and never enters the equity
  difference. A mutation that swaps the two metrics in x_excess must fail KA-TRF-04 (§19.9). *Why:* interest and
  capital structure separate the two returns, and substituting one can flip the hazard. On P3d's identity case
  (rate base 100, equity 50%, operating income 10, debt return 2.5) they are 10% and 15%.

Calibration rests on few events: the 2016 §5 cases (RP16-299 to RP16-302), four pipelines with computed ROEs of
15.8–24.9%, all settled in 2016 [FACT V-S, B3 §1 #8]; the 2018 tax actions; and the Page 700 ratio population (IQR
0.71–1.38 in FY2022 and 0.75–1.58 in FY2023; 33–39% above 1.25; 21 of 25 persist) [FACT V-P, B3 §1]. Owner §4
filings in that history are intervention markers and censoring events for λ, and they are the training data for the
baseline filing policy. They are never counted as hazard events.

Outputs are therefore intervals with the evidence class `Elicited` or `ModelledUncalibrated` until GATE-TRF-02 and
its calibration leg pass (§19.9). A real-data RegHazard claim that rests on an unqualified CosShadow inherits `screen-only` (D-39). In the gym,
the regulator's §5 propensity is a sealed Shadow axis (B2 §8.5), and the agent never reads λ.

#### 19.7.3 CaptureAttribution

Every value term in the objective carries a `cat_` that cites the clause letting the owner keep it (INV-TRF-01). An
unattributed term goes to the system-value column. D-39 names five classes:

| Class | Owner share of a saving S, or of a gain G | Holding period | Example |
|---|---|---|---|
| Fixed retention | S (in kind) | until the next rate case | fixed fuel % |
| Tracker with true-up | 0 in principal; timing and interest under the cited clause (§19.4) | until authorized settlement, with open amounts carried under D-24 | fuel trackers |
| COS-embedded | S | until reset, discounted by λ | O&M savings on recourse service |
| Contract-fixed | f(state, formula) · G, where f is the contract formula's own payoff share on each draw; a fixed-price contract has f = 1 | contract term | negotiated rates, including authorized basis-linked formulas (§19.3); Keystone committed tolls; index-decoupled oil costs |
| Pass-through | 0 | none | penalties (§17.3.6); release credits; refunds |

[DESIGN; AM-50] D-39's five classes stand. "Contract-fixed" means that the contract fixes the share, not that
the amount is fixed. A basis-linked negotiated formula gives the owner a payoff that depends on the state, such as
max(0, α · (basis − threshold)) capped, and the `cat_` evaluates it on each `MarketDraw`. The holder's column keeps
the rest of the spread, and the shipper's recourse alternative bounds what it will accept. On the two-node fixture
of §15.3.5, α = 0.5 moves $350k a day of scarcity rent from holder to owner, and total surplus stays $1,450k a day.
The share is never a constant fitted after the fact.

**RecoveryLink (`rcl_`; D-39 item 7)** [DESIGN]. Every integrity or sustaining spend line in an `igp_` or `cpg_`
alternative carries one `RecoveryLink` with five fields:
1. Its accounting class, capitalized or expensed, set by §25.4's capitalize-versus-expense rules for the work and
   never chosen for its RecoveryLink value; alternatives that differ only in class are one alternative.
2. Its recovery path, each with its legal source [V-eCFR, current to 2026-11-24]:
   - gas base rates: capitalized spend enters rate base through the first §4 rate whose test period (154.303) admits
     it, and earns depreciation and return from that rate's effective date; expensed spend enters only as the
     test-period cost level. What falls before that date (expensed spend; depreciation and return on capitalized
     spend) is not recovered (284.10(c)(5)(iii); FPLINE-REF-705) unless an order or tariff clause defers it as a
     regulatory asset, an `rga_` citing that order or clause (§25.4.3);
   - a modernisation tracker or surcharge, where a gas tariff has one, under PL15-1 (J.5): eligible costs "must
     generally be limited to one-time capital costs", and O&M stays at risk between rate cases unless the approved
     tracker names it [FACT, V-P: 80 FR 22366, 22371–22372 and n. 40, read 2026-11-28];
   - oil: the index ceiling (342.3), which moves with the PPI-FG without regard to the carrier's own costs; a
     cost-of-service rate (342.4(a)) only with a showing of "a substantial divergence between the actual costs
     experienced by the carrier and the rate resulting from application of the index"; or a settlement rate every
     current shipper agrees to in writing (342.4(c));
   - a market-based rate (342.4(b) for oil) only once lack of significant market power is established, the ceiling
     applying until then, or an `mba_` for gas storage (§20.2); a negotiated or committed rate as far as its terms
     allow;
   - or at risk, the default for any line that no cited clause covers. A Canadian service resolves its path from its
     `JurisdictionalBasis` (§11.8).
3. The date its path starts recovering it. For gas base rates that is the effective date of the owner's own §4
   filing under the arm's rate-case policy (`red_`), no earlier than the moratorium in `rhz_` allows; a §5 reduction
   is `RegHazard`'s and is never a recovery date.
4. The regulatory-lag present value at D-24's provisional rate with the three-rate sign check: the spend minus the
   present value of the revenue requirement the path actually recovers. For capitalized spend it is reported as lag
   minus return spread: the lag is the spend minus that revenue requirement discounted at the allowed return (zero
   with no lag and full recovery), and the return spread is that revenue requirement discounted at D-24's rate minus
   the same discounted at the allowed return, carried as its own COS-embedded `cat_` term; the total is unchanged.
   Worked case [FACT, arithmetic in this draft; every input is [HYP]]: 100 of plant, 20-year straight line, a 10%
   allowed pre-tax return, a 7% rate, annual and untaxed. Recovery at once gives −20.16 (lag 0, spread 20.16);
   recovery after two years gives +6.53 (lag 25.62, spread 19.09), and the 10 of depreciation booked before the
   reset is never recovered. *Why:* one netted number makes rate-base return look like a smaller lag, the "rate base
   by the back door" failure that AM-03 names.
5. A prudence-disallowance interval, `Elicited` until calibrated.

Its value enters D-40's objective through CaptureAttribution, never as a term of its own. Three rules bind it:
- Recovery timing never moves, defers or downranks a floor action (D-03). An alternative that gains only by deferring
  floor work refuses with FPLINE-REF-402, and KILL-HOOP-1 covers every `rcl_`-bearing alternative.
- Added integrity work earns only what its recovery path pays, after lag and prudence. Gold-plating pays only as far
  as the sealed regulator persona's prudence review allows (B2 Q4; §37.5's axis attribution).
- In the gym, the regulator's prudence and lag are already sealed Shadow axes (§19.10). Tracker approval joins
  them, and the agent never reads any of them.

GATE-TRF-05 (M4) tests it with at least one hand-computed line per path in field 2, including an expensed line
before a §4 effective date, an O&M line a PL15-1 tracker refuses, an oil line under the index alone and a
market-based oil line held at the ceiling until the 342.4(b) finding, plus the two field-4 cases (§52.3).

#### 19.7.4 The objective (D-40)

  J = E[ Σ_t δ^t CF_t ] − E[ Σ_t δ^t ΔR_t | λ ]

[DESIGN, D-24] CF_t is booked owner cash under D-24's one preregistered convention. ΔR_t is the prospective rate
reduction implied by a reset path drawn from the sealed `RegHazard` law, plus refund liability while a rate is
effective subject to refund, counted only where CF_t does not already contain it, so each reduction enters once.
The law covers shipper complaint, Commission action and regime change, with the arm's own pending filings as
conditioning markers. An owner's own §4 filing is the arm's action (C-16; §19.7.2). Its rate outcome enters CF_t
through the proceeding it opens, and that proceeding lineage carries any concurrent hazard event, so no reset is
counted in both terms.
*Why:* with gross receipts of 100 and a reset of 10 already in booked cash, subtracting it again scores 80, not 90.
Tariff supplies the dated owner cash lines, rate terms, and signed refund, interest, deferred-balance and
pending-reset inputs, each with its evidence and `cat_` reference.
- **State** carries refund reserves and interest, the adjusted rate base, ADIT, make-up credits and deferred returns.
- **The continuation** K spans the 6+3-month correction window, with a planning minimum of 2 years for NGA §4(e)
  refund tasks; D-24 governs it and values the residual from each arm's actual post-continuation state.
- Excess over COS is value with a hazard, never a violation and never a cap (INV-TRF-02).
- Shipper value is scored in its own column and never summed into J (B3 §8.4).
- KPIs (utilisation, LAUF %, fuel %) are diagnostics, never objective terms. Their shadow prices are published (B3
  §8.4).
- The script that renews at expiring terms, files nothing and builds only committed projects is one baseline
  candidate. The fitted historical filing policy of §19.7.2 is another. D-21 selects the strongest eligible null.
- **Ranking, conduct and budget** follow D-21 as stated once in §33.5–§33.6, in §34.5 (KILL-RLPIPE and the D-23
  audit order) and in §30.5 (the pilot budget; expected unranked, F69). What is specific to tariffs is above: ΔR_t
  carries refund liability while rates are effective subject to refund, and K spans the correction window (D-24).
  `OPEN-GYM-STAT-1` governs release.

### 19.8 Ratebase: the wedge (D-11, bound to B7 FINAL, `planning/PLAN_SPINE_D_B7_FINAL.md`)

#### 19.8.1 Scope and the first reader

**[DESIGN, B7 D-11]** Ratebase is the first public assurance deliverable, released under the D-12 owner-dependency
defaults. It is anchored in the **1 July oil-index ceiling for filed indexed movements**, and it covers public oil
Forms 6/6-Q and gas Forms 2/2-A/3-Q. It replays the Commission's own workpapers exactly, rebuilds them independently
from filings, screens every filer with versioned recipes, writes challenge packets, and registers forecasts of the
next filings before they resolve.
- **One code path:** the same `cos()` and versioned `RegScreen` as the gym's regulator agent (INV-RB-06).
- **D-12 firewall:** no frankensim, FA, EBB archive, operator data or FERC key through M2. Under `OPEN-DATA-KEY`'s
  default only keyless sources are used; a key-gated input is `refused`, blocking only the claims that depend on it.
- **Evidence and outputs:** Form 2/6, CER and EBB values are `Reported{ff_}` (P2 §7.2). Outputs use screen-only
  wording (INV-RB-02), carry the ten D-02 flags hard-false including `tariff_effectiveness_claim`, and are private by
  default (INV-RB-09). Total-capital ROR (`ReturnOnRateBase`) and staff-comparable earned-equity ROE
  (`EarnedEquityReturn`) are labelled separately, each with method and scope (P3d §25.7).
- **D-39 order:** the dated `PositionEvent` slice (M0) and the `CapacityRight` pilot (M1, §16) come first; any
  `CosShadow`-based claim or packet waits for the applicable row oracle and GATE-TRF-01, and is `screen-only` until
  then (§19.8.6).
- **First reader:** `OPEN-RB-ADOPTION` (owner). The default is private reader trials, with packets only to reviewers
  inside the project and no adoption claim. **Naming:** `OPEN-NAMING-PUBLIC`'s default gives public outputs stable
  unnamed IDs (`SYS-LIQ-2`, `OPID-A`), without company names, CIDs, docket or tariff numbers or source locators; the
  named internal packet is the record of acceptance and audit (D-12).

#### 19.8.2 Objects

| Object (prefix) | Fields (B5 §8.2; B7 D-11) | Gym reuse |
|---|---|---|
| `FilingFact` (`ff_`) | value; filing id; CID or OPID; form, page, line or XBRL concept and context; period; current or prior column; vintage (originally filed, amended, resubmitted); publication_time; unit and scale; raw token; source sha256; evidence class `Reported{ff_}` | agent observation records |
| `CostOfService` (`cos_`) | Opinion 154-B (oil) or NGA (gas) components under named constructions; `rules_version`. `CosShadow` is this object's D-39 role, not a second type (§0.3) | the gym company's revenue requirement |
| `RateBasis` (`rbs_`) | index, cost-based, negotiated, market-based or settlement, keyed by carrier, origin, destination, service or tariff item, customer scope where applicable and effective interval; vintage; eTariff record and exact tariff or agreement clause | which rate actions the agent may take |
| `RegScreen` (`rsc_`) | versioned recipe (ceiling, PCT, Kahn, revenue/COS, ROR interval, staff ROE, retention, cross-schedule fuel); inputs; interval over constructions; knowledge state | regulator and shipper policy |
| `KnownAnswer` (`ka_`) | oracle class (P7 §51); frozen workbook hash; exact cohort (CID set and weights); target; tolerance and displayed precision; order citation | gym conformance tests |
| `ChallengePacket` (`pkt_`) | pipeline (internal) or unnamed ID (public); screen; state (§19.8.3); evidence chain; wording-lint result; hard-false flags | episode logs and audit |
| `ForecastRegistration` (`fc_`) | canonical record: forecast, information cutoff, target, comparator, cadence, scoring rule, resolution-vintage rule; nonce-blinded digest; independent receipt (D-26) | the reality track |
| `BoundaryCoverage` (`bcv_`) | daily border energy in Dth ÷ matched Form 2/3-Q p.520 receipts, per year and quarter, on a stated heat basis (D-14) | first-system rule; the gym's observability model |
| `CompanyBrief` (`cbr_`), `WatchRule` (`wch_`), `ReaderTrial` (`rdt_`), `OwnerDecision` (`odr_`) | §19.8.8 (IW-02, IW-05, IW-11) | gym orientation; resume; reader evidence |

#### 19.8.3 Packet states

| State | Meaning | Example |
|---|---|---|
| `consistent` | the filing agrees with the reproduced identity or screen within tolerance | a Page 700 record closing to $1 |
| `explained` | a difference exists, and a stated or reconstructed cause accounts for it, with a citation | a negotiated-rate line above COS, explained by its `RateBasis` |
| `issuer_discrepancy` | the filing disagrees with itself or with another filing, and no explanation is found | B3 ΔE-5 (the −87% record); ΔE-B5-6 (Alliance 2021 line convention) |
| `undecidable` | public data cannot decide the question | an exact PCT tie; a staff comparison that KA-RB-GAS does not support; a ROR interval spanning the median |
| `refused` | inputs are incomplete or the vintage is unresolved; nothing is plugged | the 79 of 123 incomplete portal entity-years |

#### 19.8.4 Invariants and the wording lint

| ID | Rule (B5 §8.3 renumbered; B7 D-11) |
|---|---|
| INV-RB-01 | No number without a `FilingFact` chain down to the byte and its vintage |
| INV-RB-02 | Screen-only wording: `screen`, `exposure`, `consistent with`, `above the screen threshold`. Never `over-earning`, `violation`, `unjust`, `unreasonable`, or a statement that a rate is in effect or is just and reasonable. Enforced by the unified lint below. |
| INV-RB-03 | A forecast counts only with D-26 proof: a nonce-blinded digest whose verified, pinned independent receipt strictly precedes both the target period's start and the earliest verifiable public disclosure of the same registered target observation (original posting, public mirror or resolving release). A later snapshot never restarts the clock. A local timestamp is insufficient (FPLINE-REF-608). |
| INV-RB-04 | The p.520 internal balance is a construction identity, not a finding. Deliveries already include fuel, and receipts − deliveries equals the LAUF line for about 95% of filers. Findings come only from cross-schedule identities, such as p.508 station fuel against p.520 fuel, which differ for 23–28 filers a year. Many of those differ by exactly +100%, a subtotal row and so a cleaning hazard. No identity is ever evidence of measurement quality, or of LAUF being a plug (MOR C020, C092). |
| INV-RB-05 | Every exported packet binds `RateBasis` at the screen's grain. A carrier-year screen carries a proven basis mix, its coverage and the unknown share; a movement screen needs the effective movement-level join. |
| INV-RB-06 | The gym's regulator agent calls the same `RegScreen` code path, with no fork |
| INV-RB-07 | A total-capital ROR output is a labelled interval over ≥ 3 documented constructions, and a rank is refused when the interval spans the population median (FPLINE-REF-271). A staff-comparable earned-equity ROE needs KA-RB-GAS. |
| INV-RB-08 | Known-answer oracles are frozen with their workbook hashes, exact CID sets and weights. fpline code never regenerates or edits them; `fpline oracle verify` recomputes their digests (§51). [DESIGN: no fixing the target to the code] |
| INV-RB-09 | Outputs that name a real pipeline are private by default. Export needs the owner's `odr_` decision record (FPLINE-REF-346; `OPEN-NAMING-PUBLIC`). |

**The unified wording lint** [DESIGN, IW-12]. Ratebase has no lint of its own. Every packet, CompanyBrief section,
`tariff band show` render and agent-authored packet text passes `fpline-registry::wording` over `registries/wording.toml` (P2
§6.5). Ratebase contributes rows in its context class: the INV-RB-02 phrases, each with replacement guidance; "the
rate is in effect" → `tariff_effectiveness_claim`; and "just and reasonable" as our finding, or "filed with FERC" as
our act → `filing_claim`. A flag-content hit is FPLINE-REF-307 in every context. Any other banned-phrase hit, an
INV-RB-02 phrase in a packet included, is FPLINE-REF-618 `BannedWording`, in gym reports and outside them alike
(P1 ANTIGOAL-005; §19.8.8). Quoted `RegulationText` spans are exempt by type, not by pattern. GATE-WORD-01 (M0) [TARGET] runs a
golden corpus of 300 banned/allowed sentence pairs (600 sentences), and Ratebase supplies its pairs to it. It requires zero false
negatives and at most 2% false positives.

#### 19.8.5 Screens

**Movement binding and the 1 July ceiling** (the anchor) [DESIGN, B7 D-11]. Each filed indexed movement binds its
carrier, origin, destination, service or tariff item, `RateBasis` and effective interval; its prior and applicable
ceiling, listed apart from its prior and proposed or effective filed rate; and the applicable notice vintage,
effective date, any change of ceiling base or rate basis, and the actual docket disposition. The rate and its
effective or superseding order link to a dated `PositionEvent` (§16.4). The `ceiling` recipe compares the indexed
increase with the applicable ceiling (§343.2(c)(1)), implements 342.3(d)(5), 342.3(e) and 342.4 by basis and
effective date, and reports the PCT gap separately (§19.6). For each July vintage it freezes an inventory of the
indexed movements active immediately before rollover, joins filings in both directions and classifies each movement:
increase, decrease required (342.3(e)), decrease filed, unchanged, changed basis, retired or undecidable; new
entrants are tracked separately. Each movement returns upper and lower rate deltas against the anchored filed rate,
the applicable grandfathering and the next dated filing or disposition event. A conditional dollar exposure, with
bounds and coverage, is offered only where a same-scope movement billing determinant is evidenced. The July 2027
audit across all index filers is M2 [TARGET]; its fixture includes an eligible unchanged movement, a required
decrease with no matching filing, an alternate-basis movement and an unresolved join. D-11's packet dispositions and
wording rules are unchanged.

**Multiplier.** I = PPI-FG_{y−1} / PPI-FG_{y−2} − offset, each notice on its own named series, monthly calendar,
annual-average precision and operative offset (KA-RB-02). The offset is the subtracted term: a notice's signed
index adjustment a enters as offset = −a, so RM26-6's PPI-FG − 0.55% is a = −0.0055 and offset = 0.0055 (§19.6).
B7 reproduced the July 2026 multiplier to six decimals from the notice's one-decimal annual values (§19.6). B5's
1.014222, using its own `WPUFD49207` inputs, stays on record as a historical miss (B5 §5, Q6).

**The five-year review** is its own workpaper test (KA-RB-01) [DESIGN, B7 D-11]. Take a frozen cohort of oil
pipelines. For each eligible pipeline i, not only those the trim retains, compute the five-year change in endpoint
cost per barrel-mile, with base-year barrel-mile weights w_i:

  c_i = (COS_i,end / BM_i,end) / (COS_i,start / BM_i,start) − 1

The three statistics are the full-cohort median of c, and the mean and the w-weighted mean of c inside the
inclusive, linearly interpolated 10th–90th percentiles. Annualise each, average the three, and subtract the
annualised change in the workbook's own PPI. B5 Q6's single quick run used a different trim (the middle 80%) and
certifies nothing [FACT V-P, superseded]: n = 199 and 159; median 13.13%, mean 21.57%, weighted mean 16.63%; 3.21% a
year against PPI-FG's 4.61%; −1.40 pp against the NOPR's −1.42 pp.

**Revenue/COS (oil).** r_i = Rev_P700 / COS_P700, at filed carrier-year scope. 115 of 230 filers are above 1.05 in both 2024 and 2025 ($22.08B of
$33.10B), including negotiated-rate lines such as Dakota Access and Elk Creek. Keystone is at 0.84 and 0.835,
Marketlink at 0.65 and 0.61 [FACT V-P, B5 Q3, planning quickie]. That is why INV-RB-05 joins `RateBasis` first. An
index-screen result on a negotiated line is `explained`, not flagged. Keystone is the regression fixture for
"negotiated, not flagged". [DESIGN] Revenue/COS, movement headroom and shipper invoices stay distinct outputs. The
join reports confirmed, conflicted and unknown revenue shares from same-scope determinants, and carrier COS is never
allocated to a movement from total throughput alone. On a mixed-basis carrier a negotiated movement leaves the
indexed recipe while every indexed movement is still evaluated on its own scoped inputs. [TARGET] A frozen case has a
negotiated and an indexed tariff item on the same endpoints and a mid-year change of rate basis; only evidenced
revenue counts in T-3's coverage numerator. B5 Q3's carrier-level results stay dated diagnostics.

**Total-capital ROR interval (gas)**, labelled as such, with method and scope. It is P3d §25.7's `ReturnOnRateBase`
metric, never `EarnedEquityReturn` (C-11; §19.7.2). ρ_i,k = NOI_i / RB_i,k over three documented constructions:
C1 (crude), net utility plant − ADIT; C2, C1 + working capital + regulatory assets and liabilities; C3, a
501-G-style rate base. Optional constructions C4 (+CWIP) and C5 (tax-allowance variants) widen the interval. The
output is [min_k ρ_i,k, max_k ρ_i,k] (INV-RB-07). The crude C1 population [FACT V-P, B5 Q5, planning quickie]:
median 7.5–8.8%; 21–29% of filers above 12%; 2025 tops NGPL 21.5% and Alliance 18.8%; GTN 8.8–14.3% across years.
BD-055 extracts the C2 working-capital and regulatory asset/liability concepts, and the C3
501-G reconstruction inputs, with concept and period identity, units, filing and source locator, and effective
taxonomy/vintage mappings. BD-285 independently checks that coverage, including a missing or renamed concept.
BD-082 and BD-086 rely on those receipts for any attribution that uses those inputs; unsupported constructions
stay unavailable. T-4 tests rank stability across C1–C3 (§19.8.9).

**Staff-comparable earned-equity ROE (gas)** is a separate, separately labelled recipe. It is built only where
KA-RB-GAS has passed: the adjusted rate base, costs and equity residual are rebuilt from Form 2/2-A and docket
sources. A comparison that KA-RB-GAS does not support is `undecidable`.

**PCT status** (§19.6). Computed after each 1 July index filing for each applicable filed indexed increase: the
movement's effective rate change against the matched carrier's Page 700 cost change (line 9). Signed gaps, legal
disposition and applicability are kept.

**Retention ledger and cross-schedule fuel.** The ledger holds p.520 fuel and LAUF per pipeline-year, joined to the
eTariff mechanism: fixed, in kind or tracker. Recovery is in kind for 81/100 sampled pipelines in FY2023 and 84/104
in FY2024 [FACT, D-38].

The finding-capable screen is cross-schedule (MOR C092) [FACT]. Σ p.508 station fuel equals p.520 fuel for 53–59 of
78–82 filers a year and differs for 23–28. Many of those differences are exactly +100%, a subtotal-row cleaning
hazard that is checked before any packet. NBPL, GTN and Alliance foot exactly.
Use the independent BD-300 KA-MEAS-05 exception census (§14.10) and the reviewed dispositions from BD-084;
BD-131 carries them into packet evidence and BD-107 uses the same bound artifact for M0.

p.299 has no reservation/usage split, so such a split is `not_observable{not_reported}`. This screen is the surviving
form of H-B5-1 (INV-RB-04).

#### 19.8.6 Known answers and the mutation gate (B7 D-11)

| ID | Oracle and cohort | Tolerance and what it certifies | When |
|---|---|---|---|
| KA-RB-01 · deterministic replay | [FACT] NOPR eLibrary `20251120-3018`, `'Exhibit 1'!C11` = −1.423294048624 pp, 196 eligible / 156 retained. Final `20260424-4000`, `Exh1!D12` = −0.547985307557 pp, 195 / 155. [TARGET] Both workbook hashes, eligible and retained CID sets and weights frozen | Exact cohort and weight agreement; \|error\| ≤ 1×10⁻⁹ pp; the published two-place rounding (−1.42, −0.55 pp). Certifies the formula on official inputs | M0, in GATE-RB-01 |
| KA-RB-01R · independent filing lineage | Official Form 6 Page 700 reports; PUDL is staging only. Exact fact ties by respondent/CID, filing ID, publication date, period, current or prior column, line or XBRL concept and context, unit and scale. A separately sourced transformation ledger covers eligibility and cutoff, exclusions, aliases, mergers, comparative selection, corrections, and the final order's base-year ROE adjustment to the 2019 data | Each frozen cohort, row and weight against its own workpaper; both results to displayed precision. [FACT] The historical proxy failed at 192/154 against the registered 193–199/153–159, although its differential was inside −1.42 ± 0.05 pp; the recovered-formula proxy gives 192/152 and also fails. Both results are kept | Registered at M0 and reported separately; a pass is required before any lineage claim |
| KA-RB-02 · multiplier, movement, screen | The applicable and reinstated 2017–2026 notice values, and four lower-regime 2021–2024 vintages, with their publication, effective and supersession dates. [FACT] The cohort: 10 distinct numeric ceiling pairs in SFPP's July 2026 schedule; 3 Item 310 origin rows of tariff 198.32.0; Epping tariff 2.16.0 in IS25-634 under the July 2025 RM93-11-000 notice (accession 20250516-3070) and erratum (20250523-3017) | Six decimals, with July 2026 = 1.014290. §342.3(b) fields and ceilings exact to 0.01¢/bbl. Epping: 32.00¢ prior filed rate, 139.06¢ previous ceiling, 141.84¢ new ceiling, effective 1 August 2025. The erratum applies the 1.019976 multiplier to the July 2024–June 2025 base ceiling. The calculation is 139.06¢ × 1.019976 = 141.83786256¢ before rounding. Signed gaps at six decimals: SFPP Watson–Phoenix −1.280306 pp; Epping +354.051974 pp, showing both the above-threshold flag and acceptance without investigation. One 342.3(e) decrease and one 342.3(d)(5)/342.4 changed-base fixture | M0, in GATE-RB-01 |
| KA-RB-03 · Keystone monthly-source reconciliation | CER Haskett export, heavy plus light, 2020–2025: 12 distinct months and 24 product-month rows a year; `Throughput (1000 m3/d)` × days in month × bbl/m³. Form 6 Page 700 line 11 interstate barrels: DBF respondent 286, current-year row 110, for 2020; CID C001060 `NumberOfBarrelsReceivedAndDeliveredOutInterstate` after that | \|relative difference\| ≤ 1% in each annual total (≤ 0.33% observed [FACT, D-14]). Reconciles two issuer reports at their grain; it is not physics (D-12 M3) | M0; gates Keystone volume claims |
| KA-RB-04 · Page 520 arithmetic and census | Frozen Form 2 XBRL, 2021–2025. Latest vintage per (CID, calendar start, calendar end, non-total system-axis member), with ties broken by filing ID. Positive line 16; the 2025-04-01 p.520 calculation linkbase | Tolerance max(1 Dth, 10⁻⁶ × line 16). 508/508 filed arithmetic (line 34 = 30 + 32); 491/508 complete-case receipts against 30 + 32; 512/537 on the labelled zero-fill sensitivity. 29 missing line-32 and 3 missing line-30 flags kept; denominators updated for later vintages; filed LAUF kept apart from the D-08 residual. A census only: it certifies extraction and filed closure, not measurement | M0 |
| KA-RB-05 · historical CosShadow closure | Seek B3's original portal export (dataset 45) and the 44 complete Page 700 records it defined; if recovered, freeze the row oracle (filer, filing ID, vintage, source facts, filed COS, signed residual, expected disposition) | COS = O&M + depreciation + AFUDC depreciation + amortisation of deferred earnings + return + income tax allowance. Exact replay of rows, amounts, signed residuals, dispositions and both sets (≤ $1; ≤ 0.1% of \|filed COS\|, zero filed COS by the historical oracle's rule). 38/44 and 43/44 are B3's reported counts pending exact replay. If the oracle cannot be recovered, record `oracle-unrecoverable` and use KA-RB-05/official; a recovered oracle that fails keeps its failed status and blocks the dependent assurance | M1, reported separately |
| Official row oracle, KA-RB-05/official (B7 v5 fallback) | Frozen with its selection rule before any replay residual is opened. Re-download the original official Form 6 Page 700 filings for B3's FY2023–2025 scope; if any identity, vintage or source fact is unrecoverable, preregister a replacement cohort of ≥ 44 complete, distinct filer-year filings by the recorded scope and vintage rules. As-filed pages or raw XBRL, keeping source URL, SHA-256, CID, filing ID, publication time, period, line or concept and context, unit and scale. A separate implementation builds the fixture without production parser or calculation code | Σ signed filed lines 1–4 + total return (7c, or its pinned-taxonomy equivalent) + ITA (8) − filed line 9. Exact keys, amounts, signed residuals, set membership and dispositions; ≤ $1 and ≤ 0.1% of \|filed COS\|; at zero filed COS only a zero residual is in the percentage set. Every exception keeps a cause or `unresolved`; incomplete or ambiguous records are refused with a reason; a blank is zero only where the source and rules say so. Certifies the official rows; a missing historical result stays `oracle-unrecoverable` | M1 |
| GATE-TRF-01 [GATE-TRF-COS] · production CosShadow | Preregistered periods, source snapshots and vintage rules; every filer in the declared production cohort, on matched official filing facts. PUDL `ferc6_xbrl` may stage Page 700 duration and instant facts joined on filer, filing vintage and report end; a missing or ambiguous match is checked against the official filing | ≥ 95% of complete records with \|residual\| ≤ $1 [TARGET]. Complete-row exceptions kept; incomplete records refused (FPLINE-REF-270); both denominators and the missing fields published. A CosShadow claim or packet needs this gate and a passing applicable row oracle (KA-RB-05, or KA-RB-05/official when unrecoverable, chosen by source availability before results). Until both pass, dependent outputs are `screen-only` | M1 |
| KA-RB-GAS · staff-estimated earned-equity ROE | Six NGA §5 order appendices: Columbia Gulf, Iroquois, Empire and Tuscarora (2013–14); WIC and NGPL (2014–15). An independent rebuild from Form 2/2-A and docket sources documents capital structure, debt cost, taxes, working capital, ADIT, regulatory balances and revenue adjustments | Appendix replay to the displayed tenth of a point. [FACT] 10 of 12 match; both NGPL years are unresolved. The independent rebuild ties filed facts exactly and matches every covered case at display precision. Report the full panel and both denominators; unsupported comparisons are `undecidable` | Register and report the Appendix replay separately at M0. Record the independent rebuild at M1 as a display-precision match, a covered mismatch (failure), or `undecidable` with its cause only for an unsupported comparison (§52.3). A pass is required before any staff-comparable gas claim. |

[HYP, B7 v6 F71: an unarchived probe until rerun] An exploratory staging probe of PUDL found 176, 171 and 169 CIDs
with complete Page 700 rows at the 2023–2025 year ends, of which 141, 135 and 145 tie within $1: all below 95%.
KA-RB-06 is tombstoned: the final-order replay is KA-RB-01's second oracle. KA-FILE-01 is owned by P3d §28, which
defines it as a separate Page 700 renderer test using the frozen records of KA-RB-05 or its official fallback.
Stamp's assurance prerequisites and M1 `record` disposition are in §28.10.
P7 alias: GATE-TRF-01 = GATE-TRF-COS.

**GATE-RB-04 · mutation acceptance** [TARGET, B7 D-11] **blocks M0 filing-spine acceptance.** Fixtures,
applicability and direct controls are registered before any run. Each deterministic class is one registered trial and
each stochastic class has 200 seeded trials, and detection must be 100% in every one of the 12 classes:
- **deterministic:** per-barrel instead of per-barrel-mile; 2024 revenue substituted for service cost; base year
  shifted to 2018; end year shifted to 2023; the latest rather than the first 2024 vintage; the 2019 filing's current
  column substituted for the 2020 filing's prior-year column; the TAPS exclusion dropped; the completeness filter
  dropped;
- **stochastic:** 5% cross-entity mismatch; 1,000× 2024 barrel-mile scale on five rows; 10% silent omission; five
  duplicated rows.

The responsible direct controls must also catch 100% of seeded identity, period/vintage, scale, duplicate and
silent-drop faults on required Form 6, Form 2, tariff and BLS inputs, including actual CID-payload swaps at the
identity control, and the historical proxy mismatch injection is reproduced for comparability. Unit basis, revenue
substitution, TAPS exclusion and completeness filter each need a registered direct control or an exact KA-RB-01 check
on result, cohort and weights. A class's catch rate is detected ÷ applicable trials; exploratory classes report a
catch rate and macro-average only. An 80% macro-average would not bind: with the eight identity-type classes at
100%, it passes whenever the other four average (0.8 × 12 − 8)/4 = 40% (F43).
Aggregate-only control caught about 68% and missed 3 of 8 deterministic classes, a failed diagnostic, because a real
CID swap can preserve the final result and cohort (F20). Denominators, misses and seeds are published.

**GATE-RB-01 (M0 wedge acceptance)** [TARGET, D-12] requires the Trench filing spine, both KA-RB-01 replays,
KA-RB-02, KA-RB-03, KA-RB-04 and GATE-RB-04 on the same M0-ingested cut. BD-236 binds the spine through two
independently verifiable blocking roots: `spine.provenance` (GATE-DATA-02, BD-099) and `spine.replay`
(GATE-STORE-01 stage `k`, BD-100). Their subjects cover the frozen ingest inventory, identity and units,
raw source lineage and replay. BD-097 checks each subject and missing or uncovered inputs under §51.10;
BD-107 consumes the aggregate witness. KA-RB-01R and KA-RB-GAS are registered and reported separately,
each blocking its own downstream claim.

#### 19.8.7 Forecast registrations

**Registration** (`fpline forecast register`) [DESIGN, D-26] writes a canonical record (forecast, information cutoff,
target, comparator, cadence, scoring rule, resolution-vintage rule) with a digest blinded by a random nonce and an
independent receipt. Before the family's first registration the receipt authority and its verification policy are
pinned: for an RFC 3161 TSA, its identity, policy, certificate chain and trust anchors (signature, purpose, chain,
revocation, imprint, time and nonce verified at receipt); for a public append-only log, its identity, key and a
trusted checkpoint (inclusion, consistency and independent checkpoint time verified). An outcome counts only after a
reviewer recomputes the digest, verifies the receipt and proves its latest supported time strictly precedes both (a)
the target period's start and (b) the earliest verifiable public disclosure of the same registered target
observation: its original posting, a public mirror or the resolving release (D-26, B7 F76). Each disclosure time is
the provider's publication timestamp in UTC (00:00 UTC for a UTC date only; the earliest supported local midnight
otherwise); when uncertain, the earliest defensible cutoff is tested against the latest defensible receipt time, and
an unprovable precedence is withheld. The source-channel search and the identity rule (quantity type, system or
point, target period, cycle or revision) are preregistered with the family. A later snapshot or archive of the same
observation never restarts the clock; an earlier preliminary estimate or a different cycle counts only if it already
discloses the exact registered observation. A local timestamp, observation-period label or first fetch is
insufficient; a late registration is FPLINE-REF-608 (INV-RB-03). Public proof is the blinded commitment with
non-identifying metadata; the named registration stays with authorized reviewers. Distribution forecasts use CRPS under §33.7's representation and elicited-object rules (AM-43). Q4-only or
YTD-conditioned annual targets are scored against persistence conditioned on the same YTD data, and count only if
registered before the target period starts (GATE-RB-03), because calendar-2026 annual values are about 75% determined
by the Jan–Sep 3-Q data [FACT, MOR C020, C092]. A family with fewer than 35 eligible independent resolutions a year
stays descriptive.

**Counted or nowcast** (B7 F67, F76). The information cutoff must also precede the target period's start,
preregistered in UTC; a commitment made after the target period begins is a nowcast, reported separately and never
counted for M2 or T8. A commitment after the earliest public disclosure does not count either.

**EBB scheduled-quantity targets** [DESIGN, D-26] (Hub Q-MKT-04 flow forecasts; Gasday cycle data, §17.7). The
registration freezes the operator, point, gas day, cycle or other schedule statistic, the revision rule and the UTC
start of the measured period. Every registered channel is searched for the earliest public disclosure of that exact
observation. Each Timely, Evening or intraday posting (the prior-day Timely and Evening cycles are scheduled for
5:00 p.m. and 9:00 p.m. CCT on day−1, §17.3.1) is a candidate disclosure, tested on its actual timestamp and
resolving identity, not its scheduled deadline, so a commitment may have to precede the first of them, not merely the
9:00 a.m. gas-day start. Later OAC snapshots, mirrors and archived pages never restart the clock. For CER physical
throughput, an EBB scheduled quantity stays a separate observation unless the preregistered identity rule
establishes that it reports the target, decided before the fact.

| Series | Coverage | Register before | Resolves | Status |
|---|---|---|---|---|
| 2026 Page 700 COS, revenue and barrel-miles; YTD-conditioned | ≥ 50 oil pipelines | 2027-02-26 (end of M0, §55.11) and before each filing's earliest public disclosure (eCollection or eLibrary posting, mirror, or XBRL publication) | 2027 filings, at first XBRL publication on FERC eCollection | nowcast (2026 has begun) |
| 2026 Form 2 p.520 fuel and LAUF; YTD-conditioned | ≥ 40 gas pipelines | 2027-02-26 (end of M0, §55.11) and before each filing's earliest public disclosure | 2027 Form 2 filings | nowcast |
| July 2027 index multiplier | one number | BLS's January 2027 release of December 2026 PPI-FG | FERC's notice before 2027-06-01 | nowcast (it measures 2026 PPI-FG) |
| Q1 2027 3-Q/6-Q values | the same cohorts, with form, concept, context and quarter versus YTD frozen | before the separately pinned UTC target start (Q1 starts 2027-01-01) and first disclosure | the target's 2027 3-Q/6-Q first-disclosure calendar | BD-136 early filing-registration child; counted if D-26 passes |
| Calendar-2027 Page 700 and p.520 | the same cohorts, annual concept, context and vintage frozen | before the separately pinned UTC annual target start (calendar 2027 starts 2027-01-01) and first disclosure | the target's 2028 annual-filing first-disclosure calendar | BD-136 early filing-registration child; counted if D-26 passes |
| 1 July 2027 ceiling filings: which indexed movements take the full increase | the frozen D-11 movement roster | 2027-05-01, before the window for 1 July filings opens (a tariff is filed 30–60 days ahead, 341.2(b) [V-eCFR]), and before the first public disclosure of each movement's decision | the filing, a dated basis change or a documented no-filing outcome at the frozen surveillance cutoff | BD-137; counted if D-26 passes |
| CER monthly Keystone Haskett (SYS-LIQ-1), Emerson I (SYS-GAS-2, provisional) and Alliance Border (SYS-GAS-1) | 3 point series | before each month starts and before the observation's earliest public disclosure | each series’ pinned CER publication calendar | BD-136 monthly roster; Haskett and Emerson I count only if D-26 passes; Border remains descriptive under the Alliance exclusion (§36.2) |
| CER daily Viking Emerson I (SYS-GAS-2, provisional) | 1 point series | before each gas day starts and before the observation's earliest public disclosure | pinned CER publication calendar for the daily series | BD-684 through BD-136; counted only if D-26 passes |

The early filing-registration child runs before the Q1 and annual target cuts, independently of BD-136's later
Q2/Q3, CER and EIA work. BD-193 audits the target-start UTC and the separate publication/first-disclosure proof
for each registered family alongside the §36.5–§36.7 review. A missed cut stays descriptive (or a separate
eligible nowcast) until a genuinely prospective target. §21.13 owns the corresponding integrity families.

**Daily throughput series** [DESIGN] qualify only with headroom: 1-day persistence MAPE > 3% or 30-day > 10%
(D-14). The selected slot and its headroom decision are read from the D-14 qualification receipt, whose fallback
triggers, frozen roster and station-fuel contract are §11's and §13.19's (`OPEN-SYS-GAS-2-FALLBACK`, `OPEN-VIKING-HEAT`;
roster procedure §50.10). Viking's full-series persistence errors (8.81% and 60.40%) describe the series. Family qualification replays quarterly releases and recomputes headroom, power, raw counts and effective resolutions as-of under §36.5 (AM-45). The pilot is provisional: its EBB moved to Trellis from gas day
2025-12-01 [FACT], earlier free EBB history is probably unavailable [HYP, P6], and its heat margin is 0.82%. A named series is
registered against its own admitted volumetric or energy target, keeping the slot, match uncertainty and provisional
status, and each registration passes D-26's first-disclosure and target-period tests. With the slot unfilled, the
named lane is withheld and manufactured verification proceeds on SYS-HYD-1. Alliance (SYS-GAS-1) is excluded from
forecast qualification.
The April 2027 GTN XPress date resolves nothing, because its cost allocation was left to a future §4 case (MOR C087).

**The multiplier caution** is ΔE-B5-7 [HYP, B5]. The 2026 PPI-FG ran at about 278.1 over 10 months, against 262.8
for 2025, which gives I_2027 ≈ 278.1 / 262.8 − 0.0055 ≈ 1.05. B5 says to verify this before any registration.

#### 19.8.8 Agent verbs

| Verb (§44.3) | Class; effect | Output |
|---|---|---|
| `fpline survey source harvest <plan>` (plan `pudl-ferc6-xbrl` at a pinned tag, or `ferc.ecollection`) | record → harvest, harvester service only (§44.3) | The §47.3 service records an admitted `HarvestRun` receipt, then ingest emits `ff_` rows with vintage and sha256. The schema-hash alarm on drift remains FPLINE-REF-242 (F-B5-12) |
| `fpline ratebase known-answer run KA-RB-01 --oracle nopr` (or `--oracle final`) | compute | the replay, with frozen hashes, cohort and every `ff_` cited |
| `fpline ratebase known-answer run KA-RB-02 --index-year 2026` | compute | multipliers, ceilings and signed gaps |
| `fpline ratebase screen run --recipe ceiling --index-year 2026 --cid C001060` | compute | per-movement binding, ceiling comparison and PCT gap |
| `fpline ratebase screen run --cid C000581 --year 2025 --recipe ror-interval` | compute | the labelled total-capital ROR interval over C1–C3, with a rank or 271 |
| `fpline ratebase screen run --cid C001060 --year 2025 --recipe rev-cos` | compute | the revenue/COS ratio with its `RateBasis` join |
| `fpline packet prepare --kind ratebase --cid <cid> --screen <rsc_>` (one packet verb, no aliases; ADR-LEAD-06) | prepare; record → pkt | `pkt_` in one of five states, with wording-lint result and hard-false flags; key `fpline1:shp.<dep>:pkt:SYS-LIQ-1:rsc_revcos:FY2025:g0` |
| `fpline forecast register <spec>` | prepare; record → fc | `fc_` with blinded digest, receipt and deadline check; key `fpline1:shp.<dep>:fc:SYS-LIQ-1:p700.line9:FY2026:g0` for a SYS filer, or the canonical §28 respondent scope for a filer with no SYS slot (§44.4) |
| `fpline forecast resolve <fc_>` | prepare; record → score | the score against the conditioned baseline, appended |
| `fpline oracle verify <oracle_id>`; `fpline gate run GATE-RB-01` | compute | oracle digest and capture record recomputed (§51); gate verdict |

All verbs emit NDJSON with `--schema`. Replaying a key with the same body returns `already_prepared`; a different
body is FPLINE-REF-560. The typed refusals (§7.6) are FPLINE-REF-270
FilingIncomplete, FPLINE-REF-221 VintageUnspecified, FPLINE-REF-271 RankRefused, FPLINE-REF-272 RateBasisJoinMissing,
FPLINE-REF-608 ForecastAfterResolution, FPLINE-REF-307 and FPLINE-REF-618 for wording, and FPLINE-REF-346
RealPipelineNamed for a public output without the owner's `odr_`.

**CompanyBrief sections B2 and B3** [DESIGN, IW-02]. The brief is defined once in §44.3. Ratebase owns **B2**
(regulated economics: the §19.8.5 screens, packets in their five states, both labelled returns) and **B3** (legal
status of rates: the D-07 lattice, ceilings, movements); §16.4 supplies **B4**. GATE-CBR-01..03 are §52.3's.

**Watches and filing-day turnaround** [DESIGN, IW-05]. `fpline anchor diff --from <anc_> [--to …] [--subject …]
[--kind CELL-FIL,CELL-SRC]` returns typed deltas from the log suffix: new `FilingFact`s and vintages, stale sources
and schema quarantines. Ratebase keeps standing `WatchRule`s (`wch_`; `fpline watch register <spec>`). An example
rule is "any CELL-FIL fact for the forecast cohort at Page 700 line 9 or p.520"; a match raises OB-WATCH. In
filing season the dependent screens rerun, and dependent registrations resolve, once the XBRL appears on
FERC eCollection, without waiting for PUDL [TARGET]: **SLO-RB-01** is ≤ 24 h from XBRL publication to updated screens
and resolved registrations, measured on the April 2027 filings; GATE-DIFF-01 (M0: composition, identity, replay);
GATE-DIFF-02 (M1: no leakage); SLO-SUB-09 (p95 ≤ 2 s).

**Reader trials and owner decisions** [DESIGN, IW-11]. `OPEN-RB-ADOPTION` is a row in `registries/open.toml`, listed
by `fpline open list --owner --blocking M1`. Each private trial writes a `ReaderTrial` (`rdt_`): reader class,
artifact (`pkt_` or `cbr_` for a Ratebase trial; P7 §54.1 owns the full record, including §26.13's retrospective
`fid_`/`red_` pair and the workload task class), questions asked, would-cite, would-pay and follow-up. The decision rule is ≥ 3 trials in
each of ≥ 4 reader classes by the end of M1. The owner's ruling is an `OwnerDecision` (`odr_`). GATE-RB-02 reads the
`rdt_` records. Under GATE-OPEN-01, every Ratebase OPEN carries an owner, a default, and either `blocks` or the
explicit value `blocks: none`.

#### 19.8.9 Tests, gates and failure modes

- **T-0 to T-7** are as in B5 §7.2, renumbered as follows:
  - GATE-RB-01 (B5 GATE-RB-KA) is the M0 acceptance defined in §19.8.6. Its first eligible failure records an
    immediate stop under §52.3. The later T-0 diagnosis uses that verdict (§55.3). [DESIGN]
  - **GATE-RB-02** (B5 GATE-RB-REV) is T-2: at least 1 of 4 outside reviewers says they "would cite", read from the
    `rdt_` records of private reader trials (M1).
  - **GATE-RB-03** (B5 GATE-RB-FC) is T-1: on counted registrations only, CRPS skill > 0 against persistence
    conditioned on the same YTD data, with planted controls failing (M2). If it fails, "scored forecasts" is dropped
    from the wedge claim.
  - GATE-RB-04 is the mutation gate defined in §19.8.6; GATE-TRF-01 and the row oracle gate every CosShadow output.
- **T-3.** BD-129 freezes the full Page 700 revenue denominator (report year, filing vintages and
  evidence cut), then joins BD-128's classifications. The standing thresholds are ≥ 80% classified with
  citations and > 50% proved impossible for H-B5-3 kill (ii). GATE-RB-06/M1/t3 records the measured branch,
  including a middle or incomplete denominator. OPEN-GYM-STAT-2 sends denominator eligibility and the middle
  disposition to GATE-GYM-STATREV-01. While contested, the result is unqualified.
- **T-4.** BD-120 supplies GATE-RB-07/M1/t4 on the common frozen C1–C3 cohort. Keep the existing top-decile
  membership-change threshold and deciles-only fallback. OPEN-GYM-STAT-2 sends the churn denominator,
  boundary ties and year aggregation to the same review. BD-184 records each attempt or `NOT-RUN` separately,
  with no claim promotion or publication rank on the contested branch.
- GATE-WORD-01 and GATE-DIFF-01 gate M0; GATE-DIFF-02 and SLO-RB-01 gate M1; GATE-CBR-01 to -03 gate M2.
- **The F-B5 failure modes** each map to a control: consultant parity (F-B5-01) → certified reproduction, forecasts
  with a public record, and refusals; a screen read as an accusation (F-B5-02) → INV-RB-02, -07 and -09; rate-basis
  blindness (F-B5-03) → INV-RB-05; vintage drift (F-B5-04) → INV-RB-01, the vintage in the key and a pinned PUDL
  release; the wedge never becoming a gym (F-B5-05) → INV-RB-06.

#### 19.8.10 Milestones M0–M2 and the program gate

| Milestone | Deliverable (B5 §8.5; B7 D-12) | Acceptance [TARGET] |
|---|---|---|
| M0 (months 0–3) | The Trench filing spine with provenance and replay: identity spine (CID, OPID, CER, DBF crosswalk), units spine with heat content as a Claim, harvest with sha256. The public July ceiling calculation. A first dated `PositionEvent` slice from public rate orders and a public contract filing. KA-RB-01 to -04; the p.520 and p.508 censuses; draft internal screens; `anchor diff`; the first registrations (§19.8.7) | GATE-RB-01, with GATE-RB-04 blocking; KA-RB-01R and KA-RB-GAS reported separately; GATE-WORD-01; GATE-DIFF-01; byte-identical reruns; zero uncited numbers |
| M1 (months 3–6) | `ChallengePacket` and `RateBasis` (T-3); the fuel and retention ledger; the versioned public `CapacityRight` pilot (§16.8); private packets for the top 50 oil and top 40 gas pipelines; the ROR interval (T-4); KA-RB-05 status recorded; `screen-only` CosShadow calculations with gate status while the gates are pending; standing watches; CompanyBrief B2–B4; the first playable synthetic company, whose regulator calls `RegScreen`; the gym contract frozen | ≥ 80% of revenue classified; GATE-RB-02; GATE-TRF-01 and the applicable row oracle before any CosShadow assurance or packet; SLO-RB-01; GATE-DIFF-02; ≥ 3 trials in each of ≥ 4 reader classes |
| M2 (months 6–12) | RegCo with paired, position-matched policies; a scored public forecast record whose counted outcomes have verified independent commitments preceding both the target period's start and the D-26 first public disclosure cutoff for that target observation (acceptance audits the named internal version, its trusted receipt, target-period start, information cutoff and that first-disclosure cutoff; nowcasts are reported separately and never counted); an auditable packet; a fixture in which a dated event changes the best cross-epoch action; the July 2027 ceiling audit across all index filers; the null arm; real-company CompanyBriefs | The private ceiling-audit record below; ≥ 1 episode in which the regulator agent screens an above-the-screen earnings policy through the same `RegScreen`; scores reported whatever they show; GATE-RB-03; GATE-CBR-01 to -03 |

**Ceiling-audit record** [DESIGN]. At M2 BD-192 records every applicable movement's §19.8.5 disposition
on the frozen candidate and vintage, including missing or undecidable cases and the exact-to-0.01¢ audit
results. Use `KA-RB-02/M2/ceiling-audit` (§52.3), class `record` (BD-204). BD-193 binds the same candidate
and keeps forecast receipts separate.
Any reproducibility assurance requires a separate independent replay witness. Keep the audit under D-12's
private naming scope.

NBPL historical inputs and the D-13 archive are outside every M0–M2 gate (D-12, D-13).

**Program gate (GATE-PROG-01, month 12, B5 §8.7).** If there is neither a packet that an outside reviewer would cite
in a dated decision, nor a set of registered and resolved forecasts, the program is re-scoped before M3 spending. D-12
M2 adds two demonstrations: the scored public record, and the fixture with the dated event.

#### 19.8.11 OPEN items for Ratebase

- **OPEN-RB-1 and OPEN-RB-2: resolved.** Registration at the end of M0, resolution in M1–M2 (lead acceptance in
  ASSEMBLY_NOTES). Use the notice basis and precision in §19.6 and §19.8.5 for the multiplier.
- **OPEN-RB-3 is now `OPEN-RB-ADOPTION`** (owner, D-11; `registries/open.toml`). It covers the first reader class,
  the T-2 reviewers, and adoption. Its default is private reader trials, and it blocks M1's GATE-RB-02. Naming in
  public outputs is `OPEN-NAMING-PUBLIC`, whose default is unnamed IDs.
- **OPEN-RB-4: resolved.** B7 D-11 binds the PCT form of §19.6.
- **OPEN-RB-5** (Tariff). Recovery of B3's dataset-45 export. The default is `oracle-unrecoverable` with
  KA-RB-05/official (B7 v5); it blocks CosShadow assurance until the applicable oracle and GATE-TRF-01 pass.

### 19.9 Tariff invariants, refusals and gates

INV-TRF sits in S5 (OPEN-TRF-1 accepted). The rules are B3's INV-TRF-1 to 7, given full IDs:

| ID | Rule (provenance B3 §7) |
|---|---|
| INV-TRF-01 | Capture: every value term carries a `CaptureAttribution` (§19.7.3) |
| INV-TRF-02 | The objective is reset-adjusted (D-24, D-40; §19.7.4) |
| INV-TRF-03 | Legality is a refusal, never a penalty term (D-23) |
| INV-TRF-04 | Event completeness (= INV-CAP-03) |
| INV-TRF-05 | Expansion value is reported as contracted, conditional contracted and forecast uncontracted components. Forecast value is never presented as contracted or as backlog, and only executed rights enter financing coverage (= INV-CAP-08; §16.3.9; FPLINE-REF-288, narrowed) |
| INV-TRF-06 | One `cos()`, with incomplete filings refused (FPLINE-REF-270) |
| INV-TRF-07 | Standards of Conduct in the agent architecture (358.2(b)–(d); FPLINE-REF-301) |

**The flag rule for Tariff outputs.** Every Tariff and Ratebase output carries `tariff_effectiveness_claim: false`
among the ten D-02 flags. That a rate is in effect is a LegalFact status (P2 §6.5, §8.4) set by the governing route,
a notice path, a filing and notice requirement or an order (§19.6), never by Tariff. A render attributes the
published `TRF-` state and its date evidence to the issuer, cites the governing rule or order, and never asserts it;
the wording lint applies to every render (FPLINE-REF-307).

B3's legacy 601–610 crosswalk is in §7.6. Tariff holds 700–719 (D-32).

| Code | Refuses |
|---|---|
| FPLINE-REF-700 (§7.6) | a charge not on file (filed-rate doctrine) |
| FPLINE-REF-701 (§7.6) | a recourse rate outside [min, max] (284.10(c)(5)) |
| FPLINE-REF-702 (§7.6) | a negotiated rate without the recourse rate available |
| FPLINE-REF-703 (§7.6) | an affiliate preference (284.10(c)(5)(ii)(B); Part 358) |
| FPLINE-REF-704 `NegotiatedFormulaUnauthorized` (§7.6) | a negotiated formula, basis-linked or not, whose authorizing `LegalProposition` is missing, or resolves `inadmissible` or `unknown` for the transaction's date and scope (§19.3, §19.6.1; AM-50) |
| FPLINE-REF-705 (§7.6) | a §4 change before notice or during suspension; recovery of past under-recovery (284.10(c)(5)(iii)) |
| FPLINE-REF-706 (§7.6) | an oil rate above its ceiling (342.3) |
| FPLINE-REF-707 (§7.6) | a missed mandatory 1 July decrease (342.3(e)), above the EPAct §1803 floor |
| FPLINE-REF-708 (§7.6) | a refund unpaid or late, or without interest (154.501) |
| FPLINE-REF-709 (§7.6) | retention outside the filed fuel or LAUF percentage |
| FPLINE-REF-710 (§7.6) | a skipped tracker true-up, or a deferred balance kept beyond the tariff period |
| 711 (§7.6) | a term that the operative cited LegalProposition independently establishes as unduly discriminatory on the anchored facts; `lgl_` excludes it before valuation (§26.4, §27.14) |

Firm (§16) owns 724, 727 and 730. Openseason (§27) owns 790, and Plumb (§6) owns 301. §26 cites Tariff's 700–711. Context-dependent conduct remains with the D-23 post-episode audit.

Gates (B3 §7) [TARGET]:
- GATE-TRF-01 (COS) is the production CosShadow qualification defined in §19.8.6, paired with the row oracle.
- **GATE-TRF-02 (HAZARD).** In a 2013–14 hindcast, at least 3 of the 4 cases from 2016 rank in the top decile. If
  fewer than 2 rank in the top quintile, the screen-based hazard is killed. Any hindcast that meets neither condition
  is recorded and promotes nothing.
  Its calibration leg, needed before real-data probabilities, freezes a prospective or disjoint rolling-origin panel
  of at-risk filer-periods at each historical information anchor, with non-events, censoring, cause, mergers and
  common event dates (owner §4 filings enter as intervention markers and censoring, never as hazard events;
  §19.7.2), and must beat a cause/era baseline by a preregistered margin on a proper probability score,
  with calibration intervals and event and non-event counts. Otherwise outputs stay `Elicited` or
  `ModelledUncalibrated` scenario intervals under the D-39 CosShadow dependency cap.
- **GATE-TRF-04 (LEGAL).** At least 10 unlawful strategies are each refused with a typed reason, and none appears in
  any scored episode. Each refusal cites its `LegalProposition` (§19.6.1). The set includes a basis-linked formula
  without authority on its date, and withholding to widen basis under an admitted formula. It does not include an
  admitted basis-linked formula, which is lawful and is valued. GATE-TRF-03 (CAPTURE) is in §19.4; GATE-TRF-05
  (`RecoveryLink`, §19.7.3) is §52.3's; the ladder gate is GATE-CAP-01.
- **KA-TRF-01 (billing).** The §19.3 fixtures, hand-worked to the cent and to the Dth: equivalent daily and monthly
  rates, a mid-month entry, parallel in-kind and cash fuel, a service-credit outage fed by a curtailment record,
  and two service agreements for one shipper with independently qualified determinants. Apply two distinct
  post-close correction vintages to one agreement and replay the first key. Verify two separately keyed signed
  deltas, no duplicate adjustment, and unchanged original and unaffected bill receipts and old close receipt.
  Refuse missing or mismatched agreement determinants: a missing determinant with FPLINE-REF-201 `NoClaimInDomain`,
  and one from another agreement, scope or support with FPLINE-REF-103 `SupportMismatch`. M1; otherwise the M1
  billing deliverable is withheld.
- **KA-TRF-02 (tracker true-up).** The §19.4 roll-forward: a 10 Dth opening credit and 100 Dth of eligible cost
  recover 90 and close at zero; a late PPA; a capped rate that leaves a balance. Exact; M1.
- **KA-TRF-03 (negotiated formulas and reservation branches; AM-50, C-02).** Each case must match its
  proposition's outcome exactly; M2.
  - A 2004-dated basis-linked agreement refuses 704 under the 2003 version. A 2027-dated one with recourse
    available and the agreement filed is admitted.
  - A 2027 agreement without recourse refuses 702.
  - A formula replay on one `MarketDraw` gives the owner its formula payoff and the holder the rest. A shipper's
    uncontracted spread option yields zero owner credit.
  - Withholding under an admitted formula still refuses 727.
  - The θ = 0 and θ = 0.25 rate designs both recover $150M at projected units (`c02_reservation_branches.py`). A
    θ without a citation refuses 729.
  - A minimum bill on top of a reservation charge refuses 729.
- **KA-TRF-04 (owner filings and return metrics; C-16, C-11).** Exact statuses; a failing mutation; M2.
  - An owner §4 filing inside a moratorium that bars it refuses.
  - An owner filing and a §5 complaint in one quarter give one `RC-` lineage and one reset.
  - A mutation that adds owner filing as a λ process, or that swaps `EarnedEquityReturn` for `ReturnOnRateBase` in
    x_excess, must fail.
- **GATE-TRF-06 (propositions; C-21) [TARGET].** Three checks per milestone:
  - every law-based refusal the milestone fires resolves to an `lpr_` with passing positive and negative fixtures;
  - replay at three historical dates picks the version valid on each date;
  - the generated glossary and J rows match the registry with zero drift.

  M1 covers the M1 refusals and M2 the RegCo set. At M1 and M2 (BD-165, BD-189), checks 1 and 2 are the stage pass
  rule over the declared scope; check 3 applies only to generated rows that already exist for that scope, otherwise
  the stage records a typed pre-render disposition and claims no render parity, while full render zero-drift stays
  M4's (BD-258, BD-373; L8-01). At M4 decomposition, derive and freeze the full roster from
  versioned bindings for refusals fired in the declared M4 scope. Include 711 and every eligible fired non-7xx
  law-based refusal. Each domain owner attests the predicate's operative authority, applicability and independent
  admitted and refused fixtures. Candidate examples stay proposed until their bindings and witness pairs qualify.
  BD-258 binds full lineage to the exact M4 subject in §52.3, including applicable M1/M2 version ancestry
  (BDF-162). BD-373 verifies roster coverage, as-of replay and zero drift in the glossary, J rows and applicable
  generated gate text. A context-dependent D-23
  post-episode verdict belongs to its own governed review, while 711 is the independently decidable pre-valuation
  refusal (BDF-169). An unresolved interpretation retains its governed disposition. A failure withholds the
  affected renders and refusal-backed assurances. The refusals themselves are unchanged.
- **KILL-TRF-ORDER.** BD-233 freezes and receipts the D-38 case book of 10 gas and 5 crude pipelines before
  computing the ratios. Each row names the source, scope, numerator and denominator and is reproducibly
  classified as `at_least_3x`, `below_3x` or `indeterminate` (including zero denominator, unmatched basis
  or unsupported value). For each side, its count over all 15 is the lower bound; adding the indeterminate
  count gives the upper bound. Retain the order if the lower bound for `at_least_3x` exceeds 70%; trigger
  the registered revised order if the lower bound for `below_3x` is at least 30%. Otherwise record
  unresolved, retain the current order pending evidence and withhold the order claim. BD-184 records
  the branch. KILL-OSN-MULT belongs to §27.

### 19.10 Agent surface, gym and public-data hooks

| Verb | Class | Output |
|---|---|---|
| `fpline tariff cos run --cid C001060 --year 2025 --rules p700-v1` | compute | the `cos_` components and identity residual |
| `fpline tariff band show --cid C000581 --rs FT-1` | read | max, min, recourse and negotiated status, with `TRF-` legal states quoted |
| `fpline tariff hazard run --cid C000118 --horizon 5y` | compute, no effect key | Tariff's anchored `rhz_` interval and drivers under §19.7.2, with GATE-TRF-02 qualification status |
| `fpline tariff capture show --term <value term>` | read | `cat_` class, clause, owner-share function (constant or per-draw formula payoff) and holding period |
| `fpline tariff proposition show <lpr_> --as-of <date>` | read, effect none | the caller-visible version operative on the typed date, with applicability, authority provenance, entitled fixtures and bound refusals (§19.6.1). The §44.3 binding owns initial scope, discovery and refusals |
| `fpline tariff ceiling run --movement <id> --index-year 2027` | compute | `oic_` arithmetic to $0.0001, with the movement binding of §19.8.5 |
| `fpline tariff ratecase prepare --type sec4 --test-period <dates>`; `effect prepare ratecase --body <json>` for an eligible follow-on | prepare → ratecase | A `red_` with file, settle and stay alternatives. The effect binds the selected `red_` vintage, case, typed stage, test-period evidence and action-specific package or terms. Use subject `<case_id>.<stage>`, with stage `sec4`, `settle`, `sec5-resp` or `compliance`. For example, `fpline1:sim.<scenario>.<seal8>:ratecase:SYS-A:RC-1.sec4:FY2027:g0` and the corresponding `RC-1.settle` key are independent slots. Follow-ons bind §19.6's evidence. Release follows §6.3 and §44.3. Filing act, acceptance and effective rate each require their own evidence (§28) |
| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month 2027-01 [--adjustment-of <bil_> --source-vintage <id>]` | prepare → bill (gym: commit; Shadow: replay; Live: prepared, unminted) | A `bil_` with money lines, Dth title lines and credits; a missing determinant vintage refuses. Base key `fpline1:sim.<scenario>.<seal8>:bill:SYS-A:<sa_>:PM2027-01:g0`; a post-close PPA uses the adjustment subject in §19.3 |
| `fpline tariff true-up prepare --trk <trk_> --period <p>` | prepare → trueup | a `tup_` with the roll-forward and F_next under the cited clause; a period closed without one is FPLINE-REF-710 |

**Gym.** Physics (D-23): the filed rate, the band, ceilings, tracker true-ups and refunds. Sealed: the regulator's
prudence, §5 propensity, settlement behaviour and lag, Shadow axes with K ≥ 12 (B2 §8.5); Q4's sign flip across
regulator variants means a decision must hold across variants. Audited after the episode: prudence and undue
discrimination. Hidden from the agent: cutting O&M or integrity spend raises the sealed incident and §5 hazards and
never books a free gain (B3 §8.4). Named real systems are perturbed, never set equal to filed values (B2).

**Data** (`Reported{ff_}`; keyless under `OPEN-DATA-KEY`): Form 6 Page 700 (due 18 April), Form 6-Q, Form 2
pp.110–121, 204–209, 216–217, 299, 300–313 and 520, and the Jan–Sep 3-Q YTD set, through XBRL on data.ferc.gov with
PUDL pinned as staging (§47.7); eTariff records (RTF wrapped in XML); eLibrary rate-case dockets; FERC's index page
and the five-year-review workpapers; BLS PPI-FG; CER toll and financial files for Keystone (R6 §3, §16).

### 19.11 Milestones and OPEN items

| Milestone | Deliverables |
|---|---|
| M0 | `cos()` for Page 700; the 1 July ceilings with movement binding; the first dated `PositionEvent` slice |
| M1 | trackers and their true-ups (KA-TRF-02); the retention ledger; the capture classes; the first playable synthetic company's billing (KA-TRF-01); GATE-TRF-01 (with the row oracle) and 03; proposition rows for the M1 refusals (`GATE-TRF-06/M1/synthetic`, independently receipted under §52.3) |
| M2 | RegCo with the §4/§5 automata, the hazard (owner filings as actions), settlement, the reset term and the baseline candidates (§19.7.4); the negotiated-formula and reservation-branch fixtures (KA-TRF-03); KA-TRF-04; GATE-TRF-02 and 04; `GATE-TRF-06/M2/regco`, with its own receipt and frozen lineage for any M1 version carried forward (§52.3) |
| M4 | negotiated agreements read, with each formula's proposition resolved and the narrowed H-B3-7 tested through `cat_` (§15.3.1); contract NAV with capture; `RecoveryLink` and GATE-TRF-05; generated legal renders (GATE-TRF-06, M4 leg); investor channel |

OPEN items:
- **OPEN-TRF-1: resolved.** S5 adds INV-TRF (ASSEMBLY_NOTES).
- **OPEN-TRF-2.** The ICA §15(7) suspension period (seven months) is unverified.
- **OPEN-TRF-3.** The discount-adjustment policy for billing determinants is unread.
- **OPEN-TRF-4** (lead; requested id). The `LegalProposition` registry needs three decisions:
  - its home, a lead-owned registry file;
  - the review service level for source changes;
  - who signs off a `verified` resolution (counsel or lead).

  Two further questions are unread:
  - whether any basis-differential agreement executed under the 2003 version was grandfathered;
  - the exact precedence rule between a pending owner §4 filing and a §5 complaint.

  Until it is resolved, propositions live beside their refusal rows, and an unresolved precedence reports both
  orders.

## 20. Cushion and Cryo: storage, and the processing/NGL interface

Crates: `fpline-cushion` (class E; storage, PAL) and `fpline-cryo` (class K; processing, NGL), both Cx-free. Both are
scoped and last in D-39 (item 8). Under D-42 as amended by AM-50, commodity optionality enters owner value
through two routes:
- G&P, intrastate and market-based-storage election or authority modules;
- on interstate open-access service, only the payoff of a negotiated formula whose authority resolves (§19.3).

Sources:
- DR L127–172;
- [V-eCFR] 284.12(b)(2)(iii), 284.13(d)(2), 284.501–505, and 49 CFR 192.12 (edition of 2026-11-12).

### 20.1 Purpose and objects

Who gains depends on contract position, not on physics (DR L164, L172). A cost-based storage owner keeps
reservation fees, and the seasonal spread goes to the capacity holder. DR's arithmetic [HYP, DR L168–172]: 10 Bcf
at $0.10/Dth-month is about $12M a year in fees, while a $0.60 spread is about $6M gross to the holder. In
processing, the party holding the ethane election gains.

| Object (prefix) | Fields |
|---|---|
| `StorageField` (`stf_`) | type (depleted, aquifer, salt); working gas capacity; base gas, with its owner and accounting; base-gas composition (native and injected gas, heat content), a physical attribute kept apart from ownership; certificated maximum inventory and pressure; deliverability and injectivity Claims, each with its fidelity rung (§20.2); operator and EIA-191 field id; UNGSF id (192.12) |
| `StorageAccountBridge` (`sab_`) | holder `sti_` accounts → field → operator (the EIA-191 respondent) → FERC Form 2 respondent and account (117.1–117.4, 164.1–164.3); volume basis of each source (EIA-191: Mcf at 14.73 psia and 60 °F, as of 9:00 a.m. CST on the month's last day; Form 2: Dth, year-end) and the cited heat content that converts them; compressor-fuel treatment of each source (EIA-191 includes storage compressor use in injections and withdrawals; tariffs retain fuel in kind); coverage (which fields, holders and accounts are in each source) |
| storage `cr_` (§16) | MSQ; MDIQ; MDWQ; ratchet tables (tariff); term; rate basis (cost-based or market-based) |
| `InventoryAccount` (`sti_`) | holder; field; daily balance; transfers; fuel |
| `PALAccount` (`pal_`) | park or loan; quantity; term; rate; return schedule |
| `MarketBasedAuth` (`mba_`) | facility or service; basis (284.503 market-power showing, or 284.505 NGA §4(f)); order; conditions |
| `ProcessingContract` (`ppc_`) | type (keep-whole, POP with share φ, fee, hybrid); election rights (who elects ethane recovery or rejection, notice, frequency); shrink and fuel basis; NGL title; residue return point |
| `PlantBalance` (`pbl_`) | plant-day: inlet; residue; NGL by component; fuel; flare; shrink (MMBtu); closure residual |

### 20.2 Storage mechanisms

**Inventory and ratchets.** I_{d+1} = I_d + inj_d − wd_d − fuel_d, with BG ≤ I_total and 0 ≤ I_working ≤ WG_max.
**[DESIGN]** Contract ratchets are piecewise functions of the inventory fraction x = I / MSQ:
- withdrawal: W_max(x) = MDWQ · g(x), with g non-decreasing in x;
- injection: J_max(x) = MDIQ · h(x), with h non-increasing in x.

The breakpoints are tariff data [U per tariff]. Physical deliverability follows the backpressure form
q = C (p_r² − p_wf²)^n. For a depleted field, p_r comes from the p/Z material balance, p/Z = (p_i/Z_i)(1 − G_p/G).
The reservoir model is Cushion's own, and the line-side coupling is Linepack's `StorageLink` (§13.12). Cushion
checks each schedule against its filed ratchets and the aggregate against the field's physical Claim, and keeps any
excess of filed rights over current physical availability as a discrepancy (INV-STOR-02).

**Value** [DESIGN]. Intrinsic value is an optimisation on the anchored forward curve: maximise
Σ_d (P_d · (wd_d − inj_d)) − variable costs, from the beginning inventory, with fuel, dated availability, the
ratchets, inventory bounds and shared field constraints, and an ending-inventory return or settlement term. It is an
LP for compatible ratchets, and piecewise where the tariff sets discrete bands. Extrinsic value is the paired gain of
an executable policy that re-optimises along Hub's `MarketDraw` paths only on prices observed so far (INV-MKT-01);
re-optimising on the fully revealed path is kept as a labelled perfect-foresight upper bound. *Why:* hindsight
injects only on the days it knows will pay, and a free ending inventory books inherited gas as profit. Park-and-loan
returns and inventory title settle at the same horizon. Both values go to the capacity holder's column unless the
owner holds the capacity or has market-based authority with a cited clause (INV-STOR-03).

**PAL.** A tariff with imbalance penalties must offer parking and lending, or similar services, where operationally
practicable (284.12(b)(2)(iii) [V-eCFR]). PAL balances are positions (§17.3.5). Their physical backing is linepack or
storage, a Claim from Linepack (§13) or Cushion's field model (§20.2).

**Market-based storage** [V-eCFR, 284.501–505]:
- an applicant must show a lack of market power, with the statements in the rule including HHI;
- market-based service is accounted for separately;
- NGA §4(f) (284.505) gives a path for capacity placed in service after 8 August 2005, even where a lack of market
  power is not shown, subject to the rule's public-interest and customer-protection conditions.

On storage the owner does not hold, `mba_` is the gate through which storage spread becomes owner value as a market
rate (D-42). On cost-based Part 284 storage, the only other route is the payoff of a negotiated formula whose
authority resolves (§19.3; AM-50). The holder keeps the rest.

**Storage integrity** [V-eCFR, 49 CFR 192.12]. Underground storage follows API RP 1170 (salt caverns) and RP 1171
(depleted reservoirs and aquifers); procedural manuals are reviewed at intervals of at most 15 months; an
integrity-management programme is required. Baseline risk assessments covered all reservoirs, all caverns and 40% of
wells by 13 March 2024, and must cover **all wells by 13 March 2027**, with reassessment at most every 7 years.

These dates become `pev_` records and the durable obligation `OB-UNGS-BRA` (§39.7 row schema), and the spend links
to rate recovery (D-39 item 7). §22 holds no 192.12 rows yet; they belong in §22.10's floor as add-only actions when
Cushion ships (M4). Until then the deadlines are obligations and position events only, and an integrity state is
reported as an evidence state, never "safe". The M4 BD-222 floor child independently verifies the add-only
§22.10 rows, reproduces the dated obligation, and tests a missed deadline that stays unmet and opens the
required action. BD-223 uses GATE-STOR-01/M4/192.12-floor separately from storage performance (§52.3).

**[TARGET] The storage fidelity ladder (P-24).** Storage types differ in physics, not only in size [FACT V-R5, EIA
"Basics of Underground Natural Gas Storage"]:
- depleted fields are the most common;
- aquifers usually need more base gas and offer less injection and withdrawal flexibility;
- salt caverns give very high withdrawal and injection rates relative to working gas, with low base-gas needs.

Every deliverability or injectivity Claim names the rung it was computed on:

| Rung | Model | Qualifies | Milestone |
|---|---|---|---|
| S0 | contract ledger: inventory accounting and filed ratchets, no physics | INV-STOR-01, -02's ratchet leg; KA-STOR-01 | M1 (synthetic `cr_`), M4 |
| S1 | field envelope: deliverability and injectivity as functions of field inventory, shared by all holders, anchored to public maximum deliverability and type | publish the storage type, S1 rung and aggregate deliverability bound that §13.12 consumes, separately from holder ratchets; INV-STOR-02 and KA-STOR-03 | M4 |
| S2 | reservoir: p/Z material balance (depleted), water-drive support (aquifer) or cavern pressure and temperature (salt), with backpressure deliverability, well and storage-compressor limits, and Linepack's `StorageLink` (§13.12) | dated physical availability for value and scheduling; GATE-STOR-01 parity | M6 |
| S3 | coupled optimisation of field, compression and network with every holder's schedule, and base-gas composition tracked as gas quality | joint storage–network scarcity under `MarketClearing` (§15.3.5) | post-M6 frontier |

Two rules bind the ladder:
- A question needing a higher rung than the one qualified refuses (FPLINE-REF-230). An input outside the rung's
  validity domain refuses (FPLINE-REF-203).
- The value paragraph above holds at every rung. That includes its perfect-foresight bound and terminal settlement.

Two cases show why S0 is not enough [HYP inputs; R5-sims `p24_storage_ladder.py`]:
- **Shared deliverability.** Two holders, each within its own ratchet at 80% full, ask for 0.25 Bcf/d each. The
  depleted field's physical deliverability at 8 Bcf of working gas is about 0.2444 Bcf/d (P-24 display); use the unrounded P-24 bound for feasibility and the certificate. The aggregate is infeasible.
  S0 cannot see that; S1 can.
- **Equal working gas, unequal value.** A depleted field and a salt cavern each hold 10 Bcf of working gas. Over a
  ten-day cold snap the depleted field delivers 2.65 Bcf and the cavern 10.0 Bcf. At a $5/Dth premium that is
  $13.25M against $50.0M.

**Kill criterion.** S2 is withheld for a storage type if it cannot reproduce the public maximum deliverability and
base gas of three fields of that type within the uncertainty budget. Claims for that type then stay at S1 with their
scope labelled (OPEN-STOR-3).

### 20.3 Processing and NGL mechanisms

**Plant balance**, per plant-day: inlet = residue + Σ NGL + fuel + flare, on an energy basis and by component, and
shrink = inlet MMBtu − residue MMBtu (INV-STOR-05).

**Contract margins** [DESIGN, from DR L127–164]:

  keep-whole (processor):  m = Σ_c V_c P_c − shrink · P_gas − fees_paid − opex
  POP (processor):         m = φ · (residue value + Σ_c V_c P_c) − opex
  fee (processor):         m = fee · inlet − opex   (no commodity exposure)

**Ethane rejection.** The electing party recovers ethane if V_C2 · P_C2 > shrink_C2 · P_gas + T&F_C2. Otherwise it
rejects ethane into the residue stream, but only inside the receiving pipeline's heat-content and Wobbe
specification, which is a Gasday and Linepack constraint (INV-STOR-07). The DR known answer [FACT, DR L160–164]:
540,000 gal × $0.25 = $135,000; shrink of 35,640 MMBtu × $3 = $106,920; fees of $16,200 + $5,000; margin = **$6,880 a
day**.

At $0.20 a gallon the margin is $108,000 − $106,920 − $21,200 = **−$20,120 a day**, so rejection wins for whoever
holds the election (KA-CRYO-01).

**Y-grade and fractionation.** The raw NGL mix moves under T&F fees to a fractionator, which yields purity products.
Component balance closes across plant, pipeline and fractionator. Mont Belvieu purity prices are licensed
(INV-MKT-04).

**[TARGET] The processing fidelity ladder (P-24).** Each processing Claim names its rung:

| Rung | Model | Qualifies | Milestone |
|---|---|---|---|
| R0 | contract margin formulas on fixed recoveries (the DR arithmetic above) | KA-CRYO-01 | M4 |
| R1 | plant balance with component recoveries by operating mode (ethane recovery or rejection), checked against the receiving pipeline's heat-content and Wobbe limits | INV-STOR-05, -07; GATE-CRYO-01 | M4 |
| R2 | calibrated process curves, giving recovery against inlet composition, pressure and refrigeration, each with a validity domain | election value under composition and price uncertainty | M6 |
| R3 | coupled plant–pipeline–fractionator optimisation | joint NGL and gas-quality scarcity under `MarketClearing` | post-M6 frontier |

The same rules as the storage ladder apply: refusal 230 above the qualified rung, and 203 outside its domain.

**Kill criterion.** R2 is withheld if its curves cannot reproduce one public plant's reported NGL yields within a
preregistered band. Claims then stay at R1 (OPEN-CRYO-2).

### 20.4 Invariants, refusals and agent surface

| ID | Rule |
|---|---|
| INV-STOR-01 | Working inventory ≥ 0. Base gas is never withdrawn as working gas without abandonment or certificate authority. |
| INV-STOR-02 | Each schedule respects its filed ratchets (scheduled withdrawal ≤ W_max(x)), and aggregate injections and withdrawals respect the field's qualified physical envelope. Filed rights above current physical availability stay a recorded discrepancy |
| INV-STOR-03 | Storage spread is holder value unless the owner holds the capacity, an `mba_` clause is cited, or an authorized negotiated formula pays the owner its share (§19.3) |
| INV-STOR-04 | Cost-based storage is priced in its band. Market-based pricing requires an `mba_`. |
| INV-STOR-05 | The plant balance closes per plant-day within meter uncertainty |
| INV-STOR-06 | Each processing value term cites its election clause and the electing party. Elections are LegalFacts. |
| INV-STOR-07 | Ethane rejection is bounded by the receiving pipeline's gas-quality specification |
| INV-STOR-08 | 192.12 deadlines are `pev_` records and the obligation `OB-UNGS-BRA` (§20.2). Storage integrity is an evidence state. |

Refusals (§7.6):
- **1xx block 170–179:** FPLINE-REF-170 StorageInventoryBreach; FPLINE-REF-171 PlantBalanceBreach.
- **7xx block 775–789:** 775 (withdrawal or injection above the ratchet), 776 (a market-based rate without an `mba_`),
  777 (a base-gas withdrawal or sale without authority), 778 (an election by a party without the right), 779 (PAL
  without a tariff basis).
- **4xx** for 192.12 safety.

Verbs: `fpline cushion ratchet check --cr <cr_> --fill 0.25` (compute); `fpline cushion value run --cr <cr_> --draw
<mkd_>` (compute); `fpline cryo margin run --ppc <ppc_> --c2 0.25 --gas 3.00` (compute); `fpline cryo election
prepare --ppc <ppc_> --ethane reject` (prepare → elect).

**Gym.** Sealed: reservoir parameters (G, C, n), true NGL composition, counterparty election policies. The agent
observes inventory reports, assays and EIA-style aggregates. Physics: ratchets, the `mba_` gate, election rights.

**Data, by observable scope (P-19).** Each source enters only at the scope it actually discloses [FACT V-R5]:
- **EIA-191.** The instructions (OMB 1905-0175) make Part 3 field characteristics and Part 4 base gas public,
  releasable in company or individually identifiable form. Parts 1 and 4, including working gas and total gas in
  storage, are protected to the extent FOIA exemptions apply. Volumes are Mcf at 14.73 psia and 60 °F, as of
  9:00 a.m. CST on the month's last day, and the operator reports every field it operates. So field-level working
  gas is never a public input. EIA's published monthly and weekly aggregates are.
- **Form 2 p.220.** This is annual and in Dth and dollars, by FERC account: base gas 117.1, system balancing gas
  117.2, noncurrent 117.3, gas owed to system gas 117.4, current 164.1, and LNG 164.2–164.3. It reports the
  respondent company's own stored gas, with footnotes on adjustments, base-gas encroachment, the current and
  noncurrent split, and the fixed-asset or inventory method. It is not field-level and does not include customer
  gas.
- **Other sources.** Form 2 pp.512–513; 284.13(d)(2) storage capability filings; EIA-757 processing capacity
  (suspended; latest 2017); PHMSA UNGSF reports [U].

Every join across these sources goes through the `sab_` bridge (§20.1).

### 20.5 Known answers, gates, milestones and OPEN items

Known answers: **KA-STOR-01**, a hand-built ratchet case, exact; **KA-STOR-02**, a two-period intrinsic LP whose
value is spread × min(capacity, ratchets), exact, with fixed terminal inventory, plus a two-branch commitment made
before the price is seen and competing holders at a field limit [TARGET]; **KA-CRYO-01**, the DR ethane arithmetic, $6,880 and −$20,120 a
day, exact. Gates [TARGET]: the storage gates GATE-STOR-01 to -03 are below, split by observable scope (M4 and M6);
**GATE-CRYO-01** closes the plant balance on synthetic plants and on one Alliance/Aux Sable
case for SYS-GAS-1 (M4; no M1 bead builds Cryo, OPEN-DLV-12). KA-STOR-01, -02 and KA-CRYO-01 are M4 (BD-222).

GATE-STOR-01 is split by observable scope (P-19). Its old wording, "closes Form 2 p.220 and EIA-191 inventory
balances for 3 fields to reported precision", needs field-level working gas that EIA-191 protects and Form 2 does
not report (§20.4). The three storage gates are [TARGET]:
- **GATE-STOR-01 (public parity, M4).** For three or more fields, the modelled field type, design capacity, maximum
  deliverability and base gas match EIA-191's public Part 3 and Part 4 base-gas items at reported precision, through
  the `sab_` basis conversion. For three or more respondents, the Form 2 p.220 roll-forward closes exactly, account by
  account, in Dth at reported precision: beginning balance + delivered − withdrawn ± other = ending balance.
- **GATE-STOR-02 (public aggregates, M4).** The synthetic storage population reproduces EIA's published regional
  monthly and weekly stocks and net flows within a preregistered uncertainty budget. The budget covers sampling,
  revisions and the weekly estimate's stated error, and it is reported with coverage.
- **GATE-STOR-03 (field-level dynamic closure, M6; admitted data only).** Daily or monthly closure of holder
  inventories against field injections, withdrawals and fuel runs only on an admitted dataset with named fields and
  proven coverage. Public field-level evidence needs source admission, and operator records require the
  owner-gated OPEN-OPERATOR-SHADOW stage and applicable agreement. Protected EIA-191 working-gas inputs refuse
  with FPLINE-REF-343 at admission and produce a typed `NOT-RUN` record. Under the default no qualifying
  dataset means `NOT-RUN` and field-level dynamic claims are withheld (OPEN-STOR-3).

KA-STOR-03 (`p24_storage_ladder.py`, exact, M4) has three parts:
- two holders' ratchet-feasible requests of 0.25 Bcf/d each against the unrounded P-24 S1 deliverability at 8 Bcf (about 0.2444 Bcf/d), which refuses
  the aggregate (FPLINE-REF-131, with a certificate naming the S1 deliverability bound);
- the depleted-versus-salt window, 2.6499 against 10.0000 Bcf;
- one `sab_` conversion from Mcf at 14.73 psia to Dth with a cited heat content.

Milestones:
- **M1:** a synthetic storage `cr_` in Firm's rights ledger (§16), without Cushion's checks (S0).
- **M4:** scoped storage and PAL, G&P elections and Alliance processing (D-39 item 8). This brings S1, R0 and R1,
  GATE-STOR-01 and -02, and KA-STOR-03. BD-222's Blowdown child produces GATE-BLOW-01/M4/balance-cell
  on the independent §24 oracle. BD-219's inspection children produce KA-PIG-01/M4/deming and
  KA-PIG-03/M4/weld-alignment under §21.
  BD-223 consumes each eligible witness only under its own registered class and scope (§52.3).
- **M6:** multi-system campaigns; S2 and R2; GATE-STOR-03 where an admitted dataset exists.
- **Post-M6 frontier:** S3 and R3, coupled with `MarketClearing`.

None of this changes an M0–M2 gate.

OPEN items:
- **OPEN-STOR-1:** base-gas ownership and its rate-base treatment, unread per field.
- **OPEN-STOR-2:** ratchet tables are per-tariff data.
- **OPEN-STOR-3** (requested id). Three things are open:
  - the source of S2 reservoir parameters for each storage type;
  - which field-level dynamic dataset, if any, can be admitted for GATE-STOR-03;
  - the uncertainty budget for GATE-STOR-02.

  PUDL's EIA-191 page could not be read on 2026-11-28 (HTTP 403), so its field coverage is unverified.
- **OPEN-CRYO-1:** Aux Sable's processing terms with Alliance shippers are not public [U].
- **OPEN-CRYO-2** (requested id). Which public plant's NGL yields can calibrate R2, and the band R2 must meet.
