"""Shared real-process and FMT-TESTLOG-1 controls for the two private firm pilots."""
from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import traceback

import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]

GATE = "GATE-CAP-01"
STAGE = GATE + "/M4/posted-index"
CLEAN = dict(LANG="C", TZ="UTC")
CID = {"s01": "C000516", "s02": "C000060"}
COMMON = {
    "stack_lock": "franken-stack.lock", "registry": "registries/refusals.toml",
    "gates": "registries/gates.toml", "format": "tests/e2e/testlog_v1.py",
    "harness": "tests/e2e/firm_pilot.py", "parent": "tests/e2e/cargo_parent.py",
    "s01": "fixtures/wp15/gtn_ioc_design.raw", "s02": "fixtures/wp15/nng_c000060_20261001.raw",
    "p313": "fixtures/wp15/firm_313_design.csv",
    "tariff": "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml",
    "right_schema": "crates/fpline-cli/catalog/firm-right-show.schema.json",
}
SHA = {
    "doc_s01": "8c3dd74767537edba1af79a9f9377c8063bfb29eb9a8f7237660c46b4aebca08",
    "doc_s02": "fd18bc64845a7616de8f67cd353677a694f090a75012ff67883553f9daadb523",
    "s01": "765a00557822abf2d85f20a8d085154daf53efa76c6a8edd38737ffcd6948a2e",
    "s02": "b0299d6de7582b3567f5cbfe3197d86eb8c9f1b647b96d0332525d621eef0002",
    "s03": "a37e4a329b3036d139cc2d198930efa9efa685bf2ea946dd25a129eb70cf5afa",
    "p313": "8d886d8415dbf8da98df2885123e7359ad0cce66c211cd095e16219f9a373407",
}
CANARIES = frozenset((*CID.values(), "west.invalid", "north.invalid", "Basin, One", "Example One",
                      "Synthetic tariff", "Fixture Operator", "Keystone", "C900001", "C900002"))

@dataclass(frozen=True)
class Pilot:
    number: str
    files: dict
    fixtures: tuple
    schemas: dict
    faults: dict
    ingest: dict
    counts: tuple
    canaries: frozenset = CANARIES

    @property
    def bead(self):
        return "BD-" + self.number

    @property
    def prefix(self):
        return "FPLINE_BD" + self.number + "_"

    def read(self, key):
        return decode(os.environ[self.prefix + key])


class Broken(AssertionError):
    """One of the pilots' own rules failed. Its text comes from these files, so it can be printed."""


def require(condition, rule="V-13"):
    if not condition:
        raise Broken(rule)


# What a refusal may never show: identifiers and quantities from the filings.
WITHHELD = (b"CTR-", b"0001250", b"000900", b"1250.50", b"00420", b"ff_", b"0000750", b"cr_", b"pev_", b"SYS-GAS-")


def shown(line):
    """The withheld strings in a reply. Every envelope has the flag tariff_effectiveness_claim, and that name holds "ff_"."""
    line = line.replace(b'"tariff_effectiveness_claim":false', b"")
    return [k.decode() for k in WITHHELD if k in line]


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs), "V-02")
    return result


def decode(data):
    return json.loads(data, object_pairs_hook=unique, parse_constant=lambda _: require(False, "V-02"))


def digest(obj):
    return tl.blake3_bytes(json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode())


def startup(spec):
    probe = "e2e_bd_" + spec.number
    smoke = os.getenv("FPLINED_BIN") == "/usr/bin/false" and not os.getenv(spec.prefix + "PROBE")
    programs = {"fplined": os.environ["FPLINED_BIN"]}
    files = spec.files.copy()
    library = None
    if smoke:
        bins = {"fplined": tl.blake3_file(programs["fplined"])}
    else:
        parent = cargo_parent.executable()
        require(parent == Path(os.environ[spec.prefix + "PROBE"]).absolute() and cargo_parent.profile_dir(parent)
                and parent.name.startswith(probe + "-"), "V-12")
        programs["fpline"] = os.environ["FPLINE_BIN"]
        for name, filename in programs.items():
            path = Path(filename).resolve(strict=True)
            require(path == cargo_parent.profile_dir(parent) / name and path.is_file() and os.access(path, os.X_OK), "V-12")
        # The Cargo parent pins both binaries with streaming BLAKE3 and
        # verifies the executed target again before issuing a CAS receipt.
        bins = spec.read("BINS")
        require(set(bins) == {*programs, probe} and all(tl.BLAKE3_RE.fullmatch(x) for x in bins.values()), "V-12")
        files = spec.read("FILES")
        require(all(files[k] == value for k, value in spec.files.items()), "V-06")
        library = spec.read("TRIALS")
        require(library["schema"] == "fpline.fault_library_v10/1"
                and library["library_name"] == f"bd{spec.number}-firm-v1", "V-10")
    pins = {}
    for name, filename in files.items():
        path = (ROOT / filename).resolve(strict=True)
        require(path.is_relative_to(ROOT) and path.is_file(), "V-06")
        if name in SHA:
            require(sha256(path.read_bytes()).hexdigest() == SHA[name], "V-06")
        pins[name] = tl.blake3_file(str(path))
    pins["fixtures"] = tl.blake3_bytes("\n".join(pins[k] for k in spec.fixtures).encode())
    pins.update({"bin:" + k: v for k, v in bins.items()})
    if library:
        pins.update(mutation_library=library["library_digest"],
                    mutation_cas="blake3:" + os.environ[spec.prefix + "CAS"])
    revision, _ = tl.commit_digest(str(ROOT), list(pins.values()))
    if revision != "snapshot":
        for args in (["ls-files", "--error-unmatch", "--"], ["diff", "--quiet", revision, "--"]):
            if subprocess.run(["git", *args, *files.values()], cwd=ROOT, capture_output=True,
                              timeout=30, check=False).returncode:
                revision = "snapshot"
                break
    if revision == "snapshot":
        revision += "-" + digest(pins).split(":")[1]
    pins["commit"] = tl.blake3_bytes(revision.encode())
    return programs, pins, revision, library


class Evidence:
    def __init__(self, spec):
        self.spec = spec
        programs, pins, revision, library = startup(spec)
        self.programs, self.pins, self.library = programs, pins, library
        self.writer = tl.TestlogWriter(spec.bead, str(ROOT), str(ROOT / spec.files["driver"]), "m1-gateway", pins, revision,
                                       replay_argv=["bash", spec.files["script"]])
        self.registries = tl.TestlogRegistries(ROOT / "registries")
        self.schemas = {verb: decode((ROOT / spec.files[key]).read_bytes())
                        for verb, key in spec.schemas.items()}
        self.execs, self.faults, self.steps = set(), set(), set()
        self.inputs = {k: pins[k] for k in ("registry", "driver", "fixtures")}

    def emit(self, name, expected, observed, ms, execution=None, code=None, extra=None,
             gate=GATE, stage=STAGE):
        require(name not in self.steps, "V-05")
        self.steps.add(name)
        ok = tl.capture_typed_value(expected) == tl.capture_typed_value(observed)
        inputs = dict(self.inputs, **(extra or {}))
        refusal = fault = None
        decision = "accepted" if ok else "indeterminate"
        if execution:
            self.execs.add(name)
            inputs["bin:" + execution["bin"]] = execution["bin_digest"]
        if code:
            key = f"FPLINE-REF-{code:03}"
            refusal = dict(code=key, title=self.registries.refusals[key]["name"])
        if name.startswith("fault."):
            self.faults.add(name)
            cls = name[6:]
            reason = cls.split("_", 1)[1]
            target, control = self.spec.faults[reason]
            require(expected == target and self.library["classes"][cls]["controls"] == [control], "V-10")
            fault = dict(library=self.library["library_digest"], trial=0,
                         control=control if ok else "missed", **{"class": cls})
            decision = "caught" if ok else "missed"
        self.writer.emit(step=name, gate=gate, stage=stage, inputs=inputs,
                         seed=dict(kind="lab", value=self.spec.number), cmp_op="eq",
                         expected=dict(tl.capture_typed_value(expected), src="spec:" + self.spec.bead),
                         observed=tl.capture_typed_value(observed),
                         verdict="PASS" if ok else "FAIL", decision=decision,
                         reason=None if ok else "Design comparison failed at " + name,
                         refusal=refusal, fault=fault, exec_rec=execution, elapsed_ms=ms)
        return ok

    def ingest(self, slot, trace):
        revised = "resubmission" in dict(self.spec.ingest[slot])
        fields = {"snapshot", "ff", "steps"}
        if revised:
            fields.add("resubmission")
        require(set(trace) == fields and len(trace["steps"]) == len(self.spec.ingest[slot]), "V-05")
        facts = trace["ff"]
        count = {"s01": 8, "s02": 15, "s03": 4}[slot] + (4 if revised else 0)
        require(len(facts) == count and facts == sorted(set(facts))
                and all(re.fullmatch("[0-9a-f]{64}", d) for d in [trace["snapshot"], *facts]), "V-06")
        self.inputs = {slot: self.pins[slot], "snapshot": "blake3:" + trace["snapshot"],
                       "driver": self.pins["driver"], "registry": self.pins["registry"],
                       **{f"ff_{i:03}": "blake3:" + d for i, d in enumerate(facts)}}
        if revised:
            new = trace["resubmission"]
            require(set(new) == {"snapshot", "anchor"} and new["anchor"].startswith("anc_")
                    and re.fullmatch("[0-9a-f]{64}", new["snapshot"])
                    and trace["snapshot"] != new["snapshot"], "V-06")
            self.inputs["resubmission"] = "blake3:" + new["snapshot"]
        if slot in CID:
            self.inputs.update({k: self.pins[k] for k in ("p313", "tariff")})
        if "doc_" + slot in self.pins:
            self.inputs["doc_" + slot] = self.pins["doc_" + slot]
        for (name, expected), (got, observed, us) in zip(self.spec.ingest[slot], trace["steps"]):
            require(name == got and type(observed) is int and type(us) is int and us >= 0, "V-05")
            fault = name in self.spec.faults
            step = f"fault.{slot}_{name}" if fault else f"ingest.{slot}.{name}"
            self.emit(step, expected, observed, us / 1000, code=observed if fault else None)

    def run(self, program, args, slot=None, socket="service"):
        env = {k: os.environ[k] for k in ("PATH", "LD_LIBRARY_PATH", "DYLD_FALLBACK_LIBRARY_PATH", "TMPDIR")
               if k in os.environ}
        env.update(CLEAN)
        if slot:
            work = Path(os.environ[self.spec.prefix + "DIR"]) / slot
            env.update(FPLINE_SOCKET=str(work / socket),
                       FPLINE_CREDENTIAL_FILE=str(work / "auth"))
        start = time.monotonic_ns()
        p = subprocess.run([self.programs[program], *args], cwd=ROOT, env=env,
                           check=False, capture_output=True, timeout=45)
        ms = (time.monotonic_ns() - start) / 1e6
        env_obj = None
        if slot:
            require(len(p.stdout.splitlines()) == 1 and not p.stderr, "V-11")
            env_obj = decode(p.stdout)
        # The public argument list omits real issuer identifiers. Bind the
        # actual argument tokens separately. Never put a session in argv.
        redacted = ["$" + slot if arg in CID.values() else arg for arg in args]
        rc = p.returncode
        run = dict(bin=program, bin_digest=self.pins["bin:" + program], argv=[program, *redacted],
                   env=CLEAN, exit=rc if rc >= 0 else None, signal=-rc if rc < 0 else None,
                   outcome="envelope" if env_obj else ("exit_no_envelope" if rc >= 0 else "signal"),
                   envelope_digest=digest(env_obj) if env_obj else None,
                   envelope_event=env_obj["event"] if env_obj else None,
                   anchor_before=None, anchor_after=None, certs=[])
        return p, env_obj, run, ms

    def cli(self, slot, step, args, fault=None):
        argv = ["--json", "firm", *args]
        socket = {"narrow": "narrow", "revoked": "revoke"}.get(fault, "withheld" if step == "withheld" else "service")
        p, envelope, run, ms = self.run("fpline", argv, slot, socket)
        require(envelope["v"] == 1 and envelope["mode"] == "shadow"
                and envelope["verb"] == "firm." + ".".join(args[:2]))
        data = envelope["data"]
        require(type(data) is dict and data.get("untrusted") == [])
        if envelope["event"] == "result":
            shape = self.schemas[envelope["verb"]]
            require(shape["$id"] == "urn:fpline:" + envelope["verb"] + ":output:1")
            require(set(shape["required"]) <= set(data) <= set(shape["properties"])
                    and shape["properties"]["untrusted"]["maxItems"] == 0)
        data = {k: v for k, v in data.items() if k != "untrusted"}
        code = 0
        if envelope["event"] == "refusal":
            ref = envelope["refusal"]
            require(not data and ref["title"] == self.registries.refusals[ref["code"]]["name"], "V-09")
            code = int(ref["code"].removeprefix("FPLINE-REF-"))
            require(p.returncode == self.registries.refusals[ref["code"]]["exit"])
            found = shown(p.stdout)
            require(not found, f"V-14 the {slot} {fault} refusal shows {found}")
        else:
            require(envelope["event"] == "result" and envelope["refusal"] is None and p.returncode == 0)
        name = f"fault.{slot}_{fault}" if fault else f"exec.{slot}.{step}"
        expected = self.spec.faults[fault][0] if fault else 0
        require(self.emit(name, expected, code, ms, run, code, {"argv_digest": digest(["fpline", *argv])}))
        return data, envelope["anchor"]

    def finish(self, path):
        stage = Path(tempfile.mkdtemp(prefix=f".bd{self.spec.number}-", dir=path.parent)) / "pilot.ndjson"
        report = self.writer.finish_and_write(str(stage))
        disk = stage.read_bytes()
        raw, trace = tl.validate_log_bytes(disk, expected_bead=self.spec.bead, expected_bin_digests=self.writer.required_bins,
                                         log_path=stage, fault_library=self.library, registries=self.registries,
                                         canaries=self.spec.canaries, require_exec_steps=frozenset(self.execs),
                                         require_fault_steps=frozenset(self.faults))
        require(raw == report["log_digest"] and trace == report["trace_digest"], "V-06")
        if report["verdict"] != "PASS":
            os.link(tl.crash_pack_path(stage, self.writer.run_id), tl.crash_pack_path(path, self.writer.run_id))
        else:
            require((len(self.execs), len(self.steps), len(self.faults)) == self.spec.counts, "V-05")
            require(self.faults == {"fault." + k for k in self.library["classes"]}, "V-10")
        os.link(stage, path)
        print(tl.canonical_json(dict(report, log_path=str(path), eligible=False)))
        return 0 if report["verdict"] == "PASS" else 8


def run_pilot(spec, exercise, before=None):
    path = Path(os.environ["FPLINE_TESTLOG_OUT"]).absolute()
    require(not os.path.lexists(path), "V-02")
    path.parent.mkdir(parents=True, exist_ok=True)
    log = Evidence(spec)
    p, _, run, ms = log.run("fplined", ["--help"])
    if not log.emit("exec.help", True, p.returncode == 0 and b"--firm-replay" in p.stderr and bool(log.library), ms, run):
        return log.finish(path)
    if before:
        before(log)
    reads = spec.read("READS")
    require(set(reads) == set(spec.ingest), "V-05")
    for slot in spec.ingest:
        log.ingest(slot, reads[slot]["trace"])
        if slot in CID:
            exercise(log, slot, reads[slot])
    return log.finish(path)


def main(spec, exercise, before=None):
    try:
        sys.exit(run_pilot(spec, exercise, before))
    except (ArithmeticError, AssertionError, IndexError, KeyError, OSError, ValueError, TypeError,
            subprocess.SubprocessError) as e:
        match = re.search(r"\bV-\d\d\b", str(e))
        # Other exceptions can quote what they were given, so only their place is printed.
        print("log_invalid:" + (str(e) if isinstance(e, Broken) else match[0] if match else "V-02"), file=sys.stderr)
        at = [f for f in traceback.extract_tb(e.__traceback__) if f.name != "require"][-1]
        print(f"{type(e).__name__} at {Path(at.filename).name}:{at.lineno}, in {at.name}", file=sys.stderr)
        sys.exit(8)
