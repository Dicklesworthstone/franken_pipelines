"""Round-1 sync: acyclicity and graph facts for the Part VIII bead tables (§57).

Stdlib only. Run from the workspace root:

    python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md

What it does:
  * parses every `| BD-nnn | ... |` row between "### 57.3" and "### 57.6" (seven cells: bead, title, type, WP,
    Depends on, acceptance, notes) and assigns its milestone from the enclosing heading;
  * reads the Depends on column as the row edge list and reports unknown or duplicate ids;
  * adds §57.7 rule 9's import edges: every test bead, and every bead whose acceptance or notes say
    "detailed logging", above BD-042 depends on BD-042, and BD-107 depends on BD-042;
  * runs Kahn's algorithm with and without the rule-9 edges and reports beads, edges, cycles, roots,
    the longest chain (in beads) and one longest chain;
  * recomputes the §57.6 firewall closures.

`--exclude BD-nnn[,BD-mmm]` drops beads (and every edge to them) so that an earlier published baseline can be
reproduced from the current file.
"""
import collections
import re
import sys


def parse(path, exclude):
    lines = open(path, encoding="utf-8").read().split("\n")
    start = next(i for i, l in enumerate(lines) if l.startswith("### 57.3"))
    end = next(i for i, l in enumerate(lines) if l.startswith("### 57.6"))
    beads, problems, milestone = {}, [], None
    for l in lines[start:end]:
        if l.startswith("### 57.3"):
            milestone = "M0"
        elif l.startswith("### 57.4"):
            milestone = "M1"
        else:
            m = re.match(r"#### (M[2-6]) ", l)
            if m:
                milestone = m.group(1)
        if not l.startswith("| BD-"):
            continue
        cells = [c.strip() for c in re.split(r"(?<!\\)\|", l)[1:-1]]
        if len(cells) != 7:
            problems.append(f"row {cells[0]} has {len(cells)} cells")
            continue
        bid, title, typ, wp, deps, acc, notes = cells
        if bid in exclude:
            continue
        if bid in beads:
            problems.append(f"duplicate {bid}")
        d = [] if deps in ("—", "-", "") else [x.strip() for x in deps.split(",")]
        beads[bid] = dict(type=typ, wp=wp, deps=d, acc=acc, notes=notes, ms=milestone)
    for b in beads.values():
        b["deps"] = [d for d in b["deps"] if d not in exclude]
    return beads, problems


def add_rule9(beads):
    added = []
    for b in sorted(beads):
        if int(b[3:]) <= 42:
            continue
        x = beads[b]
        logs = "detailed logging" in (x["acc"] + " " + x["notes"]).lower()
        if (x["type"] == "test" or logs) and "BD-042" not in x["deps"]:
            x["deps"].append("BD-042")
            added.append(b)
    if "BD-107" in beads and "BD-042" not in beads["BD-107"]["deps"]:
        beads["BD-107"]["deps"].append("BD-042")
        added.append("BD-107")
    return added


def kahn(beads):
    ids = sorted(beads)
    indeg = {b: 0 for b in ids}
    children = collections.defaultdict(list)
    for b in ids:
        for d in beads[b]["deps"]:
            if d in beads:
                indeg[b] += 1
                children[d].append(b)
    roots = [b for b in ids if indeg[b] == 0]
    queue, order = list(roots), []
    while queue:
        x = queue.pop()
        order.append(x)
        for c in children[x]:
            indeg[c] -= 1
            if indeg[c] == 0:
                queue.append(c)
    cyclic = sorted(set(ids) - set(order))
    depth = {}
    for b in order:
        depth[b] = 1 + max([depth[d] for d in beads[b]["deps"] if d in depth] or [0])
    return roots, order, cyclic, depth, children


def chain(beads, depth):
    b = max(depth, key=lambda k: (depth[k], k))
    out = [b]
    while beads[b]["deps"]:
        b = max((d for d in beads[b]["deps"] if d in depth), key=lambda k: (depth[k], k))
        out.append(b)
    return list(reversed(out))


def closure(beads, b):
    seen, stack = set(), [b]
    while stack:
        for d in beads[stack.pop()]["deps"]:
            if d not in seen:
                seen.add(d)
                stack.append(d)
    return seen


def main():
    path = sys.argv[1]
    exclude = set()
    for a in sys.argv[2:]:
        if a.startswith("--exclude="):
            exclude |= set(a.split("=", 1)[1].split(","))
    beads, problems = parse(path, exclude)
    unknown = [(b, d) for b in sorted(beads) for d in beads[b]["deps"] if d not in beads]
    row_edges = sum(len(x["deps"]) for x in beads.values())
    print(f"file: {path}" + (f"  (excluding {', '.join(sorted(exclude))})" if exclude else ""))
    print(f"parse problems: {problems or 'none'}; unknown dependency ids: {unknown or 'none'}")
    per_ms = collections.OrderedDict()
    for ms in ("M0", "M1", "M2", "M3", "M4", "M5", "M6"):
        c = collections.Counter(x["type"] for x in beads.values() if x["ms"] == ms)
        per_ms[ms] = dict(c, total=sum(c.values()))
    print(f"beads: {len(beads)}; by milestone and type: " +
          "; ".join(f"{m} {v['total']} ({', '.join(f'{k} {n}' for k, n in sorted(v.items()) if k != 'total')})"
                    for m, v in per_ms.items()))
    print(f"test beads: {sum(1 for x in beads.values() if x['type'] == 'test')}")

    roots, order, cyclic, depth, _ = kahn(beads)
    print(f"[row edges only] edges={row_edges}; consumed by Kahn={len(order)}/{len(beads)}; "
          f"cycles={'none' if not cyclic else cyclic}; roots={roots}; longest chain={max(depth.values())} beads")

    added = add_rule9(beads)
    roots, order, cyclic, depth, children = kahn(beads)
    total = sum(len(x["deps"]) for x in beads.values())
    print(f"[with rule 9] import edges added={len(added)}; edges={total}; consumed by Kahn={len(order)}/{len(beads)}; "
          f"cycles={'none' if not cyclic else cyclic}; roots={roots}; longest chain={max(depth.values())} beads; "
          f"BD-107 depth={depth.get('BD-107')}")
    upward = [(b, d) for b in sorted(beads) for d in beads[b]["deps"] if int(d[3:]) > int(b[3:])]
    print(f"edges to a higher id (bead -> dependency): {upward or 'none'}")
    print("one longest chain: " + " -> ".join(chain(beads, depth)))

    wp = {b: x["wp"] for b, x in beads.items()}
    later = {"M3", "M4", "M5", "M6"}
    for acc in ("BD-107", "BD-184", "BD-204"):
        if acc not in beads:
            continue
        c = closure(beads, acc)
        hits = sorted(x for x in c if wp[x] in ("WP-06", "WP-18", "WP-28") or x in ("BD-056", "BD-067", "BD-170"))
        late = sorted(x for x in c if beads[x]["ms"] in later)
        print(f"closure {acc}: {len(c)} beads; WP-06/WP-18/WP-28/BD-056/BD-067/BD-170 hits: {hits or 'none'}; "
              f"M3+ hits: {late or 'none'}")
    for acc in ("BD-215", "BD-223", "BD-226", "BD-231"):
        if acc not in beads:
            continue
        c = closure(beads, acc)
        hits = sorted(x for x in c if wp[x] in ("WP-06", "WP-28") or x in ("BD-056", "BD-067"))
        fa = sorted(x for x in c if wp[x] == "WP-18")
        print(f"closure {acc}: {len(c)} beads; WP-06/WP-28/BD-056/BD-067 hits: {hits or 'none'}; WP-18 beads: {fa}")
    return 1 if (problems or unknown or cyclic) else 0


if __name__ == "__main__":
    sys.exit(main())
