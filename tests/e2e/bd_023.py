"""BD-023 candidate persistence evidence from the Cargo probe and real daemon restarts."""
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import time

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
EXPECTED = {
    "lost": "0", "reordered": "0", "file_sync": "0", "dir_sync": "1",
    "prefix": "healthy", "committed": "F2(c):recorded_loss",
    "tail.first": "F2(a):torn_tail", "tail.second": "F2(a):torn_tail",
    "staged": "F2(b):possibly_committed", "stale": "561", "repair": "gen-000002.seg",
}
CONTROLS = {
    "lost": "readback", "reordered": "readback", "file_sync": "file_flush",
    "dir_sync": "directory_flush", "committed": "recorded_loss", "tail.first": "quarantine",
    "tail.second": "quarantine", "staged": "stop_publication", "stale": "repair_precondition",
    "restart.short": "published_cut",
}


def digest(path):
    return tl.blake3_file(str(path))


def measurements(output):
    rows, backend, anchors = [], [], []
    for line in output.splitlines():
        if "BD023 " in line:
            step, value, segment, micros = line.split("BD023 ", 1)[1].split()
            rows.append((step, value, "blake3:" + segment, int(micros) / 1000))
        elif line.startswith("BACKEND "):
            backend.append(line.split()[1:])
        elif line.startswith("ANCHOR "):
            anchors.append(line.split()[1])
    if ("test result: ok. 1 passed;" not in output or [r[0] for r in rows] != list(EXPECTED)
            or len(backend) != 1 or len(anchors) != 1):
        raise ValueError("incomplete probe")
    return rows, backend[0], anchors[0]


def expected_backend():
    system = "macos" if sys.platform == "darwin" else sys.platform
    arch = {"arm64": "aarch64", "amd64": "x86_64"}.get(platform.machine().lower(), platform.machine())
    mode = "darwin_f_fullfsync_and_dir_sync" if system == "macos" else "posix_fsync_file_and_dir"
    status = "candidate_only_unsupported"
    canonical = (f"schema=1\nos={system}\narch={arch}\nfilesystem=local-posix-fs\n"
                 f"flush_mode={mode}\nsupport_status={status}\n")
    return ["local-posix-fs", mode, status, tl.blake3_hex(canonical.encode())]


def main(scratch, probe_exit):
    out = Path(os.environ["FPLINE_TESTLOG_OUT"])
    probe = Path(os.environ["FPLINE_BD023_PROBE_BIN"]).resolve(strict=True)
    daemon = Path(os.environ["FPLINED_BIN"]).resolve(strict=True)
    work = scratch / "probe"
    node = work / "node"
    fixtures = ROOT / "crates/fpline-service/tests/e2e_bd_023.rs"
    pins = {"bin:fplined": digest(daemon), "probe": digest(probe),
            "registry": digest(ROOT / "registries/refusals.toml"), "fixtures": digest(fixtures),
            "stack_lock": digest(ROOT / "franken-stack.lock")}
    library = tl.blake3_bytes(Path(__file__).read_bytes() + fixtures.read_bytes())
    label, revision = tl.commit_digest(str(ROOT), [*pins.values(), library])
    inputs = {"mutation_library": library, "commit": revision,
              "host": tl.blake3_bytes(os.fsencode(platform.node())),
              "device": tl.blake3_bytes(str(scratch.stat().st_dev).encode())}
    log = tl.TestlogWriter(
        bead="BD-023", repo_root=str(ROOT), script_path=__file__, build_profile="ledger-candidate",
        start_inputs={**pins, **inputs}, git_label=label,
        replay_argv=["bash", "tests/e2e/bd-023-ledger-persistence.sh"],
    )

    def record(step, expected, actual, ms, execution=None, refusal=None, **extra):
        ok = actual == expected
        control = CONTROLS.get(step)
        log.emit(
            step=step, inputs={**inputs, **extra}, seed={"kind": "fixture", "value": "BD-023"},
            expected={**tl.capture_typed_value(expected), "src": "spec:BD-023"},
            observed=tl.capture_typed_value(actual), cmp_op="eq", verdict="PASS" if ok else "FAIL",
            decision=("caught" if ok else "missed") if control else ("accepted" if ok else "none"),
            reason=None if ok else step + " failed", refusal=refusal, exec_rec=execution,
            fault={"class": step, "library": library, "trial": 0,
                   "control": control if ok else "missed"} if control else None, elapsed_ms=ms,
        )

    def restart():
        args = ["--role", "daemon", "--data-dir", str(node), "--socket", str(scratch / "test.sock"),
                "--credential-out", str(scratch / "op.json"), "--max-requests", "0"]
        return tl.run_binary("fplined", str(daemon), pins["bin:fplined"], args, str(ROOT), timeout_s=15)

    start = time.monotonic()
    try:
        if probe_exit:
            raise subprocess.CalledProcessError(probe_exit, "e2e_bd_023")
        rows, backend, anchor = measurements(sys.stdin.read())
        reg = node / "ledger" / "CELL-REG"
        old, new = reg / "gen-000001.seg", reg / "gen-000002.seg"
        first = min((node / "ops").glob("anc_*.json"))
        inputs.update(backend="blake3:" + backend[3])
        for step, value, segment, ms in rows:
            expected, actual = EXPECTED[step], value
            refusal = None
            if step in ("lost", "reordered", "file_sync", "dir_sync"):
                refusal = {"code": "FPLINE-REF-505", "title": "Indeterminate"}
                recovered = work / step / "CELL-REG" / "gen-000001.seg"
                expected = {"before_retry": expected, "reconciled": digest(recovered)}
                actual = {"before_retry": value, "reconciled": segment}
            elif step == "prefix":
                inputs["anchor"] = digest(first)
                expected = [expected, first.stem, *expected_backend(), digest(work / "healthy.seg")]
                actual = [value, anchor, *backend, segment]
            elif step in ("staged", "stale"):
                expected, actual = [expected, digest(old)], [value, segment]
                inputs.setdefault("source", segment)
                if step == "stale" and value == "561":
                    refusal = {"code": "FPLINE-REF-561", "title": "StaleAnchor"}
            elif step == "repair":
                inputs["generation"] = digest(new)
                expected = [expected, digest(work / "healthy.seg"), inputs["source"], True]
                actual = [value, segment, digest(old), segment == inputs["generation"]]
            record(step, expected, actual, ms, refusal=refusal, segment=segment)

        copy = node / "published.anchor"
        saved = copy.read_bytes()
        latest = json.loads(saved)["body"]["id"]
        if not re.fullmatch(r"anc_[0-9]{16}", latest):
            raise ValueError("invalid anchor")
        entry = node / "ops" / (latest + ".json")
        if saved != entry.read_bytes() or latest == first.stem:
            raise ValueError("missing repaired cut")
        inputs["anchor"] = digest(entry)
        entry.rename(work / "retained.anchor")
        displaced = work / "displaced-reg"
        reg.rename(displaced)
        proc, execution, ms = restart()
        degraded = "FPLINE-REF-542" in proc.stderr and "CELL-REG" in proc.stderr
        record("restart.short", {"exit": 4, "degraded": True, "promoted": False,
                                 "copy_intact": True, "issued_credential": False},
               {"exit": proc.returncode, "degraded": degraded, "promoted": entry.exists(),
                "copy_intact": copy.read_bytes() == saved, "issued_credential": (scratch / "op.json").exists()},
               ms, execution,
               {"code": "FPLINE-REF-542", "title": "WriterDegraded"} if degraded else None)

        displaced.rename(reg)
        proc, execution, ms = restart()
        published = max((node / "ops").glob("anc_*.json"))
        record("restart.restore", {"exit": 0, "restored": True, "advanced": True,
                                   "source": inputs["source"], "generation": inputs["generation"]},
               {"exit": proc.returncode, "restored": entry.is_file() and entry.read_bytes() == saved,
                "advanced": published.stem > latest and published.read_bytes() == copy.read_bytes(),
                "source": digest(old), "generation": digest(new)}, ms, execution)
    except (OSError, ValueError, IndexError, KeyError, subprocess.SubprocessError) as error:
        reason = type(error).__name__
        if isinstance(error, subprocess.CalledProcessError):
            reason += f" exit {error.returncode}"
        record("harness", "completed", reason, (time.monotonic() - start) * 1000)
        print(f"BD-023 failed after {log.step_pass} checks ({reason})", file=sys.stderr)

    log.finish_and_write(str(out))
    log_digest, trace_digest = tl.validate_log_bytes(
        out.read_bytes(), expected_bead="BD-023", expected_bin_digests={"fplined": pins["bin:fplined"]},
        log_path=out, fault_library={"library_digest": library, "classes": {
            step: {"trials": 1, "controls": [control]} for step, control in CONTROLS.items()
        }},
    )
    print(log_digest, trace_digest)
    return int(log.step_fail != 0 or log.step_pass != len(EXPECTED) + 2)


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]), int(sys.argv[2])))
