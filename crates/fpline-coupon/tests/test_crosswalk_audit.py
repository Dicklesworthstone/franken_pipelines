"""Synthetic, independently counted BD-073 controls. No official labels or gate claims."""
from copy import deepcopy
from decimal import Decimal
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

CRATES = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(CRATES / "fpline-coupon/tools"), str(CRATES / "fpline-crosswalk/tests")]
import audit_crosswalk as audit
import test_identity_sources as inputs


def sha(data):
    return sha256(data if isinstance(data, bytes) else data.encode()).hexdigest()


def wire(obj):
    return (json.dumps(obj, sort_keys=True, separators=(",", ":")) + "\n").encode()


def panel_for(path):
    rows = deepcopy(inputs.ROWS)
    rows["opid"] = [[i, f"Operator {i}", "Active", "Y"] for i in range(1, 141)]
    blobs, manifest, review = inputs.setup_sources(rows)
    valid = {"start": 1704067200, "end": 1735689600}
    for item in manifest["sources"].values():
        item["valid"] = valid
    reader = inputs.write_inputs(path, blobs, manifest, review) + ["--cut", "1735800000", "--sequence", "3"]
    output = subprocess.run([sys.executable, "-I", "-B", str(CRATES / "fpline-crosswalk/tools/read_identity_sources.py"),
                             *reader[4:]], capture_output=True, timeout=20, check=True)
    tables = audit.sources.xlsx.json_object(output.stdout)
    panel = {"schema": "fpline.crosswalk-panel/1", "builder": "synthetic-builder", "reviewer": "independent",
             "seed": sha("audit-seed"), "sample_size": 110, "manifest": tables["manifest"],
             "history_id": "history-1", "cut": {"anchor": "anchor-1", "at": 1735800000, "sequence": 600},
             "links": []}
    for number in range(1, 111):
        panel["links"].append(explanation(panel, tables, number, 0.98 if number <= 100 else 0.5))
    return panel, tables, reader[4:]


def explanation(panel, tables, number, probability, *, role="opid", state="estimated"):
    scheme = "phmsa_opid" if role == "opid" else "eia176_company"
    field = "opid" if role == "opid" else "eia_company_id"
    table = tables["tables"][role]
    source = table["source"]["raw"]
    ident = table["rows"][number - 1]["values"][field]
    k = f"{scheme}-{number}"
    cid, link, company = f"C{number:06}", sha("link-" + k), f"11111111-1111-4111-8111-{number:012d}"
    issuer, filing = sha("issuer-" + k), sha("filing-" + k)
    quotes = []

    def quote(key, value):
        ref = f"{issuer}:{key}:{sha(value)}"
        quotes.append({"source_ref": ref, "sha256": sha(value), "text": value, "lane": "label." + issuer})
        return ref

    period = [1704067200, 1735689600]
    pins = {k: v for k, v in panel["manifest"].items() if isinstance(v, str)}
    ev = {"evidence_id": issuer, "parser": "fpline.identity-sources", "parser_version": "1",
          "source_sha256": source["raw_sha256"], "retrieved_at": 100, "url_ref": quote("url", source["locator"]),
          "locator": {"kind": "table", "row_ref": quote("row", str(number + 1)),
                      "column_ref": quote("column", table["columns"][field]), "table_ref": quote("table", "Records")},
          "snapshot": {"grain": scheme, "source_key": inputs.KEYS[role], "schema_sha256": table["schema_sha256"],
                       "content_digest": source["cas_root"], "valid": period, "manifest": dict(pins, digest=sha("pins"))}}
    method = {"type": "statistical", "score_digest": sha("score-" + k), "posterior": probability}
    if state == "known":
        method = {"type": "issuer_exact", "evidence_id": issuer}
    proposed = "conflicted" if state == "conflicted" else ("known" if probability >= 0.98 else "estimated")
    prediction = {"link_id": link, "entity_kind": "company", "entity_id": company, "method": method,
                  "admission_witness": sha("witness-" + k),
                  "confidence_exact": probability, "confidence": f"{probability:.6f}",
                  "state": state, "proposed_state": proposed, "valid": period, "recorded_sequence": 81,
                  "available_to_decider": [120, 120], "evidence_ids": [issuer], "evidence_count": 1}
    data = {"history_id": panel["history_id"], "cut": dict(panel["cut"]), "cut_anchor_id": panel["cut"]["anchor"],
            "view_fingerprint": sha("view-" + k),
            "valid_at_unix_secs": 1735689599, "engine": "fpline-crosswalk::history::CrosswalkHistory::explain",
            "scheme": scheme, "identifier": str(ident), "candidates": [prediction], "candidate_count": 1,
            "evidence_count": 2, "untrusted": quotes, "evidence": [ev, {
                "evidence_id": filing, "retrieved_at": 100, "source_sha256": sha("filing-source-" + k),
                "snapshot": None, "locator": {"kind": "filing", "fact_id": f"ff_{number}"}}],
            "respondents": [{"company_id": company, "cid": cid, "forms": ["FORM-6"],
                             "evidence_ids": [filing], "recorded_sequence": 81, "valid": period}]}
    return {"cid": cid, "link_id": link, "explain": data}


def labels_for(packet, misses):
    return {"schema": "fpline.crosswalk-labels/1", "reviewer": packet["reviewer"],
            "packet_sha256": sha(wire(packet)),
            "labels": [{"case_id": case["case_id"], "match": int(case["identifier"]) not in misses}
                       for case in packet["cases"]]}


class Audit(unittest.TestCase):
    def setUp(self):
        self.path = Path(tempfile.mkdtemp(prefix="fpl-bd073-"))
        self.panel, self.tables, self.source_args = panel_for(self.path)

    def invoke(self, mode="draw", *, draw=None, labels=None, refusal=None, rc=0, alter=None):
        path = self.path / "panel"
        path.write_bytes(wire(self.panel))
        argv = [sys.executable, "-I", "-B", audit.__file__, mode, *self.source_args,
                "--panel", str(path), "--panel-sha256", sha(path.read_bytes())]
        if draw is not None:
            argv.extend(["--draw-sha256", sha(wire(draw))])
        if "explain_sha256" in self.panel["links"][0]:
            argv.extend(["--captures", str(self.path)])
        if labels is not None:
            label_file = self.path / "labels"
            label_file.write_bytes(wire(labels))
            argv.extend(["--labels", str(label_file), "--labels-sha256", sha(label_file.read_bytes())])
        if alter:
            alter(self.path)
        result = subprocess.run(argv, timeout=20, capture_output=True)
        if refusal is not None:
            self.assertEqual((result.returncode, result.stdout), (1, b""), result.stderr)
            self.assertTrue(result.stderr.startswith(f"FPLINE-REF-{refusal}:".encode()), result.stderr)
            self.assertNotIn(b"Traceback", result.stderr)
            return
        self.assertEqual(result.returncode, rc, result.stderr)
        return audit.sources.xlsx.json_object(result.stdout)

    def reviewer(self):
        frozen = self.invoke()
        packet = self.invoke("blind", draw=frozen)
        self.assertEqual(packet["draw_sha256"], sha(wire(frozen)))
        return frozen, packet

    def test_known_precision_pass_with_calibration_failure(self):
        frozen, packet = self.reviewer()
        six = labels_for(packet, {1, 2, 107, 108, 109, 110})
        result = self.invoke("score", draw=frozen, labels=six, rc=3)
        self.assertEqual(result["reasons"], ["supported_decile_outside_0.05"])
        self.assertEqual(result["known"]["support"], 100)
        self.assertEqual(result["known"]["precision"], "49/50")
        self.assertEqual(result["deciles"][5]["gap"], "1/10")
        self.assertFalse(result["calibrated"])
        five = labels_for(packet, {1, 2, 106, 107, 108, 109, 110})
        ok = self.invoke("score", draw=frozen, labels=five)
        self.assertEqual(ok["known"], result["known"])
        self.assertEqual(ok["deciles"][5]["gap"], "0/1")
        self.assertEqual(ok["outcome"], "thresholds_met")
        self.assertTrue(ok["calibrated"])
        self.assertFalse(ok["gate_qualified"])
        self.assertEqual(len(ok["links"]), 110)
        self.assertTrue(all(row["decision_state"] == "estimated" for row in ok["links"]))
        low = labels_for(packet, {1, 2, 3, 106, 107, 108, 109, 110})
        fail = self.invoke("score", draw=frozen, labels=low, rc=3)
        self.assertEqual(fail["known"]["precision"], "97/100")
        self.assertEqual(fail["reasons"], ["known_precision_below_0.98"])

    def test_blind_packet_and_permutation_invariance(self):
        frozen, packet = self.reviewer()
        for field in ("method", "confidence", "state", "entity_id", "link_id", "seed", "score_digest", "posterior"):
            self.assertNotIn('"' + field + '"', wire(packet).decode())
        truth = labels_for(packet, {1, 2, 106, 107, 108, 109, 110})
        baseline = self.invoke("score", draw=frozen, labels=truth)
        self.panel["links"].reverse()
        truth["labels"].reverse()
        self.assertEqual(frozen, self.invoke())
        permuted = self.invoke("score", draw=frozen, labels=truth)
        for field in ("known", "deciles", "conflicts_by_pair", "links", "outcome"):
            self.assertEqual(permuted[field], baseline[field])

    def test_strata_cover_deciles_and_conflict_rates(self):
        self.panel["sample_size"] = 100
        self.panel["links"] = [explanation(self.panel, self.tables, n, ((n - 1) % 10) / 10)
                               for n in range(1, 141)]
        for n, state in enumerate(("known", "conflicted"), 1):
            self.panel["links"].append(explanation(self.panel, self.tables, n, 1, role="eia", state=state))
        first = self.invoke()
        self.assertEqual(len({r["link_id"] for r in first["sample"]}), 100)
        self.assertEqual({r["decile"] for r in first["sample"]}, set(range(10)))
        self.assertEqual({r["state"] for r in first["sample"]}, {"known", "estimated", "conflicted"})
        self.assertEqual(len([r for r in first["sample"] if r["scheme_pair"] == "ferc_cid/eia176_company"]), 2)
        self.assertEqual(audit.measurements([dict(r, match=True) for r in first["sample"]])["conflicts_by_pair"]
                         ["ferc_cid/eia176_company"], {"conflicted": 1, "support": 2, "fraction": "1/2"})
        self.assertEqual(first, self.invoke())
        self.panel["seed"] = sha("alternate seed")
        self.assertNotEqual(first["sample"], self.invoke()["sample"])

    def test_no_known_denominator_and_empty_bins(self):
        self.panel["links"] = [explanation(self.panel, self.tables, n, 0.5) for n in range(1, 101)]
        frozen, packet = self.reviewer()
        result = self.invoke("score", draw=frozen, labels=labels_for(packet, set(range(1, 51))), rc=3)
        self.assertEqual(result["assessed"], 100)
        self.assertEqual(result["outcome"], "insufficient")
        self.assertEqual(result["known"], {"support": 0, "precision": None, "correct": 0,
                                            "meets_floor": None, "wilson95": None})
        self.assertEqual(len(result["deciles"]), 10)
        self.assertEqual(result["deciles"][3], {"decile": 3, "support": 0, "matches": 0,
                         "state": "unsupported", "empirical": None, "mean": None, "gap": None, "wilson95": None})
        self.assertEqual(result["reasons"], ["no_known_predictions"])

    def test_small_sample_and_exact_contradiction(self):
        self.panel["links"] = [explanation(self.panel, self.tables, n, 1, state="known") for n in range(1, 100)]
        frozen, packet = self.reviewer()
        result = self.invoke("score", draw=frozen, labels=labels_for(packet, set()), rc=3)
        self.assertEqual(result["deciles"][9]["support"], 99)
        self.assertEqual(result["reasons"], ["fewer_than_100_links"])
        self.panel["links"].append(explanation(self.panel, self.tables, 100, 1, state="known"))
        frozen, packet = self.reviewer()
        result = self.invoke("score", draw=frozen, labels=labels_for(packet, {100}), rc=3)
        self.assertEqual(result["known"]["precision"], "99/100")
        self.assertTrue(result["calibrated"])
        self.assertEqual(result["reasons"], ["contradicted_issuer_exact"])


    def test_wilson_diagnostics_and_exact_gap_boundary(self):
        def bin_stats(confidence, hits, n):
            value = Fraction(confidence)
            decile = min(9, int(value * 10))
            rows = [dict(confidence=confidence, state="estimated", decile=decile, scheme_pair="pair",
                         match=i < hits) for i in range(n)]
            return audit.measurements(rows)["deciles"][decile]
        eight = bin_stats("4/5", 8, 10)
        self.assertEqual(eight["state"], "within")
        lo, hi = eight["wilson95"]
        self.assertAlmostEqual(lo, 0.490162, places=5)
        self.assertAlmostEqual(hi, 0.943318, places=5)
        self.assertEqual(bin_stats("9/10", 82, 100)["gap"], "-2/25")
        self.assertEqual(bin_stats("9/10", 82, 100)["state"], "outside")
        for confidence in ("0.45", "0.55"):
            self.assertEqual(bin_stats(confidence, 5, 10)["state"], "within")
        for confidence in ("0.44999999999999999", "0.55000000000000001"):
            self.assertEqual(bin_stats(confidence, 5, 10)["state"], "outside")
        self.assertEqual(audit.probability(Decimal("0.97999999999999999")),
                         Fraction(97999999999999999, 100000000000000000))

    def test_uses_exact_confidence_and_half_open_deciles(self):
        values = [0, 0.09999999, 0.1, 0.89999999, 0.9, 0.97999999, 0.98, 1]
        self.panel["links"] = [explanation(self.panel, self.tables, n, p) for n, p in enumerate(values, 1)]
        rows = sorted(self.invoke()["sample"], key=lambda r: r["review"]["cid"])
        self.assertEqual([r["decile"] for r in rows], [0, 0, 1, 8, 9, 9, 9, 9])
        self.assertEqual([r["state"] for r in rows], ["estimated"] * 6 + ["known"] * 2)

    def test_labels_cannot_be_forged_by_omission_or_reuse(self):
        frozen, packet = self.reviewer()
        truth = labels_for(packet, set())
        for key, value in (("reviewer", "synthetic-builder"), ("packet_sha256", sha("other")),
                           ("labels", truth["labels"][1:]), ("labels", truth["labels"] + truth["labels"][:1])):
            with self.subTest(key=key):
                self.invoke("score", draw=frozen, labels={**truth, key: value}, refusal=246)
        truth["labels"][0]["match"] = 1
        self.invoke("score", draw=frozen, labels=truth, refusal=242)
        self.panel["reviewer"] = "Synthetic-Builder"
        self.invoke(refusal=246)

    def test_evidence_pin_cut_and_locator_failures(self):
        base = explanation(self.panel, self.tables, 1, 1, role="eia", state="known")
        self.panel["links"] = [base]
        frozen = self.invoke()
        self.assertEqual(frozen["sample"][0]["review"]["issuers"][0]["column"], "Company ID")
        for path, replacement, code in [
            (["evidence", 0, "source_sha256"], sha("other csv"), 246),
            (["evidence", 0, "snapshot", "manifest", "vintage"], "later", 246),
            (["evidence", 0, "snapshot", "manifest", "eia176_company_sha256"], sha("other release"), 246),
            (["evidence", 0, "snapshot", "grain"], "eia191", 246),
            (["evidence", 0, "locator", "table_ref"], None, 344),
            (["untrusted", 0, "text"], "other", 246),
            (["untrusted"], [], 344),
            (["identifier"], "8", 246),
            (["evidence", 1, "locator", "fact_id"], "", 246),
            (["respondents", 0, "forms"], ["FORM-3Q"], 246),
            (["respondents", 0, "company_id"], "another", 246),
            (["candidates", 0, "recorded_sequence"], 601, 208),
            (["candidates", 0, "available_to_decider"], [119, 119], 208),
            (["candidates", 0, "available_to_decider"], [100, 1800000000], 208),
            (["candidates", 0, "method", "evidence_id"], sha("unrelated"), 246),
            (["candidates", 0, "state"], "retired", 246),
            (["candidates", 0, "confidence_exact"], True, 242),
            (["cut", "at"], 2000000000, 208),
            (["valid_at_unix_secs"], 1735689600, 208),
        ]:
            with self.subTest(path=path):
                self.panel["links"] = [deepcopy(base)]
                target = self.panel["links"][0]["explain"]
                for name in path[:-1]:
                    target = target[name]
                target[path[-1]] = replacement
                self.invoke(refusal=code)
        self.panel["links"] = [base]
        self.panel["manifest"]["review_admission"]["admission_restrictions"]["rights"][0]["terms"] = sha("wrong")
        self.invoke(refusal=246)

    def test_replay_reopens_source_and_rejects_changed_packages(self):
        frozen, packet = self.reviewer()
        truth = labels_for(packet, set())
        for part in ("panel", "labels", "eia"):
            def corrupt(root):
                file = root / part
                file.write_bytes(file.read_bytes() + b" ")
            self.invoke("score", draw=frozen, labels=truth, alter=corrupt, refusal=246)

    def test_duplicate_and_rebound_draw(self):
        frozen = self.invoke()
        self.panel["seed"] = sha("changed after freeze")
        self.invoke("blind", draw=frozen, refusal=247)
        self.panel["links"].append(deepcopy(self.panel["links"][0]))
        self.invoke(refusal=246)
        extra = self.panel["links"][-1]
        extra["link_id"] = extra["explain"]["candidates"][0]["link_id"] = sha("another link")
        self.invoke(refusal=246)

    def test_native_envelope_and_method_rebinding(self):
        frozen = self.invoke()
        entry = self.panel["links"][0]
        data = entry["explain"]
        entry["explain"] = {"event": "result", "anchor": data["cut_anchor_id"], "data": data}
        self.assertEqual(frozen, self.invoke())
        entry["explain"]["anchor"] = "another-anchor"
        self.invoke(refusal=208)
        entry["explain"]["anchor"] = data["cut_anchor_id"]
        data["candidates"][0]["method"]["score_digest"] = sha("different model score")
        self.invoke("blind", draw=frozen, refusal=247)

    def test_saved_cli_capture_is_reopened_at_every_stage(self):
        self.panel["links"] = self.panel["links"][:1]
        entry, = self.panel["links"]
        data = entry.pop("explain")
        raw = wire({"event": "result", "anchor": data["cut_anchor_id"], "data": data})
        entry["explain_sha256"] = sha(raw)
        path = self.path / (sha(raw) + ".json")
        self.invoke(refusal=246)
        path.write_bytes(raw)
        frozen = self.invoke()
        self.assertEqual(frozen["sample"][0]["explain_sha256"], sha(raw))
        packet = self.invoke("blind", draw=frozen)
        self.assertNotIn("explain_sha256", packet["cases"][0])
        labels = labels_for(packet, set())
        path.write_bytes(raw + b" ")
        self.invoke("score", draw=frozen, labels=labels, refusal=246)
        entry["explain_sha256"] = "../data"
        self.invoke(refusal=246)


if __name__ == "__main__":
    unittest.main()
