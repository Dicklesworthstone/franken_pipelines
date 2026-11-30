#!/usr/bin/env bash
# BD-002 end-to-end verification script (§0.2, §42.3, §42.4, §57.2, §57.7 rules 3 & 9).
#
# Usage:
#   tests/e2e/bd-002-contract-budgets.sh [LOG_OUT_PATH]
#
# Environment:
#   XTASK_BIN     Optional path to a prebuilt xtask executable. If unset, uses
#                 target/debug/xtask (or target/release/xtask) when present, or
#                 builds xtask via `cargo build -p xtask` (through rch shim).
#   BIG_SCRATCH   Default parent directory for the emitted FMT-TESTLOG-1 NDJSON log
#                 when LOG_OUT_PATH is omitted.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
LOG_PATH="${1:-$DEFAULT_LOG_DIR/bd-002-contract-budgets.ndjson}"
mkdir -p "$(dirname -- "$LOG_PATH")"

if [[ -n "${XTASK_BIN:-}" ]]; then
  BIN="$XTASK_BIN"
elif [[ -x "$REPO_ROOT/target/debug/xtask" ]]; then
  BIN="$REPO_ROOT/target/debug/xtask"
elif [[ -x "$REPO_ROOT/target/release/xtask" ]]; then
  BIN="$REPO_ROOT/target/release/xtask"
else
  cargo build -p xtask
  BIN="$REPO_ROOT/target/debug/xtask"
fi

if [[ ! -x "$BIN" ]]; then
  echo "bd-002-e2e: xtask binary not executable at $BIN" >&2
  exit 1
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_XTASK_BIN="$BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"

python3 - <<'PY'
import datetime
import json
import os
import platform
import re
import struct
import subprocess
import sys
import time
import unicodedata

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

# ---------------------------------------------------------------------------
# Pure-Python BLAKE3 (standard unkeyed mode) for in-memory and file digests.
# Cross-checked against `xtask check-budgets --hash` on the pinned §42.3 golden.
# ---------------------------------------------------------------------------
B3_IV = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A,
    0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
]
B3_PERM = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8]
M32 = 0xFFFFFFFF

def _rotr(x, n):
    return ((x >> n) | (x << (32 - n))) & M32

def _g(st, a, b, c, d, mx, my):
    st[a] = (st[a] + st[b] + mx) & M32
    st[d] = _rotr(st[d] ^ st[a], 16)
    st[c] = (st[c] + st[d]) & M32
    st[b] = _rotr(st[b] ^ st[c], 12)
    st[a] = (st[a] + st[b] + my) & M32
    st[d] = _rotr(st[d] ^ st[a], 8)
    st[c] = (st[c] + st[d]) & M32
    st[b] = _rotr(st[b] ^ st[c], 7)

def _compress(cv, block_words, counter, block_len, flags):
    st = list(cv) + B3_IV[:4] + [counter & M32, (counter >> 32) & M32, block_len, flags]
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
            m = [m[i] for i in B3_PERM]
    for i in range(8):
        st[i] ^= st[i + 8]
        st[i + 8] ^= cv[i]
    return st

def _words(block64):
    return list(struct.unpack("<16I", block64))

def _chunk_output(data, chunk_counter):
    cv = list(B3_IV)
    blocks_compressed = 0
    pos = 0
    n = len(data)
    while n - pos > 64:
        blk = data[pos:pos + 64]
        fl = 1 if blocks_compressed == 0 else 0
        cv = _compress(cv, _words(blk), chunk_counter, 64, fl)[:8]
        blocks_compressed += 1
        pos += 64
    rem = data[pos:]
    blk = rem + b"\x00" * (64 - len(rem))
    fl = (1 if blocks_compressed == 0 else 0) | 2
    return (cv, _words(blk), chunk_counter, len(rem), fl)

def blake3_hex(data: bytes) -> str:
    cv_stack = []
    pos = 0
    chunk_counter = 0
    n = len(data)
    while n - pos > 1024:
        chunk = data[pos:pos + 1024]
        out = _chunk_output(chunk, chunk_counter)
        new_cv = _compress(*out)[:8]
        chunk_counter += 1
        tc = chunk_counter
        while (tc & 1) == 0:
            left = cv_stack.pop()
            new_cv = _compress(B3_IV, left + new_cv, 0, 64, 4)[:8]
            tc >>= 1
        cv_stack.append(new_cv)
        pos += 1024
    out = _chunk_output(data[pos:], chunk_counter)
    while cv_stack:
        left = cv_stack.pop()
        right = _compress(*out)[:8]
        out = (B3_IV, left + right, 0, 64, 4)
    root_words = _compress(out[0], out[1], 0, out[3], out[4] | 8)[:8]
    return struct.pack("<8I", *root_words).hex()

def b3_file(rel_or_abs: str) -> str:
    path = rel_or_abs if os.path.isabs(rel_or_abs) else os.path.join(REPO_ROOT, rel_or_abs)
    with open(path, "rb") as f:
        return "blake3:" + blake3_hex(f.read())

def canonical_json(obj) -> str:
    return unicodedata.normalize("NFC", json.dumps(obj, separators=(",", ":"), ensure_ascii=False))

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

# Verify our Python BLAKE3 matches `xtask check-budgets --hash` on the pinned golden.
golden_map_rel = "data/golden/bd-002/crate-map-42.3.md"
py_map_digest = b3_file(golden_map_rel)
xt_map_digest = subprocess.check_output(
    [XTASK_BIN, "check-budgets", "--hash", golden_map_rel],
    cwd=REPO_ROOT,
    text=True,
).strip()
if py_map_digest != xt_map_digest:
    print(f"FATAL: BLAKE3 mismatch between script ({py_map_digest}) and xtask ({xt_map_digest})", file=sys.stderr)
    sys.exit(1)

# Canonical 24 FMT-TESTLOG-1 keys in exact BD-042 order.
CANONICAL_KEYS = [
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

start_utc = datetime.datetime.now(datetime.timezone.utc)
bin_digest = b3_file(XTASK_BIN)
script_digest = b3_file(SCRIPT_PATH)
fixtures_digest = b3_file("data/golden/bd-002/digests.blake3")
stack_lock_digest = b3_file("franken-stack.lock")
budgets_digest = b3_file("registries/budgets.toml")

try:
    git_head = subprocess.check_output(
        ["git", "rev-parse", "HEAD"],
        cwd=REPO_ROOT,
        stderr=subprocess.DEVNULL,
        text=True,
    ).strip()
    commit_digest = "blake3:" + blake3_hex(git_head.encode("utf-8"))
except Exception:
    # Remote build workers (e.g. rch) may sync the workspace without `.git/`.
    git_head = "snapshot"
    snapshot_material = f"{stack_lock_digest}|{budgets_digest}|{fixtures_digest}".encode("utf-8")
    commit_digest = "blake3:" + blake3_hex(snapshot_material)
run_salt = blake3_hex(f"{git_head}:{start_utc.isoformat()}:{os.getpid()}".encode("utf-8"))[:8]
RUN_ID = f"BD-002.{start_utc.strftime('%Y%m%dT%H%M%SZ')}.{run_salt}"

records = []
seq = 0

def make_record(
    *,
    step: str,
    inputs: dict,
    expected,
    observed,
    cmp_op: str,
    verdict: str,
    decision: str,
    reason,
    fault,
    exec_rec,
    elapsed_ms: float,
):
    global seq
    sorted_inputs = {k: inputs[k] for k in sorted(inputs)}
    inputs_digest = "blake3:" + blake3_hex(canonical_json(sorted_inputs).encode("utf-8"))
    rec = {
        "schema": "fpline.testlog/1",
        "ts": utc_now_rfc3339_ms(),
        "run_id": RUN_ID,
        "seq": seq,
        "bead": "BD-002",
        "gate": None,
        "stage": None,
        "step": step,
        "seed": {"kind": "none", "value": None},
        "inputs": sorted_inputs,
        "inputs_digest": inputs_digest,
        "expected": expected,
        "observed": observed,
        "cmp": cmp_op,
        "tolerance_id": None,
        "verdict": verdict,
        "decision": decision,
        "reason": reason,
        "refusal": None,
        "fault": fault,
        "exec": exec_rec,
        "vt_ns": None,
        "elapsed_ms": round(max(0.0, elapsed_ms), 3),
        "crash_pack": None,
    }
    seq += 1
    records.append(rec)
    return rec

def run_xtask(argv_tail: list[str]):
    allow_env = {}
    for k in ("TZ", "LANG"):
        if k in os.environ:
            allow_env[k] = os.environ[k]
    t0 = time.monotonic_ns()
    proc = subprocess.run(
        [XTASK_BIN] + argv_tail,
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
    )
    elapsed_ms = (time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    outcome = "signal" if sig is not None else "exit_no_envelope"
    exec_rec = {
        "bin": "xtask",
        "bin_digest": bin_digest,
        "argv": ["xtask"] + argv_tail,
        "env": allow_env,
        "exit": proc.returncode,
        "signal": sig,
        "outcome": outcome,
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc, exec_rec, elapsed_ms

# 0. run.start
t_run0 = time.monotonic_ns()
make_record(
    step="run.start",
    inputs={
        "bin:xtask": bin_digest,
        "commit": commit_digest,
        "fixtures": fixtures_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
    },
    expected=None,
    observed={
        "t": "map",
        "v": {
            "build_profile": {"t": "str", "v": "bootstrap-xtask"},
            "determinism_lane": {"t": "str", "v": detect_lane()},
            "harness": {"t": "digest", "v": script_digest},
            "host": {"t": "str", "v": f"{platform.system()}-{platform.machine()}"},
            "runner": {
                "t": "map",
                "v": {
                    "model_family": {"t": "str", "v": "gemini"},
                    "odr": {"t": "str", "v": "uncovered"},
                    "operator": {"t": "str", "v": "owner"},
                },
            },
        },
    },
    cmp_op="none",
    verdict="PASS",
    decision="none",
    reason=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=0.0,
)

step_pass = 0
step_fail = 0

def record_verdict(passed: bool):
    global step_pass, step_fail
    if passed:
        step_pass += 1
        return "PASS"
    step_fail += 1
    return "FAIL"

# 1. Load registries/budgets.toml, diff against pinned §42.3 golden, recompute §42.4 totals
argv = [
    "check-budgets",
    "--budgets", "registries/budgets.toml",
    "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
    "--golden-totals", "data/golden/bd-002/totals-42.4.json",
    "--repo-root", ".",
    "--json",
]
proc, exec_rec, dt = run_xtask(argv)
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
ok = (
    proc.returncode == 0
    and parsed.get("verdict") == "PASS"
    and parsed.get("crates") == 75
    and parsed.get("active") == 1
    and parsed.get("planned") == 74
    and parsed.get("total_kloc_target") == 653.0
    and parsed.get("m0_crates") == 31
    and parsed.get("m0_kloc_target") == 290.0
    and parsed.get("cx_crates") == 8
    and parsed.get("cx_kloc_target") == 75.0
)
verdict = record_verdict(ok)
make_record(
    step="budgets.load_and_reconcile",
    inputs={
        "budgets": budgets_digest,
        "golden_map": py_map_digest,
        "golden_totals": b3_file("data/golden/bd-002/totals-42.4.json"),
        "xtask_contract": b3_file("xtask/CONTRACT.md"),
    },
    expected={
        "t": "map",
        "v": {
            "crates": {"t": "int", "v": "75"},
            "m0_crates": {"t": "int", "v": "31"},
            "m0_kloc_target": {"t": "int", "v": "290"},
            "total_kloc_target": {"t": "int", "v": "653"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": f"fixture:{b3_file('data/golden/bd-002/totals-42.4.json')}",
    },
    observed={
        "t": "map",
        "v": {
            "crates": {"t": "int", "v": str(parsed.get("crates", -1))},
            "m0_crates": {"t": "int", "v": str(parsed.get("m0_crates", -1))},
            "m0_kloc_target": {"t": "int", "v": str(int(parsed.get("m0_kloc_target", -1)))},
            "total_kloc_target": {"t": "int", "v": str(int(parsed.get("total_kloc_target", -1)))},
            "verdict": {"t": "str", "v": str(parsed.get("verdict", "ERR"))},
        },
    },
    cmp_op="eq",
    verdict=verdict,
    decision="accepted" if ok else "refused",
    reason=None if ok else (proc.stderr.strip() or proc.stdout.strip())[:500],
    fault=None,
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

# 2-4. Validate template, filled fixture, and real active xtask/CONTRACT.md
for step_name, rel_path in [
    ("contract.validate_template", "docs/templates/CONTRACT.md"),
    ("contract.validate_filled", "data/fixtures/bd-002/contract-filled.md"),
    ("contract.validate_xtask", "xtask/CONTRACT.md"),
]:
    argv = ["check-contract", "--filled", "--json", rel_path]
    proc, exec_rec, dt = run_xtask(argv)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    sec_count = parsed.get("files", [{}])[0].get("sections", 0)
    ok = proc.returncode == 0 and parsed.get("verdict") == "PASS" and sec_count == 10
    verdict = record_verdict(ok)
    make_record(
        step=step_name,
        inputs={"contract": b3_file(rel_path)},
        expected={
            "t": "map",
            "v": {
                "sections": {"t": "int", "v": "10"},
                "verdict": {"t": "str", "v": "PASS"},
            },
            "src": "spec:BD-002",
        },
        observed={
            "t": "map",
            "v": {
                "sections": {"t": "int", "v": str(sec_count)},
                "verdict": {"t": "str", "v": str(parsed.get("verdict", "ERR"))},
            },
        },
        cmp_op="eq",
        verdict=verdict,
        decision="accepted" if ok else "refused",
        reason=None if ok else (proc.stderr.strip() or proc.stdout.strip())[:500],
        fault=None,
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

# 5. Negative mutation: omitted-section contract
mut_contract_rel = "data/fixtures/bd-002/contract-omitted-known-gaps.md"
proc, exec_rec, dt = run_xtask(["check-contract", "--filled", "--json", mut_contract_rel])
parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
err_blob = " ".join(parsed.get("files", [{}])[0].get("errors", []))
caught = proc.returncode != 0 and parsed.get("verdict") == "FAIL" and "known gaps" in err_blob
verdict = record_verdict(caught)
make_record(
    step="mutation.contract_omitted_section",
    inputs={"mutation_fixture": b3_file(mut_contract_rel)},
    expected={
        "t": "enum",
        "of": "mutation_outcome",
        "v": "caught",
        "src": "spec:BD-002",
    },
    observed={
        "t": "enum",
        "of": "mutation_outcome",
        "v": "caught" if caught else "missed",
    },
    cmp_op="eq",
    verdict=verdict,
    decision="caught" if caught else "missed",
    reason=None if caught else f"omitted-section mutation missed: {proc.stdout.strip()[:400]}",
    fault={
        "class": "contract_omitted_section",
        "library": fixtures_digest,
        "trial": 0,
        "control": "xtask.check-contract" if caught else "missed",
    },
    exec_rec=exec_rec,
    elapsed_ms=dt,
)

# 6-9. Negative mutations on budgets.toml (76th crate, swapped milestone, equal/opposite kLOC, dropped dep clause)
budget_mutations = [
    (
        "mutation.budgets_76th_crate",
        "budgets_undeclared_76th_crate",
        1,
        "data/fixtures/bd-002/budgets-76th-crate.toml",
        ["fpline-wording", "BUDGET-AMEND"],
    ),
    (
        "mutation.budgets_swapped_milestone",
        "budgets_swapped_milestone",
        2,
        "data/fixtures/bd-002/budgets-swapped-milestone.toml",
        ["fpline-core", "fpline-crs", "first_ship"],
    ),
    (
        "mutation.budgets_equal_opposite_kloc",
        "budgets_equal_opposite_kloc",
        3,
        "data/fixtures/bd-002/budgets-equal-opposite-kloc.toml",
        ["fpline-core", "fpline-formats", "kloc_target"],
    ),
    (
        "mutation.budgets_dropped_dep_clause",
        "budgets_dropped_dep_clause",
        4,
        "data/fixtures/bd-002/budgets-dropped-dep-clause.toml",
        ["fpline-fa-bridge", "main_deps", "fpline-books"],
    ),
]

for step_name, fault_class, trial_idx, fixture_rel, required_tokens in budget_mutations:
    argv = [
        "check-budgets",
        "--budgets", fixture_rel,
        "--golden-map", "data/golden/bd-002/crate-map-42.3.md",
        "--golden-totals", "data/golden/bd-002/totals-42.4.json",
        "--repo-root", ".",
        "--json",
    ]
    proc, exec_rec, dt = run_xtask(argv)
    parsed = json.loads(proc.stdout) if proc.stdout.strip() else {}
    err_blob = " ".join(parsed.get("errors", []))
    caught = (
        proc.returncode != 0
        and parsed.get("verdict") == "FAIL"
        and all(tok in err_blob for tok in required_tokens)
    )
    verdict = record_verdict(caught)
    make_record(
        step=step_name,
        inputs={
            "golden_map": py_map_digest,
            "golden_totals": b3_file("data/golden/bd-002/totals-42.4.json"),
            "mutation_fixture": b3_file(fixture_rel),
        },
        expected={
            "t": "enum",
            "of": "mutation_outcome",
            "v": "caught",
            "src": "spec:BD-002",
        },
        observed={
            "t": "enum",
            "of": "mutation_outcome",
            "v": "caught" if caught else "missed",
        },
        cmp_op="eq",
        verdict=verdict,
        decision="caught" if caught else "missed",
        reason=None if caught else f"{fault_class} missed (tokens={required_tokens}): {err_blob[:350]}",
        fault={
            "class": fault_class,
            "library": fixtures_digest,
            "trial": trial_idx,
            "control": "xtask.check-budgets" if caught else "missed",
        },
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

# Final run.end bracket
total_elapsed_ms = (time.monotonic_ns() - t_run0) / 1_000_000.0
overall_verdict = "PASS" if step_fail == 0 else "FAIL"
make_record(
    step="run.end",
    inputs={},
    expected=None,
    observed={
        "t": "counts",
        "n": str(step_pass + step_fail),
        "pass": str(step_pass),
        "fail": str(step_fail),
        "not_run": "0",
    },
    cmp_op="none",
    verdict=overall_verdict,
    decision="none",
    reason=None if overall_verdict == "PASS" else f"{step_fail} step(s) failed",
    fault=None,
    exec_rec=None,
    elapsed_ms=total_elapsed_ms,
)

# Emit canonical LF-terminated UTF-8 NDJSON (no BOM)
lines = [canonical_json(r) for r in records]
raw_bytes = ("\n".join(lines) + "\n").encode("utf-8")
with open(LOG_PATH, "wb") as f:
    f.write(raw_bytes)

# ---------------------------------------------------------------------------
# Pre-harness FMT-TESTLOG-1 self-validator (BD-002 Logging / Evidence admission)
# ---------------------------------------------------------------------------
with open(LOG_PATH, "rb") as f:
    disk_bytes = f.read()

assert not disk_bytes.startswith(b"\xef\xbb\xbf"), "BOM forbidden in FMT-TESTLOG-1"
assert disk_bytes.endswith(b"\n"), "NDJSON must end with LF"
text = disk_bytes.decode("utf-8")
raw_lines = text.splitlines()
assert len(raw_lines) >= 3, "Log must contain run.start, >=1 step, and run.end"

DIGEST_RE = re.compile(r"^(blake3|sha256):[0-9a-f]{64}$")
TS_RE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$")
RUN_ID_RE = re.compile(r"^[A-Za-z0-9._:-]{8,128}$")
STEP_RE = re.compile(r"^[a-z0-9_]+(\.[a-z0-9_]+)*$")
SECRET_RE = re.compile(r"(AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{36}|sk-[A-Za-z0-9]{20,}|BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY)")

assert not SECRET_RE.search(text), "Secret pattern detected in test log (INV-SUB-33)"

seen_run_id = None
for idx, raw_line in enumerate(raw_lines):
    obj = json.loads(raw_line)
    keys = list(obj.keys())
    assert keys == CANONICAL_KEYS, f"seq {idx}: key mismatch/order drift: {keys}"
    assert raw_line == canonical_json(obj), f"seq {idx}: line is not canonical JSON (V-20)"
    assert obj["schema"] == "fpline.testlog/1", f"seq {idx}: bad schema"
    assert TS_RE.match(obj["ts"]), f"seq {idx}: bad ts {obj['ts']}"
    assert RUN_ID_RE.match(obj["run_id"]), f"seq {idx}: bad run_id"
    if seen_run_id is None:
        seen_run_id = obj["run_id"]
    else:
        assert obj["run_id"] == seen_run_id, f"seq {idx}: run_id changed mid-log"
    assert obj["seq"] == idx, f"seq {idx}: non-contiguous seq {obj['seq']}"
    assert obj["bead"] == "BD-002", f"seq {idx}: bad bead"
    assert STEP_RE.match(obj["step"]), f"seq {idx}: bad step {obj['step']}"
    assert isinstance(obj["seed"], dict) and set(obj["seed"].keys()) == {"kind", "value"}, f"seq {idx}: bad tagged seed"
    assert "seed_commitment" not in obj, f"seq {idx}: forbidden top-level seed_commitment"
    assert isinstance(obj["inputs"], dict), f"seq {idx}: inputs not map"
    assert list(obj["inputs"].keys()) == sorted(obj["inputs"].keys()), f"seq {idx}: inputs keys not sorted"
    for role, dig in obj["inputs"].items():
        assert isinstance(dig, str) and DIGEST_RE.match(dig), f"seq {idx}: invalid digest for input {role}: {dig}"
    exp_in_dig = "blake3:" + blake3_hex(canonical_json(obj["inputs"]).encode("utf-8"))
    assert obj["inputs_digest"] == exp_in_dig, f"seq {idx}: inputs_digest mismatch"
    assert obj["cmp"] in ("eq", "tol", "le", "lt", "ge", "gt", "in", "set_eq", "none")
    if obj["cmp"] != "tol":
        assert obj["tolerance_id"] is None, f"seq {idx}: non-null tolerance_id when cmp != tol"
    assert obj["verdict"] in ("PASS", "FAIL", "NOT-RUN")
    if obj["verdict"] == "PASS":
        assert obj["reason"] is None, f"seq {idx}: reason must be null on PASS"
    if obj["expected"] is not None:
        assert "src" in obj["expected"], f"seq {idx}: expected missing src (V-19)"
    if obj["step"].startswith("mutation."):
        assert isinstance(obj["fault"], dict), f"seq {idx}: mutation step missing fault object"
        for fk in ("class", "library", "trial", "control"):
            assert fk in obj["fault"], f"seq {idx}: fault missing {fk}"
    assert isinstance(obj["elapsed_ms"], (int, float)) and obj["elapsed_ms"] >= 0

first = json.loads(raw_lines[0])
last = json.loads(raw_lines[-1])
assert first["step"] == "run.start", "first record must be run.start"
assert last["step"] == "run.end", "last record must be run.end"
assert last["observed"]["t"] == "counts"
assert int(last["observed"]["n"]) == len(raw_lines) - 2, "run.end count mismatch"

log_digest = "blake3:" + blake3_hex(disk_bytes)
print(f"BD-002 e2e {overall_verdict}: {step_pass}/{step_pass + step_fail} steps passed; log={LOG_PATH} digest={log_digest}")
if overall_verdict != "PASS":
    sys.exit(1)
PY
