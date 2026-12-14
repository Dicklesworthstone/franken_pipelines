"""Exercise frozen synthetic comparators through the Shadow CLI and signed test socket."""
from datetime import datetime
from hmac import compare_digest
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile

import keys_m0_matrix as matrix
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
CLI = str(Path(os.environ["FPLINE_BIN"]).resolve(strict=True))
DAEMON = str(Path(os.environ["FPLINED_BIN"]).resolve(strict=True))
BASE = int(datetime.fromisoformat("2026-11-30T00:00:00+00:00").timestamp())
TOLERANCES = ROOT / "crates/fpline-forecast/fixtures/tolerances.toml"
TOL = "TOL-SCORE-CLOSED-FORM"
SCORING = dict(representation="cdf_closed_form", elicited_object="full_distribution", score_rule="crps")
FAILURES = {"post_cutoff_vintage": 208, "wrong_scope_quarter": 103, "missing_vintage": 221,
            "counted": 608, "wrong_score": 617}
CONTROLS = {name: f"FPLINE-REF-{code}" for name, code in FAILURES.items()}
CONTROLS["missing_index"] = "typed_missing_index"
EVALUATE = "forecast.real_lane.evaluate"
INDEX = "persistence_x_index"


def digest(obj):
    return tl.blake3_bytes(tl.canonical_json(obj).encode())


LIBRARY = digest(CONTROLS)
MANIFEST = dict(library_digest=LIBRARY, classes={
    name: dict(trials=1, controls=[control]) for name, control in CONTROLS.items()
})


def tolerance():
    rows = TOLERANCES.read_text().split("[[tolerances]]")
    row, = [r for r in rows if f'id = "{TOL}"' in r]
    ratio = re.search(r'numerator = "(\d+)", denominator = "(\d+)"', row)
    if not ratio or 'kind = "abs"' not in row:
        raise ValueError("closed-form tolerance unavailable")
    return int(ratio[1]) / int(ratio[2])


def f64(number):
    return dict(t="f64", v=repr(number), bits=struct.pack(">d", number).hex())


def exact(arm, mean, points, years):
    return arm.items() >= SCORING.items() and arm["status"] == "forecast" and (
        arm["value_minor"] == str(mean) and arm["empirical_values_minor"] == list(map(str, points))
        and arm["source_years"] == years and arm["law"] == ("empirical" if len(points) > 1 else "point_mass"))


def annual(bundle):
    arms = bundle["arms"]
    return (bundle["schema"] == "fpline.t1-comparators/1" and bundle["cutoff_unix_secs"] == BASE + 15
            and bundle["is_nowcast_at_issue"] and not bundle["counted_eligible"]
            and set(arms) == {"N-PERSIST", INDEX, "N-CLIM"}
            and exact(arms["N-PERSIST"], 500, [500], [2025]) and exact(arms[INDEX], 525, [525], [2025])
            and exact(arms["N-CLIM"], 300, [100, 200, 300, 400, 500], list(range(2021, 2026))))


def opens(body, commitment):
    reg, bundle = body["registration"], body["comparator_bundle"]
    raw = bytes.fromhex(body["opening"]["canonical_record_hex"])
    nonce = bytes.fromhex(body["opening"]["nonce_hex"])
    return (len(set(nonce)) > 1 and raw.startswith(b"fpline.forecast.registration.v3\0")
            and raw[-33:-1].hex() == bundle["bundle_digest"] == reg["comparator_digest"] and raw[-1] == 1
            and compare_digest(tl.blake3_hex(b"fpline.fc.v1" + nonce + raw), commitment)
            and compare_digest(body["commitment_digest"], commitment) and annual(bundle)
            and body["is_nowcast_at_issue"] and not body["counted_eligible"]
            and reg["anchor_id"] == bundle["anchor_id"] and reg["resolution_policy"]["vintage"] == "first_published"
            and reg["resolution_policy"]["information_cutoff_unix_secs"] == bundle["cutoff_unix_secs"]
            and body["commit_latest_unix_secs"] >= body["commit_earliest_unix_secs"] >= bundle["cutoff_unix_secs"]
            and bundle["series_provenance"] == bundle["history_provenance"] == "caller_declared"
            and bundle["series_digest"] == tl.blake3_hex(b"synthetic-BD-078")
            and bundle["manifest_digest"] == tl.blake3_hex(b"synthetic-BD-057")
            and bundle["arms"]["N-CLIM"]["source_fact_ids"] == [f"ff_prior_{yr}" for yr in range(2021, 2026)]
            and bundle["arms"]["N-CLIM"]["source_digests"] ==
            [tl.blake3_hex(f"synthetic-prior-{yr}".encode()) for yr in range(2021, 2026)])


def empirical(body):
    arm = body["baseline_bundle"]["arms"]["N-CLIM"]
    if not exact(arm, 2, [1, 2, 3], [2023, 2024, 2025]):
        raise ValueError("wrong empirical support")
    x = list(map(int, arm["empirical_values_minor"]))
    return sum(abs(v - 2) for v in x) / len(x) - sum(abs(a-b) for a in x for b in x) / (2 * len(x)**2)


def options(card, baseline):
    return ["--cards-json", tl.canonical_json([card]), "--baseline-json", tl.canonical_json(baseline)]


def main():
    cli, daemon = tl.blake3_file(CLI), tl.blake3_file(DAEMON)
    script, lock = tl.blake3_file(__file__), tl.blake3_file(str(ROOT / "franken-stack.lock"))
    registry = tl.blake3_file(str(ROOT / "registries/gates.toml"))
    tol = tl.blake3_file(str(TOLERANCES))
    git, commit = tl.commit_digest(str(ROOT), [cli, daemon, script, lock, registry, tol])
    fixture = digest([BASE, SCORING, [500, 525, 300], [1100, 820, 900, 1180], [100000000, 1014290, 101429000],
                      [1, 2, 3, "2/9"], CONTROLS])
    log = tl.TestlogWriter(bead="BD-094", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        git_label=git, start_inputs={
            "bin:fpline": cli, "bin:fplined": daemon, "commit": commit, "stack_lock": lock,
            "registry": registry, "script": script, "fixtures": fixture, "mutation_library": LIBRARY,
            "tolerances": tol,
        }, replay_argv=["bash", "tests/e2e/bd094_comparators"])
    root = Path(tempfile.mkdtemp(prefix="fpl094-", dir="/tmp"))
    proc = head = None

    def invoke(step, words, verb, check=None, key=None):
        nonlocal head
        rc, reply, _, execution, ms = client.invoke(reader, words, verb, {}, key, anchor_before=head)
        body, refusal = reply.get("data") or {}, reply.get("refusal") or {}
        code = FAILURES.get(step)
        expected = dict(exit=(3 if code < 300 else 7) if code else 0,
                        event="refusal" if code else "result", code=f"FPLINE-REF-{code}" if code else "none", valid=True)
        is_score = step == "arm.build.N-CLIM"
        score = None
        try:
            valid = reply.get("verb") == verb and (not body if code else bool(reply.get("anchor")))
            if not code:
                if is_score:
                    score = empirical(body)
                else:
                    valid = valid and bool(check(body))
            if "--as-of" in words and verb != "forecast.register":
                valid = valid and reply.get("anchor") == words[words.index("--as-of") + 1]
        except (ValueError, KeyError, TypeError, IndexError):
            valid = False
        actual = dict(exit=rc, event=reply.get("event", "missing"), code=refusal.get("code", "none"), valid=valid)
        passed = actual == expected
        want, got = tl.capture_typed_value(expected), tl.capture_typed_value(actual)
        if is_score:
            want = f64(2 / 9)
            if score is not None:
                got = f64(score)
            passed = passed and score is not None and abs(score - 2 / 9) <= tolerance()
        execution["certs"] = [reply["certificate"]] if reply.get("certificate") else []
        for flag in ("--credential-file", "--socket", "--resolution-policy", "--registration-ids-json",
                     "--question-id", "--respondent-id", "--key", "--cards-json", "--baseline-json"):
            if flag in execution["argv"]:
                execution["argv"][execution["argv"].index(flag) + 1] = "<redacted>"
        fault = None if step not in CONTROLS else {"class": step, "trial": 0, "library": LIBRARY,
                                                  "control": CONTROLS[step] if passed else "missed"}
        inputs = {"fixture": fixture, "candidate": commit, "command": digest(words), "registry": registry,
                  "manifest:bd057": tl.blake3_bytes(b"synthetic-BD-057"),
                  "series:bd078": tl.blake3_bytes(b"synthetic-BD-078"), "tolerances": tol}
        if "--cards-json" in words:
            inputs["card:synthetic"] = digest(json.loads(words[words.index("--cards-json") + 1])[0])
        log.emit(step=step, gate="GATE-CORE-12", stage="internal", seed={"kind": "fixture", "value": fixture},
                 inputs=inputs, expected=dict(want, src="fixture:" + fixture), observed=got,
                 cmp_op="tol" if is_score else "eq", tolerance_id=TOL if is_score else None,
                 verdict="PASS" if passed else "FAIL",
                 decision="refused" if code else "withheld" if step == "missing_index" else "accepted",
                 refusal=dict(code=refusal["code"], title=refusal["title"]) if refusal else None,
                 reason=None if passed else "Comparator disagreement at " + step,
                 fault=fault, exec_rec=execution, elapsed_ms=ms)
        if not passed:
            raise ValueError("unexpected comparator response")
        if step in ("orient", "register.fixture"):
            head = reply["anchor"]
        return body

    try:
        data, sock, reader = root / "data", root / "sock", root / "reader"
        data.mkdir()
        proc = matrix._start_daemon(DAEMON, data, sock, reader, root / "owner", root / "ci")
        client = matrix.Client(sock, CLI, cli)
        invoke("orient", ["world", "show"], "world.show", lambda b: b["mode"] == "S")
        if os.environ["BD94_SIGNED_WORLD"] != "shp.fixture":
            raise ValueError("signed socket must be the Shadow fixture")
        client = matrix.Client(Path(os.environ["BD94_SIGNED_SOCKET"]), CLI, cli)
        reader = Path(os.environ["BD94_SIGNED_READER"])
        head = cut = os.environ["BD94_SIGNED_CUT"]
        rid = os.environ["BD94_SIGNED_ID"]
        signed = os.environ["BD94_SIGNED_COMMITMENT"]
        prior = invoke("receipt.fixture", ["forecast", "show", rid, "--verify-receipt", "--as-of", cut],
                       "forecast.show", lambda b: opens(b, signed) and b["receipt_authentication"] == "timing_verified"
                       and b["receipt_in_period"] and not b["receipt_before_target_start"]
                       and b["receipt_earliest_unix_secs"] == BASE + 34 and b["receipt_latest_unix_secs"] == BASE + 36
                       and compare_digest(b["receipt_policy_digest"], os.environ["BD94_SIGNED_POLICY"])
                       and compare_digest(b["registration"]["resolution_policy"]["source_policy"],
                                          os.environ["BD94_SIGNED_SOURCE"]))
        bundle = prior["comparator_bundle"]
        card, = bundle["inputs"]["cards"]
        baseline = bundle["inputs"]["baseline"]
        rows = baseline["history"]
        preview = ["forecast", "real-lane", "evaluate"]
        result = invoke("recipe.freeze.synthetic", preview + options(card, baseline), EVALUATE, lambda b:
                        annual(b["baseline_bundle"]) and not b["counted_eligible"]
                        and b["baseline_bundle"]["recipe_digest"] == bundle["recipe_digest"]
                        and "inputs" not in b["baseline_bundle"] and "bundle_digest" not in b["baseline_bundle"]
                        and all("source_fact_ids" not in arm and "source_digests" not in arm
                                for arm in b["baseline_bundle"]["arms"].values()))
        gas = dict(card, kind="gas.page520.fuel", horizon_kind="ytd_conditioned", unit="Dth",
                   is_annual_labelled=False, ytd_vintage_present=True, ytd_quarter=3,
                   ytd_value_minor="900", ytd_fact_id="ff_y", ytd_digest="aa"*32)
        fuel = [dict(rows[-1], kind=gas["kind"], unit="Dth", support=s, value_minor=v, fact_id="ff_" + s,
                     fact_digest=tl.blake3_hex(s.encode())) for s, v in [("annual", "1100"), ("jan_sep", "820")]]
        conditioned = dict(baseline, history=fuel, persistence_rule="q4", index_ref="identity:physical_quantity",
                           index_multiplier_millionths=1000000, minor_scale=1, ytd_available_at=BASE + 14)
        invoke("arm.build.N-PERSIST", preview + options(gas, conditioned), EVALUATE, lambda b:
               all(exact(b["baseline_bundle"]["arms"][k], 1180, [1180], [2025]) for k in ["N-PERSIST", INDEX])
               and b["baseline_bundle"]["arms"]["N-CLIM"].items() >=
               dict(status="insufficient_history", observed_periods=1, required_periods=3).items())
        oil = dict(card, kind="oil.page700.revenue", horizon_kind="q4_exact", is_annual_labelled=False,
                   ytd_vintage_present=True, ytd_q3_fact_id="ff_q3", ytd_q3_digest="ab"*32)
        revenue = dict(rows[-1], kind=oil["kind"], support="q4", value_minor="100000000", fact_id="ff_oil",
                       fact_digest=tl.blake3_hex(b"synthetic-oil-revenue"))
        q4 = dict(baseline, history=[revenue], persistence_rule="q4", index_ref="oil_index_multiplier",
                  index_multiplier_millionths=1014290, ytd_available_at=BASE + 14)
        invoke("arm.build.persistence_x_index", preview + options(oil, q4), EVALUATE, lambda b:
               exact(b["baseline_bundle"]["arms"][INDEX], 101429000, [101429000], [2025]))
        sample = [dict(r, value_minor=str(i), fact_id=f"ff_empirical_{i}",
                       fact_digest=tl.blake3_hex(f"empirical-{i}".encode())) for i, r in enumerate(rows[-3:], 1)]
        invoke("arm.build.N-CLIM", preview + options(card, dict(baseline, history=sample, minor_scale=0)), EVALUATE)
        invoke("bundle.digest", preview + options(card, dict(baseline, history=rows[::-1])), EVALUATE, lambda b:
               b["baseline_bundle"] == result["baseline_bundle"] and len(b["baseline_bundle"]["preview_digest"]) == 64)
        prefix = ["forecast", "register", "--question-id", card["card_key"], "--respondent-id", card["internal_cid"],
                  "--target-start-unix-secs", "1767225600", "--as-of", card["anchor_id"],
                  "--quantity", "page700_cos", "--unit", "USD", "--estimand", "observable",
                  "--resolution-policy", tl.canonical_json(prior["registration"]["resolution_policy"])]
        gaussian = ["--law-kind", "gaussian", "--mean", "6", "--std-dev", "1"]
        interval = ["--law-kind", "interval", "--lower", "2", "--upper", "10", "--alpha", "0.1"]

        def register(step, recipe, check=None):
            key = "annual" if check else step
            law = interval if step == "wrong_score" else gaussian
            words = prefix + law + ([] if step == "counted" else ["--nowcast"]) + options(card, recipe)
            return invoke(step, words, "forecast.register", check, f"fpline1:shp.fixture:fc:C001060:bd094:{key}:g0")

        register("post_cutoff_vintage", dict(baseline, history=[dict(rows[0], published_at_unix_secs=BASE+16), *rows[1:]]))
        register("wrong_scope_quarter", dict(baseline, history=[dict(rows[0], support="q4"), *rows[1:]]))
        invoke("missing_index", preview + options(card, dict(baseline, index_multiplier_millionths=None)), EVALUATE,
               lambda b: b["baseline_bundle"]["arms"][INDEX]["status"] == "missing_index"
               and "value_minor" not in b["baseline_bundle"]["arms"][INDEX]
               and exact(b["baseline_bundle"]["arms"]["N-PERSIST"], 500, [500], [2025]))
        register("missing_vintage", dict(baseline, history=[{k:v for k,v in rows[0].items() if k != "vintage"}, *rows[1:]]))
        register("counted", baseline)
        register("wrong_score", baseline)
        added = register("register.fixture", baseline, lambda b:
                         b["input_anchor"] == card["anchor_id"] and b["registration_id"] != rid
                         and not b["already_prepared"] and b["is_nowcast_at_issue"] and not b["counted_eligible"]
                         and b["receipt_authentication"] == "not_verified" and "comparator_digest" not in b)
        new = added["registration_id"]
        register("retry", baseline, lambda b: b["already_prepared"] and b["registration_id"] == new
                 and compare_digest(b["commitment_digest"], added["commitment_digest"]))
        invoke("replay.compare", ["forecast", "show", new, "--as-of", head], "forecast.show", lambda b:
               opens(b, added["commitment_digest"]) and b["comparator_bundle"] == bundle
               and "recorded_receipt" not in b and not compare_digest(b["opening"]["nonce_hex"], prior["opening"]["nonce_hex"]))
        invoke("population", ["forecast", "real-lane", "evaluate", "--registration-ids-json",
               json.dumps([rid, new]), "--as-of", head], EVALUATE, lambda b:
               b["world_scope"] == "shadow" and b["nowcast"] == 2 and b["counted"] == 0
               and b["authenticated"] == 1 and not b["eligible_registration_ids"]
               and {r["registration_id"]: r["exclusion_reason"] for r in b["registrations"]}
               == {rid: "nowcast_at_issue", new: "nowcast_at_issue"})
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, IndexError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            log.emit(step="invoke" if proc else "launch", gate="GATE-CORE-12", inputs={"candidate": commit},
                     expected={"t": "bool", "v": True, "src": "spec:BD-094"},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="refused",
                     reason=type(exc).__name__, refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)
    finally:
        matrix._stop_daemon(proc)
    path = os.environ["FPLINE_TESTLOG_OUT"]
    result = log.finish_and_write(path)
    evidence = Path(path).read_bytes()
    if any(private in evidence for private in (b"C001060", b"Q-FILING-P700", b"nonce_hex", b"ff_prior_", b"Synthetic Comparator", b"canonical_record_hex")):
        raise ValueError("private comparator or opening in evidence")
    tl.validate_log_bytes(evidence, expected_bead="BD-094", expected_bin_digests=log.required_bins,
                          log_path=path, fault_library=MANIFEST)
    print(json.dumps(result, sort_keys=True))
    return 0 if result["verdict"] == "PASS" else 8


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, ValueError, KeyError, TypeError) as exc:
        print("BD-094 evidence invalid", type(exc).__name__)
        raise SystemExit(8)
