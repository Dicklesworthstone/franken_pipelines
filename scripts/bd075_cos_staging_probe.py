#!/usr/bin/env python3
"""BD-075: Archived `python3 -I` exploratory COS staging probe (F71).

Reproduces F71's Page 700 duration/instant join and last-complete policy over a
digest-pinned PUDL `ferc6_xbrl.sqlite` staging database using exact `Decimal`
arithmetic (zero float rounding, pure Python 3 stdlib).

Binding constraints (B7 FINAL D-11 / F71):
- Historical unarchived counts (176/141, 171/135, 169/145 for 2023-2025) remain
  [HYP] until a saved rerun against pinned downloaded PUDL bytes.
- PUDL is staging-only and NEVER acts as a gate oracle or alters GATE-TRF-01's
  >= 95% complete within $1 threshold (`CosShadow` remains `screen-only`).
- Selected `(entity_id, publication_time, filing_name)` keys and exclusions are
  emitted deterministically by digest as a cohort-enumeration input for BD-118.
"""

from __future__ import annotations

import argparse
import datetime
from decimal import Decimal, InvalidOperation, localcontext
import hashlib
import json
import os
import re
import sqlite3
import sys
from typing import Any
from urllib.parse import quote as url_quote

DURATION_TABLE = "annual_cost_of_service_based_analysis_schedule_700_duration"
INSTANT_TABLE = "annual_cost_of_service_based_analysis_schedule_700_instant"

# Exact F71 historical working figures — strictly labelled HYP until saved live rerun.
F71_HISTORICAL_HYP: dict[str, dict[str, Any]] = {
    "2023": {"complete_cids": 176, "within_1_usd": 141, "status": "HYP"},
    "2024": {"complete_cids": 171, "within_1_usd": 135, "status": "HYP"},
    "2025": {"complete_cids": 169, "within_1_usd": 145, "status": "HYP"},
}

LINE_COLUMN_CANDIDATES: dict[str, tuple[str, ...]] = {
    "L1": (
        "operating_and_maintenance_expenses",
        "operating_expenses",
        "line_1_operating_and_maintenance",
        "l1",
    ),
    "L2": (
        "depreciation_expense",
        "depreciation",
        "line_2_depreciation",
        "l2",
    ),
    "L3": (
        "afudc_depreciation",
        "depreciation_afudc",
        "line_3_afudc_depreciation",
        "l3",
    ),
    "L4": (
        "amortization_of_deferred_earnings",
        "deferred_earnings_amortization",
        "line_4_amortization_deferred_earnings",
        "l4",
    ),
    "L7c": (
        "total_return",
        "return_total",
        "line_7c_total_return",
        "l7c",
    ),
    "L8": (
        "income_tax_allowance",
        "income_tax",
        "line_8_income_tax_allowance",
        "l8",
    ),
    "L9": (
        "total_cost_of_service",
        "filed_total_cost_of_service",
        "line_9_total_cost_of_service",
        "l9",
    ),
}

RELEASE_TAG_RE = re.compile(r"^v(20\d{2})\.(\d{1,2})\.(\d+)$")
ISO_DATE_RE = re.compile(r"^(\d{4})-(\d{2})-(\d{2})$")
SHA256_HEX_RE = re.compile(r"^[0-9a-f]{64}$")


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        while True:
            chunk = fh.read(1 << 20)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def validate_release_tag(tag: str) -> None:
    low = tag.strip().lower()
    if any(tok in low for tok in ("nightly", "latest", "dev", "main", "master", "snapshot")):
        raise ValueError(f"unpinned or mutable PUDL release tag refused: {tag!r}")
    m = RELEASE_TAG_RE.match(tag.strip())
    if not m:
        raise ValueError(f"PUDL release tag must match vYYYY.M.P, got: {tag!r}")
    month = int(m.group(2))
    if not (1 <= month <= 12):
        raise ValueError(f"invalid release month {month} in tag {tag!r}")


def parse_iso_date(raw: Any) -> tuple[int, int, int] | None:
    if not isinstance(raw, str):
        return None
    m = ISO_DATE_RE.match(raw.strip())
    if not m:
        return None
    y, mo, d = int(m.group(1)), int(m.group(2)), int(m.group(3))
    try:
        datetime.date(y, mo, d)
    except ValueError:
        return None
    return (y, mo, d)


def parse_exact_decimal(raw: Any) -> Decimal | None:
    if raw is None or isinstance(raw, bool):
        return None
    try:
        dec = Decimal(str(raw).strip())
    except (InvalidOperation, ValueError):
        return None
    if not dec.is_finite():
        return None
    return dec


def page700_residual(amounts: dict[str, Decimal]) -> str:
    # Decimal construction is exact, but the default precision can round a
    # residual across the one-dollar boundary before the last subtraction.
    terms = [amounts[k] for k in ("L1", "L2", "L3", "L4", "L7c", "L8")]
    terms.append(amounts["L9"].copy_negate())
    nonzero = [v for v in terms if v]
    if not nonzero:
        return "0"
    with localcontext() as ctx:
        # Cover every decimal position plus one carry for seven signed terms.
        ctx.prec = max(28, 2 + max(v.adjusted() for v in nonzero)
                       - min(v.as_tuple().exponent for v in nonzero))
        residual = sum(nonzero, Decimal(0))
        return format(residual.normalize(), "f") if residual else "0"


def resolve_column_map(
    dur_cols: set[str], inst_cols: set[str]
) -> dict[str, tuple[str, str]]:
    """Resolve each of the 7 Page 700 lines to `(table_tag, column_name)`."""
    resolved: dict[str, tuple[str, str]] = {}
    for line, candidates in LINE_COLUMN_CANDIDATES.items():
        found: tuple[str, str] | None = None
        for col in candidates:
            if col in dur_cols:
                found = ("duration", col)
                break
            if col in inst_cols:
                found = ("instant", col)
                break
        if found is None:
            raise ValueError(
                f"missing required Page 700 column for {line}; tried {candidates}"
            )
        resolved[line] = found
    return resolved


def run_probe(
    sqlite_path: str,
    release_tag: str,
    expected_sqlite_sha256: str | None = None,
    target_years: tuple[int, ...] = (2023, 2024, 2025),
    evidence_class: str = "live_pinned_pudl",
) -> dict[str, Any]:
    validate_release_tag(release_tag)
    if evidence_class not in ("live_pinned_pudl", "synthetic_unit_fixture"):
        raise ValueError(f"invalid evidence_class: {evidence_class!r}")
    if evidence_class == "live_pinned_pudl" and not expected_sqlite_sha256:
        raise ValueError("live staging requires --expected-sqlite-sha256")
    if not os.path.isfile(sqlite_path):
        raise FileNotFoundError(f"SQLite staging database not found: {sqlite_path}")

    actual_sqlite_sha = sha256_file(sqlite_path)
    if expected_sqlite_sha256 is not None:
        exp = expected_sqlite_sha256.strip().lower()
        if exp.startswith("sha256:"):
            exp = exp[7:]
        if not SHA256_HEX_RE.match(exp):
            raise ValueError(f"malformed expected_sqlite_sha256: {expected_sqlite_sha256!r}")
        if actual_sqlite_sha != exp:
            raise ValueError(
                f"SQLite SHA-256 mismatch: expected {exp}, observed {actual_sqlite_sha}"
            )

    script_sha = sha256_file(os.path.abspath(__file__))

    uri_path = url_quote(os.path.abspath(sqlite_path), safe="/:")
    # Only the archived main database is pinned. Never mix in a local WAL.
    for suffix in ("-wal", "-journal"):
        if os.path.isfile(sqlite_path + suffix) and os.path.getsize(sqlite_path + suffix):
            raise ValueError("expected a standalone SQLite archive without a journal")
    conn = sqlite3.connect(f"file:{uri_path}?mode=ro&immutable=1", uri=True)
    conn.row_factory = sqlite3.Row
    try:
        cur = conn.cursor()
        tables = {
            r[0]
            for r in cur.execute(
                "SELECT name FROM sqlite_master WHERE type IN ('table','view')"
            ).fetchall()
        }
        for req_tbl in (DURATION_TABLE, INSTANT_TABLE):
            if req_tbl not in tables:
                raise ValueError(f"required PUDL table missing: {req_tbl}")

        dur_cols = {
            r[1] for r in cur.execute(f"PRAGMA table_info({DURATION_TABLE})").fetchall()
        }
        inst_cols = {
            r[1] for r in cur.execute(f"PRAGMA table_info({INSTANT_TABLE})").fetchall()
        }
        for req_c in ("entity_id", "filing_name", "publication_time", "start_date", "end_date"):
            if req_c not in dur_cols:
                raise ValueError(f"{DURATION_TABLE} missing required join column `{req_c}`")
        for req_c in ("entity_id", "filing_name", "publication_time", "date"):
            if req_c not in inst_cols:
                raise ValueError(f"{INSTANT_TABLE} missing required join column `{req_c}`")

        col_map = resolve_column_map(dur_cols, inst_cols)

        # Index instant rows by exact F71 join key (entity_id, filing_name, publication_time, date).
        inst_index: dict[tuple[str, str, str, str], list[dict[str, Any]]] = {}
        for row in cur.execute(f"SELECT rowid AS _rowid, * FROM {INSTANT_TABLE}").fetchall():
            d = dict(row)
            key = (
                str(d["entity_id"] or "").strip(),
                str(d["filing_name"] or "").strip(),
                str(d["publication_time"] or "").strip(),
                str(d["date"] or "").strip(),
            )
            inst_index.setdefault(key, []).append(d)

        dur_rows_all = [
            dict(row)
            for row in cur.execute(f"SELECT rowid AS _rowid, * FROM {DURATION_TABLE}").fetchall()
        ]
        dur_key_counts: dict[tuple[str, str, str, str], int] = {}
        for d in dur_rows_all:
            dk = (
                str(d["entity_id"] or "").strip(),
                str(d["filing_name"] or "").strip(),
                str(d["publication_time"] or "").strip(),
                str(d["end_date"] or "").strip(),
            )
            dur_key_counts[dk] = dur_key_counts.get(dk, 0) + 1

        target_year_set = set(target_years)
        exclusions: list[dict[str, Any]] = []
        # Complete candidates keyed by (report_year, entity_id) -> list of eligible tuples.
        candidates: dict[tuple[int, str], list[dict[str, Any]]] = {}

        for d in dur_rows_all:
            rowid = d["_rowid"]
            entity_id = str(d["entity_id"] or "").strip()
            filing_name = str(d["filing_name"] or "").strip()
            pub_time = str(d["publication_time"] or "").strip()
            start_raw = d["start_date"]
            end_raw = d["end_date"]
            locator = f"{DURATION_TABLE}:rowid={rowid}:{entity_id}:{filing_name}"

            if not entity_id or not filing_name or not pub_time:
                exclusions.append(
                    {
                        "entity_id": entity_id,
                        "filing_name": filing_name,
                        "locator": locator,
                        "publication_time": pub_time,
                        "reason": "missing_join_key",
                        "report_year": None,
                    }
                )
                continue

            start_ymd = parse_iso_date(start_raw)
            end_ymd = parse_iso_date(end_raw)
            if start_ymd is None or end_ymd is None or start_ymd > end_ymd:
                exclusions.append(
                    {
                        "entity_id": entity_id,
                        "filing_name": filing_name,
                        "locator": locator,
                        "publication_time": pub_time,
                        "reason": "invalid_period_dates",
                        "report_year": None,
                    }
                )
                continue

            if start_ymd[0] != end_ymd[0]:
                exclusions.append(
                    {
                        "entity_id": entity_id,
                        "filing_name": filing_name,
                        "locator": locator,
                        "publication_time": pub_time,
                        "reason": "cross_year_duration",
                        "report_year": end_ymd[0],
                    }
                )
                continue

            report_year = end_ymd[0]
            if report_year not in target_year_set:
                continue

            join_key = (entity_id, filing_name, pub_time, str(end_raw).strip())
            if dur_key_counts.get(join_key, 0) > 1:
                exclusions.append(
                    {
                        "entity_id": entity_id,
                        "filing_name": filing_name,
                        "locator": locator,
                        "publication_time": pub_time,
                        "reason": "duplicate_duration_join",
                        "report_year": report_year,
                    }
                )
                continue
            matches = inst_index.get(join_key, [])
            if len(matches) == 0:
                exclusions.append(
                    {
                        "entity_id": entity_id,
                        "filing_name": filing_name,
                        "locator": locator,
                        "publication_time": pub_time,
                        "reason": "missing_instant_match",
                        "report_year": report_year,
                    }
                )
                continue
            if len(matches) > 1:
                exclusions.append(
                    {
                        "entity_id": entity_id,
                        "filing_name": filing_name,
                        "locator": locator,
                        "publication_time": pub_time,
                        "reason": "duplicate_instant_join",
                        "report_year": report_year,
                    }
                )
                continue

            inst_row = matches[0]
            amounts: dict[str, Decimal] = {}
            missing_lines: list[str] = []
            for line, (tbl_tag, col) in col_map.items():
                src = d if tbl_tag == "duration" else inst_row
                val = parse_exact_decimal(src.get(col))
                if val is None:
                    missing_lines.append(line)
                else:
                    amounts[line] = val

            if missing_lines:
                exclusions.append(
                    {
                        "entity_id": entity_id,
                        "filing_name": filing_name,
                        "locator": locator,
                        "missing_lines": sorted(missing_lines),
                        "publication_time": pub_time,
                        "reason": "incomplete_amounts",
                        "report_year": report_year,
                    }
                )
                continue

            residual = page700_residual(amounts)
            within_1 = Decimal(residual).copy_abs() <= Decimal("1")
            candidates.setdefault((report_year, entity_id), []).append(
                {
                    "entity_id": entity_id,
                    "filing_name": filing_name,
                    "locator": locator,
                    "publication_time": pub_time,
                    "residual_usd": residual,
                    "within_1_usd": within_1,
                }
            )
    finally:
        conn.close()

    # Deterministic exclusion ordering independent of SQLite physical row order.
    exclusions.sort(
        key=lambda e: (
            -1 if e["report_year"] is None else e["report_year"],
            e["entity_id"],
            e["publication_time"],
            e["filing_name"],
            e["reason"],
        )
    )

    years_out: dict[str, Any] = {}
    for yr in sorted(target_years):
        yr_str = str(yr)
        selected_keys: list[dict[str, Any]] = []
        yr_cids = sorted(cid for (y, cid) in candidates if y == yr)
        for cid in yr_cids:
            rows_for_cid = candidates[(yr, cid)]
            # Last-complete policy: maximize (publication_time, filing_name) deterministically.
            winner = max(
                rows_for_cid,
                key=lambda r: (r["publication_time"], r["filing_name"]),
            )
            selected_keys.append(
                {
                    "entity_id": winner["entity_id"],
                    "filing_name": winner["filing_name"],
                    "publication_time": winner["publication_time"],
                    "residual_usd": winner["residual_usd"],
                    "within_1_usd": winner["within_1_usd"],
                }
            )
        complete_n = len(selected_keys)
        within_n = sum(1 for k in selected_keys if k["within_1_usd"])
        pct_str = (
            f"{(Decimal(within_n) * Decimal(100) / Decimal(complete_n)).quantize(Decimal('0.01'))}"
            if complete_n > 0
            else "0.00"
        )
        hyp = F71_HISTORICAL_HYP.get(yr_str)
        diff_vs_hyp = (
            {
                "complete_cids_delta": complete_n - hyp["complete_cids"],
                "within_1_usd_delta": within_n - hyp["within_1_usd"],
            }
            if hyp is not None
            else None
        )
        years_out[yr_str] = {
            "complete_cid_count": complete_n,
            "diff_vs_f71_hyp": diff_vs_hyp,
            "meets_gate_trf_01_95pct_diagnostic": (
                complete_n > 0 and within_n * 100 >= complete_n * 95
            ),
            "selected_keys": selected_keys,
            "within_1_usd_count": within_n,
            "within_1_usd_pct": pct_str,
        }

    # Drop rowid-dependent locator suffix when computing content digest so row-order shuffling is bit-identical.
    canonical_exclusions = [
        {k: v for k, v in ex.items() if k != "locator"} for ex in exclusions
    ]
    payload: dict[str, Any] = {
        "cos_shadow_mode": "screen-only",
        "evidence_class": evidence_class,
        "exclusions": canonical_exclusions,
        "exclusions_with_locators": exclusions,
        "gate_trf_01_threshold_pct": "95.00",
        "historical_f71_hypotheses": F71_HISTORICAL_HYP,
        "is_oracle": False,
        "provenance_class": "staging_diagnostic_only",
        "pudl_release_tag": release_tag.strip(),
        "schema": "fpline.bd075.cos_staging_probe/1",
        "script_sha256": script_sha,
        "sqlite_sha256": actual_sqlite_sha,
        "years": years_out,
    }
    # Compute row-order-invariant selection digest over release, years, and canonical exclusions.
    digest_basis = json.dumps(
        {
            "exclusions": canonical_exclusions,
            "pudl_release_tag": payload["pudl_release_tag"],
            "years": years_out,
        },
        sort_keys=True,
        separators=(",", ":"),
    ).encode("utf-8")
    payload["selection_sha256"] = hashlib.sha256(digest_basis).hexdigest()
    return payload


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="BD-075 archived F71 COS staging probe over pinned PUDL ferc6_xbrl.sqlite."
    )
    parser.add_argument("--sqlite", required=True, help="Path to pinned ferc6_xbrl.sqlite")
    parser.add_argument("--release-tag", required=True, help="Pinned PUDL release tag (vYYYY.M.P)")
    parser.add_argument(
        "--expected-sqlite-sha256",
        default=None,
        help="Expected 64-hex SHA-256 of the SQLite file (required for live staging)",
    )
    parser.add_argument(
        "--evidence-class",
        default="live_pinned_pudl",
        choices=("live_pinned_pudl", "synthetic_unit_fixture"),
        help="Explicit provenance label (never mislabel synthetic fixtures as live)",
    )
    parser.add_argument("--out", default=None, help="Optional output JSON file path")
    args = parser.parse_args(argv)

    try:
        result = run_probe(
            sqlite_path=args.sqlite,
            release_tag=args.release_tag,
            expected_sqlite_sha256=args.expected_sqlite_sha256,
            evidence_class=args.evidence_class,
        )
    except (ValueError, OSError, sqlite3.Error) as exc:
        sys.stderr.write(f"bd075_cos_staging_probe refused: {exc}\n")
        return 3

    encoded = json.dumps(result, sort_keys=True, indent=2) + "\n"
    if args.out:
        os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
        try:
            with open(args.out, "x", encoding="utf-8") as fh:
                fh.write(encoded)
        except OSError as exc:
            sys.stderr.write(f"bd075_cos_staging_probe refused: {exc}\n")
            return 3
    sys.stdout.write(encoded)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
