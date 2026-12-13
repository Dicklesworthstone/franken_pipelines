"""Exercise a real M0 backup after the primary and its process have gone offline."""

import contextlib
import json
import os
import sys
import tempfile
import time
from pathlib import Path

import keys_m0_matrix as km
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[3]
SCRIPT = Path(__file__).with_suffix(".sh")
FACT = {
    "fact_id": "ff_bd308_live_01", "company_id": "C001060", "form_kind": "Form6",
    "report_year": 2025, "schedule": "p700", "line_code": "11", "account": "400",
    "amount_unit": "bbl", "amount_mantissa": "207500000", "amount_scale": 0,
}
FORECAST = {
    "question_id": "Q-REPLAY", "respondent_id": FACT["company_id"], "target_start_unix_secs": 2_000_000_000,
    "filing_facts": [FACT["fact_id"]],
    "law_kind": "gaussian", "quantity": "page700_cos", "unit": "USD", "mean": "0", "std_dev": "1",
}
REGISTRIES = {"gates.toml", "verbs.toml", "refusals.toml", "replay_classes.toml"}


def registry_bytes_match(data_dir, pins):
    if set(pins) != REGISTRIES:
        return False
    for pin in pins.values():
        digest = pin["blake3"]
        if pin["epoch"] != 1 or len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest):
            return False
        path = data_dir / "ops" / f"registry-{digest}.toml"
        if not path.is_file() or tl.blake3_file(str(path)) != f"blake3:{digest}":
            return False
    return True


def forecast_cut(report, anchor):
    classes = report["classes"]
    return (report["anchor_id"] == anchor and report["projections_rebuilt_from_genesis"]
            and all(classes[c]["status"] == "met" for c in ("integrity", "decode"))
            and all(classes[c]["status"] == "not_met" for c in ("reproduce", "reexecute")))


@contextlib.contextmanager
def running(binary, cli, cli_digest, work, name, data):
    # Different sockets and credentials for each cold process.
    sock, op, owner, ci = [work / f"{name}.{suffix}" for suffix in ("sock", "op", "owner", "ci")]
    proc = km._start_daemon(binary, data, sock, op, owner, ci)
    try:
        yield km.Client(sock, cli, cli_digest), op
    finally:
        km._stop_daemon(proc)


def run(binary, cli, log):
    log.parent.mkdir(parents=True, exist_ok=True)
    with log.open("xb"):
        pass
    inputs = {
        "bin:fplined": tl.blake3_file(binary),
        "fixtures": tl.blake3_bytes(tl.canonical_json([FACT, FORECAST]).encode()),
        "driver": tl.blake3_file(__file__),
        "registry": tl.blake3_file(str(ROOT / "registries/replay_classes.toml")),
        "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
        "tzif": tl.blake3_file(str(ROOT / "crates/fpline-time/fixtures/iana-2026c/America_Chicago.tzif")),
    }
    if cli:
        inputs["bin:fpline"] = tl.blake3_file(cli)
    lock_digest = inputs["stack_lock"].split(":", 1)[1]
    lock = Path("ops") / f"franken-stack-{lock_digest}.lock"
    tzif_digest = inputs["tzif"].split(":", 1)[1]
    tzif = Path("ops") / f"timezone-{tzif_digest}.tzif"

    def policy_bytes_match(data_dir, manifest):
        archived = data_dir / lock
        zone = data_dir / tzif
        return (manifest["stack_lock_included"] is True and manifest["stack_lock_digest"] == lock_digest
                and manifest["tzif"] == {"zone": "America/Chicago", "release": "2026c", "blake3": tzif_digest}
                and zone.is_file() and not zone.is_symlink() and tl.blake3_file(str(zone)) == inputs["tzif"]
                and registry_bytes_match(data_dir, manifest["registries"]) and archived.is_file()
                and not archived.is_symlink() and tl.blake3_file(str(archived)) == inputs["stack_lock"])

    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    writer = tl.TestlogWriter("BD-308", str(ROOT), str(SCRIPT), "m0", inputs, label,
                              replay_argv=["env", f"FPLINED_BIN={binary}", f"FPLINE_BIN={cli}", "bash", str(SCRIPT)])

    def record(step, passed, elapsed, execution, reason, evidence):
        writer.emit(step=step, inputs=evidence, expected=km._exp_bool(True, "spec:BD-308"),
                    observed=km._tbool(passed), cmp_op="eq", verdict="PASS" if passed else "FAIL",
                    decision="accepted" if passed else "refused", reason=None if passed else reason,
                    refusal=None, fault=None, exec_rec=execution, elapsed_ms=elapsed)

    def request(step, host, verb, args, check, key=None, before=None):
        words = verb.split(".")
        for field, value in args.items():
            words.append("--" + field.replace("_", "-"))
            if value is not True:
                words.append(tl.canonical_json(value) if isinstance(value, list) else str(value))
        client, cred = host
        rc, env, raw, execution, elapsed = client.invoke(cred, words, verb, args, key, anchor_before=before)
        data = env.get("data") or {}
        passed = rc == 0 and env.get("event") == "result" and bool(check(data))
        code, title = km._refusal_pair(env)
        record(step, passed, elapsed, execution, f"{verb} failed its postcondition (exit {rc}, {code} {title})",
               {"envelope": tl.blake3_bytes(raw)})
        if not passed:
            raise RuntimeError(f"{step} failed")
        return env

    report = None
    scratch = (contextlib.nullcontext(tempfile.mkdtemp(prefix="erb_", dir="/tmp"))
               if os.environ.get("FPLINE_KEEP_TEST_TMP") == "1"
               else tempfile.TemporaryDirectory(prefix="erb_", dir="/tmp"))
    with scratch as directory:
        work = Path(directory)
        primary, backup, target = (work / name for name in ("primary", "backup", "target"))
        full, recovered = work / "full", work / "recovered"
        vault = Path("ops/forecast_vault.json")
        boot = (binary, cli, inputs.get("bin:fpline"), work)
        started = time.monotonic()
        try:
            with running(*boot, "source", primary) as source:
                filing = request("erb.ingest", source, "filing.ingest", FACT, lambda d: d.get("already_prepared") is not True,
                                 f"fpline1:{km.WORLD}:fil:C001060:ff_bd308_live_01:FY2025:g0")
                anchor = filing["anchor"]
                baseline = request("erb.source_replay", source, "replay.verify", {"anchor": anchor},
                                   lambda d: d["verified"] and d["authority_unchanged"] and d["batches_verified"] > 0)
                projection = baseline["data"]["projection_digest"]
                prepared = request("erb.prepare", source, "replay.bundle.prepare", {
                    "anchor": anchor, "class": "decode", "destination": str(backup),
                    "destination_domain": "backup-host-b",
                }, lambda d: d["anchor_id"] == anchor and d["requested_class"] == "decode"
                   and d["backup_verified"] is True and d["backup_complete"] is False
                   and d["backup_placement"] == "same_device" and d["forecast_recovery"] == "not_required",
                   f"fpline1:{km.WORLD}:erb:m0:cut1:FY2025:g0", anchor)["data"]
                pin, erb_id = prepared["bundle_digest"], prepared["erb_id"]
                registries = prepared["registries"]
                relative = Path("erb") / f"{erb_id}.erb"
                frame = (primary / relative).read_bytes()
                archive = Path("ops") / f"{anchor}.json"
                sealed = (primary / archive).read_bytes()
                copied = ((backup / relative).read_bytes() == frame and (backup / archive).read_bytes() == sealed
                          and policy_bytes_match(primary, prepared) and policy_bytes_match(backup, prepared)
                          and not (backup / "projection").exists())
                record("erb.backup.copy", copied, (time.monotonic() - started) * 1000, None,
                       "Backup differs from the sealed source", {"frame": tl.blake3_bytes(frame), "anchor": tl.blake3_bytes(sealed)})
                if not copied:
                    raise RuntimeError("backup copy failed")

                # Advance the authority without changing the filing rows. Compare
                # private openings in memory only. The log retains envelope digests.
                registered = request("forecast.register", source, "forecast.register", FORECAST,
                                     lambda d: not d["already_prepared"] and len(d["commitment_digest"]) == 64
                                     and d["input_anchor"] == anchor,
                                     f"fpline1:{km.WORLD}:fc:m0:forecast:NT:g0", anchor)
                latest, commit = registered["anchor"], registered["data"]
                # Startup publishes a fresh anchor, so compare the same sealed cut.
                lookup = {"registration_id": commit["registration_id"], "as_of": latest}
                shown = request("forecast.source", source, "forecast.show", lookup,
                                lambda d: latest != anchor and d["commitment_digest"] == commit["commitment_digest"]
                                and d["commit_seq"] == commit["cell_fcst_seq"] and d["question_id"] == FORECAST["question_id"]
                                and d["registration"]["source_digests"] == [filing["data"]["cas_blake3"]]
                                and len(d["opening"]["nonce_hex"]) == 64)["data"]
                cut = {"anchor": latest, "class": "decode", "destination_domain": "backup-host-b"}
                request("forecast.omitted", source, "replay.bundle.prepare", {**cut, "destination": str(work / "omitted")},
                        lambda d: d["forecast_recovery"] == "missing_vault" and d["backup_verified"] is False
                        and d["backup_complete"] is False and d["backup_report"]["projections_rebuilt_from_genesis"]
                        and not (work / "omitted" / vault).exists(),
                        f"fpline1:{km.WORLD}:erb:m0:omitted:FY2025:g0", latest)
                sealed_vault = tl.blake3_file(str(primary / vault))
                forecast_copy = request("forecast.prepare", source, "replay.bundle.prepare", {
                    **cut, "destination": str(full), "include_blinding_vault": True,
                }, lambda d: d["forecast_recovery"] == "verified" and d["backup_verified"] is True
                   and d["backup_complete"] is False and d["backup_placement"] == "same_device"
                   and d["registries"] == registries and policy_bytes_match(full, d)
                   and forecast_cut(d["backup_report"], latest) and (full / archive).read_bytes() == sealed
                   and tl.blake3_file(str(full / vault)) == sealed_vault,
                   f"fpline1:{km.WORLD}:erb:m0:cut2:FY2025:g0", latest)["data"]
            primary.rename(work / "offline")
            with running(*boot, "admin", work / "admin") as admin:
                request("erb.backup.show", admin, "replay.bundle.show", {
                    "erb_id": erb_id, "destination": str(backup), "expected_digest": pin.upper(),
                }, lambda d: d["bundle_digest"] == pin and d["anchor_id"] == anchor
                   and d["registries"] == registries and policy_bytes_match(backup, d)
                   and not primary.exists())
                verify = {"digest": pin, "destination": str(backup), "verify_rebuild": True}
                verified = request("erb.backup.verify_dest", admin, "replay.bundle.verify", verify,
                                   lambda d: d["report"]["erb_id"] == erb_id and d["report"]["projections_rebuilt_from_genesis"])
                request("restore.step1_digest", admin, "replay.bundle.verify", {**verify, "erb_id": erb_id, "digest": pin.upper()},
                        lambda d: len(pin) == 64 and erb_id == "erb_" + pin[:16]
                        and d["report"] == verified["data"]["report"] and not target.exists())
                stale = backup / "projection" / "stale.db"
                stale.parent.mkdir()
                stale.write_bytes(b"must not be installed")
                restored = request("restore.step2_install", admin, "replay.restore.run", {
                    "digest": pin, "expected_digest": pin.upper(), "source_dir": str(backup), "target": str(target),
                    "destination_domain": "recovery-host-c",
                }, lambda d: not d["already_prepared"] and d["report"]["anchor_id"] == anchor
                   and (target / archive).read_bytes() == sealed and (target / relative).read_bytes() == frame,
                   f"fpline1:{km.WORLD}:erb:m0:restore1:FY2025:g0")
                report = restored["data"]["report"]
                verify_full = {"digest": forecast_copy["bundle_digest"], "destination": str(full), "verify_rebuild": True}
                # Embedded policy files cannot replace missing backup bytes.
                registry = full / "ops" / f"registry-{registries['verbs.toml']['blake3']}.toml"
                for step, archived, receipt_id in [
                    ("registry.missing", registry, "registry:verbs.toml"),
                    ("stack_lock.missing", full / lock, "ops:franken-stack.lock"),
                    ("tzif.missing", full / tzif, "tzif:America/Chicago:2026c"),
                ]:
                    held = archived.rename(work / f"retained-{archived.name}")
                    try:
                        request(step, admin, "replay.bundle.verify", verify_full,
                                lambda d, path=archived, name=receipt_id:
                                not path.exists() and d["forecast_recovery"] == "verified"
                                and all(d["report"]["classes"][c] == {
                                    "status": "partial", "missing": [f"missing_receipt:{name}"],
                                } for c in ("integrity", "decode")))
                    finally:
                        if not archived.exists():
                            held.rename(archived)
                request("forecast.verify_dest", admin, "replay.bundle.verify", verify_full,
                        lambda d: d["forecast_recovery"] == "verified" and d["report"] == forecast_copy["backup_report"])
                request("forecast.install", admin, "replay.restore.run", {
                    "digest": forecast_copy["bundle_digest"], "source_dir": str(full), "target": str(recovered),
                    "destination_domain": "recovery-host-c",
                }, lambda d: not d["already_prepared"] and forecast_cut(d["report"], latest)
                   and (recovered / archive).read_bytes() == sealed and tl.blake3_file(str(recovered / vault)) == sealed_vault,
                   f"fpline1:{km.WORLD}:erb:m0:restore2:FY2025:g0")
            backup.rename(work / "offline-backup")
            full.rename(work / "offline-full")
            (work / "omitted").rename(work / "offline-omitted")
            with running(*boot, "restored", target) as cold:
                request("restore.step3_rebuild", cold, "replay.verify",
                        {"anchor": anchor, "expected_projection_digest": projection},
                        lambda d: d["verified"] and d["authority_unchanged"] and d["projection_digest"] == projection
                        and d["batches_verified"] == baseline["data"]["batches_verified"]
                        and report["projections_rebuilt_from_genesis"] and report["copied_projections_ignored"] == 1
                        and not (target / "projection/stale.db").exists())
                request("restore.step4_verify", cold, "replay.bundle.show", {"digest": pin},
                        lambda d: d["bundle_digest"] == pin and d["anchor_id"] == anchor
                        and d["registries"] == registries and policy_bytes_match(target, d)
                        and not primary.exists() and not backup.exists())
                classes = report["classes"]
                missing = "forecast_blinding_vault(OPEN-SUB-14)"
                honest = (classes == verified["data"]["report"]["classes"]
                          and all(classes[c] == {"status": "partial", "missing": [missing]} for c in ("integrity", "decode"))
                          and all(classes[c]["status"] == "not_met" for c in ("reproduce", "reexecute")))
                record("restore.step5_report", honest, (time.monotonic() - started) * 1000, None,
                       "Unexpected recovery classes or missing evidence", {"report": tl.blake3_bytes(tl.canonical_json(report).encode())})
            with running(*boot, "forecast", recovered) as cold:
                request("registry.reopen", cold, "replay.bundle.show", {"digest": forecast_copy["bundle_digest"]},
                        lambda d: d["registries"] == registries and policy_bytes_match(recovered, d)
                        and not primary.exists() and not full.exists())
                request("forecast.reopen", cold, "forecast.show", lookup,
                        lambda d: not primary.exists() and not full.exists()
                        and all(d[field] == shown[field] for field in (
                            "registration_id", "commitment_digest", "registration", "opening", "commit_seq", "cut_anchor_digest")))
        except Exception as exc:
            if not writer.step_fail:
                record("erb.harness", False, (time.monotonic() - started) * 1000, None,
                       str(exc).encode("ascii", "replace")[:480].decode() or type(exc).__name__, {})
    receipt = writer.finish_and_write(str(log))
    print(json.dumps({"log": str(log), "log_digest": receipt["log_digest"], "verdict": receipt["verdict"],
                      "transport": "fpline-cli" if cli else "unix-socket", "report": report}, sort_keys=True))
    return 0 if receipt["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(run(sys.argv[1], sys.argv[2], Path(sys.argv[3])))
