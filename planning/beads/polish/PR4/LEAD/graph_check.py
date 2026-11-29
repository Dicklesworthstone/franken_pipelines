#!/usr/bin/env python3
"""PR4 lead graph-health and §57.6 firewall check over a Beads JSONL export (read-only).

Usage (project root):  python3 planning/beads/polish/PR4/LEAD/graph_check.py [EXPORT]
EXPORT defaults to .beads/issues.jsonl; pass planning/beads/snapshots/issues-pr4.jsonl for the pre-lead cut.
Edges are the prerequisite edges of type blocks or parent-child. Closures exclude the delivery bead itself.
Exit status 1 if any firewall check fails or the graph has a cycle.

Firewalls checked (plan §57.6, §55.10; lead brief work item 3; copied from PR3 with the PR3-only BD-564 field replaced):
  F1  the closures of BD-107, BD-184 and BD-204 hold no WP-06, WP-18 or WP-28 bead, none of BD-056, BD-067 and
      BD-170, and no bead labelled M3 or later;
  F2  no WP-31 bead lies in any GATE-DLV closure (BD-107, BD-184, BD-204, BD-215, BD-223, BD-226, BD-231);
  F3  (carried from PR2) M3-M6 closures hold no WP-06/WP-28 bead nor BD-056/BD-067, and their WP-18 members are
      exactly BD-145, BD-196 and BD-214;
  F4  (carried from PR2) the BD-240 Ratebase release closure holds no WP-17/18/19 bead nor BD-090/BD-142;
      BD-090 is outside BD-107's closure and inside BD-184's.
"""
import json
import re
import sys
from collections import Counter
from functools import lru_cache
from pathlib import Path

DLV = ["BD-107", "BD-184", "BD-204", "BD-215", "BD-223", "BD-226", "BD-231"]


def load(path):
    issues = [json.loads(line) for line in Path(path).read_text(encoding="utf-8").splitlines() if line.strip()]
    ref = {x["id"]: x["external_ref"] for x in issues}
    assert len(set(ref.values())) == len(issues), "duplicate plan ids"
    by_plan = {x["external_ref"]: x for x in issues}
    edges = {p: {ref[d["depends_on_id"]] for d in (x.get("dependencies") or [])
                 if d.get("type", "blocks") in ("blocks", "parent-child")} for p, x in by_plan.items()}
    return by_plan, edges


def reachable(edges, seeds, skip=None):
    found, pending = set(), list(seeds)
    while pending:
        n = pending.pop()
        if n != skip and n not in found:
            found.add(n)
            pending.extend(edges[n])
    return found


def ms_index(tags):
    m = [int(t[1]) for t in tags if re.fullmatch(r"m[0-6]", t)]
    return m[0] if m else None


def package_slices(edges, labels):
    at = {}
    for b, tags in labels.items():
        wp = next(t for t in tags if re.fullmatch(r"wp-\d{2}", t))
        m = next(t for t in tags if re.fullmatch(r"m[0-6]", t))
        at[b] = (wp, m)
    proj = {}
    for b, ups in edges.items():
        own = at[b]
        for d in ups:
            tgt = at[d]
            if own[0] != tgt[0] and "wp-30" not in (own[0], tgt[0]):
                proj.setdefault(own, set()).add(tgt)
                proj.setdefault(tgt, set())
    remaining, comps = set(proj), []
    while remaining:
        n = min(remaining)
        comp = {p for p in reachable(proj, [n]) if n in reachable(proj, [p])}
        if len(comp) > 1:
            comps.append(["/".join(p).upper() for p in sorted(comp, key=lambda s: (s[1], s[0]))])
        remaining -= comp
    return {"slices": len(proj), "edges": sum(map(len, proj.values())), "coordination_groups": comps,
            "slices_depending_on_wp31": sorted("/".join(p).upper() for p, ds in proj.items()
                                               if any(d[0] == "wp-31" for d in ds))}


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else ".beads/issues.jsonl"
    by_plan, edges = load(path)
    labels = {p: set(x.get("labels") or []) for p, x in by_plan.items()}
    order, remaining = [], set(edges)
    while remaining:
        ready = sorted(n for n in remaining if not edges[n] & remaining)
        if not ready:
            print(json.dumps({"cycle_nodes": sorted(remaining)}))
            return 1
        order.extend(ready)
        remaining -= set(ready)

    @lru_cache(None)
    def chain_to(n):
        pre = max((chain_to(p) for p in sorted(edges[n])), key=len, default=())
        return (*pre, n)

    longest = max((chain_to(n) for n in order), key=len)
    users = {p: {n for n, ds in edges.items() if p in ds} for p in edges}
    undirected = {p: edges[p] | users[p] for p in edges}
    articulation = {}
    for p, nb in undirected.items():
        if len(nb) < 2:
            continue
        rem, comps = set(nb), []
        while rem:
            r = reachable(undirected, [min(rem)], skip=p)
            comps.append(r)
            rem -= r
        if len(comps) > 1:
            comps.sort(key=lambda c: (len(c), sorted(c)))
            articulation[p] = {"component_sizes": [len(c) for c in comps],
                               "cut_off": [sorted(c) for c in comps[:-1]]}

    errors, gates = [], {}
    for stage, p in enumerate(DLV):
        gate = "GATE-DLV-0%d" % stage
        assert gate in by_plan[p]["title"], "%s no longer names %s" % (p, gate)
        clo = reachable(edges, edges[p])
        early = stage < 3
        wp31 = sorted(b for b in clo if "wp-31" in labels[b])
        if wp31:
            errors.append("F2 %s holds WP-31 %s" % (gate, wp31))
        wp18 = sorted(b for b in clo if "wp-18" in labels[b])
        if early:
            bad = sorted((clo & {"BD-056", "BD-067", "BD-170"})
                         | {b for b in clo if labels[b] & {"wp-06", "wp-18", "wp-28"}}
                         | {b for b in clo if (ms_index(labels[b]) or 0) >= 3})
            if bad:
                errors.append("F1 %s holds %s" % (gate, bad))
        else:
            bad = sorted((clo & {"BD-056", "BD-067"}) | {b for b in clo if labels[b] & {"wp-06", "wp-28"}})
            if bad or wp18 != ["BD-145", "BD-196", "BD-214"]:
                errors.append("F3 %s holds %s, WP-18 %s" % (gate, bad, wp18))
        gates[gate] = {"bead": p, "prerequisites": len(clo), "depth_beads": len(chain_to(p)),
                       "milestones": dict(sorted(Counter("m%d" % ms_index(labels[b]) for b in clo).items())),
                       "wp18": wp18, "wp31": wp31, "violations": bad,
                       "holds_BD-097": "BD-097" in clo, "holds_BD-288": "BD-288" in clo}
    rb = reachable(edges, edges["BD-240"])
    rb_bad = sorted((rb & {"BD-090", "BD-142"}) | {b for b in rb if labels[b] & {"wp-17", "wp-18", "wp-19"}})
    if rb_bad or "BD-090" in reachable(edges, edges["BD-107"]) or "BD-090" not in reachable(edges, edges["BD-184"]):
        errors.append("F4 Ratebase/BD-090 %s" % rb_bad)
    deliveries = {p for p in edges if re.search(r"GATE-DLV-0[0-6]:", by_plan[p]["title"])}
    assert deliveries == set(DLV), deliveries
    prio = Counter((ms_index(labels[p]), by_plan[p]["priority"]) for p in edges)
    inversions = sorted((p, by_plan[p]["priority"], d, by_plan[d]["priority"]) for p in edges for d in edges[p]
                        if by_plan[d]["priority"] > by_plan[p]["priority"])
    result = {
        "export": path, "beads": len(edges), "edges": sum(map(len, edges.values())), "cyclic_nodes": 0,
        "roots": sorted(b for b in edges if not edges[b]),
        "leaves": sorted(b for b in edges if not users[b]),
        "isolated": sorted(b for b in edges if not undirected[b]),
        "task_leaves": sorted(b for b in edges if not users[b] and by_plan[b]["issue_type"] == "task"),
        "articulation": articulation,
        "longest_chain_beads": len(longest), "longest_chain": list(longest),
        "gate_closures": gates,
        "ratebase_release": {"bead": "BD-240", "prerequisites": len(rb), "violations": rb_bad},
        "priority_by_milestone": {"m%s/P%s" % k: v for k, v in sorted(prio.items())},
        "priority_inversions": inversions,
        "package_slices": package_slices(edges, labels),
        "failed_firewalls": errors,
    }
    print(json.dumps(result, indent=1))
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
