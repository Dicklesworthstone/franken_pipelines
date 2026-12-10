import datetime
import hashlib
import json
import os
import platform
import re
import shutil
import socket
import stat
import subprocess
import sys
import time
import unicodedata
import urllib.request
from pathlib import Path

import testlog_v1 as tl

REPO_ROOT = Path(os.environ["FPLINE_E2E_REPO_ROOT"])
XTASK_BIN = Path(os.environ["FPLINE_E2E_XTASK_BIN"])
SCRIPT_PATH = Path(os.environ["FPLINE_E2E_SCRIPT_PATH"])
WORK_DIR = Path(os.environ["FPLINE_E2E_WORK_DIR"])
SERVER_PORT = int(os.environ["FPLINE_E2E_SERVER_PORT"])
LOG_OUT = Path(os.environ["FPLINE_E2E_LOG_OUT"])
FIXTURES_DIR = REPO_ROOT / "data/fixtures/bd-232"

JITTER_SEED = "2320001"
USER_AGENT = "franken-pipelines-bootstrap/0.1 (+https://github.com/Dicklesworthstone/franken_pipelines)"

EXPECTED_KEYS = [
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

STEP_RE = re.compile(r"^[a-z0-9_]+(\.[a-z0-9_]+)*$")
RUN_ID_RE = re.compile(r"^[A-Za-z0-9._:-]{8,128}$")
DIGEST_RE = re.compile(r"^(blake3|sha256):[0-9a-f]{64}$")
TS_RE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$")
DECISION_RE = re.compile(r"^[a-z_]+$")
REFUSAL_CODE_RE = re.compile(r"^FPLINE-REF-\d{3}$")


def now_utc_ms() -> str:
    dt = datetime.datetime.now(datetime.timezone.utc)
    return dt.strftime("%Y-%m-%dT%H:%M:%S.") + f"{dt.microsecond // 1000:03d}Z"


def canonical_json(obj) -> str:
    raw = json.dumps(obj, ensure_ascii=False, separators=(",", ":"), sort_keys=False)
    return unicodedata.normalize("NFC", raw)


def blake3_bytes(data: bytes) -> str:
    res = subprocess.run(
        [str(XTASK_BIN), "check-scaffold", "--blake3", "-"],
        input=data,
        capture_output=True,
        check=True,
    )
    return res.stdout.decode("utf-8").strip()


def blake3_file(path: Path) -> str:
    res = subprocess.run(
        [str(XTASK_BIN), "check-scaffold", "--blake3", str(path)],
        capture_output=True,
        check=True,
    )
    return res.stdout.decode("utf-8").strip()


def sha256_bytes(data: bytes) -> str:
    return "sha256:" + hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def git_head_digest() -> str:
    res = subprocess.run(
        ["git", "-C", str(REPO_ROOT), "rev-parse", "HEAD"],
        capture_output=True,
        text=True,
    )
    head_str = res.stdout.strip() if res.returncode == 0 else "uncommitted"
    return "sha256:" + hashlib.sha256(head_str.encode("utf-8")).hexdigest()


def detect_lane() -> str:
    sysname = platform.system().lower()
    machine = platform.machine().lower()
    if sysname == "darwin" and machine in ("arm64", "aarch64"):
        return "aarch64-darwin"
    if sysname == "linux" and machine in ("x86_64", "amd64"):
        return "x86_64-linux"
    return f"{machine}-{sysname}"


def allowed_env() -> dict:
    out = {}
    for k in sorted(os.environ.keys()):
        if k in ("TZ", "LANG") or (
            k.startswith("FPLINE_")
            and not any(s in k.upper() for s in ("TOKEN", "SECRET", "KEY", "PASS", "CREDENTIAL", "SEED"))
            and not k.startswith("FPLINE_E2E_")
        ):
            out[k] = os.environ[k]
    return out


def locate_curl() -> tuple:
    for cand in ("/usr/bin/curl", "/opt/homebrew/bin/curl", "/usr/local/bin/curl"):
        p = Path(cand)
        if p.is_file():
            ver_out = subprocess.check_output([str(p), "--version"], text=True)
            ver_line = ver_out.splitlines()[0].strip()
            ver_prefix = " ".join(ver_line.split()[:2])
            return p, ver_prefix, sha256_file(p), blake3_file(p)
    raise RuntimeError("curl binary not found at standard absolute paths")


def server_hits() -> dict:
    with urllib.request.urlopen(f"http://127.0.0.1:{SERVER_PORT}/__hits", timeout=5) as resp:
        return json.loads(resp.read().decode("utf-8"))


def total_server_hits() -> int:
    return sum(server_hits().values())


def load_fixture_manifest_pins(manifest_path: Path) -> dict:
    raw = manifest_path.read_text(encoding="utf-8")
    try:
        import tomllib
        parsed = tomllib.loads(raw)
        entries = parsed.get("fixture", [])
    except ModuleNotFoundError:
        entries = []
        cur = None
        for line in raw.splitlines():
            s = line.strip()
            if not s or s.startswith("#"):
                continue
            if s == "[[fixture]]":
                cur = {}
                entries.append(cur)
            elif cur is not None and "=" in s:
                k, v = (p.strip() for p in s.split("=", 1))
                if v.startswith('"') and v.endswith('"'):
                    cur[k] = v[1:-1]
                elif v in ("true", "false"):
                    cur[k] = (v == "true")
                else:
                    cur[k] = int(v)
    pins = {}
    for item in entries:
        pins[item["path"]] = {
            "bytes": int(item["bytes"]),
            "sha256": str(item["sha256"]),
            "blake3": str(item["blake3"]),
        }
    assert pins, f"fixture manifest {manifest_path} yielded zero [[fixture]] pins"
    return pins


def flip_last_hex(digest: str) -> str:
    return digest[:-1] + ("1" if digest.endswith("0") else "0")


def rechain_capture_log(log_path: Path, entries: list) -> None:
    prev_hash = None
    out_lines = []
    for idx, src in enumerate(entries):
        e = dict(src)
        e["seq"] = idx
        e["prev"] = prev_hash
        line = canonical_json(e)
        prev_hash = sha256_bytes(line.encode("utf-8"))
        out_lines.append(line)
    log_path.write_text("\n".join(out_lines) + "\n", encoding="utf-8")


def verify_observed_client_exec(entry: dict, expected_url: str) -> tuple:
    ex = entry.get("client_exec")
    if not isinstance(ex, dict):
        return False, "entry missing observed `client_exec` object"
    if ex.get("bin") != "curl":
        return False, f"unexpected client_exec.bin={ex.get('bin')!r}"
    if ex.get("bin_digest") != CURL_BLAKE3:
        return False, f"client_exec.bin_digest={ex.get('bin_digest')!r} != {CURL_BLAKE3}"
    argv = ex.get("argv")
    if not isinstance(argv, list) or not all(isinstance(a, str) for a in argv):
        return False, "client_exec.argv missing or non-string list"
    if "--location" in argv or "-L" in argv:
        return False, "client_exec.argv enabled automatic redirects (--location/-L)"
    if "--no-location" not in argv:
        return False, "client_exec.argv omitted --no-location"
    if "--silent" not in argv or "--show-error" not in argv:
        return False, "client_exec.argv omitted --silent/--show-error"
    has_ae = any(
        argv[i] == "-H" and argv[i + 1] == "Accept-Encoding: identity"
        for i in range(len(argv) - 1)
    )
    if not has_ae:
        return False, "client_exec.argv omitted `-H Accept-Encoding: identity`"
    has_ua = any(
        argv[i] == "-A" and argv[i + 1] == USER_AGENT
        for i in range(len(argv) - 1)
    )
    if not has_ua:
        return False, "client_exec.argv omitted pinned `-A` user agent"
    if len(argv) < 2 or argv[-2] != "--" or argv[-1] != expected_url:
        return False, f"client_exec.argv tail {argv[-2:]!r} != ['--', {expected_url!r}]"
    if ex.get("exit") != 0 or ex.get("signal") is not None:
        return False, f"client_exec exit={ex.get('exit')!r} signal={ex.get('signal')!r}"
    if not isinstance(ex.get("elapsed_ms"), int) or ex["elapsed_ms"] < 0:
        return False, f"client_exec.elapsed_ms invalid: {ex.get('elapsed_ms')!r}"
    return True, ""


def compute_profile_sha256(
    *,
    name: str = "curl",
    profile_id: str = "loopback-e2e-v1",
    connect_timeout_secs: int = 5,
    follow_redirects: bool = False,
    accept_encoding: str = "identity",
    loopback_test_only: bool = True,
) -> str:
    canonical = (
        "profile_v1\n"
        f"name={name}\n"
        f"profile_id={profile_id}\n"
        f"user_agent={USER_AGENT}\n"
        "allowed_schemes=http\n"
        "allowed_hosts=127.0.0.1\n"
        f"connect_timeout_secs={connect_timeout_secs}\n"
        "max_time_secs=15\n"
        "max_bytes=16777216\n"
        f"follow_redirects={'true' if follow_redirects else 'false'}\n"
        f"accept_encoding={accept_encoding}\n"
        f"loopback_test_only={'true' if loopback_test_only else 'false'}\n"
    )
    return sha256_bytes(canonical.encode("utf-8"))


def write_loopback_manifest(
    dest: Path,
    curl_path: Path,
    curl_ver: str,
    curl_sha256: str,
    curl_blake3: str,
    profile_sha256: str,
    *,
    connect_timeout_secs: int = 5,
    follow_redirects: bool = False,
    window_cap: int = 4,
) -> Path:
    text = f'''schema = 1

[client]
name = "curl"
canonical_path = "{curl_path}"
expected_version = "{curl_ver}"
executable_sha256 = "{curl_sha256}"
executable_blake3 = "{curl_blake3}"
user_agent = "{USER_AGENT}"
profile_id = "loopback-e2e-v1"
profile_sha256 = "{profile_sha256}"
allowed_schemes = ["http"]
allowed_hosts = ["127.0.0.1"]
connect_timeout_secs = {connect_timeout_secs}
max_time_secs = 15
max_bytes = 16777216
follow_redirects = {"true" if follow_redirects else "false"}
accept_encoding = "identity"
loopback_test_only = true

[[host_budget]]
host = "127.0.0.1"
host_class = "federal_bulk"
max_rate_millihz = 500
burst = 2
window = "day"
window_cap = {window_cap}
backoff_w0_secs = 5
backoff_wmax_secs = 3600

[[feed]]
id = "ferc.ecollection.rss"
host = "127.0.0.1"
url = "http://127.0.0.1:{SERVER_PORT}/api/rssfeed"
cadence = "daily"
conditional_get = true
max_retries = 3

[[feed]]
id = "cer.throughput.tcpl-mainline"
host = "127.0.0.1"
url = "http://127.0.0.1:{SERVER_PORT}/open/energy/throughput-capacity/tcpl-mainline-throughput-and-capacity.csv"
cadence = "daily"
conditional_get = true
max_retries = 3

[[feed]]
id = "eia.wngsr"
host = "127.0.0.1"
url = "http://127.0.0.1:{SERVER_PORT}/ngs/wngsr.csv"
cadence = "weekly"
conditional_get = true
max_retries = 3

[[feed]]
id = "test.redirect"
host = "127.0.0.1"
url = "http://127.0.0.1:{SERVER_PORT}/redirect-offlist"
cadence = "once"
conditional_get = false
max_retries = 1

[[feed]]
id = "test.truncated"
host = "127.0.0.1"
url = "http://127.0.0.1:{SERVER_PORT}/truncated"
cadence = "once"
conditional_get = false
max_retries = 1

[[feed]]
id = "test.robots"
host = "127.0.0.1"
url = "http://127.0.0.1:{SERVER_PORT}/disallowed/secret.csv"
cadence = "once"
conditional_get = false
max_retries = 1
'''
    dest.write_text(text, encoding="utf-8")
    return dest


def write_terms_file(terms_dir: Path, read_at: str, access: str = "permitted") -> Path:
    terms_dir.mkdir(parents=True, exist_ok=True)
    t_sha = sha256_file(FIXTURES_DIR / "terms/fixture-terms.txt")
    r_sha = sha256_file(FIXTURES_DIR / "terms/fixture-robots.txt")
    dest = terms_dir / "127.0.0.1.toml"
    dest.write_text(
        f'schema = 1\nhost = "127.0.0.1"\nreader_role = "fixture_author"\n'
        f'read_at = "{read_at}"\nterms_url = "http://127.0.0.1/terms"\n'
        f'terms_sha256 = "{t_sha}"\nrobots_sha256 = "{r_sha}"\n'
        f'client_string = "{USER_AGENT}"\n'
        'robots_disallow = ["/disallowed/", "/*archive/"]\n'
        f'automated_access = "{access}"\nlicence_class = "L0"\n'
        'requires_key = false\nis_ebb = false\nfixture = true\n',
        encoding="utf-8",
    )
    return dest


CURL_PATH, CURL_VER, CURL_SHA256, CURL_BLAKE3 = locate_curl()
XTASK_BLAKE3 = blake3_file(XTASK_BIN)
HARNESS_DIGEST = blake3_file(SCRIPT_PATH)
PROFILE_SHA256 = compute_profile_sha256()

MANIFEST_PATH = write_loopback_manifest(
    WORK_DIR / "loopback-feeds.toml",
    CURL_PATH,
    CURL_VER,
    CURL_SHA256,
    CURL_BLAKE3,
    PROFILE_SHA256,
    window_cap=4,
)
TERMS_DIR = WORK_DIR / "terms-valid"
TERMS_FILE = write_terms_file(TERMS_DIR, "2026-11-28T00:00:00Z", "permitted")
EXPIRED_TERMS_DIR = WORK_DIR / "terms-expired"
EXPIRED_TERMS_FILE = write_terms_file(EXPIRED_TERMS_DIR, "2026-08-30T11:00:00Z", "permitted")

CAP_MAIN = WORK_DIR / "cap-main"
CAP_MISC = WORK_DIR / "cap-misc"

RUN_STAMP = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
RUN_SUFFIX = hashlib.sha256(
    f"{RUN_STAMP}:{os.getpid()}:{time.monotonic_ns()}".encode("utf-8")
).hexdigest()[:8]
RUN_ID = f"BD-232.{RUN_STAMP}.{RUN_SUFFIX}"

records = []
step_pass = 0
step_fail = 0
step_not_run = 0


def make_record(
    step: str,
    inputs: dict,
    expected,
    observed,
    cmp_op: str,
    verdict: str,
    decision: str,
    reason,
    exec_rec,
    elapsed_ms: float,
    refusal=None,
    fault=None,
    crash_pack=None,
):
    sorted_inputs = {k: inputs[k] for k in sorted(inputs.keys())}
    inputs_digest = blake3_bytes(canonical_json(sorted_inputs).encode("utf-8"))
    rec = {
        "schema": "fpline.testlog/1",
        "ts": now_utc_ms(),
        "run_id": RUN_ID,
        "seq": len(records),
        "bead": "BD-232",
        "gate": None,
        "stage": None,
        "step": step,
        "seed": {"kind": "fixture", "value": JITTER_SEED},
        "inputs": sorted_inputs,
        "inputs_digest": inputs_digest,
        "expected": expected,
        "observed": observed,
        "cmp": cmp_op,
        "tolerance_id": None,
        "verdict": verdict,
        "decision": decision,
        "reason": reason,
        "refusal": refusal,
        "fault": fault,
        "exec": exec_rec,
        "vt_ns": None,
        "elapsed_ms": round(max(0.0, elapsed_ms), 3),
        "crash_pack": crash_pack,
    }
    records.append(rec)
    return rec


def run_xtask(argv: list, extra_env: dict | None = None) -> tuple:
    env_allow = allowed_env()
    t0 = time.monotonic_ns()
    proc = subprocess.run(
        [str(XTASK_BIN), *argv],
        cwd=str(REPO_ROOT),
        capture_output=True,
        text=True,
        env={**os.environ, **(extra_env or {})},
    )
    elapsed_ms = (time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "xtask",
        "bin_digest": XTASK_BLAKE3,
        "argv": argv,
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
    return proc.returncode, proc.stdout, proc.stderr, exec_rec, elapsed_ms


def record_check(
    *,
    step: str,
    inputs: dict,
    expected,
    observed,
    cmp_op: str,
    ok: bool,
    decision: str,
    fail_reason: str,
    exec_rec,
    elapsed_ms: float,
    refusal=None,
    fault=None,
):
    global step_pass, step_fail
    if ok:
        step_pass += 1
        verdict = "PASS"
        reason = None
    else:
        step_fail += 1
        verdict = "FAIL"
        reason = fail_reason[:512]
    make_record(
        step=step,
        inputs=inputs,
        expected=expected,
        observed=observed,
        cmp_op=cmp_op,
        verdict=verdict,
        decision=decision,
        reason=reason,
        exec_rec=exec_rec,
        elapsed_ms=elapsed_ms,
        refusal=refusal,
        fault=fault,
    )


# ----------------------------------------------------------------------------
# seq 0: run.start
# ----------------------------------------------------------------------------
t_start = time.monotonic_ns()
start_inputs = {
    "bin:curl": CURL_BLAKE3,
    "bin:xtask": XTASK_BLAKE3,
    "client_profile": PROFILE_SHA256,
    "commit": git_head_digest(),
    "fixtures": blake3_file(FIXTURES_DIR / "manifest.toml"),
    "manifest": sha256_file(MANIFEST_PATH),
    "mutation_library": HARNESS_DIGEST,
    "registry": blake3_file(REPO_ROOT / "data/fixtures/bd-001/build_profiles.toml"),
    "stack_lock": blake3_file(REPO_ROOT / "franken-stack.lock"),
    "terms": sha256_file(TERMS_FILE),
}
start_observed = {
    "t": "map",
    "v": {
        "build_profile": {"t": "str", "v": "loopback-e2e-v1"},
        "determinism_lane": {"t": "str", "v": detect_lane()},
        "harness": {"t": "digest", "v": HARNESS_DIGEST},
        "host": {"t": "str", "v": socket.gethostname()},
        "runner": tl.runner_identity(),
    },
}
make_record(
    step="run.start",
    inputs=start_inputs,
    expected=None,
    observed=start_observed,
    cmp_op="none",
    verdict="PASS",
    decision="none",
    reason=None,
    exec_rec=None,
    elapsed_ms=(time.monotonic_ns() - t_start) / 1_000_000.0,
)

# ----------------------------------------------------------------------------
# 1. Live loopback captures: RSS (200 + 304), CER TCPL, EIA WNGSR
# ----------------------------------------------------------------------------
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN),
    "--now", "2026-11-29T12:00:00Z",
    "--jitter-seed", JITTER_SEED,
])
rss_entry = json.loads(out.strip()) if out.strip() else {}
rss_sha = rss_entry.get("sha256")
ok_rss = (rc == 0 and rss_entry.get("outcome") == "captured" and isinstance(rss_sha, str))
record_check(
    step="capture.ferc_ecollection_rss.poll",
    inputs={
        "manifest": sha256_file(MANIFEST_PATH),
        "terms": sha256_file(TERMS_FILE),
        **({"object": rss_sha} if isinstance(rss_sha, str) else {}),
    },
    expected={"t": "enum", "of": "capture_outcome", "v": "captured", "src": "spec:BD-232"},
    observed={"t": "enum", "of": "capture_outcome", "v": rss_entry.get("outcome", "error")},
    cmp_op="eq",
    ok=ok_rss,
    decision="accepted" if ok_rss else "refused",
    fail_reason=f"rss poll failed rc={rc} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
)

# Dedicated exec step recording the REAL observed pinned external client invocation from capture log (BDF-034 / Item 4)
expected_rss_url = f"http://127.0.0.1:{SERVER_PORT}/api/rssfeed"
main_log_early = CAP_MAIN / "ferc.ecollection.rss/requests.ndjson"
disk_rss_entry = (
    json.loads(main_log_early.read_text(encoding="utf-8").splitlines()[0])
    if main_log_early.is_file() and main_log_early.read_text(encoding="utf-8").splitlines()
    else {}
)
obs_exec = rss_entry.get("client_exec")
obs_ok, obs_err = verify_observed_client_exec(rss_entry, expected_rss_url)
disk_matches = (disk_rss_entry.get("client_exec") == obs_exec) and isinstance(obs_exec, dict)
ok_curl_obs = (rss_entry.get("status") == 200 and obs_ok and disk_matches)
client_exec = None
if isinstance(obs_exec, dict) and isinstance(obs_exec.get("bin"), str) and isinstance(obs_exec.get("bin_digest"), str):
    obs_sig = obs_exec.get("signal")
    client_exec = {
        "bin": obs_exec["bin"],
        "bin_digest": obs_exec["bin_digest"],
        "argv": obs_exec.get("argv", []),
        "env": allowed_env(),
        "exit": obs_exec.get("exit"),
        "signal": obs_sig,
        "outcome": "signal" if obs_sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
curl_elapsed_ms = (
    float(obs_exec["elapsed_ms"])
    if isinstance(obs_exec, dict) and isinstance(obs_exec.get("elapsed_ms"), int)
    else ms
)
record_check(
    step="client.curl.ferc_ecollection_rss",
    inputs={
        "bin:curl": CURL_BLAKE3,
        "capture_log": sha256_file(main_log_early) if main_log_early.is_file() else sha256_bytes(b""),
        "client_profile": PROFILE_SHA256,
        "manifest": sha256_file(MANIFEST_PATH),
    },
    expected={"t": "str", "v": "observed_pinned_curl_http_200", "src": "spec:BD-232"},
    observed={"t": "str", "v": "observed_pinned_curl_http_200" if ok_curl_obs else "failed"},
    cmp_op="eq",
    ok=ok_curl_obs,
    decision="accepted" if ok_curl_obs else "refused",
    fail_reason=f"observed curl exec invalid: status={rss_entry.get('status')} disk_matches={disk_matches} detail={obs_err}",
    exec_rec=client_exec,
    elapsed_ms=curl_elapsed_ms,
)

# Negative (Item 4): a build/log whose observed curl argv drops `--no-location` MUST fail both step verification and `capture verify`
noloc_dir = WORK_DIR / "cap-missing-noloc"
shutil.copytree(CAP_MAIN, noloc_dir)
noloc_log = noloc_dir / "ferc.ecollection.rss/requests.ndjson"
noloc_entries = [json.loads(l) for l in noloc_log.read_text(encoding="utf-8").splitlines()]
noloc_orig_argv = list((noloc_entries[0].get("client_exec") or {}).get("argv") or [])
noloc_mut_argv = [a for a in noloc_orig_argv if a != "--no-location"]
noloc_mutated = (len(noloc_mut_argv) < len(noloc_orig_argv))
if isinstance(noloc_entries[0].get("client_exec"), dict):
    noloc_entries[0]["client_exec"] = dict(noloc_entries[0]["client_exec"], argv=noloc_mut_argv)
rechain_capture_log(noloc_log, noloc_entries)
step_rejects_noloc = not verify_observed_client_exec(noloc_entries[0], expected_rss_url)[0]
rc_nl, out_nl, err_nl, ex_nl, ms_nl = run_xtask([
    "capture", "verify",
    "--capture-dir", str(noloc_dir),
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
])
ok_noloc_neg = (
    noloc_mutated
    and step_rejects_noloc
    and rc_nl != 0
    and "client_exec_missing_no_location" in err_nl
)
record_check(
    step="client.curl.missing_no_location_rejected",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "mutated_log": sha256_file(noloc_log)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_noloc_neg},
    cmp_op="eq",
    ok=ok_noloc_neg,
    decision="caught" if ok_noloc_neg else "missed",
    fail_reason=f"dropped --no-location not rejected: mutated={noloc_mutated} step_rej={step_rejects_noloc} rc={rc_nl} err={err_nl.strip()}",
    exec_rec=ex_nl,
    elapsed_ms=ms_nl,
    fault={
        "class": "client.exec_missing_no_location",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.verify" if ok_noloc_neg else "missed",
    },
)

# 2nd poll on RSS -> 304 Not Modified (spends budget 3 -> 2)
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN),
    "--now", "2026-11-29T12:05:00Z",
    "--jitter-seed", JITTER_SEED,
])
nm_entry = json.loads(out.strip()) if out.strip() else {}
ok_nm = (rc == 0 and nm_entry.get("status") == 304 and nm_entry.get("outcome") == "not_modified" and nm_entry.get("sha256") is None)
record_check(
    step="capture.ferc_ecollection_rss.not_modified",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "terms": sha256_file(TERMS_FILE)},
    expected={"t": "enum", "of": "capture_outcome", "v": "not_modified", "src": "spec:BD-232"},
    observed={"t": "enum", "of": "capture_outcome", "v": nm_entry.get("outcome", "error")},
    cmp_op="eq",
    ok=ok_nm,
    decision="accepted" if ok_nm else "refused",
    fail_reason=f"304 conditional GET failed: {nm_entry}",
    exec_rec=ex,
    elapsed_ms=ms,
)

# 3rd poll: CER TCPL Mainline (spends budget 2 -> 1)
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "cer.throughput.tcpl-mainline",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN),
    "--now", "2026-11-29T12:10:00Z",
    "--jitter-seed", JITTER_SEED,
])
cer_entry = json.loads(out.strip()) if out.strip() else {}
cer_sha = cer_entry.get("sha256")
ok_cer = (rc == 0 and cer_entry.get("outcome") == "captured" and isinstance(cer_sha, str))
record_check(
    step="capture.cer_throughput_tcpl_mainline.poll",
    inputs={
        "manifest": sha256_file(MANIFEST_PATH),
        "terms": sha256_file(TERMS_FILE),
        **({"object": cer_sha} if isinstance(cer_sha, str) else {}),
    },
    expected={"t": "enum", "of": "capture_outcome", "v": "captured", "src": "spec:BD-232"},
    observed={"t": "enum", "of": "capture_outcome", "v": cer_entry.get("outcome", "error")},
    cmp_op="eq",
    ok=ok_cer,
    decision="accepted" if ok_cer else "refused",
    fail_reason=f"CER poll failed: {err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
)

# 4th poll: EIA WNGSR (spends budget 1 -> 0)
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "eia.wngsr",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN),
    "--now", "2026-11-29T12:15:00Z",
    "--jitter-seed", JITTER_SEED,
])
eia_entry = json.loads(out.strip()) if out.strip() else {}
eia_sha = eia_entry.get("sha256")
ok_eia = (rc == 0 and eia_entry.get("outcome") == "captured" and isinstance(eia_sha, str))
record_check(
    step="capture.eia_wngsr.poll",
    inputs={
        "manifest": sha256_file(MANIFEST_PATH),
        "terms": sha256_file(TERMS_FILE),
        **({"object": eia_sha} if isinstance(eia_sha, str) else {}),
    },
    expected={"t": "enum", "of": "capture_outcome", "v": "captured", "src": "spec:BD-232"},
    observed={"t": "enum", "of": "capture_outcome", "v": eia_entry.get("outcome", "error")},
    cmp_op="eq",
    ok=ok_eia,
    decision="accepted" if ok_eia else "refused",
    fail_reason=f"EIA poll failed: {err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
)

# ----------------------------------------------------------------------------
# 2. capture.hash_verify (pinned sha256 + blake3 + bytes from data/fixtures/bd-232/manifest.toml)
# ----------------------------------------------------------------------------
t0 = time.monotonic_ns()
FIXTURE_PINS = load_fixture_manifest_pins(FIXTURES_DIR / "manifest.toml")
rss_pin = FIXTURE_PINS["ecollection-rss-2026-11-27-shape.xml"]
cer_pin = FIXTURE_PINS["cer-tcpl-mainline.csv"]
eia_pin = FIXTURE_PINS["eia-wngsr.csv"]
rss_fixture_sha = rss_pin["sha256"]
rss_fixture_b3 = rss_pin["blake3"]

pin_failures = []
observed_rss_sha = "sha256:" + "0" * 64
observed_rss_b3 = "blake3:" + "0" * 64
for feed_id, logged_sha, pin in (
    ("ferc.ecollection.rss", rss_sha, rss_pin),
    ("cer.throughput.tcpl-mainline", cer_sha, cer_pin),
    ("eia.wngsr", eia_sha, eia_pin),
):
    obj_path = CAP_MAIN / feed_id / "objects" / pin["sha256"].split(":", 1)[1]
    if not obj_path.is_file():
        pin_failures.append(f"{feed_id}: missing stored object at pinned sha256 {pin['sha256']}")
        continue
    obs_sha = sha256_file(obj_path)
    obs_b3 = blake3_file(obj_path)
    obs_len = obj_path.stat().st_size
    if feed_id == "ferc.ecollection.rss":
        observed_rss_sha = obs_sha
        observed_rss_b3 = obs_b3
    if logged_sha != pin["sha256"]:
        pin_failures.append(f"{feed_id}: logged sha256 {logged_sha} != manifest pin {pin['sha256']}")
    if obs_sha != pin["sha256"]:
        pin_failures.append(f"{feed_id}: stored sha256 {obs_sha} != manifest pin {pin['sha256']}")
    if obs_b3 != pin["blake3"]:
        pin_failures.append(f"{feed_id}: stored blake3 {obs_b3} != manifest pin {pin['blake3']}")
    if obs_len != pin["bytes"]:
        pin_failures.append(f"{feed_id}: stored bytes {obs_len} != manifest pin {pin['bytes']}")

ok_hash = (len(pin_failures) == 0)
record_check(
    step="capture.hash_verify",
    inputs={
        "fixture_manifest": blake3_file(FIXTURES_DIR / "manifest.toml"),
        "pinned_rss_blake3": rss_fixture_b3,
        "stored_rss_blake3": observed_rss_b3,
        "stored_rss_sha256": observed_rss_sha,
    },
    expected={"t": "digest", "v": rss_fixture_sha, "src": f"fixture:{rss_fixture_b3}"},
    observed={"t": "digest", "v": observed_rss_sha},
    cmp_op="eq",
    ok=ok_hash,
    decision="accepted" if ok_hash else "refused",
    fail_reason="; ".join(pin_failures) if pin_failures else "fixture manifest pin check failed",
    exec_rec=None,
    elapsed_ms=(time.monotonic_ns() - t0) / 1_000_000.0,
)

# ----------------------------------------------------------------------------
# 3. Budget cap (5th request of day on 127.0.0.1 -> refused 345, 0 server hits)
# ----------------------------------------------------------------------------
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN),
    "--now", "2026-11-29T12:20:00Z",
    "--jitter-seed", JITTER_SEED,
])
b5_entry = json.loads(out.strip()) if out.strip() else {}
hits_delta = total_server_hits() - hits_before
ok_bcap = (rc != 0 and b5_entry.get("refusal_code") == 345 and hits_delta == 0)
record_check(
    step="capture.budget_cap",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "terms": sha256_file(TERMS_FILE)},
    expected={"t": "int", "v": "0", "src": "spec:BD-232"},
    observed={"t": "int", "v": str(hits_delta)},
    cmp_op="eq",
    ok=ok_bcap,
    decision="refused" if ok_bcap else "missed",
    fail_reason=f"budget cap failed rc={rc} hits_delta={hits_delta} entry={b5_entry}",
    exec_rec=ex,
    elapsed_ms=ms,
    refusal={"code": "FPLINE-REF-345", "title": "HostBudgetExceeded"} if b5_entry.get("refusal_code") == 345 else None,
    fault={
        "class": "budget.host_cap_exceeded",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.budget" if ok_bcap else "missed",
    },
)

# ----------------------------------------------------------------------------
# 4. capture.offlist, capture.redirect, terms_expired (340), robots_disallow (341), truncated_gap
# ----------------------------------------------------------------------------
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "ferc.ecollection.rss",
    "--url-override", f"http://127.0.0.1:{SERVER_PORT}/api/rssfeed?month=11",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MISC),
    "--now", "2026-11-29T12:25:00Z",
    "--jitter-seed", JITTER_SEED,
])
off_entry = json.loads(out.strip()) if out.strip() else {}
hits_delta = total_server_hits() - hits_before
ok_off = (rc != 0 and off_entry.get("outcome") == "refused{off_allowlist}" and hits_delta == 0)
record_check(
    step="capture.offlist",
    inputs={"manifest": sha256_file(MANIFEST_PATH)},
    expected={"t": "int", "v": "0", "src": "spec:BD-232"},
    observed={"t": "int", "v": str(hits_delta)},
    cmp_op="eq",
    ok=ok_off,
    decision="refused" if ok_off else "missed",
    fail_reason=f"off-list query variant not refused: {off_entry}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "allowlist.query_variant",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.allowlist" if ok_off else "missed",
    },
)

hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "test.redirect",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MISC),
    "--now", "2026-11-29T12:26:00Z",
    "--jitter-seed", JITTER_SEED,
])
redir_entry = json.loads(out.strip()) if out.strip() else {}
ok_redir = (
    rc != 0
    and redir_entry.get("status") == 302
    and redir_entry.get("location") == "https://offlist.example.invalid/evil"
    and redir_entry.get("outcome") == "refused{redirect_offlist}"
    and redir_entry.get("sha256") is None
)
record_check(
    step="capture.redirect",
    inputs={"manifest": sha256_file(MANIFEST_PATH)},
    expected={"t": "enum", "of": "capture_outcome", "v": "refused{redirect_offlist}", "src": "spec:BD-232"},
    observed={"t": "enum", "of": "capture_outcome", "v": redir_entry.get("outcome", "error")},
    cmp_op="eq",
    ok=ok_redir,
    decision="refused" if ok_redir else "missed",
    fail_reason=f"redirect not refused cleanly: {redir_entry}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "redirect.offlist_location",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.no_redirect" if ok_redir else "missed",
    },
)

hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(EXPIRED_TERMS_DIR),
    "--capture-dir", str(CAP_MISC),
    "--now", "2026-11-29T12:27:00Z",
    "--jitter-seed", JITTER_SEED,
])
exp_entry = json.loads(out.strip()) if out.strip() else {}
hits_delta = total_server_hits() - hits_before
ok_exp = (rc != 0 and exp_entry.get("refusal_code") == 340 and hits_delta == 0)
record_check(
    step="capture.terms_expired",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "terms": sha256_file(EXPIRED_TERMS_FILE)},
    expected={"t": "int", "v": "0", "src": "spec:BD-232"},
    observed={"t": "int", "v": str(hits_delta)},
    cmp_op="eq",
    ok=ok_exp,
    decision="refused" if ok_exp else "missed",
    fail_reason=f"expired terms not refused 340: {exp_entry}",
    exec_rec=ex,
    elapsed_ms=ms,
    refusal={"code": "FPLINE-REF-340", "title": "TermsUnresolved"} if exp_entry.get("refusal_code") == 340 else None,
    fault={
        "class": "terms.expired_91d",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.terms" if ok_exp else "missed",
    },
)

hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "test.robots",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MISC),
    "--now", "2026-11-29T12:28:00Z",
    "--jitter-seed", JITTER_SEED,
])
rob_entry = json.loads(out.strip()) if out.strip() else {}
hits_delta = total_server_hits() - hits_before
ok_rob = (rc != 0 and rob_entry.get("refusal_code") == 341 and hits_delta == 0)
record_check(
    step="capture.robots_disallow",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "terms": sha256_file(TERMS_FILE)},
    expected={"t": "int", "v": "0", "src": "spec:BD-232"},
    observed={"t": "int", "v": str(hits_delta)},
    cmp_op="eq",
    ok=ok_rob,
    decision="refused" if ok_rob else "missed",
    fail_reason=f"robots disallow not refused 341: {rob_entry}",
    exec_rec=ex,
    elapsed_ms=ms,
    refusal={"code": "FPLINE-REF-341", "title": "RobotsDisallowed"} if rob_entry.get("refusal_code") == 341 else None,
    fault={
        "class": "robots.disallowed_path",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.robots" if ok_rob else "missed",
    },
)

rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "test.truncated",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MISC),
    "--now", "2026-11-29T12:29:00Z",
    "--jitter-seed", JITTER_SEED,
])
tr_entry = json.loads(out.strip()) if out.strip() else {}
ok_tr = (tr_entry.get("outcome") == "gap{incomplete}" and tr_entry.get("sha256") is None)
record_check(
    step="capture.truncated_gap",
    inputs={"manifest": sha256_file(MANIFEST_PATH)},
    expected={"t": "enum", "of": "capture_outcome", "v": "gap{incomplete}", "src": "spec:BD-232"},
    observed={"t": "enum", "of": "capture_outcome", "v": tr_entry.get("outcome", "error")},
    cmp_op="eq",
    ok=ok_tr,
    decision="caught" if ok_tr else "missed",
    fail_reason=f"truncated transfer not logged gap{{incomplete}}: {tr_entry}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "transport.truncated_body",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.length_check" if ok_tr else "missed",
    },
)

# ----------------------------------------------------------------------------
# 5. Round-6 BDF-034 client identity negatives (leave CAP_MAIN cursor & budget unchanged!)
# ----------------------------------------------------------------------------
main_log = CAP_MAIN / "ferc.ecollection.rss/requests.ndjson"
main_log_bytes_before = main_log.read_bytes()

# 5a-1. SHA-256 pin mismatch at allow-listed curl path (BLAKE3 stays valid)
bad_sha = flip_last_hex(CURL_SHA256)
pin_mismatch_manifest = write_loopback_manifest(
    WORK_DIR / "bad-pin-feeds.toml", CURL_PATH, CURL_VER, bad_sha, CURL_BLAKE3, PROFILE_SHA256
)
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll", "--feed", "ferc.ecollection.rss",
    "--manifest", str(pin_mismatch_manifest), "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN), "--now", "2026-11-30T12:00:00Z", "--jitter-seed", JITTER_SEED,
])
ok_pm = (
    rc != 0
    and "client_pin_mismatch (executable_sha256)" in err
    and total_server_hits() == hits_before
    and main_log.read_bytes() == main_log_bytes_before
)
record_check(
    step="capture.client_pin_mismatch",
    inputs={"manifest": sha256_file(pin_mismatch_manifest)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_pm},
    cmp_op="eq",
    ok=ok_pm,
    decision="caught" if ok_pm else "missed",
    fail_reason=f"sha256 pin mismatch not rejected cleanly: rc={rc} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "client.pin_mismatch_sha256",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.client_pin" if ok_pm else "missed",
    },
)

# 5a-2. BLAKE3 pin mismatch at allow-listed curl path (SHA-256 stays valid -> independently tests BLAKE3 check!)
bad_b3 = flip_last_hex(CURL_BLAKE3)
b3_mismatch_manifest = write_loopback_manifest(
    WORK_DIR / "bad-b3-feeds.toml", CURL_PATH, CURL_VER, CURL_SHA256, bad_b3, PROFILE_SHA256
)
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll", "--feed", "ferc.ecollection.rss",
    "--manifest", str(b3_mismatch_manifest), "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN), "--now", "2026-11-30T12:00:00Z", "--jitter-seed", JITTER_SEED,
])
ok_b3 = (
    rc != 0
    and "client_pin_mismatch (executable_blake3)" in err
    and total_server_hits() == hits_before
    and main_log.read_bytes() == main_log_bytes_before
)
record_check(
    step="capture.client_blake3_mismatch",
    inputs={"manifest": sha256_file(b3_mismatch_manifest)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_b3},
    cmp_op="eq",
    ok=ok_b3,
    decision="caught" if ok_b3 else "missed",
    fail_reason=f"blake3 pin mismatch not rejected cleanly: rc={rc} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "client.pin_mismatch_blake3",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.client_pin" if ok_b3 else "missed",
    },
)

# 5a-3. Same-version substituted binary: MUST fail specifically on executable_sha256 BEFORE path allow-list
sub_bin = WORK_DIR / "substituted-curl.sh"
sub_bin.write_text(f'#!/bin/sh\necho "{CURL_VER} (substituted)"\n', encoding="utf-8")
sub_bin.chmod(sub_bin.stat().st_mode | stat.S_IXUSR)
sub_manifest = write_loopback_manifest(
    WORK_DIR / "substituted-bin-feeds.toml", sub_bin, CURL_VER, CURL_SHA256, CURL_BLAKE3, PROFILE_SHA256
)
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll", "--feed", "ferc.ecollection.rss",
    "--manifest", str(sub_manifest), "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN), "--now", "2026-11-30T12:00:00Z", "--jitter-seed", JITTER_SEED,
])
ok_sub = (
    rc != 0
    and "client_pin_mismatch (executable_sha256)" in err
    and "client_path_not_allowlisted" not in err
    and total_server_hits() == hits_before
    and main_log.read_bytes() == main_log_bytes_before
)
record_check(
    step="capture.client_substituted_binary",
    inputs={"manifest": sha256_file(sub_manifest), "substituted_bin": sha256_file(sub_bin)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_sub},
    cmp_op="eq",
    ok=ok_sub,
    decision="caught" if ok_sub else "missed",
    fail_reason=f"same-version substituted binary not rejected on digest pin: rc={rc} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "client.same_version_substituted_binary",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.client_pin" if ok_sub else "missed",
    },
)

# 5b-1. Pure profile_sha256 drift (follow_redirects stays false; only connect_timeout_secs changes from 5 -> 6!)
drift_manifest = write_loopback_manifest(
    WORK_DIR / "drift-profile-feeds.toml", CURL_PATH, CURL_VER, CURL_SHA256, CURL_BLAKE3, PROFILE_SHA256,
    connect_timeout_secs=6,
    follow_redirects=False,
)
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll", "--feed", "ferc.ecollection.rss",
    "--manifest", str(drift_manifest), "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN), "--now", "2026-11-30T12:00:00Z", "--jitter-seed", JITTER_SEED,
])
ok_drift = (
    rc != 0
    and "profile_sha256 mismatch" in err
    and total_server_hits() == hits_before
    and main_log.read_bytes() == main_log_bytes_before
)
record_check(
    step="capture.client_unbound_profile",
    inputs={"manifest": sha256_file(drift_manifest)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_drift},
    cmp_op="eq",
    ok=ok_drift,
    decision="caught" if ok_drift else "missed",
    fail_reason=f"pure profile_sha256 drift not rejected: rc={rc} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "client.profile_sha256_drift",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.client_profile" if ok_drift else "missed",
    },
)

# 5b-2. Structural follow_redirects = true refusal (even with matching recomputed profile_sha256)
redir_prof_sha = compute_profile_sha256(follow_redirects=True)
redir_manifest = write_loopback_manifest(
    WORK_DIR / "redir-profile-feeds.toml", CURL_PATH, CURL_VER, CURL_SHA256, CURL_BLAKE3, redir_prof_sha,
    follow_redirects=True,
)
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll", "--feed", "ferc.ecollection.rss",
    "--manifest", str(redir_manifest), "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN), "--now", "2026-11-30T12:00:00Z", "--jitter-seed", JITTER_SEED,
])
ok_redir_prof = (
    rc != 0
    and "follow_redirects must be false" in err
    and total_server_hits() == hits_before
    and main_log.read_bytes() == main_log_bytes_before
)
record_check(
    step="capture.client_follow_redirects_forbidden",
    inputs={"manifest": sha256_file(redir_manifest)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_redir_prof},
    cmp_op="eq",
    ok=ok_redir_prof,
    decision="caught" if ok_redir_prof else "missed",
    fail_reason=f"follow_redirects=true not rejected structurally: rc={rc} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "client.follow_redirects_enabled",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.client_profile" if ok_redir_prof else "missed",
    },
)


# Ambient curl configuration must not expand the approved endpoint set.
ambient_home = WORK_DIR / "ambient-curl"
ambient_home.mkdir()
ambient_config = ambient_home / ".curlrc"
ambient_config.write_text(
    f'url = "http://127.0.0.1:{SERVER_PORT}/off-list-from-config"\nretry = 3\n',
    encoding="utf-8",
)
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll", "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH), "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(WORK_DIR / "cap-ambient"), "--now", "2026-11-29T12:00:00Z",
    "--jitter-seed", JITTER_SEED,
], extra_env={
    "CURL_HOME": str(ambient_home), "XDG_CONFIG_HOME": str(ambient_home),
    "http_proxy": f"http://127.0.0.1:{SERVER_PORT}",
    "all_proxy": f"http://127.0.0.1:{SERVER_PORT}", "NO_PROXY": "", "no_proxy": "",
})
ambient_entry = json.loads(out.strip()) if out.strip() else {}
hits_delta = total_server_hits() - hits_before
ambient_ok = rc == 0 and ambient_entry.get("outcome") == "captured" and hits_delta == 1
record_check(
    step="capture.ambient_client_config",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "curl_config": sha256_file(ambient_config)},
    expected={"t": "int", "v": "1", "src": "spec:BD-232"},
    observed={"t": "int", "v": str(hits_delta)}, cmp_op="eq", ok=ambient_ok,
    decision="caught" if ambient_ok else "missed",
    fail_reason=f"ambient curl configuration escaped invocation: rc={rc} hits={hits_delta} err={err.strip()}",
    exec_rec=ex, elapsed_ms=ms,
    fault={"class": "client.ambient_configuration", "library": HARNESS_DIGEST, "trial": 0,
           "control": "xtask:capture.client_profile" if ambient_ok else "missed"},
)

# The burst is shared across feeds and survives independent process restarts.
rate_cap = WORK_DIR / "cap-rate"
for trial, (feed, stamp, expected_sent) in enumerate([
    ("ferc.ecollection.rss", "2026-11-29T23:59:59Z", True),
    ("eia.wngsr", "2026-11-29T23:59:59Z", True),
    ("ferc.ecollection.rss", "2026-11-29T23:59:59Z", False),
    ("eia.wngsr", "2026-11-30T00:00:00Z", False),
    ("ferc.ecollection.rss", "2026-11-30T00:00:01Z", True),
]):
    hits_before = total_server_hits()
    rc, out, err, ex, ms = run_xtask([
        "capture", "poll", "--feed", feed, "--manifest", str(MANIFEST_PATH),
        "--terms-dir", str(TERMS_DIR), "--capture-dir", str(rate_cap),
        "--now", stamp, "--jitter-seed", JITTER_SEED,
    ])
    rate_entry = json.loads(out.strip()) if out.strip() else {}
    hits_delta = total_server_hits() - hits_before
    rate_ok = (
        hits_delta == int(expected_sent)
        and ((rc == 0 and rate_entry.get("outcome") in ("captured", "not_modified"))
             if expected_sent else
             (rc != 0 and rate_entry.get("refusal_code") == 345
              and rate_entry.get("budget_before") == rate_entry.get("budget_after")))
    )
    record_check(
        step=f"capture.shared_host_rate.{trial}",
        inputs={"manifest": sha256_file(MANIFEST_PATH)},
        expected={"t": "int", "v": str(int(expected_sent)), "src": "spec:BD-232"},
        observed={"t": "int", "v": str(hits_delta)}, cmp_op="eq", ok=rate_ok,
        decision=("accepted" if expected_sent else "refused") if rate_ok else "missed",
        fail_reason=f"host rate/restart boundary failed: {rate_entry} err={err.strip()}",
        exec_rec=ex, elapsed_ms=ms,
        refusal={"code": "FPLINE-REF-345", "title": "HostBudgetExceeded"}
                if rate_entry.get("refusal_code") == 345 else None,
    )

# ----------------------------------------------------------------------------
# 6. Fence, drain, restart-during-drain, freeze, after-fence
# ----------------------------------------------------------------------------
rc, out, err, ex, ms = run_xtask([
    "capture", "fence", "ferc.ecollection.rss",
    "--request-only",
    "--manifest", str(MANIFEST_PATH),
    "--capture-dir", str(CAP_MAIN),
    "--now", "2026-11-29T12:30:00Z",
    "--jitter-seed", JITTER_SEED,
])
f_req = json.loads(out.strip()) if out.strip() else {}
ok_freq = (rc == 0 and f_req.get("event") == "fence_requested")
record_check(
    step="fence.request",
    inputs={"capture_log": sha256_file(main_log)},
    expected={"t": "str", "v": "fence_requested", "src": "spec:BD-232"},
    observed={"t": "str", "v": f_req.get("event", "error")},
    cmp_op="eq",
    ok=ok_freq,
    decision="accepted" if ok_freq else "refused",
    fail_reason=f"fence.request failed: {err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
)

# Verify open drain state recorded in log before restart
t0 = time.monotonic_ns()
lines_now = [json.loads(l) for l in main_log.read_text(encoding="utf-8").splitlines()]
drain_open = (lines_now[-1].get("event") == "fence_requested")
record_check(
    step="fence.drain_inflight",
    inputs={"capture_log": sha256_file(main_log)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": drain_open},
    cmp_op="eq",
    ok=drain_open,
    decision="accepted" if drain_open else "refused",
    fail_reason="open fence_requested drain marker missing",
    exec_rec=None,
    elapsed_ms=(time.monotonic_ns() - t0) / 1_000_000.0,
)

# Restart during drain: invoking poll MUST finish drain + freeze + fenced with 0 server hits!
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN),
    "--now", "2026-11-29T12:31:00Z",
    "--jitter-seed", JITTER_SEED,
])
f_res = json.loads(out.strip()) if out.strip() else {}
hits_delta = total_server_hits() - hits_before
ok_restart = (rc == 0 and f_res.get("event") == "fenced" and hits_delta == 0)
record_check(
    step="fence.restart_during_drain",
    inputs={"capture_log": sha256_file(main_log)},
    expected={"t": "str", "v": "fenced", "src": "spec:BD-232"},
    observed={"t": "str", "v": f_res.get("event", "error")},
    cmp_op="eq",
    ok=ok_restart,
    decision="accepted" if ok_restart else "refused",
    fail_reason=f"restart during drain failed rc={rc} hits_delta={hits_delta} out={out.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
)

# Verify frozen cursor via handoff check (`observed` vs exact `expected` cursor map + ordering)
rc, out, err, ex, ms = run_xtask([
    "capture", "verify",
    "--capture-dir", str(CAP_MAIN),
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
    "--check-handoff",
])
v_rep = json.loads(out.strip()) if out.strip() else {}
cur = v_rep.get("final_cursor")
log_freeze_entries = [json.loads(l) for l in main_log.read_text(encoding="utf-8").splitlines()]
cursor_idxs = [i for i, e in enumerate(log_freeze_entries) if e.get("event") == "cursor"]
fenced_idxs = [i for i, e in enumerate(log_freeze_entries) if e.get("event") == "fenced"]
order_ok = (len(cursor_idxs) == 1 and len(fenced_idxs) == 1 and cursor_idxs[0] + 1 == fenced_idxs[0])
post_fence_clean = (
    order_ok
    and all(
        e.get("outcome") == "refused{fenced}" and e.get("status") is None
        for e in log_freeze_entries[fenced_idxs[0] + 1 :]
    )
)
cur_dict = cur if isinstance(cur, dict) else {}
ok_freeze = (
    rc == 0
    and v_rep.get("fenced") is True
    and order_ok
    and post_fence_clean
    and cur_dict.get("event") == "cursor"
    and cur_dict.get("feed") == "ferc.ecollection.rss"
    and cur_dict.get("budget_after") == 0
    and cur_dict.get("consecutive_failures") == 0
    and cur_dict.get("last_object_sha256") == rss_fixture_sha
)
expected_cursor_map = {
    "t": "map",
    "v": {
        "budget_after": {"t": "int", "v": "0"},
        "consecutive_failures": {"t": "int", "v": "0"},
        "feed": {"t": "str", "v": "ferc.ecollection.rss"},
        "last_object_sha256": {"t": "digest", "v": rss_fixture_sha},
    },
    "src": "spec:BD-232",
}
cursor_map = {
    "t": "map",
    "v": {
        "budget_after": (
            {"t": "int", "v": str(cur_dict["budget_after"])}
            if isinstance(cur_dict.get("budget_after"), int)
            else {"t": "str", "v": "missing"}
        ),
        "consecutive_failures": (
            {"t": "int", "v": str(cur_dict["consecutive_failures"])}
            if isinstance(cur_dict.get("consecutive_failures"), int)
            else {"t": "str", "v": "missing"}
        ),
        "feed": (
            {"t": "str", "v": cur_dict["feed"]}
            if isinstance(cur_dict.get("feed"), str)
            else {"t": "str", "v": "missing"}
        ),
        "last_object_sha256": (
            {"t": "digest", "v": cur_dict["last_object_sha256"]}
            if isinstance(cur_dict.get("last_object_sha256"), str)
            else {"t": "str", "v": "missing"}
        ),
    },
}
record_check(
    step="fence.freeze",
    inputs={"capture_log": sha256_file(main_log), "manifest": sha256_file(MANIFEST_PATH)},
    expected=expected_cursor_map,
    observed=cursor_map,
    cmp_op="eq",
    ok=ok_freeze,
    decision="accepted" if ok_freeze else "refused",
    fail_reason=f"handoff verify/cursor failed: rc={rc} order_ok={order_ok} cur={cur_dict} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
)

# Post-fence poll -> refused{fenced}, 0 requests sent
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "poll",
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
    "--terms-dir", str(TERMS_DIR),
    "--capture-dir", str(CAP_MAIN),
    "--now", "2026-11-30T12:00:00Z",
    "--jitter-seed", JITTER_SEED,
])
after_entry = json.loads(out.strip()) if out.strip() else {}
hits_delta = total_server_hits() - hits_before
ok_after = (rc != 0 and after_entry.get("outcome") == "refused{fenced}" and hits_delta == 0)
record_check(
    step="fence.after",
    inputs={"capture_log": sha256_file(main_log)},
    expected={"t": "int", "v": "0", "src": "spec:BD-232"},
    observed={"t": "int", "v": str(hits_delta)},
    cmp_op="eq",
    ok=ok_after,
    decision="refused" if ok_after else "missed",
    fail_reason=f"post-fence poll did not refuse with 0 hits: hits={hits_delta} entry={after_entry}",
    exec_rec=ex,
    elapsed_ms=ms,
)

# ----------------------------------------------------------------------------
# 7. chain.verify, chain.tamper, and object.corrupt
# ----------------------------------------------------------------------------
rc, out, err, ex, ms = run_xtask([
    "capture", "verify",
    "--capture-dir", str(CAP_MAIN),
    "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH),
    "--check-handoff",
])
ok_cv = (rc == 0)
record_check(
    step="chain.verify",
    inputs={
        "capture_log": sha256_file(main_log),
        "manifest": sha256_file(MANIFEST_PATH),
        "rss_object": rss_fixture_sha,
    },
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_cv},
    cmp_op="eq",
    ok=ok_cv,
    decision="accepted" if ok_cv else "refused",
    fail_reason=f"chain.verify failed: {err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
)


# Re-chain mutated receipts so these are semantic failures, not hash mismatches.
original_entries = [json.loads(line) for line in main_log.read_text(encoding="utf-8").splitlines()]
cursor_index = next(i for i, row in enumerate(original_entries) if row["event"] == "cursor")

def write_rechained_capture(path: Path, rows: list) -> None:
    previous = None
    lines = []
    for index, row in enumerate(rows):
        row["seq"] = index
        row["prev"] = previous
        row["request_id"] = f'req-{row["feed"]}-{index:06}'
        line = canonical_json(row)
        previous = sha256_bytes(line.encode("utf-8"))
        lines.append(line)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")

def foreign_endpoint(rows: list) -> None:
    rows[0]["url"] += "?off-list"
    rows[0]["client_exec"]["argv"][-1] = rows[0]["url"]

def change_frozen_field(rows: list, field: str, value: str) -> None:
    # Keep the cursor/fenced pair and its subsequent fenced refusals consistent.
    # Only the prior replayed history should contradict the altered value.
    cursor, fenced = rows[cursor_index:cursor_index + 2]
    assert fenced["event"] == "fenced"
    assert cursor[field] == fenced[field] and cursor[field] != value
    cursor[field] = fenced[field] = value
    if field == "retry_after_until":
        for entry in rows[cursor_index + 2:]:
            if entry["outcome"] == "refused{fenced}":
                entry[field] = value

for trial, (name, mutate, expected_error) in enumerate([
    ("foreign_endpoint", foreign_endpoint, "capture_receipt_invalid"),
    ("foreign_manifest", lambda rows: rows[0].update(manifest_sha256="sha256:" + "0" * 64), "capture_receipt_invalid"),
    ("cursor_slot", lambda rows: change_frozen_field(rows, "slot", "2026-11-29T11:30:00Z"),
     f"capture_receipt_invalid at seq {cursor_index}: lifecycle receipt slot differs from replayed feed state"),
    ("cursor_retry", lambda rows: change_frozen_field(rows, "retry_after_until", "2026-12-01T00:00:00Z"),
     f"capture_receipt_invalid at seq {cursor_index}: lifecycle receipt retry deadline differs from replayed feed state"),
    ("missing_drain", lambda rows: rows.pop(next(i for i, row in enumerate(rows) if row["event"] == "fence_requested")), "capture_receipt_invalid"),
    ("extra_client_url", lambda rows: rows[0]["client_exec"]["argv"].__setitem__(slice(1, 1), ["--url", "https://offlist.invalid/"]), "client_exec_profile_drift"),
    ("extra_client_retry", lambda rows: rows[0]["client_exec"]["argv"].__setitem__(slice(1, 1), ["--retry", "3"]), "client_exec_profile_drift"),
    ("missing_client_disable", lambda rows: rows[0]["client_exec"]["argv"].pop(0), "client_exec_profile_drift"),
]):
    changed_cap = WORK_DIR / f"cap-semantic-{name}"
    shutil.copytree(CAP_MAIN, changed_cap)
    rows = json.loads(json.dumps(original_entries))
    mutate(rows)
    changed_log = changed_cap / "ferc.ecollection.rss/requests.ndjson"
    write_rechained_capture(changed_log, rows)
    rc, out, err, ex, ms = run_xtask([
        "capture", "verify", "--capture-dir", str(changed_cap),
        "--feed", "ferc.ecollection.rss", "--manifest", str(MANIFEST_PATH), "--check-handoff",
    ])
    caught = rc != 0 and expected_error in err
    record_check(
        step=f"handoff.semantic.{name}",
        inputs={"manifest": sha256_file(MANIFEST_PATH), "capture_log": sha256_file(changed_log)},
        expected={"t": "bool", "v": True, "src": "spec:BD-232"},
        observed={"t": "bool", "v": caught}, cmp_op="eq", ok=caught,
        decision="caught" if caught else "missed",
        fail_reason=f"re-chained invalid receipt admitted: {name} rc={rc} err={err.strip()}",
        exec_rec=ex, elapsed_ms=ms,
        fault={"class": f"handoff.{name}", "library": HARNESS_DIGEST, "trial": trial,
               "control": "xtask:capture.receipt_semantics" if caught else "missed"},
    )

# Restart exactly after the cursor fsync, on a different budget-window day.
cursor_crash_cap = WORK_DIR / "cap-cursor-crash"
shutil.copytree(CAP_MAIN, cursor_crash_cap)
cursor_crash_log = cursor_crash_cap / "ferc.ecollection.rss/requests.ndjson"
prefix = json.loads(json.dumps(original_entries[:cursor_index + 1]))
write_rechained_capture(cursor_crash_log, prefix)
frozen_bytes = cursor_crash_log.read_bytes()
frozen_budget = prefix[-1]["budget_after"]
hits_before = total_server_hits()
rc, out, err, ex, ms = run_xtask([
    "capture", "fence", "ferc.ecollection.rss", "--manifest", str(MANIFEST_PATH),
    "--capture-dir", str(cursor_crash_cap), "--now", "2026-11-30T12:00:00Z",
    "--simulate-inflight-timeout", "--jitter-seed", JITTER_SEED,
])
frozen_resume = json.loads(out.strip()) if out.strip() else {}
resumed_lines = cursor_crash_log.read_text(encoding="utf-8").splitlines()
resume_ok = (
    rc == 0 and frozen_resume.get("event") == "fenced"
    and frozen_resume.get("budget_after") == frozen_budget
    and cursor_crash_log.read_bytes().startswith(frozen_bytes)
    and len(resumed_lines) == len(prefix) + 1 and total_server_hits() == hits_before
)
record_check(
    step="fence.restart_after_cursor",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "capture_log": sha256_file(cursor_crash_log)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": resume_ok}, cmp_op="eq", ok=resume_ok,
    decision="accepted" if resume_ok else "missed",
    fail_reason=f"frozen cursor changed across restart: rc={rc} err={err.strip()}",
    exec_rec=ex, elapsed_ms=ms,
)

# Tampered copy of log -> must fail verification with capturelog_chain_broken at seq 1
tamper_dir = WORK_DIR / "cap-tamper"
shutil.copytree(CAP_MAIN, tamper_dir)
t_log = tamper_dir / "ferc.ecollection.rss/requests.ndjson"
t_lines = t_log.read_text(encoding="utf-8").splitlines()
orig_t_line0 = t_lines[0]
t_lines[0] = t_lines[0].replace("req-ferc", "req-Xerc", 1)
mutated_t_line0 = (t_lines[0] != orig_t_line0)
t_log.write_text("\n".join(t_lines) + "\n", encoding="utf-8")
rc, out, err, ex, ms = run_xtask([
    "capture", "verify", "--capture-dir", str(tamper_dir), "--feed", "ferc.ecollection.rss"
])
ok_tamper = (
    mutated_t_line0
    and rc != 0
    and "capturelog_chain_broken" in err
    and "seq 1" in err
)
record_check(
    step="chain.tamper",
    inputs={"tampered_log": sha256_file(t_log)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_tamper},
    cmp_op="eq",
    ok=ok_tamper,
    decision="refused" if ok_tamper else "missed",
    fail_reason=f"tampered chain did not fail with capturelog_chain_broken at seq 1: mutated={mutated_t_line0} rc={rc} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "integrity.chain_line_mutation",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.verify" if ok_tamper else "missed",
    },
)

# Corrupted object copy -> must fail verification
corrupt_dir = WORK_DIR / "cap-corrupt"
shutil.copytree(CAP_MAIN, corrupt_dir)
c_obj = corrupt_dir / "ferc.ecollection.rss/objects" / rss_fixture_sha.split(":", 1)[1]
c_bytes = bytearray(c_obj.read_bytes())
c_bytes[0] ^= 0xFF
c_obj.write_bytes(bytes(c_bytes))
rc, out, err, ex, ms = run_xtask([
    "capture", "verify", "--capture-dir", str(corrupt_dir), "--feed", "ferc.ecollection.rss"
])
ok_corrupt = (rc != 0 and "capture_object_corrupt" in err)
record_check(
    step="object.corrupt",
    inputs={"corrupted_object": sha256_file(c_obj)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_corrupt},
    cmp_op="eq",
    ok=ok_corrupt,
    decision="refused" if ok_corrupt else "missed",
    fail_reason=f"corrupted object did not fail verify: rc={rc} err={err.strip()}",
    exec_rec=ex,
    elapsed_ms=ms,
    fault={
        "class": "integrity.object_byte_corruption",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.verify" if ok_corrupt else "missed",
    },
)

# ----------------------------------------------------------------------------
# 8. Handoff receipt & fence-invariant negatives (Item 5c & Item 8, passing VALID manifest!)
# ----------------------------------------------------------------------------
clean_main_entries = [json.loads(l) for l in main_log.read_text(encoding="utf-8").splitlines()]

# 8a. Historical receipt client.executable_sha256 & executable_blake3 mismatch (passes verify_client_executable!)
h_pin_dir = WORK_DIR / "cap-handoff-pin-sha"
shutil.copytree(CAP_MAIN, h_pin_dir)
h_pin_log = h_pin_dir / "ferc.ecollection.rss/requests.ndjson"
h_pin_entries = json.loads(json.dumps(clean_main_entries))
h_pin_entries[0]["client"]["executable_sha256"] = flip_last_hex(h_pin_entries[0]["client"]["executable_sha256"])
rechain_capture_log(h_pin_log, h_pin_entries)
rc_hs, _, err_hs, ex_hs, ms_hs = run_xtask([
    "capture", "verify", "--capture-dir", str(h_pin_dir), "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH), "--check-handoff",
])

h_b3_dir = WORK_DIR / "cap-handoff-pin-b3"
shutil.copytree(CAP_MAIN, h_b3_dir)
h_b3_log = h_b3_dir / "ferc.ecollection.rss/requests.ndjson"
h_b3_entries = json.loads(json.dumps(clean_main_entries))
h_b3_entries[0]["client"]["executable_blake3"] = flip_last_hex(h_b3_entries[0]["client"]["executable_blake3"])
rechain_capture_log(h_b3_log, h_b3_entries)
rc_hb, _, err_hb, _, ms_hb = run_xtask([
    "capture", "verify", "--capture-dir", str(h_b3_dir), "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH), "--check-handoff",
])
ok_h_pin = (
    rc_hs != 0
    and "handoff_client_pin_mismatch (executable_sha256)" in err_hs
    and "seq 0" in err_hs
    and rc_hb != 0
    and "handoff_client_pin_mismatch (executable_blake3)" in err_hb
    and "seq 0" in err_hb
)
record_check(
    step="handoff.receipt_pin_mismatch",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "mutated_sha_log": sha256_file(h_pin_log), "mutated_b3_log": sha256_file(h_b3_log)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_h_pin},
    cmp_op="eq",
    ok=ok_h_pin,
    decision="caught" if ok_h_pin else "missed",
    fail_reason=f"handoff receipt pin check missed: sha=({rc_hs},{err_hs.strip()}) b3=({rc_hb},{err_hb.strip()})",
    exec_rec=ex_hs,
    elapsed_ms=ms_hs + ms_hb,
    fault={
        "class": "handoff.receipt_client_pin_mismatch",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.verify" if ok_h_pin else "missed",
    },
)

# 8b. Historical receipt client.profile_sha256 drift (passes verify_client_executable!)
h_prof_dir = WORK_DIR / "cap-handoff-prof"
shutil.copytree(CAP_MAIN, h_prof_dir)
h_prof_log = h_prof_dir / "ferc.ecollection.rss/requests.ndjson"
h_prof_entries = json.loads(json.dumps(clean_main_entries))
h_prof_entries[0]["client"]["profile_sha256"] = flip_last_hex(h_prof_entries[0]["client"]["profile_sha256"])
rechain_capture_log(h_prof_log, h_prof_entries)
rc_hp, _, err_hp, ex_hp, ms_hp = run_xtask([
    "capture", "verify", "--capture-dir", str(h_prof_dir), "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH), "--check-handoff",
])
ok_h_prof = (rc_hp != 0 and "handoff_client_profile_drift" in err_hp and "seq 0" in err_hp)
record_check(
    step="handoff.receipt_profile_drift",
    inputs={"manifest": sha256_file(MANIFEST_PATH), "mutated_log": sha256_file(h_prof_log)},
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_h_prof},
    cmp_op="eq",
    ok=ok_h_prof,
    decision="caught" if ok_h_prof else "missed",
    fail_reason=f"handoff receipt profile drift missed: rc={rc_hp} err={err_hp.strip()}",
    exec_rec=ex_hp,
    elapsed_ms=ms_hp,
    fault={
        "class": "handoff.receipt_profile_drift",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.verify" if ok_h_prof else "missed",
    },
)

# 8c. Handoff cursor ordering, post-fence capture immutability, missing object, and bad budget negatives (Item 8)
c_idx = next(i for i, e in enumerate(clean_main_entries) if e.get("event") == "cursor")
f_idx = next(i for i, e in enumerate(clean_main_entries) if e.get("event") == "fenced")

h_ord_dir = WORK_DIR / "cap-handoff-order"
shutil.copytree(CAP_MAIN, h_ord_dir)
h_ord_entries = json.loads(json.dumps(clean_main_entries))
h_ord_entries[c_idx], h_ord_entries[f_idx] = h_ord_entries[f_idx], h_ord_entries[c_idx]
rechain_capture_log(h_ord_dir / "ferc.ecollection.rss/requests.ndjson", h_ord_entries)
rc_ho, _, err_ho, ex_ho, ms_ho = run_xtask([
    "capture", "verify", "--capture-dir", str(h_ord_dir), "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH), "--check-handoff",
])

h_post_dir = WORK_DIR / "cap-handoff-postcap"
shutil.copytree(CAP_MAIN, h_post_dir)
h_post_entries = json.loads(json.dumps(clean_main_entries))
extra_cap = json.loads(json.dumps(clean_main_entries[0]))
extra_cap["request_id"] = "req-ferc.ecollection.rss-postfence"
h_post_entries.append(extra_cap)
rechain_capture_log(h_post_dir / "ferc.ecollection.rss/requests.ndjson", h_post_entries)
rc_hpost, _, err_hpost, _, ms_hpost = run_xtask([
    "capture", "verify", "--capture-dir", str(h_post_dir), "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH), "--check-handoff",
])

h_obj_dir = WORK_DIR / "cap-handoff-noobj"
shutil.copytree(CAP_MAIN, h_obj_dir)
h_obj_entries = json.loads(json.dumps(clean_main_entries))
h_obj_entries[c_idx]["last_object_sha256"] = None
h_obj_entries[f_idx]["last_object_sha256"] = None
rechain_capture_log(h_obj_dir / "ferc.ecollection.rss/requests.ndjson", h_obj_entries)
rc_hobj, _, err_hobj, _, ms_hobj = run_xtask([
    "capture", "verify", "--capture-dir", str(h_obj_dir), "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH), "--check-handoff",
])

h_bud_dir = WORK_DIR / "cap-handoff-badbudget"
shutil.copytree(CAP_MAIN, h_bud_dir)
h_bud_entries = json.loads(json.dumps(clean_main_entries))
h_bud_entries[c_idx]["budget_before"] = 999
h_bud_entries[c_idx]["budget_after"] = 999
h_bud_entries[f_idx]["budget_before"] = 999
h_bud_entries[f_idx]["budget_after"] = 999
rechain_capture_log(h_bud_dir / "ferc.ecollection.rss/requests.ndjson", h_bud_entries)
rc_hbud, _, err_hbud, _, ms_hbud = run_xtask([
    "capture", "verify", "--capture-dir", str(h_bud_dir), "--feed", "ferc.ecollection.rss",
    "--manifest", str(MANIFEST_PATH), "--check-handoff",
])

ok_h_invariants = (
    rc_ho != 0 and "handoff_cursor_after_fence" in err_ho
    and rc_hpost != 0 and "handoff_activity_after_fence" in err_hpost
    and rc_hobj != 0 and "handoff_cursor_object_mismatch" in err_hobj
    and rc_hbud != 0 and "handoff_cursor_budget_mismatch" in err_hbud
)
record_check(
    step="handoff.cursor_and_fence_invariants_rejected",
    inputs={
        "manifest": sha256_file(MANIFEST_PATH),
        "mutated_budget_log": sha256_file(h_bud_dir / "ferc.ecollection.rss/requests.ndjson"),
        "mutated_obj_log": sha256_file(h_obj_dir / "ferc.ecollection.rss/requests.ndjson"),
        "mutated_order_log": sha256_file(h_ord_dir / "ferc.ecollection.rss/requests.ndjson"),
        "mutated_post_log": sha256_file(h_post_dir / "ferc.ecollection.rss/requests.ndjson"),
    },
    expected={"t": "bool", "v": True, "src": "spec:BD-232"},
    observed={"t": "bool", "v": ok_h_invariants},
    cmp_op="eq",
    ok=ok_h_invariants,
    decision="caught" if ok_h_invariants else "missed",
    fail_reason=(
        f"handoff invariants missed: order=({rc_ho},{err_ho.strip()}) "
        f"post=({rc_hpost},{err_hpost.strip()}) obj=({rc_hobj},{err_hobj.strip()}) "
        f"budget=({rc_hbud},{err_hbud.strip()})"
    ),
    exec_rec=ex_ho,
    elapsed_ms=ms_ho + ms_hpost + ms_hobj + ms_hbud,
    fault={
        "class": "handoff.cursor_order_immutability_and_fields",
        "library": HARNESS_DIGEST,
        "trial": 0,
        "control": "xtask:capture.verify" if ok_h_invariants else "missed",
    },
)

# ----------------------------------------------------------------------------
# run.end
# ----------------------------------------------------------------------------
total_steps = step_pass + step_fail + step_not_run
end_verdict = "FAIL" if (step_fail > 0 or step_not_run > 0 or step_pass == 0) else "PASS"
crash_pack_digest = None
end_reason = None
if end_verdict == "FAIL":
    end_reason = f"{step_fail} step(s) failed, {step_not_run} not run, {step_pass} passed"
    crash_pack_digest = tl.persist_crash_pack(
        LOG_OUT, "BD-232", RUN_ID, [r["step"] for r in records if r["verdict"] != "PASS"], SCRIPT_PATH,
        xtask_bin=XTASK_BIN,
    )
    if crash_pack_digest is None:
        end_reason += f"; {tl.CRASH_PACK_UNAVAILABLE}"

make_record(
    step="run.end",
    inputs={"capture_log": sha256_file(main_log)},
    expected=None,
    observed={
        "t": "counts",
        "n": str(total_steps),
        "pass": str(step_pass),
        "fail": str(step_fail),
        "not_run": str(step_not_run),
    },
    cmp_op="none",
    verdict=end_verdict,
    decision="accepted" if end_verdict == "PASS" else "refused",
    reason=end_reason,
    exec_rec=None,
    elapsed_ms=(time.monotonic_ns() - t_start) / 1_000_000.0,
    crash_pack=crash_pack_digest,
)

# ----------------------------------------------------------------------------
# Write NDJSON log and self-validate every PR7 / BD-042 FMT-TESTLOG-1 rule
# ----------------------------------------------------------------------------
LOG_OUT.parent.mkdir(parents=True, exist_ok=True)
lines = [canonical_json(r) for r in records]
log_bytes = ("\n".join(lines) + "\n").encode("utf-8")
LOG_OUT.write_bytes(log_bytes)

raw_text = log_bytes.decode("utf-8")
assert not raw_text.startswith("\ufeff"), "BOM forbidden"
raw_lines = tl.ndjson_lines(LOG_OUT.read_bytes())
assert len(raw_lines) == len(records) and len(raw_lines) >= 2

VALID_SEED_KINDS = ("lab", "generator", "fixture", "commitment", "none")
VALID_SRC_PREFIXES = ("oracle:", "fixture:", "gate_row:", "spec:")
ALLOWED_BIN_DIGESTS = {"xtask": XTASK_BLAKE3, "curl": CURL_BLAKE3}

trace_lines = []
for idx, line in enumerate(raw_lines):
    obj = json.loads(line)
    assert list(obj.keys()) == EXPECTED_KEYS, f"seq {idx}: key mismatch"
    assert canonical_json(obj) == line, f"seq {idx}: non-canonical line"
    assert obj["schema"] == "fpline.testlog/1"
    assert TS_RE.match(obj["ts"])
    assert RUN_ID_RE.match(obj["run_id"]) and obj["run_id"] == RUN_ID
    assert obj["seq"] == idx
    assert obj["bead"] == "BD-232"
    assert STEP_RE.match(obj["step"])
    assert isinstance(obj["seed"], dict) and list(obj["seed"].keys()) == ["kind", "value"]
    assert obj["seed"]["kind"] in VALID_SEED_KINDS
    assert isinstance(obj["inputs"], dict)
    assert list(obj["inputs"].keys()) == sorted(obj["inputs"].keys())
    for r_key, r_dig in obj["inputs"].items():
        assert isinstance(r_dig, str) and DIGEST_RE.match(r_dig), f"seq {idx}: bad digest {r_key}={r_dig}"
    assert obj["inputs_digest"] == blake3_bytes(canonical_json(obj["inputs"]).encode("utf-8"))
    if obj["expected"] is None:
        assert obj["cmp"] == "none"
    else:
        src = obj["expected"].get("src")
        assert isinstance(src, str) and src.startswith(VALID_SRC_PREFIXES), f"seq {idx}: bad expected.src"
        assert obj["cmp"] != "none"
    if obj["cmp"] == "tol":
        assert isinstance(obj["tolerance_id"], str) and obj["tolerance_id"]
    else:
        assert obj["tolerance_id"] is None
    assert obj["verdict"] in ("PASS", "FAIL"), f"seq {idx}: NOT-RUN verdict forbidden (got {obj['verdict']})"
    if end_verdict == "PASS":
        assert obj["verdict"] == "PASS", f"seq {idx}: non-PASS verdict under PASS run.end"
    assert isinstance(obj["decision"], str) and DECISION_RE.match(obj["decision"])
    if obj["verdict"] == "PASS":
        assert obj["reason"] is None
    else:
        assert isinstance(obj["reason"], str) and 0 < len(obj["reason"].encode("utf-8")) <= 512
    if obj["refusal"] is not None:
        assert list(obj["refusal"].keys()) == ["code", "title"]
        assert REFUSAL_CODE_RE.match(obj["refusal"]["code"])
    if obj["fault"] is not None:
        assert list(obj["fault"].keys()) == ["class", "library", "trial", "control"]
        assert DIGEST_RE.match(obj["fault"]["library"])
        assert isinstance(obj["fault"]["trial"], int) and obj["fault"]["trial"] >= 0
    tl.validate_exec(obj["exec"], ALLOWED_BIN_DIGESTS, idx)
    if idx == 0:
        assert obj["step"] == "run.start"
        for name, digest in ALLOWED_BIN_DIGESTS.items():
            assert obj["inputs"].get(f"bin:{name}") == digest, f"missing run.start {name} pin"
    if idx == len(raw_lines) - 1:
        assert obj["step"] == "run.end"
        tl.validate_crash_pack(LOG_OUT, obj)
        assert int(obj["observed"]["n"]) == len(raw_lines) - 2
        if obj["verdict"] == "PASS":
            assert int(obj["observed"]["fail"]) == 0, "run.end PASS with fail > 0"
            assert int(obj["observed"]["not_run"]) == 0, "run.end PASS with not_run > 0"
            assert int(obj["observed"]["pass"]) > 0, "run.end PASS with pass == 0"

    tr = {k: v for k, v in obj.items() if k not in ("ts", "run_id", "elapsed_ms", "crash_pack")}
    if idx == 0 and isinstance(tr.get("observed"), dict) and isinstance(tr["observed"].get("v"), dict):
        tr = dict(tr)
        obs_copy = dict(tr["observed"])
        obs_copy["v"] = {k: v for k, v in obs_copy["v"].items() if k not in ("host", "runner")}
        tr["observed"] = obs_copy
    trace_lines.append(canonical_json(tr))

log_digest = blake3_bytes(log_bytes)
trace_digest = blake3_bytes(("\n".join(trace_lines) + "\n").encode("utf-8"))

print(
    canonical_json(
        {
            "bead": "BD-232",
            "run_id": RUN_ID,
            "verdict": end_verdict,
            "steps_total": total_steps,
            "steps_pass": step_pass,
            "steps_fail": step_fail,
            "steps_not_run": step_not_run,
            "log_path": str(LOG_OUT),
            "log_digest": log_digest,
            "trace_digest": trace_digest,
            "capture_log_sha256": sha256_file(main_log),
        }
    )
)

sys.exit(0 if (end_verdict == "PASS" and step_fail == 0 and step_not_run == 0 and step_pass > 0) else 1)
