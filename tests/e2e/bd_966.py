"""BD-966. Join retained Shadow operations with live scope checks on the same candidate."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import tomllib

from bd_094 import BASE, CLI, DAEMON, EVALUATE, ROOT, digest, opens
from bd_095 import KEY, STAGE
import keys_m0_matrix as matrix
import testlog_v1 as tl


XTASK = str(Path(os.environ["XTASK_BIN"]).resolve(strict=True))
OWNERS = ("fpline-service", "fpline-units", "fpline-cos", "fpline-forecast", "fpline-envelope", "fpline-claim")
PROFILES = {"m0", "m0-kill-fsql"}
SEED = digest(["BD-966", "signed Shadow T-1", "Page 700", "2.00 mi"])
FAULT = "receipt_digest_changed"
CONTROL = "FPLINE-REF-608"
LIBRARY = digest({FAULT: CONTROL})
MANIFEST = dict(library_digest=LIBRARY, classes={FAULT: dict(trials=1, controls=[CONTROL])})


def inventory(crate):
    """Match BD-956 exactly, including the first literal test marker cutoff."""
    rows = {}
    for path in sorted((ROOT / "crates" / crate / "src").rglob("*.rs")):
        count = 0
        for line in path.read_text(encoding="utf-8").splitlines():
            text = line.strip()
            if text == "#[cfg(test)]":
                break
            if text and not text.startswith("//"):
                count += 1
        rows[str(path.relative_to(ROOT))] = count
    if not rows or not sum(rows.values()):
        raise ValueError("missing source population")
    return rows


def main():
    bins = {name: tl.blake3_file(path) for name, path in
            (("fpline", CLI), ("fplined", DAEMON), ("xtask", XTASK))}
    budgets = ROOT / "registries/budgets.toml"
    limits = {row["crate"]: round(row["kloc_target"] * 1000)
              for row in tomllib.loads(budgets.read_text())["crate"]}
    script = tl.blake3_file(__file__)
    fixtures = digest([SEED, *[tl.blake3_file(str(Path(__file__).with_name(file))) for file in
                              ("bd_094.py", "bd_095.py", "keys_m0_matrix.py", "bd-956-bridge-integration.py")]])
    git, candidate = tl.commit_digest(str(ROOT), [*bins.values(), script, fixtures, tl.blake3_file(str(budgets))])
    profile = os.environ.get("BD966_PROFILE", "m0")
    inputs = {"bin:" + k: v for k, v in bins.items()}
    inputs.update(commit=candidate, fixtures=fixtures, script=script, mutation_library=LIBRARY,
                  registry=tl.blake3_file(str(budgets)),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                  profiles=tl.blake3_file(str(ROOT / "registries/build_profiles.toml")))
    log = tl.TestlogWriter(bead="BD-966", repo_root=str(ROOT), script_path=__file__, build_profile=profile,
        git_label=git, start_inputs=inputs, replay_argv=["bash", "tests/e2e/bd-966.sh"])
    root = Path(tempfile.mkdtemp(prefix="fpl966-", dir="/tmp"))
    proc = None

    def record(step, expected, observed, ms, execution=None, extra=None, comparison="eq", refusal=None):
        if comparison == "le":
            ok = observed <= expected
        elif comparison == "lt":
            ok = observed < expected
        else:
            ok = observed == expected
        fault = None
        if step == "gate.changed_proof":
            fault = {"class": FAULT, "trial": 0, "library": LIBRARY, "control": CONTROL if ok else "missed"}
        log.emit(step=step.replace("-", "_"), gate="GATE-SCOPE-01", stage="profiles", seed={"kind": "fixture", "value": SEED},
                 inputs={"candidate": candidate, "fixtures": fixtures, **(extra or {})},
                 expected=dict(tl.capture_typed_value(expected), src="spec:BD-966"),
                 observed=tl.capture_typed_value(observed), cmp_op=comparison,
                 verdict="PASS" if ok else "FAIL", decision="accepted" if ok and not refusal else "refused",
                 refusal=refusal, reason=None if ok else "Mismatch at " + step,
                 fault=fault, exec_rec=execution, elapsed_ms=ms)
        return ok

    def invoke(step, words, verb, check, anchor=None, credential=None):
        rc, reply, _, execution, ms = client.invoke(credential or reader, words, verb, {}, None, anchor_before=anchor)
        body = reply.get("data") or {}
        try:
            valid = bool(check(body)) and (anchor is None or reply.get("anchor") == anchor)
        except (ValueError, KeyError, IndexError, TypeError):
            valid = False
        execution["certs"] = [reply["certificate"]] if reply.get("certificate") else []
        # Preserve the command shape. Pin private selectors by digest only.
        execution["argv"] = [v if i == 0 or v.startswith("--") or v in words[:2] else "<redacted>"
                             for i, v in enumerate(execution["argv"])]
        denied = step == "gate.changed_proof"
        refusal = reply.get("refusal") or {}
        expected = dict(exit=7 if denied else 0, verb=verb, event="refusal" if denied else "result",
                        code=CONTROL if denied else "none", valid=True)
        observed = dict(exit=rc, verb=reply.get("verb", ""), event=reply.get("event", ""),
                        code=refusal.get("code", "none"), valid=valid)
        ok = record(step, expected, observed, ms, execution, {"command": digest(words), "anchor": digest(anchor)},
                    refusal=dict(code=refusal["code"], title=refusal["title"]) if refusal else None)
        if not ok:
            raise ValueError(step)
        return body

    try:
        data, sock, reader = root / "data", root / "sock", root / "reader"
        data.mkdir()
        proc = matrix._start_daemon(DAEMON, data, sock, reader, root / "owner", root / "ci")
        client = matrix.Client(sock, CLI, bins["fpline"])
        invoke("orient", ["world", "show"], "world.show", lambda b: b["mode"] == "S")
        units = ["units", "conversion", "run", "--value", "2.00", "--from-unit", "mi", "--to-unit", "m"]
        invoke("units.exact", units, "units.conversion.run", lambda b:
               b["result_numerator"] == "402336" and b["result_denominator"] == "125"
               and b["source_scale"] == 2 and b["evidence_cap"] == "exact_definition"
               and b["factors"][0]["source"]["id"] == "CONST-MILE-M" and b["rounding_rule"] is None)
        if os.environ["BD966_SIGNED_WORLD"] != "shp.fixture" or profile not in PROFILES | {"m0-service-only"}:
            raise ValueError("unexpected signed fixture")
        client = matrix.Client(Path(os.environ["BD966_SIGNED_SOCKET"]), CLI, bins["fpline"])
        reader = Path(os.environ["BD966_SIGNED_READER"])
        reviewer = Path(os.environ["BD966_SIGNED_REVIEWER"])
        cut, filing = os.environ["BD966_SIGNED_CUT"], os.environ["BD966_FILING_CUT"]
        rid = os.environ["BD966_SIGNED_ID"]
        cos = ["tariff", "cos", "run", "--company-id", "C001060", "--year", "2025",
               "--as-of", filing, "--vintage", "latest-at-cut", "--allow-older-cut"]
        def complete(b):
            return (b["complete"] and not b["assured"] and b["status"] == "screen-only"
                    and [b[k]["minor"] for k in ("computed_total", "filed_total", "residual")] == ["6500", "6600", "-100"])
        first = invoke("filing.open", cos, "tariff.cos", complete, filing)
        show = ["forecast", "show", rid, "--verify-receipt", "--as-of", cut]
        prior = invoke("forecast.recovered", show, "forecast.show", lambda b:
            opens(b, os.environ["BD966_SIGNED_COMMITMENT"]) and b["registration_id"] == rid
            and b["receipt_authentication"] == "timing_verified" and b["receipt_in_period"]
            and b["receipt_earliest_unix_secs"] == BASE + 34 and b["receipt_latest_unix_secs"] == BASE + 36
            and b["receipt_policy_digest"] == os.environ["BD966_SIGNED_POLICY"], cut)
        def population(step, ids):
            return invoke(step, ["forecast", "real-lane", "evaluate", "--registration-ids-json",
                        tl.canonical_json(ids), "--as-of", cut], EVALUATE, lambda b:
                b["world_scope"] == "shadow" and b["submitted"] == len(ids)
                and b["unique_registrations"] == b["authenticated"] == b["nowcast"] == 1
                and not b["eligible_registration_ids"] and b["counted"] == 0
                and b["registrations"][0]["exclusion_reason"] == "nowcast_at_issue", cut)
        one = population("population.once", [rid])
        two = population("population.duplicate", [rid, rid])
        record("population.invariance", digest(dict(one, submitted=2)), digest(two), 0)
        packet = {k: prior[k] for k in ("registration_id", "request_digest", "commitment_digest",
                                       "receipt_policy_digest", "receipt_proof_digest")}
        packet.update(registration_key=KEY, input_anchor=prior["registration"]["anchor_id"],
                      cut_anchor_id=cut, receipt_cas_blake3=prior["recorded_receipt"]["cas_blake3"])
        gate = ["gate", "run", STAGE, "--cut-anchor-id", cut, "--items-json", tl.canonical_json([packet])]
        invoke("gate.review", gate, "gate.run", lambda b:
               b["gate_id"] == STAGE and b["scope"] == "retained_t1_receipts" and b["counted"] == 0
               and b["qualification"] == "withheld" and b["verified_external_receipts"] == 1
               and len(b["manifest_digest"]) == 64, cut, reviewer)
        altered = dict(packet, receipt_proof_digest="11" * 32)
        invoke("gate.changed_proof", [*gate[:-1], tl.canonical_json([altered])], "gate.run",
               lambda b: b == {"untrusted": []}, credential=reviewer)
        invoke("filing.replay", cos, "tariff.cos", lambda b: complete(b) and b == first, filing)
        invoke("forecast.replay", show, "forecast.show", lambda b: b == prior, cut)
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, IndexError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            record("invoke" if proc else "launch", "completed", type(exc).__name__, 0)
    finally:
        matrix._stop_daemon(proc)

    # A failing gate is data. Keep collecting the independent counts even if
    # the first crate exceeds its limit or an RPC disagrees with its golden.
    for crate in OWNERS:
        start = time.monotonic_ns()
        rows = inventory(crate)
        limit = min(limits[crate], 12000) if crate == "fpline-service" else limits[crate]
        record("bridge." + crate, limit, sum(rows.values()), (time.monotonic_ns() - start) / 1e6,
               extra={"population": digest(rows), "paths": digest(sorted(rows))}, comparison="le")
    for name, args in (("budgets", ["check-budgets", "--json"]),
                       ("layers", ["check-layers", "--live", "--json"]),
                       ("scope", ["check-scope", "--live", "--json"])):
        result, execution, ms = tl.run_binary("xtask", XTASK, bins["xtask"], args, str(ROOT), timeout_s=120)
        try:
            report = json.loads(result.stdout)
        except ValueError:
            report = {}
        valid = isinstance(report, dict) and bool(report)
        if name == "scope" and valid:
            profiles = {p["profile"]: p for p in report.get("profiles", [])}
            valid = (report.get("check") == "check-scope" and report.get("evidence_class") == "live"
                     and PROFILES.issubset(profiles) and report.get("verdict") != "FAIL")
            for pid in sorted(PROFILES):
                usage = {c["crate"]: c for c in profiles.get(pid, {}).get("crates", [])}
                for crate in OWNERS:
                    row = usage.get(crate, {})
                    count = row.get("non_test_loc", 0)
                    valid = valid and count > 0 and row.get("governing_budget_loc") == limits[crate]
                    if count > 0:
                        record(f"scope.{pid}.{crate}", limits[crate], count,
                               ms, extra={"report": digest(report)}, comparison="lt")
                    else:
                        record(f"scope.{pid}.{crate}", "required", "missing", ms)
        record("xtask." + name, {"exit": 0, "report": True},
               {"exit": result.returncode, "report": valid}, ms, execution, {"report": digest(report)})
    bridge_log = root / "bridge.ndjson"
    start = time.monotonic_ns()
    bridge = subprocess.run(["bash", "tests/e2e/bd-956-bridge-integration.sh", str(bridge_log)],
        cwd=ROOT, capture_output=True, env=dict(os.environ, XTASK_BIN=XTASK), timeout=240)
    valid = False
    if bridge_log.is_file():
        raw = bridge_log.read_bytes()
        tl.validate_log_bytes(raw, expected_bead="BD-956", expected_bin_digests={"xtask": bins["xtask"]},
                              log_path=str(bridge_log))
        rows = [json.loads(line) for line in raw.splitlines()]
        valid = (rows[-1]["verdict"] == "PASS" and any(r["step"] == "scope.bridge_crate_loc_budgets"
                 and r["verdict"] == "PASS" for r in rows))
    record("bridge.full", {"exit": 0, "validated": True}, {"exit": bridge.returncode, "validated": valid},
           (time.monotonic_ns() - start) / 1e6, extra={"script": fixtures, "bin:xtask": bins["xtask"]})
    path = os.environ["FPLINE_TESTLOG_OUT"]
    result = log.finish_and_write(path)
    evidence = Path(path).read_bytes()
    if any(private in evidence for private in (b"C001060", b"nonce_hex", b"canonical_record_hex", b"ff_prior_")):
        raise ValueError("private selector in evidence")
    tl.validate_log_bytes(evidence, expected_bead="BD-966", expected_bin_digests=log.required_bins,
                          log_path=path, fault_library=MANIFEST)
    print(tl.canonical_json(result))
    return 0 if result["verdict"] == "PASS" else 8


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
        print("BD-966 invalid evidence", type(exc).__name__)
        raise SystemExit(8)
