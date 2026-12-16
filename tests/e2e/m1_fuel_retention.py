"""BD-162 checks over a real daemon, committed readings and the client CLI."""
from contextlib import contextmanager
from fractions import Fraction as F
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import keys_m0_matrix as km
from contexts_meas_ep import _rpc
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "fixtures/prover/ka_meas_01.json"
ALLOCATION = ROOT / "fixtures/prover/ka_allocation_01.json"
ORIGIN = "0470839cefc422fd3c1d6181ae4020d14c2b617b802eab6232a398f011b2f857"
MONTH = "2025-02"
DAY = MONTH + "-01"
BASIS = "dry_60F_14.73psia"
AXES = ("receipts", "deliveries", "fuel", "inventory_change")
POINTS = {k: "pt_syn_" + k for k in AXES}
NEUTRAL = {k: "pt_syn_PT-" + str(100 + i) for i, k in enumerate(AXES)}


def neutral_period(root):
    def frame(path):
        return (ROOT / "fixtures/formats/allocation" / (path + ".bin")).read_bytes().hex()

    # The independent scenario explicitly assigns the schedule and share of
    # each shipper. Reverse the declared order to exercise rank ordering.
    pda = dict(method="percentage", remainder=None, zero_weight_rank=None, correction_roots=[], members=[
        dict(rank=20, shipper="SHP-BETA", contract="CTR-FT-002", schedule="sch_20250201_002", weight="2/5"),
        dict(rank=10, shipper="SHP-ALPHA", contract="CTR-FT-001", schedule="sch_20250201_001", weight="3/5")])
    return dict(system="sys_SYS-GAS-1", period=DAY, basis="BTU-IT", points=NEUTRAL,
                assumed_tariff=None, sigma_dth=None, neutral=[dict(
                    source_root=root, measurement=frame("v1/ms_pt100_100dth"), pda=pda,
                    allocations=[frame("v1/alc_shipper_a_60dth"), frame("v1/alc_shipper_b_40dth")],
                    schedules=[frame("v2/sch_bumped_epsq_curt_1"), frame("v2/sch_curt_2")],
                    curtailments=[frame("v1/curt_event_001")])])


def verify_pda(citation, golden, roots, initial=None):
    """Check each allocation and PPA against independently fixed party amounts."""
    pda = citation["pda"]
    first, second, third = golden["vintages"]
    if (pda["authority"] != "synthetic" or pda["method"] != "percentage"
            or pda["production_month"] != "PM2025-02" or pda["preview"] == pda["original"]
            or pda["tolerance_id"] != "TOL-ALLOCATION-IDENTITY"
            or any(len(pda[k]) != 64 for k in ("original", "preview", "book", "tolerance_digest", "effective"))
            or len(pda["corrections"]) != len(roots)
            or citation["curtailment_receipts"] != {"curt_20250201_001": ORIGIN}):
        return False

    def matches(rows, vector):
        parties = [(10, "SHP-ALPHA", "CTR-FT-001", "sch_20250201_001"),
                   (20, "SHP-BETA", "CTR-FT-002", "sch_20250201_002")]
        return ([(r["rank"], r["party"], r["contract"], r["schedule"]) for r in rows] == parties
                and [int(r["quanta"]) for r in rows] == vector["by_confirmed"]
                and sum(int(r["quanta"]) for r in rows) == vector["measured"]
                and [int(r["residue"]) for r in rows] == [
                    n - vector["measured"] * w // 100 for n, w in zip(vector["by_confirmed"], golden["confirmed"])]
                and all(r["origin"] == ORIGIN and r["allocation"].startswith("alc_") for r in rows)
                and len({r["allocation"] for r in rows}) == len(parties))

    if initial is None:
        return (not roots and pda["original"] == pda["effective"] and matches(pda["rows"], first)
                and all(r["delta"] is None and r["supersedes"] is None for r in pda["rows"]))
    if (any(initial[k] != pda[k] for k in ("original", "preview", "book", "tolerance_digest"))
            or len(roots) != 3 or citation["measurement"] != "ms_" + roots[-1]):
        return False
    prior, rows = pda["original"], initial["rows"]
    seen = {prior}
    for item, root, expected in zip(pda["corrections"], roots, (first, second, third)):
        if (item["predecessor"] != prior or item["result"] in seen or item["source_root"] != root
                or item["subject"] != "PT-100.ppa.ms_" + root or len(item["deltas"]) != len(rows)
                or not matches(item["rows"], expected)):
            return False
        seen.add(item["result"])
        for old, new in zip(rows, item["rows"]):
            if (new["supersedes"] != old["allocation"] or new["allocation"] == old["allocation"]
                    or int(new["delta"]) != int(new["quanta"]) - int(old["quanta"])):
                return False
        prior, rows = item["result"], item["rows"]
    return (pda["effective"] == prior and pda["rows"] == rows
            and set(citation["allocations"]) == {r["allocation"] for r in rows})


def encode(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True).encode()


def log_measurements(log, inputs, case, fit):
    # Float bits are display metadata. Compare the canonical quantities as fractions.
    def tagged(value):
        number = float(F(value))
        return dict(t="f64", v=repr(number), bits=struct.pack(">d", number).hex())

    def compare(name, expected, observed, row, limit):
        ok = abs(F(expected) - F(observed)) <= limit
        log.emit(step=name, gate="KA-MEAS-01", inputs=inputs,
                 expected=dict(tagged(expected), src="spec:BD-162"), observed=tagged(observed),
                 cmp_op="tol", tolerance_id=row, verdict="PASS" if ok else "FAIL", decision="measured",
                 reason=None if ok else name + " outside registered bound", refusal=None, fault=None,
                 exec_rec=None, elapsed_ms=0, seed={"kind": "fixture", "value": "162"})

    for name, expected in zip(AXES, case["adjustment_dth"]):
        compare("adjustment." + name, expected, fit["adjustment_dth"][name], "TOL-MEAS-01-ADJUSTMENT", F(1))
    compare("chi_square", case["chi_square"], fit["chi_square"], "TOL-MEAS-01-CHI2", F(1, 1000))


def boundary_plan(case, position=None):
    def row(system, period, tariff):
        return dict(system=system, period=period, basis=BASIS, points=POINTS,
                    sigma_dth=dict(zip(AXES, case["sigma_dth"])) if period == DAY else None,
                    assumed_tariff=tariff)

    fixed = dict(rule="fixed_retention", determinant="deliveries", position=None,
                 zones=[dict(id="east", share="1/4", rate="1/100"),
                        dict(id="west", share="3/4", rate="1/50")])
    tracker = dict(rule="tracker", determinant="receipts", position=position,
                   zones=[dict(id="whole", share="1", rate="7/500")])
    return dict(schema="fpline.synthetic-meters/1", world="sho.deplocal.1", periods=[
        row("sys_demo", DAY, None), row("sys_demo", MONTH, None),
        row("sys_fixed", DAY, fixed), row("sys_tracker", DAY, tracker)])


def verify_fit(data, case):
    """Independent scalar constraints for all components and every covariance entry."""
    fit = data["reconciliation"]
    a = [1, -1, -1, -1]
    x = list(map(F, case["observed_dth"]))
    v = [F(s) ** 2 for s in case["sigma_dth"]]
    total = sum(v)
    residual = sum(i * j for i, j in zip(x, a))
    if (data["level"] != "E1" or data["binding"] is not False or fit["binding"] is not False
            or data["residual_dth"] != str(residual) or data["actual_dth"] != str(x[2] + residual)
            or fit["axis_order"] != list(AXES) or fit["degrees_of_freedom"] != 1
            or fit["balance_variance_dth2"] != str(total)
            or fit["balance_sigma_floor_dth"] != "59263"
            or fit["chi_square"] != str(residual ** 2 / total)
            or abs(F(fit["chi_square"]) - F(case["chi_square"])) > F(1, 1000)
            or fit["calibration"]["fixture_sha256"] != hashlib.sha256(FIXTURE.read_bytes()).hexdigest()
            or any(len(fit["calibration"]["TOL-MEAS-01-" + name]) != 64 for name in ("ADJUSTMENT", "CHI2"))):
        return False
    for i, key in enumerate(AXES):
        delta = F(fit["adjustment_dth"][key])
        if (delta * total != -a[i] * v[i] * residual
                or abs(delta - F(case["adjustment_dth"][i])) > 1
                or F(fit["estimate_dth"][key]) != x[i] + delta
                or F(fit["sigma_dth"][key]) ** 2 != v[i]):
            return False
    cov = [[str((v[i] if i == j else 0) - a[i] * v[i] * a[j] * v[j] / total)
            for j in range(4)] for i in range(4)]
    return fit["covariance_dth2"] == cov


@contextmanager
def daemon(scratch, bins, name, plan, evidence):
    path = scratch / name
    path.mkdir(mode=0o700)
    source, sock, op = (path / n for n in ("plan.json", "s", "op"))
    source.write_bytes(encode(plan))
    evidence["plan"] = tl.blake3_file(str(source))
    proc = km._start_daemon(bins["fplined"], scratch / "data", sock, op, path / "owner", path / "ci",
                            meter_plan=(source, evidence["plan"].split(":")[1]), max_requests=200)
    try:
        yield sock, op
    finally:
        km._stop_daemon(proc)


def main():
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    inputs = {"bin:" + k: tl.blake3_file(path) for k, path in bins.items()}
    inputs.update(fixtures=tl.blake3_file(str(FIXTURE)), allocation=tl.blake3_file(str(ALLOCATION)),
                  mutation_library=tl.blake3_file(__file__),
                  registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                  tolerances=tl.blake3_file(str(ROOT / "registries/tolerances.toml")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-162", repo_root=str(ROOT), script_path=__file__, build_profile="m0,m1",
                           start_inputs=inputs, git_label=label, replay_argv=["bash", "tests/e2e/m1_fuel_retention.sh"])
    evidence = {k: inputs[k] for k in ("fixtures", "allocation", "tolerances")}
    trial = 0

    def emit(step, ok, execution=None, ms=0, refusal=None, fault=False):
        nonlocal trial
        mutation = None
        if fault:
            trial += 1
            mutation = {"library": inputs["mutation_library"], "trial": trial, "class": step,
                        "control": "meters." + step if ok else "missed"}
        log.emit(step=step, gate="KA-MEAS-01", inputs=evidence,
                 expected={"t": "bool", "v": True, "src": "spec:BD-162"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if fault else ("measured" if ok else "indeterminate"),
                 reason=None if ok else step + " failed", refusal=refusal, fault=mutation, exec_rec=execution,
                 elapsed_ms=ms, seed={"kind": "fixture", "value": "162"})

    def commit(step, readings, duplicate=False, points=POINTS, basis=BASIS):
        elapsed = 0
        replies = []
        for axis, day, value, vintage in readings:
            args = dict(point_id=points[axis], gas_day=day, qty_mantissa=str(value),
                        qty_scale=0, qty_unit="Dth", qty_basis=basis, vintage=vintage)
            if vintage:
                args["correction_reason"] = "corrected " + axis + " reading"
            rc, reply, ms = _rpc(sock, credential, "meas.vintage.commit", args)
            elapsed += ms
            env = reply["envelope"]
            if duplicate:
                ref = env.get("refusal") or {}
                ok = rc == 3 and ref.get("code") == "FPLINE-REF-108"
                emit(step, ok, ms=ms, fault=True, refusal={k: ref[k] for k in ("code", "title")} if ok else None)
                return
            data = env.get("data") or {}
            if (rc or not env.get("anchor") or data.get("vintage") != vintage
                    or data.get("point_id") != points[axis] or data.get("gas_day") != day
                    or len(data["cas_root"]) != 64):
                raise RuntimeError(step)
            replies.append(data)
        evidence["commits"] = tl.blake3_bytes(encode(replies))
        emit(step, len(replies) == len(readings) and bool(replies), ms=elapsed)
        return replies

    def check(step, test=None, *, level=None, system="sys_demo", period=DAY, use=None, error=None, anchor=None, basis=BASIS):
        client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
        words = ["prover", "lauf-posterior", "run"] if level else ["prover", "fuel", "show"]
        verb = "prover.lauf_posterior.run" if level else "prover.fuel.show"
        words += ["--system", system, "--period", period]
        for key, value in [("--level", level), ("--use", use), ("--as-of", anchor)]:
            if value:
                words += [key, value]
        rc, env, _, execution, ms = client.invoke(op, words, verb, {}, None)
        ok = env["verb"] == verb
        data = env.get("data") or {}
        ref = env.get("refusal")
        if env.get("anchor"):
            evidence["observation_anchor"] = tl.blake3_bytes(env["anchor"].encode())
        if data.get("tickets_digest"):
            evidence["tickets"] = "blake3:" + data["tickets_digest"]
        if error:
            ok = (ok and rc == error[0] and env["event"] == "refusal"
                  and ref["code"] == f"FPLINE-REF-{error[1]}" and "tickets" not in data
                  and "reconciliation" not in data and "fuel_retention" not in data)
        else:
            ok = (ok and rc == 0 and env["event"] == "result" and ref is None and env["anchor"]
                  and (not anchor or anchor == env["anchor"]) and data["system"] == system
                  and data["period"] == period and data["basis"] == basis
                  and data["evidence_class"] == "synthetic" and data["binding"] is False
                  and data["plan_digest"] == evidence["plan"].split(":")[1] and test(data))
        emit(step, ok, execution, ms, {k: ref[k] for k in ("code", "title")} if ref else None, bool(error))
        if not ok:
            raise RuntimeError(step)
        return data, env.get("anchor")

    try:
        result, execution, ms = tl.run_binary("fplined", bins["fplined"], inputs["bin:fplined"], ["--help"], str(ROOT))
        emit("candidate", result.returncode == 0 and "--meter-plan" in result.stderr, execution, ms)
        if not log.step_fail:
            if any(Path(path).name != name or not os.access(path, os.X_OK) for name, path in bins.items()):
                raise ValueError("expected executable fpline and fplined candidates")
            case = json.loads(FIXTURE.read_bytes())
            golden = json.loads(ALLOCATION.read_bytes())
            scratch = Path(tempfile.mkdtemp(prefix="fpl162-", dir="/tmp"))
            (scratch / "data").mkdir(mode=0o700)
            values = dict(zip(AXES, case["observed_dth"]))
            with daemon(scratch, bins, "initial", boundary_plan(case), evidence) as (sock, op):
                credential = json.loads(op.read_bytes())
                receipts = commit("day", [(k, DAY, v, 0) for k, v in values.items()])
                check("parity", lambda d: d["observed_dth"] == values and d["residual_dth"] == "20000"
                      and d["actual_dth"] == "140000" and d["balance_rank"] == 1
                      and len(d["unsupported_directions"]) == 5 and "reconciliation" not in d
                      and [t["source_root"] for t in d["tickets"]] == [r["cas_root"] for r in receipts], level="E0")
                wls, _ = check("wls", lambda d: verify_fit(d, case), level="E1")
                log_measurements(log, evidence, case, wls["reconciliation"])
                check("missing.month", period=MONTH, error=(3, 201))
                check("missing.tariff", lambda d: d["fuel_retention"]["basis_status"] == "missing_basis"
                      and d["fuel_retention"]["retained_dth"] is None)
                check("fixed", lambda d: d["fuel_retention"]["retained_dth"] == "172375"
                      and d["fuel_retention"]["difference_dth"] == "32375"
                      and d["fuel_retention"]["assumed_beneficiary"] == "owner", system="sys_fixed")
                tracker, _ = check("absent", lambda d: d["fuel_retention"]["assumed_position_status"] == "absent"
                                   and d["fuel_retention"]["assumed_closing_credit_dth"] is None
                                   and d["residual_dth"] == "20000", system="sys_tracker")
                for field, code in [("vintage", 141), ("tolerance", 187)]:
                    args = dict(system="sys_demo", period=DAY, level="E1")
                    args[field] = "0"
                    rc, rep, ms = _rpc(sock, credential, "prover.lauf_posterior.run", args)
                    ref = rep["envelope"].get("refusal") or {}
                    ok = rc == 3 and ref.get("code") == f"FPLINE-REF-{code}"
                    emit("override." + field, ok, ms=ms, fault=True,
                         refusal={k: ref[k] for k in ("code", "title")} if ok else None)
                for name, level, use, error in [("attribute.e0", "E0", "attribute", (3, 104)),
                                                 ("attribute.e1", "E1", "attribute", (3, 104)),
                                                 ("allocate", "E1", "allocate", (3, 144)),
                                                 ("adjust", "E1", "adjust", (3, 146)),
                                                 ("sealed", "E1", "sealed", (7, 650)),
                                                 ("level", "E2", None, (2, 201))]:
                    check(name, level=level, use=use, error=error)
                commit("month.readings", [(k, f"{MONTH}-{day:02}", v, 0)
                                          for day in range(2, 29) for k, v in values.items()])
                check("month", lambda d: len(d["tickets"]) == 112 and d["residual_dth"] == "560000"
                      and d["observed_dth"] == {k: str(int(v) * 28) for k, v in values.items()}, period=MONTH)
                neutral = commit("neutral.readings", [(k, DAY, v, 0) for k, v in zip(AXES, (100, 97, 2, 1))],
                                 points=NEUTRAL, basis="BTU-IT")
            position = dict(tickets_digest=tracker["tickets_digest"], opening_credit="10", settled_credit="3",
                            true_up=dict(reference="tup_synthetic", dth="-10"))
            pinned = boundary_plan(case, position)
            pinned["periods"].append(neutral_period(neutral[0]["cas_root"]))
            evidence["neutral"] = tl.blake3_bytes(encode(pinned["periods"][-1]["neutral"]))
            evidence["true_up"] = tl.blake3_bytes(encode(position["true_up"]))
            stale = boundary_plan(case, dict(position, tickets_digest=tracker["tickets"][0]["source_root"]))
            with daemon(scratch, bins, "stale", stale, evidence) as (sock, op):
                check("same.close.stale", lambda d: d["tickets_digest"] == tracker["tickets_digest"]
                      and d["residual_dth"] == "20000" and d["fuel_retention"]["assumed_position_status"] == "stale"
                      and d["fuel_retention"]["assumed_closing_credit_dth"] is None, system="sys_tracker")
            neutral_args = dict(system="sys_SYS-GAS-1", basis="BTU-IT")
            wrong = json.loads(encode(pinned))
            b, a = wrong["periods"][-1]["neutral"][0]["pda"]["members"]
            b["weight"], a["weight"] = a["weight"], b["weight"]
            with daemon(scratch, bins, "wrong", wrong, evidence) as (sock, op):
                check("neutral.wrong_split", error=(3, 101), **neutral_args)
            a["weight"] = "1/5"
            with daemon(scratch, bins, "shares", wrong, evidence) as (sock, op):
                check("neutral.invalid_shares", error=(3, 145), **neutral_args)
            with daemon(scratch, bins, "pinned", pinned, evidence) as (sock, op):
                credential = json.loads(op.read_bytes())

                def bound(data):
                    citation = data["tickets"][0]["neutral"]
                    return (data["residual_dth"] == "0" and citation["measurement"] == "ms_pt100_20250201_v1"
                            and sorted(citation["allocations"]) == ["alc_pt100_shipa_60", "alc_pt100_shipb_40"]
                            and len(citation["schedules"]) == 2
                            and verify_pda(citation, golden, []))

                baseline, initial = check("neutral", bound, **neutral_args)
                initial_pda = baseline["tickets"][0]["neutral"]["pda"]
                same = commit("neutral.correction", [("receipts", DAY, 100, 1)], points=NEUTRAL, basis="BTU-IT")
                check("neutral.stale", error=(6, 561), **neutral_args)
                check("neutral.asof", bound, anchor=initial, **neutral_args)
                original, cut = check("present", lambda d: d["fuel_retention"]["assumed_position_status"] == "present"
                                      and d["tickets_digest"] == tracker["tickets_digest"] and d["residual_dth"] == "20000"
                                      and d["fuel_retention"]["assumed_closing_credit_dth"] == "7"
                                      and d["fuel_retention"]["true_up_posted"] is None
                                      and d["fuel_retention"]["tracker_balance_dth"] is None, system="sys_tracker")
                commit("duplicate", [("deliveries", DAY, "9890000", 0)], duplicate=True)
                commit("correction", [("deliveries", DAY, "9890000", 1)])
                check("negative", lambda d: d["screen"] == "measurement-dominated"
                      and d["residual_dth"] == "-20000" and d["actual_dth"] == "100000"
                      and d["investigation"].startswith("inv_") and "gain" not in encode(d).decode(), level="E1")
                corrected, _ = check("stale", lambda d: d["tickets_digest"] != position["tickets_digest"]
                                     and d["tickets"][1]["vintage"] == 1
                                     and d["fuel_retention"]["assumed_position_status"] == "stale"
                                     and d["fuel_retention"]["assumed_closing_credit_dth"] is None, system="sys_tracker")
                check("asof", lambda d: encode(original) == encode(d), system="sys_tracker", anchor=cut)
            with daemon(scratch, bins, "replay", pinned, evidence) as (sock, op):
                check("restart", lambda d: encode(corrected) == encode(d), system="sys_tracker")
                credential = json.loads(op.read_bytes())
                later = commit("neutral.vintages", [("receipts", DAY, 96, 2), ("receipts", DAY, 104, 3)],
                               points=NEUTRAL, basis="BTU-IT")
            roots = [c["cas_root"] for c in same + later]
            pinned["periods"][-1]["neutral"][0]["pda"]["correction_roots"] = roots[::-1]
            with daemon(scratch, bins, "order", pinned, evidence) as (sock, op):
                check("neutral.stale_chain", error=(6, 561), **neutral_args)
            pinned["periods"][-1]["neutral"][0]["pda"]["correction_roots"] = roots
            evidence["neutral"] = tl.blake3_bytes(encode(pinned["periods"][-1]["neutral"]))
            with daemon(scratch, bins, "ppa", pinned, evidence) as (sock, op):
                result, _ = check("neutral.ppa", lambda d: d["residual_dth"] == "4"
                                  and verify_pda(d["tickets"][0]["neutral"], golden, roots, initial_pda), **neutral_args)
                check("neutral.original", bound, anchor=initial, **neutral_args)
            with daemon(scratch, bins, "recover", pinned, evidence) as (sock, op):
                check("neutral.restart", lambda d: encode(result) == encode(d), **neutral_args)
    except (OSError, ValueError, KeyError, TypeError, IndexError, RuntimeError, AttributeError,
            ZeroDivisionError, subprocess.SubprocessError) as error:
        print(f"meter replay failed ({type(error).__name__}) after {len(log.records)} records", file=sys.stderr)
        if not log.step_fail:
            emit("incomplete", False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
