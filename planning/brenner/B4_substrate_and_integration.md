# B4: Substrate and integration (PQ-7)

| Field | Value |
|---|---|
| Session | `RS-20261127-franken-pipelines-design`, pass **B4**, mode `fresh-question`, tier T3, 2026-11-27 |
| Question | PQ-7: the asupersync pin and the one-Cx rule; the authority substrate (Bedrock or simpler); how to consume frankensim and contribute pipeline materials, fluids and laws back; the FA posture; the other siblings and their version universes; one verb registry; a shared gym-contract crate; crate prefix and naming |
| Inputs read | `planning/brenner/BRENNER_BRIEF_COMMON.md`; `planning/mor/MOR_CASE.md` (E001–E075 only); R1 TL;DR, §A, §B.1–B.8, §E, §F; R2 §0–§11; R5 §C–§D; mining `planning/brenner/B7_assurance_chain.md` (format, and its H-P2-3 verdict) and mining `B4_substrate_and_integration.md` (precedent only); the mining B5 outline |
| Primary repos read (read-only, HEAD on 2026-11-27) | asupersync `9c64d5d89` (tag v0.7.0 `d6364ac47`); frankensim `f2cc89fb8`; frankensqlite `9433883bb`; frankenscipy `f2545c6b0`; franken_networkx `16d42659c`; frankentui `50f14149`; franken_accounting `b91345bc`; franken_mining `1019f552`; franken_robotics `a69b9f1a`; frankensearch `b2793dd2`; fastmcp_rust `83e91863`; frankengraphdb `2be9e1312`; franken_numpy, frankenpandas, frankentorch (lock files only) |
| Method | Manifests, `Cargo.lock` files, tags and `git log` only. No builds and no cargo commands. Closure, out-of-repo-path and churn censuses were run with stdlib Python over the manifests (scripts in the scratch directory `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/brenner/B4/scripts/`) |
| Modified | Only this file. Nothing else was created or changed outside the scratch directory |

**Labels.** [FACT] sourced (repo file:line, commit, or a web item tagged V-P primary read / V-S secondary / UNV);
[DESIGN] a choice this pass recommends; [HYP] a testable belief; [TARGET] a number to hit; [OPEN] undecided or
unknown. Numbers are budgets, targets, public figures or derivations shown here. None of them is a
franken_pipelines result.

---

## 0. Verdict in brief

1. **The pin value matters less than how far Cx reaches.** [FACT] asupersync has shipped a Cx-breaking minor every
   9–109 days (35, 50 and 20 days for the last three). HEAD is already 197 commits past v0.7.0. [HYP] That means
   about 19–26 forced bumps over a 30-month ladder. Mining's bump from 0.5.0 to 0.6.2 today took one commit,
   because no mining crate links asupersync directly. The framing "pick the right universe" is falsified for the
   pin value. It survives for confinement.
2. **Pin asupersync `=0.7.0` from crates.io.** [FACT] 0.7.0 is published (2026-11-21), so no git patch is needed.
   [DESIGN] Add a one-package-id gate from commit 1, and let at most 8 crates name `asupersync::` (H-B4-1
   survives, restated).
3. **The 0.6.2 universe is refuted for this project.** Mining moved there today to get a released fsqlite. That
   universe shuts out every frankensim crate that touches `fs-exec`, so it contradicts "really leverage
   frankensim" (H-B4-2 †).
4. **frankensim: consume the asupersync-free leaves directly by git rev** (`fs-matdb`, `fs-thermochem`,
   `fs-evidence`, `fs-eproc`, `fs-voi`, `fs-robust`, `fs-sparse`, `fs-surrogate`, features off). [FACT] Their
   closures are 1–8 crates, with no external crates and no out-of-repo normal dependencies. They are nearly
   quiescent: fs-matdb had 1 commit in 7 days and fs-evidence none in 30. [HYP] This is pending spike T-1
   (H-B4-5 survives and leads).
5. **Lift-only is downgraded.** [FACT] The fs-matdb closure is 88.6k source lines, and with fs-thermochem it is
   202.6k. Lifting that much is a fork. [FACT] Mining's 14 lifts are still pinned at `20463525d` (2026-10-26),
   while 44 mining-domain matdb guides landed upstream afterwards. Lifting cuts the return path from upstream
   (H-B4-4 downgraded).
6. **Grow frankensim by incubating and donating, not by moving in.** Pipeline cards go upstream in frankensim's
   TSV grammar. Laws (GERG-2008 or AGA-8, network hydraulics, B31G) are incubated as Cx-free crates that follow
   frankensim conventions and are donated as asupersync-free leaves. Each leaf gets an optional `fs-ports`
   Component feature, so frankensim can compose them and franken_pipelines consumes them back by rev. The forced
   third alternative, "franken_pipelines largely inside frankensim", is refuted: commercial, regulatory, FA and
   data layers have no home in frankensim's charter (H-B4-6 †).
7. **A thin orchestration layer over subprocess tools only is refuted.** The physics it would orchestrate does
   not exist as any sibling's CLI verb (E015, E020, E025) (H-B4-7 †).
8. **Following sibling HEADs by path (the robotics posture) is refuted as the default.** [FACT] frankensim's own
   `constellation.lock` still records asupersync 0.5.0 while it resolves 0.7.0, and its `Cargo.lock` carries
   two asupersync ids. Path constellations drift away from their locks. Keep this posture only as a
   non-gating canary lane (H-B4-3 downgraded).
9. **Authority: a single-writer append-only log, a CAS and rebuildable projections. The full Bedrock is not
   needed now.** No M0–M3 deliverable needs a second writer node, so leases, fencing and SyncCert are deferred
   behind a gate (H-B4-8 † for "full, now"; H-B4-9 survives).
10. **Check conservation when a period closes, not when a fact commits.** [FACT V-P] Pipeline tariffs keep
    measurement open to correction for 6 months plus a 3-month rebuttal. Prior-period adjustments are taken back
    to the production month, and L&U is a tariffed in-kind percentage. If commit refused an unbalanced batch, it
    would refuse legitimate data. [DESIGN] Facts commit with their knowledge state. Period-close claims carry
    vintages, and an out-of-band residual opens a reconciliation case. It is never plugged.
11. **FA: an intent outbox from M1, a money-only shadow executor, and the bridge behind INT-FA-PL-001 at
    M2–M3.** [FACT] FA at HEAD still has 13 currency units and no Dth, Mcf or bbl. [HYP] With mining's measured
    per-post cost, a certified episode stays under 1 hour only up to about 2,500 FA entries. "Wait for FA" is
    refuted; "bridge from M0" is downgraded.
12. **Keep one verb registry, as data, with a conformance gate.** A name in the registry must resolve to a real
    handler and real schemas (mining B7 H-P2-3). [FACT] fastmcp is pinned `=0.6.2`, so the MCP server must be a
    separate process in its own workspace (H-B4-14 survives, restated).
13. **Do not create a shared `franken-gym-contract` crate now.** No second implementation exists, and refining
    has no plan. [DESIGN] Build it local and Cx-free with namespaced schema ids and golden fixtures. Extract it
    when a sibling passes the same fixtures (H-B4-15 † for "now").
14. **Naming: `fpipe` is taken on crates.io** [FACT V-P] (0.1.3, a shell-pipe tool whose binary is `fpipe`), and
    so is `fpl`. If an agent ran `cargo install fpipe` it would get the wrong tool. [DESIGN] Use the prefix
    `fpline-`, with binaries `fpline`, `fplined`, `fpline-mcp` and `fpline-tui`. `fpline`, `fpipe-core`,
    `fpipe-cli` and `franken-pipelines` are all free (H-B4-16 †).
15. **The license rider is the same whatever the posture.** [FACT] "Use" includes executing, benchmarking,
    testing and any "evaluation harness", and the rider binds every derivative work. No substrate posture
    reduces this exposure. The decision belongs to the owner (§12).

---

## 1. Web and source checks that sharpen or contradict MOR_CASE

| # | Finding | Label | Effect on the case |
|---|---|---|---|
| 1 | asupersync 0.7.0 is on crates.io (created 2026-11-21T14:41Z). The earlier versions are 0.6.2 (11-03), 0.6.1 (11-01), 0.6.0 (11-01) and 0.5.0 (09-12). https://crates.io/api/v1/crates/asupersync, accessed 2026-11-27 | FACT V-P | The pin can be `=0.7.0` from the registry with its lock checksum. R2 §11's git-rev patch is not needed |
| 2 | asupersync HEAD `9c64d5d89` (2026-11-27) is 197 commits past tag `v0.7.0` `d6364ac47`. `Cargo.toml:24` still says 0.7.0. Toolchain `nightly-2026-08-31` | FACT | A 0.8 is likely within weeks. Plan for bumps rather than a single pin |
| 3 | Minor tags: 0.1.0 02-06, 0.2.0 02-15, 0.3.0 04-21, 0.4.0 08-08, 0.5.0 09-12, 0.6.0 11-01, 0.7.0 11-21. The intervals are 9, 65, 109, 35, 50 and 20 days | FACT (tags) | §7 Q-5: about 19–26 Cx-breaking bumps over 30 months |
| 4 | fsqlite's newest crates.io release is 0.5.1 (2026-11-21), and at that tag `Cargo.toml:216` is `asupersync 0.6.2`. HEAD moved to 0.7.0 today in `2fd94f0f7`, but `crates/fsqlite/Cargo.toml:3` still says `0.5.1`. https://crates.io/api/v1/crates/fsqlite, accessed 2026-11-27 | FACT V-P + repo | **The version label does not identify the universe.** Pin fsqlite by git rev plus lock checksum, never by semver. Sharpens E027 |
| 5 | franken_mining has linked asupersync **0.6.2** since commit `021a58e6` (today): `Cargo.toml:76` `asupersync_pin = "=0.6.2"`, `:86` `[patch.crates-io]` git `a5d23e8dd`. It also links fsqlite 0.5.1 from crates.io and the tripod at 0.6.0. No `fmine-*` crate depends on asupersync directly; only fsqlite's crates do | FACT | **Contradicts E014** ("links no sibling crate"). The worked example has just chosen the 0.6.2 universe, and its own runtime crates are still unlinked |
| 6 | franken_robotics consumes frankensim by **path**: 111 `fs-*` packages are in its `Cargo.lock`, with one asupersync 0.7.0 through `[patch] asupersync = { path = "../asupersync" }` (`Cargo.toml:29-30`). Its workspace toolchain is `nightly-2026-08-31`; its stack lock row `FD-FSIM` records `consume-path` @ `08e9195` with toolchain `nightly-2026-07-06` | FACT | Precedent for in-process frankensim. Also indirect evidence that `fs-qty` resolves under 08-31 [HYP: build not verified here] |
| 7 | frankensim's `Cargo.lock` (last changed 11-22) carries asupersync **0.6.2 and 0.7.0**. The 0.6.2 enters through fsqlite at its older HEAD. Its `constellation.lock` still records asupersync `0.5.0 @ 7a0f2f55` | FACT | frankensim breaks the one-package-id rule itself, and its path constellation has drifted from its own lock (sharpens E035) |
| 8 | frankensim commits per day: 700–1,301 on Oct 28–Nov 9; 141 on Nov 10; 2–55 per day on Nov 16–27 (198 commits in 12 days) | FACT (`git log`) | **E026 is stale.** Churn collapsed after the 2026-11-09 operating rules |
| 9 | Commits in the last 30 days / 7 days by crate: fs-matdb 11/1, fs-evidence 0/0, fs-qty 2/0, fs-math 11/0, fs-sparse 12/2, fs-thermochem 202/3, fs-gas 330/5, fs-airflow 305/5 | FACT | The leaves are nearly quiescent, so the cost of a pin bump is small for them |
| 10 | Non-optional dependency closures: fs-matdb 7 crates, fs-thermochem 8, fs-evidence 4, fs-eproc 2, fs-voi 6, fs-robust 5, fs-sparse 1 (fnx and fnp optional), fs-surrogate 1 (asupersync optional). None has an external crates.io dependency or a default feature. fs-gas is 35 crates including asupersync. fs-material 41 and fs-matdb-store 42, including asupersync and fsqlite | FACT (`closures_frankensim.txt`) | Confirms E017, E018 and E023 |
| 11 | 17 frankensim crates have **normal** dependencies outside the repo (`../../../`), among them `fs-exec` (`Cargo.toml:26`), `fs-fft`, `fs-ledger` and `fs-matdb-store`. 26 crates have them as dev-dependencies only (e.g. `fs-math`, `fs-sparse`). The leaves in row 10 have none | FACT (`outofrepo.py`) | Anything above `fs-exec` can be consumed only by path or by subprocess. The leaves can be consumed by git rev [HYP T-1] |
| 12 | `fs-qty/src/lib.rs:20` has `#![feature(generic_const_exprs)]`. Lines 14–18 document a stable fallback ("macro-generated products… not a breaking change") | FACT | A consumer must be on nightly. The fallback gives a concrete upstream ask (UA-FSIM-03) |
| 13 | Source lines: fs-matdb 14,678; its closure 88,566; plus fs-thermochem 113,997, for 202,563 | FACT (`wc`) | Lifting the materials and thermo stack would be a 200k-line fork |
| 14 | The matdb pack compiler is frankensim's `xtask/src/matdb_pack.rs`. `xtask/Cargo.toml` depends on fs-couple, fs-material, fs-matdb-store, fs-lbm and more | FACT | Card compilation is a subprocess tool run at the pin. In the graph, fs-matdb only verifies (`pack.rs:718` `from_bytes_verified`) |
| 15 | frankensim has no document on downstream consumers or API stability, and its `AGENTS.md` and `docs/` never mention franken_mining, franken_robotics or franken_pipelines | FACT (null search) | Upstream makes no promises. Use rev pins and a drift gate |
| 16 | Mining `registries/lifts.toml` has 14 lifts, all at commit `20463525d` (2026-10-26). `data/matdb/seed-v1/` holds 44 `MINING_*` guides that landed after that pin (e.g. `b8299fc262` 2026-11-05) | FACT | Mining's domain went upstream and none of it came back. Lift-only cuts the contribution loop |
| 17 | FA HEAD `b91345bc`: `Cargo.toml:64` asupersync git `78b64636e` `=0.5.0`; `registries/units.toml` has 13 units (currencies and two crypto); `verbs.toml` has 89 verbs; 192 commits in 7 days; chart templates are `us-gaap-smb`, `ifrs-sme` and `us-bank-call-report` | FACT | Confirms E037 and E043. FA is very active but has no pipeline units |
| 18 | fastmcp_rust 0.14.0: `Cargo.toml:44` `asupersync = "=0.6.2"`, toolchain `nightly-2026-08-25`. frankensearch: `Cargo.toml:72` 0.6.2. frankengraphdb: `fgdb-codec/Cargo.toml:12` git `3d0151ae` `=0.6.0` | FACT | Confirms E027. MCP, search and graph cannot sit in a 0.7.0 graph |
| 19 | `fnx-runtime/Cargo.toml:19` asupersync is optional with range `>=0.3.4, <0.8`. `ftui-runtime/Cargo.toml:82` is optional 0.7.0. frankenscipy uses asupersync only in `fsci-conformance` | FACT | fnx, ftui and fsci do not depend on the universe when features are off |
| 20 | The tripod (`franken_kernel`, `franken_evidence`, `franken_decision`) depends only on serde (and the two tripod crates) | FACT | Decision and evidence schemas can be taken from any universe. Mining confines them for serde reasons, not Cx |
| 21 | crates.io: `fpipe` exists (0.1.3, "filter and map in a shell pipe", created 2020-10-21, 5,899 downloads, binary `fpipe` per its README); `fpl` exists (0.0.0, 2018). `fpipe-core`, `fpipe-cli`, `fpipes`, `fpiped`, `franken-pipelines` and `fpline` return 404, and a search for `fplin` returns nothing. Neither `fpipe` nor `fpline` is on the local PATH. https://crates.io/api/v1/crates/fpipe ; https://github.com/alexmaco/fpipe ; accessed 2026-11-27 | FACT V-P | Refutes the bare `fpipe` name (E070's open check) |
| 22 | Cargo honours `[patch]` only in the root manifest: "Patch settings defined in dependencies will be ignored." https://doc.rust-lang.org/cargo/reference/overriding-dependencies.html, accessed 2026-11-27 | FACT V-P | frankensim's path patch cannot leak into this project. Any patch must be repeated at our root, which matches the robotics `Cargo.toml:25-28` comment |
| 23 | Shoshone (Black Hills) FERC tariff GT&C: §11.6(a) "Measurement data corrections should be processed within six (6) Months of the production Month, with a three (3) Month rebuttal period"; §11.6(b) prior-period adjustments are taken "back to the production Month"; §12.5 invoice PPAs 6/7 months; §2.24–2.25 L&U is "furnished in-kind" at an L&U Percentage "stated on the Statement of Rates". https://shoshone.blackhillscorp.com/sites/default/files/tariff/part_7_general_terms_conditions.pdf, accessed 2026-11-27. Northern Natural RP19-1353 deals with imbalances from PPAs (V-S, search result) | FACT V-P (one tariff); V-S (NAESB-wide) | A period's gas balance stays revisable for 9 months or more, and LAUF is a priced residual. This reshapes E029's "conservation at commit" (§5 H-B4-8) |
| 24 | GERG-2008: Kunz and Wagner, *J. Chem. Eng. Data* 57(11):3032–3091 (2012), 21 components, adopted as ISO 20765-2. https://www.thermo.ruhr-uni-bochum.de/thermo/forschung/wagner_GERG.html.en (V-S). The NIST `usnistgov/AGA8` repository carries the NIST notice permitting use, modification and redistribution with the notice. https://raw.githubusercontent.com/usnistgov/AGA8/master/LICENSE (V-P); which equations it holds is UNV | FACT V-S/V-P | A redistributable oracle exists for a GERG/AGA-8 law contributed to fs-thermochem |
| 25 | The rider text is identical in `frankensim/LICENSE` and `frankensqlite/LICENSE` (diff empty). "use" includes "executing, benchmarking, testing… evaluation harness", and the rider applies "to the Software and all Derivative Works" | FACT | Lifting, consuming and running as a subprocess are all "use". The rider does not depend on posture (ΔE-8, §12) |

**Checked nulls.**
- `data/matdb/seed-v1/` has no API 5L, X42–X80, FBE, 3LPE, anode, soil, crude or NGL card. `methane` holds only
  molar mass.
- No `GERG` or `AGA-8` code appears in fs-thermochem, fs-gas or fs-material.
- No shared gym crate exists in any sibling. The only mention is refining R4:692, "Default to refining-local
  until two siblings agree".
- No sibling crate name starts with `fpipe` or `fpl`.

---

## 2. Decision frame

**Goal.** Choose per-foundation postures and confinement sets so that franken_pipelines:
- reaches its M0–M3 deliverables without waiting on any sibling;
- produces gym scores that replay byte-for-byte months later;
- leaves frankensim richer in pipeline physics and materials, so the suite gains the domain rather than a private
  copy of it.

**Constraints.**
- Rust, asupersync, the FrankenSuite and frankensim are project-defining (E001).
- One asupersync package id per build graph (E027, R2 §1.7).
- No deletions and no destructive git; builds go through rch on `$BUILD_SSD` (E002).
- frankensim's RULE 1.1 caps a run at 16 GiB, 8 cores and 1 hour (E022).
- Agents prepare and humans authorize (E004, E039).
- FA is the only book of record, and nobody may build a second GL (R5 §D.1, §D.5).

**Asymmetric failure costs (stranding, ranked).**
1. **Silent non-reproducibility.** Gym or decision numbers change because a floating sibling moved. This is the
   worst case, because it corrupts the leaderboard and replay without anyone noticing, and it feeds loss items 1
   and 2.
2. **A fork.** A large lift or a locally re-implemented frankensim capability then diverges, and every upstream
   fix becomes a manual port.
3. **Version lock-in.** Cx leaks into many crates, each asupersync bump becomes a week-long migration, and the
   project freezes on an old universe while siblings move.
4. **Upstream capture.** The critical path waits on frankensim review or FA features that do not arrive.
5. **Over-building.** Months go into Bedrock machinery (sync, fencing, MMR proofs) with no second writer to use
   it.

**Observables available now.**
- Manifests and locks, which give closures, universes and out-of-repo paths.
- `git log` churn per crate.
- Release cadence from tags and crates.io.
- Mining's measured FA cost model (R5 §C.5).
- Public tariff text.
- crates.io names.

**Observables to be produced** are listed in §7 (T-1 to T-10).

---

## 3. Question of record and falsifier

**Question of record.** The foundations franken_pipelines touches are asupersync, frankensim (its leaves, fluid
and network code, the pack compiler and heavy solvers), fsqlite, fsci, fnx, ftui, frankensearch, fastmcp, fgdb,
FA and the tripod. For each of them:
- Which posture should it take? The options are consume from the registry or by git rev, consume by path, lift,
  subprocess, incubate and donate upstream, or not used.
- Which crates may it reach?

The aim is to minimise the agent-days lost over a 30-month ladder to forced migrations, forks and
non-reproducible results. Three conditions apply:
1. No M0–M2 deliverable is blocked by a sibling that has not converged.
2. Every generic-physics pipeline material, fluid and law ends up executable inside frankensim's own graph, not
   only in franken_pipelines.
3. Every build graph contains exactly one asupersync package id.

**Falsifier of the framing.** The framing says stranding is a posture problem worth deciding per foundation. Two
observations would make it wrong:

- **F-a.** For every foundation, switching from the chosen posture to its named fallback touches ≤ 2 crates and
  ≤ 2 agent-days at M3. Postures would then be cheap to reverse, and the right answer would be "take the fastest
  posture and stop deliberating".
  - *Result so far:* F-a fires for the asupersync **pin value**. Mining's 0.5.0 → 0.6.2 move was one commit,
    because nothing linked Cx (row 5, §7 Q-5).
  - It does not fire for frankensim (the alternatives differ by about 200k lines, row 13) or for FA (capability
    binds, not posture, row 17).
  - The question therefore narrows to **confinement** for asupersync and **posture** for frankensim and FA.
- **F-b.** frankensim refuses pipeline content upstream. Condition 2 would then be infeasible, and the question
  would collapse to local-only consumption. This is tested by T-4 and is open.

---

## 4. Hypothesis slate

Five sub-questions: (A) runtime pin, (B) frankensim, (C) authority, (D) FA, and (E) surfaces, shared schemas and
naming.

### (A) Runtime pin

**H-B4-1. Pin asupersync 0.7.0 exactly, with confined Cx.**
- *Claim:* pin asupersync `=0.7.0`. Exactly one package id per graph. `asupersync::Cx` appears only in runtime,
  service, projection and surface crates; kernels are Cx-free.
- *Mechanism:* 0.7.0 is the universe of fsqlite HEAD, fsci, fnx, ftui, ft, fnp, fp and robotics, and frankensim
  floats at local HEAD, which is 0.7.0 or later. Confinement keeps the cost of each later bump small.
- *✂ Falsifier:* some sibling needed **in-graph** before M2 requires an asupersync other than 0.7.x.
- *⌂ Expected evidence:* every in-graph need resolves to 0.7.0 or is asupersync-free. Out-of-universe items are
  already subprocess-bound.
- *Category:* substrate pin. *Origin:* E023, E070 (R2 §11 item 1).

**H-B4-2. Pin the 0.6.2 universe.**
- *Claim:* pin 0.6.2, as mining did today, so that released fsqlite 0.5.1, frankensearch 0.8.0 and fastmcp 0.14.0
  can be linked in-graph.
- *Mechanism:* released crates are more stable than git revs, and having search and MCP in-graph saves two
  process boundaries.
- *✂ Falsifier:* the 0.7.0 universe offers some crate needed in-graph before M3 that 0.6.2 cannot offer.
- *⌂ Expected evidence:* nothing that is needed requires 0.7.0.
- *Category:* substrate pin. *Origin:* constructed from the observed mining move (row 5).

**H-B4-3. Follow sibling HEADs by path.**
- *Claim:* follow sibling HEADs by path, as robotics does: `[patch] asupersync = { path = "../asupersync" }`,
  frankensim by path, and pins recorded as receipts rather than enforced.
- *Mechanism:* this gives the most leverage. All 199 frankensim crates are reachable in-process (fs-gas,
  fs-airflow networks, fs-material laws), and upstream fixes arrive the same day.
- *✂ Falsifier:* a path constellation's lock no longer matches what it resolves within 30 days.
- *⌂ Expected evidence:* locks and resolutions stay equal, and replays reproduce across months.
- *Category:* consumption posture. *Origin:* sibling precedent (row 6).

### (B) frankensim

**H-B4-4. Lift-only, as mining does.**
- *Claim:* copy files with provenance headers, `lifts.toml` rows and golden tests, and add no Cargo dependency
  until a RECONV gate passes.
- *Mechanism:* this insulates the project from frankensim churn, its toolchain and its asupersync path.
- *✂ Falsifier:* the frankensim code the plan needs exceeds about 20k lines, or upstream keeps changing the lifted
  regions.
- *⌂ Expected evidence:* the needed code is a handful of small files.
- *Category:* consumption posture. *Origin:* E014, E030, mining §27.1.

**H-B4-5. Consume the leaves, incubate and donate, run heavy physics out of process.**
- *Claim:* consume the asupersync-free leaves directly by git rev with features off. Author cards in frankensim's
  TSV grammar, compile them with the pinned frankensim `xtask` as a subprocess tool, and push redistributable
  cards upstream. Incubate new laws as Cx-free crates under frankensim conventions and donate them as leaves.
  Run heavy finite-element work through the frankensim binary out of process.
- *Mechanism:* the leaves (row 10) carry the materials database, thermodynamics and epistemic types without Cx,
  fsqlite or out-of-repo paths. Donated leaves come back by a pin bump.
- *✂ Falsifier:* either of the following.
  - (i) A scratch consumer on `nightly-2026-08-31` that depends on the leaves by git rev fails to resolve, or
    resolves with an asupersync package id.
  - (ii) A 30-day pin bump changes the leaves' public API that we use in a way that takes more than 1 agent-day
    to absorb.
- *⌂ Expected evidence:* closures are clean (row 10), churn is low (row 9), and robotics resolves fs-qty under
  08-31 (row 6).
- *Category:* consumption posture plus contribution loop. *Origin:* E023 (R1 §E.6), extended here with the
  donation arm.

**H-B4-6. frankensim as the home of the domain.**
- *Claim:* franken_pipelines lives largely inside frankensim as a new domain vertical. Pipeline physics, fluids,
  materials and the plant model for the gym are frankensim crates (for example `fs-pipe-*`). The
  franken_pipelines repository holds only what cannot live there.
- *Mechanism:* frankensim gains the domain by construction, and its swarm absorbed mining chemistry within days.
- *✂ Falsifier:* frankensim already hosts no non-physics layer (commercial, accounting, regulatory, data
  ingestion) for any sibling, and its rules (RULE 1.1, compose-only, Operating Rule 3) would bind decades-long
  commercial episodes.
- *⌂ Expected evidence:* the earlier vertical precedents (kitchens, instruments, mining chemistry) include
  non-physics layers.
- *Category:* architecture. *Origin:* **third_alternative**, forced, not a blend.

**H-B4-7. A thin orchestrator over sibling tools.**
- *Claim:* franken_pipelines is a thin orchestration layer that links no sibling and drives frankensim, FA,
  fsqlite and the other tools only through their robot CLIs and daemons.
- *Mechanism:* it removes every version-universe conflict.
- *✂ Falsifier:* some M0–M2 physics capability is not reachable as an existing sibling CLI verb.
- *⌂ Expected evidence:* frankensim verbs exist for gas networks, linepack and batch tracking.
- *Category:* architecture. *Origin:* **third_alternative**, forced, not a blend.

### (C) Authority

**H-B4-8. Transplant mining's full Bedrock now.**
- *Claim:* single-writer authority cells, a CAS, projections only, fencing epochs, MMR SyncCert, version-vector
  sync, OB-* obligations, and conservation checked at commit (E029, R2 §8).
- *Mechanism:* it maps almost one-to-one onto measurement, nominations and custody.
- *✂ Falsifier:* either of the following.
  - (i) No M0–M3 deliverable needs two writer nodes for one context, or partition-tolerant sync.
  - (ii) Commit-time conservation would refuse legitimate pipeline data.
- *⌂ Expected evidence:* the gym or decision support is multi-site, and measurements are final when they arrive.
- *Category:* authority architecture. *Origin:* E029, E070.

**H-B4-9. A simpler single-writer core.**
- *Claim:* use one append-only hash-chained event log with one writer per context, plus a CAS and rebuildable
  projections (fsqlite at a git rev, or the project's own segment files). Durable obligations stay in.
  Conservation is checked on **period-close claims with vintages**. Cell and epoch fields are reserved in the
  format, and sync is not implemented.
- *Mechanism:* the core keeps mining's proof obligations PO-BED-1, 3, 5, 9 and 10 and drops the ones that exist
  only because of multi-site operation.
- *✂ Falsifier:* some M0–M3 proof obligation, such as determinism, root-last publication, obligation closure or
  bridge idempotency, cannot be met without leases or sync.
- *⌂ Expected evidence:* all of them can be met on a single node.
- *Category:* authority architecture. *Origin:* constructed (simplification of E029).

**H-B4-10. No persistent authority yet.**
- *Claim:* until a live mode exists, the only authority is the deterministic episode log plus its seed. Every
  number is re-derivable by replay, so no durable ledger is needed.
- *Mechanism:* determinism replaces storage.
- *✂ Falsifier:* some M0–M2 deliverable needs facts that outlive an episode.
- *⌂ Expected evidence:* every deliverable is an episode output.
- *Category:* authority architecture. *Origin:* **third_alternative**.

### (D) FA

**H-B4-11. A subprocess bridge from M0.**
- *Claim:* `fpline-fa-bridge` ships from M0 and follows the mining template (`fad` plus `fa --json`, the
  slot automaton, INT-FA-001) with money-only legs.
- *Mechanism:* FA is the book of record from the first day, and every accounting number is certified.
- *✂ Falsifier:* no M0–M1 deliverable needs certified money figures.
- *⌂ Expected evidence:* the wedge is accounting-led.
- *Category:* integration contract. *Origin:* E009, E040.

**H-B4-12. A shadow ledger first, the FA bridge later.**
- *Claim:* begin with a local shadow ledger, which is non-authoritative and used for gym rewards, and defer the
  FA bridge to a gate.
- *Mechanism:* this keeps FA's cost of O(book size) per post out of the gym inner loop (refining R3; E040's
  three tiers).
- *✂ Falsifier:* the shadow ledger needs a posting feature that FA lacks. It would then be a second GL.
- *⌂ Expected evidence:* every shadow operation is an FA intent kind.
- *Category:* integration contract. *Origin:* E040, refining R3.

**H-B4-13. Wait for FA.**
- *Claim:* build no accounting integration until FA lands F-1 to F-3 (balanced Dth, MCF and BBL units;
  heat-content conversion; commodity rates).
- *Mechanism:* this avoids building on interim postures twice.
- *✂ Falsifier:* some pipeline accounting value can be shown with money-only legs.
- *⌂ Expected evidence:* every pipeline accounting figure needs volumetric units.
- *Category:* integration contract. *Origin:* E042, A-04.

### (E) Surfaces, shared schemas and naming

**H-B4-14. One verb registry.**
- *Claim:* one verb registry generates the CLI, MCP and TUI surfaces.
- *Mechanism:* the surfaces stay in agreement, and agents see one vocabulary (FA `verbs.toml`, mining
  `verbs.toml`, robotics `frob-verbs`).
- *✂ Falsifier:* some generated surface entry has no live handler, or schemas differ by surface. The same
  pattern counts if MCP cannot sit in the graph.
- *⌂ Expected evidence:* the three surfaces share handlers in one process.
- *Category:* surface. *Origin:* E070, R2 §6.4.

**H-B4-15. A shared gym-contract crate now.**
- *Claim:* create a shared `franken-gym-contract` crate now, co-owned with refining. It would hold episodes,
  scorecards, seals and receipts, and be Cx-free.
- *Mechanism:* there is one contract across the industry gyms, and leaderboards become comparable.
- *✂ Falsifier:* two siblings cannot state the same episode, scorecard and seal schema today without one of them
  changing its semantics.
- *⌂ Expected evidence:* two implementations already agree.
- *Category:* shared schema. *Origin:* E031, E072.

**H-B4-16. The `fpipe-` prefix.**
- *Claim:* use the `fpipe-` crate prefix, with binary `fpipe`.
- *Mechanism:* it is short and already used in R5 and E040 (`fpipe-fa-bridge`, the `fpipe1:` keys).
- *✂ Falsifier:* the bare name or the binary collides with a published crate or a common binary.
- *⌂ Expected evidence:* both are free on crates.io and the PATH.
- *Category:* naming. *Origin:* E070.

---

## 5. Evidence and refutation (refuter first)

### H-B4-1: asupersync `=0.7.0`, confined

**Refuter evidence.**
- HEAD is already 197 commits past the tag (row 2), and the last three minors came 35, 50 and 20 days apart
  (row 3). 0.7.0 will be a minor behind within weeks.
- The only 0.7.0-universe fsqlite is unreleased (row 4).
- The worked example just chose 0.6.2 (row 5).
- frankensearch, fastmcp, fgdb and FA cannot sit in a 0.7.0 graph (rows 17–18).

**Support.**
- 0.7.0 is published, so no patch is needed (row 1).
- fsqlite HEAD declares `asupersync = { version = "0.7.0" }` from the registry (frankensqlite `Cargo.toml:216`), so
  it unifies with crates.io 0.7.0.
- The leaves are asupersync-free (row 10). fnx accepts the range up to `<0.8`, and ftui's asupersync is optional
  0.7.0 (row 19).
- frankensim floats at local HEAD, which is 0.7.0 or later (row 7).
- 0.6.0 and later fix the escalation through `open_child_region` from `Cx<cap::None>` (R2 §1.7).

**Falsifier check.** Every in-graph need before M2 has been enumerated: fsqlite (0.7.0 at HEAD), fsci (sync),
fnx (range), ftui (optional), the leaves (none), the tripod (serde only). None requires another universe. The
falsifier does not fire.

**Restatement.** The decisive variable is confinement, not the pin value (F-a, §3).

**Verdict: survives, restated.**
- Pin `asupersync = "=0.7.0"` from the registry with its lock checksum. Take fsqlite by git rev at a commit at or
  after `2fd94f0f7`.
- At most 8 crates may name `asupersync::`. Kernels and engines take an explicit `now`, seeds and a checkpoint
  closure.
- Hold a scheduled bump drill (T-3).

### H-B4-2: the 0.6.2 universe

**Refuter evidence.**
- Everything in frankensim above `fs-exec` resolves the local asupersync at 0.7.0 or later through
  `../../../asupersync` (`fs-exec/Cargo.toml:26`). A 0.6.2 graph can never hold fs-gas, fs-airflow networks,
  fs-material laws or fs-matdb-store.
- The suite's direction is toward 0.7.0: fsqlite HEAD moved today, and robotics, fnp, fp, ft and ftui are there
  (rows 4, 6, 19).
- The 0.6.2 benefits are a released fsqlite, frankensearch in-graph and fastmcp in-graph. A released fsqlite
  helps a projection store, and projections can be rebuilt. Search and MCP are surfaces, and surfaces can live
  out of process at little cost.

**Support.**
- Released crates: fsqlite 0.5.1, frankensearch 0.8.0 and fastmcp 0.14.0 are all on 0.6.2.
- Mining's reason (row 5) is real for mining, which lifts frankensim and so loses nothing.

**Falsifier check.** It fires: the 0.7.0 universe offers in-graph frankensim above the leaves, which 0.6.2 can
never hold. "Really leverage frankensim" (E001) puts weight on exactly that option.

**Verdict: refuted for franken_pipelines.** It remains right for mining.

### H-B4-3: follow sibling HEADs by path

**Refuter evidence.**
- frankensim's own `constellation.lock` records asupersync 0.5.0 @ `7a0f2f55` while its path resolves 0.7.0, and
  its `Cargo.lock` has two asupersync ids (row 7). This is the posture's own mechanism failing inside the repo
  that invented it.
- Shared checkouts are moved by other agents: asupersync +197 commits in 6 days, frankensim +198 in 12 days.
  frankensim's rule is "never move a shared checkout back" (R2 §7).
- A gym leaderboard and replay bundles need the same binary months later. Path-following gives the same code only
  by accident.

**Support.**
- Robotics runs 111 `fs-*` crates in-process with one asupersync id (row 6), so this is the only posture that
  gives fs-gas and fs-material in-process.
- Upstream fixes are immediate.

**Falsifier check.** It fires on frankensim's lock.

**Verdict: downgraded.** It is refuted as the default posture and kept as **a canary lane**: a nightly build
against sibling HEADs that reports drift distance and never gates a merge (D-14). A restricted variant serves as
T-1's fallback: path dependencies into a **pinned constellation directory** (dedicated clones at locked revs,
which is what frankensim's `bootstrap-constellation` does).

### H-B4-4: lift-only

**Refuter evidence.**
- Size: the materials and thermo stack is 88.6k–202.6k lines (row 13). Mining lifted 14 small files. Lifting
  fs-matdb's pack codecs, query and receipts plus fs-thermochem's PR flash, NASA-9 and GRI-Mech data would create
  a second materials database, and frankensim's own doctrine forbids that ("No second material database",
  R1 §E.5.2).
- The return path is cut: mining's pin has not moved since 10-26, while its domain landed upstream (row 16).
- Lift-only also produced the fake-compatible JSON matdb manifest (E024).

**Support.**
- Mining's four reasons for refusing a dependency were two asupersync packages, the nightly toolchain, `cargo
  check` failing on 15 targets, and out-of-repo paths (R2 §6.3). The first and fourth do not apply to the leaves
  (rows 10–11). The nightly one does apply (row 12), but this project is on nightly too. The `cargo check` one is
  [OPEN] for the leaves (T-1).

**Falsifier check.** It fires on size.

**Verdict: downgraded.** Lift survives only for small pieces whose crate is Cx-coupled or whose closure would
drag in more than it gives. Examples are one function out of fs-gas, or `det.rs`, if fs-math (zero dependencies,
row 10) is not consumed outright. Each lift keeps mining's header, registry row, golden test and drift gate.

### H-B4-5: consume the leaves by rev, incubate and donate, run heavy physics out of process (leading)

**Refuter evidence, examined first.**
- **(a) Nightly.**
  - `fs-qty` needs `generic_const_exprs` (row 12), and fs-thermochem's public API uses `Qty<…>` (for example
    `eos.rs` and `water.rs`). It is unknown whether downstream code that does dimension arithmetic must itself
    enable the feature [HYP].
  - Robotics resolves fs-qty under 08-31 (row 6), and fs-qty documents a stable fallback (row 12).
  - The risk is real but bounded and testable (T-1).
- **(b) Cargo git loading.**
  - A git dependency makes Cargo read frankensim's root manifest. Its `[patch]` is ignored (row 22).
  - Whether dev-dependency paths outside the repo (`fs-math`, `fs-sparse`, row 11) break loading is [HYP], to be
    settled by T-1.
  - The fallback is the pinned constellation directory (H-B4-3 restricted).
- **(c) The pack compiler is not a leaf** (row 14). Compilation must be a subprocess at the pin, and that is
  acceptable because packs are build artifacts.
- **(d) The card-to-physics bridge `ResolvedMaterialStatePoint` lives in fs-material** (L3, 41-crate closure with
  asupersync; R1 §B.1). This project would query the fs-matdb `ClaimSet` directly and bind cards to its own laws.
  It loses the fs-material law registry until a donated law is a leaf.
- **(e) Units.** fs-qty parses SI only (R1 §C.1), so customary units need a local layer.
- **(f) Donation risk.**
  - Upstream may rewrite a donated crate onto `fs-exec`, which would end consumption by rev.
  - The precedent cuts both ways. fs-thermochem (L1, 114k lines) has no fs-exec. fs-airflow's networks are behind
    its default `coupled-networks` feature, which pulls fs-exec, fs-couple and fs-material (checked here).
  - Upstream bandwidth in the mining regime was 700–1,300 commits a day. It is now 2–55 (row 8).

**Support.**
- Closures are clean (row 10), churn is low (row 9), no stability promise exists, so rev pins are the right tool
  (row 15), and upstream has absorbed domain data before (row 16).

**Falsifier check.** Not fired yet. (i) awaits T-1. (ii): fs-matdb had 1 commit in 7 days and fs-evidence none
in 30 (row 9).

**Verdict: survives as the leading posture, conditional on T-1 and T-4.**

### H-B4-6: frankensim as the home of the domain (third alternative)

**Refuter evidence.**
- Every vertical frankensim holds is physics: cooling and CHT, instruments, kitchens, rigid-body demos and mining
  chemistry (R1 TL;DR 1).
- The kitchen digital-twin consumer was kept **out of process**, for five workspace incompatibilities (R1 §E.5.3).
- `fs-plan` "CostModel" is compute cost, not economics.
- No non-physics layer of any sibling lives in frankensim, so the falsifier fires.
- RULE 1.1 (1 hour per run) and "compose, do not enumerate" would bind 10-year commercial episodes.
- FA's posting, FERC data ingestion and Standards-of-Conduct walls have no frankensim charter.
- frankensim's backlog is 1,152 open plus 1,186 deferred beads (counted in `.beads/issues.jsonl`).
- No frankensim capability is above L2 (R1 §A.4).

**Support.**
- Mining chemistry landed upstream in days (row 16).
- fs-gas has 225k lines of gas dynamics.
- The owner wants frankensim expanded (E001).

**Verdict: refuted as an architecture.** Its one sound element is that generic pipeline **physics and data**
should end up executable in frankensim. H-B4-5's donation arm already carries that element, so H-B4-6 adds
nothing as a separate posture. This is a kill, not a blend: the question H-B4-6 answers differently (where the
commercial, gym and authority layers live) gets a clear "not in frankensim".

### H-B4-7: a thin orchestrator over sibling tools (third alternative)

**Refuter evidence.**
- frankensim's CLI verbs are `validate|import|solve|run|compare|discover|study|report|package`, plus the
  experimental `cooling-network`, `cooling-cht` and `electrothermal` (R1 §A.5). None is a gas network, linepack,
  batch tracker or nodal solver (E015, E020, E025). The falsifier fires: the tools to orchestrate do not exist.
- Latency is not the refuter. §7 Q-7 shows a persistent worker would be fast enough. A process spawned per hourly
  step would not.

**Support.** It is right for FA (its asupersync is 0.5.0) and for heavy finite-element work.

**Verdict: refuted as an architecture.** It survives as a posture for named foundations (D-1).

### H-B4-8: the full Bedrock now

**Refuter evidence.**
- **(i) Topology.**
  - Mining's multi-site cells, version-vector sync, MMR SyncCert and fencing are justified by remote-site uplink
    arithmetic and site sovereignty (R2 §6.2, §26.4).
  - franken_pipelines' M0–M3 runs the gym, public-data assurance and decision support on one host. No deliverable
    has two writers for one context.
  - The worked example has not proven the runtime parts on asupersync. After today's bump, no `fmine-*` crate
    links asupersync directly (row 5), and mining's region tree is compile-time types only (R2 §6.5).
- **(ii) Conservation at commit.**
  - Tariffs keep measurement correctable for 6 months plus 3 months' rebuttal, and prior-period adjustments go
    back to the production month (row 23). A period's balance is therefore revisable for 9 months or more.
  - A commit that refuses an unbalanced batch would refuse late, estimated or corrected meter data, which are
    legitimate facts.
  - LAUF is the residual by definition and has a tariffed percentage, so "refuse, never plug" needs restating:
    the residual is allowed, it is classified and banded, and a residual out of band starts a case.

**Support.**
- Single-writer append-only logs, the CAS, projections only, OB-* obligations and protocol automata as data are
  cheap and fit the domain (R2 §8).

**Falsifier check.** Both parts fire.

**Verdict: refuted in its "full, now" form.** The single-writer core and the obligations pass to H-B4-9.

### H-B4-9: the single-writer core with conservation at close (survives)

**Refuter evidence.**
- *Throughput.* Plant state per step is episode-local and never enters the log. Only agent actions, prepared
  effects, receipts and period closes do.
  - [HYP] At 10–100 authority facts per simulated gas day, a 10-year episode logs 3.7×10⁴ to 3.7×10⁵ facts.
  - Batched per gas day, that is 3,650 commits per episode. At mining's 250 ms commit budget, that is ≤ 15 min of
    worst-case commit time per episode. This is a budget, not a measurement.
- *Weakness.* A residual inside the L&U band can hide a meter bias. E069 derives that a 0.2% bias is invisible
  month to month. Conservation at close is therefore necessary but not sufficient, and the Prover posterior
  (PQ-2 and PQ-5) must carry the bias. This does not refute the authority shape.
- *Migration cost* if multi-site live operation arrives later: reserving `(cell, epoch, seq, prev_hash)` in the
  format from day one keeps that cost to adding sync, not rewriting the format.

**Falsifier check.** PO-BED-1 (single writer), 3 (root-last), 5 (obligation closure), 9 (determinism) and 10
(bridge idempotency) can all be met on one node. Not fired.

**Verdict: survives.**

### H-B4-10: no persistent authority yet (third alternative)

**Refuter evidence.**
- Public-data assurance ingests FERC Form 2/6, EBB postings and PHMSA files with vintages and restatements (E044,
  E053). These facts outlive any episode.
- A leaderboard needs durable sealed truth commitments and content-addressed bundles (E031).

The falsifier fires.

**Support.** It is correct that per-step plant state should never be authority facts (H-B4-9 absorbs this as
D-9).

**Verdict: refuted.**

### H-B4-11: an FA bridge from M0

**Refuter evidence.**
- FA has 13 currency units, no FERC USofA template and no ASC 980 or AFUDC (row 17, E037). Its own status is RED
  (E036).
- Mining's per-post model is t(n) = 0.118 s + 1.07 ms × n, measured on a debug build (R5 §C.5). It caps a 1-hour
  certified episode at about 2,500 entries (§7 Q-6).
- Mining's wedge needed neither frankensim nor FA to month 12 (E006).
- A pipeline wedge that needs certified GL figures at M0 has not been shown (PQ-6 belongs to another pass).

**Support.**
- Money-only legs work today, and quantities go in Workpaper rows (mining interim posture, R5 §D.4).
- The template, idempotency grammar and acceptance suite exist (R5 §D.2–D.5).
- FA is very active, with 192 commits in 7 days.

**Falsifier check.** It fires for M0, pending PQ-6.

**Verdict: downgraded.** The outbox comes at M1, and the bridge comes at M2–M3 behind INT-FA-PL-001.

### H-B4-12: a shadow ledger first, the FA bridge later

**Refuter evidence.**
- If the shadow ledger carries volumes, it becomes the volumetric book of record, which FA cannot express. That is
  a second GL.
- FERC group and composite depreciation (F-5) is beyond FA's straight-line per-asset schedules (R5 §C.4). A
  shadow ledger that implements group depreciation is doing something FA cannot.

**Repair.** This follows FA doctrine, not a new mechanism:
- Depreciation, AFUDC, cost of service and imbalance valuation are **consumer-owned computations** (Workpapers)
  that post **amounts** through FA's existing intents (R5 §D.1 item 2; mining's DD&A goes in as "an Adjusting rule
  with an amount input").
- Volumes live in the measurement and balance engine (Prover and Linepack, E008). That engine is not an
  accounting ledger.
- The shadow ledger executes exactly the outbox's intent documents, money only, and is tested against FA by
  differential conformance.

**Falsifier check.** With this restriction, it does not fire.

**Verdict: survives, restated.** It is a money-only executor that implements a subset of FA's intents.

### H-B4-13: wait for FA

**Refuter evidence.** Money legs (tariff revenue, invoices, cost of service, accruals) need no volumetric unit.
Only the gas account and in-kind fuel need F-1. The falsifier fires.

**Verdict: refuted.**

### H-B4-14: one verb registry

**Refuter evidence.**
- Mining B7 downgraded "one verb registry defines every agent projection", on the ground that "name parity is not
  object existence" (E007).
- fastmcp is `=0.6.2` (row 18), so an MCP server cannot be linked into the 0.7.0 graph.

**Support.**
- FA (89 verbs, 138 MCP tools generated from `verbs.toml`), mining (99 verbs) and robotics (`frob-verbs`, where the
  handler for `sim.run` returns a typed refusal without its feature) all use a registry.
- The robotics refusal (`FROB-REF-790`) is the right shape for a verb that cannot run.

**Falsifier check.** It fires in part, on the in-graph MCP.

**Verdict: survives, restated.**
- The registry is data, and a conformance gate forbids entries that are only names.
- MCP is a separate process in its own workspace. It links only the Cx-free registry and envelope crates and
  dispatches to `fpline --json` or to the daemon socket.

### H-B4-15: a shared gym-contract crate now

**Refuter evidence.**
- The lineages disagree on step semantics: robotics VecEnv E-1 to E-9, chemistry campaign→study→protocol, FSS
  missions, and mining's sealed truth (R2 §9).
- Mining's `fmine-gen` is the only working code.
- Refining has no plan, and its R4:692 itself says "Default to refining-local until two siblings agree".
- A shared crate pinned by several projects is one more version universe.

The falsifier fires.

**Support.** A suite contract would make leaderboards comparable, which serves the owner's wish to expand the
suite.

**Verdict: refuted for "now"** (see D-12).

### H-B4-16: the `fpipe-` prefix

**Refuter evidence.** The bare `fpipe` crate exists, and its binary is `fpipe`. `fpl` exists too (row 21). An
agent told to "install fpipe" would run `cargo install fpipe` and get an unrelated shell tool. Mining applied the
same rule to `/usr/bin/fm` (R2 §6.4). The falsifier fires.

**Support.** `fpipe-core`, `fpipe-cli` and the rest of the prefix are free.

**Verdict: refuted** for the binary and the bare facade. The prefix becomes `fpline-` (D-13).

---

## 6. Cross-examination and adjudication

### 6.1 Leading pair on frankensim: H-B4-5 (leaves by rev) against H-B4-3 (follow HEADs by path)

These two are the strongest surviving answers to "how much of frankensim runs in-process". They make opposite
predictions on two observables.

**Prediction P1: reproducibility over 90 days.**
- H-B4-3 predicts that the same code is resolved whenever the lock says so.
- H-B4-5 predicts that the code changes only at a deliberate pin bump.
- Observed: frankensim's path lock is stale (row 7). asupersync HEAD and frankensim HEAD moved 197 and 198
  commits in under two weeks (rows 2, 8). Robotics records a `receipt` hash but builds against shared checkouts
  that other agents move.
- H-B4-3's prediction fails on evidence that already exists. H-B4-5's holds by construction: Cargo pins a git
  rev in `Cargo.lock`.

**Prediction P2: before M3, does franken_pipelines need frankensim code that depends on `fs_exec::Cx` in-process?**
- H-B4-3 says yes, and that this is its whole benefit. H-B4-5 says no.
- Evidence: fs-gas is `Estimated` and has no maturity-registry entry. It is explicit HLLC/MUSCL. Its Colebrook
  wall refuses Mach > 0.3, and airflow laws refuse reversing flow (R1 §F items 1, 9, 10).
- Pipeline transients need implicit network-scale solvers, a steady nodal Newton, batch tracking and DRA, none of
  which exists (E020, E025; R1 §E.6 classifies fs-gas and fs-airflow as "Pattern or Lift").
- What H-B4-3 would give in-process is not what the plan needs. What the plan needs must be built either way, and
  under H-B4-5 it is built as donated leaves that both repositories run.

**Adjudication: H-B4-5.** H-B4-3 keeps two roles:
1. the canary lane (D-14);
2. T-1's fallback in the pinned-constellation form, which is reproducible because the directory holds dedicated
   clones at locked revs, not shared working trees.

**Residual risk.** If T-4 shows frankensim will only accept pipeline physics on `fs-exec`, the donation arm
breaks. The project would then face a choice: a separate workspace `fpline-simbridge` on the pinned
constellation directory, or local ownership with a drift gate. That trigger is named KILL-DONATE (D-15).

### 6.2 Secondary pair on authority: H-B4-9 against H-B4-8

**Discriminating prediction:** does any M0–M3 deliverable produce a second writer for one context, or a fact that
must be refused at commit?

- H-B4-8 needs at least one yes. H-B4-9 needs both answers to be no.
- On the second question the tariff text (row 23) is decisive. Prior-period adjustments are routine and
  contractual, so a refusal at commit would be wrong.
- On the first, the single-host scope settles it.

**Adjudication: H-B4-9**, with mining's format fields reserved so the multi-site path stays open (GATE-MULTINODE-01).

### 6.3 The FA pair: H-B4-12 (restated) against H-B4-11

They differ on when certified money first matters. H-B4-11 needs it at M0, and H-B4-12 defers it to M2–M3.

**Discriminating observable:** the per-episode entry budget.
- Certified mode with R5's granularity of 12–36k entries per book-year would take about 21.8 hours per simulated
  year (§7 Q-6).
- Certified mode is therefore an **evaluation** tier with coarse summaries in any case.

**Adjudication: H-B4-12**, with an outbox whose bytes are identical to the ones the bridge will send. Moving to
the bridge then changes no intent document (mining's outbox and bridge equivalence, R5 §D.2).

---

## 7. Decisive tests and quickies

### 7.1 Quickies run in this pass (results)

| Id | Quickie | Result |
|---|---|---|
| Q-1 | Dependency closure of 16 frankensim crates (`scripts/closure.py`, stdlib `tomllib`; optional dependencies excluded, then included) | Row 10. The leaves are clean. fs-gas 35 crates (43 with optional), fs-material 41 and fs-matdb-store 42 all carry asupersync |
| Q-2 | Census of out-of-repo paths over all 199 crates (`scripts/outofrepo.py`) | 17 crates have normal out-of-repo dependencies (fs-exec, fs-fft, fs-ledger, fs-matdb-store, fs-truss, fs-rep-voxel, fs-vskeleton, plus 10 wasm crates). 4 are optional-only and 26 dev-only. No leaf is affected |
| Q-3 | Churn per crate over 30 and 7 days, and LOC (`git rev-list --count`, `wc -l`) | Rows 9 and 13 |
| Q-4 | frankensim commits per day, Oct 20–Nov 27 | Row 8. The peak was 1,301/day on Nov 8, and the last 12 days averaged 16.5/day |
| Q-5 | asupersync bump forecast, with units | Intervals 9, 65, 109, 35, 50, 20 days; mean (0.1→0.7) = 288 d / 6 = 48 d; recent mean = 35 d. Over 30 months (913 d) that is 913/48 ≈ 19 to 913/35 ≈ 26 Cx-breaking bumps [HYP]. At ≤ 1 agent-day per bump when confined (mining's bump was one commit touching `Cargo.toml`, the stack lock, `xtask/src/int_as.rs` and `deny.toml`, commit `021a58e6`), the total is ≤ 26 agent-days. Unconfined (say 40 crates naming Cx at about 0.5 agent-day each) it is ≈ 20 agent-days **per bump**, about 400–520 in total. Confinement is worth roughly two orders of magnitude |
| Q-6 | Ceiling on the size of a certified FA episode, with units | Per-post cost t(n) = 0.118 s + 0.00107 s·n, so the total for N posts is T(N) ≈ 0.118 N + 0.000535 N² s. Setting T = 3,600 s gives N ≈ (−0.118 + √(0.0139 + 7.704)) / 0.00107 ≈ **2,486 entries**. R5's 12,000 entries/year gives T ≈ 1,416 + 77,040 s ≈ 21.8 h per simulated year. 120 months × 20 summaries = 2,400 entries takes ≈ 3,365 s. The constants come from a debug build, so the release-build constant is [OPEN] |
| Q-7 | Subprocess-per-step Fermi for H-B4-7 | A 10-year hourly episode has 87,600 steps. Under the 1-hour budget each step may cost at most 3,600/87,600 ≈ 41 ms in total. Spawning a frankensim process with pack load per step, at an assumed 50–500 ms [HYP], breaks the budget 1.2–12×. A persistent JSON-lines worker, at an assumed ~0.1–1 ms per round trip [HYP], does not. Latency is not the refuter; the absence of physics is |
| Q-8 | crates.io names (V-P API) | Row 21 |
| Q-9 | `Cargo.lock` universe census over 13 repos | Rows 4–7 and 17–19. Four universes are live: 0.5.0 (FA), 0.6.0 git (fgdb), 0.6.2 (mining, frankensearch, fastmcp, released fsqlite), and 0.7.0 (fsqlite HEAD, fsci, fnx, ftui, fnp, fp, ft, robotics). frankensim holds 0.6.2 and 0.7.0 at once |
| Q-10 | Tariff text on measurement correction (V-P PDF extracted with `pdftotext` in a scratch subdirectory) | Row 23 |

### 7.2 Tests the plan should schedule

| Id | Test | Cost | Pass / kill threshold |
|---|---|---|---|
| T-1 | **Leaf-consumption spike.** A scratch workspace on `nightly-2026-08-31` takes `fs-matdb`, `fs-thermochem`, `fs-evidence`, `fs-eproc`, `fs-voi`, `fs-robust`, `fs-sparse` and `fs-surrogate` by `git = frankensim, rev = <pin>`, `default-features = false`. Steps: `cargo metadata`, then `cargo check`, then run the leaves' own `#[test]`s under our toolchain, then make one consumer call that does `Qty` arithmetic | ≈ 0.5 agent-day plus one rch build | **Pass:** 0 asupersync package ids, check green, leaf tests green, and no `#![feature]` needed in our crate. **Kill:** if resolution fails → use the pinned constellation directory with path dependencies at the same revs. If fs-qty fails under 08-31 → file UA-FSIM-03 (the stable fallback) and keep the matdb and thermo leaves in a satellite workspace on frankensim's toolchain until it lands |
| T-2 | **INT-AS-001 at commit 1.** The main graph (fsqlite at a git rev, fsci with features off, fnx, ftui, the tripod and the leaves) shows exactly one `asupersync`, one `fsqlite` and one `fnx-classes`, with no tokio, async-std or smol in the normal graph | ≈ 0.5 agent-day (mining's `int_as.rs` pattern) | **Kill:** if fsqlite HEAD breaks the gate → use the project's own segment files for projections (KILL-FSQL; the robotics `JsonlFallbackLedger` precedent) |
| T-3 | **Pin-bump drill at month 1.** Move to the next asupersync tag, or to HEAD if no tag exists | ≤ 1 agent-day [TARGET] | **Pass:** ≤ 8 crates touched. **Kill:** more than 3 agent-days → shrink the confinement set before M2 |
| T-4 | **Upstream contribution probe** (on an owner-approved channel, §12). Tranche 1 is TSV cards for API 5L PSL2 grade minima X42–X70 (`Attributed-Numerical-Facts-Only`, the pattern the A572 card uses) and PR component cards for C₁–nC₅, N₂, CO₂ and H₂S (`constitutive-v1`). Measure time to `main` and review rounds, and ask whether a Cx-free physics leaf with an optional Component feature is acceptable | 1–2 agent-days | **Pass:** merged within ≤ 10 working days [TARGET], and the leaf contract is accepted. **Kill:** if the cards are rejected → a local sealed corpus in the same grammar, re-proposed each quarter. If the leaf contract is rejected → KILL-DONATE (§6.1) |
| T-5 | **Pack reproducibility.** Compile the project's TSV cards twice, on two hosts, with frankensim's `xtask matdb-pack` at the pin. Then `fs_matdb::…::from_bytes_verified` in our graph | ≈ 0.5 agent-day | **Pass:** identical BLAKE3 and verified decode. **Kill:** a mismatch → pin the xtask binary by hash and record it in the stack lock |
| T-6 | **INT-FA-PL-001.** FA-ACC-01 to 13 adapted with money-only legs. A FERC Part 201 chart imported as a file. A scale probe at 10³, 10⁴ and 10⁵ entries | 2–3 agent-days, at M2 | **Pass:** all ACC rows pass, and p99 per post ≤ 2 s at 10⁴ entries [TARGET]. **Kill tiers:** chart import refused → a management chart with the FERC account as a mapped dimension. Scale fails → certified episodes ≤ 2,500 entries (Q-6) until FD-FA-16 lands |
| T-7 | **Vintage test for conservation at close.** A synthetic system with a 9-month PPA sequence. Measurements commit unconditionally. A period-close claim with residual L&U outside the tariff band is refused and opens a case. A re-close after a PPA writes vintage v2 and never mutates v1 | 1 agent-day | **Kill:** if any path lets an agent action change L&U to make a period balance, the authority model is wrong (see pre-mortem item 7) |
| T-8 | **GATE-VERBS-01.** Every registry verb has a handler, input and output schemas, refusal codes and a robot-docs example. The MCP tool list and the TUI command palette are subsets of the registry. A verb that exists only as a name fails | 0.5 agent-day, then CI | **Kill:** none. It is a standing gate |
| T-9 | **GATE-GYM-SHARE-01.** When a sibling (refining first) has gym code, both projects run each other's golden episode, scorecard and seal fixtures | 1 agent-day per sibling | **Pass:** the shared crate is extracted. **Fail:** stay local and record the semantic disagreements |
| T-10 | **Canary lane.** A nightly build of the leaves and fsqlite at sibling HEADs, by path | CI time only | Reports drift distance (commits and changed public items). Never gates a merge |

---

## 8. Design consequences for the plan

**D-1 [DESIGN] Foundation ledger (`franken-stack.lock`, robotics schema plus `receipt`).** Reason: each row
records a posture, a pin, a confinement set, a gate and a fallback, which keeps every foundation reversible (E030,
R2 §6.5).

| Row | Foundation | Posture | Pin | Confined to | Gate | Fallback |
|---|---|---|---|---|---|---|
| FD-AS-00 | asupersync | consume (crates.io) | `=0.7.0` + lock checksum | ≤ 8 crates: `fpline-runtime`, `fpline-ledger`, `fpline-object`, `fpline-projection`, `fpline-service`, `fpline-lab`, `fpline-tui`, `fpline-cli` | INT-AS-001, GATE-PIN-BUMP | none needed; bumps follow T-3 |
| FD-FSIM-00 | frankensim leaves | consume (git rev), features off | frankensim rev | `fpline-materials`, `fpline-thermo`, `fpline-evidence`, `fpline-numerics` | GATE-FSIM-LEAF-01 (T-1 at every bump), GATE-FSIM-DRIFT (monthly) | KILL-LEAF: pinned constellation path → satellite workspace |
| FD-FSIM-01 | frankensim `xtask matdb-pack` | subprocess tool (offline) | same rev, binary hash | `xtask` of this project | T-5 | none; it is the only valid compiler (R1 §B.1) |
| FD-FSIM-02 | frankensim binary (heavy FEM such as buried-pipe heat or dent FE) | subprocess (persistent worker) | same rev | `fpline-simworker` | RULE 1.1 budgets per job | defer the capability |
| FD-FSIM-03 | frankensim above `fs-exec` | path in satellite workspace `fpline-simbridge` | pinned constellation directory | that workspace only | GATE-FSIM-RECONV (mining's four conditions) | KILL-3-style permanent deferral |
| FD-FSQL-00 | fsqlite | consume (git rev at or after `2fd94f0f7`) | rev | `fpline-projection` | T-2 | KILL-FSQL: own segment files |
| FD-FSCI-00 / FD-FNX-00 | frankenscipy / franken_networkx | consume, asupersync features off | crates.io or rev | numerics and optimisation crates | fixed solver portfolio per episode (R2 §3); sort fnx HashMap output | none needed |
| FD-FTUI-00 | frankentui | consume, 0.11.x | rev | `fpline-tui` | snapshot tests | CLI only |
| FD-TRIPOD-00 | franken-kernel / evidence / decision | consume (serde only) | 0.7.0 | `fpline-decide` | schema golden tests | schema-compatible copies (mining §27.5) |
| FD-FMCP-00 | fastmcp_rust | consume **in satellite workspace** `fpline-mcp` | `=0.14.0` (asupersync 0.6.2) | that workspace | INT-AS-001 run per workspace | KILL-MCP: hand-written stdio JSON-RPC |
| FD-FSEARCH-00 | frankensearch | subprocess (`fsfs`), lexical or fast tier only for replay | crates.io 0.8.0 | `fpline-retrieve` | no wall-clock tier in replayed paths (R2 §3) | fsqlite FTS5 |
| FD-FGDB-00 | frankengraphdb | not used | — | — | — | fsqlite plus in-memory fnx (mining KILL-2) |
| FD-FA-00 | franken_accounting | subprocess (`fad` + `fa --json`) and outbox | FA rev | `fpline-fa-bridge` | INT-FA-PL-001 (T-6) | outbox only; certified mode off |

**D-2 [DESIGN] The one-Cx rule, stated in five clauses.** Reason: the suite has three Cx types (R2 §6.3), and Q-5
shows that confinement is the variable that drives bump cost.
1. There is one `asupersync` package id per Cargo workspace, checked by INT-AS-001 in CI.
2. `asupersync::Cx` appears only in the FD-AS-00 crates.
3. Kernels and engines take an explicit `now`, explicit seeds and a `Checkpoint` trait or `FnMut() -> bool`. No
   Cx of any type appears in their public signatures. An `xtask check-cx` lint enforces this.
4. `fs_exec::Cx` appears only in `fpline-simbridge`.
5. `franken_kernel::Cx` is never used. The tripod supplies IDs and decision rows only.

**D-3 [DESIGN] Satellite workspaces for other universes.** These are `fpline-mcp` (0.6.2), `fpline-fa-conformance`
(embedded FA 0.5.0, used only for FA-ACC-style tests, as R5 §D.8 suggests) and `fpline-simbridge` (frankensim on its
toolchain). Each is a separate Cargo workspace. A satellite links only the Cx-free crates of the main workspace
(`fpline-registry`, `fpline-envelope`, `fpline-formats`). Satellites talk to the main graph through the robot
envelope over a process boundary. Reason: this is the only way to use a sibling from another universe without
breaking clause 1.

**D-4 [DESIGN] Bump policy for frankensim leaves.**
- Bump monthly, or on need, whichever comes first.
- Each bump re-runs T-1, including the leaves' own tests under our toolchain, because frankensim certifies its
  determinism under `nightly-2026-07-06` and that certificate does not carry over to another toolchain.
- Each bump also re-runs the project's golden receipts.
- Reason: rows 9 and 15.

**D-5 [DESIGN] The materials and fluids corpus.**
- Layout: `data/matdb/fpline-v1/<named-material-condition>/{manifest.tsv, properties.tsv | constitutive.tsv |
  interface.tsv}`, in frankensim's grammar exactly (R1 §B.3, §B.8).
- Packs are compiled by FD-FSIM-01 and verified in our graph by `from_bytes_verified`.
- Redistributable cards go upstream to `data/matdb/seed-v1`. Operator or proprietary cards stay local and sealed.
- A file that claims a frankensim schema id but is not produced by frankensim's compiler is forbidden (the lesson
  of E024).
- [TARGET] Tranche 1 by M1: ≥ 8 API 5L grade-minimum packs and ≥ 9 natural-gas component PR cards. By M2: ≥ 40
  cards in total, covering coatings (FBE, 3LPE), anodes (Mg, Zn, Al-Zn-In), ≥ 5 soil and backfill classes, and
  ≥ 10 crude and product fluid cards.
- Roughness is an authored per-segment input or an interface claim, never a material property (R1 §F.9).

**D-6 [DESIGN] Donating laws back, under a "leaf contract".**
- The contract:
  - no non-optional `fs-exec` dependency;
  - no default features;
  - no out-of-repo normal dependencies;
  - a CONTRACT.md with frankensim's ten sections;
  - `[package.metadata.frankensim] layer`;
  - an optional `component` feature that wires the leaf into `fs-ports`.
- Incubate in this project (for example `fpline-eos` for GERG-2008 and AGA-8 DETAIL, `fpline-hydro` for the
  steady nodal Newton and the implicit network transient, `fpline-integrity` for B31G and RSTRENG as
  `StandardConformance` law cards, never Validated).
- Donate each one when it reaches frankensim maturity L2 and passes its oracle, for example the NIST AGA8 code as
  the GERG oracle (row 24).
- Reason: frankensim gains executable pipeline physics that its agents can compose, and this project consumes the
  same bytes back by rev.
- [TARGET] At least one law upstream by M3.

**D-7 [DESIGN] `fpline-units`.**
- Exact customary conversions: ft, in, mi, psi, bbl = 42 US gal, Mcf, Dth = 1 MMBtu, °F.
- **Base conditions are part of the quantity kind** (contract base pressure and temperature differ by tariff), so
  Mcf at 14.73 psia and 60 °F is a different kind from Mcf at 14.696 psia.
- Values become SI only at the frankensim boundary.
- Reason: fs-qty parses SI only (R1 §C.1), and FA has no such units (row 17).
- Upstream asks: UA-FSIM-04 (customary parsing in fs-qty, optional) and FA F-1.

**D-8 [DESIGN] The authority core.**
- One hash-chained append-only log with one writer per context (FMT-LEDGER-1, with `(cell, epoch, seq,
  prev_hash)` reserved). A CAS with root-last publication (FMT-CAS-1). Rebuildable projections (fsqlite git rev).
- Protocol automata as TOML with Petri token conservation (mining A1).
- Durable obligations: OB-NOM (a nomination confirmed or rejected by its NAESB cycle deadline); OB-PPA (a
  prior-period adjustment adopted or disputed within 6 + 3 months); OB-CLOSE; OB-FILING; OB-EFFECT (prepared, then
  human authority, then reconciled actuals); OB-POST.
- No leases, fencing, SyncCert or version vectors until GATE-MULTINODE-01, which is "a deliverable needs a second
  writer node for one context".
- Reason: H-B4-9 and §6.2.

**D-9 [DESIGN] Conservation at close, with vintages.**
- Facts commit unconditionally with their knowledge state (measured, estimated or allocated, E005).
- A **period-close claim** asserts the identity receipts − deliveries − fuel − L&U − Δlinepack − Δstorage = 0 in
  volume, energy and moles (E008). The L&U term has to lie in the band set by the tariff's Statement of Rates.
- A close outside the band is refused (an exit code) and opens a reconciliation case. A later PPA creates vintage
  v(k+1) and never mutates v(k).
- No agent action may change L&U to close a period.
- Plant state per step is episode-local: it lives in the episode's CAS bundle and never enters the log.
- Reason: row 23, T-7.

**D-10 [DESIGN] FA in three tiers, the mining template restated.**
- M1: an intent outbox (FMT-OUTBOX-1) with the idempotency grammar `fpline1:<book>:<slot_kind>:<entity>:<system|zone|contract-class>:<period>:g<gen>`.
  It holds money-only legs, and quantities go in Workpaper rows.
- M1: a shadow executor that implements only a subset of FA's intents, for gym rewards. It is never presented as
  authoritative.
- M2–M3: `fpline-fa-bridge` behind INT-FA-PL-001 (T-6). Certified episodes stay ≤ 2,500 FA entries [TARGET] until
  FD-FA-16 lands.
- Differential conformance between the shadow executor and FA runs on sampled episodes.
- Reason: H-B4-12 and Q-6.

**D-11 [DESIGN] Verb registry.**
- `registries/verbs.toml` (data) generates three things: the CLI parser, the MCP tool manifest (consumed by
  `fpline-mcp`) and the TUI command palette.
- GATE-VERBS-01 (T-8) applies.
- A verb that cannot run returns a typed refusal (the shape of the robotics `FROB-REF-790`). It never returns a
  stub success.
- Reason: H-B4-14 and mining B7 H-P2-3.

**D-12 [DESIGN] Gym contract.**
- A local crate `fpline-gym-contract`: Cx-free and std-only, with durable formats written by hand (mining's
  FMT discipline).
- Schema ids are namespaced `franken.gym.<object>.v0`, and golden fixtures sit under `fixtures/gym/`.
- Extract it into the suite only through GATE-GYM-SHARE-01 (T-9).
- Reason: H-B4-15. This keeps extraction open without coupling versions today.

**D-13 [DESIGN] Naming.**
- Prefix `fpline-`. Binaries `fpline` (robot CLI), `fplined` (daemon), `fpline-mcp` and `fpline-tui`. Magic
  `FPLN`. Refusal prefix `FPLN-REF-*`.
- Before any crate is published, GATE-NAME-01 checks: an exact crates.io lookup, a search for neighbours at edit
  distance 1, `command -v`, and Homebrew.
- E040's `fpipe-fa-bridge` and R5's `fpipe1:` grammar are renamed before any code exists.
- Reason: row 21 and H-B4-16.

**D-14 [DESIGN] Canary lane** (T-10), which reports and never gates. Reason: it gives early warning of upstream
moves without the reproducibility cost of H-B4-3.

**D-15 [DESIGN] Gates, kills and upstream asks to reserve.**
- Gates: INT-AS-001, GATE-PIN-BUMP, GATE-FSIM-LEAF-01, GATE-FSIM-DRIFT, GATE-FSIM-RECONV, GATE-UPSTREAM-01 (T-4),
  GATE-PACK-01 (T-5), INT-FA-PL-001, GATE-CLOSE-01 (T-7), GATE-VERBS-01, GATE-GYM-SHARE-01, GATE-MULTINODE-01,
  GATE-NAME-01.
- Kills: KILL-LEAF, KILL-DONATE, KILL-FSQL, KILL-MCP, KILL-FA-SCALE.
- Upstream asks:
  - UA-FSIM-01: accept the pipeline TSV tranches;
  - UA-FSIM-02: keep fs-matdb and fs-thermochem asupersync-free, with no default features and no out-of-repo
    normal dependencies (the leaf contract);
  - UA-FSIM-03: the stable fs-qty fallback;
  - UA-FSIM-04: customary unit parsing;
  - UA-FSIM-05: a mixture-pair card form for k_ij (R1 §B.8);
  - UA-FSQL-01: publish an fsqlite release in the 0.7.0 universe;
  - UA-FMCP-01: fastmcp on 0.7.0;
  - UA-FSEARCH-01: frankensearch on 0.7.0;
  - FA F-1 to F-15 (E042) and FD-FA-16 (cost of O(n) per post).
- Formats: FMT-LEDGER-1, FMT-CAS-1, FMT-OUTBOX-1, FMT-EPISODE-1, FMT-ENV-1.

---

## 9. Pre-mortem: "It is 2029 and franken_pipelines stranded on its substrate. Why?"

1. **Cx leaked.** Agents threaded `asupersync::Cx` into kernels "for cancellation", and by 0.11 each bump took two
   weeks, so the project froze on 0.9.
   *Warning signs:* `check-cx` exceptions, more than 8 crates naming asupersync, and T-3 drills taking longer each
   time.
2. **A nightly regression in `generic_const_exprs`** broke fs-qty on the next toolchain the suite adopted.
   *Warning signs:* fs-qty warnings or an internal compiler error in the canary, and UA-FSIM-03 still open.
3. **Upstream captured the donated crates.** frankensim agents rewrote the donated hydraulics onto `fs-exec`, and
   the project forked its own code to keep consuming it by rev.
   *Warning signs:* review comments asking for `fs_exec::Cx`, or a non-optional `fs-exec` appearing in a donated
   crate at a bump, which fails T-1.
4. **Fake compatibility.** A convenience JSON "matdb" export appeared, as in mining (E024), and the two corpora
   diverged.
   *Warning sign:* any file carrying `frankensim.matdb-*` that frankensim's compiler did not produce.
5. **The shadow ledger became a GL.** It grew volumetric books and group depreciation because FA lacked them.
   *Warning signs:* shadow operations with no FA intent kind, and differential-conformance gaps waived.
6. **Bedrock over-build.** SyncCert, fencing and residency planners were built for a single-host gym.
   *Warning sign:* beads for sync before GATE-MULTINODE-01 exists.
7. **LAUF plugging.** Conservation was enforced at commit, agents learned to set L&U to balance, and real meter
   bias hid in the band (E069).
   *Warning signs:* L&U residuals clustering at the band edge, and "adjust to balance" actions in agent logs.
8. **Two universes in one graph.** Someone linked fastmcp into the main workspace "for convenience".
   *Warning sign:* INT-AS-001 failing, then an exception being requested.
9. **Name parity without objects.** Registry verbs shipped with handlers that return success stubs (mining B7).
   *Warning sign:* verbs whose golden example is a refusal with no plan bead attached.
10. **A premature shared gym crate.** It was co-owned with refining before either project had code, and every
    schema change in refining broke our fixtures.
    *Warning sign:* the shared crate's version pins diverging across consumers.
11. **The FA quadratic.** Certified episodes grew past 2,500 entries and evaluation runs blew RULE 1.1 budgets.
    *Warning signs:* per-post time rising with book size, and FD-FA-16 still open.
12. **The churn burst returned.** frankensim went back to more than 500 commits a day on the leaves, and the
    monthly drift gate failed every time.
    *Warning sign:* T-10 drift distance on the leaves exceeding 20 commits a week.
13. **fsqlite HEAD regressed** while the projections depended on unreleased features.
    *Warning signs:* projection rebuilds failing, and KILL-FSQL invoked late.
14. **The wrong binary.** Users or agents installed the unrelated `fpipe`. This is avoided by D-13 as long as the
    `fpipe-` prose in R5 and E040 is renamed before beads are written.

---

## 10. Anomaly register (ΔE; quarantined, not patched into a hypothesis)

| Id | Anomaly | Why it fits no hypothesis | What would resolve it |
|---|---|---|---|
| ΔE-1 | frankensim churn fell from about 1,000 commits/day (Oct 28–Nov 9) to about 16/day (Nov 16–27) | Every posture assumed E026's "hundreds a day". The fall makes rev pins cheap, but it also means the absorption rate seen for mining belongs to a regime that has ended | Measure T-4 in the current regime |
| ΔE-2 | The worked example moved to 0.6.2 today, while the rest of the suite and R2 point to 0.7.0 | The suite is diverging, not converging, so siblings built "the same way" end up in different universes | Owner-level sibling priorities (§12) |
| ΔE-3 | One version string, `fsqlite 0.5.1`, names two universes (the crates.io release on 0.6.2, HEAD on 0.7.0) | Semver-based reasoning about universes in every input (R2, MOR_CASE) is unsound | Pin by rev and lock checksum everywhere (D-1) |
| ΔE-4 | Robotics records frankensim's toolchain as `nightly-2026-07-06` but compiles it under `nightly-2026-08-31` | It suggests mining's "fs-qty: Don't (nightly)" is stale, but no build has been observed here | T-1 |
| ΔE-5 | frankensim itself holds two asupersync ids in its lock | The suite's largest consumer of the one-Cx rule does not meet it. This is transient (fsqlite moved today), but it shows the rule is not enforced at the source | The next frankensim lock regeneration |
| ΔE-6 | No `fmine-*` crate links asupersync directly even after the bump | "asupersync named everywhere, linked nowhere" (R2 §6.5) persists. The worked example has not yet tested the region-tree design on the runtime | A month-1 gate in this plan: the first asupersync-linked crate compiles under INT-AS-001 |
| ΔE-7 | LAUF is a named, priced residual in tariffs | Mining's "refuse, never plug" has no analogue for a residual that is lawful by contract | D-9 restates it. Other PQ-2 and PQ-5 passes may refine it |
| ΔE-8 | The license rider covers lift, consume and subprocess equally, including "executing… evaluation harness" | It is orthogonal to every posture. No hypothesis can reduce it | The owner's decision (§12) |

---

## 11. Verdict register

| H | Short claim | State | Decisive evidence | Plan implication |
|---|---|---|---|---|
| H-B4-1 | asupersync `=0.7.0`, one id, Cx confined | **survives (restated)** | 0.7.0 is on crates.io (row 1); every in-graph need resolves to 0.7.0 or is asupersync-free (rows 4, 10, 19); bump forecast (Q-5) | FD-AS-00 from crates.io; ≤ 8 Cx crates; INT-AS-001; T-3 |
| H-B4-2 | The 0.6.2 universe | **refuted** | frankensim above `fs-exec` floats at 0.7.0 or later and can never join a 0.6.2 graph (row 11) | None; it stays mining's choice |
| H-B4-3 | Follow sibling HEADs by path | **downgraded** | frankensim's own path lock is stale and holds two ids (row 7); shared checkouts move (rows 2, 8) | Canary lane D-14; T-1 fallback as a pinned constellation directory |
| H-B4-4 | Lift-only frankensim | **downgraded** | 88.6k–202.6k lines (row 13); the return path is cut (row 16) | Lift only small Cx-coupled pieces, with drift gate |
| H-B4-5 | Leaves by rev, incubate and donate, heavy physics out of process | **survives (leading; T-1 and T-4 pending)** | Clean closures (row 10); low churn (row 9); no out-of-repo paths (row 11); robotics resolves fs-qty under 08-31 (row 6) | FD-FSIM-00/01/02; D-5 and D-6; KILL-LEAF and KILL-DONATE |
| H-B4-6 | franken_pipelines inside frankensim (third alternative) | **refuted** | No non-physics layer of any sibling lives in frankensim; RULE 1.1; compose-only; the kitchen consumer was kept out of process (R1 §E.5.3) | Generic physics and data go upstream through H-B4-5's donation arm only |
| H-B4-7 | Thin orchestration over subprocess tools (third alternative) | **refuted** | The physics does not exist as any CLI verb (E015, E020, E025; R1 §A.5) | Subprocess only for FA, search and heavy FEM |
| H-B4-8 | Full Bedrock now, conservation at commit | **refuted ("full, now")** | No M0–M3 second writer; tariff PPA windows of 6 + 3 months (row 23) | GATE-MULTINODE-01; format fields reserved |
| H-B4-9 | Single-writer log, CAS and projections; conservation at close with vintages | **survives** | PO-BED-1/3/5/9/10 met on one node; §6.2 | D-8, D-9; T-7 |
| H-B4-10 | No persistent authority; the episode log only (third alternative) | **refuted** | Public-data vintages and leaderboard commitments outlive episodes (E044, E031) | Episode plant state kept out of the log (D-9) |
| H-B4-11 | FA bridge from M0 | **downgraded** | FA has 13 units and is RED (row 17, E036); about 2,500-entry ceiling (Q-6) | Bridge at M2–M3 behind INT-FA-PL-001 |
| H-B4-12 | Shadow ledger first, bridge later | **survives (restated: money-only, FA-intent subset, executes the outbox)** | Consumer-owned estimates post as amounts (R5 §D.1); volumes in Prover and Linepack (E008) | D-10; differential conformance |
| H-B4-13 | Wait for FA | **refuted** | Money legs need no volumetric units | Outbox at M1 |
| H-B4-14 | One verb registry for CLI, MCP and TUI | **survives (restated)** | FA, mining and robotics registries; mining B7 H-P2-3; fastmcp `=0.6.2` (row 18) | D-11, GATE-VERBS-01; MCP in satellite workspace D-3 |
| H-B4-15 | Shared `franken-gym-contract` crate now | **refuted ("now")** | No second implementation; refining R4:692 | D-12 local first; GATE-GYM-SHARE-01 |
| H-B4-16 | `fpipe-` prefix and `fpipe` binary | **refuted** | `fpipe` and `fpl` are taken on crates.io, and `fpipe` is that crate's binary (row 21) | D-13 `fpline-`; GATE-NAME-01 |

Tally (16 hypotheses):
- **5 survive:** H-B4-1, 5, 9, 12 and 14. H-B4-1, 12 and 14 survive only in restated form.
- **3 downgraded:** H-B4-3, 4 and 11.
- **8 refuted:** H-B4-2, 6, 7, 8, 10, 13, 15 and 16. H-B4-8 and H-B4-15 are refuted in their "now" forms.

All three third alternatives are refuted: the two forced ones (H-B4-6 and H-B4-7) and H-B4-10.

---

## 12. Open questions for the owner

1. **License rider.** How does the rider apply to an AI-agent gym and its evaluation use? This pass found it
   independent of posture (row 25, ΔE-8). No substrate choice changes the answer.
2. **Commit rights in frankensim.** May franken_pipelines agents commit cards and donated leaf crates directly to
   frankensim? Or must they file asks in frankensim's own tracker for its agents to land? Who reviews donations
   against the leaf contract (D-6)? T-4 cannot run until this is decided.
3. **Cross-sibling priorities.** Should the owner ask fsqlite to publish a 0.7.0-universe release (UA-FSQL-01),
   fastmcp and frankensearch to move to 0.7.0, and FA to put F-1, F-3 and FD-FA-16 first? Each would retire one
   satellite workspace or one kill tier.
4. **Divergence of the worked example.** Is mining's 0.6.2 choice intended to last (ΔE-2)? If the suite is meant
   to converge on 0.7.0, the owner may want to say so, so that siblings stop picking universes one at a time.
5. **Name.** `fpline` is this pass's recommendation on the evidence of collisions (D-13). Branding is the owner's
   to override, within GATE-NAME-01.
6. **Proprietary data.** Will operator or mill data ever enter? This decides whether the local sealed corpus
   (D-5) carries anything beyond what cannot be redistributed.
