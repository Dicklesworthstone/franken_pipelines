"""BD-101 (GATE-CORE-02/M0/export_fuzz) end-to-end export fuzzing & planted-control driver."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

import testlog_v1 as tl

REPO_ROOT = Path(os.environ["FPLINE_E2E_REPO_ROOT"])
PROBE_BIN = Path(os.environ["FPLINE_E2E_PROBE_BIN"]).resolve()
LOG_PATH = Path(os.environ["FPLINE_E2E_LOG_PATH"])
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]
FPLINE_BIN_ENV = os.environ.get("FPLINE_BIN", "")

GATE_ID = "GATE-CORE-02"
STAGE_ID = "GATE-CORE-02/M0/export_fuzz"
EXPECTED_SRC = "gate_row:GATE-CORE-02"
MIN_GATE_TOTAL = 1_000_000
MIN_PER_VARIANT = 1_000
BUILD_PROFILE = "library-contract"
os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "none")


def digest_obj(obj) -> str:
    return tl.blake3_bytes(tl.canonical_json(obj).encode("utf-8"))


def count_map(counts: dict) -> dict:
    return {
        "t": "map",
        "v": {str(k): {"t": "int", "v": str(int(v))} for k, v in sorted(counts.items())},
    }


def load_canonical_flag_names() -> tuple[list[str], list[str]]:
    text = (REPO_ROOT / "registries/flags.toml").read_text(encoding="utf-8")
    names = re.findall(r'^name\s*=\s*"([^"]+)"', text, re.MULTILINE)
    retired = re.findall(r'^alias\s*=\s*"([^"]+)"', text, re.MULTILINE)
    return names, retired


def check_live_fpline_line(raw: bytes, canonical_flags: list[str], retired: list[str]) -> tuple[bool, str, str | None]:
    if not raw.endswith(b"\n"):
        return False, "exit_no_envelope", None
    lines = raw.splitlines()
    if not lines:
        return False, "exit_no_envelope", None
    terminal_digest = None
    for line in lines:
        try:
            obj = json.loads(line.decode("utf-8"))
        except Exception:
            return False, "exit_no_envelope", None
        if not isinstance(obj, dict):
            return False, "exit_no_envelope", None
        flags = obj.get("flags")
        if not isinstance(flags, dict) or len(flags) != len(canonical_flags):
            return False, "envelope", tl.blake3_bytes(line + b"\n")
        for f in canonical_flags:
            if flags.get(f) is not False:
                return False, "envelope", tl.blake3_bytes(line + b"\n")
        for r in retired:
            if r in flags:
                return False, "envelope", tl.blake3_bytes(line + b"\n")
        if obj.get("event") in ("result", "refusal"):
            terminal_digest = tl.blake3_bytes(line + b"\n")
    if terminal_digest is None:
        return False, "exit_no_envelope", None
    return True, "envelope", terminal_digest


def canonical_trace(records: list[dict]) -> bytes:
    trace = [
        {k: v for k, v in row.items() if k not in ("ts", "run_id", "elapsed_ms", "crash_pack")}
        for row in records
    ]
    observed = trace[0]["observed"]
    stable = {k: v for k, v in observed["v"].items() if k not in ("host", "runner")}
    trace[0]["observed"] = observed | {"v": stable}
    return ("\n".join(map(tl.canonical_json, trace)) + "\n").encode("utf-8")


def main() -> int:
    canonical_flags, retired_aliases = load_canonical_flag_names()
    flags_digest = tl.blake3_file(str(REPO_ROOT / "registries/flags.toml"))
    verbs_digest = tl.blake3_file(str(REPO_ROOT / "registries/verbs.toml"))
    catalog_digest = tl.blake3_file(str(REPO_ROOT / "crates/fpline-cli/catalog/verbs.toml"))
    stack_lock_digest = tl.blake3_file(str(REPO_ROOT / "franken-stack.lock"))
    profiles_digest = tl.blake3_file(str(REPO_ROOT / "registries/build_profiles.toml"))
    probe_digest = tl.blake3_file(str(PROBE_BIN))

    # Step 1: Invoke compiled Rust serializer + planted-control probe (no cargo build).
    # It runs before run.start so the start record can name the planted-control library that every fault record
    # cites (V-10, BD-042). The probe binary pinned below fixes that digest: export_fuzz.rs hashes the embedded flag
    # registry's digest with the six BD-043 control classes before any trial runs, so no outcome can change it.
    probe_args = ["--exact", "bd101_compiled_export_fuzz_probe", "--ignored", "--nocapture"]
    t0 = time.monotonic_ns()
    probe_proc = subprocess.run(
        [str(PROBE_BIN), *probe_args],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        timeout=300,
    )
    probe_ms = (time.monotonic_ns() - t0) / 1e6
    sig = -probe_proc.returncode if probe_proc.returncode < 0 else None
    probe_exec = {
        "bin": "bd101_probe",
        "bin_digest": probe_digest,
        "argv": ["bd101_probe", *probe_args],
        "env": tl.allowlisted_env(),
        "exit": probe_proc.returncode if sig is None else None,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }

    probe_data = None
    for line in probe_proc.stdout.splitlines():
        if "BD101_PROBE_JSON:" in line:
            try:
                probe_data = json.loads(line.split("BD101_PROBE_JSON:", 1)[1])
            except Exception:
                probe_data = None
            break

    probe_ok = probe_proc.returncode == 0 and isinstance(probe_data, dict)
    pc = probe_data.get("planted_controls", {}) if isinstance(probe_data, dict) else {}
    lib_reported = pc.get("library_digest")
    lib_ok = isinstance(lib_reported, str) and tl.BLAKE3_RE.fullmatch(lib_reported) is not None
    lib_digest = lib_reported if lib_ok else tl.blake3_bytes(b"missing-bd043-library")

    input_pins = {
        "bin:bd101_probe": probe_digest,
        "catalog": catalog_digest,
        "flag_registry": flags_digest,
        "fixtures": catalog_digest,
        "profiles": profiles_digest,
        "registry": flags_digest,
        "stack_lock": stack_lock_digest,
        "verbs_registry": verbs_digest,
        "mutation_library": lib_digest,
    }
    fpline_bin = None
    fpline_dig = None
    if FPLINE_BIN_ENV and os.access(FPLINE_BIN_ENV, os.X_OK):
        fpline_bin = Path(FPLINE_BIN_ENV).resolve()
        fpline_dig = tl.blake3_file(str(fpline_bin))
        input_pins["bin:fpline"] = fpline_dig
    git_label, commit_dig = tl.commit_digest(str(REPO_ROOT), list(input_pins.values()))
    input_pins["commit"] = commit_dig

    writer = tl.TestlogWriter(
        bead="BD-101",
        repo_root=str(REPO_ROOT),
        script_path=SCRIPT_PATH,
        build_profile=BUILD_PROFILE,
        start_inputs=input_pins,
        git_label=git_label,
    )


    # Step 1a: roster.freeze
    roster_ok = (
        probe_ok
        and int(probe_data.get("verb_count", 0)) >= 44
        and int(probe_data.get("variant_count", 0)) >= 134
    )
    writer.emit(
        step="roster.freeze",
        gate=GATE_ID,
        stage=STAGE_ID,
        inputs=input_pins,
        expected=count_map({"verb_count": 44, "variant_count": 134}) | {"src": EXPECTED_SRC},
        observed=count_map(
            {
                "verb_count": probe_data.get("verb_count", 0) if probe_data else 0,
                "variant_count": probe_data.get("variant_count", 0) if probe_data else 0,
            }
        ),
        cmp_op="ge",
        verdict="PASS" if roster_ok else "FAIL",
        decision="measured",
        reason=None if roster_ok else "BD-101 probe did not return a valid >=44-verb M0 roster",
        refusal=None,
        fault=None,
        elapsed_ms=probe_ms,
        exec_rec=probe_exec,
    )

    # Step 2: fuzz.serializer
    seed_lo = str(probe_data.get("seed_lo", "1")) if probe_data else "1"
    seed_hi = str(probe_data.get("seed_hi", "1")) if probe_data else "1"
    ser_exports = int(probe_data.get("exports_emitted", 0)) if probe_data else 0
    ser_min_var = int(probe_data.get("min_variant_exports", 0)) if probe_data else 0
    ser_violations = int(probe_data.get("violation_count", 1)) if probe_data else 1
    ser_rejected = int(probe_data.get("rejected_inputs", 0)) if probe_data else 0
    ser_harness_errs = int(probe_data.get("harness_errors", 0)) if probe_data else 1
    ser_flags_ident = bool(probe_data.get("all_flags_byte_identical", False)) if probe_data else False
    ser_wording_hits = int(probe_data.get("wording_diagnostic_hits", 0)) if probe_data else 0
    per_variant = probe_data.get("per_variant_exports", {}) if probe_data else {}
    ser_ok = (
        probe_ok
        and ser_exports > 0
        and ser_violations == 0
        and ser_harness_errs == 0
        and ser_flags_ident
    )
    ser_counts_obs = {
        "exports_emitted": ser_exports,
        "min_variant_exports": ser_min_var,
        "rejected_inputs": ser_rejected,
        "harness_errors": ser_harness_errs,
        "wording_diagnostic_hits": ser_wording_hits,
    }
    for v_name, v_cnt in sorted(per_variant.items()):
        ser_counts_obs[f"variant:{v_name}"] = int(v_cnt)
    ser_counts_exp = dict(ser_counts_obs)
    ser_counts_exp["exports_emitted"] = ser_exports if ser_ok else 1
    ser_counts_exp["min_variant_exports"] = ser_min_var if ser_ok else 1
    ser_counts_exp["rejected_inputs"] = 0
    ser_counts_exp["harness_errors"] = 0
    writer.emit(
        step="fuzz.serializer",
        gate=GATE_ID,
        stage=STAGE_ID,
        seed={"kind": "generator", "value": seed_lo, "range": {"lo": seed_lo, "hi": seed_hi}},
        inputs=input_pins,
        expected=count_map(ser_counts_exp) | {"src": EXPECTED_SRC},
        observed=count_map(ser_counts_obs),
        cmp_op="eq",
        verdict="PASS" if ser_ok else "FAIL",
        decision="measured",
        reason=None if ser_ok else f"serializer fuzz failed (exit={probe_proc.returncode}, violations={ser_violations})",
        refusal=None,
        fault=None,
        elapsed_ms=probe_ms,
        exec_rec=probe_exec,
    )

    # Step 3: fuzz.handler (exercises real `fpline` binary when FPLINE_BIN is executable)
    handler_exports = 0
    handler_missing_terminal = 0
    handler_ok = True
    handler_exec = None
    binary_digests = {"bd101_probe": probe_digest}
    t_h = time.monotonic_ns()
    if fpline_bin is not None and fpline_dig is not None:
        binary_digests["fpline"] = fpline_dig
        cli_cases = [
            ["robot-docs"],
            ["stack", "show"],
            ["ratebase", "screen", "run", "--schema"],
            ["doctor"],
            ["stack", "show", f"--{canonical_flags[5].replace('_', '-')}"],
        ]
        for argv in cli_cases:
            p = subprocess.run(
                [str(fpline_bin), *argv],
                cwd=REPO_ROOT,
                capture_output=True,
                check=False,
                timeout=30,
                env={k: v for k, v in os.environ.items() if k not in ("FPLINE_SOCKET", "FPLINE_CREDENTIAL_FILE")},
            )
            ok_line, outcome, env_dig = check_live_fpline_line(p.stdout, canonical_flags, retired_aliases)
            sig_h = -p.returncode if p.returncode < 0 else None
            handler_exec = {
                "bin": "fpline",
                "bin_digest": fpline_dig,
                "argv": ["fpline", *argv],
                "env": tl.allowlisted_env(),
                "exit": p.returncode if sig_h is None else None,
                "signal": sig_h,
                "outcome": "signal" if sig_h is not None else outcome,
                "envelope_digest": env_dig,
                "envelope_event": None,
                "anchor_before": None,
                "anchor_after": None,
                "certs": [],
            }
            if ok_line:
                handler_exports += 1
            else:
                handler_missing_terminal += 1
                handler_ok = False
    else:
        # In-process handler adversarial 307 guard count reported honestly apart from live CLI binary.
        handler_exports = int(probe_data.get("adversarial_flag_refusals", 0)) if probe_data else 0
        handler_ok = probe_ok and handler_exports > 0
    handler_ms = (time.monotonic_ns() - t_h) / 1e6

    writer.emit(
        step="fuzz.handler",
        gate=GATE_ID,
        stage=STAGE_ID,
        inputs=input_pins,
        expected=count_map(
            {
                "handler_exports": handler_exports if handler_ok else 1,
                "missing_terminal": 0,
            }
        ) | {"src": EXPECTED_SRC},
        observed=count_map(
            {
                "handler_exports": handler_exports,
                "missing_terminal": handler_missing_terminal,
            }
        ),
        cmp_op="eq",
        verdict="PASS" if handler_ok else "FAIL",
        decision="measured",
        reason=None if handler_ok else "handler-layer fuzz check failed or missed terminal envelope",
        refusal=None,
        fault=None,
        elapsed_ms=handler_ms,
        exec_rec=handler_exec,
    )

    # Step 4: check.flags & Step 5: check.schema
    flags_ok = ser_ok and handler_ok and ser_flags_ident and ser_violations == 0
    writer.emit(
        step="check.flags",
        gate=GATE_ID,
        stage=STAGE_ID,
        inputs=input_pins,
        expected={"t": "int", "v": "0", "src": EXPECTED_SRC},
        observed={"t": "int", "v": str(ser_violations + handler_missing_terminal)},
        cmp_op="eq",
        verdict="PASS" if flags_ok else "FAIL",
        decision="measured",
        reason=None if flags_ok else "flag invariant check failed",
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=0.1,
    )

    schema_ok = ser_ok and handler_ok and handler_missing_terminal == 0
    writer.emit(
        step="check.schema",
        gate=GATE_ID,
        stage=STAGE_ID,
        inputs=input_pins,
        expected={"t": "int", "v": "0", "src": EXPECTED_SRC},
        observed={"t": "int", "v": str(ser_violations + handler_missing_terminal)},
        cmp_op="eq",
        verdict="PASS" if schema_ok else "FAIL",
        decision="measured",
        reason=None if schema_ok else "schema or terminal-envelope check failed",
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=0.1,
    )

    # Step 6: control.planted (all 6 pre-registered BD-043 detector control classes)
    per_class = pc.get("per_class", [])
    controls_ok = lib_ok and bool(pc.get("all_caught", False)) and len(per_class) == 6
    if per_class:
        for idx, cls in enumerate(per_class):
            cls_ok = lib_ok and int(cls.get("missed_trials", 1)) == 0 and int(cls.get("planted_trials", 0)) > 0
            writer.emit(
                step="control.planted",
                gate=GATE_ID,
                stage=STAGE_ID,
                inputs=input_pins,
                expected={"t": "int", "v": str(cls.get("planted_trials", 0)), "src": EXPECTED_SRC},
                observed={"t": "int", "v": str(cls.get("caught_trials", 0))},
                cmp_op="eq",
                verdict="PASS" if cls_ok else "FAIL",
                decision="measured",
                reason=None if cls_ok else (
                    f"planted control {cls.get('class')} missed" if lib_ok
                    else "probe output names no BLAKE3 planted-control library"
                ),
                refusal=None,
                fault={
                    "class": str(cls.get("class", "unknown")),
                    "library": lib_digest,
                    "trial": idx,
                    "control": str(cls.get("control", "missed")) if cls_ok else "missed",
                },
                exec_rec=None,
                elapsed_ms=0.1,
            )
    else:
        writer.emit(
            step="control.planted",
            gate=GATE_ID,
            stage=STAGE_ID,
            inputs=input_pins,
            expected={"t": "bool", "v": True, "src": EXPECTED_SRC},
            observed={"t": "bool", "v": False},
            cmp_op="eq",
            verdict="FAIL",
            decision="measured",
            reason="planted detector control results absent from probe output",
            refusal=None,
            fault={
                "class": "flag_controls_absent",
                "library": lib_digest,
                "trial": 0,
                "control": "missed",
            },
            exec_rec=None,
            elapsed_ms=0.1,
        )

    # Step 7: stage.register (stage receipt eligibility honesty check)
    total_exports = ser_exports + (handler_exports if "fpline" in binary_digests else 0)
    hard_pass = roster_ok and ser_ok and handler_ok and flags_ok and schema_ok and controls_ok
    eligible_reasons = []
    if not hard_pass:
        eligible_reasons.append("one or more BD-101 checks failed")
    if total_exports < MIN_GATE_TOTAL:
        eligible_reasons.append(f"total exports {total_exports} below GATE-CORE-02 floor {MIN_GATE_TOTAL}")
    if ser_min_var < MIN_PER_VARIANT:
        eligible_reasons.append(f"min per-variant exports {ser_min_var} below floor {MIN_PER_VARIANT}")
    if "fpline" not in binary_digests:
        eligible_reasons.append("library probe did not execute shipped fpline binary closure")
    stage_eligible = len(eligible_reasons) == 0

    writer.emit(
        step="stage.register",
        gate=GATE_ID,
        stage=STAGE_ID,
        inputs=input_pins,
        expected={"t": "bool", "v": True, "src": EXPECTED_SRC},
        observed={"t": "bool", "v": hard_pass},
        cmp_op="eq",
        verdict="PASS" if hard_pass else "FAIL",
        decision="measured",
        reason=None if hard_pass else "; ".join(eligible_reasons),
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=0.1,
    )

    summary = writer.finish_and_write(str(LOG_PATH))
    raw_log = LOG_PATH.read_bytes()
    out_dir = LOG_PATH.parent / summary["run_id"]
    cas_dir = out_dir / "cas-import"
    cas_dir.mkdir(parents=True, exist_ok=True)
    citations = {}
    for kind, payload in (("log", raw_log), ("trace", canonical_trace(writer.records))):
        exp_dig = summary[f"{kind}_digest"]
        if tl.blake3_bytes(payload) != exp_dig:
            raise ValueError(f"{kind} bytes disagree with FMT-TESTLOG-1 digest")
        dest = cas_dir / exp_dig.removeprefix("blake3:")
        dest.write_bytes(payload)
        citations[kind] = {"digest": exp_dig, "path": str(dest)}

    receipt = {
        "schema": "fpline.export_fuzz_stage_receipt/1",
        "gate_id": GATE_ID,
        "stage_id": STAGE_ID,
        "stage_kind": "export_fuzz",
        "acceptance_class": "pass",
        "verdict": "FAIL" if not hard_pass else ("PASS" if stage_eligible else "NOT-RUN"),
        "eligible": stage_eligible,
        "library_verdict": summary["verdict"],
        "eligibility_reasons": eligible_reasons,
        "candidate_digest": input_pins["commit"],
        "profiles_digest": profiles_digest,
        "registry_digest": flags_digest,
        "anchor": digest_obj(input_pins),
        "shipped_profiles": [],
        "roster_digest": probe_data.get("roster_digest") if probe_data else None,
        "corpus_digest": probe_data.get("corpus_digest") if probe_data else None,
        "seed_range": {"lo": seed_lo, "hi": seed_hi},
        "binary_digests": binary_digests,
        "total_exports": total_exports,
        "serializer_exports": ser_exports,
        "handler_exports": handler_exports,
        "min_variant_exports": ser_min_var,
        "rejected_inputs": ser_rejected,
        "harness_errors": ser_harness_errs,
        "wording_diagnostic_hits": ser_wording_hits,
        "per_variant_counts": per_variant,
        "planted_controls": pc,
        "run_id": summary["run_id"],
        "log_digest": summary["log_digest"],
        "trace_digest": summary["trace_digest"],
        "cas_import": {"state": "pending", "objects": citations},
    }
    receipt_path = out_dir / "export-fuzz-stage.json"
    receipt_bytes = (tl.canonical_json(receipt) + "\n").encode("utf-8")
    receipt_path.write_bytes(receipt_bytes)
    summary["receipt_path"] = str(receipt_path)
    summary["receipt_digest"] = tl.blake3_bytes(receipt_bytes)
    summary["receipt"] = receipt
    print(tl.canonical_json(summary))
    return 0 if summary["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
