"""BD-978 calendar cut checks on an empty ledger. No legal-admission credit."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl978-", dir="/tmp"))
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ["fpline", "fplined"]}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    pins.update(stack_lock=tl.blake3_file("franken-stack.lock"), registry=tl.blake3_file("registries/refusals.toml"),
                fixtures=tl.blake3_file(__file__), client=tl.blake3_file("tests/e2e/keys_m0_matrix.py"))
    label, pins["commit"] = tl.commit_digest(str(Path.cwd()), list(pins.values()))
    log = tl.TestlogWriter("BD-978", str(Path.cwd()), __file__, "m0", pins, label,
                           replay_argv=["bash", "tests/e2e/bd-978.sh"])

    def emit(step, ok, execution=None, elapsed=0, refusal=None):
        log.emit(step=step, inputs={"fixture": pins["fixtures"]},
                 expected={"t": "bool", "v": True, "src": "spec:BD-978/clock/" + step},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else "measured", refusal=refusal, fault=None,
                 reason=None if ok else step + " failed", exec_rec=execution, elapsed_ms=elapsed,
                 seed={"kind": "fixture", "value": "978"})

    def run(visit, prior=None):
        directory = scratch / visit
        directory.mkdir(mode=0o700)
        sock, op, owner, ci = (directory / x for x in ("s", "op", "owner", "ci"))
        proc = km._start_daemon(bins["fplined"], scratch / "node", sock, op, owner, ci)
        try:
            cli = km.Client(sock, bins["fpline"], pins["bin:fpline"])
            rpc = km.Client(sock, "")
            anchor = cli.current_anchor(op)
            rc, frame, _, ex, ms = cli.invoke(op, ["anchor", "show"], "anchor.show", {}, None, anchor_before=anchor)
            before = frame["data"]
            emit(visit + ".anchor", rc == 0 and anchor and before["anchor_id"] == anchor, ex, ms)
            limit = before["cut_earliest_unix_secs"]
            cut = limit if prior is None else prior
            cas = scratch / "node" / "cas"

            def inventory():
                return {str(f.relative_to(cas)): tl.blake3_file(str(f)) for f in cas.rglob("*") if f.is_file()}

            objects = inventory()
            for name, value, code in [("default", None, None), ("null", None, None), ("explicit", cut, None),
                                      ("malformed", "00", 201), ("future", limit+1, 208)]:
                if name == "null":
                    result = rpc.invoke(op, [], "position.event.list", {"as_of_unix": None}, None)
                else:
                    args = ["position", "event", "list"]
                    if value is not None:
                        args.extend(["--as-of-unix", str(value)])
                    result = cli.invoke(op, args, "position.event.list", {}, None, anchor_before=anchor)
                rc, env, _, ex, ms = result
                reason, d = env.get("refusal"), env["data"]
                if code is None:
                    ok = (rc == 0 and env["event"] == "result" and reason is None
                          and d["as_of_unix"] == (cut if name == "explicit" else limit)
                          and d["events"] == [] and len(d["canonical_digest"]) == 64)
                else:
                    ok = (rc == (2 if code == 201 else 3) and env["event"] == "refusal"
                          and reason["code"] == f"FPLINE-REF-{code}" and "events" not in d)
                emit(visit + "." + name, ok and env["anchor"] == anchor and env["verb"] == "position.event.list",
                     ex, ms, dict(code=reason["code"], title=reason["title"]) if reason else None)
            rc, frame, _, ex, ms = cli.invoke(op, ["anchor", "show"], "anchor.show", {}, None, anchor_before=anchor)
            emit(visit + ".unchanged", rc == 0 and frame["data"] == before and inventory() == objects, ex, ms)
            return limit
        finally:
            km._stop_daemon(proc)

    try:
        original = run("initial")
        run("reopen", original)
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        print(f"BD-978 process failure ({type(exc).__name__})", file=sys.stderr)
        emit("calendar.unavailable", False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, KeyError, ValueError, OSError) as error:
        print(f"BD-978 invalid or missing evidence ({type(error).__name__})", file=sys.stderr)
        sys.exit(8)
