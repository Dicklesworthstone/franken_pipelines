#!/usr/bin/env bash
# BD-012 end-to-end verification script (GATE-DET-01 M0 hash + det half, §0.3, §6.3,
# §39.4, §40.2 FD-CORE-00, §41.7, §43.1, §43.4, §57.2, REVIEW-falsepass-3 12.1–12.5).
#
# Usage:
#   tests/e2e/bd-012-core-determinism.sh [LOG_OUT_PATH]
#   tests/e2e/bd-012-core-determinism.sh --compare-only LANE_A.json LANE_B.json
#   tests/e2e/bd-012-core-determinism.sh [LOG_OUT_PATH] --compare-lanes LANE_A.json LANE_B.json
#
# Environment:
#   FPLINE_CORE_TEST_BIN   Prebuilt compiled `e2e_bd_012` test binary (passed by
#                          crates/fpline-core/tests/e2e_bd_012.rs via current_exe()).
#   FPLINE_CARGO_BIN       Active toolchain `cargo` binary used on the worker for offline
#                          `cargo clippy --offline` on throwaway crates.
#   FPLINE_TESTLOG_OUT     Optional NDJSON log output path.
#   FPLINE_LANE_RECEIPT_OUT Optional output path for this lane's observed digest receipt JSON.
#   XTASK_BIN              If set to /usr/bin/false without FPLINE_CORE_TEST_BIN, forces
#                          no-compile Mac smoke mode.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
cd "$REPO_ROOT" || exit 1

LOG_PATH="${FPLINE_TESTLOG_OUT:-}"
COMPARE_A=""
COMPARE_B=""
COMPARE_ONLY="0"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --compare-lanes)
      COMPARE_A="${2:-}"
      COMPARE_B="${3:-}"
      shift 3
      ;;
    --compare-only)
      COMPARE_A="${2:-}"
      COMPARE_B="${3:-}"
      COMPARE_ONLY="1"
      shift 3
      ;;
    --log-out)
      LOG_PATH="${2:-}"
      shift 2
      ;;
    -h|--help)
      echo "Usage: $0 [LOG_OUT_PATH] [--compare-lanes LANE_A.json LANE_B.json] [--compare-only LANE_A.json LANE_B.json]"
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

if [[ "$COMPARE_ONLY" == "1" ]]; then
  export FPLINE_E2E_COMPARE_A="$COMPARE_A"
  export FPLINE_E2E_COMPARE_B="$COMPARE_B"
  python3 - <<'PY'
import json
import os
import sys

ca = os.environ.get("FPLINE_E2E_COMPARE_A", "")
cb = os.environ.get("FPLINE_E2E_COMPARE_B", "")
if not ca or not cb:
    print("ERROR: --compare-only requires two receipt JSON paths", file=sys.stderr)
    sys.exit(2)

with open(ca, "r", encoding="utf-8") as fa:
    ra = json.load(fa)
with open(cb, "r", encoding="utf-8") as fb:
    rb = json.load(fb)

errs: list[str] = []
expected_schema = "fpline.bd012_lane_receipt/1"
valid_profiles = ("debug", "release")
if ra.get("schema") != expected_schema or rb.get("schema") != expected_schema:
    errs.append(f"invalid_receipt_schema: {ra.get('schema')!r} vs {rb.get('schema')!r}")

id_a = (ra.get("lane_machine", ""), ra.get("lane_profile", ""))
id_b = (rb.get("lane_machine", ""), rb.get("lane_profile", ""))
if id_a[1] not in valid_profiles or id_b[1] not in valid_profiles:
    errs.append(f"invalid_lane_profile: {id_a[1]!r} vs {id_b[1]!r} (must be debug or release)")
if not id_a[0] or not id_b[0] or id_a == id_b:
    errs.append(f"same_lane_comparison_forbidden: {id_a!r} vs {id_b!r}")

tc_a, tc_b = ra.get("toolchain", ""), rb.get("toolchain", "")
if not tc_a or not tc_b or tc_a != tc_b:
    errs.append(f"toolchain_mismatch: {tc_a!r} != {tc_b!r}")

for k in (
    "blake3_vectors_all_outputs_blake3",
    "ka_sub_12_inputs_blake3",
    "ka_sub_12_output_blake3",
    "ka_sub_12_output_sha256",
    "exp_max_finite_bits",
    "ln_min_subnormal_bits",
):
    va, vb = ra.get(k), rb.get(k)
    if not va or va == "missing" or va != vb:
        errs.append(f"digest_drift({k}): {va!r} != {vb!r}")

if errs:
    print(json.dumps({"verdict": "FAIL", "errors": errs}, sort_keys=True), file=sys.stderr)
    sys.exit(1)
print(json.dumps({"verdict": "PASS", "lane_a": list(id_a), "lane_b": list(id_b), "toolchain": tc_a}, sort_keys=True))
PY
  exit $?
fi

DEFAULT_LOG_DIR="${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fpline-e2e"
if [[ -z "$LOG_PATH" ]]; then
  LOG_PATH="$DEFAULT_LOG_DIR/bd-012-core-determinism.ndjson"
fi
mkdir -p "$(dirname -- "$LOG_PATH")"

PROBE_BIN="${FPLINE_CORE_TEST_BIN:-}"
if [[ -z "$PROBE_BIN" && -n "${XTASK_BIN:-}" ]]; then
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


def exact_binary64_sqrt_bits(bits: int) -> int:
    """Exact IEEE-754 binary64 sqrt via integer math.isqrt with round-to-nearest-even (12.2).

    Never calls host math.sqrt. Valid for all finite non-negative binary64 bit patterns.
    """
    if bits < 0 or bits >= 0x7FF0_0000_0000_0000:
        raise ValueError(f"out-of-domain binary64 bits: 0x{bits:016x}")
    if bits == 0:
        return 0
    e_field = (bits >> 52) & 0x7FF
    frac = bits & ((1 << 52) - 1)
    if e_field == 0:
        m = frac
        exp_e = -1022
        while m < (1 << 52):
            m <<= 1
            exp_e -= 1
    else:
        m = (1 << 52) | frac
        exp_e = e_field - 1023
    if (exp_e & 1) == 0:
        e_out = exp_e // 2
        scaled = m << 54
    else:
        e_out = (exp_e - 1) // 2
        scaled = m << 55
    s = math.isqrt(scaled)
    rem = scaled - s * s
    q = s >> 1
    half = s & 1
    if half == 1 and (rem > 0 or (q & 1) == 1):
        q += 1
    if q == (1 << 53):
        q >>= 1
        e_out += 1
    return ((e_out + 1023) << 52) | (q & ((1 << 52) - 1))


def build_sqrt_input_set() -> list[int]:
    """Python-owned distinct binary64 sqrt test set: required edges + seeded random values."""
    edges = [
        0x0000_0000_0000_0000,  # +0.0
        0x0000_0000_0000_0001,  # 5e-324 smallest subnormal
        0x0000_0000_0000_0002,  # 2 * min subnormal
        0x0000_0000_0000_0003,
        0x000F_FFFF_FFFF_FFFF,  # largest subnormal
        0x0010_0000_0000_0000,  # MIN_POSITIVE
        0x0010_0000_0000_0001,
        0x3FD0_0000_0000_0000,  # 0.25
        0x3FE0_0000_0000_0000,  # 0.5
        0x3FEF_FFFF_FFFF_FFFF,  # 1.0 - ulp/2
        0x3FF0_0000_0000_0000,  # 1.0
        0x3FF0_0000_0000_0001,  # 1.0 + ulp
        0x4000_0000_0000_0000,  # 2.0
        0x4008_0000_0000_0000,  # 3.0
        0x4010_0000_0000_0000,  # 4.0
        0x4022_0000_0000_0000,  # 9.0
        0x7FEF_FFFF_FFFF_FFFE,  # MAX - ulp
        0x7FEF_FFFF_FFFF_FFFF,  # MAX
    ]
    seen = set(edges)
    out = list(edges)
    state = 0xBD00_0012_5052_0064
    while len(out) < 82:
        state = (state + 0x9E37_79B9_7F4A_7C15) & 0xFFFF_FFFF_FFFF_FFFF
        z = state
        z = ((z ^ (z >> 30)) * 0xBF58_476D_1CE4_E5B9) & 0xFFFF_FFFF_FFFF_FFFF
        z = ((z ^ (z >> 27)) * 0x94D0_49BB_1331_11EB) & 0xFFFF_FFFF_FFFF_FFFF
        z = z ^ (z >> 31)
        cand = z % 0x7FF0_0000_0000_0000
        if cand not in seen:
            seen.add(cand)
            out.append(cand)
    assert len(set(out)) == len(out) and len(out) == 82
    return out


def run_probe_binary(
    bin_path: str,
    bin_digest: str,
    argv_tail: list[str],
    extra_env: dict[str, str] | None = None,
    timeout_s: float = 120.0,
) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    resolved = os.path.realpath(bin_path)
    env_allow = tl.allowlisted_env()
    proc_env = dict(os.environ)
    if extra_env:
        proc_env.update(extra_env)
    t0 = tl.time.monotonic_ns()
    proc = subprocess.run(
        [resolved, *argv_tail],
        cwd=REPO_ROOT,
        env=proc_env,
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


def _toml_val(val) -> str:
    if isinstance(val, bool):
        return "true" if val else "false"
    if isinstance(val, int):
        return str(val)
    if isinstance(val, str):
        return json.dumps(val)
    if isinstance(val, dict):
        return "{ " + ", ".join(f"{k} = {_toml_val(v)}" for k, v in val.items()) + " }"
    raise ValueError(f"unsupported [workspace.lints] value: {val!r}")


def _fixture_has_inline_lint_deny(path: str) -> bool:
    with open(path, "r", encoding="utf-8") as f:
        for raw in f:
            code = raw.split("//", 1)[0].strip()
            if code.startswith("#![deny(") or code.startswith("#![forbid(clippy"):
                return True
    return False


def prepare_clippy_workspace(ws_dir: str, members: list[tuple[str, str, bool, bool]]) -> None:
    """Hermetic throwaway Cargo workspace inheriting the REAL root [workspace.lints] (7.2)."""
    shutil.copy2(fpath("Cargo.lock"), os.path.join(ws_dir, "Cargo.lock"))
    shutil.copy2(fpath("clippy.toml"), os.path.join(ws_dir, "clippy.toml"))
    shutil.copy2(fpath("rust-toolchain.toml"), os.path.join(ws_dir, "rust-toolchain.toml"))

    with open(fpath("Cargo.toml"), "rb") as rf:
        root_cargo = tomllib.load(rf)
    ws_lints = root_cargo.get("workspace", {}).get("lints", {})
    lint_blocks: list[str] = []
    for tool_name, table in ws_lints.items():
        if isinstance(table, dict):
            lines = [f"[workspace.lints.{tool_name}]"]
            for lint_name, lint_cfg in table.items():
                lines.append(f"{lint_name} = {_toml_val(lint_cfg)}")
            lint_blocks.append("\n".join(lines))
    lints_section = ("\n\n" + "\n\n".join(lint_blocks) + "\n") if lint_blocks else ""

    member_lines = ",\n".join(f'    "{crate_name}"' for crate_name, _, _, _ in members)
    with open(os.path.join(ws_dir, "Cargo.toml"), "w", encoding="utf-8") as f:
        f.write(
            "[workspace]\n"
            'resolver = "3"\n'
            "members = [\n"
            f"{member_lines},\n"
            "]"
            f"{lints_section}"
        )

    core_path_toml = json.dumps(fpath("crates/fpline-core"))
    for crate_name, fix_rel, need_core, need_libm in members:
        fix_abs = fpath(fix_rel)
        if _fixture_has_inline_lint_deny(fix_abs):
            raise AssertionError(
                f"{fix_rel} must not hardcode inline #![deny(...)]; it must inherit [workspace.lints]"
            )
        pkg_dir = os.path.join(ws_dir, crate_name)
        src_dir = os.path.join(pkg_dir, "src")
        os.makedirs(src_dir, exist_ok=True)
        shutil.copy2(fix_abs, os.path.join(src_dir, "lib.rs"))
        shutil.copy2(fpath("clippy.toml"), os.path.join(pkg_dir, "clippy.toml"))
        deps: list[str] = []
        if need_core:
            deps.append(f"fpline-core = {{ path = {core_path_toml} }}")
        if need_libm:
            deps.append('libm = { version = "=0.2.15", default-features = false, features = ["force-soft-floats"] }')
        deps_block = "\n".join(deps)
        with open(os.path.join(pkg_dir, "Cargo.toml"), "w", encoding="utf-8") as f:
            f.write(
                "[package]\n"
                f'name = "{crate_name}"\n'
                'version = "0.1.0"\n'
                'edition = "2024"\n'
                "publish = false\n\n"
                "[dependencies]\n"
                f"{deps_block}\n\n"
                "[lints]\n"
                "workspace = true\n"
            )


def run_cargo_clippy_fixture(
    ws_dir: str,
    crate_name: str,
    cargo_digest: str,
) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    manifest_path = os.path.join(ws_dir, "Cargo.toml")
    target_dir = os.path.join(ws_dir, "target")
    # No CLI `-D clippy::disallowed_methods`: enforcement MUST come strictly from the
    # real root `[workspace.lints]` inherited via `[lints] workspace = true` (7.2).
    argv = [
        "clippy",
        "--offline",
        "--no-deps",
        "--manifest-path",
        manifest_path,
        "-p",
        crate_name,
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
fd_core_toml_digest = tl.blake3_file(fpath("registries/fd-core-00.toml"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
clippy_toml_digest = tl.blake3_file(fpath("clippy.toml"))
toolchain_digest = tl.blake3_file(fpath("rust-toolchain.toml"))
cargo_lock_digest = tl.blake3_file(fpath("Cargo.lock"))
adr_digest = tl.blake3_file(fpath("docs/adr/ADR-SUB-001.md"))
vectors_digest = tl.blake3_file(fpath("crates/fpline-core/fixtures/blake3/test_vectors.json"))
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
    [stack_lock_digest, fd_core_toml_digest, budgets_digest, fixtures_bundle_digest],
)

writer = tl.TestlogWriter(
    bead="BD-012",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "adr_sub_001": adr_digest,
        "bin:cargo": cargo_digest,
        "bin:fpline_core_test": probe_digest,
        "cargo_lock": cargo_lock_digest,
        "clippy_toml": clippy_toml_digest,
        "commit": commit_dig,
        "fd_core_00_toml": fd_core_toml_digest,
        "fixtures": fixtures_bundle_digest,
        "registry": budgets_digest,
        "stack_lock": stack_lock_digest,
        "toolchain": toolchain_digest,
    },
    git_label=git_label,
)

with open(fpath("fixtures/golden/det/ka-sub-12/manifest.toml"), "rb") as f:
    ka_manifest = tomllib.load(f)

# ----------------------------------------------------------------------------
# Step 1: Toolchain, FD-CORE-00 pins (franken-stack.lock + fd-core-00.toml + Cargo.lock),
#         ADR-SUB-001 presence, and official BLAKE3 test_vectors.json SHA-256 pin.
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
pin_errors: list[str] = []

with open(fpath("rust-toolchain.toml"), "rb") as f:
    tc_doc = tomllib.load(f)
tc_channel = tc_doc.get("toolchain", {}).get("channel", "")
if tc_channel != "nightly-2026-08-31":
    pin_errors.append(f"toolchain mismatch: {tc_channel}")

with open(fpath("Cargo.lock"), "rb") as f:
    cl_doc = tomllib.load(f)
cl_pkgs = {(p.get("name"), p.get("version")): p.get("checksum", "") for p in cl_doc.get("package", [])}

with open(fpath("franken-stack.lock"), "rb") as f:
    sl_doc = tomllib.load(f)
fd_core = next((r for r in sl_doc.get("foundation", []) if r.get("id") == "FD-CORE-00"), None)
if fd_core is None:
    pin_errors.append("franken-stack.lock missing FD-CORE-00 row")
else:
    by_name = {c.get("name"): c for c in fd_core.get("crates", []) if isinstance(c, dict)}
    for cname, expected_ver in [("blake3", "1.8.2"), ("libm", "0.2.15")]:
        c_row = by_name.get(cname)
        if not c_row:
            pin_errors.append(f"FD-CORE-00 missing crates entry for {cname}")
            continue
        pin_ver = str(c_row.get("pin", "")).lstrip("=")
        lock_cs = cl_pkgs.get((cname, expected_ver), "")
        if pin_ver != expected_ver:
            pin_errors.append(f"FD-CORE-00 {cname} pin={pin_ver} != {expected_ver}")
        if not lock_cs or c_row.get("checksum") != lock_cs:
            pin_errors.append(f"FD-CORE-00 {cname} checksum != Cargo.lock {lock_cs}")

with open(fpath("registries/fd-core-00.toml"), "rb") as f:
    fdc_doc = tomllib.load(f)
for pkg in fdc_doc.get("packages", []):
    pname, pver, pcs = pkg.get("name"), pkg.get("version"), pkg.get("checksum")
    if cl_pkgs.get((pname, pver)) != pcs:
        pin_errors.append(f"fd-core-00.toml {pname}@{pver} checksum != Cargo.lock")

vec_sha = sha256_file(fpath("crates/fpline-core/fixtures/blake3/test_vectors.json"))
if vec_sha != PINNED_BLAKE3_VECTORS_SHA256:
    pin_errors.append(f"blake3 test_vectors.json sha256 mismatch: {vec_sha}")

with open(fpath("docs/adr/ADR-SUB-001.md"), "r", encoding="utf-8") as f:
    adr_text = f.read()
if "Status:" not in adr_text:
    pin_errors.append("docs/adr/ADR-SUB-001.md missing Status line")

lane_machine = tl.detect_lane()
dt_pins = (tl.time.monotonic_ns() - t0) / 1_000_000.0
pins_ok = len(pin_errors) == 0

writer.emit(
    step="provenance.lane_and_fd_core_00_pins",
    inputs={
        "adr_sub_001": adr_digest,
        "blake3_vectors": vectors_digest,
        "cargo_lock": cargo_lock_digest,
        "fd_core_00_toml": fd_core_toml_digest,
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
    reason=None if b3_ok else f"rc={proc_b3.returncode} diag={diagnostic_excerpt(proc_b3.stderr, proc_b3.stdout)}",
    refusal=None,
    fault=None,
    exec_rec=exec_b3,
    elapsed_ms=dt_b3,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/blake3",
)

# ----------------------------------------------------------------------------
# Step 3: KA-SUB-12 10,000-input det corpus vs BOTH pinned output digests + det_crate_checksum (12.1)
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
exp_ka_out_sha = str(ka_manifest.get("expected_output_sha256", ""))
exp_exp_max = str(ka_manifest.get("exp_max_finite_bits", ""))
exp_ln_sub = str(ka_manifest.get("ln_min_subnormal_bits", ""))
exp_det_ver = str(ka_manifest.get("det_crate_version", ""))
exp_det_cs = str(ka_manifest.get("det_crate_checksum", ""))
delta_sec = ka_manifest.get("delta_from_pre_upstream", {})
delta_recs = ka_manifest.get("delta_record", [])
exp_prior_b3 = str(delta_sec.get("prior_output_blake3", ""))
exp_prior_sha = str(delta_sec.get("prior_output_sha256", ""))
exp_delta_cnt = int(delta_sec.get("delta_count", -1))
exp_unchanged = int(delta_sec.get("unchanged_records", -1))

actual_ka_in_sha = sha256_file(fpath("fixtures/golden/det/ka-sub-12/inputs.bin"))
lock_libm_cs = cl_pkgs.get(("libm", exp_det_ver), "")
obs_ka_out_b3 = str(ka_parsed.get("output_blake3", "missing"))
obs_ka_out_sha = str(ka_parsed.get("output_sha256", "missing"))
obs_prior_b3 = str(ka_parsed.get("prior_output_blake3", "missing"))
obs_prior_sha = str(ka_parsed.get("prior_output_sha256", "missing"))
obs_delta_cnt = ka_parsed.get("delta_verified_count", -1)
ka_ok = (
    proc_ka.returncode == 0
    and ka_parsed.get("verdict") == "PASS"
    and ka_parsed.get("count") == 10000
    and ka_inputs_digest == exp_ka_in_b3
    and actual_ka_in_sha == exp_ka_in_sha
    and ka_parsed.get("inputs_blake3") == exp_ka_in_b3
    and ka_parsed.get("inputs_sha256") == exp_ka_in_sha
    and obs_ka_out_b3 == exp_ka_out_b3
    and obs_ka_out_sha == exp_ka_out_sha
    and exp_delta_cnt > 0
    and exp_delta_cnt == len(delta_recs)
    and exp_delta_cnt + exp_unchanged == 10000
    and obs_delta_cnt == exp_delta_cnt
    and obs_prior_b3 == exp_prior_b3
    and obs_prior_sha == exp_prior_sha
    and bool(lock_libm_cs)
    and exp_det_cs == lock_libm_cs
    and ka_parsed.get("exp_max_finite_bits") == exp_exp_max
    and ka_parsed.get("ln_min_subnormal_bits") == exp_ln_sub
)
writer.emit(
    step="det.ka_sub_12_golden",
    inputs={
        "cargo_lock": cargo_lock_digest,
        "ka_sub_12_inputs": ka_inputs_digest,
        "ka_sub_12_manifest": ka_manifest_digest,
    },
    expected={
        "t": "map",
        "v": {
            "count": {"t": "int", "v": "10000"},
            "delta_verified_count": {"t": "int", "v": str(exp_delta_cnt)},
            "det_crate_checksum": {"t": "str", "v": exp_det_cs},
            "exp_max_finite_bits": {"t": "str", "v": exp_exp_max},
            "ln_min_subnormal_bits": {"t": "str", "v": exp_ln_sub},
            "output_blake3": {"t": "digest", "v": exp_ka_out_b3} if tl.BLAKE3_RE.match(exp_ka_out_b3) else {"t": "str", "v": exp_ka_out_b3},
            "output_sha256": {"t": "str", "v": exp_ka_out_sha},
            "prior_output_blake3": {"t": "digest", "v": exp_prior_b3} if tl.BLAKE3_RE.match(exp_prior_b3) else {"t": "str", "v": exp_prior_b3},
            "prior_output_sha256": {"t": "str", "v": exp_prior_sha},
        },
        "src": f"fixture:{ka_manifest_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "count": {"t": "int", "v": str(ka_parsed.get("count", -1))},
            "delta_verified_count": {"t": "int", "v": str(obs_delta_cnt)},
            "det_crate_checksum": {"t": "str", "v": lock_libm_cs or "missing"},
            "exp_max_finite_bits": {"t": "str", "v": str(ka_parsed.get("exp_max_finite_bits", "missing"))},
            "ln_min_subnormal_bits": {"t": "str", "v": str(ka_parsed.get("ln_min_subnormal_bits", "missing"))},
            "output_blake3": {"t": "digest", "v": obs_ka_out_b3} if tl.BLAKE3_RE.match(obs_ka_out_b3) else {"t": "str", "v": obs_ka_out_b3},
            "output_sha256": {"t": "str", "v": obs_ka_out_sha},
            "prior_output_blake3": {"t": "digest", "v": obs_prior_b3} if tl.BLAKE3_RE.match(obs_prior_b3) else {"t": "str", "v": obs_prior_b3},
            "prior_output_sha256": {"t": "str", "v": obs_prior_sha},
        },
    },
    cmp_op="eq",
    verdict="PASS" if ka_ok else "FAIL",
    decision="accepted" if ka_ok else "refused",
    reason=None if ka_ok else (
        f"rc={proc_ka.returncode} obs_b3={obs_ka_out_b3} exp_b3={exp_ka_out_b3} "
        f"obs_sha={obs_ka_out_sha} exp_sha={exp_ka_out_sha} lock_libm={lock_libm_cs} "
        f"diag={diagnostic_excerpt(proc_ka.stderr, proc_ka.stdout)}"
    ),
    refusal=None,
    fault=None,
    exec_rec=exec_ka,
    elapsed_ms=dt_ka,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/ka-sub-12",
)

# ----------------------------------------------------------------------------
# Step 4: Exact IEEE-754 binary64 sqrt oracle via integer math.isqrt RNE (12.2)
#         Python owns the distinct input set and never calls host math.sqrt.
# ----------------------------------------------------------------------------
sqrt_inputs = build_sqrt_input_set()
sqrt_inputs_text = "\n".join(f"0x{b:016x}" for b in sqrt_inputs) + "\n"
sqrt_inputs_digest = tl.blake3_bytes(sqrt_inputs_text.encode("utf-8"))

with tempfile.TemporaryDirectory(prefix="bd012-sqrt-") as sqrt_dir:
    sqrt_in_path = os.path.join(sqrt_dir, "sqrt_inputs.txt")
    with open(sqrt_in_path, "w", encoding="utf-8") as sf:
        sf.write(sqrt_inputs_text)
    proc_sq, exec_sq, dt_sq = run_probe_binary(
        PROBE_BIN,
        probe_digest,
        ["--exact", "bd012_probe_sqrt_anchor", "--ignored", "--nocapture"],
        extra_env={"FPLINE_SQRT_INPUTS_FILE": sqrt_in_path},
    )

sq_parsed = parse_probe_json(proc_sq.stdout)
sq_pairs = sq_parsed.get("pairs", []) if isinstance(sq_parsed.get("pairs"), list) else []
sq_mismatches: list[str] = []
seen_in: set[int] = set()
if len(sq_pairs) != len(sqrt_inputs):
    sq_mismatches.append(f"count mismatch: got {len(sq_pairs)}, expected {len(sqrt_inputs)}")
for idx, (exp_in, pair) in enumerate(zip(sqrt_inputs, sq_pairs)):
    if not isinstance(pair, list) or len(pair) != 2:
        sq_mismatches.append(f"idx {idx}: malformed pair")
        continue
    in_bits = int(pair[0], 16)
    got_bits = int(pair[1], 16)
    if in_bits != exp_in:
        sq_mismatches.append(f"idx {idx}: input echo mismatch 0x{in_bits:016x} != 0x{exp_in:016x}")
        continue
    seen_in.add(in_bits)
    exp_bits = exact_binary64_sqrt_bits(in_bits)
    if got_bits != exp_bits:
        sq_mismatches.append(f"idx {idx}: in=0x{in_bits:016x} got=0x{got_bits:016x} exp=0x{exp_bits:016x}")

sq_ok = (
    proc_sq.returncode == 0
    and sq_parsed.get("verdict") == "PASS"
    and len(sq_pairs) == len(sqrt_inputs)
    and len(seen_in) == len(sqrt_inputs)
    and len(sq_mismatches) == 0
)
writer.emit(
    step="det.sqrt_independent_oracle",
    inputs={"sqrt_inputs": sqrt_inputs_digest},
    expected={
        "t": "map",
        "v": {
            "checked": {"t": "int", "v": str(len(sqrt_inputs))},
            "distinct_inputs": {"t": "int", "v": str(len(sqrt_inputs))},
            "mismatches": {"t": "int", "v": "0"},
        },
        "src": "spec:IEEE-754-isqrt-RNE",
    },
    observed={
        "t": "map",
        "v": {
            "checked": {"t": "int", "v": str(len(sq_pairs))},
            "distinct_inputs": {"t": "int", "v": str(len(seen_in))},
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
    seed={"kind": "generator", "value": str(0xBD00_0012_5052_0064)},
)

# ----------------------------------------------------------------------------
# Step 5: Reduction (PO-NUM-2 + duplicate-key guard), NaN guards, incremental hash, 10^6 isolation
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
    and pr_parsed.get("duplicate_key_rejected") is True
    and pr_parsed.get("nan_guards_ok") is True
    and pr_parsed.get("incremental_ok") is True
    and pr_parsed.get("domain_streams") == 1000000
    and pr_parsed.get("domain_collisions") == 0
    and str(pr_parsed.get("reduction_bits", "")).startswith("0x")
)
writer.emit(
    step="properties.reduction_nan_isolation",
    inputs={"bin:fpline_core_test": probe_digest},
    expected={
        "t": "map",
        "v": {
            "domain_collisions": {"t": "int", "v": "0"},
            "domain_streams": {"t": "int", "v": "1000000"},
            "duplicate_key_rejected": {"t": "bool", "v": True},
            "nan_guards_ok": {"t": "bool", "v": True},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:BD-012",
    },
    observed={
        "t": "map",
        "v": {
            "domain_collisions": {"t": "int", "v": str(pr_parsed.get("domain_collisions", -1))},
            "domain_streams": {"t": "int", "v": str(pr_parsed.get("domain_streams", -1))},
            "duplicate_key_rejected": {"t": "bool", "v": bool(pr_parsed.get("duplicate_key_rejected"))},
            "nan_guards_ok": {"t": "bool", "v": bool(pr_parsed.get("nan_guards_ok"))},
            "verdict": {"t": "str", "v": str(pr_parsed.get("verdict", "ERR"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if pr_ok else "FAIL",
    decision="accepted" if pr_ok else "refused",
    reason=None if pr_ok else f"rc={proc_pr.returncode} diag={diagnostic_excerpt(proc_pr.stderr, proc_pr.stdout)}",
    refusal=None,
    fault=None,
    exec_rec=exec_pr,
    elapsed_ms=dt_pr,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/properties",
)

# ----------------------------------------------------------------------------
# Step 6: WorldId shared golden corpus (exact IdError variants) + ThreadVariant exclusion (12.4)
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
    and int(wc_parsed.get("malformed_exact_matched", 0)) >= 30
    and wc_parsed.get("thread_variant_excluded") is True
)
writer.emit(
    step="world_and_classification.corpus_and_schema",
    inputs={"world_corpus": world_corpus_digest},
    expected={
        "t": "map",
        "v": {
            "thread_variant_excluded": {"t": "bool", "v": True},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": f"fixture:{world_corpus_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "malformed_exact_matched": {"t": "int", "v": str(wc_parsed.get("malformed_exact_matched", -1))},
            "thread_variant_excluded": {"t": "bool", "v": bool(wc_parsed.get("thread_variant_excluded"))},
            "valid_worlds": {"t": "int", "v": str(wc_parsed.get("valid_worlds", -1))},
            "verdict": {"t": "str", "v": str(wc_parsed.get("verdict", "ERR"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if wc_ok else "FAIL",
    decision="accepted" if wc_ok else "refused",
    reason=None if wc_ok else f"rc={proc_wc.returncode} diag={diagnostic_excerpt(proc_wc.stderr, proc_wc.stdout)}",
    refusal=None,
    fault=None,
    exec_rec=exec_wc,
    elapsed_ms=dt_wc,
    gate="GATE-DET-01",
    stage="GATE-DET-01/M0/world-class",
)

# ----------------------------------------------------------------------------
# Steps 7-11: Real `cargo clippy --offline` compile-fail fixtures (incl. libm::expf)
#             + positive control in throwaway workspace (12.3 + msg 40396)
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
        "mutation.clippy_k_crate_direct_libm_expf",
        "k_crate_direct_libm_expf",
        2,
        "data/fixtures/bd-012/compile_fail/k_crate_direct_libm_expf.rs",
        False,
        True,
        ["disallowed_methods", "BD-012 / §43.4:", "never libm directly"],
    ),
    (
        "mutation.clippy_mul_add_outside_det",
        "mul_add_outside_det",
        3,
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
        proc_cf, exec_cf, dt_cf = run_cargo_clippy_fixture(clippy_ws_dir, fault_cls, cargo_digest)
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
        reason=None if ctrl_ok else f"rc={proc_ctrl.returncode} diag={diagnostic_excerpt(proc_ctrl.stderr, proc_ctrl.stdout)}",
        refusal=None,
        fault=None,
        exec_rec=exec_ctrl,
        elapsed_ms=dt_ctrl,
        gate="GATE-DET-01",
        stage="GATE-DET-01/M0/clippy-control",
    )

# ----------------------------------------------------------------------------
# Step 12: D-12 / L-6 closure, [workspace.lints], and CONTRACT.md 10-section check
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
d12_errors: list[str] = []
lifts_digest = tl.blake3_file(fpath("registries/lifts.toml"))
root_cargo_digest = tl.blake3_file(fpath("Cargo.toml"))
core_cargo_digest = tl.blake3_file(fpath("crates/fpline-core/Cargo.toml"))
core_contract_digest = tl.blake3_file(fpath("crates/fpline-core/CONTRACT.md"))

def check_zero_lifts_toml(raw_text: str) -> tuple[bool, str]:
    """Real stdlib tomllib check: `lift` must be absent or an empty list (never non-list or non-empty)."""
    try:
        doc = tomllib.loads(raw_text)
    except Exception as exc:
        return False, f"invalid TOML: {exc}"
    if "lift" not in doc:
        return True, "absent"
    lift_val = doc.get("lift", [])
    if isinstance(lift_val, list) and len(lift_val) == 0:
        return True, "empty_array"
    return False, f"forbidden `lift` entry ({type(lift_val).__name__}: {lift_val!r})"


with open(fpath("registries/lifts.toml"), "r", encoding="utf-8") as f:
    lifts_raw = f.read()
lifts_ok, lifts_detail = check_zero_lifts_toml(lifts_raw)
if not lifts_ok:
    d12_errors.append(f"M0 lifts.toml failed zero-lift check: {lifts_detail}")
else:
    lifts_doc = tomllib.loads(lifts_raw)
    if lifts_doc.get("schema_version") != 2:
        d12_errors.append("lifts.toml schema_version != 2")

# Verify the real tomllib zero-lift predicate against the full TOML edge matrix.
for edge_label, edge_src, expect_ok in [
    ("comment_only", "# [[lift]] comment\nschema_version = 2\n", True),
    ("single_quoted_hash", "schema_version = 2\nnote = 'a # [[lift]]'\n", True),
    ("single_quoted_dquote_comment", "schema_version = 2\nnote = 'a\"b' # [[lift]]\n", True),
    ("multiline_basic_lift", 'schema_version = 2\nnote = """\n[[lift]]\n"""\n', True),
    ("multiline_literal_lift", "schema_version = 2\nnote = '''\n[[lift]]\n'''\n", True),
    ("empty_lift_array", "schema_version = 2\nlift = []\n", True),
    ("standard_lift", 'schema_version = 2\n[[lift]]\nsource = "a"\n', False),
    ("spaced_brackets_lift", 'schema_version = 2\n[[ lift ]]\nsource = "a"\n', False),
    ("quoted_table_key_lift", 'schema_version = 2\n[["lift"]]\nsource = "a"\n', False),
    ("empty_lift_table", "schema_version = 2\n[lift]\n", False),
    ("dotted_lift_subtable", 'schema_version = 2\n[lift.sub]\nsource = "a"\n', False),
    ("inline_lift_array", 'schema_version = 2\nlift = [{ source = "a" }]\n', False),
    ("scalar_empty_string_lift", 'schema_version = 2\nlift = ""\n', False),
]:
    got_ok, got_msg = check_zero_lifts_toml(edge_src)
    if got_ok != expect_ok:
        d12_errors.append(f"lifts edge matrix `{edge_label}` expected ok={expect_ok}, got ok={got_ok} ({got_msg})")

for pkg in cl_doc.get("package", []):
    pname = pkg.get("name", "")
    if pname in ("fs-blake3", "fs-math") or pname.startswith("frankensim"):
        d12_errors.append(f"forbidden frankensim crate in Cargo.lock: {pname}")

with open(fpath("Cargo.toml"), "rb") as f:
    root_cargo_doc = tomllib.load(f)
ws_clippy = root_cargo_doc.get("workspace", {}).get("lints", {}).get("clippy", {})
if ws_clippy.get("disallowed_methods") != "deny":
    d12_errors.append("root Cargo.toml missing [workspace.lints.clippy] disallowed_methods = deny")

# Per plan §43.4, `clippy::disallowed_methods` applies to every product K/E/S0 crate (`fpline-*`).
# `xtask` is std-only workspace verification tooling outside K/E/S0 product scope and is
# intentionally excluded from `[lints] workspace = true`.
fpline_members_checked = 0
for member in root_cargo_doc.get("workspace", {}).get("members", []):
    crate_dir_name = os.path.basename(member.rstrip("/"))
    if not crate_dir_name.startswith("fpline-"):
        continue
    member_toml_path = fpath(os.path.join(member, "Cargo.toml"))
    with open(member_toml_path, "rb") as mf:
        m_doc = tomllib.load(mf)
    if m_doc.get("lints", {}).get("workspace") is not True:
        d12_errors.append(f"{member}/Cargo.toml missing [lints] workspace = true")
    fpline_members_checked += 1
if fpline_members_checked < 4:
    d12_errors.append(f"expected >= 4 fpline-* workspace members checked for [lints], got {fpline_members_checked}")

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
        "root_cargo": root_cargo_digest,
    },
    expected={
        "t": "map",
        "v": {
            "errors": {"t": "int", "v": "0"},
            "xtask_excluded_policy": {"t": "str", "v": "plan_43_4_tooling_outside_k_e_s0"},
        },
        "src": "spec:D-12-L-6",
    },
    observed={
        "t": "map",
        "v": {
            "errors": {"t": "int", "v": str(len(d12_errors))},
            "fpline_lint_members_checked": {"t": "int", "v": str(fpline_members_checked)},
            "xtask_excluded_policy": {"t": "str", "v": "plan_43_4_tooling_outside_k_e_s0"},
        },
    },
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
# Step 13: Emit & validate lane receipt (default mode NEVER self-compares; 12.5).
#          If --compare-lanes A B is supplied, enforce distinct lanes + equal toolchain.
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
lane_profile = "release" if "/release/" in PROBE_BIN else "debug"
lane_receipt = {
    "blake3_vectors_all_outputs_blake3": observed_b3_agg,
    "exp_max_finite_bits": str(ka_parsed.get("exp_max_finite_bits", "missing")),
    "ka_sub_12_inputs_blake3": ka_inputs_digest,
    "ka_sub_12_output_blake3": obs_ka_out_b3,
    "ka_sub_12_output_sha256": obs_ka_out_sha,
    "lane_machine": lane_machine,
    "lane_profile": lane_profile,
    "ln_min_subnormal_bits": str(ka_parsed.get("ln_min_subnormal_bits", "missing")),
    "schema": "fpline.bd012_lane_receipt/1",
    "toolchain": tc_channel,
}
if RECEIPT_OUT:
    os.makedirs(os.path.dirname(os.path.abspath(RECEIPT_OUT)), exist_ok=True)
    with open(RECEIPT_OUT, "w", encoding="utf-8") as rf:
        rf.write(tl.canonical_json(lane_receipt) + "\n")

lane_errs: list[str] = []
if COMPARE_A and COMPARE_B:
    step_13_name = "lane.compare_distinct_lanes"
    with open(COMPARE_A, "r", encoding="utf-8") as fa:
        ra = json.load(fa)
    with open(COMPARE_B, "r", encoding="utf-8") as fb:
        rb = json.load(fb)
    id_a = (ra.get("lane_machine", ""), ra.get("lane_profile", ""))
    id_b = (rb.get("lane_machine", ""), rb.get("lane_profile", ""))
    expected_schema = "fpline.bd012_lane_receipt/1"
    valid_profiles = ("debug", "release")
    if ra.get("schema") != expected_schema or rb.get("schema") != expected_schema:
        lane_errs.append(f"invalid_receipt_schema: {ra.get('schema')!r} vs {rb.get('schema')!r}")
    if id_a[1] not in valid_profiles or id_b[1] not in valid_profiles:
        lane_errs.append(f"invalid_lane_profile: {id_a[1]!r} vs {id_b[1]!r} (must be debug or release)")
    if not id_a[0] or not id_b[0] or id_a == id_b:
        lane_errs.append(f"same_lane_comparison_forbidden: {id_a!r} vs {id_b!r}")
    if not ra.get("toolchain") or ra.get("toolchain") != rb.get("toolchain"):
        lane_errs.append(f"toolchain_mismatch: {ra.get('toolchain')!r} != {rb.get('toolchain')!r}")
    for k in (
        "blake3_vectors_all_outputs_blake3",
        "ka_sub_12_inputs_blake3",
        "ka_sub_12_output_blake3",
        "ka_sub_12_output_sha256",
        "exp_max_finite_bits",
        "ln_min_subnormal_bits",
    ):
        va, vb = ra.get(k), rb.get(k)
        if not va or va == "missing" or va != vb:
            lane_errs.append(f"{k}: {va!r} != {vb!r}")
else:
    step_13_name = "lane.emit_and_validate_receipt"
    if not (b3_ok and ka_ok):
        lane_errs.append("lane receipt incomplete (blake3 or ka-sub-12 step failed)")
    if not tl.BLAKE3_RE.match(observed_b3_agg):
        lane_errs.append("invalid blake3_vectors_all_outputs_blake3")
    if not tl.BLAKE3_RE.match(obs_ka_out_b3):
        lane_errs.append("invalid ka_sub_12_output_blake3")
    if len(obs_ka_out_sha) != 64:
        lane_errs.append("invalid ka_sub_12_output_sha256")

dt_lane = (tl.time.monotonic_ns() - t0) / 1_000_000.0
lane_ok = len(lane_errs) == 0
lane_receipt_digest = tl.blake3_bytes(tl.canonical_json(lane_receipt).encode("utf-8"))

writer.emit(
    step=step_13_name,
    inputs={"lane_receipt": lane_receipt_digest},
    expected={
        "t": "map",
        "v": {
            "errors": {"t": "int", "v": "0"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:GATE-DET-01",
    },
    observed={
        "t": "map",
        "v": {
            "errors": {"t": "int", "v": str(len(lane_errs))},
            "lane": {"t": "str", "v": lane_machine},
            "profile": {"t": "str", "v": lane_profile},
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
    stage="GATE-DET-01/M0/lane-receipt",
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
