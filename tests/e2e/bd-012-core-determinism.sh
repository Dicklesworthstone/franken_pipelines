#!/usr/bin/env bash
# BD-012 end-to-end verification script (GATE-DET-01 M0 hash + det half, §0.3, §6.3,
# §39.4, §40.2 FD-CORE-00, §41.7, §43.1, §43.4, §57.2, PR7).
#
# Usage:
#   tests/e2e/bd-012-core-determinism.sh [LOG_OUT_PATH] [--compare-lanes LANE_A.json LANE_B.json]
#
# Environment:
#   FPLINE_CORE_TEST_BIN   Prebuilt compiled `e2e_bd_012` test binary (passed by
#                          crates/fpline-core/tests/e2e_bd_012.rs via current_exe()).
#                          When set (or when XTASK_BIN is set, e.g. /usr/bin/false in
#                          Mac smoke runs), this script NEVER invokes cargo build on xtask.
#   FPLINE_CARGO_BIN       Path to the active toolchain `cargo` binary used on the worker
#                          for offline `cargo clippy --offline` checks on throwaway crates.
#   FPLINE_TESTLOG_OUT     Optional NDJSON log output path (alternative to positional arg).
#   FPLINE_LANE_RECEIPT_OUT Optional output path for this lane's observed digest receipt JSON.
#   XTASK_BIN              If set to /usr/bin/false without FPLINE_CORE_TEST_BIN, forces
#                          no-compile smoke mode.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

LOG_PATH="${FPLINE_TESTLOG_OUT:-}"
COMPARE_A=""
COMPARE_B=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --compare-lanes)
      COMPARE_A="${2:-}"
      COMPARE_B="${3:-}"
      shift 3
      ;;
    --log-out)
      LOG_PATH="${2:-}"
      shift 2
      ;;
    -h|--help)
      echo "Usage: $0 [LOG_OUT_PATH] [--compare-lanes LANE_A.json LANE_B.json]"
      exit 0
      ;;
    *)
      if [[ -z "$LOG_PATH" ]]; then
        LOG_PATH="$1"
        shift
      else
        echo "bd-012-core-determinism.sh: unknown argument: $1" >&2
        exit 2
      fi
      ;;
  esac
done

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
if [[ -z "$LOG_PATH" ]]; then
  LOG_PATH="$DEFAULT_LOG_DIR/bd-012-core-determinism.ndjson"
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${FPLINE_CORE_TEST_BIN:-}"
if [[ -z "$PROBE_BIN" && -n "${XTASK_BIN:-}" ]]; then
  # Support `XTASK_BIN=/usr/bin/false` smoke-run rule without compiling locally.
  PROBE_BIN="$XTASK_BIN"
fi
if [[ -z "$PROBE_BIN" ]]; then
  echo "bd-012-core-determinism.sh: set FPLINE_CORE_TEST_BIN (via cargo test -p fpline-core --test e2e_bd_012)" >&2
  exit 1
fi
if [[ ! -x "$PROBE_BIN" ]]; then
  echo "bd-012-core-determinism.sh: probe binary not executable at $PROBE_BIN" >&2
  exit 1
fi

if [[ "$PROBE_BIN" == "/usr/bin/false" || "${XTASK_BIN:-}" == "/usr/bin/false" ]]; then
  CARGO_BIN="/usr/bin/false"
else
  RAW_CARGO="${FPLINE_CARGO_BIN:-${CARGO:-cargo}}"
  if [[ -x "$RAW_CARGO" ]]; then
    CARGO_BIN="$RAW_CARGO"
  else
    CARGO_BIN="$(command -v "$RAW_CARGO" || true)"
  fi
  if [[ -z "$CARGO_BIN" || ! -x "$CARGO_BIN" ]]; then
    CARGO_BIN="/usr/bin/false"
  fi
fi

export FPLINE_E2E_REPO_ROOT="$REPO_ROOT"
export FPLINE_E2E_PROBE_BIN="$PROBE_BIN"
export FPLINE_E2E_CARGO_BIN="$CARGO_BIN"
export FPLINE_E2E_LOG_PATH="$LOG_PATH"
export FPLINE_E2E_SCRIPT_PATH="$SCRIPT_DIR/$(basename -- "${BASH_SOURCE[0]}")"
export FPLINE_E2E_RECEIPT_OUT="${FPLINE_LANE_RECEIPT_OUT:-}"
export FPLINE_E2E_COMPARE_A="$COMPARE_A"
export FPLINE_E2E_COMPARE_B="$COMPARE_B"
export PYTHONPATH="$SCRIPT_DIR${PYTHONPATH:+:$PYTHONPATH}"

python3 - <<'PY'
import hashlib
import json
import math
import os
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
PROBE_BIN = os.environ["FPLINE_E2E_PROBE_BIN"]
CARGO_BIN = os.environ["FPLINE_E2E_CARGO_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]
RECEIPT_OUT = os.environ.get("FPLINE_E2E_RECEIPT_OUT", "")
COMPARE_A = os.environ.get("FPLINE_E2E_COMPARE_A", "")
COMPARE_B = os.environ.get("FPLINE_E2E_COMPARE_B", "")

PINNED_BLAKE3_VECTORS_SHA256 = "dcb91ea8accc77e6d6e632af7cdc1a99a9f3ae78cf648da595c7d064db32f624"


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def sha256_file(path: str) -> str:
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def parse_probe_json(stdout: str) -> dict:
    for line in stdout.splitlines():
        if line.startswith("BD012_JSON:"):
            try:
                return json.loads(line[len("BD012_JSON:"):])
            except Exception:
                return {}
    return {}


def diagnostic_excerpt(stderr: str, stdout: str, limit: int = 700) -> str:
    combined = (stderr or "") + ("\n" + stdout if stdout else "")
    lines = [
        ln
        for ln in combined.splitlines()
        if not ln.lstrip().startswith(("Compiling ", "Checking ", "Finished ", "Locking ", "Updating "))
    ]
    text = "\n".join(lines).strip() or combined.strip()
    if len(text) > limit:
        return "..." + text[-limit:]
    return text


def run_probe_binary(
    bin_path: str,
    bin_digest: str,
    argv_tail: list[str],
    timeout_s: float = 120.0,
) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    resolved = os.path.realpath(bin_path)
    env_allow = tl.allowlisted_env()
    t0 = tl.time.monotonic_ns()
    proc = subprocess.run(
        [resolved, *argv_tail],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        shell=False,
        timeout=timeout_s,
    )
    dt_ms = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "fpline_core_test",
        "bin_digest": bin_digest,
        "argv": ["fpline_core_test", *argv_tail],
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
    return proc, exec_rec, dt_ms


def prepare_clippy_workspace(ws_dir: str, members: list[tuple[str, str, bool, bool]]) -> None:
    """Create a hermetic throwaway Cargo workspace reusing workspace Cargo.lock + clippy.toml."""
    shutil.copy2(fpath("Cargo.lock"), os.path.join(ws_dir, "Cargo.lock"))
    shutil.copy2(fpath("clippy.toml"), os.path.join(ws_dir, "clippy.toml"))
    shutil.copy2(fpath("rust-toolchain.toml"), os.path.join(ws_dir, "rust-toolchain.toml"))

    member_lines = ",\n".join(f'    "{crate_name}"' for crate_name, _, _, _ in members)
    with open(os.path.join(ws_dir, "Cargo.toml"), "w", encoding="utf-8") as f:
        f.write(
            "[workspace]\n"
            'resolver = "3"\n'
            "members = [\n"
            f"{member_lines},\n"
            "]\n"
        )

    core_path_toml = json.dumps(fpath("crates/fpline-core"))
    for crate_name, fix_rel, need_core, need_libm in members:
        pkg_dir = os.path.join(ws_dir, crate_name)
        src_dir = os.path.join(pkg_dir, "src")
        os.makedirs(src_dir, exist_ok=True)
        shutil.copy2(fpath(fix_rel), os.path.join(src_dir, "lib.rs"))
        shutil.copy2(fpath("clippy.toml"), os.path.join(pkg_dir, "clippy.toml"))
        deps: list[str] = []
        if need_core:
            deps.append(f"fpline-core = {{ path = {core_path_toml} }}")
        if need_libm:
            deps.append('libm = { version = "=0.2.16", default-features = false }')
        deps_block = "\n".join(deps)
        with open(os.path.join(pkg_dir, "Cargo.toml"), "w", encoding="utf-8") as f:
            f.write(
                "[package]\n"
                f'name = "{crate_name}"\n'
                'version = "0.1.0"\n'
                'edition = "2024"\n'
                "publish = false\n\n"
                "[dependencies]\n"
                f"{deps_block}\n"
            )


def run_cargo_clippy_fixture(
    ws_dir: str,
    crate_name: str,
    cargo_digest: str,
) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    manifest_path = os.path.join(ws_dir, "Cargo.toml")
    target_dir = os.path.join(ws_dir, "target")
    argv = [
        "clippy",
        "--offline",
        "--no-deps",
        "--manifest-path",
        manifest_path,
        "-p",
        crate_name,
        "--",
        "-D",
        "clippy::disallowed_methods",
    ]
    env = dict(os.environ)
    for k in list(env.keys()):
        if k.startswith("CARGO_PKG_") or k in (
            "CARGO_BUILD_BUILD_DIR",
            "CARGO_MANIFEST_DIR",
            "CARGO_MANIFEST_PATH",
            "CARGO_CRATE_NAME",
            "CARGO_BIN_NAME",
            "CARGO_PRIMARY_PACKAGE",
            "CARGO_ENCODED_RUSTFLAGS",
            "RUSTFLAGS",
            "RUSTC_WRAPPER",
            "RUSTC_WORKSPACE_WRAPPER",
        ):
            env.pop(k, None)
    env["CARGO_TARGET_DIR"] = target_dir
    env["CLIPPY_CONF_DIR"] = ws_dir

    t0 = tl.time.monotonic_ns()
    proc = subprocess.run(
        [CARGO_BIN, *argv],
        cwd=ws_dir,
        env=env,
        capture_output=True,
        text=True,
        check=False,
        timeout=300.0,
    )
    dt_ms = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "cargo",
        "bin_digest": cargo_digest,
        "argv": ["cargo", *argv],
        "env": {"CLIPPY_CONF_DIR": ws_dir},
        "exit": exit_code,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc, exec_rec, dt_ms


probe_digest = tl.blake3_file(PROBE_BIN)
cargo_digest = tl.blake3_file(CARGO_BIN)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
deny_digest = tl.blake3_file(fpath("deny.toml"))
clippy_toml_digest = tl.blake3_file(fpath("clippy.toml"))
toolchain_digest = tl.blake3_file(fpath("rust-toolchain.toml"))
cargo_lock_digest = tl.blake3_file(fpath("Cargo.lock"))
adr_digest = tl.blake3_file(fpath("docs/adr/ADR-SUB-01.md"))
vectors_digest = tl.blake3_file(fpath("data/fixtures/bd-012/blake3_test_vectors.json"))
ka_manifest_digest = tl.blake3_file(fpath("fixtures/golden/det/ka-sub-12/manifest.toml"))
ka_inputs_digest = tl.blake3_file(fpath("fixtures/golden/det/ka-sub-12/inputs.bin"))
world_corpus_digest = tl.blake3_file(fpath("data/fixtures/bd-012/world_id_corpus.toml"))

fixtures_bundle_digest = tl.blake3_bytes(
    tl.canonical_json({
        "blake3_vectors": vectors_digest,
        "ka_sub_12_inputs": ka_inputs_digest,
        "ka_sub_12_manifest": ka_manifest_digest,
        "world_corpus": world_corpus_digest,
    }).encode("utf-8")
)

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [stack_lock_digest, budgets_digest, deny_digest, fixtures_bundle_digest],
)

writer = tl.TestlogWriter(
    bead="BD-012",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "adr_sub_01": adr_digest,
        "bin:cargo": cargo_digest,
        "bin:fpline_core_test": probe_digest,
        "cargo_lock": cargo_lock_digest,
        "clippy_toml": clippy_toml_digest,
        "commit": commit_dig,
        "deny_toml": deny_digest,
        "fixtures": fixtures_bundle_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
        "toolchain": toolchain_digest,
    },
    git_label=git_label,
)

# Load pinned KA-SUB-12 manifest
with open(fpath("fixtures/golden/det/ka-sub-12/manifest.toml"), "rb") as f:
    ka_manifest = tomllib.load(f)

# ----------------------------------------------------------------------------
# Step 1: Record lane, profile, toolchain, FD-CORE-00 pins, Cargo.lock parity,
#         ADR-SUB-01 status (Proposed), and official BLAKE3 vectors SHA-256 pin.
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
pin_errors: list[str] = []

with open(fpath("rust-toolchain.toml"), "rb") as f:
    tc_doc = tomllib.load(f)
tc_channel = tc_doc.get("toolchain", {}).get("channel", "")
if tc_channel != "nightly-2026-08-31":
    pin_errors.append(f"toolchain mismatch: {tc_channel}")

with open(fpath("franken-stack.lock"), "rb") as f:
    sl_doc = tomllib.load(f)
fd_core = next((r for r in sl_doc.get("foundation", []) if r.get("id") == "FD-CORE-00"), None)
if fd_core is None:
    pin_errors.append("franken-stack.lock missing FD-CORE-00 row")

with open(fpath("Cargo.lock"), "rb") as f:
    cl_doc = tomllib.load(f)
cl_pkgs = {(p.get("name"), p.get("version")): p.get("checksum", "") for p in cl_doc.get("package", [])}

if fd_core is not None:
    crates_list = fd_core.get("crates", [])
    by_name = {c.get("name"): c for c in crates_list if isinstance(c, dict)}
    for cname, expected_ver in [("blake3", "1.8.8"), ("libm", "0.2.16")]:
        c_row = by_name.get(cname)
        if not c_row:
            pin_errors.append(f"FD-CORE-00 missing crates entry for {cname}")
            continue
        pin_ver = str(c_row.get("pin", "")).lstrip("=")
        lock_cs = cl_pkgs.get((cname, expected_ver), "")
        if pin_ver != expected_ver:
            pin_errors.append(f"FD-CORE-00 {cname} pin={pin_ver} != {expected_ver}")
        if not lock_cs or c_row.get("checksum") != lock_cs:
            pin_errors.append(
                f"FD-CORE-00 {cname} checksum {c_row.get('checksum')} != Cargo.lock {lock_cs}"
            )

vec_sha = sha256_file(fpath("data/fixtures/bd-012/blake3_test_vectors.json"))
if vec_sha != PINNED_BLAKE3_VECTORS_SHA256:
    pin_errors.append(f"blake3_test_vectors.json sha256 mismatch: {vec_sha}")

with open(fpath("docs/adr/ADR-SUB-01.md"), "r", encoding="utf-8") as f:
    adr_text = f.read()
if not ("**Status:** Accepted" in adr_text or "**Status:** Proposed" in adr_text):
    pin_errors.append("ADR-SUB-01.md must record Status: Accepted or Proposed")

lane_machine = f"{platform.machine()}-{platform.system().lower()}"
dt_pins = (tl.time.monotonic_ns() - t0) / 1_000_000.0
pins_ok = len(pin_errors) == 0

writer.emit(
    step="provenance.lane_and_fd_core_00_pins",
    inputs={
        "adr_sub_01": adr_digest,
        "blake3_vectors": vectors_digest,
        "cargo_lock": cargo_lock_digest,
        "deny_toml": deny_digest,
        "stack_lock": stack_lock_digest,
        "toolchain": toolchain_digest,
    },
    expected={
        "t": "map",
        "v": {
            "pin_errors": {"t": "int", "v": "0"},
            "toolchain": {"t": "str", "v": "nightly-2026-08-31"},
            "vectors_sha256": {"t": "str", "v": PINNED_BLAKE3_VECTORS_SHA256},
        },
        "src": "spec:BD-012",
    },
    observed={
        "t": "map",
        "v": {
            "lane": {"t": "str", "v": lane_machine},
            "pin_errors": {"t": "int", "v": str(len(pin_errors))},
            "toolchain": {"t": "str", "v": tc_channel},
            "vectors_sha256": {"t": "str", "v": vec_sha},
        },
    },
    cmp_op="eq",
    verdict="PASS" if pins_ok else "FAIL",
    decision="accepted" if pins_ok else "refused",
    reason=None if pins_ok else "; ".join(pin_errors)[:500],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_pins,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/pins",
)

# ----------------------------------------------------------------------------
# Step 2: Official BLAKE3 test_vectors.json across all 3 modes (35 x 3)
# ----------------------------------------------------------------------------
proc_b3, exec_b3, dt_b3 = run_probe_binary(
    PROBE_BIN,
    probe_digest,
    ["--exact", "bd012_probe_blake3_vectors", "--ignored", "--nocapture"],
)
b3_parsed = parse_probe_json(proc_b3.stdout)
expected_empty_hex = tl.blake3_bytes(b"")[len("blake3:"):]
b3_ok = (
    proc_b3.returncode == 0
    and b3_parsed.get("verdict") == "PASS"
    and b3_parsed.get("vectors") == 35
    and b3_parsed.get("modes") == 3
    and b3_parsed.get("empty_hash") == expected_empty_hex
    and str(b3_parsed.get("all_outputs_blake3", "")).startswith("blake3:")
)
observed_b3_agg = str(b3_parsed.get("all_outputs_blake3", "missing"))
writer.emit(
    step="hash.official_blake3_vectors",
    inputs={"blake3_vectors": vectors_digest},
    expected={
        "t": "map",
        "v": {
            "empty_hash": {"t": "str", "v": expected_empty_hex},
            "modes": {"t": "int", "v": "3"},
            "vectors": {"t": "int", "v": "35"},
        },
        "src": f"fixture:{vectors_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "empty_hash": {"t": "str", "v": str(b3_parsed.get("empty_hash", "missing"))},
            "modes": {"t": "int", "v": str(b3_parsed.get("modes", -1))},
            "vectors": {"t": "int", "v": str(b3_parsed.get("vectors", -1))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if b3_ok else "FAIL",
    decision="accepted" if b3_ok else "refused",
    reason=None if b3_ok else f"rc={proc_b3.returncode} stdout={proc_b3.stdout[:200]} stderr={proc_b3.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_b3,
    elapsed_ms=dt_b3,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/blake3",
)

# ----------------------------------------------------------------------------
# Step 3: KA-SUB-12 10,000-input det corpus vs pinned golden manifest
# ----------------------------------------------------------------------------
proc_ka, exec_ka, dt_ka = run_probe_binary(
    PROBE_BIN,
    probe_digest,
    ["--exact", "bd012_probe_ka_sub_12", "--ignored", "--nocapture"],
)
ka_parsed = parse_probe_json(proc_ka.stdout)
exp_ka_in_b3 = str(ka_manifest.get("inputs_blake3", ""))
exp_ka_in_sha = str(ka_manifest.get("inputs_sha256", ""))
exp_ka_out_b3 = str(ka_manifest.get("expected_output_blake3", ""))
exp_exp_max = str(ka_manifest.get("exp_max_finite_bits", ""))
exp_ln_sub = str(ka_manifest.get("ln_min_subnormal_bits", ""))

actual_ka_in_sha = sha256_file(fpath("fixtures/golden/det/ka-sub-12/inputs.bin"))
obs_ka_out_b3 = str(ka_parsed.get("output_blake3", "missing"))
ka_ok = (
    proc_ka.returncode == 0
    and ka_parsed.get("verdict") == "PASS"
    and ka_parsed.get("count") == 10000
    and ka_inputs_digest == exp_ka_in_b3
    and actual_ka_in_sha == exp_ka_in_sha
    and ka_parsed.get("inputs_blake3") == exp_ka_in_b3
    and obs_ka_out_b3 == exp_ka_out_b3
    and ka_parsed.get("exp_max_finite_bits") == exp_exp_max
    and ka_parsed.get("ln_min_subnormal_bits") == exp_ln_sub
)
writer.emit(
    step="det.ka_sub_12_golden",
    inputs={
        "ka_sub_12_inputs": ka_inputs_digest,
        "ka_sub_12_manifest": ka_manifest_digest,
    },
    expected={
        "t": "map",
        "v": {
            "count": {"t": "int", "v": "10000"},
            "exp_max_finite_bits": {"t": "str", "v": exp_exp_max},
            "ln_min_subnormal_bits": {"t": "str", "v": exp_ln_sub},
            "output_blake3": {"t": "digest", "v": exp_ka_out_b3} if tl.BLAKE3_RE.match(exp_ka_out_b3) else {"t": "str", "v": exp_ka_out_b3},
        },
        "src": f"fixture:{ka_manifest_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "count": {"t": "int", "v": str(ka_parsed.get("count", -1))},
            "exp_max_finite_bits": {"t": "str", "v": str(ka_parsed.get("exp_max_finite_bits", "missing"))},
            "ln_min_subnormal_bits": {"t": "str", "v": str(ka_parsed.get("ln_min_subnormal_bits", "missing"))},
            "output_blake3": {"t": "digest", "v": obs_ka_out_b3} if tl.BLAKE3_RE.match(obs_ka_out_b3) else {"t": "str", "v": obs_ka_out_b3},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ka_ok else "FAIL",
    decision="accepted" if ka_ok else "refused",
    reason=None if ka_ok else f"rc={proc_ka.returncode} obs={obs_ka_out_b3} exp={exp_ka_out_b3} stderr={proc_ka.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_ka,
    elapsed_ms=dt_ka,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/ka-sub-12",
)

# ----------------------------------------------------------------------------
# Step 4: Independent IEEE-754 correctly-rounded sqrt anchor vs Python math.sqrt
# ----------------------------------------------------------------------------
proc_sq, exec_sq, dt_sq = run_probe_binary(
    PROBE_BIN,
    probe_digest,
    ["--exact", "bd012_probe_sqrt_anchor", "--ignored", "--nocapture"],
)
sq_parsed = parse_probe_json(proc_sq.stdout)
sq_pairs = sq_parsed.get("pairs", []) if isinstance(sq_parsed.get("pairs"), list) else []
sq_mismatches: list[str] = []
for idx, pair in enumerate(sq_pairs):
    if not isinstance(pair, list) or len(pair) != 2:
        sq_mismatches.append(f"idx {idx}: malformed pair")
        continue
    in_bits = int(pair[0], 16)
    got_bits = int(pair[1], 16)
    x = struct.unpack("<d", struct.pack("<Q", in_bits))[0]
    exp_bits = struct.unpack("<Q", struct.pack("<d", math.sqrt(x)))[0]
    if got_bits != exp_bits:
        sq_mismatches.append(f"idx {idx}: in=0x{in_bits:016x} got=0x{got_bits:016x} exp=0x{exp_bits:016x}")

sq_ok = (
    proc_sq.returncode == 0
    and sq_parsed.get("verdict") == "PASS"
    and len(sq_pairs) == 64
    and len(sq_mismatches) == 0
)
writer.emit(
    step="det.sqrt_independent_oracle",
    inputs={"ka_sub_12_manifest": ka_manifest_digest},
    expected={
        "t": "map",
        "v": {
            "checked": {"t": "int", "v": "64"},
            "mismatches": {"t": "int", "v": "0"},
        },
        "src": "spec:IEEE-754-sqrt",
    },
    observed={
        "t": "map",
        "v": {
            "checked": {"t": "int", "v": str(len(sq_pairs))},
            "mismatches": {"t": "int", "v": str(len(sq_mismatches))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if sq_ok else "FAIL",
    decision="accepted" if sq_ok else "refused",
    reason=None if sq_ok else f"rc={proc_sq.returncode} mismatches={sq_mismatches[:3]}",
    refusal=None,
    fault=None,
    exec_rec=exec_sq,
    elapsed_ms=dt_sq,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/sqrt-oracle",
)

# ----------------------------------------------------------------------------
# Step 5: Reduction (PO-NUM-2), incremental hash, map-order, and 10^6 isolation
# ----------------------------------------------------------------------------
proc_pr, exec_pr, dt_pr = run_probe_binary(
    PROBE_BIN,
    probe_digest,
    ["--exact", "bd012_probe_properties", "--ignored", "--nocapture"],
)
pr_parsed = parse_probe_json(proc_pr.stdout)
pr_ok = (
    proc_pr.returncode == 0
    and pr_parsed.get("verdict") == "PASS"
    and pr_parsed.get("domain_streams") == 1000000
    and pr_parsed.get("domain_collisions") == 0
    and pr_parsed.get("incremental_ok") is True
    and pr_parsed.get("map_order_ok") is True
    and str(pr_parsed.get("reduction_bits", "")).startswith("0x")
)
writer.emit(
    step="properties.reduction_incremental_isolation",
    inputs={"stack_lock": stack_lock_digest},
    expected={
        "t": "map",
        "v": {
            "domain_collisions": {"t": "int", "v": "0"},
            "domain_streams": {"t": "int", "v": "1000000"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:BD-012",
    },
    observed={
        "t": "map",
        "v": {
            "domain_collisions": {"t": "int", "v": str(pr_parsed.get("domain_collisions", -1))},
            "domain_streams": {"t": "int", "v": str(pr_parsed.get("domain_streams", -1))},
            "verdict": {"t": "str", "v": str(pr_parsed.get("verdict", "ERR"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if pr_ok else "FAIL",
    decision="accepted" if pr_ok else "refused",
    reason=None if pr_ok else f"rc={proc_pr.returncode} stdout={proc_pr.stdout[:200]} stderr={proc_pr.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_pr,
    elapsed_ms=dt_pr,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/properties",
    seed={"kind": "generator", "value": str(0xBD000012504F0002)},
)

# ----------------------------------------------------------------------------
# Step 6: WorldId shared golden corpus + INV-SUB-23 classification negatives
# ----------------------------------------------------------------------------
proc_wc, exec_wc, dt_wc = run_probe_binary(
    PROBE_BIN,
    probe_digest,
    ["--exact", "bd012_probe_world_and_classification", "--ignored", "--nocapture"],
)
wc_parsed = parse_probe_json(proc_wc.stdout)
wc_ok = (
    proc_wc.returncode == 0
    and wc_parsed.get("verdict") == "PASS"
    and int(wc_parsed.get("valid_worlds", 0)) >= 16
    and int(wc_parsed.get("malformed_rejected", 0)) >= 29
    and int(wc_parsed.get("core_schemas", 0)) >= 25
    and wc_parsed.get("unclassified_caught") is True
    and wc_parsed.get("thread_variant_excluded") is True
)
writer.emit(
    step="world_and_classification.corpus_and_schema",
    inputs={"world_corpus": world_corpus_digest},
    expected={
        "t": "map",
        "v": {
            "thread_variant_excluded": {"t": "str", "v": "true"},
            "unclassified_caught": {"t": "str", "v": "true"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": f"fixture:{world_corpus_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "malformed_rejected": {"t": "int", "v": str(wc_parsed.get("malformed_rejected", -1))},
            "thread_variant_excluded": {"t": "str", "v": str(bool(wc_parsed.get("thread_variant_excluded"))).lower()},
            "unclassified_caught": {"t": "str", "v": str(bool(wc_parsed.get("unclassified_caught"))).lower()},
            "valid_worlds": {"t": "int", "v": str(wc_parsed.get("valid_worlds", -1))},
            "verdict": {"t": "str", "v": str(wc_parsed.get("verdict", "ERR"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if wc_ok else "FAIL",
    decision="accepted" if wc_ok else "refused",
    reason=None if wc_ok else f"rc={proc_wc.returncode} stdout={proc_wc.stdout[:200]} stderr={proc_wc.stderr[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_wc,
    elapsed_ms=dt_wc,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/world-class",
)

# ----------------------------------------------------------------------------
# Steps 7-10: Real `cargo clippy --offline` compile-fail fixtures + positive control
#             in a throwaway workspace copying root Cargo.lock and clippy.toml
# ----------------------------------------------------------------------------
compile_fail_cases = [
    (
        "mutation.clippy_k_crate_platform_exp",
        "k_crate_platform_exp",
        0,
        "data/fixtures/bd-012/compile_fail/k_crate_platform_exp.rs",
        False,
        False,
        ["disallowed_methods", "BD-012 / §43.4:", "fpline_core::det::exp"],
    ),
    (
        "mutation.clippy_k_crate_direct_libm",
        "k_crate_direct_libm",
        1,
        "data/fixtures/bd-012/compile_fail/k_crate_direct_libm.rs",
        False,
        True,
        ["disallowed_methods", "BD-012 / §43.4:", "never libm directly"],
    ),
    (
        "mutation.clippy_mul_add_outside_det",
        "mul_add_outside_det",
        2,
        "data/fixtures/bd-012/compile_fail/mul_add_outside_det.rs",
        False,
        False,
        ["disallowed_methods", "BD-012 / §43.4:", "mul_add is permitted only inside fpline_core::det"],
    ),
]

ctrl_rel = "data/fixtures/bd-012/compile_fail/k_crate_allowed_sqrt_and_det.rs"
ctrl_dig = tl.blake3_file(fpath(ctrl_rel))

ws_members = [
    (fault_cls, fix_rel, need_core, need_libm)
    for _, fault_cls, _, fix_rel, need_core, need_libm, _ in compile_fail_cases
] + [("k_crate_allowed_sqrt_and_det", ctrl_rel, True, False)]

with tempfile.TemporaryDirectory(prefix="bd012-clippy-") as clippy_ws_dir:
    prepare_clippy_workspace(clippy_ws_dir, ws_members)

    for step_name, fault_cls, trial_idx, fix_rel, _nc, _nl, req_tokens in compile_fail_cases:
        fix_dig = tl.blake3_file(fpath(fix_rel))
        proc_cf, exec_cf, dt_cf = run_cargo_clippy_fixture(
            clippy_ws_dir, fault_cls, cargo_digest
        )
        err_blob = proc_cf.stderr + "\n" + proc_cf.stdout
        caught = proc_cf.returncode != 0 and all(tok in err_blob for tok in req_tokens)
        reason_cf = (
            None
            if caught
            else f"rc={proc_cf.returncode} missing {req_tokens} in: {diagnostic_excerpt(proc_cf.stderr, proc_cf.stdout)}"
        )

        writer.emit(
            step=step_name,
            inputs={
                "cargo_lock": cargo_lock_digest,
                "clippy_toml": clippy_toml_digest,
                "fixture": fix_dig,
            },
            expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": "spec:BD-012"},
            observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if caught else "missed"},
            cmp_op="eq",
            verdict="PASS" if caught else "FAIL",
            decision="caught" if caught else "missed",
            reason=reason_cf,
            refusal=None,
            fault={
                "class": fault_cls,
                "library": fixtures_bundle_digest,
                "trial": trial_idx,
                "control": "clippy::disallowed_methods" if caught else "missed",
            },
            exec_rec=exec_cf,
            elapsed_ms=dt_cf,
            gate="GATE-DET-01",
            stage=f"GATE-DET-01/M0/{fault_cls}",
        )

    # Positive control: f64::sqrt + fpline_core::det::exp MUST pass clippy::disallowed_methods
    proc_ctrl, exec_ctrl, dt_ctrl = run_cargo_clippy_fixture(
        clippy_ws_dir, "k_crate_allowed_sqrt_and_det", cargo_digest
    )
    ctrl_ok = (CARGO_BIN != "/usr/bin/false") and (proc_ctrl.returncode == 0)
    writer.emit(
        step="control.clippy_allowed_sqrt_and_det",
        inputs={
            "cargo_lock": cargo_lock_digest,
            "clippy_toml": clippy_toml_digest,
            "fixture": ctrl_dig,
        },
        expected={"t": "int", "v": "0", "src": "spec:BD-012"},
        observed={"t": "int", "v": str(proc_ctrl.returncode)},
        cmp_op="eq",
        verdict="PASS" if ctrl_ok else "FAIL",
        decision="accepted" if ctrl_ok else "refused",
        reason=None
        if ctrl_ok
        else f"rc={proc_ctrl.returncode} diag={diagnostic_excerpt(proc_ctrl.stderr, proc_ctrl.stdout)}",
        refusal=None,
        fault=None,
        exec_rec=exec_ctrl,
        elapsed_ms=dt_ctrl,
        gate="GATE-DET-01",
        stage="GATE-DET-01/M0/clippy-control",
    )

# ----------------------------------------------------------------------------
# Step 11: D-12 / L-6 closure & lifts verification + CONTRACT.md 10-section check
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
d12_errors: list[str] = []
lifts_digest = tl.blake3_file(fpath("registries/lifts.toml"))
core_cargo_digest = tl.blake3_file(fpath("crates/fpline-core/Cargo.toml"))
core_contract_digest = tl.blake3_file(fpath("crates/fpline-core/CONTRACT.md"))

with open(fpath("registries/lifts.toml"), "rb") as f:
    lifts_doc = tomllib.load(f)
if lifts_doc.get("schema_version") != 2:
    d12_errors.append("lifts.toml schema_version != 2")
if lifts_doc.get("lift"):
    d12_errors.append(f"M0 lifts.toml must have 0 [[lift]] rows, found {len(lifts_doc['lift'])}")

for pkg in cl_doc.get("package", []):
    pname = pkg.get("name", "")
    if pname in ("fs-blake3", "fs-math") or pname.startswith("frankensim"):
        d12_errors.append(f"forbidden frankensim crate in Cargo.lock: {pname}")

with open(fpath("crates/fpline-core/CONTRACT.md"), "r", encoding="utf-8") as f:
    contract_text = f.read()
required_headings = [
    "## Purpose",
    "## Inputs",
    "## Outputs",
    "## Invariants",
    "## Refusals",
    "## Determinism class",
    "## Evidence class of outputs",
    "## Validity domain",
    "## Oracles",
    "## Known gaps",
]
pos = -1
for h in required_headings:
    idx = contract_text.find(h)
    if idx < 0 or idx <= pos:
        d12_errors.append(f"CONTRACT.md missing/out-of-order heading {h}")
    else:
        pos = idx

dt_d12 = (tl.time.monotonic_ns() - t0) / 1_000_000.0
d12_ok = len(d12_errors) == 0
writer.emit(
    step="closure.no_frankensim_no_lift_row",
    inputs={
        "cargo_lock": cargo_lock_digest,
        "core_cargo": core_cargo_digest,
        "core_contract": core_contract_digest,
        "lifts": lifts_digest,
    },
    expected={"t": "int", "v": "0", "src": "spec:D-12-L-6"},
    observed={"t": "int", "v": str(len(d12_errors))},
    cmp_op="eq",
    verdict="PASS" if d12_ok else "FAIL",
    decision="accepted" if d12_ok else "refused",
    reason=None if d12_ok else "; ".join(d12_errors)[:400],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_d12,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/d12-l6",
)

# ----------------------------------------------------------------------------
# Step 12: Emit lane digest receipt & compare two lanes (step 6 of BD-012)
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
lane_receipt = {
    "schema": "fpline.bd012_lane_receipt/1",
    "lane_machine": lane_machine,
    "toolchain": tc_channel,
    "blake3_vectors_all_outputs_blake3": observed_b3_agg,
    "ka_sub_12_inputs_blake3": ka_inputs_digest,
    "ka_sub_12_output_blake3": obs_ka_out_b3,
    "exp_max_finite_bits": str(ka_parsed.get("exp_max_finite_bits", "missing")),
    "ln_min_subnormal_bits": str(ka_parsed.get("ln_min_subnormal_bits", "missing")),
}
if RECEIPT_OUT:
    os.makedirs(os.path.dirname(os.path.abspath(RECEIPT_OUT)), exist_ok=True)
    with open(RECEIPT_OUT, "w", encoding="utf-8") as rf:
        rf.write(tl.canonical_json(lane_receipt) + "\n")


def compare_lane_receipts(a: dict, b: dict) -> list[str]:
    diffs: list[str] = []
    for k in (
        "blake3_vectors_all_outputs_blake3",
        "ka_sub_12_inputs_blake3",
        "ka_sub_12_output_blake3",
        "exp_max_finite_bits",
        "ln_min_subnormal_bits",
    ):
        va, vb = a.get(k), b.get(k)
        if not va or va == "missing" or va != vb:
            diffs.append(f"{k}: {va!r} != {vb!r}")
    return diffs


lane_errs: list[str] = []
if COMPARE_A and COMPARE_B:
    with open(COMPARE_A, "r", encoding="utf-8") as fa:
        ra = json.load(fa)
    with open(COMPARE_B, "r", encoding="utf-8") as fb:
        rb = json.load(fb)
    lane_errs = compare_lane_receipts(ra, rb)
    lane_mode = "two_lane_compare"
else:
    # Single-lane mode: verify observed receipt has valid digests AND comparator catches drift.
    if not (b3_ok and ka_ok):
        lane_errs.append("single-lane observed digests incomplete")
    else:
        same_diffs = compare_lane_receipts(lane_receipt, dict(lane_receipt))
        mutated = dict(lane_receipt)
        mutated["ka_sub_12_output_blake3"] = "blake3:" + ("0" * 64)
        drift_diffs = compare_lane_receipts(lane_receipt, mutated)
        if same_diffs:
            lane_errs.append(f"identical comparator reported diffs: {same_diffs}")
        if not any("ka_sub_12_output_blake3" in d for d in drift_diffs):
            lane_errs.append("comparator failed to detect mutated KA-SUB-12 digest")
    lane_mode = "single_lane_receipt_and_comparator_selfcheck"

dt_lane = (tl.time.monotonic_ns() - t0) / 1_000_000.0
lane_ok = len(lane_errs) == 0
lane_receipt_digest = tl.blake3_bytes(tl.canonical_json(lane_receipt).encode("utf-8"))

writer.emit(
    step="lane.emit_and_compare_digests",
    inputs={
        "ka_sub_12_manifest": ka_manifest_digest,
        "lane_receipt": lane_receipt_digest,
    },
    expected={
        "t": "map",
        "v": {
            "diffs": {"t": "int", "v": "0"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:GATE-DET-01",
    },
    observed={
        "t": "map",
        "v": {
            "diffs": {"t": "int", "v": str(len(lane_errs))},
            "lane": {"t": "str", "v": lane_machine},
            "mode": {"t": "str", "v": lane_mode},
            "verdict": {"t": "str", "v": "PASS" if lane_ok else "FAIL"},
        },
    },
    cmp_op="eq",
    verdict="PASS" if lane_ok else "FAIL",
    decision="accepted" if lane_ok else "refused",
    reason=None if lane_ok else "; ".join(lane_errs)[:400],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_lane,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/lane-compare",
)

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if (
    receipt["verdict"] != "PASS"
    or receipt.get("steps_not_run", 1) != 0
    or receipt.get("steps_pass", 0) <= 0
    or receipt.get("steps_fail", 1) != 0
):
    for rec in writer.records:
        if rec.get("verdict") != "PASS" and rec.get("step") not in ("run.start", "run.end"):
            print(
                f"FAIL seq={rec.get('seq')} step={rec.get('step')} "
                f"verdict={rec.get('verdict')} reason={rec.get('reason')}",
                file=sys.stderr,
            )
    sys.exit(1)
PY
