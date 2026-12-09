"""Cross-validator for BD-043 (tests/e2e/mutation_framework) FMT-TESTLOG-1 outputs."""

from __future__ import annotations

import json
import pathlib
import sys

import testlog_v1 as tl


def main(argv: list[str]) -> int:
    if len(argv) != 10:
        raise SystemExit(
            "usage: mutation_framework.py <pass_log> <miss_log> <replay_log> <v10_json> "
            "<pass_line> <miss_line> <replay_line> <probe_bin> <miss_seed>"
        )
    pass_log = pathlib.Path(argv[1])
    miss_log = pathlib.Path(argv[2])
    replay_log = pathlib.Path(argv[3])
    v10 = json.loads(pathlib.Path(argv[4]).read_text(encoding="utf-8"))
    pass_sum = json.loads(argv[5])
    miss_sum = json.loads(argv[6])
    replay_sum = json.loads(argv[7])
    probe_bin = argv[8]
    miss_seed = argv[9]

    if (
        not pass_sum.get("rust_validator_ok")
        or pass_sum.get("trials") != 808
        or pass_sum.get("swap_headline_unchanged") != 200
        or pass_sum.get("verdict") != "PASS"
    ):
        raise SystemExit(f"mutation_framework: unexpected pass summary {pass_sum}")
    if not replay_sum.get("rust_validator_ok") or replay_sum.get("replay_rc") != 0 or replay_sum.get("verdict") != "PASS":
        raise SystemExit(f"mutation_framework: unexpected replay summary {replay_sum}")

    expected_trials = {
        "rb04.det.unit_basis_bbl_for_bbl_mile": 1,
        "rb04.det.revenue_for_service_cost": 1,
        "rb04.det.base_year_2018": 1,
        "rb04.det.end_year_2023": 1,
        "rb04.det.latest_vintage_for_first_2024": 1,
        "rb04.det.2019_current_for_2020_prior": 1,
        "rb04.det.taps_exclusion_dropped": 1,
        "rb04.det.completeness_filter_dropped": 1,
        "rb04.sto.cross_entity_mismatch_5pct": 200,
        "rb04.sto.scale_1000x_2024_bbl_miles": 200,
        "rb04.sto.silent_omission_10pct": 200,
        "rb04.sto.duplicate_rows_5": 200,
    }
    if not isinstance(v10, dict):
        raise SystemExit(f"mutation_framework: V-10 manifest must be JSON object, got {type(v10).__name__}")
    classes = v10.get("classes")
    if (
        v10.get("library_digest") != pass_sum.get("library_digest")
        or not isinstance(classes, dict)
        or set(classes.keys()) != set(expected_trials.keys())
        or any(not isinstance(classes[k], dict) or classes[k].get("trials") != exp_n for k, exp_n in expected_trials.items())
        or sum(classes[k]["trials"] for k in expected_trials) != 808
    ):
        raise SystemExit(f"mutation_framework: unexpected V-10 manifest {v10}")

    probe_dig = tl.blake3_file(probe_bin)
    disk_bytes = pass_log.read_bytes()
    log_dig, trace_dig = tl.validate_log_bytes(
        disk_bytes,
        expected_bead="BD-043",
        expected_bin_digests={"mutation_framework": probe_dig},
        fault_library=v10,
        log_path=pass_log,
    )
    if log_dig != pass_sum["raw_log_digest"] or trace_dig != pass_sum["trace_digest"]:
        raise SystemExit("mutation_framework: passing log digest mismatch")

    steps = {json.loads(ln)["step"] for ln in tl.ndjson_lines(disk_bytes)}
    for req in (
        "run.start",
        "library.register",
        "trial.det.unit_basis_bbl_for_bbl_mile",
        "trial.det.revenue_for_service_cost",
        "trial.det.base_year_2018",
        "trial.det.end_year_2023",
        "trial.det.latest_vintage_for_first_2024",
        "trial.det.2019_current_for_2020_prior",
        "trial.det.taps_exclusion_dropped",
        "trial.det.completeness_filter_dropped",
        "trial.sto.cross_entity_mismatch_5pct",
        "trial.sto.scale_1000x_2024_bbl_miles",
        "trial.sto.silent_omission_10pct",
        "trial.sto.duplicate_rows_5",
        "lab.seeded_trial_replay",
        "diag.macro_average_nonbinding",
        "report.render",
        "run.end",
    ):
        if req not in steps:
            raise SystemExit(f"mutation_framework: missing step {req}")

    r_bytes = replay_log.read_bytes()
    r_dig, r_trace = tl.validate_log_bytes(
        r_bytes,
        expected_bead="BD-043",
        expected_bin_digests={"mutation_framework": probe_dig},
        fault_library=v10,
        log_path=replay_log,
    )
    if r_dig != replay_sum["raw_log_digest"] or r_trace != replay_sum["trace_digest"]:
        raise SystemExit("mutation_framework: replay log digest mismatch")
    r_steps = {json.loads(ln)["step"] for ln in tl.ndjson_lines(r_bytes)}
    if f"replay.{miss_seed}" not in r_steps:
        raise SystemExit(f"mutation_framework: missing replay.{miss_seed} step")

    # Independently verify planted-miss log hash chain and V-10 fault record (the 9-key CrashPack
    # lives in CasStore, validated by Rust V-21 in bd043_probe_planted_miss and replayed in stage 3).
    m_bytes = miss_log.read_bytes()
    m_dig, m_trace = tl.validate_log_bytes(
        m_bytes,
        expected_bead="BD-043",
        expected_bin_digests={"mutation_framework": probe_dig},
        fault_library=v10,
        log_path=miss_log,
        cas_crash_pack=True,
    )
    if not miss_sum.get("rust_validator_ok") or m_dig != miss_sum.get("raw_log_digest") or m_trace != miss_sum.get("trace_digest"):
        raise SystemExit(f"mutation_framework: planted-miss log digest/validator mismatch {miss_sum}")
    m_lines = tl.ndjson_lines(m_bytes)
    if len(m_lines) != 3:
        raise SystemExit(f"mutation_framework: expected 3 lines in planted-miss log, got {len(m_lines)}")
    m_start, m_step, m_end = (json.loads(ln) for ln in m_lines)
    if (
        m_start["step"] != "run.start"
        or m_start["inputs"].get("bin:mutation_framework") != probe_dig
        or m_start["inputs"].get("mutation_library") != v10["library_digest"]
    ):
        raise SystemExit("mutation_framework: planted-miss run.start mismatch")
    if (
        m_step["step"] != "trial.planted_missed"
        or m_step["verdict"] != "FAIL"
        or m_step["decision"] != "missed"
        or m_step["seed"] != {"kind": "lab", "value": miss_seed}
        or not isinstance(m_step["fault"], dict)
        or m_step["fault"]["control"] != "missed"
        or m_step["inputs"].get("mutated_panel") != miss_sum["mutated_digest"]
    ):
        raise SystemExit(f"mutation_framework: planted-miss step mismatch {m_step}")
    tl.validate_fault_against_library(m_step["fault"], v10, m_start["inputs"].get("mutation_library"), 1)
    if (
        m_end["step"] != "run.end"
        or m_end["verdict"] != "FAIL"
        or m_end["crash_pack"] != miss_sum["crash_pack"]
    ):
        raise SystemExit(f"mutation_framework: planted-miss run.end mismatch {m_end}")

    print(json.dumps({"pass": pass_sum, "planted_miss": miss_sum, "replay": replay_sum}, sort_keys=True, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
