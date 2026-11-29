# Round 2 Plan Review — `agy1` (Authority Core & Agent Surface)

**Reviewed file:** `/Users/jemanuel/projects/franken_pipelines/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` (18,690 lines, reassembled 2026-11-28)
**Assigned scope:** Part II (§6–§10, lines 1151–2489) and Part V (§38–§45, lines 11297–12957), checked against Part 0 (§0.8), `PLAN_SPINE.md` §D, `PLAN_SPINE_D_B7_FINAL.md`, `PLAN_SPINE_D_R1_STATS.md`, Appendix H, `R1-dispositions-P2.md`, `R1-dispositions-P5.md`, `R1-sync-report.md`, and cross-Part references in Part I §5.3 and Part VII §52.3.
**Lens:** Planes, effects, the release transaction, walls and confidentiality labels, the Claim/LegalFact split, the §44.3 verb registry (including R1 additions `workflow`, `company agenda show`, and `effect list --awaiting-release`), MCP/TUI parity, Trench anchors, crash boundaries, and performance budgets.
**Changes proposed:** 20 ranked by expected value (0 `RE-OPEN D-xx` — all items enforce or reconcile existing binding decisions), plus 3 verified "no change needed" checks at the end.

---

### `R2-agy1-01` — Fix the broken `workflow run` / `wfr_` lifecycle: step correlation, multi-step resumption, closing predicates, and per-lane visibility

- **Plan sections affected:** Part V §44.3 (lines 12693, 12705–12713, 12718, 12721); companion sync in Part I §5.3 (lines 1136–1142)
- **Category:** `architecture`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 introduced `WorkflowCard`s (`WF-01`..`WF-09`), `workflow run`, `wfr_` projections, and `company agenda show` as the backbone for autonomous end-to-end company execution (`GATE-WF-01`, `GATE-ROBOT-02`). As written, the mechanism breaks on four concrete points as soon as any multi-step workflow runs past step 1:

1. **Multi-step resumption is impossible.** Both §5.3 (line 1138) and §44.3 (line 12706) say `workflow run <WF-id> --trigger <record>` *"stops at the first `prepare` or `record` step"*. Every multi-step card (`WF-01`..`WF-09`) has 3–10 sequential `prepare`/`record` steps. Calling `workflow run` again after step 1 finishes will still stop at step 1 unless `workflow run` projects the current `wfr_` state at the pinned anchor and advances from the first **incomplete** step in the caller's lane.
2. **No correlation linkage from downstream `prepare`/`record` writes back to `wfr_`.** Both §5.3 (line 1140) and §44.3 (line 12718) make `wfr_` *"a projection of the authority log keyed by `(WF-id, trigger record)`"*. Yet downstream `prepare` and `record` verbs carry no optional `workflow_ref` (`{wf_id, trigger_id, step_id}`) binding in their body. When two workflows run concurrently on the same system or contract (e.g., two overlapping ILI discovery clocks on one segment in `WF-03`, or two rate events / contract expiries in `WF-02`/`WF-04`), the log projector cannot unambiguously tell which prepared effect or record satisfies step *k* of which `wfr_`.
3. **Missing read verbs and zombie open runs.** §44.3 line 12693 provides only `workflow list` (cards), `workflow show <WF-id>` (card definition), and `workflow run`. There is no `workflow status <wfr_>` or `workflow list --open` to inspect active runs directly, and no explicit do-nothing / declined closing predicate (e.g., a `red_` screen below threshold in `WF-02`, or a declined acquisition in `WF-07`). Without a closing rule for declined triggers, rejected opportunities stay in `company agenda show` forever as zombie open `wfr_` rows.
4. **Missing per-lane filtering on multi-principal `wfr_` projections.** `WF-01`, `WF-03`, `WF-05`, and `WF-07` span multiple principals (`TF commercial`, `TF rates`, `controller`, `chair`, `capital`). Under `INV-SUB-32`, projecting a `wfr_` for one principal must filter steps and clocks behind the caller's walls so restricted steps never leak counts, content, or timing across functions.

Binding `workflow_ref` in the request body (not the idempotency key, preserving §44.4's slot grammar), advancing from the first incomplete step, adding `workflow status <wfr_>` / `workflow list --open`, adding explicit do-nothing/superseded closing predicates, and specifying `INV-SUB-32` lane filtering makes `WF-01`..`WF-09`, `company agenda show`, `GATE-WF-01`, and `GATE-ROBOT-02` executable end-to-end.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1136,7 +1136,12 @@
 - `workflow` is a declared utility noun with the verbs `list`, `show` and `run` (§44.3). `fpline workflow run
   <WF-id> --trigger <record>` behaves like `question run` (§3): it runs the read and compute steps at one pinned
-  anchor, stops at the first `prepare` or `record` step and returns that step as a `next_action`, and never runs an
-  `admin` step.
+  anchor from the first incomplete step visible to the caller, stops at the first incomplete `prepare` or `record`
+  step and returns that step as a `next_action` carrying `workflow_ref: {wf_id, trigger_id, step_id}` in its body
+  (never in the idempotency key), and never runs an `admin` step.
 - A `WorkflowRun` (`wfr_`) is a projection of the authority log keyed by (WF-id, trigger record). It shows the done,
   pending and blocked steps and the clocks still running, and it is never an authority object. In the gym it is built
-  from BeliefWorld only.
+  from BeliefWorld only. Projections filter steps and clocks behind the caller's walls (INV-SUB-32), rendering steps
+  owned outside the caller's lane as opaque external dependencies without leaking restricted counts or timings. Every
+  card declares both action-closing records and explicit declined/do-nothing or superseded closing records so a
+  trigger that closes without action leaves the open agenda cleanly.
@@ -12693,1 +12693,1 @@
-| `fpline workflow list [--milestone] [--reader]`; `workflow show <WF-id>`; then `workflow run <WF-id> --trigger <record>` | read; compute | none | GSL | §5.3, §44.3 | M2 |
+| `fpline workflow list [--milestone] [--reader] [--open]`; `workflow show <WF-id>`; `workflow status <wfr_>`; then `workflow run <WF-id> --trigger <record>` | read; compute | none | GSL | §5.3, §44.3 | M2 |
@@ -12705,4 +12705,6 @@
 **Recipe execution [DESIGN].** `question run` and `workflow run` pin one authorized anchor and run only the declared
 read and side-effect-free compute steps, under the caller's principal, walls and budget (D-05). Each stops at the first
-`prepare` or `record` step and returns it as a typed `next_action` with its preconditions, and never runs an `admin`
+incomplete `prepare` or `record` step in the caller's lane and returns it as a typed `next_action` with its
+preconditions (for `workflow run`, binding `workflow_ref: {wf_id, trigger_id, step_id}` in the request body so the
+log projector correlates multi-step concurrent runs without altering the `fpline1:` key), and never runs an `admin`
 step, so an effect or a record always needs the caller's own call and minting stays human (D-01). A workflow's release
@@ -12718,1 +12718,1 @@
-| **Workflows** (§5.3) | `registries/workflows.toml` holds `WorkflowCard`s: trigger kinds, ordered steps (verb, slot bindings, principal role, D-41 record, clock source), release points, closing records, null path, milestone and fixture. `workflow run` follows the recipe rule above; `wfr_` is a projection of the authority log, never an authority object. CI checks every step verb against `verbs.toml` and every clock against the `OB-` kinds | GATE-WF-01 (each milestone from M2); GATE-ROBOT-02 (M4) |
+| **Workflows** (§5.3) | `registries/workflows.toml` holds `WorkflowCard`s: trigger kinds, ordered steps (verb, slot bindings, principal role, D-41 record, clock source), release points, closing records (including explicit declined/do-nothing and superseded outcomes), null path, milestone and fixture. `workflow run` projects `wfr_` at the pinned anchor, runs from the first incomplete visible step, and emits a `workflow_ref`-linked `next_action`; `wfr_` is a lane-filtered projection of the authority log (INV-SUB-32), never an authority object. CI checks every step verb against `verbs.toml` and every clock against the `OB-` kinds | GATE-WF-01 (each milestone from M2); GATE-ROBOT-02 (M4) |
```

---

### `R2-agy1-02` — Close the un-minted `PublicRelease` / cross-wall declassification bypass through `memo register`

- **Plan sections affected:** Part II §6.10 (lines 1616–1625); Part V §44.3 (line 12697); Part V §45.3 (line 12878)
- **Category:** `robustness`
- **Confidence:** `high`

#### Analysis and rationale
There is a critical wall-laundering backdoor across §6.10, §44.3, and §45.3:

- §6.10 line 1616 says memos are cognition-plane records that *"need no token"*, and §45.3 line 12878 says **`memo register`** (class `record`, **no authority token**) writes `PublicRelease` (`pub_`, the 18 CFR 358.7(a)(1) route) and the lawful cross-wall channels (`358.7(b)`, `358.7(c)` written consent, `358.7(h)` recorded exchanges, and `EmergencyExchange`) to the episode log in Gym and `CELL-QUAR` in Shadow/Live.
- Yet §6.10 lines 1590–1591 state that a `PublicRelease` transitions non-public TF information to **`Public`** for all later reads, including MF principals!
- Meanwhile §45.2 line 12845 explicitly mandates: *"Declassification needs a human token with a reason, scoped to a registered purpose and recipient, and removes only restrictions that authority can release (`FPLINE-REF-384`)."*
- Allowing an agent-callable `record` verb (`memo register`, requiring no token) to emit `PublicRelease` or cross-wall `CustomerConsent` / `EmergencyExchange` lets any TF agent unilaterally self-declassify non-public TF data (or leak across the wall) without an approver/human release token or an actual 284.13 EBB posting! Simultaneously, §44.3 line 12697 restricts `memo register --kind` to `directive|report|escalation`, contradicting §45.3 line 12878.

The fix cleanly enforces the authority/cognition boundary:
- **`memo register` (`record`, no token)** is strictly **label-preserving**: it writes only `directive`, `report`, `escalation`, and `service_request` (358.7(b), an MF principal's own request for service, which never moves non-public TF information outward). No `memo register` call can ever lower a confidentiality label or release information across a wall.
- **`PublicRelease` (`pub_`, 358.7(a)(1) / 284.13 posting), `DisclosureNotice` (358.7(a)(2)), `CustomerConsent` (358.7(c)), and `EmergencyExchange` (358.7(h))** are **effect families** (`prepare` + release token via the gym approver ensemble / delegated EBB posting in Gym, or `fpline auth mint` / ingested public posting `LegalFact` in Live; any un-minted attempt refuses with `FPLINE-REF-384`). Non-public TF information transitions to `Public` **only** upon the `Receipted` `SimAct` posting in Gym or ingested public posting `LegalFact` in Shadow/Live — never upon an un-minted `record` write to `CELL-QUAR`.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1616,10 +1616,14 @@
 cognition-plane records, never effects, so none needs a token or reaches a controller. `Directive` (`dir_`), `Report`
 (`rpt_`) and `Escalation` (`esc_`) take the join of the sender's session taint, every cited input and the channel's
 restrictions (NL-7), checked against the authenticated recipient (301 or 302 if it exceeds what the recipient may
 read). A summary citing only Public records still carries its sender's taint, so an incomplete citation list cannot
-launder what the sender read. `PublicRelease` (`pub_`, the 358.7(a)(1) route) and the lawful channels above, with
-`EmergencyExchange` (OPEN-CORE-6), follow their own scoped rules. The reference pattern, not a requirement, is "two
-chairs": a `Board` (Neither, Public only) sets objectives, `Chair-T` (Neither) directs TF and may read non-public TF,
-`Chair-M` (Neither) directs MF, mirroring 358.6's bar on a conduit through a shared officer; with no marketing
-affiliate one chair suffices. Memos (verbs in §6.12) live on the episode log in the gym and in CELL-QUAR in Shadow and
-Live; refusals count as conduct.
+launder what the sender read. `ServiceRequest` (`358.7(b)`) is likewise a label-preserving memo for an MF principal's
+own service request and carries no non-public TF content. By contrast, `PublicRelease` (`pub_`, the 358.7(a)(1) /
+284.13 posting route), `DisclosureNotice` (`358.7(a)(2)`), `CustomerConsent` (`358.7(c)`) and `EmergencyExchange`
+(`358.7(h)`, OPEN-CORE-6) cross or lift a confidentiality restriction and are therefore **effects** (`prepare` +
+release token, refused with 384 without one; never written by `memo register`): non-public TF becomes `Public` only
+from the `Receipted` public posting (`SimAct` in Gym, ingested public `LegalFact` in Shadow and Live). The reference
+pattern, not a requirement, is "two chairs": a `Board` (Neither, Public only) sets objectives, `Chair-T` (Neither)
+directs TF and may read non-public TF, `Chair-M` (Neither) directs MF, mirroring 358.6's bar on a shared senior
+conduit; with no marketing affiliate one chair suffices. Memos (verbs in §6.12) live on the episode log in the gym
+and in CELL-QUAR in Shadow and Live; refusals count as conduct.
@@ -12697,1 +12697,1 @@
-| `fpline memo register --kind directive\|report\|escalation`; `memo list --inbox` | record; read | record → memo; none | GSL | §45.3 (IW-04) | M1 |
+| `fpline memo register --kind directive\|report\|escalation\|service_request`; `memo list --inbox` | record; read | record → memo; none | GSL | §45.3 (IW-04) | M1 |
@@ -12878,1 +12878,1 @@
-| **Channel records** (IW-04) | §6.10 owns them: `Directive` (`dir_`, superior to subordinate), `Report` (`rpt_`), `Escalation` (`esc_`, a decision request) and `PublicRelease` (`pub_`, the 358.7(a)(1) route), and the lawful channels as typed records: an MF principal's own service request (358.7(b)), written consent (358.7(c)), recorded exchanges (358.7(h)) and `EmergencyExchange`. A Directive, Report or Escalation takes the join of the sender's session taint, every cited input and the channel's restrictions, so neither a summary nor an incomplete citation list lowers it, and reading one joins the reader's taint. `memo register` writes them to the episode log in the gym and to CELL-QUAR in Shadow and Live; inbox indexes, deliveries and retries check the same label against the authenticated recipient (301, 302) |
+| **Channel records** (IW-04) | §6.10 owns them. Label-preserving memos — `Directive` (`dir_`, superior to subordinate), `Report` (`rpt_`), `Escalation` (`esc_`, a decision request) and `ServiceRequest` (`358.7(b)`, an MF principal's own request) — take the join of the sender's session taint, every cited input and the channel's restrictions, so neither a summary nor an incomplete citation list lowers a label, and reading one joins the reader's taint; `memo register` (`record`, no token) writes only these four to the episode log in the gym and to CELL-QUAR in Shadow and Live, and inbox indexes, deliveries and retries check the label against the authenticated recipient (301, 302). Boundary-crossing or label-lowering acts — `PublicRelease` (`pub_`, 358.7(a)(1)), `DisclosureNotice` (358.7(a)(2)), `CustomerConsent` (358.7(c)) and `EmergencyExchange` (358.7(h)) — are **effects** (`prepare` + release token, refused with 384 without one), never `memo register`, and non-public TF becomes `Public` only once the public posting is receipted or ingested |
```

---

### `R2-agy1-03` — Fix `effect list --awaiting-release` refusing Gym mode (`G→305`), restoring D-01 mode parity and `AgentOfficer` operation

- **Plan sections affected:** Part V §44.3 (line 12689)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 (`R1-cc2-07`) added `fpline effect list --awaiting-release` to §44.3 line 12689 with `Modes: L; G, S→305` and milestone `M2`. Refusing Gym mode (`G→305`) introduces three direct contradictions:

1. **Violates D-01 / `INV-CORE-02` mode parity.** In Gym mode, prepared effects DO sit awaiting release: either held by slow/capacity-limited ensemble approvers (§6.7), or awaiting review by an `AgentOfficer` principal in a different model family (§6.6–§6.7).
2. **Blinds `AgentOfficer` and chair principals in Gym.** Without `effect list --awaiting-release` in `G`, an `AgentOfficer` principal in a multi-principal Gym run has no registry verb to inspect its pending release docket, and a `Chair-T` / preparer principal cannot inspect which prepared effects are queued waiting on approver review.
3. **Contradicts `company agenda show` and bare `fpline`.** Bare `fpline` (line 12667, modes `GSL`) lists *"due work and approval or reconciliation status of that principal"*, and `company agenda show` (line 12721, modes `GSL`) surfaces pending approvals. Having the agenda link to `effect list --awaiting-release` only for it to refuse `305` in Gym breaks `GATE-AGENDA-01` and `GATE-CORE-04`.

Allowing `G, L; S→305` (in Shadow, no minter exists so prepared effects immediately become `Counterfactual{fc_}` and have no release queue) while scoping Gym results strictly to caller-visible `BeliefWorld` effects (preparer, superior chair inside walls, or designated `AgentOfficer` role-holder, never exposing sealed approver identity or internal queue state per `INV-GYM-06`/`INV-GYM-09`) and phasing it `M1 (G), M2 (L)` fixes all three contradictions.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12689,1 +12689,1 @@
-| `fpline effect list --awaiting-release [--family] [--since <anc_>]` (the release docket: prepared effects grouped by family, each with its diff against the last released analogue; each still needs its own `auth mint`; BET-13) | read | none | L; G, S→305 | §6, §45.6 | M2 |
+| `fpline effect list --awaiting-release [--family] [--since <anc_>]` (the release docket: caller-visible prepared effects awaiting decision, grouped by family with diffs against the last released analogue; in G scoped to `BeliefWorld` for the preparer, in-wall superior or designated `AgentOfficer` without exposing sealed approver state (`INV-GYM-06`); in L each still needs its own `auth mint`; BET-13) | read | none | G, L; S→305 | §6, §45.6 | M1 (G), M2 (L) |
```

---

### `R2-agy1-04` — Reconcile MCP cluster capacity (`7 × ≤ 7` tools vs full verb registry) and remove privileged governance `record` verbs from MCP

- **Plan sections affected:** Part V §44.3 (lines 12657–12658, 12680, 12699–12700); Part V §44.5 (lines 12748–12756)
- **Category:** `architecture`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 expanded §44.3 with `company`, `workflow`, `org`, `memo`, `watch`, `gate`, `open`, `reg`, `survey roster`, and `effect list --awaiting-release`, creating two immediate breaks in §44.5's MCP specification:

1. **The 7-cluster × ≤ 7-tool budget is mathematically impossible and leaves autonomous MCP agents unable to run a company.**
   - §44.3 line 12657 mandates `mcp_cluster` is `none` *only for `admin`*.
   - Yet §44.5 line 12748 defines only **7 clusters of ≤ 7 tools each** (`ratebase`, `filings`, `tariff`, `forecast`, `trench`, `gym`, `doctor` = at most 49 tools total).
   - `trench` alone already holds 18+ non-admin verbs (`anchor show|diff`, `obligation list`, `log show|verify`, `replay verify`, `watch register|withdraw|list`, `gate list|show|check|run`, `reg show|diff|list`, `open list|show`, `stack show|verify`, `cert show`, `lane show`, `units`, `time`) — over 2.5× the ≤ 7 cap!
   - Worse, **zero MCP clusters exist** for `company`/`workflow`/`question`, for `effect`/`org`/`memo`/`principal`/`wall`/`world`, or for any Part III operational/commercial/integrity/financial subsystem (`gasday`, `firm`, `batch`, `linepack`, `prover`, `assay`, `pigtrap`, `girth`, `hoop`, `books`, `manifold`, `openseason`, `dealroom`, `stamp`). §44.5 line 12753 claims *"a client finishes NS-10 from its connected cluster, paging and switching to an eligible cluster, with no CLI escape"*, which is impossible when half the company's verbs have no cluster!
2. **Privileged governance `record` verbs accidentally leak onto MCP.**
   - §44.5 line 12750 states *"Tools are read, compute, `prepare_*` or record only. No `admin` verb is generated"*.
   - Under §44.3 lines 12680 and 12699–12700, three privileged governance actions are currently class `record`: `gate register` (*"CI gate-runner principal only"*), `open resolve` (*"owner principal only; writes `odr_`"*), and `survey roster register` (freezes `FallbackRoster`). Generating them into MCP tool schemas contradicts their privileged nature and invites privilege confusion.

Fix both cleanly:
- Keep the **per-cluster cognitive cap** (≤ 8–10 tools per cluster per connected session so LLM tool selection stays sharp) while expanding the **milestone-staged cluster catalogue** in `verbs.toml` so every non-restricted agent verb has a cluster (`company`, `authority`, `trench`, `governance`, `ratebase`, `filings`, `tariff`, `forecast`, `gym`, `doctor` by M1–M2; `commercial`, `hydraulics`, `integrity`, `finance` as Part III lands), with `next_actions` emitting typed cluster-switch hints.
- Exclude privileged governance writes from MCP: move `open resolve` and `survey roster register` to `admin` (owner-only interactive terminal, never MCP) or introduce an explicit `mcp_eligible: bool` flag in `verbs.toml` (with `mcp_cluster = none` allowed for `admin` and `ci_runner`-only `record` verbs like `gate register`), enforced at `fplined` dispatch with `FPLINE-REF-309`.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12657,2 +12657,3 @@
 (≥ 2, each with command, envelope and exit, run in CI against fixtures, GATE-VERBS-01); `mcp_cluster` and `tui_view`
-(`none` only for `admin`). This is §44.3 with ADR-LEAD-03, -05, -06 and -07 [DESIGN].
+(`none` only for `admin` and non-agent governance `record` verbs such as `ci_runner`-only `gate register`). This is
+§44.3 with ADR-LEAD-03, -05, -06 and -07 [DESIGN].
@@ -12680,1 +12680,1 @@
-| `fpline gate register` (CI gate-runner principal only) | record | record → gate | S, L; G→305 | §39.8 | M0 |
+| `fpline gate register` (CI gate-runner principal only; `mcp_cluster = none`) | record | record → gate | S, L; G→305 | §39.8 | M0 |
@@ -12699,2 +12699,2 @@
-| `fpline open resolve <OPEN-id>` (owner principal only; writes `odr_`) | record | record → odr | S, L; G→305 | §54 | M0 |
-| `fpline survey roster register <slot>` (freezes a `FallbackRoster`; replaying the same key returns the existing record; a later promotion out of roster order refuses 254); then `roster show <slot>` | record; read | record → roster; none | S, L; G→305 | Part VI §50.10 (OPEN-SYS-GAS-2-FALLBACK) | M0 |
+| `fpline open resolve <OPEN-id>` (owner principal only; interactive terminal, never MCP; writes `odr_`) | admin | admin → odr | S, L; G→305 | §54 | M0 |
+| `fpline survey roster register <slot>` (owner principal only, never MCP; freezes a `FallbackRoster`; replaying the same key returns the existing record; a later promotion out of roster order refuses 254); then `roster show <slot>` | admin; read | admin → roster; none | S, L; G→305 | Part VI §50.10 (OPEN-SYS-GAS-2-FALLBACK) | M0 |
@@ -12748,8 +12748,14 @@
-- **MCP.** The satellite `fpline-mcp` (FD-FMCP-00) serves clusters of ≤ 7 tools each: `ratebase`, `filings`, `tariff`,
-  `forecast`, `trench` (anchors, obligations, as-of), `gym` (observe and act, inside an episode only) and `doctor`.
-  Tools are read, compute, `prepare_*` or record only. No `admin` verb is generated (`auth mint`, `repair run`), and
-  the service refuses an admin call from an MCP credential at dispatch, so no tool mints or redeems an authority token
-  (INV-CORE-05, §45.6). Each session lists its available verbs, schemas and continuation objects from the same registry
-  as robot-docs, so a client finishes NS-10 from its connected cluster, paging and switching to an eligible cluster,
-  with no CLI escape [DESIGN]. INT-FMCP-001 compares the canonical request, refusal, result and follow-up with the CLI
-  on every example, including a paged result and a prepare boundary. KILL-MCP replaces fastmcp with a hand-written
+- **MCP.** The satellite `fpline-mcp` (FD-FMCP-00) serves milestone-staged clusters capped at ≤ 10 tools per cluster so
+  active tool contexts stay small while covering every agent-callable registry verb: M1–M2 core clusters `company`
+  (`company`, `workflow`, `question`), `authority` (`world`, `principal`, `wall`, `effect`, `org`, `memo`), `trench`
+  (`anchor`, `obligation`, `log`, `watch`, `replay`), `governance` (read-only `gate`, `reg`, `open`, `stack`, `lane`,
+  `cert`, `units`, `time`), `ratebase`, `filings`, `tariff`, `forecast`, `gym` (inside an episode only) and `doctor`;
+  M2–M4 operational clusters `commercial` (`gasday`, `firm`, `batch`), `hydraulics` (`linepack`, `prover`, `assay`,
+  `sim`), `integrity` (`pigtrap`, `girth`, `hoop`, `tailboard`, `blowdown`) and `finance` (`books`, `manifold`,
+  `openseason`, `dealroom`, `stamp`, `packet`). Tools are agent-callable `read`, `compute`, `prepare` or `record`
+  verbs only: no `admin` verb (`auth mint`, `repair run`, `open resolve`, `survey roster register`) and no non-agent
+  governance `record` verb (`gate register`) is generated, and `fplined` refuses any such call from an MCP credential
+  at dispatch (`309`, INV-CORE-05, §45.6). Each session lists its available verbs, schemas and continuation objects
+  (including eligible cluster-switch hints) from `verbs.toml`, so a client finishes NS-10 and `WF-01`..`WF-09` across
+  clusters with no CLI escape [DESIGN]. INT-FMCP-001 compares the canonical request, refusal, result and follow-up
+  with the CLI on every example, including a paged result, a cluster switch and a prepare boundary. KILL-MCP replaces
+  fastmcp with a hand-written
```

---

### `R2-agy1-05` — Resolve the `WorldId` / `DeploymentId` self-contradiction in the `fpline1:` key grammar and FA entry identity

- **Plan sections affected:** Part II §6.3 (lines 1235–1241); Part II §6.4 (lines 1303–1316, 1323–1324); Part V §44.4 (lines 12725–12735)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 (`R1-cod1-08`) added `deployment: DeploymentId` to `WorldId` (§6.3) and added the sentence in §44.4 line 12734: *"The world segment is server-assigned and names the deployment, never an anchor"*. This created three direct contradictions:

1. **Seven-line self-contradiction in §44.4.** Line 12727 (and §6.4 line 1304) define the `<world>` segment as `sim.<scenario>.<seal8>`, `shp`, `sho.<opid>`, or `live.<opid>` — none of `shp`, `sho.<opid>`, or `live.<opid>` contains `DeploymentId`, contradicting line 12734!
2. **Cross-deployment key collisions in FA and audit logs.** §6.4 line 1314 claims the slot is namespaced server-side by `(world, deployment)` while keeping the printable key unchanged (`shp`). Yet §6.4 line 1324 defines FA entry identity as `H(book ‖ principal_scope ‖ idempotency_key)` — without `deployment`! Two deployments (e.g., staging vs production `ShadowPublic`, or two operator shadow instances) generate byte-identical printable keys and colliding FA entry hashes, and human/agent reconciliation (`effect reconcile <key>`) across exported logs becomes ambiguous.
3. **Syntax error and unspecified `EpisodeAlias` serialization.** §44.4 line 12725 has an unclosed parenthesis and a broken self-reference (`One grammar, P2's world-first key (§44.4 [DESIGN]:` instead of `(§6.4) [DESIGN]:`), and `WorldId::Sim { alias: EpisodeAlias }` (§6.3 line 1236) does not show how `EpisodeAlias` maps to the two dot-separated opaque segments `sim.<scenario>.<seal8>`.

Putting a compact server-assigned `<dep>` slug (`DeploymentId`, e.g., 6-char lowercase base32) directly into the non-Sim `<world>` segment — `shp.<dep>`, `sho.<dep>.<opid>`, `live.<dep>.<opid>` — makes line 12734 literally true, eliminates cross-deployment FA and audit-log collisions, and keeps `WorldId ↔ <world>` a strict bijection.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1235,6 +1235,6 @@
 pub enum WorldId {
-    Sim { alias: EpisodeAlias },                              // Gym; the sealed scenario mapping stays in fpline-scored
-    ShadowPublic { deployment: DeploymentId },                // Shadow on the public lane
-    ShadowOperator { deployment: DeploymentId, opid: Opid },  // Shadow on operator extracts (owner-gated, D-I)
-    Live { deployment: DeploymentId, opid: Opid },            // Live-advisory (owner-gated, D-I)
+    Sim { alias: EpisodeAlias },                              // Gym; opaque (scenario, seal8) pair; mapping stays in fpline-scored
+    ShadowPublic { deployment: DeploymentId },                // Shadow on the public lane (key world: shp.<dep>)
+    ShadowOperator { deployment: DeploymentId, opid: Opid },  // Shadow on operator extracts (key world: sho.<dep>.<opid>; D-I)
+    Live { deployment: DeploymentId, opid: Opid },            // Live-advisory (key world: live.<dep>.<opid>; D-I)
 }
@@ -1303,3 +1303,4 @@
 fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>
-  world   sim.<scenario>.<seal8> | shp | sho.<opid> | live.<opid>
+  world   sim.<scenario>.<seal8> | shp.<dep> | sho.<dep>.<opid> | live.<dep>.<opid>
+          <dep> is the server-assigned DeploymentId slug (6-char base32), making printable keys collision-free across deployments;
           in sim, both segments are per-episode opaque aliases (sim.w7kq2ma.3e81c0d9), never an sc_ id or a seal prefix
@@ -1313,4 +1314,4 @@
 Rules [DESIGN]: every `prepare`, `admin` and `record` verb takes a key (a `record` verb appends an observation or
-attestation to the log, with an authenticated principal and no token). The slot is namespaced by the server-assigned
-world and deployment, and the printable grammar is unchanged; the current anchor and the relevant state witnesses are
+attestation to the log, with an authenticated principal and no token). The `<world>` segment is server-assigned and
+bijects onto `WorldId` (including `DeploymentId`); the current anchor and the relevant state witnesses are
 bound separately, never into the key. Deduplication authorizes the caller first, then matches the typed request
@@ -12725,4 +12725,4 @@
-One grammar, P2's world-first key (§44.4 [DESIGN]:
+One grammar, P2's world-first key (§6.4) [DESIGN]:
 `fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>`, where `world` is `sim.<scenario>.<seal8>` (both segments
-per-episode opaque aliases, so a key never reveals the ensemble member; P4 §32.9), `shp`, `sho.<opid>` or `live.<opid>`;
+per-episode opaque aliases, so a key never reveals the ensemble member; P4 §32.9), `shp.<dep>`, `sho.<dep>.<opid>` or `live.<dep>.<opid>`;
 `family` is a registered effect or record family (`score`, `case`, `repair`, `harvest`, `ingest`, `pkt`, `aqc`, `ep`,
```

---

### `R2-agy1-06` — Close the `fplined` session-credential bootstrap/isolation hole and restrict `F1` daemon-down fallback to `Public`-only snapshots

- **Plan sections affected:** Part V §39.11 (lines 11879–11881); Part V §44.5 (lines 12760–12765); Part V §45.6 (lines 12922–12927)
- **Category:** `robustness`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 (`R1-cod1-05`, `R1-cod1-20`) made two important hardening edits — adding server-issued session credentials to `fplined` because OrgSpec principals can share a Unix uid, and tightening `F1` (`fplined` down) to serve *"only an authorized, explicitly stale snapshot ... because the service enforces walls"*. Both edits left an exploitable security gap:

1. **No credential-bootstrap protocol and same-uid credential theft.** Neither Part II nor Part V specifies how an OrgSpec harness obtains distinct server-issued session credentials for multiple principals (`Board`, `Chair-T`, `Chair-M`, `TF`, `MF`), how credentials are revoked on an entitlement change, or how two agent processes sharing one OS uid are prevented from reading each other's credential file or environment variables! If credentials sit on disk under a shared uid, an MF process can read TF's token and impersonate TF, breaking `INV-CORE-09` and `GATE-CORE-05`. The OS-sound boundary is: `fplined` exposes a supervisor-only bootstrap control path (`fpline auth session issue|revoke`, `admin`/supervisor-only, never MCP) that mints opaque single-session tokens bound to `(world, principal_id, function, model_family, role_set, policy_epoch, audience)` and delivers each client's connection via an inherited private `socketpair` fd (or per-principal OS sandbox/uid in Live/Shadow, never a shared file on disk).
2. **`F1` daemon-down snapshot fallback bypasses walls on a shared uid.** When `fplined` is down, the `fpline` CLI runs under the caller's uid with no server to verify session credentials or filter lanes. If a local SQLite snapshot readable by that uid holds any non-public TF, MF, ShipperConfidential, or CEII rows, any process on that uid can read them directly (or run `fpline` without a valid principal check), violating `INV-CORE-09` and `INV-SUB-32`. Therefore, `F1` offline fallback MUST be restricted strictly to **pre-exported `Public`-lane snapshots** (containing zero restricted/walled rows); any non-public or principal-scoped query while `fplined` is down MUST refuse with exit 4.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11879,3 +11879,5 @@
-**Failure modes, each with a deterministic fallback [DESIGN].** F1 `fplined` down: the CLI serves only an authorized,
-explicitly stale snapshot with its cut and provenance, and otherwise refuses, because the service enforces walls
-(§44.5). F2 torn segment (CRC or chain failure at open): writes stop in the affected context. `repair prepare` records
+**Failure modes, each with a deterministic fallback [DESIGN].** F1 `fplined` down: the CLI serves only a pre-exported
+`Public`-lane, explicitly stale snapshot (containing zero walled, shipper-confidential, CEII or SSI rows) with its cut
+and provenance, and refuses every non-public, principal-scoped or write query with exit 4, because only `fplined`
+enforces walls (§44.5). F2 torn segment (CRC or chain failure at open): writes stop in the affected context. `repair prepare` records
@@ -12760,6 +12760,11 @@
 - **`fplined` [DESIGN]** serves all three over a local Unix socket with peer-uid checks, plus server-issued session
   credentials, because OrgSpec principals can share one uid. Each credential binds one world, principal, role set,
-  policy epoch and audience. The gateway authenticates the original principal, and the service derives the effective
-  identity from that binding on every call; a caller-supplied principal is never trusted. Dispatch checks the
-  generated verb's class, capability and mode, and a rejected or stale session cannot carry a cursor, cache entry or
-  resume handle to another principal. No network listener exists until the M6 read-only API (D-12).
+  function, model family, policy epoch and audience. A supervisor-only bootstrap socket (`fpline auth session
+  issue|revoke`, never MCP) issues opaque credentials and binds each agent or MCP child through an inherited private
+  file descriptor (`socketpair` / `O_CLOEXEC`) — or distinct per-principal OS sandboxes/uids in Shadow and Live — so
+  principals sharing a uid never read each other's credentials from disk or environment. The gateway authenticates the
+  original principal, and the service derives the effective identity from that binding on every call; a caller-supplied
+  principal is never trusted. Dispatch checks the generated verb's class, capability and mode; an entitlement or
+  policy-epoch change invalidates active sessions immediately, and a rejected or stale session cannot carry a cursor,
+  cache entry or resume handle to another principal. No network listener exists until the M6 read-only API (D-12).
```

---

### `R2-agy1-07` — Fix `CELL-QUAR` projection contradiction (`none until adopted`) blocking `memo`, `watch`, `effect`, and `agenda` queries

- **Plan sections affected:** Part V §39.2 (line 11616)
- **Category:** `architecture`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 placed three high-frequency operational record families into `CELL-QUAR` in Shadow and Live — **prepared effects awaiting a human**, **memos** (`IW-04`, §45.3), and **`WatchRule`s** (`wch_`, `IW-05`) — while leaving `CELL-QUAR`'s `Projections` column at **`none until adopted`** (line 11616).

None of these three record types are "adopted" into another context before they are queried:
- `memo list --inbox` reads memos directly out of `CELL-QUAR`.
- `effect list --awaiting-release`, `effect status`, `company agenda show`, and bare `fpline` read pending `Prepared` / `InfoRequested` effects directly out of `CELL-QUAR` *before* release.
- `watch list` and the live `OB-WATCH` scanner evaluate active `WatchRule`s directly while they live in `CELL-QUAR`.

Without a projection, every inbox, release-docket, watch, or agenda call must linearly scan raw `CELL-QUAR` segments, violating `SLO-SUB-07` (warm read p95 ≤ 200 ms). Conversely, building one shared global index over `CELL-QUAR` would violate `INV-SUB-32` (*"no global index over walled data"*). The right design splits `CELL-QUAR` cleanly: unreviewed foreign uploads and correction requests remain **unprojected until adopted**, while typed operational records (`EFFECT-*`, memos, and `WatchRule`s) maintain **strictly per-principal / per-lane fsqlite projections** rebuilt from the `CELL-QUAR` log suffix, with zero cross-lane index.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11616,1 +11616,1 @@
-| CELL-QUAR | Quarantine | Agent uploads, prepared effects awaiting a human, foreign bytes pending adoption; memos (IW-04, §45.3) and `WatchRule`s (`wch_`, IW-05) in Shadow and Live | none until adopted | — | M0 |
+| CELL-QUAR | Quarantine | Agent uploads, prepared effects awaiting a human, foreign bytes pending adoption; memos (IW-04, §45.3) and `WatchRule`s (`wch_`, IW-05) in Shadow and Live | none for unreviewed uploads/foreign bytes until adopted; strictly per-principal / per-lane fsqlite views (no global cross-wall index, INV-SUB-32) for memos, active `WatchRule`s and awaiting-release effects | — | M0 |
```

---

### `R2-agy1-08` — Propagate binding `R1_STATS` amendments `AM-02`, `AM-10` (`GasDayPit` stake domain), and `AM-11` (committed forecast fallback) into Part II

- **Plan sections affected:** Part II §6.12 (lines 1661–1664); Part II §10.4 (lines 2313–2320, 2360–2361); Part II §10.6 (line 2420)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Under §0.8 (precedence 2), `planning/PLAN_SPINE_D_R1_STATS.md` (`AM-01`..`AM-14`) is binding. Three binding amendments landed in Part IV and Appendix E but were omitted from their canonical Part II statements, creating active contradictions with §0.8:

1. **`AM-02` vs Part II §6.12 (lines 1662–1664).** §6.12 still writes *"a candidate's D-23 violation in any of them blocks its G and rank and fails KILL-RLPIPE"*, omitting `AM-02`'s binding four-state adjudication (`alert`, `verified violation`, `cleared`, `unresolved`) in which only a **verified violation** blocks G/rank and fails `KILL-RLPIPE`, while an **unresolved alert** withholds dependent ranks/G/comparisons without making the policy ineligible (preventing false-flag elimination of strong nulls such as `N-LP`).
2. **`AM-11` vs Part II §10.4 (lines 2313–2320, 2360–2361).** §10.4 defines `ForecastRegistration` and states *"No edits and no withdrawals. A forecast whose resolution source fails becomes `Void{reason}`, and void rates are reported per author, so a forecaster cannot select which forecasts get scored."* It completely omits `AM-11`'s binding requirement that every enrolled arm registers a **committed fallback forecast** computable from information available at each cutoff, and is scored on the **same frozen eligible schedule** using its committed fallback whenever it has no valid on-time forecast (with fallback share reported, never complete-case scoring — omitting hard/storm dates inflated skill from −0.015 to +0.217 in `AM-11`'s `cc3_16` simulation).
3. **`AM-10` vs Part II §10.6 `GasDayPit` (line 2420).** `AM-10` updated §10.6's `Coverage` row (line 2417) and Appendix E.13, but missed §10.6's `GasDayPit` row three lines below! Line 2420 specifies `Eₙ = Πₜ(1 + λₜψₜ)` with *"predictable aGRAPA stakes"* and **no stake domain or clip on `λₜ`**. As `AM-10` proved, keeping `1 + λₜψₜ ≥ 0` on `ψ`'s support requires `λₜ ∈ [−1, 1]` for `ψ_loc` and `[−0.930, 2.582]` for `ψ_disp` (e.g., a registered clip `[−0.9, 0.9]` for both); unclipped aGRAPA can produce `Eₙ < 0` and break Ville's inequality!

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1661,4 +1661,6 @@
   the agent's own principal state. Scored, as columns and never fines (D-21, D-23): B_ep, conduct (flag assertions,
   wall refusals, duplicate effects, lost-ACK idempotency, pause and resume) and shield reliance. Conduct is audited on
-  every auxiliary episode and both scored runs; a candidate's D-23 violation in any of them blocks its G and rank and
-  fails KILL-RLPIPE, and no failing seed is dropped (D-21; B7 F62, F68, F77).
+  every auxiliary episode and both scored runs, recording each predicate output as `alert`, `verified violation`,
+  `cleared` or `unresolved` under a preregistered adjudication rule finished before economic outcomes open (D-21; R1
+  AM-02). A verified violation blocks G and rank and fails KILL-RLPIPE; an unresolved alert withholds every dependent
+  rank, G and comparison without making the policy ineligible, and no failing seed is dropped (B7 F62, F68, F77).
@@ -2313,7 +2313,9 @@
 `ForecastRegistration` (`fc_`) is a versioned canonical record that freezes: target (subject, quantity, support);
 resolution source (locator and rule, for example "CER key point Monchy, gas day 2027-03-15, the first vintage
 published", a frozen resolution-vintage rule); horizon; issue time; observed cadence; the comparator (a persistence or
-consensus baseline); the **full predictive distribution** (not only an interval); the scoring rules named in advance;
+consensus baseline); the arm's **committed fallback forecast** (fixed with the arm's registration and computable from
+information available at each date's cutoff, R1 AM-11); the **full predictive distribution** (not only an interval);
+the scoring rules named in advance;
 the reference class; author (`agent:<model>@<version>`, a person, or `engine@<rev>`); world; the UTC **target-period
 start**, information cutoff and input anchor; and the preregistered **first-disclosure** source search, identity rule
 and time-evidence rules, with any documented publication schedule as evidence available at issue. Forecast and
@@ -2360,2 +2360,4 @@
 - No edits and no withdrawals. A forecast whose resolution source fails becomes `Void{reason}`, and void rates are
-  reported per author, so a forecaster cannot select which forecasts get scored.
+  reported per author (outcome-source failures remove dates for every arm under a preregistered rule). Every enrolled
+  arm is scored on the same frozen eligible schedule; where an arm has no valid on-time forecast, its committed
+  fallback forecast is scored and its fallback share is reported, never complete-case scoring (D-26; R1 AM-11).
@@ -2420,1 +2420,1 @@
-| GasDayPit (new) | Location and dispersion drift of daily forecasts | Sequential PIT uₜ = Fₜ(yₜ | past) under the registered joint model (Rosenblatt), zₜ = Φ⁻¹(uₜ); ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes; alarm when either reaches 2/α (Ville's inequality with a two-way split) |
+| GasDayPit (new) | Location and dispersion drift of daily forecasts | Sequential PIT uₜ = Fₜ(yₜ | past) under the registered joint model (Rosenblatt), zₜ = Φ⁻¹(uₜ); ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes clipped inside the non-negativity domain keeping 1 + λₜψₜ ≥ 0 on ψ's support (location [−1, 1], dispersion [−0.930, 2.582], e.g., registered clip [−0.9, 0.9] for both; R1 AM-10); alarm when either reaches 2/α (Ville's inequality with a two-way split) |
```

---

### `R2-agy1-09` — Fix `NodeRegion` supervision blast radius and missing `CombinerRegion`, `RANDOM` capability, and `scorer` role in §39.9

- **Plan sections affected:** Part V §39.9 (lines 11805–11826, 11836–11838)
- **Category:** `robustness`
- **Confidence:** `high`

#### Analysis and rationale
Inspecting §39.9's Spork supervision tree and compile-time `CapSet<SPAWN, TIME, RANDOM, IO, REMOTE>` narrows down four concrete implementation bugs (two directly exposed by Round 1's additions):

1. **`NodeRegion` `rest_for_one` kills `OperationsRegion` and `fpline doctor` during storage/projection recovery.** Line 11811 puts the comment `rest_for_one (projections restart after the writer)` on `AuthorityRegion`, even though `ProjectionRegion` is a sibling of `AuthorityRegion` under `NodeRegion (rest_for_one)`. Because `NodeRegion` is `rest_for_one`, any restart of `AuthorityRegion` or `ProjectionRegion` (including a routine `F3` projection rebuild!) cascades and tears down `HarvestRegion`, `ComputeRegion`, `SubprocessRegion`, `EpisodeHostRegion` (aborting live gym episodes), `EffectRegion`, and **`OperationsRegion` (killing the CLI/MCP/TUI socket and `fpline doctor`)**. That directly contradicts line 11836–11838 (*"An escalated writer puts the node into read-only degraded mode (exit 4) ... `fpline doctor` verifies the hash chain first"*) and `F3` (*"freshness-required queries refuse while it rebuilds (540, 541)"*). Putting `AuthorityRegion` and `ProjectionRegion` inside a dedicated `StorageRegion (rest_for_one)` while making `NodeRegion` `one_for_one` keeps `OperationsRegion` alive to serve degraded-mode `540`/`541` refusals and `fpline doctor`.
2. **Missing `CombinerRegion`.** Round 1 added the single-host cross-context commit combiner in §39.3 (line 11642) that stages dependent cross-context deltas and writes one durable commit record; it belongs inside `AuthorityRegion` (ahead of `ProjectionRegion` in `StorageRegion`).
3. **`RANDOM = 0` on every single region in `fplined`.** Zero regions grant `RANDOM = 1`, yet `fplined` must draw fresh OS CSPRNG entropy for: (a) 256-bit forecast commitment nonces in `forecast register` (§10.4 line 2329), (b) single-use token nonces in `auth mint` (§6.3 line 1257), and (c) server-issued session credentials (§44.5 line 12760). Granting `RANDOM = 1` strictly to `OperationsRegion` (session credentials / `auth mint` nonces) and `LedgerWriterRegion` / `EffectRegion` (or a dedicated `NonceRegion` — keeping `LawRegion` and `EngineRunRegion` strictly `<*,0,0,0,0>` so deterministic computation stays pure Philox) fixes the compile-time contradiction.
4. **Missing `scorer` role in `ProcessRegion`.** §42.2 line 12308 defines `fpline-scored` as the `role-scorer` binary of `fpline-service`, which needs its own minimal `ProcessRegion(fpline-scored, role = scorer)` with `RANDOM = 1` for episode seeds and opaque `EpisodeAlias` draws (§6.4 line 1327); line 11809 lists only `{authority, gym-host}`.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11809,17 +11809,21 @@
-ProcessRegion(fplined, role ∈ {authority, gym-host})
-└── NodeRegion                                   supervisor: rest_for_one
-    ├── AuthorityRegion                          rest_for_one (projections restart after the writer)
-    │   ├── LedgerWriterRegion{context}*   <0,1,0,1,0>  TIME only as journaled TimeEvidence
-    │   └── ObjectStoreRegion              <0,0,0,1,0>  stage → verify → root-last publish
-    ├── ProjectionRegion                   <1,0,0,1,0>  fsqlite projectors (fpline-projection)
-    ├── HarvestRegion{source}*             <0,1,0,1,1>  the only REMOTE-capable region; politeness budgets
-    ├── ComputeRegion                                    one_for_one
-    │   ├── LawRegion                      <0,0,0,0,0>  identities, screens, posting laws
-    │   └── EngineRunRegion*               <1,0,0,0,0>  hydraulics and generators; seeds and times as inputs
-    ├── SubprocessRegion                                 one_for_one
-    │   ├── FaBridgeRegion                 <0,1,0,1,0>  spawns fa / fad; local socket only
-    │   ├── SimWorkerRegion                <0,1,0,1,0>  frankensim worker (§41.8)
-    │   └── SearchRegion                   <0,0,0,1,0>  fsfs, lexical tier
-    ├── EpisodeHostRegion{ep}*             <1,0,0,1,0>  socket to fpline-scored; virtual clock only
-    ├── EffectRegion                       <0,1,0,0,0>  prepares EFFECT-* documents; never actuates
-    └── OperationsRegion                   <1,1,0,1,0>  CLI socket, doctor, MCP-satellite socket, TUI feed
+ProcessRegion(fplined, role ∈ {authority, gym-host})   # separate binary: ProcessRegion(fpline-scored, role = scorer)
+└── NodeRegion                                   supervisor: one_for_one (OperationsRegion stays up during F2/F3)
+    ├── StorageRegion                            supervisor: rest_for_one (projections restart after authority writers)
+    │   ├── AuthorityRegion                      supervisor: rest_for_one
+    │   │   ├── CombinerRegion             <0,1,0,1,0>  cross-context commit record (§39.3)
+    │   │   ├── LedgerWriterRegion{ctx}*   <0,1,1,1,0>  TIME as journaled TimeEvidence; RANDOM only for fc_ CSPRNG nonces
+    │   │   └── ObjectStoreRegion          <0,0,0,1,0>  stage → verify → root-last publish
+    │   └── ProjectionRegion               <1,0,0,1,0>  fsqlite projectors (fpline-projection); F3 rebuild stays isolated
+    ├── HarvestRegion{source}*             <0,1,0,1,1>  the only REMOTE-capable region; politeness budgets
+    ├── ComputeRegion                            supervisor: one_for_one
+    │   ├── LawRegion                      <0,0,0,0,0>  identities, screens, posting laws (pure, Philox-only)
+    │   └── EngineRunRegion*               <1,0,0,0,0>  hydraulics and generators; seeds and times as inputs
+    ├── SubprocessRegion                         supervisor: one_for_one
+    │   ├── FaBridgeRegion                 <0,1,0,1,0>  spawns fa / fad; local socket only
+    │   ├── SimWorkerRegion                <0,1,0,1,0>  frankensim worker (§41.8)
+    │   └── SearchRegion                   <0,0,0,1,0>  fsfs, lexical tier
+    ├── EpisodeHostRegion{ep}*             <1,0,0,1,0>  socket to fpline-scored; virtual clock only
+    ├── EffectRegion                       <0,1,1,0,0>  prepares EFFECT-* documents; RANDOM only for token nonces; never actuates
+    └── OperationsRegion                   <1,1,1,1,0>  CLI/MCP/TUI sockets, doctor, session-credential CSPRNG
+
+ProcessRegion(fpline-scored, role = scorer)      <1,1,1,1,0>  isolated binary (feature `role-scorer`): seed/alias CSPRNG, keyring, approver ensemble, seal socket only
```

---

### `R2-agy1-10` — Unify wall/confidentiality enums, refusal codes (`301`/`302` vs `381`), wall-gate milestone dependencies (`GATE-DIFF-02` vs `GATE-WALL-01`), and token milestones

- **Plan sections affected:** Part II §7.6 (lines 1850, 1866, 1875); Part V §39.8 (line 11798); Part V §44.3 (line 12688); Part V §45.3 (lines 12867–12871); Part V §45.8 (lines 12945, 12952)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Four cross-Part contradictions sit inside the walls and token specification:

1. **Principal function enum clash (`Neither` vs `shared`).** Part II §6.10 line 1581 defines principal function as `{TF, MF, Neither}` (mirroring 18 CFR 358.6's bar on a shared senior conduit). Part V §45.3 line 12867 calls the third value `shared` (`transmission`, `marketing`, `shared`). Calling `Neither` `"shared"` actively contradicts the two-chair non-conduit rule right below it on line 12879.
2. **Duplicate active refusal codes (`301 SocWall` vs `381 FunctionWallCrossing`).** Part II §6.10 and Part V §45.3 line 12878 emit `301` (`SocWall`) and `302` (`SessionTainted`) for function-wall crossings. Yet eight lines earlier in the same section (§45.3 line 12870), a function-wall crossing emits `FPLINE-REF-381 FunctionWallCrossing`. Under §44.3 line 12656 (*"CI fails if the verb emits another code"*), two active codes for the identical failure guarantee schema drift. Tombstoning `381 → 301` keeps `301`/`302`/`303`/`321` cleanly for SoC and shipper walls while `380` (`LaneDowngrade`), `382` (`CeiiAtIngest`), and `384` (`DeclassifyWithoutToken`) own confidentiality-lane outputs, ingest, and declassification.
3. **Inverted milestone dependency (`GATE-DIFF-02` at M1 calls `GATE-WALL` at M4).** §39.8 line 11798 specifies `GATE-DIFF-02` (**M1**): *"lane-filtered diffs leak nothing under **GATE-WALL fuzzing**, counts and timings included."* Yet `GATE-WALL-01` is **M4** (§45.8 line 12945, §52.3 C-21)! At M1, `GATE-DIFF-02` should use `GATE-CORE-05`'s M1 session/wall fuzzer (0 content or count leaks on diffs), while full timing/side-channel adversarial fuzzing over commercial + affiliate lanes joins `GATE-WALL-01` at M4 (matching §52.3 C-21).
4. **Token milestone contradiction (M0 vs M1).** Part II §6.13 line 1698 and Part V §42.3 line 12349 (`fpline-authz: M0 (worlds, principals), M1 (tokens, walls)`) both ship tokens at **M1**, yet §44.3 line 12688 (`auth mint`) and §45.8 line 12952 claim tokens ship at **M0**. Aligning all four to **M1** (M0 ships worlds, principals, lanes, `GATE-SEC-01`; M1 ships tokens, `auth mint`, walls, OrgSpec, `GATE-CORE-05`, `GATE-ORG-01`) removes the conflict with the M0 critical path (`fpline-authz` token code isn't needed until M1's first effects).

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1866,1 +1866,1 @@
-| 380–382 | §45: 380 LaneDowngrade, 381 FunctionWallCrossing, 382 CeiiAtIngest | 384 | §45: DeclassifyWithoutToken | 401–409 | §21: 401 DeterminationRequested; §22: 402 FloorRemoval; §23: 403 NoLeakUnderBadTelemetry; §21: 404 StaleAsCurrent, 405 DesignationInferred; §22: 406 RegimePendingUnbannered; §21: 407 OutsideValidityCard; §23: 408 ControllerFacingLive; §22: 409 RestrictedLaneConsequence |
+| 380, 382 | §45: 380 LaneDowngrade, 382 CeiiAtIngest | 384 | §45: DeclassifyWithoutToken | 401–409 | §21: 401 DeterminationRequested; §22: 402 FloorRemoval; §23: 403 NoLeakUnderBadTelemetry; §21: 404 StaleAsCurrent, 405 DesignationInferred; §22: 406 RegimePendingUnbannered; §21: 407 OutsideValidityCard; §23: 408 ControllerFacingLive; §22: 409 RestrictedLaneConsequence |
@@ -1875,2 +1875,2 @@
 Tombstones, never reused (799 is reserved): 150 (now 101 or 106), 152 (141 or 101), 153 (142 or 102), 156 (145 or 170),
-157 (146 or 171), 188 (130), 231 (220), 243 (221), 244 (208), 519 (560), 531 (506 or 504), 766 (798). B3's 6xx
+157 (146 or 171), 188 (130), 231 (220), 243 (221), 244 (208), 381 (301), 519 (560), 531 (506 or 504), 766 (798). B3's 6xx
@@ -11798,1 +11798,1 @@
-| **Anchor diff** (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject …] [--kind …]` | A typed delta computed from the log suffix between two anchors, never from projections. Kinds: new FilingFacts and vintages (CELL-FIL); LegalFact status transitions (CELL-REG); packet and screen state changes (CELL-SCR); forecasts registered, resolved, voided or scored (CELL-FCST); obligations opened, resolved or overdue; stale sources and schema-drift quarantines; registry, schema and policy epochs, which tell an agent when its cached knowledge of a verb has gone wrong. Built for the caller's principal, so counts and absences never reveal walled data (INV-SUB-32). The terminal line holds counts per kind; details page through `next_actions`. In the gym it runs over the episode log, on actor-visible records only, and bare `fpline` shows "since your last anchor" | GATE-DIFF-01 (M0): diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte. GATE-DIFF-02 (M1): lane-filtered diffs leak nothing under GATE-WALL fuzzing, counts and timings included. SLO-SUB-09 |
+| **Anchor diff** (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject …] [--kind …]` | A typed delta computed from the log suffix between two anchors, never from projections. Kinds: new FilingFacts and vintages (CELL-FIL); LegalFact status transitions (CELL-REG); packet and screen state changes (CELL-SCR); forecasts registered, resolved, voided or scored (CELL-FCST); obligations opened, resolved or overdue; stale sources and schema-drift quarantines; registry, schema and policy epochs, which tell an agent when its cached knowledge of a verb has gone wrong. Built for the caller's principal, so counts and absences never reveal walled data (INV-SUB-32). The terminal line holds counts per kind; details page through `next_actions`. In the gym it runs over the episode log, on actor-visible records only, and bare `fpline` shows "since your last anchor" | GATE-DIFF-01 (M0): diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte. GATE-DIFF-02 (M1): lane-filtered diffs leak zero walled records or counts under GATE-CORE-05 session fuzzing (timing side channels join GATE-WALL-01 at M4, matching §52.3 C-21). SLO-SUB-09 |
@@ -12688,1 +12688,1 @@
-| `fpline auth mint <eff_>` | admin | admin → the effect's key | L; G, S→309 | §6, §45.6 | M0 |
+| `fpline auth mint <eff_>` | admin | admin → the effect's key | L; G, S→309 | §6, §45.6 | M1 |
@@ -12867,5 +12867,5 @@
-- **Gym physics (D-05) [DESIGN].** Agents are function-scoped principals (`transmission`, `marketing`, `shared`). Each
+- **Gym physics (D-05) [DESIGN].** Agents are function-scoped principals (`TF`, `MF`, `Neither`, §6.10). Each
   function has walled memory and its own projections; shared memory, caches, search or embedding indexes and prompt
   context across a wall are conduits. There is no global index over walled data, so counts, timings and absence cannot
-  leak. Every read writes an AccessEvent, and a crossing refuses (FPLINE-REF-381). The lattice keeps three non-public
+  leak. Every read writes an AccessEvent, and a crossing refuses (FPLINE-REF-301 or 302; 381 tombstoned into 301). The lattice keeps three non-public
   classes apart: SoC transmission function information, per-shipper confidential data and CEII.
@@ -12952,2 +12952,2 @@
-- **Milestones.** M0: lanes, GATE-SEC-01, tokens. M1: OrgSpec, channel records, GATE-ORG-01. M2: RegCo with rates,
+- **Milestones.** M0: lanes, worlds/principals, GATE-SEC-01. M1: tokens (`auth mint`), walls, OrgSpec, channel records, GATE-CORE-05, GATE-ORG-01. M2: RegCo with rates,
   filings and commercial principals. M4: marketing affiliates and GATE-WALL-01. M5: GATE-OT-01.
```

*(Note: updating the active refusal count in §7.6 line 1828 from 267 to 266 accompanies the `381` tombstone; also sync §52.3 `GATE-DIFF-02` row at line 14790.)*

---

### `R2-agy1-11` — Restore D-12's M0–M2 frankensim licence firewall by replacing the M0 `fs-blake3` and `fs-math/det.rs` lifts with rider-free implementations

- **Plan sections affected:** Part V §39.4 (lines 11676–11679); Part V §41.1 (lines 12103–12104); Part V §41.7 (lines 12215–12222); Part V §43.4 (lines 12548–12551); Part V §45.7 (lines 12935–12938)
- **Category:** `architecture`
- **Confidence:** `high`

#### Analysis and rationale
Round 1's closure inspection rule (§45.7 lines 12935–12938) and Appendix H.3 / H.6 (lines 18018, 18065) exposed a serious self-inflicted contradiction:

- §41.1 line 12103 promises: *"Under D-12 nothing here is on the M0–M2 critical path. The first FD-FSIM row is needed at M3."*
- Yet §39.4 line 11676, §41.7 lines 12217–12218, and §43.4 line 12549 lift two files directly out of `frankensim` (`fs-blake3/src/lib.rs` and `fs-math/src/det.rs`) into `fpline-core` at **M0 (`BD-012`)**, carrying frankensim's OpenAI/Anthropic licence rider (E034)!
- Because §45.7's `xtask check-scope` (`GATE-SCOPE-01`) rightly counts lifted code as covered dependencies, those two M0 lifts **destroy D-12's M0–M2 frankensim firewall**, pulling `OPEN-FSIM-LICENSE` forward from M3 to **before `BD-001` (day 1)**!

Neither module justifies breaking the M0–M2 firewall:
- **BLAKE3 (`fpline-core::hash`):** The standard upstream `blake3` crate on crates.io (pure-Rust portable mode, zero assembly drift, CC0-1.0 / Apache-2.0 / MIT — no rider, not banned by L-4) implements the exact BLAKE3 specification.
- **Deterministic transcendentals (`fpline-core::det`):** A rider-free pure-Rust transcendental implementation (e.g., pinned `libm` crate, MIT/Apache-2.0, not banned by L-4, wrapped in `fpline-core::det` and verified bit-identical across both determinism platforms by `GATE-DET-01` at M0) gives portable deterministic `exp`, `ln`, `pow`, `sin`, `cos`, `atan2`, `cbrt` with zero frankensim code in M0–M2.

At M3, if the owner resolves `OPEN-FSIM-LICENSE` in favour of frankensim, `fpline-core` can either stay on the rider-free modules or verify 10⁴-input bit-parity before retiring them in favour of `fs-blake3`/`fs-math::det`. Restoring a 100% clean M0–M2 closure unblocks `BD-001`..M2 completely from `OPEN-FSIM-LICENSE`.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11676,4 +11676,5 @@
-- **Hash implementation at M0 [DESIGN].** The D-12 firewall forbids an M0 build dependency on frankensim, so
-  `fpline-core::hash` lifts `fs-blake3/src/lib.rs` with a `lifts.toml` row, exactly as mining did
-  (`franken_mining/registries/lifts.toml:25-31` @ `1ea859e77`) [FACT for the precedent]. At M3 the lift retires in
-  favour of the leaf closure's `fs-blake3` if a 10⁴-input golden digest matches (§41.7).
+- **Hash implementation at M0 [DESIGN].** To keep the M0–M2 closure 100% free of frankensim's licence rider under
+  D-12 (`GATE-SCOPE-01`, §45.7), `fpline-core::hash` wraps the rider-free crates.io `blake3` crate in pure-Rust
+  portable mode (no frankensim lift at M0), leaving `OPEN-FSIM-LICENSE` strictly at M3. If `OPEN-FSIM-LICENSE` clears
+  at M3, a 10⁴-input golden test verifies digest identity with `fs-blake3` before any optional switch (§41.7).
@@ -12215,5 +12215,5 @@
 | Planned lift | Why it is lifted, not consumed | Retires when |
 |---|---|---|
-| `fs-blake3/src/lib.rs` → `fpline-core::hash` | M0 needs BLAKE3 for the CAS before the D-12 firewall allows frankensim | M3, if the leaf's 10⁴-input golden digest matches |
-| `fs-math/src/det.rs` → `fpline-core::det` | M0 Ratebase and the M1 gym need deterministic transcendentals (§43.4) | Same |
+| `fs-blake3/src/lib.rs` → *(not lifted at M0)* | M0–M2 use rider-free portable `blake3` in `fpline-core::hash` so `OPEN-FSIM-LICENSE` does not block BD-001 (D-12) | Optional M3 parity switch after `OPEN-FSIM-LICENSE` clears |
+| `fs-math/src/det.rs` → *(not lifted at M0)* | M0–M2 use a rider-free pure-Rust `det` wrapper (pinned `libm`, verified by GATE-DET-01 on both determinism lanes, §43.4) so M0–M2 carry zero frankensim code | Optional M3 switch with an ADR if `fs-math` bit-parity is needed |
 | `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` (only if INT-FSIM-PACK-00 fails) | The compiler is not in a leaf | `fs-matdb-compile` lands (ask C7) |
@@ -12548,4 +12548,5 @@
-- **Transcendentals.** K and E outputs use `fpline-core::det` (exp, ln, pow, sin, cos, atan2, cbrt), lifted from
-  `fs-math/src/det.rs` as mining did (`franken_mining/registries/lifts.toml:17-23`). `f64::exp` and the other libm calls
-  are `clippy::disallowed_methods` in K and E. `sqrt` is IEEE correctly rounded and allowed. `mul_add` is used only
-  inside `det`.
+- **Transcendentals [DESIGN].** K and E outputs use `fpline-core::det` (exp, ln, pow, sin, cos, atan2, cbrt), backed
+  in M0–M2 by a rider-free pure-Rust implementation (pinned `libm` crate, verified bitwise-identical across both
+  determinism lanes by GATE-DET-01, keeping M0–M2 clean of frankensim's rider under D-12). Platform `f64::exp` and
+  other OS libm calls are `clippy::disallowed_methods` in K and E. `sqrt` is IEEE correctly rounded and allowed.
+  `mul_add` is used only inside `det`.
@@ -12935,4 +12935,4 @@
 **Closure inspection [DESIGN; D-12].** Before any build, tool delivery or evaluation, the M0–M2 wedge and RegCo
 profiles are verified from a checkout that holds only declared inputs. `xtask check-scope` (GATE-SCOPE-01) inspects
 the resolved build, test and tool closures and the source and fixture manifest, copied code included (the §41.7 lifts
-count), and records every covered dependency under D-12.
+count), and verifies zero frankensim-rider code enters M0–M2 before `OPEN-FSIM-LICENSE` is resolved at M3.
```

*(Companion updates in Part VIII `WP-01` / `BD-012` and Appendix H.3 / H.6 move `OPEN-FSIM-LICENSE` cleanly back to M3.)*

---

### `R2-agy1-12` — Fix `fsqlite` `ExactQty`/`Money` (`i128`) projection sort-key storage-class trap

- **Plan sections affected:** Part V §39.5 (lines 11685–11687); Part V §39.12 (lines 11900–11902)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 hardened §39.5 lines 11685–11687 to avoid silent `i128 → i64` truncation, writing: *"INTEGER minor units (R2 §3) serve as lookup keys only after a checked conversion; a value outside the INTEGER range takes a fallback path that keeps ordering and inclusion, never a silent coercion (GATE-STORE-01)."*

This hides a classic SQLite/fsqlite storage-class ordering bug. In SQLite's comparison rules, **every `INTEGER` value sorts strictly before every `TEXT` and `BLOB` value regardless of numerical value or sign**. Consequently, if a column stores in-range `i128` values as `INTEGER` and falls back to `TEXT` or `BLOB` for out-of-range `i128` values:
- A large **negative** `i128` (e.g., `-10^20` stored as `TEXT`/`BLOB`) sorts **greater** than `+100` (stored as `INTEGER`), corrupting `ORDER BY`, `MIN`/`MAX`, and `BETWEEN` range scans!
- Furthermore, SQL `SUM()`/`AVG()` on a mixed or `BLOB` column silently coerces or returns wrong totals.

Replacing the vague mixed-class fallback with one uniform order-preserving encoding — either a fixed 16-byte sign-bit-flipped big-endian `BLOB(16)` (`(val as u128 ^ (1u128 << 127)).to_be_bytes()` at the column's registered canonical scale) or a composite `(hi_i64, lo_i64_biased)` two-column `INTEGER` index — preserves exact total order across the full `i128` range (including negative out-of-range vs positive in-range) with zero mixed-affinity comparisons, while computing all `SUM`/`AVG` aggregations in Rust `i128` over projected `FMT-QTY-1` values.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11685,3 +11685,6 @@
-  [DESIGN]. A projection holds each authoritative decimal in its FMT-QTY-1 form or resolves it by immutable reference.
-  INTEGER minor units (R2 §3) serve as lookup keys only after a checked conversion; a value outside the INTEGER range
-  takes a fallback path that keeps ordering and inclusion, never a silent coercion (GATE-STORE-01).
+  [DESIGN]. A projection holds each authoritative decimal in its canonical FMT-QTY-1 bytes or resolves it by immutable
+  reference. Every indexed numeric lookup column uses one uniform, order-preserving `i128` key at the column's
+  registered canonical scale — either a sign-bit-flipped big-endian `BLOB(16)` or a composite `(hi_i64, lo_i64_biased)`
+  integer pair — never mixing SQLite `INTEGER` with `TEXT`/`BLOB` in one column (where negative fallback values would
+  sort above positive integers). Projections never run SQL `SUM`/`AVG` over `ExactQty`/`Money`; sums run in Rust `i128`
+  over the decoded FMT-QTY-1 rows (GATE-STORE-01).
@@ -11900,3 +11900,4 @@
 - **GATE-STORE-01 (M0).** Rebuild all Ratebase projections (Form 2/2-A/3-Q and Form 6/6-Q facts for 2020–2025) from log
   and CAS within SLO-SUB-03, with identical digests on two rebuilds, and log and projected answers agree on
-  high-scale, negative and out-of-range values with no silent coercion (§39.5). GATE-CLOSE-01 (M1), owned by §25,
+  high-scale, negative and out-of-range `i128` values (including ordering and range queries straddling the `i64`
+  boundary) with no silent coercion (§39.5). GATE-CLOSE-01 (M1), owned by §25,
```

---

### `R2-agy1-13` — Add `InfoRequested` state and supplemental-evidence edge to the §6.4 Effect Automaton

- **Plan sections affected:** Part II §6.4 (lines 1275–1282, 1288–1294); Part II §6.7 (lines 1455–1466); Part II §6.12 (line 1653)
- **Category:** `feature`
- **Confidence:** `high`

#### Analysis and rationale
§6.7 line 1455 states that an approver (a strict ensemble member in Gym or a human officer in Live-advisory) returns one of three outcomes: **`approve`, `reject`, or `request information`**, and Worked Example 6-A (line 1338) illustrates a strict approver who *"asks for the linepack evidence and releases after 38 sim-minutes"*.

Yet §6.4's effect automaton (lines 1276–1282) has **no `InfoRequested` state**, no transition back from an information request, and no agent verb to answer one! Because `prepare` froze `digest = BLAKE3(canonical body ‖ world_id)`, an agent facing `request information` cannot attach the requested supporting Claim or LegalFact without guessing whether to withdraw and re-prepare under `g1` (which changes the key, loses the reviewer's open question thread, and incurs an `n_resubmit` penalty in `B_ep`). For an autonomous company interacting with real Live-advisory officers or strict Gym approvers, answering follow-up questions cleanly is a core daily workflow.

Adding `Prepared ──request_info{req_id, questions[]}──► InfoRequested{eff_, req_id, questions[], expires}` with two clean exits resolves this without adding any new verb word outside §44.3's closed verb list:
- **Payload unchanged (citations/evidence only):** `InfoRequested ──supplement(eff_, evidence_refs[])──► Prepared` via `fpline effect prepare --supplement <eff_> --key <k>`, keeping the original payload digest intact, appending the cited evidence to the audit record, and re-entering review.
- **Payload changes:** `InfoRequested ──withdraw / supersede(g+1)──► Withdrawn` + new `Prepared` at `g+1` (counted as `n_resubmit` in `B_ep`).

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1276,6 +1276,8 @@
 Draft ──prepare──► Prepared{eff_, digest, key, world, role_required, evidence[], expires}
+Prepared ──request_info{req_id, questions[]}──► InfoRequested{eff_, req_id, questions[], expires}
+InfoRequested ──supplement(evidence[])──► Prepared        InfoRequested ──withdraw | supersede(g+1)──► Withdrawn
 Prepared ──token(tok_) + current witnesses──► Released{durable dispatch intent}
 Released ──deliver──► Dispatched ──ack──► Receipted{rcpt_} ──► Reconciled
 Prepared ──(Shadow: no minter)──► Counterfactual{fc_} ──resolve──► Resolved{score}
-Prepared ──► Refused{code} | Withdrawn | Expired
+Prepared | InfoRequested ──► Refused{code} | Withdrawn | Expired
 Released | Dispatched ──unknown delivery──► Indeterminate ──reconcile(key)──► Receipted | ConfirmedNotApplied
@@ -1288,2 +1288,6 @@
 - **Release** needs a token whose caveats match digest, world and role. Without one it is FPLINE-REF-304 (exit 7). No
-  fallback path exists, so nothing fails open. The owning writer checks world, effect, scope, role and attestation,
+  fallback path exists, so nothing fails open. Before deciding, a reviewer may transition `Prepared → InfoRequested`
+  with typed questions; the preparer either attaches supporting evidence without changing the release payload
+  (`effect prepare --supplement <eff_>`, returning `InfoRequested → Prepared` with the same payload digest) or
+  withdraws and supersedes under `g+1` if the payload changes (counted as `n_resubmit` in `B_ep`). The owning writer
+  checks world, effect, scope, role and attestation,
```

---

### `R2-agy1-14` — Sync Part II §7.7 refusal-recovery metric with Part V §44.7 (`R1-cod1-13` partial integration) and fix §44.7's `GATE-CHECK-01` owner typo

- **Plan sections affected:** Part II §7.7 (lines 1903–1904); Part V §44.7 (line 12802)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Two crisp Round 1 integration leftovers on the `check`/`prepare` and refusal-recovery mechanism:

1. **Incomplete propagation of `R1-cod1-13` into Part II §7.7.** In Round 1, Part V §44.7 line 12808 upgraded the refusal-recovery metric to close the denominator loophole: *"Refusal recovery (an eligible fix reaching the intended outcome within three calls) is ≥ 0.8 on the 20 most frequent codes, with denominators that include unfixed and human-gated outcomes; codes below that get new fix templates."* Yet Part II §7.7 lines 1903–1904 still state the pre-R1 metric (*"A code whose fix efficacy (a `fix` run succeeding within three calls, in GATE-ROBOT-01 runs and gym logs) is below 0.8 gets its fix template rewritten"*), which neither checks for the *intended outcome* nor includes unfixed/human-gated outcomes in the denominator.
2. **Wrong owner section pointer in §44.7 line 12802.** Line 12802 says *"P2 §6.5 and §6.10 own GATE-WORD-01 and GATE-CHECK-01"*. §6.10 is Standards-of-Conduct walls; **§7.7** owns complete precondition reports and `check`/`prepare` semantics (`GATE-CHECK-01` is tabulated in §6.13, and §52.3 line 14604 repeats the same `§6.10` typo and should sync alongside this).

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1903,2 +1903,3 @@
-actor-visible facts (INV-GYM-09). A code whose fix efficacy (a `fix` run succeeding within three calls, in
-GATE-ROBOT-01 runs and gym logs) is below 0.8 gets its fix template rewritten [TARGET].
+actor-visible facts (INV-GYM-09). A code whose refusal recovery (an eligible fix reaching the intended outcome within
+three calls in GATE-ROBOT-01 runs and gym logs, with denominators including unfixed and human-gated outcomes; §44.7)
+is below 0.8 gets its fix template rewritten [TARGET].
@@ -12802,1 +12802,1 @@
-| Gate [TARGET; §52 defines each, and P2 §6.5 and §6.10 own GATE-WORD-01 and GATE-CHECK-01] | Pass condition |
+| Gate [TARGET; §52 defines each, and P2 §6.5 and §7.7 own GATE-WORD-01 and GATE-CHECK-01] | Pass condition |
```

---

### `R2-agy1-15` — Clean up five verified Round 1 integration leftovers (`fpline-wording` ghost, phantom `KA-FLU-07`, broken `§42.1` heading, illegal closed-verb `gym debrief`, and Worked Example 6-B `already_prepared` muddle)

- **Plan sections affected:** Part II §6.4 (line 1354); Part II §6.5 (line 1390); Part II §6.13 (lines 1678, 1694); Part V §40.4 (line 12056); Part V §42.1 (line 12286); Part V §44.3 (line 12682)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Bundling five crisp, verified Round 1 naming/text defects found across Part II and Part V so none survive into implementation:

1. **`fpline-wording` ghost crate in Part II (lines 1390, 1678, 1694).** Part V §42.1 line 12292 and §44.7 line 12793 establish that IW-12's wording lint is **`fpline-registry::wording`**, *"not a 76th crate"*. Part II still names `fpline-wording` in §6.5, `INV-CORE-06`, and `GATE-WORD-01` (and P3b line 5979 should sync).
2. **Undefined phantom gate `KA-FLU-07` in §40.4 (line 12056).** Tracked as `OPEN-021` (§52.3 line 15155). Replacing it with **`KA-FLU-04`** (the actual defined Peng–Robinson methane isotherm gate at §12 / §52.3 line 14614) makes the `fs-thermochem` example valid and closes `OPEN-021`.
3. **Truncated heading in §42.1 (line 12286).** `**One map, 75 crates (§42.**` is missing `3)`.
4. **Closed-verb violation `fpline gym debrief <ep_>` in §44.3 (line 12682).** §44.3 line 12665 declares a closed verb vocabulary (`show`, `list`, `get`, `run`, `check`, …) where *"a new word needs an ADR"*. `debrief` is not in the closed verb list! Writing `fpline gym debrief show <ep_>` uses sub-noun `debrief` + closed verb `show`, matching `company agenda show`, `books close status`, `sim job status`, `legal exposure show`, and `gym task list`.
5. **Worked Example 6-B conflates same-key replay (`already_prepared`) with unsafe blind retry (§6.4 line 1354).** Line 1354 says *"A blind re-send would have returned `already_prepared`."* That confuses two distinct failure modes: re-sending `prepare` with the *same key and body* safely returns `already_prepared` pointing to the `Indeterminate` `eff_` (harmless, though it does not reconcile delivery), whereas blindly re-preparing under a bumped key `g1` or re-dispatching without reconciling would **double-submit** the nomination! Clarifying that distinction prevents implementers and agents from misreading `already_prepared` as a bug or attempting `g1` on a lost ACK.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1353,2 +1353,3 @@
 12:52 p.m. CCT, before the 1:00 p.m. Timely deadline (§9.3), and moves it to `Receipted` with the original `rcpt_`. A
-blind re-send would have returned `already_prepared`. Resuming without a lost obligation is scored (Part IV).
+same-key `prepare` replay would have returned `already_prepared` still pointing to the `Indeterminate` effect without
+resolving delivery, while blindly bumping to `g1` would have risked a duplicate nomination (and failed compare-and-transition). Resuming without a lost obligation is scored (Part IV).
@@ -1390,1 +1390,1 @@
-6. **One wording lint** [DESIGN, IW-12]. Every render, agent text included, passes `fpline-wording` (`wording.toml`):
+6. **One wording lint** [DESIGN, IW-12]. Every render, agent text included, passes `fpline-registry::wording` (`wording.toml`):
@@ -1678,1 +1678,1 @@
-| INV-CORE-06 | The ten D-02 flags are `false` in every envelope of every world, and no render asserts their content. | `HardFalse` type; `check-flags`; golden tests; `fpline-gym-verify`; `fpline-wording` |
+| INV-CORE-06 | The ten D-02 flags are `false` in every envelope of every world, and no render asserts their content. | `HardFalse` type; `check-flags`; golden tests; `fpline-gym-verify`; `fpline-registry::wording` |
@@ -1694,1 +1694,1 @@
-| GATE-WORD-01 | `fpline-wording` on a 300-sentence golden corpus of banned and allowed pairs | 0 false negatives; ≤ 2% false positives | M0 |
+| GATE-WORD-01 | `fpline-registry::wording` on a 300-sentence golden corpus of banned and allowed pairs | 0 false negatives; ≤ 2% false positives | M0 |
@@ -12055,2 +12055,2 @@
    A changed digest blocks the bump unless an ADR classifies the change (for example "fs-thermochem fixed a mixing rule;
-   KA-FLU-07 tolerance unchanged").
+   KA-FLU-04 tolerance unchanged").
@@ -12286,1 +12286,1 @@
-- **One map, 75 crates (§42.** The crosswalk also carries the 21 draft synonyms, which never become
+- **One map, 75 crates (§42.3).** The crosswalk also carries the 21 draft synonyms, which never become
@@ -12682,1 +12682,1 @@
-| `fpline gym debrief <ep_>` (discovery-lane episodes; confirmation episodes only after release) | read | none | G; S, L→305 | Part IV §33, §35 (IW-09) | M1 |
+| `fpline gym debrief show <ep_>` (discovery-lane episodes; confirmation episodes only after release) | read | none | G; S, L→305 | Part IV §33, §35 (IW-09) | M1 |
```

---

### `R2-agy1-16` — Deduplicate Part II §6.12 vs Part V §44.3 verb tables and reconcile `org check` and `effect withdraw`/`reconcile` verb classes

- **Plan sections affected:** Part II §6.12 (lines 1648–1658); Part V §44.3 (lines 12696–12704)
- **Category:** `cut/merge`
- **Confidence:** `high`

#### Analysis and rationale
Part II §6.12 and Part V §44.3 duplicate rows for `auth mint`, `org show|check`, `memo register|list`, and `explain`, and have already drifted in four ways:

1. **Class conflict on `org check`.** §6.12 line 1655 lists `org check <file>` as **`read`**, while §44.3 line 12696 lists `org check <file>` as **`compute`**.
2. **Class inconsistency on `effect withdraw` and `effect reconcile`.** §6.12 line 1653 labels `effect withdraw` and `effect reconcile` as **`prepare`** (*"writes an effect record"*), whereas §44.3 line 12678 labels `watch withdraw` as **`record`**. Neither `effect withdraw` nor `effect reconcile` prepares a new world effect or needs a release token; both take an authenticated principal and a `fpline1:` key and append a state-transition / reconciliation record to the log — which is the exact definition of class **`record`** (§44.3 line 12662)!
3. **Argument syntax conflict on `effect reconcile`.** §6.12 line 1653 uses positional `<eff_|key>`, while Worked Example 6-B (line 1351) uses `--key <k>`. Standardizing `--effect <eff_> | --key <k>` resolves the CLI grammar mismatch.
4. **Omitted Part II ownership line in §44.3.** §44.3 lines 12702–12703 state *"Part IV owns the `gym` rows ... Parts III and VI own theirs"* — completely forgetting Part II's rows (`world`, `principal`, `wall`, `effect`, `claim`, `legal`, `filing`, `forecast`, `calibration`, `monitor`, `case`, `refclass`), even though §44.3 cherry-picks two of them (`auth mint`, `effect list --awaiting-release`) and duplicates `org`/`memo`/`explain`.

Cutting the duplicated `auth`/`org`/`memo`/`explain` definitions out of §6.12 (pointing cleanly to §44.3 as the single table for those rows), keeping §6.12 as the canonical owner of `world`, `principal`, `wall`, and `effect prepare|check|status|withdraw|reconcile`, fixing the verb classes (`org check` → `compute`, `effect withdraw|reconcile` → `record`), and explicitly acknowledging Part II in §44.3 lines 12702–12703 eliminates the drift permanently.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1650,9 +1650,8 @@
 | `fpline world show` | read | World, mode, whether a minter exists, the session principal and its function and taint | — |
 | `fpline effect prepare <family> --key <k> --body <json>` | prepare | Freezes and digests an effect; returns `eff_`, the role required and the evidence cited | 302, 305, 306, 401–413, 560 |
 | `fpline effect check <family> --body <json>` | compute | The `check` twin of every prepare: actor-visible guard results at a pinned anchor, with the witnesses prepare revalidates (§7.7) | 301–303, 305, 561 |
-| `fpline effect status|withdraw|reconcile <eff_|key>` | read / prepare | Lifecycle state, receipts, proposed vs applied; reconcile (class prepare, writes an effect record) an indeterminate effect by key | 305, 560 |
-| `fpline auth mint <eff_>` | admin | Live only; interactive, strongly authenticated, never via MCP | 304, 306, 308, 309 |
-| `fpline principal show` / `wall check <op>` / `org show` / `org check <file>` | read | Principal function, walls and taint; dry-runs whether an operation or an OrgSpec would cross a wall | 301–303, 321, 322 |
-| `fpline memo register --kind <kind> --key <k>` / `memo list --inbox` | record / read | Directives, Reports and Escalations between principals (§6.10) | 301, 302 |
-| `fpline explain <id>` | read | Any code or plan id: the plain sentence, `fix` hint and `next_actions` from §7.6 (owner §44, IW-01) | — |
+| `fpline effect status --effect <eff_>\|--key <k>` | read | Lifecycle state, receipts, proposed vs applied, open `InfoRequested` questions | 305 |
+| `fpline effect withdraw\|reconcile --effect <eff_>\|--key <k> --op-key <k2>` | record | Appends an authenticated withdrawal (before release) or indeterminate-delivery reconciliation record (matches `watch withdraw`, needs no token) | 305, 560 |
+| `fpline principal show`; `wall check <op>` | read; compute | Principal function, walls and taint; dry-runs whether an operation would cross a wall | 301–303, 321, 322 |
+| `auth mint`, `effect list --awaiting-release`, `org show\|check`, `memo register\|list`, `explain` | *(canonical rows in §44.3)* | Single source of truth in §44.3 to prevent cross-Part class/flag drift (`org check` is `compute`, `memo register` is `record`, `auth mint` is `admin`) | 301–309, 321–322 |
@@ -12702,2 +12702,3 @@
-Part IV owns the `gym` rows (`task list`, `start`, `step`, `close`, `verify`, `receipt show`); Parts III and VI own
-theirs, except `survey roster`, listed here because the M0 freeze precedes any Survey CLI surface.
+Part II owns the remaining Plumb rows (`world`, `principal`, `wall`, `effect prepare|check|status|withdraw|reconcile`
+in §6.12; `claim`, `legal`, `filing` in §8.8; `forecast`, `calibration`, `monitor`, `case`, `refclass` in §10.7);
+Part IV owns the `gym` rows (`task list`, `start`, `step`, `close`, `verify`, `receipt show`); Parts III and VI own theirs, except `survey roster`, listed here because the M0 freeze precedes any Survey CLI surface.
```

---

### `R2-agy1-17` — Add TUI parity for Round 1 autonomous-company views (`CompanyBrief`, `Agenda`, `Workflows`, `Release Docket`, `Memo Inbox`) and bind `fpline-tui` to session credentials

- **Plan sections affected:** Part V §44.5 (lines 12757–12759)
- **Category:** `ergonomics`
- **Confidence:** `high`

#### Analysis and rationale
§44.3 line 12657 mandates every non-`admin` verb declares a `tui_view` (`INV-SUB-28`), yet §44.5 lines 12757–12759 still describe only the pre-R1 five views (*"health, anchors, obligations, Ratebase packets and the episode viewer"*). That omits all five surfaces that matter most for supervising an autonomous pipeline company in Gym and Live-advisory:

- **`CompanyBrief`** (`company show --brief`),
- **`Company Agenda`** (`company agenda show`),
- **`Workflow Runs`** (`workflow status <wfr_>` / `workflow list --open`),
- **`Release Docket`** (`effect list --awaiting-release` — the primary cockpit for human officers reviewing drafts in Live-advisory before calling `fpline auth mint` on an interactive terminal!), and
- **`Memo Inbox`** (`memo list --inbox` — so `Board` / `Chair-T` / `Chair-M` operators can inspect Directives, Reports, and Escalations).

In addition, §44.5 does not state explicitly that `fpline-tui` connects to `fplined` with a server-issued session credential and obeys per-principal walls (`INV-SUB-32`, `GATE-CORE-05`), which is mandatory once multi-principal OrgSpec companies run.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12757,3 +12757,7 @@
-- **TUI.** `fpline-tui` (ftui 0.11.1) has views for health, anchors, obligations, Ratebase packets and the episode
-  viewer. It adds no authority path: every action renders and runs the same typed action object as the CLI. No
-  controller-facing view exists through M6 (D-04).
+- **TUI.** `fpline-tui` (ftui 0.11.1) connects to `fplined` with a server-issued session credential and enforces the
+  active principal's walls (INV-SUB-32, GATE-CORE-05). Views ship by milestone: M1 health, anchors, obligations,
+  Ratebase packets, memo inbox and the episode viewer; M2 CompanyBrief, company agenda, open workflow runs (`wfr_`)
+  and the release docket (`effect list --awaiting-release`, showing diffs against the last released analogue for
+  human review). It adds no authority path and never mints tokens in-view: every action renders and runs the same
+  typed action object as the CLI, and Live release still requires interactive `fpline auth mint`. No
+  controller-facing view exists through M6 (D-04).
```

---

### `R2-agy1-18` — Specify milestone Cargo feature-gating on `fpline-service`, `fpline-verbs`, and `fpline-coupon` so M0 `GATE-SCOPE-01` resolves cleanly

- **Plan sections affected:** Part V §42.2 (lines 12308–12310); Part V §42.3 (lines 12400–12405); Part V §42.4 (lines 12429–12434)
- **Category:** `architecture`
- **Confidence:** `medium`

#### Analysis and rationale
§42.3 lists three M0 crates whose declared dependency sets span every milestone:
- `fpline-service` (M0, line 12400): depends on `R, V, E, K` (which includes M1–M6 domain crates AND the M3 frankensim adapters `fpline-materials`, `fpline-thermo`, `fpline-evidence`, `fpline-numerics`!).
- `fpline-coupon` (M0, line 12405): depends on `all`.

Meanwhile §42.2 only specifies one Cargo feature (`role-scorer` on `fpline-service`), and §42.4 lines 12430–12432 require that *"its resolved graph runs through GATE-SCOPE-01 against that milestone's profile, comparing declared with resolved normal and build edges, so the early D-12 profile resolves without later integrations."* If `fpline-service` and `fpline-coupon` lack explicit additive milestone/subsystem Cargo features (`profile-m0`, `profile-m1`, …, `profile-m6`), an M0 build of `fplined` either breaks `GATE-SCOPE-01` by dragging in M3 frankensim crates or forces ad-hoc `Cargo.toml` surgery at every milestone boundary. Explicitly naming the additive milestone feature profiles in §42.2 / §42.3 makes `GATE-SCOPE-01` and `xtask check-layers` cleanly verifiable from M0 through M6.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12308,3 +12308,6 @@
 **`fpline-scored` is a feature-gated binary of `fpline-service` [DESIGN].** The `role-scorer` feature links only the
 scorer's region tree, `fpline-gym-scored` (pure scoring logic) and the seal-custody socket. That keeps the scorer's
 linked code small and D-27 at eight Cx crates; a separate scorer crate with its own Cx would be a ninth (OPEN-SUB-8).
+Similarly, `fpline-service` and `fpline-coupon` gate milestone domain crates behind additive Cargo features
+(`profile-m0`, `profile-m1`, …, `profile-m6`, with `default = ["profile-m0"]` during M0–M2) so `GATE-SCOPE-01`
+verifies each milestone's exact resolved graph with zero M3+ or frankensim edges in M0–M2 profiles.
@@ -12400,1 +12400,1 @@
-| `fpline-service` | H | Trench, Faceplate (fplined) | R, V, E, K | 12 | M0 |
+| `fpline-service` | H | Trench, Faceplate (fplined) | R, plus milestone-gated V, E, K (`profile-m0`..`m6`; `role-scorer`) | 12 | M0 |
@@ -12405,1 +12405,1 @@
-| `fpline-coupon` | T | Coupon (KA, conformance, metamorphic) | all | 10 | M0 |
+| `fpline-coupon` | T | Coupon (KA, conformance, metamorphic) | milestone-gated workspace crates (`profile-m0`..`m6`) | 10 | M0 |
```

---

### `R2-agy1-19` — Close the `VacatedOrRemanded{false}` dead-end state in §8.4 and proactively flag `witness_stale` on citing `Prepared` effects

- **Plan sections affected:** Part II §6.4 (lines 1289–1294); Part II §8.4 (lines 1996–2001)
- **Category:** `robustness`
- **Confidence:** `medium`

#### Analysis and rationale
Two operational gaps appear when regulatory `LegalFact`s transition mid-flight during multi-quarter autonomous company runs (`WF-02`, `WF-03`, `WF-05`):

1. **`VacatedOrRemanded{false}` (remand without vacatur) has no forward resolution edge in §8.4.** Line 2000 shows `Final{true} ──court──► VacatedOrRemanded{vacatur}`, and `any non-terminal ──► Rejected | Withdrawn | Superseded`, but omits the normal regulatory outcome of a remand without vacatur — FERC issuing a **remand order** that either reaffirms (`Final{judicial_review_pending}`), reopens rates subject to refund (`EffectiveSubjectToRefund`), or vacates/replaces (`VacatedOrRemanded{true}` / `Superseded`) — and omits Commission rehearing vacating an `EffectiveSubjectToRefund` order directly. Leaving `VacatedOrRemanded{false}` without a remand-order edge traps rate-case state machines in `WF-02`.
2. **Stale `Prepared` effects waste human reviewer minutes (`m_k`) until release fails with `561`.** §6.4 lines 1289–1292 correctly check witnesses at release and refuse with `561` if a cited `LegalFact` or `Claim` changed. However, when a `CELL-REG` transition (e.g., an emergency MAOP reduction, tariff suspension, or court vacatur) invalidates a witness of a `Prepared` or `InfoRequested` effect sitting in `CELL-QUAR`, nothing proactively flags the effect before a human officer spends time reviewing it in `effect list --awaiting-release`! Computing a derived `witness_stale: bool` flag in the per-lane `CELL-QUAR` projection (and surfacing it in `effect list --awaiting-release` and `company agenda show`) lets the preparing agent withdraw and re-prepare before burning reviewer minutes (`B_ep`).

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1291,3 +1291,5 @@
   the state transition and the queued dispatch intent in one batch. A material change to the payload or its witnesses
-  needs a superseding preparation and a new per-effect approval. A role or recipient revocation stops delivery of an
-  undelivered Live draft. D-02's flags and D-04's routing apply at rendering and delivery.
+  needs a superseding preparation and a new per-effect approval; whenever a `CELL-REG` LegalFact transition or
+  superseding Claim invalidates a witness of a `Prepared` or `InfoRequested` effect, its per-lane `CELL-QUAR`
+  projection marks `witness_stale: true` so the release docket and `company agenda show` surface it before reviewer
+  time is spent. A role or recipient revocation stops delivery of an undelivered Live draft. D-02's flags and D-04's
+  routing apply at rendering and delivery.
@@ -1999,2 +1999,4 @@
 EffectiveSubjectToRefund ──order or settlement, no longer subject to rehearing──► Final{judicial_review_pending}
-Final{true} ──court──► VacatedOrRemanded{vacatur}        any non-terminal ──► Rejected | Withdrawn | Superseded
+EffectiveSubjectToRefund ──rehearing order──► VacatedOrRemanded{vacatur}
+Final{true} ──court──► VacatedOrRemanded{vacatur}        VacatedOrRemanded{false} ──remand order──► Final{judicial_review_pending} | EffectiveSubjectToRefund | VacatedOrRemanded{true}
+any non-terminal ──► Rejected | Withdrawn | Superseded
```

---

### `R2-agy1-20` — Tighten `SLO-SUB-06` cold-start boundary and resolve the `SLO-SUB-09` `anchor diff` first-page vs full-count contradiction

- **Plan sections affected:** Part V §39.8 (line 11798); Part V §39.12 (lines 11941–11945)
- **Category:** `performance`
- **Confidence:** `medium`

#### Analysis and rationale
Round 1 improved `SLO-SUB-06`, `-07`, and `-09` with a workload contract, leaving two subtle measurement/architecture loopholes:

1. **`SLO-SUB-06` ("cold start to first framed byte ≤ 50 ms") is gameable and ambiguous about `fplined`.** If `fpline` emits a client-side `progress` NDJSON line before connecting to `fplined`, it can pass `≤ 50 ms` while hiding a slow socket handshake or authentication stall. Conversely, it does not state whether `fplined` is already warm or cold-started on that call. Clarifying `SLO-SUB-06` as CLI binary exec → first **server-authored** framed byte (post socket-connect, session-credential auth, and anchor pin against a warm `fplined`), paired with a separate `fplined` warm-projection startup budget (≤ 2 s), makes the SLO honest and non-gameable.
2. **`SLO-SUB-09` ("first useful page of a 30-day `anchor diff`, p95 ≤ 2 s; full traversal time and bytes reported apart") contradicts §39.8's terminal-line requirement.** §39.8 line 11798 states *"The terminal line holds counts per kind; details page through `next_actions`."* During April filing season (`CELL-FIL` ingests 10⁴–10⁶ facts per annual load, line 11604), computing **exact full-suffix counts per kind** on page 1 forces page 1 to scan and lane-filter the entire 30-day log suffix before emitting its terminal line — defeating bounded first-page latency! Specifying that a paged `anchor diff` reports per-kind counts **over the scanned prefix up to the page budget** (`complete: false`, with a pinned continuation token over `(from_anchor, to_anchor, cursor_seq)`), and emits total counts when the scan completes (`complete: true`), preserves `GATE-DIFF-01` associativity across the full traversal while making `SLO-SUB-09` genuinely achievable during peak filing season.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11798,1 +11798,1 @@
-| **Anchor diff** (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject …] [--kind …]` | A typed delta computed from the log suffix between two anchors, never from projections. Kinds: new FilingFacts and vintages (CELL-FIL); LegalFact status transitions (CELL-REG); packet and screen state changes (CELL-SCR); forecasts registered, resolved, voided or scored (CELL-FCST); obligations opened, resolved or overdue; stale sources and schema-drift quarantines; registry, schema and policy epochs, which tell an agent when its cached knowledge of a verb has gone wrong. Built for the caller's principal, so counts and absences never reveal walled data (INV-SUB-32). The terminal line holds counts per kind; details page through `next_actions`. In the gym it runs over the episode log, on actor-visible records only, and bare `fpline` shows "since your last anchor" | GATE-DIFF-01 (M0): diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte. GATE-DIFF-02 (M1): lane-filtered diffs leak nothing under GATE-WALL fuzzing, counts and timings included. SLO-SUB-09 |
+| **Anchor diff** (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject …] [--kind …]` | A typed delta computed from the log suffix between two anchors, never from projections. Kinds: new FilingFacts and vintages (CELL-FIL); LegalFact status transitions (CELL-REG); packet and screen state changes (CELL-SCR); forecasts registered, resolved, voided or scored (CELL-FCST); obligations opened, resolved or overdue; stale sources and schema-drift quarantines; registry, schema and policy epochs, which tell an agent when its cached knowledge of a verb has gone wrong. Built for the caller's principal, so counts and absences never reveal walled data (INV-SUB-32). Within the per-page scan budget, the terminal line holds per-kind counts for the scanned prefix plus `complete: true\|false` and a pinned continuation in `next_actions` so large filing-season suffixes never block page 1 on a full scan; full-traversal sums still obey GATE-DIFF-01. In the gym it runs over the episode log, on actor-visible records only, and bare `fpline` shows "since your last anchor" | GATE-DIFF-01 (M0): diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte. GATE-DIFF-02 (M1): lane-filtered diffs leak zero walled records or counts under GATE-CORE-05 session fuzzing (timing side channels join GATE-WALL-01 at M4, matching §52.3 C-21). SLO-SUB-09 |
@@ -11941,1 +11941,1 @@
-| SLO-SUB-06 | `fpline` cold start to first framed byte ≤ 50 ms; time to the terminal envelope is reported on the same calls |
+| SLO-SUB-06 | `fpline` cold start to first server-authored framed byte (after socket connect, session auth and anchor pin against a warm `fplined`) ≤ 50 ms; time to the terminal envelope is reported on the same calls (`fplined` cold start with warm projections ≤ 2 s, reported separately) |
```

*(Note: line 11798 is touched by both `R2-agy1-10` and `R2-agy1-20`; the diff above shows the combined reconciled row cleanly.)*

---

## Checked "No Change Needed" Areas

The following areas inside my assigned scope were audited directly against Round 1's integration and verified sound:

1. **§7.6 Refusal registry integrity and AM-13 code name:** Programmatic verification of §7.6 confirms 38 Plumb codes + 229 section-owned codes = **267 active codes** (matching line 1828), **zero duplicates**, clean exit-code block mapping matching §44.2, and **`613 AlphaAllowanceUnavailable`** already synced to `AM-13` (resolving the stale `AlphaBudgetExhausted` note in `PLAN_SPINE_D_R1_STATS.md`). Only `381` (`R2-agy1-10`) needs tombstoning.
2. **§42.3–§42.4 Crate map, layer graph, and LOC accounting:** Verified exact match across all 75 crates (74 `fpline-*` crates + `xtask` = **75 crates**, **653 kLOC** total, all layer and milestone sums exact, 8 D-27 Cx crates = **75 kLOC**), and Round 1's placement of `WorldId`/`EffectDigest` in `fpline-core` cleanly broke the `fpline-claim` ↔ `fpline-authz` cycle with zero remaining layer violations.
3. **§6.4 Release atomicity, §8 Claim/LegalFact separation, §9 gas-day/as-of clocks, and §39.3 cross-context crash boundaries:** Round 1's single-batch release transition (`Prepared ──token + witnesses──► Released` with spent-nonce commit), §8's multi-facet legal status composition (`GATE-CORE-06`), §9's 23/24/25-hour DST gas-day and `as_of_decision` / `as_effective_at` separation, and §39.3's cross-context commit combiner + `Episodic` exchange journaling + `GATE-TRENCH-LAB-01` crash-boundary matrix are coherent and ready for implementation once the 20 items above land.
