"""Synthetic GTN exports. Only the actual daemon and CLI can supply observations."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
GATE = "KA-DATA-10"
START, SECOND, END = "2015-06-01", "2015-06-02", "2026-11-26"
URI = "2021-02-16"
CUT = 1796083200
CYCLES = ["TIM", "EVE", "ID1", "ID2", "ID3"]


def sha(s):
    return hashlib.sha256(s.encode()).hexdigest()


def compact(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def fixture(case):
    expected, pages = [], []

    def shape(day, count, width):
        locations = ["pt" + str(i) for i in range(count)]
        cycles = CYCLES[:width]
        expected.append(dict(gas_day=day, locations=locations, cycles=cycles))
        return [dict(tsp="006912885", location=point, cycle=cycle, gas_day=day,
                     posted_at=day + "T02:00:00Z", design=1000 + i, operating=950 + i,
                     scheduled=800 + j, oac=150 + i - j)
                for i, point in enumerate(locations) for j, cycle in enumerate(cycles)]

    def add(name, first, last, records, offset=0, total=None, status=200):
        body = compact(dict(rows=records, total=len(records) if total is None else total, unit="MMBtu"))
        pages.append(dict(request=sha(name + "/" + str(offset)), batch=sha(name), first=first, last=last,
                          offset=offset, requested_at=CUT - 20, observed_at=CUT - 10,
                          admitted=True, status=status, sha256=sha(body), body=body))

    early = shape(START, 56, 4)
    second = shape(SECOND, 56, 4)
    peak = shape(URI, 58, 5)
    add("first", START, START, early[:100], total=224)
    if case != "page":
        add("first", START, START, early[100:], offset=100, total=224)
    add("second", SECOND, SECOND, second)
    add("uri", URI, URI, peak)
    both = early + second
    if case == "truncation":
        both = both[:-1]
    if case == "value":
        both[-1] = dict(both[-1], scheduled=1)
    add("range", START, SECOND, both)
    if case == "hole":
        add("empty", "2015-06-03", "2015-06-03", [])
    if case == "duplicate":
        pages.append(pages[0].copy())
        pages.reverse()
        expected.reverse()
    if case == "retry":
        pages.append(dict(pages[0], request=sha("retry"), observed_at=CUT - 5))
    if case == "304":
        pages[3].update(status=304, body="", sha256=sha(""))
    if case == "bad_sha":
        pages[0]["sha256"] = sha("incorrect")
    if case == "collision":
        pages[1]["request"] = pages[0]["request"]
    if case == "denied":
        pages = [dict(p, admitted=False) for p in pages]
    claims = [dict(first=start, last="2026-01-01", gas_day="2018-06-01",
                   witness=sha("catalogue/" + start), **{"class": "purchasable"})
              for start in ("2016-01-01", "2023-01-01")]
    return dict(schema="fpline.archive-history/1", world=km.WORLD, anchor="anc_0000000000000001", catalogue=claims,
                source="ebb.gtn", dataset="ebb.oac" if case != "wrong_scope" else "ebb.ioc",
                terms_digest=sha("terms"), odr="odr_fixture_068", approval_receipt=sha("approval"),
                valid_from=CUT - 200, revoked_at=CUT - 15 if case == "revoke" else None,
                revocation_receipt=sha("withdrawal") if case == "revoke" else None, previous_probe=None,
                evaluated_at=CUT, first=START, last=END, expected=expected, pages=pages)


def valid_digest(value):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value) and value != "0" * 64


def expected_intervals(case):
    # Exact fixture boundaries. A single unknown span across the whole
    # history must not pass just because it contains a missing date.
    if case in {"revoke", "denied"}:
        return [dict(first=START, last=END, state="unknown")]
    if case == "page":
        result = [dict(first=START, last=START, state="incomplete"),
                  dict(first=SECOND, last=SECOND, state="served")]
    else:
        result = [dict(first=START, last=SECOND, state="served")]
    if case == "hole":
        result.append(dict(first="2015-06-03", last="2015-06-03", state="empty_reply"))
    return result + [
        dict(first="2015-06-04" if case == "hole" else "2015-06-03", last="2021-02-15", state="unknown"),
        dict(first=URI, last=URI, state="incomplete" if case == "304" else "served"),
        dict(first="2021-02-17", last=END, state="unknown"),
    ]


def check(case, frame, evidence):
    # Python equality otherwise accepts false for a zero count and true for one.
    counts = ["live_requests", "requests", "forward_reserve", "backfill_limit"]
    if case != "default":
        counts.extend(["body_bytes", "disallowed_requests", "denied_admissions", "unsupported_replies",
                       "two_day_matches", "two_day_mismatches"])
        if case not in {"revoke", "denied"}:
            counts.extend(["measured_days", "minimum_requests", "minimum_backfill_days"])
    if any(type(frame.get(key)) is not int for key in counts):
        return False
    if not (frame["gate_id"] == GATE and frame["world"] == km.WORLD and frame["status"] == "NOT-RUN"
            and frame["live_requests"] == 0 and frame["registered"] is False
            and frame["outside_milestone_acceptance_closure"] is True and frame["operational_use"] is False
            and frame["floor"] == "unknown" and frame["scheduled_is_measurement"] is False
            and frame["forward_reserve"] == 20 and frame["backfill_limit"] == 40
            and frame["source"] == "ebb.gtn" and frame["dataset"] == "ebb.oac"
            and frame["unit"] == "MMBtu" and frame["tsp"] == "006912885"
            and frame["parser"] == "gtn.historical-oac.export/1"
            and valid_digest(frame["evaluation_digest"]) and valid_digest(frame["catalog_digest"])):
        return False
    if not valid_digest(frame["gate_registry_digest"]):
        return False
    if frame["conditional_stages"] != [
            dict(stage=s, outcome="NOT-RUN", condition="cond:OPEN-EBB-HARVEST", archive_disposition=frame["disposition"])
            for s in ["KA-DATA-05/M3/gtn-capacity", "KA-DATA-09/M3/gtn-final-cycle"]]:
        return False
    if frame["refusal_code"] != (340 if case in {"denied", "revoke"} else None):
        return False
    if case == "default":
        return (frame["basis"] == "no_evidence" and frame["input_digest"] is None
                and frame["disposition"] == "unavailable" and frame["requests"] == 0
                and frame["first_observed"] is None and frame["postings"] == [])
    unique = {r["request"]: r for r in evidence["pages"]}
    if frame["intervals"] != expected_intervals(case):
        return False
    if frame["catalogue"] != [
            dict(gas_day="2018-06-01", witness=row["witness"], state=state, operational_use=False)
            for row, state in zip(evidence["catalogue"], ["purchasable", "unknown"])]:
        return False
    if not (frame["basis"] == "offline_replay" and valid_digest(frame["checkpoint"])
            and frame["requests"] == len(unique) and frame["disallowed_requests"] == 0
            and frame["body_bytes"] == sum(len(r["body"].encode()) for r in unique.values())
            and all(frame[k] == evidence[k] for k in ("anchor", "terms_digest", "odr", "approval_receipt",
                    "valid_from", "revoked_at", "revocation_receipt", "previous_probe", "evaluated_at", "first", "last"))):
        return False
    if case in {"revoke", "denied"}:
        return (frame["disposition"] == "refused" and frame["denied_admissions"] == len(unique)
                and frame["first_observed"] is None and frame["last_observed"] is None
                and all(frame[key] == [] for key in ("postings", "holes", "empty_replies", "pagination_gaps"))
                and frame["two_day_matches"] == frame["two_day_mismatches"] == frame["unsupported_replies"] == 0
                and frame["minimum_requests"] is None and frame["measured_days"] is None
                and frame["minimum_backfill_days"] is None)
    incomplete = case in {"truncation", "page", "value", "304"}
    bad_union = case in {"truncation", "page", "value"}
    if not (frame["disposition"] == ("incomplete" if incomplete else "observed")
            and frame["denied_admissions"] == 0 and frame["unsupported_replies"] == int(case == "304")
            and frame["first_observed"] == (SECOND if case == "page" else START)
            and frame["last_observed"] == (SECOND if case == "304" else URI)
            and frame["measured_days"] == (1 if incomplete else 2)
            and frame["minimum_requests"] == (4197 if incomplete else 2099)
            and frame["minimum_backfill_days"] == (105 if incomplete else 53)
            and frame["two_day_matches"] == int(not bad_union) and frame["two_day_mismatches"] == int(bad_union)):
        return False
    expected_gaps = [dict(first=START, last=START, batch=sha("first"), next_offset=100)] if case == "page" else []
    if frame["pagination_gaps"] != expected_gaps or frame["holes"] != (["2015-06-03"] if case == "hole" else []):
        return False
    if case == "hole":
        empty = evidence["pages"][-1]
        if frame["empty_replies"] != [dict(gas_day="2015-06-03", sha256=empty["sha256"])]:
            return False
    elif frame["empty_replies"]:
        return False
    # Reconstruct the complete expected set directly from singleton page bytes.
    # Range observations cannot replace any singleton, nor can later retries
    # rewrite the archived posting's original locator and retrieval instant.
    expected = {}
    for p in unique.values():
        if (p["first"] != p["last"] or p["status"] != 200 or p["request"] == sha("retry")
                or (case == "page" and p["first"] == START)):
            continue
        for index, row in enumerate(json.loads(p["body"])["rows"]):
            key = (row["gas_day"], row["location"], row["cycle"])
            expected[key] = dict(gas_day=key[0], point=key[1], cycle=key[2], original_vintage=row["posted_at"],
                                 observed_at=p["observed_at"], locator=f"/rows/{index}", request=p["request"],
                                 source_sha256=p["sha256"], design=row["design"], operating=row["operating"],
                                 scheduled=row["scheduled"], oac=row["oac"])
    actual = {(r["gas_day"], r["point"], r["cycle"]): r for r in frame["postings"]}
    return (len(actual) == len(frame["postings"]) == (738 - 224 * (case == "page") - 290 * (case == "304"))
            and actual == expected)


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl068-", dir="/tmp"))
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ["fpline", "fplined"]}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    pins.update(stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                fixtures=tl.blake3_file(__file__), mutation_library=tl.blake3_file(__file__))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter(bead="BD-068", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
                           start_inputs=pins, git_label=label, replay_argv=["bash", "tests/e2e/bd068_gtn_backfill.sh"])

    def emit(step, ok, inputs, execution=None, elapsed=0, fault=None, refuse=None, stop=True):
        mutation = None
        decision = "refused" if refuse else "accepted"
        if fault:
            mutation = {"class": fault, "trial": 0, "library": pins["mutation_library"],
                        "control": "archive." + fault if ok else "missed"}
            decision = "caught" if ok else "missed"
        log.emit(step=step, gate=GATE, inputs=inputs, expected={"t": "bool", "v": True, "src": "spec:BD-068"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=decision, reason=None if ok else step + " failed", refusal=refuse, fault=mutation,
                 exec_rec=execution, elapsed_ms=elapsed, seed={"kind": "fixture", "value": "68"})
        if stop and not ok:
            raise RuntimeError(step)

    def run(case, step, fault=None, rejection=None):
        directory = scratch / case
        directory.mkdir(mode=0o700)
        sock, op, owner, ci = (directory / name for name in ["s", "op", "owner", "ci"])
        inputs = {"manifest": pins["fixtures"]}
        config, evidence, proc = None, None, None
        if case != "default":
            evidence = fixture(case)
            path = directory / "history.json"
            path.write_text(compact(evidence), encoding="utf-8")
            inputs["capture"] = tl.blake3_file(str(path))
            config = path, sha("wrong") if case == "pin" else inputs["capture"].split(":")[1]
        try:
            try:
                proc = km._start_daemon(bins["fplined"], directory / "node", sock, op, owner, ci,
                                        archive_history=config)
            except RuntimeError as err:
                if not rejection:
                    raise
                emit(step, "rc=2: invalid archive history evidence: " + rejection in str(err)
                     and not sock.exists() and not op.exists(), inputs, fault=fault)
                return
            if rejection:
                emit(step, False, inputs, fault=fault)
            client = km.Client(sock, bins["fpline"], pins["bin:fpline"])
            cmd = ["gate", "run", GATE]
            rc, env, _, execution, ms = client.invoke(op, cmd, "gate.run", {}, None)
            d = env["data"]
            ok = (rc == 0 and env["event"] == "result" and env["verb"] == "gate.run"
                  and env["refusal"] is None and len(env["flags"]) == 10
                  and all(flag is False for flag in env["flags"].values())
                  and (not config or d["input_digest"] == config[1]) and check(case, d, evidence))
            emit(step, ok, inputs, execution, ms, fault=fault)
            if case == "full":
                rc, repeat, _, execution, ms = client.invoke(op, cmd + ["--expected-digest", d["evaluation_digest"]],
                                                              "gate.run", {}, None)
                emit("digest.replay", rc == 0 and repeat["data"] == d, inputs, execution, ms)
                rc, denied, _, execution, ms = client.invoke(op, cmd + ["--expected-digest", sha("wrong")],
                                                              "gate.run", {}, None)
                reason = denied["refusal"]
                emit("digest.conflict", rc == 7 and reason["code"] == "FPLINE-REF-614", inputs, execution, ms,
                     refuse=dict(code=reason["code"], title=reason["title"]))
            return d
        finally:
            km._stop_daemon(proc)

    try:
        run("default", "posture_check")
        full = run("full", "range_validate_two_days")
        observed = {"result": "blake3:" + full["evaluation_digest"]}
        emit("probe_per_dataset", full["first_observed"] == START and full["floor"] == "unknown", observed)
        emit("size_plan", full["minimum_requests"] == 2099 and full["requests"] == 5, observed)
        again = run("duplicate", "reordered")
        retry = run("retry", "retried")
        emit("backfill_checkpointed", full["checkpoint"] == again["checkpoint"] != retry["checkpoint"]
             and full["postings"] == retry["postings"] == again["postings"], observed)
        emit("forward_reserve_audit", full["backfill_limit"] == 40 and full["forward_reserve"] == 20
             and full["minimum_backfill_days"] == 53, observed)
        emit("ka_data_10_replay", sum(p["gas_day"] == URI for p in full["postings"]) == 290
             and sum(p["gas_day"] == START for p in full["postings"]) == 224, observed)
        for kind in ["truncation", "hole", "revoke", "value", "page", "304", "denied"]:
            run(kind, "fault_" + kind, kind)
        for kind, reason in [("pin", "duplicate, oversized or unpinned archive input"),
                             ("bad_sha", "invalid capture time, window, status or SHA-256"),
                             ("wrong_scope", "expected installed GTN Historical OAC scope"),
                             ("collision", "conflicting archive request identity")]:
            run(kind, "reject." + kind, kind, reason)
    except (OSError, RuntimeError, KeyError, TypeError, ValueError, IndexError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            emit("launch." + type(exc).__name__.lower(), False, {"manifest": pins["fixtures"]}, stop=False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
