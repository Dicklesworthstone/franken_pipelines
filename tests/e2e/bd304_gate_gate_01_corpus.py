"""BD-304 E2E harness (`tests/e2e/bd304_gate_gate_01_corpus`).

Runs the independent 63-case FIX-GATE-GATE-01 corpus through the compiled
BD-097/BD-397 production gate evaluator probe (`fpline-registry::gate_eval`)
and `xtask gate-corpus-check`, emitting a BD-042 `fpline.testlog/1` NDJSON log
with `corpus.selfcheck`, `case.<case_id>.run`, and `case.<case_id>.compare`.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/e2e"))
import testlog_v1 as tl  # noqa: E402

BEAD = "BD-304"
GATE = "GATE-GATE-01"
STAGE = "m0"
CORPUS_DIR = ROOT / "tests/fixtures/gate_gate_01"
MANIFEST_PATH = CORPUS_DIR / "manifest.json"


def _exec_rec(
    binary: str,
    bin_digest: str,
    argv: list[str],
    rc: int,
    env_map: dict[str, str],
) -> dict:
    return {
        "bin": binary,
        "bin_digest": bin_digest,
        "argv": argv,
        "env": dict(sorted(env_map.items())),
        "exit": int(rc) if rc >= 0 else None,
        "signal": -int(rc) if rc < 0 else None,
        "outcome": "exit_no_envelope" if rc >= 0 else "signal",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }


def main() -> int:
    probe_bin = os.environ.get("BD304_PROBE_BIN", "").strip()
    xtask_bin = os.environ.get("XTASK_BIN", "").strip()
    out_path_str = os.environ.get("FPLINE_TESTLOG_OUT", "").strip()
    if len(sys.argv) >= 2 and not out_path_str:
        out_path_str = sys.argv[1]
    if not probe_bin:
        print("BD304_PROBE_BIN must be set to compiled gate_gate_01_corpus_bd_304 binary", file=sys.stderr)
        return 2
    if not out_path_str:
        print("FPLINE_TESTLOG_OUT or argv[1] log output path required", file=sys.stderr)
        return 2

    out_path = Path(out_path_str)
    out_path.parent.mkdir(parents=True, exist_ok=True)

    manifest_bytes = MANIFEST_PATH.read_bytes()
    manifest = json.loads(manifest_bytes.decode("utf-8"))
    manifest_dig = tl.blake3_bytes(manifest_bytes)
    probe_dig = tl.blake3_file(probe_bin)
    xtask_dig = tl.blake3_file(xtask_bin) if (xtask_bin and Path(xtask_bin).is_file()) else probe_dig
    gates_reg_dig = tl.blake3_file(str(ROOT / "registries/gates.toml"))
    stack_dig = tl.blake3_file(str(ROOT / "franken-stack.lock"))

    base_inputs = {
        "bin:bd304-probe": probe_dig,
        "bin:xtask": xtask_dig,
        "fixtures": manifest_dig,
    }
    git_label, commit_dig = tl.commit_digest(
        str(ROOT), [stack_dig, gates_reg_dig, manifest_dig, probe_dig]
    )
    writer = tl.TestlogWriter(
        bead=BEAD,
        repo_root=str(ROOT),
        script_path=str(ROOT / "tests/e2e/bd304_gate_gate_01_corpus"),
        build_profile="m0",
        start_inputs={
            **base_inputs,
            "commit": commit_dig,
            "stack_lock": stack_dig,
            "registry": gates_reg_dig,
            "mutation_library": manifest_dig,
        },
        git_label=git_label,
        replay_argv=["bash", str(ROOT / "tests/e2e/bd304_gate_gate_01_corpus"), str(out_path)],
    )
    seed = {"kind": "fixture", "value": manifest_dig}

    # Step 1: corpus.selfcheck
    t0 = time.monotonic()
    if xtask_bin and Path(xtask_bin).is_file():
        sc_argv = [
            xtask_bin,
            "gate-corpus-check",
            "--dir",
            str(CORPUS_DIR),
            "--roster",
            str(ROOT / "docs/delivery/roster.toml"),
            "--allow-pending-review",
            "--json",
        ]
        p = subprocess.run(sc_argv, cwd=str(ROOT), capture_output=True, text=True, check=False)
        sc_elapsed = max(1, int((time.monotonic() - t0) * 1000))
        sc_ok = p.returncode == 0
        sc_obs = tl.canonical_json({"case_count": manifest["case_count"], "exit": p.returncode, "selfcheck": "ok" if sc_ok else "failed"})
        sc_exec = _exec_rec("xtask", xtask_dig, sc_argv, p.returncode, {})
    else:
        sc_argv = [probe_bin, "bd304_gate_corpus_probe", "--exact", "--ignored", "--nocapture"]
        env = dict(os.environ)
        env["FPLINE_BD304_CASE"] = "__selfcheck__"
        p = subprocess.run(sc_argv, cwd=str(ROOT), env=env, capture_output=True, text=True, check=False)
        sc_elapsed = max(1, int((time.monotonic() - t0) * 1000))
        sc_ok = p.returncode == 0 and "BD304_SELFCHECK\tOK" in p.stdout
        sc_obs = tl.canonical_json({"case_count": manifest["case_count"], "exit": p.returncode, "selfcheck": "ok" if sc_ok else "failed"})
        sc_exec = _exec_rec("bd304-probe", probe_dig, sc_argv, p.returncode, {"FPLINE_BD304_CASE": "__selfcheck__"})

    sc_exp = tl.canonical_json({"case_count": 63, "exit": 0, "selfcheck": "ok"})
    writer.emit(
        step="corpus.selfcheck",
        gate=GATE,
        stage=STAGE,
        seed=seed,
        inputs={**base_inputs, "manifest": manifest_dig},
        expected={"t": "str", "v": sc_exp, "src": f"fixture:{manifest_dig.removeprefix('blake3:')}"},
        observed={"t": "str", "v": sc_obs},
        cmp_op="eq",
        verdict="PASS" if sc_ok else "FAIL",
        decision="accepted" if sc_ok else "refused",
        reason=None if sc_ok else f"selfcheck_failed_rc={p.returncode}",
        refusal=None,
        fault=None,
        exec_rec=sc_exec,
        elapsed_ms=sc_elapsed,
    )

    # Step 2: Run compiled probe once in batch mode (`__all__`) across all 63 cases.
    batch_argv = [probe_bin, "bd304_gate_corpus_probe", "--exact", "--ignored", "--nocapture"]
    batch_env = dict(os.environ)
    batch_env["FPLINE_BD304_CASE"] = "__all__"
    bt0 = time.monotonic()
    bp = subprocess.run(batch_argv, cwd=str(ROOT), env=batch_env, capture_output=True, text=True, check=False)
    batch_elapsed = max(1, int((time.monotonic() - bt0) * 1000))

    observed_by_case: dict[str, dict] = {}
    for line in bp.stdout.splitlines():
        if line.startswith("BD304_CASE\t"):
            _, cid, payload = line.split("\t", 2)
            try:
                observed_by_case[cid] = json.loads(payload)
            except json.JSONDecodeError:
                observed_by_case[cid] = {"error": "malformed_probe_json", "raw": payload}

    for entry in manifest["cases"]:
        cid = entry["case_id"]
        exp_path = CORPUS_DIR / cid / "expected.json"
        exp_bytes = exp_path.read_bytes()
        exp_dig = tl.blake3_bytes(exp_bytes)
        exp_obj = json.loads(exp_bytes.decode("utf-8"))
        exp_src = f"fixture:{exp_dig.removeprefix('blake3:')}"

        obs = observed_by_case.get(cid)
        run_ok = bp.returncode == 0 and obs is not None and "error" not in obs
        writer.emit(
            step=f"case.{cid}.run",
            gate=GATE,
            stage=STAGE,
            seed=seed,
            inputs={**base_inputs, "expected": exp_dig, "case_inputs": entry["inputs_digest"]},
            expected={"t": "bool", "v": True, "src": exp_src},
            observed={"t": "bool", "v": run_ok},
            cmp_op="eq",
            verdict="PASS" if run_ok else "FAIL",
            decision="measured" if run_ok else "refused",
            reason=None if run_ok else f"probe_failed_{cid}_rc={bp.returncode}",
            refusal=None,
            fault=None,
            exec_rec=_exec_rec("bd304-probe", probe_dig, batch_argv, bp.returncode, {"FPLINE_BD304_CASE": "__all__"}),
            elapsed_ms=batch_elapsed,
        )

        if exp_obj["evaluation_kind"] == "gate_check":
            exp_cmp = {
                "case_id": cid,
                "evaluation_kind": "gate_check",
                "overall_satisfied": exp_obj["overall_satisfied"],
                "stages": exp_obj["stages"],
            }
        else:
            exp_cmp = {
                "case_id": cid,
                "evaluation_kind": exp_obj["evaluation_kind"],
                "rule_id": exp_obj["rule_id"],
                "valid": exp_obj["valid"],
            }

        obs_cmp = obs if obs is not None else {"case_id": cid, "rule_id": "missed", "valid": None}
        exp_str = tl.canonical_json(exp_cmp)
        obs_str = tl.canonical_json(obs_cmp)
        cmp_ok = run_ok and (obs_str == exp_str)
        writer.emit(
            step=f"case.{cid}.compare",
            gate=GATE,
            stage=STAGE,
            seed=seed,
            inputs={**base_inputs, "expected": exp_dig, "case_inputs": entry["inputs_digest"]},
            expected={"t": "str", "v": exp_str, "src": exp_src},
            observed={"t": "str", "v": obs_str},
            cmp_op="eq",
            verdict="PASS" if cmp_ok else "FAIL",
            decision="accepted" if cmp_ok else "refused",
            reason=None if cmp_ok else f"case_mismatch_{cid}",
            refusal=None,
            fault=None,
            exec_rec=None,
            elapsed_ms=1,
        )

    receipt = writer.finish_and_write(str(out_path))
    print(tl.canonical_json(receipt))
    return 0 if receipt["verdict"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
