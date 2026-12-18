"""BD-276 reader invariants. Synthetic records here exercise joins, never live admission."""

import json
from pathlib import Path
import unittest

import rule9_evidence as ev
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "data/fixtures/testlog/early/BD-010.ndjson"


def source(raw):
    rows = [json.loads(line) for line in tl.ndjson_lines(raw)]
    log, trace = tl.validate_log_bytes(raw, expected_bead="BD-010", expected_bin_digests={})
    return rows[0]["inputs"], {"valid": True, "log_digest": log, "trace_digest": trace}


def encode(rows):
    return ("\n".join(map(tl.canonical_json, rows)) + "\n").encode()


class Qualification(unittest.TestCase):
    def test_probe_execution_is_canonical_and_excludes_private_paths(self):
        digest = tl.blake3_bytes(b"testlog binary pin")
        env = {"LANG": "C.UTF-8", "TZ": "UTC", "FPLINE_BD276_SOURCE": "BD-021",
               "FPLINE_BD276_CAS": "/private/cas", "FPLINE_BD276_ORACLES": "/private/oracles"}
        for code in (0, 8):
            execution = ev.probe_execution(["--exact", "bd276_rust_validator_probe"], digest, env, code)
            tl.validate_exec(execution, {"testlog": digest}, 1)
            self.assertEqual(execution["exit"], code)
            self.assertEqual(list(execution["env"]), ["FPLINE_BD276_SOURCE", "LANG", "TZ"])
            self.assertNotIn("/private/", tl.canonical_json(execution))

    def test_sweep_is_upstream_only_and_deduplicates_diamonds(self):
        def row(bead, refs, reason=None):
            return {"id": bead, "external_ref": bead, "status": "closed" if reason else "open",
                    "close_reason": reason, "dependencies": [{"type": "blocks", "depends_on_id": r} for r in refs]}

        pin = tl.blake3_bytes(b"early log")
        rows = [row("BD-276", ["BD-042", "BD-010"]), row("BD-042", ["BD-001", "BD-002"]),
                row("BD-010", ["BD-001"], "gate gtr_existing"), row("BD-001", [], "log_digest=" + pin),
                row("BD-002", [], "central CI"), row("BD-099", [], "testlog " + pin)]
        rows[0]["dependencies"].append({"type": "related", "depends_on_id": "BD-099"})
        expected = {"upstream": 4, "sweep": {"BD-001": pin}, "unresolved": ["BD-002"], "pending": ["BD-042"],
                    "absent": ["BD-021", "BD-030", "BD-031", "BD-039", "BD-040", "BD-097"]}
        self.assertEqual(ev.sweep_closure(rows), expected)
        self.assertEqual(ev.sweep_closure(reversed(rows)), expected)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            ev.sweep_closure(rows[:4])
        rows[3]["dependencies"] = [{"type": "blocks", "depends_on_id": "BD-276"}]
        with self.assertRaisesRegex(ValueError, "cyclic"):
            ev.sweep_closure(rows)

    def test_output_cannot_replace_graph_source_or_replay_artifacts(self):
        graph = ROOT / ".beads/issues.jsonl"
        for target in (graph, FIXTURE, FIXTURE.parent / "rerun" / FIXTURE.name,
                       FIXTURE.parent / "repeat" / ".." / "repeat" / FIXTURE.name):
            with self.subTest(target=target), self.assertRaisesRegex(ValueError, "overwrite"):
                ev.protect_inputs(target, graph, FIXTURE.parent, ev.EARLY_BEADS)
        ev.protect_inputs(FIXTURE.with_name("qualification.ndjson"), graph, FIXTURE.parent, ev.EARLY_BEADS)

    def test_candidate_and_shape_are_distinct_even_at_an_identical_commit(self):
        raw = FIXTURE.read_bytes()
        pins, report = source(raw)
        commit, stack = pins["commit"], pins["stack_lock"]
        self.assertEqual(ev.inspect_source(raw, "BD-010", report, commit, stack, {report["log_digest"]}), "wrong_cut")
        self.assertEqual(ev.inspect_source(raw, "BD-010", report, tl.blake3_bytes(b"another"), stack, set()), "wrong_cut")
        self.assertEqual(ev.inspect_source(raw, "BD-021", report, commit, stack, set()), "wrong_cut")
        self.assertEqual(ev.inspect_source(raw, "BD-010", {"valid": False}, commit, stack, set()), "invalid_log")
        # Generate a new, current-format stream independently of the shape pins.
        rows = list(map(json.loads, tl.ndjson_lines(raw)))
        candidate = tl.blake3_bytes(b"reader-test-candidate")
        rows[0]["inputs"]["commit"] = candidate
        rows[0]["inputs_digest"] = tl.blake3_bytes(tl.canonical_json(rows[0]["inputs"]).encode())
        current = encode(rows)
        _, new = source(current)
        self.assertIsNone(ev.inspect_source(current, "BD-010", new, candidate, stack, {report["log_digest"]}))
        self.assertEqual(ev.inspect_source(current, "BD-010", {**new, "cas_root": new["log_digest"]},
                                           candidate, stack, set(), report["log_digest"]), "missing_provenance")
        self.assertEqual(ev.inspect_source(current, "BD-010", {**new, "trace_digest": report["trace_digest"]},
                                           candidate, stack, set()), "invalid_log")

    def test_replacement_preserves_each_seed_and_fixture(self):
        raw = FIXTURE.read_bytes()
        rows = list(map(json.loads, tl.ndjson_lines(raw)))
        rows[0]["inputs"]["commit"] = tl.blake3_bytes(b"new cut")
        self.assertTrue(ev.comparable(raw, encode(rows)))
        rows[1]["seed"] = {"kind": "lab", "value": "999"}
        self.assertFalse(ev.comparable(raw, encode(rows)))
        rows[1]["seed"] = json.loads(tl.ndjson_lines(raw)[1])["seed"]
        rows[0]["inputs"]["fixtures"] = tl.blake3_bytes(b"changed fixtures")
        self.assertFalse(ev.comparable(raw, encode(rows)))
        self.assertFalse(ev.comparable(b"{", raw))

    def test_locate_from_gtr_requires_the_selected_subject_and_both_digests(self):
        gate = "GATE-SCOPE-01"
        stage = {"gate_id": gate, "stage": "M0/profiles", "selected_record_id": "gtr_one",
                 "satisfied": True, "missing_reason": None}
        check = {"commit": "abc", "milestone": "M0", "build_profile": "m0",
                 "delivery_stopped": False, "stages": [stage]}
        row = {"gate_id": gate, "stage": stage["stage"], "scope": "m0",
               "subject": f"subject:{gate}/M0/profiles", "record_id": "gtr_one", "commit": "abc",
               "log_evidence": "review_testlog", "log_error": None, "outcome": "PASS",
               "build_profile": "m0", "measured_denominators": 10,
               "log_digest": "a" * 64, "trace_digest": "b" * 64}
        report = {"cas_root": "blake3:" + "a" * 64, "trace_digest": "blake3:" + "b" * 64}

        def select(records, cut=check):
            return ev.selected_citations(cut, records, gate, "abc", report)

        self.assertEqual(select([row]), ["gtr_one"])
        self.assertFalse(select([row, row]))
        self.assertFalse(select([row], {**check, "stages": [{**stage, "satisfied": False}]}))
        self.assertFalse(select([row], {**check, "delivery_stopped": True}))
        self.assertFalse(select([{**row, "stage": "M0", "subject": f"subject:{gate}/M0"}],
                                {**check, "stages": [{**stage, "stage": "M0"}]}))
        for key, wrong in (("log_digest", "c" * 64), ("trace_digest", "c" * 64), ("record_id", "gtr_old"),
                           ("commit", "old"), ("subject", "other"), ("stage", "M1"), ("scope", "m1"),
                           ("log_evidence", "unverified_digests"), ("log_evidence", "unknown"),
                           ("measured_denominators", 0)):
            with self.subTest(key=key):
                self.assertFalse(select([{**row, key: wrong}]))

    def test_rehearsal_never_uses_m1_or_a_superseded_witness(self):
        report = {"cas_root": "blake3:" + "a" * 64, "trace_digest": "blake3:" + "b" * 64}
        row = {"gate_id": "GATE-TRENCH-LAB-01", "subject": "rehearsal", "stage": "M0", "scope": "m0",
               "build_profile": "m0", "measured_denominators": 1000, "seq": 1, "commit": "abc",
               "log_error": None, "log_evidence": "review_testlog", "record_id": "gtr_one",
               "outcome": "PASS", "log_digest": "a" * 64, "trace_digest": "b" * 64}
        self.assertEqual(ev.rehearsal_citation([row], "abc", report, "rehearsal"), ["gtr_one"])
        self.assertFalse(ev.rehearsal_citation([{**row, "stage": "M1"}], "abc", report, "rehearsal"))
        self.assertFalse(ev.rehearsal_citation([row], "abc", report, "M1"))
        self.assertFalse(ev.rehearsal_citation([row, {**row, "seq": 2, "outcome": "FAIL"}],
                                                "abc", report, "rehearsal"))

    def test_missing_log_and_unknown_runner_cannot_be_witnesses(self):
        self.assertIsNone(ev.snapshot(ROOT / "data/fixtures/testlog/early/BD-276.ndjson"))
        self.assertFalse(ev.covered_runner(ROOT, {"observed": {"v": {"runner": tl.runner_identity({})}}}))
        fields = {"FPLINE_RUNNER_OPERATOR": "owner", "FPLINE_RUNNER_MODEL_FAMILY": "codex-gpt",
                  "FPLINE_RUNNER_ODR": "odr_open_001_b_20261202_01"}
        self.assertTrue(ev.covered_runner(ROOT, {"observed": {"v": {"runner": tl.runner_identity(fields)}}}))
        fields["FPLINE_RUNNER_ODR"] = "other"
        self.assertFalse(ev.covered_runner(ROOT, {"observed": {"v": {"runner": tl.runner_identity(fields)}}}))


if __name__ == "__main__":
    unittest.main()
