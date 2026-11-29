#!/usr/bin/env python3
"""PR3 lead integration, Part B: apply the verified cross-batch fixes through br (never git, never cargo).

Usage (project root):  python3 planning/beads/polish/PR3/LEAD/apply_fixes.py [--dry-run]
Each body edit is an exact, single-occurrence replacement on the live description read with `br show --json`.
The full new body is kept as planning/beads/polish/PR3/LEAD/<plan-id>.md and passed with --description-file.
Every br call carries --lock-timeout 60000 and goes through a subprocess argument list.
Mutations are journalled to planning/beads/polish/PR3/LEAD/applied.jsonl.
"""
import difflib
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__)))))))
LEAD = os.path.join(ROOT, 'planning', 'beads', 'polish', 'PR3', 'LEAD')
JOURNAL = os.path.join(LEAD, 'applied.jsonl')
LOCK = ['--lock-timeout', '60000']
DRY = '--dry-run' in sys.argv

BR = {
    'BD-025': 'fpl-bd-025-qce', 'BD-096': 'fpl-bd-096-bwn', 'BD-110': 'fpl-bd-110-wzs', 'BD-140': 'fpl-bd-140-e7g',
    'BD-183': 'fpl-bd-183-66z8', 'BD-185': 'fpl-bd-185-ib1t', 'BD-216': 'fpl-bd-216-hdyq',
    'BD-396': 'fpl-bd-396-25l9', 'BD-564': 'fpl-bd-564-95j7',
}

# (plan id, [(old, new), ...], reason)
BODY_EDITS = [
    ('BD-183', [
        ("Include the separate M1 WP-15 producer's bounded `fpline firm renewal-value run <cr_>` examples (BDF7-26,",
         "Include the separate M1 WP-15 producer's (BD-564, fpl-bd-564-95j7) bounded `fpline firm renewal-value run <cr_>` examples (BDF7-26,"),
        ("- BD-239 (fpl-bd-239-xjtr)\n",
         "- BD-239 (fpl-bd-239-xjtr)\n"
         "- BD-564 (fpl-bd-564-95j7). Added at PR3 lead integration (GR3-01; BDF7-26; §§16.6, 44.3, 52.3). Supplies the "
         "registered M1 WP-15 `firm.renewal-value.run` compute handler, its CLI and scoped MCP examples, and the pinned "
         "supported and typed-unavailability Q-CAP-01 cases that this transport stage binds. BD-139's algebra and "
         "BD-141's scoped pilot cannot stand in for the handler.\n"),
    ], 'GR3-01: name the new upstream BD-564 and what it provides'),
    ('BD-185', [
        ("directly to the registered M1 WP-15 `fpline firm renewal-value run <cr_>` compute handler (built over",
         "directly to the registered M1 WP-15 `fpline firm renewal-value run <cr_>` compute handler, BD-564 (`fpl-bd-564-95j7`) (built over"),
        ("  the shared `RegScreen`. RegCo grows from it.\n"
         "- Inherited through those two: BD-139/BD-140 (the Firm algebra and GATE-CAP-02), BD-161 (Batch),",
         "  the shared `RegScreen`. RegCo grows from it.\n"
         "- BD-564 (`fpl-bd-564-95j7`): the registered M1 WP-15 `firm.renewal-value.run` compute handler that the RegCo\n"
         "  `Q-MKT-02` composition calls on matched `MarketDraw`, `cr_`, expiry `pev_`, rate and contract vintage and capture\n"
         "  evidence (BDF7-26; §§15.1, 16.6, 44.3). Direct edge added at PR3 lead integration (GR3-02).\n"
         "- BD-140 (`fpl-bd-140-e7g`): the GATE-CAP-02 property harness over 10⁴ random operation sequences, which the\n"
         "  rights-conservation test in §7.2 reuses. Direct edge added at PR3 lead integration (GR3-05), because neither\n"
         "  BD-177 nor BD-171 reaches it.\n"
         "- Inherited through those two: BD-139 (the Firm algebra), BD-161 (Batch),"),
    ], 'GR3-02 and GR3-05: name the new upstreams BD-564 and BD-140 and what they provide'),
    ('BD-216', [
        ("- BD-215 (fpl-bd-215-24on): GATE-DLV-03, the M3 acceptance record. M4 starts after it.\n",
         "- BD-215 (fpl-bd-215-24on): GATE-DLV-03, the M3 acceptance record. M4 starts after it.\n"
         "- BD-564 (fpl-bd-564-95j7): the registered M1 WP-15 shared CLI and scoped MCP `firm.renewal-value.run` handler\n"
         "  and its versioned §16.6 result, which C5 consumes with the qualified full ladder (BDF7-26; §16.6). Direct edge\n"
         "  added at PR3 lead integration (GR3-03); C5 binds the same producer at M4 decomposition.\n"),
    ], 'GR3-03: name the new upstream BD-564 in §8 and what it provides'),
    ('BD-110', [
        ("extends; transitively BD-023 log, BD-024 CAS, BD-025 projections. BD-042 (fpl-bd-042-c2s): the `FMT-TESTLOG-1`",
         "extends; transitively BD-023 log and BD-024 CAS. BD-025 (fpl-bd-025-qce): the `fpline-projection` crate on fsqlite\n"
         "  at rev ≥ `2fd94f0f7` (INT-FSQL-01), with per-context high-water marks, 540/541 and rebuild from log and CAS, on\n"
         "  which both contexts' projections run. It is a direct prerequisite since PR3 lead integration (GR3-04), because\n"
         "  BD-026 does not reach it. BD-042 (fpl-bd-042-c2s): the `FMT-TESTLOG-1`"),
    ], 'GR3-04: correct the false transitive claim and name BD-025 and what it provides'),
    ('BD-096', [
        ('"consistent with"; GATE-WORD-01).\n',
         '"consistent with"; GATE-WORD-01). Their render tests reuse the applicable pairs of BD-264 (`fpl-bd-264-qcwp`)\'s\n'
         'independently authored and reviewed 300-pair GATE-WORD-01 corpus at its published manifest and corpus digests,\n'
         'reached through BD-019 (`fpl-bd-019-dn2`)\'s wording lint. Report counts and denominators overall and by §6.5 flag,\n'
         'including allowed sentences falsely refused (§6.5; BDF-009). Stamp\'s GATE-FILE-05 subset stays with BD-091.\n'),
        ("the pinned fixture receipt).\n",
         "the pinned fixture receipt); the applicable BD-264 GATE-WORD-01 pairs for the Q-RATES-02 and Q-REGR-01 render\n"
         "  text, with overall and per-flag denominators.\n"),
    ], 'B01 handoff: cite the GATE-WORD-01 corpus and scoped denominators the plan assigns to BD-096 (§6.5 row)'),
    ('BD-564', [
        ("  - M1 `Q-CAP-01` users and `GATE-VERBS-01` parity runners (while keeping",
         "  - M1 `Q-CAP-01` users and `GATE-VERBS-01` parity runners, including the M1 transport stage of BD-183 (`fpl-bd-183-66z8`), a direct consumer since PR3 lead integration (while keeping"),
    ], 'Downstream list names the new direct consumer BD-183'),
]

EDGES = [  # (child, parent, finding, what the parent provides)
    ('BD-183', 'BD-564', 'GR3-01', 'registered M1 firm.renewal-value.run handler and examples for the GATE-VERBS-01 M1 transport stage'),
    ('BD-185', 'BD-564', 'GR3-02', 'the same handler for the RegCo Q-MKT-02 M2 composition'),
    ('BD-216', 'BD-564', 'GR3-03', 'the same handler for the M4 full-ladder renewal alternatives'),
    ('BD-110', 'BD-025', 'GR3-04', 'fpline-projection fsqlite projector framework'),
    ('BD-185', 'BD-140', 'GR3-05', 'GATE-CAP-02 property harness reused by the rights-conservation test'),
]

PRIORITY = [('BD-396', 0, 'GR3-06: M0 lane-base bead at P1; import rule M0 -> P0 (beads_import.PRIO)')]


def br(*args):
    cmd = ['br', *args, *LOCK]
    r = subprocess.run(cmd, capture_output=True, text=True)
    return r.returncode, r.stdout.strip(), r.stderr.strip()


def show(bid):
    code, out, err = br('show', bid, '--json')
    if code:
        raise SystemExit('br show %s failed: %s' % (bid, err))
    d = json.loads(out)
    return d[0] if isinstance(d, list) else d


def journal(row):
    if not DRY:
        with open(JOURNAL, 'a', encoding='utf-8') as fh:
            fh.write(json.dumps(row, ensure_ascii=False) + '\n')


def main():
    for pid, reps, why in BODY_EDITS:
        bid = BR[pid]
        live = show(bid)
        assert live['external_ref'] == pid, (pid, live['external_ref'])
        old = live['description']
        new = old
        for a, b in reps:
            n = new.count(a)
            if n != 1:
                raise SystemExit('%s: expected one occurrence, found %d: %r' % (pid, n, a[:80]))
            new = new.replace(a, b)
        path = os.path.join(LEAD, '%s.md' % pid)
        with open(path, 'w', encoding='utf-8') as fh:
            fh.write(new)
        added = sum(1 for l in difflib.ndiff(old.split('\n'), new.split('\n')) if l.startswith('+ '))
        print('%s body: +%d lines, %d -> %d chars%s' % (pid, added, len(old), len(new), ' (dry run)' if DRY else ''))
        if DRY:
            continue
        code, out, err = br('update', bid, '--description-file', path)
        if code:
            raise SystemExit('br update %s failed: %s' % (pid, err))
        assert show(bid)['description'] == new, '%s body mismatch after update' % pid
        journal({'bead': pid, 'br': bid, 'updated_fields': ['description'], 'body_file': 'LEAD/%s.md' % pid, 'why': why})
    for child, parent, finding, what in EDGES:
        print('edge %s -> %s (%s)%s' % (child, parent, finding, ' (dry run)' if DRY else ''))
        if DRY:
            continue
        code, out, err = br('dep', 'add', BR[child], BR[parent])
        row = {'bead': child, 'br': BR[child], 'edge_add': parent, 'edge_add_br': BR[parent], 'finding': finding,
               'provides': what}
        if code:
            row.update(declined=True, br_error=err[:400])
            print('  declined:', err[:400])
        journal(row)
    for pid, p, why in PRIORITY:
        print('priority %s -> P%d%s' % (pid, p, ' (dry run)' if DRY else ''))
        if DRY:
            continue
        before = show(BR[pid])['priority']
        code, out, err = br('update', BR[pid], '-p', str(p))
        if code:
            raise SystemExit('br update -p %s failed: %s' % (pid, err))
        assert show(BR[pid])['priority'] == p
        journal({'bead': pid, 'br': BR[pid], 'updated_fields': ['priority'], 'priority_before': before,
                 'priority_after': p, 'why': why})


if __name__ == '__main__':
    main()
