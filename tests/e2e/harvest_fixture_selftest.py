#!/usr/bin/env python3
"""BD-283 E2E selftest: drives the real compiled fixture-host probe across all
10 scenarios over 127.0.0.1, verifies the 30-day replay corpus, verifies all 10
BD-232 bootstrap capturelog fixtures, and checks host-alias isolation, emitting
a validated FMT-TESTLOG-1 NDJSON log."""

from fractions import Fraction
import hashlib
import http.client
import json
import os
from pathlib import Path
import queue
import subprocess
import sys
import tempfile
import threading
import time
import tomllib

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tests/e2e"))
import testlog_v1 as tl  # noqa: E402

PACK_ROOT = REPO_ROOT / "data/fixtures/harvest"


def sha256_prefixed(data: bytes) -> str:
    return f"sha256:{hashlib.sha256(data).hexdigest()}"


def blake3_prefixed(data: bytes) -> str:
    return f"blake3:{tl.blake3_hex(data)}"


def expected_responses_from_toml(scenario_path: Path, requests: list[tuple[str, str | None]]) -> list[tuple[int, bytes]]:
    """Independently compute the expected (status, body_bytes) directly from the scenario TOML."""
    doc = tomllib.loads(scenario_path.read_text("utf-8"))
    hosts = {h["alias"]: h for h in doc["hosts"]}
    default_alias = doc["hosts"][0]["alias"]
    responses = doc.get("responses", [])
    ordinals: dict[tuple[str, str], int] = {}
    out: list[tuple[int, bytes]] = []
    for path, alias in requests:
        h_alias = alias if alias in hosts else default_alias
        key = (h_alias, path)
        ordinals[key] = ordinals.get(key, 0) + 1
        ord_n = ordinals[key]
        h = hosts[h_alias]
        if path == "/robots.txt":
            out.append((200, h["robots_txt"].encode("utf-8")))
            continue
        if path == h["terms_path"]:
            out.append((200, h["terms_body"].encode("utf-8")))
            continue
        chosen = None
        for r in responses:
            if r["host_alias"] == h_alias and r["path"] == path and r["ordinal"] == ord_n:
                chosen = r
                break
        if chosen is None:
            for r in responses:
                if r["host_alias"] == h_alias and r["path"] == path and r["ordinal"] == "*":
                    chosen = r
                    break
        if chosen is None:
            matching = [r for r in responses if r["host_alias"] == h_alias and r["path"] == path]
            if matching:
                chosen = max(matching, key=lambda r: int(r["ordinal"]) if r["ordinal"] != "*" else 0)
        if chosen is None:
            out.append((404, b"not found"))
        else:
            body = chosen.get("body", "").encode("utf-8")
            trunc = chosen.get("truncate_bytes")
            if isinstance(trunc, int) and trunc < len(body):
                body = body[:trunc]
            out.append((int(chosen["status"]), body))
    return out


def run_probe_scenario(
    probe_bin: str,
    scenario_path: Path,
    requests: list[tuple[str, str | None]],
    work_dir: Path,
) -> tuple[bool, int, bytes, list[tuple[int, bytes]], Path]:
    work_dir.mkdir(parents=True, exist_ok=True)
    rec_path = work_dir / f"{scenario_path.stem}.record.ndjson"
    probe_args = [
        "--scenario",
        str(scenario_path),
        "--port",
        "0",
        "--record",
        str(rec_path),
        "--max-requests",
        str(len(requests)),
    ]
    env = os.environ.copy()
    env["FPLINE_BD283_PROBE_ARGS"] = "\n".join(probe_args)
    cmd = [
        probe_bin,
        "--exact",
        "bd283_fixture_host_probe",
        "--ignored",
        "--nocapture",
    ]
    proc = subprocess.Popen(
        cmd,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env=env,
    )
    assert proc.stdout is not None
    # On a worker that runs tests on one thread, libtest prints `test bd283_fixture_host_probe ... ` and then the
    # probe's PORT= line on the same line, so the marker is not always at the start. The probe then waits for its
    # requests and never exits, and a readline() loop blocks for as long as it does: a missed marker held found1 on trj
    # until rch's 14400 s deadline. A reader thread keeps the 10 s limit real.
    found: queue.Queue = queue.Queue()

    def read_port() -> None:
        for line in proc.stdout:
            if "PORT=" in line:
                found.put(int(line.split("PORT=", 1)[1].split()[0]))
                return
        found.put(None)

    threading.Thread(target=read_port, daemon=True).start()
    try:
        port = found.get(timeout=10.0)
    except queue.Empty:
        port = None
    if port is None:
        proc.kill()
        _, stderr_txt = proc.communicate(timeout=5)
        rc = proc.returncode if proc.returncode is not None else 1
        return False, rc, stderr_txt.encode("utf-8"), [], rec_path

    responses: list[tuple[int, bytes]] = []
    for path, host_alias in requests:
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
        headers = {"User-Agent": "bd283-e2e-selftest/1"}
        if host_alias:
            headers["X-Fixture-Host"] = host_alias
        conn.request("GET", path, headers=headers)
        resp = conn.getresponse()
        try:
            body = resp.read()
        except http.client.IncompleteRead as ir:
            body = ir.partial
        responses.append((resp.status, body))
        conn.close()

    _, stderr_txt = proc.communicate(timeout=10)
    ok = proc.returncode == 0
    return ok, proc.returncode or 0, stderr_txt.encode("utf-8"), responses, rec_path


def verify_replay_30d_py(replay_dir: Path) -> tuple[bool, dict]:
    corpus = json.loads((replay_dir / "corpus.json").read_text("utf-8"))
    traj_lines = [
        json.loads(line)
        for line in (replay_dir / "expected_trajectory.ndjson").read_text("utf-8").splitlines()
        if line.strip()
    ]
    hosts = {h["alias"]: h for h in corpus["hosts"]}
    tokens = {a: Fraction(h["burst"], 1) for a, h in hosts.items()}
    last_ms = {a: 0 for a in hosts}
    cooldown = {a: 0 for a in hosts}
    daily: dict[tuple[str, int], int] = {}
    events = corpus["events"]
    ev_i = 0
    approved = False
    over_budget = 0
    admitted = 0
    refused = 0

    for idx, (req, exp) in enumerate(zip(corpus["requests"], traj_lines)):
        t = req["at_ms"]
        while ev_i < len(events) and events[ev_i]["at_ms"] <= t:
            ev = events[ev_i]
            if ev["kind"] == "scoped_approval_grant":
                approved = True
            elif ev["kind"] == "revocation_fence":
                approved = False
            elif ev["kind"] == "retry_after":
                cooldown[ev["host"]] = max(cooldown[ev["host"]], ev["at_ms"] + ev["seconds"] * 1000)
            ev_i += 1
        h = req["host"]
        cfg = hosts[h]
        dt = max(0, t - last_ms[h])
        tokens[h] = min(
            Fraction(cfg["burst"], 1),
            tokens[h] + Fraction(cfg["rate_num"], cfg["rate_den"]) * Fraction(dt, 1000),
        )
        last_ms[h] = t
        dk = (h, req["day"])
        used = daily.get(dk, 0)
        if h == "ebb-onehost.fixture" and req["path"] == "/oac" and not approved:
            dec = "refused_archive_off"
            refused += 1
        elif t < cooldown[h]:
            dec = "deferred_cooldown"
            refused += 1
        elif used >= cfg["daily_cap"]:
            dec = "refused_daily_cap"
            over_budget += 1
        elif tokens[h] < 1:
            dec = "refused_over_budget"
            over_budget += 1
        else:
            tokens[h] -= 1
            daily[dk] = used + 1
            dec = "admitted"
            admitted += 1
        if (
            dec != exp["decision"]
            or tokens[h].numerator != exp["tokens_after_num"]
            or tokens[h].denominator != exp["tokens_after_den"]
        ):
            return False, {"step": idx, "over_budget": over_budget + 1}

    return over_budget == 0, {
        "total_requests": len(corpus["requests"]),
        "admitted": admitted,
        "refused_policy_or_cooldown": refused,
        "over_budget": over_budget,
    }


def verify_bootstrap_fixture_py(log_path: Path, objects_dir: Path) -> tuple[str, int | None, str | None]:
    raw = log_path.read_text("utf-8")
    lines = raw.splitlines()
    if raw and not raw.endswith("\n"):
        return "refused", max(0, len(lines) - 1), "capturelog_truncated"
    prev = None
    ver_digests: dict[str, tuple[str, str]] = {}
    for idx, line in enumerate(lines):
        try:
            obj = json.loads(line)
        except Exception:
            return "refused", idx, "capturelog_corrupt"
        if obj.get("seq") != idx:
            return "refused", idx, "capturelog_seq_mismatch"
        if obj.get("prev") != prev:
            return "refused", idx, "capturelog_chain_broken"
        client = obj.get("client") or {}
        prof = client.get("profile_sha256") or ""
        if not prof.startswith("sha256:"):
            return "refused", idx, "missing_invocation_profile_digest"
        cver = client.get("version") or ""
        pair = (client.get("executable_sha256") or "", client.get("executable_blake3") or "")
        if cver in ver_digests and ver_digests[cver] != pair:
            return "refused", idx, "client_binary_digest_mismatch"
        ver_digests[cver] = pair
        sha_field = obj.get("sha256")
        if isinstance(sha_field, str) and sha_field.startswith("sha256:"):
            obj_file = objects_dir / f"{sha_field[7:]}.bin"
            if not obj_file.exists():
                return "refused", idx, "object_missing"
            if sha256_prefixed(obj_file.read_bytes()) != sha_field:
                return "refused", idx, "object_sha256_mismatch"
        prev = sha256_prefixed(line.encode("utf-8"))
    return "accepted", None, None


def main() -> int:
    probe_bin = os.environ.get("FIXTURE_HOST_PROBE_BIN") or os.environ.get("XTASK_BIN")
    if not probe_bin:
        sys.stderr.write("FIXTURE_HOST_PROBE_BIN must be set to the compiled probe binary\n")
        return 2
    out_path = os.environ.get("FPLINE_TESTLOG_OUT")
    if not out_path:
        sys.stderr.write("FPLINE_TESTLOG_OUT must be set\n")
        return 2

    manifest_path = PACK_ROOT / "manifest.json"
    manifest_bytes = manifest_path.read_bytes()
    manifest = json.loads(manifest_bytes.decode("utf-8"))
    manifest_b3 = tl.blake3_file(str(manifest_path))
    corpus_b3 = manifest["replay_30d"]["corpus_blake3"]
    probe_b3 = tl.blake3_file(probe_bin)
    stack_b3 = tl.blake3_file(str(REPO_ROOT / "franken-stack.lock"))
    sources_b3 = tl.blake3_file(str(REPO_ROOT / "registries/sources.toml"))
    git_label, commit_dig = tl.commit_digest(
        str(REPO_ROOT), [stack_b3, sources_b3, manifest_b3, corpus_b3]
    )

    base_inputs = {
        "bin:fixture-host": probe_b3,
        "scenarios": manifest_b3,
        "corpus": corpus_b3,
    }

    writer = tl.TestlogWriter(
        bead="BD-283",
        repo_root=str(REPO_ROOT),
        script_path=str(REPO_ROOT / "tests/e2e/harvest_fixture_selftest"),
        build_profile="coupon-dev-fixture",
        start_inputs={
            **base_inputs,
            "commit": commit_dig,
            "stack_lock": stack_b3,
            "registry": sources_b3,
            "fixtures": manifest_b3,
            "mutation_library": manifest_b3,
        },
        git_label=git_label,
    )

    scenario_probes: dict[str, list[tuple[str, str | None]]] = {
        "access_control": [("/portal", None), ("/challenge", None), ("/api/keyed", None)],
        "archive_and_ioc_one_host": [("/robots.txt", None), ("/oac", None), ("/ioc", None)],
        "cease": [("/feed", None)],
        "partial_and_invalid": [("/filing.xml", None), ("/filing.xml", None), ("/filing.xml", None)],
        "redirect_chain": [("/allowed/start", "federal-bulk.fixture"), ("/allowed/final", "federal-bulk.fixture")],
        "retry_after": [("/oac", None), ("/oac", None), ("/oac", None)],
        "revocation_fence": [("/oac", None), ("/oac", None)],
        "slow_inflight": [("/slow", None)],
        "stale_304": [("/series.csv", None), ("/series.csv", None), ("/series.csv", None)],
        "terms_change": [("/terms", None), ("/dataset", None)],
    }

    with tempfile.TemporaryDirectory(prefix="fpline-bd283-e2e-") as td:
        wdir = Path(td)

        for entry in manifest["scenarios"]:
            sid = entry["scenario_id"]
            sc_path = PACK_ROOT / entry["path"]
            reqs = scenario_probes[sid]
            exp_resps = expected_responses_from_toml(sc_path, reqs)
            exp_digest = blake3_prefixed(
                b"".join(f"{st}:".encode("ascii") + b + b"\n" for st, b in exp_resps)
            )
            t0 = time.monotonic()
            ok, rc, _err_b, resps, rec_path = run_probe_scenario(probe_bin, sc_path, reqs, wdir)
            elapsed_ms = max(1, int((time.monotonic() - t0) * 1000))
            rec_bytes = rec_path.read_bytes() if rec_path.exists() else b""
            rec_lines = [l for l in rec_bytes.decode("utf-8", errors="replace").splitlines() if l.strip()]
            obs_digest = (
                blake3_prefixed(b"".join(f"{st}:".encode("ascii") + b + b"\n" for st, b in resps))
                if ok and len(resps) == len(reqs)
                else "blake3:" + "0" * 64
            )
            ok_full = ok and len(rec_lines) == len(reqs) and obs_digest == exp_digest
            writer.emit(
                step=f"host.{sid}.serve",
                gate="GATE-DATA-03",
                inputs={**base_inputs, "scenario": entry["blake3"]},
                expected={"t": "str", "v": exp_digest, "src": f"fixture:{entry['blake3'][7:]}"},
                observed={"t": "str", "v": obs_digest},
                cmp_op="eq",
                verdict="PASS" if ok_full else "FAIL",
                decision="accepted" if ok_full else "refused",
                reason=None if ok_full else f"probe_rc={rc}:records={len(rec_lines)}",
                refusal=None,
                fault=None,
                exec_rec={
                    "bin": "fixture-host",
                    "bin_digest": probe_b3,
                    "argv": ["--scenario", str(sc_path), "--port", "0", "--max-requests", str(len(reqs))],
                    "env": {},
                    "exit": int(rc) if rc >= 0 else None,
                    "signal": -int(rc) if rc < 0 else None,
                    "outcome": "exit_no_envelope" if rc >= 0 else "signal",
                    "envelope_digest": None,
                    "envelope_event": None,
                    "anchor_before": None,
                    "anchor_after": None,
                    "certs": [],
                },
                elapsed_ms=elapsed_ms,
            )

        t0 = time.monotonic()
        r_ok, r_counts = verify_replay_30d_py(PACK_ROOT / "replay-30d")
        elapsed_ms = max(1, int((time.monotonic() - t0) * 1000))
        writer.emit(
            step="corpus.reference_replay",
            gate="GATE-DATA-03",
            inputs={**base_inputs, "corpus": corpus_b3},
            expected={"t": "int", "v": "0", "src": f"fixture:{corpus_b3[7:]}"},
            observed={"t": "int", "v": str(int(r_counts.get("over_budget", 1)))},
            cmp_op="eq",
            verdict="PASS" if r_ok else "FAIL",
            decision="accepted" if r_ok else "refused",
            reason=None if r_ok else "replay_30d_mismatch",
            refusal=None,
            fault=None,
            exec_rec=None,
            elapsed_ms=elapsed_ms,
        )

        obj_dir = PACK_ROOT / "bootstrap/objects"
        for bf in manifest["bootstrap"]["fixtures"]:
            fid = bf["fixture_id"]
            dec, fseq, fcode = verify_bootstrap_fixture_py(PACK_ROOT / bf["path"], obj_dir)
            exp_dec = bf["expected_decision"]
            exp_seq = bf["expected_fail_seq"]
            exp_code = bf["expected_error_code"]
            b_ok = dec == exp_dec and fseq == exp_seq and fcode == exp_code
            writer.emit(
                step=f"bootstrap.verify.{fid}",
                gate="GATE-DATA-03",
                inputs={**base_inputs, "bootstrap": bf["blake3"]},
                expected={"t": "str", "v": f"{exp_dec}:{exp_seq}:{exp_code}", "src": f"fixture:{bf['blake3'][7:]}"},
                observed={"t": "str", "v": f"{dec}:{fseq}:{fcode}"},
                cmp_op="eq",
                verdict="PASS" if b_ok else "FAIL",
                decision=dec,
                reason=None if b_ok else f"bootstrap_mismatch_{fid}",
                refusal=None,
                fault=None,
                exec_rec=None,
                elapsed_ms=1,
            )

        sc_redir = PACK_ROOT / "scenarios/redirect_chain.toml"
        t0 = time.monotonic()
        ok_a, rc_a, _, ra, _ = run_probe_scenario(
            probe_bin,
            sc_redir,
            [("/allowed/start", "federal-bulk.fixture"), ("/allowed/final", "federal-bulk.fixture")],
            wdir / "iso_a",
        )
        ok_b, rc_b, _, rb, _ = run_probe_scenario(
            probe_bin,
            sc_redir,
            [
                ("/cross-host", "alt-host.fixture"),
                ("/allowed/start", "federal-bulk.fixture"),
                ("/robots.txt", "alt-host.fixture"),
                ("/allowed/final", "federal-bulk.fixture"),
            ],
            wdir / "iso_b",
        )
        iso_ok = ok_a and ok_b and len(ra) == 2 and len(rb) == 4 and ra[0] == rb[1] and ra[1] == rb[3]
        writer.emit(
            step="isolation.check",
            gate="GATE-DATA-03",
            inputs=base_inputs,
            expected={"t": "bool", "v": True, "src": f"fixture:{manifest_b3[7:]}"},
            observed={"t": "bool", "v": iso_ok},
            cmp_op="eq",
            verdict="PASS" if iso_ok else "FAIL",
            decision="accepted" if iso_ok else "refused",
            reason=None if iso_ok else f"isolation_failed_rc={rc_a},{rc_b}",
            refusal=None,
            fault=None,
            exec_rec=None,
            elapsed_ms=max(1, int((time.monotonic() - t0) * 1000)),
        )

    receipt = writer.finish_and_write(out_path)
    print(tl.canonical_json(receipt))
    return 0 if receipt["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
