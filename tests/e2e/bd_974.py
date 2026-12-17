"""Q-DATA-05 on synthetic, pinned GTN pages. No live probe or grant."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl
from bd068_gtn_backfill import compact, sha, CUT

ROOT = Path(__file__).resolve().parents[2]
Q = "Q-DATA-05"
DAYS = [f"2015-06-0{i}" for i in range(1, 6)]
EARLY, LATE = "anc_0000000000000001", "anc_0000000000000002"


def span(i, j):
    return dict(first=DAYS[i-1], last=DAYS[j-1])


def history(case):
    """One independent expected point/cycle per day. Replays do not grant collection rights."""
    expected = [dict(gas_day=d, locations=["p1"], cycles=["TIM"]) for d in DAYS]
    pages = []

    def add(name, i, j, when, status=200):
        rows = [dict(gas_day=d, tsp="006912885", location="p1", cycle="TIM", posted_at=d + "T02:00:00Z",
                     design=100, operating=90, scheduled=50, oac=40) for d in DAYS[i-1:j]]
        body = compact(dict(unit="MMBtu", total=len(rows), rows=rows))
        pages.append(dict(request=sha(name), batch=sha("batch/" + name), offset=0, **span(i, j),
                          requested_at=when-1, observed_at=when, status=status, admitted=True,
                          body=body, sha256=sha(body)))

    for i in [1, 2, 4, 5]:
        add(str(i), i, i, CUT-50+i)
    add("again", 2, 2, CUT-30)
    add("overlap", 1, 2, CUT-20)
    if case == "late":
        add("late", 3, 3, CUT+1)
    if case == "challenge":
        add("blocked", 3, 3, CUT-10, 403)
    if case == "reordered":
        expected.reverse()
        pages.reverse()
    if case == "empty":
        pages.clear()
    if case == "split":
        pages.pop()
    return dict(schema="fpline.archive-history/1", world=km.WORLD, source="ebb.gtn", dataset="ebb.oac",
                anchor=LATE if case == "late" else EARLY, catalogue=[], terms_digest=sha("terms"),
                odr="odr_fixture_974", approval_receipt=sha("approval"), valid_from=CUT-200,
                revoked_at=CUT-5 if case == "revoked" else None,
                revocation_receipt=sha("revoked") if case == "revoked" else None, previous_probe=None,
                evaluated_at=CUT+2 if case == "late" else (4102444800 if case == "future" else CUT),
                **span(1, 5), expected=expected, pages=pages)


def governor(node):
    return {str(path.relative_to(node)): tl.blake3_file(str(path))
            for path in node.rglob("*") if path.is_file() and
            any(tag in str(path.relative_to(node)) for tag in ("harvest", "cursor", "governor", "budget"))}


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl974-", dir="/tmp"))
    bins = {name: str(Path(os.environ[name.upper() + "_BIN"]).resolve(strict=True))
            for name in ("fpline", "fplined")}
    inputs = {"bin:" + key: tl.blake3_file(path) for key, path in bins.items()}
    inputs.update(stack_lock=tl.blake3_file("franken-stack.lock"),
                  registry=tl.blake3_file("registries/questions.toml"),
                  sources=tl.blake3_file("registries/sources.toml"),
                  fixtures=tl.blake3_file(__file__), mutation_library=tl.blake3_file(__file__),
                  replay=tl.blake3_file("tests/e2e/bd068_gtn_backfill.py"),
                  client=tl.blake3_file("tests/e2e/keys_m0_matrix.py"))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter("BD-974", str(ROOT), __file__, "m0", inputs, label,
                           replay_argv=["bash", "tests/e2e/bd-974.sh"])
    pin = {}
    stage = "startup"

    def emit(step, ok, execution=None, elapsed=0, refusal=None, fault=None, detail=None):
        control = None
        if fault:
            control = {"class": fault, "trial": 0, "library": inputs["mutation_library"],
                       "control": "retention" if ok else "missed"}
        decision = ("caught" if ok else "missed") if fault else ("refused" if refusal else "measured")
        evidence = dict(pin)
        if detail is not None:
            evidence["observation"] = tl.blake3_bytes(compact(detail).encode())
        log.emit(step=step, gate="GATE-QST-01", stage="M0", inputs=evidence,
                 expected={"t": "bool", "v": True, "src": "spec:BD-974/" + step},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=decision, reason=None if ok else step + " failed", refusal=refusal, fault=control,
                 exec_rec=execution, elapsed_ms=elapsed, seed={"kind": "fixture", "value": "974"})
        if not ok:
            raise RuntimeError(step)

    def session(case, visit, node):
        nonlocal pin, stage
        stage = visit
        pin = {"fixture": inputs["fixtures"]}
        directory = scratch / visit
        directory.mkdir(mode=0o700)
        sock, op, owner, ci = (directory / name for name in ["s", "op", "owner", "ci"])
        config = None
        if case != "public":
            path = directory / "history.json"
            path.write_text(compact(history(case)))
            pin["archive"] = tl.blake3_file(str(path))
            config = path, pin["archive"].split(":")[1]
        proc = km._start_daemon(bins["fplined"], node, sock, op, owner, ci, archive_history=config)
        try:
            cli = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            head = cli.current_anchor(op)
            if not head:
                raise RuntimeError("no published anchor")
            cut = LATE if case == "late" else EARLY

            def call(step, argv, verb, check, code=None):
                nonlocal stage
                stage = visit + "." + step
                rc, frame, _, execution, ms = cli.invoke(op, argv, verb, {}, None, anchor_before=head)
                result = frame.get("data", {})
                refusal = frame.get("refusal")
                if code:
                    valid = (rc == {201: 2, 240: 3, 340: 7, 342: 7, 561: 6}[code]
                             and frame["event"] == "refusal" and refusal
                             and refusal["code"] == f"FPLINE-REF-{code:03d}"
                             and all(a["verb_id"] in (None, "explain.id")
                                     for a in frame["next_actions"] + refusal["fix"])
                             and not any(key in compact(result) for key in
                                         ['"postings"', '"approval_receipt"', '"input_digest"', 'survey.source.harvest']))
                else:
                    valid = rc == 0 and frame["event"] == "result" and not refusal
                ok = bool(valid and frame["verb"] == verb and check(result, frame))
                observed = dict(code=refusal["code"], title=refusal["title"]) if refusal else None
                emit(stage, ok, execution, ms, observed, "retention_" + str(code) if code else None)
                return result

            before = call("before", ["anchor", "show"], "anchor.show", lambda d, _: d["anchor_id"] == head)
            budget = governor(node)
            if case == "public":
                call("list", ["question", "list", "--reader", "INTEG"], "question.list",
                     lambda d, _: [q["fixture"] for q in d["questions"] if q["id"] == Q] == ["FIX-PUB-1"])
                call("show", ["question", "show", Q], "question.show",
                     lambda d, _: d["card"]["id"] == Q and d["card"]["expected_refusals"] == [340, 342]
                     and [s["verb"] for s in d["card"]["recipe"]] == ["survey.source.show"])
                call("legacy", ["survey", "source", "show", "ferc.ecollection"], "survey.source.show",
                     lambda d, _: d["source_key"] == "ferc.ecollection" and "retention" not in d)

            def pair(name, source="ebb.gtn", dataset="ebb.oac", evidence=False, code=None, anchor=cut):
                flags = ["--dataset", dataset, "--as-of", anchor]
                if evidence:
                    flags.extend(["--retention-view", "evidence"])
                def selected(d, frame):
                    return code or (frame["anchor"] == anchor and d["source_key"] == source
                                    and d["dataset"] == dataset and d["input_anchor"] == anchor
                                    and d["process_transport_attempts"] == 0
                                    and d["retention"]["collection_enabled"] is False
                                    and d["retention"]["floor"] == "unknown")
                direct = call(name + ".direct", ["survey", "source", "show", source] + flags,
                              "survey.source.show", selected, code)
                def matches(d, frame):
                    return (d["authority_unchanged"] and d["pinned_anchor"] == anchor
                            and d["steps_executed"] == 1 and d["next_action"] is None
                            and d["steps"][0]["verb"] == "survey.source.show"
                            and compact(d["steps"][0]["envelope"]["data"]) == compact(direct)
                            and (code or frame["anchor"] == anchor))
                call(name + ".question", ["question", "run", Q, "--pipeline", source] + flags,
                     "question.run", matches, code)
                return direct.get("retention")

            summary = pair("summary")
            historical = summary["historical"]
            emit(visit + ".reference", summary["state"] == "historical_observation"
                 and historical["observed_on"] == "2026-11-27" and historical["first_observed"] == DAYS[0]
                 and historical["dense_coverage_verified"] is False and summary["observed_span"] is None
                 and summary["planning_horizon"]["last"] == "2026-11-26"
                 and not summary["verified_intervals"] and "input_digest" not in summary)
            answer = None
            if case == "public":
                empty = pair("nbpl", "ebb.nbpl")
                emit("public.empty", empty["state"] == "no_probes" and empty["historical"] is None
                     and empty["observed_span"] is None and empty["planning_horizon"] is None)
                pair("missing", "ebb.missing", code=240)
                pair("mismatch", dataset="ebb.nonotice", code=201)
                pair("ioc", dataset="ebb.ioc", code=201)
                pair("unresolved", evidence=True, code=340)
            elif case in ("challenge", "revoked", "future"):
                pair("denial", evidence=True, code={"challenge": 342, "revoked": 340, "future": 561}[case])
            else:
                answer = pair("archive", evidence=True)
                if case == "late":
                    pair("older", evidence=True, code=561, anchor=EARLY)
                if case == "empty":
                    valid = (answer["observed_span"] is None and answer["last_success_unix_secs"] is None
                             and not answer["verified_intervals"] and answer["state"] == "no_probes")
                else:
                    full = case == "late"
                    valid = (answer["state"] == ("verified" if full else "partial")
                             and answer["last_success_unix_secs"] == (CUT+1 if full else CUT-30 if case == "split" else CUT-20)
                             and answer["verified_intervals"] == ([span(1, 5)] if full else [span(1, 2), span(4, 5)])
                             and answer["gaps"] == ([] if full else [dict(span=span(3, 3), reason="unknown")])
                             and answer["requested_span"] == answer["observed_span"] == span(1, 5)
                             and answer["recorded_requests"] == (5 if case == "split" else 6 + int(full)))
                emit(visit + ".coverage", valid and answer["input_digest"] == config[1], detail=answer)
            # Count again after each failure and retry. The counter belongs to the
            # daemon process, so even a failed transport before this read is visible.
            pair("repeat", "ebb.viking")
            call("unchanged", ["anchor", "show"], "anchor.show",
                 lambda d, _: d == before and governor(node) == budget)
            return answer
        finally:
            km._stop_daemon(proc)

    try:
        session("public", "public", scratch / "public-node")
        durable = scratch / "persistent"
        old = session("early", "early", durable)
        new = session("late", "late", durable)
        replay = session("early", "restart", durable)
        emit("restart.same_cut", old == replay and old["checkpoint"] != new["checkpoint"])
        reordered = session("reordered", "reordered", scratch / "reordered-node")
        split = session("split", "split", scratch / "split-node")
        emit("order.invariant", reordered["checkpoint"] == old["checkpoint"]
             and all(reordered[k] == old[k] == split[k] for k in ("verified_intervals", "gaps", "observed_span")))
        for case in ["empty", "challenge", "revoked", "future"]:
            session(case, case, scratch / (case + "-node"))
    except (OSError, RuntimeError, ValueError, IndexError, TypeError, KeyError, subprocess.SubprocessError) as exc:
        print(f"BD-974 {stage} failed ({type(exc).__name__})", file=sys.stderr)
        if not log.step_fail:
            emit_failure = stage + ".failed"
            log.emit(step=emit_failure, gate="GATE-QST-01", stage="M0", inputs=pin,
                     expected={"t": "bool", "v": True, "src": "spec:BD-974/launch"},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="refused",
                     reason=type(exc).__name__, refusal=None, fault=None, exec_rec=None, elapsed_ms=0)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, KeyError, ValueError, OSError) as error:
        print(f"BD-974 invalid or missing evidence ({type(error).__name__})", file=sys.stderr)
        sys.exit(8)
