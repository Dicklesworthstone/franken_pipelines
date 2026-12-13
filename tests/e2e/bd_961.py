"""Exercise the release decision on an isolated daemon across graph changes."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

import keys_m0_matrix as km
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
BINS = {name: str(Path(os.environ[name.upper() + "_BIN"]).resolve(strict=True))
        for name in ("fpline", "fplined", "xtask")}
STAGES = [
    ("GATE-DATA-02", "M0"), ("GATE-STORE-01", "k"),
    ("KA-RB-01", "nopr"), ("KA-RB-01", "final"),
    ("KA-RB-02", "M0/multiplier"), ("KA-RB-02", "M0/movement"),
    ("KA-RB-03", "M0"), ("KA-RB-04", "M0"), ("GATE-RB-04", "M0"),
    ("GATE-DATA-01", "M0/catalogue"), ("GATE-DATA-01", "M0/linkcheck.weekly"),
    ("GATE-SEC-01", "M0"), ("GATE-WORD-01", "M0"), ("GATE-QST-01", "M0"),
]
CAPS = {"oil.index_review_replay", "oil.ceiling_and_screen", "oil.keystone_volume",
        "gas.p520_census", "reader.questions"}


def graph(case):
    # Controlled tracker export. All allowed rewrites retain 17 reachable nodes.
    deps = {"BD-240": ["BD-" + n for n in
            "019 042 049 076 077 078 079 080 082 083 086 096 099 103 236".split()],
            "BD-236": ["BD-097"], "BD-097": ["BD-017"]}
    if case == "changed":
        deps["BD-096"] = ["BD-017"]
    if case == "cycle":
        deps["BD-017"] = ["BD-236"]
    if case == "forbidden":
        deps["BD-097"] = ["BD-090"]
    keys = sorted(set(deps["BD-240"]) | {"BD-240", "BD-097", "BD-017", "BD-090"})
    if case == "permuted":
        keys.reverse()
        deps["BD-240"].reverse()
        deps["BD-090"] = ["BD-090"]  # unreachable
    return "".join(tl.canonical_json({
        "id": "issue-" + k, "external_ref": k, "labels": ["wp-18" if k == "BD-090" else "m0"],
        "dependencies": [{"type": "blocks", "issue_id": "issue-" + k, "depends_on_id": "issue-" + d}
                         for d in deps.get(k, [])],
    }) + "\n" for k in keys)


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl961-", dir="/tmp"))
    data_dir = scratch / "data"
    captured = {}
    if seed := os.environ.get("FPLINE_TEST_CAPTURE_DIR"):
        shutil.copytree(seed, data_dir)
        captured["source"] = "blake3:" + os.environ["FPLINE_TEST_CAPTURE_DIGEST"]
    else:
        data_dir.mkdir()
    cases = ("original", "permuted", "changed", "cycle", "forbidden")
    files = {case: scratch / (case + ".jsonl") for case in cases}
    for case, path in files.items():
        path.write_text(graph(case), encoding="utf-8")
    pins = {k: tl.blake3_file(path) for k, path in BINS.items()}
    lock = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    registry = tl.blake3_file(str(ROOT / "registries/gates.toml"))
    git, commit = tl.commit_digest(str(ROOT), [*pins.values(), lock, registry])
    faults = tl.blake3_bytes(("".join(graph(k) for k in cases)
                             + "ppi:1019790->1018790;ceiling:nearest->floor").encode())
    log = tl.TestlogWriter(
        bead="BD-961", repo_root=str(ROOT), script_path=__file__, build_profile="m0", git_label=git,
        start_inputs={**{"bin:" + k: v for k, v in pins.items()}, **captured, "commit": commit,
                      "stack_lock": lock, "registry": registry, "mutation_library": faults,
                      "fixtures": tl.blake3_bytes(tl.canonical_json(STAGES).encode())},
        replay_argv=["bash", "tests/e2e/bd-961.sh"],
    )
    proc = None
    anchor = None
    graph_pin = faults

    def record(step, ok, elapsed, execution=None, fault=None, *, terminal=False, measurement=None):
        inputs = {"fixtures": graph_pin, "registry": registry, **captured}
        if measurement is not None:
            inputs["measurement"] = tl.blake3_bytes(tl.canonical_json(measurement).encode())
        control = "gate.rb01.ceiling" if fault in ("source", "formula") else "gate.rb05.closure"
        log.emit(step=step, gate="GATE-RB-05", inputs=inputs,
                 expected={"t": "bool", "v": True, "src": "spec:BD-961"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if fault else "accepted",
                 reason=None if ok else "unexpected result for " + step, refusal=None,
                 fault={"class": fault, "trial": 0, "library": faults,
                        "control": control if ok else "missed"} if fault else None,
                 elapsed_ms=elapsed, exec_rec=execution)
        if not ok and not terminal:
            raise RuntimeError(step)

    def invoke(step, words, verb, predicate, *, key=None, fault=None):
        nonlocal anchor
        rc, reply, _, execution, ms = client.invoke(
            ci if verb == "gate.register" else op, words, verb, {}, key, anchor_before=anchor)
        ok = rc == 0 and reply.get("event") == "result" and reply.get("verb") == verb
        try:
            ok = ok and predicate(reply["data"])
        except (KeyError, TypeError, IndexError):
            ok = False
        record(step, ok, ms, execution, fault)
        anchor = reply["anchor"]
        return reply["data"]

    def release(step, count, mode, expected, fault=None, candidate="slice961"):
        return invoke(step, ["gate", "run", "GATE-RB-05", "--commit", candidate, "--anchor", cut,
                             "--release", "rel961", "--closure-passed", "true", "--closure-count", str(count)],
                      "gate.run", lambda d: d["closure_check_mode"] == mode and d["outcome"] == expected
                      and d["publishable"] is (expected == "PASS") and d["attends"] is True
                      and d["cell_gate_unchanged"] is True and len(d["capabilities"]) == 9
                      and {c["id"] for c in d["capabilities"] if c["disposition"] == "qualified"}
                      == (CAPS if expected == "PASS" else set())
                      and d["closure_passed"] is (mode == "verified_candidate_graph")
                      and len(d["closure_graph_digest"] or "") == (64 if d["closure_passed"] else 0)
                      and len(d["receipt_digest"]) == 64, fault=fault)

    def register_cut(candidate, offset, adverse=None, measurement=None):
        selected = None
        for i, (gate, stage) in enumerate(STAGES):
            affected = (gate, stage) == ("KA-RB-02", adverse)
            outcome = "FAIL" if affected else "PASS"
            args = ["gate", "register", "--gate-id", gate, "--stage", stage, "--outcome", outcome,
                    "--commit", candidate, "--subject", "M0", "--anchor", cut,
                    "--input-digest", os.environ["FPLINE_TEST_CAPTURE_DIGEST"]]
            if gate == "GATE-DATA-01":
                args.extend(["--catalogue-plan-digest", tl.blake3_hex(b"BD-961/data-plan")])
            if affected:
                # The comparison is an observation, separate from the
                # governed operands used by both sides of the comparison.
                args.extend(["--reason", "isolated comparison mismatch",
                             "--log-digest", tl.blake3_hex(tl.canonical_json(measurement).encode())])
            row = invoke(f"register.{candidate}.{i}", args, "gate.register",
                         lambda d: d["stage"] == stage and d["outcome"] == outcome
                         and d["record_id"].startswith("gtr_"),
                         key=f"fpline1:{km.WORLD}:gate:{gate}:M0:NT:g{offset + i + 1}")
            if affected:
                selected = row["record_id"]
        return selected

    def exercise_screen_faults():
        # Compare the real scalar screen to an independent integer calculation.
        # The competing formula is a test operand, never a change to production.
        prior = 13_906
        scale = 1_000_000

        def screen(ppi):
            expected_multiplier = ppi - 5_500  # denominator here is exactly one million
            rounded = (prior * expected_multiplier + scale // 2) // scale
            return invoke(f"screen.{ppi}", ["ratebase", "screen", "run", "--recipe", "rm26_6",
                          "--prev-ceiling-hundredths-cent", str(prior), "--ppi-prev-scaled", str(ppi),
                          "--ppi-prev2-scaled", str(scale)], "ratebase.screen",
                          lambda d: d["multiplier_millionths"] == expected_multiplier
                          and int(d["ceiling_hundredths_cent"]) == rounded)

        clean = screen(1_019_790)
        changed = screen(1_018_790)
        index = clean["multiplier_millionths"]
        for case, offset, stage, reference, observed in [
            ("source", 20, "M0/multiplier", index, changed["multiplier_millionths"]),
            ("formula", 40, "M0/movement", int(clean["ceiling_hundredths_cent"]), prior * index // scale),
        ]:
            start = time.monotonic_ns()
            measurement = {"stage": stage, "reference": reference, "observed": observed, "prior": prior}
            different = observed != reference
            record("comparison." + case, different, (time.monotonic_ns() - start) / 1_000_000,
                   fault=case, measurement=measurement)
            candidate = case + "961"
            selected = register_cut(candidate, offset, stage, measurement)
            key = "KA-RB-02/" + stage
            invoke("composite." + case,
                   ["gate", "run", "GATE-RB-01", "--commit", candidate, "--anchor", cut],
                   "gate.run", lambda d: d["disposition"] == "FAIL" and d["acceptance_permitted"] is False
                   and d["stop_request"]["failing_stages"] == [key]
                   and len(d["blocking_stages"]) == 9 and all(r["eligible"] for r in d["blocking_stages"])
                   and [(r["stage_key"], r["selected_record_id"]) for r in d["blocking_stages"]
                        if r["outcome"] == "FAIL"] == [(key, selected)], fault=case)
            release("withheld." + case, 17, "verified_candidate_graph", "FAIL", case, candidate)
        saved = release("older.after_mutations", 17, "verified_candidate_graph", "PASS")
        if (saved["closure_graph_digest"], saved["receipt_digest"]) != baseline:
            raise RuntimeError("old release changed")

    try:
        for case, path in files.items():
            graph_pin = tl.blake3_file(str(path))
            result, execution, ms = tl.run_binary("xtask", BINS["xtask"], pins["xtask"],
                ["check-closure", "--issues", str(path), "--json"], str(ROOT))
            good = case not in ("cycle", "forbidden")
            try:
                audit = json.loads(result.stdout)
                ok = (result.returncode == (0 if good else 1) and audit["ok"] is good
                      and audit["closure_count_excluding_root"] == 17
                      and bool(audit["cycles"]) == (case == "cycle")
                      and audit["forbidden_nodes"] == (["BD-090"] if case == "forbidden" else []))
            except (ValueError, KeyError, TypeError):
                ok = False
            record("audit." + case, ok, ms, execution, None if good else case)

        for epoch, case in enumerate(("absent", *cases, "original")):
            name = str(epoch) + "." + case
            graph_pin = tl.blake3_file(str(files[case])) if case in files else faults
            sock, op, owner, ci = (scratch / (str(epoch) + suffix) for suffix in ("sock", "op", "owner", "ci"))
            config = tuple((c, files[case]) for c in ("slice961", "source961", "formula961")) if case in files else ()
            anchor = None
            proc = km._start_daemon(BINS["fplined"], data_dir, sock, op, owner, ci, ratebase_issues=config)
            client = km.Client(sock, BINS["fpline"], pins["fpline"])
            if not epoch:
                # Pin a real, stable cut before the isolated CI registrations.
                invoke("seed", ["filing", "ingest", "--fact-id", "ff_slice_p700", "--company-id", "C001060",
                       "--form-kind", "Form6", "--report-year", "2025", "--schedule", "p700",
                       "--line-code", "11", "--amount-unit", "bbl", "--amount-mantissa", "190000000",
                       "--amount-scale", "0"], "filing.ingest",
                       lambda d: d["fact_id"] == "ff_slice_p700" and d["seq"] > 0
                       and not d["already_prepared"] and len(d["cas_blake3"]) == 64,
                       key=f"fpline1:{km.WORLD}:fil:C001060:ff_slice_p700:FY2025:g0")
                cut = anchor
                if not cut or not cut.startswith("anc_"):
                    raise RuntimeError("no seeded cut")
                register_cut("slice961", 0)
                release("absent.graph", 17, "missing_candidate_graph", "NOT-RUN", "caller_only")
            elif case in ("cycle", "forbidden"):
                release(name, 17, "rejected_candidate_graph", "FAIL", case)
            else:
                result = release(name, 17, "verified_candidate_graph", "PASS")
                pair = result["closure_graph_digest"], result["receipt_digest"]
                if epoch == 1:
                    baseline = pair
                    release("wrong.count", 18, "closure_count_mismatch", "FAIL", "count_mismatch")
                else:
                    start = time.monotonic_ns()
                    ok = all((a != b) == (case == "changed") for a, b in zip(pair, baseline))
                    record("digests." + name, ok, (time.monotonic_ns() - start) / 1_000_000)
                    if case == "original":
                        exercise_screen_faults()
            km._stop_daemon(proc)
            proc = None
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        if not log.step_fail:
            record_error = "launch" if proc is None else "invoke"
            record(record_error + "." + type(error).__name__, False, 0.0, terminal=True)
    finally:
        km._stop_daemon(proc)
    summary = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
    return 0 if summary["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
