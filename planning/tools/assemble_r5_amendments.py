#!/usr/bin/env python3
"""Assemble round-5 amendment fragments into planning/PLAN_SPINE_D_R5_EXT.md.

Usage:
  python3 planning/tools/assemble_r5_amendments.py assemble   # writes PLAN_SPINE_D_R5_EXT.md (refuses to overwrite)
  python3 planning/tools/assemble_r5_amendments.py placeholders [--apply]
      # lists `AM-R5:<id>` placeholders in planning/draft/P*.md; --apply rewrites them to the assigned AM numbers

Fragments: planning/review/R5-amend-<Part>.md, sections headed `## AM-R5:<item id> · <title>`.
AM numbers start at 36 and follow the review's finding index (E, P, C, A), then X-01..X-08.
"""
import glob, json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PLAN = os.path.join(ROOT, 'planning')
OUT = os.path.join(PLAN, 'PLAN_SPINE_D_R5_EXT.md')
MAP = os.path.join(PLAN, 'review', 'R5_AM_MAP.json')
ORDER = ([f'E-{i:02d}' for i in range(1, 20)] + [f'P-{i:02d}' for i in range(1, 25)] +
         [f'C-{i:02d}' for i in range(1, 23)] + [f'A-{i:02d}' for i in range(1, 13)] +
         [f'X-{i:02d}' for i in range(1, 9)])
HEAD = re.compile(r'^## AM-R5:([EPCAX]-\d\d)\s*[·:-]\s*(.+)$', re.M)
PH = re.compile(r'AM-R5:([EPCAX]-\d\d)')


def fragments():
    frags = {}
    for path in sorted(glob.glob(os.path.join(PLAN, 'review', 'R5-amend-*.md'))):
        part = os.path.basename(path)[len('R5-amend-'):-3]
        text = open(path).read()
        hs = list(HEAD.finditer(text))
        for i, h in enumerate(hs):
            end = hs[i + 1].start() if i + 1 < len(hs) else len(text)
            frags.setdefault(h.group(1), []).append((part, h.group(2).strip(), text[h.end():end].strip()))
    return frags


def assign(frags):
    ids = sorted(frags, key=ORDER.index)
    return {fid: 'AM-%d' % (36 + n) for n, fid in enumerate(ids)}


def assemble():
    frags = fragments()
    am = assign(frags)
    rows, body = [], []
    for fid in sorted(frags, key=ORDER.index):
        parts = frags[fid]
        title = parts[0][1]
        sup = '; '.join(re.sub(r'\s+', ' ', m.group(1)).strip()[:160]
                        for _, _, t in parts for m in [re.search(r'\*\*Supersedes:?\*\*:?\s*(.+?)(?:\n\n|\n\*\*)', t, re.S)] if m)
        rows.append('| %s | R5-ext1 %s | %s | %s |' % (am[fid], fid, sup.replace('|', '/') or 'see body', title))
        body.append('## %s (R5-ext1 %s) · %s\n' % (am[fid], fid, title))
        if len(parts) > 1:
            body.append('> Fragments from %s. The sync pass reconciles them; the primary Part\'s fragment governs '
                        'where they differ (L5-02).\n' % ', '.join(p for p, _, _ in parts))
        for part, t, text in parts:
            if len(parts) > 1:
                body.append('### Fragment from %s · %s\n' % (part, t))
            body.append(text + '\n')
    head = f"""# R5 external-review amendments to FINAL, R1_STATS, R2_STATS, the ADRs, §D and the lead rulings

**Status.** Review round 5 folded one external deep review (`planning/review/R5-ext1.md`, written by a GPT-family
model and supplied by the owner on 2026-11-28 with the instruction to reflect all of it) into the plan. Where an
item could not be applied without contradicting a binding source, its primary integrator (Claude) wrote the
amendment below and verified it by script or by a fetched primary source (`planning/review/R5_LEAD_DECISIONS.md`
L5-02, L5-08). The statistics amendments still need the independent audit that GATE-GYM-STATREV-01 requires, and
D-21 and D-24 remain frozen and **not converged** until it and OPEN-GYM-STAT-1 close.

**Precedence.** This file amends only the clauses it names. For those clauses it takes precedence over
`planning/PLAN_SPINE_D_R2_STATS.md`, `planning/PLAN_SPINE_D_R1_STATS.md`, `planning/PLAN_SPINE_D_B7_FINAL.md`, the
ADRs, `planning/PLAN_SPINE.md` §D and the round-1 to round-4 lead rulings (§0.8). Those files keep their recorded
SHA-256 values and are not edited. Dispositions: `planning/review/R5-dispositions-*.md`.

| AM | Review item | Clause amended | Subject |
|---|---|---|---|
"""
    text = head + '\n'.join(rows) + '\n\n' + '\n'.join(body)
    with open(OUT, 'x') as fh:
        fh.write(text)
    with open(MAP, 'x') as fh:
        json.dump(am, fh, indent=1)
    print('wrote', OUT, len(am), 'amendments', min(am.values(), default='-'), '..', max(am.values(), default='-'))
    multi = [f for f, p in frags.items() if len(p) > 1]
    if multi:
        print('multi-fragment items:', ', '.join(sorted(multi, key=ORDER.index)))


def placeholders(apply):
    am = json.load(open(MAP)) if os.path.exists(MAP) else {}
    missing = set()
    for path in sorted(glob.glob(os.path.join(PLAN, 'draft', 'P*_*.md'))):
        text = open(path).read()
        found = PH.findall(text)
        if not found:
            continue
        miss = sorted(set(f for f in found if f not in am))
        missing.update(miss)
        print('%-48s %3d placeholders%s' % (os.path.basename(path), len(found), ('; no AM for ' + ', '.join(miss)) if miss else ''))
        if apply and am:
            new = PH.sub(lambda m: am.get(m.group(1), m.group(0)), text)
            tmp = path + '.r5tmp'
            with open(tmp, 'x') as fh:
                fh.write(new)
            os.replace(tmp, path)
    if missing:
        print('placeholders without a fragment:', ', '.join(sorted(missing, key=ORDER.index)))


if __name__ == '__main__':
    cmd = sys.argv[1] if len(sys.argv) > 1 else ''
    if cmd == 'assemble':
        assemble()
    elif cmd == 'placeholders':
        placeholders('--apply' in sys.argv)
    else:
        print(__doc__)
