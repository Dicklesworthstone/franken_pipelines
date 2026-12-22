"""Check BD-1008 by exact independent arithmetic and a compiled tariff probe."""
from copy import deepcopy
from fractions import Fraction as F
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import cargo_parent
import testlog_v1 as tl

root = Path.cwd()
fixture = root / "fixtures/tariff/compressor_capture_1008.json"
script = root / "tests/e2e/bd_1008.sh"
refusals = {"FPLINE-REF-108": "EditNotSupersede", "FPLINE-REF-180": "BasisMismatch",
            "FPLINE-REF-286": "ValueWithoutCapture", "FPLINE-REF-704": "NegotiatedFormulaUnauthorized"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def compiled_reader():
    # Cargo supplies its own executable and its independently computed digest.
    # The manual smoke path accepts only the documented always-failing probe.
    if "BD1008_PROBE" not in os.environ:
        require(os.environ.get("XTASK_BIN") == "/usr/bin/false", "run through Cargo")
        return "/usr/bin/false", tl.blake3_file("/usr/bin/false")
    path = cargo_parent.executable()
    require(path == Path(os.environ["BD1008_PROBE"]) and path.is_file()
            and path.name.startswith("e2e_bd_1008-") and cargo_parent.profile_dir(path),
            "expected the Cargo integration test binary")
    digest = tl.blake3_file(str(path))
    require(digest == os.environ["BD1008_PROBE_DIGEST"], "unexpected reader executable")
    return str(path), digest


def unique(pairs):
    require(len(dict(pairs)) == len(pairs), "duplicate source field")
    return dict(pairs)


def check_answer(row, arms, scope):
    """Independent source reconciliation. Use changes in supplier purchases."""
    name, rule, price = row["id"], row["rule"], row["approved_cents_per_dth"]
    require(row["synthetic"] is True and row["effective"] == scope["day"], name)
    if rule is None or price is None:
        expected = ({"refused": "clause", "code": "FPLINE-REF-286"} if rule is None
                    else {"refused": "price", "code": "FPLINE-REF-704"})
        require(row["expected"] == expected and "credits_dth" not in row, name)
        return expected
    base, new = arms["baseline"], arms[row["arm"]]
    before, after = F(base["receipts"]), F(new["receipts"])
    saved, par = before - after, F(row["parameter"])
    recovery = due = credit = F(0)
    if rule == "tracker_with_true_up":
        require(par == F(base["fuel"]), name)
        # The provisional bill stays fixed. Settle a shortfall on the
        # bill and return only excess collections as a separate credit.
        eligible = F(new["fuel"])
        due = par - eligible
        recovery = max(eligible - par, F(0))
        credit = max(due, F(0))
        require(par + recovery - credit == eligible and not (credit and recovery), name)
    elif rule == "fixed_retention":
        recovery = after * par - before * par
    else:
        require(rule == "contract_fixed", name)
        credit = saved * (1 - par)
    require(row["billed_recovery_delta_dth"] == str(recovery)
            and row["credits_dth"] == ([str(credit)] if credit else []), name)
    shipper = credit - recovery
    owner = saved - shipper
    cost = F(scope["owner_cost_cents"])
    net = owner * F(price) - cost
    value = shipper * F(price)
    expected = dict(saved_dth=str(saved), recovery_delta_dth=str(recovery), tracker_due_dth=str(due),
                    credit_dth=str(credit), owner_dth=str(owner), shipper_dth=str(shipper),
                    owner_net_cents=str(round(net)), shipper_value_cents=str(round(value)),
                    preferred="intervention" if net > 0 else "baseline" if net < 0 else "tie")
    require(row["expected"] == expected, name + " independent derivation")
    # The fixed share applies to all gas saved. Only the retained gas can
    # fund the action under the actual clause. This fixture has positive cost.
    require(cost > 0, name + " single-period cost")
    gross = saved * F(price)
    return dict(expected, exact_owner_net_cents=str(net), exact_shipper_value_cents=str(value),
                break_even_price=str(cost / owner) if owner > 0 else "unreachable",
                break_even_fixed_share=str(cost / gross) if gross >= cost else "unreachable")


def near_break_even_cases(terms):
    """Every owner net here rounds to zero. None is a tie."""
    # In order, vary the shared price by 1/10, full price by 1/20 and
    # owner share by 1/8000. The absolute margins are 3/8, 1/2 and 1/2 cent.
    for name, share, price, owner, credit, value, preferred in [
        ("shared_price_below", "3/8", "3999/10", "15/4", "25/4", "2499", "baseline"),
        ("shared_price_above", "3/8", "4001/10", "15/4", "25/4", "2501", "intervention"),
        ("full_price_below", "1", "2999/20", "10", "0", "0", "baseline"),
        ("full_price_above", "1", "3001/20", "10", "0", "0", "intervention"),
        ("capture_below", "2999/8000", "400", "2999/800", "5001/800", "2500", "baseline"),
        ("capture_above", "3001/8000", "400", "3001/800", "4999/800", "2500", "intervention"),
    ]:
        expected = {
            "saved_dth": "10", "recovery_delta_dth": "0", "tracker_due_dth": "0",
            "credit_dth": credit, "owner_dth": owner, "shipper_dth": credit,
            "owner_net_cents": "0", "shipper_value_cents": value, "preferred": preferred,
        }
        yield dict(terms["share_tie"], id=name, parameter=share, approved_cents_per_dth=price,
                   credits_dth=[] if credit == "0" else [credit], expected=expected)


def settlement_cases(terms):
    """Cross the frozen clauses with the same no-change and higher-use arms."""
    # An extra 10 Dth costs 4000 cents. Under retention, 10/11 Dth
    # is billed and the owner bears 100/11 Dth plus the 1500 cent cost.
    for clause, arm, saved, bill, due, owner, shipper, net, value in [
        ("tracker", "worse", "-10", "10", "-10", "0", "-10", "-1500", "-4000"),
        ("tracker", "baseline", "0", "0", "0", "0", "0", "-1500", "0"),
        ("retention", "worse", "-10", "10/11", "0", "-100/11", "-10/11", "-5136", "-364"),
        ("retention", "baseline", "0", "0", "0", "0", "0", "-1500", "0"),
    ]:
        expected = dict(saved_dth=saved, recovery_delta_dth=bill, tracker_due_dth=due, credit_dth="0",
                        owner_dth=owner, shipper_dth=shipper, owner_net_cents=net,
                        shipper_value_cents=value, preferred="baseline")
        yield dict(terms[clause], id=clause + "_" + arm, arm=arm, billed_recovery_delta_dth=bill,
                   credits_dth=[], expected=expected)


def cases(source):
    scope, arms = source["scope"], source["arms"]
    require(scope["synthetic"] is True and scope["day"] == "2026-02-01"
            and scope["end_exclusive"] == "2026-02-02" and scope["owner_cost_cents"] == "1500", "scope")
    for key, fuel in (("baseline", 100), ("save", 90), ("worse", 110)):
        arm = arms[key]
        require(arm["synthetic"] is True and arm["quality"] == "dry-1" and arm["service"] == "firm-1"
                and arm["opening"] == arm["closing"] == "50" and arm["other_loss"] == "0"
                and F(arm["fuel"]) == fuel and F(arm["delivered"]) == 1000
                and F(arm["receipts"]) == 1000 + fuel, key)
    terms = {row["id"]: row for row in source["cases"]}
    require(len(terms) == len(source["cases"]) == 13, "frozen case coverage")
    saved = {}
    for original in [*source["cases"], *settlement_cases(terms), *near_break_even_cases(terms)]:
        expected = check_answer(original, arms, scope)
        row = original.copy()
        name = row["id"]
        row.pop("expected")
        require(name not in saved, name)
        saved[name] = dict(schema=source["schema"], scope=scope, arms=arms, case=row)
        yield name, saved[name], expected
    require(len(saved) == 23, "case coverage")
    for name, target, field, code in [
        ("sign", "retention", "recovery", "108"), ("duplicate", "tracker", "credit", "108"),
        ("shift", "fixed", "effective", "180"), ("imbalance", "tracker", "residual", "180"),
        ("inventory", "fixed", "comparison", "180"), ("quality", "fixed", "comparison", "180"),
        ("scope", "fixed", "source", "180"),
    ]:
        wrong = deepcopy(saved[target])
        row, action = wrong["case"], wrong["arms"]["save"]
        if name == "sign":
            row["billed_recovery_delta_dth"] = "10/11"
        elif name == "duplicate":
            row["credits_dth"].append("10")
        elif name == "shift":
            row["effective"] = "2026-02-02"
        elif name == "imbalance":
            action["receipts"] = "1100"
        elif name == "inventory":
            action.update(closing="40", receipts="1080")
        elif name == "quality":
            action["quality"] = "wet-1"
        else:
            row["synthetic"] = False
        yield name, wrong, dict(refused=field, code="FPLINE-REF-" + code)
    for name, arm, bill, credits, field in [
        # Same net as a 10 Dth charge, wrong settlement route.
        ("misclassified", "worse", "0", ["-10"], "recovery"),
        ("reversed_debit", "worse", "-10", [], "recovery"),
        ("double_debit", "worse", "10", ["-10"], "credit"),
        ("zero_credit", "baseline", "0", ["0"], "credit"),
    ]:
        wrong = deepcopy(saved["tracker_" + arm])
        wrong["case"].update(billed_recovery_delta_dth=bill, credits_dth=credits)
        yield name, wrong, dict(refused=field, code="FPLINE-REF-108")


raw = fixture.read_bytes()
entries = list(cases(json.loads(raw, object_pairs_hook=unique)))
probe, probe_digest = compiled_reader()
pins = dict(registry=tl.blake3_file(str(root / "registries/gates.toml")),
            stack_lock=tl.blake3_file(str(root / "franken-stack.lock")),
            fixtures=tl.blake3_bytes(raw), oracle=tl.blake3_file(__file__), wrapper=tl.blake3_file(str(script)))
pins["cargo_parent"] = tl.blake3_file(cargo_parent.__file__)
pins["bin:tariff"] = probe_digest
label, pins["commit"] = tl.commit_digest(str(root), list(pins.values()))
log = tl.TestlogWriter("BD-1008", str(root), str(script), "integration", pins, label,
                       replay_argv=["bash", "tests/e2e/bd_1008.sh"])
cmd = [probe, "--ignored", "--exact", "read_compressor_case", "--nocapture", "--test-threads=1"]
for step, src, expected in entries:
    packet = json.dumps(src, sort_keys=True, separators=(",", ":")).encode()
    started = time.monotonic_ns()
    run = subprocess.run(cmd, input=packet, capture_output=True, timeout=30, check=False)
    elapsed = (time.monotonic_ns() - started) / 1e6
    code = run.returncode
    marker = b"BD1008_JSON:"
    lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    got = (json.loads(lines[0], object_pairs_hook=unique) if code == 0 and len(lines) == 1
           else dict(exit=code, replies=len(lines)))
    ok = got == expected and code == 0
    refusal = None
    if got.get("code") in refusals:
        refusal = dict(code=got["code"], title=refusals[got["code"]])
    execution = dict(bin="tariff", bin_digest=pins["bin:tariff"], argv=cmd, env={},
                     exit=code if code >= 0 else None, signal=-code if code < 0 else None,
                     outcome="exit_no_envelope" if code >= 0 else "signal", envelope_digest=None,
                     envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
    log.emit(step=step, inputs=dict(pins, packet=tl.blake3_bytes(packet)), seed=dict(kind="lab", value="0"),
             expected=dict(tl.capture_typed_value(expected), src="spec:BD-1008"),
             observed=tl.capture_typed_value(got), cmp_op="eq", verdict="PASS" if ok else "FAIL",
             decision="refused" if refusal else "accepted" if ok else "none",
             reason=None if ok else "wrong_compressor_result", refusal=refusal, fault=None,
             exec_rec=execution, elapsed_ms=elapsed)
out = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
    prefix="bd1008-", dir=os.environ.get("BIG_SCRATCH"))) / "capture.ndjson")
report = log.finish_and_write(out)
print(json.dumps({k: str(v) for k, v in report.items()}))
sys.exit(int(report["verdict"] != "PASS"))
