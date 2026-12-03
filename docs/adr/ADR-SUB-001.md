# ADR-SUB-001: portable BLAKE3 and software-only libm

Status: implemented candidate; GATE-DET-01 cross-platform qualification pending.
Scope: BD-012, FD-CORE-00, plan §§41.7 and 43.4.

## Decision

Pin crates.io blake3 =1.8.2 with default features disabled, std and pure enabled, and
no_sse2, no_sse41, no_avx2, no_avx512 and no_neon enabled. No BLAKE3 C or assembly
implementation is selected. The upstream build script and its Rust cc helper remain dependencies;
their presence does not mean native hashing code was compiled.

Pin crates.io libm =0.2.15 with default features disabled and force-soft-floats enabled.
Disable the default arch feature and all unstable intrinsics. Only core::det calls the dependency.
The wrapper rejects nonfinite inputs, undefined real domains and nonfinite results, canonicalizes
computed zero to +0.0 and retains subnormals. Decoders reject negative-zero bytes without rewriting.

registries/fd-core-00.toml records the exact registry checksums, which must match Cargo.lock.
No lifts.toml row is created. BLAKE3's Apache-2.0 alternative and libm's MIT licence use deny.toml's
existing admission policy. No sibling source or licence decision is used.

## Alternatives and consequences

An in-house hash would duplicate a cryptographic primitive. New transcendental implementations would
add approximation, range-reduction and rounding work ahead of pipeline functionality. Pinned upstream
portable code gives a smaller boundary with independent versioned fixtures. Platform f64 transcendentals
do not meet the cross-ISA replay contract. fs-blake3 and fs-math remain excluded through M2.

## Canonical identity and arithmetic conventions

World components are bounded ASCII alphanumerics with internal hyphens or underscores.
OPIDs are positive canonical decimal u32 values and seal8 is lowercase hexadecimal.
Incoming worlds are never trimmed, URL-decoded, case-folded or normalized.
Canonical finite floats exclude negative zero, NaN and infinities. Digests are 32 bytes and
64 lowercase hexadecimal characters. Reductions sort by unique canonical indices and split a fixed
balanced tree. Worker partial sums must not be substituted for original values.

## Evidence and remaining qualification

The unchanged upstream BLAKE3 fixture is
https://github.com/BLAKE3-team/BLAKE3/blob/1.8.2/test_vectors/test_vectors.json.
Tests read all 35 expected cases from it in plain, keyed and derive-key modes, one-shot and streaming.

Numerical smoke tests use exact identities and specified mathematical edge answers. They are not the
10,000-input KA-SUB-12 corpus. That corpus must be independently frozen and run in debug and release
on x86_64-linux and aarch64-darwin before qualification. No missing platform run, approval or gate
receipt is claimed here. Dependency changes require a new reviewed ADR and the prescribed golden
comparisons, never automatic rebaselining.
