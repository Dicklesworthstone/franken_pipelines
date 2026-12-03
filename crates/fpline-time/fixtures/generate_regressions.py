#!/usr/bin/env python3
"""Reproduce independent clock regression data from a pinned TZif file.

This is a developer regression generator, not the BD-265 oracle qualification
runner. It reads no fpline-time implementation and never executes candidate Rust.
Python's datetime and zoneinfo provide the civil/ISO and zone computations. The
repository's pre-existing testlog helper supplies BLAKE3 only.

By default all bytes must already match. --write creates missing outputs and
refuses to replace different existing bytes. A new TZ release needs new paths.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
from pathlib import Path
import runpy
import sys
from datetime import UTC, date, datetime, time, timedelta
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parent
ZONE_FILE = ROOT / "iana-2026c" / "America_Chicago.tzif"
ZONE_SHA256 = "feba326ebe88eac20017a718748c46c68469a1e7f5e7716dcb8f1d43a6e6f686"
UNIX_DATE = date(1970, 1, 1)
UNIX_TIME = datetime(1970, 1, 1, tzinfo=UTC)
DAY = timedelta(days=1)


def csv_bytes(header: list[str], rows: list[list[object]]) -> bytes:
    buffer = io.StringIO(newline="")
    writer = csv.writer(buffer, lineterminator="\n")
    writer.writerow(header)
    writer.writerows(rows)
    return buffer.getvalue().encode("ascii")


def epoch_seconds(value: datetime) -> int:
    # Subtract in UTC, not in the same ZoneInfo: same-zone subtraction describes
    # wall-clock elapsed time and would silently turn every gas day into 24 h.
    delta = value.astimezone(UTC) - UNIX_TIME
    return delta.days * 86_400 + delta.seconds


def collect() -> dict[str, bytes]:
    raw = ZONE_FILE.read_bytes()
    if hashlib.sha256(raw).hexdigest() != ZONE_SHA256:
        raise ValueError("pinned TZif SHA-256 mismatch")
    with ZONE_FILE.open("rb") as source:
        zone = ZoneInfo.from_file(source, key="America/Chicago")

    civil = []
    day = date(1900, 1, 1)
    end = date(2201, 1, 1)
    while day < end:
        iso = day.isocalendar()
        local = datetime.combine(day, time(9), tzinfo=zone)
        offset = local.utcoffset()
        if offset is None:
            raise ValueError(f"missing offset at {day}")
        civil.append([
            day.isoformat(), (day - UNIX_DATE).days,
            iso.year, iso.week, iso.weekday, int(offset.total_seconds()),
        ])
        day += DAY
    if len(civil) != 109_938:
        raise ValueError("civil corpus is not complete")

    exceptions = []
    day = date(2026, 1, 1)
    while day < date(2031, 1, 1):
        start = epoch_seconds(datetime.combine(day, time(9), tzinfo=zone))
        end = epoch_seconds(datetime.combine(day + DAY, time(9), tzinfo=zone))
        duration = end - start
        if duration % 3_600:
            raise ValueError(f"nonintegral gas-day hours at {day}")
        if duration != 86_400:
            exceptions.append([day.isoformat(), start, end, duration // 3_600])
        day += DAY
    if len(exceptions) != 10:
        raise ValueError("2026-2030 exception set is not the pinned ten dates")

    return {
        "civil_1900_2200.csv": csv_bytes(
            ["date", "unix_day", "iso_year", "iso_week", "iso_weekday", "offset_seconds_at_0900"],
            civil,
        ),
        "chicago_gasdays_2026_2030.csv": csv_bytes(
            ["date", "start_unix_seconds", "end_unix_seconds", "hours"], exceptions,
        ),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="create missing immutable fixtures")
    args = parser.parse_args()
    outputs = collect()
    hash_helper = ROOT.parents[2] / "tests" / "e2e" / "testlog_v1.py"
    blake3_hex = runpy.run_path(str(hash_helper))["blake3_hex"]
    if blake3_hex(b"") != "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262":
        raise ValueError("BLAKE3 helper self-check failed")

    artifacts = {"iana-2026c/America_Chicago.tzif": ZONE_FILE.read_bytes(), **outputs}
    manifest = {
        "schema_version": 1,
        "scope": "independent_local_regression_only",
        "iana_release_label": "2026c",
        "signed_release_verified": False,
        "bd_041_capture_reviewed": False,
        "bd_265_qualified": False,
        "candidate_rust_executed": False,
        "source_zone": "America/Chicago",
        "epoch": "1970-01-01T00:00:00Z",
        "civil_rows": 109_938,
        "gasday_exception_rows": 10,
        "generator": "Python stdlib datetime + zoneinfo.ZoneInfo.from_file",
        "hash_generator": "existing tests/e2e/testlog_v1.py unkeyed BLAKE3 only",
        "files": {
            name: {
                "bytes": len(raw),
                "sha256": hashlib.sha256(raw).hexdigest(),
                "blake3": blake3_hex(raw),
            }
            for name, raw in sorted(artifacts.items())
        },
    }
    outputs["regression_manifest.json"] = (
        json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    ).encode("ascii")

    for name, expected in outputs.items():
        target = ROOT / name
        if target.exists():
            if target.read_bytes() != expected:
                raise ValueError(f"immutable fixture differs: {name}")
        elif args.write:
            with target.open("xb") as output:
                output.write(expected)
        else:
            raise ValueError(f"missing fixture: {name}; --write may create it")
    print(json.dumps({"verified": sorted(outputs), "civil_rows": 109_938,
                      "gasday_exception_rows": 10, "qualification": "not_claimed"}))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        print(f"clock regression fixture error: {error}", file=sys.stderr)
        raise SystemExit(1) from error
