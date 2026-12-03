# Owner decision odr_profile_activation_20261202_01: BuildProfile activation

- **Decision id:** `odr_profile_activation_20261202_01`
- **Decided by:** the project owner, on 2026-12-02, choosing "Activation rule" over "reorder the graph" and "leave it"
  after the deadlock below was put to them.
- **Transcribed by:** `claude-orchestrator` (Agent Mail name PeachKite).

## The problem it resolves

`registries/build_profiles.toml` declares the `m0` and `m0-kill-fsql` BuildProfiles over features of these packages:

| Package | Feature in the profiles | Bead that creates it |
|---|---|---|
| `fpline-runtime` | `m0` | BD-022 |
| `fpline-projection` | `fsqlite` or `segments-only` | BD-025 |
| `fpline-service` | `m0`, `projection-fsqlite` or `projection-segments` | BD-046 |
| `fpline-cli` | `m0` | BD-045, which created the crate but not yet this feature |

All four beads depend, transitively, on BD-003 and BD-004. But several things need those profiles to resolve:

- BD-004 requires clean dependency results for "each active BuildProfile";
- BD-005 needs per-profile live evidence;
- BD-008 needs a hosted qualification run;
- CI runs `check-scope --live`.

Taken literally, the first gates could not close until crates existed that cannot be built until those gates close.

## The rule

1. A declared BuildProfile is **active** only when every package its `features` and `process` tables name is a
   member of the Cargo workspace and exposes each named feature, as resolved from locked Cargo metadata.
2. A profile that is not active reports a typed **NOT-ACTIVE** outcome that lists the missing packages and features
   exactly, as proven from that metadata.
   - NOT-ACTIVE is never PASS. It is visible in every report and receipt that mentions the profile.
   - It is non-blocking only while the profile is genuinely inactive.
   - A profile whose packages and features all exist but which fails to resolve is **FAIL**, not NOT-ACTIVE.
3. The live gates (check-deps, check-stack-lock, check-layers and check-scope with `--live`, and the check-ci lane
   receipts):
   - run their full per-profile checks on every active profile;
   - report NOT-ACTIVE for the rest.
4. A bead may close on its gate machinery, its real positive and negative controls, and live results for the profiles
   that are active at that time. The per-profile live obligation moves with the profile:
   - BD-022, BD-025, BD-045 and BD-046 each carry a criterion. If their change makes `m0` or `m0-kill-fsql` active, all
     four live gates must PASS for that profile before they close.
   - BD-107 (GATE-DLV-00, the M0 acceptance record) requires both M0 profiles to be **active and PASS**. NOT-ACTIVE is
     inadmissible there.
5. Activation is one-way. Once a profile is active, any later change that makes it inactive again is a FAIL.

## What it does not change

- No threshold, banned-crate list, licence rule or pin changes.
- Fixture controls stay labelled as fixtures and are never reported as live results.
