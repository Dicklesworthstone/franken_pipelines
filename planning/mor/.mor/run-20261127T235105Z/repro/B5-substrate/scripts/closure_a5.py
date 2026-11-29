#!/usr/bin/env python3
"""Independent normal-dependency closure walker (auditor-A5).

Reads Cargo.toml files from a git commit via `git show <rev>:<path>` so the
working tree is never touched. Follows normal [dependencies] and every
[target.*.dependencies] table (dev- and build-dependencies ignored), honours
default features and the features requested by dependents, and expands
optional deps that are switched on by enabled features.

usage: python3 -I closure_a5.py <repo> <rev> <crate_rel_dir> [<crate_rel_dir>...]
"""
import os, posixpath, subprocess, sys, tomllib

repo, rev = sys.argv[1], sys.argv[2]
cache = {}

def manifest(reldir):
    reldir = posixpath.normpath(reldir)
    if reldir in cache:
        return cache[reldir]
    p = subprocess.run(["git", "-C", repo, "show", f"{rev}:{reldir}/Cargo.toml"],
                       capture_output=True, text=True)
    cache[reldir] = tomllib.loads(p.stdout) if p.returncode == 0 else None
    return cache[reldir]

ws = manifest(".") or {}
wsdeps = ws.get("workspace", {}).get("dependencies", {})

def dep_tables(m):
    yield m.get("dependencies", {})
    for _t, tv in m.get("target", {}).items():
        yield tv.get("dependencies", {})

def norm(name, spec):
    if isinstance(spec, str):
        spec = {"version": spec}
    spec = dict(spec)
    if spec.get("workspace"):
        base = wsdeps.get(name, {})
        if isinstance(base, str):
            base = {"version": base}
        base = dict(base)
        feats = list(base.get("features", [])) + list(spec.get("features", []))
        base.update({k: v for k, v in spec.items() if k not in ("workspace", "features")})
        base["features"] = feats
        base["_from_ws"] = True
        spec = base
    return spec

def walk(root):
    nodes = {}          # reldir -> set(features)
    external = set()    # (from, depname, kind, where)
    stack = [(posixpath.normpath(root), None)]
    enabled = {}
    while stack:
        reldir, req = stack.pop()
        m = manifest(reldir)
        if m is None:
            external.add((reldir, "UNREADABLE", "", ""))
            continue
        feats = enabled.setdefault(reldir, set())
        before = set(feats)
        if req is None or req.get("default", True):
            feats.add("default")
        for f in (req or {}).get("features", []):
            feats.add(f)
        # expand features
        fdef = m.get("features", {})
        changed = True
        on_deps = set()
        while changed:
            changed = False
            for f in list(feats):
                for item in fdef.get(f, []):
                    if item.startswith("dep:"):
                        if item[4:] not in on_deps:
                            on_deps.add(item[4:]); changed = True
                    elif "/" in item:
                        d = item.split("/")[0].rstrip("?")
                        if d not in on_deps:
                            on_deps.add(d); changed = True
                    else:
                        if item not in feats:
                            feats.add(item); changed = True
                        on_deps.add(item)
        if reldir in nodes and feats == before:
            continue
        nodes[reldir] = feats
        for tbl in dep_tables(m):
            for name, spec in tbl.items():
                s = norm(name, spec)
                if s.get("optional") and name not in on_deps:
                    continue
                if "path" in s:
                    base = "." if s.get("_from_ws") else reldir
                    tgt = posixpath.normpath(posixpath.join(base, s["path"]))
                    if tgt.startswith(".."):
                        external.add((reldir, name, "path-outside-repo", s["path"]))
                        continue
                    # features requested for dep incl. "x/feat" from enabled features
                    rf = list(s.get("features", []))
                    for f in feats:
                        for item in fdef.get(f, []):
                            if "/" in item and item.split("/")[0].rstrip("?") == name:
                                rf.append(item.split("/", 1)[1])
                    stack.append((tgt, {"default": s.get("default-features", True), "features": rf}))
                elif "git" in s:
                    external.add((reldir, name, "git", s["git"]))
                else:
                    external.add((reldir, name, "registry", s.get("version", "?")))
    return nodes, external

for root in sys.argv[3:]:
    nodes, ext = walk(root)
    names = sorted((manifest(d) or {}).get("package", {}).get("name", d) for d in nodes)
    print(f"ROOT {root}: {len(nodes)} nodes")
    print("  nodes:", ", ".join(names))
    print("  external:", sorted(ext) if ext else "NONE")
