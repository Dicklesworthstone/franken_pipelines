"""BD-124 independent checks of synthetic governed replies, never a gate verdict."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]


def hard_false(data):
    names = re.findall(r'^name = "([^"]+)"', (ROOT / "registries/flags.toml").read_text(), re.M)
    flags = data["flags"]
    return len(names) == 10 and set(flags) == set(names) and all(v is False for v in flags.values())


def check_coverage(frame, mechanism):
    coverage = frame["coverage"]
    def share(count):
        return {"numerator": count, "denominator": 1}
    in_kind = mechanism != "unknown"
    expected = {
        "distinct_filers": 1,
        "tariff_manifest": "verified_review",
        "reported_lauf": share(1),
        "any_negative_lauf": share(1),
        "captured": share(int(in_kind)),
        "classified": share(int(in_kind)),
        "classified_by_mechanism": {k: share(int(k == mechanism)) for k in ("fixed_retention", "tracker", "mixed")},
        "non_in_kind_clause": share(int(not in_kind)),
        "unknown": {} if in_kind else {"non_in_kind_clause": share(1)},
    }
    observed = {k: coverage[k] for k in expected}
    # JSON booleans compare equal to Python integers.
    return json.dumps(expected, sort_keys=True) == json.dumps(observed, sort_keys=True)


def amended_checks(frame):
    data, review, row = frame["data"], frame["review"], frame["row"]
    year = review["filer_year"]
    parts = data["segments"]
    yield "amendment.denominator", check_coverage(frame, "mixed")
    yield "amendment.coverage", (
        year["cid"] == "C001060" and year["year"] == 2025 and year["disposition"] == "captured"
        and data["review_sha256"] == review["review_sha256"]
        and data["term"] == "fuel.C001060.2025" and data["fuel_scope"] == "synthetic_replay"
        and data["disposition"] == "segmented" and len(parts) == len(year["clauses"]) == 2
        and data["cat_id"] is data["capture"] is None and hard_false(data))
    yield "amendment.ledger", (
        data == frame["entitlement"] and row["tariff_basis"] == {
            "state": "by_period", "cat_ids": [part["cat_id"] for part in parts]}
        and data["annual_allocation"] == "period_benefits_required"
        and not {"owner", "holder", "owner_share", "owner_principal_share"} & data.keys()
        and row["retained"] is row["rate_ref"] is row["determinant"] is row["true_up_posted"] is None
        and row["annual"]["filed_difference"] == {"numerator": "2", "denominator": "1"})
    yield "amendment.restart", frame["replay"] == data
    yield "amendment.revoked", frame["revoked"].startswith("FilingIncomplete: IndependentReceiptRequired: ")
    left, right = (p["capture"] for p in parts)
    yield "amendment.cut", (
        left["legal_fact"] != right["legal_fact"]
        and all(left[k] == right[k] for k in (
            "interpretation_sha256", "source_sha256", "instrument", "selection", "anchor", "world", "legal_sequence")))
    dates = ["2025-01-01", "2025-07-01", "2026-01-01"]
    seconds = [int(datetime.datetime.fromisoformat(day).replace(tzinfo=datetime.timezone.utc).timestamp())
               for day in dates]
    for i, (version, rule, share, holding, clause) in enumerate([
            ("5.2.0", "fixed_retention", 1, "until_next_rate_case",
             "FT-1 retains fixed fuel of one percent of receipts until the next rate case."),
            ("5.3.0", "tracker_with_true_up", 0, "until_authorized_settlement",
             "FT-1 compressor fuel is recovered in kind with full true-up at settlement.")]):
        item = year["clauses"][i]
        body = parts[i]["capture"]
        encoded = json.dumps(body, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
        yield "amendment." + rule, (
            item["version"] == version and body["version"] == "v" + version
            and body["term"] == data["term"] and body["source_sha256"] == item["raw_sha256"]
            and body["span_sha256"] == item["span_sha256"] == hashlib.sha256(clause.encode()).hexdigest()
            and body["clause"] == "synthetic/FT-1/4001/" + version
            and [item["from"], item["until"]] == dates[i:i+2]
            and [body["from_unix_secs"], body["until_unix_secs"]] == seconds[i:i+2]
            and parts[i]["cat_id"] == "cat_" + tl.blake3_hex(encoded)
            and body["class"] == rule and body["holding_period"] == holding
            and type(body["owner_principal_share"]) is int and body["owner_principal_share"] == share
            and hard_false(body) and clause not in json.dumps(frame))


def refused(frame, code, title, case=""):
    """The code and its registered title, with the service's own name for the case in front of the reason."""
    return ({k: frame[k] for k in frame if k != "why"} == {"code": "FPLINE-REF-" + code, "title": title}
            and frame["why"].startswith(case + ": " if case else ""))


def checks(frames):
    if frames.get("fuel_refusals") is True:
        for name in ("filed", "wrong_review", "wrong_basis", "boundary", "stale_version",
                     "missing_version", "wrong_span", "filed_amendment", "gap"):
            for verb in ("capture", "ledger"):
                key = name + "_" + verb
                insufficient = verb == "capture" and name in {"filed", "stale_version", "filed_amendment", "gap"}
                expected = (("222", "LegalStatusInsufficient") if insufficient else
                            ("270", "FilingIncomplete", "IndependentReceiptRequired"))
                yield "refusal." + key, refused(frames[key], *expected)
        return
    if "ledger" in frames:
        rows = frames["ledger"]
        yield "ledger.coverage", len(rows) == 3 and set(rows) == {"captured", "non_in_kind_clause", "download_denied"}
        for case, frame in sorted(rows.items()):
            data, review = frame["data"], frame["review"]
            yield "ledger." + case, (
                review["filer_year"]["disposition"] == case
                and data["term"] == "fuel.C001060.2025" and data["disposition"] == "system_value"
                and data["review_sha256"] == review["review_sha256"]
                and data["unknown_reason"] == review["unknown_reason"]
                and data["cat_id"] is None and data["capture"] is None and hard_false(data)
                and not {"rows", "annual_exceptions", "owner", "holder"} & data.keys())
        for rule, state, share, holding in [
                ("fixed_retention", "captured", 1, "until_next_rate_case"),
                ("tracker_with_true_up", "captured", 0, "until_authorized_settlement"),
                ("cos_embedded", "non_in_kind_clause", 1, "until_reset")]:
            frame = frames["supported"][rule]
            data, review = frame["data"], frame["review"]
            row = review["filer_year"]
            body = data["capture"]
            mechanism = {"fixed_retention": "fixed_retention", "tracker_with_true_up": "tracker",
                         "cos_embedded": "unknown"}[rule]
            basis = {"state": mechanism, "cat_id": data["cat_id"], "legal_fact": body["legal_fact"]}
            if state == "non_in_kind_clause":
                basis["reason"] = state
            yield "coverage." + rule, check_coverage(frame, mechanism)
            encoded = json.dumps(body, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
            yield "ledger." + rule, (
                row["disposition"] == state and row["cid"] == "C001060" and row["year"] == 2025
                and frame["entitlement"] == data
                and frame["row"]["tariff_basis"] == basis
                and frame["row"]["tracker_balance"]["state"] == {
                    "fixed_retention": "not_applicable", "tracker_with_true_up": "missing_basis",
                    "cos_embedded": "unknown"}[rule]
                and frame["row"]["retained"] is frame["row"]["true_up_posted"] is None
                and data["term"] == body["term"] == "fuel.C001060.2025"
                and data["disposition"] == "attributed" and data["review_sha256"] == review["review_sha256"]
                and len(row["clauses"]) == 1 and body["source_sha256"] == row["clauses"][0]["raw_sha256"]
                and body["span_sha256"] == row["clauses"][0]["span_sha256"]
                and data["cat_id"] == "cat_" + tl.blake3_hex(encoded)
                and body["class"] == rule and body["holding_period"] == holding
                and type(body["owner_principal_share"]) is int and body["owner_principal_share"] == share
                and hard_false(data) and hard_false(body))
        yield from amended_checks(frames["supported"]["amended"])
        return

    yield "capture.restart", frames["first"] == frames["replay"]
    for key, term, rule, share, holding in [
            ("first", "transport", "contract_fixed", 1, "contract_term"),
            ("pass", "tax", "pass_through", 0, "none")]:
        row = frames[key]
        body = row["capture"]
        encoded = json.dumps(body, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
        yield key + ".identity", (
            row["disposition"] == "attributed" and row["cat_id"] == "cat_" + tl.blake3_hex(encoded)
            and body["schema"] == "fpline.capture-attribution/1" and body["term"] == row["term"] == term
            and body["legal_fact"] == frames["authority"] and body["source_sha256"] == frames["source"]
            and body["clause"] == "synthetic/ceiling/current-basis"
            and (key != "first" or body["interpretation_sha256"] == frames["mapping"]))
        yield key + ".principal", (
            type(body["owner_principal_share"]) is int and body["owner_principal_share"] == share
            and body["class"] == rule and body["holding_period"] == holding)
        yield key + ".flags", hard_false(row) and hard_false(body)

    for key, *expected in [
            ("override", "201", "InvalidCaptureSelection"),
            ("span", "270", "FilingIncomplete", "IndependentReceiptRequired"),
            ("term", "270", "FilingIncomplete", "IndependentReceiptRequired"),
            ("formula", "704", "NegotiatedFormulaUnauthorized"),
            ("fitted", "704", "NegotiatedFormulaUnauthorized")]:
        yield "refusal." + key, refused(frames[key], *expected)


def main():
    daemon = os.environ["FPLINED_BIN"]
    candidate = os.environ.get("FPLINE_CAPTURE_REPLAY")
    pin = tl.blake3_file(daemon)
    inputs = {"bin:fplined": pin, "registry": tl.blake3_file(str(ROOT / "registries/gates.toml")),
              "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock"))}
    generator = ROOT / "crates/fpline-service/tests/filing_ceiling/capture.rs"
    inputs["fixtures"] = tl.blake3_file(candidate or str(generator))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-124", repo_root=str(ROOT), script_path=__file__,
                           build_profile="m0,m1", start_inputs=inputs, git_label=label,
                           replay_argv=["bash", "tests/e2e/tariff_capture.sh"])

    def record(step, ok, elapsed, execution=None, refusal=None):
        log.emit(step=step, gate="GATE-TRF-03", inputs=inputs,
                 expected={"t": "bool", "v": True, "src": "spec:BD-124"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else ("measured" if ok else "indeterminate"), reason=None if ok else step + " failed",
                 refusal=refusal, fault=None, exec_rec=execution, elapsed_ms=elapsed,
                 seed={"kind": "fixture", "value": "124"})

    try:
        proc, execution, elapsed = tl.run_binary("fplined", daemon, pin, ["--help"], str(ROOT))
        record("candidate", proc.returncode == 0 and "--filing-config" in proc.stderr
               and "--books-replay" in proc.stderr, elapsed, execution)
        if not log.step_fail and candidate is not None:
            start = time.monotonic_ns()
            raw = Path(candidate).read_bytes()
            if tl.blake3_bytes(raw) != inputs["fixtures"]:
                raise ValueError("replay changed")
            frames = json.loads(raw)
            for step, passed in checks(frames):
                frame = frames[step.split(".")[1]] if step.startswith("refusal.") else None
                record(step, passed, (time.monotonic_ns() - start) / 1e6,
                       refusal=dict(code=frame["code"], title=frame["title"]) if frame else None)
                start = time.monotonic_ns()
        elif not log.step_fail:
            record("replay.required", False, 0)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError, subprocess.SubprocessError) as error:
        print(f"replay.invalid: {error!r}", file=sys.stderr)
        record("replay.invalid", False, 0)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    if report["verdict"] != "PASS":
        # The Rust caller (tests/tariff_capture/log.rs) shows only stderr when this exits nonzero.
        failed = [rec["step"] for rec in log.records
                  if rec.get("step") not in (None, "run.start", "run.end") and rec.get("verdict") != "PASS"]
        print("failed steps: " + (", ".join(failed) or "none recorded"), file=sys.stderr)
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
