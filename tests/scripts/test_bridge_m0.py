"""Isolated bridge controls. No daemon, credentials or build tools are needed."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "e2e"))
import bridge_m0 as b


class BridgeTests(unittest.TestCase):
    def setUp(self):
        self.response = dict(v=1, mode="shadow", data={}, certificate=None, anchor=None,
                             verb="doctor.run", refusal=None, event="result", next_actions=[],
                             flags=dict.fromkeys(b.FLAGS, False), warnings=[])

    def wire(self, **updates):
        return json.dumps(dict(self.response, **updates)).encode() + b"\n"

    def test_reject_wrong_status_verb_and_frame(self):
        good = self.wire()
        self.assertEqual(b.envelope(good, 0, "doctor.run"), self.response)
        for wire, status in ((good, 1), (good, 4), (good, -9), (good + good, 0), (good[:-1], 0),
                             (self.wire(verb="gate.show"), 0), (self.wire(v=True), 0),
                             (good.replace(b'"v": 1', b'"v": 1, "v": 1'), 0)):
            with self.subTest(status=status, wire=wire), self.assertRaises(b.Mismatch):
                b.envelope(wire, status, "doctor.run")

    def test_missing_or_truthy_protected_fields(self):
        self.assertEqual(len(b.FLAGS), 10)
        for flag in b.FLAGS:
            fields = dict(self.response["flags"])
            del fields[flag]
            for invalid in (fields, {**fields, flag: True}, {**fields, flag: 0}):
                with self.subTest(flag=flag), self.assertRaises(b.Mismatch):
                    b.envelope(self.wire(flags=invalid), 0, "doctor.run")

    def test_refusal_requires_exact_code_and_exit(self):
        wire = self.wire(event="refusal", refusal={"code": "FPLINE-REF-542", "title": "WriterDegraded"})
        self.assertEqual(b.envelope(wire, 4, "doctor.run", 542)["event"], "refusal")
        for code, status in ((306, 4), (542, 7), (None, 4)):
            with self.assertRaises(b.Mismatch):
                b.envelope(wire, status, "doctor.run", code)

    def test_stack_control_changes_only_one_feature_edge(self):
        clean, changed = b.stack_fixture(Path(tempfile.mkdtemp(prefix="bd956-stack-")))
        self.assertEqual(clean[:-1], changed[:-1])
        first, second = [b.decode(Path(args[-1]).read_bytes()) for args in (clean, changed)]
        graph, = [p["features"] for p in second["packages"] if p["name"] == "blake3"]
        self.assertEqual(graph["default"], ["std", "rayon"])
        self.assertEqual(graph["rayon"], ["dep:rayon-core"])
        graph["default"].remove("rayon")
        self.assertEqual(first, second)

    def test_absent_execution_bad_pin_duplicate_or_missing_scenario(self):
        def row(name, rec=None):
            return {"step": name, "exec": rec, "verdict": "PASS"}
        pins = {k: b.digest(k) for k in ("fpline", "fplined", "xtask")}
        rows = [row(k, b.execution(k, v, [], 0, None, None)) for k, v in pins.items()]
        rows += [row("scenario." + name) for name in b.CASES] + [row("coverage"), row("run.end")]
        b.validate_steps(rows, pins)
        for i in range(len(rows)):
            with self.subTest(i=i), self.assertRaises(b.Mismatch):
                b.validate_steps(rows[:i] + rows[i+1:], pins)
        with self.assertRaises(b.Mismatch):
            b.validate_steps([rows[4]] + rows, pins)
        for key in ("bin_digest", "argv", "exit"):
            broken = dict(rows[1]["exec"])
            del broken[key]
            with self.assertRaises(AssertionError):
                b.validate_steps([rows[0], row("fplined", broken), *rows[2:]], pins)
        with self.assertRaises(AssertionError):
            b.validate_steps(rows, dict(pins, xtask=pins["fpline"]))


if __name__ == "__main__":
    unittest.main(verbosity=2)
