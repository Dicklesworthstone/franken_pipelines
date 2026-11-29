# Round 5 amendment fragments: P7 (G10)

Integrator: G10, the round-5 integrator for P7 (§51–§54) and P8 (§55–§57). Under L5-02 a fragment is written only
where a P7-primary item cannot be applied without contradicting binding text. Binding text here means
`planning/PLAN_SPINE_D_B7_FINAL.md`, `planning/PLAN_SPINE_D_R1_STATS.md`, `planning/PLAN_SPINE_D_R2_STATS.md`, an ADR,
`planning/PLAN_SPINE.md` §D and the round 1–4 lead rulings (§0.8 precedence). All greps below were run on 2026-11-28.

P7's primary items are P-10, A-04 and A-10, plus the P7 side of C-20. **One fragment is written: AM-R5:P-10.** The
others need none:

| Item | Binding clause checked | Result |
|---|---|---|
| A-04 INT-AS-001 per BuildProfile | PLAN_SPINE §D D-27 (line 486), verbatim: "D-27 asupersync is pinned to `=0.7.0` from crates.io with a lock checksum." A grep of the four binding files for `INT-AS-001`, `one asupersync`, `single asupersync`, `asupersync version` and `feature unif` finds no match | No conflict. D-27 pins a version and does not say that a check runs over one workspace-wide resolution. Per-profile inspection keeps the pin and tightens the check, because Cargo unifies features across the packages selected in one invocation [FACT, Cargo Book, "Features" and "Dependency Resolution", read 2026-11-28]. Applied in P7 §52.4 INT-AS-001 and P8 BD-022 and BD-238. |
| A-10 typed sub-results for mixed claim gates | A grep of the four binding files for `composite`, `PASS names` and `sub-result` finds only R1 line 646 ("a feasible composite forecast"), which is about forecasts, not gates | No conflict. §51.2 rule 1 is owned by this Part. Applied there, and in the KA-RB-GAS ("K → R"), GATE-STORE-01 and GATE-PIN-BUMP ("K ∧ F") rows and §52.6. |
| C-20 independent Ratebase release closure (P7 side) | FINAL D-30 (line 284), verbatim: "By M1, produce an internal money-only outbox/adapter from approved domain workpapers. An early adapter is optional behind the D-12 firewall." FINAL's supersession index lists D-30, so PLAN_SPINE §D D-30's "From M0 a money-only shadow executor of the FA outbox runs" (line 509) is superseded | No conflict. FINAL D-30 already makes the adapter optional before M1. GATE-RB-05 and "KA-FA-01, -02 and -04 M0 optional, M1 required" apply it. The P8 side is recorded in `R5-amend-P8.md`. |

---

## AM-R5:P-10 · Heating value is computed by the component method and never from an equation of state

**Supersedes.**

1. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-18 (line 156), the [DESIGN] paragraph's second sentence, verbatim, **only
   as it applies to heating value**:

```text
Use qualified GERG-2008 or AGA-8 DETAIL, appropriate to the stated validity domain, with time-aligned composition and thermodynamic inputs for model-derived PVT, energy, measurement and loss claims.
```

   Read literally, "model-derived ... energy ... claims" lets a heating value be produced by GERG-2008 or DETAIL.

2. The heating-value sentence inside P3a's pending fragment AM-R5:P-08 (`planning/review/R5-amend-P3a.md`, the
   Replacement for item 1, last sentence), verbatim:

```text
Heating value is its own measurand, computed from composition on a cited combustion basis and never as an equation-of-state output; the equation of state supplies only the compressibility for a real-gas volumetric basis.
```

   P3a's disposition says this sentence "yields to G10's wording if G10 writes AM-R5:P-10"
   (`planning/review/R5-dispositions-P3a.md`, the P-10 row). The replacement below keeps its words and adds the
   fallback rule, so the two fragments state one rule.

3. Plan text, not binding, listed so the sync pass does not revive it: the round-4 P7 §52.3 KA-FLU-05 Fallback cell,
   verbatim "Heating value from GERG, `Derived`" (`planning/draft/.assembly-pre-r5/P7_verification_gates_risks_opens.md`
   line 477; the same row is line 15363 of `COMPREHENSIVE_PLAN.pre-r5.md`). P7 §52.3 now carries the replacement.

A grep of the four binding files for `heating value`, `heat content`, `HHV` and `calorific` finds no heating-value
clause. The only near match is FINAL D-18's last sentence, "A heat-factor ratio from the public boundary series does
not identify gas composition", which this fragment leaves unchanged. `PLAN_SPINE.md` §D D-18 (lines 438–441) names
no heating-value method and is superseded by FINAL D-18 in any case.

**Replacement.** Item 1 keeps its words for every other measurand. Under the scoping of AM-R5:P-08, add this sentence
after it, and let it replace item 2's sentence:

```text
Heating value is its own measurand. Compute it from composition by the component method on a cited combustion and reference basis (GPA 2172 or ISO 6976 with cited component values), never as an equation-of-state output; GERG-2008 or AGA-8 DETAIL supplies only the base compressibility Z_b for a real-gas volumetric basis. Without cited component calorific data, keep a reported heating value on its recorded basis under D-10, or withhold the newly derived value; there is no equation-of-state fallback.
```

FINAL D-18's other sentences are unchanged: Peng–Robinson on hydraulic rungs, the rich-gas sentence, D-10 basis
preservation and the heat-factor sentence. So are `GATE-EOS-NIST`'s 1×10⁻⁸ parity and the M3 landing.

**Why.** An EOS gives equilibrium properties and their changes, and its enthalpy zero is an arbitrary reference. A
combustion heating value also needs reaction stoichiometry, component heats of combustion, a reference temperature
and the water product state, and an EOS supplies none of these. Two implementations with identical PVT behaviour can
therefore differ by any enthalpy offset (R5-ext1 P-10). `planning/review/R5-sims/P7/r5_numeric_claims.py` shows this
on synthetic data. An "EOS heating value" built from mixture enthalpy moves by exactly the shift times Σx when the
enthalpy zero is shifted. The component-method value does not move. The energy-per-mole route equals HV_id,vol / Z_b
to 2.2×10⁻¹⁶ relative [FACT about the computation]. P3a §12.5 already computes heating value this way, so the
fragment removes a fallback that contradicted it and does not add a second route.

**Verification.**
- KA-FLU-05 (P7 §52.3; P3a §12, line 912) [TARGET, M3, class `cond:OPEN-FLU-3`]. Three exact invariances: changing
  an EOS enthalpy zero leaves HHV unchanged; HHV and LHV differ only through the declared combustion-product
  convention; and energy per mole and its base-volume value reconcile through one composition and Z_b. The fallback
  is "the reported heating value on its recorded basis, else the derived value withheld; never an EOS-derived
  heating value".
- `python3 -I planning/review/R5-sims/P7/r5_numeric_claims.py` exits 0, with 51 checks OK, the P-10 block included.
  The output is saved beside the script as `r5_numeric_claims.py.out`.
- `python3 planning/tools/plan_lint.py planning/draft/P7_verification_gates_risks_opens.md` reports 0 errors.

**Copies** (line numbers as read on 2026-11-28; the sync pass re-greps):
- **P7, applied:** §52.3 KA-FLU-05 (line 507); §52.5 C-35 (line 878); RISK-33 (line 957), which keeps its GERG world
  truth rule and does not mention heating value.
- **P8, applied:** §55.6 acceptance row BD-206, BD-207 (line 585) and the BD-206 bead row (line 1450), each citing
  AM-R5:P-10.
- **P3a (G03), already consistent:** §12.4's law-admission row "Any gas family | Heating value | Component data on a
  cited combustion basis (§12.5); the EOS supplies only Z_b" (line 614); §12.5's "Heating value never comes from an
  EOS" paragraph (lines 654–661); the HV_real = HV_id,vol / Z_b row (line 647); KA-FLU-05 (line 912). AM-R5:P-08's
  heating-value sentence becomes a pointer to this fragment, or is kept verbatim, since its words are a subset of
  the replacement.
- **P9:** the appendix source row "ISO 6976; GPA 2172 with GPA 2145 constants | UNV | Heating value from
  composition | §12.5" (line 1914) is consistent and unchanged.
- **P2:** the evidence-order example "Energy from volume × heating value" (line 681) is a `Derived` composition of
  claims, not a heating-value source, and is unchanged.
