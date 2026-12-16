"""Controlled D-14 replay. Synthetic panels never establish GATE-DATA-08."""
import json
import os
import subprocess
import tempfile
from datetime import date
from pathlib import Path

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
FAULTS = {"complete": None, "missing": date(2024, 2, 29), "duplicate": date(2025, 5, 2)}


def windows():
    """Freeze titles and denominators independently of the received windows."""
    for year in (2023, 2024, 2025):
        end = date(year + 1, 1, 1)
        yield ("annual", year, None), date(year, 1, 1), end
        for q in range(1, 5):
            start = date(year, 3 * q - 2, 1)
            yield ("quarter", year, q), start, end if q == 4 else date(year, 3 * q + 1, 1)


def check_window(row, start, end, case, affected):
    # The controlled deployment uses UTC. Check half-open periods independently.
    def seconds(day):
        return (day - date(1970, 1, 1)).days * 86400

    if not row or row["period"] != {"start_unix_seconds": seconds(start),
                                    "end_unix_seconds": seconds(end), "end_exclusive": True}:
        return False
    for category in ("missing", "duplicate", "unavailable"):
        dates = [FAULTS[case].isoformat()] if affected and case == category else []
        if row[category + "_days"] != {"count": len(dates), "dates": dates}:
            return False
    if affected:
        return (row["coverage_rule_state"] == "failed" and isinstance(row["refusal"], dict)
                and row["refusal"].get("refusal_code") == 270 and bool(row["refusal"].get("reason"))
                and row["numerator_dth_exact"] is None and row["ratio_exact"] is None
                and row["lower_ratio_exact"] is None)
    days = (end - start).days
    return (
        row["coverage_rule_state"] == "qualified" and row["refusal"] is None
        and row["numerator_dth_exact"] == f"{days * 90}/1"
        and row["receipts_dth_exact"] == f"{days * 100}/1"
        and row["ratio_exact"] == "9/10" and row["lower_ratio_exact"] == "891/1000"
    )


def check_panel(data, inventory, report=None):
    """Check exact filing receipts, reported Dth, uncertainty and every date fault."""
    case, anchor = inventory["case"], inventory["anchor"]
    fault = FAULTS[case]
    coverage, provenance = data["coverage"], data["provenance"]
    if not (
        data["input_anchor"] == provenance["input_anchor"] == anchor
        and data["case_year"] == coverage["last_complete_year"] == 2025
        and data["qualified"] is (fault is None)
        and data["assured"] is False and data["system_slot_promoted"] is False
        and data["vintage"] == "latest-at-cut"
        and coverage["system"] == "main" and coverage["company_id"] == "C001060"
        and coverage["id"] == "bcv_" + coverage["fingerprint"]
        and len(coverage["fingerprint"]) == 64
        and coverage["coverage_rule_state"] == ("failed" if fault else "qualified")
        and coverage["series_kind"] == "reported_gas_energy"
        and coverage["heat_basis"]["kind"] == "daily"
        and coverage["meter_independence"] == "unknown"
        and coverage["adverse_heat_bound"]["adverse_fraction_exact"] == "1/100"
        and coverage["required_annual_windows"] == len(data["source_slots"]["annual_receipts"]) == 3
        and coverage["required_quarter_windows"] == len(data["source_slots"]["quarterly_receipts"]) == 12
        and provenance["selected_capture"]["source_sha256"] == inventory["source_sha256"]
        and len(coverage["windows"]) == 15
    ):
        return False
    actual = {}
    for row in coverage["windows"]:
        window = row["window"]
        key = (window["kind"], window["year"], window["quarter"])
        actual.setdefault(key, []).append(row)
    ok = True
    for key, start, end in windows():
        rows = actual.get(key, [])
        affected = fault is not None and start <= fault < end
        passed = len(rows) == 1 and check_window(rows[0], start, end, case, affected)
        if report:
            label = "annual" if key[2] is None else f"q{key[2]}"
            suffix = f".{case}.{fault:%Y%m%d}" if affected else ""
            report(f"window.{key[1]}.{label}{suffix}", passed)
        ok = ok and passed
    return ok


def check_question(data, inventory, direct, *, hidden=False):
    """The question must carry exactly the same read, including a measured 254."""
    steps = data["steps"]
    if not (data["question_id"] == "Q-DATA-04" and data["pinned_anchor"] == inventory["anchor"]
            and data["authority_unchanged"] is True and data["next_action"] is None
            and data["expected_refusals"] == [254] and data["steps_executed"] == len(steps) == 1):
        return False
    step = steps[0]
    envelope = step["envelope"]
    measured_failure = not hidden and inventory["case"] != "complete"
    code = 270 if hidden else (254 if measured_failure else None)
    refusal = envelope.get("refusal")
    return (
        step["class"] == "read" and step["verb"] == envelope["verb"] == "survey.coverage.show"
        and envelope["anchor"] == inventory["anchor"]
        and step["ok"] is (code is None) and step["exit_code"] == (3 if code else 0)
        and data["answered_by_expected_refusal"] is step["expected_refusal_answer"] is measured_failure
        and envelope["event"] == ("refusal" if code else "result")
        and (refusal["code"] == f"FPLINE-REF-{code}" if code else refusal is None)
        # Python container equality conflates false with 0, including for the
        # assurance and slot-promotion flags. Compare typed JSON values.
        and json.dumps(envelope["data"], sort_keys=True) == json.dumps(direct, sort_keys=True)
    )


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl059-", dir="/tmp"))
    binaries = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True))
                for k in ("fpline", "fplined")}
    inventory_path = os.environ.get("FPLINE_TEST_INVENTORY")
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in binaries.items()}
    pins.update(stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                question_registry=tl.blake3_file(str(ROOT / "registries/questions.toml")),
                fixtures=tl.blake3_file(inventory_path or __file__))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter(
        bead="BD-059", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        start_inputs=pins, git_label=label, replay_argv=["bash", "tests/e2e/bd059_boundary_coverage.sh"])
    proc = previous = None

    def emit(step, ok, execution=None, elapsed=0, refusal=None):
        source = "spec:BD-048" if step.startswith(("question", "restart.question")) else "spec:BD-059"
        log.emit(step=step, gate=None, stage=None, inputs={"manifest": pins["fixtures"]},
                 expected={"t": "bool", "v": True, "src": source},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else "accepted", reason=None if ok else step + " failed",
                 refusal=refusal, fault=None, exec_rec=execution, elapsed_ms=elapsed)

    try:
        for epoch in range(2):
            paths = scratch / str(epoch)
            paths.mkdir()
            sock, op, owner, ci = (paths / name for name in ("sock", "op", "owner", "ci"))
            config = os.environ.get("FPLINE_TEST_OWNER")
            proc = km._start_daemon(binaries["fplined"], Path(os.environ.get("FPLINE_TEST_CAPTURE_DIR", paths / "node")),
                                    sock, op, owner, ci, filing_config=Path(config) if config else None)
            client = km.Client(sock, binaries["fpline"], pins["bin:fpline"])
            inventory = json.loads(Path(inventory_path).read_text(encoding="utf-8"))
            anchor = inventory["anchor"]

            def invoke(step, credential, system, rc, code, verify, *, question=False):
                verb = "question.run" if question else "survey.coverage.show"
                words = (["question", "run", "Q-DATA-04", "--system", system] if question else
                         ["survey", "coverage", "show", system])
                words.extend(["--company-id", "C001060", "--year", "2025", "--as-of", anchor])
                actual, reply, _, execution, elapsed = client.invoke(
                    credential, words, verb, {}, None, anchor_before=None)
                refusal = reply.get("refusal")
                observed = refusal["code"] if refusal else None
                ok = (actual, observed) == (rc, "FPLINE-REF-" + str(code) if code else None)
                ok = ok and reply["verb"] == verb and reply["event"] == ("refusal" if code else "result")
                if question or code in (None, 254):
                    ok = ok and reply["anchor"] == anchor
                data = reply.get("data") or {}
                try:
                    ok = ok and verify(data)
                except (KeyError, TypeError, IndexError, ValueError):
                    ok = False
                emit(step, ok, execution, elapsed, {"code": observed, "title": refusal["title"]} if refusal else None)
                if not ok:
                    raise RuntimeError(step)
                return data

            rc, code = (0, None) if inventory["case"] == "complete" else (3, 254)
            result = invoke("restart.panel" if epoch else "panel", op, "main", rc, code,
                            lambda d: check_panel(d, inventory, None if epoch else emit)
                            and (not epoch or d == previous))
            invoke("restart.question" if epoch else "question", op, "main", 0, None,
                   lambda d: check_question(d, inventory, result), question=True)
            if not epoch:
                previous = result

                def hidden(d):
                    return not set(d).intersection({"coverage", "provenance", "source_slots", "qualified", "declaration_digest"})

                unavailable = invoke("wrong.system", op, "unrelated", 3, 270, hidden)
                invoke("question.wrong.system", op, "unrelated", 3, 270,
                       lambda d: check_question(d, inventory, unavailable, hidden=True), question=True)
                invoke("unauthorized", ci, "main", 7, 306, hidden)
            km._stop_daemon(proc)
            proc = None
    except (OSError, RuntimeError, KeyError, IndexError, TypeError, ValueError, subprocess.SubprocessError) as err:
        if not log.step_fail:
            emit(("launch." if proc is None else "invoke.") + type(err).__name__.lower(), False)
    finally:
        km._stop_daemon(proc)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
