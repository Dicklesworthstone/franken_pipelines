# Round 4 items routed to P3b

<!-- from R4-agy1.md -->
### `R4-agy1-07` — `WF-02` `ratecase` key-slot collision makes filing an NGA §4 rate case and later settling that same case impossible under §6.4

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §5.3 (ll. 1137, 1156–1157), §19.10 (l. 6567), §44.3 (l. 13182), §44.4 (l. 13279)

#### Analysis & Rationale
Look at §19.10 (l. 6567), §5.3 (ll. 1137, 1156–1157), and §44.3 (l. 13182):
- Initial NGA §4 filing: `fpline tariff ratecase prepare --type sec4 --test-period <dates>` → key `fpline1:<world>:ratecase:SYS-A:RC-1:FY2027:g0`.
- Subsequent settlement: *"The selected §4 filing or `effect prepare ratecase` settlement binds the chosen `red_` vintage, docket or intended case, test-period evidence and package or settlement terms to that case slot."*

In real NGA practice and in RegCo (`WF-02`, `GATE-WF-01`, `GATE-ROBOT-02`), the standard lifecycle of a §4 rate case `RC-1` is: (1) file §4 (`ratecase` effect **Released and Receipted**), (2) FERC suspends and sets it for hearing, (3) months later, the pipeline prepares and submits a **settlement** for that *same* case `RC-1` (and later a compliance filing). Under §6.4 (l. 1409), **a `Receipted` predecessor cannot be superseded via `g1`** — and reusing `g0` with a settlement body triggers `FPLINE-REF-560 KeyConflict`! Binding both the §4 filing and the settlement (plus §5 responses and compliance filings) to the identical subject `RC-1` makes the primary multi-step path of `WF-02` unexecutable!

**Resolution:** Qualify the `ratecase` key subject with the docket action stage: `<case_id>.<stage>` where `<stage> ∈ {sec4, settle, sec5-resp, compliance}` (for example `fpline1:<world>:ratecase:SYS-A:RC-1.sec4:FY2027:g0` followed by `fpline1:<world>:ratecase:SYS-A:RC-1.settle:FY2027:g0`), with `RC-1.settle` citing the active docket/filing receipt as predecessor. Each stage stays idempotent on its own slot without colliding with an already-`Receipted` filing.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6567,1 +6567,1 @@
-| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare → ratecase | a `red_` with alternatives (file, settle, stay); key `fpline1:sim.<scenario>.<seal8>:ratecase:SYS-A:RC-1:FY2027:g0`. The selected §4 filing or `effect prepare ratecase` settlement binds the chosen `red_` vintage, docket or intended case, test-period evidence and package or settlement terms to that case slot. Release follows §6.3 and §44.3. Filing act, acceptance and effective rate each require their own evidence (§28) |
+| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare → ratecase | a `red_` with alternatives (file, settle, stay); stage-qualified key `fpline1:sim.<scenario>.<seal8>:ratecase:SYS-A:RC-1.<stage>:FY2027:g0` (`<stage> ∈ {sec4, settle, sec5-resp, compliance}`). The selected §4 filing (`RC-1.sec4`) and any later `effect prepare ratecase` settlement (`RC-1.settle`), §5 response or compliance filing each take their own stage slot on `RC-1` so a `Receipted` filing never blocks a later settlement (§6.4), binding the chosen `red_` vintage, docket or intended case, test-period evidence and package or settlement terms. Release follows §6.3 and §44.3. Filing act, acceptance and effective rate each require their own evidence (§28) |
@@ -13182,1 +13182,1 @@
-| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare | effect → `ratecase` | GSL under §6.3 | §19.10 and §5.3. The registered settlement branch uses `effect prepare ratecase` | M2 (gas workflow fixture), M4 (rendered packages where applicable) |
+| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare | effect → `ratecase`, stage-qualified subject `<case_id>.<stage>` | GSL under §6.3 | §19.10 and §5.3. `tariff ratecase prepare` uses `.sec4`; `effect prepare ratecase` uses `.settle`, `.sec5-resp` or `.compliance` on the same case without colliding with a `Receipted` filing | M2 (gas workflow fixture), M4 (rendered packages where applicable) |
```

---


---

<!-- from R4-agy1.md -->
### `R4-agy1-08` — Post-close PPA billing in `tariff bill prepare` contradicts §6.4's prohibition on `g+1` supersession of a `Receipted` effect

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §19.3 (ll. 5848–5853), §19.10 (l. 6568), §44.3 (l. 13183)

#### Analysis & Rationale
Round 3 (`R3-cod1-08` and `R3-cod2-14`) fixed two key-collision bugs separately:
- In §9.5 (ll. 2344–2349), successive PPAs on a point/month received distinct subjects binding the immutable source-correction vintage so a later PPA never collides with an earlier `Receipted` PPA.
- In §19.3 / §19.10 / §44.3 (ll. 5848–5852, 6568, 13183), `tariff bill prepare` added `--agreement <sa_>` and key `fpline1:<world>:bill:SYS-A:<sa_>:PM2027-01:g0` ("one slot per system, service agreement and month").

However, §19.3 (ll. 5851–5852) and §44.3 (l. 13183) then state that a post-close PPA *"supersedes only the affected agreement's bill"* — **directly contradicting §6.4 (l. 1409)**, which forbids `g+1` supersession on any `Receipted` effect (*"A released, dispatched, receipted or indeterminate predecessor cannot take this edge. Use reconciliation or a separately keyed compensating effect where applicable"*) and `INV-FA-09` (*"An original receipt is immutable and a closed period is never mutated"*). Once January's `g0` bill for `<sa_>` has been invoiced (`Receipted`) and January has closed, a March PPA for January cannot supersede `bill:SYS-A:<sa_>:PM2027-01:g0` with `g1`; it must emit a **separately keyed compensating adjustment bill** whose subject binds `<sa_>` and §9.5's source-correction vintage (`<sa_>.ppa.<ppa_vintage>`), citing the original `bil_` and posting only the delta!

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5848,5 +5848,7 @@
-§25.6 registers `extsub`). `tariff bill prepare` requires the service agreement and checks that the shipper,
-authorized system scope and every determinant vintage match it. Direct and nested invocations of the same
-WF-10 occurrence use its one owning `workflow_ref` and the same system/agreement/month bill key. Consume only
-due cash-out, credits and tracker true-ups, each from its originating receipt under §5.3. A correction uses
-§9.5's source-vintage identity and supersedes only the affected agreement's bill.
+§25.6 registers `extsub`). `tariff bill prepare` requires the service agreement and checks that the shipper,
+authorized system scope and every determinant vintage match it. Direct and nested invocations of the same
+WF-10 occurrence use its one owning `workflow_ref` and the same system/agreement/month bill key. Consume only
+due cash-out, credits and tracker true-ups, each from its originating receipt under §5.3. A post-close PPA
+correction leaves the original `Receipted` bill immutable (§6.4, INV-FA-09) and prepares a separately keyed
+compensating adjustment bill (`--adjustment-of <bil_> --source-vintage <id>`, subject `<sa_>.ppa.<source_vintage>`,
+production-month tcoord) that adjusts only the affected agreement's delta.
@@ -6568,1 +6568,1 @@
-| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month 2027-01` | prepare → bill (gym: commit; Shadow: replay; Live: prepared, unminted) | a `bil_` with money lines, Dth title lines and credits; a missing determinant vintage refuses; only money summaries reach `books` (D-30); key `fpline1:sim.<scenario>.<seal8>:bill:SYS-A:<sa_>:PM2027-01:g0` |
+| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month 2027-01 [--adjustment-of <bil_> --source-vintage <id>]` | prepare → bill (gym: commit; Shadow: replay; Live: prepared, unminted) | a `bil_` with money lines, Dth title lines and credits; a missing determinant vintage refuses; only money summaries reach `books` (D-30); base key `fpline1:sim.<scenario>.<seal8>:bill:SYS-A:<sa_>:PM2027-01:g0`, and post-close PPA compensating bill subject `<sa_>.ppa.<source_vintage>` (§6.4, §9.5) |
@@ -13183,1 +13183,1 @@
-| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month <month>` | prepare | effect → `bill` (`EFFECT-TRF-BILL`), one slot per system, service agreement and month | GSL | §19.3. Check shipper, scope and determinant vintages against the agreement before authorizing. KA-TRF-01 exercises two agreements for one shipper and a PPA superseding only one bill | M1 |
+| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month <month> [--adjustment-of <bil_> --source-vintage <id>]` | prepare | effect → `bill` (`EFFECT-TRF-BILL`), base slot per `(system, <sa_>, month)` and compensating PPA slot `<sa_>.ppa.<source_vintage>` | GSL | §19.3. Check shipper, scope and determinant vintages against the agreement before authorizing. KA-TRF-01 exercises two agreements for one shipper and a post-close PPA compensating bill that leaves the original receipt, old close and unaffected bill immutable (§6.4, INV-FA-09) | M1 |
```

---


---

<!-- from R4-agy1.md -->
### `R4-agy1-13` — Non-agent Survey `record` verbs leak into MCP clusters under §44.3's hardcoded two-verb rule, alongside broken `§47.8` pointers, missing `survey source check` modes, and `already_prepared` replay scope

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §19.8.8 (l. 6417), §44.3 (ll. 13135–13137, 13192–13195), §44.4 (l. 13256), §44.5 (ll. 13294–13296), §47.11 (ll. 14112–14113)

#### Analysis & Rationale
Round 3 (`R3-cod2-08`, `R3-cod2-10`) added four Survey rows to §44.3 (ll. 13192–13195) and tightened §47.3/§47.11, introducing four concrete inconsistencies:

1. **Non-agent Survey `record` verbs forced into MCP clusters:** §44.3 (ll. 13136–13137) hardcodes: *"(`none` only for `admin`, except that `mcp_cluster` is also `none` for the **two** `record` verbs reserved to non-agent principals, `gate register` and `open resolve`)."* Yet Round 3's own Survey rows explicitly restrict `survey source harvest <plan>` to the M0 service harvester (`fplined --role harvester`, §47.3 l. 13890, l. 13193), `survey raw register <file>` to *"authorized human acquisition"* (§47.3 l. 13902, l. 13194), and `survey roster register <slot>` to the frozen fallback-roster owner (`§50.10`, l. 13195). Under §44.3's hardcoded "two `record` verbs" rule and `GATE-VERBS-01` (*"every agent-callable verb has a cluster"*), these non-agent acquisition/governance verbs leak into MCP tools for AI agents!
2. **Three broken `§47.8` section pointers:** Round 3 inserted *"Use §47.8 mode and refusal rows"* on `survey source check` (l. 13192), *"with §47.8 refusal rows"* on `survey raw register` (l. 13194), and *"The §47.8 service records a `HarvestRun` receipt under §47.3"* in §19.8.8 (l. 6417). **§47.8 is "The EBB archive"** — the verb table is **§47.11**, the refusal table is **§47.12**, and the harvester service is **§47.3**! (Line 13193 right between them cites `§47.12` and `§47.11` correctly.)
3. **Missing Modes specification for `survey source check <key> --window`:** Line 13192 delegates its Modes column to *"Use §47.8 mode and refusal rows"*, and §47.11 (l. 14112) has **no Modes column**. Because `source check` is a pure `compute` dry-run against `SourceCard` and `AccessTerms` (matching `survey source list`/`show` and `REGISTRIES.md:745`), explicitly specifying `GSL` with §47.12 refusals (`340–345`) closes the dangling contract.
4. **`already_prepared` replay scope in §44.4:** `REGISTRIES.md:798–799` unified the replay tag to `already_prepared` across all keyed verbs, and §47.11 (l. 14113) uses `already_prepared` for `survey source harvest` (class `record`). Yet §44.4 (l. 13256) says *"A **prepare** replay returns `already_prepared` (exit 0)"*, leaving `record` and `admin` replay tags under-specified.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6417,1 +6417,1 @@
-| `fpline survey source harvest <plan>` (plan `pudl-ferc6-xbrl` at a pinned tag, or `ferc.ecollection`) | record → harvest | The §47.8 service records a `HarvestRun` receipt under §47.3, then ingest emits `ff_` rows with vintage and sha256. The schema-hash alarm on drift remains FPLINE-REF-242 (F-B5-12) |
+| `fpline survey source harvest <plan>` (plan `pudl-ferc6-xbrl` at a pinned tag, or `ferc.ecollection`) | record → harvest | The §47.3 harvester service records a `HarvestRun` receipt under §47.3 admission, then ingest emits `ff_` rows with vintage and sha256. The schema-hash alarm on drift remains FPLINE-REF-242 (F-B5-12) |
@@ -13135,3 +13135,4 @@
 (≥ 2, each with command, envelope and exit, validated at its registered stage under GATE-VERBS-01); `mcp_cluster` and `tui_view`
-(`none` only for `admin`, except that `mcp_cluster` is also `none` for the two `record` verbs reserved to non-agent
-principals, `gate register` and `open resolve`). This is §44.3 with ADR-LEAD-03, -05, -06 and -07 [DESIGN].
+(`none` for all `admin` verbs, and `mcp_cluster = none` for every `record` verb reserved to non-agent service,
+human or owner principals: `gate register`, `open resolve`, `survey source harvest`, `survey raw register`, and
+`survey roster register`; agent/MCP dispatch refuses them with 309). This is §44.3 with ADR-LEAD-03, -05, -06 and -07 [DESIGN].
@@ -13192,4 +13192,4 @@
-| `fpline survey source check <key> --window` | compute | none | Use §47.8 mode and refusal rows | §47.3 dry-run admission returns a scoped `HarvestPlan` or typed refusal | M0 (internal) |
-| `fpline survey source harvest <plan>` | record | record → `harvest` | S, L (authenticated harvester); G→305 | §47.3 admission at planning and service dispatch, scoped `HarvestRun` receipt, and §47.12 refusal rows | M0 (internal); M2 agent workbench (§47.11) |
-| `fpline survey raw register <file>` | record | record → `ingest` | S, L (authorized manual intake); G→305 | §47.3 admission before the RawObject is registered, with §47.8 refusal rows | M0 (internal) |
-| `fpline survey roster register <slot>` (freezes a `FallbackRoster`; replaying the same key returns the existing record; a later promotion out of roster order refuses 254); then `roster show <slot>` | record; read | record → roster; none | S, L; G→305 | Part VI §50.10 (OPEN-SYS-GAS-2-FALLBACK) | M0 |
+| `fpline survey source check <key> --window` | compute | none | GSL; §47.12 refusals (`340–345`) | §47.3 dry-run admission returns a scoped `HarvestPlan` or typed refusal (§47.11) | M0 (internal) |
+| `fpline survey source harvest <plan>` (harvester service principal only; no MCP tool) | record | record → `harvest` | S, L (authenticated harvester); G→305 | §47.3 admission at planning and service dispatch, scoped `HarvestRun` receipt, and §47.12 refusal rows (§47.11) | M0 (internal); M2 agent workbench reads admitted records (§47.9) |
+| `fpline survey raw register <file>` (authorized human acquisition only; no MCP tool) | record | record → `ingest` | S, L (authorized manual intake); G→305 | §47.3 admission before the RawObject is registered, with §47.12 refusal rows (§47.11) | M0 (internal) |
+| `fpline survey roster register <slot>` (owner/service principal only; no MCP tool; freezes a `FallbackRoster`; replaying the same key returns the existing record; a later promotion out of roster order refuses 254); then `roster show <slot>` | record; read | record → roster; none | S, L; G→305 | Part VI §50.10 (OPEN-SYS-GAS-2-FALLBACK) | M0 |
@@ -13256,1 +13256,1 @@
-  status reference even after an anchor advance. A prepare replay returns `already_prepared` (exit 0). A changed
+  status reference even after an anchor advance. Any unchanged keyed replay (`prepare`, `record` or `admin`) returns `already_prepared` (exit 0). A changed
@@ -13294,3 +13294,4 @@
   return only an authorized restart when one is eligible. MCP generates read, compute, prepare and eligible record
-  tools. Its dispatch rejects all admin calls and non-agent record calls, including `gate register` and
-  `open resolve` (INV-CORE-05, §45.6). INT-FMCP-001 compares applicable CLI and MCP cases over real transport,
+  tools. Its dispatch rejects all admin calls and non-agent record calls (`gate register`, `open resolve`,
+  `survey source harvest`, `survey raw register`, `survey roster register`) with 309 (INV-CORE-05, §45.6).
+  INT-FMCP-001 compares applicable CLI and MCP cases over real transport,
```

---

