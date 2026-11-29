#!/usr/bin/env python3
"""Import the plan's §57 bead table into br, preserving the dependency graph.

Usage (from the project root, after `br init --prefix fpl`):
  python3 planning/tools/beads_import.py --dry-run     # parse, check, print counts
  python3 planning/tools/beads_import.py               # create beads + edges via the br CLI

Reads  planning/draft/P8_delivery_milestones_beads.md §57.3–§57.5 (rows `| BD-nnn | title | type | WP | deps | acceptance | notes |`).
Writes planning/beads/BD_TO_BR.json (plan id -> br id) and planning/beads/import_log.jsonl. Refuses to run twice.
Edges: every written dependency, plus the rule-9 logging edges to BD-042 that §57.6 counts (same rule as
planning/review/R1-sync-sims/dag_check.py). Beads are created in topological order so every edge target exists.
"""
import json, os, re, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
P8 = os.path.join(ROOT, 'planning', 'draft', 'P8_delivery_milestones_beads.md')
OUTDIR = os.path.join(ROOT, 'planning', 'beads')
MAP = os.path.join(OUTDIR, 'BD_TO_BR.json')
LOG = os.path.join(OUTDIR, 'import_log.jsonl')
PRIO = {'M0': 0, 'M1': 1, 'M2': 2, 'M3': 2, 'M4': 3, 'M5': 3, 'M6': 3}


def parse():
    lines = open(P8, encoding='utf-8').read().split('\n')
    start = next(i for i, l in enumerate(lines) if l.startswith('### 57.3'))
    end = next(i for i, l in enumerate(lines) if l.startswith('### 57.6'))
    beads, problems, ms, group, lane = {}, [], None, '', 'base'
    for l in lines[start:end]:
        if l.startswith('### 57.3'):
            ms = 'M0'
        elif l.startswith('### 57.4'):
            ms = 'M1'
        if l.startswith('#### '):
            group = l[5:].strip()
            m = re.match(r'(M[2-6]) ', group)
            if m:
                ms = m.group(1)
            lane = 'frontier' if 'frontier' in group.lower() else 'program' if 'program lane' in group.lower() else 'base'
            if lane == 'frontier':
                ms = 'M6'
            continue
        if not l.startswith('| BD-'):
            continue
        cells = [c.strip() for c in re.split(r'(?<!\\)\|', l)[1:-1]]
        if len(cells) != 7:
            problems.append('row %s has %d cells' % (cells[0], len(cells)))
            continue
        bid, title, typ, wp, deps, acc, notes = cells
        if bid in beads:
            problems.append('duplicate ' + bid)
        d = [] if deps in ('—', '-', '') else [x.strip() for x in deps.split(',')]
        beads[bid] = dict(id=bid, title=title, type=typ, wp=wp, deps=d, acc=acc, notes=notes, ms=ms, group=group,
                          lane=lane, rule9=False)
    for b in beads.values():
        unknown = [d for d in b['deps'] if d not in beads]
        if unknown:
            problems.append('%s depends on unknown %s' % (b['id'], unknown))
    # rule 9 (same predicate as dag_check.add_rule9)
    for bid in sorted(beads):
        if int(bid[3:]) <= 42:
            continue
        x = beads[bid]
        logs = 'detailed logging' in (x['acc'] + ' ' + x['notes']).lower()
        if (x['type'] == 'test' or logs) and 'BD-042' not in x['deps']:
            x['deps'].append('BD-042')
            x['rule9'] = True
    if 'BD-107' in beads and 'BD-042' not in beads['BD-107']['deps']:
        beads['BD-107']['deps'].append('BD-042')
        beads['BD-107']['rule9'] = True
    return beads, problems


def topo(beads):
    indeg = {b: len(set(x['deps'])) for b, x in beads.items()}
    users = {b: [] for b in beads}
    for b, x in beads.items():
        for d in set(x['deps']):
            users[d].append(b)
    ready = sorted(b for b, n in indeg.items() if n == 0)
    order = []
    while ready:
        b = ready.pop(0)
        order.append(b)
        for u in sorted(users[b]):
            indeg[u] -= 1
            if indeg[u] == 0:
                ready.append(u)
        ready.sort()
    if len(order) != len(beads):
        raise SystemExit('cycle: consumed %d of %d' % (len(order), len(beads)))
    return order


def clean_title(t, n=150):
    t = re.sub(r'\s+', ' ', t.replace('`', '')).strip()
    return t if len(t) <= n else t[:n - 1].rstrip() + '…'


def description(x):
    deps = ', '.join(x['deps']) or 'none (graph root)'
    lane = {'base': 'base delivery (inside its milestone acceptance closure)',
            'program': 'program lane, WP-31 (outside every GATE-DLV closure, §55.12)',
            'frontier': 'post-M6 frontier lane, WP-31 (outside every GATE-DLV closure, §55.12)'}[x['lane']]
    return f"""# {x['id']} · {x['title']}

| Field | Value |
|---|---|
| Plan id | {x['id']} (COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md §57) |
| Milestone | {x['ms']} |
| Work package | {x['wp']} · {x['group']} |
| Type | {x['type']} |
| Lane | {lane} |
| Depends on (plan ids) | {deps}{' (includes the rule-9 logging edge to BD-042)' if x['rule9'] else ''} |

## Acceptance [TARGET] (verbatim from the plan's §57 row)

{x['acc']}

## Notes (verbatim from the plan's §57 row)

{x['notes']}

<!-- ENRICH: replace this skeleton with the self-contained bead body (background, why, scope, design, interfaces,
acceptance, unit/property/e2e tests with detailed logging, risks and kill criteria, provenance). -->
"""


def br(*args, stdin=None):
    r = subprocess.run(['br', *args, '--json', '--lock-timeout', '60000'], cwd=ROOT, capture_output=True, text=True, input=stdin)
    if r.returncode != 0:
        raise SystemExit('br %s failed: %s' % (' '.join(args[:3]), r.stderr[-500:]))
    out = r.stdout.strip()
    return json.loads(out[out.index('{'):]) if '{' in out else {}


def main():
    beads, problems = parse()
    order = topo(beads)
    edges = sum(len(set(x['deps'])) for x in beads.values())
    by_ms = {}
    for x in beads.values():
        by_ms[(x['ms'], x['lane'])] = by_ms.get((x['ms'], x['lane']), 0) + 1
    print('beads', len(beads), 'edges', edges, 'rule9', sum(x['rule9'] for x in beads.values()), 'problems', problems or 'none')
    print('by milestone/lane', dict(sorted(by_ms.items())))
    if '--dry-run' in sys.argv or problems:
        return
    os.makedirs(OUTDIR, exist_ok=True)
    if os.path.exists(MAP):
        raise SystemExit('refusing: %s exists (already imported)' % MAP)
    m = {}
    log = open(LOG, 'x')
    for bid in order:
        x = beads[bid]
        labels = ','.join([x['ms'].lower(), re.sub(r'[^a-z0-9-]', '', x['wp'].split(',')[0].strip().lower().replace(' ', '-')) or 'wp-none',
                           'lane-' + x['lane'], 'plan-57'])
        with tempfile.NamedTemporaryFile('w', suffix='.md', delete=False, dir=OUTDIR) as fh:
            fh.write(description(x))
            path = fh.name
        prio = 4 if x['lane'] == 'frontier' else (3 if x['lane'] == 'program' else PRIO[x['ms']])
        res = br('create', '--title', '%s · %s' % (bid, clean_title(x['title'])), '-t', x['type'], '-p', str(prio),
                 '-l', labels, '--external-ref', bid, '--slug', bid.lower(), '--description-file', path)
        os.unlink(path)
        m[bid] = res['id']
        log.write(json.dumps({'op': 'create', 'plan': bid, 'br': res['id']}) + '\n')
    for bid in order:
        for d in sorted(set(beads[bid]['deps'])):
            br('dep', 'add', m[bid], m[d])
            log.write(json.dumps({'op': 'dep', 'child': bid, 'parent': d}) + '\n')
    log.close()
    with open(MAP, 'x') as fh:
        json.dump(m, fh, indent=1)
    print('created', len(m), 'beads and', edges, 'edges; map at', MAP)


if __name__ == '__main__':
    main()
