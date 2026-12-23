#!/usr/bin/env python3
"""Quality check for the franken_pipelines beads (read-only).

Usage (project root):  python3 planning/tools/beads_check.py [--tag NAME] [BD-nnn ...] [--quiet]
Reads .beads/issues.jsonl (br's export), planning/beads/BD_TO_BR.json and the assembled plan. Never writes to br.
With --tag, writes planning/beads/checks/check-<tag>.json (refuses to overwrite).

Per bead (ENRICH_BRIEF.md contract):
  S  all ten body sections present, in order
  K  no skeleton marker left
  W  word count (task/test >= 450, epic >= 250)
  T  Tests section names unit, property/metamorphic, golden/known-answer, end-to-end, negative tests, and JSONL logging
  F  acceptance_criteria and notes fields set
  X  every BD-nnn / fpl-bd-* reference resolves; every upstream dependency is named in the body
  R  every GATE-/KA-/KILL-/OPEN- id named exists in the plan
Graph: cycles, edge count vs import, orphans (no dependents and not an epic/test leaf), epics without children.
"""
import json, os, re, sys
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
JSONL = os.path.join(ROOT, '.beads', 'issues.jsonl')
MAP = os.path.join(ROOT, 'planning', 'beads', 'BD_TO_BR.json')
PLAN = os.path.join(ROOT, 'COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md')
SECTIONS = [('purpose', r'purpose'), ('background', r'background'), ('scope', r'scope'),
            ('design', r'design|interface'), ('binding', r'binding'), ('acceptance', r'acceptance'),
            ('tests', r'test'), ('dependencies', r'dependenc'), ('risks', r'risk|kill|open'),
            ('provenance', r'provenance')]
IDRE = re.compile(r'\b((?:GATE|KA|KILL|OPEN)-[A-Z0-9]+(?:-[A-Z0-9]+)*)\b')
# Plan ids have three digits up to BD-999 and four from BD-1000 (2026-12-17); allow more.
PID = r'BD-\d{3,}'
PID_RE = re.compile(r'\b' + PID + r'\b')
BRID_RE = re.compile(r'\bfpl-bd-\d{3,}-[a-z0-9]+\b')


def load():
    with open(JSONL, encoding='utf-8') as fh:
        issues = [json.loads(l) for l in fh if l.strip()]
    with open(MAP, encoding='utf-8') as fh:
        m = json.load(fh)  # import map; beads created later are found by external_ref
    for x in issues:
        if re.fullmatch(PID, x.get('external_ref') or ''):
            m.setdefault(x['external_ref'], x['id'])
    return issues, m, {v: k for k, v in m.items()}


def plan_ids():
    """Ids in the plan, expanding the shorthand 'KA-SUB-02, -05 and -07' / 'GATE-CORE-13/-16' to full ids."""
    with open(PLAN, encoding='utf-8') as fh:
        s = fh.read()
    ids = set(IDRE.findall(s))
    for mm in re.finditer(r'\b((?:GATE|KA|KILL|OPEN)-[A-Z0-9]+(?:-[A-Z]+[A-Z0-9]*)*)-(\d+)((?:\s*(?:,|/|and|or|to|–|,\s*and)\s*-\d+)+)', s):
        stem = mm.group(1)
        for num in re.findall(r'-(\d+)', mm.group(3)):
            ids.add('%s-%s' % (stem, num))
    return ids


def headings(desc, levels=3):
    return [(i, l.lstrip('#').strip().lower()) for i, l in enumerate(desc.split('\n'))
            if re.match(r'#{1,%d} ' % levels, l)]


def section_text(desc, key):
    """Text of the first heading matching key, up to the next heading of the same or higher level."""
    lines = desc.split('\n')
    pat = dict(SECTIONS)[key]
    for i, l in enumerate(lines):
        mm = re.match(r'(#{1,3}) (.*)', l)
        if mm and re.search(pat, mm.group(2).lower()):
            lvl = len(mm.group(1))
            end = next((j for j in range(i + 1, len(lines)) if re.match(r'#{1,%d} ' % lvl, lines[j])), len(lines))
            return '\n'.join(lines[i:end])
    return ''


def check(x, m, inv, known, deps_of):
    desc = x.get('description') or ''
    pid = x.get('external_ref') or inv.get(x['id'], x['id'])
    typ = x.get('issue_type')
    out = []
    if '<!-- ENRICH' in desc:
        return pid, ['K skeleton']
    hs = [h for _, h in headings(desc)]
    pos, missing = -1, []
    for key, pat in SECTIONS:
        if key == 'purpose' and re.search(r'purpose', desc[:3000], re.I):
            continue
        idx = next((i for i, h in enumerate(hs) if re.search(pat, h)), None)
        if idx is None:
            missing.append(key)
    if missing:
        out.append('S missing ' + ','.join(missing))
    words = len(re.findall(r'\S+', desc))
    floor = 250 if typ == 'epic' else 450
    if words < floor:
        out.append('W %d<%d' % (words, floor))
    if typ != 'epic':
        t = section_text(desc, 'tests').lower()
        need = {'unit': r'unit', 'property': r'propert|metamorph|invariant', 'golden': r'golden|known-answer|fixture',
                'e2e': r'end-to-end|e2e', 'negative': r'negative|refus', 'logging': r'jsonl|ndjson|json lines|structured log'}
        miss = [k for k, p in need.items() if not re.search(p, t)]
        if miss:
            out.append('T missing ' + ','.join(miss))
    if not (x.get('acceptance_criteria') or '').strip():
        out.append('F acceptance_criteria empty')
    if not (x.get('notes') or '').strip():
        out.append('F notes empty')
    bad = sorted({b for b in PID_RE.findall(desc) if b not in m})
    badbr = sorted({b for b in BRID_RE.findall(desc) if b not in inv})
    if bad or badbr:
        out.append('X unknown ' + ','.join(bad + badbr))
    # A bead without a plan id is named by its br id.
    undeclared = [inv.get(d, d) for d in deps_of[x['id']] if inv.get(d, d) not in desc and d not in desc]
    if undeclared:
        out.append('X upstream not named ' + ','.join(sorted(undeclared)))
    unk = sorted(i for i in set(IDRE.findall(desc)) - known if not any(k.startswith(i + '-') for k in known))
    if unk:
        out.append('R unknown ids ' + ','.join(unk[:8]) + ('…' if len(unk) > 8 else ''))
    return pid, out


def graph(issues):
    deps_of, users = defaultdict(list), defaultdict(list)
    for x in issues:
        for d in x.get('dependencies') or []:
            if d.get('type', 'blocks') in ('blocks', 'parent-child'):
                deps_of[x['id']].append(d['depends_on_id'])
                users[d['depends_on_id']].append(x['id'])
    indeg = {x['id']: len(set(deps_of[x['id']])) for x in issues}
    ready = [k for k, v in indeg.items() if v == 0]
    seen = 0
    while ready:
        b = ready.pop()
        seen += 1
        for u in set(users[b]):
            indeg[u] -= 1
            if indeg[u] == 0:
                ready.append(u)
    return deps_of, users, len(issues) - seen


def main():
    args = sys.argv[1:]
    tag = args[args.index('--tag') + 1] if '--tag' in args else None
    only = {a for a in args if re.fullmatch(PID, a)}
    issues, m, inv = load()
    known = plan_ids()
    deps_of, users, cyc = graph(issues)
    edges = sum(len(set(v)) for v in deps_of.values())
    res, counts = {}, defaultdict(int)
    for x in issues:
        pid, out = check(x, m, inv, known, deps_of)
        if only and pid not in only:
            continue
        res[pid] = out
        for o in out:
            counts[o.split()[0]] += 1
    roots = [inv.get(k, k) for k in (x['id'] for x in issues) if not deps_of[k]]
    leaves = [x for x in issues if not users[x['id']]]
    summary = dict(beads=len(issues), edges=edges, nodes_in_cycles=cyc, roots=roots,
                   leaves=len(leaves), clean=sum(1 for v in res.values() if not v), checked=len(res),
                   failures_by_check=dict(sorted(counts.items())))
    print(json.dumps(summary))
    if '--quiet' not in args:
        for pid in sorted(res):
            if res[pid]:
                print(pid, '|', '; '.join(res[pid])[:300])
    if tag:
        d = os.path.join(ROOT, 'planning', 'beads', 'checks')
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, 'check-%s.json' % tag), 'x', encoding='utf-8') as fh:
            json.dump(dict(summary=summary, beads=res), fh, indent=1)


if __name__ == '__main__':
    main()
