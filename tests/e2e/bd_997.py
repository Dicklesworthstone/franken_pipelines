"""Agent contract, source cut, and conditional freight flags on synthetic evidence."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import keys_m0_matrix as km
import testlog_v1 as tl

PATHS = {
    "fixtures": "crates/fpline-service/tests/filing_ceiling/fixture.rs",
    "tariff": "crates/fpline-service/tests/filing_ceiling/tariff.rs",
    "setup": "crates/fpline-service/tests/filing_ceiling/setup.rs",
    "notice": "crates/fpline-service/tests/filing_ceiling/notice.rs",
    "client": "tests/e2e/keys_m0_matrix.py",
    "registry": "crates/fpline-cli/catalog/verbs.toml",
    "schema": "crates/fpline-cli/catalog/tariff-ceiling.schema.json",
    "stack_lock": "franken-stack.lock",
    "driver": "tests/e2e/bd_997.py",
    "carrier": "crates/fpline-service/tests/e2e_bd_997.rs"
}
VERB = "tariff.ceiling"


def line(invoice, key, quantity, cents, period):
    return dict(invoice_id=invoice, line_id=key, quantity_bbl=quantity,
                document_sha256=hashlib.sha256(invoice.encode()).hexdigest(),
                from_unix_seconds=period[0], until_unix_seconds=period[1],
                base_transport_cents=str(cents))


def main(tickets, bead):
    began = time.monotonic()

    def reached(what):
        """For the harness, which shows this if it has to stop the driver."""
        print(f"{time.monotonic() - began:6.1f} s {what}", file=sys.stderr, flush=True)

    csv_mode = bead == "BD-1004"
    settlement = bead == "BD-1003" or csv_mode
    revenue = bead == "BD-1002" or settlement
    component = bead == "BD-1000" or revenue
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    for name in bins:
        expected = os.environ.get(name.upper() + "_DIGEST")
        if "FREIGHT_FIXTURE_DIR" in os.environ and expected != pins["bin:" + name]:
            raise ValueError("candidate binary changed")
    reached("binaries hashed")
    pins.update({k: tl.blake3_file(path) for k, path in PATHS.items()})
    if tickets:
        pins["ticket_cases"] = tl.blake3_file("tests/e2e/bd_998.py")
    if component:
        pins["rate_cases"] = tl.blake3_file("tests/e2e/bd_1000.py")
        pins["rate_script"] = tl.blake3_file("tests/e2e/bd-1000.sh")
        pins["xml"] = tl.blake3_file("crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml")
    if revenue:
        pins["revenue_cases"] = tl.blake3_file("tests/e2e/bd_1002.py")
        pins["revenue_script"] = tl.blake3_file("tests/e2e/bd-1002.sh")
    if settlement:
        pins["settlement_cases"] = tl.blake3_file("tests/e2e/bd_1003.py")
        pins["settlement_script"] = tl.blake3_file("tests/e2e/bd-1003.sh")
    if csv_mode:
        pins["csv_cases"] = tl.blake3_file("tests/e2e/bd_1004.py")
        pins["csv_script"] = tl.blake3_file("tests/e2e/bd-1004.sh")
    if "FREIGHT_FIXTURE_DIR" in os.environ:
        directory = Path(os.environ["FREIGHT_FIXTURE_DIR"])
        discovery = (directory / "discovery.json").read_bytes()
        pins["discovery"] = tl.blake3_bytes(discovery)
        if pins["discovery"] != os.environ["FREIGHT_DISCOVERY_DIGEST"]:
            raise ValueError("discovery bytes changed")
    label, pins["commit"] = tl.commit_digest(str(Path.cwd()), list(pins.values()))
    log = tl.TestlogWriter(bead, str(Path.cwd()), __file__, "m0", pins, label,
                           replay_argv=["bash", "tests/e2e/" + bead.lower() + ".sh"])
    stage = "discover"
    failed = False

    def emit(ok, execution=None, elapsed=0, refusal=None, input_digest=None):
        nonlocal failed
        log.emit(step=stage, inputs={"fixture": input_digest or pins["fixtures"]},
                 expected={"t": "bool", "v": True, "src": "spec:" + bead + "/" + stage},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else "measured", refusal=refusal, fault=None,
                 reason=None if ok else stage + " failed", exec_rec=execution,
                 elapsed_ms=elapsed, seed={"kind": "fixture", "value": bead[3:]})
        if not ok:
            failed = True
            raise RuntimeError(stage)

    def call(name, batch=None, *, inline=False, reject=False, check=None, exports=None, invalid=False):
        nonlocal stage
        stage = name
        reached(name)
        args = ["tariff", "ceiling", "run", "--movement=synthetic-ceiling-movement",
                "--index-year=2025", "--as-of=" + anchor, "--json"]
        digest = None
        export_digest = None
        if batch is not None:
            raw = json.dumps(batch, sort_keys=True, separators=(",", ":"))
            digest = tl.blake3_bytes(raw.encode())
            if exports is not None:
                trace = []
                for i, (flag, content) in enumerate(exports):
                    path = directory / (name + "-" + str(i) + ".private")
                    path.write_bytes(content)
                    args.extend([flag, str(path)])
                    trace.append([flag, tl.blake3_bytes(content)])
                export_digest = tl.blake3_bytes(json.dumps(trace, separators=(",", ":")).encode())
            elif inline:
                args.append("--invoice-batch=" + raw)
            else:
                path = directory / (name + ".json")
                path.write_text(raw, encoding="utf-8")
                args.extend(["--invoice-batch-file", str(path)])
        errors = bytearray()
        rc, frame, stdout, ex, ms = cli.invoke(reader, args, VERB, {}, None, anchor_before=head, stderr_out=errors)
        after = cli.current_anchor(reader)
        ex["anchor_after"] = after
        for i, token in enumerate(ex["argv"]):
            if token in ("--credential-file", "--socket", "--invoice-batch-file") or token.startswith("--freight-"):
                ex["argv"][i+1] = "<" + token[2:] + ">"
            elif token.startswith("--invoice-batch="):
                ex["argv"][i] = "--invoice-batch=<digest-bound-input>"
        d, refusal = frame["data"], frame.get("refusal")
        ok = (frame["verb"] == ("faceplate.diagnostic" if invalid else VERB)
              and head == after and len(frame["flags"]) == 10
              and all(v is False for v in frame["flags"].values()))
        if exports is not None:
            visible = stdout + errors + json.dumps(ex).encode()
            ok = ok and b"PRIVATE_MEMO" not in visible and b".private" not in visible
        if invalid:
            ok = (ok and rc == 2 and frame["event"] == "result" and not refusal
                  and d["exit_code"] == 2 and d["diagnostic"] and "invoice_screen" not in d)
        elif reject:
            ok = (ok and rc == 3 and frame["event"] == "refusal" and refusal
                  and refusal["code"] == "FPLINE-REF-201" and refusal["title"] == "NoClaimInDomain"
                  and refusal["why"] and "invoice_screen" not in d)
        else:
            ok = (ok and rc == 0 and frame["event"] == "result" and not refusal
                  and frame["anchor"] == d["input_anchor"] == anchor and d["status"] == "screen-only"
                  and d["charge_authority"] == "not_assessed" and not d["assured"])
            if batch is not None:
                screen = d["invoice_screen"]
                v2 = batch["schema"] == "fpline.freight-invoices/2"
                v3 = batch["schema"] == "fpline.freight-invoices/3"
                v4 = batch["schema"] == "fpline.freight-invoices/4"
                v5 = batch["schema"] == "fpline.freight-invoices/5"
                ok = (ok and screen["invoice_source"] == "caller_unverified" and not screen["recovery_assessed"]
                      and screen["schema"] == batch["schema"].replace("freight-invoices/", "freight-screen/")
                      and ("ticket_screen" in screen) == (v5 or v4 or v2 or (v3 and "tickets" in batch))
                      and ("rate_screen" in screen) == (v3 or v4 or v5)
                      and ("revenue_screen" in screen) == (v4 or v5)
                      and ("settlement_screen" in screen) == v5
                      and screen["batch_digest"] == digest.split(":")[1]
                      and screen["calculation_digest"] == d["calculation_digest"] == source["calculation_digest"]
                      and screen["line_count"] == len(batch["lines"]) == len(screen["lines"])
                      and all(sum(int(row[k]) for row in screen["lines"]) == int(value)
                              for k, value in screen["totals"].items()) and check(screen))
            else:
                ok = ok and "invoice_screen" not in d and d["ceiling"]["single"]["units"] == "14184"
        observed = dict(code=refusal["code"], title=refusal["title"]) if refusal else None
        emit(ok, ex, ms, observed, export_digest or digest)
        return d

    try:
        if "discovery" not in pins:
            raise RuntimeError("requires the same-candidate Rust carrier")
        contract, = json.loads(discovery)["data"]["catalog"]["verbs"]
        emit(contract["input_schema"]["properties"]["invoice_batch"]["type"] == "object"
             and contract["output_schema"] == json.loads(Path(PATHS["schema"]).read_bytes())
             and "invoice_batch" in contract["output_schema"]["$defs"]
             and (not csv_mode or {"freight_csv", "csv_line_columns", "csv_ticket_columns", "csv_ap_columns"}
                  <= contract["output_schema"]["$defs"].keys())
             and (not settlement or {"settlement", "allocation", "settlement_screen", "settlement_amounts"}
                  <= contract["output_schema"]["$defs"].keys())
             and (not revenue or {"registers", "revenue_screen", "revenue_row"} <= contract["output_schema"]["$defs"].keys())
             and (not component or {"rate_reference", "rate_screen", "rate_ticket"} <= contract["output_schema"]["$defs"].keys())
             and (not tickets or {"ticket", "ticket_row", "ticket_screen"} <= contract["output_schema"]["$defs"].keys()))
        stage = "source"
        anchor = os.environ["FREIGHT_ANCHOR"]
        reader = directory / "reader"
        cli = km.Client(directory / "data", bins["fpline"], pins["bin:fpline"])
        head = cli.current_anchor(reader)
        if not head:
            raise ValueError("missing retained anchor")
        source = call("source")
        period = source["movement"]["effective"]
        base = {k: source[k] for k in ("company_id", "index_year", "movement_id", "calculation_digest")}
        base.update(currency="USD", basis_id=source["ceiling"]["single"]["basis_id"])
        if csv_mode:
            import bd_1004
            bd_1004.exercise(call, base, period, line, source)
        elif settlement:
            import bd_1003
            bd_1003.exercise(call, base, period, line, source)
        elif revenue:
            import bd_1002
            bd_1002.exercise(call, base, period, line, source)
        elif component:
            import bd_1000
            bd_1000.exercise(call, base, period, line, source)
        elif tickets:
            import bd_998
            bd_998.exercise(call, base, period, line)
        else:
            rows = [line("C", "1", "1000000", 130000000, period),
                    line("B", "1", "100", 14284, period),
                    line("A", "2", "1000000", 150000000, period),
                    line("A", "1", "100", 14284, period)]
            base.update(schema="fpline.freight-invoices/1", lines=rows)
            result = call("rank", base, check=lambda s:
                          s["invoice_count"] == 3 and s["above_count"] == 3
                          and [(r["invoice_id"], r["line_id"]) for r in s["lines"]]
                          == [("A", "2"), ("A", "1"), ("B", "1"), ("C", "1")]
                          and s["totals"]["above_cents"] == "8160200" and s["totals"]["below_cents"] == "11840000"
                          and s["quantity_microbbl"] == "2000200000000")["invoice_screen"]
            call("inline", base, inline=True, check=lambda s: s == result)
            call("permutation", dict(base, lines=rows[::-1]), check=lambda s:
                 s["lines"] == result["lines"] and s["totals"] == result["totals"]
                 and s["batch_digest"] != result["batch_digest"])
            rounding = [line("D", str(i), "1.5", v, period) for i, v in enumerate([212, 213, 214])]
            call("boundary", dict(base, lines=rounding), check=lambda s:
                 s["above_count"] == 1 and s["totals"]["above_cents"] == "1"
                 and [r["status"] for r in s["lines"]] == ["above_ceiling", "within_cent_rounding", "within_cent_rounding"])
            call("single_cent", dict(base, lines=[line("E", "1", "0.000001", 1, period)]),
                 check=lambda s: s["totals"]["above_cents"] == "0" and s["totals"]["ceiling_ceil_cents"] == "1")
            call("maximum", dict(base, lines=[line("F", str(i), "100", 14184, period) for i in range(256)]),
                 check=lambda s: s["above_count"] == 0 and all(r["status"] == "at_ceiling" for r in s["lines"]))
            for name, edits in [
                ("duplicate", dict(lines=rows+[rows[0]])),
                ("conflicting_document", dict(lines=rows+[dict(rows[0], line_id="2", document_sha256="b"*64)])),
                ("alias", dict(lines=rows+[dict(rows[0], invoice_id="G")])),
                ("stale", dict(calculation_digest="0"*64)),
                ("currency", dict(currency="CAD")),
                ("basis", dict(basis_id="unrelated")),
                ("extra", dict(ceiling_units_per_bbl="1")),
                ("interval", dict(lines=[dict(rows[0], from_unix_seconds=period[0]-1)])),
                ("precision", dict(lines=[dict(rows[0], quantity_bbl="1.0000001")])),
                ("zero", dict(lines=[dict(rows[0], quantity_bbl="0")])),
                ("negative", dict(lines=[dict(rows[0], base_transport_cents="-1")])),
                ("overflow", dict(lines=[dict(rows[0], quantity_bbl=str(2**125))])),
                ("oversize", dict(lines=[dict(rows[0], line_id=str(i)) for i in range(257)])),
            ]:
                call(name, dict(base, **edits), reject=True)
        call("unchanged")
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        print(f"{bead} {stage} failed ({type(exc).__name__})", file=sys.stderr)
        if not failed:
            log.emit(step=stage + ".unavailable", inputs={"fixture": pins["fixtures"]},
                     expected={"t": "bool", "v": True, "src": "spec:" + bead + "/" + stage},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="none",
                     reason="missing input or invocation failure", refusal=None, fault=None,
                     exec_rec=None, elapsed_ms=0, seed={"kind": "fixture", "value": bead[3:]})
    result = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(result, sort_keys=True))
    return 0 if result["verdict"] == "PASS" else 1


if __name__ == "__main__":
    use_tickets = sys.argv[1:] == ["--tickets"]
    bead_id = "BD-1000" if sys.argv[1:] == ["--component"] else "BD-998" if use_tickets else "BD-997"
    if sys.argv[1:] == ["--revenue"]:
        bead_id = "BD-1002"
    if sys.argv[1:] == ["--settlement"]:
        bead_id = "BD-1003"
    if sys.argv[1:] == ["--csv"]:
        bead_id = "BD-1004"
    try:
        sys.exit(main(use_tickets, bead_id))
    except (AssertionError, KeyError, ValueError, OSError) as error:
        print(f"{bead_id} invalid or missing evidence ({type(error).__name__})", file=sys.stderr)
        sys.exit(8)
