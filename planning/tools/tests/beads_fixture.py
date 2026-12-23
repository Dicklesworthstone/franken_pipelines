"""Constructed bead exports for the beads_check.py tests (BD-1045).

Each export runs the real tool from a temporary tree laid out like the repository, because the tool derives its root
from its own location. The beads are small, deterministic and chosen so each check fires for a known reason.
"""
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

TOOL = Path(__file__).resolve().parents[1] / 'beads_check.py'
HEADINGS = ['Purpose', 'Background and failure case', 'Scope', 'Design and interfaces', 'Binding constraints',
            'Acceptance criteria', 'Tests and evidence', 'Dependencies', 'Risks and stop conditions', 'Provenance']
TESTS = ('Unit tests, property and metamorphic checks, golden known-answer fixtures, an end-to-end script, '
         'negative cases and NDJSON structured logging.')
PLAN_TEXT = 'Gates named by the constructed beads: GATE-RB-01 and KA-RB-04.\n'


def body(name, mentions=(), skip=(), filler=60):
    parts = [f'# {name} · Constructed bead', '']
    for heading in HEADINGS:
        if heading in skip:
            continue
        parts += [f'## {heading}', '']
        if heading.startswith('Tests'):
            parts.append(TESTS)
        elif heading == 'Dependencies':
            parts.append('Upstream: ' + (', '.join(mentions) if mentions else 'none') + '.')
        else:
            parts.append(' '.join(['word'] * filler))
        parts.append('')
    return '\n'.join(parts)


def bead(br_id, pid=None, deps=(), mentions=(), skip=(), filler=60, typ='task'):
    return {'id': br_id, 'title': f'{pid or br_id} · Constructed bead', 'issue_type': typ,
            **({'external_ref': pid} if pid else {}),
            'description': body(pid or br_id, mentions, skip, filler),
            'acceptance_criteria': '1. The constructed check holds.', 'notes': 'Constructed for BD-1045.',
            'dependencies': [{'issue_id': br_id, 'depends_on_id': d, 'type': 'blocks'} for d in deps]}


def standard_export():
    """Three-digit, four-digit and plan-id-less beads, each with a known outcome (see GOLDEN)."""
    return [
        bead('fpl-bd-101-aaaa', 'BD-101', mentions=['GATE-RB-01']),
        bead('fpl-bd-102-bbbb', 'BD-102', deps=['fpl-bd-101-aaaa'], mentions=['BD-101']),
        bead('fpl-xyz1', None),
        bead('fpl-bd-1003-cccc', 'BD-1003', deps=['fpl-bd-102-bbbb', 'fpl-xyz1'], mentions=['BD-102', 'fpl-xyz1']),
        bead('fpl-bd-1004-dddd', 'BD-1004', deps=['fpl-xyz1'], mentions=['BD-1003']),
        bead('fpl-bd-1005-eeee', 'BD-1005', mentions=['BD-4321', 'fpl-bd-1003-cccc', 'fpl-bd-1777-zzzz', 'KA-RB-99']),
        bead('fpl-bd-1006-ffff', 'BD-1006', skip=['Design and interfaces', 'Tests and evidence'], filler=10),
        bead('fpl-xyz2', None, skip=['Provenance']),
    ]


# Expected findings for standard_export(), derived by hand from the rules in beads_check.py's docstring.
GOLDEN_SUMMARY = {
    'beads': 8, 'edges': 4, 'nodes_in_cycles': 0, 'roots': ['BD-101', 'fpl-xyz1', 'BD-1005', 'BD-1006', 'fpl-xyz2'],
    'leaves': 5, 'clean': 4, 'checked': 8, 'failures_by_check': {'R': 1, 'S': 2, 'T': 1, 'W': 1, 'X': 2},
}
GOLDEN_LINES = [
    'BD-1004 | X upstream not named fpl-xyz1',
    'BD-1005 | X unknown BD-4321,fpl-bd-1777-zzzz; R unknown ids KA-RB-99',
    # 5 title + 24 heading + 7 x 10 filler + 2 dependency words = 101.
    'BD-1006 | S missing design,tests; W 101<450; T missing unit,property,golden,e2e,negative,logging',
    'fpl-xyz2 | S missing provenance',
]


def write_tree(root, beads, tool=TOOL):
    root = Path(root)
    (root / 'planning' / 'tools').mkdir(parents=True, exist_ok=True)
    (root / 'planning' / 'beads').mkdir(parents=True, exist_ok=True)
    (root / '.beads').mkdir(exist_ok=True)
    shutil.copy(tool, root / 'planning' / 'tools' / 'beads_check.py')
    (root / 'planning' / 'beads' / 'BD_TO_BR.json').write_text('{}\n')
    (root / 'COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md').write_text(PLAN_TEXT)
    (root / '.beads' / 'issues.jsonl').write_text(''.join(json.dumps(b) + '\n' for b in beads))
    return root


def run_tool(root, *args):
    proc = subprocess.run([sys.executable, '-I', str(Path(root) / 'planning' / 'tools' / 'beads_check.py'), *args],
                          capture_output=True, text=True, timeout=120)
    return proc.returncode, proc.stdout, proc.stderr


def parse(stdout):
    lines = stdout.splitlines()
    return json.loads(lines[0]), lines[1:]


def renumber(beads, mapping):
    """Rename plan ids and br ids everywhere (keys of mapping are whole tokens)."""
    pattern = re.compile(r'\b(' + '|'.join(map(re.escape, mapping)) + r')\b')
    return json.loads(pattern.sub(lambda m: mapping[m.group(1)], json.dumps(beads)))


RENUMBER = {'BD-101': 'BD-1101', 'BD-102': 'BD-1102', 'fpl-bd-101-aaaa': 'fpl-bd-1101-aaaa',
            'fpl-bd-102-bbbb': 'fpl-bd-1102-bbbb'}
