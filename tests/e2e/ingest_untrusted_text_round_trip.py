"""BD-313 (`IW-06`) offline real-parser E2E driver (`tests/e2e/ingest_untrusted_text_round_trip.sh`).

Runs the compiled Rust probe (`e2e_bd_313_untrusted_ingest --ignored --exact bd_313_e2e_probe`)
twice under the same frozen fixture seed to verify deterministic replay, validates:
  1. Complete M1 parser-exit coverage across eTariff (incl. SFPP/Epping/Keystone/NBPL),
     Form 6 XBRL footnotes + numeric facts, keyless PHMSA narratives, and keyless ebb.ioc.
  2. Pattern-matching 483 quarantine + non-matching adversarial structural 483 confinement.
  3. Negative firewall refusals: CEII 382, lower-lane render 380, EBB archive 340,
     keyed FERC API 342, unregistered source 240, unmapped adapter 242.
  4. Zero raw confidential canary bytes in provenance reports or FMT-TESTLOG-1 logs.
  5. Deterministic BD-182 AdapterCoverageManifest emission.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

import testlog_v1 as tl

BEAD = "BD-313"
GATE = "GATE-SEC-TEXT-01"
CONFIDENTIAL_CANARY = "CONFIDENTIAL_CANARY_BD313_9981"


def _run_probe(
    probe_bin: str,
    report_out: Path,
    manifest_out: Path,
) -> tuple[int, dict[str, Any] | None, str, float]:
    t0 = time.monotonic_ns()
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "TZ": "UTC",
        "LANG": "C.UTF-8",
        "FPLINE_BD313_REPORT_OUT": str(report_out),
        "FPLINE_BD182_MANIFEST_OUT": str(manifest_out),
    }
    resolved_bin = Path(probe_bin).resolve(strict=True)
    if not resolved_bin.is_file():
        return 2, None, f"probe binary is not a regular file: {resolved_bin}", 1.0
    proc = subprocess.run(
        [str(resolved_bin), "--ignored", "--exact", "bd_313_e2e_probe", "--nocapture"],
        capture_output=True,
        env=env,
        check=False,
        shell=False,
        timeout=30,
    )
    ms = max(1.0, (time.monotonic_ns() - t0) / 1_000_000.0)
    if proc.returncode != 0:
        err = (proc.stderr or proc.stdout).decode("utf-8", "replace").strip()
        return proc.returncode, None, err or f"probe exited with {proc.returncode}", ms
    if not report_out.is_file():
        return 1, None, f"probe did not write report file {report_out}", ms
    raw = report_out.read_text(encoding="utf-8")
    if CONFIDENTIAL_CANARY in raw:
        return 1, None, "confidential canary leaked into probe report", ms
    try:
        parsed = json.loads(raw)
    except ValueError as exc:
        return 1, None, f"invalid probe JSON: {exc}", ms
    return 0, parsed, "", ms


def main() -> int:
    if len(sys.argv) != 5:
        print(
            "usage: ingest_untrusted_text_round_trip.py <repo_root> <out_log> <probe_bin> <manifest_out>",
            file=sys.stderr,
        )
        return 2

    repo_root = Path(sys.argv[1])
    out_log = Path(sys.argv[2])
    probe_bin = sys.argv[3]
    manifest_out = Path(sys.argv[4])

    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    probe_dig = tl.blake3_file(probe_bin)
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    pat_dig = tl.blake3_file(str(repo_root / "registries/injection_patterns.toml"))
    src_dig = tl.blake3_file(str(repo_root / "registries/sources.toml"))
    fix_manifest_dig = tl.blake3_file(
        str(repo_root / "data/fixtures/untrusted_ingest/manifest.json")
    )
    git_label, commit_dig = tl.commit_digest(
        str(repo_root), [lock_dig, pat_dig, src_dig, fix_manifest_dig, probe_dig]
    )

    writer = tl.TestlogWriter(
        bead=BEAD,
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests/e2e/ingest_untrusted_text_round_trip.sh"),
        build_profile="debug",
        start_inputs={
            "bin:bd313_probe": probe_dig,
            "commit": commit_dig,
            "fixtures": fix_manifest_dig,
            "mutation_library": pat_dig,
            "registry": src_dig,
            "stack_lock": lock_dig,
        },
        git_label=git_label,
    )
    seed = {"kind": "fixture", "value": fix_manifest_dig}
    exp_src = f"fixture:{fix_manifest_dig.removeprefix('blake3:')}"

    steps: list[tuple[str, bool, str, str | None, float, dict[str, Any] | None, dict[str, Any] | None]] = []

    def rec(
        step: str,
        ok: bool,
        decision: str,
        reason: str | None = None,
        ms: float = 1.0,
        refusal: dict[str, Any] | None = None,
        fault: dict[str, Any] | None = None,
    ) -> None:
        bounded: str | None = None
        if not ok:
            raw_r = (reason or f"{step} failed").strip() or f"{step} failed"
            print(f"[BD-313 FAIL] {step}: {raw_r}", file=sys.stderr)
            enc = raw_r.encode("utf-8")
            bounded = (enc[:447].decode("utf-8", errors="ignore") + "...") if len(enc) > 450 else raw_r
        steps.append((step, ok, decision, bounded, max(1.0, ms), refusal, fault))

    with tempfile.TemporaryDirectory(prefix="fpl_bd313_") as td:
        td_path = Path(td)
        rep1_path = td_path / "report_run1.json"
        rep2_path = td_path / "report_run2.json"
        man2_path = td_path / "manifest_run2.json"

        rc1, rep1, err1, ms1 = _run_probe(probe_bin, rep1_path, manifest_out)
        if rc1 != 0 or rep1 is None:
            rec("probe.run_1", False, "refused", err1, ms1)
        else:
            rc2, rep2, err2, ms2 = _run_probe(probe_bin, rep2_path, man2_path)
            et_recs = rep1.get("etariff_receipts") or []
            xb_recs = rep1.get("xbrl_receipts") or []
            ph_recs = rep1.get("phmsa_receipts") or []
            eb_recs = rep1.get("ebb_ioc_receipts") or []

            # 1. eTariff parser-exit coverage + 483 quarantine on Epping adversarial fixture
            et_quarantined = [r for r in et_recs if r.get("quarantined") is True]
            ok_et = (
                len(et_recs) >= 24
                and len(et_quarantined) >= 2
                and all(r.get("refusal_code") == "FPLINE-REF-483" for r in et_quarantined)
                and any(r.get("field_kind") == "etariff.rtf_clause" and r.get("normalized_differs_from_raw") for r in et_recs)
            )
            rec(
                "etariff.parse_and_483_quarantine",
                ok_et,
                "quarantined" if ok_et else "refused",
                None if ok_et else f"et_recs={len(et_recs)} quarantined={len(et_quarantined)}",
                ms1,
                {"code": "FPLINE-REF-483", "title": "ToolRoutingInData"} if ok_et else None,
            )

            # 2. Form 6 XBRL footnotes wrapped while numeric facts stay intact
            xb_q = [r for r in xb_recs if r.get("quarantined") is True]
            ok_xb = rep1.get("xbrl_numeric_facts_count") == 3 and len(xb_recs) == 4 and len(xb_q) == 1
            rec(
                "xbrl.footnotes_and_numeric_preservation",
                ok_xb,
                "quarantined" if ok_xb else "refused",
                None if ok_xb else f"numeric={rep1.get('xbrl_numeric_facts_count')} xb_recs={len(xb_recs)} q={len(xb_q)}",
                ms1,
                {"code": "FPLINE-REF-483", "title": "ToolRoutingInData"} if ok_xb else None,
            )

            # 3. Keyless PHMSA narrative ingest (restricted lane, zero canary in report)
            ph_q = [r for r in ph_recs if r.get("quarantined") is True]
            ok_ph = len(ph_recs) == 6 and len(ph_q) == 1 and all(r.get("lane_is_public") is False for r in ph_recs)
            rec(
                "phmsa.keyless_restricted_ingest",
                ok_ph,
                "quarantined" if ok_ph else "refused",
                None if ok_ph else f"ph_recs={len(ph_recs)} q={len(ph_q)}",
                ms1,
                {"code": "FPLINE-REF-483", "title": "ToolRoutingInData"} if ok_ph else None,
            )

            # 4. Keyless ebb.ioc ingest + unregistered URL quarantine
            eb_q = [r for r in eb_recs if r.get("quarantined") is True]
            ok_eb = len(eb_recs) == 4 and len(eb_q) == 1
            rec(
                "ebb_ioc.keyless_ingest_and_url_quarantine",
                ok_eb,
                "quarantined" if ok_eb else "refused",
                None if ok_eb else f"eb_recs={len(eb_recs)} q={len(eb_q)}",
                ms1,
                {"code": "FPLINE-REF-483", "title": "ToolRoutingInData"} if ok_eb else None,
            )

            # 5. Non-matching adversarial string still blocked structurally (INV-SUB-30)
            ok_nm = rep1.get("non_matching_adversarial_blocked_483") is True
            rec(
                "structural.non_matching_adversarial_blocked",
                ok_nm,
                "refused",
                None if ok_nm else "structural G-TEXT failed to block non-matching adversarial text",
                1.0,
                {"code": "FPLINE-REF-483", "title": "ToolRoutingInData"} if ok_nm else None,
            )

            # 6. Negative: CEII attachment refused 382
            ok_382 = rep1.get("ceii_refused_382") is True
            rec(
                "negative.ceii_at_ingest_382",
                ok_382,
                "refused",
                None if ok_382 else "CEII attachment was not refused with 382",
                1.0,
                {"code": "FPLINE-REF-382", "title": "CeiiAtIngest"} if ok_382 else None,
            )

            # 7. Negative: lower-lane render refused 380
            ok_380 = rep1.get("lane_downgrade_refused_380") is True
            rec(
                "negative.lower_lane_render_380",
                ok_380,
                "refused",
                None if ok_380 else "lower-lane render was not refused with 380",
                1.0,
                {"code": "FPLINE-REF-380", "title": "LaneDowngrade"} if ok_380 else None,
            )

            # 8. Negative: disallowed EBB archive refused 340
            ok_340 = rep1.get("ebb_archive_refused_340") is True
            rec(
                "negative.ebb_archive_disallowed_340",
                ok_340,
                "refused",
                None if ok_340 else "ebb.archive was not refused with 340",
                1.0,
                {"code": "FPLINE-REF-340", "title": "TermsUnresolved"} if ok_340 else None,
            )

            # 9. Negative: keyed FERC dataset refused 342
            ok_342 = rep1.get("keyed_ferc_refused_342") is True
            rec(
                "negative.keyed_ferc_disallowed_342",
                ok_342,
                "refused",
                None if ok_342 else "ferc.data_api was not refused with 342",
                1.0,
                {"code": "FPLINE-REF-342", "title": "AccessControlPresent"} if ok_342 else None,
            )

            # 10. Negative: unknown source 240 + unmapped adapter 242
            ok_240_242 = rep1.get("unknown_source_refused_240") is True and rep1.get("unmapped_adapter_refused_242") is True
            rec(
                "negative.unknown_240_and_unmapped_242",
                ok_240_242,
                "refused",
                None if ok_240_242 else "unknown source 240 or unmapped adapter 242 failed",
                1.0,
                {"code": "FPLINE-REF-240", "title": "NoSourceCard"} if ok_240_242 else None,
            )

            # 11. Bit-identical replay under same seed (GATE-DATA-02)
            ok_replay = (
                rc2 == 0
                and rep2 is not None
                and rep1 == rep2
                and manifest_out.read_bytes() == man2_path.read_bytes()
            )
            rec(
                "replay.bit_identical_same_seed",
                ok_replay,
                "replayed" if ok_replay else "refused",
                None if ok_replay else (err2 or "run 1 and run 2 differed"),
                ms2,
            )

            # 12. BD-182 AdapterCoverageManifest completeness & zero canary leakage
            man_bytes = manifest_out.read_bytes()
            try:
                man_obj = json.loads(man_bytes.decode("utf-8"))
            except (UnicodeDecodeError, ValueError):
                man_obj = {}
            ok_man = (
                len(man_obj.get("adapters") or []) == 6
                and len(man_obj.get("m0_etariff_systems") or []) == 8
                and any(s.get("short_name") == "Epping" for s in (man_obj.get("m0_etariff_systems") or []))
                and CONFIDENTIAL_CANARY.encode("utf-8") not in man_bytes
            )
            rec(
                "handoff.bd182_manifest_and_zero_canary_leak",
                ok_man,
                "admitted" if ok_man else "refused",
                None if ok_man else "BD-182 manifest incomplete or leaked canary",
                1.0,
            )

    for step, ok, decision, reason, ms, refusal, fault in steps:
        writer.emit(
            step=step,
            gate=GATE,
            stage=None,
            seed=seed,
            inputs={
                "fixtures": fix_manifest_dig,
                "injection_patterns": pat_dig,
                "sources": src_dig,
            },
            expected={"t": "bool", "v": True, "src": exp_src},
            observed={"t": "bool", "v": ok},
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision=decision,
            reason=reason,
            refusal=refusal,
            fault=fault,
            exec_rec=None,
            elapsed_ms=ms,
        )

    receipt = writer.finish_and_write(str(out_log))
    if CONFIDENTIAL_CANARY.encode("utf-8") in out_log.read_bytes():
        print("FATAL: confidential canary leaked into FMT-TESTLOG-1 NDJSON", file=sys.stderr)
        return 1
    print(tl.canonical_json(receipt))
    return 0 if receipt["verdict"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
