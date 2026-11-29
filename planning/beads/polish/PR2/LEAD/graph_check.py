#!/usr/bin/env python3
"""Read the live Beads export and check §57.6 using prerequisite closures."""
import json
from collections import Counter
from functools import lru_cache
from pathlib import Path
import re
import sys


def load(path):
    issues = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    reference = {issue["id"]: issue["external_ref"] for issue in issues}
    assert len(set(reference.values())) == len(issues), "duplicate plan IDs"
    by_plan = {issue["external_ref"]: issue for issue in issues}
    edges = {pid: {
        reference[dep["depends_on_id"]]
        for dep in issue.get("dependencies", [])
        if dep.get("type", "blocks") in {"blocks", "parent-child"}
    } for pid, issue in by_plan.items()}
    return by_plan, edges


def reachable(edges, seeds, skip=None):
    found = set()
    pending = list(seeds)
    while pending:
        node = pending.pop()
        if node != skip and node not in found:
            found.add(node)
            pending.extend(edges[node])
    return found


def package_slices(edges, labels):
    """Project cross-package edges onto milestone slices, excluding WP-30."""
    at = {}
    for bead, tags in labels.items():
        package, = (tag for tag in tags if re.fullmatch(r"wp-\d{2}", tag))
        milestone, = (tag for tag in tags if re.fullmatch(r"m[0-6]", tag))
        at[bead] = (package, milestone)
    projected = {}
    for bead, upstream in edges.items():
        own = at[bead]
        for dep in upstream:
            target = at[dep]
            if own[0] != target[0] and "wp-30" not in (own[0], target[0]):
                projected.setdefault(own, set()).add(target)
                projected.setdefault(target, set())
    remaining = set(projected)
    components = []
    while remaining:
        node = min(remaining)
        component = {p for p in reachable(projected, [node])
                     if node in reachable(projected, [p])}
        if len(component) > 1:
            components.append(["/".join(p).upper() for p in sorted(component)])
        remaining.difference_update(component)
    return {"slices": len(projected), "edges": sum(map(len, projected.values())),
            "cyclic_components": components, "depends_on_wp31": sorted(
                "/".join(p).upper() for p, deps in projected.items()
                if any(d[0] == "wp-31" for d in deps))}


def main():
    path = Path(".beads/issues.jsonl")
    by_plan, edges = load(path)
    labels = {pid: set(issue["labels"]) for pid, issue in by_plan.items()}
    assert all(any(re.fullmatch(r"m[0-6]", t) for t in ts) for ts in labels.values())
    assert all(any(re.fullmatch(r"wp-\d{2}", t) for t in ts) for ts in labels.values())
    order = []
    remaining = set(edges)
    while remaining:
        ready = sorted(node for node in remaining if not edges[node] & remaining)
        if not ready:
            raise SystemExit(f"Cycle holds {len(remaining)} beads: {sorted(remaining)}")
        order.extend(ready)
        remaining.difference_update(ready)

    @lru_cache(None)
    def chain_to(node):
        preceding = max((chain_to(p) for p in sorted(edges[node])), key=len, default=())
        return (*preceding, node)

    longest = max((chain_to(node) for node in order), key=len)
    users = {p: {n for n, deps in edges.items() if p in deps} for p in edges}
    undirected = {p: edges[p] | users[p] for p in edges}
    articulation = {}
    for p, neighbors in undirected.items():
        if len(neighbors) < 2:
            continue
        remaining = set(neighbors)
        components = []
        while remaining:
            reached = reachable(undirected, [min(remaining)], skip=p)
            components.append(reached)
            remaining.difference_update(reached)
        if len(components) > 1:
            sizes = sorted(components, key=lambda c: (len(c), sorted(c)))
            articulation[p] = {
                "component_sizes": [len(c) for c in sizes],
                "branches": [sorted(c) for c in sizes[:-1]],
                "graph_degree": len(neighbors),
            }

    gates = {}
    errors = []
    for stage, p in enumerate(["BD-107", "BD-184", "BD-204", "BD-215", "BD-223", "BD-226", "BD-231"]):
        gate = f"GATE-DLV-0{stage}"
        assert gate in by_plan[p]["title"], f"{p} no longer identifies {gate}"
        closure = reachable(edges, edges[p])
        early = stage < 3
        wp18 = {b for b in closure if "wp-18" in labels[b]}
        forbidden_ids = {"BD-056", "BD-067", "BD-170"} if early else {"BD-056", "BD-067"}
        forbidden_labels = {"wp-06", "wp-28", "wp-31"}
        if early:
            forbidden_labels |= {"wp-18", "m3", "m4", "m5", "m6"}
        violations = sorted((closure & forbidden_ids) |
                            {b for b in closure if labels[b] & forbidden_labels})
        expected_wp18 = set() if early else {"BD-145", "BD-196", "BD-214"}
        if violations or wp18 != expected_wp18:
            errors.append(gate)
        gates[gate] = {
            "bead": p, "prerequisites": len(closure), "depth_beads": len(chain_to(p)),
            "milestones": dict(sorted(Counter(
                t for b in closure for t in labels[b] if re.fullmatch(r"m[0-6]", t)
            ).items())),
            "wp18": sorted(wp18), "violations": violations,
        }

    ratebase = reachable(edges, edges["BD-240"])
    forbidden = sorted((ratebase & {"BD-090", "BD-142"}) |
                       {b for b in ratebase if labels[b] & {"wp-17", "wp-18", "wp-19"}})
    if forbidden or "BD-090" in reachable(edges, edges["BD-107"]) \
            or "BD-090" not in reachable(edges, edges["BD-184"]):
        errors.append("Ratebase/M0–M1 shadow executor")
    deliveries = {p for p in edges if re.search(r"GATE-DLV-0[0-6]:", by_plan[p]["title"])}
    assert deliveries == {item["bead"] for item in gates.values()}, deliveries

    journal = Path(__file__).with_name("applied.jsonl")
    prior = {p: deps.copy() for p, deps in edges.items()}
    for line in journal.read_text().splitlines():
        row = json.loads(line)
        if "edge_add" in row:
            prior[row["bead"]].remove(row["edge_add"])
        if "edge_remove" in row:
            prior[row["bead"]].add(row["edge_remove"])
    def closure_delta(bead):
        before = reachable(prior, prior[bead])
        after = reachable(edges, edges[bead])
        return {"added": sorted(after - before), "removed": sorted(before - after)}

    filing = reachable(edges, edges["BD-135"])
    m1 = reachable(edges, edges["BD-184"])
    split = {"filing_clock": {p: p in filing for p in ("BD-111", "BD-152", "BD-312", "BD-432")},
             "m1_acceptance": {p: p in m1 for p in ("BD-111", "BD-152", "BD-312", "BD-432", "BD-433")}}
    if split["filing_clock"] != {"BD-111": True, "BD-152": False, "BD-312": True, "BD-432": False} or not all(split["m1_acceptance"].values()):
        errors.append("April filing clock / M1 wall-witness split")
    result = {
        "beads": len(edges), "edges": sum(map(len, edges.values())), "cyclic_nodes": 0,
        "roots": sorted(b for b in edges if not edges[b]),
        "leaves": sorted(b for b in edges if not users[b]),
        "isolated": sorted(b for b in edges if not undirected[b]),
        "task_leaves": sorted(b for b in edges if not users[b] and by_plan[b]["issue_type"] == "task"),
        "articulation": articulation,
        "longest_chain_beads": len(longest), "longest_chain": longest,
        "gate_closures": gates,
        "ratebase_release": {"bead": "BD-240", "prerequisites": len(ratebase), "violations": forbidden},
        "shadow_executor": {p: "BD-090" in reachable(edges, edges[p]) for p in ("BD-107", "BD-184")},
        "closure_deltas_from_part_b": {p: closure_delta(p) for p in sorted(deliveries | {"BD-135", "BD-240"})},
        "watch_clock_split": split,
        "package_slices_before_part_b": package_slices(prior, labels),
        "package_slices_after_part_b": package_slices(edges, labels),
        "failed_firewalls": errors,
    }
    print(json.dumps(result, indent=2))
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
