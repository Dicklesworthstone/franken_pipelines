"""BD-1046: the README's honest status agrees with the repository files it describes.

Checks the counts the README derives from Cargo.toml and registries/, and the M0 date from the plan. Bead counts are
dated values in the README and move daily, so they are not checked here. Python stdlib only.
Usage (repository root): FPLINE_TESTLOG_OUT=<path> python3 tests/e2e/bd_1046.py
"""
import json
import os
import re
import sys
import time
import tomllib
from pathlib import Path

import testlog_v1 as tl

M0_DATE = '2027-02-26'


def facts():
    members = tomllib.loads(Path('Cargo.toml').read_text(encoding='utf-8'))['workspace']['members']
    refusals = tomllib.loads(Path('registries/refusals.toml').read_text(encoding='utf-8'))
    gates = tomllib.loads(Path('registries/gates.toml').read_text(encoding='utf-8'))
    plan = Path('COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md').read_text(encoding='utf-8')
    return {
        'workspace_crates': len(members),
        'crates_dir': sum(1 for m in members if m.startswith('crates/')),
        'refusal_codes': sum(len(v) for v in refusals.values() if isinstance(v, list)),
        'gates': len(gates['gate']),
        'm0_date_in_plan': f'{M0_DATE} (end of M0, §55.11)' in plan,
    }


def mismatches(readme, f):
    """Every README claim that disagrees with the measured facts, as (claim, readme value, measured value)."""
    out = []
    m = re.search(r'\((\d+) workspace crates: (\d+) in `crates/` plus `xtask`\)', readme)
    claimed = (int(m.group(1)), int(m.group(2))) if m else None
    if claimed != (f['workspace_crates'], f['crates_dir']):
        out.append(('crates', claimed, (f['workspace_crates'], f['crates_dir'])))
    m = re.search(r'with (\d+)\s+refusal codes', readme)
    if not m or int(m.group(1)) != f['refusal_codes']:
        out.append(('refusal_codes', m and int(m.group(1)), f['refusal_codes']))
    m = re.search(r'(\d+) gates', readme)
    if not m or int(m.group(1)) != f['gates']:
        out.append(('gates', m and int(m.group(1)), f['gates']))
    if f'M0 acceptance is due {M0_DATE}' not in readme or not f['m0_date_in_plan']:
        out.append(('m0_date', f'M0 acceptance is due {M0_DATE}' in readme, f['m0_date_in_plan']))
    return out


def main():
    pins = {'fixtures': tl.blake3_file('README.md'), 'stack_lock': tl.blake3_file('franken-stack.lock'),
            'registry': tl.blake3_file('registries/refusals.toml'), 'gates': tl.blake3_file('registries/gates.toml'),
            'cargo': tl.blake3_file('Cargo.toml')}
    label, pins['commit'] = tl.commit_digest(str(Path.cwd()), list(pins.values()))
    log = tl.TestlogWriter('BD-1046', str(Path.cwd()), __file__, 'none', pins, label,
                           replay_argv=['python3', 'tests/e2e/bd_1046.py'])

    def emit(step, ok, observed, reason, started):
        log.emit(step=step, inputs={'fixtures': pins['fixtures'], 'cargo': pins['cargo']},
                 expected={'t': 'bool', 'v': True, 'src': 'spec:BD-1046/' + step},
                 observed={'t': 'str', 'v': observed[:2000]}, cmp_op='eq', verdict='PASS' if ok else 'FAIL',
                 decision='measured', refusal=None, fault=None, reason=None if ok else reason, exec_rec=None,
                 elapsed_ms=(time.monotonic_ns() - started) / 1e6, seed={'kind': 'fixture', 'value': '1046'})

    started = time.monotonic_ns()
    readme, f = Path('README.md').read_text(encoding='utf-8'), facts()
    found = mismatches(readme, f)
    emit('readme.matches_repository', not found, json.dumps({'facts': f, 'mismatches': found}),
         f'README disagrees with the repository: {found}', started)

    crates = f"({f['workspace_crates']} workspace crates: {f['crates_dir']} in `crates/` plus `xtask`)"
    for step, planted, wanted in [
        ('negative.wrong_crate_count', readme.replace(crates, f"({f['workspace_crates'] - 7} workspace crates: "
                                                              f"{f['crates_dir'] - 7} in `crates/` plus `xtask`)"),
         'crates'),
        ('negative.wrong_gate_count', readme.replace(f"{f['gates']} gates", f"{f['gates'] - 1} gates"), 'gates'),
        ('negative.missing_m0_date', readme.replace(f'M0 acceptance is due {M0_DATE}', 'M0 acceptance is due soon'),
         'm0_date'),
    ]:
        started = time.monotonic_ns()
        caught = [m[0] for m in mismatches(planted, f)]
        emit(step, planted != readme and caught == [wanted], json.dumps(caught),
             f'planted {wanted} error not caught alone: {caught}', started)

    report = log.finish_and_write(os.environ['FPLINE_TESTLOG_OUT'])
    print(json.dumps(report, sort_keys=True))
    return 0 if report['verdict'] == 'PASS' else 1


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (AssertionError, KeyError, ValueError, OSError, tomllib.TOMLDecodeError) as error:
        print(f'BD-1046 invalid or missing evidence ({type(error).__name__}: {error})', file=sys.stderr)
        sys.exit(8)
