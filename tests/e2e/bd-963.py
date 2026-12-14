"""BD-963. Observe the real daemon and worker against two counted loopback origins."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import threading
import time

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
CATALOG = ROOT / "registries/refusals.toml"
BODY = b"BD-963 isolated fixture\n"
SOURCE = "fixture.dispatch"
PROBE = "/robots.txt"


def refusals():
    rows = {}
    for block in CATALOG.read_text().split("[[refusal]]")[1:]:
        fields = dict(re.findall(r'^(code|name|exit) = "?([A-Za-z0-9_]+)', block, re.M))
        rows[int(fields["code"])] = (fields["name"], int(fields["exit"]))
    return rows


class Origin(ThreadingHTTPServer):
    def __init__(self):
        super().__init__(("127.0.0.1", 0), Handler)
        self.url = "http://127.0.0.1:" + str(self.server_port)
        self.connections = 0
        self.paths = []
        self.pause = None
        self.arrived = threading.Event()
        self.resume = threading.Event()
        self.redirect = None
        self.robots_status = 200
        self.robots_wait = None

    def get_request(self):
        accepted = super().get_request()
        self.connections += 1
        return accepted

    def counts(self):
        return self.connections, len(self.paths)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        s = self.server
        s.paths.append(self.path)
        if s.pause == self.path:
            s.arrived.set()
            if not s.resume.wait(4):
                return
        status = {"/redirect": 302, "/retry": 429, "/challenge": 401}.get(self.path, 200)
        if self.path == PROBE:
            status = s.robots_status
        data = b"User-agent: *\nAllow: /\n" if self.path == PROBE else BODY
        self.send_response(status)
        if status == 302:
            self.send_header("Location", s.redirect)
        if status == 429:
            self.send_header("Retry-After", "120")
        if self.path == PROBE and s.robots_wait is not None:
            self.send_header("Retry-After", str(s.robots_wait))
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


@contextmanager
def counted():
    with Origin() as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield server
        finally:
            server.resume.set()
            server.shutdown()
            thread.join()


def main():
    binary = str(Path(os.environ["FPLINED_BIN"]).resolve(strict=True))
    digest = tl.blake3_file(binary)
    scratch = Path(tempfile.mkdtemp(prefix="bd963-", dir="/tmp"))
    data = Path(os.environ.get("FPLINE_BD963_ROOT", scratch / "data"))
    data.mkdir()
    h = data / "harvester"
    h.mkdir()
    policy = h / "loopback-authority.json"
    pending = h / "pending_plans"
    sock, cred = scratch / "s", scratch / "operator"
    fixture = tl.blake3_file(__file__)
    lock = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    registry = tl.blake3_file(str(CATALOG))
    label, commit = tl.commit_digest(str(ROOT), [digest, fixture, registry, lock])
    pins = {"commit": commit, "stack_lock": lock, "registry": registry,
            "fixtures": fixture, "mutation_library": fixture, "bin:fplined": digest}
    log = tl.TestlogWriter(bead="BD-963", repo_root=str(ROOT), script_path=__file__,
                           build_profile="m0", git_label=label, start_inputs=pins,
                           replay_argv=["bash", "tests/e2e/bd-963.sh"])
    names = refusals()
    daemon = None
    anchor = None
    now = int(time.time())
    seq = 0

    def execution(args, rc, envelope):
        return {"bin": "fplined", "bin_digest": digest, "argv": ["fplined", *args],
                "env": {"LANG": "C.UTF-8", "TZ": "UTC"}, "exit": rc, "signal": None,
                "outcome": "envelope",
                "envelope_digest": tl.blake3_bytes(envelope[0]),
                "envelope_event": envelope[1]["event"],
                "anchor_before": anchor, "anchor_after": envelope[1].get("anchor"),
                "certs": []}

    def check(step, expected, observed, start, rec=None, refusal=None, control=None):
        inputs = {"commit": commit, "registry": registry, "fixtures": fixture}
        if policy.is_file():
            inputs["policy"] = tl.blake3_file(str(policy))
        ok = tl.canonical_json(expected) == tl.canonical_json(observed)
        fault = None
        if control:
            fault = {"class": step, "library": fixture, "trial": 0, "control": control if ok else "missed"}
        log.emit(step=step, gate="GATE-DATA-03", inputs=inputs,
                 expected={"t": "str", "v": tl.canonical_json(expected), "src": "spec:BD-963"},
                 observed={"t": "str", "v": tl.canonical_json(observed)}, cmp_op="eq",
                 verdict="PASS" if ok else "FAIL", reason=None if ok else step + " mismatch",
                 decision=("caught" if ok else "missed") if fault else ("refused" if refusal else "accepted"),
                 refusal=refusal, fault=fault, exec_rec=rec, elapsed_ms=(time.monotonic() - start) * 1000)
        if not ok:
            raise RuntimeError(step)

    def install(decision="allow", *, world=km.WORLD, review=None, destination="allow"):
        nonlocal seq
        seq += 1
        routes = [{"source_key": SOURCE, "feed": "public.feed", "endpoint": a.url + path,
                   "decision": decision} for path in ("/data", "/redirect", "/retry", "/challenge")]
        routes.append({"source_key": SOURCE, "feed": "public.feed", "endpoint": b.url + "/target",
                       "decision": destination})
        staged = h / f"policy-{seq}.new"
        staged.write_text(tl.canonical_json({"world": world, "reviewed_at_unix": now if review is None else review,
                                             "routes": routes}), encoding="utf-8")
        os.replace(staged, policy)

    def invoke(args):
        nonlocal anchor
        rc, env, raw, _, _ = client.invoke(cred, [], "survey.source.harvest", args, None)
        rec = execution(["--role", "daemon", "--data-dir", str(data), "--socket", str(sock),
                         "--credential-out", str(cred), "--owner-credential-out", str(scratch / "owner"),
                         "--ci-credential-out", str(scratch / "ci"), "--max-requests", "100"], rc, (raw, env))
        anchor = env.get("anchor")
        return rc, env, rec

    def stage(rid, path="/data", *, code=None, reason=None, step=None, **changes):
        start = time.monotonic()
        plan = pending / (rid + ".json")
        before = plan.read_bytes() if plan.is_file() else None
        counts = a.counts(), b.counts()
        args = dict(request_id=rid, source_key=SOURCE, endpoint=a.url + path, terms_resolved=True, stage_plan=True)
        args.update(changes)
        rc, env, rec = invoke(args)
        r = env.get("refusal") or {}
        unchanged = counts == (a.counts(), b.counts())
        if code:
            name, status = names[code]
            after = plan.read_bytes() if plan.is_file() else None
            check(step or "stage." + rid, [status, f"FPLINE-REF-{code}", name, True, True, True],
                  [rc, r.get("code"), r.get("title"), reason in r.get("why", ""), unchanged, before == after],
                  start, rec, {k: r[k] for k in ("code", "title")} if r else None, "daemon.intake")
        else:
            check("stage." + rid, [0, True, True, True],
                  [rc, env.get("data", {}).get("staged"), plan.is_file(), unchanged], start, rec)

    def run(rid, at, paths, *, code=None, reason=None, status="stored", pause=None, mutate=None, target=False):
        start = time.monotonic()
        queued = (pending / (rid + ".json")).read_bytes()
        counts = [s.counts() for s in (a, b)]
        before = (h / "governor.chk").read_bytes() if (h / "governor.chk").is_file() else None
        cmd = ["--role", "harvester", "--data-dir", str(data), "--once", "--outbox",
               "--loopback-allow", "--check-robots", "--now-unix", str(at)]
        if pause:
            a.pause = pause
            a.arrived.clear()
            a.resume.clear()
        with ThreadPoolExecutor(max_workers=1) as pool:
            worker = pool.submit(tl.run_binary, "fplined", binary, digest, cmd, str(ROOT), 30)
            try:
                if pause:
                    if not a.arrived.wait(10):
                        raise RuntimeError("transport barrier not observed")
                    mutate()
            finally:
                a.resume.set()
                a.pause = None
            child, rec, _ = worker.result()
        rec.update(anchor_before=anchor, anchor_after=anchor)
        try:
            report = json.loads(child.stdout)["reports"][0]
        except (ValueError, IndexError, KeyError, TypeError):
            check("dispatch." + rid, "one report", "missing report", start, rec)
            raise
        item = report["items"][0]
        observed = []
        for s, (connections, offset) in zip((a, b), counts):
            observed.append([s.connections - connections, s.paths[offset:]])
        want = [[0, []], [0, []]]
        want[int(target)] = [len(paths), paths]
        checkpoint = (h / "governor.chk").read_bytes()
        events = []
        for f in (h / "attempts").glob("*.json"):
            raw = f.read_bytes()
            if tl.blake3_hex(raw) != f.stem:
                raise RuntimeError("invalid durable attempt digest")
            try:
                row = json.loads(raw)
            except ValueError as err:
                raise RuntimeError("malformed durable attempt") from err
            if row["request_id"] == rid:
                events.append(row)
        final = [e for e in events if e["kind"] == "outcome"]
        sends = [e for e in events if e["kind"] != "outcome"]
        archived = h / "processed_plans" / (rid + ".json")
        outcome = final[0] if len(final) == 1 else {}
        expected_debits = sorted(tl.blake3_hex(("fpline.harvest." + ("robots" if p == PROBE else "req")
                                               + ".v1:" + rid).encode()) for p in paths)
        name, exit_code = names[code] if code else (None, 4 if status == "http_error" else 0)
        expected = [exit_code, "refused" if code else status, code, name, True, rid, want,
                    bool(paths), expected_debits, not paths, True, True, True, True, True,
                    [(b if target else a).robots_status] if PROBE in paths else []]
        actual = [child.returncode, item["status"], item.get("refusal_code"), item.get("title"),
                  reason is None or reason in item.get("detail", ""), item["request_id"], observed,
                  item["network_attempted"], sorted(e["event"]["debit"] for e in sends), before == checkpoint,
                  archived.is_file() and archived.read_bytes() == queued and not (pending / (rid + ".json")).exists(),
                  outcome.get("event") == item, outcome.get("policy_version") == tl.blake3_hex(policy.read_bytes()),
                  outcome.get("governor_checkpoint_digest") == report["governor_checkpoint_digest"] == tl.blake3_hex(checkpoint),
                  item.get("raw_sha256") == hashlib.sha256(BODY).hexdigest() if not code and status == "stored"
                  else report["stored_count"] == 0,
                  [e["event"]["status"] for e in sends if e["kind"] == "robots"]]
        refusal = {"code": "FPLINE-REF-" + str(item["refusal_code"]), "title": item["title"]} if "refusal_code" in item else None
        check("dispatch." + rid, expected, actual, start, rec, refusal,
              "worker.authority" if code else None)

    try:
        start = time.monotonic()
        daemon = km._start_daemon(binary, data, sock, cred, scratch / "owner", scratch / "ci")
        client = km.Client(sock, "", None)
        anchor = client.current_anchor(cred)
        with counted() as a, counted() as b:
            a.redirect = b.url + "/target"
            install()
            stage("allow1")
            stage("allow1", "/retry", step="conflict", code=560, reason="bound")
            run("allow1", now + 10, [PROBE, "/data"])
            stage("target", endpoint=a.redirect)
            run("target", now + 20, [PROBE, "/target"], target=True)
            stage("revoked")
            install("revoked")
            stage("override", code=340, reason="revoked")
            run("revoked", now + 30, [], code=340, reason="revoked")
            install()
            stage("allow2")
            run("allow2", now + 40, [PROBE, "/data"])
            stage("probe")

            def revoke_while_probe_in_flight():
                started = time.monotonic()
                rival, rec, _ = tl.run_binary("fplined", binary, digest,
                    ["--role", "harvester", "--data-dir", str(data), "--once", "--outbox",
                     "--loopback-allow", "--check-robots", "--now-unix", str(now + 50)], str(ROOT), 3)
                rec.update(anchor_before=anchor, anchor_after=anchor)
                check("worker.exclusion", [5, True], [rival.returncode, "governor already in use" in rival.stderr],
                      started, rec, control="governor.lock")
                install("revoked")

            run("probe", now + 50, [PROBE], code=340, reason="revoked", pause=PROBE,
                mutate=revoke_while_probe_in_flight)
            install()
            stage("response")
            run("response", now + 55, [PROBE, "/data"], code=340, reason="revoked",
                pause="/data", mutate=lambda: install("revoked"))
            install()
            stage("redirect", "/redirect")
            install(destination="revoked")
            run("redirect", now + 60, [PROBE, "/redirect"], code=340, reason="redirect refused")
            install()
            stage("retry", "/retry")
            run("retry", now + 70, [PROBE, "/retry"], status="http_error")
            stage("cooldown", "/retry")
            run("cooldown", now + 80, [], code=345, reason="HostBudgetExceeded")
            stage("backoff", "/retry")
            install("revoked")
            run("backoff", now + 190, [], code=340, reason="revoked")
            install()
            stage("challenge", "/challenge")
            run("challenge", now + 200, [PROBE, "/challenge"], code=342, reason="401")
            for state, number, detail in [("robots", 341, "robots"), ("missing_key", 342, "credential"),
                                           ("restricted", 343, "restricted"), ("cease", 347, "cease")]:
                install()
                stage(state)
                install(state)
                stage("denied_" + state, code=number, reason=detail)
                run(state, now + 210, [], code=number, reason=detail)
            install()
            stage("world")
            install(world="sho.foreign.1")
            run("world", now + 220, [], code=305, reason="world")
            install()
            stage("ebb", source_key="ebb.alliance", code=340, reason="OPEN-EBB")
            stage("keyed", source_key="ferc.data_api", code=340, reason="OPEN-DATA-KEY")
            stage("unresolved", terms_resolved=False, code=340, reason="unresolved")
            stage("extra", allow_keyed=True, code=344, reason="unsupported")
            stage("expired")
            install(review=now - 90 * 86400)
            run("expired", now + 230, [], code=340, reason="expired")
            install()
            a.robots_status = 404
            stage("absent")
            run("absent", now + 240, [PROBE, "/data"])
            a.robots_status = 410
            a.robots_wait = 30
            stage("wait")
            run("wait", now + 250, [PROBE], code=345, reason="HostBudgetExceeded")
            a.robots_wait = None
            stage("early")
            run("early", now + 279, [], code=345, reason="HostBudgetExceeded")
            stage("gone")
            run("gone", now + 280, [PROBE, "/data"])
            start = time.monotonic()
            rc, env, rec = invoke({})
            rows = env.get("data", {}).get("receipts", [])
            check("allow.revoke.allow", [0, ["absent", "allow1", "allow2", "gone", "target"], True, 0, 21],
                  [rc, sorted(row["request_id"] for row in rows),
                   all(row["loopback_fixture"] and row["raw_sha256"] == hashlib.sha256(BODY).hexdigest() for row in rows),
                   len(list(pending.glob("*.json"))), len(list((h / "processed_plans").glob("*.json")))], start, rec)
    except (RuntimeError, OSError, subprocess.SubprocessError, ValueError, IndexError, KeyError, TypeError) as err:
        if not log.step_fail:
            print("BD-963 failed at", log.records[-1]["step"], type(err).__name__, file=sys.stderr)
            log.emit(step="process.failure", gate="GATE-DATA-03", inputs=pins,
                     expected={"t": "bool", "v": True, "src": "spec:BD-963"},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="accepted",
                     reason="process or observation failed after " + log.records[-1]["step"],
                     refusal=None, fault=None, exec_rec=None, elapsed_ms=(time.monotonic() - start) * 1000)
    finally:
        km._stop_daemon(daemon)
    try:
        receipt = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    except (AssertionError, ValueError, OSError) as err:
        print("invalid BD-963 log", err, file=sys.stderr)
        return 8
    print(tl.canonical_json(receipt))
    return 0 if receipt["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
