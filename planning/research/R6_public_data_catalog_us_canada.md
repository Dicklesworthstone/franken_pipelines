# franken_pipelines: Free and Public Data Sources for Pipeline Assets and Operations

**Coverage:** United States and Canada, plus a short Mexico note. **Verified as of:** 2026-11-27.

**Purpose:** franken_pipelines is a simulation "gym" in which AI agents run US oil and gas pipeline companies end to end. This catalog lists the free public data that can seed its network topology, contracts, physical operations, financials, safety and environment, and markets, and calibrate the models against real behaviour.

---

## 0. How to read this catalog

### Verification tags
Every source card carries one of these tags (one per card unless a field says otherwise):

| Tag | Meaning |
|---|---|
| **[V]** | Verified this session. I fetched the page, file, API response or file headers myself in November 2026. |
| **[V-wb]** | Verified through a recent Wayback Machine capture, because the live host blocks scripts. |
| **[S]** | Seen only in search-engine results or snippets of the official page. The live page was not opened. |
| **[U]** | Unverified. Based on domain knowledge; confirm before you build on it. |

### Sites that block scripts (this shapes how you ingest)
- **Blocked to automated clients:**
  - `www.ferc.gov` sits behind a Cloudflare challenge and returns HTTP 403.
  - `www.phmsa.dot.gov` sits behind Akamai and returns 403 "Access Denied", even to curl sending a browser user agent.
  - `ecmc.colorado.gov`, the Statistics Canada table pages, the TSB site and parts of `datos.gob.mx` also return 403 to fetchers.
- **Open to scripts:**
  - FERC subdomains: `elibrary.ferc.gov`, `etariff.ferc.gov`, `ecollection.ferc.gov`, `data.ferc.gov`, `api.data.ferc.gov` and `xbrlview.ferc.gov`.
  - PHMSA subdomains: `primis.phmsa.dot.gov`, `npms.phmsa.dot.gov` and `pvnpms.phmsa.dot.gov`.
- **Ingestion rule:** for the blocked hosts, use one of three routes:
  - a headless browser, run at a polite rate;
  - Wayback `id_` captures;
  - a mirror, such as Catalyst PUDL for FERC forms.

### Card fields
Each source card lists the following fields:
- URL
- Owner
- Contents and identifiers
- Geography
- History
- Frequency and lag
- Access and format
- License and cost
- Restrictions
- Limitations
- **Use** (in franken_pipelines)
- Verification

---

## 1. Executive summary

### 1. A gas-pipeline twin can be seeded almost entirely from free federal data
| Twin layer | Free source |
|---|---|
| Points and interconnects | EBB informational postings under 18 CFR 284.13. The location master list carries the FERC company identifier (CID) of the upstream or downstream entity at each point. |
| Daily operations | EBB operationally available capacity (OAC), design capacity and scheduled quantities at each point. |
| Physical plant | FERC Form 2 / 3-Q in XBRL. Pages 508–509 list each compressor station with its units, certificated horsepower, fuel burned (Dth), electricity (kWh), hours run and station peak. Page 520 is the gas account. Page 299 gives monthly quantity and revenue by rate schedule. |
| Contract ladder | Form 549B Index of Customers, now a CSV/API dataset on data.ferc.gov. |
| Rates and rules | Tariffs from eTariff, downloadable as XML. |
| Safety | PHMSA annual reports, incidents and enforcement, all keyed by operator ID (OPID). |
| Regional context | EIA state-to-state capacity and the EIA pipeline projects tracker. |

### 2. A crude or products twin uses a parallel set
- FERC Form 6 / 6-Q, including Page 700, a cost-of-service summary with barrels and barrel-miles. Page 700 is now its own dataset on data.ferc.gov.
- Oil tariffs, plus the FERC oil index multiplier: **1.014290** for the year beginning 2026-07-01.
- PHMSA hazardous liquid annual and accident data.
- EIA Petroleum Supply Monthly pipeline movements between PADDs.
- For cross-border lines, the Canada Energy Regulator (CER) throughput, capacity, apportionment and toll CSVs.

### 3. Geometry is the largest gap, and it got worse in 2025
- **NPMS:** pipeline lines are not public. The public viewer is limited to 1:24,000 and one county at a time.
- **EIA Energy Atlas:** the pipeline feature services now return "Token Required".
- **EIA legacy files:** the shapefile zips still download, but are frozen at April 2020.
- **HIFLD Open:** retired 2025-08-25/26. Community mirrors exist.
- **Texas RRC:** the only US state with free statewide pipeline shapefiles, published by county and updated twice a week.
- **Canadian provinces:** Alberta (AER), BC (BCER) and Saskatchewan publish free pipeline GIS. Alberta's file includes maximum operating pressure (MOP), wall thickness, grade and material, which makes it the best free source of priors for pipe attributes.

### 4. Canada is easier to calibrate than the US
The CER publishes daily gas throughput and capacity by key point for 2006–2026, incidents with pipe attributes, daily tolls and annual financials, all under the Open Government Licence. This favours cross-border systems for a first build.

### 5. Recommended first systems
- **Gas:** Northern Border Pipeline, a linear mainline from the Saskatchewan border to the Chicago area.
- **Crude:** the Keystone Pipeline System (South Bow), which has committed and uncommitted volumes in CER data and FERC Form 6 in the US.
- **Alternates:** Northwest Pipeline and Alliance for gas; Colonial for refined products.

See §19.

---

## 2. Changes in 2025–2026 that break older ingestion scripts

| Change | Status as of 2026-11 | Impact | Tag |
|---|---|---|---|
| HIFLD Open decommissioned | Offline 2025-08-25/26. Most layers went back to the agencies that produced them; some moved to HIFLD Secure. Mirrors: Source Cooperative (`source.coop/seerai/hifld`, CC-BY-4.0), DataLumos/ICPSR, Data Rescue Project, Brown University's Globus endpoint. | Old HIFLD URLs are dead; use the mirrors (frozen 2025 snapshots). | [S]/[V] |
| EIA Atlas infrastructure services | The `NaturalGas_InterIntrastate_Pipelines_US_EIA`, `HGL_Pipelines`, `CrudeOil_Pipelines`, `PetroleumProduct_Pipelines`, processing-plant, refinery, LNG-terminal and product-terminal services return HTTP 499 "Token Required". | The legacy `eia.gov/maps/map_data/*.zip` files still download, but are dated 2020–2022. | [V] |
| EIA-757 Schedule A (processing plants) | Marked "Suspended". The latest public plant-level data is for 2017. | The processing-plant layer must come from other sources. | [V] |
| EIA *Monthly Crude Oil and Natural Gas Production* report | Discontinued after the 2025-11-28 edition. The EIA-914 survey continues; its data now appears in the PSM, the Natural Gas Monthly and the data pages. | Repoint any scraper of that report. | [V] |
| EIA staffing and programme cuts | Roughly 35–40% of staff lost. IEO2025 dropped; first-ever PSM delay; shell storage capacity report cancelled for 2025. The Natural Gas Annual with 2025 data, due November 2026, is not out as of 11-27. | Expect publication delays. | [S]/[V] |
| data.ferc.gov launched | Datasets for Form 549B, Form 6 Page 700, Form 552, Form 549D, CIDs and NEPA schedules. **The API requires a free key** (`API_KEY_MISSING` without one). | This is now the best route for these forms. | [V] |
| Form 552 data | Moved to data.ferc.gov on 2025-08-01. | — | [S] |
| PUDL | `pudl.sqlite` deprecated, ending in 2027; Parquet and DuckDB are the primary formats. The new Data Viewer at data.catalyst.coop replaces Datasette. | Pin your formats. | [V] |
| NHD / NHDPlus HR | Frozen ("no longer updated and maintained"). The 3D Hydrography Program (3DHP) is the successor. | Crossing analysis should use 3DHP. | [V] |
| Census API | Now requires a free key; keyless calls get a 302 redirect to `missing_key.html`. | — | [V] |
| CME settlements | FTP files retired in 2024. CME began charging for previously free end-of-day data. A June 2026 licence update says delayed data is never "freely used", and scripted access is IP-blocked. | Settlements can be viewed but not redistributed. | [S]/[V] |
| EPA GHGRP | Reporting-year (RY) 2024 data is not yet public: Envirofacts returns nothing for 2024 or 2025, and the Data Sets page offers only RY2023. In Sept 2025 EPA proposed ending 46 source categories; under that proposal, Subpart W non-distribution segments would pause until RY2034. **The proposal is not final.** The RY2025 deadline moved to 2027-03-10 (interim final rule, 2026-10-14). | Calibrate emissions to RY2023. | [V]/[S] |
| EPA Methane Super Emitter Program | Implementation extended to 2027-01-22; rescission proposed 2026-10-29. | Treat the data as thin and possibly temporary. | [V]/[S] |
| Mexico | The CRE ceased operating on 2025-03-19. Its powers passed to the Comisión Nacional de Energía (CNE) under the Secretaría de Energía (SENER). `gob.mx/cre` redirects to `cre-historico`. | Repoint any Mexico ingestion. | [V]/[S] |
| Louisiana | The Department of Energy and Natural Resources (DENR) became the **Department of Conservation and Energy** on 2025-10-01 (`dce.louisiana.gov`). SONRIS is unchanged. | — | [V] |
| North Dakota | Data subscriptions rose to $100 (Basic) and $500 (Premium) per year from 2026-01-01. | — | [V] |
| Texas RRC | The R-3 gas processing plant file moved to JSON; the EBCDIC version was retired 2025-08-25. MFT download links changed. | — | [V] |
| Statistics Canada | Gas tables 25-10-0055, -0057, -0058 and -0059 were archived (ending 2025-12) and replaced by **25-10-0086**. | — | [V] |
| NPMS | New operator submission standards apply to calendar 2026 data, due 2027. They add material, class location, coating, inline-inspection (ILI) capability, high- and moderate-consequence area flags and more. These fields are PIMMA-only, not public. | — | [V] |
| BOEM / BSEE | Offshore data now uses the region name "Gulf of America". | — | [V] |
| NAESB request R26007 (2026) | Addresses "excessive automated activity" on pipeline posting sites and proposes machine-readable endpoints or a NAESB data mart. | Scraping risk: throttle, cache and watch for new endpoints. | [S] |

---

## 3. FERC (economic regulator for interstate gas and oil pipelines)

### 3.1 FERC eLibrary
- **URL:** https://elibrary.ferc.gov/eLibrary/search. Docket prefix list: https://www.ferc.gov/media/elibrary-docket-prefix-information
- **Owner:** FERC.
- **Contents and identifiers:** every issuance and filing:
  - certificate applications (CP), rate cases (RP), oil tariffs and complaints (IS, OR), rulemakings (RM);
  - Form 501-G templates, rate-case cost-of-service exhibits, environmental assessments and impact statements (EA/EIS) with route maps, compliance filings.
  - Keys: accession number (e.g. `20261124-5xxx`), docket number `XX##-####-###`, document class and type, availability code (P = public).
- **Geography:** US.
- **History:** issuances from 1989; full text from the late 1990s [S].
- **Frequency and lag:** posted the same day to a few days after filing.
- **Access:** search through the web app. **No official API or bulk download exists.** The app itself calls an undocumented JSON API, which works without login [V]:
  - `POST https://elibrary.ferc.gov/eLibraryWebAPI/api/Search/AdvancedSearch`
    - The JSON body includes `searchText`, `docketSearches[{docketNumber}]`, `dateSearches`, `resultsPerPage` and `curPage`.
    - Results return `acesssionNumber` (misspelt this way in the API), `docketNumbers`, `issuedDate` and `classTypes`.
  - `GET .../api/File/GetFileListByAccession/{acc}` lists the files in a filing.
  - `GET .../api/File/DownloadPDF?accesssionNumber=` returns a combined PDF.
  - eSubscription sends email alerts by docket and requires eRegistration [S].
- **License and cost:** free, public record.
- **Restrictions:** CEII and privileged filings are withheld (availability codes other than P). The JSON API is unsupported and can change without notice; throttle requests.
- **Limitations:** most content is PDF. Tables in rate-case exhibits need extraction.
- **Use:** the source of truth for certificated facilities (compressor horsepower, mainline looping, MAOP in public certificate exhibits), rate-case cost of service, settlement rates, negotiated-rate agreements and incident-related orders. Index each system's dockets (CP for facilities, RP for rates) and pull exhibits into the twin's "engineering notebook".
- **Verification:** [V]

### 3.2 FERC eTariff
- **URL:** https://etariff.ferc.gov/TariffList.aspx and `/TariffSearch.aspx`. Viewer guide (July 2025): https://etariff.ferc.gov/PDF/etariff-viewer-guide.pdf. XML schema: https://www.ferc.gov/media/etariff-xml-schema [S].
- **Owner:** FERC.
- **Contents:** each pipeline's full tariff:
  - rate schedules (FT, IT, firm and interruptible storage, park and loan);
  - statements of rates, including fuel and lost-and-unaccounted (L&U) retention percentages and surcharges;
  - general terms and conditions (GT&C: nomination cycles, operational flow orders (OFOs), imbalance penalties, creditworthiness, capacity release rules, curtailment priority, gas quality specs);
  - pro forma service agreements, and lists of non-conforming and negotiated-rate agreements.
  - Programmes: Electric, NGA Gas, NGPA Gas (Hinshaw and intrastate under section 311), Oil.
  - Record and section statuses: Effective, Pending, Accepted, Superseded and others.
- **History:** electronic tariffs have been mandatory since 2010-10-01 (Order 714). Earlier tariffs exist only as eLibrary PDFs.
- **Frequency and lag:** updated with each filing.
- **Access:** per tariff, the XML column on the Tariff List exports currently effective records (you choose which statuses to include). Each record can be downloaded as filed (PDF/RTF). **There is no system-wide bulk XML**, so loop over the tariff list.
- **License and cost:** free.
- **Restrictions:** none in practice, although every page oddly carries a "CUI//CEII" banner [V].
- **Limitations:** the XML wraps RTF or plain-text tariff sections, so rate tables must be parsed out of the text.
- **Use:**
  - Seeds the rules engine: nomination timeline, OFO and penalty logic, fuel retention by zone, rate ceilings and floors, capacity release bidding rules.
  - Statements of rates become the price lists the agents use.
  - For oil, the tariff gives local and joint rates (e.g. South Bow's FERC 6.11x local and 7.4x joint international tariffs) and proration rules.
- **Verification:** [V] (viewer and guide).

### 3.3 data.ferc.gov (new FERC open-data portal with an API)
- **URL:** https://data.ferc.gov/. API: `https://api.data.ferc.gov/v1/dataset/{id}/details?api_key=...` plus a dataset-data endpoint. Key sign-up: https://data.ferc.gov/developer/gettingstarted/sign-up-form/
- **Owner:** FERC.
- **Datasets relevant to pipelines** [V]:

  | ID | Dataset | Notes |
  |---|---|---|
  | 26 | FERC Company Identifier Listing | All CIDs |
  | 27 | NEPA Schedule for Pending Infrastructure Projects | — |
  | 28 / 29 | Form 549D respondent / shipper and contract | — |
  | 34 | Form 549B Index of Customer Quarterly Filings | — |
  | 45 | Form 6 Page 700, Annual Cost of Service Based Analysis Schedule | — |
  | 0 / 1 | Form 552 master table / Page 3 | — |
  | 42, 43, 44, 46 | Form 1 balance sheet, income statement, plant in service, O&M | — |

- **Not on the portal:** there are **no Form 2 datasets**.
- **Access:** CSV and XLSX download on each dataset page; JSON API with a key.
- **License and cost:** free; a key is required for the API.
- **Limitations:**
  - Excludes footnote data, which is a subset of the official filings.
  - No data dictionaries are posted for several datasets.
  - The page widgets render through JavaScript (a plain fetch showed 0 rows); use the API.
  - One pull during this research put dataset 45 at about 126k rows, last updated 2026-11-24. That figure could not be re-confirmed without a key.
- **Use:** the easiest route to the contract ladder (549B), oil cost of service (Page 700), the CID spine and project NEPA timelines.
- **Verification:** [V] (portal, dataset list, API key requirement).

### 3.4 FERC XBRL financial forms (eCollection feed)
- **URL:** RSS/Atom feed at https://ecollection.ferc.gov/api/rssfeed (newest 650 filings). Viewer: https://xbrlview.ferc.gov/yeti/. Migrated historic data: https://www.ferc.gov/filing-forms/eforms-refresh/migrated-data-downloads [S].
- **Owner:** FERC.
- **Forms covered:**
  - Form 1 and 1-F (electric)
  - Form 2 (major gas pipelines) and 2-A (non-major gas pipelines)
  - Form 3-Q (quarterly, gas and electric)
  - Form 6 (oil pipelines) and 6-Q (quarterly)
  - Form 60 (service companies)
  - Form 714 (balancing authority loads)
- **Feed fields:** FilingID, **CID** (e.g. `C000118` = Alliance Pipeline), FormName, Period, Year, Status, SubmittedOn.
- **File links:** `https://eCollection.ferc.gov/api/DownloadDocument/{docId}/{n}?filename=...xbrl` plus a rendered HTML file.
- **History:**
  - XBRL from 2021-10-01 onward.
  - FERC converted older Visual FoxPro filings to XBRL for Q3-2011 to 2021.
  - The original Visual FoxPro (DBF) files run from 1996 (Form 2) and 2000 (Form 6) through 2020 [S]. Those archives went offline on ferc.gov around 2021–22; Catalyst mirrors them.
- **Frequency and lag:**
  - Annual Forms 2 and 6 are due in April (Form 6 Page 700 by April 18).
  - Quarterly forms are due about 60–70 days after quarter-end [U].
  - The 2026 filing year uses taxonomy version 2026-04-01 [S].
- **Access:** you parse the XBRL instances yourself. **Better route:** Catalyst PUDL raw `ferc2_xbrl`, `ferc6_xbrl`, `ferc60_xbrl` (DuckDB/SQLite) and `ferc2_dbf`, `ferc6_dbf` (see §14.1).
- **License and cost:** free, public domain.
- **Restrictions:** none. The feed only exposes the newest 650 filings, so harvest it regularly or rely on PUDL.
- **Limitations:**
  - DBF respondent IDs and XBRL CIDs need a crosswalk.
  - Footnotes carry critical caveats, such as station ownership shares.
- **Use:** the core financial and physical calibration set; see §3.5–3.6.
- **Verification:** [V] (feed and viewer).

### 3.5 Form 2 / 2-A / 3-Q: what is in them
All page numbers below were verified against the official Form 2 PDF (2021-05 revision) through a Wayback capture [V-wb].

| Pages | Schedule | Use in franken_pipelines |
|---|---|---|
| 110–121 | Balance sheet, income statement, retained earnings, cash flows | Corporate financial state; capital structure |
| 204–209 | Gas plant in service (by FERC account) | Asset base by function (transmission, storage, general); depreciation base |
| 212–213 | Property and capacity leased from and to others | Capacity leases (e.g. Bison XPress-type leases) |
| 216–217 | Construction work in progress; non-traditional rate treatment for new projects | Project pipeline, incremental-rate projects |
| 219, 336–338 | Accumulated depreciation; depreciation by plant function | Depreciation rates |
| 220 | Gas stored (base gas, system balancing gas, current/noncurrent) | Line pack and storage inventory priors |
| 256–257 | Long-term debt | Financing |
| 262–263 | Taxes | Tax expense |
| **299** | **Monthly quantity and revenue data by rate schedule** | **Calibrates monthly revenue and throughput by service (FT, IT, storage)** |
| 300–308 | Operating revenues; transport through gathering and through transmission (by shipper class); storage revenues; other | Revenue mix; customer classes |
| 313 | Discounted and negotiated rate services | Negotiated-rate share |
| 317–325 | Gas O&M expenses by account (e.g. 850–867 transmission, 853 compressor station labour and expenses, 854 gas for compressor station fuel, 855 other fuel and power for compressor stations, 856 mains, 857 measuring and regulating stations) | O&M cost model by activity |
| 328 | Exchange and imbalance transactions | Imbalance dynamics |
| 331 | Gas used in utility operations | Fuel use |
| 332 | Transmission and compression of gas by others | Third-party capacity costs |
| 350–351 | Regulatory commission expenses | Regulatory cost |
| 354–355 | Distribution of salaries and wages | Labour cost and headcount proxy |
| 358 | Transactions with associated (affiliated) companies | Affiliate service charges |
| **508–509** | **Compressor stations.** Columns: station name and location; type (field, products extraction, storage, transmission); number of units; certificated horsepower; plant cost; expenses for labour, fuel and other; **gas for compressor fuel (Dth)**; **electricity for compressor stations (kWh)**; **total compressor hours of operation**; number of compressors operated at station peak; date of station peak | **Seeds the compressor station table (units, HP) and calibrates fuel per station, run hours and peak-day dispatch** |
| 512–513 | Gas storage projects | Storage field capacity and deliverability |
| 514 | Transmission lines | Miles of pipe (topology length check) |
| 518 | Transmission system peak deliveries | Peak-day calibration |
| 519 | Auxiliary peaking facilities | LNG and propane-air peakers |
| **520** | **Gas account, natural gas:** receipts, deliveries, fuel, lost and unaccounted-for, line pack change | **Mass-balance calibration; fuel and L&U percentages** |
| 521 | Shipper-supplied gas for the current quarter | Fuel-in-kind accounting |
| 522 | System map | (filed; detail may be CEII) |

- **Form 2-A** (non-major companies) is a reduced version [U for exact pages].
- **Form 3-Q** repeats the core financial statements quarterly. Order 710 added page 520, the gas account, to 3-Q [S], which gives quarterly mass balance.

### 3.6 Form 6 / 6-Q (oil pipelines), including Page 700
- **What it is:** the annual report of oil pipeline companies (Form 6) plus the quarterly 6-Q. It covers financial statements, carrier property, operating revenues and expenses by account, and the operating statistics on pages 600–601: barrels received and delivered, and barrel-miles [S, from Order 767].
- **Page 700, Annual Cost of Service Based Analysis Schedule:** FERC's Opinion 154-B cost of service for each of the last two years. Lines [S]:
  - operating and maintenance expenses
  - depreciation expense
  - AFUDC depreciation
  - amortization of deferred earnings
  - rate base
  - rate of return
  - income tax allowance
  - **total cost of service**
  - **total interstate operating revenues**
  - **total interstate throughput in barrels**
  - **total interstate throughput in barrel-miles**

  Order 767 requires the barrel and barrel-mile figures to be interstate-only and to match pages 600 and 601.
- **Access:** data.ferc.gov dataset 45 (CSV, XLSX, API) [V]; XBRL feed; PUDL `ferc6_xbrl` and `ferc6_dbf` for 2000 onward.
- **Use:**
  - Calibrates the liquids twin's cost of service per barrel and per barrel-mile.
  - Tests whether the agents' tariff decisions stay within index ceilings, and checks the revenue-to-cost-of-service ratio. FERC uses that ratio to screen index rate changes, so the twin can model regulatory challenge risk.
  - Pages 600–601 seed throughput by commodity.
- **Verification:** [V] (dataset exists); [S] (line items).

### 3.7 Form 1 (electric utilities): the power interface
- **What it is:** utility financials, O&M and plant in service, including generator fuel expense.
- **Access:** data.ferc.gov datasets 42–44 and 46; PUDL cleans Form 1 thoroughly (the `core_ferc1_*` tables).
- **Use:** electric-utility shippers' fuel costs; the power purchase costs of compressor stations driven by electric motors (pair with Form 2 kWh at pages 508–509).
- **Verification:** [V] (datasets listed).

### 3.8 Form 549B Index of Customers
- **Regulation:** 18 CFR 284.13(c). Filed on the first business day of each quarter and also posted on each pipeline's EBB [V].
- **Fields** [V, from the regulation]:
  - shipper legal name and ID
  - rate schedule
  - contract number
  - effective and expiration dates
  - maximum daily quantity (MDQ) or maximum storage quantity, with units
  - receipt and delivery points or zones, with location name and code
  - negotiated-rate indicator
  - agent or asset manager
  - affiliate relationship
- **Format:** tab-delimited files following the Electronic Filing Instruction Manual (record types H/D/A/P) [S/V].
- **Access:** data.ferc.gov dataset 34, as CSV, XLSX or API, keyed by CID [V]. History depth is not stated, so check the earliest quarter in the data. Pipeline EBBs post the current index, e.g. Transco's [V].
- **Limitations:**
  - Shows firm contracts only, not volumes actually flowed.
  - Negotiated rates are flagged but no prices are given.
  - Shipper IDs are typically DUNS numbers or pipeline-assigned codes.
- **Use:** **seeds the contract ladder.**
  - Contracted MDQ by shipper, by expiry year, by path (receipt and delivery zones).
  - Shipper concentration, affiliate share and asset-manager deals.
  - Quarter-over-quarter diffs give historical renewal and attrition rates, which calibrate how agents re-contract.
- **Verification:** [V]

### 3.9 Form 549D (intrastate and Hinshaw pipelines, section 311 transactions)
- **What it is:** quarterly reports of transportation and storage by intrastate and Hinshaw pipelines under 18 CFR 284.126.
- **Access:**
  - data.ferc.gov datasets 28 (respondent) and 29 (shipper and contract) [V].
  - Legacy eForms search: https://eformspublic.ferc.gov/form549D/Default.aspx [S].
- **Timing:** deadlines are 1 March, 1 June, 1 September and 1 December, with data published 1–2 weeks after each [S]. A 2026 Federal Register notice (2026-18870) calls the filing "semi-annual", which may signal a change in frequency; this is unresolved [S].
- **Use:** contract and volume proxies for Texas and Louisiana intrastate systems that file nothing at FERC otherwise.
- **Verification:** [V]/[S]

### 3.10 Form 552 (annual natural gas transactions)
- **What it is:** an annual filing by market participants that trade more than 2.2 TBtu a year. It reports purchase and sale volumes and their relationship to price indices.
- **Access:** https://data.ferc.gov/form-no.-552-download-data. Dataset 0 is the master table (Page 1 plus Page 4); dataset 1 is Page 3. Archives cover 2008–2019 [V/S].
- **Use:** a market-depth prior; which shippers and marketers are active; the share of transactions reported to index publishers.
- **Verification:** [V]

### 3.11 Form 567 and peak-day capacity
- **Form 567:** the annual report of system flow diagrams (18 CFR 260.8). It applies to pipelines with more than 100,000 Mcf/d of delivery capacity. **The flow diagrams are generally filed as CEII**; the narrative is sometimes public [S].
- **Peak-day report:** a separate filing under 284.13(d)(2), due by 1 March each year. It gives peak-day capacity and storage deliverability [V].
- **Use:** the peak-day filing is a public check on the twin's design capacity. Request Form 567 through the CEII process only if you have a need that qualifies.
- **Verification:** [S]/[V]

### 3.12 Form 501-G (one-time 2018 report on the tax-law change)
- **What it is:** a one-time report under Order 849 (RM18-11), filed by 129 pipelines in three batches in October–December 2018. OMB discontinued the collection in 2021 [S].
- **Access:** only per-pipeline Excel templates in eLibrary (RP dockets). There is no consolidated dataset [U].
- **Use:** a standardised 2017 cost-of-service and rate-base snapshot for each interstate gas pipeline, including an estimated return on equity. It gives one cross-pipeline benchmark for return on equity and rate base.
- **Verification:** [S]

### 3.13 Critical Energy/Electric Infrastructure Information (CEII, 18 CFR 388.113)
- **Scope:** CEII covers specific engineering, vulnerability or detailed design information, not general location. It is exempt from FOIA. Designations last up to 5 years and can be renewed [V].
- **Who can get it, and how:**
  - Owners and operators receive data on their own facilities.
  - Landowners can get alignment sheets for their property without a non-disclosure agreement (NDA).
  - Intervenors in a docket obtain it from the filer under a protective agreement.
  - Anyone else files a CEII request form plus a signed NDA by email, under 388.113(g)(5).
  - Denials can be appealed to FERC's General Counsel under 388.110 [V/S].
- **What is typically CEII for pipelines:** Form 567 flow diagrams, detailed alignment sheets and maps, and some resource-report appendices.
- **Use:** for a public gym, **assume CEII is unavailable**. Design the twin to work from public proxies; see §18.
- **Verification:** [V]/[S]

### 3.14 Certificate dockets, project lists, NEPA schedules and LNG
- **Pending major pipeline projects:** https://ferc.gov/industries-data/natural-gas/major-pipeline-projects-pending (HTML table) [S].
- **Approved projects:** `.../approved-major-pipeline-projects-1997-present` and `-2015-present`. These exclude abandonments, blanket certificates, storage and LNG [S].
- **NEPA schedule:** data.ferc.gov dataset 27 [V].
- **LNG:** maps of export, import and peak-shaving terminals at https://ferc.gov/natural-gas/lng, as PDFs dated 2026-09 to 2026-11, with CP docket numbers [S].
- **Use:**
  - Certificate applications (e.g. Bison XPress / Northern Border in CP23-543 [S]) include public facility descriptions such as horsepower, pipe diameter and MAOP, plus cost estimates in Exhibit K [U].
  - They seed realistic expansion projects and their costs for agents that consider growth capital.
- **Verification:** [S]/[V]

### 3.15 FERC oil pipeline index
- **URL:** https://www.ferc.gov/industries-data/oil/general-information/oil-pipeline-index. Rule: 18 CFR 342.3.
- **Current multiplier:** **1.014290** for 2026-07-01 to 2027-06-30. It is the change in the producer price index for finished goods (PPI-FG), from 257.7 in 2024 to 262.8 in 2025, minus 0.55% [S, with law-firm notes as corroboration].
- **Five-year review (RM26-6-000):**
  - Final order 2026-04-24 sets PPI-FG minus 0.55% for 2026–2031.
  - The November 2025 proposal had been PPI-FG minus 1.42%.
  - Appeals are expected [S].
- **Earlier history:**
  - The D.C. Circuit in 2024 vacated the 2022 rehearing order that had set PPI-FG minus 0.21%.
  - Multipliers: 2024-25 = 1.022547; 2025-26 = 1.019976 (errata) [V-wb].
- **Use:** the hard ceiling in the liquids twin's rate-setting tool. Store the full multiplier history to back-test tariff paths.
- **Verification:** [S]/[V-wb]

### 3.16 FERC company identifiers (CIDs)
- **What it is:** dataset 26 on data.ferc.gov, a CID for each regulatory programme. CIDs appear in XBRL filings, Form 549B headers and **each EBB location master list** (the upstream or downstream entity's CID) [V, eCFR 284.13(f)].
- **Use:** the primary key for FERC-regulated companies in franken_pipelines; see §17.

---

## 4. Pipeline Electronic Bulletin Boards (EBBs) and informational postings

### 4.1 What the regulations require (18 CFR 284.13, current eCFR text) [V]
- **(b) Transactions:**
  - Firm, interruptible and capacity-release transactions are posted by the first nomination and stay up at least 90 days [S].
  - Each posting shows shipper name and ID, contract number, rate charged and maximum rate, points with location codes, quantity, any special terms or deviations, affiliate status, and asset-manager or retail-access flags.
- **(c) Index of customers:** see Form 549B (§3.8).
- **(d)(1) Capacity:**
  - Operationally available capacity at receipt points, on the mainline and in storage.
  - **Total design capacity** for each point or segment.
  - **Scheduled quantities**.
  - Planned and actual service outages.
  - No-notice volumes: an estimate by 11:30 a.m. Central, three days after the gas day, with revisions after the month ends [V].
- **(d)(2) Peak day:** an annual peak-day capacity filing by 1 March.
- **(f) Location master list** (verbatim scope): "location names and codes for all current and inactive receipt and delivery points … Direction of flow, the location of the point, the location zone if such exists, **the Commission company identification code (CID), if any, of the upstream and/or downstream entity**, the location type, the current status as active and inactive, and the date(s)…", in downloadable formats [V].
- **NAESB WGQ standards** (version 4.0; FERC incorporated them by reference, with final rules in April 2024 and May 2026 [S]):
  - They define the data sets and download formats: Location Data Download, Operationally Available Capacity, Unsubscribed Capacity, Notices, Transactional Reporting.
  - **The standards are copyrighted:** members get access, non-members buy them, and a 3-day evaluation waiver is available [S].
  - The field layouts can be inferred from EBB downloads.

### 4.2 Major EBB platforms (informational postings public; customer areas need a login)

| Pipelines | Informational-postings URL | Status |
|---|---|---|
| Williams: Transco, Northwest Pipeline | https://www.1line.williams.com/Transco/index.html, `/NWP/index.html` | [V] Public. The site map shows available and unsubscribed capacity, index of customers, master location list, **location data download**, notices, transactional reports and downloads. Best documented for scripts. |
| Kinder Morgan: TGP, EPNG, NGPL, SNG and others | https://pipeline2.kindermorgan.com/Default.aspx?code=TGP. Capacity: `/Capacity/OpAvailPoint.aspx?code=TGP` | [V] for TGP; other codes [U] |
| Energy Transfer: Panhandle Eastern, Transwestern, FGT, Rover, Trunkline | https://pipelines.energytransfer.com/ipost/{PEPL,TW,FGT,ROVER}; Trunkline probably `TGC` | [V] Single-page app; postings public. The "Messenger+" customer area needs credentials. |
| TC Energy: ANR, Columbia Gas Transmission (TCO), Columbia Gulf, Millennium, **Northern Border (NBPL)**, Bison, Crossroads, North Baja and others | https://ebb.tceconnects.com/infopost/. GTN and Great Lakes: https://www.tcplus.com/ | [V] The platform list was confirmed; the download options were not visible to the fetcher. |
| Enbridge: Texas Eastern, Algonquin and others | https://infopost.enbridge.com/infopost/ ("LINK" postings). Texas Eastern: `TEHome.asp?Pipe=TE` | [V] |
| Boardwalk: Texas Gas, Gulf South | https://www.gasquest.com/informational-posting (redirected from infopost.bwpipelines.com) | [V] |
| Northern Natural Gas | https://www.northernnaturalgas.com/informational-postings/ (capacity, unsubscribed capacity, storage) | [V] |
| Southern Star Central | https://csi.southernstar.com/dashboard/ | [V] linked from the homepage; whether a login is needed [U] |
| Tallgrass / Rockies Express | https://pipeline.tallgrassenergylp.com/ | [V] responds; the app does not render for fetchers |

- **Content, wherever available:**
  - OAC, design capacity and scheduled quantities per point per nomination cycle (Timely, Evening, Intraday 1–3).
  - Critical and non-critical notices, including OFOs, force majeure and maintenance.
  - Unsubscribed capacity, capacity release offers and awards.
  - Gas quality, often posted daily by point [U, varies by pipeline].
  - Imbalance and cash-out indices; tariff links; index of customers.
- **History:** mostly rolling. Transactional postings stay at least 90 days, but OAC and notice archives vary by pipeline (some keep years, some keep days) [U]. **Start scraping on day 1**: EBB history is the scarcest resource for calibration, and no free archive exists.
- **License:** informational postings are public under the regulation, but each platform has its own terms of use. Throttle requests, honour robots.txt and cache (see NAESB R26007, §2).

### 4.3 EBB data aggregators

| Aggregator | Cost | Notes | Tag |
|---|---|---|---|
| Wood Mackenzie (formerly Genscape) | Paid | Nominations and flows, plus sensor data | [S] |
| S&P Global Commodity Insights, Platts gas flow data (formerly PointLogic/Bentek) | Paid | API capped at 5,000 calls/day | [S] |
| ICE NatGasHub | Paid | More than 150 pipelines; capacity, nominations and notices; API and bulk | [S] |
| Criterion Research, Kpler, Enverus, LSEG, NGI | Paid | — | [U] |
| Argonne NGinsight | Government-only | Combines EDI feeds with scraping | [S] |
| Open-source scrapers on GitHub | Free | **None maintained found** | [S] |
| CER (Canada) | **Free** | Daily throughput and capacity by key point; the closest free equivalent to an aggregator | [V] |

**Implication:** franken_pipelines needs its own EBB harvester, at least for the one or two systems in the first build. Store raw snapshots in an append-only store, keyed by pipeline, dataset, gas day, cycle and retrieval time.

---

## 5. U.S. Energy Information Administration (EIA)

### 5.1 Natural gas pipeline projects tracker
- **URL:** `https://www.eia.gov/naturalgas/pipelines/EIA-NaturalGasPipelineProjectsOct2026.xlsx`. Index: https://www.eia.gov/naturalgas/data.php [V]
- **Owner:** EIA.
- **Contents:**
  - Project name, pipeline operator name, project type, status, completed date, in-service year, states, start and end states and regions, cost ($ million), miles, **additional capacity (MMcf/d)**, pipeline diameter, pipeline type, approving authority, **docket or permit number**, whether it crosses a state border, demand served.
  - About 215 current rows, plus a "Historical Projects (1996–2024)" sheet.
- **Frequency:** roughly quarterly (January, May, August and October in 2026). The archive goes back to May 2018.
- **Access:** XLSX download. File names are not consistent (no underscore since August 2026; earlier files use `_<Mon><YYYY>`).
- **License:** public domain [U].
- **Limitations:** no numeric company ID; join on the FERC docket number or the operator name.
- **Use:** capacity expansion history and cost-per-mile priors, by region and diameter, for the agents' growth-capital decisions.
- **Verification:** [V]

### 5.2 State-to-state pipeline capacity
- **URL:** `https://www.eia.gov/naturalgas/pipelines/EIA-StatetoStateCapacity_Jan2026.xlsx` [V]
- **Contents:** about 19.3k rows of year, pipeline, region from/to, **state and county from**, **state and county to**, capacity (MMcf/d) and notes. Also inflow and outflow by state and by pipeline.
- **History:** 1990 and 1994–2025.
- **Frequency:** annual, released in January.
- **Use:**
  - **Seeds the inter-state edges of the gas network graph**, with the county where each pipeline crosses a state line and its capacity.
  - A topology check for each named pipeline.
- **Verification:** [V]

### 5.3 Natural Gas Annual Respondent Query System (NGQS): EIA-176, EIA-191, EIA-757
- **URL:** https://www.eia.gov/naturalgas/ngqs/. User guide (September 2024): `/naturalgas/ngqs/ngqs_user_guide.pdf` [V]
- **Reports:**
  - EIA-176: deliveries, supply items, other disposition items, type of operations and sector items, company list, custom report.
  - EIA-191: field-level storage, annual and monthly.
  - EIA-757: processing capacity.
- **Identifiers:** **EIA company ID** and name, state, item code.
- **Access:** Excel or CSV per grid. **Bulk download of the whole EIA-176 dataset as 3 CSVs** is offered for EIA-176 only.
- **History:** 1997 onward [S].
- **Freshness:** the 2025 company-level data was released in February 2026.
- **Limitations:** undocumented "adjustment companies" appear in the data (noted by PUDL).
- **Use:**
  - EIA-176 gives **annual deliveries by company, by state and by sector**, including deliveries to other pipelines and LDCs and company-use fuel. It calibrates each pipeline's annual throughput and state footprint and links pipelines to the LDCs downstream.
  - The PUDL `core_eia176__*` tables are cleaner (1997–2024).
- **Verification:** [V]

### 5.4 EIA-191 underground storage and storage capacity
- **What it is:** a monthly survey of underground storage, active [V].
- **Access:**
  - Field-level data via NGQS RP7 (annual) and RP8 (monthly).
  - Storage capacity page: https://www.eia.gov/naturalgas/storagecapacity/ (annual; released 2026-05-21).
  - Capacity series: `/dnav/ng/ng_stor_cap_a_EPG0_SAC_Mmcf_m.htm`.
  - PUDL has EIA-191 for 2014–2026 [V].
- **Fields:** operator, field, reservoir type (salt, depleted field, aquifer), working and base gas, design and demonstrated peak deliverability [U, field detail].
- **Use:** seeds storage nodes (capacity, deliverability), seasonal injection and withdrawal profiles, and storage operator behaviour.
- **Verification:** [V]/[U]

### 5.5 EIA-757 natural gas processing plants
- **Status:** Schedule A is "Suspended" [V]. The latest public plant-level data is for **2017** (NGQS 757 report, last updated 2019-01-31). Fields: year, state, plant name, owner, operator, county, ZIP, capacity, flow, BTU content, storage [V].
- **PUDL:** has the 2012, 2014 and 2017 vintages [V].
- **Use:** a stale plant list. Refresh it with the Texas RRC R-3 JSON, the AER ST13 report, HIFLD mirrors and GHGRP Subpart W processing facilities (RY2023).
- **Verification:** [V]

### 5.6 EIA-914 and production data
- **Status:** the EIA-914 survey is active. The standalone *Monthly Crude Oil and Natural Gas Production* report is discontinued (last edition 2025-11-28) [V]. State-level production now appears in the PSM, the Natural Gas Monthly and the data browsers.
- **Use:** supply-side forcing of basin receipts. For well-level detail, use state data (§13).

### 5.7 Natural Gas Monthly and Natural Gas Annual
- **URLs:** https://www.eia.gov/naturalgas/monthly/ and https://www.eia.gov/naturalgas/annual/ [V]
- **Natural Gas Annual:** the 2024-data edition was released 2025-11-28 and re-released 2026-02-06. The 2025-data edition, due November 2026, is pending. Table 11 gives interstate and international movements by state.
- **Use:** state supply-and-disposition balances for regional calibration of total flows.

### 5.8 Weekly Natural Gas Storage Report
- **URL:** https://ir.eia.gov/ngs/ngs.html [V]
- **Files:** `/ngs/wngsr.csv`, `.json`, `.txt`, `ngshistory.xls`, `ngsstats.xls` and `cvhistory.xls` (sampling variability since April 2015).
- **Regions:** East, Midwest, Mountain, Pacific, South Central (salt and non-salt). A three-region archive covers 1993–2015.
- **Schedule:** Thursdays at 10:30 ET, with holiday shifts (e.g. 2026-11-25).
- **Use:** an exogenous weekly signal for market and storage agents; a validation target for the twin's aggregate storage behaviour.

### 5.9 Petroleum Supply Monthly: movements by pipeline between PADDs
- **URL:** https://www.eia.gov/petroleum/supply/monthly/ [V]. The August 2026 data was released 2026-10-30.
- **Movement tables:** all modes; **pipeline**; tanker and barge; rail; crude by all modes; net movements.
- **Feeder surveys** [V]:

  | Form | Covers |
  |---|---|
  | EIA-812 | Monthly product pipeline report: product stocks and pipeline movements |
  | EIA-813 | Monthly crude oil report: stocks by PADD, Cushing, Alaska in transit, movements, storage capacity |
  | EIA-814 | Monthly imports |
  | EIA-815 | Monthly bulk terminal report |
  | EIA-817 | Monthly tanker and barge movements |
  | EIA-800 / 810 / 820 | Refinery reports (weekly / monthly / annual) |

- **Use:** **calibrates PADD-level crude and product pipeline flows**, e.g. PADD 2 to PADD 3 crude, the corridor Keystone and Marketlink serve, and PADD 3 to PADD 1 products, Colonial's corridor.
- **Limitation:** PADD granularity only, with no pipeline names (EIA-812 and EIA-813 respondent data are confidential).

### 5.10 Refinery Capacity Report
- **URL:** https://www.eia.gov/petroleum/refinerycapacity/. The refinery-level file is `refcap26.xlsx` (capacity as of 2026-01-01; released 2026-06-26) [V].
- **Tables:** Table 9 gives crude receipts by transport mode, **including pipeline**. Tables 11–13 list new, shut-down and sold refineries. Individual refinery files go back to 1994.
- **Use:** demand nodes for crude lines and supply nodes for product lines, with capacity by refinery.

### 5.11 Company-level imports (EIA-814)
- **URL:** https://www.eia.gov/petroleum/imports/companylevel/ [V]
- **Files:** monthly `/archive/2026/2026_MM/data/import.xlsx`; annual `impaYYd.xlsx` (2016–2025) and `.xls` (1986–2015).
- **Fields:** importing company, port of entry, processing company, product, country, quantity, sulfur, API gravity [U].
- **Use:** Canadian crude imports by port and company, a proxy for shipper volumes on cross-border lines such as Keystone, Enbridge Lakehead and Express.

### 5.12 U.S. Energy Atlas and legacy map layers
**Status:** the infrastructure layers are **no longer publicly served** through ArcGIS [V].
- **The public EIA ArcGIS org** (`services7.arcgis.com/FGr1D95XCGALKXqM`) lists only shale plays, basins, PADDs, census and storage regions.
- **Gated services:** the following return HTTP 499 "Token Required":
  - `NaturalGas_InterIntrastate_Pipelines_US_EIA`, `HGL_Pipelines_US_EIA`, `CrudeOil_Pipelines_US_EIA`, `PetroleumProduct_Pipelines_US_EIA`
  - `NaturalGas_ProcessingPlants_US_EIA`, `Petroleum_Refineries_US_EIA`, `LNG_ImportExportTerminals_US_EIA`, `PetroleumProduct_Terminals_US_EIA`
- **Legacy zips still download**, from `https://www.eia.gov/maps/map_data/<name>.zip` [V]:

  | Layer | Last-Modified |
  |---|---|
  | NG pipelines (2.95 MB) | 2020-04-27 |
  | HGL, crude and product pipelines; LNG terminals | 2020-04-27 |
  | Processing plants | 2020-01-10 |
  | Trading hubs | 2020-07-09 |
  | Underground storage | 2022-01-31 |
  | Refineries; product terminals | 2022-02-03 |

- **Unofficial mirror:** "Natural_Gas_Interstate_and_Intrastate_Pipelines_1" on a Federal_User_Community ArcGIS org (fields TYPEPIPE, Operator, Status; last edited 2025-12-04) [V].
- **No compressor-station or border-crossing layer** from EIA was found. Compressor stations survive in HIFLD mirrors (§7).
- **Use:** the first-pass geometry for the network graph (pipelines with operator name and interstate/intrastate type). Snap EBB points and state-to-state crossings to it. Treat it as approximate: the EIA lines are digitised at small scale.

### 5.13 EIA API v2 and bulk files
- **URL:** `https://api.eia.gov/v2/<route>/data?api_key=...`. Documentation: https://www.eia.gov/opendata/documentation.php [V]
- **Key:** free. It must be sent as a query parameter; `DEMO_KEY` is rejected.
- **Limits:**
  - 5,000 rows per JSON response (300 for XML); page with `offset` and `length`.
  - About 9,000 requests an hour, and under 5 per second in bursts [S].
- **Routes:**
  - Seen in the API browser: `electricity/rto`, `natural-gas/prod`, `petroleum/pri` [V].
  - Expected: `natural-gas/{pri,stor,move,sum,cons}`, `petroleum/{sum,move,stoc,crd,pnp}` [U].
  - The legacy `/v2/seriesid/{id}` lookup still works [V].
- **Bulk:** `https://www.eia.gov/opendata/bulk/manifest.txt`, with NG.zip, PET.zip, ELEC.zip and AEO2026.zip, updated twice a day [V].
- **Use:** the machine path for all EIA time series. Prefer the bulk ZIPs for backfill.

### 5.14 Gas–electric coordination: EIA-930, EIA-860, EIA-923
- **EIA-930 Hourly Electric Grid Monitor** [V]
  - Files: `https://www.eia.gov/electricity/gridmonitor/sixMonthFiles/EIA930_{BALANCE|INTERCHANGE|SUBREGION}_YYYY_{Jan_Jun|Jul_Dec}.csv`.
  - Content: hourly net generation from natural gas by balancing authority (BA), about 1 day behind.
  - History: from July 2015 (fuel mix from July 2018). API route: `electricity/rto`.
- **EIA-860 (2025 data, released 2026-09-10)** [V]
  - **The plant file includes "Natural Gas LDC Name" and "Natural Gas Pipeline Name 1/2/3"**, plus pipeline notes and gas or LNG storage flags.
  - Identifiers: plant code, utility ID, BA code.
  - The names are free text, so match them fuzzily to pipeline operators.
- **EIA-923, Page 5 fuel receipts and costs** [V]
  - Supplier (pipeline names appear, e.g. "Tennessee Gas Pipeline"), primary and secondary transportation mode, and **natural gas supply and delivery contract type** (firm or interruptible).
  - Monthly; the September 2026 data was released 2026-11-24.
- **Use:**
  - Builds the power-plant demand nodes on each pipeline (EIA-860 pipeline names), with hourly gas-burn shapes (EIA-930) and monthly receipts (EIA-923).
  - The firm/interruptible split calibrates power shippers' contracting behaviour, which is essential for scenarios like Winter Storm Uri or Elliott.

### 5.15 EIA prices and trade by border point
- **Henry Hub daily spot:** https://www.eia.gov/dnav/ng/hist/rngwhhdD.htm, from 1997, released weekly [V].
  - Source: "Refinitiv, an LSEG business"; futures prices come from NYMEX [S].
  - Redistribution limits on the third-party data are not stated [U].
- **Gas exports by point of exit:** `https://www.eia.gov/dnav/ng/ng_move_poe2_a_epg0_enp_mmcf_m.htm`, monthly [V].
  - 22 exit points to Mexico are listed (e.g. TX Rio Bravo, Roma, Clint; AZ Douglas; CA Otay Mesa), along with the Canadian points.
  - An import counterpart by point of entry exists (e.g. Port of Morgan, MT) [U for the exact series path].
- **Use:** cross-border boundary conditions for Northern Border, Alliance, Great Lakes and the South Texas pipelines into Mexico.

### 5.16 Further EIA notes
- The "About U.S. natural gas pipelines" pages moved to an archive path [V].
- Watch for further programme cuts. Wrap each EIA fetch with a freshness monitor.

---

## 6. PHMSA (pipeline safety regulator)

**Access note:** `www.phmsa.dot.gov` blocks scripts. The file paths below were verified through Wayback captures taken May to October 2026 [V-wb]. `primis`, `npms` and `pvnpms` answer scripts normally [V].

### 6.1 Annual report data
- **URL:** https://www.phmsa.dot.gov/data-and-statistics/pipeline/gas-distribution-gas-gathering-gas-transmission-hazardous-liquids (redirected from the older ".../distribution-transmission-gathering-lng-and-liquid-annual-data"). Files are under `/sites/phmsa.dot.gov/files/data_statistics/pipeline/` [V-wb].
- **Files:**

  | System | Files |
  |---|---|
  | Gas distribution | `annual_gas_distribution_2010_present.zip`, `_2004_2009`, `_1970_2003` |
  | Gas transmission and gathering | `annual_gas_transmission_gathering_2010_present.zip` (about 110 MB), `_2001_2009`, `_1970_2000` |
  | Hazardous liquid | `annual_hazardous_liquid_2010_present.zip`, `_2004_2009` |
  | LNG | `annual_liquefied_natural_gas_2010_present.zip` |
  | Underground natural gas storage (UNGS) | `annual_underground_natural_gas_storage_2017_present.zip` |
  | Reporting-regulated gas gathering | `annual_reporting_regulated_gas_gathering_2022_present.zip` |

- **Format:** the current ZIPs hold one XLSX per year (2010–2025), "Data Fields" PDFs, and CSVs per form part from 2017 on (e.g. `GT AR 2025 Part A to D.csv` through `Part T.csv`). The landing page wrongly says TXT.
- **Data dictionaries (in the ZIPs):**

  | Form | Covers | Revisions |
  |---|---|---|
  | F 7100.2-1 | Gas transmission and gathering | 2014, 2023 |
  | F 7000-1.1 | Hazardous liquid | 2023 |
  | F 7100.1-1 | Gas distribution | 2021, 2023 |
  | F 7100.4-1 | UNGS | 2022 |
  | F 7100.3-1 | LNG | — |
  | F 7100.2-3 | Reporting-regulated gas gathering | 2022 |

- **Key fields:**
  - `REPORT_YEAR`, `REPORT_NUMBER`, `SUPPLEMENTAL_NUMBER`, **`OPERATOR_ID` (OPID)**, commodity, interstate/intrastate.
  - Part B: miles in high-consequence areas (HCA) and by class location.
  - Part D: miles by material and coating.
  - Part H: miles by nominal size, from 4 inches or less to 58 inches or more, **by state**, onshore and offshore.
  - Later parts cover decade of installation, integrity-management assessments and repairs, leaks, and percentage of specified minimum yield strength (SMYS) [U for exact part letters].
- **Frequency and lag:** annual, due 15 March. The 2025 data was online by 2026-05-01, and files are refreshed monthly as supplements arrive.
- **Granularity:** operator by state; some parts are operator-level only. **No geometry.**
- **License:** public domain [U].
- **Limitations:** form revisions in 2014, 2021 and 2023 break column continuity.
- **Use:**
  - **Seeds the pipe-attribute distributions** for each operator in the twin: miles by diameter, decade, material, coating, class location and HCA.
  - Supplies the denominators for incident rates (incidents per 1,000 mile-years).
  - Shows integrity-management assessment intensity by method (ILI, hydrotest, direct assessment).
- **Verification:** [V-wb]

### 6.2 Incident and accident data, flagged files, 20-year trends
- **Raw incidents:** `.../distribution-transmission-gathering-lng-and-liquid-accident-and-incident-data` [V-wb]
  - Files:
    - `incident_gas_transmission_gathering_jan2010_present.zip`
    - `accident_hazardous_liquid_jan2010_present.zip`
    - `incident_gas_distribution_jan2010_present.zip`
    - `incident_liquefied_natural_gas_jan2011_present.zip`
    - `accident_gravity_reporting_regulated_jul2020_present.zip`
    - `incident_type_r_reporting_regulated_gas_gathering_may2022_present.zip`
    - Older blocks go back to 1970 (pre-1986 for hazardous liquid).
  - Format: tab-delimited TXT plus a fields PDF.
  - Key fields:
    - `REPORT_NUMBER`, `OPERATOR_ID`, `LOCAL_DATETIME`, `LOCATION_LATITUDE` and `LOCATION_LONGITUDE`, `NRC_RPT_NUM`, county.
    - Commodity released, volumes, ignition and explosion, fatalities and injuries, shutdown and restart times, cause and sub-cause, costs.
    - Pipe attributes at the failure: diameter, wall thickness, SMYS, install year, MAOP versus pressure at failure [U for exact list].
  - Lag: reports are due within 30 days, followed by supplemental and final reports.
- **Flagged files:** `PHMSA_Pipeline_Safety_Flagged_Incidents.zip`. They add harmonised cause categories, serious and significant flags, and costs in current-year dollars. They exclude gravity lines, reporting-regulated-only hazardous liquid gathering and Type R gathering [V-wb].
- **20-year trends:** `.../pipeline-incident-20-year-trends` [V-wb].
- **Use:**
  - **Calibrates incident rates by cause, by asset age, diameter and class, and by commodity.**
  - Release-size and cost distributions; time-to-restart distributions for outage simulation.
  - Coordinates support spatial validation against hazard layers (§11).
- **Verification:** [V-wb]

### 6.3 Pipeline Data Mart (PDM)
- **URL:** public portal (Oracle OBIEE) at `https://portalpublic.phmsa.dot.gov/PDMPublicReport?...`. Index: `.../pipeline-safety-data-report-index` [V-wb]
- **Contents:**
  - Operator search and operator dashboards.
  - Incident trends (serious, significant, all).
  - Infrastructure reports: miles and facilities from 2010, by state down to operator; bare steel; inventory by decade.
  - Hazardous liquid performance measures; state programme metrics; safety programme search.
- **Access:** interactive only. No API; a bare request returns 406.
- **Use:** a cross-check for the totals you compute from the raw annual files.
- **Verification:** [V-wb]

### 6.4 Enforcement
- **URL:** https://primis.phmsa.dot.gov/enforcement-data/ [V]
- **Case types:** corrective action orders (CAO), safety orders (PSO), notices of probable violation (NOPV), warning letters (WL), notices of amendment (NOA). Also civil penalties and case status.
- **Bulk file:** `https://primis.phmsa.dot.gov/enforcement-documents/PHMSA%20Pipeline%20Enforcement%20Raw%20Data.txt` [V]
  - Tab-delimited, about 2 MB, Last-Modified 2026-11-03. Covers cases opened from 2002.
  - Data dictionary: `/enforcement-data/Enforcement%20Data%20Dictionary.pdf`.
- **Fields:**
  - `CPF_Number` (e.g. `32026022NOPV`), `Operator_ID`, region, pipeline type, how the issue was discovered.
  - Cited regulations, violation category.
  - Proposed, assessed and collected penalties; about 15 milestone dates.
  - **`Report_Number`, which links to the incident report.**
- **Limitations:** records from 2001 and earlier are incomplete. Third-party excavation cases are a separate set (data as of 2020).
- **Use:** calibrates the regulator agent: inspection-to-violation rates, penalty size by category, case duration, and the link between incidents and enforcement.
- **Verification:** [V]

### 6.5 National Pipeline Mapping System (NPMS)
- **Public Map Viewer:** https://pvnpms.phmsa.dot.gov/PublicViewer/ [V]
  - No account needed. Limited to 1:24,000 scale and one county at a time. Covers gas transmission, hazardous liquid, LNG plants and breakout tanks; **not distribution or gathering**.
  - Outputs may be redistributed.
  - A national map view was added in May 2025.
- **Public downloads,** listed at https://www.npms.phmsa.dot.gov/GeneralPublic.aspx [V]:
  - **`/Documents/NPMS_Active_Pipe_County_Mileage.xlsx`** (data as of 2026-11-09): miles of gas transmission and hazardous liquid pipe by county FIPS, and a sheet of **county FIPS × OPID × operator × commodity × miles** with public-awareness contacts (about 15.5k rows).
  - `NPMS_Active_LNG_Plants_by_County.xlsx`.
  - HCA input data: populated areas and navigable waterways (`/PopulationData.aspx`), and coastal ecological areas (`/CoastalEcoUSAData.aspx`, v3, August 2026).
  - Operator lookup by state, county or ZIP: `/FindWhosOperating.aspx` [S].
- **Restricted (PIMMA):** the line geometry [V].
  - Federal officials can see the whole nation; state officials their state; local officials their county; operators only their own lines. Contractors need a sponsor. Multi-factor authentication is mandatory.
  - Outputs are controlled unclassified information (CUI); only NPMS staff may redistribute them.
- **Attributes in the viewers:** `OPID, OPER_NM, SYS_NM, SUBSYS_NM, PLINE_ID, DIAMETER, COMMODITY, INTERSTATE, STATUS_CD, QUALITY_CD, MILES` and others [V].
- **Changes:** new standards apply to calendar 2026 data, due 2027. They add `MATERIAL, CLASS, COATED, PIPE_JOIN, ILI_ABLE, GAS_HCA, GAS_MCA, GAS_ASSESS` and others, all restricted [V].
- **Use:** the county mileage file is **the best public constraint on route location**. Every system's simulated route should give matching miles per county for each OPID. The populated-area and waterway HCA inputs feed consequence modelling.
- **Verification:** [V]

### 6.6 Operator IDs, safety programmes, leading indicators
- **OPID list:** `https://www.phmsa.dot.gov/data-and-statistics/pipeline/pipeline-operators-opids`. Current file: `/sites/phmsa.dot.gov/files/2026-10/Pipeline%20Operators%20-%20OpIDs.xlsx` (the dated folder in the path changes with each upload) [V-wb].
  - About 17.2k rows: Operator ID, business name, status and status date, and flags by system type (GD, GG, GT, HL, LNG, UNGS, GRRHL, RRGG).
- **Also on the source-data page:**
  - Safety programme data: the primary OPID per programme, filed since 2012.
  - **Leading indicators:** safety-related condition reports and integrity-management notifications [V-wb].
- **Use:** the OPID spine; SRCRs as a near-miss signal for calibration.

### 6.7 Special permits
- **URLs:** `https://www.phmsa.dot.gov/pipeline/special-permits-state-waivers/special-permits-issued`, plus pages for withdrawn or expired and for denied permits [S].
- **Content:** dockets numbered `PHMSA-YYYY-NNNN`, on regulations.gov. The process is under 49 CFR 190.341.
- **Use:** permits name specific segments and their conditions (e.g. Class location changes, alternative MAOP), so they are public engineering detail on named segments.
- **Verification:** [S]

### 6.8 State programmes
- **Sources:**
  - State programme performance metrics (a PDM report built with NAPSR, updated 2026-04-14) [V-wb].
  - State picker and map: https://primis.phmsa.dot.gov/stakeholder-comms/states/ [V].
  - The old per-state statistics pages now redirect, so they are retired.
  - Annual state programme evaluation PDFs, per state for gas and hazardous liquid [S].
- **Use:** inspection intensity and staffing of intrastate regulators (the state regulator agent).

### 6.9 Integrity-management FAQs and guidance
- **Status:** the legacy FAQ pages (`primis.phmsa.dot.gov/gasimp/faqs.htm`, `/iim/faqs.htm`) now redirect to the primis home page. Current content is at https://primis.phmsa.dot.gov/stakeholder-comms/IM/ [V]. Where the FAQ text now lives is [U]; use Wayback for the legacy text.
- **Use:** rule logic for the integrity-management workflow of the integrity agent: assessment intervals, repair condition timelines (immediate, 60-day, 180-day), HCA identification.

### 6.10 Mileage and facilities
- **URL:** `.../pipeline-mileage-and-facilities` (updated 2026-07-28) [V-wb]
- **Series start years:** gas distribution, transmission and gathering 1984; hazardous liquid 2004; LNG 2010; UNGS 2017; reporting-regulated gas gathering 2022.
- **Use:** national totals for sanity checks.

---

## 7. HIFLD, DHS, CISA and TSA

### 7.1 HIFLD Open (retired) and its mirrors
- **Status:**
  - Taken offline 2025-08-25/26.
  - DHS and NAPSG transition slides said most layers would stay with the agencies that produced them and a few would move to HIFLD Secure. The slide PDF now returns 404 [S].
- **Pipeline-related layers that existed:**
  - Natural gas pipelines (from EIA)
  - Crude and petroleum-product pipelines
  - HGL pipelines
  - **Natural gas compressor stations**
  - Processing plants
  - POL terminals
  - Storage fields
  - LNG terminals [S/U]
- **Mirrors:**

  | Mirror | Location and format | Notes | Tag |
  |---|---|---|---|
  | **Source Cooperative (SeerAI)** | https://source.coop/seerai/hifld. Spatially sorted GeoParquet plus `hifld-dataset-inventory.csv`; subpaths such as `/hydrocarbon-gas-liquid-pipelines` and `/natural-gas-processing-plants` | CC BY 4.0; created 2025-11-17 | [V]/[S] |
  | DataLumos (ICPSR) | e.g. HIFLD natural gas pipelines, DOI 10.3886/E239743V1; FGDB, GeoJSON, GPKG | Returns 403 to scripts | [S] |
  | Data Rescue Project portal | https://portal.datarescueproject.org/ (POL terminals, processing plants, pipelines) | — | [S] |
  | Brown University Library | Globus endpoint (`github.com/Brown-University-Library/geodata_usgovt_backup`) | — | [V] |
  | Third-party ArcGIS servers | Compressor-station layer still served (e.g. NASA, City of El Paso) | Unofficial | [S] |

- **Limitations:**
  - Frozen 2025 snapshots.
  - Attribution varies; several layers originally came from commercial data under a licence, so check each layer's metadata.
  - The pipeline lines are essentially the 2020 EIA vintage.
- **Use:** **compressor station point locations** (snap them to Form 2 pages 508–509 station names); processing plants; terminals.

### 7.2 HIFLD Secure
- **URL:** https://www.dhs.gov/hifld (updated 2025-09-04) [V].
- **Access requirements:**
  - a homeland-security mission need;
  - a Geospatial Information Infrastructure (GII) account (non-DHS users need a DHS-authorised Login.gov account);
  - a MyHIFLD profile;
  - a signed Data Use Agreement.
- **Contents:** commercially licensed and for-official-use-only (FOUO) data.
- **Use:** **not usable** for a public gym.

### 7.3 TSA and CISA
- **TSA:** leads on pipeline security, through the Security Directive Pipeline-2021-01 and -02 series. The directives are security-sensitive information (SSI); no asset data is published [U].
- **CISA:** publishes advisories (ICS advisories, the Known Exploited Vulnerabilities catalogue); no pipeline asset data [U].
- **Use:** cyber-event scenario design only.

---

## 8. U.S. Department of Energy

### 8.1 LNG export authorisations and monthly trade reports
The LNG programme now sits in DOE's **Hydrocarbons and Geothermal Energy Office (HGEO)**, formerly under the Office of Fossil Energy and Carbon Management.

- **Natural Gas Imports and Exports Monthly:** https://www.energy.gov/hgeo/articles/natural-gas-imports-and-exports-monthly-2026 [V]
  - The September 2026 package was posted 2026-11-23, so the lag is about two months.
  - Contents:
    - a summary XLSX (from January 2000);
    - import, export and re-export detail;
    - LNG export detail from 2016, by terminal, cargo, destination, price and volume [U for column list];
    - a PDF.
- **Summary of LNG Export Applications (long-term):** PDF editions dated 3.4.26, 6.17.26 and 9.30.26 [S].
  - Example path: `energy.gov/sites/default/files/2026-09/Summary%20of%20LNG%20Export%20Applications_9.30.26_1.pdf`.
  - The docket index has moved to `hgeo.energy.gov/app/docketindex` [S].
- **Status of the export pause:**
  - The pause began in January 2024.
  - DOE issued its export study 2024-12-20 and its response to comments 2025-05-19.
  - Approvals to export to countries without a free-trade agreement resumed in 2025 (e.g. Order 5292 on 2025-05-29) [S].
- **Use:**
  - Demand nodes at LNG feedgas points, with monthly volumes.
  - Approved capacity is an upper bound on export-terminal demand.
  - Pair with EBB feedgas delivery points.

### 8.2 CESER situation reports and EAGLE-I power outage data
- **CESER situation reports:** the historical list on the site ends with Hurricane Dorian (2019); some 2020 reports were posted as articles. **No 2025–26 situation reports were found.** `/ceser/situation-reports` returns 404 [V].
  - Winter Storm Fern (2026) shows up only as emergency orders under section 202(c) of the Federal Power Act [S].
- **EAGLE-I outage data (ORNL):** annual public datasets of county-level customers without power, at 15-minute intervals [S/V]:

  | Years | Identifier |
  |---|---|
  | 2014–2022 | DOI 10.13139/ORNLNCCS/1975202 |
  | 2023 | DOI 10.13139/OLCF/2297398 |
  | 2024 | OSTI 2500278 |
  | 2025 | DOI 10.13139/ORNLNCCS/3012826 (released 2026-02-19) |

  - The live EAGLE-I platform appears to be for government partners only [U].
- **Use:** power-outage forcing for compressor stations driven by electric motors and for gas-electric interdependency scenarios.

---

## 9. Offshore: BOEM and BSEE (Outer Continental Shelf)

### 9.1 BSEE Data Center
- **URLs:** https://www.data.bsee.gov/. Raw data: `/Main/RawData.aspx` [V]
- **Files** (delimited ASCII in ZIPs; most refreshed daily):

  | Topic | Files |
  |---|---|
  | Pipelines | `/Pipeline/Files/PipeLocRawData.zip`, `PipePermRawData.zip`, `RowDescRawData.zip` |
  | Pipeline ASCII page | Pipeline Masters (`pplmastdelimit.zip`), Histories (`2100delimit.zip`), Locations (`localldelimit.zip`), historic as-built (`pplochistdelimit.zip`) |
  | Platforms and structures | `/Platform/Files/PlatStrucRawData.zip` |
  | Incidents | `/Other/Files/IncInvRawData.zip` |
  | Incidents of non-compliance (INCs) | `/Company/Files/INCSRawData.zip` |
  | Decommissioning cost estimates | `/Leasing/Files/DecomCostEstRawData.zip` |
  | Companies | `/Company/Files/CompanyRawData.zip` |
  | Other | Production (twice a month), wells |

- **Pipeline Masters (43 fields):**
  - `SEGMENT_NUM`, `SEG_LENGTH`
  - origin and destination name, area code, block and lease
  - approval, construction, abandonment and **hydrotest** dates
  - `STATUS_CODE`, `PPL_SIZE_CODE`, `ROW_NUMBER`, `PROD_CODE`
  - `FACIL_OPERATOR` (a company number), **`MAOP_PRSS`**
  - water depths; leak-detection and bidirectional flags
- **Regions:** "GOAR" (Gulf of America) plus Pacific (`/Main/PacificPipeline.aspx`). No Alaska pipeline data was seen.
- **Limitations:** no explicit platform complex ID in the pipeline file; join on area, block and name.
- **Use:**
  - **The only free US dataset with segment-level MAOP, size, product and hydrotest dates.**
  - Ideal for an offshore gathering or transmission sub-twin.
  - Decommissioning-cost priors.
  - Pair INCs and incidents with the company number to calibrate inspection outcomes.
- **Verification:** [V]

### 9.2 BOEM mapping data
- **URLs:** https://www.data.boem.gov/Main/Mapping.aspx (files updated 2026-11-03; coordinates NAD27) [V]
- **Files:** `/Mapping/Files/ppl_arcs.zip` (pipeline shapefile), `Pipelines.gdb.zip`, `platform.zip`, `Platforms.gdb.zip`.
- **Regional index:** https://www.boem.gov/oil-gas-energy/mapping-and-data.
- **Limitations:** federal waters (the Outer Continental Shelf) only. Lines in state waters fall to PHMSA or the states.
- **Use:** offshore geometry, joined to BSEE masters by segment number.

---

## 10. EPA (emissions and compliance)

### 10.1 Greenhouse Gas Reporting Program (GHGRP): FLIGHT, Envirofacts and Subpart W
- **URLs:**
  - FLIGHT: https://ghgdata.epa.gov/ghgp/main.do [S].
  - Data sets: https://www.epa.gov/ghgreporting/data-sets (updated 2026-07-30; **RY2023 is the latest public year**) [V].
- **Envirofacts API:** `https://data.epa.gov/efservice/ghg.pub_dim_facility/year/equals/2023/1:3/CSV` (JSON also works) [V].
  - Returns `facility_id` (the GHGRP facility ID), `frs_id`, NAICS, `reported_industry_types` (e.g. `W-TRANS`), parent company, latitude and longitude.
  - **Queries for 2024 and 2025 return nothing.**
  - Subpart W detail tables `ghg.ef_w_*` [U].
- **Subpart W industry segments:**
  - onshore production; offshore production; gathering and boosting; processing
  - **transmission compression**; **transmission pipelines**
  - underground storage; LNG storage; LNG import/export; distribution [U list]
- **Regulatory status:**
  - The September 2025 proposal would end 46 source categories. For Subpart W, distribution would end after RY2024 and the other segments would pause until RY2034. **Not final** [S].
  - The RY2025 deadline has moved to 2027-03-10 [V].
  - The 2024 Subpart W amendments took effect for RY2025 [S].
- **Use:**
  - Facility-level CO2, CH4 and N2O for compressor stations (transmission compression) and for transmission pipelines (reported by operator).
  - Calibrates methane intensity and blowdown and venting behaviour.
  - Combustion emissions cross-check the Form 2 compressor fuel volumes.

### 10.2 ECHO (enforcement and compliance)
- **URLs:** https://echo.epa.gov/tools/web-services [V]
- **Services:** facility search across all data and for the Clean Air Act, Clean Water Act and RCRA, plus detailed facility reports, in JSON or XML.
  - Example: `https://echodata.epa.gov/echo/echo_rest_services.get_facilities?output=JSON&p_st=WY&p_ncs=486210` (NAICS 486210 is pipeline transportation of natural gas) [V].
- **Bulk:** `https://echo.epa.gov/files/echodownloads/echo_exporter.zip` [V].
- **Key:** FRS registry ID [U].
- **Use:** environmental compliance events for compressor stations and terminals (air permit violations) for the compliance agent.

### 10.3 Methane Super Emitter Program
- **URL:** https://echo.epa.gov/trends/methane-super-emitter-program/data-explorer [V]
- **Content:** only notifications from before the rule extending implementation to 2027-01-22. No CSV.
- **Status:** rescission was proposed 2026-10-29 [S]. The 2024 OOOOb/c methane rules were revised in April 2026 and are being litigated [S].
- **Use:** marginal. A scenario hook for "third-party satellite detection" events.

### 10.4 GHG Inventory and National Emissions Inventory
- **GHG Inventory (GHGI):** the 1990–2023 edition, with Annex 3.6 on natural gas systems, is the latest EPA edition found; no official 1990–2024 edition was located [S].
  - **Use:** national emission factors by segment (e.g. per compressor station, per mile).
- **National Emissions Inventory (NEI):** the 2020 NEI is the latest full edition [U]. Point-source records give compressor-station NOx and CO, plus engine counts in some states.

---

## 11. Geospatial and environmental context (risk and consequence layers)

### 11.1 USGS 3D Elevation Program (3DEP)
- **URLs:** https://www.usgs.gov/3d-elevation-program/about-3dep-products-services [V]
- **TNM Access API:** `https://tnmaccess.nationalmap.gov/api/v1/products?datasets=...&bbox=...&outputFormat=JSON` [V].
  - It returns S3 links such as `https://prd-tnm.s3.amazonaws.com/StagedProducts/Elevation/13/TIFF/current/n30w096/USGS_13_n30w096_YYYYMMDD.tif`.
- **Products:** seamless DEMs at 1 m (cloud-optimised GeoTIFF), 1/3 arc-second and 1 arc-second; lidar point clouds; a dynamic ImageServer.
- **License:** public domain.
- **Use:** elevation profiles along routes. These feed hydraulics (static head) and drain-down volumes for liquid releases, and identify slopes that matter for geohazards.

### 11.2 NHD, NHDPlus HR and the 3D Hydrography Program
- **Status:** NHD, WBD and NHDPlus HR are **frozen**, kept for reference only [V].
- **Legacy access:** services at `hydro.nationalmap.gov/arcgis/rest/services/{nhd,wbd,NHDPlus_HR}/MapServer`; staged downloads at `prd-tnm.s3.amazonaws.com/.../StagedProducts/Hydrography/`.
- **Successor, 3DHP:**
  - Web services: https://3dhp.nationalmap.gov/ (elevation-derived hydrography added quarterly; last updated October 2026).
  - Annual download: ScienceBase `6930876ed4be027594fed169` [V].
- **Use:** **water crossings** (count, HDD candidates, scour risk), downstream transport of liquid releases, and unusually sensitive areas (USA) and HCA proxies.

### 11.3 USGS landslide inventory and susceptibility
- **Dataset:** Landslide Inventories across the United States, **version 3.0** (February 2025), DOI 10.5066/P14AJF8I. Points and polygons as GPKG, SHP or CSV, with a new landslide-type field [S].
- **Susceptibility map tool:** https://www.usgs.gov/tools/us-landslide-inventory-and-susceptibility-map [S].
- **Limitations:** heterogeneous source inventories; many records lack dates.
- **Use:** the prior for geohazard incidents (earth movement), a known driver of failures in Appalachian pipelines.

### 11.4 USGS National Seismic Hazard Model and earthquake catalogue
- **Seismic hazard model:** the revised 2023 50-state model (CONUS.2023.R2), DOI 10.5066/P14VGAV4, page dated 2026-08-18. It gives hazard curves on a 0.05° grid for peak ground acceleration (PGA), peak ground velocity (PGV) and 21 spectral periods [V].
- **Earthquake catalogue (ComCat):** `https://earthquake.usgs.gov/fdsnws/event/1/query?format=geojson&...`, capped at 20,000 events per query [V].
- **Use:** seismic load scenarios; induced seismicity near saltwater disposal (Permian and Oklahoma) for gathering systems.

### 11.5 NRCS SSURGO, gSSURGO and Soil Data Access: soil corrosivity
- **Endpoint:** `POST https://sdmdataaccess.sc.egov.usda.gov/Tabular/post.rest` with body `{"query":"<T-SQL>","format":"JSON+COLUMNNAME"}` [V].
  - Portal: https://sdmdataaccess.nrcs.usda.gov/.
  - Down nightly from about midnight to 02:00 Mountain time. `INFORMATION_SCHEMA` queries are denied, so work from the documented schema.
- **Pipeline-relevant attributes,** verified by live queries on Harris County, TX (survey area TX201) [V]:

  | Table | Column | Meaning / use |
  |---|---|---|
  | `component` | **`corsteel`** | Risk of corrosion of **uncoated steel** (Low/Moderate/High). External corrosion prior. |
  | `component` | **`corcon`** | Risk of corrosion of **concrete**. Casings, weights, foundations. |
  | `component` | `drainagecl`, `hydgrp`, `frostact`, `comppct_r`, `majcompflag` | Drainage class, hydrologic group, frost action, component share |
  | `chorizon` | `lep_r` | Linear extensibility (shrink–swell): pipe stress, coating damage |
  | `chorizon` | `ph1to1h2o_r`, `ec_r`, `caco3_r`, `gypsum_r`, `claytotal_r` | pH, conductivity (a resistivity proxy), carbonates, sulfates, clay |
  | `muaggatt` | `wtdepannmin`, `wtdepaprjunmin`, `flodfreqdcd`, `flodfreqmax`, `drclassdcd` | Depth to water table, flood frequency (buoyancy, washout) |
  | `comonth` / `cosoilmoist` | `flodfreqcl`, `floddurcl`; `soimoistdept_r` where `soimoiststat='Wet'` | Monthly flooding; seasonal water table |
  | `corestrictions` | `reskind`, `resdept_r` | Bedrock and hardpan depth (trenching cost) |

- **Freshness:** survey areas re-saved as recently as 2026-10-26; annual refresh.
- **Bulk:** gSSURGO and gNATSGO (FGDB and rasters; gNATSGO is also on Microsoft Planetary Computer) [S].
- **Limitations:** components within a map unit have no location of their own, so you must aggregate (by dominant component or weighted). Ratings are categorical.
- **Use:** **attaches external-corrosion susceptibility and water-table attributes to each segment.** Combined with coating type and decade of installation from the PHMSA annual report, this gives a per-segment corrosion hazard model, calibrated against PHMSA external-corrosion incident rates.

### 11.6 NOAA weather and climate
- **Climate Data Online API v2:** `https://www.ncei.noaa.gov/cdo-web/api/v2/...`. Requires a token (5 requests a second, 10k a day) [V/S].
- **Access Data Service v1:** no key needed, e.g. `https://www.ncei.noaa.gov/access/services/data/v1?dataset=daily-summaries&stations=USW00012960&...&format=csv` [V].
- **GHCN-Daily bulk:** https://www.ncei.noaa.gov/pub/data/ghcn/daily/ and `s3://noaa-ghcn-pds/csv.gz/<year>.csv.gz` [V].
- **Storm Events Database:** https://www.ncei.noaa.gov/pub/data/swdi/stormevents/csvfiles/ (`StormEvents_details-ftp_v1.0_dYYYY_c*.csv.gz`) [V].
- **Hurricane tracks:**
  - HURDAT2: https://www.nhc.noaa.gov/data/hurdat/ (Atlantic 1851–2025) [V].
  - IBTrACS v04r01: CSV under `.../ibtracs/v04r01/access/csv/` [V].
- **Forecasts:** `api.weather.gov` `/points/{lat},{lon}` returns forecasts and alerts. No key, but a User-Agent header is required; no history [V].
- **Degree days:** NOAA Climate Prediction Center (CPC), `https://ftp.cpc.ncep.noaa.gov/htdocs/degree_days/weighted/daily_data/YYYY/`. Population-weighted heating degree days (HDD) by state and climate division, updated daily [V].
- **Use:**
  - HDD drives LDC and residential demand on delivery nodes.
  - Storm events and hurricane tracks drive Gulf Coast outage and force-majeure scenarios.
  - Temperature drives compressor efficiency and ground temperature.

### 11.7 FEMA National Flood Hazard Layer
- **URLs:** https://www.fema.gov/flood-maps/national-flood-hazard-layer. Map Service Center: https://msc.fema.gov/ (county and state GIS downloads). REST: https://hazards.fema.gov/arcgis/rest/services/public/NFHL/MapServer [V].
- **Layers:** flood hazard zones, base flood elevations, levees, LOMRs and others.
- **Attributes:** `FLD_ZONE`, `SFHA_TF` [U].
- **Limitations:** gaps where only paper flood maps exist [U].
- **Use:** buoyancy, washout and scour risk at crossings; restoration-time multipliers.

### 11.8 Census TIGER/Line and population
- **TIGER/Line:** https://www2.census.gov/geo/tiger/ (TIGER2024–TIGER2026). Includes 2020 blocks (`tl_2025_SS_tabblock20.zip`), roads, rails and linear water [V].
- **Census API:** **requires a free key** [V].
  - Example query: `.../data/2020/dec/pl?get=P1_001N,H1_001N&for=block:*...`.
- **Limitations:** 2020 block counts carry disclosure-avoidance noise [U].
- **Use:** **class location proxies** (dwellings within 660 ft along each mile, per 49 CFR 192.5) and HCA potential impact radius counts. Combine block housing units with building footprints. **Roads and rails** give crossing counts and third-party damage exposure.

### 11.9 USACE
- **National Inventory of Dams:** `https://nid.sec.usace.army.mil/api/nation/csv` and `/gpkg` ("Data Last Updated 2026-11-20") [V].
- **National Levee Database:** https://levees.sec.usace.army.mil/. Export method unclear (POST) [V-partial].
- **Navigable Waterway Network:** distributed through the BTS National Transportation Atlas Database (NTAD) on ArcGIS Hub (DOI 10.21949/1520809). Updates are uncertain after 2025; PHMSA uses the commercially navigable subset for HCA [S].
- **Regulatory permits:** the Regulatory Request System (https://rrs.usace.army.mil/rrs) and ORM public interface respond, but their content and export are [U]. Pipelines are typically authorised under Nationwide Permit 12.
- **Use:** dam-break and levee exposure; navigable-water crossings (an HCA trigger for liquids lines).

### 11.10 BLS Quarterly Census of Employment and Wages
- **URL:** `https://data.bls.gov/cew/data/api/{year}/{qtr}/industry/{naics}.csv`. Verified for NAICS 4862 and 486 [V].
- **Fields:** establishments, monthly employment and total wages by county and ownership.
- **Use:** headcount and wage priors for the twin's workforce model (NAICS 4861 crude pipelines, 4862 gas, 4869 products).

---

## 12. Accident investigations: NTSB and CSB
- **NTSB CAROL:** https://carol.ntsb.gov/ [V]
  - Pipeline investigations from 2010 to present.
  - Exports: "Download Data (JSON)" and "Download Summary (CSV)". No API.
  - Investigation dockets: https://data.ntsb.gov/Docket/Forms/searchdocket.
  - Reports take 12–24 months.
- **CSB:** https://www.csb.gov/investigations/ (current `?Type=1`, completed `?Type=2`) [V].
  - Recommendations: 1,061 in total, 129 open. No CSV export.
- **Use:** rich narratives for scenario design (e.g. San Bruno, Merrimack Valley, Marshall MI). Failure-mode sequences give agents realistic cascades: detection lag, control-room decisions, shutdown timing.

---

## 13. State agencies

### 13.1 Summary: which states offer free bulk data

| State / agency | Pipeline GIS | Wells and production bulk | Pipeline safety data | Cost | Tag |
|---|---|---|---|---|---|
| **TX RRC** | **Free county shapefiles**, updated twice a week | Free (CSV, EBCDIC, ASCII, JSON) | Query portal only | Free | [V] |
| NM OCD / PRC | None found | Free anonymous FTP (XML extracts), monthly | Not published (use PHMSA) | Free | [V] |
| OK OCC | None | Free nightly well CSV and shapefile; production is at the Tax Commission | Not published | Free | [V] |
| ND DMR / NDIC | PDF maps (ND Pipeline Authority) | **Subscription: $100 or $500 a year** (2026); stats free | — | Paid | [V] |
| CO ECMC | **Flowlines restricted** (token-gated) | Free (Access database zip, spills, well shapefile) | Spills data | Free | [S]/[V] |
| PA DEP / PUC | None; permits searchable in eFACTS | Free on-demand exports | Act 127 registry list only | Free | [V] |
| LA Conservation and Energy | None public | SONRIS query and export | Not published | Free | [V] |
| OH ODNR / PUCO | None | Free XLSX by year | Not published | Free | [S] |
| WV DEP / PSC | None | Free annual XLSX (1985–2025) | Not published | Free | [V] |
| WY WOGCC | WSGS map datasets | Data Explorer CSV export | — | Free | [V] |
| CA CalGEM / OSFM / CPUC | **OSFM hazardous liquid GIS restricted to government** | Free (WellSTAR, data.ca.gov, file request) | CPUC gas incident dashboard | Free | [V]/[S] |

### 13.2 Texas Railroad Commission (the richest state source)
- **Bulk data hub:** https://www.rrc.texas.gov/resource-center/research/data-sets-available-for-download/. Files are served from `mft.rrc.texas.gov`; everything is free, with no registration [V].
- **Pipeline shapefiles:** https://mft.rrc.texas.gov/link/c7cbab0c-afe2-4f6f-91ae-e6ed7d3a7ab6 [V]
  - 255 zips named `pipelineNNN.zip`, where NNN is the county FIPS code; dated 11/27/26 and updated twice a week.
  - Coordinates: NAD27 latitude/longitude.
  - Fields (read from a February 2025 county mirror, not an RRC schema file) [V]:
    - `TPMS_ID`, **`OPS_ID` (PHMSA OPID)**, **`P5_NUM`** (6-digit operator number), `OPER_NM`, `SYS_NM`, `SUBSYS_NM`
    - **`T4PERMIT`** (5-digit permit number), `DIAMETER` (outside diameter, inches)
    - `COMMODITY1–3`, `INTERSTATE`, `STATUS_CD`, `SYSTYPE`, `COM_CARRIE`, `NPMS_SYS_I`, `LENGTH`
  - Field dictionary: the Digital Map Manual (OGA094).
  - The operator-submitted "megarule" attributes (material, MAOP, SMYS) are **not** in the public schema [S/inference].
  - The FAQ says the data is intended for internal use and makes no claim of accuracy.
  - **Use:** the **best free US pipeline geometry**, including intrastate and gathering lines. The `OPS_ID` + `P5_NUM` + `T4PERMIT` fields give a ready-made crosswalk between PHMSA OPID, Texas P-5 and permit.
- **T-4 permits:** filings through 2015 are imaged (keyword search); from 2015 they are in the Pipeline Online Permit System (POPS). No bulk table; periodic "New permits as of [date]" PDFs [V/S].
- **Other bulk files:**

  | File | Format and cadence |
  |---|---|
  | P-5 organisations | EBCDIC/ASCII, monthly |
  | P-4 certificates of authorisation | Monthly; links each lease to its gatherer or purchaser |
  | Production Data Query dump | CSV, monthly, 1993 onward |
  | Full wellbore | Weekly |
  | Drilling permits (W-1) | Nightly |
  | Completions | Nightly |
  | R-3 gas processing plants | JSON (EBCDIC retired 2025-08-25) |
  | P-1/P-2 gas disposition | ASCII/EBCDIC |

  [V]
- **Pipeline safety:** "Find an Inspection" (https://apps.rrc.texas.gov/portal/s/inspections) and "Find an Incident" are query-only [V].
- **Gas utility tariffs:** PDFs under `rrc.texas.gov/media/gastariffs/`; Gas Utilities Docket (GUD) records are searchable [S].
- **Use:** an intrastate or gathering sub-twin in the Permian. P-4 links production leases to gatherers; R-3 gives processing plants.

### 13.3 New Mexico
- **OCD data hub:** https://www.emnrd.nm.gov/ocd/ocd-data/ [V]
  - Anonymous FTP with full XML table extracts, monthly: wells, pools, production, other volumes. The hostname appears only in an image; you need an FTP client.
  - OCD Geospatial Hub: https://ocd-hub-nm-emnrd.hub.arcgis.com/
  - Imaging server; data dictionary.
  - Identifiers: API number, OGRID (operator) [U], pool code.
- **PRC Pipeline Safety Bureau:** https://www.prc.nm.gov/pipeline-safety-bureau/ [S]. No dataset published; use PHMSA data and PHMSA's evaluations of the state programme.
- **Use:** Delaware Basin supply forcing; New Mexico gas capture (C-115B venting and flaring) [U].

### 13.4 Oklahoma Corporation Commission
- **Data page:** https://oklahoma.gov/occ/divisions/oil-gas/oil-gas-data.html [V]
- **Files:** `rbdms-wells.csv` and `RBDMS_WELLS.zip`, both nightly; incident archive `ogcd-incidents.csv`, daily; intents to drill; completions; operator and purchaser lists; underground injection (UIC) volumes.
- **Production:** held by the Oklahoma Tax Commission; public lookup through OkTAP [V].
- **Pipeline Safety Department:** regulates more than 258 intrastate gas operators and 33 hazardous liquid operators. No dataset [S].

### 13.5 North Dakota
- **DMR / NDIC Oil and Gas Division:** https://www.dmr.nd.gov/oilgas/ [V]
  - Subscriptions: Basic $100 a year (well index and well production, including vented and flared volumes) and Premium $500 a year (downloads), from 2026-01-01.
  - Free: monthly production report PDFs, statistics (monthly from 1980; `Gas1990ToPresent.xls`), GIS map server.
- **North Dakota Pipeline Authority:** https://northdakotapipelines.com/ [V]
  - PDF maps of crude, gas, NGL and products pipelines (2019–2023).
  - `ndpa-website-data.xlsx` (November 2026).
  - Gas plant intake and NGL output; monthly "Director's Cut" briefings with gas capture statistics.
- **Use:** Bakken gas capture and flaring dynamics; crude takeaway (the Dakota Access corridor).

### 13.6 Colorado Energy and Carbon Management Commission (ECMC, formerly COGCC)
- **Download pages:** https://ecmc.colorado.gov/data-maps-reports/downloadable-data-documents, plus a flowline page (`/flowline-download`) [S].
  - Production: annual, as a zipped Access database (1999 onward).
  - `SPILLS.zip`; daily well shapefile.
- **Flowlines:** operators register them on Form 44 with geometry, diameter, fluid, material and status. **The public ArcGIS service returns "Token Required"**; the full GIS goes only to local-government designees under a confidentiality agreement [V/S].
- **Use:** DJ Basin gathering flowline incident context, through the spills data.

### 13.7 Pennsylvania
- **DEP oil and gas reports:** https://www.pa.gov/agencies/dep/data-and-tools/reports/oil-and-gas-reports.html [V]
  - Exports through GreenPort: production (unconventional wells monthly, conventional annually), well inventory, compliance, waste.
  - SSRS reports at `cedatareporting.pa.gov`.
  - Pipeline permits (Chapter 102 and 105, erosion and sediment control) are searchable in eFACTS only. Per-project pages are on the Pennsylvania Pipeline Portal (e.g. NESE) [S].
- **PUC Act 127 registry:** https://www.puc.pa.gov/pipeline-safety/act-127-pipeline-act/ [V]
  - 169 operators; only code, name and status are public.
  - Miles by class and county are filed but not published.
- **Use:** Marcellus/Utica gathering operator universe; production forcing.

### 13.8 Louisiana Department of Conservation and Energy (renamed 2025-10-01)
- **SONRIS:** https://sonlite.dnr.state.la.us/ords/r/sonris_pub/sonris_public/home [V]
  - Interactive reports export to Excel or CSV.
  - Production by lease unit (LUW) from 1977.
  - No bulk dump.
- **Pipelines Section:** https://www.dce.louisiana.gov/page/pipelines-section [V]
  - Covers intrastate gas, CO2 and hazardous liquid pipeline safety for more than 400 operators.
  - No public list, inspection data or GIS.
- **Use:** Haynesville supply; intrastate hub context (Henry Hub is in Louisiana).

### 13.9 Ohio
- **ODNR production:** XLSX files [S]. Horizontal wells quarterly (2020 to 2026 Q2); combined production by year (2010–2024). Fields include API number, owner, oil, gas and brine.
- **PUCO:** regulates intrastate gas pipeline safety, including gathering (OAC 4901:1-16).
- **Ohio Power Siting Board:** cases for gas pipelines longer than 500 ft, wider than 9 in and above 125 psi.
- No GIS.

### 13.10 West Virginia
- **DEP Office of Oil and Gas:** https://dep.wv.gov/oil-and-gas/databaseinfo/Pages/default.aspx [V]
  - Annual production XLS/XLSX, 1985–2025, with about a year's lag.
  - Horizontal well (H6A) quarterly files.
  - Stale well-location zip (2016); TAGIS map.
- **PSC Gas Pipeline Safety:** rules in 150 CSR 4. No dataset [S].

### 13.11 Wyoming
- **WOGCC** (name unchanged): https://wogcc.wyo.gov/ [V]
  - WYDE Data Explorer (https://dataexplorer.wogcc.wyo.gov/) exports CSV.
  - The legacy `pipeline.wyo.gov` host is a historical name; it is not pipeline data.
- **Wyoming State Geological Survey (WSGS):** 2025 oil and gas fields release (DR-2025-11, gdb and shp), including "hydrocarbon infrastructure" updates [V]. Whether it includes a pipeline layer is [U]. The 2019 oil and gas map used data from the Wyoming Pipeline Authority [S].

### 13.12 California
- **CalGEM:** https://www.conservation.ca.gov/calgem/Online_Data [V]
  - WellSTAR public search and dashboard.
  - File request at https://filerequest.conservation.ca.gov/ (some SQL Server .BAK files).
  - data.ca.gov layers: wells, facilities, underground gas storage.
  - The pipelines page is for operators only.
- **OSFM Pipeline Safety and CUPA Division:** https://osfm.fire.ca.gov/divisions/pipeline-safety-and-cupa [S]
  - The state pipeline mapping system is **restricted to government users**.
  - Operator annual reports go through a portal.
- **CPUC Gas Safety and Reliability Branch:** https://www.cpuc.ca.gov/regulatory-services/safety/gas-safety-and-reliability-branch [S]
  - Incident dashboard; annual gas incident report; notices of probable violation.
- **Use:** Aliso Canyon-type storage scenarios (CalGEM underground gas storage layer); California LDC context.

### 13.13 Cross-state resources
- **FracFocus:** `https://www.fracfocusdata.org/digitaldownload/FracFocusCSV.zip`, updated five days a week, disclosures from 2011. Terms prohibit altering the data [V].
- **RBDMS:** the backend for the Oklahoma and Ohio systems [V/S].
- **PHMSA state programme evaluations:** per-state PDFs [S].

---

## 14. Open, NGO and academic aggregations (plus SEC)

### 14.1 PUDL (Catalyst Cooperative)
- **Documentation:** https://docs.catalyst.coop/pudl/en/latest/ [V, via GitHub source].
- **Data viewer:** https://data.catalyst.coop/, the "PUDL Data Viewer": preview, CSV export up to 5M rows, Parquet links [V].
- **Cleaned sources:** FERC Form 1 and 714, EIA-176, -191, -860, -861, -923 and -930, PHMSA gas, EPA CEMS and others [V].
- **Raw only (converted with minimal processing):** **FERC Forms 2, 6 and 60** [V]:

  | Form | DBF years | XBRL years |
  |---|---|---|
  | Form 2 | 1996–2020 | 2021–2024 (2025 archived) |
  | Form 6 | 2000–2020 | 2021–2024 |
  | Form 60 | 2006–2020 | 2021–2024 |

  Release v2026.8.0 added 2025 data for Forms 2 and 6 as raw tables [S].
- **PHMSA gas:** 1970–2025. **Cleaned tables exist only for distribution operators**; transmission and gathering are not cleaned [V].
- **EIA-176:** 1997–2024 (`core_eia176__yearly_*`). **EIA-191:** 2014–2026. **EIA-757A:** 2012, 2014, 2017 [V].
- **Access:**
  - Parquet: `s3://pudl.catalyst.coop/{nightly|stable|vYYYY.MM.N}/<table>.parquet`.
  - SQLite over HTTPS: `https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/nightly/ferc{2,6}_{dbf,xbrl}.sqlite.zip`.
  - DuckDB: `ferc{1,2,6,60,714}_xbrl.duckdb`.
  - Also on AWS Open Data, Zenodo (concept DOI 10.5281/zenodo.3653158) and Kaggle (refreshed weekly) [V].
  - **`pudl.sqlite` is deprecated and ends in 2027.**
- **License:** outputs CC-BY-4.0; raw inputs are public domain [V].
- **Use:** **the fastest route to 25 years of Form 2 and Form 6.** Start from `ferc2_xbrl.duckdb` and `ferc2_dbf.sqlite` and build your own cleaned compressor-station, gas-account and revenue tables. Consider contributing them back upstream.

### 14.2 Global Energy Monitor (GEM)
- **Gas tracker (GGIT):** https://globalenergymonitor.org/projects/global-gas-infrastructure-tracker/ [V]
  - 4,158 gas transmission pipelines (about 1.5M km) and 1,268 LNG terminals.
  - Pipelines last released November 2025; LNG terminals October 2026.
  - Excel plus GeoJSON, GPKG and SHP.
- **Oil tracker (GOIT):** crude and NGL pipelines; routes in GeoJSON and GPKG only [V]. The page is internally inconsistent about the latest release date.
- **Status values:** proposed, construction, shelved, cancelled, operating, idle, mothballed, retired.
- **Location accuracy:** flagged as exact or approximate.
- **Access:** a download form with reCAPTCHA [S].
- **License:** "CC BY 4.0 unless otherwise noted"; there is a process for requesting commercial exemptions [S].
- **Related:** project wiki at https://www.gem.wiki; ownership in the Global Energy Ownership Tracker (GEOT).
- **Limitations:** excludes distribution and gathering; geometry is coarse.
- **Use:** project status history and ownership chains; proposed projects for the growth-option set; cross-check of capacity.

### 14.3 OpenStreetMap and OpenInfraMap
- **Tagging:** `man_made=pipeline` with `substance`, `operator`, `usage` (transmission, distribution, gathering), `diameter` and `pressure` [V].
- **Global fill rates** (taginfo, 2026-11-27) [V]:
  - 386k pipeline ways in total.
  - substance 64%, operator 34%, usage 28%, diameter 22%, pressure 2.5%.
  - US imports show diameters in inches and `source=NHD` tags.
- **Access:**
  - Geofabrik US extract: `https://download.geofabrik.de/north-america/us/us-latest.osm.pbf` (12.3 GB).
  - Overpass API.
- **License:** **ODbL**. Derived databases must be shared alike, which matters if you redistribute the twin's network.
- **OpenInfraMap** (https://openinframap.org) renders OSM data; it has no bulk download (paid exports are sold through Infrageomatics) [V].
- **Use:** geometry gap-fill, especially for gathering lines; treat it as low confidence.

### 14.4 NGOs and data rescue
- **Pipeline Safety Trust:** https://pstrust.org/
  - Monthly incident dashboard, a Shiny app built on the PHMSA flagged files from 2010, last updated November 2024.
  - State scorecards. No exports [V].
- **FracTracker Alliance:** ArcGIS map of PHMSA incidents, 2010 to January 2025; no download [V].
- **Oil Change International:** reports only; no public pipeline dataset found [S].
- **HIFLD mirrors:** see §7.1. The Public Environmental Data Partners (PEDP) archive catalogue is at https://screening-tools.com/archived-data [V].
- **Use:** narrative and cross-checks only; ingest from the primary PHMSA files.

### 14.5 SEC EDGAR (corporate parents and MLP history)
- **APIs** [V]:
  - `https://data.sec.gov/submissions/CIK##########.json`
  - `https://data.sec.gov/api/xbrl/companyfacts/CIK##########.json`
  - Full-text search: `https://efts.sec.gov/LATEST/search-index?q=...`
- **Requirements:** a declared User-Agent header (use a generic project name and an admin contact, not personal details), and at most 10 requests a second [S].
- **Identifiers:** CIK; LEI where filed.
- **Use:**
  - Parent-company financials: ONEOK, Williams, Kinder Morgan and Energy Transfer file 10-Ks; TC Energy and South Bow file 40-Fs [U].
  - Segment EBITDA, capital expenditure and contract tenor disclosures.
  - Old MLP 10-Ks (e.g. TC PipeLines LP, Spectra Energy Partners) give pipeline-level detail.

---

## 15. Market data (free versus paid)

| Source | What is free | Restrictions | Tag |
|---|---|---|---|
| EIA spot prices | Daily Henry Hub (and other hubs and products), released weekly; API | Sourced from LSEG; redistribution terms not stated | [V]/[S] |
| CME Group | Delayed settlements viewable after midnight Central | FTP retired in 2024; end-of-day data now chargeable; IP blocks on scripted access; **no redistribution without a licence** | [S]/[V] |
| CFTC Commitments of Traders | **Fully free**: `https://publicreporting.cftc.gov/resource/<id>.json`. Legacy futures-only `6dca-aqww` (from 1986); disaggregated `72hh-3qpy` (from 2006); disaggregated combined `kh3c-gbw2`; TFF `gpe5-46if`. Contract codes: NAT GAS NYME `023651`, WTI-PHYSICAL `067651` | None; no token needed | [V] |
| ICE | No free end-of-day tier found | Subscription | [S] |
| NGI, S&P Platts, Argus | Daily and bidweek indices | **Paid**; NGI site returns 403 | [S]/[V] |
| Mexico CNE | Natural gas price index, 2017–2026 (datos.gob.mx) | Open | [V] |
| CER (Canada) | Gas export prices by port (monthly) | OGL | [V] |

**ISO/RTO gas-electric data** [V/S]:

| Operator | Access | Gas-relevant data |
|---|---|---|
| PJM | Data Miner 2 UI is public; the API needs an account and a key (`api.pjm.com/api/v1/gen_by_fuel` returns 401). Redistribution needs membership. | Generation by fuel |
| ERCOT | `api.ercot.com` requires registration, a subscription key and an ID token | Fuel mix, outages |
| CAISO | OASIS (`oasis.caiso.com/oasisapi/SingleZip`) and `caiso.com/outlook/current/fuelsource.csv`, **no auth** | Fuel mix, prices |
| NYISO | `mis.nyiso.com/public/csv/rtfuelmix/YYYYMMDDrtfuelmix.csv`, **no auth** | Real-time fuel mix |
| MISO | `public-api.misoenergy.org`, **no auth** | Fuel mix, LMPs (Chicago-area burn for Northern Border) |
| ISO-NE | `webservices.iso-ne.com` needs an ISO Express account | Fuel mix; gas-constrained winter |
| SPP | Marketplace public files; URL unverified | — |

- **Gas-electric coordination postings** for each ISO are [U].
- **Use:**
  - Prices: EIA weekly spot plus your own basis model. Fit regional basis to EIA's citygate and regional series.
  - Positioning: CFTC COT for speculative-positioning features.
  - Power: ISO fuel mix gives hourly gas-burn shapes for power-plant delivery nodes.
  - Do not build on CME, ICE or Platts redistribution.

---

## 16. Canada (with a short Mexico note)

### 16.1 Canada Energy Regulator (CER): the best free pipeline data in North America
All CER open-data CSVs use the **Open Government Licence – Canada**. There are 85 CER datasets; they can be listed through the CKAN API at `https://open.canada.ca/data/api/3/action/package_search?fq=organization:cer-rec` [V].

- **Pipeline Profiles:** https://apps.cer-rec.gc.ca/PPS/en/pipeline-profiles [V]
  - 26 pipelines:
    - Oil (16): Enbridge Mainline, Trans Mountain, **Keystone**, Express, Cochin, Southern Lights, Line 9, Trans-Northern and others.
    - Gas (10): NGTL, TC Canadian Mainline, **Foothills**, **Alliance**, Westcoast, M&NP, TQM, Vector and others.
  - Interactive only; use the CSVs below.
- **Throughput and capacity:** https://open.canada.ca/data/en/dataset/dc343c43-a592-4a27-8ee7-c77df56afb34 [V]
  - 24 files at `https://www.cer-rec.gc.ca/open/energy/throughput-capacity/{name}-throughput-and-capacity.csv` (e.g. `ngtl`, `tcpl-mainline`, `enbridge-mainline`, `keystone`, `alliance`, `foothills`, `westcoast`).
  - Separate `apportionment.csv`.
  - Granularity: **gas daily, oil monthly**, 2006-01 to 2026-09.
  - Updated quarterly (last modified 2026-11-24).
  - Gas columns: date, company, pipeline, **key point, latitude, longitude**, direction of flow, trade type, capacity (1000 m³/d), throughput (1000 m³/d and GJ/d). The dictionary mislabels the capacity units.
  - Oil columns: product, nameplate capacity, available capacity, reason for variance. **Keystone alone has committed and uncommitted volumes, from January 2023.**
  - Key points have names and coordinates but **no numeric IDs**.
- **Incidents:** `https://www.cer-rec.gc.ca/open/incident/pipeline-incidents-comprehensive-data.csv` (DOI 10.35002/nb1p-vw48) [V]
  - 102 columns, 2008 to 2026-10.
  - Fields: incident number (`INC2023-134`), type, company, pipeline, province, latitude and longitude, substance, volume released, cause and contributing factor categories.
  - **Pipe attributes at the failure:** nominal pipe size (NPS), kilometre post, material, grade, wall thickness, maximum operating pressure (MOP), install year, coating, cathodic protection, last inspection.
- **Tolls:** `https://www.cer-rec.gc.ca/open/tolls/{pipeline}-tolls.csv`, 26 files (DOI 10.35002/thbg-sy19), 2005-01 to 2026-06 [V].
  - Columns: date, entity, pipeline, **path**, service, product, **toll**, unit, **tariff number**, the tariff it replaces, REGDOCS link.
- **Financials:** `https://www.cer-rec.gc.ca/open/energy/pipeline-financials.csv` [V]
  - 24 pipelines, 2016–2025, long format.
  - Measures: revenue, expenses, net income, **rate base**, deemed and actual equity ratio, **ROE**, ATWACC, revenue requirement. Units are inconsistent.
- **Key attributes:** `https://www.cer-rec.gc.ca/open/energy/pipeline-attributes.csv` (parent, group, length, commodity, capacity, interconnects) [V].
- **Regulated company list:** `https://www.cer-rec.gc.ca/open/adjudication/regulated-company-list.csv`. Names only, split into Group 1 and Group 2. Keystone's Group 1 entity is now "South Bow GP (Canada) Ltd." [V].
- **Other CSVs** [V]:
  - Conditions (2010 onward, updated daily)
  - **Operations and maintenance activities** (2015 onward, monthly)
  - Notices of contamination (from August 2018)
  - Abandonment funding
  - Damage-prevention contraventions, compliance activities, non-compliances
- **Commodity statistics:** gas exports by port, monthly from 1985; crude exports by destination and type; NGL; LNG; rail. About 40–55 days' lag [V].
- **REGDOCS:** https://apps.cer-rec.gc.ca/REGDOCS. No API, but stable URLs: `/REGDOCS/Item/View/{id}` and `/File/Download/{id}` [V].
- **Use:**
  - **Calibrates daily utilisation** at the border key points that feed US systems (Foothills into Northern Border, Alliance into Alliance US).
  - Apportionment drives the crude-takeaway agents.
  - Tolls by path, plus rate base and ROE, provide a cost-of-service benchmark.
  - The incident file with pipe attributes trains the failure model better than PHMSA's file alone.

### 16.2 Alberta Energy Regulator (AER)
- **Pipelines:**
  - Catalogue page: https://www1.aer.ca/ProductCatalogue/557.html.
  - **Free daily Enhanced Pipeline Graphics File:** `https://static.aer.ca/prd/data/pipeline/Pipelines_SHP.zip` (168 MB, last modified 2026-11-27); also `Pipeline_Installations_SHP.zip`.
  - Monthly archives from 2020 cost $10 each [V].
  - Layout document (June 2025): `.../EnhancedPipeline_Layout.pdf`.
  - Fields:
    - `Licence_Number`, `Segment_Line_Number`, `Pipeline_Licence_Segment_Id` (stable across licence transfers), `Company_Name`, **`BA_CODE`** (Petrinex business associate)
    - segment length, status (operating, discontinued, abandoned, removed), from/to facility and location (LSD)
    - **H2S content**, **outside diameter, wall thickness, pipe type, grade, material, MOP, stress level, joint method**, internal and external protection
    - class location, HDD flag, substance [V]
  - Low-pressure distribution lines are excluded.
- **Statistical (ST) reports:** https://www.aer.ca/data-and-performance-reports/statistical-reports [V/S]

  | Report | Content | Cadence |
  |---|---|---|
  | ST98 | Alberta Energy Outlook | Annual |
  | ST3 | Monthly statistics | Monthly |
  | ST13 | Gas plants and gathering | — |
  | ST37 | Well list (current month free; history $10 each) | Monthly |
  | ST60 | Battery flaring and venting | Monthly |
  | ST102 | Facility list | Monthly |
  | ST100 | Pipeline construction notifications | Daily |

- **Incidents:**
  - Annual pipeline performance report (2016–2025 trends): https://www.aer.ca/data-and-performance-reports/industry-performance/pipeline-performance. Tableau only; no incident-level CSV. 2025 had 277 incidents, 38% from internal corrosion [V/S].
  - Compliance dashboard: https://www1.aer.ca/compliancedashboard/index.html (table downloads).
  - Field Surveillance inspection shapefile: `FIS_EDD_SHP.zip` [V].
- **License:** AER copyright and disclaimer terms, **not the Open Government Licence** [V].
- **Use:** **priors for joint distributions of segment attributes** (diameter × wall thickness × grade × MOP × install year × H2S × coating) across about 400k km of line. Use these distributions to synthesise US segment attributes where PHMSA gives only marginal totals.

### 16.3 BC Energy Regulator (BCER, formerly BC Oil and Gas Commission)
- **GIS:** https://data-bc-er.opendata.arcgis.com/ (permitted pipeline segments, rights-of-way, installations, facilities, wells) [V].
- **REST:** `https://geoweb-ags.bc-er.ca/arcgis/rest/services/PASR/PASR_PL_SEGMENT_LN/MapServer/0` [V]
  - Fields: project number, segment number, line type, length, status, proponent.
  - Covers lines approved since 2016-07-11 only.
  - Returns JSON, GeoJSON or PBF, 2,000 records per request.
- **Tables:** `https://iris.bcogc.ca/download/facindex.csv`, `facility_capacity.csv`, `well_index.csv`, `prod_csv.zip` [V].
- **Incidents:** map only, updated quarterly [V].
- **License:** a "BCER Open Data License" is cited [S], but the site footer says "All rights reserved", so the terms are unclear.

### 16.4 Saskatchewan Ministry of Energy and Resources
- **Licensed pipeline list (monthly XLSX, about 20 MB):** `https://publications.saskatchewan.ca/api/v1/products/82334/formats/94350/download` [V].
- **GIS:** `https://gis.saskatchewan.ca/egis/rest/services/Economy/Pipelines_and_Flowlines/MapServer` (layer 0 pipelines, layer 1 flowlines) [V]. Licence: Government of Saskatchewan Standard Unrestricted Use Data Licence [S].
- **Incidents:** IRIS incident report (from November 2015); GIS layer `Economy/Petroleum/MapServer/21`. The format changed in January 2026 [S].
- **Use:** the Bakken extension on the Canadian side; Enbridge and Westspur gathering.

### 16.5 Statistics Canada
StatCan HTML table pages return 403 to scripts; use the WDS API (`POST https://www150.statcan.gc.ca/t1/wds/rest/getCubeMetadata`) [V].

| Table | Content | Coverage | Status |
|---|---|---|---|
| **25-10-0086** | Natural gas supply and disposition, monthly | 2016 to 2026-09 | Current; replaces 25-10-0055, -0057, -0058 and -0059, which end 2025-12 |
| 25-10-0077 | Crude and product movements by mode, including pipeline | 2020 to 2026-09 | Current |
| 25-10-0063 | Crude supply and disposition | — | Current |
| 25-10-0075 | Inventories held by domestic transporters | 2020 to 2026-09 | Current |
| 25-10-0056 | Pipeline transport of oil, by pipeline | 2016–2019 | Stopped |
| 25-10-0038, -0067, -0035 | Long historical series | 1958–2016 | Inactive |

- **Lag:** about 7–8 weeks.

### 16.6 NRCan and NACEI
- **Energy Fact Book:** PDF only, at https://energy-information.canada.ca/en/energy-facts [S].
- **NACEI** (North American Cooperation on Energy Information): **frozen** (data from 2000 to 2017-08) [V].
  - Map service: `https://geoappext.nrcan.gc.ca/arcgis/rest/services/NACEI/energy_infrastructure_of_north_america_en/MapServer`.
  - Pipelines appear only as **border crossings**; it also has refineries, processing plants, LNG terminals and storage.
- **Use:** a trinational border-crossing node list.

### 16.7 open.canada.ca
- Hosts all the CER datasets above, searchable through the CKAN API (`package_search`, `package_show`); send a browser User-Agent header [V].

### 16.8 Transportation Safety Board (TSB)
- **Page:** https://www.bst-tsb.gc.ca/eng/stats/pipeline/data-2.html [V, read with curl]
- **Files:**
  - `PODSdb_MDOTW_VW_OCCURRENCE_PUBLIC.csv` (4.1 MB, last modified 2026-11-18)
  - `..._INJURIES_PUBLIC.csv`
  - a data dictionary CSV
- **Coverage:** from 1979 (pre-1990 records are "as-is"); updated monthly; federally regulated pipelines only.
- **Use:** occurrence-rate calibration on CER pipelines, cross-checked with CER incidents.

### 16.9 Mexico (brief)
- **Regulator:** the **CRE stopped operating on 2025-03-19**. Its functions passed to the **Comisión Nacional de Energía (CNE)**, a deconcentrated body of SENER. `gob.mx/cre` now redirects to `cre-historico`; `gob.mx/cne` is live [V/S]. CNE rules published in October 2026 allow pipeline transport permits of up to 30 years [S].
- **CNE on datos.gob.mx** (CKAN API at `https://www.datos.gob.mx/api/3/action/package_search`): dataset `gas_natural` (updated 2026-11-12) [V]. It includes maximum interruptible and capacity-charge tariffs for transport and storage systems, e.g. `https://repodatos.atdt.gob.mx/api_update/cne/gas_natural/gn_tra_alm_tm_cc.csv`, plus a price index for 2017–2026.
- **CENAGAS / SISTRANGAS** (the national gas transmission system operator and its integrated system):
  - Electronic bulletin: https://boletin-gestor.cenagas.gob.mx/. Sections cover gas quality, imbalances, simplified operating diagrams, nominations, fuel percentage, commercial capacity, secondary market, tariffs and open seasons. The page was last updated 2025-06-30, and some content may be behind a login [V].
  - datos.gob.mx CSVs (last updated 2025-08): injections and extractions by point from 2015; tariffs from October 2018.
- **SENER:**
  - Energy information system SIE (https://sie.energia.gob.mx/inicio): some series have stopped [V/S].
  - Quarterly CSV of gas transport and storage volumes and used and available capacity by permit holder (2026 Q2) [V].
- **US-side data:** EIA exports by point of exit to Mexico (§5.15).
- **Use:** boundary conditions at the South Texas, West Texas and Arizona border points; Mexican import demand as an exogenous sink.

---

## 17. (a) Entity identifiers across sources and how to crosswalk them

### 17.1 Identifier table

| Identifier | Issuer | Format / example | Where it appears | Crosswalk path | Confidence |
|---|---|---|---|---|---|
| **FERC CID** (company identifier) | FERC | `C000118` (Alliance Pipeline, US) | XBRL filings (feed field `CID`); Form 549B; Form 549D; **EBB location master lists (CID of the upstream or downstream entity)**; data.ferc.gov dataset 26 | CID → legal name → PHMSA OPID by normalised name plus state plus commodity. EBB interconnects give CID-to-CID edges directly. | High within FERC [V] |
| FERC DBF respondent ID | FERC (legacy Visual FoxPro) | Integer | Form 2 and Form 6 DBF files, 1996/2000–2020 (PUDL `ferc2_dbf`, `ferc6_dbf`) | Map to CID by name and year. PUDL does this only for Form 1, so build your own map for Forms 2 and 6. | Medium [U] |
| FERC docket number | FERC | `CP23-543-000` (certificate), `RP` (rates), `IS` (oil tariff), `OR` (oil complaint), `RM` (rulemaking) | eLibrary; EIA projects tracker ("Docket/Permit Number"); eTariff filings; NEPA schedule (dataset 27) | Direct join from EIA projects to FERC filings | High [V] |
| eLibrary accession number | FERC | `YYYYMMDD-NNNN` | eLibrary JSON API | Document key | High [V] |
| eTariff tariff / record IDs | FERC | Tariff ID, record ID, option code | eTariff XML | Join to CID through the filer | [U] |
| **PHMSA OPID** | PHMSA | Integer, up to 5 digits | PHMSA annual reports, incidents and enforcement (`OPERATOR_ID`); NPMS (`OPID`); NPMS county mileage; OPID list XLSX; **TX RRC shapefile `OPS_ID`** | OPID ↔ CID by name plus commodity plus states (the NPMS county footprint narrows matches). OPID ↔ TX P-5 directly through the RRC shapefile. | Medium–high [V] |
| PHMSA report and case numbers | PHMSA | Incident `REPORT_NUMBER`; enforcement `CPF_Number` (e.g. `32026022NOPV`) | Incident files; enforcement raw TXT (`Report_Number` links to the incident) | Incident ↔ enforcement directly | High [V] |
| NRC report number | U.S. Coast Guard National Response Center | Integer | PHMSA incidents (`NRC_RPT_NUM`) | Link to NRC release reports | [V] field; NRC data [U] |
| NPMS `PLINE_ID`, `SYS_NM`, `NPMS_SYS_I` | PHMSA / operators | Strings | NPMS viewer attributes; TX RRC shapefile | System-level join (TX) | [V] |
| EIA company ID (EIA-176) | EIA | Integer | NGQS; PUDL `core_eia176__*` | Name match to CID and OPID | Medium [V] |
| EIA plant code (ORIS) | EIA | Integer | EIA-860, EIA-923; EPA CAMD (PUDL `epacamd_eia` crosswalk) | 860 plant file "Natural Gas Pipeline Name 1–3" gives a **plant → pipeline (fuzzy name)** link | Medium [V] |
| EIA-191 storage field and EIA-757 plant identifiers | EIA | Names (757 has no public numeric ID in NGQS) | NGQS 191 and 757 | Match by name plus county to the PHMSA UNGS annual report, GHGRP and HIFLD points | Low–medium [V]/[U] |
| EIA balancing-authority code | EIA | e.g. `MISO`, `PJM`, `ERCO` | EIA-930; EIA-860 | Plant → BA → ISO data | High [V] |
| EPA GHGRP facility ID; FRS registry ID | EPA | 7-digit; 12-digit | GHGRP (Envirofacts), ECHO, NEI | GHGRP `W-TRANS` facilities ↔ compressor stations by latitude/longitude plus parent company | Medium [V] |
| SEC CIK; LEI | SEC; GLEIF | 10-digit, zero-padded; 20-character | EDGAR submissions JSON (includes `lei`) | Parent ↔ subsidiaries through 10-K Exhibit 21; Form 2 p.102 ("Control over respondent") names the parent | Medium [V]/[U] |
| **TX RRC P-5 operator number** | TX RRC | 6-digit | P-5 file; pipeline shapefile `P5_NUM`; T-4 permits; P-4 | P-5 ↔ OPID through the shapefile | High (TX) [V] |
| TX T-4 permit number | TX RRC | 5-digit | Shapefile `T4PERMIT`; POPS | Segment ↔ permit | High (TX) [V] |
| API well number | API / state agencies | 10–14 digits | State well and production files; FracFocus | Wells → leases (P-4) → gatherers | High [V] |
| NM OGRID | NM OCD | Integer | OCD data | Name match to OPID | [U] |
| AER licence + line number; `Pipeline_Licence_Segment_Id`; BA code | AER / Petrinex | e.g. licence number plus line number; BA code | AER pipeline shapefile; ST reports | BA code ↔ company name ↔ CER company | High (AB) [V] |
| BCER project and segment number | BCER | Integers | BCER REST service | Name ↔ CER company | [V] |
| Saskatchewan licence / authorization ID | SK Ministry | String | SK pipeline list and GIS | — | [V] |
| CER company name; REGDOCS item ID | CER | Legal name strings (**no numeric company ID**); numeric REGDOCS IDs | All CER CSVs; tolls CSV links to REGDOCS | Normalise names (spacing and accents differ) | Medium [V] |
| CER key point | CER | Name plus latitude/longitude (**no ID**) | Throughput CSVs | Spatial join to US border points (EIA point of entry, EBB location code) | Medium [V] |
| **NAESB / GISB entity common code** | NAESB, historically D-U-N-S (Dun & Bradstreet) | 9-digit DUNS, or a proprietary code the transportation service provider assigns | EBB transactional postings and 549B (shipper ID); nominations | NAESB's cross-reference file of common codes requires registration, and D&B lookup is proprietary, so **match on shipper names** | Low–medium [S] |
| **EBB location codes** (pipeline-proprietary) | Each pipeline | Typically numeric, e.g. 6–7 digits | Location master list; OAC; scheduled quantities; 549B points; transactional postings | Interconnect = (pipeline A location code) ↔ (pipeline B location code), matched by upstream/downstream CID, name, county and state. Validate against EIA state-to-state county pairs. | Medium [V] |
| BSEE segment number; ROW number; company number | BSEE | Integers | BSEE pipeline masters; BOEM `ppl_arcs` | Company number ↔ name ↔ OPID | Medium [V] |
| County FIPS | Census | 5-digit | NPMS county mileage; PHMSA incidents (county name); TX RRC file names; EIA state-to-state (county names) | Spatial backbone | High [V] |
| HUC (hydrologic unit) | USGS | 2–12 digits | WBD / 3DHP | Crossings by watershed | High [V] |
| GHCND station ID | NOAA | e.g. `USW00012960` | GHCN-Daily | Weather forcing by node | High [V] |
| CFTC contract code | CFTC | `023651` (NYMEX natural gas), `067651` (WTI physical) | COT | Market features | High [V] |
| Mexico CNE / CRE permit number | CNE | e.g. G/xxxxx/TRA/YYYY | CNE tariff CSVs; SENER capacity CSV | Name match | [U] |

### 17.2 Recommended crosswalk procedure
1. **Build a `company` master keyed by your own UUID.** Attach all of these to it: FERC CID, PHMSA OPID(s), EIA-176 ID(s), CIK of the ultimate parent, TX P-5, AER BA code, CER name, GHGRP parent names.
2. **Seed the CID ↔ OPID map by exact normalised-name matching.**
   - Strip suffixes such as "LLC", "LP" and "Company".
   - Then disambiguate with the commodity (gas transmission versus hazardous liquid) and with state overlap: Form 2 page 514 states against the NPMS county mileage states.
3. **Build `location` from EBB location master lists.**
   - The upstream/downstream CID field gives interconnect edges.
   - Connect pipeline-to-pipeline interconnects when both sides list each other's CID and their location names and counties match.
4. **Attach assets:**
   - compressor stations: Form 2 pages 508–509 names, matched to HIFLD-mirror points, GHGRP `W-TRANS` facilities and ECHO by name, county and latitude/longitude;
   - storage: EIA-191 fields;
   - power plants: EIA-860 plants with pipeline names, matched fuzzily.
5. **Keep every link with a match method and a confidence score.** The gym can then expose uncertainty to the agents rather than hide it.

---

## 18. (b) What public data cannot answer, and the best proxies

| Question the twin needs answered | Why it is not public | Best free proxies | Notes |
|---|---|---|---|
| Exact centreline geometry of US onshore pipe | NPMS lines are PIMMA/CUI; alignment sheets are CEII | TX RRC county shapefiles (TX only); EIA 2020 shapefiles; HIFLD mirrors; OSM; route maps in FERC EA/EIS documents; BOEM offshore; **NPMS county mileage as a hard constraint** | Simulate the route as a polyline that matches the miles in each county |
| Segment-level wall thickness, grade/SMYS, seam type, MAOP, install year, coating | Operator records; the new NPMS fields are restricted; Texas "megarule" fields are not public | PHMSA annual report marginals (miles by diameter, decade, material, coating, class, HCA); **AER shapefile joint distributions** (MOP, wall thickness, grade); CER incident pipe attributes; BSEE `MAOP_PRSS`; public parts of FERC certificate applications; special permits; pipe attributes in PHMSA incident reports | Synthesise attributes with copulas fitted to AER and CER, constrained to the PHMSA marginals |
| SCADA pressures and flows, line pack, intraday hydraulics | CEII / proprietary; Form 567 is CEII | EBB OAC and scheduled quantities for each cycle; design capacity; Form 2 p.518 peak deliveries; the 284.13(d)(2) peak-day filing; p.220 gas stored; hydraulic simulation from diameter, horsepower and elevation (3DEP) | Calibrate steady-state hydraulics to OAC and scheduled values at constraint points |
| Compressor unit models, heat rates, availability | Operator records | Form 2 pp.508–509 (units, certificated HP, fuel Dth, kWh, run hours, peak); GHGRP Subparts C and W; state Title V air permits (engine and turbine models; not centrally bulk) [U]; air-quality resource reports in FERC certificate filings | Fuel per HP-hour by station gives an effective heat rate |
| Shipper-level daily nominations and flows | Commercially confidential | EBB point-level scheduled quantities; 549B MDQ and points; capacity-release postings; EIA-923 monthly receipts by supplier and contract type; EIA-930 hourly gas burn | Allocate point flows to shippers in proportion to MDQ, with noise |
| Negotiated rate terms | Partly confidential | 549B negotiated-rate flag; rates in 284.13(b) transactional postings; negotiated-rate agreements filed in eTariff (often public); Form 2 p.313 discounted and negotiated revenue | — |
| Integrity data: ILI anomalies, cathodic protection surveys, dig results | Operator internal | PHMSA annual report integrity-management parts (miles assessed by method, repairs by condition class) [U part letters]; incident causes; CER O&M activities CSV; SSURGO `corsteel`; special-permit conditions | Build a latent "defect population" model calibrated to repair counts and incident rates |
| Station- or segment-level O&M and capital spending | Not reported below company level | Form 2 and Form 6 O&M accounts; Form 6 Page 700; rate-case cost-of-service exhibits and workpapers in eLibrary; CER financial CSV; GEM and EIA project costs | Allocate company totals by HP, miles and age |
| US crude and product nominations, apportionment, batch schedules, line-space value | Commercial | CER apportionment (Canada); Form 6 pp.600–601 throughput; EIA PSM inter-PADD movements; tariff proration rules; spot spreads (EIA) minus tariff as a line-space value proxy; line-space trades (paid: Platts, Argus) | — |
| Gas quality at each point | Partly posted | Gas quality postings on many EBBs; tariff quality specifications; CENAGAS gas quality (Mexico) | Start archiving early |
| Workforce, staffing, wages | Not by asset | BLS QCEW NAICS 4861, 4862, 4869 by county [V]; Form 2 pp.354–355 salaries and wages; p.352 pensions | — |
| Security and cyber incidents | TSA security-sensitive information; not disclosed | CISA advisories; news (e.g. Colonial 2021); none structured | Scenario design only |
| Gathering-line geometry and pre-2022 incidents | Type C gathering newly regulated (2022) | PHMSA reporting-regulated gas gathering annual data (2022+) and Type R incidents; TX RRC shapefile; PA Act 127 registry (names only); OSM `usage=gathering` | — |
| Actual (not estimated) project costs | Commercial | Form 2 p.216 CWIP and p.217; EIA projects tracker cost estimates; GEM | — |
| Storage reservoir engineering (deliverability curves, cushion behaviour) | Operator internal | EIA-191 capacity and deliverability; Form 2 pp.512–513; PHMSA UNGS annual report; tariff ratchets | — |
| Real-time daily and bidweek price indices | Licensed (NGI, Platts, ICE) | EIA weekly spot release; CME delayed settlements (view only); CFTC COT; Mexico CNE price index; ISO LMPs as a gas-burn proxy | — |
| Easements, landowner agreements, right-of-way widths | County records and CEII landowner lists | FERC certificate environmental reports (public sections); BSEE ROW records (offshore) | — |
| Leak-detection performance | Operator internal | "How detected" and detection-method fields in PHMSA accidents [U exact names]; CER incident "what happened" categories | — |

---

## 19. (c) Prioritised ingestion order for a first digital twin

### 19.1 Which real systems to model first

**Gas system: Northern Border Pipeline (NBPL)**
- **Basic facts:**
  - About 1,412 miles. It runs from the Saskatchewan border near Port of Morgan, MT, to the Chicago area [S].
  - Owned 50/50 by TC Energy and ONEOK; operated by TC Energy [S].
  - Capacity of about 2.3–2.5 Bcf/d and 17–19 compressor stations; **the sources disagree**, so resolve this with Form 2 pp.508–509 [S].
- **Why it suits a first build:**
  - It is linear, essentially a mainline with one large entry and few laterals, so hydraulics and capacity allocation are tractable.
  - **Its upstream boundary is observed daily for free.** The CER Foothills throughput and capacity CSV gives daily throughput at the export key point that feeds NBPL [V dataset; key-point name, probably "Monchy", is U]. EIA imports by point of entry (Port of Morgan) gives a monthly cross-check [U series path].
  - Its EBB is on TC eConnects (NBPL listed [V]), with a location master list, OAC and notices.
  - Form 2 and 3-Q come through the XBRL feed and PUDL raw tables; Form 549B through data.ferc.gov.
  - Its tariff is in eTariff.
  - It reports to PHMSA under an OPID (look it up).
  - **An active expansion docket (Bison XPress, CP23-543) gives fresh public engineering data** [S]: added compression, plus a capacity lease to WIC.
  - The downstream market (Chicago citygate, the MISO gas burn) has free data from EIA, MISO's public API and NOAA HDD.

**Gas alternates**
- **Northwest Pipeline (Williams):** the best scriptable EBB (1Line location data download and transactional reports [V]). It is bidirectional and has storage (Jackson Prairie, Plymouth LNG), so it is harder.
- **Alliance Pipeline:** US CID `C000118` [V]; a CER profile and daily throughput [V]. A rich-gas line with few stations, which makes it good for a cross-border, two-regulator twin. Ownership: Pembina-controlled after 2024 [U].
- **Transco:** the scale target for later work.

**Liquids system: Keystone Pipeline System (South Bow)**
- **Why it suits a first build:**
  - **The CER Keystone CSV has monthly throughput with committed and uncommitted volumes from January 2023** [V].
  - CER tolls and financial CSVs cover it [V].
  - FERC tariffs are public on South Bow's site and in eTariff: local 6.112.0 to 6.114.0 and joint international 7.41.0 to 7.44.0, with committed and uncommitted rate structures. One footnote exempts certain contract rates from the July 2026 index [S].
  - It files Form 6 and 6-Q and Page 700; look up the current CID in dataset 26, because the entity names changed after the spin-off [U].
  - PHMSA hazardous liquid annual data and **several well-documented releases** provide incident-model validation (2017 South Dakota, 2019 North Dakota, 2022 Kansas) [U details].
  - Demand-side context: EIA PSM PADD 2 to PADD 3 movements, Cushing stocks, refinery capacity, and EIA-814 company-level imports by port.
  - Marketlink (Cushing to the Gulf Coast), also South Bow, is a natural second segment.
  - Its Group 1 CER entity is "South Bow GP (Canada) Ltd." [V].

**Liquids alternate: Colonial Pipeline**
- A refined products line, owned 100% by Brookfield since about 2025-08-01 [S].
- It files Form 6 and Page 700 and has a long incident and enforcement record.
- Batching and line-space dynamics are not observable for free, so it suits a second build better.

### 19.2 Ingestion phases (each lists sources, then the artefact it produces)

**Phase 0: identity spine (1–2 days)**
- **Sources:**
  - FERC CID list (data.ferc.gov dataset 26; get an API key)
  - PHMSA OPID XLSX (via a browser or Wayback; the site blocks scripts)
  - EIA-176 company list (NGQS bulk CSV)
  - CER regulated-company list CSV
  - SEC CIKs for the parents (TC Energy, ONEOK, South Bow)
  - NPMS county-mileage XLSX
- **Artefact:** `company`, `operator_system` and `county_footprint` tables with confidence-scored links (§17.2).

**Phase 1: topology skeleton (week 1)**
- **Sources:**
  - **EBB location master list** for NBPL (and Keystone's tariff point list)
  - EIA state-to-state capacity
  - EIA 2020 pipeline shapefiles, plus the NG pipeline layer from the HIFLD/Source Cooperative mirror
  - HIFLD-mirror compressor stations
  - Form 2 pp.508–509 (stations, units, HP), p.514 (transmission lines) and p.518 (peak deliveries)
  - CER key points for the Canadian boundary
  - 3DEP elevations along the route
- **Constraint:** the route must reproduce NPMS county miles for each OPID.
- **Artefact:** a node/edge graph with capacities and elevations, with station nodes carrying units and HP.

**Phase 2: commercial layer (week 2)**
- **Sources:**
  - **Form 549B** history (dataset 34): the contract ladder by shipper, path and expiry
  - **eTariff XML**: rate schedules, fuel retention, GT&C rules for nominations, OFOs and penalties
  - 284.13(b) transactional and capacity-release postings, scraped forward
  - Form 2 p.299 (monthly quantity and revenue by rate schedule), pp.300–308 and p.313
  - For Keystone: tariffs plus the CER tolls CSV, and committed/uncommitted volumes
- **Artefact:** contracts, rates and rulebook tables. Calibration target: revenue by service by month (p.299).

**Phase 3: physical operations (weeks 2–3; start scraping on day 1)**
- **Sources:**
  - Daily EBB OAC, design capacity, scheduled quantities by cycle, and notices and OFOs (append-only archive)
  - CER Foothills daily throughput (boundary)
  - EIA imports by point
  - EIA-930, 923 and 860 for the downstream power load
  - NOAA HDD and GHCN for the weather
  - For Keystone: CER monthly throughput and apportionment, EIA PSM movements, Cushing weekly stocks
- **Calibration targets:**
  - Utilisation by point; peak days.
  - **Compressor fuel = Form 2 pp.508–509 fuel Dth ÷ p.520 deliveries**, checked against the tariff's fuel retention percentage.
  - L&U from p.520.

**Phase 4: financial layer (week 3)**
- **Sources:**
  - Form 2 / 3-Q XBRL (PUDL `ferc2_xbrl` and `ferc2_dbf` for 1996 onward): balance sheet, income statement, O&M by account (pp.317–325), depreciation, taxes, debt
  - Form 6 / 6-Q plus **Page 700** for Keystone: cost of service per barrel and barrel-mile, index ceiling with the 1.014290 multiplier history
  - Parent 10-K and 40-F filings (SEC APIs)
  - CER financial CSV (rate base, ROE)
  - Form 501-G (2017 snapshot)
- **Artefact:** company financial state and cost drivers (O&M per mile and per HP, fuel cost, return on rate base).

**Phase 5: safety, integrity and environment (weeks 3–4)**
- **Sources:**
  - PHMSA GT and HL annual reports for the OPIDs: miles by diameter, decade, material, coating, class, HCA; integrity-management assessments
  - PHMSA incidents (raw plus flagged, 2010 onward), enforcement raw TXT, special permits
  - CER and TSB incidents for the Canadian segments
  - **SSURGO `corsteel`, water table and flood frequency** along the route
  - USGS landslide inventory v3 and the seismic hazard model
  - 3DHP crossings; FEMA NFHL zones; Census blocks for class location; USACE navigable waterways and NID
  - GHGRP Subpart W/C (RY2023), ECHO compliance
- **Calibration targets:** incident rates by cause per 1,000 mile-years (national pool by asset cohort, then a Bayesian update to the system's own history); release-size and restart-time distributions; enforcement penalty distributions.

**Phase 6: markets and exogenous drivers (week 4)**
- **Sources:**
  - EIA spot prices (Henry Hub, Chicago citygate, regional series)
  - CFTC COT (023651, 067651)
  - MISO public API (fuel mix, LMPs)
  - DOE LNG monthly reports (for Gulf systems later)
  - Mexico CNE and SENER (for South Texas systems later)
  - ND Pipeline Authority and state production files for supply forcing (Bakken for NBPL and Keystone)
- **Artefact:** scenario drivers: weather years, price paths, supply shocks.

**Phase 7: backfill and drift monitors (ongoing)**
- Monitor freshness for each source (EIA delays, PHMSA revisions, GHGRP status).
- Re-pull data.ferc.gov and the XBRL feed weekly; take quarterly snapshots of 549B diffs; run daily EBB scrapes with checks on the schema hash.
- Record every ingest as (source, URL, retrieved_at, sha256, parser version) so calibration runs are reproducible.

### 19.3 What a first build achieves with these sources

| Capability | Status |
|---|---|
| Network | Real, with county-constrained geometry |
| Compressors | Real HP and fuel |
| Contracts | Real, from 549B |
| Rates and rules | Real, from the tariff |
| Daily utilisation | Real from the go-live date; history is limited unless the EBB keeps archives |
| Financials | Real annual and quarterly |
| Pipe attributes | **Synthetic but constrained** |
| Incident rates | Calibrated |
| Hydraulics | Approximate (steady state, calibrated to OAC) |

The biggest risks are:
- EBB terms of use and the NAESB scraping debate;
- the missing geometry and segment attributes;
- the GHGRP and EIA continuity risks in 2025–2026.

---

## 20. Appendix: access gotchas and open verification items

### 20.1 Keys and registrations (all free)

| Service | Requirement |
|---|---|
| data.ferc.gov API | `api_key` |
| EIA API v2 | `api_key`; `DEMO_KEY` is rejected |
| Census API | Key |
| NOAA CDO v2 | Token |
| PJM Data Miner 2 API | Account and key |
| ERCOT public API | Registration, subscription key and ID token |
| ISO-NE web services | ISO Express account |
| SEC EDGAR | Declared User-Agent; at most 10 requests a second |
| FERC eSubscription | eRegistration |
| GEM downloads | Form with reCAPTCHA |
| North Dakota well data | **Paid** ($100 or $500 a year) |
| AER and Alberta historical archives | **Paid** ($10 per file) |

### 20.2 Bot-blocked hosts (use a headless browser, Wayback or mirrors)
- `www.ferc.gov` (Cloudflare)
- `www.phmsa.dot.gov` (Akamai)
- `ecmc.colorado.gov`
- StatCan HTML pages (use the WDS API instead)
- the TSB site (curl works)
- `datalumos.org`
- `cmegroup.com` (IP block)
- parts of `datos.gob.mx`
- the NGI site

### 20.3 Items not verified this session (confirm before production)
- **FERC and NAESB:**
  - Exact page set of Form 2-A.
  - Field list of the eTariff record XML.
  - Form 549D's possible move to semi-annual filing.
  - NAESB WGQ licence price.
  - Southern Star CSI login requirement.
  - Kinder Morgan EBB codes other than TGP.
  - How far back each pipeline's OAC and notices are retained.
- **EIA:**
  - EIA-191 field-ID schema.
  - EIA-814 column list.
  - Exact series path for imports by point of entry.
- **PHMSA:**
  - Exact part letters of the PHMSA annual report for integrity management, decade of installation and %SMYS.
  - Exact list of pipe-attribute fields in PHMSA incidents.
- **EPA:** Subpart W table names in Envirofacts; NEI 2023 timing.
- **USACE:** National Levee Database export method; RRS/ORM export.
- **First-build systems:**
  - NBPL station count and capacity.
  - Name of the CER Foothills key point at the NBPL interconnect.
  - Keystone's US Form 6 entity name and CID after the spin-off.
  - Alliance ownership.
  - Licence terms of the BCER open data.
- **Mexico:** CENAGAS bulletin access.
