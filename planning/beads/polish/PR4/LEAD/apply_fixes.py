#!/usr/bin/env python3
"""PR4 lead integration, Part B: apply the verified cross-batch fixes through br (never git, never cargo).

Usage (project root):  python3 planning/beads/polish/PR4/LEAD/apply_fixes.py [--dry-run]

Each field edit is an exact, single-occurrence replacement on the live value read with `br show --json`; a miss
aborts that bead. Writes use `--if-unchanged <updated_at>`, so a concurrent writer (Part A) is never overwritten.
The full new description is kept as planning/beads/polish/PR4/LEAD/<plan-id>.md and passed with
--description-file; acceptance and notes go through a subprocess argument list. Every br call carries
--lock-timeout 60000. Mutations are journalled to planning/beads/polish/PR4/LEAD/applied.jsonl.
Bodies are written before edges, so every new upstream is already named when its edge lands.
"""
import json
import os
import subprocess
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *(['..'] * 5)))
LEAD = os.path.join(ROOT, 'planning', 'beads', 'polish', 'PR4', 'LEAD')
JOURNAL = os.path.join(LEAD, 'applied.jsonl')
LOCK = ['--lock-timeout', '60000']
DRY = '--dry-run' in sys.argv
REG_NEW = '9b9ac3ebc07a6fb1705588b4bc737229de9e711a8ec1f8ebdd374cd4f2f7fde8'
REG_OLD = '86c7a0477d703fde94ab5cf130692f5b77d2860a65a339619a4b374d53cbf091'


def br_ids():
    out = {}
    for line in open(os.path.join(ROOT, '.beads', 'issues.jsonl'), encoding='utf-8'):
        if line.strip():
            x = json.loads(line)
            out[x['external_ref']] = x['id']
    return out


BR = br_ids()


def g97(what):
    """Upstream bullet text for a gate-record writer that had no path to BD-097."""
    return ("BD-097 (`fpl-bd-097-en2`): CELL-GATE, `registries/gates.toml` and the CI-principal `fpline gate register` "
            "that records %s, after `testlog validate` admits the cited log. Direct edge added at PR4 lead "
            "integration (B07 proposal 1): this bead writes a gate record and had no path to BD-097." % what)


# (plan id, field, old, new). field is description, acceptance_criteria or notes.
EDITS = []


def ed(pid, old, new, field='description'):
    EDITS.append((pid, field, old, new))


# ---- 1. BD-097 names BD-047 (checker X failure) and runs exec.gates_rerun_visible (B02 proposal 2) ----
ed('BD-097', "- BD-045 (`fpl-bd-045-q8j`): the CLI envelope, exit codes and refusal fixes.\n",
   "- BD-045 (`fpl-bd-045-q8j`): the CLI envelope, exit codes and refusal fixes.\n"
   "- BD-047 (`fpl-bd-047-rdx`; edge added at polish PR4 by B02): the `odr_` owner-decision record and its\n"
   "  `gates_rerun[]` contract (§54.5 rules 5 and 6), and the recorded owner decisions that `cond:<OPEN-id>` branches\n"
   "  honour. `gate check` treats every earlier PASS of a gate listed in an `odr_`'s `gates_rerun[]` as ineligible\n"
   "  until that gate runs again.\n")
ed('BD-097', "`alias_resolves` (KA-MEAS-02 → KA-RB-04); `admission_missing_profile`; `admission_wrong_profile`.",
   "`alias_resolves` (KA-MEAS-02 → KA-RB-04); `admission_missing_profile`; `admission_wrong_profile`;\n"
   "  `gates_rerun_voids_pass`: a PASS of a gate that an `odr_` lists in `gates_rerun[]` is ineligible until a later\n"
   "  eligible run of that gate (§54.5 rule 6).")
ed('BD-097', "`rerun.from_record`, `check_facts`;",
   "`rerun.from_record`, `exec.gates_rerun_visible` (over BD-047's `odr_` fixture, `gate check` lists each PASS\n"
   "  of a gate named in its `gates_rerun[]` as ineligible; `expected` that set, `src fixture:<digest>`, `cmp set_eq`),\n"
   "  `check_facts`;")
ed('BD-097', "BD-235 (`fpl-bd-235-4ik6`) and BD-237 (`fpl-bd-237-m01z`) at M2; every GATE-DLV bead.",
   "BD-235 (`fpl-bd-235-4ik6`) and BD-237 (`fpl-bd-237-m01z`) at M2; every GATE-DLV bead. PR4 lead integration added\n"
   "direct edges from the gate-record writers that had no path here: at M0 BD-090, BD-091, BD-098, BD-099, BD-103 and\n"
   "BD-104; at M1 BD-140, BD-150, BD-151, BD-152, BD-153, BD-154, BD-158 and BD-328; at M2 BD-192. BD-155 and BD-196\n"
   "reach this bead through BD-154 and BD-090.")

# ---- 2. B03: BD-103 -> BD-288 and BD-099 -> BD-288; both also gain BD-097 ----
ed('BD-103', "series and EIA bulk files. Malformed or hostile bytes",
   "series and EIA bulk files, and the PHMSA OPID-list, NPMS county-mileage and EIA-176 company-identifier workbooks\n"
   "(BD-288). Malformed or hostile bytes")
ed('BD-103', "  BD-052 (`fpl-bd-052-oai`), BD-065 (`fpl-bd-065-8of`).\n",
   "  BD-052 (`fpl-bd-052-oai`), BD-065 (`fpl-bd-065-8of`), BD-288 (`fpl-bd-288-5ao4`: the OPID-list XLSX, NPMS\n"
   "  county-mileage XLSX and NGQS EIA-176 XLSX/CSV readers, linked into the M0 profile).\n")
ed('BD-103', "- BD-011 (`fpl-bd-011-a2z`): the security pack scaffold, the secret scan and `registries/fuzz_targets.toml`.\n",
   "- BD-011 (`fpl-bd-011-a2z`): the security pack scaffold, the secret scan and `registries/fuzz_targets.toml`. If\n"
   "  BD-232's (`fpl-bd-232-ze8`) capture manifest was not yet published when BD-011 closed, its bootstrap-client row\n"
   "  stayed `planned`; this bead verifies the populated BD-232 client row and its native-boundary inventory on each\n"
   "  M0 candidate cut (BD-011 handoff, reached transitively; PR4 lead integration).\n")
ed('BD-103', "- BD-042 (`fpl-bd-042-c2s`): the harness and the `fpline.testlog/1` log contract and validator (rule 9).\n",
   "- BD-042 (`fpl-bd-042-c2s`): the harness and the `fpline.testlog/1` log contract and validator (rule 9).\n"
   "- BD-288 (`fpl-bd-288-5ao4`): the three M0 identity-source readers (OPID-list XLSX, NPMS county-mileage XLSX and\n"
   "  NGQS EIA-176 XLSX/CSV), their `registries/fuzz_targets.toml` rows and pinned seed corpora, which this bead's smoke\n"
   "  runs because they link into the M0 shipped profile (§52.3 GATE-SEC-01). Direct edge added at PR4 lead integration\n"
   "  (B03 proposal 1); this bead did not reach BD-288.\n"
   "- " + g97("one GATE-SEC-01 `gtr_` per subject cut") + "\n")
ed('BD-099', "appendices (BD-064); eTariff records and eCFR editions (BD-063); the BLS PPI-FG monthly values (BD-065).",
   "appendices (BD-064); eTariff records and eCFR editions (BD-063); the BLS PPI-FG monthly values (BD-065); the PHMSA\n"
   "OPID list, NPMS county mileage and EIA-176 company-identifier rows (BD-288).")
ed('BD-099', "- BD-042 (`fpl-bd-042-c2s`): the e2e harness and the `fpline.testlog/1` log contract and validator (rule 9).\n",
   "- BD-042 (`fpl-bd-042-c2s`): the e2e harness and the `fpline.testlog/1` log contract and validator (rule 9).\n"
   "- BD-288 (`fpl-bd-288-5ao4`): the M0 OPID-list, NPMS county-mileage and EIA-176 company-identifier rows, each a typed\n"
   "  fact with a `ProvenanceRecord`, which GATE-DATA-02 traces to raw bytes and re-parses (§47.10, §52.3). Direct edge\n"
   "  added at PR4 lead integration (B03 proposal 2); this bead did not reach BD-288.\n"
   "- " + g97("one GATE-DATA-02 `gtr_` per subject cut, under the stage keys `gates.toml` registers") + "\n")
ed('BD-288', "company-table manifest and raw digest for the GATE-NET-XWALK-01 label audit.\n",
   "company-table manifest and raw digest for the GATE-NET-XWALK-01 label audit.\n"
   "- BD-103 (`fpl-bd-103-x22`) runs the three reader fuzz targets from their pinned seed corpora in GATE-SEC-01's M0\n"
   "  smoke (edge added at PR4 lead integration).\n"
   "- BD-099 (`fpl-bd-099-fge`) traces these rows to raw bytes and re-parses them for GATE-DATA-02 (edge added at PR4 lead\n"
   "  integration).\n")

# ---- 3. Gate-record writers with no path to BD-097 (B07 proposal 1); minimal set, no redundant edges ----
ed('BD-090', "edge keeps this bead outside the BD-107 and BD-240 closures, because BD-303 has no consumer except this bead.\n",
   "edge keeps this bead outside the BD-107 and BD-240 closures, because BD-303 has no consumer except this bead.\n"
   "- " + g97("the KA-FA-01, -02 and -04 `gtr_` records (reported at M0, required at M1 by BD-184)") + " The edge\n"
   "  adds only M0 prerequisites and does not place this bead in the BD-107 or BD-240 closure.\n")
ed('BD-091', "  with the GATE-FILE-05 Stamp subset, reached through BD-019).\n",
   "  with the GATE-FILE-05 Stamp subset, reached through BD-019).\n"
   "- " + g97("the GATE-FILE-04 and GATE-FILE-05 `gtr_` records") + "\n")
ed('BD-098', "- BD-042 (`fpl-bd-042-c2s`): the e2e harness and the `fpline.testlog/1` log contract and validator (rule 9).\n",
   "- BD-042 (`fpl-bd-042-c2s`): the e2e harness and the `fpline.testlog/1` log contract and validator (rule 9).\n"
   "- " + g97("the GATE-CORE-06 M0 stage `gtr_`") + "\n")
ed('BD-104', "- BD-084 (`fpl-bd-084-94j`) — the cross-schedule comparisons, 3-Q quarter sums and packet classifications.\n",
   "- BD-084 (`fpl-bd-084-94j`) — the cross-schedule comparisons, 3-Q quarter sums and packet classifications.\n"
   "- " + g97("the four `GATE-COUP-04/M0/mr-1` … `mr-4` family-stage `gtr_` records").replace(': CELL', ' — CELL', 1) + "\n")
ed('BD-140', "  - BD-042 (fpl-bd-042-c2s): §57.2 log contract and E2E harness.\n",
   "  - BD-042 (fpl-bd-042-c2s): §57.2 log contract and E2E harness.\n"
   "  - " + g97("the GATE-CAP-02 `gtr_` and the KA-CAP-04 record") + "\n")
ed('BD-150', "- BD-042 (fpl-bd-042-c2s): the §57.2 log contract and the E2E harness (rule 9).\n",
   "- BD-042 (fpl-bd-042-c2s): the §57.2 log contract and the E2E harness (rule 9).\n"
   "- " + g97("the GATE-CORE-03 `gtr_` (class `pass`)") + "\n")
ed('BD-151', "  dispatch-side 309 on relayed calls, which `mint_via_mcp` and the end-to-end script's MCP server leg exercise.\n",
   "  dispatch-side 309 on relayed calls, which `mint_via_mcp` and the end-to-end script's MCP server leg exercise.\n"
   "- " + g97("the GATE-CORE-04 `gtr_` with claim kind P") + "\n")
ed('BD-152', "- BD-042 (fpl-bd-042-c2s): the log contract.\n",
   "- BD-042 (fpl-bd-042-c2s): the log contract.\n"
   "- " + g97("the GATE-CORE-05 `gtr_` (class `pass`)") + "\n")
ed('BD-153', "- BD-042 (fpl-bd-042-c2s): the log contract.\n",
   "- BD-042 (fpl-bd-042-c2s): the log contract.\n"
   "- " + g97("the GATE-CORE-14 `gtr_`") + "\n")
ed('BD-154', "- BD-042 (fpl-bd-042-c2s): the log contract.\n",
   "- BD-042 (fpl-bd-042-c2s): the log contract.\n"
   "- " + g97("the GATE-GYM-STEP-01 `gtr_` (class `pass`); BD-155 reaches BD-097 through this bead") + "\n")
ed('BD-158', "    (`P-B06-WP19T-03`, wired at polish PR1).\n- **Downstream.**",
   "    (`P-B06-WP19T-03`, wired at polish PR1).\n"
   "  - " + g97("both the GATE-DEBRIEF-01 and GATE-DEBRIEF-02 `gtr_` records") + "\n- **Downstream.**")
ed('BD-328', "  - BD-042 (fpl-bd-042-c2s): §57.2 log contract and E2E harness (required for `test` beads).\n",
   "  - BD-042 (fpl-bd-042-c2s): §57.2 log contract and E2E harness (required for `test` beads).\n"
   "  - " + g97("the GATE-GYM-RESUME-01 `gtr_` pass record") + "\n")
ed('BD-192', "  audit extends the eTariff capture to all oil index filers (see proposal P-B08-192-01).\n",
   "  audit extends the eTariff capture to all oil index filers (see proposal P-B08-192-01).\n"
   "- " + g97("the July 2027 audit's `gtr_`, which its [e2e] child will write once the epic is decomposed at M2") + "\n")

# ---- 4. B02 proposal 5: BD-076 replays BD-035's selection, which it did not reach ----
ed('BD-076', "- BD-014 (`fpl-bd-014-gxf`) provides exact quantities and explicit unit and heat bases.\n",
   "- BD-014 (`fpl-bd-014-gxf`) provides exact quantities and explicit unit and heat bases.\n"
   "- BD-035 (`fpl-bd-035-7qu`) supplies the `fpline-filing` `AsUsedBy(order)` vintage selection, which this bead replays\n"
   "  on BD-060's pinned workpapers: the originally filed 2019 inputs and the specified 2024 inputs, with exact CID sets\n"
   "  (196 eligible / 156 retained; 195 / 155). BD-035 verifies the selection on a synthetic fixture only. Direct edge\n"
   "  added at PR4 lead integration (B02 proposal 5), because BD-060 does not reach BD-035.\n"
   "- The two RM26-6 known answers run unchanged through BD-041's (`fpl-bd-041-4ep`) KA runner, reached through BD-060:\n"
   "  NOPR `'Exhibit 1'!C11` = −1.423294048624 pp and final `Exh1!D12` = −0.547985307557 pp, each within 1×10⁻⁹ pp\n"
   "  (BD-041 hands these replay-stage fixtures to this bead).\n")
ed('BD-035', "BD-076 (fpl-bd-076-ff8) replays the selection on BD-060's (fpl-bd-060-s6r) pinned workpapers, which are downstream of this bead.",
   "BD-076 (fpl-bd-076-ff8) replays the selection on BD-060's (fpl-bd-060-s6r) pinned workpapers; BD-060 does not reach\n"
   "   this bead, so BD-076 depends on it directly (edge added at PR4 lead integration).")

# ---- 5. WorldId text grammar: BD-012 owns the parser and printer (§42.3 crate table, §42.2 layers) ----
ed('BD-012', "**In.** The crate `fpline-core`, the `WorldId` and `EffectDigest` value types, the typed plan, domain and runtime id",
   "**In.** The crate `fpline-core`, the `WorldId` and `EffectDigest` value types (including `WorldId`'s §6.3 dotted\n"
   "canonical text form `sim.<scenario>.<seal8>`, `shp.<dep>`, `sho.<dep>.<opid>` and `live.<dep>.<opid>`, with its one\n"
   "parser and printer; PR4 lead ruling, see Dependencies), the typed plan, domain and runtime id")
ed('BD-012', "8. `world_and_effect_digest`: `WorldId` and `EffectDigest` round-trip their canonical bytes, and two equal byte\n"
   "   strings give equal `EffectDigest` values.",
   "8. `world_and_effect_digest`: `WorldId` and `EffectDigest` round-trip their canonical bytes, and two equal byte\n"
   "   strings give equal `EffectDigest` values.\n"
   "9. `world_text_round_trip` [PR4 lead ruling; §6.3, §42.2 L-1]: over the shared golden corpus of §6.3 world strings,\n"
   "   print(parse(s)) = s for every valid string and parse(print(w)) = w for every variant, the printed world is one\n"
   "   `:`-free key segment (§6.4), and each malformed corpus string is rejected. BD-034 and BD-044 call this parser and\n"
   "   test against the same corpus; neither re-parses world strings.")
ed('BD-012', "Later consumers through these beads include BD-024 (fpl-bd-024-zi9, CAS on `core::hash`), BD-042 (fpl-bd-042-c2s,",
   "**`WorldId` text grammar (PR4 lead ruling).** The §6.3 dotted parser and printer live here, beside the value type and\n"
   "its canonical bytes, because §42.3 places the shared `WorldId` value type in S0 `fpline-core` and §42.2 lets the\n"
   "U-layer `fpline-verbs` depend on S0 but not on the K-layer `fpline-authz`. BD-034 (fpl-bd-034-iy7) uses it for\n"
   "principals and the 305 world check, and BD-044 (fpl-bd-044-osi) parses the `<world>` key segment with it. Both\n"
   "reach this bead transitively, so no edge is added.\n\n"
   "Later consumers through these beads include BD-024 (fpl-bd-024-zi9, CAS on `core::hash`), BD-042 (fpl-bd-042-c2s,")
ed('BD-012', "4. The clippy `disallowed_methods` configuration is in place for K and E crates, and its compile-fail fixtures fail\n   as listed under Tests.",
   "4. The clippy `disallowed_methods` configuration is in place for K and E crates, and its compile-fail fixtures fail\n   as listed under Tests.\n"
   "5. `WorldId`'s §6.3 dotted text form has exactly one parser and printer, in this crate, and round-trips every variant\n"
   "   over the shared golden corpus of valid and malformed world strings (PR4 lead ruling).", field='acceptance_criteria')
ed('BD-034', "**Purpose.** Deliver the M0 slice of crate `fpline-authz`: the canonical `WorldId` grammar and its parser and printer,",
   "**Purpose.** Deliver the M0 slice of crate `fpline-authz`: the canonical `WorldId` grammar as authz uses it (its\n"
   "parser and printer are BD-012's, in `fpline-core`),")
ed('BD-034', "The lead decides who authors the parser (PR4 B02 notes §4). Either BD-012, which is already upstream of both beads, carries it, or this bead authors it in `fpline-core` and the lead adds a BD-044 → BD-034 edge.",
   "PR4 lead ruling: BD-012 authors the parser and printer in `fpline-core`, because §42.3 places the shared `WorldId` value type in S0 `fpline-core` and §42.2 lets the U-layer `fpline-verbs` depend on S0 but not on the K-layer `fpline-authz`. No BD-044 → BD-034 edge is added. This bead consumes and tests the BD-012 implementation.")
ed('BD-034', "authoring owner (BD-012 or this bead plus edge) referred to the lead.",
   "the PR4 lead integration ruled BD-012 the authoring owner (§42.2, §42.3); no BD-044 → BD-034 edge.", field='notes')

# ---- 6. L8-07: the registry target is 272 canonical codes (BD-009, BD-018, BD-036) ----
ed('BD-009', "After the lead's L8-02 mirror the count is 268. The dated PR4 receipts are in the registry parity paragraph under Dependencies.",
   "After the lead's L8-02 mirror the count was 268, and after L8-07 it is 272. The dated PR4 receipts are in the registry parity paragraph under Dependencies.")
ed('BD-009', "The plan states 268 codes, but the PR4 receipt measures 272 named in §7.6. The lead's resolution of that difference sets the pinned count. The historical 266-row PR1 and PR3 lint receipts remain traceable as observations.",
   "The pinned count is 272 canonical codes (L8-07: REGISTRIES §1.3 gained rows 125, 159, 542 and 543 and renamed 344 `GrantConditionsExceeded`; P2 §7.6 and P8 §57.3 state 272). The historical 266-row PR1 and PR3 receipts and the 268-row L8-02 receipt remain traceable as observations.")
ed('BD-009', "In the 268-row fixture, mutate either code’s name or exit and require a comparison failure.",
   "In the 272-row fixture, mutate either code’s name or exit and require a comparison failure.")
ed('BD-009', "in the 268-row fixture, row 704 under its pre-round-5 name `BasisLinkedNegotiated` fails REG-PARITY against §7.6's `NegotiatedFormulaUnauthorized`, although the count is still 268 (L8-02).",
   "in the 272-row fixture, row 704 under its pre-round-5 name `BasisLinkedNegotiated` fails REG-PARITY against §7.6's `NegotiatedFormulaUnauthorized`, although the count is still 272 (L8-02, L8-07).")
ed('BD-009', "on the PR4-pinned REGISTRIES.md and assembled plan, REG-PARITY reports exactly five findings.",
   "on the pre-L8-07 pin (REGISTRIES.md SHA-256 `%s`) and the assembled plan, REG-PARITY reports exactly five findings." % REG_OLD)
ed('BD-009', "The fixture is re-pinned with a dated receipt once the lead's sync resolves them.",
   "The lead's L8-07 sync resolved all five; this pin stays as a negative fixture. On the L8-07 pin (SHA-256 `%s`) REG-PARITY must report none: each of the 272 §7.6 codes has a formal §1.3 row with the same number, canonical name and exit [TARGET]." % REG_NEW)
ed('BD-009', "The bootstrap registry input is pinned at `planning/draft/REGISTRIES.md` SHA-256 `%s`: 268 canonical codes after L8-02, replacing the 266-row input of the PR1 and PR3 receipts." % REG_OLD,
   "The bootstrap registry input is re-pinned at `planning/draft/REGISTRIES.md` SHA-256 `%s`: 272 canonical codes after L8-07, replacing the 268-row L8-02 input (`%s`) and the 266-row input of the PR1 and PR3 receipts." % (REG_NEW, REG_OLD))
ed('BD-009', "Until the lead's sync, the same pin gives REG-PARITY's five known findings (`parity_pr4_known_answer`), so GATE-PLAN-LINT-01 cannot yet pass with the new checks enabled.",
   "The pre-L8-07 pin keeps REG-PARITY's five known findings (`parity_pr4_known_answer`) as a negative fixture; on the L8-07 pin GATE-PLAN-LINT-01 can pass with the new checks enabled.")
ed('BD-009', "It is routed to the lead as a plan defect, and this bead does not edit REGISTRIES.md.",
   "It is routed to the lead as a plan defect, and this bead does not edit REGISTRIES.md.\n\n"
   "[FACT; PR4 lead integration rerun, 2026-11-29, after L8-07] With `planning/draft/REGISTRIES.md` at SHA-256 "
   "`%s`, `plan_lint.py` over the 13 `planning/draft/P*.md` Parts reports `canonical_codes: 272`, 0 error-class "
   "findings and the 22-warning baseline (9 FPIPE and 13 per-file NUM-UNLABELLED summaries). §1.3 now has rows 125 "
   "ParameterFamilyMismatch, 159 MakeupCreditOverdrawn, 542 WriterDegraded (exit 4) and 543 AccessAuditUnavailable "
   "(exit 4), and row 344 is GrantConditionsExceeded. By block the §1.3 rows are 1xx 51, 2xx 52, 3xx 25, 4xx 31, 5xx 31, "
   "6xx 29 and 7xx 53. P2 §7.6 and P8 §57.3 state 272. The assembled plan has not been reassembled since L8-07 and still "
   "states 268, so it is not re-pinned here. The linter still has no REG-PARITY check, so the count is an observation, "
   "not the parity proof." % REG_NEW)
ed('BD-009', "The plan states that count as 268.", "The plan states that count as 272 (L8-07).")
ed('BD-009', "The plan states 268 codes, but the PR4 receipt measures 272 named in §7.6 (125, 159, 542 and 543 lack formal rows, and 344's name differs). The lead's resolution of that difference sets the pinned count. The historical 266-row PR1 and PR3 lint receipts remain traceable as observations.",
   "The pinned count is 272 canonical codes (L8-07: REGISTRIES §1.3 gained rows 125, 159, 542 and 543 and renamed 344 `GrantConditionsExceeded`; P2 §7.6 and P8 §57.3 state 272). The historical 266-row PR1 and PR3 lint receipts and the 268-row L8-02 receipt remain traceable as observations.",
   field='acceptance_criteria')
ed('BD-009', "After L8-02 the PR4 rerun reports 268 canonical codes and 0 errors, with REGISTRIES.md pinned by digest. PR4's per-code comparison finds 272 codes named in §7.6: 125, 159, 542 and 543 lack formal rows, and 344's name differs. This is a plan defect routed to the lead.",
   "After L8-02 the PR4 rerun reported 268 canonical codes and 0 errors. PR4's per-code comparison found 272 codes named in §7.6 (125, 159, 542 and 543 lacked formal rows, and 344's name differed); the lead's L8-07 sync added them, the target is now 272, and REGISTRIES.md is re-pinned by digest at PR4 lead integration.",
   field='notes')

ed('BD-018', "- Exactly the 268 canonical codes of §7.6.", "- Exactly the 272 canonical codes of §7.6 (L8-07).")
ed('BD-018', "The lead has the plan defect. This bead keeps the plan's 268 figure.",
   "The lead resolved the plan defect under L8-07: REGISTRIES §1.3 (SHA-256 `%s`) gained rows 125, 159, 542 and 543\n"
   "and renamed 344 `GrantConditionsExceeded`, and `plan_lint` over the drafts reports 272 canonical codes and zero\n"
   "errors. This bead's target is therefore 272." % REG_NEW)
ed('BD-018', "1. Exactly 268 canonical refusals, the authoritative verb roster,",
   "1. Exactly 272 canonical refusals (L8-07), the authoritative verb roster,")
ed('BD-018', "to the same 268 live §7.6 identities,", "to the same 272 live §7.6 identities,")
ed('BD-018', "3. `count_268`: exactly 268 live codes load, and each one matches §7.6 by number, canonical name and exit. The expected count is the plan's figure, which the lead's resolution of the PR4 parity finding may change;",
   "3. `count_272`: exactly 272 live codes load, and each one matches §7.6 by number, canonical name and exit. The expected count is the plan's figure after L8-07, including 125, 159, 542, 543 and 344 `GrantConditionsExceeded`;")
ed('BD-018', "3. Check the counts: 268 codes, the tombstones,", "3. Check the counts: 272 codes, the tombstones,")
ed('BD-018', "1. Exactly 268 canonical refusals, the authoritative verb roster,",
   "1. Exactly 272 canonical refusals (L8-07), the authoritative verb roster,", field='acceptance_criteria')
ed('BD-018', "to the same 268 live §7.6 identities,", "to the same 272 live §7.6 identities,", field='acceptance_criteria')
ed('BD-018', "PR2: Load all 268 live refusals including 625 and 711.",
   "PR2: Load all live refusals including 625 and 711 (268 then; 272 after L8-07).", field='acceptance_criteria')
ed('BD-018', "PR2: Load all 268 live refusals including 625 and 711.",
   "PR2: Load all live refusals including 625 and 711 (268 then; 272 after L8-07).", field='notes')

ed('BD-036', "1. All 268 round-6 live codes load from BD-018's compiled `refusals.toml`;",
   "1. All 272 live codes (L8-07) load from BD-018's compiled `refusals.toml`;")
ed('BD-036', "`expected` 268 live codes,", "`expected` 272 live codes,")
ed('BD-036', "the compiled TOML rows (268 round-6 live codes,", "the compiled TOML rows (272 live codes after L8-07,")
ed('BD-036', "1. All 268 round-6 live codes load from BD-018's refusals.toml",
   "1. All 272 live codes (L8-07) load from BD-018's refusals.toml", field='acceptance_criteria')

# ---- 7. Handoffs named in the receiving beads (B01 proposals 2-3, B02 proposals 3-4, B03 proposal 3, B06 proposal 1) ----
ed('BD-046', "every other read and every write gives `exec.exit 4` and the registered refusal (§39.11 F1).",
   "every other read and every write gives `exec.exit 4` and the registered refusal (§39.11 F1). Reruns handed here (PR4 lead integration, B01): `exec.operations_survive_writer` reruns BD-022's (`fpl-bd-022-dwq`) `operations_survive_writer` on the real service, where a degraded writer leaves the doctor probe and a freshness-required read answering 541 or 540 (exit 4) within the CLI budget; `exec.doctor_rebuild_mismatch` runs BD-025's (`fpl-bd-025-qce`) `rebuild_mismatch` through the doctor wiring, where an altered projection digest is discarded, fresh reads return 541 until the rebuild ends, and the digests then match.")
ed('BD-100', "- The audited 2020–2025 Ratebase corpus manifest (from BD-099) and its reference projection digest, per profile.\n",
   "- The audited 2020–2025 Ratebase corpus manifest (from BD-099) and its reference projection digest, per profile. This\n"
   "  is the `fixtures/ratebase/2020-2025` build that BD-025 (`fpl-bd-025-qce`) hands to this bead: built here from BD-055's\n"
   "  (`fpl-bd-055-v6n`) extracted facts and pinned by CAS digest, because BD-025 does not reach BD-055 (PR4 lead\n"
   "  integration, B01 handoff).\n")
ed('BD-102', "`refused`, `already_prepared` or `refused_at_import` (a bead-registered word).",
   "`refused`, `already_prepared` or `refused_at_import` (a bead-registered word). Examples handed to this bead (PR4 lead\n"
   "integration, B02): BD-045's (`fpl-bd-045-q8j`) 221 `VintageUnspecified` refusal and its fix round trip on `fpline filing\n"
   "get`; BD-055's (`fpl-bd-055-v6n`) and BD-057's (`fpl-bd-057-r63`) `fpline filing get <ff_> --vintage AsOriginallyFiled`\n"
   "read, compared with the oracle value, and the no-policy multi-vintage read that refuses 221. All run on the real\n"
   "binary after BD-092 (`fpl-bd-092-ypt`) ships the CLI row.")
ed('BD-096', "golden envelopes; the GATE-QST-01 M0 stage record (BD-048's acceptance assigns the record to this bead).",
   "golden envelopes; the GATE-QST-01 M0 stage record (BD-048's acceptance assigns the record to this bead). The four\n"
   "Ratebase rows (the 1 July ceiling for a movement, a filer's census status, a KA status and a registration's receipt)\n"
   "run through BD-048's recipe executor after BD-092's handlers exist; BD-048 itself closes on its four GATE-QST-01\n"
   "fixture cards (PR4 lead integration, B02 handoff).")
ed('BD-326', "Uses `BD-063`'s `CID` / company-id registry to validate each snapshot's\n  pipeline identifier and quarter scope before admitting `Reported{ff_}` rows downstream.",
   "Cross-checks each snapshot's pipeline identifier and quarter scope against BD-063's eTariff\n"
   "  filer-identifier token before admitting `Reported{ff_}` rows downstream. BD-063 keeps no CID registry: canonical CIDs\n"
   "  come from eCollection and PUDL (§47.9, `ferc.data_api` row). Corrected at PR4 lead integration (B03 proposal 3).")
ed('BD-193', "- the prospective forecast families that BD-136 registered (the Q2 and Q3 2027 Form 3-Q families, CER monthly and\n  daily series, and EIA weekly storage);",
   "- the prospective forecast families that BD-136 registered (the Q2 and Q3 2027 Form 3-Q families, with the Q4-2027\n"
   "  `q4_only` instance that BD-325, `fpl-bd-325-izo3`, carries and that is still pending at M2; the CER monthly series;\n"
   "  the daily Viking Emerson I series, SYS-GAS-2 provisional, whose registration BD-684, `fpl-bd-684-2sak`, owns; and EIA\n"
   "  weekly storage). Both are reached through BD-136 (PR4 lead integration, B06 proposal 1);")

# (child, parent, reason) - added after every body is written.
EDGES = [
    ('BD-103', 'BD-288', 'B03 proposal 1: GATE-SEC-01 fuzzes every reader linked in the M0 profile; BD-288 registers three'),
    ('BD-099', 'BD-288', 'B03 proposal 2: GATE-DATA-02 traces every M0 fact; BD-288 rows are M0 facts with ProvenanceRecords'),
    ('BD-076', 'BD-035', 'B02 proposal 5: KA-RB-01 replays BD-035 AsUsedBy(order) selection; BD-060 does not reach BD-035'),
] + [(c, 'BD-097', 'B07 proposal 1: writes a gate record and had no path to BD-097') for c in (
    'BD-090', 'BD-098', 'BD-103', 'BD-099', 'BD-091', 'BD-150', 'BD-153', 'BD-154', 'BD-328', 'BD-158', 'BD-192',
    'BD-104', 'BD-140', 'BD-152', 'BD-151')]


def run(args):
    r = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    return r.returncode, r.stdout, r.stderr


def show(br):
    code, out, err = run(['br', 'show', br, '--json'] + LOCK)
    if code:
        raise SystemExit('br show %s failed: %s' % (br, err))
    d = json.loads(out)
    return d[0] if isinstance(d, list) else d


def journal(rec):
    if not DRY:
        with open(JOURNAL, 'a', encoding='utf-8') as fh:
            fh.write(json.dumps(rec, ensure_ascii=False) + '\n')


def main():
    by_bead = {}
    for pid, field, old, new in EDITS:
        by_bead.setdefault(pid, []).append((field, old, new))
    failed = []
    for pid, edits in by_bead.items():
        br = BR[pid]
        live = show(br)
        vals = {f: live.get(f) or '' for f in ('description', 'acceptance_criteria', 'notes')}
        ok = True
        for field, old, new in edits:
            n = vals[field].count(old)
            if n != 1:
                print('MISS %s %s: %d occurrences of %r' % (pid, field, n, old[:90]))
                ok = False
                break
            vals[field] = vals[field].replace(old, new)
        if not ok:
            failed.append(pid)
            continue
        changed = [f for f in vals if vals[f] != (live.get(f) or '')]
        print('%s %s: %s (+%d words)' % ('DRY' if DRY else 'EDIT', pid, ','.join(changed),
                                          sum(len(vals[f].split()) - len((live.get(f) or '').split()) for f in changed)))
        if DRY or not changed:
            continue
        body = os.path.join(LEAD, '%s.md' % pid)
        with open(body, 'w', encoding='utf-8') as fh:
            fh.write(vals['description'])
        args = ['br', 'update', br, '--if-unchanged', live['updated_at']] + LOCK
        if 'description' in changed:
            args += ['--description-file', body]
        if 'acceptance_criteria' in changed:
            args += ['--acceptance-criteria', vals['acceptance_criteria']]
        if 'notes' in changed:
            args += ['--notes', vals['notes']]
        code, out, err = run(args)
        if code:
            print('  br update failed (%d): %s' % (code, err.strip()[:300]))
            failed.append(pid)
            continue
        journal({'bead': pid, 'br': br, 'updated_fields': changed, 'body_file': 'LEAD/%s.md' % pid,
                 'edits': len(edits)})
    if failed:
        raise SystemExit('stopped before edges; failed beads: %s' % failed)
    for child, parent, why in EDGES:
        if DRY:
            print('DRY edge %s -> %s' % (child, parent))
            continue
        code, out, err = run(['br', 'dep', 'add', BR[child], BR[parent]] + LOCK)
        status = 'added' if code == 0 else 'refused: %s' % (err.strip() or out.strip())[:200]
        print('edge %s -> %s %s' % (child, parent, status))
        journal({'edge': [child, parent], 'br': [BR[child], BR[parent]], 'status': status, 'why': why})


if __name__ == '__main__':
    main()
