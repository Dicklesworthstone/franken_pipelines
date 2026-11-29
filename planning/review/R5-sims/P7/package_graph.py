"""R5 P8: recheck §57.6's package-graph claim after the round-5 beads.

Stdlib only. Run from the workspace root:

    python3 -I planning/review/R5-sims/P7/package_graph.py planning/draft/P8_delivery_milestones_beads.md

Method (§57.6): assign each bead its milestone from the enclosing §57.3-§57.5 heading, exactly as
planning/review/R1-sync-sims/dag_check.py does ("#### Post-M6 frontier lane" inherits M6); form one node per
(package, milestone) slice; add an edge for every row dependency between beads of different packages, excluding
WP-30 at either end (§56.1); report cycles by Kahn's algorithm.
"""
import collections
import re
import sys


def parse(path):
    lines = open(path, encoding="utf-8").read().split("\n")
    s = next(i for i, l in enumerate(lines) if l.startswith("### 57.3"))
    e = next(i for i, l in enumerate(lines) if l.startswith("### 57.6"))
    beads, ms = {}, None
    for l in lines[s:e]:
        if l.startswith("### 57.3"):
            ms = "M0"
        elif l.startswith("### 57.4"):
            ms = "M1"
        else:
            m = re.match(r"#### (M[2-6]) ", l)
            if m:
                ms = m.group(1)
        if not l.startswith("| BD-"):
            continue
        c = [x.strip() for x in re.split(r"(?<!\\)\|", l)[1:-1]]
        if len(c) != 7:
            continue
        deps = [] if c[4] in ("—", "-", "") else [x.strip() for x in c[4].split(",")]
        beads[c[0]] = dict(wp=c[3], deps=deps, ms=ms)
    return beads


def main():
    beads = parse(sys.argv[1])
    node = {b: (x["wp"], x["ms"]) for b, x in beads.items()}
    edges = set()
    for b, x in beads.items():
        for d in x["deps"]:
            if d not in beads:
                continue
            u, v = node[b], node[d]
            if u[0] == v[0] or "WP-30" in (u[0], v[0]):
                continue
            edges.add((u, v))
    nodes = sorted({n for e in edges for n in e})
    indeg = {n: 0 for n in nodes}
    out = collections.defaultdict(list)
    for u, v in edges:
        indeg[u] += 1
        out[v].append(u)
    q = [n for n in nodes if indeg[n] == 0]
    seen = 0
    while q:
        n = q.pop()
        seen += 1
        for m in out[n]:
            indeg[m] -= 1
            if indeg[m] == 0:
                q.append(m)
    cyc = sorted(n for n in nodes if indeg[n] > 0)
    print(f"package slices: {len(nodes)}; cross-package edges (WP-30 excluded): {len(edges)}; "
          f"cycles: {'none' if not cyc else cyc}")
    wp31_in = sorted({u for u, v in edges if v[0] == "WP-31" and u[0] != "WP-31"})
    print(f"slices that depend on WP-31: {wp31_in or 'none'}")
    return 1 if cyc else 0


if __name__ == "__main__":
    sys.exit(main())
