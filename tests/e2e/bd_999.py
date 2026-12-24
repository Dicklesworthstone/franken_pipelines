"""Read both annual source screens through the argument vectors in a ranked result."""
import json
import os
from pathlib import Path
import subprocess
import sys

import keys_m0_matrix as km
import testlog_v1 as tl

PATHS = {
    "fixtures": "crates/fpline-service/tests/filing_rev_cos.rs",
    "filing": "crates/fpline-service/tests/filing_rev_cos/filing.rs",
    "tariff": "crates/fpline-service/tests/filing_rev_cos/tariff.rs",
    "xml": "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml",
    "carrier": "crates/fpline-service/tests/filing_rev_cos/persistence.rs",
    "client": "tests/e2e/keys_m0_matrix.py",
    "schema": "crates/fpline-cli/catalog/ratebase-screen.schema.json",
    "registry": "crates/fpline-cli/catalog/verbs.toml",
    "stack_lock": "franken-stack.lock",
    "driver": "tests/e2e/bd_999.py",
    "script": "tests/e2e/bd-999.sh"
}
RECIPE = "rev_cos_persistence"


def main():
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in bins.items()}
    pins.update({k: tl.blake3_file(v) for k, v in PATHS.items()})
    directory = Path(os.environ["PANEL_DIR"]) if "PANEL_DIR" in os.environ else None
    if directory:
        docs = (directory / "discovery.json").read_bytes()
        pins["discovery"] = tl.blake3_bytes(docs)
    label, pins["commit"] = tl.commit_digest(str(Path.cwd()), list(pins.values()))
    log = tl.TestlogWriter("BD-999", str(Path.cwd()), __file__, "m0", pins, label,
                           replay_argv=["bash", PATHS["script"]])
    stage = "discover"
    failed = False
    last = None  # the most recent reply, named on stderr if a step fails

    def emit(ok, ex=None, elapsed=0, refusal=None):
        nonlocal failed
        log.emit(step=stage, inputs={"fixture": pins["fixtures"], "cases": pins["driver"]},
                 expected={"t": "bool", "v": True, "src": "spec:BD-999/" + stage},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else "measured", refusal=refusal, fault=None,
                 reason=None if ok else stage + " failed", exec_rec=ex,
                 elapsed_ms=elapsed, seed={"kind": "fixture", "value": "999"})
        if not ok:
            failed = True
            raise RuntimeError(stage)

    def run(step, words, anchor, check=None, reject=None):
        nonlocal stage, last
        stage = step
        rc, frame, _, ex, ms = cli.invoke(reader, words, "ratebase.screen", {}, None, anchor_before=head)
        after = cli.current_anchor(reader)
        ex["anchor_after"] = after
        for i, word in enumerate(ex["argv"]):
            if word in ("--credential-file", "--socket"):
                ex["argv"][i+1] = "<" + word[2:] + ">"
        d, refusal = frame["data"], frame.get("refusal")
        last = {"rc": rc, "event": frame.get("event"), "refusal": refusal, "anchor_moved": head != after,
                "data": json.dumps(d, sort_keys=True)[:1500]}
        ok = (frame["verb"] == "ratebase.screen" and head == after and len(frame["flags"]) == 10
              and all(v is False for v in frame["flags"].values()))
        if reject:
            ok = (ok and rc == 3 and frame["event"] == "refusal" and refusal
                  and (refusal["code"], refusal["title"]) == reject and "rows" not in d)
        else:
            ok = (ok and rc == 0 and frame["event"] == "result" and not refusal
                  and frame["anchor"] == d["input_anchor"] == anchor and d["status"] == "screen-only"
                  and d["visibility"] == "internal" and not d["assured"] and not d["classifier_qualified"]
                  and d["docket_outcome"] == d["index_applicability"] == "not_assessed" and check(d))
        observed = dict(code=refusal["code"], title=refusal["title"]) if refusal else None
        emit(ok, ex, ms, observed)
        return d

    try:
        if not directory:
            raise RuntimeError("requires the same-candidate Rust carrier")
        contract, = json.loads(docs)["data"]["catalog"]["verbs"]
        emit(contract["output_schema"] == json.loads(Path(PATHS["schema"]).read_bytes())
             and "persistence" in contract["output_schema"]["$defs"] and RECIPE in contract["description"])
        stage = "rank"
        cli = km.Client(directory / "data", bins["fpline"], pins["bin:fpline"])
        reader = directory / "reader"
        head = cli.current_anchor(reader)
        if not head:
            raise RuntimeError("missing head")
        end, early = os.environ["PANEL_ANCHOR"], os.environ["PANEL_EARLY"]
        command = ["ratebase", "screen", "run", "--recipe", RECIPE, "--json"]
        vintage = ["--vintage", "latest-at-cut"]
        selection = command + ["--year", "2025"] + vintage
        result = run("rank", selection, end, check=lambda d:
                     d["schema"] == "fpline.rev-cos-persistence/1" and d["population"] == "visible_installed_declarations"
                     and d["carrier_count"] == d["paired_count"] == d["ranked_count"] == len(d["rows"]) == 1
                     and d["threshold_exclusive"] == "21/20" and d["currency"] == "USD"
                     and d["rows"][0]["company_id"] == "C001060" and d["rows"][0]["status"] == "persistent"
                     and d["ranked_gap_cents"] == d["rows"][0]["recurring_gap_cents"] == "3000000000"
                     and d["rows"][0]["gap_change_cents"] == "1200000000")
        row = result["rows"][0]
        for name, year, revenue, cost, ratio in [
            ("prior", 2024, 13000000000, 10000000000, "13/10"),
            ("current", 2025, 16200000000, 12000000000, "27/20")
        ]:
            stage = name
            view = row[name]
            argv = view["inspect_argv"]
            if argv != ["fpline", "ratebase", "screen", "run", "--recipe", "rev_cos",
                        "--company-id", "C001060", "--year", str(year), *vintage, "--as-of", end,
                        "--allow-older-cut", "--json"]:
                raise ValueError("unsafe source arguments")
            run(name, argv[1:], end, check=lambda d:
                d["calculation_digest"] == view["calculation_digest"]
                and d["declaration_digest"] == view["declaration_digest"]
                and d["year"] == view["year"] == year and d["company_id"] == row["company_id"]
                and d["ratio_exact"] == view["ratio_exact"] == ratio and view["basis"] == "indexed"
                and view["above_threshold"] is True and view["gap_cents"] == str(revenue-cost)
                and view["filed_cos_cents"] == str(cost)
                and view["revenue_cents"] == view["indexed_revenue_cents"] == str(revenue)
                and view["unknown_revenue_cents"] == view["conflicted_revenue_cents"] == "0"
                and len(d["filing_inputs"]) == 3 and len(d["clauses"]) == 1 and d["untrusted"])
        run("one_year", selection + ["--as-of", early, "--allow-older-cut"], early, check=lambda d:
            d["ranked_count"] == 0 and d["ranked_gap_cents"] is None and d["rows"][0]["current"] is None
            and d["rows"][0]["status"] == "current_unavailable" and d["rows"][0]["prior"]["year"] == 2024)
        run("no_vintage", command + ["--year", "2025"], end, reject=("FPLINE-REF-221", "VintageUnspecified"))
        run("empty", command + ["--year", "2023"] + vintage, end, reject=("FPLINE-REF-272", "RateBasisJoinMissing"))
        run("repeat", selection + ["--as-of", end], end, check=lambda d: d == result)
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        print(f"BD-999 {stage} failed ({type(exc).__name__}: {exc}); last reply: {last}", file=sys.stderr)
        if not failed:
            log.emit(step=stage + ".unavailable", inputs={"fixture": pins["fixtures"]},
                     expected={"t": "bool", "v": True, "src": "spec:BD-999/" + stage},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="none",
                     reason="missing input or invocation failure", refusal=None, fault=None,
                     exec_rec=None, elapsed_ms=0, seed={"kind": "fixture", "value": "999"})
    result = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(result, sort_keys=True))
    return 0 if result["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
