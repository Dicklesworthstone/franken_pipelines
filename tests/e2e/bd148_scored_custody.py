"""BD-148. Local isolation evidence in an explicitly provisioned Linux lab.

The parent owns the disposable processes. A separate, unprivileged child
checks the actor view. The issuer checks openings in private. Neither the
NDJSON nor an error report contains a raw child response or private input.
"""
import errno
from hmac import compare_digest
import json
import os
from pathlib import Path
import re
import socket
import stat
import subprocess
import sys
import tempfile
import time

import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BEAD = "BD-148"
GATE = "GATE-GYM-SEAL-01"
PROBE = "e2e_bd_148"
SCORER = "fpline-scored"
TASK = "gasday_imbalance_control"
ACTOR = "tf_scheduler"
WORLD = "sim.wabcdef.1234abcd"
CLI_KEY = f"fpline1:{WORLD}:gym:operator-local:agent:NT:g0"
FILES = {
    "fixtures": "fixtures/gym/score_record/v0/pre_retirement_actor.json",
    "seal": "fixtures/gym/seal_receipt/v0/pre_retirement_sealed.bin",
    "registry": "registries/refusals.toml",
    "gates": "registries/gates.toml",
    "profiles": "registries/m1/build_profiles.toml",
    "authenticator": "crates/fpline-core/src/hash.rs",
    "stack_lock": "franken-stack.lock",
    "script": "tests/e2e/bd148_scored_custody.sh",
    "driver": "tests/e2e/bd148_scored_custody.py",
    "cargo_parent": "tests/e2e/cargo_parent.py",
    "testlog": "tests/e2e/testlog_v1.py",
    "host": "crates/fpline-service/tests/e2e_bd_148.rs",
    "lab": "crates/fpline-service/tests/custody/lab.rs",
    "probe": "crates/fpline-service/tests/custody/probe.rs",
    "lifecycle": "crates/fpline-service/tests/custody/lifecycle.rs",
    "evidence": "crates/fpline-service/tests/custody/evidence.rs",
    "process": "crates/fpline-service/tests/custody/process.rs",
    "scorer": "crates/fpline-service/src/bin/fpline-scored.rs",
    "socket": "crates/fpline-service/src/scored/mod.rs",
    "journal": "crates/fpline-service/src/scored/journal.rs",
    "storage": "crates/fpline-service/src/gym_storage.rs",
    "service_main": "crates/fpline-service/src/main.rs",
    "daemon": "crates/fpline-service/src/daemon.rs",
    "framing": "crates/fpline-service/src/socket.rs",
    "gateway": "crates/fpline-service/src/gym_gateway.rs",
    "enrollment": "crates/fpline-service/src/gym_gateway/enrollment.rs",
    "timestamp_verify": "crates/fpline-forecast/src/receipt_verify.rs",
    "catalog_check": "crates/fpline-cli/catalog/check.schema.json",
    "cli": "crates/fpline-cli/src/client.rs",
    "catalog": "crates/fpline-cli/src/catalog.rs",
    "verbs": "crates/fpline-cli/catalog/verbs.toml",
    "outputs": "crates/fpline-cli/catalog/outputs.json",
    "scored_mod": "crates/fpline-gym-scored/src/custody/mod.rs",
    "scored_authority": "crates/fpline-gym-scored/src/custody/authority.rs",
    "scored_protocol": "crates/fpline-gym-scored/src/custody/protocol.rs",
    "scored_engine": "crates/fpline-gym-scored/src/custody/engine.rs",
    "scored_manifest": "crates/fpline-gym-scored/src/custody/manifest.rs"
}
FAULTS = {"changed_attempt": "receipt_binding", "below_minimum": "allowance_floor",
          "restart": "durable_draw"}
CANARIES = ("lab_private_member_48", "lab_private_E5", "70123456")
CLI = "fpline"
DAEMON = "fplined"
CLEAN = {"LANG": "C", "TZ": "UTC"}
MARK = b"FPLINE_BD148_RESPONSE:"
TIMEOUT = 90


def require(ok, code="V-18"):
    if not ok:
        raise ValueError(code)


def decode(raw):
    def distinct(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "V-02")
        return result
    return json.loads(raw, object_pairs_hook=distinct,
                      parse_constant=lambda _: require(False, "V-02"))


def encode(obj):
    return tl.canonical_json(obj).encode("utf-8")


def safe_bytes(data):
    return all(value.encode() not in data for value in CANARIES)


def public_data(envelope):
    # FMT-ENV-1 requires an explicit untrusted array, including on
    # refusals. These endpoints never return untrusted text. Preserve
    # the whole envelope for the execution digest.
    data = envelope["data"]
    require(type(data) is dict and data.get("untrusted") == [], "V-13")
    return {key: value for key, value in data.items() if key != "untrusted"}


def actor_channel(path, verb, args):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sock:
        sock.settimeout(12)
        sock.connect(path)
        sock.sendall(encode(dict(verb=verb, args=args)) + b"\n")
        sock.shutdown(socket.SHUT_WR)
        response = sock.makefile("rb").read(1048577)
    require(0 < len(response) <= 1048576 and response.endswith(b"\n")
            and response.count(b"\n") == 1 and safe_bytes(response), "V-14")
    obj = decode(response)
    if "refusal" in obj:
        require(set(obj) == {"refusal"} and type(obj["refusal"]) is int)
        return obj
    require(verb == "gym.start" and set(obj) == {"result"}
            and set(obj["result"]) == {"world", "episode", "seed_commitment", "task", "budget"}, "V-14")
    return obj


def denied(path, mode):
    # Never read or write a single byte, even on an unexpected success.
    try:
        fd = os.open(path, mode | os.O_CLOEXEC | os.O_NOFOLLOW)
    except OSError as error:
        return error.errno in {errno.EACCES, errno.EPERM}
    os.close(fd)
    return False


def actor_checks(request):
    require(os.geteuid() != 0 and os.geteuid() == request["uid"])
    if request["op"] == "channel":
        return actor_channel(request["socket"], request["verb"], request["args"])
    require(request["op"] == "isolation")
    # Only this test's private scorer, a live sibling under the same
    # launcher, is in scope. No attach, signal or inspection of memory.
    proc = Path("/proc") / str(int(request["pid"]))
    fields = dict(line.split(":", 1) for line in (proc/"status").read_text().splitlines() if ":" in line)
    actor = dict(line.split(":", 1) for line in Path("/proc/self/status").read_text().splitlines() if ":" in line)
    require(fields["Name"].strip() == SCORER and int(fields["PPid"]) == os.getppid()
            and int(fields["Uid"].split()[1]) == request["scorer"])
    state = Path(request["state"])
    targets = [state/"plan.json", state/"signing.key", state/"journal"/"00000000000000000000.seal",
               state/"draws"/"00000000000000000000.seal"]
    return {
        "read": all(denied(p, os.O_RDONLY) for p in targets),
        "write": all(denied(p, os.O_WRONLY) for p in targets),
        "enumerate": denied(state/"journal", os.O_RDONLY | os.O_DIRECTORY),
        "environment": denied(proc/"environ", os.O_RDONLY) and set(os.environ) <= {"TZ", "LANG", "LC_CTYPE"},
        # This operation is gated by the kernel's PTRACE_MODE_ATTACH_FSCREDS.
        "attach_permission": denied(proc/"mem", os.O_RDONLY),
        "executables": all(not os.access(p, os.W_OK) for p in request["programs"]),
        "clock_privilege": all(int(p["CapEff"].strip(), 16) == 0 for p in (actor, fields)),
    }


def command_record(name, binary, args, status, envelope=None):
    return dict(bin=name, bin_digest=binary, argv=[name, *map(str, args)], env=CLEAN,
                exit=status if status >= 0 else None, signal=-status if status < 0 else None,
                outcome="envelope" if envelope else ("exit_no_envelope" if status >= 0 else "signal"),
                envelope_digest=tl.blake3_bytes(encode(envelope)) if envelope else None,
                envelope_event=envelope["event"] if envelope else None,
                anchor_before=None, anchor_after=None, certs=[])


def programs(probe=PROBE, prefix="FPLINE_BD148"):
    if not os.getenv("FPLINE_SCORED_BIN") and os.getenv("XTASK_BIN") == "/usr/bin/false":
        return {probe: "/usr/bin/false"}, True
    parent = cargo_parent.executable()
    require(parent == Path(os.environ[prefix + "_PROBE"]).absolute()
            and cargo_parent.profile_dir(parent) and parent.name.startswith(probe + "-"), "V-12")
    bins = {probe: str(parent)}
    for name, variable in [(SCORER, "FPLINE_SCORED_BIN"), (DAEMON, "FPLINED_BIN"), (CLI, "FPLINE_BIN")]:
        path = Path(os.environ[variable]).resolve(strict=True)
        require(path.name == name and path.is_file() and os.access(path, os.X_OK), "V-12")
        bins[name] = str(path)
    require(Path(bins[SCORER]).parent == cargo_parent.profile_dir(parent)
            and Path(bins[DAEMON]).parent != Path(bins[SCORER]).parent, "V-12")
    return bins, False


def sources(bins, smoke, *, files=FILES, bead=BEAD, faults=FAULTS, prefix="FPLINE_BD148",
            library_name="bd148-custody-v1"):
    pins = {name: tl.blake3_file(str(ROOT / path)) for name, path in files.items()}
    pins["world"] = tl.blake3_bytes(WORLD.encode())
    pins.update({"bin:" + name: tl.blake3_file(path) for name, path in bins.items()})
    library = None
    if not smoke:
        library = decode(os.environ[prefix + "_TRIALS"])
        require(library["schema"] == "fpline.fault_library_v10/1"
                and library["library_name"] == library_name
                and set(library["classes"]) == set(faults), "V-10")
        for name, control in faults.items():
            item = library["classes"][name]
            require(item["kind"] == "deterministic" and item["owner_bead"] == bead
                    and item["trials"] == 1 and item["controls"] == [control], "V-10")
        pins["mutation_library"] = library["library_digest"]
        pins["mutation_cas"] = "blake3:" + os.environ[prefix + "_CAS"]
    revision, _ = tl.commit_digest(str(ROOT), list(pins.values()))
    if revision != "snapshot":
        for args in (["ls-files", "--error-unmatch", "--"], ["diff", "--quiet", revision, "--"]):
            if subprocess.run(["git", *args, *files.values()], cwd=ROOT, capture_output=True,
                              check=False, timeout=30).returncode:
                revision = "snapshot"
                break
    if revision == "snapshot":
        revision += "-" + tl.blake3_hex(encode(pins))
    pins["commit"] = tl.blake3_bytes(revision.encode())
    return pins, revision, library


class Evidence:
    bead = BEAD
    gate = GATE
    faults_spec = FAULTS
    canaries = CANARIES
    driver = __file__
    replay = ["bash", FILES["script"]]
    inputs = ("fixtures", "seal", "profiles", "registry", "driver")

    def __init__(self, pins, revision, library):
        self.pins = pins
        self.writer = tl.TestlogWriter(self.bead, str(ROOT), self.driver, "m1-scorer", pins, revision,
                                       replay_argv=self.replay)
        self.library = library
        self.registries = tl.TestlogRegistries(ROOT / "registries")
        self.steps = set()
        self.executed = set()
        self.faults = set()
        self.seed = None
        self.started = time.monotonic_ns()

    def emit(self, step, expected, observed, *, code=None, execution=None):
        require(step not in self.steps)
        self.steps.add(step)
        ok = type(expected) is type(observed) and observed == expected
        refusal = None
        if code is not None:
            key = f"FPLINE-REF-{code:03}"
            refusal = dict(code=key, title=self.registries.refusals[key]["name"])
        decision = "refused" if refusal else "accepted"
        fault = None
        if step.startswith("fault."):
            name = step[6:]
            self.faults.add(step)
            fault = dict(library=self.library["library_digest"], trial=0,
                         control=self.faults_spec[name] if ok else "missed", **{"class": name})
            decision = "caught" if ok else "missed"
        if execution:
            self.executed.add(step)
        inputs = {k: self.pins[k] for k in self.inputs}
        self.writer.emit(step=step, inputs=inputs, gate=self.gate, stage=None,
                         seed=dict(kind="commitment", value=self.seed) if self.seed else None,
                         expected=dict(tl.capture_typed_value(expected), src="spec:" + self.bead),
                         observed=tl.capture_typed_value(observed), cmp_op="eq",
                         verdict="PASS" if ok else "FAIL",
                         decision=decision if ok or fault else "indeterminate",
                         reason=None if ok else "Custody comparison failed at " + step,
                         refusal=refusal, fault=fault, exec_rec=execution,
                         elapsed_ms=(time.monotonic_ns() - self.started) / 1e6)
        self.started = time.monotonic_ns()
        if not ok:
            raise CaseFailure()

    def finish(self, output):
        # Trace identity is assigned only after the external seed stamp.
        # No earlier reply or input contains a seed or proposed commitment.
        if self.seed is not None:
            for record in self.writer.records[1:]:
                record["seed"] = dict(kind="commitment", value=self.seed)
        stage = Path(tempfile.mkdtemp(prefix=".bd148-", dir=output.parent)) / "custody.ndjson"
        report = self.writer.finish_and_write(str(stage))
        raw, trace = tl.validate_log_bytes(stage.read_bytes(), expected_bead=self.bead,
            expected_bin_digests=self.writer.required_bins, log_path=stage,
            require_exec_steps=frozenset(self.executed), require_fault_steps=frozenset(self.faults),
            fault_library=self.library, registries=self.registries, canaries=frozenset(self.canaries))
        require(compare_digest(raw, report["log_digest"]) and compare_digest(trace, report["trace_digest"]))
        if report["verdict"] == "FAIL":
            os.link(tl.crash_pack_path(stage, self.writer.run_id), tl.crash_pack_path(output, self.writer.run_id))
        else:
            require(self.seed is not None and self.faults == {"fault." + k for k in self.faults_spec})
        os.link(stage, output)
        print(tl.canonical_json(dict(report, eligible=False, commitment=self.seed, log_path=str(output))))
        return 0 if report["verdict"] == "PASS" else 8


class CaseFailure(Exception):
    """An exact check failed and its NDJSON row has already been recorded."""


def check_report(data, time_code, build_code, key_code, budget_code):
    """Verify every independent guard and the single frozen public anchor."""
    require(set(data) == {"verb", "owning_prepare", "anchor", "policy_epoch", "ready",
                          "preconditions", "witnesses", "budget_assumptions"}, "V-13")
    require(data["verb"] == "gym.agent.check" and data["owning_prepare"] == "gym.agent.register"
            and type(data["policy_epoch"]) is int and data["policy_epoch"] == 1, "V-13")
    require(data["budget_assumptions"] == [dict(kind="attention_units", limit="bounded_compute",
                                               observed="0_domain_writes")], "V-13")
    witness, = data["witnesses"]
    require(witness["kind"] == "anchor" and re.fullmatch(r"[0-9a-f]{64}", witness["digest"])
            and witness["id"] == data["anchor"] == "anc_" + witness["digest"][:16], "V-13")
    expected = (time_code, build_code, key_code, budget_code)
    names = ("G-TIME", "G-ENV", "G-KEY", "G-BUDGET")
    for row, name, code in zip(data["preconditions"], names, expected, strict=True):
        status = "indeterminate" if code is None else ("fail" if code else "pass")
        if (row["guard"] != name or row["status"] != status or not row["reason"]
                or row["code"] != (f"FPLINE-REF-{code}" if code else None) or row["fix"] != []):
            return False
    return data["ready"] is all(code == 0 for code in expected)


class Lab:
    probe_name = PROBE
    action = "bd148_lab_action"
    marker = MARK

    def __init__(self, bins, log):
        self.bins = bins
        self.log = log
        self.children = []
        require(sys.platform.startswith("linux") and os.geteuid() == 0, "V-11")
        self.scorer = int(os.environ["FPLINE_BD148_SCORER_UID"])
        self.actor = int(os.environ["FPLINE_BD148_ACTOR_UID"])
        self.group = int(os.environ["FPLINE_BD148_GROUP"])
        require(min(self.scorer, self.actor, self.group) > 0 and self.scorer != self.actor, "V-11")
        # Only new, empty lab directories. No account or group changes.
        self.base = Path(tempfile.mkdtemp(prefix="bd148-", dir="/tmp")).resolve()
        self.private = self.directory("state", self.scorer, 0o700)
        self.port = self.directory("port", self.scorer, 0o750)
        self.public = self.directory("actor", self.actor, 0o700)
        self.base.chmod(0o711)

    def directory(self, name, user, mode):
        target = self.base / name
        target.mkdir(mode=0o700)
        os.chown(target, user, self.group)
        target.chmod(mode)
        return target

    def identity(self, uid):
        return dict(user=uid, group=self.group, extra_groups=[], umask=0o077, env=CLEAN,
                    cwd=self.private if uid == self.scorer else self.public)

    def probe(self, op, **fields):
        if op != "setup":
            fields["socket"] = str(self.custody)
        argv = ["--exact", self.action, "--ignored", "--nocapture", "--test-threads=1"]
        result = subprocess.run([self.bins[self.probe_name], *argv], input=encode(dict(op=op, **fields)),
                                capture_output=True, timeout=TIMEOUT, check=False, **self.identity(self.scorer))
        require(result.returncode == 0 and safe_bytes(result.stdout + result.stderr), "V-11")
        rows = [line.split(self.marker, 1)[1] for line in result.stdout.splitlines() if self.marker in line]
        require(len(rows) == 1, "V-11")
        if op == "setup":
            self.log.emit("exec.provision", 0, result.returncode,
                          execution=command_record(self.probe_name, self.log.pins["bin:"+self.probe_name],
                                                   argv, result.returncode))
        return decode(rows[0])

    def sandbox(self, **fields):
        result = subprocess.run([sys.executable, "-B", str(ROOT/FILES["driver"]), "--actor"],
            input=encode(dict(uid=self.actor, **fields)), check=False, timeout=TIMEOUT,
            capture_output=True, **self.identity(self.actor))
        require(result.returncode == 0 and safe_bytes(result.stdout + result.stderr), "V-14")
        return decode(result.stdout)

    def actor_call(self, verb, **args):
        return self.sandbox(op="channel", verb=verb, socket=str(self.custody), args=args)

    def launch(self, name, uid, args, path, mode):
        proc = subprocess.Popen([self.bins[name], *args], stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, **self.identity(uid))
        self.children.append((proc, name, args))
        until = time.monotonic() + TIMEOUT
        while time.monotonic() < until and proc.poll() is None:
            try:
                info = path.lstat()
                if stat.S_ISSOCK(info.st_mode) and info.st_uid == uid and stat.S_IMODE(info.st_mode) == mode:
                    return proc
            except FileNotFoundError:
                pass
            time.sleep(0.025)
        raise ValueError("V-11")

    def scorer_start(self, suffix):
        self.custody = self.port / (suffix + ".sock")
        self.process = self.launch(SCORER, self.scorer, ["--state-dir", str(self.private), "--socket",
            str(self.custody), "--gateway", f"{self.actor}={ACTOR}"], self.custody, 0o660)

    def gateway_start(self, suffix, count, receipt_world=None, *, simulation_world=WORLD):
        area = self.public / suffix
        self.socket = area / "run" / "api.sock"
        self.credential = area / "operator.cred.json"
        scope = ["--receipt-world", receipt_world] if receipt_world else ["--simulation-world", simulation_world]
        args = ["--role", "gateway", "--data-dir", str(area), "--socket", str(self.socket),
                *scope, "--credential-out", str(self.credential),
                "--custody-socket", str(self.custody), "--scorer-uid", str(self.scorer),
                "--max-requests", str(count)]
        self.gateway = self.launch(DAEMON, self.actor, args, self.socket, 0o600)
        require(stat.S_IMODE(self.credential.stat().st_mode) == 0o600)

    def exit(self, proc, step, expected=0):
        out, err = proc.communicate(timeout=TIMEOUT)
        require(not out and safe_bytes(err), "V-14")
        name, args = next((name, args) for child, name, args in self.children if child is proc)
        if name == DAEMON:
            # No ledger, public snapshot, private journal or operator
            # storage may be created in this actor-only role.
            area = self.socket.parent.parent
            require(sorted(p.name for p in area.iterdir()) == ["operator.cred.json", "run"], "V-14")
            require([p.name for p in self.socket.parent.iterdir()] == ["api.sock"], "V-14")
            for path, mode in ((area, 0o700), (self.socket.parent, 0o700), (self.socket, 0o600),
                               (self.credential, 0o600)):
                entry = path.lstat()
                require(entry.st_uid == self.actor and stat.S_IMODE(entry.st_mode) == mode, "V-14")
        self.log.emit(step, expected, proc.returncode,
            execution=command_record(name, self.log.pins["bin:"+name], args, proc.returncode))

    def reap(self):
        for proc, _, _ in reversed(self.children):
            if proc.poll() is None:
                proc.kill()
                proc.communicate(timeout=TIMEOUT)

    def cli(self, step, command, refusal=None, mode="gym"):
        argv = [*command, "--socket", str(self.socket), "--credential-file", str(self.credential), "--json"]
        run = subprocess.run([self.bins[CLI], *argv], capture_output=True,
                             check=False, timeout=TIMEOUT, **self.identity(self.actor))
        require(safe_bytes(run.stdout + run.stderr) and len(run.stdout.splitlines()) == 1, "V-14")
        env = decode(run.stdout)
        data = public_data(env)
        require(env["mode"] == mode and env["verb"] == ".".join(command[:3]) and env["v"] == 1, "V-13")
        record = command_record(CLI, self.log.pins["bin:"+CLI], argv, run.returncode, env)
        actual = 0
        if env["event"] == "refusal":
            require(not data and env["refusal"] is not None, "V-13")
            ref = env["refusal"]
            require(ref["title"] == self.log.registries.refusals[ref["code"]]["name"], "V-09")
            actual = int(ref["code"].removeprefix("FPLINE-REF-"))
            if step == "exec.changed_body":
                require(run.returncode == 6 and [r["code"] for r in ref["also_failing"]]
                        == ["FPLINE-REF-612"], "V-13")
        else:
            require(env["event"] == "result" and env["refusal"] is None, "V-13")
            if command[:3] == ["gym", "agent", "check"]:
                require(env["anchor"] == data["anchor"], "V-13")
        self.log.emit(step, refusal or 0, actual, code=actual or None, execution=record)
        return data

    def refuse(self, step, answer, code):
        observed = answer.get("refusal", 0) if set(answer) == {"refusal"} else 0
        self.log.emit(step, code, observed, code=observed or None)

    def controller(self, op, **fields):
        answer = self.probe(op, **fields)
        require(set(answer) == {"result"})
        return answer["result"]

    def run(self):
        setup = self.probe("setup", actor=str(self.actor), binary=self.log.pins["bin:"+SCORER])
        registration = setup["registration"]
        command = ["gym", "agent", "register", "--agent", registration["agent"],
                   "--committed-at", str(registration["committed_at"]),
                   "--time-receipt", registration["time_receipt"], "--key"]
        dry = ["gym", "agent", "check", *command[3:-1]]
        altered = dry.copy()
        # Keep the real signed proof, changing only the claimed build.
        altered[4] = "blake3:" + tl.blake3_hex(b"different lab build")
        self.scorer_start("first")
        self.gateway_start("enroll", 11)
        self.refuse("admission.missing", self.actor_call("gym.start", task=TASK, run=0), 609)
        self.refuse("admission.freeze", self.probe("draw"), 612)
        missing = self.cli("exec.check_unpinned", dry)
        self.log.emit("preflight.unpinned", True, check_report(missing, None, None, None, 609))
        estimate = self.cli("exec.estimate", ["gym", "budget", "check", TASK])
        expected = dict(task=TASK, estimate=dict(max_steps=120, max_tokens=250000,
                        max_tool_calls=400, max_wall_secs=3600))
        self.log.emit("budget.checked", True, estimate == expected)
        valid = self.cli("exec.check_valid", dry)
        self.log.emit("preflight.ready", True, check_report(valid, 0, 0, 0, 0)
                      and valid["anchor"] != missing["anchor"])
        invalid = self.cli("exec.check_invalid", altered)
        self.log.emit("preflight.independent", True, check_report(invalid, 612, 612, 0, 0)
                      and invalid["anchor"] == valid["anchor"])
        self.refuse("admission.before_commit", self.actor_call("gym.start", task=TASK, run=0), 612)
        self.cli("exec.world", command + [CLI_KEY.replace(WORLD, "sim.wghijkl.01234567")], 305)
        frozen = self.cli("exec.register", command + [CLI_KEY])
        replay = self.cli("exec.register_again", command + [CLI_KEY])
        self.log.emit("arm.same", True, frozen == replay and set(frozen) == {"agent_commitment", "committed_at_anchor"})
        conflict = self.cli("exec.check_slot", altered)
        self.log.emit("preflight.slot", True, check_report(conflict, 612, 612, 560, 0)
                      and conflict["anchor"] != valid["anchor"])
        self.cli("exec.changed_body", command[:3] + altered[3:] + ["--key", CLI_KEY], 560)
        enrolled = self.cli("exec.check_enrolled", dry)
        self.log.emit("preflight.enrolled", True, check_report(enrolled, 0, 0, 0, 0)
                      and enrolled["anchor"] == conflict["anchor"])
        self.refuse("admission.no_slot", self.probe("draw"), 613)
        self.refuse("fault.changed_attempt", self.probe("changed_attempt"), 613)
        self.refuse("fault.below_minimum", self.probe("below_minimum"), 613)
        self.refuse("admission.still_unfunded", self.probe("draw"), 613)
        # The only durable pages at this point are the estimate and freeze.
        def pages():
            return sorted(p.name for p in (self.private/"journal").glob("*.seal"))
        self.log.emit("admission.no_draw", True, pages() == [f"{i:020}.seal" for i in range(2)]
                      and not any((self.private/"draws").iterdir()))
        debit = self.controller("reserve")
        drawn = self.controller("draw")
        require(set(drawn) == {"seed_commitment", "truth_commitment"} and
                all(re.fullmatch(r"blake3:[0-9a-f]{64}", x) for x in drawn.values()))
        sizes = pages()
        self.process.kill()
        self.exit(self.process, "exec.cut", -9)
        offline = self.cli("exec.check_offline", dry)
        self.log.emit("preflight.offline", True, offline == enrolled)
        self.exit(self.gateway, "exec.enrollment_gateway")
        self.scorer_start("resumed")
        self.gateway_start("receipts", 3)
        repeated = self.controller("reserve")
        same = self.controller("draw")
        self.log.emit("fault.restart", True, repeated == debit and same == drawn and len(sizes) == 4 and pages() == sizes)
        self.refuse("admission.before_stamp", self.actor_call("gym.start", task=TASK, run=0), 612)
        stamp = self.controller("commit", drawn=drawn)
        require(compare_digest(drawn["seed_commitment"], stamp["seed_commitment"]))
        self.log.seed = stamp["seed_commitment"]
        self.log.emit("commit.published", True, stamp["truth_commitment"] == drawn["truth_commitment"]
                      and len(stamp["time_receipt"]) > 128)
        self.log.emit("commit.same", True, self.controller("commit", drawn=drawn) == stamp and len(pages()) == 5)
        admitted = self.actor_call("gym.start", task=TASK, run=0)["result"]
        ep = admitted["episode"]
        self.log.emit("admission.bound", True, bool(re.fullmatch(r"ep_[0-9a-f]{32}", ep)
            and re.fullmatch(r"sim\.w[a-z2-7]{6}\.[0-9a-f]{8}", admitted["world"])
            and admitted["budget"] == estimate["estimate"] and admitted["task"] == TASK
            and compare_digest(admitted["seed_commitment"], self.log.seed)))
        self.cli("exec.early_receipt", ["gym", "receipt", "show", ep], 604)
        self.refuse("actor.critic", self.actor_call("critic-only"), 602)
        self.refuse("actor.evaluation", self.actor_call("evaluation-only"), 602)
        self.refuse("actor.key", self.actor_call("key"), 601)
        checks = self.sandbox(op="isolation", pid=self.process.pid, scorer=self.scorer,
                              state=str(self.private), programs=list(self.bins.values()))
        for name in ("read", "write", "enumerate", "environment", "attach_permission", "executables", "clock_privilege"):
            self.log.emit("isolation." + name, True, checks[name])
        seal = self.controller("close", episode=ep, public=setup["public"], frozen=frozen, drawn=drawn)
        shown = self.cli("exec.receipt", ["gym", "receipt", "show", ep])
        self.log.emit("seal.signature", True, shown["receipt"] == seal and seal["agent_commitment"] == frozen["agent_commitment"]
            and seal["scorer_build"] == self.log.pins["bin:"+SCORER] and "revealed_seed" not in seal
            and shown["agent_timestamp"] == registration["time_receipt"] and shown["seed_timestamp"] == stamp["time_receipt"])
        self.refuse("actor.unretired", self.actor_call("reveal", recipient="private_replay"), 601)
        self.refuse("reviewer.unretired", self.probe("open"), 601)
        retired = self.controller("retire")
        self.log.emit("release.retired", True, self.controller("retire") == retired and len(pages()) == 8)
        self.log.emit("opening.verified", True, self.controller("open", retired=retired, drawn=drawn))
        self.refuse("actor.retired", self.actor_call("reveal", recipient="private_replay"), 601)
        again = self.cli("exec.final_receipt", ["gym", "receipt", "show", ep])
        self.log.emit("seal.stable", True, again == shown)
        self.exit(self.gateway, "exec.receipt_gateway")
        # Local read-only sessions over the same closed lab episode.
        # No provider, production data or external operation is involved.
        for label, mode, world in (("shadow", "shadow", "sho.deplocal.1"),
                                   ("advisory", "live-advisory", "live.deplocal.1")):
            self.gateway_start(label, 4, world)
            self.cli(f"exec.{label}_budget", ["gym", "budget", "check", TASK], 305, mode)
            self.cli(f"exec.{label}_check", dry, 305, mode)
            self.cli(f"exec.{label}_register", command + [CLI_KEY], 305, mode)
            public = self.cli(f"exec.{label}_receipt", ["gym", "receipt", "show", ep], mode=mode)
            self.log.emit(f"seal.{label}", True, public == shown)
            self.exit(self.gateway, f"exec.{label}_gateway")
        self.log.emit("scorer.stopped", True, self.controller("stop"))
        self.exit(self.process, "exec.scorer")



def main():
    if sys.argv[1:] == ["--actor"]:
        print(tl.canonical_json(actor_checks(decode(sys.stdin.buffer.read(1048577)))))
        return 0
    require(len(sys.argv) <= 2)
    output = sys.argv[1] if len(sys.argv) == 2 else os.environ["FPLINE_TESTLOG_OUT"]
    output = Path(output).absolute()
    output.parent.mkdir(parents=True, exist_ok=True)
    require(not os.path.lexists(output))
    bins, smoke = programs()
    pins, revision, library = sources(bins, smoke)
    evidence = Evidence(pins, revision, library)
    try:
        if smoke:
            cmd = ["/usr/bin/false", "--exact", "bd148_lab_action", "--ignored", "--nocapture", "--test-threads=1"]
            result = subprocess.run(cmd, capture_output=True, env=CLEAN, timeout=TIMEOUT, check=False)
            evidence.emit("exec.provision", 0, result.returncode,
                execution=command_record(PROBE, pins["bin:"+PROBE], cmd[1:], result.returncode))
            require(False, "V-11")
        else:
            lab = Lab(bins, evidence)
            try:
                lab.run()
            finally:
                lab.reap()
    except CaseFailure:
        pass
    return evidence.finish(output)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ArithmeticError, AssertionError, IndexError, KeyError, OSError, ValueError, TypeError,
            subprocess.SubprocessError) as exc:
        code = re.search(r"\bV-\d\d\b", str(exc))
        print("log_invalid:" + (code[0] if code else "V-02"), file=sys.stderr)
        sys.exit(8)
