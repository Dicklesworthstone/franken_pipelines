"""BD-326 checked loopback origin. Both datasets are synthetic [DESIGN]."""
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from threading import Thread
import time

import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BEAD = "BD-326"
GATE = "GATE-CAP-01"
STAGE = GATE + "/M4/posted-index"
PROBE = "e2e_bd_326"
FILES = {
    "stack_lock": "franken-stack.lock",
    "script": "tests/e2e/bd326_ebb_ioc_harvest.sh",
    "driver": "tests/e2e/bd326_ebb_ioc_harvest.py",
    "format": "tests/e2e/testlog_v1.py",
    "registry": "registries/refusals.toml",
    "gates": "registries/gates.toml",
    "patterns": "registries/injection_patterns.toml",
    "tariff": "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml",
    "s01": "fixtures/wp15/gtn_ioc_design.raw",
    "s02": "fixtures/wp15/nng_c000060_20261001.raw",
    "expected01": "fixtures/wp15/gtn_ioc_design.expected.ndjson",
    "expected02": "fixtures/wp15/nng_c000060_20261001.expected.ndjson",
    "common": "crates/fpline-harvest/tests/ebb_ioc/common.rs",
    "catalog": "crates/fpline-harvest/tests/source_common/mod.rs",
    "test": "crates/fpline-service/tests/e2e_bd_326.rs",
    "authority": "crates/fpline-service/tests/ebb_ioc/proof.rs",
    "wire": "crates/fpline-service/tests/ebb_ioc/wire.rs",
    "evidence": "crates/fpline-service/tests/ebb_ioc/evidence.rs",
    "text": "crates/fpline-claim/src/untrusted_text.rs",
    "matcher": "crates/fpline-claim/src/untrusted_text/matcher.rs",
    "matches": "crates/fpline-claim/src/untrusted_text/patterns.rs",
    "harvest": "crates/fpline-harvest/src/ebb_ioc.rs",
    "service": "crates/fpline-service/src/ebb_ioc.rs",
    "identity": "crates/fpline-service/src/ebb_ioc/identity.rs",
    "rows": "crates/fpline-harvest/src/ebb_ioc/rows.rs",
    "layout": "crates/fpline-harvest/src/ebb_ioc/layout.rs",
    "reported": "crates/fpline-harvest/src/ebb_ioc/reported.rs",
    "route": "crates/fpline-harvest/src/ebb_ioc/route.rs",
    "plan": "crates/fpline-harvest/src/plan.rs",
    "response": "crates/fpline-harvest/src/response.rs",
    "harvest_ioc": "crates/fpline-service/src/harvest_ioc.rs",
    "harvest_store": "crates/fpline-service/src/harvest_store.rs",
    "harvest_transport": "crates/fpline-service/src/harvest_transport.rs",
    "parent": "tests/e2e/cargo_parent.py"
}
CANARIES = frozenset({"west.invalid", "north.invalid", "Basin, One", "Example One", "C000516", "C000060"})
REQUESTS = ["wall", "login", "script", "drift", "s01", "s02", "s02", "s01",
            "redirect", "s01", "limited", "s01"]
FAULTS = {
    "unknown": (340, "terms"), "prohibited": (340, "terms"), "robots": (341, "robots"),
    "archive": (340, "route"), "key": (342, "keyless"), "grant": (344, "grant"),
    "cease": (347, "cease"), "wall": (342, "access"), "login": (342, "access"),
    "script": (340, "posted"), "drift": (242, "schema"), "lookahead": (208, "vintage"),
    "substitution": (344, "tariff_bytes"), "filer": (242, "filer"), "scope": (242, "association"),
    "link_future": (208, "association_cut"), "stale": (241, "coverage"),
    "replay_rights": (344, "replay"), "redirect": (344, "redirect"), "retry": (344, "retry"),
    "preflight": (344, "preflight"), "manual": (344, "manual"), "rollback": (344, "durable_epoch"),
    "inflight": (344, "response"), "cooldown": (345, "governor"), "wrong_manual": (344, "content"),
}


def require(condition, code="V-18"):
    if not condition:
        raise AssertionError(code)


def unique(pairs):
    obj = dict(pairs)
    require(len(pairs) == len(obj), "V-02")
    return obj


def fixture(host):
    return (ROOT / FILES[host]).read_bytes()


def cases():
    """Independent expected values. Never use an observed field to set a limit."""
    hashes = {h: sha256(fixture(h)).hexdigest() for h in ("s01", "s02")}

    def case(step, host="s01", calls=0, rows=0):
        code = FAULTS[step[6:]][0] if step.startswith("fault.") else 0
        raw = hashes[host] if rows or step == "manual.register" else "none"
        return step, dict(code=code, host_id=host, calls=calls, row_count=rows, raw_object_sha256=raw)

    for name in ("unknown", "prohibited", "robots", "archive", "key", "grant", "cease"):
        yield case("fault." + name)
    for name in ("wall", "login", "script", "drift"):
        yield case("plan." + name)
        yield case("fault." + name, calls=1)
    for name in ("a1", "a2", "b2", "b1"):
        host, rows = ("s02", 11) if name.endswith("2") else ("s01", 4)
        yield case("plan." + name, host)
        yield case("parse." + name, host, calls=1, rows=rows)
        yield case("offline." + name, host, rows=rows)
        if name == "a1":
            for fault in ("lookahead", "substitution", "filer", "scope", "link_future", "stale"):
                yield case("fault." + fault)
            yield case("offline.stale", rows=4)
            yield case("fault.replay_rights")
    yield case("plan.redirect")
    yield case("observe.redirect", calls=1)
    for name in ("redirect", "retry", "preflight", "manual", "rollback"):
        yield case("fault." + name)
    yield case("plan.inflight")
    yield case("fault.inflight", calls=1)
    yield case("plan.retry")
    yield case("observe.limit", calls=1)
    yield case("fault.cooldown")
    yield case("plan.resumed")
    yield case("parse.resumed", calls=1, rows=4)
    yield case("fault.wrong_manual")
    yield case("manual.register")
    yield case("offline.manual", rows=4)


def programs():
    if os.getenv("FPLINED_BIN") == "/usr/bin/false" and not os.getenv("FPLINE_BD326_PROBE"):
        return {"fplined": "/usr/bin/false"}, True
    parent = cargo_parent.executable()
    profile = cargo_parent.profile_dir(parent)
    require(profile, "V-12")
    daemon = profile / "fplined"
    require(parent == Path(os.environ["FPLINE_BD326_PROBE"]).absolute()
            and parent.name.startswith(PROBE + "-")
            and daemon == daemon.resolve(strict=True) and daemon.is_file() and os.access(daemon, os.X_OK)
            and daemon == Path(os.environ["FPLINED_BIN"]).absolute(), "V-12")
    return {"fplined": str(daemon), PROBE: str(parent)}, False


def inputs(bins, smoke):
    pins = {name: tl.blake3_file(str(ROOT / path)) for name, path in FILES.items()}
    fixtures = "\n".join(pins[k] for k in ("s01", "s02", "expected01", "expected02", "tariff"))
    pins["fixtures"] = tl.blake3_bytes(fixtures.encode())
    pins.update({"bin:" + name: tl.blake3_file(path) for name, path in bins.items()})
    lib = None
    if not smoke:
        lib = json.loads(os.environ["FPLINE_BD326_TRIALS"], object_pairs_hook=unique)
        require(lib["schema"] == "fpline.fault_library_v10/1"
                and lib["library_name"] == "bd326-ioc-v1"
                and set(lib["classes"]) == set(FAULTS), "V-10")
        for key, (_, control) in FAULTS.items():
            entry = lib["classes"][key]
            require(entry["kind"] == "deterministic" and entry["owner_bead"] == BEAD
                    and entry["trials"] == 1 and entry["controls"] == [control], "V-10")
        pins["mutation_library"] = lib["library_digest"]
        pins["mutation_cas"] = "blake3:" + os.environ["FPLINE_BD326_CAS"]
    revision, _ = tl.commit_digest(str(ROOT), list(pins.values()))
    if revision != "snapshot":
        for args in (["ls-files", "--error-unmatch", "--"], ["diff", "--quiet", revision, "--"]):
            if subprocess.run(["git", *args, *FILES.values()], cwd=ROOT, capture_output=True,
                              check=False, timeout=30).returncode:
                revision = "snapshot"
                break
    if revision == "snapshot":
        revision += "-" + tl.blake3_hex(tl.canonical_json(pins).encode())
    pins["commit"] = tl.blake3_bytes(revision.encode())
    return pins, revision, lib


class Origin(BaseHTTPRequestHandler):
    """No redirects are followed. A second connection counts as a new call."""

    def log_message(self, *args):
        # Paths, IP addresses and headers never enter a public transcript.
        return

    def do_GET(self):
        route = self.path.removeprefix("/")
        if (self.headers.get_all("User-Agent") != ["fpline-source"]
                or self.headers.get_all("Accept-Encoding") != ["identity"]
                or self.headers.get("Authorization") or self.headers.get("Cookie")
                or self.client_address[0] != "127.0.0.1"):
            route = "invalid"
        self.server.seen.append(route)
        code, content, body = 200, "text/plain", b""
        headers = {}
        if route == "wall":
            code = 403
        elif route == "login":
            code, headers = 302, {"Location": "/login"}
        elif route == "script":
            content, body = "text/html", b"<html><script>loadIndex()</script></html>"
        elif route == "drift":
            content, body = "text/csv", fixture("s01").replace(b"MDQ Unit", b"Unit Changed", 1)
        elif route == "redirect":
            code, headers = 302, {"Location": "/posted/2026-current/IndexOfCustomers"}
        elif route == "limited":
            code, headers = 429, {"Retry-After": "30"}
        elif route in ("s01", "s02"):
            content = "text/csv" if route == "s01" else "text/tab-separated-values"
            body = fixture(route)
        else:
            code = 404
        self.send_response_only(code)
        self.send_header("Content-Type", content)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        for k, v in headers.items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)


def verify_cases(rows, pins):
    """Enforce the admitted witness, including its actual values, after rereading."""
    expected = list(cases())
    require(len(rows) == len(expected), "V-05")
    cards = {}
    for (step, value), row in zip(expected, rows):
        require(row["step"] == step and row["cmp"] == "eq" and row["verdict"] == "PASS"
                and row["gate"] == GATE and row["stage"] == STAGE
                and row["seed"] == dict(kind="lab", value="326"), "V-13")
        typed = tl.capture_typed_value(value)
        require(row["expected"] == dict(typed, src="spec:" + BEAD)
                and row["observed"] == typed, "V-13")
        host = value["host_id"]
        card = row["inputs"]["source_card_digest"]
        require(row["inputs"][host] == pins[host] and re.fullmatch("blake3:[0-9a-f]{64}", card), "V-06")
        # Three initial denials alter the source schema itself. The remaining
        # policy changes do not alter their source card.
        key = step if step in ("fault.unknown", "fault.prohibited", "fault.robots") else host
        require(cards.setdefault(key, card) == card, "V-06")
        if value["code"]:
            name = step[6:]
            require(row["decision"] == "caught"
                    and row["refusal"]["code"] == f"FPLINE-REF-{value['code']}"
                    and row["fault"] == {"class": name, "trial": 0, "control": FAULTS[name][1],
                                         "library": pins["mutation_library"]}, "V-10")
        else:
            require(row["decision"] == "accepted" and row["refusal"] is None
                    and row["fault"] is None, "V-09")
    require(len(set(cards.values())) == 5, "V-06")


class Evidence:
    def __init__(self, pins, revision, library):
        self.pins = pins
        self.library = library
        self.registries = tl.TestlogRegistries(ROOT / "registries")
        self.writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, "m1-gateway", pins, revision,
                                       replay_argv=["bash", FILES["script"]])
        self.executions = set()
        self.faults = set()

    def emit(self, step, expected, observed, elapsed, *, execution=None, card=None):
        equal = tl.canonical_json(expected) == tl.canonical_json(observed)
        inputs = {k: self.pins[k] for k in ("registry", "driver", "patterns", "wire")}
        fault = refusal = None
        if execution:
            self.executions.add(step)
            inputs["bin:" + execution["bin"]] = execution["bin_digest"]
        else:
            host = expected["host_id"]
            inputs[host] = self.pins[host]
            inputs["source_card_digest"] = "blake3:" + card
        decision = "accepted" if equal else "indeterminate"
        if step.startswith("fault."):
            name = step[6:]
            self.faults.add(step)
            key = f"FPLINE-REF-{observed['code']:03}"
            if observed["code"]:
                refusal = dict(code=key, title=self.registries.refusals[key]["name"])
            fault = dict(library=self.library["library_digest"], trial=0,
                         control=FAULTS[name][1] if equal else "missed", **{"class": name})
            decision = "caught" if equal else "missed"
        self.writer.emit(step=step, inputs=inputs, gate=GATE, stage=STAGE,
                         seed=dict(kind="lab", value="326"),
                         expected=dict(tl.capture_typed_value(expected), src="spec:" + BEAD),
                         observed=tl.capture_typed_value(observed), cmp_op="eq",
                         verdict="PASS" if equal else "FAIL", decision=decision,
                         reason=None if equal else "Index comparison failed at " + step,
                         refusal=refusal, fault=fault, exec_rec=execution, elapsed_ms=elapsed)
        return equal

    def finish(self, path):
        stage = Path(tempfile.mkdtemp(prefix=".bd326-", dir=path.parent)) / "posted.ndjson"
        report = self.writer.finish_and_write(str(stage))
        disk = stage.read_bytes()
        raw, trace = tl.validate_log_bytes(
            disk, expected_bead=BEAD, expected_bin_digests=self.writer.required_bins,
            log_path=stage, fault_library=self.library, registries=self.registries, canaries=CANARIES,
            require_exec_steps=frozenset(self.executions), require_fault_steps=frozenset(self.faults))
        require(raw == report["log_digest"] and trace == report["trace_digest"])
        if report["verdict"] == "FAIL":
            os.link(tl.crash_pack_path(stage, self.writer.run_id), tl.crash_pack_path(path, self.writer.run_id))
        else:
            require(self.executions == {"exec.help", "exec.probe"}
                    and self.faults == {"fault." + name for name in FAULTS}
                    and report["steps_total"] == len(list(cases())) + 2)
            records = [json.loads(line, object_pairs_hook=unique) for line in disk.splitlines()]
            for row, name, step in zip(records[1:3], ("fplined", PROBE), ("exec.help", "exec.probe")):
                require(row["step"] == step and row["exec"]["bin"] == name
                        and row["exec"]["exit"] == 0 and row["observed"] == {"t": "bool", "v": True}
                        and row["expected"] == dict(row["observed"], src="spec:" + BEAD), "V-12")
            verify_cases(records[3:-1], self.pins)
        os.link(stage, path)
        print(tl.canonical_json(dict(report, eligible=False, log_path=str(path))))
        return 0 if report["verdict"] == "PASS" else 8


def execute(name, bins, args, pins, port=None):
    # Keep the dynamic linker and scratch directory from the cargo worker.
    # No credentials or remote endpoints are supplied to the test child.
    env = {key: os.environ[key] for key in ("PATH", "TMPDIR", "BIG_SCRATCH", "LD_LIBRARY_PATH",
                                            "DYLD_FALLBACK_LIBRARY_PATH") if key in os.environ}
    env.update(LANG="C", TZ="UTC")
    if port:
        env["BD326_PORT"] = str(port)
    start = time.monotonic_ns()
    proc = subprocess.run([bins[name], *args], env=env, cwd=ROOT, capture_output=True,
                          timeout=240, check=False)
    elapsed = (time.monotonic_ns() - start) / 1e6
    status = proc.returncode
    execution = dict(bin=name, bin_digest=pins["bin:" + name], argv=[name, *args],
                     env=dict(LANG="C", TZ="UTC"), exit=status if status >= 0 else None,
                     signal=-status if status < 0 else None,
                     outcome="exit_no_envelope" if status >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None,
                     anchor_after=None, certs=[])
    return proc, execution, elapsed


def witness(data):
    rows = []
    for line in data.splitlines():
        _, marker, payload = line.partition(b"BD326 ")
        if not marker:
            continue
        row = json.loads(payload, object_pairs_hook=unique)
        require(set(row) == {"step", "host_id", "code", "calls", "row_count", "elapsed_us",
                             "source_card_digest", "raw_object_sha256"})
        require(re.fullmatch("[0-9a-f]{64}", row["source_card_digest"])
                and re.fullmatch("none|[0-9a-f]{64}", row["raw_object_sha256"])
                and row["host_id"] in ("s01", "s02"))
        for field in ("code", "calls", "row_count", "elapsed_us"):
            require(type(row[field]) is int and 0 <= row[field] < 2**64)
        rows.append(row)
    return rows


def main():
    path = Path(os.environ["FPLINE_TESTLOG_OUT"]).absolute()
    require(not os.path.lexists(path), "V-02")
    path.parent.mkdir(parents=True, exist_ok=True)
    bins, smoke = programs()
    log = Evidence(*inputs(bins, smoke))
    proc, record, elapsed = execute("fplined", bins, ["--help"], log.pins)
    ok = proc.returncode == 0 and b"harvester" in proc.stderr and not smoke
    if not log.emit("exec.help", True, ok, elapsed, execution=record):
        return log.finish(path)

    with HTTPServer(("127.0.0.1", 0), Origin) as server:
        server.seen = []
        thread = Thread(target=server.serve_forever, args=(0.05,), daemon=True)
        thread.start()
        try:
            args = ["--ignored", "--exact", "bd326_wire", "--nocapture", "--test-threads=1", "--quiet"]
            proc, record, elapsed = execute(PROBE, bins, args, log.pins, server.server_port)
        finally:
            server.shutdown()
            thread.join()
    rows = witness(proc.stdout)
    spec = list(cases())
    ok = (proc.returncode == 0 and server.seen == REQUESTS
          and [row["step"] for row in rows] == [step for step, _ in spec]
          and sum(row["calls"] for row in rows) == len(REQUESTS))
    log.emit("exec.probe", True, ok, elapsed, execution=record)
    for (step, expected), row in zip(spec, rows):
        if row.pop("step") != step:
            break
        us = row.pop("elapsed_us")
        card = row.pop("source_card_digest")
        log.emit(step, expected, row, us / 1000, card=card)
    return log.finish(path)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ArithmeticError, AssertionError, IndexError, KeyError, OSError, ValueError, TypeError,
            subprocess.SubprocessError) as exc:
        code = re.search(r"\bV-\d\d\b", str(exc))
        print("log_invalid:" + (code[0] if code else "V-02"), file=sys.stderr)
        sys.exit(8)
