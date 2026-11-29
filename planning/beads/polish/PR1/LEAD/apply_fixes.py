#!/usr/bin/env python3
"""Apply checked PR1 body, title and dependency edits through br."""
from pathlib import Path
import re
import subprocess
import sys

from graph_check import load, reachable

OUT = Path(__file__).resolve().parent


def bd(n):
    return f"BD-{n:03d}"


EDGES = {
    (45, 19): "Supplies the shared wording lint for human text, robot-docs and generated help under INV-SUB-36.",
    (55, 51): "Supplies the version key, SchemaFingerprint quarantine and as-of contract for extracted FilingFacts.",
    (102, 281): "Supplies the real CLI/daemon keyed-write admission and unchanged-replay evidence for INV-SUB-29. Cite its matrix receipt in the M0 CLI record.",
    (107, 282): "Supplies the pinned reference-host measurements for SLO-SUB-06 and SLO-SUB-08. Cite both results at the M0 cut under the existing service thresholds.",
    (152, 312): "Supplies the real CELL-AUD writer and durable AccessEvent. Inject persistence failure against it and verify 543, no released data and the audited cache-hit control.",
    (171, 124): "Supplies D-40 CaptureAttribution. Fixture the owner-scorable terms with synthetic clauses and value shares. A term without attribution stays system value.",
    (171, 139): "Supplies Firm issue and exercisable-right algebra. Issue the v0 contract book against the declared corridor envelope and preserve priority and exercisable quantity.",
    (174, 331): "Supplies the pinned T1 toy-world bytes and digest for the frozen arm and scoring contract in KILL-GYM-MEANING.",
    (184, 328): "Supplies M1 GATE-GYM-RESUME-01 evidence over at least 1,000 interrupted episodes alongside the BD-180 preview. Carry its eligible evidence and uninterrupted-only fallback in the M1 stage map.",
    (189, 165): "Supplies the M1 GATE-TRF-06 LegalProposition registry and source-change invalidation. Extend those vintaged rows and fixtures with the RegCo refusal set.",
    (190, 158): "Supplies the shared counterfactual attribution identity and planted-value fixtures for GATE-DEC-03. Use exact conservation of per-record deltas plus the interaction residual.",
    (201, 159): "Supplies the twelve frozen TRK-TUTOR-01 lessons as the GATE-ROBOT-01 regression set. Report their results separately from the independently authored 20 held-out tasks.",
}

TITLES = {
    161: "Batch apportionment, quality bank and linefill lots (KA-LIQ-02 through KA-LIQ-05)",
    209: "SYS-HYD-1 pinned Y-network and scale fixture, GATE-PHYS-VER, GATE-PHYS-ADEQ and KA-HYD-01..05",
    213: "Gym Linepack episodes, GATE-GYM-PARITY-01, GATE-GYM-THRU-01 and GATE-GYM-MEMO-01",
    218: "Gym v2 capital and TRK-CAPEX-01, GATE-CAPX-01, GATE-CAPX-02, GATE-OSN-REGIME, KILL-OSN-MULT and GATE-TRF-05",
    219: "Integrity generator and hazard integral, GATE-HOOP-GEN-01, GATE-HOOP-GEN-02, GATE-HOOP-HAZ-01 and TRK-INTEG-01",
    222: "Cushion, Cryo, LDS and Blowdown gym, GATE-STOR-01, GATE-CRYO-01, GATE-HOOP-LDS-01 and GATE-BLOW-01",
    225: "Owner-approved operator-data lane (OPEN-OPERATOR-SHADOW), GATE-OT-01, real-meter Prover and one-way intake",
    227: "End-to-end company gym, TRK-CEO-01 and multi-system campaigns, GATE-CORE-05 and GATE-CEO-E2E-01",
    326: "Keyless EBB Index of Customers (ebb.ioc) snapshot harvester for the CapacityRight pilot",
}

# Bracketed numbers are expanded to the plan and tracker IDs.
ADDITIONS = {
    11: [("design", "List the external curl executable invoked by {232} in the SBOM or its build-tool inventory, with version, origin and bootstrap use. Report it separately from linked production packages (§40.2, §45.6).")],
    27: [("dependencies", "Downstream {102} replays registered anchor-diff CLI examples against the real producer and pins their expected evidence.")],
    28: [("dependencies", "Downstream {102} replays eligible obligation CLI examples against the released registry and automaton. Retain direct use of {16} for clock and calendar data.")],
    43: [("design", "In the §51.5–§51.6 fixture register, pin class, input digest, seed and expected detecting control before an M0 run. Register {99}'s identity, period/vintage, scale, duplicate, silent-drop, truncated-object and changed-parser classes, {100}'s fast-but-wrong and correct-but-slow controls, {101}'s true, missing, misspelled, non-boolean, null-map and extra-key flag controls, {102}'s missing handler and missing producer, and {103}'s banned crate, unpinned source, planted secret and missing inventory row. The suites consume these registrations and own their implementations and gate records.")],
    46: [("design", "For OPEN-SUB-13, doctor distinguishes M0 candidate/test-only evidence from supported durability. Render the filesystem, device, flush mode, pinned host and qualification status. Report unsupported until the applicable {109} result passes the supported-mode policy. A successful M0 rehearsal carries candidate evidence only.")],
    55: [("scope", "Extract Form 2 p.514's reported transmission-line mileage by state for {72}'s §48.4 state-set Jaccard check, preserving filer, vintage, reported scope and raw locator. Where no usable state set is reported, keep `unavailable`.")],
    74: [("acceptance", "The assembled M0 GATE-TRF-01 reported record cites the pinned re-rendered Page 700 lines and screen-only status-guard witness from {91} alongside this cohort receipt. Evaluate the guard at the same cut, including missing or unpassed qualifications. This evidence joins at record assembly. The calculation remains upstream of the renderer.")],
    79: [("design", "Keep the initial ceiling and basis field under the existing order. At {89}'s absorption step, compute the recorded C_y through `tariff::ceiling::next` and adopt `RateBasisKind`. Use the pinned KA-RB-02 byte comparison to confirm unchanged filing and rate semantics.")],
    97: [("design", "Pin {264}'s independent corpus manifest digest as the GATE-WORD-01 input and {265}'s temporal oracle manifest digest as the GATE-CORE-09 input (§52.3). Resolve them as stage inputs at the candidate cut. For GATE-DATA-01, identify {49} as the catalogue producer and {50} as the policy-aware link-check producer, each with its own evidence digest."),
         ("design", "Match the §52.3 stage inventory to the existing producers and their work orders. GATE-STORE-01 uses `k` and `f` per profile ({100}). GATE-DATA-02 uses `trace`, `reparse` and `direct_controls` ({99}). GATE-CORE-02 uses the `golden`, `static` and `export_fuzz` evidence from {20}, {7} and {101}. GATE-VERBS-01 uses `m0_cli` ({102}). GATE-CORE-06 and GATE-SEC-01 use their `m0` producers ({98} and {103}). The registered acceptance classes and profile eligibility follow §51.10 and §52.3.")],
    102: [("tests", "Use registered eligible CLI examples to replay the {32}–{37} library cases against shipped handlers from {44}, {45} and {92}, with frozen input/output or refusal digests. Derive the exact handler and fixture edges from the agreed example roster. A missing producer fails the import check.")],
    103: [("tests", "On each shipped production BuildProfile, assert that the {283} loopback test CA and its trust hook cannot be selected by production features, configuration or environment. Exercise the negative control with the trust hook planted in a test inventory. Confine the fixture CA to the dev-only profile (§40.2, §45.6).")],
    131: [("tests", "Classify the §52.3 KA-MEAS-05 exceptions against the independently pinned FIX-XSCHED-FUEL roster from {300}, consumed via {84}. Retain the distinct matched-CER and {121} retained-versus-used inputs and cite each artifact digest.")],
    143: [("tests", "Preregister the M1 Prover-close fault cases from §51.6 and §51.11 against GATE-CLOSE-01 and GATE-MEAS-03, with each independent oracle and detecting control. At the integrated publication rerun, record a scoped GATE-CORE-11 witness for the §9.5/§9.8 correction-window cases alongside GATE-CLOSE-01 evidence.")],
    147: [("design", "At CELL-EP publication, pass the authorized receipt and root to {110}'s writer-side contract (§39.2, §35.10) and bind evidence to the actually published root. {148} owns sealed scorer receipts.")],
    160: [("tests", "For KA-SCHED-01's cycle-table identity, cite the exact accepted KA-CORE-01 digest from {16}, based on {265}'s pinned Order 809 and tariff oracle inputs. Preserve the EPSQ, floors and tariff-specific DST fixture results separately.")],
    182: [("tests", "Pin the {313} real parser adapter coverage manifest reached through the packet path. Include its digest in each coverage rollup for the complete 500-case real end-to-end text-injection gate.")],
    183: [("tests", "Run the {131} status fixtures at the same anchor. Missing or failed T-4 exposes deciles only and refuses rank via 271. A missing or failed staff-rebuild verdict keeps the CosShadow-dependent branch screen-only. Record the expected refusals while executing both independent oil-ceiling and clause-based gas paths.")],
    184: [("dependencies", "The {303} settlement-capture slice reaches this candidate through {90}. Cite its scope and digest with the M1 money-only shadow evidence. Keep the M0 exclusion.")],
    193: [("acceptance", "Resolve the registered July 2027 index-multiplier and SYS-LIQ-2 ceiling nowcasts from {95} through the forecast resolution path against the eligible FERC notice (§19.8.7, §55.11). Use the frozen audit inputs from {192} where applicable. Append the receipt or its missing-evidence disposition to the separate nowcast column. Neither contributes to the prospective score.")],
    218: [("design", "Use the preregistered greenfield inception denominator and its receipt digest from {319}, via {132}, as typed inputs to the M4 GATE-OSN-REGIME use stage. Bind selection and preregistration cut before outcome-dependent fitting.")],
}


def br(*args):
    proc = subprocess.run(["br", "--lock-timeout", "60000", "--json", *args],
                          capture_output=True, text=True)
    if proc.returncode:
        raise SystemExit(f"{args[:2]}: {proc.stderr.strip()} {proc.stdout.strip()}")


def insert(body, section, addition):
    for match in re.finditer(r"(?im)^(#{1,3}) (.*)$", body):
        heading = re.sub(r"^\d+\.\s+", "", match.group(2)).lower()
        if not heading.startswith(section):
            continue
        next_header = re.search(rf"(?m)^#{{1,{len(match.group(1))}}} ", body[match.end():])
        boundary = len(body) if next_header is None else match.end() + next_header.start()
        return body[:boundary].rstrip("\n") + "\n\n" + addition + "\n\n" + body[boundary:]
    raise ValueError(f"Could not find heading {section!r}")


def main():
    apply = sys.argv[1:] == ["--apply"]
    issues, live = load(Path(".beads/issues.jsonl"))
    proposed = {b: set(ps) for b, ps in live.items()}
    for child, parent in EDGES:
        c, p = bd(child), bd(parent)
        if c in reachable(proposed, [p]):
            raise SystemExit(f"Proposed cycle {c} -> {p}")
        proposed[c].add(p)

    def expand(s):
        return re.sub(r"\{(\d+)\}", lambda m: f"{bd(int(m[1]))} ({issues[bd(int(m[1]))]['id']})", s)

    updates = []
    for n in sorted(set(ADDITIONS) | set(TITLES) | {c for c, p in EDGES} | {180, 241, 326}):
        p = bd(n)
        issue = issues[p]
        body = previous_body = issue["description"]
        title = f"{p} · {TITLES[n]}" if n in TITLES else issue["title"]
        changes = list(ADDITIONS.get(n, []))
        links = [f"- {{{parent}}}. {reason}" for (child, parent), reason in EDGES.items() if child == n]
        if links:
            changes.append(("dependencies", "\n".join(links)))
        if n == 45:
            body = re.sub(r"- Proposed edge BD-045 → BD-019 .*?\n(?:  [^\n]+\n)*", "", body)
        if n == 55:
            body = body.replace("The quarantine contract is BD-051's; this bead honours it without an edge (see polish notes).",
                                "BD-051's quarantine and vintage contract also applies to the p.514 state-set extraction.")
        if n == 180:
            body = body.replace("owns the world/checkpoint implementation and GATE-GYM-RESUME-01's ≥1,000 interrupted episode qualification.",
                                "owns the world/checkpoint implementation. " + expand("{328}") +
                                " owns GATE-GYM-RESUME-01's ≥1,000 interrupted episode qualification.")
        if n == 241:
            body = body.replace("BD-239 owns the restore implementation and M0 stage;",
                                "BD-239 owns the M0 fixture, seal and test stage. " + expand("{308}") +
                                " owns restore implementation and is reached through BD-239;")
            body = body.replace("restore mechanics, BD-126", "M0 fixture/seal, " + expand("{308}") +
                                " restore mechanics via BD-239, BD-126")
        if n == 326:
            body = body.replace("snapshot harvester under `OPEN-EBB-HARVEST`",
                                "keyless snapshot harvester for the CapacityRight pilot", 1)
        if n == 184:
            body = body.replace("The 38 direct children", "The direct prerequisite roster")
        for section, sentence in changes:
            expanded = expand(sentence)
            if expanded not in body:
                body = insert(body, section, expanded)
        args = []
        if body != previous_body:
            args += ["--description-file", str(OUT / f"{p}.md")]
        if title != issue["title"]:
            assert len(title) <= 150, title
            args += ["--title", title]
        if args:
            updates.append((p, issue, body, args))

    for p, issue, body, args in updates:
        print("update", p, *[arg for arg in args if arg.startswith("--")], flush=True)
        if apply:
            if "--description-file" in args:
                (OUT / f"{p}.md").write_text(body)
            br("update", issue["id"], "--if-unchanged", issue["updated_at"], *args)

    for child, parent in EDGES:
        c, p = bd(child), bd(parent)
        if p not in live[c]:
            print("add", c, p, flush=True)
            if apply:
                br("dep", "add", issues[c]["id"], issues[p]["id"])


if __name__ == "__main__":
    main()
