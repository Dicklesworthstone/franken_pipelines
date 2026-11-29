"""R5 P8: the closures round 5 adds to §57.6 (C-20, L5-06).

Stdlib only. Run from the workspace root:

    python3 -I planning/review/R5-sims/P7/closure_checks.py planning/draft/P8_delivery_milestones_beads.md

It parses the §57.3-§57.5 bead rows the same way as planning/review/R1-sync-sims/dag_check.py (row edges only, no
rule-9 import edges, which only add BD-042) and checks:
  * the Ratebase release receipt BD-240 (GATE-RB-05) holds no Ledger, shadow-executor, FA or gym bead: neither
    BD-090 (shadow executor) nor BD-142 (books), and no WP-17, WP-18 or WP-19 bead;
  * the platform M0 closure BD-107 no longer holds BD-090, while the M1 closure BD-184 does (KA-FA-01/-02/-04 are
    M0 optional and M1 required);
  * no program-lane bead (WP-31) is in any GATE-DLV closure, and every WP-31 bead depends only on beads that exist.
"""
import re
import sys

DLV = ("BD-107", "BD-184", "BD-204", "BD-215", "BD-223", "BD-226", "BD-231")


def parse(path):
    lines = open(path, encoding="utf-8").read().split("\n")
    s = next(i for i, l in enumerate(lines) if l.startswith("### 57.3"))
    e = next(i for i, l in enumerate(lines) if l.startswith("### 57.6"))
    beads = {}
    for l in lines[s:e]:
        if not l.startswith("| BD-"):
            continue
        c = [x.strip() for x in re.split(r"(?<!\\)\|", l)[1:-1]]
        if len(c) != 7:
            continue
        deps = [] if c[4] in ("—", "-", "") else [x.strip() for x in c[4].split(",")]
        beads[c[0]] = dict(wp=c[3], deps=deps)
    return beads


def closure(beads, root):
    seen, stack = set(), [root]
    while stack:
        for d in beads[stack.pop()]["deps"]:
            if d not in seen:
                seen.add(d)
                stack.append(d)
    return seen


def main():
    beads = parse(sys.argv[1])
    ok = True
    c240 = closure(beads, "BD-240")
    bad = sorted(x for x in c240 if x in ("BD-090", "BD-142") or beads[x]["wp"] in ("WP-17", "WP-18", "WP-19"))
    print(f"closure BD-240 (GATE-RB-05): {len(c240)} beads; Ledger/shadow/FA/gym hits: {bad or 'none'}")
    ok &= not bad
    in107, in184 = "BD-090" in closure(beads, "BD-107"), "BD-090" in closure(beads, "BD-184")
    print(f"BD-090 in BD-107 closure: {in107}; in BD-184 closure: {in184}")
    ok &= (not in107) and in184
    prog = sorted(b for b, x in beads.items() if x["wp"] == "WP-31")
    hits = {d: sorted(set(prog) & closure(beads, d)) for d in DLV if d in beads}
    hits = {d: h for d, h in hits.items() if h}
    print(f"program-lane beads (WP-31): {len(prog)} ({prog[0]}..{prog[-1]}); in a GATE-DLV closure: {hits or 'none'}")
    ok &= not hits
    missing = sorted((b, d) for b in prog for d in beads[b]["deps"] if d not in beads)
    print(f"program-lane dependencies on unknown beads: {missing or 'none'}")
    ok &= not missing
    print("all round-5 closure checks pass" if ok else "A CHECK FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
