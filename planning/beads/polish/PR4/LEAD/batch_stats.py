#!/usr/bin/env python3
"""Per-batch change measures for PR4 (read-only): pre-pr4 snapshot -> pr4 snapshot (the batch round, before the lead).

Usage (project root):  python3 planning/beads/polish/PR4/LEAD/batch_stats.py
Text change per bead uses beads_diff.py's measure (word-token difflib over description, acceptance, notes, design).
Batch membership comes from planning/beads/batches/Bnn.md; a bead created in the round is counted in its batch.
"""
import difflib
import json
import os
import re
import statistics

ROOT = os.getcwd()
SNAP = os.path.join(ROOT, 'planning', 'beads', 'snapshots')


def load(tag):
    return {x['external_ref']: x for x in (json.loads(l) for l in open(os.path.join(SNAP, 'issues-%s.jsonl' % tag),
                                                                     encoding='utf-8') if l.strip())}


def text(x):
    return ' '.join((x.get(k) or '') for k in ('description', 'acceptance_criteria', 'notes', 'design')).split()


def edges(d):
    ref = {x['id']: k for k, x in d.items()}
    return {(k, ref[e['depends_on_id']]) for k, x in d.items() for e in (x.get('dependencies') or [])}


a, b = load('pre-pr4'), load('pr4')
ea, eb = edges(a), edges(b)
out = {}
for i in range(1, 11):
    name = 'B%02d' % i
    members = re.findall(r'^\| (BD-\d{3}) \|', open(os.path.join(ROOT, 'planning', 'beads', 'batches', name + '.md'),
                                                     encoding='utf-8').read(), re.M)
    created = [l for l in open(os.path.join(ROOT, 'planning', 'beads', 'polish', 'PR4', name + '-created.jsonl'),
                               encoding='utf-8') if l.strip()]
    created = [json.loads(l)['plan'] for l in created]
    members = sorted(set(members) | set(created))
    ratios, fields = {}, {}
    for p in members:
        if p in a and p in b:
            ta, tb = text(a[p]), text(b[p])
            ratios[p] = 0.0 if ta == tb else 1 - difflib.SequenceMatcher(None, ta, tb, autojunk=False).ratio()
            fields[p] = [f for f in ('title', 'priority', 'labels', 'status', 'issue_type') if a[p].get(f) != b[p].get(f)]
    changed = {p: round(r, 4) for p, r in ratios.items() if r > 0}
    out[name] = {
        'members_existing': len(ratios), 'created': created,
        'changed': len(changed), 'median_change_all': round(statistics.median(ratios.values()), 4),
        'median_change_of_changed': round(statistics.median(changed.values()), 4) if changed else 0,
        'max_change': max(changed.items(), key=lambda kv: kv[1]) if changed else None,
        'over_10pct': sorted(p for p, r in changed.items() if r > 0.10),
        'field_changes': {p: f for p, f in fields.items() if f},
        'edges_added': sorted('%s->%s' % e for e in eb - ea if e[0] in members),
        'edges_removed': sorted('%s->%s' % e for e in ea - eb if e[0] in members),
        'changed_beads': changed,
    }
print(json.dumps(out, indent=1))
# An edge is counted under the batch that holds its dependent (child) bead.
