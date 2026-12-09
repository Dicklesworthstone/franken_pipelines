"""Cross-validator for BD-106 (GATE-COUP-02/M0/live-dependency) FMT-TESTLOG-1 output."""

from __future__ import annotations

import json
import pathlib
import sys

import testlog_v1 as tl


def main(argv: list[str]) -> int:
    if len(argv) != 4:
        raise SystemExit("usage: live_dependency.py <log_path> <summary_json> <probe_bin>")
    log_path = pathlib.Path(argv[1])
    summary = json.loads(argv[2])
    probe_bin = argv[3]

    keystone = summary.get("keystone_real_edges") is True
    expected_edges = 6 if keystone else 4
    if (
        summary.get("verdict") != "PASS"
        or summary.get("rust_validator_ok") is not True
        or summary.get("stage_key") != "GATE-COUP-02/M0/live-dependency"
        or summary.get("covered_edges") != expected_edges
        or summary.get("total_edges") != expected_edges
        or summary.get("faults_caught") != 4
    ):
        raise SystemExit(f"live_dependency: unexpected summary {summary}")

    disk_bytes = log_path.read_bytes()
    lines = tl.ndjson_lines(disk_bytes)
    start = json.loads(lines[0])
    bin_digs = {"live_dependency_probe": tl.blake3_file(probe_bin)}
    logged_bins = {k[4:]: v for k, v in start["inputs"].items() if k.startswith("bin:")}
    if logged_bins != bin_digs:
        raise SystemExit(f"live_dependency: bin digest mismatch {logged_bins} != {bin_digs}")

    fault_lib = {
        "library_digest": tl.blake3_bytes(b"bd106.live_dependency_fault_library.v1"),
        "classes": {
            "hardcoded_literal": {"controls": ["live_dep_missed_dependency"], "trials": 1},
            "overbroad_leak": {"controls": ["live_dep_unexpected_leak"], "trials": 1},
            "noop_perturbation": {"controls": ["live_dep_raw_unchanged_guard"], "trials": 1},
            "wrong_refusal": {"controls": ["live_dep_wrong_refusal_code"], "trials": 1},
        },
    }
    log_dig, trace_dig = tl.validate_log_bytes(
        disk_bytes,
        expected_bead="BD-106",
        expected_bin_digests=bin_digs,
        fault_library=fault_lib,
        log_path=log_path,
    )
    if log_dig != summary["raw_log_digest"]:
        raise SystemExit(f"live_dependency: raw_log_digest mismatch {log_dig} != {summary['raw_log_digest']}")
    if trace_dig != summary["trace_digest"]:
        raise SystemExit(f"live_dependency: trace_digest mismatch {trace_dig} != {summary['trace_digest']}")

    steps = {json.loads(ln)["step"] for ln in lines}
    required = [
        "run.start",
        "edge.ka_rb_01.cos_end",
        "edge.ka_rb_01.taps_excluded",
        "edge.ka_rb_01.locator_provenance",
        "edge.ka_rb_01.missing_row_refusal",
        "census.finalize",
        "fault.hardcoded_literal",
        "fault.overbroad_leak",
        "fault.noop_perturbation",
        "fault.wrong_refusal",
        "run.end",
    ]
    if keystone:
        required.extend(["edge.ka_rb_03.cer_jan_heavy", "edge.ka_rb_03.locator_only"])
    for req in required:
        if req not in steps:
            raise SystemExit(f"live_dependency: missing required step {req}")

    print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
