# Round 5 amendment fragments: P2 (G02)

Integrator: G02, the round-5 P2 integrator for §6–§10. This file follows L5-02, and L5-03 routes E-09 to E-13 through
it. P2 is primary for three statistics items, so it writes three fragments:
- **E-11** contradicts binding text in R1 AM-10 and R2 AM-25.
- **E-09** and **E-10** contradict no binding clause. They are written here because L5-03 routes every E-09 to E-13
  change through L5-02. Each one's **Supersedes** section quotes the Part clause it replaces, and states that no
  binding source carries that clause. This follows R1 AM-10's "FINAL text replaced: None" precedent.

P2's other primary items (E-02, E-03, E-04, E-05, E-17, X-03) contradict no binding text, so they have no fragment.
P2 also cites four placeholders that their primary integrators write: AM-R5:E-12 and AM-R5:E-14 (P4), and
AM-R5:C-01 (P3b). C-12 has no placeholder anywhere, so P2 cites it as "R5 C-12".

Every numeric claim below is reproduced by a numpy-only script in `planning/review/R5-sims/P2/`, run with
`python3 -I`. Each script's output is saved beside it as `<script>.out`. The R1 and R2 integration sims were rerun
(`planning/review/R1-stats-integration-sims/*.py` and `planning/review/R2-stats-integration-sims/*.py`). All exit 0,
and no worked-example number moves.

## AM-R5:E-11 · The PIT dispersion score's support and its admissible stakes, in one numerical contract

**Supersedes.** Three clauses print the dispersion stake interval as ψ's support. Grep of the four binding files for
`0.930, 2.582` found exactly these three (2026-11-28).

1. `planning/PLAN_SPINE_D_R1_STATS.md`, AM-10, the e-process monitor row (line 569):

```text
λ_k predictable and inside the domain keeping 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; a registered clip such as [−0.9, 0.9] serves both)
```

2. `planning/PLAN_SPINE_D_R2_STATS.md`, AM-25, the P2 §10.6 GasDayPit replacement (line 529):

```text
ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes clipped to keep 1 + λₜψₜ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; e.g. [−0.9, 0.9] serves both).
```

3. `planning/PLAN_SPINE_D_R2_STATS.md`, AM-25, the P9 E.13 replacement (line 535):

```text
Predictable stakes clipped to keep 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582] for the stated law).
```

No other part of those amendments changes. That includes the sequential conditional PIT, keyed-Philox jump
randomisation (INV-SUB-25), the α allocation and the shared PIT + Coverage allowance.

**Replacement.** One shared definition (D), followed by each clause's replacement text.

D. The numerical contract, binding wherever ψ or its stakes appear:

```text
ψ_loc = tanh(z/2) and ψ_disp = tanh((z² − 1)/2) − c₀, with z = Φ⁻¹(u) and c₀ = E[tanh((Z² − 1)/2)] = −0.07484806175927664 for Z ~ N(0, 1). One numerical contract fixes ψ, c₀, the certified score bounds and the derived stake domain, and both the documentation and the clipping code are generated from it. Score support: ψ_loc ∈ (−1, 1); ψ_disp ∈ [tanh(−1/2) − c₀, 1 − c₀) = [−0.387269, 1.074848), with its minimum at z = 0 and its supremum approached as |z| → ∞. Stakes keeping 1 + λψ ≥ 0 on that support: location λ ∈ [−1, 1]; dispersion λ ∈ [−1/(1 − c₀), −1/(tanh(−1/2) − c₀)] = [−0.930364, 2.582184]. u = 0 and u = 1 take the mathematical limits (ψ_loc = −1 or +1; ψ_disp = 1 − c₀), and u is never clipped, so no other centring law enters. The registered clip lies strictly inside both stake domains by a registered inward margin, because a closed endpoint gives a factor of exactly 0 at those limits, and in binary64 also at large |z| (lower dispersion endpoint) and at z = 0 (upper dispersion endpoint). [−0.9, 0.9] serves both: minimum factors 0.1 (location), and 0.032637 at −0.9 and 0.651458 at +0.9 (dispersion).
```

1′. Replacement for R1 AM-10, line 569, the quoted clause:

```text
λ_k predictable and strictly inside the domain keeping 1 + λψ ≥ 0 on ψ's support, under the numerical contract of AM-R5:E-11 (score support: location (−1, 1), dispersion [−0.387269, 1.074848); stake domains: location [−1, 1], dispersion [−0.930364, 2.582184]; a registered clip such as [−0.9, 0.9] serves both)
```

2′. Replacement for R2 AM-25, line 529, the quoted clause:

```text
ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = −0.07484806175927664 for Z ~ N(0, 1) (composite Gauss–Legendre, refinement spread 4·10⁻¹⁷); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes clipped strictly inside the stake domains of the AM-R5:E-11 numerical contract (score support: location (−1, 1), dispersion [−0.387269, 1.074848); stakes: location [−1, 1], dispersion [−0.930364, 2.582184]; the registered clip [−0.9, 0.9] serves both; u = 0 and u = 1 take the limits and u is never clipped).
```

3′. Replacement for R2 AM-25, line 535, the quoted clause:

```text
Predictable stakes clipped strictly inside the domain keeping 1 + λψ ≥ 0 on ψ's support, under the AM-R5:E-11 numerical contract for the stated law: score support location (−1, 1), dispersion [−0.387269, 1.074848); stake domains location [−1, 1], dispersion [−0.930364, 2.582184].
```

**Why.** ψ_disp is bounded below by its value at z = 0 and above by its limit as |z| grows. Its support is
therefore [−0.387, 1.075), and [−0.930, 2.582] is the set of stakes λ that keep 1 + λψ ≥ 0. The binding rows put
the stake interval where the score support belongs. Read literally, they contradict their own example: with the
printed "support", λ = −0.9 and ψ = 2.582 give a factor of −1.32, and the stake interval derived from that "support"
is [−0.387, 1.075], which excludes −0.9. The arithmetic in both rounds used the correct objects. R1 AM-10's own
evidence block prints `psi_disp in [-0.3873, 1.0748)`, and R2's `probe_revisions.py` uses (−0.930, 2.582) as stakes.
The error is in the labels, so the fix changes no computed result. The replacement also states two numerical facts
an implementation needs. First, a stake at a closed endpoint makes a factor exactly 0, at u = 0 or 1 and, in
binary64, wherever tanh saturates, so the e-process stops. Second, clipping u to avoid that would change the null
law. Generating the documentation and the clipping code from one contract stops the two copies drifting apart again.
The review item is R5-ext1 E-11.

**Verification.** `planning/review/R5-sims/P2/e11_pit_bounds.py`, run with `python3 -I`, output in
`e11_pit_bounds.out` (abridged):

```text
   c0 = -0.07484806175927664; Gauss-Legendre refinement spread = 4.2e-17; Simpson cross-check differs by 6.2e-13
   review value -0.07484806175927668
   min (z = 0)            = -0.3872690955007331
   sup (|z| -> inf)       = 1.0748480617592766  (not attained; binary64 tanh saturates beyond |z| ~ 6.26)
   lambda in [-0.9303640538396025, 2.5821838396555119]  (closed at both ends)
   lambda = -0.930364984 (just outside): worst factor = -1.000e-06 (< 0)
   lambda = 2.582186422 (just outside): worst factor = -1.000e-06 (< 0)
   with an inward margin of 0.001: [-0.929364, 2.581184]; min factors 0.001075, 0.000387
   lambda = -0.9: min factor on true support = 0.032637
   lambda = +0.9: min factor on true support = 0.651458
   location lambda = -0.9: min factor on [-1, 1] (u = 0, 1 limits included) = 0.100000
   if [-0.93, 2.582] were the support: lambda = -0.9 gives 1 + (-0.9)(2.582) = -1.3238 (< 0);
   the derived 'stake interval' would be [-0.3873, 1.0753], which excludes -0.9 (contradiction)
   quadrature: E psi_loc = 0.0e+00, E psi_disp = 4.2e-18
   at the closed endpoints the limit factors are 0.0e+00 (dispersion, lambda = -0.930364) and 0.0e+00 (location, ...)
```

This is a statistics amendment under L5-03, so GATE-GYM-STATREV-01's family audit covers it.

**Copies** (each must follow the replacement):
- **P2, applied:** §10.6 GasDayPit row; GATE-CORE-19 [KA-CORE-05] in §10.7; the §10.7 milestone sentence.
- **P9, applied by the P9 integrator:** E.13 rows at lines 994–995, which already print the corrected support and
  stake intervals and cite AM-R5:E-11. Still to add: u = 0 and u = 1 take the limits, so ψ_disp reaches 1 − c₀
  there. Line 994's "without reaching it" holds only for finite z. The clip also needs a registered inward margin.
- **P7:** a GATE-CORE-19 row with KA-CORE-05, at M2, in the §52 register.
- **P8:** a new bead (numbered from BD-238) for the GasDayPit numerical contract and KA-CORE-05, beside BD-193's
  M2 scored-record epic.

## AM-R5:E-09 · A catch-all floor is a documented design choice, not a Good–Turing guarantee

**Supersedes.** No binding clause exists. Grep of `PLAN_SPINE_D_B7_FINAL.md`, `PLAN_SPINE_D_R1_STATS.md`,
`PLAN_SPINE_D_R2_STATS.md`, `PLAN_SPINE.md` and the R1–R5 lead rulings for `Good–Turing`, `Good-Turing`, `n₁/N`,
`n1/N`, `catch-all`, `h₀` (in a UU sense) and `missing mass` found nothing (2026-11-28). The fragment replaces these
Part clauses in `planning/draft/P2_epistemic_authority_core.md`, quoted as they stood before round 5:

```text
2. **A catch-all hypothesis h₀ with a floor**: an explicit "none of the above" with prior mass ≥ n₁/N, the Good–Turing
   share of past surprises in that family that were seen only once.
```

```text
| INV-CORE-23 | Every decision-facing Claim carries exactly one admissible UU term. A catch-all h₀ never falls below its floor. |
```

**Replacement.**

```text
2. A catch-all hypothesis h₀ with a documented floor: an explicit "none of the above" whose prior mass is a documented design choice, never below the floor its verified REFCLASS- row records. Where that row's sampling model admits one (§10.3), the floor is informed by a scoped missing-mass estimate reported with its uncertainty, such as Good–Turing's n₁/N. Good–Turing estimates the unseen probability mass of IID draws from a distribution over a countable alphabet. It is an estimator with sampling error. It is not a lower bound on the probability that a model omits a mechanism, and it supplies no floor by itself. A row with no exposure denominator or no frozen category ontology yields no numerical floor (204); use form 3 (the flip margin), or an elicited ambiguity set under form 1.

A REFCLASS- row is a ReferenceClass record. Before a row can supply an ε or a catch-all floor, it names: the sampling unit and the exposure denominator; the category ontology and its version; the discovery and reporting process; the population and the time regime; and the assumptions under which a missing-mass estimator is usable, including what it assumes about undetected categories. The ontology version is frozen before the outcomes its estimate uses. Re-labelling after an observed result creates a new version that re-registers. Estimates from surprise-selected and all-exposure records are scoped separately. A discovery-process estimate stays distinct in the evidence graph from a physical-frequency estimate. Until a row records these fields it supplies no ε and no floor, and the flip margin is the default.

INV-CORE-23: Every decision-facing Claim carries exactly one admissible UU term. A catch-all h₀ never falls below the documented floor its verified REFCLASS- row records; that floor is a design choice informed by a scoped estimate, never a Good–Turing guarantee. An ε names its AmbiguityContract, and an unbounded contract yields no number.
```

**Why.** The old rule called n₁/N a floor. Good–Turing is an estimator of unseen mass for a stated sampling problem,
and it carries sampling error. Even under exact IID sampling it falls below the true missing mass about half the
time, so it guarantees nothing. Its value also depends on choices outside the physics. Splitting one mechanism into
incident-specific labels raises n₁/N without changing any physical risk. Sampling only surprises estimates novelty in
the discovery process that selected them, not the chance of an unknown mechanism tomorrow. A mechanism that is never
detected contributes nothing however long the record runs. The useful part of the rule is an explicit residual
channel, so the replacement keeps it, makes its floor a documented design choice, and defaults to the flip margin when
no sampling model supports an estimate. The review item is R5-ext1 E-09.

**Verification.**
- **Primary source:** Skorski, *Mean-Squared Accuracy of Good-Turing Estimator*, arXiv 2104.07029, §I.A
  (https://arxiv.org/abs/2104.07029; PDF https://arxiv.org/pdf/2104.07029), read 2026-11-28. Passage: "Let
  X1, …, Xn ∼IID p be a sample from a distribution (ps)s∈S on a countable alphabet S… The missing mass
  M0 = Σs ps I(fs = 0)… The most popular estimator due to Good-Turing [16] is given by: M̂ = (1/n) Σs I(fs = 1)". The
  paper studies the estimator's mean-squared error, so it treats M̂ as an estimator with error, not as a bound.
- **Script:** `planning/review/R5-sims/P2/e09_good_turing.py`, run with `python3 -I`, output in
  `e09_good_turing.out`:

```text
A. same 20 events, two ontologies
   v1: N = 20, n1 = 6, n1/N = 0.30
   v2: N = 20, n1 = 11, n1/N = 0.55  (no change in physical risk)
B. Zipf(1.1) on 200 mechanisms, n = 50 IID draws, 20000 samples
   mean M0 = 0.3887, mean n1/N = 0.3915, RMSE = 0.0875
   share of samples with n1/N < M0: 0.495  (an estimator, not a guaranteed floor)
C.  1000 exposure-years: all-exposure n1/N = 0.0000; detected-only n1/N = 0.0000; mass of never-detected mechanisms = 0.3064
```

This is a statistics amendment under L5-03, so GATE-GYM-STATREV-01's family audit covers it.

**Copies:**
- **P2, applied:** §10.2 form 2; the §10.3 ReferenceClass record paragraph; G-UU (§7.7); INV-CORE-23; GATE-CORE-18;
  OPEN-CORE-19.
- **P3d §27.6:** the `RefClass` object (P3d:1520) holds capex priors, which are a different use. When one of its rows
  supplies a UU ε or floor, it must carry the §10.3 record fields.
- **P7:** the GATE-CORE-18 row (M2); the OPEN-CORE-19 row.
- **P8:** a bead for the ReferenceClass record fields and GATE-CORE-18.
- **P9:** the glossary's REFCLASS row (P9:161) should read "Reference-class record (sampling unit, exposure
  denominator, ontology version) for base rates".

## AM-R5:E-10 · ε-contamination needs an AmbiguityContract with finite, shared decision semantics

**Supersedes.** No binding clause exists. Grep of the four binding files and the R1–R5 lead rulings for
`contamination`, `worst Q` and `ambiguity` found nothing that bears on UU (2026-11-28). The fragment replaces these
Part clauses in `planning/draft/P2_epistemic_authority_core.md`, quoted as they stood before round 5:

```text
1. **ε-contamination from a reference class**: P ∈ {(1 − ε)·P_model + ε·Q : Q arbitrary on the support}, with ε taken
   from a verified `REFCLASS-` row. A decision passes if its ranking survives the worst Q.
```

```text
3. **A flip margin with probability `NotStated`** [DESIGN]: the smallest registered perturbation that changes the
   decision, computed locally. It is the honest default when no reference class is verified.
```

```text
| G-UU | A decision-facing claim has exactly one admissible `UuTerm`, and any ε cites a `REFCLASS-` (§10.3) | FPLINE-REF-204 |
```

**Replacement.**

```text
1. ε-contamination under an AmbiguityContract (amb_): P ∈ {(1 − ε)·P_model + ε·Q : Q ∈ 𝒬}, with ε taken from a verified REFCLASS- row. The contract declares the outcome or mechanism domain that 𝒬 ranges over; a bounded-loss, moment or tail condition that keeps the worst case finite; the shared latent-world coupling, so that every action is evaluated in the same world; the objective, dominance over the ambiguity set or maximin choice; and the solver's guarantee (exact on a finite domain, a proved bound, or a labelled bounded search). Dominance of a over b on the ambiguity set means inf_{Q∈𝒬} E[V_a − V_b] > 0, with both actions evaluated in the same world. Comparing separately optimized worst-case values answers the maximin question, and it is labelled as such, never as dominance in every plausible world. On a finite domain the infimum sits at a point mass: inf = (1 − ε)·E_P[V_a − V_b] + ε·minₓ(V_a(x) − V_b(x)). An unbounded optimization returns Unbounded{cause} and no number (204); it never becomes a confidence score. Contamination inside the declared domain differs from structural expansion: a mechanism outside the domain needs a new member of the L2 model set, never a larger ε. Every reported worst-case margin names its contract.

3. A flip margin with probability NotStated: the smallest registered perturbation that changes the decision, computed locally, reported with its perturbation geometry (units, distance and admissible coordinates; §26.6 computes it). It is the honest default when no reference class is verified.

G-UU: A decision-facing claim has exactly one admissible UuTerm. Any ε or catch-all floor cites a verified REFCLASS- (§10.3), and an ε names its AmbiguityContract (§10.2); an unbounded contract yields no number. Refusal: FPLINE-REF-204.
```

**Why.** "Q arbitrary on the support" leaves three things open, and each one changes the answer.
- *Integrability.* With a loss unbounded above, any ε > 0 lets Q drive the worst expected loss to infinity, so the
  ranking is undefined. Naming an ε from a reference class does not fix this.
- *Coupling.* "The ranking survives the worst Q" can mean comparing each action's own worst case (maximin) or
  bounding the paired difference in one shared world (dominance). These differ, and a maximin winner can be beaten
  in expectation under an admissible Q.
- *Domain.* Restricting Q to the model's support cannot represent a mechanism outside it. That needs structural
  expansion, not a larger ε.

The flip margin's "smallest perturbation" likewise has no meaning until units, distance and admissible coordinates
are fixed. The review item is R5-ext1 E-10.

**Verification.** `planning/review/R5-sims/P2/e10_ambiguity.py`, run with `python3 -I`, output in
`e10_ambiguity.out`:

```text
A. finite support, eps = 0.1
   inf_Q E[Va - Vb]: closed form 2.860000, exhaustive grid 2.860000
B. eps = 0.2: maximin values a = 4.000, b = 1.800 (maximin margin +2.200); shared-world inf E[Va - Vb] = -1.200 (grid -1.200)
   at eps = 0.2 the admissible law [0.4 0.6] gives E[Va] = 4.00 < E[Vb] = 5.20:
   'a is the maximin choice' is true; 'a dominates b in every admissible world' is false
C. loss on [0, inf), model P = Exp(1) (E_P L = 1), eps = 0.01, Q a point mass at M
   M = 1e+08: worst E[L] = 1e+06
   sup over M is infinite: the contract reports Unbounded{cause: loss unbounded on the declared domain}
   a bounded domain [0, 1e4] gives a finite worst case: 100.99; a moment bound E_Q L <= 50 gives 1.49
D. a mechanism with outcome outside X cannot be represented by any Q on X: StructuralExpansionRequired
```

This is a statistics amendment under L5-03, so GATE-GYM-STATREV-01's family audit covers it.

**Copies:**
- **P2, applied:** §10.2 forms 1 and 3; G-UU (§7.7); INV-CORE-23; GATE-CORE-18; the §10.6 certificate block, which
  cites its `AmbiguityContract`.
- **P3d §26.6:** each flip margin reports its perturbation geometry (units, distance, admissible coordinates).
  §26.2's `uu` field (P3d:799) names the `AmbiguityContract` whenever it is an ε term.
- **P9:** the glossary's flip-margin row (P9:172) and the E.13 flip-margin row (P9:1008) add "with its perturbation
  geometry".
- **P4:** a reported robust or adversarial margin (§31.9 `wcx_`) names its contract.
- **P7:** the GATE-CORE-18 row (M2).
- **P8:** a bead for `AmbiguityContract` (`amb_`) and GATE-CORE-18.
- **Registries:** the prefix `amb_`.
