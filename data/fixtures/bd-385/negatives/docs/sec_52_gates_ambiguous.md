# Part VII — Gate Register (Fixture Excerpt)

### 52.3 The register

Every gate has one owning definition here; section gate tables are filtered views rendered from `gates.toml` (§52.5 C-32).

<!-- generated: gates all -->
| ID | Owner | Certifies | Oracle or evidence | Pass rule | Milestone | Stages | Fallback |
|---|---|---|---|---|---|---|---|
| GATE-CORE-02 | §6 | K · the ten hard-false flags (D-02; ADR-LEAD-01) | Golden schema tests; check-flags; envelope fuzz | 0 true or missing flags; all three keyed witnesses PASS on the same cut | M0 | `GATE-CORE-02/M0/flags` | Release blocked |
| GATE-CORE-12 | §10 | K · register before resolve (D-26) | Every scored forecast with blinded digest, timestamp receipt, and frozen input view | 100% registered before resolution; 100% of seeded late or wrong-identity cases uncounted | M0; M2 | `GATE-CORE-12/M0/internal`, `GATE-CORE-12/M2/public` | Unregistered forecasts unscored |
| GATE-PLAN-LINT-01 | §0.7 | K · plan and registry hygiene lint (IW-01) | planning/tools/plan_lint.py and plan_render.py check over plan, registries, and docs/ | 0 error-class findings; 0 drift or hand edits inside generated markers | M0 | `GATE-PLAN-LINT-01/M0/plan-lint` | Plan not frozen |
| GATE-WORD-01 | §6.5 | K · unified wording lint (IW-12) | Golden corpus of 300 banned/allowed sentence pairs (600 sentences) | 0 false negatives; ≤ 2% false positives | M0 | `GATE-WORD-01/M0/wording` | Renders blocked |
| GATE-RB-01 | §19.8 | K · Ratebase known answers and mutation screen (D-11, D-12) | KA-RB-01 through KA-RB-04 and blocking mutation gate on pinned FERC Form 2/6 workpapers | Exact to 1×10⁻⁹ pp on both Commission workpapers; 0 missed blocking mutations | M0 | `GATE-RB-01/M0/ratebase` | Ratebase release withheld |
| GATE-PHYS-THRU | §13 | F · simulation throughput (D-19) | SYS-HYD-1 and ≥ 100-node scale fixture on the accuracy-qualified step | One unbroken 10-year episode (3,652.5 sim-days) in ≤ 60 s on one core (≥ 219,150 sim-days/h) | M3 | `GATE-PHYS-THRU/M3/throughput` | Scoped subnetworks; campaigns resized |
<!-- end generated -->

#### 52.3.1 Filtered M0 stage view

Only M0-scoped stages appear below, sorted by canonical stage key:

<!-- generated: gates stage:M0 -->
| ID | Stage | Owner | Certifies | Pass rule | Fallback |
|---|---|---|---|---|---|
| GATE-CORE-02 | `GATE-CORE-02/M0/flags` | §6 | K · the ten hard-false flags (D-02; ADR-LEAD-01) | 0 true or missing flags; all three keyed witnesses PASS on the same cut | Release blocked |
| GATE-CORE-12 | `GATE-CORE-12/M0/internal` | §10 | K · register before resolve (D-26) | 100% registered before resolution; 100% of seeded late or wrong-identity cases uncounted | Unregistered forecasts unscored |
| GATE-PLAN-LINT-01 | `GATE-PLAN-LINT-01/M0/plan-lint` | §0.7 | K · plan and registry hygiene lint (IW-01) | 0 error-class findings; 0 drift or hand edits inside generated markers | Plan not frozen |
| GATE-RB-01 | `GATE-RB-01/M0/ratebase` | §19.8 | K · Ratebase known answers and mutation screen (D-11, D-12) | Exact to 1×10⁻⁹ pp on both Commission workpapers; 0 missed blocking mutations | Ratebase release withheld |
| GATE-WORD-01 | `GATE-WORD-01/M0/wording` | §6.5 | K · unified wording lint (IW-12) | 0 false negatives; ≤ 2% false positives | Renders blocked |
<!-- end generated -->

<!-- generated: gates all -->
| ID | Owner | Certifies | Oracle or evidence | Pass rule | Milestone | Stages | Fallback |
|---|---|---|---|---|---|---|---|
| GATE-CORE-02 | §6 | K · the ten hard-false flags (D-02; ADR-LEAD-01) | Golden schema tests; check-flags; envelope fuzz | 0 true or missing flags; all three keyed witnesses PASS on the same cut | M0 | `GATE-CORE-02/M0/flags` | Release blocked |
| GATE-CORE-12 | §10 | K · register before resolve (D-26) | Every scored forecast with blinded digest, timestamp receipt, and frozen input view | 100% registered before resolution; 100% of seeded late or wrong-identity cases uncounted | M0; M2 | `GATE-CORE-12/M0/internal`, `GATE-CORE-12/M2/public` | Unregistered forecasts unscored |
| GATE-PLAN-LINT-01 | §0.7 | K · plan and registry hygiene lint (IW-01) | planning/tools/plan_lint.py and plan_render.py check over plan, registries, and docs/ | 0 error-class findings; 0 drift or hand edits inside generated markers | M0 | `GATE-PLAN-LINT-01/M0/plan-lint` | Plan not frozen |
| GATE-WORD-01 | §6.5 | K · unified wording lint (IW-12) | Golden corpus of 300 banned/allowed sentence pairs (600 sentences) | 0 false negatives; ≤ 2% false positives | M0 | `GATE-WORD-01/M0/wording` | Renders blocked |
| GATE-RB-01 | §19.8 | K · Ratebase known answers and mutation screen (D-11, D-12) | KA-RB-01 through KA-RB-04 and blocking mutation gate on pinned FERC Form 2/6 workpapers | Exact to 1×10⁻⁹ pp on both Commission workpapers; 0 missed blocking mutations | M0 | `GATE-RB-01/M0/ratebase` | Ratebase release withheld |
| GATE-PHYS-THRU | §13 | F · simulation throughput (D-19) | SYS-HYD-1 and ≥ 100-node scale fixture on the accuracy-qualified step | One unbroken 10-year episode (3,652.5 sim-days) in ≤ 60 s on one core (≥ 219,150 sim-days/h) | M3 | `GATE-PHYS-THRU/M3/throughput` | Scoped subnetworks; campaigns resized |
<!-- end generated -->

Trailing notes outside the §52.3 generated spans stay intact.
