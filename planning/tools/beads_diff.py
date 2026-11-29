#!/usr/bin/env python3
"""Snapshot the beads export and measure change between rounds (steady-state check).

  python3 planning/tools/beads_diff.py snapshot <tag>      # copy .beads/issues.jsonl -> planning/beads/snapshots/issues-<tag>.jsonl (no overwrite)
  python3 planning/tools/beads_diff.py diff <tagA> <tagB>  # per-bead text change, new beads, edge changes
  (tagB may be 'live' for the current export)

Change ratio per bead = 1 - difflib ratio over word tokens of description + acceptance_criteria + notes + design.
Steady state (beads-workflow): a round whose structural changes are near zero and whose median text change is small.
"""
import difflib, json, os, shutil, statistics, sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LIVE = os.path.join(ROOT, '.beads', 'issues.jsonl')
SNAP = os.path.join(ROOT, 'planning', 'beads', 'snapshots')


def path(tag):
    return LIVE if tag == 'live' else os.path.join(SNAP, 'issues-%s.jsonl' % tag)


def load(tag):
    out = {}
    for l in open(path(tag), encoding='utf-8'):
        if l.strip():
            x = json.loads(l)
            out[x['id']] = x
    return out


def text(x):
    return ' '.join((x.get(k) or '') for k in ('description', 'acceptance_criteria', 'notes', 'design')).split()


def edges(d):
    return {(k, e['depends_on_id']) for k, x in d.items() for e in (x.get('dependencies') or [])}


def main():
    if sys.argv[1] == 'snapshot':
        os.makedirs(SNAP, exist_ok=True)
        dst = path(sys.argv[2])
        if os.path.exists(dst):
            raise SystemExit('refusing: %s exists' % dst)
        shutil.copy2(LIVE, dst)
        print('snapshot', dst, sum(1 for _ in open(dst)), 'beads')
        return
    a, b = load(sys.argv[2]), load(sys.argv[3])
    ratios, big = {}, []
    for k in a.keys() & b.keys():
        ta, tb = text(a[k]), text(b[k])
        r = 0.0 if ta == tb else 1 - difflib.SequenceMatcher(None, ta, tb, autojunk=False).ratio()
        ratios[k] = r
        if r > 0.10:
            big.append((round(r, 3), b[k].get('external_ref'), len(ta), len(tb)))
    ea, eb = edges(a), edges(b)
    vals = list(ratios.values())
    s = dict(beads_a=len(a), beads_b=len(b), new_beads=sorted(b[k].get('external_ref') for k in b.keys() - a.keys()),
             removed_beads=sorted(a[k].get('external_ref') for k in a.keys() - b.keys()),
             edges_added=len(eb - ea), edges_removed=len(ea - eb),
             changed_beads=sum(1 for r in vals if r > 0), changed_over_10pct=len(big),
             median_change=round(statistics.median(vals), 4) if vals else 0,
             mean_change=round(statistics.mean(vals), 4) if vals else 0,
             words_a=sum(len(text(x)) for x in a.values()), words_b=sum(len(text(x)) for x in b.values()))
    print(json.dumps(s))
    for r in sorted(big, reverse=True)[:40]:
        print('  %.3f %s %d->%d words' % r)


if __name__ == '__main__':
    main()
