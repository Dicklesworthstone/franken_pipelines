#!/usr/bin/env python3
"""Summarise downloaded crates.io sparse-index files (untrusted data; read only).
usage: python3 -I index_a5.py <downloads_dir>
"""
import json, os, sys

d = sys.argv[1]

def load(name):
    rows = []
    with open(os.path.join(d, f"idx_{name}.jsonl")) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                rows.append(json.loads(line))
            except json.JSONDecodeError:
                return None
    return rows

def newest(rows):
    live = [r for r in rows if not r.get("yanked")]
    return live[-1] if live else rows[-1]

for name in ["fsqlite", "ftui-runtime", "ftui", "fnx-runtime", "fnx-classes", "fsci-conformance",
             "fsci-integrate", "fsci-linalg", "franken-kernel", "fpipe", "fpl"]:
    rows = load(name)
    if not rows:
        print(name, "UNPARSEABLE/404")
        continue
    vers = [r["vers"] for r in rows]
    n = newest(rows)
    asd = [x for x in n.get("deps", []) if x["name"] == "asupersync" or x.get("package") == "asupersync"]
    print(f"{name}: versions={len(vers)} newest_nonyanked={n['vers']} last={vers[-1]} yanked_last={rows[-1].get('yanked')}")
    for x in asd:
        print(f"   asupersync req={x['req']} optional={x['optional']} kind={x.get('kind')} default_features={x['default_features']}")
    if name in ("fsqlite",):
        for r in rows:
            if r["vers"] in ("0.5.0", "0.5.1", "0.4.0"):
                a = [x["req"] for x in r["deps"] if x["name"] == "asupersync"]
                print(f"   {r['vers']}: asupersync {a} yanked={r.get('yanked')}")
    if name == "fpipe":
        print("   all versions:", vers)

rows = load("asupersync")
print("asupersync versions with 0.7:", [r["vers"] for r in rows if r["vers"].startswith("0.7")],
      "0.6:", [r["vers"] for r in rows if r["vers"].startswith("0.6")])
for r in rows:
    if r["vers"] == "0.7.0":
        print("   0.7.0 cksum", r["cksum"], "links", r.get("links"))

for fn in ("search_fpipe.json", "crate_fpipe.json"):
    with open(os.path.join(d, fn)) as f:
        j = json.load(f)
    if "crates" in j:
        print(fn, "meta", j.get("meta"), [(c["name"], c["max_version"], c["updated_at"], c["description"]) for c in j["crates"]])
    if "crate" in j:
        c = j["crate"]
        print(fn, c["name"], c["max_version"], c["updated_at"], c["created_at"], repr(c["description"]))
