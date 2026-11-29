#!/usr/bin/env python3
"""Commit-count churn measurements from full `git log` (no --since pruning).

usage: python3 -I churn_a5.py <repo> <rev> [paths...]
Prints ISO-week histogram (author and committer date, local offset as stored),
per-day counts for 2026-10-20..2026-11-27, and 7/14-day windows ending 2026-11-27.
"""
import subprocess, sys, datetime as dt, collections

repo, rev = sys.argv[1], sys.argv[2]
paths = sys.argv[3:]
cmd = ["git", "-C", repo, "log", "--format=%H %aI %cI", rev]
if paths:
    cmd += ["--"] + paths
out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout.split("\n")
rows = []
for l in out:
    if not l.strip():
        continue
    h, a, c = l.split()
    rows.append((h, dt.datetime.fromisoformat(a), dt.datetime.fromisoformat(c)))
print(f"repo={repo} rev={rev} paths={paths or 'ALL'} total={len(rows)}")

def local_date(t):  # date in the commit's own stored offset
    return t.date()

for label, idx in (("author", 1), ("committer", 2)):
    wk = collections.Counter()
    day = collections.Counter()
    for r in rows:
        d = local_date(r[idx])
        y, w, _ = d.isocalendar()
        wk[(y, w)] += 1
        day[d] += 1
    print(f"-- {label} date, ISO weeks 2026-W41..W48:")
    print("   " + ", ".join(f"W{w}:{wk[(2026, w)]}" for w in range(41, 49)))
    def win(start, end):
        return sum(v for k, v in day.items() if start <= k <= end)
    D = dt.date
    print(f"   7d 11-21..11-27: {win(D(2026,11,21), D(2026,11,27))} | 8d 11-20..11-27: {win(D(2026,11,20), D(2026,11,27))}"
          f" | 14d 11-14..11-27: {win(D(2026,11,14), D(2026,11,27))} | since 10-28..11-27: {win(D(2026,10,28), D(2026,11,27))}"
          f" | since 11-13..11-27: {win(D(2026,11,13), D(2026,11,27))} | 11-28: {win(D(2026,11,28), D(2026,11,28))}")
    if "--daily" in sys.argv or not paths:
        s = D(2026, 10, 20)
        line = []
        while s <= D(2026, 11, 27):
            line.append(f"{s.month:02d}-{s.day:02d}:{day[s]}")
            s += dt.timedelta(days=1)
        print("   daily: " + " ".join(line))
