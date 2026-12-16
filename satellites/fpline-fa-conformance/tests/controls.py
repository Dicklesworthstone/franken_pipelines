"""Admission policy regressions, independent of FA installation."""
import concurrent.futures
from copy import deepcopy
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import tomllib
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tests/e2e"))
from fa_conformance_harness import (
    ROOT, ROWS, SAT, admission, check_exit_dictionary, check_recovery_log, check_schedules, close_coverage,
    detail_coverage, fit_trigger, probe, reason_coverage, recovery_coverage,
    recovery_fields, replay_blocker, scale_trigger, start_log, transport_coverage,
)
import testlog_v1 as tl
from fa_process import Indeterminate, Refusal, check_envelope, encode, persist, unique, validate_reply
import basis
import closing
import downstream
import monthly
import json
import page700
import revision
import settlement
import transport


class TransportProofs(unittest.TestCase):
    # Derived independently using b3sum and the pinned FA CLI on the README input.
    book = "e583fed3e4edce9481e6a8833b188ae4"
    oid = "fc7b3f3ede31b242eaf5350fecf851032623076b178e1c4a64587dcc2a0ab86e"
    rows = [dict(id="T1", gas_day="2026-03-01", contract="K1", point="P1", cents=40_000_000),
            dict(id="T2", gas_day="2026-03-01", contract="K2", point="P2", cents=40_000_000),
            dict(id="T3", gas_day="2026-03-02", contract="K1", point="P1", cents=45_000_000)]

    def test_reproduce_native_workpaper_from_each_position(self):
        expected, _ = transport.fold(self.rows)
        self.assertEqual(expected["root"], "809199572d0ecd109d7f7ac627464b5c61a54af30b2573c957d19f5604f48bfe")
        self.assertEqual(expected["cents"], 125_000_000)
        self.assertNotEqual(expected["debit"], expected["credit"])
        for line in self.rows:
            folded, proof = transport.fold(self.rows[::-1], line["id"])
            self.assertEqual(folded, expected)
            self.assertEqual(transport.verify(dict(book=self.book, receipt=proof), self.oid), expected)
            self.assertEqual(proof["line"], line)
        for count in (1, 2, 4, 7, 8, 9, 17):
            lines = [dict(self.rows[0], id=f"R{i:02d}", cents=i+1) for i in range(count)]
            for line in lines:
                result, proof = transport.fold(lines, line["id"])
                self.assertEqual(transport.rebuild(proof), result)
                self.assertEqual(result["cents"], count*(count+1)//2)

    def test_rejects_offsetting_changes_and_proof_substitutions(self):
        _, original = transport.fold(self.rows, "T1")
        changed = deepcopy(self.rows)
        changed[0]["cents"] += 1
        changed[1]["cents"] -= 1
        altered, other = transport.fold(changed, "T1")
        self.assertEqual(altered["cents"], 125_000_000)
        with self.assertRaises(Refusal):
            transport.verify(dict(book=self.book, receipt=other), self.oid)
        for update in (dict(line=dict(original["line"], contract="K2")), dict(count=4), dict(index=1),
                       dict(index=False), dict(siblings=[]), dict(siblings=[[1, 40000001, "0"*64]]),
                       dict(peaks=original["peaks"]*2), dict(peaks=[[2, 45000000, "f"*64]]),
                       dict(undisclosed=True)):
            with self.subTest(change=update), self.assertRaises(Refusal):
                transport.verify(dict(book=self.book, receipt={**original, **update}), self.oid)
        with self.assertRaises(Refusal):
            transport.verify(dict(book="11"*16, receipt=original), self.oid)
        with self.assertRaises(Refusal):
            transport.verify(dict(book=self.book, receipt=original), "e"*64)
        with self.assertRaises(Refusal):
            transport.fold(self.rows, "missing")

    def test_refuses_ambiguous_or_ineligible_lines(self):
        line = self.rows[0]
        for invalid in (None, [], [line, line], [line]*4097, [dict(line, gas_day="2026-04-01")],
                        [dict(line, gas_day="2026-03-32")], [dict(line, point="A/B")],
                        [dict(line, contract="")], [dict(line, cents=True)], [dict(line, cents=1.5)],
                        [dict(line, cents=0)], [dict(line, cents=10**12+1)], [dict(line, dth=4)]):
            with self.assertRaises(Refusal):
                transport.canonical(invalid)
        with self.assertRaisesRegex(Refusal, "signed month"):
            transport_coverage(None, dict(mode="fa-only", differential_episodes=0), None, None)


class ReceiptRevisions(unittest.TestCase):
    book = TransportProofs.book
    rows = TransportProofs.rows

    def oid(self, lines):
        return transport.native(self.book, transport.fold(lines)[0])[2]

    def test_shared_ranges_and_shifted_receipts(self):
        old = [dict(self.rows[0], id=f"R{i:02d}", cents=i+1) for i in range(19)]
        new = old[:16] + [dict(old[16], id="R16B", cents=42)] + old[17:]
        change = revision.difference(self.book, old[::-1], new)
        self.assertEqual(change["steps"][0]["same"][0], 16)
        report = revision.verify(change, self.oid(old), self.oid(new))
        self.assertEqual(report["unchanged"], 18)
        self.assertEqual(report["delta_cents"], 25)
        self.assertEqual([(e["id"], e["kind"]) for e in report["edits"]],
                         [("R16", "removed"), ("R16B", "added")])
        # The same suffix is no longer aligned in both trees after a single insertion.
        for i in range(len(old) + 1):
            inserted = "A" if i == 0 else old[i-1]["id"] + "A"
            new = old[:i] + [dict(old[0], id=inserted, cents=37)] + old[i:]
            for a, b, delta in ((old, new, 37), (new, old, -37)):
                proof = revision.difference(self.book, a, b)
                observed = revision.verify(proof, self.oid(a), self.oid(b))
                self.assertEqual((observed["unchanged"], observed["delta_cents"]), (len(old), delta))

    def test_allocation_without_cash_and_tampering(self):
        revised = deepcopy(self.rows)
        revised[0].update(point="P4", gas_day="2026-03-31", cents=39_999_999)
        revised[1]["cents"] += 1
        proof = revision.difference(self.book, self.rows, revised)
        first, last = TransportProofs.oid, self.oid(revised)
        report = revision.verify(proof, first, last)
        self.assertEqual(report["delta_cents"], 0)
        self.assertEqual(report["allocation_deltas"], {
            "contract": {"K1": -1, "K2": 1},
            "point": {"P1": -40_000_000, "P2": 1, "P4": 39_999_999},
            "gas_day": {"2026-03-01": -39_999_999, "2026-03-31": 39_999_999},
        })
        a, b, shared = proof["steps"]
        for steps in ([a, b], [b, shared], [a, a, b, shared], [b, a, shared], [shared, a, b],
                      [dict(a, after=b["after"]), b, shared], [dict(a, after=a["before"]), b, shared],
                      [dict(a, after=dict(a["after"], cents=True)), b, shared],
                      [a, b, dict(same=[1, 45_000_001, shared["same"][2]])],
                      [a, b, dict(same=[1, 45_000_000, "f"*64])],
                      [a, b, dict(same=[True, 45_000_000, shared["same"][2]])],
                      [a, b, dict(same=[3, 45_000_000, shared["same"][2]])],
                      [a, b, dict(same=[4, 45_000_000, shared["same"][2]])]):
            with self.subTest(steps=steps), self.assertRaises(Refusal):
                revision.verify(dict(proof, steps=steps), first, last)
        for x, y in ((last, first), (first, first), (first, "0"*64)):
            with self.assertRaises(Refusal):
                revision.verify(proof, x, y)
        with self.assertRaises(Refusal):
            revision.verify(dict(proof, book="ab"*16), first, last)
        for other in (self.rows[::-1], self.rows*2, []):
            with self.assertRaises(Refusal):
                revision.difference(self.book, self.rows, other)

    def test_reject_before_creating_a_book(self):
        for original, new in ((None, self.rows), (self.rows, self.rows[::-1]), (self.rows, self.rows*2)):
            with self.assertRaisesRegex(Refusal, "a transport revision needs|duplicate receipt id"):
                monthly.run_months(None, None, None, 1, ledger=original, revised_ledger=new)

    def test_correct_only_the_cash_difference(self):
        for delta, debit, credit in ((1, "131", "489.2"), (-123, "489.2", "131")):
            self.assertEqual(closing.revenue_legs(delta),
                             [monthly.leg("debit", debit, abs(delta)), monthly.leg("credit", credit, abs(delta))])
        for delta in (0, False, True, 1.5, 4096 * 10**12, -4096 * 10**12):
            with self.assertRaises(Refusal):
                closing.revenue_legs(delta)


class RevisionSettlement(unittest.TestCase):
    def test_attachment_is_not_a_posting(self):
        book = TransportProofs.book
        catch_up = monthly.entry(book, settlement.ADJ_KEY)
        cash = monthly.entry(book, settlement.FIX_KEY)
        current = dict(status="Current", later_entries=[])
        posted = dict(status="SupersededBy", later_entries=[catch_up, cash])
        self.assertFalse(settlement.impacts(book, current, 0))
        self.assertTrue(settlement.impacts(book, posted, -123))
        self.assertTrue(settlement.impacts(book, dict(posted, later_entries=[catch_up]), 0))
        self.assertFalse(settlement.impacts(book, dict(posted, later_entries=[cash]), 456))
        for observation in (current, dict(posted, later_entries=[catch_up])):
            with self.assertRaisesRegex(Indeterminate, "no matching posted cash adjustment"):
                settlement.impacts(book, observation, 1)
        for later in ([cash, catch_up], [cash, cash], [catch_up, cash, cash], ["a"*32, cash]):
            with self.assertRaises(Refusal):
                settlement.impacts(book, dict(posted, later_entries=later), 1)
        for wrong in (dict(posted, status="Current"), dict(current, status="SupersededBy")):
            with self.assertRaises(Refusal):
                settlement.impacts(book, wrong, 1 if wrong["later_entries"] else 0)
        with self.assertRaises(Refusal):
            settlement.impacts(book, posted, 0)
        with self.assertRaises(Refusal):
            settlement.impacts("ab"*16, posted, 456)

    def test_verify_both_sides_of_all_accounts(self):
        prior = {"131": [1000, 40], "489.2": [0, 1000], "403": [10, 0], "108": [0, 10]}
        current = {"131": [1000, 45], "489.2": [5, 1000], "403": [13, 0], "108": [0, 13]}
        report = dict(original=dict(cents=1000), revised=dict(cents=995), delta_cents=-5)
        self.assertEqual(settlement.gross_changes(prior, current, report, 3), {
            "131": {"debit": 0, "credit": 5}, "489.2": {"debit": 5, "credit": 0},
            "403": {"debit": 3, "credit": 0}, "108": {"debit": 0, "credit": 3},
        })
        for code in current:
            inflated = dict(current, **{code: [v+1 for v in current[code]]})
            with self.subTest(code=code), self.assertRaises(Refusal):
                settlement.gross_changes(prior, inflated, report, 3)
        with self.assertRaises(Refusal):
            settlement.gross_changes(prior, current, dict(report, delta_cents=5), 3)
        with self.assertRaises(Refusal):
            settlement.gross_changes(prior, current, report, 0)
        with self.assertRaises(Refusal):
            settlement.gross_changes(prior, dict(current, extra=[0, 0]), report, 3)

    def test_portable_amounts_are_book_scoped_and_gross(self):
        book = TransportProofs.book
        account = monthly.vertex(b"fa:vid:account:v1", bytes.fromhex(book), b"131")[::-1].hex()
        row = dict(account=account, code="131", debits="1000", credits="45", unit=0,
                   debits_pending="0", credits_pending="0")
        check = dict(scope="recomputation", check="trial_balance_row", detail=row)
        expected = {"131": [1000, 45]}
        self.assertEqual(settlement.compare_rows([check], book, expected), 1)
        for change in (dict(unit=False), dict(unit=1), dict(credits_pending="1"), dict(account="0"*32),
                       dict(debits="1001", credits="46"), dict(debits=1000), dict(code="403")):
            with self.subTest(change=change), self.assertRaises(Refusal):
                settlement.compare_rows([dict(check, detail=dict(row, **change))], book, expected)
        for checks in ([], [check, check], [dict(check, scope="signature")]):
            with self.assertRaises(Refusal):
                settlement.compare_rows(checks, book, expected)
        with self.assertRaises(Refusal):
            settlement.compare_rows([check], "ab"*16, expected)


class DownstreamReconciliation(unittest.TestCase):
    def test_cash_and_earlier_scenario_inputs_are_separate_even_when_offsetting(self):
        prior = ({"131": 500, "489.2": -500}, {})
        final = ({"131": 500, "489.2": -505, "182.3": 2, "114": 3}, {})
        gross = {"131": dict(debit=5, credit=0), "489.2": dict(debit=0, credit=5)}
        inputs = dict(deferral=2, premium=3)
        rows = downstream.movements(prior, final, gross, inputs, 0)
        self.assertEqual(rows["131"], dict(before=500, after=500, basis_inputs=-5,
                                          regulatory_adjustment=5, journal_adjustment=0))
        self.assertEqual(rows["489.2"]["regulatory_adjustment"], -5)
        self.assertEqual(rows["182.3"]["basis_inputs"], 2)
        with self.assertRaises(Refusal):
            downstream.movements(prior, final, gross, None, 0)
        with self.assertRaises(Refusal):
            downstream.movements(prior, final, {}, inputs, 0)

    def test_catch_up_and_tax_journal_recompute_without_a_plug(self):
        prior = ({"403": 125, "108": -125}, {"403": 25, "108": -25})
        current = ({"403": 279, "108": -279}, {"403": 56, "108": -56})
        gross = {"403": dict(debit=123, credit=0), "108": dict(debit=0, credit=123)}
        rows = downstream.movements(prior, current, gross, None, 31)
        self.assertEqual(rows["403"]["journal_adjustment"], 31)
        self.assertEqual(rows["108"]["journal_adjustment"], -31)
        for other in ((current[0], prior[1]), (prior[0], current[1]),
                      (current[0], {**current[1], "other": 1})):
            with self.assertRaises(Refusal):
                downstream.movements(prior, other, gross, None, 31)
        with self.assertRaises(Refusal):
            downstream.movements(prior, current, gross, None, 30)

    def test_tax_rule_must_be_for_the_exact_stock_even_when_cents_match(self):
        stock = dict(certificate="1"*64, net={"403": 102})
        saved = dict(parent_certificate=stock["certificate"], entry="a"*32, rule="b"*64,
                     reason="TaxBasis", native_reason="M1-TEMP-DEPRECIATION", adjustment_cents=26)
        (item, intent, assumption), = downstream.tax_item(saved, stock)
        self.assertEqual(item["changes"], {"403": 26, "108": -26})
        self.assertEqual(assumption["extra_cents"], 26)
        self.assertEqual(monthly.accumulate(intent["legs"]), {"403": [26, 0], "108": [0, 26]})
        for bad in (dict(parent_certificate="2"*64), dict(reason=basis.LOSS[0]),
                    dict(native_reason=basis.NATIVE), dict(adjustment_cents=25)):
            with self.subTest(bad=bad), self.assertRaises(Refusal):
                downstream.tax_item(dict(saved, **bad), stock)

    def test_equal_rule_amounts_do_not_make_their_sources_interchangeable(self):
        stock = dict(book="1"*32, certificate="a"*64, source={"rule": "b"*64},
                     net={"419.1": -1, "107": 3, "432": -2, "108": -1, "182.3": 1, "114": 1})
        inputs = dict.fromkeys(basis.DEFAULTS, 1)
        rules = {str(n)*64: dict(reason=reason, deltas=basis.changes(stock, inputs)[reason],
                                 entry=str(n)*32, income_change=-1, doc_commit="f"*64)
                 for n, reason in enumerate(basis.LOSS, 1)}
        saved = dict(book="3"*32, rules=rules)
        items = downstream.scenario_items(saved, stock, "loss", inputs)
        self.assertEqual({p["reason"] for _, _, p in items}, set(basis.LOSS))
        self.assertTrue(all(p["source"] == stock["source"]["rule"] for _, _, p in items))
        for bad in (dict(reason=basis.LOSS[1]), dict(deltas=rules["2"*64]["deltas"]),
                    dict(income_change=0)):
            altered = deepcopy(saved)
            altered["rules"]["1"*64].update(bad)
            with self.assertRaises(Refusal):
                downstream.scenario_items(altered, stock, "loss", inputs)


class RobotProtocol(unittest.TestCase):
    names = {0: "success", 2: "usage", 3: "refusal", 4: "environment",
             5: "foundation", 6: "conflict", 7: "safety", 8: "verification"}

    def test_dictionary_covers_each_exit_once(self):
        rows = [dict(code=code, name=name, meaning=name) for code, name in self.names.items()]
        self.assertEqual(check_exit_dictionary(dict(exit_codes=rows[::-1])), 8)
        for bad in (rows[:-1], rows + [rows[0]], [rows[1], *rows[1:]],
                    [dict(rows[0], code=False), *rows[1:]], [dict(rows[0], code=1), *rows[1:]],
                    [*rows[:-1], dict(rows[-1], name="safety")], [*rows[:-1], dict(rows[-1], meaning=" ")]):
            with self.assertRaises(Refusal):
                check_exit_dictionary(dict(exit_codes=bad))

    def test_pre_open_lease_conflict_is_only_an_unresolved_read(self):
        data = {"exit": 6, "class": "conflict", "refusal_id": "FA-REF-018"}
        conflict = dict(v=1, event="error", book=None, coordinate=None, certificate=None,
                        data=data, authority=dict(principal=None), warnings=[], next_actions=[])
        with self.assertRaisesRegex(Indeterminate, "writer lease held"):
            check_envelope(conflict, 6, "operator", recovery_read=True)
        with self.assertRaisesRegex(Refusal, "unexpected FA principal"):
            check_envelope(conflict, 6, "operator")
        for change in (dict(book="a"*32), dict(coordinate={}), dict(certificate="b"*64),
                       dict(authority={}), dict(authority=dict(principal="other")),
                       dict(data=dict(data, refusal_id="FA-REF-016")),
                       dict(data={**data, "class": "usage"}), dict(event="entry")):
            with self.subTest(change=change), self.assertRaises(Refusal) as error:
                check_envelope(dict(conflict, **change), 6, "operator", recovery_read=True)
            self.assertIs(type(error.exception), Refusal)

    def test_process_exit_must_match_the_event_code_and_class(self):
        for code, name in self.names.items():
            record = dict(v=1, event="error" if code else "capabilities", book=None, coordinate=None,
                          authority=dict(principal="operator"), certificate=None, warnings=[], next_actions=[],
                          data={"exit": code, "class": name} if code else {})
            check_envelope(record, code, "operator")
            for other in (*self.names, -1, 1, 9, False, 0.0):
                if type(other) is int and code == other:
                    continue
                with self.subTest(exit=code, status=other), self.assertRaises(Refusal):
                    check_envelope(record, other, "operator")
            for key in record:
                with self.subTest(exit=code, missing=key), self.assertRaises(Refusal):
                    check_envelope({k: v for k, v in record.items() if k != key}, code, "operator")
            if code:
                for bad in ({"exit": code, "class": "success"}, {"exit": float(code), "class": name},
                            {"exit": 0, "class": name}, {"class": name}):
                    with self.subTest(exit=code, data=bad), self.assertRaises(Refusal):
                        check_envelope(dict(record, data=bad), code, "operator")


class RecoveryLogs(unittest.TestCase):
    def test_unreachable_matrix_uses_registered_gates_without_claiming_faults(self):
        work = Path(tempfile.mkdtemp(prefix="fpl-fa-unavailable-"))
        path = work / "unavailable.ndjson"
        env = {k: v for k, v in os.environ.items() if not k.startswith("FPLINE_FA")}
        for name in ("FA", "FAD", "FA_VERIFY", "FA_COMPILER"):
            env["FPLINE_" + name] = str(work / name)
        env.update(BIG_SCRATCH=str(work), FPLINE_TESTLOG_OUT=str(path))
        output = subprocess.check_output(
            [sys.executable, "-B", str(ROOT / "tests/e2e/fa_conformance_harness.py")], env=env)
        report = json.loads(output)
        status = json.loads((Path(report["work"]) / "admission.json").read_bytes())
        raw = path.read_bytes()
        records = list(map(json.loads, raw.splitlines()))
        registry = tomllib.loads((ROOT / "registries/gates.toml").read_text())
        gates = {g["id"] for g in registry["gate"]}
        self.assertFalse(status["admitted"])
        self.assertEqual(report["verdict"], "NOT-RUN")
        self.assertEqual(status["log_digest"], tl.blake3_bytes(raw))
        self.assertEqual(records[0]["inputs"]["mutation_library"], tl.blake3_file(str(SAT / "recovery.py")))
        self.assertTrue(all(r["fault"] is None for r in records))
        self.assertTrue(all(r["gate"] in gates for r in records[1:-1]))
        rows = [r for r in records if r["step"].startswith("fa_acc_")]
        self.assertCountEqual([r["step"] for r in rows], [n.lower().replace("-", "_") for n in ROWS])
        for row in rows:
            self.assertEqual((row["gate"], row["verdict"], row["reason"]),
                             ("INT-FA-PL-001", "NOT-RUN", "fa_unreachable"))
        for name in ("GATE-FA-01", "KILL-FA-SCALE", "KILL-FA-FIT"):
            self.assertEqual([r["verdict"] for r in records if r["gate"] == name], ["NOT-RUN"])

    def test_recovery_requires_the_same_preflight_schedules(self):
        runs = [dict(seed=seed, trace=tl.blake3_hex(seed.encode())) for seed in ("42", "43")]
        cases = [dict(r, entry=i) for i, r in enumerate(runs)]
        check_schedules(runs, cases)
        for altered in (cases[::-1], cases[:1], [cases[0], dict(cases[1], trace=cases[0]["trace"])]):
            with self.assertRaisesRegex(Refusal, "preflight"):
                check_schedules(runs, altered)

    def test_recovery_records_bind_each_seed_to_its_dispatch(self):
        # Exercise the real writer and validator on log data only. No FA admission.
        pins = {}
        log = start_log(pins)
        cases = [dict(seed=seed, runtime="LabRuntime", trace=tl.blake3_hex(seed.encode()),
                      pending_blake3=tl.blake3_hex(("pending-" + seed).encode())) for seed in ("42", "43")]
        passed = dict(gate="INT-FA-PL-001", verdict="PASS", cmp_op="eq", elapsed_ms=0,
                      expected=dict(t="bool", v=True, src="spec:BD-196"), observed=dict(t="bool", v=True),
                      reason=None, refusal=None, exec_rec=None)
        for case in cases:
            log.emit(step="recovery." + case["seed"], **passed, **recovery_fields(pins, case))
        log.emit(step="fa_acc_pl_19", inputs=pins, decision="none", fault=None, **passed)
        path = Path(tempfile.mkdtemp(prefix="fpl-fa-log-")) / "controls.ndjson"
        log.finish_and_write(str(path))
        raw = path.read_bytes()
        records = list(map(json.loads, raw.splitlines()))
        check_recovery_log(records, cases)
        digest = tl.blake3_file(str(SAT / "recovery.py"))
        classes = {"lost_reply": dict(trials=1, controls=["FA-ACC-PL-19"]),
                   "late_commit": dict(trials=1, controls=["FA-ACC-PL-19"])}
        tl.validate_log_bytes(raw, expected_bead="BD-196", expected_bin_digests={},
                              fault_library=dict(library_digest=digest, classes=classes))
        self.assertEqual([r["fault"]["class"] for r in records[1:3]], list(classes))
        for index, field, key, value in (
            (0, "inputs", "mutation_library", None), (0, "inputs", "mutation_library", tl.blake3_bytes(b"other")),
            (1, "fault", "library", tl.blake3_bytes(b"other")), (1, "fault", "class", "late_commit"),
            (1, "fault", "trial", 1), (2, "fault", "control", "FA-ACC-PL-18"),
            (2, "seed", "value", "42"), (2, "inputs", "lab_trace", records[1]["inputs"]["lab_trace"]),
            (1, "inputs", "pending", records[2]["inputs"]["pending"]),
        ):
            changed = deepcopy(records)
            if value is None:
                del changed[index][field][key]
            else:
                changed[index][field][key] = value
            with self.subTest(index=index, key=key, value=value), self.assertRaises((Refusal, AssertionError)):
                check_recovery_log(changed, cases)
        for altered in (records[:1] + records[2:], records[:2] + records[1:],
                        [records[0], records[2], records[1], *records[3:]]):
            with self.assertRaises(Refusal):
                check_recovery_log(altered, cases)
        with self.assertRaises(Refusal):
            check_recovery_log(records, [])
        for altered in (dict(cases[0], seed="44"), dict(cases[0], runtime="reference")):
            with self.assertRaises(Refusal):
                recovery_fields(pins, altered)


class Controls(unittest.TestCase):
    def test_receipts_reject_ambiguous_amounts_and_unbounded_inputs(self):
        for invalid in (None, "1", [], [True], [None], [1.0], ["1"], [0], [-1], [10**12+1], [1]*65):
            with self.subTest(value=invalid), self.assertRaises(Refusal):
                monthly.receipt_rows(invalid)
        self.assertEqual(len(monthly.receipt_rows([10**12]*64)), 128)
        with self.assertRaisesRegex(Refusal, "signed outbox"):
            detail_coverage(None, None, dict(mode="fa-only", differential_episodes=0))

    def test_repeat_receipts_fold_without_netting_sides_or_losing_dimensions(self):
        rows = monthly.receipt_rows([100, 100, 301])
        self.assertEqual(monthly.gross_legs(rows), monthly.receipt_rows([501]))
        rows.extend([monthly.leg("credit", "131", 10), monthly.leg("debit", "131", 10, True)])
        gross = monthly.gross_legs(rows)
        self.assertEqual(gross, monthly.receipt_rows([501]) + rows[-2:])
        monthly.check_summary(gross, reversed(gross))
        for changed in (gross[:-1], gross + gross[:1], monthly.receipt_rows([500]) + rows[-2:],
                        [dict(gross[0], side="credit"), *gross[1:]],
                        [*gross[:-1], dict(gross[-1], dimensions={})]):
            with self.subTest(changed=changed), self.assertRaisesRegex(Refusal, "FPLINE-REF-513"):
                monthly.check_summary(gross, changed)
        for invalid in (dict(amount="1.00 EUR"), dict(entity="other"), dict(side="dr")):
            with self.subTest(invalid=invalid), self.assertRaises(Refusal):
                monthly.gross_legs([dict(rows[0], **invalid), *rows[1:]])
        with self.assertRaises(Refusal):
            monthly.gross_legs(rows[:6:2])
        with self.assertRaises(Refusal):
            monthly.gross_legs([monthly.leg("debit", str(i), 1) for i in range(33)])

    def test_close_amounts_and_tax_rounding(self):
        for invalid in (True, None, 0, -1, 1.25, "1", 10**12 + 1):
            with self.subTest(value=invalid), self.assertRaises(Refusal):
                closing.legs(invalid)
        self.assertEqual(monthly.accumulate(closing.legs(123)), {"403": [123, 0], "108": [0, 123]})
        self.assertEqual([closing.quarter(n) for n in range(8)], [0, 0, 0, 1, 1, 1, 2, 2])
        with self.assertRaisesRegex(Refusal, "signed outbox"):
            close_coverage(None, dict(mode="fa-only", differential_episodes=0))

    def test_close_recomputes_whole_provision_and_preserves_cash(self):
        def view(income, extra):
            return dict(regulatory=dict(operating_income=income), gaap=dict(pretax_income=income),
                        tax=dict(extra_depreciation=extra, illustrative_income=income-extra),
                        investor=dict(cash_operating_surplus=200))

        # 5 cents + 1 cent gives 6/4 rounded to 2. Rounding the change
        # separately would incorrectly leave the tax provision at 1.
        prior = view(100, 1)
        current = view(99, 2)
        self.assertEqual(closing.measure(prior, current, 5, 1), dict(
            regulatory_operating_income=-1, gaap_pretax=-1, tax_income=-2,
            additional_tax_depreciation=1, cash_operating_surplus=0))
        for bad in (view(99, 1), view(98, 2), dict(current, investor=dict(cash_operating_surplus=199)),
                    dict(current, tax=dict(extra_depreciation=2, illustrative_income=98))):
            with self.subTest(bad=bad), self.assertRaises(Refusal):
                closing.measure(prior, bad, 5, 1)

    def test_acknowledgement_binds_scope_plan_and_publication(self):
        intent = dict(book="a"*32, entry="b"*32, principal="operator", period="FY2026-P03",
                      snapshot_seq=10, plan_digest="c"*64, certificate_digest="d"*64)
        data = dict(vid=intent["entry"], already_recorded=False, recorded_at=11,
                    period=intent["period"], plan_digest=intent["plan_digest"],
                    certificate_digest=intent["certificate_digest"], entry_digest="e"*64)
        envelope = dict(v=1, event="plan_committed", book=intent["book"],
                        authority=dict(principal="operator"), certificate=None, warnings=[], next_actions=[],
                        coordinate=dict(branch="trunk", known_at=11), data=data)
        raw = encode(envelope)
        self.assertEqual(validate_reply(raw, intent), data)
        for field, change in (("book", "1"*32), ("entry", "2"*32), ("principal", "other"),
                              ("period", "FY2026-P04"), ("snapshot_seq", 11),
                              ("plan_digest", "3"*64), ("certificate_digest", "4"*64)):
            with self.subTest(field=field), self.assertRaises(Refusal):
                validate_reply(raw, {**intent, field: change})
        for alteration in (dict(v=True), dict(event="entry"), dict(authority=[]), dict(warnings={}),
                           dict(extra=True), dict(next_actions=None), dict(certificate=1), dict(coordinate=None),
                           dict(coordinate=dict(branch="shadow", known_at=11)),
                           dict(coordinate=dict(branch="trunk", known_at=12)),
                           dict(data=dict(data, already_recorded=True)),
                           dict(data=dict(data, recorded_at=11.0))):
            with self.subTest(alteration=alteration), self.assertRaises(Refusal):
                validate_reply(encode({**envelope, **alteration}), intent)
        for malformed in (raw[:-1], raw + b"\n" + raw, b'{"v":1,' + raw[1:]):
            with self.assertRaises(ValueError):
                validate_reply(malformed, intent)

    def test_reference_recovery_cannot_satisfy_signed_lab_gate(self):
        with self.assertRaisesRegex(Refusal, "signed recovery"):
            recovery_coverage(None, dict(mode="fa-only", differential_episodes=0), None, None)

    def test_basis_inputs_are_complete_positive_integer_cents(self):
        inputs = {"lease": 8, "deferral": 1, "removal": 2, "premium": 3}
        self.assertEqual(basis.check_inputs(inputs), inputs)
        for cents in (True, 0, -1, 1.5, 10**12 + 1, "12"):
            with self.subTest(cents=cents), self.assertRaises(Refusal):
                basis.check_inputs(dict(inputs, deferral=cents))
        for wrong in (None, {}, dict(inputs, tax=1), {"deferral": 1}):
            with self.subTest(wrong=wrong), self.assertRaises(Refusal):
                basis.check_inputs(wrong)
        with self.assertRaises(Refusal):
            json.loads('{"premium":1,"premium":2}', object_pairs_hook=unique)

    def test_basis_scenarios_distinguish_identical_amounts(self):
        inputs = dict.fromkeys(basis.DEFAULTS, 1)
        net = {"419.1": -1, "107": 3, "432": -2, "108": -1, "182.3": 1, "114": 1}
        deltas = basis.changes(dict(net=net), inputs)
        self.assertEqual(deltas, {
            "ASC980-NotApplied": {"182.3": -1, "407.3": 1},
            "AFUDC-EquityVsCapInt": {"107": -1, "419.1": 1},
            "CostOfRemovalReclass": {"108": 1, "254": -1},
            "AcqAdjVsPushdown": {"114": -1, "SIM-GW": 1},
            "LeaseClassification": {"SIM-LEASE": -1, "SIM-ROU": 1},
        })
        self.assertEqual(sum(basis.income(deltas[k]) for k in basis.LOSS), -2)
        self.assertTrue(all(basis.income(deltas[k]) == 0 for k in basis.PRESENTATION))
        for key in ("108", "182.3", "107", "114", "419.1"):
            with self.subTest(key=key), self.assertRaises(Refusal):
                basis.changes(dict(net={**net, key: 0}), inputs)

    def test_domain_reason_requires_the_exact_retained_workpaper(self):
        paper = dict(reason="LeaseClassification", native="STAT-RECLASS")
        item = dict(rule="a"*64, commitment="b"*64, paper=paper)
        read = dict(oid=item["rule"], doc_commit=item["commitment"], kind="Workpaper",
                    grade="AgentUpload", view="full", bytes_hex=encode(paper).hex())
        self.assertEqual(basis.read_rule(read, item), "LeaseClassification")
        for changed in (dict(oid="c"*64), dict(doc_commit="c"*64), dict(view="metadata"),
                        dict(bytes_hex=encode(dict(paper, reason="AcqAdjVsPushdown")).hex())):
            with self.subTest(changed=changed), self.assertRaises(Refusal):
                basis.read_rule({**read, **changed}, item)
        with self.assertRaises(Refusal):
            basis.read_rule(dict(read, bytes_hex=encode({"reason": "TaxBasis"}).hex()),
                            dict(item, paper={"reason": "TaxBasis"}))

    def test_portable_source_is_distinct_and_preserves_the_entire_bridge(self):
        native = dict(parent_source_digest="a"*64, bridge_digest="b"*64, bytes="0102")
        portable = dict(native, parent_source_digest="c"*64)
        self.assertEqual(basis.compare_sources(native, portable), "c"*64)
        for bad in (native, dict(portable, bytes="0103"), dict(portable, parent_source_digest="0"*64),
                    dict(portable, bridge_digest="f"*64)):
            with self.subTest(bad=bad), self.assertRaises(Refusal):
                basis.compare_sources(native, bad)
        with self.assertRaises(Refusal):
            reason_coverage(dict(mode="fa-only", differential_episodes=0))

    def test_page_700_residual_and_signed_components(self):
        annual = page700.source(2025)
        summary = page700.reconcile(annual)
        self.assertEqual(summary["operating_income"], 30_400_000_000)
        self.assertEqual(summary["total_cost_of_service"], 49_500_000_000)
        self.assertEqual(summary["revenue_less_cos"], 4_800_000_000)
        self.assertEqual(summary["regulatory_adjustments"]["4"], -90_000_000)
        for field in ("l9_total_cos", "p600_barrels", "p601_barrel_miles"):
            with self.subTest(field=field), self.assertRaises(Refusal):
                page700.reconcile({**annual, field: annual[field] + 1})
        with self.assertRaises(Refusal):
            page700.reconcile(dict(annual, l4_def_earn=abs(annual["l4_def_earn"])))
        with self.assertRaises(Refusal):
            page700.reconcile(dict(annual, cer_barrels=0))
        with self.assertRaises(Refusal):
            page700.source(2026)

    def test_probe_unreachable_reports_not_run(self):
        self.assertEqual(probe({"fa": "a", "fad": None}, {"fa": "a", "fad": "b"}), "fa_unreachable")

    def test_reference_replay_requires_both_pins_but_no_daemon(self):
        pins = {"fa": "a"*64, "fa-verify": "b"*64, "fad": "c"*64}
        observed = dict(pins, fad=None)
        self.assertIsNone(replay_blocker(observed, pins))
        self.assertEqual(probe(observed, pins), "fa_unreachable")
        for name in ("fa", "fa-verify"):
            self.assertEqual(replay_blocker({**observed, name: None}, pins), "fa_unreachable")
            self.assertEqual(replay_blocker({**observed, name: "d"*64}, pins), "pin_mismatch")
            for invalid in ("", None, "x"*64, "a"*63):
                self.assertEqual(replay_blocker(observed, {**pins, name: invalid}), "missing_replay_pins")

    def test_reference_replay_cannot_replace_a_signed_matrix_row(self):
        states = {"reference.replay": {"verdict": "PASS"}}
        self.assertEqual(admission(states), "NOT-RUN")
        for row in ROWS:
            partial = {k: {"verdict": "PASS"} for k in ROWS if k != row}
            self.assertEqual(admission({**partial, **states}), "NOT-RUN")

    def test_pin_mismatch_reports_not_run(self):
        pins = {"fa": "a", "fad": "b"}
        self.assertEqual(probe(dict(pins, fa="c"), pins), "pin_mismatch")
        self.assertIsNone(probe(pins, pins))

    def test_incomplete_matrix_never_admits(self):
        states = {r: {"verdict": "PASS"} for r in ROWS[:-1]}
        self.assertEqual(admission(states), "NOT-RUN")
        states[ROWS[-1]] = {"verdict": "NOT-RUN"}
        self.assertEqual(admission(states), "NOT-RUN")
        states[ROWS[-1]] = {"verdict": "PASS"}
        self.assertEqual(admission(states), "PASS")
        states[ROWS[0]] = {"verdict": "FAIL"}
        self.assertEqual(admission(states), "FAIL")

    def test_kill_scale_threshold(self):
        self.assertIsNone(scale_trigger([2_100_000_000] * 9999))
        self.assertFalse(scale_trigger([1_900_000_000] * 10000))
        self.assertFalse(scale_trigger([2_000_000_000] * 9900 + [2_100_000_000] * 100))
        self.assertTrue(scale_trigger([2_100_000_000] * 101 + [1_900_000_000] * 9899))

    def test_chart_import_refused_maps_kill_fit(self):
        self.assertIsNone(fit_trigger(None))
        self.assertIsNone(fit_trigger(True))
        self.assertEqual(fit_trigger(False), "management_chart_with_mapped_ferc_account")

    def test_concurrent_dispatch_has_only_one_winner(self):
        path = Path(tempfile.mkdtemp(prefix="fpl-dispatch-")) / "slot.pending"

        def claim(i):
            try:
                persist(path, bytes([i]))
                return i
            except FileExistsError:
                return None

        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as executor:
            winners = [i for i in executor.map(claim, range(8)) if i is not None]
        self.assertEqual(winners, list(path.read_bytes()))
        self.assertEqual(len(winners), 1)
        self.assertIsNone(claim(10))


if __name__ == "__main__":
    unittest.main()
