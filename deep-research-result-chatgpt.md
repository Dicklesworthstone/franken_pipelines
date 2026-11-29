# U.S. Oil & Natural Gas Midstream Acquisition, Operations, Financial, Regulatory, Data & AI Optimization Reference Manual

**Research cutoff: November 26, 2026. Geographic scope: United States, with Canadian and Mexican interfaces where they change U.S. asset economics. Currency: USD.** This report treats the uploaded specification as the controlling research brief and addresses its full twenty-five-section scope and ten required final deliverables. fileciteturn0file0

## Executive overview

The economically correct way to think about “midstream” is not as one industry but as a portfolio of local infrastructure monopolies, quasi-utilities, logistics businesses, commodity-conversion businesses, and contract-rights businesses connected by the same hydrocarbons. The most important underwriting question is therefore not “how many miles of pipe?” or “how much capacity?” but **what scarce physical capability and contractual right is being sold, to whom, at what point in the chain, with what alternative routes, and who keeps the incremental value when operations improve?**

As of the cutoff, U.S. hydrocarbon production remains exceptionally high: EIA’s November 2026 outlook puts 2026 U.S. crude production around 13.86 million b/d and dry natural-gas production around 113 Bcf/d, with 2027 forecasts higher at roughly 14.30 million b/d and 117.6 Bcf/d, respectively. Appalachia, Permian and Haynesville together produced about 67% of U.S. marketed gas in 2025; U.S. LNG exports averaged about 17.4 Bcf/d in the first half of 2026, 23% above the comparable 2025 period. These volumes are the physical substrate supporting gathering, treating, processing, long-haul transportation, storage, NGL fractionation and export infrastructure. citeturn409898search50turn409898search7turn409898search18

The industry's defining structural change over the last 10–20 years has been the shale-induced relocation and concentration of production, followed by repeated waves of infrastructure build-out and consolidation. The newest phase is increasingly about **integrating formerly standalone assets into basin-to-demand networks**, monetizing existing rights-of-way and interconnections, debottlenecking instead of building greenfield assets, and connecting Permian/Haynesville/Appalachian supply to Gulf Coast LNG, petrochemical and export demand. EIA reports that 6.3 Bcf/d of interstate and intrastate gas-pipeline capacity entered service during 2025 and tracks 44.9 Bcf/d of projects planned for 2026–27, while warning that announced project databases do not determine whether or when individual projects will actually be completed. citeturn409898search8turn409898search6turn409898search27

The operating scale is substantial. Enterprise reports more than 50,000 pipeline miles, more than 300 million barrels of liquids/petrochemical storage and about 14 Bcf of natural-gas storage. Energy Transfer reports roughly 140,000 pipeline miles across 44 states. Kinder Morgan reports roughly 78,000 pipeline miles, more than 130 terminals and over 700 Bcf of working gas-storage capacity. Williams reports more than 32,000 pipeline miles, 35 processing facilities, nine fractionators and 423 Bcf of natural-gas storage. MPLX reports about 9.4 Bcf/d of gathering capacity, 11.2 Bcf/d of processing capacity and 819 Mb/d of fractionation/de-ethanization capacity. These figures are **not additive measures of market size** because the same molecule can traverse several assets and capacities are reported at different ownership and utilization bases. citeturn818802search0turn818802search3turn818802search7turn155511search29turn155511search4

For acquisition underwriting, six principles dominate:

| Principle | Acquisition implication |
|---|---|
| **Contract rights are often more valuable than steel.** | Reconstruct every material service agreement, dedication, rate schedule, MDQ/MVC, renewal, credit package and termination right. |
| **Capacity is not a single number.** | Separate nameplate, hydraulic, certificated, contracted, available, firm, interruptible, location-specific and actually usable capacity. |
| **Volume is not demand.** | Forecast producer drilling, decline, well connectivity and downstream takeaway together; unused theoretical capacity creates no revenue. |
| **Fee-based is not risk-free.** | Residual risk can reside in fuel, shrink, power, commodity retainage, volumetric exposure, customer credit, renewals, outages and unreimbursed capex. |
| **Maintenance capital can be economically larger than reported maintenance capex.** | Normalize integrity work, compression replacement, plant turnarounds, obsolete controls, base-gas requirements and deferred remediation. |
| **Network synergies must be physically and contractually realizable.** | A map connection has no value if pressure, quality, flow direction, rights, tariff terms or customer nominations prevent use. |

The valuation hierarchy should start with **asset-level unlevered cash flow and contract-by-contract NAV**, then reconcile to transaction multiples and replacement economics. EBITDA multiples are useful only after adjusting for growth capex, maintenance intensity, contract duration, reserve life, customer credit, tax basis, JV ownership, capitalized integrity liabilities and commodity exposure. Recent transactions make this explicit: ONEOK’s 2026 $4.425 billion Brazos Midland acquisition was announced at about 7.5× forecast 2027 EBITDA including stated synergies and about 6.0× 2028 EBITDA; MPLX paid $2.375 billion for Northwind at about 7× forecast 2027 EBITDA inclusive of the expansion program; Targa’s $3.55 billion Lucid deal was announced around 7.5× 2023E EBITDA; Kinder Morgan’s Stagecoach deal was roughly 10× 2020 EBITDA before synergies. Those are different businesses with different capex and contract profiles, so the headline multiples are not interchangeable. citeturn535971search6turn535971search4turn475854search0turn204101search0

The strongest near-term AI/software opportunities are generally less glamorous than autonomous control: **measurement reconciliation, compressor/pump energy optimization, predictive maintenance, contract-billing leakage, nomination and scheduling optimization, capital prioritization, document/permit intelligence, and emissions reconciliation**. Their economics are attractive because they can produce measurable savings or revenue capture without assuming nonexistent demand. Closed-loop AI should remain behind existing process-safety and protection systems; NIST’s OT guidance emphasizes the distinctive availability, safety and deterministic-operating requirements of industrial control systems, while its Cybersecurity Framework 2.0 provides the enterprise risk-management structure around them. citeturn495416search0turn495416search12

## Industry mechanics, physical value chain, geography, participants and contracts

**Commodity taxonomy.** Crude oil is a broad liquid hydrocarbon stream delivered in grades defined by density/API gravity, sulfur and other properties. Condensate is a light hydrocarbon liquid that condenses from gas production streams. “Wet” natural gas contains sufficient heavier hydrocarbons to justify liquids recovery; residue or “dry” gas is the methane-rich stream leaving processing. Mixed NGLs, commonly called Y-grade, contain recoverable ethane, propane, normal butane, isobutane and natural gasoline; fractionation separates that mix into purity products. LPG generally refers commercially to propane/butane products stored and transported as pressurized liquids. LNG is natural gas cooled into a cryogenic liquid for transport; it is not an NGL.

```mermaid
flowchart LR
    W[Wellhead] --> S[Separation / field treating]
    S --> O[Crude / condensate gathering]
    S --> G[Gas gathering]
    G --> C[Compression / dehydration / acid-gas treating]
    C --> P[Cryogenic or refrigeration processing]
    P --> R[Residue gas]
    P --> Y[Y-grade NGL]
    R --> T[Transmission / intrastate pipelines]
    T --> U[Utilities / power]
    T --> L[LNG feedgas]
    T --> I[Industrial users]
    Y --> N[NGL pipeline / storage]
    N --> F[Fractionation]
    F --> E[Ethane -> petrochemicals/export]
    F --> PR[Propane/butane -> LPG/export]
    F --> NG[Natural gasoline -> refining/blending]
    O --> OP[Crude pipeline / terminal]
    OP --> RF[Refinery]
    OP --> EX[Crude export]
    RF --> RP[Refined-products pipeline / terminal]
    RP --> MK[Retail / aviation / industrial / export]
```

For an associated-gas oil well, crude and gas diverge almost immediately: oil may enter local gathering and a trunk pipeline while associated gas needs compression, treating and often cryogenic processing before residue gas can reach a transmission network and Y-grade can reach a fractionator. A dry-gas well may skip NGL recovery or use limited dew-point control before transmission, then serve a power plant, LDC, industrial load or LNG terminal. A liquids-rich Marcellus or Permian gas stream may create four simultaneous commercial products—residue gas, ethane, heavier NGLs and condensate—with economics that depend on downstream capacity and product pricing.

The boundary between **upstream and midstream is contractual and regulatory as well as physical**. A producer may own a gathering system; a midstream company may own wellsite compression; a refinery may own captive pipelines; a marketer may own no physical infrastructure but hold the firm transportation rights that create the economic option. FERC’s jurisdiction applies to interstate natural-gas transportation and certificates under the Natural Gas Act, while intrastate systems can fall under state jurisdiction or limited FERC jurisdiction under NGPA §311. FERC itself does not regulate pipeline safety; that role sits primarily with PHMSA and certified state programs. citeturn495416search2turn495416search3turn495416search19

The role separation is fundamental:

```mermaid
flowchart TB
    A[Asset owner] -->|capital / residual value| X[Physical asset]
    O[Operator] -->|dispatch, maintenance, integrity| X
    S[Shipper / capacity holder] -->|nomination, reservation payment| X
    C[Commodity owner] -->|title to gas/oil/NGL| S
    M[Marketer / asset manager] -->|optimizes capacity & commodity| S
    X --> D[Delivery point]
    D --> B[Buyer / end user]
    R[Regulator] -->|rates / certificates / safety / permits| X
```

A single Enterprise, Energy Transfer, ONEOK or Kinder Morgan affiliate can occupy several boxes, but acquisition diligence should never assume that ownership, operatorship, commodity title and capacity rights coincide. Joint ventures and undivided interests further separate economic ownership from operational control. Equity-method accounting can also cause public reporting to show only an investor’s share of earnings even when marketing materials describe gross facility capacity.

**The recurring economic question by asset class is:**

| Asset/activity | Physical service | Typical commodity owner | Operational decision owner | Who normally pays | Primary fee/value driver | Who captures improvement? | Typical failure mode |
|---|---|---|---|---|---|---|---|
| Gas gathering | Moves low-pressure field gas to plant/transmission | Producer until title transfer | Gatherer/controller | Producer or marketer | $/Mcf; dedication/MVC | Gatherer if volume-based; producer may capture lower backpressure | Declining wells; compression bottleneck |
| Compression | Raises pressure | Producer/customer | Compressor operator | Producer/gatherer | $/hp-month, $/Mcf or embedded | Contract-dependent | Engine downtime, fuel/power |
| Treating | Removes CO₂/H₂S/water/contaminants | Producer/customer | Plant operator | Producer/processor | $/Mcf, contaminant surcharge | Processor if fixed fee and efficient | Feed exceeds design |
| Processing | Separates residue gas and NGLs | Depends on POP/POL/keep-whole | Processor, subject to contract elections | Producer or commodity split | Fee + retained commodities | Depends on contract | Poor recovery, NGL constraint |
| Fractionation | Separates Y-grade into purity products | Customer or fractionator | Fractionator | NGL owner/shipper | $/gal or $/bbl | Fractionator if fee-based | Tower/refrigeration bottleneck |
| Gas transmission | Moves gas between receipt/delivery points | Shipper | Pipeline controller; shipper nominates | Firm/IT shipper | Reservation + usage tariff | Pipeline for efficiency; capacity holder often captures basis | Wrong-path capacity, congestion |
| Liquids pipeline | Batch or segregated liquid transportation | Shipper | Pipeline scheduler | Shipper | $/bbl tariff | Depends on contract/tariff | Quality/interface/capacity |
| Storage | Time-shifts commodity | Usually storage customer | Storage operator; customer nominates | Capacity holder | Reservation, injection/withdrawal, cycling | Customer often captures commodity spread | Deliverability/ratchet limitations |
| Terminal | Tanks, racks, docks, blending/transfers | Customer or marketer | Terminal operator | Throughput/storage customer | $/bbl + ancillary fees | Operator if utilization/ancillaries rise | Tank/berth/rack bottleneck |
| Export terminal | Coordinates product storage and vessel loading | Shipper/trader | Terminal/marine operator | Exporter/shipper | reservation + throughput | Depends on dock rights | Draft/weather/demurrage |

**Network integration matters when it creates optionality rather than merely size.** A gathering plant connected to two residue outlets and two NGL pipelines can preserve producer service during a downstream outage and can route production to a stronger basis. A fractionator next to storage and export docks can trade inventory timing and improve berth utilization. By contrast, acquiring geographically unrelated regulated gas pipelines may diversify cash flow without producing physical integration benefits. ONEOK’s acquisitions illustrate the distinction: Magellan added refined-products and crude infrastructure, EnLink expanded G&P/Louisiana connectivity, and the 2026 Brazos Midland deal added an upstream gas-processing position that ONEOK explicitly linked to its West Texas NGL and fractionation system. ONEOK completed the EnLink combination in January 2025 and the Brazos Midland acquisition on October 6, 2026. citeturn314456search0turn535971search3turn535971search1

**Participant map.** The large-company starting set in the brief spans different economic models rather than direct substitutes. Enterprise is unusually integrated across NGLs, petrochemicals, crude, products and exports; Energy Transfer combines G&P, interstate/intrastate gas, crude/NGL/products and terminals; Kinder Morgan is especially important in interstate gas transmission/storage and terminals; Williams is gas-centric; ONEOK now spans NGLs, gas G&P, gas pipelines, refined products and crude; MPLX combines logistics with G&P; Plains remains liquids-focused; Targa is heavily Permian/Gulf Coast G&P/NGL; Western and Antero Midstream are producer-linked G&P models; DT Midstream is gas-infrastructure oriented. Current filings and transaction records should replace historical ownership assumptions. citeturn818802search1turn818802search4turn155511search0turn155511search2turn949051search21

The “smaller/private” universe turns over rapidly. Tallgrass remains a Blackstone-backed infrastructure platform with more than 10,000 miles of multi-commodity pipelines; Boardwalk is 100%-owned through Loews; Kinetik is a public Permian gathering/processing/water/transport platform; AIMCo reported an 87% ownership interest in Howard Energy Partners. Several companies that would appear on an older private-operator list are no longer independent assets: ONEOK acquired EnLink and Medallion; Kinder Morgan bought Outrigger; MPLX bought Northwind; Targa bought Lucid; and in 2026 the two major Brazos platforms went to ONEOK and Western Midstream. This is exactly why acquisition screens must resolve ownership at the asset/subsidiary level rather than rely on stale corporate lists. citeturn168968search1turn168968search2turn168968search4turn168968search5turn475854search2turn535971search4turn168968search8turn575186search0

**Regional economics.**

| Region | Physical/commercial character | Key constraints and destinations | Acquisition emphasis |
|---|---|---|---|
| Permian Midland | Oil-led drilling with associated gas/NGL growth | Gas processing, residue takeaway, NGL takeaway/fractionation, Gulf Coast connectivity | Well inventory, GOR evolution, pressure, plant/NGL outlet redundancy |
| Permian Delaware | Rich gas, sour-gas pockets, large water burden | Treating/AGI, gas/NGL takeaway, water handling | H₂S/CO₂ design, AGI permits, customer concentration |
| Appalachia | Very large dry/rich gas resource | Pipeline takeaway to Northeast/Midwest/Gulf; ethane outlets | Firm transport rights, renewal risk, producer inventory |
| Haynesville | Dry gas, LNG-oriented demand pull | Gulf Coast pipeline capacity, high-pressure/high-rate wells | LNG-feedgas linkage, drilling economics, firm demand |
| Eagle Ford | Oil, condensate and rich gas | Corpus/Agua Dulce/Gulf export connectivity | Decline, spare G&P capacity, condensate logistics |
| Bakken | Oil-led, associated gas | Gas capture, long-distance crude routes, winter operation | Gas capture, trucking alternatives, weather |
| DJ/Rockies | Oil/gas with terrain and regulatory complexity | Rockies gas corridors and crude takeaway | State permitting, customer drilling plans |
| Anadarko/Mid-Continent | Mature/mixed production | Legacy processing and transmission | Decline versus low replacement-cost infrastructure |
| Offshore Gulf | Centralized platforms and long-lived transmission | Hurricanes, subsea/offshore interfaces, Gulf Coast | Integrity, storm exposure, abandonment |
| Alaska | Long-distance, remote, very different scale economics | TAPS, constrained local markets, extreme logistics | Treat separately; conventional lower-48 comps mislead |

EIA’s 2025 production data show why basin concentration matters: Appalachia, Permian and Haynesville dominate current marketed-gas supply. The resulting concentration makes downstream processing, electricity supply, NGL outlets and major trunk lines common-mode risks even when a company reports hundreds of individual assets. citeturn409898search7

Important gas/liquids pricing nodes include Henry Hub, Waha, Katy, Agua Dulce, Carthage, Cushing, Midland, Houston, Corpus Christi, Nederland, Mont Belvieu and Conway. Their economics arise from **location-specific deliverability and rights**, not geographic proximity alone. A nearby interconnect can be commercially useless if the customer lacks a primary/secondary right, if pressure is wrong, if the pipe flows the wrong direction, if gas quality is incompatible, or if downstream capacity is fully subscribed.

**Customers and purchasing.** Producers choose G&P providers based on netback, gathering pressure, reliability, recovery, capital responsiveness and downstream optionality. Utilities and power plants value firm deliverability and peak reliability. LNG facilities need high-volume, high-reliability feedgas and often multiple upstream connections. Refineries and petrochemical plants care about product quality, custody-transfer reliability and alternative supply paths. A shipper can pay the transport tariff even though the economic cost ultimately appears in a producer netback or delivered downstream price.

Project sales can move through negotiated precedent agreements, open seasons, acreage dedications, RFPs, interconnection studies and anchor commitments. In a greenfield gathering development, the economically decisive commitment may be acreage rather than fixed volume; in a transmission project, binding precedent agreements for firm MDQ can underpin financing. A dedication does **not** guarantee production: it merely captures specified production if the producer actually drills and if the acreage remains covered under the contract.

**Gas transportation mechanics.** FERC’s Order No. 636 framework unbundled interstate transportation and storage and established capacity release. Firm shippers generally pay reservation charges for contractual capacity and usage charges when transporting; interruptible service is subordinate to firm rights. Firm capacity holders can release unused capacity into the secondary market, and primary receipt/delivery points define the guaranteed firm path under the particular tariff/service agreement. FERC incorporates NAESB business-practice standards for nomination and electronic communications. citeturn495416search15turn495416search1turn495416search46turn495416search27

A gas shipment therefore travels through four different ledgers: the shipper **nominates**, the pipeline **schedules**, meters measure **physical flow**, and allocation/settlement determines the customer’s final **allocated quantity**. Those values need not match. Operational flow orders, imbalance tolerances, fuel retainage, cash-outs and curtailment priorities can make apparently cheap interruptible capacity economically dangerous during peak demand.

**Contract taxonomy.**

| Structure | What it protects | What remains exposed |
|---|---|---|
| Volumetric fee | Rate per physical unit | Volume and renewal |
| Acreage dedication | Exclusive capture of qualifying production | Whether producer drills; well productivity |
| MVC | Minimum measured/credited volume | Credit, makeup rights, expiration, post-MVC volume |
| Minimum revenue commitment | Revenue floor | Credit and post-commitment repricing |
| Take-or-pay | Payment obligation independent of take, subject to terms | Credit, contract defenses, makeup rights |
| Ship-or-pay | Transportation revenue for reserved capacity | Renewal and counterparty credit |
| Firm reservation | Availability of specified capacity | Often usage revenue; renewal |
| POP | Processor receives % of proceeds | Gas/NGL commodity prices and recovery |
| POL | Processor receives % of liquids | NGL price and recovery |
| Keep-whole | Processor replaces gas energy removed as NGLs | NGL/gas ratio—often substantial exposure |
| Tolling | Customer retains commodity exposure; operator earns service fee | Utilization, service performance, costs not passed through |
| Market-based storage | Capacity priced by negotiated market conditions | Renewal, market power/rate authority constraints |

Contract diligence must reconstruct ramp schedules, deficiency payment timing, makeup rights, credit support, termination, force majeure, change-in-law, power/fuel reimbursement, pressure specifications, measurement hierarchy and assignment/change-of-control provisions. Accounting cash receipts can diverge materially from GAAP revenue if payments create contract liabilities, makeup rights or deferred obligations; therefore an acquisition model should begin from contract economics rather than reported revenue alone.

## Asset operations, unit economics, maintenance, capital and financial modeling

**Gathering.** A low-pressure gas network collects wells/pads into higher-pressure trunk lines. Field compressors lower wellhead/backpressure and raise gas to downstream operating pressure; dehydration removes water, amine or other treating systems address acid gases, and separators remove liquids. Oil/condensate gathering can be single-phase or multiphase depending on field design. Cost is driven by pad density, lateral distance, terrain, diameter, compression horsepower, liquid loading, pressure, composition, power availability and right-of-way.

A gathering forecast should be constructed from the bottom up:

\[
Q_t=\sum_{w=1}^{N_t} q_{w,0}\,D_w(t)+Q_{\text{new connects},t}-Q_{\text{shut-in},t}
\]

where decline curves are tied to actual well vintages and drilling schedules. An acreage dedication is valuable only to the extent that economic drilling inventory exists. A large dedication with poor rock, weak producer balance sheets or unfavorable parent-child interference can be less valuable than a smaller dedication with dense economic inventory.

Lowering gathering pressure can raise producer deliverability in some reservoirs and well configurations, but it requires incremental compression and energy. The key diligence issue is **benefit ownership**: if the midstream operator earns only a fixed MVC already satisfied, the producer may retain nearly all uplift; if revenue is volumetric and capacity exists, both parties can win; if the system is downstream constrained, reducing wellhead pressure may simply shift the bottleneck.

**Processing and fractionation.** Treating removes contaminants; processing separates NGLs from gas; fractionation separates NGLs from one another. Feed variability changes refrigerant duty, compression, residue heating value, NGL recovery and product quality. A plant can have spare inlet capacity but no economically usable capacity if NGL takeaway is constrained, residue compression is unavailable or its acid-gas disposal system is full. MPLX’s 2025 Northwind acquisition is a useful example of this principle: the assets include sour-gas treating and acid-gas injection infrastructure, with expansion from 150 MMcf/d treating capacity toward 440 MMcf/d and AGI capacity expansion embedded in the investment case. citeturn535971search4

**Illustrative ethane-recovery decision.** Assume a 100 MMcf/d inlet stream contains enough ethane to yield 600,000 gal/d at 100% recovery. At 90% recovery, 540,000 gal/d is extracted. If ethane is worth $0.25/gal, gross ethane value is $135,000/d. If the extracted ethane represents 35,640 MMBtu/d of energy and residue gas is worth $3.00/MMBtu, shrink costs $106,920/d. Add $16,200/d fractionation/transport and $5,000/d incremental plant energy: recovery margin is only about **$6,880/d**. At $0.20/gal ethane, the same decision destroys roughly $20,000/d. These are hypothetical energy/commercial assumptions, not universal conversion factors; actual plant chromatographs, recoveries, heating values, contractual fuel allocation and downstream charges must drive the calculation.

Who chooses recovery depends on the contract. Under a pure fee arrangement, the producer may retain the commodity election. Under POP/POL or keep-whole structures, the processor may have a direct economic interest. An AI “optimize ethane” system therefore cannot optimize against commodity prices alone; it must encode election rights and settlement rules.

**Liquids pipelines.** Actual throughput depends on viscosity, gravity, temperature, pump curves, maximum allowable operating pressure, DRA, batch sequence, intermediate deliveries and tank availability. A product pipeline also loses effective capacity to interfaces and transmix. Quality-bank provisions allocate economic consequences of commingling. Linefill is not ordinary working inventory: it is the inventory required to keep the pipeline hydraulically full and may belong to shippers or the pipeline under specific tariff arrangements.

**Storage.** FERC defines cushion/base gas as inventory required to maintain adequate reservoir pressure and deliverability; working gas is the commercially cycling portion. Identical working-gas capacity can have radically different value based on deliverability, cycling frequency, interconnections, ratchets and location. FERC notes that some high-deliverability storage can cycle multiple times annually, but actual performance depends on facility design and inventory state. citeturn495416search23turn495416search33

Depleted reservoirs tend to provide large seasonal capacity; salt caverns generally offer high injection/withdrawal rates and multiple cycles; aquifers can require large cushion-gas inventories and careful reservoir management. For NGLs, salt caverns around hubs such as Mont Belvieu provide product and Y-grade storage. Crude/products storage relies on tanks with tank heels, product segregation and inspection requirements.

**Illustrative storage economics.** A 10 Bcf facility leased at $0.10/Dth-month generates about $12 million/year of reservation revenue before injection/withdrawal and ancillary fees. A merchant strategy using the same 10 million Dth against a $0.60 seasonal spread earns $6 million gross before injection/withdrawal, fuel, carrying cost, losses and option value. This demonstrates why a visible spot spread does not establish project economics—and why the storage asset owner does not necessarily capture the spread if capacity is contracted to a shipper.

**Daily operating model.** Schedulers manage nominations and capacity rights; gas controllers operate compressors/valves against pressure and contractual constraints; liquids schedulers manage batches/tanks/docks; field operators inspect equipment and respond to alarms; measurement teams validate meters/chromatographs; maintenance planners sequence PM/CM/turnarounds; commercial teams resolve imbalances and evaluate capacity; asset managers arbitrate reliability, capex and commercial priorities. The highest-value improvements frequently span departmental boundaries—for example, a compressor dispatch choice changes power cost, pressure, producer volumes and downstream plant load simultaneously.

**Cost structure varies sharply by asset.**

| Asset | Dominant variable cost | Dominant fixed/step-fixed cost | Typical maintenance driver |
|---|---|---|---|
| Gathering | Compression fuel/power | Field labor, ROW, telecom | Compression, corrosion, pad connections |
| Processing | Power/fuel, chemicals | Operators and plant overhead | Turbo machinery, exchangers, turnarounds |
| Interstate gas | Compressor fuel/power | Integrity, control centers | ILI, digs, compressor overhaul |
| Liquids pipeline | Pump power, DRA | Integrity and terminals | ILI, pumps, tanks |
| Fractionation | Fuel/power | Skilled plant staffing | Towers, reboilers, refrigeration |
| Gas storage | Compression | Wells/reservoir surveillance | Well integrity, compressors |
| Terminal | Pumping/blending | Labor, tank inspection | Tanks, docks, loading racks |

**Integrity and useful life.** Pipeline “age” is an incomplete risk variable. Acquisition work should map pipe vintage, seam type, coating, cathodic-protection history, pressure cycles, class location/HCA status, inline-inspection capability, hydrotest history, digs, corrosion growth, geohazards and prior incidents. PHMSA’s annual-report datasets publish mileage, materials and installation information across multiple pipeline categories, while its gathering rules now require reporting from all onshore gas gathering operators and impose safety requirements on specified Type C gathering lines. PHMSA’s April 2026 standards update becomes effective January 1, 2027 for incorporated technical standards across gas, liquids and storage regulations. citeturn554006search10turn554006search2turn554006search9

A low acquisition multiple can hide deferred integrity obligations. Economic maintenance capex should therefore be estimated independently of management’s accounting classification:

\[
\text{Sustaining capex}=
\text{integrity}+\text{mandatory inspections}+\text{replacement}+
\text{turnaround normalization}+\text{controls obsolescence}+
\text{environmental sustaining spend}
\]

Growth capex should be reserved for expenditure that increases economically usable capacity, contract scope or asset life beyond the base case.

**Project development.** The lifecycle is market study → customer commitments → conceptual engineering → route/site control → environmental/siting permits → detailed engineering → long-lead procurement → construction → hydrotest/commissioning → commercial service. Compressor packages, transformers, specialty valves, large pumps, steel and controls can determine the critical path. The acquisition model should probability-weight uncontracted projects and explicitly model delay rather than booking announced capital as certain EBITDA.

**Worked gathering DCF.** The downloadable model uses a deliberately transparent illustrative case: 500 MMcf/d gathering capacity, 350 MMcf/d Year-1 throughput, $0.55/Mcf fee, 18% underlying decline offset by 85 MMcf/d of annual new connections, $0.08/Mcf variable opex, $24 million fixed opex, $12 million Year-1 maintenance capex, $35 million Year-1 growth capex, 9.5% WACC and 8.5× terminal EBITDA. Year-1 revenue is about $70.3 million and EBITDA about $36.0 million; growth capital makes Year-1 UFCF negative. Throughput reaches about 465 MMcf/d by 2041. The resulting illustrative DCF EV is about **$212 million**, a deliberately conservative outcome showing how a high-capex gathering build can look inexpensive on an EBITDA multiple but produce modest present value if early capital is heavy.

![Illustrative gathering financial profile](sandbox:/mnt/data/illustrative_midstream_financial_profile.png)

The same model’s EBITDA sensitivity shows the interaction of rate and throughput: at 350 MMcf/d, EBITDA is approximately $23.3 million at $0.45/Mcf, $36.0 million at $0.55/Mcf and $48.8 million at $0.65/Mcf under the stated cost assumptions.

![Illustrative capex profile](sandbox:/mnt/data/illustrative_midstream_capex_profile.png)

**Worked LBO.** An illustrative $1.5 billion entry EV with $180 million EBITDA implies an 8.33× entry multiple. At 4.5× initial debt/EBITDA, $690 million of entry equity, 6.75% debt cost, 4% annual EBITDA growth, 60% excess-cash sweep and 8.0× exit EBITDA, the model produces roughly **1.88× MOIC and 13.5% five-year IRR**. The lesson is not that 13.5% is “the” required return; it is that a single turn of exit-multiple compression, slower producer volumes or underestimated sustaining capital can remove much of sponsor equity upside.

**Valuation stack.**

| Method | Best use | Main weakness |
|---|---|---|
| Contract-level DCF | Core asset valuation | Sensitive to terminal/recontracting assumptions |
| SOTP/NAV | Integrated companies/JVs | Requires avoiding gross/attributable mismatch |
| Precedent EV/EBITDA | Market calibration | Forward EBITDA and synergies differ materially |
| Replacement cost | Scarce corridors/greenfield comparison | Replacement cost ≠ economic value without demand |
| Regulatory rate-base analysis | Cost-of-service pipeline/storage | Contract mix/negotiated rates can differ from recourse rate |
| LBO | Sponsor feasibility/financing | Equity return can obscure poor unlevered economics |
| Real-options/project NAV | Uncommitted expansions | Probability and timing are difficult to estimate |
| Liquidation/alternative-use value | Mature/stranded assets | Conversion often requires new rights/permits |

**GAAP bridge.** Revenue should be modeled from physical service and contract obligations, then reconciled to accounting. Enterprise discloses that midstream service revenue under ASC 606 is generally recognized over time as product is transported or redelivered; other operators disclose similar contract-specific recognition policies. Principal-versus-agent presentation can make commodity resale revenue enormous or minimal without changing underlying margin economics. Equity-method investments, noncontrolling interests and JV distributions require separate treatment. citeturn949051search26turn949051search3

Under U.S. GAAP, diligence normally touches ASC 606 revenue, ASC 360 long-lived assets/impairment, ASC 410 asset-retirement obligations, ASC 842 leases, ASC 815 derivatives, ASC 323 equity method and ASC 980 regulatory accounting where applicable. Under IFRS, analogous topics principally involve IFRS 15, IAS 16, IAS 36, IAS 37, IFRS 16 and IFRS 9. IFRS permits approaches such as IAS 16 revaluation that do not map directly onto conventional U.S. GAAP PPE accounting, and IAS 36 impairment mechanics differ from U.S. GAAP’s long-lived-asset framework. citeturn949051search0turn949051search2turn949051search10turn949051search16

**Producer netback worked example.** For one input MMBtu of gas, assume a local realizable price of $2.70/MMBtu, 5% fuel/shrink, $0.35 gathering, $0.20 processing, $0.25 downstream transport and $0.40/MMBtu-equivalent NGL credit. The netback is:

\[
(0.95\times2.70)-0.35-0.20-0.25+0.40=\$2.165/\text{input MMBtu}
\]

A processor can improve recovery and still reduce producer economics if incremental NGL value does not cover residue shrink and downstream fees.

**Firm transport worked example.** A 500,000 Dth/d firm contract at $0.40/Dth-day reservation generates $73.0 million annual reservation revenue even at low physical utilization. At 60% utilization and $0.05/Dth usage, another $5.5 million is earned. Physical utilization therefore should not be used as a proxy for revenue stability on firm-reservation businesses.

**Liquids expansion worked example.** A 100 Mb/d expansion costing $500 million, running 80% utilized at $0.75/bbl fee and $0.12/bbl variable cost, produces only about $18.4 million annual contribution before incremental fixed costs—roughly a 3.7% initial EBITDA/capex yield. Such a project needs higher contracted utilization, a higher fee, downstream network value, lower capital cost or growth to justify the investment.

## Acquisition strategy, financing, transaction cases and post-close integration

The acquisition process should begin by defining the **economic unit of analysis**: a whole corporation is often the wrong unit. Build NAV at the plant, gathering system, corridor, storage field, terminal, JV and major-contract level; then allocate corporate overhead and financing. A large integrated target can contain high-quality scarce assets and negative-value obligations simultaneously.

**Acquisition strategy should test seven distinct theses:** density/bolt-on economics; scarce corridor/interconnection control; downstream integration; customer or basin diversification; regulated/demand-pull cash flow; distressed/underutilized infrastructure; and software/operational improvement. The first six justify asset ownership. The seventh only justifies paying more if the buyer can prove both technical ability and contractual capture.

**Financing toolkit.** Midstream acquisitions can use revolvers/term loans, bridge facilities, senior notes, common equity or MLP units, preferred/minority equity, JVs and retained cash. Recent transactions demonstrate the range. WES funded its June 2026 Brazos Delaware acquisition with roughly half cash and half WES units; the subsequent 10-Q reported approximately $820.3 million cash and $852.0 million units after purchase-price adjustments. MPLX financed the Northwind acquisition and associated expansion through proceeds from senior notes. ONEOK paired its Brazos Midland acquisition with a $9 billion minority-equity transaction and large debt retirement. citeturn575186search3turn535971search4turn535971search0

Debt underwriting should model **fixed-charge coverage, debt/EBITDA, FFO/debt, interest coverage, secured-debt baskets, restricted payments, liens, guarantees, revolver capacity, maturity walls and rating-agency adjustments**. Exact covenant definitions vary by issuer and credit agreement; the EBITDA denominator can exclude or add synergies, acquisition contributions and nonrecurring costs, so headline leverage is never sufficient.

**Commodity/basis-risk management.** The risk inventory should separate outright commodity price, basis, NGL frac spreads, fuel/shrink, electricity, linefill/inventory, imbalance, processing ownership and customer credit. Hedges can include Henry Hub swaps, regional basis swaps, crude differentials, NGL swaps, power hedges, collars/options and physical transport/storage positions. “Fee-based” processors can still be materially exposed if fuel, shrink or electricity are not fully reimbursed. Conversely, a merchant capacity holder can have significant basis economics even without owning infrastructure.

**Selected U.S. transaction case studies.**

| Transaction | Date / consideration | Disclosed valuation | What was actually being bought | Generalizable lesson |
|---|---|---|---|---|
| ONEOK / Magellan | Announced May 2023; $18.8bn incl. debt | 22% premium; ≥$200mm stated base annual synergies | Refined-products/crude network plus tax step-up and diversification | Tax basis and network optionality can be material parts of value. citeturn314456search0 |
| ONEOK / Medallion | 2024; $2.6bn cash | ~6.3× 2025E EBITDA incl. synergies | Permian crude gathering | Bolt-on multiple depends heavily on integration synergies. citeturn818802search6 |
| ONEOK / EnLink control + combination | $3.3bn initial GIP interests; full combination closed Jan. 31, 2025 | Not comparable to simple asset multiple | G&P, Louisiana, Permian/Mid-Continent and control rights | Control itself has value; do not equate minority economics with operatorship. citeturn818802search6turn535971search3 |
| ONEOK / Brazos Midland | $4.425bn; closed Oct. 6, 2026 | ~7.5× 2027E / ~6.0× 2028E incl. stated synergies | ~600k dedicated acres, long-term fee G&P, integration into NGL network | Growth and downstream integration can make forward-year multiples more useful than trailing. citeturn535971search6turn535971search1 |
| Enterprise / Navitas | $3.25bn; closed 2022 | No comparable multiple publicly emphasized | ~1,750 miles and >1 Bcf/d Midland G&P | Strategic basin entry can matter more than a disclosed headline multiple. citeturn314456search3 |
| Targa / Lucid | $3.55bn; 2022 | ~7.5× 2023E EBITDA | Delaware G&P | Dedicated acreage + downstream NGL integration supported premium bolt-on logic. citeturn475854search0 |
| Kinder Morgan / Stagecoach | $1.225bn; 2021 | ~10× 2020 EBITDA; high-single-digit incl. synergies | 41 Bcf working storage + 185 miles pipeline | High-deliverability storage is a location/connectivity business, not merely Bcf capacity. citeturn204101search0 |
| Energy Transfer / Enable | ~$7.2bn all-equity; 2021 | No simple disclosed EV/EBITDA headline | Mid-Continent/Haynesville G&P plus gas/NGL pipelines | MLP consolidation can be driven by network/cost synergies and balance-sheet considerations. citeturn204101search1 |
| DT Midstream / ONEOK Midwest pipes | $1.2bn; announced 2024 | ~10.5× 2025E EBITDA | Demand-pull FERC-regulated gas pipelines | A higher multiple can be rational for long-lived demand-pull contracted cash flows. citeturn475854search1 |
| MPLX / Northwind | $2.375bn; closed Sept. 2, 2025 | ~7× 2027E EBITDA incl. expansion; mid-teen stated unlevered return | Sour-gas treating/G&P/AGI in Delaware | Expansion capex must be included when comparing acquisition multiples. citeturn535971search4 |
| WES / Brazos Delaware | ~$1.6bn announced; closed June 11, 2026; ~$1.67bn final accounting purchase price | ~8× 2027E / ~7.5× incl. stated synergies at announcement | 900 miles, 460 MMcf/d processing, ~470k dedicated acres | Purchase-price accounting and final consideration can differ from announced headline value. citeturn575186search0turn575186search3 |
| Williams / Hartree storage | $1.95bn; closed Jan. 3, 2024 | ~10× stated 2024E EBITDA | 115 Bcf Gulf Coast storage, 230 miles pipelines, 30 interconnects | LNG/power demand can increase the value of flexible Gulf Coast storage and interconnection density. citeturn204101search3turn204101search5 |

A useful “knowable at the time” discipline is to freeze the underwriting file at announcement: forward producer rigs, contracted acres, existing volumes, projects already permitted, contemporaneous forward curves and current financing terms. Later integration success should not be retroactively inserted into the entry case. The correct post-mortem separates **forecast error, execution error and changed external conditions**.

**Step-by-step acquisition and integration playbook.**

| Stage | Required work | Hard gate |
|---|---|---|
| Thesis | Define scarce capability and synergy mechanism | No “scale” thesis without quantified source of value |
| Data room | Asset register, GIS, contracts, tariffs, permits, financials, SCADA/CMMS extract | Asset IDs reconcile across systems |
| Commercial | Customer-by-customer volume, rate, term, credit, dedication, renewal | ≥90% EBITDA traceable to contract mechanics |
| Reservoir/volume | Well inventory, decline, drilling cadence, producer capital | Independent production case built |
| Operations | Hydraulic/process bottlenecks; reliability; staffing | Nameplate reconciles to usable capacity |
| Integrity | ILI, digs, CP, incidents, deferred maintenance | Quantified backlog and outage exposure |
| Environmental | Air/water/waste/methane permits, enforcement, ARO | Liability schedule incorporated into price |
| Land | Easements, ROW, expansion/conversion rights | Critical corridors legally usable |
| Regulatory | FERC/state status, tariffs, pending cases | Change-of-control and permit transfer path known |
| Finance | QoE, capex normalization, NWC, taxes, debt | Cash conversion independently rebuilt |
| Cyber/data | OT inventory, remote access, backups, SCADA lifecycle | No unknown critical remote connectivity |
| Valuation | DCF/NAV/LBO/precedents/downside | Price supported without unbooked synergies |
| Financing | Term sheets, covenants, liquidity, ratings | Downside covenant headroom adequate |
| Signing | Reps, indemnities, escrow/RWI, TSA, closing conditions | Identified liabilities contractually allocated |
| Day 1 | Safety, control rooms, bank/billing, customer communications | No interruption of control or invoicing |
| Day 30 | Meter/contract/billing reconciliation; access cleanup | Revenue leakage and privileged access mapped |
| Day 100 | Reliability/capex plan; organization; procurement | Synergy baseline signed by accountable owners |
| Year 1 | Network optimization, contract renewals, systems consolidation | Realized synergy audited against baseline |

**Risk matrix.**

| Risk | Probability/impact logic | Leading indicator | Mitigation |
|---|---|---|---|
| Producer decline | High for mature gathering | Rig/completion count, PDP decline | Well-level forecast; MVC/dedication analysis |
| Customer concentration | Can dominate local systems | Top-5 EBITDA/revenue share | Credit support; route/customer diversification |
| Renewal cliff | Often hidden by current EBITDA | Contract expiry ladder | Begin renewal modeling 3–5 years early |
| Integrity backlog | Low multiple can mask liabilities | Deferred digs, overdue inspections | Independent engineering reserve |
| Power/compression | Common-mode throughput failure | Forced-outage hours; grid interruptions | Redundancy, dual fuel, spare strategy |
| Downstream bottleneck | Plant throughput ≠ saleable product | NGL/residue constraint hours | Alternate connections and contract rights |
| Regulatory | Rate or compliance economics change | active dockets/rulemakings | Cost-recovery clauses; scenario reserve |
| Methane/environment | Opex/capex + reputational exposure | leak rate; permit deviations | Measurement + prioritized abatement |
| Cyber/OT | Can stop physical operations | remote-access exceptions; obsolete OS | segmentation, MFA, backups, exercises |
| Project overrun | Capex/IRR destruction | engineering maturity, long-lead status | staged sanctioning, contingencies |
| Commodity leakage | Fee-based label may conceal exposure | monthly shrink/power/POP variance | hedge and contract pass-through |
| Measurement/billing | Direct margin leakage | unbilled volumes, meter corrections | automated reconciliation |

## Regulation, permitting, tax, accounting, ESG, safety and cybersecurity

**Jurisdiction matrix.**

| Activity | Primary economic/siting authority | Safety | Environmental / other |
|---|---|---|---|
| Interstate natural-gas pipeline | FERC under NGA §§4, 5, 7 | PHMSA/state partner | EPA, Corps, state agencies, USFWS, land agencies |
| Intrastate gas | State; limited FERC under NGPA §311/Hinshaw arrangements where applicable | PHMSA/state | State/EPA/Corps |
| Interstate oil/products pipeline | FERC economic-rate jurisdiction under ICA | PHMSA | EPA/state/Corps |
| Gathering | Usually state/local economics; classification fact-specific | PHMSA for covered gas/liquid gathering | EPA/state |
| Gas storage | FERC for jurisdictional interstate service; states for others | PHMSA underground-storage safety + state | State/EPA |
| Processing/fractionation | Generally negotiated commercial rates | OSHA/process safety plus applicable PHMSA interfaces | EPA/state air/water/waste |
| Marine terminal | Commercial/state/local; FERC if tied to jurisdictional LNG facilities as applicable | Coast Guard/PHMSA interfaces | Corps, Coast Guard, state coastal agencies |
| LNG terminal | FERC siting for jurisdictional LNG facilities; DOE export authorization context where applicable | PHMSA/Coast Guard roles | EPA/Corps/state |
| Offshore pipeline | Federal offshore agencies plus other jurisdiction depending service | BSEE/PHMSA as applicable | BOEM/BSEE/EPA/Coast Guard |

FERC’s Natural Gas Act jurisdiction covers interstate pipeline siting/construction through §7 and just-and-reasonable rate regulation, while §311 allows certain intrastate pipelines to provide interstate service under a separate framework. FERC explicitly notes that pipeline safety is outside its jurisdiction. citeturn495416search2turn554006search5turn495416search19

For liquids, the current FERC index is particularly time-sensitive. On April 24, 2026, FERC established **PPI-FG minus 0.55%** as the oil-pipeline index methodology for the five-year period beginning July 1, 2026; the 2026–27 index multiplier is 1.014290. An acquisition model using the prior index regime is therefore stale. citeturn554006search1turn554006search4

**Regulated-rate economics.** A cost-of-service model generally starts with rate base, operating expenses, depreciation, taxes and allowed return, then divides the revenue requirement over billing determinants. Negotiated rates can differ from maximum recourse rates. A tariff increase does not automatically create realized EBITDA if customers are on negotiated discounts, if volumes decline, or if competition forces concessions. Conversely, a fully contracted pipeline may not immediately capture a wider commodity basis spread—the shipper or capacity holder may own that optionality.

**Permitting.** A pipeline ROW is not equivalent to fee-simple ownership. Diligence must verify duration, renewal, width, product restrictions, assignment, additional-line rights, access, construction methods and conversion rights. A hydrocarbon corridor does not automatically permit CO₂, hydrogen, electricity or fiber. Greenfield projects may require FERC certificates, state siting, Clean Water Act authorizations, Section 404 permits, Endangered Species Act consultation, cultural/tribal review, air permits and federal-land approvals depending route and scope.

**PHMSA.** The 2021 gas-gathering rule expanded reporting to all onshore gas gathering and created new requirements for specified Type C lines; annual-report datasets now provide a valuable public view of mileage, pipe characteristics and operator information, but not a complete commercially usable topology. PHMSA’s 2026 standards-incorporation update is final with a January 1, 2027 effective date. citeturn554006search2turn554006search8turn554006search9

**EPA methane status at the cutoff requires unusually careful version control.** EPA finalized OOOOb/OOOOc oil-and-gas methane/VOC standards in 2024. It finalized a narrow technical reconsideration on April 4, 2026 and on October 27, 2026 proposed a much broader reconsideration; that October proposal was still a proposal at the November 26 cutoff, with comments due in December, and should not be modeled as an adopted replacement rule. Separately, the 2024 Waste Emissions Charge rule was disapproved by Congress on March 14, 2025 and removed from the CFR in May 2025; it therefore has no current force of law. citeturn217444search0turn217444search9turn554006search3

EPA’s Greenhouse Gas Reporting Program remains a central source for reported facility emissions; Subpart W covers specified petroleum and natural-gas systems above applicable reporting thresholds and has undergone material methodology changes, making trend comparison across rule vintages nontrivial. citeturn217444search2turn966045search11

![Illustrative emissions mix](sandbox:/mnt/data/illustrative_midstream_emissions_mix.png)

The emissions chart above is **illustrative, not a measured national industry split**. An actual acquisition inventory should quantify combustion, fugitives, pneumatic devices, compressor seals, blowdowns, flares, tanks and purchased electricity using facility-specific data, then reconcile bottom-up calculations with direct measurement where available.

A useful methane-abatement ordering is: fix abnormal high-volume leaks first; replace or optimize high-bleed pneumatics where still present; reduce routine venting/blowdowns; address reciprocating/centrifugal compressor leakage; improve flare reliability; then optimize remaining diffuse sources. Economic value can arise from avoided gas loss, reduced compliance expense, reduced emergency work and improved uptime—but only the captured portion belongs in the investment case.

**Tax and entity structure.** Publicly traded partnerships can receive partnership tax treatment if they satisfy Internal Revenue Code §7704 requirements, including the qualifying-income test; WES states that more than 90% of gross income must be qualifying for it to maintain qualifying status. IRS regulations define qualifying natural-resource activities covering significant portions of pipeline and processing activity. citeturn949051search9turn949051search14

For acquisition models, compare asset purchase versus equity purchase, tax basis step-up, depreciation/amortization, partnership inside/outside basis, Section 754 elections where relevant, state apportionment, property taxes, transfer taxes, ARO deductions and transaction costs. The ONEOK/Magellan transaction explicitly cited the value of an approximately $18.8 billion tax basis step-up and related tax benefits, illustrating how tax attributes can materially affect headline economics. citeturn314456search0

MLP/LP/GP diligence should distinguish economic ownership, governance, IDRs if any remain, GP/control rights, conflicts committees, affiliate contracts, restricted distributions and debt guarantees. Historical assumptions about the “standard MLP model” are unsafe because the sector has undergone widespread simplification and sponsor consolidation.

**Cybersecurity/OT convergence.** The minimum architecture should treat SCADA/DCS/PLC protection as a safety/reliability function, not merely an IT-security subset. NIST SP 800-82 Rev. 3 documents OT-specific topology and control requirements; NIST opened the Rev. 4 draft for comment in September 2026, while CSF 2.0 remains the high-level risk framework. TSA’s pipeline cybersecurity directives also remain relevant to designated critical pipeline operators; current 2026 federal notices reference renewed pipeline security directives. citeturn495416search12turn495416search25turn156967search4

A practical target architecture uses enterprise identity and governance but isolates control zones through industrial DMZs; limits remote/vendor access; uses MFA and jump hosts; maintains offline/immutable backups; has tested manual-operating procedures; inventories PLC/RTU firmware; strictly controls engineering-workstation changes; and sends selected historian data outward without making cloud analytics authoritative over emergency shutdown, SIS or protective logic.

## Public data, network reconstruction, software architecture and AI/optimization

Public data can build a surprisingly strong **outside-in commercial and regulatory model**, but cannot recreate an operator’s hydraulic state or contractual rights.

**Highest-value public data catalog.**

| Source | What it reveals | Frequency/lag | Important limitation |
|---|---|---|---|
| FERC Forms 2/2-A/3-Q | Gas-pipeline financials, plant, cost and rate-base information | Annual/quarterly | Company-level/regulatory accounting; not full contract economics. citeturn554006search0 |
| FERC Form 549B | Firm shipper, contract dates, MDQ, receipt/delivery, negotiated-rate and asset-manager fields | Periodic | Contract rate dollars generally require tariff/service reconstruction. citeturn554006search6turn495416search14 |
| FERC Form 6/6-Q, Page 700 | Oil-pipeline financial/rate data | Annual/quarterly | Corporate/regulatory presentation; throughput path detail limited. citeturn966045search3turn966045search4 |
| FERC eLibrary/eTariff | Certificates, rate cases, tariffs, environmental records, testimony | Event-driven | Search/entity resolution is labor intensive |
| FERC Form 552 | Physical gas transaction reporting aggregates | Annual | Not a pipeline-flow dataset. citeturn966045search0 |
| Pipeline EBB/informational postings | Capacity, maintenance, OFOs, notices, scheduled quantities, releases | Daily/intraday | Scheduled ≠ measured flow; historical retention varies |
| EIA gas/petroleum datasets | Production, processing, storage, pipeline projects, refinery, trade | Weekly/monthly/annual | Aggregation/confidentiality can obscure facility detail. citeturn409898search17turn409898search23 |
| PHMSA annual reports/incidents | Mileage, material, age, incidents, operator IDs | Annual + updates | Not a hydraulic/network-rights model. citeturn554006search10 |
| NPMS public viewer | Approximate transmission/hazardous-liquid geography | Current viewer | Public users cannot download a complete national GIS; sensitive attributes omitted. citeturn966045search48turn966045search5 |
| EPA GHGRP/FLIGHT | Facility emissions and reporting data | Annual | Methodologies/rules change over time. citeturn966045search11 |
| SEC filings/exhibits | Financials, customer concentration, debt, contracts where filed | Quarterly/event | Contracts often redacted or not material enough to file |
| State oil/gas agencies | Wells, production, permits, flaring, some pipeline/facility records | Varies | IDs and quality vary dramatically by state |
| BOEM/BSEE | Offshore leases/platforms/pipeline/safety data | Varies | Offshore-specific |
| Ports/trade/power/weather | Cargo, exports, electricity demand, storms | Daily–monthly | Requires entity/geographic matching |

FERC’s 549B data are especially valuable because they identify firm-contract terms such as shipper, contract effective/expiration dates, MDQ, receipt/delivery points, negotiated-rate status and asset-management relationships. This enables a public analyst to build a **contract-expiry ladder and demand-pull/supply-push map**, but not to know every negotiated dollar rate or side agreement. citeturn554006search6

NPMS is useful for visual validation but is deliberately not a complete downloadable public pipeline topology. The public viewer restricts access and omits certain information; PIMMA provides broader access only to authorized government/qualified users. citeturn966045search48turn966045search5

**Questions public data generally cannot answer reliably:** exact gathering fees and pressure obligations; all acreage dedication boundaries; actual plant recovery curves; real-time compressor maps; exact firm/secondary path usability; base-gas ownership; linefill ownership; detailed tank commitments; undocumented deferred maintenance; SCADA alarm quality; meter-calibration status; customer side letters; exact power pass-throughs; actual vendor cyber access; proprietary hydraulic models; unfiled hedges; and unit-level reliability history. Acquisition diligence should explicitly tag each of these as “operator/customer/licensed data required.”

**Network data model.** The core graph should treat wells, pads, gathering segments, compressors, plants, residue points, Y-grade pipelines, fractionators, gas-pipeline locations, storage fields, terminals and customers as nodes/edges with **time-versioned ownership and configuration**. Each entity requires a crosswalk among corporate legal name, historical owner, SEC CIK, FERC respondent/contract IDs, PHMSA operator ID, EIA facility ID, state permit/well identifiers and internal asset IDs.

A topology should never infer physical flow merely because two lines intersect on a map. Store separate flags for `geometry_intersection`, `verified_interconnect`, `operating_direction`, `pressure_compatibility`, `commodity_compatibility`, `contractual_right`, `capacity`, `effective_date` and `source_confidence`.

The mass/energy model should reconcile:

\[
\text{Receipts} - \text{Deliveries} =
\text{Fuel}+\text{Shrink}+\Delta\text{Linepack/Inventory}
+\text{Losses/Measurement error}
\]

For processing, maintain component-level methane/ethane/propane/butane balances in energy and mass units rather than relying on fixed Mcf-to-barrel ratios.

**Software architecture.**

```mermaid
flowchart TB
    EDGE[PLC / RTU / sensors / analyzers] --> SCADA[SCADA / DCS]
    SCADA --> HIST[Historian]
    HIST --> DMZ[OT data broker / industrial DMZ]
    DMZ --> LAKE[Time-series + lakehouse]
    GIS[GIS / linear referencing] --> LAKE
    CMMS[EAM / CMMS] --> LAKE
    MEAS[Measurement / allocation] --> LAKE
    NOM[Nominations / scheduling] --> LAKE
    CTR[Contracts / tariffs] --> LAKE
    ETRM[ETRM / hedges] --> LAKE
    ERP[ERP / billing / procurement] --> LAKE
    EMS[Emissions / LDAR] --> LAKE
    LAKE --> OPT[Forecast / anomaly / optimization services]
    OPT --> UI[Operator / scheduler / engineer workflows]
    UI -->|recommendation only initially| HUMAN[Authorized human]
    HUMAN --> SCADA
```

The integration key is a **canonical asset and meter identity layer**. Acquisitions frequently leave the same compressor with one GIS identifier, another SAP/Maximo identifier, a SCADA tag hierarchy inherited from the seller, and a third name in the accounting ledger. Time-zone/DST errors, unit conversion, bad quality flags and sensor calibration can destroy model performance before any machine learning issue appears.

**AI opportunity ranking.**

| Use case | Annual value mechanism | Data readiness | Method | Deployment risk | Recommended priority |
|---|---|---|---|---|---|
| Meter/billing reconciliation | Recover unbilled service/loss | High | Rules + anomaly detection | Low | 1 |
| Compressor energy optimization | Reduce fuel/power | High on instrumented assets | Physics + nonlinear optimization | Medium | 2 |
| Predictive compressor/pump maintenance | Avoid outages/emergency work | Medium-high | Survival/time-series/anomaly | Medium | 3 |
| Gathering pressure optimization | Increase producer volume/reduce energy | Medium | Hydraulic model + optimization | Medium-high | 4 |
| Contract obligation extraction | Avoid leakage/missed escalators | High | LLM + deterministic validation | Low | 5 |
| Nomination/capacity optimization | Monetize firm rights/reduce penalties | Medium-high | Forecast + mathematical optimization | Medium | 6 |
| Plant recovery/ethane optimization | Optimize NGL vs residue value | High | Process model + optimizer | High if closed-loop | 7 |
| Integrity prioritization | Better dig/inspection allocation | Medium | Statistical/physics risk model | Medium | 8 |
| Methane-source reconciliation | Target repair dollars | Medium | Sensor fusion / CV / anomaly | Medium | 9 |
| Project/capex screening | Improve capital ranking | High | probabilistic DCF + ML cost estimate | Low | 10 |
| Dock/tank scheduling | Higher throughput/lower demurrage | Medium | mixed-integer optimization | Medium | 11 |
| Engineering/permit search | Reduce analyst/engineer hours | High | retrieval + LLM | Low | 12 |

The value equation for predictive maintenance should be:

\[
V = P(\text{failure avoided})\times
(\text{lost margin}+\text{repair premium}+\text{penalties})
-\text{false-positive intervention cost}
-\text{system cost}
\]

A classifier with impressive ROC/AUC but poor calibration at the rare-event operating point can destroy value by generating unnecessary shutdowns. Offline testing therefore needs event-based precision/recall, lead time, avoided-cost simulation and counterfactual analysis.

For physical optimization:

\[
\max \left[
\text{realized service revenue}
+\text{commodity value retained}
-\text{power/fuel}
-\text{variable wear}
-\text{penalties}
\right]
\]

subject to pressure, MAOP, compressor envelopes, plant constraints, quality specifications, contract rights, minimum inventories and safety rules. The objective must not assign value to theoretical incremental throughput unless demand and contractual rights exist.

**LLMs belong chiefly in text-heavy workflows:** contract extraction, tariff comparison, engineering-document retrieval, permit monitoring, work-order drafting, field knowledge capture and diligence. Time-series models belong in forecasting and condition monitoring. Optimization solvers belong in compressor, pump, batch, tank and dock scheduling. Computer vision belongs in inspection imagery. Rules remain superior when the decision is deterministic and auditable.

**Small-operator first deployment.** For a regional gatherer with limited instrumentation, the first 90 days should avoid digital-twin ambitions. Build meter/contract/SCADA identity mapping; reconcile the top revenue meters daily; ingest compressor runtime/fuel and downtime; build a simple pressure/throughput dashboard; extract escalators/MVCs from contracts; identify one compressor-station energy pilot. Stop if meter quality cannot support an audited baseline.

**Integrated-operator 12–24-month roadmap.** After identity and data-quality work, construct validated hydraulic/process models, integrate ETRM/nominations and maintenance systems, move optimization into shadow mode, require controller/engineer approval, and only automate low-risk actions after stable out-of-sample performance. Protection systems and emergency logic remain authoritative.

## Decision tools, scenarios, diligence questions and management operating manual

**KPI dictionary.**

| KPI | Definition | Common misuse |
|---|---|---|
| Throughput | Physical units transported/processed over period | Counting same molecule across assets as unique market volume |
| Nameplate capacity | Design rating under stated conditions | Treating as economically usable capacity |
| Contracted capacity | Quantity under contract | Assuming it is always nominated |
| Firm MDQ | Max daily contractual quantity | Confusing with average flow |
| Utilization | Actual throughput / chosen capacity denominator | Using wrong denominator or ignoring reservation revenue |
| Realized fee | Service revenue / billable volume | Mixing fixed reservation and volumetric revenue |
| Gathering pressure | Pressure at receipt/pad/system point | Comparing systems without location |
| Recovery | Product recovered / component available | Ignoring feed composition |
| Shrink | Energy/volume removed or consumed | Treating all shrink as operator loss |
| LAUF | Lost-and-unaccounted-for balance | Assuming all imbalance is physical leak |
| Availability | Time able to perform required service | Ignoring derates |
| Reliability | Probability/service success over demand conditions | Equating with availability |
| Maintenance capex | Accounting-classified sustaining spend | Assuming it equals economic sustaining need |
| Growth capex | Spend intended to create incremental economics | Counting compliance or replacement as growth |
| EBITDA | Earnings proxy | Ignoring capex, working capital and JV debt |
| DCF | Discounted unlevered cash flow | Using perpetual terminal value on depleting assets |
| Leverage | Debt / defined EBITDA | Comparing different covenant/agency EBITDA definitions |
| Distribution coverage | Available cash / distributions | Ignoring future capex or debt refinancing |
| Methane intensity | Methane emissions / defined throughput/output | Comparing unlike denominators/methodologies |

**Decision calendar.**

| Frequency | Operator / commercial decisions |
|---|---|
| Intraday | Compressor/pump dispatch, nominations, OFOs, plant recovery, tank/berth sequencing, alarms |
| Daily | Meter reconciliation, linepack/balance, outages, customer allocations, short-term capacity |
| Weekly | Maintenance schedule, compressor rental, inventory, producer connect priorities |
| Monthly | Billing, imbalance cash-out, contract compliance, KPI review, hedge settlement |
| Quarterly | Producer forecast, capex reforecast, credit review, integrity reprioritization |
| Annual | Budget, tariff strategy, turnarounds, insurance, major hedge program |
| Multiyear | Contract renewal, expansions, rate cases, acquisitions, debt refinancing |
| Event-driven | Hurricane/freeze/cyber response, customer bankruptcy, force majeure, major leak |

**Coherent 5–10-year scenarios.**

| Scenario | Production/demand mechanism | Asset winners | Falsifiers |
|---|---|---|---|
| Bull | Continued Permian/Haynesville growth; LNG, gas power/data-center demand; NGL exports | Gulf-connected G&P, gas pipes/storage, NGL/fractionation/export | LNG delays, sustained low drilling, power-demand disappointment |
| Base | Moderate hydrocarbon growth, continued consolidation, selective bottlenecks | Integrated networks with contracted brownfield options | Broad contract repricing downward |
| Bear | Basin maturity, excess takeaway, weak renewals, higher financing/regulatory cost | Demand-pull regulated systems and scarce storage | Persistent high producer activity and capacity shortages |

EIA’s current production and LNG data support the near-term demand-pull thesis, but announced infrastructure should still be probability-weighted rather than treated as committed future demand. citeturn409898search16turn409898search18turn409898search27

**Forty-two management questions.**

| # | Question | Strong answer reveals / weak answer warns |
|---|---|---|
| 1 | What percentage of EBITDA can be traced to individual contracts? | Strong: contract-level bridge; weak: segment averages only |
| 2 | Show the contract-expiry ladder by EBITDA, not revenue. | Exposes renewal cliff |
| 3 | Which customers can physically bypass us today? | Tests actual market power |
| 4 | Which customers have a second connection under construction? | Forward competitive risk |
| 5 | What acreage is dedicated but unlikely to be drilled economically? | Quality of dedication |
| 6 | Reconcile producer drilling guidance to your volume forecast. | Forecast discipline |
| 7 | What portion of gathering growth requires new capital? | True organic cash conversion |
| 8 | What happens to throughput with zero new connects? | Decline burden |
| 9 | Which assets are constrained by gathering pressure? | Potential compression opportunity |
| 10 | Who economically captures lower-backpressure uplift? | Contract incentive alignment |
| 11 | Which plants are inlet-, residue-, NGL- or AGI-constrained? | Correct bottleneck identification |
| 12 | Show actual versus nameplate plant capacity for 24 months. | Operating reality |
| 13 | Who holds the ethane recovery/rejection election? | Commodity decision rights |
| 14 | Quantify unreimbursed power, fuel and shrink. | Hidden commodity exposure |
| 15 | What percent of EBITDA is POP/POL/keep-whole? | Commodity-risk map |
| 16 | What are the top ten compressor outage causes? | Reliability maturity |
| 17 | What redundancy is genuinely N+1 versus shared common-mode failure? | Resilience |
| 18 | Show ILI/dig backlog and overdue integrity work. | Deferred capex |
| 19 | Which lines cannot be internally inspected? | Integrity uncertainty |
| 20 | What is the oldest unresolved anomaly? | Safety culture |
| 21 | Reconcile custody-transfer receipts to deliveries and billing. | Measurement control |
| 22 | How much revenue was rebilled or corrected last year? | Billing leakage |
| 23 | What is LAUF by system and how much is measurement versus loss? | Metering maturity |
| 24 | Which storage capacity is working gas versus cushion/base gas? | Avoids capacity overstatement |
| 25 | Who owns base gas and linefill? | Working-capital/legal exposure |
| 26 | Show storage deliverability curves by inventory level. | Real usable value |
| 27 | What tank/berth constraint caps terminal throughput? | True export capacity |
| 28 | Who bears demurrage and weather-delay cost? | Contract risk |
| 29 | What major project can still be cancelled without destroying committed value? | Real-options discipline |
| 30 | Which project assumes competitor discipline? | Scarcity-rent fragility |
| 31 | What long-lead equipment is not yet ordered? | Schedule risk |
| 32 | What permits/ROWs have expiration or expansion restrictions? | Legal usability |
| 33 | Which FERC/state proceedings could change cash flow? | Regulatory awareness |
| 34 | What methane/compliance capex is not in the budget? | Environmental reserve |
| 35 | Which facility has the largest single-point power failure? | Common-mode risk |
| 36 | Show all vendor remote-access paths into OT. | Cyber hygiene |
| 37 | When was offline OT restoration last tested? | Recoverability |
| 38 | Reconcile reported maintenance capex to sustaining engineering needs. | Economic capex truth |
| 39 | What EBITDA adjustments are used in covenant leverage? | Financing headroom |
| 40 | How much floating-rate/refinancing exposure exists through 2030? | Maturity risk |
| 41 | Which acquisition synergies require customer consent or new contracts? | Synergy realism |
| 42 | Which AI/software project has an audited baseline and named benefit owner? | Avoids “pilot theater” |

A strong management team should answer those questions with **source-system extracts, contract references and reconciliation bridges**, not solely slides.

## Source methodology, unresolved questions and downloadable deliverables

The research methodology prioritized first-party filings, transaction releases, FERC, PHMSA, EPA, EIA, SEC and current operator disclosures; secondary sources were used only where necessary for context. Ownership and announced-project status were checked against sources current to the November 26, 2026 cutoff. Examples of status corrections that materially change a stale industry map include ONEOK’s October 6, 2026 completion of the Brazos Midland acquisition, WES’s June 11, 2026 closing of Brazos Delaware, MPLX’s September 2, 2025 Northwind closing and ONEOK’s January 31, 2025 EnLink combination. citeturn535971search1turn575186search0turn535971search4turn535971search3

The largest unresolved information gaps are intrinsic to public-data analysis: private gathering/processing agreements; all acreage-dedication maps; hydraulic models; exact pressure rights; plant-recovery curves; real-time telemetry; equipment condition; precise integrity backlog; detailed customer renewal negotiations; storage/base-gas title; linefill ownership; terminal tank commitments; settlement side letters; cyber topology; and acquisition data-room records. Those gaps should be treated as explicit diligence requests rather than filled with “industry typical” assumptions.

Transaction multiples in this report are especially subject to uncertainty because companies frequently disclose **forecast EBITDA including stated synergies**, not audited historical EBITDA. They should be normalized for incremental capex and synergy definitions before being used as precedents. MPLX, for example, explicitly describes its 7× Northwind multiple together with expansion capital and a stated mid-teen unlevered return; ONEOK’s Brazos 7.5×/6.0× figures depend on forecast 2027/2028 EBITDA and stated synergies. citeturn535971search4turn535971search6

The current regulatory register also contains genuine uncertainty. EPA’s October 2026 methane-rule reconsideration remained proposed, not final, as of the cutoff. PHMSA’s April 2026 standards update is final but generally effective January 1, 2027. FERC’s liquids index methodology is final for the new five-year period. These distinctions—proposal versus final rule versus future compliance date—should be versioned in the acquisition model rather than collapsed into a generic “regulatory risk” line. citeturn217444search0turn554006search9turn554006search1

The public-data acquisition stack should begin with FERC 549B/eTariff/eLibrary and Forms 2/6, PHMSA annual reports/incidents, EIA production/processing/storage/project datasets, EPA GHGRP, SEC exhibits and state well/permit systems. A commercial-data subscription becomes worth paying for when it materially improves well-level forecasts, historical basis/forward curves, vessel movements, pipeline flows or ownership resolution beyond what public records can support.

The complete model workbook contains **Assumptions, Operating Models, DCF, LBO, NAV, Sensitivities, Transactions, Risk Matrix, Diligence Questions and Source Catalog** sheets, with formulas rather than hard-coded output cells and a current transaction-status register. The CSV extracts make the core diligence datasets directly ingestible into analytics workflows.

**Downloadable deliverables:** [full DCF/LBO/NAV/operating-model workbook](sandbox:/mnt/data/us_midstream_acquisition_operations_ai_model.xlsx); [transaction case-study CSV](sandbox:/mnt/data/midstream_transactions.csv); [risk-matrix CSV](sandbox:/mnt/data/midstream_risk_matrix.csv); [42-question diligence CSV](sandbox:/mnt/data/midstream_diligence_questions.csv); [public-source catalog CSV](sandbox:/mnt/data/midstream_source_catalog.csv); [financial-profile chart](sandbox:/mnt/data/illustrative_midstream_financial_profile.png); [capex-profile chart](sandbox:/mnt/data/illustrative_midstream_capex_profile.png); and [illustrative emissions chart](sandbox:/mnt/data/illustrative_midstream_emissions_mix.png).

The central falsifiable conclusion is that durable midstream value comes from **scarce, legally usable, physically compatible and contractually monetizable connectivity**. Steel, nameplate capacity and commodity throughput are necessary but not sufficient. A buyer creates value when it can improve the joint system—volume capture, pressure, reliability, recovery, energy, scheduling, working capital or capital efficiency—and retain enough of that improvement under the contract structure to exceed the acquisition premium and incremental capital. A defensible acquisition thesis therefore requires a single integrated model that connects **wells → physical constraints → contracts → tariffs → operations → maintenance → regulation → accounting → debt → cash flow**, with every claimed synergy assigned to a named operating decision, measurable baseline, contractual beneficiary and owner.