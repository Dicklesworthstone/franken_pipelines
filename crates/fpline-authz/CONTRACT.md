# Crate Contract: fpline-authz

- Crate: fpline-authz
- Layer: K
- Subsystem: Plumb, comprehensive plan section 6
- First ship: M0
- Bead: BD-034 (partial; native and full qualification remain open)
- **Earliest consuming bead:** `BD-046` (`fpl-bd-046-k82`)
- Direct dependencies: fpline-claim, fpline-core, fpline-registry

## Purpose

Resolve registered principals, one function and exact scoped roles against an
immutable policy epoch. Bind each session to the core WorldId and the complete
policy digest; reject foreign worlds, stale policy, insufficient roles and
interactive authority writes on the wrong surface. Carry BD-037 session taint.

## Inputs

The service admits a roles registry and authenticates a caller independently.
`RoleRegistry::load` accepts the bounded shared registry TOML profile, with
`registry = "roles"`, `schema_version = 1`, a positive `epoch`, the complete
eighteen-role catalog and a `principals` array. Unknown fields and duplicate
roles, same-world principals, scopes, families or scoped role grants refuse.

A role row has `role`, `source`, `release_scope`, exact `release_families` and
`gym_persona`. A principal has `id`, canonical `world`, `actor_kind` (human,
agent, service), `function` (TF, MF, Neither), explicit `scopes`, and `roles`.
Each grant has `role`, `scope`, a nonempty `designation`, and `task` only for
OqQualified. No wildcard or implied descendant scope is accepted.

`AuthenticatedContext::from_trusted_service` consumes the server's resolved
identity, world, actor kind, function, surface, expected policy pin, recovered
session taint and installed-minter metadata. Construction authenticates no
credential, operator appointment or minter. Request bodies must not supply this
handoff. Roles come from the matching admitted registry row.

## Outputs

The resolved Session provides WorldView and PrincipalView self-introspection,
world/mode/function/scope checks, scoped RoleResolution explanations and the
surface preconditions of interactive authority writes. A resolution is not a
release token, capability, filing act, confidentiality entitlement or receipt.
The service passes successful necessary checks into its actual admission path.

## Invariants

- World parsing exists only in fpline-core. A matching mode cannot substitute
  for the exact deployment, operator or opaque episode identity.
- Every role check rechecks the caller-supplied current policy pin against both
  the immutable epoch and digest. Reusing an epoch for changed content cannot
  carry an old session's authority into the new policy.
- Actor kind and single function must agree with the principal registration;
  a request cannot change either. Unknown principals have no authority.
- Controller and ControllerSupersede have no releasable family. The loader
  rejects any attempt to add one, even in an otherwise valid catalog.
- OQ grants match both task and scope. Other roles cannot carry an OQ task.
- Session labels only join. Taint from another principal or world cannot be
  attached, and a public read cannot clear existing restrictions.
- Shadow cannot report an installed minter. Interactive writes require a human
  on the actual interactive surface in an allowed mode; MCP is never that
  surface, even when its authenticated caller is human.
- The source catalog assigns no principals. A source citation or role definition
  alone therefore gives nobody authority. Descriptive release scopes without
  registered machine families remain unavailable for family resolution.

## Refusals

World/mode mismatch is 305 WorldMismatch. Missing exact role, scope, function,
principal or a mismatched policy pin is 306 RoleNotHeld. An interactive authority
write on an inappropriate surface, actor or registered mode is 309 MintSurface.
Each uses exit 7. Malformed policy data is an explicit InvalidRegistry error,
not an empty policy or a new product refusal code.

## Determinism class

Exact. Registry row and set order are canonicalized through typed values before
BLAKE3 hashing; every accepted field, including source and designation, is kept.
Role resolution uses deterministic catalog order and has no wall-clock reads.
World identity carries no anchor and never changes when a read anchor advances.

## Evidence class of outputs

These are policy resolutions over externally admitted facts, not physical
Claims or issuer acts. No rule verifies a source citation, authenticates a
credential, supplies operator approval or claims statutory compliance.

## Validity domain

The profile's 4 MiB input/replay limits, at most 4,096 principals, 256 scopes and
grants per principal, and 256 exact family names per role. The catalog has all
eighteen defined roles. Function is a single value; route and current-policy
parameters come from trusted service configuration. Services persist recovered
taint and re-resolve/re-authenticate as their current policy changes.

## Oracles

`registries/roles.toml` records the section 6.6 catalog and the explicit family
names in sections 6.6 and 25.6. It is a specification fixture, not a real operator
designation. Synthetic principals exercise positive and negative checks;
world tests share fpline-core's golden corpus. Regression tests cover exact
scopes and OQ tasks, changed policy at the same epoch, unknown principals,
controller exclusions, actor/function mismatch, foreign worlds, MCP, absent
minters and preservation of taint. Tests are authored, not claimed executed.

`tests/e2e/authz_world_principal` runs a cargo-built integration-test executable
through `FPLINE_AUTHZ_TEST_BIN` (or `XTASK_BIN` for the script smoke check).
`FPLINE_TESTLOG_OUT` selects its FMT-TESTLOG-1 output. The scenario constructs
records from actual results, includes source and fixture digests, leaves `gate`
null, and marks qualification unclaimed. Its first step compares the sources
compiled into the executable with the checkout, so a stale binary fails instead
of taking the newer revision's label. The script then runs the shared
FMT-TESTLOG-1 validator over the log and prints its digest.
The manifest independence checker returns NOT-RUN while any physical owner is
missing, and that makes the whole run NOT-RUN. Its current output lists
fpline-hydro and fpline-gym-shadow, and is not an authority/physics replay proof.

## Known gaps

The authentication service and durable session-policy/taint admission are
BD-046. Domain family registration remains required for the OQ, integrity and
MAOP roles whose section 6.6 entries specify descriptive scopes rather than
machine family identifiers. The catalog keeps these family sets empty.

The M1 Gym writer below requires a trusted host to supply each enrolled
principal, recovered read history, current role catalog and episode key.
PrincipalView explicitly reports that M1 wall enforcement is required; holding a
role never substitutes for it. GATE-CORE-03 (BD-150, one million paired token
cases) and GATE-CORE-14 (BD-153, authority/physics independence) remain unqualified.
Actual key, receipt and forecast carrier checks occur in their consuming
services. Opaque alias minting and its independence proof belong to fpline-scored.

Native rch checks, dual-platform execution, the full BD-034 qualification and
closure are not claimed. No physics crate currently exists to provide a real
authority-independence replay; absence of a dependency today is not that proof.

## BD-149 simulation preparations

The scorer owns one `gym::Gym` per simulated episode. The writer uses
the same `effect::step` transition table as the other modes. It binds
the exact episode, preparer, role, destination, workflow, evidence and
payload before review. A request retry reuses its original resolution.
Changed input under the same key gives 560. A material witness change
marks the preparation stale even if the old bytes return. Release then
gives 561 until the caller prepares an eligible successor and obtains
fresh approval.

The scorer supplies a sealed reviewer. Self approval and an AgentOfficer
from the preparer's model family give 322. Only first-party permits are
accepted. A missing permit gives 304, a different world gives 305, and
expiry or nonce reuse gives 308. MCP cannot mint or spend permits.
Release consumes the nonce with the dispatch intent. An uncertain delivery
is probed under a separate repair key against the original intent. The
receiver uses the same receipt for every delivery of that intent.

`Walls` binds five disjoint stores to each principal. A read joins the
labels of the authenticated session and its retained episode history.
Disclosure across a wall gives 301. A session holding non-public TF
information cannot prepare a marketing effect (302). The authorized
BeliefWorld alone supplies the docket, previous releases, differences,
status and cursor. A truth handle gives 610. These synthetic rules make
no real-world compliance claim.

### Billing and tracker preparations

The reducer checks the world, frozen effect digest and permitted transitions
of admitted records. It has no authority to mint a token, release a bill,
file a tracker or post to a book. The service currently records preparation
and withdrawal for simulated bills and true-ups. The preparer needs the
matching role and operator read access to inspect the docket.

```text
fpline effect list --awaiting-release [--family bill|trueup] [--since anc_ID]
fpline effect status eff_ID
fpline effect status PREPARATION_KEY
fpline effect check withdraw --body '{"target":"eff_ID","expect_digest":"DIGEST"}'
fpline effect withdraw eff_ID --expect-digest DIGEST --key KEY
```

Use the preparation's world and authority scope. Status returns the digest.
Here is the fully expanded SYS-A example from the CLI catalog. Substitute
the actual digest, world, scope and effect ID, including the ID in the key.

```sh
fpline effect withdraw eff_1111111111111111111111111111111111111111111111111111111111111111 --expect-digest 1111111111111111111111111111111111111111111111111111111111111111 --key fpline1:sim.w7kq2ma.3e81c0d9:withdraw:SYS-A:eff_1111111111111111111111111111111111111111111111111111111111111111:NT:g0
```

The list groups pending effects by family. A retained anchor limits the list to
new preparations and those whose relevant meter evidence changed since that
cut. A proposal alone does not change the witness. The first adopted
correction beyond its meter cut marks it stale. The last released analogue
and diff are null because these receipts carry no releases.

Withdraw dependent adjustments before their bills and bills before their
true-ups. Retry a lost response with the unchanged request and key, even after
a restart. Replaying a preparation returns its immutable original receipt.
Use status for the current phase. To prepare again after withdrawal, repeat
the owning tariff command with `--supersede PREPARATION_KEY` and a key for
the same slot at exactly the next generation. No approval, delegate access,
sealed scoring or Live authority follows from this simulation path.
