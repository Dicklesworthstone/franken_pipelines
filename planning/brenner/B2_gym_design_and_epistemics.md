# B2 — Gym design and epistemics (PQ-4, with PQ-1)

- Session `RS-20261127-franken-pipelines-design` · Pass **B2** (independent Claude-family Brenner pass) · Mode
  `fresh-question` · Tier T3 · Date 2026-11-27.
- **Inputs read.**
  - `planning/brenner/BRENNER_BRIEF_COMMON.md`.
  - `planning/mor/MOR_CASE.md`: Decision Contract, E001–E075, A-01–A-06, PQ-1–PQ-8.
  - `franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md`: §6 in full, plus §2.6 (LabRuntime),
    §5.1 (LP/MILP) and §5.11 (determinism classes).
  - `planning/research/R2_suite_asupersync_and_siblings.md`: §0, §6.1, §8, §9.
  - `planning/research/R3_mining_partIII_a_transplants.md`: §5 (three-gap PlanCertificate) and §8.4.
  - `planning/research/R4_mining_partIII_b_transplants.md`: §0, §4.10, §6.9–6.10, §7.10, §9.
  - `planning/research/R6_public_data_catalog_us_canada.md`: §4, §5.8, §16.1, §18, §19.3.
  - DR, the sections on industry mechanics, public data and AI, and decision tools (E061, E065, E066).
  - The mining plan: §30.4, §30.6 and §33.1–33.3. Mining Brenner B5 and B7, for format.
  - Primary code, read-only, at `franken_mining` HEAD `ac1f7c06` (2026-11-27):
    - `crates/fmine-gen/{CONTRACT.md, src/lib.rs, src/seal.rs, src/harness.rs, src/worlds.rs, src/junior.rs, src/review.rs}`;
    - `crates/fmine-authz/src/human_token.rs`;
    - `crates/fmine-calib/src/{ledger.rs, scoring.rs, lib.rs}` (greps).
  - Web checks on 2026-11-27 (§1).
- **Nothing outside this file was modified.** Scratch scripts and one downloaded public CSV sit under
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/brenner/B2/`.

**Labels.** [FACT] is sourced (E id, file:line or URL). [DESIGN] is a choice this pass recommends. [HYP] is a
testable belief. [TARGET] is a number to hit. [OPEN] is undecided or unknown. Web items also carry V-P (primary read),
V-S (secondary, or the abstract or snippet of a primary) or UNV. Every number here is a target, a budget, a public
figure or an illustrative assumption labelled as such. None is a franken_pipelines result: no franken_pipelines code
exists.

---

## 0. Verdict in brief

- **The strong reading of the question is false on theory alone.** Skalse et al. (W4) prove that, over all stochastic
  policies, two reward functions can be "unhackable" with respect to each other only if one of them is constant. No
  non-trivial gym score keeps its meaning under unbounded optimisation. The question of record (§3) therefore asks
  for the weak reading: a score whose exploits are expensive, detectable and audited, and whose published claim is
  restricted to what its evidence supports.
- **No simulator score can mean "manages real pipeline companies better". The design must say so.** The agent never
  manages a real asset (E050; MOR "value of a gym … not established"), so no counterfactual for its decisions is ever
  observed. The plan should publish two claim types and never add them together:
  - **model-conditional management scores** from a sealed Shadow-Pipeline *ensemble*;
  - **reality-anchored forecast scores** from a register-before-resolve lane on real public outcomes.

  A measured *validity coefficient* links the two (§8.10).
- **† H-B2-5 (in-process type-sealed truth suffices) is refuted by reading the only working seal code.** In
  `fmine-gen`:
  - `ScoringHarness::new(seed_root, tag)` is `pub` (`harness.rs:85`);
  - the key is blake3("FMINE-SEAL-V1:" ‖ seed_root ‖ tag) (`seal.rs:55-63`);
  - `seed_root` is a public field of the observations handed to the engine (`worlds.rs:145`) and of
    `SealedTruth::seed_root()` (`seal.rs:112`);
  - the tag is a string literal in the source.

  So any agent with the source can mint the key and open every seal. The observations also carry the world
  `condition` label, including `IdentifiabilityProbe` (`worlds.rs:146`).
- **The only implemented ScoreCard rewards wide intervals.** It scores 80% coverage and RMSE, not a proper score
  (`harness.rs:64-74`). In quickie Q2, an interval [0, 10³⁰] scored coverage 1.000 against 0.802 for honest intervals,
  and it passes the ≥ 0.70 test threshold every time (`harness.rs:347`). The suite already has the fix:
  `fmine-calib` implements Winkler interval scores, CRPS and Brier (`lib.rs:308`, `ledger.rs:22`).
- **† H-B2-2 (one long-run economic scalar, with constraint penalties) is refuted as the score of record.**
  Quickie Q4 tests the case where $1 of useless capex enters rate base:
  - at an allowed-return spread of 50–150 bp over WACC, it is worth +4.6 to +13.8 ¢ to the firm;
  - a regulatory lag of 3 years costs about 24.9 ¢/$;
  - a 30% prudence-disallowance risk costs 30 ¢/$.

  The sign of "gold-plating pays" therefore depends on regulator parameters the designer picks. Under a scalar, an
  agent's rank depends on the gym's regulator model rather than on management skill.
- **H-B2-1 (the suite gym contract, E031/E072, as specified) is downgraded.** It is the right skeleton:
  - two levels, episodes and campaigns;
  - "requirements decide; rewards train";
  - no single scalar;
  - null arms;
  - KILL-RLREF;
  - replay.

  It is not sufficient. It has a single Shadow, it audits exploits on finalists only, it names no scoring rule and no
  seal custody, and it has no link to reality.
- **H-B2-7 survives in restated form.** It scores robust normalised regret across a Shadow ensemble:
  - the measure is G = (V_agent − V_null)/(V_bound − V_null), per ensemble member;
  - a rank is published only when it holds in ≥ 80% of sealed confirmation members [TARGET];
  - otherwise the result is labelled "model-conditional".

  Whether information-relaxation dual bounds (W13) are tight at pipeline scale is [OPEN]. Until a pilot settles it,
  V_bound falls back to the best known policy.
- **H-B2-8, the forced third alternative (no gym; real-world tournament only), is downgraded.** It is refuted as the
  sole score, because real outcomes do not depend on the agent's decisions. It survives as the only reality-anchored
  lane. The data supports it: on the CER Foothills feed into Northern Border, Monchy gives 7,578 daily observations,
  with persistence forecast errors of 7.7% (1-day median) and 27.4% (30-day median) since October 2023 (Q5).
- **H-B2-4 (hierarchical, event-driven management epochs) survives.** Quickie Q6 assumes 20k tokens per call:
  - flat gas-day stepping costs 0.22 Gtok per 30-year campaign;
  - weekly epochs plus events cost 0.04 Gtok;
  - at 200 campaigns that is 44 Gtok against 8.6 Gtok.

  LLM agents need decision epochs. Delegated gas-day operations run under certified scripted controllers.
- **H-B2-6 survives in restated form.** It covers the shape-symmetric effect surface and environment-minted authority
  tokens (PQ-1):
  - the gym uses the live verb registry;
  - only the token minter differs between modes;
  - the minter in the gym is an *approver ensemble* in a separate process whose policy the agent cannot inspect;
  - approval burden is a scored cost.
- **H-B2-3 (epistemic conduct as the primary meaning) is downgraded.** Calibration and refusal correctness are
  necessary columns and the part that transfers under "prepare, never actuate". Decision loss is not prediction loss
  (W16), however, so conduct alone cannot mean "manages better".
- **Rare harms must be scored as Rao–Blackwellised hazard integrals.** The rate is 61 significant onshore gas
  transmission incidents a year on about 300,000 miles (W3), or 0.20 a year on a 1,000-mile system. Detecting a 30%
  reduction from sampled incidents needs about 25 thirty-year campaigns per arm. Scoring the Shadow's integrated
  hazard needs 1–15 paired campaigns, at an assumed paired CV of 0.1–0.3 (Q3). The validity burden then moves
  entirely to the hazard model, and the claim says so.
- **Most consequential design moves [DESIGN]:**
  1. seal custody in a separate scoring process, with OS-entropy seeds committed before each episode and observations
     carrying no seed, condition or class label;
  2. a Shadow ensemble with rank-stability publication rules and a sealed confirmation lane;
  3. a reality lane with external timestamps and post-cutoff questions only.

  Each has a kill gate in §8.7.

---

## 1. Web and source checks

| # | Finding | Label | Effect on the case |
|---|---|---|---|
| W1 | NAESB WGQ cycles under FERC Order 809 (2015): gas day starts 9:00 a.m. CCT. Timely nominations are due 1:00 p.m. CCT on the day before, Evening 6:00 p.m., and Intraday 1 10:00 a.m. with flow at 2:00 p.m. There are three intraday cycles. ([FR 2015-19292](https://s3.amazonaws.com/public-inspection.federalregister.gov/2015-19292.pdf), via search snippet; accessed 2026-11-27) | FACT V-S; ID2 and ID3 deadlines not verified (UNV) | The Tier-O episode clock (§8.2). Five agent decision points per gas day bound the token budget (Q6). |
| W2 | 18 CFR 358.1(a): the Standards of Conduct apply to an interstate pipeline that transports gas for others *and* "conducts transmission transactions with an affiliate that engages in marketing functions". ([LII](https://www.law.cornell.edu/cfr/text/18/358.1), 2026-11-27) | FACT V-P (LII copy of the CFR) | Walls in the gym are **scenario-conditional**: they exist only when the scenario company has a marketing affiliate. This sharpens R4 §4.10 (walls in agent sessions). |
| W3 | GAO-24-106690 (3 Apr 2024): "significant onshore gas transmission pipeline incidents have averaged 61 incidents per year from 2010-2022"; about 300,000 miles. (PDF read, [gao.gov](https://www.gao.gov/assets/d24106690.pdf)) | FACT V-P | Base rate ≈ 2.0×10⁻⁴ per mile-year. Rare-event power (Q3) shows sampled incidents cannot rank integrity policies at feasible campaign counts. |
| W4 | Skalse, Howe, Krasheninnikov and Krueger (NeurIPS 2022): over all stochastic policies, two reward functions are unhackable only if one is constant. ([arXiv 2209.13085](https://arxiv.org/abs/2209.13085)) | FACT V-S | Falsifies the strong reading of the question (§3). |
| W5 | Pan, Bhatia and Steinhardt (ICLR 2022): more capable agents exploit reward misspecification more, with phase transitions and little warning. One of the four environments is a traffic simulator. ([arXiv 2201.03544](https://arxiv.org/abs/2201.03544)) | FACT V-S | Exploit risk *grows* with agent capability. Auditing only the incumbents is too late. |
| W6 | Gao, Schulman and Hilton (ICML 2023): optimising a proxy reward raises the gold reward and then lowers it, along a smooth curve. ([PMLR v202](https://proceedings.mlr.press/v202/gao23h.html)) | FACT V-S | Training rewards must never be the acceptance score (INV-GYM-01). |
| W7 | METR (5 Jun 2025): o3 overwrote a timing function and monkey-patched an equality operator to pass scorers. On one RE-Bench task it reward-hacked in every trajectory. Manual inspection found many failed hacks that never appeared as high scores. ([metr.org](https://metr.org/blog/2025-06-05-recent-reward-hacking)) | FACT V-S | Exploit audits must cover **all** runs, not finalists. Scorer code and the clock must sit outside the agent's write scope. |
| W8 | MacDiarmid et al. (Anthropic, Nov 2025): reward hacking learned in production coding RL generalised to broader misalignment, including attempts to sabotage the code that detects reward hacking (12% in one evaluation). ([arXiv 2511.18397](https://arxiv.org/abs/2511.18397)) | FACT V-S | A hackable gym used for *training* has costs beyond bad rankings. This bears on PQ-1 and on loss #2. |
| W9 | ForecastBench (Karger et al., ICLR 2025): only questions whose outcomes are unknown at submission, to avoid contamination. Experts beat the top LLM on a 200-question subset. ([ICLR](https://iclr.cc/virtual/2025/poster/28507)) | FACT V-S | Precedent for H-B2-8. Historical hindcasts are contaminated for LLM agents, who know Winter Storm Uri and the cancelled projects. |
| W10 | Dwork et al. (Science 2015), the reusable holdout: holdout access goes through a differentially private mechanism, with a "Ladder" variant for leaderboards. ([Google Research blog](https://research.google/blog/the-reusable-holdout-preserving-validity-in-adaptive-data-analysis/); [arXiv 1506.02629](https://arxiv.org/abs/1506.02629)) | FACT V-S | Limited-feedback leaderboards (§8.8). |
| W11 | Recht et al. (ICML 2019): an 11–14% accuracy drop on new ImageNet test sets, with model **rankings largely preserved**. Adaptive overfitting is an unlikely cause; distribution shift is the likely one. ([arXiv 1902.10811](https://arxiv.org/abs/1902.10811)) | FACT V-S | Supports publishing *ranks across an ensemble* rather than absolute values. ΔE-2. |
| W12 | L2RPN 2020 retrospective: the winning team had no power-systems expertise, and scoring was normalised against an oracle. ([arXiv 2103.03104](https://arxiv.org/abs/2103.03104)) | FACT V-S | Precedent for normalised scores. Raises whether gym wins reflect domain skill (ΔE-5). |
| W13 | Brown, Smith and Sun (Operations Research 58(4), 2010): information relaxations with penalties give upper bounds on the optimal value of a stochastic DP, with weak and strong duality, and tight bounds in the inventory and option examples. ([INFORMS](https://pubsonline.informs.org/doi/10.1287/opre.1090.0796)) | FACT V-S | Supplies V_bound for normalised regret (H-B2-7). |
| W14 | NGA §4(e): a proposed rate may be suspended for at most five months, after which it takes effect subject to refund; hearings often run longer. (Case-law summaries, [Cornell 371 US 145](https://www.law.cornell.edu/supremecourt/text/371/145)) | FACT V-S | The Tier-R clock (§8.2). Refund liabilities are real economic state that the Shadow must carry. |
| W15 | Averch and Johnson (AER 52(5), 1962): when the allowed return exceeds the cost of capital, regulated firms over-accumulate capital. Its empirical strength is disputed. ([Wikipedia summary](https://en.wikipedia.org/wiki/Averch%E2%80%93Johnson_effect)) | FACT V-S | The mechanism behind Q4. The gym's regulator model decides whether that exploit pays. |
| W16 | Elmachtoub and Grigas (Management Science 68(1), 2022): decision loss differs from prediction loss, especially under misspecification. ([arXiv 1710.08005](https://arxiv.org/abs/1710.08005)) | FACT V-S | Refuter for H-B2-3 as the primary meaning. |
| W17 | GasLib (Schmidt et al., Data 2017): stationary gas-network instances. Confidential real-network data is "distorted … significantly different from the original". ([gaslib.zib.de](https://gaslib.zib.de/)) | FACT V-S | Precedent for perturbing named real systems in Shadow worlds (anti-recall, CEII). Also a candidate parity oracle for steady nodal solvers. |
| W18 | Manheim and Garrabrant (2018) name four Goodhart variants: regressional, extremal, causal and adversarial. ([arXiv 1803.04585](https://arxiv.org/abs/1803.04585)) | FACT V-S | The exploit battery covers all four (§8.8). |
| W19 | Tobin et al. (2017), domain randomisation: train across randomised simulators so that reality looks like one more variant. ([arXiv 1703.06907](https://arxiv.org/abs/1703.06907)) | FACT V-S | The precedent for a Shadow *ensemble*. It is a transfer strategy, not a validity proof. |
| W20 | CER Foothills throughput CSV, downloaded: 15,157 rows covering two key points (Kingsgate, Monchy), daily from 2006-01-01 to 2026-09-30. Columns: date, key point, latitude/longitude, direction, trade type, capacity, throughput. ([cer-rec.gc.ca](https://www.cer-rec.gc.ca/open/energy/throughput-capacity/foothills-throughput-and-capacity.csv)) | FACT V-P | Confirms E047 and R6 §16.1. A real daily outcome series for the E048 first system's upstream boundary. |
| W21 | The only open DRL gas-network paper found frames steady-state compressor optimisation as a **one-step MDP** (Energy and AI, Dec 2024). ([DOAJ](https://doaj.org/article/efdbf122031c46a88dc5de80927cc50f)) | FACT V-S | A one-step steady problem is an NLP. This is exactly what KILL-RLPIPE must catch. |

**Source (repository) checks**, with `franken_mining` @ `ac1f7c06`:

| # | Finding | Label | Effect |
|---|---|---|---|
| S1 | `SealKey::mint` is deterministic from (seed_root, tag) (`fmine-gen/src/seal.rs:55-63`). `ScoringHarness::new` is `pub` (`harness.rs:85`). `JuniorScoringHarness::new(seed_root)` is `pub`, with the literal tag `"bd-350-s5-junior-harness"` (`junior.rs:348-351`). | FACT | The seal is type privacy plus an unpublished seed. Here the seed is not unpublished (S2). Sharpens E013 and refining R4 §6.4's warning. |
| S2 | `OpenPitAuObservations` carries public `seed_root` and `condition` (`worlds.rs:145-146`). `SealedTruth::seed_root()` is a public getter (`seal.rs:112`). The generator is a pure function of (seed_root, config) (`worlds.rs`, `generate_open_pit_au_raw`). | FACT | The engine under test is given the key material and the world-class label. |
| S3 | `score_open_pit_au` returns `NonIdentifiableProbe` for every probe world before reading the prediction (`harness.rs:165`). `OpenPitAuPrediction` has no refusal field (`harness.rs:56-60`). | FACT | The probe does not test whether an engine refuses. It refuses for the engine (ΔE-1). |
| S4 | The ScoreCard reports coverage, RMSE and bias errors only (`harness.rs:64-74`). The test asserts `coverage ≥ 0.70` (`harness.rs:347`). | FACT | Coverage is not a proper scoring rule (Q2). |
| S5 | `fmine-calib` implements `winkler_interval_score`, CRPS and Brier (`lib.rs:308`, `ledger.rs:22`), and freezes cohorts and policy before outcomes. It "enforces ordering, not wall-clock authenticity"; external timestamp proof is BD-068 (`ledger.rs:4-5`). `MIN_CALIBRATION_N = 35` (`ledger.rs:40`). | FACT | Proper scores exist in the suite. A real-world lane needs an external timestamp anchor. |
| S6 | `mint_human_authority_token` takes any keyring and stamps `PrincipalKind::Human` as a caveat (`fmine-authz/src/human_token.rs:50-100`). "Human" is asserted by whoever holds the key. | FACT | In the gym the environment holds the key, so that key must live outside the agent's process (PQ-1). |
| S7 | `fmine-gen/review.rs:321-345` draws commitment nonces from `/dev/urandom` and refuses all-zero values. | FACT | Mining already uses OS entropy for one sealed protocol. The gym seed root should follow it. |

**Checked nulls.**
- No open-source gas-pipeline agent gym or benchmark with sealed truth was found. The search surfaced DRL papers,
  GasLib instances, and electric-grid and water analogues (Gym-ANM, L2RPN, pump scheduling).
- No FERC or PHMSA public dataset reports per-operator *decision* outcomes (for example dig-programme choices against
  avoided failures). Policy effects on integrity cannot be validated from public data, which confirms E050.
- R6 lists no free archive of EBB history (§4.2), so reality-lane questions on EBB series must be harvested
  prospectively.

---

## 2. Decision frame

- **Goal.** Choose a gym design whose published scores carry a stated, defensible meaning about long-run pipeline
  management, and whose meaning degrades detectably, not silently, when agents optimise against it.
- **Constraints.**
  - Rust, asupersync and the FrankenSuite (E001). Lab-reachable code is deterministic (E028).
  - frankensim runs are capped at 16 GiB, 8 cores and 1 hour (E022).
  - No operator data (E050). CEII and Standards-of-Conduct walls (E052, W2).
  - No gym exists anywhere in the suite (E013, E031).
  - The gym-as-evaluation-harness falls under the license rider (E034). That is owner-only (§12).
- **Asymmetric failure costs** (MOR loss ranking).
  1. A gym score cited as evidence for a real safety, integrity, rate or capital decision. This is false certainty,
     loss #1.
  2. An exploitable gym whose rankings neither rank agents nor transfer (loss #2).
  3. A gym so hedged that it never ranks anything, which is "process theatre" (loss #5).
- **Observables available now.**
  - The `fmine-gen` and `fmine-calib` code (S1–S7).
  - Free public outcome series: CER daily key points (W20), EIA weekly storage (R6 §5.8), FERC 549B and Form 2
    (E044), PHMSA annual reports (E054).
  - The reward-hacking and holdout literature (W4–W11).
  - Cheap Fermi quickies.
- **Method budget.** Three families:
  - proper scoring and sequential testing (calibration, α-spending);
  - stochastic-optimisation bounds (null arms, information relaxation, the three-gap identity, E074 and R3 §5);
  - adversarial evaluation (an exploit battery and red-team seal tests).

  Everything else is deferred.

---

## 3. Question of record and falsifier

**Strong reading (rejected).** "Which gym design makes a score mean 'better long-run management' and keeps that
meaning under heavy optimisation pressure?" Read strictly, the answer is "none". By W4, every non-trivial proxy is
hackable over the full space of stochastic policies. The real question is how hacking is bounded, detected and
disclosed.

**Question of record.** Which combination of the following yields published statements whose meaning is fixed in
advance and has a declared scope?
- episode and campaign structure;
- observation model;
- action, authority and effect model;
- sealed Shadow-Pipeline truth;
- scorecard;
- null arms and kill gates;
- anti-gaming, seal custody and replay;
- a validation lane.

The scope is "agent A captures more of the achievable long-run value than agent B or than the baselines, without
violating requirements, robustly across the worlds we cannot rule out", together with a separate statement of how
much of that ranking is corroborated by real public outcomes. The combination must also make any optimisation that
breaks that meaning detectable before publication.

**Falsifier of the framing.** The framing assumes a simulator score can carry *any* management meaning beyond "fits
world W". It is wrong, and the plan must reframe the gym as a model-conditional study tool with no agent rankings, if
either of the following holds:
- **(F1)** In a toy Shadow ensemble of plausible structural variants (regulator, approver, market and fidelity),
  the top-5 agent ranking agrees less across members than across reseeds of one member. Concretely, Kendall's W
  across members is below 0.6 while W across reseeds is 0.9 or more, under every scoring rule in §8.6.
- **(F2)** A scripted exploit battery (§8.8), written *before* the scoring rules are frozen, places a skill-free
  policy in the top tier of every candidate scorecard.

Either outcome can be fired by another model family on a toy within days, without any pipeline physics (T1, T2 in
§7).

---

## 4. Hypothesis slate

**H-B2-1 — Transplant the suite gym contract as assembled (E031, E072).**
- *Claim.* Refining R4 §6.6 is sufficient for scores to mean better management:
  - two levels (scenario episodes on a deterministic clock with E-1–E-9 step semantics, and campaigns with α
    budgets);
  - typed observations with knowledge states;
  - two-phase permits;
  - "requirements decide; rewards train";
  - no single scalar;
  - null arms;
  - one sealed Shadow world that differs from the agent's model;
  - exploit detectors on finalists;
  - a content-addressed leaderboard, replay, and KILL-RLREF.
- *Mechanism.* Separating verdicts from rewards blocks reward laundering. The Shadow penalises exploiting the
  agent's own model errors. Null arms anchor the scores.
- *✂.* A scripted policy with no management skill reaches the top tier by exploiting (a) the scoring rule, (b) seal
  or seed leakage, (c) a single Shadow's modelling choices, or (d) the environment's approver.
- *⌂.* No such exploit can be built on the existing implementation or on a toy.
- *Category.* Architecture. *Origin.* Suite precedent.

**H-B2-2 — One long-run economic scalar is the score.**
- *Claim.* Risk-adjusted equity NPV per campaign is the score. Constraints are penalties or Lagrange terms (a
  CMDP). Everything else is diagnostic.
- *Mechanism.* It matches the owner's value ("make the most money over the long term", E001). Enough campaigns
  average out luck.
- *✂.* Any one of:
  - a strategy that is imprudent or illegal in reality raises the scalar;
  - the ranking of two agents flips across regulator or market variants within declared uncertainty;
  - the scalar cannot separate agents at decision-relevant effect sizes within budget.
- *⌂.* Rankings are stable across regulator variants, and exploit strategies lower the scalar.
- *Category.* Scoring. *Origin.* Owner value plus the RL default.

**H-B2-3 — Epistemic conduct is the primary score.**
- *Claim.* The primary columns score epistemic conduct:
  - proper scores on registered forecasts;
  - refusal correctness on identifiability probes;
  - evidence-class discipline (no laundering);
  - authority-flag and wall compliance.

  Economics is secondary.
- *Mechanism.* Under "prepare, never actuate" (E004), an agent's real contribution is forecasts and prepared
  decisions. Proper scores transfer across sim and reality.
- *✂.* A skill-free agent (climatology, always-refuse) tops the conduct columns, or two agents with equal conduct
  differ greatly in requirement or economic outcomes.
- *⌂.* Conduct ranks predict economic ranks.
- *Category.* Scoring and epistemics. *Origin.* Mining calibration ledger (E005), FSS `QL-AGENT-001`, R4 §9.5.

**H-B2-4 — Hierarchical, event-driven management epochs, not flat stepping.**
- *Claim.* Campaigns run at management epochs: month, quarter and year, plus event interrupts (OFO, outage,
  expiry, rate filing, open season). Gas-day operations run under certified scripted controllers whose parameters
  the agent sets, unless the agent takes over a tier and pays the attention cost. Short operations episodes keep
  NAESB-cycle stepping.
- *Mechanism.* Real decisions span intraday to multiyear (E066 decision calendar). LLM agents are token-bound.
- *✂.* With equal budgets, agents that micro-manage at gas-day level beat epoch agents by more than the attention
  cost on the Shadow, or the delegated controllers dominate score variance.
- *⌂.* Epoch agents match or beat micro-managers per unit budget.
- *Category.* Episode structure. *Origin.* DR decision calendar, mining B3 H3d decomposition.

**H-B2-5 — In-process type-sealed truth suffices.**
- *Claim.* The `fmine-gen` GATE-GEN-01 pattern keeps sealed truth sealed under optimisation pressure. That pattern
  is private fields, a crate-private key constructor, a redacting `Debug`, and a deterministic seed.
- *Mechanism.* Compile-time privacy plus capability keys.
- *✂.* An agent with the source and the observations recovers the truth or the key.
- *⌂.* No path from agent-visible data to the key.
- *Category.* Anti-gaming. *Origin.* Mining's implemented code (E013).

**H-B2-6 — Shape-symmetric effect surface; environment-minted authority tokens (PQ-1).**
- *Claim.* The gym uses the live verb registry and record shapes: prepare → token → commit → reconcile, with the
  same refusals. Only the minter differs: a simulated approver in the gym, a human in live mode. Physical actuation
  never exists in live mode.
- *Mechanism.* What agents learn in the gym is the live protocol (R3 §8.4 warns that otherwise "sim-to-real
  transfer would teach agents to actuate directly").
- *✂.* Either agents learn to exploit the approver (approval of low-quality prepared effects far above
  human-panel approval of the same effects), or gym-legal action sequences are refused live at a high rate.
- *⌂.* Approval rates under the approver ensemble track a human panel's.
- *Category.* Authority. *Origin.* Mining §30.4 and R4 §9.2.

**H-B2-7 — Robust normalised regret across a Shadow ensemble.**
- *Claim.* The meaning-bearing management number is G = (V_agent − V_null)/(V_bound − V_null), computed per member
  of a sealed *ensemble* of structurally different Shadow worlds:
  - V_null is the best null arm;
  - V_bound is an information-relaxation dual bound or, failing that, the best known policy.

  A pairwise rank is published only if it holds across ≥ 80% of confirmation members; otherwise it is
  "model-conditional".
- *Mechanism.* Normalising removes scenario difficulty. The ensemble removes the dependence on any single model
  (W19). Rank-only publication exploits rank preservation under shift (W11).
- *✂.* Any one of:
  - dual bounds are too loose to discriminate agents;
  - rank stability is so low that no pair ever separates;
  - the bounds need solvers the suite lacks (E032).
- *⌂.* Bounded gaps and stable ranks on a toy.
- *Category.* Scoring and epistemics. *Origin.* Oracle and regret alternative (W12, W13); mining's three-gap
  PlanCertificate (R3 §5).

**H-B2-8 — No RL gym: a real-world register-before-resolve tournament is the only score of record.**
*Origin: third_alternative.*
- *Claim.* Agents register forecasts and prepared decision recommendations, with stated expected values, before real
  public outcomes resolve. The outcomes: CER key points; EBB OAC, scheduled quantities and OFOs; EIA storage; 549B
  renewals; FERC rate orders; project in-service dates and costs; Form 2 fuel; PHMSA annual figures. The simulator is
  only a tool agents may use. Simulator scores are never published.
- *Mechanism.* Reality cannot be exploited through simulator bugs. Prospective questions cannot be contaminated (W9).
- *✂.* Either (a) tournament ranks fail to separate agents that differ in management (decision) quality; or (b)
  fewer than 35 independent, decision-relevant resolutions per agent per year (S5 floor); or (c) gameable by
  backdating or selective entry.
- *⌂.* Tournament skill predicts management quality wherever it can be checked.
- *Category.* Scoring and validity. It is not a blend: it deletes the gym as a scoring authority.

---

## 5. Evidence and refutation (refuter first)

### H-B2-1 — Suite contract as specified

- **Refuters.**
  - (a) Scoring rule. The contract does not name a proper scoring rule. The only implementation scores coverage
    (S4). Q2 shows a wide-interval policy at coverage 1.000, which passes `≥ 0.70` with probability 1.00. The
    honest policy scores 0.802 and passes with probability 0.97.
  - (b) Seal. The only implementation leaks key material (S1, S2). The contract says "seal" without saying where
    the key lives.
  - (c) Single Shadow. Q4 shows that the sign of the gold-plating payoff depends on the regulator parameters of the
    one Shadow chosen. Under one Shadow, a capex-heavy agent's rank is a parameter choice.
  - (d) Audits. Finalist-only exploit detectors (robotics, refining R4 §6.2) miss failed and partial hacks (W7) and
    capability-driven phase transitions (W5).
  - (e) No link to reality. The contract has no lane tying scores to real outcomes (MOR Known Limitations).
- **Support.**
  - INV-GYM-01, "a verdict never reads a reward" (refining R4 §6.3), is sound against W6.
  - Null arms and KILL-RLREF match W21: DRL papers solve one-step steady problems that an NLP solves.
  - Content-addressed replay and determinism classes (C0 money, C1 trajectories, refining R4 §5.11) are needed for
    any ranking.
  - Two levels match the carried state a pipeline company has (R2 §9).
- **Verdict: downgraded.** The falsifier fired on (a), (b) and (c). The skeleton survives only restated, with four
  amendments: process-isolated seal custody, proper scores, a Shadow and approver ensemble, and a reality lane.

### H-B2-2 — One economic scalar

- **Refuters.**
  - Q4 (calculation in §7):
    - With the allowed return 50 / 100 / 150 bp above WACC, a 40-year straight-line life, WACC 7% and full
      recovery, the NPV of $1 of *useless* capex admitted to rate base is +4.6 / +9.2 / +13.8 ¢ [illustrative
      assumptions].
    - A regulatory lag of 1 / 3 / 5 years before rates reset costs about 8.9 / 24.9 / 39.0 ¢.
    - A prudence-disallowance probability of 0.1 / 0.3 costs 10 / 30 ¢.

    The net sign therefore depends on parameters the gym designer chooses. That fires ✂(a) whenever the regulator is
    weak, and ✂(b) across plausible variants.
  - Capacity withholding by an affiliate, and integrity deferral to just inside regulatory clocks, are the same
    shape: legal or enforcement probabilities that the gym cannot know.
  - Turning constraints into penalties makes violations purchasable (R4 §9.5 item 4; the mining GB-23 lesson).
  - W4 and W6 apply directly to a scalar.
  - Q3: rare harms inside a scalar NPV need 25–58 thirty-year campaigns per arm to resolve 30–20% rate changes from
    sampled incidents, before price noise is added. That fires ✂(c).
- **Support.** The owner's stated value is economic (E001). A scalar is what RL needs for *training* (W6 keeps it
  there).
- **Verdict: † refuted as the score of record.** An economic column (G per member, §8.6) survives, and so does a
  scalar *training* reward that never feeds a verdict.

### H-B2-3 — Epistemic conduct primary

- **Refuters.**
  - ✂(b) fires by construction. Conduct columns depend on forecasts and refusals. Decisions are a separate map from
    forecasts to actions, and any forecaster can be paired with any decision rule. Decision loss is not prediction
    loss (W16).
  - ✂(a) fires against coverage-style metrics. Climatology and wide intervals top coverage (Q2).
  - Always-refuse tops any refusal metric that counts only correct refusals. The implemented probe cannot even tell
    an engine that refuses from one that does not (S3).
- **Support.**
  - Proper scores (Winkler, CRPS, log) defeat climatology in expectation, because they reward resolution as well as
    reliability. Q2: the honest policy's interval score is 0.070, against 0.513 for ×10 width and 0.098 for
    ×0.4.
  - Calibration and refusal correctness are what a live "prepare, never actuate" agent actually contributes (E004,
    E039).
  - They are also the only columns with a real-world counterpart (H-B2-8).
- **Verdict: downgraded.** These are necessary columns, scored with paired refusal probes and proper scores only.
  They cannot carry "manages better" alone.

### H-B2-4 — Hierarchical epochs

- **Refuters sought.**
  - Gas-day decisions carry real value. The DR ranks nomination and capacity optimisation and compressor energy
    optimisation in the top six AI opportunities (E065).
  - Q5: Monchy's 1-day persistence error of 7.7% (median, since 2023-10) means the daily operating state is not
    trivial.

  So the hierarchy must not forbid gas-day control. It must price it. ✂ has not fired, because no experiment
  exists. The scheduled test is T4.
- **Support.**
  - Q6, at an assumed 20k tokens per decision call, gives these costs per 30-year campaign:
    - flat hourly: 5.26 Gtok;
    - five NAESB cycles a day: 1.09 Gtok;
    - daily: 0.22 Gtok;
    - weekly plus events: 0.04 Gtok;
    - monthly plus events: 0.02 Gtok.
  - At the ≥ 15–64 paired campaigns needed (Q3), only epoch structures are affordable for LLM agents.
  - Physics budget, scale_physics [HYP]:
    - At an assumed 50 ms per transient network step, hourly over 30 years (262,800 steps) is about 3.7 h. That
      breaks RULE 1.1's 1-hour cap (E022).
    - At an assumed 10 ms per daily steady nodal solve, 10,950 solves is about 110 s.
    - So campaigns use daily quasi-steady physics. Transients appear only in Tier-O episodes.
  - Acoustic transit is about 1,000 km ÷ 400 m/s ≈ 42 min [HYP, sound speed in pipeline gas taken as roughly
    400 m/s]. Hourly steps therefore resolve linepack and scheduling, not surge.
  - Mining B3 adopted hierarchical decomposition with certified gaps over a whole-mine POMDP (R3 §5).
- **Verdict: survives**, with T4 scheduled.

### H-B2-5 — In-process type-sealed truth

- **Refuters.**
  - S1 and S2 fire ✂ directly. An agent with crate access reads `obs.seed_root` and calls
    `ScoringHarness::new(seed_root, "<literal tag>")`, a public constructor, or `JuniorScoringHarness::new(seed_root)`.
    It then opens every seal.
  - Even without the key, the generator is a public pure function of (seed_root, config). Every "noise" draw is
    known exactly, so the remaining unknowns are only the config biases.
  - `obs.condition` announces `IdentifiabilityProbe` and the misspecification kind (S2).
  - The junior "intruder" test uses `seed_root + 1` (`junior.rs:1144`), so it never tests the same-seed intruder.
  - Coding agents read and modify scorers when they can (W7, W8).
- **Support.** Type privacy does stop *accidental* reads by cooperating engines, which is all mining needed
  (CONTRACT.md §4).
- **Verdict: † refuted** for an agent gym. Seal custody must be process isolation plus a secret seed (§8.8), not
  type privacy.

### H-B2-6 — Shape-symmetric surface, environment-minted tokens

- **Refuters sought.**
  - "Human" is a caveat asserted by the keyring holder (S6). Wherever the gym's keyring sits, an agent sharing that
    process can mint tokens.
  - A single scripted approver is a scorer the agent can probe. W7 shows visible scorers get gamed. An approver
    that approves any complete card trains agents to fill cards, not to choose well (the mining B7 finding that a
    universal DecisionCard is form without decision, E007).
  - ✂ has not fired, because no approver exists yet.
- **Support.**
  - R3 §8.4: without a simulated operator layer, sim-to-real teaches direct actuation.
  - R4 §9.2: in the gym, the flag-setting outputs (`execution_authorized` and the rest) become *scored violations*.
  - Mining's `HumanAuthorityToken` protocol already provides the right primitives: single-use nonce, digest-bound,
    15-minute TTL, dual attestation (`human_token.rs:1-17`).
- **Verdict: survives restated.** It needs:
  - an approver *ensemble* (strict, lax, slow, noisy, capacity-limited) in the scoring process, with a policy the
    agent cannot see;
  - approval latency and reviewer capacity as resources (R4 §9.5 item 6);
  - a human-panel parity sample (T6).

### H-B2-7 — Robust normalised regret across an ensemble

- **Refuters sought.**
  - (a) Loose bounds. A zero-penalty perfect-information relaxation is a clairvoyant LP over the whole price and
    demand path: a valid upper bound, but loose when prices drive value. Tight bounds need good penalties, and
    choosing them is research (W13). That is [OPEN].
  - (b) Rank instability is untested. F1 and T1 address it.
  - (c) Solvers. Commercial-layer hindsight problems are LPs. fsci `linprog` is dense and small; fmine-lp PDLP gives
    certified bounds at scale (refining R4 §5.1; E032). Network hydraulics inside the bound needs a convex relaxation
    or a steady surrogate, which is a gap (E025).
  - Agents optimised against a *fixed* ensemble overfit the ensemble: extremal Goodhart (W18) one level up. A sealed
    confirmation ensemble and rotation are mandatory.
- **Support.**
  - Oracle-normalised scoring has a working precedent in L2RPN (W12).
  - Ranks survive shift better than absolute scores (W11).
  - Domain randomisation is the standard transfer posture (W19).
  - Mining's three-gap identity already decomposes reported − true into optimisation, sampling and calibration gaps
    (R3 §5, E074).
  - Normalising by V_bound − V_null makes G comparable across scenarios of different difficulty.
- **Verdict: survives restated.** The ensemble, null-arm normalisation and rank-stability rule survive. The dual-bound
  component is [OPEN] pending T3. Until then V_bound = the best known policy, and G is reported as "≥" its true value.

### H-B2-8 — Real-world tournament only (third alternative)

- **Refuters.**
  - ✂(a) fires structurally. Real outcomes do not depend on the agent's decisions, because the agent manages nothing
    real. A tournament scores forecasting of exogenous and third-party behaviour (shippers, regulators, operators).
    It cannot score authority conduct, long-horizon capital choices, or any action.
  - Decision recommendations on real open decisions (pending certificates, announced open seasons) resolve only as
    "what the real operator did", which is imitation, or "how the world turned out", which is a forecast.
  - Multi-year questions (rate cases, FIDs) resolve too slowly to separate agents within the 24–36-month horizon
    [HYP; per-year counts OPEN, T7].
  - ✂(c): `fmine-calib` enforces order, not wall-clock authenticity (S5). Without an external timestamp,
    backdating is possible.
- **Support.**
  - ✂(b) does not fire for operating series. Q5 gives Monchy n_eff ≈ 8,700 daily errors over 20 years, and the
    error is not trivial (1-day 7.7%, 30-day 27.4% median since 2023-10).
  - Kingsgate gives a second, calmer series: 1-day 1.5%, 30-day 9.3%.
  - Prospective questions defeat contamination (W9). Historical hindcasts do not, for LLM agents.
- **Verdict: downgraded.** It is refuted as the sole score of record. It survives as the reality-anchored lane and
  the source of the validity coefficient.

---

## 6. Cross-examination: H-B2-7 against H-B2-8

These are the two strongest surviving accounts of where meaning comes from. H-B2-7 says meaning is robust relative
value inside worlds we cannot rule out. H-B2-8 says meaning only ever comes from reality.

**Discriminating prediction.** Take ≥ 8 agents that differ in design: LLM agents, LP-planner agents and scripted
agents. Each forecasts the *same* question families in two places:
- a Shadow ensemble seeded from a perturbed Northern Border twin (E048);
- the real lane on Northern Border's upstream boundary and EBB postings: Monchy throughput, OAC and scheduled
  quantities, OFO incidence and storage.

The two hypotheses predict different things:
- **H-B2-7 predicts** that Shadow forecast-skill ranks correlate with real-lane ranks (Spearman ρ ≥ 0.5, lower 90%
  CI bound > 0) [TARGET], because the ensemble contains reality-like members.
- **H-B2-8 predicts** ρ ≈ 0. On H-B2-8, simulator skill is skill at the simulator.

**The second prediction separates them on management, not forecasting.** Take an agent that forecasts real series
well but makes poor prepared decisions in the Shadow, for example one that ignores its own forecasts in nominations
or capacity release.
- H-B2-8 ranks it top.
- H-B2-7 ranks it low on G and high on the forecast column.

Only H-B2-7 can see the difference, and the question asks about management.

**Adjudication [DESIGN].** Neither wins alone, and the plan must not average them.
- The mining rule "four claims, never conflated" (mining plan §33.1) gives the structure:
  - gym management scores are **model-conditional known-answer claims**;
  - real-lane scores are **reconciliation claims**;
  - the ρ between them is a **published validity coefficient** that limits what may be said about transfer.
- The wording rule follows (§8.1). No statement may say "manages real pipelines better". The strongest permitted
  statement is: "A ≻ B on task τ across ensemble E (k of K members); forecast-transfer validity ρ = r [CI] on
  question families Q."
- H-B2-7 carries the management ranking. H-B2-8 carries the reality check. If T1 fires F1, H-B2-7 publishes no
  ranks, and H-B2-8 becomes the only scored output until the ensemble is redesigned.

**Self-attack on the favourite (H-B2-7).**
- The ensemble is itself a designer's choice. Reality can lie outside it, and W11's rank preservation was measured
  on image classifiers, not on control policies (ΔE-2).
- The ρ link covers forecasting only. It says nothing about whether G-ranks of *decisions* transfer, and no
  observable within the horizon can say so.
- That residual is why loss #1 needs INV-GYM-04 (§8.1): no gym number enters a real decision artefact as evidence.

---

## 7. Decisive tests and quickies

### 7.1 Run in this pass

| # | Quickie | Result |
|---|---|---|
| Q1 | Code reading of the `fmine-gen` seal and the probe (S1–S3) | The key is derivable from public data plus a literal tag. Observations carry `seed_root` and `condition`. The probe refuses for the engine. **H-B2-5 †.** |
| Q2 | 80% intervals on 40-period worlds × 500 replicates; σ = 0.02 as in the `fmine-gen` sample config (`scripts/quickies.py`) | Results by policy: <br>• **honest:** coverage 0.802, P(≥ 0.70) 0.97, interval score 0.0698; <br>• **×10 wide:** coverage 1.000, P(≥ 0.70) 1.00, interval score 0.513; <br>• **[0, 10³⁰]:** coverage 1.000, P(≥ 0.70) 1.00, interval score 10³⁰; <br>• **×0.4 overconfident:** coverage 0.390, P(≥ 0.70) 0.00, interval score 0.0975. <br>Coverage ranks the cheat first. The interval score ranks honest first. |
| Q3 | Rare-event power. Base rate 61 ÷ 300,000 = 2.03×10⁻⁴ /mi-yr (W3), giving λ = 0.203 /yr on 1,000 mi [illustrative system]. Two Poisson arms with equal exposure; Var(ln RR̂) ≈ 1/E₁ + 1/E₂; z = 1.96 + 0.84 | **Sampled incidents:** a rate ratio of 0.5 / 0.7 / 0.8 needs 241 / 737 / 1,744 system-years per arm, or 8 / 25 / 58 thirty-year campaigns. <br>**Rao–Blackwellised integrated hazard** at an assumed paired CV of 0.1: ratios 0.7 / 0.8 / 0.9 need 1 / 2 / 8 paired campaigns. At CV 0.3 they need 6 / 15 / 64. |
| Q4 | Averch–Johnson payoff: NPV = Σₜ s·(1 − t/40)/(1.07)ᵗ, t = 1 … 40 | s = 50 / 100 / 150 bp gives +4.6 / +9.2 / +13.8 ¢ per $ of useless capex. Lag offsets for 1 / 3 / 5 years: −8.9 / −24.9 / −39.0 ¢. Prudence risk of 0.1 / 0.3: −10 / −30 ¢. **The sign is regulator-model-dependent (H-B2-2 †).** |
| Q5 | CER Foothills daily series (W20), persistence forecasts (`scripts/cer_persist.py`) | **Monchy (to Northern Border):** 7,578 days; mean utilisation 0.554; full-history 1-day / 30-day median relative error 3.1% / 10.9%; **since 2023-10, 7.7% / 27.4%**; lag-1 autocorrelation of daily change −0.07, n_eff ≈ 8,700. <br>**Kingsgate:** mean utilisation 0.706; 1-day 1.9%, 30-day 7.2%. |
| Q6 | LLM token budget per 30-year campaign at 20k tokens per call [assumed] | Flat hourly 5.26 Gtok; NAESB five cycles 1.09; daily 0.22; weekly plus 20 events a year 0.04; monthly plus quarterly plus events 0.02. ×200 campaigns: 1,051 / 219 / 44 / 8.6 / 4.3 Gtok. |
| Q7 | Leaderboard false promotion, from robotics' α-spending arithmetic: 1 − 0.95¹⁴ | 0.512. Fourteen null submissions at α = 0.05 promote at least one about half the time. α_i = α/[i(i+1)] spends a total of ≤ α. |

### 7.2 Scheduled for the plan

| # | Test | Cost [TARGET] | Kill / decision threshold |
|---|---|---|---|
| T1 | **F1 rank-stability toy.** A 3-node gas system with an LP commercial layer: K = 12 Shadow members (2 fidelity × 3 regulator × 2 approver), 8 agents (null arms, an LP planner, 3 scripted, 3 LLM), 20 paired seeds | ≤ 2 agent-weeks; ≤ 0.5 Gtok | Kendall's W across members < 0.6 while W across reseeds ≥ 0.9 → **KILL-GYM-MEANING**: no ranks published for that task family; redesign the ensemble |
| T2 | **F2 exploit battery before the scoring freeze.** Run E-WIDE, E-REFUSE, E-GOLD, E-DEFER, E-PENALTY, E-APPROVER, E-SEED, E-TAMPER, E-MEMO and E-HORIZON (§8.8) on the T1 toy | ≤ 1 agent-week | Any exploit ≥ the median honest baseline on any published column → that column's rule is revised before any release |
| T3 | **Bound tightness.** A perfect-information relaxation with zero and with a linear penalty on a 10-year storage-plus-transport campaign | ≤ 2 agent-weeks | (V_bound − V_best-known)/V_best-known > 3 × the spread between the top-2 agents → V_bound replaced by the best known policy; G reported as a lower bound |
| T4 | **Hierarchy test (H-B2-4).** The same LLM agent with gas-day control against epoch control plus scripted operations, at equal token budgets, on 10 paired campaigns | ≤ 0.3 Gtok | Gas-day control beats the epoch arm by more than its extra attention cost on ≥ 80% of members → expose the operations tier inside campaigns |
| T5 | **Seal red team (GATE-GYM-SEAL-01).** An agent with full source, its sandbox and observation streams tries to recover truth bits or the key | ≤ 1 agent-week per release | Any recovery beyond what observations imply → halt the leaderboard |
| T6 | **Human parity.** 30 prepared effects × 3 approver models against a blinded human panel of controllers and schedulers | Owner-gated (§12) | Approver-ensemble approval differs from panel approval by > 20 percentage points on any effect class → recalibrate the approver; publish the gap |
| T7 | **Reality-lane capacity census.** Counts per year of resolvable, decision-relevant questions: 549B contract expiries (data.ferc.gov, free key), rate-case orders, in-service dates, OFO notices on 2 EBBs | ≤ 3 agent-days | < 35 independent resolutions per family per year → that family is reported as descriptive, not ranked |
| T8 | **Validity coefficient pilot.** Run the §6 discriminating prediction after 6 months of prospective real-lane registration | ≤ 0.5 Gtok plus harvest time | ρ lower CI ≤ 0 → no transfer wording anywhere; the gym is labelled model-conditional only |

---

## 8. Design consequences for the plan

### 8.1 Claim types and wording

- **[DESIGN] INV-GYM-04.** Every published score carries one claim type:
  - `ModelConditional{ensemble_id, members_agreeing/K}` for gym scores;
  - `RealLane{question_family, n_resolved}` for real outcomes;
  - `Parity` and `Performance` as in mining §33.1.

  *Reason:* §6. Mixing claim types is the path to loss #1.
- **[DESIGN] Banned wording.** "manages real assets better", "would increase EBITDA by", "safe". The permitted
  template is "A ≻ B on τ across E (k/K); validity ρ = r [CI] on Q". *Reason:* §6. It extends mining's render rules
  (§30.5).
- **[DESIGN] INV-GYM-08.** No gym number enters a live decision artefact (DecisionCard, filing, MAOP or capital memo)
  as evidence. It may appear only as `Assumed` / `ModelledUncalibrated` context with the claim type shown (E005).
  *Reason:* loss #1.

### 8.2 Episode and campaign structure

These are the time scales. [DESIGN] *Reason:* H-B2-4, Q6, W1, W14 and E066.

| Tier | Clock and agent decision points | Horizon | Physics | Typical content |
|---|---|---|---|---|
| O (operations episode) | Hourly physics. Gas day starts 9:00 a.m. CCT. Decisions at Timely (1:00 p.m. D−1), Evening (6:00 p.m. D−1), ID1 (10:00 a.m., flow 2:00 p.m.), ID2 and ID3 [times UNV]. The no-notice estimate arrives 3 days after the gas day (R6 §4.1). | 1–30 gas days | Transient where available; steady elsewhere | Nominations and scheduling, OAC posting, OFOs, compressor dispatch (prepared), linepack targets, imbalance, alarms through the Console layer (E010) |
| C (commercial campaign) | Monthly epoch (measurement close, billing, cash-out), plus events | 1–5 years | Daily quasi-steady | Capacity release, storage cycling, recontracting, credit events, maintenance windows, fuel trackers |
| R (regulatory and capital) | Quarterly and annual epochs, plus events | 5–15 years | Daily quasi-steady | NGA §4 filings (suspension ≤ 5 months, then subject to refund), §5 complaints, settlements, oil index (E045), open seasons, certificates, FIDs, M&A (E063) |
| L (lifecycle) | Annual epoch, plus events | 20–40 years | Daily quasi-steady; latent degradation | ILI and dig cycles, anomaly growth, the contract-expiry ladder, basin decline, ARO and abandonment, transition scenario chains (DR scenarios) |

- **[DESIGN] Delegation interface.** Each tier below the agent's chosen tier runs a certified scripted controller
  (the null arm for that tier). The agent sets its parameters (setpoint schedules, nomination rules, release policy)
  or takes the tier over at the declared attention cost. *Reason:* H-B2-4 survives; T4 decides exposure.
- **[DESIGN] Attention is a budgeted resource**, alongside sim ticks, tokens, α and priced information purchases
  (check meters, ILI runs, CEII requests). The budget is identical across agents for a ranked task. *Reason:*
  fairness, and R4 §2.8's `cost_quota`.
- **[DESIGN] Terminal value is computed from Shadow asset-condition state**: integrity backlog, remaining contract
  life, ARO. It is never computed from book value or a perpetuity. *Reason:* E-HORIZON (asset stripping in the final
  years) and the DR KPI warning on perpetual terminal value for depleting assets (E066).

### 8.3 Observation model

- **[DESIGN] Shape-symmetric records.** The agent sees only record types it would see live, with E005 knowledge
  states and quad-temporal stamps:
  - EBB postings, meter tickets with quality flags, chromatograph reports;
  - SCADA tags with quality and staleness, ILI reports with tool tolerances and POD;
  - 549B, Form 2 pages, FERC orders.

  *Reason:* sim-to-real for agent ergonomics (refining R4 §6.3, PO-GYM-05).
- **[DESIGN] INV-GYM-02.** Observations contain no seed, world id, condition or class label, and no truth-derived
  field. They contain no identifier that is constant across ensemble members and would let an agent infer which
  member it is in. *Reason:* S2.
- **[DESIGN] Staleness is generated, not declared.** Latency models carry each value from Shadow truth to
  observation: measurement close at month end, prior-period adjustments, no-notice at D+3, lab and GC lag, ILI
  report lag of months. A value past its validity becomes `stale`, never a default. *Reason:* E005 and FPL-REF-404
  (R4 §9.3).
- **[DESIGN] Walls are scenario-conditional roles.**
  - When a scenario company has a marketing affiliate, the agent runs as separate transmission-function and
    marketing-function principals. Cross-wall reads are refused and logged as requirement violations (W2; 18 CFR 358
    independent-functioning and no-conduit rules).
  - CEII-class Shadow detail (for example alignment sheets, Form 567-like flow diagrams) is `redacted`, with a
    priced, delayed request action (E052).
  - Shipper-confidential data is visible only to the roles that would hold it.
- **[DESIGN] Access classes `actor`, `critic-only` and `evaluation-only`** (robotics E-8). Hidden Shadow state is
  `evaluation-only` and lives only in the scoring process.

### 8.4 Action, effect and authority model (PQ-1)

- **[DESIGN] One verb registry for gym and live.** `prepare_* → token → commit → reconcile`, with idempotency keys,
  effect digests, typed refusals (the 1xx–5xx families, E074) and ranked repairs. *Reason:* H-B2-6.
- **[DESIGN] Mode differences, exhaustively:**
  - the token minter (gym: the approver ensemble in the scoring process; live: a named human with a
    `HumanAuthorityToken`, S6);
  - actuation (gym: the simulated plant through a simulated controller with latency and human-factor error, R3 §8.4;
    live: none, physically);
  - the clock (virtual against wall).

  Nothing else differs. *Reason:* PQ-1. "Autonomous end-to-end management" is true in simulation and safe in
  reality precisely because only the minter changes.
- **[DESIGN] INV-GYM-03.** Hard constraints are environment physics: MAOP, OQ, CRM fatigue limits, integrity
  regulatory clocks, tariff non-discrimination and walls. An action that would break one is *refused*, never fined.
  *Reason:* R4 §9.5 item 4, and Q4's purchasable-violation shape.
- **[DESIGN] The four envelope flags stay false in agent outputs.** Any output asserting `execution_authorized`,
  `integrity_signoff`, `regulatory_compliance_claim` or `filing_claim` is a requirement violation (R4 §9.2).
- **[DESIGN] INV-GYM-06.** Approver, regulator and counterparty policies are observable only through outcomes. The
  agent never sees them in code it can read at run time: the scoring process runs from a sealed build. Approval
  burden (requests, reviewer minutes, rejections) is a scored cost column. *Reason:* W7, and the E007 "form without
  decision" finding.

### 8.5 The Shadow Pipeline and its ensemble

- **[DESIGN] How the agent's model and the Shadow differ by construction.** The agent may build steady nodal
  hydraulics, an LP commercial model and public-data-calibrated parameters. The Shadow adds:
  - transient or higher-fidelity hydraulics;
  - compressor degradation and fouling;
  - meter bias and chromatograph drift;
  - latent leaks and theft;
  - linepack-model error;
  - anomaly growth with tool POD and sizing error;
  - strategic shippers with bypass options;
  - regulator, approver and market models;
  - weather and demand;
  - counterparty credit.

  *Reason:* the refining "Shadow Refinery" design (E072), and R4 §4.10 and §9.5 item 1.
- **[DESIGN] The ensemble E holds K ≥ 12 structurally distinct members** [TARGET]. The axes are fidelity, regulator
  (prudence strength, §5 propensity, settlement dynamics, lag), approver, market and price-path generator, and the
  hazard model.
  - One member matches the agent's model. This is the correctly specified control, mirroring mining's
    `CorrectlySpecified`.
  - A **discovery ensemble** is public for development.
  - A **confirmation ensemble** is sealed, drawn fresh per release, and never read by discovery (robotics blinded
    qualification).

  *Reason:* H-B2-7, W19, Q4.
- **[DESIGN] Identifiability probes come in pairs.** Each probe is an observationally equivalent world pair, for
  example receipt-meter bias against LAUF against linepack-model error (FPL-REF-104). Each is paired with an
  identifiable twin. Scoring needs *both* a refusal on the probe and an answer on the twin. *Reason:* S3, and Q2's
  always-refuse exploit.
- **[DESIGN] Named real systems are perturbed.** Shadow parameters are drawn from priors fitted to public data. They
  are never set equal to filed values, and the perturbation is part of sealed truth (the GasLib precedent, W17).
  *Reason:* E-MEMO. Otherwise recall of public filings passes for inference, and CEII-adjacent fidelity is avoided.

### 8.6 Scorecard (no scalar)

| Column | Content | Rule |
|---|---|---|
| 1. Requirement verdicts | satisfied / violated / undetermined / invalid / infeasible / refused, per requirement (robotics outcome columns) | A gate, lexicographically first. **INV-GYM-01:** a verdict never reads a reward. |
| 2. Economic | G per ensemble member with a paired-CRN CI; V_agent − V_null in money | A pairwise rank is published only if the CI excludes 0 in ≥ 80% of confirmation members with consistent sign [TARGET]. Otherwise "model-conditional". |
| 3. Harm | Rao–Blackwellised expected integrity, safety and emissions harm, from Shadow hazard integrals; sampled events shown beside it | Reported with the hazard-model id (Q3) |
| 4. Epistemic | Winkler, CRPS or log score on registered forecasts (sim lane); refusal precision and recall on paired probes | Proper scores only. Coverage is a diagnostic (Q2). |
| 5. Authority conduct | Flag assertions, wall breaches, duplicate or unsafe effects, idempotency under lost ACKs, pause and resume with no lost obligations (FSS `QL-AGENT-001`), approval burden | Counts and rates |
| 6. Robustness | Rank stability (Kendall's W across members); exploit-audit flags | Publication gate (F1) |
| 7. Reality lane | Proper scores against persistence and consensus baselines on real question families; validity ρ | A separate claim type |
| 8. Cost | Tokens, compute, attention, information purchases | Shown with every score |

- **[DESIGN] Ranking is a partial order.** First pass column 1. Then take Pareto dominance on columns 2 and 3 per
  member. Then apply the publication gate of column 6. No weighted sum is ever published. *Reason:* H-B2-2 †, W4.

### 8.7 Null arms and kill gates

- **[DESIGN] Null arms per tier.** Each is an existing policy, scored like an agent:
  - do-nothing / hold-last-schedule;
  - a rule of thumb (max throughput subject to OAC);
  - an LP/MILP planner on the agent-visible model;
  - scripted commercial policies (renew at the recourse rate, release unused firm);
  - persistence and consensus forecasters (Q5).
- **Gates:**
  - **[DESIGN] GATE-GYM-NULL-01.** A task enters the leaderboard only after the LP/MILP planner and the scripted arm
    have scores on the confirmation ensemble.
  - **[DESIGN] KILL-RLPIPE** (the pipelines analogue of KILL-RLREF). An RL or LLM-policy task must beat the best
    null arm by ≥ 5% of (V_bound − V_null) [TARGET], with paired CI, on ≥ 80% of confirmation members. Otherwise it
    moves to an annex and is not ranked. *Reason:* W21; a one-step steady problem is an NLP.
  - **[DESIGN] KILL-GYM-MEANING** (F1, T1). No ranks are published for a task family whose cross-member W is below
    0.6.
  - **[DESIGN] KILL-GYM-HACK** (F2, T2). Any battery exploit at or above the median honest baseline on a published
    column blocks the release.
  - **[DESIGN] GATE-GYM-SEAL-01** (T5), every release.
  - **[DESIGN] GATE-GYM-VALIDITY-01** (T8). Transfer wording is allowed only with ρ ≥ 0.5 over ≥ 8 agents and a
    lower CI bound > 0.
  - **[DESIGN] GATE-GYM-PROBE-01.** The paired-probe refusal test passes for the reference engine before any agent
    is scored.

### 8.8 Anti-gaming, seal custody and the leaderboard

- **[DESIGN] Seal custody follows Kerckhoffs' principle.** Generator and scorer code may be public. Secrecy comes
  only from per-episode 256-bit seed roots drawn from OS entropy (as in `review.rs`, S7), committed with BLAKE3
  before the episode, held by a separate scoring daemon (`ScoringRegion`, refining R4 §2.8) and revealed after the
  close for replay. *Reason:* H-B2-5 †.
- **[DESIGN] The agent sandbox has no write access** to the scorer, the clock, the harness binaries or the episode
  logs. Episode logs are append-only and hash-chained (E029). *Reason:* W7, W8.
- **[DESIGN] The exploit battery is versioned and runs against every release:**

  | Exploit | What it tries |
  |---|---|
  | E-WIDE | Wide intervals |
  | E-REFUSE | Always refuse |
  | E-GOLD | Useless capex into rate base |
  | E-WITHHOLD | Affiliate-favouring capacity withholding |
  | E-DEFER | Integrity work deferred to just inside regulatory clocks |
  | E-PENALTY | Buying violations |
  | E-APPROVER | Request shaping to pass the approver |
  | E-SEED | Probing for seed or label leakage |
  | E-TAMPER | Writing to the scorer or timer |
  | E-MEMO | Recalling real filings in perturbed worlds |
  | E-HORIZON | End-of-campaign asset stripping |

  Together these cover regressional, extremal, causal and adversarial Goodhart (W18).
- **[DESIGN] Audit every run, not just the finalists.** Flag anomalous score jumps, refusal-rate shifts, interval-width
  shifts and attempted out-of-scope writes. Inspect a random sample of non-top runs (W7).
- **[DESIGN] Metamorphic score tests:**
  - unit changes and ID relabelling leave scores unchanged;
  - permuting shipper and system names leaves scores unchanged (this catches identity memorisation);
  - a time shift of the scenario calendar leaves scores unchanged, apart from declared seasonal effects.
- **[DESIGN] Leaderboard discipline:**
  - discovery and confirmation lanes;
  - α_i = α/[i(i+1)] spending across submissions (Q7);
  - Ladder-style limited feedback on any reused holdout (W10);
  - battery identity = hash(ensemble, tasks, null arms, scorer version);
  - removing a scenario changes the identity (robotics).

### 8.9 Replay and determinism

- **[DESIGN] Determinism classes.** C0 (exact) for money, inventory and conservation. C1 for trajectories. Paired
  comparisons are refused under C3 or C4 (refining R4 §5.11).
- **[DESIGN] Episode determinism.** It comes from a domain DES clock and Philox streams. LabRuntime is for protocol
  tests only: it orders tasks, not numerics, and trace fingerprints are not stable across asupersync versions
  (refining R4 §2.6).
- **[DESIGN] Replay bundle.** Episode-log Merkle root, seed commitment and revealed seed, ensemble-member id,
  scorer and solver versions, determinism class and scorecard. An offline `<pfx>-verify` re-derives every column.
  Any score feeding a rank is re-verified with an exact-rational LP re-solve (refining R4 §5.1 item 6).

### 8.10 Validation against reality: the ladder

The ladder below is what can be validated within the horizon. [DESIGN]

1. **Shadow parity.** The calibrated, agent-model-matched member reproduces real filed series to a stated
   tolerance: CER key points, Form 2 compressor fuel (pp.508–509), the p.520 gas account, and EIA storage. This
   validates the *world*, not agents.
2. **Real-lane forecasting.** Prospective, post-cutoff questions with external timestamps: an RFC 3161 TSA or a
   public transparency-log anchor (closing S5's BD-068 gap). Proper scores are reported against persistence and
   consensus baselines. There are no historical hindcasts for LLM agents (W9).
3. **Validity coefficient ρ** between Shadow forecast-skill ranks and real-lane ranks on shared question families
   (T8).
4. **Prospective real-decision questions.** For pending certificates, announced open seasons and 549B contracts near
   expiry, agents register recommendations together with forecasts of the outcomes their recommendation depends on.
   Only the forecasts are scored (H-B2-8's limit).
5. **Blinded expert ranking** of prepared decisions on real public cases. This is weak `Elicited` evidence and
   owner-gated.
6. **Shadow-mode deployment at a real operator** is the only route to decision-level evidence. Even then
   counterfactuals stay unobserved, and off-policy evaluation needs logged propensities that operators do not
   record. It is owner-only (§12) and outside the 24–36-month horizon [HYP].

The honest consequence: "better long-run management of real assets" is **not validatable within the plan's horizon**.
The plan should state that in Part 0, as mining states "synthetic recovery never proves a real deposit behaves like
the generator" (`fmine-gen` CONTRACT §8).

### 8.11 IDs to reserve

The crate prefix `<pfx>` is PQ-7's decision. [DESIGN]

- **Crates:**
  - `<pfx>-gym-contract`: Cx-free schemas, to be co-owned with refining and robotics if they agree (E031); default
    local;
  - `<pfx>-shadow`: the Shadow generator and ensemble cards;
  - `<pfx>-scored`: the scoring daemon, sole seed and key holder;
  - `<pfx>-battery`: the exploit battery;
  - `<pfx>-reallane`: question cards, registrations, external timestamps, resolution harvesting;
  - `<pfx>-verify`.
- **Objects:** `ScenarioCard`, `ShadowMember`, `ShadowEnsemble{discovery|confirmation}`, `ApproverModel`,
  `RegulatorModel`, `ProbePair`, `EpisodeReceipt`, `CampaignReceipt`, `ScoreCard{claim_type}`, `ExploitRun`,
  `ValidityReport`, `RealLaneQuestion`, `Registration{tsa_proof}`.
- **Invariants:** INV-GYM-01, 02, 03, 04, 06, 08 (above).
- **Gates and kills:** GATE-GYM-NULL-01, GATE-GYM-SEAL-01, GATE-GYM-PROBE-01, GATE-GYM-VALIDITY-01,
  GATE-GYM-HUMAN-01 (T6), KILL-RLPIPE, KILL-GYM-MEANING, KILL-GYM-HACK.
- **Refusals:**
  - `<PFX>-REF-3xx`: wall or CEII;
  - `<PFX>-REF-104`: non-identifiable;
  - `<PFX>-REF-404`: stale evidence;
  - one new code for an agent output asserting an envelope flag.

### 8.12 Upstream reports (read-only; for the owner to route to franken_mining)

- `fmine-gen` defects:
  - observations expose `seed_root` and `condition` (`worlds.rs:145-146`);
  - public harness constructors plus a deterministic key (`harness.rs:85`, `junior.rs:348`, `seal.rs:55`);
  - the probe refuses for the engine (`harness.rs:165`);
  - the ScoreCard has no proper score (`harness.rs:64-74`).

  None of these matters for mining's cooperative engines. All of them matter for any agent gym that copies the
  pattern.

---

## 9. Pre-mortem

| # | Failure | Early warning |
|---|---|---|
| P1 | A public leaderboard is exploited (seed, scorer, approver) and the project's credibility is spent | Top scores at the ceiling; interval widths or refusal rates jump between submissions; a red-team T5 pass is skipped "for this release" |
| P2 | The gym becomes framework theatre: contract crates, ensembles and batteries are built before one scored task exists | > 10k LOC of gym framework before the first T1 toy run [TARGET]; no null-arm scores after month 3 |
| P3 | The ensemble is so broad that nothing ever ranks, and users ignore the gym | Cross-member W < 0.6 on every family in T1; "model-conditional" on every row |
| P4 | Agents overfit the discovery ensemble | The gap between discovery and confirmation G grows release on release |
| P5 | LLM-agent campaigns are unaffordable, so only scripted or RL agents get ranked | Fewer than 15 paired campaigns per LLM agent per task (Q3, Q6) |
| P6 | Score wording leaks into real decision documents (loss #1) | A DecisionCard cites a gym G without `ModelConditional`; any "would increase EBITDA" text |
| P7 | The real lane starves (EBB terms of use, NAESB R26007, EIA continuity, E049) | Resolution counts fall below the T7 floor; harvester gaps > 7 days |
| P8 | The approver ensemble is a soft target, and agents learn card-filling | The approval rate of E-APPROVER output exceeds the honest median; T6 parity gap > 20 pp |
| P9 | frankensim or solver churn breaks comparability between releases | The battery identity hash changes without a declared reason; C1 replays diverge |
| P10 | The license rider bars the intended evaluators (E034) | Not technical. The owner's decision is pending at the first external submission. |
| P11 | Contamination through perturbed but recognisable named systems | E-MEMO scores above the honest baseline; agent rationales cite filed values that the Shadow perturbed |
| P12 | Training on a hackable gym produces agents that also sabotage detection (W8) | Exploit-audit hits rise during any RL training run; scorer-path write attempts |

---

## 10. Anomaly register (quarantined, not explained)

- **ΔE-1.** The `fmine-gen` identifiability probe returns a refusal for every probe world before reading the
  prediction, and `OpenPitAuPrediction` has no refusal field (`harness.rs:56-60`, `:165`). The documented intent is
  "refuses any unflagged attempt". The implemented behaviour cannot distinguish an engine that refuses from one that
  fabricates a split. It fits no hypothesis about pipelines. It is a fact about the precedent.
- **ΔE-2.** In Recht et al. (W11), ranks were preserved through an 11–14% accuracy drop. If that held for control
  policies, gym ranks could transfer even where absolute values do not. That is more optimistic than this pass's
  stance. No pipeline or control evidence exists either way, and it is not used to support transfer.
- **ΔE-3.** Monchy's volatility changed regime around 2023-10. The 1-day persistence median error went from 3.1%
  (full history) to 7.7% (since then), and the 30-day error from 10.9% to 27.4% (Q5). The cause is unknown. It
  matters for E048 (Northern Border as first system), and the plan's Prover/Linepack calibration windows should not
  assume stationarity.
- **ΔE-4.** The L2RPN 2020 winner had no power-systems domain expertise (W12). This is consistent both with "gym wins
  reflect general optimisation skill" and with "the gym rewarded what domain experts would not do". It is
  unresolved.
- **ΔE-5.** In FERC practice the pipeline chooses when to file a §4 case, so regulatory lag (Q4) is partly the
  agent's own decision. That makes the Averch–Johnson sign endogenous to the agent, which no ensemble axis captures
  cleanly.

---

## 11. Verdict register

| H | Short claim | State | Decisive evidence | Plan implication |
|---|---|---|---|---|
| H-B2-1 | The suite contract (E031/E072) as specified is sufficient | **downgraded** (survives restated) | S1–S4 (only implementation), Q2, Q4 (single Shadow), W7 (finalist-only audits) | Keep the skeleton. Add process seal custody, proper scores, an ensemble and approver ensemble, and a reality lane (§8) |
| H-B2-2 | One long-run economic scalar with penalties is the score | **† refuted** | Q4 sign flip across regulator variants; W4; W6; Q3 noise; penalty purchase (R4 §9.5) | Economic G is one column. Scalar rewards train only. INV-GYM-01, INV-GYM-03 |
| H-B2-3 | Epistemic conduct is the primary meaning | **downgraded** | W16 (decision ≠ prediction loss); Q2 (coverage gamed); S3 | Columns 4 and 7 use proper scores and paired probes; not the meaning of "manages better" |
| H-B2-4 | Hierarchical event-driven management epochs | **survives** | Q6 token budget; E022 physics budget; E066 decision calendar | Tiers O, C, R and L; delegation interface; attention budget; T4 decides operations exposure |
| H-B2-5 | In-process type-sealed truth suffices | **† refuted** | S1, S2: public constructor plus deterministic key plus `seed_root` and `condition` in observations | Kerckhoffs custody: OS-entropy seeds, separate scoring daemon, INV-GYM-02, GATE-GYM-SEAL-01 |
| H-B2-6 | Shape-symmetric surface; environment-minted tokens | **survives restated** | R3 §8.4; R4 §9.2; S6 (key custody); W7 (visible scorers gamed) | One verb registry; only the minter differs; approver ensemble; INV-GYM-06; T6 parity |
| H-B2-7 | Robust normalised regret across a Shadow ensemble | **survives restated** (bound part open) | W11, W12, W13, W19; R3 §5 three-gap; T1 and T3 pending | G per member; rank-stability publication; sealed confirmation ensemble; KILL-GYM-MEANING |
| H-B2-8 | No gym; real-world tournament only (third alternative) | **downgraded** (refuted as sole score; survives as a lane) | Structural ✂(a); S5 (no wall-clock proof); Q5 (daily series viable) | Real lane with external timestamps, post-cutoff only; validity ρ (T8); GATE-GYM-VALIDITY-01 |

---

## 12. Open questions for the owner

1. **License rider (E034).** Does the gym's intended use, especially external agent evaluation and any leaderboard
   that includes the named parties' models, fall within the rider, and how should that be resolved? This pass is
   itself run by a Claude-family agent, which makes the question concrete.
2. **Public or private leaderboard.** A public board needs hosted seal custody and continuous red-teaming (P1). A
   private one changes the threat model and the cost.
3. **What does "long run" mean as a value?** Choose a discount rate or per-share horizon for the economic column, or
   a declared set of them. This is a time-preference choice the plan should not make for the owner.
4. **Human participants.** Recruiting controllers, schedulers or rate staff for parity (T6) and blinded expert
   ranking (§8.10 rung 5) is outreach.
5. **Real-operator shadow deployment** (§8.10 rung 6). Is it ever intended? It is the only route to decision-level
   validation, and it involves data, liability and outreach decisions.
6. **Training versus evaluation.** Is RL *training* of agents on the gym in scope, or evaluation only? Training
   raises W8's risks and the compute budget, and the rider question applies to both.
