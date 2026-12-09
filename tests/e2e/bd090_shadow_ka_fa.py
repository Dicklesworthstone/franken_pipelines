"""Python cross-validator for tests/e2e/bd090_shadow_ka_fa.sh (BD-090 FMT-TESTLOG-1)."""
import json
import pathlib
import sys

import testlog_v1 as tl

EXPECTED_FAULTS = {
    "intent_outside_catalog_511": "inv_fa_02_catalog_guard",
    "key_conflict_560": "outbox_idempotency_conflict_guard",
    "unbalanced_entry": "shadow_entity_balance_law",
    "json_number_amount": "outbox_string_amount_encoder",
}

REQUIRED_STEPS = {
    "run.start",
    "chart.load.part201",
    "chart.load.part352",
    "outbox.write.afudc_s_lt_w",
    "outbox.write.afudc_s_gt_w",
    "outbox.write.dep_367_m01",
    "shadow.fold",
    "shadow.tb.check",
    "ka.fa01.s_lt_w",
    "ka.fa01.s_gt_w",
    "ka.fa01.s_eq_w",
    "ka.fa01.w_zero",
    "ka.fa02.367.2025_01",
    "ka.fa02.367.2026_07",
    "ka.fa04.section_25_7",
    "ka.fa04.mix_shift",
    "ka.fa04.zero_fallback",
    "outbox.replay",
    "shadow.fault.intent_outside_catalog_511",
    "shadow.fault.key_conflict_560",
    "shadow.fault.unbalanced_entry",
    "shadow.fault.json_number_amount",
    "run.end",
}


def main() -> None:
    if len(sys.argv) != 4:
        raise SystemExit("usage: bd090_shadow_ka_fa.py <log_path> <summary_json> <probe_bin>")
    log_path = pathlib.Path(sys.argv[1])
    summary = json.loads(sys.argv[2])
    probe_bin = pathlib.Path(sys.argv[3])

    for key in (
        "verdict",
        "rust_validator_ok",
        "seal_status",
        "basis_state",
        "faults_caught",
        "raw_log_digest",
        "trace_digest",
    ):
        if key not in summary:
            raise SystemExit(f"bd090_shadow_ka_fa: missing summary key {key}")
    if (
        summary["verdict"] != "PASS"
        or summary["rust_validator_ok"] is not True
        or summary["seal_status"] != "unsealed_m0_smoke_pending_bd303"
        or summary["basis_state"] != "ShadowUncertified"
        or summary["faults_caught"] != len(EXPECTED_FAULTS)
    ):
        raise SystemExit(f"bd090_shadow_ka_fa: unexpected summary {summary}")

    disk_bytes = log_path.read_bytes()
    lines = tl.ndjson_lines(disk_bytes)
    start = json.loads(lines[0])
    bin_digs = {k[4:]: v for k, v in start["inputs"].items() if k.startswith("bin:")}
    want_probe = tl.blake3_file(str(probe_bin))
    if bin_digs.get("fa_bridge_probe") != want_probe:
        raise SystemExit(
            f"bd090_shadow_ka_fa: probe digest mismatch {bin_digs.get('fa_bridge_probe')!r} != {want_probe!r}"
        )

    lib_dig = tl.blake3_bytes(b"bd090.shadow_fault_library.v1")
    fault_library = {
        "library_digest": lib_dig,
        "classes": {cls: {"controls": [ctrl], "trials": 1} for cls, ctrl in EXPECTED_FAULTS.items()},
    }
    log_dig, trace_dig = tl.validate_log_bytes(
        disk_bytes,
        expected_bead="BD-090",
        expected_bin_digests=bin_digs,
        fault_library=fault_library,
        log_path=log_path,
        cas_crash_pack=True,
    )
    if log_dig != summary["raw_log_digest"]:
        raise SystemExit(f"bd090_shadow_ka_fa: raw_log_digest mismatch {log_dig} != {summary['raw_log_digest']}")
    if trace_dig != summary["trace_digest"]:
        raise SystemExit(f"bd090_shadow_ka_fa: trace_digest mismatch {trace_dig} != {summary['trace_digest']}")

    records = [json.loads(ln) for ln in lines]
    seen_steps = {r["step"] for r in records}
    missing = sorted(REQUIRED_STEPS - seen_steps)
    if missing:
        raise SystemExit(f"bd090_shadow_ka_fa: missing steps {missing}")

    seen_faults = {}
    for rec in records:
        if rec["step"].startswith("shadow.fault."):
            f = rec.get("fault") or {}
            seen_faults[f.get("class")] = f.get("control")
    if seen_faults != EXPECTED_FAULTS:
        raise SystemExit(f"bd090_shadow_ka_fa: fault map mismatch {seen_faults} != {EXPECTED_FAULTS}")

    print(json.dumps(summary, sort_keys=True, separators=(",", ":")))


if __name__ == "__main__":
    main()
