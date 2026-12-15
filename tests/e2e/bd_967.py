"""BD-967. Independently reconcile the executed bridge legs with one durable history."""
from hmac import compare_digest
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bridge_m0 as bridge
from bridge_m0 import BODY, ROOT, decode, digest, require, tl

EPOCHS = ("initial", "warm", "corrupt", "missing")
READS = ("doctor", "show", "check", "source", "anchor", "verify", "query", "bytes")
WORKERS = ("ebb", "publish", "repeat", "interrupt", "resume")
CONTEXTS = ("CELL-SRC", "CELL-FIL", "CELL-GATE")


def candidate(expected, revision, profile, pins):
    require(isinstance(expected, dict) and set(expected) == {"revision", "profile", *pins} and set(pins) == {"fpline", "fplined", "xtask"},
            "candidate requires a revision, profile and all three executables")
    require(re.fullmatch(r"[0-9a-f]{40}(?:-dirty)?", revision)
            and profile in bridge.PROFILES and expected["revision"] == revision
            and expected["profile"] == profile, "candidate revision or profile mismatch")
    for name, pin in pins.items():
        require(isinstance(expected[name], str) and tl.BLAKE3_RE.fullmatch(pin)
                and compare_digest(expected[name], pin), "candidate binary mismatch")
    return digest([revision, profile, *[pins[k] for k in sorted(pins)]])


def expected_processes():
    roles = {"tools." + check: "xtask" for check in bridge.CHECKS}
    roles.update({"closure.portable": "xtask", "closure.rayon": "xtask", "authority.refusal": "fplined"})
    roles.update({"worker." + name: "fplined" for name in WORKERS})
    roles.update({"daemon." + epoch: "fplined" for epoch in (*EPOCHS, "lost", "reopen")})
    for name in ("docs.offline", "offline.stopped", "docs.tombstone", "orient.bare", "orient.next",
                 "orient.list", "gate.denied", "gate.write", "lost.write", "reopen.retry", "reopen.show",
                 "reopen.bytes", "reopen.anchor", "ingest.1", "ingest.2", "ingest.3"):
        roles[name] = "fpline"
    for verb in bridge.SURFACES:
        roles["docs." + verb] = roles["schema." + verb] = "fpline"
    for epoch in EPOCHS:
        for read in READS:
            roles[epoch + "." + read] = "fpline"
        if epoch != "initial":
            roles[epoch + ".retry"] = "fpline"
    return roles


def requests():
    groups = {"initial": ["docs.tombstone", "orient.bare", "orient.next", "orient.list", "gate.denied",
                          "gate.write", "ingest.1", "ingest.2", "ingest.3"],
              "lost": ["lost.write"],
              "reopen": ["reopen.retry", "reopen.show", "reopen.bytes", "reopen.anchor"]}
    for epoch in EPOCHS:
        groups.setdefault(epoch, [epoch + ".retry"]).extend(epoch + "." + name for name in READS)
    return groups


def wire_verb(step):
    if step.startswith("ingest."):
        return "filing.ingest"
    if step in ("gate.write", "gate.denied", "lost.write") or step.endswith(".retry"):
        return "gate.register"
    return {"tombstone": "explain.id", "bare": "world.show", "next": "question.run",
            "list": "obligation.list", "doctor": "doctor.run", "show": "gate.show",
            "check": "gate.check", "source": "survey.source.harvest", "anchor": "anchor.show",
            "verify": "replay.verify", "query": "filing.query", "bytes": "survey.raw.get"}[step.split(".")[1]]


def validate_socket(records, epoch, steps, world):
    daemon = records["daemon." + epoch]
    args = daemon["exec"]["argv"]
    sock = daemon["inputs"]["socket"]
    endpoint = daemon["inputs"]["endpoint"]
    require(daemon["inputs"]["world"] == world and args[:3] == ["fplined", "--role", "daemon"]
            and "--socket" in args and compare_digest(endpoint, digest(args[args.index("--socket") + 1]))
            and args[-2:] == ["--max-requests", str(len(steps))] and daemon["exec"]["exit"] == 0,
            "daemon role, count or root")
    previous = -1
    for i, step in enumerate(steps, 1):
        request = records[step]
        inputs = request["inputs"]
        require(inputs["world"] == world and inputs["socket"] == sock and inputs["endpoint"] == endpoint
                and previous < request["seq"] < daemon["seq"], "unrelated socket or request order")
        previous = request["seq"]
        argv = request["exec"]["argv"][1:]
        role = "ci" if step in ("gate.write", "lost.write") or step.endswith(".retry") else "operator"
        require(compare_digest(inputs["request"], digest([sock, i, wire_verb(step), argv, role])),
                "request identity")
    return sock


def validate_inventory(by_name):
    executed = {s: r["exec"]["bin"] for s, r in by_name.items() if r["exec"] is not None}
    require(executed == expected_processes(), "missing, wrong or orphaned process")
    for key in ("worker.publish.result", "worker.raw", "worker.once", "worker.recovered",
                "candidate.pins", "registry.parity", "reopen.once", "reopen.raw_match"):
        require(key in by_name and by_name[key]["expected"]["v"] == by_name[key]["observed"]["v"],
                "missing transaction or control")


def validate_scenarios(by_name):
    for name, steps in bridge.CASE_STEPS.items():
        require(all(s in by_name and by_name[s]["verdict"] == "PASS" for s in steps),
                "incomplete scenario " + name)


def validate_output(name, record):
    proc, inputs = record["exec"], record["inputs"]
    refused = {"gate.denied": 306, "offline.stopped": 542}
    exits = {"worker.ebb": 7, "worker.resume": 6, "worker.interrupt": -9, "closure.rayon": 1,
             "gate.denied": 7, "offline.stopped": 4, "lost.write": 5, "authority.refusal": 5}
    expected = exits.get(name, 0)
    require((proc["exit"], proc["signal"]) == ((None, -expected) if expected < 0 else (expected, None)),
            "unexpected process disposition")
    if proc["bin"] == "fpline" and name != "lost.write":
        event = "refusal" if name in refused else "result"
        require(proc["outcome"] == "envelope" and proc["envelope_digest"] == inputs["stdout"]
                and proc["envelope_event"] == event, "response digest or event")
        if name in refused:
            require(record["refusal"]["code"] == bridge.CODES[refused[name]]["id"], "wrong refusal")


def reconcile(rows, pins, build, *, pending_end=False):
    bridge.validate_steps(rows, pins, pending_end=pending_end)
    by_name = {r["step"]: r for r in rows}
    validate_inventory(by_name)
    validate_scenarios(by_name)
    expected = expected_processes()
    world = by_name["daemon.initial"]["inputs"]["world"]
    sockets = set()
    for name, binary in expected.items():
        r = by_name[name]
        e, inputs = r["exec"], r["inputs"]
        argv = e["argv"]
        require(argv and argv[0] == binary and inputs["candidate"] == build
                and all(tl.BLAKE3_RE.fullmatch(inputs[k]) for k in ("stdout", "stderr")), "process evidence")
        validate_output(name, r)
        if binary == "fplined" and name != "authority.refusal":
            require(compare_digest(digest(argv[argv.index("--data-dir") + 1]), world), "unrelated process root")
        if name.startswith("tools."):
            require(argv[1:] == bridge.CHECKS[name[6:]] + ["--json"], "wrong live command")
        if name.startswith("worker."):
            require(argv[1:3] == ["--role", "harvester"] and "--once" in argv, "missing worker")
    for epoch, names in requests().items():
        sock = validate_socket(by_name, epoch, names, world)
        require(sock not in sockets, "reused socket evidence")
        sockets.add(sock)
    for epoch in EPOCHS:
        for key in ("receipt", "verified", "digests", "physical", "raw_match"):
            r = by_name[epoch + "." + key]
            require(r["expected"]["v"] == r["observed"]["v"] == by_name["initial." + key]["observed"]["v"],
                    "unverified source or restart")
    require(by_name["lost.write"]["exec"]["outcome"] == "indeterminate_write"
            and by_name["lost.write"]["exec"]["argv"] == by_name["reopen.retry"]["exec"]["argv"]
            and by_name["lost.write"]["exec"]["exit"] == 5
            and by_name["authority.refusal"]["exec"]["exit"] == 5
            and by_name["worker.interrupt"]["exec"]["signal"] == 9, "missing interruption evidence")
    require([r["fault"]["class"] for r in rows if r["fault"]].count("lost_reply") == 1,
            "missing replay evidence")


def physical(root):
    result = {}
    for context in CONTEXTS:
        files = sorted((root / "ledger" / context).glob("*.seg"))
        require(files and all(p.is_file() and not p.is_symlink() for p in files), "missing durable segment")
        result[context] = digest([[p.name, tl.blake3_file(str(p))] for p in files])
    return result


def filing_source(root, fact, entry):
    value, _, leaf = entry
    for path in (root / "cas/chunks").glob("*.chunk"):
        if path.is_symlink() or not path.resolve().is_relative_to(root.resolve()) or path.stat().st_size > 4096:
            continue
        content = path.read_bytes()
        chunk, actual = bridge.single_chunk(content)
        if actual == leaf:
            row = decode(content)
            require(path.stem == chunk and row["fact_id"] == fact and row["amount_mantissa"] == value
                    and row["company_id"] == "C001060" and row["report_year"] == 2025, "wrong stored fact")
            return path
    raise bridge.Mismatch("no source chunk for the committed filing")


class ContinuousBridge(bridge.Bridge):
    inspection_requests = 8

    def __init__(self, script):
        super().__init__(script, "BD-967")
        self.build = os.environ.get("FPLINE_BRIDGE_BUILD_SOURCE") or self.revision

    def validate(self, rows, *, pending_end=False):
        reconcile(rows, self.pins, self.candidate, pending_end=pending_end)

    def read_bytes(self, epoch):
        sha = self.source["raw_sha256"]
        answer = self.cli(epoch + ".bytes", ["survey", "raw", "get", sha, "--expected-sha256", sha,
                          "--as-of", self.cut], "survey.raw.get")
        row = answer["data"]
        self.record(epoch + ".raw_match",
                    [self.cut, self.source["cas_root"], self.source["receipt_digest"], 1, True,
                     self.source["request_id"], sha, tl.blake3_bytes(BODY)],
                    [answer["anchor"], row["cas_blake3"], row["batch_digest"], row["cell_src_seq"],
                     row["loopback_fixture"], row["request_id"], row["raw_sha256"],
                     tl.blake3_bytes(bytes.fromhex(row["raw_hex"]))])

    def inspect(self, epoch):
        super().inspect(epoch)
        self.read_bytes(epoch)
        current = physical(self.data)
        if epoch == "initial":
            self.initial = current
            for fact, entry in self.facts.items():
                filing_source(self.data, fact, entry)
        self.record(epoch + ".physical", self.initial, current)

    def lost_ack(self):
        # Close the consumer before the CLI writes. Its real stdout flush fails
        # after dispatch. No outcome bytes or id from this command are available.
        args = list(self.gate_args)
        args[args.index("M0/multiplier")] = "M0/ceiling-nowcast"
        args[-1] = f"fpline1:{bridge.WORLD}:gate:KA-RB-02:M0:BRIDGE2:g0"
        with self.daemon("lost", 1):
            self.current = "lost.write"
            start = time.monotonic()
            request = self.bind_request("gate.register", args, True)
            reader, writer = os.pipe()
            os.close(reader)
            env = dict(self.env, FPLINE_SOCKET=str(self.sock), FPLINE_CREDENTIAL_FILE=str(self.ci))
            with os.fdopen(writer, "wb") as closed_output:
                child = subprocess.run([self.executable("fpline"), *args], env=env, cwd=ROOT,
                    stdin=subprocess.DEVNULL, stdout=closed_output, stderr=subprocess.PIPE, timeout=45)
            rec = bridge.execution("fpline", self.pins["fpline"], args, child.returncode, self.anchor, None)
            rec["outcome"] = "indeterminate_write"
            extra = dict(self.binding, request=request,
                         stdout=tl.blake3_bytes(b""), stderr=tl.blake3_bytes(child.stderr))
            self.record("lost.write", 5, child.returncode, start=start, rec=rec, extra=extra)
        saved = physical(self.data)
        require(saved["CELL-GATE"] != self.initial["CELL-GATE"] and
                all(saved[k] == self.initial[k] for k in ("CELL-FIL", "CELL-SRC")), "missing isolated gate commit")
        with self.daemon("reopen", 4):
            retry = self.cli("reopen.retry", args, "gate.register", ci=True)["data"]
            records = self.cli("reopen.show", ["gate", "show", "KA-RB-02"], "gate.show")["data"]["records"]
            self.read_bytes("reopen")
            anchor = self.cli("reopen.anchor", ["anchor", "show", "--anchor", self.cut], "anchor.show")
            self.record("reopen.once", [True, [[1, self.gate_id], [2, retry["record_id"]]], self.cut,
                                        self.baseline[2], saved],
                        [retry["already_prepared"], sorted([r["seq"], r["record_id"]] for r in records),
                         anchor["anchor"], digest(anchor["data"]), physical(self.data)], fault="lost_reply")

    def damaged_authority(self):
        self.current = "authority.refusal"
        # Only the disposable copy is writable here. Keep the original source
        # and both histories for post-mortem comparison.
        fact, entry = next(iter(self.facts.items()))
        source = filing_source(self.data, fact, entry)
        before = physical(self.data)
        damaged = self.scratch / "damaged"
        require(not any(p.is_symlink() for p in self.data.rglob("*")), "unexpected link in fixture")
        shutil.copytree(self.data, damaged, symlinks=True, ignore=shutil.ignore_patterns("*.sock"))
        target = filing_source(damaged, fact, entry)
        require(not source.samefile(target) and physical(damaged) == before, "fixture isolation")
        original = tl.blake3_file(str(source))
        with target.open("r+b") as output:
            first = output.read(1)
            output.seek(0)
            output.write(bytes([first[0] ^ 1]))
        altered = tl.blake3_file(str(target))
        require(original != altered, "source damage absent")
        sock = self.scratch / "damaged.sock"
        credential = self.scratch / "damaged.op"
        args = ["--role", "daemon", "--data-dir", str(damaged), "--socket", str(sock),
                "--credential-out", str(credential), "--max-requests", "0"]
        start = time.monotonic()
        child = subprocess.run([self.executable("fplined"), *args], cwd=ROOT, env=self.env,
                               stdin=subprocess.DEVNULL, capture_output=True, timeout=15)
        rec = bridge.execution("fplined", self.pins["fplined"], args, child.returncode, self.anchor, None)
        reason = f"filing evidence at CELL-FIL seq {entry[1]}: CAS source verification failed".encode()
        self.record("authority.refusal", [5, True, True, False, False, before, before, original, altered],
                    [child.returncode, b"fplined startup failed:" in child.stderr, reason in child.stderr,
                     sock.exists(), credential.exists(), physical(damaged), physical(self.data),
                     tl.blake3_file(str(source)), tl.blake3_file(str(target))],
                    start=start, rec=rec, fault="damaged_source",
                    extra={"world": digest(str(damaged)), "original": original, "altered": altered,
                           "stdout": tl.blake3_bytes(child.stdout), "stderr": tl.blake3_bytes(child.stderr)})

    def exercise(self):
        self.current = "candidate.pins"
        expected = decode(os.environ.get("FPLINE_BRIDGE_CANDIDATE", "{}"))
        require(self.revision == "snapshot" or self.build.removesuffix("-dirty") == self.revision,
                "build revision differs from checkout")
        identity = candidate(expected, self.build, self.profile, self.pins)
        self.record("candidate.pins", digest([expected[k] for k in
                    ("revision", "profile", "fpline", "fplined", "xtask")]), identity,
                    extra={"build": identity, "verifier": tl.blake3_file(__file__)})
        super().exercise()
        if not self.writer.step_fail:
            self.lost_ack()
            self.damaged_authority()


if __name__ == "__main__":
    sys.exit(bridge.main(ContinuousBridge, ROOT / "tests/e2e/bd-967.sh"))
