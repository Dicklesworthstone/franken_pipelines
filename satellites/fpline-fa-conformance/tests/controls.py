"""Admission policy regressions, independent of FA installation."""
import concurrent.futures
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tests/e2e"))
from fa_conformance_harness import ROWS, admission, fit_trigger, probe, scale_trigger
from fa_process import persist


class Controls(unittest.TestCase):
    def test_probe_unreachable_reports_not_run(self):
        self.assertEqual(probe({"fa": "a", "fad": None}, {"fa": "a", "fad": "b"}), "fa_unreachable")

    def test_pin_mismatch_reports_not_run(self):
        pins = {"fa": "a", "fad": "b"}
        self.assertEqual(probe(dict(pins, fa="c"), pins), "pin_mismatch")
        self.assertIsNone(probe(pins, pins))

    def test_incomplete_matrix_never_admits(self):
        states = {r: {"verdict": "PASS"} for r in ROWS[:-1]}
        self.assertEqual(admission(states), "NOT-RUN")
        states[ROWS[-1]] = {"verdict": "NOT-RUN"}
        self.assertEqual(admission(states), "NOT-RUN")
        states[ROWS[-1]] = {"verdict": "PASS"}
        self.assertEqual(admission(states), "PASS")
        states[ROWS[0]] = {"verdict": "FAIL"}
        self.assertEqual(admission(states), "FAIL")

    def test_kill_scale_threshold(self):
        self.assertIsNone(scale_trigger([2_100_000_000] * 9999))
        self.assertFalse(scale_trigger([1_900_000_000] * 10000))
        self.assertFalse(scale_trigger([2_000_000_000] * 9900 + [2_100_000_000] * 100))
        self.assertTrue(scale_trigger([2_100_000_000] * 101 + [1_900_000_000] * 9899))

    def test_chart_import_refused_maps_kill_fit(self):
        self.assertIsNone(fit_trigger(None))
        self.assertIsNone(fit_trigger(True))
        self.assertEqual(fit_trigger(False), "management_chart_with_mapped_ferc_account")

    def test_concurrent_dispatch_has_only_one_winner(self):
        path = Path(tempfile.mkdtemp(prefix="fpl-dispatch-")) / "slot.pending"

        def claim(i):
            try:
                persist(path, bytes([i]))
                return i
            except FileExistsError:
                return None

        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as executor:
            winners = [i for i in executor.map(claim, range(8)) if i is not None]
        self.assertEqual(winners, list(path.read_bytes()))
        self.assertEqual(len(winners), 1)
        self.assertIsNone(claim(10))


if __name__ == "__main__":
    unittest.main()
