#!/usr/bin/env python3
"""Check declared normal/build dependency paths, including target cfg tables.

Missing physical owners produce NOT-RUN, never an empty-graph PASS. This static
manifest check is not GATE-CORE-14's authority/physics replay.
"""
import json
from pathlib import Path
import sys
import tomllib

OWNERS = ("fpline-hydro", "fpline-prover", "fpline-gym-shadow")


def dependency_rows(document):
    for key in ("dependencies", "build-dependencies"):
        yield from document.get(key, {}).items()
    for target in document.get("target", {}).values():
        for key in ("dependencies", "build-dependencies"):
            yield from target.get(key, {}).items()


def inspect(root):
    workspace = tomllib.loads((root / "Cargo.toml").read_text())
    inherited = workspace.get("workspace", {}).get("dependencies", {})
    graph = {}
    for manifest in sorted((root / "crates").glob("*/Cargo.toml")):
        document = tomllib.loads(manifest.read_text())
        name = document["package"]["name"]
        if name in graph:
            raise ValueError(f"duplicate crate identity: {name}")
        targets = set()
        for alias, raw in dependency_rows(document):
            row = raw if isinstance(raw, dict) else {}
            if row.get("workspace"):
                base = inherited[alias]
                row = {**(base if isinstance(base, dict) else {}), **row}
            targets.add(row.get("package", alias))
        graph[name] = targets
    violations = []
    for owner in OWNERS:
        pending = [(owner, [owner])]
        visited = set()
        while pending:
            name, path = pending.pop()
            if name == "fpline-authz":
                violations.append(path)
                break
            if name in visited:
                continue
            visited.add(name)
            for dependency in sorted(graph.get(name, ())):
                pending.append((dependency, path + [dependency]))
    missing = [name for name in OWNERS if name not in graph]
    status = "FAIL" if violations else "NOT-RUN" if missing else "PASS"
    return {"status": status, "missing": missing, "violations": violations}


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[3]
    result = inspect(root)
    print(json.dumps(result, sort_keys=True, separators=(",", ":")))
    sys.exit(1 if result["status"] == "FAIL" else 2 if result["status"] == "NOT-RUN" else 0)
