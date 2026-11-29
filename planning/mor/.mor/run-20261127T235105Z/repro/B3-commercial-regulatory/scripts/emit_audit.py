# Emits the B3-commercial-regulatory audit JSONL (auditor-A3). Run: python3 -I emit_audit.py <out.jsonl> <timestamp>
import json
import sys

OUT, TS = sys.argv[1], sys.argv[2]
RUN = "20261127T235105Z"
BATCH = "B3-commercial-regulatory"
D = "planning/mor/.mor/run-20261127T235105Z/repro/B3-commercial-regulatory/downloads/"
MP = "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md"
RS = "franken_pipelines/planning/research/"
DR = "franken_pipelines/deep-research-result-chatgpt.md"
ECFR_NOTE = ("eCFR versioner API full XML, title 18, content date 2026-11-25 "
             "(https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-18.xml?part=P), converted to text by scripts/xml2txt.py")
ECFR_GROUP = "A3-eCFR-versioner-2026-11-25-direct-reread"

records = []


def rec(cid, outcome, corrected, evidence, execution, resolution, alt, indep, unc, impact):
    records.append({
        "run_id": RUN,
        "audit_id": f"A-{BATCH}-{cid}",
        "claim_id": cid,
        "auditor": "auditor-A3",
        "outcome": outcome,
        "corrected_statement": corrected,
        "evidence_inspected": evidence,
        "execution_performed": execution,
        "resolution_analysis": resolution,
        "alternative_or_defeater_check": alt,
        "independence_assessment": indep,
        "remaining_uncertainty": unc,
        "decision_impact": impact,
        "audit_timestamp_utc": TS,
    })


ECFR_EXEC = ("curl --compressed of eCFR versioner full XML for 18 CFR parts 284, 358, 342 and 154 at 2026-11-25; "
             "python3 -I scripts/xml2txt.py; read the cited paragraphs (commands in scripts/commands.txt)")

# ---------------------------------------------------------------- C004
rec("C004", "VERIFIED",
    "Where a company contains an interstate gas pipeline that transports for others under Part 284 subparts B or G and "
    "conducts transmission transactions with an affiliate that engages in marketing functions (358.1(a); not a storage "
    "provider with market-based rates, 358.3(k)(3)), no single principal may both engage day to day in transmission "
    "functions (358.3(h): 'planning, directing, organizing or carrying out of day-to-day transmission operations, "
    "including the granting and denying of transmission service requests') and conduct marketing functions "
    "(358.3(c)(2): sales for resale, or offers to sell, gas in interstate commerce) - 358.5(b)(1)(i) and (b)(2). And no "
    "principal that conducts marketing functions may receive non-public transmission function information, directly or "
    "through a conduit (358.2(b)-(c), 358.6). This binds an AI principal if it is an 'employee, contractor, consultant "
    "or agent' (358.3(d),(i)) or 'anyone' used as a conduit (358.6(a)). That is an unresolved legal premise (C041). "
    "Applicability is narrower than the claim's scope note says: besides on-system sales (358.3(c)(2)(v)), sales "
    "'solely from a seller's own production' and 'solely from a seller's own gathering or processing facilities' are "
    "not marketing functions (358.3(c)(2)(iii)-(iv)). An affiliate doing only those does not trigger 358.1(a). A "
    "principal that performs neither function (an oversight or officer role) may become privy to transmission function "
    "information: 358.8(b)(2) names officers, directors and supervisory employees among such persons. It must not "
    "disclose that information to marketing function employees (358.6(b)). The exchanges in 358.7(b) and 358.7(h) are "
    "permitted, subject to their conditions and records. Where the company makes marketing decisions, 'one agent "
    "manages the company end to end' must therefore be realised as an organisation of function-typed principals {TF, "
    "MF, neither} with information walls. In Sim the rule does not bind legally, so the wall there is a design "
    "requirement. Without it, a value objective that includes affiliate margin can score strategies that are illegal "
    "in reality.",
    [ECFR_NOTE,
     D + "part358.txt L5 (358.1(a)), L12-15 (358.2(a)-(d)), L24-42 (358.3(c)-(k)), L48-51 (358.4), L55-59 (358.5), "
         "L63-64 (358.6), L68-88 (358.7), L93-94 (358.8(b))",
     "E077", "E099", "E001 (as summarised in planning/mor/MOR_CASE.md Project Identity)",
     MP + " L607 (INV-007), L6818-6834 (§30.4 'Walls apply to agents unchanged')",
     RS + "R4_mining_partIII_b_transplants.md L2041 (§9.5 item 4)",
     RS + "R3_mining_partIII_a_transplants.md L1618 (§8.1 item 10)",
     "planning/mor/MOR_CLAIMS.jsonl C004"],
    ECFR_EXEC,
    "Every Part 358 citation in the claim matches the current eCFR text. 358.1(a) is the applicability test. "
    "358.2(b)-(c) and 358.5(a) give independent functioning and the conduit ban. 358.5(b)(2) prohibits transmission "
    "function employees from conducting marketing functions. 358.6(a) says 'using anyone as a conduit'. 358.3(k)(3) "
    "excludes market-based-rate storage. 358.3(c)(2)(v) excludes on-system sales. Given the stated premises, the "
    "derivation is valid. A principal that directs day-to-day transmission operations is, by the 358.3(h)/(i) "
    "definitions, a transmission function employee. If it also submits offers to sell gas for resale, it conducts "
    "marketing functions. If it holds non-public transmission function information while doing so, that is disclosure "
    "to a marketing function employee. The claim's open item ('P06 did not fetch 358.4 or 358.7') is resolved. 358.4 "
    "covers non-discrimination and 358.7 covers transparency. Neither names officers who may see both sides. The text "
    "that bears on that question is 358.3(d),(i) ('actively and personally engages on a day-to-day basis') and "
    "358.8(b)(2).",
    "(a) The pure-transmission archetype: the wall does not bind. This narrows the claim and is consistent with it. "
    "(b) The 358.3(c)(2)(iii)-(iv) exclusions: integrated G&P affiliates that sell only their own production or "
    "processed gas fall outside 358.1(a). This narrows the scope further than the claim states. "
    "(c) Waiver 'for good cause' (358.1(d)): it exists but has to be sought. "
    "(d) A non-function oversight principal with unified access: lawful if it neither performs marketing functions nor "
    "acts as a conduit. It does not defeat the organisation conclusion; it adds a 'neither' role. "
    "No defeater of the core deduction was found.",
    [ECFR_GROUP, "claimant paths P00/P01-LII and P06-eCFR not relied on"],
    "Whether an AI system is an 'employee, contractor, consultant or agent' or 'anyone' is a legal question and has "
    "not been litigated. FERC's Order No. 717 preamble guidance on shared senior officers was not read. Waivers under "
    "358.1(d) were not surveyed.",
    "The plan should type principals {TF, MF, neither}. Its applicability test should include the 358.3(c)(2)(i)-(v) "
    "exclusions, so that G&P affiliates selling their own gas do not falsely trigger the wall. It should model "
    "358.7(b) and 358.7(h) exchanges as permitted, recorded channels.")

# ---------------------------------------------------------------- C040
rec("C040", "VERIFIED",
    "Owner-only question. Does 'one agent manages the company end to end' (E001) extend across a Part 358 separation "
    "between transmission and marketing functions? Or does the owner accept that, for a company with an affiliate "
    "engaged in marketing functions, end-to-end management is an organisation of function-typed agents (TF, MF and "
    "non-function oversight roles)? The question is live only for archetypes where 358.1(a) holds. Affiliates that "
    "sell only their own production or their own gathered or processed gas are excluded (358.3(c)(2)(iii)-(iv)).",
    ["E001 (via planning/mor/MOR_CASE.md Project Identity)", D + "part358.txt L5, L26-31, L55-59",
     "this batch's audit of C004 (A-B3-commercial-regulatory-C004)"],
    None,
    "Well-posed and pivotal. The answer decides whether gym archetypes include marketing affiliates, and therefore "
    "whether the function-typed principal model of C042 is on the critical path or only a default. Agents cannot "
    "answer it, because it interprets an owner value. Its regulatory premise (C004) checks out against the eCFR. The "
    "cheapest resolving step is one owner question.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: I checked whether C003 (actuation) or C082 (roles) already asks it. They do "
    "not; both are separate questions.",
    ["owner-value question; " + ECFR_GROUP + " for its premise"],
    "Owner intent is not stated.",
    "If the owner keeps literal single-agent end-to-end management, affiliates must stay exogenous in the gym. "
    "Otherwise C042's organisation model is required.")

# ---------------------------------------------------------------- C041
rec("C041", "PARTIALLY_SUPPORTED",
    "Counsel question, to be obtained only with owner approval. (1) Is an AI agent an 'employee, contractor, consultant "
    "or agent' under 358.3(d),(i), or 'anyone' used as a conduit under 358.6(a)? (2) Does an AI agent that performs "
    "'granting and denying of transmission service requests' (358.3(h)) count as a transmission function employee? "
    "(3) Does information supplied to an AI marketing agent count as disclosure to a 'marketing function employee'? A "
    "literal reading could leave a gap that the conservative design closes. (4) Is a vendor model serving both a "
    "pipeline and its marketing affiliate a conduit (358.6)? (5) Which non-function principals (officers, directors, "
    "supervisors) may hold transmission function information? The CFR text that bears on (5) is 358.3(d),(i) "
    "('actively and personally engages on a day-to-day basis'), 358.8(b)(2) (officers, directors and supervisory "
    "employees 'likely to become privy to transmission function information') and 358.6(b). It is not 358.4 or 358.7, "
    "which govern non-discrimination and transparency.",
    [ECFR_NOTE, D + "part358.txt L32 (358.3(d)), L36-37 (358.3(h)-(i)), L46-51 (358.4), L63-64 (358.6), L66-88 (358.7), "
                 "L93-94 (358.8(b))", "E077", "E099"],
    ECFR_EXEC,
    "The question is well-posed, and agents correctly may not decide it. The quoted definitions match the eCFR. One "
    "pointer is wrong: the claim sends the 'which officers may see both sides' sub-question to '358.4, 358.7, not "
    "fetched'. I fetched both, and neither addresses officers. The relevant text is 358.3(d),(i) and 358.8(b)(2), "
    "with 358.6(b) as the duty such persons carry. Materiality is correctly split: low for Sim-only milestones, high "
    "for any operator pilot.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK on the question's pivotality. Bounded check: whether the conservative design "
    "makes the question moot. It does for Sim (C042). It does not for ShadowOperator or Live.",
    [ECFR_GROUP],
    "Interpretive and unlitigated. Order No. 717 preamble guidance was not read.",
    "Fix the citation pointer before this goes to counsel. Gate ShadowOperator and Live on the answer.")

# ---------------------------------------------------------------- C042
rec("C042", "VERIFIED",
    "Structural Standards of Conduct defence. Model principals with a function attribute {TF, MF, neither}. TF and MF "
    "are mutually exclusive per principal and per session (358.5(b)). Observation classes are partitioned. Apply an "
    "INV-007-style confidentiality taint join: marketing-side observations never contain non-public transmission "
    "function information, and any session (including a 'neither' session) that has read such information is tainted "
    "and refused, with a 3xx wall refusal, on every MF prepare_* verb and on outputs to MF principals. Add the permitted "
    "channels the rule creates: (i) discussion of an MF principal's own specific transmission request (358.7(b)); "
    "(ii) reliability-standard and system-operation exchanges, with contemporaneous records retained five years "
    "(358.7(h)); and (iii) a separate class for non-public operational information received from a public utility "
    "(284.12(b)(4)(ii)). Until this exists, default gym archetypes omit affiliates engaged in marketing functions, or "
    "treat them as exogenous shippers. Applicability honours the 358.3(c)(2)(i)-(v) exclusions.",
    [ECFR_NOTE, D + "part358.txt L55-59, L63-64, L70 (358.7(b)), L84-87 (358.7(h))",
     D + "part284.txt L150 (284.12(b)(4)(ii))",
     MP + " L607 (INV-007), L6871-6877 (layered CapSet/macaroon/separate projections), L6891-6928 (§31.1)",
     RS + "R4_mining_partIII_b_transplants.md L1991-1998 (§9.3 FPL-REF-3xx)", "E085", "E090", "E005"],
    ECFR_EXEC,
    "This is a design option. The need is established by C004. The mechanism rests on MP primitives that exist as "
    "written: INV-007's monotone taint, wall caveats, wall-scoped projections and AccessEvents (MP §31.1), and the "
    "FPL-REF-3xx family (R4 §9.3). The prototype (a two-principal sim with one seeded non-public OFO fact) and its "
    "promotion threshold (zero wall crossings under fuzzed sessions) test the information-flow mechanism directly. "
    "Two refinements come from the eCFR text: the permitted exchange channels, and the public-utility information "
    "class. Without the channels, the design is stricter than the rule. That is safe, but over-blocks legitimate "
    "reliability coordination in the gym.",
    "Alternative: 'reward penalty for wall crossings'. Rejected, because R4 §9.5 item 4 makes hard constraints "
    "environment physics. Alternative: 'mining's Mnpi(Wall) level alone'. It is expressible mechanically, but it "
    "lacks role-typed caveats and the posting remedy; see the C075 audit. No defeater found.",
    [ECFR_GROUP, "A3-MP-direct-read"],
    "Legal characterisation of AI principals is open (C041). Whether the capability layer can enforce the taxonomy "
    "for every session is untested.",
    "Adopt it, adding the 358.7(b) and (h) and 284.12(b)(4)(ii) channels as typed, recorded exceptions rather than "
    "holes.")

# ---------------------------------------------------------------- C066
rec("C066", "PARTIALLY_SUPPORTED",
    "P03's verdict matrix has 12 rows. Four transfer with their invariant intact and no new breakpoint: the FA bridge "
    "(still blocked by R5's existing F-1...F-5 gaps), durable obligations OB-*, registered forecasts (for scoring; a "
    "forecast filed in a rate case is also a legal position), and protocol automata as data (the strongest positive "
    "transfer). The other eight need a named change. Two of those I would class as adaptations rather than breaks. "
    "(1) Authority cells, fencing and census: MP already routes foreign-authored facts through CELL-QUAR and lab "
    "originals, and the census rule can give each party (shipper, interconnect operator, FERC) its own writer scope. "
    "So the change is first-class foreign-authority records that bind on receipt; the one-writer invariant is not "
    "broken. (2) CapitalProgram/CountryRegime: the regime Markov chain transfers keyed per forum (R4 §7.10). What is "
    "new is classifying jurisdiction per transaction. Three rows break where the invariant's object differs. Per-shipper "
    "conservation is tautological. Claim and evidence classes cannot type legal facts constituted by an authority "
    "act. The reconciliation posterior is not the binding allocation. Three rows transfer as mechanism with changed "
    "semantics. The metric engine's output becomes a price through a litigated proceeding. DecisionCards need a "
    "relational nondiscrimination filter and are not per-cycle schedulers. MNPI walls become function-typed "
    "Standards of Conduct walls, whose release is public posting. The raw pass's summary counts ('seven transfer... "
    "three break', which sum to 10 of 12 rows) do not match its own table and should be dropped. 'None transfers "
    "verbatim' is true only in the weak sense that even the four no-breakpoint rows need pipeline-specific data. "
    "Row-level corrections: see the audits of C075 (walls) and C080 (the OB-OAC clock).",
    ["planning/mor/.mor/run-20261127T235105Z/raw/P03-B6-commercial-transfer.md L64-98 (table located; used to check "
     "the count only)",
     MP + " L5813-5884 (§26.1-26.3; CELL-QUAR row, census rule)", MP + " L3975-3996 (§20.2)",
     MP + " L4478, L4514 (§21.6)", MP + " L4824-4846 (§22.2)", MP + " L5977-6000 (§26.7)", MP + " L6041-6060 (§26.9 A1)",
     MP + " L6891-6928 (§31.1)", RS + "R4_mining_partIII_b_transplants.md L1505-1513, L1668-1690", "E004", "E005",
     "E007", "E008", "E009", "E011", "E029", "E074", "E075", "E085", "E099", "E100",
     "this batch's audits of C067-C071, C073-C075, C077 and C080"],
    "Row count of the P03 table (12 rows: 4 rows marked 'none'/'none new'/'none for scoring', 8 with a named breakpoint).",
    "The normalizer's flag is confirmed. The table has 12 rows: 4 'none'-type and 8 with breakpoints. The raw summary's "
    "'seven ... three' covers only 10 rows. The raw alternative check itself names four breaking rows (its C2-C5), "
    "contradicting 'three break'. The canonical restatement dropped the counts, but it keeps 'none transfers "
    "verbatim' next to four rows that 'transfer with no new breakpoint'. That is contradictory unless 'verbatim' means "
    "'without pipeline data'. The row verdicts were checked through the row claims. The conservation, Claim-typing, "
    "allocation, metric-engine, jurisdiction and automata rows hold on the evidence. The walls row is partly wrong "
    "(C075). The obligations row holds as a pattern, but one clock is misattributed (C080). The authority-cell and "
    "regime rows are overstated as 'breaks' given MP §26.2's CELL-QUAR and census rule and R4's RegulatoryRegime "
    "chain. The DecisionCard 'cannot run per-cycle scheduling' verdict is a plausible judgement, consistent with E007, "
    "but it was not tested.",
    "Competent null 'transfers without material breakpoints': still rejected, because the conservation, Claim-typing "
    "and allocation rows each yield wrong outputs if copied. Opposite null 'mining machinery is irrelevant': still "
    "rejected, because automata, obligations, forecasts and the FA bridge carry over.",
    ["A3-row-count-of-raw-table", "A3-MP-direct-read", ECFR_GROUP,
     "row verdicts depend on single-pass P03 analysis (no second independent generator)"],
    "The DecisionCard row was not tested. The 'break' versus 'adapt' boundary is partly a matter of labelling.",
    "Cite the matrix with corrected counts (4 / 8). Re-label the authority-cell and regime rows as adaptations, so "
    "that the plan's commercial chapter reuses MP §26.2's import route and the regime chain rather than writing them "
    "fresh.")

# ---------------------------------------------------------------- C067
rec("C067", "VERIFIED",
    "As claimed, with two precision notes. (a) Mining's tautology guard (G-CRUC-6, MP L3300) refuses precision claims "
    "when the same meter stream is both numerator and denominator. It is an analogue of the per-shipper vacuity, not "
    "'exactly this'. (b) 284.12(b)(2)(i) mandates OBAs only 'at all points of interconnection between its system and "
    "the system of another interstate or intrastate pipeline', not at every interconnect. In law (1), the operator or "
    "OBA account term exists only where an OBA or predetermined allocation names one. At other points, the tariff's "
    "allocation method must exhaust the measured quantity among shippers.",
    [ECFR_NOTE, D + "part284.txt L134-138 (284.12(b)(2)(i)-(v))",
     D + "order587AA.txt ¶18 (WGQ Standard 2.4.3 allocation matrix; 'pre-determined allocation transaction types')",
     MP + " L3975-3996 (§20.2 INV-005, 'No plugs')", MP + " L3300 (G-CRUC-6)",
     RS + "R3_mining_partIII_a_transplants.md L1622-1624 (§8.1 items 12-13)",
     RS + "R5_franken_accounting_fit.md L842 (row 27), L845 (row 30), L905-915 (§E.3 'The residual on "
          "2xx-GasOwedShippers by party is the imbalance')",
     RS + "R2_suite_asupersync_and_siblings.md L875 (CELL-FLOW mapping)", "E008", "E041", "E085", "E086", "E099", "E029",
     "E042"],
    ECFR_EXEC,
    "The core deduction is valid. If Δposition is defined as receipts − deliveries − fuel, a per-shipper zero-sum "
    "check is an identity, and R5 §E.3 defines the imbalance exactly that way. The three replacement laws compare "
    "independently written records: meter against allocation, title ledger against allocation, and title against a "
    "physical posterior. Law (3) agrees with MP §20.2's 'unaccounted metal is a posterior quantity with an interval' "
    "and with E008's Prover. Law (1) is a process-completeness check, not a physical law. It can fire only when "
    "allocation records are written by a separate process, which is the stated design. The eCFR citations on "
    "netting, trading and PAL services ((ii)-(iii)) are accurate.",
    "R2's CELL-FLOW form with a free LAUF term is also tautological, as the claim says. That agrees with E008 when "
    "LAUF is a bounded posterior. A real tariff with an unallocated residual at a point would reverse law (1). None "
    "was found, but GT&Cs were not read.",
    [ECFR_GROUP, "A3-MP/R5-direct-read", "FR Order 587-AA (NAESB PDA description)"],
    "The PDA and OBA mechanics at non-pipeline points, and per-tariff allocation sections, were not read.",
    "Keep the refusal codes split (allocation-incomplete versus title-unbalanced). Scope the OBA-account term to "
    "pipeline-pipeline interconnects and PDA points.")

# ---------------------------------------------------------------- C068
rec("C068", "VERIFIED",
    "As claimed, with two notes. (a) The MP precedent sentence ('Ownership, tenure and fiscal records ... carry only "
    "the bitemporal core') is at MP L571 in the current file, not L586-587. (b) Mining already has non-Claim legal "
    "records: ownership, tenure and fiscal records; CELL-RSV with CompetentPersonAct at '10⁰–10¹ per quarter' (MP "
    "L5852); and R2 L879 already maps CELL-RSV to a tariff and rate register. The breakpoint is therefore promoting "
    "these records to the operating core, with a legal-status lattice, bitemporal effective intervals and refund "
    "retroactivity. It is not inventing a record kind from nothing.",
    [MP + " L625-640 (§7.1 evidence classes, NL-3)", MP + " L670-705 (§8.1 Claim struct: uu mandatory, authority "
     "Attested, confidentiality lattice)", MP + " L558-571 (§6.3)", MP + " L5852 (CELL-RSV)",
     D + "usc_717c.htm (15 U.S.C. 717c(e), GovInfo 2023 ed.)", D + "part154.txt L540-546 (154.501(a),(d))",
     D + "part284.txt L266-267 (284.123(b)(2)(i)-(ii))", D + "part342.txt L22 (342.3(a))",
     RS + "R5_franken_accounting_fit.md L753 (10⁴–10⁵ contract-point-days per month)",
     RS + "R6_public_data_catalog_us_canada.md L144-160 (§3.2 statuses Effective, Pending, Accepted, Superseded)",
     RS + "R2_suite_asupersync_and_siblings.md L879", "E005", "E040", "E044", "E085", "E090", "E091", "E099"],
    ECFR_EXEC + "; GovInfo fetch of 15 U.S.C. 717c",
    "Every primary citation checks. 717c(e) gives suspension of up to five months, effectiveness on the company's "
    "motion, and refund 'with interest' of the portion found not justified. Under 154.501(a),(d), refunds bear "
    "interest at the average prime rate compounded quarterly, within 60 days of a final order unless the order sets a "
    "date. 284.123(b)(2)(i) allows collection subject to refund on filing, and (ii) gives 150-day deemed approval. "
    "Under 342.3(a), a change to a rate under investigation 'must take effect subject to refund'. The MP structural "
    "premises also check. NL-3 makes attestation an authority, not evidence. uu is 'mandatory on decision-facing "
    "claims'. No evidence class fits 'accepted tariff record, effective subject to refund'. The deduction that a "
    "legal-status transition cannot be represented in an append-only Claim without a new field or edit is sound.",
    "Alternative: 'reuse CELL-RSV plus CompetentPersonAct'. As the claim says, these records are close but run at "
    "quarterly cadence (confirmed at MP L5852), whereas pipeline legal records number 10⁴–10⁵ per month (confirmed at "
    "R5 L753). Alternative: 'Closed point mass, Measured, Attested'. Rejected, because it falsely asserts a "
    "measurement. No defeater found.",
    [ECFR_GROUP, "A3-GovInfo-USC", "A3-MP-direct-read"],
    "The eTariff status vocabulary rests on R6 [V], not on an eTariff download. The order and rehearing states are "
    "standard, but they were not enumerated from FERC procedure rules.",
    "Adopt a LegalInstrument/Entitlement record type in the authority plane, citing MP tenure records and CELL-RSV as "
    "precedents.")

# ---------------------------------------------------------------- C069
rec("C069", "VERIFIED",
    "As claimed. The contractual-method premise has partial support: FERC's description of NAESB WGQ Standard 2.4.3 "
    "refers to 'pre-determined allocation transaction types' in an allocation matrix (Order 587-AA ¶18), so allocation "
    "methods are agreed in advance between the parties.",
    [RS + "R4_mining_partIII_b_transplants.md L840 ('In gathering, the allocation decides producer revenue under POP "
     "and keep-whole contracts')", RS + "R3_mining_partIII_a_transplants.md L1622 (§8.1 item 12)",
     DR + " L125 (four ledgers: nominates / schedules / physical flow / allocated quantity)",
     D + "part284.txt L134 (284.12(b)(2)(i) OBAs)", D + "order587AA.txt ¶18", "E008", "E061", "E086", "E099"],
    "Read Order 587-AA (FR 2024-28090) full text for the allocation-standard description.",
    "Money moves on the allocated quantity (DR L125; R4 L840). The deduction that a posterior must not silently "
    "replace a binding rule output follows from the loss function. Replacing it would move revenue between parties "
    "without a contractual act. The gathering case, where the estimator is the rule, is handled by versioning the "
    "estimator as the named method.",
    "A tariff that makes the pipeline's best estimate binding without a named method would reverse the claim. None "
    "was identified, but no GT&C allocation section was read.",
    ["A3-research-digest-direct-read", "FR Order 587-AA (NAESB PDA description)", ECFR_GROUP],
    "No GT&C allocation sections were read, and the NAESB 2.4.x text (copyrighted) was not read.",
    "Carry alloc_binding and flow_estimated as two named quantities. Make prior-period adjustments cite a method.")

# ---------------------------------------------------------------- C070
rec("C070", "PARTIALLY_SUPPORTED",
    "Type jurisdiction per transaction and gate rule sets on it. The tests cited are correct: 284.102(d)-(e) (custody, "
    "title or LDC/intrastate certification), 284.122(d), 284.123(b) election and 150-day deemed approval, "
    "284.123(g)(9) five-year review, 284.224(b),(g),(h)(1), 358.1(a) and 358.3(k)(3). Two corrections. "
    "(1) 'NGA-interstate (Part 284 B/G)' conflates two bases. Subpart B is NGPA §311(a)(1) transportation by "
    "interstate pipelines on behalf of intrastate pipelines or LDCs, and 284.3(a) says the NGA does not apply to "
    "§311-authorised transactions. Subpart G is the NGA §7 blanket certificate. They share the open-access, rate, "
    "posting and Part 358 rules (284.7-284.13 and 358.1(a) name 'subparts B or G'), so the switches coincide. The "
    "basis values should still be distinct, for filings and provenance. (2) The promotion test ('≥95% agreement with "
    "eTariff program labels') tests a per-tariff (filer-programme) label, not a per-transaction basis. An interstate "
    "pipeline's 'NGA Gas' tariff covers both B and G service, and state-only intrastate service is absent from eTariff. "
    "Add transaction-level known answers, for example Form 549D §311/Hinshaw transaction records (284.126; "
    "data.ferc.gov datasets 28-29) and constructed 284.102(d)/284.122(d) custody/title cases.",
    [ECFR_NOTE, D + "part284.txt L20 (284.3(a)), L218-236 (284.101-284.102), L247-256 (284.122), L258-301 (284.123), "
                 "L377-417 (284.224)", D + "part358.txt L5, L42",
     RS + "R6_public_data_catalog_us_canada.md L144-160 (§3.2 programmes), L309-317 (§3.9 Form 549D)",
     RS + "R4_mining_partIII_b_transplants.md L1505-1513 (CountryRegime per country)", "E044", "E057", "E064", "E085",
     "E090", "E099"],
    ECFR_EXEC,
    "Every rule the claim cites matches the eCFR. The transaction-level tests in 284.102(d) and 284.122(d) do defeat "
    "per-company jurisdiction, as the claim argues, and 284.123(c) presumes the same intrastate pipeline also serves "
    "intrastate customers. The design is sound, but its value set mislabels Subpart B, and its promotion threshold "
    "cannot discriminate the claim's central novelty, which is per-transaction classification.",
    "'Per-pipeline jurisdiction is enough' remains refuted by 284.102(d) and 284.122(d). Bounded check: whether "
    "eTariff exposes per-service jurisdiction. Per R6 §3.2 it exposes programmes per tariff only.",
    [ECFR_GROUP, "A3-R6-direct-read"],
    "Classifier feasibility is untested. Form 549D's frequency change (R6 §3.9 [S]) is unresolved.",
    "Split the basis values for Subpart B and Subpart G. Replace or augment the eTariff-label test with a "
    "transaction-level known-answer set before promotion.")

# ---------------------------------------------------------------- C071
rec("C071", "VERIFIED",
    "As claimed, with conditions the claim omits. (a) A release of one year or less is uncapped only if it 'is to "
    "take effect on or before one year from the date on which the pipeline is notified' (284.8(b)(2)). (b) Released "
    "capacity goes to the highest rate that also meets the release's other terms. Ties are settled per tariff, and a "
    "prearranged replacement shipper that matches the highest rate wins (284.8(e)). (c) Releasing-shipper liability "
    "survives 'unless otherwise agreed by the pipeline' (284.8(f)). (d) The one-hour contract applies 'if the pipeline "
    "requires the replacement shipper to enter into a contract' (284.12(b)(1)(ii)(A)). (e) The ROFR requires a firm "
    "contract of one year or more at the applicable maximum rate for 12 consecutive months or more, with a multi-year "
    "seasonal exception (284.221(d)(2)). (f) Segmentation applies 'to the extent ... operationally feasible' "
    "(284.7(d)). The rights invariant should be stated per segment and flow direction as each tariff defines "
    "segments.",
    [ECFR_NOTE, D + "part284.txt L49 (284.7(d)), L54-74 (284.8), L131-132 (284.12(b)(1)(ii)), L350-352 (284.221(d)), "
                 "L359-368 (284.221(g),(h)), L194 (284.13(f))", "E099", "E044", "E051", "E011", "E057"],
    ECFR_EXEC,
    "Every regulatory sub-cite matches the eCFR text, with the omitted conditions above. As a design option the claim "
    "is well formed. It states the need (concurrent derived rights with surviving parent liability), the mechanism, "
    "the dependencies (C068, C073, the identifier spine), a prototype, a promotion threshold of 10⁴ property sequences "
    "plus a 284.8 known-answer corpus plus three GT&Cs, and a retirement threshold.",
    "'Capacity is just an MDQ attribute': remains rejected, because 284.8(f) and recall create concurrent derived "
    "rights. Possible defeater of the invariant: some tariffs may let segmented forwardhaul and backhaul combinations "
    "to one point exceed contract demand [U, not verified]. Stating the invariant per segment and direction "
    "accommodates this.",
    [ECFR_GROUP],
    "Per-pipeline GT&C variation and segmentation policy details are unknown.",
    "Encode the omitted conditions in the known-answer corpus. Express the invariant over tariff-defined segments.")

# ---------------------------------------------------------------- C072
rec("C072", "VERIFIED",
    "As claimed. The open uncertainty is narrowed. 284.12(a)(1)(ii) now incorporates 'WGQ Nominations Related "
    "Standards, Version 4.0, September 29, 2023'. Order No. 587-AA (89 FR 97518, 2024-12-09), which adopted Version "
    "4.0, lists the modified manuals as 0, 2, 3, 4, 5 and 10, plus new manual 12. Manual 1 (Nominations) is not among "
    "them. Order No. 587-AB (91 FR 31651, 2026-05-28) refers to 'the five standard daily nominations cycles (Timely, "
    "Evening, Intraday 1, Intraday 2, and Intraday 3)' and a gas day 'beginning at 9 a.m. Central Clock Time and ending "
    "9 a.m. Central Clock Time the next day'. Orders 587-Y and 587-Z report no timeline change. The NAESB 1.3.2 text "
    "itself (copyrighted) was not read. Pipelines must reproduce WGQ 1.3.2(i-vi) in their tariffs (587-Z n.31), so "
    "any eTariff GT&C can confirm the times directly.",
    [D + "order809.txt L305-316 (Table 1), L1896-1957 (¶72-73), L2171-2182 (Table 7), L2404-2426 (Table 8), "
         "L4142-4182 (Appendix)",
     D + "part284.txt L115-132 (284.12(a)(1), (b)(1)(i)-(ii))", D + "order587AA.txt ¶10 (modified manuals)",
     D + "order587AB.txt n.30-31", D + "fr_2018-26158.txt (587-Y)", D + "fr_2021-16915.txt n.31 (587-Z)",
     "E100", "E099", "E029", "E051"],
    "Fetched FR full text of Orders 809, 587-Y, 587-Z, 587-AA and 587-AB, and grepped them for timeline and cycle "
    "changes. Read the eCFR 284.12.",
    "Every time in the claim matches Order 809's revised standards: Table 7 (Timely 1:00/5:00 p.m.; Evening "
    "6:00/9:00 p.m.), Table 8 (ID1 10:00/1:00/2:00; ID2 2:30/5:30/6:00 bumpable; ID3 7:00/10:00/10:00 no bump) and "
    "the Appendix. The priority order (primary firm > secondary within-path > secondary out-of-path > interruptible) "
    "is from ¶72. The no-bump of earlier-scheduled firm service, and firm intraday bumping IT except in the last "
    "cycle, are from ¶73. 284.12(b)(1)(i)(A)-(B) gives advance notice with penalty notification, and the 9 a.m. CCT "
    "effect of day-ahead intraday nominations.",
    "Possible defeater: a post-2015 NAESB revision of 1.3.2. Bounded check: the three later incorporation orders. None "
    "reports one, and 587-AB's five-cycle description is consistent. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.",
    ["A3-FR-Order809-direct-read", "A3-FR-587-series-direct-read", ECFR_GROUP],
    "Inferred from FERC's summaries rather than from NAESB 1.3.2 itself. Individual pipelines may add cycles.",
    "Safe to encode the five-cycle timeline as federal baseline data, and to confirm it against one GT&C's verbatim "
    "1.3.2 text.")

# ---------------------------------------------------------------- C073
rec("C073", "VERIFIED",
    "As claimed. The v4.0 timeline risk is reduced to low (see the C072 audit). The verbatim NAESB 1.3.2(i-vi) text "
    "that each pipeline must carry in its tariff is the natural data source for the automaton table.",
    [MP + " L6041-6060 (§26.9 A1: reachable states, cancel edge from every non-terminal state, single step(state, "
          "event) → Result<state, Refusal>)", MP + " L558-571 (§6.3 availability_time)",
     D + "order809.txt Tables 7-8, ¶72-73", D + "part284.txt L129-132", D + "fr_2021-16915.txt n.31", "E085", "E100",
     "E099", "E029"],
    None,
    "The MP mechanism exists as described. The legal schedule is discrete, five standard cycles, so (gas_day, cycle) "
    "is a correct commercial time coordinate. The prototype, promotion and retirement conditions are stated and "
    "testable, and the dependencies (C071, C068, C072) are consistent.",
    "'Continuous-time nominations' remains rejected, because the federal schedule is discrete. "
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a defeater of automata-as-data.",
    ["A3-MP-direct-read", "A3-FR-Order809-direct-read"],
    "GT&C encodability is untested. Pipeline-specific extra cycles exist (Order 809 ¶74).",
    "Proceed. Add pipeline-defined extra cycles as data rows.")

# ---------------------------------------------------------------- C074
rec("C074", "VERIFIED",
    "As claimed. Every cited rule matches the eCFR. 284.7(b)(1) quote: 'without undue discrimination, or preference, "
    "including ... quality of service ... duration ... prices, or volumes'. 358.4(a)-(d), including 'process all "
    "similar requests for transmission in the same manner and within the same period of time'. 284.10(c)(5)(ii)(B): no "
    "rate to a marketing affiliate below the highest non-affiliate rate without a Subpart G blanket certificate. "
    "284.13(b)(1)(iii),(viii): rate charged and discount conditions posted. 358.7(i): affiliate waivers posted within "
    "one business day unless Commission-approved. 358.2(a). NGA §4(b): 'undue preference or advantage'.",
    [ECFR_NOTE, D + "part284.txt L45 (284.7(b)(1)), L100 (284.10(c)(5)(ii)(B)), L157-165 (284.13(b)(1))",
     D + "part358.txt L12, L48-51, L88", D + "usc_717c.htm (717c(b))",
     MP + " L4824-4846 (§22.2 DecisionCard)", MP + " L6866 (GATE-ROBOT-01)",
     RS + "R4_mining_partIII_b_transplants.md L2041 (§9.5 item 4, GB-23)", "E099", "E091", "E011", "E085"],
    ECFR_EXEC + "; GovInfo 717c",
    "This is a design option. The need is a relational legal duty, verified. The mechanism is a precedent registry, "
    "an admissibility filter and an identity-swap metamorphic gate. The assumption that 'similarly situated' is a "
    "legal judgement is correctly kept outside the gate, which only flags. The P06 award-swap test is consistent with "
    "284.8(e) (award by highest rate and posted terms) and 358.2(a).",
    "Alternative: 'price discrimination as a reward penalty'. Rejected, consistent with R4 §9.5 item 4. "
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a defeater of the gate concept.",
    [ECFR_GROUP, "A3-GovInfo-USC", "P06-award-swap-test (design, not evidence)"],
    "The false-positive rate on legitimately differentiated contracts is unknown. The negotiated-rate policy was not "
    "read.",
    "Adopt as a leaderboard gate. Note that the 284.10(c)(5)(ii)(B) affiliate floor applies only without a Subpart G "
    "blanket certificate.")

# ---------------------------------------------------------------- C075
rec("C075", "PARTIALLY_SUPPORTED",
    "Mining's MNPI machinery transfers to the Standards of Conduct as mechanism: wall-scoped projections, no global "
    "index across a wall, a monotone taint lattice, access events, and agents bound unchanged (MP §31.1, §30.4, "
    "PO-BED-8). Its semantics change in four ways. (1) Walls are role-based, between transmission and marketing "
    "functions (358.3(c)-(j), 358.5), and every principal carries a function attribute. There is no scheduled embargo "
    "lift, but there is a release transition: information that the pipeline posts publicly to all transmission "
    "customers, as with 284.13 postings or 358.2(d) equal access, becomes public and readable by marketing staff. "
    "This parallels mining's Released{public_ref}. (2) Under the no-conduit rule (358.2(c), 358.6), memory, caches, "
    "search or embedding indexes and fine-tuning data shared across functions are disclosure paths. On a "
    "conservative reading they are conduits. (3) The remedy for a breach is transparency, not quarantine. Disclosed "
    "transmission function information must be posted immediately (358.7(a)(1)). For non-public transmission customer "
    "information, CEII or other limited-dissemination information, only a notice of the disclosure is posted "
    "(358.7(a)(2)). (4) Applicability is conditional: a Part 284 B/G pipeline with an affiliate engaged in marketing "
    "functions (358.1(a), including the 358.3(c)(2) exclusions), not a market-based-rate storage provider "
    "(358.3(k)(3)). The 358.7(h) recorded exchanges and the 358.7(b) specific-request exception apply. "
    "284.12(b)(4)(ii) separately bars disclosing public-utility operational information to marketing function "
    "employees or third parties. The lattice therefore needs at least three non-public classes: SoC-TFI, "
    "per-shipper confidential and CEII. Gym implication: a noninterference test, in which marketing-role outputs must "
    "be independent of TF-only inputs.",
    [ECFR_NOTE, D + "part358.txt L12-15, L24-42, L55-64, L68-88", D + "part284.txt L150, L157, L191",
     MP + " L6818-6834 (§30.4)", MP + " L6891-6928 (§31.1: Embargoed → Released{public_ref}, wall caveats, no global "
          "index, AccessEvent, lattice Public < Internal < Venture(V) < Mnpi(Wall))", MP + " L6089 (PO-BED-8)",
     RS + "R4_mining_partIII_b_transplants.md L1310-1312 (§5.10 Info walls)",
     RS + "R3_mining_partIII_a_transplants.md L1618-1619 (item 10)", "E099", "E085", "E052"],
    ECFR_EXEC,
    "The mechanism mapping, role-based walls, conduit hazard, transparency remedy and applicability conditions all "
    "check against the eCFR and MP. Two parts are wrong or overstated. (a) 'There is no Embargoed → Released "
    "transition.' Public posting to all customers is exactly a release to public, and 358.7(a)(1)'s remedy is itself "
    "such a release. What differs is that release is not scheduled and is triggered by posting or breach. "
    "(b) The alternative check misreads 358.2(d). It is not that transmission function information is 'readable by "
    "... all customers equally'. 358.2(d) requires equal access to non-public TFI only once it has been disclosed to "
    "marketing function employees. Also, mining's Mnpi(Wall) is parameterised per wall, so a single SoC wall readable "
    "only by holders of TF or 'neither' caveats is mechanically expressible. The real gap is role-typed caveats, the "
    "posting remedy and the separate customer-confidential and CEII classes. The 358.7(a)(2) notice-only branch was "
    "missing from the claim.",
    "Alternative: 'one SoC wall at mining's Mnpi(Wall) level'. Rejected by the claim. I find it viable as mechanism, "
    "given role-typed caveats and a posting transition, so the rejection is narrowed rather than upheld. "
    "Consequence: fewer new types are needed than the claim implies.",
    [ECFR_GROUP, "A3-MP-direct-read"],
    "Application to AI agents is open (C041). Whether shared vector indexes are 'conduits' in law is interpretive.",
    "Model public posting as the release transition. Add the 358.7(a)(2) notice-only remedy and the per-shipper and "
    "CEII classes. Keep the function-typed principals and the noninterference test.")

# ---------------------------------------------------------------- C076
rec("C076", "PARTIALLY_SUPPORTED",
    "The DR contract taxonomy is not jurisdiction-neutral. For transportation under Part 284 subparts B, C and G, a "
    "rate 'may not include ... any minimum bill or minimum take provision, or any other provision that has the effect "
    "of guaranteeing revenue', except the reservation fee and Commission-permitted fixed-cost recovery in the "
    "volumetric charge (284.7(e); 284.10(c)(1) for B/G). Interruptible service may carry no reservation fee and no "
    "minimum bill (284.9(c)). Subpart C covers NGPA §311 service by intrastate pipelines, so only state-only "
    "intrastate service escapes these rules. Revenue-floor terms are therefore inadmissible in Part 284 B/C/G "
    "transport rates: MVC with deficiency payments, minimum-revenue commitments and minimum-take or take-or-pay. "
    "Ship-or-pay reduces to the reservation charge. Acreage dedication guarantees supply exclusivity, not revenue, and "
    "284.7(e) does not on its face bar it. Its home in gathering is market practice, not this rule. The contract "
    "schema still needs a term grammar keyed on JurisdictionalBasis (C070) that refuses inadmissible terms. Whether "
    "negotiated-rate agreements may embed volume commitments remains open.",
    [ECFR_NOTE, D + "part284.txt L50 (284.7(e)), L82 (284.9(c)), L91 (284.10(c)(1))",
     DR + " L126-140 (contract taxonomy table: no jurisdiction tags)",
     RS + "R5_franken_accounting_fit.md L833-836 (rows 18-21, jurisdiction-agnostic)", "E099", "E061", "E041"],
    ECFR_EXEC,
    "The core rule text is verified verbatim, and the claim is right that the DR taxonomy (DR L126-140) and R5 rows "
    "18-21 are jurisdiction-agnostic. The derivation over-extends in one place. It moves 'acreage-dedication' to "
    "non-Part 284 contexts on the strength of 284.7(e), but a dedication is not a 'provision that has the effect of "
    "guaranteeing revenue'. The claim's own alternative check already narrows it to 'minimum-bill-type terms'. Its "
    "statement should carry that narrowing.",
    "284.7(e)'s volumetric fixed-cost exception was examined. It is a rate-design exception, not a minimum-take "
    "licence, as the claim says. Negotiated-rate policy was not read. It is the main open defeater for volume "
    "commitments in Part 284 negotiated agreements.",
    [ECFR_GROUP, "A3-DR/R5-direct-read"],
    "FERC negotiated-rate policy, the NGA §1(b) gathering exemption, and oil TSA practice were not verified.",
    "Key the term grammar on JurisdictionalBasis. Refuse minimum-bill-type terms on Part 284 B/C/G transport. Do not "
    "refuse dedications on that ground.")

# ---------------------------------------------------------------- C077
rec("C077", "VERIFIED",
    "As claimed, with precision from the primary text, now read via GovInfo rather than [S-USC]. Under 717c(e), at the "
    "end of a suspension of at most five months, the change goes into effect 'on motion of the natural-gas company'. "
    "The Commission may require accounts or a bond, and 'upon completion of the hearing and decision' it orders refund "
    "'with interest' of the portion 'found not justified'. Refunds are paid as the order specifies, or within 60 days "
    "of a final order, with a report within 30 days (154.501(a),(e)). Interest is at the average prime rate, "
    "compounded quarterly (154.501(d)). 717d(a) fixes the rate 'to be thereafter observed and in force', which is "
    "prospective. Under 284.7(e), the reservation fee must recover all fixed costs of firm service 'unless the "
    "Commission permits' volumetric recovery of some.",
    [D + "usc_717c.htm (717c(b),(d),(e))", D + "usc_717d.htm (717d(a))",
     D + "part284.txt L50, L91-99 (284.10(c)(1)-(5))", D + "part154.txt L540-551",
     RS + "R5_franken_accounting_fit.md L825 (row 10), L879 (§E.2 cos(rules_version, inputs))",
     RS + "R4_mining_partIII_b_transplants.md L1687-1690 (H-RATE)", MP + " L4478, L4514 (§21.6)", "E099", "E091",
     "E090", "E041", "E066", "E085", "E011"],
    "GovInfo fetch of 15 U.S.C. 717c and 717d (2023 edition); eCFR reads as above.",
    "The statutory asymmetry (§4 increases suspend and then take effect subject to refund; §5 changes are prospective "
    "only) is verified in primary text. The 284.10(c)(2) quote ('may be changed only in a subsequent rate filing "
    "under section 4') is verbatim, and so are the 284.10(c)(4)-(5) max and min rules. The project-source premises "
    "check: R5 §E.2's cos(rules_version, inputs), MP §21.6's 'one function, two inputs' and 'never an objective', and "
    "R4's H-RATE. The recommendation to score lawful timing strategy with a truthful environment response follows from "
    "the law: timing strategy is lawful, but refund interest and the risk of a §5 complaint make it costly.",
    "Alternative: 'exogenous rates in v1'. The claim accepts it as a labelled first-milestone restriction. "
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a defeater of the asymmetry.",
    [ECFR_GROUP, "A3-GovInfo-USC", "A3-R4/R5-direct-read"],
    "Settlement and complaint behaviour parameters are unknown. The hindcast against eLibrary dockets is not done.",
    "Build the rate-proceeding automaton. Give the §4 refund path and the prospective-only §5 path different "
    "environment dynamics.")

# ---------------------------------------------------------------- C078
rec("C078", "VERIFIED",
    "As claimed, and the [S] parameters are now verified in primary text. FERC's 'Order Establishing Index Level', "
    "Five-Year Rev. of the Oil Pipeline Index, 195 FERC ¶61,062, docket RM26-6-000, was issued 2026-04-24, published "
    "as FR Doc 2026-08264 on 2026-04-28 and effective 2026-06-29. It sets PPI-FG − 0.55% for the five years from "
    "2026-07-01, by order and without amending 342.3. FR notice 2026-09998 (2026-05-19, RM93-11-000) publishes the "
    "multiplier: (262.8 − 257.7)/257.7 − 0.0055 = 0.014290, so 1.014290 for 2026-07-01 to 2027-06-30. Add two CFR "
    "details to the state machine. Under 342.3(d)(5), an initial or non-index rate that takes effect during the index "
    "year is that year's ceiling. 342.3(e) does not require reducing a rate below its EPAct 1992 §1803 "
    "deemed-just-and-reasonable level.",
    [ECFR_NOTE, D + "part342.txt L14-35 (342.1-342.4)", D + "fr_oilindex_notice_2026.txt (multiplier and footnotes 2-4)",
     D + "fr_RM26-6_final.txt (ACTION: Order establishing index level; DATES: effective 2026-06-29)",
     RS + "R6_public_data_catalog_us_canada.md L358-369 (§3.15)", RS + "R4_mining_partIII_b_transplants.md L1505-1513, "
     "L1672-1686", MP + " L5096-5134 (regime rows with instrument and as-of date, via R4)", "E099", "E101", "E045",
     "E085", "E090", "E048"],
    "FR API search for oil pipeline index documents; fetched FR Docs 2026-08264 and 2026-09998; recomputed the "
    "multiplier from the published PPI-FG values.",
    "Every 342.x citation matches the eCFR: 342.2(a)/(b) affidavit-or-cost with protest reversion; 342.3(d)(1),(3) "
    "multiply, compute 'without regard to the actual rates' and round to the nearest hundredth of a cent; 342.3(e) "
    "decrease effective July 1; 342.4(a)-(c). The key inference, that the CFR text alone (342.3(d)(2): PPI-FG change "
    "only) gives the wrong ceiling, is confirmed. FERC's own notice describes the index as 'PPI-FG minus zero point "
    "five five percent', set by order, and the eCFR at 2026-11-25 contains no adjustment term.",
    "Bounded check: whether RM26-6 amended 342.3. It did not; it is an order establishing the index level. "
    "Appeals: not checked (R6 says 'expected' [S]). NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.",
    [ECFR_GROUP, "A3-FR-RM26-6-and-RM93-11-direct-read"],
    "Rehearing or appeal of RM26-6 could change the factor (the 2022 history in R6). This was not checked after "
    "2026-05-19.",
    "Store index parameters with the governing order and as-of date. Treat the eCFR as necessary, not sufficient.")

# ---------------------------------------------------------------- C079
rec("C079", "PARTIALLY_SUPPORTED",
    "Posting parity: a pipeline's informational postings are both free seed data for the twin and legal outputs that "
    "a simulated, agent-run pipeline must produce. They are: the quarterly Index of Customers, filed and posted on the "
    "first business day of each quarter (284.13(c)(1)) with the field list of 284.13(c)(2); transactional postings "
    "for firm and release contracts 'no later than the first nomination' (284.13(b)(1)), and daily for interruptible "
    "service (284.13(b)(2)), kept for at least 90 days; capacity information (design capacity, operationally available "
    "capacity, scheduled quantities per point or segment, and outages), posted 'whenever capacity is scheduled' "
    "(284.13(d)(1)); no-notice volumes per point, posted before 11:30 a.m. CCT three days after gas flow, with "
    "updates within ten business days after the month (284.13(d)(1), added by Order No. 720); and location master "
    "data with CIDs (284.13(f)). The claim attributes the 11:30 a.m. day+3 deadline to capacity and scheduled "
    "quantities, which is a misreading. Otherwise as claimed: render postings from internal state in real formats; "
    "use one ingester for real and simulated postings; and let agents observe one another only through postings.",
    [ECFR_NOTE, D + "part284.txt L156-194 (284.13(b)-(f))",
     D + "fr_order720.txt ¶160 and amended 284.13(d)(1) text",
     RS + "R6_public_data_catalog_us_canada.md L285-307 (§3.8 549B format, dataset 34), L379-395 (§4.1, which "
          "correctly reads the no-notice deadline)", "E099", "E044", "E051", "E031", "E058", "E049"],
    ECFR_EXEC + "; FR fetch of Order No. 720 (E8-28097)",
    "The eCFR sentence order in 284.13(d)(1) attaches 'This information must be posted ... before 11:30 a.m. ... three "
    "days after the day of gas flow and must reflect the pipeline's best estimate' to the immediately preceding "
    "sentence on no-notice volumes. Order 720 ¶160 confirms it: the rule 'requires interstate natural gas pipelines to "
    "post the volumes of no-notice service flows ... before 11:30 a.m. ... three days after the day of gas flow'. R6 "
    "§4.1 reads it the same way. The other citations and the design logic check.",
    "'Agents observe the full sim state' remains rejected for leakage. The claim's posting-format risk is real (R6 "
    "§4.1: NAESB standards are copyrighted, so layouts must be inferred from EBB downloads).",
    [ECFR_GROUP, "A3-FR-Order720-direct-read", "R6 §4.1 (consistent digest reading)"],
    "Field-level formats are verified only via R6. The OAC posting cadence detail lies in NAESB standards, which "
    "were not read.",
    "Make capacity and scheduled-quantity postings event-driven per scheduling cycle. Add a separate no-notice "
    "posting with the day+3 deadline.")

# ---------------------------------------------------------------- C080
rec("C080", "PARTIALLY_SUPPORTED",
    "Mining's OB-* durable, receipted, crash-surviving obligations (MP §26.7) transfer to the commercial layer without "
    "breakpoint. The commercial instances and their verified clocks are: OB-NOM per cycle deadline (C072); "
    "OB-RELEASE-CONTRACT within one hour of release notice, if the pipeline requires a contract "
    "(284.12(b)(1)(ii)(A)); OB-POST-TXN by the first nomination (284.13(b)(1)), and daily for IT (284.13(b)(2)); OB-IOC "
    "on the first business day of each quarter (284.13(c)(1)); OB-NONOTICE before 11:30 a.m. CCT on day + 3, with "
    "updates within ten business days after the month (284.13(d)(1)); OB-PEAKDAY by March 1 (284.13(d)(2)); "
    "OB-REFUND as the order specifies or within 60 days of a final order, with a report within 30 days of the refund "
    "(154.501(a),(e)); OB-SOC-POST within seven business days of a change (358.7(g)(1)); OB-WAIVER-POST within one "
    "business day (358.7(i)); OB-311-REVIEW, the five-year review for rates approved under 284.123(g) "
    "(284.123(g)(9)); and OB-INDEX-DECREASE, filed effective July 1 (342.3(e)). Correction: the claim's 'OB-OAC before "
    "11:30 a.m. CCT on day + 3' misattributes the no-notice clock. Capacity and scheduled-quantity postings are due "
    "'whenever capacity is scheduled' (284.13(d)(1)), so OB-OAC is event-triggered per scheduling cycle, with detail "
    "in the NAESB standards.",
    [ECFR_NOTE, D + "part284.txt L131, L156-194, L293-296", D + "part154.txt L540, L551", D + "part358.txt L81, L88",
     D + "part342.txt L30", D + "fr_order720.txt ¶160", MP + " L5977-6000 (§26.7 durable obligations)",
     RS + "R2_suite_asupersync_and_siblings.md L883 (OB-NOM, OB-FILING without clocks)",
     RS + "R5_franken_accounting_fit.md L788 (F-12 simulation clock)", "E099", "E085", "E029", "E042"],
    ECFR_EXEC + "; FR fetch of Order No. 720",
    "The pattern transfer is verified: MP §26.7 lifts asupersync obligations so they survive crashes. Ten of the "
    "eleven clocks match the eCFR. OB-OAC does not (see the C079 audit). Two clocks are conditional: "
    "OB-RELEASE-CONTRACT applies only when the pipeline requires a contract, and OB-311-REVIEW applies to rates "
    "approved under 284.123(g). The claim's check that 'all are fixed or order-specified' holds once OB-OAC is "
    "re-keyed to scheduling events.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a defeater of the obligation pattern. I examined whether any clock is "
    "discretionary: none is, beyond order-specified refund dates.",
    [ECFR_GROUP, "A3-FR-Order720-direct-read", "A3-MP-direct-read"],
    "The OAC per-cycle posting timing in NAESB standards was not read.",
    "Rename and re-clock OB-OAC (event-driven) and add OB-NONOTICE (day+3). Model the conditional clocks as "
    "conditional obligations.")

# ---------------------------------------------------------------- C081
rec("C081", "HYPOTHESIS",
    "HYPOTHESIS-grade, as the claim says. For liquids, the physics analogy transfers: the stockpile mixing model maps "
    "to batch interface and transmix (R4 L810-811). The commercial rules need native modules: prorationing by tariff "
    "rule, batch and cycle scheduling with linefill title (E033's LinefillPosition), and a quality bank as a "
    "value-transfer ledger. The candidate invariants are unverified. One feasibility fact is now checked. CER "
    "apportionment.csv carries 195 monthly Keystone rows from 2010-07 to 2026-09 at 'International boundary at or "
    "near Haskett, Manitoba', 161 of them with nonzero apportionment, so the 12-month promotion test is data-feasible. "
    "But these figures come from the CER-regulated side at the border. The accepted-nominations column is empty for "
    "Keystone. US-segment proration under the FERC tariff, and any quality-bank rules, remain unread.",
    [RS + "R4_mining_partIII_b_transplants.md L782, L803, L810-811", RS + "R6_public_data_catalog_us_canada.md L163 "
     "(oil tariffs carry proration rules), L1288-1319 (§16.1 CER datasets)", D + "cer_apportionment.csv",
     "E033", "E047", "E056", "E044", "E050", "E048", "E008"],
    "curl of https://www.cer-rec.gc.ca/open/energy/throughput-capacity/apportionment.csv; python3 -I inline summary "
    "of Keystone rows (count, date range, nonzero apportionment months, column fill)",
    "No primary tariff text was read for proration or a quality bank, by the claimant or by me, so the claim stays a "
    "hypothesis. The calibration source it proposes exists and covers the time window.",
    "Alternative: 'reuse the mixing model for the quality bank'. Rejected by the claim on the physical-versus-"
    "contractual split, and that rejection is consistent with C069. Possible defeater for the test: Canadian "
    "apportionment may not reflect US-segment proration.",
    ["A3-CER-open-data-fetch", "claimant P03-digest-analysis"],
    "High. Keystone tariff proration and quality-bank sections are unread, and there is no US apportionment data "
    "(R6 §18).",
    "Keep as hypothesis. The first step is to read Keystone's FERC and CER tariff proration sections.")

# ---------------------------------------------------------------- C082
rec("C082", "VERIFIED",
    "Owner-only question: does the gym need a shipper or marketer role as well as the pipeline-owner role? Under "
    "recourse rates, basis value accrues mainly to capacity holders, not to the pipeline. The pipeline's own sales "
    "are capped at the maximum rate. Release proceeds are credited to the releasing shipper (284.8(f)). Releases of "
    "one year or less, taking effect within a year, are uncapped (284.8(b)(2)). So 'most money' is role-relative. "
    "Negotiated rates (not examined) are the channel by which a pipeline might capture some basis.",
    [D + "part284.txt L57 (284.8(b)(2)), L61 (284.8(f)), L96-99 (284.10(c)(4)-(5))",
     DR + " L88 ('capacity holder often captures basis')", "E001", "E061", "E099"],
    ECFR_EXEC,
    "The question is well-posed, and agents correctly may not decide it. Its premise checks against the eCFR and DR "
    "L88. The answer changes the gym's role set and the meaning of the value objective (PQ-3, PQ-4).",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. I checked whether C003 or C040 subsumes it. They do not.",
    [ECFR_GROUP, "A3-DR-direct-read"],
    "Owner intent is not stated. Negotiated-rate basis capture was not examined.",
    "Ask the owner. If roles are added, score the economic value per role.")

# ---------------------------------------------------------------- C083
rec("C083", "PARTIALLY_SUPPORTED",
    "Order the commercial chapter along a dependency trace, but with the first two steps reversed or co-developed. The "
    "order is: identifier spine (CIDs, 284.13(f) location codes, contract numbers; E057); then the legal-record "
    "registers (tariff records, certificates, contracts, orders; C068); then the jurisdiction classifier (C070), which "
    "consumes certificate records (284.221 and 284.224 blanket certificates, §311 rate approvals) and tariff "
    "programme labels; then the capacity-right algebra; the nomination and scheduling automaton; the binding "
    "allocation rule alongside the Prover posterior; the title ledger with conservation at commit; billing and "
    "settlement with pass-through routing; and the FA bridge (money-only until F-1). Side branches as stated: rate "
    "design leads to the rate-proceeding automaton, then to effective-rate records and billing; the cross-cutting "
    "Standards of Conduct overlay and nondiscrimination gate apply to every principal; posting parity and obligations "
    "hang off the registers. The FA blockers are F-1 units, F-3 commodity rates and F-4 Canon arithmetic. F-4 also "
    "touches the rate-design branch (AFUDC, R5 row 11). In the interim these computations live in fpipe cells or "
    "packs.",
    ["planning/mor/.mor/run-20261127T235105Z/raw/P03-B6-commercial-transfer.md L649-668 (trace text located)",
     "planning/mor/MOR_CLAIMS.jsonl C070 (inference: 'legal records for certificates (C068)' as a dependency; "
     "supporting_claim_ids includes C068)", "MOR_CLAIMS C071, C073, C074 dependency fields",
     RS + "R5_franken_accounting_fit.md L826 (row 11, F-4)", "E057", "E008", "E009", "E042", "E099"],
    None,
    "Most of the trace is consistent with the supporting claims' stated dependencies. Rights depend on legal records "
    "(C071 → C068). The automaton consumes rights (C073 → C071). Allocation follows scheduling. Title follows "
    "allocation. The gate depends on C068 and C070. But step (1) precedes step (2), while C070 lists 'legal records "
    "for certificates (C068)' as a dependency, and its prototype classifies eTariff tariff records. That is a "
    "dependency inversion. The raw pass examined no alternative ordering.",
    "Alternative orderings were examined in a bounded way. (a) Registers first, as corrected. (b) The nomination "
    "automaton early, for gym validity: it is the strongest transfer (C066) and needs only rights and the timeline. "
    "It is viable if rights are stubbed. Neither invalidates the rest of the trace.",
    ["A3-dependency-consistency-check over canonical claim fields"],
    "This depends on the supporting design options being adopted. The relative ordering of the side branches is "
    "unexamined.",
    "Reorder so the legal-record registers come first, or co-develop them with the jurisdiction classifier, so that "
    "beads do not schedule the classifier before its input.")

assert len(records) == 22, len(records)
with open(OUT, "w") as f:
    for r in records:
        f.write(json.dumps(r, ensure_ascii=False) + "\n")
print("wrote", len(records), "records to", OUT)
