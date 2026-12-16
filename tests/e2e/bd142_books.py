"""Pinned synthetic workpapers through the daemon and CLI. No external accounting process."""
import calendar
from decimal import Decimal, localcontext
import json
import os
from pathlib import Path
import subprocess
import tempfile

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "fixtures/fa_bridge/ka_fa_03_08.json"
VECTORS = ROOT / "fixtures/fa_bridge/ka_fa_smoke_vectors.toml"
VECTORS_PIN = "blake3:44a611842721683497c018f34f1f84109bce358d6f6b0e6bd1e22444158c13cc"
PIN = "blake3:7791fe9ba5e9a07de1d33a953f780ef61549aabe406063e575a3a5bba964a505"
METRICS = {"ReturnOnRateBase": "ferc-after-tax-ending-total",
           "EarnedEquityReturn": "ferc-after-tax-ending-equity-net-of-debt"}
FINANCIAL = {
    "EBITDA": ("ferc-operating-income-plus-da", 1400, 1, "USD_cents"),
    "AdjustedEBITDA": ("ebitda-plus-named-items", 1450, 1, "USD_cents"),
    "DCF": ("adjusted-less-cash-costs-and-maintenance", 1200, 1, "USD_cents"),
    "Coverage": ("dcf-over-declared-distributions", 12, 5, "ratio"),
    "Leverage": ("debt-over-ltm-adjusted", 2, 1, "ratio"),
    "ROIC": ("nopat-over-average-invested", 1, 10, "ratio"),
}


def financials(period):
    # $12 of statutory operating income, distinct from the $10 return numerator.
    # $14.50 less $1 maintenance and $1.50 of cash costs gives $12 DCF.
    return dict(
        operating_income_cents="1200", da_cents="200",
        adjustments=[dict(reason="non_cash", amount_cents="50")],
        capex=[dict(project="rebuild", amount_cents="100",
                    qualification=None if period == "2024-06" else dict(
                        rules="capex_class@1", kind="existing_service", evidence="order_1")),
               dict(project="expansion", amount_cents="200",
                    qualification=dict(rules="capex_class@1", kind="incremental_capacity", evidence="cert_2"))],
        cash_interest_cents="50", cash_taxes_cents="75", preferred_cents="10", nci_cents="15",
        dcf_items=[], declared_cents="500", debt_cents="6000", ltm_adjusted_cents="3000",
        ebit_cents="1000", tax_bps=2000, average_invested_cents="8000",
        reported_dcf_cents="1201" if period == "2024-07" else "1200")


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def approve(paper):
    return dict(workpaper=paper, approved_digest=tl.blake3_hex(encode(paper)),
                approval="approval_" + paper["locator"])


def public_example():
    """BD-090's unsealed analytical vector. No sealed-oracle authority."""
    if tl.blake3_file(str(VECTORS)) != VECTORS_PIN:
        raise ValueError("changed public vector")
    fields = VECTORS.read_text().split("[ka_fa_04_example]", 1)[1].split("[", 1)[0]
    return {k: Decimal(json.loads(v)) for k, v in (s.split(" = ", 1) for s in fields.splitlines() if s)}


def revenue_bridge(period):
    def line(name, cents, rate, mdq, days=(1, 1)):
        return dict(id=name, revenue_cents=list(map(str, cents)), rate_micros=list(map(str, rate)),
                    mdq_dth=list(map(str, mdq)), days=list(map(str, days)))

    bridge = dict(identity_version="synthetic_contract_v1", base_cut="prior_" + period,
                  current_cut="current_" + period, contracts=[], additive=[])
    if period in ("2024-08", "2024-12"):
        v = public_example()
        scale = 2 if period == "2024-12" else 1
        revenue = [int(v[k + "_revenue_m"] * 100000000 * scale) for k in ("base", "current")]

        def factors(k, multiplier):
            return [int(v[k + "_" + t] * multiplier) for t in ("base", "current")]

        bridge["contracts"] = [line("firm", revenue, factors("rate", 1000000),
                                    factors("mdq", 1000000), factors("days", 1))]
    elif period in ("2024-09", "2025-01"):
        lines = [line("one", (200, 100), (1000000, 1000000), (2, 1)),
                 line("two", (200, 400), (2000000, 2000000), (1, 2))]
        bridge["contracts"] = lines if period == "2024-09" else lines[::-1]
    elif period == "2024-10":
        bridge["contracts"] = [line("halt", (200, 0), (1000000, 1000000), (2, 0))]
        bridge["additive"] = [dict(id="new", kind="entry", revenue_cents=["0", "25"]),
                              dict(id="expired", kind="expiry", revenue_cents=["90", "0"]),
                              dict(id="usage", kind="non_multiplicative", revenue_cents=["0", "-5"])]
    elif period == "2024-11":
        bridge["contracts"] = [line("equal", (200, 200), (1000000, 2000000), (2, 1))]
    else:
        return None
    return bridge


def bridge_matches(d, period):
    if (d["method"] != "LMDI-I" or d["base_cut"] != "prior_" + period
            or d["current_cut"] != "current_" + period or d["identity_version"] != "synthetic_contract_v1"):
        return False
    a, b, delta = (int(d[k]) for k in ("base_cents", "current_cents", "delta_cents"))
    effects = {k: int(v) for k, v in d["effects_cents"].items()}
    lines = d["additive"]
    if b - a != delta or delta != sum(effects.values()) + sum(int(v["delta_cents"]) for v in lines):
        return False
    if d["rounding_cents"] != "0" or (period != "2024-10" and lines):
        return False
    if period == "2024-10":
        return ((a, b) == (290, 20) and effects == dict(rate=0, mdq=0, days=0)
                and lines == [dict(id="halt", kind="fallback", reason="non_positive_factor:mdq", delta_cents="-200"),
                              dict(id="expired", kind="expiry", delta_cents="-90"),
                              dict(id="new", kind="entry", delta_cents="25"),
                              dict(id="usage", kind="non_multiplicative", delta_cents="-5")])
    if period in ("2024-09", "2025-01"):
        return (a, b) == (400, 500) and effects == dict(rate=0, mdq=100, days=0)
    if period == "2024-11":
        return (a, b) == (200, 200) and effects == dict(rate=139, mdq=-139, days=0)
    with localcontext() as ctx:
        ctx.prec = 45
        v = public_example()
        before, after = (v[k + "_revenue_m"] * 100000000 for k in ("base", "current"))
        mean = (after - before) / (after / before).ln()
        expected = {k: round(mean * (v[k + "_current"] / v[k + "_base"]).ln()) for k in ("rate", "mdq", "days")}
        return (period == "2024-08" and (a, b) == (before, after) and effects == expected
                and delta == v["expected_total_delta_m"] * 100000000)


def package(hand):
    # Separate cohorts in each month. These are tax subledger replays.
    months = []
    for i in range(24):
        period = f"{2024 + i // 12}-{i % 12 + 1:02}"
        for kind in ("gas", "oil"):
            book = "bk_" + kind
            stem = kind + "_" + period
            paper = dict(world=km.WORLD, locator="wkp_" + stem, policy="pol_" + stem,
                         ledger=tl.blake3_hex(stem.encode()), generation=0, replaces=None,
                         period=period, book=book, tax=hand[kind].copy(), returns=hand["returns"].copy())
            if kind == "gas" and period in ("2024-05", "2024-06", "2024-07"):
                paper["financials"] = financials(period)
            if kind == "gas" and (bridge := revenue_bridge(period)):
                paper["revenue_bridge"] = bridge
            vintages = [approve(paper)]
            if period == "2024-03" and kind == "gas":
                # $56M over three periods under the named order, including a zero period.
                tax = {k: v for k, v in paper["tax"].items() if k != "reversals_cents"}
                tax["ordered_cents"] = ["1000000000", "0", "4600000000"]
                vintages = [approve(dict(paper, tax=tax, policy="pol_order_202403"))]
            if period == "2024-04" and kind == "oil":
                tax = dict(paper["tax"], opening_difference_cents="120000", closing_difference_cents="100000")
                vintages = [approve(dict(paper, tax=tax))]
            if period == "2024-02" and kind == "gas":
                # First vintage had $300M basis. Restatement is $400M.
                first = dict(paper, tax=dict(paper["tax"], book_basis_cents="30000000000",
                                             reversals_cents=["30000000000"]))
                vintages = [approve(first)]
                revised = dict(paper, ledger=tl.blake3_hex(b"restatement"), locator="wkp_corrected",
                               generation=1, replaces=vintages[0]["approved_digest"])
                vintages.append(approve(revised))
            months.append(dict(book=book, period=period, vintages=vintages))
    return dict(schema="fpline.books-replay/1", world=km.WORLD, months=months)


def oracle_fold(month):
    """Rebuild the BD-090 canonical postings and binary fold from source cents only."""
    from fractions import Fraction
    gas = month["book"] == "bk_gas"
    part, entity, system = ("201", "GasCo", "gas") if gas else ("352", "OilCo", "oil")
    debit, credit = ("282", "254") if gas else ("671", "64")
    chart = tl.blake3_bytes((ROOT / f"registries/charts/ferc_part_{part}.toml").read_bytes())
    period = month["period"]
    y, m = map(int, period.split("-"))
    stamp = period + "-" + str(calendar.monthrange(y, m)[1])
    docs, register = [], []
    tb = {debit: [0, 0], credit: [0, 0]}
    previous = None
    for i, v in enumerate(month["vintages"]):
        p = v["workpaper"]
        tax = p["tax"]
        if gas:
            diff = int(tax["book_basis_cents"]) - int(tax["tax_basis_cents"])
            amount = round(Fraction(diff * tax["old_bps"], 10000)) - round(Fraction(diff * tax["new_bps"], 10000))
        else:
            rate = Fraction(tax["rate_bps"], 10000)
            amount = round(rate * int(tax["closing_difference_cents"])) - round(rate * int(tax["opening_difference_cents"]))
        key = f"fpline1:{km.WORLD}:fa.close-adit:{month['book']}:{entity}.{system}:PM{period}:g{i}"
        entry_class = (dict(kind="Supersession", supersedes_key=docs[-1][0], reason="Approved workpaper correction")
                       if docs else dict(kind="Original"))
        original = [(debit, tax["debit_citation"]), (credit, tax["credit_citation"])]
        posting = original if amount > 0 else original[::-1]
        amount = abs(amount)
        lines = [dict(account=acct, entity=entity, amount=f"{amount // 100}.{amount % 100:02d} USD",
                      side=side, dimensions={}, memo=None, ecfr_citation=citation)
                 for (acct, citation), side in zip(posting, ("debit", "credit"))]
        body = dict(schema="fpline.outbox/1", intent_kind="PostEntry", principal_scope="synthetic-books",
                    preparer="fplined-books", idempotency_key=key, effective_date=stamp, entry_class=entry_class,
                    evidence_refs=sorted([p["locator"], "approval:" + v["approval"],
                                          "policy:" + p["policy"], "ledger:" + p["ledger"]]),
                    workpaper=dict(compat_version="fpline.books-replay/1", workpaper_digest=tl.blake3_bytes(encode(p)),
                                   expected_predecessor=docs[-1][1] if docs else "genesis"),
                    entry=dict(description="Synthetic deferred tax workpaper", source_workflow="Reclass", lines=lines))
        digest = tl.blake3_bytes(encode(body))
        docs.append((key, digest))
        for reverse, spec in [(True, previous), (False, (posting, amount))]:
            if spec is None:
                continue
            accounts, value = spec
            for j, (account, _) in enumerate(accounts):
                index = j ^ int(reverse)
                tb[account][index] += value
                register.append((i, "obx_" + digest[7:23], key, entity, account, ["debit", "credit"][index],
                                 "USD", value, reverse))
        previous = posting, amount

    def size(n):
        return n.to_bytes(8, "little")

    def field(s):
        return size(len(s.encode())) + s.encode()

    def cents(n):
        return n.to_bytes(16, "little", signed=True)

    wire = bytearray(b"fpline.shadow_fold.v1\0")
    wire += field("ShadowUncertified") + field(f"ferc-usofa-part-{part}-v1") + field(chart)
    wire += size(len(docs))
    for key, digest in docs:
        wire += field(key) + field(digest)
    wire += size(1) + field(docs[-1][0]) + size(len(tb))
    for account, amounts in sorted(tb.items()):
        wire += field(entity) + field(account) + field("USD") + cents(amounts[0]) + cents(amounts[1])
    wire += size(len(register))
    for i, *columns, value, reverse in register:
        wire += size(i) + b"".join(map(field, columns)) + cents(value) + size(0) + bytes([reverse])
    return chart, tl.blake3_bytes(bytes(wire)), docs


def bound(d, month, pin):
    v = month["vintages"][-1]
    p = v["workpaper"]
    chart, fold, docs = oracle_fold(month)
    if d["chart_digest"] != chart or d["fold_digest"] != fold:
        return False
    if "receipts" in d and [(r["key"], r["body_digest"]) for r in d["receipts"]] != docs:
        return False
    return (d["basis_state"] == "ShadowUncertified" and d["synthetic"] is True and d["currency"] == "USD"
            and d["package_digest"] == pin and d["world"] == km.WORLD and d["period"] == month["period"]
            and d["scope"]["book"] == month["book"] and d["scope_kind"] == "close-adit"
            and d["workpaper"] == p["locator"] and d["workpaper_digest"] == v["approved_digest"]
            and d["approval"] == v["approval"] and d["ledger"] == p["ledger"])


def trial_matches(frame, month, oracle):
    gas = month["book"] == "bk_gas"
    debit, credit = ("282", "254") if gas else ("671", "64")
    amount = int(oracle["to_254_cents" if gas else "to_64_cents"])
    if not gas and month["period"] == "2024-04":
        debit, credit = credit, debit
    prior = 4200000000 if gas and month["period"] == "2024-02" else 0
    target = [
        dict(account=debit, debit_cents=str(amount + prior), credit_cents=str(prior),
             net_debit_cents=str(amount)),
        dict(account=credit, credit_cents=str(amount + prior), debit_cents=str(prior),
             net_debit_cents=str(-amount)),
    ]
    return frame["accounts"] == sorted(target, key=lambda r: r["account"])


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl142-", dir="/tmp"))
    bins = {v: str(Path(os.environ[v.upper() + "_BIN"]).resolve(strict=True)) for v in ["fpline", "fplined"]}
    inputs = {"bin:" + k: tl.blake3_file(path) for k, path in bins.items()}
    inputs.update(fixtures=tl.blake3_file(str(FIXTURE)), public_vectors=tl.blake3_file(str(VECTORS)),
                  mutation_library=tl.blake3_file(__file__),
                  registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                  stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    log = tl.TestlogWriter(bead="BD-142", repo_root=str(ROOT), script_path=__file__, build_profile="m1",
                           start_inputs=inputs, git_label=label, replay_argv=["bash", "tests/e2e/bd142_books.sh"])
    evidence = {"fixtures": inputs["fixtures"]}

    def emit(step, ok, execution=None, ms=0, fault=None, gate="KA-FA-03", stop=True, refusal=None):
        mutation = None
        if fault:
            mutation = dict(library=inputs["mutation_library"], trial=0, **{"class": fault},
                            control="books." + fault if ok else "missed")
        log.emit(step=step, gate=gate, inputs=evidence,
                 expected={"t": "bool", "v": True, "src": "spec:BD-142"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision=("caught" if ok else "missed") if fault else "accepted",
                 reason=None if ok else step + " failed", refusal=refusal, fault=mutation, exec_rec=execution,
                 elapsed_ms=ms, seed={"kind": "fixture", "value": "142"})
        if not ok and stop:
            raise RuntimeError(step)

    def run(name, payload, reject=None):
        directory = scratch / name
        directory.mkdir(mode=0o700)
        path, sock, op, owner, ci = (directory / p for p in ["books.json", "s", "op", "owner", "ci"])
        path.write_bytes(encode(payload))
        evidence["package"] = tl.blake3_file(str(path))
        pin = evidence["package"].split(":")[1]
        proc = None
        try:
            try:
                proc = km._start_daemon(bins["fplined"], directory / "node", sock, op, owner, ci,
                                        books_replay=(path, "0" * 64 if name == "pin" else pin))
            except RuntimeError as e:
                if not reject:
                    raise
                emit("reject." + name, "rc=2: invalid books replay: " + reject in str(e)
                     and not op.exists() and not sock.exists(), fault=name)
                return
            if reject:
                emit("reject." + name, False, fault=name)
            client = km.Client(sock, bins["fpline"], inputs["bin:fpline"])

            def check(verb, step, test, month=None, fault=None, gate="KA-FA-03", expected_error=None, **opts):
                words = ["books", *verb.split(".")]
                if month:
                    words += ["--book", month["book"], "--period", month["period"]]
                for key, value in opts.items():
                    words += ["--" + key, value]
                wire = "books." + verb.replace("-", "_")
                rc, env, _, execution, ms = client.invoke(op, words, wire, {}, None)
                ok = (len(env["flags"]) == 10 and all(v is False for v in env["flags"].values())
                      and env["verb"] == wire)
                if fault:
                    status, code = expected_error or (2, 201)
                    ok = (ok and rc == status and env["event"] == "refusal"
                          and env["refusal"]["code"] == f"FPLINE-REF-{code}"
                          and "numerator" not in (env.get("data") or {}))
                else:
                    data = env["data"]
                    ok = (ok and rc == 0 and env["refusal"] is None and env["event"] == "result"
                          and (not month or bound(data, month, pin)) and test(data))
                refusal = {k: env["refusal"][k] for k in ("code", "title")} if env.get("refusal") else None
                emit(step, ok, execution, ms, fault, gate, refusal=refusal)
                return env.get("data")

            months = payload["months"]
            oracle = hand["expected"]
            feb = months[2]
            if name == "restart":
                return check("trial-balance.show", "restart", lambda d: trial_matches(d, feb, oracle), feb)
            check("book.list", "books", lambda d: d["basis_state"] == "ShadowUncertified"
                  and [(r["book"], r["part"]) for r in d["books"]] == [("bk_gas", "201"), ("bk_oil", "352")])
            for m in months:
                period = m["period"]
                step = "trial." + m["book"] + "." + period
                check("trial-balance.show", step, lambda d: trial_matches(d, m, oracle), m)

            def slot(d):
                old, fresh = d["receipts"]
                year, month = map(int, feb["period"].split("-"))
                date = feb["period"] + "-" + str(calendar.monthrange(year, month)[1])
                key = "fpline1:" + km.WORLD + ":fa.close-adit:bk_gas:GasCo.gas:PM2024-02:g"
                return (old["key"] == key + "0" and fresh["key"] == key + "1"
                        and d["active_keys"] == [fresh["key"]] and fresh["effective_date"] == date
                        and old["predecessor"] == "genesis" and fresh["predecessor"] == old["body_digest"]
                        and [old["workpaper_digest"], fresh["workpaper_digest"]]
                        == [v["approved_digest"] for v in feb["vintages"]]
                        and fresh["debit"] == "282" and fresh["credit"] == "254"
                        and fresh["amount_cents"] == oracle["to_254_cents"]
                        and all(fresh[k] == oracle[k] for k in ("prior_cents", "revised_cents", "aram_cents")))

            shown = check("slot.show", "adit", slot, feb)
            check("slot.check", "check", lambda d: d == shown, feb)
            check("slot.show", "ordered", lambda d: len(d["receipts"]) == 1
                  and d["receipts"][0]["ordered_cents"] == ["1000000000", "0", "4600000000"]
                  and d["receipts"][0]["policy"] == "pol_order_202403"
                  and "aram_cents" not in d["receipts"][0], months[4])
            check("slot.show", "oil.decrease", lambda d: len(d["receipts"]) == 1
                  and d["receipts"][0]["debit"] == "64" and d["receipts"][0]["credit"] == "671"
                  and d["receipts"][0]["amount_cents"] == "4200", months[7])
            check("trial-balance.explain", "correction", lambda d: d["receipts"] == shown["receipts"]
                  and [(r["side"], r["reversed"], r["amount_cents"]) for r in d["lines"]]
                  == [("credit", False, "4200000000"), ("debit", True, "4200000000"),
                      ("credit", False, "5600000000")], feb, account="254")
            check("close.status", "incomplete", lambda d: d["status"] == "incomplete"
                  and d["close_run"].startswith("clr_") and len(d["close_run"]) == 68
                  and "prover_period_close" in d["missing_inputs"] and d["stage"] == "provisional"
                  and len(d["tasks"]) == 16 and d["tasks"][10] == dict(
                      task="adit", state="waiting", reason="prover_period_close")
                  and [(r["task"], r["reason"]) for r in d["tasks"] if r["state"] == "deferred"]
                  == [("aro", "M4"), ("gaap_layer", "M3"), ("stamp", "M2")], feb)
            for metric, definition in METRICS.items():
                check("metric.run", "metric." + metric, lambda d: d["metric"] == metric
                      and d["definition"] == definition and d["rules_version"] == "metrics@1"
                      and [d["numerator"], d["denominator"]] == list(map(str, oracle[metric])),
                      feb, gate="KA-FA-08", metric=metric, definition=definition)
            check("metric.run", "swap", None, feb, fault="basis", gate="KA-FA-08",
                  metric="EarnedEquityReturn", definition=METRICS["ReturnOnRateBase"])
            for metric, (definition, num, den, unit) in FINANCIAL.items():
                check("metric.run", "metric." + metric, lambda d: d["metric"] == metric
                      and d["definition"] == definition and d["rules_version"] == "metrics@1"
                      and d["unit"] == unit and d["financials"] == financials("2024-05")
                      and [d["numerator"], d["denominator"]] == [str(num), str(den)]
                      and (metric not in ("DCF", "Coverage") or d["capex_rules"] == "capex_class@1"),
                      months[8], gate="KA-FA-08", metric=metric, definition=definition)
            for metric in ("DCF", "Coverage"):
                for issue, idx, code in [("untagged", 10, 521), ("gap", 12, 520)]:
                    check("metric.run", issue + "." + metric, None, months[idx], fault=issue,
                          gate="KA-FA-08", expected_error=(8, code), metric=metric, definition=FINANCIAL[metric][0])
            check("metric.run", "missing.financials", None, feb, fault="absent",
                  gate="KA-FA-08", expected_error=(3, 201), metric="DCF", definition=FINANCIAL["DCF"][0])
            for case, idx in [("example", 14), ("mix", 16), ("permutation", 24), ("fallback", 18), ("equal", 20)]:
                check("metric-bridge.run", "bridge." + case, lambda d: bridge_matches(d, months[idx]["period"]),
                      months[idx], gate="KA-FA-04")
            check("metric-bridge.run", "bridge.scaled", None, months[22], fault="scaled",
                  gate="KA-FA-04", expected_error=(8, 520))
            return check("trial-balance.show", "repeat", lambda d: trial_matches(d, feb, oracle), feb)
        finally:
            km._stop_daemon(proc)

    try:
        if inputs["fixtures"] != PIN:
            raise ValueError("changed hand oracle")
        hand = json.loads(FIXTURE.read_bytes())
        full = package(hand)
        first = run("episode", full)
        again = run("restart", full)
        emit("identical", first == again)
        for name, reason in [("pin", "duplicate, oversized or unpinned books replay"),
                             ("scope", "books scope mismatch"),
                             ("amount", "workpaper digest or scope mismatch"),
                             ("stale", "stale workpaper or correction"),
                             ("ledger", "reused workpaper identity, approval or ledger vintage"),
                             ("citation", "missing account witness"),
                             ("shortfall", "invalid rate cut or schedule"),
                             ("ambiguous", "unexpected or missing field")]:
            data = package(hand)
            rows = data["months"][2]["vintages"]
            paper = rows[1]["workpaper"]
            if name == "scope":
                data["world"] = "shp.other"
            if name == "amount":
                paper["tax"]["book_basis_cents"] = "200"
            if name == "stale":
                paper["replaces"] = "1" * 64
            if name == "ledger":
                paper["ledger"] = rows[0]["workpaper"]["ledger"]
            if name == "citation":
                paper["tax"]["credit_citation"] = "unverified"
            if name in ("stale", "ledger", "citation"):
                rows[1] = approve(paper)
            if name in ("shortfall", "ambiguous"):
                ordered = data["months"][4]["vintages"]
                order = ordered[0]["workpaper"]
                if name == "shortfall":
                    order["tax"]["ordered_cents"][-1] = "4599999999"
                else:
                    order["tax"]["reversals_cents"] = hand["gas"]["reversals_cents"]
                ordered[0] = approve(order)
            run(name, data, reason)
    except (OSError, RuntimeError, KeyError, TypeError, ValueError, IndexError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            emit("launch." + type(exc).__name__.lower(), False, stop=False)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
