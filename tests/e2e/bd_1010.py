"""BD-1010. Source-cents oracle for signed service months. No signed bytes in logs."""
import calendar
import json
import os
import subprocess
import sys
import tempfile
import time
from copy import deepcopy
from fractions import Fraction
from pathlib import Path

import cargo_parent
import bd142_transport as transport
import testlog_v1 as tl
from bd142_books import (
    FIXTURE,
    PIN,
    ROOT,
    VECTORS,
    VECTORS_PIN,
    approve,
    capital_package,
    encode,
    oracle_fold,
    package,
    regulatory_package,
)


def reader():
    if "BD1010_PROBE" not in os.environ:
        if os.environ.get("XTASK_BIN") != "/usr/bin/false":
            raise ValueError("use the owning Cargo test")
        return "/usr/bin/false", tl.blake3_file("/usr/bin/false")
    path = cargo_parent.executable()
    pin = tl.blake3_file(str(path))
    if (path != Path(os.environ["BD1010_PROBE"]) or not path.name.startswith("e2e_bd_1010-")
            or not cargo_parent.profile_dir(path) or pin != "blake3:" + os.environ["BD1010_PROBE_DIGEST"]):
        raise ValueError("unbound reader")
    return str(path), pin


def operating_entries(vintage):
    """Independently post the March maintenance orders, bill, time cards and optional levy."""
    costs = vintage["workpaper"]["operating_accruals"]
    docs = {row["document"]["id"]: row["document"] for row in costs["items"]}
    lines = {}
    for slot, debit, credit, ids in [
        ("om-transmission", "864", "232", ["wo_a", "wo_b"]),
        ("om-ag", "923", "232", ["bill"]),
        ("payroll-accrual", "853", "242", ["time_a"]),
        ("payroll-accrual", "920", "242", ["time_b"]),
        ("close-advalorem", "408.1", "236", ["levy_march"]),
    ]:
        if slot == "close-advalorem" and costs["other_tax_scope"] is None:
            continue
        source = docs[ids[0]]
        if slot == "payroll-accrual":
            amount = round(Fraction(int(source["hourly_cents"]) * source["minutes"], 60))
        elif slot == "close-advalorem":
            monthly = Fraction(int(source["annual_net_levy_cents"]), 12)
            amount = round(monthly * 3) - round(monthly * 2)
        else:
            amount = sum(int(docs[i]["invoice_cents"]) for i in ids)
        dims = {key: source[key] for key in ("party", "cost_center")}
        assert all(docs[i][key] == value for i in ids for key, value in dims.items())
        root = transport.cost_root(vintage, ids)
        for code, side in [(debit, "debit"), (credit, "credit")]:
            paragraph = {"923": " A-B", "920": " A", "242": " A", "408.1": " A-C", "236": " A-D"}.get(code, "")
            lines.setdefault(slot, []).append(dict(
                account=code, side=side, entity="GasCo", amount=f"{amount // 100}.{amount % 100:02d} USD",
                dimensions=dims, memo="mmr:blake3:" + root, ecfr_citation=f"18 CFR Part 201 Account {code}{paragraph}"))
    for slot, legs in lines.items():
        legs.sort(key=lambda l: (l["account"], l["dimensions"]["cost_center"], l["dimensions"]["party"]))
        yield slot, "Approved synthetic gas " + slot, legs


def cases():
    if tl.blake3_file(str(FIXTURE)) != PIN or tl.blake3_file(str(VECTORS)) != VECTORS_PIN:
        raise ValueError("unexpected synthetic sources")
    hand = json.loads(FIXTURE.read_bytes())
    tax = package(hand)
    both = dict(tax, months=[m for m in tax["months"] if m["period"] == "2024-02"])
    assert {m["book"] for m in both["months"]} == {"bk_gas", "bk_oil"}
    decrease = dict(tax, months=[m for m in tax["months"] if m["book"] == "bk_oil" and m["period"] == "2024-04"])
    tax["months"] = [m for m in tax["months"] if m["period"] == "2024-02" and m["book"] == "bk_gas"]
    cap = capital_package(hand)
    costs = transport.operating_package()
    no_levy = deepcopy(costs)
    revisions = no_levy["months"][0]["vintages"]
    revisions[0] = transport.operating_paper(revisions[0], tax=False)
    revisions[1] = transport.operating_paper(revisions[1], revisions[0], tax=False)
    shuffled = deepcopy(cap)
    shuffled["months"].reverse()
    # April's corrected order withdraws a real posting. In May the scheduled
    # release is already zero. Two approvals of that amount issue no entries.
    reg = regulatory_package(hand)
    may = next(m for m in reg["months"] if m["period"] == "2025-05")
    original = may["vintages"][0]
    may["vintages"].append(approve(dict(original["workpaper"], generation=1,
        replaces=original["approved_digest"], locator="wkp_reg_may_reapproved",
        ledger=tl.blake3_hex(b"May reapproval"))))
    extensions = []
    originals = {}
    for name, payload, period, end in [
        ("original", tax, "2024-02", 1), ("correction", tax, "2024-02", 2),
        ("capital", cap, "2024-02", 2), ("permutation", shuffled, "2024-02", 2),
        ("withdrawal", reg, "2025-04", 2), ("empty_original", reg, "2025-05", 1),
        ("empty_reapproved", reg, "2025-05", 2),
        ("gas_pair", both, "2024-02", 1), ("oil_pair", both, "2024-02", 1),
        ("oil_decrease", decrease, "2024-04", 1),
        ("operating", costs, "2027-03", 2), ("no_levy", no_levy, "2027-03", 2),
    ]:
        book = "bk_oil" if name in ("oil_pair", "oil_decrease") else "bk_gas"
        month = next(m for m in payload["months"] if m["period"] == period and m["book"] == book)
        vintages = month["vintages"][:end]
        cut = vintages[-1]
        packet = dict(package=payload, pin=tl.blake3_hex(encode(payload)), book=book, period=month["period"],
                      approved=cut["approved_digest"], recorded=cut["workpaper"]["ledger"], fault="clean")
        if name in ("original", "empty_original"):
            earlier = deepcopy(payload)
            next(m for m in earlier["months"] if m["period"] == period)["vintages"] = vintages
            packet["before_correction"] = dict(packet, package=earlier, pin=tl.blake3_hex(encode(earlier)))
            originals[period] = packet["before_correction"]
        sources = {v["workpaper"]["locator"]: v for m in payload["months"] for v in m["vintages"]}
        approvals = []
        start = 0
        day = calendar.monthrange(*map(int, period.split("-")))[1]
        for i, v in enumerate(vintages):
            oracle = oracle_fold(dict(month, vintages=vintages[:i+1]), sources,
                                 operating_entries=operating_entries if "operating_accruals" in v["workpaper"] else None)
            paper = v["workpaper"]
            approvals.append({
                "generation": str(i), "approval": v["approval"], "workpaper": paper["locator"],
                "digest": v["approved_digest"], "replaces": paper["replaces"], "ledger": paper["ledger"],
                "policy": paper["policy"], "recorded": paper["ledger"], "effective_date": f"{period}-{day:02}",
                "start": str(start), "end": str(len(oracle.receipts)), "active_keys": oracle.active_keys,
            })
            start = len(oracle.receipts)
        slots = [dict(key=r["key"], generation=r["key"].rsplit(":g", 1)[1],
                      anchor=r["ledger"], digest=r["body_digest"]) for r in oracle.receipts]
        trial = {r["account"]: dict(debit=r["debit_cents"], credit=r["credit_cents"]) for r in oracle.accounts}
        register = str(sum(map(len, oracle.explanations.values())))
        yield name, packet, dict(slots=slots, trial=trial, register=register, lines=oracle.lines,
                                 active=oracle.active_keys, fold=oracle.digest, approvals=approvals)
        if end > 1 and name != "permutation":
            # For tax and May, save the real single-approval installation.
            # Other schedules depend on surrounding months in the package.
            prior = (originals[period] if name in ("correction", "empty_reapproved")
                     else dict(packet, approved=vintages[0]["approved_digest"],
                               recorded=vintages[0]["workpaper"]["ledger"]))
            extensions.append(("extend." + name, dict(packet, earlier=prior),
                               dict(corrections=oracle.corrections, fold=oracle.digest, lines=oracle.lines)))
        if name == "correction":
            corrected = packet
        if name == "empty_reapproved":
            empty = packet
        if name == "gas_pair":
            gas = packet
        if name == "oil_pair":
            oil = packet
        if name == "capital":
            plant = packet
        if name == "withdrawal":
            release = packet
        if name == "operating":
            operating = packet
    yield from extensions
    # Return from $56M to $42M. Looking only at the first and last net
    # balances would lose both adjustments and both reversal targets.
    revised = deepcopy(tax)
    feb, = revised["months"]
    first, second = feb["vintages"]
    third = approve(dict(first["workpaper"], locator="wkp_reinstated", generation=2,
                         replaces=second["approved_digest"], ledger=tl.blake3_hex(b"third approval")))
    feb["vintages"].append(third)
    oracle = oracle_fold(feb)
    latest = dict(corrected, package=revised, pin=tl.blake3_hex(encode(revised)),
                  approved=third["approved_digest"], recorded=third["workpaper"]["ledger"])
    for start, earlier in enumerate((originals["2024-02"], corrected)):
        yield f"extend.from_{start}", dict(latest, earlier=earlier), dict(
            corrections=oracle.corrections[start:], fold=oracle.digest, lines=oracle.lines)
    for fault, refusal in [
        ("public", "unauthorized"), ("stale", "stale"), ("partial", "incomplete selector"),
        ("missing", "receipt interval"), ("duplicate", "duplicate receipt"),
        ("predecessor", "missing month field"), ("inventory", "incomplete active inventory"),
        ("approval", "missing month field"), ("world", "outbox scope or predecessor"),
        ("period", "outbox scope or predecessor"), ("principal", "outbox scope or predecessor"),
        ("mac", "document authentication"), ("total", "shadow result mismatch"), ("pin", "month pin"),
        ("unlabelled", "month authentication"), ("false_zero", "month authentication"),
        ("unsigned", "missing month authentication"), ("wrong_signer", "month authentication"),
        ("signed_omission", "inconsistent transport approval"),
        ("signed_phantom", "inconsistent transport approval"),
        ("signed_withdrawal", "inconsistent transport approval"),
        ("signed_orphan", "inconsistent transport approval"),
    ]:
        expected = dict(refused=refusal)
        diagnostic = {
            "public": ("306", "RoleNotHeld"),
            "stale": ("561", "StaleAnchor"),
            "partial": ("201", "InvalidArg"),
        }.get(fault)
        if diagnostic:
            expected["diagnostic"] = dict(code="FPLINE-REF-" + diagnostic[0], title=diagnostic[1])
        yield fault, dict(corrected, fault=fault), expected
    for fault, reason in [
        ("empty_date", "approval period"), ("empty_cycle", "approval chain"),
        ("empty_ledger", "invalid approval pin"), ("empty_identity", "invalid approval identity"),
        ("empty_anchor", "unbound recorded cut"), ("empty_conflict", "conflicting recorded cut"),
        ("empty_regression", "stale station cut"),
    ]:
        yield fault, dict(empty, fault=fault), {"refused": reason}
    yield "other_book", dict(oil, fault="other_book"), {
        "refused": "stale", "diagnostic": {"code": "FPLINE-REF-561", "title": "StaleAnchor"}}
    for name, source in (("gas_system", gas), ("oil_system", oil), ("unknown_slot", gas), ("oil_capex", oil)):
        yield name, dict(source, fault=name), {"refused": "month slot scope"}
    for name in ("empty_owner", "empty_chart"):
        yield name, dict(empty, fault=name), {"refused": "month book scope"}
    for name, source in (
        ("tax_carried", corrected), ("tax_late", corrected), ("tax_withdrawn", corrected),
        ("tax_adjusting", gas), ("tax_accounts", gas), ("oil_omitted", oil), ("oil_witness", oil),
    ):
        yield name, dict(source, fault=name), {"refused": "inconsistent deferred tax approval"}
    for name, source in [
        ("depreciation_carried", plant), ("project_mismatch", plant), ("allowance_mismatch", plant),
        ("plant_order", plant), ("release_carried", release), ("release_reversed", release),
        ("payroll_carried", operating), ("payroll_omitted", operating), ("levy_omitted", operating),
        ("station_dropped", operating),
        ("payee_mismatch", operating), ("cost_center_mismatch", operating), ("source_mismatch", operating),
    ]:
        yield name, dict(source, fault=name), {"refused": "inconsistent approved schedule"}
    for name, source in [("pin_reissued", corrected), ("empty_reissued", empty)]:
        package_copy = deepcopy(source["package"])
        month, = [m for m in package_copy["months"]
                  if m["period"] == source["period"] and m["book"] == source["book"]]
        first, second = month["vintages"]
        assert second["workpaper"]["replaces"] == first["approved_digest"]
        first["approval"] = "approval_reissued"
        replacement = dict(package=package_copy, pin=tl.blake3_hex(encode(package_copy)))
        assert replacement["pin"] != source["pin"]
        yield name, dict(source, fault=name, replacement=replacement), {
            "refused": "stale", "diagnostic": {"code": "FPLINE-REF-561", "title": "StaleAnchor"}}
        yield "extend." + name, dict(source, **replacement, earlier=originals[source["period"]]), {
            "refused": "changed earlier approval"}
    for name, earlier, later, reason in [
        ("repeat", corrected, corrected, "not a later approval"),
        ("rollback", corrected, originals["2024-02"], "not a later approval"),
        ("period", originals["2024-02"], empty, "different books month"),
        ("book", oil, corrected, "different books month"),
    ]:
        yield "extend." + name, dict(later, earlier=earlier), {"refused": reason}
    for name in ("pin_zero", "pin_type", "pin_upper", "pin_lone"):
        yield name, dict(corrected, fault=name), {
            "refused": "incomplete selector", "diagnostic": {"code": "FPLINE-REF-201", "title": "InvalidArg"}}
    # A tax-only approval cannot issue and retire transport receipts in
    # one cut, even if the next approval shows the same live inventory.
    for name in ("canceled_firm", "canceled_usage", "canceled_tracker"):
        yield name, dict(corrected, fault=name), {"refused": "inconsistent transport approval"}


def main():
    probe, digest = reader()
    pins = dict(registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                fixtures=PIN, vectors=VECTORS_PIN, oracle=tl.blake3_file(str(ROOT / "tests/e2e/bd142_books.py")),
                script=tl.blake3_file(str(ROOT / "tests/e2e/bd_1010.sh")), driver=tl.blake3_file(__file__))
    pins["cargo_parent"] = tl.blake3_file(cargo_parent.__file__)
    pins["books"] = tl.blake3_file(str(ROOT / "registries/books.toml"))
    pins["operating"] = tl.blake3_file(transport.__file__)
    for part in ("201", "201_accruals", "352"):
        pins[f"chart_{part}"] = tl.blake3_file(str(ROOT / f"registries/charts/ferc_part_{part}.toml"))
    pins["bin:service"] = digest
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter("BD-1010", str(ROOT), __file__, "integration", pins, label,
                           replay_argv=["bash", "tests/e2e/bd_1010.sh"])
    cmd = [probe, "--ignored", "--exact", "read_month", "--nocapture", "--test-threads=1"]
    for name, packet, expected in cases():
        raw = encode(packet)
        started = time.monotonic_ns()
        run = subprocess.run(cmd, input=raw, capture_output=True, timeout=45, check=False)
        elapsed = (time.monotonic_ns() - started) / 1e6
        marker = b"BD1010_JSON:"
        lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
        rc = run.returncode
        actual = json.loads(lines[0]) if rc == 0 and len(lines) == 1 else dict(exit=rc, replies=len(lines))
        # Preserve the raw usage diagnostic in observed. InvalidArg is not
        # a registered 201 domain refusal. The bridge returns plain errors.
        denied = actual.get("diagnostic") if actual.get("refused") in ("unauthorized", "stale") else None
        execution = dict(bin="service", bin_digest=digest, argv=cmd, env={}, exit=rc if rc >= 0 else None,
                         signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                         envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
        inputs = dict(pins, packet=tl.blake3_bytes(raw), cutoff="blake3:" + packet["recorded"],
                      source="blake3:" + packet["approved"], package="blake3:" + packet["pin"])
        if "before_correction" in packet:
            inputs["prior_package"] = "blake3:" + packet["before_correction"]["pin"]
        if "earlier" in packet:
            prior = packet["earlier"]
            inputs.update(prior_package="blake3:" + prior["pin"], prior_cutoff="blake3:" + prior["recorded"],
                          prior_source="blake3:" + prior["approved"])
        if "replacement" in packet:
            inputs["replacement_package"] = "blake3:" + packet["replacement"]["pin"]
        ok = actual == expected and rc == 0
        log.emit(step=name, inputs=inputs, seed=dict(kind="lab", value="0"),
                 expected=dict(tl.capture_typed_value(expected), src="spec:BD-1010"),
                 observed=tl.capture_typed_value(actual), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if "refused" in actual else "accepted" if ok else "none",
                 reason=None if ok else "signed month " + name, refusal=denied, fault=None, exec_rec=execution, elapsed_ms=elapsed)
    out = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
        prefix="bd1010-", dir=os.environ.get("BIG_SCRATCH"))) / "month.ndjson")
    report = log.finish_and_write(out)
    print(json.dumps({k: str(v) for k, v in report.items()}))
    sys.exit(int(report["verdict"] != "PASS"))


if __name__ == "__main__":
    main()
