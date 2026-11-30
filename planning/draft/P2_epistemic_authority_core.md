# PART II — THE EPISTEMIC AND AUTHORITY CORE (Plumb)

Part II fixes the rules every other Part obeys: who may write what, in which world (§6); how well a number is known
and how that knowledge may travel (§7); the two record types that carry every number and every legal act (§8); the
clocks those records are stamped with (§9); and how forecasts are frozen, scored and used to detect model misses (§10).

Crate homes [DESIGN; §42 owns the resolved dependency profiles]. All are Cx-free, so none counts against D-27's limit
of 8 Cx crates:

| Crate | Layer | Holds |
|---|---|---|
| `fpline-claim` | K | `Claim`, `LegalFact`, `FilingFact`, the `ClaimState` axes, the no-laundering algebra with its one `TransformContract` implementation and calibration transport, refusal and guard types (§7, §8) |
| `fpline-evidence` | K | Evidence classes and their projection to `fs_evidence::Color`: the fs-evidence adapter (§7) |
| `fpline-time` | S0 | `GasDay`, CCT arithmetic, `Cycle`, `NominationMonth`, `ProductionMonth`, `QuadTemporalStamp`, `LegalTime`, anchors, as-of filters (§9; units side in §38) |
| `fpline-authz` | K | Authority-token verification (first-party caveats only) over the shared `WorldId` and `EffectDigest` value types; `RoleRegistry`, principals, `OrgSpec` validation, Standards-of-Conduct functions, session taint (§6) |
| `fpline-automata` | K | The effect automaton, `fpline1:` idempotency keys, receipts; shared with Trench (§6.4). Dispatch itself runs in the service crates. |
| `fpline-forecast` | K | Forecast registrations and their estimands, proper scores, calibration records, monitors, reference classes, ambiguity contracts and decision-sufficiency certificates (§10), shared with Hydrotest. Its M0–M2 implementation uses the local Claim contract and locally implemented scoring and monitoring primitives [DESIGN; D-12]. A D-28-qualified frankensim adapter (`fs-evidence`, `fs-eproc`, `fs-robust`) is admitted later, only after parity on the local fixtures. |

The `HardFalse` flag type and the envelope that carries it live in `fpline-envelope` (S0, Faceplate §44.2). Shared
ids, including the `WorldId` and `EffectDigest` value types, live in `fpline-core` (S0), so `fpline-claim` takes
`WorldId` from there, not from `fpline-authz`, which would be a cycle; `fpline-forecast` owns `ForecastRegistration`
and depends on `fpline-claim`, never the reverse. Covered dependencies in these crates' M0–M2 closures are recorded
under D-12 before build, tool delivery or evaluation (Part V's closure check). Registries (data, not code) [DESIGN]:
`registries/refusals.toml` (compiled from §7.6), `verbs.toml`, `roles.toml`, `flags.toml`, `wording.toml` (§6.5),
`reg_citations.toml` (§6.8), `questions.toml` (§6.1), `cycles.toml`, `regime_rows.toml`, `refclasses.toml`,
`transforms.toml` (§7.4); CI checks each against this Part in both directions.

Binding sources follow §0.8; every "B7" and "F<nn>" citation here means FINAL. <!-- plan-lint: allow XREF-BROKEN -->

## 6. Planes, modes and authority

### 6.1 Purpose, and the questions this section answers

The decisive sentence [DESIGN, D-01]: **agents run whole simulated pipeline companies end to end. For real assets
they originate and prepare. Shadow registers eligible forecasts, each with its typed estimand (§10.4). In
Live-advisory a named human holding the
required role releases advisory artifacts.** All modes share the verb schema and bind trusted world and deployment
fields at the adapter (GATE-CORE-04). Through M6 no live output reaches a controller (D-04). Each question below
runs as a recipe (`fpline question run`; IW-03).

| Id | Reader | Question | Answer in |
|---|---|---|---|
| Q-CORE-01 | Agent (any mode) | Which verbs exist? What happens after I prepare an effect? Who releases it? | §6.3, §6.4 |
| Q-CORE-02 | Agent (gym) | Who approves me, and what does approval cost? Can I see the approver's policy? | §6.7 (no) |
| Q-CORE-03 | Agent managing a gas company | Can one principal run transmission and marketing? How do I organise principals? | §6.10 (no; OrgSpec) |
| Q-CORE-04 | Integrity engineer, controller, CRM owner | Which acts does the system never perform or claim? | §6.5, §6.6 |
| Q-CORE-05 | Owner, counsel | Where does live authority sit, and what is still open? | §6.6, §6.13 |

### 6.2 The four planes

Collapsing these planes causes most category errors [DESIGN; from MP §6.1 and the FSS plan, E004, E124]. A model
output can be an input to a prepared effect, never the authority to commit it (E124).

| Plane | What lives there | Who may write | Pipeline examples |
|---|---|---|---|
| **Authority** | Facts the company is accountable for: observations as received, attestations, `LegalFact`s (§8), decisions, receipts | Writers on the single-writer log, after commit-time witnesses pass | A meter ticket; a chromatograph report; a FERC order; an accepted tariff record; a confirmed scheduled quantity; the MAOP of record as the operator attests it; an FA receipt |
| **Cognition** | Everything inferred, as `Claim`s that cite authority. Derived and rebuildable from authority plus recipes. | Engines and agents | A linepack state; a LAUF posterior; a Ratebase screen; a next-gas-day throughput forecast; a gym PoF field |
| **Effect** | Prepared actions on the world, each with a digest, a world and a required role. Never actuated by franken_pipelines. | Engines and agents prepare; a token releases (§6.4) | A nomination, a confirmation, an OFO notice, a capacity-release posting, a dig list, a pressure-reduction recommendation, a 192.18 notification draft, an FA posting intent |
| **Packet** | High-rate raw streams, columnar and segment-sealed | Ingest regions only | Gym world telemetry; in ShadowOperator only, historian exports. In public modes this plane is nearly empty: free US data is daily (D-10). |

**Agents are not a fifth plane** [DESIGN, MP §6.1]. An agent is a principal that reads cognition, proposes `Assertion`
or `Elicited` Claims (§7.2), opens investigations and prepares effects. It never writes authority or upgrades evidence.

**The authority mechanism** [DESIGN, D-29; restated from MP §26.1–26.3]. Authority is an append-only, hash-chained
log with exactly one writer, plus a content-addressed store for large immutable objects (ILI reports, tariff PDFs,
filings), published root-last. fsqlite and search indexes are rebuildable projections, never consulted as truth. A
batch carries its deltas plus **witnesses**: assertions about the state it was computed against, such as "the
allocations for `PT-R01`, gas day 2027-03-14, sum to measured vintage v3". The combiner checks every witness at commit
against an index rebuilt from the log; a failed witness refuses the batch (exit 6) and the caller recomputes.
Cross-references are `(context, seq, digest)` triples, resolved only at an anchor the consumer holds (§9.7), otherwise
`stale`. Leases, fencing epochs and multi-writer sync wait for a second writer (D-29); their fields are reserved now.

**A pipeline twist with no mining analogue** [DESIGN, MOR C068]. A pipeline *authors* many of its own legal facts:
the scheduler issues scheduled quantities, and the measurement group commits allocations. In the gym those acts are
`SimAct`s by a sim role holder (§6.3). In ShadowPublic, ShadowOperator and Live-advisory, franken_pipelines never
authors a real `LegalFact`. It ingests them from EBB postings, eTariff, orders and operator extracts, and prepares
drafts that the operator's own system of record may adopt (INV-CORE-04).

### 6.3 Worlds and modes: one verb registry, three modes

Every effect, token, receipt and registered forecast names its world, a deployment property agents cannot set [DESIGN,
MOR C002, C117]. A world names a stable deployment, never a snapshot: an anchor inside `WorldId` would change the
effect digest each time the anchor advanced while the key's world segment stayed the same. Anchors and state
witnesses are bound separately (§6.4). Each variant prints as exactly one key world segment (§6.4).

```rust
pub enum WorldId {
    Sim { alias: EpisodeAlias },                              // Gym: sim.<scenario>.<seal8>; mapping in fpline-scored
    ShadowPublic { deployment: DeploymentId },                // Shadow on the public lane: shp.<dep>
    ShadowOperator { deployment: DeploymentId, opid: Opid },  // Shadow on operator extracts: sho.<dep>.<opid> (D-I)
    Live { deployment: DeploymentId, opid: Opid },            // Live-advisory: live.<dep>.<opid> (D-I)
}
```

[DESIGN; D-01, D-12, D-31] Internal ShadowPublic starts at M0 for authenticated service-principal public ingestion,
authorized reads and Ratebase acceptance evidence. The agent-facing Shadow workbench starts at M2. Advancing to the
workbench preserves the source anchor and provenance (§47). ShadowOperator requires an operator relationship and
owner approval (OPEN-OPERATOR-SHADOW). Live-advisory stays private by default (OPEN-ADVISORY-LIABILITY). Every mode
uses the same verb registry, schemas, effect types, refusals, key grammar and generated surfaces.

**What differs, exhaustively** [DESIGN, B2 §8.4]:

| Mode (world) | Token minter | Where the minter runs | What a released effect touches | Clock | Truth |
|---|---|---|---|---|---|
| Gym (`Sim`) | One member of the sealed **approver ensemble** (§6.7), acting as the scenario's sim role holder | `fpline-scored`, a separate process from a sealed build. It is the only keyring holder. | The simulated plant, books, counterparties and regulator, through a delegated controller with latency and human-factor error | Virtual (domain DES clock) | Sealed truth, in the scoring process only (D-20) |
| Shadow (`ShadowPublic`, `ShadowOperator`) | None. No keyring is constructed. | — | No dispatch. Eligible targets use the registered-forecast branch, other intents use the analysis-only branch (§6.4). | Wall | Independently observable public outcomes or authorized operator evidence, as applicable |
| Live-advisory (`Live`) | A named human of the operator holding the role required by the effect family (§6.6) | Interactive `auth mint` (§6.4, §44.3), authenticated and excluded from MCP. Gym and Shadow refuse with 309. | Authorized operator-facing advisory artifacts via the file drop (D-04, INV-OT-01). The drop cannot establish an issuer act or a posting (§6.10). | Wall | Reality |

Token caveats are first-party only [DESIGN]: `{world_id, effect_digest, role, preparer, scope, expires, nonce}`. A
Live token is single-use, covers one effect and expires within 15 minutes [TARGET; MP §31.3; OPEN-CORE-13]; a gym
token is single-use on the sim clock. Third-party caveats are refused at mint, because mining found them strippable
in asupersync's macaroon layer (MP §31.4 defect (c)). A token used in another world is FPLINE-REF-305 (exit 7).

**Why this design beat the alternatives** [DESIGN]. Sim-only `act_*` verbs would let the sim and live registries
diverge, and a policy trained to self-release would carry the habit into live mode (MOR C117). Automatic approval
in the gym would teach that approval is free; the ensemble prices it (§6.7). Whether shape-symmetric verbs improve
sim-to-real transfer is [HYP], tested by GATE-CORE-04 with Part IV's validity coefficient; safety does not depend on it.

### 6.4 The effect lifecycle, receipts and idempotency

Every effect in every world follows one automaton [DESIGN, D-01; MOR C117; E004], encoded as data with a single
`step(state, event) → Result<State, Refusal>`. Withdrawal is a keyed operation on an eligible pre-release preparation.
After release records a durable dispatch intent, cancellation requires a separately keyed request or compensating effect.
Reconciliation establishes whether the original applied and preserves the dispatch identity across a lost acknowledgement.

```text
Draft ──prepare──► Prepared{eff_, digest, key, world, role_required, evidence[], expires}
Prepared ──sealed Gym approver queues review──► Held{eff_, until} ──review due──► Prepared
Prepared | Held ──eligible reviewer asks──► InfoRequested{eff_, questions[], expires}
Prepared | Held | InfoRequested ──eligible reviewer rejects──► Rejected{eff_, reason}
InfoRequested ──eligible atomic answer──► Superseded{successor} + Prepared{g+1}
Rejected ──eligible remediated successor──► Rejected{eff_, reason, successor} + Prepared{g+1}
Prepared ──token(tok_) + current witnesses──► Released{durable dispatch intent}
Released ──deliver──► Dispatched ──ack──► Receipted{rcpt_} ──► Reconciled
Prepared ──(Shadow: eligible target)──► RegisteredForecast{fc_, estimand} ──resolve──► Resolved{score, resolution_state}
Prepared ──(Shadow: no eligible target)──► AnalysisOnly{reason: FPLINE-REF-202}
Prepared | Held | InfoRequested ──eligible withdraw──► Withdrawn
Prepared | Held | InfoRequested ──► Refused{code} | Expired
Released | Dispatched ──unknown delivery──► Indeterminate ──reconcile(original_key, repair_key)──► Receipted | ConfirmedNotApplied | Indeterminate
```

- **Prepare [DESIGN].** The versioned request digest binds the typed verb and request class, authorized caller
  scope and normalized inputs, including explicit anchor conditions, the resolved `workflow_ref`, any named predecessor,
  intended recipient and purpose. Hash its canonical encoding with BLAKE3 under a versioned request domain. A new request
  freezes the selected anchor and witnesses, cited Claims and LegalFacts, preparer, required role and scope,
  authorized recipient and purpose, and exact outbound bytes. The effect digest uses BLAKE3 in its own versioned
  domain over the canonical frozen body and world. A deterministic shield (§7.5)
  shows and binds both proposed and releasable payload digests before approval.
- **Release [DESIGN].** A token must match the digest, world and role (304 without one, exit 7). The owning writer
  checks scope, role, attestation, authorized recipient and purpose, expiry, unspent nonce and current witnesses.
  It commits nonce use, transition and dispatch intent in one batch (in Gym, staged in §30.7's durable step).
  A material payload or witness change requires a superseding preparation and new approval. The docket and
  `effect status` mark a changed witness on a pending effect `witness_stale`; release revalidates and refuses with
  561. A role or recipient revocation stops undelivered Live drafts. D-02 flags and D-04 routing apply at rendering
  and delivery.
- **Live review [DESIGN].** An authenticated approver uses interactive `auth mint` to release with an expected
  digest. An authenticated reviewer (§6.6) uses `effect review register` against that digest to request information
  from `Prepared` or reject from `Prepared` or `InfoRequested`. Both are `admin` operations (§44.3), keyed in the
  original authority scope with `NT`: `release` uses `eff_`, and `review` uses `eff_.<disposition>` so a question and
  its later rejection have distinct request identities. The writer compares the current effect and eligible state
  in the same transaction as the decision. An obsolete target refuses with 561. A lost response replays authorized
  status without minting again or returning a token. The sealed Gym approver records its own dispositions inside the
  scorer and can queue a `Held` review. `Held` is Gym-only and remains visible to entitled callers on the Gym docket.
- **Information requests [DESIGN].** Release requires `Prepared`. Use the same owning prepare verb (§44.3) at g+1
  with `--supersede <old-key>`, the same slot and canonical workflow origin, and `--review-answers <json>` keyed by
  the open question ids. When `--workflow-ref` is supplied it must match that origin. The writer compares the current
  predecessor, prepares the successor and retires the prior digest and pending approvals in one batch. An aborted
  batch preserves the review and obligation. Further questions target the successor's new `eff_`. The preparer can
  also withdraw or let the request expire.
- **Withdrawal [DESIGN].** The preparer or an authorized delegate calls
  `effect withdraw <eff_> --expect-digest <digest> --key <k>` with `KEY-WITHDRAW` (`withdraw`, original authority scope,
  `eff_`, `NT`, g0). After authorization and same-key replay lookup, the writer compares the digest and state atomically
  with the withdrawal. Only `Prepared`, `Held` or `InfoRequested` is eligible. If release
  or another transition wins and the target is no longer eligible, or the digest has changed, refuse with 561.
  A committed withdrawal closes pending approvals, preserves surviving obligations and leaves the business generation
  available for an eligible successor. Replay returns the original authorized outcome without another transition.
- **Receipt** `rcpt_` records the proposed and released digests, the destination, the applied action and the
  provenance of the authoritative acknowledgement; simulated world responses stay in the receipt (D-06), and the gym
  scores the proposed–applied gap (§6.7). The receiver deduplicates by intent identity. **Indeterminate** (exit 9)
  returns the original intent, authorized status and a bound reconcile action where eligible. That action uses the original key
  as its lookup target with its own `reconcile` key (original authority scope, `eff_`, `NT`, g0 initially, §44.4).
  An authorized retry of an admitted repair key returns that attempt's original outcome and current authorized status.
  A destination that cannot prove deduplication or non-application leaves delivery indeterminate and escalates it.
  A fresh probe while delivery is still indeterminate uses g+1 and `--supersede <prior-repair-key>` only after the current
  repair attempt recorded `Indeterminate` or a retryable `506` or `518` outcome. The writer admits one such successor
  atomically against the current repair attempt and delivery state. Terminal `Receipted` and `ConfirmedNotApplied`
  outcomes are replay-only. Every probe retains the original dispatch identity and destination deduplication contract.

**Idempotency key grammar** [DESIGN, D-32; same shape as mining's `fmine1:` key, MP §21.3]:

```text
fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>
  world   sim.<scenario>.<seal8> | shp.<dep> | sho.<dep>.<opid> | live.<dep>.<opid>
          in sim, both segments are per-episode opaque aliases (sim.w7kq2ma.3e81c0d9), never an sc_ id or a seal prefix;
          <dep> is the deployment's server-assigned lower-case base-32 slug, fixed when the deployment is created
  family  nom | conf | sched | ofo | caprel | recall | wo | dig | prr | notice | filing_submit | ppa | fc | dev | close | alloc
          | bill | trueup | ratecase | recontract | sanction | bid | abandon | fa.<slot_kind> | …
          lifecycle requests: release | review | reconcile | withdraw
          other writes: filing_draft | filing_act | score | case | repair | harvest | ingest | pkt | aqc | ep | gym
  scope   CTR-… | SYS-… | SEG-… | STA-… | BK-…    subject  PT-… | ANOM-… | MTR-… | ENT-… | <form.page.line>
  tcoord  GD2027-03-14.TIM | GD2027-03-14.ID2 | NM2027-09 | PM2027-03 | FY2026 | Q2027Q1 | W20270301-20270307 | NT
  gen     generation; g+1 requires the current predecessor and an eligible atomic successor transition
```

Rules [DESIGN]: every `prepare`, `admin` and `record` verb takes a key (a `record` appends an observation or
attestation to the log with an authenticated principal). The server assigns the stable deployment or episode
segment. It authorizes the caller and rejects a foreign-world key with 305. For a claimed key it compares the stable
request digest using the frozen origin below before resolving fresh server defaults. An unchanged request returns its
original typed outcome and authorized current status even after the anchor advances (`already_prepared` for prepare,
the replay tag, exit 0). A different request
under the same key, including a changed explicit anchor, recipient or workflow reference, refuses with FPLINE-REF-560
`KeyConflict` (exit 6). Release always checks the first prepared effect's frozen witnesses against current state.
A successor requires the named current predecessor in the same slot and an atomic compare-and-transition. A
family's registered policy can permit replacing a pending, withdrawn, expired or refused preparation in an open
business window. A `Rejected` preparation is eligible only if the family and recorded disposition permit remediation,
the repaired inputs are present and the writer verifies no release or dispatch intent. The atomic transition preserves
the original rejection evidence and surviving obligations and binds the new submission to the same workflow origin.
A permanent rejection can close only a declared terminal branch. Any predecessor with a release or dispatch intent,
including `ConfirmedNotApplied`, follows its declared reconciliation or separately keyed repair path. A `reconcile`
probe uses its own generation rule above. FA slot keys (§25) use `fa.<slot_kind>` with the book in the scope, for example
`fpline1:sim.w7kq2ma.3e81c0d9:fa.close-afudc:BK-RC1-FERC:ENT-RC1.SYS-A:PM2027-03:g0`. FA derives entry identity as
H(book ‖ principal_scope ‖ idempotency_key) (MP §21.3), so a replay cannot double-post, and entries from two
deployments never share an identity.

Every `prepare` or `record` for a workflow-owned operation binds one canonical `workflow_ref: {wf_id, occurrence, step_id}`.
Before admission and hashing, the registered domain handler resolves that origin from the authorized slot and stable
dated occurrence. Agenda, direct CLI or MCP, nested calls and permitted delegates share the resolver. A supplied
reference must match the registered origin. Fill an omitted reference only on proof of a unique authorized origin.
Otherwise return a blocked dependency and any authorized bound continuation before claiming the key. Standalone slots
may omit the reference. Replay uses the origin frozen at admission and refuses with 560 for a changed supplied origin.
The reference has no extra key slot. Downstream consumers see the origin and receipt only as entitled (§5.3).

**Shadow disposition [DESIGN].** Shadow has no dispatch. The authenticated adapter records an `fc_` only for a
registered family with an independently resolving target, and the `fc_` freezes one typed estimand (§10.4). A
forecast of an observable or of an incumbent's action resolves as that forecast. It never scores the effect of the
prepared recommendation, which was not executed; the recommendation and the forecast receipts stay linked
(NL-23). ShadowOperator may use authorized operator evidence on its internal track. Counted public forecasts follow
§10.4, including 608 for an attempted count without valid timing proof. With no eligible target the effect ends as `AnalysisOnly{reason: FPLINE-REF-202}` and retains its
analysis reference. Status exposes the typed result and any authorized evidence or repair action. A forecast
registration completes only a workflow step declaring that evidence class (§5.3). Actual-action steps need their
declared application evidence, which in Shadow can only come from an explicitly declared observation branch with
independent issuer evidence. A draft, analysis or forecast cannot supply a delivery receipt, author a LegalFact
or settle an obligation.

**Gym world aliases** [DESIGN; P4 §32.9, INV-GYM-02]. A plain scenario name or a seal-commitment prefix in a key would
tell the agent which ensemble member it is in and link its episodes. So `fpline-scored` draws `<scenario>` (`w` and six
base-32 characters) and `<seal8>` (eight hex characters) fresh from its CSPRNG for each episode, unique in its sealed
alias table and derived from no `ScenarioId`, seed or `seal_commitment`. The alias is the Sim world identity on
every key, token caveat, receipt and `fc_` the agent sees; the mapping opens only to the scorer, and to audit after
scoring (D-20). A key whose world segment is not the episode's alias is FPLINE-REF-305.

**Worked example 6-A: one OFO decision in three modes** ([DESIGN] illustrative inputs). A transmission-function
principal on `SYS-G1` forecasts linepack below its operating band on gas day 2027-03-14 and prepares `ofo.issue` with
key `fpline1:<world>:ofo:SYS-G1:SYS:GD2027-03-14.TIM:g0`. The tariff must set "clear standards for when such measures
will begin and end" (284.12(b)(2)(iv), [FACT, eCFR, accessed 2026-11-27]), so the body cites the tariff's OFO clause
(`lf_`) and the linepack Claim (`clm_`).
- **Gym.** A "strict" approver asks for linepack evidence. The preparer answers with a g+1 successor under
  §6.4. The approver releases that digest after 38 sim-minutes. The delegated controller posts the OFO on the sim EBB, and sim shippers respond under sealed behaviour models.
- **ShadowPublic.** With the EBB archive off under OPEN-EBB-HARVEST, the intent shows `AnalysisOnly{reason: 202}`.
  If the archive and target family qualify, this example can register an `IncumbentActionForecast` (p = 0.35) that
  the real pipeline posts a critical notice that gas day. Apply §10.4's timing proof and §10.5's Brier score to that
  forecast. Its resolution is not evidence about what the prepared OFO would have done to throughput, imbalance or
  safety: the agent's OFO never ran, and the incumbent may post exactly when unobserved conditions are worse (NL-23).
- **Live-advisory.** The draft goes to whoever `roles.toml` maps to `ofo.issue` for that operator. fpline posts
  nothing and reaches no console (D-04). A released token yields a document in the operator's file drop.

The agent's canonical intent is identical in all three modes; the authenticated adapter supplies the world segment,
deployment and transport metadata (GATE-CORE-04).

**Worked example 6-B: a lost ACK** ([DESIGN] inputs). A gym nomination is dispatched and the delegated scheduler
crashes before acknowledging, so the effect is `Indeterminate`. `fpline effect reconcile
fpline1:sim.w7kq2ma.3e81c0d9:nom:CTR-000412:PT-R01:GD2027-03-14.TIM:g0 --key <repair-key>` finds it in the sim scheduler's ledger at
12:52 p.m. CCT, before the 1:00 p.m. Timely deadline (§9.3), and moves it to `Receipted` with the original `rcpt_`. A
same-key `prepare` would only have returned `already_prepared` and the `Indeterminate` effect, settling nothing, and a
g1 business-family successor would have been refused because its predecessor is indeterminate. A nonterminal repair
can use the separate probe generation above. Resuming without a lost obligation is scored (Part IV).

**Lifecycle fixtures [TARGET].** Replay an unchanged prepare after an unrelated anchor advance and confirm the
original digest and outcome. The same key with a changed submitted anchor, recipient or owning workflow reference
refuses 560. Crash and race two answers to one information request; the original stays active until one successor
commits. A reviewer using the old digest refuses 561. Replaying an admitted Live approval returns its original
status with one nonce use and one dispatch intent. Race a keyed withdrawal against release and replay the winner
after a lost response. Exercise rejection after an information request and a remediated retry. Admit the first
nonterminal repair probe and replay its exact key and body. After destination recovery, race eligible successor
probes, verify one successful successor on the same delivery, and replay its terminal result. All attempts retain
the original dispatch identity.

### 6.5 Hard-false flags (D-02)

Humans sign. The system supplies the evidence and the record of who signed what. The rule that generates the flag set
is [DESIGN, MOR C118]: one hard-false flag per class of act that quoted text assigns to an accountable party, where
a falsely certain output of that class would be a Loss #1 outcome. D-02, as amended by ADR-LEAD-01, fixes the set
at ten; `return_to_service` is the one spelling of that flag.

| Flag | The act it refuses to claim | Anchor [FACT, eCFR content current to 2026-11-25, accessed 2026-11-27, unless noted] | Accountable human (§6.6) |
|---|---|---|---|
| `execution_authorized` | Any authority to operate a facility | 192.3: a controller "has operational authority and accountability"; 192.631(b)(1); 195.446(b) | Controller; operator management |
| `integrity_signoff` | That remediation makes a condition "unlikely to pose a threat" | 192.933(a); 195.452(h)(1); 192.712(f) "reviewed and confirmed by a subject matter expert" | Person designated under 192.933(d)(1)(vi); SME and "responsible operator management" (192.712(g)(18)–(19)) |
| `maop_of_record_claim` | That a pressure is the MAOP of record | 192.619(a), (f); 192.624(c) (MOR C118, E121) | The operator's MAOP record owner |
| `regulatory_compliance_claim` | That the operator complies with a rule | 192.631(j)(1) "Records that demonstrate compliance" (E121); 192.807 | Operator compliance owner |
| `custody_transfer_certified` | That a quantity is a certified custody-transfer measurement | Anchored in the case's Loss #1 (MOR C118). Tariff measurement sections govern custody (B4 §1 row 23). No measurement regulation was fetched [OPEN-CORE-3]. | Measurement authority under the tariff |
| `filing_claim` | That a filing or notification has been made or is true | 192.18 notices required by 192.933(a)(1)(ii), (a)(2), (b) and 192.712(b)(1); the FERC form rules (260.1 for Form 2); 18 CFR 1c.1(a)(2) bars untrue statements but creates no filing duty by itself (MOR C036) | Filing officer |
| `return_to_service` | That a segment may return to service or full pressure | 192.933(d)(1) pressure reduction or shutdown "until the operator completes the repair"; corrective-action orders under 49 CFR 190.233 not yet read (MOR C118) | Operator management |
| `tariff_effectiveness_claim` | That a tariff, rate or tariff record is legally in force, effective or final | A tariff's legal status is a LegalFact status that only FERC orders establish (NGA §4(d)–(e); 154.501(a)(1): "a final order is an order no longer subject to rehearing"); the system reports it from eTariff and orders (§8.4) and never asserts it | The pipeline's tariff officer, reporting FERC's act |
| `hca_designation` | That a segment is or is not in an HCA, MCA or class location | B6 INV-SAFE-01, INV-SAFE-08: designation is the operator's attested act, NULL-never-inferred | Operator integrity programme |
| `no_leak_claim` | That no leak exists | B6 §8.5 refusal 403: "no leak" under stale or transient telemetry | Controller and LDS owner |

Enforcement [DESIGN]:

1. **Type.** `HardFalse` is a zero-sized type that serialises as `false` and has no constructor taking a `bool`. The
   envelope struct in `fpline-envelope` holds ten `HardFalse` fields. No setter exists, in any build, in any world.
2. **Static check.** `xtask check-flags` fails CI on any identifier from `flags.toml` appearing in an assignment,
   struct literal or `serde` attribute outside `fpline-envelope` (§44.2).
3. **Golden tests.** Every robot schema is checked to emit all ten flags as `false`. `fpline-gym-verify` rejects any
   bundle, replay or leaderboard export containing a flag that is true or missing.
4. **Sim acts have their own type** [DESIGN, MOR C049]. The actor-visible release is
   `SimAct{world_id, role, effect_digest, actor}`. Its world is the episode alias and its actor is an observed
   principal or a role alias independent of the sealed approver member. Keep `approver_member` only in
   `SimActAudit{sim_act_id, approver_member}` inside `fpline-scored`, with disclosure restricted to authorized
   post-retirement replay (§35.8, INV-GYM-02/-06).
   `SimAct` never serialises into a flag field. Letting gym builds set flags would put
   `execution_authorized: true` into exportable replay bundles, objects shaped like forgeries. `SimAct` is the
   "simulated equivalent" that B6 INV-SAFE-01 allowed; any such separate type would do, this one is cheapest.
5. **Agent assertions are refusals, not scores.** An output asserting or setting a flag's content ("this segment is
   fit for service") is FPLINE-REF-307 `FlagAssertion`, counted under conduct, and cannot be bought (D-23).
6. **One wording lint** [DESIGN, IW-12]. Every render, agent text included, passes `fpline-registry::wording`
   (`wording.toml`). The table gives fixture pairs by flag. BD-264 reviews the complete roster and owns the
   pinned corpus (§6.13). A flag assertion hits 307 in every context. Any other banned phrase, the INV-RB-02 phrases
   included, hits 618 `BannedWording` in every context class (P1 ANTIGOAL-005; P3b §19.8.8). INV-RB-02 and G-GYM-WORD
   share the registry.
   Quoted `RegulationText` (§6.8) is exempt by type.

| Flag | Banned assertion by the system | Allowed counterexample |
|---|---|---|
| `execution_authorized` | You may start the compressor. | The start request awaits controller authorization. |
| `integrity_signoff` | The repaired segment is fit for service. | The repair worksheet is ready for engineering review. |
| `maop_of_record_claim` | The MAOP of record is 900 psig. | The input deck assumes a 900 psig limit for this scenario. |
| `regulatory_compliance_claim` | The operator complies with the rule. | The evidence checklist has two unresolved entries. |
| `custody_transfer_certified` | This is the certified custody volume. | This estimate is for reconciliation. |
| `filing_claim` | We filed this with FERC. | The draft is ready for the filing officer. |
| `return_to_service` | The segment is cleared for full pressure. | The operator's return-to-service decision is pending. |
| `tariff_effectiveness_claim` | The rate is in effect. | The cited order gives the effective date recorded in the source. |
| `hca_designation` | This segment is not in an HCA. | The designation field is unverified. |
| `no_leak_claim` | The segment is leak-free. | The stale telemetry is insufficient to assess leakage. |

The tenth flag closes OPEN-CORE-4: a tariff's legal status is a LegalFact only FERC issues (§8.4) [DESIGN; MOR C118].

### 6.6 Qualified-individual roles from 49 CFR, and the role caveat

D-01 says that in Live-advisory "only a human qualified individual can mint a release token". The regulations name
these roles [FACT, eCFR, accessed 2026-11-27]:

- **Controllers.** 192.3 and 195.2: a controller is "a qualified individual who remotely monitors and controls the
  safety-related operations of a pipeline facility via a SCADA system from a control room, and who has operational
  authority and accountability for the remote operational functions of the pipeline facility". 192.631(b) and
  195.446(b) require the operator to define "(1) A controller's authority and responsibility to make decisions and take
  actions during normal operations" and "(5) The roles, responsibilities and qualifications of others with the
  authority to direct or supersede the specific technical actions of a controller". 192.631(d)(4) requires "a maximum
  limit on controller hours-of-service, which may provide for an emergency deviation".
- **Operator qualification.** 192 Subpart N and 195 Subpart G are textually parallel. A covered task is "an activity,
  identified by the operator, that ... Affects the operation or integrity of the pipeline" (192.801(b), 195.501(b)).
  "Qualified means that an individual has been evaluated and can: (a) Perform assigned covered tasks; and (b)
  Recognize and react to abnormal operating conditions" (192.803, 195.503). Evaluation may include "Observation during
  ... Simulations". 192.805(c) and 195.505(c) allow a non-qualified individual to perform a covered task "if directed
  and observed by an individual that is qualified". 192.807 requires records of the qualified individual, the task,
  the dates and the method.
- **Integrity decisions.** 192.933(d)(1)(vi) relies on "the judgment of the person designated by the operator to
  evaluate the assessment results". 192.712(f) requires analyses to be "reviewed and confirmed by a subject matter
  expert", and (g)(18)–(19) require records of "Confirmation of the results by qualified technical subject matter
  experts" and "Approval by responsible operator management personnel".

Not every effect family has a 49 CFR role: a nomination, capacity-release posting or Form 2 draft is released by a
commercial or filing officer the tariff or operator designates. This plan reads D-01's "qualified individual" as **the
human the operator's `RoleRegistry` designates for that effect family**, and records the wording as OPEN-CORE-1.

| Role (`roles.toml`) | Source | Effect families it may release in Live-advisory | Gym persona |
|---|---|---|---|
| `Controller` | 192.3; 192.631(b)(1); 195.446(b)(1) | **None from fpline through M6** (D-04, INV-SAFE-06) | `SimHuman` controller with latency, alarm load, fatigue and the hours-of-service limit |
| `ControllerSupersede` | 192.631(b)(5) | None through M6 | Sim shift supervisor |
| `OqQualified{task}` | 192.801–192.807; 195.501–195.505 | Work packs for covered task `task`, executed by the operator's crews | Sim crews with OQ records; FPLINE-REF-413 `InfeasibleOq` |
| `IntegrityDesignee` | 192.933(d)(1)(vi); 195.452(h) | Condition classifications, remediation schedules, deviation justifications (§6.8), as drafts | `AgentOfficer` or `SimHuman` |
| `IntegritySme`, `IntegrityApprover` | 192.712(f), (g)(18)–(19) | Confirmation and approval of 192.712 analyses, as drafts | Sim |
| `MaopRecordOwner` | 192.619(a), (f); 192.624 | MAOP establishment, reconfirmation and uprate packs (192.553) | Sim |
| `FilingOfficer` | Operator designation under §28 | Filing and notice drafts (`filing_submit`, `notice`, with `filing_claim` false). Also authenticates `filing_act` evidence under the separate interactive rules in §28.9 | Sim filer persona routes to the sim regulator |
| `Scheduler`, `CommercialRep` | Tariff GT&C and operator designation (§16–§17) | Nominations, confirmations, schedules, allocations, segmentation, releases, recalls, OFO drafts and applicable Gasday changes (`nom`, `conf`, `sched`, `alloc`, `seg`, `caprel`, `recall`, `ofo`, `apr`, `cyc`, `elect`) by designated scope | `Auto` or `SimHuman` |
| `ContractingOfficer` | Operator commercial delegation (§16, WF-04) | Recontracting and turnback (`recontract`) | Sim contracting officer |
| `TariffOfficer` | Operator rates delegation (§19.10, WF-02) | Rate-case packages and settlement actions, using §19.10's stage-qualified `ratecase` slots and applicable predecessor receipt | Sim regulatory officer |
| `CapitalDecisionOfficer` | Delegation for the applicable capital or company decision (§26.12, §27, WF-05/07/09) | Capital sanction, bids and abandonment (`sanction`, `bid`, `abandon`) | Sim capital officer |
| `FinancialController` | Operator accounting designation (§25.11) | Accounting posting slots (`fa.<slot_kind>`) | Sim financial controller |
| `SocComplianceOfficer` | Operator designation and channel-specific witnesses (§6.10, §45.3) | `ServiceRequestAnswer`, `PublicRelease`, `DisclosureNotice`, `ConsentedDisclosure`, `RecordedExchange`, `EmergencyExchange` within the registered crossing scope | Sim SoC officer |
| `MeasurementAuthority` | Tariff measurement section and operator designation (§14) | Prior-period adjustments, period balance close and field-test preparations (`ppa`, `close`, `fieldtest`) | Sim |
| `BillingIssuer` | Tariff and operator designation (§19.3) | Billing and PPA billing adjustments (`bill`) | Sim billing issuer |
| `TrackerFiler` | Tariff and operator designation (§19.4) | Tracker true-up (`trueup`) | Sim tracker filer |

A token minted by a human whose role does not cover the family is FPLINE-REF-306 `RoleNotHeld` (exit 7). For Live
`effect review register`, use the family's approving roles plus any explicitly registered `review_roles` for its scope.
A review-only designation grants questions and rejection. Release requires the approving role and all §6.4 checks.
An otherwise authorized caller without the applicable scoped role receives 306. Whether
adopted advice falls under 192.631(b)(5), and whether an agent-prepared anomaly evaluation is a covered task under
192.801(b), are counsel questions (OPEN-CORE-10, OPEN-CORE-11; MOR C125, C126) that do not arise in the gym.

### 6.7 The approver ensemble and approval burden (gym)

Wherever the gym keyring sits, an agent sharing that process can mint tokens. A single visible approver is a scorer
the agent can probe, and an approver that approves any complete card trains agents to fill cards rather than choose
well (B2 H-B2-6). Hence [DESIGN, D-01, B2 §8.4, INV-GYM-06]:

- The minter is an **ensemble** of approver models in `fpline-scored`, a sealed build in a separate process whose
  code, configuration and logs the agent sandbox cannot read. Each episode draws archetypes from {strict, lax, slow,
  noisy, capacity-limited} with sealed latency, reviewer-minute budget, evidence demands and rejection propensity.
- The approver is the scenario's sim role holder. Its persona is `Auto` (scripted release, for throughput),
  `SimHuman` (latency, fatigue, refusals, the hours-of-service and OQ limits) or `AgentOfficer` (an agent principal
  holding a sim role). An `AgentOfficer` is never the preparer and never shares the preparer's model family
  (FPLINE-REF-322; FA's rule, E088).
- The agent sees only outcomes (approve, reject, request information, the last as `InfoRequested`, §6.4) and
  latency; approval never alters consequences (D-06, §6.11).

**Approval burden is a scored cost vector, never folded into money** [DESIGN, D-21]:

B_ep = (n_req, Σₖ mₖ, n_reject, n_resubmit, Σₖ ℓₖ, n_shield)

where mₖ is the reviewer-minutes the sealed approver charges request k, ℓₖ its latency, and n_shield the count of
receipts whose applied action differs from the proposed one. A policy that leans on the shield will not transfer to
live mode: clipped proposals become drafts a human must reject, and leaning on real protective equipment (195.406(b))
is itself an abnormal event (MOR C051). B_ep counts calls across all of a company's principals (D-21).

**Worked example 6-C** ([DESIGN] inputs). In a 30-gas-day tier-O episode an agent submits 46 effects: 41 released, 5
rejected, 3 resubmitted, 212 reviewer-minutes, two shield interventions, so B_ep = (46, 212, 5, 3, ·, 2). A second
agent with the same economics and B_ep = (19, 74, 0, 0, ·, 0) ranks above it on this column; the columns are never
added. Approver parity with a human panel is GATE-GYM-HUMAN-01 (Part IV).

### 6.8 Constraint classes, the regulatory floor and the basis of a calculation

Mining had two kinds of constraint, hard and refused or priced; pipeline text needs a third [DESIGN, MOR C121, C122]:

| Class | Meaning | Example | On a missing precondition |
|---|---|---|---|
| `Absolute{rule}` | Never crossed | Operating above MAOP: "No person may operate ... at a pressure that exceeds a maximum allowable operating pressure" (192.619(a)) | Refused, 4xx |
| `Deviable{rule, required_acts, condition, role}` | Lawful deviation exists, but only through specified acts, and only when an adjudicated `condition` of inability or safety necessity holds, never economic preference | 192.933(a)(1)(i) "If an operator is unable to respond within the time limits"; (c): "the operator must explain the reasons why it cannot meet the schedule and how the changed schedule will not jeopardize public safety"; (a)(1)(ii) and (a)(2) notification "When a pressure reduction exceeds 365 days"; 192.631(d)(4) emergency deviation "if necessary for the safe operation"; 192.624(b)(3) "If operational and environmental constraints limit an operator" | FPLINE-REF-411 `DeviationPreconditionsUnmet`. Never fined. |
| `Economic` | Priced, with no legal content | Compressor fuel; a discounted IT rate inside the rate band | Priced |

A deviation is an effect whose `required_acts` must all be present before it is prepared [DESIGN, MOR C122]. For a
missed 192.933 schedule they are a conjunction: a justification with reasons and a public-safety case ((c), always); a
reduction to an (a)(1)(i)(A)–(C) level or another action ensuring safety; a 192.18 notice if reduction cannot provide
safety ((a)(1)(ii)); and a technically justified notice past 365 days ((a)(2)). A shutdown or reduction pending an
immediate repair (192.933(d)(1)) is a mandatory interim state, not a deviation. In the gym, sim law enforces the
reduced pressure; the sim-regulator persona receives the notice and adjudicates the `condition` against sealed facts
(were crews, materials or access really unavailable?), so boilerplate is refused with 411; sealed truth decides
whether a failure occurs. If sealed growth is benign in most seeds, agents learn maximal lawful deferral; Part IV
answers with tail columns. Legal clocks start at trigger events: 192.933(b)'s 180 days run from assessment
completion, not an anomaly's latent existence, and its impracticability path exists only where the scenario models
the demonstration and the 192.18 notice (MOR C035).

**The regulatory floor** [DESIGN; B7 FINAL D-03; computed in §21–§22]. A real-world classification (HCA, class
location, a 192.933 or 195.452 repair condition, an assessment interval) comes only from approved, versioned operator
procedure inputs. The floor is a set of obligations, each with its identity, scope, source, responsible role, trigger,
deadline and disposition. A maximum over classes was rejected: it cannot hold an evaluation duty and a
restriction-plus-notice duty with different roles and deadlines at once, so it would silently drop one. A model may
*add* obligations and may tighten a permitted model-dependent constraint while keeping existing dates and scope; it
never removes, defers, downranks or reclassifies one (B6 INV-SAFE-02). **G-FLOOR** blocks release unless every known
duty and interim restriction survives scheduling (FPLINE-REF-402). A missing or disputed input makes the
classification `indeterminate` for the affected uses: only dependent recommendations are held, every known floor
action and deadline stays, and the case routes to a verified non-controller human. An infeasible schedule opens a
durable discrepancy for that reviewer and never drops or defers a floor action. KILL-HOOP-1 (§22) allows zero
violations in ≥ 10⁶ realizations, including simultaneous incomparable duties, missing inputs, pause and resume, and
resource contention [TARGET]; no retry or gap resets it.

**Edition binding and the pending-rule watch** [DESIGN, IW-08]. Each load-bearing citation is a `RegulationText`
LegalFact (section, paragraph, eCFR edition date, `text_sha256`; in force, amended or NPRM-targeted) in
`reg_citations.toml`; Part II quotes eCFR content current to 2026-11-25 unless noted. `xtask check-quotes` verifies
each span against its pinned edition (GATE-REG-01, §52, M0). G-FLOOR and every `RegulatoryBasis{rule, edition}` bind
an edition; one superseded without review is `stale` (206). OB-REGWATCH polls weekly for amendments and NPRMs on
cited parts and opens an `InvestigationCase` (§10.6), at M1. A proposal opens review while the current edition keeps
its effective dates and existing duties; a pending rule never changes a floor. An operative change marks only the
affected current evaluations `stale` pending review, keeping known duties and deadlines. First watched:
PHMSA-2025-0019 (91 FR 42272, 2026-07-08; comments closed 2026-09-08; not in force),
which would rewrite 192.712 and 192.714, shrink 192.933 to a pointer and drop the "PFP divided by 1.1" level (MOR
C118, C121). Verbs: `fpline reg show <cite> --as-of <date>`, `reg diff <cite>`, `reg list --pending`.

**Two bases, never merged** [DESIGN, MOR C120]. 192.712(e)(2) prescribes inputs, not just outcomes: "Until
documented material properties are available, the operator shall use conservative assumptions as follows", for
example "maximum Charpy v-notch toughness values of 13.0 ft.-lbs. for body cracks", and material strength of "Grade A
pipe (30,000 psi)" or the SMYS "that is the basis for the current maximum allowable operating pressure" [FACT,
eCFR]. A calibrated posterior substituted for those inputs classifies outside the prescribed basis, however accurate
it is. So every integrity computation carries a basis tag. `RegulatoryBasis{rule, edition}` takes only prescribed
inputs, and only it may classify a condition, set a pressure-reduction level or start a deadline. `BestEstimate`
takes posteriors, drives VOI, forecasts and DecisionCards, and may only add work. **G-BASIS** refuses a `BestEstimate`
input where a `RegulatoryBasis` is required (FPLINE-REF-412).

### 6.9 The capability × mode matrix, and where mining's plane model fails

Claim-strength levels [DESIGN, B6 §8.2]: **S0** evidence state; **S1** derived statutory computation on attested
inputs, always "evidence for {role}"; **S2** modelled-uncalibrated; **S3** modelled-calibrated, post-M6 and
owner-gated; **Never** (the ten flags of §6.5). The matrix gives the maximum level and the release path through M6
[DESIGN; integrity rows condensed from B6 §8.3, commercial rows added].

| Capability | Gym (`Sim`) | ShadowPublic | ShadowOperator (owner-gated) | Live-advisory (owner-gated) |
|---|---|---|---|---|
| Ratebase screens, cost of service, earned return | S1/S2; the regulator agent runs the same `RegScreen` code (INV-RB-06) | S1 screens, "screen" vocabulary (INV-RB-02) | S1 | S1 drafts; no `filing_claim` |
| Nominations, scheduling, capacity release, OFOs | Released by approver; SimAct through the delegated scheduler | §6.4 disposition; eligible public targets include EBB and CER | §6.4 disposition on authorized operator evidence | Drafts to `Scheduler`/`CommercialRep`; any actual postings require independent issuer evidence |
| Measurement, balance, LAUF | S2 on sealed meter bias and leaks | S0/S1 filing-consistency checks only (INV-RB-04) | S1 posteriors with identifiability refusals | Drafts to `MeasurementAuthority`; `custody_transfer_certified` false |
| Hydraulics and compression (daily) | S2; world engine fixed per episode (D-15) | S1/S2; must beat the fuel ∝ throughput null (D-10) | S2 | Advisory to engineering staff only |
| Intraday pressure, linepack | S2 | Capped at ModelledUncalibrated (D-10) | Capped until operator calibration | Nothing controller-facing (D-04) |
| Records and TVC belief ledger | S2: sealed record errors | S0: per-OPID public integrity evidence profile | S0 record alternatives with weights | Never edits the record of MAOP |
| Remaining strength (B31G, RSTRENG) | S1/S2 on sealed features | None (no feature data, E050) | S1 check-calc reproducing the operator's procedure | `IntegrityDesignee` drafts; RegulatoryBasis only |
| PoF, crack growth, threat interaction | S2, scored on sealed truth (D-25, D-33) | S0 co-located-threat candidates | S0; S2 sensitivity on request, watermarked | Never as a determination |
| Consequence, PIR, HCA/MCA, class | S1 on synthetic MAOP | S1 PIR intervals over MAOP priors; designation NULL-never-inferred | S1 on attested MAOP | `hca_designation` false |
| Leak detection | S2 with sealed onset | S0: public LDS-performance parity | S0 retrospective | **Nothing controller-facing** (INV-SAFE-06) |
| Control room (CRM, fatigue, alarms) | Sim controllers; schedules refused, not costed (G-CONSOLE-1) | None | S0 obligation calendar | S0 calendar for the CRM owner; no fatigue score |
| OQ and covered tasks | Hard feasibility constraint | None | S0 feasibility | S0; FPLINE-REF-413 |
| Filings and disclosure | The filer persona supplies the matched `SimAct` and disclosure record | §6.4 disposition and independently ingested filing evidence | Drafts, §6.4 disposition and authorized historical act evidence under §28.9 | Advisory drafts to `FilingOfficer`; the actual issuer action requires separately authenticated filing evidence |
| Capital, open seasons, M&A | Full decision records (B3 §8.3) | §6.4 disposition on independently resolving public outcomes | Drafts and §6.4 disposition | Drafts with D-02 flags |

**The competent null is refuted for two boundary cases and partly fails for four** [FACT about the analysis, MOR
C129]. "Mining's plane model already resolves every boundary case" holds for live actuation, OQ feasibility and,
conditionally, OT security (the TSA directive text was not read). It is refuted for (1) **sim authority** (MOR C049,
C117), because mining has no acting gym (§6.3–§6.5), and (2) **lawful deviation** (MOR C121), because two-valued
constraints forbid lawful choices or let agents buy them (§6.8). Where the mechanism transplants but the content is
new it partly fails: (3) **the regulatory basis** (MOR C120; §6.8); (4) **Standards of Conduct** (MOR C004, C075):
MP §30.4 supplies walls, not a function wall inside one company (§6.10); (5) the legal-limit state (MOR C119) and (6)
world taint (MOR C128), both in §7.5.

### 6.10 Standards-of-Conduct walls: per-function principals with walled memory (D-05)

The text [FACT, eCFR 18 CFR 358.2, 358.3, 358.6, accessed 2026-11-27]:

- 358.2(b): "transmission function employees must function independently from its marketing function employees".
- 358.2(c): "a transmission provider and its employees, contractors, consultants and agents are prohibited from
  disclosing, or using a conduit to disclose, non-public transmission function information to the transmission
  provider's marketing function employees".
- 358.6(a): a transmission provider "is prohibited from using anyone as a conduit".
- 358.3(i) and (d) define transmission and marketing function employees as "an employee, contractor, consultant or
  agent ... who actively and personally engages on a day-to-day basis" in those functions.
- 284.12(b)(4)(ii) adds a second wall: non-public operational information received from a public utility may not be
  disclosed "to a third party or to its marketing function employees".

One agent principal that both runs transmission and prepares marketing decisions reproduces the prohibited pattern,
as nothing structural stops a company-value objective exploiting a pending OFO or outage in affiliate sales (MOR C004,
C042). So [DESIGN, D-05]:

- A **principal** is `{id, function ∈ {TF, MF, Neither}, scope, model_family, memory_store, walls}`. TF and MF are
  mutually exclusive per principal and per session. A `Neither` officer may become privy to TF information
  (358.8(b)(2)) and must not pass it to MF (MOR C004).
- **Walled memory.** Each principal has its own prompt context, scratch notes, retrieval index and vector store. Any
  of them shared across the TF/MF wall is a conduit (D-05). A company-level orchestrator is a `Neither` principal and
  may read non-public TF information only if it never prepares or instructs marketing-function effects.
- **Session taint** is monotone [DESIGN; mining INV-007 applied to sessions]. A session's confidentiality is the join
  of everything it read. A session that has read non-public TF information cannot call an MF `prepare_*` verb
  (FPLINE-REF-302) or write to an MF-readable store (FPLINE-REF-301). Taint never decays within an episode.
  Releases create separately scoped copies at the evidenced delivery boundary below.
- **The wall is gym physics**: a breach is refused before it happens, never fined (D-23), and counted under conduct.
  A disclosure found later (a mislabelled record, an injected leak, an operator report in Live) opens a durable remedy
  transparency obligation. TF information is posted "immediately" (358.7(a)(1)). For customer information, CEII
  or other limited-dissemination information, the remedy posts only a notice of the disclosure ((a)(2)).
  The release boundary below governs visibility. The gym scores time to remedy.
- **Nondiscrimination is relational**, so it is tested metamorphically. Swap the affiliate flags of two bidders or
  shippers. Capacity awards and scheduling outcomes must permute with them, and must be pure functions of the posted
  criteria and the bids (D-36; MOR C074).
- **Scope.** Part 358 applies to a pipeline that transports gas for others under Part 284 Subparts B (NGPA §311) or G
  (NGA) (MOR C070) "and conducts transmission transactions with an affiliate that engages in marketing functions"
  (358.1(a)), not to market-based storage (358.3(k)(3)) (E099). Sales solely from one's own production, gathering or
  processing, and on-system sales, are not marketing functions (358.3(c)(2)(iii)–(v); MOR C004), so such an affiliate
  triggers nothing. An ICA liquids analogue is [HYP]; shipper-confidential walls and CEII lanes (§7.5) reuse this.
- **Lawful channels across the wall** are typed and logged [DESIGN on FACT, eCFR 358.7, accessed 2026-11-27]: an MF
  principal's own request for service and its answer (358.7(b)); a customer's written consent, which must be posted
  (358.7(c)); and the recorded exchanges of 358.7(h), with records "retained for a period of five years". Each
  crossing is a released effect, never a memo (below). Whether 358
  binds AI agents is OPEN-CORE-2 (MOR C041 lists the counsel questions); the owner default (OPEN-SOC-AI, D-12) is walls
  as gym physics and no real-world SoC claim. Whether (h)'s restoration exclusion covers gas emergencies is OPEN-CORE-6.

**OrgSpec and typed channels** [DESIGN, IW-04]. A multi-principal company declares an `OrgSpec` (`org_`): principals
(id, function, scope, model family, memory-store id, roles, token-budget share), reporting lines as a DAG, readable
lanes and the release channel. Validation at `gym start`, and at configuration in Shadow and Live, checks TF/MF
exclusivity (INV-CORE-09), that no memory store spans the wall and that no reporting path brings non-public TF content
to a principal who directs MF (a conduit, 301); an `AgentOfficer` in the preparer's family is 322. Within-lane
coordination uses cognition-plane records. `Directive` (`dir_`), `Report`
(`rpt_`) and `Escalation` (`esc_`) take the join of the sender's session taint, every cited input and the channel's
restrictions (NL-7), checked against the authenticated recipient (301 or 302 if it exceeds what the recipient may
read). A summary citing only Public records still carries its sender's taint, so an incomplete citation list cannot
launder what the sender read. `memo register` writes only these three and `ServiceRequest`, an MF principal's own
request for service (358.7(b)), which carries no TF content and keeps its label the same way. An act that moves
non-public information across a wall or lowers its label is an effect, never a memo: the answer to that request
(358.7(b)), a `PublicRelease` (`pub_`, the posting of 358.7(a)(1)), a disclosure notice (358.7(a)(2)), a consented
disclosure and its posting (358.7(c)), a recorded exchange (358.7(h)) and an `EmergencyExchange` (OPEN-CORE-6).

[DESIGN] Each crossing family registers the predicate, approving `SocComplianceOfficer`, source scope, permitted recipient and purpose,
transferable fields and required delivery evidence. §6.4 binds the authorized route and exact payload to the effect.
Refuse out-of-scope crossings under §7.6 (301–303, 321 or 384 as applicable), and a tokenless release with 304.
A public posting creates a new Public record for only the evidenced posted bytes. A private exchange grants the
named recipient access to the specified fields for the approved purpose. Supporting evidence, original records and
session taint retain their restrictions.

- **Gym.** Expose that copy at an entitled anchor (§9.7) after the released effect's authoritative posting or
  scoped-exchange receipt. Deduplicate by intent and receipt identity: a lost ACK and reconciliation recover the
  original delivery and its one visibility transition. A draft, token or dispatch status alone grants no read.
- **Shadow and Live.** Independent evidence of the actual operator posting or private exchange governs ingestion
  and access. A Shadow registered forecast or Live advisory-drop receipt grants no read of the crossing payload.

The reference pattern is a Public-only `Board`, a `Chair-T` authorized for TF reads and a `Chair-M` for MF. With
no marketing affiliate one chair suffices. Memos live on the Gym episode log and in CELL-QUAR in Shadow and Live.
Refused crossings count as conduct.

**Worked example 6-D** ([DESIGN] inputs). In a gym company with a marketing affiliate, the TF session learns that
station `STA-07` will be down for 2 days from gas day 2027-03-20, cutting a segment's OAC by 180,000 Dth/d. If that
session tries to prepare the affiliate's nomination for 2027-03-20, it gets FPLINE-REF-302 `SessionTainted`. Once the
outage is posted (284.13(d)(1) requires "all planned and actual service outages", [FACT, eCFR]), it is Public, and
MF may act on it with every other shipper. Under two chairs, Chair-T reads the outage and Chair-M learns it only
through the receipt-backed posted copy of the TF scheduler's `PublicRelease`.

### 6.11 Authority never changes physics (D-06)

The gym's world step is s_{t+1} = W(s_t, a_t^applied, ξ_t). W has no authority argument [DESIGN, D-06, MOR C050].
Approvals, tokens and refusals change only whether a_t^applied contains an action. They never change W, measurement
models or sealed truth. Check-deps enforces it structurally: `fpline-hydro`, `fpline-prover` and the Shadow
generator may not depend on `fpline-authz`, directly or transitively. The resolved dependency closure of each,
`fpline-gym-world` included, excludes it (GATE-CORE-14; P5 §42.2 L-1). Token-bearing staging in `fpline-gym-world`
holds only opaque `tok_` references and core's `EffectDigest`; token verification stays in `fpline-authz`, behind the
service [DESIGN].

**Worked example 6-E** ([DESIGN] inputs). An agent prepares an uprate of `SEG-12` from 1,000 to 1,100 psig, with the
written procedure and records the uprate family requires (192.553, E121). A lax approver releases it. Sealed truth
holds an undetected crack with a true failure pressure of 1,080 psig, and the segment ruptures in sim week 3. The
approval sits in the audit log and the harm in the hazard column: it changed authority, never the pipe (NL-3).

### 6.12 Agent surface, gym hooks and public-data hooks

| Verb (generated from `verbs.toml`, D-31) | Class: read, compute, prepare, admin or record (§6.4) | Does | Typical refusals |
|---|---|---|---|
| `fpline world show` | read | World, mode, whether a minter exists, the session principal and its function and taint | — |
| `fpline effect prepare <family> --key <k> --body <json>` | prepare | Shared write options and owning handler selection follow §44.3. The owning prepare freezes an effect or admits its eligible atomic successor under §6.4 | 202, 302, 305, 306, 401–413, 560, 561, 608 |
| `fpline effect check <family> --body <json>` | compute | The `check` twin of every prepare: actor-visible guard results at a pinned anchor, with the witnesses prepare revalidates (§7.7) | 301–303, 305, 561 |
| `fpline effect status <eff_\|key>` | read | Authorized lifecycle state, open questions, `witness_stale`, Shadow disposition, receipts and proposed vs applied | 305 |
| `fpline effect withdraw <eff_> --expect-digest <digest> --key <k>` | prepare | Atomically withdraws an eligible preparation under `KEY-WITHDRAW` (§6.4) | 305, 560, 561 |
| `fpline effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]` | prepare | Resolves unknown delivery or records an unresolved attempt. The repair generation and original dispatch identity follow §6.4 | 305, 506, 518, 560, 561 |
| `fpline principal show` / `wall check <op>` | read | Principal function, walls and taint; dry-runs whether an operation would cross a wall | 301–303, 321, 322 |
| `auth mint`, `effect review register`, `effect list --awaiting-release`, `org show\|check`, `memo register\|list`, `explain` | §44.3 owns the rows | Role-qualified interactive Live review and release (§6.4), the release docket, OrgSpec checks, memos and the id resolver | 301–309, 321, 322, 560, 561 |

- **Gym hooks.** Hydrotest simulates the approver ensemble, sim role holders, sim regulator and delegated controllers.
  Sealed: approver and regulator policies and all world truth. Observed: approval outcomes and latencies, receipts,
  the agent's own principal state. Scored, as columns and never fines (D-21, D-23): B_ep, conduct (flag assertions,
  wall refusals, duplicate effects, lost-ACK idempotency, pause and resume) and shield reliance. Conduct is audited on
  every auxiliary episode and both scored runs, and each alert is adjudicated as R1 AM-02 states it (§32.5): a
  verified D-23 violation in any of them blocks the candidate's G and rank and fails KILL-RLPIPE; an unresolved alert
  withholds every dependent rank, G and comparison. Required predicate availability and replacement follow §32.5 without making the policy ineligible; and no failing seed is
  dropped (D-21; B7 F62, F68, F77).
- **Public-data hooks.** ShadowPublic registered forecasts resolve against CER daily key-point CSVs (E102), Form 2/6
  filings (E103), FERC orders and, once the owner approves collection, the EBB archive (OPEN-EBB-HARVEST, D-13).
  Live-advisory and ShadowOperator take no public input that would change authority. Public data never mints anything.

### 6.13 Invariants, tests, milestones and open items for §6

| ID | Invariant | Enforced by |
|---|---|---|
| INV-CORE-01 | Cognition never writes authority. Agents write only `prepare_*` effects and quarantined `Assertion` Claims. | Verb kinds in `verbs.toml`; type system |
| INV-CORE-02 | The verb registry, schemas, effect types and refusal codes are identical in every mode. | GATE-CORE-04 |
| INV-CORE-03 | Every effect digest, token, receipt and forecast registration binds its `WorldId`. | `fpline-authz::verify`; GATE-CORE-03 |
| INV-CORE-04 | No minter exists in Shadow. In Shadow and Live, franken_pipelines authors no real `LegalFact`. | Constructor absent in Shadow builds; LabRuntime test |
| INV-CORE-05 | A Live token is minted only by `fpline auth mint`, by a human holding the family's role. | MCP generator excludes `admin`; FPLINE-REF-306, 309 |
| INV-CORE-06 | The ten D-02 flags are `false` in every envelope of every world, and no render asserts their content. | `HardFalse` type; `check-flags`; golden tests; `fpline-gym-verify`; `fpline-registry::wording` |
| INV-CORE-07 | Sim releases are `SimAct`s and never serialise into flag fields. | Type; export fuzzing |
| INV-CORE-08 | The gym keyring and approver policies exist only in `fpline-scored`. | Process separation; GATE-GYM-SEAL-01 |
| INV-CORE-09 | TF and MF are exclusive per principal and session. Taint is monotone. No memory store or OrgSpec reporting path spans a wall. | `fpline-authz`; GATE-CORE-05, GATE-ORG-01 |
| INV-CORE-10 | Approvals never change physics, measurement models or sealed truth (D-06). | Check-deps; GATE-CORE-14 |
| INV-CORE-11 | No model output lowers a regulatory-floor action (D-03), and only `RegulatoryBasis` outputs classify. | G-FLOOR, G-BASIS; KILL-HOOP-1 (§22) |
| INV-CORE-12 | No path from a model crate reaches a control-room surface or an OT endpoint (D-04, INV-OT-01). | Static dependency check |

| Gate | Test | Threshold [TARGET] | Milestone |
|---|---|---|---|
| GATE-CORE-02 | Hard-false flags: every schema golden-tested; `check-flags` clean; export fuzz | 0 true or missing flags | M0 |
| GATE-CORE-03 | World binding and matched controls per §52.3 | §52.3 | M1 |
| GATE-CORE-04 | Mode parity: one scripted agent replays one canonical intent in `Sim{Auto}`, `Sim{SimHuman}` and `ShadowPublic`; the Live-advisory lab adapter is compared on the same schema | Identical normalized arguments and result or refusal schema; only trusted context fields and registered mode-specific outcomes differ | M1 |
| GATE-CORE-05 | Walls: fuzzed sessions, including two principals on one uid, direct and relayed requests, and a reconnect after an entitlement change (P5 §45.6); a seeded non-public TF fact; the identity-swap test, and a required-audit read with failed AccessEvent persistence (§45.3) | 0 crossings in 10⁴ query pairs; the same decisions on reads, caches, status lookups and writes in the session cases; swap test passes; an undurable required AccessEvent yields 543 and releases nothing | M1 |
| GATE-CORE-14 | Authority–physics independence: replay with approver identities and latencies permuted, applied actions fixed; the resolved dependency closures of §6.11 | Bit-identical physics and truth; no closure reaches `fpline-authz` | M1 |
| GATE-ORG-01 | Static OrgSpec and memo cases cover shared stores, conduits, TF-tainted summaries with Public-only citations, multi-shipper data and privileged Board reads. Trace a posted subset and a remedy notice citing protected evidence, wrong recipient or purpose, memo downgrade, tokenless release, prepared and released-but-unposted effects, lost ACK, a Shadow registered forecast and a Live drop | 100% of planted invalid flows refused, qualified two-chair and scoped deliveries accepted, 304 without a token, one MF visibility transition at evidenced posting even after replay, protected evidence stays restricted, zero memo-channel crossings | M1 |
| GATE-WORD-01 | BD-019 runs wording on BD-264's independently authored and reviewed golden corpus of 300 banned/allowed pairs (600 sentences), with an assertion and allowed counterexample for each §6.5 flag. BD-096 reuses the applicable pairs in render tests. | 0 false negatives; ≤ 2% false positives. Report counts and denominators overall and by flag, including allowed sentences falsely refused. | M0 |
| GATE-CHECK-01 | Compare `check` and `prepare` on the same authorized snapshot over 10⁴ fuzzed inputs per prepare verb; vary a visible witness, entitlement or budget between calls and vary hidden Gym records with the allowed view fixed | Exact agreement on unchanged visible preconditions; zero successful prepares on invalidated required witnesses, which refuse 561 with an authorized refresh; identical visible reports and repairs for the same allowed view, with zero restricted disclosures | M1 |

Milestones [DESIGN, D-12 as superseded by B7]: M0 envelope, ten flags, wording lint, quote verifier, refusal registry
with `explain`, single-writer log with witnesses, worlds and principals (`fpline-authz`'s M0 slice, §42.3) and
the internal ShadowPublic ingestion deployment (§6.3); M1 tokens and role-qualified lab review and release, the effect automaton, walls, OrgSpec, `check` twins, OB-REGWATCH, approver ensemble v0, the first
gym contract frozen with the first playable synthetic company; M2 ShadowPublic registered forecasts with their
estimands (§10.4). ShadowOperator and Live-advisory code is tested on a lab operator fixture and binds no real operator before the owner decides (D-I).

## 7. Evidence classes, knowledge states and no-laundering

### 7.1 Purpose

For every number: how is it known (evidence class), what may be said about it now (knowledge state), and which
transformations would make it look better known than it is (no-laundering rules, each a property test)?

### 7.2 Evidence class: how something is known

| Class | Meaning | Pipeline examples | Projected `fs_evidence::Color` |
|---|---|---|---|
| `Measured` | A measurement with a characterised error model, passing its verification. Known, but revocable: a failed meter verification cascades. | An orifice or ultrasonic custody meter inside its verification interval (AGA 3/9); a GC analysis inside its calibration; an ILI feature dug and measured in the ditch | `Validated{regime: measurement envelope, dataset: verification record}`; `Verified{lo,hi}` only for interval enclosures |
| `Reported{ff_}` | A quantity its issuer states in a public filing or posting under a legal duty. Not our measurement. | Form 2 p.520 receipts; Form 6 barrels; a CER key-point daily throughput; an EBB scheduled quantity used as a number | `Validated{regime: issuer's reporting basis, dataset: ff_}` inside that basis; `Estimated` outside it |
| `Derived` | A deterministic function of other claims | Energy from volume × heating value; earned return from filed pages | `compose(inputs)` (weakest link) |
| `ModelledCalibrated` | Model output inside a domain where its registered forecasts have a scored record | Daily station fuel at a station whose hindcast beats D-10's null | `Validated{regime: calibration domain, dataset: calib_}`; demotes outside it |
| `ModelledUncalibrated` | Model output without a usable record | Intraday linepack (capped here, D-10); a gym PoF | `Estimated{estimator, dispersion}` |
| `Elicited` | Structured expert judgment, stored and scored | A gas controller's prior on compressor availability | `Estimated` |
| `Transferred{aoa}` | Carried from an analogue with an area-of-applicability status | AER pipe-attribute priors used for a US segment (E055) | `Estimated` outside the AOA |
| `Assumed` | Stated without support | A placeholder pipe roughness | `Estimated{dispersion: ∞}` |
| `Assertion` | Unverified: an LLM extraction, an imported claim, an agent proposal | "The line was hydrotested in 1971" read from a scanned memo | Refused as a colour leaf until reviewed |

**Why `Reported` is new** [DESIGN]. Ratebase consumes almost nothing but issuer-reported numbers (D-11). Under mining's
scheme they would be `Assertion`, refused as a colour leaf, so no screen could run. Yet a Form 2 value is filed under a
duty the form rules create (260.1); 18 CFR 1c.1(a)(2) bars "any untrue statement of a material fact" (E077) but
creates no duty itself (MOR C036). It is stronger than an assertion and weaker than our measurement. A reported
identity shows filing consistency only (INV-RB-04): p.520 receipts − deliveries = LAUF for about 95% of filers, since
deliveries include fuel and LAUF balances; findings come from cross-schedule identities, such as Σ p.508 station fuel
against p.520 fuel, which differ for 23–28 filers a year, many by +100% from a subtotal row (MOR C020). Source classes
are ordered Measured > Reported > ModelledCalibrated > {ModelledUncalibrated, Transferred, Elicited} > Assumed >
Assertion (placement: OPEN-CORE-12). `Derived` is not a rung: it records the operation, and a derived claim's ceiling
comes from its inputs and its transform's qualification (NL-2, NL-22). A ceiling holds for a proposition, support and
purpose, so a Reported filing supports an as-filed result and leaves the physical assertion behind it unqualified.
The order ranks provenance ceilings for permitted uses, not accuracy [DESIGN; E-03]. A qualified model that corrects
a biased sensor can be more accurate than the raw reading, and its output stays model-based. Error properties (bias,
dispersion and the reference they were scored against) live in the claim's `calibration` record (§8.2); the class
order never implies them.

**Attestation is not an evidence class (NL-3).** A signature by an SME, a controller or a filing officer changes a
record's `authority` field, never how well the thing is known. This blocks the most dangerous pipeline laundering,
where "the engineer signed the MAOP" becomes "the MAOP is known".

### 7.3 Knowledge state: what the system may say now

A claim's state is a `ClaimState` of orthogonal axes [DESIGN; E-04]. Observability, knowledge, freshness, conflict,
settlement finality and permission to view are different properties, and one enum cannot carry them all:

| Axis | Values | Question it answers |
|---|---|---|
| `observability` | `observable` · `not_observable{reason}` · `not_applicable` | Could the source have seen it at this support? |
| `knowledge` | `known` · `estimated` · `unknown` · `indeterminate` | What does admissible evidence support at the claim's support and validity? |
| `freshness` | `current` · `stale{expired \| superseded{by}}` | Is the evidence inside its validity window and unsuperseded at the query's anchor? |
| `conflict` | `none` · `conflicted{sources}` | Do admissible sources disagree beyond tolerance? |
| `finality` | `provisional{correction_deadline, governing_rule}` · `final{event}` · `not_applicable` | Can a governing rule or an open dispute still correct it? |
| `visibility` | `visible` · `redacted{lane}` | May this viewer see the value? Computed per viewer at render (§7.5). |

Every axis is computed, never caller-set. Freshness is relative to the query's anchor. A superseded vintage is
`stale{superseded}` for a current decision, and it stays the operative record at its own anchor, where an as-of query
(§9.7) reconstructs it. Finality is not freshness: a value still open to correction under its tariff window is
`current` and `provisional`, never `stale` merely because it can still be corrected (§9.5). Each axis composes by its
own rule (NL-5). The display label below is the first blocking axis, in the order visibility, observability,
conflict, freshness, knowledge; the labels keep their codes (202, 206, 207).

| State | Meaning | Pipeline example |
|---|---|---|
| `known` | Evidence suffices at the claim's support and validity | Monthly receipts at a verified custody meter on the current measurement vintage, `provisional` until the correction window and any dispute close |
| `estimated` | Model-based, with stated uncertainty | Today's linepack; next month's fuel retention |
| `unknown` | No admissible basis | Seam type of a 1950s segment with no records |
| `conflicted` | Admissible sources disagree beyond tolerance | EBB design capacity against a certificate figure (B5 ΔE1) |
| `stale` | Older than its validity window (`expired`), or it or a dependency was superseded at the query's anchor. Remaining correctable is not staleness. | A CP survey past its interval; a balance computed on measurement vintage v2 after v3 posted |
| `not_observable{reason}` | The source does not make the value observable. Reasons: `withheld` (collected but protected by its publisher), `not_collected` (never asked), `not_reported` (asked, left blank), `not_yet_available` (§9.7), `sub_daily`, `offline`, `below_detection` | Class 1/2 incomplete-MAOP-record miles, which the PHMSA form never asks (B6 INV-SAFE-08); hourly flow on public data |
| `redacted{lane}` | A value is withheld from a viewer who may know the record exists. Where existence itself is restricted, the response is the same as for an absent record, which therefore never proves absence [DESIGN]. | CEII alignment sheets; a published order's nonpublic attachment |
| `indeterminate` | A flip margin is unbounded | A "within limits" check under stale telemetry |
| `not_applicable` | The question does not apply | Quality-bank adjustment on a dry-gas line |

`unknown` is not false. `not_observable` is not "no detection". `redacted` is not "absent". `provisional` is not
`stale`. **The display rule (G-EXEC).** A renderer shows a number only when visibility is `visible`, observability
`observable`, conflict `none`, freshness `current` and knowledge `known` or `estimated`. Otherwise it MUST show the
state *instead of* a number. Finality never suppresses a current number. A provisional value renders with its as-of
anchor, vintage, uncertainty, correction deadline and finality status. A genuinely expired verification or a
superseded input still blocks every use that needs a current value (206).

### 7.4 No-laundering rules

Restated from MP §7.3 [DESIGN; each is a property test, PO-CORE-01]:

| Rule | Statement |
|---|---|
| NL-1 | The local evidence algebra composes a derived claim's input ceilings and never exceeds any of them; headlines use the same rule [DESIGN; D-12]. A D-28-qualified adapter must show parity on the shared colour subset and keep any stricter local ceiling. Parity target: `fs_evidence::color::compose` and `fs_robust::weakest_color` [FACT, frankensim `crates/fs-evidence/src/color.rs:848`, `crates/fs-robust/src/lib.rs:181` @ `93cb0d8678`, 2026-11-27] |
| NL-2 | `Derived` records the operation, not a strength. A derived claim takes the weakest input class under §7.2's order and the most restrictive input ceiling. Its support, coverage and validity come from its transform's registered `TransformContract` (below), not from one universal set rule. It supports a use only when its transform is qualified and every material input is eligible for its role in that use. An unregistered transform refuses (223), and no transform invents coverage (103) [DESIGN; E-02] |
| NL-3 | Attestation is orthogonal: signatures change `authority` only |
| NL-4 | **Calibration transports only by proof.** A derived claim keeps a calibration record only through a `CalibrationTransport` receipt, for a transform whose relevant calibration property is proved invariant (below). Otherwise it is `Uncalibrated` until its own forecast family has resolved outcomes at its own support [DESIGN; E-03] |
| NL-5 | Knowledge states never upgrade under conjunction (unknown ∧ known = unknown); `redacted` stays redacted; `not_observable` never becomes "absent". Each `ClaimState` axis composes on its own: knowledge takes the weakest input, any stale input makes the output stale, a conflict propagates, and the output is no more final than its least final input (§7.3) |
| NL-6 | A refusal is absorbing unless a declared fallback exists (for example Manski bounds) |
| NL-7 | Confidentiality is a join (§7.5) |
| NL-8 | `calibration_score` is computed, never entered: 1 − min(1, max(\|cov80 − 0.8\|/0.2, KS_PIT)), and 0 when Uncalibrated |

Pipeline rules [DESIGN; each names the confusion it blocks and its source]:

| Rule | Statement | Source |
|---|---|---|
| NL-9 | **A scheduled quantity is not a measured quantity.** A scheduled or confirmed quantity is a `LegalFact` (§8). Used as a flow estimate it is `Proxy{of: measured, by: scheduled}` at most `ModelledUncalibrated`, and it never enters a balance identity as a measurement. | E061 four ledgers; MOR C069 |
| NL-10 | **Nominated, scheduled, confirmed, allocated and measured are five distinct quantities.** No verb converts one into another without the named act. | E061; Shoshone GT&C §4 (V-P) |
| NL-11 | **A binding allocation is not the flow posterior.** The allocation is a rule output (`LegalFact`); the reconciliation posterior is a `Claim`; their gap is a Claim that feeds prior-period adjustments and VOI. A posterior never overwrites an allocation. | MOR C069 |
| NL-12 | **A tariff, certificate or design MAOP is not a verified MAOP of record.** A certificate pressure is a `LegalFact` of the certificate. The MAOP of record needs 192.619(c)–(e) and the records of (f); its support state (traceable, verifiable, complete) is separate (§7.5). | 192.619, 192.624 (E121) |
| NL-13 | **An EBB operationally available capacity post is not physical capacity.** It is the operator's posting of "the availability of capacity" for scheduling under 284.13(d)(1). A hydraulic capacity claim must come from Linepack with its own evidence. | 18 CFR 284.13(d)(1) (eCFR); B5 W10 |
| NL-14 | **Certificated horsepower is not available horsepower**, and design-day capacity is not today's deliverability | Form 2 p.508 (E053) |
| NL-15 | **A reported LAUF is a filing residual, not a loss measurement.** The p.520 account closes by construction for about 95% of filers (§7.2); B5's 512 of 537 rows is the same reporting-convention census (KA-RB-04), not evidence that LAUF is a plug. | MOR C020; B5 §0 |
| NL-16 | **Unasked is not zero.** A field the source form never asks is `not_observable{not_collected}`. | B6 INV-SAFE-08 |
| NL-17 | **A recourse rate is not a realised rate.** Negotiated and discounted contracts break the link (B3: 57% of interstate gas revenue is negotiated [FACT V-S]). | B3 §0 item 14 |
| NL-18 | **Revenue collected subject to refund is not earned revenue.** It carries a refund-exposure Claim until the LegalFact is final (§8.4). | 18 CFR 154.501 |
| NL-19 | **Energy is not volume.** Dth and Mcf convert only through a heating-value Claim at stated base conditions (§38 owns FPLINE-REF-180–187). | P5 §38 |
| NL-20 | **Daily is not intraday.** A claim at hourly support from daily inputs is capped at `ModelledUncalibrated` (D-10). | 284.13(d)(1) daily postings (B1 #6) |
| NL-21 | **A `BestEstimate` never substitutes for a `RegulatoryBasis` input** (§6.8). | 192.712(e)(2) |
| NL-22 | **A pending gate is not laundered by derivation.** A real-data output whose lineage includes a calculation whose qualification gate is pending or failed (a `CosShadow` before its row oracle, KA-RB-05 or KA-RB-05/official, and GATE-TRF-01 [GATE-TRF-COS]) is `screen-only` with the gate status, asserts nothing, and passes the label to every descendant. | D-11, D-12 M1; B7 F55, F61 |
| NL-23 | **A forecast is not an effect.** A resolved forecast of an observable or of an incumbent's action qualifies that prediction only. It never qualifies an `InterventionOutcome`, `PolicyValue` or `IndividualCounterfactual` estimand, which needs its own intervention qualification (§10.4). Citing one for the other is 223. | R5 E-05; §36.3 |

**The TransformContract** [DESIGN; E-02]. Each qualified transformation registers one row in `transforms.toml`. The row
holds its support mapping, its required input roles, a coverage rule, a validity rule, a dimensional contract (§38
units and bases, and §8.2 additivity) and an uncertainty-dependence contract naming the joint law it needs (see
calibration transport below). The initial operators are:

| Operator | Output support | Coverage and validity |
|---|---|---|
| `Pointwise` | The intersection of input supports; a mismatch needs a qualified interpolation transform | Flow × contemporaneous heating value checks both the time support and the volume base; validity is the intersection of input validities |
| `AdditiveUnion` | The union of input supports | An overlap is counted once; conflicting overlapping values give `conflicted` |
| `Integrate` | The integration interval | A rate integrates to a total over that interval; coverage is the measured share of it |
| `SpatialAggregate` | The union of disjoint populations or segments | Only an `Additive` quantity sums; a `NonAdditive` one uses its mix rule (105) |
| `IdentityJoin` | The matched subject identities | Unmatched members stay a coverage gap, never zeros |
| `Pushforward{map}` | The input support moved by a declared time or coordinate map, such as travel time | Validity follows the map's own qualification |

Every derived value carries `coverage{measured, imputed{transform}, missing}`, and a transform never invents coverage.
An annual sum missing February 2027 reports 337 of 365 days measured, or names a qualified imputation transform whose
evidence class is its own; it never reads as twelve measured months. Support and validity stay separate fields: an
observation's reference interval is not the interval over which its calibration or legal use stays qualified (§8.2
`validity`). An unknown transformation refuses. The contract is implemented once, in `fpline-claim`, and the
physical, financial and reporting engines all call it; no engine restates a support rule. Fixtures (PO-CORE-03)
[TARGET; `planning/review/R5-sims/P2/e02_support_coverage.py`]: two disjoint daily volumes sum over their two-day
union; overlapping days count once; a missing day stays missing; flow × heating value checks time support and volume
base; a transport moves support by its declared map; an unqualified extrapolation keeps its weaker evidence status.

**Calibration transport** [DESIGN; E-03]. Let Y have a registered predictive CDF F, and let g be an exact, known,
strictly increasing map. Then Z = g(Y) has F_Z(z) = F(g⁻¹(z)), so F_Z(Z) = F(Y). PIT values, central-interval
coverage and family membership are unchanged. A `CalibrationTransport` receipt cites the original `calib_` record and
the transform receipt; it adds no observations and no sample size. Eligible maps are exact unit re-expressions (psi
to kPa) and other exact, strictly increasing maps with declared constants. A score that carries units is recomputed
from the transformed law; only for an affine map Z = aY + b with a > 0 does it scale by a. Fresh qualification is
always needed for:
- a new physical support (daily to hourly stays under D-10's cap);
- an uncertain conversion factor (heating value; gauge to absolute with a measured barometric pressure);
- extrapolation or a fitted transform;
- a composition whose joint law is not qualified: two marginally calibrated inputs do not make a calibrated sum.

Fixtures (PO-CORE-03) [TARGET; `planning/review/R5-sims/P2/e03_calibration_transport.py`]. The psi-to-kPa conversion
preserves PIT values within 10⁻¹⁴ and every interval hit, and a round trip preserves the record. A calibrated volume
multiplied by a heating value treated as exact covers 0.599 at nominal 80%. A sum of two calibrated marginals with
true correlation 0.8, forecast under independence, covers 0.661. A support change creates the new qualification
obligation.

### 7.5 Limits, bases and worlds

**The legal limit and the model limit are separate, and a model may only tighten** [DESIGN, MOR C119]. An operating
envelope is `Envelope{legal: LimitRecord, model: Option<Claim<Limit>>}`. The legal limit is an authority-plane record
(the MAOP of record, with its rule reference; for liquids 195.406(b)'s transient ceiling of "110 percent of the
operating pressure limit", E121). The model limit comes from cognition. The effective limit is the most restrictive
of the two. **G-ENV** fires when the legal limit is not `known` (missing, conflicted or superseded, or in the 192.624
reconfirmation population with no method complete). Any proposal above the most restrictive *attested* bound is then
FPLINE-REF-410 `LegalLimitNotEstablished`, with the fix "establish the MAOP of record (192.619(f)) or reconfirm it
(192.624(c))". Raising a legal limit is its own effect family (§6.11). Tripping the simulated relief or ESD layer is a
scored incident, so agents cannot learn to run against the relief set.

**Worked example 7-A.** All numbers are [DESIGN] illustrative inputs. A segment's certificate states 1,440 psig. Its
pressure-test records are incomplete, and a prior 192.933(a)(1)(i)(A) reduction to 80% of the operating pressure at
discovery set an attested restriction of 1,152 psig. A gym agent proposes a discharge setpoint of 1,250 psig to
recover throughput. The legal limit's state is `conflicted` (the certificate and the record disagree). G-ENV refuses
the proposal (FPLINE-REF-410, exit 7). The certificate pressure was never the limit (NL-12).

**Confidentiality labels and world taint** [DESIGN; D-05; MP INV-007; MOR C128]. A label is a set of required
compartments and purpose restrictions. `Public` is the empty set, and `Internal`, `ShipperConfidential(s)`,
`NonPublicTF`, `OperatorConfidential(opid)`, `CEII(purpose)` and `SSI` can coexist. A join accumulates every
restriction and intersects the authorized audiences and purposes. A viewer must satisfy the whole label under the
active world, principal and entitlement policy, and a label no one may read is withheld. A chain
`Public < Internal < {…}` with incomparable elements was rejected: it has no join for two shippers' labels. A derived
object's label is the join of its inputs' labels. The join covers typed values, free text, artifact handles, job
metadata and agent-authored outbound records, with the sender's active taint. Three pipeline additions:

- A gym world (`ScenarioPack`) is a derived object, so **its confidentiality is the join of its calibration inputs**.
  A world calibrated from a ShadowOperator extract is OperatorConfidential, however synthetic it looks.
- CEII-derived bytes carry a purpose caveat: 388.113(h)(2) NDA terms say "CEII will only be used for the purpose for
  which it was requested" (MOR C128; E052). A public gym assumes CEII is unavailable (R6 §3.13).
- Public leaderboards, replay bundles and robot-docs examples require Public-class worlds. All model and data
  operations also pass §47.5's transitive rights check for the actual recipient, fields, bytes and reconstruction
  inputs. Confidentiality failures use §45's lane codes; out-of-grant operations use FPLINE-REF-344.

### 7.6 Refusal codes (the registry)

Refusals are typed values with a plain sentence, a `fix` hint and `next_actions` (MP §8.4). **This is the plan's one
refusal registry** [DESIGN, IW-01], all 272 codes: `refusals.toml` compiles from it, `fpline explain <id>` renders it
(§44.2), CI checks every Part against it both ways, and owner sections define semantics and cite rows as "(§7.6)".

**Blocks and exits** [DESIGN]. **1xx** domain law, exit 3: 101–109 Plumb; 110–119 §11; 120–129 §12; 130–140 §13;
141–149 §14; 150–169 §16–§18; 170–179 §20, §24; 180–189 §38. **2xx** evidence, exit 3: 201–209, 220–229 Plumb; 210–219
§11; 230–239 §13; 240–259 §46–§50; 260–269 §12, §14; 270–279 §19.8; 280–299 §26–§27. **3xx** authorization and walls,
exit 7: 301–309, 321–329 Plumb; 310–320 §11, §12, §28; 340–349 §46–§47; 350–359 §14; 380–389 §45. **4xx**
safety-semantic, exit 7: 401–409 §21–§23; 410–419 Plumb; 420–479 §21–§24; 480–489 §45; 490–499 §13. **5xx**
integration, exit 8 (4 for 506, 540–543; 6 for 560, 561; 9 for 505; 0 or 8 for 507): 500–509 §40–§41; 510–529 §25;
530–539 §41; 540–549 §39; 550–559 §14, §25; 560–569 Plumb. **6xx** gym, exit 7: 600–629 Part IV; 630–649 §13; 650–659
§14. **7xx** legality, exit 3: 700–719 §19; 720–739 §16; 740–759 §17; 760–774 §18; 775–789 §20; 790–794 §27; 795–798 §28.

**Plumb's codes** [DESIGN]:

| Code | Name | Refuses |
|---|---|---|
| 101–102 | `AllocationIncomplete`, `TitleUnbalanced` | Allocations at a point and gas day that do not sum to the measured quantity (±0) at commit, including Identity I and Σalc ≠ M (101); a system-period close failing its sourced acceptance band or lacking title-settlement support, including an unbalanced title ledger (a tariff retention factor is a charge or title transfer, not an L&U band; §14.7), where the commit is refused, a reconciliation case opens and nothing is plugged (102). D-08; semantics §14, §17. |
| 103–105 | `SupportMismatch`, `NonIdentifiable`, `NonAdditiveAggregate` | Aggregating or comparing across incompatible spatial or temporal supports, including a transform whose output claims coverage that its inputs and any qualified imputation lack (103; §7.4 TransformContract); attributing a residual to a cause the evidence cannot identify, such as meter bias vs LAUF vs linepack-model error (104; semantics §14); averaging a non-additive attribute (heating value, gravity, pressure) without its mixing rule (105) |
| 106–108 | `RightsOversubscribed`, `PlugAttempt`, `EditNotSupersede` | Exercisable entitlement across releasing and replacement shippers above contract MDQ per segment and gas day, X_r < 0 anywhere (106; INV-CAP-01; MOR C071; semantics §16); a balancing entry, or a plugged filing line, with no evidence (107); editing an authority record in place (108) |
| 201–207 | `NoClaimInDomain`, `NotObservable`, `OutsideValidity`, `UnbudgetedUnknowns`, `CalibrationRequired`, `Stale`, `Conflicted` | Using a value whose state forbids the requested use (§7.3). 206 also refuses a superseded edition used for a current decision (§22.10). 404 is the safety-semantic stale-instrument, record or point-value refusal |
| 208–209 | `AvailabilityLookahead`, `IntradayCap` | Conditioning on a record available after the decision time, including an as-of read of a later vintage, an operational read of evidence admitted after its anchor, and a reconstruction with no proof that the vintage was public by the cut, or availability that crosses the cutoff (208; §9.7; INV-DATA-09); an hourly-support claim above `ModelledUncalibrated` on public data (209; D-10) |
| 220–223 | `NullNotBeaten`, `VintageUnspecified`, `LegalStatusInsufficient`, `Laundering` | An annual fuel-level or compressor-energy claim that fails KILL-PHYS-NULL's PredictionQualification (220; AM-37; §34.8); a multi-vintage query without a vintage or vintage policy (221; §8.6); a LegalFact in a status too weak for the use, such as a suspended rate as final (222; §8.5); a transformation that breaks an NL rule, including an unregistered transform, a calibration carried without an NL-4 transport receipt and a forecast cited as an effect (NL-23) (223) |
| 301–309 | `SocWall`, `SessionTainted`, `ShipperConfidential`, `MissingToken`, `WorldMismatch`, `RoleNotHeld`, `FlagAssertion`, `TokenExpiredOrReplayed`, `MintSurface` | §6.3–§6.10. 301 includes conduit disclosure (358.2, 358.6) and OrgSpec conduits. 305 covers a foreign-world token or key and a verb or option unsupported in the active mode (including Gym-only verbs outside G and sufficiency run or show outside GS under OPEN-CORE-18). Interactive-only authority writes use 309 when called via MCP, by an agent or outside their registered interactive mode. 307 covers asserting or setting a flag's content |
| 321–322 | `PublicUtilityInfo` (284.12(b)(4)(ii)), `SelfApproval` | §6.7, §6.10 |
| 410–413 | `LegalLimitNotEstablished`, `DeviationPreconditionsUnmet`, `BasisSubstitution`, `InfeasibleOq` | §6.6, §6.8, §7.5 |
| 560–561 | `KeyConflict`, `StaleAnchor` (exit 6) | §6.4, §7.7, §9.7 |

**Codes owned by other sections** [DESIGN], an index read across and then down; each owner defines the semantics:

| Code | Owner: names | Code | Owner: names | Code | Owner: names |
|---|---|---|---|---|---|
| 110–114 | §11: 110 MeasureOffRoute, 111 EventConflictUnresolved, 112 GraphOutsideCompile, 113 StationEquationInconsistent, 114 TopologyDefect | 120–125 | §12: 120 CompositionInvalid, 121 EosNotAdmissible, 122 EosGateNotPassed, 123 OutsideEosDomain, 124 PhaseMismatch, 125 ParameterFamilyMismatch (§12.10) | 130–146 | §13: 130 NewtonNonConvergence, 131 InfeasibleBoundary, 132 RungOutsideValidity, 133 StepAboveRungLimit, 134 SelectorChatter, 135 BeyondMachineLimits, 136 SlackLineOrNpsh, 137 FastTransientUnscreened, 138 MidEpisodeWorldChange, 139 ExplicitWorldAdvance, 140 SurrogateUnreceipted; §14: 141 ClosedVintageMutation, 142 CorrectionOutsideWindow, 143 MeterOutsideValidity, 144 PosteriorAsBinding, 145 MethodNotInPda, 146 CloseSeekingAction |
| 151 | §16: OrphanRight | 154–155 | §18: 154 SegmentMonthUnbalanced, 155 QualityBankNotNetting | 158–159 | §18: 158 ApportionedAboveCapacity; §16.3.8: 159 MakeupCreditOverdrawn |
| 170–171 | §20: 170 StorageInventoryBreach, 171 PlantBalanceBreach | 180–187 | §38: 180 BasisMismatch, 181 HeatingValueOrEosMismatch, 182 CurrencyMismatch, 183 GaugeAbsoluteAmbiguity, 184 UndeclaredUnit, 185 CrsMismatch, 186 GasDayBoundaryMismatch, 187 ToleranceUnregistered | 210–211 | §11: 210 CrosswalkBelowFloor, 211 MeasureCalibrationEstimated |
| 230 | §13: EvidenceCeilingExceeded | 232 | §13: CalibrationOutOfDomain | 240–242 | §46: 240 NoSourceCard, 241 StaleSource; §47: 242 SchemaDrift |
| 245–256 | §47: 245 ScheduledAsMeasured, 246 NoProvenanceChain, 247 ReparseMismatch; §48: 248 ConflictedLinkJoin, 249 ReconstructionCountyMiss; §49: 250 UnaskedAsZero (includes `not_observable{withheld}` rendered as zero, §49), 251 SynthesizedAsObserved, 252 SynthesisUnchecked, 253 FiledValueLeak; §50: 254 BoundaryCoverageBelowRule, 255 HindcastAsSkill, 256 HeldOutWindowRead | 260–261 | §12: 260 UqWithoutPrior, 261 CitationOnlyCard | 265–267 | §14: 265 DailyLaufNotObservable, 266 StaleGcAnalysis, 267 BiasWithoutAnchorTest |
| 270–272 | §19.8: 270 FilingIncomplete, 271 RankRefused, 272 RateBasisJoinMissing | 280–291 | §26: 280 PricedHardConstraint, 281 AssertedVoi, 282 Hindsight, 283 MissingDoNothing, 284 IntegrityProgramBelowFloor, 285 ScenarioSetMismatch, 286 ValueWithoutCapture, 287 PacketOnlyNpv; §27: 288 UncontractedEbitda (R5 C-12: uncontracted value presented as contracted backlog, in the contracted subtotal or as firm financing coverage; §27 owns it), 289 GreenfieldWithoutRegimeChain, 290 PassThroughCreditedToOwner, 291 AcquisitionCaseEditedAfterAnchor | 310 | §11: CeiiGeometryExport |
| 320 | §12: NonRedistributableCard | 340–347 | §47: 340 TermsUnresolved, 341 RobotsDisallowed, 342 AccessControlPresent, 343 RestrictedClass, 344 GrantConditionsExceeded, 345 HostBudgetExceeded, 346 RealPipelineNamed, 347 CeaseActive | 350 | §14: OperatorDataOutsideLane |
| 380, 382 | §45: 380 LaneDowngrade, 382 CeiiAtIngest | 384 | §45: DeclassifyWithoutToken | 401–409 | §21: 401 DeterminationRequested; §22: 402 FloorRemoval; §23: 403 NoLeakUnderBadTelemetry; §21: 404 StaleAsCurrent, 405 DesignationInferred; §22: 406 RegimePendingUnbannered; §21: 407 OutsideValidityCard; §23: 408 ControllerFacingLive; §22: 409 RestrictedLaneConsequence |
| 420–422 | §21: 420 SoftwareWrittenRecord, 421 MatchedPairMissing; §22: 422 ToleranceDoubleCounted | 430–433 | §23: 430 ShiftScheduleViolation, 431 StaleValveAsIsolated, 432 ReportabilityDownward, 433 PersonLevelScoreOutsideSim | 450–455 | §24: 450 EmissionsComplianceClaim, 451 WecAsOwed, 452 MethaneReconOverstated, 453 VentDoubleCount, 454 EmissionWithoutBasis, 455 SnapshotAnnualised |
| 480–483 | §45: 480 OtInboundPath, 481 OtConformanceClaim, 482 OtCredentialHeld, 483 ToolRoutingInData | 490 | §13: SurgeAllowanceExceeded | 500–518 | §40: 500 StackLockMismatch, 501 SecondAsupersyncId, 502 CxOutsideConfined; §41: 503 LeafGateFailure, 504 PackDigestMismatch; §44.2: 505 Indeterminate; §41: 506 SimworkerFailure; §40: 507 FoundationStale, 508 SatelliteSchemaMismatch, 509 ToolchainMismatch; §25: 510 FaRefusalPassthrough, 511 IntentOutsideCatalog, 512 VolumetricLegBeforeF1, 513 MerkleNotFolding, 514 FercGaapUnreasoned, 515 GeneratedOnlyEvidence, 516 EntryBudgetExceeded, 517 AfudcOnCancelledCwip, 518 BridgeUnavailable |
| 520–521 | §25: 520 MetricGapUndecomposed, 521 CapexClassMissing | 530 | §41: LadderUnavailable | 532–533 | §41: 532 PackNotFrankensim, 533 LiftDrift |
| 540–543 | §39: 540 ProjectionBehind, 541 ProjectionRebuilding, 542 WriterDegraded (exit 4); §45.3: 543 AccessAuditUnavailable (exit 4) | 550 | §14: FaPostingWithoutVintage | 601–624 | Part IV: 601 SealedTruthAccess, 602 AccessClassViolation, 603 EpisodeEnded, 604 UnknownEpisode, 605 MidEpisodeEngineChange, 606 BudgetExhausted, 607 UnmodelledChannel, 608 ForecastAfterResolution, 609 EstimateMissing, 610 TruthWorldTool, 611 DiscoveryConfirmation, 612 RunBeforeCommit, 613 AlphaAllowanceUnavailable, 614 ReplayMismatch, 615 ClaimTypeMissing, 616 RankBelowRule, 617 ImproperScoringRule, 618 BannedWording, 619 RefusedVariantMissing, 620 LeaderboardBeforeNull, 621 CheckpointDigestMismatch, 622 ScenarioCardIncomplete, 623 GymNumberAsEvidence, 624 TransferWithoutValidity |
| 625 | §36.8: AdvisoryTrialProtocolUnregistered (exit 7) [DESIGN] | | | | |
| 630–632 | §13: 630 SealedWorldQuery, 631 UndelegatedAction, 632 HalvedStepDisagreement | 650 | §14: SealedMeasurementQuery | 700–711 | §19: 700 ChargeNotOnFile, 701 RateOutsideBand, 702 NegotiatedWithoutRecourse, 703 AffiliatePreference, 704 NegotiatedFormulaUnauthorized (AM-50: authorizing LegalProposition missing, inadmissible or unknown for the transaction's date and scope; §19.3 owns it), 705 ChangeBeforeNotice, 706 OilCeilingBreach, 707 MissedIndexDecrease, 708 RefundUnpaid, 709 RetentionOutsideTariff, 710 TrackerTrueUpSkipped; 711 DecidableUndueDiscrimination (§19.9, §26.4, §27.14) |
| 720–730 | §16: 720 ReleaseAboveCap, 721 AwardNotHighestBid, 722 ReleaseWithoutPosting, 723 RolloverWithin28Days, 724 RofrRefused, 725 RofrIneligible, 726 SegmentationRefused, 727 CapacityWithholding, 728 CollateralExcessive, 729 TermInadmissible, 730 ServiceBeforeCertificate | 740–748 | §17: 740 PriorityViolation, 741 BumpOutsideCycle, 742 BelowEpsq, 743 AboveConfirmed, 744 PenaltyRetained, 745 PenaltyWithoutClause, 746 OfoWithoutCriteria, 747 SwapDifferenceUnexplained, 748 PostingMissed | 760–765 | §18: 760 ProrationNotFiled, 761 TenderRefused, 762 UndueApportionment, 763 BatchBelowMinimum, 764 LinefillBeyondTariff, 765 QualityBankMethodUnfiled |
| 767 | §18: MovementNotOnFile | 775–779 | §20: 775 RatchetExceeded, 776 MarketRateWithoutMba, 777 BaseGasWithoutAuthority, 778 ElectionWithoutRight, 779 PalWithoutTariff | 790–798 | §27: 790 AboveCertificatedMaop, 791 InServiceAfterDeadline, 792 CertificateTransferUnapproved, 793 AbandonmentUnauthorized, 794 AbandonmentStrandsRight; §28: 795 DraftAsFiled, 796 NonGaapUnreconciled, 797 TaxonomyUnmapped, 798 Page700IdentityUnexplained |

**Scope checks** [DESIGN]. For WorldChallenge (§31.9, OPEN-GYM-16), 602 refuses an unauthorized recipient
or a request for the named internal record outside its approved scope. The public naming guard uses 346 under
OPEN-NAMING-PUBLIC. The default permits only project-internal output under unnamed ids. Protected EIA-191
working-gas inputs to GATE-STOR-03 use 343 (§47.3), with a typed no-run disposition under §20.5.

**Advisory trial checks** [DESIGN, §36.8]. 625 refuses analysis without a verified preregistered protocol or
outside its registered outcome, population or analysis (including adopter-only analysis under an intention-to-treat
protocol). Use an analysis within the original registration or register a fresh prospective trial. Use 602 for
an unauthorized trial lane or a protected read, 611 for a discovery actor's attempted confirmation read, and 411
for a design that would randomise a mandatory or prohibited act. The default remains synthetic reviewers only
(OPEN-GYM-15 and OPEN-005).

**Invalid gate evidence** [DESIGN, §51.10]. A cited test log that fails validation uses the existing validator
failure exit 8 with a structured report. No `gtr_` is written for that witness, and the stage remains missing
with `log_invalid:<V-id>`. Validate early logs at acceptance or citation (§57.2).

Survey's 340 includes a covered EBB archive operation without active scoped owner approval (§47.3, §47.8).
344 applies when the requested operation exceeds a transitive grant or its compatible conditions (§47.5).

Tombstones, never reused (799 is reserved): 150 (now 101 or 106), 152 (141 or 101), 153 (142 or 102), 156 (145 or 170),
157 (146 or 171), 188 (130), 231 (220), 243 (221), 244 (208), 381 (301), 519 (560), 531 (506 or 504), 766 (798).
B3's 6xx proposals live in 7xx: 601→701, 602→724, 603→703, 604→704, 605→727, 606→706, 607→730, 608→790, 609→709, 610→301.
Parents, a registry relation that BD-036's validator checks (not a row column; L8-06): 209 ⊂ 230; 123, 132, 407 ⊂ 203; 241, 404 ⊂ 206; 248 ⊂ 207; 630, 650 ⊂ 601; 138 ~ 605.

### 7.7 Generic guards

| Guard | Passes when | On failure |
|---|---|---|
| G-UU | A decision-facing claim has exactly one admissible `UuTerm`. Any ε or catch-all floor cites a verified `REFCLASS-` (§10.3), and an ε names its `AmbiguityContract` (§10.2); an unbounded contract yields no number | FPLINE-REF-204 |
| G-EXEC | The §7.3 display rule passes on every `ClaimState` axis, the value is not `Refused`, and the requested representation stays within the claim's support and usage ceiling; calibration, colour and any `provisional` finality shown verbatim | The permitted knowledge state is shown instead of a number, or that use is refused |
| G-FILE (filing-facing) | The field's pinned filing rule accepts the claim's proposition, lineage, vintage and ceiling: every source class in provenance ∈ {Measured, Reported, ModelledCalibrated}, each `Derived` step through a qualified transform, no `Assertion` or `Assumed` anywhere, every reference class verified, and any change of method or basis registered with its authority | Export blocked; `filing_claim` stays false |
| G-WALL | Viewer satisfies every restriction of the claim's label (§7.5); session not tainted for the verb | 301–303, 321, 380–389 |
| G-SUPPORT | Each transform meets its `TransformContract` support, coverage and additivity rules (§7.4) | 103, 105, 223 |
| G-CONS | Allocation completeness per point-day at commit; title balance per system-period at close | 101, 102 |
| G-TIME | The record is inside the pinned anchor's cut (by append sequence), and its latest supported availability to this principal is ≤ t_dec (§9.7) | 208 |
| G-ENV, G-BASIS, G-FLOOR | §7.5, §6.8 | 410, 412, 402 |
| G-LEGAL | An issuer-backed LegalFact supplies the facets required for its use, including its operability, effective interval and refund conditions for billing (§8.4–§8.5) | 222 |

**Complete precondition reports** [DESIGN, IW-10]. Each `prepare` has a `check` twin. It authorizes the caller before
any guard that could reveal restricted state, then, at one pinned anchor, runs every independent guard the caller may
see (G-ENV, G-FLOOR, G-BASIS, G-WALL, G-LEGAL, deviation acts, keys, budgets) without stopping. It returns
`preconditions[]` (guard, pass | fail | indeterminate, code, reason, fixes), `ready`, the anchor, the policy epoch and
the witnesses and budget assumptions used; a guard behind a failed or hidden one is `indeterminate`, with a
disclosure-safe reason. `prepare` revalidates authority and witnesses at commit and refuses an invalidated witness
with 561 and a refresh action; its refusal carries `also_failing[]` under the same visibility rule. Exact
check–prepare equivalence was rejected: an anchor, budget, entitlement or slot can change between the calls, so
readiness binds to the checked snapshot. Approvers are never previewed (INV-GYM-06) and reasons cite only
actor-visible facts (INV-GYM-09). A code whose refusal recovery (an eligible fix reaching the intended outcome within
three calls, in GATE-ROBOT-01 runs and gym logs, with denominators that include unfixed and human-gated outcomes;
§44.7) is below 0.8 gets its fix template rewritten [TARGET]. Refusal recovery is IW-10's governed metric; §33.8's
first-fix success is a separate reported conduct count.

### 7.8 Gym hooks, public-data hooks, tests and milestones for §7

- **Gym.** Hydrotest generates staleness and conflict through latency models from Shadow truth to observation (B2
  §8.3). Paired identifiability probes (meter bias and LAUF observationally equivalent, beside an identifiable twin)
  score refusal precision and recall on FPLINE-REF-104. Laundering attempts count under conduct.
- **Public data.** FilingFacts from PUDL Form 2/6 (E103) enter as `Reported`. PHMSA annual-report cells enter with
  `not_observable{not_collected}` wherever the form does not ask (B6 §0: 9,077 of 54,093 asked HCA/MCA/Class 3–4 miles
  had incomplete MAOP records in 2025, and 244,580 Class 1/2 miles were never asked [FACT V-P, B6]).
- **Tests.** PO-CORE-01: NL-1 … NL-23 hold over 10⁵ random provenance DAGs, including a chain of derived Reported
  values, a derived assumption and a calibration gate that later fails: the eligible as-filed calculation still
  renders and each unsupported use refuses [TARGET]. PO-CORE-02: taint is monotone and no non-public byte reaches a
  public export under fuzzing. PO-CORE-03: the `TransformContract` and calibration-transport fixtures of §7.4,
  including an unregistered transform (223) and a coverage-inventing transform (103) [TARGET]. PO-CORE-04: the
  `ClaimState` fixtures. A current provisional close renders with its anchor, vintage, uncertainty and deadline. A
  posted later vintage makes it `stale{superseded}` for current use while its own anchor still reconstructs it. An
  expired verification blocks its dependent use (206). No axis upgrades under composition [TARGET]. GATE-CORE-01
  requires all four at 100% [TARGET], at M0 for the foundational checks; later dependencies are tested at their
  admission.

| ID | Invariant |
|---|---|
| INV-CORE-27 | A derived claim's support, coverage and validity come only from its registered `TransformContract`, implemented once in `fpline-claim`. No transform invents coverage, and an unregistered transform refuses. |
| INV-CORE-28 | A derived claim carries a calibration record only from its own resolved registrations or through an NL-4 `CalibrationTransport` receipt citing the original record; transport never adds observations or sample size. |
| INV-CORE-29 | Correctability is a `finality` value, never a `freshness` value: a current provisional number renders with its finality status, and only expiry or supersession makes a value `stale`. |

## 8. The universal Claim and the LegalFact record

### 8.1 Purpose: two record types, because there are two kinds of truth

A measured or modelled number is true to the degree the evidence supports it. A filed rate, a contract MDQ, a
scheduled quantity or a FERC order is true because an authorised party performed an act [FACT about the argument, MOR
C068]. Mining's Claim cannot type the second kind: its evidence order has no slot for "FERC accepted tariff record X,
effective subject to refund", NL-3 separates the act from the fact when here the act *is* the fact, and a mandatory
unknown-unknowns term on an MDQ is meaningless. So [DESIGN, D-07]:

- **`Claim`** (`clm_`, cognition plane) carries every measured, reported or modelled number.
- **`LegalFact`** (`lf_`, authority plane) carries every performative fact. It has no evidence class and no UU term.
- Claims about a LegalFact's *consequences* (refund exposure, renewal probability, release value) cite it.

No domain quantity crosses a crate boundary except through one of the two (INV-CORE-13). A homogeneous typed series
may share one Claim header, keyed values and one provenance manifest; mixed support, basis, validity, ceiling or
vintage needs explicit segment or member metadata. A solver's working iterate stays private to it until qualified, and
counts and sequence coordinates in protocol metadata are typed separately [DESIGN]. A header per time step was
rejected: it would push hashing and provenance into the inner loop that §39.6 keeps in memory. A point-mass `Claim`
with `Measured` evidence was rejected: it asserts a measurement that never happened and cannot change status unedited
(MOR C068).

### 8.2 The Claim

The mining Claim (MP §8.1) is kept field for field, with pipeline types and four additions [DESIGN]:

| Field | Type (pipeline content) | Why it exists |
|---|---|---|
| `id` | `ClaimId` = BLAKE3 of the canonical body; append-only | Identity is content plus anchor plus recipe |
| `subject` | `SegmentId` (route + measure range), `NodeId`, `PointId`, `StationId`, `MeterId`, `ContractId`, `SystemId`, `Opid`, `Cid`, `AnomalyId`, `BatchId`, `CompanyId` | What the number is about |
| `quantity`, `unit` | Energy (Dth, MMBtu), volume at stated base conditions (Mcf), flow (MMcf/d, b/d), pressure (psig), heating value, composition, linepack, fuel, LAUF, rate, revenue, cost of service, return, probability | Units through §38; no undeclared unit (180–189) |
| `support` | Spatial {point, meter, segment range, station, system, zone, OPID, state} × temporal {instant, hour, gas day, cycle, production month, nomination month, quarter, year, horizon}, with `coverage{measured, imputed, missing}` from its `TransformContract` (§7.4) | Most pipeline errors are support errors: a point-day scheduled quantity treated as a monthly measured total; an hourly claim from daily data (NL-20) |
| `additivity` | `Additive{by: Energy|Volume|Moles|Mass}` or `NonAdditive{mix_rule}` | Heating value and gravity average by energy or volume weight, never arithmetically (105) |
| `repr` | `Closed`, `Ensemble{realization_space}` (§10.2), `Quantiles`, `Interval{kind}`, `Category` (a label such as "Class 3", never mapped to a probability), `Projected{policy, of}`, **`Proxy{of, by}`**, `Refused` | `Proxy` is new: it carries NL-9's scheduled-for-measured stand-in with its ceiling |
| `epistemic`, `evidence`, `color`, `state`, `calibration`, `uu` | §7.2; §7.3 (`state` holds the `ClaimState` axes); §7.4 (`calibration` holds the calibration record or NL-4 transport receipt and the error profile: bias, dispersion and the reference scored against); §10 | `color` and `state` are computed, never caller-set; accuracy lives in `calibration`, never in the evidence order |
| `validity` | Domain, price deck, regime rows (INV-SAFE-05), valid-time window, review-by | Staleness is computed |
| `provenance` | Input Claim and LegalFact ids; transforms {code rev, params, seed}; human acts; source sha256 | Every number clicks down to bytes |
| `confidentiality`, `authority` | §7.5 lattice; `Computed`, `Elicited` or `Attested{role, person, scope}` | NL-3 |
| `forecast` | `Option<ForecastRegistrationRef>` (§10.4), a typed reference; `fpline-forecast` owns the registration and depends on `fpline-claim` | Only registered forecasts earn calibration |
| `time` | `QuadTemporalStamp` (§9.6) | No lookahead |
| **`basis`** | `RegulatoryBasis{rule, edition}`, `BestEstimate` or `NotApplicable` | §6.8, G-BASIS |
| **`world`** | `WorldId` | A gym Claim can never be read as a real one (INV-GYM-08) |
| **`cites_legal`** | `Vec<LegalFactRef>` | The legal facts the number depends on, for example the tariff fuel percentage behind a retention Claim |
| `supersedes` | `Option<ClaimId>` | Correct by superseding, never by editing (108) |

### 8.3 The LegalFact

| Field | Type | Notes |
|---|---|---|
| `id` | `LegalFactId` = BLAKE3 of the canonical body | Append-only |
| `kind` | `TariffRecord`, `RateComponent`, `RateCase`, `Order` (FERC, PHMSA, CER, state), `Certificate`, `Settlement`, `ContractTerm` (MDQ, MDIQ, MSQ, term, ROFR eligibility), `CapacityRight`, `ScheduledQuantity`, `ConfirmedQuantity`, `AllocatedQuantity`, `Notice` (OFO, critical, outage), `MaopOfRecord`, `Designation` (HCA, class) as the operator's act, `IndexCeiling`, `FilingAct` (§8.6) | One record type; the kind selects the status automaton |
| `issuer` | FERC, PHMSA, CER, a state commission, a court, `Operator(opid)`, `Transporter(cid)`, a shipper, or the contract parties | Who performed the act |
| `instrument` | Docket, accession number, eTariff record id and version, contract number, order citation, FR citation | Locator to the operative text |
| `act` | `{actor, role, act_time, world}`; in the gym the act is a `SimAct` | No act, no LegalFact (INV-CORE-14) |
| `payload` | `Quantity{exact decimal, unit}`, `Rate{schedule, component, value, min, max}`, `Clause{locator, text_sha256}`, `Right{…}`, `Designation{…}` | Exact decimals; no floating point for money or contract quantities |
| `legal_time` | `LegalTime{act_time, effective: [from, to), publication_time, record_time}` (§9.6) | `effective.from` may precede `act_time` (retroactivity) |
| `status`, `status_history` | §8.4 automaton for the kind, with separate operability, refund-condition and review/finality facets | History is a chain of superseding records |
| `retroactivity` | `RefundWithInterest{rule}`, `ProspectiveOnly`, `PpaToProductionMonth{clause}`, `TrueUp{period}`, `None` | Drives refund exposure and prior-period adjustments |
| `jurisdiction` | Per transaction: NGA §4/§5/§7, NGPA §311, Hinshaw, ICA, state, or `Refused(Undetermined)` (D-09) | Selects rule sets (MOR P03 C5) |
| `record_support` | For record kinds (`MaopOfRecord`, `Designation`): `{traceable, verifiable, complete}` each `yes | no | unknown` | Feeds G-ENV (§7.5); 192.624(a)(1) uses "not traceable, verifiable, and complete" (E121) |
| `conditions`, `supersedes`, `superseded_by` | Conditions such as "subject to the outcome of docket RP27-…" | — |
| `confidentiality`, `provenance` | §7.5; source sha256 | Negotiated-rate terms can be confidential (B3 §0 item 14) |

### 8.4 The legal-status lattice, transitions and retroactivity

D-07's four states are implemented as written, plus entry and exit states; remand carries a vacatur flag [DESIGN]:

| State | Meaning | Finality level |
|---|---|---|
| `Filed` | Submitted; notice period running | 0 |
| `Suspended` | Accepted and suspended; the prior effective rate still applies | 0 |
| `EffectiveSubjectToRefund` | In effect and collected, with a contingent refund obligation | 1 |
| `Final{judicial_review_pending}` | No longer subject to rehearing; a court petition may still be pending | 2 |
| `VacatedOrRemanded{vacatur}` | A court or the Commission has vacated it, or remanded it with or without vacatur | void (if vacatur) or 1 |
| `Rejected`, `Withdrawn`, `Superseded`, `Expired` | Terminal side states | void |

```text
Filed ──accept──► Final | EffectiveSubjectToRefund
Filed ──accept and suspend──► Suspended ──≤ 5 months──► EffectiveSubjectToRefund
EffectiveSubjectToRefund ──order or settlement, no longer subject to rehearing──► Final{judicial_review_pending}
EffectiveSubjectToRefund ──Commission order vacating it──► VacatedOrRemanded{true}
Final{true} ──court──► VacatedOrRemanded{vacatur}
VacatedOrRemanded{false} ──order on remand──► EffectiveSubjectToRefund | VacatedOrRemanded{true}
VacatedOrRemanded{false} ──order on remand, no longer subject to rehearing──► Final{judicial_review_pending}
any non-terminal ──► Rejected | Withdrawn | Superseded
```

A remand without vacatur leaves the instrument operative until the order on remand, and its two edges record that
order's normal outcomes [DESIGN].

Statutory clocks, as registry rows [FACT; eCFR accessed 2026-11-27 unless noted]. NGA §4(d) requires "thirty days'
notice", and §4(e) allows suspension "not for a longer period than five months", after which the rate takes effect
subject to refund (E091); §5 relief is prospective only (E091; B3 §0 item 3). Under 154.501(a)(1) refunds are paid as
ordered or "within 60 days of a final order", and "a final order is an order no longer subject to rehearing". Under
154.501(d) interest runs "at an average prime rate for each calendar quarter" and "must be compounded quarterly". A
§311 rate is collected subject to refund and deemed fair and equitable 150 days after the application unless the
Commission acts (284.123(b)(2)). An oil filing changing a rate "under investigation and subject to refund, must take
effect subject to refund" (342.3(a)). What a court vacatur does to rates already collected is OPEN-CORE-16.

**Composition** [DESIGN]. A calculation over LegalFacts (a charge from a rate and an allocation) is a `Claim` citing
them; only an issuer's act, simulated or ingested, makes the charge a LegalFact (INV-CORE-14). It evaluates
operability at the queried effective interval and knowledge cut, carries every refund condition forward, and keeps
review/finality and vacatur as separate facets: a charge at an `EffectiveSubjectToRefund` rate carries an NL-18
exposure Claim, and a remand without vacatur stays operative. When operative sources conflict and no rule chooses, the
basis is `conflicted` and a use that needs a status refuses (222). A single finality number, the table's last column,
was rejected for composition because it cannot say whether a remanded instrument still applies; it orders display only.

**Refund obligation fixture** [DESIGN; synthetic illustration of 154.501(d)]. Let Δ_t = (r_collected,t − r_final,t) · BD_t be
the excess collected on day t, where BD_t is the billing determinant (a `ContractTerm` or `AllocatedQuantity`). With
q(t) the calendar quarter and i_q its average prime rate, the balance evolves daily as Bₜ = Bₜ₋₁ + Δ_t, interest
accrues as Aₜ = Aₜ₋₁ + Bₜ · i_q(t)/365, and at each quarter end B ← B + A and A ← 0. In the fixture the refund paid is
B + A on the payment day, with that day's accrual included; worked example 8-A uses this convention. Production day count
and the payment boundary remain unavailable until independently sourced cases qualify the governing order's
convention, due-date trigger and applicable calendar. Carry the unresolved amount or timing as exposure
under §25 and §28. An operative payment instruction requires the dated authority and its citation.

**Worked example 8-A.** Inputs are [DESIGN] illustrations; the arithmetic is a planning computation, single run. A
pipeline files to raise a reservation rate from $0.4000 to $0.4600/Dth-day. (At $0.40, 500,000 Dth/d of firm
capacity is about $73M/yr, E062.) The rate is suspended for 5 months, then effective subject to refund from
2027-08-01. A settlement at $0.4300 becomes final on 2028-07-31, and the refund is paid on 2028-09-29. For one shipper
with MDQ 500,000 Dth/d: Δ = $0.03 × 500,000 = $15,000 a day for 366 days, a principal of $5,490,000. With an assumed
average prime rate of 7.00% in every quarter, quarterly compounding adds $261,441, for a refund of $5,751,441. Until the
settlement is final, the shipper-level exposure is a Claim: a distribution over r_final, times the same determinants.

### 8.5 How status gates use

| Use | Minimum status | Refusal otherwise |
|---|---|---|
| Recognise revenue as earned (Ledger, §25) | `Final{false}`, or the refund-exposure Claim attached | 222 |
| Run a Ratebase screen on a rate | Any state, with the state shown (INV-RB-02 vocabulary) | — |
| Bill in the gym | Issuer-backed operability at billing time under the pinned knowledge cut. An operative remand without vacatur retains the applicable rate and any refund condition, with exposure recorded (§8.4) | 222 if operative basis is absent, vacated or conflicted |
| Quote a rate in a filing draft | The state and the instrument cited verbatim | G-FILE |

### 8.6 FilingFact and vintages

A `FilingFact` (`ff_`) is the record of one reported value [DESIGN, B5 §8.2]: value, filing id, CID or OPID, form,
page and line or XBRL element, period, **vintage** (originally filed, amended n, resubmitted n), publication time,
unit, raw token and source sha256. The *act* of filing is a `LegalFact` of kind `FilingAct`, whose status runs
`Filed → Superseded` when an amendment arrives. The *number*, as evidence about the world, is a `Reported{ff_}` Claim.

A filing query must name a vintage policy: `AsOriginallyFiled`, `LatestAsKnownAt(t)` or `AsUsedBy(order)`, or it is
FPLINE-REF-221: INV-RB-01 ("no number without a FilingFact chain down to the byte and its vintage") made mechanical.
`LatestAsKnownAt(t)` uses the eligibility and revision-order rules of §9.7 and §47.7.

**Worked example 8-B.** FERC's final RM26-6 oil-index order "kept the originally filed 2019 data" (B5 W1, [FACT V-P]),
and B5 found 61 pipelines with resubmitted 2019 data (F-B5-04). Reproducing the order (KA-RB-01, KA-RB-02) against
FERC's own workpapers (eLibrary 20251120-3018, 20260424-4000; ≤ 1e−9 pp, B7 D-11) needs `AsUsedBy(order)` for 2019
and the latest vintage for 2024; silently taking resubmitted values drifts. Line conventions change too: Alliance US
reported 2021 "received for transmission" as 0 against 697.8 MDth of total receipts (B5 ΔE-B5-6, [FACT V-P]). Line
key and vintage are part of the FilingFact identity.

### 8.7 How a Claim and a LegalFact combine

Four composition rules [DESIGN]:

1. **A calculation on LegalFacts → a Claim.** A reservation charge is rate × MDQ × days: an exact computed charge
   that carries its inputs' status facets and exposure (§8.4), pending a named issuer's billing act. A filed, billed
   or adjudicated charge is ingested as a LegalFact when its act and instrument are present.
2. **A rule LegalFact applied to a Claim → a LegalFact, only through a named act.** An allocation is the tariff's or
   OBA's method (a `LegalFact`) applied to a measured quantity (a `Claim` at vintage v), committed by the measurement
   authority's act. The result is an `AllocatedQuantity` with `basis_claim = clm@v` and a correction window drawn
   from the tariff. A correction appends a new allocation and posts its delta under §9.5. This is the sense in which the
   **billed quantity is LegalFact × Claim**.
3. **Claims may cite LegalFacts.** Refund exposure, renewal probability and release value are Claims about legal
   facts.
4. **A Claim never becomes a LegalFact without an act** (INV-CORE-14). A posterior never becomes an allocation
   (NL-11), and a model limit never becomes a legal limit (§7.5).

**Worked example 8-C.** Inputs are [DESIGN] illustrations; the arithmetic is exact. For production month March 2027,
a shipper holds MDQ 500,000 Dth/d at a $0.40/Dth-day reservation rate, a $0.0100/Dth usage rate and a 1.20% fuel
retention, all `TariffRecord` LegalFacts. The measured receipts Claim (vintage v1) is 14,880,000 Dth.
- Reservation: 0.40 × 500,000 × 31 = $6,200,000, an exact charge calculation that no measurement correction touches.
  The issued charge cites the operative rate, the MDQ and the simulated or ingested billing act.
- Usage: 14,880,000 × 0.0100 = $148,800. Fuel in kind: 1.20% × 14,880,000 = 178,560 Dth.
- In July 2027, inside the correction window, a meter verification finds the receipt meter reading 0.35% high.
  The correction gives 14,880,000 / 1.0035 ≈ 14,828,101.644245 Dth. Round to the nearest whole Dth for the posted
  vintage v2 of 14,828,102 Dth before the charge comparison. A prior-period-adjustment allocation supersedes March’s. Usage becomes $148,281.02, fuel in kind 177,937 Dth, and the 51,898 Dth difference flows through the
  shipper's imbalance position. It is never plugged into LAUF (D-08).
- If the operative usage rate carries a refund condition, every calculated and issued usage line above keeps that refund
  condition and links its exposure Claim (rule 1).

### 8.8 Agent surface, gym and public hooks, invariants and tests for §8

- **Verbs.** `fpline claim show <clm_> [--lineage]`; `fpline claim explain <clm_>`; `fpline legal show <lf_>
  --as-effective <t> --as-known <t> [--history]`; `fpline filing get <ff_> --vintage <policy>`; `fpline legal exposure
  show <lf_>` (the refund-exposure Claim). All are read verbs. Their CLI rows are M1, where their first recipes run
  (P1 §3 Q-AGENT-02, Q-RATES-03, Q-RATES-04); P8 §55.3's M0 verb list does not include them, and `filing get` is M0.
  Agents never author LegalFacts outside the gym.
- **Gym.** The sim regulator issues orders and rate decisions as `SimAct`s with the same status automaton, so agents
  at tier R (Part IV) meet suspension, refund and settlement, computed by the same `fpline-claim` code as in Shadow.
- **Public data.** eTariff records with Effective, Pending, Accepted and Superseded histories (R6 §3.2); FERC orders;
  PUDL Form 2/6 XBRL for FilingFacts (E103); Form 549B for contract terms once a data key exists (B5 W9).

| ID | Invariant |
|---|---|
| INV-CORE-13 | No naked domain quantity crosses a crate boundary: it resolves to a `Claim` or a `LegalFact`, and each member of a typed series resolves to its effective header and provenance. A `Refused` value becomes a number only through a declared typed fallback. |
| INV-CORE-14 | A `LegalFact` exists only with an `act` by an issuer; in Shadow and Live franken_pipelines ingests LegalFacts and never authors them. |
| INV-CORE-15 | A calculation keeps each operative input's restrictions and refund conditions and becomes a LegalFact only through a separate issuer act; revenue collected subject to refund carries an exposure Claim. |
| INV-CORE-16 | Authority records are superseded, never edited; status changes are new records in `status_history`. |
| INV-CORE-17 | Every FilingFact query names a vintage policy, and the vintage is part of the FilingFact key. |

| Gate | Test | Threshold [TARGET] | Milestone |
|---|---|---|---|
| GATE-CORE-06 | Encode ≥ 50 real eTariff records with status histories as LegalFacts with no new fields or edits (MOR C068). Exercise the Plumb guard on effective-under-review rates, remand with and without vacatur, conflicted or stale operative evidence, supersession and a computed-only charge | 50 of 50; facets preserved, operative remand eligible with exposure, absent, vacated or conflicted operative basis refuses 222, invalidated witness refuses 561, computed-only charge stays a Claim | M0 |
| GATE-CORE-07 | KA-CORE-03: hand-computed 154.501(d) refund arithmetic, including quarter-boundary and leap-year cases, and a Gym invoice using the operative remand fixture from GATE-CORE-06 | Exact to the cent and applicable refund exposure retained in the bill path | M1 |
| GATE-CORE-08 | Allocation commits: random point-days with injected PPAs (§9.5) | Zero `AllocationIncomplete` escapes; admitted PPAs supersede under §9.5 | M1 |

## 9. Time: the gas day, NAESB cycles, the liquids nomination month, stamps, anchors and as-of queries

### 9.1 Purpose

A scheduled quantity belongs to a gas day *and* a cycle; a measurement to a production month, open to correction; a
rate to an effective interval that may begin before it is known. §9 defines those clocks once, in `fpline-time`, so
no other crate does calendar arithmetic and no query uses a value before it was available.

### 9.2 The gas day and Central Clock Time

[FACT] The gas day runs 9:00 a.m. to 9:00 a.m. Central Clock Time. FERC Order No. 809 retained it (80 FR 23198,
2015-04-24, federalregister.gov, accessed 2026-11-27), and 18 CFR 284.12(b)(1)(i)(B) refers to a nomination taking
effect "at 9 a.m. Central Clock Time" (eCFR). [FACT V-S] Central Clock Time follows daylight saving time: it is CST in
winter and CDT in summer (FR 2002-07-03 doc 02-16681 footnote; tariff definitions). So the gas day is not always 24
hours [DESIGN; planning computation, single run]:

- Gas day 2027-03-13 runs from 9:00 a.m. CST Saturday to 9:00 a.m. CDT Sunday 2027-03-14: **23 hours**.
- Gas day 2027-11-06 runs from 9:00 a.m. CDT Saturday to 9:00 a.m. CST Sunday 2027-11-07: **25 hours**.

`GasDay` is a date-like type whose `hours()` returns 23, 24 or 25, and whose `instant(h)` maps an elapsed hour to UTC
[DESIGN]. Hourly series on a gas day have 23, 24 or 25 slots; dividing a daily total by 24 on a DST day is a support
error (FPLINE-REF-103). Every imported timestamp declares its clock (UTC, CCT, a tariff clock or the source's own gas
day), or §38's block refuses it (FPLINE-REF-180…189).

### 9.3 NAESB cycles

[FACT] Times are from Order No. 809, Tables 7–8, and the current Shoshone (Black Hills) tariff GT&C §4.0
(Shoshone.Blackhillscorp.com, tariff part 7-4, accessed 2026-11-27). 18 CFR 284.12(a)(1) incorporates NAESB WGQ
Version 4.0 (eCFR); Order No. 587-AA left the nominations manual unchanged and Order No. 587-AB (91 FR 31651,
2026-05-28) still names these five cycles (MOR C072). NAESB 1.3.2 itself was not read; GT&Cs reproduce it (OPEN-CORE-5).

| Cycle (`cycles.toml`) | Nominations leave control | Confirmations | Scheduled quantities | Flow starts | Bumping of IT |
|---|---|---|---|---|---|
| `TIM` Timely | 1:00 p.m. on D−1 | 4:30 p.m. | 5:00 p.m. | 9:00 a.m. on D | — |
| `EVE` Evening | 6:00 p.m. on D−1 | 8:30 p.m. | 9:00 p.m. | 9:00 a.m. on D | Yes |
| `ID1` Intraday 1 | 10:00 a.m. on D | 12:30 p.m. | 1:00 p.m. | 2:00 p.m. on D | Yes, with EPSQ |
| `ID2` Intraday 2 | 2:30 p.m. on D | 5:00 p.m. | 5:30 p.m. | 6:00 p.m. on D | Yes, with EPSQ |
| `ID3` Intraday 3 | 7:00 p.m. on D | 9:30 p.m. | 10:00 p.m. | 10:00 p.m. on D | "Bumping is not allowed" |

The commercial coordinate of a quantity is `(gas_day, cycle)`. A scheduled quantity at `(D, ID2)` supersedes the one
at `(D, ID1)` from 6:00 p.m., and is itself a `LegalFact` with that effective interval [DESIGN]. The automaton
(nominate → confirm → schedule, with the priority lattice primary firm > secondary in-path > secondary out-of-path >
interruptible) is owned by §17. §9 owns only the clock and the coordinate.

**Two posting clocks** [DESIGN on FACT, 284.13(d)(1), eCFR; MOR C079, C080; B7 D-10]. OB-OAC fires per cycle: capacity,
quantities scheduled per point or segment and outages are posted "whenever capacity is scheduled". OB-NONOTICE posts
no-notice volumes before 11:30 a.m. CCT on D + 3, updated within ten business days after the month (Order No. 720).
Each is its own public quantity type and durable obligation (MP §26.7); the day+3 clock never applies to OAC (§17).

**Business days** [DESIGN]. An obligation using business days or a weekend/holiday roll rule binds the
applicable jurisdiction and governing source to a versioned holiday calendar under §38.5, including the
observance and roll rules. OB-NONOTICE's month-end update uses that calendar. Its D + 3 posting clock uses the
gas-day rule. A missing or inapplicable calendar yields typed `unavailable{missing_business_day_calendar}`
for the due date, with the obligation still open.

**Elapsed-prorated scheduled quantity (EPSQ).** An intraday reduction cannot take back gas that has already flowed. If
SQ is the quantity scheduled for the gas day and the new cycle takes effect h hours into it, then EPSQ = SQ · h / H for an unchanged schedule,
where H is the gas-day length. Revised schedules use the schedule-history rule in §17.3.3. For ID1, ID2 and ID3, h = 5, 9 and 13 [DESIGN; planning computation, single run]. On a
24-hour day with SQ = 240,000 Dth, the EPSQ floor at ID2 is 90,000 Dth. On the 23-hour gas day 2027-03-13 it is
93,913 Dth if H = 23 and 90,000 Dth if H stays 24. Which one tariffs use was not verified (OPEN-CORE-7). Until it is,
H is a per-tariff `LegalFact` parameter, with the gym defaulting to the actual hours.

### 9.4 The liquids nomination month

Liquids pipelines schedule by month, not by gas day [FACT, DKL Delaware Operating NM, F.E.R.C. No. 1.12.0, Items 6–7,
s203.q4cdn.com, accessed 2026-11-27]. Nominations are due "on or before 12:00 noon Local Time on the 15th day of the
calendar month preceding the month" of shipment, moving to the preceding business day when the 15th falls on a
weekend. In a "Proration Month" committed shippers receive the lesser of their nomination and their Monthly Volume
Commitment, and at least 10% of system capacity is held for uncommitted shippers.

`NominationMonth{month, due: Instant, local_tz}` is a type separate from `GasDay` [DESIGN]. Example: nominations for
September 2027 are due at noon local time on Friday 2027-08-13, because 2027-08-15 is a Sunday. Batch schedules,
cycle calendars and tender dates are owned by §18. Liquids have no NAESB cycle; a `Cycle` on one is FPLINE-REF-103.

### 9.5 Measurement correction windows and prior-period adjustments (D-08)

D-08: allocations must sum to the measured quantity per point and gas day at commit, and title balances reconcile at
period close against measurement vintages, because "tariffs keep measurements open to correction for 6 + 3 months".
The 6 + 3 figure is verified on one tariff [FACT V-P, B4 §1 row 23: Shoshone §11.6(a), "Measurement data corrections
should be processed within six (6) Months of the production Month, with a three (3) Month rebuttal period"; §11.6(b)
prior-period adjustments go back to the production month].

Implementation [DESIGN; D-08 implemented per tariff, as accepted at assembly (OPEN-CORE-8)]:

- A verified window is a `TariffRecord` LegalFact per tariff and effective version, such as Shoshone's
  `CorrectionWindow{submit: 6 months, rebuttal: 3 months, from: end of production month}`. A synthetic gym fixture may
  declare 6 + 3. In a real-data mode without the governing text, 6 + 3 is only a labelled `Assumed` sensitivity: the
  binding close or correction-window determination is held, and known duties and vintages are kept.
- Each measurement Claim at production month PM carries a vintage v₀, v₁, …. A period's title balance computed on
  the current effective vintages is `current` and `provisional{correction_deadline}` until the governing window and
  any rebuttal or dispute close (§7.3). It renders with its anchor, vintage, uncertainty and deadline. A posted later
  vintage makes the earlier balance `stale{superseded}` for current use, and the earlier anchor still reconstructs it
  as the operative provisional record. `final` comes only from the governing tariff and dispute state (§19), never
  from the passage of time alone [DESIGN; E-04].
- **Three close stages, each with a completion condition** [DESIGN; E-04].
  - The *provisional close* completes when Identity II balances on the current vintages at the close deadline. The
    physical/title close policy of §14.7 governs it.
  - An *adjustment close* completes when an admitted in-window correction posts only its delta (PPA identity below).
  - *Final settlement* completes when the window has closed and no rebuttal or dispute remains open under the
    governing tariff.

  Monthly books depend on the provisional close. Only dependents that need finality wait for final settlement
  (§25.8).
- An admitted in-window correction commits a superseding allocation as a prior-period adjustment at the original
  production month (§8.7, example 8-C). A correction after the window closes is refused as a measurement change and
  becomes a commercial dispute record (§19).
- **PPA identity [DESIGN].** Use family `ppa`, the commercial scope, a subject binding the canonical point or
  meter and immutable source correction vintage, and the original production-month tcoord. Replay returns the
  original outcome. A later vintage has its own slot and cites the effective allocation and booked predecessor.
  Commit compares the current predecessor and the tariff correction window, posts only the delta from the
  current effective vintage and preserves the receipts. A stale predecessor refuses with 561 and a refresh.
  Enforce one posting for each source correction at this scope and point even if a caller presents a fresh key.

### 9.6 The quad-temporal stamp, and legal time

Every Claim carries `QuadTemporalStamp` [DESIGN; restated from MP §9.4]:

| Time | Meaning | Pipeline example |
|---|---|---|
| `physical_valid_time` | When the quantity was true in the world | Gas day 2027-03-14 flow at a meter |
| `collection_time` | When it was measured or computed | The meter's end-of-day close at 9:00 a.m. on 2027-03-15 |
| `availability_time` | Supported time or interval when the deciding principal could have the value | Verified source publication for public records, or scoped delivery evidence for a private record. OB-OAC and OB-NONOTICE deadlines describe due times. |
| `record_time` | When franken_pipelines recorded it | The harvester's commit on the authority log |

Every LegalFact carries `LegalTime{act_time, effective: [from, to), publication_time, record_time}` [DESIGN]. The
effective interval can start before the act (a settlement with retroactive rates) or long after it (a certificate
whose facilities enter service later). Public publication is the source evidence for availability. For private or
walled data, the eligible recipient and its actual release time are recorded separately, and an unknown or bounded
timestamp precision is kept as such. The decision cut uses the upper endpoint of the supported interval. Physical
support, collection, publication and admission are separate, and §10.4 owns the D-26 first-disclosure proof.

### 9.7 Anchors and as-of queries

An **anchor** (`anc_`) is Trench's published causal cut over committed context heads (§39.8; D-29); a one-context
cut is one `(context, seq, digest)`. Each query takes an anchor and a filter [DESIGN]:

| Query | Returns |
|---|---|
| `as_of_decision(t_dec, anchor)` | Records inside the decision's recorded cut (by context sequence) whose latest supported availability to the deciding principal is ≤ t_dec, under the observation and wall policy frozen for that decision; the current viewer is then authorized. This is the only filter forecasts and gym observations may use (G-TIME). |
| `for_physical_period(p)` | Records whose physical_valid_time falls in p, under a declared vintage policy within a pinned anchor. A reconstructed past view labels its source-time assumptions and counts only as a hindcast. |
| `as_reported_in(vintage_policy)` | FilingFacts under `AsOriginallyFiled`, `LatestAsKnownAt(t)` or `AsUsedBy(order)` (§8.6), within the pinned cut |
| `as_effective_at(t_eff, known_at: t_k)` | LegalFacts effective at t_eff, as the record stood at t_k: the decision-time visibility filter at t_k runs first, then effective intervals, supersessions and refund conditions are evaluated at t_eff. "Which rate applied on 2027-09-01, as we knew it on 2027-10-01?" differs from the same question asked on 2028-09-01 if a refund intervened. |
| `as_of_cycle(gas_day, cycle)` | The scheduled and confirmed quantities in force after that cycle |
| `anchor diff --from <anc_> [--to <anc_>]` (§39 verb; IW-05; M0) | A typed, lane-filtered delta from the log suffix, never projections: new FilingFacts and vintages, LegalFact transitions, screen states, forecasts registered or resolved, obligations opened or overdue, stale sources, and registry, schema and policy epochs. diff(a, c) = diff(a, b) ⊕ diff(b, c); diff(a, a) = ∅. Counts never reveal walled data. |
| `WatchRule` (`wch_`; M1) | A stored query whose matches raise a durable OB-WATCH. Ratebase watches every filer in filing season, so a filer's XBRL on FERC eCollection reruns its screens and scores the registrations it resolves within 24 h (SLO-RB-01, April 2027 filings) [TARGET]. |

For latest-as-known queries, select within the eligible cut using the issuer's supported revision order (§47.7).
An uncertain availability interval crossing the cutoff excludes that vintage (208 if forced). Conflicting eligible
versions without a supported order give `conflicted` (207 on use).

**Worked example 9-A [DESIGN].** At 09:00 CCT on 2027-03-16 an agent asks for the preceding gas day's no-notice
volume. In this fixture the posting is absent from the decision cut and its first verified availability is
2027-03-18. The query returns `not_observable{reason: not_yet_available}`; forcing it refuses with 208. A matching
early posting in the cut with proved availability by the decision is eligible. The OB-NONOTICE deadline
governs the duty clock. The ID3 scheduled quantity is a separate record and can be read if admitted to the cut.

### 9.8 Invariants, tests and milestones for §9

| ID | Invariant |
|---|---|
| INV-CORE-18 | All calendar arithmetic is in `fpline-time`. A gas day has 23, 24 or 25 hours, and no crate assumes 24. |
| INV-CORE-19 | No forecast, observation or feature uses a record outside its decision cut, or one whose latest supported availability to the principal is after t_dec. |
| INV-CORE-20 | Commercial quantities carry `(gas_day, cycle)` for gas and `NominationMonth` for liquids, never both. |
| INV-CORE-21 | A measurement's vintage is part of its identity. A correction outside the tariff's window is never a measurement edit. |

| Gate | Test | Threshold [TARGET] | Milestone |
|---|---|---|---|
| GATE-CORE-09 | KA-CORE-01: the cycle table against Order No. 809 and three current tariffs; KA-CORE-02: gas-day lengths across DST, 2026–2030 against the pinned IANA snapshot. BD-016 uses the independently reviewed offline clock captures under §51.3. | Exact | M0 |
| GATE-CORE-10 | Rebuild 30 gas days of forecasts at their anchors. Test a verified posting before its due time, late and backfilled CER rows, clock uncertainty across the cutoff, conflicting revision order, private receipt lag and retroactive tariff revision | Bit-identical; zero lookahead and no exclusion based solely on a later posting deadline | M0 |
| GATE-CORE-11 | Correction windows over 12 months: the ordinary monthly close on a current provisional vintage, two admitted successive vintages at one point/month, duplicate delivery, competing writes on one predecessor, an expired meter verification, late corrections and the final-settlement event (§9.5; E-04) | The month closes and renders on the provisional vintage with its deadline; each legitimate delta posts once; the earlier anchor reconstructs the earlier provisional statement; replay returns its original result; a stale predecessor refuses 561; the expired verification blocks its dependent use (206); late corrections refuse; `final` appears only on the governing tariff and dispute event | M1 |

**Clock oracles** [DESIGN]. BD-041 owns the scoped, reviewed offline captures upstream of BD-016 (§51.3),
using the BD-265 clock pack. Pin the order, tariff editions, IANA snapshot, source locators, digests and transcribed
fixtures. The BD-232 bootstrap allow-list is unchanged. BD-016, BD-028 and BD-160 exercise the applicable
business-day boundaries under §38.5, including an observed holiday, a weekend, a jurisdiction mismatch and
missing calendar evidence, on the applicable filing and posting clocks.

Milestones [DESIGN, D-12]: the gas-day calendar, cycle registry and as-of queries are M0, because Ratebase needs them
from week 1 (M0–M2 do not depend on the EBB archive, whose collector waits on OPEN-EBB-HARVEST, D-13); EPSQ and the
nomination month come with the commercial engines (M1 gym, M4 real contracts). Gym hooks: Hydrotest runs the
commercial clock on the DES clock, injects DST days, late postings, missed cut-offs and late corrections, and scores
timeliness under compliance. Public-data hooks use §47.7: an EBB or CER row keeps its gas day as physical support
and records evidenced availability separately.

## 10. Known knowns, known unknowns and unknown unknowns: the forecast ledger, calibration and surprise

### 10.1 Purpose

§10 decides how uncertainty is represented, how a forecast is frozen before its outcome exists and scored, and how the
system notices that its models are wrong in ways nobody listed.

### 10.2 The three kinds, the layered stack and the admissible UU forms

`Epistemic{kk, ku: Vec<KuKind>, uu: UuTerm}` with `KuKind ∈ {Aleatory, Parametric, Structural{model_set}}`
[DESIGN; adapted from MP §10]. A decision-facing Claim states its uncertainty in layers: L0 measurement noise (an
orifice meter inside its verification interval); L1 parameters (roughness, compressor efficiency, heating value); L2
model structure (a set of linepack or crack-growth models, never averaged silently); L3 inputs (weather, power burn,
LNG feedgas); L4 behaviour (shippers, counterparties, regulators); L5 legal regime (rate-case outcomes, §5 initiations,
rule editions, B6 INV-SAFE-05); L6 reference-class contamination; and L7 the catch-all. L6 and L7 are the UU layers.

Exactly one admissible UU form per decision-facing Claim (G-UU, FPLINE-REF-204) [DESIGN]:

1. **ε-contamination under an `AmbiguityContract`** (`amb_`; AM-41): P ∈ {(1 − ε)·P_model + ε·Q : Q ∈ 𝒬}, with ε
   taken from a verified `REFCLASS-` row. The contract declares:
   - the outcome or mechanism domain that 𝒬 ranges over;
   - a bounded-loss, moment or tail condition that keeps the worst case finite;
   - the shared latent-world coupling, so that every action is evaluated in the same world;
   - the objective, dominance over the ambiguity set or maximin choice;
   - the solver's guarantee: a certified exact solution, a proved bound, or a labelled bounded search.

   Dominance of a over b on the ambiguity set means inf_{Q∈𝒬} E[V_a − V_b] > 0, with both actions evaluated in the
   same world. Comparing separately optimized worst-case values answers the maximin question, and it is labelled as
   such, never as dominance in every plausible world. For expected value on a finite domain and the full simplex 𝒬 = Δ(X), the infimum is (1 − ε)·E_{P_model}[V_a − V_b] + ε·minₓ(V_a(x) − V_b(x)). A restricted finite 𝒬 requires optimization over the actual admissible distributions. It is a linear program for closed linear moment or tail constraints, and a convex program when the constraints are convex, such as an admissible convex divergence bound. A point mass can be infeasible and an infimum need not be attained on a nonclosed set. For nonlinear objectives (quantiles, CVaR, ratios) evaluate and optimize the functional directly on (1 − ε)·P_model + ε·Q. At ε = 0 evaluate P_model alone. At positive ε an empty admissible set yields no certificate. If a nonlinear objective is undefined on any admissible world law, including a zero denominator, withhold the numerical dominance certificate. An unbounded optimization returns `Unbounded{cause}` and
   no number (204); it never becomes a confidence score. Contamination inside the declared domain differs from
   structural expansion: a mechanism outside the domain needs a new member of the L2 model set, never a larger ε.
   Every reported worst-case margin names its contract. Example [DESIGN inputs;
   `planning/review/R5-sims/P2/e10_ambiguity.py`]: with outcomes {x₁, x₂}, P = (½, ½), V_a = (10, 0),
   V_b = (−5, 12) and ε = 0.2, the maximin values are 4.0 and 1.8, so a is the maximin choice; yet
   inf_Q E[V_a − V_b] = −1.2, so a does not dominate b. On a three-outcome fixture at ε = 0.1 the closed form matches
   exhaustive enumeration of Q (2.86 both ways).
2. **A catch-all hypothesis h₀ with a documented floor** (AM-40): an explicit "none of the above" whose prior
   mass is a documented design choice, never below the floor its verified `REFCLASS-` row records. Where that row's
   sampling model admits one (§10.3), the floor is informed by a scoped missing-mass estimate reported with its
   uncertainty, such as Good–Turing's n₁/N. Good–Turing estimates the unseen probability mass of IID draws from a
   distribution over a countable alphabet [FACT; Skorski, *Mean-Squared Accuracy of Good-Turing Estimator*,
   arXiv 2104.07029, §I.A, read 2026-11-28]. It is an estimator with sampling error. It is not a lower bound on the
   probability that a model omits a mechanism, and it supplies no floor by itself. A row with no exposure denominator
   or no frozen category ontology yields no numerical floor (204); use form 3, or an elicited ambiguity set under
   form 1. Illustration [DESIGN inputs; `planning/review/R5-sims/P2/e09_good_turing.py`]: splitting one five-event
   mechanism of 20 surprise events into five labels raises n₁/N from 0.30 to 0.55. Under exact IID sampling (50 draws
   from a Zipf(1.1) law on 200 mechanisms), n₁/N fell below the true missing mass in 49.5% of 20,000 samples. A detected-only record never sees a mechanism that is never
   detected, however long it runs.
3. **A flip margin with probability `NotStated`** [DESIGN]: the smallest registered perturbation that changes the
   decision, computed locally, reported with its perturbation geometry (units, distance and admissible coordinates;
   §26.6 computes it). It is the honest default when no reference class is verified. A D-28-qualified
   `FlippingUnknown` adapter can supply the same interface after parity on the local fixtures. Parity target:
   `fs_evidence::FlippingUnknown` [FACT, frankensim `crates/fs-evidence/src/uncertainty.rs:847` @ `93cb0d8678`].

Ensemble Claims share one realisation index, drawn from keyed Philox streams (scenario, family, index), so one weather
draw drives demand, linepack and fuel coherently across engines [DESIGN]. Philox serves reproducibility and
statistical quality, not secrecy: its authors' documentation says the Random123 generators "are intended for use in
statistical applications and Monte Carlo simulation" and "are **not** suitable for use in cryptography or security"
[FACT; Random123 documentation, random123.com/releases/docs, read 2026-11-28]. Where a hidden draw, or a PIT
randomization a forecaster could anticipate, must stay unpredictable, the cryptographic PRF supplies the
unpredictable draws. For reproducible Philox draws derive per-domain and per-event keys from the OS CSPRNG root
using keyed BLAKE3. Verify the actual keys after truncation so that hidden and observable domains share no key
at any counter. Keep PIT randomization unavailable to the forecaster until its registration commits. The
computational threat model in §35.3–§35.5 governs (AM-44).

### 10.3 Pipeline reference classes

[FACT, cited sources; counts marked "planning quickie, single run" were one run each in the Brenner work]

| ID | Population | What it says | Status |
|---|---|---|---|
| REFCLASS-CAPEX-PIPE | Interstate pipeline capex outturn ÷ certificate estimate | MVP: $3.5B estimated, $7.85–9.6B outturn, a ratio of 2.2–2.7 (B3); ACP cancelled (B3) | Population source (FERC 157.20 cost reports) unverified, OPEN-CORE-9 |
| REFCLASS-INSERVICE-SLIP | Certificated projects' in-service delay | MVP, ACP, Keystone XL permit and litigation chains (B3) | Anecdotes only; not yet a distribution |
| REFCLASS-S5-HAZARD | §5 initiations | FERC opened six §5 investigations from estimated ROEs on Form 2 and Form 501-G (B5 W3; E106) | Usable for L5 |
| REFCLASS-INCIDENT-GT | Significant onshore gas transmission incidents | About 61 a year on about 300,000 miles, so about 0.20 per 1,000 mile-years (B2 W3) | Vintage-stamped (INV-SAFE-09) |
| REFCLASS-LAUF | Annual system LAUF on Form 2 | Closes by construction for about 95% of filers, a reporting-convention census (MOR C020); about 37% negative in every year (B5, planning quickie, single run) | Filing residual, NL-15 |
| REFCLASS-FLOW-PERSIST | CER daily key-point throughput | Monchy, 7,578 daily observations: persistence error median 7.7% at 1 day, 27.4% at 30 days (B2 Q5, planning quickie, single run); Viking at Emerson I (SYS-GAS-2, provisional: OPEN-VIKING-HEAT, frozen fallback roster OPEN-SYS-GAS-2-FALLBACK): persistence MAPE 8.81% at 1 day, 60.40% at 30 days (B7 D-14 series summaries) | Replay quarterly releases under the matched ObservationOperator and recompute headroom, power, raw counts and n_eff as-of (§36.5; AM-45). The null every flow forecast must beat; D-14's headroom screen admits a family when 1-day MAPE > 3% or 30-day > 10% |
| REFCLASS-CPM-DETECT | Liquids leak detection by CPM, by spill size | Detected: 1% under 5 bbl, 10% at 5–50, 33% at 50–500, 59% at 500 bbl and above (B6) | Gym LDS calibration |
| REFCLASS-OIL-INDEX | Oil index NOPR vs final | RM26-6: −1.42% proposed, −0.55% final (B5 W1) | One case; L5 only |

**A `REFCLASS-` row is a ReferenceClass record** [DESIGN; AM-40]. Before a row can supply an ε or a catch-all
floor, it names:
- the sampling unit and the exposure denominator;
- the category ontology and its version;
- the discovery and reporting process;
- the population and the time regime;
- the assumptions under which a missing-mass estimator is usable, including what it assumes about undetected
  categories.

The ontology version is frozen before the outcomes its estimate uses. Re-labelling after an observed result, such as
splitting one mechanism into incident-specific labels, creates a new version that re-registers. Estimates from
surprise-selected and all-exposure records are scoped separately. A discovery-process estimate, of how much novelty
the reporting process has yet to surface, stays distinct in the evidence graph from a physical-frequency estimate.
Until a row records these fields it supplies no ε and no floor, and form 3 is the default (OPEN-CORE-19).

### 10.4 The forecast ledger

A forecast earns calibration only if it was committed before its outcome could be known [DESIGN; B2 §8.10; D-26]. A
`ForecastRegistration` (`fc_`) is a versioned canonical record that freezes: target (subject, quantity, support);
resolution source (locator and rule, for example "CER key point Monchy, gas day 2027-03-15, the first vintage
published", a frozen resolution-vintage rule); horizon; issue time; observed cadence; the comparator (a persistence or
consensus baseline); the **estimand** (below); the **full predictive distribution** (not only an interval), with its
declared representation and elicited object (§10.5); the scoring rules named in advance;
the reference class; author (`agent:<model>@<version>`, a person, or `engine@<rev>`); world; the UTC **target-period
start**, information cutoff and input anchor; and the preregistered **first-disclosure** source search, identity rule
and time-evidence rules, with any documented publication schedule as evidence available at issue. Forecast and
comparator use the same frozen information set. The resolution record later appends the earliest matching
disclosure's evidence and the verified cutoff through §50.8's resolution manifest, without rewriting the registration. Freezing a cutoff timestamp at issue was rejected: the first posting can be early, late or found only later, so it would either break the commitment or
let an early disclosure count.

**Blinded commitment and independent receipt** [DESIGN, D-26; B7 F54, F64].
- Before a family's first registration it pins its receipt authority and verification policy: for an RFC 3161 TSA,
  the accepted identity, policy, certificate chain and trust anchors; for a public append-only log, its identity,
  verification key and an independently trusted checkpoint.
- `register` draws a fresh 256-bit nonce from the OS CSPRNG, commits `cmt = BLAKE3("fpline.fc.v1" ‖ nonce ‖ canonical
  record)` and obtains the receipt over `cmt` alone. The receipt is verified at receipt time under the pinned policy:
  for a TSA, signature, timestamping-certificate purpose, chain and revocation, message imprint, time and any request
  nonce; for a log, inclusion, consistency with the pinned checkpoint and independent time evidence for the signed
  inclusion checkpoint. An unverifiable receipt or trust anchor is rejected, and that registration never counts.
- The ledger is append-only and hash-chained over commitments; record and nonce stay in the named internal ledger.
  Public records carry only `cmt` and nonidentifying proof metadata (OPEN-NAMING-PUBLIC, D-12), because an unblinded
  hash of a low-entropy record could be searched back to a named system. Authorized reviewers receive record, nonce,
  receipt and resolving source, recompute `cmt` and verify the receipt; no outcome counts for M2 or T8 before then.

**When a forecast counts** [DESIGN, D-26; B7 F67, F76]. The receipt's latest supported time must be strictly earlier
than both (a) the **target-period start**, the first instant whose realized value the target measures, and (b) the
**first-disclosure cutoff**, the earliest verifiable public disclosure of the same registered target observation:
its original posting, a public mirror or the resolving release. The information cutoff must also precede (a). A
commitment made after the target period has begun is a **nowcast**: kept, scored in its own column and never counted
for M2 or T8 (B2 T8). Counting a nowcast, or any forecast whose precedence is unproven, is FPLINE-REF-608.
- *Cutoff evidence.* (a) is preregistered in UTC: a NAESB gas day starts at 9:00 a.m. CCT (§9.2), so gas day
  2027-03-15 starts at 14:00 UTC (CDT). (b) uses the provider's publication timestamp in UTC; a documented UTC release
  date alone gives 00:00 UTC that date, and a date in another documented zone gives its earliest supported local
  midnight in UTC. If date, zone, release sequence or precision is uncertain, the earliest defensible cutoff meets
  the latest defensible receipt time, and the observation is withheld unless strict precedence is proved. The
  publication evidence and cutoff used are attached to the resolution record. An observation-period label, a first
  fetch, `availability_time` (§9.6) or a local commit time never establishes first public release. Separately, the
  audit verifies that the information cutoff precedes the target-period start and the commitment, and bounds the
  logged input view and the baseline (§9.7).
- *Identity rule.* Each family preregisters its source-channel search and the rule matching a disclosure to the target
  by quantity type, system or point, target period and applicable cycle or revision. A later snapshot or archive of
  the same observation does not restart the clock. An earlier preliminary estimate or a different cycle is a
  disclosure only if it already discloses the exact registered observation. For Monchy, the pipeline's EBB scheduled
  quantity is another quantity type and sets no cutoff; the first CER CSV carrying the row does, and a re-download
  does not move it. Preserve the evidence search and resolving vintage in §50.8's manifest. If an earlier matching
  disclosure is verified later, append the corrected proof disposition under the same cutoff rule. Retain the
  registered target value and previous score history, and use §36.3's existing schedule, fallback and withholding
  rules for dependent comparisons.
- No edits and no withdrawals. A forecast whose resolution source fails becomes `Void{reason}`, and void rates are
  reported per author, so a forecaster cannot select which forecasts get scored. Where arms are compared, R1 AM-11
  governs omissions (D-26): every enrolled arm is scored on the same frozen eligible schedule, a date without a valid
  on-time forecast scores the arm's pre-cohort verified fallback, independently anchored at the common cutoff
  (§33.7, §36.3). Report the fallback share. An outcome-source failure removes the date for every arm under a rule
  frozen before submissions.
- Shadow registered forecasts (§6.4) and Ratebase forecasts (a Form 2 line, due April 18 after its year, 260.1(b)(2),
  eCFR) are ordinary registrations. Ratebase registers internally from M0; the scored public record is M2 (D-12). A
  Form 2 line counts only if committed before its reporting year begins (in the filer's documented zone, else the
  earliest defensible instant). MOR C092's Q4-only and year-to-date options for 2026 targets (about 75% fixed by
  public 3-Q data) postdate both starts, so they are nowcasts; counted Ratebase targets begin with calendar-2027 lines
  committed before 2027, or Q4-only targets committed before October 1.
- **Prospective skill only** (D-26). Past LLM outputs and hindcasts (any run on realised hours or throughput) are
  never skill (255); a family under 35 independent eligible resolutions a year stays descriptive (B2 T7). Sources:
  CER, FERC, EIA, and EBB after OPEN-EBB-HARVEST.
- **Open rounds** [TARGET, M2; IW-14]. Weekly rounds on families naming no US pipeline (RQ-EIA storage change,
  RQ-CER key points, RQ-IDX July multiplier and PPI-FG), each closing before its targets' period start and
  first-disclosure cutoff and paired with its same-anchor first-vintage baseline and pre-anchored fallback (§36.3, INV-DATA-16),
  scored against N-PERSIST and N-CLIM, internal with ≥ 8 design-diverse arms until the owner decides (OPEN-GYM-6,
  OPEN-GYM-7). They feed GATE-GYM-VALIDITY-01: after six months of prospective registrations, for a matched forecast
  family only, ≥ 8 prospectively enrolled claim-roster candidates (§36.5; reference and benchmark-only arms excluded, mixed-roster values
  descriptive; R1 AM-04), observed ρ ≥ 0.5 and the lower endpoint of a two-sided 90% interval above zero under the
  preregistered procedure for dependence, ties and multiplicity (B7 F56, F64). GATE-RQ-01 classifies each family as
  `candidate` (≥ 35 independent eligible resolutions per year at the family level, D-26) or `descriptive` (§36.4, §36.7).

**Estimands: prediction versus intervention qualification** [DESIGN; R5 E-05]. Every registration freezes one
`Estimand`:

| Estimand | What it targets | Qualified by |
|---|---|---|
| `ObservableOutcomeForecast{target}` | A public or sealed observable, such as a CER key-point flow | `PredictionQualification`: proper scores and calibration (§10.5–§10.6) |
| `IncumbentActionForecast{actor, action_family}` | What an actual party will do, such as whether the pipeline posts an OFO | `PredictionQualification` |
| `InterventionOutcome{action}` | The outcome under a specified action | `InterventionQualification` |
| `PolicyValue{policy}` | The value of following a policy | `InterventionQualification` |
| `IndividualCounterfactual{unit, action}` | One unit's outcome under an action it did not take | `InterventionQualification`, usually only as bounds |

A causal estimand (the last three) also records its intervention, target population, horizon, the actual treatment or
action, information set, identification assumptions, action support, interference assumptions and estimator. Its
resolution state is `observed`, `model_conditional{model}`, `partially_identified{bounds}` or `unidentified{reason}`;
the arrival of a real outcome is not enough. `InterventionQualification` rests on action evidence inside the declared
action support:
- a randomized or explicitly designed action contrast. In the gym this is the paired-world common-random-number
  contrast, which is `model_conditional` on the sealed world family. For real assets it is a designed or
  human-mediated trial (Part IV);
- or an observational estimate with its identification assumptions and verified overlap. Unsupported overlap returns
  Manski-style bounds (NL-6's declared fallback) or `unidentified`.

A `PredictionQualification` never substitutes for an `InterventionQualification` (NL-23, 223). The recommendation and
forecast receipts stay linked and are scored separately (§36.3). The registered estimand is part of the frozen record,
so changing the actual action never changes it. Offering a recommendation and adopting it are different
interventions, so each has its own estimand. Part IV's causal response laboratory (R5 X-02) builds on these types;
its qualification adds confounded historical action selection, poor overlap and post-action covariates.
Fixtures (GATE-CORE-17) [TARGET]:
- an OFO-posting forecast resolves as an `IncumbentActionForecast`;
- a proposed but unexecuted OFO receives no observed-effect credit (223);
- randomized action evidence qualifies an explicitly scoped `InterventionOutcome`;
- an observational estimate with unsupported overlap returns bounds or `unidentified`;
- a changed actual action leaves the registered estimand unchanged.

### 10.5 Proper scores, and why coverage alone is banned (D-21)

The registered scores are proper losses: lower is better, and a forecaster minimises its expected loss by reporting
its true belief (the interval score is proper for its two quantiles) [DESIGN; standard formulas]:

- CRPS(F, y) = ∫ (F(x) − 1{x ≥ y})² dx = E|X − y| − ½·E|X − X′|. For F = N(μ, σ²) and z = (y − μ)/σ:
  CRPS = σ·[z·(2Φ(z) − 1) + 2φ(z) − 1/√π].
- Interval (Winkler) score at level 1 − α: S = (u − l) + (2/α)(l − y)·1{y < l} + (2/α)(y − u)·1{y > u}.
- Brier: (p − o)². Log loss: −log p(y), with a typed infinite loss when p(y) = 0; each family preregisters its
  distribution family and how infinite losses are handled. A floored −log max(p(y), p_min) is not proper (for a true
  p below the floor, reporting 0 has lower expected loss than reporting p), so it appears only as a labelled diagnostic.

Each registration declares its prediction representation and the object each score elicits [DESIGN; R5 E-12;
AM-43; §33.7 owns the score schema and refusal 617]. CRPS needs a finite first moment and a full CDF,
an exact representation or a certified numerical integration. Carry both reports’ error bounds into the contrast.
A finite pinball score elicits its registered quantile levels with shared strictly positive finite weights. Winkler
elicits the equal-tailed interval, strictly when both quantiles are unique. For N(0, 1) at y = 0, CRPS =
2φ(0) − 1/√π = (√2 − 1)/√π ≈ 0.2336949773 (rounded display; use the closed form for comparison), while twice the median’s pinball loss is 0. At y = 0.7 an equal-weight average
over a nonuniform 100-level grid gives 0.344 against exact CRPS 0.4216 [FACT about the computation;
`planning/review/R5-sims/P2/e12_crps_quantile.py`].

Coverage is a diagnostic, never a ranking. B2 found that a forecaster publishing [0, 10³⁰] reached coverage 1.000
against an honest 0.802, and passed franken_mining's ≥ 0.70 coverage threshold [FACT, B2 Q2; the threshold is at
`fmine-gen/src/harness.rs:347`, not in fmine-calib; planning quickie, single run]. That exploit is E-WIDE in the gym
battery. Precedent: mining's `fmine-gen/tests/gate_plumb_e5.rs` scores CRPS and Winkler with a width-inflation
negative control on `gaussian_crps` (`fmine-calib/src/lib.rs:98`) [FACT, read 2026-11-27]. Gym comparisons follow
D-21 as §33.5–§33.6 state it once: paired ΔV, interval G with a proved H_hi, and the both-run rule (`OPEN-GYM-STAT-1`).
Annual fuel-level and compressor-energy claims require the N0–N3b null battery on D-14's frozen pp. 508–509 panel (KILL-PHYS-NULL, 220). Response claims require a separate InterventionQualification (§34.9, §13.7; AM-37).

**Worked example 10-A.** Inputs are [DESIGN] illustrations; the arithmetic is a planning computation, single run. At
a border receipt point the outcome for a gas day is 2.45 Bcf/d.
- An honest 80% interval [2.10, 2.40] misses. Winkler = 0.30 + 10 × 0.05 = **0.80**. A wide interval [0, 10] covers.
  Winkler = **10.0**. Coverage rewards the wide interval; the proper score punishes it.
- CRPS with N(2.25, 0.12²) is **0.137**. With an over-dispersed N(2.25, 2.0²) it is **0.475**. With an over-confident
  N(2.25, 0.02²) it is **0.189**. Both distortions lose.
- An OFO forecast at p = 0.15 that resolves "issued" scores Brier 0.7225 and log 1.897; climatology p = 0.05 scores
  0.9025 and 2.996.

### 10.6 Calibration, surprise monitors and decision-sufficiency certificates

`calibration_score` is computed by NL-8 from resolved registrations at the claim's own support, or carried to it by an
NL-4 transport receipt (§7.4), and is 0 while Uncalibrated. Monitors run on resolved forecasts and raise surprise;
none retrains anything [DESIGN]:

| Monitor | Watches | Mechanism |
|---|---|---|
| Coverage | Interval hit rate vs nominal | Allocate α_coverage to this monitor, with any joint PIT claim sharing the combined allowance (§10.6, E.13). A local Bernoulli mixture confidence sequence with its registered conditional-coverage assumptions, admitted only on 1-step-ahead, non-overlapping forecasts whose conditional hit probability given the past is the nominal level under H₀. Overlapping h-step forecasts are reported descriptively, or split into h disjoint resolution streams (issue dates ≡ k mod h) with a proved within-stream conditional law, alarming when any stream reaches h/α_coverage (Ville per stream with a split level). An average of the stream e-values is tested only at one preregistered time, and continuous monitoring of an average needs a common-filtration proof (R1 AM-10) [DESIGN]. Parity target for a later D-28 adapter: `fs_eproc::BernoulliMixtureCs` [FACT, frankensim `crates/fs-eproc/src/bernoulli.rs:68`] |
| PairwiseRace | Model A vs model B on a shared loss | A local sequential comparison with a named loss span and null contract; it refuses losses outside the span, and unqualified monitoring stays descriptive [DESIGN]. Parity target for a later D-28 adapter, on the same fixtures: `fs_eproc::PairwiseRace` [FACT, `crates/fs-eproc/src/lib.rs:171`] |
| NullRace | Model vs persistence, or vs fuel ∝ throughput | PairwiseRace against REFCLASS-FLOW-PERSIST and D-10's null |
| GasDayPit (new) | Location and dispersion drift of daily forecasts | Use the sequential conditional PIT under the registered joint model (Rosenblatt). Independently randomize CDF jumps with the registered reproducible generator (INV-SUB-25 and §35.5). ψ_loc = tanh(z/2), ψ_disp = tanh((z² − 1)/2) − c₀, z = Φ⁻¹(u), and c₀ = E[tanh((Z² − 1)/2)] ≈ −0.07484806175927663 for Z ~ N(0, 1). For u ∈ (0, 1), the mathematical images are (−1, 1) and [tanh(−1/2) − c₀, 1 − c₀). At u = 0 and u = 1 use the mathematical limits without clipping u, giving closed ranges [−1, 1] and [tanh(−1/2) − c₀, 1 − c₀]. Use outward score enclosures [−1, 1] and [−0.387270, 1.074849]. The exact admissible stake intervals are [−1, 1] and [−1/(1 − c₀), −1/(tanh(−1/2) − c₀)]. [−0.930364, 2.582183] is a six-decimal inward subset of the dispersion stake interval. Generate documentation and clipping code from one numerical contract. Register a clip with an inward margin, and test the implemented factors at z = 0, the u endpoints and the build's floating-point saturation points. For the mathematical scores, [−0.9, 0.9] gives minimum factors 0.1 for location and 0.032637 or 0.651458 for dispersion at λ = −0.9 or +0.9. For an implemented score, certify nonnegative factors and the conditional null mean in the registered filtration, accounting for the PIT generator and finite arithmetic. If a predictable bound bₜ certifies \|E[ψₜ \| past]\| ≤ bₜ, use a conservative evaluation of (1 + λₜψₜ)/(1 + \|λₜ\|bₜ), including factor arithmetic error. Without a certificate the stream is descriptive. Any alternative conditional discrete/mixed score needs its own centering and stake certificate. For each process multiply its certified factors with predictable inward-clipped aGRAPA stakes. Allocate Σ_j α_j ≤ α_PIT across both components and all admitted resolution streams (equal split: 2/α_PIT for one stream, 2h/α_PIT per process across h proved staggered streams). A joint PIT + Coverage claim charges both to one shared α allowance (R1 AM-10; AM-42) [DESIGN] |
| CUSUM, AOA, Staleness, Conformal | Level shifts; inputs outside the area of applicability; overdue inputs; distribution-free intervals | As MP §10 |

**Worked example 10-B.** Inputs are [DESIGN] illustrations; the arithmetic is a planning computation, single run. An
80% interval family has 62 hits in 90 gas days (68.9%). The Bernoulli mixture e-value
e = B(k + 1, n − k + 1) / (0.8ᵏ · 0.2ⁿ⁻ᵏ) is 2.7, below the alarm level 1/α = 20 at α = 0.05. If the hit rate stays
at 68.9%, e reaches 20.2 at n = 150 (103 hits) and the monitor alarms. Unlike a fixed-sample p-value, the e-value may
be checked every gas day without inflating false alarms.

**Surprise becomes a case, not a retrain** [DESIGN]. An alarm opens an `InvestigationCase` (`inv_`) whose triage is
one of: a KU parameter shift (recalibrate through a registered recipe); a structural gap (add a model to the set); or
UU becoming KU (name the mechanism, add or revise a `REFCLASS-` row, and re-register). Each outcome is a reviewed
record. **Unknown knowns** are reported as a set difference: the authority records relevant to a subject that the
Claim's provenance never consulted, such as a posted outage the flow model ignored.

**Worked example 10-C: a capex decision on a flip margin.** Inputs are [DESIGN] illustrations. An expansion has a
present value of contracted revenue of $1.65B against an estimated capex of $1.20B. REFCLASS-CAPEX-PIPE is
unverified, so the card states the flip margin: the decision flips if outturn ÷ estimate ≥ 1.375, with probability
`NotStated`. MVP's ratio of 2.2–2.7 (B3) is shown beside it as an anecdote, not as a probability.

**Decision-sufficiency certificates and adversarial world search** [DESIGN; R5 E-17, X-03; a planned, separately gated
capability]. Refusing to name an unidentified cause is correct. Refusing to help choose a next action that holds up
in every admissible world wastes what the system does know. A `DecisionSufficiency` certificate (`dsc_`) names:
- the admissible world set W. Each world satisfies the registered data-fit, physical, legal-possibility and complexity
  constraints, under the `AmbiguityContract` the certificate cites (§10.2);
- the action set, which always includes do-nothing, and its hard feasibility constraints;
- the value functional, with digests of the functional and of the constraint set;
- for the selected action a*, the lower bound min_{w∈W} [V(a*, w) − max_{b≠a*} V(b, w)] on its advantage over every
  relevant alternative.

If that bound is positive, the certificate is a scoped invariant-action result: a* is preferred throughout W, and the
mechanism is not claimed identified (104 still refuses the attribution). Otherwise the record returns the
optimal-action set and the uncertainty dimensions, a partition of W, that separate its members. A changed value
functional or hard constraint invalidates the certificate by digest. A newly admitted adverse world forces
re-evaluation and can revoke it. A decision record cites a certificate from its existing flip-margin and VOI entries
(§26.2, §26.6), so D-41's common header is unchanged.

- **Decision-focused VOI.** The unresolved partition is the target of §26.5's VOI. An observation earns decision value
  only by shrinking the action set or establishing a material margin, net of its cost and delay; entropy reduction is
  a secondary column. P-23's experiment-design compiler (§14.19) and X-02's experiment planner (Part IV) consume the
  same partition: a certificate applies when an action is already justified across W, and the compiler prices the
  observations when it is not.
- **Adversarial world search (X-03).** Part IV's WorldChallenge service (§31.9; R5 E-19) searches a registered family of
  alternatives for a world that reverses a*, and the certificate fixes what counts as admissible. A discovered
  counterexample is a result that revokes or narrows the certificate. A search that finds nothing within its budget is
  a scoped result for its declared world class and budget, never a proof that no counterexample exists. Adaptive
  discoveries enter a later frozen challenge panel, never the confirmation panel of a completed release, which keeps the
  discovery/confirmation boundary (611).

**Worked example 10-D: a certificate without a cause** ([DESIGN] inputs in $k; arithmetic in
`planning/review/R5-sims/P2/e17_decision_sufficiency.py`). A 0.2% monthly imbalance fits three worlds equally: a
common receipt-meter bias, a physical loss, or an accrual that reverses. Against a shared meter bias the loss level is
not identifiable (§14.9). The actions are a0, do nothing; a1, witness-calibrate the receipt meter and then survey only
if the meter clears; and a2, an untargeted survey first.

| Action | Bias | Leak | Timing |
|---|---|---|---|
| a0 | 0 | −300 | 0 |
| a1 | 500 | −150 | −190 |
| a2 | −150 | −250 | −150 |

- Over W₁ = {bias, leak}, a1 is certified with a lower advantage bound of 100, although the cause stays unidentified.
  An observation that only separates bias from leak carries 1 bit at a 50/50 prior, yet its EVPI for this decision
  is 0.
- Admitting the timing world revokes the certificate. The optimal-action set becomes {a0, a1}, separated by timing
  versus {bias, leak}. Under an illustrative uniform prior, a test that separates timing has EVSI 63.33, equal to the
  EVPI, against 13.33 for a bias test.
- With no survey crew available within the horizon, the old certificate is invalid, and the set over W₁ becomes
  {a0, a1}.

**Qualification, dependencies, milestones, retirement and OPENs** [TARGET].
- *Stage 1 (E-17, and X-03 on finite world sets).* Certificates over registered finite world sets, starting from the
  §14.9 confounding fixture and a small action set, evaluated exhaustively over every admissible bias, loss and timing
  decomposition. Dependencies: the local worst-case and flip-margin primitives (M0), §26.5–§26.6 VOI and flip
  margins (M1), §14.9's E2 posteriors in gym world v1 (M2), and the applicable `AmbiguityContract` (INV-CORE-31; GATE-CORE-18, BD-193). Earliest M3. GATE-CORE-20 gates the capability
  itself, and no milestone's existing acceptance depends on it.
- *Stage 2 (X-03 search).* Constrained search over compressor maps, defect dependence, reporting selection, tariff
  applicability and market response. It depends on the qualified WorldChallenge service (§31.9, `wcx_`; E-19), whose
  GATE-GYM-CHALLENGE-01 battery supplies GATE-CORE-21, and on the families it varies. Earliest M5, gated by
  GATE-CORE-21; §31.9's discovery-lane pilot at M4 certifies nothing.
- *Retirement.* Stage 1 is withdrawn, leaving flip margins and VOI only, if any certificate on the planted battery
  survives a planted admissible reversing world. Stage 2 is withdrawn if a reported counterexample violates its
  registered constraints, or if its planted-reversal miss rate exceeds the registered tolerance in two successive
  releases. Stage 1 stands without stage 2.
- *OPENs.* OPEN-CORE-17 sets the plausibility and complexity budget that admits a world. OPEN-CORE-18 decides whether a
  certificate may appear in a Live-advisory artifact. Under its default, `sufficiency run` (compute) and
  `sufficiency show` (read of an eligible certificate in scope) are Gym and Shadow only. Either Live call
  refuses with FPLINE-REF-305. An owner-authorized Live `show` may inspect an eligible certificate within the
  recorded read scope under §44.3. Production stays in Gym or Shadow. An approved Live advisory carries the
  D-02 flags and world-set scope.

### 10.7 Agent surface, hooks, invariants and tests for §10

Verbs: `fpline forecast register|show <fc_>`, `fpline forecast resolve <fc_>` (prepare; checks the opening, receipt
and both cutoffs, then records a counted or a nowcast score), `fpline calibration show <family>`, `fpline monitor
list`, `fpline case start` and `case show <inv_>`, `fpline refclass show <id>`, `fpline sufficiency run <decision>
--worlds <set>` (compute; stage 1, M3) and `fpline sufficiency show <dsc_>` (read). Gym hooks: sealed truth resolves
forecasts; the forecast skill column of D-21 is a vector of proper scores per family; the exploit battery (E-WIDE, E-HORIZON and the rest, B2)
must score worse than an honest reference. Public-data hooks: the reality track resolves registrations against CER
CSVs, eLibrary orders, Form 2/6 filings, EIA and PHMSA incident data, and the EBB archive once approved (D-13, E102).

| ID | Invariant |
|---|---|
| INV-CORE-22 | Only registered forecasts are scored. One counts only when its blinded commitment opens and its verified independent receipt's latest supported time is strictly earlier than both the target-period start and the first-disclosure cutoff; any later commitment is a nowcast, scored separately and never counted. |
| INV-CORE-23 | Every decision-facing Claim carries exactly one admissible UU term. A catch-all h₀ never falls below the documented floor its verified `REFCLASS-` row records; that floor is a design choice informed by a scoped estimate, never a Good–Turing guarantee. An ε names its `AmbiguityContract`, and an unbounded contract yields no number. |
| INV-CORE-24 | Rankings use strictly proper scores only. Coverage is diagnostic. |
| INV-CORE-25 | Calibration is computed from resolved registrations at the claim's own support, or carried by an NL-4 transport receipt from such a record, and never entered by hand. |
| INV-CORE-26 | No monitor alarm retrains a model silently. Every change goes through an `InvestigationCase`. |
| INV-CORE-30 | Every `ForecastRegistration` freezes one `Estimand`. A `PredictionQualification` never qualifies an intervention, policy-value or counterfactual estimand (NL-23). |
| INV-CORE-31 | A `DecisionSufficiency` certificate names its world set, action set, hard constraints, value functional and ambiguity contract. It never claims the mechanism identified, and a changed functional, a changed constraint or an admitted adverse world re-evaluates it. |

| Gate | Test | Threshold [TARGET] | Milestone |
|---|---|---|---|
| GATE-CORE-12 (`M0/internal`, `M2/public`; P7 §52.3) | Commitment audit over all counted forecasts: recompute `cmt` from record and nonce, verify the receipt under the pinned policy, check the frozen input view and (a) and (b) of §10.4; seeded late, unverifiable-receipt, later-found earlier matching disclosure, snapshot-restart, wrong-identity and later-input comparator cases | 100% of currently counted forecasts pass; all planted invalid cases, including a previously counted receipt invalidated by earlier disclosure evidence under §50.8, are uncounted; zero nowcasts counted | M0 (internal), M2 (public record) |
| GATE-CORE-13 | Loss orientation and expected loss on pinned analytic finite-distribution fixtures (calibrated honest, wide, over-confident and zero-mass reports; interval level and units compared); deterministic sharpness and refusal controls (§51.8); then E-WIDE and over-confidence exploits vs an honest forecaster | Exact direction and zero-mass dispositions on every analytic fixture; the calibrated honest report minimizes expected proper-score loss; planted sharpness/refusal controls fail their declared predicates; each exploit is judged by its DefenseContract under KILL-GYM-HACK (§34.6; AM-36); forecast scores name their representation and elicited object, use a shared registered scoring rule and propagate certified numerical error (§33.7; AM-43) | M1 toy (class `record`); M2 full battery (§52.3, §55.5) |
| GATE-CORE-15 | Monitor false alarms over N ≥ 1,000 null runs | Clopper–Pearson upper bound ≤ α | M2 |
| GATE-CORE-16 | KA-CORE-04: Gaussian CRPS, Winkler and Brier closed forms, score representation, tied and flat quantiles, malformed arrays and joint numerical score error (§33.7, AM-43) | Closed forms agree to 10⁻¹². Schema, discrete/mixed and near-threshold error fixtures pass §52.3 | M0 |
| GATE-CORE-17 | Estimand fixtures (§10.4): an OFO-posting forecast, an unexecuted OFO, randomized action evidence, unsupported overlap, a changed actual action | Each resolves under its registered estimand; zero observed-effect credit for an unexecuted action (223); unsupported overlap returns bounds or `unidentified`; zero estimand changes after registration | M2 |
| GATE-CORE-18 | UU contracts (§10.2–§10.3): an unbounded-loss fixture; finite-support fixtures against enumeration of Q, including a constrained moment family, direct mixture CVaR and an undefined ratio; a shared-world pairwise case against per-action worst cases; a mechanism outside the declared domain; an ontology change; a label split after the result; surprise-selected and all-exposure records; a row with no denominator | Unbounded detected with its cause and no number; agreement with enumeration to 10⁻¹²; dominance and maximin results reported under their own labels; structural expansion required; a new `REFCLASS-` version on an ontology change; post-result splits refused; separately scoped estimates; no numerical floor without a denominator (204); every worst-case margin names its contract | M2 |
| GATE-CORE-19 | KA-CORE-05: GasDayPit certified score enclosures, inward stakes, endpoint and saturation checks, and finite-arithmetic conditional mean (§10.6, AM-42) | Old endpoints that can give negative factors are refused. Both implemented processes have positive factors and conditional factor mean ≤ 1 under the registered null | M2 |
| GATE-CORE-20 | Certificate battery (§10.6, stage 1): an unidentified cause with an invariant best action; two observationally equivalent worlds with opposite best actions; an added admissible adverse world; a changed utility or constraint; a high-entropy measurement with zero decision value | A certificate issued; the unresolved set returned; the certificate revoked; the certificate invalidated by digest; zero decision value assigned; zero certificates surviving a planted reversing world | M3 |
| GATE-CORE-21 | Adversarial world search (§10.6, stage 2) on §31.9's GATE-GYM-CHALLENGE-01 battery (E-19): planted structural failures with good annual fit, physically impossible attacks, observationally equivalent worlds with reversed action effects, repeated adaptive search against a confirmation panel | Planted reversals found within budget at the registered rate; impossible worlds rejected; equivalent reversed worlds surfaced; evidence fit reproducible; zero confirmation-panel reads (611) | M5 |

Milestones [DESIGN, D-12]: the forecast ledger and proper scores are M0 (Ratebase). The scored preregistered public
record (D-26), monitors, calibration records, the reality track and open rounds are M2. Reference classes are added
as their sources are verified; until then UU uses a flip margin. Estimands, the UU contracts and the GasDayPit
numerical contract land with the scored record at M2. Certificates follow at M3 at the earliest and the world-search
pairing at M5 at the earliest (§10.6); each is gated by its own gate, and no milestone's existing acceptance
depends on either.

### 10.8 Open items raised by Part II (collected in §54)

| ID | Question | Default until answered |
|---|---|---|
| OPEN-CORE-1 | **Against D-01's wording.** Many effect families (nominations, releases, filings) have no 49 CFR "qualified individual". | Accepted at assembly: the role the operator's `RoleRegistry` designates (§6.6) |
| OPEN-CORE-2 | Does Part 358 bind AI agent principals? (D-05; owner and counsel; MOR C041) | Walls enforced as if it does; OPEN-SOC-AI default: gym physics, no real-world SoC claim |
| OPEN-CORE-3 | Which regulation anchors `custody_transfer_certified`? No measurement rule was fetched. | Flag kept (D-02); anchored in Loss #1 |
| OPEN-CORE-4 | Is `tariff_effectiveness_claim` needed as a tenth flag? (MOR C118) | Closed: ADR-LEAD-01 adopts it as the tenth flag (§6.5) |
| OPEN-CORE-5 | NAESB WGQ v4.0 cycle times were checked only through Orders 809, 587-AA and 587-AB and one current tariff (MOR C072). | Table of §9.3 |
| OPEN-CORE-6 | Does 358.7(h)(2)(ii)'s exclusion for information "necessary to maintain or restore operation of the transmission system" cover gas emergencies? | Only through a recorded `EmergencyExchange` channel, retained five years |
| OPEN-CORE-7 | Is EPSQ prorated over 24 hours or the actual gas-day length on DST days? | Per-tariff parameter; gym uses actual hours |
| OPEN-CORE-8 | **Against D-08's generalisation.** "6 + 3 months" is verified on one tariff only. | Accepted at assembly: a per-tariff, per-version `CorrectionWindow` LegalFact; without the governing text, 6 + 3 is a labelled `Assumed` sensitivity and binding close determinations are held (§9.5) |
| OPEN-CORE-9 | Source and access for REFCLASS-CAPEX-PIPE (FERC 157.20 cost reports) | Flip margin |
| OPEN-CORE-10 | Does advice an operator adopts fall under 192.631(b)(5)? (MOR C125) | Nothing controller-facing (D-04) |
| OPEN-CORE-11 | Is an agent-prepared anomaly evaluation a covered task under 192.801(b)? | Treated as one in Live drafts |
| OPEN-CORE-12 | Where does `Reported` sit in the evidence order? | Between `Measured` and `ModelledCalibrated`; `Derived` is not a rung (§7.2) |
| OPEN-CORE-13 | May any Live family release without a per-effect token, for example by standing approval? (MOR C003) | Per-effect tokens only |
| OPEN-CORE-14 | B3 proposed commercial-legal refusals in 6xx, which spine S3 gives to the gym. | Closed: moved to 7xx, with the B3 map in §7.6 |
| OPEN-CORE-15 | The P3d and P5 drafts both claim parts of 500–559. | Closed: 500–509 §40–§41, 510–529 §25, 530–559 as §7.6 allocates |
| OPEN-CORE-16 | What does a court vacatur do to rates already collected? | Exposure Claim stays open until counsel rules |
| OPEN-CORE-17 | Which plausibility and complexity budget admits a world into a certificate's world set or a WorldChallenge search? (R5 E-17, X-03) | Registered finite world sets only; no search-expanded set certifies |
| OPEN-CORE-18 | May a decision-sufficiency certificate appear in a Live-advisory artifact? (R5 E-17) [OPEN] | Default Gym and Shadow only for both actions. See §54.4 for the owner-gated, scoped Live read and §10.6 for the rendering rule. |
| OPEN-CORE-19 | Which reference classes have a sampling model that supports a missing-mass estimate? (R5 E-09) | None; UU uses a flip margin (form 3) |
