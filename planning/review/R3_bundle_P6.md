# Round 3 items routed to P6

<!-- from R3-agy1.md -->
## R3-agy1-16 — Cut twice-duplicated B3 `601–610 → 7xx` legacy refusal crosswalk tables in §19.9 and §26.4 in favor of §7.6's single canonical registry row

- **Sections affected:** §19.9 (L6411–L6418), §26.4 (L9029–L9035)
- **Confidence:** `medium`
- **Category:** `cut/merge`

### Analysis and rationale

The identical 10-entry provenance crosswalk mapping B3's draft `601–610` codes to canonical `7xx`/`301` refusal codes is already recorded in the plan's single refusal registry at §7.6 L1941 (`B3's 6xx proposals live in 7xx: 601→701, 602→724, 603→703, 604→704, 605→727, 606→706, 607→730, 608→790, 609→709, 610→301`), yet is copied verbatim as full Markdown tables in both §19.9 (L6411–L6416) and §26.4 (L9031–L9034).

Collapsing both duplicates into concise pointers to §7.6 L1941 trims redundant tables and removes two future drift sites without losing a single code, rule citation, or owner attribution.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6410,9 +6410,4 @@
 
-The canonical crosswalk (§7.6):
-
-| B3 | 601 | 602 | 603 | 604 | 605 | 606 | 607 | 608 | 609 | 610 |
-|---|---|---|---|---|---|---|---|---|---|---|
-| Canonical | 701 | 724 | 703 | 704 | 727 | 706 | 730 | 790 | 709 | 301 |
-
-724 (ROFR), 727 (withholding) and 730 (pre-certificate construction or service) sit in Firm; 790
-AboveCertificatedMaop (157.20(f)) is Openseason's; 301 SocWall covers conduit. P3b owns 700–710; P3d cites them.
+The legacy B3 601–610 → canonical crosswalk lives once in §7.6. Tariff owns 700–710 (cited by §26); 724 (ROFR), 727
+(withholding) and 730 (pre-certificate service) sit in Firm (§16), 790 AboveCertificatedMaop (157.20(f)) in
+Openseason (§27), and 301 SocWall in Plumb (§6).
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9028,8 +9028,4 @@
 720–739) and Plumb (§6, 3xx walls), with Openseason's own in §27.11 (§7.6, §1.6). B3 proposed them as
-6xx; S3 moved commercial legality to 7xx because 6xx is the gym. The legacy B3 map, kept for provenance:
-
-| B3 | 601 | 602 | 603 | 604 | 605 | 606 | 607 | 608 | 609 | 610 |
-|---|---|---|---|---|---|---|---|---|---|---|
-| Canonical FPLINE-REF- | 701 | 724 | 703 | 704 | 727 | 706 | 730 | 790 | 709 | 301 |
-| Rule | 284.10(c)(5) band | 284.221(d)(2) ROFR | 358.2 affiliate | 2003 policy, basis-linked | 284.7(b)(1) withholding | 342.3 index ceiling | NGA §7(c) pre-certificate | 157.20(f) above MAOP | tariff retention clause | 358.2, 358.6 SoC conduit |
+6xx; S3 moved commercial legality to 7xx because 6xx is the gym (the legacy B3 601–610 → canonical crosswalk is held
+once in §7.6).
 
```


---

<!-- from R3-cod2.md -->
## R3-cod2-08 — Fence EBB archive collection at every entry point

**Sections affected** — §46.14, §47.3, §47.8, §47.12 and §52.3  
**Confidence** — high  
**Category** — robustness

R2-cc2-17 correctly conditions archive-backed gates, yet the only runtime plan predicates in §47.3 are licence, robots and terms checks. A generic source check followed by harvest, a weekly link validator or a manual import can take the same operational dataset path before approval. A GTN host can serve an allowed customer-index snapshot and an off-by-default operational archive, so a host-level grant cannot express the decision. Enforce approval by dataset and action, including redirects and previously issued plans. The pre-approval acceptance test uses mock transport and existing receipts. Current §284.13(c) snapshots remain on their own D-11 route.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -13621,1 +13621,1 @@
-| GATE-DATA-01 | Catalog coverage: every row in §46 has a `SourceCard` with all eleven fields, a tag, and a `last_verified` date ≤ 90 days old; a weekly link check records status codes | 100% of rows; link-check failures open an alert within 24 h | M0 |
+| GATE-DATA-01 | Catalog coverage: each §46 row has its complete eleven-field SourceCard, tag and verification ≤ 90 days old. The weekly link-check uses §47.3 admission, with a recorded, unattempted status for off-by-default archive endpoints | 100% of rows accounted for; attempted link-check failures open an alert within 24 h | M0 |
@@ -13654,7 +13654,9 @@
-1. **Plan (pure).** `fpline-harvest` turns a `SourceCard` and a window into a `HarvestPlan`, reading the
-   `AccessTerms`; none is produced against L4, a disallowed path or a `prohibited` source (FPLINE-REF-341, -343, -340).
-2. **Fetch (effectful, confined).** `fplined --role harvester`, Survey's only process with outbound HTTP, executes the
-   plan through the governor (§47.4). Before each request or redirect it revalidates current terms, URL and path,
-   source scope, access restrictions and the shared host or publisher budget; block notices and terms changes fence
-   active plans. Cooldown and budget persist across restart, and Retry-After is honoured as a minimum. It appends the
-   `HarvestRun` receipt and admits to CAS only scope- and content-validated `RawObject`s.
+1. **Plan (pure) [DESIGN].** Build a `HarvestPlan` only against a `SourceCard` and an admitted operation in
+   `AccessTerms`. For an EBB operational dataset, §47.8 additionally requires an active owner decision that
+   covers this operator, endpoint, dataset and action. Until then return FPLINE-REF-340 and the owner-decision
+   reference, with no executable plan. The admitted §284.13(c) customer-index snapshot remains a distinct source.
+2. **Fetch (effectful, confined).** Before every request or redirect, the harvester rechecks the same source
+   and approval scope, active policy epoch, terms, URL, path, access restrictions and shared budget. Revoke
+   outstanding plans at the fence, including queued retries. The link checker, bootstrap and probe paths use
+   this admission. Persist cooldown and budget, honor Retry-After, and admit only validated bytes to CAS.
+   Append the `HarvestRun` receipt with validated raw-object references and refused or skipped dispositions.
@@ -13666,4 +13668,4 @@
-5. **Manual acquisition.** For hosts that block scripts (`www.phmsa.dot.gov`, `www.ferc.gov`, TSB), a person
-   downloads the file and `fpline survey raw register` records bytes, URL, time and role (never a name). Wayback `id_`
-   captures are a second route, dated by the capture. [DESIGN] *Reason:* bot challenges are access controls; both
-   routes keep provenance. *Alternative beaten:* R6 §0's headless browser, which defeats the challenge.
+5. **Manual acquisition [DESIGN].** An authorized manual acquisition records bytes, source URL, time and role
+   through `fpline survey raw register`. The same dataset approval and acquisition terms bind manual and mirror
+   routes, including Wayback. Existing planning receipts may be replayed offline with their original provenance.
+   Replay issues no requests and never establishes a forward-harvest window.
@@ -13893,1 +13895,1 @@
-| FPLINE-REF-340 | walls (§7.6) | Terms unresolved, or `automated_access = prohibited` |
+| FPLINE-REF-340 | walls (§7.6) | Terms unresolved or prohibited, or no active owner approval for the requested EBB archive operation (§47.8) |
@@ -13909,1 +13911,1 @@
-| GATE-DATA-03 | Politeness: property test of the governor; replay of 30 days of `HarvestRun`s against host budgets and robots sets, with concurrent workers, restart, a long Retry-After, a redirect, changed terms and stale 304 responses | Zero over-budget requests; zero disallowed fetches; no advance of data coverage from unchanged, invalid or partial payloads | M0 (governor); continuous |
+| GATE-DATA-03 | Governor properties and 30-day replay with concurrent workers, restart, Retry-After, redirects, changed terms, stale 304s, and an archive and customer index on one host. Try the off-by-default archive through planned, queued, generic and manual paths, then revoke a scoped approval | Zero over-budget or disallowed requests or admissions, and zero new covered requests after the fence. An independently admitted customer-index fixture still works. Bad, unchanged or partial responses never advance coverage | M0 (governor); continuous |
@@ -15168,1 +15170,1 @@
-| GATE-DATA-01 | §46 | K · catalog coverage | Every §46 row's `SourceCard`: 11 fields, a tag, `last_verified` ≤ 90 days; weekly link check | 100% of rows; failures alert within 24 h | M0 | Source not harvested |
+| GATE-DATA-01 | §46 | K · catalog coverage | §46.14 SourceCard coverage and policy-aware weekly link checks | As §46.14 | M0 | Source not harvested |
@@ -15172,1 +15174,1 @@
-| GATE-DATA-03 | §47 | K · politeness | Governor property test; 30-day replay of `HarvestRun`s against host budgets and robots sets, with concurrent workers, restart, a long Retry-After, a redirect, changed terms and stale 304 responses | 0 over-budget requests; 0 disallowed fetches; no advance of data coverage from unchanged, invalid or partial payloads | M0; continuous | Harvester stopped |
+| GATE-DATA-03 | §47 | K · politeness and admission | Governor and mixed archive/index fixtures in §47.12, including scoped approval and revocation | As §47.12 | M0; continuous | Harvester stopped |
```


---

<!-- from R3-cod2.md -->
## R3-cod2-09 — Enforce dataset grants at the model and replay boundary

**Sections affected** — §7.5, §47.5 and §49.10, INV-DATA-10  
**Confidence** — high  
**Category** — robustness

The transitive grant model from round 1 is sound, and round 2 kept owner approval distinct from rights-holder permission. However, §7.5 uses Public-class worlds as the public replay test and §49.10 admits cards on predictive checks alone. Confidentiality and recipient authorization can both pass while model disclosure, replay redistribution or even internal fit remains outside an input grant. A fitted prior from an internal-fit-only source exercises the gap without changing any licence interpretation. Bind the gate to the existing rights manifest at the point of actual disclosure. Apply it to derived parameters and seed openings that reconstruct them as well as to raw inputs.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1886,2 +1886,3 @@
-- Public leaderboards, replay bundles and robot-docs examples admit only Public-class worlds. A violation is refused
-  in §45's confidentiality-lane block (FPLINE-REF-380–384).
+- Public leaderboards, replay bundles and robot-docs examples require Public-class worlds. Every recipient and
+  operation must also pass §47.5's transitive rights check for the actual fields, bytes and reconstruction inputs.
+  Confidentiality failures use §45's lane codes. An out-of-grant operation uses FPLINE-REF-344.
@@ -13709,8 +13710,9 @@
-tables, fitted cards and exports. An out-of-grant operation or incompatible obligations is refused (INV-DATA-10;
-FPLINE-REF-344). An owner ruling selects a supported disposition or records a permission the rights holder gave; it
-cannot supply one. L4 inputs stay impossible (INV-DATA-05). Fixtures cover a mixed ODbL and attribution case, a
-third-party layer on a government host, and a restricted input used only in fitting, and check that an export keeps
-obligations inherited through the fit. *Reason:* Shadow priors and network artifacts mix L0 federal data with OGL,
-CC-BY, ODbL and AER inputs, and the maximum class drops obligations: an artifact with ODbL and CC-BY inputs owes both.
-*Alternative beaten:* per-artifact legal review, which does not scale to nightly builds; a rebuild from public inputs
-alone stays available where feasible.
+tables, fitted cards and exports. Before fit, transfer to a model provider, actor observation delivery, debrief,
+replay opening or publication, the owning boundary checks the actual recipient, purpose, venue, artifact form and
+effective grant against all transitive inputs. Model and replay eligibility are checked separately from §7.5's
+confidentiality decision. A missing grant, incompatible conditions or unsupported operation refuses with
+FPLINE-REF-344 (INV-DATA-10). The operation receipt records the checked manifest and grant versions. An owner ruling
+may record a rights-holder permission or select a supported disposition. L4 inputs remain excluded (INV-DATA-05).
+Fixtures include mixed attribution and share-alike, a third-party government-hosted layer, and a Public-labelled prior
+permitted for internal fit whose disclosed parameters or replay would be outside its grant. A separately qualified
+rebuild from permitted inputs remains available where feasible.
@@ -14220,2 +14222,1 @@
-- **INV-DATA-15.** A card is used in a Shadow ensemble only after its posterior predictive checks pass
-  (FPLINE-REF-252).
+- **INV-DATA-15.** A card is used only after its posterior predictive checks pass (FPLINE-REF-252) and each intended operation on the card and derived world passes §47.5 (FPLINE-REF-344).
```


---

<!-- from R3-cod2.md -->
## R3-cod2-10 — Separate internal public-source ingestion from the M2 Shadow workbench

**Sections affected** — §6.1, §6.3, §47.2 and §47.11, D-12 milestone split  
**Confidence** — high  
**Category** — correctness

A fresh deployment's first authorized public harvest has no unambiguous world. §6.3 starts ShadowPublic at M2, §47.2 keys harvest under `shp.<dep>`, and §47.11 rejects the Gym surface. Yet D-12 and §47.9 require M0 acquisition and named internal evidence for Ratebase. Using Live to make the call bind a real operator would misuse the mode. Distinguish the M0 internal evidence deployment from the M2 agent workbench. Keep the original anchor and provenance on records promoted or read by the workbench. The runtime collector still needs its service principal and source grants.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1219,5 +1219,5 @@
-The decisive sentence [DESIGN, D-01]: **agents run whole simulated pipeline companies end to end; in any world bound
-to a real asset, agents originate decisions and prepare every effect, and a named human releases it.** The verbs are
-the same in both cases once the adapter binds trusted world and deployment fields. Token minting, actuation and
-clock follow the mode (GATE-CORE-04). franken_pipelines never actuates a real asset, and through M6
-no live output reaches a controller (D-04). Each question below runs as a recipe (`fpline question run`; IW-03).
+The decisive sentence [DESIGN, D-01]: **agents run whole simulated pipeline companies end to end. For a real
+asset, agents originate and prepare. Shadow records eligible counterfactuals without release. In Live-advisory,
+a qualified named human releases only an advisory artifact.** The verbs share a schema once the adapter binds
+trusted world and deployment fields (GATE-CORE-04). Through M6 no live output reaches a controller (D-04).
+Each question below runs as a recipe (`fpline question run`; IW-03).
@@ -1279,5 +1279,5 @@
-D-01's Shadow mode has two world variants (MOR C124): ShadowPublic needs no operator and runs from M2;
-ShadowOperator needs an operator relationship, an owner decision defaulting to none (OPEN-OPERATOR-SHADOW, D-12). For
-Live-advisory no output leaves the project and the M6 API is private (OPEN-ADVISORY-LIABILITY). **Identical across
-modes** [DESIGN, D-01, D-31]: the verb registry, schemas, effect types, refusal codes, the `fpline1:` key grammar,
-robot-docs and the CLI, MCP and TUI projections generated from them.
+D-01's Shadow mode has two world variants (MOR C124). An internal ShadowPublic deployment exists at M0 for
+service-principal public ingestion, acceptance evidence and authorized reads. The agent-facing Shadow workbench
+starts at M2. ShadowOperator needs an operator relationship and owner approval (OPEN-OPERATOR-SHADOW, D-12).
+Live-advisory stays private by default (OPEN-ADVISORY-LIABILITY). The verb registry, schemas, effect types,
+refusal codes, key grammar and generated surfaces are shared [DESIGN; D-01, D-31].
@@ -13866,1 +13866,1 @@
-| `fpline survey source harvest <plan>` | record → `harvest` | Plan id, idempotency key | `HarvestRun` receipt; replay returns `already_prepared` | S, L only, in the harvester role; in G it is refused with FPLINE-REF-305 (§32.2) |
+| `fpline survey source harvest <plan>` | record → `harvest` | Plan id, idempotency key | `HarvestRun` receipt; replay returns `already_prepared` | S, L, authenticated harvester role and §47.3 checks. Internal ShadowPublic ingestion starts at M0. Gym refuses with FPLINE-REF-305 (§32.2) |
```

**First Shadow stop.** With M0 raw ingestion already complete (R3-cod2-10), the quarter-start brief and agenda can be read. The first otherwise eligible WF-10 nomination preparation encounters no minter and the shipper's private nomination can lack an independently observable target (§46.13). The plan simultaneously promises a registered counterfactual for every effect and treats it as a completed workflow step. The agent has no typed no-target continuation. The same gap recurs at the first invoice even if a public schedule was ingested (R3-cod2-06). Automatic release is unavailable in Shadow by D-01.

| Illustrative checkpoint | Existing verb and record | Gym effect and gate or refusal | Shadow disposition |
|---|---|---|---|
| January, WF-01 | `company show --brief`, `company agenda show`, `workflow run WF-01 --trigger <record>`; `cbr_`, `wfr_`, quarter's `drf_` | GATE-AGENDA-01 and GATE-WF-01. Read within the principal's lane; a disallowed memo refuses 301/302. WF-10 close belongs to its own occurrence | Read the visible agenda. An absent external receipt remains an external dependency |
| January and monthly, WF-10 | `gasday nomination prepare`, `gasday schedule prepare`, `gasday allocation prepare`, `prover balance-close prepare`, `tariff true-up prepare`, `tariff bill prepare`; `nom_`, `sch_`, `alc_`, `tup_`, `bil_` | `nom`, `sched`, `alloc`, `trueup`, `bill`; GATE-CORE-08 and KA-TRF-01/-02. Allocation mismatch 101; skipped tracker 710; unknown delivery uses `effect reconcile <key>` | Eligible public forecast or issuer observation only. A counterfactual cannot close the title ledger or issue the bill |
| February, WF-06 | `gasday ofo prepare`; `ofo_`, notice and crediting records | `EFFECT-OFO-POST` and GATE-WF-01; 746 without tariff criteria and 607 for an unsupported lane | RQ-EBB is unavailable while the archive is off. No authorization to post a notice |
| April, WF-08 | `stamp calendar show`, `stamp draft prepare <form> --period`; `drf_`, `dsa_` | Draft passes GATE-FILE-02 where applicable; issuer act is a distinct `SimAct`. Draft represented as filed refuses 795 | Compare the draft with independently ingested filed evidence. The owner/operator act is outside the robot recipe |
| May, WF-04 | `firm rofr check <cr_>`, `firm renewal-value run <cr_>`, `manifold record run --family <f>` with the card's recontracting family binding; `rcd_`, `pev_`, `cr_` | Renewal or turnback needs a declared domain act and capacity-right receipt before the WF-02 handoff. KA-CAP-01 and GATE-WF-01; 724/725 as applicable | An obtainable customer-index snapshot can update evidence. The snapshot alone cannot establish renewal disposition |
| June/July, WF-02 | `tariff ratecase prepare`; `red_`, possible `rfd_` or oil screen | `ratecase`; GATE-DEC-04, GATE-CORE-07 and GATE-WF-01. Insufficient operative status refuses 222 | A separately registered public docket outcome can resolve on eligible filings. No local filing or refund approval |
| August, WF-03 | `hoop assessment-plan run`, `hoop dig-order prepare`; `igp_`, `cpg_`, `rcl_` | Add-only floor under KILL-HOOP-1. Dropping an action gets 402. Verified work, booking and recovery each need their own receipts | Public evidence supports a gap or screen. Without operator inputs, hold the affected dependent determination and preserve known clocks |
| September, WF-05 | `openseason option run`, `openseason stage run`, `stamp draft prepare`; `xop_`, `oss_`, `fid_`, `rgc_` | GATE-OSN-REGIME and GATE-WF-01. Analysis and filing drafts precede an authorized stage/FID act. Service before certificate refuses 730 | Dated public progress can be ingested. A modelled option has no authority to open the season or commit spend |
| October, WF-07 | `dealroom case register`, `dealroom diligence run`, `dealroom value run`; `aqc_`, `acq_` | `aqc` records the frozen case. Bid or close needs a distinct authorized effect and receipt. GATE-CAPX-02; editing the frozen case refuses 291 | An announcement opens an as-known case. Public closing evidence cannot substitute for the company's bid or integration authority |
| November/December, WF-09 | `manifold record run --family <f>`, `stamp draft prepare`, `openseason program run`; `abn_`, `red_`, ARO postings | Application as draft and a separate authorization/implementation path. GATE-DEC-04; 793 or 794 for an unauthorized or rights-stranding alternative | Decline or authorization can be tracked as evidence, but an observed filing grants no release power to the workbench |
| Each handoff, release docket | `effect list --awaiting-release`, `effect status <eff_>`, `effect reconcile <key>` | The sealed persona's outcome is visible only on delivery to the actor. With an information request the agent needs an atomic successor (R3-cod2-04). Missing release token 304 | The awaiting-release list refuses 305 by design. The agent needs an analysis or registered-forecast disposition, never an approval wait |

## Checked round-2 changes

- The deployment-qualified world segment fixes the historical cross-deployment collision. Keep it and its server-assigned mapping. R3-cod2-05 addresses the distinct request-versus-witness digest problem.
- Keep the release-wide retirement boundary and custody of shared seed material while a sibling remains open. R3-cod2-07 separates the verifier's two input contracts.
- The early-stage archive firewall and the independently obtainable current customer-index snapshot follow FINAL D-11/D-13. R3-cod2-08 enforces that distinction at runtime.
- The full verification snapshot and the statistical release rules belong to their assigned lanes. This review uses the adopted amendments as binding inputs and proposes no statistical revision.


---

<!-- from R3-cod2.md -->
## R3-cod2-15 — Use evidenced availability rather than publication deadlines or observation dates

**Sections affected** — §9.6–§9.8 and §47.7, GATE-CORE-10  
**Confidence** — high  
**Category** — correctness

Example 9-A infers nonavailability because a posting is not yet due, and the public-data hook specifies a gas-day stamp without separating when CER published the row. A no-notice value posted early can be admissible in the decision cut, and a CER row fetched weeks after its gas day cannot become available at the start of that day. §47.7 stores an evidenced publication interval but compares a scalar publication time when picking the latest vintage. Use the upper endpoint for availability and distinguish an unresolved order from a supported sequence. The impact is lookahead in the first public forecast or needless refusal of timely issuer evidence. This is the decision-view clock, with the D-26 first-disclosure cutoff still owned separately.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2307,7 +2307,6 @@
-**Worked example 9-A: a lookahead refusal.** At 9:00 a.m. on gas day 2027-03-16 an agent builds a feature for a
-LAUF estimate about gas day 2027-03-15 (a nowcast under D-26, never counted; §10.4), and asks for the no-notice
-volume at a city gate. The posting is not due until 11:30 a.m. CCT on 2027-03-18 (284.13(d)(1)), so its
-availability_time is later than t_dec. The query returns `not_observable{reason: not_yet_available}`, and a recipe
-that forces the value is refused with FPLINE-REF-208. The scheduled quantity at the same point is available: OB-OAC
-posted it each cycle, last at ID3 on 2027-03-15. The same rule stops the gym leaking truth through end-of-day
-measurement fields before the simulated posting time.
+**Worked example 9-A [DESIGN]: a lookahead refusal.** At 09:00 CCT on 2027-03-16 an agent asks for the preceding
+gas day's no-notice volume. In this fixture the posting is absent from the decision cut and its first verified
+availability is 2027-03-18. The query returns `not_observable{reason: not_yet_available}`; a recipe forcing it
+refuses with 208. A matching early posting in the cut with proven availability before the decision would be
+eligible. The deadline describes OB-NONOTICE's due clock. The scheduled quantity posted at ID3 is a separately
+typed record and can be read if it is in the cut.
@@ -2333,3 +2332,3 @@
-commercial clock on the DES clock, injects DST days, late postings, missed cut-offs and late corrections, and scores
-timeliness under compliance. Public-data hooks: an EBB posting's own time becomes availability_time; CER daily CSVs
-are stamped on their own gas day (B2 Q5).
+commercial clock on the DES clock, injects DST days, late postings, missed cut-offs and late corrections, and scores
+timeliness under compliance. In public data, a posting's supported availability and the gas day it describes are
+separate stamps. CER daily rows use the gas day for physical support and evidenced publication for availability.
@@ -13741,5 +13740,6 @@
-- *Operational as-known-at t* pins the decision's admitted evidence cut and parser, then applies the source vintage
-  rule fact(x, t) = the admitted vintage v of x with the greatest publication_time(v) ≤ t. Bytes fetched or facts
-  newly inferred by a later parser after t are not visible at t.
-- *Historical public-as-of t* is a labelled reconstruction. It may admit bytes recovered later only with independent
-  evidence for the exact historical vintage and its publication before t. Unknown publication stays unknown.
+- *Operational as-known-at t* restricts to the decision's admitted evidence cut and parser, and to vintages
+  whose latest supported availability for the deciding principal is ≤ t. Select the latest eligible vintage under
+  the issuer's explicit revision ordering. An unresolved order or availability interval crossing the cutoff cannot
+  supply a newer value (FPLINE-REF-208 or 207 as applicable).
+- *Historical public-as-of t* is a labelled reconstruction. It may admit later-recovered bytes only with
+  independent evidence that the exact vintage was public by t. Unknown publication stays unknown.
```


---

<!-- from R3-cod2.md -->
## R3-cod2-16 — Bind the first-disclosure evidence to the resolution and propagate a corrected eligibility decision

**Sections affected** — §10.4, §47.6–§47.7 and §50.8, D-26 proof lifecycle  
**Confidence** — high  
**Category** — robustness

The archive receipt currently timestamps the raw-object hash set. That does not bind which row, channel, publication evidence or resolving vintage was used. §50.8 then says revisions never rescore, but GATE-CORE-12 seeds a matching earlier disclosure found later. A truth-preserving vintage freeze and a corrected precedence finding are different operations. A correction should invalidate a previously counted proof and dependent release claims without replacing the registered target value or rewriting the score history. Keep affected comparisons under the existing AM-11/AM-31 disposition. The test is a mirror with exactly the registered observation preceding a receipt that had passed on the later resolving release.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2426,6 +2426,3 @@
-- *Identity rule.* Each family preregisters its source-channel search and the rule matching a disclosure to the target
-  by quantity type, system or point, target period and applicable cycle or revision. A later snapshot or archive of
-  the same observation does not restart the clock. An earlier preliminary estimate or a different cycle is a
-  disclosure only if it already discloses the exact registered observation. For Monchy, the pipeline's EBB scheduled
-  quantity is another quantity type and sets no cutoff; the first CER CSV carrying the row does, and a re-download
-  does not move it.
+- *Identity rule.* Freeze the channel search and matching rule by quantity type, system or point, target period,
+  and applicable cycle or revision. Compare every matching source and mirror per §50.8. A scheduled quantity is
+  a different observation from CER throughput. A re-download of either cannot move its prior disclosure later.
@@ -11517,1 +11514,1 @@
-| 608 | Forecast anchored after its resolving publication (cited by Part II) | 620 | Leaderboard entry before GATE-GYM-NULL-01 |
+| 608 | Counted forecast with an invalid or missing §10.4 timing proof, including a nowcast presented as counted | 620 | Leaderboard entry before GATE-GYM-NULL-01 |
@@ -13729,6 +13726,5 @@
-A fact's identity is its provenance (raw sha256, parser id and version, locator); equal values with different
-provenance are different facts. Each `HarvestRun` closes with a manifest whose Merkle root covers its raw hashes;
-for reality-lane resolution sources the root is externally timestamped (RFC 3161 TSA or a transparency log, per B2),
-so no resolution can be edited after scoring [DESIGN; B2 §8.10; D-26]. Hashing is over received bytes. *Reason:*
-PUDL nightly and the CER CSVs are rebuilt in place; only the byte hash proves which build was used. *Alternative
-beaten:* hashing parsed tables, which hides upstream rebuilds.
+A fact's identity is provenance (raw SHA-256, parser id and version, locator). A HarvestRun closes with a
+manifest over the exact received bytes. For a reality-lane resolution, externally timestamp the canonical
+resolution manifest as well (§10.4, §50.8): target identity, frozen resolving vintage and parser, raw refs and
+locators, matched channel evidence, search rule version, and the supported cutoff used for the disposition.
+The timestamp binds this record. Publication evidence establishes the source's disclosure time. [DESIGN; D-26]
@@ -14380,14 +14376,12 @@
-A `ResolutionSource` binds a question family to a source key and a resolution rule: the frozen resolving vintage
-resolves; revisions are recorded but never rescore (INV-DATA-16); manifests are timestamped (§47.6). [DESIGN; D-26]
-**First public disclosure (B7 D-26 (b), F76) [DESIGN].** It also carries the evidence that a receipt precedes the
-target-period start and the earliest verifiable public disclosure of the same observation. *Preregistered per
-family:* the start in UTC (gas days at 09:00 CCT converted; filing periods at 00:00 UTC on the first day, before
-local midnight in every US zone); the source-channel search (original posting, mirrors such as PUDL or
-open.canada.ca, the resolving release); the identity rule (quantity type, system or point, period, cycle or
-revision). *Stored per observation:* the earliest disclosure, its channel, evidence and cutoff: the provider's
-timestamp in UTC; a UTC date alone gives 00:00 UTC, another zone's date its earliest supported local midnight;
-uncertainty gives the earliest defensible cutoff against the latest defensible receipt time, and unprovable
-precedence withholds the observation. *Never evidence:* a period label, first fetch or local commit time; a later
-snapshot, mirror or archive never restarts the clock; an earlier estimate or other cycle counts only if the identity
-rule finds it already discloses the registered observation. An EBB Timely target is disclosed at its prior-day
-`posted_at` (§47.7); a Q4 target built as annual less Q3 YTD once both are public.
+A `ResolutionSource` binds the registered question family, source and frozen resolving-vintage rule [DESIGN; D-26].
+Revisions to the outcome leave the target value and its original score history immutable. Resolve the timing
+proof using §10.4's registered UTC target start, channel search and exact observation identity. EBB `posted_at`
+is source-channel evidence. A matching earlier mirror can control the cutoff. A derived target such as Q4 is
+disclosed when the exact registered operands are verifiably public or the exact target is posted earlier, as determined
+by the frozen identity rule.
+
+Store each matched observation's disclosure evidence and supported cutoff in the timestamped resolution manifest
+(§47.6). When later evidence changes the earliest verified cutoff, append a superseding eligibility disposition
+and mark dependent records stale under the registered rule. A formerly counted receipt that fails the corrected
+proof refuses with 608. Keep the prior proof and outcome in history and apply the existing §10.4 and §36.3
+schedule, fallback and withholding rules to any dependent comparison.
```

