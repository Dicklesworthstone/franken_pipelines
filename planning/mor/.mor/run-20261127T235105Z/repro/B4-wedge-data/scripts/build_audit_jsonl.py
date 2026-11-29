"""Write the B4-wedge-data audit JSONL (auditor-A4). Usage: python3 -I build_audit_jsonl.py <output path> <timestamp>"""
import json
import sys

OUT, TS = sys.argv[1], sys.argv[2]
RUN = "20261127T235105Z"
B = "B4-wedge-data"
R = "planning/mor/.mor/run-20261127T235105Z/repro/B4-wedge-data"
R6 = "planning/research/R6_public_data_catalog_us_canada.md"
R4 = "planning/research/R4_mining_partIII_b_transplants.md"
DR = "/Users/jemanuel/projects/franken_pipelines/deep-research-result-chatgpt.md"
B5 = "/Users/jemanuel/projects/franken_mining/planning/brenner/B5_wedge_sequencing_premortem.md"
MP = "/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md"
CASE = "planning/mor/MOR_CASE.md"
PUDL = f"{R}/dl_pudl/ferc2_xbrl.sqlite (PUDL nightly ferc2_xbrl, S3 Last-Modified 2026-11-27T18:33:20Z, zip sha256 cb0e590c...)"
CER = f"{R}/dl_cer/{{foothills,alliance,westcoast}}-throughput-and-capacity.csv (https://www.cer-rec.gc.ca/open/energy/throughput-capacity/, downloaded 2026-11-28T02:19Z)"
GTNH = f"{R}/dl_web/gtn_hoac_*.json (GET https://www.tcplus.com/GTN/HistoricalOperationalCapacity/Generate, Kingsgate loc 3498, Timely cycle)"

recs = []


def add(cid, outcome, corrected, evidence, execution, resolution, alt, indep, unc, impact):
    recs.append({
        "run_id": RUN, "audit_id": f"A-{B}-{cid}", "claim_id": cid, "auditor": "auditor-A4",
        "outcome": outcome, "corrected_statement": corrected, "evidence_inspected": evidence,
        "execution_performed": execution, "resolution_analysis": resolution,
        "alternative_or_defeater_check": alt, "independence_assessment": indep,
        "remaining_uncertainty": unc, "decision_impact": impact, "audit_timestamp_utc": TS})


add("C008", "PARTIALLY_SUPPORTED",
    "EBB retention varies by pipeline and by dataset, and where it is short, delay loses history permanently; the absolute form of the claim is refuted. "
    "GTN's public EBB (tcplus.com 'Historical OAC', JSON endpoint /GTN/HistoricalOperationalCapacity/Generate, no login) returns daily design capacity, operating capacity, "
    "total scheduled quantity and OAC by location and nomination cycle back to at least 2016-01-01 (no rows for 2015-01-01 or earlier), so for GTN's OAC and scheduled "
    "quantities a free retrospective source of about 10.9 years exists and paid aggregators are not the only one. NBPL's TC eConnects menu also lists a 'Historical OAC' "
    "report (OperationallyAvailableCapacityByDateRange) whose depth is untested. Retention of notices, intraday revisions, gas quality and imbalance postings is unmeasured. "
    "Of the other named sources, FERC XBRL (original and resubmitted vintages both kept), versioned PUDL releases, 549B and PHMSA annual data can be fetched later with history, "
    "but CER CSVs and the PUDL nightly are overwritten in place, and R6 §2 records public sources withdrawn or gated in 2025–26 (HIFLD Open, EIA Atlas services), so 'only' is too strong. "
    "Terms-of-use and NAESB R26007 [S] risk stands; GTN's legal notice is a warranty disclaimer with no automated-access prohibition.",
    ["E051 (R6 L405-418, esp. L417 'some keep years, some keep days [U]')", "E049 (R6 §2 L91-117)", "E047", "E058 (R6 L1570-1582)", "E065 (DR L372)", f"{R6} L115",
     "E105", f"{R}/dl_web/tcplus_gtn.html", f"{R}/dl_web/tcplus_gtn_hist_oac.html", f"{R}/dl_web/hist_oac.js", GTNH, f"{R}/dl_web/tcplus_gtn_legal.html",
     f"{R}/dl_web/tce_tree.html (https://ebb.tceconnects.com/infopost/webmethods/Scenario_ListCapabilitiesTreeView.aspx?SID=67)", f"{R}/dl_web/tce_nbpl_hoac.html",
     f"{PUDL}: identification_001_duration (Northwest O and R filings)"],
    "11 throttled GET requests to the GTN Historical OAC JSON endpoint for Kingsgate (loc 3498), Timely cycle, single days 2006-01-01, 2011-01-01, 2013-01-01, 2015-01-01 (empty) and "
    "2016-01-01, 2021-01-01, 2023-11-01, 2024-11-01, 2025-01-15, 2025-06-01, 2025-11-01 (rows returned). Fetched the TC eConnects menu tree (NBPL 'HIstorical OAC' listed); the "
    "NBPL ReportViewer request was rejected by an F5 gateway (504). Commands in " + R + "/COMMANDS.txt.",
    "The claim's own weakening condition ('a check of the first systems' EBBs shows multi-year downloadable archives') is met for GTN, one of the candidate first systems, and R6 L417 "
    "itself says some pipelines keep years. 'No free archive exists' and 'paid aggregators are the only retrospective source' are therefore false as general statements. The narrower "
    "point survives: retention is pipeline- and dataset-specific, so unmeasured datasets with short retention are a real permanent-loss risk.",
    "Bounded check of other permanent-loss sources: R6 §2 (HIFLD decommissioned; EIA Atlas token-gated; EPA programme proposals) and in-place overwrites (CER quarterly CSV, PUDL nightly). "
    "Wayback captures of EBB pages were not checked.",
    ["P00-R6-reading (claimant path)", "A4-live-EBB-probe (independent: direct queries of the GTN and TC eConnects EBBs)"],
    "Only single days were sampled, so the GTN report's completeness per day and per cycle is untested; NBPL, Alliance and Northwest retention depth is unknown; notice and intraday retention unmeasured.",
    "Removes the 'history is unrecoverable' premise for GTN's OAC/TSQ and weakens it in general: M0 should begin with a backfill and a measured retention-depth table per pipeline and dataset (C093).",
)

add("C009", "PARTIALLY_SUPPORTED",
    "Free-data observability varies strongly across segments. It is richest for FERC-jurisdictional interstate gas transmission (Form 2/3-Q XBRL, 549B, eTariff, 284.13 EBB postings) and for "
    "CER-regulated cross-border lines, where CER key-point throughput is daily for gas pipelines (verified 2006-01-01 to 2026-09-30) but monthly for oil pipelines (R6 §16.1 'gas daily, oil monthly'; "
    "Keystone committed/uncommitted volumes from January 2023), with tolls, financials and apportionment. It is poorest for gathering and processing: contracts and dedications are private, "
    "EIA-757 Schedule A is suspended with the latest public plant-level data for 2017, PHMSA gathering annual data exists only from 2022 (Type C created by the 2021 rule), and plant "
    "recovery curves are not public. Cross-border crude therefore supports monthly, not daily, calibration.",
    ["E044 (R6 L51-60)", "E047/E056 (R6 §16.1 L1282-1322)", "E048 (R6 L1525-1531)", "E049 (R6 L97)", f"{R6} L489, L1187", "E050 (R6 L1479, L1488)", "E060",
     "E065 (DR L386)", "E068 (DR L576)", CER],
    "Downloaded the three CER gas CSVs and confirmed one row per key point per day for 7,578 days (scripts/cer_summary.py). Oil CSVs not downloaded.",
    "Each component of the observation matches its cited source except the implied daily granularity for cross-border liquids; R6 (tag [V]) states oil key-point data is monthly. "
    "The inference sentence 'interstate gas transmission and cross-border crude' needs the monthly qualifier for crude.",
    "Texas RRC geometry and R-3 plant JSON (E060) narrow the gathering claim for Texas geometry only; EBB history depth varies by pipeline (C008), which narrows the interstate-gas side.",
    ["P00-R6-DR-reading (claimant path)", "A4-CER-download (gas granularity only)"],
    "Oil CSV granularity taken from R6 [V], not re-downloaded; PHMSA gathering reporting dates taken from R6, not from 49 CFR.",
    "A liquids twin cannot be calibrated daily from CER; liquids entry milestones should assume monthly boundary data.",
)

add("C018", "VERIFIED",
    "Mining's wedge selection does not transfer to pipelines by analogy. GB-38/B5 chose H-f because it addresses a named organisation's headline published metrics (GEO, AISC, reserve replacement), "
    "and its EV card defines V as that organisation's 'executive-perceived decisive value'; the substituted V values are B5's own [HYP, elicited] estimates, not responses collected from that "
    "organisation's executives. The pipeline case records no target customer or reader, so the corresponding V cannot be anchored, and any pipeline wedge EV comparison made before the first "
    "reader is known is unanchored. The structure of the rule transfers: useful with no data, decisive with some data, minimal tail exposure, no dependency on unconverged siblings to month 12.",
    [f"E006 ({B5} L15-40, L64-75, L326-360)", f"E085 ({MP} L7559-7600, §37.1-37.2)", f"{CASE} L285-296 (Owner Facts: no target customer)", f"E067 (deep_research_prompt.md L1-9)", "E001"],
    None,
    "Premises checked directly: B5 §0 'It addresses Barrick's headline published metrics', §2 goal 'convince Tier-One executives', §5.3 'Substituted values [HYP, elicited]' with V defined as "
    "executive-perceived value; MP §37.2 'Substituted (elicited values from B5)'. The case's Owner Facts list 'a target customer' among things the owner has not stated. The derivation follows. "
    "The one correction (who elicited V) strengthens rather than weakens the conclusion.",
    "The DR brief's acquisition-evaluation framing (L5: 'evaluate an acquisition, interrogate a management team') could be read as an implied reader, but it briefs a research document; it remains INFERENCE.",
    ["P00-B5-MP-reading (claimant path)", "A4-direct-read of B5, MP and MOR_CASE"],
    "An owner statement outside the inspected record would change the premise.",
    "Keep the wedge-selection rule as DESIGN and the reader as OPEN; do not import mining's numeric EV table.",
)

add("C019", "VERIFIED",
    "Owner-only pivotal question: who is the first intended reader or user of franken_pipelines output (acquirers, investors and M&A teams; shippers and rate counsel; operators; regulators, staff and "
    "rate-case participants; AI-agent researchers)? Is approaching any operator for data in scope? Who arranges outside reviewers of the first milestone, and when? The record contains no answer.",
    [f"{CASE} L85-110 (Deployment and Use Context: intended uses listed, no first reader)", f"{CASE} L285-296 (Owner Facts)", "E067 (deep_research_prompt.md L1-9)", f"E006 ({B5} L155, 'would you take a meeting')", "E065", "E001"],
    None,
    "Pivotal: C018 and C092's reversal conditions turn on it, and the answer changes which wedge option leads (operator reader with data favours option (a) at meter level; AI-research reader with the "
    "rider resolved favours the gym). The record lists intended uses (E001/E065) but no first reader and no operator-outreach intention. Cheapest step: one owner statement.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: examined MOR_CASE Owner Facts and Deployment Context, the DR brief L1-9 and B5's reader framing; no owner statement of a first reader found.",
    ["P00-owner-facts-check", "P04-VOI-ranking", "A4-direct-read of MOR_CASE"],
    "None beyond the missing owner input.",
    "Highest-value owner question; record as OPEN with the owner named.",
)

add("C020", "PARTIALLY_SUPPORTED",
    "A public-filing cross-source identity overlay reported in B7's five states is a viable candidate M0–M2 design without operator data, but one listed identity must be corrected and demoted. "
    "In the Form 2 XBRL, p.520 'quantity delivered by utility' already includes compressor fuel, and p.520 receipts minus deliveries equals the LAUF line exactly for 97/104, 100/106, 102/105, "
    "103/107 and 100/105 filers in 2021–2025: the p.520 internal balance is a construction identity with near-zero finding power, and the formula as written (receipts − deliveries − fuel − L&U − "
    "Δlinepack) double-subtracts fuel. Cross-schedule identities do produce exceptions: Σ p.508 station fuel equals p.520 fuel for 53–59 of 78–82 matched filers per year and differs for 23–28, "
    "many by exactly +100% (a subtotal row counted with the stations, i.e. a cleaning hazard, not a finding); NBPL, GTN and Alliance foot exactly. Whether any exception is a material issuer "
    "discrepancy, and the EBB-vs-p.299, 549B-vs-design-capacity, Page 700-vs-ceiling and tariff-retention identities, remain untested.",
    ["E044", "E053", "E058 (R6 L1580)", f"{R6} L254 (Order 710 [S])", "E057", "E007", "E006", "E008",
     f"{PUDL}: gas_account_natural_gas_520_duration, compressor_stations_508_duration (2021-2025, latest publication per entity)"],
    f"python3 -I {R}/scripts/identity_probe.py {R}/dl_pudl/ferc2_xbrl.sqlite -> {R}/scripts/identity_probe.out.txt; sqlite3 -readonly p.520/p.508 queries for C000626, C000516, C000118.",
    "The design option states need, mechanism, dependencies, a prototype, promotion and retirement thresholds, as the contract requires. A first cross-section probe partly runs the prototype: "
    "the retirement condition ('all identities foot trivially') is met for the p.520 internal identity and not met for the p.508-vs-p.520 fuel identity, which yields 23–28 exceptions a year. "
    "The probable nature of those exceptions (basis and tagging) is consistent with C090.",
    "All cross-schedule exceptions could be XBRL tagging or basis differences, which would make the overlay a data-hygiene product rather than a finding engine; this is the main defeater and is open.",
    ["P00-B7-transfer (claimant path)", "A4-PUDL-cross-section-probe (independent execution)"],
    "The 23–28 fuel exceptions are unclassified; XBRL values were not compared with the filed PDFs.",
    "Drop the p.520 internal balance as a finding mechanism; lead the prototype with cross-schedule and cross-source identities and classify the p.508/p.520 exceptions first.",
)

add("C025", "VERIFIED",
    "R4 §4.10's '$0.72M/yr' is the tracker revenue at stake from a persistent 0.2% bias (20,000 Dth/month × 12 × $3/Dth = $720,000, for an [ILLUS] system with 10,000,000 Dth/month of receipts), "
    "not the check meter's VOI; R4 says the VOI 'is computed against' this figure, and MOR_CASE E069's summary ('a check meter's value of information is about $0.72M/yr') is the mislabel. "
    "VOI is at most the value at stake (before netting check-meter cost and weighting by the prior probability of a bias) and depends on which party bears the bias under the tariff. "
    "The reconciliation arithmetic is correct: r = 20,000 Dth; AΣAᵀ ≈ 3.512×10⁹; σ ≈ 59,263 Dth; χ² ≈ 0.114; WLS moves −14,236 / +3,453 / +2,278 / +33.",
    [f"E069 ({R4} L839-853)", "E008", f"{CASE} L189 (E069 row)"],
    f"python3 -I {R}/scripts/misc_checks.py (GB-24 analog re-derivation) -> {R}/scripts/misc_checks.out.txt",
    "Exact re-derivation with σ = 0.5%, 0.25%, 2% and 20,000 Dth reproduces every number. R4 L851-853 text: 'its VOI is computed against the tracker revenue at stake. At $3/Dth, 20,000 Dth/mo is ≈ $0.72M/yr.'",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: R4 nowhere equates VOI with $0.72M; the only overstatement is in the case summary.",
    ["P00-rederivation", "A4-independent-rederivation"],
    "None for the arithmetic; the tariff allocation of the bias is system-specific.",
    "Relabel E069 as [ILLUS] revenue at stake; it also needs receipt-meter data, so it is not public-lane evidence.",
)

add("C026", "VERIFIED",
    "The DR's top-ranked AI opportunity ('Meter/billing reconciliation … Data readiness: High … Priority 1', DR L426-441) is rated from an operator's position: its value mechanism is 'Recover unbilled "
    "service/loss', it follows an operator architecture (PLC/RTU, SCADA, historian, measurement/allocation, ERP/billing; L402-424), and its first-deployment advice is operator-internal ('reconcile the top "
    "revenue meters daily', L470). The DR also states that public data 'cannot recreate an operator's hydraulic state or contractual rights' (L361) and that EBB data is scheduled, not measured (L372). "
    "E065's ranking therefore supports a reconciliation-centred architecture, not a no-data reconciliation wedge; without operator data, reconciliation is limited to public-filing screens and synthetic truth.",
    [f"E065 ({DR} L359-372, L402-441, L470)", "E050", "E008", f"{PUDL}: gas_account_natural_gas_520_duration (public resolution check)"],
    None,
    "Direct reading confirms each quoted line. Independent support: the public Form 2 gas account is annual plus Q4, and its LAUF line balances receipts and deliveries by construction for ~95% of filers "
    "(see C020/C088 audits), so public 'reconciliation' cannot be meter-level.",
    "Synthetic-truth reconciliation shows that an engine works without data, not that it has industry value (R3 §8.1 item 15, as cited).",
    ["P00-DR-reading", "P04-DR-reading", "A4-direct-DR-read (all three read the same single AI-generated document)"],
    "DR is a single AI-generated source; the 'operator position' is a reading of context, though strongly supported.",
    "State the wedge's data dependency per world state; do not borrow DR's ranking for a no-data wedge.",
)

add("C084", "PARTIALLY_SUPPORTED",
    "Northern Border's free daily CER boundary now covers a small minority of its receipts. Monchy mean throughput (CER Foothills CSV; 10³ m³/d × 35.3147) was 1.91 Bcf/d in 2006, 1.39 in 2015, 0.59 in 2020, "
    "0.44 in 2023, 0.42 in 2024, 0.45 in 2025 and 0.40 in 2026 Jan–Sep. Monchy energy (GJ ÷ 1.055056) equals 20.4, 22.2, 13.9, 13.0 and 13.8% of NBPL's (C000626) p.520 total receipts for 2021–2025 "
    "(20.9, 22.7, 14.2, 13.3 and 14.1% against receipts-for-transmission, which excludes retained fuel and imbalances). NBPL's 2025 p.508 run hours are 0, 25, 236 and 100 h at stations #1–#4 (Valley Co MT; "
    "Roosevelt Co MT ×2; McKenzie Co ND), 7,685–8,676 h at #5–#13, and 411–5,465 h at the electric-drive stations #14, #16, #17 and #18 (no #15 row), consistent with most gas entering downstream of the "
    "border in western North Dakota. Of R6 §19.1's two reasons for NBPL, 'one large entry' fails for 2023–2026; 'its upstream boundary is observed daily for free' still holds literally but now covers only "
    "about 13–14% of receipts, so its calibration value is small. E105's 'no history or archive controls' is superseded: the TC eConnects menu lists an NBPL 'Historical OAC' report of untested depth.",
    [CER, f"{PUDL}: gas_account_natural_gas_520_duration, compressor_stations_508_duration (2025), transmission_system_peak_deliveries_single_day_peak_deliveries_518_duration",
     f"E048 ({R6} L1497-1512)", "E065 (DR L372)", "E102", "E103", "E104", "E105", f"{R}/dl_web/tce_tree.html", f"{R}/dl_web/tce_nbpl_hoac.html"],
    f"python3 -I {R}/scripts/cer_summary.py; python3 -I {R}/scripts/pudl_checks.py; python3 -I CER heating-value check ({R}/scripts/cer_hv_check.out.txt); sqlite3 -readonly p.508 and p.518 queries; "
    "TC eConnects menu-tree fetch.",
    "Every number was reproduced from independently downloaded CER and PUDL files. The defeater (p.520 receipts include non-physical quantities) was checked: total receipts = receipts for transmission + "
    "retained fuel + imbalances; using the net line raises Monchy's share by only 0.3–0.5 pp. Peak check reproduced: Monchy 0.426 and 0.454 MMDth/d against p.518 single-day peaks of 3.085 (2024) and "
    "3.061 MMDth/d (2025), i.e. 13.8% and 14.8%. The 'neither reason holds' wording overstates: reason 2 survives in fact but not in value, and reason 1's linearity and few laterals are unaffected.",
    "CER's Foothills GJ column is not fixed on every day: on about 150 Monchy days in 2020 the GJ value is a repeated constant (implied 17–93 MJ/m³), so the 'fixed factor over all 7,578 days' assumption "
    "holds for Kingsgate, not for Monchy 2020; 2021–2025 shares are unaffected. The run-hours reading of entry location is indirect.",
    ["P04-CER-PUDL-reproduction (claimant path)", "A4-independent-download-and-recompute (same public sources, independent code)"],
    "Depth of NBPL's Historical OAC (the claim's reversal test) is untested because the site's F5 gateway rejected the scripted request; physical entry points are inferred, not observed.",
    "Supports moving NBPL off the first-system slot (C086). Run the reversal test in a browser session; even a deep NBPL archive gives scheduled, not measured, flows at the North Dakota receipts.",
)

add("C085", "VERIFIED",
    "CER key-point energy as a share of each US pipeline's p.520 annual receipts, 2021–2025: GTN (C000516) at Kingsgate 81.5, 82.5, 80.3, 78.4, 79.3%; Alliance US (C000118) at Border 87.3, 89.8, 89.0, "
    "88.8, 88.9%; Northwest (C000640) at Westcoast Huntingdon Export 42.7–48.3%; NBPL (C000626) at Monchy 13.0–22.2%. For GTN, 2026 Jan–Sep Kingsgate energy is 78.9% of the Form 3-Q year-to-date "
    "receipts. The CER series is daily from 2006. GTN's inflow varies (Kingsgate 2.20 Bcf/d in 2026 Jan–Sep against 2.55 in 2025; capacity 3.05 Bcf/d since 2023-11-01); Alliance runs close to full "
    "(Border 1.60 Bcf/d against capacity 1.60 in 2025, ratio 0.997). Alliance's derived heating value spans 39.8–42.7 MJ/m³ over 2006–2026 with an all-days mean of 41.2 (≈1,105 Btu/scf; annual means "
    "41.4–41.8 in 2021–2025), consistent with R6 L1518's rich-gas description; Foothills uses a fixed 37.8 except on about 150 Monchy days in 2020.",
    [CER, f"{PUDL}: gas_account_natural_gas_520_duration", f"{R}/dl_web/gtn_3q_2026q3.xbrl (GTN Form 3-Q 2026 Q3, eCollection)", GTNH, "E017", f"{R6} L1517-1518", "E102", "E103", "E104"],
    f"python3 -I {R}/scripts/cer_summary.py, pudl_checks.py, xbrl_3q_peek.py, misc_checks.py (CER Kingsgate vs GTN EBB Timely TSQ on 7 days), CER heating-value check.",
    "All shares reproduce to 0.1 pp. Small corrections: Kingsgate capacity is 86,500 10³ m³/d = 3.05 Bcf/d (claim 3.06); the Alliance heating-value mean over all days is 41.2, not 41.5. "
    "Meter-independence hypothesis (assumption 2): on 7 sampled days GTN's Timely total scheduled quantity at Kingsgate differs from CER Kingsgate energy by −8.5% to +4.5%, so the two are not "
    "identical at Timely cycle; because CER energy uses a fixed 37.8 MJ/m³ and Timely is not the final cycle, this does not yet discriminate one meter from two.",
    "Kingsgate-to-GTN-only and Border-to-Alliance-only remain standard [U] assumptions; Huntingdon exports may serve more than Northwest. Neither would move GTN or Alliance below NBPL.",
    ["P04-CER-PUDL-reproduction (claimant path)", "A4-independent-download-and-recompute", "A4-live-EBB-probe"],
    "Meter independence unresolved; compare volumes or final-cycle quantities rather than fixed-HV energy.",
    "Supports the first-system criterion 'share of inflow with free daily measured history' and GTN/Alliance over NBPL.",
)

add("C086", "VERIFIED",
    "Name Gas Transmission Northwest (TC Energy, C000516) as the first real gas system and Alliance Pipeline US (C000118) as the paired second (same Canadian supply basin; different gas quality; "
    "station design of 7 × 31,206 HP single-unit mainline stations plus three electric-drive Tioga rows at 2,650 HP, against GTN's 12 mainline stations; different utilisation regime). NBPL becomes a later system. "
    "Liquids use the whole Form 6 / Page 700 cross-section at the first milestone, and a Texas intrastate system is not a first-milestone system. The key assumption is now partly checked: GTN's EBB "
    "'Historical OAC' returns daily design capacity, operating capacity, scheduled quantity and OAC by location and cycle back to at least 2016-01-01, and its legal notice has no automated-access "
    "prohibition, so the M0 Kingsgate acceptance test can run retrospectively over about ten years, not only over the harvest. Alliance's EBB history is unchecked.",
    ["C084 and C085 audits (this batch)", "C087 audit (this batch)", CER, PUDL, GTNH, f"{R}/dl_web/tcplus_gtn_legal.html", f"{R}/dl_web/tcplus_gtn.html", "E048", "E051", "E044", "E060", "E020"],
    "As for C084/C085, plus 2025 p.508 rows for C000118 and C000516 (sqlite3 -readonly) and the GTN Historical OAC probe.",
    "Supporting observations reproduce (C085 verified, C084 partially supported with the measured shares intact). Station facts checked in the 2025 p.508 rows: Alliance Albert Lea, Fairmont, "
    "Manchester, Olivia, Tampico, Towner, Wimbledon at 31,206 HP each; GTN #3 Eastport to #14 Bonanza are 12 mainline stations, plus two small ones (#560 Stanfield, Coyote Springs). Cost is about the same "
    "as NBPL; reversibility is high. The acceptance test is feasible with data already public.",
    "R6 §19.1's NBPL rationale is the alternative; its measured basis has weakened (C084). If NBPL's eConnects Historical OAC proves deep, NBPL regains some value, but GTN keeps the measured-boundary "
    "advantage (78–82% against 13–22%).",
    ["P04-CER-PUDL-reproduction (claimant path)", "A4-independent-recompute", "A4-live-EBB-probe"],
    "Alliance EBB history depth and both platforms' rate limits are unverified; the owner may weight frankensim or reader considerations differently.",
    "Name GTN first and Alliance second in the plan, with the measured criterion values and R6 §19.1 recorded as superseded.",
)

add("C087", "PARTIALLY_SUPPORTED",
    "The GTN XPress certificate (185 FERC ¶ 61,035, Docket CP22-2-000, issued 23 Oct 2023; primary text read) authorises total certificated HP changes at Athol 49,300 → 58,470 ISO HP, Starbuck "
    "54,000 → 86,640 and Kent 47,900 → 57,070 for an additional 150,000 Dth/d of firm service. GTN's 2025 Form 2 p.508 (published 2026-03-19) still lists Athol 49,300, Starbuck 53,800 and Kent 47,900 HP, "
    "although TC Energy reported the project in service in December 2024 [S, OGJ 2025-04-01] and GTN's EBB design capacity at Kingsgate rose from 2,850,301 Dth/d (15 Jan 2025) to 3,043,102 Dth/d "
    "(1 Jun 2025). On cost allocation the order did not decide that the extra HP should not be charged to existing customers: it found that a portion of replacement-compressor HP 'not necessary or "
    "used to replicate the service provided by the old compressors' would be used for expansion service, declined to grant a predetermination of rolled-in rate treatment, and left the allocation "
    "to be argued in a future NGA section 4 rate case.",
    [f"{R}/dl_web/gtnxp_order_aglaw.pdf / .txt (FERC accession 20231023-3042; L1-30, L60-95, L1040-1085)", f"{PUDL}: compressor_stations_508_duration (C000516, 2025)", GTNH,
     "https://www.ogj.com/general-interest/article/55279420/tc-energy-anticipates-may-in-service-for-southeast-gateway-pipeline (WebFetch)", CER, "E109", "E103", "E102"],
    "pdftotext of the order; sqlite3 -readonly p.508 query; GTN Historical OAC probe for 2025-01-15 and 2025-06-01; CER Kingsgate capacity-change scan (step 82,200 → 86,500 10³ m³/d on 2023-11-01).",
    "The HP figures and the p.508 values are verified from primary sources. Two corrections: the cost-allocation sentence misstates the order, and the in-service status is no longer unknown ([S]). "
    "Because the 2025 p.508, filed after the reported in-service date, did not change the HP figures, the forecast item 'next April's p.508 will report station HP' is doubtful as a resolution event; "
    "the before/after window is already observable now (CER daily, EBB design capacity, p.508 fuel and hours), so it is a hindcast, not a 6–12-month forecast. The Kingsgate CER capacity step "
    "(2023-11-01) predates the project's in-service date, consistent with the claim's assumption that it is not attributable to XPress.",
    "p.508 may report certificated HP only after a later certificate or filing update; the EBB design-capacity step and TC Energy's report are independent of p.508.",
    ["P04-websearch-and-PUDL (claimant path)", "A4-primary-order-read", "A4-live-EBB-probe", "A4-OGJ-fetch (secondary)"],
    "In-service status rests on one trade-press report of TC Energy's quarterly update; why p.508 HP did not change is unknown.",
    "Use the XPress step as an available hindcast and calibration target; the cost-allocation question resolves in GTN's next section 4 rate case, not in the certificate order.",
)

add("C088", "VERIFIED",
    "The public substrate for a balance wedge exists for the whole interstate cross-section, but only at annual and Q4 resolution in the PUDL Form 2 XBRL. Coverage: 104, 106, 105, 107 and 105 respondents "
    "(2021–2025) have an annual p.520 row with receipts populated (107 with any annual p.520 row in 2025); in 2025, 99 have a populated LAUF field and 80–82 have p.508 station rows with certificated HP depending on the filter. Annual LAUF as a share of "
    "receipts: NBPL +0.39, +0.18, +0.24, +0.20, +0.34%; Alliance US +0.30, +0.19, +0.20, +0.19, +0.27%; GTN −0.04, +0.12, +0.03, −0.04, −0.02%; Northwest −0.12, −0.01, −0.23, −0.02, −0.04%. Fuel runs at "
    "1.5–1.9% of receipts on NBPL, GTN and Alliance and about 1.0% on Northwest. Retained-for-fuel minus (fuel used + LAUF) lies within ±0.65 MMDth for NBPL and GTN in every year and for Alliance in "
    "2022–2025; Alliance's 2021 retention is tagged under the retained-LAUF element (12.14 MMDth), which would give −0.73 MMDth; Northwest is +0.77 (2021), +2.94 (2023) and +2.52 MMDth (2025). Monthly "
    "p.520 rows exist only for October–December and carry only fuel and LAUF; receipts and deliveries are given for the Q4 quarter. Q1–Q3 needs Form 3-Q, absent from this database (see C095). LAUF is the "
    "balancing line: receipts − deliveries = LAUF for about 95% of filers. Cleaning hazards confirmed: ISO-8601 run hours (PT8685H), 'total' rows mixed with station and system rows, resubmissions "
    "(Northwest's 2023 and 2024 reports republished 2026-08-20, changing p.521, p.331 and notes rows but not p.520; both vintages retained), inconsistent system_name_axis values ('0', 'NBP', 'GTN', a full name).",
    [PUDL + ": identification_001_duration, gas_account_natural_gas_520_duration, compressor_stations_508_duration", "E103", "E104", "E126", "E044", "E053", "E069", "E008"],
    f"python3 -I {R}/scripts/pudl_checks.py, resubmission_diff.py, identity_probe.py (outputs in {R}/scripts/*.out.txt); sqlite3 -readonly row dumps for the four pipelines.",
    "All counts and ratios reproduce from an independent download with independent code, apart from rounding (GTN 2025 −0.025% rounds to −0.02; Northwest 2022 −0.015%) and the p.508 count, which is "
    "80, 81 or 82 depending on whether HP>0, HP not null on annual station rows, or any 2025 row is counted. The added nuances (monthly rows carry only fuel and LAUF; LAUF is the plug; Alliance 2021 "
    "retention tag) refine rather than contradict the claim.",
    "p.520 field semantics may differ between filers (C090); the Alliance 2021 and Northwest residuals may be tagging choices rather than economics.",
    ["P04-PUDL-queries (claimant path)", "A4-independent-PUDL-recompute"],
    "Values are XBRL as filed; comparability across filers is untested against the Form 2 instructions.",
    "Balance and rates options are feasible on day 1 for ~100 filers; budget for cleaning and for the construction-identity caveat.",
)

add("C089", "VERIFIED",
    "In the PUDL Form 2 XBRL, p.520 annual deliveries of gas transported for others ÷ 365 exceed the p.518 single-day peak (total row) for 10, 11, 14, 11 and 10 of 96, 99, 97, 100 and 95 matched filers in "
    "2021–2025; NBPL (1.051×) and GTN (1.068×) are among them in 2025, while Alliance is at 0.916×. The count is definition-sensitive: using total p.520 deliveries (which include fuel and imbalances) gives "
    "23, 23, 27, 21 and 21 filers.",
    [PUDL + ": gas_account_natural_gas_520_duration, transmission_system_peak_deliveries_single_day_peak_deliveries_518_duration", "E104 (P04 avg_vs_peak.sql read only to learn the delivery definition)", "E103"],
    f"python3 -I {R}/scripts/pudl_checks.py (avg-vs-peak section, two delivery definitions, /365 and /days) -> {R}/scripts/pudl_checks.out.txt",
    "Exact reproduction of counts and ratios with independent code. Dividing by 366 in 2024 does not change any count.",
    "Whether each case is definitional or an error is unknown; the jump from 10–14 to 21–27 with the delivery basis is itself evidence that basis choice drives the count.",
    ["P04-PUDL-queries (claimant path)", "A4-independent-PUDL-recompute"],
    "Low for the counts; interpretation open (C090).",
    "Treat avg-vs-peak exceptions as basis bridges first; report the delivery definition with any count.",
)

add("C090", "PARTIALLY_SUPPORTED",
    "With public data only, the gas balance is available per system-year, for the Q4 quarter and as Q4 monthly fuel and LAUF in Form 2, and from Form 3-Q at year-to-date and quarterly level with monthly "
    "fuel and LAUF for Q1–Q3 (verified for GTN's 2026 Q3 filing); LAUF is reported as the balancing line for about 95% of filers. R4 §4.10 (L850-852) shows that a persistent 0.2% LAUF cannot be separated "
    "from receipt-meter bias at monthly resolution even with operator measurement data. A public-data balance engine therefore cannot attribute LAUF; it can rank pipelines, flag them, bridge bases and "
    "forecast. Its first exceptions are likely definitional: the avg-vs-peak count moves from 10–14 to 21–27 filers when the delivery basis changes, and many p.508/p.520 fuel mismatches are exact "
    "doublings. Basis bridges by themselves are data hygiene, though screens built on them can still inform protests and tracker challenges (C091).",
    [f"E069 ({R4} L839-853)", "E065", f"E006 ({B5} L245-251)", PUDL, f"{R}/dl_web/gtn_3q_2026q3.xbrl", "C089 audit", "C020 audit"],
    f"python3 -I {R}/scripts/pudl_checks.py, identity_probe.py, xbrl_3q_peek.py",
    "The deduction (non-identifiability makes LAUF attribution impossible from public data) is valid and independent of resolution, since R4's example fails even monthly with meter data. One premise is "
    "wrong: Form 3-Q gives Q1–Q3 quarterly balances and monthly fuel/LAUF, so the finest public resolution is not 'year plus Q4'. The 'first findings are definitional' prediction gains empirical "
    "support from the two executions. 'Do not decide anything' is overstated for screens.",
    "Some of the 10–14 cases could be real reporting errors, which needs filers' footnotes; R6 L216-217 notes PUDL raw tables partly omit them.",
    ["P04-deduction-from-R4-and-PUDL (claimant path)", "A4-independent-PUDL-recompute", "A4-3Q-XBRL-read"],
    "Classification of exceptions; 3-Q history depth.",
    "Label public LAUF and fuel outputs as screens and return a typed non-identifiability refusal for any attribution of LAUF to leak, theft or meter bias.",
)

add("C091", "PARTIALLY_SUPPORTED",
    "Regulators and shippers already act on screens a balance and rates wedge would compute. (1) Verified from FERC's 21 Jan 2016 news release: NGA section 5 investigations of Tuscarora (RP16-299), "
    "Empire (RP16-300), Iroquois (RP16-301) and Columbia Gulf (RP16-302) after FERC reviewed Form 2 and 2-A cost and revenue data for 2013 and 2014; the ROE figures (Columbia Gulf 17.3% and 18.2%; "
    "Iroquois 16.2/16.3; Empire 15.8/20.2) are trade press [S]; the releases on investigations of three and of two pipelines were not checked. (2) The oil Percentage Comparison Test is described in "
    "FERC's January 2022 order on rehearing in the five-year index review (RM20-14-001, FR 2022-01544, footnote 38) — an order, not a policy statement — as investigating a protested index increase "
    "if the pipeline's Page 700 revenues exceed its costs and the index increase and the change in the prior two years' total cost of service (page 700, line 9) differ by more than 10 percentage "
    "points; the 15% revenue-over-cost proposal remains [S] with adoption not established. (3) An ALJ initial decision (Rockies Express, 143 FERC ¶ 63,017 (2013), RP11-1844/RP12-399) found REX's fuel "
    "and L&U tracker unjust and unreasonable and recommended about $22.2M of refunds [S, trade press]; the ANR storm-loss LAUF item was not found in a bounded search.",
    [f"{R}/dl_web/ferc_20160121_wb.html (Wayback id_ capture 20250421203315 of the FERC release)", f"{R}/dl_web/fr_2022-01544.json/.txt (L418-436)", f"{R}/dl_web/fr_2021-03120.json/.txt",
     "WebSearch results: worldpipelines.com 22 Jan 2016; NGI items; ingaa.org 20425.pdf; law360 461165", "E106", "E107", "E108", "E049", "E006"],
    "Fetched the FERC release via Wayback; Federal Register API metadata and raw text for 2022-01544 and 2021-03120 (grep for 'Percentage Comparison Test'); two web searches.",
    "The central observation (regulators used Form 2 and Page 700 screens) is upgraded from [S] to primary for parts (1) and (2). Corrections: the document type in (2) and the omitted 'revenues exceed "
    "costs' condition; part (3) is partially corroborated (REX) and partially unverified (ANR).",
    "Section 5 investigations are rare, so a hindcast has few positives (mining H-a problem); the Percentage Comparison Test is mechanical, so reproducing it shows correctness rather than insight.",
    ["P04-websearch (claimant path)", "A4-primary-FERC-and-FR-read", "A4-websearch (secondary)"],
    "ROE figures and the REX/ANR items rest on trade press; whether the Commission adopted the REX ALJ refunds was not checked.",
    "Supports the claim that the rates wedge has real users; build the Page 700 test with both conditions.",
)

add("C092", "PARTIALLY_SUPPORTED",
    "The direction is supported: a first milestone that combines the balance option (a) and the rates-and-contracts option (d) on one identity, units and provenance spine across the Form 2 / Form 6 "
    "cross-section, with a GTN deep-dive and a register-before-resolve forecast ledger, followed by a synthetic known-answer harness and later the GTN hydraulic twin. Several specifics need correction. "
    "(i) The per-pipeline-year conservation check as written subtracts fuel from deliveries that already include it and, once corrected, closes by construction for about 95% of filers because LAUF is the "
    "balancing line, so acceptance test (1) is nearly vacuous; findings must come from cross-schedule and cross-source identities (p.508 vs p.520 fuel, retained vs used, CER vs p.520, EBB vs p.299). "
    "(ii) Calendar-2026 annual LAUF, fuel and receipts are about 75% determined by Form 3-Q year-to-date data already public (GTN's Jan–Sep 2026 3-Q was filed 27 Nov 2026), so annual forecasts registered "
    "before April 2027 are weak skill tests unless registered for Q4 only or conditioned on YTD. (iii) p.299 XBRL gives revenue and Dth by rate schedule (FTS-1, ITS-1, PAL) without splitting reservation "
    "from usage, so test (5) must reconstruct total FTS-1 revenue. (iv) GTN's index of customers is posted free on its EBB, so a data.ferc.gov key is not needed for GTN. (v) The GTN XPress step is a "
    "hindcast (in service December 2024 [S]). (vi) The CER-against-EBB boundary reconciliation can run back to 2016 from GTN's Historical OAC.",
    ["C085, C086, C088, C090, C091, C093, C087 audits (this batch)", PUDL, f"{R}/dl_web/gtn_3q_2026q3.xbrl", f"{R}/dl_web/gtn_ioc.html", GTNH,
     PUDL + ": monthly_quantity_revenue_data_by_rate_schedule_transportation_299_duration (C000516, Oct-Dec 2025)", "E058", "E005", "E031", "E020", "E017", "E026", "E021", "E050", "E034", "E037", "E006", "E001", "E008"],
    "Executions listed under C020, C088, C089, C090 and C095; sqlite3 -readonly p.299 query for GTN Q4 2025.",
    "Of the supporting claims, C085, C086, C088 and C089 are verified; C087, C090, C091 and C093 are partially supported, and none of the corrections reverses the combined (a)+(d) direction. The "
    "corrections bear on the acceptance tests and the forecast design, which as written would be passed trivially (test 1) or scored on largely known information (forecast ledger).",
    "The (a)-versus-(d) ranking is unresolved on available evidence (P04's own null), which is why combining them is reasonable; owner values (E001: frankensim leverage) could move option (b) earlier.",
    ["P04-VOI-ranking (claimant path)", "A4-independent-PUDL-recompute", "A4-3Q-XBRL-read", "A4-live-EBB-probe"],
    "Owner reader (C019) and value weights; cost of the eTariff rate-table parser; Form 3-Q history depth.",
    "Adopt the combined spine, but rewrite acceptance test (1) around cross-schedule identities and register Q4-only or YTD-conditioned forecasts before April 2027.",
)

add("C093", "PARTIALLY_SUPPORTED",
    "Start, in M0 week 1, a throttled, append-only EBB harvester with keyed raw snapshots (pipeline, dataset, gas day, cycle, retrieved_at, sha256) after a terms-of-use review, but begin by measuring "
    "each dataset's retention and backfilling from the pipelines' own historical reports: GTN serves daily OAC and scheduled quantities by location and cycle back to at least 2016, so its pre-harvest "
    "history is not unrecoverable, and NBPL lists a Historical OAC report of untested depth. Record each dataset's measured retention depth and the harvester start date as FACTS; forward-harvest with "
    "priority what is rolling (notices, intraday cycles, gas quality, imbalances, and any pipeline with short retention). Pin PUDL to a versioned release (the nightly zip was replaced on 2026-11-27) and "
    "archive CER CSVs at each quarterly update. Northwest's 2026-08-20 resubmissions changed p.521, p.331 and notes rows but not p.520, and both vintages remain in PUDL, which supports version pinning "
    "for reproducibility rather than showing loss. The action is cheap and reversible.",
    ["C008 audit (this batch)", GTNH, f"{R}/dl_web/tce_tree.html", f"{R}/scripts/resubmission_diff.out.txt", "PUDL S3 HEAD (Last-Modified 2026-11-27T18:33:20Z)", f"E051 ({R6} L417-418)", "E049 (R6 L115)", "E058", "E005", "E065", "E102", "E103"],
    f"GTN Historical OAC probe; python3 -I {R}/scripts/resubmission_diff.py (183/182 tables identical, 13 changed per year); curl -I of the PUDL nightly.",
    "The action is supported as cheap and reversible, and its pinning and archiving parts are supported. Its stated rationale ('history before it is unrecoverable'; every day not harvested is lost for "
    "good) is false for GTN's OAC/TSQ and unmeasured elsewhere, so dominance holds for the retention-measured form, not as stated. The 'values change after the fact' evidence is real (p.521, p.331) but "
    "both vintages are preserved by FERC and PUDL.",
    "If platforms forbid automated retrieval, manual capture or future NAESB endpoints apply; GTN's legal notice shows no prohibition, other platforms unchecked.",
    ["P04-VOI-ranking", "P00-R6-reading", "A4-live-EBB-probe", "A4-PUDL-resubmission-diff"],
    "Retention of non-OAC datasets and of other platforms; rate limits.",
    "Change the M0 plan text: backfill first, measure retention, then harvest forward; drop 'unrecoverable' as a blanket FACT.",
)

add("C094", "VERIFIED",
    "Is the rates-and-contracts option's dollar reconstruction feasible? Cheapest test: for GTN Q4 2025, compute 549B MDQ × reservation rate (plus usage × commodity rate) from the statement of rates and "
    "compare it with p.299 FTS-1 total revenue (p.299 XBRL gives revenue and Dth by rate schedule — FTS-1, ITS-1, PAL — without splitting reservation from usage) and with p.313 discounted and negotiated "
    "revenue. The contract data needs no data.ferc.gov key for GTN: its index of customers (shipper, rate schedule, contract, MDQ, negotiated-rate indicator) is posted on its EBB.",
    [PUDL + ": monthly_quantity_revenue_data_by_rate_schedule_transportation_299_duration (C000516, 2025-10..12)", f"{R}/dl_web/gtn_ioc.html (https://www.tcplus.com/GTN/IndexOfCustomers)", f"{R}/dl_web/tcplus_gtn.html (Tariff/CurrEffRates link)", "E103", "E044", "E049", "E107"],
    "sqlite3 -readonly query of GTN p.299 Q4 2025 rows; fetch of the GTN Index of Customers page (column headers only; the JSON was not pulled).",
    "Pivotal: a large unexplained share confines option (d) to quantities, and it is one of the two tests that separate (a) and (d). The cheapest test is cheaper than stated (no API key) but must compare "
    "against total rate-schedule revenue rather than reservation revenue.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: examined the PUDL p.299 schema and GTN rows and the GTN EBB index-of-customers page.",
    ["P04-crux-table (claimant path)", "A4-PUDL-p299-read", "A4-live-EBB-probe"],
    "Untested; tariff rate tables need parsing; negotiated rates may dominate.",
    "Run the test in M0 week 1-2 using EBB index of customers and the currently effective rates page.",
)

add("C095", "VERIFIED",
    "Is Q1–Q3 monthly Form 2-equivalent data accessible? Answered in part: yes for the current quarter. GTN's 2026 Q3 Form 3-Q XBRL (eCollection feed, filed 27 Nov 2026) carries a p.520 gas account with "
    "year-to-date (Jan–Sep 2026) and quarterly (Jul–Sep) receipts, deliveries, fuel and LAUF, and monthly fuel and LAUF for July, August and September split by negotiated and recourse rate; monthly receipts "
    "and deliveries are not given. The feed exposes only the newest 650 filings (413 of them Form 3-Q at fetch time), so backfilling earlier quarters needs another route, which remains untested.",
    [f"{R}/dl_web/ecollection_rss.xml (https://ecollection.ferc.gov/api/rssfeed)", f"{R}/dl_web/gtn_3q_2026q3.xbrl", f"{R}/scripts/xbrl_3q_peek.out.txt", f"{R6} L192-216, L254", PUDL + ": identification_001_duration (only form2_Q4 filings)", "E103", "E044"],
    f"Fetched the eCollection RSS feed and GTN's 2026 Q3 Form 3-Q XBRL; python3 -I {R}/scripts/xbrl_3q_peek.py -> {R}/scripts/xbrl_3q_peek.out.txt.",
    "The cheapest test named in the claim was run and resolves the question for the current quarter: the forecast ledger can resolve quarterly (and monthly for fuel and LAUF), not only annually and Q4. "
    "Historical 3-Q depth is the remaining open part.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: one filer and one quarter examined; other filers' 3-Q may differ in completeness.",
    ["P04-crux-table (claimant path)", "A4-3Q-XBRL-read"],
    "Older quarters' accessibility and other filers' completeness.",
    "Plan a 3-Q harvester polling the feed; register forecasts by quarter; note that YTD data reduces the information content of annual forecasts (C092).",
)

add("C096", "VERIFIED",
    "Can the hydraulics option (b) be parameterised from public data? Partly answerable: Form 2 p.514 carries line length only (columns verified), but segment-level public sources exist, e.g. PHMSA's "
    "special-permit request notice for GTN (FR 2025-21901, 2025-12-04) lists Mainline A segments in Boundary and Kootenai Counties, Idaho, as 36-inch pipe installed in 1961 with a current MAOP of 911 psig. "
    "Whether the full mainline (A, B and C lines and loops), wall thickness and compressor maps can be assembled from certificate volumes and such notices is untested.",
    [PUDL + ": transmission_lines_514_duration, transmission_lines_514_instant (column lists)", f"{R}/dl_web/fr_2025-21901.json/.txt (L109-130)", f"{R}/dl_web/fr_2021-27787.json/.txt (GTN A-Line MAOP restoration notice, no figures)", f"{R}/dl_web/gtnxp_order_aglaw.txt (no diameter or MAOP text)", "E109", "E050", "E053"],
    "sqlite3 -readonly PRAGMA table_info on the p.514 tables; Federal Register API fetches; grep of the XPress order text; one web search.",
    "Pivotal for the hydraulic twin's credibility. A bounded check finds partial public parameters, so the answer is not simply 'absent'; the cheapest next step is to read the public volumes of the "
    "GTN XPress final EIS (FERC/EIS-0321F) and PHMSA special-permit dockets for line-by-line diameter and MAOP.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond the partial answer: a 2025 PHMSA warning letter on GTN MAOP records was seen in search results only and not opened.",
    ["P04-crux-table (claimant path)", "A4-FR-and-PUDL-check"],
    "Coverage of public parameters over the whole system is unknown; CEII may withhold drawings.",
    "Keep option (b) at M2–M3, but the parameter search is cheaper and more promising than 'absent' implies.",
)

assert len(recs) == 20, len(recs)
with open(OUT, "w", encoding="utf-8") as f:
    for r in recs:
        f.write(json.dumps(r, ensure_ascii=False) + "\n")
print("wrote", len(recs), "records to", OUT)
