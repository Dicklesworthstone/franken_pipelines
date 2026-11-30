"""Shared pre-harness FMT-TESTLOG-1 (`fpline.testlog/1`) emitter and self-validator.

Stdlib-only Python 3 module shared across WP-00 e2e scripts (BD-002, BD-006, and
any sibling script that opts in) so every e2e log uses the exact same 24-key
canonical wire shape mandated by §57.2, BD-042, and PR7:
  - system outcome in `decision`, measured result in `observed`, check result in `verdict`;
  - sorted `inputs` map and `inputs_digest` (`blake3:` of canonical JSON `inputs`);
  - typed nullable `refusal` (`{code, title}` | null) and `fault` (`{class, library, trial, control}` | null);
  - single tagged top-level `seed` (`{kind, value}`); sealed runs use kind `"commitment"`
    with the scorer's published commitment (raw sealed seed bytes never appear);
  - exact `run.start` / `run.end` brackets and both `log_digest` and `trace_digest`.
"""

from __future__ import annotations

import datetime
import json
import os
import platform
import re
import struct
import subprocess
import time
import unicodedata
from typing import Any

# Canonical 24 keys of FMT-TESTLOG-1 (`fpline.testlog/1`) in exact BD-042 order.
CANONICAL_KEYS: list[str] = [
    "schema",
    "ts",
    "run_id",
    "seq",
    "bead",
    "gate",
    "stage",
    "step",
    "seed",
    "inputs",
    "inputs_digest",
    "expected",
    "observed",
    "cmp",
    "tolerance_id",
    "verdict",
    "decision",
    "reason",
    "refusal",
    "fault",
    "exec",
    "vt_ns",
    "elapsed_ms",
    "crash_pack",
]

VALID_SEED_KINDS = frozenset({"lab", "generator", "fixture", "commitment", "none"})
VALID_CMP_OPS = frozenset({"eq", "tol", "le", "lt", "ge", "gt", "in", "set_eq", "none"})
VALID_VERDICTS = frozenset({"PASS", "FAIL", "NOT-RUN"})
VALID_DECISIONS = frozenset({
    "accepted",
    "refused",
    "warned",
    "already_prepared",
    "withheld",
    "voided",
    "stored_nowcast",
    "caught",
    "missed",
    "measured",
    "indeterminate",
    "none",
})
VALID_EXEC_OUTCOMES = frozenset({
    "envelope",
    "exit_no_envelope",
    "signal",
    "transport_loss",
    "indeterminate_write",
})

DIGEST_RE = re.compile(r"^(blake3|sha256):[0-9a-f]{64}$")
BLAKE3_RE = re.compile(r"^blake3:[0-9a-f]{64}$")
TS_RE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$")
RUN_ID_RE = re.compile(r"^[A-Za-z0-9._:-]{8,128}$")
BEAD_RE = re.compile(r"^BD-\d{3,4}$")
STEP_RE = re.compile(r"^[a-z0-9_]+(\.[a-z0-9_]+)*$")
DECISION_WORD_RE = re.compile(r"^[a-z_]+$")
REFUSAL_CODE_RE = re.compile(r"^FPLINE-REF-\d{3}$")
SECRET_RE = re.compile(
    r"(AKIA[0-9A-Z]{16}|ASIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{36}|"
    r"sk-(?:proj-|ant-)?[A-Za-z0-9_-]{16,}|BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY)"
)

# ---------------------------------------------------------------------------
# Pure-Python BLAKE3 (standard unkeyed mode)
# ---------------------------------------------------------------------------

_B3_IV = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A,
    0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
]
_B3_PERM = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8]
_M32 = 0xFFFFFFFF


def _rotr(x: int, n: int) -> int:
    return ((x >> n) | (x << (32 - n))) & _M32


def _g(st: list[int], a: int, b: int, c: int, d: int, mx: int, my: int) -> None:
    st[a] = (st[a] + st[b] + mx) & _M32
    st[d] = _rotr(st[d] ^ st[a], 16)
    st[c] = (st[c] + st[d]) & _M32
    st[b] = _rotr(st[b] ^ st[c], 12)
    st[a] = (st[a] + st[b] + my) & _M32
    st[d] = _rotr(st[d] ^ st[a], 8)
    st[c] = (st[c] + st[d]) & _M32
    st[b] = _rotr(st[b] ^ st[c], 7)


def _compress(
    cv: list[int], block_words: list[int], counter: int, block_len: int, flags: int
) -> list[int]:
    st = list(cv) + _B3_IV[:4] + [counter & _M32, (counter >> 32) & _M32, block_len, flags]
    m = list(block_words)
    for r in range(7):
        _g(st, 0, 4, 8, 12, m[0], m[1])
        _g(st, 1, 5, 9, 13, m[2], m[3])
        _g(st, 2, 6, 10, 14, m[4], m[5])
        _g(st, 3, 7, 11, 15, m[6], m[7])
        _g(st, 0, 5, 10, 15, m[8], m[9])
        _g(st, 1, 6, 11, 12, m[10], m[11])
        _g(st, 2, 7, 8, 13, m[12], m[13])
        _g(st, 3, 4, 9, 14, m[14], m[15])
        if r < 6:
            m = [m[i] for i in _B3_PERM]
    for i in range(8):
        st[i] ^= st[i + 8]
        st[i + 8] ^= cv[i]
    return st


def _words(block64: bytes) -> list[int]:
    return list(struct.unpack("<16I", block64))


def _chunk_output(data: bytes, chunk_counter: int) -> tuple[list[int], list[int], int, int, int]:
    cv = list(_B3_IV)
    blocks_compressed = 0
    pos = 0
    n = len(data)
    while n - pos > 64:
        blk = data[pos : pos + 64]
        fl = 1 if blocks_compressed == 0 else 0
        cv = _compress(cv, _words(blk), chunk_counter, 64, fl)[:8]
        blocks_compressed += 1
        pos += 64
    rem = data[pos:]
    blk = rem + b"\x00" * (64 - len(rem))
    fl = (1 if blocks_compressed == 0 else 0) | 2
    return (cv, _words(blk), chunk_counter, len(rem), fl)


def blake3_hex(data: bytes) -> str:
    """Compute standard 256-bit unkeyed BLAKE3 digest as 64 lowercase hex characters."""
    cv_stack: list[list[int]] = []
    pos = 0
    chunk_counter = 0
    n = len(data)
    while n - pos > 1024:
        chunk = data[pos : pos + 1024]
        out = _chunk_output(chunk, chunk_counter)
        new_cv = _compress(*out)[:8]
        chunk_counter += 1
        tc = chunk_counter
        while (tc & 1) == 0:
            left = cv_stack.pop()
            new_cv = _compress(_B3_IV, left + new_cv, 0, 64, 4)[:8]
            tc >>= 1
        cv_stack.append(new_cv)
        pos += 1024
    out = _chunk_output(data[pos:], chunk_counter)
    while cv_stack:
        left = cv_stack.pop()
        right = _compress(*out)[:8]
        out = (_B3_IV, left + right, 0, 64, 4)
    root_words = _compress(out[0], out[1], 0, out[3], out[4] | 8)[:8]
    return struct.pack("<8I", *root_words).hex()


def blake3_bytes(data: bytes) -> str:
    return "blake3:" + blake3_hex(data)


def blake3_file(path: str) -> str:
    with open(path, "rb") as f:
        return blake3_bytes(f.read())


# ---------------------------------------------------------------------------
# Canonical formatting, host/git helpers, and binary execution wrapper
# ---------------------------------------------------------------------------


def canonical_json(obj: Any) -> str:
    return unicodedata.normalize(
        "NFC", json.dumps(obj, separators=(",", ":"), ensure_ascii=False)
    )


def utc_now_rfc3339_ms() -> str:
    now = datetime.datetime.now(datetime.timezone.utc)
    return now.strftime("%Y-%m-%dT%H:%M:%S.") + f"{now.microsecond // 1000:03d}Z"


def detect_lane() -> str:
    sys_name = platform.system().lower()
    mach = platform.machine().lower()
    if sys_name == "darwin" and mach in ("arm64", "aarch64"):
        return "aarch64-darwin"
    if sys_name == "linux" and mach in ("x86_64", "amd64"):
        return "x86_64-linux"
    return f"{mach}-{sys_name}"


def allowlisted_env() -> dict[str, str]:
    out: dict[str, str] = {}
    for key in sorted(os.environ.keys()):
        if key in ("TZ", "LANG") or (
            key.startswith("FPLINE_")
            and not key.startswith("FPLINE_E2E_")
            and not any(tok in key.upper() for tok in ("TOKEN", "SECRET", "KEY", "PASS"))
        ):
            out[key] = os.environ[key]
    return out


ALLOWED_BINARIES = frozenset({"xtask", "fpline", "fplined", "fpline-scored"})


def commit_digest(repo_root: str, fallback_digests: list[str]) -> tuple[str, str]:
    """Return `(git_head_label, blake3:...)`, falling back cleanly on `.git`-less workers."""
    try:
        head = subprocess.check_output(
            ["git", "rev-parse", "HEAD"],
            cwd=repo_root,
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=15,
        ).strip()
        if head:
            return head, blake3_bytes(head.encode())
    except (OSError, subprocess.SubprocessError):
        material = "|".join(fallback_digests).encode()
        return "snapshot", blake3_bytes(material)
    material = "|".join(fallback_digests).encode()
    return "snapshot", blake3_bytes(material)


def run_binary(
    bin_name: str,
    bin_path: str,
    bin_digest: str,
    argv_tail: list[str],
    cwd: str,
    timeout_s: float = 60.0,
) -> tuple[subprocess.CompletedProcess[str], dict[str, Any], float]:
    """Execute a real allowlisted binary and build its canonical FMT-TESTLOG-1 `exec` record."""
    if bin_name not in ALLOWED_BINARIES:
        raise ValueError(f"disallowed binary name: {bin_name!r}")
    resolved = os.path.realpath(bin_path)
    if not (os.path.isfile(resolved) and os.access(resolved, os.X_OK)):
        raise ValueError(f"binary path is not an executable file: {bin_path!r}")
    env_allow = allowlisted_env()
    t0 = time.monotonic_ns()
    cmd = [resolved, *argv_tail]
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        capture_output=True,
        text=True,
        check=False,
        shell=False,
        timeout=timeout_s,
    )
    elapsed_ms = (time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec: dict[str, Any] = {
        "bin": bin_name,
        "bin_digest": bin_digest,
        "argv": [bin_name] + argv_tail,
        "env": env_allow,
        "exit": exit_code,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc, exec_rec, elapsed_ms


# ---------------------------------------------------------------------------
# Stateful FMT-TESTLOG-1 run writer
# ---------------------------------------------------------------------------


class TestlogWriter:
    """Builds canonical 24-key FMT-TESTLOG-1 records, writes NDJSON, and self-validates."""

    def __init__(
        self,
        bead: str,
        repo_root: str,
        script_path: str,
        build_profile: str,
        start_inputs: dict[str, str],
        git_label: str,
    ) -> None:
        self.bead = bead
        self.repo_root = repo_root
        self.start_utc = datetime.datetime.now(datetime.timezone.utc)
        salt = blake3_hex(
            f"{bead}:{git_label}:{self.start_utc.isoformat()}:{os.getpid()}".encode("utf-8")
        )[:8]
        self.run_id = f"{bead}.{self.start_utc.strftime('%Y%m%dT%H%M%SZ')}.{salt}"
        self.records: list[dict[str, Any]] = []
        self.step_pass = 0
        self.step_fail = 0
        self.step_not_run = 0
        self.t_run0 = time.monotonic_ns()
        self.required_bins = {
            k.split("bin:", 1)[1]: v for k, v in start_inputs.items() if k.startswith("bin:")
        }

        self.emit(
            step="run.start",
            inputs=start_inputs,
            expected=None,
            observed={
                "t": "map",
                "v": {
                    "build_profile": {"t": "str", "v": build_profile},
                    "determinism_lane": {"t": "str", "v": detect_lane()},
                    "harness": {"t": "digest", "v": blake3_file(script_path)},
                    "host": {"t": "str", "v": f"{platform.system()}-{platform.machine()}"},
                    "runner": {
                        "t": "map",
                        "v": {
                            "model_family": {
                                "t": "str",
                                "v": os.environ.get("FPLINE_RUNNER_MODEL_FAMILY", "gemini"),
                            },
                            "odr": {
                                "t": "str",
                                "v": os.environ.get("FPLINE_RUNNER_ODR", "uncovered"),
                            },
                            "operator": {
                                "t": "str",
                                "v": os.environ.get("FPLINE_RUNNER_OPERATOR", "owner"),
                            },
                        },
                    },
                },
            },
            cmp_op="none",
            verdict="PASS",
            decision="none",
            reason=None,
            refusal=None,
            fault=None,
            exec_rec=None,
            elapsed_ms=0.0,
            gate=None,
            stage=None,
            seed={"kind": "none", "value": None},
            count_step=False,
        )

    def emit(
        self,
        *,
        step: str,
        inputs: dict[str, str],
        expected: dict[str, Any] | None,
        observed: dict[str, Any] | None,
        cmp_op: str,
        verdict: str,
        decision: str,
        reason: str | None,
        refusal: dict[str, str] | None,
        fault: dict[str, Any] | None,
        exec_rec: dict[str, Any] | None,
        elapsed_ms: float,
        gate: str | None = None,
        stage: str | None = None,
        seed: dict[str, Any] | None = None,
        tolerance_id: str | None = None,
        vt_ns: str | None = None,
        crash_pack: str | None = None,
        count_step: bool = True,
    ) -> dict[str, Any]:
        if count_step:
            if verdict == "PASS":
                self.step_pass += 1
            elif verdict == "FAIL":
                self.step_fail += 1
            elif verdict == "NOT-RUN":
                self.step_not_run += 1

        sorted_inputs = {k: inputs[k] for k in sorted(inputs.keys())}
        inputs_digest = blake3_bytes(canonical_json(sorted_inputs).encode("utf-8"))
        tagged_seed = seed if seed is not None else {"kind": "none", "value": None}

        rec: dict[str, Any] = {
            "schema": "fpline.testlog/1",
            "ts": utc_now_rfc3339_ms(),
            "run_id": self.run_id,
            "seq": len(self.records),
            "bead": self.bead,
            "gate": gate,
            "stage": stage,
            "step": step,
            "seed": tagged_seed,
            "inputs": sorted_inputs,
            "inputs_digest": inputs_digest,
            "expected": expected,
            "observed": observed,
            "cmp": cmp_op,
            "tolerance_id": tolerance_id,
            "verdict": verdict,
            "decision": decision,
            "reason": reason,
            "refusal": refusal,
            "fault": fault,
            "exec": exec_rec,
            "vt_ns": vt_ns,
            "elapsed_ms": round(max(0.0, elapsed_ms), 3),
            "crash_pack": crash_pack,
        }
        self.records.append(rec)
        return rec

    def finish_and_write(self, log_path: str) -> dict[str, Any]:
        """Append `run.end`, write NDJSON, run strict self-validation, return digests."""
        total_ms = (time.monotonic_ns() - self.t_run0) / 1_000_000.0
        total_steps = self.step_pass + self.step_fail + self.step_not_run
        overall = "FAIL" if self.step_fail > 0 else ("NOT-RUN" if self.step_not_run > 0 else "PASS")
        crash_pack = None
        if overall == "FAIL":
            pack_bytes = canonical_json({
                "bead": self.bead,
                "fail_count": self.step_fail,
                "run_id": self.run_id,
            }).encode("utf-8")
            crash_pack = blake3_bytes(pack_bytes)

        self.emit(
            step="run.end",
            inputs={},
            expected=None,
            observed={
                "t": "counts",
                "n": str(total_steps),
                "pass": str(self.step_pass),
                "fail": str(self.step_fail),
                "not_run": str(self.step_not_run),
            },
            cmp_op="none",
            verdict=overall,
            decision="none",
            reason=None if overall == "PASS" else f"{self.step_fail} step(s) failed",
            refusal=None,
            fault=None,
            exec_rec=None,
            elapsed_ms=total_ms,
            crash_pack=crash_pack,
            count_step=False,
        )

        os.makedirs(os.path.dirname(os.path.abspath(log_path)), exist_ok=True)
        raw_bytes = ("\n".join(canonical_json(r) for r in self.records) + "\n").encode("utf-8")
        with open(log_path, "wb") as f:
            f.write(raw_bytes)

        with open(log_path, "rb") as f:
            disk_bytes = f.read()
        log_digest, trace_digest = validate_log_bytes(
            disk_bytes,
            expected_bead=self.bead,
            expected_bin_digests=self.required_bins,
        )
        return {
            "bead": self.bead,
            "run_id": self.run_id,
            "verdict": overall,
            "steps_total": total_steps,
            "steps_pass": self.step_pass,
            "steps_fail": self.step_fail,
            "steps_not_run": self.step_not_run,
            "log_path": log_path,
            "log_digest": log_digest,
            "trace_digest": trace_digest,
        }


# ---------------------------------------------------------------------------
# Strict pre-harness FMT-TESTLOG-1 self-validator
# ---------------------------------------------------------------------------


def _validate_seed(seed: Any, idx: int) -> None:
    if not isinstance(seed, dict):
        raise AssertionError(f"seq {idx}: seed must be an object")
    kind = seed.get("kind")
    if kind not in VALID_SEED_KINDS:
        raise AssertionError(f"seq {idx}: invalid seed.kind {kind!r}")
    if "value" not in seed:
        raise AssertionError(f"seq {idx}: seed missing 'value'")
    val = seed["value"]
    if kind == "none":
        if set(seed.keys()) != {"kind", "value"} or val is not None:
            raise AssertionError(f"seq {idx}: seed kind=none requires value=null")
    elif kind == "commitment":
        if set(seed.keys()) != {"kind", "value"} or not isinstance(val, str) or not val:
            raise AssertionError(f"seq {idx}: seed kind=commitment requires non-empty commitment string")
    elif kind == "generator":
        if not set(seed.keys()).issubset({"kind", "value", "range"}):
            raise AssertionError(f"seq {idx}: unexpected keys in generator seed")
        if not isinstance(val, str) or not val.isdigit():
            raise AssertionError(f"seq {idx}: generator seed.value must be u64 decimal string")
    else:
        if set(seed.keys()) != {"kind", "value"} or not isinstance(val, str) or not val:
            raise AssertionError(f"seq {idx}: seed kind={kind} requires string value")


def _validate_refusal(refusal: Any, idx: int) -> None:
    if refusal is None:
        return
    if not isinstance(refusal, dict) or set(refusal.keys()) != {"code", "title"}:
        raise AssertionError(f"seq {idx}: refusal must be null or {{code, title}}")
    if not isinstance(refusal["code"], str) or not REFUSAL_CODE_RE.match(refusal["code"]):
        raise AssertionError(f"seq {idx}: invalid refusal code {refusal['code']!r}")
    if not isinstance(refusal["title"], str) or not refusal["title"]:
        raise AssertionError(f"seq {idx}: refusal.title must be non-empty string")


def _validate_fault(fault: Any, step: str, idx: int) -> None:
    if fault is None:
        if step.startswith("mutation."):
            raise AssertionError(f"seq {idx}: mutation step {step!r} must carry non-null fault")
        return
    if not isinstance(fault, dict) or set(fault.keys()) != {"class", "library", "trial", "control"}:
        raise AssertionError(f"seq {idx}: fault must be null or {{class, library, trial, control}}")
    if not isinstance(fault["class"], str) or not fault["class"]:
        raise AssertionError(f"seq {idx}: fault.class must be non-empty string")
    if not isinstance(fault["library"], str) or not DIGEST_RE.match(fault["library"]):
        raise AssertionError(f"seq {idx}: fault.library must be a digest")
    if not isinstance(fault["trial"], int) or isinstance(fault["trial"], bool) or fault["trial"] < 0:
        raise AssertionError(f"seq {idx}: fault.trial must be non-negative int")
    if not isinstance(fault["control"], str) or not fault["control"]:
        raise AssertionError(f"seq {idx}: fault.control must be catching control id or 'missed'")


def _validate_exec(exec_rec: Any, expected_bin_digests: dict[str, str], idx: int) -> None:
    if exec_rec is None:
        return
    required = {
        "bin", "bin_digest", "argv", "env", "exit", "signal", "outcome",
        "envelope_digest", "envelope_event", "anchor_before", "anchor_after", "certs",
    }
    if not isinstance(exec_rec, dict) or set(exec_rec.keys()) != required:
        raise AssertionError(f"seq {idx}: exec record missing/extra keys")
    bname = exec_rec["bin"]
    bdig = exec_rec["bin_digest"]
    if not isinstance(bdig, str) or not BLAKE3_RE.match(bdig):
        raise AssertionError(f"seq {idx}: exec.bin_digest must be blake3 digest")
    if bname in expected_bin_digests and bdig != expected_bin_digests[bname]:
        raise AssertionError(f"seq {idx}: exec.bin_digest mismatch against run.start inputs")
    if exec_rec["outcome"] not in VALID_EXEC_OUTCOMES:
        raise AssertionError(f"seq {idx}: invalid exec.outcome {exec_rec['outcome']!r}")
    if exec_rec["exit"] is not None and (
        not isinstance(exec_rec["exit"], int) or exec_rec["exit"] < 0
    ):
        raise AssertionError(f"seq {idx}: exec.exit must be non-negative int or null")
    if exec_rec["signal"] is not None and (
        not isinstance(exec_rec["signal"], int) or exec_rec["signal"] <= 0
    ):
        raise AssertionError(f"seq {idx}: exec.signal must be positive int or null")


def validate_log_bytes(
    disk_bytes: bytes,
    *,
    expected_bead: str,
    expected_bin_digests: dict[str, str],
) -> tuple[str, str]:
    """Validate raw FMT-TESTLOG-1 bytes and return `(log_digest, trace_digest)`."""
    if disk_bytes.startswith(b"\xef\xbb\xbf"):
        raise AssertionError("UTF-8 BOM is forbidden in FMT-TESTLOG-1")
    if not disk_bytes.endswith(b"\n"):
        raise AssertionError("FMT-TESTLOG-1 file must end with LF")
    text = disk_bytes.decode("utf-8")
    if SECRET_RE.search(text):
        raise AssertionError("Secret pattern detected in test log (INV-SUB-33)")

    raw_lines = text.splitlines()
    if len(raw_lines) < 3:
        raise AssertionError("FMT-TESTLOG-1 log must have run.start, >=1 step, and run.end")

    seen_run_id: str | None = None
    trace_lines: list[str] = []

    for idx, raw_line in enumerate(raw_lines):
        obj = json.loads(raw_line)
        if list(obj.keys()) != CANONICAL_KEYS:
            raise AssertionError(f"seq {idx}: canonical 24-key order/set mismatch: {list(obj.keys())}")
        if raw_line != canonical_json(obj):
            raise AssertionError(f"seq {idx}: line is not canonical JSON (V-20)")
        if obj["schema"] != "fpline.testlog/1":
            raise AssertionError(f"seq {idx}: bad schema {obj['schema']!r}")
        if not isinstance(obj["ts"], str) or not TS_RE.match(obj["ts"]):
            raise AssertionError(f"seq {idx}: bad ts {obj['ts']!r}")
        if not isinstance(obj["run_id"], str) or not RUN_ID_RE.match(obj["run_id"]):
            raise AssertionError(f"seq {idx}: bad run_id {obj['run_id']!r}")
        if seen_run_id is None:
            seen_run_id = obj["run_id"]
        elif obj["run_id"] != seen_run_id:
            raise AssertionError(f"seq {idx}: run_id changed mid-log")
        if obj["seq"] != idx:
            raise AssertionError(f"seq {idx}: non-contiguous seq {obj['seq']!r}")
        if obj["bead"] != expected_bead or not BEAD_RE.match(obj["bead"]):
            raise AssertionError(f"seq {idx}: bad bead {obj['bead']!r}")
        if obj["gate"] is None and obj["stage"] is not None:
            raise AssertionError(f"seq {idx}: stage must be null when gate is null")
        if not isinstance(obj["step"], str) or not STEP_RE.match(obj["step"]):
            raise AssertionError(f"seq {idx}: bad step {obj['step']!r}")
        if "seed_commitment" in obj:
            raise AssertionError(f"seq {idx}: forbidden top-level seed_commitment key")
        _validate_seed(obj["seed"], idx)

        inputs = obj["inputs"]
        if not isinstance(inputs, dict) or list(inputs.keys()) != sorted(inputs.keys()):
            raise AssertionError(f"seq {idx}: inputs must be a key-sorted object")
        for role, dig in inputs.items():
            if not isinstance(dig, str) or not DIGEST_RE.match(dig):
                raise AssertionError(f"seq {idx}: invalid digest for input {role!r}: {dig!r}")
        exp_in_dig = blake3_bytes(canonical_json(inputs).encode("utf-8"))
        if obj["inputs_digest"] != exp_in_dig:
            raise AssertionError(f"seq {idx}: inputs_digest mismatch")

        if obj["expected"] is not None:
            if not isinstance(obj["expected"], dict) or not obj["expected"].get("src"):
                raise AssertionError(f"seq {idx}: expected must carry non-empty src (V-19)")
            if obj["cmp"] == "none":
                raise AssertionError(f"seq {idx}: cmp cannot be 'none' when expected is present")
        elif obj["cmp"] != "none":
            raise AssertionError(f"seq {idx}: cmp must be 'none' when expected is null")

        if obj["cmp"] not in VALID_CMP_OPS:
            raise AssertionError(f"seq {idx}: invalid cmp {obj['cmp']!r}")
        if obj["cmp"] != "tol" and obj["tolerance_id"] is not None:
            raise AssertionError(f"seq {idx}: tolerance_id must be null when cmp != 'tol'")
        if obj["cmp"] == "tol" and (
            not isinstance(obj["tolerance_id"], str) or not obj["tolerance_id"]
        ):
            raise AssertionError(f"seq {idx}: tolerance_id must be registered string id when cmp == 'tol'")

        if obj["verdict"] not in VALID_VERDICTS:
            raise AssertionError(f"seq {idx}: invalid verdict {obj['verdict']!r}")
        if obj["verdict"] == "PASS" and obj["reason"] is not None:
            raise AssertionError(f"seq {idx}: reason must be null on PASS")
        if obj["verdict"] != "NOT-RUN" and obj["observed"] is None:
            raise AssertionError(f"seq {idx}: observed may only be null on NOT-RUN")

        dec = obj["decision"]
        if not isinstance(dec, str) or (dec not in VALID_DECISIONS and not DECISION_WORD_RE.match(dec)):
            raise AssertionError(f"seq {idx}: invalid decision {dec!r}")

        _validate_refusal(obj["refusal"], idx)
        _validate_fault(obj["fault"], obj["step"], idx)
        _validate_exec(obj["exec"], expected_bin_digests, idx)

        if obj["vt_ns"] is not None and (not isinstance(obj["vt_ns"], str) or not obj["vt_ns"].isdigit()):
            raise AssertionError(f"seq {idx}: vt_ns must be null or u64 decimal string (V-17)")
        el = obj["elapsed_ms"]
        if not isinstance(el, (int, float)) or isinstance(el, bool) or el < 0:
            raise AssertionError(f"seq {idx}: invalid elapsed_ms {el!r}")

        # Build canonical trace representation (strip volatile fields)
        tr = {k: v for k, v in obj.items() if k not in ("ts", "run_id", "elapsed_ms", "crash_pack")}
        if idx == 0 and isinstance(tr.get("observed"), dict) and isinstance(tr["observed"].get("v"), dict):
            obs_copy = dict(tr["observed"])
            obs_copy["v"] = {
                k: v for k, v in obs_copy["v"].items() if k not in ("host", "runner")
            }
            tr["observed"] = obs_copy
        trace_lines.append(canonical_json(tr))

    first = json.loads(raw_lines[0])
    last = json.loads(raw_lines[-1])
    if first["step"] != "run.start":
        raise AssertionError("first record must be run.start (V-05)")
    for req_in in ("commit", "stack_lock", "registry", "fixtures"):
        if req_in not in first["inputs"]:
            raise AssertionError(f"run.start.inputs missing required key {req_in!r}")
    if last["step"] != "run.end":
        raise AssertionError("last record must be run.end (V-05)")
    if not isinstance(last["observed"], dict) or last["observed"].get("t") != "counts":
        raise AssertionError("run.end.observed must be typed counts")
    if int(last["observed"]["n"]) != len(raw_lines) - 2:
        raise AssertionError("run.end counts.n mismatch against step count")
    if last["verdict"] == "FAIL" and (
        not isinstance(last["crash_pack"], str) or not BLAKE3_RE.match(last["crash_pack"])
    ):
        raise AssertionError("run.end with verdict=FAIL must cite a blake3 crash_pack")
    if last["verdict"] == "PASS" and last["crash_pack"] is not None:
        raise AssertionError("run.end with verdict=PASS must have crash_pack=null")

    log_digest = blake3_bytes(disk_bytes)
    trace_digest = blake3_bytes(("\n".join(trace_lines) + "\n").encode("utf-8"))
    return log_digest, trace_digest
