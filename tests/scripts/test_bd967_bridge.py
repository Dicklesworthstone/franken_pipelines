"""BD-967 verifier controls. These samples never qualify as process evidence."""
from copy import deepcopy
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "e2e"))
import bd_967 as d
from bridge_m0 import Mismatch, digest, execution, single_chunk, tl


class IdentityTests(unittest.TestCase):
    def test_successful_coverage_cannot_replace_underlying_checks(self):
        steps = [s for group in d.bridge.CASE_STEPS.values() for s in group]
        rows = {name: {"verdict": "PASS"} for name in steps + ["coverage"]}
        self.assertEqual(len(d.bridge.CASE_STEPS), 7)
        d.validate_scenarios(rows)
        for name in steps:
            with self.subTest(missing=name), self.assertRaises(Mismatch):
                d.validate_scenarios({k: v for k, v in rows.items() if k != name})
        with self.assertRaises(Mismatch):
            d.validate_scenarios({**rows, "warm.startup": {"verdict": "NOT-RUN"}})

    def test_replaced_file_is_rejected_before_launch(self):
        path = Path(tempfile.mkdtemp(prefix="bd967-")) / "artifact"
        path.write_bytes(b"first")
        # No candidate runs. Exercise the prelaunch identity guard on an ordinary file.
        driver = object.__new__(d.ContinuousBridge)
        driver.executables = {"fpline": path}
        driver.artifacts = {"fpline": d.bridge.artifact_identity(path)}
        self.assertEqual(driver.executable("fpline"), str(path))
        path.write_bytes(b"changed")
        with self.assertRaises(Mismatch):
            driver.executable("fpline")

    def test_exit_response_digest_and_refusal_are_jointly_required(self):
        out = tl.blake3_bytes(b'{"event":"refusal","verb":"gate.register"}\n')
        proc = execution("fpline", digest("cli"), ["gate", "register"], 7, None, None)
        proc.update(outcome="envelope", envelope_event="refusal", envelope_digest=out)
        row = {"exec": proc, "inputs": {"stdout": out}, "refusal": {"code": "FPLINE-REF-306"}}
        d.validate_output("gate.denied", row)
        for field, bad in (("exit", 0), ("signal", 9), ("envelope_digest", digest("other")),
                           ("envelope_event", "result"), ("outcome", "exit_no_envelope")):
            with self.subTest(field=field), self.assertRaises(Mismatch):
                d.validate_output("gate.denied", dict(row, exec={**proc, field: bad}))
        with self.assertRaises(Mismatch):
            d.validate_output("gate.denied", dict(row, refusal={"code": "FPLINE-REF-542"}))

    def test_cross_build_and_cross_profile_substitutions(self):
        rev = "1" * 40
        pins = {k: digest(k) for k in ("fpline", "fplined", "xtask")}
        identities = set()
        for profile in ("m0", "m0-kill-fsql"):
            expected = dict(pins, revision=rev, profile=profile)
            identities.add(d.candidate(expected, rev, profile, pins))
            for field in expected:
                with self.subTest(profile=profile, field=field), self.assertRaises(Mismatch):
                    d.candidate({k: v for k, v in expected.items() if k != field}, rev, profile, pins)
            for name in pins:
                with self.subTest(binary=name), self.assertRaises(Mismatch):
                    d.candidate(expected, rev, profile, {**pins, name: digest("other-build")})
            with self.assertRaises(Mismatch):
                d.candidate(expected, "2" * 40, profile, pins)
            with self.assertRaises(Mismatch):
                d.candidate(expected, rev, "m0" if profile != "m0" else "m0-kill-fsql", pins)
        self.assertEqual(len(identities), 2)

    def test_independent_launch_counts_and_lost_transactions(self):
        # Derive counts from the workload, independently of the verifier's named set.
        roles = d.expected_processes()
        self.assertEqual({bin: list(roles.values()).count(bin) for bin in set(roles.values())},
                         {"xtask": 9, "fplined": 12, "fpline": 73})
        rows = {name: {"exec": {"bin": binary}} for name, binary in roles.items()}
        for name in ("worker.publish.result", "worker.raw", "worker.once", "worker.recovered",
                     "candidate.pins", "registry.parity", "reopen.once", "reopen.raw_match"):
            rows[name] = {"exec": None, "expected": {"v": "ok"}, "observed": {"v": "ok"}}
        rows["coverage"] = {"exec": None, "verdict": "PASS"}
        d.validate_inventory(rows)
        for missing in rows.keys() - {"coverage"}:
            with self.subTest(missing=missing), self.assertRaises(Mismatch):
                d.validate_inventory({k: v for k, v in rows.items() if k != missing})
        with self.assertRaises(Mismatch):
            d.validate_inventory(dict(rows, orphan=rows["worker.publish"]))
        with self.assertRaises(Mismatch):
            d.validate_inventory({**rows, "daemon.warm": rows["warm.doctor"]})
        rows["worker.raw"]["observed"]["v"] = "absent"
        with self.assertRaises(Mismatch):
            d.validate_inventory(rows)

    def test_each_request_is_once_and_has_a_wire_verb(self):
        groups = d.requests()
        self.assertEqual({k: len(v) for k, v in groups.items()},
                         dict(initial=17, warm=9, missing=9, corrupt=9, lost=1, reopen=4))
        names = [s for group in groups.values() for s in group]
        offline = {"docs.offline", "offline.stopped"}
        for verb in d.bridge.SURFACES:
            offline.update(("docs." + verb, "schema." + verb))
        self.assertCountEqual(names, [s for s, b in d.expected_processes().items()
                                      if b == "fpline" and s not in offline])
        self.assertEqual([d.wire_verb(k) for k in groups["initial"][:9]],
                         ["explain.id", "world.show", "question.run", "obligation.list",
                          "gate.register", "gate.register", "filing.ingest", "filing.ingest", "filing.ingest"])

    def test_socket_pair_order_role_and_command(self):
        sock, root = digest("socket-1"), digest("root")
        common = dict(socket=sock, world=root, endpoint=digest("one.sock"))
        rows = {"daemon.reopen": {"inputs": common, "seq": 6, "exec": {"exit": 0,
                "argv": ["fplined", "--role", "daemon", "--socket", "one.sock", "--max-requests", "2"]}}}
        steps = ["reopen.retry", "reopen.show"]
        for i, (name, args, verb, role) in enumerate([
            (steps[0], ["gate", "register"], "gate.register", "ci"),
            (steps[1], ["gate", "show"], "gate.show", "operator"),
        ], 1):
            rows[name] = {"exec": {"argv": ["fpline", *args]}, "seq": i,
                          "inputs": dict(common, request=digest([sock, i, verb, args, role]))}
        self.assertEqual(d.validate_socket(rows, "reopen", steps, root), sock)
        for field in ("world", "socket", "request", "endpoint"):
            changed = deepcopy(rows)
            changed[steps[1]]["inputs"][field] = digest("other")
            with self.subTest(field=field), self.assertRaises(Mismatch):
                d.validate_socket(changed, "reopen", steps, root)
        for k, pos in (("daemon.reopen", -1), ("daemon.reopen", 4), (steps[1], 2)):
            changed = deepcopy(rows)
            changed[k]["exec"]["argv"][pos] = "other"
            with self.assertRaises(Mismatch):
                d.validate_socket(changed, "reopen", steps, root)
        changed = deepcopy(rows)
        changed[steps[0]]["inputs"]["request"] = digest([sock, 1, "gate.register", ["gate", "register"], "operator"])
        with self.assertRaises(Mismatch):
            d.validate_socket(changed, "reopen", steps, root)
        rows[steps[0]]["seq"] = 3
        with self.assertRaises(Mismatch):
            d.validate_socket(rows, "reopen", steps, root)

    def test_lost_ack_cannot_carry_a_success_frame(self):
        pins = {"fpline": digest("cli")}
        rec = execution("fpline", pins["fpline"], ["gate", "register"], 5, "anc_0000000000000001", None)
        rec["outcome"] = "indeterminate_write"
        tl.validate_exec(rec, pins, 1)
        with self.assertRaises(AssertionError):
            tl.validate_exec(dict(rec, envelope_digest=digest("reply"), envelope_event="result"), pins, 1)


class StorageTests(unittest.TestCase):
    def test_byte_exact_public_object_and_filing_identity(self):
        self.assertEqual(single_chunk(d.BODY), (
            "f62b978fcce1ba7a60c51b047984fbbf124603fffcd6fd1972d14d78b1f61679",
            "6a550043329b99e2451e73d9519c8535aef72c3dd983a0266b709a32d2ab026f"))
        root = Path(tempfile.mkdtemp(prefix="bd967-"))
        chunks = root / "cas/chunks"
        chunks.mkdir(parents=True)
        content = b'{"fact_id":"fact1","amount_mantissa":"17","company_id":"C001060","report_year":2025}'
        chunk, leaf = single_chunk(content)
        path = chunks / (chunk + ".chunk")
        path.write_bytes(content)
        entry = ["17", 1, leaf]
        self.assertEqual(d.filing_source(root, "fact1", entry), path)
        with self.assertRaises(Mismatch):
            d.filing_source(root, "fact2", entry)
        path.write_bytes(content.replace(b"17", b"18"))
        with self.assertRaises(Mismatch):
            d.filing_source(root, "fact1", entry)

    def test_checkpoint_is_disposable_but_each_durable_context_matters(self):
        root = Path(tempfile.mkdtemp(prefix="bd967-"))
        paths = {}
        for name in ("CELL-FIL", "CELL-SRC", "CELL-GATE"):
            with self.assertRaises(Mismatch):
                d.physical(root)
            path = root / "ledger" / name / "gen-000001.seg"
            path.parent.mkdir(parents=True)
            path.write_bytes(name.encode())
            paths[name] = path
        baseline = d.physical(root)
        (root / "projection").mkdir()
        (root / "projection/snapshot.fproj").write_bytes(b"damaged")
        self.assertEqual(d.physical(root), baseline)
        for name, path in paths.items():
            before = d.physical(root)
            with path.open("ab") as out:
                out.write(b"+")
            after = d.physical(root)
            self.assertEqual([k for k in before if before[k] != after[k]], [name])


if __name__ == "__main__":
    unittest.main(verbosity=2)
