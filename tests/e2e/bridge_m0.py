"""BD-956. Exercise the shipped CLI, daemon, worker and xtask in one isolated shadow world."""
from contextlib import contextmanager
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile
import threading
import time
import tomllib

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/e2e"))
import testlog_v1 as tl

FLAGS = {f["name"] for f in tomllib.loads((ROOT / "registries/flags.toml").read_text())["flag"]}
CODES = {r["code"]: r for r in tomllib.loads((ROOT / "registries/refusals.toml").read_text())["refusal"]}
PROFILES = ("m0", "m0-kill-fsql")
WORLD = "sho.deplocal.1"
SOURCE = "fixture.bridge"
BODY = b"company,year,barrels\nC001060,2025,190000000\n"
CHECKS = {
    "deps": ["check-deps", "--live-profiles", "--require-m0-pair"],
    "stack": ["check-stack-lock", "--verify", "--live"],
    "layers": ["check-layers", "--live"],
    "scope": ["check-scope", "--live"],
    "flags": ["check-flags", "--live"],
    "security": ["check-security", "--scaffold-receipt", "--root", "."],
    "contract": ["check-contract"],
}
SURFACES = {
    "gate.register": "gate register", "gate.show": "gate show", "gate.check": "gate check",
    "obligation.list": "obligation list", "question.run": "question run", "explain.id": "explain",
    "survey.source.harvest": "survey source harvest", "filing.ingest": "filing ingest",
    "filing.query": "filing query", "replay.verify": "replay verify", "anchor.show": "anchor show",
}
CASES = ("tools", "registry", "discovery", "gate", "orientation", "harvest", "projection")
CASE_STEPS = {
    "tools": [*("tools." + check for check in CHECKS), "closure.portable", "closure.rayon", "closure.witness"],
    "registry": ["registry.parity"],
    "discovery": ["docs.inventory", *("catalog." + verb for verb in SURFACES), "docs.replacement"],
    "gate": ["gate.denied", "gate.write", "initial.selection", "warm.selection",
             "corrupt.selection", "missing.selection"],
    "orientation": ["orient.bare", "orient.next", "orient.read", "orient.list", "offline.stopped"],
    "harvest": ["worker.zero_hits", "worker.raw", "worker.once", "worker.recovered",
                "initial.receipt", "warm.receipt", "corrupt.receipt", "missing.receipt"],
    "projection": ["ingest.1", "ingest.2", "ingest.3", "initial.verified", "initial.digests",
                   *(epoch + "." + item for epoch in ("warm", "corrupt", "missing")
                     for item in ("startup", "verified", "digests"))],
}
CONTROLS = {"rayon": "feature_closure", "non_ci": "role", "ebb": "governor",
            "stopped": "offline", "corrupt": "rebuild", "interrupted": "budget",
            "lost_reply": "key_replay", "damaged_source": "authority"}
LIBRARY = tl.blake3_bytes(tl.canonical_json(CONTROLS).encode())
FAULTS = {"library_digest": LIBRARY, "classes": {
    name: {"trials": 1, "controls": [control]} for name, control in CONTROLS.items()}}
FRAME = set("v event verb anchor mode data certificate flags warnings refusal next_actions".split())


class Mismatch(Exception):
    """A failed observable. Only stable diagnostics belong in a public log."""


def require(condition, message):
    if not condition:
        raise Mismatch(message)


def unique(pairs):
    result = {}
    for k, v in pairs:
        require(k not in result, "duplicate JSON field")
        result[k] = v
    return result


def decode(raw):
    return json.loads(raw, object_pairs_hook=unique, parse_constant=lambda _: require(False, "invalid number"))


def digest(obj):
    return tl.blake3_bytes(tl.canonical_json(obj).encode())


def envelope(raw, status, verb, refusal=None):
    require(raw.endswith(b"\n") and raw.count(b"\n") == 1 and b"\r" not in raw
            and len(raw) <= 1048576, "invalid NDJSON frame")
    obj = decode(raw.decode("utf-8"))
    require(isinstance(obj, dict) and set(obj) == FRAME and type(obj["v"]) is int and obj["v"] == 1
            and obj["mode"] == "shadow" and obj["verb"] == verb and isinstance(obj["data"], dict)
            and isinstance(obj["warnings"], list) and isinstance(obj["next_actions"], list)
            and all(v is None or isinstance(v, str) and v for v in (obj["anchor"], obj["certificate"])),
            "invalid shadow envelope")
    require(isinstance(obj["flags"], dict) and len(FLAGS) == 10 and set(obj["flags"]) == FLAGS
            and all(v is False for v in obj["flags"].values()), "invalid protected flags")
    require(status in (0, 2, 3, 4, 5, 6, 7, 8, 9), "non-contract exit")
    if refusal is None:
        require(obj["event"] == "result" and obj["refusal"] is None and status == 0, "expected result")
    else:
        r = obj["refusal"]
        require(obj["event"] == "refusal" and r["code"] == CODES[refusal]["id"]
                and r["title"] and status == CODES[refusal]["exit"], "incorrect refusal")
    return obj


def execution(name, pin, args, rc, before, after):
    return dict(bin=name, bin_digest=pin, argv=[name, *args], env={"LANG": "C", "TZ": "UTC"},
                exit=rc if rc >= 0 else None, signal=-rc if rc < 0 else None,
                outcome="signal" if rc < 0 else "exit_no_envelope", envelope_digest=None,
                envelope_event=None, anchor_before=before, anchor_after=after, certs=[])


def store_json(path, value):
    with path.open("xb") as f:
        f.write(tl.canonical_json(value).encode())


def stack_fixture(scratch):
    """BD-005's portable closure through the public verifier, with one feature edge changed."""
    fixtures = ROOT / "data/fixtures/bd-005"
    metadata = decode((fixtures / "metadata/m0_clean.json").read_bytes())
    lock = scratch / "stack.lock"
    origin = "registry+https://github.com/rust-lang/crates.io-index"
    core = "path+file:///ws/crates/fpline-core#fpline-core@0.0.1"
    metadata["workspace_members"].append(core)
    metadata["packages"].append(dict(id=core, name="fpline-core", version="0.0.1", source=None,
        manifest_path="/ws/crates/fpline-core/Cargo.toml", targets=[], dependencies=[], features={}))
    deps = []
    nodes = metadata["resolve"]["nodes"]
    nodes.append(dict(id=core, features=[], deps=deps))
    portable = ["std", "pure", "no_sse2", "no_sse41", "no_avx2", "no_avx512", "no_neon"]
    graph = {k: [] for k in portable}
    graph.update(default=["std"], rayon=["dep:rayon-core"])
    lock_text = (fixtures / "locks/m0.lock").read_text()
    foundation = tomllib.loads((ROOT / "franken-stack.lock").read_text())["foundation"]
    packages = next(f["crates"] for f in foundation if f["id"] == "FD-CORE-00")
    for name, features, active in [
        ("blake3", graph, ["default", *portable]),
        ("libm", {"arch": [], "default": ["arch"], "force-soft-floats": []}, ["force-soft-floats"]),
    ]:
        package, = [p for p in packages if p["name"] == name]
        version = package["pin"].removeprefix("=")
        package = dict(package, version=version)
        pid = f"{origin}#{name}@{version}"
        lock_text += "\n[[package]]\n" + "".join(f'{k} = "{package[k]}"\n' for k in
                                                 ("name", "version", "source", "checksum"))
        metadata["packages"].append(dict(id=pid, name=name, version=version, source=origin,
            manifest_path=f"/cargo/{name}-{version}/Cargo.toml", features=features, targets=[], dependencies=[]))
        nodes.append(dict(id=pid, features=active, deps=[]))
        deps.append(dict(pkg=pid, name=name, dep_kinds=[dict(kind=None)]))
    lock.write_text(lock_text)
    args = ["check-stack-lock", "--verify", "--profile", "m0", "--as-of", "2026-11-30",
            "--json", "--lock", str(lock), "--metadata"]
    clean = scratch / "portable.json"
    changed = scratch / "rayon.json"
    store_json(clean, metadata)
    graph["default"].append("rayon")
    store_json(changed, metadata)
    return args + [str(clean)], args + [str(changed)]


def raw_object(data, item):
    chunk, leaf = single_chunk(BODY)
    require(item["cas_root"] == leaf and item["bytes"] == len(BODY)
            and item["raw_sha256"] == hashlib.sha256(BODY).hexdigest()
            and (data / "cas/roots" / (leaf + ".root")).is_file()
            and (data / "cas/chunks" / (chunk + ".chunk")).read_bytes() == BODY, "CAS binding")
    return leaf


def single_chunk(body):
    # A one-chunk FMT-CAS-1 root is the domain-separated leaf at index zero.
    chunk = tl.blake3_hex(body)
    return chunk, tl.blake3_hex(b"fpline.cas.v1.leaf\0" + bytes(4) + len(body).to_bytes(4, "little")
                               + bytes.fromhex(chunk))


class Origin(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.server.paths.append(self.path)
        if self.path == "/interrupt":
            self.server.arrived.set()
            self.server.resume.wait(15)
            return
        body = b"User-agent: *\nAllow: /\n" if self.path == "/robots.txt" else BODY
        self.send_response(200)
        self.send_header("Content-Type", "text/csv")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


@contextmanager
def loopback():
    with ThreadingHTTPServer(("127.0.0.1", 0), Origin) as srv:
        srv.paths = []
        srv.arrived, srv.resume = threading.Event(), threading.Event()
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        try:
            yield srv
        finally:
            srv.resume.set()
            srv.shutdown()
            t.join()


def stop(child):
    if child.poll() is None:
        child.kill()
    return child.communicate(timeout=10)


def artifact_identity(path):
    info = path.stat()
    return info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns


class Bridge:
    def __init__(self, script, bead="BD-956"):
        self.bead = bead
        self.profile = os.environ.get("FPLINE_BRIDGE_PROFILE", "m0")
        self.out = Path(os.environ["FPLINE_TESTLOG_OUT"]).absolute()
        require(not self.out.exists() and self.profile in PROFILES, "need a new output and named profile")
        self.out.parent.mkdir(parents=True, exist_ok=True)
        self.scratch = Path(tempfile.mkdtemp(prefix="br-", dir="/tmp"))
        self.data = self.scratch / "world"
        self.data.mkdir()
        self.executables = {name: Path(os.environ[name.upper() + "_BIN"]).resolve(strict=True)
                            for name in ("fpline", "fplined", "xtask")}
        self.artifacts = {k: artifact_identity(p) for k, p in self.executables.items()}
        self.pins = {k: tl.blake3_file(str(p)) for k, p in self.executables.items()}
        for name, pin in self.pins.items():
            expected = os.environ.get(name.upper() + "_BIN_BLAKE3")
            if expected is not None:
                require(pin == expected, "launch digest mismatch")
        pins = {"bin:" + k: v for k, v in self.pins.items()}
        self.harness = tl.blake3_file(__file__)
        pins.update(stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                    registry=tl.blake3_file(str(ROOT / "registries/refusals.toml")),
                    profiles=tl.blake3_file(str(ROOT / "registries/build_profiles.toml")),
                    fixtures=tl.blake3_bytes(BODY), driver=self.harness, mutation_library=LIBRARY)
        label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
        self.revision = label
        self.candidate = digest([self.profile, pins])
        pins["candidate"] = self.candidate
        self.writer = tl.TestlogWriter(bead=bead, repo_root=str(ROOT), script_path=str(script),
            build_profile=self.profile, git_label=label, start_inputs=pins,
            replay_argv=["bash", str(Path(script).relative_to(ROOT))])
        self.anchor = None
        self.binding = {}
        self.cases = []
        self.current = "start"
        self.env = {"LANG": "C", "TZ": "UTC", "PATH": os.environ.get("PATH", os.defpath),
                    "HOME": str(self.scratch), "TMPDIR": str(self.scratch)}
        self.active = None
        self.next_socket = 0

    def executable(self, name):
        path = self.executables[name]
        require(artifact_identity(path) == self.artifacts[name], "candidate binary changed after pinning")
        return str(path)

    def record(self, name, want, got, *, start=None, rec=None, extra=None, fault=None, refusal=None):
        ok = tl.canonical_json(want) == tl.canonical_json(got)
        injected = None
        decision = "refused" if refusal or not ok else "accepted"
        if rec and rec["outcome"] == "indeterminate_write":
            decision = "indeterminate"
        if fault:
            decision = "caught" if ok else "missed"
            injected = {"class": fault, "library": LIBRARY, "trial": 0,
                        "control": CONTROLS[fault] if ok else "missed"}
        self.writer.emit(step=name, inputs={"candidate": self.candidate, **(extra or {})},
            seed={"kind": "fixture", "value": "bridge_956"} if name.startswith("ingest.") else None,
            expected={"t": "str", "v": tl.canonical_json(want), "src": "spec:" + self.bead},
            observed={"t": "str", "v": tl.canonical_json(got)}, cmp_op="eq",
            verdict="PASS" if ok else "FAIL", reason=None if ok else name + " mismatch",
            decision=decision,
            fault=injected, refusal=refusal, exec_rec=rec,
            elapsed_ms=0 if start is None else (time.monotonic() - start) * 1000)
        require(ok, name + " mismatch")

    def case(self, name):
        require(name in CASES and name not in self.cases, "duplicate or unknown scenario")
        passed = {r["step"] for r in self.writer.records if r["verdict"] == "PASS"}
        required = CASE_STEPS[name]
        self.record("scenario." + name, required, [step for step in required if step in passed])
        self.cases.append(name)

    def bind_request(self, verb, args, ci):
        proc, dev, ino = self.active
        meta = self.sock.stat()
        require(proc.poll() is None and (meta.st_dev, meta.st_ino) == (dev, ino), "unrelated socket")
        self.next_socket += 1
        return digest([self.binding["socket"], self.next_socket, verb, args, "ci" if ci else "operator"])

    def run(self, name, binary, args, *, expected=0, verb=None, ci=False, online=False,
            refusal=None, fault=None, inputs=None, interrupt=None):
        self.current = name
        start = time.monotonic()
        path = self.executable(binary)
        before = self.anchor
        extra = dict(inputs or {})
        env = dict(self.env)
        if binary == "xtask":
            env.update(os.environ)
            env.update(LANG="C", TZ="UTC")
        if online:
            if self.active:
                extra["request"] = self.bind_request(verb, args, ci)
            else:
                require(fault == "stopped" and not self.sock.exists(), "unbound socket")
            env.update(FPLINE_SOCKET=str(self.sock), FPLINE_CREDENTIAL_FILE=str(self.ci if ci else self.op))
            extra.update(self.binding)
        cmd = [str(path), *args]
        with subprocess.Popen(cmd, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
            try:
                if interrupt is not None:
                    require(interrupt.arrived.wait(10) and p.poll() is None, "missing HTTP barrier")
                    p.kill()
                    interrupt.resume.set()
                stdout, stderr = p.communicate(timeout=300 if binary == "xtask" else 45)
            finally:
                if p.poll() is None:
                    stop(p)
        extra.update(stdout=tl.blake3_bytes(stdout), stderr=tl.blake3_bytes(stderr))
        rec = execution(binary, self.pins[binary], args, p.returncode, before, before)
        result, notice, valid = None, None, True
        if verb:
            try:
                result = envelope(stdout, p.returncode, verb, refusal)
                if online and result["anchor"]:
                    self.anchor = result["anchor"]
                rec.update(outcome="envelope", envelope_digest=extra["stdout"], envelope_event=result["event"],
                           anchor_after=self.anchor, certs=[result["certificate"]] if result["certificate"] else [])
                if refusal:
                    notice = {k: result["refusal"][k] for k in ("code", "title")}
            except (Mismatch, ValueError, KeyError, TypeError):
                valid = False
        self.record(name, [expected, True], [p.returncode, valid], start=start, rec=rec,
                    extra=extra, fault=fault, refusal=notice)
        return result if verb else stdout

    def cli(self, name, args, verb, *, ci=False, online=True, refusal=None, fault=None):
        return self.run(name, "fpline", args, expected=0 if refusal is None else CODES[refusal]["exit"],
                        verb=verb, ci=ci, online=online, refusal=refusal, fault=fault)

    def tools(self):
        failures = []
        for name, args in CHECKS.items():
            try:
                raw = self.run("tools." + name, "xtask", [*args, "--json"])
                require(raw.strip(), "missing live output")
                if name == "scope":
                    report = decode(raw)
                    require(report["evidence_class"] == "live" and report["verdict"] != "FAIL"
                            and set(PROFILES) <= {p["profile"] for p in report["profiles"]}, "scope profiles")
            except Mismatch:
                failures.append(name)
        good, bad = stack_fixture(self.scratch)
        for i, args in enumerate((good, bad)):
            raw = self.run("closure." + ("rayon" if i else "portable"), "xtask", args, expected=i,
                           inputs={"metadata": tl.blake3_file(args[-1]), "lock": tl.blake3_file(args[-3])})
            if i:
                report = decode(raw)
                match = any(d["code"] == "unadmitted_feature_activation"
                            and "default -> rayon -> dep:rayon-core" in d["detail"] for d in report["diagnostics"])
                self.record("closure.witness", True, match, fault="rayon")
        require(not failures, "live checks failed " + ", ".join(failures))
        self.case("tools")

    def parity(self):
        self.current = "registry.parity"
        tool = "planning/tools/plan_lint.py"
        plan = "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"
        args = [tool, "--require-lmeaning", "--require-reg-parity", plan]
        start = time.monotonic()
        proc = subprocess.run([sys.executable, *args], cwd=ROOT, capture_output=True, timeout=120,
                              env={**self.env, "PYTHONDONTWRITEBYTECODE": "1"})
        *findings, result = map(decode, proc.stdout.splitlines())
        summary = result["summary"]
        self.record("registry.parity", [0, "toml", 272, 272, 272, True, 0],
                    [proc.returncode, summary["source_mode"], summary["canonical_codes"],
                     summary["sec76_codes"], len(CODES), summary["warning_baseline_comparison"]["matches_baseline"],
                     sum(f["severity"] == "error" for f in findings)], start=start,
                    extra={"lint": tl.blake3_file(str(ROOT / tool)), "plan": tl.blake3_file(str(ROOT / plan)),
                           "command": digest(args), "stdout": tl.blake3_bytes(proc.stdout)})
        self.case("registry")

    def discovery(self):
        offline = self.cli("docs.offline", [], "world.show", online=False)["data"]
        self.record("docs.inventory", [272, ["Q-AGENT-01", "Q-AGENT-06", "Q-CTRL-02"]],
                    [offline["canonical_refusal_count"], [a["question_id"] for a in offline["next_actions"]]])
        for verb, words in SURFACES.items():
            docs = self.cli("docs." + verb, ["robot-docs", "--verb", verb], "faceplate.robot_docs", online=False)
            entry, = docs["data"]["catalog"]["verbs"]
            schema = self.cli("schema." + verb, [*words.split(), "--schema"], "faceplate.schema", online=False)
            self.record("catalog." + verb, [verb, digest(entry["output_schema"])],
                        [entry["id"], digest(schema["data"]["schema"])])

    @contextmanager
    def daemon(self, epoch, requests):
        self.current = "daemon." + epoch
        self.sock, self.op, self.ci = [self.scratch / (epoch + suffix) for suffix in (".sock", ".op", ".ci")]
        args = ["--role", "daemon", "--data-dir", str(self.data), "--socket", str(self.sock),
                "--credential-out", str(self.op), "--ci-credential-out", str(self.ci),
                "--max-requests", str(requests)]
        start = time.monotonic()
        before = self.anchor
        succeeded = False
        with subprocess.Popen([self.executable("fplined"), *args], cwd=ROOT, env=self.env,
                              stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
            try:
                deadline = start + 10
                while proc.poll() is None and time.monotonic() < deadline:
                    if self.sock.is_socket() and self.op.is_file() and self.ci.is_file():
                        break
                    time.sleep(0.025)
                else:
                    raise Mismatch("daemon did not publish a socket and credentials")
                meta = self.sock.stat()
                self.binding = {"socket": digest([str(self.sock), meta.st_dev, meta.st_ino, proc.pid]),
                                "endpoint": digest(str(self.sock)), "world": digest(str(self.data))}
                self.active = (proc, meta.st_dev, meta.st_ino)
                self.next_socket = 0
                yield
                require(self.next_socket == requests, "unexpected request count")
                proc.wait(timeout=10)
                succeeded = True
            finally:
                stdout, stderr = stop(proc)
                rec = execution("fplined", self.pins["fplined"], args, proc.returncode, before, self.anchor)
                extra = dict(self.binding, stdout=tl.blake3_bytes(stdout), stderr=tl.blake3_bytes(stderr))
                self.active, self.binding = None, {}
                try:
                    self.record("daemon." + epoch, [0, True], [proc.returncode, succeeded],
                                start=start, rec=rec, extra=extra)
                except Mismatch:
                    if succeeded:
                        raise

    def harvest(self):
        self.current = "loopback"
        with loopback() as server:
            origin = "http://127.0.0.1:" + str(server.server_port)
            now = int(time.time()) - 60
            home = self.data / "harvester"
            home.mkdir(exist_ok=True)
            policy = home / "loopback-authority.json"
            routes = [dict(source_key=SOURCE, feed="public.feed", endpoint=origin + path, decision="allow")
                      for path in ("/data", "/interrupt")]
            store_json(policy, dict(world=WORLD, reviewed_at_unix=now, routes=routes))

            def worker(name, path, status, *, denied=None, interrupt=False):
                self.current = name
                source = "ebb.sample" if path == "/ebb" else SOURCE
                rid = "bridge-" + path[1:]
                plan = self.scratch / (name + ".json")
                item = dict(request_id=rid, source_key=source, endpoint=origin + path, host_class="federal_bulk",
                            terms_resolved=True, terms_reviewed_at_unix=now)
                store_json(plan, dict(hosts=[dict(host="127.0.0.1", **{"class": "federal_bulk"})], items=[item]))
                args = ["--role", "harvester", "--data-dir", str(self.data), "--plan", str(plan),
                        "--once", "--loopback-allow", "--now-unix", str(now + 10 * (1 + len(server.paths)))]
                if path != "/interrupt":
                    args.append("--check-robots")
                raw = self.run(name, "fplined", args, expected=-9 if interrupt else CODES[denied]["exit"] if denied else 0,
                               inputs={"policy": tl.blake3_file(str(policy)), "plan": tl.blake3_file(str(plan))},
                               interrupt=server if interrupt else None)
                if interrupt:
                    return
                output = decode(raw)
                report, = output["reports"]
                outcome, = report["items"]
                self.record(name + ".result", ["harvester", 1, rid, status, denied, int(status == "stored")],
                            [output["role"], output["plans_processed"], outcome["request_id"], outcome["status"],
                             outcome.get("refusal_code"), report["stored_count"]])
                return outcome

            worker("worker.ebb", "/ebb", "refused", denied=340)
            self.record("worker.zero_hits", [], server.paths, fault="ebb")
            result = worker("worker.publish", "/data", "stored")
            root = raw_object(self.data, result)
            self.record("worker.raw", [["/robots.txt", "/data"], 1, root],
                        [server.paths, result["cell_src_seq"], result["cas_root"]])
            worker("worker.repeat", "/data", "already_completed")
            self.record("worker.once", ["/robots.txt", "/data"], server.paths)
            worker("worker.interrupt", "/interrupt", None, interrupt=True)
            checkpoint = home / "governor.chk"
            debit = tl.blake3_file(str(checkpoint))
            again = worker("worker.resume", "/interrupt", "refused", denied=560)
            self.record("worker.recovered", [["/robots.txt", "/data", "/interrupt"], False, debit],
                        [server.paths, again["network_attempted"], tl.blake3_file(str(checkpoint))],
                        fault="interrupted")
            self.source = result

    def source_read(self, epoch):
        source = self.cli(epoch + ".source", ["survey", "source", "harvest"], "survey.source.harvest")
        data = source["data"]
        row, = data["receipts"]
        fields = ["source_key", "request_id", "cas_root", "raw_sha256", "cell_src_seq", "bytes"]
        self.record(epoch + ".receipt", [1, False, True, *[self.source[k] for k in fields]],
                    [data["receipt_count"], data["daemon_outbound_network"], row["loopback_fixture"],
                     *[row[k] for k in fields]])
        raw_object(self.data, row)
        return digest(row)

    def orient(self):
        data = self.cli("orient.bare", [], "world.show")["data"]
        require(data["mode"] == "S" and data["principal"] != "offline" and len(data["next_actions"]) == 3,
                "bare orientation")
        action = data["next_actions"][0]
        qid = action["args"]["question_id"]
        require(action["verb"] == "question.run" and action["cli"] == "fpline question run " + qid,
                "typed next action")
        answer = self.cli("orient.next", ["question", "run", qid], action["verb"])["data"]
        self.record("orient.read", [qid, True], [answer["question_id"], answer["authority_unchanged"]])
        items = self.cli("orient.list", ["obligation", "list"], "obligation.list")["data"]
        require(items["count"] == len(items["obligations"]) and items["conservation_verified"], "obligations")

    def gate_write(self):
        self.gate_args = ["gate", "register", "--gate-id", "KA-RB-02", "--stage", "M0/multiplier",
                          "--outcome", "PASS", "--claim-kind", "K", "--commit", self.candidate[7:],
                          "--profile", self.profile, "--key", f"fpline1:{WORLD}:gate:KA-RB-02:M0:BRIDGE1:g0"]
        self.cli("gate.denied", self.gate_args, "gate.register", refusal=306, fault="non_ci")
        issued = self.cli("gate.write", self.gate_args, "gate.register", ci=True)
        self.gate_id = issued["data"]["record_id"]
        require(self.gate_id and issued["anchor"], "missing gate receipt")

    def gate_read(self, epoch):
        show = self.cli(epoch + ".show", ["gate", "show", "KA-RB-02"], "gate.show")["data"]
        row, = show["records"]
        check = self.cli(epoch + ".check", ["gate", "check", "--milestone", "M0", "--gate-id", "KA-RB-02",
                         "--commit", self.candidate[7:], "--profile", self.profile], "gate.check")["data"]
        stage, = [s for s in check["stages"] if s["stage"] == "M0/multiplier"]
        self.record(epoch + ".selection", [self.gate_id, self.gate_id, True, self.profile, self.candidate[7:]],
                    [row["record_id"], stage["selected_record_id"], stage["satisfied"],
                     check["build_profile"], check["commit"]])
        return digest(row)

    def write_facts(self):
        seed = "bridge_956"
        amounts = [190000000, 190000001, 190000007]
        order = list(range(len(amounts)))
        random.Random(seed).shuffle(order)
        self.facts = {}
        for seq, index in enumerate(order, 1):
            fact = f"ff_bridge_{index}"
            value = str(amounts[index])
            args = ["filing", "ingest", "--fact-id", fact, "--company-id", "C001060",
                    "--form-kind", "Form6", "--report-year", "2025", "--schedule", "p700",
                    "--line-code", str(11 + index), "--amount-unit", "bbl",
                    "--amount-mantissa", value, "--amount-scale", "0",
                    "--key", f"fpline1:{WORLD}:fil:C001060:{fact}:FY2025:g0"]
            answer = self.cli("ingest." + str(seq), args, "filing.ingest")
            body = answer["data"]
            require(body["seq"] == seq and body["fact_id"] == fact and not body["already_prepared"],
                    "unexpected filing sequence")
            self.facts[fact] = [value, seq, body["cas_blake3"]]
        self.cut = answer["anchor"]
        self.projection = body["projection_digest"]
        require(self.cut and re.fullmatch("[a-f0-9]{64}", self.projection), "missing cut or digest")

    def inspect(self, epoch):
        health = self.cli(epoch + ".doctor", ["doctor"], "doctor.run")["data"]
        projection, = [check for check in health["checks"] if check["id"] == "CHK-PROJECTION-01"]
        require(health["profile"] == self.profile and projection["status"] == "pass", "wrong backend or unhealthy projection")
        status = projection["evidence"].split("startup=", 1)[1].split(" verified=")[0]
        if epoch != "initial":
            expected = {"warm": "warm_snapshot", "missing": "rebuilt_from_log:missing",
                        "corrupt": "rebuilt_from_log:FMT-PROJ-1 integrity check failed"}[epoch]
            self.record(epoch + ".startup", expected, status.split(": ", 1)[0],
                        fault="corrupt" if epoch == "corrupt" else None)
        gate = self.gate_read(epoch)
        source = self.source_read(epoch)
        cut = self.cli(epoch + ".anchor", ["anchor", "show", "--anchor", self.cut], "anchor.show")
        projection = self.cli(epoch + ".verify", ["replay", "verify", "--anchor", self.cut,
                              "--expected-projection-digest", self.projection], "replay.verify")
        read = self.cli(epoch + ".query", ["filing", "query", "--as-of", self.cut, "--allow-older-cut"],
                        "filing.query")
        rows = read["data"]["rows"]
        # Sequence belongs to the ledger. Query presentation order is independent.
        observed = sorted([row["fact_id"], row["amount_mantissa"], row["cell_fil_seq"],
                           row["source_cas_digest"]] for row in rows)
        expected = sorted([name, *entry] for name, entry in self.facts.items())
        proof = projection["data"]
        self.record(epoch + ".verified",
                    [self.cut] * 3 + [self.projection] * 2 + [True] * 3 + [len(self.facts), expected],
                    [cut["anchor"], projection["anchor"], read["anchor"], proof["projection_digest"],
                     read["data"]["projection_digest"], proof["verified"], proof["live_projection_unchanged"],
                     proof["authority_unchanged"], len(rows), observed])
        result = [gate, source, digest(cut["data"]), digest(read["data"]), proof["anchor_digest"]]
        if epoch == "initial":
            self.baseline = result
        self.record(epoch + ".digests", self.baseline, result)

    def service(self):
        self.harvest()
        with self.daemon("initial", 1 + 3 + 2 + 3 + self.inspection_requests):
            tomb = self.cli("docs.tombstone", ["explain", "FPLINE-REF-381"], "explain.id")["data"]
            self.record("docs.replacement", [381, True, "FPLINE-REF-301"],
                        [tomb["code"], tomb["tombstoned"], tomb["replacement_code"]])
            self.case("discovery")
            self.orient()
            self.gate_write()
            self.write_facts()
            self.inspect("initial")
        self.cli("offline.stopped", ["doctor"], "doctor.run", refusal=542, fault="stopped")
        snapshot = self.data / "projection/snapshot.fproj"
        self.original = snapshot.read_bytes()
        require(len(self.original) > 32, "missing checkpoint")
        for epoch in ("warm", "corrupt", "missing"):
            if epoch != "warm":
                snapshot.rename(self.scratch / (epoch + ".retained"))
                if epoch == "corrupt":
                    damaged = bytearray(self.original)
                    damaged[len(damaged) // 2] ^= 1
                    with snapshot.open("xb") as out:
                        out.write(damaged)
            with self.daemon(epoch, 1 + self.inspection_requests):
                replayed = self.cli(epoch + ".retry", self.gate_args, "gate.register", ci=True)
                require(replayed["data"]["record_id"] == self.gate_id
                        and replayed["data"]["already_prepared"] is True, "gate replay changed receipt")
                self.inspect(epoch)
        for case in ("gate", "orientation", "harvest", "projection"):
            self.case(case)

    inspection_requests = 7  # doctor, gate show/check, source, anchor, replay and query

    def exercise(self):
        # A broken dependency check should not mask a broken socket or restart.
        for part in (self.tools, self.parity, self.discovery, self.service):
            try:
                part()
            except (Mismatch, ValueError, KeyError, TypeError, IndexError, OSError, subprocess.SubprocessError) as exc:
                self.writer.emit(step="failed." + part.__name__, inputs={"candidate": self.candidate},
                    expected={"t": "str", "v": "complete", "src": "spec:" + self.bead},
                    observed={"t": "str", "v": self.current}, cmp_op="eq", verdict="FAIL",
                    reason=str(exc) if isinstance(exc, Mismatch) else type(exc).__name__,
                    decision="refused", refusal=None, fault=None, exec_rec=None, elapsed_ms=0)

    def finish(self):
        try:
            self.exercise()
            require(tuple(self.cases) == CASES, "incomplete scenario set")
            self.record("coverage", list(CASES), self.cases)
        except (Mismatch, KeyError, IndexError, ValueError, TypeError, OSError, subprocess.SubprocessError) as error:
            # Keep wire bytes, volatile paths and credentials out of diagnostics.
            why = str(error) if isinstance(error, Mismatch) else type(error).__name__
            print(f"{self.bead} {self.current} failed ({why})", file=sys.stderr)
            if not self.writer.step_fail:
                self.writer.emit(step="bridge.failed", inputs={"candidate": self.candidate},
                    expected={"t": "str", "v": "complete", "src": "spec:" + self.bead},
                    observed={"t": "str", "v": self.current}, cmp_op="eq", verdict="FAIL",
                    reason=why, decision="refused", refusal=None, fault=None, exec_rec=None, elapsed_ms=0)
        # Reject inconsistent process evidence before publishing a PASS log.
        if not self.writer.step_fail:
            self.validate(self.writer.records, pending_end=True)
        receipt = self.writer.finish_and_write(str(self.out))
        raw = self.out.read_bytes()
        hashes = tl.validate_log_bytes(raw, expected_bead=self.bead, expected_bin_digests=self.pins,
                                       log_path=str(self.out), fault_library=FAULTS)
        require(hashes == (receipt["log_digest"], receipt["trace_digest"]), "log identity mismatch")
        if receipt["verdict"] == "PASS":
            self.validate(list(map(decode, raw.splitlines())))
        print(tl.canonical_json(receipt))
        return 0 if receipt["verdict"] == "PASS" else 1

    def validate(self, rows, *, pending_end=False):
        validate_steps(rows, self.pins, pending_end=pending_end)


def validate_steps(rows, pins, *, pending_end=False):
    require(all(r["verdict"] == "PASS" for r in rows), "failed or unrun step")
    names = [r["step"] for r in rows]
    end = ["coverage"] if pending_end else ["coverage", "run.end"]
    require(len(names) == len(set(names)) and names[-len(end):] == end
            and [s for s in names if s.startswith("scenario.")] == ["scenario." + s for s in CASES],
            "incorrect scenario coverage")
    executed = set()
    for i, r in enumerate(rows):
        if r["exec"] is not None:
            tl.validate_exec(r["exec"], pins, i)
            executed.add(r["exec"]["bin"])
    require(executed == {"fpline", "fplined", "xtask"}, "missing executable")


def main(driver, script):
    try:
        return driver(script).finish()
    except (AssertionError, Mismatch, KeyError, TypeError, ValueError, OSError) as exc:
        print(f"Bridge configuration or evidence invalid ({type(exc).__name__})", file=sys.stderr)
        return 8


if __name__ == "__main__":
    sys.exit(main(Bridge, ROOT / "tests/e2e/bd-956-bridge-m0.sh"))
