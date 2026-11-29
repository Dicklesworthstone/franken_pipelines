#!/usr/bin/env python3
"""Split the imported beads into enrichment batches aligned with §57 work-package groups.

Usage: python3 planning/tools/beads_batches.py [n_batches=10]
Reads planning/beads/BD_TO_BR.json and the §57 table (via beads_import.parse); writes
planning/beads/batches/B01.md .. Bnn.md (refuses to overwrite). Batches follow §57 order and cut at
work-package group boundaries closest to equal size.
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import beads_import as bi

n = int(sys.argv[1]) if len(sys.argv) > 1 else 10
beads, problems = bi.parse()
m = json.load(open(bi.MAP))
order = list(beads)  # §57 order (dict insertion order)
target = len(order) / n
groups = []
for bid in order:
    g = beads[bid]['ms'] + ' · ' + beads[bid]['group']
    if not groups or groups[-1][0] != g:
        groups.append([g, []])
    groups[-1][1].append(bid)
batches, cur = [], []
for g, ids in groups:
    if cur and len(cur) + len(ids) / 2 > target and len(batches) < n - 1:
        batches.append(cur)
        cur = []
    cur.extend(ids)
batches.append(cur)
out = os.path.join(bi.OUTDIR, 'batches')
os.makedirs(out, exist_ok=True)
for i, ids in enumerate(batches, 1):
    name = 'B%02d' % i
    rows = ['# Enrichment batch %s (%d beads)' % (name, len(ids)), '',
            'Brief: `planning/beads/ENRICH_BRIEF.md`. Body files go in `planning/beads/enrich/%s/`; proposals in '
            '`planning/beads/enrich/%s-proposals.md`.' % (name, name), '',
            '| Plan id | br id | Type | Milestone | Lane | WP group |', '|---|---|---|---|---|---|']
    for bid in ids:
        x = beads[bid]
        rows.append('| %s | %s | %s | %s | %s | %s |' % (bid, m[bid], x['type'], x['ms'], x['lane'], x['group']))
    with open(os.path.join(out, name + '.md'), 'x') as fh:
        fh.write('\n'.join(rows) + '\n')
    print(name, len(ids), ids[0], '..', ids[-1])
