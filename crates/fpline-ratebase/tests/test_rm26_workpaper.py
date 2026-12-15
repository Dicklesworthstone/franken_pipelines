"""Real ZIP/SpreadsheetML packages generated locally; no official capture or oracle."""
from copy import deepcopy
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import read_rm26_workpaper as reader


def sha(data):
    return hashlib.sha256(data).hexdigest()


def make_fixture(accession, change=None, growth=True):
    name, size, answer, eligible_count, retained_count = reader.PROFILES[accession]
    main = reader.SHEET
    rel = reader.REL
    ns = main[1:-1]
    t = lambda tag: main + tag
    parts = {"_rels/.rels": f'<Relationships xmlns="{reader.PKG[1:-1]}"><Relationship Id="book" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>',
             "xl/workbook.xml": f'<workbook xmlns="{ns}" xmlns:r="{rel}"><sheets><sheet name="{answer[0]}" r:id="ans"/><sheet name="Inputs" r:id="rows"/></sheets></workbook>',
             "xl/_rels/workbook.xml.rels": f'<Relationships xmlns="{reader.PKG[1:-1]}"><Relationship Id="ans" Type="{rel}/worksheet" Target="worksheets/odd.xml"/><Relationship Id="rows" Type="{rel}/worksheet" Target="/xl/worksheets/inputs.xml"/><Relationship Id="ss" Type="{rel}/sharedStrings" Target="strings.xml"/></Relationships>',
             "xl/strings.xml": f'<sst xmlns="{ns}"><si><r><t>C000</t></r><r><t>001</t></r><rPh sb="0" eb="1"><t>discard phonetics</t></rPh></si></sst>'}
    result_row = answer[1][1:]
    parts["xl/worksheets/odd.xml"] = f'<worksheet xmlns="{ns}"><sheetData><row r="{result_row}"><c r="{answer[1]}"><f>F1-G1</f><v>-1.23400E-2</v></c></row></sheetData></worksheet>'
    worksheet = ET.Element(t("worksheet"))
    data = ET.SubElement(worksheet, t("sheetData"))
    eligible = []
    retained = []
    for n in range(1, eligible_count + 1):
        row = ET.SubElement(data, t("row"), r=str(n))
        addr = lambda col: ["Inputs", col + str(n)]
        eligible.append({"cid": addr("A"), **{role: addr(col) for role, col in zip(reader.ENDPOINTS, "BCDE")}})
        if growth:
            eligible[-1]["growth"] = addr("L")
        cid = ET.SubElement(row, t("c"), r=addr("A")[1], t="s" if n == 1 else "inlineStr")
        if n == 1:
            ET.SubElement(cid, t("v")).text = "0"
        else:
            ET.SubElement(ET.SubElement(cid, t("is")), t("t")).text = f"C{n:06}"
        for col, token in zip("BCDE", ["1200.000", "5.00E+3", "1400", "4000"]):
            cell = ET.SubElement(row, t("c"), r=addr(col)[1])
            ET.SubElement(cell, t("v")).text = token
        cell = ET.SubElement(row, t("c"), r=addr("L")[1])
        ET.SubElement(cell, t("f")).text = f"D{n}*C{n}/(E{n}*B{n})-1"
        ET.SubElement(cell, t("v")).text = "0.4583333333333333"
        if n == 1:
            series = ET.SubElement(row, t("c"), r=addr("K")[1], t="str")
            ET.SubElement(series, t("v")).text = "SYNTHETIC-PPI-FG"
            for col, token, formula in [("F","240",None),("G","300",None),
                                        ("H","0.010000",f"_xlfn.PERCENTILE.INC('Inputs'!$L$1:$L${eligible_count},0.1)"),
                                        ("I","0.206",f"PERCENTILE(L1:L{eligible_count},0.9)")]:
                cell = ET.SubElement(row, t("c"), r=addr(col)[1])
                if formula:
                    ET.SubElement(cell, t("f")).text = formula
                ET.SubElement(cell, t("v")).text = token
        if 20 < n <= 20 + retained_count:
            # The retained list is a separate workbook table.
            cell = ET.SubElement(row, t("c"), r=addr("J")[1], t="str")
            ET.SubElement(cell, t("v")).text = f"C{n:06}"
            retained.append(addr("J"))
    parts["xl/worksheets/inputs.xml"] = ET.tostring(worksheet)
    if change:
        change(parts)

    def build(padding):
        output = io.BytesIO()
        with zipfile.ZipFile(output, "w") as archive:
            for path, content in parts.items():
                archive.writestr(path, content, compress_type=zipfile.ZIP_DEFLATED)
            archive.writestr("fixture-padding", bytes(padding), compress_type=zipfile.ZIP_STORED)
        return output.getvalue()
    blob = build(size - len(build(0)))
    digest = sha(blob)
    mapping = {"schema": "fpline.rm26-cell-map/1", "accession": accession, "source_sha256": digest,
               "eligible": eligible[::-1], "retained": retained[::-1], "ppi_base": ["Inputs","F1"],
               "ppi_end": ["Inputs","G1"], "quantile_lower": ["Inputs","H1"], "quantile_upper": ["Inputs","I1"],
               "ppi_series": ["Inputs","K1"]}
    receipt = {"docket": "RM26-6-000", "availability": "P", "accession": accession,
               "file_name": name, "byte_size": size, "sha256": digest}
    return blob, receipt, mapping


def known_answer_fixture(unit, answer="1.000", swap=False, growth=True,
                         lower_range="L1:L196", upper_range="L1:L196", changed_cache=False):
    """196 filers, with 20 below and 20 above the retained growth factor of 32."""
    def change(parts):
        path = "xl/worksheets/inputs.xml"
        table = ET.fromstring(parts[path])
        for row in table.findall(reader.SHEET + "sheetData/" + reader.SHEET + "row"):
            n = int(row.attrib["r"])
            factor = 31 if n <= 20 else 32 if n <= 176 else 33
            amounts = {"B": "1", "C": "1", "D": str(factor), "E": "1", "F": "1", "G": "1",
                       "L": str(factor - 1), "H": "30.5", "I": "31.5"}
            if changed_cache:
                amounts["H"] = "30.25"
                if n == 21:
                    amounts["L"] = "30.75"
            if swap and n == 21:
                amounts["J"] = "C000001"
            for cell in row.findall(reader.SHEET + "c"):
                col = cell.attrib["r"].rstrip("0123456789")
                if col in amounts:
                    cell.find(reader.SHEET + "v").text = amounts[col]
                if col in ("H", "I"):
                    cell.find(reader.SHEET + "f").text = (
                        f"PERCENTILE.INC({lower_range},0.1)" if col == "H"
                        else f"PERCENTILE.INC({upper_range},0.9)")
        parts[path] = ET.tostring(table)
        path = "xl/worksheets/odd.xml"
        parts[path] = parts[path].replace("-1.23400E-2", answer)
    blob, receipt, mapping = make_fixture("20251120-3018", change, growth=growth)
    if unit:
        mapping["answer_unit"] = unit
    return extract(blob, receipt, mapping)


def extract(blob, receipt, mapping):
    raw = json.dumps(mapping).encode()
    return reader.extract(blob, receipt, raw, sha(raw))


def review_fixture(accession):
    def add_exclusion(parts):
        key = "xl/worksheets/inputs.xml"
        table = ET.fromstring(parts[key])
        row = ET.SubElement(table.find(reader.SHEET + "sheetData"), reader.SHEET + "row", r="210")
        for col, text in (("A", "C999999"), ("B", "No base-year filing")):
            cell = ET.SubElement(row, reader.SHEET + "c", r=col + "210", t="str")
            ET.SubElement(cell, reader.SHEET + "v").text = text
        parts[key] = ET.tostring(table)

    blob, receipt, mapping = make_fixture(accession, add_exclusion)
    receipt["file_id"] = "selected-" + accession
    mapping["answer_unit"] = "fraction"
    mapping["admission"] = {
        "vintage": "synthetic", "publication": [1, 2],
        "barrel_mile_basis": {"id": "test", "liquid": "gsv60f", "reference": "test"},
        "declared_cids": ["C999999"] + [f"C{i+1:06d}" for i in range(len(mapping["eligible"]))],
        "exclusions": [{"cid": {"sheet": "Inputs", "cell": "A210", "value": "C999999"},
                        "reason": {"sheet": "Inputs", "cell": "B210", "value": "No base-year filing"}}],
    }
    return blob, receipt, mapping


def physical(blob, receipt, mapping):
    raw = json.dumps(mapping).encode()
    return reader.extract(blob, receipt, raw, sha(raw), review=True)


class PhysicalReview(unittest.TestCase):
    def test_both_workbooks_match_exact_saved_bytes_and_allow_row_permutation(self):
        for accession, (_, _, address, eligible, retained) in reader.PROFILES.items():
            with self.subTest(accession=accession):
                inputs = review_fixture(accession)
                report = extract(*inputs)
                fresh = physical(*inputs)
                self.assertEqual(report, fresh)
                self.assertEqual((fresh["answer"]["sheet"], fresh["answer"]["cell"]), address)
                report["eligible"].reverse()
                report["retained"].reverse()
                data = reader.encode_report(report)
                match = reader.verify_report(fresh, data)
                self.assertEqual((match["eligible_count"], match["retained_count"]), (eligible, retained))
                self.assertEqual(match["report_sha256"], sha(data))
                self.assertIs(match["report_matches_workbook"], True)
                self.assertIs(match["known_answer_qualified"], False)

    def test_same_numbers_do_not_excuse_wrong_locator_token_or_formula(self):
        fresh = physical(*review_fixture("20260424-4000"))
        for path, value in [
            (("answer", "value"), "-0.0123400"),
            (("answer", "formula"), "0-1"),
            (("quantile_lower", "formula"), "PERCENTILE(L2:L195,0.1)"),
            (("eligible", 0, "growth", "formula"), "D1*C1/(E1*B2)-1"),
            (("eligible", 0, "base_barrel_miles", "cell"), "C2"),
            (("eligible", 0, "base_barrel_miles", "value"), "5001"),
            (("eligible", 0, "cid", "shared_index"), "1"),
            (("retained", 0, "value"), "C000022"),
            (("mapping_sha256",), "a" * 64),
            (("byte_size",), float(fresh["byte_size"])),
        ]:
            report = deepcopy(fresh)
            target = report
            for key in path[:-1]:
                target = target[key]
            target[path[-1]] = value
            with self.subTest(path=path), self.assertRaises(ValueError):
                reader.verify_report(fresh, reader.encode_report(report))

    def test_check_declared_and_excluded_against_cells_even_when_map_is_repinned(self):
        blob, receipt, mapping = review_fixture("20251120-3018")
        for key, change, reason in [
            ("cid", {"value": "C000001"}, "exclusion token"),
            ("reason", {"value": "Different disposition"}, "exclusion token"),
            ("reason", {"cell": "Z210"}, "missing required worksheet cell"),
            ("reason", {"value": ""}, "empty or excessive"),
        ]:
            changed = deepcopy(mapping)
            changed["admission"]["exclusions"][0][key].update(change)
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, reason):
                physical(blob, receipt, changed)
        for cid in ("C000001", "C999998"):
            changed = deepcopy(mapping)
            changed["admission"]["declared_cids"][0] = cid
            with self.assertRaisesRegex(ValueError, "declared CID"):
                physical(blob, receipt, changed)
        changed = deepcopy(mapping)
        changed["eligible"][0]["base_barrel_miles"] = changed["eligible"][1]["base_barrel_miles"]
        with self.assertRaisesRegex(ValueError, "reused eligible endpoint"):
            physical(blob, receipt, changed)
        for key in ("admission", "answer_unit", "ppi_series"):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "physical review"):
                physical(blob, receipt, {k: v for k, v in mapping.items() if k != key})

    def test_attached_file_requires_exact_accession_docket_public_id_name_and_size(self):
        for accession in reader.PROFILES:
            _, receipt, _ = review_fixture(accession)
            row = dict(fileId=receipt["file_id"], fileName=receipt["file_name"],
                       fileSizeBytes=receipt["byte_size"], availability="P")
            listing = dict(files=[row], accession=accession, docket=receipt["docket"])
            reader.check_listing(json.dumps(listing), receipt)
            for wrong in [dict(listing, accession="other"), dict(listing, docket="other"),
                          dict(listing, files=[row, row]), dict(listing, files=[]),
                          dict(listing, _fixture_notice="synthetic")]:
                with self.assertRaises(ValueError):
                    reader.check_listing(json.dumps(wrong), receipt)
            for key, other in [("fileId", "other"), ("availability", "CEII"),
                               ("fileName", "replacement.xlsx"), ("fileSizeBytes", row["fileSizeBytes"] - 1)]:
                with self.subTest(accession=accession, field=key), self.assertRaises(ValueError):
                    reader.check_listing(json.dumps(dict(listing, files=[{**row, key: other}])), receipt)

    def test_read_only_cli_refuses_wrong_pin_and_repinned_changed_report(self):
        blob, receipt, mapping = review_fixture("20251120-3018")
        root = Path(tempfile.mkdtemp(prefix="rm26-check-"))
        listing = dict(accession=receipt["accession"], docket=receipt["docket"],
                       files=[dict(fileId=receipt["file_id"], fileName=receipt["file_name"],
                                   fileSizeBytes=receipt["byte_size"], availability="P")])
        report = extract(blob, receipt, mapping)
        data = reader.encode_report(report)
        (root / "book.xlsx").write_bytes(blob)
        (root / "receipt").write_bytes(json.dumps(receipt).encode())
        (root / "map").write_bytes(json.dumps(mapping).encode())
        (root / "list").write_bytes(json.dumps(listing).encode())
        (root / "report").write_bytes(data)
        base = [sys.executable, "-I", "-B", reader.__file__, root/"book.xlsx", root/"receipt", root/"map",
                "--map-sha256", sha((root/"map").read_bytes()), "--verify-report", root/"report"]
        pins = ["--file-list", root/"list", "--file-list-sha256", sha((root/"list").read_bytes())]
        command = [*base, *pins, "--report-sha256", sha(data)]
        result = subprocess.run(command, shell=False, capture_output=True, check=True, timeout=30)
        self.assertEqual(reader.json_object(result.stdout)["file_list_sha256"], pins[-1])
        self.assertEqual((root / "report").read_bytes(), data)
        report["eligible"][1]["base_cost"]["value"] = "1199.99"
        other = reader.encode_report(report)
        (root / "report").write_bytes(other)
        for args, diagnostic in [
                ([], "together"), (["--report-sha256", sha(data)], "report SHA-256"),
                (["--report-sha256", sha(other)], "C000002 base_cost differs at Inputs!B2"),
                (pins[:-1] + ["b"*64, "--report-sha256", sha(other)], "file list SHA-256")]:
            failure = subprocess.run([*base, *args], shell=False, capture_output=True, timeout=30)
            self.assertEqual((failure.returncode, failure.stdout), (2, b""))
            self.assertIn(diagnostic.encode(), failure.stderr)
        self.assertEqual((root / "report").read_bytes(), other)
        self.assertEqual((root / "book.xlsx").read_bytes(), blob)


def series_fixture(storage, tokens):
    """Put source text in a real mapped shared, inline or formula-cache cell."""
    def change(parts):
        path = "xl/worksheets/inputs.xml"
        table = ET.fromstring(parts[path])
        cell = next(c for c in table.iter(reader.SHEET + "c") if c.get("r") == "K1")
        cell.clear()
        cell.set("r", "K1")
        if storage == "formula":
            cell.set("t", "str")
            ET.SubElement(cell, reader.SHEET + "f").text = '"source text"'
            ET.SubElement(cell, reader.SHEET + "v").text = tokens[0]
        else:
            if storage.startswith("shared"):
                strings = ET.fromstring(parts["xl/strings.xml"])
                index = len(strings.findall(reader.SHEET + "si"))
                text = ET.SubElement(strings, reader.SHEET + "si")
                cell.set("t", "s")
                ET.SubElement(cell, reader.SHEET + "v").text = str(index)
            else:
                cell.set("t", "inlineStr")
                text = ET.SubElement(cell, reader.SHEET + "is")
            for token in tokens:
                run = ET.SubElement(text, reader.SHEET + "r") if storage.endswith("rich") else text
                ET.SubElement(run, reader.SHEET + "t").text = token
            if storage.startswith("shared"):
                parts["xl/strings.xml"] = ET.tostring(strings)
        parts[path] = ET.tostring(table)
    return make_fixture("20251120-3018", change)


class WorkbookExtraction(unittest.TestCase):
    def test_both_accessions_on_real_xlsx_containers(self):
        for accession, (_, _, answer, n, k) in reader.PROFILES.items():
            with self.subTest(accession=accession):
                blob, receipt, mapping = make_fixture(accession)
                report = extract(blob, receipt, mapping)
                self.assertLess(len(reader.encode_report(report)), reader.MAX_REPORT)
                self.assertEqual(report["answer"], {"sheet": answer[0], "cell": answer[1], "value": "-1.23400E-2",
                                 "kind": "number", "formula": "F1-G1", "formula_type": "normal"})
                self.assertEqual((len(report["eligible"]),len(report["retained"])), (n,k))
                self.assertEqual(report["eligible"][0]["cid"]["value"], "C000001")
                self.assertEqual(report["ppi_series"]["value"], "SYNTHETIC-PPI-FG")
                self.assertEqual(report["eligible"][0]["base_barrel_miles"]["value"], "5.00E+3")
                self.assertEqual(report["retained"][0]["value"], "C000021")
                self.assertEqual(report["quantile_lower"]["formula"],
                                 f"_xlfn.PERCENTILE.INC('Inputs'!$L$1:$L${n},0.1)")
                self.assertEqual(report["eligible"][0]["growth"]["cell"], "L1")
                self.assertEqual(report["eligible"][0]["growth"]["formula"], "D1*C1/(E1*B1)-1")

    def test_xstring_decoding_in_all_text_storage_forms(self):
        for storage in ("shared", "shared-rich", "inline", "inline-rich", "formula"):
            with self.subTest(storage=storage):
                raw = "WPU_x005F_x0041__x000D__xD83D__xDE80__x00e9_\U0001f680"
                report = extract(*series_fixture(storage, [raw]))
                expected = "WPU_x0041_\r\U0001f680\u00e9\U0001f680"
                self.assertEqual(report["ppi_series"]["value"], expected)
                self.assertEqual(json.loads(reader.encode_report(report))["ppi_series"]["value"], expected)
                self.assertEqual(report["schema"], "fpline.rm26-extracted-cells/1")
                if storage == "formula":
                    self.assertEqual(report["ppi_series"]["formula"], '"source text"')

    def test_xstring_decoding_preserves_cid_bindings(self):
        def change(parts):
            strings = ET.fromstring(parts["xl/strings.xml"])
            next(strings.iter(reader.SHEET + "t")).text = "_x0043_000"
            parts["xl/strings.xml"] = ET.tostring(strings)
            path = "xl/worksheets/inputs.xml"
            table = ET.fromstring(parts[path])
            cells = {c.get("r"): c for c in table.iter(reader.SHEET + "c")}
            cells["A2"].find(reader.SHEET + "is/" + reader.SHEET + "t").text = "_x0043_000002"
            cells["J21"].find(reader.SHEET + "v").text = "_x0043_000021"
            parts[path] = ET.tostring(table)
        report = extract(*make_fixture("20251120-3018", change))
        self.assertEqual([r["cid"]["value"] for r in report["eligible"][:2]], ["C000001", "C000002"])
        self.assertEqual(report["retained"][0]["value"], "C000021")

    def test_xstring_literal_escapes_are_not_decoded_twice(self):
        raw = "_x005f_x000D__x005F_xD800_"
        for storage in ("shared", "shared-rich", "inline", "inline-rich", "formula"):
            with self.subTest(storage=storage):
                report = extract(*series_fixture(storage, [raw]))
                self.assertEqual(report["ppi_series"]["value"], "_x000D__xD800_")
        for storage in ("shared-rich", "inline-rich"):
            with self.subTest(storage=storage, split_escape=True):
                report = extract(*series_fixture(storage, ["WPU_x00", "41_"]))
                self.assertEqual(report["ppi_series"]["value"], "WPU_x0041_")

    def test_xstring_unpaired_surrogates_refuse_without_partial_output(self):
        for storage in ("shared", "shared-rich", "inline", "inline-rich", "formula"):
            for raw in ("_xD800_", "_xDC00_", "_xD800_X_xDC00_", "_xDC00__xD800_"):
                with self.subTest(storage=storage, raw=raw):
                    with self.assertRaisesRegex(ValueError, "unpaired UTF-16 surrogate"):
                        extract(*series_fixture(storage, [raw]))
        blob, receipt, mapping = series_fixture("formula", ["_xD800_"])
        with tempfile.TemporaryDirectory() as directory:
            local = Path(directory)
            raw_map = json.dumps(mapping).encode()
            for name, data in (("file.xlsx", blob), ("receipt.json", json.dumps(receipt).encode()),
                               ("map.json", raw_map)):
                (local / name).write_bytes(data)
            result = subprocess.run([sys.executable, reader.__file__, local / "file.xlsx",
                                     local / "receipt.json", local / "map.json",
                                     "--map-sha256", sha(raw_map)], capture_output=True, timeout=30)
            self.assertEqual(result.returncode, 2)
            self.assertEqual(result.stdout, b"")
            self.assertIn(b"unpaired UTF-16 surrogate", result.stderr)

    def test_complete_growth_mapping_and_legacy_reports(self):
        report = known_answer_fixture("fraction")
        self.assertEqual(report["eligible"][20]["growth"]["value"], "31")
        self.assertEqual(report["quantile_lower"]["value"], "30.5")
        legacy = known_answer_fixture("fraction", growth=False)
        self.assertTrue(all("growth" not in row for row in legacy["eligible"]))
        blob, receipt, mapping = make_fixture("20251120-3018")
        del mapping["eligible"][0]["growth"]
        with self.assertRaisesRegex(ValueError, "partial eligible growth"):
            extract(blob, receipt, mapping)
        # The map is reversed: eligible[0] is C000196/L196, so L1 duplicates
        # C000001 while B196 reuses the same row's cost operand.
        for replacement in (["Inputs", "L1"], ["Inputs", "B196"]):
            blob, receipt, mapping = make_fixture("20251120-3018")
            mapping["eligible"][0]["growth"] = replacement
            with self.assertRaisesRegex(ValueError, "growth cells must be distinct"):
                extract(blob, receipt, mapping)

    def test_encoded_size_limit_includes_final_newline(self):
        overhead = len(reader.encode_report({"witness": ""}))
        self.assertEqual(len(reader.encode_report({"witness": "x" * (reader.MAX_REPORT - overhead)})), reader.MAX_REPORT)
        with self.assertRaisesRegex(ValueError, "size bound"):
            reader.encode_report({"witness": "x" * (reader.MAX_REPORT - overhead + 1)})

    def test_cli_and_no_partial_evidence_on_wrong_receipt(self):
        blob, receipt, mapping = make_fixture("20251120-3018")
        with tempfile.TemporaryDirectory() as directory:
            local = Path(directory)
            for path, data in (("file.xlsx", blob), ("receipt.json", json.dumps(receipt).encode()),
                               ("map.json", json.dumps(mapping).encode())):
                (local / path).write_bytes(data)
            args = [sys.executable, reader.__file__, local/"file.xlsx", local/"receipt.json",
                    local/"map.json", "--map-sha256", sha((local/"map.json").read_bytes())]
            success = subprocess.run(args, capture_output=True, check=True, timeout=30)
            self.assertEqual(json.loads(success.stdout)["source_sha256"], sha(blob))
            (local/"receipt.json").write_text(json.dumps({**receipt, "availability": "CEII"}))
            failure = subprocess.run(args, capture_output=True, timeout=30)
            self.assertEqual(failure.returncode, 2)
            self.assertEqual(failure.stdout, b"")

    def test_exact_source_map_and_attachment_selection(self):
        blob, receipt, mapping = make_fixture("20260424-4000")
        for source, metadata, selection in [(blob[:-1],receipt,mapping),
                (bytes([blob[0]^1]) + blob[1:],receipt,mapping),
                (blob,{**receipt, "file_name": "near match.xlsx"},mapping),
                (blob,receipt,{**mapping, "accession": "20251120-3018"}),
                (blob,receipt,{**mapping, "answer_unit": "basis_points"}),
                (blob,receipt,{**mapping, "retained": mapping["retained"][:-1] + [mapping["retained"][0]]}),
                (blob,receipt,{**mapping, "ppi_base": ["Inputs","XFD1048576"]})]:
            with self.assertRaises(ValueError):
                extract(source, metadata, selection)
        with self.assertRaisesRegex(ValueError, "map SHA-256"):
            reader.extract(blob, receipt, json.dumps(mapping).encode(), "0" * 64)

    def test_malformed_cells_and_relationships(self):
        for before, after in [("<v>-1.23400E-2</v>", ""),
                              ("-1.23400E-2", "NaN"), ('r="11"', 'r="12"'),
                              ("</row>", '<c r="C11"><v>1</v></c></row>')]:
            def change(parts):
                parts["xl/worksheets/odd.xml"] = parts["xl/worksheets/odd.xml"].replace(before, after)
            with self.assertRaises(ValueError):
                extract(*make_fixture("20251120-3018", change))
        def external(parts):
            key = "xl/_rels/workbook.xml.rels"
            parts[key] = parts[key].replace('Target="worksheets/odd.xml"', 'TargetMode="External" Target="file:///elsewhere"')
        with self.assertRaisesRegex(ValueError, "relationship target"):
            extract(*make_fixture("20251120-3018", external))


if __name__ == "__main__":
    unittest.main()
