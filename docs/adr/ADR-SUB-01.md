# ADR-SUB-01: Selection of Pure-Rust `libm = "=0.2.16"` (Behind `fpline-core::det`) and Portable `blake3 = "=1.8.8"` Under FD-CORE-00

- **Status:** Accepted. Approved by the lead (PeachKite) on 2026-11-30, after a review of the `libm-0.2.16` source (`Cargo.toml` `default = ["arch"]`; `configure.rs` emits `arch_enabled` only with feature `arch`; `src/math/arch/mod.rs` x86 and aarch64 overrides are all under `cfg(arch_enabled)`) and a central rch run at `646ad0b`, where the official BLAKE3 vectors and the KA-SUB-12 golden pass on x86_64-linux. aarch64-darwin parity (L3/L4) is still unproven, and a disagreement there reopens this ADR (see Consequences).
- **Date:** 2026-11-30
- **Author:** BronzeSwan (BD-012, `fpl-bd-012-odd`)
- **Approver Required:** Lead (PeachKite) before BD-012 AC1 approval is marked complete
- **Origin / Provenance:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §39.4, §40.2 (`FD-CORE-00`), §41.7, §42.2–§42.3 (`fpline-core`, 8 kLOC S0 budget), §43.1, §43.4, §43.6 (`PO-NUM-3`, `INV-SUB-23`, `INV-SUB-25`); B7 `D-12`, `L2-01`.
- **Enforcement:** `franken-stack.lock` (`FD-CORE-00`), `deny.toml`, `clippy.toml` (`clippy::disallowed_methods`), `xtask check-layers` (L-1 FD-CORE-00 confinement to `fpline-core`), `xtask check-lifts` (L-6 zero lift rows), `GATE-DET-01` (`KA-SUB-12` 10⁴-input corpus + official BLAKE3 test vectors across L1–L4).

## Context

Under FINAL `D-12` and ruling `L2-01`, M0–M2 carry zero `frankensim` code, copied or linked (`fs-blake3/src/lib.rs` and `fs-math/src/det.rs` are not lifted and receive no `registries/lifts.toml` rows; rule `L-6`). Consequently, S0 crate `fpline-core` (8.0 kLOC non-test Rust budget) must supply:

1. `fpline-core::hash`: content hashing (`hash`, `keyed_hash`, `derive_key`) wrapping crates.io `blake3`, built portable in pure Rust (no C, no SIMD assembly).
2. `fpline-core::det`: seven `BitwisePortable` transcendental functions (`exp`, `ln`, `pow`, `sin`, `cos`, `atan2`, `cbrt`) returning identical IEEE-754 bit patterns across `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`, in both debug and release builds (`PO-NUM-3`), with zero NaN leakage (`§43.4`).

Plan §40.2 (`FD-CORE-00`) and §43.4 require an `ADR-SUB` at BD-012 to decide between:
- **Candidate A:** Pinning crates.io `libm = "=0.2.16"` with `default-features = false`, wrapped behind `fpline-core::det` (and confining direct `libm` calls out of all K/E crates via `clippy::disallowed_methods` and `xtask check-layers`).
- **Candidate B:** Writing and maintaining an in-house pure-Rust implementation of all seven transcendentals inside `fpline-core::det`.

## Exact Functions `det` Requires from `libm`

`fpline-core::det` wraps exactly seven functions from `libm = "=0.2.16"` (plus `f64::sqrt`, which is IEEE-754 correctly rounded in hardware on both targets and permitted directly by §43.4):

| `fpline-core::det` API | Underlying `libm` function | Wrapper invariant enforced by `det` |
|---|---|---|
| `det::exp(x)` | `libm::exp(x)` | Rejects NaN input; preserves subnormal underflow and largest finite argument `0x40862e42fefa39ef` |
| `det::ln(x)` | `libm::log(x)` | Rejects NaN and `x < 0.0` with typed `DetError::DomainError`; preserves subnormal `5e-324` (`0x0000_0000_0000_0001`) |
| `det::pow(x, y)` | `libm::pow(x, y)` | Rejects NaN inputs and NaN-producing negative base + fractional exponent; preserves `pow(0.0, 0.0) = 1.0` |
| `det::sin(x)` | `libm::sin(x)` | Rejects NaN input; full Payne-Hanek range reduction for large arguments |
| `det::cos(x)` | `libm::cos(x)` | Rejects NaN input; full Payne-Hanek range reduction for large arguments |
| `det::atan2(y, x)` | `libm::atan2(y, x)` | Rejects NaN inputs; preserves IEEE quadrant and signed-zero conventions |
| `det::cbrt(x)` | `libm::cbrt(x)` | Rejects NaN input; preserves exact cubes (`cbrt(27.0) = 3.0`, `cbrt(-8.0) = -2.0`) and subnormals |

Direct calls to `libm::*`, platform `f64::*`/`f32::*` transcendentals, and `mul_add` outside `fpline-core::det` are forbidden by root `clippy.toml` (`clippy::disallowed_methods`), while `xtask check-layers` (`L-1`) forbids any crate other than `fpline-core` from depending on `blake3` or `libm`.

## Candidate Comparison Against §43.4 (Determinism, Budget, Audit)

| Criterion | Candidate A: Pinned `libm = "=0.2.16"` (`default-features = false`) | Candidate B: In-house pure-Rust `det` |
|---|---|---|
| **Licence & rider** | `MIT` (zero dependencies, zero rider; already admitted in `deny.toml`) | Project license (no external crate) |
| **Transitive closure** | **0** runtime dependencies, **0** build dependencies (`build.rs` uses `std` only to emit `cfg` flags) | 0 dependencies |
| **Accuracy & domain edge audit** | Official `rust-lang/compiler-builtins` port of musl/fdlibm, extensively fuzzed and verified to ≤ 0.5–1 ULP across subnormals, huge trig arguments (`|x| > 1e6` Payne-Hanek reduction), `pow` double-double intermediates, and `exp`/`ln` boundary exponents | Implementing all 7 functions from scratch to <1 ULP across subnormals, Payne-Hanek trig reduction, and `pow` overflow/underflow boundaries adds ~1.5–2.5 kLOC of bespoke high-risk numerical code with no external error-bound audit |
| **Determinism risk** | Low and bounded: `default-features = false` disables `arch` (see verification below); exact version + `Cargo.lock` SHA-256 pinned; any future bump requires re-running `KA-SUB-12` on L1–L4 | Bit-identical once written, but custom polynomial/table changes or bug fixes to cover missed edge cases force repeated re-baselining of `KA-SUB-12` |
| **S0 Budget (8.0 kLOC)** | Keeps `fpline-core` under ~2.0 kLOC (~25% of M6 8.0 kLOC budget), preserving headroom for downstream S0 extensions (e.g., `BD-409`) | Consumes ~20–30% of the entire `fpline-core` budget solely for custom elementary math tables and range reducers |

### Why In-House Code Is Worse on Determinism and Audit

Correct `f64` implementations of `pow`, `sin`/`cos` (with accurate range reduction past `2^20`), `exp`, and `ln` require non-trivial multi-word arithmetic (Payne-Hanek `2/π` tables, compensated `hi+lo` logarithms for `pow(1 + ε, 1e6)` where naive `exp(y * ln(x))` loses 20+ bits of precision, and subnormal exponent scaling for `5e-324`). Auditing a clean-room implementation against every IEEE-754 corner case is substantially higher risk than auditing the thin ~200-LOC `det.rs` NaN-guard wrapper over `rust-lang/compiler-builtins` `libm = "=0.2.16"`, and any later accuracy bug fix in in-house code would break `KA-SUB-12` golden bit stability across all K and E crates.

## What `libm = "=0.2.16"` Guarantees About Bit-Exact Cross-ISA Results (`x86_64` vs `aarch64`)

Inspection of `libm-0.2.16` (`Cargo.toml`, `configure.rs`, `src/math/arch/mod.rs`, and `src/math/{exp,log,pow,sin,cos,atan2,cbrt}.rs`) confirms:

1. **Feature gating (`default-features = false`):**
   - `libm-0.2.16/Cargo.toml` sets `default = ["arch"]`. Setting `default-features = false` turns off both `arch` and `unstable-intrinsics`.
   - In `libm-0.2.16/configure.rs::emit_arch_cfg()`, `cfg(arch_enabled)` is emitted **only** when `cfg!(feature = "arch") && !cfg!(feature = "force-soft-floats")`. With `default-features = false`, `arch_enabled` and `intrinsics_enabled` are both **false**.
2. **Zero `x86_64` / `aarch64` arch overrides:**
   - In `libm-0.2.16/src/math/arch/mod.rs`, both the `x86` (`sse2`) and `aarch64` (`neon`) override modules (`fma`, `sqrt`, `rint`) sit strictly under `#[cfg(arch_enabled)]`, so neither is compiled.
   - The only unconditional `cfg` branch in `exp.rs` / `pow.rs` is `x86_no_sse` (32-bit `x86` without SSE, i586 x87 workaround), which is **false** on both `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`.
   - None of `exp.rs`, `log.rs`, `pow.rs`, `sin.rs`, `cos.rs`, `atan2.rs`, or `cbrt.rs` invokes hardware FMA (`mul_add`) or platform libc symbols under `default-features = false`; every operation uses standard IEEE-754 `+`, `-`, `*`, `/` and integer bit manipulation (`f64::to_bits`/`from_bits`), which are bit-exact across `x86_64` SSE2 and `aarch64` IEEE-754 scalar FP with subnormals preserved (no `-ffast-math`, no FTZ).
3. **Verification gate:** Cross-lane bit identity is not taken on faith; `GATE-DET-01` runs the pinned 10,000-input `KA-SUB-12` corpus on all four CI lanes (`L1` x86_64-linux debug, `L2` x86_64-linux release, `L3` aarch64-darwin debug, `L4` aarch64-darwin release) and compares the output BLAKE3 digest bit for bit.

## Portable `blake3 = "=1.8.8"` Configuration

`fpline-core` pins `blake3 = "=1.8.8"` with:

```toml
blake3 = { version = "=1.8.8", default-features = false, features = ["pure", "no_sse2", "no_sse41", "no_avx2", "no_avx512", "no_neon"] }
```

Inspection of `blake3-1.8.8/build.rs` and `src/platform.rs` confirms that `pure` disables all C and assembly compilation while `no_sse2`/`no_sse41`/`no_avx2`/`no_avx512`/`no_neon` force `Platform::detect()` to select `Platform::Portable` exclusively on both `x86_64` and `aarch64`.

## Pinned FD-CORE-00 Inventory & Licences

All licences in the resolved `fpline-core` closure are admitted by `deny.toml` (BD-004 policy; zero new license exceptions added):

| Crate | Exact Version | `Cargo.lock` SHA-256 Checksum | Features | SPDX Licence |
|---|---|---|---|---|
| `blake3` | `=1.8.8` | `64c0e36294adc8db531500e3f2b8ec75c4af9177271e9c6d33f93609d56e57cd` | `pure`, `no_sse2`, `no_sse41`, `no_avx2`, `no_avx512`, `no_neon` (`default-features = false`) | `CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception` |
| `libm` | `=0.2.16` | `b6d2cec3eae94f9f509c767b45932f1ada8350c4bdb85af2fcab4a3c14807981` | `[]` (`default-features = false`) | `MIT` |

Transitive dependencies of `blake3 = "=1.8.8"` (`arrayvec`, `cfg-if`, `constant_time_eq`, `cpufeatures` on x86_64, plus build-time `cc`/`rustversion`/`find-msvc-tools`/`shlex`) all carry `MIT`, `Apache-2.0`, or `CC0-1.0` — every one already permitted by `deny.toml` (`[licenses].allow`).

## Golden Evidence Digests

- Official BLAKE3 `1.8.8` `test_vectors.json` (`data/fixtures/bd-012/blake3_test_vectors.json`):
  - SHA-256: `dcb91ea8accc77e6d6e632af7cdc1a99a9f3ae78cf648da595c7d064db32f624`
- `KA-SUB-12` 10,000-input `det` corpus (`fixtures/golden/det/ka-sub-12/inputs.bin`):
  - Input SHA-256: `5ca7e4ee70908fce07bd2b0f99a856ee63becf6019f5459bcc57b907f3836ed4`
  - Input BLAKE3: `blake3:d29c5943e9d7fd015db48560417b81d9d5993df3fed1dd45b23e0f400a3a201a`
  - Pinned Output BLAKE3 (`generated_on = "x86_64-unknown-linux-gnu"`, `libm = "=0.2.16"`, release profile, worker `vmi1152480`): `blake3:e18996997d9e6b9e331ff801fb074d1c10c7b33f5f9b70b28e2ad91ee3f58bde`
  - Pinned Output SHA-256: `b1459e7fd9673451392f2dc77f9b749453d1073d8f8e6bb2b6bcc4c610b1a5dd`
  - Edge bit patterns: `exp(0x40862e42fefa39ef) = 0x7fefffffffffff2a`, `ln(5e-324) = 0xc0874385446d71c3`
  - Lane parity status: pinned in `fixtures/golden/det/ka-sub-12/manifest.toml` (`aarch64-apple-darwin` half stays unproven until BD-008 CI lanes L3/L4 run).

## Decision

Adopt **Candidate A**: wrap pinned `libm = "=0.2.16"` (`default-features = false`) behind `fpline-core::det` alongside portable `blake3 = "=1.8.8"` (`pure` + all SIMD disabled) behind `fpline-core::hash`, recorded together in the single `FD-CORE-00` row of `franken-stack.lock`, with zero `registries/lifts.toml` rows.

## Consequences & Revisit Triggers

- Any `libm` or `blake3` version bump is a `GATE-PIN-BUMP` event requiring `KA-SUB-12` and official BLAKE3 vector bit-identity on all four lanes (L1–L4) before merge.
- If `aarch64-apple-darwin` (L3/L4) and `x86_64-unknown-linux-gnu` (L1/L2) ever disagree on any `KA-SUB-12` bit, `ADR-SUB-01` is reopened and the offending function is replaced rather than re-baselining the golden to hide drift (BD-021 rule).
- Any future M3 switch to `fs-blake3` (subject to `OPEN-FSIM-LICENSE`) requires a 10⁴-input golden test showing identical digests; any future M3 switch to `fs-math::det` requires a new ADR and re-baselined goldens (§41.7).
