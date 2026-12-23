"""Tests for planning/tools/beads_check.py (BD-1045): four-digit plan ids and beads without a plan id.

Run from the repository root:  python3 -m unittest discover -s planning/tools/tests -p 'test_*.py'
"""
import importlib.util
import json
import re
import tempfile
import unittest

import beads_fixture as fx

spec = importlib.util.spec_from_file_location('beads_check', fx.TOOL)
bc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bc)


class Patterns(unittest.TestCase):
    def test_plan_id_accepts_three_or_more_digits(self):
        for good in ['BD-001', 'BD-999', 'BD-1000', 'BD-1045', 'BD-12345']:
            self.assertTrue(re.fullmatch(bc.PID, good), good)
        for bad in ['BD-12', 'BD-1a00', 'bd-1045', 'BD-', 'BD-1045x']:
            self.assertFalse(re.fullmatch(bc.PID, bad), bad)

    def test_references_are_whole_tokens(self):
        text = 'See BD-1005, BD-077 and BD-10005x; fpl-bd-1005-km9n and fpl-bd-077-ab1 but not fpl-bd-77-ab1.'
        self.assertEqual(bc.PID_RE.findall(text), ['BD-1005', 'BD-077'])
        self.assertEqual(bc.BRID_RE.findall(text), ['fpl-bd-1005-km9n', 'fpl-bd-077-ab1'])


class Constructed(unittest.TestCase):
    def run_export(self, beads, *args):
        with tempfile.TemporaryDirectory(prefix='bd1045-') as tmp:
            rc, out, err = fx.run_tool(fx.write_tree(tmp, beads), *args)
        self.assertEqual((rc, err), (0, ''), out)
        return fx.parse(out)

    def test_golden_findings(self):
        summary, lines = self.run_export(fx.standard_export())
        self.assertEqual(summary, fx.GOLDEN_SUMMARY)
        self.assertEqual(lines, fx.GOLDEN_LINES)

    def test_four_digit_external_refs_are_mapped(self):
        with tempfile.TemporaryDirectory(prefix='bd1045-') as tmp:
            fx.write_tree(tmp, fx.standard_export())
            bc_jsonl, bc_map = bc.JSONL, bc.MAP
            try:
                bc.JSONL, bc.MAP = f'{tmp}/.beads/issues.jsonl', f'{tmp}/planning/beads/BD_TO_BR.json'
                _, m, inv = bc.load()
            finally:
                bc.JSONL, bc.MAP = bc_jsonl, bc_map
        self.assertEqual(m['BD-1003'], 'fpl-bd-1003-cccc')
        self.assertEqual(inv['fpl-bd-1006-ffff'], 'BD-1006')
        self.assertNotIn('fpl-xyz1', inv)

    def test_dependency_without_plan_id_is_named_by_br_id(self):
        # Before the fix this raised KeyError: 'fpl-xyz1'.
        _, lines = self.run_export(fx.standard_export())
        self.assertIn('BD-1004 | X upstream not named fpl-xyz1', lines)
        self.assertFalse(any(l.startswith('BD-1003 ') for l in lines))  # names fpl-xyz1, so clean

    def test_unknown_four_digit_reference_is_reported(self):
        _, lines = self.run_export(fx.standard_export())
        self.assertTrue(any(l.startswith('BD-1005 | X unknown BD-4321,fpl-bd-1777-zzzz') for l in lines), lines)

    def test_beads_without_plan_id_keep_separate_rows(self):
        # The old tool keyed both under '?', so one bead's findings hid the other's.
        beads = fx.standard_export()
        beads[2] = fx.bead('fpl-xyz1', None, skip=['Scope'])
        summary, lines = self.run_export(beads)
        self.assertEqual(summary['checked'], len(beads))
        self.assertIn('fpl-xyz1 | S missing scope', lines)
        self.assertIn('fpl-xyz2 | S missing provenance', lines)

    def test_bead_filter_accepts_four_digit_ids(self):
        summary, lines = self.run_export(fx.standard_export(), 'BD-1004', 'BD-101')
        self.assertEqual(summary['checked'], 2)
        self.assertEqual(lines, ['BD-1004 | X upstream not named fpl-xyz1'])

    def test_renumbering_three_to_four_digits_keeps_findings(self):
        base_summary, base_lines = self.run_export(fx.standard_export())
        summary, lines = self.run_export(fx.renumber(fx.standard_export(), fx.RENUMBER))
        rename = lambda s: fx.renumber(s, fx.RENUMBER)
        self.assertEqual(summary, rename(base_summary))
        self.assertEqual(sorted(lines), sorted(rename(base_lines)))

    def test_reordering_the_export_keeps_findings(self):
        base_summary, base_lines = self.run_export(fx.standard_export())
        summary, lines = self.run_export(list(reversed(fx.standard_export())))
        self.assertEqual(sorted(summary.pop('roots')), sorted(base_summary.pop('roots')))
        self.assertEqual((summary, lines), (base_summary, base_lines))


if __name__ == '__main__':
    unittest.main()
