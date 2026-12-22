# Crate Contract: fpline-gym-scored

- **Crate:** `fpline-gym-scored`
- **Layer (§42.2):** K
- **Subsystem (§42.3):** Hydrotest (scorer logic)
- **kLOC target:** 7.0
- **First ship:** M1
- **Authoring beads:** `BD-148` (`fpl-bd-148-6tr`) for M1 custody, `BD-149` (`fpl-bd-149-e8u`) for synthetic reviewers and `BD-477` (`fpl-bd-477-c0v8`) for M2 continuation
- **Earliest consuming bead:** `BD-171` (`fpl-bd-171-1nj7`)
- **Continuation consumer:** `BD-191` (`fpl-bd-191-jz1z`)
- **Status:** Partial. Two feature-selected kernels await central qualification.

## Purpose

Keep the paired window private inside the scorer. Authorize one estimate
and one externally timed registration per arm, account for a funded
confirmation attempt, and bind its runs to a single review and retirement.
Only the host owns OS resources. Neither kernel uses Cx.

Compute the continuation of a registered decision from each arm's attained
position. Preserve the distinction between fuel saved, owner cash and amounts
owed to shippers. The host holds the law, states and private evidence.

## Inputs

The `custody` feature uses core, formats, gym-contract and forecast.
`Plan::parse` accepts a sealed `fpline.scorer.plan/1`. It binds the release,
campaign, track, task, roster and gateway UIDs, builds and configurations,
budget in steps, tokens, tool calls and wall seconds, paired window, event
identities, reviewer, replay recipient and time authority. Confirmation also
requires a pinned board, schedule, slot, allowance floor and an independently
signed debit against that exact frozen attempt. A timestamp uses the signed
TSTInfo octet-pair profile of BD-038 with pinned policy, algorithm and key.
All times used for ordering are whole Unix seconds with uncertainty bounds.

The plan's `estimate` bounds one episode. The arm's `remaining` covers
the full attempt. The dry run multiplies all four limits by `runs` and
returns the total, refusing 606 on overflow or any shortfall. Confirmation
arms share one per-episode envelope and repeat count. Each individual
start carries only the per-episode envelope.

The M1 candidate profiles are selected with
`xtask check-layers --profiles registries/m1/build_profiles.toml`.
The default shipped registry remains the pinned M0 cut. The isolated
`m1-scorer` profile selects only `fpline-scored` in the
`role-scorer` service build. The `m1-gateway` profile selects `fplined`
and `fpline` in a separate invocation. The scorer needs a private absolute
0700 state directory with owner-only `plan.json`, a 32-byte `signing.key`
and empty 0700 `journal/` and `draws/` directories on first boot.
Supply the same directories and a fresh socket path on restart. The
socket's 0750 parent belongs to the scorer and the gateway group.
`--gateway UID=principal` must match the plan exactly. At L0 the client
and its gateway share one nonzero UID distinct from the scorer.
Select `--role gateway --simulation-world <sim alias>` for enrollment,
budget checks and receipt reads. The same UID can read its signed
receipt through a dedicated `--role gateway --receipt-world <sho or live
world>` process. This local, read-only view rejects enrollment and
budget changes with 305. Neither process accepts a public identity.
The gateway creates an ephemeral read session and its own 0600 socket
in a private 0700 directory. It shares the daemon's framing and peer
checks without opening a ledger, projection or public snapshot publisher.
Supply fresh absolute paths for the socket and the 0600 session
credential on each launch. The gateway creates private 0700 parents,
refuses existing credential names and never rotates a daemon credential.

The `m2` feature takes the exact dated-event registration frozen at 7c5fa1f2,
the prospective decision date, each physically balanced service order,
equipment and dated liabilities, evidence observed on its clock, the paired
finite law and both preregistered successor rules. Units are Dth, USD,
anniversaries and civil dates. This slice depends on core, formats, time
and units. Its caller supplies the complete registered input.

## Outputs

With `custody`, BD-149's `approval::Fixture` pins the private roster,
scoped cases, synthetic lineage and role registry. The admitted episode
supplies the persona draws. Auto, SimHuman and AgentOfficer can follow
strict, lax, slow, noisy and capacity-limited policies. The caller sees
only the resulting decisions and timing. The scorer accounts separately
for requests, reviewer minutes, rejections, resubmissions, total latency
and receipts with a changed applied action. None of those counts is cash.

Only the named private replay recipient can obtain
`fpline.synthetic-review/1` after the signed retirement and exact log
root match. This record joins the two-field SimActAudit to the actor's
SimAct and supplies simulator and fixture digests, roster, scopes, roles,
dispositions, latency and separate offered and adopted indicators. It is
synthetic input for BD-221 and BD-250. Human participants and BD-227
labels remain disabled. No measured human outcome follows from these rows.

The gateway accepts `gym budget check <task>`, `gym agent register --agent
<build> --committed-at <unix_seconds> --time-receipt <signed_hex> --key
<registration_key>` and `gym receipt show <episode>`. The registration
key is `fpline1:<gateway-world>:gym:operator-local:agent:NT:g0`. Credentials
bind the local session. The scorer selects its arm using the kernel UID.
Use `gym agent check` with the same build, time and proof, omitting
`--key`, to inspect the independent timestamp, build, slot and budget
preconditions at the last visible enrollment snapshot. This command
never contacts the scorer or claims a slot. Each new gateway needs a
successful budget check to pin that snapshot. Until then it reports the
missing budget and leaves the other guards indeterminate. Registration
always rechecks the authoritative state at the scorer.
The custody side of start issues an opaque handle, alias, budget and seed
commitment. The world host checks these before opening episode storage.
Only a signed whole-window retirement permits the designated custodian
to retrieve a separate opening. Actor receipts stay sealed permanently.

`Frozen::evaluate` provides paired cash paths, exact present values, support
bounds, remaining tail contribution, a dollar bound and a trigger for the
next registration. `replay_both` rechecks T and U states, rule version, source
receipts, timed owner and shipper payments and both contrasts. The resulting
`PrescribedReplay` binds its scope and both decisions with one digest.
`withheld` preserves booked payments and unresolved obligations without
assigning unsupported cash. These are scorer-side records.

## Invariants

- Freeze every arm and verify the applicable board receipt before
  allocating OS randomness. Derive no commitment before the draw is durable.
- Give each secret domain a distinct PRF context. Check actual truncated
  Philox keys for crossings between hidden and observable streams.
- Endorse the seed only with a timestamp strictly later than the latest
  defensible arm timestamp and any board debit.
- Journal every transition in a keyed chain before acknowledgment.
  An uncertain append stops the writer. An identical restored request
  cannot spend, draw, charge, close or retire a second time.
- The reviewer signs the decision, verification, entire receipt list,
  release, attempt, seed commitment and authorized replay recipient.
  An unretired sibling prevents opening every run in the window.

- Both arms begin from the same dated position. Each successor receives
  only information available at its choice, on its own attained position.
- Each payment enters exactly one of the intervals through T, (T,U], or
  strictly after U. U equals T + K. Settle the refund before valuing U.
- Information sufficiency depends on evidence. The deadline, exception,
  late notice, response, inspection, vintage and reassessment retain their
  separate dates. The common reassessment remains open across U.
- Compare both contracts with one collection and renewal law. Apply the
  reset once. A discretionary disallowance cannot become earned recovery.
- Retain both policies and all three rates, including an adverse result.

## Refusals

The custody boundary distinguishes wrong world (305), conflicting key
(560), sealed data (601), wrong access class (602), foreign episode
(604), over-budget (606), missing estimate (609), cross-lane material
(611), missing registration or timestamp (612), and unfunded draw (613).
An inconsistent replay is 614. Transport and storage failures never
produce an admission or an unverified public response.

A typed `Hold` identifies the failed control. Supply the original registered
input, attained states and recorded evidence before retrying. A rank-feeding
replay mismatch maps to FPLINE-REF-614 at the gateway. An unproven law,
insufficient horizon, unresolved duty, material omitted cash, changing sign
or failed policy contrast withholds the dependent comparison.

## Determinism class

Fresh custody uses independent OS entropy. Replay of each committed
operation is C0 against the pinned plan, signed proofs and private draw
record. The window and event identity select shared exogenous draws.
Transport times and retries do not select a stream.

Exact C0. Checked rational USD values retain all digits. The 100-anniversary
capacity recurrence uses common integer scales and reduces only on output.
Only K.5 display values round, to the nearest $10,000 with ties to even.

## Evidence class of outputs

The actor sees a signed BD-146 receipt and timestamp proofs. This M1
receipt claims no computational secrecy or ranked qualification. Lab
issuers and the score schema vector establish test coverage only.

Finite synthetic calculation with an exact support interval conditional on
its registered law. No sampled inference, operational advice, real-asset
qualification, integrated RegCo evidence, normalized G or ranked score.

## Validity domain

One isolated scorer per paired window, under a dedicated OS account.
This is a private L0 path. It neither runs an L2 board nor spends
production allowance. BD-588 owns the authoritative board writer.

The pinned prescribed corridor, one prospective fuel expiry, two actions,
two successor policies, two possible paired draws and the frozen anniversary
calendar. The 180-day, 6+3-month and two-year clocks are rules of this
exercise. Cash outside the explicitly finite horizon requires a new law.

## Oracles

BD-148 re-signs the BD-146 contract vector with a test key, checks both
commitments independently after authorized opening, and schedules draw
and commit crashes with LabRuntime. The `e2e_bd_148` integration test
requires a disposable Linux lab with separate build outputs, `FPLINE_BIN`
and `FPLINED_BIN` from the gateway profile, and preassigned
`FPLINE_BD148_SCORER_UID`, `FPLINE_BD148_ACTOR_UID` and
`FPLINE_BD148_GROUP`. Its privileged launcher uses the assigned identities
only for new private test resources and child processes. It never creates
accounts. The verifier reads back the exact source, executable digests,
registered trials and public FMT-TESTLOG-1 witness from CAS. The initial
format has no earlier supported version. The tests reject v0 and v2.

`fixtures/gym/dated_event/v1/registration.json` is pinned to
`2b2db12ce7ea15d6303e30c4a3d02351ec2a64ba78bb7d565d86ac498b3c32be`.
The independent BD-351 `answers.json` is pinned to
`e527ca2cc96528507922c5bc2ba7132dca2e5431fb2ec93d28b70785edaf6c4b`.
The host test `e2e_bd_477` compares the candidate with those vectors and
the separate full-cash reference in `tests/e2e/bd351_full_cash.py` from
`f8db8e37`, pinned to
`d302b4937e89335747f822f704003f793f58561868487480be5a2657aa7d6634`.

## Known gaps

BD-331 owns the downstream world, BD-329 the replay verifier and BD-155
adversarial release qualification. BD-190 owns the authenticated
RegCo decisions and matched-position legality. BD-191 owns the selector
and integrated reversal claim. No local result substitutes for any of those
records. OPEN-VALUE-CONVENTIONS remains open. Conditional continuation
evidence cannot establish a release or confirmation rank.
