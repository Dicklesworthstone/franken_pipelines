"""BD-124 independent checks of synthetic governed replies, never a gate verdict."""
import json
import os
from pathlib import Path
import re
import subprocess
import time

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]


def hard_false(data):
    names = re.findall(r'^name = "([^"]+)"', (ROOT / "registries/flags.toml").read_text(), re.M)
    flags = data["flags"]
    return len(names) == 10 and set(flags) == set(names) and all(v is False for v in flags.values())


def checks(frames):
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
            encoded = json.dumps(body, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
            yield "ledger." + rule, (
                row["disposition"] == state and row["cid"] == "C001060" and row["year"] == 2025
                and data["term"] == body["term"] == "fuel.C001060.2025"
                and data["disposition"] == "attributed" and data["review_sha256"] == review["review_sha256"]
                and len(row["clauses"]) == 1 and body["source_sha256"] == row["clauses"][0]["raw_sha256"]
                and body["span_sha256"] == row["clauses"][0]["span_sha256"]
                and data["cat_id"] == "cat_" + tl.blake3_hex(encoded)
                and body["class"] == rule and body["holding_period"] == holding
                and type(body["owner_principal_share"]) is int and body["owner_principal_share"] == share
                and hard_false(data) and hard_false(body))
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

    for key, code, title in [
            ("override", "201", "InvalidCaptureSelection"),
            ("span", "270", "IndependentReceiptRequired"),
            ("term", "270", "IndependentReceiptRequired"),
            ("formula", "704", "NegotiatedFormulaUnauthorized"),
            ("fitted", "704", "NegotiatedFormulaUnauthorized")]:
        yield "refusal." + key, frames[key] == {"code": "FPLINE-REF-" + code, "title": title}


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
            if tl.blake3_hex(raw) != inputs["fixtures"]:
                raise ValueError("replay changed")
            frames = json.loads(raw)
            for step, passed in checks(frames):
                refusal = frames[step.split(".")[1]] if step.startswith("refusal.") else None
                record(step, passed, (time.monotonic_ns() - start) / 1e6, refusal=refusal)
                start = time.monotonic_ns()
        elif not log.step_fail:
            record("replay.required", False, 0)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError, subprocess.SubprocessError):
        record("replay.invalid", False, 0)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
