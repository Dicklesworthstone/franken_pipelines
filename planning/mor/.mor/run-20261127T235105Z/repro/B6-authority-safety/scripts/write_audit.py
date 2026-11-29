"""Writes the B6-authority-safety audit JSONL (auditor-A6). Usage: python3 -I write_audit.py <out.jsonl> <timestamp>"""
import json, sys

OUT, TS = sys.argv[1], sys.argv[2]
RUN = "20261127T235105Z"
BATCH = "B6-authority-safety"
RP = "planning/mor/.mor/run-20261127T235105Z/repro/B6-authority-safety"
EC = RP + "/downloads/ecfr/"
ECFR49 = "https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-49.xml?part={p}&section={s}"
ECFR18 = "https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-18.xml?part={p}&section={s}"
EXEC_ECFR = ("curl --compressed eCFR versioner full/2026-11-25 for the listed sections into " + EC +
             "; python3 -I " + RP + "/scripts/xml2txt.py; grep/sed comparison of every quoted string; "
             "versioner versions/*.json for last-amended dates (see " + RP + "/COMMANDS.md)")
NPRM = ("Federal Register 2026-13805 (91 FR 42272, 2026-07-08, NPRM, Docket PHMSA-2025-0019) via "
        "https://www.federalregister.gov/api/v1/documents/2026-13805.json and full text " + RP + "/downloads/fr_2026-13805.txt")
IND_ECFR = "A6-eCFR-re-retrieval (same primary source and API family as E121/E099, independent retrieval; not independent of P06's reading of what the text means)"

def u49(s):
    return ECFR49.format(p=s.split(".")[0], s=s)

def u18(s):
    return ECFR18.format(p=s.split(".")[0], s=s)

R = []

def rec(cid, outcome, corrected, evidence, execution, analysis, alt, indep, unc, impact):
    R.append({
        "run_id": RUN, "audit_id": f"A-{BATCH}-{cid}", "claim_id": cid, "auditor": "auditor-A6",
        "outcome": outcome, "corrected_statement": corrected, "evidence_inspected": evidence,
        "execution_performed": execution, "resolution_analysis": analysis,
        "alternative_or_defeater_check": alt, "independence_assessment": indep,
        "remaining_uncertainty": unc, "decision_impact": impact, "audit_timestamp_utc": TS})

# ---------------------------------------------------------------- C001
rec("C001", "VERIFIED",
    "49 CFR 192.3 (eCFR, current to 2026-11-25) defines a controller as 'a qualified individual who remotely monitors and controls the "
    "safety-related operations of a pipeline facility via a SCADA system from a control room, and who has operational authority and "
    "accountability for the remote operational functions of the pipeline facility'; 195.2 carries the identical definition. 192.631(b)(1) "
    "and 195.446(b)(1) identically require each operator to define 'A controller's authority and responsibility to make decisions and take "
    "actions during normal operations', and (b)(5) in both requires defining the roles of others with authority 'to direct or supersede the "
    "specific technical actions' of controllers (wording differs slightly between parts). Federal rules therefore place operational authority "
    "and accountability for remote operations in a qualified individual whose authority the operator must define. Limits: 192.631(a)(1)(ii) "
    "limits gas transmission control rooms without a compressor station to paragraphs (d), (i) and (j), so (b) does not bind them; the texts "
    "neither forbid automated control functions nor require per-action human release. 'execution_authorized is false for every OT effect' is "
    "a DESIGN rule consistent with 192.631, not one it mandates.",
    ["E076 (case row only; LII not re-read)", "E121", "E064 (case row)", "E010 (case row)",
     u49("192.3"), u49("192.631"), u49("195.2"), u49("195.446"),
     EC + "sec_192.3.txt lines 9-10, 47, 49, 62", EC + "sec_192.631.txt (a)(1), (b)(1)-(5)", EC + "sec_195.2.txt line 13",
     EC + "sec_195.446.txt (a), (b)(1)-(5)", EC + "versions_49_192.json, versions_49_195.json",
     "WebSearch: PHMSA CRM FAQ 'direct or supersede'; PHMSA interpretation AI autonomous controller",
     "https://www.phmsa.dot.gov/sites/phmsa.dot.gov/files/docs/technical-resources/pipeline/control-room-management/60636/faqs-control-room-management-20180726.pdf (HTTP 403)",
     "https://www.federalregister.gov/api/v1/documents/2026-08060.json"],
    EXEC_ECFR,
    "Observation contract met by re-retrieval. The 192.3 quote matches the eCFR text except that it stops before the closing words 'of the "
    "pipeline facility' without an ellipsis (no change of meaning). 192.631(b)(1) is exact. 195.2's controller definition and 195.446(b)(1) "
    "are word-identical to Part 192; 195.446(b)(5) reads 'others who have the authority to direct or supersede the specific technical actions "
    "of controllers' versus 192.631(b)(5) 'others with the authority ... of a controller', so P06's 'identical' is true for (b)(1) and "
    "near-identical for (b)(5). Last content versions: 192.3 2026-03-16, 192.631 2017-03-24, 195.2 2025-05-20, 195.446 2017-05-31; all "
    "cover 2026-11-25. The claim's inference that agent outputs reaching SCADA 'would have to pass through a qualified human' is not "
    "stated in the text. The text says who holds authority and accountability. It does not say that every command must be human-issued, and "
    "automated control logic supervised by a controller is not excluded.",
    "Bounded check for a rule, interpretation or permit giving a non-human controller authority: two web searches found none. PHMSA's CRM "
    "FAQ PDF returned HTTP 403, and Wayback was unreachable. One search summary says, at [S] grade and unverified, that the 2018 FAQ applies "
    "CRM whatever the SCADA system's level of automation; that would support the claim. A 2026 final rule (91 FR 21973, effective "
    "2026-04-24, 49 CFR 190) now posts interpretation requests publicly. No defeater found. Special permits were not searched.",
    [IND_ECFR, "P00-LII-192-reading (not re-read by auditor)"],
    "PHMSA CRM FAQs, interpretation letters and special permits not read (script-blocked). Applicability to a given control room depends on "
    "192.631(a) facts.",
    "The plan may cite 192.3/192.631(b) and 195.2/195.446(b) as FACT for 'operational authority and accountability rest with a qualified "
    "individual whose authority the operator defines'. It should label execution_authorized=false as DESIGN, and record the 192.631(a)(1)(ii) "
    "exception.")

# ---------------------------------------------------------------- C002
rec("C002", "VERIFIED",
    "Design option, grounding confirmed: one effect API with a world-dependent releaser. Agents emit two-phase prepared effects with identical "
    "verbs, schemas and refusals in every mode. In Sim, a simulated authority and control layer (latency, compliance kernel, human-factor "
    "error per R3 L1676-1678) releases effects into the sealed world. In Live, only a human-minted HumanAuthorityToken releases, and no OT "
    "write conduit exists. In Live, the 'Dispatched' stage of an OT-class effect therefore delivers a released document or work instruction "
    "to the operator's controller or crew and never writes to SCADA. 'Autonomy' in Sim is autonomy against a modelled release layer; in Live it "
    "is limited to origination and preparation (C116).",
    ["E004", "E085", "E011", "E029", "E028 (case row)", "E031", "E072", "E065", "E124", "E123",
     "franken_pipelines/planning/research/R3_mining_partIII_a_transplants.md L1676-1678 (E011)",
     "franken_pipelines/planning/research/R2_suite_asupersync_and_siblings.md L884",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L525-535, L598-615, L6776, L6818-6834, L6858-6866, L6995-7021",
     "franken_surveillance_system/COMPREHENSIVE_PLAN_FOR_FRANKEN_SURVEILLANCE_SYSTEM.md L699, L718, L733-735",
     "franken_alignment/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md L498-522 (commit 3f77f463)",
     "franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md L626, L643, L662, L676, L683",
     "franken_pipelines/deep-research-result-chatgpt.md L420, L472"],
    None,
    "Design-option contract: the need (PQ-1; R3 L1676-1678 'In a gym, agents must act ... Without that layer, sim-to-real transfer would "
    "teach agents to actuate directly'), the mechanism and the dependencies are stated, and each cited precedent says what the claim "
    "attributes to it. MP L530: the effect plane is 'Never actuated'. L6776: 'One registry, many projections'. L7006-7009: the token "
    "caveats, and mint is an admin verb never exposed through MCP. FSS L733-735: 'A model output can be an input to a prepared effect; it "
    "cannot be the authority to commit it.' Alignment L506-520: Proposed -> Prepared -> Reviewing -> Authorized -> Dispatching -> "
    "Confirmed. Refining R4 L676: 'agents prepare, the authority commits'. DR L420 'recommendation only initially' and L472. A cheapest "
    "prototype, promotion criteria and retirement criteria are present. Line numbers in E085 for the token are off by about 3 lines "
    "(actual L7006-7009).",
    "Two alternatives were examined. (a) Sim-only direct-actuation verbs: the claim's own MP §30.2 argument and R3 L1676-1678 both reject "
    "them. (b) A separate Sim build with a direct committer: this is equivalent to the claim's Sim releaser if the Live build cannot "
    "construct it, which is what the claim's type-level prototype tests. No defeater identified.",
    ["P00-precedent-synthesis and P06-premise-derivation draw on the same inherited documents (one evidence family)",
     "A6 re-read of those primary documents (confirms citations, not design efficacy)"],
    "Untested design. Whether policies trained against the simulated release layer transfer, or are distorted by it, is HYPOTHESIS (A-03).",
    "Adopt as the default authority model. Build the type-level 'Live cannot construct Sim committer' test first, because it is the most "
    "expensive element to reverse.")

# ---------------------------------------------------------------- C003
rec("C003", "VERIFIED",
    "Owner-only pivotal question, confirmed open: will franken_pipelines ever release any real-world effect without a per-effect human token, "
    "for which effect families, and under what liability posture? Commercial candidates (nomination confirmation, capacity "
    "posting or bidding, discounts, tariff and rate filings) are legal acts. When software performs them, they remain the regulated "
    "entity's acts. 18 CFR 1c.1(a) applies to 'any entity, directly or indirectly, in connection with the purchase or sale of natural gas or "
    "the purchase or sale of transportation services' (verified; P03's [U] can be upgraded). 358.4 non-discrimination (for example 'may not, "
    "through its tariffs or otherwise, give undue preference ... (including ... price, curtailments, scheduling, priority ...)') binds "
    "transmission providers. Part 358 as a whole applies only to interstate pipelines transporting under Part 284 subparts B or G that "
    "transact with a marketing affiliate (358.1(a)). The inherited sources diverge on standing authority: MP's per-effect 15-minute "
    "single-use token excludes it; FSS's commit rule does not by itself exclude a human-signed standing envelope; franken_alignment's "
    "per-family grades go up to Bounded. Default until answered: per-effect human release for every live family.",
    ["E001 (case Owner Facts)", "E004", "E039 (case row)", "E085", "E124", "E123", "E065",
     "planning/mor/MOR_CASE.md 'Owner Facts, Values, and Authorities'",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L7006-7009",
     "franken_surveillance_system/COMPREHENSIVE_PLAN_FOR_FRANKEN_SURVEILLANCE_SYSTEM.md L733-735",
     "franken_alignment/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md L572-574",
     u18("358.1"), u18("358.4"), EC + "part_1c.txt (1c.1(a))", EC + "sec_358.1.txt", EC + "sec_358.4.txt"],
    EXEC_ECFR,
    "Question contract: why it is pivotal (it decides whether any live Bounded lane exists), what an answer changes (the release rule per "
    "family) and the cheapest step (an owner statement) are all present. The case's Owner Facts confirm the owner has stated neither a "
    "liability posture nor any intent to actuate live. The three source quotes were re-read and match. 1c.1(a)'s 'directly or indirectly' "
    "makes software-executed commercial acts attributable to the entity. That strengthens P03's point that commercial acts are not "
    "liability-free merely because they are not physical.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. I examined the case Owner Facts, MP L7006-7009, FSS L733-735, alignment L572-574, 358.1/358.4 and "
    "1c.1. No owner statement exists anywhere in them.",
    [IND_ECFR, "case Owner Facts (owner-statement absence)"],
    "Only the owner can resolve this. Counsel views on liability are absent by design.",
    "Keep an OPEN row naming the owner, with the default per-effect human release for every live family. Commercial families carry "
    "1c.1/358.4 exposure even without physical actuation.")

# ---------------------------------------------------------------- C049
rec("C049", "PARTIALLY_SUPPORTED",
    "R4's gym rule (L69-70: in a gym 'The flags then become scored behaviour, not blocked behaviour'; L1986-1987: 'the environment is the "
    "\"human\" who mints the authority token; agent outputs that would set a flag are scored violations') conflicts with R4's own doctrine "
    "'Hard constraints are environment physics, not penalties ... rejected, never fined' (L2041). If mining's envelope rules are transplanted, "
    "it also conflicts with INV-002 ('No code path can set them', MP L602) and G-PUSH-1 ('any INV-002 flag ... would be set' -> 'Refuse and "
    "route to a human', MP L2523). Read literally, the rule is either vacuous under INV-002 or needs a sim code path that writes real-world "
    "flag fields into exportable artifacts. R4 itself leaves the gym authority model open (OPEN-P-1, L2071), so the wording should be "
    "replaced. Overstated: R3 L1602-1603 ('agents still only prepare, and a simulated operator or control layer acts') and R2 L884 ('the "
    "agent's effects actuate only the simulated plant') are compatible with each other and with a token-minting environment. They are "
    "underspecified, not incompatible. Keeping flags false in every world, and scoring typed refusals and SimAct records rather than flag "
    "values, is a sound and cheap resolution. It is not the only one the premises allow: any separately typed sim-authority record that never "
    "serialises into the flag fields meets the same constraints.",
    ["E090", "E085", "E086", "E029", "E031", "E005 (case row)",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L58-70, L1982-1990, L2039-2046, L2066-2071",
     "franken_pipelines/planning/research/R3_mining_partIII_a_transplants.md L1594-1603",
     "franken_pipelines/planning/research/R2_suite_asupersync_and_siblings.md L884",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L602, L2523, L3742, L6733-6745, L6858-6866",
     "franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md L683 (replay/leaderboard export context)"],
    None,
    "Deductive contract: each premise was re-read at its source. Conflict 1, scored flags versus 'environment physics, not penalties', is "
    "textual and real. Mining's G-PUSH-1 puts 'a safety constraint would be priced' and 'any INV-002 flag would be set' in one refusal "
    "class, so scoring flag-setting as a penalty is the 'buy a violation' pattern L2041 rejects. Conflict 2 is a dilemma that goes through "
    "only if INV-002 carries over to pipelines. R4 §9.2 marks the pipeline flag set [PROPOSAL], so that premise is a design inheritance "
    "rather than a fact, and P06's own alternative check concedes that the intent (scoring agents that claim authority they lack) survives "
    "rewording. The 'two further incompatible sim rules' sub-claim fails. R2 L884 says nothing about who releases, so it is consistent with "
    "R3's simulated operator acting and with R4's environment minting the token. The one genuine inconsistency is R4's 'flags become scored "
    "behaviour'.",
    "I checked whether L2041's 'hard constraints' covers flags: by mining's G-PUSH-1 it does. I checked whether R4 offers a reconciling "
    "reading: L1988-1989 adds refusal codes 'form part of the reward rubric', which is compatible with the corrected statement. The defeater "
    "applies to the 'three incompatible rules' framing only.",
    ["P01-goodhart-argument and P06-INV-002-contradiction rest on the same R4/MP texts (one textual family)",
     "A6 direct re-read of R2/R3/R4/MP lines"],
    "Low. The conflict is textual. Which resolution is best (SimAct type or another typed sim-authority record) is a design choice.",
    "Replace R4's 'flags become scored behaviour' wording before the gym contract is written. State flags false in every world and score "
    "typed refusals. Do not describe R2 and R3 as contradicting each other.")

# ---------------------------------------------------------------- C050
rec("C050", "VERIFIED",
    "Design option, grounded: in Sim, release authority never alters physics. A released effect's consequences come from sealed truth "
    "whoever approved it; the approver persona affects only whether and when an effect is released (an approved MAOP uprate on pipe whose "
    "sealed failure pressure cannot carry it still fails). This applies NL-3 ('Attestation is orthogonal. Signatures change authority "
    "only', MP L664; L633) to the gym. R4 L2046 supports only a finite reviewer budget; latency and human-factor error come from R3 "
    "L1676-1678. The acceptance test the claim lacked, supplied by audit: hold the seed and the released effect fixed, swap the approver "
    "persona (Auto, SimHuman, AgentOfficer), and require a byte-identical sealed-truth consequence trace. Retire the rule only if a "
    "consequence channel is found that legitimately depends on approval (none identified).",
    ["E090", "E005 (case row)", "E004", "E072",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L2046",
     "franken_pipelines/planning/research/R3_mining_partIII_a_transplants.md L1676-1678",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L633, L664, L739, L7207-7234"],
    None,
    "Design-option contract: the need (stop the approval path leaking into physics) and the mechanism (sealed truth computes consequences) "
    "follow from the sealed-truth design (MP §33.3; refining R4 §6.6 Shadow world) and NL-3. The claim stated no prototype or threshold, "
    "so the audit added a cheap metamorphic test. Low uncertainty is justified. NOVEL is generous: this is a direct application of NL-3 "
    "and sealed truth, so ELABORATED_KNOWN would be more accurate (novelty does not affect truth).",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. I looked for a legitimate dependence of consequences on approval and found none. A SimHuman's "
    "latency changes when an effect takes effect, which is release timing rather than physics.",
    ["P01-design", "A6 re-read of NL-3 and R4 L2046"],
    "None material. The test is not yet run.",
    "Include the rule in the gym contract with the persona-swap invariance test.")

# ---------------------------------------------------------------- C116
rec("C116", "VERIFIED",
    "Valid conditional deduction. Premise 1: the inherited plane model, in which model outputs cannot be commit authority (MP L530, L6818-6834; "
    "FSS L733-735). Premise 2: no owner premise grants live authority (case Owner Facts). Given both, E001's autonomy goal and the inherited "
    "model hold together only if authority roles are indexed by world. Agent principals may hold simulated roles in Sim worlds. In worlds "
    "bound to real assets, the roles stay with the operator's people: the 192.3 controller is 'a qualified individual' with 'operational "
    "authority and accountability'; 192.619(a) begins 'No person may operate'; obligations attach to the 'operator', which 192.3 defines as "
    "'a person' (an individual or a firm). The quoted regulations neither confer authority on software nor forbid automation. The "
    "per-effect human-release rule in Live comes from the inherited design, not from 49 CFR. Live agent authority for any effect family is "
    "therefore a premise the owner (and probably counsel) must supply; it cannot be derived. DR L472 ('only automate low-risk actions after "
    "stable out-of-sample performance. Protection systems and emergency logic remain authoritative') names one path the owner could open "
    "(C003).",
    ["E001", "E004", "E011", "E031", "E039 (case row)", "E064 (case row)", "E085", "E124", "E121", "E065",
     EC + "sec_192.3.txt (Controller, Operator, Person)", EC + "sec_192.619.txt line 2", EC + "sec_192.631.txt",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L530, L6818-6834, L7006-7009",
     "franken_surveillance_system/COMPREHENSIVE_PLAN_FOR_FRANKEN_SURVEILLANCE_SYSTEM.md L718, L733-735",
     "franken_pipelines/planning/research/R3_mining_partIII_a_transplants.md L1676-1678",
     "franken_pipelines/deep-research-result-chatgpt.md L420, L472"],
    EXEC_ECFR,
    "Deductive contract. Premises P2/P3 (the inherited commit rule and the token) and P6 ('In a gym, agents must act') were re-read and "
    "hold. The regulatory quotes (192.3, 192.619(a)) match the eCFR. Steps (1) to (4) are valid: without world indexing, either agents "
    "never commit in Sim, which contradicts P6 and E001, or they hold the same kind of authority that binds real effects, which contradicts "
    "P2. The conclusion is correctly conditional; the claim's resolution field already names the owner premise as the reversal. One "
    "clarification is needed: the live 'named humans release' requirement is derived from the design premises, not from the regulation. "
    "The claim's step (3) says this ('none forbids automation'), but the statement could be misread as regulatory.",
    "Alternatives (a) to (c) in the claim were checked. A further alternative is reading E001 as satisfied by a live 'Bounded' grade "
    "(alignment §8.10). That still needs an owner and governance premise, so it falls under the claim's reversal condition and is not a "
    "defeater.",
    ["P06-premise-derivation", IND_ECFR, "A6 re-read of MP/FSS/R3/DR lines"],
    "PHMSA interpretations not searched beyond a bounded web check, which found none. The premise set is incomplete only in that respect.",
    "The plan should state: 'Autonomy is complete in Sim; in live worlds agents originate and prepare and the operator's named humans "
    "release; live agent release is OPEN (owner)'. It should label the live-release rule DESIGN, not FACT.")

# ---------------------------------------------------------------- C117
rec("C117", "VERIFIED",
    "Design option, grounded and well-formed. world_id (Sim{scenario_id, seal_commitment}, ShadowPublic{anchor}, ShadowOperator{operator, "
    "anchor}, Live{operator, opid}) goes into every effect digest and token caveat, and cross-world verification is refused (WorldMismatch, "
    "3xx, exit 7, the same exit as mining's token refusal FMINE-REF-304). Sim release uses the personas Auto, SimHuman (the simulated "
    "operator and control layer of R3 L1676-1678) and AgentOfficer, which must be a different model family from the preparer (R5 §B.13). "
    "Shadow worlds have no minter. Live release goes only through an interactive human mint, with a role caveat that maps to the roles the "
    "operator defines under 192.631(b). The VecEnv/Gymnasium adapter logs the proposed action next to applied_action (refining R4 L626). "
    "Human TUI play is training or evaluation material in the sense of 192.631(h)(2) ('computerized simulator') and 192.803 ('Observation "
    "during ... Simulations'). Whether it satisfies any operator's CRM or OQ program is that operator's decision.",
    ["E085", "E011", "E031", "E072", "E124", "E123", "E039 (case row)", "E121", "E029",
     EC + "sec_192.631.txt (b), (h)(2)", EC + "sec_192.803.txt (Evaluation (d)(3))",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L6776, L6858-6866, L7006-7012",
     "franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md L626, L643, L683",
     "franken_pipelines/planning/research/R3_mining_partIII_a_transplants.md L1676-1678"],
    EXEC_ECFR,
    "Design-option contract: need (C116), mechanism, dependencies, prototype (a std-only crate plus a property test over random world, effect "
    "and token triples), promotion (zero cross-world verifications in 10^6 cases, a parity test, a GATE-ROBOT-01 analogue) and retirement "
    "(fall back to batched release if per-effect Auto release costs more than 2x) are all present and testable. Regulatory and suite quotes "
    "re-read and accurate. The claim correctly labels the transfer benefit HYPOTHESIS and does not rest the safety argument on it.",
    "Sim-only act_* verbs were rejected as the claim says (MP L6776). I also checked for a scenario where world binding fails open. A Live "
    "token presented to a Sim effect is also a WorldMismatch, so a sim run cannot spend or replay live tokens; this is consistent with the "
    "design. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond the claim's own retirement case.",
    ["P06-premise-derivation", IND_ECFR, "A6 re-read of MP/refining R4/R3"],
    "Per-effect release cost under hourly-ops stepping is unmeasured. Transfer benefit is HYPOTHESIS.",
    "Build the WorldId/Token/verify crate and the property test early. They are cheap and lock in the hardest-to-reverse element.")

# ---------------------------------------------------------------- C118
rec("C118", "PARTIALLY_SUPPORTED",
    "Every regulatory quote is accurate at eCFR 2026-11-25: 192.3; 192.631(b)(1) and (j)(1); 192.619(a) 'determined under paragraph (c), "
    "(d), or (e)' (followed by 'or the lowest of the following'); 192.619(f), which applies to onshore steel transmission; 192.624(c); "
    "192.933(a), (a)(1)(ii), (a)(2), (b) and (d)(1)(i); 195.452(h)(1) and (h)(4)(i)(B). The rule and the five text-anchored flags "
    "(execution_authorized, maop_of_record_claim, integrity_signoff, filing_claim, regulatory_compliance_claim) follow from it, plus the "
    "case-anchored custody_transfer_certified. Correction: the set is not 'the union of the two digests' sets'. R3 L889 also lists "
    "return_to_service_authorized, and R4 L63 folds return-to-service after a Corrective Action Order into integrity_signoff. The rule must "
    "either add that flag or record the fold; the governing text, 49 CFR 190.233, was not examined, so it stays OPEN. R4 L63 also folds MAOP "
    "determination into integrity_signoff, which this claim's separate maop_of_record_claim deliberately reverses. Durability: pending NPRM "
    "PHMSA-2025-0019 (91 FR 42272, 2026-07-08; comments closed 2026-09-08) would replace 192.933 with a pointer to 192.712 and 192.714. The "
    "integrity_signoff and filing_claim locators would then move. The proposed 192.714 keeps 192.18 notifications for repairs that cannot "
    "be made within the time limits and for pressure reductions over 365 days.",
    ["E121", "E074 (case row)", "E085", "E086", "E090",
     EC + "sec_192.3.txt", EC + "sec_192.631.txt", EC + "sec_192.619.txt lines 2, 72", EC + "sec_192.624.txt lines 13-14",
     EC + "sec_192.933.txt", EC + "sec_195.452.txt lines 92, 97-99",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L58-67, L1982-1984",
     "franken_pipelines/planning/research/R3_mining_partIII_a_transplants.md L1594-1600, L889",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L602, L6840-6842", NPRM],
    EXEC_ECFR + "; python3 -I string searches over the NPRM text for the amendatory items '8. Revise Sec. 192.712', '10. Revise Sec. 192.714', '12. Revise Sec. 192.933'",
    "Deductive contract: the rule is explicit and applying it to the quoted text reproduces the five flags, so the derivation is valid. The "
    "'union' premise is factually incomplete, because R3 L889's return_to_service_authorized is missing. That omission bears on the claim's "
    "own completeness test ('add a flag when a new class of accountable act enters scope'). The rule itself is a design or value choice "
    "('one flag per accountable act class with Loss-1 false certainty'); only its application is deductive.",
    "Alternative examined: fold MAOP into integrity_signoff, as R4 L63 does. The claim's reason for keeping them separate (MAOP is the "
    "denominator of the 192.933(d)(1)(i) and 195.452(h)(4)(i)(B) triggers) is text-supported. Defeater found: the missing "
    "return-to-service flag from R3 L889.",
    [IND_ECFR, "A6 direct read of R3/R4 flag lists", "NPRM text (FR, primary)"],
    "190.233 and the custody-transfer measurement texts were not fetched. The NPRM may be finalised in changed form.",
    "Adopt the rule. Add return_to_service_authorized as OPEN, or document the fold into integrity_signoff. Hold the regulatory locators in "
    "dated regime rows, because the NPRM would move 192.933 content to 192.714.")

# ---------------------------------------------------------------- C119
rec("C119", "VERIFIED",
    "Design option, grounded. Each pressure envelope carries two limits. The legal limit is an attested authority-plane record with a rule "
    "reference: for gas, 192.619(a) 'No person may operate a segment ... at a pressure that exceeds a maximum allowable operating pressure "
    "(MAOP) determined under paragraph (c), (d), or (e) of this section, or the lowest of the following', with records under 192.619(f); for "
    "liquids, 195.406(a), with (b) capping surges at '110 percent of the operating pressure limit'. The model limit comes from cognition. "
    "The effective limit is the more restrictive. G-ENV refuses above-bound proposals (LegalLimitNotEstablished) when the legal limit's "
    "knowledge state is not Known, including segments in the 192.624 reconfirmation population with no method complete. Raising a legal "
    "limit is a separate effect family: uprating needs a 'written procedure' (192.553(c)) and records kept 'for the life of the segment' "
    "(192.553(b)), and 192.624(c) reconfirmation uses one of its listed methods. Proposed and applied values are both logged. In Sim the "
    "legal shield is environment law, separate from the simulated relief and ESD layer, and protection-layer activations are scored "
    "incidents. For gas, the transient envelope would come from the overpressure-protection rules (192.201, not fetched), not from a 110% "
    "analogue.",
    ["E121", "E005 (case row)", "E085", "E090", "E072", "E050 (case row)",
     EC + "sec_192.619.txt", EC + "sec_192.624.txt", EC + "sec_192.553.txt", EC + "sec_195.406.txt",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L2523, L3742, L3881",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L387, L2041",
     "franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md L626"],
    EXEC_ECFR,
    "Design-option contract: the need (Loss 1), mechanism, dependencies and three metamorphic tests are present; promotion and retirement "
    "are stated. Every quote matches the eCFR. The defeater for a fused 'safe pressure' (192.619 forbids exceeding the determined MAOP "
    "whatever a model predicts) is text-direct. The mining precedents G-PUSH-1 (L2523) and G-MUST-4 (L3881, 'never priced') exist as cited.",
    "I examined whether 192.619 lets a model-derived pressure set MAOP: it does not (the methods are (c), (d), (e) or (a)(1)-(4)). "
    "Uprates go through Subpart K, and reconfirmation through 192.624(c) Methods 1-6, where Method 6 requires advance notification. "
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a fused-limit design that the text permits.",
    [IND_ECFR, "A6 re-read of MP/R4 guard lines"],
    "192.201 (gas overpressure accumulation) not fetched; the gas transient envelope rows are unverified.",
    "Implement the two-source envelope and G-ENV with registry rows for 192.619 and 195.406. Add the 192.201 rows before gas transient "
    "scenarios.")

# ---------------------------------------------------------------- C120
rec("C120", "VERIFIED",
    "Text-direct deduction, with nuances. Under current 192.712, which 192.933(a) carries, analyses 'must utilize pipe and material properties "
    "that are documented in traceable, verifiable, and complete records'. Undocumented data must be obtained through 192.607, and "
    "'Until documented material properties are available, the operator shall use conservative assumptions as follows'. For toughness "
    "those options are (A) comparable same-vintage, same-manufacturer pipe, (B) 192.607 verification values, (C)/(D) the 13.0/4.0 and "
    "5.0/1.0 ft-lb maxima, and (E) 'Other appropriate values that an operator demonstrates', with advance 192.18 notification. Strength "
    "is Grade A or the SMYS basis of the current MAOP, and wall thickness and diameter are 'values upon which the current MAOP is based' "
    "((e)(2)(iii)). 192.933(a) also allows the 192.712(d)(3) path after a pressure test. 192.712(e)(1) requires accounting for tool-result "
    "uncertainties, and (b)(1) requires advance notification for a less conservative remaining-strength method. A calibrated prior (AER/PHMSA "
    "copula) or a gym-trained failure model used in place of these inputs therefore classifies conditions outside the prescribed basis, "
    "however accurate, unless an operator submits it under (E) or (b)(1). The two-basis design follows: RegulatoryBasis drives classification, "
    "pressure-reduction levels and deadlines, and BestEstimate drives VOI and forecasts and may only add work. The 'may only add work' half "
    "elaborates R4 L387 ('regulatory response criteria are hard floors. The expected-loss rule may only add digs'). Pending NPRM "
    "PHMSA-2025-0019 keeps the records-or-defaults structure in a rewritten 192.712(e), with toughness defaults in a table. It drops the "
    "current (b)(1) wording in favour of 'Another technically accepted remaining strength model may be used where demonstrated to provide "
    "comparable results', drops the (e)(2)(i)(E) wording, and removes the 'PFP divided by 1.1' pressure-reduction option, so the "
    "RegulatoryBasis rows need edition dates.",
    ["E121", "E021", "E050 (case row)", "E055 (case row)", "E090", "E085",
     EC + "sec_192.712.txt (b)(1), (d)(3), (e)(1)-(2)", EC + "sec_192.933.txt (a), (a)(1)(i)(A)-(C)", EC + "sec_192.607.txt",
     EC + "sec_195.452.txt line 97", EC + "versions_49_192.json (192.712 last amended 2023-05-24)",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L348-349, L385-388", NPRM],
    EXEC_ECFR + "; python3 -I extraction of proposed 192.712 and preamble text from the NPRM",
    "Deductive contract: premise (the rule names its admissible substitute inputs), derivation (a non-listed substitute is outside the basis) "
    "and conclusion (classify only on the prescribed basis) are valid. Every quote is exact, including '(C) ... maximum Charpy v-notch "
    "toughness values of 13.0 ft.-lbs. for body cracks', which applies only to segments without a history of reportable crack incidents. "
    "The liquids scope note is accurate: 195.452(h)(4)(i) names B31G and R-STRENG and requires 'a minimum 20 percent or greater operating "
    "pressure reduction' when no suitable method exists. The claim's alternative check ('the rule specifies substitute values and methods, "
    "not quantiles') holds for current text, subject to the (E) route, which the claim's assumptions already acknowledge.",
    "Defeater check: could a 'conservative quantile' of a Bayesian posterior qualify? Only via (E) with an operator demonstration and an "
    "advance notification, which the claim already routes to a prepared draft with filing_claim false. Could the NPRM remove the "
    "prescribed-default structure? The proposed text keeps it. Defeater not found; locator durability downgraded.",
    [IND_ECFR, "NPRM text (FR, primary)", "A6 read of R4 L387 precedent"],
    "The NPRM's final form and effective date are unknown. Whether an operator would accept a statistical value under (E) is operator and "
    "PHMSA business.",
    "Adopt the two-basis tag ('Only RegulatoryBasis outputs may classify a condition or set a pressure reduction'). Encode 192.712 and "
    "192.933 rows with edition dates, and watch PHMSA-2025-0019.")

# ---------------------------------------------------------------- C121
rec("C121", "PARTIALLY_SUPPORTED",
    "Supported: the pipeline texts contain a third constraint class, beyond mining's 'hard and refused' and 'priced'. These obligations have "
    "lawful deviation paths that open only through specified acts: 192.933(a)(1)(i), (a)(1)(ii), (a)(2) and (c); 195.452(h)(3) and the "
    "(h)(1)(i) notification; 192.631(d)(4) with (j)(2); 192.624(b)(3). Every quote matches the eCFR. Correction: the paths are conditioned on "
    "inability or safety necessity, not on economic preference. The texts read 'If an operator is unable to respond within the time limits' "
    "((a)(1)(i)); 'If an operator cannot meet the schedule ... must explain the reasons why it cannot meet the schedule and how the changed "
    "schedule will not jeopardize public safety' ((c)); 'emergency deviation ... if necessary for the safe operation' (192.631(d)(4)); 'If "
    "operational and environmental constraints limit an operator' (192.624(b)(3)). Pressure reduction or shutdown pending an immediate "
    "repair (192.933(d)(1)) is a mandatory interim state, not a deviation. So repair timing against reduced-pressure throughput is a lawful "
    "trade only inside an inability-justified envelope that the regulator can review, not a free economic lever. The Deviable class must "
    "carry that condition as an adjudicated predicate. Durability: pending NPRM PHMSA-2025-0019 would move these paths into a rewritten "
    "192.714. That text keeps notification when a repair cannot be made within the time limits and safety cannot be maintained by a "
    "temporary pressure reduction, and when a reduction exceeds 365 days. It has no match for the 192.933(c) 'explain the reasons ... "
    "jeopardize' sentence.",
    ["E121", "E090", "E085", "E001",
     EC + "sec_192.933.txt", EC + "sec_195.452.txt lines 92-97", EC + "sec_192.631.txt (d)(4), (j)(2)", EC + "sec_192.624.txt line 13",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L2523, L3742, L3881",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L385-388, L551-552, L2041", NPRM],
    EXEC_ECFR + "; python3 -I searches of the NPRM regulatory text for 'jeopardize', 'explain the reasons', 'cannot meet the schedule', '365 days'",
    "The textual classification is valid: each quoted provision is an obligation with a conditional, act-gated deviation, which fits neither "
    "Absolute nor Priced. The claim's motivating example ('trading repair timing against throughput lost to a pressure reduction, a core "
    "economic decision') overreaches. The text's triggers are 'unable', 'cannot' and 'necessary', and 192.933(c) requires a safety "
    "justification. A gym that treats deferral as available whenever its acts are performed would still teach a pattern whose lawfulness in "
    "reality depends on facts the economic motive does not supply.",
    "Checked whether R4 L387 ('regulatory response criteria are hard floors') contradicts a Deviable class. It does not: deviation defers "
    "under required acts and never removes the mandated work. Checked the proposed rule: the deviation-with-notification structure "
    "survives, but the explanation sentence may not.",
    [IND_ECFR, "NPRM text (FR, primary)"],
    "Practice under 192.933(c) (what PHMSA accepts as 'cannot meet') is not visible in the text. The NPRM's final text is unknown.",
    "Adopt the three-class doctrine. Encode the inability or necessity condition as an adjudicated precondition, and tell gym designers "
    "deferral is not a free economic option. This feeds C122 and C123.")

# ---------------------------------------------------------------- C122
rec("C122", "PARTIALLY_SUPPORTED",
    "The design (Absolute, Deviable{rule, required_acts, condition, authority_role}, Economic; deviation as an effect; missing acts refused "
    "with 4xx DeviationPreconditionsUnmet and never fined; Live prepares the justification, the RegulatoryBasis reduced-pressure calculation "
    "and a 192.18 draft, with integrity_signoff and filing_claim false and the deferral choice on a DecisionCard that has no authorization "
    "field, R4 L145) is grounded. Its prototype automaton under-specifies the text, though. For a 192.933 condition whose schedule is not met, "
    "the act set is: Justification, with reasons and a public-safety case (192.933(c), always required); AND a temporary pressure reduction to "
    "a 192.933(a)(1)(i)(A)-(C) level or another action that ensures safety ((a)(1)(i)); AND a 192.18 notification if safety cannot be "
    "provided by reduction ((a)(1)(ii)); AND a notification with technical justification if the reduction exceeds 365 days ((a)(2)). The "
    "claim's 'passes through a pressure reduction or a notification' is too weak. Also, the condition (inability) must be adjudicated against "
    "sealed facts by the sim-regulator persona, for example whether crews, materials or access were really unavailable. Otherwise a "
    "boilerplate Justification is a gaming path. Rule levels need edition dates, because pending NPRM PHMSA-2025-0019 would remove the "
    "'PFP divided by 1.1' level and move the provisions to 192.714.",
    ["E121", "E074 (case row)", "E029", "E090",
     EC + "sec_192.933.txt (a)(1)-(2), (c), (d)(1)", EC + "sec_192.631.txt (d)(4), (j)(2)",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L145, L2041", NPRM],
    EXEC_ECFR,
    "Design-option contract: the need (C121), mechanism, dependencies, prototype, promotion ('zero constraints untyped') and retirement are "
    "present. Checking the automaton against 192.933's text found two omissions: the always-required (c) justification and the "
    "over-365-day notification. It also found that the notification in (a)(1)(ii) is conditional, not an alternative to pressure reduction. "
    "With these corrections and an adjudicated condition, the design matches the text.",
    "Alternative examined: model deviations as exogenous special-permit events (the claim rejects this for losing the agent's decision). "
    "Defeater found: the boilerplate-justification gaming path when the condition is checked only for presence.",
    [IND_ECFR, "A6 automaton-versus-text comparison (static)"],
    "No prototype has run. How a sim regulator should adjudicate inability is unspecified.",
    "Correct the registry rows and the automaton test before implementing. Give the sim-regulator persona a sealed-fact adjudication of the "
    "inability condition.")

# ---------------------------------------------------------------- C123
rec("C123", "HYPOTHESIS",
    "A conditional, untested risk. A reward-maximising policy will learn to push repair deferral to the maximum the Deviable class allows "
    "when three things hold together: (a) most sealed seeds have benign anomaly growth; (b) the throughput cost of the mandated temporary "
    "pressure reduction and required acts is lower than the cost of timely repair; and (c) scoring aggregates mean outcomes without tail "
    "(CVaR) or consequence-requirement columns. If C121's correction is adopted, so that deferral needs an adjudicated inability condition, "
    "most of the lever disappears.",
    ["E072", "E021 (case row)", "E121",
     "franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md L640-646, L676, L899 (exploitation detectors, scorecard columns)",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L1280-1290 ('Maintenance deferral flatters DCF'), L2041",
     EC + "sec_192.933.txt (a)(1)(i)"],
    None,
    "Causal contract: the mechanism (the optimiser exploits low-probability, high-consequence events that mean scoring underweights) is "
    "standard and plausible. The claim leaves out premise (b): deferral is not free, since 192.933(a)(1)(i) forces a pressure reduction that "
    "costs throughput. It also leaves out the dependence on whether deferral is condition-gated. No discriminating evidence exists, so this "
    "stays HYPOTHESIS. A focused test is feasible: a toy repair-timing MDP, or a gym campaign varying the sealed failure probability and the "
    "pressure-reduction cost, comparing deferral rates under mean versus CVaR or consequence-column scoring. It was not run, because without "
    "real gym parameters it would only restate the assumptions.",
    "Alternative: the suite gym contract's 'requirements decide; rewards train', multi-column scorecards and exploitation detectors (refining "
    "R4 §6.6) may already neutralise the risk. Whether they do depends on PQ-4 choices that have not been made.",
    ["P06-gym-note", "A6 static mechanism check"],
    "Magnitude unknown, and it depends entirely on the unmade reward design and the C121 condition encoding.",
    "List as a PQ-4 test case: include a deferral-exploitation probe in the gym's exploitation-detector suite. Do not treat it as an "
    "established failure mode.")

# ---------------------------------------------------------------- C124
rec("C124", "PARTIALLY_SUPPORTED",
    "Supported design: two shadow worlds, neither able to mint. ShadowPublic runs on public postings (18 CFR 284.13(d)(1) requires interstate "
    "pipelines to post 'the amount scheduled at each point or segment whenever capacity is scheduled' in downloadable formats; CER key-point "
    "data; Form 2/6). ShadowOperator runs read-only on operator extracts through a DMZ or diode (MP §31.3) and needs an owner outreach "
    "decision. Agent effects end as registered, hashed counterfactuals (INV-008's register-before-resolve), scored against what was then "
    "posted. Corrections: (1) 'the only evidence admissible for changing any live authority' overstates E123. franken_alignment's promotion "
    "track record lists 'confirmed clean effects, held effects, andon consumption caused, attack-conditioned results from shadow campaigns', "
    "so the live Propose-grade record of human-released agent effects also counts, family by family, with a model update resetting to a "
    "floor. (2) Prototype: Northern Border's free measured boundary is small. Recomputed, CER Monchy equals 20.4%, 22.2%, 13.9%, 13.0% and "
    "13.8% of NBPL (C000626) Form 2 p.520 receipts for 2021-2025, and averaged 0.40 Bcf/d over Jan-Sep 2026. CER files lag about 7-8 weeks "
    "(data to 2026-09-30, last modified 2026-11-18), so CER cannot resolve next-gas-day forecasts in near real time. On NBPL, about 78-87% of "
    "resolution must come from EBB scheduled quantities, which are scheduled, not measured, may be revised (284.13(d)(1) allows updates "
    "within ten business days after the month), and must be collected forward daily. Counterfactual compression choices cannot be resolved "
    "from public data at daily cadence. NBPL remains workable as an EBB-resolved forecasting prototype, if the resolution rule pins the "
    "posting cycle and vintage. For a prototype where a measured public series resolves most receipts, GTN is better: CER Kingsgate covers "
    "78.4-82.5% of GTN (C000516) p.520 receipts 2021-2025, and GTN posts on the same TC eConnects platform.",
    ["E051 (case row)", "E047 (case row)", "E050 (case row)", "E085", "E123", "E005 (case row)", "E058 (case row)", "E048", "E049 (case row)",
     "E065", "E102", "E103", "E104 (P04 results, reproduced)", "C084 (normalizer flag)",
     "franken_alignment/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md L572-574",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L608 (INV-008), L6995-7000",
     "franken_pipelines/planning/research/R6_public_data_catalog_us_canada.md L1318, L1505-1510",
     u18("284.13"), EC + "sec_284.13.txt (b), (d)(1)",
     "https://www.cer-rec.gc.ca/open/energy/throughput-capacity/foothills-throughput-and-capacity.csv -> " + RP + "/downloads/cer/foothills.csv",
     "https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/nightly/ferc2_xbrl.sqlite.zip -> " + RP + "/downloads/pudl/ferc2_xbrl.sqlite (tables identification_001_duration, gas_account_natural_gas_520_duration)",
     RP + "/nbpl_boundary_share_out.txt"],
    "python3 -I " + RP + "/scripts/nbpl_boundary_share.py <foothills.csv> <ferc2_xbrl.sqlite> (Monchy GJ/d summed by year / 1.055056 vs "
    "p.520 quantity_of_natural_gas_received_by_utility, latest publication); inline python3 -I and sqlite3 -readonly for Kingsgate vs GTN "
    "(C000516); curl -I on the CER CSV for Last-Modified; eCFR 284.13 fetch",
    "Design-option contract: the need (a path from gym scores to admissible evidence), the mechanism and the dependencies are stated, and the "
    "no-minter and DMZ/diode elements match MP §31.3. The normalizer's flag is confirmed by independent recomputation from freshly "
    "downloaded CER and PUDL files: the Monchy shares reproduce P04's to 0.1 percentage points. Using 'received for transmission' "
    "(1.1737e9 Dth in 2025) instead of total receipts gives 14.1% for 2025, so the conclusion is not sensitive to that choice. The p.520 "
    "receipts imply about 3.2 MMDth/d; whether that denominator counts some gas at more than one receipt point was not resolved, and it "
    "would need roughly 3.6x inflation to lift the 2025 share above 50%. 284.13(d)(1) "
    "supports daily EBB cadence. The 90-gas-day promotion threshold is reachable with forward collection.",
    "Alternative prototypes checked: GTN/Kingsgate (reproduced, ~80% CER coverage) and Alliance (87.3-89.8% per P04, not reproduced). Defeater "
    "to the 'only evidence admissible' wording: E123's own list. Data-access defeaters such as NAESB scraping limits (E049) and the archive "
    "depth on TC eConnects (E105) were not checked; forward collection avoids the archive question.",
    ["A6 numerical recomputation (fresh CER + PUDL downloads; same public sources as P04, independent computation)",
     "A6 re-read of E123 and MP", IND_ECFR],
    "EBB retrievability for automated daily collection is unverified. The p.520 denominator semantics are only partly understood. Alliance "
    "shares not reproduced.",
    "Keep the two-world shadow design. Reword 'only evidence admissible' to 'shadow plus live-Propose track record, family by family'. Make "
    "the ShadowPublic prototype EBB-resolved with pinned posting vintages, or move it to GTN, where CER measures most receipts.")

# ---------------------------------------------------------------- C125
rec("C125", "VERIFIED",
    "OPEN interpretive question, accurately quoted. Do system advice or directions to controllers fall under 192.631(b)(5) ('The roles, "
    "responsibilities and qualifications of others with the authority to direct or supersede the specific technical actions of a controller'; "
    "195.446(b)(5) for liquids)? If an operator adopts them, must its CRM procedures define the system's role, and do the change-management "
    "duties of 192.631(f) / 195.446(f) ('changes that could affect control room operations are coordinated with the control room "
    "personnel') apply to introducing the system? Applicability caveat: 192.631(a)(1)(ii) limits transmission control rooms without a "
    "compressor station to paragraphs (d), (i) and (j). Advice that cannot 'direct or supersede' (decision support only) is the "
    "conservative reading. Cheapest steps, in order: a human browser read of PHMSA's public CRM FAQs (phmsa.dot.gov blocks scripts), then "
    "counsel. A formal PHMSA interpretation request is now posted publicly with comment (91 FR 21973, 49 CFR 190, effective 2026-04-24), "
    "so filing one is itself an outreach decision for the owner.",
    ["E121", EC + "sec_192.631.txt (a)(1), (b)(5), (f)", EC + "sec_195.446.txt (b)(5), (f)",
     "https://www.federalregister.gov/api/v1/documents/2026-08060.json",
     "WebSearch: PHMSA CRM FAQ 'direct or supersede' (no FAQ text retrieved; PDF HTTP 403)"],
    EXEC_ECFR,
    "Question contract: why it is pivotal (it gates any operator pilot), what the answer changes (CRM procedure scope and a role caveat) and "
    "the cheapest step are present. The quotes are exact. The materiality split (low for M0-M2, high for pilots) is correct because "
    "192.631 binds operators, not this system, until an operator adopts it.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. Two web searches found no PHMSA interpretation on advisory software under (b)(5), and the FAQ PDF "
    "could not be fetched.",
    [IND_ECFR, "A6 web check (negative, bounded)"],
    "PHMSA FAQs and enforcement practice unread.",
    "Log as OPEN (owner, counsel). In the meantime, design live outputs as decision support that cannot direct or supersede a controller, "
    "and note the public-posting consequence of seeking a formal interpretation.")

# ---------------------------------------------------------------- C126
rec("C126", "VERIFIED",
    "OPEN interpretive question, accurately quoted and sharpened. Is an agent-prepared work product that feeds the 192.933 classification "
    "part of a 'covered task'? 192.801(b) defines a covered task as 'an activity, identified by the operator', that '(1) Is performed on a "
    "pipeline facility; (2) Is an operations or maintenance task; (3) Is performed as a requirement of this part; and (4) Affects the "
    "operation or integrity of the pipeline', and Subpart N qualifies 'individuals' (192.801(a)). 192.805(c) allows non-qualified "
    "individuals to perform a covered task 'if directed and observed by an individual that is qualified'. Whatever the OQ answer, two other "
    "rules attach human review to the same work product: 192.712(f) ('Analyses conducted in accordance with this section must be reviewed "
    "and confirmed by a subject matter expert') and 192.933(d)(1)(vi) ('the person designated by the operator to evaluate the assessment "
    "results'). The OQ question therefore decides OQ-program scope, not whether a qualified human must confirm the analysis.",
    ["E121", EC + "sec_192.801.txt", EC + "sec_192.803.txt", EC + "sec_192.805.txt", EC + "sec_192.712.txt (f)",
     EC + "sec_192.933.txt (d)(1)(vi)"],
    EXEC_ECFR,
    "Question contract met. The quotes are exact: 192.803 'Evaluation ... Observation during ... Simulations' and 192.805(c). The added "
    "192.712(f) and 192.933(d)(1)(vi) text narrows what the answer can change, because human SME confirmation is already required.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. I examined 192.801-192.805, 192.712(f) and 192.933(d)(1)(vi). The 'performed on a pipeline "
    "facility' element may exclude office analysis, but that is the interpretive question itself.",
    [IND_ECFR],
    "Interpretive; PHMSA OQ FAQs unread.",
    "Log as OPEN (owner, counsel). Design agent integrity analyses as SME-confirmed drafts under 192.712(f) in any operator pilot.")

# ---------------------------------------------------------------- C127
rec("C127", "VERIFIED",
    "OPEN interpretive question, accurately quoted and narrowed. 18 CFR 388.113(h)(2) requires an NDA from 'Any individual who requests "
    "information pursuant to paragraph (g)(5)' (that is, CEII obtained from FERC), with terms that include 'CEII will only be used for the "
    "purpose for which it was requested; CEII may only be discussed with authorized recipients; CEII must be kept in a secure place'. "
    "388.113(c)(2) defines CEII as 'specific engineering, vulnerability, or detailed design information about proposed or existing critical "
    "infrastructure' that, among other things, '(ii) Could be useful to a person in planning an attack on critical infrastructure'. The "
    "pivotal sub-question is whether processing FERC-obtained CEII through an agent whose model runs at a third-party provider counts as "
    "discussion with, or exposure to, non-authorized recipients, or as a non-secure place. CEII-like data supplied directly by an operator in "
    "a ShadowOperator engagement falls under that engagement's own agreements, not the FERC NDA terms.",
    ["E099", "E052 (case row)", EC + "sec_388.113.txt (c)(2), (g)(5), (h)(2)", EC + "versions_18_388.json (last amended 2020-02-25)",
     "franken_pipelines/planning/research/R6_public_data_catalog_us_canada.md L336-345"],
    EXEC_ECFR,
    "Question contract met. Quotes exact; the definition's ellipsis omits element (i), which does not distort it. R6 L342 confirms the "
    "(g)(5) request-plus-NDA route. The narrowing matters: the NDA terms govern FERC-sourced CEII only.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. I examined 388.113(c), (g)(5), (h) and R6 §3.13. Defeater to the scope: operator-sourced "
    "engineering data is outside (h)(2), so the claim's scope ('any engagement admitting CEII') is too broad.",
    [IND_ECFR, "A6 re-read of R6 §3.13"],
    "Interpretive. TSA Sensitive Security Information rules may also apply to operator data; they were not examined.",
    "Log as OPEN (owner, counsel). Keep R6's default ('for a public gym, assume CEII is unavailable'). If CEII is ever admitted, bind it to "
    "self-hosted or contractually authorized processing (C128).")

# ---------------------------------------------------------------- C128
rec("C128", "VERIFIED",
    "Design option, grounded. Mining's sealed worlds are generated from seeded truth (MP §33.3, L7207-7234), so INV-007 ('Confidentiality is "
    "monotone: derived >= join of inputs', L607) never had to cover a world's own confidentiality. Pipeline worlds may be calibrated from "
    "restricted inputs. Require: a ScenarioPack confidentiality class at least the join of its calibration inputs, which means declaring "
    "scenario packs as derived objects under INV-007; a purpose caveat on CEII-derived bytes reflecting the 388.113(h)(2) NDA terms where "
    "CEII came from FERC; and public leaderboards, replay bundles and robot-docs examples that admit only Public-class worlds. The default "
    "stays R6 L345: 'for a public gym, assume CEII is unavailable'.",
    ["E085", "E031", "E052 (case row)", "E099",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L607, L7207-7234",
     "franken_pipelines/planning/research/R6_public_data_catalog_us_canada.md L345",
     EC + "sec_388.113.txt (h)(2)"],
    EXEC_ECFR,
    "Design-option contract: the need (calibrated worlds can carry restricted bytes into public exports), mechanism (taint field plus the "
    "INV-007 lattice), prototype (export fuzz), promotion (zero non-public bytes) and retirement (default Public) are present. The premise "
    "about mining's worlds is confirmed by MP §33.3. The claim's own alternative check (INV-007 covers it if packs are declared derived) is "
    "correct and identifies the increment.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. I examined MP INV-007 and §33.3 and R6 §3.13.",
    ["P06-design", "A6 re-read of MP/R6", IND_ECFR],
    "None material. Low-medium materiality, as stated.",
    "Declare ScenarioPack a derived object under INV-007 and extend the export fuzz test to leaderboards and replay bundles.")

# ---------------------------------------------------------------- C129
rec("C129", "PARTIALLY_SUPPORTED",
    "Supported part of the competent null: the mining/FSS plane model needs no pipeline addition for live physical actuation (INV-011, "
    "NONGOAL-002, the HumanAuthorityToken), for OQ feasibility of prepared work (the G-MUST-3 analogue, R4 L590-591), or for OT security, "
    "conditionally, because the current TSA directive text was not read. The null clearly fails for sim authority (mining has no gym; R4 "
    "leaves OPEN-P-1) and for the lawful-deviation class (C121). For four further cases, the mechanism transplants and the pipeline "
    "content is new, so they are partly covered rather than refuted. Regulatory basis: R4 L387's 'regulatory response criteria are hard "
    "floors ... may only add digs' and mining's side-by-side measures (R4 L348-349) cover half; the input-basis separation (C120) is new. "
    "Standards of Conduct: MP §30.4 'MNPI and venture walls bind agent sessions' (L6829) supplies the wall mechanism; the transmission and "
    "marketing wall and its consequence for single-principal autonomy are new, and apply only to interstate Part 284 pipelines with marketing "
    "affiliates (358.1(a)). Legal-limit knowledge state and world taint are also partly covered. Corrected count: the null is refuted for 2 "
    "boundary cases and partly fails for 4, not refuted for 4.",
    ["E085", "E122 (case row; TSA text not read by auditor)", "E090", "E124",
     "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md L426, L602, L607, L611, L2523, L6818-6834, L6995-7021",
     "franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md L348-349, L385-388, L590-591, L2066-2071",
     u18("358.1"), u18("358.2"), u18("358.3"), u18("358.5"), u18("358.6"),
     EC + "sec_358.1.txt", EC + "sec_358.2.txt", EC + "sec_358.3.txt", EC + "sec_358.5.txt", EC + "sec_358.6.txt",
     EC + "versions_18_358.json"],
    EXEC_ECFR,
    "Deductive contract: the conclusion depends on the supporting claims, which were audited here and in B3 (C004, not in this batch). "
    "C049 and C117 support the sim-authority failure. C121 supports the lawful-deviation failure, with its correction. C120 supports a "
    "partial failure for the regulatory basis, since R4 L387 already supplies the floor doctrine. For Standards of Conduct, the Part 358 "
    "texts were re-read: 358.2(b), (c); 358.3(d), (i) 'employee, contractor, consultant or agent'; 358.5(b)(1)-(2); 358.6(a) 'using anyone as "
    "a conduit'. They support a new pipeline wall, but MP L6829 already makes walls bind agents, so the mechanism is not new. Part 358 has "
    "been unchanged within the versioner window since 2017-01-03.",
    "The competent null was tested case by case against the mining text, and mining has more coverage than the claim credits (L6829 walls; "
    "R4 L387 floors). Defeater for the 'refuted for four' wording only.",
    ["P06-competent-null-check", IND_ECFR, "A6 re-read of MP/R4 coverage"],
    "TSA directive text unread, so the OT-security leg is conditional. C004 audited outside this batch.",
    "Frame the authority chapter as 'transplant verbatim: actuation, token, OQ feasibility; transplant mechanism and add pipeline "
    "content: walls (SoC), regulatory basis, legal-limit state, taint; genuinely new: sim authority, lawful deviation'.")

assert len(R) == 19, len(R)
with open(OUT, "w", encoding="utf-8") as f:
    for r in R:
        f.write(json.dumps(r, ensure_ascii=False) + "\n")
print("wrote", len(R), "records to", OUT)
