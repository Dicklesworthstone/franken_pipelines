#!/usr/bin/env python3
"""Emit auditor-A5's B5-substrate audit records as JSONL (one object per claim)."""
import json, sys

RUN = "20261127T235105Z"
AUD = "auditor-A5"
TS = "2026-11-28T02:43:01Z"
R = "planning/mor/.mor/run-20261127T235105Z/repro/B5-substrate/"
P = "/Users/jemanuel/projects/"
FSIM = "frankensim@3da30373ccca46e61f429aea37232205633ac469 (claim commit; HEAD is now 93cb0d8678, 3 commits later, touching only apps/kitchen-web)"
ASUP = "asupersync@9c64d5d890577de8d5ae414adf8250c14bc196bd"
FA = "franken_accounting@b91345bc593669140b3b748cac98781b3ece8c92"
MIN = "franken_mining@ac1f7c0646 (claim) and HEAD 408f1e12501f6c93584bc4d9853acaad0ad79104"
FSQL = "frankensqlite@9433883bb38c2c7290326eb85f8bfc111b4717d4"
ROB = "franken_robotics@a69b9f1a72f7bb93b9a23e2bb06e806cb9863d2f (claim cited 4ae4b6ee4b, 2 commits earlier)"
FGDB = "frankengraphdb@2be9e1312adada4053afea6897c7d7fddaac05db"

recs = []
def add(cid, outcome, corrected, evidence, execution, resolution, alt, indep, unc, impact):
    recs.append({
        "run_id": RUN, "audit_id": f"A-B5-substrate-{cid}", "claim_id": cid, "auditor": AUD,
        "outcome": outcome, "corrected_statement": corrected, "evidence_inspected": evidence,
        "execution_performed": execution, "resolution_analysis": resolution,
        "alternative_or_defeater_check": alt, "independence_assessment": indep,
        "remaining_uncertainty": unc, "decision_impact": impact, "audit_timestamp_utc": TS,
    })

add("C010", "PARTIALLY_SUPPORTED",
    "Through M3, FA cannot be linked into the main 0.7.0 graph and should not sit in the gym's inner loop. It is pinned to asupersync =0.5.0 at git rev 78b64636e (= tag v0.5.0, L62-64, with a [patch.crates-io] to the same rev), so it runs as a subprocess or embedded in a separate workspace on its own pins. Its README status is RED (verified at 46e48c36102d, 2026-11-23). It has no FERC USofA, ASC 980 or AFUDC content (zero matches anywhere in the repo at HEAD) and no Dth, Mcf or bbl units (13 unit rows). Mining measured a post at 118 ms rising to 439 ms over 300 posts IN A DEBUG BUILD, modelled as t(n) = 0.118 s + 1.07 ms x entries already in the book. The 10^5-entry figure is FA-ACC-09's target envelope (p99 <= 2 s per post), not a measured capacity, and a 10-year monthly-summary episode (about 1.2-3.6 x 10^5 entries) exceeds it. The design conclusion holds: a local exact shadow ledger with FA-compatible IDs and idempotency grammar, certified FA as an optional evaluation tier, and no milestone deliverable blocked on FA. 'Cannot carry pipeline accounting through M3' is conditional on FA not landing F-1, F-3 and a scale fix before M3; it is not a deduction.",
    ["E036", "E037", "E040", "E042", "E043", "E079", "E088", "E006",
     P + "franken_accounting/Cargo.toml:58-86, 134-147 @ " + FA,
     P + "franken_accounting/registries/units.toml (13 [[unit]] rows: USD..EACH)",
     P + "franken_accounting/README.md:16 (verified-status RED at 46e48c36102d) and :26 ('implementation in progress', 2026-11-23)",
     "git grep -i 'FERC|ASC 980|AFUDC|Uniform System of Accounts|regulatory asset' over all of " + FA + " -> 0 files",
     P + "franken_pipelines/planning/research/R5_franken_accounting_fit.md:625-627, 693, 760, 1042-1043",
     P + "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md:4296 (debug build), :4704",
     P + "franken_mining/planning/brenner/B5_wedge_sequencing_premortem.md:358-367 (rule [DESIGN])",
     P + "asupersync: git rev-list --count 78b64636e..v0.5.0 = 0 and v0.5.0..78b64636e = 0"],
    "git show / git grep reads only; no build.",
    "Pin, patch, RED status, unit registry and missing regulatory-accounting content reproduce exactly at the stated FA commit. Source-fidelity defects: (a) the 118 ms + 1.07 ms/entry cost is a debug-build measurement by mining (mining plan :4296; R5 :625), and the claim drops that label; (b) 10^5 is a target envelope, not FA's measured limit; (c) 'can run only as a subprocess' omits the separate-workspace embedding that the claim's own certified tier relies on (E040, C108). Even a release build several times faster keeps the cost O(book), so the inner-loop conclusion stands. The B5 §5.4 rule is mining's DESIGN rule, adopted here by analogy, not a binding authority.",
    "Release-build FA speed could change the shadow-ledger sizing, but not the O(n)-per-post shape or the missing units. FA's 193 commits in the last 7 days mean F-1 units could land quickly. That turns the M0-M3 'cannot' into a revisitable gate; it does not defeat 'do not block on FA'.",
    ["A5-git-show-FA-manifest-and-registries", "A5-git-grep-FA-content", "A5-read-R5-and-mining-plan-source-of-measurement"],
    "No release-build measurement exists. Whether FA lands units before M3 is a forecast.",
    "Keep the shadow-ledger-first design. Every FA performance number in the plan must carry 'debug build, measured by mining' and the envelope must be labelled a TARGET.")

add("C011", "VERIFIED",
    "frankensim's commit rate fell by more than an order of magnitude after the 2026-11-09 operating-rules commit (4c99070825, 2026-11-09T18:24-05:00, which adds AGENTS.md §'1. Compose, do not enumerate'). ISO weeks (commit-local dates, full git log at 3da30373cc): W41 356, W42 1,225, W43 1,335, W44 2,840, W45 6,517, W46 1,405, W47 45, W48 161 (to 27 Nov). Daily counts from 10-28 to 11-09 range 224-1,301; from 11-16 to 11-27 they range 1-55. E026's 'hundreds of commits per day' is stale as a current rate. The causal link to the rule remains a hypothesis.",
    ["E083", "E026", "E022",
     R + "churn_frankensim.txt (output of scripts/churn_a5.py on " + FSIM + ")",
     P + "frankensim/AGENTS.md:238 and git log -S'do not enumerate' -- AGENTS.md -> 4c99070825"],
    "python3 -I " + R + "scripts/churn_a5.py /Users/jemanuel/projects/frankensim 3da30373cc (full git log, no --since pruning; author and committer dates identical histograms)",
    "My independent histogram reproduces P00's weekly counts exactly and P05's daily ranges exactly. It reads the full log rather than --since, so the clock-skew undercount P00 mentions does not apply.",
    "The burst could resume, or the drop could be specific to this period. The claim scopes itself to 'current rate', so neither defeats it. The rule-commit date coincides with the drop (11-09: 793 commits; 11-10: 141), but coincidence is not identification.",
    ["A5-full-git-log-histogram"],
    "Low for the counts. Persistence of the low rate is unknown.",
    "Do not size the frankensim posture on the October burst rate. Re-measure at plan freeze.")

add("C012", "PARTIALLY_SUPPORTED",
    "At frankensim commit 3da30373cc (2026-11-27; still true at HEAD 93cb0d8678), structural incompatibilities with a 0.7.0 suite graph persist. The toolchain is nightly-2026-07-06, against asupersync's nightly-2026-08-31. The workspace has [patch.crates-io] asupersync = { path = \"../asupersync\" } (Cargo.toml:200-201), and crates such as fs-exec and fs-fft use ../../../asupersync paths. The COMMITTED Cargo.lock (last changed d2a4438708, 2026-11-22) holds a single asupersync 0.6.2 (path source) and fsqlite 0.5.0, so it is stale against the 0.7.0 checkout. The 'asupersync 0.6.2 and 0.7.0 both in Cargo.lock' state, with path fsqlite 0.5.1 -> registry asupersync 0.6.2 and two franken-kernel versions, exists only in the UNCOMMITTED working-tree Cargo.lock of the shared checkout (git status: M Cargo.lock, +285/-89).",
    ["E081", "E080", "E035",
     P + "frankensim/rust-toolchain.toml @ " + FSIM,
     "git show 3da30373cc:Cargo.toml lines 200-201",
     "git show 3da30373cc:Cargo.lock parsed with tomllib: asupersync 0.6.2 PATH only; fsqlite 0.5.0",
     P + "frankensim/Cargo.lock working tree parsed: asupersync 0.6.2 registry + 0.7.0 path; franken-kernel 0.6.0 registry + 0.7.0 path; fsqlite 0.5.1 path -> asupersync 0.6.2",
     "git -C frankensim status --short (Cargo.lock modified); git log -1 -- Cargo.lock -> d2a4438708 2026-11-22",
     P + "asupersync/rust-toolchain.toml:7 @ " + ASUP],
    "python3 -I tomllib parse of the committed and working-tree Cargo.lock (read-only).",
    "Toolchain mismatch and path dependencies are verified. The two-version lock is real but belongs to uncommitted local state that another agent's cargo run produced. It is not a property of commit 3da30373cc, which is how the claim attributes it. Either state is incompatible with a single-0.7.0 graph, so the claim's conclusion survives.",
    "The working-tree lock could be committed later, which would make the claim's wording true. Until then, a reproducible statement must cite the committed lock.",
    ["A5-git-show-committed-lock", "A5-working-tree-lock-parse"],
    "Low. The working-tree lock may change or be committed at any time.",
    "Cite file:line@commit for the committed lock. The dirty lock is itself evidence that running cargo in the shared frankensim checkout rewrites its Cargo.lock (supports C104 and C105 step 5).")

add("C013", "PARTIALLY_SUPPORTED",
    "Two ways of consuming fs-exec-reaching frankensim crates (fs-la, fs-time, fs-gas, fs-airflow, fs-material, fs-ports, fs-system, fs-cli, fs-matdb-store) fail or are hazardous. fs-exec declares asupersync = { path = \"../../../asupersync\" } for every target (non-wasm and wasm), and fs-fft declares it as well. (1) As a git dependency the out-of-repo path does not resolve: a synthetic probe reproduces 'no matching package named rt found' for the exec analogue, while the leaf analogue resolves. (2) As an unpatched path dependency it would add a path-sourced asupersync package id beside the registry 0.7.0 that fsqlite HEAD (and fsci-conformance, or ftui-runtime with asupersync-executor) request. (3) Direct consumption does work with path dependencies on the shared checkout plus [patch.crates-io] asupersync = path ../asupersync: franken_robotics does exactly this. Its Cargo.lock has one asupersync 0.7.0 (path) and 111 fs-* packages, including fs-exec. The costs are that the graph sits on an untagged asupersync working-tree rev (robotics pins d07d888, 141 commits past v0.7.0), the sibling directory layout must be reproduced (robotics uses rch snapshot roots), and asupersync's checkout moves daily (216 commits in the 168 h to 2026-11-28T00:00Z). The worker, subprocess, pattern or lift posture is therefore a justified reproducibility and governance choice, not a structural impossibility.",
    ["E110", "E081", "E115", "E080", "E083", "E023", "E030", "E035", "E014",
     "git show 3da30373cc:crates/fs-exec/Cargo.toml (non-wasm and wasm target tables both path ../../../asupersync)",
     R + "closure_nonleaves_3da30373cc.txt (scripts/closure_a5.py: fs-exec in every listed closure; asupersync importers fs-exec and fs-fft)",
     R + "cargo_semantics_probe.log (scripts/cargo_semantics_a5.sh)",
     P + "franken_robotics Cargo.toml:29-30, rust-toolchain.toml, franken-stack.lock FD-FSIM/FD-ASUP rows, Cargo.lock (one asupersync 0.7.0 PATH; fs-exec present; 111 fs-* packages), crates/frob-fsim/Cargo.toml @ " + ROB,
     P + "asupersync: git rev-list --count v0.7.0..d07d88811f = 141; v0.7.0..HEAD = 197"],
    "zsh " + R + "scripts/cargo_semantics_a5.sh <scratchpad>/mor_audit/cargo_probe: cargo metadata only (no compilation), isolated CARGO_HOME and target in scratchpad. Case git_leaf exit 0; case git_exec exit 101 'no matching package named `rt` found'.",
    "Premises (1) and (2) are confirmed: (1) dynamically, (2) by standard Cargo source identity (asupersync has no `links` key, so two ids coexist silently). The conclusion 'can be used only through a worker/subprocess, pattern or lift' is contradicted by a working sibling: robotics consumes many fs-exec-reaching crates directly in one graph with one asupersync id. The claim folds (3) into 'fails' when it is really a cost: floating on a working tree and an untagged rev that registry siblings never tested. P05's alternative check names that cost but does not draw the consequence.",
    "Robotics is the counterexample. It shows that a pinned snapshot-root setup makes option (3) reproducible. A [patch] cannot redirect fs-exec's path dependency to a pinned git rev, so the snapshot must place an asupersync checkout at the exact relative path.",
    ["A5-closure-walk-own-script", "A5-synthetic-cargo-metadata-probe", "A5-robotics-lock-read"],
    "Robotics' builds are self-reported in commit messages. I did not build robotics.",
    "The plan's posture can stay worker/pattern-first for fs-exec-reaching crates, but it should state the rationale as reproducibility, untagged-rev exposure and governance cost, citing the robotics precedent. It should not say 'forced by structure'. GATE-FSIM-RECONV-style conditions remain the right trigger.")

add("C022", "VERIFIED",
    "Given the case's own changeability ranking (1 authority and epistemic model, 2 identifier and units spine, 3 gym contract, 4 substrate pins) and the owner's multi-segment scope, the deduction holds. The items ranked hardest to reverse should be segment-general from M0, bounded to the fields the cited schemas and crosswalk name. Physics and commercial modules can enter by segment. The cited inputs check out: R2 §9 (lines 949-951, 'Gas-side analogues (LDC, power plant and LNG feedgas shippers; NAESB cycles; imbalances) are not covered by refining, so franken_pipelines would define them'), R6 §17 identifier crosswalk, R5 §D.8 gas day of 9:00 a.m. to 9:00 a.m. Central Clock Time (R5:786), FA's lack of Dth, Mcf and bbl, and mining's exact statutory units (R1:739).",
    ["E033", "E057", "E037", "E014", "E040", "E001",
     P + "franken_pipelines/planning/mor/MOR_CASE.md:9-72 (Decision Contract, Scope, Changeability)",
     P + "franken_pipelines/planning/research/R2_suite_asupersync_and_siblings.md:940-951",
     P + "franken_pipelines/planning/research/R6_public_data_catalog_us_canada.md:1417-1419",
     P + "franken_pipelines/planning/research/R5_franken_accounting_fit.md:786",
     P + "franken_pipelines/planning/research/R1_frankensim_and_matdb.md:635, 739",
     P + "franken_accounting/registries/units.toml @ " + FA],
    None,
    "Deductive contract: the premises are the case's ranking and scope, and the derivation is that later segment addition is cheap only if the spine already carries the segment's units, IDs and records. One premise is unstated: that a spine designed before any segment is implemented will be correct as well as present. A wrong early generalisation is also expensive to reverse. The claim's bound (only fields the cited schemas name) is the right mitigation.",
    "Countermodel: build the spine for gas only and retrofit. That is cheaper only if the owner narrows scope, which is the claim's stated reversal condition. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond that. I examined the case Scope and Changeability text, R2 §9, R5 §D.8 and R6 §17.",
    ["A5-case-and-digest-read"],
    "The changeability ranking is the lead agent's, and the owner may re-rank it (case loss-function note).",
    "Specify a segment matrix and an M0 spine covering all in-scope segments, bounded to fields named by sources.")

add("C023", "VERIFIED",
    "Rider exposure does not depend on dependency posture. The rider (frankensim/LICENSE:12-55, byte-identical in eight repositories) grants no rights to Restricted Parties or to anyone acting 'for the benefit of' them (L18-27). It bars making the Software or Derivative Works available 'to or for any Restricted Party' (L29-32). It defines 'use' to include 'executing, benchmarking, testing ... or incorporating ... into any ... evaluation harness' (L34-39), and it requires any distribution of the Software or Derivative Works to carry the rider unmodified (L41-44). The trigger is who the work is for, not whether code is consumed, lifted or run as a subprocess. Because asupersync is project-defining and carries the same rider, no posture, including pattern-only, removes exposure.",
    ["E084", "E034", "E026",
     P + "frankensim/LICENSE:1-55 (read in full)",
     "shasum -a 256 LICENSE in asupersync, frankensim, frankensqlite, frankenscipy, franken_networkx, frankentui, franken_accounting, franken_mining (working tree and git show HEAD:LICENSE) -> all 32a82e0a5754e72e...",
     P + "franken_mining/docs/security/THREAT-MODEL-M0.md:70 and COMPREHENSIVE_PLAN...:2044, 7061 (RISK-17, OPEN-STRATA-6)"],
    "shasum -a 256 over eight LICENSE files (working tree and committed).",
    "Text fidelity is confirmed. The claim's line references are slightly off: 'use' is L34-39, not L31-38, and the derivative-works carry rule is L41-44. The posture-invariance deduction follows directly from the operative clauses.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: I examined the full rider text, mining's RISK-17 and OPEN-STRATA-6 handling (tracked, owner-pending), and whether a pattern-only posture escapes (it does not, because asupersync is a non-negotiable dependency).",
    ["A5-license-read-and-hash"],
    "How the rider applies is a legal question for the owner and the copyright holder. It is outside agent authority.",
    "Add a RISK row stating that posture does not change rider exposure. Carry the rider in franken_pipelines' license if anything is lifted.")

add("C024", "VERIFIED",
    "The pivotal owner-only question stands as written: whether the gym will evaluate or benchmark agents built by Restricted Parties, or make gym artifacts available in ways the rider covers, and how the rider applies to the agents that build and evaluate the gym. The premise that this is not hypothetical is verified: mining's B7 assurance chain ran Claude Code, Codex and Gemini panes (B7_assurance_chain.md:5-6), and the rider covers anyone acting 'for the benefit of' a Restricted Party (LICENSE:18-22). The case gives the owner authority over the suite's license posture, and the rider names its copyright holder (LICENSE:3) as the only source of written permission (L24-27).",
    ["E084", "E034", "E007", "E026",
     P + "franken_mining/planning/brenner/B7_assurance_chain.md:5-6, 26-29, 112",
     P + "frankensim/LICENSE:3, 18-44",
     P + "franken_pipelines/planning/mor/MOR_CASE.md:20-23 (decision owner authority over license posture)"],
    None,
    "Question contract: it is pivotal because the answer decides whether an AI-benchmarking audience, public leaderboards or scenario-pack distribution are admissible gym goals, which changes the wedge ranking and the distribution design. The cheapest resolving step is one owner decision or one written permission. No agent-side test can resolve it.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: I checked whether any sibling document already records an owner ruling. Mining records RISK-17 as owner-pending.",
    ["A5-license-read", "A5-B7-roster-read"],
    "Legal interpretation is out of scope.",
    "Mark the gym's evaluation and distribution scope OPEN pending the owner, and ask before any distribution.")

add("C097", "VERIFIED",
    "At frankensim 3da30373cc (unchanged for crates/ at HEAD 93cb0d8678), the normal-dependency closures under default features, with target tables included and the root counted, are: fs-matdb 7 (fs-blake3, fs-evidence, fs-ivl, fs-math, fs-obs, fs-qty, fs-matdb); fs-thermochem 8; fs-evidence 4; fs-voi 6; fs-robust 5; fs-eproc 2; fs-sparse 1; fs-surrogate 1. None contains a crates.io, git or out-of-repo dependency. All except fs-eproc, fs-sparse and fs-surrogate contain fs-qty, the only leaf that declares #![feature(generic_const_exprs)] (fs-qty/src/lib.rs:20, with the documented stable fallback at :14-18). Non-leaves all reach asupersync through fs-exec (and fs-fft). Counting only frankensim-internal nodes: fs-matdb-store 40 (with fsqlite at ../../../frankensqlite/crates/fsqlite and fs-material), fs-la 11, fs-gas 35, fs-airflow 69, fs-time 32, fs-material 39. P05's larger counts (48/16/40/76/37/46) also count nodes in sibling workspaces reached by out-of-repo paths. Optional features change this: fs-surrogate has optional asupersync, fs-exec, fs-alloc and others; fs-sparse has optional fnx and fnp paths.",
    ["E110", "E017", "E018", "E023", "E019",
     R + "closure_leaves_3da30373cc.txt", R + "closure_nonleaves_3da30373cc.txt",
     "git show 3da30373cc:crates/{fs-qty/src/lib.rs:10-22, fs-surrogate/Cargo.toml, fs-sparse/Cargo.toml, fs-thermochem/Cargo.toml, fs-matdb/Cargo.toml, fs-qty/Cargo.toml}",
     "git show 3da30373cc:crates/<leaf>/src/lib.rs for #![feature] (only fs-qty)",
     "git diff --stat 3da30373cc..HEAD -- crates xtask Cargo.toml Cargo.lock rust-toolchain.toml (empty)",
     "git -C frankensim diff -- crates/fs-math/Cargo.toml (working-tree change touches a dev-dependency only)"],
    "python3 -I " + R + "scripts/closure_a5.py /Users/jemanuel/projects/frankensim 3da30373cc <crates>. This is my own walker: it reads manifests via git show at the commit, follows [dependencies] and all [target.*.dependencies], expands default and requested features, and stops at the repo boundary.",
    "My independent walker reproduces every leaf closure exactly. Non-leaf node counts differ only by counting convention, and the material fact, that they contain asupersync, is confirmed.",
    "I checked workspace-inherited dependencies ([workspace.dependencies]; none used by the leaves), dev-dependencies (ignored, as Cargo does for consumers) and the working-tree edits (fs-math changes only a dev-dependency). NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.",
    ["A5-closure-walk-own-script"],
    "Low. Nightly compile status of the leaves is not covered here (see C103).",
    "fs-matdb, fs-thermochem and the other leaves are candidates for the main graph. Re-run the walk at each pin bump.")

add("C098", "VERIFIED",
    "A version label is not a code identity in this suite. Three distinct asupersync source states carry 0.7.0: the crates.io package (.cargo_vcs_info.json sha1 d6364ac476b51b5dea9abeb10d7897d96ac8fba3 = tag v0.7.0, the only 0.7.0 in the index); robotics' pin d07d88811f, 141 commits after the tag, through a path patch; and local HEAD 9c64d5d890, 197 commits after the tag, whose [Unreleased] changelog has 'Added' (CHANGELOG.md:113) and 'Transaction Semantics' (:148). fsqlite HEAD keeps label 0.5.1 (crates/fsqlite/Cargo.toml:3) while requiring registry asupersync 0.7.0 (Cargo.toml:216, since 2fd94f0f7), whereas crates.io fsqlite 0.5.1 requires ^0.6.2 (optional in fsqlite but enabled by the default 'native' feature, and required in fsqlite-core). I found two further instances. franken_networkx HEAD keeps label 0.4.1 but fnx-runtime declares asupersync '>=0.3.4, <0.8' (since 48ca3e9a9, 2026-11-26), while the published 0.4.1 says '<0.7'. frankengraphdb pins an asupersync rev labelled '=0.6.0' (3d0151ae) that is 401 commits before the v0.6.0 tag.",
    ["E080", "E115", "E117", "E118", "E027",
     "~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/asupersync-0.7.0/.cargo_vcs_info.json and asupersync-0.6.2/.cargo_vcs_info.json",
     R + "downloads/idx_asupersync.jsonl, downloads/idx3/idx_fsqlite*.jsonl, downloads/idx2/idx_fnx-runtime.jsonl (crates.io sparse index, fetched 2026-11-28 ~02:24Z)",
     P + "asupersync CHANGELOG.md:111-157, 246-272; git rev-list counts; git tag --contains d6364ac47 @ " + ASUP,
     P + "frankensqlite crates/fsqlite/Cargo.toml:3, Cargo.toml:216, git show 2fd94f0f7 @ " + FSQL,
     P + "franken_networkx crates/fnx-runtime/Cargo.toml:19 at HEAD 16d42659c9 and at tag v0.4.1",
     P + "frankengraphdb crates/fgdb-calibrate/Cargo.toml:12 @ " + FGDB + "; asupersync git rev-list --count 3d0151ae..v0.6.0 = 401"],
    "curl of index.crates.io entries (generic User-Agent) into repro downloads/; parsed with python3 -I scripts/index_a5.py and scripts/index2_a5.py.",
    "Every stated instance reproduces, and two more show the pattern is suite-wide. The alternative check is confirmed: crates.io holds exactly one 0.7.0, so a registry =0.7.0 pin is unambiguous for asupersync itself.",
    "A registry-only consumption policy would make labels sufficient. The claim already names that as its reversal condition.",
    ["A5-crates-io-index-refetch", "A5-git-reads-across-five-repos"],
    "Low.",
    "Lock rows must carry source kind, 40-hex rev and checksum. Add fnx and fgdb as examples in the plan's rationale.")

add("C099", "PARTIALLY_SUPPORTED",
    "Under default features, the crates.io releases fsci 0.5.1, fnx 0.4.1 and ftui 0.11.1 are asupersync-free. Across all 19 fsci, 11 fnx and 16 ftui crates checked in the index: fsci-conformance 0.5.1 requires asupersync ^0.7.0; fnx-runtime 0.4.1 has optional asupersync '>=0.3.4, <0.7' (NOT '<0.8', which is the unreleased HEAD manifest still labelled 0.4.1); ftui-runtime 0.11.1 has optional asupersync ^0.7.0 behind 'asupersync-executor', which no default enables. fsqlite exposes Cx in its public async API (e.g. crates/fsqlite/src/async_api.rs:2190 'pub async fn open<Caps>(cx: &Cx<Caps>, ...)'), and its newest crates.io release 0.5.1 requires asupersync ^0.6.2. The trap is live and is now COMMITTED, not just in a working tree: franken_mining commit 021a58e6 (2026-11-27T19:21-05:00) adds fsqlite = '=0.5.1' (default-features off; native, fts5, rtree) to fmine-projection. It sets asupersync_pin =0.6.2 with a [patch.crates-io] to git a5d23e8dd, and moves FD-AS-00 to =0.6.2. Mining's Cargo.lock went from no asupersync (at ac1f7c0646) to asupersync 0.6.2 (git a5d23e8dd) plus fsqlite 0.5.1 (registry) at HEAD 408f1e1250.",
    ["E118", "E117", "E116", "E027", "E070",
     R + "index_siblings.txt (all fsci-*, fnx-*, ftui-* crates; newest version and asupersync deps)",
     R + "downloads/idx2/*.jsonl, downloads/idx3/*.jsonl",
     P + "frankenscipy, franken_networkx, frankentui: git grep asupersync in crates/*/Cargo.toml at HEADs f2545c6b0f, 16d42659c9, 50f141494b",
     P + "frankensqlite crates/fsqlite/src/async_api.rs:2190-2794 @ " + FSQL,
     P + "franken_mining: git show 021a58e6 (message and diff), HEAD:Cargo.toml:76-87, HEAD:franken-stack.lock FD-AS-00 and FD-FSQL-00, HEAD:crates/fmine-projection/Cargo.toml:22; tomllib parse of Cargo.lock at ac1f7c0646 and HEAD; " + MIN],
    "Re-fetched the crates.io sparse index for 46 sibling crates plus the fsqlite family. Parsed the default features and asupersync requirements with python3 -I.",
    "fsci, ftui and fsqlite facts reproduce. One fidelity error: the fnx range '<0.8' describes franken_networkx HEAD, not the crates.io 0.4.1 release, which caps at <0.7. So enabling crates.io fnx asupersync-integration in a 0.7.0 graph is impossible, not merely avoidable. The mining observation is superseded by events: what P05 saw as uncommitted is now committed, which strengthens the claim that the trap is live.",
    "Mining's 0.6.2 alignment might be read as a suite direction. Robotics, fsqlite HEAD, fsci and ftui are on 0.7.0 and chemistry's plan rules 0.7.0, so it is better read as mining being bound by fsqlite's crates.io release. That is the mechanism C100 describes.",
    ["A5-crates-io-index-refetch", "A5-mining-commit-and-lock-read"],
    "Low. New fsqlite or fnx releases could change this within days.",
    "FD-FNX-00 must keep asupersync-integration off (it is unsatisfiable at 0.7.0 on crates.io 0.4.1). fsqlite timing sets the pin, and mining is a live demonstration.")

add("C100", "VERIFIED",
    "In the candidate main graph (frankensim leaves, the asupersync tripod crates, fsci, fnx, ftui and fsqlite; FA, fgdb, frankensearch and fastmcp out of graph), fsqlite is the only consumed sibling that by default requires asupersync and exposes Cx. franken-kernel, franken-evidence and franken-decision 0.7.0 on crates.io have no asupersync dependency, and the frankensim leaves have none. The asupersync pin is therefore set by which fsqlite source is consumed: fsqlite git HEAD (>= 2fd94f0f7) implies 0.7.0, while crates.io fsqlite 0.5.1 implies ^0.6.2. Without fsqlite the main graph is unconstrained by siblings. Because fsqlite is projection-only in the Bedrock pattern, it can be deferred. One caveat for the assumption: crates.io fnx 0.4.1's optional asupersync caps at <0.7, so that feature must stay off rather than be enabled 'at the same pin'. ftui-runtime's asupersync-executor (^0.7.0) and fsci-conformance (^0.7.0) are compatible if ever used.",
    ["E118", "E117", "E027", "E029", "E119", "E116",
     R + "downloads/idx_franken-kernel.jsonl, idx_franken-evidence.jsonl, idx_franken-decision.jsonl (no asupersync deps)",
     R + "index_siblings.txt", R + "downloads/idx3/ (fsqlite 0.5.1 family)",
     P + "franken_chemistry/planning/PLAN_SPINE.md:158-159",
     P + "franken_mining commit 021a58e6 (mining bound to 0.6.2 by crates.io fsqlite 0.5.1)"],
    None,
    "The premises (C099 as corrected, the tripod and leaf dependency facts) are re-verified. The derivation is valid. Mining's commit is a natural experiment confirming the mechanism: choosing crates.io fsqlite 0.5.1 forced its whole graph to 0.6.2.",
    "Mining's 0.6.2 might be a deliberate suite choice. The evidence argues against it: chemistry plans 0.7.0, and robotics, fsqlite HEAD, fsci and ftui releases are all on 0.7.0. Not a defeater.",
    ["A5-crates-io-index-refetch", "A5-mining-commit-read"],
    "Low.",
    "Pin 0.7.0. Defer fsqlite to the first projection milestone and switch it to a registry row once fsqlite publishes on ^0.7.")

add("C101", "VERIFIED",
    "Seven-day commit counts in the UTC window 2026-11-21T00:00Z to 2026-11-28T00:00Z: fsqlite 594, asupersync 216, FA 193, frankensim 170, fnx 138, fsci 124, ftui 36. The fs-thermochem leaf closure received 6 commits in the 14 UTC days to 11-28 (fs-matdb 2, fs-thermochem 4, the other six 0). Since robotics' pin 08e9195c (2026-11-24) it changed in 3 files: two new fs-matdb test files and one modified fs-thermochem test file. fs-gas has 349 commits in its entire history, all since 10-28 (329-349 'since 10-28' depending on the window boundary), and 6-7 since 11-13. asupersync tags: v0.5.0 on 09-12, v0.6.0 on 11-01, v0.6.1 on 11-01, v0.6.2 on 11-02 (a patch, not a minor), v0.7.0 on 11-21. Per CHANGELOG.md:254-272, 0.6.2 to 0.7.0 removed no public item and was minor-bumped because nine types lost UnwindSafe/RefUnwindSafe.",
    ["E083", "E080", "E026", "E035",
     R + "churn_7repos.txt", R + "churn_frankensim.txt",
     "git log --format=%ct per repo at HEAD with explicit UTC bounds (frankensqlite, asupersync, franken_accounting, frankensim, franken_networkx, frankenscipy, frankentui)",
     "git -C frankensim log --format=%ct 3da30373cc -- crates/<closure crate>; git diff --stat/--name-status 08e9195c..3da30373cc -- <closure paths>",
     P + "asupersync tags and CHANGELOG.md:246-272 @ " + ASUP],
    "Shell and awk counts over full git logs with explicit epoch bounds. python3 -I scripts/churn_a5.py for the calendar-day variants.",
    "All seven 7-day counts reproduce exactly under a rolling 168 h window ending 2026-11-28T00:00Z. They do not reproduce under calendar days 11-21..11-27 local (577, 207, 192, 168, 135, 121, 36), so the window definition should be recorded. Closure counts reproduce exactly. fs-gas counts are window-sensitive, but the order of magnitude holds.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: I tested calendar versus rolling windows and author versus committer dates.",
    ["A5-git-log-counts"],
    "Low for the counts. Persistence is unknown.",
    "Record window definitions in drift gates, for example a 168 h UTC window.")

add("C102", "VERIFIED",
    "Drift gates should be per lock row and keyed to the consumed closure's paths (git diff --stat <pin>..HEAD -- <closure paths>), not to repo-wide activity. Among the consumed rows, the highest drift exposure is fsqlite at an unreleased git rev (594 commits in 7 days, near-whole-workspace closure), then the asupersync release train (tags 11-01, 11-02 and 11-21). Each is cheap in code but forces lockstep. frankensim's leaf closure is currently the quietest (6 commits in 14 days). A quarterly cadence, mining's GATE-FSIM-DRIFT, would be too slow for fsqlite and needlessly alarming for the leaves.",
    ["E083", "E080", "E014", "E026",
     R + "churn_7repos.txt", R + "churn_frankensim.txt",
     P + "franken_pipelines/planning/research/R2_suite_asupersync_and_siblings.md:700-706 (GATE-FSIM-DRIFT runs quarterly)"],
    None,
    "The supporting counts (C011, C101) are re-verified. The recommendation follows, with a cheap and reversible cost. The contract gap is that no acceptance test is stated. One would be: a gate fires on a commit touching a closure path, and does not fire on an unrelated commit elsewhere in the same repo.",
    "Commit counts are a proxy. A public-API diff per row (rustdoc-JSON, the method asupersync's own 0.7.0 release gate used, CHANGELOG.md:256-259) would be a stronger drift signal. That refines the recommendation; it does not defeat it.",
    ["A5-git-log-counts"],
    "Medium on whether current rates persist.",
    "Adopt per-row, path-keyed drift gates with a weekly cadence for fsqlite and asupersync. Optionally add a rustdoc-JSON API diff.")

add("C103", "VERIFIED",
    "Recommendation supported. Consume fs-matdb and fs-thermochem (optionally fs-eproc, fs-voi and fs-robust) by exact frankensim rev, with default-features = false, one rev and one lock row, and confinement to two adapter crates, behind gates INT-FSIM-LEAF-01..03. The fallback is a worker, then a narrow lift. The evidence: the leaf closures are asupersync-free (C097, reproduced). A synthetic Cargo probe shows that a git dependency on a leaf resolves even when sibling crates in the same repo have unresolvable out-of-repo paths and the repo root carries a [patch]. Lifting the closure means about 202,437 source lines (fs-thermochem 113,871, fs-evidence 37,120, fs-matdb 14,678, fs-obs 9,495, fs-qty 8,950, fs-blake3 7,304, fs-ivl 5,956, fs-math 5,063, reproduced exactly). Robotics commit ca1a7f2b records a self-reported 'cargo check ... -p frob-core --all-targets: PASS' on nightly-2026-08-31 with path deps on fs-qty and fs-blake3. That receipt covers fs-qty and fs-blake3 only, not fs-matdb, fs-thermochem or fs-evidence, so INT-FSIM-LEAF-02 is a real test, not a formality. Practical cost: a git dependency fetches frankensim's roughly 784 MiB pack per CARGO_HOME. The plan should justify 'everything reaching fs-exec only via worker or pattern' as a reproducibility choice, not structural necessity (see C013).",
    ["E014", "E017", "E018", "E023", "E030", "E035", "E070", "E115", "E113", "E110",
     R + "closure_leaves_3da30373cc.txt", R + "cargo_semantics_probe.log",
     "git show 3da30373cc:crates/<8 closure crates>/src/**.rs line counts",
     "git show 3da30373cc:crates/fs-thermochem/CONTRACT.md:2545-2575 ('compiled arithmetic target')",
     P + "franken_robotics: git show ca1a7f2b (message, rust-toolchain.toml, crates/frob-core/Cargo.toml:16-17) @ " + ROB,
     P + "franken_pipelines/planning/research/R1_frankensim_and_matdb.md:44, 769; R2:704-706, 1036-1040",
     "git count-objects -vH in frankensim (size-pack 784.42 MiB)"],
    "zsh " + R + "scripts/cargo_semantics_a5.sh (cargo metadata only): the git_leaf case resolves and the git_exec case fails. Line counts via git show | wc -l.",
    "Recommendation contract: the supporting claims C097 and C101 are verified, C011 is verified, and C013 is partially supported (its overstatement affects only the rationale wording for non-leaf crates). The cost, the reversibility (adapters confine frankensim types), the alternatives (lift-only rejected on size, worker as fallback) and the acceptance tests are all concrete. The 'Cargo ignores a dependency's rust-toolchain.toml' premise is standard rustup behaviour: the toolchain is taken from the invoking workspace.",
    "fs-qty's generic_const_exprs could regress under a later nightly. The claim itself names fs-qty's documented stable fallback (lib.rs:14-18) as the upstream ask. No other credible defeater after a bounded check of robotics' fs-qty consumption and the leaves' #![feature] usage (only fs-qty declares one).",
    ["A5-closure-walk-own-script", "A5-synthetic-cargo-metadata-probe", "A5-robotics-commit-read", "A5-loc-count"],
    "Medium until a pipelines-side INT-FSIM-LEAF-02 compile receipt exists for fs-matdb and fs-thermochem on nightly-2026-08-31.",
    "Schedule the week-1 leaf spike. Its pass or fail decides consume versus lift.")

add("C104", "PARTIALLY_SUPPORTED",
    "The only compiler for frankensim's TSV material grammar is xtask's matdb_pack (xtask/src/matdb_pack.rs plus matdb_pack/catalog.rs, constitutive.rs, surface.rs and surface_tests.rs, 10,589 lines in total). fs-matdb-store states that it 'never compiles TSV sources (that is xtask matdb-pack's ... job)' (lib.rs:27). The compiler declares pack and interface compiler IDs v1-v9 (not v1-v4), plus NASA-9 model-pack, kinetics and species compilers (matdb_pack.rs:80-101). It sets MATDB_PACK_COMPILER_SEMANTICS_VERSION = 13 (:107) and nine manifest headers, frankensim.matdb-manifest.v1-v9 (:108-116), with source headers and TSV profiles at :117-127. Its normal closure is 12 nodes and asupersync-free. But xtask is a member of frankensim's workspace and has dev-dependencies on fs-cli, fs-exec, fs-matdb-store and others, so cargo run -p xtask resolves the whole workspace, including the ../../../asupersync and ../../../frankensqlite paths. The committed Cargo.lock (fsqlite 0.5.0 -> asupersync 0.6.2 path) is stale against sibling HEADs (fsqlite HEAD requests registry 0.7.0, and the asupersync checkout is 0.7.0). constellation.lock pins asupersync 0.5.0 @ 7a0f2f55 and was last committed 2026-10-20 (70f21501c5). Running the compiler in the shared checkout is not a clean read-only step. The shared checkout's Cargo.lock is already rewritten and uncommitted, which is direct evidence that cargo runs there rewrite it.",
    ["E111", "E081", "E117", "E019", "E024", "E023",
     "git show 3da30373cc:xtask/src/matdb_pack.rs:50-128; git ls-tree xtask/src (matdb_pack files; 10,589 lines)",
     "git show 3da30373cc:xtask/Cargo.toml (normal and dev-dependencies); Cargo.toml members include xtask (L183) and fs-cli (L181)",
     "git show 3da30373cc:crates/fs-matdb-store/src/lib.rs:22-32",
     "git grep for the TSV headers across crates (only tests and examples reference them; no second compiler)",
     "git show 3da30373cc:constellation.lock; git log -1 -- constellation.lock -> 70f21501c5 2026-10-20",
     "frankensim git status (M Cargo.lock) and working-tree Cargo.lock parse",
     R + "closure_nonleaves_3da30373cc.txt (xtask 12 nodes, no external)"],
    "git show reads, my closure walker over xtask, and a tomllib lock parse.",
    "Location, sole-compiler status, semantics version, header count, closure and stale locks are verified. Two corrections: the compiler-ID range is v1-v9, not v1-v4, and the stale-lock detail 'path fsqlite 0.5.1 -> 0.6.2' is the uncommitted working-tree lock (the committed one has fsqlite 0.5.0). The HYPOTHESIS about Cargo behaviour is now strongly indicated by the dirty working-tree Cargo.lock (+285/-89 lines).",
    "Another TSV compiler could exist (bounded search: tests and examples only check headers). NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.",
    ["A5-git-show-xtask", "A5-closure-walk-own-script", "A5-working-tree-lock-parse"],
    "I did not run cargo in the shared checkout, by rule. The exact --locked failure is inferred.",
    "Treat the pack compiler as a named foundation dependency with its own lock sub-row. Never build packs in the shared checkout.")

add("C105", "PARTIALLY_SUPPORTED",
    "Steps 1 and 3-5 are supported: an upstream ask for an asupersync-free compiler library at the fs-matdb rev, compiler and reader pinned to the same frankensim rev in one lock row, a BLAKE3 digest recorded for every compiled pack, and never building packs in the shared frankensim checkout. Step 2, the interim lift of about 10.6k lines of matdb_pack into pipelines' xtask, is not shown to be the cheapest interim step. An untested and probably cheaper option should be spiked first: build frankensim's own xtask binary by rev outside the shared checkout, e.g. `cargo install --git <frankensim> --rev <pin> xtask --root <scratch>`. That relies on cargo install's ephemeral workspace and its skipping of dev-dependencies (expected behaviour, not tested here). xtask's normal closure is only 12 asupersync-free nodes with no out-of-repo paths, and the probe shows Cargo can load a git source whose other members have unresolvable paths. If the spike works, it yields the official compiler at the pinned rev with no fork. Any lift or by-rev build depends on the leaf closure (fs-blake3, fs-evidence, fs-matdb, fs-obs, fs-qty plus fs-govern, fs-tropical and fs-vvreg), so it inherits C103's INT-FSIM-LEAF-02 toolchain risk.",
    ["E111", "E019", "E024",
     "git show 3da30373cc:xtask/Cargo.toml and xtask/src/main.rs presence",
     R + "closure_nonleaves_3da30373cc.txt (xtask: 12 nodes, no external)",
     R + "cargo_semantics_probe.log"],
    "Only the cargo metadata probe (git-source loading). I did not test cargo install, because the rch shim offloads builds to remote workers that cannot see a scratch file:// repo.",
    "The supporting claim C104 is verified in substance. The recommendation omits a credible lower-cost alternative to the lift. Its own alternative check considers only a full pinned constellation clone. The acceptance test INT-FSIM-PACK-01 (reproduce the fixture digest; resolve a pipeline card) works for either option.",
    "HYPOTHESIS: cargo install --git of xtask resolves only xtask's normal graph. If it instead resolves dev-dependencies, the fs-cli and fs-exec out-of-repo paths would fail it as in the probe's git_exec case, and the lift becomes the right interim. Cheapest test: one cargo install --git --rev of xtask against a pinned frankensim rev in an isolated CARGO_HOME on a build host.",
    ["A5-synthetic-cargo-metadata-probe", "A5-xtask-manifest-read"],
    "Whether cargo install skips xtask's dev-dependencies is untested.",
    "Spike the by-rev xtask build before committing to a 10.6k-line lift. Keep the lift as the fallback if the spike fails.")

add("C106", "VERIFIED",
    "Two-track materials posture is supported: a pipelines-owned TSV corpus in frankensim's grammar, compiled at the pin and read through fs-matdb; generic families contributed upstream to data/matdb/seed-v1 with citation, licence and redistribution fields; supersession rows, not deletion; no mining-style manifest; and fs-matdb-store kept out of the main graph. Count correction: seed-v1 holds 44 MINING_*.md seed documents and 18 *-mining card directories (e.g. sulfuric-acid-liquid-janaf-mining), not '44 *-mining seed entries'. Either way, upstream has absorbed mining-domain material. FrankenTextiles' importer doc says 'No second material database ... is introduced' (L18-19) and shows --citation, --license and --redistribution-terms (L58-60). Mining's corpus.rs names its JSON/SHA-256 manifest 'frankensim.matdb-manifest.v1' (L2, 14, 21, 261), the same string frankensim uses as its TSV MANIFEST_HEADER (matdb_pack.rs:108). That is a name collision, not just a format mismatch. fs-matdb-store's closure contains fsqlite (path), asupersync (via fs-exec and fs-fft) and fs-material.",
    ["E018", "E019", "E024", "E087", "E112", "E116", "E111", "E002",
     "git ls-tree 3da30373cc data/matdb/seed-v1/ (873 directories; 44 MINING_*.md; 18 *-mining directories)",
     "git show 3da30373cc:docs/FRANKENTEXTILES_INTEGRATION.md:1-60",
     P + "franken_mining crates/fmine-materials/src/corpus.rs:2-292 at ac1f7c0646 and HEAD 408f1e1250",
     R + "closure_nonleaves_3da30373cc.txt (fs-matdb-store)"],
    "git ls-tree counts; my closure walker.",
    "The recommendation's premises are verified, except the seed-entry count, which is mislabelled and does not affect the recommendation. Its plan_text_must_assert on data licences (no agent guessing of --redistribution-terms) matches the importer's fields.",
    "Contributing everything upstream first would block on review latency; a pipeline-only corpus would lose suite reuse. NONE_IDENTIFIED beyond the claim's own check.",
    ["A5-git-ls-tree-seed", "A5-mining-corpus-read", "A5-closure-walk-own-script"],
    "Upstream acceptance of pipeline-domain cards is assumed from the mining precedent.",
    "Adopt the two-track corpus and treat the data licence of each card as an admission input.")

add("C107", "VERIFIED",
    "Design option supported. No sibling has GERG-2008, AGA-8 or SRK in code: git grep over Rust sources in frankensim, frankenscipy, franken_mining, franken_accounting, frankensqlite, franken_networkx, franken_numpy, frankenpandas and franken_robotics gives 0 hits (asupersync's 3 hits are substring false positives such as 'LedgerGuard'). franken_oil_refining and franken_chemistry hold no code. Refining's research digest (R6_refining_methods_sota.md:288-319) plans PR or SRK for petroleum VLE, so SRK ownership should be coordinated with refining. frankensim conventions are verified: CONTRACT.md with all ten required sections (docs/CONVENTIONS.md:11). The cancel-closure precedent is verified: mining plan §13.9 R-2 (:1950) and :6416. One domain nuance: AGA-8/GERG-2008 supply compressibility and density for custody flow and linepack. Custody heating value is normally computed from composition under GPA 2172 or ISO 6976, which no sibling owns either, so the crate's scope should name it separately.",
    ["E017", "E025", "E032", "E026", "E022",
     "git grep -i -E 'GERG|AGA[- ]?8|AGA Report No.? ?8|Soave|Redlich.Kwong|\\bSRK\\b' HEAD -- '*.rs' across 12 local repos",
     P + "franken_oil_refining/planning/research/R6_refining_methods_sota.md:288-319",
     "git show 3da30373cc:docs/CONVENTIONS.md:11",
     P + "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md:1950, 6416"],
    "git grep and rg searches only.",
    "Design-option contract: the need (custody, Z-factor, linepack), mechanism (K-layer, Cx-free), constraints, prototype (pure methane and a 3-component Z), promotion threshold (published check values within tolerance plus a G5 golden) and retirement threshold (an upstream equivalent agrees on a differential test) are all present. The absence-of-implementation premise is reproduced. The licensing of AGA Report No. 8 and the GERG-2008 reference tables remains an unverified HYPOTHESIS, as the claim says.",
    "Refining may build SRK in its own repo, which is a duplication risk. It is not a defeater: no code exists yet. Heating-value scope is a refinement.",
    ["A5-git-grep-suite"],
    "Reference-data licensing and effort are unverified. The heating-value nuance comes from domain knowledge, not a fetched source.",
    "Keep fpipe-gasprops as an early K-layer option. Coordinate SRK with refining and scope GPA 2172/ISO 6976 heating value explicitly.")

add("C108", "PARTIALLY_SUPPORTED",
    "The FA subprocess posture is structural AT PRESENT and expensive to change. FA pins asupersync git 78b64636e (= v0.5.0) '=0.5.0', 'at exactly the revision frankengraphdb pins' (Cargo.toml:62-64), and pins fgdb at 1f854205. That fgdb rev (2026-11-23) is an accounting backport line still on 0.5.0, while fgdb main has pinned asupersync 3d0151ae '=0.6.0' since 3da0ee691 (2026-11-04); HEAD is 2be9e1312. FA's fa-mcp also takes fastmcp-rust at 1fd4b6c4 (0.12.0), which requires asupersync =0.5.0; fastmcp_rust HEAD 83e91863 is on =0.6.2. Moving FA into a 0.7.0 graph therefore needs coordinated moves of at least three repositories (fgdb to 0.7, fastmcp_rust to 0.7 or dropping it from FA's graph, then FA itself), not two. The unit registry has 13 rows with no Dth, Mcf or bbl. The design consequences are supported: the fpipe-fa-bridge subprocess, a pin by FA rev plus fa/fad binary BLAKE3 plus robot schema version (registries/verbs.toml:26-29, schema_version = 1), FA built in its own workspace on its own pins, FA off the M0-M2 critical path, and no 'embed FA in the main graph' milestone. 'Structural for the 24-36-month horizon' is a forecast that the evidence cannot establish. The suite re-pins minors within weeks: fgdb main moved to 0.6.0 three days after the v0.6.0 tag. It should be stated as a re-checkable gate, not a horizon-long fact.",
    ["E079", "E114", "E036", "E037", "E040", "E043",
     P + "franken_accounting/Cargo.toml:58-86, 134-147; registries/units.toml; registries/verbs.toml:20-30; crates/fa-mcp/Cargo.toml @ " + FA,
     P + "frankengraphdb: git grep asupersync at HEAD and at 1f854205; git log 1f854205..HEAD -- Cargo.toml crates/fgdb-calibrate/Cargo.toml; git merge-base --is-ancestor; git branch -a --contains 1f854205 @ " + FGDB,
     P + "fastmcp_rust: git grep asupersync HEAD Cargo.toml (=0.6.2 @ 83e91863); git show 1fd4b6c4f874:Cargo.toml:42 (=0.5.0)",
     P + "asupersync: git rev-list --count 3d0151ae..v0.6.0 = 401"],
    "git show and git grep reads only.",
    "The manifest facts reproduce. The hop count is understated (fastmcp_rust is a third coupled repo). The horizon-long 'structural' claim is a forecast with no reference class or scoring rule. The claim's scope note concedes it is 'not a forecast of upstream dates', yet the statement asserts horizon-long structure.",
    "The fgdb backport branch shows FA deliberately staying on 0.5.0 even after fgdb main moved, which supports present-tense structure. fgdb's quick re-pin cuts the other way for the horizon claim.",
    ["A5-FA-fgdb-fastmcp-manifest-reads"],
    "When FA, fgdb and fastmcp will converge on 0.7 is unknown.",
    "Adopt the subprocess bridge and shadow ledger as defaults. Re-check FA's single-package-id resolution at each lock review, and record fgdb and fastmcp_rust as the upstream preconditions.")

add("C109", "PARTIALLY_SUPPORTED",
    "The lock schema is supported: TOML that unions mining's FD rows (franken-stack.lock: id, name, posture, pin, git_rev, confined_to, admission_gate, fallback) and robotics' rows (path, git_rev, version, toolchain, features, build_env, confined_to, receipt), with per-row admission gates. The acceptance test (xtask check-stack-lock: every Cargo.lock package has a row, revs and checksums match, one package id) is concrete. Row-level corrections: (a) the FD-AS-00 rev d6364ac476b51b5dea9abeb10d7897d96ac8fba3 is verified as the crates.io 0.7.0 package and tag. (b) Mining's INT-AS pattern lives at crates/xtask/src/int_as.rs, not xtask/src/int_as.rs. (c) FD-FNX-00 must keep asupersync-integration off, because crates.io fnx-runtime 0.4.1 caps asupersync at <0.7. (d) 'frankensearch 0.6.2' must be written as 'frankensearch 0.8.0 on asupersync ^0.6.2'; crates.io has frankensearch 0.8.0 and fastmcp_rust HEAD is on asupersync =0.6.2. (e) FD-FSIM-00 (b) should name a by-rev build of frankensim's own xtask as the first interim option, with the lift as fallback (C105). (f) FD-FSIM-00 (c)'s worker posture for fs-exec-reaching crates should be justified by reproducibility cost, not structural impossibility (C013). (g) The FA row's upstream preconditions include fgdb and fastmcp_rust (C108). The FD-TRIPOD-00 crates (franken-kernel, franken-evidence, franken-decision 0.7.0) are on crates.io and asupersync-free.",
    ["E014", "E027", "E030", "E070", "E116", "E115", "E118", "E080", "E040",
     P + "franken_mining HEAD:franken-stack.lock (FD-AS-00, FD-FSQL-00 rows); crates/xtask/src/int_as.rs; docs/delivery/INT-AS-001.md",
     P + "franken_robotics HEAD:franken-stack.lock:11-51 (FD-FSIM, FD-ASUP, FD-FSQL)",
     R + "downloads/idx_frankensearch.jsonl (0.8.0, asupersync ^0.6.2), idx_franken-kernel/-evidence/-decision.jsonl",
     R + "index_siblings.txt"],
    "Read-only manifest and index checks.",
    "The recommendation's structure and acceptance test are sound. Several rows inherit corrections from C013, C099, C105 and C108. None of them changes the field set, but they change specific row content and rationale text.",
    "The minimal lock (R2 §11.1) would miss label ambiguity. The claim's own check stands. NONE_IDENTIFIED for the field set.",
    ["A5-lock-file-reads", "A5-crates-io-index-refetch"],
    "Rows will change per milestone. The fsqlite rev floor (>= 2fd94f0f7) is moving.",
    "Adopt the schema and the acceptance test, and apply corrections (a)-(g) to the rows.")

add("C110", "VERIFIED",
    "On crates.io (re-queried 2026-11-28 ~02:24Z), the bare name fpipe is taken: versions 0.1.0-0.1.3, max 0.1.3, created 2020-10-21, updated 2023-03-24, described as 'fpipe is a tool that lets you filter and map in a shall pipe'. The sparse index returns 404 for fpipe-core, fpipe-cli, fpiped, fpipes and fpipeline. Search q=fpipe returns meta.total = 1 (fpipe only). fpl is taken (0.0.0, published 2018-11-23). No Cargo.toml within depth 4 under the projects directory (3,708 manifests) has a package named fpipe*, and no fpipe or fpiped binary is on PATH.",
    ["E118", "E120", "E070",
     R + "downloads/idx_fpipe*.jsonl, idx_fpl.jsonl, search_fpipe.json, crate_fpipe.json",
     R + "index_summary.txt",
     "fd Cargo.toml --max-depth 4 under " + P + " | xargs rg '^name *= *\"fpipe' (no hits); command -v fpipe fpiped (none)"],
    "curl against index.crates.io and the crates.io API v1 (generic User-Agent, no project details); parsed with python3 -I scripts/index_a5.py.",
    "Reproduced independently through the index and the API.",
    "Search fuzziness might hide fpipe-* names; the 404s on the specific index paths remove that doubt. NONE_IDENTIFIED.",
    ["A5-crates-io-index-refetch", "A5-local-fd-rg-search"],
    "Names can be registered at any time.",
    "The fpipe- prefix is available. Re-check at plan freeze.")

add("C111", "VERIFIED",
    "Commit to the crate prefix fpipe-, with publish = false by default, a CLI package fpipe-cli with binary fpipe, a daemon fpiped, no crate named bare fpipe, and the idempotency grammar fpipe1:<book>:<slot_kind>:<entity>:<system|zone|contract-class>:<period>:g<gen> (R5:792). Precedent correction: mining sets publish = false on EVERY crate manifest, 46 of 46 at HEAD 408f1e1250 and 44 of 44 at ac1f7c0646. The 47th Cargo.toml is the virtual workspace root. It is not '43 of 47'. fp- is frankenpandas' prefix (crates/fp-*), and fpl is taken on crates.io.",
    ["E118", "E120", "E116", "E070", "E040", "E003",
     P + "franken_mining: git ls-tree + git show of every Cargo.toml at ac1f7c0646 and HEAD (publish = false count); fd working-tree count",
     P + "frankenpandas crates/fp-* listing",
     P + "franken_pipelines/planning/research/R5_franken_accounting_fit.md:653, 790-792",
     R + "downloads/idx_fpl.jsonl"],
    "git show loops counting '^publish *= *false'.",
    "The supporting claim C110 is verified. The cost is nil. The binary-name clash with the unrelated crates.io fpipe tool is low-materiality, as stated. The publish=false precedent is stronger than claimed.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: I checked the prefix collisions fp-, fpl and fpipe.",
    ["A5-crates-io-index-refetch", "A5-mining-manifest-count"],
    "Low.",
    "Adopt the naming. Re-check the index at freeze.")

add("C112", "VERIFIED",
    "LICENSE has the identical SHA-256 (32a82e0a5754e72e...) in asupersync, frankensim, frankensqlite (fsqlite), frankenscipy (fsci), franken_networkx (fnx), frankentui (ftui), franken_accounting (FA) and franken_mining, in both the working tree and git HEAD. The rider covers Derivative Works (defined at LICENSE:29-32, which takes in lifts) and 'use', which includes 'executing, benchmarking, testing ... or incorporating ... into any dataset, training corpus, evaluation harness ...' (frankensim/LICENSE:34-39; the claim's L31-38 is slightly off).",
    ["E084", "E034", "shasum -a 256 of eight LICENSE files; git show HEAD:LICENSE | shasum", P + "frankensim/LICENSE:1-55"],
    "shasum -a 256 (working tree and committed blobs).",
    "Byte-level identity reproduced. Line numbers lightly corrected.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: committed versus working-tree copies are identical.",
    ["A5-license-read-and-hash"],
    "None on the text.",
    "Supports C023 and C024.")

add("C113", "VERIFIED",
    "The shared franken-gym-contract crate does not exist locally or on crates.io. None of the 3,708 Cargo.toml files within depth 4 under the projects directory names it. No .toml or .rs file within depth 6 mentions 'franken-gym-contract' or 'gym-contract'. The crates.io sparse index returns 404 for franken-gym-contract.",
    ["E120", "E031", "E070",
     "fd -t f '^Cargo.toml$' --max-depth 4 " + P + " | xargs rg -l 'franken-gym-contract|franken_gym_contract' (no hits)",
     "rg -l -i 'franken-gym-contract|gym-contract' --max-depth 6 -g '*.toml' -g '*.rs' " + P + " (no hits)",
     R + "downloads/idx_franken-gym-contract.jsonl (404)"],
    "fd, rg and curl.",
    "Reproduced with a wider search than the claim's (depth 6 and crates.io).",
    "A crate could live outside the projects directory or on a remote branch. Bounded check only. NONE_IDENTIFIED.",
    ["A5-local-fd-rg-search", "A5-crates-io-index-refetch"],
    "Low.",
    "The gym contract must be local and schema-compatible until a shared crate exists.")

add("C114", "PARTIALLY_SUPPORTED",
    "Supported: there is no Cargo-level cycle in the candidate graph. The frankensim leaves have no sibling dependencies. asupersync's manifest names no fsqlite, fsci, fnx, ftui or frankensim crate. The only cross-sibling edges found are fsqlite to asupersync, fsci-conformance to ftui (optional) and fnx-runtime to ftui (optional). FA, fgdb and frankensearch are out of graph. Two workflow loops exist: contribute upstream then re-pin, and refining exchange records. The listed single points of failure are each real: (1) the asupersync minor train plus fsqlite as the only Cx-coupled consumed sibling, now demonstrated by mining's forced 0.6.2 alignment; (2) fs-qty's generic_const_exprs under the fs-matdb, fs-thermochem, fs-evidence, fs-voi and fs-robust closures; (3) the matdb pack compiler; (4) FA; (5) frankensim heavy physics; (6) gas-property standards with no owner. fsci, fnx and ftui are not single points of failure under default features. Narrowed: the strict 1-6 ordering is an unweighted judgement, not a derivation. Mitigation (3) should first try a by-rev build of frankensim's own xtask before a lift (C105). The FA mitigation must account for the fgdb and fastmcp_rust coupling (C108).",
    ["E002", "E014", "E029", "E031", "E033", "E070", "E110", "E118",
     P + "asupersync/Cargo.toml (no sibling crates)",
     "git grep in frankentui and frankenscipy manifests for cross-sibling edges",
     R + "closure_leaves_3da30373cc.txt", R + "index_siblings.txt"],
    "Read-only manifest searches.",
    "The cycle analysis is reproduced. The SPOF list is supported by its verified supporting claims, but the claim presents the ordering as deductive when it has no explicit loss weights, and two mitigations inherit corrections.",
    "The digests' implicit ranking (frankensim as the top SPOF) is contradicted for the leaf closure by C011, C097 and C101, as the claim says. NONE_IDENTIFIED beyond that.",
    ["A5-manifest-edge-search", "A5-closure-walk-own-script"],
    "The ordering is low-to-medium confidence. The members of the list are well supported.",
    "Use the list in the crate-map chapter as an unordered or explicitly weighted set. Schedule week-1 mitigations for items 1-3.")

add("C115", "VERIFIED",
    "The confinement rules are supported as a design recommendation: frankensim types appear only in the two leaf adapter crates; durable formats and authority types never embed fs_* types; receipts record the frankensim rev and pack BLAKE3; the carrier-side exchange schema is pipelines-owned as a std-only S0 crate or JSON schema with no refining dependency; refineries are exogenous shippers in pipelines' gym; and the gym contract is local and schema-compatible until franken-gym-contract exists. These match mining's precedents: R-1 (plan :1948) forbids frankensim types in authority types, and §27.5 (plan :6342-6347) keeps local schema-compatible tripod types and 'oracles not dependencies' (:7526). They also match refining's boundary proposal (E033).",
    ["E033", "E031", "E002", "E014", "E120",
     P + "franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md:1948, 5853, 6342-6347, 7526",
     P + "franken_pipelines/planning/research/R2_suite_asupersync_and_siblings.md:940-951"],
    None,
    "The supporting claims C113 and C103 are verified, and C114 is partially supported (its cycle analysis is verified). The mechanism makes C103 reversible. The acceptance tests (xtask layer check; cargo tree -i asupersync limited to S1/V crates; no refining crate in any normal graph) are concrete and cheap.",
    "A direct dependency on refining crates would risk cross-repo cycles, and refining has no code yet. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.",
    ["A5-mining-plan-read"],
    "Low-medium. It depends on adopting the two-adapter structure.",
    "Put the confinement rules and their xtask checks into the crate-map chapter.")

ids = ["C010","C011","C012","C013","C022","C023","C024"] + [f"C{i:03d}" for i in range(97,116)]
assert [r["claim_id"] for r in recs] == ids, [r["claim_id"] for r in recs]
out = sys.argv[1]
with open(out, "w") as f:
    for r in recs:
        f.write(json.dumps(r, ensure_ascii=False) + "\n")
from collections import Counter
print(len(recs), Counter(r["outcome"] for r in recs))
