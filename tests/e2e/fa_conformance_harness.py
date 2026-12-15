"""BD-196. Keep observed CLI checks separate from FA admission and trigger eligibility."""
from pathlib import Path
from copy import deepcopy
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import time

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
SAT = ROOT / "satellites/fpline-fa-conformance"
sys.path.insert(0, str(SAT))
import monthly as m
import basis
import page700
import recovery
from fa_process import (
    ChartRefused, Executable, FeedSlot, Refusal, encode, require, save, unique, verify_signed_input,
)

GATE = "INT-FA-PL-001"
ROWS = [f"FA-ACC-{i:02}" for i in range(1, 14)] + [f"FA-ACC-PL-{i}" for i in range(14, 20)]
ERRORS = (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError)


def probe(observed, expected):
    if any(value is not None and value != expected.get(k) for k, value in observed.items()):
        return "pin_mismatch"
    if not observed or any(observed.get(k) is None for k in expected):
        return "fa_unreachable"
    return None


def scale_trigger(post_ns):
    # The caller must supply a complete eligible release-build sample.
    if len(post_ns) != 10_000 or any(type(n) is not int or n < 0 for n in post_ns):
        return None
    return sorted(post_ns)[9899] > 2_000_000_000


def fit_trigger(accepted):
    return {True: None, False: "management_chart_with_mapped_ferc_account"}.get(accepted)


def admission(states):
    if any(states.get(r, {}).get("verdict") == "FAIL" for r in ROWS):
        return "FAIL"
    if all(states.get(r, {}).get("verdict") == "PASS" for r in ROWS):
        return "PASS"
    return "NOT-RUN"


def recovery_coverage(root, result, fa, daemon):
    """Reopen both slots after daemon shutdown and the final report."""
    require(result["mode"] == "outbox-differential" and result["differential_episodes"] == 1,
            "signed recovery episode required")
    first = result["first"]
    cases = first["recovery"]
    require(len(first["entries"]) == len(set(first["entries"])) == result["entries"] == 4
            and first["offline"]["checks"] > 0 and len(cases) == 2
            and cases[0]["recorded_at"] < cases[1]["recorded_at"] <= first["certificate"]["known_at"]
            and all(cases[0][k] != cases[1][k] for k in
                    ("trace", "plan_digest", "entry_digest", "certificate_digest")),
            "missing or duplicated interrupted posting")
    directory = root / "episode-00/regulatory"
    for i, case in enumerate(cases):
        expected = (["writer_finished", "client_reply_lost", "scope_conflict", "duplicate_fenced"]
                    if i == 0 else ["indeterminate", "scope_conflict", "duplicate_fenced", "writer_finished"])
        require(case["runtime"] == "LabRuntime" and case["seed"] == str(42+i)
                and len(set(case["oracles"])) == 12 and case["entry"] == first["entries"][i]
                and case["observations"] == expected + ["reconciled"],
                "incomplete recovery scenario")
        raw = (directory / (case["entry"] + ".pending")).read_bytes()
        require(tl.blake3_hex(raw) == case["pending_blake3"], "changed dispatch")
        intent = json.loads(raw, object_pairs_hook=unique)
        require("signed_input" in intent and intent["fad_pin"] == daemon.pin and intent["book"] == first["book"]
                and intent["entry"] == case["entry"]
                and m.entry(first["book"], intent["key"]) == case["entry"], "wrong posting key")
        receipt, created = FeedSlot(fa, directory, intent).recover("operator")
        require(not created and receipt["vid"] == case["entry"]
                and all(receipt[k] == case[k] for k in
                        ("plan_digest", "certificate_digest", "entry_digest", "recorded_at")),
                "recovery changed after daemon shutdown")
    return cases


def reason_coverage(result):
    require(result["mode"] == "outbox-differential" and result["differential_episodes"] == 1,
            "signed March episode required")
    report = result["first"]["basis"]
    require(report["tax_history"]["parent_change_refused"] == "FA-REF-194"
            and report["native_reason"] == basis.NATIVE and report["parent"]["offline"],
            "missing parent verification or tax isolation")
    seen = set()
    for name, expected in (("loss", basis.LOSS), ("presentation", basis.PRESENTATION)):
        layer = report[name]
        reasons = [row["reason"] for row in layer["rules"].values()]
        require(layer["offline"] and layer["portable_source_digest"]
                and sorted(reasons) == sorted(expected) and seen.isdisjoint(reasons),
                "incomplete or misplaced GAAP reason")
        seen.update(reasons)
    require(seen == set(m.REASONS) and len(seen) == report["pipeline_reasons"] == 5,
            "GAAP reason coverage differs from section 25.3")
    return len(seen)


def reject_basis_changes(directory, report):
    """Mutate actual FA responses. Never accept a test that rejects even the original."""
    loss = report["loss"]
    original = json.loads((directory / "loss/reconciliation.json").read_bytes(), object_pairs_hook=unique)
    entries = [dict(rule=oid, entry=row["entry"], changes=row["deltas"])
               for oid, row in loss["rules"].items()]

    def check(candidate):
        return basis.check_bridge(candidate, report["parent"], loss["book"], loss["known_at"], entries)

    require(check(original) == loss["net"], "saved bridge did not replay")
    for fault in ("missing", "duplicate", "swap", "cent", "other_layer", "stale", "bytes"):
        altered = deepcopy(original)
        by_code = {row["code"]: row for row in altered["rows"]}
        row = by_code["107"]
        if fault == "missing":
            row["explanations"].clear()
        elif fault == "duplicate":
            row["explanations"] *= 2
        elif fault == "swap":
            # Both adjustments have STAT-RECLASS. Swapping their documents
            # leaves every dollar amount and native classification unchanged.
            exp = row["explanations"][0]
            exp["rule_version_oid"] = by_code["182.3"]["explanations"][0]["rule_version_oid"]
        elif fault == "cent":
            row["layered_net"] = m.usd(m.cents(row["layered_net"]) + 1)
        elif fault == "other_layer":
            altered["layered_book_id"] = report["presentation"]["book"]
        elif fault == "stale":
            altered["parent_known_at"] -= 1
        else:
            altered["bytes"] = "00" + altered["bytes"][2:]
        try:
            check(altered)
        except Refusal:
            continue
        raise Refusal(f"accepted altered GAAP bridge ({fault})")


def scale_run(book, daemon, emit):
    """Explicit release lane only. Include the actual FA process and its reply in p99."""
    samples = []
    path = save(book.directory / "evidence.json", dict(kind="synthetic scale", cents=1))
    doc, _ = m.upload(book, path, "application/json")
    with daemon.writer(book):
        for i in range(1, 100_001):
            key = f"scale-{i}"
            intent = dict(idempotency_key=key, effective_date=m.DATE,
                          legs=[m.leg("debit", "403", 1), m.leg("credit", "108", 1)])
            file = save(book.directory / f"{key}.json", intent)
            start = time.monotonic_ns()
            result = book.binary.run(["post", "--intent", file, "--evidence", doc["oid"],
                                      "--book", book.path, "--json"], book.directory)
            samples.append(time.monotonic_ns() - start)
            record = json.loads(result.stdout, object_pairs_hook=unique)
            require(result.returncode == 0 and record["event"] == "posted"
                    and record["book"] == book.id and record["authority"]["principal"] == "operator"
                    and record["data"]["vid"] == m.entry(book.id, key), f"failed scale post {i}")
            if i in (1_000, 10_000, 100_000):
                p99 = sorted(samples)[i * 99 // 100 - 1]
                save(book.directory / f"post-{i}.json", dict(count=i, p99_ns=p99, post_ns=samples))
                emit(f"scale.n{i}", "PASS", measurement=(i, p99))
                if i == 10_000:
                    breached = scale_trigger(samples)
                    require(breached is not None, "incomplete scale measurement")
                    verdict = "FAIL" if breached else "PASS"
                    reason = "cap_certified_episodes_at_2500" if breached else None
                    emit("KILL-FA-SCALE", verdict, reason)
    m.certified(book, {"403": [100_000, 0], "108": [0, 100_000]})
    emit(ROWS[8], "FAIL" if p99 > 2_000_000_000 else "PASS",
         "p99_above_2s" if p99 > 2_000_000_000 else None)
    emit(ROWS[17], verdict, reason)


def binary(name):
    var = "FPLINE_" + name.replace("-", "_").upper()
    path = Path(os.environ.get(var) or shutil.which(name) or "/nonexistent")
    digest = tl.blake3_file(str(path))[7:] if path.is_file() and os.access(path, os.X_OK) else None
    return path, digest, os.environ.get(var + "_BLAKE3")


def retain_batch(book, i):
    rows = [m.leg("debit", "403", i), m.leg("credit", "108", i)]
    for n, row in enumerate(rows):
        row["source_digest"] = tl.blake3_hex(encode([i, n, row]))
    key = f"batch-{i}"
    file = save(book.directory / f"{i}.json",
                dict(feed="fpline", effective_date=m.DATE, batch_key=key, rows=rows))
    retained = book.directory / f"{i}.bin"
    detail = book.one("subledger", "detail", "--input", file, "--out", retained,
                      event="external_subledger_detail")
    doc, _ = m.upload(book, retained, "application/vnd.franken.subledger-detail.v1")
    require(doc["oid"] == detail["document_oid"], "different source")
    return dict(document="D:" + doc["oid"], date=m.DATE, key=key)


def exercise_batch(book, done):
    members = [retain_batch(book, i) for i in (100, 200, 300)]
    path = save(book.directory / "batch.json", members[:2])
    changed = save(book.directory / "changed.json", members[1:])
    args = ["subledger", "feed", "--key", "post-two", "--input"]
    book.one(*args, path, "--dry-run", event="batch_plan")
    posted = book.one(*args, path, event="batch_posted")
    require(posted["already_recorded"] is False and len(posted["members"]) == 2,
            "wrong atomic member count")
    for member, request in zip(posted["members"], members):
        verified = book.one("subledger", "verify-feed", member["vid"],
                            event="external_subledger_reconciled")
        require(verified["batch_key"] == request["key"] and verified["reconciled"] is True
                and verified["recorded_at"] == posted["recorded_at"], "partial or substituted member")
    done(13)
    second = book.one(*args, path, event="batch_posted")
    require(second["already_recorded"] is True and second["recorded_at"] == posted["recorded_at"]
            and [(v["vid"], v["entry_digest"]) for v in second["members"]] ==
                [(v["vid"], v["entry_digest"]) for v in posted["members"]], "reposted batch")
    done(2)
    error = book.one(*args, changed, expected_exit=6, event="error")
    require(error["exit"] == 6 and error["refusal_id"], "missing conflict refusal")
    m.certified(book, {"403": [300, 0], "108": [0, 300]})
    done(3)


def exercise_daemon(book, daemon, done):
    with daemon.writer(book):
        other = daemon.run(["serve", "--book", book.path, "--json"], book.directory)
        require(other.returncode == 6 and json.loads(other.stdout)["data"]["refusal_id"]
                == "FA-REF-018", "second writer did not return FA-REF-018")
        done(11)
        exercise_batch(book, done)


def closed_original(book):
    source = save(book.directory / "closed-source.json", dict(kind="late charge", cents=1))
    doc, _ = m.upload(book, source, "application/json")
    book.one("period", "close", m.PERIOD, "--reason", "Scheduled", "--yes")
    file = save(book.directory / "late.json", dict(
        effective_date=m.DATE, idempotency_key="late-charge",
        legs=[m.leg("debit", "403", 1), m.leg("credit", "108", 1)]))
    error = book.one("post", "--intent", file, "--evidence", doc["oid"],
                     expected_exit=7, event="error")
    require(error["refusal_id"] == "FA-REF-010", "expected closed period refusal")


def refusal_checks(comp, root, book_id):
    key = secrets.token_hex(32).encode()
    packet = m.compiler_call(comp, "month", book_id, "0", secret=key)
    doc = packet["outbox"][0]
    file = save(root / "valid.outbox", doc)
    doc["body"]["preparer"] += "X"
    changed = save(root / "altered.outbox", doc)
    for principal, source, secret in (("operator", changed, key),
                                      ("operator", file, secrets.token_hex(32).encode()),
                                      ("someone-else", file, key)):
        result = comp.run(["compile", book_id, "RC", principal, source], root, secret)
        require(result.returncode == 1 and not result.stdout, "accepted invalid outbox")
    for value in ("1.00 MMBtu", "1.00 CAD", "0.001 USD", "-0.01 USD"):
        try:
            m.cents(value)
        except Refusal:
            continue
        raise Refusal("physical or malformed money accepted")


def retained_input_checks(directory, requests):
    for request in requests:
        anchor = dict(signed_input=request["signed_input"], source=request["source"],
                      key=request["detail"]["batch_key"])
        verify_signed_input(directory, anchor)
        other = dict(anchor["signed_input"], index=(anchor["signed_input"]["index"] + 1) % len(requests))
        for change in (dict(signed_input=other), dict(key="different-key"), dict(source="0"*64)):
            try:
                verify_signed_input(directory, {**anchor, **change})
            except Refusal:
                continue
            raise Refusal("accepted another signed posting as recovery input")


def main():
    log_var = os.environ.get("FPLINE_TESTLOG_OUT")
    base = os.environ.get("BIG_SCRATCH") or (str(Path(log_var).resolve().parent) if log_var else None)
    work = Path(tempfile.mkdtemp(prefix="fpl-fa-", dir=base))
    log_path = log_var or str(work / "bd196.ndjson")
    tools = {name: binary(name) for name in ("fa", "fad", "fa-verify")}
    revision = os.environ.get("FPLINE_FA_REV", "")
    compiler = Path(os.environ.get("FPLINE_FA_COMPILER") or "/nonexistent")
    expected = {k: t[2] for k, t in tools.items()}
    observed = {k: t[1] for k, t in tools.items()}
    pins = {"registry": tl.blake3_file(str(ROOT / "registries/gates.toml")),
            "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
            "fixtures": tl.blake3_file(str(SAT / "monthly.py")),
            "recovery": tl.blake3_file(str(SAT / "recovery.py")),
            "basis": tl.blake3_file(str(SAT / "basis.py")),
            "page700": tl.blake3_file(str(SAT / "page700.py")),
            "filing_fixture": tl.blake3_file(str(page700.SOURCE)),
            "ferc_concepts": tl.blake3_file(str(page700.MAP)),
            "service": tl.blake3_file(str(ROOT / "crates/fpline-service/fa_process.py")),
            "satellite_lock": tl.blake3_file(str(SAT / "Cargo.lock")),
            "fa_expected": tl.blake3_bytes(encode([revision, expected])),
            "fa_observed": tl.blake3_bytes(encode(observed))}
    for part in ("201", "352"):
        pins["chart_" + part] = tl.blake3_file(str(ROOT / f"registries/charts/ferc_part_{part}.toml"))
    for name, digest in observed.items():
        if digest:
            pins["bin:" + name] = "blake3:" + digest
    if compiler.is_file():
        pins["bin:compiler"] = tl.blake3_file(str(compiler))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter("BD-196", str(ROOT), __file__, "satellite", pins, label,
                           replay_argv=["bash", "tests/e2e/fa_conformance_harness.sh"])
    states = {}
    last = time.monotonic_ns()

    def emit(step, state, reason=None, measurement=None, *, reason_count=None, case=None):
        nonlocal last
        t = time.monotonic_ns()
        value = {"t": "bool", "v": state == "PASS"}
        target = {"t": "bool", "v": True, "src": "spec:BD-196"}
        if reason_count is not None:
            target = {"t": "int", "v": "5", "src": "spec:BD-196"}
            value = tl.capture_typed_value(reason_count)
        if state == "NOT-RUN":
            value = {"t": "not_run", "reason": reason}
        if measurement:
            count, p99 = measurement
            value = {"t": "map", "v": {"posts": {"t": "int", "v": str(count)},
                                      "p99_ns": {"t": "int", "v": str(p99)}}}
        inputs, seed, fault = pins, None, None
        if case:
            inputs = dict(pins, lab_trace="blake3:" + case["trace"],
                          pending="blake3:" + case["pending_blake3"])
            seed = {"kind": "lab", "value": case["seed"]}
            fault = {"class": "lost_reply" if case["seed"] == "42" else "late_commit",
                     "library": pins["recovery"], "trial": 0, "control": ROWS[18]}
        log.emit(step=step.lower().replace("-", "_"),
                 gate=step if step in ROWS or step.startswith(("KILL-", "GATE-")) else GATE,
                 inputs=inputs, expected=None if measurement else target,
                 observed=value, cmp_op="none" if measurement else "eq", verdict=state,
                 decision="caught" if case else "none", reason=reason,
                 refusal=None, fault=fault, seed=seed, exec_rec=None, elapsed_ms=(t-last)/1e6)
        last = t
        states[step] = dict(verdict=state, reason=reason)

    def done(i):
        emit(ROWS[i-1], "PASS")

    reason = probe(observed, expected)
    if not reason and not re.fullmatch(r"[0-9a-f]{40}", revision):
        reason = "missing_source_revision"
    if not reason and "bin:compiler" not in pins:
        reason = "compiler_unreachable"
    emit("probe", "NOT-RUN" if reason else "PASS", reason)
    failed = False
    comp = None
    if "bin:compiler" in pins:
        phase = "outbox.preflight"
        try:
            comp = Executable(work, compiler, "compiler", pins["bin:compiler"][7:], tl.blake3_file)
            # This comparison is useful even on a worker with no native FA binaries.
            # It makes no accounting admission claim.
            book_id = "83c2ec14dcbb7a23bf9bc34093cd1b51"
            refusal_checks(comp, work, book_id)
            for part in ("201", "352"):
                m.chart(part, comp)
            for sample in range(50):
                directory = work / f"preflight-{sample:02}"
                directory.mkdir(mode=0o700)
                requests, _ = m.scenario(directory, book_id, comp, sample)
                retained_input_checks(directory, requests)
            emit("outbox.preflight", "PASS")
            phase = "recovery.preflight"
            runs = [recovery.schedule(comp, seed) for seed in (42, 43)]
            require(runs[0]["trace"] != runs[1]["trace"], "identical recovery traces")
            pins["recovery_schedules"] = tl.blake3_bytes(encode(runs))
            emit("recovery.preflight", "PASS")
            phase = "page700.preflight"
            for year in range(2021, 2026):
                directory = work / f"preflight-{year}"
                directory.mkdir(mode=0o700)
                _, requests, *_ = page700.preflight(directory, book_id, comp, year)
                retained_input_checks(directory, requests)
            emit("page700.preflight", "PASS")
        except ERRORS as exc:
            emit(phase, "FAIL", (str(exc) or type(exc).__name__)[:120])
            if phase == "outbox.preflight":
                emit("recovery.preflight", "NOT-RUN", "prerequisite_failed")
            if phase != "page700.preflight":
                emit("page700.preflight", "NOT-RUN", "prerequisite_failed")
            failed = True
    else:
        emit("outbox.preflight", "NOT-RUN", "compiler_unreachable")
        emit("recovery.preflight", "NOT-RUN", "compiler_unreachable")
        emit("page700.preflight", "NOT-RUN", "compiler_unreachable")
    if not reason and not failed:
        phase = "snapshot"
        try:
            binaries = {name: Executable(work, p, name, pin, tl.blake3_file)
                        for name, (p, _, pin) in tools.items()}
            fa = binaries["fa"]
            phase = "charts"
            try:
                book = m.prepare(fa, work / "batch", m.chart("201", comp))
            except ChartRefused as exc:
                emit("KILL-FA-FIT", "FAIL", fit_trigger(False))
                emit(ROWS[13], "FAIL", str(exc))
                raise
            emit("KILL-FA-FIT", "PASS")
            m.prepare(fa, work / "chart352", m.chart("352", comp), period=False)
            done(14)
            phase = "recovery"
            dest = work / "recovery"
            dest.mkdir(mode=0o700)
            recovered = m.run_months(dest, fa, comp, 1, binaries["fa-verify"],
                                     recovery=True, daemon=binaries["fad"])
            save(dest / "result.json", recovered)
            pins["recovery_outbox"] = tl.blake3_file(str(dest / "episode-00/regulatory/packet.json"))
            pins["recovery_result"] = tl.blake3_bytes(encode(recovered))
            for case in recovery_coverage(dest, recovered, fa, binaries["fad"]):
                emit("recovery." + case["seed"], "PASS", case=case)
            done(19)
            # Keep the two sensitivity layers outside the 50 unchanged,
            # four-entry differential episodes and their scale denominators.
            phase = "basis"
            basis_root = work / "basis"
            basis_root.mkdir(mode=0o700)
            comparison = m.run_months(basis_root, fa, comp, 1, binaries["fa-verify"],
                                      basis_inputs=basis.DEFAULTS)
            pins["basis_result"] = tl.blake3_bytes(encode(comparison))
            save(basis_root / "result.json", comparison)
            reject_basis_changes(basis_root / "episode-00", comparison["first"]["basis"])
            emit(ROWS[14], "PASS", reason_count=reason_coverage(comparison))
            phase = "page700"
            reports = [page700.run_year(work, fa, comp, binaries["fa-verify"], year, late_cost=1)
                       for year in range(2021, 2026)]
            require(all(r["mode"] == "stamp-outbox" for r in reports)
                    and len({r["workpaper_blake3"] for r in reports}) == 5, "incomplete Page 700 years")
            pins["issued_workpapers"] = tl.blake3_bytes(encode(reports))
            done(16)
            phase = "writer"
            exercise_daemon(book, binaries["fad"], done)
            closed_original(book)
            emit("period.closed_original", "PASS")
            phase = "monthly"
            result = m.run_months(work, fa, comp, 50, binaries["fa-verify"], check_tamper=True)
            require(result["differential_episodes"] == 50 and result["entries"] == 200,
                    "incomplete differential")
            save(work / "result.json", result)
            pins["outboxes"] = tl.blake3_bytes(encode([
                tl.blake3_file(str(work / f"episode-{i:02}/regulatory/packet.json")) for i in range(50)]))
            done(7)
            done(8)
            done(17)
            if os.environ.get("FPLINE_FA_SCALE_RELEASE_BLAKE3") == fa.pin:
                phase = "scale"
                scale_run(m.prepare(fa, work / "scale", m.chart("201", comp)), binaries["fad"], emit)
        except ERRORS as exc:
            emit({"basis": ROWS[14], "recovery": ROWS[18]}.get(phase, "failure." + phase),
                 "FAIL", (str(exc) or type(exc).__name__)[:120])
            failed = True
    missing = {1: "full_exit_dictionary_required", 4: "row_and_byte_limits_required",
               5: "generated_trunk_control_required", 6: "approved_adjustment_required",
               9: "release_100000_required", 10: "physical_units_deferred_F1",
               12: "lab_runtime_1000_seeds_required",
               18: "release_1000_10000_100000_required"}
    for i, row in enumerate(ROWS, 1):
        if row not in states:
            emit(row, "NOT-RUN", reason or missing.get(i, "prerequisite_failed"))
    state = "FAIL" if failed else admission(states)
    for name in (GATE, "GATE-FA-01"):
        emit(name, state, None if state == "PASS" else
             ("row_failure" if state == "FAIL" else reason or "incomplete_matrix"))
    if "KILL-FA-FIT" not in states:
        emit("KILL-FA-FIT", "NOT-RUN", reason or "no_eligible_chart_result")
    if "KILL-FA-SCALE" not in states:
        emit("KILL-FA-SCALE", "NOT-RUN", reason or "no_eligible_release_sample")
    report = log.finish_and_write(log_path)
    save(work / "admission.json", dict(fa_revision=revision, expected=expected, observed=observed,
         log_digest=report["log_digest"], rows=states, admitted=state == "PASS",
         skipped=[k for k, v in states.items() if v["verdict"] == "NOT-RUN"]))
    print(json.dumps({k: str(v) for k, v in report.items()} | {"work": str(work)}))
    return int(report["verdict"] == "FAIL")


if __name__ == "__main__":
    sys.exit(main())
