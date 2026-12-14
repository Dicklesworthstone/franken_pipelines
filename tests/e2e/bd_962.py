"""Real CLI and daemon, isolated shadow ledger, no installed filing captures."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

import keys_m0_matrix as matrix
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
CLI = str(Path(os.environ["FPLINE_BIN"]).resolve(strict=True))
DAEMON = str(Path(os.environ["FPLINED_BIN"]).resolve(strict=True))
EVENTS = [
    ("M0/multiplier", "PASS"),
    ("M0/multiplier", "FAIL"),
    ("M0/ceiling-nowcast", "PASS"),
    ("M0/multiplier", "PASS"),
]


def main() -> int:
    cli = tl.blake3_file(CLI)
    daemon = tl.blake3_file(DAEMON)
    registry = tl.blake3_file(str(ROOT / "registries/questions.toml"))
    lock = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    git, commit = tl.commit_digest(str(ROOT), [cli, daemon, registry, lock])
    log = tl.TestlogWriter(
        bead="BD-962", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        git_label=git, start_inputs={
            "bin:fpline": cli, "bin:fplined": daemon, "commit": commit,
            "stack_lock": lock, "registry": registry,
            "fixtures": tl.blake3_bytes(tl.canonical_json(EVENTS).encode()),
            "mutation_library": tl.blake3_bytes(b"BD-962:absent-captures,adverse-record,sibling-stage"),
            "gates": tl.blake3_file(str(ROOT / "registries/gates.toml")),
        }, replay_argv=["bash", "tests/e2e/bd-962.sh"],
    )
    scratch = Path(tempfile.mkdtemp(prefix="fpl962-", dir="/tmp"))
    data = scratch / "data"
    data.mkdir()
    cuts = []
    receipts = []
    snapshots = []
    current = None
    proc = None

    def record(name, passed, elapsed, execution=None, refusal=None, reason=None) -> None:
        log.emit(
            step=name, gate="GATE-QST-01", inputs={"registry": registry},
            expected={"t": "bool", "v": True, "src": "spec:BD-962"},
            observed={"t": "bool", "v": passed}, cmp_op="eq",
            verdict="PASS" if passed else "FAIL", decision="refused" if refusal else "accepted",
            reason=None if passed else reason or name + " did not match the specified response",
            refusal=refusal, fault=None, exec_rec=execution, elapsed_ms=elapsed,
        )

    def invoke(name, args, verb, verify, *, ci=False, missing=False) -> dict:
        nonlocal current
        env = {"LANG": "C.UTF-8", "TZ": "UTC", "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
               "FPLINE_SOCKET": str(sock), "FPLINE_CREDENTIAL_FILE": str(runner if ci else reader)}
        # Use the shared binary validator and recorder. Bare orientation takes
        # socket and credential configuration only from the process environment.
        original = os.environ.copy()
        try:
            os.environ.clear()
            os.environ.update(env)
            result, execution, elapsed = tl.run_binary("fpline", CLI, cli, args, str(ROOT), timeout_s=30)
        finally:
            os.environ.clear()
            os.environ.update(original)
        try:
            reply = json.loads(result.stdout)
        except ValueError as exc:
            raise RuntimeError("CLI did not return an envelope") from exc
        refusal = reply.get("refusal")
        code = refusal["code"] if refusal else None
        expected = (3, "refusal", "FPLINE-REF-270") if missing else (0, "result", None)
        ok = (result.returncode, reply["event"], code) == expected and reply["verb"] == verb
        try:
            ok = ok and bool(verify(reply))
        except (KeyError, TypeError, IndexError, StopIteration):
            ok = False
        after = reply.get("anchor")
        execution.update({
            "env": {"LANG": env["LANG"], "TZ": env["TZ"]},
            "outcome": "envelope", "envelope_digest": tl.blake3_bytes(result.stdout.encode()),
            "envelope_event": reply["event"],
            "anchor_before": current, "anchor_after": after,
            "certs": [reply["certificate"]] if reply.get("certificate") else [],
        })
        record(name, ok, elapsed, execution, {"code": code, "title": refusal["title"]} if refusal else None)
        if not ok:
            raise RuntimeError("unexpected reply")
        if ci or not args:
            current = after
        return reply

    def question_at(index, replay) -> None:
        cut = cuts[index]
        # The intervening ceiling report has no bearing on the multiplier.
        selected = receipts[0] if index == 0 else receipts[3] if index == 3 else None

        def check(reply) -> bool:
            body = reply["data"]
            show, check = (step["envelope"] for step in body["steps"])
            stage = next(row for row in check["data"]["stages"] if row["stage"] == "M0/multiplier")
            rows = sorted(show["data"]["records"], key=lambda row: row["seq"])
            return (body["authority_unchanged"] and body["pinned_anchor"] == cut
                    and reply["anchor"] == show["anchor"] == check["anchor"] == cut
                    and show["verb"] == "gate.show" and check["verb"] == "gate.check"
                    and [r["record_id"] for r in rows] == receipts[:index+1]
                    and check["data"]["commit"] == "rates962" and check["data"]["build_profile"] == "m0"
                    and stage["selected_record_id"] == selected and stage["satisfied"] == (selected is not None)
                    and (not replay or body == snapshots[index]))

        reply = invoke(("replay." if replay else "read.") + str(index),
                       ["question", "run", "Q-RATES-06", "--commit", "rates962", "--as-of", cut],
                       "question.run", check)
        if not replay:
            snapshots.append(reply["data"])

    try:
        for epoch in range(2):
            # A new socket and credential files on each launch, with one retained ledger.
            sock, reader, owner, runner = [scratch / (name + str(epoch))
                                           for name in ("sock", "op", "owner", "ci")]
            proc = matrix._start_daemon(DAEMON, data, sock, reader, owner, runner)
            world = invoke(f"orient.{epoch}", [], "world.show", lambda r:
                           r["data"]["mode"] == "S" and r["data"]["principal"]
                           and type(r["data"]["open_obligations"]) is int
                           and len(r["data"]["next_actions"]) == 3
                           and (not epoch or (r["anchor"] != cuts[-1]
                                and r["data"]["context_heads"] == saved_heads)))["data"]
            if epoch:
                for index in reversed(range(len(cuts))):
                    question_at(index, True)
                # gate.register writes the ci_gate_runner lane. Its private deltas
                # must stay out of the operator's generic diff.
                diff = invoke("compare.cuts", ["anchor", "diff", "--from", cuts[0], "--to", cuts[1]],
                       "anchor.diff", lambda r: r["data"]["from_anchor"] == cuts[0]
                       and r["data"]["to_anchor"] == cuts[1] and r["data"]["entries"] == []
                       and r["data"]["delta_count"] == 0 and r["data"]["complete"])
                invoke("question.diff", ["question", "run", "Q-AGENT-03", "--from", cuts[0], "--to", cuts[1]],
                       "question.run", lambda r: r["anchor"] == cuts[1] and len(r["data"]["steps"]) == 2
                       and r["data"]["steps"][0]["envelope"]["data"] == diff["data"]
                       and all(s["envelope"]["anchor"] == cuts[1] for s in r["data"]["steps"]))
                invoke("replay.head", [], "world.show", lambda r: r["data"]["context_heads"] == world["context_heads"])
                break

            for i, action in enumerate(world["next_actions"]):
                qid = action["args"]["question_id"]
                invoke(f"discover.{i}", ["question", "run", qid], "question.run", lambda r:
                       action["verb"] == r["verb"] and action["cli"] == "fpline question run " + qid
                       and r["data"]["authority_unchanged"] and r["data"]["question_id"] == qid)
            invoke("list.rates", ["question", "list", "--reader", "RATES"], "question.list",
                   lambda r: {"Q-RATES-01", "Q-RATES-02", "Q-RATES-05", "Q-RATES-06", "Q-RATES-07",
                              "Q-RATES-08"} <= {q["id"] for q in r["data"]["questions"]})
            invoke("show.rates", ["question", "show", "Q-RATES-01"], "question.show",
                   lambda r: r["data"]["card"]["slots"][0]["default"] == "final")
            invoke("show.receipt", ["question", "show", "Q-RATES-08"], "question.show",
                   lambda r: r["data"]["card"]["modes"] == ["S", "L"]
                   and r["data"]["card"]["slots"][0]["kind"] == "forecast_id"
                   and "receipt_before_target_start" in r["data"]["card"]["answer_fields"]
                   and [s["verb"] for s in r["data"]["card"]["recipe"]] == ["forecast.show", "explain.id"])
            member = ["--company-id", "C001060", "--report-year", "2025"]
            census = invoke("direct.census", ["ratebase", "known-answer", "run", "KA-RB-04", *member],
                            "ratebase.known_answer", lambda r: "rows" not in r["data"], missing=True)
            invoke("question.census", ["question", "run", "Q-RATES-05", *member], "question.run",
                   lambda r: r["data"]["answered_by_expected_refusal"] and r["data"]["authority_unchanged"]
                   and r["data"]["next_action"] is None and len(r["data"]["steps"]) == 1
                   and r["data"]["steps"][0]["verb"] == "ratebase.known_answer"
                   and r["data"]["steps"][0]["envelope"]["refusal"] == census["refusal"])
            for selector in ["default", "final", "nopr"]:
                flags = [] if selector == "default" else ["--oracle", selector]
                direct = invoke("direct." + selector, ["ratebase", "known-answer", "run", "KA-RB-01",
                                "--oracle", "final" if not flags else selector], "ratebase.known_answer",
                                lambda r: "passed" not in r["data"], missing=True)
                answer = invoke("question." + selector, ["question", "run", "Q-RATES-01", *flags],
                                "question.run", lambda r: r["data"]["authority_unchanged"]
                                and not r["data"]["answered_by_expected_refusal"]
                                and r["data"]["steps"][0]["envelope"]["refusal"] == direct["refusal"]
                                and r["next_actions"][0]["verb_id"] == "explain.id", missing=True)
                if selector == "default":
                    invoke("recover", ["explain", answer["next_actions"][0]["args"]["id"]],
                           "explain.id", lambda r: r["data"]["code"] == 270)
            invoke("read.head", [], "world.show", lambda r: r["data"]["context_heads"] == world["context_heads"])
            for i, (stage, outcome) in enumerate(EVENTS):
                args = ["gate", "register", "--gate-id", "KA-RB-02", "--stage", stage,
                        "--outcome", outcome, "--claim-kind", "K", "--commit", "rates962",
                        "--profile", "m0", "--key", f"fpline1:sho.deplocal.1:gate:KA-RB-02:M0:R962{i}:g0"]
                if outcome == "FAIL":
                    args.extend(["--reason", "corrected source"])
                event = invoke(f"publish.{i}", args, "gate.register", lambda r:
                               r["data"]["stage"] == stage and r["data"]["outcome"] == outcome
                               and r["anchor"] and r["anchor"] not in cuts and r["data"]["record_id"] not in receipts,
                               ci=True)
                cuts.append(event["anchor"])
                receipts.append(event["data"]["record_id"])
                question_at(i, False)
                invoke(f"missing.year.{i}", ["ratebase", "known-answer", "run", "KA-RB-02",
                       "--index-year", "2026", "--as-of", cuts[i], "--allow-older-cut"], "ratebase.known_answer",
                       lambda r: not {"passed", "status", "record_id", "index_year"}.intersection(r["data"]), missing=True)
            saved_heads = invoke("published.head", [], "world.show",
                                 lambda r: r["anchor"] == cuts[-1])["data"]["context_heads"]
            matrix._stop_daemon(proc)
            proc = None
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            record("launch" if proc is None else "invoke", False, 0.0, reason=type(exc).__name__)
    finally:
        matrix._stop_daemon(proc)
    summary = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(summary, sort_keys=True))
    return 0 if summary["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
