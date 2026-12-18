"""BD-1007. Independent synthetic Trench cuts and exact split/merge oracle."""
from copy import deepcopy
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time
import testlog_v1 as tl

ROOT = Path.cwd()
WORLD = "sim.w7kq2ma.3e81c0d9"
DIM = dict(world=WORLD, book="BOOK1", unit="Dth", basis="dry1")
ZONE = b"America/Chicago"
TZ_FILE = "c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05"
TZ = tl.blake3_hex(b"fpline.time.tzsnapshot/1\0" + struct.pack("<I", 5) + b"2026c"
                   + struct.pack("<II", 1, len(ZONE)) + ZONE + bytes.fromhex(TZ_FILE))


def check(ok, what):
    if not ok:
        raise ValueError(what)


def h(s):
    return tl.blake3_hex(s.encode())


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def frame(kind, version, body):
    # Independent little-endian FPLN and reflected Castagnoli checksum.
    crc = 0xffffffff
    for byte in body:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82f63b78 if crc & 1 else 0)
    return (b"FPLN" + struct.pack("<HHI", kind, version, len(body))
            + body + struct.pack("<I", crc ^ 0xffffffff))


def measurement(point, n, units):
    def block(data):
        return struct.pack("<I", len(data)) + data
    qty = frame(1, 1, (100 * units).to_bytes(16, "little", signed=True) + b"\2\2\2"
                + b"\3\0Dth\4\0dry1\0")
    fields = b"".join(block(s.encode()) for s in [f"clm_{point}_{n}", point, "2026-03-07"])
    predecessor = b"\0" if n == 1 else b"\1" + struct.pack("<I", n - 2)
    reason = b"\0" if n == 1 else b"\1" + block(b"revised")
    body = (fields + struct.pack("<I", n - 1) + predecessor + block(qty) + b"\0"
            + bytes.fromhex(h(f"root{point}{n}")) + reason)
    return tl.blake3_hex(frame(0xA201, 2, body))


def anchor(n):
    # FMT-ANCHOR-1 in ContextId order, independently of the service.
    body = (f"fpline.anchor/1\nid=anc_{n:016x}\ncommit_head={h(f'head{n}')}\nreg_epoch=1\n"
            f"schema_epoch=1\npolicy_epoch=1\ntz={TZ}\nstack_lock={h('synthetic-stack')}\n"
            f"code_rev=BD-1007\nrecord_time={1773000000 + 86400 * n}:0\n")
    for context in ("CELL-POST", "CELL-MEAS"):
        body += f"ctx:{context}={n}:{h(context + str(n))}\n"
    return h(body)


def revision(n, predecessor):
    # Separate meter and invoice control totals. The 10 Dth original becomes
    # 8 Dth after a later correction. Each agreement uses both measurements.
    supply, demand, matrix = (([6, 4], [5, 5], [[4, 2], [1, 3]]) if n == 1
                              else ([5, 3], [4, 4], [[3, 2], [1, 2]]))
    check([sum(r) for r in matrix] == supply and [sum(c) for c in zip(*matrix)] == demand, "balance")
    scope = dict(DIM, fork="fork1", action="compressor", arm="intervention", asset="C1", boundary="north",
                 day="2026-03-07", start="1772895600", end="1772978400", zone=ZONE.decode(),
                 calendar="CAL-NAESB-CCT", tz=TZ)
    sources, destinations, links, paths = [], [], [], []
    for i, meter in enumerate("MN"):
        origin = "observed" if not i else ("estimated" if n == 1 else "derived")
        sources.append(dict(DIM, id=meter, recorded=str(n), revision=str(n), dth=str(supply[i]),
                            content=measurement(meter, n, supply[i]), cas=h(f"root{meter}{n}"), origin=origin,
                            uncertainty="meter" if not i else "interval"))
        for j, dest in enumerate("AB"):
            amount = str(matrix[i][j])
            links.append(dict(basis="dry1", dth=amount, **{"from": meter, "to": dest}))
            partial = n == 2 and dest == "B"
            paths.append([meter, origin, measurement(meter, n, supply[i]), dest, "firm" + dest, "fuel" + dest, amount,
                          h(f"paper{dest}{n}"), h(f"out{dest}{n}"),
                          "absent" if partial else h(f"post{dest}{n}"),
                          "absent" if partial else h(f"cert{dest}{n}"),
                          "entry/pending" if partial else "complete"])
    for j, dest in enumerate("AB"):
        pending = n == 2 and dest == "B"
        destinations.append(dict(DIM, id=dest, recorded=str(n), agreement="firm" + dest, tracker="fuel" + dest,
                                 dth=str(demand[j]), effective="2026-03-07", until="2026-03-08",
                                 clause=h("term" + dest), price=h("index"), approval=h("approval" + dest),
                                 workpaper=h(f"paper{dest}{n}"), outbox=h(f"out{dest}{n}"),
                                 entry=None if pending else h(f"post{dest}{n}"),
                                 certificate=None if pending else h(f"cert{dest}{n}"),
                                 missing=dict(at="entry", reason="pending") if pending else None))
    packet = dict(schema="fpline.decision-evidence/1", scope=scope, anchor=anchor(n), predecessor=predecessor,
                  sources=sources, destinations=destinations, links=links)
    answer = dict(digest=tl.blake3_hex(encode(packet)), anchor=anchor(n), previous=predecessor or "start",
                  restricted=True, ceiling="Uncalibrated", forward=paths, backward=sorted(paths, key=lambda p: (p[3], p[0])))
    return packet, answer


def cases():
    first, a = revision(1, None)
    second, b = revision(2, a["digest"])
    pins = [a["digest"], b["digest"]]
    full = dict(packets=[first, second], pins=pins)
    yield "original", dict(packets=[first], pins=pins[:1]), [a], "source"
    yield "corrected", full, [a, b], "predecessor"
    shuffled = deepcopy(full)
    for packet in shuffled["packets"]:
        for key in ("sources", "links", "destinations"):
            packet[key].reverse()
    yield "permutation", shuffled, [a, b], "order"
    changes = [
        ("world", "sources", 0, "world", "sim.w7kq2ma.4e81c0d9", "world"),
        ("book", "destinations", 1, "book", "BOOK2", "book"),
        ("unit", "sources", 0, "unit", "Mcf", "basis"),
        ("basis", "links", 0, "basis", "wet", "basis"),
        ("cycle", "links", 0, "to", "M", "cycle"),
        ("orphan", "links", 0, "from", "X", "source"),
        ("absent", "links", 0, "to", "Z", "destination"),
        ("duplicate", "links", 0, "to", "B", "duplicate"),
        ("future", "sources", 0, "recorded", "3", "future"),
        ("later_bill", "destinations", 1, "recorded", "3", "future"),
        ("stale", "sources", 0, "revision", "1", "stale"),
        ("denied", "sources", 1, "content", h("unknown"), "unapproved"),
        ("alias", "sources", 1, "content", measurement("M", 2, 5), "repeated_source"),
        ("cas", "sources", 1, "cas", measurement("N", 2, 3), "cas"),
        ("swap_root", "sources", 1, "cas", h("rootM2"), "cas"),
        ("quantity", "sources", 1, "dth", "7", "measurement"),
        ("promotion", "sources", 1, "origin", "observed", "origin"),
        ("expired", "destinations", 0, "until", "2026-03-07", "effective"),
        ("not_yet", "destinations", 0, "effective", "2026-03-08", "effective"),
        ("gap", "destinations", 1, "certificate", h("unlinked"), "gap"),
        ("join", "destinations", 0, "dth", "5", "join"),
        ("day", "scope", None, "end", "1772982000", "gas_day"),
        ("fork", "scope", None, "fork", "fork2", "fork"),
        ("arm", "scope", None, "arm", "baseline", "scope"),
        ("overlap", "root", None, "predecessor", None, "overlap"),
        ("predecessor", "root", None, "predecessor", h("orphan"), "predecessor"),
        ("anchor", "root", None, "anchor", anchor(1), "anchor"),
        ("reprice", "destinations", 0, "price", h("edited"), "pin"),
    ]
    for i, link in enumerate(second["links"]):
        changes.append((f"split{i}", "links", i, "dth", str(int(link["dth"]) + 1), "split"))
    for name, kind, index, field, value, failure in changes:
        changed = deepcopy(full)
        target = changed["packets"][1]
        if kind != "root":
            target = target[kind]
        if index is not None:
            target = target[index]
        check(target[field] != value, "ineffective edit")
        target[field] = value
        yield name, changed, {"refused": failure}, f"{kind}.{field}"


def reader():
    if "BD1007_PROBE" not in os.environ:
        check(os.environ.get("XTASK_BIN") == "/usr/bin/false", "use the Cargo test")
        return "/usr/bin/false", tl.blake3_file("/usr/bin/false")
    path = Path(f"/proc/{os.getppid()}/exe").resolve(strict=True)
    check(path == Path(os.environ["BD1007_PROBE"]) and path.name.startswith("e2e_bd_1007-")
          and path.parent.name == "deps", "unexpected Cargo parent")
    pin = tl.blake3_file(str(path))
    check(pin == "blake3:" + os.environ["BD1007_PROBE_DIGEST"], "unbound reader")
    return str(path), pin


def refusal(field):
    if not field:
        return None
    if field in ("split", "join", "unallocated"):
        return dict(code="FPLINE-REF-101", title="AllocationIncomplete")
    if field == "world":
        return dict(code="FPLINE-REF-305", title="WorldMismatch")
    if field == "basis":
        return dict(code="FPLINE-REF-180", title="BasisMismatch")
    if field in ("anchor", "future", "stale"):
        return dict(code="FPLINE-REF-561", title="StaleAnchor")
    return dict(code="FPLINE-REF-103", title="SupportMismatch")


probe, digest = reader()
entries = list(cases())
pins = dict(registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
            stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
            fixtures=tl.blake3_file(__file__), script=tl.blake3_file(str(ROOT / "tests/e2e/bd_1007.sh")),
            timezone="blake3:" + TZ)
pins["bin:service"] = digest
label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
log = tl.TestlogWriter("BD-1007", str(ROOT), __file__, "integration", pins, label,
                       replay_argv=["bash", "tests/e2e/bd_1007.sh"])
cmd = [probe, "--ignored", "--exact", "explain_decision", "--nocapture", "--test-threads=1"]
for name, packet, expected, kind in entries:
    raw = encode(packet)
    cut = len(packet["packets"])
    started = time.monotonic_ns()
    run = subprocess.run(cmd, input=raw, capture_output=True, timeout=30, check=False)
    elapsed = (time.monotonic_ns() - started) / 1e6
    marker = b"BD1007_JSON:"
    lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    rc = run.returncode
    actual = json.loads(lines[0]) if rc == 0 and len(lines) == 1 else dict(exit=rc, replies=len(lines))
    denied = refusal(actual.get("refused")) if isinstance(actual, dict) else None
    execution = dict(bin="service", bin_digest=digest, argv=cmd, env={}, exit=rc if rc >= 0 else None,
                     signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
    inputs = dict(pins, packet=tl.blake3_bytes(raw), cutoff="blake3:" + anchor(cut),
                  source="blake3:" + packet["pins"][-1])
    ok = actual == expected and rc == 0
    log.emit(step=name, inputs=inputs, seed=dict(kind="lab", value="0"),
             expected=dict(tl.capture_typed_value(expected), src="spec:BD-1007"),
             observed=tl.capture_typed_value(actual), cmp_op="eq", verdict="PASS" if ok else "FAIL",
             decision="refused" if denied else "accepted" if ok else "none",
             reason=kind, refusal=denied, fault=None, exec_rec=execution, elapsed_ms=elapsed)
out = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
    prefix="bd1007-", dir=os.environ.get("BIG_SCRATCH"))) / "explain.ndjson")
report = log.finish_and_write(out)
print(json.dumps({k: str(v) for k, v in report.items()}))
sys.exit(int(report["verdict"] != "PASS"))
