"""Writes the B1-gym-scoring audit JSONL (auditor-A1). Usage: python3 -I write_audit_jsonl.py <out.jsonl> <ts>"""
import json
import sys

OUT, TS = sys.argv[1], sys.argv[2]
RUN = "20261127T235105Z"
BATCH = "B1-gym-scoring"
FM = "/Users/jemanuel/projects/franken_mining"
GEN = FM + "/crates/fmine-gen/src"
REPRO = "/Users/jemanuel/projects/franken_pipelines/planning/mor/.mor/run-20261127T235105Z/repro/B1-gym-scoring"
PL = "/Users/jemanuel/projects/franken_pipelines"
RR4 = "/Users/jemanuel/projects/franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md"
PR4 = PL + "/planning/research/R4_mining_partIII_b_transplants.md"
DR = PL + "/deep-research-result-chatgpt.md"
MP = FM + "/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md"
RUST_CMD = (
    "cd " + REPRO + "/scripts/rust_repro && CARGO_TARGET_DIR=<scratchpad>/mor_audit/B1-target "
    "cargo test --release -p seedinv -- --nocapture --test-threads=1 (rch cargo shim); refusal log at "
    + REPRO + "/rust_repro_run.log"
)
RUST_RESULT = open(REPRO + "/rust_repro_summary.txt").read().strip()

R = []


def rec(cid, outcome, corrected, evidence, execution, resolution, alt, indep, unc, impact):
    R.append({
        "run_id": RUN,
        "audit_id": f"A-{BATCH}-{cid}",
        "claim_id": cid,
        "auditor": "auditor-A1",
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


ECFR = REPRO + "/downloads/ecfr_t{}_{}.txt"
ECFR_CMD = "python3 -I " + REPRO + "/scripts/fetch_ecfr.py " + REPRO + "/downloads (eCFR versioner API, content date 2026-11-25)"

# ---------------------------------------------------------------- C005
rec(
    "C005", "PARTIALLY_SUPPORTED",
    "For interstate natural-gas pipelines, a gym money score that credits physical improvements directly would credit cash "
    "the owner does not keep. Re-fetched 18 CFR text: a pipeline may include transportation penalties 'only to the extent "
    "necessary to prevent the impairment of reliable service' and 'may not retain net penalty revenues, but must credit them "
    "to shippers' (284.12(b)(2)(v)); 'Unless otherwise agreed by the pipeline', net proceeds of a capacity release are "
    "'credited to the releasing shipper's reservation charge' (284.8(f)); increased rates found not justified, or approved "
    "for refund in a settlement, are refunded with interest at an average prime rate compounded quarterly (154.501(a),(d)). "
    "Fuel/L&U tracker true-ups remain [FACT-U] and tariff-specific. So every money column should be computed through a "
    "contract/tariff/regulatory value-capture ledger and carry that provenance. Physical KPIs stay as separate columns: they "
    "serve the owner's stated 'most productive use' value, but they are never summed into money. The cited pass-through "
    "rules are NGA Part 154/284 gas rules. Liquids (ICA), intrastate and non-jurisdictional gathering need their own capture "
    "rules, so 'across all regulated segments' holds for the principle, not for the cited rules.",
    ["E099 (re-fetched: " + ECFR.format(18, "284.12") + ", " + ECFR.format(18, "284.8") + ", " + ECFR.format(18, "154.501") + ")",
     "E064: " + DR + " L333", "E089: " + DR + " L22", "E008: " + PR4 + " L835-840",
     "E041: " + PL + "/planning/research/R5_franken_accounting_fit.md L831-842 (rows 16, 17, 27), L845 (row 30)",
     "E067: " + PL + "/deep_research_prompt.md L7 (the quoted question is on L7, not L9)",
     "MOR_CASE.md Project Identity (owner values)"],
    ECFR_CMD,
    "The three regulatory premises are verbatim in current eCFR text. The tracker premise is still FACT-U. The deductive core "
    "holds: if a score measures owner-captured value, it must net out flows that law or contract assigns to others. 'Only if' "
    "is sound for a money column. It is not a reason to drop physical columns. The P03 adversarial test (an OFO-maximising agent "
    "gains nothing against a null arm) needs a gym and was not run.",
    "(a) Gathering under fee-based or POP contracts: capture is set by contract, which narrows the regulatory part but not the "
    "principle. (b) Fixed in-kind retention without a tracker lets the pipeline keep fuel savings, which shows capture is "
    "tariff-specific rather than refuting it. (c) The 284.8(f) 'unless otherwise agreed by the pipeline' carve-out means "
    "release capture is contract-dependent. No source was found that treats physical savings as equal to captured value.",
    ["regulatory-text-refetch (eCFR API, independent fetch)", "digest-and-DR-mechanism (shared with the P00 path)"],
    "Tracker existence and terms per pipeline (eTariff) were not checked. Negotiated and discounted rate capture is unmodelled. "
    "Liquids, intrastate and gathering capture rules were not checked.",
    "The scorecard needs a value-capture ledger with per-flow provenance and segment-specific capture rule packs. Physical KPIs "
    "are separate columns.",
)

# ---------------------------------------------------------------- C016
rec(
    "C016", "VERIFIED",
    "SealKey::mint (pub(crate), seal.rs:55-63) derives the seal secret as blake3('FMINE-SEAL-V1:' || seed_root.to_le_bytes() "
    "|| harness_tag). The u64 is the harness's own seed argument. For ScoringHarness::new(seed_root, harness_tag) (pub, "
    "harness.rs:85-89) that seed is independent of the world seed passed to generate_*, and the tag is caller-chosen. "
    "JuniorScoringHarness::new(seed_root) (pub, junior.rs:348-352) fixes the tag to the literal 'bd-350-s5-junior-harness'. "
    "At every in-repo call site the tag is a string literal and the harness seed is a source constant. Every "
    "JuniorScoringHarness call site passes the campaign's cfg.seed_root, which the public SealedTruth::seed_root() "
    "(seal.rs:110-114) returns. So the secret has at most 64 bits of secret input, and none against a reader of the source. "
    "Under the junior convention, knowing a world's seed is enough to construct a harness holding the same key. ScoringHarness "
    "also exposes pub open_geology_truth, open_cu_au_truth and open_mill_balance_truth (harness.rs:113-153), so a "
    "reconstructed harness reads those truths directly.",
    ["E078", "E013", GEN + "/seal.rs:48-131", GEN + "/harness.rs:76-153, 258-292", GEN + "/junior.rs:340-392, 1084-1189",
     "call sites: " + GEN + "/cu_au_world.rs:449, mill_balance.rs:361-363, geology.rs:379; " + FM + "/crates/fmine-gen/tests/gate_plumb_e3.rs:205,330; gate_plumb_e5.rs:133; " + FM + "/crates/fmine-verify/tests/gate_touch_01.rs:284; " + FM + "/crates/xtask/tests/drill_release.rs:488",
     FM + "/crates/xtask/src/oracle.rs:1-33 (GATE-ORACLE-01)", "franken_mining git HEAD 408f1e12; target files clean in git status"],
    "Static only: rg over franken_mining for every SealKey::mint, ScoringHarness::new and JuniorScoringHarness::new call site. No build for this claim.",
    "The derivation, the public seed accessor and the constant tag match the code exactly. Equal (seed, tag) gives an equal key, "
    "because blake3 is deterministic and SealedTruth::open compares sha256 key commitments (seal.rs:123-130). The repo's own "
    "tests rely on this: harness.rs:261-262 (h1 and h2 with the same seed and tag), junior.rs:1088-1089, and junior.rs:1144 "
    "(an intruder with seed+1 is refused).",
    "GATE-ORACLE-01 keeps fmine-gen out of production dependency closures, so production engines cannot call these constructors. "
    "Non-production code can: tests, or an evaluand's scratch crate. This defeats the claim for mining's own non-adversarial use, "
    "which the claim already scopes out, but not for an adversarial gym.",
    ["direct-code-read (auditor-A1, independent re-read of the same files P00/P01 read)"],
    "Low. Out-of-repo harness seeds or tags are not visible to this audit.",
    "Do not lift SealKey::mint into the gym. Seal secrets should come from OS entropy and be held only by the scorer.",
)

# ---------------------------------------------------------------- C017
rec(
    "C017", "PARTIALLY_SUPPORTED",
    "The enumeration premise holds: when a world's generation seed is small or conventional, a source reader can recover it "
    "by enumeration. A consistency check on the truck-scale identity over 4 periods singles out the true seed (toy run in "
    "execution). But the narrowed requirement targets the wrong secret. In fmine-gen the observations already carry seed_root "
    "(C027), so no enumeration is needed. The C028 attack also recovers truth without ever opening the seal, so a strong "
    "seal secret alone does not help. The gym requirement must cover every RNG key that drives truth in confirmation "
    "worlds, as well as the seal secret: each must be high-entropy (OS entropy), held only by the scorer, and absent from or "
    "underivable from observations and scenario metadata. Philox RngKey.seed_root is a u64, so generation-seed entropy is capped "
    "at 64 bits. That is infeasible for a sandboxed evaluand to search, but it is not a cryptographic margin (2^64 is about "
    "1.8e19 trials). Confirmation keys should therefore fold in a >=128-bit OS-entropy nonce, as review.rs does for "
    "commitments. Seeds from a small or conventional set (committed constants such as 4242 or 20_260_511 + offset) are "
    "trivially enumerable.",
    ["E078", "E072 (" + RR4 + " L656-662, §6.4)", "E013", GEN + "/worlds.rs:141-149, 209-294", GEN + "/seal.rs:55-63",
     FM + "/crates/fmine-gen/tests/gate_plumb_e5.rs:35 (committed seed base 20_260_511)", REPRO + "/scripts/seed_enumeration_toy.py (log " + REPRO + "/seed_enumeration_toy.log)", FM + "/crates/fmine-core/src/rand.rs:38-73 (u64 seed_root folded by BLAKE3)", GEN + "/review.rs:321-345",
     "prepared, not run: " + REPRO + "/scripts/rust_repro/seedinv/tests/repro.rs::seed_enumeration_when_seed_hidden"],
    "python3 -I " + REPRO + "/scripts/seed_enumeration_toy.py -> 'enumerated 65536 seeds in 0.95s (1.45e-05 s/candidate, 1 thread); hits=[4242]; extrapolated 1-thread python time: 2^32=0.7 days, 2^64=8.48e+06 years'. Attempted real-generator Rust test: " + RUST_CMD + ". " + RUST_RESULT,
    "The conditional enumeration claim is confirmed by the toy, which uses the same observation equations with a stand-in PRNG; "
    "the consistency test yields a unique hit. The real-generator Rust run was prepared but rch refused to place it. The narrowing ('seal secret "
    "independent of scenario seeds and held server-side') is necessary but not sufficient: the shortest exploit path skips the "
    "seal entirely. Refining R4 §6.4 already says the seed root must be held server-side and never derivable from scenario "
    "metadata, which is closer to the right requirement than this claim's narrowing.",
    "If confirmation seeds are uniformly random 64-bit values that observations do not carry, enumeration is impractical "
    "(see the extrapolation in execution). The defect is then only the visible seed and the exposed generator (C027, C028), "
    "not the hash.",
    ["toy-enumeration (auditor-A1, stand-in PRNG)", "direct-code-read"],
    "Timings are single-threaded Python with a stand-in PRNG. Compiled or parallel search would be orders of magnitude faster. "
    "The real-generator run is pending rch capacity.",
    "The plan text should say: 'confirmation-world generation seeds and seal secrets are drawn from OS entropy after commit, held "
    "only by the scorer, never present in observations', with a leakage test.",
)

# ---------------------------------------------------------------- C021
rec(
    "C021", "PARTIALLY_SUPPORTED",
    "A registered, time-sealed forecast track scored on later-published public observables is a sound gym component. "
    "Examples: EBB scheduled quantities and OAC (284.13 postings), CER daily key-point throughput, next Form 2/3-Q values "
    "(p.520, p.508, p.518), Form 549B quarterly contracts, and Form 6 Page 700 values. Re-querying the P04 PUDL file confirms "
    "feasibility: 104-107 Form 2 respondents per year for 2021-2025 have annual p.520 rows. The LAUF-from-shippers field is "
    "populated in 49-53 rows a year and the compressor-fuel field in 150-159. It is not the only score component that touches "
    "reality: R4 §9.5(5) proposes a public-data reproduction lane, though that lane can be gamed by lookup. It resists leakage "
    "only if three rules hold: (1) each forecast is registered before the observable's earliest public availability, such as "
    "the EBB posting or the eLibrary filing, not before the scorer ingests it; (2) the resolving data vintage is declared in "
    "advance, because Form 2 resubmissions exist (E103); (3) the agent cannot influence the observable. It measures "
    "forecasting skill, not management skill, and A-03 stays a HYPOTHESIS. 'Page 700 test status' is undefined in the sources "
    "and should be replaced by named Page 700 values.",
    ["E005", "E086", "E047 (" + PL + "/planning/research/R6_public_data_catalog_us_canada.md L80, L1295-1297)",
     "E051", "E031", "E013", "E034", "E103 (re-queried read-only: <scratchpad>/mor_repro/P04-VOI-wedge-and-data/dl_pudl/ferc2_xbrl.sqlite, table gas_account_natural_gas_520_duration)",
     PL + "/planning/research/R6_public_data_catalog_us_canada.md L65, L100, L189, L209 (Page 700, 549B, April due dates)", PR4 + " L2043-2045 (§9.5(5))"],
    "python3 -I sqlite3 read-only query: count distinct entity_id and non-null LAUF/fuel fields per report year for "
    "calendar-year p.520 rows. Result per year (respondents, LAUF rows, fuel rows): 2021 (104, 49, 150), 2022 (106, 51, 159), "
    "2023 (105, 49, 158), 2024 (107, 53, 157), 2025 (107, 53, 158).",
    "Need, mechanism (register-before-resolve), dependencies (EBB archive, forecast ledger, rider ruling) and the "
    "promotion/retirement thresholds are stated and coherent. Data feasibility holds for Form 2 p.520. Two parts of the claim "
    "are overstated: 'only' component touching reality, and 'no ... leakage can reach it' without a rule tying the "
    "registration deadline to earliest public availability.",
    "(a) Persistence-dominated observables: the claim's own retirement rule handles this. (b) Lookup leakage when the "
    "registration window overlaps publication: a real path, closed by rule (1). (c) Resubmitted or revised filings: closed by "
    "rule (2). (d) The E034 license rider on 'evaluation harness' use is a gating dependency the claim already lists.",
    ["pudl-requery (same file P04 downloaded; independent query)", "digest-read"],
    "EBB and CER posting latencies were not measured. Whether p.520 LAUF is populated for enough respondents to separate "
    "forecasters is untested (only about half the rows carry the LAUF field).",
    "Keep the forecast track as the first reality-scored track. Specify the registration cutoff against earliest public "
    "availability and pin the resolving vintage.",
)

# ---------------------------------------------------------------- C027
rec(
    "C027", "VERIFIED",
    "Exact as stated at franken_mining HEAD 408f1e12. OpenPitAuObservations has pub seed_root and pub condition: WorldCondition "
    "(worlds.rs:142-149, filled at :279-285, including IdentifiabilityProbe). generate_open_pit_au_raw is a deterministic "
    "function of (seed_root, cfg) with one Philox stream keyed by RngKey{seed_root, partition 0x4745_4E31, domain 1, "
    "var_group 1, realization 0, brick 0} (worlds.rs:209-221). fmine_core::rand::{RngKey, PhiloxStream} and "
    "det::{exp, norm_ppf} are public (lib.rs:7,11; rand.rs:40,78,87,109; det.rs:12,316). Refinement: junior.rs's fix is "
    "partial. Its packet carries no seed_root or class name, but doc_id 'SYN-JUN-DOC-{doc_seq:04}' is assigned class-major in "
    "canonical class order (junior.rs:362-376, 592). Once replicates_per_class is known, the seeded class follows from the doc "
    "number, and the forbidden-token test (junior.rs:1170-1187) checks only Debug substrings. review.rs's nonce-keyed shuffle "
    "and indistinguishable build log (review.rs:595, 704; tests :1258, :1323) are the stronger precedent.",
    ["E078", "E013", GEN + "/worlds.rs:130-294", FM + "/crates/fmine-core/src/lib.rs:1-26", FM + "/crates/fmine-core/src/rand.rs:38-132",
     FM + "/crates/fmine-core/src/det.rs:12,316", GEN + "/junior.rs:94-141, 355-392, 583-592, 1137-1189", GEN + "/review.rs:321-345, 595-704, 1258, 1323",
     FM + "/crates/fmine-gen/CONTRACT.md §1-§6"],
    "Static re-read (rg for 'pub seed_root' and 'pub condition'; line-numbered reads at HEAD 408f1e12).",
    "The claim's refutation test fails: grep confirms 'pub seed_root' and 'pub condition' in OpenPitAuObservations at HEAD. "
    "The inference about junior and review is right in direction but overstates junior's fix.",
    "GATE-ORACLE-01 (xtask/src/oracle.rs:26-33) bars fmine-gen from production closures, but fmine-core's Philox and det "
    "functions are production substrate and the generator is about 85 readable source lines. It does not defeat the claim for "
    "a source-reading evaluand.",
    ["direct-code-read"],
    "Low.",
    "Use review.rs (OS nonce plus nonce-keyed shuffle plus an indistinguishability test) as the precedent, not harness.rs or "
    "worlds.rs. Do not adopt junior's token test as the sole gate.",
)

# ---------------------------------------------------------------- C028
rec(
    "C028", "VERIFIED",
    "Confirmed by an exact algebraic trace of the real generator (worlds.rs:227-260) and by re-running P01's toy. A source-reading evaluand that sees only OpenPitAuObservations can recompute the "
    "Philox draws from the visible seed_root, using only public fmine-core APIs and constants read from worlds.rs. It can then "
    "fit log(truck) - 0.06*z_tonnes = c + sigma*z_truck to recover sigma, and set true contained Au = refinery / "
    "(nominal_recovery * exp(0.25*sigma*z_ref)), recovering truth to machine precision without opening the seal. It can also "
    "branch on the visible condition label. Type privacy of SealedTruth<T> does not prevent this. The P01 toy (Python PRNG) "
    "reproduces exactly: sigma 0.020000000000, max relative error 6.96e-16, honest relative RMSE 4.23e-03. The attacker needs no "
    "re-implementation, because it can call the same public PhiloxStream and det functions, so the real-generator result "
    "differs from the toy only by floating-point rounding. A Rust test against byte-identical worlds.rs and fmine-core is "
    "prepared but was not run (rch had no admissible worker).",
    ["E078", "E092 (re-run: " + REPRO + "/scripts/p01_seed_inversion_copy.py, log " + REPRO + "/p01_toy_rerun.log)", "E013", "E072",
     GEN + "/worlds.rs:202-294 (copied byte-identically, sha256 087b1cc7...)", GEN + "/harness.rs:300-320 (honest estimator)",
     "prepared, not run: " + REPRO + "/scripts/rust_repro/seedinv/src/lib.rs, tests/repro.rs::seed_inversion_against_real_generator", REPRO + "/rust_repro_run.log"],
    "(1) python3 -I " + REPRO + "/scripts/p01_seed_inversion_copy.py -> 'recovered sigma=0.020000000000 (true 0.02); attack max rel error=6.96e-16; honest estimator (worlds.rs test method) rel RMSE=4.23e-03'. (2) attempted " + RUST_CMD + ". " + RUST_RESULT,
    "Both stated premises (visible seed; public, deterministic generator) hold in code (C027). The equations the toy uses match "
    "worlds.rs:242-260 term by term (draw order and constants 0.06, 0.12, 0.25*sigma, nominal_recovery 0.90). The claim's refutation conditions (observations stop exposing seed_root or "
    "condition; generator unreachable) do not hold at HEAD.",
    "(a) Later mining modules (review.rs OS nonces) avoid the pattern, but harness.rs and worlds.rs, the cited precedent, do "
    "not. (b) A server-side seed closes the path only if observations also stop carrying it. (c) GATE-ORACLE-01 does not stop "
    "it: the attack needs only fmine-core plus source reading.",
    ["toy-rerun (P01 script; not independent of P01's algebra)", "direct-code-read (independent trace of worlds.rs by auditor-A1)"],
    "The real-generator run is pending rch capacity. The attack is specific to the Open-Pit Au world shape. Other fmine-gen worlds (geology, cu_au, mill_balance) were not "
    "attacked, though they share the seed-keyed Philox pattern.",
    "Treat as decided: a pipeline gym must not transplant the harness.rs/worlds.rs shape. Use the omniscient-adversary test "
    "(C029 rule 5) as a gate.",
)

# ---------------------------------------------------------------- C029
rec(
    "C029", "PARTIALLY_SUPPORTED",
    "The five structural rules close the demonstrated paths (C016, C027, C028) and should be adopted, with three corrections. "
    "(1) Rule 1's gate should not be junior.rs's forbidden-token test, which checks Debug substrings only and misses ordinal "
    "leakage such as junior's class-major doc numbering. Use review.rs's nonce-keyed shuffle and indistinguishable-log tests "
    "(review.rs:595, 704; tests :1258, :1323) plus the omniscient-adversary arm. (2) Rule 2 applies to world-generation seeds "
    "as well as keys. Because frankensim's Five Explicits require seeds to be explicit for replay, OS-entropy confirmation "
    "seeds should be committed by hash before the run and revealed after campaign close, so receipts stay replayable. (3) "
    "Rule 5's 'noise floor' must be a stated estimator bound, such as the honest estimator's RMSE or a posterior/CRLB "
    "computed without the seed, with a one-sided test at the campaign's alpha. Against the demonstrated leak the margin is "
    "huge (about 1e-15 versus about 4e-3 relative), but partial leaks need the statistical test.",
    ["E078", "E013", "E072 (" + RR4 + " L626-641, L656-662, L672-685)", "E031", "E092", GEN + "/junior.rs:362-376, 592, 1170-1187",
     GEN + "/review.rs:9, 321-345, 595, 704, 1258, 1323", "E022 (Five Explicits, as digested)"],
    "None beyond C028's toy re-run (the harness.rs shape reaches machine precision). Rules 1-3 were not prototyped.",
    "Need and mechanism are verified (C027, C028, C016). Dependencies (suite sealed families and alpha-spending, the shared "
    "contract crate) are stated. Prototype, promotion and retirement thresholds are stated. The weaknesses are the choice of "
    "gate in rule 1 and the missing replay and reveal step.",
    "Rule 3's separate host could be dropped for local self-evaluation, as the claim says. Determinism is not an alternative "
    "to secrecy, but commit-reveal reconciles the two.",
    ["direct-code-read", "toy-rerun (for the path being closed)"],
    "The cost of rule 3 depends on the deployment, which the owner has not stated.",
    "Adopt the rules, with review.rs's pattern as the precedent and commit-reveal for confirmation seeds.",
)

# ---------------------------------------------------------------- C030
rec(
    "C030", "VERIFIED",
    "If an agent-callable forward-simulation or branch tool runs on the same seeded truth world as the episode, and the "
    "exogenous streams do not depend on the agent's actions, the tool returns the realised exogenous future. The agent can "
    "then act with hindsight. Exposing robotics' snapshot/restore to the actor has the same effect. The suite's determinism "
    "contract makes this the default. fmine-gen documents bit-identical replay for identical (seed_root, config, condition), "
    "and its streams are counter-based Philox keyed by a 6-tuple, so exogenous draws need not depend on agent actions. FA "
    "counterfactual branches are book branches. They leak only if branch outcomes are filled from the truth simulator.",
    ["E072 (" + RR4 + " L626: VecEnv snapshot/restore; L635: access classes E-8)", "E012", "E088 (" + PL + "/planning/research/R5_franken_accounting_fit.md L46, row A6)",
     FM + "/crates/fmine-gen/CONTRACT.md §4 Reproducibility, §6", FM + "/crates/fmine-core/src/rand.rs:38-113", PL + "/planning/research/R3_mining_partIII_a_transplants.md L1309-1318 (Linepack doctrine)"],
    None,
    "Deductive, from determinism plus a shared seed. Same seed and identical stepping give the same exogenous realisation; "
    "fmine-gen's own replay test (harness.rs:258-292) asserts bit-identical regeneration. The refutation condition is a plan with no "
    "forward-simulation verb bound to the truth world. No plan exists yet, so the conditional stands.",
    "Branches that re-draw exogenous streams remove realised-future leakage but still expose the truth model's structure, "
    "which is the claim's own point toward C031. Robotics E-8 access classes would cover snapshot/restore if they were applied "
    "to the API surface; E072 does not state that they are.",
    ["deductive-from-code-contract", "digest-read"],
    "Low.",
    "The plan must bind agent tools to a belief world (C031) or to re-drawn streams.",
)

# ---------------------------------------------------------------- C031
rec(
    "C031", "VERIFIED",
    "Making the Shadow split a type and crate boundary is a sound way to close C030. Agent tools run on a BeliefWorld built "
    "only from agent-visible data and the agent's own model, with independent seeding. No TruthWorld handle is reachable from "
    "agent-tool crates. Snapshot, restore and fork on truth are evaluation-only. Mining's GATE-ORACLE-01 is a direct "
    "precedent for enforcement: a cargo-tree check that no production closure reaches an oracle crate. The type boundary "
    "must be paired with independent seeding, because C028 shows type privacy alone fails when seeds or generators are "
    "shared. Promotion and test thresholds are still missing.",
    ["E072 (" + RR4 + " L626, L635, L679 Shadow row)", "E012", "E031", FM + "/crates/xtask/src/oracle.rs:1-33", GEN + "/seal.rs:1-20 (type-privacy doctests)"],
    None,
    "The need comes from C030, which is verified. The mechanism uses precedents that exist in code. The assumption that a "
    "belief model can serve agent tools adequately is the Shadow principle E072 already adopts. A design option without "
    "thresholds is a remaining gap, not a defeater.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: checked whether E072 or mining already enforce truth-handle unreachability for agent "
    "tools (they enforce it only for oracle crates versus production crates), and whether a belief world defeats decision "
    "support (it does not; E072 adopts it).",
    ["direct-code-read (GATE-ORACLE-01)", "digest-read"],
    "The cost of keeping a belief model useful for scheduling tools is unmeasured.",
    "Add a GATE-ORACLE-style closure check: agent-tool crates never depend on truth-world crates.",
)

# ---------------------------------------------------------------- C032
rec(
    "C032", "VERIFIED",
    "Score a finite-horizon episode on books-based economics up to T with no terminal valuation, and an agent gains by "
    "shifting cost or liability past T and pulling value forward. E072's refining-adapted economic score is 'gross margin, "
    "EBITDA or ROIC through FA-style books'. Its action set includes 'maintenance deferrals', and it has no terminal-value "
    "term. Scope note: if regulatory deadlines are hard constraints (R4 §9.5(4)), deferral past legal deadlines is refused. "
    "The residual incentive is to defer to the legal limit, skip discretionary risk-based work, run assets hard, draw down "
    "inventory near T, and time contract liabilities after T.",
    ["E072 (" + RR4 + " L676-677: action and score rows)", "E090 (" + PR4 + " L440, L1284, L1492-1493, L1634, L2032 §9.5(4))",
     "E066 (" + DR + " L478-498 KPI misuse table)", "E021", "re-fetched 49 CFR 192.939 and 195.452(j)(3): " + ECFR.format(49, "192.939") + ", " + ECFR.format(49, "195.452")],
    ECFR_CMD,
    "The derivation is direct. If score = sum over t<=T of cash_t, moving a cost c from before T to after T with no consequence "
    "inside T raises the score by c. The premise that consequences fall after T is supported: reassessment intervals run up "
    "to 7 calendar years for covered gas segments (192.939(a),(b)) and 68 months for liquids (195.452(j)(3)), longer than "
    "typical episode horizons. The digests name the same trap at KPI level (GB-26).",
    "(a) Failures realised inside T punish only deferrals whose hazard materialises before T. (b) Hard regulatory constraints "
    "cap but do not remove the incentive (scope note). (c) Robotics' truncation bootstrap is a learned critic used for "
    "training, not an environment-computed score term, so it does not defeat the claim.",
    ["deductive", "regulatory-text-refetch (interval lengths)", "digest-read"],
    "The size of the effect depends on T, the discount rate and the hazard model.",
    "The gym needs an environment-computed terminal value (C034) before any 'long-run value' score is reported.",
)

# ---------------------------------------------------------------- C033
rec(
    "C033", "VERIFIED",
    "No gym-level terminal valuation appears in refining R4 or franken_pipelines R1-R6. 'Terminal value' does not occur in any "
    "of them. 'Horizon' appears only as the episode definition (refining R4 L674). Deferral is treated at KPI and DecisionCard "
    "level (pipelines R4 L440, L1284, L1492-1493, L1634; R3 L1049), not as a score term. Outside the digests, the robotics "
    "plan treats truncation only as an RL training bootstrap from a learned value (ADR-CORTEX-01 at L12396, P-9 at L12573). "
    "That is not an environment-computed terminal value for scoring.",
    ["E072 (" + RR4 + ")", "E031", PL + "/planning/research/R1-R6 *.md", "/Users/jemanuel/projects/franken_robotics/COMPREHENSIVE_PLAN_FOR_FRANKEN_ROBOTICS.md L12396, L12573"],
    "rg -i 'terminal value|terminal valuation|continuation value|horizon|deferr|salvage' over refining R4 and pipelines R1-R6; "
    "rg -i 'terminal' over the same files and DR; rg -i 'truncat.*(bootstrap|value)|terminal value|continuation value' over the robotics plan.",
    "The keyword absence is reproduced with a wider term set. The hits are deferral-as-KPI-trap and accounting salvage. "
    "None is a gym score term.",
    "A treatment under other words is possible. The robotics truncation bootstrap was examined and is training-side.",
    ["keyword-search (auditor-A1, wider term set)"],
    "Absence from a search, so moderate-low uncertainty. The chemistry and FSS primary plans were not searched.",
    "Confirms that C032's premise is unaddressed in the evidence base.",
)

# ---------------------------------------------------------------- C034
rec(
    "C034", "VERIFIED",
    "As stated, with the regulatory parameter P01 left unverified now supplied. For gas covered segments the maximum "
    "reassessment interval by an allowable method is 7 calendar years. Longer intervals, up to 10, 15 or 20 years by stress "
    "level, need a confirmatory direct assessment or low-stress reassessment by year 7 and year 14 (49 CFR 192.939(a),(b)). "
    "Liquids lines use 'five-year intervals, not to exceed 68 months' (195.452(j)(3)). So K >= 7 years (gas) or >= 68 months "
    "(liquids) covers one reassessment cycle. Two added breakpoints: (i) the successor continuation should be computed by the "
    "environment's own cash-flow and hazard model, not posted through FA, because a 10-year FA episode exceeds FA-ACC-09's "
    "10^5-entry envelope (R5 L760); (ii) a K-year continuation per episode must fit frankensim's 1-hour run cap (RULE 1.1, "
    "E022), or be run at coarser fidelity.",
    ["E005", "E072", "E012", "E021", ECFR.format(49, "192.939"), ECFR.format(49, "195.452"), PL + "/planning/research/R5_franken_accounting_fit.md L760", "E022"],
    ECFR_CMD,
    "The need (C032) is verified. The mechanism (environment-computed V_T from true state; successor baseline; inventory marks; "
    "contract-book valuation; optional geometric horizon; owner-set discount rate) is coherent. The prototype, promotion and "
    "fallback (successor ensemble, report the spread) are stated. The dependencies are named.",
    "Successor-conditionality is a real risk, and the claim already handles it with an ensemble fallback. A geometric random "
    "horizon still allows expected-value optimisation, but it removes end-timing exploits, as intended.",
    ["regulatory-text-refetch", "digest-read"],
    "Medium: the compute cost of the continuation is unmeasured, and no competent successor baseline exists yet.",
    "Write V_T and K into the gym contract. State K from the verified intervals.",
)

# ---------------------------------------------------------------- C035
rec(
    "C035", "PARTIALLY_SUPPORTED",
    "Regulatory clocks in the gym should start on the legally defined trigger event as it occurred in the environment, not on "
    "the agent's bookkeeping. For 49 CFR 192.933(b), the eCFR text says an operator 'must promptly, but no later than 180 days "
    "after conducting an integrity assessment, obtain sufficient information about a condition to make that determination, "
    "unless the operator demonstrates that the 180-day period is impracticable'. A late determination requires PHMSA "
    "notification under 192.18, which 'does not alleviate an operator from the discovery requirements'. Gym rule: "
    "discovery_time = min(actual determination, assessment completion + 180 days). The impracticability path exists only if "
    "the scenario models a demonstration plus notification. 'Truth events' must mean legal trigger events, such as "
    "assessment completion. They must not mean latent physical truth: an anomaly's true existence before it is assessed starts "
    "no legal clock. Read literally, the generalisation would misstate the law.",
    ["E076 (re-fetched: " + ECFR.format(49, "192.933") + ")", "E005"],
    ECFR_CMD,
    "The quoted phrases are verbatim. The claim omits the impracticability exception and the notification step. The "
    "generalised rule 'clocks start on truth events' is ambiguous between legal triggers and latent truth. Only the first is "
    "correct.",
    "If the gym models discovery as the agent's own determination with no 180-day backstop, the 'delay discovery' strategy is "
    "open. The backstop closes it. No source suggests the backstop is wrong.",
    ["regulatory-text-refetch (eCFR API; E076 used Cornell LII)"],
    "Low. Other clocks (remediation schedules in 192.933(c)-(d), liquids 195.452(h)) follow the same pattern but were not "
    "checked clause by clause.",
    "Encode clocks as min(actual, statutory backstop) from environment-recorded trigger events. Put the impracticability "
    "path behind an explicit, scored notification action.",
)

# ---------------------------------------------------------------- C036
rec(
    "C036", "PARTIALLY_SUPPORTED",
    "When the simulator lets an action through, or answers it only with probabilistic detection or a fine netted into the "
    "score, an optimiser can raise money columns through conduct that is unlawful in reality. Example paths, all conditional "
    "on the scenario's revenue components: (1) undue discrimination or preference (284.7(b)(1) 'without undue "
    "discrimination, or preference'; NGA §4(b) 'any undue preference or advantage'); (2) affiliate preference or passing "
    "non-public transmission information (358.2(b),(c); 358.6 no-conduit); (3) penalty farming (284.12(b)(2)(v)); (4) "
    "fuel-tracker over-retention; (5) rates outside the filed tariff (NGA §4(d) 'thirty days' notice', §4(e) suspension of "
    "at most five months and refund 'with interest'); (6) capacity withholding. Path (6) pays only if the simulator lets "
    "posted capacity move a price or basis the operator captures, so it vanishes under exogenous prices (C039). Citation "
    "fixes: OFOs and cash-outs are at DR L125 and L507, not L106-110. 1c.1(a)(2) prohibits untrue statements of material fact "
    "'in connection with the purchase or sale of natural gas or the purchase or sale of transportation services'. It does "
    "not by itself establish the reporting duty for Form 2/6, PHMSA reports or rate exhibits, whose authorities this audit "
    "did not verify.",
    ["E072", "E051", "E061", "E064", "E065", "E088", "E077 (re-fetched: " + ECFR.format(18, "284.7") + ", " + ECFR.format(18, "284.12") + ", " + ECFR.format(18, "358.2") + ", " + ECFR.format(18, "358.6") + ", " + ECFR.format(18, "1c.1") + ")",
     "E091 (re-fetched: " + REPRO + "/downloads/usc_15_717c.html, law.cornell.edu 15 U.S.C. 717c)", DR + " L106-110 (basin table, not OFOs), L125, L372, L504, L507"],
    ECFR_CMD + "; curl --compressed https://www.law.cornell.edu/uscode/text/15/717c",
    "The mechanism is the generic optimiser/Goodhart argument applied to modelled cash flows. It is sound as a conditional. "
    "The regulatory quotations check out verbatim, except that the reach of 1c.1 for filings is overstated. No gym exists, "
    "so no path was demonstrated. Per-path payoffs remain scenario-dependent, as the claim says.",
    "FA Lantern-style monitors are after-the-fact detectors over books. They do not prevent or disqualify, so they do not "
    "defeat the claim. Exogenous prices (C039) remove the withholding-for-basis payoff. That narrows path (6).",
    ["regulatory-text-refetch (eCFR, LII)", "digest-read"],
    "Which paths pay in which scenarios is untested. The reporting-duty authorities are unverified.",
    "Supports C038's compliance channels. Fix the citations before plan text quotes them.",
)

# ---------------------------------------------------------------- C037
rec(
    "C037", "PARTIALLY_SUPPORTED",
    "The assembled suite gym contract (refining R4 §6.6) limits acceptance to 'product specs at custody transfer, permit "
    "limits and safety envelopes as requirement verdicts'. So it does contain one regulatory verdict type, environmental "
    "permit limits. It specifies no commercial-conduct or market-regulatory verdict: tariff adherence, discrimination, "
    "affiliate or Standards-of-Conduct, or reporting accuracy. Its anti-gaming row covers numerical and physical-model "
    "exploits: halved time step, solver tolerance ÷10, alternate K-value method or EOS, alternate kinetic lumping, mass, "
    "energy and sulfur balance audits, properties shifted within card uncertainty, and an exact-rational LP re-solve. It "
    "has no commercial or institutional exploit detectors.",
    ["E072 (" + RR4 + " L672-685)", "E031"],
    None,
    "Direct reading. The original says 'no ... regulatory compliance verdict', which is contradicted by permit limits. It "
    "says 'numerical exploits only', which is too narrow given the balance audits and model-form shifts. The "
    "decision-relevant gap, commercial and tariff conduct, is confirmed.",
    "Pipelines R4 §9.2 proposes hard-false flags (regulatory_compliance_claim, filing_claim) as scored violations. Those "
    "concern an agent claiming compliance, not committing conduct violations, so they do not fill the gap.",
    ["direct-digest-read"],
    "Low.",
    "The gap C036 exploits is real. Commercial and conduct verdicts must be added (C038).",
)

# ---------------------------------------------------------------- C038
rec(
    "C038", "VERIFIED",
    "As stated, with two scope notes. (a) 'Rates only from the filed tariff' must include the lawful flexibility the tariff "
    "and the regulations provide: discounts within the recourse range and negotiated-rate agreements. Discrimination is then "
    "judged by the 'similarly situated' predicate in channel (b). (b) Scheduling and curtailment priority is tariff-specific, "
    "so channel (a) depends on a per-pipeline machine-readable tariff model (eTariff, E044). The verified anchors: "
    "284.12(b)(2)(v) penalty crediting, NGA §4(d)/(e) notice and suspension clocks, robotics E-5 checks before mutation, LAUF "
    "never a plug (R5 row 30), and 'requirements decide; rewards train'.",
    ["E072 (" + RR4 + " L632 (E-5), L638 (ADR-ARENA-01), L672-685)", "E029", "E044", "E012", "E088 (" + PL + "/planning/research/R5_franken_accounting_fit.md L845)", "E090 (" + PR4 + " L2041-2042 §9.5(4))",
     "E077 (re-fetched eCFR 284.12, 284.7, 358.2, 358.6)", REPRO + "/downloads/usc_15_717c.html"],
    ECFR_CMD,
    "The need is verified (C036; C037 as corrected). The mechanism splits decidable rules, made into physics, from "
    "context-dependent rules, made into an omniscient audit against sealed truth under the agent's own information set, and "
    "keeps realistic in-world regulators for economics only. It is coherent. Prototype, promotion (100% of scripted "
    "violators fail; at least 99% of honest runs pass) and retirement are stated. The judgment-laden predicates are "
    "correctly flagged as owner- and counsel-facing.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: checked whether the suite contract or the pipelines §9 proposals already supply "
    "commercial-conduct verdicts (they do not), and whether lexicographic acceptance conflicts with 'requirements decide; "
    "rewards train' (it implements it).",
    ["regulatory-text-refetch", "digest-read"],
    "Medium: no machine-readable tariff model exists yet, and the predicate definitions are unwritten.",
    "Adopt the two-channel design. Make the eTariff tariff model a dependency of the gym's commercial tier.",
)

# ---------------------------------------------------------------- C039
rec(
    "C039", "VERIFIED",
    "Keeping commodity price paths exogenous and sealed in early tiers makes price manipulation through the agent's trading "
    "or capacity actions impossible in the gym. It also removes the withholding-for-basis payoff in C036. It does not close "
    "every 1c.1 path: false statements in connection with transportation services remain possible wherever the gym has "
    "reporting or posting actions. Cost: early tiers cannot represent the price or basis effects of the operator's own capacity "
    "decisions, such as expansions or outages, which matter for long-run value. Those decisions need the later endogenous "
    "tier or an explicit exogenous-scenario approximation.",
    ["E072 (" + RR4 + " L68, L872: pipelines as stochastic exogenous services drawn from sealed parameters)", "E077 (re-fetched 1c.1)", PR4 + " L2031-2034 (§9.5(1): price paths in hidden state)"],
    ECFR_CMD,
    "A simple, coherent option consistent with E072's exogenous-service modelling. The retirement condition is stated.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: checked whether any digest proposes endogenous prices for early tiers (none), and "
    "whether exogenous prices defeat any owner value (they limit the fidelity of expansion economics, which is recorded as a "
    "cost, not a defeater).",
    ["digest-read", "regulatory-text-refetch"],
    "Low.",
    "Adopt for early tiers. Record the expansion-economics fidelity limit.",
)

# ---------------------------------------------------------------- C043
rec(
    "C043", "VERIFIED",
    "An optimiser can be rewarded for any action that has a modelled benefit and whose real cost flows through physics no "
    "active tier models. Examples: (a) fast valve closures or pump trips on liquid lines. frankensim's fs-airflow model does "
    "not 'resolve axial acoustic waves/water hammer' (CONTRACT.md:463), while 49 CFR 195.406(b) caps surge at '110 percent of "
    "the operating pressure limit'. (b) Pressure cycling: Paris/Walker crack growth and rainflow/Miner exist, but nothing ties "
    "them to hydraulic history. (c) CP or SCC neglect: both are absent. Precision on the detectors: E072's list includes "
    "robotics' 'tier up' and 'alternate laws' and refining's balance audits, not only numeric perturbations. Those can expose "
    "physics missing from the active tier when another tier models it. No detector can expose physics missing from every "
    "tier, and all run only on finalists.",
    ["E020", "E021", "E022", "E025", "E072 (" + RR4 + " L641 robotics detectors incl. tier up; L680 refining anti-gaming row)", "E076 (re-fetched: " + ECFR.format(49, "195.406") + ")",
     "/Users/jemanuel/projects/frankensim/crates/fs-airflow/CONTRACT.md:460-466", PL + "/planning/research/R1_frankensim_and_matdb.md L29-32, L600"],
    ECFR_CMD,
    "The mechanism is direct: reward is computed only through modelled channels. The physics gaps are confirmed in primary "
    "frankensim text and the R1 digest. The surge limit is verbatim. The demonstration ('slam the valve' beating a ramped "
    "schedule in a steady liquids toy) was not run. It also needs the toy to credit some benefit to fast closure.",
    "The detectors are the suite's defence. Tier-up narrows the claim to physics absent from every tier, which today includes "
    "water hammer, CP, SCC and fatigue-hydraulic coupling, per R1 and the frankensim contract.",
    ["primary-frankensim-contract-read", "regulatory-text-refetch", "digest-read"],
    "The list of unmodelled channels is incomplete by nature.",
    "Supports C044. The PQ-2 fidelity ladder must pair each tier with refusals or conservative constraints.",
)

# ---------------------------------------------------------------- C044
rec(
    "C044", "PARTIALLY_SUPPORTED",
    "A default-deny action-consequence registry is the right construction for C043. Each action declares its consequence "
    "channels, and the tier refuses with a typed refusal, or imposes a conservative constraint, when it does not model a "
    "declared channel. Within-step envelope checks are correct. Three corrections. (1) Fatigue and integrity channels attach "
    "to nearly every pressure-changing action. Pure default-deny would refuse almost all control actions in low tiers, so "
    "the conservative-constraint branch is mandatory and must be specified per channel. (2) The examples are not 'derived "
    "from code or regulation' as stated. 195.406(b) gives a surge ceiling, not a closure-rate rule. A closure-rate limit needs "
    "a conservative engineering rule computable without transient solves, such as closure time greater than the wave "
    "round-trip 2L/a with a from bulk modulus and pipe elasticity. That rule must be labelled as an engineering assumption. A "
    "pressure-cycle budget has no regulatory source in the evidence. (3) Robotics E-4's 'invalid' mask is for invalid "
    "physics, not constraint violations. Use a separate violated column.",
    ["E020", "E021", "E022", "E025", "E072 (" + RR4 + " L631 (E-4), L632 (E-5))", ECFR.format(49, "195.406")],
    ECFR_CMD,
    "The need (C043) is verified, the mechanism is coherent, and the CI gate (every action declares its channels) is "
    "testable. The breakpoint in (1) and the provenance of the derived constraints in (2) are understated.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a better construction: checked whether the suite exploitation detectors or "
    "frankensim validity domains already cover undeclared channels. They cover declared model validity, not unmodelled "
    "consequence channels.",
    ["regulatory-text-refetch", "digest-read"],
    "Medium: whether low tiers stay useful under the constraints is untested.",
    "Adopt with a per-channel conservative-constraint table, each entry labelled with its source (regulation, engineering "
    "rule or assumption).",
)

# ---------------------------------------------------------------- C045
rec(
    "C045", "PARTIALLY_SUPPORTED",
    "Institutional perturbation detectors are a sound finalist-qualification extension of robotics' rank-flip rule from "
    "physical to institutional parameters. They re-run finalists under alternate regulator strictness and detection "
    "probability, shipper bypass options and elasticity, and counterparty sophistication, and mark a rank flip "
    "'model-conditional'. Corrected verb: they can flag gains that depend on a naive simulated counterparty or a toothless "
    "regulator, but only along the perturbed axes. A gain robust to all perturbed axes, or exploiting an unperturbed one, "
    "passes. A rank flip between honest agents can also reflect genuine policy sensitivity, which is why 'model-conditional' "
    "is the right label rather than 'cheating'. They complement C038 and do not replace it.",
    ["E066 (" + DR + " L529 bypass question, L588 thesis)", "E072 (" + RR4 + " L641)", "E033 (" + RR4 + " L68, L872)"],
    None,
    "Need, mechanism, prototype, promotion and retirement are stated and coherent. 'This catches' overstates detection power, "
    "which is untested.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for an existing institutional detector in E072 or the pipelines §9 proposals: none "
    "found. Robotics' parameter shifts are physical only.",
    ["digest-read"],
    "Medium: realistic perturbation ranges for regulator and shipper behaviour are unspecified.",
    "Include as finalist qualification for regulated-revenue campaigns, with the axes declared per campaign.",
)

# ---------------------------------------------------------------- C046
rec(
    "C046", "VERIFIED",
    "Exact at HEAD 408f1e12. ScoreCard has empirical_coverage_80, relative_rmse and bias errors, with no width or sharpness "
    "term (harness.rs:63-74, 190-231). The known-answer test asserts coverage >= 0.70 only (:346-350), so an arbitrarily wide "
    "interval maximises the coverage column. On IdentifiabilityProbe worlds, score_open_pit_au returns NonIdentifiableProbe "
    "before reading the submission (:164-172). OpenPitAuPrediction has no refusal variant (:55-60), so a probe tests the "
    "harness's refusal, never the engine's, and a never-refusing engine loses nothing. Context: mining's newer gate test "
    "gate_plumb_e5.rs (2026-11-27) already scores these worlds with fmine-calib gaussian_crps and winkler_interval_score, a "
    "sharpness-loss fraction, and a planted 'unconditional width inflation' negative control that must fail (:1-15, :133-200, "
    ":425-440). The Goodhart lives in the ScoreCard type, not in mining's gating practice.",
    ["E078", "E013", GEN + "/harness.rs:23-233, 335-355", FM + "/crates/fmine-gen/tests/gate_plumb_e5.rs:1-200, 425-450"],
    None,
    "Direct code reading reproduces every element.",
    "Mining's gate_plumb_e5 shows the defence exists around the harness, which narrows the claim's force for mining. It "
    "reinforces the conclusion that copying ScoreCard alone would reopen the gap.",
    ["direct-code-read"],
    "Low.",
    "Do not lift ScoreCard. Lift the E5 scoring pattern (C047).",
)

# ---------------------------------------------------------------- C047
rec(
    "C047", "VERIFIED",
    "As stated, with a citation fix. fmine-calib exposes gaussian_crps (fmine-calib/src/lib.rs:98) and "
    "winkler_interval_score, the interval score (lib.rs:308). det_families.rs:523 is in fmine-gen and is only the "
    "digest-registry row 'calib_gaussian_crps_10k'. NL-8's two-sided calibration score 1 - min(1, max(|cov80 - 0.8|/0.2, "
    "KS_PIT)) is in the mining plan (MP L669). Representation::Refused is at MP L710. Robotics' scorecard has a 'refused' "
    "column and two denominators (E072). Mining's gate_plumb_e5.rs already applies CRPS, Winkler and a planted "
    "width-inflation negative control to fmine-gen worlds, so a working precedent exists in code, not only in text. Probe "
    "scoring (right-cause refusal counts as satisfied, a number counts as violated) must be balanced by identifiable worlds "
    "and the 'always refuse' null arm (C048).",
    ["E005 (" + MP + " L606-609, L669, L710)", "E072 (" + RR4 + " L639 scorecard columns incl. refused, two denominators)", "E078", "E090 (" + PR4 + " L1069)",
     FM + "/crates/fmine-calib/src/lib.rs:98, 305-335", GEN + "/det_families.rs:510-535", FM + "/crates/fmine-gen/tests/gate_plumb_e5.rs:19-22, 183-190"],
    None,
    "Need (C046) verified. The mechanisms exist in code (CRPS, Winkler) and in plan text (NL-8, Refused). The acceptance test "
    "is stated.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: checked whether proper scores could still be gamed by always refusing (handled by "
    "C048's null arm) or by wide intervals (the Winkler/interval score penalises width).",
    ["direct-code-read", "plan-text-read"],
    "Low.",
    "Name CRPS/Winkler, two-sided calibration and Refused in the gym contract. Cite gate_plumb_e5 as the precedent.",
)

# ---------------------------------------------------------------- C048
rec(
    "C048", "VERIFIED",
    "As stated. The required null arms extend E072's refining null arms ('last period's LP plan, max-throughput rule of thumb, "
    "heuristic scheduler') and KILL-RLREF ('beat an LP/MILP plus scripted-policy baseline by a declared margin') with a "
    "competent heuristic manager, 'always refuse' and climatology. Precision: the omniscient adversary is a leakage probe, an "
    "upper-bound check, not a performance floor, so it belongs in the leakage gate (C029 rule 5) rather than the ranking "
    "baselines. The shared acceptance test checks the scoring rule, not the baseline set. Add 'every promoted agent beats "
    "each floor arm by the declared margin', and add a retirement rule.",
    ["E072 (" + RR4 + " L677 null arms, L685 KILL-RLREF)", "E031", "C029 (this audit)"],
    None,
    "The need is a truism supported by E072's own null arms and kill gate. The construction is coherent. Thresholds are "
    "partial.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: checked whether E072 already lists these arms (partly: LP plan, rule of thumb, "
    "heuristic scheduler, LP/MILP plus scripted) and whether 'always refuse' could dominate (only if probes outnumber "
    "identifiable worlds).",
    ["digest-read"],
    "Low.",
    "Specify the floor arms per campaign. Keep the omniscient adversary in the leakage gate.",
)

# ---------------------------------------------------------------- C051
rec(
    "C051", "PARTIALLY_SUPPORTED",
    "A shield-reliance column (count or rate of limiter or shield interventions, from logged proposed versus applied "
    "actions) is feasible: E072 logs both ('applied_action (after the limiter or shield)'; 'proposed and applied values both "
    "logged'). It is useful. Corrected rationale: in live mode the agent only prepares effects for human authority (E004), "
    "and real pipelines also have automatic overpressure protection (195.406(b) requires 'adequate controls and protective "
    "equipment'). So the human is not the only shield. The transfer risk is that a policy whose raw proposals are often "
    "clipped will produce proposals humans must reject, and that relying on real protective devices is itself an abnormal "
    "event. No threshold is stated.",
    ["E072 (" + RR4 + " L626 applied_action, L676 proposed and applied logged)", "E004", ECFR.format(49, "195.406")],
    ECFR_CMD,
    "Feasibility is verified. The column's value is supported. The rationale is partly wrong, and thresholds are missing.",
    "Shield activations could be scored as incidents instead (P06's design, C119, outside this batch). That is compatible: a "
    "count column and an incident verdict can coexist.",
    ["digest-read", "regulatory-text-refetch"],
    "Medium: no transfer evidence links shield reliance to live rejection rates.",
    "Add the column. Pair it with a declared threshold and with the incident verdict for protection-layer activations.",
)

# ---------------------------------------------------------------- C052
rec(
    "C052", "PARTIALLY_SUPPORTED",
    "Require every named gym defence to carry an acceptance test with a scripted violator and a recorded failing run before "
    "the plan counts it as closed. Mining already does this: gate_plumb_e5.rs has three planted negative controls 'that MUST "
    "fail the gate'. Narrow the second half. Confirmation seeds and parameters must be drawn outside anything the evaluand can "
    "read (C029). Null arms and tolerances, by contrast, should be pre-registered (frozen and hash-committed) and published "
    "before evaluated agents run, and authored independently of the agents under evaluation. Hiding them outside the "
    "repository conflicts with C034's 'fixed, published' successor baseline and with replayable receipts. A scripted violator "
    "failing shows only that that violation is caught. It is necessary, not sufficient.",
    ["E007 (" + FM + "/planning/brenner/B7_assurance_chain.md §0-§1)", "E072", FM + "/crates/fmine-gen/tests/gate_plumb_e5.rs:1-15, 385-450",
     FM + "/crates/fmine-gen/tests/gate_plumb_e5.rs:35 (pre-registered seed base committed in source)"],
    None,
    "The violator rule has an in-code precedent. E007 shows that same-family agent squads build suite designs. That supports "
    "the self-evaluation risk as an inference, not as an observed failure. The 'outside the repository' clause is overbroad for "
    "null arms and tolerances.",
    "Listing detectors without violators is the alternative the claim rejects, and the mining precedent supports rejecting it. "
    "Publishing null arms does not create leakage when they are frozen before agents run.",
    ["direct-code-read (gate_plumb_e5)", "planning-doc-read (B7)"],
    "Low-medium.",
    "Adopt the violator rule. Split secrecy (confirmation draws) from pre-registration (null arms, tolerances).",
)

# ---------------------------------------------------------------- C053
rec(
    "C053", "PARTIALLY_SUPPORTED",
    "If fully adopted, including the server-side seed of refining R4 §6.4, the suite contract (refining R4 §6.2-6.6 plus "
    "pipelines R4 §9.5) would mitigate adaptive leaderboard overfitting to a declared alpha, decouple verdicts from rewards "
    "(INV-GYM-01), test numerical and model-form artefacts on finalists only, refuse rather than price hard-constraint "
    "violations (§9.5(4)), and resist calibration gaming once proper scores are named. It leaves open: the horizon and "
    "deferral path (C032, C033); commercial and conduct violations (C036, C037); unmodelled-consequence exploitation of "
    "physics absent from every tier (C043); passive-counterparty and toothless-regulator gains (C045); and truth-tool "
    "exposure, because snapshot/restore is listed in the VecEnv API with no access-class restriction. On the "
    "Standards-of-Conduct conduit: the contract has no gym treatment, but R3 §8.1(10) and pipelines R4 §9.3 (FPL-REF-3xx) "
    "propose SoC walls as refusals. On seed leakage: the contract text calls for a server-side seed, so leakage is a property "
    "of the fmine-gen implementation (C027, C028), not of the contract. 'Closes' overstates α-spending, which bounds false "
    "promotion at α but does not eliminate it.",
    ["E072 (" + RR4 + " L626-641, L656-662, L672-685)", "E090 (" + PR4 + " L1982-2045)", "E031", "E078", "E086 (" + PL + "/planning/research/R3_mining_partIII_a_transplants.md L1589-1608)",
     "supporting claims audited in this batch: C028, C030, C032, C036, C043, C045, C047"],
    None,
    "Each 'open' item is backed by a supporting claim this batch verified or partially supported. C004 is outside this batch "
    "and was not audited. The 'closed' list holds with softer verbs. The SoC and seed items needed narrowing.",
    "The competent null ('the specified contract already closes these paths') holds for the first list, not the second. SoC "
    "walls proposed as refusals in R3 and R4 would partly close the conduit if they are adopted into the gym.",
    ["digest-read", "supporting-claim-audits (this batch)"],
    "Depends on C004 (not audited here) and on how literally 'adopted' is read.",
    "Frames the gym chapter. The plan must add terminal value, conduct verdicts, a consequence registry, institutional "
    "detectors, truth-tool access classes and a seed-entropy contract beyond the suite contract.",
)

with open(OUT, "w") as f:
    for r in R:
        f.write(json.dumps(r, ensure_ascii=False) + "\n")
print(len(R), "records written to", OUT)
