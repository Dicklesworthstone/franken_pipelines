# PR3 B01 bead polish

## Beads changed

- **BD-001** assigns the existing standalone roster check and schema-only scaffold fixture to the workspace bead under L7-05. The pinned empty fixture checks scaffold shape. BD-004 authors the declared profile registry, BD-005 validates it, and BD-008 supplies both-lane CI evidence. The prerequisite owner decision and per-runner coverage still govern.
- **BD-007** compares canonical flag names across the bootstrap and TOML registries, accounting for documented row order. A missing or extra flag withholds the static receipt and produces a diagnostic.
- **BD-009** keeps the dated 266-row receipt and records the PR3 rerun. BDF7-02 requires formal bootstrap and TOML lookup parity for all 268 live codes. A regression test distinguishes a provenance-only mention of 625 or 711 from an eligible row.
- **BD-016** computes both ends of a gas day from the registered local start, preserving the pinned Chicago DST cases. A labelled synthetic start-time contrast catches a hard-coded 09:00 override. Real unverified tariff clocks retain the OPEN-SUB-2 disposition.
- **BD-018** requires live identity parity at 268 even when an incorrect replacement preserves the count. The persisted refusal-row shape follows §44.2 and the approved semantics stay with BD-036. The gate row declares a wording-corpus selector and the witness binds its resolved digest.
- **BD-022** aligns the durable-publish helper to §39.3. Both the default BD-109 path and a separately registered independent M0 qualification must match the backend manifest and have an admitting support ADR.
- **BD-024** resolves the stale OB-SEAL risk note. The CAS journal owns replay and terminal transitions, and BD-028 supplies canonical metadata for registry and integration checks.
- **BD-027** tests its obligation deltas on BD-028’s persisted open, resolve and overdue transitions, including a walled record. The production contract now has an explicit prerequisite.
- **BD-028** states the CAS journal boundary alongside its obligation metadata and automata. It tests the exclusive D + 3 cutoff with observed publication immediately before, at and after 11:30 CCT. All three receipts retain independent availability evidence.
- **BD-029** uses the same pinned schedule and fault recipe when asserting byte-identical replay. Across distinct DPOR schedules the protocol invariants still apply, as do the 1,000 CI seeds, 10,000 nightly cases and boundary-coverage checks.
- **BD-030** applies L7-02 to the existing WP-30 replay. Its artifact-backed edges govern bead scheduling, while WP-30 edges are excluded from the package coordination projection.
- **BD-264** publishes the independently reviewed manifest and 300-pair corpus digests for the declared selector. BD-097 records the resolved witness on the candidate, so pre-freeze registry authoring can precede corpus publication. The wrong-version, substituted-corpus and unresolved-input cases cannot qualify.
- **BD-384** independently replays the exclusive D + 3 cutoff alongside the existing filing, holiday, posting and unavailable-calendar controls.
- **BD-385** distinguishes duplicate generated spans from multiple legitimate spans in one file. A same-file gate and OPEN fixture checks both outputs and preservation of surrounding prose.

## Beads created

None. The existing work orders and independent replay suites cover the corrected responsibilities. The creation ledger is empty.

## Edges added

| Dependent | Prerequisite | Basis |
|---|---|---|
| BD-027 (`fpl-bd-027-vlm`) | BD-028 (`fpl-bd-028-lkv`) | §39.8 requires opened, resolved and overdue obligation deltas. BD-027 reads BD-028’s committed record contract and exercises its real persisted transitions. Both beads are M0 WP-02. |

The complete prerequisite sets of BD-107, BD-184, BD-204, BD-215, BD-223, BD-226, BD-231, BD-240, BD-135 and BD-042 were invariant when adding the edge. The package projection was also invariant.

## Proposals and cross-batch handoffs

- The formal bootstrap table remains a lead-owned sync under L6-05 and L7-05. Mirror 625 and 711 as formal rows using the allocated names and exits already in §7.6. Retain the legacy count as a historical receipt. The pre-freeze registry work orders now express and test the target. BD-036’s older proposed `owner` and `cause` columns also need reconciliation with its round-6 §44.2 acceptance wording. Preserve the typed relation checks using its existing semantic ownership.
- BD-096 reaches BD-264 through BD-019. Its exported body mentions GATE-WORD-01 without naming BD-264’s manifest or the applicable per-flag and overall denominator evidence. The render owner should cite that exact corpus and scoped counts under §6.5/BDF-009. BD-091’s separate Stamp subset stays distinct. This requires a consumer-body clarification and the graph already supplies the artifact.
- BD-100 obtains profile admission through BD-238, which binds the declared BD-004 manifest digest. The rebuild witnesses should cite that declaration through the matching admission receipt, alongside the resolved closure and separate `k` and `f` results. BD-097 binds the exact inputs it cites. The transitive producer path is present.
- PR2 carry-forward checks confirmed BD-097’s direct BD-010 dependency, BD-107’s both-lane CI and early-sweep receipts, BD-160’s direct BD-384 dependency, the BD-050 bootstrap handoff, the BD-103 parser census, BD-046/109’s candidate versus support boundary, the registered BD-310 decision operation, and BD-243/245’s distinct fixture-qualified and authored-registry scopes. Keep those handoffs and BD-232’s fixed allow-list.
- Other L7-05 registry items stay with their plan-named owners or their milestone decomposition. No B01 work requires an AM-23 writer, a new public verb, an owner-scope link or a statistics change. The default gates and withheld outcomes remain in force.

## Design proposed at polish PR3

No new product design. Fixture expansions exercise the existing plan contracts. The scope of the synthetic calendar contrast is recorded in BD-016.

## Plan and review defects

- **§57.3 / §0.8 bootstrap mirror.** On the reassembled plan, `python3 -B planning/tools/plan_lint.py COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` reports zero error-class findings, nine FPIPE warnings and one NUM-UNLABELLED summary warning. Its bootstrap count is still 266. REGISTRIES lists 625 and 711 in round-6 provenance, while the formal table lacks their rows. The operative §57.3 target is 268 with parity against §7.6. The conversion row’s 266 is historical.
- **§57.3 BD-001, BD-020 and BD-030 import wording.** The conversion rows still describe both CI lanes at workspace-root closure, two hard-false halves, and an acyclic package slice graph. The controlling clauses are §§55.3, 56.3, 52.3 and 57.6. Apply these before interpreting the historical rows. The live B01 work orders reflect BD-001/008 split qualification, three keyed hard-false receipts, and package coordination groups.
- **§57.7 rule 9.** Its universal harness-first wording still overlaps the named early-log exception. The six early tests use BD-276; BD-042 qualifies the sample protocol and BD-097 validates cited logs on admission. A blanket reverse dependency would change the validated cut and can create cycles.
- **§57.7 rule 4.** The shortcut describes a 1.15× block “until” an amendment is approved. BD-003 applies the inclusive ceiling in §42.4 to the governing budget, including with an ADR on the margin fixture. An approved revised budget changes the denominator and does not waive the ceiling.
- **R7-from-beads BDF7-06.** The M1 witness description names WP-17/WP-20 for BD-312, BD-149 and BD-152. The actual endpoints are WP-02/WP-19, as recorded in §57.6. The listed M1 strongly connected component is correct.

## Verification and verdict

- **Batch checker** — 35/35 clean before and after. The batch included all four PR1/PR2 additions. All 14 changed descriptions have ten sections and match the exported tracker bodies. Unit, property/metamorphic, independent golden, negative and end-to-end JSONL requirements were retained. The other 21 bodies required no change.
- **Class-M quoters** — BD-009 and BD-018 preserve the BDF7-02 observation and target. BD-011 and BD-013 already treat the 2025-01-01 entry point as a version-specific regression fixture, resolve later filings by their declared taxonomy, and keep the 2025-04-01 Page 520 calculation-linkbase pin separate. The 2026-04-01 fixture and legacy VFP DBF stay in scope. BD-053’s tracker title belongs to its batch.
- **Bead DAG** — 355 beads, 1,407 resolved blocking edges, zero cyclic nodes, one root (BD-001). `br dep cycles` found none. The complete exported graph was used for the closure and coordination check. BV robot insights, plan, suggest, alerts and priority also ran. The 1,407-edge verification export SHA-256 was `b527e2f1c408003f8f3d8b3d99e677408aed8ea1fcafb58bce4e4b71a0bacbe5`.
- **Package coordination** — 60 slices, 224 edges. Same-package and WP-30 edges were excluded. Cyclic components are M0 WP-09/11/12/15, M1 WP-02/04/12/14/16/17/19/20, and M2 WP-20/21. BD-082 → BD-083 consumes the pinned census, and BD-085 → BD-074 consumes COS terms and status. BD-312 → BD-149 consumes the Gym exchange journal, and BD-152 → BD-312 consumes the durable audit writer and 543 failure path. BD-188 → BD-185 consumes the fitted RegCo fixture, and BD-356 → BD-188 consumes the applied settlement inputs. These handoffs remain justified. The 59-slice, 167-edge projection and the B09 import counts are historical.
- **Closures** — GATE-DLV-00 through -06 contain respectively 124, 231, 278, 295, 305, 307 and 312 distinct prerequisites. The §55.10 and §57.6 firewalls passed. Every closure excludes WP-06/28/31 and BD-056/067. M0–M2 also exclude WP-18, BD-170 and later milestones. M3–M6 each include exactly BD-145/196/214 from WP-18. Ratebase BD-240 has 92 prerequisites and excludes WP-17/18/19, BD-090 and BD-142. BD-090 is outside BD-107 and inside BD-184. The filing-clock and M1 wall-witness split also passed.
- **Binding inputs** — R5_EXT, R2_STATS, R1_STATS and B7_FINAL hashes matched §0.8. The reassembled plan retained SHA-256 `3a60f632772399ad81ec03fcf510a20ebd36c2ea25ea70c0e2f66f9719d6d04a` across this pass. PR3 exercised the tracker and planning checks.

- **Final concurrent cut** — The shared export advanced to 1,408 edges (SHA-256 `eccda0d1f93471fb6f0edddb0fa14274900144210d009412b6133f0eb3eaaaec`). On this cut all 35 assigned beads remain clean. The 14 saved bodies, one B01 edge, seven delivery closures, Ratebase and scoped closures, and the package projection verified again.

**Verdict — material.** Fourteen work orders corrected, zero new beads, one blocking edge added.
