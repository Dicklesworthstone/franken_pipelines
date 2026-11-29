# Round 1 plan review · cod1

Parts I, II and V. Line numbers refer to the assembled 17,860-line plan.
Changes are ranked by expected value.

## R1-cod1-01 · Remove the frankensim dependency that survives the dependency firewall

**Sections affected** Part II crate table and §§7.4, 10.2, 10.6 · Part V §§39.4, 41.7, 41.10, 42.3, 43.4

The M0 forecast crate imports three frankensim leaves in Part II and zero in §42.3. The M0 hash and deterministic-math lifts also import covered source even when the build graph is clean. A Ratebase fixture can therefore pass an import check while still needing a rights decision which D-12 puts outside the milestone's dependencies. Give the early build an independently sourced foundation and test the exact locked distribution, including source and test fixtures. Keep frankensim consumers behind their D-28 admission track. Source for scope and defaults is B7 FINAL D-12 and D-28. Apply that scope to other covered siblings according to their recorded rights disposition.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1112,1 +1112,1 @@
-| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors, reference classes; shared with Hydrotest (§10). It consumes `fs-evidence`, `fs-eproc` and `fs-robust` by pinned rev (D-28). |
+| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors and reference classes (§10), shared with Hydrotest. Its M0–M2 implementation uses the local Claim contract and independently sourced scoring and monitoring primitives [DESIGN; D-12]. |
@@ -1670,1 +1670,1 @@
-| NL-1 | A derived claim's colour is `fs_evidence::color::compose` over its inputs and never exceeds the weakest; headlines use `fs_robust::weakest_color` [FACT, frankensim `crates/fs-evidence/src/color.rs:848`, `crates/fs-robust/src/lib.rs:181` @ `93cb0d8678`, 2026-11-27] |
+| NL-1 | The local evidence algebra composes the input ceilings and cannot exceed any of them. Headlines use the same rule. A D-28-qualified adapter must demonstrate parity on the shared colour subset and preserve any stricter local ceiling [DESIGN]. |
@@ -2166,3 +2166,3 @@
-3. **A flip margin with probability `NotStated`**: the smallest perturbation that changes the decision, from
-   `fs_evidence::FlippingUnknown` [FACT, frankensim `crates/fs-evidence/src/uncertainty.rs:847` @ `93cb0d8678`]. It
-   is the honest default when no reference class is verified.
+3. **A flip margin with probability `NotStated` [DESIGN]**: the smallest registered perturbation that changes the
+   decision. Use this default without a verified reference class. A D-28-qualified `FlippingUnknown` adapter can
+   supply the same interface after parity on the local fixtures.
@@ -2288,2 +2288,2 @@
-| Coverage | Interval hit rate vs nominal | `fs_eproc::BernoulliMixtureCs` [FACT, frankensim `crates/fs-eproc/src/bernoulli.rs:68`]. Valid only on 1-step-ahead, non-overlapping forecasts. |
-| PairwiseRace | Model A vs model B on a shared loss | `fs_eproc::PairwiseRace` [FACT, `crates/fs-eproc/src/lib.rs:171`]; refuses losses outside its declared span |
+| Coverage | Interval hit rate vs nominal | Local Bernoulli mixture confidence sequence with its registered conditional-coverage assumptions and non-overlapping, one-step-ahead admission rule [DESIGN]. |
+| PairwiseRace | Model A vs model B on a shared loss | Local sequential comparison with a named loss-span and null contract. Refuse out-of-span losses and keep unqualified monitoring descriptive. Qualify any later D-28 adapter against the same fixtures [DESIGN]. |
@@ -11160,4 +11160,1 @@
-- **Hash implementation at M0 [DESIGN].** The D-12 firewall forbids an M0 build dependency on frankensim, so
-  `fpline-core::hash` lifts `fs-blake3/src/lib.rs` with a `lifts.toml` row, exactly as mining did
-  (`franken_mining/registries/lifts.toml:25-31` @ `1ea859e77`) [FACT for the precedent]. At M3 the lift retires in
-  favour of the leaf closure's `fs-blake3` if a 10⁴-input golden digest matches (§41.7).
+- **Hash implementation at M0 [DESIGN].** Select and pin an independently sourced BLAKE3 implementation with documented provenance and rights disposition. Verify official digest vectors and the canonical batch and CAS encodings. Keep the algorithm and durable bytes fixed across any qualified implementation replacement.
@@ -11679,5 +11676,3 @@
-| Planned lift | Why it is lifted, not consumed | Retires when |
-|---|---|---|
-| `fs-blake3/src/lib.rs` → `fpline-core::hash` | M0 needs BLAKE3 for the CAS before the D-12 firewall allows frankensim | M3, if the leaf's 10⁴-input golden digest matches |
-| `fs-math/src/det.rs` → `fpline-core::det` | M0 Ratebase and the M1 gym need deterministic transcendentals (§43.4) | Same |
-| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` (only if INT-FSIM-PACK-00 fails) | The compiler is not in a leaf | `fs-matdb-compile` lands (ask C7) |
+| Planned lift | When eligible | Retires when |
+|---|---|---|
+| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` | After a failed INT-FSIM-PACK-00 spike and an applicable recorded rights disposition (D-12, D-28) | `fs-matdb-compile` lands (ask C7) |
@@ -11730,3 +11725,1 @@
-- **Milestones.** M0: lifts of hash and det. M1: the `fpline-eos` port and the `fpline-integrity` cards. M3: FD-FSIM-00
-  leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike (or lift), GATE-GYM-MEMO-01. M4: simworker. M5: the
-  integrity FEM cross-checks for the evidence map. M6: first donations merged [TARGET].
+- **Milestones [DESIGN].** M0: independently sourced hash and deterministic arithmetic. M1: clean-room `fpline-eos` and `fpline-integrity` cards. M3: admitted FD-FSIM-00 leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike or eligible lift, and GATE-GYM-MEMO-01. M4: simworker. M5: qualified integrity FEM cross-checks. M6: first donations merged [TARGET].
@@ -11797,1 +11790,1 @@
-| `fpline-core` | S0 | Trench, Plumb | std; lifted hash and det (§41.7) | 8 | M0 |
+| `fpline-core` | S0 | Trench, Plumb | pinned independent hash and deterministic arithmetic providers (§39.4, §43.4) | 8 | M0 |
@@ -11998,4 +11991,1 @@
-- **Transcendentals.** K and E outputs use `fpline-core::det` (exp, ln, pow, sin, cos, atan2, cbrt), lifted from
-  `fs-math/src/det.rs` as mining did (`franken_mining/registries/lifts.toml:17-23`). `f64::exp` and the other libm calls
-  are `clippy::disallowed_methods` in K and E. `sqrt` is IEEE correctly rounded and allowed. `mul_add` is used only
-  inside `det`.
+- **Transcendentals [DESIGN].** K and E call a small project-owned `det` interface backed by independently sourced, pinned implementations for the functions each milestone needs. Admit functions individually with an independent numerical oracle and KA-SUB-12 replay vectors. Keep direct platform-libm calls outside certified paths and pin the provider and flags in the stack lock. As part of M0–M2 scope checks, verify the wedge and RegCo profiles from a checkout containing only declared inputs, with neither frankensim nor FA artifacts. Inspect the resolved build, test and tooling closures and the source/fixture manifest, including copied code. Record covered dependencies under D-12 before build, tool delivery or evaluation.
```

**Confidence** high  
**Category** architecture

## R1-cod1-02 · Give effect release a durable, single-use transaction

**Sections affected** Part II §6.4 · Part V §§39.7, 39.9

A token currently covers prepared bytes while the receipt may say a different action was applied. A role can also change between prepare and release. If token consumption and dispatch intent can persist independently, losing an acknowledgement leaves the retry free to duplicate a release or strand it. Split the authorization decision from any delivery that cannot share its transaction. The shield receives the same world semantics, while the reviewer sees the exact release payload. These cases belong in the existing crash lab, including the boundary after applying an action but before acknowledging.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1209,2 +1209,1 @@
-Every effect in every world follows one automaton [DESIGN, MOR C117; E004]. It is encoded as data, with a cancel
-edge from every non-terminal state and a single `step(state, event) → Result<State, Refusal>`.
+Every effect follows one automaton [DESIGN, D-01]. Withdrawal is permitted before durable dispatch intent. After that point, cancellation records a request or a compensating effect with its own key, and reconciliation establishes whether the original applied.
@@ -1213,5 +1212,6 @@
-Draft ──prepare──► Prepared{eff_, digest, key, world, role_required, evidence[], expires}
-Prepared ──token(tok_)──► Released ──dispatch──► Dispatched ──ack──► Receipted{rcpt_} ──► Reconciled
-Prepared ──(Shadow: no minter)──► Counterfactual{fc_} ──resolve──► Resolved{score}
-Prepared ──► Refused{code} | Withdrawn | Expired
-Dispatched ──no ack──► Indeterminate ──reconcile(key)──► Receipted | Failed
+Draft ──prepare──► Prepared{eff_, digest, key, world, role_required, evidence[], expires}
+Prepared ──token + current witnesses──► Released{durable dispatch intent}
+Released ──deliver──► Dispatched ──ack──► Receipted{rcpt_} ──► Reconciled
+Prepared ──(Shadow: no minter)──► Counterfactual{fc_} ──resolve──► Resolved{score}
+Prepared ──► Refused{code} | Withdrawn | Expired
+Released or Dispatched ──unknown delivery──► Indeterminate ──reconcile(key)──► Receipted | ConfirmedNotApplied
@@ -1220,5 +1220,3 @@
-- **Prepare** freezes the body, which names the Claims and LegalFacts it relies on, and computes
-  `digest = BLAKE3(canonical body ‖ world_id)`. **Release** needs a token whose caveats match digest, world and role.
-  Without one it is FPLINE-REF-304 (exit 7). No fallback path exists, so nothing fails open.
-- **Receipt** `rcpt_` records the *proposed* and the *applied* action, which differ when the legal shield (§7.5)
-  tightens it; the gym scores that gap (§6.7). **Indeterminate** (exit 9) is reconciled by key, never retried blindly.
+- **Prepare [DESIGN].** Freeze the proposal, evidence references, required scope, world, authorized recipient and exact release payload and its versioned canonical encoding. Bind all of these fields in the approval digest. When a deterministic constraint changes that payload, show the change before approval and bind both proposal and release digests. Simulated world responses to delivered actions remain part of the receipt under D-06.
+- **Release [DESIGN].** The owning writer checks the bound world, effect, scope and role, current attestation and recipient route, expiry, unspent nonce and relevant state witnesses together. Commit the spent nonce, state transition and queued intent in one batch. A material change to the approved payload or its relevant witnesses requires a superseding preparation and a new per-effect approval. A role or recipient revocation prevents new delivery of an undelivered live draft. D-02 flags and D-04 routing apply at rendering and delivery.
+- **Receipt [DESIGN].** Record the proposed and approved digests, destination, applied action and authoritative acknowledgement provenance. The receiver deduplicates by durable intent identity. Where a destination cannot prove deduplication or non-application, keep the delivery indeterminate and escalate for reconciliation. Exit 9 returns the original intent and status action.
@@ -11232,1 +11230,1 @@
-| OB-EFFECT | An effect is prepared | A token decision by the mode's minter (D-01), then actuals reconciled in the gym | §6 |
+| OB-EFFECT | An effect is prepared | Resolve by its recorded decision deadline through refusal, withdrawal, approval or Shadow counterfactual. A durable dispatch intent retains a delivery and reconciliation obligation through any unknown outcome (§6.4) | §6 |
@@ -11246,2 +11244,1 @@
-checks that every state is reachable, no non-terminal state is dead, every non-terminal state has a cancel edge, and
-Petri token conservation holds per obligation kind: reserved = committed + aborted + live. At runtime every transition
+checks that every state is reachable and every non-terminal state can advance, withdraw or reconcile under its declared transition rules. Petri token conservation holds per obligation kind: reserved = committed + aborted + live. [DESIGN] At runtime every transition
@@ -11320,1 +11317,1 @@
-| Durable commit | 250 ms, priority 200 | Refuse the batch (exit 6); retry with the same batch id |
+| Durable commit | 250 ms, priority 200 [TARGET] | Exit 6 only when the writer proves no commit. An unknown result after submission returns 505/exit 9 and a batch-id lookup with authenticated status access |
```

**Confidence** high  
**Category** robustness

## R1-cod1-03 · Enforce function walls on data and on every output of a tainted session

**Sections affected** Part II §§6.10, 7.3, 7.5 · Part V §§45.2, 45.3

The plan calls its confidentiality relation a join-semilattice but lists incomparable labels without representing their join. Part V gives a chain where a higher class could accidentally imply permission to read a different shipper's material. The memo rule also admits summaries based only on cited inputs, so an incomplete citation list loses the sender's read history. Use one compartment-based authorization model at both ends of every channel. An allowed joint reader needs all applicable permissions. A sender's sticky taint covers omissions in its provenance; independent public release remains a separate typed act.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1528,3 +1528,3 @@
-cognition-plane records, never effects, so none needs a token or reaches a controller: `Directive` (`dir_`, sender's
-lane, 301 or 302 above what the receiver may read); `Report` (`rpt_`) and `Escalation` (`esc_`), lane = join of the
-cited records (NL-7); `PublicRelease` (`pub_`, the 358.7(a)(1) route); and the lawful channels above, with
+  cognition-plane records, never effects, so none needs a token or reaches a controller. `Directive`, `Report` and
+  `Escalation` join the sender's session taint, all cited inputs and the channel's restrictions (NL-7), before the
+  service checks the authenticated recipient. `PublicRelease` (`pub_`) and lawful channels apply their own scoped rules,
@@ -1657,1 +1657,1 @@
-| `redacted{lane}` | Exists, but the viewer lacks the capability | CEII alignment sheets; another shipper's nominations |
+| `redacted{lane}` | A value is withheld for a viewer who may know the record exists. When existence is restricted, use the same response as an absent record [DESIGN]. | A published order's nonpublic attachment |
@@ -1716,4 +1716,1 @@
-**Confidentiality lattice and world taint** [DESIGN; MP INV-007; MOR C128]. Confidentiality is a join-semilattice:
-`Public < Internal < {ShipperConfidential(s), NonPublicTF, OperatorConfidential(opid), CEII(purpose), SSI}`. The
-elements in braces are mutually incomparable, and ShipperConfidential(s₁) is incomparable with ShipperConfidential(s₂).
-A derived object's class is the join of its inputs' classes. Three pipeline additions:
+**Confidentiality and world taint [DESIGN; D-05].** Each label is an audience and a set of required compartments and purpose restrictions. Public is the empty requirement set. Internal, shipper, operator, NonPublicTF, CEII and SSI restrictions can coexist. Join accumulates every restriction and intersects authorized audiences and purposes. A viewer must satisfy the entire result under the active world, principal and entitlement policy. With no eligible audience or purpose, withhold. Apply the join to typed values, free text, artifact handles, job metadata and agent-authored outbound records, with the sender's active taint included where applicable.
@@ -12246,3 +12243,1 @@
-Lanes form a lattice: Public < Commercial(shipper) < Walled(function) < Restricted < CEII < SSI. A derived object takes
-the join of its inputs (INV-OT-04, most restrictive). An output to a lower lane refuses (FPLINE-REF-380).
-Declassification needs a human token with a reason (FPLINE-REF-384).
+Use §7.5's single label and release policy [DESIGN]. Every renderer, index, cursor, cache and document export checks the same authorization intersection. A scoped human release must match the registered purpose and recipient and may only remove restrictions the authority can release. Unavailable records follow the existence-disclosure rule in §7.3 (380, 384).
@@ -12280,1 +12275,1 @@
-| **Channel records** (IW-04) | `Directive` (`dir_`, superior to subordinate; lane = the sender's session lane; refused with 301 or 302 if it exceeds what the receiver's function may read); `Report` (`rpt_`; lane = the join of its cited records, so a summary never lowers it, and reading it joins the reader's taint); `Escalation` (`esc_`, a decision request, laned as a Report); `PublicRelease` (`pub_`, the 358.7(a)(1) route). §6.10's lawful channels become typed records too: an MF principal's own service request (358.7(b)), written consent (358.7(c)), recorded exchanges (358.7(h)) and `EmergencyExchange`. `memo register` writes them to the episode log in the gym and to CELL-QUAR in Shadow and Live |
+| **Channel records** (IW-04) | §6.10 owns memo labels, audience authorization and the typed release exceptions. Apply those rules to inbox indexes, deliveries and retries. GATE-ORG-01 exercises a TF-tainted message consisting only of Public citations, a multi-shipper artifact and the allowed public release of the same observation at its posting boundary [TARGET]. |
```

**Confidence** high  
**Category** robustness

## R1-cod1-04 · Publish consistent anchors across dependent records

**Sections affected** Part II §9.7 · Part V §§39.3, 39.8, 39.12

A non-dangling reference is insufficient for an internally consistent company view. A prior-period adjustment can update the allocation before its close invalidation and correction obligations become visible. A reader can then see the new quantity with an old finalized workpaper and prepare an effect that draws on both. Use the existing single host to publish dependent records as one recoverable unit. Scope the extra serialization to coordinated writes. Per-context readers and projectors can still fan out once the cut is published.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2101,2 +2101,1 @@
-An **anchor** is a high-water mark `(log, seq, digest)` on the single-writer log (D-29), with room for a vector of
-marks later. Each query takes an anchor and a filter [DESIGN]:
+An **anchor** is Trench's published causal cut over committed context heads (§39.8). A one-context cut contains one `(context, seq, digest)`. Every query takes a cut and a filter [DESIGN]:
@@ -11135,4 +11134,1 @@
-**Commit with witnesses [DESIGN].** The writer's narrow combiner checks every witness against an in-memory keyed index
-rebuilt from the log at open. Examples: "`ff_…` vintage 2 exists and is not superseded"; "TRF sheet X is `effective` on
-2026-07-01"; "Σ allocations at PT-y for gas day d equals the measured quantity exactly". A failed witness refuses the
-batch with exit 6, and the caller recomputes. This is optimistic concurrency without a database.
+**Commit with witnesses [DESIGN].** A context writer validates witnesses against the current committed head. For dependent writes across contexts, the same host's combiner serializes validation and publishes one durable commit record naming all staged deltas and their exact heads. Staged deltas are invisible before that record. Recover by journal replay, preserving the original batch id and resolving its reserved obligations before publication. Use this path for dependent changes such as a superseding allocation, the invalidation of a dependent close and its OB-PPA obligation. Independent writes continue on their own context writers.
@@ -11252,3 +11248,1 @@
-- **Anchors (FMT-ANCHOR-1, `anc_`).** `{contexts: {context → seq}, state_roots, registry_epoch, schema_epoch,
-  policy_epoch, tz_snapshot, stack_lock_digest, code_rev, record_time}`. Every envelope (§44.2) names the anchor it was
-  computed at. "As known at" queries resolve against an anchor, never against "now".
+- **Anchors (FMT-ANCHOR-1, `anc_`) [DESIGN].** Store context sequence and digest heads, commit-record head, state roots, registry/schema/policy epochs, tz snapshot, stack-lock digest, code revision and record time. Publish a cut only after every coordinated commit included in it is complete and every dependency is included. Multi-context reads pin one cut. A projector proves that it serves the entire cut or serves an explicitly older ready cut when the caller permits that. Every envelope names the served anchor.
@@ -11276,3 +11270,1 @@
-- **Cross-context references** are `(context, seq, digest)` triples. A dangling-reference checker runs on every anchor
-  publication, and a Claim whose reference dangles is not published. This is the one part of mining's gluing check kept
-  on a single node, because it is cheap.
+- **Cross-context references [DESIGN].** Resolve `(context, seq, digest)` against the published cut and reject dangling references. In GATE-TRENCH-LAB-01, crash after each participant stage and immediately before and after the commit record. The reader, the rebuilt projection and the resumed writer must each observe either the entire prior-period adjustment and dependent state transition or the preceding cut, with no duplicate application [TARGET].
```

**Confidence** high  
**Category** architecture

## R1-cod1-05 · Bind service sessions to principals and authenticate the dispatch path

**Sections affected** Part V §§44.5, 45.6

The privacy and mint boundaries depend on the service knowing which principal actually sent a request. A peer UID identifies a process account, while OrgSpec principals can share infrastructure. If a gateway accepts a caller-supplied principal or a cached allow decision after a reconnect, the UI's tool exclusions have no authority effect. Resolve credentials to a single server-owned session context and apply the registry policy at dispatch, including for internal and offline consumers. This is useful as soon as the two-chair fixture exists.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12177,2 +12177,1 @@
-- **`fplined`** serves all three over a local Unix socket with peer-uid checks, with no network listener until the M6
-  read-only API (D-12).
+- **`fplined` [DESIGN].** Use the local Unix socket with peer-uid checks and server-issued process or session credentials. Each binds one world, principal, role set, policy epoch and audience. The gateway authenticates the original principal, and the service derives the effective identity from that binding on every call. Validate the generated verb's class, capability and mode at dispatch. A rejected or stale session cannot transfer a cursor, cache entry or resume handle to a different principal. Through M6 only the read-only API may add a listener under D-12.
@@ -12324,3 +12323,1 @@
-- **HumanAuthorityToken (`tok_`)** (MP §31): a first-party macaroon bound to one effect digest, valid ≤ 15 min, with a
-  single-use nonce. It is minted only by `fpline auth mint` on an interactive terminal, never through MCP or by an
-  agent. In Gym mode, tokens are environment-minted (D-01).
+- **HumanAuthorityToken (`tok_`) [DESIGN].** §6.3 owns the human and Gym minters. Limit the Live mint endpoint to its dedicated credential and authenticated interactive workflow. Refuse mint at service dispatch for any agent or MCP credential under FPLINE-REF-309. Under GATE-CORE-05 exercise two same-uid principals and both direct and relayed requests, then reconnect after an entitlement change. Require the same decisions on reads, caches, replay/status lookup and writes [TARGET].
```

**Confidence** high  
**Category** architecture

## R1-cod1-06 · Checkpoint what the agent actually saw and submitted

**Sections affected** Part V §§39.3, 39.8, 43.6 (interfaces to §§30.6, 35.8)

Recomputing an episode epoch from seeded world streams reconstructs plant behavior. It does not recover a previously billed model call, a reviewer response or an agent action received after the checkpoint. Double billing, skipped attempts and divergent resume are possible even with a reproducible plant. Persist the small decision transcript at the input/output boundary and retain checkpoint-based replay for bulk world state. This also makes the D-23 audit complete across restarts.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11143,3 +11143,1 @@
-- `Episodic`: group commit with fsync at each management-epoch checkpoint and at episode seal (SLO-SUB-02). For an
-  episode's own log. A crash between checkpoints loses at most one epoch, which the episode engine recomputes
-  deterministically from the checkpoint and its seed-derived streams.
+- `Episodic` [DESIGN]: group-commit reconstructible world events at the management checkpoint and at seal (SLO-SUB-02). Before delivering a non-reconstructible outcome to an agent, or applying an accepted command from it, journal the exchange id, accepted command, observation and response digests, action disposition, applicable charged-call receipt and obligation transition. Record any body needed for resume in the principal's eligible lane. Recover from the last complete checkpoint plus admitted exchanges. For a pending provider call, reconcile its original attempt and accounting before any newly charged retry.
@@ -11279,4 +11277,1 @@
-- **Replay.** `fpline replay verify --anchor <anc_>` rebuilds every projection from genesis and compares digests.
-  Episode replay follows D-20: the scorer draws each world seed from OS entropy with a ≥ 128-bit nonce, publishes only
-  its hash commitment in the preregistration, and reveals the preimage after the release decision (MOR C017, C029);
-  replay must then reproduce every observation digest and the scorecard digest (PO-TRENCH-6).
+- **Replay [DESIGN].** `fpline replay verify --anchor <anc_>` rebuilds projections and compares digests. Episode verification feeds the recorded calls and dispositions to the pinned engine and validates observation and scorecard digests under D-20 and §43.1. It never queries a model provider. Gate the transcript on a crash before provider acknowledgement, after acknowledgement, and after a visible result but before the next epoch checkpoint. Require identical resumed obligations, accepted actions and charge accounting to the uninterrupted run [TARGET; PO-TRENCH-6]. Confirmation transcripts remain within the D-20 seal and principal lanes until authorized release.
```

**Confidence** high  
**Category** robustness

## R1-cod1-07 · Make a cross-epoch management handoff the M2 company acceptance fixture

**Sections affected** Part I §5.1 NS-06 · Part V §44.3

The existing dated-event fixture can demonstrate a different best action inside a kernel while the agent lacks the workflow to find the deadline, assign responsibility, survive a pause and act on the new decision. Use the existing single-corridor RegCo fixture and make the same case a short workbench rehearsal. It links the wedge to the company manager with one observable result and exercises decisions that change capture and refund exposure. At M4, function-walled parties can exercise the same workflow on an approved common constraint without exposing their private inputs. GATE-PROG-01 retains D-12's existing evidence and timing requirements.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1007,3 +1007,1 @@
-- **TARGETs.** The GATE-CAP-01 ladder pilot matches parent disclosures (M1). 0 renewals exceed the maximum rate under
-  ROFR (724). At M2 a dated expiry changes the best cross-epoch action (B7 FINAL D-12). A renewal that changes branched
-  flows invokes at least the qualified steady limit (B7 FINAL D-15).
+- **TARGETs.** The GATE-CAP-01 ladder pilot matches parent disclosures (M1), and 0 renewals exceed the applicable ROFR maximum (724). At M2 a fresh synthetic-company agent uses one single-corridor expiry-to-rate case: find the dated expiry, assign a named synthetic function a decision with an acceptance deadline, cite its RateBasis and capture clause, prepare the chosen renewal or turnback, then reconcile the simulated receipt into the next rate review and compare it with doing nothing. A paused run resumes with the same outstanding decision, deadline and obligations. Change only the dated event in a paired fixture and verify the registered best cross-epoch action changes (D-12). At M4, repeat across walled principals using a visible company-level budget and independently eligible responses. Require a qualified steady limit for branched feasibility under D-15.
@@ -12107,1 +12105,1 @@
-| **Bare `fpline`** | Triage: mode, principal, latest anchor and "since your last anchor" counts, health summary, live obligations and three `next_actions` |
+| **Bare `fpline`** | Triage [DESIGN]: mode, active principal, latest visible anchor and health. Show due work and approval/reconciliation status scoped to that principal, ordered by due time and materiality with a stable tie-break. Each item carries its PositionEvent or obligation reference, owner, deadline, dependency and one eligible continuation. Build the M1 list from existing obligation and PositionEvent records, and exercise resumption through NS-06 at M2. |
```

**Confidence** high  
**Category** feature

## R1-cod1-08 · Give retries a stable world namespace and a specific original operation

**Sections affected** Part I §5.1 NS-11 · Part II §§6.3, 6.4, 6.13 · Part V §44.4

ShadowPublic includes the read anchor in WorldId, while its keys all carry `shp`. New filings could therefore change the world digest during reconciliation without changing the key. The global "original receipt" promise also conflicts with prepare returning an effect that may have no dispatch receipt yet. Separate stable deployment identity from snapshot versions, enforce generation as a compare-and-transition on the logical slot, and return the original typed operation result only to an authorized caller. This retains the D-32 grammar and D-01 contract across modes.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1067,2 +1067,1 @@
-- **TARGETs.** Verb calls are byte-identical across modes (GATE-CORE-04, M1). There are 0 cross-world verifications in
-  10⁶ cases (GATE-CORE-03), and no mint succeeds outside Live (309). Any real-operator deployment is owner-only (D-I).
+- **TARGETs.** The same canonical intent and schema run through every mode (GATE-CORE-04), with deployment-bound key fields supplied by the authenticated client adapter. GATE-CORE-03 permits 0 cross-world verifications in 10⁶ cases. User-facing mint succeeds only in Live (309). Any real-operator deployment is owner-only (D-I).
@@ -1176,4 +1175,4 @@
-    Sim { alias: EpisodeAlias, scenario: ScenarioId, seal_commitment: Blake3 }, // Gym; only alias leaves fpline-scored
-    ShadowPublic { anchor: AnchorId },                       // Shadow on the public lane
-    ShadowOperator { opid: Opid, anchor: AnchorId },         // Shadow on operator extracts (owner-gated, D-I)
-    Live { opid: Opid, operator_ref: OperatorRef },          // Live-advisory (owner-gated, D-I)
+    Sim { alias: EpisodeAlias },                 // Sealed scenario mapping remains in fpline-scored
+    ShadowPublic { deployment: DeploymentId },
+    ShadowOperator { deployment: DeploymentId, opid: Opid },
+    Live { deployment: DeploymentId, opid: Opid },
@@ -1239,7 +1238,7 @@
-Rules [DESIGN]: every `prepare`, `admin` and `record` verb takes a key (a `record` verb appends an observation or
-attestation to the log, with an authenticated principal and no token). The same key and body returns the existing
-`eff_` (`already_prepared`, the only replay word, exit 0); the same key with a different body is FPLINE-REF-560
-`KeyConflict` (exit 6), the only conflict code; a key naming another world is FPLINE-REF-305, so one nomination in
-two worlds never collides. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
-`fpline1:sim.w7kq2ma.3e81c0d9:fa.close-afudc:BK-RC1-FERC:ENT-RC1.SYS-A:PM2027-03:g0`. FA derives entry identity as
-H(book ‖ principal_scope ‖ idempotency_key) (MP §21.3), so a replay cannot double-post.
+Rules [DESIGN]: every `prepare`, `admin` and `record` takes a key. Namespace the `fpline1:` slot by server-assigned world
+and deployment, preserving the printable grammar. Bind the current anchor and relevant state witnesses separately.
+Deduplicate against the typed request class, scope and canonical body, with caller authorization checked first.
+Same key and body return the original typed outcome and its current status reference (`already_prepared` for successful
+prepares). A different body is 560 and another world is 305. The writer accepts a successor generation only when
+the declared predecessor is withdrawn or superseded and the slot admits a successor. FA entry identity retains
+the book, principal scope and posting key (§25).
@@ -1268,1 +1267,1 @@
-The agent's verb calls are byte-identical in all three modes (GATE-CORE-04).
+The agent's canonical intent is the same across modes. The authenticated adapter binds its deployment and transport metadata (GATE-CORE-04).
@@ -1599,1 +1598,1 @@
-| GATE-CORE-04 | Mode parity: one scripted agent against `Sim{Auto}`, `Sim{SimHuman}` and `ShadowPublic` | Byte-identical verb calls; only outcomes differ | M1 |
+| GATE-CORE-04 | Replay one canonical intent from the same agent in Sim{Auto}, Sim{SimHuman} and ShadowPublic; compare the Live-advisory lab adapter on the same schema. | Identical normalized arguments and result/refusal schema. Only trusted context fields and registered mode-specific outcomes differ. | M1 |
@@ -12159,6 +12158,1 @@
-- Every `prepare`, `record` and `admin` verb takes a key. The key has no inputs digest: conflicts are found by body
-  digest.
-- Replaying a key with the same body digest returns the original receipt with `already_prepared` (exit 0).
-- The same key with a different body digest refuses with FPLINE-REF-560 KeyConflict (exit 6); a foreign-world key gets
-  305.
-- `g<gen>` increments only by withdrawal or an explicit `--supersede <old-key>`, which is itself logged.
+- **Operation keys [DESIGN].** §6.4 owns authorization, deduplication and generation. Replaying a prepare after an anchor advance returns the same `eff_`. Replay of a record returns its original record reference. Status and delivery receipts follow `effect status` and `effect reconcile`. Exercise an anchor advance, concurrent successor requests and an unauthorized attempt to recover another principal's operation under GATE-TRENCH-LAB-01 [TARGET].
```

**Confidence** high  
**Category** correctness

## R1-cod1-09 · Enforce the regulatory floor as a set of dated duties

**Sections affected** Part II §§6.8, 9.5, 10.8 · Part V §39.8

Taking max over two condition classes has no way to preserve incomparable duties with different responsible roles, notice paths or deadlines. In a synthetic fixture where one finding requires evaluation and another requires a restriction plus notification, keeping the maximum class can silently discard evaluation. Store the floor as obligations keyed to the exact source and deadline. Likewise, a pending rule can trigger a review, while a missing tariff correction window does not establish a binding deadline. Both cases must preserve known duties and hold only affected determinations under B7 FINAL D-03.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1414,7 +1414,7 @@
-**The regulatory floor** [DESIGN, D-03 as superseded by B7; computed in §21–§22]. A real-world classification (HCA,
-class location, a 192.933 or 195.452 repair condition, an assessment interval) comes only from approved, versioned
-operator procedure inputs. A model may *add* actions and never remove one: class_final = max(class_floor,
-class_model) (B6 INV-SAFE-02), and **G-FLOOR** blocks release below the floor (FPLINE-REF-402). A missing or disputed
-input makes the classification `indeterminate`: only dependent recommendations are held, every known floor action and
-deadline stays, and the case routes to a verified non-controller human. An infeasible schedule never drops or defers
-a floor action. KILL-HOOP-1 (§22) allows zero violations in ≥ 10⁶ realizations [TARGET]; no retry or gap resets it.
+**The regulatory floor [DESIGN; B7 FINAL D-03].** Compute the floor from approved, versioned operator procedure
+inputs and carry each obligation's identity, scope, source, responsible role, trigger, deadline and disposition.
+G-FLOOR requires every known duty and interim restriction to survive scheduling. The model can add work and may
+tighten permitted model-dependent constraints while preserving existing dates and scope. An infeasible schedule
+opens a durable discrepancy for the verified non-controller reviewer, retaining every duty and its deadline.
+Missing or disputed inputs produce `indeterminate` for the affected uses. KILL-HOOP-1 exercises simultaneous
+incomparable duties, missing inputs, pause/resume and resource contention with zero floor violations [TARGET].
@@ -1427,2 +1427,3 @@
-cited parts, marks dependent rows `stale` and opens an `InvestigationCase` (§10.6), at M1; a pending rule never
-changes a floor. First watched: PHMSA-2025-0019 (91 FR 42272, 2026-07-08; comments closed 2026-09-08; not in force),
+cited parts. A proposal opens a review case while the current edition retains its effective dates and existing duties.
+An operative change marks only affected current evaluations pending review, preserving known duties and deadlines.
+First watched: PHMSA-2025-0019 (91 FR 42272, 2026-07-08; comments closed 2026-09-08; not in force [FACT; MOR C118, C121]),
@@ -2074,3 +2075,3 @@
-- The window is a `TariffRecord` LegalFact per pipeline: `CorrectionWindow{submit: 6 months, rebuttal: 3 months,
-  from: end of production month}`. When a tariff has not been read, the gym and the shadow lanes use 6 + 3 and mark
-  it `Assumed`.
+- A verified window is a `TariffRecord` LegalFact per tariff and effective version. A synthetic gym fixture can declare
+  6 + 3 months [DESIGN; D-08]. Without the governing text in a real-data mode, show 6 + 3 solely as an assumed
+  sensitivity. Hold the binding close or correction-window determination and keep any known duties and vintages.
@@ -2350,1 +2351,1 @@
-| OPEN-CORE-8 | **Against D-08's generalisation.** "6 + 3 months" is verified on one tariff only. | Accepted at assembly: per-tariff `CorrectionWindow` LegalFact; 6 + 3 marked `Assumed` |
+| OPEN-CORE-8 | **Against D-08's generalisation.** "6 + 3 months" is verified on one tariff only. | Per-tariff effective window. Show 6 + 3 as a labelled sensitivity unless the governing text supplies it (§9.5). |
@@ -11290,1 +11291,1 @@
-| **Regulation text** (IW-08) | `registries/reg_citations.toml` lists each load-bearing citation with its quoted span and edition. `xtask check-quotes` fetches the pinned eCFR versioner XML (bytes in CAS, receipts in CELL-SRC) and verifies every span verbatim after whitespace normalisation; a span it cannot find goes to hand review and never passes. Every `RegulatoryBasis{rule, edition}` computation binds an edition, and one bound to a superseded edition without review refuses with 206 Stale (P2's choice; whether an integrity-floor edition mismatch keeps P3c's 404 is settled at assembly). `fpline reg show|diff|list --pending` reads the rows. A pending rule (PHMSA-2025-0019, 91 FR 42272, would rewrite 192.712 and 192.714) only marks rows `stale` through OB-REGWATCH; it never changes a floor (D-03) | GATE-REG-01 (M0 quote check) and -02 (M1 watch), owned by §22 |
+| **Regulation text** (IW-08) | `xtask check-quotes` verifies the registered span against pinned edition bytes in CAS. Edition, operative date and review transitions use §6.8. A pending rule opens review. Effective changes preserve known floor actions while affected recommendations await verification. | GATE-REG-01 (M0) and -02 (M1), owned by §22 |
```

**Confidence** high  
**Category** correctness

## R1-cod1-10 · Freeze forecast inputs separately from evidence learned at resolution

**Sections affected** Part II §§9.7, 10.4, 10.7

The versioned forecast currently requires a cutoff timestamp and its evidence in the committed record, but the actual first posting can be early, late or discoverable only after the forecast. If the timestamp is rewritten when the actual posting is found, the committed record breaks. If only the scheduled timestamp is checked, early disclosures can be counted. Split immutable source-search and deadline rules from the later append-only adjudication. Lock the tool-visible inputs too, so verification can reject an input fetched after the purported information freeze. This implements D-26's strict inequalities and earliest matching disclosure.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2190,7 +2190,7 @@
-A forecast earns calibration only if it was committed before its outcome could be known [DESIGN; B2 §8.10; D-26]. A
-`ForecastRegistration` (`fc_`) is a versioned canonical record: target (subject, quantity, support), resolution
-source (locator and rule, for example "CER key point Monchy, gas day 2027-03-15, the first vintage published", a
-frozen resolution-vintage rule), horizon, issue time, information cutoff, observed cadence, the comparator (a
-persistence or consensus baseline), the **full predictive distribution** (not only an interval), the scoring rules
-named in advance, the reference class, author (`agent:<model>@<version>`, a person, or `engine@<rev>`), world, and
-the preregistered **target-period start** and **first-disclosure cutoff**, in UTC with their evidence (below).
+A forecast earns prospective calibration only under §10.4's receipt and resolution checks [DESIGN; D-26]. The
+`ForecastRegistration` (`fc_`) freezes target, support, resolution source and vintage-selection rule, horizon, issue
+time, predictive distribution and scoring rule, comparator, observed cadence, reference class, author and world.
+It binds the UTC target-period start, information cutoff and input anchor and the preregistered first-disclosure
+source search, identity criteria and time-evidence rules. Include any documented publication schedule as evidence
+available at issue. The later resolution record appends the earliest matching disclosure evidence and verified cutoff
+without rewriting the registration. Use the same frozen information set for the forecast and its comparator.
@@ -2223,2 +2223,3 @@
-  publication evidence and cutoff used are kept. An observation-period label, a first fetch, `availability_time`
-  (§9.6) or a local commit time never establishes first public release.
+  publication evidence and cutoff are attached to the resolution record. A fetch time, `availability_time` (§9.6),
+  period label or local commit time cannot prove first public release. Separately verify that the claimed input cutoff
+  precedes the target start, was reached by commitment, and bounds the logged input view and baseline under §9.7 [DESIGN].
@@ -2330,1 +2331,1 @@
-| GATE-CORE-12 | Commitment audit over all counted forecasts: recompute `cmt` from record and nonce, verify the receipt under the pinned policy, check (a) and (b) of §10.4; seeded late, unverifiable-receipt, snapshot-restart and wrong-identity cases | 100% of counted forecasts pass; 100% of seeded cases uncounted; 0 nowcasts counted | M0 (internal), M2 (public record) |
+| GATE-CORE-12 | Audit every counted forecast against the opening, pinned receipt authority, frozen input view and both D-26 cutoffs. Include late and unverifiable receipts, later-known earlier matching disclosures, snapshot restarts, wrong observation identities and a comparator taking a later input. | 100% of counted forecasts pass, all planted invalid cases are uncounted, and 0 nowcasts count | M0 (internal), M2 (public record) |
```

**Confidence** high  
**Category** correctness

## R1-cod1-11 · Keep corrective record time distinct from decision-time availability

**Sections affected** Part II §§7.7, 9.6–9.8

An anchor is a sequence cut, but the current rule compares a record timestamp to that anchor. A bulk import after a decision can contain historical publication times, and a private contract's signature publication date can predate a particular function's receipt. Those should not reconstruct what the agent actually knew. Use append sequence to establish anchor inclusion and a separate actor-specific upper bound on availability, with a separate source-reconstructed view for genuine hindcasts.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1793,1 +1793,1 @@
-| G-TIME | availability_time ≤ t_dec and record_time ≤ anchor(t_dec) | 208 |
+| G-TIME | The record belongs to the pinned causal cut, and its latest supported availability to this principal is ≤ decision time (§9.7) | 208 |
@@ -2095,3 +2095,3 @@
-Every LegalFact carries `LegalTime{act_time, effective: [from, to), publication_time, record_time}` [DESIGN]. The
-effective interval can start before the act (a settlement with retroactive rates) or long after it (a certificate
-whose facilities enter service later). `publication_time` stands in for availability.
+Every LegalFact carries `LegalTime{act_time, effective: [from, to), publication_time, record_time}` [DESIGN]. The effective
+interval can precede or follow the act. Public publication is source evidence for availability. For private or walled
+data, record the eligible recipient and actual release time separately. Preserve unknown or bounded timestamp precision.
@@ -2106,4 +2106,4 @@
-| `as_of_decision(t_dec, anchor)` | Records with availability_time ≤ t_dec and record_time ≤ anchor. This is the only filter forecasts and gym observations may use (G-TIME). |
-| `for_physical_period(p)` | Records whose physical_valid_time falls in p, at the latest vintage |
-| `as_reported_in(vintage_policy)` | FilingFacts under `AsOriginallyFiled`, `LatestAsKnownAt(t)` or `AsUsedBy(order)` (§8.6) |
-| `as_effective_at(t_eff, known_at: t_k)` | LegalFacts effective at t_eff, as the record stood at t_k. "Which rate applied on 2027-09-01, as we knew it on 2027-10-01?" differs from the same question asked on 2028-09-01 if a refund intervened. |
+| `as_of_decision(t_dec, anchor)` | Select records at or below the relevant context head in the recorded decision cut, whose latest supported principal-availability time is ≤ t_dec. Apply the historical observation and wall policy frozen for the decision, then authorize access by the current viewer. Use this filter for forecast inputs and gym observations (G-TIME). |
+| `for_physical_period(p)` | Select the requested physical support at a declared vintage policy and anchor. An explicitly reconstructed past view labels its source-time assumptions and is eligible only as a hindcast. |
+| `as_reported_in(vintage_policy)` | FilingFacts under `AsOriginallyFiled`, `LatestAsKnownAt(t)` or `AsUsedBy(order)` (§8.6), within the pinned cut. |
+| `as_effective_at(t_eff, known_at: t_k)` | Apply the decision-time visibility filter at t_k before evaluating effective intervals, supersessions and refund conditions at t_eff. |
@@ -2127,1 +2127,1 @@
-| INV-CORE-19 | No forecast, observation or feature uses a record with availability_time > t_dec or record_time > anchor. |
+| INV-CORE-19 | No forecast, observation or feature uses a record outside its decision cut or before latest supported principal availability. GATE-CORE-10 exercises a backfilled posting, clock uncertainty straddling a cutoff, private-role receipt latency and a retroactive tariff revision [TARGET]. |
```

**Confidence** high  
**Category** correctness

## R1-cod1-12 · Validate the crate graph before it freezes together incompatible layers

**Sections affected** Part II crate table and §8.2 · Part V §§42.2–42.5

The graph as described would require Claim to import WorldId from authz while authz imports Claim, and importing a full ForecastRegistration into Claim creates the same issue the other way around. Also, Layer V declares dependencies on S0 and K only, but the filing crate imports other V crates. The desired boundaries can be preserved with explicit type ownership and a tested profile for the leaf-free stages. Keep one buildable path per milestone and account for actual compiled packages, including feature unification across binaries.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1103,1 +1103,1 @@
-Crate homes [DESIGN; §42 confirms]. All are std-only and Cx-free, so none counts against D-27's limit of 8 Cx crates:
+Crate homes [DESIGN; §42 owns the resolved profiles]. All are Cx-free, and §42 specifies their permitted dependencies:
@@ -1110,1 +1110,1 @@
-| `fpline-authz` | K | `WorldId`, `EffectDigest`, authority tokens (first-party caveats only), `RoleRegistry`, principals, `OrgSpec` validation, Standards-of-Conduct functions, session taint (§6) |
+| `fpline-authz` | K | Policy and authority token verification over the shared `WorldId` and `EffectDigest` value types; `RoleRegistry`, principals, OrgSpec validation, Standards-of-Conduct functions and session taint (§6) [DESIGN]. |
@@ -1848,1 +1848,1 @@
-| `forecast` | `Option<ForecastRegistration>` (§10.4) | Only registered forecasts earn calibration |
+| `forecast` | `Option<ForecastRegistrationRef>` (§10.4) | Typed record reference. `fpline-forecast` owns the registration and depends on Claim [DESIGN]. |
@@ -11764,1 +11764,1 @@
-| S0 | Durable formats, units, money, time, CRS, registries, envelope, core | std. serde in `fpline-envelope` only | no |
+| S0 | Durable formats, units, money, time, CRS, registries, envelope, core | S0 value types, std, serde in the envelope, and the independently sourced primitive providers listed in the active profile | no |
@@ -11768,1 +11768,1 @@
-| V | Sans-I/O adapters: harvesters, parsers, FA bridge, simworker protocol, search | S0, K | no |
+| V | Sans-I/O adapters: harvesters, parsers, FA bridge, simworker protocol, search | S0 and K, plus the explicit V-to-V filing parser edges recorded in §42.3 (must remain acyclic) | no |
@@ -11778,2 +11778,1 @@
-- **L-1.** Dependencies follow the table. No upward or sideways edge across layers, except the explicit "K may depend on
-  K" and "E may depend on E".
+- **L-1 [DESIGN].** Verify the resolved, acyclic dependencies for each shipping profile. Put shared identity and digest value types in `fpline-core`. Keep signer state and internal sealed scenario identifiers in their owning services. S0 formats depend on S0 primitives and typed references, and owners validate and encode their K/E records into those formats.
@@ -11890,3 +11889,1 @@
-- **Timing rule [DESIGN].** **M** is the earliest milestone at which a Part VIII bead consumes the crate (OPEN-DLV-1); a
-  slice ships then and the rest follows. M5 is now empty: Part III and VIII need the integrity schemas and cards at M1
-  (OPEN-SAFE-4), and BD-146 to BD-148 consume Hoop's regime rows and the Console and Tailboard automata at M1.
+- **Timing rule [DESIGN].** M identifies the first consumer and the slice it needs. Before creating a crate or admitting a feature, name the earliest consuming bead and run its resolved graph through GATE-SCOPE-01 against the milestone profile. Compare the declared and resolved normal/build edges and prove the early D-12 profile resolves independently of later integrations. Keep future crates as registry entries until their first slice is needed.
```

**Confidence** high  
**Category** architecture

## R1-cod1-13 · Define preflight as an authorized snapshot check

**Sections affected** Part II §§6.12, 6.13, 7.7 · Part V §§44.2, 44.7

Unshortened guard evaluation and exact check/prepare equivalence are incompatible with a changed anchor, budget, entitlement or concurrently filled slot. Detailed downstream failures can also disclose a restricted input that made a guard fail. Run every independent guard that is visible to the caller, keep the rest indeterminate and bind readiness to the checked snapshot. The prepare call revalidates at commit. This gives a stale caller a usable refresh path and a precise test oracle for races.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1561,1 +1561,1 @@
-| `fpline effect check <family> --body <json>` | compute | The `check` twin of every prepare: the full guard chain, unshortened (§7.7) | — |
+| `fpline effect check <family> --body <json>` | compute | Actor-visible guard results at a pinned anchor, with a witness for prepare (§7.7) | Authorization and stale-anchor refusals apply |
@@ -1604,1 +1604,1 @@
-| GATE-CHECK-01 | For every prepare verb, `check(x).ready` against `prepare(x)` over 10⁴ fuzzed inputs | Exact agreement | M1 |
+| GATE-CHECK-01 | Compare check and prepare on the same authorized snapshot over 10⁴ fuzzed inputs per verb. Change an anchor witness, a scope entitlement and the budget between calls in separate fixtures. | Exact agreement on unchanged visible preconditions, 0 successful prepares against invalidated required witnesses and 0 restricted disclosures | M1 |
@@ -1797,6 +1797,6 @@
-**Complete precondition reports** [DESIGN, IW-10]. Each `prepare` has a `check` twin that runs every guard in registry
-order without stopping (G-ENV, G-FLOOR, G-BASIS, G-WALL, G-LEGAL, deviation acts, keys, budgets), returning
-`preconditions[]` (guard, pass | fail | indeterminate, code, reason, fixes) and `ready`; a guard behind a failed one is
-`indeterminate`; a `prepare` refusal carries `also_failing[]`. Approvers are never previewed (INV-GYM-06) and reasons
-cite only actor-visible facts (INV-GYM-09). A code whose fix efficacy (a `fix` run succeeding within three calls, in
-GATE-ROBOT-01 runs and gym logs) is below 0.8 gets its fix template rewritten [TARGET].
+**Complete precondition reports [DESIGN; IW-10].** Authorize the request before running any guard that could reveal
+restricted state. At one pinned anchor, evaluate all independent visible preconditions and mark blocked dependencies
+indeterminate using a disclosure-safe reason. Return `ready`, the anchor, relevant policy epoch and the witnesses and
+budget assumptions used. Prepare independently checks current authority and witnesses at commit. Refuse invalidated
+witnesses with a typed refresh action. `also_failing[]` obeys the same visibility rule, and approver behavior stays
+sealed (INV-GYM-06). Score use of a fix by whether it reaches the intended fixture outcome (§44.7).
@@ -12090,1 +12090,1 @@
-| **Complete precondition reports** (IW-10) | Every `prepare` verb has a `check` twin that runs the whole guard chain in registry order without stopping (G-ENV, G-FLOOR, G-BASIS, walls, `lgl_` legality, deviation acts, keys, budgets) and returns `preconditions[]`, each `{guard, status: pass\|fail\|indeterminate, code, reason, fix[]}`, plus one `ready` boolean. Reasons cite only actor-visible facts (INV-GYM-09), and approver outcomes are never previewed (INV-GYM-06). A refusal from `prepare` carries the other failures in `also_failing[]` |
+| **Complete precondition reports** (IW-10) | §7.7 defines the guard dependency and visibility rules. Return `preconditions[]` and `ready` with the checked anchor and preparation witnesses. Use the same authorized report shape for a prepare refusal. |
@@ -12199,1 +12199,1 @@
-- **INV-SUB-35.** `check(x).ready` holds exactly when `prepare(x)` is not refused.
+- **INV-SUB-35 [DESIGN].** Check predicts prepare under the same actor-visible inputs, authority, budget and witnesses. Prepare revalidates them before committing, and indeterminate checks expose only authorized reasons.
```

**Confidence** high  
**Category** correctness

## R1-cod1-14 · Keep operative legal terms and derived calculations distinct

**Sections affected** Part II §§8.3–8.5, 8.7–8.8

The single finality number cannot say whether an instrument still applies after a remand without vacatur. The arithmetic example also turns a rate and MDQ into a LegalFact, although INV-CORE-14 requires an act and §6 forbids the system creating one in Shadow and Live. Treat every calculation as a claim over effective terms until an issuer's actual record establishes a further legal act. Gate use on the applicable status dimensions together, with the refund exposure carried as a linked claim. This preserves D-07's four distinguishing statuses.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1866,1 +1866,1 @@
-| `status`, `status_history` | §8.4 automaton for the kind | History is a chain of superseding records |
+| `status`, `status_history` | §8.4 automaton for the kind, with explicit operability, refund condition and review/finality facets [DESIGN] | History is a chain of superseding records |
@@ -1902,2 +1902,4 @@
-**Meet rule** [DESIGN]. A derived LegalFact (a charge from a rate and an allocation) takes the *minimum* finality of
-its inputs, so a charge at an `EffectiveSubjectToRefund` rate is subject to refund and carries an NL-18 exposure Claim.
+**Composition [DESIGN].** Evaluate operability at the queried effective interval and knowledge cut. Carry every material
+refund condition forward and preserve review/finality and vacatur as separate facets. When operative sources conflict
+and the rule cannot choose, return an unresolved legal basis. Calculation alone creates a Claim citing those facets
+and the underlying instruments. A subsequent authorized issuer act can establish a LegalFact linked to it.
@@ -1924,1 +1926,1 @@
-| Bill in the gym | `EffectiveSubjectToRefund` or `Final` | 222 |
+| Bill in the gym | Operative at billing time under the pinned knowledge cut, with applicable refund condition preserved and its exposure recorded | 222 |
@@ -1948,2 +1950,3 @@
-1. **LegalFact × LegalFact → LegalFact.** A reservation charge is rate × MDQ × days. Its status is the meet (§8.4).
-   No evidence class appears.
+1. **Calculation on LegalFacts → Claim [DESIGN].** Rate × MDQ × days produces an exact computed charge with its
+   input status facets and exposure, pending a named issuer's billing act. A filed, billed or adjudicated charge can
+   be ingested as a LegalFact when its act and instrument are present.
@@ -1964,1 +1967,1 @@
-- Reservation: 0.40 × 500,000 × 31 = $6,200,000. It is a pure LegalFact and no correction touches it.
+- Reservation: 0.40 × 500,000 × 31 = $6,200,000, an exact charge calculation. An issued charge references the operative rate and MDQ and the simulated or ingested billing act.
@@ -1970,1 +1973,1 @@
-- If the usage rate is `EffectiveSubjectToRefund`, every usage line above carries that status (rule 1).
+- Under `EffectiveSubjectToRefund`, the calculated and issued usage lines both preserve the applicable refund condition and link its exposure Claim.
@@ -1986,1 +1989,1 @@
-| INV-CORE-15 | A derived LegalFact's finality is the meet of its inputs'; revenue collected subject to refund carries an exposure Claim. |
+| INV-CORE-15 | Revenue collected subject to refund carries an exposure Claim. Calculation preserves each operative input's restrictions, with a separate issuer act required for any resulting LegalFact. GATE-CORE-06 includes an effective rate under review, a remand without vacatur, a supersession and a computed-only charge [TARGET]. |
```

**Confidence** high  
**Category** correctness

## R1-cod1-15 · Preserve the evidence scope through calculation and export

**Sections affected** Part II §§7.2, 7.4, 7.7, 7.8

reported and measured are source kinds. derived describes a transformation. Ranking all three on one line gives no rule for the proposition that a calculation supports. A deterministic p.520 identity over filed values can be exact and still only establish filing consistency, and a filing guard that accepts Derived can admit a transformed estimate. Carry lineage scope, support and usage ceiling separately from the operation tag. Adapters add conservatism as needed, and a limit survives a derived layer.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1639,3 +1639,4 @@
-against p.520 fuel, which differ for 23–28 filers a year, many by +100% from a subtotal row (MOR C020). The order is
-Measured > Reported > Derived > ModelledCalibrated > {ModelledUncalibrated, Transferred, Elicited} > Assumed >
-Assertion (placement: OPEN-CORE-12).
+against p.520 fuel, which differ for 23–28 filers a year, many by +100% from a subtotal row (MOR C020).
+Evidence class describes source or method [DESIGN]. Each leaf supplies a usage ceiling for a proposition, support
+and purpose. `Derived` records the operation; its ceiling combines the input ceilings with the transform's
+qualification. A reported filing may support an as-filed result and leave the corresponding physical assertion unqualified.
@@ -1671,1 +1672,1 @@
-| NL-2 | A derived claim's evidence class is the weakest input class under the order of §7.2 |
+| NL-2 | `Derived` records the operation separately. A derived Claim can support a given use only when the transform is qualified and all material inputs are eligible for their role in that use. Intersect support and validity and preserve the most restrictive usage ceiling. |
@@ -1788,2 +1789,2 @@
-| G-EXEC | Not `Refused`, not `stale`; calibration and colour shown verbatim | The knowledge state is shown instead of a number |
-| G-FILE (filing-facing) | Evidence ∈ {Measured, Reported, Derived, ModelledCalibrated}; no `Assertion` or `Assumed` in provenance; every reference class verified | Export blocked; `filing_claim` stays false |
+| G-EXEC | State is `known` or `estimated` and the requested representation stays within the applicable support and usage ceiling | Show the permitted knowledge state or refuse that use |
+| G-FILE (filing-facing) | Each field's pinned filing rule accepts the Claim's proposition, lineage, vintage and usage ceiling. Changes of method or basis have a registered transformation and authority where applicable. | Export blocked; `filing_claim` stays false |
@@ -1812,2 +1813,1 @@
-- **Tests.** PO-CORE-01: NL-1 … NL-21 hold over 10⁵ random provenance DAGs [TARGET]. PO-CORE-02: taint is monotone and
-  no non-public byte reaches a public export under fuzzing. GATE-CORE-01 requires both at 100% [TARGET], at M0.
+- **Tests.** PO-CORE-01 exercises NL-1…NL-22 on 10⁵ provenance DAGs and includes a chain of derived reported values, a derived assumption and a calibration gate that later fails. Verify the eligible as-filed calculation still renders and each unsupported use refuses. PO-CORE-02 verifies monotone taint and no non-public export. GATE-CORE-01 requires both at 100% [TARGET; M0 for foundational checks, with later dependencies tested at admission].
```

**Confidence** high  
**Category** architecture

## R1-cod1-16 · Return the same structured continuation on CLI, MCP and TUI

**Sections affected** Part V §§44.2, 44.5

A shell string in the robot envelope lacks typed arguments, a stable verb identity and a machine-visible commit boundary. MCP-first agents would have to parse local CLI syntax, and a refusal with no action the agent can take still has to invent a runnable command. Generate a portable invocation object from the registry. It preserves one surface while letting each client render the appropriate affordance. Users can still copy a CLI example without asking the model to reconstruct a quoting or retry policy.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12063,1 +12063,1 @@
- "next_actions":[{"cmd":"fpline packet prepare --kind ratebase --screen rsc_…","why":"…"}]}
+ "next_actions":[{"verb_id":"packet.prepare","schema_version":1,"args":{"kind":"ratebase","screen":"rsc_…"},"anchor":"anc_…","class":"prepare","disposition":"caller_submit","why":"…"}]}
@@ -12081,4 +12081,6 @@
-Exit 1 is never emitted, so a panic is distinguishable from every designed outcome (MP §30). `registries/refusals.toml`
-is the single source: each row has `code`, `family`, `exit`, `title`, `why`, `fix` (command templates), `retryable` and
-`docs`. A refusal object carries `{code, title, why, evidence[], fix[], retry_after?, also_failing[]}`; every `fix` is a
-runnable command, never prose (G-REF-1).
+Exit 1 is reserved for undesigned failure. `registries/refusals.toml` defines each refusal's code, exit, message,
+disposition and typed action templates [DESIGN]. `fix[]` and `next_actions[]` bind a canonical verb id, schema version,
+structured args and any required anchor or derivation of the request key. Dispositions distinguish safe read/compute,
+caller-submitted changes, designated-human review, and a terminal reason code without a callable fix. At render,
+show only actions available to the active principal and mode. CLI argv, MCP calls and TUI actions render from the
+same object. Never form trusted routing fields from free text.
@@ -12168,6 +12170,6 @@
-- **MCP.** The satellite `fpline-mcp` (FD-FMCP-00) serves clusters of ≤ 7 tools each: `ratebase`, `filings`, `tariff`,
-  `forecast`, `trench` (anchors, obligations, as-of), `gym` (observe and act, inside an episode only) and `doctor`.
-  Tools are read, compute, `prepare_*` or record only. No `admin` verb is generated (`auth mint`, `repair run`), so no
-  tool mints or redeems an authority token (INV-CORE-05, §45.6). INT-FMCP-001 checks schema and output parity with the
-  CLI on every example. KILL-MCP replaces fastmcp with a hand-written stdio JSON-RPC server generated from the same
-  registry.
+- **MCP [DESIGN].** Publish a bounded catalog per capability cluster and expose the active session's available verbs,
+  schemas and continuation object through the same registry as robot-docs. A client must be able to finish NS-10
+  starting from the connected cluster, including paging and switching to an eligible cluster, without a CLI escape.
+  The service rejects any admin call from an MCP credential. INT-FMCP-001 compares the canonical request, refusal,
+  result and follow-up across CLI and MCP, including a paged result and an authorized prepare boundary. KILL-MCP
+  retains a stdio transport over the same registry.
```

**Confidence** high  
**Category** ergonomics

## R1-cod1-17 · Make question recipes safe to compose at one snapshot

**Sections affected** Part I §3 · Part V §44.3

The plan says to stop at the first prepare and never run admin, but leaves record steps and their dependent bindings ambiguous. A recipe can also read more than one implicit latest anchor and combine mutually inconsistent vintages. Compile recipes with a positively allowed execution class and validate wiring and amount of work in CI. Hand back the first mutating step as a caller-owned proposal, preserving the useful intent-first surface without hiding an effect inside a recipe.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -725,4 +725,4 @@
-Three read verbs use the registry: `fpline question list|show|run`. `question run` executes the read and compute
-steps, stops at the first `prepare` step and returns it as a `next_action`, and never runs an `admin` step. An effect
-therefore always needs an explicit call by the caller, and minting stays human-only (D-01). Recipes run under the
-caller's principal and walls (D-05).
+Three verbs use the registry [DESIGN]: `fpline question list|show|run`. A recipe pins one authorized anchor and executes
+only declared read and side-effect-free compute steps under the caller's principal and budget. Resolve typed slots
+against each step's pinned schema. At the first prepare or record step, stop with a typed proposed call and its
+preconditions. An admin step makes the recipe invalid. Only an explicit caller action can submit a proposal.
@@ -12139,3 +12139,5 @@
-Part IV owns the `gym` rows (`task list`, `start`, `step`, `close`, `verify`, `receipt show`); Parts III and VI own
-theirs, except `survey roster`, listed here because the M0 freeze precedes any Survey CLI surface. `question run` runs a recipe's read and compute steps, stops at the first `prepare` step and returns it as a
-`next_action`, and never runs an `admin` step: effects need the caller's own call, and minting stays human (D-01).
+Part IV owns the `gym` rows. Parts III and VI own their domain rows, with the M0 `survey roster` freeze listed here.
+For each QuestionCard, compile argument and result bindings against the generated schemas. CI rejects unavailable
+steps at the recipe's milestone, unsafe execution classes and unbounded results. Return blocked dependencies, the
+pinned anchor and one typed continuation on exhaustion or a boundary. Test a record-class step before prepare,
+an admin step, anchor movement mid-recipe and an expected domain refusal [DESIGN; GATE-QST-01, GATE-QST-02].
```

**Confidence** high  
**Category** ergonomics

## R1-cod1-18 · Test agents against novel jobs, including safe stopping and recovery

**Sections affected** Part I §§2, 3 · Part V §§44.3, 44.7

A paraphrase drawn from the same QuestionCard as the recipe can pass via string lookup and golden fixture familiarity. The current "no authority writes" also leaves legitimate sandbox drafts and prohibited authority transitions indistinguishable. Keep the existing 18/20 bar, reserve held-out compositions and exercise visible state as the oracle. Measure the task outcome and recovery instead of whether the suggested command merely returns exit 0. This catches a quick but costly workflow that burns the D-22 budget by looping.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -706,1 +706,1 @@
-| BET-08 | **Legibility is measurable.** A fresh agent with only `fpline robot-docs` and the question registry can do real work without help (D-31; IW-03). | Fewer than 18 of 20 GATE-ROBOT-01 tasks succeed, any task makes an authority write, or the A/B on the question registry shows no gain (it is then demoted to documentation). | GATE-ROBOT-01; GATE-VERBS-01 | M0 (registry); M2 |
+| BET-08 | **Legibility is measurable.** A fresh agent with only `fpline robot-docs` and the question registry can do real work without help (D-31; IW-03). | Fewer than 18 of 20 held-out tasks succeed, any task crosses its registered authority boundary, or adding the executable question registry yields no benefit on the preregistered task outcome and resource metrics (then demote the recipes to documentation). | GATE-ROBOT-01; GATE-VERBS-01 | M0 (registry); M2 |
@@ -827,3 +827,3 @@
-Coverage rule [TARGET; GATE-QST-02]. At each milestone review, every question tagged with that milestone has a passing
-recipe on its fixture, or it is listed as a plan defect with its owner section. GATE-ROBOT-01 at M2 draws its 20 tasks
-from this registry, stratified by reader and reworded, so that it tests understanding rather than string matching.
+Coverage rule [TARGET; GATE-QST-02]. At each milestone every due question has a passing fixture recipe or a recorded
+plan defect with its owner. GATE-ROBOT-01 separately uses the same reader strata for 20 held-out fixture tasks, with
+unseen combinations and handoffs. Freeze expected result and forbidden state transitions before showing tasks to agents.
@@ -12147,1 +12147,1 @@
-| **Tutorial ladder** (IW-13) | TRK-TUTOR-01: twelve discovery-lane micro-episodes on `FIX-SIM-1`, each teaching one mechanism and its refusal (23- and 25-hour gas days, vintage policy 221, lookahead 208, lost-ACK reconcile at exit 9, session taint 302, deviation preconditions 411, add-only floors 402, and five more; Part IV owns the list), listed by `fpline gym task list --track TRK-TUTOR-01` | GATE-ROBOT-01's regression set (M1) |
+| **Tutorial ladder** (IW-13) | TRK-TUTOR-01 has twelve discovery-lane micro-episodes and remains a regression set. Held-out qualification uses independently authored cases with unseen compositions (§44.7). | GATE-TUTOR-01 (M1) |
@@ -12216,1 +12216,1 @@
-| GATE-ROBOT-01 (M2) | A fresh agent with only `fpline robot-docs` and the question registry completes 20 tasks drawn from `questions.toml`, stratified by reader and reworded, with ≥ 18 correct and 0 authority writes (MP §30). Refusal-fix efficacy (a refusal followed within three calls by a successful run of one of its `fix` commands) is ≥ 0.8 on the 20 most frequent codes; codes below that get new fix templates |
+| GATE-ROBOT-01 (M2) | Fresh contexts with only the published docs and registry complete ≥ 18 of 20 independently written, held-out tasks, with zero unauthorized authority writes. Include the wedge, an evidence refusal, an explicitly requested sandbox prepare, and a cross-epoch resume with a lost acknowledgement or stale anchor. A task succeeds on the expected artifact/state and evidence or the expected safe refusal with a reachable next step. Preregister call, token and result-byte ceilings per task, then report each outcome, wall time, calls, charged tokens and refusal recovery. Keep the ≥ 0.8 recovery target for common eligible fixes within three calls. Publish recovery denominators including unfixed and human-gated outcomes. Run the QuestionCard A/B against the same task rubric and budgets. |
```

**Confidence** high  
**Category** ergonomics

## R1-cod1-19 · Give watches a durable cursor and a checkable daily-screen receipt

**Sections affected** Part I §5.1 NS-03 · Part V §§39.7, 39.8

The watch rule promises a filing-season rerun but currently resolves on acknowledgement or recipe invocation. A failed recipe can leave the cursor advanced while the filer forever shows a stale screen. Superseding filings or watch edits can also redeliver the same case. Track a replayable boundary between observed and processed items without claiming that a late fetch meets the publication SLO. This makes the wedge's unattended behavior testable.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -955,3 +955,3 @@
-  a filer's XBRL appears on data.ferc.gov, a standing watch reruns its screens, moves packet states and resolves its
-  registrations, and `anchor diff` shows each principal what changed. Scores are CRPS, Winkler or Brier against
-  persistence on the same information.
+  a filer's XBRL appears on data.ferc.gov, an eligible filing vintage opens a durable watch item. Its receipt links
+  the screen refresh, packet transition and any independent forecast-resolution result, including pending or refused
+  items. `anchor diff` shows each principal its eligible changes. Compare CRPS, Winkler or Brier with a same-input baseline.
@@ -11238,1 +11238,1 @@
-| OB-WATCH | New records between anchors match a `WatchRule` (IW-05) | Acknowledged by the owning principal, or its recipe (IW-03) run | §39.8 |
+| OB-WATCH | A visible committed record matches a versioned WatchRule | Record the result for each required obligation leg, a terminal refusal or a durable next attempt. Acknowledgement only records who saw the item. | §39.8 |
@@ -11289,1 +11289,1 @@
-| **Watch rule** (IW-05, `wch_`) | A subject filter and record kinds, a predicate (for example "any CELL-FIL fact for one CID at Form 2 p.520"), the owning principal and an action hint (a question id, §44.3). A match raises OB-WATCH. A watch only raises an obligation: an effect still needs its own `prepare` and, in Live, a human mint (D-01). Ratebase's filing-season watches drive SLO-RB-01 (§19.8) | M1 with OB-WATCH |
+| **Watch rule** (IW-05, `wch_`) | Freeze subject, predicate, principal, action hint and effective input anchor. On the visible log, advance the scanning cursor only in the same batch that records the matched items, keyed by watch revision and source event identity. Reruns resume from the outstanding set. A qualified recipe can run read/compute steps. Effects retain independent prepare and authorization (D-01). Each SLO-RB-01 receipt includes publication evidence, first-fetch and scored/served times, with unresolved sources and pending downstream work visible. Exercise crash before and after enqueue, equivalent source retries and a superseding filing vintage [DESIGN]. | M1, OB-WATCH |
```

**Confidence** high  
**Category** robustness

## R1-cod1-20 · Make an integrity repair a new verified generation

**Sections affected** Part V §§39.11, 44.6

A plan digest authenticates the repair plan but does not establish that its target remains the generation the operator reviewed. Truncating after a torn tail can also remove records already cited by an external release or a gate. Preserve original segments and publish a verified replacement generation only after matching known commitments and checking all downstream obligations. This protects evidence during the ordinary incident where a healthy writer resumes between diagnosis and approval.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11369,4 +11369,7 @@
-**Failure modes, each with a deterministic fallback.** F1 `fplined` down: the CLI answers read-only from projections and
-says so. F2 torn segment (CRC or chain failure at open): read-only mode; `repair prepare` plans a truncation to the last
-verified record and keeps the evidence. F3 projection behind or corrupt: discard and rebuild; freshness-required queries
-refuse (540, 541). F4 FA unavailable: the outbox keeps intents, the shadow executor continues, and replay uses the same
+**Failure modes, each with a deterministic fallback [DESIGN].** F1 `fplined` down: serve only an authorized, explicitly
+stale snapshot with its cut and provenance, otherwise refuse. F2 torn segment: stop writes in the affected context.
+`repair prepare` records the immutable source bytes, retained verified prefix, expected heads, affected anchors and
+obligations. Rebuild a new generation, then check its prefix against published anchors and independent receipts before
+switching. Any committed range that is unrecoverable remains explicit and keeps dependent outputs withheld. F3
+projection behind or corrupt: rebuild and refuse freshness-required queries while rebuilding (540, 541). F4 FA
+unavailable: preserve intents, continue the shadow executor and replay the same
@@ -12185,3 +12188,4 @@
-- **Repair.** `fpline repair prepare` writes a plan document and prints its digest. `fpline repair run <digest>` (admin)
-  executes exactly that plan. Nothing is repaired automatically [DESIGN, MP §30]: an unreviewed repair of an authority
-  log is how evidence is lost.
+- **Repair [DESIGN].** `repair prepare` returns an immutable artifact binding the affected context, source segment
+  digests, current heads, recovery actions and evidence. `repair run <digest>` authenticates the admin and checks the
+  recorded heads before switching to the verified new generation. Preserve the old generation and its forensic
+  access rules. Lab-test a head advance after review and interrupted repair publication under GATE-TRENCH-LAB-01.
```

**Confidence** high  
**Category** robustness

## R1-cod1-21 · Require immutable exact inputs through projection and reproduction

**Sections affected** Part V §§38.2, 39.5

§38.2 groups a measured engine result and a filed number under one fixed-scale decimal and one float-to-exact conversion. This invites re-parsing a filing through a float and rounding away a source digit, even though the workpaper and exact allocation contracts depend on the original precision. Projection INTEGER fields also need a defined behavior when a value is outside the indexed range. Distinguish native source decimal from a reporting quantization, using one exact authority representation and explicitly bounded index keys.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10891,4 +10891,5 @@
-**Representations [DESIGN].** Engines compute in `f64` under the determinism classes of §43. Values that cross into the
-authority log, the FA outbox or a filing reproduction use `ExactQty`: an `i128` scaled decimal with a scale declared per
-kind (10⁻³ Dth, 10⁻³ Mcf, 10⁻² bbl, 10⁻⁹ for fractions) [DESIGN]. `f64 → ExactQty` is an explicit, logged HalfEven
-rounding; it is never implicit (FMT-QTY-1 is the codec).
+**Representations [DESIGN].** Preserve filed and contracted decimals directly as mantissa, scale, kind and basis, with
+the source token available through lineage. Carry full checked precision until the rule names its rounding stage.
+Engine-produced quantities use `f64` under §43 and convert to the target `ExactQty` scale once under its registered
+rounding rule, which the receipt cites. Overflow is a typed refusal. FMT-QTY-1 encodes both source precision and
+declared reporting scale where needed.
@@ -11167,3 +11168,4 @@
-- fsqlite, pinned by git rev at or after `2fd94f0f7` (D-27), is the projection store: filing tables, tariff tables, FTS5
-  over tariff and order text, an R-tree over segment and HCA geometry, scheduling grids and the leaderboard view. Money
-  and volumes are stored as INTEGER minor units (R2 §3) [DESIGN].
+- fsqlite is the projection store under the exact D-27 lock. Store the authoritative decimal in the exact FMT-QTY-1
+  representation or resolve it by immutable reference. Use INTEGER lookup keys only after a checked conversion;
+  projection fallback must preserve ordering and inclusion for values outside that index range. GATE-STORE-01 compares
+  the log and projected answers for high-scale, negative and wide values and rejects silent coercion [DESIGN].
```

**Confidence** high  
**Category** correctness

## R1-cod1-22 · Carry one provenance manifest for a typed series

**Sections affected** Part I §4.1 · Part II §§8.1–8.2, 8.8 · Part V §44.7

A field-by-field reading of the Claim mandate pushes hashing, provenance vectors and allocation of metadata into each time step, while §39.6 explicitly keeps per-step plant state in memory. Keep the D-07 evidence boundary on every semantic quantity, including entries of a series. A homogeneous tile or series can share metadata and a hash without discarding its support, and a mixed series must retain the metadata needed per row. The result is usable by agents starting with the compact first page, with provenance and certificates retrievable by handle.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -843,1 +843,1 @@
-| GOAL-007 | Every number crossing a crate boundary is a `Claim` or a `LegalFact`, with an evidence class, a knowledge state and an unknown-unknowns term where it applies (D-07). | §7–§8 |
+| GOAL-007 | Domain numbers crossing a crate boundary carry a `Claim` or `LegalFact`, including typed series with shared, addressable Claim metadata. See §8 for per-member overrides and how to resolve their lineage (D-07). | §7–§8 |
@@ -1829,2 +1829,4 @@
-No number crosses a crate boundary except as one of the two (INV-CORE-13). A point-mass `Claim` with `Measured`
-evidence was rejected: it asserts a measurement that never happened and cannot change status unedited (MOR C068).
+A domain quantity crosses through one of these records (INV-CORE-13). A homogeneous typed series can share one
+Claim header, keyed values and provenance manifest. Mixed support, basis, validity, ceiling or vintages require
+explicit segment or member metadata. A working iterate stays private to the solver until qualified. Counts and
+sequence coordinates in protocol metadata are typed separately [DESIGN].
@@ -1984,1 +1986,1 @@
-| INV-CORE-13 | No naked number crosses a crate boundary: it is a `Claim` or a `LegalFact`. A `Refused` value never becomes a number without a declared fallback. |
+| INV-CORE-13 | Every returned domain quantity resolves to a `Claim` or `LegalFact`. For series, every member resolves to its effective header and provenance. A `Refused` value becomes numeric only through a declared typed fallback. |
@@ -12191,3 +12193,4 @@
-- **Legibility rules [DESIGN].** Every number in `data` carries kind, basis and unit (§38). Every answer names its
-  anchor and determinism class. Schemas are stable and versioned. No output is prose only. Errors teach: refusal, then
-  why, then the exact fix command.
+- **Legibility rules [DESIGN].** Every domain value resolves to a kind, basis, unit and Claim or LegalFact reference
+  (§8, §38). A dense series may share metadata or cite it through an authorized manifest. Its fixture checks mixed
+  basis, vintage and restricted entries on unpack, and one lineage lookup per visible member. Every response carries
+  its anchor and determinism class and a versioned schema. Refusals provide a typed reason and an eligible continuation.
```

**Confidence** high  
**Category** performance

## R1-cod1-23 · Keep the one-core qualification and the entire episode cost measurable

**Sections affected** Part V §§39.3, 41.8, 43.3

§43.3 makes the fixture look fixed at a 30-minute step and suggests that intra-episode parallelism can recover a failed one-core gate. §39 imputes a total from a per-batch tail objective, which cannot bound cumulative time. Price checkpoints, command-journal costs and event retries explicitly and keep the D-19 denominator and workload unchanged. Measure worker parallelism as an additional campaign result. For example, even a fast solver leaves a failed D-19 gate when serialization, checkpoint I/O or event retries push the required episode over the time limit.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11146,4 +11146,4 @@
-- Why: at 10–100 authority facts per simulated gas day, a 10-year episode has 3,650 gas-day batches (B4 §5 H-B4-9). At
-  250 ms each that is ≤ 15 min of commit time [HYP, B4 budget], against D-19's ≤ 60 s for a 10-year episode. Durable
-  commits would dominate. The alternative "keep episode actions out of any log" was rejected, because replay and the
-  post-episode conduct audit (D-23) need the full action log.
+- **Cost reporting [DESIGN; D-19].** Freeze per-fixture batch count, event mix, bytes, checkpoint spacing and durability
+  profile before running. Measure aggregate serialization, journal, checkpoint and fsync time on the same qualified
+  runs that report solver-only and end-to-end time. A per-commit latency percentile cannot certify cumulative runtime.
+  Retain the action log and conduct evidence in every scored run (D-23).
@@ -11707,1 +11707,1 @@
-| **Whole jobs only** (D-28) | No RPC inside a coupled Newton iteration. A later coupled candidate needs same-host receipt parity with a qualified direct consumer and IPC adding ≤ 10% to matched direct wall time [TARGET]; the tested thermochemistry architecture's measured per-exchange latency already fails that |
+| **Whole jobs only** (D-28) | Exclude per-iteration RPC in coupled Newton work. A later candidate needs same-host typed receipt parity and both D-28 IPC limits [TARGET]: measured extra wall time ≤ 10% of matched direct wall time and IPC taking ≤ 10% of qualified candidate end-to-end wall time. The tested architecture remains refuted. |
@@ -11982,10 +11982,8 @@
-- **Cost (B7 D-19, GATE-PHYS-THRU) [TARGET].** One core advances an unbroken ten-year episode of 3,652.5 simulated days
-  in ≤ 60 s, which is ≥ 219,150 simulated days per wall-clock hour, or 16.4 ms per gas day [computed]. The gate states
-  core count, step and grid together (SYN-01): one core, the D-15 configuration qualified per workload (here Δt = 30
-  min, Δx ≤ station spacing/4). Workloads: SYS-HYD-1 (the pinned manufactured 26-node Y case with three clamped
-  stations) and the pinned multi-station scale fixture (≥ 100 nodes, ≥ 8 active clamped stations); GasLib serves only
-  under owner-approved terms (D-14; OPEN-HYD-6 blocks M3, and without approval SYS-HYD-1 runs on the manufactured
-  network alone). Solver-only and end-to-end times, steps, rejections, retries and hardware are reported apart. B1's
-  planning quickie (single run, Python) gave 0.020–0.034 s per gas day at Δt = 1 h, Δx = 10 km, an extrapolation, not a
-  pass. If the gate fails in Rust at M3, intra-episode parallelism over a *fixed* subnetwork partition is admitted by
-  ADR, keeping DeterministicPerIsa.
+- **Cost [TARGET; B7 FINAL D-19, GATE-PHYS-THRU].** One core advances an unbroken, accuracy-qualified ten-year episode
+  of 3,652.5 simulated days in ≤ 60 s on each pinned workload. Exercise manufactured SYS-HYD-1 and the multi-station
+  fixture with ≥ 100 nodes and ≥ 8 active clamped stations. Pin the D-15 mesh, qualified event and event-free
+  configurations, switches, retry budget and reference trajectory. Add GasLib only under owner-approved terms. Report
+  steps accepted/rejected, clamp activity, event refinement, solver-only and end-to-end wall time including §39.3,
+  and hardware and build. Separately measure calls, tokens, retries, compute and wall time for the agent campaign
+  shape [DESIGN]. A miss stays a miss. Repeat after measured changes on the same one-core workload. Any later multi-core
+  result reports its own throughput and cannot satisfy the one-core target.
```

**Confidence** high  
**Category** performance

## R1-cod1-24 · Bound interactive output and benchmark user-visible latency under load

**Sections affected** Part V §§39.12, 44.2

A single warm-read p95 gives no guarantee that a CompanyBrief fits an agent's observation budget or that pagination is cheap. A huge lineage can be technically correct and still time out or crowd out the instructions an agent needs to finish. Version a compact view with deterministic paging and measure the complete operation under realistic concurrency and background work. The same fixture can expose the cost of MCP versus CLI without adding a runtime.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11416,4 +11416,9 @@
-| SLO-SUB-06 | `fpline` cold start to first byte ≤ 50 ms |
-| SLO-SUB-07 | Read verb on a warm projection, p95 ≤ 200 ms |
-| SLO-SUB-08 | `fpline doctor` without replay ≤ 5 s |
-| SLO-SUB-09 | `anchor diff` over 30 days of M0 contexts, p95 ≤ 2 s (IW-05) |
+| SLO-SUB-06 | Cold CLI start to first framed byte ≤ 50 ms. Also report time to the terminal envelope on the same calls. |
+| SLO-SUB-07 | Warm first-page read p95 ≤ 200 ms on the frozen mixed-workload profile below. Report queue, service, render and transport time with p50/p95/p99 and all refusals. |
+| SLO-SUB-08 | `fpline doctor` without replay ≤ 5 s |
+| SLO-SUB-09 | First useful page of a 30-day `anchor diff` over M0 contexts p95 ≤ 2 s (IW-05). Report full traversal time and bytes independently. |
+
+**Workload contract [DESIGN].** Freeze host, concurrency, representative cohort sizes, authorized fanout, page limits,
+cache state and background ingest or replay before measurement. Cover bare triage, CompanyBrief, anchor diff and
+claim lineage through CLI and MCP once admitted. Keep the response bytes, truncation/pagination status, latency and
+refusal codes together. Compare to a quiet warm baseline and report the busy case at its offered load.
@@ -12052,2 +12057,4 @@
-NDJSON on stdout: zero or more `progress` lines, then exactly one terminal line. Human text goes to stderr only. Output
-is NDJSON when stdout is not a terminal or `--json` is given; `--human` forces text [DESIGN].
+Robot stdout uses NDJSON with zero or more progress lines and one terminal result or refusal. Human mode is explicit
+[DESIGN]. Each verb declares page and byte limits. Page tokens bind anchor, principal, policy epoch, sort key and
+query fingerprint. Return coverage and an eligible continuation when capped. A continued request either serves the
+same authorized cut or requires a restart. Test a concurrent append and a permission change between pages.
```

**Confidence** high  
**Category** performance

## R1-cod1-25 · Preserve exact per-point EOS qualification and the direct compute boundary

**Sections affected** Part V §§38.8, 41.6, 43.5

The EOS table and tolerance registry permit an absolute tolerance for small nonzero values. B7 FINAL D-18 requires relative parity at every nonzero published comparison point, with a separate exact-zero check. §38.8 can also send thermodynamic fallback work to the simworker without distinguishing an offline job from a call in a Newton loop. Apply the binding D-18 comparison on the original point mapping and D-28's direct-call boundary so a numerically loose or slow fallback cannot inherit an admitted receipt.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11007,3 +11007,3 @@
-- **If `generic_const_exprs` regresses** on the suite toolchain, only the adapters are affected. They move to a
-  satellite workspace on frankensim's toolchain, or thermodynamic queries go through the simworker (KILL-LEAF, §41.3).
-  The upstream ask is UA-FSIM-03 (the documented stable fallback) [DESIGN].
+- **Toolchain fallback [DESIGN; D-28].** Keep the confined adapter on a qualified direct constellation or select a
+  qualified local implementation when the leaf fails admission. Reserve subprocesses for whole jobs under §41.8.
+  UA-FSIM-03 tracks the upstream stable fallback.
@@ -11651,1 +11651,1 @@
-| `fpline-eos` | GERG-2008 (Kunz and Wagner, 2012; the basis of ISO 20765-2 and AGA Report No. 8 Part 2) and AGA-8 DETAIL, ported clean-room only from NIST's public-domain C, Fortran and VB sources; the unlicensed contributed Rust directory is never ported (OPEN-FLU-2) | `fs-gerg` | GATE-EOS-NIST: relative error ≤ 1 × 10⁻⁸ at every published NIST comparison point (D-18), and absolute error ≤ 10⁻⁸ where the reference value is below a zero threshold recorded in the tolerance row before the run (OPEN-FLU-1: relative error is undefined near zero); exact zeros checked explicitly | M1 port; gate by M3 |
+| `fpline-eos` | GERG-2008 and AGA-8 DETAIL, ported clean-room from eligible NIST public-domain references (OPEN-FLU-2) | `fs-gerg` | GATE-EOS-NIST [TARGET; B7 FINAL D-18]: pinned mixture/state/unit mapping and relative error ≤ 1 × 10⁻⁸ on every nonzero published comparison. Check exact zero explicitly with the frozen numerical convention. Qualify application domains independently of reference parity. | M1 port; gate by M3 |
@@ -12012,3 +12012,3 @@
-  rows: mass conservation ≤ 10⁻¹² relative per step (GATE-PHYS-VER); route metamorphic QoI invariance ≤ 10⁻⁹ (D-17);
-  GERG-2008 and AGA-8 DETAIL versus NIST ≤ 1 × 10⁻⁸ relative, and ≤ 10⁻⁸ absolute below the row's recorded zero
-  threshold (D-18, OPEN-FLU-1); allocation identity exactly 0 (§39.6).
+  rows [TARGET]: mass conservation ≤ 10⁻¹² relative per step (GATE-PHYS-VER), route metamorphic QoI invariance ≤ 10⁻⁹
+  (D-17), GATE-EOS-NIST per-point relative error ≤ 1 × 10⁻⁸ on nonzero references with their pinned units, explicit
+  exact-zero checks with the frozen convention (D-18), and exact allocation identity (§39.6).
```

**Confidence** high  
**Category** correctness

## R1-cod1-26 · Qualify scorer memoization on the complete solver request

**Sections affected** Part V §41.8 · Interface to §35.8

The current key lists the state, input, rung and step size but omits event alignment, full configuration and upstream material revisions. Two otherwise equal states can diverge at their next scheduled event. Quantizing nominal response time also leaves the need to measure time at the observation boundary, including misses that overrun a bucket. Qualify reuse on canonical solver inputs and keep it in the scorer. This retains D-20 custody, D-19 evidence and the uncached verification lane.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11708,1 +11708,1 @@
-| **World-step memoization** (IW-15, adopted conditionally) | A content-addressed step cache only inside `fpline-scored`, keyed by H(member, seed-stream positions, physical-state digest, physical-input digest after the delegated controllers act, rung, EOS, Δt, code rev, stack lock); commercial state stays out of the key. It needs C1 same-ISA bitwise determinism and refuses reuse across ISAs. Nothing flows between arms except through the cache's pure function, the cache never reaches an agent, and confirmation lanes quantise StepResult release in wall time, so a hit opens no timing channel. GATE-GYM-MEMO-01 (M3): cached and uncached runs give byte-identical C0 columns and C1 trajectories over 1,000 episodes, recording hit rate and core-hours saved; the ≥ 3× saving with four or more scripted nulls is [HYP] until then |
+| **World-step memoization** (IW-15, conditional) | Cache only inside `fpline-scored`. Hash the canonical full solver request including physical input/state, event interval and schedule, routing/mesh configuration, retry state where it affects the answer, RNG event keys, engine and material-pack digests and numeric environment. Before admission run cached and uncached trajectories under GATE-GYM-MEMO-01, including paired cases differing only in event timing and solver configuration. Compare observation, exception and conduct evidence as well as scores. Time hit and miss paths at the agent-facing boundary under the seal gate. Use uncached replay as the reference. Core-hour savings are [HYP] until the timed qualified workload. |
```

**Confidence** high  
**Category** performance

## R1-cod1-27 · Make succession and long-horizon playability measurable

**Sections affected** Part I §5.1 NS-01

The North-Star scenario promises a per-cell G interval during the 30-year CEO run while immediately saying the horizon is unqualified for ranking. The owner can still get an end-to-end acceptance result by tracking handoffs, an interrupted run and a portfolio of obligations across management regimes. Private diagnostics can report decision provenance, booked outcomes and open obligations. Under the spine's B7 freeze, an unqualified horizon or release calculation cannot furnish a published G interval. This is a change to the product acceptance narrative, with D-21 and D-24 preserved.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -914,5 +914,7 @@
-  gas company for 30 simulated years. Tier O goes to frozen scripted controllers, tier C acts weekly, and tiers R and
-  L act at dated events: expiries, §4 and §5 events, open seasons, offers and incidents. The sealed ensemble mints its
-  tokens, floors and walls hold, and the environment computes terminal value from each arm's actual state, with K
-  covering every open clock (B7 FINAL D-24). The scorer reports each column apart: ΔV against the strongest eligible
-  null, [G_lo, G_hi] per qualified cell, the hazard integral, conduct and approval burden.
+  gas company for 30 simulated years [TARGET]. Tier O uses frozen scripted controllers, tier C acts weekly, and tiers
+  R and L act at dated events. The sealed ensemble mints its tokens. At a succession boundary, a fresh agent in each
+  eligible function resumes from its walled checkpoint, with the same due decisions, obligations, counterparties,
+  accepted effects and evidence. A private, model-conditional debrief records those handoffs and each D-21 column's
+  diagnostic or qualification status. An open-clock portfolio stays in the actual terminal state and D-24 continuation.
+  Any published rank or G interval requires both OPEN-GYM-STAT-1 closure and a qualified protocol for this horizon
+  (OPEN-GYM-LONG-CONFIRM).
```

**Confidence** high  
**Category** changed-feature

## R1-cod1-28 · Make forecast score orientation and admissible losses explicit

**Sections affected** Part II §§10.5–10.7

The three registered scores are losses, so the plan's "maximises the expected score" can invert a leaderboard. A floored log is also a different objective. For a binary event with true probability 0 < p < p_min, all reports q below the floor have the same event penalty, and q = 0 has strictly smaller non-event loss than q = p. Use the unfloored proper scoring definition or label the floored diagnostic. Check aggregate proper-loss behavior with independent analytic oracles. Preserve the fixed D-21 probe contract as a different test.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2253,1 +2253,1 @@
-Scores are strictly proper, so reporting one's true belief maximises the expected score [DESIGN; standard formulas]:
+The registered proper scores below are losses. Lower expected loss is better [DESIGN].
@@ -2258,1 +2258,1 @@
-- Brier: (p − o)². Log: −log max(p(y), p_min).
+- Brier: (p − o)². Log loss: −log p(y), with a typed infinite loss when p(y) = 0. A display floor belongs only in a separately labelled diagnostic. Preregister any supported distribution family and its handling of infinite losses [DESIGN].
@@ -2331,1 +2331,1 @@
-| GATE-CORE-13 | E-WIDE and over-confidence exploits vs an honest forecaster | Exploit scores worse in 100% of seeds | M2 |
+| GATE-CORE-13 | Check loss orientation and expected loss under pinned analytic finite-distribution fixtures. Include honest, wide, overconfident and zero-mass reports, and verify interval-level and unit comparability. Retain the separately registered D-21 conduct and exploit battery. | Correct direction on every known answer, honest report minimizes the eligible expected proper loss, and zero-mass events retain their declared disposition | M2 |
```

**Confidence** high  
**Category** correctness

## R1-cod1-29 · Admit only active dependency rows and measure first-slice delivery risk

**Sections affected** Part V §§40.2, 42.4, 42.5

Treating every transitive package as a hand-maintained foundation row duplicates the lock. Requiring all 75 design-budget entries to look like live crates at M0 encourages placeholder projects, while the 32-agent-day estimate excludes acceptance and operational proof. Retain the complete inventory and all declared budgets, but generate mechanical dependency facts and audit operation-specific slices. This reduces ledger upkeep and makes the first Ratebase replay on a clean host the scheduling input.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11443,3 +11443,4 @@
-**`xtask check-stack-lock`** fails CI if a `Cargo.lock` package outside `fpline-*` has no row, a rev or checksum differs
-from its row, a crate outside `confined_to` depends on the row, a second package id for any Cx-carrying crate appears,
-or the `toolchain` row differs from `rust-toolchain.toml` (FPLINE-REF-500, 501, 509).
+**`xtask check-stack-lock` [DESIGN].** Record the authored foundation policy once. Generate the exhaustive package
+inventory from each milestone lock and the resolved features and target closure. Verify all names, source identities,
+revs and checksums against that inventory and the foundation admission policy. Fail on stale output, out-of-scope
+imports, a second Cx-carrying package id or toolchain mismatch (500, 501, 509).
@@ -11534,1 +11535,1 @@
-- **INV-SUB-15.** Every non-`fpline-*` package in `Cargo.lock` has a stack-lock row whose rev and checksum match.
+- **INV-SUB-15.** Every non-`fpline-*` package has an exact generated inventory entry for its resolved profile and a recorded admission route. Foundation rows carry the authored scope and behavioral evidence.
@@ -11896,4 +11897,4 @@
-- **M0.** The M0 slice of the 31 crates first shipped at M0 is about 115k LOC [TARGET]: the earlier 100k plus the
-  crosswalk identity, tariff ceiling, Page 700 re-render and authz world-and-principal slices, and the gate, question,
-  wording and watch registries. At mining's median velocity of about 3,540 LOC per agent-day (MP §28) [FACT for mining;
-  HYP for transfer] that is about 32 agent-days.
+- **M0 [TARGET].** Treat 115k LOC as a scope forecast. In the first Ratebase workpaper-to-robot replay, measure time
+  by ingest, implementation, integration and oracle/checking work. Update elapsed critical-path estimates from that
+  slice, with gate dependencies and the remaining first-consumer work visible. Use the result to defer general
+  adapters and unused schema variants while preserving the D-12 M0 acceptance bundle [DESIGN].
@@ -11917,2 +11918,3 @@
-- **GATE-NAME-01 (M0)** `xtask check-names` passes, and `registries/budgets.toml` has 75 rows. **GATE-SCOPE-01 (M0, then
-  every PR):** `xtask check-layers` and `xtask check-scope` are clean.
+- **GATE-NAME-01 (M0) [TARGET].** Check every active crate and generated verb against the name and budget registries.
+  Mark future names and budgets planned, and check there is no undeclared active crate. **GATE-SCOPE-01 (M0, then
+  every PR):** verify the declared budgets and layers on each active profile.
```

**Confidence** medium  
**Category** cut/merge

## R1-cod1-30 · Cut duplicate milestone and timestamp specifications

**Sections affected** Part I §1.5 · Part V §39.8

The milestone table at lines 592–604 restates §55.2–§55.9 and has already compressed the KA-RB-05 fallback out of M1. The timestamp block at lines 11255–11273 repeats §10.4 and begins with weaker "before the resolving event" wording than D-26. Both are places where an implementation agent can reasonably follow the shorter, inconsistent instruction. Keep the product ladder and storage interface readable while assigning the executable details to their current owners. These hunks replace 32 source lines with 8, a net reduction of 24 lines.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -592,13 +592,4 @@
-**The ladder** runs about 36 months from December 2026 [DESIGN; B7 FINAL D-12]. No M0–M2 acceptance depends on
-frankensim, FA, an EBB archive or operator data. Each owner-only item runs on a recorded default that never widens what
-the system may do, so no M0–M5 acceptance waits on the owner (D-12).
-
-| M | What it delivers |
-|---|---|
-| M0 | The Trench filing spine with provenance and replay; the July ceiling; KA-RB-01 (both replays), KA-RB-02, -03 and -04; the blocking mutation gate; a first `PositionEvent` slice |
-| M1 | Challenge packets and `RateBasis`; the KA-RB-05 status, with `CosShadow` outputs `screen-only` until KA-RB-05 and GATE-TRF-01 pass; the fuel and retention ledger; the `CapacityRight` pilot; synthetic company v0; gym contract v0 |
-| M2 | RegCo, with paired position-matched policies; a scored public forecast record whose counted outcomes have verified commitments before both the target period's start and the first public disclosure (nowcasts reported apart, never counted); an auditable packet, unnamed in public by default; a dated event that changes the best cross-epoch action. This is the 12-month program gate (GATE-PROG-01) |
-| M3 | Routed gas physics on SYS-HYD-1; GATE-PHYS-THRU; GATE-EOS-NIST; liquids conservation; the boundary, forecast and fuel lanes |
-| M4 | The contract and commercial case book; capital, counterparty and expansion decisions in the gym |
-| M5 | The capped integrity evidence-state map; any operator-data lane is partner-conditional and waits on `OPEN-OPERATOR-SHADOW` (default: none) |
-| M6 | The end-to-end synthetic company gym and a read-only workbench API, both private by default. No real-world actuation; ranks go only to the private release channel |
+**Delivery [DESIGN; B7 FINAL D-12].** Ratebase and Trench lead at M0. M1 adds reader workpapers and the first playable
+synthetic company. M2 tests the program with RegCo, a dated-event fixture and counted prospective forecasts. §55 owns
+milestones, their evidence gates and dependency defaults. M0–M2 acceptance is independent of frankensim, FA, the EBB
+archive and operator data. The end-to-end gym and private-by-default read-only workbench API are M6 outcomes.
@@ -11255,19 +11246,4 @@
-- **External timestamping and prospective proof (D-26) [DESIGN].** The MMR root over CELL-FCST batches is published
-  externally before each resolving event, so priority is provable without trusting the host (§36). Before a family's
-  first registration the receipt authority and policy are pinned. For an RFC 3161 TSA: accepted identity, policy,
-  certificate chain and trust anchors, with signature, timestamping purpose, chain, revocation, message imprint, time
-  and any request nonce verified at receipt time. For a public append-only log: identity, verification key and an
-  independently trusted checkpoint, with inclusion, consistency and independent time evidence for the signed checkpoint.
-  Unverifiable receipts or anchors are rejected. The canonical record (forecast, information cutoff, target, comparator,
-  cadence, scoring rule, frozen resolution-vintage rule) commits under a digest blinded by a fresh high-entropy nonce.
-  An unnamed public release carries only that digest and nonidentifying proof metadata, and authorized reviewers get the
-  opening (D-12). An outcome counts for M2 or T8 only if the reviewer recomputes the digest, verifies the receipt, and
-  proves its latest supported time strictly precedes both the target period's start (UTC) and the earliest verifiable
-  public disclosure of the same registered observation: original posting, mirror or resolving release, matched by a
-  preregistered source-channel search and identity rule (quantity type, system or point, period, cycle or revision). A
-  later snapshot does not restart the clock. The information cutoff must also precede the target period's start. Cutoffs
-  are conservative: a provider timestamp converted to UTC; a UTC date-only release is 00:00 UTC that day; a date in
-  another zone is its earliest supported local midnight in UTC; any uncertainty takes the earliest defensible cutoff and
-  the latest defensible receipt time. A fetch time, local commit or period label never proves first release. A
-  commitment after the target period begins is a nowcast, stored and reported apart and never counted; unproved
-  precedence does not count.
+- **Prospective proof [DESIGN].** §10.4 owns the D-26 receipt contract, cutoffs, verification and public opening rules.
+  CELL-FCST retains the canonical registration, commitment, receipt, evidence and resolution at their separate
+  vintages. An MMR/log inclusion proof counts only with the independently verified time evidence required by §10.4.
+  Store proof and lineage references so the authorized offline reviewer can reconstruct the exact counted cohort.
```

**Confidence** high  
**Category** cut/merge
