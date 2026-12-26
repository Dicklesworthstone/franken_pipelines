# Owner decision odr_bd950_asupersync_git_pin_20261225_01: asupersync from a git revision, and rand inside the foundation crates

- **Decision id:** `odr_bd950_asupersync_git_pin_20261225_01`
- **Decided by:** the project owner, on 2026-12-25, in two answers recorded on BD-950 (`fpl-bd-950-wh86`):
  - "Pin git main" over keeping crates.io `=0.7.0`;
  - "Scoped ADR exemption" for `rand`, with frankensqlite left alone ("Wait for rand path").
- **Transcribed by:** SagePine.

## The problem it resolves

BD-950's first acceptance criterion needs `xtask check-deps` and the other live gates to exit 0 on `m0` and
`m0-kill-fsql`. Two things stopped that.

1. asupersync `=0.7.0` from crates.io brings `nkeys 0.4.5`, which brings `rand 0.8.8`. `rand` is an L-4 ban
   (ADR-RNG-01 rule 7, `deny.toml`), so the `asupersync` row (FD-AS-00) failed every profile.
2. frankensqlite at FD-FSQL-00's revision depends on `rand 0.10` from `fsqlite-func`, `fsqlite-pager` and
   `fsqlite-wal`, so `m0` failed as well.

asupersync main does not remove `rand`. At `08e299202edeef4cbe4b8baf70116d265b4b0825` it needs `nkeys 0.5.0`, which
brings `rand 0.10.4`. Pinning main changes the version of `rand`; the scoped exemption below is what admits it.

## The rule

### 1. FD-AS-00 is a git revision

- `fpline-runtime` and `fpline-lab` depend on
  `asupersync = { git = "https://github.com/Dicklesworthstone/asupersync", rev = "08e299202edeef4cbe4b8baf70116d265b4b0825" }`,
  with `default-features = false` and `features = ["full-runtime", "native-runtime"]`.
- The root `Cargo.toml` adds a `[patch.crates-io]` entry for asupersync at the same revision. fsqlite asks for
  asupersync 0.7.0 from crates.io, and without the patch the graph would hold two asupersync package ids, which
  INT-AS-001 refuses with FPLINE-REF-501.
- The `franken-stack.lock` row for FD-AS-00 has:
  - posture `consume-git`;
  - the repository as its source;
  - `git_rev` set to that revision;
  - an empty checksum, because a git source has none in `Cargo.lock`;
  - the pin label `=0.7.0` unchanged, since the package is still version 0.7.0;
  - `last_verified` 2026-12-25.
- D-27's crates.io pin, with checksum `dd9be531…7bf2`, is superseded for FD-AS-00 only. The bead text of BD-004,
  BD-005 and BD-022 still names that checksum; this record supersedes it, and the beads are not edited.

**Why these two features.** The pinned main gates `asupersync::lab` and `asupersync::supervision` behind `full-runtime`
(`src/lib.rs:237`, `:275`) and `net` behind `native-runtime`. `fpline-runtime` and `fpline-lab` use all three.
`full-runtime` turns on `full-crypto`, which is what brings `nkeys`. The production closure under asupersync is 119
packages.

**Licences.** asupersync's `franken-kernel`, `franken-decision` and `franken-evidence` each carry a `LICENSE` identical
to the repository's (cargo-deny hash `0x3e2e0c66`). `deny.toml` gives each the same rider exception and clarify entry
as asupersync. Some crates in this graph spell SPDX operators in lower case (`MIT or Apache-2.0` in bincode-next,
bincode_derive-next and virtue-next) or with a slash (`MIT/Apache-2.0` in curve25519-dalek-derive). check-deps reads
`and`, `or` and `with` as operators in the same way as `AND`, `OR` and `WITH`. Every licence in the expression must
still be on the allow-list; mixed case such as `Or` stays refused.

### 2. rand only inside the foundation crates

ADR-RNG-01 rule 7 bans `rand` "unconditionally" in every production normal and build closure. This decision narrows
that rule:

- `rand` is admitted only where **every** crate in the closure that depends on it is one of `fsqlite-func`,
  `fsqlite-pager`, `fsqlite-wal` or `nkeys`.
- `nkeys` is itself denied, and admitted only where every dependent is `asupersync`.
- Any other dependent fails the closure with `l4_banned_crate`. That includes an `fpline-*` crate, a test or build
  helper, or a new crate between `rand` and a wrapper.

Product code keeps the single deterministic Philox stream, so ADR-RNG-01 rules 1 to 6 are unchanged. The admitted
`rand` stays inside two foundation crates. It is the generator of nkeys's key generation and of fsqlite's own
internals; no `fpline` crate can name it.

**Where the rule is enforced.**
- `deny.toml`: the `rand` and `nkeys` deny entries carry `wrappers` lists.
- `xtask/src/check_deps.rs`: `L4_FOUNDATION_WRAPPERS` and `l4_foundation_wrapped`. The `deny_policy_wrapper_mismatch`
  baseline refuses any `deny.toml` whose wrapper lists differ from that constant. So widening the exemption takes a
  change to both files, and that change needs a new owner decision.
- `xtask/src/int_as.rs`: check (c) applies the same rule to each process closure.

## Tests and fixtures this changed

- **BD-004 fixture suite (`check-deps --fixture-suite`).** The `fd_as_00` leg compares the fixture's checksum with
  the live row only while the row is `consume-registry`. For the git row, it requires an empty live checksum and
  the same version label as the fixture.
  - The fixture still models the crates.io `=0.7.0` identity and is checked against `FD_AS_00_CHECKSUM` and its own
    locks.
  - It no longer proves that it matches the live pin.
- **BD-022 (`crates/fpline-runtime/tests/runtime_contract.rs`, `golden/runtime/fd-as-00.lock`).** The golden is the
  new row. The test reads the row's posture:
  - for a git row, `Cargo.lock` must carry `git+<repo>?rev=<rev>#<rev>` with no checksum line;
  - for a crates.io row, it compares the source and checksum as before.
- **BD-029 (`fixtures/lab/oracles-asupersync-0.7.0.toml`, `crates/fpline-lab/tests/lab_contract.rs`).** The fixture
  names the revision in place of the checksum. The test requires the identity that the row's posture calls for. The
  twelve lab oracle names are unchanged at the pinned revision (`src/lab/oracle/registry.rs:168`).
- **BD-029 basic schedules (`fixtures/lab/basic-schedules/manifest.toml`).** The three pinned trace digests hash
  `blake3(franken-stack.lock)` into each case's identity, by design (W14-LAB-06: a changed lock must change the
  digest). Editing the FD-AS-00 row therefore moved all three. They are re-pinned to the values the new lock gives.
  The trace events themselves did not change. The rch run labA, at b17b426a (git asupersync `08e29920`, but the old
  lock and the old pins), passed `golden_fixtures_oracles_and_basic_schedules_pinned` (1 passed, 0 failed). The new
  values are the ones that test printed at c64e5c57; nothing in the lab inputs has changed since.
- **INT-AS (`xtask/src/int_as.rs`).**
  - Check (a) requires asupersync from the row's repository at its exact revision, with no checksum.
  - The registry-posture unit tests run against a copy of the lock with FD-AS-00 set to the crates.io identity their
    metadata models.
  - New tests run the git posture and the `rand` rule against the live row.

## What this does not decide

- frankensqlite's own use of `rand` stays as it is. Removing it upstream is optional cleanup and would shrink the
  wrapper list.
- Moving FD-AS-00 to another revision is an ordinary pin change. It goes through `franken-stack.lock`, both crate
  manifests, the patch entry, `Cargo.lock`, the golden and the oracle fixture.
