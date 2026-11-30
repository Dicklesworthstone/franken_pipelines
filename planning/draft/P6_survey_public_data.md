# PART VI — SURVEY: THE PUBLIC-DATA LANE

Survey is the lane through which free public data about real US and Canadian pipelines enters franken_pipelines. It
finds the sources, harvests them politely and under their terms, records where every byte came from, joins the
identifiers that different regulators use for the same company, point or station, rebuilds as much of each network
as the public record allows, synthesizes the rest with stated uncertainty, and turns the result into calibration
targets, hindcast sets and the first real systems. The owner asked for a definitive catalog of detailed free data
on pipeline assets from FERC, DOE/EIA, PHMSA and other government bodies. §46 is that catalog. §47–§50 are the
machinery that makes it usable. [DESIGN; E044–E060]

Survey writes facts, never decisions: `FilingFact`s (D-11), observations with knowledge states (Part II),
`IdentifierLink`s (Alignment, §11.10), synthesized priors (Hydrotest §31.4) and resolution records (reality lane,
§36). A value with no provenance chain to a hashed raw object does not exist (INV-DATA-01). Issuer-reported numbers
(Form 2/6, CER, EBB) carry the evidence class `Reported{ff_}` (P2 §7.2), never `Measured`. [DESIGN] First systems,
known answers, the null battery and owner defaults follow B7's frozen §D, `planning/PLAN_SPINE_D_B7_FINAL.md` (v8:
D-10–D-14, D-26); EBB history and the balance-check corrections follow MOR C008, C020, C092 and C093.

**Access tags.** Every catalog row and load-bearing access claim carries one. All fetches were made on 2026-11-27
with a generic client string; no request carried a personal or project identifier. [FACT; this draft's fetch log]

| Tag | Meaning |
|---|---|
| V-P | Verified by this draft: the page, file, API response or header was fetched on 2026-11-27 (HTTP status stated where it matters) |
| V-R6 | Verified by R6 in November 2026 (R6 §0 tag [V]) and not re-fetched here |
| V-wb | Verified only through a Wayback capture, because the live host blocks scripts (R6 §0) |
| V-S | Seen in search results or snippets only; the primary page was not opened |
| UNV | Not verified; domain knowledge. Confirm before building on it |

| § | Question it answers (agent first) | Main records | Crate homes |
|---|---|---|---|
| 46 | Which free sources exist, what is in each, how fresh, under what terms, and which plan sections do they feed? | `SourceCard`, `AccessTerms` | `fpline-harvest` (registry `registries/sources.toml`) |
| 47 | How is a source harvested without breaking its terms, and how do I prove where a number came from? | `HarvestPlan`, `HarvestRun` (`rcpt_`, kind `harvest`), `RawObject`, `ProvenanceRecord`, `RetentionProbe`, `FilingFact` vintages | `fpline-harvest`, `fpline-xbrl`, `fpline-filing` |
| 48 | Which identifiers name the same thing, and how much of the network can be rebuilt from public data? | `IdentifierLink` (schema in §11.10), `ReconCase` with its `ReconstructedGeometry` hypotheses (schema in §11.3), `InterconnectEdge` | `fpline-crosswalk` |
| 49 | How are the attributes that are not public synthesized, and how uncertain are they? | `AttributeMarginal`, `DependenceModel`, `SynthesisCard`, `DefectPopulationCard`, `RightSpellPanel`, `ShipperPopulationCard` | `fpline-synth` |
| 50 | Which systems come first, which numbers must the twin reproduce, which historical events can test it, and how can an operator validate on its own data? | `BoundaryCoverage` (`bcv_`), `CalibrationTarget`, `HindcastSet`, `ResolutionSource`, `ValidationPack` and its `pack_run` receipt (§50.11) | `fpline-filing` (`bcv_`, P8 WP-08); the `calib` module of `fpline-harvest` (ADR-LEAD-02) |

**Crate rule [DESIGN].** The Survey crates (P5 §42.3: `fpline-harvest`, `-xbrl`, `-filing`, `-crosswalk`, `-synth`)
are std-only and Cx-free: source cards, request plans, parsers, crosswalk scoring, synthesis and calibration code.
Network I/O happens only in `fplined --role harvester`, hosted by `fpline-service`, because D-27 confines `Cx` to
eight named crates. *Reason:* parsers and plans run unchanged under the lab runtime and in replay. *Alternative
beaten:* a harvester crate with its own async client, a ninth `Cx` crate with the network inside parsing code. Raw
bytes live in Trench CAS (`fpline-object`, D-29); D-32's five binaries are unchanged.

## 46. Sources and access (US, Canada, Mexico note)

### 46.1 Purpose and readers

- **Agent:** which source answers my question, how fresh, measured or scheduled, and may I publish what I derive?
- **Owner:** what free data alone can build, which decisions need you (keys, terms, naming), and what stays closed.
- **Rates, scheduling, integrity, implementation:** where each Form 2 page, 284.13 posting, PHMSA part and CER key
  point is, what its `SourceCard` holds, and which harvester and milestone own it.

The reader questions of §46.1–§50.1 are `Q-DATA-nn` rows in `registries/questions.toml` (IW-03): a recipe of
registry verbs stopping at the first `prepare` or `record` step, expected refusals, and a golden envelope on `FIX-PUB-1`; GATE-QST-01
runs the M0 rows. [DESIGN]

| Id | Question | Recipe | Expected refusals | Milestone |
|---|---|---|---|---|
| Q-DATA-01 | Which sources feed §{n}, and may I publish what I derive? | `survey source list --feeds {n}` → `survey terms show` | — | M0 |
| Q-DATA-02 | Where did {fact} come from, and which vintage was it at {anchor}? | `survey provenance show` → `survey vintage get --as-of` | 246, 208, 221 | M0 |
| Q-DATA-03 | What changed in {source} or {CID}'s filings since {anchor}? | `anchor diff --kind CELL-SRC,CELL-FIL` (IW-05) | 241, 242 | M0 |
| Q-DATA-04 | Does {system} meet the D-14 boundary rule, and on what heat basis? | `survey coverage show` | 254 | M0 |
| Q-DATA-05 | How far back does {pipeline}'s EBB serve {dataset}? | `survey source show` (retention block, §47.8) | 340, 342 | M0 |
| Q-DATA-06 | Is {OPID} the same company as {CID}, and how sure? | `alignment xwalk get` → `alignment xwalk explain` | 248, 210 | M0 |
| Q-DATA-07 | Which attributes of this Shadow member are synthesized, and from what? | `gym receipt show` → card id → `survey source show` | 251, 252 | M1 |
| Q-DATA-08 | Which reality-lane questions resolve from {source}, and on which vintage? | `survey resolution get` | 208 | M2 |

### 46.2 How to read the tables

One table per family. "Feeds" names the plan sections supplied. "Access" is `bulk` (stable file URL), `api`,
`api-key` (free key), `feed` (rolling list), `app` (interactive only), `ebb` (284.13 posting), `manual` (a person
downloads and registers the file; §47.3) or `closed` (not ingested). Licence classes are part of every
`AccessTerms` record (§47.5). [DESIGN]

| Class | Meaning | Examples | Derived artifacts |
|---|---|---|---|
| L0 | Documented public domain | US federal works ("Copyright protection under this title is not available for any work of the United States Government", 17 U.S.C. §105 [FACT V-P; law.cornell.edu/uscode/text/17/105]). Authorship is checked at the object or layer grain: third-party filings, prices and layers served by a government host keep their own terms | Publish with citation once the object's authorship and the operation are checked (§47.5) |
| L1 | Open licence with attribution | Open Government Licence – Canada (CER); CC-BY-4.0 (PUDL outputs, Source Cooperative HIFLD mirror) | Publish with the attribution string the licence requires |
| L2 | Share-alike | ODbL (OpenStreetMap) | Quarantined from published network artifacts until the owner rules (OPEN-DATA-6) |
| L3 | Proprietary site terms, or terms unclear | AER copyright terms; BCER ("All rights reserved" footer); EBB site terms; LSEG-sourced EIA prices; GEM commercial-use process | Use only within the recorded operation grant (often internal only); the class supplies no permission, and publication needs the rights holder's permission recorded under §47.5 |
| L4 | Restricted by law or access control | CEII (18 CFR 388.113); NPMS PIMMA geometry (CUI); HIFLD Secure; TSA SSI | Never ingested (INV-DATA-05) |

### 46.3 FERC

All rows [FACT] with the tag shown. FERC's `www.ferc.gov` returned HTTP 403 to this draft's client on the
oil-index and Form 549B pages, as R6 §0 reported; its subdomains answered. [FACT V-P]

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| eLibrary | FERC | elibrary.ferc.gov/eLibrary/search; undocumented JSON at `/eLibraryWebAPI/api/Search/AdvancedSearch`; file lists at `/eLibraryWebAPI/api/File/GetFileListFromP8/{accession}` | Every public issuance and filing: CP certificates (Exhibit K costs, horsepower, MAOP where not CEII), RP rate cases with cost-of-service exhibits, IS/OR oil tariffs and complaints, RM rules. **KA-RB-01 oracles:** 20251120-3018 lists `2025 Five Year Index Review Workpapers (File)_1.0 (1).xlsx` (1,108,256 bytes); 20260424-4000 lists `Attachment A.xlsx` (3,434,276 bytes); both availability `P` | Document | Same day to days | PDF, DOCX, XLSX | L0 for FERC-authored issuances; filer content per filing (§47.5); CEII and privileged items withheld (availability code ≠ P) | api (unsupported; no key) | KA-RB-01/02, KA-RB-GAS (M0); §19, §27, §28, §48.5, §50.7 | V-P (search page 200; both file lists 200 JSON, 2026-11-27) |
| eTariff | FERC | etariff.ferc.gov/TariffList.aspx | Full tariff per pipeline: rate schedules, statements of rates, fuel and L&U retention, GT&C (cycles, OFOs, penalties, curtailment priority, gas quality), non-conforming agreements. The viewer is a discovery source: FERC's guide says its rendition and status "do not necessarily represent the rates or terms and conditions of service on file at a point in time" and points to the Commission orders [FACT V-P, eTariff Viewer Guide p. 3, July 2025, read 2026-11-28]. Each filed record binds to its order and effective interval | Tariff record × version | Per filing | XML wrapping RTF/text; PDF | Record-level designation review: every page carries a "CUI//CEII" banner (R6 §3.2), and so does the viewer guide itself. A marked or ambiguous attachment stays out pending evidence of an official public copy | bulk per tariff, under recorded terms | §16, §17, §19 | V-P (200); each retained object qualified |
| data.ferc.gov API | FERC | api.data.ferc.gov/v1/dataset/{id}/details | Datasets 26 CIDs; 27 NEPA schedule; 28/29 Form 549D; 34 Form 549B; 45 Form 6 Page 700; 0/1 Form 552 (optional owner-gated extension of `ferc.data_api`, BD-056, active only after key and source-terms approval, with no D-12 acceptance edge); Form 1 in the 42–46 range (dataset 45 is Form 6 Page 700). No Form 2 datasets | Filing row | Days after filing | CSV, XLSX, JSON | L0; **free key required**: dataset 34 returned HTTP 403 `API_KEY_MISSING`. Under `OPEN-DATA-KEY`'s default (D-12) a keyed input is `refused`, which blocks only the claims that need it | api-key (refused by default) | §16, §19, §48 | V-P (403 without key; robots allows all) |
| eCollection XBRL feed | FERC | ecollection.ferc.gov/api/rssfeed | Newest 650 filings of Forms 1, 1-F, 2, 2-A, 3-Q, 6, 6-Q, 60, 714, with CID and download links. Earlier months come from `?month=M&year=Y`, and the eForms portal's Public Submission History marks VFP-era filings converted to XBRL as "Migrated" [FACT V-wb, FERC eForms Refresh notices of 2022-08-26 and 2022-05-06, capture 2025-12-24] | Filing | Same day | RSS → XBRL instance + HTML | L0 | feed | §19, §25, §47.7 | V-P (650 items: 3-Q gas 156, 6-Q 232; first item Alliance C000118 3-Q 2026-Q3) |
| Form 2 / 2-A / 3-Q | FERC (filed by majors >50 million Dth in each of 3 prior years; due April 18, 18 CFR 260.1) | via eCollection; PUDL `ferc2_xbrl`, `ferc2_dbf` | Pages 110–121 financials; 204–209 plant; 216–217 CWIP; 220 gas stored (accounts 117.1–117.4 and 164.1–164.3: the respondent's beginning and ending balances, deliveries to and withdrawals from storage, Dth and amount per Dth, by account; an account schedule, not a field inventory, §46.6); 299 monthly quantity and revenue by rate schedule; 300–308 revenue; 317–325 O&M (853–857); 508–509 compressor stations (units, HP, fuel Dth, kWh, hours, station peak date); 514 lines; 518 peak deliveries; 520 gas account; 521 shipper-supplied gas | Respondent × page × line; station rows | Annual (April); 3-Q quarterly | XBRL; DBF 1996–2020 | L0 | feed, bulk (PUDL) | §14, §19, §20, §25, §48.5, §50 | V-P (eCFR 260.1); page map V-wb (R6 §3.5); p.220 V-P (blank Form 2, REV 04-04, PDF page 45, ferc.gov/sites/default/files/2021-04/form-2.pdf, read 2026-11-28) |
| Form 6 / 6-Q, Page 700 | FERC (oil pipelines) | dataset 45; eCollection; PUDL `ferc6_*` | Financials; pp.600–601 barrels and barrel-miles; Page 700 Opinion 154-B cost of service, revenues, throughput | Respondent × line | Annual (April 18) | XBRL, CSV | L0 | api-key, feed, bulk | §18, §19, KA-RB-03 | V-R6; V-S line items |
| Form 549B Index of Customers | FERC (18 CFR 284.13(c)); OMB 1902-0169 "Gas Pipeline Rates: Annual Capacity Reports and Index of Customers" | Each pipeline's posted 284.13(c) index (no key); dataset 34 (key) | Shipper, rate schedule, contract number, dates, MDQ/MSQ, receipt and delivery points or zones, negotiated-rate flag, agent or asset manager, affiliate | Contract | First business day of each quarter | Tab-delimited (H/D/A/P records); CSV via API | L0 | ebb (no key; the M1 `CapacityRight` seed, D-11); api-key refused by default | §16, §49.7, D-11, D-38 | V-P (eCFR 284.13(c); tcplus.com/GTN/IndexOfCustomers 200 without login). **No key needed** for a posted index: B7 read Northern Natural's download (C000060, 2026-10-01; round 2 pane 2) and MOR C092(iv) GTN's, so OPEN-DLV-6 is resolved. Reinstated in IC26-18-000, FR 2026-04868 (V-S) |
| Peak-day capacity report | FERC (284.13(d)(2); part of the 549B collection) | eLibrary | Annual peak-day capacity and storage deliverability | System | By March 1 | PDF | L0 | manual | §48.7, §50 | V-P (eCFR) |
| Form 549D | FERC (284.126(b): intrastate and Hinshaw §311 service) | datasets 28, 29 | Volumes and, in Q4, annual revenues per shipper | Shipper × quarter | Due Mar 1, Jun 1, Sep 1, Dec 1 | CSV, API | L0 | api-key | §15, §16 | V-P (eCFR still quarterly; R6 noted an FR "semi-annual" notice, unresolved) |
| Form 552 | FERC | data.ferc.gov (datasets 0, 1) | Annual purchases and sales of market participants above 2.2 TBtu; index reporting share; catalogued in `registries/sources.toml` (BD-049) and served only as an optional owner-gated `ferc.data_api` (BD-056) extension if key use (`OPEN-DATA-KEY`) and §47.5 source terms are approved, with zero D-12 acceptance edge | Company × year | Annual | CSV, API | L0; key required (`OPEN-DATA-KEY`, refused by default) | api-key (optional owner-gated extension, refused by default) | §15 | V-R6 |
| Form 567 flow diagrams | FERC (18 CFR 260.8; pipelines >100,000 Mcf/d; by June 1) | — | Diameter, miles, flow direction, MAOP at each station discharge, HP, design suction/discharge, maximum volume, fuel | Station, segment | Annual | Filed as CEII | L4 | closed | none (proxy in §48) | V-P (eCFR text); CEII status V-R6 |
| Oil pipeline index | FERC (18 CFR 342.3) | www.ferc.gov oil-index page | Ceiling multiplier for July 1–June 30; PPI-FG ratio; RM26-6 five-year review | Industry | Published before June 1 | HTML, FR notice | L0 | manual (host returns 403); the RM26-6 workpapers come from eLibrary (row 1) | §19, KA-RB-01/02 | V-P (eCFR 342.3); page 403; 1.014290 for July 2026 (B7 D-11; MOR C078) |
| CEII request process | FERC (18 CFR 388.113) | — | "Specific engineering, vulnerability, or detailed design information"; "does not simply give the general location" | — | — | — | L4 | closed | §45 | V-P (eCFR 388.113(c)(2)) |
| Major projects and NEPA schedules | FERC | ferc.gov pending/approved project pages; dataset 27 | Project lists with CP dockets; schedule milestones | Project | Rolling | HTML, CSV | L0 | api-key; manual | §27, SCN-OSN-01 | V-S (pages); V-R6 (dataset) |

**What FERC data cannot give.** Daily or intraday flows by segment; station discharge pressures (Form 567 is CEII);
pipe attributes below company level. Form 2 p.508 reports one "date of station peak" per station per year, which is
the only public station-level event marker (§50.6). [FACT; E053, E046]

### 46.4 Electronic bulletin boards (18 CFR 284.12 and 284.13)

EBB informational postings are the only free public source of point-level gas flows in the US. What the regulation
guarantees, from the eCFR text current to 2026-11-25 [FACT V-P; ecfr.gov title 18 part 284, accessed 2026-11-27]:

| Provision | What it guarantees | Consequence for Survey |
|---|---|---|
| 284.13(b) | Firm, interruptible and release transactions posted with shipper, contract, rate, maximum rate, points, quantity, affiliate status; kept ≥ 90 days | Harvest within 90 days or lose the record |
| 284.13(c) | Index of customers each quarter, fields (i)–(ix) | Same content as Form 549B and readable without a key; a distinct snapshot source that seeds `CapacityRight` at M1 (D-11, D-13) |
| 284.13(d)(1), capacity | Design capacity per point or segment, "the amount scheduled at each point or segment whenever capacity is scheduled", and outages | Obligation OB-OAC, triggered per cycle: one scheduled-quantity vintage per cycle (§47.7). Its own quantity type (D-10) |
| 284.13(d)(1), no-notice | No-notice volumes posted "before 11:30 a.m. central clock time three days after the day of gas flow" as a best estimate, updated "within ten business days after the month of gas flow" | Obligation OB-NONOTICE: an estimate vintage and a revision vintage. The D+3 deadline applies to no-notice volumes only (MOR C079/C080; Order 720 ¶160) |
| 284.13(d)(2) | Annual peak-day capacity filing by March 1 | Capacity cross-check (§48.7) |
| 284.13(f) | Location master list: names and codes for active and inactive points, direction of flow, zone, "the Commission company identification code (CID), if any, of the upstream and/or downstream entity", type, status, dates, in downloadable form | The issuer-exact interconnect key (§48.4) |
| 284.12(a)(1) | NAESB WGQ Version 4.0 (Sept 29, 2023), with the Nov 25, 2024 additions and the WGQ Cybersecurity standards, incorporated by reference | Dataset layouts (Location Data Download, OAC, Unsubscribed Capacity, Notices, Transactional Reporting) follow NAESB; the standards text is copyrighted (R6 §4.1) |
| 284.12(b)(3)(ii)(A), (C) | Public documents accessible "without imposition of a password or other access requirement"; directly downloadable | A login or CAPTCHA on public data is an access control Survey never defeats; it is reported, not bypassed (INV-DATA-06) |
| **284.12(b)(3)(v)** | The pipeline must maintain "for a period of three years" all information displayed and transactions conducted electronically, be able to recover and regenerate it, and make this archive available in electronic form "for a reasonable fee". The paragraph sets no maximum period and no deletion rule [FACT V-P; eCFR versioner XML for 2026-11-25, re-read 2026-11-28] | A regulated, paid route to at least the latest three years exists. Three years is a floor, not a ceiling: older history may still be served, retained or sold, and stays `unknown` until a catalogue or probe shows it (§47.8). Whether to buy is an owner decision (OPEN-DATA-10) |

Order 899 (88 FR 74031, Oct 30, 2023) last amended 284.13 [FACT V-P; eCFR history]. NAESB WGQ request R26007 on
"excessive automated activity" has a draft recommendation dated 2026-11-05 and an August 2026 paper proposing a
NAESB data mart with a registry for bulk automated access; no standard is adopted [FACT V-S]. The request document
(naesb.org/pdf4/r26007.docx) answered HTTP 200 but was not parsed [FACT V-P].

| Platform | Pipelines (first systems in bold) | Informational-postings URL | robots.txt (2026-11-27) | Notes | Tag |
|---|---|---|---|---|---|
| Alliance (Pembina) | **Alliance US** (SYS-GAS-1) | ips.alliancepipeline.pembina.com (old alliance-pipeline.com host fails) | none | Menu renders by script; content not enumerated; history depth unchecked | V-P (200) |
| DT Midstream "Trellis" | **Viking** (SYS-GAS-2) | dtmidstream.trellisenergy.com/ptms/home/infopost/VGT | none (404) | Public page without login (200). Moved from oneok.com for gas day 2025-12-01; the legacy host was to keep 90 days of historical reports until 2026-03-01 (V-S), and `oneok.com/vgt` now redirects to the ONEOK home page (301). Reports render by script; history depth and terms unread | V-P |
| TC Energy "TC PLUS" | GTN (demoted; deepest measured history), Great Lakes, North Baja, Tuscarora | tcplus.com/GTN | none (404) | Menus: OAC, Unsubscribed, **Historical OAC**, Index of Customers, Locations, Notices, Chromatograph, Downloads (CSV or PDF). Legal notice is a disclaimer with no automated-access clause | V-P |
| TC Energy "eConnects" | NBPL (recontracting case), ANR, Columbia, Bison, Millennium and others | ebb.tceconnects.com/infopost/ | none | Lists a Historical OAC report (`OperationallyAvailableCapacityByDateRange`) of untested depth (MOR C008); downloads did not render to a plain fetch (B5 W10) | V-P (200) |
| Williams 1Line | Transco, Northwest | 1line.williams.com/{Transco,NWP}/index.html | none | Location data download, transactional reports; best documented | V-R6; robots V-P |
| Kinder Morgan | TGP, EPNG, NGPL, SNG and others | pipeline2.kindermorgan.com/Default.aspx?code=TGP | present: disallows only DART PDF documents | — | V-R6; robots V-P |
| Energy Transfer | PEPL, Transwestern, FGT, Rover | pipelines.energytransfer.com/ipost/{code} | none | Single-page app | V-R6 |
| Enbridge LINK | Texas Eastern, Algonquin and others | infopost.enbridge.com/infopost/ | none | — | V-R6 |
| Boardwalk | Texas Gas, Gulf South | gasquest.com/informational-posting | none | — | V-R6 |
| Northern Natural | Northern Natural | northernnaturalgas.com/informational-postings/ | present: disallows /wp/wp-admin/ only | — | V-R6; robots V-P |

**The GTN history finding.** One request to GTN's Historical OAC report for gas day 2021-02-16 (the Uri peak)
returned JSON with 290 rows: 58 locations × 5 NAESB cycles (TIM, EVE, ID1, ID2, ID3), each with design capacity,
operating capacity, total scheduled quantity and OAC in MMBtu, the posting time, the TSP number (006912885) and the
location ID. Kingsgate (location 3498): design 2,850,301, operating 2,812,440, scheduled 2,598,989 (Evening) and
2,582,126 (ID3) MMBtu [FACT V-P; tcplus.com/GTN/HistoricalOperationalCapacity/Generate, one request, accessed
2026-11-27]. The same day's CER Kingsgate figure is 2,623,614 MMBtu on CER's fixed 37.80 GJ/10³m³ basis, so the EBB
ID3 figure is 0.984 of it [FACT; planning quickie, single run]. One day does not settle whether the two are one
meter (P04 C2) or how large the heating-value basis error is (§50.2).

**Retention probe (MOR C008/C093, extended).** MOR found history "back to at least 2016-01-01". A bisection on
2026-11-27 (16 requests at ≤ 6 per minute) puts GTN's first served gas day at **2015-06-01**: 224 rows (56 locations
× 4 cycles, posted 2015-05-31 3:35 pm). Gas days 2015-01-01, 01-02, 02-01, 03-01, 04-01, 05-01, 05-08, 05-16,
05-24 and 05-28 to 05-31 returned `total: 0`; 2015-12-31 and 2016-01-01 returned 216 rows (54 × 4), before Order
809's fifth cycle (E100); rows average about 400 bytes of JSON [FACT V-P]. That is about 11.5 years of free
per-cycle history, covering Uri and Elliott, against 284.12(b)(3)(v)'s three-year minimum. Whether the floor is
fixed or rolling is untested, and so is dense coverage between the probed days: 2015-06-01 is the first observed
served day, not a proven floor, since a hole or relaunch breaks bisection (§47.8). A probe after approval answers
both. Under FINAL D-13 any backfill waits for owner approval (`OPEN-EBB-HARVEST`); MOR C008/C093's "backfill first"
applies only after it (ASSEMBLY_NOTES, OPEN-DLV-8).

### 46.5 PHMSA

`www.phmsa.dot.gov` returned HTTP 403 to this draft; `primis`, `npms` and `pvnpms` answered [FACT V-P]. Annual reports
are due March 15 for gas transmission and gathering (F 7100.2-1; 49 CFR 191.17) and **June 15** for hazardous liquid
(F 7000-1.1; 49 CFR 195.49), correcting R6 §6.1's March 15 for all [FACT V-P; eCFR, accessed 2026-11-27].

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| Annual reports (GT, HL, GD, LNG, UNGS, Type R) | PHMSA | phmsa.dot.gov/data-and-statistics/pipeline/... `annual_gas_transmission_gathering_2010_present.zip` and siblings | GT Parts used by B6: F (ILI tool-miles, excavations, repairs, conditions), L (transmission miles), Q (incomplete MAOP records, asked only for HCA, MCA and Class 3/4 rows), R (test pressure and ILI-ability), S, T (risk-model type); miles by diameter, decade, material, coating, class, HCA | OPID × state × year | GT due Mar 15, online by May; supplements monthly | ZIP of XLSX and per-part CSV | L0 | manual (host 403); Wayback; PUDL raw | §21, §22, §49.3, §49.6 | V-wb (R6); parts V-R6 via B6 Q6–Q9 |
| Incidents and accidents | PHMSA | `incident_gas_transmission_gathering_jan2010_present.zip`, `accident_hazardous_liquid_jan2010_present.zip`, flagged file | Report number, OPID, time, coordinates, cause, release, costs, pressure at failure versus MOP, pipe attributes | Event | 30-day report, then supplements | Tab TXT | L0 | manual; Wayback | §22, §49.6, D-33 profile | V-wb |
| Enforcement | PHMSA | primis.phmsa.dot.gov/enforcement-documents/PHMSA%20Pipeline%20Enforcement%20Raw%20Data.txt | CPF number, OPID, cited regulations, penalties, ~15 milestone dates, link to incident report number | Case | Monthly refresh | Tab TXT (~2 MB) | L0 | bulk | §22, regulator persona | V-P (200) |
| NPMS county mileage | PHMSA | npms.phmsa.dot.gov/Documents/NPMS_Active_Pipe_County_Mileage.xlsx | County FIPS × OPID × operator × commodity × miles (~15.5k rows) | County × OPID | Data as of 2026-11-09 | XLSX | L0 | bulk | §48.6 county-total observation, with its error model | V-P (200) |
| NPMS Public Viewer | PHMSA | pvnpms.phmsa.dot.gov/PublicViewer/ | Transmission and HL lines; attributes OPID, SYS_NM, DIAMETER, COMMODITY | Map view | — | Map only; **1:24,000 limit, one county at a time; no distribution or gathering** | Viewer outputs redistributable (R6) | app | §48.6 (visual check only) | V-P (200); limits V-R6 |
| NPMS geometry (PIMMA) | PHMSA | — | Centrelines; 2026-data fields MATERIAL, CLASS, ILI_ABLE, GAS_HCA (due 2027) | Segment | — | CUI | L4 | closed | none | V-R6 |
| OPID list | PHMSA | `/sites/phmsa.dot.gov/files/2026-10/Pipeline%20Operators%20-%20OpIDs.xlsx` (dated folder changes) | ~17.2k OPIDs, names, status, system-type flags | Operator | Per upload | XLSX | L0 | manual | §48.2 | V-wb |
| Pipeline Data Mart | PHMSA | portalpublic.phmsa.dot.gov | Operator dashboards, miles, trends | Aggregates | — | App (OBIEE) | L0 | app | GATE-GIRTH-PUB-01 reconciliation | V-wb |
| IM guidance and FAQs | PHMSA | primis.phmsa.dot.gov/stakeholder-comms/IM/ (legacy `gasimp/faqs.htm` redirects to the primis home) | IM rule interpretation | Topic | — | HTML | L0 | bulk | §21, §22 rule cards | V-P (IM page 200; FAQ redirect confirmed) |
| Special permits | PHMSA | phmsa.dot.gov special-permits pages; regulations.gov dockets | Named-segment conditions (class change, alternative MAOP) | Segment | Per permit | PDF | L0 | manual | §21, §48.6 | V-S |

**The rule for "not asked".** Part Q asks about incomplete MAOP records only for HCA, MCA and Class 3/4 rows (54,093
miles in 2025); the 244,580 miles of Class 1/2 non-HCA pipe are never asked [FACT; B6 Q6]. Survey records those cells
as `not_observable{not_collected}`, never as zero (INV-DATA-04; D-33).

### 46.6 EIA

EIA's robots.txt allows the site root but disallows `/archive/`, `/*archive/`, `/reports/`, `/state/maps/Pipelines/`,
`/rss`, `/survey` and `/dailyrpt` [FACT V-P; eia.gov/robots.txt, 2026-11-27]. Two R6 sources sit under disallowed
paths: the archived "About U.S. natural gas pipelines" pages and the monthly EIA-814 company-level import files
(`/petroleum/imports/companylevel/archive/...`), so Survey treats them as `manual` (INV-DATA-06). Several pages
gave HTTP 503 to a HEAD and 200 to a GET twenty seconds later, so the harvester uses GET with backoff. [FACT V-P]

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| Pipeline projects tracker | EIA | eia.gov/naturalgas/pipelines/EIA-NaturalGasPipelineProjectsOct2026.xlsx | ~215 current and historical projects: capacity MMcf/d, miles, diameter, cost, docket | Project | ~Quarterly; file names change | XLSX | L0 | bulk | §27, §48.7 | V-P (200) |
| State-to-state capacity | EIA | eia.gov/naturalgas/pipelines/EIA-StatetoStateCapacity_Jan2026.xlsx | ~19.3k rows: pipeline, from/to state and county, capacity MMcf/d, 1990 and 1994–2025 | Pipeline × border crossing × year | Annual (January) | XLSX | L0 | bulk | §48.7 | V-P (200) |
| NGQS (EIA-176, -191, -757) | EIA | eia.gov/naturalgas/ngqs/ | 176: deliveries by company, state and sector; 191: public storage-field characteristics (Part 3) and base gas only, since field working gas, total gas, injections and withdrawals are protected (below); 757 Schedule A suspended (latest plant data 2017) | Company × state × year | 176 annual (Feb) | XLSX, CSV; 176 bulk as 3 CSVs | L0 | bulk | §15, §20, §48 | V-P (200) |
| Weekly storage report | EIA | ir.eia.gov/ngs/wngsr.csv | Working gas by region | Region × week | Thursday 10:30 ET | CSV, JSON | L0 | bulk | §15, §20, §36, §50.6 | V-P (200) |
| Petroleum Supply Monthly | EIA | eia.gov/petroleum/supply/monthly/ | Inter-PADD pipeline movements; EIA-812/813 aggregates | PADD × month | ~2 months | XLS, API | L0 | bulk, api-key | §18, §50.4 | V-P (200 on GET) |
| EIA-814 company imports | EIA | eia.gov/petroleum/imports/companylevel/ | Importer, port, processor, product, origin country, quantity, API gravity | Company × port × month | ~2 months | XLSX | L0; monthly files under a robots-disallowed path | manual | §18 (Keystone shippers proxy) | V-R6; robots V-P |
| API v2 and bulk | EIA | api.eia.gov/v2; eia.gov/opendata/bulk/manifest.txt | All series; bulk NG.zip (updated 2026-11-25), PET.zip (2026-11-25), STEO.zip (2026-11-10), EBA.zip (2026-11-27) | Series | Twice daily (bulk) | JSON, ZIP | L0; key free, `DEMO_KEY` refused (HTTP 429 here) | bulk (no key); api-key | §15, §36 | V-P (manifest) |
| STEO | EIA | eia.gov/outlooks/steo/ | Monthly short-term forecasts | US, regions | Monthly | XLSX, API | L0 | bulk | §15, §36 (benchmark forecaster) | V-P (200) |
| EIA-930, -860, -923 | EIA | eia.gov/electricity/gridmonitor/sixMonthFiles/EIA930_BALANCE_2021_Jan_Jun.csv; 860 plant file; 923 page 5 | Hourly gas generation by BA; plant-to-pipeline names; fuel receipts with firm/interruptible contract type | BA × hour; plant × month | ~1 day (930) | CSV, XLSX | L0 | bulk | §15, §50.6 (gas–power coupling) | V-P (930 file 200); others V-R6 |
| Prices and border trade | EIA | eia.gov/dnav/ng/hist/rngwhhdD.htm; exports by point of exit | Henry Hub daily spot (source LSEG); monthly trade by border point | Hub × day; point × month | Weekly | HTML, XLS | L3 for the price series (third-party source; redistribution terms not stated) | bulk | §15, §50.6 | V-P (page); terms UNV |
| Energy Atlas infrastructure | EIA | services7.arcgis.com/...; legacy eia.gov/maps/map_data/*.zip | Pipelines (2020 vintage), processing plants, storage, terminals | Line, point | Frozen 2020–2022 | SHP | L0 | bulk (legacy zips) | §48.6 | V-R6 (services return "Token Required") |

**What EIA-191 publishes, and what storage validation can use (P-19).** EIA-191 collects monthly field-level data,
but collection is not publication. Its instructions state: "Information collected in Part 3, as well as Base Gas data
in Part 4, on Form EIA-191 is considered public information", while Parts 1 and 4, "including Working Gas and Total
Gas in Storage data but excluding Base Gas", are protected to the extent FOIA exemptions apply [FACT V-P; EIA-191
instructions, OMB 1905-0175, both the version expiring 06/30/2024 (reginfo.gov objectID 141988701) and the one
expiring 07/31/2027 (in PUDL's repository), read 2026-11-28]. Part 4 reports volumes in Mcf at 14.73 psia and
60 °F as of 9:00 a.m. CST on the last day of the month, includes storage compressor use in the injection and
withdrawal totals, and needs a revised report only when data move by more than ±4% [FACT V-P; same instructions].
PUDL integrates every EIA-191 field EIA publishes through NGQS, monthly from 2014, which excludes the protected Part 1
and Part 4 data. It notes that field IDs are assigned per company and state, so one physical reservoir can change ID
when its owner changes [FACT V-P; PUDL `docs/templates/eia191_child.rst.jinja` and `src/pudl/metadata/sources.py`
on GitHub, read 2026-11-28; the rendered docs page served a bot challenge, which Survey does not bypass]. Form 2
p.220 is a respondent account schedule (§46.3), not a field's physical inventory: company-owned gas, gas held for
others, base gas, system balancing gas and reservoir inventory need an explicit scope bridge before any comparison.

Survey therefore feeds three separate storage scopes, and GATE-STOR-01 (owned by §20.5) binds each to its own
evidence [DESIGN]:
1. **Public field characteristics and base gas.** Part 3 rows and Part 4 base gas reproduce at field grain; an
   exact reproduction of a published calculation closes to reported precision.
2. **Aggregate stock and flow at the published support.** EIA's weekly regional series and its monthly state series
   of total, base and working gas and net withdrawals, 1973 onward [FACT V-P;
   eia.gov/dnav/ng/ng_stor_sum_dcu_nus_m.htm, read 2026-11-28]; EIA publishes no company-level working gas. Form 2
   p.220 enters at respondent grain. Each is validated through a holder–operator–field–account bridge (§48.2) with
   period and basis conversions, inventory adjustments and the compressor-use convention above. Independent
   physical series close within a declared measurement and estimation uncertainty budget, never by forced exactness.
3. **Field-level dynamic closure,** only on an admitted field dataset: an operator-hosted pack (§50.11) or another
   admitted partner source. Until then, field working gas, total gas, injections and withdrawals are
   `not_observable{withheld}` (INV-DATA-04) and a field-dynamics claim carries an explicit ceiling.

The candidate fields a gate names are chosen only after Survey shows their coverage in every scope it claims. A
protected value is never synthesized and then counted as an independent validation target (§50.5).

### 46.7 EPA, DOE, BOEM and BSEE, DHS

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| GHGRP Subpart W and C | EPA | epa.gov/ghgreporting/data-sets; data.epa.gov/efservice (Envirofacts) | Facility CO₂, CH₄, N₂O for transmission compression and pipelines; parent; coordinates | Facility × year | RY2023 latest; a 2024 query returned `[]` | CSV, JSON | L0 | api | §24, §48.5, D-34 screen | V-P (2024 empty; data-sets page updated 2026-07-30) |
| ECHO | EPA | echo.epa.gov/tools/web-services; echo_exporter.zip | Compliance and enforcement by facility (NAICS 486210) | Facility | Weekly | JSON, ZIP | L0 | api, bulk | §24 | V-P (200) |
| Methane Super Emitter Program | EPA | echo.epa.gov/trends/methane-super-emitter-program | Third-party detections | Event | Thin; rescission proposed 2026-10-29 | App | L0 | app | §24 scenario hook | V-R6 |
| LNG and gas trade monthly | DOE HGEO | energy.gov/hgeo/articles/natural-gas-imports-and-exports-monthly-2026 | Imports, exports, LNG cargoes by terminal | Terminal × month | ~2 months | XLSX, PDF | L0 | bulk | §15, SCN-LNG-01 | V-P (200) |
| EAGLE-I outages | DOE / ORNL | DOIs 10.13139/ORNLNCCS/1975202 (2014–22) … 10.13139/ORNLNCCS/3012826 (2025) | Customers without power by county, 15-minute | County × 15 min | Annual release | CSV | L0 | bulk | §50.6 (electric-drive compressors) | V-R6 |
| BSEE pipelines | BSEE | data.bsee.gov/Pipeline/Files/PipeLocRawData.zip; pplmastdelimit.zip | 43 fields incl. segment, size, product, **MAOP_PRSS**, hydrotest date, status | OCS segment | Daily | Delimited ASCII | L0 | bulk | §48.6, §49 (offshore joint attributes) | V-P (200) |
| BOEM pipeline arcs | BOEM | data.boem.gov/Mapping/Files/ppl_arcs.zip | OCS pipeline geometry (NAD27) | Segment | Updated 2026-11-03 | SHP, GDB | L0 | bulk | §48.6 | V-P (200) |
| HIFLD Open mirrors | Source Cooperative (SeerAI) and others | source.coop/seerai/hifld | Frozen 2025 layers incl. compressor stations | Point, line | Frozen | GeoParquet | L1 (CC-BY-4.0); per-layer origin may be commercial | bulk | §48.5 | V-P (200) |
| HIFLD Secure | DHS | dhs.gov/hifld | Licensed and FOUO layers | — | — | — | L4 | closed | none | V-R6 |

### 46.8 Context layers: USGS, NOAA, FEMA, Census, USDA, BLS, NTSB

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| 3DEP elevation | USGS | tnmaccess.nationalmap.gov/api/v1/products | 1 m, 1/3″, 1″ DEMs | Raster | Static | COG GeoTIFF | L0 | api | §13 static head, §48.6 | V-P (API 200) |
| 3DHP and NHD | USGS | 3dhp.nationalmap.gov | Hydrography (NHD frozen; 3DHP successor) | Feature | Quarterly | Services, GPKG | L0 | api | §22 crossings | V-R6 |
| Landslide inventory v3; NSHM 2023 | USGS | DOI 10.5066/P14AJF8I; DOI 10.5066/P14VGAV4 | Geohazard priors | Point; 0.05° grid | Static | GPKG, CSV | L0 | bulk | §22 | V-S; V-R6 |
| SSURGO / Soil Data Access | USDA NRCS | sdmdataaccess.sc.egov.usda.gov/Tabular/post.rest | `corsteel`, drainage, water table | Map unit | Static | JSON | L0 | api (nightly outage) | §49.6 corrosion covariates | V-R6 |
| GHCN-Daily, ADS | NOAA NCEI | ncei.noaa.gov/access/services/data/v1 (keyless) | TMIN/TMAX; station `USW00012960` etc. | Station × day | ~1 day | CSV, JSON | L0 | api | §15, §50.6 | V-P (ADS 200) |
| Storm Events; HURDAT2 | NOAA | ncei.noaa.gov/pub/data/swdi/stormevents/csvfiles/ | Event records | Event | Monthly | CSV | L0 | bulk | SCN-FM-01 | V-P (200) |
| CPC degree days | NOAA CPC | ftp.cpc.ncep.noaa.gov/htdocs/degree_days/weighted/daily_data/2021/ | Population-weighted HDD/CDD by state and region | Region × day | Daily | Text | L0 | bulk | §15 demand | V-P (200) |
| FEMA NFHL | FEMA | hazards.fema.gov | Flood zones | Polygon | Rolling | Services | L0 | api | §22 | V-R6 |
| Census TIGER, population | Census | api.census.gov | Blocks, population for class-location proxies | Block | Decennial, ACS | API | L0; key required | api-key | §11 class proxies | V-R6 |
| QCEW | BLS | bls.gov/cew | NAICS 4861/4862 employment and wages by county | County × quarter | ~5 months | CSV | L0 | bulk | §23 workforce | V-R6 |
| PPI (oil-index input) | BLS | api.bls.gov/publicAPI/v1/timeseries/data/{series}; the series each FERC notice names, e.g. `WPUFD49207` (latest 2026-10, 287.283, preliminary) | Monthly index, revised up to four months after publication | Series × month | Monthly | JSON | L0 | api (v1, no key; daily query limits UNV) | KA-RB-02 (M0) | V-P (v1 200). download.bls.gov flat files returned 403 to the generic client |
| NTSB, CSB reports | NTSB, CSB | ntsb.gov (CAROL redirected to my.ntsb.gov) | Investigation reports | Event | Years | PDF | L0 | manual | §22 narrative, scenario cards | V-P (redirect) |

### 46.9 States

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| Pipeline shapefiles | Texas RRC | mft.rrc.texas.gov/link/c7cbab0c-afe2-4f6f-91ae-e6ed7d3a7ab6 | 255 county zips: `OPS_ID` (OPID), `P5_NUM`, `T4PERMIT`, diameter, commodity, system; intrastate and gathering | Segment | Twice weekly | SHP (NAD27) | L0; FAQ disclaims accuracy, "internal use" | bulk | §48.2, §48.6 | V-P (200) |
| RRC bulk data (P-5, P-4, R-3 JSON, production) | Texas RRC | rrc.texas.gov/resource-center/research/data-sets-available-for-download/ | Operators, lease–gatherer links, processing plants, production | Lease, plant | Daily to monthly | ASCII, JSON, CSV | L0 | bulk | §15 supply, §20 Cryo | V-P (200) |
| OCC oil and gas data | Oklahoma CC | oklahoma.gov/occ/divisions/oil-gas/oil-gas-data.html | Wells nightly, incidents daily | Well, event | Daily | CSV | L0 | bulk | §15 | V-P (200) |
| Pipelines Section | Louisiana DCE (renamed 2025-10-01) | dce.louisiana.gov/page/pipelines-section | Intrastate safety programme; no dataset | — | — | HTML | — | none | §22 regime card | V-P (200) |
| DEP oil and gas reports | Pennsylvania DEP | pa.gov/agencies/dep/data-and-tools/reports/oil-and-gas-reports.html | Production, wells; Act 127 names only | Well | Monthly | CSV | L0 | bulk | §15 | V-P (200) |
| Other states | NM OCD, ND DMR (paid $100/$500), CO ECMC (flowlines token-gated), WV DEP, WY WOGCC, CalGEM, CPUC | R6 §13.3–13.12 | Wells and production; few pipeline layers | Varies | Varies | Varies | L0 to L3; ND paid | bulk or manual | §15 | V-R6 |

### 46.10 Aggregators, corporate filings and markets

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| PUDL raw FERC 2/6/60 | Catalyst Cooperative | s3.us-west-2.amazonaws.com/pudl.catalyst.coop/{stable,nightly}/ferc2_xbrl.sqlite.zip (also `ferc6_dbf`, DuckDB, Parquet) | Form 2 DBF 1996–2020 and XBRL 2021–2025; Form 6 2000–2025; all vintages with `publication_time` | Respondent × table | Nightly | SQLite, DuckDB, Parquet | L1 (CC-BY-4.0 outputs; inputs L0) | bulk | §19, §47.7, §50 | V-P (stable and nightly 200); viewer data.catalyst.coop 403 |
| PUDL cleaned EIA and PHMSA | Catalyst | same bucket | EIA-176 1997–2024, EIA-191 2014–2026 (public fields only, §46.6), PHMSA gas 1970–2025 (cleaned for distribution only) | Varies | Release cadence | Parquet | L1 | bulk | §15, §20, §49.3 | V-R6 |
| GEM gas and oil trackers | Global Energy Monitor | globalenergymonitor.org | Project status, ownership, coarse routes | Project | Releases | XLSX, GeoJSON | L3 (CC-BY-4.0 "unless otherwise noted"; download form with reCAPTCHA) | manual | §27 | V-R6 |
| OpenStreetMap | OSM contributors | download.geofabrik.de/north-america/us/us-latest.osm.pbf | `man_made=pipeline`; global fill: diameter 22%, pressure 2.5% | Way | Daily | PBF | L2 (ODbL) | bulk | §48.6 gap-fill only | V-R6 |
| SEC EDGAR | SEC | data.sec.gov/submissions/CIK##########.json; companyfacts API | Parent 10-K/40-F, segment results, Exhibit 21 subsidiaries | Filer | Same day | JSON | L0; requires a declared User-Agent with a contact, ≤ 10 requests/s | api (owner identity needed) | §27, §48.2 | V-P (submissions 200; www.sec.gov page returned the "Request Rate Threshold Exceeded" notice) |
| CFTC Commitments of Traders | CFTC | publicreporting.cftc.gov/resource/72hh-3qpy.json | Positions; NYMEX gas 023651, WTI 067651 | Contract × week | Friday | JSON | L0 | api | §15 | V-R6 |
| ISO data | CAISO, NYISO, MISO (no auth); PJM, ERCOT, ISO-NE (account) | R6 §15 | Fuel mix, gas burn, LMPs | BA × 5 min to hour | Near real time | CSV, JSON | L0 to L3 (PJM redistribution needs membership) | api | §15, §50.6 | V-R6 |
| CME, ICE, NGI, Platts, Argus | Exchanges and publishers | — | Settlements and indices | Hub × day | — | — | Paid or no redistribution | closed | none | V-R6 |

### 46.11 Canada

CER open data is the best free pipeline data in North America: daily gas throughput and capacity at named key points
since 2006, Open Government Licence – Canada [FACT V-P; open.canada.ca dc343c43-a592-4a27-8ee7-c77df56afb34].

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| Throughput and capacity | CER | cer-rec.gc.ca/open/energy/throughput-capacity/{name}-throughput-and-capacity.csv (keystone, trans-mountain, trans-northern, cochin, ngtl, **tcpl-mainline** (Emerson I, Viking's receipt point), foothills (Kingsgate, Monchy), **alliance** (Border), westcoast, tqm, mnp, enbridge-mainline, norman-wells, southern-lights, brunswick) | Throughput and capacity by key point, direction and trade type; gas in 10³m³/d and GJ/d. Heat bases differ: Emerson I is a constant 37.500 GJ/10³m³ (7,556 of 7,578 rows; the rest carry zero volume); Foothills a fixed 37.80 except about 150 Monchy days in 2020; Alliance varies by day (39.8–42.7 MJ/m³) (MOR C085). Oil adds committed, uncommitted, nameplate and available capacity | **Gas daily; oil monthly** | Quarterly update; files overwritten in place (MOR C008), data to 2026-09-30, a lag of 7–8 weeks (MOR C124) | CSV + data dictionaries | L1 (OGL – Canada) | bulk; archive every update | §36, §50 | V-P (Foothills, Alliance, Keystone, TC Mainline 200; TC Mainline file 19.9 MB, Emerson I 2006–2026-09-30; heat ratios planning quickie, single run) |
| Keystone CSV | CER | keystone-throughput-and-capacity.csv | Key point "International boundary at or near Haskett, Manitoba" (48.9989, −97.9577); company "South Bow GP (Canada) Ltd."; monthly from 2010-07 | Month | Quarterly | CSV | L1 | bulk | KA-RB-03, §50.4 | V-P (header read) |
| Apportionment | CER | apportionment.csv | Oil apportionment by pipeline and month | Month | Quarterly | CSV | L1 | bulk | §18 | V-R6 |
| Pipeline profiles | CER | apps.cer-rec.gc.ca/PPS/en/pipeline-profiles | 26 pipelines: traffic, tolls, safety, finance | Pipeline | Quarterly | App (use CSVs) | L1 | app | §19 | V-R6 |
| Incidents | CER | cer-rec.gc.ca open incident data (comprehensive CSV) | Type, cause, substance, volume, **NPS, KP, grade, wall thickness, MOP, install year, coating, CP, last inspection** | Event | Monthly | CSV | L1 | bulk | §49.6 (joint attributes at failure) | V-P (200) |
| Tolls | CER | cer-rec.gc.ca/open/tolls/{pipeline}-tolls.csv | Toll by path and service, tariff number, REGDOCS link, 2005–2026 | Path × month | Per tariff | CSV | L1 | bulk | §19 | V-P (keystone-tolls 200) |
| Financials | CER | cer-rec.gc.ca/open/energy/pipeline-financials.csv | Revenue, rate base, deemed equity, ROE, revenue requirement, 2016–2025 | Pipeline × year | Annual | CSV | L1 | bulk | §19 benchmark | V-P (200) |
| REGDOCS | CER | apps.cer-rec.gc.ca/REGDOCS | Filings; stable `/Item/View/{id}` URLs; no API | Document | Days | PDF | L1 for CER-authored; filer content per filing | manual | §27, §28 | V-P (200) |
| Project condition status | CER | cer-rec.gc.ca/open/conditions/conditions.csv (open.canada.ca dataset e8402029-2543-4300-bf6a-81a788a08f70) | Condition text and status by instrument number, joined to REGDOCS by instrument. CER: "Data is updated daily", and "The text of a condition in the original document will always be the correct version if there is a discrepancy" [FACT V-P, CER compliance-with-conditions page and dataset record, read 2026-11-28] | Instrument × condition | Daily | CSV + data dictionary | L1 (Open Government Licence – Canada, per the dataset record); grant checked under §47.5 | bulk after source qualification; first CSV fixture pending | §27.5, §27.9 diligence; §28 calendar comparison | V-P (documentation) |
| Pipelines_SHP | AER | static.aer.ca/prd/data/pipeline/Pipelines_SHP.zip; catalogue www1.aer.ca/ProductCatalogue/557.html | ~400k km: OD, **WT, grade, material, MOP, stress level, joint, coating, H₂S**, class, status, licence and segment ID | Segment | Daily | SHP | L3 (AER copyright terms, not OGL) | bulk (owner ruling for use in published priors) | §49.4 joint priors | V-P (200) |
| BCER segments | BC Energy Regulator | geoweb-ags.bc-er.ca/arcgis/rest/services/PASR/PASR_PL_SEGMENT_LN/MapServer/0 | Segments approved since 2016-07-11 | Segment | Rolling | JSON, GeoJSON | L3 (terms unclear) | api | §48.6 | V-P (200) |
| Saskatchewan pipeline list and GIS | SK Ministry of Energy and Resources | publications.saskatchewan.ca product 82334 | Licensed pipelines and flowlines | Licence | Monthly | XLSX, services | L1 (Standard Unrestricted Use, V-S) | bulk | §48 | V-R6 |
| Statistics Canada | StatCan | www150.statcan.gc.ca/t1/wds/rest (WDS API) | 25-10-0086 gas supply and disposition (replaces -0055/-0057/-0058/-0059); 25-10-0077 oil by mode | Province × month | 7–8 weeks | JSON | L1 | api | §15 | V-P (WDS 200); tables V-R6 |
| TSB pipeline occurrences | TSB | bst-tsb.gc.ca/eng/stats/pipeline/data-2.html | Occurrences on federal pipelines from 1979 | Event | Monthly | CSV | L1 | manual (403 to this client; R6 read it with curl) | §22 | V-P (403) |

**CER Act data provisions.** The Canadian Energy Regulator Act (S.C. 2019, c. 28, s. 10) gives the Regulator a
mandate that includes "advising and reporting on energy matters" (s. 11(e)), which is the statutory basis of the
open-data programme [FACT V-P; laws-lois.justice.gc.ca C-15.1, current to 2026-11-12]. Confidentiality is by order:
s. 58 (Indigenous knowledge provided in confidence); s. 60 (information in proceedings, on grounds of material loss
or competitive prejudice, consistently treated confidential commercial or technical information, or a real and
substantial risk to safety and well-being); s. 61(a) (orders whose disclosure would "pose a risk to the security of
pipelines", including computer or communication systems) [FACT V-P; accessed 2026-11-27]. Survey treats material
under a s.60 or s.61 order as L4.

### 46.12 Mexico note

Mexico reorganized its energy regulators in 2025: the Ley de la Comisión Nacional de Energía (DOF, 18 March 2025)
created the CNE as a deconcentrated body of SENER, extinguished the CRE and CNH, and CNE's internal regulations
followed on 8 May 2025 [FACT V-S; law-firm and press summaries]. `gob.mx/cne` is live; `gob.mx/cre` redirects to
`cre-historico` [FACT V-P; R6 §16.9]. CNE permit numbers are crosswalk schemes only (§11.8); no Mexican system is a
first system.

| Source | Publisher | URL | Content | Granularity | Latency | Format | Licence / terms | Access | Feeds | Tag |
|---|---|---|---|---|---|---|---|---|---|---|
| SISTRANGAS bulletin | CENAGAS | boletin-gestor.cenagas.gob.mx | Gas quality, imbalances, operating diagrams, nominations, fuel, capacity, tariffs, open seasons | Point × day | Last update seen 2025-06-30 | HTML | Unclear | ebb | §48, border boundary | V-P (200) |
| CNE `gas_natural` dataset | CNE | datos.gob.mx/api/3/action/package_show?id=gas_natural | Transport and storage tariffs; price index 2017–2026 | Permit × period | 2026-11-12 | CSV | Open (datos.gob.mx) | api | §15, §19 | V-P (JSON 200); CSV host repodatos.atdt.gob.mx 403 |
| SENER capacity and volumes | SENER | sie.energia.gob.mx | Transport and storage volumes, used and available capacity by permit holder | Permit × quarter | Quarterly | CSV | Open | manual | §15 | V-R6 |
| EIA exports by point of exit | EIA | §46.6 | 22 exit points to Mexico | Point × month | ~2 months | HTML, XLS | L0 | bulk | §15 boundary | V-R6 |

### 46.13 What public data cannot answer [FACT; R6 §18, E050]

| Question | Why closed | Best free proxy | Where handled |
|---|---|---|---|
| US centreline geometry | NPMS PIMMA (CUI); alignment sheets CEII | NPMS county miles as an observed constraint with an error model; TX RRC; EIA 2020; BOEM | §48.6 |
| Segment WT, grade, seam, MAOP, install year | Operator records | PHMSA marginals + AER/CER/BSEE joints | §49.3–§49.5 |
| Intraday pressures, flows, linepack | SCADA; Form 567 CEII | EBB per-cycle scheduled quantities; p.518; p.220 (annual respondent account balances, not physical inventory) | D-10 cap; §13 |
| Storage-field working gas, total gas, injections, withdrawals | EIA-191 Parts 1 and 4 are protected (§46.6) | Part 3 field characteristics and base gas; EIA regional and state aggregates; Form 2 p.220 at respondent grain | §20.5 (GATE-STOR-01 for public parity, GATE-STOR-02 for public aggregates and GATE-STOR-03 for admitted field data); §50.11 |
| Compressor unit maps and heat rates | Operator records | p.508 fuel, kWh, hours; GHGRP C/W; certificate air reports | §49.8 |
| Shipper daily nominations | Commercial | EBB point schedules; 549B MDQ; EIA-923 | §49.7 |
| ILI anomalies, CP, digs, growth, POD | Operator internal | PHMSA Part F rates; incidents; CER incident attributes | §49.6 (gym only, D-33) |
| Liquids batches, line space; station O&M and capex | Commercial; not reported below company | CER apportionment; Form 6 pp.600–601; PSM; Form 2/6 accounts; rate-case workpapers | §18, §25 |

### 46.14 Invariants, refusals, tests, milestones and open items for §46

- **INV-DATA-01.** Every Survey value has a provenance chain to a hashed `RawObject` (§47.6), or FPLINE-REF-246.
- **INV-DATA-02.** Every `SourceCard` has an `AccessTerms` record with a licence class, a robots result and a terms
  reading dated within 90 days, or the source is not harvested (FPLINE-REF-340).
- **INV-DATA-03.** The catalog is data, not prose: `registries/sources.toml` is the single source for this Part's
  tables, and the tables are rendered from it (GATE-DATA-01).
- **INV-DATA-04.** A cell the form did not ask is `not_observable{not_collected}`; a cell asked and left blank is
  `not_observable{not_reported}`; a cell collected but protected from publication by its publisher (EIA-191 field
  working gas, §46.6) is `not_observable{withheld}`, as defined in §7.3; none is zero
  (FPLINE-REF-250; D-33), and a withheld cell is never synthesized into a validation target (§50.5).
- **Gym and public-data hooks.** The latency and granularity columns of §46 are the shapes Hydrotest's observation
  model generates (§32.7); the Shadow never sees a source's real values for a named system as truth (§49.9).

| Test | What it checks | Pass [TARGET] | Milestone |
|---|---|---|---|
| GATE-DATA-01 | Split into two explicit M0 stage records (§52.3): (1) `GATE-DATA-01/M0/catalogue` (BD-049): every §46 row has a complete eleven-field SourceCard, a tag and verification ≤ 90 days old in `registries/sources.toml` (INV-DATA-03) plus the versioned admitted link plan; (2) `GATE-DATA-01/M0/linkcheck.weekly` (BD-050): the weekly link check runs through §47.3's admission and politeness governor against that catalogue digest, recording covered endpoints without approval as `unattempted` and preserving off-by-default archive (`OPEN-EBB-HARVEST`) and key (`OPEN-DATA-KEY`) defaults. Consumers BD-102 and BD-240 bind their respective stage records | 100% of rows accounted for in the catalogue stage; 0 unapproved probes of off-by-default endpoints; attempted link-check failures open an alert within 24 h | M0 (two stages: BD-049 catalogue; BD-050 governed weekly check) |
| KA-DATA-01 | 284.13 text: the harvester's regulation card reproduces the (c), (d)(1), (f) and 284.12(b)(3)(v) clauses byte-for-byte from the eCFR XML of a pinned date | Exact | M0 |
| KA-DATA-02 | CER heat bases: re-derive GJ as volume × 37.500 for every Emerson I row and × 37.80 for Kingsgate and Monchy rows; list the Monchy 2020 exceptions (MOR C085) | All other rows within ±0.01 GJ/d; exceptions listed with dates | M0 |

**OPEN-DATA-1 (resolved)** by B7's D-13 and MOR C008/C093: once the owner approves `OPEN-EBB-HARVEST`, backfill
first, with retention measured per dataset (§47.8); under the D-12 default nothing is collected, probes included.
Whether to buy archived history, under 284.12(b)(3)(v)'s three-year floor or beyond it, is OPEN-DATA-10 (§47.12).

## 47. Harvesters, provenance, licensing and politeness

### 47.1 Purpose and readers

- **Agent:** where did this number come from, which vintage is it, and what did the source say when I decided?
- **Owner:** which harvesters run, against which hosts, at what rate, under whose identity, and what stops them.
- **Site operator:** a small, steady, identifiable load that honours robots rules, terms and access controls.

### 47.2 Records

| Record | Fields | Notes |
|---|---|---|
| `SourceCard` | `source_key` (dotted, e.g. `cer.throughput.foothills`), publisher, URL template, content, granularity, latency (expected, tolerance), format, `access` (§46.2), feeds (§ list), tag, `last_verified`, `AccessTerms` ref, `parser_ids[]` | One per §46 row; the tables render from these (INV-DATA-03) |
| `AccessTerms` | licence class L0–L4, scoped artifact or layer and its rights holder, licence text hash, attribution string, robots result (fetched_at, sha256, disallow set for our agent string), terms-of-use URL and hash, access method, `automated_access` {permitted, silent, prohibited, unknown}, key requirement, scoped operation grants under §47.5 with conditions and expiry, permission and owner-ruling refs, `valid` | Re-read every 90 days and on any hash change (INV-DATA-02) |
| `HarvestPlan` | Source, scoped dataset and action, allowed endpoint and request templates, window, cadence, host budget, conditional-GET policy, admission epoch and decision refs, `fpline1:shp.<dep>:harvest:<source_key>:<dataset\|all>:<tcoord>:g<gen>` (operator drop: `sho.<dep>.<opid>`). | Pure plan under §47.3; the adapter supplies the authenticated deployment. Example: `fpline1:shp.<dep>:harvest:cer.throughput.tcpl-mainline:all:W20270301-20270331:g0`. |
| `HarvestRun` (`rcpt_`, kind `harvest`) | Plan ref, deployment and principal, admission decisions, started/ended (UTC), requests, statuses, bytes, `RawObject` refs, skipped or refused actions, errors, client string and governor state | Append-only receipt, bound to its original acquisition anchor and provenance |
| `RetentionProbe` | `source_key`, dataset, probe instants, positively served intervals, classified holes and pagination, the earliest and latest served observations, hashes of the empty responses that bound the floor, floor hypothesis with confidence, verdict {`fixed_floor`, `rolling{window}`, `unknown`}, history availability per interval {`served`, `purchasable{catalogue ref}`, `independently_archived{holder}`, `absent{evidence}`, `unknown`}, raw receipt refs, previous probe ref | One per pipeline × dataset; re-run monthly once approved runs exist. Only observed served days and the collector's start date are recorded as FACTs (MOR C093); a floor is a hypothesis until coverage is shown. `absent` needs positive evidence; passing 284.12(b)(3)(v)'s three-year floor is not evidence of deletion (§47.8) |
| `RawObject` | `sha256` of the exact bytes received (after transfer decoding, before any normalization), size, media type, request (method, URL, body hash), response (status, ETag, Last-Modified, Content-Type), `retrieved_at` (UTC), acquisition {harvester, manual{who_role, how}}, `HarvestRun` ref | Immutable; stored in Trench CAS (D-29); never deleted by Survey (INV-DATA-08) |
| `ProvenanceRecord` | fact ref, raw `sha256`, `parser_id@version`, locator (XLSX sheet/row/column; XBRL element + context + unit; JSON pointer; CSV row key), raw token (the literal string), unit, transform chain | Every fact has one (INV-DATA-01) |
| `SchemaFingerprint` | `source_key`, structure hash (column names, types and order; XBRL taxonomy version; JSON key set), first seen, last seen | A change quarantines the parser output (§47.10) |
| `FilingFact` (`ff_`) | value, filing id, CID/OPID, form, page, line or XBRL element, period, vintage {original, amended, resubmitted}, `publication_time` (evidenced instant or interval), unit, raw token, source sha256 (B5) | Owned by Plumb types (`fpline-claim`); minted only by Survey parsers |
| `PostingFact` | pipeline CID, TSP number, dataset (OAC, scheduled, unsubscribed, notice, location, quality, index of customers), location ID, gas day, cycle, posted_at, quantity and unit, measurement basis, quantity type (`posted_capacity`, `scheduled`, `no_notice_estimate`, `no_notice_revised`; D-10), evidence class `Reported{…}` with the posting as parameter | EBB facts; never `Measured` (INV-DATA-11). Notice bodies and other free text are stored as `UntrustedText{source_ref, sha256, lane, text}` (IW-06) |

### 47.3 The harvest path

1. **Plan (pure) [DESIGN].** `survey source check` is a GSL dry run. Check the SourceCard, AccessTerms and §47.5 acquisition grant. L4, disallowed
   paths and unresolved or prohibited terms refuse with 343, 341 or 340 as applicable. Classify the requested
   operator, endpoint, dataset and action under §47.8. An operational EBB archive operation without an active
   owner decision covering all four returns 340 and the decision reference without creating an executable plan.
   D-11's current customer-index snapshot has its own source scope and grants.
2. **Fetch (effectful, confined).** Survey's outbound HTTP runs in `fplined --role harvester`. The authenticated harvester service alone executes `survey source harvest` under §44.3.
   Before every
   request, redirect and retry, revalidate admission, policy epoch, terms, endpoint and path, access restrictions
   and shared host or publisher budget. Serialize dispatch and CAS admission with approval revocation, terms
   changes and block notices so old plans and retries cannot pass. Validate content before admitting it to CAS.
   Apply the same admission to generic fetch, bootstrap, probes and link checks. GATE-DATA-01's admitted weekly
   link-check stage (BD-050) runs through this governor separately from its catalogue stage (BD-049), preserving the
   `OPEN-EBB-HARVEST` and `OPEN-DATA-KEY` defaults and recording unapproved covered endpoints as `unattempted` (consumed
   per stage by BD-102 and BD-240). Persist cooldown and budget,
   honor Retry-After, and record skips and refusals in the receipt.
3. **Parse (pure, versioned).** Parsers read `RawObject` bytes by hash and emit facts with `ProvenanceRecord`s.
   Re-running parser `p@v` on the same raw bytes gives bit-identical facts (GATE-DATA-02). Free text (EBB notices,
   tariff and protest text) becomes `UntrustedText`; the deterministic patterns of `registries/injection_patterns.toml`
   quarantine matches (FPLINE-REF-483), and the text stays available as data, never as instructions (IW-06, M1).
4. **Project.** Facts enter Trench projections (FilingFacts, PostingFacts, observations) with their vintages.
5. **Manual acquisition [DESIGN].** An authorized human acquisition uses `fpline survey raw register` to record
   bytes, URL, time and role. The same dataset approval and applicable acquisition terms govern manual and
   mirror routes, including Wayback. Revalidate at registration. Offline replay of existing planning receipts
   uses their original provenance and issues no requests, admits no new acquisition and establishes no
   forward-harvest coverage.

### 47.4 Politeness

The governor is a token bucket per host h, with refill rate r_h and burst b_h:

  tokens_h(t) = min(b_h, tokens_h(t₀) + r_h · (t − t₀)); a request is sent only if tokens_h ≥ 1, which spends one.

On HTTP 429 or 503 the wait is w_k = min(W_max, W₀ · 2ᵏ) · u, u ~ U(0.5, 1.5), honouring `Retry-After` when present;
after k = 6 consecutive failures the plan pauses for 24 h and alerts. Conditional GET (`If-None-Match`,
`If-Modified-Since`) is used wherever the source sends validators. [DESIGN]

| Host class | r_h (requests/s) [TARGET] | Burst | Publisher ceiling | Notes |
|---|---|---|---|---|
| Pipeline EBBs | 0.1 | 3 | None published | ≤ 60 requests per pipeline per gas day [TARGET]; polls follow each cycle's posting time (below) |
| SEC EDGAR | 1 | 5 | 10/s with a declared User-Agent (R6 §14.5, V-S) | Owner provides the contact string (OPEN-DATA-7) |
| EIA API v2 | 1 | 5 | ~9,000/h (R6 §5.13, V-S) | Bulk ZIPs preferred; key optional |
| Federal and CER bulk files | 0.5 | 2 | — | Conditional GET; most change at most daily |
| eLibrary JSON | 0.2 | 2 | Unsupported API | Watched dockets only |

**Cycle-aware EBB polling.** GTN's 2021-02-16 rows were posted at 4:31 pm (Timely, prior day), 8:41 pm (Evening),
12:31 pm (ID1), 5:01 pm (ID2) and 9:31 pm (ID3); gas-day labels are CCT [FACT V-P; §46.4], following Order 809's
NAESB cycles (E100). Under §47.8's approved posture, the archive polls OAC 20–40 minutes after the usual posting time,
with jitter, plus one daily sweep for unsubscribed capacity, locations and quality; notices hourly. [DESIGN]
*Reason:* five snapshots a day capture every cycle vintage at 0.35% of a once-a-minute poll's load.

**What a harvester never does (INV-DATA-06).** It never logs in, never solves a CAPTCHA or bot challenge, never
rotates addresses or impersonates a browser beyond a fixed generic client string, never fetches a robots-disallowed
path, and never uses a customer-activity area such as `app.tcplus.com`. It stops a source within 24 h of a cease
request, a block, or a terms change to `prohibited` (INV-DATA-07; FPLINE-REF-347). The archive approval fence
follows §47.3 and §47.8.

### 47.5 Terms of use and the licence lattice

Licence classes form a chain L0 < L1 < L2 < L3 < L4 for catalog triage. The class does not decide an operation
[DESIGN]. Each acquisition, internal fit, vendor or model disclosure and publication of an artifact A is checked
against the grants of every transitive input, and their compatible conditions are combined: every L1 attribution
string, the notice and share-alike duties of an ODbL input (ODbL 1.0 clauses 4.2–4.6, under which internal use is not
public use [FACT V-P, opendatacommons.org, read 2026-11-28]), and the limits of any L3 grant. The terms version, asset
or layer, artifact form, permitted venue, attribution and any permission travel through normalized facts, joined
tables, fitted cards and exports. Before acquisition, fit, transfer to a model provider, actor observation
delivery, debrief, replay opening or publication, check the actual recipient, purpose, venue, artifact form and
effective grants over all transitive inputs. This includes derived parameters, seeds and other inputs that can
reconstruct restricted material. Record the checked manifest and grant versions in the operation receipt.
A missing grant or incompatible conditions refuses with FPLINE-REF-344 (INV-DATA-10), independently of the
§7.5 confidentiality check. An owner ruling selects a supported disposition or records a permission the rights
holder gave. L4 remains excluded (INV-DATA-05). Fixtures cover mixed attribution and share-alike, a third-party
layer on a government host, and a Public-labelled prior with an internal-fit grant whose disclosed parameters
or replay opening would exceed the grant. A separately qualified rebuild from permitted inputs is available
where feasible.

Terms readings on 2026-11-27 [FACT V-P]: GTN's legal notice disclaims accuracy and endorsement and is silent on
automated access (`silent`). CER's robots.txt blocks named bad bots and allows `*`. data.ferc.gov allows all. EIA
disallows the §46.6 paths. PHMSA primis disallows `/matrix/`, `/sdp/`, `/tag/`, `/meetings/`, `/retirementnotice/`
and `/rd/`, none holding a catalog source. AER (copyright terms) and BCER ("All rights reserved") are L3. AER allows
noncommercial reproduction with source attribution and needs prior written permission for commercial redistribution
[FACT V-P, aer.ca copyright and disclaimer, read 2026-11-28], so an owner ruling alone cannot publish it. Viking's
Trellis site has no robots.txt and unread terms: `automated_access` is `unknown`, so no plan exists until a reading
is recorded (FPLINE-REF-340).

### 47.6 Provenance and content hashing

A fact's identity is its provenance (raw SHA-256, parser id and version, locator); equal values with different
provenance remain distinct. Each HarvestRun closes with a manifest over the exact received bytes. For a
reality-lane resolution, externally timestamp the canonical resolution manifest binding that raw manifest and
the exact row or item actually used (§50.8). Use the pinned independent timestamp policy. The receipt binds
the evidence record. Source-channel evidence establishes when the source disclosed the observation. [DESIGN; D-26]

### 47.7 Vintages and restatements

A FilingFact series is a chain of vintages, and each fact carries four coordinates: its reporting interval, its
evidenced source-publication interval, its raw acquisition coordinate (`retrieved_at`) and its parser and
fact-admission coordinate. Two reads differ [DESIGN; D-11]:
- *Operational as-known-at t* pins the decision cut and parser. Admit only vintages whose latest supported
  availability to the deciding principal is ≤ t (§9.7). Select the latest eligible version by the issuer's
  supported revision order or explicit scoped amendment edges. Later acquisition and parser admissions stay
  outside the cut. If an availability interval crosses t, exclude that vintage (208 if forced). If eligible
  versions conflict and their order is unresolved, return `conflicted` (207 on use).
- *Historical public-as-of t* is a labelled reconstruction. It can use later-recovered bytes when independent
  evidence proves the exact vintage was public by t. An unresolved publication time stays unknown.

Physical support and availability are separate. CER daily rows use their gas day for support and evidenced
publication for availability. Deadline clocks do not establish admission. §10.4 owns the D-26 first-disclosure proof.

No read returns lookahead (INV-DATA-09; Plumb's FPLINE-REF-208). A query across restated vintages without a vintage
policy is refused with FPLINE-REF-221. Amendments and resubmissions are new vintages linked by explicit amendment
edges with a scope (full replacement, named schedules, or ambiguous): unaffected facts keep their original vintages,
explicit withdrawals and nils are preserved, and an ambiguous overlay is refused. Nothing is overwritten (INV-DATA-08).

Known vintage hazards [FACT; MOR P04 C5; planning quickie, single run]:
- Northwest's 2026-08-20 Form 2 resubmission changed p.521, p.331 and notes but not p.520; PUDL keeps both vintages
  and replaced its nightly zip in place on 2026-11-27, so `ferc.pudl` pins a versioned release.
- PUDL's raw Form 2 tables carry ISO-8601 durations (`PT8685H`) in hour fields, mix total rows into station tables,
  and use `system_name_axis` inconsistently. p.518 peak-delivery dates are mixed free text ("February 4, 2022",
  "06/22/2021, 06/23/2021, 06/24/2021", "April 30 - May 2, 2021"), needing a range parser; p.508 dates are typed.

EBB vintages differ, under two obligations (MOR C079/C080). OB-OAC: one gas day has a scheduled-quantity vintage per
cycle (five since the third intraday cycle; four in 2015), posted "whenever capacity is scheduled". OB-NONOTICE:
no-notice volumes have a best estimate by 11:30 am Central on day D+3 and a revision within ten business days after
the month (284.13(d)(1)). Survey keeps each independently admitted vintage; "final" denotes the latest posting
under the query's supported ordering, and the quantity stays a posting
(INV-DATA-11; FPLINE-REF-245). The risk is F-B5-04 (vintage drift breaks a reproduction); KA-DATA-04 tests it.
**First disclosure (B7 D-26, F76) [DESIGN].** The operator's evidenced `posted_at` (CCT, converted to UTC) is one
source-channel input to §50.8. Apply §10.4's exact observation identity and earliest-public-disclosure rule across
all registered channels.

### 47.8 The EBB archive (D-13 as superseded by B7; MOR C008/C093)

**Posture [DESIGN; FINAL D-12, D-13].** The archive-only collector can start in week one with active
OPEN-EBB-HARVEST approval. The boundary in §47.3 checks the recorded operator, endpoint, dataset and action
on every collection route, including probes, manual admission and redirected requests. Revocation fences future
requests and new admissions under the withdrawn approval. Under the default, new archive collection is off.
The 2026-11-27 planning-time GTN receipt (§46.4) remains eligible for authorized offline replay. M0–M2 acceptance
is independent of the archive. The independently admitted 284.13(c) current customer-index snapshot (`ebb.ioc`)
stays on its own D-11 route even when both sources share a host, and remains distinct from archive approval on M4
acceptance paths as well (including GATE-CAP-01 / BD-216). Optional archive-fed M4 stages (such as Alliance archived
chromatograph composition under BD-217) stay separate conditional stages under `OPEN-EBB-HARVEST` (default `NOT-RUN`,
withholding archive-dependent claims when no other qualified source exists), while independently qualified non-archive
scope runs without archive input; consumers (BD-216, BD-217, BD-223) record which route was available and tolerate the
declared no-data branch without adding a WP-06 edge (§13.20).

**Scope [DESIGN].** Alliance US (Pembina), Viking (Trellis), GTN (tcplus) and NBPL (TC eConnects): OAC and scheduled
quantities per cycle, no-notice volumes, unsubscribed capacity, notices, location master, gas quality, imbalances,
and transactional reports inside their 90-day window (284.13(b)). The quarterly index of customers is a separate
snapshot harvester (`ebb.ioc`, §47.9). *Reason:* Alliance and Viking hold SYS-GAS-1 and -2 (D-14); GTN has the
deepest history and the XPress hindcast; NBPL is the recontracting case and P04 C1's reversal test. *Alternative
beaten:* the largest systems first (Transco, TGP), spending the politeness budget on systems with no slot.

**Backfill first, measuring retention per dataset [DESIGN; MOR C093].** On approval, the order is:
1. **Probe** each pipeline × dataset into a `RetentionProbe`: positively served days, sampled holes, pagination,
   date and cycle coverage, and relaunch boundaries. Bisection (about 16 requests, as in §46.4) locates a floor only
   where the observations support monotone availability. First observed served day, unsupported intervals and the
   confidence in any floor are reported separately; monthly re-probes detect `rolling{window}`.
2. **Backfill** verified windows with checkpointed page and coverage receipts, earliest proven expiry first; the system
   order breaks ties: Alliance and Viking (SYS-GAS-1/-2), then GTN from 2015-06-01 (WP-06). A forward budget for
   short-lived vintages is reserved from the first approved day, and gas-day, cycle and location identities reconcile
   idempotently.
3. **Forward-harvest**, putting first what rolls off: notices, intraday cycles, gas quality, imbalances, 90-day
   transactional reports, and any dataset whose probe shows short retention. Absent, unattempted, empty-supported and
   expired windows are recorded separately; a failed or incomplete response never closes an expected window.

**GTN backfill arithmetic.** 2015-06-01 to 2026-11-26 is 4,197 gas days at 216–290 rows per day and about 400 bytes
per row, roughly 0.4–0.5 GB of JSON [FACT for the inputs, §46.4; arithmetic]: 4,197 requests at one day each, 70
days under the 60-per-day cap, or ⌈4,197 / w⌉ at w days each; w = 30 (about 3.5 MB per response) is 140 requests,
four days at a 40-a-day backfill budget beside forward polls. That w > 1 returns a whole range is [HYP]; single-day
responses came back complete (`total` = `page_size`), and a two-day test under §47.3 admission checks it before sizing the approved plan.

**What cannot be backfilled.** Viking's postings moved to Trellis for gas day 2025-12-01 and its legacy host now
redirects away (§46.4), so its pre-migration history is probably absent from any free EBB [HYP; the Viking probe
tests it]. 284.12(b)(3)(v) obliges the pipeline to keep at least three years of everything it displayed and
transacted electronically, to be able to regenerate it, and to sell the archive "for a reasonable fee" [FACT V-P;
eCFR versioner XML for 2026-11-25, re-read 2026-11-28; 284.13(b); §46.4]. Three years is a minimum, not a maximum:
the paragraph sets no ceiling and no deletion rule. Uri (February 2021) and Elliott (December 2022) now lie outside
the guaranteed window, so a purchased archive of them is unverified, not impossible: a provider may retain and sell
older history, and GTN's free served history already covers both (§46.4). Each window keeps one of the `RetentionProbe`
availability classes (§47.2), and `absent` needs positive evidence. Under an owner-authorized purchase (OPEN-DATA-10),
Survey first inspects the provider's actual dataset, date and cycle catalogue, and only then estimates the purchase's
research value. Acquisition and contemporaneous publication are separate checks: purchased bytes enter an operational
read only after their own admission, and a historical public-as-of reconstruction uses them only under §47.7's
evidence rule, since buying history later does not show what an agent could have known then. [DESIGN]

**Failure mode F-B5-06 (the door closes).** If an EBB blocks automated access, or NAESB R26007 produces a registry
for bulk access, the harvester stops (INV-DATA-07), the archive keeps what it holds, and registration under the
owner's identity becomes an owner item (OPEN-DATA-8). Nothing in M0–M2 changes.

### 47.9 Harvester register and milestone placement

| Harvester | Sources | Cadence | Collection starts | First gate that reads it | Owner dependency |
|---|---|---|---|---|---|
| `ferc.ecollection` | Current and month-qualified eCollection RSS, the Public Submission History, and Form 2/2-A/3-Q/6/6-Q XBRL instances, including the Jan–Sep 2026 3-Q YTD set (§46.3) | Daily; hourly in filing season (the feed holds only 650 items). Consecutive snapshots without overlap open a gap, reconciled month by month against the submission inventory; SLO-RB-01 latency is reported apart from completeness | Week 1 | KA-RB-04 census (M0); the 3-Q information cutoffs of §50.7's remainder forms (M0); KA-RB-05/official as-filed Form 6 Page 700 for B3's FY2023–2025 scope, selection frozen before any residual opens (M1; D-11); B5 T-5 3-Q parse (M2); Survey's share of SLO-RB-01, ≤ 2 h from feed item to `ff_` facts [TARGET] | none |
| `ferc.pudl` | PUDL `ferc2_*`, `ferc6_*`, pinned to a versioned release (§47.7) | Per release | Week 1 | KA-RB-01R, -03, -04 staging (M0); GATE-TRF-COS staging of Page 700 duration and instant facts, each match verified against the official filing (M1; D-11) | CC-BY attribution |
| `ferc.data_api` | data.ferc.gov 26, 27, 28/29, 34, 45; plus optional owner-gated Form 552 extension (0/1, catalogued by BD-049, zero D-12 acceptance edge) | Weekly; 549B quarterly; 552 annual | Never under the default | None: CIDs come from eCollection and PUDL, and 549B content from posted indexes (`ebb.ioc`). KA-RB-05's historical oracle is B3's archived dataset-45 export, never a new keyed pull; if it is unrecoverable, D-11's official fallback applies | `OPEN-DATA-KEY` and §47.5 source terms (D-12 default: keyed inputs `refused`) |
| `ferc.elibrary` | **M0 named-accession lane:** one-time pinned captures of **KA-RB-01 oracle workpapers** (accessions 20251120-3018, 20260424-4000, BD-060; §46.3), required KA-RB-02 notices/tariffs (`IS25-634`, BD-063) and named KA-RB-GAS NGA §5 appendices, using compliant capture or authorized manual registration (`fpline survey raw register`, §47.3) where eLibrary blocks scripts (§25.13). **M1 staged monitoring lane:** watched dockets (first-system RP/IS dockets, CP22-2 and the order/policy-statement dockets derived from the `LegalProposition` registry, §47.10, BD-165) | M0: one-time named captures, hashed and sealed with explicit docket scope and admissible capture paths; M1: staged daily docket watch (manual fallback on script blocks) | **M0** (named accessions only); **M1** (watched-docket monitoring; `OPEN-DLV-8`) | KA-RB-01, -02 (M0 acceptance); KA-RB-GAS (registered M0); registration resolutions (M2); XPress hindcast (M3); `LegalProposition` reviews (M1+, §47.10) | none (no key; availability `P`; manual admission where scripts block) |
| `ferc.etariff` | eTariff XML for Alliance, Viking, Keystone, SFPP, Epping, Marketlink, GTN, NBPL | Weekly diff | M0 | KA-RB-02 movements (M0); tariff rule cards (M1); `LegalProposition` reviews of filed provisions and non-conforming agreements (§47.10) | none |
| `bls.ppi` | BLS API v1, the PPI series each notice names (§46.8) | Monthly, vintages kept | M0 | KA-RB-02 multipliers (M0) | none (no key) |
| `reg.ecfr` | eCFR XML via the versioner API: a pinned edition of every CFR part named in `registries/reg_citations.toml`, derived from that registry and never listed by hand (at this draft 27 parts: 17 CFR 244; 18 CFR 1c, 154, 157, 201, 260, 284, 341, 342, 343, 346, 352, 357, 358, 380, 385, 388; 30 CFR 1202; 40 CFR 60, 98, 121; 49 CFR 190, 191, 192, 195, 199, 1520 [FACT; grep of the Part drafts, 2026-11-28]); Federal Register NPRMs on the same set (PHMSA-2025-0019) | Weekly (OB-REGWATCH) | M0 | KA-DATA-01, GATE-REG-01 quote check (M0), which fails a citation whose part has no pinned edition; GATE-REG-02 and its emissions instance GATE-BLOW-02, watching the same set (M1) (IW-08); `LegalProposition` reviews, with the non-CFR authorities of §47.10 | none |
| `ebb.archive` | Alliance US, Viking, GTN, NBPL postings (§47.8) | Under the default, none; on approval, evidence-bounded retention probes, then backfill with a reserved forward budget for expiring vintages, then 5 cycle polls a day; notices hourly | Terms read from M0; collection **week 1 after approval** | None before M3; GATE-GYM-PARITY-01 (M3); GATE-DATA-05, KA-DATA-05 and KA-DATA-09 (M3, class `cond:OPEN-EBB-HARVEST`); Alliance quality for GERG-2008 (M4) | `OPEN-EBB-HARVEST`; purchases OPEN-DATA-10 |
| `ebb.ioc` | Posted 284.13(c) indexes: Alliance, Viking, GTN, NBPL; Northern Natural (C000060, whose index B7 read, §46.3) as a second fixture host | Quarterly (first business day) | Terms read per host by M0 (INV-DATA-02); collection M1 | `CapacityRight` and `PositionEvent` starter (M1, D-11); §49.7; NBPL recontracting (D-38) | none (no key; OPEN-DLV-6 resolved). A host whose `automated_access` is `unknown` (Viking's Trellis, §47.5) or whose index renders only by script gets no plan and a recorded `refused` gap. The M1 pilot's acceptance runs on GTN (terms `silent`, §47.5) and on any other host whose reading is recorded, and never waits on the rest |
| `cer.opendata` | Throughput and capacity (all files), apportionment, incidents, tolls, financials, attributes; project condition status (`conditions.csv`, after source qualification and its first CSV fixture, §46.11) | Daily check; every quarterly update archived (overwritten in place); conditions daily | Week 1 | KA-RB-03 and BoundaryCoverage (M0); reality lane (M2); §27.9 diligence twin's condition table (M4) | OGL attribution |
| `phmsa.files` | **M0 pinned offline public inputs (BD-288):** OPID list and NPMS county mileage with source terms and raw digests (consumed by BD-072; no M1 PHMSA file enters M0 closure). **M1 named owner:** annual reports, incidents, flagged file and enforcement TXT | M0: pinned offline capture; M1+: monthly | M0 (OPID/NPMS via BD-288) / M1 (annual reports & enforcement) | GATE-NET-XWALK-01 (M0, OPID/NPMS only); GATE-GIRTH-PUB-01 (M2); GATE-HOOP-GEN-01 (M4) | Manual download for the blocked host |
| `eia.bulk` | NG, PET, STEO, EBA bulk ZIPs; WNGSR CSV | Manifest daily; storage weekly | Week 1 | Reality-lane storage family (M2); GATE-GYM-PARITY-01 (M3); GATE-STOR-01 aggregate scope (M4; §46.6) | API key optional |
| `eia.files` | **M0 EIA-176-only capture (BD-288, WP-05/10):** independent pinned offline EIA-176 company table with source terms, vintage, raw digest and source-table locators for BD-072 (§11.15). **M1 onward:** Projects tracker, state-to-state, full NGQS 176/191 (public EIA-191 fields only, §46.6), EIA-860/923/930 | M0: pinned offline EIA-176 company table; M1+: per release | M0 (EIA-176 company table only) / M1 (all other `eia.files`) | GATE-NET-XWALK-01 (M0, EIA-176 pin only); §48.7 capacity reconstruction (M3); GATE-STOR-01 field-characteristic and base-gas scope (M4) | none |
| `noaa.weather` | GHCN-Daily via ADS, CPC degree days, Storm Events | Daily | M2 | Hindcasts (M3) | none |
| `epa.ghgrp` | Envirofacts Subparts W and C; ECHO | Annual; monthly | M3 | D-34 methane screen (M3) | none |
| `geo.context` | 3DEP, 3DHP, SSURGO, landslide v3, NSHM, NFHL, EIA 2020 shapefiles, HIFLD mirror, TX RRC, BOEM and BSEE; Survey owns M3 source-capture, digest, grant and comparable-scope receipts ahead of BD-208, retaining explicit `unavailable` outcomes where grants or comparable scopes are absent (§48.6) | On demand per system | M3 | GATE-NET-RECON-01 (M3, ahead of BD-208) | Rulings for L1–L3 layers (`OPEN-DATA-6`, `OPEN-NET-1`; §47.5) |
| `ca.provincial` | AER Pipelines_SHP, BCER, Saskatchewan, StatCan WDS, TSB (manual) | Monthly | M3 | §49.4 joint priors (M3) | AER and BCER licence rulings |
| `markets.free` | CFTC COT; CAISO, NYISO, MISO fuel mix | Weekly; daily | M4 | §15 market drivers (M4) | none |
| `sec.edgar` | Submissions and companyfacts for parents | Quarterly | M4 | Dealroom twins (M4) | Declared contact (OPEN-DATA-7) |
| `mx.cenagas` | CENAGAS bulletin; CNE datasets | Monthly | M6 | none (note only) | none |

Collection can precede the milestone that uses it (D-12). M0 public-source acquisition and named internal
Ratebase evidence run in the internal ShadowPublic deployment of §6.3, with the authenticated harvester
principal and source grants. M2's agent-facing workbench reads through entitled anchors and retains the original
acquisition anchor, evidence policies and provenance when consuming admitted records.

### 47.10 Freshness and schema drift

A source is **stale** when now − last complete validated vintage > expected publication window + tolerance [DESIGN].
Transport health (last HTTP success, 304s, repeated unchanged payloads) is tracked apart from data coverage by
dataset, which advances only after the expected keys, units, report period and file completeness verify; missing
windows stay listed beside the last valid object. A decision-facing claim needing an overdue slice is refused
(FPLINE-REF-241), a historical query bound to an explicit complete vintage is not. A `SchemaFingerprint` change
quarantines new facts until the parser passes its golden fixtures (FPLINE-REF-242; F-B5-12). EIA's staff cuts (R6 §2)
make this a standing need.

**Anchor diffs and watches (IW-05).** Survey's log records are the CELL-SRC and CELL-FIL delta kinds of
`fpline anchor diff`: new `FilingFact`s and vintages; stale sources, schema quarantines, terms changes, cease events
and moved retention floors. A `WatchRule` (`wch_`) such as "any CELL-FIL fact for CID C000581 at Form 2 p.520"
raises OB-WATCH, which reruns the dependent screens and resolutions in filing season (SLO-RB-01, M1). [DESIGN]

**Authority watch (C-21) [DESIGN].** A pinned CFR edition cannot see every change to an operative legal
proposition. A policy statement or order, a filed tariff provision or non-conforming agreement, or a court outcome can
change it while the cited CFR paragraph stays byte-identical; the stale negotiated-rate rule that C-01 corrects is
the reference case. §19.6.1 owns the `LegalProposition` (`lpr_`) registry, its fixtures, the review a source
change opens and the review's four outcomes (C-21). Survey's side is the watch. It covers each proposition's whole
authority chain, derived from that registry like `reg.ecfr`'s part set:
- regulations through `reg.ecfr` and the Federal Register (BD-165's OB-REGWATCH);
- orders and policy statements through `ferc.elibrary`'s M1 staged watched-docket lane (or authorized manual capture where scripts block, §47.9);
- filed provisions and agreements through `ferc.etariff`'s weekly diff;
- a court outcome through an authorized manual acquisition (§47.3), or through the FERC issuance that implements it.

A changed authority source is a CELL-SRC delta. OB-REGWATCH raises it against every `lpr_` that cites the source,
and §19.6.1's review then covers the dependent propositions, fixtures, economic assumptions and renderers. The watch
never decides a disputed reading, and it never closes a review itself.

### 47.11 Agent surface

Verbs are generated from the one registry (D-31; §44.3). Modes: G Gym, S Shadow, L Live.

| Verb | Class | Input | Output | Refusals |
|---|---|---|---|---|
| `fpline survey source list` / `source show <key>` | read | Filters (family, feeds §, licence, access) | `SourceCard`s with terms, freshness and the retention block | — |
| `fpline survey terms show <key>` | read | Source key | `AccessTerms`, robots result, owner rulings | — |
| `fpline survey source check <key> --window` | compute | Source, window | GSL dry-run §47.3 admission; an admitted `HarvestPlan` reports request count and budget | 340, 341, 342, 343, 344, 345 |
| `fpline survey source harvest <plan>` | record → `harvest` | Plan id, idempotency key | `HarvestRun` receipt; admitted M0 internal ShadowPublic service path under §47.3; an unchanged accepted request returns `already_prepared` with its original typed outcome | S or L, authenticated harvester service only; G → 305 for an eligible principal; MCP dispatch → 309; §47.3 and §47.12 refusals |
| `fpline survey raw get <sha256>` | read | Hash | Bytes authorized for this recipient and operation (§47.5) | 246, 344 |
| `fpline survey raw register <file>` | record → `ingest` | Manual file with URL, time and role, submitted by an authorized human in S or L | `RawObject` after §47.3 admission | 246, 340, 343, 344; G → 305 for an eligible principal; MCP dispatch → 309 |
| `fpline survey provenance show <fact>` | read | Fact id | Provenance chain to raw bytes and locator | 246 |
| `fpline survey vintage list` / `vintage diff` / `vintage get --as-of <t>` | read | Series, instants | Vintage chain; §47.7's as-of value | 207, 208, 221 |

`record` verbs append to the authority log under an authenticated principal, with no release token (ADR-LEAD-07).
Refusals carry ranked repairs, e.g. "data.ferc.gov needs a key (`OPEN-DATA-KEY`): use eCollection CIDs or the
posted index".

### 47.12 Invariants, refusals and gates for §47

- **INV-DATA-05** L4 is never ingested (CEII, PIMMA, HIFLD Secure, SSI, CER s.60/s.61 orders). **INV-DATA-06** No
  access control is defeated and no robots-disallowed path fetched. **INV-DATA-07** A cease, block or `prohibited`
  terms change stops the source within 24 h. **INV-DATA-08** `RawObject`s are immutable; corrections are new
  vintages. **INV-DATA-09** No operational read sees evidence admitted after its anchor, and no reconstruction admits
  a vintage without evidence of public availability by its cut. Decision reads apply both cut membership and
  evidenced availability (§47.7). **INV-DATA-10** Check transitive grants and compatible terms at every relevant
  operation boundary under §47.5 and record the manifest and grant versions. **INV-DATA-11** EBB quantities are never `Measured`.

| Code | Family | Refused when |
|---|---|---|
| FPLINE-REF-240 | evidence (§7.6) | A source is used or harvested without a `SourceCard` |
| FPLINE-REF-241 | evidence (§7.6) | A decision-facing claim reads a stale source |
| FPLINE-REF-242 | evidence (§7.6) | Facts from a drifted schema are used before parser revalidation |
| FPLINE-REF-245 | evidence (§7.6) | A scheduled EBB quantity is used where a measured class is required |
| FPLINE-REF-246 | evidence (§7.6) | A value has no provenance chain to raw bytes |
| FPLINE-REF-247 | evidence (§7.6) | Re-parsing the raw bytes does not reproduce the fact |
| FPLINE-REF-340 | walls (§7.6) | Terms unresolved or prohibited, or no active owner approval covers the requested EBB archive operation (§47.8) |
| FPLINE-REF-341 | walls (§7.6) | The path is disallowed by robots.txt for our client string |
| FPLINE-REF-342 | walls (§7.6) | An access control is present (login, CAPTCHA, bot challenge, missing key) |
| FPLINE-REF-343 | walls (§7.6) | The material is in a restricted class (INV-DATA-05) |
| FPLINE-REF-344 | walls (§7.6) | Requested operation exceeds a transitive grant or its compatible conditions (§47.5) |
| FPLINE-REF-345 | walls (§7.6) | The request would exceed the host budget |
| FPLINE-REF-346 | walls (§7.6) | A public output names a real pipeline before the owner's naming decision (D-I) |
| FPLINE-REF-347 | walls (§7.6) | A cease request or block is active for the source |

Survey reserves FPLINE-REF-240…259 (evidence) and 340…349 (walls; §45 owns the family). Vintage refusals use Plumb's
221 VintageUnspecified, 208 AvailabilityLookahead and 207 Conflicted (§7.6). Gym hook: harvesting never runs in Gym
mode; Shadow postings are generated with the cycle timing measured here (§47.4).

| Test | What it checks | Pass [TARGET] | Milestone |
|---|---|---|---|
| GATE-DATA-02 | Provenance completeness and reproducibility: every fact in a release traces to raw bytes; re-parsing all raw objects reproduces all facts; Survey's direct controls catch the seeded identity, period/vintage, scale, duplicate and silent-drop faults on its Form 6, Form 2, tariff and BLS inputs (the D-11 mutation gate) | 100%; bit-identical; 100% detection in each seeded class | M0 |
| GATE-DATA-03 | Governor properties and 30-day receipt replay with concurrent workers, restart, Retry-After, redirects, changed terms, stale 304s and an interrupted BD-232 handoff. Mock an archive and customer index on one host. Try generic planning and bootstrap, probes, link checks, queued retries, redirects and manual admission before approval; then revoke one scoped grant. | Zero over-budget or disallowed requests or new admissions, including after revocation. The admitted current index still works, the handoff preserves the cursor, original request times and residual host budget with one active requester per feed, and unchanged, invalid or partial replies add no coverage. | M0 (governor); continuous |
| KA-DATA-03 | eCollection feed parser on the pinned 2026-11-27 snapshot reproduces the form counts (3-Q gas 156, 3-Q electric 257, 6-Q 232, 1-F 2, 1 2, 2-A 1); a replay after rollover with a skipped month and overlapping month-qualified results | Exact snapshot counts. A complete-cohort claim needs each in-scope submission ID and status reconciled to the official inventory; migrated records stay their own source class; an unresolved range, source disagreement or missing original is reported as a gap | M0 |
| KA-DATA-04 | As-of reads on Northwest's 2026-08-20 Form 2 revision return the original and revised p.521 and p.331, and the same p.520 (MOR C093). Exercise late ingest, clock uncertainty spanning a cut, unresolved revision order, a new parser, partial amendment and withdrawal. | Exact source bytes, schedule coverage and receipt at each eligible cut. No inferred availability from fetch time alone and no guessed revision order. | M0 |
| KA-DATA-10 | Retention probe on a pinned replay: GTN's recorded responses return 2015-06-01 as the first observed served gas day; seeded variants add a non-monotone hole and a silently truncated response; a live re-probe records the same day or a moved one. Synthetic availability fixtures (P-21): a provider whose catalogue shows ten years stays an eligible source for a storm older than three years; a provider with three years of confirmed retention is not classified `absent` on the first day past its window; a purchased archive enters no operational read before its own admission (§47.7) | Exact observed days on replay; unserved gaps and incomplete pages reported with their uncertainty; only supported live observations recorded as FACT; every fixture's availability class and admission cut exact | Trigger, in no acceptance closure (D-12 firewall; BD-068 is WP-06 work): the replay runs with BD-068, and the live probe is class `cond:OPEN-EBB-HARVEST` |
| GATE-DATA-04 | EBB archive health monitor and fault fixtures as defined in §52.3 | Monitor only (D-13) | Week 1 after approval |
| B5 T-5 | Parse 3-Q XBRL for all gas filers | As B5 | M2 |
| B5 T-7 | Polite EBB harvest, backfill first | Only if the owner approves `OPEN-EBB-HARVEST` | Week 1 after approval |

- **OPEN-DATA-7 (owner).** EDGAR requires a declared User-Agent contact: whose? Until decided, `sec.edgar` stays off.
- **OPEN-DATA-8 (owner).** Whether to request NAESB registration if R26007 creates a bulk-access registry.
- **OPEN-DATA-10 (owner).** Whether to buy archived EBB history: the at least three years 284.12(b)(3)(v) guarantees
  "for a reasonable fee", and any older history a provider's catalogue shows (§47.8). Viking's pre-2025-12-01
  postings come first if its probe confirms they are not served, then NBPL and Alliance if theirs show short
  retention; Uri- and Elliott-era windows only where a catalogue shows them. Until decided, nothing is bought and
  claims needing that history are `refused` (§46.4, §47.8).

## 48. The identifier crosswalk and network reconstruction

### 48.1 Purpose and readers

- **Agent:** is FERC C000581 (Viking) the same company as an OPID and as the receiver of CER's Emerson I export, and
  how sure is the system? Which interconnects are verified, and which merely intersect on a map?
- **Reviewer:** which parts of the Alliance and Viking networks are public fact, transferred, or assumed?

Alignment (§11.10) owns the `IdentifierLink` schema, the register and its invariants. Survey runs the procedures
and emits links, events and control points; it never writes a compiled graph. [DESIGN; §11.14]

### 48.2 Identifier schemes Survey resolves

| Scheme | Issuer | Example (verified) | Appears in | Join path |
|---|---|---|---|---|
| FERC CID | FERC | C000118 Alliance US; C000581 Viking; C001060 "South Bow (USA) LP" (Keystone); C003649 Marketlink; C000516 GTN; C000626 NBPL; C000060 Northern Natural | XBRL feed, 549B, 549D, **EBB location masters** (284.13(f)) | Spine key for FERC filers [FACT; B5 W13; B7 D-14; §46.3] |
| FERC DBF respondent ID | FERC (legacy) | Integer | Form 2/6 DBF 1996/2000–2020 | Name and year to CID (PUDL maps Form 1 only) |
| PHMSA OPID | PHMSA | Integer ≤ 5 digits | Annual reports, incidents, enforcement, NPMS, TX RRC `OPS_ID` | Name + commodity + state overlap to CID |
| EIA company ID | EIA | Integer | EIA-176 (NGQS) | Name to CID and OPID |
| EIA-191 storage field ID | EIA | Assigned per company and state; can change when ownership changes (§46.6) | EIA-191 public rows (NGQS, PUDL) | Holder–operator–field–account bridge: field ↔ operator via EIA ID and state, operator ↔ Form 2 p.220 respondent via CID; one reservoir's IDs are linked across ownership epochs, never assumed stable |
| CER company and key point | CER | "South Bow GP (Canada) Ltd."; "Border", "Emerson I" (49.0018, −97.0571), "Kingsgate", "Monchy"; no numeric IDs | CER CSVs | Name normalization; key point → EBB location by name and position |
| EBB location code | Each pipeline | GTN 3498 KINGSGATE (receipt), 3500 FLOW PAST KINGSGATE (segment), 1820 MALIN (delivery) | Location master, OAC, 549B points | Issuer-exact via up/down CID [FACT V-P; §46.4] |
| TSP number | Pipeline (NAESB common code) | GTN TSP 006912885 | EBB headers | TSP → CID through the EBB's own header |
| TX RRC P-5, T-4 | Texas RRC | 6-digit; 5-digit | RRC shapefile | `OPS_ID` + `P5_NUM` give OPID ↔ P-5 directly |
| AER licence/segment, BA code | AER | `Pipeline_Licence_Segment_Id` | Pipelines_SHP | BA code ↔ name ↔ CER company |
| GHGRP facility, FRS | EPA | 7-digit; 12-digit | Envirofacts, ECHO | Facility ↔ station by coordinates, parent and name |
| SEC CIK, LEI | SEC, GLEIF | 10-digit | EDGAR | Parent ↔ subsidiaries via Exhibit 21 and Form 2 p.102 |
| County FIPS | Census | 5-digit | NPMS county mileage, TX RRC file names | Spatial backbone |
| NPMS `PLINE_ID`, `SYS_NM`, `NPMS_SYS_I` | PHMSA / operators | Strings | NPMS viewer attributes; TX RRC shapefile | System-level join (Texas); viewer only elsewhere |

### 48.3 Matching

Candidate pairs (a, b) are blocked by commodity and by state overlap, then scored with a Fellegi–Sunter model over a
comparison vector γ (normalized name, commodity, state-set overlap, county-set overlap, coordinates where both
sides have them):

  w(γ) = Σⱼ [ γⱼ · ln(mⱼ / uⱼ) + (1 − γⱼ) · ln((1 − mⱼ) / (1 − uⱼ)) ],
  P(match | γ) = 1 / (1 + exp(−(w(γ) + ln(π / (1 − π))))),

where mⱼ = P(agree on j | match), uⱼ = P(agree on j | non-match) and π is the prior match rate, fitted by EM on
unlabelled pairs. Names are normalized by case folding, accent stripping and removal of entity suffixes ("LLC",
"L.P.", "Company"). State overlap is the Jaccard index J = |S_a ∩ S_b| / |S_a ∪ S_b|, where S_a is the Form 2 p.514
state set and S_b the NPMS county-mileage state set for the OPID. [DESIGN; R6 §17.2]

- **Issuer-exact links** (284.13(f) up/down CIDs; TX RRC `OPS_ID`/`P5_NUM`; an EBB TSP header) get confidence 1
  unless another issuer-exact link contradicts them.
- **State rules.** `known` if P ≥ 0.98 with no contradiction; `conflicted` if the top two candidates are within 2 nats
  of w, or an issuer-exact link disagrees; otherwise `estimated`. A `conflicted` link is never used to join facts in
  a decision-facing output (FPLINE-REF-248; P3a's REF-210 covers links below a requested confidence floor).
- **Calibration.** The P(match) scale is checked on the hand-labelled audit set of GATE-NET-XWALK-01 (≥ 100 links,
  precision ≥ 0.98 at `known`, calibration within ±0.05 per decile). [TARGET; §11.15] Thin and empty deciles follow
  OPEN-GYM-STAT-7's record-only default (P7 §54.3).

*Reason:* Fellegi–Sunter gives a probability per link from a few inspectable parameters. *Alternative beaten:* a
learned name-embedding matcher, which needs labels that do not exist for most schemes and cannot explain a match.

### 48.4 The location graph from EBB location masters

Each `Location` record carries pipeline CID, location code, name, direction of flow, zone, upstream and downstream
CIDs, type, status and dates, as 284.13(f) requires. Company relations, point identities, route hypotheses and
counts are separate evidence surfaces. When A lists B's CID at a, B lists A's CID at b, and names and counties agree
(the mutual-listing rule), the company relation is `issuer_exact` and a–b is a candidate link. The point edge is
`issuer_exact` only with reciprocal point identity, such as a documented meter or point-pair cross-reference at
matched effective dates; same-name or same-county alternatives stay unresolved without it. One-sided listing is
`estimated`, and a map crossing supplies only geometry evidence. A test holds two distinct points in one county with
identical normalized names.

A topology never infers flow from geometry. Each edge keeps nine separate edge attributes (not the D-02 hard-false
flags): `geometry_intersection`, `verified_interconnect`, `operating_direction`, `pressure_compatibility`,
`commodity_compatibility`, `contractual_right`, `capacity`, `effective_date` and `source_confidence` (INV-DATA-12)
[DESIGN; deep-research-result-chatgpt.md:390]. Border points join CER key points to EBB locations by name and
position: Kingsgate ↔ GTN 3498; Alliance "Border" and TC Mainline "Emerson I" ↔ the Alliance US and Viking receipt
points, to be matched from the location masters [FACT V-P for GTN; DESIGN for Alliance and Viking]. Survey owns the
M3 source-capture, digest and comparable-scope location receipts ahead of Alignment compilation (BD-208), preserving
explicit `unavailable` outcomes whenever an operator's location master or archive is absent.

### 48.5 Stations

Form 2 pp.508–509 rows become station candidates (`STA-`) with units, certificated HP, fuel (Dth), electricity
(kWh), run hours and the station-peak date. They are matched to HIFLD-mirror compressor points, GHGRP `W-TRANS`
facilities and ECHO records by name, county and coordinates, using §48.3. GTN's 2025 Form 2 has 14 station rows and
528,086 HP; NBPL's shows 18 rows and 516,600 HP [FACT; B5 §8.4, W12].

Horsepower has three public values that can disagree: certificated (the order), in service (the in-service filing)
and reported (p.508). GTN XPress (CP22-2-000) certificated Athol 49,300 → 58,470 HP, Starbuck 54,000 → 86,640 and
Kent 47,900 → 57,070, while the 2025 p.508 (published 2026-03-19) still shows 49,300, 53,800 and 47,900, although
the project was reported in service in December 2024 [FACT; MOR C087; E109]. Each value is its own dated claim; HP
is `conflicted` until an in-service filing resolves it. The step is a hindcast natural experiment (§50.7; C092(v)).

### 48.6 Routes

NPMS line geometry is PIMMA (L4), so routes are reconstructed. Alignment's five location objects stay distinct
(§11.3 owns them), and the reconstruction fit changes exactly one, `ReconstructedGeometry` [DESIGN; P-20]. Survey
owns the M3 `geo.context` and NPMS county-mileage source-capture, raw-digest, §47.5 grant and comparable-scope input
receipts ahead of Alignment's route reconstruction (BD-208), retaining explicit `unavailable` outcomes whenever a
layer lacks an approved grant (`OPEN-DATA-6`, `OPEN-NET-1`) or comparable scope. Its inputs
are `SourceGeometry` objects, each a candidate polyline hashed as received and never edited (INV-DATA-08): the EIA
2020 shapefile, the HIFLD mirror, FERC environmental-document route maps, the TX RRC shapefiles where they apply, and
OSM (L2, quarantined). NPMS county miles, Form 2 p.514 line lengths and certificate mileposts are reported mileage,
observations the fit never changes. Physical chainage and LRS calibration move only through §11.4's receipted
transforms, after the geometry. Restationing or recalibrating moves events along a fixed polyline and changes no
county length, because m_c(g), the geodesic length of geometry g inside county c, depends on the geometry alone. A
county total moves only through a new `ReconstructedGeometry`, and each move carries its displacement [FACT for the
arithmetic; `planning/review/R5-sims/P6/p20_route_reconstruction.py`].

**Error model [DESIGN].** The county-mileage file is matched to its published operator, commodity, vintage and
network coverage. One OPID can hold two lines in a county, so the observation binds the aggregate of the matched
in-scope routes R, and only where that aggregate is complete and comparable. For OPID o and such a county c,

  M_c = Σ_{r∈R} m_c(g_r) + e_c,

where g_r is the `ReconstructedGeometry` of route r and e_c the error between reported and geodesic length. Its
budget σ_c is declared per county from named parts: the source's rounding and reporting basis, the county-boundary
vintage, the source geometry's simplification error (fitted under KA-DATA-06), and the gap between along-pipe and
horizontal length. A 5% grade alone makes 3-D length exceed horizontal length by 0.1249%, about 0.12 mi per 100 mi
[FACT for the arithmetic; same script]. The fit minimizes

  Σ_c (M_c − Σ_{r∈R} m_c(g_r))² / σ_c² + Σ_r δ_rᵀ Λ_r⁻¹ δ_r

over the displacements δ_r of each g_r from its source geometry. Λ_r is the displacement prior from the source's
positional accuracy (σ_pos), and matched station and border points hold within their own positional uncertainty. A
county with unmatched in-scope lines (partial operator coverage) adds no term, so no geometry is bent to absorb its
gap: its unallocated mileage U_c = M_c − Σ_{r∈R} m_c(g_r) is reported with its uncertainty and never spread over
matched routes, and a U_c below −σ_c flags a conflict. The fitted residual of each complete county is then tested
against GATE-NET-RECON-01's ±0.5 mi county bound [TARGET], reported beside σ_c. A county whose declared σ_c exceeds
the bound is listed apart, since the bound cannot discriminate there, and counts neither as a pass nor as
`conflicted`. Counties that miss the bound are `conflicted` (FPLINE-REF-249 if used as `known`).

**Hypotheses, not one route.** Two different geometries can share every county total [FACT for the arithmetic; same
script], so every geometry that fits within the budgets stays a separate `ReconstructedGeometry` hypothesis, and
aggregate closure never promotes an individual route to `known`. 3DEP elevation is sampled along each hypothesis;
position uncertainty propagates as σ_z ≈ |∇z| · σ_pos into the static-head term (§13), and the static-head spread across
hypotheses is reported, notably near steep terrain and high points. σ_pos for EIA's small-scale lines is [HYP],
tested against TX RRC lines for the same OPIDs (KA-DATA-06). The retained hypotheses feed Alignment's control points
(§11.4); reconstruction writes events and control points, never a compiled graph (INV-DATA-13). NPMS Viewer tiles
are not harvested. [DESIGN]

### 48.7 Capacity

Capacity has several public meanings, and each is a separate claim with its type: design (284.13(d)(1) postings),
operating (EBB), certificated (orders), observed peak (p.518), annual peak-day (284.13(d)(2)), border crossing (EIA
state-to-state) and CER key-point capacity. They are compared, never averaged. [DESIGN]

A worked check: GTN's EBB Kingsgate design capacity was 2,850,301 MMBtu/d on 2021-02-16; CER's was 79,400 10³m³/d,
or 2,844,688 MMBtu/d at CER's fixed 37.80 GJ/10³m³ and 1.055056 GJ/MMBtu, within 0.2% [FACT; planning quickie,
single run, §46.4 and the CER Foothills file] (KA-DATA-05). It rose to 3,043,102 MMBtu/d by 2025-06-01 after XPress
[FACT; MOR C087]. NBPL's capacity is a known conflict between sources (ΔE-B5-1), kept `conflicted`.

### 48.8 The balance identity and its anomalies

For physical quantities, receipts − deliveries = fuel + shrink + Δlinepack + losses (LAUF) [DESIGN; D-08]. Form 2
p.520 cannot test it: its "quantity delivered" already includes compressor fuel, and receipts − deliveries equals the
LAUF line exactly for 97/104, 100/106, 102/105, 103/107 and 100/105 filers in 2021–2025. The p.520 balance is a
construction identity with near-zero finding power, and the formula applied to p.520 would subtract fuel twice
[FACT; MOR C020/C092(i)]. KA-RB-04 (508/508; 491/508 complete-case; 512/537 zero-fill) certifies extraction and
the filed convention, a census, not evidence that LAUF is a plug or of measurement quality (B7 D-11; INV-RB-04).
Findings come from cross-schedule and cross-source identities [FACT; MOR C020]:
- Σ p.508 station fuel = p.520 fuel for 53–59 of 78–82 matched filers a year and differs for 23–28, many by exactly
  +100%: a subtotal row counted with the stations, a parser cleaning hazard, not a finding. Alliance, GTN and NBPL
  foot exactly.
- Untested, registered as M1 `CalibrationTarget`s: EBB schedules against p.299, 549B MDQ against design capacity,
  Page 700 against the ceiling, retained against used fuel.

Two public anomalies shape the use of p.520:
- About 37% of filers report negative LAUF (ΔE-B5-3), so a negative value is not by itself an error.
- For 10–14 filers per year, p.520 annual deliveries ÷ 365 exceed the p.518 peak day (MOR P04 C6); for them p.518
  is not a capacity bound, and the pair is an issuer discrepancy (D-11 packet state). This p.518-versus-p.520
  discrepancy is evaluated as a pinned cross-schedule diagnostic under BD-084 and BD-300 (separate from BD-083's p.520
  census), recording an explicit `unsupported` outcome whenever p.518 cannot serve as a capacity bound; it never
  relabels a reporting convention as a physical finding [DESIGN].

### 48.9 Agent surface, gym hooks and tests

| Verb | Output | Refusals |
|---|---|---|
| `fpline alignment xwalk get <scheme:value>` (read; built by §48) | Candidate entities with P(match), state and evidence | 248, 210 |
| `fpline alignment xwalk explain <link>` (read) | Field-by-field weights wⱼ and the match method | — |
| `fpline survey recon run <system>` (compute) / `recon show <system>` (read) | Events and control points for Alignment; route hypotheses with their displacements; county residuals beside σ_c and unallocated miles U_c; station and capacity conflicts | 249, 343 |

- **Gym hooks.** The Shadow's observation model gives agents identifiers at the audit set's measured conflict rates,
  so agents are scored on `conflicted` links too; sealed truth holds the true mapping. [DESIGN; §32.7]
- **INV-DATA-12.** Interconnect edges keep the nine edge attributes separately; flow is never inferred from geometry.
- **INV-DATA-13.** Reconstruction writes events and control points into Alignment; it never writes a compiled graph.

| Test | What it checks | Pass [TARGET] | Milestone |
|---|---|---|---|
| GATE-NET-XWALK-01 | Owned by §11.15; executed by Survey | As §11.15 | M0 |
| GATE-NET-RECON-01 | Owned by §11.15, which states the systems, the pass rule and the P-20 fixtures (restationing alone, a recorded displacement, rival geometries sharing county totals, partial coverage, static-head spread near high points). Survey supplies the reconstruction, its error model and its residuals (§48.6) | As §11.15 | M3 |
| GATE-DATA-05 | Location graph for Alliance US, Viking, GTN and NBPL from the archive: every interconnect is mutual (issuer-exact at point grain, §48.4) or flagged; separate M3 Survey source-graph stage receipt under BD-208/BD-211 decomposition | 100% classified; ≥ 90% of SYS-GAS-1/-2 interconnects issuer-exact; consumers handle refused or unavailable archive data without an unconditional archive edge | M3, class `cond:OPEN-EBB-HARVEST` (optional WP-06 replay input; default `NOT-RUN` with no archive) |
| GATE-DATA-06 | Every 2025 p.508 station of SYS-GAS-1/-2 matched to a point source or flagged; HP conflicts listed with effective dates; separate M3 Survey station-match stage receipt under BD-208/BD-211 decomposition | 100% classified | M3 |
| KA-DATA-05 | CER Kingsgate capacity versus GTN EBB design capacity for 30 days from an approved backfill, spanning the XPress step; separate M3 Survey stage receipt for optional WP-06 GTN replay input | Within 1% or explained; consumers handle refused or unavailable archive data without an unconditional archive edge | M3, class `cond:OPEN-EBB-HARVEST` |
| KA-DATA-06 | EIA 2020 versus TX RRC centrelines for 10 Texas OPIDs: distribution of offsets, as the σ_pos prior; separate M3 Survey stage receipt feeding BD-208 | Offsets reported with a fitted σ_pos | M3 |
- **OPEN-DATA-4 (superseded by B7's `OPEN-DATA-KEY`).** Keyless sources only: CIDs from eCollection and PUDL
  (filers), 549B content from posted indexes, no key (OPEN-DLV-6 resolved). Non-filer CIDs (dataset 26) and 549D
  stay `refused` until the owner decides (F-B5-08; B5 §8.6).

## 49. Synthesizing what is not public (copulas, marginals, latent defect populations)

### 49.1 Purpose and readers

- **Agent:** which attributes are synthesized, from what, and how uncertain? Never shown as observed (REF-251).
- **Hydrotest (§31.4):** the marginals, dependence models and population cards Shadow members are drawn from.
- **Integrity engineer:** what the defect generator is calibrated to, and what it cannot know (growth, POD and tool
  bias are not public; B6 H-B6-4).

### 49.2 Records

| Record | Fields | Notes |
|---|---|---|
| `AttributeMarginal` | attribute (OD, decade, material, coating, class, HCA, MOP, WT, grade, seam), scope (OPID × state × year, or system), bins, miles per bin, source `ff_`/raw refs, `not_observable{not_collected}` cells | One-way tables as published |
| `DependenceModel` | variable types (continuous, ordinal, nominal) and the observation model of each (§49.4), family (Gaussian, t, vine), fitted latent correlation matrix with its validity receipt (eigenvalue check; any projection with its distance and registered tail changes), categorical conditional tables, derived quantities with their formulas, fit source (AER, CER incidents, BSEE), source-population selection, transfer distance and parameter uncertainty as three separate axes (§49.4), evidence class | `Assumed` when no joint data exist |
| `SynthesisCard` | target system, marginals, dependence model, constraints (§49.5), seed policy, validation results (§49.10), transitive rights and terms manifest (§47.5) | Read by `fpline-gym-shadow`; versioned and hashed |
| `DefectPopulationCard` | intensity model, covariates, mark families, calibration targets and residuals, generator family id | Gym only (D-33) |
| `RightSpellPanel` | one row per capacity right: legal agreement and amendment chain, contract ids across vintages, entitlement (MDQ by path and segment, the right counted once whatever its path rows), holder legal-entity lineage (renaming, merger, assignment, affiliate), observation interval (first and last snapshot, missing quarters, left truncation), source vintages, and per-spell disposition {`continuation`, `extension`, `renewal`, `partial_turnback`, `expansion`, `assignment`, `disappearance`, `unknown`} with its evidence | From quarterly 549B and 284.13(c) snapshots (§49.7); an unresolved identity widens bounds and never invents churn |
| `ShipperPopulationCard` | contract ladder, concentration on a declared market and exposure basis, transition intensities or bounds from a `RightSpellPanel`, load-factor model, negotiated and affiliate shares | From 549B or EBB indexes, through the panel |

### 49.3 Marginals and raking

PHMSA annual reports publish one-way tables per OPID and state: miles by diameter, by decade, by material and
coating, by class and by HCA (Parts B, D, H and others) [FACT; R6 §6.1]. A joint table T over cells k (for example
diameter × decade × class) is fitted by iterative proportional fitting from a reference joint T⁰:

  T⁽ⁿ⁺¹⁾ₖ = T⁽ⁿ⁾ₖ · Mⱼ(bⱼ(k)) / Σ_{k′: bⱼ(k′) = bⱼ(k)} T⁽ⁿ⁾ₖ′, cycling j over the published marginals,

where bⱼ(k) is the bin of cell k in marginal j and Mⱼ its published miles. The limit is the table closest to T⁰ in
Kullback–Leibler divergence that matches every marginal; T⁰ comes from a joint source (§49.4) or is uniform
(`Assumed`). Cells the form did not ask stay `not_observable{not_collected}`, drawn from the prior, never from zero
(INV-DATA-04). [DESIGN] *Reason:* raking uses every published marginal exactly and keeps the reference's dependence
where the data are silent. *Alternative beaten:* independent marginal draws, which discard all dependence (decade ×
coating).

### 49.4 Dependence by copulas

Where a joint source exists, dependence is fitted as a copula and carried to US targets. Each attribute enters
through the observation model of its type [DESIGN; P-22]:
- **Continuous** (OD, WT, MOP, install year): a latent Gaussian coordinate with a rank-based marginal,
  z ~ N(0, R), uⱼ = Φ(zⱼ), xⱼ = Fⱼ⁻¹(uⱼ).
- **Ordinal** (grade, class location): the same latent coordinate cut at fitted thresholds, so the order used is the
  physical one.
- **Nominal** (seam, coating, material, joint type): an explicit categorical conditional P(category | parents) on
  the latent or binned continuous attributes, fitted from the joint source or by raking (§49.3). An inverse-CDF cut on
  a latent Gaussian would impose an order the labels do not have. With latent ρ = 0.6 and category shares 0.3, 0.4
  and 0.3, swapping the first two labels moves E[x | A] from −0.695 to +0.077 while every marginal stays the same
  [FACT for the arithmetic; `planning/review/R5-sims/P6/p22_copula_validity.py`]. Permuting nominal labels must leave
  the delivered distribution unchanged.
- **Derived** (%SMYS stress, design pressure, hoop stress): computed from the sampled OD, WT, grade and pressure, never
  sampled as a free dimension. AER's reported stress level validates that derivation instead of entering R.

**A valid R.** The plug-in Rᵢⱼ = sin(π τᵢⱼ / 2) from Kendall's τᵢⱼ need not be positive semidefinite, even with
complete data, where the τ matrix itself is. In the authors' words, "the transformed Kendall's tau correlation matrix
has no positive semidefiniteness guarantee" [FACT; Zhao, Roeder and Liu, J. Comput. Graph. Stat. 23(4), 895–922,
pmc.ncbi.nlm.nih.gov/articles/PMC4219653, read 2026-11-28]; a seeded complete-data case with 10 variables and 12 rows
has a PSD τ matrix and a plug-in with eigenvalue −0.075 [FACT for the arithmetic; same script]. Pairwise
missingness makes it likelier, because each τᵢⱼ then comes from a different complete-case subset: τ = 0.6, 0.6 and
−0.2 give a plug-in with eigenvalue −0.309 [FACT for the arithmetic; same script]. R is therefore fitted under the
mixed-variable likelihood, or the plug-in is projected to the nearest correlation matrix (Higham's alternating
projections). Each projection writes a receipt into the `DependenceModel`: the minimum
eigenvalue before and after, the Frobenius and largest-entry distances, the subset size behind each τᵢⱼ, and the
change in each registered tail quantity. In the example the projection moves entries by up to 0.168 and cuts one
pair's joint lower-5% tail probability from 0.0253 to 0.0171 [FACT for the arithmetic; same script], so the receipt is
read before the card is used. A delivered R passes its eigenvalue check (KA-DATA-13).

Joint sources, ranked by closeness to US transmission [DESIGN]:
1. AER Pipelines_SHP: OD, WT, grade, material, MOP, stress level, joint, coating, H₂S, install year and class across
   about 400k km (R6 §16.2; L3, OPEN-DATA-6). Mostly gathering and Alberta conditions.
2. CER incidents: NPS, grade, WT, MOP, install year and coating at failure (§46.11; L1). Biased towards failures.
3. BSEE pipeline masters: size, product, MAOP and hydrotest date offshore (§46.7; L0).

Transfer is not free. Three uncertainties stay separate axes of the `DependenceModel` [DESIGN; §31.3]:
source-population selection (which source and which subset, such as CER's failure-selected rows); transfer, where
each Shadow member uses one of R_AER, R_CER, R_BSEE or the identity, so the choice of joint is an ensemble axis, not a
hidden assumption; and parameter uncertainty within a source, carried by resampling the fit. A t-copula or vine
replaces the Gaussian where tail dependence matters (low WT with high stress) [HYP; KA-DATA-08 compares AER upper-tail
WT/OD vs %SMYS dependence]. At M3, KA-DATA-08 and KA-DATA-13's AER fit run as bounded early M3 synthetic/conditional
stages separate from M4 capital and integrity application work (BD-218, BD-219); real AER inputs remain strictly
subject to `OPEN-DATA-6` and §47.5's L3 rights gate (no unauthorized input; `NOT-RUN`/`refused` without a compatible
grant, leaving synthetic copula validation independent) [DESIGN].

### 49.5 Code and physics constraints

Two different tests act on a draw, and the generator reports them separately [DESIGN; P-02; §13.2 item 5 owns the
split of physical state, operating envelope and protection, and §11.13 the generator's matching rule]:
- **Mechanical feasibility (physics).** A state the material and geometry cannot hold, such as a hoop stress above
  the sampled material card's burst or flow-stress limit, leaves the support. A change to a legal attribute such as
  class location changes no density, wall thickness or burst capacity.
- **Legal compliance (the regime of each construction and operating epoch).** The design rules, verified in the eCFR
  (current to 2026-11-25):
  - gas design pressure P = (2St/D) × F × E × T (49 CFR 192.105), with design factor F = 0.72, 0.60, 0.50, 0.40 for
    Class 1–4 (192.111), joint factor E (192.113) and temperature derating T (192.115);
  - MAOP: 192.619(a) bars operating above an MAOP "determined under paragraph (c), (d), or (e) of this section, or
    the lowest of" its listed limits, the first being the design pressure of the weakest element. Paragraph (c) lifts
    the restrictions in listed instances, including a segment in satisfactory condition at its highest actual
    operating pressure in the five years before the applicable date; (d) admits the alternative MAOP of 192.620; (e)
    requires an onshore steel transmission line meeting 192.624(a)'s criteria to establish and document its MAOP
    under 192.624 [FACT V-P; eCFR versioner XML for 2026-11-25, re-read 2026-11-28];
  - liquids internal design pressure P = (2St/D) × E × F with F = 0.72 onshore (195.106).

[FACT V-P; eCFR 49 CFR 192.105, 192.111, 192.619, 195.106, accessed 2026-11-27] A noncompliant draw is not thereby an
impossible pipe. The synthetic population keeps a declared share of record errors, unresolved legality, legacy
exceptions under 192.619(c)–(e) and noncompliant but physically possible states, each labelled with its regime and
epoch. A benchmark restricted to compliant assets is a declared cohort selection, not a law of the generator.
*Example:* a 30-inch, 0.250-inch X52 line in Class 4 has design pressure 2 · 52,000 · 0.250 / 30 × 0.40 ≈ 347 psig,
and at 1,440 psig its thin-wall hoop stress is 86,400 psi, 1.66 × SMYS [FACT for the arithmetic;
`planning/review/R5-sims/P6/c15_rights_and_p02_hoop.py`]. That draw is grossly noncompliant and an extremely
concerning state; whether it can exist at all is the material card's question, not the design formula's. Rejection
rates are reported per card and per test, since a high mechanical rejection rate means the dependence model is wrong.

**Feasible support first [DESIGN].** Rejection after raking moves the marginals just as clipping does: with two
equally weighted cells and one excluded, the other becomes 100% of accepted draws. Mechanical feasibility therefore
restricts the support before raking, and the regime-specific compliance rules do so too when the card's declared
cohort is compliant-only; otherwise noncompliance is a labelled attribute, not an exclusion. Structural zeros are
kept apart from unobserved cells; the accepted support is re-estimated or reweighted when needed, with rejection
and weight diagnostics kept. If the declared marginals and constraints cannot hold together, the card reports the
conflicting scopes or bins and their residuals and is marked unqualified; the cohort is never changed until it
fits. Validation reads the delivered distribution after rejection and every simulation perturbation
(GATE-DATA-07). *Alternative beaten:* clipping or rejecting after the draw, which distorts the marginals that raking
matched.

### 49.6 Latent defect populations

Defects are a marked Poisson process along the linear-referencing measure s (D-17): the count in ds is Poisson(λ(s) ds),

  λ(s) = λ₀ · exp(βᵀ x(s)),

where x(s) holds synthesized covariates (age, coating, CP class, SSURGO `corsteel`, class location). Marks are
depth fraction d/t ~ Beta(a, b), length ~ lognormal, and threat type (external and internal corrosion, crack, dent,
seam) from a categorical draw. Growth laws, tool POD and sizing error are not public; they are `Assumed` and varied
across generator families (B6 H-B6-4). [DESIGN]

Calibration ties the generator to public rates. At national-average covariates the expected per-tool-mile counts are

  E[excavations per tool-mile] = λ₀ · ∫ P(dig | mark) dG(mark) and similarly for repairs and immediate conditions,

and λ₀, a, b and the dig rule of a scripted national-practice operator are solved jointly (D-33 GEN-01 with
OPEN-SAFE-1's joint calibration), so the generator and the policy together reproduce the 2025 Part F marginals of 0.247
excavations, 0.138 repairs and 0.0031 immediate conditions per tool-mile within ±30%, and the accident pressure /
MOP p50 of 0.83 within ±0.05 (GATE-HOOP-GEN-01; D-33) [FACT for the targets; B6 Q2, Q9]. On a frozen claim roster of ≥ 5
floor-preserving elective dig policies, every family pair's smallest compatible Kendall τ must be ≥ 0.6 across ≥ 3
generator families (GATE-HOOP-GEN-02; D-33 as amended by R1 AM-12) [TARGET; R1 AM-12]. The
all-cause onshore rupture rate of 3.9×10⁻⁵ per mile-year (B6 Q12) is a cross-check on generated failures, not a fit target.
Failure and growth models run only in the gym and are scored against per-defect sealed truth (D-33).

**Policy-dependent summaries (P-18) [DESIGN].** None of these targets is policy-invariant. Inspection, repair,
replacement and pressure management move the accident pressure/MOP ratio and the rupture rate as well as the dig
rates. Conditioning on an accident selects the surviving defect and material population, and MOP itself has a legal
and policy history. §21.12 owns the joint asset–policy–exposure–reporting calibration. It publishes the set of
latent-model × policy-history combinations compatible with the targets, carries national-practice policy as a
constrained uncertain axis, and requires a certified gain throughout the preregistered compatible set under
D-33 item 3 (AM-49), including at least two materially separated spanning fixtures. Survey's side is the targets: each is
frozen with the policy and reporting context of its period (PHMSA form vintage, the inspection and MAOP rules then in
force), so each compatible combination is checked against the conditions that produced its target. GEN-01's pass
criterion is unchanged (D-33).

### 49.7 Shipper populations from the Index of Customers

Each 549B (or EBB index) row gives shipper, rate schedule, contract, dates, MDQ and points (§46.3). A row is not a
right: one right can appear on several path rows, and one contract can hold several D rows. Survey therefore builds a
`RightSpellPanel` (§49.2) first and derives everything else from it [DESIGN; C-15]:
- **Identity.** Rows join to rights by legal agreement, amendment and contract-id lineage. Holders join through
  legal-entity lineage (renaming, merger, assignment, affiliate) using the §48 crosswalk; posted 284.13(c) indexes
  name shippers, and rows without a name stay `unknown` holders (OPEN-CAP-3). A same-id extension, a new-id
  continuation and a novation are different dispositions, and none of them is churn. In a synthetic panel where 70%
  of rights continue, 40% of those keep their contract id and 10% change holder name, the old rule (same shipper and
  path under a new contract within one quarter) finds 37.7% renewals and so reports 62.3% churn against a true
  exit share of 29.9% [FACT for the arithmetic; seed 20261128; `planning/review/R5-sims/P6/c15_rights_and_p02_hoop.py`].
- **Dispositions.** Each spell ends in `continuation`, `extension`, `renewal`, `partial_turnback`, `expansion`,
  `assignment`, `disappearance` or `unknown`, with its evidence. A disappearance counts as an exit only with evidence
  of one.
- **Transitions.** Quarterly snapshots interval-censor every event, and most rights began before the first
  snapshot. The estimator admits delayed entry, interval censoring and competing events, for example a discrete-time
  competing-risks hazard on the snapshot grid or an interval-censored cumulative-incidence fit. Where the data do not
  identify a transition, the card publishes bounds. A Kaplan–Meier curve stays only as a diagnostic, on a subset whose
  entry and exit are exactly observed and whose one event type it counts.
- **Concentration.** HHI = Σᵢ sᵢ² is computed only on a declared market and exposure basis (segment-specific
  capacity, contract revenue or usable entitlement), with each right's entitlement counted once and holders aggregated
  by the declared affiliate rule. Shipper A's one 100-unit right on two path rows and B's 100-unit right on one row give
  raw-row shares 2/3 and 1/3 (HHI 0.556) but right-level shares 1/2 each (HHI 0.500) [FACT for the arithmetic;
  `planning/review/R5-sims/P6/c15_rights_and_p02_hoop.py`]. A global sum of path MDQ is never called system capacity
  or a market share.

An unresolved identity widens the bounds or withholds the claim; it never generates churn. The expiry ladder and the
negotiated-rate and affiliate shares come from the same panel. P3b's shipper model (§15.3.4) and `PositionEvent`
calendar (§16.4) consume it, and so do BD-216's recontracting and attrition. KA-DATA-12 holds the fixtures.

Daily volumes are qᵢ,d = MDQᵢ · LFᵢ,d. Load factors LF are drawn so that Σᵢ qᵢ,d matches EBB scheduled quantities
at each point where the archive has them, and Form 2 p.299 monthly quantities by rate schedule elsewhere. Shipper
names are replaced in Shadow members and MDQs perturbed by the named-system rule (§49.9). [DESIGN; R6 §18] A posted
index gives the current quarter, so history accrues from the M1 quarterly snapshots (`ebb.ioc`). A current index can
hold several D rows per contract; expiry and quantity are observable where filed, but the later disposition,
complete pricing and the right of first refusal need separate evidence [FACT; B7 round 2 pane 2].

### 49.8 Compressor fuel and the null model

Station fuel priors come from p.508 fuel (Dth) against p.520 receipts across the filers with station rows (82 in
2025) [FACT; planning quickie, single run, PUDL nightly ferc2_xbrl, 2026-11-27]. A fuel claim must beat D-14's
battery (D-10, KILL-PHYS-NULL): N0 persistence, N1 linear and N3a cubic annual throughput, N3b daily-sum cubic, and
N2 run hours (a hindcast: realized hours). Each null must fail at least two of three frozen holdout years; the
candidate must pass at least two (≥ 80% of eligible stations within ±15%) and beat the best null on the preregistered
paired loss by the stated margin [TARGET; B7 D-14]. Survey freezes the p.508–509 panel (typed-axis contexts read in
full) and one throughput series for candidate and nulls: CER Emerson I for Viking (SYS-GAS-2), the M3 target. On
B7's pilot all five nulls fail for Viking; GTN's N2 passes 92% of stations and Alliance's N0 and N1 pass 7/7, so
neither can discriminate [FACT; B7 D-14; ASSEMBLY_NOTES].

**What the panel can qualify (E-06; §34.8 and §34.9 own the records).** The frozen panel tests the accuracy of
annual levels, a `PredictionQualification` (§34.8). Accuracy of a level f(x) over an observational history does not
establish the action response f(x, a + Δa) − f(x, a). That needs an `InterventionQualification` (`ivq_`, §34.9),
tested against independent response evidence on a named action domain (unit selection, loading, pressure ratios,
availability, boundary conditions).
Survey's inputs keep three limits [DESIGN]:
- Viking is a named challenge cohort, chosen because the simple nulls fail there. Its result is a challenge result,
  never a population estimate for pipeline stations in general.
- N2 conditions on realized run hours, which dispatch itself moves, so N2 stays a hindcast comparator. The frozen
  series never supplies post-action hours to a pre-action comparator.
- Apply the evidence ladder in §34.9. The default admits synthetic qualification and already-admitted, separately
  labelled engineering diagnostics with zero real-system or ranked credit. Independent hydraulic evidence and
  real-operator work wait on OPEN-GYM-17 and OPEN-HYD-8; operator perturbations and operator-hosted packs retain
  their applicable authority (§34.9, §50.11).

KILL-PHYS-NULL remains the gate for annual fuel-level and compressor-energy claims (D-10 and D-14, with
AM-37). Which claims it gates, and what a dispatch-response claim needs instead, belong to
§34.8 and §34.9. Survey's panel is the same in either case.

### 49.9 Feeding the Shadow ensemble

Survey supplies cards; Hydrotest draws members (§31.4). The rules Survey enforces at the card boundary [DESIGN]:
- A named real system's parameters are perturbed, x_member = x_public · exp(σ_p · z) with sealed z ~ N(0, 1), and
  never equal the filed value (FPLINE-REF-253). The GasLib precedent of deliberate distortion applies (B2 W17).
- Each synthesized attribute group keeps its evidence class into the member card; `Transferred` and `Assumed`
  groups enter §31.3's independently reviewed factor design matrix with an explicitly registered role — active
  (≥ 2 distinct levels crossed or blocked for estimable contrasts), blocked/nested, fixed, or aliased — rather than
  requiring an unbudgeted full factorial over every group. AM-33's binding ensemble minimums (M ≥ 12 distinct cells,
  ≥ 2 active axes with ≥ 2 model-form levels each, plus ≥ 3 GEN-01-qualified hazard families when integrity is scored)
  stay untouched, and unsupported or aliased contrast claims are refused (§31.3, §33.6). Until the `GATE-GYM-STATREV-01`-family
  review of feasible ensemble factor designs closes (OPEN-GYM-STAT-6, §54.3), any contested fractional or aliased contrast
  branch stays class `record` with no claim promotion and no publication rank.
- Public observations of named systems (CER flows, filings) enter the agent's observations, never a member's truth.
- Real-system consequence maps never enter gym seeds (INV-SAFE-07).

### 49.10 Validation, invariants and tests

- **INV-DATA-14.** A synthesized value carries `Transferred` or `Assumed` and its `SynthesisCard` id; it is never
  rendered as observed (FPLINE-REF-251).
- **INV-DATA-15.** Shadow ensemble use requires a card's posterior predictive checks (FPLINE-REF-252).
  Check §47.5 grants before fitting and again for each later operation on the card and derived world
  (FPLINE-REF-344).

| Test | What it checks | Pass [TARGET] | Milestone |
|---|---|---|---|
| GATE-DATA-07 | Feasible-support raking for 5 OPIDs: the final delivered distribution, after rejection and perturbation, is compared with every published marginal and with one marginal held out per OPID; fixtures include incompatible scopes, a cell removed by mechanical infeasibility, and a cell removed only by a compliant-only cohort (§49.5) | Fitted marginals within 0.1 mi on the final support; held-out marginal within ±10% per bin or the card is flagged; infeasible targets and weighted sample support reported | M1 (synthetic company v0) |
| KA-DATA-07 | Constraint tests (P-02, §49.5): 10⁵ draws per card. Mechanical feasibility: no accepted segment exceeds its material card's limit. Compliance: each draw is labelled against 192.105, 192.111, 192.619 (with its (c)–(e) alternatives) or 195.106 for its regime and epoch. Fixtures: a class-location change alone; a legacy (c) segment; a compliant-only cohort | Zero mechanical violations; on a compliant-only cohort, zero compliance violations; elsewhere the noncompliant share matches its declared population; a class-location change alters no density, wall thickness or burst capacity; the two rejection rates reported separately | M1 |
| KA-DATA-08 | Tail dependence of WT/OD versus %SMYS, with %SMYS derived from sampled OD, WT, grade and pressure (§49.4): AER empirical versus Gaussian and t fits, subject to §47.5's L3 rights gate (`OPEN-DATA-6`; no unauthorized AER input) | Report; switch family if the Gaussian under-predicts the upper tail by > 2×; record `NOT-RUN`/`refused` when no compatible AER grant is active | M3 (bounded early synthetic/conditional stage, separate from M4 BD-218/BD-219 application work) |
| KA-DATA-12 | Right-spell panel (C-15, §49.7) on synthetic 549B snapshots: a same-id extension; a new-id continuation; a merger and a name change; a split right; one right on two path rows; a missing quarter; an ambiguous disappearance; an interval-censored panel with known transition rates and left truncation | Each case gets its true disposition, or `unknown` with widened bounds, never churn; right-level HHI counts each entitlement once (the 2/3 : 1/3 rows give 0.500, not 0.556); fitted transition rates cover the known rates within their stated intervals; the naive new-id rule is run beside them as a negative control and its bias reported | M1 (synthetic); M4 (BD-216 consumer) |
| KA-DATA-13 | Copula validity (P-22, §49.4): an indefinite plug-in R from pairwise subsets; a complete-data case with an indefinite sin-transform; nominal labels permuted; %SMYS derived; a low-WT and high-stress tail target | Every delivered R has minimum eigenvalue ≥ 0 and a receipt when projected; permuting nominal labels leaves the delivered distribution unchanged within Monte Carlo error; simulated joint and tail probabilities match the fitted target within its uncertainty; GATE-DATA-07's marginal checks still pass after constraints; M3 AER fit remains gated by `OPEN-DATA-6` and §47.5 (no unauthorized input) | M1 (synthetic); M3 (bounded conditional AER stage, separate from M4 BD-218/BD-219 application work) |
| GATE-HOOP-GEN-01 / -02 | Owned by §21.14 (GEN-01) and §22.15 (GEN-02); Survey supplies the calibration targets | As the owning rows (D-33; GEN-02 as amended by R1 AM-12) | M4 |
| KILL-PHYS-NULL | Owned by §13; Survey supplies the frozen panel and series for Viking's five-null battery | As D-14 | M3 |

- **OPEN-DATA-6 (owner).** Licence rulings for L2–L3 inputs to published priors and artifacts: AER Pipelines_SHP,
  BCER layers, OSM (ODbL share-alike), HIFLD-mirror layers of commercial origin, GEM, and LSEG-sourced EIA prices.
  A ruling selects a supported disposition or records a permission the rights holder gave; it cannot supply one
  (§47.5). Before a ruling, use only the internal operations each grant already permits (INV-DATA-10).

## 50. Calibration targets and hindcast sets; first systems

### 50.1 Purpose and readers

- **Owner, reviewer, Hydrotest, Ratebase, agents:** why these first systems and on what evidence; which series must
  be reproduced; which windows test the world model; which questions resolve from public data, and when.

### 50.2 BoundaryCoverage, defined

This is B7's D-14 rule, implemented exactly. For a gas system s, window w and the mapped free public border point k:

  BC(s, w) = Σ_{d∈w} E_{k,d} / R_{s,w},

where E is the daily energy at k converted to Dth on the IT basis (exactly 1.05505585262 GJ/Dth, KA-SUB-03 in §38.11), and R the matched total
p.520 receipts (`QuantityOfNaturalGasReceivedByUtility`). Entity, system, energy basis, calendar and source vintage
must match; transport-only receipts are a separate diagnostic. The windows are the latest three complete annual
filings and all twelve quarters inside them: Q1–Q3 from Form 3-Q (direct periods, or differences between compatible
YTD filings), Q4 from the Form 2 fourth-quarter context or the reconciled annual less Q3 YTD. A missing or duplicate
daily input rejects the window: zero missing days. [DESIGN; B7 D-14]

**Qualification.** `qualified` requires BC ≥ 0.80 in each of the 3 annual filings AND in 12 of 12 quarters, AND a
minimum-quarter margin above 0.80 larger than the independently bounded adverse effect of heat-basis uncertainty. If
the true heat content may be below the posted factor h₀ by a fraction ε ≤ ε̄, BC scales by (1 − ε), so the test is
min_q BC_q · (1 − ε̄) > 0.80. Any fixed heat conversion is reported. The state is `failed` if any point value is
below 0.80 or any window is rejected; `provisional` if all pass but ε̄ cannot be bounded or some BC_w · (1 − ε̄)
fails; `qualified` otherwise. Promotion to a SYS- slot below `qualified` is refused (FPLINE-REF-254), except a slot
D-14 itself names provisional. [DESIGN; B7 D-14]

**Liquids** have no daily public boundary. Keystone qualifies by monthly volume parity (KA-RB-03: 12 months and 24
product-month rows a year, annual totals within ±1% of Page 700 line 11, 2020–2025), not by BC. [DESIGN; B7 D-11]

The `BoundaryCoverage` record (`bcv_`) holds system, CID, window table (3 annual, 12 quarterly, with source filing
ids), commodity, cadence, point, heat basis (`fixed{h₀}` or `daily`), ε̄ and its source, missing and duplicate day
counts, state, `coverage_scheduled` (EBB schedules at other receipt points; never counted in BC, INV-DATA-11), meter
independence (`same_meter`, `independent`, `unknown`; P04 C2) and source hashes.

### 50.3 Recomputed coverage

Annual shares re-run with MOR P04's script on the PUDL nightly ferc2_xbrl build and the CER CSVs; Viking with the
same method on the TC Mainline file [FACT; planning quickie, single run, 2026-11-27]. The annual shares agree with
MOR C085 (verified) to within 0.1 pp. Quarterly counts and minima are B7's [FACT; B7 D-14].

| System (CID) | Point | 2021 | 2022 | 2023 | 2024 | 2025 | Quarters ≥ 0.80 (B7) | State |
|---|---|---|---|---|---|---|---|---|
| Alliance US (C000118) | Border | 87.3% | 89.8% | 89.0% | 88.8% | 88.9% | 12/12; min 87.57% (2024 Q3) | `qualified` for boundary reconciliation; heat varies by day |
| Viking (C000581) | Emerson I | 86.9% | 85.3% | 86.4% | 87.9% | 84.8% | 12/12; min 80.66% (2025 Q1); Q4s 85.3–88.6% | `provisional` (OPEN-VIKING-HEAT) |
| GTN (C000516) | Kingsgate | 81.5% | 82.5% | 80.3% | 78.4% | 79.3% | 5/12 | `failed` |
| NBPL (C000626) | Monchy | 20.4% | 22.2% | 13.9% | 13.0% | 13.8% | 0/12 | `failed` |
| Northwest (C000640) | Huntingdon | 42.7% | 43.9% | 45.7% | 48.3% | 47.5% | — | `failed` |
| Keystone (C001060) | Haskett | — | — | — | — | 1.00 (213.6 vs 213.2 Mbbl; B5 Q4) | Monthly parity (KA-RB-03) | Liquids rule |

Northwest's displayed shares are the frozen annual diagnostic. The quarterly panel is absent from this table.
Use §52.3's registered applicable panel for gate replay and explicitly report any required missing quarterly
records. A missing record cannot qualify a window.

**Viking's heat-content caveat.** CER posts Emerson I on a constant 37.500 GJ/10³m³ (§46.11). The minimum quarter
clears 0.80 by 0.66 pp, so a true heat content 0.82% below the posted factor (1 − 0.80/0.8066), about
37.19 GJ/10³m³, would fail it. Energy parity stays provisional until an independently bounded, matched heat basis
exists (`OPEN-VIKING-HEAT`): Viking's daily gas-quality posting (legacy site V-S; Trellis unread) or TC Mainline
heating values at Emerson [FACT for the arithmetic; DESIGN for the sources]. Volumetric daily forecasting is
unaffected (B7 D-14). GTN's 2024 annual break-even, computed from its displayed 78.38% share, is 37.80 × 80/78.38 ≈ 38.58 GJ/10³m³, about 2.07% above CER's 37.80. This annual calculation is a lower bound on the minimum-quarter heat factor.

**OPEN-DATA-2 (resolved).** B7's D-14 applies the literal rule and demotes GTN (78.38%, 79.26%; 5/12 quarters).
**OPEN-DATA-3 (resolved).** Liquids use KA-RB-03's monthly parity; Marketlink's BC is `not_observable` (§50.4).
**Conditional EBB boundaries on M4 paths [DESIGN].** Alliance's non-archive boundary and rate scope qualifies
independently of WP-06; archived Alliance chromatograph composition is a separate conditional stage under
`OPEN-EBB-HARVEST` (default `NOT-RUN`, withholding composition-dependent claims when no other qualified source exists),
and the posted 284.13(c) customer-index route (`ebb.ioc`) stays independently admitted with a declared no-data branch
and no WP-06 edge (§13.20, §47.8).

### 50.4 The first systems (D-14) and their public evidence

| Slot | System | Boundary evidence | Other public evidence | Harvesters | Milestone |
|---|---|---|---|---|---|
| SYS-GAS-1 | Alliance US (C000118) | CER Border daily; 87.3–89.8%; 12/12 quarters (§50.3) | Boundary reconciliation and gas §5 screen candidate (KA-RB-GAS), qualified independently of WP-06. Rich gas, 39.8–42.7 MJ/m³ (MOR C085); archived chromatograph postings for GERG-2008 stay a separate conditional stage under `OPEN-EBB-HARVEST` (default `NOT-RUN`, withholding composition-dependent claims without another qualified source; §13.20). Posted 284.13(c) index (`ebb.ioc`) stays distinct from archive approval with a declared no-data branch (no WP-06 edge). Excluded from public daily-forecast and station-fuel claims by baseload saturation | `cer.opendata`, `ferc.*`, `ebb.ioc`, optional `ebb.archive` (`cond:OPEN-EBB-HARVEST`) | M0 coverage; M1 screen; M4 non-archive scope independent of archive; rich-gas composition claims after D-18 and admitted composition |
| SYS-GAS-2 | Viking (C000581), provisional | CER TC Mainline Emerson I daily since 2006; 84.8–87.9%; 12/12 quarters, provisional on heat (§50.3) | Fuel and forecast pilot on the CER series and FERC filings: full-series persistence MAPE is 8.81% (1-day) and 60.40% (30-day); replay quarterly releases and recompute headroom, power, raw counts and n_eff as-of under §36.5 (AM-45). All five fuel nulls fail over three holdouts on this named challenge cohort (§49.8; AM-37); a physical candidate and an energy proof remain unqualified. Owned by DT Midstream (V-S); EBB on Trellis since 2025-12-01, so EBB-dependent Viking checks use only data harvested from approval on. Fallback: `OPEN-SYS-GAS-2-FALLBACK`, roster procedure §50.10 | `cer.opendata`, `ferc.*`, `ebb.archive`, `ebb.ioc` | M0 coverage; M2 forecasts; M3 fuel |
| SYS-HYD-1 | Manufactured network | None needed | The pinned 26-node Y case with three clamped stations and D-19's scale case; GasLib cases only under owner-approved terms (B7 D-14, D-19; OPEN-HYD-6 gates only the GasLib cases, and M3 does not wait on it; the CC BY 3.0 licence is recorded as evidence); unapproved by M3, SYS-HYD-1 runs on the manufactured network alone | none | M3 (GATE-PHYS-THRU) |
| SYS-LIQ-1 | Keystone (C001060) | CER Haskett monthly from 2010-07, heavy and light; the six annual comparisons 2020–2025 pass ±1% (KA-RB-03) | Page 700; CER tolls and financials; eTariff tariffs; committed or negotiated movements as negative controls | `cer.opendata`, `ferc.pudl`, `ferc.etariff` | M0 (KA-RB-03) |
| SYS-LIQ-2 | Indexed oil movements: SFPP, Epping | Not a boundary slot | KA-RB-02: SFPP's ten ceiling pairs (tariff 198.32.0) and Epping's tariff 2.16.0 in IS25-634. Marketlink (C003649) stays a Page 700 candidate pending a matched boundary series | `ferc.etariff`, `ferc.elibrary`, `bls.ppi`, `ferc.pudl` | M0 (KA-RB-02) |
| Demoted | GTN (C000516) | Kingsgate 78.4–82.5%; 5/12 quarters | Deepest free EBB history (from 2015-06-01, §46.4); XPress hindcast (§50.7); 14 stations, 528,086 HP (2025 p.508) | `ebb.archive` (backfill, after `OPEN-EBB-HARVEST` approval) | Hindcasts (M3) |
| Demoted | NBPL (C000626) | Monchy 13.0–22.2%; 0/12 quarters | Historical recontracting and 549B position-event case (D-38); capacity conflict ΔE-B5-1 | `ebb.ioc`, `ebb.archive` (P04 C1 test) | M1 (current `CapacityRight` snapshot, if its host's terms clear; quarterly history accrues from M1, §49.7) |

- **OPEN-DATA-9.** P04 C1's reversal test, run only under an approved `OPEN-EBB-HARVEST`: if NBPL's Historical OAC
  keeps history as GTN's does, its mid-line receipts become observable (scheduled class); the demotion stands (0/12).

### 50.5 Calibration targets

A `CalibrationTarget` holds: series, source key and vintage policy, tolerance, fit window, held-out window (never
read during fitting; FPLINE-REF-256), consumer gate and the comparison's evidence class (Parity of the world, never
of agents; §29). [DESIGN]

| Target | Series | Tolerance [TARGET] | Consumer | Milestone |
|---|---|---|---|---|
| Keystone border barrels | CER Haskett monthly vs Form 6 interstate receipts | ≤ 1% (KA-RB-03) | Ratebase | M0 |
| Gas account census | p.520 lines 16, 30, 32, 34 for ~105 filers per year (104–107 in 2021–2025) | 508/508 filed arithmetic; 491/508 complete-case; 512/537 zero-fill (KA-RB-04); a convention census only | Ratebase | M0 |
| Boundary reconciliation | CER Border vs Alliance p.520 and 3-Q receipts, 3 years and 12 quarters | The D-14 rule (§50.2) | Ratebase | M0 |
| Cross-schedule fuel | Σ p.508 station fuel vs p.520 fuel, all matched filers | Exceptions listed with cause; +100% subtotal rows cleaned, not reported | Ratebase | M1 |
| Viking station fuel | p.508–509 fuel per station vs modelled, three frozen holdouts | ≥ 80% of eligible stations within ±15% in ≥ 2 years, beating all five nulls (§49.8). A `PredictionQualification` of annual levels on a named challenge cohort, not a dispatch response (§34.8, §34.9) | Linepack | M3 |
| Viking daily receipts | CER Emerson I daily | Declared per GATE-GYM-PARITY-01 | Hydrotest | M3 |
| Regional storage | EIA weekly working gas by region; monthly state series | Declared per GATE-GYM-PARITY-01, with a measurement and estimation uncertainty budget (scope 2 of §46.6) | Hub, Cushion | M3 |
| Storage field characteristics | EIA-191 Part 3 and base gas, public rows | Reproduced to reported precision (scope 1 of §46.6) | Cushion (GATE-STOR-01, §20.5) | M4 |
| Integrity marginals | PHMSA Part F 2025 rates; accident/MOP p50 0.83 | ±30%; ±0.05 (GATE-HOOP-GEN-01), met by each retained asset–policy combination; policy-dependent summaries, not invariants (§49.6) | Girth and Hoop | M4 (targets frozen earlier; collection may precede use, D-12) |

A value its publisher withholds, such as EIA-191 field working gas (§46.6), is never synthesized and then used as a
calibration target or an independent validation series (FPLINE-REF-251). Field-level storage dynamics are validated
only on admitted data (§50.11). [DESIGN; P-19]
| Integrity evidence profile | PHMSA Parts F/Q/R/S/T, incidents, enforcement for 5 OPIDs | ≥ 95% of cells not refused; no `not_observable{not_collected}` cell rendered as zero (GATE-GIRTH-PUB-01) | Girth | M2 |

### 50.6 Hindcast sets

A `HindcastSet` is a frozen bundle: window, hashed and publication-timed series, and a freeze instant after which no
vintage enters (INV-DATA-09). It validates world and physics, never LLM-agent skill, since models may have seen the
outcome (B2; FPLINE-REF-255); `SCN-COLD-01`/`-02` take magnitudes but never replay it (§31.5). [DESIGN; B2; D-26]
On these northern systems both windows test capacity saturation and cold demand, not supply loss; EIA-930 gas
generation and EAGLE-I outages add the gas–power series; 10³m³ × 35.3147 / 10⁶ = MMcf. [FACT; §46.6, §46.7]

| Set | Window | Public series and values | Tag |
|---|---|---|---|
| `HC-URI-2021` | 2021-02-08 to 02-22 | CER daily: Kingsgate 2.38–2.61 Bcf/d (capacity 2.80); Monchy 0.84–1.20 (maximum 02-16); Alliance Border 1.37–1.71, above its 1.68 capacity on 02-16; Emerson I (Viking) 0.39–0.48 (maximum 02-11; capacity 0.71) | FACT; planning quickie, single run |
| | | GTN EBB per-cycle OAC and schedules (Kingsgate scheduled 2,560,555–2,598,989 MMBtu across the five cycles of 02-16); the rest of the window only from an approved backfill (`OPEN-EBB-HARVEST`), so under the default the set holds the one recorded day | FACT V-P (one day) |
| | | EIA Lower-48 working gas −338 Bcf in the week ending 02-19 (2,281 → 1,943) | FACT V-P (current vintage) |
| | | Henry Hub daily $11.32 (02-16), $23.86 (02-17), $8.56 (02-18) | FACT V-P; L3 (LSEG source) |
| | | NOAA GHCN Houston IAH (USW00012960) TMIN −10.5 °C on 02-16 | FACT V-P |
| | | Form 2 p.508 report year 2021: 157 of 1,303 station rows at 39 of 74 entities peaked 02-10 to 02-21 | FACT; planning quickie, single run |
| | | FERC–NERC (Nov 2021): US dry gas 65.4 Bcf/d on 02-17 against 90.8 on 02-04; TX, OK and LA fell to about 20 Bcf/d | FACT V-S |
| `HC-ELLIOTT-2022` | 2022-12-19 to 12-29 | CER daily: Kingsgate 2.48–2.71 (maximum 12-24); Monchy 0.56–1.48 (maximum 12-25); Alliance Border 1.58–1.68 (capacity 1.60); Emerson I 0.34–0.51 (maximum 12-23; capacity 0.71) | FACT; planning quickie, single run |
| | | EIA working gas −213 Bcf (week ending 12-23) and −221 Bcf (12-30) | FACT V-P |
| | | Form 2 p.508 report year 2022: 125 of 1,330 station rows at 37 of 79 entities peaked 12-21 to 12-27 | FACT; planning quickie, single run |
| | | FERC–NERC (Oct 2023): Marcellus production −23%, Utica −54% | FACT V-S |
| `HC-XPRESS-2024` | 2024-06-01 to 2025-12-31 | GTN XPress step: certificated HP (§48.5), EBB Kingsgate design capacity 2,850,301 → 3,043,102 MMBtu/d (2025-01-15 → 06-01), CER Kingsgate daily, 2024–2025 p.508 and p.520 | FACT (MOR C087); hindcast only |

### 50.7 Filing forecasts (quarter, Q4-only, remainder, annual; nowcasts) and the XPress hindcast

**Why mid-year annual forecasts are weak [FACT; MOR C020, C092(ii)].** 3-Q filings already publish about nine months
of 2026 (GTN's Jan–Sep 3-Q was filed 2026-11-27): calendar-2026 receipts, fuel and LAUF are ~75% known before M0.

**The rule [DESIGN; B7 D-26 F67, F76; ASSEMBLY_NOTES P3b lead note].** A filing forecast counts for M2 or T8 only if
its information cutoff and verified receipt time precede the target period's start, and the receipt also precedes
the earliest verifiable public disclosure of the same registered observation. Apply §10.4's timing evidence and
§50.8's current disposition. Registration requires `ResolutionSource.form ∈ {quarter, q4_only, remainder, annual, nowcast}`.
**Quarter:** Q1–Q3 from Form 3-Q, as D-14 builds them. **Q4-only:** Q4 as D-14 builds it, committed before 1
October; comparator prior-year Q4. **Remainder** (MOR's YTD-conditioned form): the whole quarters from the first one
starting after commitment to year end, resolved as reconciled annual less the 3-Q YTD before them; the cutoff cites
the latest disclosed 3-Q by id and hash; comparator prior-year persistence for those quarters. **Annual:** committed
before 1 January; the form for targets no 3-Q reports (p.508 HP, run hours). **Nowcast:** a target whose period has
begun, including a mid-year calendar total: same digest, receipt and resolution path, a separate column, never
counted (FPLINE-REF-608 if presented as counted). The first counted set (SYS-GAS-2, Viking provisional): receipts
and fuel per Dth for the 2027 quarters starting after the M0 registration, Q4-2027 as `q4_only`; Viking's Q4-2026
values and 2026 LAUF are M0 nowcasts. Survey supplies the 3-Q cutoff sets (`ferc.ecollection`), first-disclosure
evidence and resolving FilingFacts (D-26).

**The XPress hindcast.** GTN XPress (CP22-2-000) raised certificated HP at Athol, Starbuck and Kent (§48.5); CER
Kingsgate capacity is 3.06 Bcf/d in 2025–2026 against 2.80 in 2021 [FACT; MOR P04 C2, C4]. In service in December
2024, it is a hindcast (MOR C092(v)); the 2025 Form 2 still shows the old HP and the 2023 order left existing-shipper
cost allocation to a future NGA §4 case (MOR C087). `HC-XPRESS-2024` tests fuel per unit realized throughput.
**T-1 separation [DESIGN].** The three proposed GTN XPress items (flagged doubtful) are held out of T-1 prospective
registration counts until each target definition, owner, provenance and D-26 pre-disclosure eligibility is explicitly
specified. Until then, GTN XPress stays routed exclusively to the separately labelled `HC-XPRESS-2024` hindcast
(never counted as prospective skill; FPLINE-REF-255, FPLINE-REF-608), and T-1 producers and scorers (BD-093, BD-095,
BD-193) keep hindcast and doubtful counts strictly separate from T-1 prospective counts.

### 50.8 Reality-lane resolutions and validity-coefficient inputs

A `ResolutionSource` binds the registered question family, source and frozen resolving-vintage rule [DESIGN; D-26].
Use §10.4's UTC target start, source-channel search, exact observation identity and cutoff convention. EBB
`posted_at` is one source-channel input. An earlier matching mirror can govern. For derived Q4, check when both
registered operands were verifiably public or when the exact target itself was disclosed if earlier, under the
frozen identity rule.

Timestamp the canonical resolution manifest under §47.6. It binds the target identity, resolving vintage and
parser, raw refs and locators, channel evidence, registered search rule version, and supported cutoff and proof
disposition. A corrected source value leaves the frozen value and original score history intact (INV-DATA-16).
If verified evidence moves the earliest matching disclosure, append a superseding eligibility disposition and
preserve the previous proof and score history. A receipt that fails the corrected proof refuses when counted
under §10.4 (608). Dependent records cite the current proof. A
superseded proof makes its dependent counted claims stale until their disposition is recomputed under §36.3's
existing registered schedule, fallback and withholding rules.

| Family | Source | Resolutions per year | Public difficulty anchor |
|---|---|---|---|
| CER key-point daily throughput | `cer.opendata` | 365 per point; published quarterly, 7–8 weeks late | These persistence summaries describe the series: Emerson I 8.81% and 60.40% (B7 D-14), Monchy 7.7% and 27.4%, Kingsgate 1.5% and 9.3% (B2 Q5). Replay dated quarterly releases in the shared ObservationOperator. Recompute headroom, power, raw counts and as-of n_eff before classification (§36.5; AM-45) |
| EIA weekly working gas | `eia.bulk` | 52 per region | — |
| FERC filings (p.520 fuel and LAUF, p.508 HP, Page 700) | `ferc.ecollection`, `ferc.pudl` | Quarterly, Q4, remainder or annual per filer | Registered before the statutory date (INV-RB-03), the target-period start and first disclosure; §50.7's forms; nowcasts reported apart |
| EBB schedules and estimates (D-10, D-13) at Alliance, Viking and GTN points | `ebb.archive` | Daily, after an approved archive exists | Pin cycle and vintage. Use `posted_at` and other matching §10.4 source-channel evidence in the resolution manifest. |

Daily resolutions are dependent beyond lag one (overlapping multi-day targets, shared publication batches across
points, shared shocks), so each question family records eligible raw counts, target overlap, shared releases and
known shared shocks, and preregisters independence blocks or a validated dependence model for the paired skill
differences, frozen before outcomes open [DESIGN]. n_eff = n · (1 − ρ₁) / (1 + ρ₁) (ρ₁ the lag-1 autocorrelation
of errors) is a sensitivity diagnostic only; a fixture with zero lag-one dependence and dependence at a longer lag
exercises it. Under GATE-RQ-01 (§36.7), a family lacking evidence for at least 35 independent eligible resolutions per year stays
descriptive (B2 T7; D-26) [TARGET].
After six months of prospective registrations, Hydrotest estimates Spearman ρ between gym and real-lane *forecast*
ranks on matched questions in a prospectively enrolled cohort under §36.5: ≥ 8 claim-roster candidate agents (reference and benchmark-only arms excluded; R1
AM-04), ρ ≥ 0.5 and the lower endpoint of a two-sided 90% confidence interval above
zero (GATE-GYM-VALIDITY-01; §36) [TARGET; B7 D-26]. At 8 agents, 9/14 ≈ 0.643 first clears a one-sided 5% exact
permutation test (tail 1,939/40,320 ≈ 0.04809) and Bonett–Wright reaches zero at ρ ≈ 0.672 [HYP; B7 D-26]; the
preregistered confidence procedure governs, and the public record follows `OPEN-NAMING-PUBLIC`'s default.

### 50.9 Agent surface, tests, milestones and open items

| Verb | Output | Refusals |
|---|---|---|
| `fpline survey coverage show <system>` (read) | `BoundaryCoverage`: 3 annual and 12 quarterly windows, heat basis, ε̄, state, independence | 254 |
| `fpline survey hindcast show <set>` (read) | Frozen series with hashes and vintages | 255 |
| `fpline survey resolution get <question>` (read; returns a value and evidence) | Frozen resolving value and vintage, timestamped manifest reference, first-disclosure evidence and current eligibility disposition (§50.8) | 208 |
| `fpline survey roster register <slot>` (record; designated roster owner in S or L) | Freezes the `FallbackRoster` proof and returns its receipt (§50.10; owner slot designation uses the separate `odr_` rail on `CELL-DEC`) | 254 for out-of-order promotion; G → 305 for an eligible principal; MCP dispatch → 309 |
| `fpline survey roster show <slot>` (read; entitled caller in S or L) | Visible `FallbackRoster` (§50.10) | G → 305 |
| `fpline survey pack register <pack>` (prepare; record → `pack`) | Freezes a `ValidationPack` (`vpk_`) version (§50.11) and returns its receipt; in G, synthetic known-answer packs only (GATE-DATA-10) | 344 |
| `fpline survey pack show <pack>` (read) | Pack contents, current audited suspension state (`active`/`suspended`/`reinstated`), release allowlist, fixtures and the `pack_run` receipts registered against it | — |
| `fpline survey pack verify <receipt>` (compute) | Digest, signature, allowlist, audited suspension-state and coverage-statement checks of a `pack_run` receipt; the stated input-validation and review assumptions (refuses suspended releases under 344, §50.11) | 343, 344 |
| `fpline survey pack-state register <scope> --disposition <suspend\|reinstate> --expect-head <receipt>` (record → `pack_state`; pack admission principal only; no MCP tool) | Appends an audited pack-suspension (`suspend`, including all-pack suspension on allowlist breach) or requalification-gated lift (`reinstate`, citing the committed suspension and passing requalification proof) state record (§50.11; reuses existing §44.3 verb word `register`) | 305, 306, 309, 344, 560, 561 |

| Code | Family | Refused when |
|---|---|---|
| FPLINE-REF-248 | evidence (§7.6) | A `conflicted` link joins facts in a decision-facing output |
| FPLINE-REF-249 | evidence (§7.6) | A reconstructed route that misses the NPMS county constraint is used as `known` |
| FPLINE-REF-250 | evidence (§7.6) | A `not_observable{not_collected\|not_reported\|withheld}` cell renders as zero |
| FPLINE-REF-251 | evidence (§7.6) | A synthesized value is presented as observed |
| FPLINE-REF-252 | evidence (§7.6) | A synthesis card is used before its predictive checks pass |
| FPLINE-REF-253 | evidence (§7.6) | A named system's member parameter equals the filed value |
| FPLINE-REF-254 | evidence (§7.6) | A system is promoted to a SYS- slot below the BoundaryCoverage rule (§50.2) |
| FPLINE-REF-255 | evidence (§7.6) | A hindcast result is cited as agent skill |
| FPLINE-REF-256 | evidence (§7.6) | A held-out calibration window is read during fitting |

- **INV-DATA-16.** The frozen resolving vintage sets the value. Count only under §10.4's D-26 proof, using
  the current append-only proof disposition from §50.8.

| Test | What it checks | Pass [TARGET] | Milestone |
|---|---|---|---|
| GATE-DATA-08 | BoundaryCoverage reproduction from raw bytes for the §50.3 systems over the full applicable annual and quarterly panel registered under §52.3. Preserve the Northwest annual diagnostic and identify any absent required quarterly records. Inject a missing and a duplicate day into each applicable window | Within 0.1 pp of the registered comparison values and 100% rejection of seeded incomplete or duplicate-day windows. Apply §50.2's qualification rule and §52.3's missing-window disposition | M0 |
| GATE-DATA-09 | Hindcast sets frozen: every series hashed, publication-timed, and no vintage after the freeze; separate M3 Survey hindcast-freeze stage receipt under BD-208/BD-211 decomposition (optional WP-06 GTN archive replay stays conditional under `OPEN-EBB-HARVEST`; consumers handle refused or unavailable archive data without an unconditional archive edge) | 100% | M3 |
| KA-DATA-09 | CER versus EBB final-cycle scheduled receipts over 90 days, at Kingsgate (from an approved backfill) and at Emerson I where available: ratio, spread, meter independence; plus an independent heat-basis evidence check, and fixtures with matching ratios under different true heat factors; separate M3 Survey stage receipt for optional WP-06 GTN replay input | The schedule/throughput ratio is a diagnostic reported with an interval; consumers handle refused or unavailable archive data without an unconditional archive edge. ε̄ in §50.2 is populated only from independently supported heating value matched to stream, clock, basis and vintage; without a qualified bound Viking stays provisional (D-14, `OPEN-VIKING-HEAT`) | M3, class `cond:OPEN-EBB-HARVEST` |
| KA-DATA-11 | Fallback roster replay: from the pinned freeze snapshot the builder reproduces the pool, each screen result and the ranked order; seeded attempts to compute a pool system's BC, headroom or fuel battery before the receipt, or to promote out of order, are refused | Byte-identical; 100% refused | M1; freeze before any fallback result is opened (BD-123; OPEN-024) |
| GATE-DATA-10 | Operator-hosted pack qualification (X-05, §50.11) on synthetic known-answer data from a Hydrotest world. Seeded faults: a unit mismatch, a missing interval, duplicated rows, a post-cut observation, a field outside the allowlist, a code-digest mismatch, an incomplete coverage statement, and an audited suspension triggered by an allowlist breach followed by attempted verification while suspended, attempted lift without requalification proof, and lift with proof. One validly signed receipt over deliberately incomplete inputs. A rerun of the same version on the same inputs (with fresh signing envelope and both same-fixture salt and fresh-salt checks) | Known answers within the pack's declared tolerance; 100% of seeded faults detected or refused; the signed incomplete run verifies as signed and still carries its coverage gap; the canonical stable payload is byte-identical on rerun while the authenticated signing instant and operator signature verify independently outside the stable payload, and salted commitment reproducibility holds when scoped to the same authorized fixture and salt (distinct valid commitment under a fresh salt); suspended releases refuse verification (`FPLINE-REF-344`) until lifted by an audited `pack_state` reinstatement record citing the committed suspension and passing requalification proof; the input-validation and review assumptions stated | M4 |

Milestones: coverage, Keystone and the KA-RB oracle fetches at M0; `ebb.ioc` and the fallback roster freeze at M1 (BD-123);
reality-lane families and §50.7's counted filing forecasts at M2; hindcasts, Viking fuel and XPress at M3; synthetic
validation packs (GATE-DATA-10) at M4, and a first partner pack run no earlier than M5 (`cond:OPEN-OPERATOR-SHADOW`,
§50.11). Public
artifacts use stable unnamed IDs (SYS-GAS-2, OPID-A) under `OPEN-NAMING-PUBLIC` (superseding OPEN-DATA-5;
FPLINE-REF-346); the named internal packet is the record of audit.

Open items raised here (§54 collects them): OPEN-DATA-6 (licence rulings), -7 (SEC contact), -8 (NAESB registry), -9
(NBPL probe), -10 (buying archives), -11 (operator-hosted packs, §50.11). Resolved: -1 (B7 D-13; MOR C008/C093), -2, -3 (B7 D-14). Superseded: -4, -5 by
`OPEN-DATA-KEY`, `OPEN-NAMING-PUBLIC`. Bound to B7: `OPEN-EBB-HARVEST`, `OPEN-VIKING-HEAT`, `OPEN-SYS-GAS-2-FALLBACK`.

### 50.10 The SYS-GAS-2 fallback roster procedure (`OPEN-SYS-GAS-2-FALLBACK`; §54 OPEN-024)

B7 D-14 owes a ranked successor roster, tie-break and windows, frozen and logged before any fallback result opens
(F73, F78). This is the procedure, not the roster: until the freeze is logged, no pool system's BC, headroom or
station-fuel result is computed. [DESIGN; B7 D-14]

**Triggers (D-14).** T1: Viking fails the heat margin under `OPEN-VIKING-HEAT`: with ε̄ bounded, min_q BC_q · (1 − ε̄)
≤ 0.80 (at ε̄ = 0.82%, 0.8066 × 0.9918 = 0.79998588, displayed as 0.79999; F73). T2: forward free harvest of Viking's OAC and scheduled
postings under D-13's approved posture is unavailable for 12 consecutive months (`ebb.archive`'s monthly bit);
months before approval do not count, since nothing is attempted under the default [DESIGN; alternative beaten:
counting from today, which fires T2 by default]. Freeze the roster in M1 (BD-123) before any fallback result is opened [TARGET].

**Eligibility [DESIGN].** The pool is every Form 2 gas filer CID in the pinned `ferc.pudl` release less Viking and
Alliance. The screen reads only existence, structure and access facts, never a coverage, persistence or fuel error.
A candidate needs all of: **E1** three complete years exist, with nine Form 3-Q filings and three Form 2 filings supplying the twelve quarterly windows including three derived Q4 intervals (§50.2; D-14); **E2** a free daily
public series at a point mapped to its receipts (§48.4), its card spanning the annual windows, three headroom years
and the training year before the first fuel holdout; **E3** keyless, licence ≤ L1 or ruled, terms read within 90
days (INV-DATA-02, -10); **E4** ≥ 5 p.508 station rows in each of the three latest filings (below five, the 80% year
rule needs every station); **E5** not demoted by D-14 (GTN, NBPL, Great Lakes, Iroquois) and no boundary result
recorded before the freeze (§50.3's Northwest), since an open result could place it; **E6** a stated energy basis.

**Ranking (lexicographic) and tie-break [DESIGN].** (1) Heat basis: `daily` posted heating value at the point or the
matched EBB, then `fixed{h₀}` with an identified independent bounding source, then `fixed{h₀}` alone (T1's risk).
(2) EBB posture: terms read with `automated_access ∈ {permitted, silent}`, then `unknown` (T2). (3) More p.508 station
rows. (4) More years of free daily history before the first window. Tie-break: ascending FERC CID, not a seeded draw.

**Frozen with it** are D-14's windows and rules: the 3 annual and 12 quarterly windows (§50.2); the headroom years,
target vintage, denominator, zero handling and eligible dates; the fuel holdout years, station matching, fuel-positive
eligibility, units, training vintages, weights, loss, positive margin and each candidate's throughput series; and
every pinned input's hash. **Advance:** after a trigger, candidates run in roster order, stopping at the first that
passes all three D-14 contracts: BC `qualified`; 1-day MAPE > 3% or 30-day > 10%; each of N0, N1, N2, N3a and N3b
failing in at least two of three holdout years (which may differ by null; F78), the candidate passing two and beating
the best null by the preregistered paired margin on a valid full panel. With none, SYS-GAS-2 is `unfilled` and M3
proceeds on SYS-HYD-1. Promotion out of order or without a prior receipt is refused (FPLINE-REF-254). [TARGET; D-14]

**Where it is logged (roster proof vs owner designation) [DESIGN].** Two distinct records separate roster proof from
owner designation (BD-123, BD-211):
1. *Roster freeze and proof (BD-123).* The designated roster owner in S or L freezes the roster with the reserved
   `fpline survey roster register SYS-GAS-2` command. It writes a `FallbackRoster` record (slot, triggers, pinned pool
   with hashes, each CID's screen result and failing criterion, ranked list with criterion values, tie-break, frozen
   windows, freeze instant) to the Trench authority log under an authenticated principal. Its blinded digest gets an
   independent receipt from D-26's pinned authority (§47.6), the only public part under the naming default; §54 OPEN-024
   cites the record id and receipt, and every later fallback BC, headroom or fuel record carries it. Freezing the roster
   proves order before results open; it does not designate a successor.
2. *Owner designation carrier (owner-gated, existing rail).* Owner authorization of any `SYS-GAS-2` fallback designation
   (`sys_`) or slot ruling under `OPEN-SYS-GAS-2-FALLBACK` (OPEN-024) travels on the existing authenticated owner
   decision rail (`odr_` written to `CELL-DEC` via `fpline open resolve OPEN-024`, §44.3, §54.5), citing the frozen
   `FallbackRoster` record id, its blinded digest, its independent D-26 receipt and the verified trigger and contract
   evidence, with scoped replay verifying that designation follows the frozen roster order (`KA-DATA-11`, BD-211). Under
   the default (no trigger or no authenticated owner `odr_`), no fallback candidate is designated (`SYS-GAS-2` stays
   provisional, or `unfilled` if triggered without an authorized passing candidate, and M3 proceeds on `SYS-HYD-1`).

### 50.11 Operator-hosted validation packs (X-05)

**Status.** A [DESIGN] program whose value stays [HYP] until GATE-DATA-10 passes. It adds evidence and changes no
M0–M2 gate, milestone or default. Survey owns the pack format, its registration and the result receipt. The
consuming gate decides whether a released result counts toward its claim: §20.5 for field-level storage dynamics
(scope 3 of §46.6), §34.9 for the real-world scope of a compressor-response `InterventionQualification` (§49.8), §14
for meter reconciliation.

**Why.** Public data withhold the quantities several claims need: field storage dynamics, station response,
integrity observations and detector onset. Synthesizing them cannot make them independent validation data (§50.5). A
pack runs inside the operator's environment on the operator's own admissible data, so no unrestricted operational
dataset leaves the operator.

**The pack (`ValidationPack`, `vpk_`, record).** Each version freezes:
- the task, a fixed input schema with units, basis and time convention, and the observation cut (an evidence-cut
  instant and the admissible channels, §47.7);
- input-validation checks: schema, units, ranges, completeness, duplicates, gaps and post-cut observations;
- the code digest of the pack build and its dependency lock, with synthetic known-answer fixtures;
- metric definitions and the release allowlist: named metrics, aggregation level, precision, and the scope
  description that travels with them;
- the lane statement: confidentiality lane, data residency, and the Standards of Conduct function of every reader
  (§6.10, §45.3).

The first task is a read-only compressor-response benchmark or a meter-reconciliation benchmark, chosen under
OPEN-DATA-11.

**The run receipt (`rcpt_`, kind `pack_run`).** It separates three parts so rerun equality does not conflict with
cryptographic timestamps or fresh salts [DESIGN]:
- *Canonical stable payload:* the pack id, version and code digest; the input-schema digest; the observation cut; the
  coverage statement (systems, units, periods, operating regimes reached, rows excluded with reasons, missing
  intervals); every validation outcome; the released metrics; the independent reviewer, if any; and the stated
  input-validation and review assumptions. On rerun of the same pack version on the same inputs, this canonical stable
  payload is byte-identical (GATE-DATA-10).
- *Salted input commitment:* a salted commitment to the inputs, never the inputs themselves. Commitment reproducibility
  is scoped to the same authorized fixture and salt; a fresh salt over the same inputs yields a distinct valid
  commitment verified independently of stable-payload equality.
- *Signed envelope:* the authenticated signing instant, operator signer's identity and operator signature, verified
  independently outside the stable payload (with independent auth, resealing and commitment tests under BD-251 /
  GATE-DATA-10).

The full report stays with the operator and can be inspected there. The signature proves who attested to which
computation on which artifact. It does not prove that the private inputs were complete or truthful, since attestation
changes `authority`, not the evidence class (§7.2, NL-3). Each qualification therefore states its input-validation and
independent-review assumptions, and every released metric carries them.

**Release and audited suspension state.** Only the allowlisted metrics and their scope description leave, in a file the
operator pushes (INV-OT-02). Nothing reaches into the operator's environment and no credential is held (INV-OT-01,
INV-OT-03; D-35). Survey registers the file with `fpline survey raw register`, and `fpline survey pack verify` checks
digests, signature, allowlist, audited suspension state and coverage statement (§50.9). A release carrying any field
outside its allowlist is refused whole (FPLINE-REF-344), and restricted-class material is refused (FPLINE-REF-343;
INV-DATA-05). Pack suspension is held as a separate append-only audited state (`active`, `suspended`, `reinstated`)
written exclusively by the pack admission principal via
`fpline survey pack-state register <scope> --disposition <suspend|reinstate> --expect-head <receipt>`
(record → `pack_state` under §44.4, never mutated by compute-only `pack verify`; changed replay refuses `560` and a
stale head refuses `561`; mode `G` for synthetic qualification, `S` and `L` only on authorized scope). While a pack or
the pack program is `suspended`, `fpline survey pack verify` refuses every release with `FPLINE-REF-344` until the pack
admission principal appends a `reinstate` record citing the committed suspension and passing requalification proof
(`GATE-DATA-10` / independent review receipt). A released
result is admitted only for the claim scope its coverage statement names.

**Qualification [TARGET].** It is separate from every public gate. BD-251 and BD-380 prove the M4 GATE-DATA-10
synthetic scope (§50.9). BD-262 owns a separate partner receipt under the M5 decomposition rule in §52.3. Run
only after OPEN-OPERATOR-SHADOW approval, OPEN-DATA-11's scoped selection, a signed partner agreement and
GATE-OT-01 PASS, with OPEN-SOC-AI resolved where applicable. At decomposition confirm any typed input from BD-225
against the selected task and release scope. The authorized pack scope and independent review travel with the
`pack_run` receipt. The consuming gate decides which claim it can support.

**Expansion [HYP; post-M6 frontier].** A family of comparable tasks across operators, stratified by operating
regime and information access. Pooling admits only results of compatible scope, and results are reported per regime,
so an average over unlike systems never hides a failure in the regime where a claim is offered.

**Milestones and dependencies.**
- M4: pack format, verbs and GATE-DATA-10 on synthetic data. Depends on §47.5 grants, §47.6 timestamps and
  Hydrotest known-answer worlds.
- M5 at the earliest: a first partner run under `GATE-DATA-10/M5/partner`, class `cond:OPEN-OPERATOR-SHADOW`,
  registered for the selected scope at M5 decomposition (§52.3).
- Post-M6: the cross-operator family.

**Kill and retirement criteria [DESIGN].**
- The program is retired if GATE-DATA-10 fails at M4 and again after one revision.
- It stays dormant under the default, with a scoped NOT-RUN record and every dependent claim at its public ceiling.
- All packs are placed in audited `suspended` state via
  `fpline survey pack-state register all --disposition suspend --expect-head <receipt>` pending review if a release is
  found carrying data outside its allowlist; `pack verify` refuses every release (`FPLINE-REF-344`) until an audited
  `reinstate` record cites the committed suspension and passing requalification proof.
- A task is retired when two pack versions disagree on a known-answer fixture without a recorded cause.

- **OPEN-DATA-11 (owner, then partner).** The first pack task (compressor response or meter reconciliation), its
  metric allowlist, its independent reviewer, and the residency and confidentiality terms. Until decided, packs are
  qualified on synthetic data only, and no partner run is offered.
