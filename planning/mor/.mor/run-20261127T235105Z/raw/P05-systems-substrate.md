RESULT_STATUS: MATERIAL_INCREMENT

# P05 — Systems / dependency analysis of the substrate (PQ-7)

Run `20261127T235105Z`. Assignment `P05-systems-substrate`. Operator: systems and dependency analysis, with
targeted verification against the primary repositories. Read-only: no cargo command was run, no repository file
was modified. Scratch script: `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/mor_repro/P05-systems-substrate/closure.py`.

## WHAT I CHECKED

Digests read: MOR_CASE.md (all of it); R1 TL;DR, §A, §C, §E, §F; R2 §0–§8 and §11; R5 §C–§D.

Primary checks. Paths are under `/Users/jemanuel/projects/`. All were made on 2026-11-27.

1. **HEADs** (`git rev-parse`, `git log -1`):
   - asupersync `9c64d5d890`; frankensim `3da30373cc`; frankensqlite `9433883bb3`; frankenscipy `f2545c6b0f`;
   - franken_networkx `16d42659c9`; frankentui `50f141494b`; franken_accounting `b91345bc59`;
   - franken_mining `ac1f7c0646`; franken_robotics `4ae4b6ee4b`.
   - frankensim is 2 commits past R1's snapshot `fa79f7eb05`.
2. **Dependency closures.** `closure.py` walks normal, non-dev path dependencies under default features, including
   target-specific tables, starting from each crate's `Cargo.toml`. Run with `python3 -I closure.py <crate_dir>`.
   Crates covered:
   - fs-matdb, fs-thermochem, fs-evidence, fs-eproc, fs-voi, fs-robust, fs-sparse, fs-surrogate, fs-rand;
   - fs-gas, fs-airflow, fs-time, fs-la, fs-exec, fs-ports, fs-system, fs-material, fs-matdb-store, fs-cli;
   - frankensim `xtask`.

   I also read `crates/fs-exec/Cargo.toml` in full, where the `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`
   asupersync path dependency lives.
3. **Nightly features in the leaf closures**: `rg '#!\[feature'`. The only hit is
   `frankensim/crates/fs-qty/src/lib.rs:20`, `#![feature(generic_const_exprs)]`.
4. **Toolchains** (`rust-toolchain.toml`): frankensim, robotics, mining, FA, fsqlite, fsci, fnx and ftui.
5. **asupersync in each sibling.** The `Cargo.toml` declaration and the `Cargo.lock` package entry for 15 repositories.
6. **What crates.io 0.7.0 actually is.**
   `~/.cargo/registry/src/index.crates.io-*/asupersync-0.7.0/.cargo_vcs_info.json` gives sha1 `d6364ac476b5…`. The
   0.6.2 package gives `a5d23e8dd…`.
7. **asupersync history.** Tag dates; `git rev-list --count v0.7.0..HEAD` (197); `CHANGELOG.md:246-272`; the position
   of robotics' pinned rev `d07d888` (141 commits after the tag).
8. **The crates.io sparse index** (`https://index.crates.io/…`, generic User-Agent, no project details).
   - Latest versions and their asupersync requirements for asupersync, franken-kernel, fsqlite, fsci-integrate,
     fsci-sparse, fnx-classes, fnx-algorithms, ftui and ftui-runtime.
   - The names `fpipe`, `fpiped`, `fpipe-core`, `fpipe-cli`, `fpipes`, `fpipeline`, `fpline` and `fpl`.
   - The crates.io search API with `q=fpipe`.
9. **frankensim governance files.**
   - `Cargo.toml` (`[patch.crates-io]`, members);
   - `constellation.lock` (parsed);
   - `Cargo.lock` (which packages pull asupersync 0.6.2);
   - `xtask/Cargo.toml` and `xtask/src/matdb_pack.rs:80-125` (compiler IDs, semantics version, manifest versions);
   - `docs/FRANKENTEXTILES_INTEGRATION.md:1-60`;
   - the count of `data/matdb/seed-v1` entries carrying the `-mining` suffix;
   - `crates/fs-thermochem/CONTRACT.md:2545-2575` (determinism class);
   - `crates/fs-qty/CONTRACT.md:220-226`.
10. **Churn.**
    - frankensim commits per day from 2026-10-20 (`git log --format=%cd | uniq -c`);
    - per-crate commit counts since 11-13 and since 10-28 for the leaf closure and fs-gas;
    - `git diff --stat` of the leaf closure since robotics' pin `08e9195c` and since mining's pin `20463525d`;
    - 7- and 14-day commit counts for seven foundation repositories.
11. **franken_mining.** `Cargo.toml`, `Cargo.lock`, `franken-stack.lock`, `git status --short` on those files,
    `git show HEAD:` of the lock and the manifest, `crates/fmine-materials/src/corpus.rs:14-374`, and the count of
    `publish = false` crates.
12. **franken_robotics.**
    - `Cargo.toml`, `rust-toolchain.toml`, `franken-stack.lock` rows FD-FSIM, FD-ASUP and FD-FSQL;
    - `DEPENDENCY_ADMISSION.md`;
    - commit `ca1a7f2b`: its message, its `rust-toolchain.toml` and its `crates/frob-core/Cargo.toml`.
13. **franken_accounting.** `Cargo.toml:60-72,136-145`, `registries/units.toml` (13 rows), the robot-mode lines of
    `registries/verbs.toml`, and the README status line. For frankengraphdb, its asupersync declarations.
14. **franken_chemistry.** `planning/PLAN_SPINE.md` (toolchain and one-package-id rule, worker airlock).
15. **The license.** `frankensim/LICENSE:1-50`, and the SHA-256 of `LICENSE` in 8 repositories.
16. **Sizes.** Source LOC for the leaf-closure crates and for the matdb compiler.

## CANDIDATE CLAIMS

### P05-C1 — observation: the leaf closures are real, but every leaf except three carries a nightly feature

- **Statement.** The verified closures are below. Default features apply, target tables are included, and the
  root crate is counted. No closure contains a crates.io crate, asupersync or fsqlite.

  | Crate | Closure |
  |---|---|
  | fs-matdb | 7: fs-blake3, fs-evidence, fs-ivl, fs-math, fs-obs, fs-qty, itself |
  | fs-thermochem | 8: the fs-matdb set plus itself, because fs-thermochem depends on fs-matdb |
  | fs-evidence | 4 |
  | fs-voi | 6 |
  | fs-robust | 5 |
  | fs-eproc | 2 |
  | fs-sparse | 1 |
  | fs-surrogate | 1 |

  Every closure above except fs-eproc, fs-sparse and fs-surrogate contains `fs-qty`, which declares
  `#![feature(generic_const_exprs)]` (`fs-qty/src/lib.rs:20`).

  Not leaves:
  - `fs-matdb-store`, the ingest-and-seal vault R1 names in the extension path: 48 nodes, including fsqlite (by
    `../../../frankensqlite` path), asupersync and fs-material;
  - `fs-la`: 16 nodes, with asupersync;
  - `fs-gas`: 40; `fs-airflow`: 76; `fs-time`: 37; `fs-material`: 46. All of them contain asupersync.
- **Scope.** frankensim HEAD `3da30373cc`, 2026-11-27. Only normal dependencies under default features. Enabling
  optional features changes the result: `fs-surrogate` has an optional `../../../asupersync`, and `fs-sparse` has
  optional `../../../franken_networkx` and `../../../franken_numpy` paths.
- **Evidence.** E017, E018 and E023 are confirmed for the asupersync-free claim. NEW EVIDENCE: `closure.py` output;
  `fs-exec/Cargo.toml` target table; `fs-qty/src/lib.rs:20`; `fs-matdb-store/Cargo.toml`, which has `fsqlite = { path = "../../../frankensqlite/crates/fsqlite" }`.
- **Inference.** Direct consumption has no one-Cx problem. It does have a toolchain problem: the leaf closure
  compiles only on a nightly that still accepts `generic_const_exprs`. Sealing packs through `fs-matdb-store` is
  not a leaf operation.
- **Assumptions.** The script ignores `[dev-dependencies]` and build-dependencies; none are present in the leaf
  manifests. Feature expansion is simplified, which is adequate here because the leaves have empty `default` lists.
- **Alternative/defeater check.** Could a leaf pull asupersync another way, for example through
  `[workspace.dependencies]`? The leaf manifests use only `path =` entries; `version.workspace` is used only for
  package metadata. My first script run missed target tables and wrongly showed fs-exec as asupersync-free. The
  corrected run catches it. NONE_IDENTIFIED for the leaves after that correction.
- **Reversal condition.** A frankensim commit adds a non-path or asupersync dependency to any leaf. Re-run the
  script at each pin bump.
- **Materiality.** High. It decides which frankensim crates can sit in the main graph.
- **Uncertainty.** Low for the graph. The nightly compile status is covered in C6.

### P05-C2 — deductive: anything above `fs-exec` cannot join a 0.7.0 main graph without breaking one-Cx or reproducibility

- **Statement.** `fs-exec` declares `asupersync = { path = "../../../asupersync" }` for every non-wasm target. Every
  frankensim crate whose closure reaches fs-exec gets its asupersync from that out-of-repo path. That includes
  fs-la, fs-time, fs-gas, fs-airflow, fs-material, fs-ports, fs-system and fs-cli. A consumer has three choices, and
  all three fail:
  1. Take the crate as a **git** dependency. The path then points outside the checkout and does not resolve.
  2. Take it as a **path** dependency on the shared checkout. That brings in a path-sourced asupersync, which is
     asupersync HEAD: 197 commits past v0.7.0, still labelled 0.7.0. It is a second package id next to the
     registry 0.7.0 that fsqlite, fsci and ftui request.
  3. Unify the two with `[patch.crates-io] asupersync = { path = "../asupersync" }`, as frankensim and robotics do.
     The whole graph then floats on a working tree that other agents move every day (216 commits in the 7 days to
     11-27).

  So the posture for these crates is forced by the graph to one of three: worker or subprocess, pattern, or a lift of
  small files. It is not a matter of taste or of maturity.
- **Scope.** Main `franken_pipelines` workspace on asupersync 0.7.0, now and until frankensim publishes its crates
  or stops using out-of-repo paths (mining's FD-FSIM-06 ask).
- **Evidence.**
  - E023, E030 and E035 (R1 §E.6 reached the same posture on maturity grounds; R2 §6.3 on mining's RECONV reasons).
  - NEW EVIDENCE: `frankensim/crates/fs-exec/Cargo.toml` (target table); `frankensim/Cargo.toml:200-201`;
    `franken_robotics/Cargo.toml` `[patch.crates-io] asupersync = { path = "../asupersync" }`;
    `git -C asupersync rev-list --count v0.7.0..HEAD` = 197; 216 asupersync commits in the 7 days to 11-27.
- **Inference.** Cargo semantics. A path dependency inside a git dependency resolves relative to the checkout.
  Registry and path sources are distinct package ids unless patched.
- **Assumptions.** Standard Cargo behaviour. Not tested here, because builds are forbidden.
- **Alternative/defeater check.** A dedicated, pinned constellation snapshot, meaning frankensim plus asupersync
  cloned at fixed revs into `$BUILD_SSD`, would make option 2 reproducible. It would still put pipelines on an
  untagged asupersync rev that its registry-sourced siblings never tested. That is a worker workspace in all but
  name. It does not defeat the claim; it is the worker option.
- **Reversal condition.** fs-exec makes asupersync optional or registry-sourced at the suite pin, or frankensim
  passes a RECONV-style gate (E014).
- **Materiality.** High. It fixes the crate-map boundary between the main graph and the worker.
- **Uncertainty.** Medium-low. The Cargo resolution behaviour is standard, but no spike has been run.

### P05-C3 — observation: "0.7.0" is a semver label, not a code identity

The plan's lock must pin the source kind and the full rev.

- **Statement.** Within the suite today, at least three distinct asupersync source states all carry the label
  `0.7.0`:
  - crates.io 0.7.0, which is `d6364ac476b5…` (from `.cargo_vcs_info.json`) and equals tag v0.7.0;
  - robotics' lock pin "=0.7.0" @ `d07d888`, which is 141 commits after the tag and reached through a path patch;
  - local HEAD `9c64d5d890`, 197 commits after the tag. The `[Unreleased]` changelog already lists "Added" and
    "Transaction Semantics" sections (`CHANGELOG.md:111-157`).

  The same holds for fsqlite. Its HEAD crate label is still `0.5.1` (`crates/fsqlite/Cargo.toml:3`) while it depends
  on asupersync 0.7.0 (`Cargo.toml:216`). The crates.io fsqlite 0.5.1 requires `asupersync ^0.6.2` (sparse index).
  A lock row that says only "fsqlite =0.5.1" is therefore ambiguous between two Cx universes.
- **Scope.** Suite state on 2026-11-27.
- **Evidence.**
  - E027 refines this. Its "0.7.0 universe" is a semver-compatibility class.
  - NEW EVIDENCE: the paths above; `franken_robotics/franken-stack.lock` FD-ASUP row; sparse-index entry for
    fsqlite 0.5.1 with deps `asupersync ^0.6.2`.
- **Inference.** Reproducibility and the one-package-id check need source kind + 40-hex rev + Cargo.lock checksum.
  A version string is not enough.
- **Alternative/defeater check.** Would a semver pin `=0.7.0` from crates.io alone be enough? Yes for asupersync,
  because crates.io holds exactly one 0.7.0. It is not enough for git-sourced siblings such as fsqlite HEAD, whose
  label does not move. The claim stands for siblings.
- **Reversal condition.** Siblings bump version labels on every dependency change, or the plan consumes only
  crates.io releases.
- **Materiality.** Medium-high. This is how a second Cx gets in silently; C4 shows it happening.
- **Uncertainty.** Low.

### P05-C4 — observation + deductive: the one-Cx constraint binds pipelines through one consumed sibling only, fsqlite

- **Statement.** Under default features:
  - fsci 0.5.1 has asupersync only in `fsci-conformance`;
  - fnx 0.4.1 has `fnx-runtime` asupersync optional, `>=0.3.4, <0.8`;
  - ftui 0.11.1 has `ftui-runtime` asupersync optional, `^0.7.0`.

  All three are asupersync-free, and all three are on crates.io. The only sibling in the candidate main graph with
  `Cx` in its public API is fsqlite (E027, R2 §3). Its newest crates.io release (0.5.1) requires asupersync ^0.6.2.

  The trap is live. franken_mining's uncommitted working tree adds `fsqlite = "=0.5.1"` to `fmine-projection`.
  Mining's resolved graph moves from no asupersync at all to asupersync 0.6.2, and the stack-lock pin is being
  edited from `=0.5.0` to `=0.6.2`. HEAD still says `=0.5.0` (`git show HEAD:franken-stack.lock`), and
  `git status` shows `Cargo.toml`, `Cargo.lock`, `franken-stack.lock` and `fmine-projection/Cargo.toml` as modified.
- **Scope.** As of 2026-11-27.
- **Evidence.**
  - E027 and E070 item 2 agree on "fsqlite at git HEAD".
  - NEW EVIDENCE: the crates.io sparse index (fsqlite 0.5.1 → `asupersync ^0.6.2`; ftui-runtime 0.11.1 →
    `asupersync ^0.7.0`; fsci-integrate 0.5.1 and fnx-classes 0.4.1 → none);
    `frankenscipy/crates/fsci-conformance/Cargo.toml`; `franken_networkx/crates/fnx-runtime/Cargo.toml:11,19`;
    `frankentui/crates/ftui-runtime/Cargo.toml:57,82`; mining `Cargo.lock` (fsqlite 0.5.1 → asupersync 0.6.2 git
    `a5d23e8dd`) and `git status`.
- **Inference.** The pin is set by the hardest-to-move consumed sibling, not by preference. Without fsqlite,
  pipelines' main graph is unconstrained by siblings. fsqlite is projection-only (E029), so it can be deferred.
  Mining's own production rung is segment files, with fsqlite only on a kill path.
- **Assumptions.** pipelines does not enable the optional asupersync features of fnx or ftui, or enables them only
  at the same pin.
- **Alternative/defeater check.** Mining's in-progress move to 0.6.2 could be a deliberate suite decision to align
  on 0.6.2. The evidence argues against that as a suite direction: chemistry rules "one asupersync package id per
  workspace (0.7.0)" (`franken_chemistry/planning/PLAN_SPINE.md:158-159`), and fsqlite HEAD moved to 0.7.0 in
  `2fd94f0f7` today. It does not defeat the claim. Mining is uncommitted work in progress, and I treat it only as a
  demonstration.
- **Reversal condition.** fsqlite publishes a crates.io release on asupersync ^0.7. The row then becomes a
  registry pin.
- **Materiality.** High. It sets the asupersync pin's real coupling and the fsqlite timing.
- **Uncertainty.** Low.

### P05-C5 — observation: churn exposure re-ranked; E026's "hundreds of commits per day" is stale for frankensim

- **Statement.** frankensim commits per day ran 224–1,301 between 2026-10-28 and 2026-11-09. Since 2026-11-16 they
  have run 1–55 per day. The fs-thermochem leaf closure received 6 commits in the 14 days to 11-27: fs-matdb 2,
  fs-thermochem 4, the other six crates 0. Since robotics' pin `08e9195c` (11-24) the closure changed in 3 files,
  2 of them new test files.

  Repo-wide 7-day commit counts to 11-27:

  | Repo | Commits |
  |---|---:|
  | fsqlite | 594 |
  | asupersync | 216 |
  | FA | 193 |
  | frankensim | 170 |
  | fnx | 138 |
  | fsci | 124 |
  | ftui | 36 |

  fs-gas received 335 commits between 10-28 and 11-27, and 6 since 11-13. asupersync minors landed on 09-12
  (0.5.0), 11-01 (0.6.0), 11-02 (0.6.2) and 11-21 (0.7.0). The 0.6.2→0.7.0 bump removed no public item; it was
  minor-bumped for nine types losing `UnwindSafe`/`RefUnwindSafe` (`CHANGELOG.md:254-272`).
- **Scope.** Snapshot on 2026-11-27. Churn is bursty and can resume.
- **Evidence.** E026 and E035 (refined). NEW EVIDENCE: the `git log` and `rev-list` counts above.
- **Inference.**
  - The highest drift exposure in the candidate stack is fsqlite at an unreleased rev, followed by the asupersync
    minor train. Both are cheap in code but force lockstep.
  - frankensim's leaf closure is currently the quietest foundation.
  - Drift gates should be per lock row and keyed to the consumed closure's paths (`git diff --stat <pin>..HEAD --
    <closure paths>`), not to repo-wide activity. Mining's quarterly GATE-FSIM-DRIFT would be too slow for fsqlite
    and needlessly alarming for the leaves.
- **Alternative/defeater check.** The drop could reflect a quiet week rather than a regime change. The fall
  coincides with the 2026-11-09 "compose, do not enumerate" rule and the enumeration ratchet (E022, R1 §A.6), which
  is a plausible structural cause. That is a HYPOTHESIS, not shown. Either way the plan should not size its
  frankensim posture on the October burst rate.
- **Reversal condition.** frankensim exceeds about 200 commits per day for a week, or the leaf closure receives more
  than about 20 commits in 14 days. Either restores the case for lift-first.
- **Materiality.** Medium. It changes drift-gate design and weakens one of R2's reasons for lift-only.
- **Uncertainty.** Medium for persistence, low for the counts.

### P05-C6 — recommendation: consume fs-matdb and fs-thermochem by exact rev behind a narrow leaf gate

This resolves the R1-versus-R2 conflict. Lift-only is the fallback, not the default.

- **Statement.** The digests disagree:
  - R1 §E.6 says consume the leaves by pinned git rev.
  - R2 §11 item 4 says "Lift, don't link, frankensim", consuming fs-thermochem only after a RECONV-style gate or
    through a worker.

  The primary evidence resolves it. Mining's RECONV has four conditions:
  1. an asupersync rev equal to the suite pin;
  2. green `cargo check`;
  3. a matching toolchain;
  4. one asupersync package id.

  For the leaf closure, conditions 1 and 4 are vacuous (C1). Condition 3 reduces to "fs-qty compiles under
  pipelines' own toolchain", because Cargo ignores a dependency's `rust-toolchain.toml`. There is direct
  second-hand evidence that it does. Robotics commit `ca1a7f2b` (2026-11-27) has workspace toolchain
  `nightly-2026-08-31` and `frob-core` depending on `../../../frankensim/crates/fs-qty`. Its message records
  `cargo check --offline -j 2 -p frob-core --all-targets: PASS`.

  Lifting the closure instead would copy about 202k source lines into pipelines:

  | Crate | Source lines |
  |---|---:|
  | fs-thermochem | 113,871 |
  | fs-evidence | 37,120 |
  | fs-matdb | 14,678 |
  | fs-obs | 9,495 |
  | fs-qty | 8,950 |
  | fs-blake3 | 7,304 |
  | fs-ivl | 5,956 |
  | fs-math | 5,063 |

  That is a fork in practice. Mining's lifts are single files.

  The plan should commit to:
  1. consume fs-matdb and fs-thermochem, plus optionally fs-eproc, fs-voi and fs-robust, with
     `default-features = false` and no frankensim features enabled;
  2. take every leaf at one frankensim rev, recorded in one lock row;
  3. confine the leaves to two K-layer adapter crates;
  4. gate the leaves with INT-FSIM-LEAF-01..03 (acceptance test below);
  5. fall back, in order, to a worker process for thermochem queries, then to a lift of only the Peng–Robinson EOS,
     flash and caloric modules, with provenance rows.
- **Scope.** Main workspace, M0–M2.
- **Supporting claims.** C1, C2, C5.
- **Evidence.** E014, E017, E018, E023, E030 and E035. NEW EVIDENCE: robotics `ca1a7f2b` (message,
  `rust-toolchain.toml`, `crates/frob-core/Cargo.toml:16-17`); the LOC counts; `fs-thermochem/CONTRACT.md:2545-2575`
  (determinism is "under the same compiled arithmetic target", with logs and exps through `fs-math::det`).
- **Assumptions.**
  - Robotics' PASS is honest and ran on the stated toolchain. It is a self-reported commit-message receipt.
  - `cargo check` is evidence about type-checking only; codegen or link failures remain possible.
  - Every build host can fetch the frankensim git source, or a pinned snapshot root can be synced. Robotics builds
    `--offline` under rch with multiple roots.
- **Alternative/defeater check.**
  - (a) Mining-style lift-only. Rejected on size, as above.
  - (b) A worker for all frankensim use. That is viable, but it puts a wire protocol in front of every EOS call,
    and EOS calls sit inside hydraulic inner loops. It is the right fallback, not the default.
  - (c) The toolchain feature may regress at the next suite toolchain bump. That is real. It is why fs-qty's
    documented stable fallback ("macro-generated products … public API unchanged", `fs-qty/src/lib.rs:15-18`)
    becomes an upstream ask.
- **Cost.** A week-1 spike of about one agent-day, plus two adapter crates.
- **Reversibility.** High. The adapters confine every frankensim type (C11), so switching to the worker or a lift
  touches two crates.
- **Acceptance test.**
  - INT-FSIM-LEAF-01: `cargo tree -e normal -i asupersync` is empty for each adapter crate.
  - INT-FSIM-LEAF-02: `cargo check` and the adapters' tests pass on `nightly-2026-08-31` with a recorded receipt.
  - INT-FSIM-LEAF-03: a G5-style replay golden. The same fs-thermochem PT-flash inputs give the recorded output
    bits in pipelines' build.
- **What the plan must assert.** "frankensim's asupersync-free leaf crates are consumed by exact rev in two adapter
  crates. Everything that reaches fs-exec is reached only through the worker or subprocess, or by pattern." It must
  also say that lift-only applies only if INT-FSIM-LEAF fails.
- **Reversal condition.** INT-FSIM-LEAF-02 fails, or frankensim adds a non-leaf dependency to fs-matdb or
  fs-thermochem.
- **Materiality.** High.
- **Uncertainty.** Medium, until the spike runs.

### P05-C7 — observation + recommendation: the matdb pack compiler is a single point of failure

- **Statement.** The only valid compiler for frankensim's TSV grammar is in `frankensim/xtask/src/matdb_pack.rs`.
  It is about 10,589 lines including `matdb_pack/`. It declares compiler IDs v1–v4 plus kinetics and species
  compilers, `MATDB_PACK_COMPILER_SEMANTICS_VERSION = 13`, and nine manifest header versions (`:80-125`). Its own
  closure is 12 nodes and asupersync-free. But it is a binary in frankensim's workspace, so
  `cargo run -p xtask -- matdb-pack` must resolve the whole workspace, including fs-cli's
  `../../../frankensqlite` and `../../../asupersync` paths.

  frankensim's `Cargo.lock` is stale against sibling HEADs. It records path fsqlite 0.5.1 → asupersync 0.6.2, while
  fsqlite HEAD now requests 0.7.0. Its `constellation.lock` still pins asupersync 0.5.0 @ `7a0f2f55` and was last
  committed on 2026-10-20, so frankensim's own bootstrap from the lock is unlikely to reproduce a buildable
  constellation.

  Running the "pinned offline compiler" in the shared checkout, as R1 §E.6 recommends, is therefore not a clean
  read-only step. HYPOTHESIS on the exact Cargo behaviour: without `--locked` it would rewrite frankensim's
  `Cargo.lock`, and with it, it would fail.
- **Recommendation.**
  1. File an upstream ask: move the pack compiler into an asupersync-free library crate (for example
     `fs-matdb-compile`, depending only on the leaf closure) that consumers take at the same rev as fs-matdb.
  2. Interim: lift `matdb_pack.rs` into pipelines' xtask with a provenance row.
  3. Pin compiler and reader at the same frankensim rev, in the same lock row.
  4. Record each compiled pack's BLAKE3 digest.
  5. Never build packs in the shared frankensim checkout.
- **Scope.** Pipeline materials authoring from M0.
- **Evidence.** E019 and E024. NEW EVIDENCE: `frankensim/xtask/Cargo.toml`; `xtask/src/matdb_pack.rs:54-125`;
  `closure.py xtask` (12 nodes, no asupersync); frankensim `Cargo.lock` (fsqlite* → asupersync 0.6.2);
  `constellation.lock` (asupersync 0.5.0 @ `7a0f2f55`; `git log -1` on 2026-10-20); fsqlite `Cargo.toml:216`.
- **Inference.** Format authority and compiler must move together, because pack bytes are compiler-versioned.
- **Alternative/defeater check.** A dedicated pinned constellation clone on `$BUILD_SSD` would make the official
  compiler runnable reproducibly. It is heavier: about seven sibling clones at mutually consistent revs, which the
  stale lock cannot supply. It is not cheaper than a 10.6k-line lift with a golden. Keep it as the verification
  oracle for INT-FSIM-PACK-01.
- **Cost.** The ask costs little to write. The lift is about one day plus the golden.
- **Reversibility.** High. When the library crate lands, retire the lift.
- **Acceptance test.** INT-FSIM-PACK-01 has two parts. First, the lifted compiler reproduces the pack digest
  frankensim's own fixture expects (`check-goldens` reference). Second, fs-matdb at the same rev loads and resolves
  a pipeline card such as an API 5L X52 test record, with the usage receipt emitted.
- **What the plan must assert.** The compiler is a named foundation dependency with its own lock sub-row, admission
  gate and fallback, not a footnote.
- **Reversal condition.** frankensim exposes the compiler as a library, or the leaf closure can be built standalone
  by a published crate.
- **Materiality.** Medium-high. Every pipeline material card depends on it.
- **Uncertainty.** Medium on the exact Cargo behaviour, low on the location and coupling.

### P05-C8 — recommendation: how to consume and contribute to fs-matdb

- **Statement.**
  1. pipelines owns a TSV source corpus in frankensim's grammar (for example `data/matdb/pipeline-v1/`), compiled
     at the pinned rev (C7) and read through `fs-matdb` (C6).
  2. Generic families go upstream as PRs to frankensim `data/matdb/seed-v1`, carrying the citation, licence and
     redistribution fields the importer requires: line-pipe steels, FBE/3LPE coatings, soils, crude and NGL fluid
     cards. The precedents are the 44 `*-mining` seed entries and the FrankenTextiles importer: "No second material
     database … is introduced".
  3. When an upstream family lands at a rev pipelines adopts, the local records are marked superseded in a registry
     row, never deleted (E002).
  4. pipelines does not emit mining's `frankensim.matdb-manifest.v1`-named JSON/SHA-256 manifest. It is verified
     incompatible: `fmine-materials/src/corpus.rs:14,21,261,374` against TSV/BLAKE3 headers in
     `matdb_pack.rs:108-121`.
  5. `fs-matdb-store` (fsqlite + asupersync + fs-material) is not consumed in the main graph. Sealing, where
     needed, runs in the worker, or uses the pack BLAKE3 plus pipelines' own content-addressed object store.
- **Supporting claims.** C1, C6, C7.
- **Evidence.** E018, E019, E024 and R1 §E.5. NEW EVIDENCE: the paths above; the `ls data/matdb/seed-v1 | grep -c MINING`
  count of 44; `docs/FRANKENTEXTILES_INTEGRATION.md:13-18,48-60`.
- **Assumptions.** frankensim maintainers accept domain cards, as with mining's chemistry tranche (R1 §E.5).
- **Alternative/defeater check.** Contributing everything upstream first would block pipeline progress on upstream
  review latency. A pipeline-only corpus loses suite reuse. The two-track structure avoids both.
- **Cost.** Low.
- **Reversibility.** High.
- **Acceptance test.** Every pipeline card's pack digest appears in the lock or registry. A pipeline card is
  resolvable by `ResolvedMaterialStatePoint`-equivalent queries at the pin. Any upstreamed family has a
  supersession row pointing at the upstream card ID.
- **What the plan must assert.** The data licence of each card is an admission input. For example, API 5L values
  come from a paywalled standard. Whether they may be redistributed is a licensing question for the owner, and the
  importer's `--redistribution-terms` field must not be filled in by an agent's guess.
- **Reversal condition.** frankensim declares downstream corpora unsupported, or changes the grammar without a
  compiler version bump.
- **Materiality.** Medium.
- **Uncertainty.** Low.

### P05-C9 — design_option: pipelines owns GERG-2008/AGA-8 as an upstream-ready crate

- **Statement.** No sibling has GERG-2008, AGA-8 or SRK (E017, E025, E032). Pipelines needs them early, for
  custody heating value, Z-factor and linepack. Build `fpipe-gasprops` in pipelines, in frankensim conventions:
  `CONTRACT.md` with the ten sections, a layer tag, receipts, typed refusals, and `fs-math::det` transcendentals.
  It may use `fs-thermochem`/`fs-qty` species identity through the C6 adapters. Offer it upstream once it passes
  conformance.
- **Mechanism.** It is a K-layer crate with no asupersync and no `Cx`. Kernels take a cancel closure, as in mining's
  R-2.
- **Dependencies.** C6 leaf consumption, optional; it can be standalone.
- **Cheapest prototype.** A GERG-2008 pure-methane and 3-component Z and density evaluation, checked against
  published reference values. HYPOTHESIS: the GERG-2008 paper and AGA Report No. 8 publish check tables. Their
  licence terms are unverified.
- **Promotion threshold.** All published check values reproduce within their stated tolerance, and a G5 replay
  golden passes.
- **Retirement threshold.** frankensim fs-thermochem gains an equivalent model at a rev pipelines adopts, and a
  differential test over the conformance set agrees to the recorded tolerance. pipelines then switches, and marks
  `fpipe-gasprops` as an analogue row.
- **Evidence.** E017, E025, E032, R1 §F.16 (upstream absorbs generic physics), E022 (compose, do not enumerate).
- **Alternative/defeater check.** Waiting for upstream puts the custody and linepack path on an external queue. Lifting
  from elsewhere is impossible: nothing exists to lift.
- **Materiality.** Medium.
- **Uncertainty.** Medium (effort and the availability of reference data).

### P05-C10 — deductive: the FA subprocess posture is structural for the plan horizon, not interim

- **Statement.** FA pins asupersync "at exactly the revision frankengraphdb pins" (`franken_accounting/Cargo.toml:62-64`):
  git `78b64636e` `=0.5.0`, with fgdb at `1f854205` and a `[patch.crates-io]` to the same 0.5.0 rev. frankengraphdb
  HEAD (`2be9e1312`, 11-25) pins asupersync git `3d0151ae` `=0.6.0`. FA's move into a 0.7.0 graph therefore needs
  fgdb to move first and then FA, two upstream hops. FA's unit registry has 13 rows: USD, EUR, GBP, JPY, CHF, CAD,
  AUD, KWD, BTC, ETH, SHARE, HOUR and EACH. There is no Dth, Mcf or bbl.

  The plan should:
  - adopt the E040 subprocess bridge, `fpipe-fa-bridge` over `fa --json` and `fad`, with a signed intent outbox;
  - pin FA by git rev, plus the BLAKE3 of the built `fa`/`fad` binaries, plus the robot schema version
    (`fa robot-docs schema --json`, `registries/verbs.toml:26`);
  - build FA in FA's own workspace on FA's pins;
  - keep FA off the M0–M2 critical path, behind the shadow ledger (R5 §D.8 tier 1);
  - put any embedded FA conformance in a separate workspace on FA's pins;
  - not schedule "embed FA in the main graph" as a milestone.
- **Scope.** The 24–36-month plan horizon. The horizon is an inference from the two-hop chain and FA's RED status,
  not a forecast of upstream dates.
- **Evidence.** E036, E037, E040 and E043, confirmed. NEW EVIDENCE: the FA `Cargo.toml` lines cited;
  `registries/units.toml`; `frankengraphdb/crates/fgdb-calibrate/Cargo.toml:12`.
- **Alternative/defeater check.** FA could drop fgdb or re-pin quickly. Its comment ties the pin to fgdb by
  design ("plan §18.4"), and its README status is still "implementation in progress" (2026-11-23). Not defeated, but
  re-check at each lock review.
- **Reversal condition.** FA HEAD resolves asupersync 0.7.x with one package id.
- **Materiality.** Medium-high. It decides whether accounting tiers depend on FA availability.
- **Uncertainty.** Low.

### P05-C11 — recommendation: what the plan's `franken-stack.lock` must contain

- **Statement.** The lock is TOML, and its schema is the union of mining's FD rows and robotics' `frob.stack-lock/1`
  fields. The plan should commit to the fields and rows below. Every row passes an admission gate before first use
  above its adapter (robotics' `DEPENDENCY_ADMISSION.md` validity rule).

  **Fields per row.**
  - `id`, `name`, `posture` (consume-registry | consume-git | worker | subprocess | lift | pattern | oracle | don't);
  - `source` (registry | git URL | pinned snapshot root);
  - `pin` (semver) **and** `git_rev` (40-hex) **and** `checksum` (the Cargo.lock checksum or the binary BLAKE3);
  - `toolchain`, `features` (explicit, defaults off), `confined_to`;
  - `closure_paths`, for the drift diff;
  - `admission_gate`, `receipt`, `drift_gate` and its cadence;
  - `fallback`/`kill`, `first_needed`, `critical_path`, `upstream_asks`.

  **Rows.**

  | Row | Posture and source | Pin and confinement | Gate and fallback |
  |---|---|---|---|
  | FD-AS-00 asupersync | consume-registry | `=0.7.0`, rev `d6364ac476b51b5dea9abeb10d7897d96ac8fba3`. Confined to S1 runtime, authority and service crates. No `[patch]` to a working tree. | INT-AS-001: one package id for `asupersync`, `franken-kernel`, `fsqlite` and `fnx-classes` (mining `xtask/src/int_as.rs` pattern), run from the first commit that has a Cargo.lock. Bump policy: move only when every Cx-coupled consumed row has moved. |
  | FD-TRIPOD-00 franken-kernel, franken-evidence, franken-decision | consume-registry, `=0.7.0` | One adapter crate. S0 holds schema-compatible copies (mining §27.5). | — |
  | FD-FSIM-00 frankensim | One rev for all sub-uses. **(a)** consume-git leaves: fs-matdb and fs-thermochem, optionally fs-eproc, fs-voi and fs-robust. **(b)** the pack compiler, lifted until upstream exposes it (C7). **(c)** worker or subprocess for fs-gas, fs-conduction and fs-solid FE, on `nightly-2026-07-06`, separate lockfile. **(d)** lift of small kernels (det, Philox), with `lifts.toml` rows. **(e)** pattern for fs-gas/fs-airflow solvers and the fs-ports/fs-system Component contract v0. | — | Gates: INT-FSIM-LEAF-01..03, INT-FSIM-PACK-01, and a drift diff on `closure_paths`, weekly while churn stays as in C5. Fallback: the worker, then the narrow lift. |
  | FD-FSQL-00 fsqlite | consume-git | rev ≥ `2fd94f0f7`. Projection only. Enters at the first milestone needing a projection. Switch to registry when a crates.io release needs asupersync ^0.7. | Fallback: segment files plus in-memory index (mining L1). Drift diff weekly. |
  | FD-FSCI-00 fsci | consume-registry | `=0.5.1`, defaults | Explicit `SolverPortfolio` rule (R2 §3). |
  | FD-FNX-00 fnx | consume-registry | `=0.4.1`, `asupersync-integration` off | Sort-HashMap rule. |
  | FD-FTUI-00 ftui | consume-registry | `=0.11.1`, confined to the TUI crate | `asupersync-executor` only at the FD-AS-00 pin. |
  | FD-FA-00 FA | subprocess | Rev and binary digests (C10) | INT-FA-001-equivalent. Kill tiers per R5 §D.5. |
  | FD-FSEARCH-00 frankensearch 0.6.2, FD-FMCP-00 fastmcp 0.6.2, FD-FOCR, FD-FNLP, FD-FLN | subprocess or separate workspace | — | Fallbacks per R2 §11.3. |
  | FD-FGDB-00 frankengraphdb | don't (KILL) | — | — |
  | Toolchain row | `nightly-2026-08-31` | — | INT-TOOLCHAIN-01 receipt in week 1. |
  | RISK row: license rider | — | — | See C13. |

- **Supporting claims.** C1–C7 and C10.
- **Evidence.** E014, E027, E030 and E070. NEW EVIDENCE: `franken_mining/franken-stack.lock:10-30`;
  `franken_robotics/franken-stack.lock:1-60`; `franken_robotics/DEPENDENCY_ADMISSION.md`; the crates.io index entries
  in C4.
- **Alternative/defeater check.** A minimal lock, as in R2 §11.1, would miss C3's label ambiguity and C7's compiler
  dependency. The added fields are what catch them.
- **Cost.** Low: a TOML file plus an xtask check copied from mining's `int_as.rs`.
- **Reversibility.** High.
- **Acceptance test.** `xtask check-stack-lock` fails if:
  - any Cargo.lock package lacks a lock row;
  - any row's rev or checksum differs from Cargo.lock;
  - more than one package id exists for the four crates named in FD-AS-00.
- **What the plan must assert.** The rows and fields above, and the bump policy.
- **Reversal condition.** None foreseeable for the field set. Rows change per milestone.
- **Materiality.** High. This is the deliverable PQ-7 asks for.
- **Uncertainty.** Low.

### P05-C12 — observation + recommendation: the crate prefix

- **Statement.** On crates.io (sparse index and search API, accessed 2026-11-27) the bare name `fpipe` is **taken**:
  version 0.1.3, updated 2023-03-24, an unrelated shell filter and map tool. `fpipe-core`, `fpipe-cli`, `fpiped`,
  `fpipes` and `fpipeline` are free (404). A search for `q=fpipe` returns 1 result, so no `fpipe-*` crates exist.
  No suite manifest within depth 3 names a `fpipe*` package. No `fpipe` binary is on PATH on this host.

  The plan should commit to:
  - the prefix `fpipe-` for crates;
  - `publish = false` by default (mining has it on 43 of 47 crate manifests);
  - the CLI package `fpipe-cli` with binary name `fpipe`, and the daemon `fpiped`;
  - no crate named bare `fpipe`;
  - an idempotency grammar `fpipe1:` (R5 §D.8).
- **Evidence.** E070 item 10 ("unchecked"). NEW EVIDENCE: the index HTTP codes and the search JSON (saved in the
  scratch directory as `fpipe_search.json`).
- **Alternative/defeater check.** `fp-` is frankenpandas, and `fpl` is taken on crates.io. `fpipe-` is visually close
  to `fp-` but distinct, so low risk. Binary names are not registry-claimed, but a user who ran `cargo install fpipe`
  would see a PATH clash. That is low materiality.
- **Cost.** None.
- **Reversibility.** It becomes expensive once IDs and magic bytes are minted (E003).
- **Acceptance test.** A re-check of the index at plan freeze.
- **Reversal condition.** The `fpipe-*` names get registered by others before freeze.
- **Materiality.** Low-medium.
- **Uncertainty.** Low.

### P05-C13 — question (owner-only): the license rider is uniform, and no posture changes exposure

- **Statement.** `LICENSE` has the same SHA-256 (prefix `32a82e0a5754`) in asupersync, frankensim, fsqlite, fsci,
  fnx, ftui, FA and mining. The rider covers two things:
  - Derivative Works, which takes in lifts;
  - "use", which includes "executing, benchmarking, testing … or incorporating … into any … evaluation harness"
    (`frankensim/LICENSE:31-38`).

  Consume, lift and subprocess are therefore all within its terms. Choosing one posture over another is not a
  mitigation. The question for the owner: how does the rider apply to the intended gym users and to the agents
  building and evaluating it? This pass does not answer it (brief: owner-only).
- **Evidence.** E034. NEW EVIDENCE: the `shasum` output; `LICENSE:12-50`.
- **What the plan must assert.** A RISK row stating that the dependency posture does not alter rider exposure, and
  that the resolution is an owner decision before any distribution of the gym or its artifacts.
- **Materiality.** High, but outside the operator's authority.
- **Uncertainty.** None on the text. Its application is a legal question.

### P05-C14 — deductive + recommendation: cycles, confinement and single points of failure

- **Statement.**
  - **Cycles.** There is no Cargo-level cycle in the candidate graph. frankensim leaves have no sibling
    dependencies. fsqlite → asupersync. FA, fgdb and frankensearch are out of graph. There are two workflow loops:
    (i) contribute upstream (C8, C9), then re-pin; (ii) refining exchange records (E033).

    Rule for (ii): pipelines owns the carrier-side exchange schema as a std-only S0 crate or JSON schema and never
    depends on any refining crate. In pipelines' gym, refineries are exogenous shippers, mirroring refining's
    treatment of pipelines (E033). The shared `franken-gym-contract` (E031) does not exist: no `Cargo.toml` names it
    within depth 4 under `projects/`. Pipelines keeps a schema-compatible local contract and adopts the shared one
    when it exists, as mining does for the tripod (§27.5).
  - **Confinement.** frankensim types appear only in the two leaf adapter crates. pipelines' durable formats and
    authority types never embed `fs_*` types. Receipts record the frankensim rev and the pack BLAKE3. So a frankensim
    pin bump can never change a pipelines durable format (mining L-2, R-1). This is also the mechanism that makes
    C6 reversible.

  **Single points of failure, ranked, with the cheapest mitigation for each.**

  1. **asupersync minor train plus fsqlite as the only Cx-coupled sibling.** Confine asupersync to S1/V. K and E
     crates are Cx-free and take a cancel closure. Defer fsqlite (C4). Run the INT-AS one-package-id check from
     week 1.
  2. **fs-qty `generic_const_exprs` under every leaf.** One toolchain regression breaks fs-matdb, fs-thermochem and
     fs-evidence at once. Mitigations: an INT-TOOLCHAIN-01 receipt; an upstream ask for fs-qty's documented stable
     fallback; the worker as standby.
  3. **The matdb pack compiler (C7).** Lift it now, file the upstream library ask.
  4. **FA (C10).** Shadow ledger, outbox, and FA off the M0–M2 critical path.
  5. **frankensim heavy physics.** It is off the critical path if pipelines builds its own steady and transient
     network solvers on fsci, as R2 §11.6 recommends. Use the worker or binary only for FEM.
  6. **Gas-property standards with no owner (C9).**

  fsci, fnx and ftui are not single points of failure. They are asupersync-free crates.io releases.
- **Evidence.** E002, E014, E029, E031, E033 and E070. NEW EVIDENCE: C1–C10, and the `rg` search for
  `franken-gym-contract`.
- **Alternative/defeater check.** Treating frankensim as the top single point of failure, the digests' implicit
  ranking, is contradicted by C5 and C6. The binding risks are the Cx train and the compiler.
- **Cost.** Low.
- **Reversibility.** High.
- **Acceptance test.**
  - The xtask layer check rejects any `fs_*` path outside the adapter crates.
  - `cargo tree -i asupersync` lists only S1/V crates.
  - No pipelines crate's normal dependency graph contains a refining crate.
- **Materiality.** High for the crate-map chapter.
- **Uncertainty.** Low-medium.

## NULL CHECK AGAINST THE COMPETENT NULL

The R1/R2 posture (E023, E030) is mostly right:

- 0.7.0;
- asupersync-free leaves;
- pattern or lift for fs-gas and fs-airflow;
- FA as a subprocess;
- frankensearch, fastmcp, fgdb, franken_ocr, franken_nlp and franken_lean outside the graph.

It is not complete, and in one place it is self-contradictory:

1. R1 and R2 disagree on leaf consumption. C6 resolves it with primary evidence.
2. Version labels are ambiguous across siblings (C3), and mining's working tree shows the fsqlite-to-0.6.2 trap
   happening (C4).
3. The pack compiler is a hidden single point of failure (C7).
4. The fs-qty nightly dependency sits under every leaf (C1, C6).
5. The churn premise is stale (C5).
6. The bare `fpipe` name is taken (C12).
7. The rider is posture-invariant (C13).
