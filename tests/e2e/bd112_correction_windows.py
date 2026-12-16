"""BD-112 fixture producer. No integrated BD-143 close or real tariff claim."""
import calendar
from contextlib import contextmanager
from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from contexts_meas_ep import _rpc
import keys_m0_matrix as km
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "fixtures/tariff/fix_core_11_12m.json"
AXES = ("receipts", "deliveries", "fuel", "inventory_change")
BASIS = "dry_60F_14.73psia"
MONTH = "PM2027-03"
DAY = "2027-03-01"
V0 = "clm_mar_v0"


def encode(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()


def plan(case):
    periods, windows = [], []
    for month, at, _, _ in case["months"]:
        periods.append(dict(system="sys_clock", period=month[2:] + "-01", basis=BASIS,
                            points={axis: f"pt_syn_PT-{100 + i}" for i, axis in enumerate(AXES)},
                            sigma_dth=None, assumed_tariff=None))
        for i in range(4):
            windows.append(dict(point=f"PT-{100+i}", period=month, scope="CTR-42", as_of=at,
                                verified_until=1854021600, tariff=case["tariff"]))
    periods.extend([dict(p, period=p["period"][:7]) for p in periods])
    # Independent controls use different physical points in the same March world.
    periods.append(dict(system="sys_controls", period=DAY, basis=BASIS,
                        points={axis: f"pt_syn_PT-{200 + i}" for i, axis in enumerate(AXES)},
                        sigma_dth=None, assumed_tariff=None))
    _, at, cutoff, _ = case["months"][2]
    for i in range(4):
        windows.append(dict(point=f"PT-{200+i}", period=MONTH, scope="CTR-42",
                            as_of=cutoff if i == 0 else at, verified_until=at if i == 1 else 1854021600,
                            tariff=(None if i == 2 else dict(case["tariff"], id="ambiguous", boundary="unresolved")
                                    if i == 3 else case["tariff"])))
    return dict(schema="fpline.synthetic-meters/1", world=case["world"], periods=periods, correction_windows=windows)


def matches_window(w, row):
    _, at, submit, rebuttal = row
    return (w["as_of"] == at and w["freshness"] == "current" and w["finality"] == "provisional"
            and w["governing_rule"].startswith("lf_") and w["boundary"] == "gas-day-cct"
            and w["deadlines"] == dict(submit_before=submit, rebuttal_before=rebuttal))


def matches_ticket(ticket, row, vintage, value):
    return (ticket["day"] == row[0][2:] + "-01" and ticket["point"] == "pt_syn_PT-100"
            and ticket["vintage"] == vintage and ticket["dth"] == str(value)
            and matches_window(ticket["correction_window"], row))


def days_in(period):
    year, month = map(int, period.split("-"))
    return range(1, calendar.monthrange(year, month)[1] + 1)


def matches_close(booked, shown, row, quantities, ticket_cut):
    period = row[0][2:]
    # This fixture uses the 09:00 CCT boundary, always on the same UTC date.
    last_day = datetime.fromtimestamp(row[2], timezone.utc).date() - timedelta(days=1)
    days = days_in(period)
    windows = booked["windows"]
    if not (booked["settlement_status"] == "provisional" and booked["production_month"] == row[0]
            and booked["ticket_cut"] == ticket_cut and booked["seq"] == ticket_cut + 1
            and booked["correction_deadline"] == last_day.isoformat() and booked["ob_close_recorded"]
            and len(windows) == len(AXES) and all(matches_window(w, row) for w in windows.values())
            and booked["tickets_digest"] == shown["tickets_digest"] and len(booked["tickets_digest"]) == 64
            and len(shown["tickets"]) == len(days) * len(AXES)):
        return False
    for n, ticket in enumerate(shown["tickets"]):
        day, axis = divmod(n, len(AXES))
        point = f"PT-{100+axis}"
        w = ticket["correction_window"]
        if not (ticket["day"] == f"{period}-{day+1:02}" and ticket["axis"] == AXES[axis]
                and ticket["point"] == "pt_syn_" + point and ticket["vintage"] == 0
                and ticket["dth"] == str(quantities[axis]) and matches_window(w, row)
                and w["window_pin"] == windows[point]["window_pin"]
                and w["governing_rule"] == windows[point]["governing_rule"]):
            return False
    return True


def exact_history(rows, values, original):
    ordered = sorted(rows, key=lambda r: r["vintage"])
    return (len(ordered) == len(values) and ordered[0]["record_digest"] == original
            and len({r["record_digest"] for r in ordered}) == len(ordered)
            and all(r["vintage"] == i and r["qty_mantissa"] == str(value)
                    and r["superseded_by"] == (i+1 if i+1 < len(values) else None)
                    for i, (r, value) in enumerate(zip(ordered, values))))


@contextmanager
def daemon(scratch, run, bins, world, pin, *, data="data"):
    path = scratch / run
    path.mkdir(mode=0o700)
    sock, op, owner = path / "s", path / "op", path / "owner"
    proc = km._start_daemon(bins["fplined"], scratch / data, sock, op, owner, path / "ci",
                            meter_plan=(scratch / "plan", pin), simulation_world=world, max_requests=400)
    try:
        yield sock, op, owner
    finally:
        km._stop_daemon(proc)


def main():
    bins = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    inputs = {"bin:" + k: tl.blake3_file(path) for k, path in bins.items()}
    inputs.update(fixtures=tl.blake3_file(str(FIXTURE)), mutation_library=tl.blake3_file(__file__),
                  registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-112", repo_root=str(ROOT), script_path=__file__, build_profile="m0,m1",
                           start_inputs=inputs, git_label=label,
                           replay_argv=["bash", "tests/e2e/bd112_correction_windows.sh"])
    evidence = {"fixtures": inputs["fixtures"], "scope": tl.blake3_bytes(b"fixture producer only")}
    trial = 0

    def emit(step, ok, execution=None, ms=0, refusal=None):
        nonlocal trial
        mutation = None
        if refusal:
            trial += 1
            mutation = {"library": inputs["mutation_library"], "trial": trial, "class": step,
                        "control": "window." + step if ok else "missed"}
        log.emit(step=step, gate="GATE-CORE-11", inputs=dict(evidence),
                 expected={"t": "bool", "v": True, "src": "spec:BD-112"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if refusal else ("measured" if ok else "indeterminate"),
                 reason=None if ok else step + " failed", refusal=refusal, fault=mutation, exec_rec=execution,
                 elapsed_ms=ms, seed={"kind": "fixture", "value": "112"})
        if not ok and step != "incomplete":
            raise RuntimeError(step)

    def rpc(verb, args, error=None, step=None):
        rc, reply, ms = _rpc(sock, credential, verb, args)
        env = reply["envelope"]
        if error:
            ref = env.get("refusal") or {}
            ok = rc == error[0] and ref.get("code") == f"FPLINE-REF-{error[1]}"
            emit(step, ok, ms=ms, refusal={k: ref[k] for k in ("code", "title")} if ok else None)
        elif rc or env["event"] != "result":
            raise RuntimeError(step or verb)
        return env.get("data") or {}

    def stage(point, value, v, claim, day=DAY):
        args = dict(point_id="pt_syn_" + point, gas_day=day, claim_id=claim, qty_mantissa=str(value),
                    qty_scale=0, qty_unit="Dth", qty_basis=BASIS, vintage=v)
        if v:
            args["correction_reason"] = "new meter reading"
        result = rpc("meas.vintage.commit", args)
        if result["claim_id"] != claim or result["status"] != ("reserved" if v else "committed"):
            raise RuntimeError("unexpected measurement admission")
        return result

    def view(step, row, vintage, value, anchor=None):
        words = ["prover", "fuel", "show", "--system", "sys_clock", "--period", row[0][2:] + "-01"]
        if anchor:
            words.extend(["--as-of", anchor])
        rc, env, _, execution, ms = client.invoke(op, words, "prover.fuel.show", {}, None)
        data = env.get("data") or {}
        emit(step, rc == 0 and env["anchor"] and (not anchor or env["anchor"] == anchor)
             and data["evidence_class"] == "synthetic" and len(data["tickets"]) == 4
             and matches_ticket(data["tickets"][0], row, vintage, value), execution, ms)
        return data, env["anchor"]

    def fill_month(period, start=1):
        for day in days_in(period):
            if day >= start:
                for i, value in enumerate(quantities):
                    stage(f"PT-{100+i}", value, 0, f"clm_day{day}_axis{i}", f"{period}-{day:02}")

    def close_month(step, row, cut):
        period = row[0][2:]
        receipt = rpc("meas.close.commit", dict(close, period=period))
        shown = rpc("prover.fuel.show", dict(system="sys_clock", period=period))
        evidence["monthly_close"] = tl.blake3_bytes(encode([receipt, shown]))
        emit(step, matches_close(receipt, shown, row, quantities, cut))
        return receipt

    def history():
        log_data = rpc("log.show", {"context": "CELL-MEAS", "limit": 100})
        receipts = list(log_data["batches"])
        cursor = log_data["next_cursor"]
        while cursor:
            page = rpc("log.show", {"cursor": cursor, "limit": 100})
            if not page["batches"] or page["pinned_max_seq"] != log_data["pinned_max_seq"]:
                raise RuntimeError("unstable measurement cut")
            receipts.extend(page["batches"])
            cursor = page["next_cursor"]
        if [b["seq"] for b in receipts] != list(range(1, log_data["pinned_max_seq"] + 1)):
            raise RuntimeError("missing receipts")
        rows = rpc("meas.vintage.query", dict(point_id="pt_syn_PT-100", gas_day=DAY, include_superseded=True))["rows"]
        evidence["history"] = tl.blake3_bytes(encode([receipts, rows]))
        return receipts, rows

    def duties(anchor=None):
        data = rpc("obligation.list", {"as_of": anchor} if anchor else {})
        if not data["conservation_verified"]:
            raise RuntimeError("OB-PPA conservation")
        return {r["subject"]: r for r in data["obligations"] if r["kind"] == "OB-PPA"}

    def prepare(step, source, predecessor, expected=None, point="PT-100", gen=0, error=None,
                check=False, user=None, delta=None):
        action = "check" if check else "prepare"
        words = ["prover", "ppa", action, "--point-or-meter", point, "--production-month", MONTH,
                 "--source-vintage", source, "--expect-predecessor", predecessor]
        key = None if check else f"fpline1:{world}:ppa:CTR-42:{point}.{source}:{MONTH}:g{gen}"
        rc, env, _, execution, ms = client.invoke(user or op, words, "prover.ppa." + action, {}, key)
        data, ref = env.get("data") or {}, env.get("refusal") or {}
        if error:
            ok = rc == error[0] and ref.get("code") == f"FPLINE-REF-{error[1]}"
        else:
            ok = (rc == 0 and data["status"] == expected and data["source_vintage"] == source
                  and data["expect_predecessor"] == predecessor and data["gas_day"] == DAY
                  and data["production_month"] == MONTH and data["ppa_ref"].startswith("ppa_")
                  and (not check or (data["ready"] and data["preconditions"] and data["witnesses"]))
                  and (delta is None or data["delta_dth"] == str(delta)))
        emit(step, ok, execution, ms, {k: ref[k] for k in ("code", "title")} if ref else None)
        return data

    try:
        result, execution, ms = tl.run_binary("fplined", bins["fplined"], inputs["bin:fplined"], ["--help"], str(ROOT))
        emit("candidate", result.returncode == 0 and "--simulation-world" in result.stderr, execution, ms)
        if any(Path(path).name != name or not os.access(path, os.X_OK) for name, path in bins.items()):
            raise ValueError("expected executable fpline and fplined candidates")
        case = json.loads(FIXTURE.read_bytes())
        world, months = case["world"], case["months"]
        values, delta = case["readings_dth"], case["expected_delta_dth"]
        quantities = (values[0], 14500000, 170000, 0)
        scratch = Path(tempfile.mkdtemp(prefix="fpl112-", dir="/tmp"))
        (scratch / "data").mkdir(mode=0o700)
        (scratch / "plan").write_bytes(encode(plan(case)))
        evidence["plan"] = tl.blake3_file(str(scratch / "plan"))
        pin = evidence["plan"].split(":")[1]
        with daemon(scratch, "first", bins, world, pin) as (sock, op, owner):
            credential = json.loads(op.read_bytes())
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            for idx, row in enumerate(months, 1):
                for i, value in enumerate(quantities):
                    claim = V0 if (idx, i) == (3, 0) else f"clm_pm{idx}_axis{i}"
                    stage(f"PT-{100+i}", value, 0, claim, row[0][2:] + "-01")
                statement, anchor = view(f"fixture.month.{idx:02}", row, 0, values[0])
                if idx == 3:
                    original, original_anchor = statement, anchor
            close = dict(system="sys_clock", period="2027-03", title_status="closed", imbalance_mantissa="0")
            rpc("meas.close.commit", close, (3, 201), "incomplete.month")
            fill_month("2027-03", start=2)
            rpc("meas.close.commit", dict(close, correction_deadline="2027-12-31"), (3, 201), "override.deadline")
            rpc("meas.close.commit", dict(close, settlement_status="finalized"), (3, 201), "unearned.final")
            booked = close_month("monthly.close", months[2], 168)
            initial, rows = history()
            original_digest = rows[0]["record_digest"]
            emit("original", len(initial) == 169 and exact_history(rows, values[:1], original_digest))
            first = stage("PT-100", values[1], 1, "clm_mar_v1")
            stage("PT-100", 15000000, 1, "clm_race")
            stage("PT-100", 15001000, 1, "clm_loser")
            reserved = history()
            pending = rpc("prover.fuel.show", dict(system="sys_clock", period="2027-03"))
            emit("physical.pin", pending["tickets_digest"] == booked["tickets_digest"]
                 and pending["tickets"][0]["correction_window"]["open_corrections"] == 3)
            emit("reserved", reserved[1] == rows and duties()["clm_mar_v1"]["due_label"] == "exclusive-unix:1822399200")
            prepare("wrong.role", "clm_mar_v1", V0, user=owner, error=(7, 306))
            prepare("check", "clm_mar_v1", V0, "checked", check=True, delta=delta[0])
            emit("read.only", history() == reserved)
            race = prepare("competing", "clm_race", V0, "prepared")
            one = prepare("prepare.first", "clm_mar_v1", V0, "prepared", delta=delta[0])
            emit("pending", history()[1] == rows and one["cas_root"] == first["cas_root"])
            commit = rpc("meas.vintage.commit", {"ppa_ref": one["ppa_ref"]})
            before = history()
            emit("adopt.first", commit["status"] == "adopted" and commit["delta_dth"] == str(delta[0])
                 and exact_history(before[1], values[:2], original_digest))
            rpc("meas.vintage.commit", {"ppa_ref": race["ppa_ref"]}, (6, 561), "stale.adopt")
            prepare("stale.prepare", "clm_loser", V0, error=(6, 561))
            prepare("conflict", "clm_mar_v1", "clm_race", error=(6, 560))
            stage("PT-100", values[1], 1, "clm_mar_v1")
            again = rpc("meas.vintage.commit", {"ppa_ref": one["ppa_ref"]})
            emit("duplicate", again["status"] == "already_adopted" and history() == before)
            stage("PT-100", values[2], 2, "clm_mar_v2")
            two = prepare("prepare.second", "clm_mar_v2", "clm_mar_v1", "prepared", delta=delta[1])
        with daemon(scratch, "restart", bins, world, pin) as (sock, op, owner):
            credential = json.loads(op.read_bytes())
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])
            adopted = rpc("meas.vintage.commit", {"ppa_ref": two["ppa_ref"]})
            end = history()
            updated = rpc("prover.fuel.show", dict(system="sys_clock", period="2027-03"))
            emit("adopt.second", adopted["status"] == "adopted" and adopted["delta_dth"] == str(delta[1])
                 and updated["tickets_digest"] != booked["tickets_digest"]
                 and len(end[0]) == len(before[0])+3 and end[0][:len(before[0])] == before[0]
                 and exact_history(end[1], values, original_digest))
            for gen, label in enumerate(("same.key", "fresh.key")):
                replay = prepare(label, "clm_mar_v1", V0, "already_prepared", gen=gen, delta=delta[0])
                emit(label + ".receipts", replay == dict(one, status="already_prepared") and history() == end)
            view("latest", months[2], 2, values[2])
            previous, _ = view("retained", months[2], 0, values[0], original_anchor)
            emit("historical", previous == original and not duties(original_anchor))
            for i, (label, error) in enumerate([("late", (3, 142)), ("expired", (3, 206)),
                                                ("missing", (3, 201)), ("ambiguous", (3, 201))]):
                point, base, source = f"PT-{200+i}", f"clm_{label}_base", f"clm_{label}"
                stage(point, 1000, 0, base)
                staged = stage(point, 1001, 1, source)
                if label == "missing":
                    w = staged["correction_window"]
                    emit("assumed", w["basis"] == "Assumed" and w["deadlines"] is None
                         and w["sensitivity_gas_day"]["submit_before"] == 1822399200)
                prepare(label, source, base, point=point, error=error)
                if label == "late":
                    prior = history()
                    prepare("late.repeat", source, base, point=point, error=error)
                    emit("dispute", history() == prior and duties()[source]["automaton_state"] == "disputed")
            rpc("prover.fuel.show", dict(system="sys_controls", period=DAY), (3, 206), "dependent.expired")
            ledger = duties()
            emit("settlement.blocked", all(ledger[k]["automaton_state"] == "committed" for k in ("clm_mar_v1", "clm_mar_v2"))
                 and ledger["clm_race"]["state"] == "open" and ledger["clm_missing"]["state"] == "open")
        # Each remaining case starts from a fresh store so the expected sequence
        # is exactly the number of measured point-days, even in February.
        for idx, row in enumerate(months, 1):
            if row[0] == MONTH:
                continue
            name = f"month{idx:02}"
            (scratch / name).mkdir(mode=0o700)
            with daemon(scratch, name + "-run", bins, world, pin, data=name) as (sock, op, owner):
                credential = json.loads(op.read_bytes())
                fill_month(row[0][2:])
                close_month(f"monthly.close.{idx:02}", row, len(days_in(row[0][2:])) * len(AXES))
    except (OSError, ValueError, KeyError, TypeError, IndexError, RuntimeError, AttributeError,
            subprocess.SubprocessError) as error:
        print(f"correction fixture failed ({type(error).__name__}) after {len(log.records)} records", file=sys.stderr)
        if not log.step_fail:
            emit("incomplete", False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
