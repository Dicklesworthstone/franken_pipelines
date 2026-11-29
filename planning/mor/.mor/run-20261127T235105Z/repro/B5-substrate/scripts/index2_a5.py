#!/usr/bin/env python3
"""For each downloaded index file, print newest version and any asupersync/fsqlite dep (read-only)."""
import json, os, sys
d = sys.argv[1]
for fn in sorted(os.listdir(d)):
    if not fn.startswith("idx_"):
        continue
    rows = []
    for line in open(os.path.join(d, fn)):
        line = line.strip()
        if line:
            try:
                rows.append(json.loads(line))
            except json.JSONDecodeError:
                pass
    if not rows:
        print(fn[4:-6], "NO-ROWS"); continue
    n = [r for r in rows if not r.get("yanked")][-1]
    hits = [(x["name"], x["req"], "opt" if x["optional"] else "req", x.get("kind")) for x in n["deps"]
            if x["name"] in ("asupersync", "fsqlite", "franken-kernel") or x.get("package") in ("asupersync",)]
    print(f'{fn[4:-6]} {n["vers"]} {n.get("pubtime")} {hits if hits else "-"}')
