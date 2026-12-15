#!/usr/bin/env python3
"""Deterministic unit, metamorphic, and negative tests for BD-075 COS staging probe.

Runs `python3 -I scripts/bd075_cos_staging_probe.py` against synthetic SQLite fixtures
(explicitly labelled `synthetic_unit_fixture`; never represents live PUDL counts).
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import unittest

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SCRIPT_PATH = os.path.join(REPO_ROOT, "scripts", "bd075_cos_staging_probe.py")

DURATION_DDL = """
CREATE TABLE annual_cost_of_service_based_analysis_schedule_700_duration (
    entity_id TEXT,
    filing_name TEXT,
    publication_time TEXT,
    start_date TEXT,
    end_date TEXT,
    operating_and_maintenance_expenses TEXT,
    depreciation_expense TEXT,
    afudc_depreciation TEXT,
    amortization_of_deferred_earnings TEXT,
    total_return TEXT,
    income_tax_allowance TEXT,
    total_cost_of_service TEXT
)
"""

INSTANT_DDL = """
CREATE TABLE annual_cost_of_service_based_analysis_schedule_700_instant (
    entity_id TEXT,
    filing_name TEXT,
    publication_time TEXT,
    date TEXT,
    rate_base TEXT
)
"""


def build_db(path: str, dur_rows: list[tuple], inst_rows: list[tuple]) -> str:
    Path(path).touch(exist_ok=False)
    conn = sqlite3.connect(path)
    try:
        conn.execute(DURATION_DDL)
        conn.execute(INSTANT_DDL)
        conn.executemany(
            "INSERT INTO annual_cost_of_service_based_analysis_schedule_700_duration VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
            dur_rows,
        )
        conn.executemany(
            "INSERT INTO annual_cost_of_service_based_analysis_schedule_700_instant VALUES (?,?,?,?,?)",
            inst_rows,
        )
        conn.commit()
    finally:
        conn.close()
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        h.update(fh.read())
    return h.hexdigest()


def invoke_probe(
    db_path: str, release_tag: str = "v2026.11.0", expected_sha: str | None = None,
    *, omit_label: bool = False, out: str | None = None,
) -> subprocess.CompletedProcess[str]:
    cmd = [
        sys.executable,
        "-I",
        SCRIPT_PATH,
        "--sqlite",
        db_path,
        "--release-tag",
        release_tag,
    ]
    if not omit_label:
        cmd.extend(["--evidence-class", "synthetic_unit_fixture"])
    if out is not None:
        cmd.extend(["--out", out])
    if expected_sha is not None:
        cmd.extend(["--expected-sqlite-sha256", expected_sha])
    return subprocess.run(cmd, capture_output=True, text=True, check=False, timeout=30)


class Bd075CosStagingProbeTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.mkdtemp(prefix="fpline-bd075-test-")

    def _standard_rows(self):
        dur = [
            # 2023 C000001: earlier complete row (within $1: sum=100.50 vs L9=100.00 -> r=+0.50)
            ("C000001", "f_2023_v1", "2024-04-18T12:00:00Z", "2023-01-01", "2023-12-31",
             "40.00", "20.00", "5.00", "5.50", "20.00", "10.00", "100.00"),
            # 2023 C000001: later INCOMPLETE filing (NULL L8) -> must NOT displace earlier complete!
            ("C000001", "f_2023_v2_inc", "2024-05-01T12:00:00Z", "2023-01-01", "2023-12-31",
             "40.00", "20.00", "5.00", "5.50", "20.00", None, "100.00"),
            # 2023 C000002: duplicate_instant_join -> excluded!
            ("C000002", "f_2023_dup", "2024-04-18T12:00:00Z", "2023-01-01", "2023-12-31",
             "10", "10", "10", "10", "10", "10", "60"),
            # 2023 C000003: cross_year_duration -> excluded!
            ("C000003", "f_2023_xyear", "2024-04-18T12:00:00Z", "2022-07-01", "2023-06-30",
             "10", "10", "10", "10", "10", "10", "60"),
            # 2024 C000004: two complete publications at SAME timestamp -> tie-break by filing_name (f_b > f_a),
            # f_b has residual +2.50 (> $1) whereas f_a had 0.00.
            ("C000004", "f_2024_a", "2025-04-18T12:00:00Z", "2024-01-01", "2024-12-31",
             "10", "10", "10", "10", "10", "10", "60"),
            ("C000004", "f_2024_b", "2025-04-18T12:00:00Z", "2024-01-01", "2024-12-31",
             "12.50", "10", "10", "10", "10", "10", "60"),
            # 2025 C000005: exact $1 boundary (r = -1.00 -> within $1)
            ("C000005", "f_2025_v1", "2026-04-18T12:00:00Z", "2025-01-01", "2025-12-31",
             "10", "10", "10", "10", "10", "10", "61"),
            # 2025 C000006: missing instant match -> excluded!
            ("C000006", "f_2025_noinst", "2026-04-18T12:00:00Z", "2025-01-01", "2025-12-31",
             "10", "10", "10", "10", "10", "10", "60"),
        ]
        inst = [
            ("C000001", "f_2023_v1", "2024-04-18T12:00:00Z", "2023-12-31", "500"),
            ("C000001", "f_2023_v2_inc", "2024-05-01T12:00:00Z", "2023-12-31", "500"),
            # Two duplicate instant rows for C000002
            ("C000002", "f_2023_dup", "2024-04-18T12:00:00Z", "2023-12-31", "500"),
            ("C000002", "f_2023_dup", "2024-04-18T12:00:00Z", "2023-12-31", "501"),
            ("C000003", "f_2023_xyear", "2024-04-18T12:00:00Z", "2023-06-30", "500"),
            ("C000004", "f_2024_a", "2025-04-18T12:00:00Z", "2024-12-31", "500"),
            ("C000004", "f_2024_b", "2025-04-18T12:00:00Z", "2024-12-31", "500"),
            ("C000005", "f_2025_v1", "2026-04-18T12:00:00Z", "2025-12-31", "500"),
        ]
        return dur, inst

    def test_duplicate_instant_latest_incomplete_cross_year_and_tiebreak(self) -> None:
        dur, inst = self._standard_rows()
        db_path = os.path.join(self.tmp, "f71_synth.sqlite")
        sha = build_db(db_path, dur, inst)

        # Execute twice under python3 -I and verify bit-identical output & selection digest.
        p1 = invoke_probe(db_path, "v2026.11.0", sha)
        p2 = invoke_probe(db_path, "v2026.11.0", sha)
        self.assertEqual(p1.returncode, 0, p1.stderr)
        self.assertEqual(p2.returncode, 0, p2.stderr)
        self.assertEqual(p1.stdout, p2.stdout, "probe rerun must be bit-identical")

        out = json.loads(p1.stdout)
        self.assertFalse(out["is_oracle"])
        self.assertEqual(out["cos_shadow_mode"], "screen-only")
        self.assertEqual(out["evidence_class"], "synthetic_unit_fixture")
        self.assertEqual(out["sqlite_sha256"], sha)
        self.assertEqual(out["historical_f71_hypotheses"]["2023"]["status"], "HYP")

        # 2023: only C000001 (v1 selected; v2 incomplete excluded; C000002 dup & C000003 cross-year excluded).
        y23 = out["years"]["2023"]
        self.assertEqual(y23["complete_cid_count"], 1)
        self.assertEqual(y23["within_1_usd_count"], 1)
        self.assertEqual(y23["selected_keys"][0]["filing_name"], "f_2023_v1")

        # 2024: C000004 tie-breaks on filing_name -> f_2024_b selected (residual +2.50 -> outside $1).
        y24 = out["years"]["2024"]
        self.assertEqual(y24["complete_cid_count"], 1)
        self.assertEqual(y24["within_1_usd_count"], 0)
        self.assertEqual(y24["selected_keys"][0]["filing_name"], "f_2024_b")

        # 2025: C000005 residual -1.00 is within $1; C000006 missing instant excluded.
        y25 = out["years"]["2025"]
        self.assertEqual(y25["complete_cid_count"], 1)
        self.assertEqual(y25["within_1_usd_count"], 1)

        reasons = {e["entity_id"]: e["reason"] for e in out["exclusions"]}
        self.assertEqual(reasons["C000001"], "incomplete_amounts")
        self.assertEqual(reasons["C000002"], "duplicate_instant_join")
        self.assertEqual(reasons["C000003"], "cross_year_duration")
        self.assertEqual(reasons["C000006"], "missing_instant_match")

    def test_row_order_invariance(self) -> None:
        dur, inst = self._standard_rows()
        db_a = os.path.join(self.tmp, "order_a.sqlite")
        db_b = os.path.join(self.tmp, "order_b.sqlite")
        build_db(db_a, dur, inst)
        build_db(db_b, list(reversed(dur)), list(reversed(inst)))
        out_a = json.loads(invoke_probe(db_a).stdout)
        out_b = json.loads(invoke_probe(db_b).stdout)
        self.assertEqual(out_a["selection_sha256"], out_b["selection_sha256"])
        self.assertEqual(out_a["years"], out_b["years"])
        self.assertEqual(out_a["exclusions"], out_b["exclusions"])

    def test_negative_wrong_digest_and_unpinned_release_refused(self) -> None:
        dur, inst = self._standard_rows()
        db_path = os.path.join(self.tmp, "neg.sqlite")
        build_db(db_path, dur, inst)

        bad_sha = invoke_probe(db_path, "v2026.11.0", "0" * 64)
        self.assertEqual(bad_sha.returncode, 3)
        self.assertIn("SHA-256 mismatch", bad_sha.stderr)

        nightly = invoke_probe(db_path, "nightly")
        self.assertEqual(nightly.returncode, 3)
        self.assertIn("unpinned", nightly.stderr)

    def test_exact_dollar_boundary_and_non_finite_exclusion(self) -> None:
        dur = [
            # Exact +1.00 -> within $1
            ("C000101", "f1", "2024-04-18T12:00:00Z", "2023-01-01", "2023-12-31",
             "10.00", "10.00", "0", "0", "10.00", "1.00", "30.00"),
            # Exact +1.0001 -> OUTSIDE $1 (exact Decimal, no float slop)
            ("C000102", "f2", "2024-04-18T12:00:00Z", "2023-01-01", "2023-12-31",
             "10.00", "10.00", "0", "0", "10.00", "1.0001", "30.00"),
            # Non-finite NaN string -> excluded as incomplete_amounts
            ("C000103", "f3", "2024-04-18T12:00:00Z", "2023-01-01", "2023-12-31",
             "NaN", "10.00", "0", "0", "10.00", "0", "20.00"),
            # Invalid calendar date 2023-02-30 -> excluded as invalid_period_dates
            ("C000104", "f4", "2024-04-18T12:00:00Z", "2023-02-30", "2023-12-31",
             "10.00", "10.00", "0", "0", "10.00", "0", "30.00"),
            # Duplicate duration key -> both excluded as duplicate_duration_join
            ("C000105", "f5", "2024-04-18T12:00:00Z", "2023-01-01", "2023-12-31",
             "10.00", "10.00", "0", "0", "10.00", "0", "30.00"),
            ("C000105", "f5", "2024-04-18T12:00:00Z", "2023-01-01", "2023-12-31",
             "10.00", "10.00", "0", "0", "10.00", "0", "30.00"),
        ]
        inst = [
            ("C000101", "f1", "2024-04-18T12:00:00Z", "2023-12-31", "100"),
            ("C000102", "f2", "2024-04-18T12:00:00Z", "2023-12-31", "100"),
            ("C000103", "f3", "2024-04-18T12:00:00Z", "2023-12-31", "100"),
            ("C000104", "f4", "2024-04-18T12:00:00Z", "2023-12-31", "100"),
            ("C000105", "f5", "2024-04-18T12:00:00Z", "2023-12-31", "100"),
        ]
        db_path = os.path.join(self.tmp, "boundary.sqlite")
        build_db(db_path, dur, inst)
        res = invoke_probe(db_path)
        self.assertEqual(res.returncode, 0, res.stderr)
        out = json.loads(res.stdout)
        y23 = out["years"]["2023"]
        self.assertEqual(y23["complete_cid_count"], 2)
        self.assertEqual(y23["within_1_usd_count"], 1)
        by_cid = {k["entity_id"]: k for k in y23["selected_keys"]}
        self.assertTrue(by_cid["C000101"]["within_1_usd"])
        self.assertFalse(by_cid["C000102"]["within_1_usd"])
        reasons = {e["entity_id"]: e["reason"] for e in out["exclusions"]}
        self.assertEqual(reasons["C000103"], "incomplete_amounts")
        self.assertEqual(reasons["C000104"], "invalid_period_dates")
        self.assertEqual(reasons["C000105"], "duplicate_duration_join")

    def test_subcent_residual_survives_cancellation_at_the_dollar_boundary(self):
        # A small amount in line 8 must survive subtracting the reported total.
        rows, inst = [], []
        for cid, fraction in (("C000201", "1.000000000000000000001"),
                              ("C000202", "-1.000000000000000000001"), ("C000203", "1.00")):
            key = (cid, "schedule_700", "2026-04-18T12:00:00Z")
            rows.append((*key, "2025-01-01", "2025-12-31", "250000000", "0", "0", "0",
                         "0", fraction, "250000000"))
            inst.append((*key, "2025-12-31", "400000000"))
        path = os.path.join(self.tmp, "rounding.sqlite")
        sha = build_db(path, rows, inst)
        result = invoke_probe(path, expected_sha=sha)
        self.assertEqual(result.returncode, 0, result.stderr)
        year = json.loads(result.stdout)["years"]["2025"]
        self.assertEqual(year["within_1_usd_count"], 1)
        self.assertEqual([r["residual_usd"] for r in year["selected_keys"]],
                         ["1.000000000000000000001", "-1.000000000000000000001", "1"])

    def test_live_label_needs_a_pin_and_existing_archive_cannot_be_overwritten(self):
        path = os.path.join(self.tmp, "retained.sqlite")
        sha = build_db(path, *self._standard_rows())
        for options, message in ((dict(omit_label=True), "requires --expected-sqlite-sha256"),
                                 (dict(out=path), "File exists")):
            result = invoke_probe(path, **options)
            self.assertEqual(result.returncode, 3, result.stderr)
            self.assertIn(message, result.stderr)
            self.assertFalse(result.stdout)
            self.assertEqual(hashlib.sha256(Path(path).read_bytes()).hexdigest(), sha)

    def test_missing_line_cannot_be_silently_filled_from_a_different_column(self):
        path = os.path.join(self.tmp, "no_line_8.sqlite")
        conn = sqlite3.connect(path)
        try:
            conn.execute(DURATION_DDL.replace("income_tax_allowance", "other_allowance"))
            conn.execute(INSTANT_DDL)
        finally:
            conn.close()
        result = invoke_probe(path)
        self.assertEqual(result.returncode, 3)
        self.assertIn("missing required Page 700 column for L8", result.stderr)
        self.assertFalse(result.stdout)

    def test_a_live_write_transaction_is_outside_the_main_file_digest(self):
        path = os.path.join(self.tmp, "in_progress.sqlite")
        build_db(path, *self._standard_rows())
        conn = sqlite3.connect(path)
        try:
            conn.execute("UPDATE annual_cost_of_service_based_analysis_schedule_700_duration "
                         "SET total_cost_of_service = '500000'")
            result = invoke_probe(path)
            self.assertEqual(result.returncode, 3)
            self.assertIn("standalone SQLite archive", result.stderr)
            self.assertFalse(result.stdout)
        finally:
            conn.close()


if __name__ == "__main__":
    if sys.argv[1:] == ["--require-all"]:
        tests = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
        expected = tests.countTestCases()
        outcome = unittest.TextTestRunner(verbosity=2).run(tests)
        if expected < 8 or outcome.testsRun != expected or outcome.skipped or not outcome.wasSuccessful():
            sys.exit("BD-075 requires every staging probe control")
    else:
        unittest.main()
