"""Check the full JSONL scheduling graph, including Beads test issues."""

from collections import Counter, deque
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re


def reachable(graph, start, exclude=None):
    seen = set()
    pending = list(start)
    while pending:
        node = pending.pop()
        if node != exclude and node not in seen:
            seen.add(node)
            pending.extend(graph[node] - seen)
    return seen


def betweenness(graph):
    scores = dict.fromkeys(graph, 0.0)
    for start in graph:
        predecessors = {start: []}
        paths = {start: 1}
        distance = {start: 0}
        queue = deque([start])
        order = []
        while queue:
            node = queue.popleft()
            order.append(node)
            for neighbor in sorted(graph[node]):
                if neighbor not in distance:
                    distance[neighbor] = distance[node] + 1
                    paths[neighbor] = 0
                    predecessors[neighbor] = []
                    queue.append(neighbor)
                if distance[neighbor] == distance[node] + 1:
                    paths[neighbor] += paths[node]
                    predecessors[neighbor].append(node)
        credit = dict.fromkeys(order, 0.0)
        for node in reversed(order):
            for parent in predecessors[node]:
                credit[parent] += paths[parent] / paths[node] * (1 + credit[node])
            if node != start:
                scores[node] += credit[node]
    return sorted(scores.items(), key=lambda row: (-row[1], row[0]))[:10]


def main():
    raw = Path(".beads/issues.jsonl").read_bytes()
    rows = {b["id"]: b for line in raw.splitlines() if (b := json.loads(line))}
    ref = {key: bead.get("external_ref") or key for key, bead in rows.items()}
    assert len(set(ref.values())) == len(rows), "Duplicate plan ids"
    by_plan = {ref[key]: bead for key, bead in rows.items()}
    deps = {
        ref[key]: {
            ref[link["depends_on_id"]] for link in bead.get("dependencies", [])
            if link["type"] in {"blocks", "parent-child"}
        }
        for key, bead in rows.items()
    }
    users = {node: set() for node in deps}
    for node, upstream in deps.items():
        for parent in upstream:
            users[parent].add(node)

    remaining = set(deps)
    while remaining:
        ready = {node for node in remaining if not deps[node] & remaining}
        assert ready, f"Cycle in unresolved nodes {sorted(remaining)}"
        remaining -= ready

    @lru_cache(None)
    def chain(node):
        return (*max((chain(parent) for parent in sorted(deps[node])), key=len, default=()), node)

    connection = {node: deps[node] | users[node] for node in deps}
    articulation = sorted(
        node for node, neighbors in connection.items()
        if neighbors and neighbors - reachable(connection, [min(neighbors)], exclude=node)
    )
    tags = {node: set(bead.get("labels", [])) for node, bead in by_plan.items()}
    location = {
        node: (
            next((tag for tag in labels if re.fullmatch(r"wp-\d\d", tag)), None),
            next((tag for tag in labels if re.fullmatch(r"m[0-6]", tag)), None),
        )
        for node, labels in tags.items()
    }
    projection = {}
    for node, upstream in deps.items():
        own = location[node]
        for parent in upstream:
            other = location[parent]
            if own[0] != other[0] and "wp-30" not in {own[0], other[0]}:
                projection.setdefault(own, set()).add(other)
                projection.setdefault(other, set())
    groups = set()
    for item in sorted(projection):
        component = tuple(sorted(p for p in reachable(projection, [item]) if item in reachable(projection, [p])))
        if len(component) > 1:
            groups.add(component)

    deliveries = ("BD-107", "BD-184", "BD-204", "BD-215", "BD-223", "BD-226", "BD-231")
    assert {node for node, bead in by_plan.items() if re.search(r"GATE-DLV-0[0-6]:", bead["title"])} == set(deliveries)
    closures = {}
    for index, node in enumerate(deliveries):
        before = reachable(deps, deps[node])
        forbidden_tags = {"wp-06", "wp-28", "wp-31"}
        forbidden_ids = {"BD-056", "BD-067"}
        if index < 3:
            forbidden_tags |= {"wp-18", "m3", "m4", "m5", "m6"}
            forbidden_ids.add("BD-170")
        violations = (before & forbidden_ids) | {p for p in before if tags[p] & forbidden_tags}
        wp18 = {p for p in before if "wp-18" in tags[p]}
        assert not violations, (node, sorted(violations))
        assert wp18 == (set() if index < 3 else {"BD-145", "BD-196", "BD-214"}), (node, sorted(wp18))
        closures[node] = {"size": len(before), "depth": len(chain(node)), "wp18": sorted(wp18)}
    start = Path("planning/beads/snapshots/issues-pre-pr7.jsonl")
    before = {x["id"]: x for line in start.read_text().splitlines() if (x := json.loads(line))}
    old_deps = {
        (x["external_ref"], before[d["depends_on_id"]]["external_ref"])
        for x in before.values() for d in x.get("dependencies", [])
        if d["type"] in {"blocks", "parent-child"}
    }
    live_deps = {(node, upstream) for node, parents in deps.items() for upstream in parents}
    added = live_deps - old_deps
    removed = old_deps - live_deps
    pre_graph = {node: {parent for parent in parents if (node, parent) not in added}
                 for node, parents in deps.items()}
    for node, parent in removed:
        pre_graph[node].add(parent)
    reconciled = deliveries + ("BD-135", "BD-232", "BD-240")
    for node in reconciled:
        assert reachable(deps, deps[node]) == reachable(pre_graph, pre_graph[node]), node
    assert added == {("BD-421", "BD-047"), ("BD-183", "BD-105")} and not removed
    for child, parent in added:
        assert parent in by_plan[child]["description"] and by_plan[parent]["id"] in by_plan[child]["description"]
        assert child in by_plan[parent]["description"] and by_plan[child]["id"] in by_plan[parent]["description"]

    ratebase = reachable(deps, deps["BD-240"])
    assert not {p for p in ratebase if tags[p] & {"wp-17", "wp-18", "wp-19"}}
    assert "BD-090" not in reachable(deps, deps["BD-107"])
    assert "BD-090" in reachable(deps, deps["BD-184"])
    clock = reachable(deps, deps["BD-135"])
    assert {"BD-111", "BD-312"} <= clock and not clock & {"BD-152", "BD-432"}
    m1 = reachable(deps, deps["BD-184"])
    assert {"BD-152", "BD-432", "BD-141"} <= m1 and "BD-141" not in deps["BD-184"]
    assert "BD-183" in deps["BD-184"] and "BD-564" in deps["BD-183"] and "BD-141" in deps["BD-564"]

    by_priority = Counter(f'{location[p][1]}/P{bead["priority"]}' for p, bead in by_plan.items())
    print(json.dumps({
        "sha256": sha256(raw).hexdigest(), "beads": len(deps), "cycles": 0,
        "blocking_edges": sum(map(len, deps.values())),
        "roots": sorted(p for p in deps if not deps[p]),
        "unconsumed_tasks": sorted(p for p in deps if not users[p] and by_plan[p]["issue_type"] == "task"),
        "new_tracker_ids": sorted(rows.keys() - before.keys()),
        "edges_added": sorted(added),
        "edges_removed": sorted(removed),
        "closure_sets_unchanged": reconciled,
        "bundle_closure_prerequisites_before": len(reachable(pre_graph, pre_graph["BD-243"])),
        "bundle_closure_prerequisites_after": len(reachable(deps, deps["BD-243"])),
        "leaves": sorted(p for p in deps if not users[p]),
        "isolated": sorted(p for p in deps if not connection[p]),
        "articulation": articulation, "bottlenecks": betweenness(deps),
        "longest_chain": max((chain(p) for p in sorted(deps)), key=len),
        "delivery_closures": closures, "ratebase_closure": len(ratebase),
        "priority_by_milestone": dict(sorted(by_priority.items())),
        "priority_inversions": sorted(
            [node, parent] for node, upstream in deps.items() for parent in upstream
            if by_plan[node]["priority"] < by_plan[parent]["priority"]
        ),
        "projection_slices": len(projection), "projection_edges": sum(map(len, projection.values())),
        "projection_groups": sorted(groups),
    }, indent=2))


if __name__ == "__main__":
    main()
