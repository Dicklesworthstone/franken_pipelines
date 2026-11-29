#!/usr/bin/env python3
"""Assemble COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md from planning/draft/P*.md.

Order: P0, P1, P2, P3a, P3b, P3c, P3d, P4, P5, P6, P7, P8, P9 (appendices).
Inserts a generated table of contents after the P0 title block (before '# PART 0').
Writes to a temp file then renames atomically. Never deletes anything.

Usage: python3 planning/tools/assemble_plan.py [--out PATH] [--check]
  --check  assemble to a temp path in planning/draft/.assembly/ and print stats only.
"""
import argparse
import hashlib
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DRAFT = os.path.join(ROOT, "planning", "draft")
ORDER = [
    "P0_document_control.md",
    "P1_thesis.md",
    "P2_epistemic_authority_core.md",
    "P3a_network_fluids_hydraulics_measurement.md",
    "P3b_commercial_scheduling_tariff.md",
    "P3c_integrity_risk_controlroom_emissions.md",
    "P3d_ledger_decisions_capital_filings.md",
    "P4_hydrotest_gym.md",
    "P5_substrate_suite_engineering.md",
    "P6_survey_public_data.md",
    "P7_verification_gates_risks_opens.md",
    "P8_delivery_milestones_beads.md",
    "P9_appendices.md",
]
TOC_MARK = "# PART 0 — DOCUMENT CONTROL"


def slug(h):
    s = h.strip().lower()
    s = re.sub(r"[^\w\- ]", "", s)
    return s.replace(" ", "-")


def build_toc(text):
    lines = ["## Contents", ""]
    in_code = False
    for ln in text.splitlines():
        if ln.startswith("```"):
            in_code = not in_code
            continue
        if in_code:
            continue
        m = re.match(r"^(#{1,2}) (.+)$", ln)
        if not m:
            continue
        level, title = len(m.group(1)), m.group(2).strip()
        if title.startswith("COMPREHENSIVE PLAN") or title == "Contents":
            continue
        indent = "" if level == 1 else "  "
        lines.append(f"{indent}- [{title}](#{slug(title)})")
    lines.append("")
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(ROOT, "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"))
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()

    parts, manifest = [], []
    for name in ORDER:
        p = os.path.join(DRAFT, name)
        if not os.path.exists(p):
            sys.exit(f"missing part: {name}")
        t = open(p, encoding="utf-8").read().rstrip("\n") + "\n"
        parts.append(t)
        manifest.append((name, t.count("\n"), hashlib.sha256(t.encode()).hexdigest()[:16]))

    body = "\n\n".join(parts)
    if TOC_MARK not in body:
        sys.exit("P0 lacks the '# PART 0 — DOCUMENT CONTROL' heading; cannot place TOC")
    toc = build_toc(body)
    body = body.replace(TOC_MARK, toc + "\n" + TOC_MARK, 1)
    footer = ["", "---", "", "Assembly manifest (part, lines, sha256/16):", ""]
    footer += [f"- `{n}` {l} lines `{h}`" for n, l, h in manifest]
    body = body.rstrip("\n") + "\n" + "\n".join(footer) + "\n"

    out = a.out
    if a.check:
        os.makedirs(os.path.join(DRAFT, ".assembly"), exist_ok=True)
        out = os.path.join(DRAFT, ".assembly", "PLAN_CHECK.md")
    tmp = out + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(body)
    os.replace(tmp, out)
    print(f"wrote {out}: {body.count(chr(10))} lines, {len(body.encode())} bytes")
    for n, l, h in manifest:
        print(f"  {n:48s} {l:6d}  {h}")


if __name__ == "__main__":
    main()
