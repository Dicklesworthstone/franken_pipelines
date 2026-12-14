"""BD-024 process interruption and read-only replay against a fresh OS-backed CAS."""
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BIN = "fpline-object-test"
VECTORS = ROOT / "golden/fmt-cas-1/vectors.json"
FIXTURES = ROOT / "fixtures/cas"
PARTS = ("reserve", "chunk", "root", "commit")
STEPS = ("written", "verified", "flushed", "published", "directory_flushed")
FAULTS = [f"{part}.{step}" for part in PARTS for step in STEPS]


def expected_replay(vector, trial):
    # A crash after the atomic name installation can expose a complete object
    # even though the publisher has not yet acknowledged directory durability.
    def installed(part):
        return trial >= FAULTS.index(f"{part}.published")

    result = {"live": str(int(installed("reserve") and not installed("commit"))),
              "committed": str(int(installed("commit")))}
    if installed("chunk"):
        result.update(chunk=vector["chunks"][0], sha256=vector["sha256"])
    if installed("root"):
        result["root"] = vector["root"]
    return result


def expected_collection(vectors):
    retained = [vectors[k] for k in ("retained-old-anchor", "raw-filing.bin")]
    roots = sorted(v["root"] for v in retained)
    chunks = sorted(v["chunks"][0] for v in retained)
    staged = vectors["staged-incomplete-root"]["chunks"][0]
    orphan = b"BD-024 unreachable"
    chunk = tl.blake3_hex(orphan)
    root = tl.blake3_hex(b"fpline.cas.v1.leaf\0" + struct.pack("<II", 0, len(orphan)) + bytes.fromhex(chunk))
    result = {}
    for stage in ("live", "aborted", "replay"):
        kept = sorted(chunks + [staged]) if stage == "live" else chunks
        wire = b"fpline.cas.reachability.v1\0"
        for group in (roots, kept):
            wire += struct.pack("<Q", len(group)) + bytes.fromhex("".join(group))
        result[f"{stage}.roots"] = ",".join(roots)
        result[f"{stage}.chunks"] = ",".join(kept)
        result[f"{stage}.collected_roots"] = root if stage == "live" else ""
        result[f"{stage}.collected_chunks"] = {"live": chunk, "aborted": staged, "replay": ""}[stage]
        result[f"{stage}.digest"] = tl.blake3_hex(wire)
    return result


def main(binary, log):
    log.parent.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="fpline-bd024-", dir=log.parent)).resolve()
    vectors = json.loads(VECTORS.read_bytes())
    raw = vectors["raw-filing.bin"]
    pins = {"bin:" + BIN: tl.blake3_file(str(binary)), "fixtures": tl.blake3_file(str(VECTORS)),
            "registry": tl.blake3_file(str(ROOT / "registries/obligations.toml")),
            "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
            "mutation_library": tl.blake3_bytes(tl.canonical_json(FAULTS).encode())}
    for name in ("raw-filing.bin", "raw-filing.bin.sha256", "staged-incomplete-root", "retained-old-anchor"):
        pins[name] = tl.blake3_file(str(FIXTURES / name))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    script = ROOT / "tests/e2e/bd-024-cas-root-last.sh"
    writer = tl.TestlogWriter("BD-024", str(ROOT), str(script), binary.parent.parent.name, pins, label,
                              replay_argv=["bash", str(script)])

    def check(step, op, case, expected, *, trial=None, exit_code=0):
        env = {"FPLINE_CAS_OPERATION": op, "FPLINE_CAS_CASE_DIR": case}
        os.environ.update(env)
        record, elapsed = None, 0
        observed = {}
        try:
            proc, record, elapsed = tl.run_binary(BIN, str(binary), pins["bin:" + BIN],
                ["cas_probe", "--exact", "--ignored", "--nocapture"], str(work), timeout_s=180)
            record["env"] = dict(sorted((record["env"] | env).items()))
            observed["exit"] = proc.returncode
            for line in proc.stdout.splitlines():
                if line.startswith("BD024\t"):
                    _, key, value = line.split("\t", 2)
                    if key in observed:
                        raise ValueError("duplicate measurement")
                    observed[key] = value
        except (OSError, ValueError, subprocess.TimeoutExpired) as exc:
            observed["error"] = type(exc).__name__
        finally:
            for key in env:
                os.environ.pop(key, None)
        expected = {"exit": exit_code, **expected}
        good = expected == observed
        fault = None
        decision = "measured"
        if trial is not None:
            fault = {"class": FAULTS[trial], "library": pins["mutation_library"], "trial": trial,
                     "control": op if good else "missed"}
            decision = ("caught" if good else "missed") if op == "inspect" else "measured"
        writer.emit(step=step, seed={"kind": "fixture", "value": case}, inputs=pins,
                    expected=tl.capture_typed_value(expected) | {"src": "spec:BD-024"},
                    observed=tl.capture_typed_value(observed), cmp_op="eq",
                    verdict="PASS" if good else "FAIL", decision=decision,
                    reason=None if good else f"{step} differs from pinned BD-024 expectation",
                    refusal=None, fault=fault, exec_rec=record, elapsed_ms=elapsed)
        return good

    expected = {key: f"{v['bytes']}:{v['levels']}:{v['root']}:{v['sha256']}:" + ",".join(v["chunks"])
                for key, v in vectors.items()}
    source = (FIXTURES / "raw-filing.bin").read_bytes()
    if hashlib.sha256(source).hexdigest() != raw["sha256"] or (
        FIXTURES / "raw-filing.bin.sha256").read_text() != raw["sha256"] + "  raw-filing.bin\n":
        raise ValueError("BD-024 raw fixture SHA-256 mismatch")
    check("golden.merkle", "vectors", "vectors", expected)
    check("raw.acknowledged", "ack", "control", {"root": raw["root"], "sha256": raw["sha256"]})
    check("raw.replayed", "inspect", "control", expected_replay(raw, len(FAULTS)))
    for trial, point in enumerate(FAULTS):
        interrupted = check("inject." + point, point, point, {"interrupted": point}, trial=trial, exit_code=86)
        if interrupted:
            check("replay." + point, "inspect", point, expected_replay(raw, trial), trial=trial)
    check("gc.mixed_reference_replay", "gc", "mixed", expected_collection(vectors))
    summary = writer.finish_and_write(str(log))
    print(tl.canonical_json(summary))
    return int(summary["verdict"] != "PASS")


if __name__ == "__main__":
    raise SystemExit(main(Path(sys.argv[1]), Path(sys.argv[2])))
