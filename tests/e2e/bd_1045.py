"""BD-1045: the bead quality check reads four-digit plan ids and beads without a plan id.

Runs the real planning/tools/beads_check.py on constructed exports with hand-derived expected findings, checks two
metamorphic relations, runs the unit suite, and runs the tool over the repository's own export. Python stdlib only.
Usage (repository root): FPLINE_TESTLOG_OUT=<path> python3 tests/e2e/bd_1045.py
"""
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import testlog_v1 as tl

ROOT = Path.cwd()
sys.path.insert(0, str(ROOT / 'planning' / 'tools' / 'tests'))
import beads_fixture as fx  # noqa: E402

TOOL = 'planning/tools/beads_check.py'
FIXTURE = 'planning/tools/tests/beads_fixture.py'
UNIT = 'planning/tools/tests/test_beads_check.py'
EXPORT = '.beads/issues.jsonl'


def main():
    pins = {'tool': tl.blake3_file(TOOL), 'fixtures': tl.blake3_file(FIXTURE), 'unit': tl.blake3_file(UNIT),
            'stack_lock': tl.blake3_file('franken-stack.lock'), 'registry': tl.blake3_file('registries/refusals.toml')}
    label, pins['commit'] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter('BD-1045', str(ROOT), __file__, 'none', pins, label,
                           replay_argv=['python3', 'tests/e2e/bd_1045.py'])

    def emit(step, ok, observed, reason, started, inputs=None):
        log.emit(step=step, inputs=inputs or {'tool': pins['tool'], 'fixtures': pins['fixtures']},
                 expected={'t': 'bool', 'v': True, 'src': 'spec:BD-1045/' + step},
                 observed={'t': 'str', 'v': observed[:2000]}, cmp_op='eq', verdict='PASS' if ok else 'FAIL',
                 decision='measured', refusal=None, fault=None, reason=None if ok else reason, exec_rec=None,
                 elapsed_ms=(time.monotonic_ns() - started) / 1e6, seed={'kind': 'fixture', 'value': '1045'})

    def constructed(beads, *args):
        with tempfile.TemporaryDirectory(prefix='bd1045-e2e-') as tmp:
            rc, out, err = fx.run_tool(fx.write_tree(tmp, beads), *args)
        if rc != 0 or err:
            raise RuntimeError(f'beads_check exited {rc}: {err[-400:]}')
        return fx.parse(out)

    started = time.monotonic_ns()
    unit = subprocess.run([sys.executable, '-W', 'error::ResourceWarning', '-m', 'unittest', 'discover', '-s',
                           'planning/tools/tests', '-p', 'test_*.py'], capture_output=True, text=True, timeout=300)
    emit('unit.suite', unit.returncode == 0, unit.stderr.strip().splitlines()[-1] if unit.stderr.strip() else '',
         'unit suite failed: ' + unit.stderr[-600:], started, {'unit': pins['unit'], 'tool': pins['tool']})

    started = time.monotonic_ns()
    summary, lines = constructed(fx.standard_export())
    emit('golden.constructed', summary == fx.GOLDEN_SUMMARY and lines == fx.GOLDEN_LINES,
         json.dumps([summary, lines]), 'findings differ from the hand-derived golden', started)

    for step, wanted in [
        ('negative.unnamed_upstream_without_plan_id', 'BD-1004 | X upstream not named fpl-xyz1'),
        ('negative.unknown_four_digit_reference', 'BD-1005 | X unknown BD-4321,fpl-bd-1777-zzzz; R unknown ids KA-RB-99'),
        ('negative.four_digit_missing_sections', fx.GOLDEN_LINES[2]),
        ('negative.second_bead_without_plan_id', 'fpl-xyz2 | S missing provenance'),
    ]:
        started = time.monotonic_ns()
        emit(step, wanted in lines and summary['checked'] == len(fx.standard_export()), wanted,
             'expected finding missing: ' + wanted, started)

    started = time.monotonic_ns()
    renamed_summary, renamed_lines = constructed(fx.renumber(fx.standard_export(), fx.RENUMBER))
    rename = lambda value: fx.renumber(value, fx.RENUMBER)
    emit('metamorphic.renumber', renamed_summary == rename(summary) and sorted(renamed_lines) == sorted(rename(lines)),
         json.dumps(renamed_lines), 'renumbering three-digit ids to four digits changed findings', started)

    started = time.monotonic_ns()
    rev_summary, rev_lines = constructed(list(reversed(fx.standard_export())))
    same = (sorted(rev_summary.pop('roots')) == sorted(summary['roots'])
            and rev_summary == {k: v for k, v in summary.items() if k != 'roots'} and rev_lines == lines)
    emit('metamorphic.reorder', same, json.dumps(rev_lines), 'reordering the export changed findings', started)

    started = time.monotonic_ns()
    live = subprocess.run([sys.executable, '-I', TOOL, '--quiet'], capture_output=True, text=True, timeout=300)
    try:
        live_summary = json.loads(live.stdout.splitlines()[0])
        ok = (live.returncode == 0 and not live.stderr and live_summary['beads'] > 0
              and live_summary['checked'] == live_summary['beads'])
    except (IndexError, ValueError, KeyError):
        live_summary, ok = {}, False
    emit('live.export', ok, json.dumps(live_summary), f'live run exited {live.returncode}: {live.stderr[-400:]}',
         started, {'tool': pins['tool'], 'export': tl.blake3_file(EXPORT)})

    report = log.finish_and_write(os.environ['FPLINE_TESTLOG_OUT'])
    print(json.dumps(report, sort_keys=True))
    return 0 if report['verdict'] == 'PASS' else 1


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (AssertionError, KeyError, ValueError, OSError, RuntimeError, subprocess.SubprocessError) as error:
        print(f'BD-1045 invalid or missing evidence ({type(error).__name__}: {error})', file=sys.stderr)
        sys.exit(8)
