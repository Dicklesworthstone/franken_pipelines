# Owner decision odr_bd950_chrono_and_shipped_targets_20261226_01: chrono's unmaintained notice, and the platforms the bare workspace check walks

- **Decision id:** `odr_bd950_chrono_and_shipped_targets_20261226_01`
- **Decided by:** the project owner, on 2026-12-26, in two answers to SagePine recorded on BD-950 (`fpl-bd-950-wh86`):
  - "Ignore by ADR" over replacing chrono in frankensqlite or leaving `m0` red;
  - "Resolve shipped targets" over a wrapper admission for tokio or leaving BD-004's workspace step red.
- **Transcribed by:** SagePine.

## The problem it resolves

BD-950's first acceptance criterion needs the live gates to exit 0 on `m0` and `m0-kill-fsql`. After the asupersync
git pin (`odr_bd950_asupersync_git_pin_20261225_01`), two failures remained that no code change of ours could fix
without a policy answer.

1. `cargo deny check advisories` on `m0` refused RUSTSEC-2026-0543 (2026-09-14), "chrono is unmaintained".
   - It is an informational notice. There is no patched release, and there is no vulnerability.
   - chrono reaches `m0` only through `fsqlite-func`, whose SQL date and time functions use it (`datetime.rs`), at
     FD-FSQL-00's revision and at frankensqlite's HEAD alike.
   - `m0-kill-fsql` has no fsqlite and does not reach chrono.
2. BD-004's bare workspace `check-deps` (no profile) refused tokio with `l4_banned_crate`. It had done so in every run
   since BD-022..BD-027 (2026-12-03).
   - That check counted every platform's edges.
   - tokio is reached through asupersync → `wasm-bindgen-futures` only under `cfg(target_arch = "wasm32")`, and from
     there only under `cfg(all(target_os = "emscripten", wasm_bindgen_unstable_tokio))`.
   - No shipped binary builds it. The per-profile checks and cargo-deny, which resolve for the shipped platforms,
     never saw it.

## The rule

### 1. RUSTSEC-2026-0543 is ignored, by id

- `deny.toml` `[advisories].ignore` lists `RUSTSEC-2026-0543`, with its reason. Nothing else is ignored.
- Any other chrono advisory carries its own id and still fails, a vulnerability among them.
- `fpline-*` crates still may not depend on chrono directly (L-4 direct-only ban, `L4_DIRECT_ONLY_BANS`).

### 2. The bare workspace check resolves the shipped platforms

- `xtask check-deps` without a profile reads its live graph from `cargo metadata --filter-platform <triple>`, given once
  per platform (`live_workspace_platforms`, `xtask/src/check_deps.rs`).
- The platforms are deny.toml's `[graph].targets`, the set cargo-deny already checks (`x86_64-unknown-linux-gnu` and
  `aarch64-apple-darwin`), together with every BuildProfile's `target_triple`.
  - Narrowing deny.toml therefore cannot drop a profile's platform.
  - With no targets and no profiles, nothing is filtered, as before.
- A banned crate reached on either shipped platform still fails. `cargo metadata` at bc965ee7, run for both platforms
  and then for each alone, shows the two-platform graph is exactly the union of the two single-platform graphs:
  - 173 nodes, against 166 for x86_64 Linux and 171 for aarch64 macOS;
  - tokio, `wasm-bindgen-futures` and `windows-sys` are absent.

## Evidence at the time of the decision

- Local `cargo-deny 0.20.2`, run offline against the advisory database of 2026-12-24:
  - before: all features fail on the one `error[unmaintained]` for chrono;
  - after: advisories, bans, licenses and sources pass, both with all features and with default features.
- The central runs that verify BD-950 cite their own commits on the bead.
