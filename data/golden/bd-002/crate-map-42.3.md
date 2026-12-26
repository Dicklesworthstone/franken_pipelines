| Crate | Layer | Subsystem | Depends on (main) | kLOC TARGET | M |
|---|---|---|---|---:|---|
| `fpline-core` | S0 | Trench, Plumb (shared `WorldId` and `EffectDigest` value types) | std; `blake3`, and `libm` if chosen (FD-CORE-00, §41.7) | 8 | M0 |
| `fpline-formats` | S0 | Trench | core | 14 | M0 |
| `fpline-units` | S0 | §38 | core, formats (checked FMT-QTY-1 adapter) | 10 | M0 |
| `fpline-money` | S0 | §38, Ledger | units, formats (checked FMT-QTY-1 adapter) | 4 | M0 |
| `fpline-time` | S0 | §9, §38 | core | 7 | M0 |
| `fpline-crs` | S0 | §38, Alignment | units | 8 | M3 |
| `fpline-registry` | S0 | Faceplate, Coupon; shared production gate catalogue and evaluator (§51.10) | formats | 6 | M0 |
| `fpline-envelope` | S0 | Faceplate | registry; serde | 3 | M0 |
| `fpline-runtime` | R | Trench | asupersync =0.7.0; core | 8 | M0 |
| `fpline-ledger` | R | Trench (authority log) | runtime, formats | 12 | M0 |
| `fpline-object` | R | Trench (CAS) | runtime, formats | 7 | M0 |
| `fpline-projection` | R | Trench | runtime, fsqlite rev | 10 | M0 |
| `fpline-claim` | K | Plumb | units, money, time | 14 | M0, including the shared `TransformContract` and calibration transport (§7.4) |
| `fpline-authz` | K | Plumb (§6: principals, `RoleRegistry`, token verification over core's `WorldId` and `EffectDigest`, SoC functions, taint) | claim, envelope | 6 | M0 (worlds, principals), M1 (tokens, walls) |
| `fpline-automata` | K | Trench, Plumb | registry | 5 | M0 |
| `fpline-forecast` | K | Plumb, Hydrotest | claim | 9 | M0, with typed forecast registrations and score representations staged per §10.4–§10.5 |
| `fpline-cos` | K | Tariff (CosShadow, D-39; until KA-RB-05's row oracle (the recovered B3 export, else the preregistered official row oracle) and GATE-TRF-COS (≥ 95% of complete records within $1) pass, CosShadow outputs and anything relying on them stay `screen-only` with the gate status, D-11) | claim, money | 9 | M0 |
| `fpline-regscreen` | K | Tariff (Ratebase) | cos, claim | 10 | M0 |
| `fpline-ratebase` | K | Tariff, Manifold (Ratebase) | regscreen, forecast | 8 | M0 |
| `fpline-tariff` | K | Tariff | claim, money, time | 14 | M0 (ceiling slice), M1 |
| `fpline-decide` | K | Manifold | claim, forecast | 10 | M1 |
| `fpline-books` | K | Ledger | money, claim | 8 | M1 (synthetic v0), M2 |
| `fpline-alignment` | K | Alignment | claim, crs | 14 | M3 |
| `fpline-materials` | K | Assay (fs-matdb adapter) | fs-matdb rev | 3 | M3 |
| `fpline-thermo` | K | Assay (fs-thermochem adapter) | fs-thermochem rev | 4 | M3 |
| `fpline-eos` | K | Assay (GERG-2008, AGA-8) | units (suite integration after clean-room attempt) | 9 | M1 (isolated, unqualified clean-room attempt), M3 claim gate |
| `fpline-assay` | K | Assay (gas objects and law resolution, WP-22; liquids, WP-25) | thermo, eos | 7 | M3 |
| `fpline-evidence` | K | Plumb (adapter for fs-evidence, fs-eproc, fs-voi, fs-robust) | fs-* revs | 3 | M3 |
| `fpline-numerics` | K | Linepack (fs-sparse, surrogate, ladder adapter) | fs-* revs, fsci | 9 | M3 |
| `fpline-prover` | K | Prover | claim, eos | 14 | M1 |
| `fpline-hub` | E | Hub | forecast, formats (typed market inputs) | 12 | M1 (`MarketDraw`) |
| `fpline-hydro` | E | Linepack (gas) | numerics, eos, alignment, formats (liquid interchange) | 22 | M3 |
| `fpline-liquids` | E | Linepack (liquids) | numerics, assay, formats (liquid interchange) | 12 | M3 |
| `fpline-surrogate` | E | Linepack (S* rungs) | numerics | 5 | M4 |
| `fpline-gasday` | K | Gasday | claim, time, tariff | 14 | M1 (Timely), M2 |
| `fpline-batch` | K | Batch | claim, tariff; assay from M3 | 12 | M1 (rules) |
| `fpline-firm` | K | Firm | claim, tariff | 12 | M1 (algebra) |
| `fpline-cushion` | E | Cushion | hydro | 6 | M4 |
| `fpline-cryo` | K | Cryo | assay, money | 5 | M4 |
| `fpline-blowdown` | K | Blowdown | claim | 7 | M1 (regime rows) |
| `fpline-openseason` | K | Openseason | decide, cos | 8 | M4 |
| `fpline-dealroom` | K | Dealroom | openseason, books | 6 | M4 (`aqc_` and the diligence twin, GATE-CAPX-02) |
| `fpline-pigtrap` | K | Pigtrap | claim; alignment from M3 | 9 | M1 |
| `fpline-girth` | K | Girth | pigtrap; materials from M3 | 12 | M1, profile M2 |
| `fpline-integrity` | K | Hoop (B31G, RSTRENG) | units, claim; materials from M3 | 5 | M1 (closed-form cards) |
| `fpline-hoop` | E | Hoop | girth, integrity | 12 | M1 (regime rows) |
| `fpline-console` | E | Console (gym only, D-04) | claim; hydro from M3 | 9 | M1 (alarm automaton, gym) |
| `fpline-tailboard` | K | Tailboard | claim | 5 | M1 (reportability automaton) |
| `fpline-stamp` | K | Stamp | claim, ratebase | 10 | M0 (Page 700 re-render) |
| `fpline-harvest` | V | Survey (sans-I/O harvesters) | claim, formats | 16 | M0 |
| `fpline-filing` | V | Survey, Stamp (Ratebase facts) | harvest, xbrl | 18 | M0 |
| `fpline-xbrl` | V | Survey (XBRL, VFP DBF) | core | 9 | M0 |
| `fpline-crosswalk` | V | Survey | claim; alignment from M3 | 9 | M0 (identity slice) |
| `fpline-synth` | E | Survey (synthesis) | claim | 8 | M1 (raking cards) |
| `fpline-fa-bridge` | V | Ledger (outbox, shadow executor) | formats (neutral money-only intent, §25.15); no `fpline-books` edge | 9 | M0 (optional shadow), M1 (internal adapter), M2–M3 (subprocess bridge) |
| `fpline-simworker` | V | Assay, Girth (FMT-SIMJOB-1) | formats | 3 | M4 |
| `fpline-retrieve` | V | Faceplate (fsfs adapter) | formats | 3 | M1 |
| `fpline-gym-contract` | K | Hydrotest | claim, forecast | 5 | M1 |
| `fpline-gym-world` | E | Hydrotest (episode engine, DES clock) | gym-contract, domain K/E | 18 | M1 |
| `fpline-gym-shadow` | E | Hydrotest (ensemble, scenarios) | gym-world, synth | 12 | M2 |
| `fpline-gym-scored` | K | Hydrotest (scorer logic; binary `fpline-scored`, §42.2) | gym-contract, forecast | 7 | M1 |
| `fpline-gym-battery` | E | Hydrotest (null arms, baselines) | gym-world | 6 | M1 (first null arms) |
| `fpline-gym-reallane` | K | Hydrotest (reality lane) | forecast | 5 | M2 |
| `fpline-gym-verify` | T | Hydrotest (replay) | gym-world | 4 | M1 |
| `fpline-service` | H | Trench, Faceplate (fplined) | R; V, E and K behind milestone-profile features (§42.2) | 12 | M0 |
| `fpline-verbs` | U | Faceplate (verb registry) | registry, envelope | 8 | M0 |
| `fpline-cli` | U | Faceplate (fpline) | verbs, runtime | 9 | M0 |
| `fpline-tui` | U | Faceplate (fpline-tui) | verbs, ftui 0.11.1 | 9 | M1 |
| `fpline-lab` | T | Coupon (LabRuntime) | runtime, asupersync lab | 8 | M0 |
| `fpline-coupon` | T | Coupon (KA, conformance, metamorphic) | all, behind milestone-profile features (§42.2) | 10 | M0 |
| `fpline-matdb-pack` | T | Assay (lifted pack compiler) | core | 9 | M3 |
| `xtask` | T | Coupon (checks and scoped bootstrap capture) | std; capture invokes the pinned external HTTPS client below | 8 | M0 |
| `fpline-mcp` | satellite | Faceplate (MCP clusters) | fastmcp =0.14.0, registry, envelope | 5 | M1 |
| `fpline-fa-conformance` | satellite | Ledger | FA kit | 3 | M2 |
| `fpline-simbridge` | satellite | Linepack (fs-exec solvers) | frankensim rev | 4 | M4 |
