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
import math
import os
import platform
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import unicodedata
from fractions import Fraction
from pathlib import Path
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
U64_LIMIT = 1 << 64
U64_DECIMAL_RE = re.compile(r"(?:0|[1-9][0-9]{0,19})")
TYPED_VALUE_FIELDS = {
    "int": {"v": str},
    "bool": {"v": bool},
    "str": {"v": str},
    "digest": {"v": str},
    "exact": {"v": str, "scale": int, "kind": str, "basis": str},
    "f64": {"v": str, "bits": str},
    "inf": {"sign": str},
    "refusal": {"code": str, "title": str},
    "enum": {"of": str, "v": str},
    "counts": {"n": str, "pass": str, "fail": str, "not_run": str},
    "not_run": {"reason": str},
    "redacted": {"digest": str, "lane": str},
    "list": {"v": list},
    "map": {"v": dict},
    "interval": {"lo": dict, "hi": dict},
}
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
INT_CANON_RE = re.compile(r"^(?:0|-?[1-9][0-9]*)$")
HEX16_RE = re.compile(r"^[0-9a-f]{16}$")
SECRET_ENV_TOKENS = ("TOKEN", "SECRET", "KEY", "PASS", "CREDENTIAL", "SEED")
SECRET_RE = re.compile(
    r"(?<![A-Za-z0-9_])(?:"
    r"AKIA[0-9A-Z]{16}|ASIA[0-9A-Z]{16}|"
    r"gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{22,}|"
    r"sk-(?:proj-|ant-)?[A-Za-z0-9_-]{16,}|"
    r"(?i:bearer)[ \t]+[A-Za-z0-9._+/=-]{20,}"
    r")|BEGIN (?:RSA |EC |DSA |OPENSSH |ENCRYPTED )?PRIVATE KEY|BEGIN PGP PRIVATE KEY BLOCK"
)


def _is_secret_env_key(key: str) -> bool:
    upper = key.upper()
    return any(tok in upper for tok in SECRET_ENV_TOKENS)


def _is_candidate_expected_src(src: str) -> bool:
    lc = src.lower()
    return (
        lc in ("candidate", "self")
        or lc.startswith(("candidate:", "self:", "observed:", "fpline:", "fplined:"))
        or "fpline-candidate" in lc
    )


def _scan_pack_secrets(obj: Any, path: str, depth: int = 0) -> None:
    if depth > 32:
        raise AssertionError(f"Crash pack nesting exceeds maximum inspection depth (32) at {path} (INV-SUB-33)")
    if isinstance(obj, str):
        if SECRET_RE.search(obj):
            raise AssertionError(f"Secret pattern detected in crash pack at {path} (INV-SUB-33)")
    elif isinstance(obj, list):
        for i, item in enumerate(obj):
            _scan_pack_secrets(item, f"{path}[{i}]", depth + 1)
    elif isinstance(obj, dict):
        for k, v in obj.items():
            if isinstance(k, str) and SECRET_RE.search(k):
                raise AssertionError(f"Secret pattern detected in crash pack key at {path}.{k} (INV-SUB-33)")
            if k == "env" and isinstance(v, dict):
                for ek in v:
                    if isinstance(ek, str) and _is_secret_env_key(ek):
                        raise AssertionError(f"Secret env key {ek!r} detected in crash pack at {path}.env (INV-SUB-33)")
            if k in ("log_prefix", "seeds", "fault_recipe"):
                elems = [v] if isinstance(v, str) else (v if isinstance(v, list) else [])
                for i, elem in enumerate(elems):
                    if isinstance(elem, str):
                        for j, raw in enumerate(elem.splitlines()):
                            t = raw.strip()
                            if t.startswith(("{", "[")):
                                try:
                                    parsed = json.loads(t)
                                except RecursionError as exc:
                                    raise AssertionError(
                                        f"{path}.{k}[{i}:{j}]: embedded JSON exceeds recursion depth (INV-SUB-33)"
                                    ) from exc
                                except ValueError:
                                    parsed = None
                                if parsed is not None:
                                    _scan_pack_secrets(parsed, f"{path}.{k}[{i}:{j}]", depth + 1)
            _scan_pack_secrets(v, f"{path}.{k}", depth + 1)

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


# How a round's eight mixes pick their words: columns, then diagonals.
_B3_MIX = [
    (0, 4, 8, 12), (1, 5, 9, 13), (2, 6, 10, 14), (3, 7, 11, 15),
    (0, 5, 10, 15), (1, 6, 11, 12), (2, 7, 8, 13), (3, 4, 9, 14),
]
# What b3sum prints for this many bytes, each its own index modulo 251 as in BLAKE3's published vectors.
BLAKE3_CASES = {
    0: "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
    1: "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213",
    1024: "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7",
    1025: "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444",
    8192: "aae792484c8efe4f19e2ca7d371d8c467ffb10748d8a5a1ae579948f718a2a63",
    8193: "bab6c09cb8ce8cf459261398d2e7aef35700bf488116ceb94a36d0f5f1b7bc3b",
    9221: "c2bef971584b0144cf5463803f5110b4cba1382ccd897ebd03c164a2a17a97c2",
    74752: "ed87fee9b7cb93d5746fbe7ed7ff400638e3caa388c28ae87409ed2462077ad3",
    525319: "df5b3cc9febfb55d5408d7d061f323e70e9ad1cc0828ffbecc9004621d4dba58",
    4194304: "4e94e6f582581a0f3855f3ce504b153e951e65036fe9e2f010b7e25473c54f98",
    4195329: "5e854331c8e64ba0cd85e209bffff9c882575fd2e24ada0ca34fa7afbc1a4eb6",
}


def _lanes(words) -> int:
    """32-bit words side by side in one integer, each in the low half of its own 64 bits."""
    room = memoryview(bytearray(8 * len(words))).cast("I")
    room[::2] = words
    return int.from_bytes(room, "little")


def _subtree(chunks: memoryview, counter: int) -> list[int]:
    """Chaining value of a full subtree, a power of two of 1 KiB chunks, the first numbered `counter`.

    BLAKE3's chunks don't depend on each other, so this hashes them all at once: each integer below holds one word of
    every chunk. Plain Python hashes 1 MB/s that way round, and a worker without b3sum has 1.5 GB of debug binaries.
    """
    n = len(chunks) // 1024
    ones = int.from_bytes(b"\1\0\0\0\0\0\0\0" * n, "little")
    low = ones * _M32

    def compress(cv: list[int], m: list[int], tail: list[int]) -> list[int]:
        st = cv + [ones * v for v in _B3_IV[:4]] + tail
        for _ in range(7):
            for i, (a, b, c, d) in enumerate(_B3_MIX):
                va, vb, vc, vd = st[a], st[b], st[c], st[d]
                va = (va + vb + m[2 * i]) & low
                vd ^= va
                vd = (vd >> 16 | vd << 16) & low
                vc = (vc + vd) & low
                vb ^= vc
                vb = (vb >> 12 | vb << 20) & low
                va = (va + vb + m[2 * i + 1]) & low
                vd ^= va
                vd = (vd >> 8 | vd << 24) & low
                vc = (vc + vd) & low
                vb ^= vc
                st[a], st[b], st[c], st[d] = va, (vb >> 7 | vb << 25) & low, vc, vd
            m = [m[i] for i in _B3_PERM]
        return [st[i] ^ st[i + 8] for i in range(8)]

    words = chunks.cast("I")
    number = [_lanes(memoryview(struct.pack(f"<{n}I", *(c >> s & _M32 for c in range(counter, counter + n)))).cast("I"))
              for s in (0, 32)]
    cv = [ones * v for v in _B3_IV]
    for block in range(16):
        flags = (block == 0) | (block == 15) << 1
        cv = compress(cv, [_lanes(words[16 * block + w :: 256]) for w in range(16)], number + [ones * 64, ones * flags])
    while n > 1:
        # Each pair of neighbours becomes one parent: the left one's words, then the right one's.
        rows = [memoryview(v.to_bytes(8 * n, "little")).cast("I") for v in cv]
        n //= 2
        ones &= (1 << 64 * n) - 1
        low = ones * _M32
        cv = compress([ones * v for v in _B3_IV], [_lanes(row[at::4]) for at in (0, 2) for row in rows], [0, 0, ones * 64, ones * 4])
    return cv


def blake3_hex(data: bytes) -> str:
    """Compute standard 256-bit unkeyed BLAKE3 digest as 64 lowercase hex characters."""
    cv_stack: list[list[int]] = []
    pos = 0
    chunk_counter = 0
    n = len(data)
    # The root is finished differently, so the last chunk always stays out of this loop.
    size = 4096 if sys.byteorder == "little" else 1
    while n - pos > 1024:
        while n - pos <= 1024 * size:
            size = size // 8 if size > 8 else 1
        if size > 1:
            new_cv = _subtree(memoryview(data)[pos : pos + 1024 * size], chunk_counter)
        else:
            new_cv = _compress(*_chunk_output(data[pos : pos + 1024], chunk_counter))[:8]
        chunk_counter += size
        tc = chunk_counter // size
        while (tc & 1) == 0:
            left = cv_stack.pop()
            new_cv = _compress(_B3_IV, left + new_cv, 0, 64, 4)[:8]
            tc >>= 1
        cv_stack.append(new_cv)
        pos += 1024 * size
    out = _chunk_output(data[pos:], chunk_counter)
    while cv_stack:
        left = cv_stack.pop()
        right = _compress(*out)[:8]
        out = (_B3_IV, left + right, 0, 64, 4)
    root_words = _compress(out[0], out[1], 0, out[3], out[4] | 8)[:8]
    return struct.pack("<8I", *root_words).hex()


def blake3_bytes(data: bytes) -> str:
    return "blake3:" + blake3_hex(data)


_B3SUM_PATH = shutil.which("b3sum")


def blake3_self_test() -> int:
    """The sizes round which the tree changes shape, against the digests b3sum prints."""
    for size, digest in BLAKE3_CASES.items():
        if blake3_hex(bytes(i % 251 for i in range(size))) != digest:
            raise AssertionError(f"self-test blake3: wrong digest for {size} bytes")
    return len(BLAKE3_CASES)


def blake3_file(path: str) -> str:
    if _B3SUM_PATH is not None:
        try:
            proc = subprocess.run(
                [_B3SUM_PATH, "--no-names", path],
                capture_output=True,
                text=True,
                check=False,
                timeout=30,
            )
            hex_out = proc.stdout.strip()
            if proc.returncode == 0 and len(hex_out) == 64 and all(c in "0123456789abcdef" for c in hex_out):
                return "blake3:" + hex_out
        except (OSError, subprocess.SubprocessError):
            pass
    with open(path, "rb") as f:
        return blake3_bytes(f.read())


# ---------------------------------------------------------------------------
# Canonical formatting, host/git helpers, and binary execution wrapper
# ---------------------------------------------------------------------------


def canonical_json(obj: Any) -> str:
    return unicodedata.normalize(
        "NFC", json.dumps(obj, separators=(",", ":"), ensure_ascii=False, allow_nan=False)
    )


# FMT-TESTLOG-1 fixes the key order of these nested objects. The Rust codec
# (fpline-formats testlog.rs, `shape`) puts them in this order before it
# re-encodes a record, so a line written in any other order fails the Rust
# validator's V-20 byte comparison even though every key and value is right.
REFUSAL_KEYS = ("code", "title")
FAULT_KEYS = ("class", "library", "trial", "control")


def wire_ordered(value: Any, keys: tuple[str, ...]) -> Any:
    """Return `value` in wire key order when it has exactly `keys`.

    Anything else comes back unchanged, so the validators still reject it.
    """
    if isinstance(value, dict) and len(value) == len(keys) and set(value) == set(keys):
        return {k: value[k] for k in keys}
    return value


def f64_spelling(number: float) -> str:
    """Spell a finite f64 the way FMT-TESTLOG-1 requires.

    The Rust codec (fpline-formats testlog.rs, typed_value) takes the shorter of `number.to_string()` and
    `format!("{number:e}")`, the plain one on a tie: "-14236", "0.1", "1e16", "1.23e-4". Both use the
    shortest digits that read back to the same bits, as Python's repr does, but repr lays them out
    differently ("-14236.0", "1e-07"), and the Rust validator fails a record spelled that way under V-20.

    When the value lies exactly halfway between two shortest spellings, repr takes the one ending in an even
    digit and Rust takes the upper one: 3835952787705.78125 is "3835952787705.7812" in Python and
    "3835952787705.7813" in Rust. This function follows Rust.
    """
    number = float(number)
    if not math.isfinite(number) or (number == 0.0 and math.copysign(1.0, number) < 0.0):
        raise ValueError(f"f64 {number!r} has no FMT-TESTLOG-1 spelling (V-17)")
    mantissa, _, power = repr(abs(number)).partition("e")
    whole, _, fraction = mantissa.partition(".")
    digits = (whole + fraction).lstrip("0")
    if not digits:
        return "0"
    exponent = int(power or 0) - len(fraction) + len(digits) - len(digits.rstrip("0"))
    digits = digits.rstrip("0")
    # repr's digits are the shortest that read back. If the next spelling up at the same length is exactly as close
    # and also reads back, the value is a tie, and Rust's shortest formatting (core::fmt) takes that upper spelling.
    scale, exact = Fraction(10) ** exponent, Fraction(abs(number))
    upper = (int(digits) + 1) * scale
    if upper - exact == exact - int(digits) * scale and float(upper) == abs(number):
        raised = str(int(digits) + 1)
        exponent += len(raised) - len(raised.rstrip("0"))
        digits = raised.rstrip("0")
    point = len(digits) + exponent
    if exponent >= 0:
        plain = digits + "0" * exponent
    elif point > 0:
        plain = digits[:point] + "." + digits[point:]
    else:
        plain = "0." + "0" * -point + digits
    scientific = digits[0] + ("." + digits[1:] if len(digits) > 1 else "") + "e" + str(point - 1)
    sign = "-" if number < 0 else ""
    return sign + (scientific if len(scientific) < len(plain) else plain)


def typed_f64(number: float) -> dict[str, Any]:
    """An f64 typed value: its FMT-TESTLOG-1 spelling and its big-endian IEEE 754 bits."""
    number = float(number)
    return {"t": "f64", "v": f64_spelling(number), "bits": struct.pack(">d", number).hex()}


def capture_typed_value(value: Any) -> dict[str, Any]:
    """Encode diagnostic JSON fields as FMT-TESTLOG-1 values."""
    if value is None:
        return {"t": "not_run", "reason": "no value in checker output"}
    if isinstance(value, bool):
        return {"t": "bool", "v": value}
    if isinstance(value, int):
        return {"t": "int", "v": str(value)}
    if isinstance(value, str):
        return {"t": "str", "v": value}
    if isinstance(value, dict):
        return {"t": "map", "v": {key: capture_typed_value(value[key]) for key in sorted(value)}}
    if isinstance(value, list):
        return {"t": "list", "v": [capture_typed_value(item) for item in value]}
    # These captures expect integer or textual leaves. Preserve an unexpected JSON
    # number for diagnosis without presenting it as a valid value of either type.
    return {"t": "str", "v": f"unexpected JSON number: {canonical_json(value)}"}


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


def runner_identity(env=None) -> dict[str, Any]:
    env = os.environ if env is None else env
    fields = {
        field: env.get(f"FPLINE_RUNNER_{field.upper()}", "").strip() or "unknown"
        for field in ("model_family", "odr", "operator")
    }
    if env.get("FPLINE_REQUIRE_RUNNER_IDENTITY") == "1" and "unknown" in fields.values():
        raise ValueError("runner identity required: supply FPLINE_RUNNER_MODEL_FAMILY, FPLINE_RUNNER_ODR and FPLINE_RUNNER_OPERATOR")
    return {"t": "map", "v": {field: {"t": "str", "v": value} for field, value in fields.items()}}


CRASH_PACK_UNAVAILABLE = "crash pack could not be persisted"


def crash_pack_path(log_path, run_id: str) -> Path:
    if not RUN_ID_RE.fullmatch(run_id):
        raise ValueError("invalid run ID for crash pack")
    return Path(f"{log_path}.{run_id}.crash_pack.json")


def persist_crash_pack(
    log_path, bead: str, run_id: str, failed_steps, script_path, *, xtask_bin=None, replay_argv=None, records=(),
) -> str | None:
    """Write the crash pack of a failed run. With its records, the pack also holds what the Rust validator replays."""
    path = crash_pack_path(log_path, run_id)
    if replay_argv is None:
        replay_argv = ["bash", os.fspath(script_path)]
        if xtask_bin is not None:
            replay_argv[:0] = ["env", f"XTASK_BIN={xtask_bin}"]
    pack = {
        "bead": bead,
        "failed_steps": failed_steps,
        "reproduce": shlex.join(replay_argv),
        "run_id": run_id,
    }
    if records:
        first = next(i for i, rec in enumerate(records) if rec["verdict"] == "FAIL")
        prefix, manifest = records[:first + 1], records[0]["inputs"]
        recipes = [canonical_json(rec["fault"]) for rec in prefix if rec["fault"] is not None]
        pack.update(
            argvs=[rec["exec"]["argv"] for rec in prefix if rec["exec"] is not None],
            binary_digests={k.removeprefix("bin:"): v for k, v in manifest.items() if k.startswith("bin:")},
            fault_recipe=recipes[-1] if recipes else "none",
            log_prefix=[canonical_json(rec) for rec in prefix],
            manifest=manifest,
            registry_digest=manifest.get("registry", ""),
            schedule_id="none",
            seeds=[canonical_json(rec["seed"]) for rec in prefix],
        )
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as out:
            out.write((canonical_json(pack) + "\n").encode("utf-8"))
        return blake3_file(path)
    except OSError:
        return None


def validate_crash_pack(log_path, end: dict[str, Any], *, cas_crash_pack: bool = False) -> None:
    digest = end["crash_pack"]
    if end["verdict"] != "FAIL":
        if digest is not None:
            raise AssertionError(f"run.end with verdict={end['verdict']} must have crash_pack=null")
    elif digest is None:
        if CRASH_PACK_UNAVAILABLE not in (end["reason"] or ""):
            raise AssertionError("V-21 run.end with crash_pack=null must explain the missing crash pack")
    else:
        if not isinstance(digest, str) or not BLAKE3_RE.fullmatch(digest):
            raise AssertionError("run.end crash_pack must be a blake3 digest")
        if cas_crash_pack:
            return
        if log_path is None:
            raise AssertionError("run.end log path required to validate crash pack")
        try:
            raw = crash_pack_path(log_path, end["run_id"]).read_bytes()
        except OSError as exc:
            raise AssertionError("run.end crash pack does not exist or is unreadable") from exc
        if digest != blake3_bytes(raw):
            raise AssertionError("run.end crash pack digest mismatch")
        try:
            text = raw.decode("utf-8")
            pack = json.loads(text)
            canonical = canonical_json(pack) + "\n"
        except (ValueError, RecursionError) as exc:
            raise AssertionError("run.end crash pack is not valid JSON") from exc
        if not isinstance(pack, dict) or text != canonical:
            raise AssertionError("run.end crash pack must be a canonical JSON object")
        if pack.get("run_id") != end["run_id"]:
            raise AssertionError("run.end crash pack run ID mismatch")
        if pack.get("bead") != end["bead"]:
            raise AssertionError("run.end crash pack bead mismatch")
        if SECRET_RE.search(text):
            raise AssertionError("Secret pattern detected in crash pack (INV-SUB-33)")
        _scan_pack_secrets(pack, "crash_pack")


def ndjson_lines(raw: bytes) -> list[str]:
    if not raw.endswith(b"\n"):
        raise AssertionError("FMT-TESTLOG-1 file must end with LF")
    return [line.decode("utf-8") for line in raw[:-1].split(b"\n")]


def allowlisted_env() -> dict[str, str]:
    out: dict[str, str] = {}
    for key in sorted(os.environ.keys()):
        if key in ("TZ", "LANG") or (
            key.startswith("FPLINE_")
            and not key.startswith("FPLINE_E2E_")
            and not _is_secret_env_key(key)
        ):
            out[key] = os.environ[key]
    return out


ALLOWED_BINARIES = frozenset({
    "xtask", "fpline", "fplined", "fpline-scored", "fpline-units-test", "fpline-money-test",
    "fpline-registry-test", "fpline-object-test",
})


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


def command_failure(proc: subprocess.CompletedProcess[str]) -> str:
    """Keep a failed check's exit status even for a silent command or long UTF-8 output."""
    details = proc.stderr.strip() or proc.stdout.strip() or "no diagnostic output"
    return f"exit {proc.returncode}: {details}".encode("utf-8")[:512].decode("utf-8", "ignore")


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


PLAN_TOOL_TIMEOUT_SECONDS = 120.0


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
        *,
        replay_argv: list[str] | None = None,
    ) -> None:
        self.bead = bead
        self.repo_root = repo_root
        self.script_path = script_path
        self.replay_argv = replay_argv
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
                    "runner": runner_identity(),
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
        idx = len(self.records)
        if not _is_finite_number(elapsed_ms):
            raise AssertionError(f"seq {idx}: invalid elapsed_ms {elapsed_ms!r}")
        sorted_inputs = {k: inputs[k] for k in sorted(inputs.keys())}
        inputs_digest = blake3_bytes(canonical_json(sorted_inputs).encode("utf-8"))
        tagged_seed = seed if seed is not None else {"kind": "none", "value": None}

        rec: dict[str, Any] = {
            "schema": "fpline.testlog/1",
            "ts": utc_now_rfc3339_ms(),
            "run_id": self.run_id,
            "seq": idx,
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
            "refusal": wire_ordered(refusal, REFUSAL_KEYS),
            "fault": wire_ordered(fault, FAULT_KEYS),
            "exec": exec_rec,
            "vt_ns": vt_ns,
            "elapsed_ms": round(max(0.0, elapsed_ms), 3),
            "crash_pack": crash_pack,
        }
        _validate_record_values(rec, idx)
        if count_step:
            if verdict == "PASS":
                self.step_pass += 1
            elif verdict == "FAIL":
                self.step_fail += 1
            elif verdict == "NOT-RUN":
                self.step_not_run += 1
        self.records.append(rec)
        return rec

    def run_plan_tool(
        self, cmd: list[str], bin_name: str, log_path: str, *,
        timeout_s: float = PLAN_TOOL_TIMEOUT_SECONDS,
    ) -> subprocess.CompletedProcess[str]:
        """Run a plan tool and complete a failing receipt before exiting on timeout."""
        started = time.monotonic_ns()
        try:
            return subprocess.run(
                cmd, cwd=self.repo_root, stdin=subprocess.DEVNULL,
                text=True, capture_output=True, timeout=timeout_s,
            )
        except subprocess.TimeoutExpired:
            reason = f"{bin_name} timed out after {timeout_s:g}s"
            self.emit(
                step=f"{bin_name}.timeout", inputs={f"bin:{bin_name}": self.required_bins[bin_name]},
                expected=None, observed={"t": "str", "v": "timeout"}, cmp_op="none",
                verdict="FAIL", decision="none", reason=reason,
                refusal=None, fault=None, exec_rec=None,
                elapsed_ms=(time.monotonic_ns() - started) / 1_000_000.0,
            )
            self.finish_and_write(log_path)
            print(reason, file=sys.stderr)
            raise SystemExit(1) from None

    def finish_and_write(self, log_path: str) -> dict[str, Any]:
        """Append `run.end`, write NDJSON, run strict self-validation, return digests."""
        # emit returns the recorded object to callers. Check it again before publication.
        for idx, record in enumerate(self.records):
            _validate_record_values(record, idx)
        total_ms = (time.monotonic_ns() - self.t_run0) / 1_000_000.0
        total_steps = self.step_pass + self.step_fail + self.step_not_run
        if self.step_fail > 0:
            overall = "FAIL"
        elif self.step_not_run > 0 or self.step_pass == 0:
            overall = "NOT-RUN"
        else:
            overall = "PASS"
        crash_pack = None
        if overall == "PASS":
            end_reason = None
        elif self.step_fail > 0 and self.step_not_run > 0:
            end_reason = f"{self.step_fail} step(s) failed, {self.step_not_run} step(s) not run"
        elif self.step_fail > 0:
            end_reason = f"{self.step_fail} step(s) failed"
        else:
            end_reason = f"{self.step_not_run} step(s) not run"
        if overall == "FAIL":
            crash_pack = persist_crash_pack(
                log_path, self.bead, self.run_id,
                [rec["step"] for rec in self.records if rec["verdict"] != "PASS"],
                self.script_path,
                xtask_bin=os.environ.get("FPLINE_E2E_XTASK_BIN"),
                replay_argv=self.replay_argv,
                records=self.records,
            )
            if crash_pack is None:
                end_reason += f"; {CRASH_PACK_UNAVAILABLE}"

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
            reason=end_reason,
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
            log_path=log_path,
        )
        # The log stays on the machine that ran the driver, often a build worker, so its caller is told which steps
        # did not pass. What was observed stays in the log: some of it may not be shown elsewhere.
        lost = [r for r in self.records if r["step"] not in ("run.start", "run.end") and r["verdict"] != "PASS"]
        for r in lost[:20]:
            print(f"{r['verdict']} {r['step']}: {r['reason']}", file=sys.stderr)
        if len(lost) > 20:
            print(f"and {len(lost) - 20} more steps that did not pass", file=sys.stderr)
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


def _is_finite_number(value: object) -> bool:
    if isinstance(value, int):
        return not isinstance(value, bool)
    return isinstance(value, float) and math.isfinite(value)


def _is_u64_decimal(value: object) -> bool:
    return isinstance(value, str) and bool(U64_DECIMAL_RE.fullmatch(value)) and int(value) < U64_LIMIT


def _validate_seed(seed: Any, idx: int) -> None:
    if not isinstance(seed, dict):
        raise AssertionError(f"seq {idx}: seed must be an object")
    kind = seed.get("kind")
    if not isinstance(kind, str) or kind not in VALID_SEED_KINDS:
        raise AssertionError(f"seq {idx}: invalid seed.kind {kind!r}")
    if "value" not in seed:
        raise AssertionError(f"seq {idx}: seed missing 'value'")
    val = seed["value"]
    if kind == "none":
        if set(seed.keys()) != {"kind", "value"} or val is not None:
            raise AssertionError(f"seq {idx}: seed kind=none requires value=null")
    elif kind == "commitment":
        if set(seed) != {"kind", "value"} or not isinstance(val, str) or not (
            DIGEST_RE.fullmatch(val) or re.fullmatch(r"[0-9a-f]{64}", val)
        ):
            raise AssertionError(f"seq {idx}: V-16 commitment must be a published digest")
    elif kind in ("generator", "lab"):
        allowed = {"kind", "value", "range"} if kind == "generator" else {"kind", "value"}
        if not set(seed).issubset(allowed):
            raise AssertionError(f"seq {idx}: unexpected keys in {kind} seed")
        if not _is_u64_decimal(val):
            raise AssertionError(f"seq {idx}: {kind} seed.value must be u64 decimal string")
        if "range" in seed:
            bounds = seed["range"]
            if not isinstance(bounds, dict) or set(bounds) != {"lo", "hi"}:
                raise AssertionError(f"seq {idx}: generator seed.range must carry lo and hi")
            for key, bound in bounds.items():
                if not _is_u64_decimal(bound):
                    raise AssertionError(f"seq {idx}: generator seed.range.{key} must be u64 decimal string")
            if int(bounds["lo"]) > int(bounds["hi"]):
                raise AssertionError(f"seq {idx}: generator seed.range lo > hi")
    else:
        if set(seed.keys()) != {"kind", "value"} or not isinstance(val, str) or not val:
            raise AssertionError(f"seq {idx}: seed kind={kind} requires string value")


def _validate_typed_value(value: object, location: str, *, expectation: bool = False) -> None:
    if not isinstance(value, dict):
        raise AssertionError(f"{location} must be a tagged typed value")
    tag = value.get("t")
    if not isinstance(tag, str) or tag not in TYPED_VALUE_FIELDS:
        raise AssertionError(f"{location}.t is not a recognized typed value tag: {tag!r}")
    fields = TYPED_VALUE_FIELDS[tag]
    if expectation:
        src_val = value.get("src")
        if not isinstance(src_val, str) or not src_val.strip():
            raise AssertionError(f"{location} must carry non-empty src (V-19)")
        if _is_candidate_expected_src(src_val):
            raise AssertionError(f"{location}.src must not name candidate output: {src_val!r} (V-19)")
    for key, field_type in fields.items():
        if type(value.get(key)) is not field_type:
            raise AssertionError(f"{location}.{key} for {tag} must be {field_type.__name__}")
    required = {"t", *fields}
    if expectation:
        required.add("src")
    if set(value) != required:
        raise AssertionError(f"{location} has unexpected fields for typed {tag}")
    if tag == "list":
        for idx, item in enumerate(value["v"]):
            _validate_typed_value(item, f"{location}.v[{idx}]")
    elif tag == "map":
        for key, item in value["v"].items():
            _validate_typed_value(item, f"{location}.v.{key}")
    elif tag == "interval":
        for key in ("lo", "hi"):
            _validate_typed_value(value[key], f"{location}.{key}")
    elif tag == "int":
        if not INT_CANON_RE.fullmatch(value["v"]):
            raise AssertionError(f"{location}.v for int must be canonical integer string: {value['v']!r}")
    elif tag == "exact":
        if not INT_CANON_RE.fullmatch(value["v"]):
            raise AssertionError(f"{location}.v for exact must be canonical integer string: {value['v']!r}")
        if not (0 <= value["scale"] <= 38):
            raise AssertionError(f"{location}.scale for exact must be in 0..=38")
        if not value["kind"] or not value["basis"]:
            raise AssertionError(f"{location} for exact requires non-empty kind and basis")
    elif tag == "f64":
        try:
            number = float(value["v"])
        except ValueError as exc:
            raise AssertionError(f"{location}.v for f64 must be finite") from exc
        if not math.isfinite(number):
            raise AssertionError(f"{location}.v for f64 must be finite")
        bits = value["bits"]
        if not HEX16_RE.fullmatch(bits):
            raise AssertionError(f"{location}.bits for f64 must be 16 lowercase hex chars")
        if bits == "8000000000000000" or (number == 0.0 and math.copysign(1.0, number) < 0.0):
            raise AssertionError(f"{location} forbids negative zero -0.0 (V-17)")
        actual_bits = struct.pack(">d", number).hex()
        if actual_bits != bits:
            raise AssertionError(f"{location}.bits {bits!r} disagrees with parsed f64 bits {actual_bits!r}")
        if value["v"] != f64_spelling(number):
            raise AssertionError(
                f"{location}.v {value['v']!r} is a non-canonical f64 spelling (expected {f64_spelling(number)!r}; V-20)"
            )
    elif tag == "inf":
        if value["sign"] not in ("+", "-"):
            raise AssertionError(f"{location}.sign for inf must be '+' or '-'")
    elif tag == "digest":
        if not DIGEST_RE.fullmatch(value["v"]):
            raise AssertionError(f"{location}.v for digest must be valid blake3/sha256 digest")
    elif tag == "refusal":
        if not REFUSAL_CODE_RE.fullmatch(value["code"]) or not value["title"]:
            raise AssertionError(f"{location} for refusal requires canonical code and non-empty title")
    elif tag == "enum":
        if not value["of"] or not value["v"]:
            raise AssertionError(f"{location} for enum requires non-empty of and v")
    elif tag == "counts":
        for ck in ("n", "pass", "fail", "not_run"):
            if not _is_u64_decimal(value[ck]):
                raise AssertionError(f"{location}.{ck} for counts must be u64 decimal string")
        if not location.endswith("run.end.observed") and int(value["n"]) != int(value["pass"]) + int(value["fail"]) + int(value["not_run"]):
            raise AssertionError(f"{location} counts n != pass + fail + not_run")
    elif tag == "not_run":
        if not value["reason"]:
            raise AssertionError(f"{location}.reason for not_run must be non-empty")
    elif tag == "redacted":
        if not BLAKE3_RE.fullmatch(value["digest"]) or not value["lane"]:
            raise AssertionError(f"{location} for redacted requires blake3 digest and non-empty lane")


def _validate_record_values(record: dict[str, Any], idx: int) -> None:
    seq = record["seq"]
    if type(seq) is not int or not 0 <= seq < U64_LIMIT:
        raise AssertionError(f"seq {idx}: seq must be an unsigned 64-bit integer, got {seq!r}")
    if seq != idx:
        raise AssertionError(f"seq {idx}: V-04 non-contiguous seq {seq!r}")
    _validate_seed(record["seed"], idx)
    elapsed_ms = record["elapsed_ms"]
    if not _is_finite_number(elapsed_ms) or elapsed_ms < 0:
        raise AssertionError(f"seq {idx}: invalid elapsed_ms {elapsed_ms!r}")
    for field in ("expected", "observed"):
        if record[field] is not None:
            location = f"seq {idx}: {record['step']}.{field}"
            _validate_typed_value(record[field], location, expectation=field == "expected")


def _validate_refusal(refusal: Any, idx: int) -> None:
    if refusal is None:
        return
    if not isinstance(refusal, dict) or set(refusal.keys()) != {"code", "title"}:
        raise AssertionError(f"seq {idx}: refusal must be null or {{code, title}}")
    if not isinstance(refusal["code"], str) or not REFUSAL_CODE_RE.match(refusal["code"]):
        raise AssertionError(f"seq {idx}: invalid refusal code {refusal['code']!r}")
    if not isinstance(refusal["title"], str) or not refusal["title"]:
        raise AssertionError(f"seq {idx}: refusal.title must be non-empty string")


def _validate_fault(fault: Any, step: str, idx: int, decision: str = "") -> None:
    if fault is None:
        if step.startswith(("mutation.", "fault.", "mutate.", "inject.")) or decision in ("caught", "missed"):
            raise AssertionError(f"seq {idx}: mutation/fault step {step!r} (decision={decision!r}) must carry non-null fault")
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


def validate_exec(exec_rec: Any, expected_bin_digests: dict[str, str], idx: int) -> None:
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
    if not isinstance(bname, str) or not bname or bname not in expected_bin_digests:
        raise AssertionError(f"seq {idx}: exec.bin has no known run.start pin")
    if not isinstance(bdig, str) or not BLAKE3_RE.fullmatch(bdig):
        raise AssertionError(f"seq {idx}: exec.bin_digest must be blake3 digest")
    if bdig != expected_bin_digests[bname]:
        raise AssertionError(f"seq {idx}: V-12 exec.bin_digest mismatch against run.start inputs")
    outcome = exec_rec["outcome"]
    if not isinstance(outcome, str) or outcome not in VALID_EXEC_OUTCOMES:
        raise AssertionError(f"seq {idx}: invalid exec.outcome {outcome!r}")
    exit_code = exec_rec["exit"]
    signal = exec_rec["signal"]
    if exit_code is not None and (type(exit_code) is not int or exit_code < 0):
        raise AssertionError(f"seq {idx}: exec.exit must be non-negative int or null")
    if signal is not None and (type(signal) is not int or signal <= 0):
        raise AssertionError(f"seq {idx}: exec.signal must be positive int or null")
    if exit_code is not None and signal is not None:
        raise AssertionError(f"seq {idx}: exec.exit and exec.signal cannot both be set")
    argv = exec_rec["argv"]
    if not isinstance(argv, list) or not all(isinstance(a, str) for a in argv):
        raise AssertionError(f"seq {idx}: exec.argv must be a list of strings")
    env_map = exec_rec["env"]
    if not isinstance(env_map, dict) or list(env_map.keys()) != sorted(env_map.keys()):
        raise AssertionError(f"seq {idx}: exec.env must be a key-sorted object")
    for ek, ev in env_map.items():
        if not isinstance(ek, str) or not isinstance(ev, str):
            raise AssertionError(f"seq {idx}: exec.env entries must be strings")
        if _is_secret_env_key(ek):
            raise AssertionError(f"seq {idx}: V-14 secret-named exec.env key {ek!r} forbidden (INV-SUB-33)")
        if ek not in ("TZ", "LANG") and not ek.startswith("FPLINE_"):
            raise AssertionError(f"seq {idx}: disallowed exec.env key {ek!r}")
    certs = exec_rec["certs"]
    if not isinstance(certs, list) or not all(isinstance(c, str) and c for c in certs):
        raise AssertionError(f"seq {idx}: exec.certs must be a list of non-empty strings")
    for ak in ("anchor_before", "anchor_after"):
        av = exec_rec[ak]
        if av is not None and (not isinstance(av, str) or not av):
            raise AssertionError(f"seq {idx}: exec.{ak} must be null or non-empty string")
    if outcome == "exit_no_envelope" and exit_code is None:
        raise AssertionError(f"seq {idx}: exit_no_envelope requires an exit code")
    if outcome == "signal" and signal is None:
        raise AssertionError(f"seq {idx}: signal requires a signal number")
    env_dig = exec_rec["envelope_digest"]
    env_ev = exec_rec["envelope_event"]
    if outcome == "envelope":
        if exit_code is None:
            raise AssertionError(f"seq {idx}: envelope outcome requires an exit code (V-13)")
        if not isinstance(env_dig, str) or not BLAKE3_RE.fullmatch(env_dig):
            raise AssertionError(f"seq {idx}: envelope outcome requires blake3 envelope_digest (V-13)")
        if env_ev not in ("result", "refusal"):
            raise AssertionError(f"seq {idx}: envelope outcome requires envelope_event result|refusal (V-13)")
        # §44.2 gives usage errors exit 2 and a parser family of refusals, but none is registered. Until one is, the command
        # line reports them as a result, `faceplate.diagnostic`.
        usage = exit_code == 2 and exec_rec["bin"] == "fpline"
        if (env_ev == "result" and exit_code != 0 and not usage) or (env_ev == "refusal" and not 2 <= exit_code <= 9):
            raise AssertionError(f"seq {idx}: V-13 {env_ev} envelope disagrees with exit {exit_code}")
    elif env_dig is not None or env_ev is not None:
        raise AssertionError(f"seq {idx}: non-envelope outcome {outcome!r} forbids envelope_digest/envelope_event (V-13)")


def validate_fault_against_library(
    fault: dict[str, Any],
    fault_library: dict[str, Any],
    run_start_library: str | None,
    idx: int,
) -> None:
    """BD-042 / BD-043 rule V-10 cross-check of a `fault` record against a pre-registered FaultLibrary."""
    expected_digest = fault_library.get("library_digest")
    if not isinstance(expected_digest, str) or not DIGEST_RE.match(expected_digest):
        raise AssertionError("V-10: fault_library manifest missing valid library_digest")
    if run_start_library is not None and run_start_library != expected_digest:
        raise AssertionError(
            f"seq {idx}: V-10 run.start.inputs.mutation_library {run_start_library!r} != library_digest {expected_digest!r}"
        )
    if fault["library"] != expected_digest:
        raise AssertionError(
            f"seq {idx}: V-10 fault.library {fault['library']!r} != registered library_digest {expected_digest!r}"
        )
    classes = fault_library.get("classes")
    if not isinstance(classes, dict) or fault["class"] not in classes:
        raise AssertionError(f"seq {idx}: V-10 unknown fault.class {fault['class']!r}")
    entry = classes[fault["class"]]
    if not isinstance(entry, dict):
        raise AssertionError(f"seq {idx}: V-10 malformed class entry for {fault['class']!r}")
    trials = entry.get("trials")
    if isinstance(trials, bool) or not isinstance(trials, int) or trials <= 0:
        raise AssertionError(f"seq {idx}: V-10 invalid trials count for {fault['class']!r}")
    trial_idx = fault.get("trial")
    if isinstance(trial_idx, bool) or not isinstance(trial_idx, int) or not (0 <= trial_idx < trials):
        raise AssertionError(
            f"seq {idx}: V-10 fault.trial {trial_idx!r} out of range 0..{trials} for {fault['class']!r}"
        )
    controls = entry.get("controls")
    if not isinstance(controls, list) or not all(isinstance(c, str) for c in controls):
        raise AssertionError(f"seq {idx}: V-10 invalid controls list for {fault['class']!r}")
    if fault["control"] != "missed" and fault["control"] not in controls:
        raise AssertionError(
            f"seq {idx}: V-10 unregistered fault.control {fault['control']!r} for {fault['class']!r}"
        )


class TestlogRegistries:
    """Verifier inputs for scripts with access to the project's TOML registries."""

    def __init__(self, directory: Path, *, extra_tolerance_ids: frozenset[str] = frozenset()):
        import tomllib

        def read(name):
            with (directory / name).open("rb") as source:
                return tomllib.load(source)

        gates = read("gates.toml")
        self.gates = {name: g["id"] for g in gates["gate"] for name in (g["id"], *g["aliases"])}
        self.stages: dict[str, list[str]] = {}
        for row in gates["stage"]:
            self.stages.setdefault(row["gate_id"], []).append(row["stage"])
        self.tolerances = {r["id"] for r in read("tolerances.toml")["tolerances"]} | extra_tolerance_ids
        self.refusals = {r["id"]: r for r in read("refusals.toml")["refusal"]}

    @staticmethod
    def _matches(pattern: str, stage: str) -> bool:
        if not stage or re.search(r"[<>\x00-\x20\x7f]", stage):
            return False
        parts, actual = pattern.split("/"), stage.split("/")
        return len(parts) == len(actual) and all(
            (bool(value) and value != "." and ".." not in value)
            if re.fullmatch(r"<[^<>]+>", part) else part == value
            for part, value in zip(parts, actual)
        )

    def check(self, obj: dict[str, Any], idx: int) -> None:
        if obj["gate"] is not None:
            gate = obj["gate"]
            if not isinstance(gate, str) or gate not in self.gates:
                raise AssertionError(f"seq {idx}: V-07 unknown gate")
            canon, stage = self.gates[gate], obj["stage"]
            declared = self.stages.get(canon, [])
            if stage is None and len(declared) > 1:
                raise AssertionError(f"seq {idx}: V-07 missing stage for {canon}")
            if stage is not None and not (isinstance(stage, str) and any(
                self._matches(pattern, stage) or self._matches(pattern.removeprefix(canon + "/"), stage)
                for pattern in declared
            )):
                raise AssertionError(f"seq {idx}: V-07 invalid stage for {canon}")
        if obj["cmp"] == "tol" and obj["tolerance_id"] not in self.tolerances:
            raise AssertionError(f"seq {idx}: V-08 FPLINE-REF-187 unknown tolerance")
        refusal = obj["refusal"]
        if refusal is not None:
            row = self.refusals.get(refusal["code"])
            if row is None or row["name"] != refusal["title"]:
                raise AssertionError(f"seq {idx}: V-09 unknown, retired or mismatched refusal")
            execution = obj["exec"]
            if execution and execution["envelope_event"] == "refusal":
                expected_exit = 8 if row["exit"] == "0/8" else row["exit"]
                if execution["exit"] != expected_exit:
                    raise AssertionError(f"seq {idx}: V-13 refusal exit disagrees with registry")


def validate_log_bytes(
    disk_bytes: bytes,
    *,
    expected_bead: str,
    expected_bin_digests: dict[str, str],
    log_path=None,
    fault_library: dict[str, Any] | None = None,
    cas_crash_pack: bool = False,
    require_exec_steps: frozenset[str] = frozenset(),
    require_fault_steps: frozenset[str] = frozenset(),
    registries: TestlogRegistries | None = None,
    canaries: frozenset[str] = frozenset(),
) -> tuple[str, str]:
    """Validate raw FMT-TESTLOG-1 bytes and return `(log_digest, trace_digest)`."""
    if disk_bytes.startswith(b"\xef\xbb\xbf"):
        raise AssertionError("UTF-8 BOM is forbidden in FMT-TESTLOG-1")
    text = disk_bytes.decode("utf-8")
    if SECRET_RE.search(text):
        raise AssertionError("Secret pattern detected in test log (INV-SUB-33)")
    markers = [canonical_json(token)[1:-1] for token in canaries if token]

    raw_lines = ndjson_lines(disk_bytes)
    if len(raw_lines) < 3:
        raise AssertionError("V-05 FMT-TESTLOG-1 log must have run.start, >=1 step, and run.end")

    seen_run_id: str | None = None
    trace_lines: list[str] = []
    parsed_records: list[dict[str, Any]] = []
    interior_pass = 0
    interior_fail = 0
    interior_not_run = 0
    last_idx = len(raw_lines) - 1
    missing_exec = set(require_exec_steps)
    missing_fault = set(require_fault_steps)

    for idx, raw_line in enumerate(raw_lines):
        obj = json.loads(raw_line)
        if not isinstance(obj, dict):
            raise AssertionError(f"seq {idx}: log record must be a JSON object")
        parsed_records.append(obj)
        if list(obj.keys()) != CANONICAL_KEYS:
            raise AssertionError(f"seq {idx}: V-01 canonical 24-key order/set mismatch: {list(obj.keys())}")
        _validate_record_values(obj, idx)
        try:
            canonical = canonical_json(obj)
        except ValueError as exc:
            raise AssertionError(f"seq {idx}: JSON numbers must be finite") from exc
        if raw_line != canonical:
            raise AssertionError(f"seq {idx}: line is not canonical JSON (V-20)")
        if any(marker in raw_line for marker in markers):
            raise AssertionError(f"seq {idx}: V-15 non-public canary in test log")
        if obj["schema"] != "fpline.testlog/1":
            raise AssertionError(f"seq {idx}: V-03 bad schema {obj['schema']!r}")
        if not isinstance(obj["ts"], str) or not TS_RE.match(obj["ts"]):
            raise AssertionError(f"seq {idx}: V-02 bad ts {obj['ts']!r}")
        try:
            datetime.datetime.strptime(obj["ts"][:19], "%Y-%m-%dT%H:%M:%S")
        except ValueError as exc:
            raise AssertionError(f"seq {idx}: invalid calendar ts {obj['ts']!r}") from exc
        if not isinstance(obj["run_id"], str) or not RUN_ID_RE.match(obj["run_id"]):
            raise AssertionError(f"seq {idx}: bad run_id {obj['run_id']!r}")
        if seen_run_id is None:
            seen_run_id = obj["run_id"]
        elif obj["run_id"] != seen_run_id:
            raise AssertionError(f"seq {idx}: V-06 run_id changed mid-log")
        if obj["bead"] != expected_bead or not BEAD_RE.match(obj["bead"]):
            raise AssertionError(f"seq {idx}: bad bead {obj['bead']!r}")
        if obj["gate"] is None and obj["stage"] is not None:
            raise AssertionError(f"seq {idx}: stage must be null when gate is null")
        if not isinstance(obj["step"], str) or not STEP_RE.match(obj["step"]):
            raise AssertionError(f"seq {idx}: bad step {obj['step']!r}")
        if "seed_commitment" in obj:
            raise AssertionError(f"seq {idx}: forbidden top-level seed_commitment key")

        inputs = obj["inputs"]
        if not isinstance(inputs, dict) or list(inputs.keys()) != sorted(inputs.keys()):
            raise AssertionError(f"seq {idx}: inputs must be a key-sorted object")
        for role, dig in inputs.items():
            if not isinstance(dig, str) or not DIGEST_RE.match(dig):
                raise AssertionError(f"seq {idx}: invalid digest for input {role!r}: {dig!r}")
        if idx == 0:
            for name, digest in expected_bin_digests.items():
                if inputs.get(f"bin:{name}") != digest:
                    raise AssertionError(f"seq 0: missing or mismatched run.start pin for {name!r}")
        exp_in_dig = blake3_bytes(canonical_json(inputs).encode("utf-8"))
        if obj["inputs_digest"] != exp_in_dig:
            raise AssertionError(f"seq {idx}: V-18 inputs_digest mismatch")

        if obj["expected"] is not None:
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
        if obj["verdict"] in ("FAIL", "NOT-RUN"):
            rs = obj["reason"]
            if not isinstance(rs, str) or not rs or len(rs.encode("utf-8")) > 512:
                raise AssertionError(f"seq {idx}: {obj['verdict']} requires non-empty reason <= 512 bytes")
        if obj["verdict"] != "NOT-RUN" and obj["observed"] is None:
            raise AssertionError(f"seq {idx}: observed may only be null on NOT-RUN")

        if 0 < idx < last_idx:
            if obj["step"] in ("run.start", "run.end"):
                raise AssertionError(f"seq {idx}: unexpected bracket step {obj['step']!r} in interior")
            missing_exec.discard(obj["step"])
            missing_fault.discard(obj["step"])
            if obj["step"] in require_fault_steps and obj["fault"] is None:
                raise AssertionError(f"seq {idx}: V-10 step {obj['step']!r} requires a fault record")
            if obj["step"] in require_exec_steps and obj["exec"] is None:
                raise AssertionError(f"seq {idx}: V-11 step {obj['step']!r} requires an exec record")
            if obj["verdict"] == "PASS":
                interior_pass += 1
            elif obj["verdict"] == "FAIL":
                interior_fail += 1
            elif obj["verdict"] == "NOT-RUN":
                interior_not_run += 1

        dec = obj["decision"]
        if not isinstance(dec, str) or (dec not in VALID_DECISIONS and not DECISION_WORD_RE.match(dec)):
            raise AssertionError(f"seq {idx}: invalid decision {dec!r}")

        _validate_refusal(obj["refusal"], idx)
        _validate_fault(obj["fault"], obj["step"], idx, dec)
        if obj["fault"] is not None:
            flt_ctrl = obj["fault"]["control"]
            if obj["verdict"] == "PASS" and flt_ctrl == "missed" and not (
                obj["step"].startswith("replay.") and dec == "failure_reproduced_exact"
            ):
                raise AssertionError(f"seq {idx}: PASS verdict cannot carry fault.control='missed'")
            if dec == "missed" and (flt_ctrl != "missed" or obj["verdict"] != "FAIL"):
                raise AssertionError(f"seq {idx}: decision='missed' requires fault.control='missed' and verdict='FAIL'")
            rs_lib = parsed_records[0]["inputs"].get("mutation_library")
            if rs_lib != obj["fault"]["library"] or not BLAKE3_RE.fullmatch(rs_lib):
                raise AssertionError(f"seq {idx}: V-10 fault.library must match run.start.inputs.mutation_library")
            if fault_library is not None:
                validate_fault_against_library(obj["fault"], fault_library, rs_lib, idx)
        if obj["step"].startswith("exec.") and obj["exec"] is None:
            raise AssertionError(f"seq {idx}: V-11 exec.* step {obj['step']!r} requires non-null exec record")
        validate_exec(obj["exec"], expected_bin_digests, idx)
        execution = obj["exec"]
        if execution is not None:
            if execution["outcome"] == "envelope" and (
                (execution["envelope_event"] == "refusal") != (obj["refusal"] is not None)
            ):
                raise AssertionError(f"seq {idx}: V-13 envelope event disagrees with refusal record")
            if execution["outcome"] == "indeterminate_write" and dec == "none":
                raise AssertionError(f"seq {idx}: V-13 indeterminate write requires a decision")
        if registries is not None:
            registries.check(obj, idx)

        if obj["vt_ns"] is not None and not _is_u64_decimal(obj["vt_ns"]):
            raise AssertionError(f"seq {idx}: vt_ns must be null or u64 decimal string (V-17)")

        # Build canonical trace representation (strip volatile fields)
        tr = {k: v for k, v in obj.items() if k not in ("ts", "run_id", "elapsed_ms", "crash_pack")}
        if idx == 0 and isinstance(tr.get("observed"), dict) and isinstance(tr["observed"].get("v"), dict):
            obs_copy = dict(tr["observed"])
            obs_copy["v"] = {
                k: v for k, v in obs_copy["v"].items() if k not in ("host", "runner")
            }
            tr["observed"] = obs_copy
        trace_lines.append(canonical_json(tr))

    first = parsed_records[0]
    last = parsed_records[-1]
    if first["step"] != "run.start":
        raise AssertionError("first record must be run.start (V-05)")
    if first["verdict"] != "PASS":
        raise AssertionError(f"run.start verdict must be PASS, got {first['verdict']!r} (V-05)")
    for req_in in ("commit", "stack_lock", "registry", "fixtures"):
        if req_in not in first["inputs"]:
            raise AssertionError(f"run.start.inputs missing required key {req_in!r}")
    if last["step"] != "run.end":
        raise AssertionError("last record must be run.end (V-05)")
    if missing_fault:
        raise AssertionError(f"seq {last_idx}: V-10 missing required fault steps {sorted(missing_fault)}")
    if missing_exec:
        raise AssertionError(f"seq {last_idx}: V-11 missing required binary steps {sorted(missing_exec)}")
    if not isinstance(last["observed"], dict) or last["observed"].get("t") != "counts":
        raise AssertionError("run.end.observed must be typed counts")

    def _req_count(key: str) -> int:
        raw = last["observed"].get(key)
        if not isinstance(raw, str) or not raw.isdigit():
            raise AssertionError(f"run.end.observed.{key} must be a u64 decimal string, got {raw!r}")
        return int(raw)

    cnt_n = _req_count("n")
    cnt_pass = _req_count("pass")
    cnt_fail = _req_count("fail")
    cnt_not_run = _req_count("not_run")

    expected_steps = len(raw_lines) - 2
    if cnt_n != expected_steps:
        raise AssertionError(f"V-22 run.end counts.n ({cnt_n}) mismatch against step count ({expected_steps})")
    if cnt_pass != interior_pass:
        raise AssertionError(
            f"run.end counts.pass ({cnt_pass}) mismatch against interior PASS steps ({interior_pass})"
        )
    if cnt_fail != interior_fail:
        raise AssertionError(
            f"run.end counts.fail ({cnt_fail}) mismatch against interior FAIL steps ({interior_fail})"
        )
    if cnt_not_run != interior_not_run:
        raise AssertionError(
            f"run.end counts.not_run ({cnt_not_run}) mismatch against interior NOT-RUN steps ({interior_not_run})"
        )
    if cnt_n != cnt_pass + cnt_fail + cnt_not_run:
        raise AssertionError(
            f"run.end counts.n ({cnt_n}) != pass ({cnt_pass}) + fail ({cnt_fail}) + not_run ({cnt_not_run})"
        )

    if last["verdict"] == "PASS":
        if interior_pass == 0 or cnt_pass == 0:
            raise AssertionError("run.end verdict=PASS requires pass > 0")
        if interior_fail > 0 or cnt_fail > 0:
            raise AssertionError(
                f"run.end verdict=PASS forbidden when any interior step is FAIL (fail={interior_fail})"
            )
        if interior_not_run > 0 or cnt_not_run > 0:
            raise AssertionError(
                f"run.end verdict=PASS forbidden when any interior step is NOT-RUN (not_run={interior_not_run})"
            )
        if interior_pass != expected_steps:
            raise AssertionError(
                f"run.end verdict=PASS requires every interior step to be PASS ({interior_pass}/{expected_steps})"
            )
    elif last["verdict"] == "FAIL":
        if interior_fail == 0:
            raise AssertionError("run.end verdict=FAIL requires at least one FAIL interior step")
    elif last["verdict"] == "NOT-RUN":
        if interior_fail > 0:
            raise AssertionError(
                f"run.end verdict=NOT-RUN forbidden when any interior step is FAIL (fail={interior_fail})"
            )
        if interior_not_run == 0:
            raise AssertionError("run.end verdict=NOT-RUN requires at least one NOT-RUN interior step")

    validate_crash_pack(log_path, last, cas_crash_pack=cas_crash_pack)
    log_digest = blake3_bytes(disk_bytes)
    trace_digest = blake3_bytes(("\n".join(trace_lines) + "\n").encode("utf-8"))
    return log_digest, trace_digest


def _build_synthetic_log(
    step_specs: list[tuple[str, str]],
    *,
    end_verdict: str,
    end_counts: dict[str, Any],
    end_reason: str | None = None,
    end_crash_pack: str | None = None,
) -> bytes:
    """Build a canonical FMT-TESTLOG-1 NDJSON byte buffer for validator self-tests."""
    d_commit = blake3_bytes(b"commit")
    d_lock = blake3_bytes(b"stack_lock")
    d_reg = blake3_bytes(b"registry")
    d_fix = blake3_bytes(b"fixtures")
    start_inputs = {
        "commit": d_commit,
        "fixtures": d_fix,
        "registry": d_reg,
        "stack_lock": d_lock,
    }
    run_id = "0194b8c0-0000-7000-8000-000000000001"
    ts = "2026-11-30T00:00:00.000Z"

    def make_rec(
        seq: int,
        step: str,
        inputs: dict[str, str],
        expected: Any,
        observed: Any,
        cmp_op: str,
        verdict: str,
        decision: str,
        reason: str | None,
        crash_pack: str | None = None,
    ) -> dict[str, Any]:
        s_in = {k: inputs[k] for k in sorted(inputs.keys())}
        return {
            "schema": "fpline.testlog/1",
            "ts": ts,
            "run_id": run_id,
            "seq": seq,
            "bead": "BD-001",
            "gate": None,
            "stage": None,
            "step": step,
            "seed": {"kind": "none", "value": None},
            "inputs": s_in,
            "inputs_digest": blake3_bytes(canonical_json(s_in).encode("utf-8")),
            "expected": expected,
            "observed": observed,
            "cmp": cmp_op,
            "tolerance_id": None,
            "verdict": verdict,
            "decision": decision,
            "reason": reason,
            "refusal": None,
            "fault": None,
            "exec": None,
            "vt_ns": None,
            "elapsed_ms": 0.1,
            "crash_pack": crash_pack,
        }

    records: list[dict[str, Any]] = [
        make_rec(
            0,
            "run.start",
            start_inputs,
            None,
            {"t": "map", "v": {"profile": {"t": "str", "v": "m0"}}},
            "none",
            "PASS",
            "none",
            None,
        )
    ]
    for idx, (step_name, verdict) in enumerate(step_specs, start=1):
        obs = None if verdict == "NOT-RUN" else {"t": "int", "v": "1"}
        reason = None if verdict == "PASS" else f"synthetic {verdict}"
        records.append(
            make_rec(
                idx,
                step_name,
                {"fixtures": d_fix},
                {"t": "int", "v": "1", "src": "spec:self-test"},
                obs,
                "eq",
                verdict,
                "accepted" if verdict == "PASS" else "refused",
                reason,
            )
        )
    records.append(
        make_rec(
            len(records),
            "run.end",
            {},
            None,
            end_counts,
            "none",
            end_verdict,
            "none",
            end_reason,
            crash_pack=end_crash_pack,
        )
    )
    return ("\n".join(canonical_json(r) for r in records) + "\n").encode("utf-8")


def run_self_test() -> dict[str, int]:
    """Positive and negative self-tests for validate_log_bytes (REVIEW-falsepass-2 S1)."""
    valid_crash = blake3_bytes(b"crash-pack")
    passed = 0

    def expect_accept(label: str, raw: bytes, *, log_path=None) -> None:
        nonlocal passed
        validate_log_bytes(raw, expected_bead="BD-001", expected_bin_digests={}, log_path=log_path)
        passed += 1

    def expect_reject(label: str, raw: bytes, expected_substr: str) -> None:
        nonlocal passed
        try:
            validate_log_bytes(raw, expected_bead="BD-001", expected_bin_digests={})
        except AssertionError as exc:
            msg = str(exc)
            if expected_substr not in msg:
                raise AssertionError(
                    f"self-test {label!r}: expected diagnostic containing {expected_substr!r}, got {msg!r}"
                ) from exc
            passed += 1
            return
        raise AssertionError(f"self-test {label!r}: validate_log_bytes falsely accepted invalid log")

    # Positive baselines: valid PASS, valid FAIL (with crash_pack), valid NOT-RUN.
    expect_accept(
        "valid_pass",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "PASS")],
            end_verdict="PASS",
            end_counts={"t": "counts", "n": "2", "pass": "2", "fail": "0", "not_run": "0"},
        ),
    )
    with tempfile.TemporaryDirectory() as scratch:
        log_path = Path(scratch) / "run.ndjson"
        run_id = "0194b8c0-0000-7000-8000-000000000001"
        pin = persist_crash_pack(log_path, "BD-001", run_id, ["step.two"], "test.sh")
        assert pin is not None
        expect_accept(
            "valid_fail",
            _build_synthetic_log(
                [("step.one", "PASS"), ("step.two", "FAIL")],
                end_verdict="FAIL",
                end_counts={"t": "counts", "n": "2", "pass": "1", "fail": "1", "not_run": "0"},
                end_reason="1 step(s) failed",
                end_crash_pack=pin,
            ),
            log_path=log_path,
        )
    expect_accept(
        "valid_not_run",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "NOT-RUN")],
            end_verdict="NOT-RUN",
            end_counts={"t": "counts", "n": "2", "pass": "1", "fail": "0", "not_run": "1"},
            end_reason="1 step(s) not run",
        ),
    )

    # Negatives: one isolated fault per guard with exact diagnostic substring assertions.
    expect_reject(
        "interior_bracket_step",
        _build_synthetic_log(
            [("step.one", "PASS"), ("run.end", "PASS")],
            end_verdict="PASS",
            end_counts={"t": "counts", "n": "2", "pass": "2", "fail": "0", "not_run": "0"},
        ),
        "unexpected bracket step",
    )
    expect_reject(
        "missing_not_run_count",
        _build_synthetic_log(
            [("step.one", "PASS")],
            end_verdict="PASS",
            end_counts={"t": "counts", "n": "1", "pass": "1", "fail": "0"},
        ),
        "run.end.observed.not_run",
    )
    expect_reject(
        "counts_pass_mismatch",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "PASS")],
            end_verdict="PASS",
            end_counts={"t": "counts", "n": "2", "pass": "1", "fail": "0", "not_run": "0"},
        ),
        "counts.pass",
    )
    expect_reject(
        "counts_fail_mismatch",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "FAIL")],
            end_verdict="FAIL",
            end_counts={"t": "counts", "n": "2", "pass": "1", "fail": "0", "not_run": "0"},
            end_reason="1 step(s) failed",
            end_crash_pack=valid_crash,
        ),
        "counts.fail",
    )
    expect_reject(
        "counts_not_run_mismatch",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "NOT-RUN")],
            end_verdict="NOT-RUN",
            end_counts={"t": "counts", "n": "2", "pass": "1", "fail": "0", "not_run": "0"},
            end_reason="1 step(s) not run",
        ),
        "counts.not_run",
    )
    expect_reject(
        "false_pass_all_not_run_zero_pass",
        _build_synthetic_log(
            [("step.one", "NOT-RUN"), ("step.two", "NOT-RUN")],
            end_verdict="PASS",
            end_counts={"t": "counts", "n": "2", "pass": "0", "fail": "0", "not_run": "2"},
        ),
        "pass > 0",
    )
    expect_reject(
        "false_pass_with_interior_not_run",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "NOT-RUN")],
            end_verdict="PASS",
            end_counts={"t": "counts", "n": "2", "pass": "1", "fail": "0", "not_run": "1"},
        ),
        "interior step is NOT-RUN",
    )
    expect_reject(
        "false_pass_with_interior_fail",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "FAIL")],
            end_verdict="PASS",
            end_counts={"t": "counts", "n": "2", "pass": "1", "fail": "1", "not_run": "0"},
        ),
        "interior step is FAIL",
    )
    expect_reject(
        "not_run_hiding_fail",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "FAIL"), ("step.three", "NOT-RUN")],
            end_verdict="NOT-RUN",
            end_counts={"t": "counts", "n": "3", "pass": "1", "fail": "1", "not_run": "1"},
            end_reason="1 step(s) failed, 1 step(s) not run",
        ),
        "verdict=NOT-RUN forbidden when any interior step is FAIL",
    )
    expect_reject(
        "not_run_without_not_run_step",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "PASS")],
            end_verdict="NOT-RUN",
            end_counts={"t": "counts", "n": "2", "pass": "2", "fail": "0", "not_run": "0"},
            end_reason="0 step(s) not run",
        ),
        "requires at least one NOT-RUN interior step",
    )
    expect_reject(
        "fail_without_fail_step",
        _build_synthetic_log(
            [("step.one", "PASS"), ("step.two", "PASS")],
            end_verdict="FAIL",
            end_counts={"t": "counts", "n": "2", "pass": "2", "fail": "0", "not_run": "0"},
            end_reason="0 step(s) failed",
            end_crash_pack=valid_crash,
        ),
        "requires at least one FAIL interior step",
    )
    return {
        "cases_passed": passed,
        "blake3_cases_passed": blake3_self_test(),
        "evidence_cases_passed": evidence_self_test(),
        "wire_value_cases_passed": wire_value_self_test(),
        "f64_spelling_cases_passed": f64_spelling_self_test(),
        "shared_map_cases_passed": shared_map_self_test(),
        "golden_cases_passed": golden_self_test(),
        "command_failure_cases_passed": command_failure_self_test(),
    }


def command_failure_self_test() -> int:
    # A failed assertion can also follow a successful process with wrong output.
    silent = subprocess.CompletedProcess(["xtask"], 1, "  ", "\n")
    assert command_failure(silent) == "exit 1: no diagnostic output"
    wrong = subprocess.CompletedProcess(["xtask"], 0, "wrong verdict", "")
    assert command_failure(wrong) == "exit 0: wrong verdict"
    noisy = subprocess.CompletedProcess(["xtask"], 2, "ignored", "é" * 512)
    assert command_failure(noisy) == "exit 2: " + "é" * 252
    split = subprocess.CompletedProcess(["xtask"], 12, "", "é" * 512)
    assert command_failure(split) == "exit 12: " + "é" * 251
    return 4


def golden_self_test() -> int:
    """Check the Python reader against the same 36 streams as the Rust probe."""
    root = Path(__file__).resolve().parents[2]
    corpus = root / "data/fixtures/testlog"
    registries = TestlogRegistries(root / "registries", extra_tolerance_ids=frozenset({"TOL-TEST-01"}))
    captures = json.loads((corpus / "capture_records.json").read_bytes())
    pins = {r["path"]: r["outputs_digest"] for r in captures["records"]}
    library = json.loads((corpus / "fault_library.json").read_bytes())
    expected: dict[str, str | None] = {
        f"valid/{name}": None for name in ("batch", "exec", "fault", "gym_commitment", "lab", "minimal")
    }
    for bead in ("010", "021", "030", "031", "039", "040"):
        expected[f"early/BD-{bead}"] = None
    for number in range(1, 23):
        expected[f"invalid/V-{number:02}"] = f"V-{number:02}"
    expected["protocol/invalid"] = json.loads((corpus / "protocol/replay_inputs.json").read_bytes())["expected_invalid_rule"]
    expected["protocol/valid"] = None
    for name, rule in expected.items():
        path = corpus / f"{name}.ndjson"
        raw = path.read_bytes()
        if blake3_bytes(raw) != pins.get(path.relative_to(root).as_posix()):
            raise AssertionError(f"{name}: fixture digest differs from capture record")
        start = json.loads(ndjson_lines(raw)[0])
        bead = path.stem if path.parent.name == "early" else "BD-042"
        # These are fixture manifest pins. Live callers hash their executables.
        bins = {k[4:]: v for k, v in start["inputs"].items() if k.startswith("bin:")}
        try:
            validate_log_bytes(
                raw, expected_bead=bead, expected_bin_digests=bins, log_path=path,
                registries=registries, canaries=frozenset({"CANARY_RESTRICTED_BD042_TOKEN"}),
                fault_library=library,
            )
        except AssertionError as exc:
            if rule is None or rule not in str(exc):
                raise AssertionError(f"{name}: expected {rule or 'acceptance'}, got {exc}") from exc
        else:
            if rule is not None:
                raise AssertionError(f"{name}: accepted invalid log, expected {rule}")
    return len(expected)


def shared_map_self_test() -> int:
    path = Path(__file__).resolve().parents[2] / "fixtures/golden/formats/fmt-testlog-1/v1/typed-map.ndjson"
    raw = path.read_bytes()
    validate_log_bytes(raw, expected_bead="BD-008", expected_bin_digests={})
    _, step, _ = (json.loads(line) for line in ndjson_lines(raw))
    assert step["step"] == "verify.live_all"
    expected = {**capture_typed_value({"rc": 0, "no_product_refusal": True}), "src": "spec:BD-008"}
    observed = capture_typed_value({"rc": 0, "no_product_refusal": True, "verdict_json": "PASS"})
    for field, value in (("expected", expected), ("observed", observed)):
        assert canonical_json(step[field]) == canonical_json(value), (field, step[field], value)
    return 1


def f64_spelling_self_test() -> int:
    # Each expected spelling is what Rust's `to_string` and `{:e}` give, the shorter one chosen.
    vectors = (
        (0.0, "0"), (0.1, "0.1"), (-0.5, "-0.5"), (2.5, "2.5"), (1.0, "1"), (100.0, "100"), (1000.0, "1e3"),
        (1200.0, "1200"), (-20000.0, "-2e4"),
        (-14236.0, "-14236"), (123456.0, "123456"), (1e16, "1e16"), (1e21, "1e21"), (1.5e300, "1.5e300"),
        (1e-7, "1e-7"), (0.00123, "0.00123"), (0.000123, "1.23e-4"), (5e-324, "5e-324"),
        (1.7976931348623157e308, "1.7976931348623157e308"), (12345678901234567890.0, "12345678901234567000"),
        # Exact ties between two shortest spellings, as Rust's `to_string` spelled them in a scratch program on an rch
        # worker: Rust takes the upper one whichever digit is even (repr gives ...7812, ...5.62 and ...5.9062 here).
        (3835952787705.78125, "3835952787705.7813"), (84142281553725.625, "84142281553725.63"),
        (-563625272105.90625, "-563625272105.9063"), (831753562761085.75, "831753562761085.8"),
        (-985317303123520.75, "-985317303123520.8"),
    )
    for number, spelling in vectors:
        assert f64_spelling(number) == spelling, (number, f64_spelling(number), spelling)
        assert typed_f64(number) == {"t": "f64", "v": spelling, "bits": struct.pack(">d", number).hex()}
    swept = 0
    for k in range(-320, 309):
        for mantissa in (1.0, 1.5, 2.0 / 3.0, 9.999999999999998, 7.0):
            number = mantissa * 10.0 ** k if k > -300 else mantissa * 1e-300 * 10.0 ** (k + 300)
            if not math.isfinite(number) or number == 0.0:
                continue
            for signed in (number, -number):
                spelling = f64_spelling(signed)
                assert struct.pack(">d", float(spelling)) == struct.pack(">d", signed), (signed, spelling)
                assert spelling.lstrip("-")[0] != "+" and "e+" not in spelling and ".0e" not in spelling, spelling
                swept += 1
    for refused in (float("nan"), float("inf"), float("-inf"), -0.0):
        try:
            f64_spelling(refused)
        except ValueError:
            continue
        raise AssertionError(f"f64_spelling accepted {refused!r}")
    return len(vectors) + swept + 4


def wire_value_self_test() -> int:
    control = _build_synthetic_log(
        [("step.one", "PASS")], end_verdict="PASS",
        end_counts={"t": "counts", "n": "1", "pass": "1", "fail": "0", "not_run": "0"},
    )
    cases = (
        ("seq", True, "seq must be an unsigned 64-bit integer"),
        ("seq", 1.0, "seq must be an unsigned 64-bit integer"),
        ("seq", U64_LIMIT, "seq must be an unsigned 64-bit integer"),
        ("elapsed_ms", float("nan"), "invalid elapsed_ms"),
        ("elapsed_ms", float("inf"), "invalid elapsed_ms"),
        ("observed", 42, "observed must be a tagged typed value"),
        ("observed", {"t": "list", "v": [42]}, "observed.v[0] must be a tagged typed value"),
        ("observed", {"t": "obj", "v": {"sample": 1}}, "not a recognized typed value tag"),
        ("observed", {"t": "f64", "v": "inf", "bits": "7ff0000000000000"}, "v for f64 must be finite"),
        # repr's spelling of -14236: the e2e_bd_162 records the Rust validator failed under V-20 (svcE).
        ("observed", {"t": "f64", "v": "-14236.0", "bits": struct.pack(">d", -14236.0).hex()},
         "non-canonical f64 spelling (expected '-14236'"),
        ("observed", {"t": "f64", "v": "1e-07", "bits": struct.pack(">d", 1e-7).hex()},
         "non-canonical f64 spelling (expected '1e-7'"),
        ("expected", {"t": "bool", "v": 1, "src": "spec:self-test"}, "expected.v for bool"),
        ("seed", {"kind": "generator", "value": str(U64_LIMIT)}, "seed.value must be u64"),
        ("seed", {"kind": "generator", "value": True}, "seed.value must be u64"),
        ("seed", {"kind": "lab", "value": 1.0}, "seed.value must be u64"),
        ("seed", {"kind": "lab", "value": "0001"}, "seed.value must be u64"),
        (
            "seed",
            {"kind": "generator", "value": "1", "range": {"lo": "0", "hi": str(U64_LIMIT)}},
            "seed.range.hi must be u64",
        ),
    )

    def reject(call, diagnostic):
        try:
            call()
        except AssertionError as exc:
            assert diagnostic in str(exc), exc
        else:
            raise AssertionError(f"expected rejection: {diagnostic}")

    start_inputs = json.loads(ndjson_lines(control)[0])["inputs"]
    valid_step = {
        "step": "step.one", "inputs": {}, "expected": None, "observed": {"t": "int", "v": "1"},
        "cmp_op": "none", "verdict": "PASS", "decision": "none", "reason": None,
        "refusal": None, "fault": None, "exec_rec": None, "elapsed_ms": 0.1,
    }
    with tempfile.TemporaryDirectory() as scratch:
        log_path = Path(scratch) / "run.ndjson"
        for field, value, diagnostic in cases:
            rows = [json.loads(line) for line in ndjson_lines(control)]
            rows[1][field] = value
            # The raw input path must reach the reader even for non-JSON float tokens.
            raw = ("\n".join(json.dumps(row, separators=(",", ":")) for row in rows) + "\n").encode()
            reject(
                lambda: validate_log_bytes(raw, expected_bead="BD-001", expected_bin_digests={}),
                diagnostic,
            )

            writer = TestlogWriter("BD-001", scratch, __file__, "m0", start_inputs, "self-test")
            if field == "seq":
                record = writer.emit(**valid_step)
                record["seq"] = value
                reject(lambda: writer.finish_and_write(log_path), diagnostic)
                assert not log_path.exists()
            else:
                reject(lambda: writer.emit(**{**valid_step, field: value}), diagnostic)
                assert len(writer.records) == 1 and writer.step_pass == 0

        writer = TestlogWriter("BD-001", scratch, __file__, "m0", start_inputs, "self-test")
        max_seed = str(U64_LIMIT - 1)
        writer.emit(**{
            **valid_step,
            "seed": {"kind": "generator", "value": max_seed, "range": {"lo": "0", "hi": max_seed}},
            "observed": capture_typed_value({"sample": [True, None, 2, "text"]}),
        })
        writer.finish_and_write(log_path)
    return 2 * len(cases) + 1


def evidence_self_test() -> int:
    cases = 0

    def reject(call, diagnostic):
        try:
            call()
        except (AssertionError, ValueError) as exc:
            assert diagnostic in str(exc), exc
        else:
            raise AssertionError(f"expected rejection: {diagnostic}")

    assert all(field["v"] == "unknown" for field in runner_identity({})["v"].values())
    env = {
        "FPLINE_REQUIRE_RUNNER_IDENTITY": "1",
        "FPLINE_RUNNER_MODEL_FAMILY": "test-model",
        "FPLINE_RUNNER_ODR": "test-odr",
        "FPLINE_RUNNER_OPERATOR": "test-operator",
    }
    assert {f: v["v"] for f, v in runner_identity(env)["v"].items()} == {
        "model_family": "test-model", "odr": "test-odr", "operator": "test-operator"
    }
    reject(lambda: runner_identity({**env, "FPLINE_RUNNER_OPERATOR": ""}), "runner identity required")
    cases += 3

    with tempfile.TemporaryDirectory() as scratch:
        log = Path(scratch) / "run.ndjson"
        end = {"bead": "BD-001", "run_id": "test-run-0001", "verdict": "FAIL", "reason": "failed"}
        pin = persist_crash_pack(log, "BD-001", end["run_id"], ["step.one"], "test.sh")
        assert pin is not None
        cited = {**end, "crash_pack": pin}
        validate_crash_pack(log, cited)
        raw_pack = crash_pack_path(log, end["run_id"]).read_bytes()
        other_run = {**cited, "run_id": "test-run-0002"}
        crash_pack_path(log, other_run["run_id"]).write_bytes(raw_pack)
        reject(lambda: validate_crash_pack(log, other_run), "crash pack run ID mismatch")
        reject(lambda: validate_crash_pack(log, {**cited, "bead": "BD-002"}), "crash pack bead mismatch")
        for label, raw, diagnostic in (
            ("invalid", b"{\n", "crash pack is not valid JSON"),
            ("noncanonical", b" " + raw_pack, "crash pack must be a canonical JSON object"),
        ):
            altered = log.with_name(f"{label}.ndjson")
            crash_pack_path(altered, end["run_id"]).write_bytes(raw)
            reject(lambda: validate_crash_pack(altered, {**cited, "crash_pack": blake3_bytes(raw)}), diagnostic)
        reject(lambda: validate_crash_pack(log.with_name("missing.ndjson"), cited), "does not exist")
        reject(lambda: validate_crash_pack(log, {**cited, "crash_pack": blake3_bytes(b"other")}), "digest mismatch")
        assert persist_crash_pack(log, "BD-001", end["run_id"], ["step.two"], "test.sh") is None
        absent = {**end, "crash_pack": None}
        reject(lambda: validate_crash_pack(log, absent), "explain the missing crash pack")
        validate_crash_pack(log, {**absent, "reason": CRASH_PACK_UNAVAILABLE})
        cases += 10

    raw = _build_synthetic_log(
        [("step.one", "PASS")], end_verdict="PASS",
        end_counts={"t": "counts", "n": "1", "pass": "1", "fail": "0", "not_run": "0"},
    )
    pin = blake3_bytes(b"xtask")
    rows = [json.loads(line) for line in ndjson_lines(raw)]
    rows[0]["inputs"] = {"bin:xtask": pin, **rows[0]["inputs"]}
    rows[0]["inputs_digest"] = blake3_bytes(canonical_json(rows[0]["inputs"]).encode())
    rows[1]["observed"] = {"t": "str", "v": "left\u2028right\u0085still one record"}
    exec_rec = {
        "bin": "xtask", "bin_digest": pin, "argv": ["xtask"], "env": {},
        "exit": 0, "signal": None, "outcome": "exit_no_envelope",
        "envelope_digest": None, "envelope_event": None, "anchor_before": None,
        "anchor_after": None, "certs": [],
    }
    rows[1]["exec"] = exec_rec
    pins = {"xtask": pin}

    def validate(**requirements):
        return validate_log_bytes(
            ("\n".join(canonical_json(row) for row in rows) + "\n").encode(),
            expected_bead="BD-001", expected_bin_digests=pins,
            **requirements,
        )

    required = frozenset({"step.one"})
    validate(require_exec_steps=required)
    reject(lambda: validate(require_exec_steps=frozenset({"step.other"})), "V-11 missing required")
    reject(lambda: validate(require_fault_steps=frozenset({"step.other"})), "V-10 missing required")
    reject(lambda: validate(require_fault_steps=required), "V-10 step")
    rows[1]["exec"] = None
    reject(lambda: validate(require_exec_steps=required), "V-11 step")
    lib = blake3_bytes(b"trial-library")
    rows[1]["fault"] = {"class": "trial", "library": lib, "trial": 0, "control": "catch"}
    rows[1]["decision"] = "caught"
    reject(validate, "V-10 fault.library")
    for manifest_pin in (pin, lib):
        rows[0]["inputs"]["mutation_library"] = manifest_pin
        rows[0]["inputs"] = dict(sorted(rows[0]["inputs"].items()))
        rows[0]["inputs_digest"] = blake3_bytes(canonical_json(rows[0]["inputs"]).encode())
        if manifest_pin != lib:
            reject(validate, "V-10 fault.library")
    registration = {"library_digest": lib, "classes": {"trial": {"trials": 1, "controls": ["catch"]}}}
    validate(require_fault_steps=required, fault_library=registration)
    rows[1]["fault"]["trial"] = 1
    reject(lambda: validate(fault_library=registration), "V-10 fault.trial")
    cases += 8
    rows[1]["fault"] = None
    registries = TestlogRegistries(Path(__file__).resolve().parents[2] / "registries")
    rows[1].update(gate="GATE-CORE-02", stage="M0/golden", decision="refused")
    rows[1]["exec"] = dict(exec_rec, exit=7, outcome="envelope", envelope_event="refusal",
                           envelope_digest=blake3_bytes(b"refusal"))
    reject(validate, "V-13 envelope event")
    rows[1]["refusal"] = {"code": "FPLINE-REF-305", "title": "WorldMismatch"}
    validate(registries=registries)
    for wrong in (0, 1, 2, 3, 4, 5, 6, 8, 9):
        rows[1]["exec"]["exit"] = wrong
        reject(lambda: validate(registries=registries), "V-13")
    # A usage error is a result at exit 2 from the command line, and from nothing else.
    refused, start = rows[1]["exec"], rows[0]
    refused["exit"] = 7
    diagnostic = dict(refused, envelope_event="result", exit=2)
    rows[1].update(exec=diagnostic, refusal=None)
    reject(validate, "V-13 result envelope")
    for name in ("fpline", "fplined"):
        pins, diagnostic["bin"] = {name: pin}, name
        inputs = {k: v for k, v in start["inputs"].items() if not k.startswith("bin:")}
        inputs = dict(sorted({**inputs, f"bin:{name}": pin}.items()))
        rows[0] = dict(start, inputs=inputs, inputs_digest=blake3_bytes(canonical_json(inputs).encode()))
        for code in range(10):
            diagnostic["exit"] = code
            if code == 0 or (name, code) == ("fpline", 2):
                validate(registries=registries)
            else:
                reject(validate, "V-13 result envelope")
        diagnostic["exit"] = 2
        rows[1]["refusal"] = {"code": "FPLINE-REF-305", "title": "WorldMismatch"}
        reject(validate, "V-13")
        rows[1]["refusal"] = None
    pins, rows[0] = {"xtask": pin}, start
    rows[1].update(exec=refused, refusal={"code": "FPLINE-REF-305", "title": "WorldMismatch"})
    validate(registries=registries)
    cases += 33
    rows[1]["exec"]["exit"] = 3
    reject(lambda: validate(registries=registries), "V-13 refusal exit")
    rows[1]["exec"]["exit"] = 7
    rows[1]["stage"] = None
    reject(lambda: validate(registries=registries), "V-07 missing stage")
    rows[1]["stage"] = "M0/wrong"
    reject(lambda: validate(registries=registries), "V-07 invalid stage")
    rows[1].update(gate=None, stage=None, refusal=None, decision="none")
    rows[1]["exec"] = dict(exec_rec, outcome="indeterminate_write")
    reject(validate, "V-13 indeterminate write")
    cases += 6
    rows[1]["decision"] = "accepted"
    rows[1]["exec"] = exec_rec
    exec_rec["bin"] = "unlisted"
    reject(validate, "no known run.start pin")
    exec_rec["bin"] = "xtask"
    exec_rec["bin_digest"] = blake3_bytes(b"wrong")
    reject(validate, "exec.bin_digest mismatch")
    exec_rec["bin_digest"] = pin

    for fields, diagnostic in (
        ({"exit": True}, "exec.exit must be non-negative int or null"),
        ({"exit": None, "signal": True, "outcome": "signal"}, "exec.signal must be positive int or null"),
        ({"exit": None}, "exit_no_envelope requires an exit code"),
        ({"signal": 9}, "exec.exit and exec.signal cannot both be set"),
        ({"exit": None, "outcome": "signal"}, "signal requires a signal number"),
        ({"outcome": ["signal"]}, "invalid exec.outcome"),
    ):
        rows[1]["exec"] = {**exec_rec, **fields}
        reject(validate, diagnostic)
        cases += 1
    rows[1]["exec"] = {**exec_rec, "exit": None, "signal": 9, "outcome": "signal"}
    validate()
    cases += 1
    rows[1]["exec"] = exec_rec

    del rows[0]["inputs"]["bin:xtask"]
    rows[0]["inputs_digest"] = blake3_bytes(canonical_json(rows[0]["inputs"]).encode())
    reject(validate, "missing or mismatched run.start pin")
    return cases + 4


if __name__ == "__main__":
    if "--self-test" in sys.argv[1:]:
        result = run_self_test()
        print(canonical_json({"check": "testlog_v1.self_test", "verdict": "PASS", **result}))
        sys.exit(0)
    print("Usage: python3 tests/e2e/testlog_v1.py --self-test", file=sys.stderr)
    sys.exit(2)
