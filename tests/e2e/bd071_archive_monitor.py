"""BD-071 synthetic archive. Only the real local daemon and CLI evaluate it."""
import hashlib
import json
import os
import re
import subprocess
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
DAY = 86400
START = datetime(2026, 11, 1, tzinfo=timezone.utc)
CUT = int(START.timestamp()) + 30 * DAY
PAIR = dict(pipeline="ebb.alliance", dataset="ebb.oac")
GATE = "GATE-DATA-04"
CYCLES = ["timely", "evening", "id1", "id2", "id3"]


def sha(label):
    return hashlib.sha256(label.encode()).hexdigest()


def fixture(case):
    calendar, requests = [], []
    days = 29 if case == "short" else 30
    end = int(START.timestamp()) + days * DAY
    for offset in range(days):
        date = START + timedelta(days=offset)
        for index, cycle in enumerate(CYCLES):
            slot = dict(gas_day=date.date().isoformat(), cycle_or_window=cycle)
            label = f"{slot['gas_day']}/{cycle}"
            transactional = offset == 0 and index == 0
            calendar.append(dict(**PAIR, **slot, schema_digest=sha("v1"), transactional=transactional))
            at = int(date.timestamp()) + (index + 1) * 3600
            result = dict(**slot, observed_at=at + 1, active=True,
                          receipt_digest=sha("receipt/" + label), status="complete",
                          raw_sha256=sha("body/" + label), schema_digest=sha("v1"),
                          original_vintage=date.strftime("%Y-%m-%dT00:00:00Z"))
            requests.append(dict(**PAIR, request_digest=sha("request/" + label), requested_at=at,
                                 approved=True, odr="odr_fixture_071", kind="snapshot", result=result))
    age = 35 * DAY + int(case == "stale")
    requests.append(dict(**PAIR, request_digest=sha("probe request"), requested_at=end - age - 2,
                         approved=True, odr="odr_fixture_071", kind="retention_probe",
                         result=dict(observed_at=end - age, active=True, receipt_digest=sha("probe receipt"))))
    if case == "outage":
        requests[0]["result"] = None
    elif case == "drift":
        requests[1]["result"]["schema_digest"] = sha("v2")
    elif case == "revoked":
        requests[2]["result"]["active"] = False
        requests.append(dict(requests[2], request_digest=sha("denied"), approved=False, result=None))
    elif case == "duplicate":
        requests.append(requests[0])
        requests.reverse()
        calendar.reverse()
    elif case == "future":
        requests[-1]["result"]["observed_at"] = end + 1
    elif case == "early":
        requests[0]["requested_at"] = int(START.timestamp()) - 1
    elif case in {"wrong_feed", "customer_index", "service_feed"}:
        source, dataset = {"wrong_feed": ("ebb.gtn", "ebb.nonotice"),
                           "customer_index": ("ebb.nbpl", "ebb.ioc"),
                           "service_feed": ("ebb.alliance", "sys.gas.1")}[case]
        for row in calendar + requests:
            row.update(pipeline=source, dataset=dataset)
    elif case in {"crossing", "inside"}:
        requests[-1]["requested_at"] = int(START.timestamp()) - int(case == "crossing")
        requests[-1]["result"]["observed_at"] = int(START.timestamp())
    elif case == "relabel":
        requests[1]["result"]["receipt_digest"] = requests[0]["result"]["receipt_digest"]
    elif case not in {"full", "short", "stale", "other_world", "bad_pin", "misaligned"}:
        raise ValueError("unknown case")
    return dict(schema="fpline.archive-monitor/1", world="sho.deplocal.2" if case == "other_world" else km.WORLD,
                window_start=int(START.timestamp()) - int(case == "misaligned"),
                evaluated_at=end, admitted_monitor_days=days, calendar=calendar, requests=requests)


def check_smoke(v):
    return (v["target"] == "ebb_html_optional" and v["passed"] is True and v["seed"] == 0xbd071
            and v["executed"] == 1_000_000 == v["parsed"] + v["rejected"]
            and min(v["parsed"], v["rejected"]) > 0
            and all(v[k] == 0 for k in ["crashes", "hangs", "invalid_locators", "leaks", "flag_assertions"])
            and v["outside_base"] is True and v["outside_milestones"] is True
            and all(re.fullmatch("[a-f0-9]{64}", v[k]) and int(v[k], 16)
                    for k in ["corpus_digest", "verdict_digest"]))


def alarm_detected(data, kind, target, at, code):
    return any(a["kind"] == kind and a["target"] == target and a["detected_at"] == at
               and a["refusal_code"] == code and all(a[k] == v for k, v in PAIR.items())
               for a in data["alarms"])


def verify(case, d):
    if not (d["gate_id"] == GATE and d["world"] == km.WORLD and d["registered"] is False
            and d["outside_milestone_acceptance_closure"] is True
            and re.fullmatch("[0-9a-f]{64}", d["catalog_digest"]) and d["catalog_digest"] != "0" * 64
            and re.fullmatch("[0-9a-f]{64}", d["evaluation_digest"])):
        return False
    if case == "default":
        return (d["status"] == "pending" and d["basis"] == "no_evidence" and d["input_digest"] is None
                and d["window_start"] is None and d["evaluated_at"] is None and d["prior_probe_receipts"] == 0
                and d["admitted_monitor_days"] == d["distinct_requests"] == d["distinct_admissions"] == 0
                and d["alarms"] == [] and d["probes"] == [] and d["window_complete"] is False)
    days = 29 if case == "short" else 30
    expected = days * 5
    complete = expected - int(case in {"outage", "drift", "revoked"})
    current_probe = case in {"crossing", "inside"}
    age = 30 if current_probe else 36 if case == "stale" else 35
    status = "pending" if case == "short" else "pass" if current_probe or case in {"full", "duplicate"} else "fail"
    if not (d["basis"] == "offline_replay" and d["status"] == status and d["required_monitor_days"] == 30
            and d["evaluated_at"] == CUT - (30 - days) * DAY
            and d["window_start"] == int(START.timestamp())
            and d["calendar_days"] == d["admitted_monitor_days"] == days
            and d["window_complete"] is (days == 30)
            and d["admitted_complete_snapshots"] == complete and d["expected_snapshots"] == expected
            and d["coverage_bps"] == 10000 * complete // expected and d["coverage_meets_threshold"] is True
            and d["missed_90d_windows"] == int(case == "outage")
            and d["distinct_requests"] == expected + int(case in {"revoked", "inside"})
            and d["distinct_admissions"] == complete + int(current_probe)
            and d["prior_probe_receipts"] == int(not current_probe)
            and d["disallowed_admissions"] == d["disallowed_requests"] == int(case == "revoked")
            and d["probes"] == [dict(**PAIR, age_days=age,
                                    receipt_digest=sha("probe receipt"))]):
        return False
    if case == "outage":
        return all(alarm_detected(d, kind, "2026-11-01:timely", CUT, None) for kind in ["missed_90d", "outage"])
    if case == "drift":
        return alarm_detected(d, "schema_drift", "2026-11-01:evening", CUT - 30*DAY + 7201, 242)
    if case == "stale":
        return alarm_detected(d, "stale_probe", "retention_probe", CUT, 241)
    if case == "revoked":
        return (alarm_detected(d, "unapproved", "2026-11-01:id1", CUT - 30*DAY + 10801, 340)
                and alarm_detected(d, "unapproved", "request:" + sha("denied"), CUT - 30*DAY + 10800, 340))
    return d["alarms"] == []


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl071-", dir="/tmp"))
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    smoke = os.environ.get("FPLINE_TEST_INVENTORY")
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    pins.update(stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                fixtures=tl.blake3_file(smoke or __file__), mutation_library=tl.blake3_file(__file__))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter(bead="BD-071", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
                           start_inputs=pins, git_label=label, replay_argv=["bash", "tests/e2e/bd071_archive_monitor.sh"])

    def emit(step, ok, execution=None, elapsed=0, *, inputs=None, fault=None, refusal=None, stop=True):
        mutation = None
        decision = "refused" if refusal else "accepted"
        if fault:
            mutation = dict(library=pins["mutation_library"], trial=0, **{"class": fault},
                            control=f"archive.{fault}" if ok else "missed")
            decision = "caught" if ok else "missed"
        log.emit(step=step, gate=None if step == "fuzz_smoke_ebb_html" else GATE,
                 inputs=inputs or {"manifest": pins["fixtures"]},
                 expected={"t": "bool", "v": True, "src": "spec:BD-071"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=decision, reason=None if ok else step + " failed",
                 refusal=refusal, fault=mutation, exec_rec=execution, elapsed_ms=elapsed,
                 seed={"kind": "fixture", "value": str(0xbd071)})
        if not ok and stop:
            raise RuntimeError(step)

    def replay(case, step, fault=None, refusal_detail=None):
        folder = scratch / case
        folder.mkdir(mode=0o700)
        sock, op, owner, ci = (folder / k for k in ["s", "op", "owner", "ci"])
        config = None
        inputs = {"library": pins["mutation_library"]}
        if case != "default":
            path = folder / "archive.json"
            path.write_text(json.dumps(fixture(case), sort_keys=True, separators=(",", ":")), encoding="utf-8")
            inputs["archive"] = tl.blake3_file(str(path))
            config = (path, sha("wrong pin") if case == "bad_pin" else inputs["archive"].split(":")[1])
        proc = None
        try:
            try:
                proc = km._start_daemon(bins["fplined"], folder / "node", sock, op, owner, ci, archive_monitor=config)
            except RuntimeError as error:
                if refusal_detail is None:
                    raise
                emit(step, "rc=2: invalid archive monitor evidence: " + refusal_detail in str(error)
                     and not sock.exists() and not op.exists(), inputs=inputs, fault=fault)
                return
            if refusal_detail is not None:
                emit(step, False, inputs=inputs, fault=fault)
            client = km.Client(sock, bins["fpline"], pins["bin:fpline"])
            cmd = ["gate", "run", GATE]
            rc, env, _, execution, elapsed = client.invoke(op, cmd, "gate.run", {}, None)
            data = env["data"]
            ok = (rc == 0 and env["event"] == "result" and env["verb"] == "gate.run"
                  and env["refusal"] is None and len(env["flags"]) == 10
                  and all(flag is False for flag in env["flags"].values())
                  and (config is None or data["input_digest"] == config[1]) and verify(case, data))
            emit(step, ok, execution, elapsed, inputs=inputs, fault=fault)
            if case == "full":
                rc, env, _, ex, ms = client.invoke(op, cmd + ["--expected-digest", data["evaluation_digest"]],
                                                   "gate.run", {}, None)
                emit("pin.match", rc == 0 and env["data"] == data, ex, ms, inputs=inputs)
                rc, env, _, ex, ms = client.invoke(op, cmd + ["--expected-digest", sha("wrong")],
                                                   "gate.run", {}, None)
                reason = env["refusal"]
                emit("pin.wrong", rc == 7 and reason["code"] == "FPLINE-REF-614", ex, ms, inputs=inputs,
                     refusal=dict(code=reason["code"], title=reason["title"]))
            return data
        finally:
            km._stop_daemon(proc)

    try:
        empty = replay("default", "default_pending")
        emit("load_expected_calendar", len(fixture("full")["calendar"]) == 150)
        good = replay("full", "replay_admitted_window")
        emit("same_catalog", good["catalog_digest"] == empty["catalog_digest"])
        emit("coverage", good["admitted_complete_snapshots"] == good["expected_snapshots"] == 150)
        emit("missed_90d_windows", good["missed_90d_windows"] == 0)
        emit("probe_age", good["probes"][0]["age_days"] == 35)
        replay("short", "short_pending")
        replay("crossing", "probe_admitted_at_start")
        replay("inside", "probe_requested_at_start")
        replay("stale", "stale_probe", "stale_probe")
        replay("revoked", "withdrawn", "withdrawn")
        for case, detail in [("bad_pin", "duplicate, oversized or unpinned archive input"),
                             ("other_world", "archive world mismatch"),
                             ("future", "invalid observation time"),
                             ("early", "request outside archive window"),
                             ("misaligned", "archive window does not start on first gas day"),
                             ("wrong_feed", "pair outside installed archive scope"),
                             ("customer_index", "pair outside installed archive scope"),
                             ("service_feed", "pair outside installed archive scope"),
                             ("relabel", "invalid archive calendar or receipt lineage")]:
            replay(case, "reject." + case, case, detail)
        again = replay("duplicate", "reordered")
        emit("same_receipts", again["monitor_digest"] == good["monitor_digest"])
        outage = replay("outage", "inject_outage", "outage")
        drift = replay("drift", "inject_schema_drift", "schema_drift")
        emit("alarm_check", verify("outage", outage) and verify("drift", drift))
        verdict = json.loads(Path(smoke).read_text(encoding="utf-8"))
        emit("fuzz_smoke_ebb_html", check_smoke(verdict), inputs={"result": pins["fixtures"],
             "verdict": "blake3:" + verdict["verdict_digest"], "corpus": "blake3:" + verdict["corpus_digest"]})
    except (OSError, RuntimeError, KeyError, ValueError, TypeError, IndexError, subprocess.SubprocessError) as err:
        if not log.step_fail:
            emit("launch." + type(err).__name__.lower(), False, stop=False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
